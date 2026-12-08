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

打开数据库（每个二进制一个 session_id）：
```python
idb_open("D:\\ga\\IksSnd.dll", mode="force_headless",
         preferred_session_id="iks-snd",
         run_auto_analysis=True, build_caches=True, init_hexrays=True)
```

**关键**：`mode` 只接受 `force_gui` / `force_headless` / `prefer_gui` / `prefer_headless`。
写 `worker` 会报错。

**每次工具调用都要带 `database=<session_id>`**，它只认 session id 不认文件名。

### Ghidra（无头）

```powershell
$env:JAVA_HOME = "C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot"
$cp = (Get-ChildItem D:\ghidra_12.2_PUBLIC\Ghidra -Recurse -Filter *.jar | % FullName) -join ';'
& "$env:JAVA_HOME\bin\java.exe" -cp "D:\ghidra_12.2_PUBLIC\Extensions\GhidraMCP\lib\GhidraMCP-7.1.0.jar;$cp" `
  com.xebyte.headless.GhidraMCPHeadlessServer --port 8089 --bind 127.0.0.1 `
  --project "D:\...\ghidra_proj" --program "IksSnd.dll"
```

启动后 201 个 REST 端点，验证：`curl http://127.0.0.1:8089/check_connection` → `{"status":"ok","server_kind":"headless"}`。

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
