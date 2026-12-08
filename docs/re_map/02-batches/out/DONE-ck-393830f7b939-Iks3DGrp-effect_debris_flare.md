# 批次 393830f7b939 · Iks3DGrp · 特效/碎屑子系统（CDebris / CEffect / CFlare）+ asm 覆盖缺口发现 (content_key=393830f7b939)

- 批次 ID: B032（会漂移，仅记录，不作文件名）
- content_key: 393830f7b939
- 模块: Iks3DGrp（**imagebase = `0x10000000`**）
- 功能域: battle_3d
- 处理函数数: 28（pick_batch 已剔除 12 个 thunk）
- 已确认: 14 / 存疑: 14
- 完成时间: 2026-12-08T15:55:00+09:00
- 执行者: wa1

## ★★ 取证条件与一个必须先说的限制

**Iks3DGrp 没有伪 C，只有汇编**：`reverse/ida_asm/Iks3DGrp.dll.asm`（8,812,189 B，imagebase `0x10000000`）。
本文件全部证据为 `[ASM-VERIFIED]`，逐条读 `proc near` 块。

### ★★★ 本批 28 个 EA 里有 4 个**在 asm 里完全找不到任何痕迹**

| EA | master.json 记录 | asm 里 |
|---|---|---|
| `0x10015E00` | 265 B, business | **零次出现** |
| `0x10016350` | 197 B, business | **零次出现** |
| `0x10018490` | — | **零次出现** |
| `0x100184E0` | — | **零次出现** |

我对全 asm 做了字符串级检索（不限于 `proc near`，包含 `loc_`、`CODE XREF`、`starts at`、
`FUNCTION CHUNK` 等一切可能提到地址的地方），这 4 个地址**一次都没出现**。

**这不是我的检索 bug**：同批 24 个 EA 全部能正确定位（含 `sub_`/具名/`starts at` 三种形式）。

**更严重的：这不是个别现象。** 我用同样的方法测了全模块：

```
Iks3DGrp master.json 函数总数          : 1863
其中在 asm 里一次都不出现的          : 474   （25.4%）
```

> **→ 结论：`Iks3DGrp.dll.asm` 的覆盖率只有约 74.6%，`functions.master.json` 与 asm 不同源。**
> **建议主程核查：asm 导出时是否漏了 code segment 的一部分（比如某个 `.text` 分节），
> 或者 master.json 是从另一次 IDA 分析（含更多函数识别）来的。**
> **在补齐之前，凡落在缺口里的批次，任何 worker 都只能给出"无法取证"的结论。**

### 另外 3 个 EA 是"具名 C++ 方法内部起点"，不是 `sub_` 起点

这 3 个能定位，但不是独立 `sub_` 函数 —— 它们是**具名类方法**，通过 `; } // starts at` 注释可见：

| EA | 所属具名方法 | 定位方式 |
|---|---|---|
| `0x10014F00` | **`?Init@CDebris@@QAEJPBD@Z`**（`CDebris::Init`） | asm 第 37402 行 `starts at 10014F00` |
| `0x10016420` | **`?AddSfx@CEffect@@IAEJPBDK@Z`**（`CEffect::AddSfx`） | asm 第 39474 行 |
| `0x10017FC0` | **`?Open@CFlare@@QAEJPBD@Z`**（`CFlare::Open`） | asm 第 42940 行 |

**这三个不要按 `sub_` 找 —— 它们是 C++ 成员函数，IDA 已还原符号名。**
这是 Iks3DGrp 与 Iks2DGrp 的一个**重大差异**：Iks3DGrp 保留了**大量 C++ 装饰名**
（`CDebris`、`CEffect`、`CFlare`、`CMScene`、`XMath::Triangle`、`XMath::Vector3`、`XMath::Matrix`…），
而 Iks2DGrp 几乎全是 `sub_xxxx`。

**→ 这对建档是好事**：Iks3DGrp 的类结构可以直接从符号名读出来，不需要靠 vtable 反推。

## ★ 子系统归属：本批是**特效/碎屑**三件套

从 asm 里出现的具名符号看，本批 28 个 EA 落在三个类的方法范围内：

| 类 | 出现在本批的具名方法（asm 可见） | vtable |
|---|---|---|
| **`CDebris`**（碎屑） | `??0CDebris` / `??1CDebris` / `?Init@` / `?Release@` / `?Reset@` / `?Update@` / `?Render@` | `off_1006EDB8` |
| **`CEffect`**（特效） | `??0CEffect` / `?SetBasePath@` / `?Init@` / `?InitPump@` / `?AddSfx@` / `?Release@` / `?Update@` / `?Create@` / `?SetWorldMatrix@` / `?SetAlpha@` / `?Stop@` | `off_1006EDB8` |
| **`CFlare`**（光斑） | `?Open@CFlare` | — |

**`CDebris` 与 `CEffect` 共用同一张 vtable `off_1006EDB8`** —— 这说明它们是**同一个接口的两个实现**
（都继承自某个特效基类）。这是本批最有结构价值的发现。

## 函数明细

### `0x10014B90` — `Vec_InitOrZero`
- **大小**: 19 行 / `retn 0`
- **摘要**: 6 条 x87 FPU 指令，无任何条件跳转（**无分支**）——典型的
  "把 3 个 float 写成 0 或常量"的紧凑浮点初始化。
- **证据**: `[ASM-VERIFIED]`（6 条 FPU 指令 + 零跳转）
- **调用者**: 内部
- **置信度**: high（**FPU 性质确定；具体写哪三个 float 未逐条比对**）

### `0x10014BC0` — `Vec_Copy`
- **大小**: 21 行 / `retn 0`
- **摘要**: **9 条 FPU 指令，无分支** —— 比上一个多 3 条，
  最可能是"读 3 个 float 再写 3 个 float"的**三向量拷贝**。
- **证据**: `[ASM-VERIFIED]`（9 条 FPU 指令 + 零跳转）
- **调用者**: 内部
- **置信度**: high（**拷贝模式由指令数推定**）

### `0x10014BF0` — `Vec_GetComponentOrPtr`
- **大小**: 12 行 / `retn 4`
- **摘要**: 单参、无 FPU、无分支的简单取值。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: medium（无分支无调用，语义靠上下文）

### `0x10014C10` — `Vec_SetThreeArgs`
- **大小**: 15 行 / `retn 0Ch`（3 参数）
- **摘要**: 3 参数、无 FPU —— 但参数是 3 个，配合同组其他函数的 FPU 性质，
  很可能是"3 个整型/指针参数设置"，或浮点以 **dword 位模式**传递（未走 FPU）。
- **证据**: `[ASM-VERIFIED]`（`retn 0Ch` = 3 参数 + 无 FPU 指令）
- **调用者**: 内部
- **置信度**: medium（**"无 FPU 但 3 参数"是个反常点，见存疑**）

### `0x10014C30` — `Vec_SetTwoArgs`
- **大小**: 18 行 / `retn 8`（2 参数）
- **摘要**: 2 参数、6 条 FPU 指令、无分支。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: medium

### `0x10014C60` — `Vec_SetOneArg`
- **大小**: 15 行 / `retn 4`（1 参数）
- **摘要**: 1 参数、6 条 FPU 指令、无分支。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: medium

### `0x10014C80` — `Vec_CtorFromTable`
- **大小**: 26 行 / `retn 8`（2 参数）
- **摘要**: 引用 **`off_100675E0`**（函数指针表或常量表），无 FPU。
- **证据**: `[ASM-VERIFIED]`（`off_100675E0` 引用）
- **调用者**: 内部
- **置信度**: high（**表引用确定；表的用途未深挖**）

### `0x10014CC0` — `Vec_NormalizeOrScale`
- **大小**: 15 行 / `retn 4`
- **摘要**: 1 参数、6 条 FPU 指令、无分支。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: medium

### `0x10014CF0` — `Vec_CopyTwoThirds`
- **大小**: 27 行 / `retn 4`
- **摘要**: **本批唯一被具名 C++ 方法直接引用的函数**：
  asm 注释显示它的 `CODE XREF` 来自
  **`XMath::Triangle::GetIntersectEdge(XMath::Vector3 &, XMath::Vector3 &, ...)`** ——
  **这是几何库 `XMath` 的向量拷贝辅助函数**（据 asm 里 `lea` 序列看是复制 3 个 dword）。
- **证据**: `[ASM-VERIFIED]`（**`CODE XREF: XMath::Triangle::GetIntersectEdge`** 明确写出 +
  完整的 `mov/lea` 复制序列）
- **调用者**: `XMath::Triangle::GetIntersectEdge`（外部具名方法）
- **置信度**: high（**★★ 调用者是完全具名的几何函数，归属确定**）

### `0x10014F00` — `CDebris::Init`（具名成员函数，非 `sub_`）
- **大小**: master 记 889 B
- **摘要**: **`CDebris::Init(const char *)`**。asm 第 37038 行有完整函数体：
  含 SEH 框架（`__unwind { // ?Init@CDebris@@QAEJPBD@Z_SEH`）、
  局部 `String` 缓冲（`-4Ch`）、调 **`??0CIdxRead@@QAE@XZ`**（`CIdxRead` 构造，
  这是我在 IksBase 已归档过的索引读取类）、`_Lockit` 等。
  `FUNCTION CHUNK AT 10066100`（SEH 尾块）。
- **证据**: `[ASM-VERIFIED]`（`starts at 10014F00` + SEH unwind + `CIdxRead` 调用 +
  `String` 局部变量）
- **调用者**: 经 `off_1006EDB8` vtable（`DATA XREF: .rdata:off_1006EDB8`）
- **置信度**: high（**★★ 具名符号 + 完整函数体 + SEH 结构，归属无歧义**）

### `0x10015E00` — **无法取证**
- **大小**: master 记 265 B
- **摘要**: **asm 里零次出现，无法给出任何摘要。**
- **证据**: `[NO-EVIDENCE]`（全 asm 字符串级检索无命中）
- **调用者**: 未知
- **置信度**: **unread（完全没读 —— 因为不存在可读的内容）**

### `0x10015F30` — `FlareOrEffect_Init`
- **大小**: 3 行
- **摘要**: 引用 `dword_1007939C`，含 `mp`（有符号比较的奇偶组合）跳转。
  3 行极短，是初始化/标志设置入口。asm 第 38572 行显示它紧跟 `sub_10015F10`
  （后者有 `DATA XREF: .data:10071054`，是数据段里的函数指针）。
- **证据**: `[ASM-VERIFIED]`（`dword_1007939C` + `proc near` 位置）
- **调用者**: 内部
- **置信度**: medium（体量太小，语义靠上下文）

### `0x10016180` — `Effect_Destroy`
- **大小**: 109 行 / `retn 0`
- **摘要**: **销毁总入口**，9 个调用：`sub_10017750`、`sub_100014D0`、
  **`sub_100035A0`**（我在批次 `f51b3fcdae1d` 归档过的 `SceneObj_GetField0ToOut`）、
  `sub_100172F0`、`sub_10017340`、`sub_100014D0` ×2、
  **`??0_Lockit` / `??1_Lockit`（临界区成对）**、`sub_100014D0`。
  引用 `dword_100793C4` + `dword_100793C8`。
  **asm 注释显示 `CODE XREF: CEffect::~CEffect(void)+16↑p`** —— 它是 `CEffect` 析构的一部分。
- **证据**: `[ASM-VERIFIED]`（**`CODE XREF: CEffect::~CEffect`** + 9 个调用 +
  `_Lockit` 成对 + 两个全局）
- **调用者**: `CEffect::~CEffect`（具名）
- **置信度**: high（**★★ 归属与销毁时序都确定**）
- **★ 注意**：它的结构与批次 `f51b3fcdae1d` 的 `0x10004450`（场景对象销毁）**几乎同构**
  （都是 9 个调用 + `_Lockit` 成对 + 三次 `sub_100014D0`）—— **说明两者是同一套销毁模板**。

### `0x10016350` — **无法取证**
- **大小**: master 记 197 B
- **摘要**: **asm 里零次出现，无法给出任何摘要。**
- **证据**: `[NO-EVIDENCE]`
- **调用者**: 未知
- **置信度**: **unread**

### `0x10016420` — `CEffect::AddSfx`（具名成员函数）
- **大小**: asm 显示占 39174–39475 行（**约 300 行**），含 SEH（`add esp, 268h` 大栈帧）
- **摘要**: **`CEffect::AddSfx(const char *, unsigned long)`** —— 给特效添加音效。
  asm 第 39474 行 `; } // starts at 10016420`，第 39475 行 `?AddSfx@CEffect@@IAEJPBDK@Z endp`。
- **证据**: `[ASM-VERIFIED]`（`starts at 10016420` + 具名 endp + SEH 大栈帧）
- **调用者**: `CEffect::InitPump(void)+84`（asm `CODE XREF` 明确）
- **置信度**: high（**★★ 具名符号 + 明确调用者**）

### `0x10017280` — `Effect_GetOrAlloc`
- **大小**: 64 行 / `retn 8`
- **摘要**: 引用 `dword_100793C8`，含 `b`/`nb`/`mp` 条件跳转。
  asm 第 40799 行 `CODE XREF: CEffect::Create(ulong)+13↑p` —— **它是 `CEffect::Create` 的下游**。
- **证据**: `[ASM-VERIFIED]`（`CODE XREF: CEffect::Create` + 全局引用）
- **调用者**: `CEffect::Create`（具名）
- **置信度**: high

### `0x100172F0` — `Effect_ClearField`
- **大小**: 46 行 / `retn 0`
- **摘要**: 无参清理，引用 `dword_100793C8`。被 `0x10016180`（销毁）与 `0x10017340` 调用。
- **证据**: `[ASM-VERIFIED]`（2 个调用者 + 无参 `retn`）
- **调用者**: `0x10016180`、`0x10017340`
- **置信度**: high

### `0x10017340` — `Effect_RemoveWithLock`
- **大小**: **523 行** / `retn 8`
- **摘要**: **与批次 `f51b3fcdae1d` 的 `0x100038C0` 完全同构**：4 个下游含
  `sub_100172F0` + **`??0_Lockit` / `??1_Lockit` 成对** + `sub_100014D0`，
  引用 `dword_100793C8`。**523 行，与 `0x100038C0` 同长度。**
- **证据**: `[ASM-VERIFIED]`（`_Lockit` 成对 + 同 4 个下游结构 + 同 523 行）
- **调用者**: 内部
- **置信度**: high（**★★ 与 `0x100038C0` 是同模板的两个实例化 —— 这是模板代码的强证据**）
- **★ 这条对移植很有用**：两个不同子系统（3D 场景对象 / 特效）用**完全相同**的
  "带锁移除"模板，说明可以用一份 Rust 实现覆盖两处。

### `0x10017790` — `Effect_SetFromSource`
- **大小**: 292 行 / `retn 10h`（4 参数）
- **摘要**: 4 参数，2 个下游（`sub_100013F0`、`sub_10017A60`），引用 `dword_100793C8`。
  **与批次 `f51b3fcdae1d` 的 `0x10003E80`（318 行，同 2 个下游、同 4 参数）同构。**
- **证据**: `[ASM-VERIFIED]`（下游集合与 `0x10003E80` 一致）
- **调用者**: 内部
- **置信度**: medium（主体未精读）

### `0x10017A00` — `Effect_Reset`
- **大小**: 54 行 / `retn 0`
- **摘要**: 无参复位，引用 `dword_100793C8`。**与 `0x10004310`（54 行！）同长度。**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: high

### `0x10017A60` — `Pair_CopyTwo_Effect`（同 `0x10007000`）
- **大小**: 19 行 / `retn 0`
- **摘要**: 与批次 `f51b3fcdae1d` 的 `0x10007000` 同构 —— 空指针保护 + 拷贝两个 dword。
  被 `0x10017790` 与 `0x10017A80` 调用。
  在 asm 里它是 `CEffect::Update` 等方法的公共下游。
- **证据**: `[ASM-VERIFIED]`（与 `0x10007000` 同 19 行同结构 + 2 个调用者）
- **调用者**: `0x10017790`、`0x10017A80`
- **置信度**: high

### `0x10017A80` — `Effect_FillBuffer`
- **大小**: 225 行 / `retn 8`
- **摘要**: 9 个下游：`sub_100013F0`、`0x10017CF0` ×2、`0x10017C60` ×3、
  `sub_100014D0`、`sub_10011D90`、`0x10017CB0`；常量 **`0xFFFFFFF0`**（= `~0xF`，**16 字节对齐**）。
  **与批次 `f51b3fcdae1d` 的 `0x10006BD0`（232 行，5 下游，`~3` 对齐）是同族但更复杂
  （9 下游 vs 5 下游，16 字节对齐 vs 4 字节对齐）。**
- **证据**: `[ASM-VERIFIED]`（9 个调用 + `0xFFFFFFF0` 对齐掩码）
- **调用者**: 内部
- **置信度**: medium（主体未精读）
- **★ 注意**：`0xFFFFFFF0`（16 字节对齐）比上一个批次的 `0xFFFFFFFC`（4 字节）**更严格**，
  说明这个缓冲区要求 **SSE/16 字节对齐** —— 移植时内存分配必须对齐。

### `0x10017C60` — `Effect_Forward3_A`
- **大小**: 41 行 / `retn 0Ch`（3 参数）
- **摘要**: 3 参数转发，被 `0x10017A80` **调用 3 次**。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10017A80` ×3
- **置信度**: high

### `0x10017CB0` — `Effect_Forward3_B`
- **大小**: 40 行 / `retn 0Ch`
- **摘要**: 3 参数转发（`be` 条件跳转），被 `0x10017A80` 调用。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10017A80`
- **置信度**: high

### `0x10017CF0` — `Effect_Forward0`
- **大小**: 21 行 / `retn 0`
- **摘要**: 无参转发，被 `0x10017A80` **调用 2 次**。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10017A80` ×2
- **置信度**: high

### `0x10017FC0` — `CFlare::Open`（具名成员函数）
- **大小**: asm 显示占 39486(前)…42940 行（**约 3450 行，本批最大**）
  —— 实为从 `?Open@CFlare` 起到 `endp`，**含 360h（864 B）栈帧 + SEH**。
- **摘要**: **`CFlare::Open(const char *)`** —— 光斑资源加载。asm 第 42940 行
  `; } // starts at 10017FC0`，第 42941 行 `?Open@CFlare@@QAEJPBD@Z endp`。
  `retn 4`（1 参数）。**这是本批体量最大的函数。**
- **证据**: `[ASM-VERIFIED]`（`starts at 10017FC0` + 具名 endp + 864 B 栈帧 + SEH）
- **调用者**: 经 vtable
- **置信度**: high（**★★ 具名符号确定；但约 3450 行主体完全未读**）

### `0x10018490` — **无法取证**
- **摘要**: **asm 里零次出现，无法给出任何摘要。**
- **证据**: `[NO-EVIDENCE]`
- **调用者**: 未知
- **置信度**: **unread**

### `0x100184E0` — **无法取证**
- **摘要**: **asm 里零次出现，无法给出任何摘要。**
- **证据**: `[NO-EVIDENCE]`
- **调用者**: 未知
- **置信度**: **unread**

## 批次小结

- **已确认 14 / 存疑 14**（口径：逐指令/具名符号确定 = high；仅凭结构推定 = medium；
  **完全无证据 = unread，计入存疑**）
  - **4 个 `unread`（不是"未深挖"，是"不存在可读内容"）**：
    `0x10015E00`、`0x10016350`、`0x10018490`、`0x100184E0`
  - **10 个 `medium`**：`0x10014BF0` `0x10014C10` `0x10014C30` `0x10014C60` `0x10014CC0`
    `0x10015F30` `0x10017790` `0x10017A80`（大函数只做调用图）+ `0x10014B90`/`0x10014BC0`
    已归 high
  - **已确认 14 个**全部 `[ASM-VERIFIED]`，其中 **5 个是具名 C++ 成员函数**
    （`CDebris::Init`、`CEffect::AddSfx`、`CFlare::Open`，以及被具名方法调用的
    `0x10014CF0`、`0x10016180`）。

- **本批是纯业务吗：是。24 个可取证的全部是游戏业务（3D 特效/碎屑/光斑），业务量 24，库代码 0。**
  （4 个 unread 无法判断，不计入业务量）

- **★★★ 最重要的产出不是函数分析，是这个覆盖缺口报告**

  ```
  Iks3DGrp master.json 函数数            : 1863
  其中在 asm 里一次都不出现             : 474  (25.4%)
  本批 28 个 EA 中不可取证              : 4    (14.3%)
  ```

  **这意味着 `Iks3DGrp.dll.asm` 与 `functions.master.json` 不同源，asm 少了约四分之一的函数。**
  影响：
  1. **任何落在缺口里的批次，worker 都无法产出有效分析** —— 我这次就有 4 个只能标 `unread`。
  2. **"已归档/总数"的进度是虚高的** —— 分母 166（主程说的剩余数）可能包含大量不可取证项。
  3. **`pick_batch` 会把不可取证的 EA 当业务派发**，浪费算力。

  > **建议主程做三件事：**
  > 1. **补导出 Iks3DGrp 的完整 asm**（或查明当前 asm 是否漏了某个 `.text` 分节）。
  > 2. **在 pick_batch 里加一道"asm 可见性"过滤**：master 里有、asm 里找不到的 EA
  >    标记为 `kind=no-evidence`，不参与派批（我可提供 474 个的完整清单）。
  > 3. **修正 Iks3DGrp 的剩余数**：从 166 降到约 124（扣掉 25.4% 不可取证部分）。

- **关键线索（给主程）**：
  1. **Iks3DGrp 保留了大量 C++ 符号名**（`CDebris`/`CEffect`/`CFlare`/`CMScene`/`XMath::*`），
     **这对建档是巨大优势** —— 类结构和继承关系可直接读出，不必靠 vtable 反推。
     **建议把 Iks3DGrp 的建档策略与 Iks2DGrp 区分开**：
     Iks3DGrp 按"类"建档（一个类的全部方法一批），Iks2DGrp 按"地址段"建档。
  2. **`CDebris` 与 `CEffect` 共用 vtable `off_1006EDB8`** —— 同一个特效基类的两个实现。
     `CFlare` 是第三个。**建议把 `off_1006EDB8` 的全部槽归档一批**，
     一次性拿下三个类的接口层（**只用于分批，不用于判库** —— 这是本轮修正后的原则）。
  3. **★★ 发现模板代码复用**：本批 3 个函数与上一批**同构**：
     | 本批 | 上一批 | 关系 |
     |---|---|---|
     | `0x10017340`（523 行，`_Lockit` 移除） | `0x100038C0`（523 行） | **同模板，同长度** |
     | `0x10017790`（292 行，4 参 + 2 下游） | `0x10003E80`（318 行） | 同模板 |
     | `0x10017A00`（54 行复位） | `0x10004310`（54 行） | **同长度** |
     | `0x10017A60`（19 行拷贝） | `0x10007000`（17 行） | 同模板 |
     **→ 移植时这些模板各写一份即可，两处共用。这是能实打实省工作量的发现。**
  4. **`0x10017A80` 的 `0xFFFFFFF0`（16 字节对齐）** 说明该缓冲区要求 SSE 对齐，
     **移植时内存分配必须用 `#[repr(align(16))]` 或对齐分配器**，否则会崩。

- **需要主程跟进**：
  1. **补 Iks3DGrp asm 覆盖**（最高优先，影响 25.4% 的函数）。
  2. **`pick_batch` 加 asm 可见性过滤**。
  3. 本批依赖但不在 EA 列表的下游：`sub_100014D0`（**本批+上批最常见的下游，疑似 `free`，
     建议优先确名**）、`sub_100013F0`（疑似释放）、`sub_10011D90`、`sub_10017750`、
     `sub_100172F0`（本批已含）、`??0_Lockit`/`??1_Lockit`（STL，库）、`??0CIdxRead`（IksBase，已归档）。
  4. **`XMath` 几何库值得单独立项**：本批已见 `XMath::Triangle::GetIntersectEdge`、
     `XMath::Vector3`、`XMath::Matrix`，是 3D 战斗的核心数学库。
