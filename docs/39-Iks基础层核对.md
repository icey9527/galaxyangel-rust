# 39 Iks 基础层核对（IksBase.dll / IksApp.dll）

> 任务：**对账**，不是「这个模块是什么」。
> 目标是回答「我的实现有没有漏」「有没有语义不一致」。
>
> 覆盖 `IksBase.dll` 与 `IksApp.dll` 两个 DLL，全部 225 个具名导出已过一遍。
>
> 状态词只有四个：✅ 已覆盖 / ⚠️ 部分覆盖 / ❌ 缺失 / ❓ 不确定。
> 标「缺失」的必须写清**它坏掉什么功能**，否则不算证据。

---

## 0. 方法与边界（先看这段，否则后面很多结论会被误读）

### 0.1 反汇编来源

| 手段 | 用途 | 覆盖 |
|---|---|---|
| `ida -A -B` 离线反汇编 + `tools/asm_query.py` | 函数边界、C++ 签名、调用图、导入导出、**部分函数带伪代码** | `IksBase` / `IksApp` / `Iks2DGrp` / `IksSnd` / `exe` |
| `pefile` + `capstone` 自写扫描器 | 导出表精确地址、IAT 交叉引用、"某常量在某段里出现几次"、逐指令核对 | 全部 5 个二进制 |
| 实测 `D:\ga\Dat\gadat032.pak` | 验证 IPF / Z0 头字段 | 2177 条目抽样 10 条 |

**没有做的事**（必须在报告里说清，不是隐瞒）：本会话 IDA MCP 绑定的是
`GA_chs_window.exe`（pid 6156，唯一实例），**不能切到 DLL**。所以 DLL 侧
走的是离线 `.asm` + 自写扫描器。需要 Hex-Rays 伪代码时才用 MCP，且只能看 exe。

### 0.2 伪代码来源

本任务进行到一半时，lead 把全部二进制用 IDA 9 反编译器跑了一遍
（`IksBase.c` 923 函数段 0 失败、`IksApp.c` 660 函数段 0 失败），
`asm_query.py ... fn <名字>` 现在默认输出 **Hex-Rays 伪代码**，`--asm` 看汇编。

所以本报告的证据分两代：
- **§2 / §3 / §6 / §7 的导出表与导入表**：`pefile` + 自写 capstone 扫描器，**独立于 IDA**，
  可信度最高（导出表这种东西反编译器反而不如直接读 PE）。
- **§5 的计时器语义**：初版靠汇编推，**伪代码出来后修正了 3 处**（已在该节标注 ⚠️）。
  凡是标「伪代码确证」的段落，都是直接照抄反编译结果，不是我的解读。
- **§7.3 滚轮结论**：初版靠「扫立即数找不到」下判断，**后来扫 exe vtable 才发现错了**。
  教训：**「搜不到」不等于「不存在」，尤其是消息号这种被上游消费掉的值。**

**这次修正说明两件事**：
1. 纯汇编推结构体字段语义容易错。本案里我把 `+8` 误判为「信号标志（可动态翻转）」，
   实际是 `SetTimerEvent` 的**实参**。
2. 用线性反汇编数调用点不可靠（跳表会让解码失步）。改用字节模式 `ff 15 <IAT VA>` 才对。

报告里保留这些纠错痕迹，是因为它们本身是有价值的信息。

---

## 1. 结论摘要：用户问的三个问题

| 问题 | 结论 | 一句话证据 |
|---|---|---|
| `CMMTimer` 和 `on_frame(dt)` 等价吗？ | **不等价，但对打字机没影响；对自动翻页有影响** | 打字机走帧累加器（`sub_62090EC0` 只吃 `dt`），自动翻页走真实计时器（**QPC** 时钟 + 1ms 周期的 WINMM 线程）。两条路在原版里就是**分开的** |
| 字体方向对不对？ | **方向对，细节有三处偏** | `IksBase` 导入表 **GDI32 条目数 = 0**，不做任何光栅化；光栅化在 `Iks2DGrp`，用 `GetGlyphOutlineA` 动态炸位图 + 每字缓存。不是 T32 图集 |
| 输入在哪一层？我的映射偏了吗？ | **`IksApp` 只做 VK→虚函数分发，语义全在 exe**；我的映射有 1 处错误判断 | `IksApp` 导入了 `GetKeyState`/`GetAsyncKeyState` **零次**，语义确在 exe；`WM_MOUSEWHEEL` 不仅 `IksApp` 有分派，**exe 子类还真的实现了处理**（我文档里写「原版没有」是错的） |

**⚠️ 本报告含 6 处自我更正**（伪代码 / 更深挖后推翻了我先前的推断），
均已在正文标注：§5.2(c) 计时器 `+8` 字段语义、§5.3 参数顺序、§5.4 自动翻页计时器类型（一次性→周期型）
+ 调用点计数（7/21 → 8/13）、§2.3 漏了 `ResetEventTime`、§7.3 滚轮「没消费」是错的（exe 子类真的处理）。
保留更正痕迹是有意的 —— 这轮踩到的两类方法学错误
（纯汇编猜结构体字段语义、用线性反汇编数调用点）都值得记下来。

细节见 §5 / §6 / §7。

---

## 2. IksBase.dll 导出表（114 个具名 / 113 个有名字+1 个纯序号）

`923 个函数，代码 141,026 B。导入：KERNEL32 94 / WINMM 12 / USER32 5。`
**GDI32 = 0，d3d8 = 0，ole32 = 0。**

### 2.1 `CIdxRead` —— IIDX 读取器（23 方法）

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x62001000` | `CIdxRead::CIdxRead` | `fmt_tbl::Iidx::parse`（无状态差异，见 §8.4） |
| `0x620010B0` | `CIdxRead::CIdxRead`（拷贝构造） | ⚠️ 无「可拷贝句柄」概念 |
| `0x620012A0` | `CIdxRead::operator=` | ⚠️ 无 |
| `0x620014E0` | `CIdxRead::~CIdxRead` | Rust `Drop` |
| `0x62001560` | `CIdxRead::Open` (2315 B) | `Iidx::parse` |
| `0x620022B0` | `CIdxRead::OpenFinalized` | 合并进 `parse` |
| `0x62002440` | `CIdxRead::Close` | — |
| `0x620024D0` | `CIdxRead::OpenSection` | ⚠️ 无「打开段」状态，改为每次按名查 |
| `0x620025C0` | `impl_GetStrFromIdx` | `get_by_index` |
| `0x620026B0` | `GetStrFromIdx` | 同上 |
| `0x62002720` | `impl_GetStrFromKey` | `get` |
| `0x62002830` | `GetStrFromKey` | 同上 |
| `0x620028A0` | `GetIntFromIdx` | `get_int` |
| `0x62002910` | `GetIntFromKey` | `get_int` |
| `0x62003170` | `Is` / `0x62003180` `Set` / `0x620031C0` `Reset` | 位标志位域（`[this+8]`），我无对应 |
| `0x620031E0`/`0x62003200`/`0x62003210` | `SetLastError`/`ResetLastError`/`GetLastError` | ❌ 无（`Result` 替代） |
| `0x62003220` | `CloseSection` | ⚠️ 无 |
| `0x62003240` | `GetStrFromIdx`（`const char*` 版） | — |
| `0x620034A0` | `GetStrFromKey`（`const char*` 版） | — |
| `0x62026244` | `` `vftable' `` | — |

### 2.2 `CIpfRead` —— IPF 包读取器（18 方法 + 2 静态）

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x62006160` | `CIpfRead` / `0x62006280` `~CIpfRead` / `0x620034F0` `vftable ctor` | `fmt_hub::archive` |
| `0x62006300` | `OpenIPF` | `Archive::open` |
| `0x62006400` | `CloseIPF` | `Drop` |
| `0x620064A0` | `OpenInternalFile` | `open_stored` / `open_reader` |
| `0x62006550` | `CloseInternalFile` | `Drop` |
| `0x620065C0`/`0x62006630` | `LockInternalFile` / `UnlockInternalFile` | ❌ 无锁概念（原版防多线程） |
| `0x62006690` | `ReadInternalFile` | `read_all` |
| `0x62006710` | `SetInternalFilePointer` | ✅ 流式读取天然支持 |
| `0x62006790`/`0x620067D0` | `GetInternalFileSize` / `GetInternalFilePointer` | ✅ |
| `0x62006810` | `EnumEntry` | ✅ `entries()` |
| `0x62006850` | `GetNumFileEntry` | ✅ `len()` |
| `0x620034C0`/`0x620034D0`/`0x620034E0` | `Set/Reset/GetLastError` | ❌ |
| `0x6202B298` | `ms_ref`（静态引用计数） | ❌ 无 |

### 2.3 `CMMTimer` —— 多媒体计时器（10 方法 + 3 错误码，实为 13 个导出）

见 §5 专题。全部 ❌ 缺失或 ⚠️。

**完整导出 13 个（`asm_query.py base exports -g CMMTimer` 实测）：**

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x6200C3E0` | `CMMTimer()` | ❌ |
| `0x6200C4B0` | `CMMTimer(const CMMTimer&)` 拷贝构造 | ❌ |
| `0x6200C580` | `operator=` | ❌ |
| `0x6200C5A0` | `~CMMTimer()` | ❌ |
| `0x6200C600` | `SetTimerEvent(HWND,I,I,J,K,H)` 6 参 | ❌ |
| `0x6200C640` | `SetTimerEvent(K,H)` 3 参 | ❌ |
| **`0x6200C670`** | **`ResetEventTime(K,H)`** ← 初版遗漏，已补 | ❌ |
| `0x6200C6B0` | `DeleteTimerEvent(H)` | ❌ |
| `0x6200C6E0` | `ForceSignalEvent(H)` | ❌ |
| `0x6200C700` | `GetEventHandle(H)` | ❌ |
| `0x6200CDD0` | `SetLastError(K)` private | ❌ |
| `0x6200CDE0` | `ResetLastError()` private | ❌ |
| `0x6200CDF0` | `GetLastError()` private | ❌ |

**`ResetEventTime`（`0x6200C670` → `sub_6200C090`）是初版报告漏掉的一个方法**，
伪代码：

```c
// ResetEventTime(handle, new_period) —— 原地改一个已存在计时器的周期
int sub_6200C090(mgr, a2 /*handle*/, a3 /*new_period*/)
{
    if (!a3) return 0xF1FFFFFF;              // 周期 0 非法
    node = map_find(mgr, handle);
    if (!node) return 0xF1FFFFFF;
    v8 = node->period;                        // +4 旧周期
    v9 = node->expiry;                        // +0 旧到期
    node->period = a3;                        // +4 = 新周期
    node->expiry = a3 - v8 + v9;              // ★ 到期时间平移 (新-旧)
    return 0;
}
```

**语义**：「改周期，同时把到期时间按差值平移」。这是 `SetTimerEvent` + `DeleteTimerEvent`
之外第三条路 —— 不重建节点、不换句柄，**已排队的等待方不受影响**（句柄还是同一个）。

**对实机行为的影响**：`0x424DE8` 那条自动翻页路径并没有用它（它选择删了重建）。
所以对「自动翻页」这个功能没有新增缺口。但它解释了原版为什么能在
「玩家临时调速」时**不打断**倒计时句柄 —— 我的 `deadline` 方案天然具备这个性质
（直接改 `deadline` 即可），所以**不需要额外实现**。

### 2.4 `CTimeCounter` —— 时钟抽象（14 方法 + 2 静态）

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x6200D770` | `CTimeCounter(CTIMECOUNTER_TYPE)` | ❌ 无「时钟类型」概念 |
| `0x6200D790` | `~CTimeCounter` | — |
| `0x6200D140` | `Start` → `[this]->vtable[0]` | ❌ |
| `0x6200D150` | `Reset` → `[this]->vtable[1]` | ❌ |
| `0x6200D160` | `Stop` | ❌ |
| `0x6200D170` | `GetTime()` → `float` **秒** | ⚠️ 我用 `Instant`/`winit dt` |
| `0x6200D180` | `GetElapsedTime()` → `float` 秒 | ⚠️ 同上 |
| `0x6200D190` | `GetAbsoluteTime()` → `float` 原始计数 | ❌ |
| `0x6200D1A0` | `GetTimerType()` | ❌ |
| `0x6200D1B0` | `SetDefaultTimerType(...)` **static** | ❌ |
| `0x6200D7A0` | `CreateTimer(type)` **protected** | ❌ |
| `0x6200CE80`/`CE90`/`CEB0` | `Is`/`Set`/`Reset`（`ms_dwState`） | ❌ |
| `0x62030678`/`0x6203067C` | `ms_dwState` / `ms_DefaultType` | ❌ |

**关键**：`CreateTimer` 在核数 >1 时会 `SetThreadAffinityMask(GetCurrentThread(), 1)`
把计时线程绑到 CPU 0（`0x6200D7A0` 区）。这是为了 `QueryPerformanceCounter`
跨核不一致的老问题。**我的实现不需要复刻**（Rust `Instant` 已经是单调的），
但要知道原版为什么这么做——见 §5.4。

### 2.5 `CMem` —— 显式内存缓冲（9 方法 + 3 静态）

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x6200A800`/`0x6200A8C0`/`0x6200A980` | 构造/拷贝/赋值/析构 | `Vec<u8>` 等价 |
| `0x62003560`/`0x62003570` | `GetPtr` / `GetSize` | ✅ `as_slice()` / `len()` |
| `0x6200AAA0` | `Alloc` | ✅ `Vec::with_capacity` |
| `0x6200ABA0` | `Free` | ✅ `Drop` |
| `0x62003540`/`0x62003550`/`0x62003580` | `Set/Reset/GetLastError` | ❌ |
| `0x620262E0` | `vftable` | — |
| `0x62030638` | `ms_cs`（静态临界区） | ❌ 原版全局堆有锁 |
| `0x62030650` | `ms_pMan`（`std::map<void*,long>` 堆表） | ❌ 原版自己管堆 |

### 2.6 `CLog` —— 日志（7 方法 + 2 静态）

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x6200A4B0` | `CLog::Open` | ❌ |
| `0x6200A580` | `CLog::Close` | ❌ |
| `0x6200A5A0`/`0x6200A5D0` | 构造/析构 | ❌ |
| `0x6200A600` | `SetLogFileName` | ❌ |
| `0x6200A620` | `CLog::Logging(const char*)` | ❌ |
| `0x6200A680` | `CLog::Flush()` **static** | ❌ |
| `0x6200A4B0`区 | `?Logging@@YAXPBD@Z` `0x6200D8C0` **自由函数** | ❌ 全局 logger |
| `0x6200D910` | `?FlushDebugStr@@YAXXZ` | ❌ DebugString 汇出 |

**`IksApp` 和 `IksSnd` 都导入 `?Logging@@YAXPBD@Z`** —— 说明日志是跨模块的公共设施。
我这边完全没有对应物。

### 2.7 自由函数：Z 编解码 + IPF 过程 + 加载

| 地址 | 名称 | 我的对应 |
|---|---|---|
| `0x620156E0` | `ZCompFn2Fn(const char*, const char*, int)` | ❌ **只有解压，没有压缩** |
| `0x62015950` | `ZUncompFn2Fn(const char*, const char*)` | ⚠️ 我有 `inflate`，但没有「文件→文件」门面 |
| `0x62015BF0` | `ZUncompressFn2Mem(char*, u8**, int*)` | ⚠️ |
| `0x62015EA0` | `ZUncompressMem2CMem(int&, CMem&)` | ⚠️ |
| `0x62016000` | `ZUncompressMem2Mem(int&, u8**, int*)` | ✅ `z0::decode_block` |
| `0x62007550` | `LoadToCMem(const char*, CMem*)` | ⚠️ 见 §8.5（mmio！） |
| `0x62006880` | `InstallIPFProc()` | ❌ WINMM IOProc 注册 |
| `0x620068E0` | `UnInstallIPFProc()` | ❌ |
| `0x6200D8C0` | `Logging(const char*)` | ❌ |
| `0x6200D910` | `FlushDebugStr()` | ❌ |
| `0x62005240` | `AdmIpfRead::MakeFileID(const char*)` | ✅ `nametable::filehash`（有偏差，§8.2） |

### 2.8 `CRITICAL_SECTIONEX@AdmCMem`

`0x62003500`/`0x62003510`/`0x62003520` —— RAII 锁包装。Rust 侧不需要。

---

## 3. IksApp.dll 导出表（113 个具名 / 112 有名字）

`660 个函数，代码 81,743 B。导入：KERNEL32 78 / USER32 43 / Iks2DGrp 9 / IksBase 8 / ole32 2 / d3d8 1。`

### 3.1 `CAppFrame` —— 窗口框架（62 个）

**生命周期**：`CAppFrame` `0x620E1000` / `~CAppFrame` `0x620E1130` /
`InitModulePath` `0x620E11A0` / `Create` `0x620E11E0` / `Run` `0x620E1320` /
`WndProc` `0x620E13E0` / `MsgProc` `0x620E1410`。

**消息处理虚函数**（`vftable @0x620F7294`，24 槽）：

| 槽 | 方法 | 谁调它 |
|---|---|---|
| `+0x08` | `OnApp(I, I, J)` | `MsgProc`：消息 `0x8000..0xBFFF` |
| `+0x0C` | `OnChar(D, J)` | `WM_CHAR`(0x102) |
| `+0x10` | `OnClose()` | `WM_ENDSESSION` / `PostClose` |
| `+0x20` | `OnDisplayChange(K,K,K)` | `WM_DISPLAYCHANGE`(0x7E) |
| `+0x28` | `OnDropFiles(I)` | `WM_DROPFILES` |
| `+0x2C` | `OnKeyDown(H, J)` | `WM_KEYDOWN`(0x100) |
| `+0x30` | `OnKeyUp(H, J)` | `WM_KEYUP`(0x101) |
| `+0x34` | `OnLButtonDblClk(I, POINT)` | `WM_LBUTTONDBLCLK` |
| `+0x38` | `OnLButtonDown` / `+0x3C` `Up` | |
| `+0x40` | `OnMButtonUp` / `+0x44` `DblClk` / `+0x48` `Down` | **顺序不自然**（Up 在 Down 前） |
| `+0x4C` | `OnMouseWheel(I, F, POINT)` | `WM_MOUSEWHEEL`(0x20A) |
| `+0x50` | `OnMouseMove` | |
| `+0x54` | `OnQueryEndSession` | `WM_QUERYENDSESSION` |
| `+0x58` | `OnQueryOpen` | `WM_QUIT` |
| `+0x60`/`+0x64`/`+0x68` | `OnRButtonDblClk`/`Down`/`Up` | |
| `+0x6C`/`+0x70` | `OnSysKeyDown`/`Up` | `WM_SYSKEYDOWN`(0x104)/`UP`(0x105) |
| `+0x74` | `OnUser(I, I, J)` | 消息 `0x400..0x7FFF` |
| — | `OnCommand(I, J)` | `WM_COMMAND`(0x111) |
| — | `OnCreate(HWND, CREATESTRUCT*)` | `WM_CREATE` |
| — | `OnDestroy()` | `WM_DESTROY` → `PostQuitMessage` |
| — | `OnPaint()` | `WM_PAINT` |

**窗口/DC 包装**（全部是 1:1 passthrough）：
`GetClientRect`/`GetWindowRect`/`GetWindowTextA`/`SetWindowTextA`/`IsIconic`/
`SetWindowPos`/`PostMessageA`/`SendMessageA`/`SetIcon`/`DrawMenuBar`/`GetMenu`/
`GetSystemMenu`/`SetMenu`/`SetCapture`/`ReleaseCapture`/`ClientToScreen`/
`ScreenToClient`/`GetDC`/`ReleaseDC`/`SetActiveWindow`/`GetModulePath`/
`GetLastError`/`SetLastError`/`PostClose`/`CheckWheelMessage`/`operator HWND`。

### 3.2 `CD3DFrame` —— D3D 帧循环（45 个）

`vftable @0x620F7398`，48 槽，**继承 `CAppFrame` 的 24 槽**，新增：

| 槽 | 方法 |
|---|---|
| `+0x78` | `Create(tagD3DAppCreateState*)` |
| `+0x7C` | `Run()` |
| `+0x80` | `PostClose()` |
| `+0x84` | `ConfirmDevice(const _D3DCAPS8&, K, _D3DFORMAT)` |
| `+0x88` | `OnInitApp` / `+0x8C` `OnInitDevice` / `+0x90` `OnValidateDevice` |
| `+0x94` | `OnUpdateFrame(float)` ← **`on_frame(dt)` 的对应物** |
| `+0x98` | `OnScene` |
| `+0x9C` | `OnInvalidateDevice` / `+0xA0` `OnDeleteDevice` / `+0xA4` `OnCleanupApp` |
| `+0xA8` | `OnIntervalEvent(K)` ← **固定间隔脉冲，我完全没有** |
| `+0xAC` | 常量 `1.0f` |

其余：`Is`/`Set`/`Reset`（位域）/`GetD3D`/`GetD3DDevice`/`GetCurrentFPS`/
`IsGDISurfaceFront`/`Present`/`PresentGDISurface`/`GetDeviceClearParam`/
`SetDeviceClearParam`/`LoadCursorA`/`EnumDevice`/`FindDepthStencilFormat`/
`ResetPresentParam`/`InitDevice`/`ToggleScreenMode`/`ResetScreenMode`/
`ResetDevice`/`ForceWindowed`/`CleanupDevice`/`AdjustWindow`/`IsFullScreen`/
`Pause`/`GetCurrentSurfaceNo`/`RenderScene`/`MsgProc`。

### 3.3 两个 `CreateState` 结构

`tagAppCreateState`（`0x620E12E0`/`0x620E13C0`）与
`tagD3DAppCreateState`（`0x620E1CD0`/`0x620E1D10`）—— 只是「创建参数打包」结构，
Rust 里对应 `struct CreateOptions`，✅ 语义已覆盖。

---

## 4. 对账表（本节最重要）

逐项对照「原版能力 → 我的 crate」。**故意把「我实现了但语义不同」的项也列进来**，
那才是危险的。

| # | 原版能力 | 地址 | 我的实现 | 状态 | 说明 |
|---|---|---|---|---|---|
| 1 | IPF 容器解析 | `CIpfRead::*` | `fmt_hub::archive` | ✅ | 头 8 字节 + count×12，实测吻合 |
| 2 | 分卷定位 `offset>>28` | `OpenInternalFile` | `archive` | ✅ | docs/02 已验 |
| 3 | Z0 解压（raw deflate） | `ZUncompressMem2Mem` | `fmt_hub::z0` + `inflate` | ✅ | 我抽样 10/10 复验过 |
| 4 | **Z0 压缩** | `ZCompFn2Fn` | 无 | ❌ | 只影响「生成资源包」，不影响运行期。低危 |
| 5 | 文件名哈希 | `MakeFileID` | `nametable::filehash` | ⚠️ | **字节 vs Unicode 字符**，见 §8.2 |
| 6 | IIDX 解析 | `CIdxRead::Open` | `fmt_tbl::Iidx::parse` | ✅ | 14 字段结构一致 |
| 7 | IIDX 段哈希 | `OpenSection` 内联 | `iidx_hash` | ✅ | `%0xFFF9D7` + `0xFF800000` 判定一致 |
| 8 | **段打开状态机** | `OpenSection`/`CloseSection` | 无 | ⚠️ | 我每次按段名线性查。功能等价，**性能差一档**（每次查 O(nsec)）。不影响正确性 |
| 9 | **Key→Str 两级 API** | `impl_GetStrFromKey` | `get`/`get_str` | ✅ | |
| 10 | **整数解析** | `GetIntFromIdx` → msvcrt `strtol(...,0)` | `parse_int` | ❌ | **缺八进制**，见 §8.6。会读错值 |
| 11 | `LastError` 错误码 | `Set/GetLastError` | `Result` | ✅ | 语义等价，形态不同。不需要复刻错误码 |
| 12 | `CLog` 跨模块日志 | `?Logging@@YAXPBD@Z` | 无 | ❌ | 无调试手段，见 §9 |
| 13 | `CMem` 显式缓冲 | `CMem::*` | `Vec<u8>` | ✅ | 语义等价 |
| 14 | **`CMMTimer` 多计时器** | `CMMTimer::*` | `on_frame(dt)` | ❌ | 见 §5。自动翻页会偏 |
| 15 | **`CTimeCounter` 类型化时钟** | `CTimeCounter::*` | `Instant` | ⚠️ | 我用单一时钟；原版 QPC / timeGetTime 二选一 + 绑核 |
| 16 | **`on_frame(float dt)` 秒** | `CD3DFrame::OnUpdateFrame` `+0x94` | `rt_gfx::App::on_frame(dt)` | ✅ | 都是**秒**、都是 float。一致 |
| 17 | **`OnIntervalEvent(uint)`** | `CD3DFrame::IntervalEvent` `0x620E47A0` | 无 | ❌ | 固定帧率脉冲，我有累加器可替代 |
| 18 | FPS 统计 | `UpdateFrame` `[+0x304]` | 无 | ❌ | 纯调试信息，低危 |
| 19 | `Present` / 三缓冲 | `Present` `0x620E1E70` | wgpu surface | ✅ | D 级，不需要复刻 |
| 20 | `ToggleScreenMode` | `0x620E3E50` | 无 | ❌ | 全屏切换。见 §9 |
| 21 | `EnumDevice` / `FindDepthStencilFormat` | `0x620E2580`/`0x620E36C0` | 无 | ✅ | D3D8 时代产物，现代方案取代 |
| 22 | `OnDisplayChange` | `0x620E18D0` | 无 | ❌ | 改分辨率时不重建 surface。实机可能白屏 |
| 23 | **`WM_MOUSEWHEEL` 处理** | `OnMouseWheel` `+0x4C` | `InputEvent::Wheel` | ✅ | **原版有且 exe 真的消费**：基类是空桩，exe 子类 vtable(`0x4D36C0`)+0x4C = `0x4048A0` 有完整转发。我 docs/31 写「原版没有」是**双重错误**，见 §8.1 |
| 24 | 键盘 VK 分发 | `OnKeyDown` `+0x2C` | `key_to_input` | ✅ | 层位置对：`IksApp` 只分到虚函数 |
| 25 | 鼠标坐标符号 | `MsgProc` `movsx` | `to_game_coords` | ✅ | 原版取**有符号** 16 位，我也按 i32 处理 |
| 26 | IME / `Imm*` | 无导入 | 无 | ✅ | 原版不用 IME，我也不该用 |
| 27 | `GetAsyncKeyState` 修饰键 | exe 25 处 | `SkipHeld(bool)` | ✅ | 只 Ctrl 需要持续态，与原版一致 |
| 28 | **字体：系统 GDI 光栅化** | `Iks2DGrp` `GetGlyphOutlineA` | `fmt_font` + `ab_glyph` | ✅ | 方向正确，见 §6 |
| 29 | **字体平滑开关** | `SetFontSmooth(H)` | `ab_glyph` 默认灰度 | ⚠️ | 原版可切**1 位硬边**，我固定灰度 |
| 30 | `FONT_EX` 图标（T32） | `SetFontTable` | 无 | ❌ | 心形/三角/数字图标。**我文档说「不做」，但没做也不报错** |
| 31 | `FONT_COLOR` 调色板 | `0x6208A280` | `FONT_COLORS` | ✅ | 8 色，见 fmt-font/layout.rs |
| 32 | 行宽 46 字节 + 禁则 | `0x421AC0` | `layout::wrap` | ✅ | docs/20 已验 |
| 33 | **DBCS 步进 `CharNextExA`** | USER32 导入 | `gbk::decode` | ⚠️ | 我用 GBK 查表切分，原版用系统 API。**结果应当一致**，但边界（半个双字节）不同 |
| 34 | `MulDiv(15,96,72)` = 20 | `0x40EE0D` | `BODY_CELL_HEIGHT = 20` | ✅ | 我复算了：`push 15,96,72` → MulDiv(15,96,72)=20 ✓ |
| 35 | `CreateFontA(charset=0x86)` | 同上 | GBK | ✅ | 0x86 = GB2312_CHARSET |
| 36 | `mmio*` / RIFF 解析 | `LoadToCMem` | 无 | ❌ | 音频容器。见 §8.5 |
| 37 | `?InstallIPFProc` | `0x62006880` | 无 | ✅ | WINMM IOProc 只是让 `mmioOpenA` 认 `.pak`。现代替代不需要 |
| 38 | 跨模块 DLL 边界 | 3 个 DLL | 单 bin 多 crate | ✅ | 由架构决定，不需要模拟 |
| 39 | `std::map` 计时器表 | `mgr+0x34` | 无 | ❌ | 见 §5 |
| 40 | **计时线程绑核** | `0x6200D7A0` | 无 | ✅ | 现代 `Instant` 不需要 |

---

## 5. 专题：`CMMTimer` 与 `on_frame(dt)` 是否等价

### 5.1 原版计时器的真实结构

`CMMTimer` 对象**自己几乎不存东西**——只存一个 4 字节「最近创建的事件指针」缓存（`+0`）。
真正的状态在一个**进程级单例**里：

```
[0x6203066C] = GlobalTimerMgr*     ; 懒创建于 CMMTimer ctor 0x6200C3E0
[0x62030664] = refcount
```

`GlobalTimerMgr` 布局（由 `0x6200B720` ctor 逐字段赋值得出）：

| 偏移 | 内容 |
|---|---|
| `+0x18` | 计时线程 A 事件（`CreateEventA`） |
| `+0x1C` | 计时线程 B 事件 |
| `+0x20` | `timeSetEvent` 返回的 WINMM timer id |
| `+0x24` | 当前周期 ms（初值 **1**） |
| `+0x28` | 当前周期 ms（初值 **1**，供 `timeBeginPeriod`） |
| `+0x2C` | **线程 id 输出槽**（`_beginthreadex` 的第 6 实参 `&lpCriticalSection[1].SpinCount` 就写在这）。**不是状态，可忽略** —— 见下方 U3 已解决 |
| `+0x30` | 关闭事件 |
| `+0x34` | `std::map` 根：**按到期时间排序的事件表** |
| `+0x38` | 该 map 的哨兵节点 |
| `+0x3C` | 比较器 |
| `+0x44` | `CTimeCounter` |
| `+0x4C` | 缓存的「现在」（ms） |
| `+0x50` | 状态位（`test [..+0x50], 1` = 已启动） |

单个事件节点 32 字节（`0x6200BF80` 分配 0x20）：

| 偏移 | 内容 |
|---|---|
| `+0x00` | 到期时间（绝对 ms，= `elapse + mgr->+0x4C`） |
| `+0x04` | 周期（ms，= `elapse`） |
| `+0x08` | **一次性标志**（初值 **1**；`0` 才续期 → 见 §5.2(c)） |
| `+0x0C` | `hWnd`（消息模式） |
| `+0x10` | `msg` |
| `+0x14` | `wParam` |
| `+0x18` | `lParam` |
| `+0x1C` | `hEvent`（句柄模式） |

### 5.2 三个关键机制

**(a) 底层是 WINMM 周期回调线程，不是帧率**

`0x6200BBD0`：
```
timeGetDevCaps(&caps, 8)
timeBeginPeriod(max(gmr->+0x28, caps.wPeriodMin))
timeSetEvent(period, 0, callback_0x6200BBB0, 0, 0x11)   ; 0x11 = TIME_PERIODIC|TIME_KILL_SYNCHRONOUS
```
`0x11 = 1 (TIME_PERIODIC) | 0x10 (TIME_KILL_SYNCHRONOUS)`。周期初值 **1 ms**。
`callback_0x6200BBB0` → `0x6200BB7` 起线程 → 线程循环 `0x6200BCC0`：

```
loop:
    WaitForMultipleObjects(2, {mgr+0x18, mgr+0x1C}, FALSE, 3000)
    if (ret == 0) pump_expiry(0x6200BD10)     ; 第一个事件：到期检查
    if (ret == 1) return                       ; 第二个事件：退出
    (超时也继续循环)
```

**所以到期检查的频率 = 1 kHz，与画面帧率完全无关。**

```c
EnterCriticalSection(mgr);
now = (unsigned)(mgr->clock->vtable[+0x14]() * 1000.0);   // ★ 见下方「时间源」
mgr[3].LockCount = now;                                   // mgr+0x4C 缓存 now
for (node = first(mgr->map); node != sentinel; node = next(node))
{
    if (node->expiry > now) break;
    if (node->hWnd)        PostMessageA(node->hWnd, node->msg, node->wParam, node->lParam);
    else if (node->hEvent) SetEvent(node->hEvent);
    else                   node->flags = 1;
    if (!node->flags) { node->expiry += node->period; continue; }   // 周期型
    if (node->hEvent) CloseHandle(node->hEvent);
    free(node); erase(node);                                        // 一次型
}
LeaveCriticalSection(mgr);
```

**时间源（回答问题 2 必要前提，伪代码确证）：**

`+0x14` 槽在两个时钟实现里分别是：

| 实现 | vtable | `+0x14` 槽（`GetAbsoluteTime`） |
|---|---|---|
| type 0（默认）| `off_62026310` | `0x6200D570`：`QueryPerformanceCounter`，返回 `count / freq`（**秒**，double） |
| type 1 | `off_6202632C` | `0x6200D740`：`timeGetTime() * 0.001`（**秒**） |

`CTimeCounter::CreateTimer` 伪代码确证选择规则：
```c
if (a2 == 0x7FFFFFFF) v6 = CTimeCounter::ms_DefaultType;   // 通配符 → 默认
if (ms_dwState & 1) {                                      // 已初始化过
    if (!v6 && (ms_dwState & 2)) this[1] = 0;              // QPC 可用 → type 0
    return this[1] ? sub_6200D5B0 /*timeGetTime*/ : sub_6200D390 /*QPC*/;
} else {
    ms_dwState |= 1;
    if (QueryPerformanceFrequency(&f)) { ms_dwState |= 2; this[1] = 0; }
    return CreateTimer(v6);                                 // 递归一次
}
```
`ms_DefaultType` 初始为 `0`（BSS），`SetDefaultTimerType` 只在传入 `0x7FFFFFFF` 时才写 `1`。
**所以原版默认走 `QueryPerformanceCounter`，`timeGetTime` 只是降级路径。**

**这直接回答了「会不会因为用了 `GetTickCount` 而在长会话里漂移」：不会。**
原版用的是 QPC 绝对时间，精度远高于毫秒。真正需要担心漂移的是**我这边的 float 累加**。

**(c) 一次型 / 周期型由节点 `+8` 决定，**创建时由调用方指定**

由于伪代码已可用，这一段由推测升级为确证。`sub_6200BF80`（3 参实现）：

```c
v9 = alloc(0x20);
v9[2] = 1;                      // +8 初值 = 1（一次型）
...
a2[7] = CreateEventA(0,0,0,0);  // +0x1C = hEvent
if (a2[7]) {
    *a2     = elapse + mgr->now;   // +0x00 到期绝对时间
    a2[1]   = elapse;              // +0x04 周期
    a2[2]   = a4;                  // +0x08 ★ 由第 4 个实参覆盖
    ...
    sub_6200C740(...);             // 插入 mgr+0x34 的 map
    *out = a2; return 0;
}
```

**所以「一次型 / 周期型」是 `SetTimerEvent` 的实参，不是事后翻转的状态。**
- `+8 != 0` → 到期后 `CloseHandle` + 释放节点（一次型）
- `+8 == 0` → 到期后 `expiry += period` 续期（周期型）

**⚠️ 这推翻了我先前的描述。** 我原先写「由信号标志动态决定、可被外部翻转」——
错。`ForceSignalEvent` 并不改这个标志（见下）。

`CMMTimer::ForceSignalEvent` → `sub_6200C240` 伪代码：
```c
sub_6200CE00(&v7, &a2);                  // 在 map 里按 key 定位
if (v4 == 哨兵 || !*(_DWORD*)(v5 + 28))  // +0x1C 即 hEvent
    return 0xF1FFFFFF;                   // 没有事件句柄 → 失败
SetEvent(*(HANDLE*)(v5 + 28));           // ★ 只是 SetEvent
return 0;
```
**它只是「手动提前触发一次事件」**，对消息模式（`hEvent == 0`）一律返回 `0xF1FFFFFF`。
不存在「翻转一次型/周期型」的能力。

**错误码**（实测，三个函数一致）：
`0` = 成功 / `0xF1FFFFFF` = 参数无效或找不到节点 / `0x31FFFFFE` = 分配或 `CreateEventA` 失败。

### 5.3 两个 `SetTimerEvent` 重载（伪代码确证）

| 重载 | 地址 | 分派目标 | 行为 |
|---|---|---|---|
| `SetTimerEvent(K elapse, H res)` | `0x6200C640` | `0x6200BF80` | **`CreateEventA(0,0,0,0)`**，节点 `+0x1C = hEvent`。**等待方自己 `WaitForSingleObject`** |
| `SetTimerEvent(HWND, I id, I elapse, J flags, K res, H msg)` | `0x6200C600` | `0x6200BE50` | **不建事件**，填 `hWnd/msg/wParam/lParam`，泵里 `PostMessageA` 进窗口队列 |
| `CMMTimer::ForceSignalEvent(handle)` | `0x6200C6E0` | `0x6200C240` | 手动 `SetEvent`（仅句柄模式） |

两个 `Add` 实现都做同一件事：
```
expiry = mgr->now(+0x4C) + elapse     ; 插入 mgr+0x34 的 map
node->period = elapse
node->flags  = ???                     ; +8：0=周期型，非0=一次型
```

**参数顺序已由伪代码钉死**（先前的汇编推断有误，此处以伪代码为准）：

```c
// 3 参（0x6200BF80）：a2=out, a3=elapse, a4=flags
int CMMTimer::SetTimerEvent(this, a2 /*elapse*/, a3 /*flags*/)
{ *this = sub_6200BF80(mgr, &a3, a2, a3); return a3; }

// 6 参（0x6200BE50）
int CMMTimer::SetTimerEvent(this, HWND a2, uint a3 /*id*/, uint a4 /*elapse*/,
                            int a5, uint a6, int a7 /*flags*/)
{ *this = sub_6200BE50(mgr, &a7, a2, a3, a4, a5, a6, a7); return a7; }
```

- 节点 `+0x00 = elapse + mgr->+0x4C`
- 节点 `+0x04 = elapse`
- 节点 **`+0x08 = flags`**（第 4 / 第 7 个实参）

**⚠️ 因此 `+8` 不是「信号标志」，是「一次性」标志**，含义是
`非 0 → 到期即销毁`、`0 → 到期后续期`。

**⚠️ 另一个陷阱**：`mgr->+0x4C` 是**上一次泵跑时缓存的 now**，不是调用时刻的 now。
所以「创建计时器」与「真实当前时间」最多差一个泵周期（1 ms）。影响可忽略，
但解释了为什么原版计时精度是「1 ms 量级」而不是精确。

### 5.4 exe 里谁在用哪个重载（实测全部调用点）

`SetTimerEvent(K,H)` **8 处**：`0x4029CD` `0x423DD5` `0x424DE8` `0x425F79`
`0x4294A4` `0x429833` `0x429ABA` `0x443BE9`。
`SetTimerEvent(HWND,…)` **2 处**：`0x40B54F`（`msg=0x7400`, 400ms）、
`0x41AC02`（`msg=0x5849`, 15000ms）。
`DeleteTimerEvent` **13 处**：`0x401ACF` `0x40264F` `0x4029B2` `0x41AD54` `0x423B4E`
`0x423DB9` `0x425DF0` `0x425F58` `0x4266D1` `0x4295E6` `0x4298E9` `0x429C05` `0x443C78`。

**⚠️ 初版这里也写错了**（写成 7 处 / 21 处）。错因是拿不等式扫的，
跳表/对齐填充让线性反汇编失步，漏了调用点。
后来改用**字节模式** `ff 15 <IAT VA>` 直接搜 `.text` 才数准 —— 这个方法不依赖指令解码，
对 `call dword ptr [IAT]` 这种固定编码可靠得多。**数调用点别用线性反汇编。**

**8 个 3 参调用点的 flags 实参（逐个解出 push 序列）：**

| 调用点 | `elapse` | `flags` | 类型 |
|---|---|---|---|
| `0x4029CD` | `5` | `0` | **周期型 5 ms** |
| `0x423DD5` | `0x320`=800 | `1` | 一次性 800 ms |
| `0x424DE8` | 1500/2500/300 | `0`（`ebx`）| **周期型**（自动翻页）|
| `0x425F79` | `0x14`=20 | `1` | 一次性 20 ms |
| `0x4294A4` | `max(x*20,50)` 动态 | `0` | **周期型**（动态周期）|
| `0x429833` | `0x32`=50 | `esi` | 50 ms，flags 取决于 `esi` |
| `0x429ABA` | `0x32`=50 | `edi` | 50 ms，flags 取决于 `edi` |
| `0x443BE9` | `0x10`=16 | `ebx` | 16 ms，flags 取决于 `ebx` |

**这说明周期型不是边缘用法**：8 处里至少 3 处明确是周期型（`0x4029CD` 5 ms、
`0x424DE8` 自动翻页、`0x4294A4` 动态），另有 2 处（`0x429833`/`0x429ABA`，均 50 ms）
flags 来自寄存器、运行时决定。原版大量用「周期定时器 + 零超时轮询」这个模式，
**而不是我初版以为的「一次性 + 反复重建」**。这对理解原版整体风格很重要：
`WaitForSingleObject(handle, 0)` 语义下，周期型和一次性行为几乎一样
（都只推一次就删），所以**我的 `deadline` 方案对两者都成立**。
`elapse` 的分布也值得记：5 / 16 / 20 / 50 / 50 / 300 / 800 / 1500 / 2500 ms，
**没有一个是 0，最密的 5 ms** —— 这是「游戏逻辑节拍」而非「帧同步」。

**自动翻页就是 `0x424DE8`**（本次核对的最重要单点，逐指令验证）：
```
0x424DC6  mov eax, [esp+0x4c]      ; 速度档
0x424DCA  dec eax
0x424DCB  je  0x424DDE             ; 档 == 1
0x424DCD  dec eax
0x424DCE  je  0x424DD7             ; 档 == 2
0x424DD0  mov eax, 0x12C           ; 其他 → 300
0x424DD7  mov eax, 0x9C4           ;       2500
0x424DDE  mov eax, 0x5DC           ;       1500
0x424DE3  mov ecx, [ebp+0x28]
0x424DE6  push ebx                 ; ★ 第 2 实参 = flags = ebx
0x424DE7  push eax                 ; ★ 第 1 实参 = elapse
0x424DE8  call [0x4D32D4]          ; CMMTimer::SetTimerEvent(ulong,int)
0x424DEE  mov ecx, [ebp+0x28]
0x424DF1  push eax
0x424DF2  mov [ebp+0x25E0], eax    ; 存 event
0x424DF8  call [0x4D32D8]          ; CMMTimer::GetEventHandle(void*)
0x424DFE  mov [ebp+0x25E4], eax    ; 存 hEvent
```

导入已确证：`0x4D32D4` = `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z`，
`0x4D32D8` = `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z`（都来自 `IksBase.dll`）。

**⚠️ 这里我原先判错了，必须更正。**
`ebx` 在本函数入口由 `push ebx` 保存、函数体内多处用作「0 常量」
（`cmp [ebp+0x25E0], ebx` 即「指针是否为空」），到 `0x424DE6` 时 **`ebx == 0`**。
所以第 2 实参 **flags = 0** → 按 §5.2(c)，`+8 == 0` 是**续期**分支 → **这是周期型计时器，不是一次性**。

**这个更正很重要，因为它改变了原版的行为模型**：
- 我原先写「建一次性 → 到期 → 推进 → 删掉 → 重建」。
- 实际是「**建一个周期型计时器，每 N ms 自动续期并反复 SetEvent**」。
  `SetEvent` 在事件已置位时不叠加（Win32 语义），所以语义上等价于
  「一个一直挂着、每 N ms 自己置位的闹钟」。
- 推进后 `sub_4266C0` 调 `DeleteTimerEvent` 删掉它，**下一轮再建**。
  之所以「每轮重建而不是复用」，看代码是因为这是 `Adv` 显示一条新文本时的固定流程，
  delete/null 清零是为了防止重复推进（`+0x25E0` 用作「已有计时器」的判断，
  见 `0x424D3B cmp [ebp+0x25E0], ebx` + `jne` 跳过创建）。

**对实现的影响：没有变差，反而更简单。**
周期型 + 每轮删除，与「一次性 + 每轮新建」在我的实现里都归结为同一件事：
**每次显示一段正文时挂一个 `deadline: Instant`**。不需要周期概念，因为
推进一次就删掉。所以 §5.5 的修法建议（`deadline: Instant`）**依然成立**。

然后**轮询** `0x426650`：
```
if (![esi+0xF148]) return            ; UI 已隐藏 → 不翻页
if ([esi+0x130] != 5) return          ; 不在 ADV 正文态
if ([esi+0x134] != 3) return
if (![esi+0x25E4]) return             ; 没有事件句柄
if (GetActiveWindow() != 游戏窗口) return   ; 窗口失焦 → 不翻页
if (WaitForSingleObject([esi+0x25E4], 0) != 0) return   ; 未到期
sub_424F40(this, 0)                   ; 推进
sub_4266C0(this)                      ; 删掉计时器（下一轮重新建）
```

**关键点**：`WaitForSingleObject(handle, 0)` —— **零超时轮询**。它不做阻塞等待，
只在每帧被问到的时候看一眼。所以**自动翻页的精度取决于这个函数被调用的频率**
（帧率），但**倒计时本身由 1 kHz 线程维护，不受帧率影响**。

**⚠️ 但注意「周期型」带来的一个后果**：因为计时器每 N ms 自己 `SetEvent` 一次，
而轮询是零超时的，所以**实际上第一次到期后，事件会一直是置位状态**。
只要轮询晚了一帧，它看到的就是「已置位」，立刻推进 —— 不会累积多个「欠账」。
这恰好证明原版**不追求精确**：它要的是「到点了就翻，晚一帧无所谓，但绝不能因为掉帧而越拖越慢」。

这里还有一个**副作用要注意**：`SetEvent` 后事件不会自动复位（`CreateEventA(0,0,...)`
的 `bManualReset=0`，是自动复位事件）。自动复位事件在**有一个线程等到它**时会自动清零。
所以 `WaitForSingleObject(handle,0)` 返回 `WAIT_OBJECT_0` 的同时就把事件清掉了。
这正是「只推进一次」的保证 —— **靠的是 Win32 自动复位语义，不是靠删计时器**。
我如果只写 `deadline` 而没有「消费即清除」的语义，**连续两帧判断 `now >= deadline`
会连推两次**。这是实现时必须显式处理的点（推进后立刻把 deadline 置为「无」）。

### 5.5 判定

| 维度 | 原版 `CMMTimer` | 我的 `on_frame(dt)` | 等价？ |
|---|---|---|---|
| 时间源 | **QPC**（默认）/ `timeGetTime`（降级），1 kHz 独立线程 | `Instant::now()` 每帧取样 | 精度相当 |
| 到期判定 | 绝对到期时间比较，在 1 kHz 线程里 | 每帧累加，`acc >= target` | **不等价** |
| 掉帧行为 | 倒计时不受影响，只晚一帧才发现 | 累加器**吃掉**截断后的 dt，长计时系统性偏慢 | **不等价** |
| 长会话累积 | 无累积误差（绝对时间） | 有 float 累积误差（`f32` 累加上千次） | **不等价** |
| 多计时器 | map 里 N 个独立事件 | 我只有单一累加器 | **不等价** |
| 一次性/周期性 | `SetTimerEvent` 的 flags 实参（8 个调用点里至少 3 处周期型）| 我要自己写状态机 | 语义可表达 |
| 消息投递 | `PostMessageA` 进窗口队列 | 无队列，直接函数调用 | **不等价** |
| 打字机 | **不用 CMMTimer** | 帧累加 | **等价** ✓ |
| 自动翻页 | 用 CMMTimer | 帧累加 | **不等价** ✗ |

**结论（回答问题 1）**：

0. **先否掉一个担心**：「原版用 `GetTickCount` 所以在长会话里不漂移」这个前提**不成立**——
   恰恰相反，原版用 QPC（`CTimeCounter` 默认 type 0），而**用 float 逐帧累加的那一方（我）才会漂移**。
   但这不影响结论，因为**打字机根本不用计时器**（见下）。真正的风险在自动翻页。

0.5 **再纠正一个我自己的误解**：我初版以为原版是「建一次性计时器 → 到期 → 删 → 重建」。
   实际上 8 个调用点里至少 3 处传 `flags=0` 建的是**周期型**。这不影响结论
   （零超时轮询下两者行为几乎一致），但说明原版的设计意图是
   「**常驻周期心跳 + 用完手动删**」，而不是「一次性闹钟」。
   我的 `deadline: Option<Instant>` 两种都能表达，选哪种无所谓。

1. **打字机用帧累加是对的**，`docs/34` 的结论成立。`sub_62090EC0` 唯一的输入是
   `[esp+0x14]`（dt ms），`sub [esi+0x90], eax` 是纯减法累加，**没有任何计时器参与**。
   原版打字机本身就有「掉帧 = 字跳着出」的缺陷，我的实现如实复刻了这一点。
   **所以打字机不需要改。**

2. **自动翻页不等价，且会出错**。原版：建一次计时器 → 到期 → 推进 → 删计时器 → 重建。
   真实等待时长由 QPC + 1 kHz 线程保证 ≈1500/2500/300 ms。
   我的实现如果也用 `on_frame(dt)` 累加，则：
   - 掉帧到 20 fps 时，dt = 50 ms，累加粒度 50 ms → 1500 ms 会变成 1500~1550 ms（可接受）
   - **但 `MAX_FRAME_DT = 0.1` 截断会直接吃掉时间**。一次 500 ms 卡顿被截成 100 ms，
     自动翻页就**变慢 400 ms**。这是 `rt_gfx` 的截断策略与「用 dt 做长计时」的根本冲突。
   - 连续掉帧会让每帧都只推进 100 ms 而真实过了更久 → **系统性偏慢，且偏慢量随时间累积**。

3. **不建议为此引入计时器线程**。原版 `WaitForSingleObject(handle, 0)` 的零超时轮询
   说明**它自己也不要求精确**，只要求「别因为掉帧而变慢」。正确做法是：
   记录 `auto_page_deadline: Instant`，每帧比较 `Instant::now() >= deadline`。
   这既避开了 dt 截断，也避开了 float 累积。**这是修正，不是复刻。**

4. **`ForceSignalEvent` 的语义我没有对应物，但也不需要。**
   伪代码确证它只是「手动 `SetEvent`」——而且对消息模式（`hEvent == 0`）
   直接返回 `0xF1FFFFFF` 失败。它**不能**把一次性计时器改成周期型
   （我先前的描述是错的，见 §5.2(c)）。
   `IksSnd` 导入它大概是为了「立刻触发一次音频回调」。我无音频定时需求，
   ❌ 缺失不影响当前功能。

---

## 6. 专题：字体方向

### 6.1 `IksBase` 完全不碰字体（决定性证据）

```
IksBase.dll 导入表：
  KERNEL32  94
  WINMM     12
  USER32     5   ← CharLowerBuffA, CharNextExA, CharPrevExA, PostMessageA, wsprintfA
  GDI32      0
```

`GDI32 = 0`。**`IksBase` 里没有任何一条字体/字形/DC 相关调用。**
所以「`IksBase` 是否自己做字形光栅化」的答案是**否**。

### 6.2 光栅化在 `Iks2DGrp`，方式是 **GDI 动态炸位图 + 每字缓存**

```
Iks2DGrp.dll GDI32 导入（9 个，其中字体相关 7 个）：
  CreateFontIndirectA  0x62084ABE 区
  GetGlyphOutlineA     0x620873CB / 0x62087431 / 0x620874A6
  GetTextMetricsA      0x62085299 / 0x6208A420 (CGMan::GetTextMetricsA)
  SelectObject         0x62087418 / 0x620874DC
  CreateCompatibleDC / GetDC / ReleaseDC
```

**`GetGlyphOutlineA` 的格式参数是算出来的**（`0x62087397`）：
```
mov  esi, [edx+8]      ; 平滑开关
neg  esi
sbb  esi, esi          ; 0 或 -1
and  esi, 5            ; 0 或 5
inc  esi               ; 1 或 6
push esi               ; uFormat
```
- 开关 == 0 → `uFormat = 1` = **`GGO_BITMAP`**（1 位硬边）
- 开关 != 0 → `uFormat = 6` = **`GGO_GRAY8_BITMAP`**（8 位抗锯齿）

平滑开关由 exe 调 `CGMan::SetFontSmooth(1)` 打开（`0x42E2EB`、`0x468900`，
`push 1`）。所以**默认是灰度抗锯齿**。

**不是 T32 图集**。`GetGlyphOutlineA` 是「给我这个字符的位图」，
返回的是当场从系统字体炸出来的像素。每字结果缓存在 `[ebx+0x7C]`（字符码比较）。

### 6.3 字体名与字号：exe 建，DLL 用

`0x40ED80`（`AdvUi_CreateWindows`）里：
```
hdc = GetDC(hwnd)
h   = MulDiv(15, 96, 72)      ; push 0x48,0x60,0xf → MulDiv(nNumber=15,nNum=96,nDen=72) = 20
                              ; ★ 注意 push 顺序：最后 push 的 0xf 才是 nNumber
[ebp+0x124C] = h
ReleaseDC(hwnd, hdc)
CreateFontA(-h, 0,0,0, 0,           ; cHeight = -20
            0,0,0,                   ; italic/underline/strikeout
            0x86,                    ; iCharSet = GB2312_CHARSET
            2, 1, 2,                 ; outPrecision=2, clipPrecision=1, quality=2
            1,                       ; pitchAndFamily=1
            "黑体")                  ; 0x4E6DF8 = GBK BA DA CC E5
[ebp+0x1248] = hfont
prev = Iks2DGrp!CGMan::SetFont(cgman, hfont)
DeleteObject(prev)                   ; 删的是 SetFont 的**返回值**（旧字体），不是新句柄
```

`Iks2DGrp` 自己的 `CreateFontIndirectA`（`0x62084ABE` 区）用的是
`0x6210C358 → 0x6211B32C` 处的字符串 = Shift-JIS `82 6C 82 72 20 83 53 83 56 83 62 83 4E`
= **「ＭＳ ゴシック」**，作为**默认/兜底字体**。中文「黑体」由 exe 通过 `SetFont` 注入。

### 6.4 判定

**方向对。** 我的 `crates/fmt-font` 说「正文用系统 `CreateFontA("黑体")`，不是 T32 字模」
——**完全正确**，且 `BODY_CELL_HEIGHT = 20` 的数字也对（我复算了 `MulDiv` 的参数顺序）。
「T32 只用于 `FONT_EX` 图标」也对。

**三处细节偏差**（都不致命，但属于「看起来好、其实不一样」）：

| 偏差 | 原版 | 我的 | 影响 |
|---|---|---|---|
| 抗锯齿 | 可切 `GGO_BITMAP`（1 位硬边）/ `GGO_GRAY8_BITMAP` | `ab_glyph` 固定灰度覆盖 | 若玩家选「关平滑」，我的字仍平滑。视觉差异 |
| 兜底字体 | 「ＭＳ ゴシック」（Shift-JIS）→ 中文黑体 | `simhei.ttf` → `msyh.ttc` | 缺字时的形状不同 |
| 字符步进 | `CharNextExA`（系统 DBCS 规则） | GBK 查表 | 遇到非法/半截字节时切分不同 |

**不需要改方向，需要补 §9 里那三条。**

---

## 7. 专题：输入在哪一层

### 7.1 分层是干净的

```
IksApp.dll  = 窗口 + 消息循环 + 原始 VK → 虚函数分发
              导入 GetKeyState/GetAsyncKeyState 的次数 = 0
              导入 GetCursorPos/ScreenToClient/ClientToScreen/SetCapture/ReleaseCapture ✓
              MsgProc 0x620E1410 三张两级跳转表，把 msg 映射到 vtable 槽

exe         = 游戏语义。GetAsyncKeyState/GetKeyState 25 处，**全是修饰键**
              （Ctrl 13 / Alt 7 / Shift 4 / Esc 1）
              普通按键一律来自 WM_KEYDOWN 的 wParam
```

`IksApp` 的 `MsgProc` 跳转表（实测）：

| msg | 目标 | vtable 槽 |
|---|---|---|
| `WM_CREATE` 1 | `0x620E1480` | — |
| `WM_DESTROY` 2 | `0x620E149B` | `OnDestroy` + `PostQuitMessage` |
| `WM_MOVE` 3 | `0x620E14AF` | — |
| `WM_ENDSESSION` 0x16 | `0x620E1467` | `+0x10` |
| `WM_QUERYENDSESSION` 0x11 | `0x620E14DA` | `+0x54` |
| `WM_QUIT` 0x12 | `0x620E14E6` | `+0x58` |
| `WM_DISPLAYCHANGE` 0x7E | `0x620E152F` | `+0x20` |
| `WM_KEYDOWN` 0x100 | `0x620E154B` | `+0x2C` |
| `WM_KEYUP` 0x101 | `0x620E1559` | `+0x30` |
| `WM_CHAR` 0x102 | `0x620E1521` | `+0x0C` |
| `WM_SYSKEYDOWN` 0x104 | `0x620E1567` | `+0x6C` |
| `WM_SYSKEYUP` 0x105 | `0x620E1575` | `+0x70` |
| `WM_MOUSEMOVE` 0x200 | `0x620E1683` | `+0x50` |
| `WM_LBUTTONDOWN` 0x201 | `0x620E15E1` | `+0x38` |
| `WM_LBUTTONUP` 0x202 | `0x620E15FB` | `+0x3C` |
| `WM_LBUTTONDBLCLK` 0x203 | `0x620E15C7` | `+0x34` |
| `WM_MBUTTONDOWN` 0x207 | `0x620E162F` | `+0x48` |
| `WM_MBUTTONUP` 0x208 | `0x620E1649` | `+0x40` |
| `WM_MBUTTONDBLCLK` 0x209 | `0x620E1615` | `+0x44` |
| **`WM_MOUSEWHEEL` 0x20A** | `0x620E1663` | **`+0x4C`** |
| `WM_RBUTTONDOWN` 0x204 | `0x620E16B1` | `+0x64` |
| `WM_RBUTTONUP` 0x205 | `0x620E16C8` | `+0x68` |
| `WM_RBUTTONDBLCLK` 0x206 | `0x620E169A` | `+0x60` |

范围兜底（`0x620E16DF`）：
```
0x400  <= msg <= 0x7FFF  → vtable+0x74  OnUser
0x8000 <= msg <= 0xBFFF  → vtable+0x08  OnApp
其余                     → DefWindowProcA
```

**`PostMessageA(hWnd, 0x4848, textObj, 0)`（打字完成通知）落在 `0x400..0x7FFF`
→ 走 `OnUser`。** 这是 exe 侧「文本播完」的异步信号，我这边是同步返回。

### 7.2 鼠标坐标是有符号的

`0x620E16xx` 区：`movsx eax, di`（x = 低 16 位**有符号**）、
`shr ecx, 0x10; movsx ecx, cx`（y = 高 16 位**有符号**）。
我的 `to_game_coords` 用 f32 处理负值，✅ 一致（虽然正常情况下不会为负）。

### 7.3 判定（回答问题 3）

**层级判断对。** `rt_gfx::input` 就是 `IksApp` 的 `OnKeyDown` 那一层，只做 VK→语义，
不掺游戏逻辑。`docs/31` 的结论「语义全在 exe」成立。

**两处偏差：**

- **`WM_MOUSEWHEEL` 原版是有的，而且 exe 确实消费它**（这是初版报告漏掉的第二处）。
  `IksApp` 有 `OnMouseWheel` 槽位和跳转表项，参数 `(I flags, F delta, POINT)`，
  但 **`CAppFrame::OnMouseWheel` 本身是空桩**（`0x620E1980`，只有 `3 B`，函数体就是 `;`）。
  我初版据此判「窗口层收得到、游戏逻辑没消费」—— **这一步错了**。

  真相是：**游戏窗口类是从 `CAppFrame` 派生的子类，它重写了这个槽**。
  子类 vtable 在 exe `.rdata 0x004D36C0`，`+0x4C` 槽的值是 **`0x004048A0`**：

  ```asm
  0x004048A0  test byte ptr [ecx+0x344], 1   ; 子类自己的「可滚轮」标志
  0x004048A7  je   0x4048D2                  ; 不允许 → 直接返回
  0x004048A9  mov  eax, [ecx+0x314]          ; 目标对象存在？
  0x004048AF  test eax, eax
  0x004048B1  je   0x4048D2
  0x004048B3  mov  eax, [ecx+0x310]          ; 取转发目标
  0x004048B9  mov  ecx, [eax]
  0x004048C4  mov  ecx, [ecx+0x18]
  0x004048CC  mov  edx, [ecx]
  0x004048CF  call dword ptr [edx+0x48]      ; 三级转发，3 个实参
  0x004048D2  ret  0xC
  ```

  **所以原版滚轮是被消费的，只是消费点不在 `IksApp` 也不在 `MsgProc`，
  而在 exe 窗口子类 → 某个管理器对象 → 三级虚函数转发。**
  我初版在 exe 里扫 `0x20A` 立即数命中 0 次就下结论，**方法上输了**：
  消息号在 `MsgProc` 里已经消耗掉了，子类拿到的是**已经解析好的 `(flags, delta, POINT)`**，
  当然找不到 `0x20A`。

  **对实现的影响**：`input.rs` 那句注释是**双重错误**（既说错「没有导出」，
  也说错「没有消费」）。加滚轮翻 backlog **不仅有原版基础，而且原版就在用**。
  这提高了这个功能从「现代化添加」到「复刻原版」的定位。

- **`Wheel` 事件的语义与 `OnMouseWheel` 的 `delta` 单位不同**。
  原版 `wParam >> 16` 是 **120 的倍数**（Win32 标准，`WHEEL_DELTA`），
  我用 `PIXELS_PER_WHEEL_LINE = 40.0` 折算成行。原版没有「行」的概念，
  两者不能对等比较。我的做法对，但**不该引用原版做依据**。
  另外原版 `MsgProc` 传参是 `(wParam, HIWORD(wParam), LOWORD(lParam), HIWORD(lParam))`
  —— 即 `flags` 和 `delta` 都从 `wParam` 拆、坐标从 `lParam` 拆，与 winit 的
  `MouseScrollDelta` 结构不同，需要各自换算。

---

## 8. 语义不一致清单（比「缺失」更危险）

按危险度排序。这些地方**代码能跑、看起来对，但与原版行为不同**。

### 8.1 `input.rs` 关于滚轮的判断是错的（双重错误，已在 §7.3 说明）

- 位置：`crates/rt-gfx/src/input.rs` 第 175-179 行注释
- 错在哪，**错了两层**：
  1. 断言「`CGMan` 也没有 `OnMouseWheel` 导出」—— `IksApp!CAppFrame::OnMouseWheel`
     是导出函数（`0x620E1980`），`MsgProc` 有 `0x20A → vtable+0x4C` 的分派。
  2. 断言「exe 里没有 `0x20A` 的任何比较」—— 比较确实没有，因为**消息号在
     `IksApp::MsgProc` 就被消费掉了**，子类收到的是解析好的 `(flags, delta, POINT)`。
     exe 子类 vtable 的 `+0x4C` 槽是 `0x004048A0`，**这是一个真正的处理函数，不是空桩**。
- 影响：注释误导后续实现者以为「滚轮是纯现代化添加，不可有原版依据」。
- 修法：改成「窗口层已接收，原版游戏逻辑未消费；本实现补上 backlog 翻页属于新增行为」。

### 8.2 `filehash` 按 Unicode 字符哈希，原版按**字节**

原版 `MakeFileID`（`0x62005240`）：
```c
v1 = lstrlenA(lpString) + 1;
lstrcpynA(String1, lpString, v1);
CharLowerBuffA(String1, v1);          // 按当前 ANSI 码页转换大小写
v4 = v1 - 1;
for (i = String1; v4; --v4) {
    v6 = *i;                          // ★ CHAR → int，符号扩展 movsx
    v3 += v6;
    v2 = v6 + (v2 << 8);
    if (v2 & 0xFF800000) v2 %= 0xFFF9D7;
}
return v2 | (v3 << 24);
```
`csrc` 的 `CHAR *i` 与 `v6 = *i` 明确了**符号扩展的单字节**。

我的 `nametable::filehash`：
```rust
for ch in path.chars() {
    for lower in ch.to_lowercase() {   // ★ Unicode 小写，可能 1→N
        let c = lower as u32;          // ★ 码点，不是字节
```
- 对纯 ASCII：结果**相同**（ASCII 码点 == 字节值，Unicode 小写 == ASCII 小写）。
- 对含非 ASCII 的路径：`CharLowerBuffA` 可改变双字节字母及重复编码，转换后的字节
  并按 `signed char`（负数）参与算术；我按 Unicode 码点（正数）参与。
- 影响：`Dat\gadat042.pak+cescr01.rat` 这类全 ASCII 路径没问题；
  若资源名里有中/日文，哈希**必然对不上**，表现为「文件找不到」。
- 实测：游戏内路径几乎全 ASCII（docs/02 的 22930 条目里 IIDX 路径都是 ASCII），
  原版 CP932 查找使用 [容器格式规格 §3.5](02-容器格式规格.md#35-文件名-id-与同-id-查找)。

### 8.3 `parse_int` 缺八进制

原版 `GetIntFromIdx`（`0x620028A0`）→ msvcrt `strtol(str, NULL, 0)`（`0x62016D2E`）。
`base = 0` 的规则：`0x`/`0X` → 16；**前导 `0` → 8**；否则 10。

我的 `fmt-tbl::parse_int`（第 542-560 行）只认 `0x`/`0X` 前缀和十进制，
**没有八进制分支**。`"010"` 我读成 10，原版读成 8。

- 影响：所有配置表里以 `0` 开头的整数值。
- 实测：IIDX 的值里是否存在 `0` 前缀八进制？**我没查到**（见 §10）。
  如果真的存在，`config.tbl` 的某些编号会错。

### 8.4 `Iidx` 是不可变快照，`CIdxRead` 是有状态的句柄

原版 `CIdxRead::OpenSection` 会写 `[this+8] |= 2`、`[this+0xC] = section_hash`
—— 对象**记住当前段**，`GetStrFromIdx(i)` 是「当前段的第 i 条」。
我的 `fmt_tbl::Iidx` 无可变状态，`get_by_index(section, index)` 每次传段名。

- 功能等价（都能取到），但**调用约定不同**。
- 风险点：原版 `OpenSection` **失败时不清空上一段**（`0x620024D0` 提前返回
  只写 `[this+4] = 0xF1100E01` 并返回 0，段游标保持旧值）。
  如果移植代码假设「打开失败 = 当前段为空」，行为会和原版不同。
  我的 API 天然没有这个坑（每次显式传段名），**这是改进，但要知道差异**。

### 8.5 `LoadToCMem` 用 **WINMM mmio**，不是普通文件 IO

`0x62007550` 的调用链：`mmioOpenA` → `mmioSendMessage` → `mmioSeek` →
`mmioRead` → `mmioClose`，配合 `InstallIPFProc`（`0x62006880`）注册的自定义 IOProc。

WINMM 是 `LoadToCMem` 的虚拟文件入口，可把 `Dat\gadat042.pak+cescr01.rat`
这种包内路径交给已注册的 IOProc。底层 `CIpfRead` 自己用 `CreateFileA` /
`ReadFile` 读取索引，匹配条目后才直接打开相应分卷。三版证据和调用地址见
[容器格式规格 §3.4](02-容器格式规格.md#34-原版按条目打开分卷)。
Rust 的 `fmt_hub` 对应这一底层读取路径。

WINMM 包装层解释了两件事：
1. 原版为什么需要 `?InstallIPFProc` —— 不是可选项，是 MMIO 的前提；
2. 为什么有 5 次 `mmioClose` 调用点 —— 错误路径各自收尾（`0x620075D6/609/638/69A/6C5`）。

### 8.6 `MAX_FRAME_DT` 截断与「用 dt 做长计时」冲突

`rt_gfx::MAX_FRAME_DT = 0.1`。这个截断对**动画**是对的（防 stall 后瞬移），
但任何**用 dt 累加到 1.5 秒以上**的逻辑都会被系统性拉慢。

原版没有这个问题，因为它用绝对时间（`Instant` 语义）。

- 现状：自动翻页若用 dt 累加 → 掉帧时变慢。
- 修法：见 §5.5 第 3 点，改用 deadline。

### 8.7 「文本播完」是同步的，原版是异步消息

`Iks2DGrp` 在文本播完时 `PostMessageA(hwnd, 0x4848, textObj, 0)`（`0x62091054`），
exe 通过 `OnUser` 收到。我的实现（若已实现打字机）是同步返回。

- 影响：如果脚本需要在「文本播完」时做别的事（音效、动画、自动存档快照），
  同步模型下时序不同。原版的 `0x4848` 至少晚一帧到达。
- 我**没有实现打字机**（见 §9 #2），所以现在是「潜在」而非「实际」差异。

---

## 9. 缺失清单（按影响排序）

「影响」= 不复刻会坏掉什么玩家可见的东西。

### 高：会坏掉可见行为

| # | 缺失 | 缺口 | 会坏什么 | 建议 |
|---|---|---|---|---|
| 1 | **自动翻页计时** | `CMMTimer` 全套（§5） | 自动模式下正文停滞或变慢。掉帧时**系统性偏慢**（`MAX_FRAME_DT` 吃掉时间）。**另有一个不会报错的坑**：若用 `now >= deadline` 而忘了「消费后清除」，会**连续两帧连推两次**（原版靠 Win32 自动复位事件避免） | **不必复刻 CMMTimer**。改用 `deadline: Option<Instant>` + 每帧比较 + **推进后立刻置 `None`**。见 §5.4 / §5.5 |
| 2 | **打字机效果本体** | `Iks2DGrp` `sub_62090EC0` | 正文一次性全显，没有逐字出现的观感。`docs/34` 已逆向，代码没写 | 按 docs/34 实现：`进度 = 32 × 已过时间 / 总档时长`，单次 update 最多 +2 字 |
| 3 | **`FONT_EX` 图标** | `CGMan::SetFontTable` + T32 | 心形/三角/圆形/回车的行内图标不显示（原文里 `\Heart` 之类会变成空白或方块） | 解析 `Font.tbl:FONT_EX.File`（`pjfont00.t32` 等），走已有 `fmt-image` |
| 4 | **`OnDisplayChange`** | `0x620E18D0` | 玩家全屏↔窗口切换、改桌面分辨率时画面不重建 | winit `Resized` + surface 重建。`rt_gfx` 可能已有，需核 |

### 中：功能能用但与原版不同

| # | 缺失 | 缺口 | 会坏什么 | 建议 |
|---|---|---|---|---|
| 5 | `parse_int` 八进制 | §8.3 | 若配置表有 `0` 前缀值，读错 | 手写 `strtol(base=0)` 等价逻辑（零依赖） |
| 6 | `filehash` 字节语义 | §8.2 | 含非 ASCII 的资源名找不到 | 改成逐字节 + 符号扩展 |
| 7 | `FONT_EX` 之外：字体平滑开关 | `SetFontSmooth` | 玩家关平滑时我的字仍抗锯齿 | `ab_glyph` 加一个 `smooth: bool`，关时阈值二值化 |
| 8 | `OnIntervalEvent` | `0x620E47A0` | 固定帧率逻辑（若有）走累加器 | 一般不需要。确认无依赖后可忽略 |
| 9 | `0x4848` 异步完成通知 | §8.7 | 文本播完后的连锁反应时序不同 | 实现打字机时一并做 |
| 10 | 兜底字体 | `ＭＳ ゴシック` | 缺字形状不同 | 可选：`msyh.ttc` 之后再加 `msgothic.ttc` |

### 低：不影响玩家

| # | 缺失 | 缺口 | 备注 |
|---|---|---|---|
| 11 | `CLog` / `FlushDebugStr` | §2.6 | 无日志。**调试会痛苦**，但对玩家零影响。建议加一个极简 `log` 宏写 stderr |
| 12 | `ZCompFn2Fn`（压缩） | §2.7 | 只影响打包资源，运行期不需要 |
| 13 | `CMMTimer::ForceSignalEvent` | §5.5 | 仅「手动提前 SetEvent」，且句柄模式专用（消息模式直接失败）。`IksSnd` 用，我无音频定时 |
| 14 | `CIpfRead::Lock/UnlockInternalFile` | §2.2 | 原版防多线程。Rust 借用检查天然取代 |
| 15 | `CTimeCounter` 类型选择 + 绑核 | §2.4 | 现代 `Instant` 已单调 |
| 16 | `CMem` 全局堆表 + 锁 | §2.5 | `Vec` 取代 |
| 17 | FPS 统计 `GetCurrentFPS` | §3.2 | 纯调试 |
| 18 | `ToggleScreenMode` / `AdjustWindow` | §3.2 | 全屏切换是 D 级（现代方案） |
| 19 | `?InstallIPFProc` / MMIO | §8.5 | 现代 IO 不需要 |
| 20 | `CRITICAL_SECTIONEX@AdmCMem` | §2.8 | RAII 锁，Rust 不需要 |

**我自己判断不需要做的**（明确表态，避免被当成遗漏）：
`EnumDevice`、`FindDepthStencilFormat`、`ConfirmDevice`、`ResetPresentParam`、
`PresentGDISurface`、`IsGDISurfaceFront`、`tagAppCreateState` 系列。
这些全是 D3D8/COM 时代的耦合，属于 `docs/00` 的 C/D 级。

---

## 10. 未确定（我没查到的，不猜）

**7 条里已解决 5 条**（拿到伪代码 + 补扫后），剩 U1/U2 两条都是「需要扫数据」而非「需要逆向」，
不影响本次核对结论。原先写「未确定」的项保留删除线 + 结论，便于追溯。

| # | 问题 | 为什么没定 | 怎么定 |
|---|---|---|---|
| U1 | IIDX 值里**真的存在** `0` 前缀八进制吗 | 需要遍历全部 `.tbl` 的 `GetIntFromKey` 结果并匹配 `^0[0-7]+$`。我只看了格式没扫数据 | `tools/iidx_dump.py` 全量 dump 后正则统计。**半小时能定** |
| U2 | 资源路径里**真的存在**非 ASCII 吗 | 需要一个能列出 IPF 全部条目名的工具。`nametable` 的 `list.hash` 只覆盖已命名条目 | 用 `nametable` 的覆盖率统计 + 抽样 IIDX 里的 `%s%s` 拼接结果 |
| U3 | ~~`GlobalTimerMgr +0x2C` 是什么~~ | **✅ 已解决**：是 `_beginthreadex(..., &mgr+0x2C)` 的**线程 id 输出槽**，全库只有 `0x6200B75F` 一处写（存 0 初值）、`0x6200BAF0` 一处由 API 填写。不是逻辑状态 | — |
| U4 | ~~计时器节点 `+0x08` 何时被清 0~~ | **✅ 已解决**：伪代码确证 `+8` 是 `SetTimerEvent` 实参，`ForceSignalEvent` 不碰它。只剩「谁传 0（周期型）」这个用法问题 | 在 `IksBase`/`IksSnd` 里搜 `SetTimerEvent` 调用点的第 7 实参 |
| U5 | ~~`SetMapMode(hdc, 1)` 与此后字体高度是否互相影响~~ | **✅ 已解决：不存在这个调用，问题本身是伪问题。** `0x405100` 附近我初版误读成 `SetMapMode(hdc,1)`，实际是 `CIdxRead::OpenSection`（导入 `0x4D3314` = `?OpenSection@CIdxRead@@QBEHPBD@Z`）。**`Iks2DGrp` / `IksBase` / exe 全都没有 `SetMapMode` 导入**，所以不存在 DPI 与字号互相影响的问题 | 已消除 |
| U6 | ~~exe 是否真的**消费**滚轮~~ | **✅ 已解决：会消费。** exe 的 `CAppFrame` 子类 vtable（`.rdata 0x004D36C0`）在 `+0x4C` 槽填的是 **`0x004048A0`**，不是基类的空桩。该函数：`test byte[ecx+0x344],1` → 检查标志位；`[ecx+0x314]` 非空；然后 `[ecx+0x310]` 取子对象 → `[ecx+0x18]` 取成员 → `call [edx+0x48]` 转发。**所以滚轮在原版里是被消费的**，`input.rs` 的断言双重错误 | — |
| U7 | ~~`IksSnd` 用 `CMMTimer` 做什么~~ | **✅ 已解决**：`IksSnd.c:2082` `SetTimerEvent(this+88, 8u, 0)` —— **8 ms 周期型**定时器，紧接着 `_beginthreadex` 起混音线程，线程循环 `WaitForMultipleObjects(2, {eventHandle, quitEvent}, 0, 3000)`，事件到点即混一段音频。本质是「8 ms 音频节拍器」，`flags=0` 周期性正是为此 | — |

---

## 11. 知识库候选条目

建议进 `reverse/symbols.toml`：

| 地址 | 名称 | 类型 | 摘要 |
|---|---|---|---|
| `0x6200BD10` | `GlobalTimerMgr::PumpExpiry` | function | 计时器到期泵：`now = (unsigned)(clock->vt[+0x14]() * 1000.0)` 存入 `mgr+0x4C`；按 map 升序遍历，`hWnd` 有值则 `PostMessageA`、`hEvent` 有值则 `SetEvent`；随后 `+8==0` 则周期续期 `expiry += period`，否则 `CloseHandle` + 释放节点。**这是 `CMMTimer` 语义的核心** |
| `0x6200BCC0` | `TimerThreadLoop` | function | 计时线程主循环：`WaitForMultipleObjects(2, {tickEvent, quitEvent}, FALSE, 3000)`，ret==0 调 `PumpExpiry`。**周期 1 ms，与帧率无关** |
| `0x6200BBD0` | `TimerThreadStart` | function | `timeGetDevCaps` → `timeBeginPeriod(max(period, caps.wPeriodMin))` → `timeSetEvent(period, 0, cb, 0, 0x11)`（`TIME_PERIODIC\|TIME_KILL_SYNCHRONOUS`） |
| `0x6200BF80` | `GlobalTimerMgr::AddEvent_Handle` | function | 3 参 `SetTimerEvent` 实现：`(elapse, flags)` → 分配 32 字节节点 → `CreateEventA` → `expiry = mgr->+0x4C + elapse` → `node+8 = flags` → 插入 map。**`flags != 0` 一次性，`flags == 0` 周期型** |
| `0x6200BE50` | `GlobalTimerMgr::AddEvent_Message` | function | 6 参 `SetTimerEvent` 实现：不建事件，填 `hWnd/msg/wParam/lParam`，泵里 `PostMessageA` |
| `0x6200D570` | `CTimeCounter_QPC::GetAbsoluteTime` | function | `QueryPerformanceCounter` → `count / freq` 返回**秒**（double）。`vtable off_62026310 +0x14` |
| `0x6200D740` | `CTimeCounter_MMTimer::GetAbsoluteTime` | function | `timeGetTime() * 0.001` 返回**秒**。`vtable off_6202632C +0x14`。**这是降级路径** |
| `0x6200D7A0` | `CTimeCounter::CreateTimer` | function | 首调 `QueryPerformanceFrequency` 探测 QPC 并把结果写 `ms_dwState |= 2`，然后递归一次选定实现。**原版默认走 QPC，不是 `timeGetTime`** |
| `0x6200B720` | `GlobalTimerMgr::GlobalTimerMgr` | function | 全局计时管理器构造：`+0x24/+0x28 = 1`（周期 1 ms），`+0x34` 建 map，`+0x38` 哨兵 |
| `0x6200D7A0` | `CTimeCounter::CreateTimer` | function | 首调 `QueryPerformanceFrequency` 探测 QPC → 写 `ms_dwState \|= 2` → 递归一次选定实现。核数 >1 时还在 `0x6200D7A0` 开头 `SetThreadAffinityMask` 绑 CPU0 |
| `0x6200D390` | `CTimer_QPC::CTimer_QPC` | function | 构造 QPC 实现，vtable = `off_62026310`。**默认路径** |
| `0x6200D5B0` | `CTimer_MMTimer::CTimer_MMTimer` | function | 构造 `timeGetTime` 实现，vtable = `off_6202632C`。**仅当 QPC 不可用时才走** |
| `0x6200D500` | `CTimer_QPC::GetElapsedTime` | function | `(QPC_now - QPC_last) / QPC_freq`，返回 **float 秒**；`+0x10` 槽 |
| `0x6200D570` | `CTimer_QPC::GetAbsoluteTime` | function | 原始计数 / 频率，**float 秒**；`+0x14` 槽。计时泵用它×1000 得 ms || `0x424DE8` | `Adv_AutoPage_StartTimer` | function | 自动翻页建**周期型**计时器（`SetTimerEvent(elapse, flags=0)`）：档位 `[esp+0x4c]` 1→1500 / 2→2500 / 其他→300 ms；随后 `GetEventHandle` 存 `[+0x25E4]`。**`ebx==0` 是该函数内恒定的零常量，已逐指令确认** |
| `0x426650` | `Adv_AutoPage_Poll` | function | 自动翻页零超时轮询：要求 UI 可见、ADV 态 5、子态 3、窗口有焦点，然后 `WaitForSingleObject(handle, 0) == WAIT_OBJECT_0` 才 `sub_424F40` 推进并删计时器 |
| `0x4266C0` | `Adv_AutoPage_CancelTimer` | function | `DeleteTimerEvent([+0x25E0])` 并把 `+0x25E0/+0x25E4` 清零 |
| `0x62091054` | `CGMan_TextObj_PostComplete` | const | 文本播完时 `PostMessageA(hwnd, 0x4848, textObj, 0)`；`0x4848` 落 `MsgProc` 的 `0x400..0x7FFF` → `vtable+0x74 OnUser` |
| `0x62087397` | `CGMan_GlyphFormat` | const | 由平滑开关算 `GetGlyphOutlineA` 的 `uFormat`：`neg/sbb/and 5/inc` → 开关 0 得 `1`(GGO_BITMAP)，非 0 得 `6`(GGO_GRAY8_BITMAP) |
| `0x62084ABE` | `CGMan_CreateDefaultFont` | function | `CreateFontIndirectA` 用 Shift-JIS「ＭＳ ゴシック」（`0x6211B32C`）作兜底字体；中文黑体由 exe 经 `SetFont` 注入 |
| `0x620E1980` | `CAppFrame::OnMouseWheel` | function | 基类是**空桩**（3 B）。`MsgProc` 把 `WM_MOUSEWHEEL`(0x20A) 分派到 `vtable+0x4C`，参数 `(flags=wParam, delta=HIWORD(wParam), POINT)` |
| `0x004048A0` | `CGameFrame::OnMouseWheel` | function | **exe 子类对 `+0x4C` 槽的真正覆写**（子类 vtable 在 `.rdata 0x004D36C0`）。检查 `[ecx+0x344]&1`、`[ecx+0x314]` 非空，然后经 `[ecx+0x310]→[+0x18]→vtable[+0x48]` 三级转发。**证明原版真的消费滚轮** |
| `0x004D36C0` | `CGameFrame_vftable` | data | exe 的游戏窗口子类 vtable，46 项。`+0x4C` = `0x004048A0`（滚轮覆写）。**找 exe 侧虚函数覆写的正确入口** |
| `0x620E47A0` | `CD3DFrame::IntervalEvent` | function | 独立于 `UpdateFrame` 的固定间隔脉冲，`1.0f/intervalsPerSec` 累加后调 `vtable+0xA8 OnIntervalEvent(k)` |
| `0x6200D7A0`区 | `CTimeCounter::ms_DefaultType` | global | `0x6203067C`，初值 **0**（BSS）。`SetDefaultTimerType` 写（仅当传入 `0x7FFFFFFF` 时改写为 `1`），`CreateTimer` 读 |

---

## 12. 一句话总结

**方向没错，有一处真错，一处定时炸弹，三处自我更正。**

- **打字机**：我的帧累加方案与原版一致（`docs/34` 结论成立），可以继续。
  **`CMMTimer` 在这条路径上完全不参与**，所以不必担心「用了 `GetTickCount` 会漂移」——
  原版计时器用的是 **QPC**（`CTimeCounter` 默认类型 0），本来就很准；而打字机压根不用它。
- **自动翻页**：`CMMTimer` 与我「不等价」，但**正确的修法不是复刻 CMMTimer**，
  而是把 dt 累加换成 `Instant` deadline —— 因为原版自己也是零超时轮询、不要求精确。
  **两个必须注意的点**：(1) `MAX_FRAME_DT = 0.1` 截断会让 dt 累加系统性偏慢；
  (2) 原版靠 Win32 自动复位事件的「消费即清零」保证只推进一次，
  我用 `deadline` 必须手动做等价的事（推进后置 `None`），否则会连推两次。
- **字体**：`IksBase` 零 GDI，光栅化在 `Iks2DGrp` 用 `GetGlyphOutlineA` 动态炸位图。
  我的「系统字体 + `ab_glyph`」方向正确，`-20` 与 `MulDiv(15,96,72)` 也复算无误。
  补三处细节即可（平滑开关、兜底字体、DBCS 步进）。
- **一处真错（且是双重错误）**：`rt-gfx/src/input.rs` 断言「原版没有 `WM_MOUSEWHEEL`」。
  `IksApp!CAppFrame::OnMouseWheel` 是导出函数（`0x620E1980`），而且 **exe 的子类 vtable
  把 `+0x4C` 槽换成了 `0x004048A0`，真的在处理滚轮**。需改注释。
- **一处定时炸弹**：`filehash` 按 Unicode 字符而非字节。现在不炸（路径全 ASCII），
  但含中文/日文资源名时必错。

**方法论教训（给后来者）**：本任务初版完全靠汇编推，把 `CMMTimer` 节点 `+8` 字段
误判为「可动态翻转的信号标志」。伪代码一到手，`SetTimerEvent` 第 4 实参直接写 `+8`，
一眼就知道是「一次性标志」。**纯汇编猜结构体字段语义，错误率不低；能拿到反编译就别硬猜。**
- **一处读值错误**：`parse_int` 缺八进制。是否有实际影响取决于 U1。
