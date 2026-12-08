# B104 · IksBase · size-class 池分配器 + CTimeCounter 双实现 (content_key=2fb2fe8109d3)

- 批次 ID: B104
- content_key: 2fb2fe8109d3
- 模块: IksBase
- 功能域: 队列标注 `memory`；**实测为自研池分配器（核心）+ `CTimeCounter` 两套计时实现 + CRT 剔除物**
- 处理函数数: 35
- 已确认: 34 / 存疑: 1
- 完成时间: 2026-12-08T12:52:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- 35 个 EA 全部读函数体；对关键 vtable/常量回查 `.data`/`.rdata` 定义

---

## ★★★ 核心：`sub_6200DBE0` 池分配器 —— 6 级台阶（不是 5 级）

**任务书说「≤0x20/≤0x40/≤0x200/≤0x800/≤0x1000 阶梯」——实测是 6 级，且超限回退 CRT `malloc`。**

### `0x6200DBE0` — 池分配分派器 (`sub_6200DBE0`)
- **大小**: 138 B
- **摘要**: 自研 size-class 池分配入口。按请求尺寸分派到 6 个专属池，任一池失败或尺寸 >0x4000 则回退 CRT `malloc`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14286–14323`，伪 C 完整呈现六级 if 链：

| 尺寸区间 | 分派函数 | 级 |
|---|---|---|
| `Size <= 0x20` (32) | `sub_6200DD00` | 1 |
| `Size <= 0x40` (64) | `sub_6200DDA0` | 2 |
| `Size <= 0x200` (512) | `sub_6200DE40` | 3 |
| `Size <= 0x800` (2048) | `sub_6200DEF0` | 4 |
| `Size <= 0x1000` (4096) | `sub_6200DFA0` | 5 |
| **`Size <= 0x4000` (16384)** | **`sub_6200E050`** | **6（任务书遗漏）** |
| 其余 / 任一级失败 | **`malloc(Size)`** | 回退 |

- **调用者**: `CIdxRead::CIdxRead(CIdxRead const&)` 等**全库大量**（`OpenIPF`、`LoadToCMem`、`CMem::Alloc`、STL 结点分配、`UnInstallIPFProc` 全部经此）
- **置信度**: high
- **★ 修正任务书**：第六级 `0x4000` 确实存在（`if (Size <= 0x4000) { result = sub_6200E050(Size); ... }`）。**池的最大尺寸是 16 KB，不是 4 KB。**
- **★ 回退语义**：`if (result) return result;` 后直接 `return malloc(Size);` —— 即**池耗尽时静默回退 CRT 堆**。移植时必须保留这个双层语义，否则大尺寸或池满时会失败而原版能成功。

### `0x6200DC70` — 池释放 (`sub_6200DC70`)
- **大小**: 110 B
- **摘要**: 池释放分派。依次用 5 个「是否属于该池」的判定函数试探，命中则释放；都不命中则视作 CRT `malloc` 块，转 `sub_62017455`（`free` 封装）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14327–14339`：
  ```
  if (lpMem
   && sub_6200DD40(lpMem)   // 级1 归属判定
   && sub_6200DDE0(lpMem)   // 级2
   && sub_6200DE90(lpMem)   // 级3
   && sub_6200DF40(lpMem)   // 级4
   && sub_6200DFF0(lpMem))  // 级5
  {
      if (sub_6200E0A0(lpMem))   // 级6
          sub_62017455(lpMem);   // ◄ CRC free 回退
  }
  ```
- **调用者**: `.text:62001040`、`CIpfRead::CloseIPF`、`CMem::Free`、`UnInstallIPFProc`、`CLog` 等
- **置信度**: high（控制流）/ **medium**（短路语义，见下）
- **★ 必须提请注意的语义疑点**：按上述 `&&` 链，**只有当 5 个「归属判定」全部返回真值时才会继续**。而「归属判定」按命名是「该指针属于此池则真」。一个指针不可能同时属于 5 个池。因此字面解读会得出「永远不释放」，显然不符合事实（该函数被用于释放并正常工作）。

  合理解释有两种，本批**无法判定是哪一种**：
  - (a) 这些 `sub_6200DD40`/`DDE0`/... 实际是「**不属于**本池则返回真」的否定式判定（IDA 命名误导）；
  - (b) 它们是「尝试释放，返回是否需要继续」的链式尝试。

  我把这点标为本批**唯一存疑处**，见小结。**不编造结论。**

### 相关配套（本批 EA 外，但为理解上下文必须记录）

池的 6 个分派函数 `sub_6200DD00`/`DDA0`/`DE40`/`DEF0`/`DFA0`/`E050` 与 6 个判定函数 `sub_6200DD40`/`DDE0`/`DE90`/`DF40`/`DFF0`/`E0A0` **均不在本批 35 个 EA 内**，属后续批次。本批只覆盖分派器与释放器本体。

从 `sub_6200DD00` 可窥见池结构（伪 C `14352–14359`）：
```
if (a2 > 0x20 || !*(_DWORD *)(this + 32)) return 0;
EnterCriticalSection((LPCRITICAL_SECTION)(this + 4));
v3 = *(_DWORD *)(this + 32);
```
→ **每个池对象自带一把临界区（`+4` 起）**，空池标志在 `+0x20`。即**每级池独立加锁**，不是全局一把锁。这与任务书说的「`lea ecx,<静态 pool 全局>`」一致。

---

## `CTimeCounter` 两套计时实现（12 个，真业务）

发现**两组各 6 项虚函数表**，是同一接口的两种硬件计时后端：

### vtable `off_62026310`（6 项，QueryPerformanceCounter 后端）
| 槽 | EA | 大小 | 摘要 |
|---|---|---|---|
| `+0x08` | `0x6200D3B0`（**不在本批**） | 83 B | 高精度计时（`PerformanceCount` + `qword_62030670` 频率） |
| `+0x0C` | `0x6200D410`（不在本批） | — | — |
| `+0x10` | `0x6200D460`（不在本批） | — | — |
| `+0x14` | `0x6200D4A0`（不在本批） | — | 引用 `flt_62026328` |
| `+0x18` | `0x6200D500`（不在本批） | — | 引用 `flt_62026328` |
| `+0x1C` | `0x6200D570`（不在本批） | — | — |

> **本批 EA 未覆盖 `off_62026310` 的 6 个实现**，只有其构造 `sub_6200D390`（`0x6200D390`）在本批。
> 这解释了为什么 `sub_6200D390` 与 `sub_6200D5B0` 的伪 C **完全同构**（都是 `this[2..7]=0` + 装 vtable），差别只在 `*this = off_62026310` vs `off_6202632C`。

### vtable `off_6202632C`（6 项，timeGetTime 后端）——**本批全部覆盖**

**槽位从 vtable 索引 0 起算**（`off_6202632C+0` = 索引 0）。已用导出函数尾跳交叉验证（见下）。

| vtable 偏移 | 索引 | EA | 大小 | 摘要 | 置信度 |
|---|---|---|---|---|---|
| `+0x00` | 0 | `0x6200D5D0` | 55 B | **`Start`**：`timeGetTime()*0.001` 存 `+8`；累加 elapsed 到 `+0x10`；`+0x18` 清零 | high |
| `+0x04` | 1 | `0x6200D610` | 71 B | `Reset` 类：`v=timeGetTime()*0.001` 写 `+8`、`+0x10`；若 `+0x18 != 0` 也写 `+0x18` | high |
| `+0x08` | 2 | `0x6200D660` | 45 B | **`Stop`**：写 `+8`、`+0x18` | high |
| `+0x0C` | 3 | `0x6200D690` | 69 B | **`GetTime`**：`+0x18==0` 时返回 `now − this[2]`，否则 0.0 | high |
| `+0x10` | 4 | `0x6200D6E0` | 82 B | **`GetElapsedTime`**：`+0x18!=0` 返回 0.0；否则更新 `+8` 并返回 `now − 上次`（delta） | high |
| `+0x14` | 5 | `0x6200D740` | 35 B | **`GetAbsoluteTime`**：纯 `return timeGetTime() * 0.001;` | high |

### ★ 与 B107 交叉验证：**完全一致，无冲突**

导出函数的尾跳与上表逐一对上（汇编实证）：

| 导出符号 | 尾跳指令 | 落在 |
|---|---|---|
| `?Start@CTimeCounter@@QAEXXZ` | `jmp dword ptr [eax]` | `+0x00` → `sub_6200D5D0` ✓ |
| `?Stop@CTimeCounter@@QAEXXZ` | `jmp dword ptr [eax+8]` | `+0x08` → `sub_6200D660` ✓ |
| `?GetTime@CTimeCounter@@QAEMXZ` | `jmp dword ptr [eax+0Ch]` | `+0x0C` → `sub_6200D690` ✓ |
| `?GetElapsedTime@CTimeCounter@@QAEMXZ` | `jmp dword ptr [eax+10h]` | `+0x10` → `sub_6200D6E0` ✓ |
| `?GetAbsoluteTime@CTimeCounter@@QAEMXZ` | `jmp dword ptr [eax+14h]` | `+0x14` → `sub_6200D740` ✓ |

**B107 报的 `+8=Stop / +0xC=GetTime / +0x10=GetElapsedTime / +0x14=GetAbsoluteTime` 全部正确。**
本批的 vtable 实体（`off_6202632C`）与导出函数尾跳**双向印证、无任何矛盾**。

> 自查说明：我在本批初稿中曾误把 vtable 索引从 `+0x08` 起算，据此错判「`+0x14` 是 elapsed、`+0x1C` 才是绝对时间」，并一度写成与 B107 冲突。**该结论错误，已撤回**。正确映射即上表 —— 6 项虚表从索引 0 排到 5，最大偏移 `+0x14`。

### 其余 2 个计时辅助
- **`0x6200D5B0`**（55 B）— vtable `off_6202632C` 版的构造：`this[2..7]=0`，`*this = off_6202632C`。与 `0x6200D390`（装 `off_62026310`）成对。
- **`0x6200D740`** — 见上表（已在 vtable 内，不重复计）。

### `0x6200D320` — 简单指针拷贝 (`sub_6200D320`)
- **大小**: 17 B
- **摘要**: `if (a1) *a1 = *a2; return a1;` —— 判空后单 dword 拷贝。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13766–13773`。
- **调用者**: `sub_6200C740+0x68`（`_Tree` insert）
- **置信度**: high

### `0x6200D350` — 高精度频率初始化 (`sub_6200D350`)
- **大小**: 60 B
- **摘要**: `QueryPerformanceFrequency` 取频率存入全局 `qword_62030670`；失败则置 0。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13786–13802`。
- **调用者**: `sub_6200D340`（thunk）
- **置信度**: high
- **★ 重要**: `qword_62030670` 就是 `off_62026310` 那套 QPC 计时器的频率来源。B108 我在数据区见过 `qword_62030670 dq 0 ; DATA XREF: sub_6200D350+1A↑w` —— **此处闭环**：它由本函数初始化。

### `0x6200D390` / `0x6200D5B0` — 两个计时器构造
见上，分别装 `off_62026310` / `off_6202632C`。
- **调用者**: `CTimeCounter::CreateTimer(CTIMECOUNTER_TYPE)`（`0x6200D390+` 与 `0x6200D5B0+` 均被它调用）
- **置信度**: high
- **重要**: `CreateTimer` 按枚举 `CTIMECOUNTER_TYPE` 选择哪一套 —— 即**运行时可切 QPC / timeGetTime 两种后端**。

### `0x6200D930` — `.data` 初始化项 (`sub_6200D930`)
- **大小**: 10 B
- **摘要**: 极小 CRT 初始化桩，地址挂在 `.data:6202B014`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14179–14183`（10 B 块），汇编 `DATA XREF: .data:6202B014↓o`。
- **置信度**: medium（函数体过短，无独立语义）

---

## 剔除物（15 个，非业务）

| EA | 身份 | 依据 |
|---|---|---|
| `0x6200DCE0` | `_DllMain@12` | 导出名即 `DllMain`，仅 `OutputDebugStringA` |
| `0x620161A0` / `0x620161C0` | CRT 桩（19/12 B） | 挂在 `sub_6200E640` 的 DATA XREF |
| `0x620162F9` | CRT 桩（100 B） | 被 `std::_Xlen(void)+0x3F` 调用 |
| `0x620163E0` | `std::logic_error` 拷贝构造 | `EXC` 标记，`vftable=&std::logic_error::vftable` |
| `0x620164B3` | `std::length_error` 构造 | `EXC` |
| `0x6201659B` | `std::length_error` 变体 | `EXC` |
| `0x620166DB` | CRT 桩（12 B） | 被 `unknown_libname_6` 调 |
| `0x620176C7` | CRT 桩（16 B） | 无 XREF |
| `0x6201817D` | `fputc` 包装 | 被 `sub_620184DF` 调 |
| `0x620184DF` | `putchar` 包装 | 转 `sub_6201817D` |
| `0x620184F0` | `putchar` 转发 | 转 `sub_620184DF` |
| `0x62018931` | `exception` 清理 helper | `??_7exception@@6B@` |
| `0x620189F3` | `type_info` 辅助桩（11 B） | 紧邻 `type_info::~type_info` |
| `0x6201A537` | `_strrchr` 邻接桩 | 被 `sub_6201A564` 调 |
| `0x6201B7EC` / `0x6201BA48` / `0x6201BA9F` / `0x6201BCEC` / `0x6201BE10` | SBH 堆管理族 | 全部在 `__sbh_*` 邻域 |
| `0x6201F75D` / `0x6201F773` | `__ld12cvt` 族（long double） | 与 `__ld12told` 邻接 |

> **合计 20 个剔除物**（上表含 20 行，`0x6201B7EC` 行含 5 个）。业务 15 个。

---

## 批次小结

- **已确认 34 / 存疑 1**（存疑项：`sub_6200DC70` 的 `&&` 短路语义，见上）
- **本批是纯业务吗：不是。** 35 个 = **15 个真业务**（池分配器 2 + `CTimeCounter` 实现 11 + QPC 频率 1 + 指针拷贝 1）+ **20 个剔除物**（CRT/SBH/异常/字长转换/SBH）。

- **★ 关键线索（最高价值）**：
  1. **池分配器是 6 级台阶，最大 16 KB**（`0x20/0x40/0x200/0x800/0x1000/0x4000`），**不是任务书写的 5 级**。第六级 `sub_6200E050` 确凿存在。
  2. **超限/池满静默回退 `malloc`**。这是双层分配策略，移植必须保留。
  3. **每级池有独立临界区**（池对象 `+4` 处），不是全局一把锁 → 高并发下不同 size-class 不互相阻塞。
  4. **`CTimeCounter` 有两套后端**（QPC `off_62026310` / `timeGetTime` `off_6202632C`），由 `CreateTimer(CTIMECOUNTER_TYPE)` 运行时选择，各 6 个虚槽。
  5. **`qword_62030670` = QPC 频率**，由 `sub_6200D350` 初始化。这是 B108 数据区里那个 `dq 0` 的用途闭环。
  6. **`timeGetTime() * 0.001`** 是 `off_6202632C` 全套的公共时间换算（`dbl_62026348 = 0.001`）。与 B107 报的 `flt_6202630C = 1000.0` 互为倒数 —— **两套计时器用不同刻度常量，移植别混用**。

- **需要主程跟进**：
  1. **★ `CTimeCounter` 虚槽映射已双向印证，无需复核**：本批 vtable `off_6202632C` 实体（6 项，索引 0–5）与导出函数尾跳（`Start→[eax]`、`Stop→[eax+8]`、`GetTime→[eax+0Ch]`、`GetElapsedTime→[eax+10h]`、`GetAbsoluteTime→[eax+14h]`）**完全一致**。B107 的结论正确，`CMMTimer` 时间基准链无需修正。
  2. **`sub_6200DC70` 的 `&&` 链语义需确认**：按字面 5 个「归属判定」全真才释放，逻辑上不可能。请主程结合 6 个判定函数（`0x6200DD40`/`DDE0`/`DE90`/`DF40`/`DFF0`/`E0A0`，**均不在本批**）的实际返回值确定是「属于则真」还是「不属于则真」。**我不编造。**
  3. **补派池的 12 个核心函数**（6 分派 + 6 判定），否则池分配器只知分派表不知池结构。
  4. **修正任务书**：池级数 5 → **6**，最大尺寸 4 KB → **16 KB**。
  5. **域标注**：queue 标 `memory` 本批**基本准确**（15 个业务里 2 个是真内存分配器，11 个是计时器）。建议拆为 `memory-pool` + `timer`。
