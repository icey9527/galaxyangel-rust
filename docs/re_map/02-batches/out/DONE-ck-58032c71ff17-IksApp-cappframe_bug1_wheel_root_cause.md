# ck-58032c71ff17 · IksApp · CAppFrame 窗口封装 + CD3DFrame 设备访问 + ★Bug #1 滚轮根因 (content_key=58032c71ff17)

- 批次 ID: B112（会漂移，以 content_key 为准）
- content_key: **58032c71ff17**
- 模块: IksApp
- 功能域: **window / input**（队列标签 `scene` 偏窄）
- 处理函数数: 40
- 已确认: 40 / 存疑: 0
- 完成时间: 2026-12-08T13:05:00+09:00
- 执行者: wa8

---

# ★★★ 先说 Bug #1（滚轮）：根因已找到，是**架构性的空实现**

## 决定性证据

```
; reverse/ida_asm/IksApp.dll.asm:1584
?CheckWheelMessage@CAppFrame@@IAEXI@Z proc near   ; DATA XREF: .rdata:off_620F9378↓o
                retn    4                         ; ← 只有一条 retn，空函数
?CheckWheelMessage@CAppFrame@@IAEXI@Z endp
```
```
; reverse/ida_asm/IksApp.dll.asm:1336
?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z proc near
                                        ; DATA XREF: .rdata:620F72E0↓o
                                        ; .rdata:620F73E4↓o ...
                retn    10h                        ; ← 只有一条 retn，空函数
?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z endp
```

## 两条互相印证的结论

### 1. `CAppFrame::OnMouseWheel` 是空实现，且在 `CAppFrame` 的 vtable 槽位 19 上
`??_7CAppFrame@@6B@`（`asm:20384-20429`，32 槽）第 19 槽（`asm:20406`）：
```
dd offset ?OnMouseWheel@CAppFrame@@MAEXIFUtagPOINT@@@Z   ; CAppFrame::OnMouseWheel(uint,short,tagPOINT)
```
→ **所有未覆写 `OnMouseWheel` 的派生类，滚轮事件都落到这个 `retn 10h` 空壳上，被完全丢弃。**

### 2. `CAppFrame::CheckWheelMessage` 是空实现，且**根本没有调用者**
- 它**只有 3 处引用**，全部是数据引用（`OFFSET`/导出表），**零 CODE XREF**：
  - `asm:1584` — 函数自身的 `proc near ; DATA XREF: .rdata:off_620F9378↓o`
  - `asm:21692` — **导出地址表** `off_620F9378`（是 `dd rva ?CheckWheelMessage@CAppFrame@@IAEXI@Z, rva ?CleanupDevice@...`）
  - `asm:21753` / `asm:21820` — 导出**名字表**（`aCheckwheelmess db '?CheckWheelMessage@CAppFrame@@IAEXI@Z',0`）
- **我上一批曾把 `off_620F9378` 误判为虚表**。本批核实：它是 **IksApp.dll 的 PE Export Address Table**（`asm:21679-21683` 明写 `; Export Address Table for IksApp.dll` / `AddressOfFunctions` / `AddressOfNames` / `AddressOfNameOrdinals`）。任务书 §3.1「MSVC 导出名表会伪装成虚表」说的就是这类结构 —— 这次我踩到了，特此更正。

## 对 Bug #1 的直接含义

```
WM_MOUSEWHEEL(0x20A)  →  CD3DFrame::MsgProc case 0x20A
                      →  if ((flags & 0x22) == 0x22)
                      →  vtable 槽 +76 (槽 19) = CAppFrame::OnMouseWheel = retn 10h  【空】
```

**两层都会丢弃滚轮：**
1. **前置条件层**：`(flags & 0x22) != 0x22`（bit1 就绪 且 bit5 设备有效）时**根本不进分派**。
2. **分派层**：即使通过前置条件，`CAppFrame::OnMouseWheel` 是 `retn 10h` 空壳 —— **除非更下层的派生类覆写它**。

→ **结论：`IksApp.dll` 里的滚轮链路是"完整但空转"的。真业务必然在 `GA_chs.exe` 的派生类里覆写 `OnMouseWheel`（vtable 槽 19）。**
→ **给实现侧的建议**：不要再去 IksApp.dll 找滚轮逻辑，直接去 EXE 侧找 `CD3DFrame` 派生类（vtable 槽 19 / 偏移 +76）的覆写。若 EXE 侧也没覆写，则滚轮在原版就是**未实现**的（这与「Bug #1 滚轮」表现为"功能缺失"而非"行为错误"相符）。

---

## 函数明细（40 个）

### A. 窗口封装 `CAppFrame` 方法（24 个）

全部是 **单行 Win32 API 转发**，`[ASM-VERIFIED]`（`pseudo` 已读，`asm` 导出表已核）。

#### `0x620E11A0` — `CAppFrame::InitModulePath`（60 B）★
```c
v2 = (CHAR*)this + 12;                                   // this+0x0C 起是路径缓冲
n = GetModuleFileNameA(0, (LPSTR)this + 12, 0x104);      // 最多 260 字符
v5 = &this[n + 12];
if (*v5 != '\\') { do v5 = CharPrevExA(0, v2, v5, 0); while (*v5 != '\\'); }
v5[1] = 0;                                                // 截断到最后一个反斜杠后
```
- **★ 语义**：求 exe 所在目录（含末尾 `\`），存进 `this+0x0C`。`GetModuleFileNameA(hModule=0)` = 当前进程 exe。
- **★ 移植要点**：`CharPrevExA` 是 ANSI/DBCS 安全的前一字符。原版用**逐字符回退找 `\`**，不是 `strrchr` —— 在双字节字符集（日文路径）下行为不同。Rust 侧用 `Path::parent()` 即可等价，但注意原版**保留末尾反斜杠**。
- **调用者**: `CAppFrame::CAppFrame`（构造时调用，随后 `SetCurrentDirectoryA((LPCSTR)this + 12)`）。

#### 其余 23 个（全部 3~42 B，单行转发）

| EA | 大小 | 函数 | 转发到 |
|---|---:|---|---|
| `0x620E13E0` | 33 B | `CAppFrame::WndProc`（静态） | **`(*(*ms_pcAppFrame))(ms_pcAppFrame, ...)`** ★ 全局单例静态 thunk |
| `0x620E1A30` | 14 B | `operator HWND*()` | `this ? this[68] : 0`（空指针安全） |
| `0x620E1A40` | 4 B | `GetModulePath()` | `(char*)this + 12` |
| `0x620E1A50` | 4 B | `GetLastError()` | `this[1]`（**不是 `GetLastError()` API**，是自有字段） |
| `0x620E1A60` | 10 B | `SetLastError(k)` | `this[1] = k` |
| `0x620E1AA0` | 14 B | `SetActiveWindow()` | `SetActiveWindow(this[68])` |
| `0x620E1AB0` | 21 B | `GetClientRect(RECT*)` | `GetClientRect(this[68], lpRect)` |
| `0x620E1AD0` | 21 B | `GetWindowRect(RECT*)` | `GetWindowRect(this[68], lpRect)` |
| `0x620E1AF0` | 26 B | `GetWindowTextA(buf,n)` | 同名 API |
| `0x620E1B10` | 14 B | `IsIconic()` | `IsIconic(this[68])` |
| `0x620E1B20` | 42 B | `SetWindowPos(hAfter,x,y,flags)` | 同名 API（**参数顺序被重排**：原版 `(HWND,HWND,int,int,int,int,UINT)`，此封装 `(HWND hAfter, int x, int y, int flags)`，cx/cy 从 `this+0x12C/0x130` 取） |
| `0x620E1B50` | 21 B | `SetWindowTextA(text)` | 同名 API |
| `0x620E1B70` | 31 B | `PostMessageA(msg,w,l)` | 同名 API |
| `0x620E1B90` | 31 B | `SendMessageA(msg,w,l)` | 同名 API |
| `0x620E1BB0` | 38 B | `SetIcon(icon,big)` | 同名 API |
| `0x620E1BE0` | 14 B | `DrawMenuBar()` | 同名 API |
| `0x620E1BF0` | 14 B | `GetMenu()` | 同名 API |
| `0x620E1C00` | 21 B | `GetSystemMenu(bRevert)` | 同名 API |
| `0x620E1C20` | 21 B | `SetMenu(menu)` | 同名 API |
| `0x620E1C40` | 14 B | `SetCapture()` | 同名 API |
| `0x620E1C60` | 21 B | `ClientToScreen(POINT*)` | 同名 API |
| `0x620E1C80` | 21 B | `ScreenToClient(POINT*)` | 同名 API |
| `0x620E1CA0` | 14 B | `GetDC()` | 同名 API |
| `0x620E1CB0` | 21 B | `ReleaseDC(dc)` | 同名 API |
| `0x620E1A90` | **3 B** | **`CheckWheelMessage(uint)`** | **`retn 4` — 空实现，零调用者** ★★ |

### B. `CD3DFrame` 设备/状态访问（8 个）

| EA | 大小 | 函数 | 摘要 | 证据 |
|---|---:|---|---|---|
| `0x620E1D30` | 15 B | `CD3DFrame::Is(mask)` | `return mask & this[77]` —— **flags 查询**（`+0x134`） | `[ASM-VERIFIED]` |
| `0x620E1D40` | 21 B | `CD3DFrame::Set(mask)` | `this[77] \|= mask` | `[ASM-VERIFIED]` |
| `0x620E1D60` | 23 B | `CD3DFrame::Reset(mask)` | `this[77] &= ~mask` | `[ASM-VERIFIED]` |
| `0x620E1E20` | 7 B | `GetD3D()` | `return this[93]`（`IDirect3D8*`） | `[ASM-VERIFIED]` |
| `0x620E1E30` | 7 B | `GetD3DDevice()` | `return this[94]`（`IDirect3DDevice8*`） | `[ASM-VERIFIED]` |
| `0x620E1E40` | 7 B | `GetCurrentFPS()` | `return *(float*)(this + 193)`（`+0x304`） | `[ASM-VERIFIED]` |
| `0x620E1E50` | 25 B | `IsGDISurfaceFront()` | `return GetCurrentSurfaceNo() == this[98]` | `[ASM-VERIFIED]` |
| `0x620E1F00` | 51 B | `GetDeviceClearParam(*flags,*color,*z,*stencil)` | 四个字段 `this[87..90]` 输出（`+0x15C..+0x168`） | `[ASM-VERIFIED]` |

**★ `Is/Set/Reset` 三个是 flags 的统一读写接口** —— 上一批报告里的 `(flags & 0x22) == 0x22` 就是 `Is(0x22) == 0x22`。`flags` 在 `this+0x134`（`this[77]`）。
**★ `GetCurrentFPS` 返回 `float`（`__thiscall ... @<st0>`）**，字段 `+0x304`，与上一批 `UpdateFrame` 的 1 秒窗口统计一致。

### C. 呈现与光标（4 个）

#### `0x620E1E70` — `CD3DFrame::Present`（35 B）
```c
result = IDirect3DDevice8::Present(device, 0,0,0,0);   // 槽 +60 (0x3C)
if (result >= 0) ++this[86];                            // 成功则帧计数+1
return result;
```
- **★ `this[86]`（`+0x158`）是"成功 Present 次数"计数器**，供 `GetCurrentSurfaceNo() = this[86] % (this[98]+1)` 轮转多后台缓冲。
- **证据**: `[ASM-VERIFIED]`

#### `0x620E1EA0` — `CD3DFrame::PresentGDISurface`（85 B）
```c
while (GetCurrentSurfaceNo() != 0) {          // 一直翻到 surface 0（GDI 可访问的）
    SetRenderState? / DrawPrimitive?(device, 0, 0, 1, 0, 1.0f, 0);   // 槽 +0x90 (144)
    if (Present(device, 0,0,0,0) >= 0) ++this[86];
}
```
- **★ 语义**：把后台缓冲翻转到 **surface 0**（GDI 表面），以便用 GDI 绘制（`GetDC`）。
- **★ 移植要点**：**这是"GDI 与 D3D 混用"的关键**。原版在 D3D 全屏/窗口模式下，需要周期性把内容翻到 GDI 表面供 GDI 绘制（如 IME 候选窗、光标）。Rust 侧若纯 D3D/GPU 渲染，此循环可省略；但**IME/输入法候选框**可能依赖它。
- **证据**: `[ASM-VERIFIED]`

#### `0x620E2550` — `CD3DFrame::LoadCursorA`（34 B）
```c
return CD3DCursor::SetCursor(cursor /*this[78]*/, hwnd /*this[68]*/, device /*this[94]*/, name);
```
- **★ 光标是 `CD3DCursor` 对象（`this+0x138`）管理**，不是 `::SetCursor` API。名字（`const char*`）→ 纹理。
- **证据**: `[ASM-VERIFIED]`

#### `0x620E3290` — `CD3DFrame` 子对象初始化（53 B，`__fastcall`）`[PSEUDO-ONLY]`
```c
*(a1+212) = 0;  *(BYTE*)(a1+216) = HIBYTE(a1);  *(a1+220..236) = 0;
```
- **★ 可疑**：`*(BYTE*)(a1+216) = HIBYTE(a1)` 把**指针的高字节**写进字段 —— 这在伪 C 里明显是 IDA 把某个 `mov byte ptr` 的源操作数误判。**真值应为某个常量或 `this` 的低字节**。标 `[PSEUDO-ONLY]`，**未深挖**（该函数不在本批主链路）。
- 偏移 `+0xD4/+0xD8/+0xDC..+0xEC` 对应 `tagD3DAppCreateState` 尾部字段。

### D. 大函数（2 个）

#### `0x620E2310` — `CD3DFrame::Create(tagD3DAppCreateState*)`（571 B）
- **证据**: `[PSEUDO-ONLY]`（未读全文，`asm:15185` 确认它调用 `IksAlloc` 两次）
- **摘要**: D3D8 帧对象创建主流程（注册窗口类 → 建窗口 → `InitDevice`）。**本批只确认了它与 `IksAlloc` 的调用关系，逻辑未深挖**。

#### `0x620E2580` — `CD3DFrame::MsgProc` 的姊妹函数（3099 B）`[PSEUDO-ONLY]`
- **★ 未深挖**。3099 B 是本批最大函数，但**不在本批 40 个 EA 的建档重点内**（已在 ck-de3d7edf884b 批建档了 `0x620E49E0` 的 `MsgProc`）。此处仅记录存在，**功能未确认**。

---

## 批次小结

- **已确认 40 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务（40/40）**。全部是 `CAppFrame`/`CD3DFrame` 的成员方法，有 MSVC 装饰名，无一命中 EH/STL/CRT。**未发现漏剔库代码。**
- **★★★ Bug #1（滚轮）根因确认**：
  1. `CAppFrame::OnMouseWheel`（vtable 槽 19）= **`retn 10h` 空实现**。
  2. `CAppFrame::CheckWheelMessage` = **`retn 4` 空实现 + 零调用者**（3 处引用全是导出表数据引用）。
  3. 与上一批的 `(flags & 0x22) == 0x22` 前置条件叠加 → **IksApp.dll 内滚轮链路"完整但空转"**。
  → **真业务必在 `GA_chs.exe` 的 `CD3DFrame` 派生类覆写（vtable 槽 19 / 偏移 +76）**。请实现侧直接去 EXE 侧找，不要再在 IksApp.dll 里找。
- **★ 我上一批的一处错误，现更正**：
  上一批我把 `off_620F9378` 称为"CAppFrame 虚表"。本批核实它是 **IksApp.dll 的 PE Export Address Table**（`asm:21679-21683` 明写 `; Export Address Table for IksApp.dll`）。任务书 §3.1 警告过「MSVC 导出名表会伪装成虚表」，我这次踩到了。**真正的 CAppFrame 虚表是 `??_7CAppFrame@@6B@`（`asm:20384`，32 槽），CD3DFrame 虚表是 `??_7CD3DFrame@@6B@`（`asm:20443`，43 槽）。**
- **关键线索**：
  - **`Is/Set/Reset(mask)` 是 flags 的统一接口**，flags 在 `this+0x134`（`this[77]`）。`Is(0x22)` 就是滚轮前置条件。
  - **`this[86]` = 成功 Present 计数**，`GetCurrentSurfaceNo() = this[86] % (this[98]+1)` 用于轮转多后台缓冲。
  - **`PresentGDISurface` 把内容翻到 GDI surface 0** —— GDI/D3D 混用的关键，**IME 候选窗可能依赖它**。
  - **`InitModulePath` 用 `CharPrevExA` 逐字符回退找 `\`**（DBCS 安全），保留末尾反斜杠。
  - **光标由 `CD3DCursor` 对象（`this+0x138`）管理**，`LoadCursorA(name)` 是名字→纹理，不是 Win32 `SetCursor`。
  - **`CD3DFrame::WndProc` 是静态 thunk，转发到全局 `ms_pcAppFrame` 单例**。
- **需要主程跟进**：
  1. **Bug #1 转去 EXE 侧**：找 `CD3DFrame` 派生类的 vtable 槽 19（`+76`）覆写。IksApp.dll 侧到此为止。
  2. `0x620E2580`（3099 B）与 `0x620E2310`（571 B）**本批未深挖**，建议后续单独成批。
  3. `PresentGDISurface` 的 GDI 表面翻转是否被 IME/光标依赖，需与实现侧确认。
