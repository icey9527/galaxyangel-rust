---
name: re-cataloging
description: >-
  《银河天使》DSH 逆向建档与全函数分类索引技能（专供 DSH 主程与 DeepSeek 子代理团队使用）。
  规范：只读源码、不修改 Rust 代码；用 IDA FLIRT 过滤 CRT；结合汇编核对伪 C；
  按 6 个原版二进制建分类并输出 JSON + Markdown 索引与跨 DLL 桥接表。
---

# 《银河天使》全盘汇编建档与函数索引规范（DSH 团队专用）

## 0. 数据源可信度排序（血泪教训，先看这个）

从高到低，**不要跳级使用更低的源**：

| 级别 | 数据源 | 说明 |
|---|---|---|
| 1 | **IDA FLIRT 的 `FUNC_LIB` 标志** | CRT 判定唯一可信来源 |
| 2 | **IDA + Ghidra 双引擎一致的 xref** | 可当实锤 |
| 3 | **IDA 的字符串表**（`idautils.Strings()`） | 字符串解码查它，别自己猜 GBK 边界 |
| 4 | `reverse/ida_pseudo/*.index.json` 的**行号** | 实测 0 错，可放心用 |
| 5 | `target/ida_index/*.json` 的 `calls[]` | **不可信**，见下 |
| 6 | 自己写正则猜 CRT | **最差**，误差 10 倍 |
| 7 | 自己写 GBK 扫描猜串边界 | 会产生乱码噪声 |

**`calls[]` 为什么不可信**：它是去重后的目标集合，不是调用点；且完全不含间接调用。
实测缺口：`IksSnd` 1,190 实际 vs 834 条目；`Iks2DGrp` 5,809 vs 4,063；EXE 6,698 vs 4,876。

### 正确取调用图（必须遍历函数体内每条指令）

```python
for ins_ea in idautils.Heads(f.start_ea, f.end_ea):
    for xr in idautils.XrefsFrom(ins_ea, idaapi.XREF_FAR | idaapi.XREF_ALL):
        if xr.type in (idaapi.fl_CN, idaapi.fl_CF, idaapi.fl_JN, idaapi.fl_JF):
            ...
```
**只在函数入口取 xref 会漏掉 99% 的调用**（`IksBase` 会从 1,542 条边掉到 13 条）。

## 0.1 无头工具链（Stage 0 已打通，直接用）

```powershell
# IDA 9.1 —— 必须用 Python 3.11，3.14 会让 idalib 访问冲突崩溃
$env:IDADIR='D:\idapro91'
F:\python311\python.exe tools/remap/dump_ida.py     # 6 个二进制全量导出，约 8 分钟
python tools/remap/build.py                          # 生成索引，约 1 分钟
```

- **idalib MCP 必须监听 13337 端口**（`ida-pro-mcp` 客户端代理的默认目标）。
  `idb_open` 的 `mode` 只接受 `force_gui`/`force_headless`/`prefer_gui`/`prefer_headless`；
  每次工具调用都要带 `database=<session_id>`。
- 同一 `.i64` 不能被两个进程同时打开（会返回 `rc=4`），先 `idb_close`。
- uv 缓存若在沙箱外会报 `os error 5`，直接用 `F:\python311\python.exe` 绕开。
- Ghidra 扩展版本必须**精确匹配**主版本（`GhidraMCP-7.1.0` 的 `version=12.2` 只能装 12.2）。

> 完整踩坑记录见 `docs/RE-工具链经验-IDA与Ghidra无头实战.md`。

## 1. 角色分工（主程 vs 子代理）
- **DSH 主程（Coordinator）**：
  - 先跑预处理脚本清洗 5 个 `reverse/ida_pseudo/*.index.json`（过滤 CRT/编译器桩函数），拆分出每次 20–40 个业务函数的微批次任务；
  - 维护总进度表 `docs/re_map/PROGRESS.md`、跨 DLL 桥接表 `CROSS_DLL_BRIDGE.md` 与虚表总表 `VTABLES.md`；
  - 严禁把多个模块混在一次任务里全扫，防止上下文丢失。
- **DSH 子代理（Workers）**：
  - 只负责各自领取的 1 个子系统（如 `IksSnd::volume_fade`、`Iks2DGrp::rat_tan_anim`）；
  - 每批次完成必须增量写盘到 `docs/re_map/<module>/<subsystem>.{json,md}`，不得只留在对话里。

## 2. 绝对红线
1. **禁止修改任何 `.rs` 源码、禁止直接修改 `reverse/ida_pseudo/*.c`**（`*.c` 是只读原始伪 C 证据，改乱会破坏行号索引）。
2. **伪 C 存疑必核原始汇编**：使用 `python tools/asm_query.py` 或 `python tools/disasm.py <VA> -n <count>` 核实 `ecx`/`this` 传参、结构体偏移、坐标、鼠标/键盘/滚轮分支、`SetEffect`/`.tan`、DirectSound 音量与存档拷贝；核实过的打 `[ASM-VERIFIED]`，未核汇编只看伪 C 的打 `[PSEUDO-ONLY]`。
3. **过滤 CRT 编译桩**：**必须用 IDA 的 FLIRT 标志（`FUNC_LIB`），不要用正则猜。**
   实测对比：`IksSnd` 的 FLIRT 认出 277 个库函数，正则只认出 23 个，**差 10 倍**。
   兜底（R001 Q4）：凡**引用游戏资源字符串**（`.rat/.tbl/.t32/.wav/.scn/.pak/.tan/.tbm`）
   或**处于虚表槽位**的函数，即使被 FLIRT 判为库函数也一律归 business。

3.1 **虚表抽取的三个陷阱**（踩过，务必照做）：
   - **槽值编码两种并存**：`abs`（绝对 VA，`Iks2DGrp`/`GA_chs_window`/`IksApp` 多数）
     与 `rva`（RVA + image_base，`IksSnd` 的 CDS 表、`IksBase` 的 CMem 表）。
     **只按一种编码扫会漏一半虚表。**
   - **`.data` 段里是 CRT 初始化指针表**（如 `GA_chs_window` 的 `off_004E1004`，512 槽，
     内容全是 `_cfltcvt_init` / `unknown_libname_*`）。**只扫 `.rdata`。**
   - **MSVC 导出名表会伪装成虚表**：`IksSnd` 的 `off_620577D8` 有 49 个连续槽全指向函数起点，
     但槽位按函数名**字母序**排列（`??0CDS`、`CloseWave@CDS`…），是导出名表。
     **判别**：槽名字母序 → 伪虚表；真虚表会被构造函数以 `mov [reg+0], imm` 写入。

4. **多落盘防上下文丢失 + 严防过时信息污染**：
   - 每处理完 10–15 个函数或一个子步骤，**立即增量落盘**，不要攒在上下文里；
   - **原地覆写权威索引，禁绝只增不删**：被汇编推翻的旧推断、临时试探草稿、已过时的行号/状态，必须**当场删除或覆写**，不得把过期猜测留在正式 `.json` / `.md` 里污染后续代理。
   - 临时探路记忆文件（`memory_*.md`）在阶段合入权威索引后及时归档或清理，保持唯一真相源（Single Source of Truth）。

## 3. 产物与存储格式（JSON + Markdown 双轨）

### 3.0 当前实际产物（Stage 0 + 1-A 已完成，2026-12-08）

| 文件 | 内容 |
|---|---|
| `docs/re_map/00-raw_inventory/functions.master.json` | **事实层**，10,349 条（函数/调用/虚表/字符串/API） |
| `docs/re_map/00-raw_inventory/_ida_facts.json` | IDA 原始导出，可复现 |
| `docs/re_map/01-summaries/functions.summary.json` | **摘要层**，每个函数一句话 + 功能域 + 置信度 |
| `docs/re_map/FUNC_DOMAINS.md` | **按功能检索**（音频/渲染/脚本/存档…） |
| `docs/re_map/VTABLES.md` | 140 个虚表 / 3,101 槽 |
| `docs/re_map/PROGRESS.md` | 总进度 |
| `docs/re_map/02-batches/queue.json` | 329 个批次的队列 |
| `docs/re_map/02-batches/out/*.md` | 子代理的批次产出 |

工具链：`dump_ida.py`（导出）→ `build.py`（事实层）→ `summarize.py`（摘要层）
→ `domain_index.py`（功能域）→ `plan_batches.py`（切批）→ `track.py`（进度）

### 3.0.1 置信度分级（覆盖率的诚实口径）

| 级别 | 含义 | 处理 |
|---|---|---|
| `certain` | 有 MSVC 符号名，语义直接可读 | 完成 |
| `evidence` | 有字符串 / API / 虚表线索 | 基线完成，可优化 |
| `opaque` | 业务函数但无任何线索 | **Stage 1-B 子代理深挖** |
| `library` | FLIRT 识别的库函数 | 不移植 |
| `thunk` | 纯跳板 | 不移植 |

当前：certain 478 / evidence 2,025 / opaque 4,304 / library 2,177 / thunk 1,365。

### 3.0.2 摘要的 API 线索（重要经验）

把函数调用的 **Win32 API 列表**纳入摘要，判别力极强：

- `CharNextExA` → 多字节字符串遍历
- `GetAsyncKeyState` / `ShowCursor` / `GetCursorPos` → 输入/光标（Bug #7）
- `DirectSound*` / `acmStream*` / `mmio*` → 音频（Bug #6）
- `CreateWindow` / `BeginPaint` / `GetDC` → 窗口绘制

实现方式：`dump_ida.py` 里遍历函数体内每条指令的 xref，命中 IAT 地址即记为该函数调用的 API。
实测覆盖率：`IksApp` 279/662、`GA_chs_window` 683/3,378。

### 3.0.3 字符串噪声的教训（踩过两次）

- **不要用自己写的 GBK 扫描**。它会从机器码里切出 `;羥蹼<PP兝鼖蜳鑌` 这类假串。
  只用 **IDA 串表的精确串首**（`idautils.Strings()` 的 `ea`）。
- 即便来自 IDA 表，也要按「ASCII/CJK 占比」过滤：混合串若两边占比都 <60% 则丢弃。
- **反例**：只看「有没有 ASCII」会放过噪声（`;羥蹼<PP兝鼖蜳鑌` 含 4 个 ASCII 字符）。

### 3.0.4 功能域分类的判别顺序

`kind → 虚表 → 类名 → 方法名关键词 → 字符串 → API → 模块兜底 → 地址区间`

**教训**：一开始只用「类名 + 字符串」，结果 `input` 域只识别出 1 个函数（实际有 53 个）。
加上「方法名关键词 + API 特征」后才修正。**API 比字符串更可靠**，因为资源字符串只在加载处出现，
而 API 调用遍布每个功能函数。

### 3.0.5 已知的漏项（需要 Stage 1-B 补）

- `save_load` 域只识别出 1 个函数，明显偏少。原因：`GAP0`/`GAS1` 这类存档魔数
  不在 IDA 字符串表里（藏在机器码或未识别的数据中）。**必须靠子代理读伪 C 补全。**

### 3.0.6.2 IDA 导出的函数列表有重复项

实测 `IksApp` 有 2 个 EA（`0x620E1F00`、`0x620E2110`）各出现 **2 次**，
导致总数虚高、按 ea 建 dict 会静默丢数据。

**处理**：`build.py` 用 `seen_ea` 集合去重；校验时用 `Counter` 而非 `dict`。

**已逐个核实为 CRT 的样本**（都要能反汇编验证）：

| 地址 | 真实身份 | 判别特征 |
|---|---|---|
| `0x620497F9` | `__get_imagebase` | 读 PE 头 `cmp word ptr [eax], 0x5a4d`（`MZ`） |
| `0x62049826` | `_mtinit` | 栈 `0x122C`，引用 `__MSVCRT_HEAP_SELECT` |
| `0x6204996E` | `_heap_init` | `HeapCreate` + 存 `dword_6205BEC4` |
| `0x620499CB` | `_heap_term` | `HeapDestroy` |

**顺带收益**：`__sbh_*` 小堆在 XP+ 是**死代码**（`_heap_select` 在 NT5+ 直接返回 1），
可据此排除大量 CRT 分支对业务行为的影响。

### 3.0.7 静态文件取证 ≥ 盲目调 MCP（重要）

实测：三个子代理跑批时 IDA 会话恰好为空，**全部改用 `reverse/ida_asm/*.asm` +
`reverse/ida_pseudo/*.c`，结果质量反而更高**：

- 反汇编文本可逐条核对，不受 MCP 额度限制
- `[ASM-VERIFIED]` 仍然成立（真读到了机器码）
- 逼出了「手工解码 switch 跳转表」这种比伪 C 更硬的证据

**分工**：MCP 用于「针对单个疑点深挖」；批量建档优先用仓库内静态导出文件。

### 3.0.8 切批前必须先做 CRT 判定

`IksSnd` 某批被划成「audio」，实际 34/37 是 CRT，**批次价值近乎为零**。
切批前若不先跑 CRT 二次判定，会白白消耗子代理额度。

### 3.0.9 子代理会推翻主程结论 —— 必须保留其独立判断权

实测：子代理 B005 直接推翻了主程「滚轮丢失」的判断，
发现真正的滚轮实现在 `GA_chs.exe` 的派生虚表覆写里。

**因此**：
- 任务书必须写「看不懂就写看不懂，绝不编造」
- 主程必须**独立复核**子代理的每条关键断言，不能直接采信
- 复核脚本要落盘到 `tools/remap/verify/`（可复现证明）

### 3.0.10 流水线必须幂等 + 每次改分类都要全链路重跑

**踩过的坑（数据不一致）**：
1. 改了 `build.py` 的 CRT 判定 → 只重跑 build，没重跑 `summarize.py`
   → 事实层 library=2,436，摘要层 library=2,177，**两层打架**
2. 重跑 `summarize.py` 又把 `merge_batches.py` 的 89 条 `verified` 全冲掉了

**修正**：
- `summarize.py` 加了**幂等保护**：重跑时先读回已有 `verified` 结论并保留
- 新增 `tools/remap/verify/check_consistency.py` 做两层对齐校验

**标准重跑顺序**（任何分类逻辑改动后）：
```powershell
python tools/remap/build.py           # 事实层
python tools/remap/summarize.py --all # 摘要层（保留 verified）
python tools/remap/merge_batches.py   # 回填子代理结论
python tools/remap/domain_index.py    # 功能域
python tools/remap/plan_batches.py    # 重新切批
python tools/remap/track.py           # 进度
python tools/remap/verify/check_consistency.py   # 必须 exit=0
```

**校验脚本自己的 bug 也要防**：第一版校验用 `dict[ea]` 存记录，
遇到 IDA 的重复 EA 就静默去重，报出「10347 ≠ 10349」的假错误。
**校验也要用 `Counter` 保留重复。**

### 3.0.11 虚表基址必须从「构造函数安装点」反查，不能猜

**这是本任务代价最高的一个错误。**

我曾用 `0x4D36C0` 作为 `CAppFrame` 派生类虚表基址，算出 `+0x4C` 落在 `0x4048A0`。
**错的。** 实际：

```
0x4D36C0 -> 0x0040FAE0   deleting destructor（不是 vptr！）
0x4D36C4 -> 0x004942F0   2 槽 CGMan 兼容表
0x4D36C8 -> 0x00403C30   2 槽 CGMan 兼容表
0x4D36CC -> 0x00494386   ★ 真正的虚表第 0 槽
```

**正确做法**：在构造函数里找 `mov dword ptr [reg], <imm>`，那个 `imm` 才是虚表基址。
本例：`0x4164D0`（场景对象 ctor）里 `0x4165DB: c7065c414d00` = `mov [esi], 0x4D415C`。

**验证 1:1 映射**：EXE `0x4D36CC + 4k` 对应 IksApp `0x620F7294 + 4k`，逐槽对齐。
不要臆测 `k+3` 之类的偏移 —— 我用它得出过完全错误的槽。

**兄弟槽极易混淆**：`0x4048A0`（slot +0x40）与 `0x4048E0`（slot +0x4C）
函数体开头几乎相同（都是 `test byte [ecx+0x344],1` → `mov eax,[ecx+0x314]`），
差一个槽就看不出区别。**必须打印整张虚表逐槽对照**。

### 3.0.12 虚表结束边界

用「值是否像函数指针」判断：`CAppFrame` 虚表到 `+0xA8`（43 槽）结束，
`+0xAC` 处是 `0x447A0000` = float `1000.0`，不是函数指针。
**遇到非代码段地址就停。**

### 3.0.13 `ShowCursor` 计数收敛循环（Bug #7）

原版 `GA_chs.exe` 的 `0x403103` 段：

```asm
mov  esi, [0x4d3520]   ; ShowCursor
push 1
call esi               ; ShowCursor(1)
test eax, eax
jge  0x403119          ; >=0 结束
loop: push 1
      call esi
      test eax, eax
      jl   loop        ; 直到 >=0
```

**原版不靠「配对调用」，靠「收敛循环」** —— 反复 `ShowCursor(1)` 直到计数器 >= 0。
Rust 侧若用 `bool visible` 或依赖配对，任何一次漏配对都会导致光标永久消失。
**应实现为 `i32 counter` + 进入场景时执行收敛循环。**

### 3.0.14 事件「发出来」不等于「有人接」

Bug #1 的真根因不是 C++ 侧的继承问题，而是 **Rust 侧没有任何 `InputEvent::Wheel` 消费者**。
批量建档时必须区分两层：
- 原版有没有这个能力（反汇编层面）
- 我们侧有没有接住（`grep` 消费者）

**只查前者会得出「原版有、我们也该有」的错觉。**

### 3.0.15 ⚠️ 重排批次会让旧批次 ID 指向完全不同的函数

**这是本任务最危险的一个陷阱，会导致结论被套用到错误函数上。**

`plan_batches.py` 重跑后会**按新排序重新编号** B001..Bn。
但 `out/` 目录里的 `B004.md` / `B005.md` 是**旧编号**的产物。

实测碰撞（365 批 → 193 批后）：

| 旧 `B004.md` 内容 | 新队列 `B004` 是什么 |
|---|---|
| IksApp · scene · 40 个窗口函数 | **Iks2DGrp · render2d · 40 个无关函数** |

而 `merge_batches.py` 是按 **批次 ID** 匹配的 —— 它会兴高采烈地把
IksApp 的窗口函数结论 merge 到 Iks2DGrp 的 render2d 函数上。

**防护三步**：

1. **重排前先改名**：`out/B004.md` → `out/OLD-B004-<模块>_<域>.md`
2. **索引里的 `batch` 字段也重标记**：`B004` → `LEGACY-IksApp-window`
   （否则新人看索引会以为那个函数属于新 B004）
3. **`merge_batches.py` 加护栏**：解析出的函数 EA 若不在该批次 `eas` 里，拒绝合并并报错

**教训**：批次 ID 是**会漂移的**，不是稳定标识。
真正稳定的标识只有 **EA**。任何跨轮次的合并都应以 EA 为准，不能用批次 ID。

### 3.0.16 ★ 虚表抽取的两个致命 bug（一次修出 140→324 个）

**这是本任务漏抽最严重的一处。** 修完后虚表总数从 140 涨到 **324**，
Iks2DGrp 从 28 涨到 **76**。

#### bug 1：`j - i >= 2` 丢掉了单槽虚表

```python
if j - i >= 2:      # ← 错！纯虚接口 / 单方法类的虚表只有 1 槽
```

改成 `>= 1`，并加 `single_slot` 标记区分可信度。

#### bug 2：`.rdata` 里一大块连续函数指针 = 多个相邻类的虚表

实测 `Iks2DGrp` 的 `.rdata` 有一块 **57 槽连续**的函数指针，
实际由多个相邻类的虚表拼成，整体识别成一个表 `0x62110ED0`，
把 `0x62110F68`（真起点）整个吞掉。

**解法：用「构造函数安装点」切分边界。**

扫 `.text` 找 `C7` 开头的 `mov dword ptr [reg(±disp)], imm32`，
`imm` 落在 `.rdata` 的就是被安装的 vptr —— 每个都是新虚表起点。

**两个必须避免的实现错误（我都踩了）：**

| 错误 | 症状 | 正解 |
|---|---|---|
| `imm in starts`（starts 是 `.text` 函数起点集） | 恒为假，**0 个安装点** | imm 是 `.rdata` 虚表地址，只需 `rdata_lo <= imm < rdata_hi` |
| 拿**槽里存的值**（函数地址）比对安装点 | 一刀切不出 | 要比**槽的地址** `blk_va + k*4` |

修好后：`installed_vptrs()` 扫出全部安装点，按它们把大块切成
`0x62110ED0`(19槽) / `0x62110F68`(19槽) / … 各自独立的表。

#### 自查方法

```python
# 找出「被多槽大块吞掉的真起点」
# 1. 伪 C 里搜 `*this = &off_XXXX` —— 这是 ctor 安装 vptr 的直接证据
# 2. 该地址是否在 VTABLES.md 里？不在就是漏抽
# 3. 若在大块中间，说明缺边界切分
```

**⚠️ 伪 C 的类型推断不可信**：B007 报告某局部结构伪 C 写 44 字节，
反汇编核对实为 **140 字节**（`var_9C`）。涉及结构大小一律回到 `.asm` 核对。

### 3.0.18 三类「伪装成业务函数」的静态库（**已被 3.0.19 取代，保留作演进记录**）

**这是本任务最大的分类陷阱**：FLIRT 只认 CRT，对**静态链接的第三方库**完全无效。
三个子代理各自独立发现一类，合计让 business 从 6,548 降到 **6,352**。

| 类型 | 识别信号 | 实测数量 |
|---|---|---:|
| **D3DX8 静态库** | 引用 `off_6211EAxx` 57 槽表 / 调用 `sub_620E426A`（读注册表 `DisableD3DXPSGP` + CPUID 选后端） | **237**（Iks2DGrp） |
| **STL 容器模板实例** | 引用红黑树哨兵全局 `0x6212319C` / `0x62123194` | **40**（Iks2DGrp） |
| VC6 静态 CRT | 已有的二次判定（见 §3.0.6） | 348 |

#### 为什么文本特征无效

Hex-Rays 输出的是**恢复后的 C**，不含 `_Tree`/`_Rb_tree`/`_M_` 等模板符号。
用 `_Tree` 等关键词搜伪 C，**实测 0 命中**。

**必须用机器码/全局变量引用判定：**

```python
# STL 哨兵检测（有效）
SENTINELS = (0x6212319C, 0x62123194)
if struct.pack("<I", sent) in code_bytes:  # 命中即 STL 容器方法
    kind = "library"
```

#### D3DX 的强证据（子代理 B009/B010 各自独立得出）

```c
/* 620CEA6E..620CEA74  6 B */  // attributes: thunk
int __stdcall sub_620CEA6E(...) { return off_6211EA80(...); }   // lazy-dispatch
int sub_620D1899() { sub_620E426A(1u); return off_6211EA14(); } // 先装后跳
```

**判据**：`call 分派器(1) → 跳实现表槽`。这是 D3DX8 的 PSGP 纯软件管线分派模式。

#### 教训：每挖出一类就要立即加规则

Iks2DGrp 一个模块就藏了 277 个非业务函数（237 D3DX + 40 STL）。
**如果不加规则，193 个批次里凡是踩进这些区间的都会重复白挖。**

发现新类型的处理流程：
1. 记录**机器码级**的识别信号（不要靠文本关键词）
2. 加进 `build.py` 的 `classify()`，**优先级高于 FLIRT**
3. 全链路重跑（build → summarize → merge → domain_index → plan_batches → track → check）
4. 在 `04-核心结论台账.md` 记一条

### 3.0.19 ★★★ 七项静态库全清单（**业务量 6,548→3,871，修正 41%**）

**FLIRT 只认 VC6 CRT，对静态链接的第三方库完全无效。**
这是本任务最大的分类陷阱，最终修正后 **business 6,548 → 5,387，批次 193 → 162**。

| # | 库 | 机器码级判据 | 实测数量 | 模块 |
|---|---|---|---:|---|
| 1 | D3DX8 PSGP（2D） | `call sub_620E426A` + `jmp off_6211EAxx` | 1,143 | Iks2DGrp |
| 2 | IJG libjpeg 6b | `jerror.c` 表 `off_62112BF0` + zigzag `dword_621147A0` | 365 | Iks2DGrp |
| 3 | D3DX8 PSGP（3D） | `call sub_1003B9F0` + `jmp off_100758xx` | 172 | Iks3DGrp |
| 4 | STL 容器模板 | 哨兵 `0x6212319C` / `0x62123194` | 40 | Iks2DGrp |
| 5 | VC6 静态 CRT | FLIRT 二次判定 | 348 | 全部 |

#### D3DX8 两个模块同构（表地址不同）

```asm
push    39h              ; 57 槽
pop     ecx
mov     esi, offset <母表>
mov     edi, offset <运行时表>
rep movsd
call    IsProcessorFeaturePresent(7)     ; → SSE
push    offset aDisabled3dxpsg           ; "DisableD3DXPSGP"
```

| 模块 | 分派器 | 运行时表 | 母表 |
|---|---|---|---|
| Iks2DGrp | `sub_620E426A` | `off_6211E9C0` | `off_6211EAA8` |
| Iks3DGrp | `sub_1003B9F0` | `off_10075890` | `off_10075978` |

#### IJG libjpeg 6b —— 内嵌在 D3DX8 里

`jerror.c` 字符串逐字出现（asm 行号）：`"ALIGN_TYPE is wrong"`(243536)、
`"MAX_ALLOC_CHUNK is wrong"`(243537)、`"Wrong JPEG library version"`(243544)、
`"Bogus message code %d"`(243947)、`"JFIF APP0 marker"`(243736)、
`"Adobe APP14 marker"`(243759)。

版本硬编码：`push 3Dh`（=61，libjpeg 6b）；结构体 `mov eax,1A8h`（424 B）。

#### ★★★ 三个必须避免的实现错误（我都踩了）

| 错误 | 后果 | 正解 |
|---|---|---|
| **跨模块只用地址区间** | IksApp(0x620E0000) 与 Iks2DGrp 的 libjpeg 区(0x620E7xxx) **数值重叠** → 误判 364 个 IksApp 业务函数 | **必须带 imagebase 限定** |
| D3DX 区间取种子 ±0x2000 | 漏掉 `0x620AEA05..0x620B1A61` 整面（距最近种子 118 KB） | 用子代理**逐 proc 核对的实测边界** |
| `int(str(c), 16)` 统一解析 | `_ida_facts.json` 的 `callers` 是 **int 十进制**，master.json 是 `"0x..."` 字符串 → Iks3DGrp 检测恒返 0 | 先 `isinstance(c, int)` 分支 |

**教训**：跨数据源合并必须验证字段类型；跨模块规则必须带 imagebase。

#### STL：文本特征无效

Hex-Rays 输出**恢复后的 C**，不含 `_Tree`/`_Rb_tree`/`_M_` 模板符号。
用关键词搜伪 C **实测 0 命中**。必须用**机器码里的哨兵全局 imm32**。

### 3.0.20 ★★ libpng + zlib（三个模块都有，且 Iks2DGrp 也有）

| 模块 | 数量 | 区间 | 判据字符串 |
|---|---:|---|---|
| Iks3DGrp | 228 | `0x100494C2–0x10058C9F` | `Invalid IHDR chunk` / `zlib version error` |
| GA_chs | 407 | `0x4B513F..0x4CF19C` | 同上 + `incorrect data check` |
| **Iks2DGrp** | — | 混在 libjpeg 区 `0x620E7000–0x6210A1C6` | 4 条 `inflate.c` 原文 |

**Iks2DGrp 的 zlib 铁证**（asm 行号）：227398 `invalid block type`、
227980 `invalid stored block lengths`、228006 `too many length or distance symbols`、
228038 `invalid bit length repeat`、199106 `incorrect data check`。
另有 `0x15B0`(5552) + `0xFFF1`(65521) 两个 adler32 常量。

**注意**：这段里混着 JPEG IDCT、反量化的 SSE 内核（`__m128`/`__m64` 密集），
是「共用的图像变换层」，不能整体算作 PNG。

#### ★ 教训：区间「写到哪」会反复出错

我在这一项上错了 **三次**，每次都是区间太窄：

| 次数 | 错误 | 漏掉 |
|---|---|---|
| 1 | libjpeg 只写到 `0x620FACE0` | `0x620FCD52` 之后的 jquant1/jquant2 族（26 个）+ zlib（9 个）+ SSE 数学（4 个） |
| 2 | STL 只用 2 个哨兵 | Iks2DGrp 的**第三套** rbtree（`_Nil = dword_621230F0`）+ 整套 `std::string` |
| 3 | D3DX 取种子 ±0x2000 | `0x620AEA05..0x620B1A61` 整面 |

**正确做法**：区间上界要写到「下一个已知业务段之前」，而不是「最后一个种子之后」。
判据是**子代理逐 proc 核对**的结果，不是地址推算。

### 3.0.21 ★★★ 三模块 D3DX8 字节级同构指纹（全项目最可靠的库识别法）

**这是本任务最有复用价值的发现。** 三个模块独立编译，但分派器特征完全一致：

```asm
push    39h              ; 57 槽
pop     ecx              ; ← 字节 6a 39 59
mov     esi, offset <母表>
mov     edi, offset <运行时表>
rep movsd                ; ← 字节 f3 a5
call    IsProcessorFeaturePresent(7)     ; → SSE
push    offset aDisabled3dxpsg           ; "DisableD3DXPSGP"
```

| 模块 | imagebase | 分派器 | 运行时表 | 母表 |
|---|---|---|---|---|
| Iks2DGrp | `0x62000000` | `sub_620E426A` | `off_6211E9C0` | `off_6211EAA8` |
| Iks3DGrp | `0x10000000` | `sub_1003B9F0` | `off_10075890` | `off_10075978` |
| **GA_chs** | `0x00400000` | **`0x4A75DD`** | **`0x004E72E8`** | **`0x004E73D0`** |

#### ★ 严厉教训：`Select-String` 找不到 ≠ 不存在

我先用 `Select-String -Pattern 'DisableD3DXPSGP'` 搜 EXE 汇编，无命中，
就断定「EXE 没有 D3DX8」并写进了任务书。**子代理直接推翻了我。**

后来用 **PE 节级字节搜索** 一找就中（`0x4D71D8`）。

```python
# 正确做法：节级字节搜索，不要用文本搜索判"不存在"
for s in pe.sections:
    if b"DisableD3DXPSGP" in s.get_data():
        ...
```

**判定「某库不存在」必须用字节级搜索，且要覆盖所有节（含 `.rdata`/`.data`）。**

### 3.0.22 ★★★ 主动全盘审计 > 被动补规则

**这是本轮最重要的方法论修正。**

前面几轮我一直在「子代理报告问题 → 我补一条规则」，属于被动修补。
后来做了一次**主动全盘审计**（`tools/remap/verify/full_lib_audit.py`），
才真正确认了清单完整性，还顺带查出**此前没人提过的事实**：
Iks2DGrp 也有 libpng（`0x62114B20`，与 libjpeg 共用代码区 `0x620E7000–0x6210A1C6`）。

**审计方法**：对 6 个二进制的**所有节**做字节搜索，分两组特征：
- 已知七项（D3DX8 / libjpeg / zlib / libpng / STL / CRT）
- 22 类未验证的常见库（MFC / Bink / Lua / AngelScript / Vorbis / Ogg /
  Miles / PhysX / JPEG2000 / LZO / bzip2 / libtiff / Opus / Boost /
  OpenSSL / SQLite / PCRE / FreeType / WMA / DirectShow / DirectSound / D3D8）

**审计结论**：七项全部检出且完整；22 类常见库**全部 0 命中**。

**关键含义（对 Rust 重制有直接价值）**：
- 音频编解码完全外置 IksSnd.dll，EXE 不管音频
- 剧情/脚本是**纯自研格式**，没有嵌入脚本引擎
- 窗口框架是自写 Win32 封装（`CAppFrame`），**不是 MFC**
- D3D8 是系统 DLL（导入表动态链接），`IDirect3DDevice8` 字符串只是接口名常量

**教训：判定「某库不存在」必须用穷举字节搜索，不能靠「找过没找到」。**

### 3.0.23 ★★ 每个模块的 STL 哨兵都不同，且一个模块可能有多套

**这是最容易出错的一项，我错了四次。**

| 模块 | 哨兵 | 说明 |
|---|---|---|
| Iks2DGrp | `0x62123194` `0x6212319C` `0x6212314C` `0x621231F0` `0x621231F8` `0x621230F0` | 第一套（w5-a 实测，5 个 nil + 1 个） |
| Iks2DGrp | `0x621230A0` `0x621230A4` `0x621230A8` `0x621230AC` | **第三套**（wa2 发现，`sub_620843C0` 里 `_Lockit` 初始化） |
| IksBase | `0x62030660` `0x62030668` | 两个不同哨兵，**不能混**（后者是 CMMTimer 的自环化节点） |
| IksApp | `0x620FEEB0` | 33 个函数 |
| Iks3DGrp | `0x100791F0` | 16 个函数 |
| IksSnd / EXE | **无** | 实测无大规模 STL 容器 |

**★ 我踩过的坑：**

| 坑 | 后果 |
|---|---|
| 只用 2 个哨兵 | 漏检率 52%（5 个哨兵只覆盖 2 个） |
| 把 `0x6202D678`/`0x620FB790` 当 STL 哨兵 | 那是 CRT 的 `__sbh` 小区块堆链表头，不是 STL |
| 把 `0x10071438` 当红黑树哨兵 | 那是 CRT 的 `_pthreadlocinfo`/`_ptiddata` |
| 用「自指结构」启发式泛化 | 会命中 CRT 的 per-thread 数据 |

**教训：哨兵必须是模块实测确认过的具体地址，不能用启发式泛化。**
`__sbh` 和 `_ptiddata` 都长得像「自指结构 + -1 + 位图字」。

### 3.0.24 ★★ 导出地址表会被误当虚表

Iks3DGrp 的 `off_1006EDB8` 被当成 121 个虚表之一，实际是 **PE 的
`AddressOfFunctions`**（`NumberOfFunctions = 0x8A = 138`）。

**判据**：整块都是 **rva 编码** + 名字全是 `?装饰名@@`。
（注意 `enc == "rva"` 时槽值已加过 base，不能拿值去比地址范围，要用 enc 标记本身。）

**修后效果**：Iks3DGrp 虚表槽从 623 → **546**（少 77 个伪槽）。

## 3.1 目录划分（**6 个模块**，不是 5 个）

原始 Task 书写的是 5 个，但实测发现 `Iks3DGrp.dll`（1,863 函数）此前被完全遗漏，
而 Battle/SLG 3D 模式正靠它。**建档范围以这 6 个为准**：
`IksBase`、`IksApp`、`IksSnd`、`Iks2DGrp`、`Iks3DGrp`、`GA_chs_window`。

`Iks3DGrp` 没有 `index.json`，函数边界来自 `reverse/ida_asm/Iks3DGrp.dll.asm` 的 `proc near`
（`tools/remap/funclist.py` 已封装此回退逻辑）。

- **机器检索索引（`functions.master.json`）**：每条函数包含 `ea`、`end`、`size`、`old_name`、
  `new_name`、`kind`（business/library/thunk）、`is_lib_ida`、`subsystem`、`pseudo_line`、
  `vtable`、`asm_verified`、`callers`、`callees`、`string_refs`、`rust_status`、`summary`。
- **人类与跨模块文档（`<subsystem>.md` / `CROSS_DLL_BRIDGE.md` / `VTABLES.md`）**：
  画清调用链、实参传递与与当前 Rust 代码的差异点。

## 4. 详细任务书
- 启动时先阅读 `docs/TASK-DSH-全盘汇编建档与函数索引.md` 与 `docs/HANDOFF-下周全盘逆向与修复总账.md`。
### 3.0.25 ★★★ 纯 `ret` 空桩会被虚表兜底「保护」成业务函数

**这是兜底规则的副作用，也是我差点漏掉的一类。**

### 现象

各模块都有一批 1–8 字节的「business」函数，机器码只有：
```asm
c3           ret
c2 0c 00     ret 0Ch
c2 08 00     ret 8
83 c8 ff c3  or eax,-1 ; ret
33 c0 c3     xor eax,eax ; ret
```
后面全是 `90`(nop) 对齐填充，**相邻函数地址严格隔 0x10 对齐**。

实测数量：IksApp **36**、Iks2DGrp **33**、Iks3DGrp **12**、EXE **15**、IksSnd 4。

它们是**虚表里的空实现**（`unimplemented` 桩），移植时对应空 impl，
记进 business 会虚增业务量。

### ★ 我踩的坑：规则写了但没生效

第一版把判定放在 `classify()` 末尾，结果 business 数量**一个都没变**。

**原因**：这些桩全都**在虚表里**，而 classify 开头有安全兜底：
```python
if refs_res or in_vt:
    return "business"      # ← R001 Q4 兜底
```

`in_vt` 先把它们强制归 business，后面的规则永远执行不到。

**修法：纯 ret 判定必须放在兜底之前。**（修完后 IksApp 153→121、Iks2DGrp 857→848）

### 教训

**带「安全兜底」的分类器，新增的排除规则必须检查是否被兜底抢先。**
这类 bug 极其隐蔽：规则逻辑完全正确，但结果毫无变化。

### 检查工具

`tools/remap/verify/blindspot_check.py` —— 主动找分类盲区：
1. 极短(<8B) business
2. 无伪 C 行号的 business
3. 库区间边界 ±256B 内的 business（查区间是否切错）
4. 高扇入(≥20 callers) business（优先建档目标）
5. 域分布

**建议每轮大改规则后跑一次，比等子代理报告更主动。**

### 3.0.26 ★★★ 区间判据的致命前提：必须能独立验证区间两端

**这是我最贵的一次教训（连错两版，误判 343 个业务函数）。**

### 事件

Iks3DGrp 的 libjpeg：
- 第一版用调用图闭包 → `0x1003B7A1..0x1004A0BA`（263 个）
- 第二版扩成三段 → 345 个
- **两版都错**。真实情况：**只有 2 个 proc 引用 jpeg 数据**

决定性证据：120 条 libjpeg 错误字符串**全部只在 `.rdata` 成表，
代码引用数 = 0**。数据表在，代码被链接器丢了 —— 与 EXE 完全一样。

更讽刺的是：我把自己的 D3DX 分派器 `0x1003B9F0`（引 `"DisableD3DXPSGP"`）
当成了 libjpeg。

### 为什么会错

**第一版**：闭包**同时包含 callers 和 callees**。libjpeg 会被业务代码调用
→ 业务代码卷进闭包 → 范围爆炸（实测从 2 个锚点扩散到 888 个 proc，
覆盖整个 DLL）。

**第二版**：子代理说漏了段 2/段 3，它给的 FIX 常量证据我验证 4/4 命中，
就直接扩了三段。**但没验证「那两段里到底有没有 jpeg 代码」**，
只验证了「它在里面找到的常量是真的」。

> **子代理提供的「证据」和它推导的「范围」是两件事。
> 证据成立 ≠ 它划的范围成立。必须分别验证。**

### 规则

**区间判据只有在能独立验证区间两端时才可用。做不到就退回指纹判据。**

| 判据类型 | 可靠性 | 适用 |
|---|---|---|
| 确定性指纹（特定常量/字符串/表引用） | 高 | 首选 |
| 区间 + 两端均有独立证据 | 高 | 大块连续库区 |
| 区间 + 仅一端有证据 | **低** | 不要用 |
| 调用图闭包 | **低** | 会双向扩散，几乎不可用 |

### 试过但不可用的判据（记录避免重复踩）

| 判据 | 为什么不可用 |
|---|---|
| MMX 常量 `0x0080008000800080` | 全 DLL 只出现 **1 次** |
| `lea reg,[reg+reg*2]`（3a 特征） | 全 DLL **280 处**，太常见 |
| 调用图闭包 | 从 2 个锚点扩散到 **888 个 proc** |
| jpeg 错误字符串被引用 | 代码引用数 = **0** |

### 一句话

> **宁可少判（漏剔只是多花工时），不可多判（真业务从此从队列消失）。
> 而且「业务量下降」在统计上看起来像好事，会掩盖错误。**
---

## 4. 终局状态与验收口径（2026-12-08，全部批次清零）

### 4.1 事实层最终分布

```
逐模块求和 10,349 函数（去重 10,347，差值 2 = 跨模块地址碰撞）

kind 分布:
  library   5,430  (52.5%)  不需要移植
  business  3,732  (36.1%)  重写目标
  thunk     1,187  (11.5%)  自动消解
```

运输口径 3,732 个业务函数 **100% 建档**（每模块逐条核对，见
`tools/remap/verify/check_true_coverage.py`）。

### 4.2 ★★★ 验收必须用哪一套口径（血泪教训）

**绝对不要自己写 EA 匹配正则。** 必须复用 `pick_batch.documented_ea()`。

原因（2026-12-08 我亲自踩的坑）：

> 我用 `0x%08X`（8 位补零）去搜文档，worker 写的标题却是
> `#### \`0x40DA30\``（6 位，不补零）。结果误报「29 个业务函数未建档」，
> 实际全部已建档（在 `DONE-ck-e7ffbc1b30bb-EXE-ui_event_ceffect_d3dx8.md`
> 的 L84/L163/L323）。

**这是同类误判的第三次**（前两次见台账 B87 `0x10013B40`、B93 `.x` 加载器）。
共同特征：**自己造了一套匹配/判定逻辑，与主流程的判据不一致。**

正确做法：
```python
import sys; sys.path.insert(0, "tools/remap")
import pick_batch as P
done = P.documented_ea()      # ← 唯一可信口径
```

### 4.3 三个数字必须分清

| 数字 | 含义 | 怎么算 |
|---:|---|---|
| **10,349** | 函数总数 | 六模块 `master.json` **逐模块求和** |
| **10,347** | 去重 EA 数 | 同上但按 EA 去重（差 2 = 碰撞） |
| **3,732** | 业务函数 | `kind == "business"` |
| **3,731** | 队列 EA 数 | `queue.json` 所有批次 eas 并集 |
| **5,794** | 已建档 EA | `documented_ea()`（含正文顺带提及，会多收） |

**「队列 EA 3,731」< 「业务函数 3,732」是因为碰撞的 2 个 EA 只算一次，
不影响覆盖率结论（业务函数 0 个不在队列）。**

### 4.4 跨模块地址碰撞（必须知道）

```
IksBase   0x62001000 .. 0x62024F5C    (925)
IksSnd    0x62041000 .. 0x6205280C    (576)
Iks2DGrp  0x62081000 .. 0x6210A1C6   (2945)
IksApp    0x620E1000 .. 0x620F606E    (662)  ← 完全落在 Iks2DGrp 区间内
Iks3DGrp  0x10001150 .. 0x10065AAD   (1863)
GA_chs    0x00401000 .. 0x004CF98D   (3378)
```

**实际碰撞只有 2 个 EA**（函数起点大部分错开）：

| EA | IksApp | Iks2DGrp |
|---|---|---|
| `0x620E1F00` | 51 B `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0` | 224 B `sub_620E1F00` |
| `0x620E2110` | 284 B `??1CD3DFrame@@UAE@XZ` | 5 B `sub_620E2110` |

**检查工具**：`tools/remap/verify/check_collision.py`（新增模块时必须重跑）。

`documented_ea_by_module()` 已实现模块感知版本，但**未接入主流程** ——
因为只有 77% 的文档能解析出模块标签，接入会大面积误判。

### 4.5 六个模块的剩余量（最终）

```
Iks2DGrp   28/28   剩 0
Iks3DGrp   23/23   剩 0
GA_chs     45/45   剩 0
IksBase    10/10   剩 0
IksApp      6/6    剩 0
IksSnd      6/6    剩 0
```

### 4.6 已知偏差（不影响验收，但要记住）

| 项 | 数量 | 说明 |
|---|---:|---|
| `check_rule_consistency` 待人工复核 | 25 | A 类 6 / B 类 18 / D 类 1 |
| D3DX8 库函数漏判为 business | 7 | 台账 B18 已记录 |
| 像素格式转换器漏判 | 10 | 台账 B78 已记录 |
| Iks3DGrp 不可取证 | 376 | 无伪 C + asm 缺 proc 头；需按符号名重试 |

### 4.7 Iks3DGrp 取证铁律（第三次强调）

**Iks3DGrp 没有伪 C，且具名导出函数在 asm 里以符号名作 proc 头，
地址字符串完全不出现。**

必须按以下顺序：
1. 查 `docs/re_map/01-summaries/Iks3DGrp.md` 拿 `old_name`
2. 按 `old_name` 搜 `<name> proc near`
3. 只有①②都失败才判 `unread`

**实例**：`0x10013B40` 按地址搜 0 命中，按符号名
`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z` 搜到 6 次。

**worker 报 `unread` 前必须声明「已尝试哪几种取证路径」。**

### 4.8 工具链的收尾期死锁（已修，但要记得为什么）

| bug | 原因 | 修法 |
|---|---|---|
| `claim.clean()` 死锁 | 释放条件是「EA 全部建档」，剩 1 个 EA 的批次永不释放 | 加过期出口 |
| `--min-size=3` 挡批 | 收尾批次天然只剩 1~2 个 EA | 自动适配（剩余 ≤10 用 1） |

**共同模式：为解决主力期问题加的效率约束，在收尾期变成硬阻塞。
任何效率约束都必须有「收尾模式」的解除机制。**
---

## 5. 最终验收结果与五层口径（2026-12-08 收尾）

### 5.1 达成状态

```
业务函数总数              3,731
L1 有独立 ### 小节        3,731  (100.0%)   ← 严格口径
L2 仅结构级记录               0  (0.0%)
L0 完全没出现                 0  (0.0%)

事实层：10,349 函数（去重 10,347）
  library   5,430  (52.5%)
  business  3,732  (36.1%)
  thunk     1,187  (11.5%)

流水线六个脚本全部 exit=0
```

### 5.2 ★★★ 五层口径（比单一「有没有 ###」完整）

| 层 | 标准 | 当前 | 完美必需 |
|---|---|---:|---|
| L0 | `master.json` 有记录 | 10,349 | ✅ 已达 |
| L1 | 有独立 `###` 小节 | **3,731 (100%)** | ✅ 已达 |
| L2 | 有实质摘要（非套话） | ~3,400 (91%) | ✅ 必要 |
| L3 | 有证据级别标注 | **93.8%** | ✅ 必要 |
| L4 | 结构信息回填 `enriched.json` | **100% 记录 / 22% 有 key_offsets** | ✅ 已达（记录层面） |
| L5 | Rust 核销 | 151 (4.0%) | ❌ Stage 2 |

**「完美」= L0~L4 全达成。L5 属于移植阶段，不在建档范围。**

### 5.3 ★★★ 九类统计错误（本轮全部踩过，逐条记住）

| # | 类型 | 具体错误 | 解法 |
|---|---|---|---|
| 1 | 匹配 | 8 位补零搜 6 位标题，误报 29 个 | **复用主流程判据** |
| 2 | 匹配 | `\b` 对 `sub_XXXXXXXX` 失效，误报 228 个 | 用 `(?<![0-9A-Za-z])` |
| 3 | 范围 | 只扫 `DONE-*.md`，漏 24 份 LEGACY/OLD | 与主流程同 glob |
| 4 | 匹配 | 用 8 位搜 6 位 | 归一化为 int 比较 |
| 5 | 定义 | 接受宽口径没追问「已建档」测的是什么 | **追问定义** |
| 6 | 视图 | grep 过滤视图当完整指令序列 | 取完整序列再归一化 |
| 7 | 归纳 | 「差 6」三方都错，正解 `N×4` | 大样本验证 |
| 8 | 正则 | wa7 三次正则错误，每次产出假结论 | **报出「N 个」前必须手 grep 样本验证** |
| 9 | **口径** | **把「全量统计」当「缺口统计」（376 个不可取证）** | **报数字必须同时报分子/分母/关系** |

### 5.4 强制规范（必须遵守）

**1. 任何「是否完成」的判断，必须使用产生该状态的那个工具**
```python
import sys; sys.path.insert(0, "tools/remap")
import pick_batch as P
done = P.documented_ea()      # ← 唯一可信口径
```

**2. 任何「N 个缺失/不一致」在报出前，必须先手 grep 一个样本验证正则**
（wa7 自己 3 次、我 4 次都是靠这个发现的）

**3. 任何「N 个 X」的陈述，必须有一个可重跑的脚本产出这个 N**
（wa6 靠记忆数「5 库 6 业务」错了两次）

**4. 任何数字在写进报告前，必须问：分子是什么？分母是什么？它和关心的指标什么关系？**
（376 个「不可取证」实际只有 1 个是业务函数）

**5. 改完文档必须重跑回填管道**
否则 `enriched.json` 落后，结构化存储里是隐形的。
```bash
python tools/remap/extract_summary.py
```

**6. 补档必须同时做事实核验**
```bash
python tools/remap/verify/check_size_claims.py      # 尺寸与 master.json 比对
python tools/remap/verify/check_strict_coverage.py  # 覆盖率
```

### 5.5 收尾工具清单

| 工具 | 用途 |
|---|---|
| `verify/check_true_coverage.py` | 用 `documented_ea()` 口径算覆盖率 |
| `verify/check_strict_coverage2.py` | **L1/L2/L0 三档严格口径** |
| `verify/classify_l2_gap.py` | L2 按 A/B/C/D 证据强度分级 |
| `verify/check_collision.py` | 跨模块 EA 碰撞 |
| `verify/check_size_claims.py` | **文档声称尺寸 vs master.json 真值** |
| `verify/normalize_tags.py` | 证据标签归一化 |
| `verify/gen_doc_index.py` | 建档文档总索引 |
| `extract_summary.py` | MD → `enriched.json` 抽取 |
| `query.py` | 富集数据查询 |

### 5.6 已知偏差（全部是精度问题，无覆盖问题）

| 项 | 数量 | 性质 |
|---|---:|---|
| `check_rule_consistency` 待人工复核 | 25 | 分类精度 |
| D3DX8 库函数漏判为 business | 7 | 分类精度 |
| 像素格式转换器漏判 | 10 | 分类精度（已裁定为库） |
| 跨模块碰撞 EA | 2 | 归属歧义 |
| 无证据标签的建档 | 278 (6.2%) | 文档质量 |
| `key_offsets` 仅 22% | — | 结构化字段稀疏 |

**★ 特别注意：「Iks3DGrp 376 个不可取证」不是偏差也不是缺口 ——
其中只有 1 个是业务函数且已建档，其余 367 个是库代码（不需要建档）。**

### 5.7 Iks3DGrp 取证铁律（第四次强调，最终版）

**Iks3DGrp 没有伪 C，具名导出函数在 asm 里以符号名作 proc 头，地址字符串完全不出现。**

```python
# 正确
i = asm.find('?OpenMObj@CMObjMgr@@QAE?AV?$Handle@UtagModel@@@@PBD@Z proc near')

# 错误（0 命中）
i = asm.find('sub_10008320')      # 具名函数没有这个标签
i = asm.find('10008320')          # 地址串也不出现
```

**顺序**：
1. 查 `docs/re_map/01-summaries/Iks3DGrp.md` 拿 `old_name`
2. 按 `old_name` 搜 `<name> proc near`
3. **只有①②都失败才判 `unread`，并声明已尝试哪几种路径**

**实例**：`0x10013B40` 按地址搜 0 命中，按符号名
`?CheckInside@Triangle@XMath@@UBEHABVVector3@2@@Z` 搜到 6 次。

### 5.8 伪 C 的 `this[N]` 规律（定案）

**`字节偏移 = N × 4`**（Hex-Rays 把 `this` 声明为 `_DWORD*` 的指针算术）

**前提**：只有 `this` 被声明为 `_DWORD*` / `int*` 时成立。
`CGMan *this` 这类有类型指针不适用（直接写字段名，不走 `this[N]`）。

**曾经的三方错误**：
- 我说「差 6」—— 错（不是常数）
- wa6 说「只有第一个成立」—— 配对错了
- wa1 说「差 6，3 个函数验证」—— 样本巧合

**正解**：`N × 4`，6/6 全中，跨函数验证 9 个字段也全中。

---

## 6. Stage 2 审计方法（2026-12-08 新增）

### 6.1 为什么需要 Stage 2

**Stage 1 是「从汇编推语义」，Stage 2 是「拿 Rust 实现去撞原版」。**

**三个批次（56 条差异）推翻了 17 处 Stage 1 结论。**
其中两处如果不纠正，危害极大：
- **Bug #6 的 44.67%** → 会让人把「正确的音量」判成错并"修"坏
- **错误码十六进制** → 会让「存在的错误码」判成「编造的」

### 6.2 ★★★ 三条强制规范（本轮血的教训）

#### 规范 1：看到位运算/常量就下结论前，必须读完整分派结构

**单个 `and` 指令既可能是位域提取，也可能是枚举归一化，汇编层面无法区分。**

**反例 1**：`and eax, 7F000000h` 被判「增益位域」
**真相**：后面紧跟 `cmp 1000000h/2000000h/4000000h` 三值分派 → **是相位枚举**
**最简单的反证**：7 位装不下增益范围 0..4700

**反例 2**：`lea [esi+0x19c]` 被判「累加器」
**真相**：紧接着 `call ??0CMem` → **是 `CMem` 成员对象**

**反例 3**：三个相邻常量 `0.7154/0.0721/0.2125` 被判「顺序是 G/B/R，台账错了」
**真相**：读实际 `fld`/`fmul` 配对后 → `+8→B`、`+4→G`、`+0→R`，**台账语义正确**
**→ 地址相邻 ≠ 语义相邻。常量顺序必须从「谁读它、读到哪个通道」来定。**

#### 规范 2：验证常量必须从原始证据的表示形式反解

**不能拿中间文档的换算结果去验证原始汇编。**

**完整错误链条（三人连环）**：
1. Stage 1 建档代理手算 32 位补码出错：`0xF1FFFFFC` 写成 `0xF200000C`
2. s2-audio 用错的十六进制 grep → 报「0 命中」
3. 主程用同样的错值 grep → 判「错误码不存在，是编造的」

**三个人用同一份错误数据互相验证，得到同一个错误结论。**

**正确做法**：从**十进制**（伪 C 里的原始值）反解十六进制。

#### 规范 3：常量真值必须用 `pefile` 直读数据段

**`reverse/ida_asm/*.asm` 是 capstone 版，不含数据段。**
**凡「常量真值」类问题，只看 asm 永远解不出来。**

```python
import pefile, struct
pe = pefile.PE(r'D:\ga\GA_chs.exe', fast_load=True)
IB = 0x00400000                          # 必须减 imagebase
d  = pe.get_data(0x4D4940 - IB, 4)
f  = struct.unpack('<f', d)[0]           # 小端 float
```

**六个模块的 imagebase：**

| 模块 | imagebase |
|---|---|
| GA_chs.exe | `0x00400000` |
| IksBase.dll | `0x62000000` |
| IksSnd.dll | `0x62040000` |
| Iks2DGrp.dll | `0x62080000` |
| IksApp.dll | `0x620E0000` |
| Iks3DGrp.dll | `0x10000000` |

### ★★★ 6.2.1 逆向对象边界（2026-12-08 新增，见台账 B145）

**`D:\ga\` 下有 10 个 DLL，只有 5 个是原版。**

| 类别 | 文件 | 编译时间 | Linker |
|---|---|---|---|
| 🟢 **原版** | `GA_chs.exe`, `IksBase/Snd/2DGrp/App/3DGrp.dll` | **2002** | **6.0**（VS6） |
| 🔴 **第三方** | `GA.dll`, `gatool.dll`, `menu.dll`, `skip.dll` | **2025** | **18.4**（VS2017+） |

**判别口诀：**

> **imagebase = `0x10000000` 且 0 导出 → 第三方，不建档。**
> **原版 6 个的 imagebase 各不相同，且 `Iks2DGrp` 有 115 个导出。**

**这 4 个第三方 DLL 的身份：**

| 文件 | 身份 | 指纹 |
|---|---|---|
| `GA.dll` | 汉化组启动器 | `GA_config.ini`、QQ 群二维码 URL |
| `gatool.dll` | 外挂 | 明文 **`Hook v9.0 - `**、`MF.dll` |
| `menu.dll` | 汉化组菜单扩展 | 导入 `Iks2DGrp.dll` |
| `skip.dll` | 汉化组跳过工具 | 仅 `KERNEL32`/`USER32` |

**★ 已知的一处证据污染：**

```
GA_chs.exe 数据段含 : GA_config / .ini / CONFIG / CX / REFRESH_RATE
GA_chs.exe 不含     : adv_font          ← ★
GA.dll 含           : GA_config.ini
```

**→ `GA_config.ini` 的 `adv_font=楷体` 是 `GA.dll` 写的，不是原版配置项。**
**→ 「该文件注释 SJIS、值 GBK 的混杂现象」也很可能是汉化工具造成的，不能当原版行为证据。**

**★ asm 里没有 ≠ 不存在。**
s2-adv 把 `0.005` 标 `❓`（不是「不存在」）是**正确做法**：
「capstone 版 asm 不含数据段，`0.005` 只来自伪 C 派生，按 B70 只能标 ❓」。

### 6.3 另一个高频错误：数行数当数元素

**`db` 会折行，按行数数元素会出错。**

| 错误结论 | 真相 | 我的错误来源 |
|---|---|---|
| `MsgProc` 表 2 有 255 项 | **136 项** | 数了 `db` 的行数（每行 4 个值） |
| `MsgProc` 三表共 255 项 | **17 + 136 + 52 = 205** | 同上 |

**正确做法**：
- 看 IDA 的 `; switch N cases` 标注（最可靠）
- 或用 `pefile` 读原始字节自己数

### 6.4 差异单的四要素（来自维护者 R003）

1. **判定状态**：`✅ 一致` / `⚠️ 差异` / `❌ 缺失`（另可加 `❓ 存疑`）
2. **原版实证**：模块 + 函数 EA + 关键汇编 / 结构体偏移 / 常量真值（**必须核对 `.asm`，严禁仅凭伪 C**）
3. **Rust 现状**：精确到文件路径 + 函数/行号范围
4. **行为差异摘要**：一句话，原版做什么 vs Rust 当前做什么

### 6.5 ★ 判定口径：「合理简化」vs「真实缺失」

**不要问「Rust 少实现了什么」，要问「原版的哪个可观测行为在 Rust 里做不到」。**

可观测 = 玩家能看到 / 听到 / 测到的。

| 案例 | 判定 | 理由 |
|---|---|---|
| 滚轮被等同于 PageUp/PageDown | ❌ **真实缺失** | 玩家能感觉到滚动量不同 |
| `vtable[29]` 桥不存在（winit 直接处理） | ✅ **合理简化** | 玩家不可观测 |
| `CMusic` 门面不存在（只是转发 `CDS::`） | ✅ **合理简化** | 玩家无感 |
| 用 `Vec<String>` 代替 `100 × 516 B` 定长数组 | ✅ **合理简化** | 玩家无感，且避开原版 `wsprintfA` 溢出缺陷 |
| `CD3DFrame::ConfirmDevice` 硬编码 `return 1` 没有对应 | ✅ **合理简化** | 不做能力筛选，wgpu 不需要 |
| `SetListnerParams` 拼写错误被"修正" | ✅ **不算错误** | 只是命名 |

### 6.6 差异单的读法（给维护者）

1. **先看 `⚠️ 差异` 和 `❌ 缺失`**，`✅ 一致` 快速扫过
2. **每条都回 `reverse/ida_asm/` 核对一遍** —— 审计员可能读错
3. **优先处理「可观测行为」类**，内存分配器差异这类不影响玩家的可推迟
4. **差异单与实测冲突时以实测为准**，但请告知 —— Stage 2 已证明审计员会犯错

---

## 7. 三路取证通道（2026-12-08 新增）

### 7.1 为什么需要三路

Stage 2B 期间，我在「模式工厂 case 归属」上**连续两轮判错**（B148 → B149 修正），
根因是**只用一种取证方式**：先读 capstone 导出的 asm，再写脚本按固定窗口提取。

**单一证据源无法自我证伪。** 现在有三路：

| 通道 | 工具 | 延迟 | 强项 | 弱项 |
|---|---|---|---|---|
| **① 静态导出** | `reverse/ida_asm/*.asm` + `rg` | **26 ms** | 全量检索、模式匹配 | **无数据段**、无结构信息 |
| **② Hex-Rays 伪 C** | `reverse/ida_pseudo/*.c` | 0（已导出） | 可读性最高、带修饰名 | 一次性快照，可能过期 |
| **③ Ghidra 无头** | `tools/ghidra_query.py` | 20–30 s | **独立反编译器**、自动识别库函数 | 慢，要起 JVM |
| **④ idalib 直连** | `tools/ida_query.py` | 15–25 s | 只读、不依赖 GUI、**`eval` 逃生舱** | 慢 |

**★★ 定位：① 用于日常检索；② 用于读逻辑；③④ 只在「结论存疑」时做独立复核。**

### 7.2 Ghidra 无头模式（本轮建成）

**环境（`[ASM-VERIFIED]`）：**

```bash
export JAVA_HOME="C:/Program Files/Microsoft/jdk-25.0.2.10-hotspot"
# 系统默认 java 是 1.8，Ghidra 12.2 起不来；必须用 JDK 21+
```

- Ghidra：`D:\ghidra_12.2_PUBLIC`
- 项目：`D:\ga_work_ghidra\GAproj`（**路径不能以 `.` 开头**，否则
  `Path element starting with '.' is not permitted`）
- 6 个二进制已全部导入：`GA_chs.exe` / `IksBase` / `IksSnd` / `Iks2DGrp` / `IksApp` / `Iks3DGrp`

**首次建项目（每个二进制一次）：**

```bash
python tools/ghidra_query.py init --binary D:/ga/GA_chs.exe
```

**查询：**

```bash
python tools/ghidra_query.py dec    --prog GA_chs.exe --addr 0x41B240
python tools/ghidra_query.py dis    --prog GA_chs.exe --addr 0x405C70 --count 40
python tools/ghidra_query.py data   --prog GA_chs.exe --addr 0x4D43D8 --count 20
python tools/ghidra_query.py xrefs  --prog GA_chs.exe --addr 0x4D43D8
python tools/ghidra_query.py vtable --prog GA_chs.exe --addr 0x4D45EC --count 24
```

**注意：同一项目不能被两个进程同时打开**（`LockException`）。
批量查询要串行跑。

### 7.3 idalib 直连（本轮建成）

```bash
python tools/idalib_query.py dec   --db D:/ga/GA_chs.exe.i64 --addr 0x405C70
python tools/idalib_query.py dis   --db D:/ga/GA_chs.exe.i64 --addr 0x405C70 --max-insn 60
python tools/idalib_query.py data  --db D:/ga/GA_chs.exe.i64 --addr 0x4D43D8 --size 160 --kind pair
python tools/idalib_query.py xrefs --db D:/ga/GA_chs.exe.i64 --addr 0x4D43D8
```

**必须用 `F:\python311`（3.11）**；且需 `IDADIR=D:\idapro91`。

### 7.4 ★★★ 不要高估 Ghidra 的优势

**我一度以为「Ghidra 能给出 C++ 类名，IDA 不能」——错了。**

`reverse/ida_pseudo/*.c` 的文件头里**早就有修饰名**：

```c
/* ===== ?SetLastError@CDS@@ABEXH@Z ===== */
/* 62041000..6204100A  10 B */
void __thiscall CDS::SetLastError(CDS *this, int a2)
```

**Ghidra 的真实优势只有三条：**

1. **反编译器实现不同** —— 真正的价值，可独立证伪 Hex-Rays
2. **自动识别库函数**（Ghidra 显示 `strcmp`，IDA 导出显示占位符）
3. **免导出直接读内存/xref**

**速度上 Ghidra 慢 1000 倍**（26 ms vs 20-30 s），**绝不能替代 `rg`。**

### 7.5 ★★★ 工具只有一个入口：`ida_query.py`

**`tools/` 曾堆到 43 个脚本，属于典型的技术债。已收敛为「三入口模型」：**

| 需求 | 用哪个 | 说明 |
|---|---|---|
| **单点查询**（一个函数/一个地址/一个表） | `tools/ida_query.py` | **主力**，10 个子命令 + `eval` 逃生舱 |
| **批量导出**（全库反编译 / 函数清单） | `tools/ida_decompile.py` / `tools/ida_dump.py` | 产出 `ida_pseudo/*.c`、`functions.master.json` |
| **第二意见**（结论存疑时的独立复核） | `tools/ghidra_query.py` | 起 JVM，20–30 s，只在存疑时用 |

**`tools/ida_query.py` 的能力（不要重复造）：**

```bash
python tools/ida_query.py <目标> funcs              # 函数列表
python tools/ida_query.py <目标> exports            # 导出表
python tools/ida_query.py <目标> imports            # 导入表
python tools/ida_query.py <目标> strings --min 4    # 字符串
python tools/ida_query.py <目标> xrefs 0x401000     # 交叉引用
python tools/ida_query.py <目标> disasm 0x401000 --count 40
python tools/ida_query.py <目标> decompile 0x401000
python tools/ida_query.py <目标> callgraph 0x401000 --depth 2
python tools/ida_query.py <目标> eval "任意 Python"   # ★ 逃生舱
```

**★ `eval` 是逃生舱：任何一次性需求都用它，不要落盘成新脚本。**

### 7.6 ★★★ 写新工具前必须先查

**我本轮就因为没先 `ls tools/`，重写了一个功能更差的 `idalib_query.py`，
而 `ida_query.py` 早就存在且更强。纯属浪费。**

> **写任何新工具之前，先 `find tools -name '*.py' | sort`（★ 必须递归，
> 不能只看 `tools/` 顶层）+ `rg '<需求关键词>' tools/`。
> 现有工具能做 → 用现有工具；能做一部分 → 扩展现有工具；
> 只有确实做不到才新建。**

**★ 血泪：我第一次清理时只看了 `tools/*.py`（32 个），
漏了 `tools/remap/` 下 179 个 —— 其中 90 个是下划线一次性脚本。
「只看一层」和「表边界靠肉眼定」是同一类错误。**

**这条与「表边界」是同一类错误：没先确认已有结构边界就动手。**

### 7.7 ★★★ 表 / switch / 枚举必须双反编译器交叉验证

> **凡涉及「表 / switch / 枚举」的结构性结论，
> 必须用两个独立反编译器（Hex-Rays + Ghidra）交叉验证后才能写进台账。**

**原因**：单个反编译器的输出会因「扫描窗口边界」而误读。
B148 的 case 0 判错，就是因为脚本用 `F[i:i+40]` 固定窗口，
窗口越过 case 边界抓到了相邻分支的构造函数。
**换一个反编译器（不同的分派识别算法）能立刻暴露这类错误。**
