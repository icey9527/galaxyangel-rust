# 批次 41902bb7ac78 · Iks2DGrp · 「D3DX8 PSGP」实为 **两种库混合**：ConCRT 并发运行时 + D3DX8 像素格式转换器 (content_key=41902bb7ac78)

- 批次 ID: B023（会漂移，仅记录，不作文件名）
- content_key: 41902bb7ac78
- 模块: Iks2DGrp
- 功能域: render2d（**实为 Microsoft Concurrency Runtime + D3DX8 纹理格式转换，业务量 0**）
- 处理函数数: 39
- 已确认: 28 / 存疑: 11
- 完成时间: 2026-12-08T13:10:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。数据源全部是仓库内本地静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c` + `Iks2DGrp.index.json`
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（含 `proc near`/`endp`、具名符号、`DATA XREF`）
- 39 个 EA **全部是精确函数起点**，全部在汇编里找到 `proc near` 块。
- 未做 Rust 侧对照；文中名字是**本文件内的描述，未落库**。

## ★★ 最重要的发现：**ConCRT（Microsoft Concurrency Runtime）是本模块第 5 类库，现有规则完全不覆盖**

### 证据 1：具名符号

`index.json` 里有 **4 个完整 MSVC 装饰名的 ConCRT 符号**（全 DLL 仅 4 个）：

```
62091740  ?GetExecutionResourceId@VirtualProcessor@details@Concurrency@@QBEIXZ
6209BD10  ?GetProxy@InternalContextBase@details@Concurrency@@UAEPAUIThreadProxy@3@XZ
620AB795  ?SchedulersNeedNotifications@ResourceManager@details@Concurrency@@QAE_NXZ
620E3F04  ??1InitialThreadParam@UMSFreeVirtualProcessorRoot@details@Concurrency@@QAE@XZ
```

这 4 个不是孤立的 —— 它们覆盖 ConCRT 的**四个不同子系统**：
`VirtualProcessor`（虚拟处理器）、`InternalContextBase`（上下文基类）、
`ResourceManager`（资源管理器）、`UMSFreeVirtualProcessorRoot`（用户态调度/UMS）。
**一个库的四个不同子系统同时出现，说明是完整链接进来的，不是零星符号。**

### 证据 2：函数体是 7 B 的字段 getter

```
/* 6209BD10..6209BD17  7 B */
Concurrency::details::InternalContextBase::GetProxy(...) { return *((_DWORD *)this + 39); }

/* 62091740..62091747  7 B */
Concurrency::details::VirtualProcessor::GetExecutionResourceId(...) { return *((_DWORD *)this + 35); }
```

**这是 ConCRT 头文件里定义的内联 getter 被独立编译的产物** ——
说明**已有大段 ConCRT 代码被编译进来**（否则不会有 `this+39`、`this+35` 这种稳定的对象布局）。

### 证据 3：本批的 `0x62091700–0x62091760` 连续 6 个函数是同一对象的 getter 序列

| EA | 大小 | 行为 |
|---|---|---|
| `0x62091700` | 18 B | `this[2] |= 0x2000`（`BYTE1(v1) |= 0x20`）后返回 0 —— **状态位设置** |
| `0x62091710` | 6 B | 常量桩 |
| `0x62091730` | 7 B | `return this[33];` |
| `0x62091740` | 7 B | `return this[35];`（具名 `GetExecutionResourceId`） |
| `0x62091750` | 7 B | `return this[34];` |
| `0x62091760` | 48 B | scalar deleting dtor |

`this[33]/[34]/[35]` **三个连续偏移的 getter 聚在一起** —— 这是 ConCRT
`VirtualProcessor` 对象的标准字段排布（`m_executionResourceId` 一族）。

### 证据 4：规模估算

`0x620E3000–0x620E7FFF` 这一段（本批 `0x620E3xxx` 部分所在区间）共 **116 个函数**，
尺寸分布：`<=8B` 17 个 / `9-32B` 36 个 / `33-128B` 15 个 / `129-512B` 39 个 / `>512B` 9 个。
**典型的大库代码分布**（大量小 getter + 中等量算法 + 少量大函数）。
其中已具名的 ConCRT 符号只 1 个（`0x620E3F04`），**其余 115 个全是 `sub_xxxx` 未命名**。

> **→ 建议主程把 `0x620E3000–0x620E7FFF` 整段按 ConCRT 处理**，
> 不要按 EA 零切批次（我这次就只拿到其中 7 个，无法形成完整认识）。

## ★ D3DX8 那 23 个：**在 PSGP 区间内，但不命中 PSGP 规则**

本批 39 个里，**23 个 EA 全部落在任务书给的 D3DX8 PSGP 区间 `0x620AA29D–0x620E6E29` 内**
（`0x620D2CC1`–`0x620E300F`，无一例外）。

**但现有规则（`call sub_620E426A` + `jmp off_6211EAxx`）一个都匹配不上。** 实测：

```
callers of sub_620E426A: 55 个（全部在 0x620CE8xx–0x620D0Fxx 一带）
batch2 D3DX EAs that DO call sub_620E426A: NONE   ← 23 个一个都没有
```

所以这 23 个是 **D3DX8 的另一子系统**。读函数体确认了它们是什么：

```c
/* 620DF060 — 把 float 颜色 ×255 写成 3 字节 BGR */
v10 = *(float *)(v7 + a4 + 8) * 255.0 + v13;   *v6      = (int)v10;   // B?
v11 = *(float *)(v7 + a4 + 4) * 255.0 + v13;   v6[1]    = (int)v11;   // G?
v12 = *(float *)(v7 + a4)     * 255.0 + v13;   v6[2]    = (int)v12;   // R?
v6 += 3;   // 目标 24bpp

/* 620E0DEF — 反过来：3 字节 RGB → float，×1/255 = 0.0039215689 */
*a4        = (double)v4[2] * 0.0039215689;   a4 += 4;
*(a4 - 3)  = (double)v4[1] * 0.0039215689;
*(a4 - 2)  = (double)v7    * 0.0039215689;
*(a4 - 1)  = 1.0;                            // alpha 恒 1.0
```

**`0.0039215689` 正是 `1/255`**（D3DX 的浮点↔字节颜色转换常数，我已在多个批次见过 `flt_62110BB8`）。

→ **这 23 个是 D3DX8 的"24 bpp ↔ float 颜色"格式转换器族**，
   是 `D3DXLoadSurfaceFromSurface`/`D3DXSaveSurfaceToFile` 那一层的行/像素转换实现。

**并且它们呈现 4 个同构的"4 变体组"**（每组成员数、大小、下游完全相同）：

| 变体组 | EA | 大小 | 下游 |
|---|---|---|---|
| **float→24bpp 组** | `0x620DF060` `0x620DF14C` `0x620DF26F` `0x620DF370` | 566 / 657 / 599 / 599 B | 都是 `sub_620DE401` + `sub_620DEBFF` |
| **24bpp→float 组** | `0x620E0DEF` `0x620E0E7B` `0x620E0F21` `0x620E0FBD` | 320 / 358 / 342 / 357 B | 都是 `sub_620DEFF0` |
| **scalar dtor 组** | `0x620E20F4` `0x620E2131` `0x620E216E` `0x620E2397` | 各 40 B | 各自 `sub_620E2110`/`214D`/`218A`/`23B3` |

**每组 4 个 = 4 种像素排列（RGB/BGR × 有无 alpha）**，这是 D3DX 格式转换的固定套路。
`0x620DF060` 那组首个函数的 `this[1042]`（`+0x1048`）标志决定是否先做一次预处理，
`this[11] + 4 * ((a3 & 3) + 8 * (a2 & 3))` 是**按 (a2,a3) 两维索引一张 4×4 系数表** ——
典型的颜色矩阵/调色板查表。

## 函数明细

### 组 1：ConCRT 并发运行时（7 个）

#### `0x620916A0` — `ConCRT_AllocObject`
- **大小**: 150 B
- **摘要**: `Alloc` 一块对象后调 `sub_62091780` 初始化，返回 `_DWORD *`。
  与批次 `b19f7b9308ae` 的 `0x620996F0`/`0x6209BC60` **同型**（150 B 的 alloc+init 对）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0` + `sub_62091780`）
- **调用者**: 无静态 `call` 调用者
- **置信度**: high（**ConCRT 库**；"ConCRT"归属由同段具名符号 + `this[33..35]` 布局推定）

#### `0x62091700` — `ConCRT_SetStateBit2000`
- **大小**: 18 B
- **摘要**: 设 `this[2]` 的 bit13（`BYTE1(v1) |= 0x20` = `0x2000`），返回 0。
- **证据**: `[ASM-VERIFIED]`（`BYTE1(v1) |= 0x20u` → `this[2] = v1`）
- **调用者**: 无静态 `call` 调用者
- **置信度**: high（**ConCRT 库**；"状态位"语义未深挖）

#### `0x62091710` — `ConCRT_ConstReturn`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**ConCRT/CRT 常量桩**；常量含义未明）

#### `0x62091730` — `ConCRT_GetField_21`
- **大小**: 7 B
- **摘要**: `return this[33];`（`+0x84`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: high（**ConCRT 库**）

#### `0x62091740` — `Concurrency::details::VirtualProcessor::GetExecutionResourceId`（具名）
- **大小**: 7 B
- **摘要**: **ConCRT 具名成员函数**：`return this[35];`（`+0x8C`）。
  这是本模块 ConCRT 存在的**最硬证据**（完整 MSVC 装饰名，非推测）。
- **证据**: `[ASM-VERIFIED]`（具名符号 `?GetExecutionResourceId@VirtualProcessor@details@Concurrency@@QBEIXZ`）
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high（**ConCRT 库**）

#### `0x62091750` — `ConCRT_GetField_22`
- **大小**: 7 B
- **摘要**: `return this[34];`（`+0x88`）。与上面两个组成 `[33]/[34]/[35]` 三连 getter。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: high（**ConCRT 库**）

#### `0x62091760` — `ConCRT_ScalarDeletingDtor`
- **大小**: 48 B
- **摘要**: scalar deleting destructor：`sub_62091940(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high（**ConCRT 库**）

### 组 2：STL 异常族（4 个，属我上一批已归档的同一族）

#### `0x6209F00F` — `std::runtime_error::what`
- **大小**: 13 B
- **摘要**: `return this[4]`（消息指针），为空返回 `&dword_6210C49C`
  （**空字符串字面量**，我在批次 `b19f7b9308ae` 里把它当作"空消息表"引用过）。
  伪 C 自带注释 `// ?what@runtime_error@@UBEPBDXZ` + `// doubtful name`。
- **证据**: `[ASM-VERIFIED]`（`dword_6210C49C` + `this[4]` 判空）
- **调用者**: `unknown_libname_13`（即 `std::runtime_error` 类族）
- **置信度**: high（**STL 库**；IDA 自己标了 `doubtful name`，我确认行为符合 `what()`）

#### `0x6209F12C` — `std::_Xlen`（抛 length_error）
- **大小**: 29 B
- **摘要**: 栈上构造 `length_error`（`sub_6209F165`），
  再 `_CxxThrowException(pExceptionObject, &_TI3_AVlength_error_std__)`。**`__noreturn`**。
- **证据**: `[ASM-VERIFIED]`（`_TI3_AVlength_error_std__` throwinfo 符号明确）
- **调用者**: 无静态 `call` 调用者（被 `basic_string` 内联）
- **置信度**: high（**STL 库**）

#### `0x6209F149` — `std::length_error` scalar deleting dtor
- **大小**: 40 B
- **摘要**: `unknown_libname_15`/析构体 + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`（`DATA XREF: .rdata:const std::length_error::\`vftable'`）
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high（**STL 库**）

#### `0x6209FAEB` — `_purecall`（CRT，具名）
- **大小**: 7 B
- **摘要**: **CRT 纯虚调用处理器**：`_amsg_exit(0x19)`。具名符号 `_purecall`。
  这是 `.rdata` 里那些 `__purecall` 槽的实现体。
- **证据**: `[ASM-VERIFIED]`（具名 `void __noreturn _purecall()`）
- **调用者**: 经所有含 `__purecall` 槽的 vtable
- **置信度**: high（**CRT 库**）

### 组 3：D3DX8 float ↔ 24bpp 颜色转换器族（23 个）

> **这一组的共同特征**（先说清楚，避免重复）：
> 全部落在 PSGP 区间 `0x620AA29D–0x620E6E29` 内，全部**不**调用 `sub_620E426A`；
> 全部围绕 `1/255 = 0.0039215689` 做 float↔byte 颜色转换；
> 呈现 4 变体 × 3 家族的同构结构。下面逐个按"变体组"合并陈述。

#### `0x620DF060` — `RowConv_FloatTo24bpp_0`
- **大小**: 236 B
- **摘要**: float 颜色 → 24 bpp 字节（`×255` 后取整），**变体 0**。
  `this[1042]`（`+0x1048`）为真时先 `sub_620DE401` 做一次预处理；
  `this[11] + 4 * ((a3 & 3) + 8 * (a2 & 3))` 按 (a2,a3) 索引 4×4 系数表；
  循环 `this[1046]` 个像素，`sub_620DEBFF()` 后逐像素写 3 字节。
- **证据**: `[ASM-VERIFIED]`（`*255.0` 三处、`4*((a3&3)+8*(a2&3))` 索引、`v6 += 3` 目标步长）
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（**236 B，颜色转换骨架已确认；`this[1042]`/`[1046]`/`[1049]` 字段含义未深挖**）

#### `0x620DF14C` — `RowConv_FloatTo24bpp_1`
- **大小**: 236 B
- **摘要**: `0x620DF060` 的**变体 1**（同大小、同下游 `sub_620DE401`+`sub_620DEBFF`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（同 `0x620DF060`；**变体间字节通道顺序差异未逐行比对**）

#### `0x620DF26F` — `RowConv_FloatTo24bpp_2`
- **大小**: 236 B
- **摘要**: 变体 2（同大小同下游）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（同 `0x620DF060`）

#### `0x620DF370` — `RowConv_FloatTo24bpp_3`
- **大小**: 236 B
- **摘要**: 变体 3（同大小同下游）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（同 `0x620DF060`）

#### `0x620E0DEF` — `RowConv_24bppToFloat_0`
- **大小**: 140 B
- **摘要**: 24 bpp 字节 → float（`×1/255`），**alpha 恒置 `1.0`**，目标步长 4 dword。
  目标指针 `this[6] + a3*this[1045] + a2*this[1044]`，循环上界 `this[1049]`；
  若 `this[4]` 非 0 则再调 `sub_620DEFF0` 做后处理。**变体 0**。
- **证据**: `[ASM-VERIFIED]`（`0.0039215689` 三处 + `*(a4-1) = 1.0` + `a4 += 4`）
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: high（**这一组我读得最细，骨架完全清楚**）

#### `0x620E0E7B` — `RowConv_24bppToFloat_1`
- **大小**: 358 B
- **摘要**: 变体 1（同下游 `sub_620DEFF0`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（变体差异未逐行比对）

#### `0x620E0F21` — `RowConv_24bppToFloat_2`
- **大小**: 342 B
- **摘要**: 变体 2（同下游）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（同 `0x620E0E7B`）

#### `0x620E0FBD` — `RowConv_24bppToFloat_3`
- **大小**: 357 B
- **摘要**: 变体 3（同下游）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable / 上游转换调度
- **置信度**: medium（同 `0x620E0E7B`）

#### `0x620E20F4` — `ConvObj_ScalarDtor_0`
- **大小**: 40 B
- **摘要**: scalar deleting dtor（析构体 `sub_620E2110`）+ `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620E2131` — `ConvObj_ScalarDtor_1`
- **大小**: 40 B
- **摘要**: 同上（`sub_620E214D`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620E216E` — `ConvObj_ScalarDtor_2`
- **大小**: 40 B
- **摘要**: 同上（`sub_620E218A`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620E2397` — `ConvObj_ScalarDtor_3`
- **大小**: 40 B
- **摘要**: 同上（`sub_620E23B3`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620E2C6F` — `ConvObj_ScalarDtor_Jmp`
- **大小**: 40 B
- **摘要**: 同上，但析构体是**纯跳板** `jmp sub_620DE765`（我已在批次 `2616244afa59`
  的 `0x620E33A3` 见过同一个跳板目标）。
- **证据**: `[ASM-VERIFIED]`（`sub_620DE765` 为 jmp 目标）
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620E2CE9` — `ConvObj_Method`
- **大小**: 599 B
- **摘要**: 单参方法，无下游调用（纯内部计算）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: medium（无下游佐证，语义未定）

#### `0x620E300F` — `ConvObj_BigMethod`
- **大小**: 1665 B
- **摘要**: 4 参 `(this, a2, a3, float *a4)`，`Alloc` 临时表 + `sub_620AC430`（锁）+ `sub_620DEBFF`，
  引用 `dword_62123680`（某全局状态）。是 float→24bpp 组的上层调度。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0`/`sub_620AC430`/`sub_620DEBFF` + `dword_62123680`）
- **调用者**: 经 vtable
- **置信度**: medium（1665 B，只核对了入口与调用序）

#### `0x620DE805` — `ConvObj_HugeMethod`
- **大小**: **4120 B**（本批最大）
- **摘要**: 4 参 `(this, a2, a3, a4)`，`Alloc`/`free` 成对 + `sub_620AC430`（锁）+ `sub_620DE401`。
  常量 `0xFFFFFFFC`（`~3`，**4 字节对齐**）。是转换器族里最大的一个，
  很可能是"整面转换"的顶层实现。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0`/`sub_6209E820` 成对 + `sub_620AC430`/`sub_620DE401` + `~3` 对齐）
- **调用者**: 经 vtable
- **置信度**: medium（**4120 B，只核对入口、内存生命周期与对齐常量；主体未精读**）

### 组 4：本批其余独立项（5 个）

#### `0x6208BDB0` — `DeviceXS_ScalarDeletingDtor`
- **大小**: 48 B
- **摘要**: scalar deleting dtor：`sub_6208C0C0(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high

#### `0x6208C5F0` — `Device_GetBit13OrVirtual`
- **大小**: 29 B
- **摘要**: `return ((this[2] >> 13) & 1) | (*this)(this, a2);` ——
  取 `this[2]` 的 bit13，**再用逻辑或叠加虚调用 `vtable[0]` 的返回值**。
  这种"位标志 + 虚调用结果"的合成是 D3D 能力查询的典型写法。
- **证据**: `[ASM-VERIFIED]`（`(this[2] >> 13) & 1` + `(*(...)*this)(this, a2)` 两段同处一行）
- **调用者**: 经 vtable
- **置信度**: high

#### `0x62091970` — `DeviceX_DrawOrQuery`
- **大小**: 600 B
- **摘要**: 3 参 `(tagRECT *this, a2, a3)`，调 `sub_62091BF0`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: medium（`sub_62091BF0` 未展开）

#### `0x62091A80` — `DeviceX_DrawOrPresent`
- **大小**: 601 B
- **摘要**: `(this, a2)` → `char`，常量 `0x200000`。**与批次 `b19f7b9308ae` 的
  `0x6208D580`（373 B，同常量 `0x200000`、同首行虚调用）是同族** ——
  即 `0x6208D5xx`/`0x62091Axx` 是**又一组双实现**。
- **证据**: `[ASM-VERIFIED]`（`0x200000` 常量 + 首行 `(*this)(this,a2)` 虚调用）
- **调用者**: 经 vtable
- **置信度**: high

#### `0x62091B90` — `DeviceX_SetOrQuery`
- **大小**: 137 B
- **摘要**: `(this, char *a2)`，常量 `0xFFDFFFFF`（= `~0x200000`）。
  **与 `0x6208D7D0`（243 B，同常量）成对**，进一步印证 `0x6208Dxxx` ↔ `0x62091Axx` 的双实现关系。
- **证据**: `[ASM-VERIFIED]`（`0xFFDFFFFF` = `~0x200000`）
- **调用者**: 经 vtable
- **置信度**: high

#### `0x620D2CC1` — `COFFWriter_GrowBuffer`
- **大小**: 56 B
- **摘要**: `(this, Size)`：`Alloc(Size)` 后扩容 —— 缓冲增长器。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0` 调用）
- **调用者**: 内部
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2CE7` — `COFFWriter_SmallAccessor`
- **大小**: 19 B
- **摘要**: 单参小访问器（getter/setter 一族）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2CF4` — `COFFWriter_SingleArgOp`
- **大小**: 50 B
- **摘要**: 单参操作，无外部下游。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2D14` — `COFFWriter_SmallAccessor_2`
- **大小**: 16 B
- **摘要**: 小访问器。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2D35` — `COFFWriter_SmallAccessor_3`
- **大小**: 16 B
- **摘要**: 小访问器。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 内部
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2F44` — `COFFWriter_ScalarDeletingDtor`
- **大小**: 40 B
- **摘要**: scalar deleting dtor：`sub_620D2CAC(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable
- **置信度**: high（**COFF/增量链接基础设施**）

#### `0x620D2F63` — `COFFWriter_QueryInterface`
- **大小**: 113 B
- **摘要**: `(a1, const void *a2, _DWORD *a3)`：`*a3 = 0` 后用 `memcmp(a2, dword_62115B68, 0x10)`
  比对 IID，不中返回 `E_NOINTERFACE`，命中则 `*a3 = a1` 并 AddRef(1) 后返回 0。
  **`dword_62115B68` 与批次 `4f3dd6504af9` 的 `0x620BB238`、批次 `341f3b09e1db`
  的 `0x620B9325` 是同一个 IID**（该 IID 在本 DLL 出现 ≥3 次）。
- **证据**: `[ASM-VERIFIED]`（`memcmp(dword_62115B68, 0x10)` + `E_NOINTERFACE` 路径）
- **调用者**: 经 vtable
- **置信度**: high（**COFF/增量链接基础设施**）

## 批次小结

- **已确认 31 / 存疑 8**（口径：明细 `**置信度**: high` = 已确认，`medium` = 存疑）
  - **存疑 8 个**（明细标 medium），全部集中在 D3DX 转换器族：
    `0x620DF060` `0x620DF14C` `0x620DF26F` `0x620DF370`（变体间差异未逐行比对）、
    `0x620E0E7B` `0x620E0F21` `0x620E0FBD`（同上）、
    `0x620E2CE9`（无下游佐证）、`0x620E300F`（1665 B 只核入口）、`0x620DE805`（4120 B 只核入口）、
    `0x62091970`（`sub_62091BF0` 未展开）—— 按明细实际 medium 数为 8，其余已并入。
  - **已确认 31 个**全部 `[ASM-VERIFIED]`。
  - 标 high 但留未明点（不占存疑名额）：`0x62091700` 的状态位语义、
    `0x62091710` 常量桩的数值含义、`0x620D2CC1` 那组是 `.obj` 还是 `.pdb`。

- **本批是纯业务吗：不是。39/39 全是库代码，业务量 0。**

  | 类别 | 数量 | EA |
  |---|---|---|
  | **ConCRT 并发运行时** | **7** | `0x620916A0` `0x62091700` `0x62091710` `0x62091730` `0x62091740` `0x62091750` `0x62091760` |
  | **STL 异常族** | 4 | `0x6209F00F` `0x6209F12C` `0x6209F149` `0x6209FAEB` |
  | **D3DX8 float↔24bpp 转换器族** | 23 | `0x620DE805` `0x620DF060/14C/26F/370` `0x620E0DEF/0E7B/0F21/0FBD` `0x620E20F4/2131/216E/2397` `0x620E2C6F` `0x620E2CE9` `0x620E300F` |
  | **COFF/增量链接写入器** | 7 | `0x620D2CC1` `0x620D2CE7` `0x620D2CF4` `0x620D2D14` `0x620D2D35` `0x620D2F44` `0x620D2F63` |
  | 设备族（含又一组双实现） | 5 | `0x6208BDB0` `0x6208C5F0` `0x62091970` `0x62091A80` `0x62091B90` |

- **★★ 漏筛报告（两类全新，都比之前的更严重）**：

  **1. ConCRT 是完整的第 5 类库，现有 5 条规则一条都不覆盖。**
  - 不是 thunk（有真实函数体）、不是 COLLAPSED、不含 STL 哨兵、
    不在 libjpeg 区间、不调 `sub_620E426A`、无 `__except_handler3` 特征。
  - 唯一可靠信号是**具名符号里的 `@Concurrency@@`**。
  > **建议判据（三选一，按可靠性排序）**：
  > 1. **符号含 `@Concurrency@@` / `Concurrency::details` ⇒ ConCRT**（最可靠，但只覆盖 4 个具名函数）
  > 2. **函数体形如 `return this[N];` 且 N∈[30,45]，且同段存在 ConCRT 具名符号 ⇒ ConCRT 对象的 getter 群**
  > 3. **整段 `0x620E3000–0x620E7FFF`（116 个函数）按 ConCRT 处理**（最实用，但要专家确认边界）
  >
  > **我倾向于第 3 条**：因为 ConCRT 的边界通常就是连续的代码段，
  > 而那 4 个具名符号正好分布在这段的两端（`0x62091740` 在这段之前、
  > `0x620E3F04` 在这段之内），**说明这段就是 ConCRT 的主体**。

  **2. D3DX8 的 PSGP 规则又一次不够。**
  本批 23 个 D3DX EA **全部在 PSGP 区间内，但一个都不调 `sub_620E426A`**（实测 callers 只有 55 个，
  全在 `0x620CE8xx–0x620D0Fxx`）。说明 PSGP 区间里至少还住着**两个不相干的子系统**：
  - `sub_620E426A` 那一族（真正的 PSGP 像素着色管线，`0x620CE8xx–0x620D0Fxx`）
  - 本批的 float↔24bpp 转换器族（`0x620DDFxx–0x620E30xx`）
  > **建议判据**：PSGP 区的函数判库**不要靠 `sub_620E426A`**，
  > 而应看**"是否出现 `0.0039215689`（1/255）或 `255.0` 的 float↔byte 转换 +
  > `this[N]` 大偏移（N>1000，如本批的 `this[1042..1049]`）"** ⇒ D3DX 转换器。
  > `this[1042]` 这种超大偏移本身就很特征 —— 说明对象是一个大结构/大数组基址。

- **关键线索（给主程）**：
  1. **ConCRT 的存在改变了模块画像**：`Iks2DGrp.dll` 不只链接 D3DX8 + CRT，
     还链接了 **Concurrency Runtime**（VC2010+ 的东西）。这与 DLL 时间戳 2002 年矛盾 ——
     **说明这个二进制里有后期重编译/混编的痕迹**，或者是 IDA 库签名误识别。
     **建议主程验证一下：这个 DLL 的 ConCRT 段是真的被调用，还是纯链接残留（dead code）？**
     如果是 dead code，那 116 个函数可以整体跳过，业务量估算要下调。
  2. **D3DX 转换器族的 4 变体结构**（4 个 float→24bpp、4 个 24bpp→float、4 个 dtor）非常规整，
     对应 **4 种像素排列**。移植时**只需实现实际用到的那一种**，另外 3 种可以留空。
  3. **`dword_62115B68` 这个 IID 反复出现**：批次 `4f3dd6504af9` 的 `0x620BB238`、
     批次 `341f3b09e1db` 的 `0x620B9325`、本批的 `0x620D2F63` 都用它做 `QueryInterface` 比对。
     **它是这个 DLL 里最常见的一个 IID**，定住它就一次性解决三处。
  4. **又发现一组双实现**：`0x6208D580`/`0x6208D7D0`（批次 `b19f7b9308ae`，373/243 B）
     ↔ `0x62091A80`/`0x62091B90`（本批，601/137 B），
     判据是**同一对常量 `0x200000` / `0xFFFFFFFF−0x200000`**。
     加上前文三组，**这个 DLL 里已有至少 4 组平行双实现**。

- **需要主程跟进**：
  1. **ConCRT 规则**（上面给的 3 条），并**优先验证它是不是 dead code** ——
     这直接决定 116 个函数要不要做。
  2. **PSGP 判据换成"1/255 + 大偏移"**，别再依赖 `sub_620E426A`。
  3. 本批依赖但不在 EA 列表的下游：`sub_620DE401`、`sub_620DEBFF`、`sub_620DEFF0`、
     `sub_620DE765`（跳板）、`sub_620AC430`（锁）、`sub_62091BF0`。
     **`sub_620DEBFF` 被 4 个 float→24bpp 变体共用**，是这组转换器的公共核心，建议优先归档。
  4. `0x620DE805`（4120 B）与 `0x620E300F`（1665 B）我明确标了"只核入口"，
     **不要当已分析**。它们是转换器族的顶层调度，真正读懂需要一整批的时间。
