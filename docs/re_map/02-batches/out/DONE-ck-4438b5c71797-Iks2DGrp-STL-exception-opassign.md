# 批次 4438b5c71797 · Iks2DGrp · 「anim」实为 STL `::exception` 赋值运算符（库代码，域标签错误）(content_key=4438b5c71797)

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B005（会漂移，仅记录，不作文件名）
- content_key: 4438b5c71797
- 模块: Iks2DGrp
- 功能域: **anim（原判，错误）→ 实为 MSVC6 STL 的全局 `::exception::operator=`**
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:56:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。数据源全部是仓库内本地静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c` + `reverse/ida_pseudo/Iks2DGrp.index.json`
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（含 `COLLAPSED FUNCTION` 声明、`.rdata` vftable 符号）
- 未做 Rust 侧对照；文中名字是**本文件内的描述，未落库**。

## ★ 结论先行：这是**真实存在的 STL 库函数**，不是 thunk，`anim` 标签是噪声

三层定性，逐个给证据。

### 第一层：函数**确实存在**（不是假函数头，也不是导入桩）

伪 C：

```c
/* 620A058F..620A05AE  31 B */
exception *__thiscall exception::operator=(exception *this, struct exception *a2)
{
  if ( this != a2 ) { sub_620A05AE(this); exception::exception(this, a2); }
  return this;
}
```

`index.json` 的交叉验证（相邻 5 项，起止 EA 严丝合缝、无重叠、无空洞）：

```
620A04EC..620A0508  28 B  sub_620A04EC
620A0508..620A0545  61 B  ??0exception@@QAE@ABQBD@Z
620A0545..620A058F  74 B  ??0exception@@QAE@ABV0@@Z      ← 拷贝构造
620A058F..620A05AE  31 B  ??4exception@@QAEAAV0@ABV0@@Z  ← 本 EA（operator=）
620A05AE..620A05C4  22 B  sub_620A05AE                   ← exception::~exception
620A05C4..620A05D1  13 B  ?what@exception@@UBEPBDXZ
```

→ **`(ea, end)` 是 `0x620A058F..0x620A05AE`，31 B，与伪 C 注释完全一致；
且它不等长于任何 `jmp ds:__imp_*`（那类固定 6 B），也不是"落在上一个块中间"的假头。**
所以：**它是真实函数**，我最初报的 "NO ASM PROC" 是**我的解析器缺陷**，不是函数不存在。

**为什么 asm 里没有 `proc near`**：IDA 对这块做了 COLLAPSE。
`reverse/ida_asm/Iks2DGrp.dll.asm` 第 59002–59005 行附近：

```
sub_620A04EC    endp
; [0000003D BYTES: COLLAPSED FUNCTION exception::exception(char const * const &)]   ← 0x3D = 61 B
; [0000004A BYTES: COLLAPSED FUNCTION exception::exception(exception const &)]      ← 0x4A = 74 B
; [0000001F BYTES: COLLAPSED FUNCTION exception::operator=(exception const &)]      ← 0x1F = 31 B ★
; =============== S U B R O U T I N E =======================================
sub_620A05AE    proc near
```

三行 COLLAPSED 的字节数 `0x3D / 0x4A / 0x1F` **精确等于** index.json 里
`0x620A0508..0x620A0545`(61B) / `0x620A0545..0x620A058F`(74B) / `0x620A058F..0x620A05AE`(31B)。
**三连对，铁证。**

### 第二层：它属 STL 库，**但命名空间是全局 `::exception`，不是 `std::exception`**

这一点我一开始写错了，靠 asm 的 vftable 修饰名纠正：

| 符号 | 修饰名 | 命名空间 |
|---|---|---|
| 基类 `exception` | `??_7exception@@6B@` | **全局 `::exception`** |
| `logic_error` | `??_7logic_error@std@@6B@` | `std::logic_error` |
| `length_error` | `??_7length_error@std@@6B@` | `std::length_error` |
| `out_of_range` | `??_7out_of_range@std@@6B@` | `std::out_of_range` |

即 MSVC6 / Dinkumware STL 的经典布局：**`std::logic_error` 等派生自全局 `::exception`**，
`::exception` 本身不在 `std` 里。所以本 EA 的正确名字是 **`::exception::operator=(::exception const&)`**。
（我在 `2616244afa59` 那批里把 `sub_620A05AE` 记作 `std::exception::~exception` 也不够精确，
应是 `::exception::~exception`；那条已交付，此处更正，不改旧文件。）

实现语义（伪 C + asm 双证）：`this != a2` 时先调 `sub_620A05AE` —— 它把 vtable 重挂回
`??_7exception@@6B@` 并 `free(this[1])` 释放消息缓冲（asm 第 59025 行 `mov dword ptr [ecx], offset ??_7exception@@6B@`
+ `cmp dword ptr [ecx+8],0` / `call sub_6209E820`），再 `::exception::exception(this, a2)` 就位拷贝构造。
**"先自毁、再重建"是 MSVC6 STL 异常类赋值的标准实现。**

### 第三层：`anim` 域标签是纯噪声

本 EA 与动画无任何关系：不碰时间轴、不碰关键帧、不碰插值，函数体只做"释放+重建"。
`anim` 是 pick_batch 按邻域/批次猜出来的。**猜错的域标签比留空更有害** ——
会让主程按"动画模块"排移植顺序，实际这个 EA 完全不需要移植（STL 自带）。

## 函数明细

### `0x620A058F` — `::exception::operator=(::exception const &)`
- **大小**: 31 B（`0x620A058F..0x620A05AE`）
- **摘要**: MSVC6 STL 全局 `::exception` 的赋值运算符。`this != a2` 时先调
  `::exception::~exception`（`sub_620A05AE`：重挂 `??_7exception@@6B@` vtable 并释放
  `this[1]` 的消息缓冲、清 `this[2]`），再用 `::exception::exception(::exception const&)`
  就位拷贝重建，返回 `this`。标准库代码，**无需移植**。
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`
  - **存在性**：`index.json` 记录 `ea=0x620A058F, end=0x620A05AE`（31 B），与伪 C 注释 `31 B` 一致；
    相邻条目首尾相接无重叠，排除"假函数头"
  - **非导入桩**：asm 的 `; Imports from ...` 各区段（`IksBase.dll`/`KERNEL32`/`GDI32`/`USER32`/`ole32`/`ADVAPI32`）
    **均无** `exception` 相关符号；且长度 31 B ≠ 导入桩的固定 6 B
  - **块体未展开**：asm 有 `; [0000001F BYTES: COLLAPSED FUNCTION exception::operator=(exception const &)]`，
    `0x1F = 31 B` 精确对应；同组另两行 `0x3D`(61B)/`0x4A`(74B) 也精确对应相邻两个 `??0exception` 条目
  - **类归属**：asm 中 `??_7exception@@6B@`（无 `@std@@`）⇒ 全局命名空间；
    `sub_620A04EC proc near ; DATA XREF: .rdata:const exception::\`vftable'↓o` ⇒ 同类族的 scalar deleting dtor
- **调用者**: 无静态 `call` 调用者（C++ 隐式调用；asm 该 COLLAPSED 区段无 `CODE XREF`）
- **置信度**: high（**"是 `::exception` 的赋值符、属 STL 库"= high；"属 anim 业务"= 错误，已推翻**）

## 批次小结

- **已确认 1 / 存疑 0**（唯一 EA 已定性）
- **本批是纯业务吗：不是。业务量 0** —— 唯一 EA 是 MSVC6 STL 的 `::exception::operator=`，
  库代码（且是标准库自带，移植时直接用编译器 STL 即可）。

- **★ 方法学更正（对我前几批的自我纠错，请主程一并采纳）**

  我在 `2616244afa59` / `341f3b09e1db` 里用「asm 里能否找到 `proc near` … `endp`」
  作为函数存在性的判据。**本批证明该判据有漏**：

  | 情况 | asm 表现 | 我的旧判据 | 真相 |
  |---|---|---|---|
  | 常规函数 | `name proc near` … `endp` | 存在 ✅ | 存在 |
  | **COLLAPSED 函数** | 仅 `; [NN BYTES: COLLAPSED FUNCTION name]` | **误报 "NO ASM PROC"** ❌ | **存在** |
  | 导入桩 | 无块；符号在 `; Imports from` 的 `extrn` 里 | 误报 "NO ASM PROC" ❌ | 存在（`jmp ds:[IAT]`，6 B） |
  | 假函数头 | 区段起点落在上一块**中间** | — | 不存在 |

  **建议主程落成的正确判据**（我已用本批三连 COLLAPSED 字节数验证可行）：
  ```
  1. 以 index.json 的 (ea, end) 为唯一存在性来源（IDA 自己导出的函数表，最权威）
  2. 到 asm 定位 ea，识别三种标记：
     a) "<name> proc near"                      → 可逐条反汇编
     b) "; [NN BYTES: COLLAPSED FUNCTION <name>]" → 存在但块体未展开；用 NN 与 (end-ea) 对账
     c) 符号在 "; Imports from <DLL>" 的 extrn 里 → IMPORT-THUNK，剔除（非业务、非本模块库）
  3. 伪 C 注释的 "NN B" 与 (end-ea) 不一致时，以 index.json 为准
  ```

- **★ `pick_batch` 本次的两个问题**：
  1. **thunk 判据仍漏 COLLAPSED**：判据靠 `proc near` 判"非函数/thunk"，
     而 COLLAPSED 区段**永远没有 `proc near`**。本批 `0x620A058F` 既没被当 thunk 剔除，
     也没被正确识别，而是带着错误域标签进了队列。
     → 应改为读伪 C 的 `// attributes: thunk` **与** asm 的 `COLLAPSED FUNCTION` 双通道。
     （上一批 `e12644bef5c3` 我报的是 `jmp ds:[IAT]` 型 thunk 漏判；本批是 COLLAPSED 型漏判。
     **两类合起来才是完整的 thunk 判据**。）
  2. **`anim` 域标签是猜的，且猜错**。建议：域标签无法确定时写 `unknown`，
     不要按地址邻域推测。错误的域标签会误导移植排期。

- **需要主程跟进**：
  1. 采纳上面的三通道判据（proc near / COLLAPSED / Imports-extrn），它同时解决
     `e12644bef5c3`（导入桩漏判）与 `4438b5c71797`（COLLAPSED 漏判）两个批次的假阳性。
  2. **STL 异常类族的完整清单**（跨两批汇总，建议合成一条库记录）：
     | EA | 符号 | 我归档在哪批 |
     |---|---|---|
     | `0x620A0508` | `??0exception@@QAE@ABQBD@Z`（`::exception` ctor） | 漏（不在任何批 EA 列表） |
     | `0x620A0545` | `??0exception@@QAE@ABV0@@Z`（拷贝 ctor） | 漏 |
     | **`0x620A058F`** | **`??4exception@@QAEAAV0@ABV0@@Z`（operator=）** | **本批** |
     | `0x620A05AE` | `::exception::~exception` | `2616244afa59` |
     | `0x620A05C4` | `?what@exception@@UBEPBDXZ` | `2616244afa59` |
     | `0x620A04EC` | `::exception` scalar deleting dtor | `2616244afa59` |
     | `0x620A05D1` | `??1type_info@@UAE@XZ` | 漏 |
     | `0x620A05FA` | `??_Gtype_info@@UAEPAXI@Z` | `2616244afa59` |
     | `0x620A0616/0631/064D` | `??8/??9type_info`、`?before@type_info` | 漏 |
     | `0x6209EFAB` 等 | `std::logic_error` 族（12 个） | `2616244afa59` |
     → 建议把标"漏"的 6 个补进同一条 STL 异常库记录，避免后续批次再逐个碰。
  3. 更正我在 `2616244afa59` 里的命名：`sub_620A05AE` / `sub_620A04EC` 应记作
     **全局 `::exception`** 的析构/scalar deleting dtor，不是 `std::exception`。
     旧文件已交付，我不改；请主程入索引时按本条更正。
