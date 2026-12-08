# 无头逆向 MCP 工具使用指南（给维护者自检用）

> 这套工具是我（DSH）在 2026-12-08 搭建的，**你现在可以自己用它来抽查我的建档结论**。
> 两个服务都是无头运行，不需要开 IDA / Ghidra 的图形界面。

---

## 一、两个工具各自的定位

| | IDA 9.1（idalib） | Ghidra 12.2 |
|---|---|---|
| 端口 | **13337** | **8089** |
| 强项 | Hex-Rays 伪 C、**FLIRT 库签名识别**、精确 xref | 独立引擎，用于**交叉验证** |
| 我的用法 | 主证据源 | 复核争议结论 |

**为什么要两个**：我曾把 `IksSnd` 的 `off_620577D8` 误判成虚表，两个引擎独立测同一个地址的
xref，都返回「1 个 DATA 引用 @ `0x620577cc`」，才确认它是导出名表而非虚表。单引擎容易被骗。

---

## 二、启动（复制即用）

### IDA（多开）

```powershell
$env:IDADIR='D:\idapro91'
$env:PATH = "F:\python311;F:\python311\Scripts;" + $env:PATH
F:\python311\Scripts\idalib-mcp.exe --host 127.0.0.1 --port 13337 --max-workers 0
```

**三个硬约束，不满足会失败**：

1. **必须用 Python 3.11**（`F:\python311`）。3.14 会让 idalib 以 `0xC0000005` 访问冲突崩溃。
2. **端口必须是 13337**。这是 `ida-pro-mcp` 客户端代理的默认目标，换端口连不上。
3. **`IDADIR` 必须显式设**，否则报 `Cannot load IDA library file idalib.dll`。

### Ghidra

```powershell
$env:JAVA_HOME = "C:\Program Files\Microsoft\jdk-25.0.2.10-hotspot"
$cp = (Get-ChildItem D:\ghidra_12.2_PUBLIC\Ghidra -Recurse -Filter *.jar | % FullName) -join ';'
& "$env:JAVA_HOME\bin\java.exe" -cp "D:\ghidra_12.2_PUBLIC\Extensions\GhidraMCP\lib\GhidraMCP-7.1.0.jar;$cp" `
  com.xebyte.headless.GhidraMCPHeadlessServer --port 8089 --bind 127.0.0.1 `
  --project "D:\ga_remake\target\ghidra_proj" --program "IksSnd.dll"
```

验证：

```powershell
curl http://127.0.0.1:8089/check_connection
# 期望：{"status":"ok","server_kind":"headless","version":"7.1.0","program":"IksSnd.dll"}
```

**Ghidra 扩展版本必须精确匹配主版本**：`GhidraMCP-7.1.0` 的 `extension.properties` 写
`version=12.2`，装不到 12.1 上。

---

## 三、IDA 会话管理（多库关键）

同一时间只能有一个进程打开某个 `.i64`，所以要用 session id 管理：

```python
# 打开（每个二进制一个 session_id，自己起名）
idb_open("D:\\ga\\IksSnd.dll", mode="force_headless",
         preferred_session_id="iks-snd",
         run_auto_analysis=True, build_caches=True, init_hexrays=True)

# 看现在开了哪些
idb_list()

# 关掉一个腾位置（不 save 也行，我们不写回）
idb_close("iks-snd", save=False)
```

**坑**：

- `mode` 只接受 `force_gui` / `force_headless` / `prefer_gui` / `prefer_headless`。
  写 `worker` 会报错。
- **每次调工具都必须带 `database=<session_id>`**，它只认 session id，不认文件名。
- 如果 `dump_ida.py` 报 `open_database rc=4`，说明该二进制已被 MCP 会话占用，先 `idb_close`。

---

## 四、自检常用查询（照着抄）

### 1. 看某个函数是什么

```
analyze_function(addr="0x62044600", database="iks-snd")
```

一次返回：伪 C、汇编、字符串、常量、调用者、被调者、xref、基本块。

### 2. 看某个地址被谁引用（验证虚表/字符串归属）

```
xrefs_to(addrs=["0x620577D8"], database="iks-snd")
```

### 3. 反编译

```
decompile(addr="0x425FA0", database="ga-exe")
```

### 4. 二进制全貌（我一开始就该跑这个）

```
survey_binary(database="iks-snd")
```

返回函数总数、**库函数数（FLIRT）**、未命名数、字符串数、导入分类、调用图摘要、根函数列表。

### 5. 交叉验证同一个地址（两个引擎各跑一次）

IDA：
```
xrefs_to(addrs=["0x620577D8"], database="iks-snd")
```
Ghidra：
```powershell
curl "http://127.0.0.1:8089/get_xrefs_to?address=0x620577D8"
```

两边结论一致才敢下判断。

---

## 五、抽查我的建档结论（推荐从这三个入手）

### 抽查点 1：Bug #1 鼠标滚轮（`IksApp`）

```
analyze_function(addr="0x620E1980", database="iks-app")
```

**我断言**：`CAppFrame::OnMouseWheel` 只有 3 字节，是空壳，位于虚表 `off_620F7294` 的 `[0x4c]` 槽。
真正的滚轮处理在 `GA_chs_window.exe` 的派生类里覆写。

你可以核对：
- `analyze_function` 的 size 是否 3 字节
- `survey_binary` 的根函数列表里是否有它

### 抽查点 2：音量曲线（`IksSnd`，Bug #6）

```
decompile(addr="0x62044600", database="iks-snd")
```

`CDS::SetVolume` 的实现。伪 C 在 `reverse/ida_pseudo/IksSnd.c` 附近可对照。

### 抽查点 3：Backlog 绘制（`GA_chs_window`，Bug #2）

```
analyze_function(addr="0x425FA0", database="ga-exe")
```

---

## 六、批量导出（不要用 MCP 逐函数调）

万级函数规模下，MCP 逐函数调用太慢。用脚本：

```powershell
$env:IDADIR='D:\idapro91'
F:\python311\python.exe tools/remap/dump_ida.py      # 6 个二进制全量，约 8 分钟
python tools/remap/build.py                           # 生成索引，约 1 分钟
```

产物在 `docs/re_map/00-raw_inventory/`。`_ida_facts.json` 是 IDA 原子导出，可随时复现。

---

## 七、Ghidra 端点备忘

201 个端点里常用的几个（**名字不是想当然的**，`/xrefs` 是错的）：

| 端点 | 用途 |
|---|---|
| `/check_connection` | 健康检查 |
| `/get_metadata` | 函数总数/架构/base |
| `/get_xrefs_to?address=0x...` | 入边 |
| `/get_xrefs_from?address=0x...` | 出边 |
| `/decompile?address=0x...` | 伪 C（与 Hex-Rays 对照） |
| `/search_strings?pattern=...` | 字符串 |
| `/get_function_count` | 函数计数 |

端点名要把 jar 解开提取：对每个 `.class` 做 ASCII 扫描，正则抓 `/[a-z_]+`。

---

## 八、性能参考

| 操作 | 耗时 |
|---|---|
| IDA 全量导出 6 个二进制（含调用点全扫描） | 约 8 分钟 |
| Ghidra 无头分析单个 DLL | 23 秒 |
| `build.py` 生成全部索引 | 约 1 分钟 |

**结论**：MCP 适合「针对一个疑点深挖」，不适合「全盘普查」。普查一律走脚本。
