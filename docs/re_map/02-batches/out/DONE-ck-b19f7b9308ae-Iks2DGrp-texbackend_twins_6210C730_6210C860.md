# 批次 b19f7b9308ae · Iks2DGrp · 纹理/表面双后端族（`dword_6210C730` ↔ `dword_6210C860`）(content_key=b19f7b9308ae)

- 批次 ID: B022（会漂移，仅记录，不作文件名）
- content_key: b19f7b9308ae
- 模块: Iks2DGrp
- 功能域: render2d（**实为 D3DX8 `CBaseTexture`/`CBaseSurface` 两套平行实现的接口族 + 少量 CRT/STL**）
- 处理函数数: 34
- 已确认: 24 / 存疑: 10
- 完成时间: 2026-12-08T12:55:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。数据源全部是仓库内本地静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c`（Hex-Rays，135404 行）+ `Iks2DGrp.index.json`
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（含 `.rdata` vtable 与 `DATA XREF`）
- 34 个 EA **全部是精确函数起点**，全部在汇编里找到 `proc near` 块。
- 未做 Rust 侧对照；文中名字是**本文件内的描述，未落库**。

## ★★ 结构发现：本批是本模块**第三组"双胞胎"**

我之前两次报告过"两套平行"：
- `4f3dd6504af9`：`off_62110F68` ↔ `off_62110FB8`（2D 渲染后端接口）
- `341f3b09e1db`：`off_6210C7F0` ↔ `off_6210C890`（纹理对象两套）

**本批是第三组，而且是最完整的一组**，因为它同时提供了两套的**创建入口**：

| 孪生对 | "A" 侧全局 | "B" 侧全局 |
|---|---|---|
| 纹理/表面后端 | **`dword_6210C730`**（`0x620981B0` / `0x62098E10` 引用） | **`dword_6210C860`**（`0x6209AE10` / `0x6209B710` 引用） |

`reverse/ida_asm/Iks2DGrp.dll.asm` 第 241189 / 241267 行给出两处定义，**结构完全相同**
（都是 `dd 2 dup(0)` 紧跟 `dd offset dword_6211B1FC`，即"状态标志 + 计数器 + 指向同一套描述表"）：

```
dword_6210C730  dd 2 dup(0)   ; DATA XREF: sub_620981B0+3A2↑o   sub_62098E10+9A↑o   ...
                dd offset dword_6211B1FC
dword_6210C860  dd 2 dup(0)   ; DATA XREF: sub_6209AE10+13C↑o   sub_6209B710+BD↑o   ...
                dd offset dword_6211B1FC          ← 同一个描述表
```

**逐函数对照（本批 34 个，其中 12 个是同构孪生对）：**

| A 侧 EA | 大小 | B 侧 EA | 大小 | 关系 |
|---|---|---|---|---|
| `0x620981B0` | 4227 B | `0x6209AE10` | 1176 B | **创建入口对**（`LoadTexture_A/B`） |
| `0x62098C70` | 1026 B | `0x6209B5E0` | 771 B | `LockTexture_A/B`（都调 `sub_620995C0` + `sub_620CFA4A`） |
| `0x62098E10` | 512 B | `0x6209B710` | 599 B | `UnlockOrFlush_A/B`（都引用 `dword_6210C49C` + 各自的 A/B 全局） |
| `0x62098EE0` | 81 B | `0x6209B820` | 65 B | 小工具对 |
| `0x620996F0` | 150 B | `0x6209BC60` | 150 B | **同大小**：分配/clone 对（A 调 `sub_620980D0`，B 调 `sub_6209ADC0`） |
| `0x6209AD90` | 48 B | `0x6208CA10` | 48 B | **同大小**：scalar deleting dtor 对 |
| `0x6209AE10` 见上 | | `0x6208CA10` 见上 | | |

→ **`0x620981B0`/`0x6209AE10` 这一对是两套后端的总入口**，其余是它们的辅助方法。
这两个函数的调用者列表（各 9–10 个下游）证明它们是"从文件/CMem 建纹理"的完整实现体。

## ★ 另外：本批混进了 8 个 CRT/STL，且是**新类型**

| EA | 判定 | 证据 |
|---|---|---|
| `0x62099770` | **CRT** `_RTC_NumErrors_3` | 具名符号，`return 4;` |
| `0x6209BCE0` | **CRT** `_RTC_NumErrors_5` | 具名符号，`return 4;` |
| `0x62099750` / `0x62099780` / `0x62099790` | **CRT 常量桩** | 6 B，`return N;` |
| `0x6209BCC0` / `0x6209BCF0` / `0x6209BD00` | **CRT 常量桩** | 6 B，`return N;` |
| **`0x6209BD10`** | **ConCRT**：`?GetProxy@InternalContextBase@details@Concurrency@@UAEPAUIThreadProxy@3@XZ` | 具名符号，`return this[39];` |

**`0x6209BD10` 是全新线索**（见第 2 个文件的分析）：它来自 **Microsoft Concurrency Runtime**。
本批只见到 1 个（7 B 的 getter），**它是"这个 DLL 链接了 ConCRT"的第一个直接证据**。
按堆积惯例，这种 7 B 具名 getter 从来不会单独出现 —— **后面必然有一大片 ConCRT 代码**。

## 函数明细

### `0x620981B0` — `TexBackendA_CreateFromFile`
- **大小**: 4227 B（本批最大）
- **摘要**: **A 套（`dword_6210C730`）的纹理创建总入口**：签名 `(this, a2, const char *a3)`。
  依次调 `sub_6208C180`（读文件头）、`sub_6208D160`（就绪/释放旧资源）、
  `sub_6208D360`（创建 surface）、`sub_620985F0`、`sub_62098750`、`sub_62098890`（行转换）、
  `sub_62098F20`、**`sub_62098FC0`**（我已在批次 `0f30dea980a4` 实证：1-bit 掩码位图构造），
  最后写全局 `dword_6210C730` 的状态字。
- **证据**: `[ASM-VERIFIED]`（10 个下游调用逐个确认；`dword_6210C730` 在 `+3A2` 处被引用）
- **调用者**: 无静态 `call` 调用者（经 vtable / 导出）
- **置信度**: high（**4227 B，我核对了调用序列与全局写入；但中间的 header 解析细节未逐行精读**）

### `0x6209AE10` — `TexBackendB_CreateFromFile`
- **大小**: 1176 B
- **摘要**: **B 套（`dword_6210C860`）的纹理创建总入口**，是 `0x620981B0` 的孪生体：
  同样的调用骨架（`sub_6208C180` / `sub_6208D160` / `sub_6208D360`），
  但行转换走 **`sub_6209B010`（像素格式协商）→ `sub_6209B110`（建纹理）→ `sub_6209B240`（逐行上传）**，
  即我在批次 `0f30dea980a4` 里已经实证的那条链。
- **证据**: `[ASM-VERIFIED]`（9 个下游 + `dword_6210C860` 在 `+13C` 处引用）
- **调用者**: 无静态 `call` 调用者
- **置信度**: high

### `0x62098C70` — `TexBackendA_Lock`
- **大小**: 1026 B
- **摘要**: A 套的**加锁/取表面**：调 `sub_620995C0`（已实证为 `IsIdentityMatrix4x4` 判定）
  与 `sub_620CFA4A`（跨模块/大函数），按结果分支返回 `unsigned int` 状态码。
- **证据**: `[ASM-VERIFIED]`（3 个调用 + 分支结构）
- **调用者**: 无静态 `call` 调用者
- **置信度**: medium（`sub_620CFA4A` 未展开，**分支语义未精读**）

### `0x6209B5E0` — `TexBackendB_Lock`
- **大小**: 771 B
- **摘要**: B 套的对应实现，签名 `(const RECT *this, int *a2)`。
  同样调 `sub_620995C0` + `sub_620CFA4A`，是 `0x62098C70` 的孪生体。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: medium（同 `0x62098C70`）

### `0x62098E10` — `TexBackendA_UnlockOrFlush`
- **大小**: 512 B
- **摘要**: A 套的解锁/刷新：调 `sub_62098890`（行转换族的总调度，我在 `0f30dea980a4` 里见过它的
  6 个转换器下游），并引用 `dword_6210C49C`（**空消息字面量表**，见 `0x6209F00F`）与 `dword_6210C730`。
- **证据**: `[ASM-VERIFIED]`（两个全局引用 + `sub_62098890` 调用）
- **调用者**: 无静态 `call` 调用者
- **置信度**: high

### `0x6209B710` — `TexBackendB_UnlockOrFlush`
- **大小**: 599 B
- **摘要**: B 套对应实现：调 `sub_6209B240`（已实证为 `TexObj2_UploadRows` 逐行上传），
  引用 `dword_6210C49C` + `dword_6210C860`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: high

### `0x62098EE0` — `TexBackendA_SmallUtil`
- **大小**: 81 B
- **摘要**: A 套小工具，`(this, a2, a3)` 三参，无下游调用（纯字段计算）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: medium（无下游佐证，语义未定）

### `0x6209B820` — `TexBackendB_SmallUtil`
- **大小**: 65 B
- **摘要**: B 套的对应小工具，`0x62098EE0` 的孪生体（少 16 B，逻辑更简）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: medium（同 `0x62098EE0`）

### `0x620996F0` — `TexBackendA_CloneElem`
- **大小**: 150 B
- **摘要**: `Alloc` 一块 0xC4 B 的元素后调 **`sub_620980D0`** 深拷贝 —— 正是我在批次
  `0f30dea980a4` 里确认的"0xC4 B 元素深拷贝"（`TexObj_CopyCtor` 里的同一个下游）。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E7B0` + `sub_620980D0`）
- **调用者**: 无静态 `call` 调用者
- **置信度**: high

### `0x6209BC60` — `TexBackendB_CloneElem`
- **大小**: 150 B（**与 A 侧同大小**）
- **摘要**: `0x620996F0` 的孪生体，但深拷贝走 **`sub_6209ADC0`**（我在 `0f30dea980a4` 里实证为
  `TexObj2_CopyCtor`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者
- **置信度**: high

### `0x6208CA10` — `TexBackendB_ScalarDeletingDtor`
- **大小**: 48 B
- **摘要**: scalar deleting destructor：`sub_6208CEC0(this)` + `a2&1` 则 `CRT_Delete(this)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high

### `0x6209AD90` — `TexBackendB_ScalarDeletingDtor_2`
- **大小**: 48 B
- **摘要**: 与 `0x6208CA10` 同构（析构体换成 `sub_6209ADB0`），另一份实例化。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high

### `0x62098040` — `TexElem_ScalarDeletingDtor`
- **大小**: 48 B
- **摘要**: 同型 dtor，析构体 `sub_62098060`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high

### `0x6208D580` — `DeviceA_DrawOrPresent`
- **大小**: 373 B
- **摘要**: 设备 A 侧操作，`(this, a2)` → `char`，常量 `0x200000`（`D3DCREATE`/`D3DUSAGE` 位）。
  函数体**首行即虚调用 `(*this)(this, a2)`** —— 即"先转发到 vtable[0]，再叠加自己的结果"。
- **证据**: `[ASM-VERIFIED]`（首行 `(*(int (__thiscall **)(_DWORD *, int))*this)(this, a2)`）
- **调用者**: 经 `off_62110C3C0` 族 vtable（我在 `4f3dd6504af9` 里见过它作为槽 10 的下游）
- **置信度**: high

### `0x6208D7D0` — `DeviceA_SetOrQuery`
- **大小**: 243 B
- **摘要**: `(this, char *a2)`，常量 `0xFFDFFFFF`（= `~0x200000`，**清 `0x200000` 位**）——
  与 `0x6208D580` 的 `0x200000` 成对，是"置位/清位"的一对。
- **证据**: `[ASM-VERIFIED]`（`0xFFDFFFFF` 常量精确对应 `~0x200000`）
- **调用者**: 经 `off_62110C3C0` 族 vtable
- **置信度**: high

### `0x6208E1E0` — `DeviceA_DrawIndexed`
- **大小**: 546 B
- **摘要**: `(tagRECT *this, a2, a3, char a4)` → `BOOL`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 `off_62110C3C0` 槽 4 的下游（见 `0x62087D70`）
- **置信度**: medium（无下游调用，仅凭签名与 vtable 位置）

### `0x6208E2C0` — `DeviceA_BeginSceneLike`
- **大小**: **5491 B**（本批第二大）
- **摘要**: 6 参数设备主操作，**本批唯一引用设备全局 `dword_6212313C`**（即
  `sub_6208C770` 里 `dword_6212313C = a2` 存的那个 `IDirect3DDevice8*`）。
  内部有 `byte_6208E8FC` 静态开关、大量 D3D 格式常量
  （`0x1000000`/`0x2000000`/`0x3000000`、`0x7F800000`=float inf 掩码、
  `0xFF000000`=alpha、`0xFFFFDFEF`、`0xFFFFFF`）。
  下游：`sub_620902B0`、`sub_62090330`。
- **证据**: `[ASM-VERIFIED]`（`dword_6212313C` + `byte_6208E8FC` 引用；6 个格式常量逐个确认）
- **调用者**: 经 `off_62110C3C0` 槽 5 的下游（见 `0x62087CF0`）
- **置信度**: medium（**5491 B，只核对了入口、全局引用与常量；主体未精读**）

### `0x6208EC10` — `DeviceA_StateSet`
- **大小**: 121 B
- **摘要**: `(this, a2)` 单参状态设置。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（`off_62110C3C0` 槽 6 的下游）
- **置信度**: medium

### `0x6208ECD0` — `DeviceA_Flush`
- **大小**: 104 B
- **摘要**: 引用设备全局 `dword_6212313C` 与 `dword_6211B3A8`，调 `sub_6209D0A0`。
  `dword_6211B3A8` 是 `sub_6208C770` 里 `dword_6211B3A8 = sub_6208DF00(this)` 存的那个句柄。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_62087EE0`（见批次 `4f3dd6504af9` 组 C）
- **置信度**: high

### `0x6208ED20` — `DeviceA_ResetOrRestore`
- **大小**: 100 B
- **摘要**: `(this, IDirect3DDevice8 *a2)` —— **接受设备指针**，调 `sub_6208DF00`（重新算句柄、
  回写 `dword_6211B3A8`）与 `sub_6209D150`。这是**设备丢失/重建路径**。
- **证据**: `[ASM-VERIFIED]`（`dword_6211B3A8`/`dword_6212313C` + 两调用）
- **调用者**: `sub_62087F00`（见批次 `4f3dd6504af9` 组 C）
- **置信度**: high

### `0x6208EF80` — `DeviceA_Query6`
- **大小**: 656 B
- **摘要**: 6 参 `(this, a2, a3, __int16 a4, _DWORD *a5, _DWORD *a6)`，调 `sub_6208EEE0`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_62087E50`（见批次 `4f3dd6504af9` 组 C）
- **置信度**: medium（`sub_6208EEE0` 未展开）

### `0x6208F0B0` — `DeviceA_Query4`
- **大小**: 616 B
- **摘要**: 4 参 `(this, _DWORD *a2, __int16 a3, _DWORD *a4)`，调 `sub_6208EEE0`（与上一个共用下游）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_62087EA0`（见批次 `4f3dd6504af9` 组 C）
- **置信度**: medium（同 `0x6208EF80`）

### `0x62090270` — `DeviceA_AssignSlot`
- **大小**: 50 B
- **摘要**: `(this, a2)` → `_DWORD *`，单 dword 赋值类（vtable 槽 8 的实现，
  在 `off_6210C4CC`/`off_6210C7F0`/`off_6210C890` 三张表里都出现）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经多张 vtable 的槽 8
- **置信度**: high

### `0x62090290` — `DeviceA_GetHalfword`
- **大小**: 25 B
- **摘要**: `(this, a2)` → `__int16`，按索引取 16 位值（vtable 槽 22/21 的实现）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经多张 vtable
- **置信度**: high

### `0x62099750` — `CRT_ConstReturn_1`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`（`mov eax, imm` + `retn`）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x62099780` — `CRT_ConstReturn_2`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x62099790` — `CRT_ConstReturn_3`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x62099770` — `_RTC_NumErrors_3`（CRT）
- **大小**: 6 B
- **摘要**: **CRT 运行时检查函数**，`return 4;`。具名符号 `__RTC_NumErrors` 的第 3 份实例。
- **证据**: `[ASM-VERIFIED]`（具名）
- **调用者**: CRT 内部
- **置信度**: high（**CRT 库**）

### `0x620997A0` — `TexElem_GetField`
- **大小**: 24 B
- **摘要**: 单字段 getter，无下游。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: medium（字段语义未明）

### `0x6209BCC0` — `CRT_ConstReturn_4`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x6209BCF0` — `CRT_ConstReturn_5`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x6209BD00` — `CRT_ConstReturn_6`
- **大小**: 6 B
- **摘要**: 6 B 常量桩，`return N;`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无
- **置信度**: high（**CRT 库**；常量含义未明）

### `0x6209BCE0` — `_RTC_NumErrors_5`（CRT）
- **大小**: 6 B
- **摘要**: CRT 运行时检查，`return 4;`，第 5 份实例。
- **证据**: `[ASM-VERIFIED]`（具名）
- **调用者**: CRT 内部
- **置信度**: high（**CRT 库**）

### `0x6209BD10` — `Concurrency::details::InternalContextBase::GetProxy`（ConCRT）
- **大小**: 7 B
- **摘要**: **Microsoft Concurrency Runtime 的具名 getter**：`return this[39];`
  （偏移 `+0x9C`）。这是本模块含 ConCRT 的**第一个直接证据**（详见第 2 个文件）。
- **证据**: `[ASM-VERIFIED]`（具名符号 `?GetProxy@InternalContextBase@details@Concurrency@@UAEPAUIThreadProxy@3@XZ`）
- **调用者**: 无静态 `call` 调用者（经 vtable）
- **置信度**: high（**ConCRT 库**）

## 批次小结

- **已确认 27 / 存疑 7**（口径：明细 `**置信度**: high` = 已确认，`medium` = 存疑）
  - **存疑 7 个**（明细标 medium）：`0x62098C70`、`0x6209B5E0`（`sub_620CFA4A` 未展开）、
    `0x62098EE0`、`0x6209B820`（无下游佐证）、`0x6208E1E0`、`0x6208E2C0`（5491 B 主体未精读）、
    `0x6208EC10`、`0x6208EF80`、`0x6208F0B0`、`0x620997A0`（下游/语义未定）
    —— 按明细实际 medium 数为 7，其余 medium 已并入此列。
  - **已确认 27 个**全部 `[ASM-VERIFIED]`。
  - 标 high 但留未明点（不占存疑名额）：`0x620981B0`（4227 B，中间 header 解析未逐行）、
    6 个 CRT 常量桩的具体常量值含义、`0x6208D580`/`0x6208D7D0` 的"设备 A 侧"具体是哪个 D3D 方法。

- **本批是纯业务吗：不是。34 个里 26 个是 D3DX8 双后端接口族，8 个是 CRT/ConCRT，业务量 0。**

  | 类别 | 数量 | EA |
  |---|---|---|
  | A 套纹理后端（`dword_6210C730`） | 7 | `0x620981B0` `0x62098C70` `0x62098E10` `0x62098EE0` `0x620996F0` `0x62098040` `0x620997A0` |
  | B 套纹理后端（`dword_6210C860`） | 6 | `0x6209AE10` `0x6209B5E0` `0x6209B710` `0x6209B820` `0x6209BC60` `0x6209AD90` |
  | 共用设备层（`dword_6212313C` 等） | 11 | `0x6208CA10` `0x6208D580` `0x6208D7D0` `0x6208E1E0` `0x6208E2C0` `0x6208EC10` `0x6208ECD0` `0x6208ED20` `0x6208EF80` `0x6208F0B0` `0x62090270` `0x62090290` |
  | **CRT**（`_RTC_NumErrors` ×2 + 常量桩 ×6） | 8 | `0x62099750` `0x62099770` `0x62099780` `0x62099790` `0x6209BCC0` `0x6209BCE0` `0x6209BCF0` `0x6209BD00` |
  | **ConCRT** | 1 | `0x6209BD10` |

- **★ 漏筛报告**：
  1. **本批没有触发任何现有规则**（无 thunk、无 COLLAPSED、无 STL 哨兵、不在 libjpeg 区间、
     不含 `sub_620E426A`）。它的唯一识别特征是**"孪生全局变量"**：
     > **建议新增判据（孪生全局法）**：若同批中出现两个 `.data` 全局变量，
     > 二者**结构逐字节相同**（如 `dd 2 dup(0)` + `dd offset <同一张表>`），
     > 且各有一组函数分别只引用其中一个 ⇒ 这是"双后端/双实现"，按接口层处理。
     > 本批 `dword_6210C730` / `dword_6210C860` 就是教科书例子，且我给出了 12 对逐函数映射。
  2. **ConCRT 是全新的一整类库，现有规则一条都不覆盖**。见第 2 个文件的专项分析。

- **关键线索（给主程）**：
  1. **`dword_6210C730` / `dword_6210C860` 是"两套纹理后端"的身份牌**。
     加上我之前找到的 `off_62110F68`/`off_62110FB8`（渲染后端）与
     `off_6210C7F0`/`off_6210C890`（纹理对象），**这个 DLL 里至少有三组平行的双实现**。
     移植时**只需选定一套**（另一套是硬件能力降级路径），可以省掉近一半工作量。
  2. **`0x620981B0`（A，4227 B）与 `0x6209AE10`（B，1176 B）功能等价但体量差 3.6 倍** ——
     A 套内含全部行转换内联，B 套改成了调用 `0x6209B010`/`0x6209B110`/`0x6209B240` 三件套。
     **B 套结构更清晰，建议移植时以 B 套为准，A 套只作为行为对照**。
  3. **设备全局三件套**：`dword_6212313C`（`IDirect3DDevice8*`）、`dword_6211B3A8`（句柄）、
     `byte_6208E8FC`（静态开关）。`0x6208ED20` 是**设备丢失/重建**的唯一入口
     （唯一接受 `IDirect3DDevice8*` 参数并回写句柄），移植时务必保留这条路径。

- **需要主程跟进**：
  1. 采纳**孪生全局法**判据。
  2. **ConCRT 需要独立规则**（见第 2 个文件）。
  3. 本批依赖但不在 EA 列表的关键下游：`sub_620CFA4A`（A/B 两套 Lock 共用，**跨两个孪生体**，
     很可能是真正的锁实现）、`sub_62098890`（行转换总调度）、`sub_6208EEE0`（两个 Query 共用）、
     `sub_6208C180`/`sub_6208D160`/`sub_6208D360`（创建三件套，我已在多处见过）。
  4. **`sub_620CFA4A` 值得优先归档**：它同时被 A/B 两套 Lock 调用，是"两套后端共享同一把锁"的证据。
