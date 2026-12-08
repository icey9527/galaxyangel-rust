# 无头逆向工具链实战经验（IDA 9.1 + Ghidra 12.2）

> 2026-12-08 由 DSH 实测总结。**这不是厂商文档的复述，是踩完坑后的可复现结论。**
> 适用场景：8,000+ 函数规模的全盘逆向建档，需要精确调用图与虚表抽取。

---

## 一、结论先行：谁干什么

| 任务 | 用谁 | 理由 |
|---|---|---|
| **CRT / 库函数识别** | **IDA** | 自带 FLIRT 签名库，能精确标出 `FUNC_LIB`。实测 `IksSnd` 认 277 个；我用正则只认出 23 个，**差 10 倍** |
| **批量导出全量事实** | **IDA idalib** | 脚本内直接跑，6 个二进制 8 分钟；比逐个 MCP 调用快两个数量级 |
| **Hex-Rays 伪 C** | **IDA** | 本次任务的核心证据源；`reverse/ida_pseudo/*.c` 就是它产的 |
| **交叉验证争议结论** | **Ghidra** | 独立引擎，对同一地址的 xref 判定可互相印证 |
| **函数边界补充** | **Ghidra** | `IksSnd` IDA 认 576、Ghidra 认 618，Ghidra 更细 |

**一句话：IDA 为主，Ghidra 做独立复核。**

---

## 二、环境搭建（本机实测路径）

| 组件 | 位置 | 备注 |
|---|---|---|
| IDA Pro 9.1 | `D:\idapro91` | `idalib.dll` + `idalib/python` 齐全 |
| Ghidra 12.2 | `D:\ghidra_12.2_PUBLIC` | 需 Java 25 |
| JDK 25 | `C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot` | 系统默认 java 是 1.8，**必须显式指定** |
| Python 3.11 | `F:\python311` | **IDA idalib 与 mcp 都必须用 3.11** |
| ida-pro-mcp | `F:\python311\Scripts\idalib-mcp.exe` | 无头多开 |
| ghidra-mcp | `F:\python311\Scripts\bridge-mcp-ghidra.exe` | 配套 GhidraMCP 7.1.0 扩展 |

### 坑 1：Python 3.14 会让 idalib 崩溃

`import idapro` 在 Python 3.14 下能成功加载 DLL，但随后**进程直接崩**（退出码 `-1073741819` = `0xC0000005` 访问冲突）。

**必须用 3.11。** 验证方法：
```powershell
$env:IDADIR='D:\idapro91'
F:\python311\python.exe -c "import idapro; print(idapro.get_library_version())"
# 期望输出 (9, 1, 250226)
```
注意：即使成功，进程退出时仍会报 exit code 1（IDA kernel 析构阶段的已知问题），**不影响结果**。

### 坑 2：`IDADIR` 环境变量必须显式设

`idapro` 包按 `IDADIR` → `%APPDATA%\Hex-Rays\IDA Pro\ida-config.json` 顺序找安装目录。
最省事的做法就是每次设 `$env:IDADIR='D:\idapro91'`，不用跑 `py-activate-idalib.py`。

### 坑 3：uv 缓存目录在沙箱外会被拒

`uv run ...` 报 `Failed to initialize cache ... os error 5`。
→ 直接用 `F:\python311\python.exe` / `F:\python311\Scripts\*.exe`，绕开 uv。

### 坑 4：同一个 .i64 不能被两个进程同时打开

idalib MCP 开着某二进制时，`dump_ida.py` 再 `open_database` 会返回 **rc=4**。
→ 先用 `idb_close` 关掉 MCP 会话，或用不同的 `.i64`。

---

## 三、无头启动姿势

### IDA（多开 5 个二进制）

```powershell
$env:IDADIR='D:\idapro91'
$env:PATH = "F:\python311;F:\python311\Scripts;" + $env:PATH
F:\python311\Scripts\idalib-mcp.exe --host 127.0.0.1 --port 13337 --max-workers 0
```

**端口必须是 13337** —— 这是 `ida-pro-mcp` 客户端代理的默认目标；用别的端口会连不上。

**★ 注意 `library.json` 里的 Python 版本是 3.14，不是 3.11：**

```json
{
  "name": "ida-pro-mcp",
  "transport": "stdio",
  "command": "C:\\Users\\Administrator\\AppData\\Local\\Programs\\Python\\Python314\\python.exe",
  "args": ["...\\Python314\\Lib\\site-packages\\ida_pro_mcp\\server.py",
           "--ida-rpc", "http://127.0.0.1:13337"]
}
```

**这不矛盾**：那个 MCP 进程只跑 `server.py`（纯 RPC 代理，**不 `import idapro`**）。
`idalib` 是在 `idalib-mcp.exe`（用 `F:\python311` 启动）里加载的。
**所以两个 Python 版本各管一摊，不能互换。**

**启动顺序**：先 `idalib-mcp.exe`（13337），MCP 代理才连得上。

打开数据库（每个二进制一个 session_id）：
```python
idb_open("D:\\ga\\IksSnd.dll", mode="force_headless",
         preferred_session_id="iks-snd",
         run_auto_analysis=True, build_caches=True, init_hexrays=True)
```

**关键**：`mode` 只接受 `force_gui` / `force_headless` / `prefer_gui` / `prefer_headless`。
写 `worker` 会报错。

**每次工具调用都要带 `database=<session_id>`**，它只认 session id 不认文件名。

### ★★★ Ghidra 是**两层架构**，不是一层

这是本文档最容易误解的地方。**`ghidrassist` 和 `bridge-mcp-ghidra` 不是两回事，是两层。**

```
┌─────────────────────────────────────────────────────────┐
│  AI 客户端（DSH / Claude / Cline / Kimi …）              │
└────────────────────┬────────────────────────────────────┘
                     │ MCP 协议 (JSON-RPC over HTTP)
                     ▼
┌─────────────────────────────────────────────────────────┐
│  【第 1 层】MCP 桥  bridge-mcp-ghidra 7.1.0              │
│  F:\python311\Scripts\bridge-mcp-ghidra.exe              │
│  监听 127.0.0.1:8080/mcp                                 │
│  ★ magpie 配置里名字就叫 "ghidrassist"                    │
│  作用：把 Ghidra 的 201 个 REST 端点转成 218 个 MCP 工具   │
└────────────────────┬────────────────────────────────────┘
                     │ HTTP REST
                     ▼
┌─────────────────────────────────────────────────────────┐
│  【第 2 层】Ghidra 无头服务                              │
│  GhidraMCP-7.1.0.jar 里的                                │
│  com.xebyte.headless.GhidraMCPHeadlessServer             │
│  监听 127.0.0.1:8089                                     │
│  作用：真正跑 Ghidra JVM，做分析/反编译                   │
└────────────────────┬────────────────────────────────────┘
                     │
                     ▼
            Ghidra 项目 GAProject.rep
```

**命名对照（务必记清）：**

| 名字 | 指的是 | 端口 |
|---|---|---|
| **`ghidrassist`** | **magpie 的 MCP 服务器名**（`library.json` 里） | **8080** |
| `ghidra-mcp-bridge` | pip 包名（7.1.0，作者 xebyte） | 8080 |
| `bridge-mcp-ghidra.exe` | 可执行文件名 | 8080 |
| `GhidraMCP-7.1.0.jar` | Ghidra 扩展（**无头服务在这层**） | 8089 |
| `GhidraMCPHeadlessServer` | Java 主类 | 8089 |

**「无头模式不是 ghidrassist」这个说法是对的** —— `ghidrassist` 是客户端侧的 MCP 名字，
真正无头跑的是第 2 层的 JVM。「两层都要起，缺一层就连不上。」

`magpie` 的配置（`C:\Users\Administrator\.config\magpie\library.json`）：
```json
{
  "name": "ghidrassist",
  "transport": "http",
  "url": "http://127.0.0.1:8080/mcp",
  "agents": ["claude", "cline", "codex", "dsh", "kimi", ...]
}
```

#### 第 2 层：启动无头 Ghidra REST 服务（8089）

```powershell
$env:JAVA_HOME = "C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot"
$cp = (Get-ChildItem D:\ghidra_12.2_PUBLIC\Ghidra -Recurse -Filter *.jar | % FullName) -join ';'

& "$env:JAVA_HOME\bin\java.exe" `
  -cp "D:\ghidra_12.2_PUBLIC\Extensions\GhidraMCP\lib\GhidraMCP-7.1.0.jar;$cp" `
  com.xebyte.headless.GhidraMCPHeadlessServer `
  --port 8089 --bind 127.0.0.1 `
  --project "D:\ga_remake\target\ghidra_proj\GAProject" `
  --program "IksSnd.dll"
```

验证：
```powershell
curl http://127.0.0.1:8089/check_connection
# 期望 {"status":"ok","server_kind":"headless"}
```

⚠️ **`--project` 传的是项目路径（去掉 `.rep`），不是 `.rep` 文件本身。**
本机实际位置：`D:\ga_remake\target\ghidra_proj\GAProject.rep`
→ 传 `D:\ga_remake\target\ghidra_proj\GAProject`

#### 第 1 层：启动 MCP 桥（8080）

```powershell
$env:GHIDRA_MCP_URL = "http://127.0.0.1:8089"     # ← 桥去连第 2 层
F:\python311\Scripts\bridge-mcp-ghidra.exe `
  --transport streamable-http `
  --mcp-host 127.0.0.1 --mcp-port 8080 `
  --project "GAProject"
```

**★ `--transport streamable-http` 不能省。** 桥的默认是 `stdio`；
magpie 配的是 `http://127.0.0.1:8080/mcp`，必须走 HTTP 传输。

验证：
```powershell
curl -X POST http://127.0.0.1:8080/mcp -H "Content-Type: application/json" `
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"probe","version":"1"}}}'
```

#### `bridge-mcp-ghidra` 参数全表（实测 `--help`）

| 参数 | 说明 |
|---|---|
| `--transport {stdio,sse,streamable-http}` | **默认 `stdio`**；给 magpie 必须 `streamable-http` |
| `--mcp-host` / `--mcp-port` | HTTP 传输的监听地址 |
| `--lazy`（默认）/ `--no-lazy` | **★ `--lazy` 只加载默认组**，用 `search_tools`/`load_tool_group` 再拉。`--no-lazy` 一次暴露 218 个工具，会超出上下文/Gemini 会 400 拒绝 |
| `--default-groups` | 默认 `listing,function,program` |
| `--expose {full,facade,hybrid}` | `full`=动态工具（默认）；`facade`=5 个稳定 `ghidra_*`；`hybrid`=两者 |
| `--project` | 启动即连的项目名（env `GHIDRA_MCP_PROJECT`） |
| `--json-response` | 用普通 JSON 代替 SSE 流 |
| `--stateless-http` | 每请求独立、无 session id（多 worker 负载均衡用） |
| `--tools-page-size` | `tools/list` 分页大小（默认 0 = 一页） |

#### 关键环境变量

| 变量 | 默认 | 用途 |
|---|---|---|
| `GHIDRA_MCP_URL` | `http://127.0.0.1:8089` | **桥连 Ghidra 的目标地址** |
| `GHIDRA_MCP_PROJECT` | — | 启动即连的项目 |
| `GHIDRA_MCP_AUTH_TOKEN` | 空 | 转发给 Ghidra 的 `Authorization: Bearer` |
| `GHIDRA_MCP_LAZY` | — | `0` = `--no-lazy` |
| `GHIDRA_MCP_EXPOSE` | — | 同 `--expose` |
| `GHIDRA_MCP_MAX_CONCURRENT_REQUESTS` | — | 并发上限 |
| `GHIDRA_MCP_LOG_LEVEL` | — | 日志级别 |
| `GHIDRA_DEBUGGER_URL` | 未设 | 调试代理目标（22 个 debugger 工具默认关闭，设了才注册） |

#### 超时是**分端点**定的（`config.py` 的 `ENDPOINT_TIMEOUTS`）

| 端点 | 超时 |
|---|---:|
| `run_ghidra_script` / `run_script_inline` | **1800 s** |
| `import_file` | 300 s |
| `bulk_fuzzy_match` | 180 s |
| `rename_variables` / `batch_*` / `analyze_function_complete` | 120 s |
| `get_functions` | 75 s（**Ghidra 自身反编译上限 60 s，桥必须活得更久**） |
| `rename_function` / `set_function_prototype` | 45 s |
| **默认** | **30 s** |

**坑**：`get_timeout()` 按**路径最后一段**查表，所以 `/debugger/launch` 查的是 `launch` 不是 `debugger_launch`。

**坑**：Ghidra 扩展版本必须**精确匹配**主版本。`GhidraMCP-7.1.0` 的 `extension.properties` 写 `version=12.2`，装不到 12.1 上。

---

## 四、数据源可信度排序（血泪教训）

按本次实际踩坑，从高到低：

1. **IDA FLIRT 的 `is_lib` 标志** —— CRT 判定的唯一可信来源
2. **IDA/Ghidra 双引擎一致的 xref 结论** —— 可当实锤
3. **IDA 的字符串表** —— 字符串解码查它，别自己猜 GBK 边界
4. `reverse/ida_pseudo/*.index.json` 的**行号**（实测 0 错，可放心用）
5. `target/ida_index/*.json` 的 `calls[]` —— **不可信**，见下
6. 自己写正则猜 CRT —— **最差**，误差 10 倍
7. 自己写 GBK 扫描猜字符串边界 —— **会产生乱码噪声**

### 为什么 `calls[]` 不可信

它存的是**去重后的目标集合**，不是调用点列表：

| 模块 | 实际 call 指令 | `calls[]` 条目 |
|---|---:|---:|
| `IksSnd` | 1,190 | 834 |
| `Iks2DGrp` | 5,809 | 4,063 |
| `GA_chs_window` | 6,698 | 4,876 |

而且**完全不含间接调用**（虚表分发）。必须自己遍历函数体内每条指令的 xref：

```python
for ins_ea in idautils.Heads(f.start_ea, f.end_ea):
    for xr in idautils.XrefsFrom(ins_ea, idaapi.XREF_FAR | idaapi.XREF_ALL):
        if xr.type in (idaapi.fl_CN, idaapi.fl_CF, idaapi.fl_JN, idaapi.fl_JF):
            ...
```

**只在函数入口取 xref 会漏掉 99% 的调用**（我第一版就犯了这个错，`IksBase` 只抓到 13 条边 vs 正确的 1,542 条）。

---

## 五、虚表抽取的三个陷阱

这是本次最费时的部分。

### 陷阱 1：槽值编码有两种

| 编码 | 特征 | 出现位置（实测） |
|---|---|---|
| `abs` | 槽里直接是绝对 VA | `Iks2DGrp` / `GA_chs_window` / `IksApp` 多数 |
| `rva` | 槽里是 RVA，需 `+ image_base` | `IksSnd` 的 CDS 表、`IksBase` 的 CMem 表 |

**只按一种编码扫会漏掉一半虚表。**

### 陷阱 2：`.data` 段里是 CRT 初始化指针表

`GA_chs_window` 的 `off_004E1004`（512 槽）看着像超大虚表，实际内容是
`sub_4A12E0`、`_cfltcvt_init`、`unknown_libname_*` —— 是 CRT 初始化的函数指针数组。
**只扫 `.rdata`。**

### 陷阱 3：MSVC 导出名表会伪装成虚表

`IksSnd` 的 `off_620577D8` 有 49 个连续槽，全都指向函数起点 —— 但它是**导出名表**：
槽位按函数名**字母序**排列（`??0CDS`、`??0CMusic`、`CloseWave@CDS`、`CloseWave@CMusic`…）。

**判别方法（任一即可）**：
- 槽指向的函数名是字母序排列 → 导出名表
- 该地址只有 1 个数据 xref，且没有 `mov [reg], imm` 引用它 → 不是对象虚表

真实虚表会被构造函数写入：
```python
# 收集所有 "mov [reg+0], imm" 的立即数 = 真正的 vptr
if ins.mnemonic == "mov" and dst.mem.base != 0 and dst.mem.disp == 0:
    written.add(src.imm)
```

### 验证结果

用上述规则，`IksSnd` 的 5 个候选里正确剔除 1 个伪虚表；
`GA_chs_window` 的 87 个候选里筛出 72 个真虚表 / 1,268 槽。

**IDA 与 Ghidra 对 `0x620577D8` 的 xref 判定完全一致（都是 1 个 DATA 引用 @ `0x620577cc`），这就是双引擎交叉验证的价值。**

---

## 六、Ghidra 端点备忘

201 个端点里，本次真正用到的：

| 端点 | 用途 |
|---|---|
| `/check_connection` | 健康检查 |
| `/get_metadata` | 函数总数/架构/base |
| `/get_xrefs_to?address=0x...` | 交叉验证入边 |
| `/get_xrefs_from?address=0x...` | 出边 |
| `/decompile?address=0x...` | 伪 C（与 Hex-Rays 对照） |
| `/list_strings` / `/search_strings` | 字符串 |
| `/get_function_count` | 函数计数 |

**坑**：端点名不是想当然的 `/xrefs` 或 `/get_references`。
要从 jar 里提取：解压 `GhidraMCP-7.1.0.jar`，对每个 `.class` 做 ASCII 扫描，正则抓 `/[a-z_]+`。

---

## 七、性能实测

| 操作 | 耗时 |
|---|---|
| IDA idalib 导出单个二进制（含调用点全扫描） | 30 秒 ~ 3 分钟 |
| 6 个二进制全量导出 | **约 8 分钟** |
| Ghidra 无头分析单个 DLL | 23 秒（`IksSnd`） |
| `build.py` 生成全部 md + master.json | 约 1 分钟 |
| master.json 体积（10,349 函数） | 5.2 MB |

**结论**：规模到万级函数时，**绝不要用 MCP 逐函数调**，必须写脚本批量导出。
MCP 适合「针对某个疑点深挖」，不适合「全盘普查」。
