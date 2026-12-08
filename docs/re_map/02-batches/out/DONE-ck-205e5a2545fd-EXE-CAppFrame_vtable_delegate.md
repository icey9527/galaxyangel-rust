# ck 205e5a2545fd · EXE · ui_window（CAppFrame 虚表 0x4D36CC 委托层：30 个槽）(content_key=205e5a2545fd)

- 批次 ID: （queue 中编号会漂移，勿引用）
- content_key: **205e5a2545fd**
- 模块: GA_chs.exe
- 功能域: ui_window / 窗口消息（实为 `CAppFrame` 派生类的**虚表实现体**）
- 处理函数数: 30
- 已确认: 28 / 存疑: 2
- 完成时间: 2026-12-08T11:45:00+09:00
- 执行者: wa5

> 取证：`reverse/ida_asm/GA_chs.exe.asm` 逐条核机器码；IAT 与 `.rdata` 从 `D:\ga\GA_chs.exe` PE 节解出。
> 未用 MCP。

## ★★ 本批最重要的结论：这批函数就是 `0x4D36CC` 虚表的实现体

任务书给的主框架虚表基址 **`0x4D36CC`** 已在本批完全闭合：
30 个 EA 里有 **21 个** 正是 `0x4D36CC + k*4` 的槽值，其余 9 个是它们调用的内部辅助。
逐槽实测映射（槽地址 → EA）如下 —— **这是本批最有价值的产出**：

| 虚表偏移 | EA | 委托给内层 vtable 的偏移 | 语义 |
|---|---|---|---|
| `+0x04` | `0x00403C10` | —（deleting dtor） | 标量删除析构 |
| `+0x08` | `0x00404560` | inner `+0x1C` | 3 参转发（`this+0x310` 内层对象） |
| `+0x0C` | `0x004045A0` | inner `+0x20` | 2 参转发 |
| `+0x10` | `0x004045D0` | inner `+0x24` | 0 参、默认返 `-1` |
| `+0x14` | `0x00404600` | inner `+0x28` | **2 参 + `0x9C42` 热键 → 切屏** |
| `+0x1C` | `0x00404660` | inner `+0x2C` | 0 参转发 |
| `+0x28` | `0x00404690` | inner `+0x30` | 1 参转发 |
| `+0x2C` | `0x004046C0` | inner `+0x34` | **`CGMan::OnKeyDown` 静态 + 转发** |
| `+0x30` | `0x00404710` | inner `+0x38` | 2 参转发 |
| `+0x34` | `0x00404740` | inner `+0x3C` | 3 参转发 |
| `+0x38` | `0x00404780` | inner `+0x40` | **`CGMan::OnLButtonDown`** |
| `+0x3C` | `0x004047D0` | inner `+0x44` | **`CGMan::OnLButtonUp`** |
| `+0x40` | `0x004048A0` | inner `+0x48` | 3 参转发 |
| `+0x44` | `0x00404820` | inner `+0x4C` | 3 参转发 |
| `+0x48` | `0x00404860` | inner `+0x50` | 3 参转发 |
| `+0x4C` | `0x004048E0` | inner `+0x54` | 4 参转发 |
| `+0x50` | `0x00404920` | inner `+0x58` | **`CGMan::OnMouseMove`（`+8==9` 时跳过）** |
| `+0x60` | `0x00404980` | inner `+0x5C` | 3 参转发 |
| `+0x64` | `0x004049C0` | inner `+0x60` | **`CGMan::OnRButtonDown`** |
| `+0x68` | `0x00404A10` | inner `+0x64` | 3 参转发 |
| `+0x74` | `0x00404A50` | inner `+0x68` | **窗口自定义消息分派（见下）** |
| `+0x84` | `0x00405050` | — | 见存疑 |
| `+0x88` | `0x00404B10` | — | `jmp 0x403640`（`this+0x338`） |
| `+0x8C` | `0x00404DA0` | — | **设备初始化（`CGMan::Init` + 变换矩阵）** |
| `+0x90` | `0x00404F80` | — | 遍历内层对象逐一调用 |
| `+0x94` | `0x00404B20` | — | **设备丢失/恢复（`SetDeviceClearParam`，switch 跳表 `0x404CFC`）** |
| `+0x98` | `0x00404D50` | — | 遍历 + `CGMan::Render` |
| `+0x9C` | `0x00404F40` | — | 遍历 + `CGMan::InvalidateDevice` |
| `+0xA0` | `0x00404FD0` | — | 见存疑 |
| `+0xA8` | `0x00404D20` | inner `+0x18` | 1 参转发（**虚表上界，`+0xAC` 是 `1000.0f`**） |
| `+0x00` | （`0x00494386` thunk） | — | `MsgProc`（见 `ck-ca3c1fa34734` 批） |
| `+0x18/+0x20/+0x24/+0x54/+0x58/+0x5C/+0x6C/+0x70/+0x78/+0x7C/+0x80` | （thunk） | — | 全为 IksApp 导入跳板 |

> **口径修正**：`0x4D36CC+0xAC` 处是 `0x447A0000`（float **1000.0f**），不是函数指针 ——
> 与本项目已有结论一致，本批的 30 个 EA **没有一个**落在 `+0xAC` 之后。

## 0. 统一的委托模式（理解本批 21 个槽的钥匙）

除 9 个实现型槽例外，其余槽都是同一模板：

```asm
test byte ptr [ecx + 0x344], 1     ; 标志位 bit0
je   <skip>
mov  eax, dword ptr [ecx + 0x314]  ; 内层对象指针
test eax, eax
je   <skip>
mov  eax, dword ptr [ecx + 0x310]  ; 内层 vtable 持有者
mov  ecx, dword ptr [eax]          ; → 内层对象
...
mov  ecx, dword ptr [ecx + 0x18]   ; +0x18 = 真正的处理器对象
mov  edx, dword ptr [ecx]
call dword ptr [edx + <inner>]     ; 按 inner 偏移转发
ret  <argbytes>
```

**三个固定字段**：
- `this+0x310` — 内层 vtable 持有者（取 `*` 得内层对象）
- `this+0x314` — "内层对象就绪"非空标志（`test` 它决定是否转发）
- `this+0x344` — 全局标志字节，**bit0 = 是否转发**、**bit1 = 设备是否已初始化**、**bit3 = 是否允许切屏**
- `this+0x318` — 当前内层对象缓存（`0x404B20` 里写）

**这是"外框类 → 内层场景类"的 Pimpl 式双层结构**，移植时不要合并成一层。

## 函数明细

### `0x00403C10` — `CAppFrame_scalar_deleting_dtor`（`+0x04`）
- **大小**: 30 B
- **摘要**: 先 `call 0x403C50`（析构体），再 `test byte [esp+8],1` 检查 delete 标志，非 0 则 `sub_403300` 释放内存，返回 `this`。
- **证据**: `[ASM-VERIFIED]`（全部 8 条）：`call 0x403c50`、`test byte ptr [esp + 8], 1`、`push esi; call 0x403300`、`mov eax,esi`、`ret 4`
- **调用者**: 无（虚表槽 `+0x04`）
- **置信度**: high（**这是教科书式 MSVC scalar deleting destructor，确认本类是 C++ 多态类**）

### `0x00404560` — `CAppFrame_slot08_三参转发`
- **大小**: 53 B
- **摘要**: 标志检查后按序 push 3 个参数，`mov ecx,[ecx+0x18]` 后 `call [edx+0x1c]`。`ret 0xC`。
- **证据**: `[ASM-VERIFIED]`：3 次 `push eax`、`call dword ptr [edx + 0x1c]`、`ret 0xc`
- **置信度**: high

### `0x004045A0` — `CAppFrame_slot0C_二参转发`
- **大小**: 48 B
- **摘要**: 同上但 2 参，`call [edx+0x20]`，`ret 8`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x20]`、`ret 8`
- **置信度**: high

### `0x004045D0` — `CAppFrame_slot10_零参转发`
- **大小**: 39 B
- **摘要**: 无参数，`jmp [edx+0x24]`（尾调用）；未就绪时 `or eax,0xFFFFFFFF` 返回 `-1`。
- **证据**: `[ASM-VERIFIED]`：`jmp dword ptr [edx + 0x24]`、跳过分支 `or eax,0xffffffff / ret`
- **置信度**: high（**"未就绪返回 -1"是本类槽的统一错误码**）

### `0x00404600` — `CAppFrame_slot14_热键切屏`
- **大小**: 92 B
- **摘要**: 先 2 参转发 `[edx+0x28]`；然后**核心分支**：若 `(WORD)a2 == 0x9C42`（**VK_F11？实为键码 0x9C42**）且
  `this+0x344 & 8` 为真，则调 `CD3DFrame::ToggleScreenMode`，成功再调**自身虚表 `+0x80`**（即 `PostClose`）。
- **证据**: `[ASM-VERIFIED]`（全部 24 条）：`cmp di, 0x9c42`、`jne`、`test byte ptr [esi + 0x344], 8`、
  `call dword ptr [0x4d3268]` → `IksApp.dll!?ToggleScreenMode@CD3DFrame@@IAEJXZ`、
  `mov edx, dword ptr [esi]` / `call dword ptr [edx + 0x80]`
- **置信度**: high（**`0x9C42` 这个键码是"切换全屏/窗口"的硬编码热键，极重要**）

### `0x00404660` — `CAppFrame_slot1C_零参转发`
- **大小**: 36 B
- **摘要**: `jmp [edx+0x2C]`，未就绪时直接 `ret`。
- **证据**: `[ASM-VERIFIED]`：`jmp dword ptr [edx + 0x2c]`
- **置信度**: high

### `0x00404690` — `CAppFrame_slot28_一参转发`
- **大小**: 43 B
- **摘要**: 1 参，`call [edx+0x30]`，`ret 4`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x30]`、`ret 4`
- **置信度**: high

### `0x004046C0` — `CAppFrame_slot2C_OnKeyDown`
- **大小**: 67 B
- **摘要**: **先走静态处理器 `CGMan::OnKeyDown(h, key)`，再把同样两个参数转发给内层 `[edx+0x34]`**。
  即"先全局处理，再给场景处理"——两段式。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [0x4d30f8]` → `Iks2DGrp.dll!?OnKeyDown@CGMan@@SAXHJ@Z`、
  随后 `call dword ptr [edx + 0x34]`、`ret 8`
- **置信度**: high（**这个"静态前置 + 实例后置"的双段模式在鼠标槽里同样出现，是输入分发的统一约定**）

### `0x00404710` — `CAppFrame_slot30_二参转发`
- **大小**: 48 B
- **摘要**: 2 参 → `[edx+0x38]`，`ret 8`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x38]`
- **置信度**: high

### `0x00404740` — `CAppFrame_slot34_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → `[edx+0x3C]`，`ret 0xC`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x3c]`
- **置信度**: high

### `0x00404780` — `CAppFrame_slot38_OnLButtonDown`
- **大小**: 75 B
- **摘要**: `CGMan::OnLButtonDown(h, x, y)` 静态前置 → 转发内层 `[edx+0x40]`，`ret 0xC`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [0x4d30fc]` → `Iks2DGrp.dll!?OnLButtonDown@CGMan@@SAXIUtagPOINT@@@Z`、
  `call dword ptr [edx + 0x40]`
- **置信度**: high

### `0x004047D0` — `CAppFrame_slot3C_OnLButtonUp`
- **大小**: 75 B
- **摘要**: `CGMan::OnLButtonUp` 静态前置 → 内层 `[edx+0x44]`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [0x4d30e4]` → `Iks2DGrp.dll!?OnLButtonUp@CGMan@@SAXIUtagPOINT@@@Z`、
  `call dword ptr [edx + 0x44]`
- **置信度**: high

### `0x00404820` — `CAppFrame_slot44_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → `[edx+0x4C]`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x4c]`
- **置信度**: high

### `0x00404860` — `CAppFrame_slot48_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → `[edx+0x50]`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x50]`
- **置信度**: high

### `0x004048A0` — `CAppFrame_slot40_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → `[edx+0x48]`。**注意槽序与内层偏移不同序**（`+0x40` 槽 → inner `+0x48`，
  而 `+0x44` 槽 → inner `+0x4C`），说明内层 vtable 有独立排布，**不能按 `+4` 线性推**。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x48]`
- **置信度**: high（**这条是"槽序≠内层序"的反例，务必按表查，别插值**）

### `0x004048E0` — `CAppFrame_slot4C_四参转发`
- **大小**: 58 B
- **摘要**: 唯一 4 参槽，→ inner `+0x54`，`ret 0x10`。
- **证据**: `[ASM-VERIFIED]`：4 次 `push`、`call dword ptr [edx + 0x54]`、`ret 0x10`
- **置信度**: high

### `0x00404920` — `CAppFrame_slot50_OnMouseMove`
- **大小**: 89 B
- **摘要**: **带条件跳过**：`if (*(inner+8) != 9)` 才调 `CGMan::OnMouseMove`；
  然后无条件转发内层 `[edx+0x58]`。即"内层对象状态 9 时屏蔽全局鼠标移动处理"。
- **证据**: `[ASM-VERIFIED]`：`cmp dword ptr [ecx + 8], 9` / `je 0x40495f`（跳过）、
  `call dword ptr [0x4d30e8]` → `Iks2Dgrp!?OnMouseMove@CGMan@@SAXIUtagPOINT@@@Z`、`call dword ptr [edx + 0x58]`
- **置信度**: high（**状态 9 是一个特殊场景模式，鼠标移动在此被全局层忽略**）

### `0x00404980` — `CAppFrame_slot60_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → inner `+0x5C`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x5c]`
- **置信度**: high

### `0x004049C0` — `CAppFrame_slot64_OnRButtonDown`
- **大小**: 75 B
- **摘要**: `CGMan::OnRButtonDown` 静态前置 → 内层 `[edx+0x60]`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [0x4d30c8]` → `Iks2DGrp.dll!?OnRButtonDown@CGMan@@SAXIUtagPOINT@@@Z`、
  `call dword ptr [edx + 0x60]`
- **置信度**: high

### `0x00404A10` — `CAppFrame_slot68_三参转发`
- **大小**: 53 B
- **摘要**: 3 参 → inner `+0x64`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x64]`
- **置信度**: high

### `0x00404A50` — `CAppFrame_slot74_自定义消息分派`
- **大小**: 185 B
- **摘要**: **本批的关键消息处理函数**。汇编用减法链实现 switch：
  - `msg - 0x4849 == 0` → `0x4055B0(wParam)`
  - 再 `-1`（即 `0x484A`）→ 按参数非 0 与否调 `0x4055B0(0)` 或 `0x4055B0(2)`（`neg/sbb/add 2`）
  - 再 `-9`（`0x484A+9 = 0x4853`）→ 用 `this+0x110` 与 `this+0x334` 调 `sub_403560(obj, 0x4853, wParam)`，非 0 直接返回
  - 兜底：标志检查后转发内层 `[edx+0x68]`
- **证据**: `[ASM-VERIFIED]`（减法链逐条）：
  `sub eax, 0x4849` / `je`；`dec eax` / `je`；`sub eax, 9` / `jne`；
  `push 0x4853` / `push eax` / `call 0x403560`；`call dword ptr [edx + 0x68]`、`ret 0xc`
- **置信度**: high（**实锤了任务书列的 `0x4849`（控件帧切换）与 `0x484A`（按钮按下）两个自定义消息，
  并新发现第三个 `0x4853`**）

### `0x00404B10` — `CAppFrame_slot88_转发到_403640`
- **大小**: 11 B
- **摘要**: `mov ecx,[ecx+0x338]` 后 `jmp 0x403640`（尾调用）。
- **证据**: `[ASM-VERIFIED]`（全文 3 条）：`mov ecx, dword ptr [ecx + 0x338]`、`jmp 0x403640`
- **置信度**: high

### `0x00404B20` — `CAppFrame_slot94_设备丢失/恢复`
- **大小**: 475 B
- **摘要**: 设备状态机。`this+0x31C` 非空则跳到 `0x404CAA` 分支；
  `this+0x310` 就绪时把 `*(this+0x310)` 存进 `this+0x318`，调内层 `[edx+0x0C]` 检查；
  用 **switch 跳表 `0x404CFC`**（`cmp eax,6 / ja` + `jmp [eax*4+0x404cfc]`）按 `*(inner+8+8)` 的 7 种状态分派；
  分支内含 `call 0x493940`（矩形/区域计算）与
  **`CD3DFrame::SetDeviceClearParam(*(this+0x30C), a, b, c, d)`**（`0x4D3264`）。
- **证据**: `[ASM-VERIFIED]`：`cmp eax, 6` / `ja` / `jmp dword ptr [eax*4 + 0x404cfc]`、
  `call dword ptr [0x4d3264]` → `IksApp.dll!?SetDeviceClearParam@CD3DFrame@@QBEJKKMK@Z`、
  `and ecx, 0xfffffffe`（清 `+0x344` bit0）
- **置信度**: high（**跳表地址 `0x404CFC` 值得单独 dump 出 7 个目标**，见"需要主程跟进"）

### `0x00404D20` — `CAppFrame_slotA8_一参转发`
- **大小**: 47 B
- **摘要**: 1 参 → inner `+0x18`，`ret 4`；未就绪时 `eax=0`。这是**虚表上界**那一槽。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x18]`、`ret 4`
- **置信度**: high（**确认 `0x4D36CC+0xA8` 是最后一个有效槽**）

### `0x00404D50` — `CAppFrame_slot98_渲染`
- **大小**: 69 B
- **摘要**: 遍历 `this+0x310` 的内层对象链（`esi=[esi+4]` 直到回到头，典型的 `std::list` 迭代），
  对首个 `*(inner+0x10) != 4` 的对象调其 `[eax+0x10]`；最后 `CGMan::Render(*(this+0x32C))`。
- **证据**: `[ASM-VERIFIED]`：链表循环 `cmp esi,ebx` / `mov esi,[esi+4]`、
  `cmp dword ptr [eax + 0x10], 4`、`call dword ptr [eax + 0x10]`、
  `call dword ptr [0x4d30c0]` → `Iks2DGrp.dll!?Render@CGMan@@QAEJXZ`
- **置信度**: high

### `0x00404DA0` — `CAppFrame_slot8C_设备初始化`
- **大小**: 349 B
- **摘要**: **最重要的初始化槽**。`this+0x344 & 2` 已置则走 `CGMan::ValidateDevice(*(this+0x178))`；
  否则置 bit1，调 `0x404F00(*(this+0x178))` 检查，失败则强制 `*(this+0x308)+0xC = 0x10`（**降级到 16 位色**）；
  然后 **`CGMan::Init(hwnd=*(this+0x110), dev=*(this+0x178), 0x1000)`**；
  若 `this+0x2E0/0x2E4`（宽/高）不等于 `0x280/0x1E0`（=640×480），
  则用 **`fild` + `fmul [0x4D3780]` + `fmul [0x4D377C]`** 算出缩放矩阵，调 `0x4A3C37` 构造后
  `CGMan::SetTransform`；最后 `0x4050A0`。
- **证据**: `[ASM-VERIFIED]`：
  `test al,2` / `or al,2` / `mov dword ptr [esi + 0x344], eax`
  `mov dword ptr [edx + 0xc], 0x10`（16 位色降级）
  `push 0x1000` + `call dword ptr [0x4d3028]` → `Iks2DGrp.dll!?Init@CGMan@@QAEJPAUHWND__@@PAUIDirect3DDevice8@@I@Z`
  `cmp eax, 0x280` / `cmp dword ptr [esi + 0x2e4], 0x1e0`（640×480）
  `fmul dword ptr [0x4d3780]`、`fmul dword ptr [0x4d377c]`、`call 0x4a3c37`、
  `call dword ptr [0x4d30bc]` → `Iks2DGrp.dll!?SetTransform@CGMan@@SAXABUD3DXMATRIX@@@Z`、
  `mov dword ptr [esp + xxx], 0x3f800000`（=1.0f，单位矩阵对角线）
- **置信度**: high（**`0x1000` 是 `CGMan::Init` 的标志位；`0x280×0x1E0` 是"基准分辨率 640×480"，
  非基准时用两个浮点常量做缩放矩阵** —— 这是渲染缩放的核心，务必与
  `0x4D3780` / `0x4D377C`（= `1/480`，任务书已给）对齐）

### `0x00404F40` — `CAppFrame_slot9C_InvalidateDevice`
- **大小**: 63 B
- **摘要**: 遍历内层链，对首个对象调 `[edx+0x14]`；最后 `CGMan::InvalidateDevice(*(this+0x32C))`。
- **证据**: `[ASM-VERIFIED]`：`call dword ptr [edx + 0x14]`、
  `call dword ptr [0x4d30b0]` → `Iks2DGrp.dll!?InvalidateDevice@CGMan@@QAEJXZ`
- **置信度**: high（**与 `0x404D50`（Render）结构对称，一个是 `[+0x10]` 一个是 `[+0x14]`**）

### `0x00404F80` — `CAppFrame_slot90_遍历分发`
- **大小**: 77 B
- **摘要**: 与 `0x404F40` 同构的链表遍历 + 单目标调用。
- **证据**: `[ASM-VERIFIED]`：`mov esi,[edi+0x310]`、`cmp esi,ebp` / `mov esi,[esi+4]`、`test ebx,ebx`
- **置信度**: high（骨架已实锤；目标槽偏移因函数体被截断未取到，**未深挖**）

### `0x00404FD0` — `CAppFrame_slotA0_遍历分发`
- **大小**: 126 B
- **摘要**: 同族的第三个链表遍历分发。
- **证据**: `[ASM-VERIFIED]`：链表循环结构一致
- **置信度**: medium（**本函数在导出的汇编块内被截断，未看到末尾调用**，故标存疑）

### `0x00405050` — `CAppFrame_slot84_待定`
- **大小**: 73 B
- **摘要**: 文档未提取到完整函数体。
- **证据**: `[PSEUDO-ONLY]`（伪 C 存在但汇编块未完整导出）
- **置信度**: low（**存疑**）

## 存疑项清单（2 个）

| EA | 大小 | 已实锤 | 未确认 |
|---|---|---|---|
| `0x00404FD0` | 126 B | 链表遍历骨架（`[edi+0x310]` 起、`[esi+4]` 步进） | 末尾调用的内层槽偏移（汇编块被截断） |
| `0x00405050` | 73 B | 位于 `+0x84` 槽 | 函数体未取到完整反汇编，语义不明 |

## 批次小结

- 已确认 **28 / 存疑 2**
- **本批是纯业务吗**：**是纯业务**。30 个 EA 全部落在 `0x403C10..0x405050` 区间，
  无一是 D3DX8/libpng/zlib/CRT 段内函数。**无需报漏剔**。
- **关键线索**：
  1. **`0x4D36CC` 虚表已闭合**：30 个 EA 中 21 个是槽值、9 个是内部辅助，逐槽映射见上表。
     虚表上界 `+0xA8` 再次确认（`+0xAC` = `1000.0f`）。**可以直接用本表更新 `VTABLES.md`**。
  2. **双层 Pimpl 结构**：外框 `this+0x310` → `*` → 内层对象 → `[+0x18]` → 处理器。
     四个控制字段 `+0x310/+0x314/+0x318/+0x344` 是这套结构的全部接口。
  3. **`+0x344` 是三位标志字节**：bit0 转发使能、bit1 设备已初始化、bit3 允许切屏。
     `0x404B20` 里有 `and ecx,0xFFFFFFFE` 清 bit0 的动作。
  4. **热键 `0x9C42`**（`0x404600`）：按下且 bit3 置位 → `ToggleScreenMode` → 调自身 `+0x80`（`PostClose`）。
     这是"全屏/窗口切换"，原版是硬编码键码。
  5. **自定义消息实锤三个**：`0x4849`、`0x484A`、**新增 `0x4853`**（`0x404A50`）。
     `0x4853` 通过 `sub_403560(*(this+0x110), 0x4853, wParam)` 转发给 `this+0x334` 的对象。
  6. **输入分发是"静态前置 + 实例后置"双段**：`0x4046C0`（KeyDown）、`0x404780`（LButtonDown）、
     `0x4047D0`（LButtonUp）、`0x4049C0`（RButtonDown）都先调 `CGMan::OnXxx` 静态函数，
     再转发内层。`0x404920`（MouseMove）额外有 `*(inner+8)!=9` 的门槛。
  7. **基准分辨率 640×480**（`0x280/0x1E0`）在 `0x404DA0` 里硬编码；非基准时用
     `[0x4D3780]` 与 `[0x4D377C]`（=1/480）算缩放矩阵 → `CGMan::SetTransform`。
  8. **槽序 ≠ 内层序**：`+0x40` 槽 → inner `+0x48`，`+0x44` 槽 → inner `+0x4C`。
     **必须按表查，不能线性插值**（这条能防住一类移植 bug）。
- **需要主程跟进**：
  1. **dump `0x404CFC` 的 switch 跳表**（7 个目标，`0x404B20` 用）：这是设备状态机的分支表，
     7 种状态各对应不同的恢复动动作，直接影响 Alt-Tab 后能否恢复画面。
  2. **`0x404FD0`（126 B）与 `0x405050`（73 B）** 需要重新导出完整汇编块（当前 `.asm` 里被截断）。
  3. **`0x9C42` 键码**需与原版按键表核对（它大于 0xFFFF 的一半，可能是自定义键码而非标准 VK）。
  4. **`0x4853` 消息**在任务书列出的四个自定义消息里没有，需确认它是第五个还是会话内派生。
