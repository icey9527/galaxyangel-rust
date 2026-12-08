# IksApp — 函数摘要（Stage 1-A 基线）

> 自动生成：每个函数一句话。`certain`=有符号名可直接读，`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。

## 置信度分布

| 置信度 | 数量 |
|---|---:|
| `verified` | 157 |
| `thunk` | 152 |
| `library` | 351 |
| `certain` | 1 |
| `evidence` | 1 |

## 函数摘要

| VA | 大小 | 现名 | 摘要 | 置信 |
|---|---:|---|---|---|
| `0x620E1000` | 162 | `??0CAppFrame@@IAE@XZ` | ```c | verified |
| `0x620E10D0` | 87 | `sub_620E10D0` | 虚表槽 `[0x04]` 的 MSVC 析构辅助函数。按 flags 位决定「只析构」或「析构+operator delete」，向量形式走 `__ehvec_dtor`。 | verified |
| `0x620E1130` | 105 | `??1CAppFrame@@MAE@XZ` | 装 vptr → `if (IsWindow(hwnd)) { Logging(...); DestroyWindow(hwnd); while (PeekMessageA(&Msg,0,0,0,1)) ; }` —— **销毁窗口后抽干消息队列**（防 `DestroyWindow` 期间的 pending 消息）。 | verified |
| `0x620E11A0` | 60 | `?InitModulePath@CAppFrame@@AAEXXZ` | 用 `GetModuleFileNameA(NULL, this+0xC, 0x104)` 把本 DLL 全路径写入 `this+0xC` | verified |
| `0x620E11E0` | 252 | `?Create@CAppFrame@@UAEJPAUtagAppCreateState@@@Z` | 填 `WNDCLASSEX`（`lpfnWndProc = 0x620E13E0` 即 `CAppFrame::WndProc`）→ `RegisterClassExA` → 按 `tagAppCreateState` 的 `x/y/w/h/style` 算窗口矩形 → `CreateWindowExA` → HWND 存 `[this+0x110]`；若给了加速键表则 `LoadAcceleratorsA` 存 `[this+0x114]`。 | verified |
| `0x620E12E0` | 49 | `??0tagAppCreateState@@QAE@XZ` | 见 §11。与 `tagD3DAppCreateState` 同构，少一个 `+0x50` 清零。 | verified |
| `0x620E1320` | 155 | `?Run@CAppFrame@@UAEJXZ` | 标准 Win32 消息循环：`ShowWindow(hwnd,1)` → `GetMessageA` 循环 → 有加速键表时 `TranslateAcceleratorA`，否则 `TranslateMessage`+`DispatchMessageA`。循环结束把 `[this+0x110]` 清零并返回 `msg.wParam`。 | verified |
| `0x620E13C0` | 22 | `??4tagAppCreateState@@QAEAAU0@ABU0@@Z` | ```asm | verified |
| `0x620E13E0` | 33 | `?WndProc@CAppFrame@@CGJPAUHWND__@@IIJ@Z` | 静态窗口过程**入口壳**：取全局单例 `CAppFrame::ms_pcAppFrame`，读其 vtable | verified |
| `0x620E1410` | 797 | `?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z` | 主窗口消息分派器。3 张跳转表（A:`0x1730`/B:`0x1760`/C:`0x1804`，索引字节表分别在 `0x174C`/`0x177C`/`0x1838`）把 25 个 `WM_*` 消息映射到 CAppFrame 虚表对应槽；`case 0x20A` 调 `[this+0x4C]` = OnMouseWheel。未命中则整体转发 `DefWindowProcA`。 | verified |
| `0x620E1870` | 3 | `?OnApp@CAppFrame@@MAEXIIJ@Z` | 空壳，`ret 0xC`。WM_APP(0x8000–0xBFFF) 区间的基类默认处理，什么都不做。 | verified |
| `0x620E1880` | 3 | `?OnChar@CAppFrame@@MAEXDJ@Z` | 空壳，`ret 0x8`。WM_CHAR 基类默认处理，什么都不做。 | verified |
| `0x620E1890` | 4 | `?OnClose@CAppFrame@@MAEHXZ` | 基类默认 WM_CLOSE 处理，**返回 `-1`（TRUE）**。MsgProc 里只有返回 0 才跳过 DefWindowProc，故基类行为=「交回系统默认」。 | verified |
| `0x620E18A0` | 3 | `?OnCommand@CAppFrame@@MAEXIJ@Z` | 空壳，`ret 0x8`。WM_COMMAND 基类默认处理，什么都不做。 | verified |
| `0x620E18B0` | 5 | `?OnCreate@CAppFrame@@MAEHPAUHWND__@@PAUtagCREATESTRUCTA@@@Z` | 基类默认 WM_CREATE 处理，**返回 0（FALSE）**=「继续创建窗口」。除了返回 0 不做任何事。 | verified |
| `0x620E18C0` | 1 | `?OnDestroy@CAppFrame@@MAEXXZ` | 空壳，单字节 `ret`。WM_DESTROY 基类默认处理，什么都不做（`PostQuitMessage` 由 MsgProc 在 `case 0x02` 自己调）。 | verified |
| `0x620E18D0` | 3 | `?OnDisplayChange@CAppFrame@@MAEXKKK@Z` | 空壳，`ret 0xC`。WM_DISPLAYCHANGE 基类默认处理，什么都不做。 | verified |
| `0x620E18E0` | 3 | `?OnDropFiles@CAppFrame@@MAEXI@Z` | 空壳，`ret 0x4`。WM_DROPFILES 基类默认处理，什么都不做（**不接受文件拖放**）。 | verified |
| `0x620E18F0` | 3 | `?OnEndSession@CAppFrame@@MAEXH@Z` | 空壳，`ret 0x4`。WM_ENDSESSION 基类默认处理，什么都不做。 | verified |
| `0x620E1900` | 3 | `?OnKeyDown@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_KEYDOWN 基类默认处理，什么都不做。 | verified |
| `0x620E1910` | 3 | `?OnKeyUp@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_KEYUP 基类默认处理，什么都不做。 | verified |
| `0x620E1920` | 3 | `?OnLButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONDBLCLK 基类默认处理，什么都不做。 | verified |
| `0x620E1930` | 3 | `?OnLButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONDOWN 基类默认处理，什么都不做。 | verified |
| `0x620E1940` | 3 | `?OnLButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_LBUTTONUP 基类默认处理，什么都不做。 | verified |
| `0x620E1950` | 3 | `?OnMButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONUP 基类默认处理，什么都不做。 | verified |
| `0x620E1960` | 3 | `?OnMButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONDBLCLK 基类默认处理，什么都不做。 | verified |
| `0x620E1970` | 3 | `?OnMButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MBUTTONDOWN 基类默认处理，什么都不做。 | verified |
| `0x620E1980` | 3 | `?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z` | **空壳，`ret 0x10`（16 字节参数）。基类滚轮处理，什么都不做。派生类必须覆写才有滚轮。** | verified |
| `0x620E1990` | 3 | `?OnMouseMove@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_MOUSEMOVE 基类默认处理，什么都不做。 | verified |
| `0x620E19A0` | 1 | `?OnPaint@CAppFrame@@MAEXXZ` | 空壳，单字节 `ret`。WM_PAINT 基类默认处理，什么都不做。 | verified |
| `0x620E19B0` | 6 | `?OnQueryEndSession@CAppFrame@@MAEHXZ` | 基类默认 WM_QUERYENDSESSION 处理，**返回 1（TRUE）**=「允许系统关机/注销」。 | verified |
| `0x620E19C0` | 6 | `?OnQueryOpen@CAppFrame@@MAEHXZ` | 基类默认 WM_QUERYOPEN 处理，**返回 1（TRUE）**=「允许从最小化还原」。 | verified |
| `0x620E19D0` | 3 | `?OnRButtonDblClk@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONDBLCLK 基类默认处理，什么都不做。 | verified |
| `0x620E19E0` | 3 | `?OnRButtonDown@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONDOWN 基类默认处理，什么都不做。 | verified |
| `0x620E19F0` | 3 | `?OnRButtonUp@CAppFrame@@MAEXIUtagPOINT@@@Z` | 空壳，`ret 0xC`。WM_RBUTTONUP 基类默认处理，什么都不做。 | verified |
| `0x620E1A00` | 3 | `?OnSysKeyDown@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_SYSKEYDOWN 基类默认处理，什么都不做（Alt 组合键不拦截）。 | verified |
| `0x620E1A10` | 3 | `?OnSysKeyUp@CAppFrame@@MAEXHJ@Z` | 空壳，`ret 0x8`。WM_SYSKEYUP 基类默认处理，什么都不做。 | verified |
| `0x620E1A20` | 3 | `?OnUser@CAppFrame@@MAEXIIJ@Z` | 空壳，`ret 0xC`。WM_USER(0x400–0x7FFF) 区间的基类默认处理，什么都不做。 | verified |
| `0x620E1A30` | 14 | `??BCAppFrame@@QBEPAUHWND__@@XZ` | 见 §9。NULL 检查后返回 `m_hWnd`（`+0x110`）。 | verified |
| `0x620E1A40` | 4 | `?GetModulePath@CAppFrame@@QBEPBDXZ` | `return this->m_pszModulePath;` | verified |
| `0x620E1A50` | 4 | `?GetLastError@CAppFrame@@QBEKXZ` | `return this->m_dwLastError;` | verified |
| `0x620E1A60` | 10 | `?SetLastError@CAppFrame@@QBEXK@Z` | 见 §12。`this->m_dwLastError = err;`（`+0x04`） | verified |
| `0x620E1A70` | 20 | `?PostClose@CAppFrame@@UBEXXZ` | 向主窗口 `PostMessage(HWND, WM_CLOSE=0x10, 0, 0)`，异步投递关闭请求（不直接销毁窗口）。 | verified |
| `0x620E1A90` | 3 | `?CheckWheelMessage@CAppFrame@@IAEXI@Z` | 见 §13。**函数体只有 `retn 4` —— 完全空**。 | verified |
| `0x620E1AA0` | 14 | `?SetActiveWindow@CAppFrame@@QBEPAUHWND__@@XZ` | 见 §14。 | verified |
| `0x620E1AB0` | 21 | `?GetClientRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | 见 §14。 | verified |
| `0x620E1AD0` | 21 | `?GetWindowRect@CAppFrame@@QBEHPAUtagRECT@@@Z` | 见 §14。 | verified |
| `0x620E1AF0` | 26 | `?GetWindowTextA@CAppFrame@@QBEHPADH@Z` | 见 §14。 | verified |
| `0x620E1B10` | 14 | `?IsIconic@CAppFrame@@QBEHXZ` | 见 §14。 | verified |
| `0x620E1B20` | 42 | `?SetWindowPos@CAppFrame@@QBEHPAUHWND__@@HHI@Z` | 见 §14。**`or al, 1`（`SWP_NOSIZE`）强制不改尺寸。** | verified |
| `0x620E1B50` | 21 | `?SetWindowTextA@CAppFrame@@QBEHPBD@Z` | 见 §14。 | verified |
| `0x620E1B70` | 31 | `?PostMessageA@CAppFrame@@QBEHIIJ@Z` | 见 §14。转发到 `[this+0x110]`。 | verified |
| `0x620E1B90` | 31 | `?SendMessageA@CAppFrame@@QBEJIIJ@Z` | 见 §14。 | verified |
| `0x620E1BB0` | 38 | `?SetIcon@CAppFrame@@QBEPAUHICON__@@PAU2@H@Z` | 见 §14。`SendMessageA(hWnd, WM_SETICON=0x80, (arg!=0), lParam)`。 | verified |
| `0x620E1BE0` | 14 | `?DrawMenuBar@CAppFrame@@QBEHXZ` | 见 §14。 | verified |
| `0x620E1BF0` | 14 | `?GetMenu@CAppFrame@@QBEPAUHMENU__@@XZ` | 见 §14。 | verified |
| `0x620E1C00` | 21 | `?GetSystemMenu@CAppFrame@@QBEPAUHMENU__@@H@Z` | 见 §14。 | verified |
| `0x620E1C20` | 21 | `?SetMenu@CAppFrame@@QBEHPAUHMENU__@@@Z` | 见 §14。 | verified |
| `0x620E1C40` | 14 | `?SetCapture@CAppFrame@@QBEPAUHWND__@@XZ` | 见 §10。`return SetCapture(m_hWnd);` | verified |
| `0x620E1C50` | 6 | `?ReleaseCapture@CAppFrame@@QBEXXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E1C60` | 21 | `?ClientToScreen@CAppFrame@@QBEHPAUtagPOINT@@@Z` | 见 §14。 | verified |
| `0x620E1C80` | 21 | `?ScreenToClient@CAppFrame@@QBEHPAUtagPOINT@@@Z` | 见 §14。 | verified |
| `0x620E1CA0` | 14 | `?GetDC@CAppFrame@@QBEPAUHDC__@@XZ` | 见 §14。 | verified |
| `0x620E1CB0` | 21 | `?ReleaseDC@CAppFrame@@QBEHPAUHDC__@@@Z` | 见 §14。 | verified |
| `0x620E1CD0` | 56 | `??0tagD3DAppCreateState@@QAE@XZ` | 见 §10。`+0x00 = 0x30`（`dwSize=48`），`+0x44 = 1`，其余清零。 | verified |
| `0x620E1D10` | 22 | `??4tagD3DAppCreateState@@QAEAAU0@ABU0@@Z` | 与上者**唯一差别是计数器**： | verified |
| `0x620E1D30` | 15 | `?Is@CD3DFrame@@ABEKK@Z` | 返回 `(this->flags @ +0x134) & mask` —— 状态标志位查询。 | verified |
| `0x620E1D40` | 21 | `?Set@CD3DFrame@@ABEXK@Z` | `this->flags @ +0x134 |= mask`。 | verified |
| `0x620E1D60` | 23 | `?Reset@CD3DFrame@@ABEXK@Z` | `this->flags @ +0x134 &= ~mask`（`not eax` + `and`）。 | verified |
| `0x620E1D80` | 8 | `?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z` | `return 1;` —— **不做任何设备能力筛选，接受一切配置。** | verified |
| `0x620E1D90` | 3 | `?OnInitApp@CD3DFrame@@MAEJXZ` | `xor eax,eax; retn` → **`return 0;`** | verified |
| `0x620E1DA0` | 3 | `?OnInitDevice@CD3DFrame@@MAEJXZ` | `return 0;` | verified |
| `0x620E1DB0` | 3 | `?OnValidateDevice@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 | verified |
| `0x620E1DC0` | 5 | `?OnUpdateFrame@CD3DFrame@@MAEJM@Z` | `return 0;` —— 空钩子。 | verified |
| `0x620E1DD0` | 3 | `?OnScene@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 | verified |
| `0x620E1DE0` | 3 | `?OnInvalidateDevice@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 | verified |
| `0x620E1DF0` | 3 | `?OnDeleteDevice@CD3DFrame@@MAEJXZ` | `return 0;` | verified |
| `0x620E1E00` | 3 | `?OnCleanupApp@CD3DFrame@@MAEJXZ` | `return 0;` —— 空钩子。 | verified |
| `0x620E1E10` | 5 | `?OnIntervalEvent@CD3DFrame@@MAEJK@Z` | `return 0;` —— 空钩子。 | verified |
| `0x620E1E20` | 7 | `?GetD3D@CD3DFrame@@QBEPAUIDirect3D8@@XZ` | `return this->m_pD3D;` | verified |
| `0x620E1E30` | 7 | `?GetD3DDevice@CD3DFrame@@QBEPAUIDirect3DDevice8@@XZ` | `return this->m_pDevice;` | verified |
| `0x620E1E40` | 7 | `?GetCurrentFPS@CD3DFrame@@QBEMXZ` | `return this->m_fFPS;`（**返回 float**） | verified |
| `0x620E1E50` | 25 | `?IsGDISurfaceFront@CD3DFrame@@QBEHXZ` | `GetCurrentSurfaceNo() == this->[+0x188]` —— 当前后台缓冲号是否等于「GDI 前置面」标记。 | verified |
| `0x620E1E70` | 35 | `?Present@CD3DFrame@@ABEJXZ` | 调 `IDirect3DDevice8::Present(ptbl+0x3C, this, 0,0,0,0)`（4 参全 0）； | verified |
| `0x620E1EA0` | 85 | `?PresentGDISurface@CD3DFrame@@QBEXXZ` | 循环「直到 `GetCurrentSurfaceNo()==0`」：每次先调设备虚表 `+0x90`（6 个参数， | verified |
| `0x620E1F00` | 51 | `?GetDeviceClearParam@CD3DFrame@@QBEXPAK0PAM0@Z` | 把 `Clear()` 的 4 个参数（`+0x15C` 标志、`+0x160` 颜色、`+0x164` float z、 | verified |
| `0x620E1F40` | 322 | `??0CD3DFrame@@IAE@XZ` | 先 `CAppFrame::CAppFrame(this)`，清 ~20 个字段，`*(this+169)=0`…，`memset(this+680, 0, 0x30)`，`*(this+170)=48`，装 vptr，然后： | verified |
| `0x620E20B0` | 87 | `sub_620E20B0` | MSVC 标准删除器，处理 `vector deleting destructor` 的 `a2 & 2` 分支： | verified |
| `0x620E2110` | 284 | `??1CD3DFrame@@UAE@XZ` | 逆序：装 vptr → `Logging("CD3DFrame::dtor")` → 若有 D3D8(`this[93]`) 则 `CleanupDevice` → **遍历显示模式表**（`this[79]`，stride **1328 B**，逐项 `sub_620E2230(项+1084)` 析构）→ `IksFree(表base+4)` 并清三字段 → 析构并释放 `this[191]`（`CTimeCounter`）→ 若 `flags&0x40` 则 `CoUninitialize()` → **恢复屏保/电源设置**（`SPI_SETSCREENSAVETIMEOUT(原值)`、`SPI_SETLOWPOWERTIMEOUT(原值)`）→ `~CAppFrame`。 | verified |
| `0x620E2230` | 221 | `sub_620E2230` | 释放 `this+0xDC` 起的**表项数组**（步长 `0x24`=36 B，元素数 | verified |
| `0x620E2310` | 571 | `?Create@CD3DFrame@@QAEJPAUtagD3DAppCreateState@@@Z` | D3D 应用**主初始化流水线**：拷入 0x54 字节创建参数 → `Direct3DCreate8(0xDC)` → | verified |
| `0x620E2550` | 34 | `?LoadCursorA@CD3DFrame@@QAEJPBD@Z` | 转发到 `Iks2DGrp!CD3DCursor::SetCursor(CD3DCursor*, HWND, IDirect3DDevice8*, const char*)`， | verified |
| `0x620E2580` | 3099 | `?EnumDevice@CD3DFrame@@AAEJXZ` | 枚举本机 D3D8 适配器/显示模式/深度模板组合，产出 `this+0xDC` 起的 | verified |
| `0x620E31A0` | 234 | `sub_620E31A0` | 释放一个「环形链表 + 头节点」容器的**析构函数体**：若 `[this+0xC]` 非 0 | verified |
| `0x620E3290` | 53 | `sub_620E3290` | 初始化一个约 0xF0 B 的模式记录：清零 `+0xD4`、`+0xDC`、`+0xE0`、`+0xE4`、 | verified |
| `0x620E32D0` | 52 | `sub_620E32D0` | 比较两个模式记录（**步长 `0x20`=32 B**）的 `[0]`、`[4]`、`[0xC]` 三个 dword 是否全等 | verified |
| `0x620E3310` | 86 | `sub_620E3310` | 按偏好标志做**两级有序查找**：`prefer==0x10` 时先试 `sub_620E33F0` 再试 `sub_620E3370`； | verified |
| `0x620E3370` | 125 | `sub_620E3370` | 在 `this+0xDC` 的**步长 36 B** 数组里线性扫描，匹配 `[0]` 与 `[4]`； | verified |
| `0x620E33F0` | 130 | `sub_620E33F0` | 与 `0x620E3370` **逐指令同构**，唯一差别是类型字段匹配集合为 | verified |
| `0x620E3480` | 82 | `sub_620E3480` | ```c | verified |
| `0x620E34E0` | 235 | `sub_620E34E0` | [库] CRT/STL 运行库代码（235B） | library |
| `0x620E35D0` | 235 | `sub_620E35D0` | [库] CRT/STL 运行库代码（235B） | library |
| `0x620E36C0` | 182 | `?FindDepthStencilFormat@CD3DFrame@@AAEHIW4_D3DDEVTYPE@@W4_D3DFORMAT@@PAW43@@Z` | 从优先级表中挑第一个「设备支持」的深度/模板格式。 | verified |
| `0x620E3780` | 308 | `?ResetPresentParam@CD3DFrame@@IAEJXZ` | 从**当前显示模式表项**（1328 B/项）把呈现参数刷进 `CD3DFrame` 的字段区（`this+0x17C` 起，共 `0x34` = 52 字节）。 | verified |
| `0x620E38C0` | 157 | `sub_620E38C0` | [库] CRT/STL 运行库代码（157B） | library |
| `0x620E3960` | 631 | `?InitDevice@CD3DFrame@@AAEJXZ` | 完整 D3D8 设备初始化：`Logging("CD3DFrame::InitDevice - %s")` → 用 `sub_620E3BE0` **降级搜索**出可用的 MSAA/多采样类型 → `AdjustWindow` → `ResetPresentParam` → `IDirect3D8::CreateDevice`(槽 +0x3C) → 设 `Clear` 参数、`SetRenderState` → `SetViewport`(槽 +0x1C) → `GetBackBuffer`(槽 +0x40) → 调虚槽 +0x8C/+0x90（Resize/Init 派生）→ `CD3DCursor::ValidateDevice` → `flags |= 4`。 | verified |
| `0x620E3BE0` | 541 | `sub_620E3BE0` | ★ **多采样类型降级瀑布**。参数 `(d3d8, adapter, devType, fmt, windowed, maxType)`，用 `IDirect3D8::CheckDeviceMultiSampleType`（槽 +0x2C）从 `maxType` **逐级降到底**：16→15→…→2→0，第一个成功的返回。全部失败则 `Logging` 后返回 `0x7FFFFFFF`。 | verified |
| `0x620E3E50` | 343 | `?ToggleScreenMode@CD3DFrame@@IAEJXZ` | 全屏/窗口切换：若 `flags&8`(全屏) 且当前模式表项 `[53]==0`（不支持全屏）→ `ForceWindowed`；否则翻转 bit3，重算模式（`sub_620E3BE0`）→ `AdjustWindow` → `ResetPresentParam` → `ResetDevice`；失败且非全屏 → `ForceWindowed`；成功则 `flags |= 2`。 | verified |
| `0x620E3FB0` | 164 | `?ResetScreenMode@CD3DFrame@@IAEJXZ` | 由**外部显式指定**模式（`sub_620E3310(模式表项, this+292, *186)`）后重置设备。与 Toggle 的区别：模式来源是参数而非翻转。 | verified |
| `0x620E4060` | 237 | `?ResetDevice@CD3DFrame@@IAEJXZ` | 设备重置：`CD3DCursor::InvalidateDevice` → 虚槽 +0x9C（ReleaseResources）→ `IDirect3DDevice8::Reset`(槽 +0x38) → `v6` 若 `-2005532292` 返回 `1375731706`；其它失败返回 `0x5203100B` 或 `-234881025`。成功 → 重置视口/GetBackBuffer/虚槽 +0x90（RestoreResources）→ `ValidateDevice` → `SetFocus` + `SetActiveWindow`。 | verified |
| `0x620E4150` | 20 | `?ForceWindowed@CD3DFrame@@AAEJXZ` | 仅 `Logging` + 返回 `1375731708`（`0x5203100C`）。**纯错误上报器**，真正切窗口化需调用方处理。 | verified |
| `0x620E4170` | 243 | `?CleanupDevice@CD3DFrame@@AAEXXZ` | 逆序释放：`flags &= 0xFFFFFFF9`（清 bit1/2）→ 若 device 存在则 `InvalidateDevice` + 虚槽 +0x9C/+0xA0 → 析构并释放 `CD3DCursor`（`sub_620E8C50`）→ `device->Release()`(槽 +8)，引用计数 >0 则 `wsprintf` + `Logging` → `d3d8->Release()` 同款 → 虚槽 +0xA4。 | verified |
| `0x620E4270` | 430 | `?UpdateFrame@CD3DFrame@@AAEJXZ` | 每帧主更新。`IDirect3DDevice8::TestCooperativeLevel`(槽 +0x0C)： | verified |
| `0x620E4420` | 217 | `?AdjustWindow@CD3DFrame@@AAEJXZ` | 全屏 → `SetWindowLongA(hwnd, GWL_STYLE(-16), *(*this+71))` + `SetWindowPos(hwnd, HWND_MESSAGE|SWP_*, 0,0, cx,cy, 0x50)`；窗口化 → `SetWindowLongA(hwnd,-16,*(*this+70))` + `AdjustWindowRect(&rect, style, TRUE)` + `SetWindowPos(hwnd, -2(HWND_TOP), x,y, W,H, 0x50)`。 | verified |
| `0x620E4500` | 13 | `?IsFullScreen@CD3DFrame@@QBEHXZ` | `(*((_DWORD*)this+77) >> 3) & 1` —— **bit3 = 全屏**。 | verified |
| `0x620E4510` | 38 | `?PostClose@CD3DFrame@@UBEXXZ` | `if (!(flags & 0x80)) { flags |= 0x80; PostMessageA(hwnd, WM_CLOSE(0x10), 0, 0); }` —— **幂等的"请求关闭"**。 | verified |
| `0x620E4540` | 114 | `?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z` | `a2 != 0` 时若 `(a2 & 7) != 0` 存四参数并返回 0，否则 `-234881025`；`a2 == 0` 时恢复默认：`flags = ((caps->DeviceType != 0) ? 2 : 0) | 1`、`color=0`、`z=1.0f`、`stencil=0`。 | verified |
| `0x620E45C0` | 477 | `?Run@CD3DFrame@@UAEJXZ` | ```c | verified |
| `0x620E47A0` | 359 | `?IntervalEvent@CD3DFrame@@AAEJXZ` | ★ **固定步长（fixed-timestep）累加器**。CooperativeLevel 判定同上；成功时： | verified |
| `0x620E4910` | 36 | `?Pause@CD3DFrame@@QBEXH@Z` | `a2` 非 0 → `flags |= 0x10`；否则 `flags &= ~0x10`。**仅置位，不碰设备**。 | verified |
| `0x620E4940` | 22 | `?GetCurrentSurfaceNo@CD3DFrame@@IBEJXZ` | `return *((_DWORD*)this+86) % (*((_DWORD*)this+98) + 1);` —— 当前后台缓冲序号对 `(缓冲数+1)` 取模。`+98`(`*98`) = 后台缓冲个数。 | verified |
| `0x620E4960` | 121 | `?RenderScene@CD3DFrame@@AAEJXZ` | `Device->Clear`(槽 +0x48，用 `+0x15C..+0x168` 四参数) → 失败返回 `1375666176` → 虚槽 +0x98（DrawScene，返回值即结果）→ `CD3DCursor::Render` → `Device->EndScene`(槽 +0x44)。 | verified |
| `0x620E49E0` | 1804 | `?MsgProc@CD3DFrame@@EAEJPAUHWND__@@IIJ@Z` | CD3DFrame::MsgProc（虚表槽 off_620F7398[0x00]） | certain |
| `0x620E53A0` | 234 | `sub_620E53A0` | [库] CRT/STL 运行库代码（234B） | library |
| `0x620E5490` | 222 | `sub_620E5490` | [库] CRT/STL 运行库代码（222B） | library |
| `0x620E5570` | 56 | `sub_620E5570` | 见 §9。逐个析构（步长 `0x24`）→ `0x620E8C50`（operator delete）→ 三指针清零。 | verified |
| `0x620E55B0` | 33 | `sub_620E55B0` | 见 §13。`_Myfirst==NULL` 时短路返回 0。 | verified |
| `0x620E55E0` | 56 | `sub_620E55E0` | 见 §7。逐个析构（步长 `0x20`=32）→ `operator delete` → 三指针清零。 | verified |
| `0x620E5650` | 19 | `sub_620E5650` | 19 字节容器操作。 | verified |
| `0x620E56A0` | 40 | `sub_620E56A0` | [库] CRT/STL 运行库代码（40B） | library |
| `0x620E56D0` | 14 | `sub_620E56D0` | 14 字节容器操作。 | verified |
| `0x620E56E0` | 12 | `sub_620E56E0` | 12 字节容器操作。 | verified |
| `0x620E56F0` | 574 | `sub_620E56F0` | [库] CRT/STL 运行库代码（574B） | library |
| `0x620E5930` | 206 | `sub_620E5930` | [库] CRT/STL 运行库代码（206B） | library |
| `0x620E5A00` | 14 | `sub_620E5A00` | 见 §11。`return operator_delete(p);`（`sub_620E8C50`） | verified |
| `0x620E5A10` | 835 | `sub_620E5A10` | 见 §2。`0x38E38E39` + `sar 3` = **÷36**（模拟器验证：36→1, 72→2, 720→20）。 | verified |
| `0x620E5D60` | 370 | `sub_620E5D60` | [库] CRT/STL 运行库代码（370B） | library |
| `0x620E5EE0` | 198 | `sub_620E5EE0` | 见 §8。`lea esi, [eax+18h]` 元素步长 24。 | verified |
| `0x620E5FB0` | 19 | `sub_620E5FB0` | 同上族。 | verified |
| `0x620E5FD0` | 774 | `sub_620E5FD0` | 见 §3。`sar 5` = **÷32**。 | verified |
| `0x620E62E0` | 199 | `sub_620E62E0` | 见 §7。`lea esi, [ecx+10h]` 元素步长 16。 | verified |
| `0x620E63B0` | 33 | `sub_620E63B0` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620E63E0` | 56 | `sub_620E63E0` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620E6420` | 412 | `sub_620E6420` | 见 §5。同样 `sar 2`。 | verified |
| `0x620E65C0` | 3 | `nullsub_1` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620E65D0` | 46 | `sub_620E65D0` | 见 §12。`test eax,eax; jz skip` —— 目的为 NULL 时只算长度。 | verified |
| `0x620E6600` | 1021 | `sub_620E6600` | [库] CRT/STL 运行库代码（1021B） | library |
| `0x620E6A00` | 235 | `sub_620E6A00` | [库] CRT/STL 运行库代码（235B） | library |
| `0x620E6AF0` | 59 | `sub_620E6AF0` | [库] CRT/STL 运行库代码（59B） | library |
| `0x620E6B30` | 145 | `sub_620E6B30` | [库] CRT/STL 运行库代码（145B） | library |
| `0x620E6BD0` | 613 | `sub_620E6BD0` | [库] CRT/STL 运行库代码（613B） | library |
| `0x620E6E40` | 81 | `sub_620E6E40` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620E6EA0` | 521 | `sub_620E6EA0` | 见 §4。`sar 2` = **÷4**。 | verified |
| `0x620E70B0` | 135 | `sub_620E70B0` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620E7140` | 82 | `sub_620E7140` | [库] CRT/STL 运行库代码（82B） | library |
| `0x620E71A0` | 25 | `sub_620E71A0` | [库] CRT/STL 运行库代码（25B） | library |
| `0x620E71C0` | 86 | `sub_620E71C0` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620E7220` | 27 | `sub_620E7220` | 见 §6。`p = new(0x14); p[1] = arg0; p[4] = arg4;`（dword 索引） | verified |
| `0x620E7240` | 37 | `sub_620E7240` | 见 §8。与上批 `0x620E65D0` 同构（计数版）。 | verified |
| `0x620E7270` | 67 | `sub_620E7270` | [库] CRT/STL 运行库代码（67B） | library |
| `0x620E72C0` | 17 | `sub_620E72C0` | 17 字节转发。 | verified |
| `0x620E72E0` | 480 | `sub_620E72E0` | [库] CRT/STL 运行库代码（480B） | library |
| `0x620E74C0` | 1 | `nullsub_2` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620E74D0` | 385 | `sub_620E74D0` | 见 §6。带 SEH；`rep movsd` 267 dword = 1068 B；对象偏移 `+0x43C`（1084）。 | verified |
| `0x620E7660` | 465 | `sub_620E7660` | [库] CRT/STL 运行库代码（465B） | library |
| `0x620E7840` | 17 | `sub_620E7840` | 17 字节转发。 | verified |
| `0x620E7860` | 29 | `sub_620E7860` | 目的非 NULL 时拷 3 个 dword（12 B）。 | verified |
| `0x620E7880` | 424 | `sub_620E7880` | [库] CRT/STL 运行库代码（424B） | library |
| `0x620E7A30` | 243 | `sub_620E7A30` | [库] CRT/STL 运行库代码（243B） | library |
| `0x620E7B30` | 733 | `sub_620E7B30` | 标准 `std::sort` / `_Sort` 内省排序： | verified |
| `0x620E7E10` | 78 | `sub_620E7E10` | ```c | verified |
| `0x620E7E60` | 455 | `sub_620E7E60` | [库] CRT/STL 运行库代码（455B） | library |
| `0x620E8030` | 27 | `sub_620E8030` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620E8050` | 422 | `sub_620E8050` | [库] CRT/STL 运行库代码（422B） | library |
| `0x620E8200` | 419 | `sub_620E8200` | [库] CRT/STL 运行库代码（419B） | library |
| `0x620E83B0` | 382 | `sub_620E83B0` | [库] CRT/STL 运行库代码（382B） | library |
| `0x620E8530` | 286 | `sub_620E8530` | 对 32 B 元素做小段排序（插入排序 + 尾部处理），`asm:14454` 有自递归调用 → 参与快排/堆排的收尾。 | verified |
| `0x620E8650` | 434 | `sub_620E8650` | [库] CRT/STL 运行库代码（434B） | library |
| `0x620E8810` | 412 | `sub_620E8810` | 接收 3 个 32 B 元素（拆成 3×(4 个 DWORD + 1 个 char + 4 个 int) = 3×9 参数 = 27，实际压 22 个），按 `sub_620E7E10` 的三键规则选出中位数并写出 pivot。 | verified |
| `0x620E89B0` | 422 | `sub_620E89B0` | [库] CRT/STL 运行库代码（422B） | library |
| `0x620E8B60` | 10 | `sub_620E8B60` | `call sub_620E8B70; jmp loc_620E8B80`（后者 `_atexit(loc_620E8B90)`）。它是 `.data:620FB004` 里登记的**静态初始化表项**（`asm:22035 dd offset sub_620E8B60`）→ **DLL 加载时由 CRT 自动调用**。 | verified |
| `0x620E8B70` | 167 | `sub_620E8B70` | ```asm | verified |
| `0x620E8C20` | 36 | `sub_620E8C20` | ```c | verified |
| `0x620E8C50` | 35 | `sub_620E8C50` | `if (p && sub_620E8CE0(p) == 0) sub_620E95AE(p);` —— 语义是 **「池归还成功则不 free；池不认领才 free」**。 | verified |
| `0x620E8C80` | 26 | `_DllMain@12` | 26 B，与 `0x620E8C50` 同族（`operator delete` 包装）。 | verified |
| `0x620E8CA0` | 61 | `sub_620E8CA0` | `if (a2 > 0x20 || !pool[8]) return 0;` → 进临界区 → 从 `pool[8]` 取一块，`pool[8] = block->next`，出临界区 → 返回块。 | verified |
| `0x620E8CE0` | 84 | `sub_620E8CE0` | ★ **指针归属校验 + 归还**： | verified |
| `0x620E8D80` | 6 | `GetVersionExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8D86` | 6 | `SetCurrentDirectoryA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8D8C` | 6 | `GetModuleFileNameA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8D92` | 6 | `WaitForSingleObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8D98` | 6 | `DeleteCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8D9E` | 6 | `InitializeCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DA4` | 6 | `OutputDebugStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DAA` | 6 | `LeaveCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DB0` | 6 | `EnterCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DB6` | 6 | `RegisterWindowMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DBC` | 6 | `PeekMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DC2` | 6 | `DestroyWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DC8` | 6 | `IsWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DCE` | 6 | `CharPrevExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DD4` | 6 | `LoadAcceleratorsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DDA` | 6 | `CreateWindowExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DE0` | 6 | `AdjustWindowRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DE6` | 6 | `SetRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DEC` | 6 | `RegisterClassExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DF2` | 6 | `DispatchMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DF8` | 6 | `TranslateMessage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8DFE` | 6 | `TranslateAcceleratorA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E04` | 6 | `GetMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E0A` | 6 | `ShowWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E10` | 6 | `DefWindowProcA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E16` | 6 | `GetWindowRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E1C` | 6 | `PostQuitMessage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E22` | 6 | `PostMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E28` | 6 | `SetActiveWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E2E` | 6 | `GetClientRect` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E34` | 6 | `GetWindowTextA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E3A` | 6 | `IsIconic` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E40` | 6 | `SetWindowPos` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E46` | 6 | `SetWindowTextA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E4C` | 6 | `SendMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E52` | 6 | `DrawMenuBar` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E58` | 6 | `GetMenu` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E5E` | 6 | `GetSystemMenu` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E64` | 6 | `SetMenu` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E6A` | 6 | `SetCapture` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E70` | 6 | `ReleaseCapture` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E76` | 6 | `ClientToScreen` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E7C` | 6 | `ScreenToClient` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E82` | 6 | `GetDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E88` | 6 | `ReleaseDC` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E8E` | 6 | `SystemParametersInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E94` | 6 | `wsprintfA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8E9A` | 6 | `SetFocus` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EA0` | 6 | `SetWindowLongA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EA6` | 6 | `GetCursorPos` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EAC` | 6 | `OpenIcon` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EB2` | 6 | `CloseWindow` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EB8` | 6 | `CoInitializeEx` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EBE` | 6 | `CoUninitialize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EC4` | 6 | `?Logging@@YAXPBD@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8ECA` | 6 | `??1CTimeCounter@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8ED0` | 6 | `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8ED6` | 6 | `??1CMMTimer@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EDC` | 6 | `?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EE2` | 6 | `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EE8` | 6 | `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EEE` | 6 | `??0CMMTimer@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EF4` | 6 | `??0CD3DCursor@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8EFA` | 6 | `?SetCursor@CD3DCursor@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@PBD@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F00` | 6 | `?InvalidateDevice@CD3DCursor@@QAEJXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F06` | 6 | `?ValidateDevice@CD3DCursor@@QAEJPAUIDirect3DDevice8@@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F0C` | 6 | `??1CD3DCursor@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F12` | 6 | `?Update@CD3DCursor@@QAEJM@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F18` | 6 | `?SetCursorPos@CD3DCursor@@QAEXABUtagPOINT@@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F1E` | 6 | `?Render@CD3DCursor@@QAEJXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F24` | 6 | `?FilpToGDICursor@CD3DCursor@@QAEJH@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620E8F2A` | 128 | `??_M@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（128B） | library |
| `0x620E8FAA` | 94 | `?__ArrayUnwind@@YGXPAXIHP6EX0@Z@Z` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620E9008` | 22 | `unknown_libname_1` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620E901E` | 23 | `__fpmath` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620E9035` | 1 | `nullsub_3` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620E9036` | 56 | `__cfltcvt_init` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620E906E` | 16 | `sub_620E906E` | 16 字节，疑为容器尾指针访问器。 | verified |
| `0x620E907E` | 45 | `?_JumpToContinuation@@YGXPAXPAUEHRegistrationNode@@@Z` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620E90B2` | 7 | `sub_620E90B2` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620E90B9` | 7 | `sub_620E90B9` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620E90C0` | 7 | `sub_620E90C0` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620E90C7` | 79 | `?_UnwindNestedFrames@@YGXPAUEHRegistrationNode@@PAUEHExceptionRecord@@@Z` | [库] CRT/STL 运行库代码（79B） | library |
| `0x620E9116` | 54 | `___CxxFrameHandler` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620E914C` | 26 | `___CxxLongjmpUnwind@4` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620E9166` | 84 | `?_CallCatchBlock2@@YAPAXPAUEHRegistrationNode@@PBU_s_FuncInfo@@PAXHK@Z` | [库] _CallCatchBlock2 | library |
| `0x620E91BA` | 37 | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX2@Z` | [库] CatchGuardHandler | library |
| `0x620E91DF` | 182 | `?_CallSETranslator@@YAHPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@H1@Z` | [库] _CallSETranslator | library |
| `0x620E9295` | 117 | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUTranslatorGuardRN@@PAX2@Z` | [库] TranslatorGuardHandler | library |
| `0x620E930A` | 123 | `?_GetRangeOfTrysToCheck@@YAPBU_s_TryBlockMapEntry@@PBU_s_FuncInfo@@HHPAI1@Z` | [库] _GetRangeOfTrysToCheck | library |
| `0x620E9388` | 32 | `__global_unwind2` | [库] CRT/STL 运行库代码（32B） | library |
| `0x620E93A8` | 34 | `__unwind_handler` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620E93CA` | 104 | `__local_unwind2` | [库] CRT/STL 运行库代码（104B） | library |
| `0x620E9432` | 35 | `__abnormal_termination` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620E9455` | 9 | `__NLG_Notify1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620E945E` | 24 | `__NLG_Notify` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E9476` | 82 | `_sprintf` | [库] CRT/STL 运行库代码（82B） | library |
| `0x620E94C8` | 39 | `__ftol` | [库] CRT/STL 运行库代码（39B） | library |
| `0x620E94EF` | 126 | `__onexit` | [库] CRT/STL 运行库代码（126B） | library |
| `0x620E956D` | 18 | `_atexit` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E957F` | 47 | `___onexitinit` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620E95AE` | 233 | `sub_620E95AE` | [库] CRT/STL 运行库代码（233B） | library |
| `0x620E9697` | 18 | `_malloc` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E96A9` | 44 | `__nh_malloc` | [库] CRT/STL 运行库代码（44B） | library |
| `0x620E96D5` | 252 | `sub_620E96D5` | [库] CRT/STL 运行库代码（252B） | library |
| `0x620E97D1` | 37 | `_div` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620E97F6` | 217 | `__CRT_INIT@12` | [库] CRT/STL 运行库代码（217B） | library |
| `0x620E98CF` | 157 | `DllEntryPoint` | [库] CRT/STL 运行库代码（157B） | library |
| `0x620E996C` | 51 | `__amsg_exit` | [库] CRT/STL 运行库代码（51B） | library |
| `0x620E99A8` | 189 | `__except_handler3` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620E9A65` | 27 | `__seh_longjmp_unwind@4` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620E9A80` | 97 | `?terminate@@YAXXZ` | [库] terminate | library |
| `0x620E9AE1` | 24 | `?unexpected@@YAXXZ` | [库] unexpected | library |
| `0x620E9AF9` | 86 | `sub_620E9AF9` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620E9B4F` | 18 | `__setdefaultprecision` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620E9B61` | 62 | `__ms_p5_test_fdiv` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620E9B9F` | 41 | `__ms_p5_mp_test_fdiv` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620E9BC8` | 90 | `__forcdecpt` | [库] CRT/STL 运行库代码（90B） | library |
| `0x620E9C22` | 78 | `__cropzeros` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620E9C70` | 24 | `__positive` | [库] CRT/STL 运行库代码（24B） | library |
| `0x620E9C88` | 62 | `__fassign` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620E9CC6` | 97 | `__cftoe` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620E9D27` | 194 | `__cftoe2` | [库] CRT/STL 运行库代码（194B） | library |
| `0x620E9DE9` | 85 | `__cftof` | [库] CRT/STL 运行库代码（85B） | library |
| `0x620E9E3E` | 167 | `__cftof2` | [库] CRT/STL 运行库代码（167B） | library |
| `0x620E9EE5` | 147 | `__cftog` | [库] CRT/STL 运行库代码（147B） | library |
| `0x620E9F78` | 81 | `__cfltcvt` | [库] CRT/STL 运行库代码（81B） | library |
| `0x620E9FC9` | 37 | `__shift` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620E9FEE` | 155 | `___InternalCxxFrameHandler` | [库] CRT/STL 运行库代码（155B） | library |
| `0x620EA089` | 435 | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@EH1@Z` | [库] FindHandler | library |
| `0x620EA23C` | 170 | `?FindHandlerForForeignException@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@HH1@Z` | [库] FindHandlerForForeignException | library |
| `0x620EA2E6` | 93 | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | [库] TypeMatch | library |
| `0x620EA343` | 158 | `___FrameUnwindToState` | [库] CRT/STL 运行库代码（158B） | library |
| `0x620EA3E1` | 22 | `unknown_libname_2` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620EA3F7` | 123 | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@PBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_TryBlockMapEntry@@H1E@Z` | [库] CatchIt | library |
| `0x620EA472` | 283 | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PBU_s_FuncInfo@@PAXHK@Z` | [库] CallCatchBlock | library |
| `0x620EA58D` | 42 | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | [库] ExFilterRethrow | library |
| `0x620EA5B7` | 452 | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PBU_s_HandlerType@@PBU_s_CatchableType@@@Z` | [库] BuildCatchObject | library |
| `0x620EA77B` | 103 | `unknown_libname_3` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620EA7E2` | 35 | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | [库] AdjustPointer | library |
| `0x620EA810` | 76 | `__CallSettingFrame@12` | [库] CRT/STL 运行库代码（76B） | library |
| `0x620EA85C` | 84 | `__mtinit` | [库] CRT/STL 运行库代码（84B） | library |
| `0x620EA8B0` | 30 | `__mtterm` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620EA8CE` | 19 | `__initptd` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620EA8E1` | 103 | `__getptd` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620EA948` | 160 | `__freeptd` | [库] CRT/STL 运行库代码（160B） | library |
| `0x620EA9E8` | 6 | `GetCurrentThreadId` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620EA9EE` | 6 | `GetCurrentThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620EA9F4` | 280 | `__flsbuf` | [库] CRT/STL 运行库代码（280B） | library |
| `0x620EAB0C` | 1825 | `__output` | [库] CRT/STL 运行库代码（1825B） | library |
| `0x620EB24D` | 53 | `_write_char` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620EB282` | 49 | `_write_multi_char` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620EB2B3` | 56 | `_write_string` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620EB2EB` | 13 | `_get_int_arg` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620EB2F8` | 16 | `_get_int64_arg` | [库] CRT/STL 运行库代码（16B） | library |
| `0x620EB308` | 14 | `_get_short_arg` | [库] CRT/STL 运行库代码（14B） | library |
| `0x620EB316` | 45 | `__cinit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620EB343` | 17 | `_exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620EB354` | 17 | `__exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620EB365` | 15 | `__cexit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620EB374` | 15 | `__c_exit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620EB383` | 163 | `_doexit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x620EB428` | 9 | `__lockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620EB431` | 9 | `__unlockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620EB43A` | 26 | `__initterm` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620EB454` | 815 | `sub_620EB454` | [库] CRT/STL 运行库代码（815B） | library |
| `0x620EB783` | 238 | `sub_620EB783` | [库] CRT/STL 运行库代码（238B） | library |
| `0x620EB871` | 45 | `sub_620EB871` | 见 §5。`GetModuleHandleA(NULL)` → `'MZ'`(0x5A4D) 校验 → | verified |
| `0x620EB89E` | 328 | `sub_620EB89E` | [库] CRT/STL 运行库代码（328B） | library |
| `0x620EB9E6` | 93 | `sub_620EB9E6` | [库] CRT/STL 运行库代码（93B） | library |
| `0x620EBA43` | 168 | `sub_620EBA43` | [库] CRT/STL 运行库代码（168B） | library |
| `0x620EBBBD` | 72 | `___sbh_heap_init` | [库] CRT/STL 运行库代码（72B） | library |
| `0x620EBC05` | 43 | `___sbh_find_block` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620EBC30` | 809 | `sub_620EBC30` | [库] CRT/STL 运行库代码（809B） | library |
| `0x620EBF59` | 777 | `___sbh_alloc_block` | [库] CRT/STL 运行库代码（777B） | library |
| `0x620EC262` | 177 | `___sbh_alloc_new_region` | [库] CRT/STL 运行库代码（177B） | library |
| `0x620EC313` | 251 | `___sbh_alloc_new_group` | [库] CRT/STL 运行库代码（251B） | library |
| `0x620EC40E` | 758 | `___sbh_resize_block` | [库] CRT/STL 运行库代码（758B） | library |
| `0x620EC7D5` | 815 | `___sbh_heap_check` | [库] CRT/STL 运行库代码（815B） | library |
| `0x620ECB04` | 6 | `sub_620ECB04` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620ECB26` | 324 | `sub_620ECB26` | ```c | verified |
| `0x620ECC6A` | 86 | `sub_620ECC6A` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620ECCC0` | 194 | `sub_620ECCC0` | [库] CRT/STL 运行库代码（194B） | library |
| `0x620ECD82` | 87 | `sub_620ECD82` | 见 §4。遍历 `off_620FB790` 环形链表，按 `[block+0x10] <= addr < [block+0x14]` 定位； | verified |
| `0x620ECDD9` | 69 | `sub_620ECDD9` | 见 §3。累加块大小 → 原字节清零 → `[block+4] = 0xF1` → | verified |
| `0x620ECE1E` | 520 | `sub_620ECE1E` | 调用 VirtualAlloc（内存分配/释放）；调用 3 个内部函数；被 3 处调用 | evidence |
| `0x620ED026` | 292 | `sub_620ED026` | 见 §1。256 字节块（头 8 + 数据 248），写 `*ptr=(BYTE)n` 记录跳过量， | verified |
| `0x620ED14A` | 169 | `sub_620ED14A` | 见 §2。`(addr - base) >> 12` 定位 4 KB 块；缩短/延长两种路径； | verified |
| `0x620ED351` | 41 | `__mtinitlocks` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620ED37A` | 108 | `__mtdeletelocks` | [库] CRT/STL 运行库代码（108B） | library |
| `0x620ED3E6` | 97 | `__lock` | [库] CRT/STL 运行库代码（97B） | library |
| `0x620ED447` | 21 | `__unlock` | [库] CRT/STL 运行库代码（21B） | library |
| `0x620ED473` | 1 | `nullsub_4` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620ED474` | 36 | `?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z` | [库] _set_new_handler | library |
| `0x620ED498` | 6 | `sub_620ED498` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620ED49E` | 27 | `__callnewh` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620ED4B9` | 444 | `__ioinit` | [库] CRT/STL 运行库代码（444B） | library |
| `0x620ED675` | 84 | `__ioterm` | [库] CRT/STL 运行库代码（84B） | library |
| `0x620ED6C9` | 185 | `__setenvp` | [库] CRT/STL 运行库代码（185B） | library |
| `0x620ED782` | 153 | `__setargv` | [库] CRT/STL 运行库代码（153B） | library |
| `0x620ED81B` | 436 | `_parse_cmdline` | [库] CRT/STL 运行库代码（436B） | library |
| `0x620ED9CF` | 306 | `___crtGetEnvironmentStringsA` | [库] CRT/STL 运行库代码（306B） | library |
| `0x620EDB01` | 57 | `__FF_MSGBANNER` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620EDB3A` | 339 | `__NMSG_WRITE` | [库] CRT/STL 运行库代码（339B） | library |
| `0x620EDCBE` | 23 | `_abort` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620EDCD5` | 19 | `__statusfp` | [库] CRT/STL 运行库代码（19B） | library |
| `0x620EDCE8` | 20 | `__clearfp` | [库] CRT/STL 运行库代码（20B） | library |
| `0x620EDCFC` | 53 | `__control87` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620EDD31` | 22 | `__controlfp` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620EDD47` | 43 | `__fpreset` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620EDD72` | 146 | `__abstract_cw` | [库] CRT/STL 运行库代码（146B） | library |
| `0x620EDE04` | 137 | `__hw_cw` | [库] CRT/STL 运行库代码（137B） | library |
| `0x620EDE8D` | 53 | `__abstract_sw` | [库] CRT/STL 运行库代码（53B） | library |
| `0x620EDEC2` | 117 | `__isctype` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620EDF37` | 8 | `__tolower` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620EDF3F` | 111 | `_tolower` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620EDFAE` | 203 | `_tolower_0` | [库] CRT/STL 运行库代码（203B） | library |
| `0x620EE079` | 73 | `__ZeroTail` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620EE0C2` | 86 | `__IncMan` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620EE118` | 140 | `__RoundMan` | [库] CRT/STL 运行库代码（140B） | library |
| `0x620EE1A4` | 27 | `__CopyMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620EE1BF` | 12 | `__FillZeroMan` | [库] CRT/STL 运行库代码（12B） | library |
| `0x620EE1CB` | 27 | `__IsZeroMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620EE1E6` | 141 | `__ShrMan` | [库] CRT/STL 运行库代码（141B） | library |
| `0x620EE273` | 364 | `__ld12cvt` | [库] CRT/STL 运行库代码（364B） | library |
| `0x620EE3DF` | 22 | `sub_620EE3DF` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620EE3F5` | 22 | `sub_620EE3F5` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620EE40B` | 122 | `__ld12told` | [库] CRT/STL 运行库代码（122B） | library |
| `0x620EE485` | 45 | `sub_620EE485` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620EE4B2` | 46 | `__atoldbl` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620EE4E0` | 45 | `sub_620EE4E0` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620EE50D` | 119 | `__fptostr` | [库] CRT/STL 运行库代码（119B） | library |
| `0x620EE584` | 92 | `__fltout2` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620EE5E0` | 182 | `___dtold` | [库] CRT/STL 运行库代码（182B） | library |
| `0x620EE6A0` | 7 | `_strcpy` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620EE6B0` | 224 | `_strcat` | [库] CRT/STL 运行库代码（224B） | library |
| `0x620EE790` | 88 | `_memset` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620EE7F0` | 821 | `_memcpy` | [库] CRT/STL 运行库代码（821B） | library |
| `0x620EEB30` | 123 | `_strlen` | [库] CRT/STL 运行库代码（123B） | library |
| `0x620EEBAB` | 7 | `__fptrap` | [库] CRT/STL 运行库代码（7B） | library |
| `0x620EEBB4` | 70 | `?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` | [库] CRT/STL 运行库代码（70B） | library |
| `0x620EEBFA` | 17 | `sub_620EEBFA` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620EEC0B` | 13 | `sub_620EEC0B` | [库] CRT/STL 运行库代码（13B） | library |
| `0x620EEC18` | 28 | `?_ValidateRead@@YAHPBXI@Z` | [库] _ValidateRead | library |
| `0x620EEC34` | 28 | `?_ValidateWrite@@YAHPAXI@Z` | [库] _ValidateWrite | library |
| `0x620EEC50` | 24 | `?_ValidateExecute@@YAHP6GHXZ@Z` | [库] _ValidateExecute | library |
| `0x620EEC70` | 132 | `_strcmp` | [库] CRT/STL 运行库代码（132B） | library |
| `0x620EECF4` | 317 | `sub_620EECF4` | [库] CRT/STL 运行库代码（317B） | library |
| `0x620EEE31` | 318 | `__XcptFilter` | [库] CRT/STL 运行库代码（318B） | library |
| `0x620EEF6F` | 58 | `_xcptlookup` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620EEFA9` | 101 | `__lseek` | [库] CRT/STL 运行库代码（101B） | library |
| `0x620EF00E` | 115 | `__lseek_lk` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620EF081` | 101 | `__write` | [库] CRT/STL 运行库代码（101B） | library |
| `0x620EF0E6` | 395 | `__write_lk` | [库] CRT/STL 运行库代码（395B） | library |
| `0x620EF271` | 68 | `__getbuf` | [库] CRT/STL 运行库代码（68B） | library |
| `0x620EF2B5` | 41 | `__isatty` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620EF2DE` | 168 | `___initstdio` | [库] CRT/STL 运行库代码（168B） | library |
| `0x620EF386` | 20 | `___endstdio` | [库] CRT/STL 运行库代码（20B） | library |
| `0x620EF39A` | 47 | `__lock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620EF3C9` | 35 | `__lock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EF3EC` | 47 | `__unlock_file` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620EF41B` | 35 | `__unlock_file2` | [库] CRT/STL 运行库代码（35B） | library |
| `0x620EF43E` | 89 | `_wctomb` | [库] CRT/STL 运行库代码（89B） | library |
| `0x620EF497` | 105 | `__wctomb_lk` | [库] CRT/STL 运行库代码（105B） | library |
| `0x620EF500` | 104 | `__aulldiv` | [库] CRT/STL 运行库代码（104B） | library |
| `0x620EF570` | 117 | `__aullrem` | [库] CRT/STL 运行库代码（117B） | library |
| `0x620EF5F0` | 821 | `_memcpy_0` | [库] CRT/STL 运行库代码（821B） | library |
| `0x620EF925` | 23 | `_strtol` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620EF93C` | 517 | `_strtoxl` | [库] CRT/STL 运行库代码（517B） | library |
| `0x620EFB70` | 188 | `_strchr` | [库] CRT/STL 运行库代码（188B） | library |
| `0x620EFC30` | 128 | `_strstr` | [库] CRT/STL 运行库代码（128B） | library |
| `0x620EFCB0` | 56 | `_strncmp` | [库] CRT/STL 运行库代码（56B） | library |
| `0x620EFCF0` | 47 | `__alloca_probe` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620EFD1F` | 429 | `__setmbcp` | [库] CRT/STL 运行库代码（429B） | library |
| `0x620EFECC` | 74 | `_getSystemCP` | [库] CRT/STL 运行库代码（74B） | library |
| `0x620EFF16` | 51 | `_CPtoLCID` | [库] CRT/STL 运行库代码（51B） | library |
| `0x620EFF49` | 41 | `_setSBCS` | [库] CRT/STL 运行库代码（41B） | library |
| `0x620EFF72` | 389 | `_setSBUpLow` | [库] CRT/STL 运行库代码（389B） | library |
| `0x620F00F7` | 16 | `__getmbcp` | [库] CRT/STL 运行库代码（16B） | library |
| `0x620F0107` | 28 | `___initmbctable` | [库] CRT/STL 运行库代码（28B） | library |
| `0x620F0123` | 137 | `___crtMessageBoxA` | [库] CRT/STL 运行库代码（137B） | library |
| `0x620F01B0` | 254 | `_strncpy` | [库] CRT/STL 运行库代码（254B） | library |
| `0x620F02AE` | 386 | `_signal` | [库] CRT/STL 运行库代码（386B） | library |
| `0x620F0430` | 98 | `_ctrlevent_capture@4` | [库] CRT/STL 运行库代码（98B） | library |
| `0x620F0492` | 386 | `_raise` | [库] CRT/STL 运行库代码（386B） | library |
| `0x620F0614` | 61 | `_siglookup` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620F065A` | 9 | `___pxcptinfoptrs` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620F0663` | 329 | `___crtGetStringTypeA` | [库] CRT/STL 运行库代码（329B） | library |
| `0x620F07AC` | 582 | `_setlocale` | [库] CRT/STL 运行库代码（582B） | library |
| `0x620F09F2` | 283 | `__setlocale_set_cat` | [库] CRT/STL 运行库代码（283B） | library |
| `0x620F0B0D` | 185 | `__setlocale_get_all` | [库] CRT/STL 运行库代码（185B） | library |
| `0x620F0BC6` | 280 | `__expandlocale` | [库] CRT/STL 运行库代码（280B） | library |
| `0x620F0CDE` | 3 | `sub_620F0CDE` | [库] CRT/STL 运行库代码（3B） | library |
| `0x620F0CE1` | 37 | `__strcats` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620F0D06` | 204 | `___lc_strtolc` | [库] CRT/STL 运行库代码（204B） | library |
| `0x620F0DD2` | 83 | `___lc_lctostr` | [库] CRT/STL 运行库代码（83B） | library |
| `0x620F0E25` | 548 | `___crtLCMapStringA` | [库] CRT/STL 运行库代码（548B） | library |
| `0x620F1049` | 43 | `_strncnt` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620F1074` | 33 | `___addl` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620F1095` | 94 | `___add_12` | [库] CRT/STL 运行库代码（94B） | library |
| `0x620F10F3` | 46 | `___shl_12` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620F1121` | 45 | `___shr_12` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620F114E` | 199 | `___mtold12` | [库] CRT/STL 运行库代码（199B） | library |
| `0x620F1215` | 1185 | `___strgtold12` | [库] CRT/STL 运行库代码（1185B） | library |
| `0x620F16E6` | 60 | `___STRINGTOLD` | [库] CRT/STL 运行库代码（60B） | library |
| `0x620F1722` | 659 | `_$I10_OUTPUT` | [库] CRT/STL 运行库代码（659B） | library |
| `0x620F19B5` | 115 | `__dosmaperr` | [库] CRT/STL 运行库代码（115B） | library |
| `0x620F1A28` | 9 | `__errno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620F1A31` | 9 | `___doserrno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620F1A3A` | 291 | `__alloc_osfhnd` | [库] CRT/STL 运行库代码（291B） | library |
| `0x620F1B5D` | 124 | `__set_osfhnd` | [库] CRT/STL 运行库代码（124B） | library |
| `0x620F1BD9` | 127 | `__free_osfhnd` | [库] CRT/STL 运行库代码（127B） | library |
| `0x620F1C58` | 66 | `__get_osfhandle` | [库] CRT/STL 运行库代码（66B） | library |
| `0x620F1C9A` | 167 | `__open_osfhandle` | [库] CRT/STL 运行库代码（167B） | library |
| `0x620F1D41` | 95 | `__lock_fhandle` | [库] CRT/STL 运行库代码（95B） | library |
| `0x620F1DA0` | 34 | `__unlock_fhandle` | [库] CRT/STL 运行库代码（34B） | library |
| `0x620F1DC2` | 129 | `__fcloseall` | [库] CRT/STL 运行库代码（129B） | library |
| `0x620F1E43` | 47 | `_fflush` | [库] CRT/STL 运行库代码（47B） | library |
| `0x620F1E72` | 46 | `__fflush_lk` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620F1EA0` | 92 | `__flush` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620F1EFC` | 9 | `sub_620F1EFC` | [库] CRT/STL 运行库代码（9B） | library |
| `0x620F1F05` | 164 | `_flsall` | [库] CRT/STL 运行库代码（164B） | library |
| `0x620F1FA9` | 8 | `__toupper` | [库] CRT/STL 运行库代码（8B） | library |
| `0x620F1FB1` | 111 | `_toupper` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620F2020` | 204 | `_toupper_0` | [库] CRT/STL 运行库代码（204B） | library |
| `0x620F20EC` | 145 | `___init_time` | [库] CRT/STL 运行库代码（145B） | library |
| `0x620F217D` | 846 | `__get_lc_time` | [库] CRT/STL 运行库代码（846B） | library |
| `0x620F24CB` | 400 | `__free_lc_time` | [库] CRT/STL 运行库代码（400B） | library |
| `0x620F265B` | 469 | `___init_numeric` | [库] CRT/STL 运行库代码（469B） | library |
| `0x620F2830` | 55 | `_fix_grouping` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620F2867` | 203 | `___init_monetary` | [库] CRT/STL 运行库代码（203B） | library |
| `0x620F2932` | 290 | `__get_lc_lconv` | [库] CRT/STL 运行库代码（290B） | library |
| `0x620F2A54` | 55 | `_fix_grouping_0` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620F2A8B` | 78 | `__free_lc_lconv` | [库] CRT/STL 运行库代码（78B） | library |
| `0x620F2AD9` | 581 | `___init_ctype` | [库] CRT/STL 运行库代码（581B） | library |
| `0x620F2D1E` | 3 | `sub_620F2D1E` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620F2D30` | 62 | `_strcspn` | [库] CRT/STL 运行库代码（62B） | library |
| `0x620F2D70` | 58 | `_strpbrk` | [库] CRT/STL 运行库代码（58B） | library |
| `0x620F2DAA` | 381 | `___get_qualified_locale` | [库] CRT/STL 运行库代码（381B） | library |
| `0x620F2F27` | 88 | `_TranslateName` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620F2F7F` | 135 | `_GetLcidFromLangCountry` | [库] CRT/STL 运行库代码（135B） | library |
| `0x620F3006` | 516 | `_LangCountryEnumProc@4` | [库] CRT/STL 运行库代码（516B） | library |
| `0x620F320A` | 86 | `_GetLcidFromLanguage` | [库] CRT/STL 运行库代码（86B） | library |
| `0x620F3260` | 189 | `_LanguageEnumProc@4` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620F331D` | 55 | `_GetLcidFromCountry` | [库] CRT/STL 运行库代码（55B） | library |
| `0x620F3354` | 134 | `_CountryEnumProc@4` | [库] CRT/STL 运行库代码（134B） | library |
| `0x620F33DA` | 26 | `_GetLcidFromDefault` | [库] CRT/STL 运行库代码（26B） | library |
| `0x620F33F4` | 102 | `_ProcessCodePage` | [库] CRT/STL 运行库代码（102B） | library |
| `0x620F345A` | 31 | `_TestDefaultCountry` | [库] CRT/STL 运行库代码（31B） | library |
| `0x620F3479` | 98 | `_TestDefaultLanguage` | [库] CRT/STL 运行库代码（98B） | library |
| `0x620F34DB` | 54 | `_IsThisWindowsNT` | [库] CRT/STL 运行库代码（54B） | library |
| `0x620F3511` | 230 | `_crtGetLocaleInfoA@16` | [库] CRT/STL 运行库代码（230B） | library |
| `0x620F35F7` | 57 | `_LcidFromHexString` | [库] CRT/STL 运行库代码（57B） | library |
| `0x620F3630` | 33 | `_GetPrimaryLen` | [库] CRT/STL 运行库代码（33B） | library |
| `0x620F3651` | 544 | `___ld12mul` | [库] CRT/STL 运行库代码（544B） | library |
| `0x620F3871` | 124 | `___multtenpow12` | [库] CRT/STL 运行库代码（124B） | library |
| `0x620F38ED` | 49 | `_fclose` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620F391E` | 76 | `__fclose_lk` | [库] CRT/STL 运行库代码（76B） | library |
| `0x620F396A` | 147 | `__commit` | [库] CRT/STL 运行库代码（147B） | library |
| `0x620F39FD` | 143 | `__Getdays` | [库] CRT/STL 运行库代码（143B） | library |
| `0x620F3A8C` | 149 | `__Getmonths` | [库] CRT/STL 运行库代码（149B） | library |
| `0x620F3B21` | 562 | `__Gettnames` | [库] CRT/STL 运行库代码（562B） | library |
| `0x620F3D6E` | 250 | `sub_620F3D6E` | [库] CRT/STL 运行库代码（250B） | library |
| `0x620F3E68` | 1007 | `__expandtime` | [库] CRT/STL 运行库代码（1007B） | library |
| `0x620F4257` | 39 | `__store_str` | [库] CRT/STL 运行库代码（39B） | library |
| `0x620F427E` | 111 | `__store_num` | [库] CRT/STL 运行库代码（111B） | library |
| `0x620F42ED` | 73 | `__store_number` | [库] CRT/STL 运行库代码（73B） | library |
| `0x620F4336` | 719 | `__store_winword` | [库] CRT/STL 运行库代码（719B） | library |
| `0x620F4605` | 312 | `___getlocaleinfo` | [库] CRT/STL 运行库代码（312B） | library |
| `0x620F473D` | 6 | `sub_620F473D` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F4743` | 453 | `___crtGetStringTypeW` | [库] CRT/STL 运行库代码（453B） | library |
| `0x620F4908` | 45 | `__itoa` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620F4935` | 92 | `_xtoa` | [库] CRT/STL 运行库代码（92B） | library |
| `0x620F4991` | 42 | `__ltoa` | [库] CRT/STL 运行库代码（42B） | library |
| `0x620F49BB` | 27 | `__ultoa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620F49D6` | 49 | `__i64toa` | [库] CRT/STL 运行库代码（49B） | library |
| `0x620F4A07` | 134 | `_x64toa@20` | [库] CRT/STL 运行库代码（134B） | library |
| `0x620F4A8D` | 27 | `__ui64toa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620F4AB0` | 208 | `__strcmpi` | [库] CRT/STL 运行库代码（208B） | library |
| `0x620F4B80` | 257 | `__strnicmp` | [库] CRT/STL 运行库代码（257B） | library |
| `0x620F4C81` | 139 | `_atol` | [库] CRT/STL 运行库代码（139B） | library |
| `0x620F4D17` | 186 | `__atoi64` | [库] CRT/STL 运行库代码（186B） | library |
| `0x620F4DD1` | 93 | `__close` | [库] CRT/STL 运行库代码（93B） | library |
| `0x620F4E2E` | 131 | `__close_lk` | [库] CRT/STL 运行库代码（131B） | library |
| `0x620F4EB1` | 43 | `__freebuf` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620F4EDC` | 46 | `___tzset` | [库] CRT/STL 运行库代码（46B） | library |
| `0x620F4F0A` | 22 | `__tzset` | [库] CRT/STL 运行库代码（22B） | library |
| `0x620F4F20` | 647 | `__tzset_lk` | [库] CRT/STL 运行库代码（647B） | library |
| `0x620F51C8` | 428 | `__isindst_0` | [库] CRT/STL 运行库代码（428B） | library |
| `0x620F5374` | 320 | `_cvtdate` | [库] CRT/STL 运行库代码（320B） | library |
| `0x620F54B4` | 275 | `___crtGetLocaleInfoW` | [库] CRT/STL 运行库代码（275B） | library |
| `0x620F55C7` | 286 | `___crtGetLocaleInfoA` | [库] CRT/STL 运行库代码（286B） | library |
| `0x620F56F0` | 52 | `__allmul` | [库] CRT/STL 运行库代码（52B） | library |
| `0x620F5745` | 125 | `_getenv` | [库] CRT/STL 运行库代码（125B） | library |
| `0x620F57C2` | 63 | `__mbsnbicoll` | [库] CRT/STL 运行库代码（63B） | library |
| `0x620F5801` | 110 | `___wtomb_environ` | [库] CRT/STL 运行库代码（110B） | library |
| `0x620F586F` | 637 | `___crtCompareStringA` | [库] CRT/STL 运行库代码（637B） | library |
| `0x620F5AEC` | 43 | `_strncnt_0` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620F5B17` | 391 | `___crtsetenv` | [库] CRT/STL 运行库代码（391B） | library |
| `0x620F5C9E` | 88 | `_findenv` | [库] CRT/STL 运行库代码（88B） | library |
| `0x620F5CF6` | 103 | `_copy_environ` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620F5D5D` | 151 | `__mbschr` | [库] CRT/STL 运行库代码（151B） | library |
| `0x620F5DF4` | 43 | `__strdup` | [库] CRT/STL 运行库代码（43B） | library |
| `0x620F5E1F` | 156 | `??0_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit构造 | library |
| `0x620F5EBB` | 21 | `??1_Lockit@std@@QAE@XZ` | [库] _Lockit::_Lockit 析构 | library |
| `0x620F5ED0` | 6 | `Direct3DCreate8` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5ED6` | 6 | `RtlUnwind` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EDC` | 6 | `HeapFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EE2` | 6 | `HeapAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EE8` | 6 | `GetCommandLineA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EEE` | 6 | `GetVersion` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EF4` | 6 | `GetProcAddress` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5EFA` | 6 | `GetModuleHandleA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F00` | 6 | `GetCurrentThreadId_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F06` | 6 | `TlsSetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F0C` | 6 | `TlsAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F12` | 6 | `TlsFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F18` | 6 | `SetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F1E` | 6 | `TlsGetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F24` | 6 | `GetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F2A` | 6 | `GetCurrentThread_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F30` | 6 | `ExitProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F36` | 6 | `TerminateProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F3C` | 6 | `GetCurrentProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F42` | 6 | `HeapReAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F48` | 6 | `HeapSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F4E` | 6 | `GetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F54` | 6 | `HeapDestroy` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F5A` | 6 | `HeapCreate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F60` | 6 | `VirtualFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F66` | 6 | `VirtualAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F6C` | 6 | `IsBadWritePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F72` | 6 | `FatalAppExitA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F78` | 6 | `SetHandleCount` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F7E` | 6 | `GetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F84` | 6 | `GetFileType` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F8A` | 6 | `GetStartupInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F90` | 6 | `FreeEnvironmentStringsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F96` | 6 | `FreeEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5F9C` | 6 | `WideCharToMultiByte` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FA2` | 6 | `GetEnvironmentStrings` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FA8` | 6 | `GetEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FAE` | 6 | `WriteFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FB4` | 6 | `InterlockedDecrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FBA` | 6 | `InterlockedIncrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FC0` | 6 | `SetUnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FC6` | 6 | `IsBadReadPtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FCC` | 6 | `IsBadCodePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FD2` | 6 | `UnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FD8` | 6 | `SetFilePointer` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FDE` | 6 | `GetCPInfo` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FE4` | 6 | `GetACP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FEA` | 6 | `GetOEMCP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FF0` | 6 | `LoadLibraryA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FF6` | 6 | `SetConsoleCtrlHandler` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F5FFC` | 6 | `MultiByteToWideChar` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6002` | 6 | `GetStringTypeA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6008` | 6 | `GetStringTypeW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F600E` | 6 | `Sleep` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6014` | 6 | `LCMapStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F601A` | 6 | `LCMapStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6020` | 6 | `SetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6026` | 6 | `IsValidLocale` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F602C` | 6 | `IsValidCodePage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6032` | 6 | `GetLocaleInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6038` | 6 | `EnumSystemLocalesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F603E` | 6 | `GetUserDefaultLCID` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6044` | 6 | `FlushFileBuffers` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F604A` | 6 | `CloseHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6050` | 6 | `GetTimeZoneInformation` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6056` | 6 | `GetLocaleInfoW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F605C` | 6 | `CompareStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6062` | 6 | `CompareStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F6068` | 6 | `SetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620F606E` | 6 | `InterlockedExchange` | [跳板] 转发到目标函数（6B） | thunk |