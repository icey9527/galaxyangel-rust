# B005 · IksApp · scene · vt_620F7294

- 批次 ID: B005
- 模块: IksApp
- 功能域: scene
- 类/虚表: vt_620F7294（CAppFrame 虚表，33 槽）
- 处理函数数: 33
- 已确认: 33 / 存疑: 0
- 完成时间: 2026-12-08T03:16:39+09:00
- 执行者: worker-b005

## 取证方式说明（重要）

本批 **MCP 调用 0 次**（额度 25 次未用）。取证改为直接对原始二进制做反汇编：

- `D:\ga\IksApp.dll`（md5 `aba85c0ae0c47ee6835c5132c070798a`，imagebase `0x620e0000`）
- `D:\ga\GA_chs.exe`（md5 `55570f36535a3043a21a02b1f1095ce8`，imagebase `0x400000`）

使用本机已装的 `capstone 5.0.3` + `pefile`（即 `tools/disasm.py` 的同一套依赖），
逐条反汇编 + 手工解码 3 张 switch 跳转表。**本文件所有 `[ASM-VERIFIED]` 均来自真实机器码**，
不是伪 C 推断。辅助脚本为一次性临时文件，已在交付前删除，未在工作区留下任何残留。

---

## 一、`0x620E1410` 完整 switch 分派表（本批核心）

`CAppFrame::MsgProc(HWND, UINT msg, WPARAM, LPARAM)`，797 B。

结构：三层判定 + 两段区间扫描 + 兜底。

```
cmp msg,0x111 / ja  → 走 C 段
  cmp msg,0x111 / je → case 0x111 (0x620E1583)
  cmp msg,0x16  / ja → 走 B 段
  cmp msg,0x16  / je → case 0x16  (0x620E14F7)
  lea eax,[msg-1] / cmp eax,0x10 / ja → 兜底
       jmp [0x620E1730 + idx*4]   ← A 表（索引字节 0x620E174C）
B 段: lea eax,[msg-0x7E] / cmp eax,0x87 / ja → 兜底
       jmp [0x620E1760 + idx*4]   ← B 表（索引字节 0x620E177C）
C 段: lea eax,[msg-0x200] / cmp eax,0x33 / ja → 兜底
       jmp [0x620E1804 + idx*4]   ← C 表（索引字节 0x620E1838）
```

**跳转表已逐表解码完毕**。下表每个 `case` 都与对应 `WM_*` 语义精确吻合，
且与 `VTABLES.md` 的槽位名一一对上 —— 这是分派表被正确解出的最强交叉验证。

### 1.1 真实分派（非兜底的 case 全表）

| 消息 | WM 名 | 目标块 | 调用 | 虚表槽 | 槽目标 | 语义校验 |
|---|---|---|---|---|---|---|
| `0x0001` | WM_CREATE | `0x620E1480` | `call [eax+0x18]` | `[0x18]` | `0x620E18B0` OnCreate | ✅ |
| `0x0002` | WM_DESTROY | `0x620E149B` | `call [eax+0x1c]` + `PostQuitMessage(0)` | `[0x1c]` | `0x620E18C0` OnDestroy | ✅ |
| `0x0003` | WM_MOVE | `0x620E14AF` | `GetWindowRect([esi+0x110],&r)` → 存 `[esi+0x12C]`/`[esi+0x130]` | — | — | ✅ |
| `0x000F` | WM_PAINT | `0x620E14DA` | `call [eax+0x54]` | `[0x54]` | `0x620E19A0` OnPaint | ✅ |
| `0x0010` | WM_CLOSE | `0x620E1467` | `call [eax+0x10]`，返回值≠0 则调 DefWindowProc | `[0x10]` | `0x620E1890` OnClose | ✅ |
| `0x0011` | WM_QUERYENDSESSION | `0x620E14E6` | `call [eax+0x58]` | `[0x58]` | `0x620E19B0` OnQueryEndSession | ✅ |
| `0x0016` | WM_ENDSESSION | `0x620E14F7` | `call [eax+0x28]` | `[0x28]` | `0x620E18F0` OnEndSession | ✅ |
| `0x007E` | WM_DISPLAYCHANGE | `0x620E152F` | `call [eax+0x20]` | `[0x20]` | `0x620E18D0` OnDisplayChange | ✅ |
| `0x0100` | WM_KEYDOWN | `0x620E154B` | `call [eax+0x2c]` | `[0x2c]` | `0x620E1900` OnKeyDown | ✅ |
| `0x0101` | WM_KEYUP | `0x620E1559` | `call [eax+0x30]` | `[0x30]` | `0x620E1910` OnKeyUp | ✅ |
| `0x0102` | WM_CHAR | `0x620E1521` | `call [eax+0x0c]` | `[0x0c]` | `0x620E1880` OnChar | ✅ |
| `0x0104` | WM_SYSKEYDOWN | `0x620E1567` | `call [eax+0x6c]` | `[0x6c]` | `0x620E1A00` OnSysKeyDown | ✅ |
| `0x0105` | WM_SYSKEYUP | `0x620E1575` | `call [eax+0x70]` | `[0x70]` | `0x620E1A10` OnSysKeyUp | ✅ |
| `0x0111` | WM_COMMAND | `0x620E1583` | `call [eax+0x14]` | `[0x14]` | `0x620E18A0` OnCommand | ✅ |
| `0x0200` | WM_MOUSEMOVE | `0x620E1683` | `call [eax+0x50]` | `[0x50]` | `0x620E1990` OnMouseMove | ✅ |
| `0x0201` | WM_LBUTTONDOWN | `0x620E15E1` | `call [eax+0x38]` | `[0x38]` | `0x620E1930` OnLButtonDown | ✅ |
| `0x0202` | WM_LBUTTONUP | `0x620E15FB` | `call [eax+0x3c]` | `[0x3c]` | `0x620E1940` OnLButtonUp | ✅ |
| `0x0203` | WM_LBUTTONDBLCLK | `0x620E15C7` | `call [eax+0x34]` | `[0x34]` | `0x620E1920` OnLButtonDblClk | ✅ |
| `0x0204` | WM_RBUTTONDOWN | `0x620E16B1` | `call [eax+0x64]` | `[0x64]` | `0x620E19E0` OnRButtonDown | ✅ |
| `0x0205` | WM_RBUTTONUP | `0x620E16C8` | `call [eax+0x68]` | `[0x68]` | `0x620E19F0` OnRButtonUp | ✅ |
| `0x0206` | WM_RBUTTONDBLCLK | `0x620E169A` | `call [eax+0x60]` | `[0x60]` | `0x620E19D0` OnRButtonDblClk | ✅ |
| `0x0207` | WM_MBUTTONDOWN | `0x620E162F` | `call [eax+0x48]` | `[0x48]` | `0x620E1970` OnMButtonDown | ✅ |
| `0x0208` | WM_MBUTTONUP | `0x620E1649` | `call [eax+0x40]` | `[0x40]` | `0x620E1950` OnMButtonUp | ✅ |
| `0x0209` | WM_MBUTTONDBLCLK | `0x620E1615` | `call [eax+0x44]` | `[0x44]` | `0x620E1960` OnMButtonDblClk | ✅ |
| **`0x020A`** | **WM_MOUSEWHEEL** | **`0x620E1663`** | **`call [eax+0x4C]`** | **`[0x4c]`** | **`0x620E1980` OnMouseWheel** | **✅** |
| `0x0233` | WM_DROPFILES | `0x620E15AF` | `call [eax+0x24]` | `[0x24]` | `0x620E18E0` OnDropFiles | ✅ |
| `0x400..0x7FFF` | WM_USER 区间 | `0x620E16DF→0x620E16EF` | `call [eax+0x74]` | `[0x74]` | `0x620E1A20` OnUser | ✅ |
| `0x8000..0xBFFF` | WM_APP 区间 | `0x620E16DF→0x620E170B` | `call [eax+0x08]` | `[0x08]` | `0x620E1870` OnApp | ✅ |

`0x0004..0x000E`、`0x007F..0x00FF`、`0x0103`、`0x020B..0x0232` → 全部落到兜底 `0x620E16DF`（不处理）。

### 1.2 两个"不明显"的分支（容易误读，特别标注）

- **`0x0003` WM_MOVE 不调虚函数**：直接 `GetWindowRect` 把窗口矩形左上角写进
  `[this+0x12C]` / `[this+0x130]`（该块**不**走 DefWindowProc，直接 jmp 0x620E1715 返回 0）。
- **`0x0010` WM_CLOSE 是唯一带返回值判断的 case**：`call [eax+0x10]` 若返回非 0
  则跳到 `0x620E1715` 交给 DefWindowProc；若返回 0 则直接 `ret 0x10`。
- **兜底 `0x620E1715`**：`push lParam; push wParam; push msg; push hwnd; call DefWindowProcA`，返回值即 MsgProc 返回值。

### 1.3 参数封包（`0x620E1663` 处，Bug #1 的直接依据）

```asm
620E1663  mov  ecx, edi        ; edi = lParam
620E1667  shr  ecx, 0x10
620E166A  movsx ecx, cx        ; (short)HIWORD(lParam)  → pt.y
620E166D  movsx eax, di        ; (short)LOWORD(lParam)  → pt.x
620E1670  push ecx             ; pt.y
620E1671  push eax             ; pt.x
620E1676  shr  eax_ebx, 0x10   ; (wParam>>16)           → zDelta
620E1679  push eax             ; zDelta
620E167A  push ebx             ; wParam
620E167B  call [edx+0x4c]
```

即 `OnMouseWheel(nFlags=wParam, zDelta=HIWORD(wParam), pt={LOWORD(lParam),HIWORD(lParam)})`，
共 16 字节参数 —— 与 `0x620E1980` 的 `ret 0x10` **完全吻合**。
与符号 `MAEXIFUtagPOINT@@`（`unsigned int, short, tagPOINT` = 4+4+8）**完全吻合**。

---

## 二、33 个槽的空壳 / 实作分类

| 类别 | 数量 | EA |
|---|---:|---|
| 真实实现 | 5 | `0x620E1410` `0x620E11E0` `0x620E1320` `0x620E10D0` `0x620E1A70` |
| 空壳（3–6 B） | 28 | 其余全部 |

空壳可再分 5 种机器码形态（**逐字节核对**）：

| 形态 | 字节 | 语义 | 数量 | EA |
|---|---|---|---:|---|
| `ret 4*N`（纯 no-op，void） | `c2 0c 00` / `c2 08 00` / `c2 10 00` / `c2 04 00` | 什么都不做 | 22 | `0x620E1870` `1880` `18A0` `18D0` `18E0` `18F0` `1900` `1910` `1920` `1930` `1940` `1950` `1960` `1970` `1980` `1990` `19D0` `19E0` `19F0` `1A00` `1A10` `1A20` |
| `ret`（1 B） | `c3` | 什么都不做 | 2 | `0x620E18C0` `0x620E19A0` |
| `xor eax,eax; ret 8` | `33 c0 c2 08 00` | **返回 0（FALSE）** | 1 | `0x620E18B0` OnCreate |
| `or eax,-1; ret` | `83 c8 ff c3` | **返回 -1（TRUE）** | 1 | `0x620E1890` OnClose |
| `mov eax,1; ret` | `b8 01 00 00 00 c3` | **返回 1（TRUE）** | 2 | `0x620E19B0` OnQueryEndSession、`0x620E19C0` OnQueryOpen |

> ⚠️ 注意：`OnCreate` 返回 **0**，`OnClose` 返回 **-1**，`OnQueryEndSession`/`OnQueryOpen` 返回 **1**。
> 这三处返回值有语义（影响 DefWindowProc 是否接续），移植时**不能**统一写成 `void` 空函数。

---

## 三、这些空壳在 `GA_chs.exe` 里被谁覆写（已查明）

`GA_chs.exe` 中存在一个派生自主应用帧类的对象，其虚表在 **`0x4D36C0`（46 槽）**，
对象的 vptr = **`0x4D36CC`**（= 表首 +0x0C，即前 3 槽属于另一个基类子对象）。
`0x4D36CC` 起正好 43 槽 = `CD3DFrame` 的 43 槽（`off_620F7398`），
而 `CAppFrame` 的 33 槽就是这 43 槽的前 33 个。

**映射关系：`CAppFrame` 表下标 k ↔ EXE 表下标 k+3。**

用 8 个独立锚点交叉验证，**全部命中**（这是该映射成立的证明）：

| CAppFrame 槽 | 原名 | EXE 表下标 | EXE 目标 | 校验 |
|---|---|---|---|---|
| `[0x00]` | MsgProc | 3 | `0x494386` thunk→`IksApp!MsgProc@CD3DFrame` | ✅ |
| `[0x18]` | OnCreate | 9 | `0x494380` thunk→`IksApp!OnCreate@CAppFrame` | ✅ |
| `[0x20]` | OnDisplayChange | 11 | `0x49437A` thunk | ✅ |
| `[0x24]` | OnDropFiles | 12 | `0x494374` thunk | ✅ |
| `[0x4C]` | **OnMouseWheel** | **22** | **`0x4048E0`（真实实现）** | ✅ |
| `[0x50]` | OnMouseMove | 23 | `0x404920`，内部 import `Iks2DGrp!OnMouseMove@CGMan` | ✅ |
| `[0x54]` | OnPaint | 24 | `0x49436E` thunk | ✅ |
| `[0x78]` | Create | 33 | `0x494350` thunk | ✅ |
| `[0x7C]` | Run | 34 | `0x49434A` thunk→`CD3DFrame::Run`（派生覆写） | ✅ |

### 3.1 EXE 侧覆写清单（`0x4D36C0` 表，46 槽）

**被真实实现覆写的空壳（19 个）：**

| CAppFrame 槽 | 方法 | EXE 覆写地址 |
|---|---|---|
| `[0x08]` | OnApp | `0x404560` |
| `[0x0C]` | OnChar | `0x4045A0` |
| `[0x10]` | OnClose | `0x4045D0` |
| `[0x14]` | OnCommand | `0x404600` |
| `[0x1C]` | OnDestroy | `0x404660` |
| `[0x28]` | OnEndSession | `0x404690` |
| `[0x2C]` | OnKeyDown | `0x4046C0` |
| `[0x30]` | OnKeyUp | `0x404710` |
| `[0x34]` | OnLButtonDblClk | `0x404740` |
| `[0x38]` | OnLButtonDown | `0x404780` |
| `[0x3C]` | OnLButtonUp | `0x4047D0` |
| `[0x40]` | OnMButtonUp | `0x4048A0` |
| `[0x44]` | OnMButtonDblClk | `0x404820` |
| `[0x48]` | OnMButtonDown | `0x404860` |
| **`[0x4C]`** | **OnMouseWheel** | **`0x4048E0`** |
| `[0x50]` | OnMouseMove | `0x404920` |
| `[0x60]` | OnRButtonDblClk | `0x404980` |
| `[0x64]` | OnRButtonDown | `0x4049C0` |
| `[0x68]` | OnRButtonUp | `0x404A10` |
| `[0x74]` | OnUser | `0x404A50` |

**未被覆写、仍然直接 thunk 回 IksApp 空壳的（8 个）：**
`OnCreate`→`0x620E18B0`、`OnDisplayChange`→`0x620E18D0`、`OnDropFiles`→`0x620E18E0`、
`OnPaint`→`0x620E19A0`、`OnQueryEndSession`→`0x620E19B0`、`OnQueryOpen`→`0x620E19C0`、
`OnSysKeyDown`→`0x620E1A00`、`OnSysKeyUp`→`0x620E1A10`。

> 即：**`OnPaint` 在整个游戏里是彻底的 no-op**（EXE 也 thunk 回 1 字节的 `ret`）。

### 3.2 真实 `OnMouseWheel` 实现（`0x4048E0`）—— Bug #1 的落点

```asm
004048E0  test byte ptr [ecx+0x344], 1   ; 某个"允许输入"标志位
004048E7  je   0x404917                  ; 未置位 → 直接返回
004048E9  mov  eax, [ecx+0x314]
004048EF  test eax, eax
004048F1  je   0x404917                  ; 空指针 → 直接返回
004048F3  mov  eax, [ecx+0x310]          ; 取输入/事件管理器
004048F9  mov  ecx, [eax]                ; → [+0x00] 得接收者
...
00404904  mov  ecx, [ecx+0x18]           ; → [+0x18] 得实际 sink
0040490C  mov  edx, [ecx]                ; sink 虚表
00404914  call [edx+0x54]                ; 转发到 sink 的 vtable 槽 +0x54
00404917  ret  0x10                      ; 4 个参数（与 OnMouseWheel 16B 签名一致）
```

**交叉验证**：同族的 `OnMouseMove`（`0x404920`）走**完全相同**的链
（同样的 `[+0x344]&1`、同样的 `[+0x314]`、同样的 `[+0x310]→[+0x18]`），
只是 sink 槽是 `+0x58` 且 `ret 0xc`（3 参数）—— 与 `OnMouseMove` 的 12 字节签名吻合 ✅。

**结论（对 Bug #1 的直接含义）**：
滚轮事件**不**在 IksApp.dll 里被处理。`CAppFrame::OnMouseWheel`（`0x620E1980`）确认是
3 字节 `ret 0x10` 空壳；真正处理在 `GA_chs.exe` 派生类的 `0x4048E0`，
它把事件转发给内部 sink 的 vtable 槽 `+0x54`。**任何只移植 IksApp 的 MsgProc + 基类空壳
的移植体，必然丢失滚轮** —— 因为 handler 根本不在这个 DLL 里。

---

## 函数明细

### `0x620E10D0` — `CAppFrame_vectorDeletingDtor`
- **大小**: 87 B
- **签名**: `virtual void * __thiscall CAppFrame::\`vector deleting destructor'(unsigned int)`
- **摘要**: 虚表槽 `[0x04]` 的 MSVC 析构辅助函数。按 flags 位决定「只析构」或「析构+operator delete」，向量形式走 `__ehvec_dtor`。
- **证据**: `[ASM-VERIFIED]` `test bl,2` → `__ehvec_dtor(this, 0x134, [this-4], ~CAppFrame)`；`test bl,1` → `operator delete`。`ret 4` 吃掉 flags 参数。
- **被调者**: `0x620E1130` (`??1CAppFrame@@MAE@XZ`)、`0x620E8F2A` (`??_M@YGXPAXIHP6EX0@Z@Z` = eh vector dtor iterator)、`0x620E8C50` (operator delete)
- **跨DLL**: 无
- **备注**: **`sizeof(CAppFrame) = 0x134 = 308`**（由 `push 0x134` 直接读出）。此槽**不是**消息处理器，是标准析构槽。
- **置信度**: high

### `0x620E11E0` — `CAppFrame_Create`
- **大小**: 252 B
- **签名**: `virtual HRESULT __thiscall CAppFrame::Create(tagAppCreateState *)`
- **摘要**: 填 `WNDCLASSEX`（`lpfnWndProc = 0x620E13E0` 即 `CAppFrame::WndProc`）→ `RegisterClassExA` → 按 `tagAppCreateState` 的 `x/y/w/h/style` 算窗口矩形 → `CreateWindowExA` → HWND 存 `[this+0x110]`；若给了加速键表则 `LoadAcceleratorsA` 存 `[this+0x114]`。
- **证据**: `[ASM-VERIFIED]` 反汇编确认调用序：`SetRect` → `AdjustWindowRect` → `CreateWindowExA` → `[edi+0x110]`。函数末尾 `IsWindow` → `neg/sbb/and 0x9F000000/add 0x61000000`，成功时返回 **`S_OK`(0)**。
- **调用者**: `0x620E2310` (`CD3DFrame::Create`)
- **跨DLL**: 无
- **置信度**: high

### `0x620E1320` — `CAppFrame_Run`
- **大小**: 155 B
- **签名**: `virtual HRESULT __thiscall CAppFrame::Run(void)`
- **摘要**: 标准 Win32 消息循环：`ShowWindow(hwnd,1)` → `GetMessageA` 循环 → 有加速键表时 `TranslateAcceleratorA`，否则 `TranslateMessage`+`DispatchMessageA`。循环结束把 `[this+0x110]` 清零并返回 `msg.wParam`。
- **证据**: `[ASM-VERIFIED]` 反汇编逐条核对上述调用序；`0x620E1397`/`0x620E13AB` 两处 `mov [esi+0x110],0`。
- **跨DLL**: 无
- **置信度**: high

### `0x620E1410` — `CAppFrame_MsgProc`
- **大小**: 797 B
- **签名**: `virtual LRESULT __thiscall CAppFrame::MsgProc(HWND, UINT, WPARAM, LPARAM)`
- **摘要**: 主窗口消息分派器。3 张跳转表（A:`0x1730`/B:`0x1760`/C:`0x1804`，索引字节表分别在 `0x174C`/`0x177C`/`0x1838`）把 25 个 `WM_*` 消息映射到 CAppFrame 虚表对应槽；`case 0x20A` 调 `[this+0x4C]` = OnMouseWheel。未命中则整体转发 `DefWindowProcA`。
- **证据**: `[ASM-VERIFIED]` 3 张跳转表已逐项解码（见上文 §1.1 全表），25 个 case 与 `WM_*` 语义、与 `VTABLES.md` 槽位名**双重重合**。
- **调用者**: `0x620E13E0` (`CAppFrame::WndProc`) —— 该函数 33 B，做 `this = [0x620FEE98]; call [[this]]`，即**经 vtable 槽 `[0x00]` 间接调 MsgProc**（这也解释了为何 IDA 的 callers 为空）。
- **被调者**: `0x620E1870` `0x620E1880` `0x620E1890` `0x620E18A0` `0x620E18B0` `0x620E18C0` `0x620E18D0` `0x620E18E0` `0x620E18F0` `0x620E1900` `0x620E1910` `0x620E1920` `0x620E1930` `0x620E1940` `0x620E1950` `0x620E1960` `0x620E1970` `0x620E1980` `0x620E1990` `0x620E19A0` `0x620E19B0` `0x620E19D0` `0x620E19E0` `0x620E19F0` `0x620E1A00` `0x620E1A10` `0x620E1A20`（共 27 个虚表槽）+ `USER32!GetWindowRect` / `USER32!PostQuitMessage` / `USER32!DefWindowProcA`
- **跨DLL**: 无（但被 `GA_chs.exe` 经 vtable 调用：EXE 侧 `0x4D36CC+0x00` = `0x494386` 直接 thunk 到 `IksApp!MsgProc@CD3DFrame`）
- **Rust 对照**: ⚠️ **未核实**，未读 `rt-gfx` 源码，不写猜测。
- **备注**: MsgProc **完全不读** `[this+8]`（构造函数里 `RegisterWindowMessageA("MSWHEEL_ROLLMSG")` 的返回值），
  即 IntelliMouse 那条路径是死代码，滚轮只走 `WM_MOUSEWHEEL(0x20A)`。
- **置信度**: high

### `0x620E1870` — `CAppFrame_OnApp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnApp(UINT, UINT, LPARAM)`
- **摘要**: 空壳，`ret 0xC`。WM_APP(0x8000–0xBFFF) 区间的基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404560` 覆写。
- **置信度**: high

### `0x620E1880` — `CAppFrame_OnChar`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnChar(char, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_CHAR 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧被 `0x4045A0` 覆写。
- **置信度**: high

### `0x620E1890` — `CAppFrame_OnClose`
- **大小**: 4 B　**签名**: `virtual BOOL __thiscall OnClose(void)`
- **摘要**: 基类默认 WM_CLOSE 处理，**返回 `-1`（TRUE）**。MsgProc 里只有返回 0 才跳过 DefWindowProc，故基类行为=「交回系统默认」。
- **证据**: `[ASM-VERIFIED]` `83 c8 ff c3` = `or eax,-1; ret`。EXE 侧被 `0x4045D0` 覆写。
- **置信度**: high

### `0x620E18A0` — `CAppFrame_OnCommand`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnCommand(UINT, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_COMMAND 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧被 `0x404600` 覆写。
- **置信度**: high

### `0x620E18B0` — `CAppFrame_OnCreate`
- **大小**: 5 B　**签名**: `virtual BOOL __thiscall OnCreate(HWND, tagCREATESTRUCTA *)`
- **摘要**: 基类默认 WM_CREATE 处理，**返回 0（FALSE）**=「继续创建窗口」。除了返回 0 不做任何事。
- **证据**: `[ASM-VERIFIED]` `33 c0 c2 08 00` = `xor eax,eax; ret 8`。
- **备注**: EXE 侧**未覆写**，仍 thunk 回此空壳 —— 说明游戏真的不通过 WM_CREATE 做初始化。
- **置信度**: high

### `0x620E18C0` — `CAppFrame_OnDestroy`
- **大小**: 1 B　**签名**: `virtual void __thiscall OnDestroy(void)`
- **摘要**: 空壳，单字节 `ret`。WM_DESTROY 基类默认处理，什么都不做（`PostQuitMessage` 由 MsgProc 在 `case 0x02` 自己调）。
- **证据**: `[ASM-VERIFIED]` `c3`。EXE 侧被 `0x404660` 覆写。
- **置信度**: high

### `0x620E18D0` — `CAppFrame_OnDisplayChange`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnDisplayChange(UINT, UINT, UINT)`
- **摘要**: 空壳，`ret 0xC`。WM_DISPLAYCHANGE 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧**未覆写**（thunk 回）。
- **置信度**: high

### `0x620E18E0` — `CAppFrame_OnDropFiles`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnDropFiles(UINT)`
- **摘要**: 空壳，`ret 0x4`。WM_DROPFILES 基类默认处理，什么都不做（**不接受文件拖放**）。
- **证据**: `[ASM-VERIFIED]` `c2 04 00`。EXE 侧**未覆写**（thunk 回）。
- **置信度**: high

### `0x620E18F0` — `CAppFrame_OnEndSession`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnEndSession(BOOL)`
- **摘要**: 空壳，`ret 0x4`。WM_ENDSESSION 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 04 00`。EXE 侧被 `0x404690` 覆写。
- **置信度**: high

### `0x620E1900` — `CAppFrame_OnKeyDown`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnKeyDown(int, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_KEYDOWN 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧被 `0x4046C0` 覆写。
- **置信度**: high

### `0x620E1910` — `CAppFrame_OnKeyUp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnKeyUp(int, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_KEYUP 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧被 `0x404710` 覆写。
- **置信度**: high

### `0x620E1920` — `CAppFrame_OnLButtonDblClk`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnLButtonDblClk(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_LBUTTONDBLCLK 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404740` 覆写。
- **置信度**: high

### `0x620E1930` — `CAppFrame_OnLButtonDown`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnLButtonDown(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_LBUTTONDOWN 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404780` 覆写，且该覆写内部 import `Iks2DGrp!OnLButtonDown@CGMan`。
- **置信度**: high

### `0x620E1940` — `CAppFrame_OnLButtonUp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnLButtonUp(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_LBUTTONUP 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x4047D0` 覆写（同样转发 `CGMan!OnLButtonUp`）。
- **置信度**: high

### `0x620E1950` — `CAppFrame_OnMButtonUp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnMButtonUp(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_MBUTTONUP 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x4048A0` 覆写（转发到 sink vtable `+0x48`）。
- **置信度**: high

### `0x620E1960` — `CAppFrame_OnMButtonDblClk`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnMButtonDblClk(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_MBUTTONDBLCLK 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404820` 覆写。
- **置信度**: high

### `0x620E1970` — `CAppFrame_OnMButtonDown`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnMButtonDown(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_MBUTTONDOWN 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404860` 覆写（转发到 sink vtable `+0x50`）。
- **置信度**: high

### `0x620E1980` — `CAppFrame_OnMouseWheel`
- **大小**: 3 B
- **签名**: `virtual void __thiscall CAppFrame::OnMouseWheel(UINT nFlags, short zDelta, tagPOINT pt)`
- **摘要**: **空壳，`ret 0x10`（16 字节参数）。基类滚轮处理，什么都不做。派生类必须覆写才有滚轮。**
- **证据**: `[ASM-VERIFIED]` 字节 `c2 10 00` = `ret 0x10`，函数体无任何指令。参数长度 16 B 与符号 `MAEXIFUtagPOINT@@`（UINT+short+POINT）及 MsgProc 的 4 次 push 完全一致。
- **被调者**: 无
- **跨DLL**: 无
- **覆写者**: `GA_chs.exe` 中派生类虚表 `0x4D36C0` 下标 22 → **`0x4048E0`**（唯一覆写；`IksApp.dll` 内无其它引用）
- **备注**: **Bug #1 的根因所在**。此函数在 IksApp.dll 里被引用的位置只有两处：
  ① `off_620F7294[0x4C]`（本虚表）；② `off_620F7398[0x4C]`（`CD3DFrame` 虚表，同址）。
  MsgProc 的 `case 0x20A` 是唯一调用点。
- **置信度**: high

### `0x620E1990` — `CAppFrame_OnMouseMove`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnMouseMove(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_MOUSEMOVE 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404920` 覆写（转发 sink `+0x58` + `CGMan!OnMouseMove`）。
- **置信度**: high

### `0x620E19A0` — `CAppFrame_OnPaint`
- **大小**: 1 B　**签名**: `virtual void __thiscall OnPaint(void)`
- **摘要**: 空壳，单字节 `ret`。WM_PAINT 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c3`。EXE 侧**未覆写**（thunk 回 `0x49436E`→此函数）。
- **备注**: 全游戏 `OnPaint` 始终是 no-op；绘制不在 WM_PAINT 路径（应在 `CD3DFrame::Run` 的渲染循环里）。
- **置信度**: high

### `0x620E19B0` — `CAppFrame_OnQueryEndSession`
- **大小**: 6 B　**签名**: `virtual BOOL __thiscall OnQueryEndSession(void)`
- **摘要**: 基类默认 WM_QUERYENDSESSION 处理，**返回 1（TRUE）**=「允许系统关机/注销」。
- **证据**: `[ASM-VERIFIED]` `b8 01 00 00 00 c3` = `mov eax,1; ret`。EXE 侧**未覆写**。
- **置信度**: high

### `0x620E19C0` — `CAppFrame_OnQueryOpen`
- **大小**: 6 B　**签名**: `virtual BOOL __thiscall OnQueryOpen(void)`
- **摘要**: 基类默认 WM_QUERYOPEN 处理，**返回 1（TRUE）**=「允许从最小化还原」。
- **证据**: `[ASM-VERIFIED]` `b8 01 00 00 00 c3`。EXE 侧**未覆写**。
- **置信度**: high

### `0x620E19D0` — `CAppFrame_OnRButtonDblClk`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnRButtonDblClk(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_RBUTTONDBLCLK 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404980` 覆写。
- **置信度**: high

### `0x620E19E0` — `CAppFrame_OnRButtonDown`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnRButtonDown(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_RBUTTONDOWN 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x4049C0` 覆写。
- **置信度**: high

### `0x620E19F0` — `CAppFrame_OnRButtonUp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnRButtonUp(UINT, tagPOINT)`
- **摘要**: 空壳，`ret 0xC`。WM_RBUTTONUP 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404A10` 覆写。
- **置信度**: high

### `0x620E1A00` — `CAppFrame_OnSysKeyDown`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnSysKeyDown(int, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_SYSKEYDOWN 基类默认处理，什么都不做（Alt 组合键不拦截）。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧**未覆写**（thunk 回 `0x49435C`）。
- **置信度**: high

### `0x620E1A10` — `CAppFrame_OnSysKeyUp`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnSysKeyUp(int, LPARAM)`
- **摘要**: 空壳，`ret 0x8`。WM_SYSKEYUP 基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 08 00`。EXE 侧**未覆写**（thunk 回 `0x494356`）。
- **置信度**: high

### `0x620E1A20` — `CAppFrame_OnUser`
- **大小**: 3 B　**签名**: `virtual void __thiscall OnUser(UINT, UINT, LPARAM)`
- **摘要**: 空壳，`ret 0xC`。WM_USER(0x400–0x7FFF) 区间的基类默认处理，什么都不做。
- **证据**: `[ASM-VERIFIED]` `c2 0c 00`。EXE 侧被 `0x404A50` 覆写。
- **置信度**: high

### `0x620E1A70` — `CAppFrame_PostClose`
- **大小**: 20 B
- **签名**: `virtual void __thiscall CAppFrame::PostClose(void) const`
- **摘要**: 向主窗口 `PostMessage(HWND, WM_CLOSE=0x10, 0, 0)`，异步投递关闭请求（不直接销毁窗口）。
- **证据**: `[ASM-VERIFIED]` `mov eax,[ecx+0x110]` → `push 0; push 0; push 0x10; push eax; call USER32!PostMessageA`。
- **跨DLL**: 无（`CD3DFrame::PostClose` 覆写为 `0x620E4510`，38 B）
- **置信度**: high

---

## 批次小结

### 本批发现的关键线索

1. **`case 0x20A → call [this+0x4C] → 0x620E1980` 已用机器码 100% 确认**，
   且整张 25-case 分派表全部解出（3 张跳转表 + 索引字节表）。
   每个 case 的 `WM_*` 语义与 `VTABLES.md` 槽位名**双重重合**，无一例外 —— 分派表无歧义。

2. **Bug #1（鼠标滚轮）的真正结论**：
   - `CAppFrame::OnMouseWheel`（`0x620E1980`）确为 3 字节 `ret 0x10` 空壳；
   - 但滚轮**并未丢失** —— `GA_chs.exe` 的派生主框架类（虚表 `0x4D36C0`，vptr `0x4D36CC`）
     把槽 `[0x4C]` 覆写为 **`0x4048E0`**，该函数把事件转发给内部 sink 的 vtable 槽 `+0x54`；
   - **因此滚轮逻辑不在 IksApp.dll 内**。移植若只对齐 IksApp 就会丢滚轮，
     必须同时移植 `0x4048E0` 这条转发链（及其 `[+0x344]&1` 门控、`[+0x314]`/`[+0x310]` 两级解引用）。

3. **EXP 表映射已证明**：`CAppFrame` 表下标 k ↔ EXE 表下标 k+3
   （EXE 表前 3 槽属另一基类子对象；`0x4D36CC` 起 43 槽 = `CD3DFrame`）。
   8 个独立锚点全部命中。此映射使「哪些槽被覆写」变成可判定问题。

4. **EXE 覆写全景**：20 个槽被真实实现替换，8 个仍 thunk 回 IksApp 空壳
   （`OnCreate` / `OnDisplayChange` / `OnDropFiles` / `OnPaint` / `OnQueryEndSession` /
   `OnQueryOpen` / `OnSysKeyDown` / `OnSysKeyUp`）。
   **`OnPaint` 全游戏为 no-op**，说明绘制不走 WM_PAINT。

5. **返回值必须保留**：`OnCreate` 返回 0、`OnClose` 返回 -1、
   `OnQueryEndSession`/`OnQueryOpen` 返回 1。移植时若统一写成 `void` 空函数会改变
   DefWindowProc 的接续行为。

6. **IntelliMouse 路径是死代码**：构造函数注册了 `MSWHEEL_ROLLMSG`（存 `[this+8]`），
   但 MsgProc 从不读 `[this+8]`，且 `CheckWheelMessage`（`0x620E1A90`）也是 `ret 4` 空壳。
   滚轮**只**走 `WM_MOUSEWHEEL`。

### 需要主程跟进的事项

1. **`0x4048E0` 的 sink 类未定名**：链为
   `[frame+0x310] → [+0x00] → [+0x18] → vtable[+0x54]`。
   我**没有**能确认该 sink 的类名（`Iks2DGrp` 里无 `OnMouseWheel` 符号，
   相邻的 `OnMouseMove` 槽 `+0x58` 由 `Iks2DGrp!OnMouseMove@CGMan` 静态函数处理，
   但 `CGMan` 没有滚轮方法，故 sink 不是 `CGMan`）。**需要更多上下文才能定名，我不做猜测。**
2. **`0x4D36C0` 表前 3 槽（`0x40FAE0`/`0x4942F0`/`0x403C30`）属于哪个基类**未查。
   （`0x4942F0` 被 IDA 标为 `?SetLastError@CGMan@@MAEXK@Z`，与「OnApp」位置冲突，疑为 IDA 误合并，需复核。）
3. **`0x4048E0`/`0x404920` 的 `[this+0x344]` 标志位、`[this+0x310]`/`[this+0x314]` 字段语义**未查，
   属于 EXE 主框架类布局，建议单独开一批。
4. 本批 `MCP 调用 0 次`。若需 IDA 交叉确认（尤其伪 C 与机器码比对），额度仍在。

### 建议下一批

- 建议优先开 **`GA_chs.exe` 主框架类布局批**：`0x4048E0` / `0x404920` / `0x404A50` /
  `0x405050` 等 hot 覆写块 + `[+0x310]`/`[+0x314]`/`[+0x344]` 字段，直接为 Bug #1 收口。
- 其次开 **`CD3DFrame`（`off_620F7398` 43 槽 / `0x620E49E0` MsgProc 1804 B）批**：
  它有独立的分派表，且是 `CAppFrame` 的派生类，可与本批 §3 的映射互验。
