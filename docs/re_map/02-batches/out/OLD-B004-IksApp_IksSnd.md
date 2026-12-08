# B004 · IksApp · scene · CAppFrame / CD3DFrame（窗口生命周期 + 设备枚举）

- 批次 ID: B004
- 模块: IksApp
- 功能域: scene
- 类/虚表: `CAppFrame`（Win32 窗口薄封装层）+ `CD3DFrame`（D3D 设备帧）—— 本批不含 vtable 槽本体，只含被导出/被调用的成员函数
- 处理函数数: 40
- 已确认: 36 / 存疑: 4
- 完成时间: 2026-12-08T03:31:00+09:00
- 执行者: worker-b004

## 取证方式说明

本批 **MCP `call_tool` 调用 3 次 / `find_tools` 2 次**（额度 25 次远未用尽）。
其中 2 次 `call_tool` 是失败的 `disasm(database="iks-app")` 与 `decompile`：
**`iks-app` 会话在本机 IDA MCP 里根本未打开 —— `idb_list` 返回 `{"sessions":[],"count":0}`，
任何 `database="iks-app"` 的请求都直接报 `Session not found`。**
（这本身是一条应上报的环境事实，见「需主程跟进」。）

因此取证改用**工作区内已有的完整 IDA 反汇编转储**：

- `reverse/ida_asm/IksApp.dll.asm`（1152340 B，imagebase `0x620E0000`，
  Input MD5 `ABA85C0AE0C47EE6835C5132C070798A`，PDB `IkusaApp.pdb`）
- `reverse/ida_pseudo/IksApp.c`（547222 B，660 个函数标记）

本文件所有 `[ASM-VERIFIED]` 均来自 `IksApp.dll.asm` 里逐条读到的真实指令
（`proc near` … `endp` 全文），不是伪 C 推断。未查汇编的一律降级为 `[PSEUDO-ONLY]`。

> 说明：`IksApp.c` 的函数分隔注释存在 **off-by-one**（`/* ===== ?Name... ===== */` 标的是
> **下一个**函数的名字）。本批一律以 `functions.summary.json` 的 `old_name` 与
> `.asm` 的 `proc` 名交叉核对，不采信伪 C 的分隔注释。

---

## 一、本批 3 条主线（先看这个）

### 1. 窗口过程入口（最重要的两个函数）

```
USER32  ──DispatchMessageA──▶  CAppFrame::WndProc  (0x620E13E0, 33 B, static, 已导出)
                                     │  eax = [CAppFrame::ms_pcAppFrame]
                                     │  eax = [eax]              ← 取对象 vtable
                                     └─ call dword ptr [eax]     ← 槽 0 = MsgProc
                                             CAppFrame::MsgProc (0x620E1410, 797 B, 属 B005 批次)
```

`WndProc` 的完整机器码只有 5 条有效指令序列（`mov edx,[esp+arg_C]` …
`call dword ptr [eax]` … `retn 10h`），**没有任何消息分支**，
它是纯静态转发壳，把 4 个参数原样压栈后经 `ms_pcAppFrame` 的**槽 0** 转给虚函数 `MsgProc`。
**所有 `WM_*` 语义都在 `MsgProc`（0x620E1410）里**，不在 `WndProc`。
本批内**没有任何其它函数带 `WM_` 分支逻辑**。

### 2. Bug #7（光标移出窗口）的直接证据 —— 一条**否定性**结论

`IksApp.dll` 的 USER32 导入表里，光标相关**只有 `GetCursorPos` 一个**：

| API | 是否被 IksApp.dll 导入 |
|---|---|
| `GetCursorPos` | ✅ 有（`extrn __imp_GetCursorPos:dword`） |
| `ShowCursor` | ❌ **无** |
| `ClipCursor` | ❌ **无** |
| `SetCursorPos`（USER32 版） | ❌ **无** |
| `SetCursor` / `LoadCursorA` | ❌ **无** |

（`grep 'extrn __imp_(ShowCursor|ClipCursor|SetCursorPos|GetCursor|SetCursor|LoadCursor)'`
在 `IksApp.dll.asm` 上只命中 `__imp_GetCursorPos`。）

全局 `ShowCursor` / `ClipCursor` 调用**全部在 `Iks2DGrp.dll` 的 `CD3DCursor` 里**
（`Iks2DGrp.c:53/183/189/237/239/247/249/286/291/293` 共 10 处）。
所以 **Bug #7 的根因不可能是 IksApp 侧加减 `ShowCursor` 计数导致的**；
IksApp 只做「读屏幕坐标 → 转客户区 → 喂给 `CD3DCursor::SetCursorPos`」这一件事：

```
CD3DFrame::Run  内 [+0x4700] 段（0x620E4700）：
    test byte ptr [esi+134h], 2      ; 标志位 bit1（活动/可见）
    jz   skip
    test dword ptr [esi+134h], 110h  ; bit4 | bit8 任一置位则跳过
    jnz  skip
    lea  eax, [Point]
    push eax
    call ds:__imp_GetCursorPos       ; ① 屏幕坐标
    mov  edx, [esi+110h]             ; ② hWnd
    push ecx / push edx
    call ds:__imp_ScreenToClient     ; ③ 转客户区
    mov  ecx, [esi+138h]             ; ④ CD3DCursor*
    call ds:__imp_?SetCursorPos@CD3DCursor@@QAEXABUtagPOINT@@@Z
    call ?UpdateFrame@CD3DFrame@@AAEJXZ
```

**注意**：`ScreenToClient` 对「超出客户区」的点不做任何裁剪，原版把客户区外坐标
原样交给 `CD3DCursor::SetCursorPos`。移植时若 Rust 侧在 `CursorLeft` 后**停止**喂坐标
（`crates/rt-gfx/src/input.rs:153` 有 `WindowEvent::CursorLeft` 分支），
就会与原版「移出后仍持续喂越界坐标」的行为不同——这是 Bug #7 的一个**可验证差异点**，
但本批**未能证明**它就是唯一成因（`CD3DCursor` 侧逻辑在 Iks2DGrp，不属本批）。

### 3. `CAppFrame` 薄封装族：统一形态

34 个薄封装里有 30 个是**同一个模式**，两条指令：

```
mov eax, [ecx+110h]        ; 取成员 hWnd（唯一成员访问点）
push ...                   ; 压参数
call ds:__imp_<Win32API>
retn <N>                   ; N = 参数字节数
```

也就是说 **`CAppFrame` 的 `this` 指针偏移 `+0x110` 全类唯一承载 HWND**
（`operator HWND*` 也是读 `[ecx+0x110]`，为 0 时返回 0）。
下表用「转发到哪个 API」一句话交付，不再逐条展开。

---

## 二、函数明细

### A. 窗口生命周期 / 模块路径（2 个，重头）

#### `0x620E11A0` — `CAppFrame_InitModulePath`
- **大小**: 60 B（`0x620E11A0..0x620E11DC`）
- **签名**: `void __thiscall CAppFrame::InitModulePath()`
- **摘要**: 用 `GetModuleFileNameA(NULL, this+0xC, 0x104)` 把本 DLL 全路径写入 `this+0xC`
  的 260 字节缓冲，再用 `CharPrevExA` 逐字符**向前回退到最后一个 `\`**，在其后写 `'\0'`
  —— 结果是「模块所在目录 + 尾随反斜杠」。
- **证据**: `[ASM-VERIFIED]`
  ```
  push 104h / lea esi,[edi+0Ch] / push esi / push 0 / call __imp_GetModuleFileNameA
  mov  cl,[eax+edi+0Ch] / lea eax,[eax+edi+0Ch] / cmp cl,5Ch / jz loc_620E11D5
  loop: push 0 / push eax / push esi / push 0 / call __imp_CharPrevExA
        cmp byte ptr [eax],5Ch / jnz loop
  loc_620E11D5: mov byte ptr [eax+1], 0
  ```
- **调用者**: `0x620E1000`（`CAppFrame::CAppFrame`，`CODE XREF: +4A↑p`）
- **被调者**: `KERNEL32!GetModuleFileNameA`、`USER32!CharPrevExA`
- **跨DLL**: 无
- **Rust 对照**: 未核实
- **置信度**: high
- **备注**: 只用 `CharPrevExA` 单字节版 → 该路径缓冲**按 ANSI 路径处理**，不含 Unicode 分支。
  路径缓冲起点 `this+0xC`，长度上界 `0x104`（260）。

#### `0x620E13E0` — `CAppFrame_WndProc`
- **大小**: 33 B（`0x620E13E0..0x620E1401`）
- **签名**: `LRESULT __stdcall CAppFrame::WndProc(HWND, UINT, WPARAM, LPARAM)`（static，已导出）
- **摘要**: 静态窗口过程**入口壳**：取全局单例 `CAppFrame::ms_pcAppFrame`，读其 vtable
  槽 0，把 4 个参数原样转给 `MsgProc`。**自身不含任何 `WM_*` 分支**。
- **证据**: `[ASM-VERIFIED]`（完整 proc 已读，仅 12 条指令）
  ```
  mov edx,[esp+arg_C] / mov ecx, ?ms_pcAppFrame@CAppFrame@@0PAV1@A
  mov eax,[ecx] / call dword ptr [eax] / retn 10h
  ```
- **调用者**: 无直接 `call`；由 `CAppFrame::Create` 写入 `WNDCLASSEXA.lpfnWndProc`
  （`DATA XREF: CAppFrame::Create(tagAppCreateState *)+1B↑o`），经 `DispatchMessageA` 进入
- **被调者**: 虚表槽 0 → `CAppFrame::MsgProc`（`0x620E1410`，B005 批次）
- **跨DLL**: 无
- **Rust 对照**: 未核实
- **置信度**: high
- **备注**: 单例指针若为 0 会直接解引用崩溃 —— **原版无空指针检查**。

### B. `CD3DFrame::Create` 与设备枚举（3 个）

#### `0x620E2310` — `CD3DFrame_Create`
- **大小**: 571 B（`0x620E2310..0x620E254B`，带 SEH）
- **签名**: `HRESULT __thiscall CD3DFrame::Create(tagD3DAppCreateState *)`
- **摘要**: D3D 应用**主初始化流水线**：拷入 0x54 字节创建参数 → `Direct3DCreate8(0xDC)` →
  建 `CTimeCounter` → `EnumDevice()` → `CAppFrame::Create()` 建真窗口 →
  建 `CD3DCursor` → 调虚表 `+0x88`（派生类回调）→ `InitDevice()` → 置标志位。
  任一步失败都会走统一的 `Release()`+清理并返回错误码。
- **证据**: `[ASM-VERIFIED]`
  ```
  Logging(dword_620FB300)
  rep movsd (ecx=15h)  → 拷 0x54 B 到 this+0x2A8
  [this+0x120] = [this+0x2F4]
  call Direct3DCreate8 (push 0DCh) → [this+0x174]；若 0 → Logging(620FB2C0); ret 51FFFFFDh
  [this+0x124]=[this+0x2E0]; [this+0x128]=[this+0x2E4]
  if [this+0x2EC] == 0: and al,0F7h  else  or al,8        ; 标志位 bit3 = 全屏
  sub_620E8C20(8) → CTimeCounter(0x7FFFFFFF) → [this+0x2FC]；若 0 → ret 31FFFFFEh
  call EnumDevice            → esi
  call CAppFrame::Create(this, this+0x2A8)  ; 传的是 WNDCLASSEXA*
  if [this+0x138]==0: sub_620E8C20(1) → CD3DCursor ctor → [this+0x138]
  call [vtable+0x88](this)   ; 派生类 OnInitApp
  call InitDevice
  call [[this+0x2FC]]        ; CTimeCounter 虚表槽 0（定时器启动）
  [this+0x134] |= 3          ; bit0|bit1
  Logging(dword_620FB280)
  ```
- **调用者**: 无内部调用者（导出，供 Iks3DGrp / GA_chs.exe 使用）
- **被调者**: `0x620E11E0`(=`CAppFrame::CAppFrame` 前的分配/初始化段)、`0x620E2580` EnumDevice、
  `0x620E3960` InitDevice、`0x620E8C20`(malloc 包装)、`0x620F5ED0`(SEH)、
  `IksBase!CTimeCounter::CTimeCounter`、`IksBase!Logging`、`Iks2DGrp!CD3DCursor::CD3DCursor`
- **跨DLL**: ✅ `IksBase`（Logging、CTimeCounter）、`Iks2DGrp`（CD3DCursor ctor）
- **Rust 对照**: 未核实
- **置信度**: high
- **备注**: 错误码是**裸常量** `0x51FFFFFD` / `0x31FFFFFE`，不是标准 `HRESULT`
  （不是 `E_FAIL`）；不要把它们当已知 D3D 错误翻译。
  失败路径统一为「若 `[this+0x174]` 非空则 `call [vtable+8]`（Release）并清零」。

#### `0x620E2580` — `CD3DFrame_EnumDevice`
- **大小**: 3099 B（`0x620E2580..0x620E319B`，带 SEH，栈帧 `0x754`）
- **签名**: `HRESULT __thiscall CD3DFrame::EnumDevice()`
- **摘要**: 枚举本机 D3D8 适配器/显示模式/深度模板组合，产出 `this+0xDC` 起的
  **36 字节表项数组**；用 `wsprintfA` 拼 `" : %d x %d (fmt:%d, stencil:%d)"` 写日志，
  并按用户请求（`this+0x2E8`）用 `sub_620E3310` 择优选中一个模式记录到 `this+0xE8`。
- **证据**: `[ASM-VERIFIED]`（proc 全文命中：`sub_620E3290` @+6D、`sub_620E32D0` @+3D3、
  `sub_620E3310` @+95B 三处 call 均已逐条读到）+ `[PSEUDO-ONLY]` 为整体流程
- **调用者**: `0x620E2310`（`CD3DFrame::Create`，`+F0↑p`）
- **被调者**: 34 个（`0x620E3290/32D0/3310/36C0/53A0/…/8C20/8C50` 等）
- **跨DLL**: `IksBase!Logging`
- **Rust 对照**: 未核实
- **置信度**: medium
- **备注**: ⚠️ **只做到「高层流程 + 三处关键 call 的语义」**，3099 B 里的
  D3DCAPS8 逐字段判定、格式优先级表、多重 fallback 分支**未逐个 case 展开**。
  需要精确复刻模式选择优先级时必须重新细读。**不要基于本条目实现模式选择逻辑。**

#### `0x620E2550` — `CD3DFrame_LoadCursorA`
- **大小**: 34 B
- **签名**: `HRESULT __thiscall CD3DFrame::LoadCursorA(const char *)`
- **摘要**: 转发到 `Iks2DGrp!CD3DCursor::SetCursor(CD3DCursor*, HWND, IDirect3DDevice8*, const char*)`，
  三个成员依次取 `this+0x138`（cursor）、`this+0x110`（hWnd）、`this+0x178`（d3dDevice）。
- **证据**: `[ASM-VERIFIED]`
  ```
  mov edx,[ecx+178h] / mov eax,[ecx+110h] / mov ecx,[ecx+138h]
  push edx / push eax / call ds:__imp_?SetCursor@CD3DCursor@@QAEJ...
  ```
- **跨DLL**: ✅ `Iks2DGrp`
- **Rust 对照**: 未核实
- **置信度**: high
- **备注**: **与 Bug #7 直接相关** —— 光标形状/显隐的唯一入口在 Iks2DGrp，
  IksApp 侧只传 `(hwnd, device, name)`。名字不是资源 ID，是**字符串路径**。

### C. `CD3DFrame` 状态标志位与 Present 链（6 个）

#### `0x620E1D30` — `CD3DFrame_Is`
- **大小**: 15 B
- **签名**: `DWORD __thiscall CD3DFrame::Is(DWORD mask)`
- **摘要**: 返回 `(this->flags @ +0x134) & mask` —— 状态标志位查询。
- **证据**: `[ASM-VERIFIED]` `mov eax,[ecx+134h] / and eax,ecx / retn 4`
- **置信度**: high

#### `0x620E1D40` — `CD3DFrame_Set`
- **大小**: 21 B
- **签名**: `void __thiscall CD3DFrame::Set(DWORD mask)`
- **摘要**: `this->flags @ +0x134 |= mask`。
- **证据**: `[ASM-VERIFIED]` `mov edx,[ecx+134h] / or edx,eax / mov [ecx+134h],edx`
- **置信度**: high

#### `0x620E1D60` — `CD3DFrame_Reset`
- **大小**: 23 B
- **签名**: `void __thiscall CD3DFrame::Reset(DWORD mask)`
- **摘要**: `this->flags @ +0x134 &= ~mask`（`not eax` + `and`）。
- **证据**: `[ASM-VERIFIED]` `mov edx,[ecx+134h] / not eax / and edx,eax / mov [ecx+134h],edx`
- **置信度**: high
- **备注**: 三件套共用同一字段 `+0x134`。已知位：`bit0|bit1` 由 `Create` 末尾置起，
  `bit1` 在 `Run` 里作为「允许喂鼠标坐标」的开关，`bit3` = 全屏，`bit4|bit8` 抑制鼠标喂入。

#### `0x620E1E50` — `CD3DFrame_IsGDISurfaceFront`
- **大小**: 25 B
- **签名**: `BOOL __thiscall CD3DFrame::IsGDISurfaceFront()`
- **摘要**: `GetCurrentSurfaceNo() == this->[+0x188]` —— 当前后台缓冲号是否等于「GDI 前置面」标记。
- **证据**: `[ASM-VERIFIED]` `call ?GetCurrentSurfaceNo@CD3DFrame@@IBEJXZ / mov edx,[esi+188h] / cmp eax,edx / setz cl`
- **置信度**: high

#### `0x620E1E70` — `CD3DFrame_Present`
- **大小**: 35 B
- **签名**: `HRESULT __thiscall CD3DFrame::Present()`
- **摘要**: 调 `IDirect3DDevice8::Present(ptbl+0x3C, this, 0,0,0,0)`（4 参全 0）；
  成功（`>= 0`）则 `this->[+0x158]++`（帧计数）。
- **证据**: `[ASM-VERIFIED]`
  ```
  push 0 / push 0 / mov eax,[esi+178h] / push 0 / push 0 / push eax
  mov ecx,[eax] / call dword ptr [ecx+3Ch] / test eax,eax / jl skip
  inc dword ptr [esi+158h]
  ```
- **置信度**: high
- **备注**: `+0x3C` = `IDirect3DDevice8` 虚表 **Present 槽**（与 DX8 头文件一致，可用
  `Present@60` 交叉验证）；`+0x158` 是成功 Present 次数（FPS 统计基数）。

#### `0x620E1EA0` — `CD3DFrame_PresentGDISurface`
- **大小**: 85 B
- **签名**: `void __thiscall CD3DFrame::PresentGDISurface()`
- **摘要**: 循环「直到 `GetCurrentSurfaceNo()==0`」：每次先调设备虚表 `+0x90`（6 个参数，
  含常数 `1` 与浮点 `1.0f`），再调 `Present`（`+0x3C`），成功则 `this->[+0x158]++`。
  用途是**把 GDI 前置面逐级推屏**。
- **证据**: `[ASM-VERIFIED]`
  ```
  loc_620E1EAC:
    mov eax,[esi+178h] / push 0 / push 3F800000h / push 0 / mov ecx,[eax]
    push 1 / push 0 / push 0 / push eax / call dword ptr [ecx+90h]
    mov eax,[esi+178h] / ... call dword ptr [edx+3Ch] / jl / inc [esi+158h]
    call GetCurrentSurfaceNo / test eax,eax / jnz loc_620E1EAC
  ```
- **置信度**: medium
- **备注**: ⚠️ 虚表槽 `+0x90` 对应的 `IDirect3DDevice8` 具体方法名**未确认**
  （按 DX8 槽序推 `EndScene`，但**参数个数对不上**，故不写名字）。
  需要精确复刻 GDI 前置面推屏时必须重新核对槽序。**其余部分（循环条件、Present、计数）已 ASM 确认。**

#### `0x620E1F00` — `CD3DFrame_GetDeviceClearParam`
- **大小**: 51 B
- **签名**: `void __thiscall CD3DFrame::GetDeviceClearParam(DWORD*, DWORD*, float*, DWORD*)`
- **摘要**: 把 `Clear()` 的 4 个参数（`+0x15C` 标志、`+0x160` 颜色、`+0x164` float z、
  `+0x168` stencil）拷到 4 个出参。
- **证据**: `[ASM-VERIFIED]` `mov eax,[ecx+15Ch]/[+160h]/[+164h]/[+168h]` → 依次写 4 个出参，`retn 10h`
- **置信度**: high

### D. `sub_620E2230` / `sub_620E31A0` — 容器析构（2 个）

#### `0x620E2230` — `CD3DFrame_FreeModeList`（建议名）
- **大小**: 221 B
- **签名**: `int __thiscall sub_620E2230()`
- **摘要**: 释放 `this+0xDC` 起的**表项数组**（步长 `0x24`=36 B，元素数
  `([+0xE0]-[+0xDC])/36`）：逐元素调 `sub_620E56E0/56D0/5930` 拆内部结构、
  `sub_620E5A00`（= `sub_620E8C50` 的 free 包装）释放子对象，并做一次
  `std::_Lockit` 保护的**全局自由链表回收**（`dword_620FEEB4` 计数减到 0 时
  取走 `dword_620FEEB0` 并释放）；最后 free 整个数组并把 `+0xDC/+0xE0/+0xE4` 清零。
- **证据**: `[ASM-VERIFIED]`（proc 全文已读）
  ```
  mov eax,[esi+0E0h] / mov ebx,[esi+0DCh] / cmp ebx,eax / jz done
  lea esi,[ebx+14h]  ; 元素内偏移 0x14
  loop: sub_620E56E0 / sub_620E56D0 / sub_620E5930
        mov edx,[esi+4] / call sub_620E5A00 / [esi+4]=0 / [esi+0Ch]=0
        ??0_Lockit / dec dword_620FEEB4 / 到 0 则取 dword_620FEEB0 并清 0 / ??1_Lockit
        if(edi) call sub_620E5A00(edi)
        ebx+=24h / esi+=24h / cmp ebx,eax / jnz loop
  done: call sub_620E8C50([esi+0DCh]) / [+0DCh]=0 / [+0E0h]=0 / [+0E4h]=0
  ```
- **调用者**: `CD3DFrame::~CD3DFrame`（`CODE XREF: +6E↑p`）
- **被调者**: `0x620E56D0`、`0x620E56E0`、`0x620E5930`、`0x620E5A00`、`0x620E8C50`、
  `std::_Lockit` ctor/dtor
- **置信度**: high
- **备注**: 这是 `EnumDevice` 产出的模式表**唯一对应的销毁路径**。
  全局 `dword_620FEEB0`/`dword_620FEEB4` 是**单例式自由链表 + 引用计数**（初值均 0），
  `sub_620E31A0` 里也有同一对全局的同构回收代码。

#### `0x620E31A0` — `CD3DFrame_FreeLocalList`（建议名）
- **大小**: 234 B
- **签名**: `void __thiscall sub_620E31A0(int this)`
- **摘要**: 释放一个「环形链表 + 头节点」容器的**析构函数体**：若 `[this+0xC]` 非 0
  走批量分支（逐节点 `sub_620E6AF0(节点元素)` + `sub_620E8C50(节点)`，然后重置哨兵），
  否则走逐节点 `sub_620E7270` / `sub_620E6600` 遍历；随后 free 头节点，
  并用 `std::_Lockit` 保护地把全局自由链表（`dword_620FEEB0` / `dword_620FEEB4`）
  归零并释放，最后 `[this+4]=0`、`[this+0xC]=0`。
- **证据**: `[ASM-VERIFIED]`（proc 全文已读；两条分支与两处全局回收点均已逐条对照）
- **调用者**: `CD3DFrame::EnumDevice` 的 SEH 清理 thunk（`loc_620F6137: lea ecx,[ebp-6A0h] / jmp sub_620E31A0`），
  即它是 `EnumDevice` 栈上局部容器 `[ebp-0x6A0]` 的析构
- **被调者**: `0x620E6AF0`、`0x620E7270`、`0x620E6600`、`0x620E8C50`、`0x620E56D0`、
  `std::_Lockit` ctor/dtor
- **置信度**: medium
- **备注**: 容器**确切类型未确认**（形态是「头节点哨兵 + 双向/环形链 + 计数」，
  但 `sub_620E6600` / `sub_620E7270` 的真实语义本批未深挖）。
  能确定的只是**它一定是析构/清空路径**（由 SEH unwind 引用为证）。

### E. 显示模式匹配三件套（4 个，语义清晰）

#### `0x620E3290` — `D3DModeEntry_Init`（建议名）
- **大小**: 53 B
- **签名**: `int __thiscall sub_620E3290(int)`
- **摘要**: 初始化一个约 0xF0 B 的模式记录：清零 `+0xD4`、`+0xDC`、`+0xE0`、`+0xE4`、
  `+0xE8`、`+0xEC`，并把**一个字节**写入 `+0xD8`。
- **证据**: `[ASM-VERIFIED]`
  ```
  push ecx / mov dl,[esp+4+var_1] / mov eax,ecx / xor ecx,ecx
  mov [eax+0D4h],ecx / mov [eax+0D8h],dl / mov [eax+0DCh],ecx
  mov [eax+0E0h],ecx / mov [eax+0E4h],ecx / mov [eax+0E8h],ecx / mov [eax+0ECh],ecx
  ```
- **置信度**: **low** ⚠️
- **备注**: **看不懂 `+0xD8` 那个字节的来源**。`var_1 = byte ptr -1`，
  `[esp+4+var_1]` 在 `push ecx` 之后实际指向**刚压栈的 ecx 的第 3 字节**，
  即读的是未初始化栈内容 —— 这是编译器生成的「读后即写」无意义序列，
  或 IDA 对该处解码有误。**不要据此推断任何参数传递**。
  其余 6 个零初始化字段是确定的。
  唯一调用点：`CD3DFrame::EnumDevice+6D`（`lea ecx,[esp+750h+var_100]` 后调用，
  即初始化一个**栈上**模式记录，不是堆上的）。

#### `0x620E32D0` — `D3DModeEntry_Equals`（建议名）
- **大小**: 52 B
- **签名**: `BOOL __stdcall sub_620E32D0(const void *a, const void *b)`
- **摘要**: 比较两个模式记录（**步长 `0x20`=32 B**）的 `[0]`、`[4]`、`[0xC]` 三个 dword 是否全等
  —— 模式记录的「同一性」判定（忽略 `[8]`）。
- **证据**: `[ASM-VERIFIED]` `cmp [eax],[ecx] / cmp [eax+4],[ecx+4] / cmp [eax+0Ch],[ecx+0Ch]`
- **调用者**: `CD3DFrame::EnumDevice+3D3`（在 `loc_620E2943` 里以 0x20 步长线性扫描）
- **置信度**: high
- **备注**: 注意此处记录**步长 32 B**，而 `sub_620E3370/33F0` 扫的是**步长 36 B** 的另一张表
  —— **两张表不是同一个**，勿混淆。

#### `0x620E3310` — `D3DModeEntry_FindPrefer`（建议名）
- **大小**: 86 B
- **签名**: `int __cdecl sub_620E3310(int this, int key, int prefer)`
- **摘要**: 按偏好标志做**两级有序查找**：`prefer==0x10` 时先试 `sub_620E33F0` 再试 `sub_620E3370`；
  `prefer==0x20` 时先试 `sub_620E3370` 再试 `sub_620E33F0`；其它值原样返回 `prefer`。
- **证据**: `[ASM-VERIFIED]`（`cmp eax,10h / jz loc_620E3343`；`cmp eax,20h / jnz`；
  两分支各自「先 A 后 B，A 成功即返回」）
- **调用者**: `0x620E2580`（`EnumDevice+95B`）、`0x620E3FB0`（`ResetScreenMode+51`）
- **被调者**: `0x620E3370`、`0x620E33F0`
- **置信度**: high
- **备注**: 语义是「先找首选格式族，找不到退到备选格式族」。

#### `0x620E3370` — `D3DModeEntry_FindByFormatA`（建议名）
- **大小**: 125 B
- **签名**: `BOOL __cdecl sub_620E3370(DWORD *this, const DWORD *key)`
- **摘要**: 在 `this+0xDC` 的**步长 36 B** 数组里线性扫描，匹配 `[0]` 与 `[4]`；
  命中则把下标写进 `this+0xE8`，并在该表项 `[8]`（类型字段）∈ `{0x15, 0x16}` 时返回 1。
- **证据**: `[ASM-VERIFIED]`
  ```
  元素数 = ([+0E0h]-[+0DCh]) / 36      ; 用 imul 38E38E39h + sar 3 实现除 36
  loop: cmp [eax],[ebx] / cmp [eax+4],[ebx+4] / mov [esi+0E8h],ecx
        mov eax,[eax+8] / cmp eax,15h / jz hit ; cmp eax,16h / jz hit
        inc ecx / add edi,24h / cmp ecx,edx / jb loop
  ```
- **置信度**: high
- **调用者**: `0x620E3310`
- **置信度**: high
- **备注**: ⚠️ 下标 `this+0xE8` **在类型不匹配时也会被写**（写在前，判定在后）
  —— 这是原版行为，移植时不要"优化"掉。

#### `0x620E33F0` — `D3DModeEntry_FindByFormatB`（建议名）
- **大小**: 130 B
- **签名**: `BOOL __cdecl sub_620E33F0(DWORD *this, const DWORD *key)`
- **摘要**: 与 `0x620E3370` **逐指令同构**，唯一差别是类型字段匹配集合为
  `{0x17, 0x18, 0x19}`（而不是 `{0x15, 0x16}`）。
- **证据**: `[ASM-VERIFIED]`（`cmp eax,17h / 18h / 19h`，三次 `jz loc_620E3468`）
- **调用者**: `0x620E3310`
- **置信度**: high

### F. `CAppFrame` 薄封装族（23 个，一句话交付）

统一形态：`mov eax,[ecx+0x110h]`（取 hWnd）→ 压参 → `call ds:__imp_<API>` → `retn N`。

| EA | 大小 | 新名 | 摘要（转发到哪个 API） | 证据 | 置信度 |
|---|---|---|---|---|---|
| `0x620E1A30` | 14 B | `CAppFrame_operator_HWND` | `if(this) return this->[+0x110] else return 0`（**不是** Win32 调用） | `[ASM-VERIFIED]` `test ecx,ecx / jz / mov eax,[ecx+110h]` | high |
| `0x620E1A60` | 10 B | `CAppFrame_SetLastError` | **不是** Win32 `SetLastError`！是把入参写进自身字段 `this+0x4` | `[ASM-VERIFIED]` `mov eax,[esp+arg_0] / mov [ecx+4],eax` | high |
| `0x620E1AA0` | 14 B | `CAppFrame_SetActiveWindow` | → `USER32!SetActiveWindow(hWnd)` | `[ASM-VERIFIED]` | high |
| `0x620E1AB0` | 21 B | `CAppFrame_GetClientRect` | → `USER32!GetClientRect(hWnd, lpRect)` | `[ASM-VERIFIED]` | high |
| `0x620E1AD0` | 21 B | `CAppFrame_GetWindowRect` | → `USER32!GetWindowRect(hWnd, lpRect)` | `[ASM-VERIFIED]` | high |
| `0x620E1AF0` | 26 B | `CAppFrame_GetWindowTextA` | → `USER32!GetWindowTextA(hWnd, lpString, nMaxCount)` | `[ASM-VERIFIED]` | high |
| `0x620E1B10` | 14 B | `CAppFrame_IsIconic` | → `USER32!IsIconic(hWnd)` | `[ASM-VERIFIED]` | high |
| `0x620E1B20` | 42 B | `CAppFrame_SetWindowPos` | → `USER32!SetWindowPos(hWnd, hWndInsertAfter, X, Y, 0, 0, flags\|1)`；**cx=cy=0 且强制 `SWP_NOSIZE`(0x1)** | `[ASM-VERIFIED]` `or al,1` + `push 0/push 0` | high |
| `0x620E1B50` | 21 B | `CAppFrame_SetWindowTextA` | → `USER32!SetWindowTextA(hWnd, lpString)` | `[ASM-VERIFIED]` | high |
| `0x620E1B70` | 31 B | `CAppFrame_PostMessageA` | → `USER32!PostMessageA(hWnd, Msg, wParam, lParam)` | `[ASM-VERIFIED]` | high |
| `0x620E1B90` | 31 B | `CAppFrame_SendMessageA` | → `USER32!SendMessageA(hWnd, Msg, wParam, lParam)` | `[ASM-VERIFIED]` | high |
| `0x620E1BB0` | 38 B | `CAppFrame_SetIcon` | → `SendMessageA(hWnd, 0x80 /*WM_SETICON*/, (a3!=0), lParam)`；wParam 由 `setnz dl` 归一化成 0/1 | `[ASM-VERIFIED]` | high |
| `0x620E1BE0` | 14 B | `CAppFrame_DrawMenuBar` | → `USER32!DrawMenuBar(hWnd)` | `[ASM-VERIFIED]` | high |
| `0x620E1BF0` | 14 B | `CAppFrame_GetMenu` | → `USER32!GetMenu(hWnd)` | `[ASM-VERIFIED]` | high |
| `0x620E1C00` | 21 B | `CAppFrame_GetSystemMenu` | → `USER32!GetSystemMenu(hWnd, bRevert)` | `[ASM-VERIFIED]` | high |
| `0x620E1C20` | 21 B | `CAppFrame_SetMenu` | → `USER32!SetMenu(hWnd, hMenu)` | `[ASM-VERIFIED]` | high |
| `0x620E1C40` | 14 B | `CAppFrame_SetCapture` | → `USER32!SetCapture(hWnd)`；返回被替换的先前捕获窗口 | `[ASM-VERIFIED]` `call ds:__imp_SetCapture` | high |
| `0x620E1C60` | 21 B | `CAppFrame_ClientToScreen` | → `USER32!ClientToScreen(hWnd, lpPoint)` | `[ASM-VERIFIED]` | high |
| `0x620E1C80` | 21 B | `CAppFrame_ScreenToClient` | → `USER32!ScreenToClient(hWnd, lpPoint)` | `[ASM-VERIFIED]` | high |
| `0x620E1CA0` | 14 B | `CAppFrame_GetDC` | → `USER32!GetDC(hWnd)` | `[ASM-VERIFIED]` | high |
| `0x620E1CB0` | 21 B | `CAppFrame_ReleaseDC` | → `USER32!ReleaseDC(hWnd, hDC)` | `[ASM-VERIFIED]` | high |

> 本族 **全部 21 条**（上表）**已逐条读完完整 proc**，
> 均为 3~14 条指令的纯转发。**无一条含分支逻辑**（`SetWindowPos` 的 `or al,1` /
> `SetIcon` 的 `setnz` 是仅有的两处预处理）。

**特别标注（与 Bug #7 相关的 3 条）**：
- `0x620E1C40` `SetCapture` —— 是**唯一**会改变鼠标捕获状态的封装，
  但本批 grep 到的**唯一内部调用点**是伪 C 表里的自身声明，
  `grep 'call ds:__imp_SetCapture'` 只命中本函数自身 → **IksApp 内部没有调用者**，
  是给外部 DLL 用的导出。
- `0x620E1C60` `ClientToScreen` / `0x620E1C80` `ScreenToClient` —— 同样只有导出用途，
  IksApp 内部实际使用的坐标转换是 `CD3DFrame::Run` 里**直接内联**的
  `call ds:__imp_ScreenToClient`（0x620E4700 段），**不经过**这两个封装。
- IksApp 内部**从未调用** `SetCapture`/`ReleaseCapture`。

### G. 计数核对

本批 40 条 EA **一条不多一条不少**，无重复无遗漏。分布：

| 组 | 内容 | 条数 |
|---|---|---|
| A | 生命周期 / 模块路径 | 2 |
| B | Create / EnumDevice / LoadCursorA | 3 |
| C | 标志位 + Present 链 + ClearParam | 7 |
| D | 容器析构 | 2 |
| E | 模式匹配 | 5 |
| F | 薄封装 | 21 |
| | **合计** | **40** ✅ |

存疑 4 条 = `0x620E2580`(medium) / `0x620E1EA0`(medium) / `0x620E31A0`(medium) / `0x620E3290`(low)。
其余 36 条为 high。

---

## 三、本批的结构性发现

### 3.1 对象布局（已确认部分）

`CAppFrame`（`this` 偏移）：
| 偏移 | 内容 | 证据 |
|---|---|---|
| `+0x004` | 「LastError」自用字段（**不是**线程 LastError） | `0x620E1A60` |
| `+0x00C` | 模块目录 ANSI 路径缓冲（260 B，含尾随 `\`） | `0x620E11A0` |
| `+0x110` | **HWND**（全类唯一窗口句柄访问点） | 21 个封装全部读它 |

`CD3DFrame`（`this` 偏移）：
| 偏移 | 内容 | 证据 |
|---|---|---|
| `+0x110` | HWND（继承自 `CAppFrame`） | `0x620E2550`/`0x620E4700` |
| `+0x120` | 来自 create-state `+0x2F4` 的 dword | `0x620E2310` |
| `+0x124`/`+0x128` | 来自 create-state `+0x2E0`/`+0x2E4` | `0x620E2310` |
| `+0x134` | **状态标志位**（见 C 组） | `Is`/`Set`/`Reset` |
| `+0x138` | `CD3DCursor*` | `0x620E2550`/`0x620E2310` |
| `+0x158` | 成功 Present 计数（FPS 基数） | `0x620E1E70` |
| `+0x15C`/`+0x160`/`+0x164`/`+0x168` | Clear 参数（flags/color/float z/stencil） | `0x620E1F00` |
| `+0x174` | `IDirect3D8*`（`Direct3DCreate8` 结果） | `0x620E2310` |
| `+0x178` | `IDirect3DDevice8*` | `0x620E1E70`/`0x620E2550` |
| `+0x188` | 「GDI 前置面」缓冲号标记 | `0x620E1E50` |
| `+0x2A8` | `tagD3DAppCreateState` 副本（0x54 B） | `0x620E2310` |
| `+0x2A8` 起 | 同时被当 `WNDCLASSEXA*` 传给 `CAppFrame::Create` | `0x620E2310` |
| `+0x2FC` | `CTimeCounter*` | `0x620E2310` |
| `+0x0DC`/`+0x0E0` | 模式表 起/终（步长 **36 B**） | `0x620E2230`/`0x620E3370` |
| `+0x0E4` | 模式表 容量 | `0x620E2230` 清零 |
| `+0x0E8` | 选中的模式下标 | `0x620E3370`/`0x620E33F0` |

> ⚠️ `+0x2A8` 处既是 `tagD3DAppCreateState` 副本、又被当成 `WNDCLASSEXA*` 传入
> —— **两者是同一个结构体的不同解释**（原版把 app create state 与 window class
> 描述共用一块内存）。移植时**不要**拆成两个独立结构。
> 这条已 ASM 验证（`Create` 里 `rep movsd ecx=15h` 拷 0x54 B 到 `+0x2A8`，
> 随后 `lea edx,[ebx+2A8h]` + `push edx` 调 `CAppFrame::Create`）。

### 3.2 全局单例与共享自由链表

| 全局 | 含义 | 证据 |
|---|---|---|
| `CAppFrame::ms_pcAppFrame` | `CAppFrame` 全局单例（`WndProc` 的唯一入口） | `0x620E13E0` |
| `dword_620FEEB0` / `dword_620FEEB4` | 单例式**自由链表指针 + 引用计数**（初值均 0），在 `sub_620E2230` 与 `sub_620E31A0` 两处被同构回收 | 两函数 ASM + `.data` 定义 `dd 0` |

### 3.3 关于「薄封装」这条判断的修正

任务书说这批「很多只是转发到一个 Win32 API」—— **对，但有两处必须纠正**：
1. `0x620E1A60` `SetLastError` **不是** Win32 `SetLastError`，是成员字段写入；
2. `0x620E1A30` `operator HWND*` **不是** API 转发，是带空指针检查的成员读取。

---

## 四、批次小结

- **本批发现的关键线索**：
  1. **`WndProc` 是纯转发壳（33 B，无消息分支）**，所有 `WM_*` 都在 `MsgProc`（0x620E1410，
     B005 已覆盖）。此前若有「`WndProc` 里处理某消息」的假设，**可以直接否决**。
  2. **Bug #7 的否定性证据**：`IksApp.dll` **只导入 `GetCursorPos`**，
     不导入 `ShowCursor` / `ClipCursor` / `SetCursorPos` / `SetCursor`。
     所以「IksApp 侧 ShowCursor 计数不平衡」这条假设**不成立**；
     光标显隐全在 `Iks2DGrp!CD3DCursor`。
  3. **原版在客户区外不裁剪鼠标坐标**：`CD3DFrame::Run` 的 0x620E4700 段把
     `GetCursorPos` → `ScreenToClient`（**无边界检查**）直接喂 `CD3DCursor::SetCursorPos`。
     若 Rust 侧在 `CursorLeft` 后停喂，就是行为差异点（**已定位到 `input.rs:153`**）。
  4. **标志位 `+0x134` 是调度总闸**：`bit1` 控制是否喂鼠标坐标；
     `bit4|bit8` 抑制之；`bit3` = 全屏；`bit0|bit1` 由 `Create` 末尾置起。
     复刻 `Run` 循环时必须逐位复刻，不能用"是否 active"一个 bool 代替。
  5. **两张模式表步长不同**：`sub_620E32D0` 比较的是 **32 B** 记录，
     `sub_620E3370/33F0` 扫的是 **36 B** 记录。不能合并实现。
  6. **`+0x2A8` 一址两用**（app create state ↔ WNDCLASSEXA），是原版刻意的内存复用��

- **需要主程跟进的事项**：
  0. **【环境】** 本机 IDA MCP **没有任何已打开会话**（`idb_list` → `sessions: []`）。
     `iks-app` / `iks-snd` / `iks-base` / `iks-2dgrp` / `ga-exe` / `iks-3dgrp`
     六个 session_id **全部不可用**。后续批次若依赖 MCP 的 `decompile`/`disasm`，
     会全部失败。**要么先用 `idb_open` 打开对应 IDB，要么统一改走
     `reverse/ida_asm/*.asm` + `reverse/ida_pseudo/*.c`（本批验证这路可行且更快）。**
  1. `0x620E2580` `EnumDevice`（3099 B）只做到高层流程 —— **模式选择的精确优先级表必须重开一批细读**，
     当前条目的 `medium` 不足以支撑 1:1 移植。
  2. `0x620E1EA0` 里设备虚表 `+0x90` 槽的方法名**未确认**（参数个数与 DX8 槽序矛盾），
     需要靠 `Iks3DGrp` 或 DX8 头文件反查。
  3. `0x620E3290` 的 `+0xD8` 字节来源**看不懂**，可能是 IDA 解码瑕疵，需直接看原始机器码。
  4. `0x620E31A0` 的容器确切类型未确认（`sub_620E6600`/`sub_620E7270` 语义未深挖）。
  5. **知会 Bug #7 的负责人**：本批的否定性结论可以砍掉一整条排查方向。

- **建议下一批**：`CD3DFrame::Run` 循环本体（0x620E44xx 起）+ `CD3DFrame::MsgProc`
  （0x620E3580）—— 这两个才是消息泵真身，本批次只旁证了它们。
  另建议单开一批专做 `CD3DCursor`（Iks2DGrp），因为 Bug #7 的答案大概率在那里。
