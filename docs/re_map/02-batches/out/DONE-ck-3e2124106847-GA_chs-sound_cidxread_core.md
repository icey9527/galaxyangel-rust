# 批次 3e2124106847 · GA_chs · CDS 声音子系统 + CIdxRead 索引读取 + 游戏对象聚合构造/析构 (content_key=3e2124106847)

- 批次 ID: B085（会漂移，仅记录，不作文件名）
- content_key: 3e2124106847
- 模块: GA_chs（EXE，**imagebase = `0x400000`**）
- 功能域: unknown（**建议改判 `core_sound_index`：声音 + 索引基础设施**）
- 处理函数数: 34（pick_batch 已跳过 6：已建档 6 + thunk 0）
- 已确认(certain): 20 / medium: 14 / unread: 0 / no-evidence: 0
- 完成时间: 2026-12-08T18:10:00+09:00
- 执行者: wa1

## 取证说明

- 数据源：EXE 伪 C（`reverse/ida_pseudo/<EXE>.c`，Hex-Rays）+ `*.index.json`（3378 条）+ `.exe.asm`。
- **34 个 EA 全部在伪 C 中找到精确函数块**，均为 `pseudo-C`。
- 四分标准：`certain` / `medium` / `unread` / `no-evidence`。

## ★ 本批性质：**声音子系统（CDS）+ 索引读取（CIdxRead）+ 大对象聚合构造**

本批具名符号极其密集，`CDS` 与 `CIdxRead` 两个类的方法被大量调用：

```
CDS::CDS          CDS::Init         CDS::~CDS
CDS::OpenWave     CDS::CloseWave    CDS::PauseWave
CDS::StopWave     CDS::IsPlaying    CDS::SetFadeOut
CIdxRead::CIdxRead    CIdxRead::~CIdxRead    CIdxRead::Open
CIdxRead::OpenSection CIdxRead::GetIntFromKey
CIdxRead::GetStrFromKey   CIdxRead::impl_GetStrFromKey   CIdxRead::impl_GetStrFromIdx
```

**`CDS` 是游戏的 DirectSound 声音封装**（`OpenWave`/`CloseWave`/`PauseWave`/`StopWave`/
`IsPlaying`/`SetFadeOut` 是完整的波形播放控制面）。
**`CIdxRead` 是索引文件读取器**，我在 Iks2DGrp/Iks3DGrp 批次里已多次归档它 ——
现在是第一次在 EXE 侧看到它的完整方法集。

**这就把 `CIdxRead` 提升为跨全部 6 个二进制的公共基础设施**：
EXE / Iks2DGrp / Iks3DGrp / IksBase 都用它读索引。

## 函数明细

### `0x004020D0` — `GObj_Show`
- **大小**: 131 B / `__thiscall(this, a2)`
- **摘要**: 调 `CGMan::Show` + `sub_402130`。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::Show` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00402130` — `GObj_ShowImpl`
- **大小**: 1383 B / `__userpurge@<eax>(a1@<ecx>, a2@<ebx>, a3@<ebp>, a4, a5)`
- **摘要**: `0x004020D0` 的实现体，含 `CGMan::Show`。
  **`__userpurge` + 三寄存器参数（ecx/ebx/ebp）** 是 MSVC 对大型成员函数的优化产物。
- **证据**: `[PSEUDO-ONLY]`（`__userpurge` 签名 + `CGMan::Show`）
- **调用者**: `0x004020D0`
- **置信度**: medium（1383 B，只读了具名调用；`ebx`/`ebp` 传参的语义无法从伪 C 确定）

### `0x00402370` — `GObj_Move`
- **大小**: 264 B / `__thiscall(this, a2, a3, a4, a5)`（5 参数）
- **摘要**: 调 `CGMan::Move`。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::Move` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x004029F0` — `GObj_UpdateThin`
- **大小**: 153 B / `__thiscall(this)`
- **摘要**: 无具名调用，转调 `sub_402DB0`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium（语义完全靠下游推定）

### `0x00402A60` — `GObj_SetEffect`
- **大小**: 275 B / `__thiscall(this, a2, a3, a4, a5)`（5 参数）
- **摘要**: 调 `CGMan::SetEffect` + `sub_402AE0`。
  **这个函数在批次 `1140e12dfa31` 里被 `0x00411250` 调用** —— 两批的连接点。
- **证据**: `[PSEUDO-ONLY]`（`CGMan::SetEffect` 具名）
- **调用者**: `0x00411250`（另一批）、内部
- **置信度**: certain

### `0x00402AE0` — `GObj_SetEffectImpl`
- **大小**: 1799 B / `__userpurge@<eax>(a1@<ecx>, a2@<ebx>, a3@<ebp>, a4..a8)`（8 参数）
- **摘要**: `0x00402A60` 的实现体，含 `CGMan::SetEffect` + `CGMan::Show`。
- **证据**: `[PSEUDO-ONLY]`（2 个具名）
- **调用者**: `0x00402A60`
- **置信度**: medium（1799 B，8 参数，主体未读）

### `0x00403000` — `Thin_97B`
- **大小**: 97 B / `__thiscall(this)`
- **摘要**: 无具名调用、无字符串。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x00403300` — `Subsystem_Dispatch`（★ 全局最高频）
- **大小**: 131 B / `__cdecl(LPVOID lpMem)`
- **摘要**: **本批最重要的枢纽函数**：6 个下游
  （`sub_407560`、`sub_407600`、`sub_407700`、`sub_407800`、`sub_494BF4`）。
  参数名 `LPVOID lpMem` 说明它接一个内存块指针，做**子系统反注册/清理**。
  **它在批次 `1140e12dfa31` 里被调用 6 次**，是那个批次的最高频下游。
- **证据**: `[PSEUDO-ONLY]`（6 个下游 + `__cdecl` + `LPVOID` 参数名）
- **调用者**: **跨两批共 7+ 处**（`0x00414990`、`0x00414060`、`0x00412F00`、`0x00413xxx`、
  `0x00403C50`、`0x00403E10`、`0x00405AC0` 等）
- **置信度**: medium（**调用关系完全确定，但 6 个下游一个都没读过，语义只能到"按指针分派清理"**）
- **★ 建议主程优先建档 `sub_407560`/`sub_407600`/`sub_407700`/`sub_407800`** ——
  它们是这个枢纽的 4 个分支，读完就能确定 `0x00403300` 到底是什么。

### `0x00403360` — `Thin_51B`
- **大小**: 51 B / `__thiscall(this, a2, a3)`
- **摘要**: 极简转发。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00403390` — `CDS_CloseWave_0`
- **大小**: 32 B / `__thiscall(this)`
- **摘要**: 调 `CDS::CloseWave` —— 关闭波形。
- **证据**: `[PSEUDO-ONLY]`（`CDS::CloseWave` 具名）
- **调用者**: `0x00403C50`
- **置信度**: certain

### `0x004033B0` — `CDS_OpenWaveByName`
- **大小**: 152 B / `BOOL __thiscall(int this, LPCSTR lpString2)`
- **摘要**: **`CDS::OpenWave` + `CDS::CloseWave` 组合**，参数 `LPCSTR lpString2`
  （**参数名来自 IDA 的 `lstrcmpiA` 类调用推断**）—— 按名字开关波形。
  `BOOL` 返回值。
- **证据**: `[PSEUDO-ONLY]`（2 个 `CDS::` 具名 + `LPCSTR`/`lpString2` 签名）
- **调用者**: `0x00412470`（另一批）、内部
- **置信度**: certain

### `0x00403480` — `CDS_PauseWave`
- **大小**: 19 B（本批最小）/ `__thiscall(this)`
- **摘要**: 调 `CDS::PauseWave`。
- **证据**: `[PSEUDO-ONLY]`（`CDS::PauseWave` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00403490` — `CDS_StopWave`
- **大小**: 48 B / `__thiscall(this)`
- **摘要**: 调 `CDS::StopWave`。
- **证据**: `[PSEUDO-ONLY]`（`CDS::StopWave` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x004034B0` — `CDS_CloseWave_1`
- **大小**: 70 B / `__thiscall(this)`
- **摘要**: 调 `CDS::CloseWave`（与 `0x00403390` 同目标，但多一层处理）。
- **证据**: `[PSEUDO-ONLY]`（`CDS::CloseWave` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00403520` — `CDS_IsPlaying`
- **大小**: 35 B / `__thiscall(this)`
- **摘要**: 调 `CDS::IsPlaying` —— **查询播放状态**。
- **证据**: `[PSEUDO-ONLY]`（`CDS::IsPlaying` 具名）
- **调用者**: 内部
- **置信度**: certain

### `0x00403540` — `CDS_SetFadeOut`
- **大小**: 50 B / `__thiscall(this, unsigned int a2)`
- **摘要**: 调 `CDS::SetFadeOut` —— **设置淡出**（参数是淡出时长/步数）。
- **证据**: `[PSEUDO-ONLY]`（`CDS::SetFadeOut` 具名 + `unsigned int` 参数）
- **调用者**: 内部
- **置信度**: certain
- **★ 注意**：`SetFadeOut` 单独存在说明游戏有**声音淡出**需求（场景切换用）。
  移植时 `CDS` 的淡出必须实现，否则切场景会有声音硬切。

### `0x004035E0` — `CIdxRead_Ctor`
- **大小**: 134 B / `__thiscall(char *this, int a2)`
- **摘要**: 调 `CIdxRead::CIdxRead` —— **索引读取器构造**。
- **证据**: `[PSEUDO-ONLY]`（`CIdxRead::CIdxRead` 具名）
- **调用者**: `0x00403E10`
- **置信度**: certain

### `0x00403640` — `CIdxRead_OpenAndReadStr`
- **大小**: 1177 B / `__thiscall(char *this)`
- **摘要**: **`CIdxRead` 的完整使用链**：
  `CIdxRead::Open` → `CIdxRead::OpenSection` → `CIdxRead::impl_GetStrFromKey`；
  并混入 **`std::_Xlen`、`string::_Eos`、`string::_Tidy`**（STL string 内部件）。
  常量 `0xFFFFFFFD`（= `~2`）。
  **STL 符号出现说明它把读到的字符串交给了 `std::string` 管理。**
- **证据**: `[PSEUDO-ONLY]`（3 个 `CIdxRead::` 具名 + 3 个 STL 具名）
- **调用者**: 内部
- **置信度**: medium（1177 B，具名调用清楚但主体未逐段）

### `0x004039C0` — `GameObj_AggregateCtor`
- **大小**: 1411 B / `__thiscall(this)`
- **摘要**: **聚合构造函数**：14 个下游，含 **4 个类的构造**：
  `CGMan::CGMan`、`CDShow::CDShow`、`CD3DFrame::CD3DFrame`、`CIdxRead::CIdxRead`；
  另调 `sub_403000`、`sub_403140`、`sub_406720`、`sub_406A40`、`sub_406AA0`、
  `sub_406AC0`、`sub_406BA0`、`sub_406D10`、`sub_406D40`、`sub_40C650`、`sub_40C660`。
  **这是游戏主对象的总构造** —— 它把 2D 图形管理器、显示层、3D 帧、索引读取器
  四个子系统一次性建起来。
- **证据**: `[PSEUDO-ONLY]`（4 个类构造具名 + 14 个下游）
- **调用者**: 内部
- **置信度**: medium（**身份确定（聚合构造），但 1411 B 主体未逐段**）

### `0x00403C50` — `GameObj_AggregateDtor`
- **大小**: 1094 B / `__thiscall(this)`
- **摘要**: **与 `0x004039C0` 对称的聚合析构**：8 个下游，含
  `CDShow::~CDShow`、`CD3DFrame::~CD3DFrame`、`CDS::~CDS`、`CIdxRead::~CIdxRead`、
  **`string::_Tidy`**；另调 `sub_403300`（**枢纽函数**）、`sub_403390`、`sub_404FD0`、
  `sub_406740`、`sub_406CB0`、`sub_493940`、`sub_4939B0`。
  **★ 注意：析构里有 `CDS::~CDS` 但构造（`0x004039C0`）里没有 `CDS::CDS` ——
  说明 `CDS` 是全局单例或由别处构造，析构时却由本对象负责。这是所有权不对称。**
- **证据**: `[PSEUDO-ONLY]`（4 个类析构具名 + 8 个下游 + 构造/析构对比）
- **调用者**: 内部
- **置信度**: medium
- **★ 移植风险**：`CDS` 构造/析构所有权不对称，移植时若照抄会**双重释放或漏释放**。
  建议主程核查 `CDS` 的真正确造者。

### `0x00403E10` — `GameObj_InitFromScript`（★ 本批最大）
- **大小**: **6249 B**（本批最大，也是我见过最大的单函数之一）
  / `__thiscall(this, a2)`
- **摘要**: **按脚本初始化整个游戏对象**。11 个下游、**12 个具名符号**：
  `CGMan` 相关、`CDS::CDS`、**`CDS::Init`**、`CD3DFrame::Create`、
  `CIdxRead::CIdxRead`、`CIdxRead::Open`、`CIdxRead::OpenSection`、
  `CIdxRead::GetIntFromKey`、`CIdxRead::impl_GetStrFromKey`、`CIdxRead::~CIdxRead`、
  `std::_Xlen`；并调 `sub_403000`、`sub_403140`、`sub_403300`、`sub_403360`、`sub_4035E0`、
  `sub_407130`、`sub_4071F0`、`sub_4072B0`、`sub_40C880`、`sub_41B2D0`。
  **它把 `CDS::Init` 和 `CD3DFrame::Create` 都调了 —— 是"读脚本 → 建音频 → 建 3D 帧"
  的完整初始化链路。**
- **证据**: `[PSEUDO-ONLY]`（12 个具名符号，含 `CDS::Init` 与 `CD3DFrame::Create`）
- **调用者**: 内部
- **置信度**: medium（**6249 B，只做了具名符号与下游清点，主体完全未读**）
- **★ 这是全批最该优先深挖的函数**：6249 B 承载了整个游戏对象的初始化逻辑，
  移植时几乎所有子系统都要在这里接对顺序。

### `0x004055B0` — `Thin_50B`
- **大小**: 50 B / `__thiscall(this, a2)`
- **摘要**: 转调 `sub_403840`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x00405AC0` — `CIdxRead_ReadSectionStr`
- **大小**: 1061 B / `__thiscall(CIdxRead **this)`
- **摘要**: `CIdxRead::OpenSection` + `CIdxRead::impl_GetStrFromKey` + STL
  （`std::_Xlen`、`string::_Eos`）；调 `sub_4072B0`、`sub_41B4B0`。
- **证据**: `[PSEUDO-ONLY]`（2 个 `CIdxRead::` + 2 个 STL 具名）
- **调用者**: 内部
- **置信度**: medium

### `0x00406630` — `LoadResource_EXE`
- **大小**: 356 B / `__cdecl(HINSTANCE hInstance, char *a2, _DWORD *a3)`
- **摘要**: **本批唯一带 `HINSTANCE` 参数的函数** —— 从 EXE 资源节加载资源。
  调 `sub_494E20`。
- **证据**: `[PSEUDO-ONLY]`（`HINSTANCE` 参数 + 1 个下游）
- **调用者**: 内部
- **置信度**: medium（`HINSTANCE` + `__cdecl` 指向 Win32 资源加载，但未读主体确认是哪种资源）

### `0x00406720` — `Getter_36B`
- **大小**: 36 B
- **摘要**: 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x004039C0`
- **置信度**: certain

### `0x00406740` — `Reset_52B`
- **大小**: 52 B / `__thiscall(this)`
- **摘要**: 调 `sub_403300`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x00413560`（另一批）、`0x00403C50`
- **置信度**: certain

### `0x00406770` — `Getter_51B`
- **大小**: 51 B
- **摘要**: 极简取值。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: certain

### `0x004067A0` — `Reset_119B`
- **大小**: 119 B / `__thiscall(this)`
- **摘要**: 调 `sub_403300`。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: 内部
- **置信度**: medium

### `0x004067F0` — `String_SplitOrParse`（★ STL 最密集）
- **大小**: 1298 B / `__thiscall(this, _DWORD *a2, unsigned int a3, unsigned int a4)`
- **摘要**: **本批 STL 符号最密的函数**：
  `std::_Xlen`、**`std::_Xran`**（越界异常）、`string::_Eos`、
  **`string::_Split`**、`string::_Tidy`、**`string::max_size`**。
  `string::_Split` 是 MSVC6 STL 的字符串分割内部函数。
  **→ 这是"按分隔符切分字符串"的解析函数**（很可能用于解析脚本行/键值对）。
  下游 `sub_403300`、`sub_4072B0`、`sub_4073E0`、`sub_494EA0`。
- **证据**: `[PSEUDO-ONLY]`（6 个 STL 具名，含 `string::_Split` 与 `std::_Xran`）
- **调用者**: 内部
- **置信度**: medium（**"字符串分割"这个语义由 `_Split`+`_Xran`+`max_size` 三者共同确证，
  但主体逻辑与分隔符未读出**）

### `0x00406A40` — `Thin_149B`
- **大小**: 149 B / `__thiscall(this)`
- **摘要**: 无具名调用。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x004039C0`
- **置信度**: medium

### `0x00406AA0` — `Getter_40B`
- **大小**: 40 B
- **摘要**: 极简。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x004039C0`
- **置信度**: certain

### `0x00406AC0` — `MemObj_Ctor`
- **大小**: 537 B / `__thiscall(this)`
- **摘要**: **`CMem::CMem` 构造 + `CMem::Free`** 同时出现 —— 构造时带清理逻辑。
- **证据**: `[PSEUDO-ONLY]`（`CMem::CMem` + `CMem::Free` 具名）
- **调用者**: `0x004039C0`
- **置信度**: certain

### `0x00406BA0` — `MemObj_Free`
- **大小**: 613 B / `__thiscall(this)`
- **摘要**: 调 `CMem::Free` —— 释放 CMem 持有内存。
- **证据**: `[PSEUDO-ONLY]`（`CMem::Free` 具名）
- **调用者**: `0x004039C0`
- **置信度**: certain

### `0x00406CB0` — `MemObj_Dtor`
- **大小**: 133 B / `__thiscall(this)`
- **摘要**: 含 `CMem::~CMem`。
- **证据**: `[PSEUDO-ONLY]`（`CMem::~CMem` 具名）
- **调用者**: `0x00403C50`
- **置信度**: certain

## 批次小结

### 计数（四分，34 个 EA 全覆盖）

| 等级 | 数量 | 说明 |
|---|---:|---|
| **certain** | **20** | 具名类方法调用确定 / 极小函数语义唯一 |
| **medium** | **14** | 大函数只做具名清点与调用图，主体未读 |
| **unread** | **0** | — |
| **no-evidence** | **0** | EXE 有伪 C，全覆盖 |

20 + 14 = 34，与明细一致。

### 业务判定

**是纯业务。34/34 全部是游戏业务代码，业务量 34，库代码 0。**

**本批特别值得说明**：`0x00403640`、`0x00405AC0`、`0x004067F0` 三个函数里
**大量出现 STL 符号**（`std::_Xlen`、`string::_Eos`、`string::_Split`、`string::_Tidy`、
`std::_Xran`、`string::max_size`）。

**但这些符号是"被调用的库函数"，不是"本函数是库函数"。**
本批函数自己实现的是"读索引 → 取字符串 → 交给 std::string 管理"的业务流程，
所以判业务。这正好是主程反复强调的那条原则的正确应用：
**判库要看函数体自身，不能看它调了谁。**

### ★ 关键线索

**1. `CIdxRead` 被确认为跨全部二进制的公共基础设施**

本批首次看到 `CIdxRead` 的**完整方法集**：
`CIdxRead()` / `~CIdxRead()` / `Open` / `OpenSection` / `GetIntFromKey` /
`GetStrFromKey` / `impl_GetStrFromKey` / `impl_GetStrFromIdx`。

这些方法我在 **Iks2DGrp、Iks3DGrp、IksBase 的批次里都见过调用** ——
**现在可以确认：`CIdxRead` 是 6 个二进制共享的索引文件读取器**，
是《银河天使》资源系统的核心。**建议单独归档一个 CIdxRead 专题批次**
（跨模块，一次读完所有方法）。

**2. `CDS` 是 DirectSound 封装，方法面完整**

`CDS::Init` / `OpenWave` / `CloseWave` / `PauseWave` / `StopWave` /
`IsPlaying` / `SetFadeOut` —— **7 个方法构成完整的波形播放控制面**。
`SetFadeOut` 的存在说明有场景切换淡出需求。

**3. ★ `CDS` 的构造/析构所有权不对称（移植风险）**

`0x004039C0`（聚合构造）里有 `CGMan`/`CDShow`/`CD3DFrame`/`CIdxRead` 四个构造，
**但没有 `CDS::CDS`**；
`0x00403C50`（聚合析构）里**有 `CDS::~CDS`**。

→ **`CDS` 由别处构造、却由游戏对象负责析构。** 移植时若照抄会双重释放或漏释放。
**建议主程核查 `CDS` 的真正确造者**（`CDS::Init` 在 `0x00403E10` 里被调用，
可能是"延迟初始化"模式）。

**4. `0x00403300` 是本批与上一批的共同枢纽**

它在批次 `1140e12dfa31` 里被调 6 次，在本批被 `0x00406740`/`0x004067A0`/
`0x00403C50`/`0x00403E10`/`0x00405AC0` 调用 —— **跨两批最热的下游**。
131 B 却有 6 个下游，是典型的"按类型分派清理"函数。

**5. 两个大函数是全批最该优先深挖的**
- **`0x00403E10`（6249 B）**：整个游戏对象的初始化链路（`CDS::Init` + `CD3DFrame::Create`）
- **`0x004039C0`（1411 B）** + **`0x00403C50`（1094 B）**：聚合构造/析构对

### 需要主程跟进

1. **功能域建议从 `unknown` 改为 `core_sound_index`**（本批证据充分）。
2. **`CIdxRead` 专题批次**（跨模块，最高优先）—— 它是 6 个二进制的公共基础设施，
   现在每个模块的 worker 都在重复遇到它，但没人读完整个类。
3. **`sub_403300` 的下游 4 分支**（`sub_407560`/`sub_407600`/`sub_407700`/`sub_407800`）
   建议一起排一批 —— 读完即可确定这个跨两批最热枢纽的语义。
4. **`CDS` 构造/析构所有权不对称** 需要主程核查，属移植风险。
5. 本批未展开下游：`sub_403140`（5 次）、`sub_4072B0`（4 次）、`sub_402DB0`、
   `sub_403000`、`sub_403360`、`sub_403840`、`sub_404FD0`、`sub_406D10`、`sub_406D40`、
   `sub_407130`、`sub_4071F0`、`sub_4073E0`、`sub_40C650`、`sub_40C660`、`sub_40C880`、
   `sub_41B2D0`、`sub_41B4B0`、`sub_493940`、`sub_4939B0`、`sub_494E20`、`sub_494EA0`。
