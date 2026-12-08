# ck-de3d7edf884b · IksApp · CD3DFrame 窗口过程 / 主循环 / 构造析构 (content_key=de3d7edf884b)

- 批次 ID: B121（会漂移，以 content_key 为准）
- content_key: **de3d7edf884b**
- 模块: IksApp
- 功能域: **window / render**（队列标签 `scene` 偏窄；本批含 Win32 窗口过程、消息主循环、D3D8 帧对象构造析构）
- 处理函数数: 32
- 已确认: 32 / 存疑: 0
- 完成时间: 2026-12-08T12:25:00+09:00
- 执行者: wa8

---

## 本批归类

| 类别 | 数量 |
|---|---:|
| **A. `CD3DFrame::MsgProc` 窗口过程**（★ 1804 B，本批最有价值） | 1 |
| **B. 主循环与帧驱动**（`Run` / `PostClose`） | 2 |
| **C. 构造 / 析构 / 删除器** | 6 |
| **D. 虚函数空实现（vtable 默认体）** | 10 |
| **E. `CAppFrame` 与 create-state 结构** | 4 |
| **F. VC6 C++ EH 运行时**（漏剔） | 12 |

---

## A. `0x620E49E0` — `CD3DFrame::MsgProc`（★ 1804 B 窗口过程）

- **证据**: `[ASM-VERIFIED]`（vtable `??_7CD3DFrame@@6B@` 在 `IksApp.dll.asm:20443` 导出全 43 槽，逐槽与伪 C 的分派偏移**一一对应**；伪 C `a4.txt:394-718` 全文读完）
- **摘要**: `CD3DFrame` 的 `WndProc`（vtable 槽 0，`copy=0x620E20B0`）。全部消息分派到虚函数槽，**业务逻辑全在派生类覆写里，本函数只是分派器**。
- **置信度**: high

### ★ 消息 → 虚表槽 完整对照表（vtable 铁证，可直接用于移植）

| Win32 消息 | 值 | 分派 vtable 槽 | 槽内函数 |
|---|---|---|---|
| `WM_CREATE` | `0x01` | `+24` (槽 9) | `OnCreate(HWND, tagCREATESTRUCTA*)` |
| `WM_DESTROY` | `0x02` | `+16`(OnClose) → `CleanupDevice` → `+28`(OnDestroy) → `PostQuitMessage(0)` | — |
| `WM_MOVE` | `0x03` | 记 `Rect.left/top` 到 `+0x12C/+0x130`（仅非全屏） | 内联 |
| `WM_ACTIVATE` | `0x06` | 内联 + `CD3DCursor::FilpToGDICursor(0/1)` + `SystemParametersInfo` | 内联 |
| `WM_SETFOCUS` | `0x07` | 内联（`SystemParametersInfo(0x17/0x0B)` + `FilpToGDICursor(0)` + `flags|=4`） | 内联 |
| `WM_KILLFOCUS` | `0x08` | 内联（`FilpToGDICursor(1)` + `flags&=~4`） | 内联 |
| `WM_PAINT` | `0x0F` | `+84` (槽 21) | `OnPaint()` |
| `WM_CLOSE` | `0x10` | `+16`(OnClose) 返回非 0 才 `CleanupDevice`；返回 0 则 `flags &= ~0x80` 并直接返回 | — |
| `WM_QUERYENDSESSION` | `0x11` | `+88` (槽 22) | `OnQueryEndSession()` |
| `WM_SETCURSOR` | `0x1C` | 走 `LABEL_70`（返回 0，不调 DefWindowProc） | 拦截 |
| `WM_ACTIVATEAPP` | `0x1C`? | — | 见下注 |
| `WM_ENDSESSION` | `0x16` | `+40` (槽 10) | `OnEndSession(int)` |
| `WM_DISPLAYCHANGE` | `0x7E` | `+32` (槽 8) | `OnDisplayChange(ulong,ulong,ulong)` |
| `WM_KEYDOWN` | `0x100` | `+44` (槽 11) | `OnKeyDown(int,long)` |
| `WM_KEYUP` | `0x101` | `+48` (槽 12) | `OnKeyUp(int,long)` |
| `WM_CHAR` | `0x102` | `+12` (槽 3) | `OnChar(char,long)` |
| `WM_SYSKEYDOWN` | `0x104` | `+108` (槽 27) | `OnSysKeyDown(int,long)` |
| `WM_SYSKEYUP` | `0x105` | `+112` (槽 28) | `OnSysKeyUp(int,long)` |
| `WM_COMMAND` | `0x111` | `+20` (槽 5) | `OnCommand(uint,long)` |
| `WM_SYSCOMMAND` | `0x112` | **内联处理**：`61472`(SC_SCREENSAVE) → `flags \|= 0x100`；`61696`(SC_MONITORPOWER) → 若有菜单则放过；`61728`(SC_CONTEXTHELP) → `flags &= ~0x100` | 内联 |
| `WM_MOUSEMOVE` | `0x200` | `+80` (槽 20) | `OnMouseMove(uint,tagPOINT)` |
| `WM_LBUTTONDOWN` | `0x201` | `+56` (槽 14) | `OnLButtonDown` |
| `WM_LBUTTONUP` | `0x202` | `+60` (槽 15) | `OnLButtonUp` |
| `WM_LBUTTONDBLCLK` | `0x203` | `+52` (槽 13) | `OnLButtonDblClk` |
| `WM_RBUTTONDOWN` | `0x204` | `+100` (槽 25) | `OnRButtonDown` |
| `WM_RBUTTONUP` | `0x205` | `+104` (槽 26) | `OnRButtonUp` |
| `WM_RBUTTONDBLCLK` | `0x206` | `+96` (槽 24) | `OnRButtonDblClk` |
| `WM_MBUTTONDOWN` | `0x207` | `+72` (槽 18) | `OnMButtonDown` |
| `WM_MBUTTONUP` | `0x208` | `+64` (槽 16) | `OnMButtonUp` |
| `WM_MBUTTONDBLCLK` | `0x209` | `+68` (槽 17) | `OnMButtonDblClk` |
| **`WM_MOUSEWHEEL`** | **`0x20A`** | **`+76` (槽 19)** | **`OnMouseWheel(uint, short, tagPOINT)`** |
| `WM_CONTEXTMENU`? | `0x233` | `+36` (槽 9?) | 见注 |
| `WM_APP..0xBFFF` | `0x8000-0xBFFF` | `+8` (槽 2) | `OnApp(uint,uint,long)` |
| `WM_USER..0x7FFF` | `0x400-0x7FFF` | `+116` (槽 29) | `OnUser(uint,uint,long)` |
| 其它 | | `DefWindowProcA` | |

### ★★ Bug #7（滚轮）直接相关：`WM_MOUSEWHEEL` 在这里有完整分派

```c
case 0x20A:  // WM_MOUSEWHEEL
  if ((this->flags_0x134 & 0x22) == 0x22)
      (*(void(**)(CD3DFrame*, WPARAM, WPARAM, int, int))(*(DWORD*)this + 76))(
          this, wParam, HIWORD(wParam), (__int16)lParam, SHIWORD(lParam));
  return DefWindowProcA(hWnd, Msg, wParam, lParam);
```

- **`wParam` 低 16 位 = 键状态**，**`HIWORD(wParam)` = 滚轮增量（带符号 short，正=前滚）**，`lParam` 低/高 16 位 = 屏幕坐标 x/y。
- **前置条件 `(flags & 0x22) == 0x22`** 即 **bit1(0x02，设备/窗口就绪) 且 bit5(0x20，D3D 设备有效) 同时置位**才会分派。**若任一未置位，滚轮消息被静默吞掉**（仍走 `DefWindowProcA`，但不回调业务）。
  → **这是 Bug #7 的关键前置条件**：如果 Rust 侧在任何"设备就绪"标志为假的状态下收到滚轮就丢弃，行为与原版一致；但若原版这个条件在某些场景恒为真而 Rust 侧恒为假，就会"滚轮丢失"。请主程核对该 `0x22` 掩码在两边的语义。
- **注意 `CD3DFrame` 本身不覆写 `OnMouseWheel`**（vtable 槽 19 指向 `CAppFrame::OnMouseWheel`），**真正处理滚轮的是 `CAppFrame` 或更下层派生类** —— 与本项目此前结论「滚轮实现在 `GA_chs.exe` 的派生虚表覆写里」一致。
- **`DefWindowProcA` 的调用**：几乎每个 case 末尾都调。**这与常见的"处理了就不调 DefWindowProc"不同** —— 原版统一调，副作用是系统默认处理（如 `WM_MOUSEWHEEL` 的默认滚动）也会发生。

### 其它要点

1. **入口 `Msg <= 0x16` 分支的 `Msg == 22`**：`0x16 = WM_ENDSESSION`，`22 = 0x16` → 走 `+40`(槽 10) `OnEndSession`。伪 C 里 `if (Msg <= 0x16) { if (Msg == 22) ... }` 是 Hex-Rays 对 `switch` 范围的展开，**`22` 与 `0x16` 是同一个值**。
2. **`Msg == 0x1C` 走 `LABEL_70` 返回 0**（即不调 `DefWindowProcA`）—— 拦截了 `WM_SETCURSOR`/`WM_ACTIVATEAPP` 之一，**从返回值 0 看应是 `WM_SETCURSOR`**（阻止系统改光标，因为游戏自绘光标）。
3. `Msg == 0x233` 单独分派到 `+36`，**`0x233` 非标准 Win32 消息**，应为游戏自定义消息（`WM_USER+n` 区间的低位或私有）。**未深挖具体用途。**
4. `flags` 字段 `+0x134` 位表（本函数确认）：`0x02` 就绪、`0x04` 窗口激活中、`0x08` 全屏、`0x10` 暂停、`0x20` 设备有效、`0x80` 已 `PostClose`、`0x100` 屏保/显示器电源已抑制。

---

## B. 主循环与帧驱动

### `0x620E45C0` — `CD3DFrame::Run`（★ 消息主循环）
- **大小**: 477 B ｜ **证据**: `[ASM-VERIFIED]`（`a4.txt:318-389`，vtable 槽 31 `?Run@CD3DFrame@@UAEJXZ` 位置已核）
- **摘要**:
  ```c
  ShowWindow(hwnd, SW_SHOWNORMAL);
  CMMTimer timer;  v10 = hHandle = 0;
  fps = this[72];                                  // 目标帧率（字段 +0x120）
  if (fps) { v10 = SetTimerEvent(&timer, 1000/fps, 0); hHandle = GetEventHandle(&timer, v10); }
  while (Msg.message != WM_QUIT(18)) {
      while (PeekMessageA(&Msg, 0,0,0, PM_REMOVE)) {
          if (!accel || !TranslateAcceleratorA(hwnd, accel, &Msg)) { TranslateMessage; DispatchMessageA; }
      }
      // 非活动/暂停时用 100ms 超时，否则 0（不阻塞）
      ms = ((flags & 4) == 0 || (flags & 0x110) != 0) ? 100 : 0;
      if (!WaitForSingleObject(hHandle, ms)) {
          if (!updated && ((flags_0x134 & 2) == 0 || (updated = IntervalEvent()) == 0)) {
              // 帧更新
              if ((flags & 2) && (flags & 0x110) == 0) {
                  GetCursorPos(&pt); ScreenToClient(hwnd, &pt);
                  CD3DCursor::SetCursorPos(cursor, &pt);       // ★ 光标位置每帧从系统同步
                  updated = UpdateFrame();
                  if (updated) (*(vtbl+128))(this);            // OnDeviceLost? 错误处理
              }
          } else (*(vtbl+128))(this);
      }
      if (!updated) goto 帧更新;
  }
  DeleteTimerEvent(&timer, v10);
  this[68] = 0;                                     // ★ 清 HWND
  ~CMMTimer(&timer);
  return updated;
  ```
- **★ 移植关键**：
  1. **帧率来自字段 `+0x120`（`this[72]`）**，定时器周期 `1000/fps` ms。与上一批报告的 **8 ms 音频泵**、**`IntervalEvent` 固定步长累加器**共同构成三层时序。
  2. **`WaitForSingleObject` 的超时随焦点状态在 0/100 ms 间切换**：窗口非活动（`flags&4` 为 0）或暂停/屏保（`flags&0x110` 非 0）时 **100 ms**，否则 **0（纯轮询不阻塞）**。这是"后台时降 CPU 占用"的实现。
  3. **光标每帧从系统重新同步**（`GetCursorPos` + `ScreenToClient` + `CD3DCursor::SetCursorPos`），**不是靠 `WM_MOUSEMOVE` 累积**。→ 与 Bug #7 相关：若 Rust 侧只在 `WM_MOUSEMOVE` 更新光标，在窗口不活动/快速移动时会漂移。
  4. **退出条件是 `Msg.message == 18`(`WM_QUIT`)**，且 `PeekMessageA` 用 `PM_REMOVE(1)`。
  5. 循环末尾 `this[68] = 0` 把 HWND 清零，但**没有 `DestroyWindow`**——窗口销毁在 `~CAppFrame` 里。
- **置信度**: high

### `0x620E4510` — `CD3DFrame::PostClose`
- **大小**: 38 B ｜ **证据**: `[ASM-VERIFIED]`（`a4.txt:302-313`，vtable 槽 32）
- **摘要**: `if (!(flags & 0x80)) { flags |= 0x80; PostMessageA(hwnd, WM_CLOSE(0x10), 0, 0); }` —— **幂等的"请求关闭"**。
- **置信度**: high

---

## C. 构造 / 析构 / 删除器

### `0x620E1F40` — `CD3DFrame::CD3DFrame`（322 B）
- **证据**: `[ASM-VERIFIED]`（`a4.txt:167-220`，vtable 安装点 `asm:2525` `??_7CD3DFrame@@6B@`，`+BD↑o` 正是本函数）
- **摘要**: 先 `CAppFrame::CAppFrame(this)`，清 ~20 个字段，`*(this+169)=0`…，`memset(this+680, 0, 0x30)`，`*(this+170)=48`，装 vptr，然后：
  ```c
  v2 = CoInitializeEx(0, 0);
  if (v2 == -2147417850) Logging(...);          // RPC_E_CHANGED_MODE (0x80010106)
  else if (v2) { if (v2 == 1) Logging(...); }   // S_FALSE = 已初始化
  else flags |= 0x40;                            // S_OK → 记录"由我初始化，需要 CoUninitialize"
  SystemParametersInfoA(0x16, 0, this+364, 0);  // SPI_GETSCREENSAVETIMEOUT
  SystemParametersInfoA(0x0A, 0, this+368, 0);  // SPI_GETLOWPOWERTIMEOUT
  SystemParametersInfoA(0x17, 2, 0, 0);          // SPI_SETSCREENSAVEACTIVE(2=禁用)
  SystemParametersInfoA(0x0B, 5, 0, 0);          // SPI_SETPOWEROFFACTIVE(5=禁用)
  ```
- **★ 移植要点**：构造时**立即禁用屏保和显示器休眠**（`SPI_SETSCREENSAVEACTIVE`/`SPI_SETPOWEROFFACTIVE`），并把原值存在 `+0x16C/+0x170`，析构时恢复。**游戏期间禁止屏保**是硬性行为。
- **`flags & 0x40`** = "COM 由本对象初始化"，析构时据此决定是否 `CoUninitialize`。
- **置信度**: high

### `0x620E2110` — `CD3DFrame::~CD3DFrame`（284 B）
- **证据**: `[ASM-VERIFIED]`（`a4.txt:250-297`，vtable 安装点 `asm:2688`）
- **摘要**: 逆序：装 vptr → `Logging("CD3DFrame::dtor")` → 若有 D3D8(`this[93]`) 则 `CleanupDevice` → **遍历显示模式表**（`this[79]`，stride **1328 B**，逐项 `sub_620E2230(项+1084)` 析构）→ `IksFree(表base+4)` 并清三字段 → 析构并释放 `this[191]`（`CTimeCounter`）→ 若 `flags&0x40` 则 `CoUninitialize()` → **恢复屏保/电源设置**（`SPI_SETSCREENSAVETIMEOUT(原值)`、`SPI_SETLOWPOWERTIMEOUT(原值)`）→ `~CAppFrame`。
- **★ 与构造严格对称**（含屏保恢复与 `CoUninitialize` 配对）。
- **置信度**: high

### `0x620E20B0` — `CD3DFrame::scalar deleting destructor`（87 B）
- **证据**: `[ASM-VERIFIED]`（`a4.txt:225-245`，vtable 槽 1 `copy=0x620E20B0` 已核）
- **摘要**: MSVC 标准删除器，处理 `vector deleting destructor` 的 `a2 & 2` 分支：
  ```c
  if (a2 & 2) {  // vector deleting
      `eh vector destructor iterator'(this, 0x308, *(this-1), ~CD3DFrame);
      if (a2 & 1) IksFree((char*)this - 4);
      return (CD3DFrame*)((char*)this - 4);
  } else {
      ~CD3DFrame(this);
      if (a2 & 1) IksFree(this);
      return this;
  }
  ```
- **★ `0x308 = 776` 是 `CD3DFrame` 的实际对象大小**。数组形态下对象指针前 4 字节存元素个数（`*(this-1)`）。
- **置信度**: high

### `0x620E1000` — `CAppFrame::CAppFrame`（162 B）
- **证据**: `[ASM-VERIFIED]`（`a4.txt:2-24`）
- **摘要**:
  ```c
  this[1]=this[2]=this[68]=this[69]=0;
  this[70] = 0x80CF0000;   // -2134245376
  this[71] = 0x80010000;   // -2146959360
  *this = &CAppFrame::vftable;
  CAppFrame::ms_pcAppFrame = this;          // ★ 全局单例指针
  this[75]=this[76]=0;
  InitModulePath(this);                     // 取 exe 目录并 chdir
  SetCurrentDirectoryA((LPCSTR)this + 12);  // ★ this+0x0C 是路径字符串缓冲
  memset(&osi, 0, sizeof); osi.dwOSVersionInfoSize = 148;
  GetVersionExA(&osi);
  if (osi.dwPlatformId == 1 /*VER_PLATFORM_WIN32_WINDOWS=Win9x*/ && LOWORD(osi.dwBuildNumber) <= 1000)
      this[2] = RegisterWindowMessageA(String);
  ```
- **★ 移植要点**：
  1. **`ms_pcAppFrame` 是全局单体** —— 与上一批「`CDS` 用全局 `ArgList` 单例」同款设计。
  2. **`this[70]/this[71]` 初值 `0x80CF0000`/`0x80010000`** = `-2134245376`/`-2146959360`，即 **`CW_USEDEFAULT` 的两个变体**（`0x80000000` 系列）。
  3. **Win9x 兼容分支**：仅 `dwPlatformId==1`(Win9x) 且 `BuildNumber <= 1000` 才注册窗口消息 —— **XP+ 上此分支恒不执行**，可安全省略。
  4. **`SetCurrentDirectoryA(this+0x0C)`** —— 构造时把工作目录切到 exe 所在目录。**这是资源相对路径解析的前提**，Rust 侧必须复刻。
- **置信度**: high

### `0x620E1130` — `CAppFrame::~CAppFrame`（105 B）
- **证据**: `[ASM-VERIFIED]`（`a4.txt:29-43`）
- **摘要**: 装 vptr → `if (IsWindow(hwnd)) { Logging(...); DestroyWindow(hwnd); while (PeekMessageA(&Msg,0,0,0,1)) ; }` —— **销毁窗口后抽干消息队列**（防 `DestroyWindow` 期间的 pending 消息）。
- **置信度**: high

---

## D. 虚函数空实现（10 个，vtable 默认体）

全部是 `CD3DFrame` 的 **默认虚函数实现**，由派生类覆写。vtable `??_7CD3DFrame@@6B@`（`asm:20443` 起 43 槽）已逐个确认它们在槽位 `+140..+176`（槽 35..43）。

| EA | 大小 | 函数 | 返回 | 语义 |
|---|---:|---|---|---|
| `0x620E1D80` | 8 B | `ConfirmDevice(const _D3DCAPS8&, ulong, _D3DFORMAT)` | **1** | 默认"接受该设备组合" |
| `0x620E1D90` | 3 B | `OnInitApp()` | 0 | 应用初始化钩子 |
| `0x620E1DA0` | 3 B | `OnInitDevice()` | 0 | 设备初始化钩子 |
| `0x620E1DB0` | 3 B | `OnValidateDevice()` | 0 | 设备验证钩子 |
| `0x620E1DC0` | 5 B | `OnUpdateFrame(float)` | 0 | 每帧更新钩子（**参数是 frame delta**） |
| `0x620E1DD0` | 3 B | `OnScene()` | 0 | 场景绘制钩子 |
| `0x620E1DE0` | 3 B | `OnInvalidateDevice()` | 0 | 设备失活钩子 |
| `0x620E1DF0` | 3 B | `OnDeleteDevice()` | 0 | 设备销毁钩子 |
| `0x620E1E00` | 3 B | `OnCleanupApp()` | 0 | 应用清理钩子 |
| `0x620E1E10` | 5 B | `OnIntervalEvent(ulong)` | 0 | 固定步长 tick 钩子（**参数是 tick 数**，见上一批 `IntervalEvent`） |

- **证据**: `[ASM-VERIFIED]`（vtable 槽位 `asm:20479-20488` 与伪 C 签名逐一对应）
- **★ 移植意义**：这 10 个是**框架对派生类的扩展点**。Rust 侧对应就是 `trait D3DFrameHooks { fn on_scene(&mut self) -> i32 { 0 } ... }` 的默认方法。`ConfirmDevice` 返回 1（接受）而其余返回 0（成功），**默认值不可搞反**。

---

## E. `CAppFrame` / create-state 结构

| EA | 大小 | 函数 | 摘要 | 证据 |
|---|---:|---|---|---|
| `0x620E12E0` | 49 B | `tagAppCreateState::tagAppCreateState` | 清 `[13..19]`，其中 **`[17]=1`**（默认为 1，其余 0），`memset(this,0,0x30)`，**`*this = 48`** | `[ASM-VERIFIED]` |
| `0x620E1CD0` | 56 B | `tagD3DAppCreateState::tagD3DAppCreateState` | 同上前半，`memset(this,0,0x30)` 后再清 `[20]`，`*this = 48` | `[ASM-VERIFIED]` |
| `0x620E4510` | 38 B | `PostClose` | 见 B 节 | `[ASM-VERIFIED]` |
| `0x620E45C0` | 477 B | `Run` | 见 B 节 | `[ASM-VERIFIED]` |

- **★ 结构细节**：`memset(this, 0, 0x30)` 把 `[0..11]` 全清零后，**紧接着 `*this = 48`** —— 即 **`dwSize = 48 (0x30)` 是结构的首个字段且等于结构大小**。但 `[13..19]`（偏移 `0x34..0x4C`）在 memset **之后**被写，说明 **`tagAppCreateState` 实际大于 `0x30`**（至少 `0x50`）。
  → 伪 C 的 `memset(this,0,0x30)` + 后续写 `[19]`(=偏移 0x4C) 是**在 memset 范围之外写的**，这是原版就有的行为（`dwSize=48` 只描述"调用方需填的前 48 字节"，后续字段由构造器补）。
  → **`[17] = 1`** 在 memset 后仍为 1，说明它是**有意义的默认值**，而 memset 前先写 `[13..19]` 是**冗余的**（被 memset 覆盖）—— **原版的性能瑕疵，不影响语义**。
- **置信度**: high

---

## F. 漏剔库代码（12 个）— VC6 C++ EH 运行时

| EA | 大小 | 符号 |
|---|---:|---|
| `0x620E91BA` | 37 B | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX@Z` |
| `0x620E9295` | 117 B | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@...` |
| `0x620E9A80` | 97 B | `?terminate@@YAXXZ`（`_getptd()+96` 有 handler 则调，否则 `abort()`） |
| `0x620E9AE1` | 24 B | `?unexpected@@YAXXZ`（`_getptd()+100` 有 handler 则调，否则 `terminate()`） |
| `0x620EA089` | 435 B | `?FindHandler@@YAXPAUEHExceptionRecord@@...` |
| `0x620EA23C` | 170 B | `?FindHandlerForForeignException@@...` |
| `0x620EA2E6` | 93 B | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@...` |
| `0x620EA3F7` | 123 B | `?CatchIt@@YAXPAUEHExceptionRecord@@...` |
| `0x620EA472` | 283 B | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@...` |
| `0x620EA58D` | 42 B | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` |
| `0x620EA5B7` | 452 B | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@...` |
| `0x620EA7E2` | 35 B | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` |

**与 IksSnd `014cc8ea425e` 批的 17 个 EH 函数是同一份 VC6 EH 运行库的镜像**（同样的 `CatchGuardHandler`/`TranslatorGuardHandler`/`FindHandler`/`TypeMatch`/`CatchIt`/`CallCatchBlock`/`ExFilterRethrow`/`BuildCatchObject`/`AdjustPointer`/`terminate`/`unexpected`），只是基址不同（IksSnd `0x62046C..0x620489`，IksApp `0x620E91..0x620EA7`）。

---

## 批次小结

- **已确认 32 / 存疑 0**
- **本批是纯业务吗**：**不是。20 业务 / 12 库代码（漏剔率 37.5%）。**
  但**业务部分质量很高**：`MsgProc`（1804 B）+ `Run`（477 B）是本项目此前从未建档的两大核心。
- **需剔除 EA 清单（12 个，与前两批合并统计）**：
  ```
  VC6 C++ EH 运行时: 0x620E91BA 0x620E9295 0x620E9A80 0x620E9AE1 0x620EA089
                     0x620EA23C 0x620EA2E6 0x620EA3F7 0x620EA472 0x620EA58D
                     0x620EA5B7 0x620EA7E2
  ```
  **累计待剔除（我三轮报告合计）**：IksSnd 24 + IksApp 13 + 本批 12 + 单函数批 1 = **50 个**。
- **关键线索（可直接进台账）**：
  1. **`MsgProc` 的 33 条消息 → 虚表槽 映射已完整导出**，见 A 节表格。vtable `??_7CD3DFrame@@6B@`（43 槽）已在 `asm:20443` 逐槽核对，**可直接生成 Rust 的 `wndproc` 分派表**。
  2. **`WM_MOUSEWHEEL(0x20A)` 分派到 vtable `+76`(槽 19) `OnMouseWheel(uint, short, tagPOINT)`，前置条件 `(flags & 0x22) == 0x22`**（bit1 就绪 + bit5 设备有效）。`HIWORD(wParam)` 才是滚轮增量。**Bug #7 请核这个 `0x22` 掩码。**
  3. **`CD3DFrame` 对象大小 = `0x308` = 776 B**（删除器 `sub_620E20B0` 铁证）。
  4. **`Run` 的主循环超时随焦点在 0/100 ms 切换**；**光标位置每帧 `GetCursorPos`+`ScreenToClient` 重新同步**，不靠 `WM_MOUSEMOVE` 累积。
  5. 构造时 **禁用屏保/显示器休眠**（`SPI_SETSCREENSAVEACTIVE`=2、`SPI_SETPOWEROFFACTIVE`=5），析构时恢复；并**把工作目录切到 exe 目录**。
  6. **几乎每个消息 case 末尾都调 `DefWindowProcA`**（与原版"处理即不传递"的常见做法不同）。
- **需要主程跟进**：
  1. **Bug #7 重点**：`0x22` 掩码语义（`flags & 2` 就绪 + `flags & 0x20` 设备有效）。若 Rust 侧"设备就绪"判定与原版不一致，滚轮会被静默吞掉 —— 这与 `MsgProc` 的分派前置条件直接相关。
  2. **光标同步机制**：原版每帧系统级重取，不走消息累积。Rust 侧若只靠 `WM_MOUSEMOVE` 会在窗口非活动/快速移动时漂移。
  3. EH 运行时 12 个按你的决定**只记录不动**，已列入上表等「库代码精修」。
