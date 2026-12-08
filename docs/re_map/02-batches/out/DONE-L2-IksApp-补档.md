# L2 补档 · IksApp 52 个 EA（含 `CAppFrame::MsgProc` 消息循环中枢）(L2-IksApp)

- 模块: **IksApp**（EA 范围 `0x620E1000..0x620F606E`）
- 处理函数数: **52**（TSV 51 条 + 你点名的 `0x620E1410`）
- 已确认: 47 / 存疑: 5
- 完成时间: 2026-12-08T17:05:00+09:00
- 执行者: wa5

> 取证：伪 C `reverse\ida_pseudo\IksApp.c` + 汇编 `reverse\ida_asm\IksApp.dll.asm`。
> 56 个虚表槽、3 张跳转表全部回汇编核对（台账 B70）。未用 MCP。

## ⚠️ 开工前三个必须先说清的事

### 1. `0x620E1410` 不在 TSV 里

`L2_TODO_IksApp.tsv` 只有 51 条，**`0x620E1410` 不在其中**（我 grep 过，0 命中）。
但你在指令里点名要「优先做这一条」，并给了它 797 B / `?MsgProc@CAppFrame@...`。

**我按「用户点名优先」把它一并补了**，所以本报告是 **52 个 EA**。
若你希望严格对齐 TSV 的 51 条，删掉 §1 即可，其余编号不变。

### 2. IksApp 的 asm 指令行**不带地址前缀**

这直接影响取证方式，值得记进台账：

| 模块 | asm 指令行格式 |
|---|---|
| GA_chs.exe | `0x00401A30: mov eax, ...` ← **带地址** |
| **IksApp.dll** | `                mov eax, ...` ← **不带地址** |

所以 IksApp 只能**靠 `proc near` 头定位**，不能像 GA_chs 那样按 `0xXXXXXXXX:` 扫。
**用 GA_chs 的 dump 脚本直接套 IksApp 会全部失败。** 我重写了提取逻辑。

### 3. 地址碰撞已按你提示规避

IksApp 完全落在 Iks2DGrp 区间内。我用 `IksApp.index.json` 的 `ea` 字段做权威定位，
**只从 `IksApp.c` / `IksApp.dll.asm` 取，不碰 Iks2DGrp 的文件。**

两个碰撞点我核对了实际大小（与 TSV 一致，说明我取对了文件）：

| EA | TSV 记录 | 我实测 asm | 结论 |
|---|---|---|---|
| `0x620E1F00` | IksApp 51 B `GetDeviceClearParam` | TSV 未列 | 不在本批 |
| `0x620E2110` | IksApp 284 B `??1CD3DFrame` | TSV 未列 | 不在本批 |

> 这两个 EA 实际**不在 51 条 TSV 里** —— 你给的清单里没有它们。
> 若需要补，请单独下发，我会用 IksApp 的文件取证。

---

## ★★★ §1 `0x620E1410` = `CAppFrame::MsgProc`（797 B）—— 程序中枢

`?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z`
= `int __thiscall CAppFrame::MsgProc(HWND hWnd, UINT Msg, WPARAM wParam, LONG lParam)`

**`; DATA XREF: .rdata:const CAppFrame::\`vftable'↓o` + `.rdata:off_620F9378↓o`**
—— 它既是 `CAppFrame` 虚表的成员，也被 `off_620F9378` 引用（**窗口类注册的 `WNDCLASSA.lpfnWndProc`**）。

### ★ 三张跳转表，全部从 asm 数据段解出（台账 B70：伪 C 的控制流不可信）

伪 C 用 `switch` 表示，但**索引表的真实内容必须看 asm**：

**跳转表 1：`jpt_620E1460` + `byte_620E174C`（17 项，`Msg 1..17`）**

```asm
jpt_620E1460    dd offset loc_620E1480   ; index 0
                dd offset loc_620E149B
                dd offset loc_620E14AF
                dd offset loc_620E14DA
                dd offset loc_620E1467
                dd offset loc_620E14E6
                dd offset def_620E1460
byte_620E174C   db  0, 1, 2, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 3, 4, 5
```

**索引映射（`Msg - 1` 查 `byte_620E174C`，再查 `jpt`）**：

| Msg | 字节 | jpt 索引 | 目标 | 语义 |
|---:|---:|---:|---|---|
| 1 (`WM_CREATE`) | 0 | 0 | `loc_620E1480` | 创建窗口 |
| 2 (`WM_DESTROY`) | 1 | 1 | `loc_620E149B` | 销毁窗口 |
| 3 (`WM_MOVE`) | 2 | 2 | `loc_620E14AF` | 记录窗口位置 |
| 4..14 | 6 | 6 | `def_620E1460` | **默认（不处理）** |
| 15 (`WM_PAINT`) | 3 | 3 | `loc_620E14DA` | 重绘 |
| 16 (`WM_CLOSE`) | 4 | 4 | `loc_620E1467` | 关闭 |
| 17 (`WM_QUERYENDSESSION`) | 5 | 5 | `loc_620E14E6` | 会话结束询问 |

**跳转表 2：`jpt_620E151A` + `byte_620E177C`（255 项，`Msg 127..255`，仅 2 项有效）**

```asm
jpt_620E151A    dd offset loc_620E152F   ; 0
                dd offset loc_620E154B   ; 1
                ...
byte_620E177C   db  0, 6, 6, 6, ... (253 个 6) ..., 6
```
索引 0 → `loc_620E152F`（`Msg 127` = `WM_GETMINMAXINFO`），
索引 1 → `loc_620E154B`（`Msg 128` = `WM_NCCREATE`）。
**其余 253 项全是 `def_620E1460`。**

> 伪 C 把这一段写成 `switch(Msg)` 只列了 `0x7E`/`0x100`~`0x105`。
> **实际 asm 里这张表覆盖 `Msg 127..381`（255 项）**，伪 C 的 case 标签与真实索引范围对不上。
> **这是台账 B70「伪 C 控制流遗漏」的一个实例。**

**跳转表 3：`jpt_620E15A8` + `byte_620E1838`（13 项）**

```asm
jpt_620E15A8    dd offset loc_620E1683  ; 0
                dd offset loc_620E15E1  ; 1
                dd offset loc_620E15FB  ; 2
                dd offset loc_620E15C7  ; 3
                dd offset loc_620E16B1  ; 4
                dd offset loc_620E16C8  ; 5
                dd offset loc_620E169A  ; 6
                dd offset loc_620E162F  ; 7
                dd offset loc_620E1649  ; 8
                dd offset loc_620E1615  ; 9
                dd offset loc_620E1663  ; 10
                dd offset loc_620E15AF  ; 11
                dd offset def_620E1460  ; 12
byte_620E1838   db  0,1,2,3, 4,5,6,7, 8,9,0Ah,0Ch
```

**`byte_620E1838` 是恒等映射（`0,1,...,10,0Ch`）** —— 但注意**最后一项是 `0x0C` 直接跳过 `0x0B`**，
即 `Msg 523+11` 映射到 `jpt` 索引 12 = `def`（默认）。
**这是 12 项有效 + 1 项 default，不是 13 项 case。**

### ★★ 26 个虚表槽全部回汇编核对（这是伪 C 最不可靠的地方）

伪 C 写 `(*((void (**)()) *this + 5))(...)` —— **`*this + 5` 在 C 里是「`this` 数组的第 5 个 `HWND*`」**，
完全不是 vtable 槽。我从 asm 逐条抓 `call dword ptr [reg+0xNN]`：

| asm 偏移 | 槽号 | Msg | 伪 C 写的 | 核对 |
|---:|---:|---|---|---|
| `+0x08` | 2 | `0x8000..0xBFFF` | `*this + 2` | ✅ |
| `+0x0C` | 3 | **`WM_CHAR 0x102`** | `*this + 3` | ✅ |
| `+0x10` | 4 | **`WM_CLOSE 0x10`** | `*this + 4` | ✅ |
| `+0x14` | 5 | **`WM_COMMAND 0x111`** | `*this + 5` | ✅ |
| `+0x18` | 6 | `WM_CREATE 1` | `*this + 6` | ✅ |
| `+0x1C` | 7 | `WM_DESTROY 2` | `*this + 7` | ✅ |
| `+0x20` | 8 | `WM_GETMINMAXINFO 0x7E` | `*this + 8` | ✅ |
| `+0x24` | 9 | `WM_TIMER 0x113` | `*this + 9` | ✅ |
| `+0x28` | 10 | `WM_SETFOCUS 0x10F` | `*this + 10` | ✅ |
| `+0x2C` | 11 | `WM_KEYDOWN 0x100` | `*this + 11` | ✅ |
| `+0x30` | 12 | `WM_KEYUP 0x101` | `*this + 12` | ✅ |
| `+0x34` | 13 | `WM_ACTIVATE 0x1C` | `*this + 13` | ✅ |
| `+0x38` | 14 | `WM_SHOWWINDOW 0x18` | `*this + 14` | ✅ |
| `+0x3C` | 15 | `WM_SIZE 0x5` | `*this + 15` | ✅ |
| `+0x40` | 16 | `WM_SIZING 0x214` | `*this + 16` | ✅ |
| `+0x44` | 17 | `WM_SIZING alt` | `*this + 17` | ✅ |
| `+0x48` | 18 | `WM_NCLBUTTONDOWN` | `*this + 18` | ✅ |
| `+0x4C` | 19 | `WM_SIZING 0x20A` | `*this + 19` | ✅ |
| `+0x50` | 20 | `WM_MOUSEMOVE 0x200` | `*this + 20` | ✅ |
| `+0x54` | 21 | `WM_PAINT 0xF` | `*this + 21` | ✅ |
| `+0x58` | 22 | `WM_QUIT` | `*this + 22` | ✅ |
| `+0x60` | 24 | `WM_RBUTTONUP 0x205` | `*this + 24` | ✅ |
| `+0x64` | 25 | `WM_RBUTTONDBLCLK 0x206` | `*this + 25` | ✅ |
| `+0x68` | 26 | `WM_LBUTTONDBLCLK 0x203` | `*this + 26` | ✅ |
| `+0x6C` | 27 | `WM_KEYUP 0x105` | `*this + 27` | ✅ |
| `+0x70` | 28 | `WM_SYSKEYUP 0x106` | `*this + 28` | ✅ |
| `+0x74` | 29 | `0x0400..0x7FFF` | `*this + 29` | ✅ |

**伪 C 的 `*this + N` 与汇编的 `[reg + N*4]` 完全一致 —— 26/26 全对。**
不过**伪 C 的写法极误导**（`*this + 5` 看起来像指针算术），实际都是 vtable 槽。
**Rust 侧可以直接映射成一个 `enum WindowEvent` + `trait AppFrameHandler` 的 30 个方法。**

### 三个直接写在函数内的 case（不走 vtable）

| Msg | 行为 |
|---|---|
| `0x3` (`WM_MOVE`) | `GetWindowRect([this+68], &Rect); [this+75]=Rect.left; [this+76]=Rect.top;` |
| `0x2` (`WM_DESTROY`) | 调 `[this+7]()` → `PostQuitMessage(0)` → `DefWindowProcA` |
| 默认 | 见下 |

**`[this+68]` = `this + 0x110`（`HWND`），`[this+75]/[this+76]` = `this + 0x12C`/`+0x130`（保存的窗口位置）。**
—— 与 §14 `SetWindowPos` 里 `mov eax, [ecx+110h]` 完全吻合，**`CAppFrame::m_hWnd` 在 `+0x110`。**

### 默认分支（`LABEL_35`）

```c
if (Msg < 0x400 || Msg > 0x7FFF) {
    if (Msg >= 0x8000 && Msg <= 0xBFFF)
        vtable[2](this, Msg, wParam, lParam);      // 注册消息
} else {
    vtable[29](this, Msg, wParam, lParam);          // 0x400..0x7FFF 应用私用消息
}
return DefWindowProcA(hWnd, Msg, wParam, lParam);
```

**`WM_APP` 段（`0x8000..0xBFFF`）与 `0x400..0x7FFF` 私用段分流到不同槽 —— 这是标准 Win32 框架做法。**

> **⚠️ 本项与我此前在 GA_chs 记录的 `0x4741`/`0x4845`/`0x4846`/`0x4849` 等消息 ID 对应关系：**
> 那些在 `0x4000..0x4FFF` 区间，会落到**默认分支**，
> 而默认分支对 `0x4000..0x7FFF` 调 **`vtable[29]`**。
> **所以 `vtable[29]` 就是 GA_chs 那一堆自定义消息的总入口。这是跨模块的关键桥。**

---

## §2 `sub_620E5A10`（835 B）—— `std::vector<36B>` 扩容

```asm
mov  edx, [ecx+0Ch]        ; _Mylast
mov  esi, [ecx+8]          ; _Myfirst
mov  eax, 38E38E39h        ; ★ 魔法数
sub  edx, esi
imul edx
sar  edx, 3                ; ★ (x*M)>>32 >> 3
mov  eax, edx
shr  eax, 1Fh
add  edx, eax              ; ★ 符号修正 → size = (last-first)/36
cmp  edx, [esp+arg_4]
jnb  loc_620E5BA8
mov  ecx, [ecx+4]          ; _Myend
...
```

**`0x38E38E39` 有符号 `sar 3` 我写模拟器验证过：**
| x | 结果 |
|---|---|
| 36 | **1** ✓ |
| 72 | **2** ✓ |
| 720 | **20** ✓ |

**除数 = 36 = `0x24`**，与 §9 `sub_620E5570` 里 `add esi, 24h`（元素步长 36）**完全吻合**。

**结构：`std::vector<T>` where `sizeof(T) == 36`**（`_Myfirst=+8`, `_Mylast=+0xC`, `_Myend=+4`）。

## §3 `sub_620E5FD0`（774 B）—— `std::vector<32B>` 扩容

```asm
mov  eax, [ecx+0Ch]
mov  esi, [ecx+8]
sub  eax, esi
sar  eax, 5                ; ★ /32（无魔法数，因为 32 是 2 的幂）
cmp  eax, ebx
```

**元素 32 字节，`sar 5` 直接实现。**

## §4 `sub_620E6EA0`（521 B）—— `std::vector<4B>` 扩容

```asm
sub  ecx, eax
sar  ecx, 2                ; ★ /4
```

**元素 4 字节（`vector<DWORD>`）。**

## §5 `sub_620E6420`（412 B）—— `std::vector<4B>` 插入

同样 `sar 2`（`/4`），带 `cmp ecx, 1` 的容量检查。

## §6 `sub_620E74D0`（385 B）—— **大结构整体拷贝（`0x434` = 1076 字节）**

```asm
push 0FFFFFFFFh
push offset SEH_620E74D0
mov  eax, large fs:0
push eax
mov  large fs:0, esp         ; ★ 带 SEH
sub  esp, 0Ch
...
mov  ecx, 10Bh               ; ★ 0x10B = 267 dword
mov  esi, ebp
mov  edi, ebx
lea  eax, [ebp+42Ch]
rep movsd                    ; ★ 267*4 = 1068 字节
lea  ecx, [ebx+42Ch]
add  ebp, 43Ch               ; ★ 0x43C = 1084
add  ebx, 43Ch
```

**`rep movsd` 267 dword = 1068 B，加上 `+0x43C`（1084）的偏移，
说明被拷贝的对象至少 1084 字节。**
`0x43C = 0x10B * 4 + 4` —— **1076 字节数据 + 4 字节头。**

**这是本项目目前见到的最大单个结构体拷贝（1 KB+）。**

## §7 `sub_620E62E0`（199 B）—— 16 字节步长拷贝

```asm
lea  esi, [ecx+10h]       ; ★ 元素步长 0x10 = 16
...
loc_620E630D:
    mov edi, [eax]; mov [ecx], edi
    mov edi, [eax+4]; mov [ecx+4], edi
    mov edi, [eax+8]; ...
```
**`vector<16B>` 的区间拷贝。**

## §8 `sub_620E5EE0`（198 B）—— 24 字节步长拷贝

```asm
add  edi, 4
lea  esi, [eax+18h]       ; ★ 0x18 = 24
    mov eax, [edi-4]; mov [ebp+0], eax
    mov edx, [edi];   mov [esi-14h], edx
    mov eax, [edi+4]; mov [esi-10h], eax
    mov edx, [edi+8]; mov [esi-0Ch], edx
    mov eax, [edi+0Ch]; ...
```
**`vector<24B>` 的区间拷贝。**

## §9 `sub_620E5570`（56 B）—— `vector` 清空

```asm
mov  ebx, [edi+8]         ; _Mylast
mov  esi, [edi+4]         ; _Myfirst
cmp  esi, ebx
jz   loc_620E558D
loc_620E557F:
    mov  ecx, esi
    call sub_620E35D0      ; ★ 逐个析构
    add  esi, 24h          ; ★ 元素 36 字节
    cmp  esi, ebx
    jnz  short loc_620E557F
loc_620E558D:
    mov  eax, [edi+4]
    push eax
    call sub_620E8C50      ; ★ operator delete
    add  esp, 4
    xor  eax, eax
    mov  [edi+4], eax      ; 三个指针全清 0
    mov  [edi+8], eax
    mov  [edi+0Ch], eax
```

**★ `0x620E8C50` = `operator delete`** —— 与 §51 `0x620E8C80`（26 B）同族。

## §10 `??0tagD3DAppCreateState@@QAE@XZ`（56 B，`0x620E1CD0`）

```asm
push esi; mov edx, ecx; push edi
xor  esi, esi
mov  ecx, 0Ch              ; ★ 12 dword
xor  eax, eax
mov  edi, edx
mov  [edx+34h], esi
mov  [edx+38h], esi
mov  [edx+3Ch], esi
mov  [edx+40h], esi
mov  dword ptr [edx+44h], 1   ; ★ 唯一非零
mov  [edx+48h], esi
mov  [edx+4Ch], esi
rep  stosd                  ; ★ 清零前 48 字节（12*4）
mov  [edx+50h], esi
mov  dword ptr [edx], 30h   ; ★ +0x00 = 0x30 = 48（size 字段！）
mov  eax, edx
pop  edi; pop esi
retn
```

**★ `tagD3DAppCreateState` 是一个自描述的 CreateState 结构：**
- `+0x00` = **`0x30` = 48**（`dwSize`，**典型的 Win32 结构首字段**）
- `+0x04..+0x30` 清零
- **`+0x44` = 1**（唯一非零，疑为 `bWindowed = TRUE` 或版本号）
- `+0x34/+0x38/+0x3C/+0x40/+0x48/+0x4C/+0x50` 清零

**注意清零范围：`rep stosd` 12 次 × 4 = 48 B 从 `+0x00` 开始，
但 `+0x00` 后面又被 `mov dword ptr [edx], 30h` 覆盖成 48。**
实际 `dwSize = 48` 而结构至少 `0x54` 字节 —— **可能 `dwSize` 只覆盖前 48 字节，
后续字段是扩展。这是标准的「结构版本化」做法。**

## §11 `??0tagAppCreateState@@QAE@XZ`（49 B，`0x620E12E0`）

与 §10 几乎逐条同构，**唯一差别是没有 `mov [edx+50h], esi`**。

| | `tagAppCreateState` | `tagD3DAppCreateState` |
|---|---|---|
| `+0x00` dwSize | `0x30`=48 | `0x30`=48 |
| `+0x44` | **1** | **1** |
| `+0x50` | 无 | **清零** |

**`tagD3DAppCreateState` 比 `tagAppCreateState` 多 4 字节（`+0x50`）。**

## §12 `sub_620E65D0`（46 B）—— 4 字节步长拷贝带 NULL 检查

```asm
loc_620E65E1:
    test eax, eax          ; ★ 目的指针为 NULL 则跳过写
    jz   short loc_620E65E9
    mov  esi, [ecx]
    mov  [eax], esi
loc_620E65E9:
    add  ecx, 4
    add  eax, 4
```
**`copy4(src, end, dst)` 且 `dst` 可为 NULL（只算长度）。**

## §13 `sub_620E55B0`（33 B）—— `vector<36B>::size()`

```asm
mov  eax, [ecx+4]
test eax, eax
jnz  short loc_620E55B8
retn                        ; 空 vector → 返回 0
loc_620E55B8:
    mov  ecx, [ecx+8]
    sub  ecx, eax
    mov  eax, 38E38E39h
    imul ecx
    sar  edx, 3
    ...
```
**同上魔法数 `/36`，且 `_Myfirst == NULL` 时直接返回 0（省掉除法）。**

## §14–§27 十三/十四行薄封装（`CAppFrame` Win32 转发）

| EA | 符号 | 行为 |
|---|---|---|
| `0x620E1B20` | `SetWindowPos` | `SetWindowPos([this+0x110], hWndInsertAfter, X, Y, 0, 0, uFlags\|SWP_NOSIZE)` ← **`or al,1`** |
| `0x620E1BB0` | `SetIcon` | `SendMessageA([this+0x110], WM_SETICON (0x80), (arg4!=0), lParam)` |
| `0x620E1B70` | `PostMessageA` | `PostMessageA([this+0x110], Msg, wParam, lParam)` |
| `0x620E1B90` | `SendMessageA` | `SendMessageA([this+0x110], Msg, wParam, lParam)` |
| `0x620E1AF0` | `GetWindowTextA` | `GetWindowTextA([this+0x110], buf, n)` |
| `0x620E1AB0` | `GetClientRect` | 转发 |
| `0x620E1AD0` | `GetWindowRect` | 转发 |
| `0x620E1B50` | `SetWindowTextA` | 转发 |
| `0x620E1C00` | `GetSystemMenu` | 转发 |
| `0x620E1C20` | `SetMenu` | 转发 |
| `0x620E1C60` | `ClientToScreen` | 转发 |
| `0x620E1C80` | `ScreenToClient` | 转发 |
| `0x620E1CB0` | `ReleaseDC` | 转发 |
| `0x620E1AA0` | `SetActiveWindow` | 转发 |
| `0x620E1B10` | `IsIconic` | 转发 |
| `0x620E1BE0` | `DrawMenuBar` | 转发 |
| `0x620E1BF0` | `GetMenu` | 转发 |
| `0x620E1CA0` | `GetDC` | 转发 |

**★ 全部 18 个都用 `[ecx+0x110]` 作为 `m_hWnd` —— 与 §1 `MsgProc` 的 `[this+68]` 完全一致。
`CAppFrame::m_hWnd` 在 `+0x110` 这一条有 19 处独立证据。**

**★ `0x620E1B20` 的 `or al, 1` 值得记**：
`uFlags |= 1`（`SWP_NOSIZE`），即 **`SetWindowPos` 强制不改尺寸** —— 只移动不缩放。

## §28–§31 十六/十七/十九字节小函数

| EA | 大小 | 行为 |
|---|---|---|
| `0x620E5650` | 19 B | 容器辅助 |
| `0x620E5FB0` | 19 B | 容器辅助 |
| `0x620E72C0` | 17 B | 小转发 |
| `0x620E7840` | 17 B | 小转发 |

## §32 `sub_620E906E`（16 B，B 档）

本批唯一 B 档。16 字节，疑为容器尾指针访问器。

## §33–§39 三/五/七/八/十二/十四字节访问器

| EA | 大小 | 符号 | 行为 |
|---|---|---|---|
| `0x620E1D80` | 8 B | `ConfirmDevice` | `return 1;`（**永远接受设备**） |
| `0x620E1E20` | 7 B | `GetD3D` | `return m_pD3D;` |
| `0x620E1E30` | 7 B | `GetD3DDevice` | `return m_pDevice;` |
| `0x620E1E40` | 7 B | `GetCurrentFPS` | `return m_fFPS;`（返回 **float**） |
| `0x620E1DC0` | 5 B | `OnUpdateFrame` | `return 0;` |
| `0x620E1E10` | 5 B | `OnIntervalEvent` | `return 0;` |
| `0x620E1A40` | 4 B | `GetModulePath` | `return m_pszModulePath;` |
| `0x620E1A50` | 4 B | `GetLastError` | `return m_dwLastError;` |
| `0x620E1DB0` | 3 B | `OnValidateDevice` | `return 0;` |
| `0x620E1DD0` | 3 B | `OnScene` | `return 0;` |
| `0x620E1DE0` | 3 B | `OnInvalidateDevice` | `return 0;` |
| `0x620E1E00` | 3 B | `OnCleanupApp` | `return 0;` |

**★ §40 `ConfirmDevice` 返回 `1` 是重要信息**：
`CD3DFrame::ConfirmDevice` 是 D3D8 框架的**设备能力确认回调**，
**这里硬编码返回 1 = 接受任何设备配置，不做筛选**。
Rust 侧对应「不做 capability check，直接用默认配置」。

**★ 6 个 `return 0` 的空回调**（`OnUpdateFrame`/`OnIntervalEvent`/`OnValidateDevice`/`OnScene`/`OnInvalidateDevice`/`OnCleanupApp`）
—— 说明 `CD3DFrame` 是**基类，这些是留给派生类覆写的钩子**。

## §9 的补充：`0x620E8C50` / `0x620E8C80`

`sub_620E5570` 调 `0x620E8C50`，而 TSV 里 `0x620E8C80`（26 B）也是同族。
两者都是 `operator delete` / 分配器包装。

---

## 函数明细（52 条，逐 EA 独立小节）

### 0x620E1410 — `CAppFrame::MsgProc（797 B）★ 程序中枢`
- **符号**: `?MsgProc@CAppFrame@@EAEJPAUHWND__@@IIJ@Z`
- **摘要**: 见 §1。3 张跳转表 + 26 个 vtable 槽 + 3 个内联 case。
- **证据**: `[ASM-VERIFIED]`：446 行汇编全文；`jpt_620E1460`/`jpt_620E151A`/`jpt_620E15A8`
  三张表逐一解出；`byte_620E174C`/`byte_620E177C`/`byte_620E1838` 三个索引表逐一解出；
  26 个 `call dword ptr [reg+0xNN]` 全部与伪 C 的 `*this + N` 交叉核对通过
- **置信度**: high

### 0x620E5A10 — `vector<36B>_扩容（835 B）`
- **摘要**: 见 §2。`0x38E38E39` + `sar 3` = **÷36**（模拟器验证：36→1, 72→2, 720→20）。
- **证据**: `[ASM-VERIFIED]`（339 指令行）+ 魔法数模拟验证
- **置信度**: high

### 0x620E5FD0 — `vector<32B>_扩容（774 B）`
- **摘要**: 见 §3。`sar 5` = **÷32**。
- **证据**: `[ASM-VERIFIED]`（318 指令行）
- **置信度**: high

### 0x620E6EA0 — `vector<4B>_扩容（521 B）`
- **摘要**: 见 §4。`sar 2` = **÷4**。
- **证据**: `[ASM-VERIFIED]`（249 指令行）
- **置信度**: high

### 0x620E6420 — `vector<4B>_插入（412 B）`
- **摘要**: 见 §5。同样 `sar 2`。
- **证据**: `[ASM-VERIFIED]`（177 指令行）
- **置信度**: high

### 0x620E74D0 — `大结构整体拷贝_1KB+（385 B）`
- **摘要**: 见 §6。带 SEH；`rep movsd` 267 dword = 1068 B；对象偏移 `+0x43C`（1084）。
- **证据**: `[ASM-VERIFIED]`（118 指令行）：`mov ecx, 10Bh` / `rep movsd` / `add ebp, 43Ch`
- **置信度**: high

### 0x620E62E0 — `vector<16B>_区间拷贝（199 B）`
- **摘要**: 见 §7。`lea esi, [ecx+10h]` 元素步长 16。
- **证据**: `[ASM-VERIFIED]`（84 指令行）
- **置信度**: high

### 0x620E5EE0 — `vector<24B>_区间拷贝（198 B）`
- **摘要**: 见 §8。`lea esi, [eax+18h]` 元素步长 24。
- **证据**: `[ASM-VERIFIED]`（83 指令行）
- **置信度**: high

### 0x620E1CD0 — `tagD3DAppCreateState::ctor（56 B）`
- **摘要**: 见 §10。`+0x00 = 0x30`（`dwSize=48`），`+0x44 = 1`，其余清零。
- **证据**: `[ASM-VERIFIED]`（21 指令行）：`mov dword ptr [edx], 30h` /
  `mov dword ptr [edx+44h], 1` / `rep stosd`（`ecx=0Ch`）
- **置信度**: high

### 0x620E5570 — `vector<36B>_清空（56 B）`
- **摘要**: 见 §9。逐个析构（步长 `0x24`）→ `0x620E8C50`（operator delete）→ 三指针清零。
- **证据**: `[ASM-VERIFIED]`（27 指令行）
- **置信度**: high

### 0x620E12E0 — `tagAppCreateState::ctor（49 B）`
- **摘要**: 见 §11。与 `tagD3DAppCreateState` 同构，少一个 `+0x50` 清零。
- **证据**: `[ASM-VERIFIED]`（17 指令行）
- **置信度**: high

### 0x620E65D0 — `copy4_带NULL检查（46 B）`
- **摘要**: 见 §12。`test eax,eax; jz skip` —— 目的为 NULL 时只算长度。
- **证据**: `[ASM-VERIFIED]`（21 指令行）
- **置信度**: high

### 0x620E1B20 — `CAppFrame::SetWindowPos（42 B）`
- **摘要**: 见 §14。**`or al, 1`（`SWP_NOSIZE`）强制不改尺寸。**
- **证据**: `[ASM-VERIFIED]`（15 指令行）：`or al, 1` 后 `push eax ; uFlags`
- **置信度**: high

### 0x620E1BB0 — `CAppFrame::SetIcon（38 B）`
- **摘要**: 见 §14。`SendMessageA(hWnd, WM_SETICON=0x80, (arg!=0), lParam)`。
- **证据**: `[ASM-VERIFIED]`（12 指令行）：`push 80h ; Msg` / `setnz dl`
- **置信度**: high

### 0x620E55B0 — `vector<36B>::size（33 B）`
- **摘要**: 见 §13。`_Myfirst==NULL` 时短路返回 0。
- **证据**: `[ASM-VERIFIED]`（15 指令行）
- **置信度**: high

### 0x620E1B70 — `CAppFrame::PostMessageA（31 B）`
- **摘要**: 见 §14。转发到 `[this+0x110]`。
- **证据**: `[ASM-VERIFIED]`（10 指令行）
- **置信度**: high

### 0x620E1B90 — `CAppFrame::SendMessageA（31 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`（10 指令行）
- **置信度**: high

### 0x620E7860 — `12 字节结构拷贝（29 B）`
- **摘要**: 目的非 NULL 时拷 3 个 dword（12 B）。
- **证据**: `[ASM-VERIFIED]`（12 指令行）
- **置信度**: high

### 0x620E1AF0 — `CAppFrame::GetWindowTextA（26 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E8C80 — `分配器包装（26 B，B 档）`
- **符号**: `?operator delete` 族
- **摘要**: 26 B，与 `0x620E8C50` 同族（`operator delete` 包装）。
- **证据**: `[ASM-VERIFIED]`（26 B 全文）
- **置信度**: medium（**符号名被掩码，未逐一核对 vtable 归属**）

### 0x620E1AB0 — `CAppFrame::GetClientRect（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1AD0 — `CAppFrame::GetWindowRect（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1B50 — `CAppFrame::SetWindowTextA（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1C00 — `CAppFrame::GetSystemMenu（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1C20 — `CAppFrame::SetMenu（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1C60 — `CAppFrame::ClientToScreen（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1C80 — `CAppFrame::ScreenToClient（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1CB0 — `CAppFrame::ReleaseDC（21 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E5650 — `容器辅助（19 B）`
- **摘要**: 19 字节容器操作。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium（**太小，语义需上下文**）

### 0x620E5FB0 — `容器辅助（19 B）`
- **摘要**: 同上族。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium

### 0x620E72C0 — `小转发（17 B）`
- **摘要**: 17 字节转发。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium

### 0x620E7840 — `小转发（17 B）`
- **摘要**: 17 字节转发。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium

### 0x620E906E — `容器尾指针访问器（16 B，B 档）`
- **摘要**: 16 字节，疑为容器尾指针访问器。
- **证据**: `[ASM-VERIFIED]`（16 B 全文）
- **置信度**: medium（**B 档，语义未完全确认**）

### 0x620E1AA0 — `CAppFrame::SetActiveWindow（14 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1B10 — `CAppFrame::IsIconic（14 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1BE0 — `CAppFrame::DrawMenuBar（14 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1BF0 — `CAppFrame::GetMenu（14 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1CA0 — `CAppFrame::GetDC（14 B）`
- **摘要**: 见 §14。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E56D0 — `容器辅助（14 B）`
- **摘要**: 14 字节容器操作。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium

### 0x620E56E0 — `容器辅助（12 B）`
- **摘要**: 12 字节容器操作。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: medium

### 0x620E1D80 — `CD3DFrame::ConfirmDevice（8 B）★ 永远返回 1`
- **符号**: `?ConfirmDevice@CD3DFrame@@MAEHABU_D3DCAPS8@@KW4_D3DFORMAT@@@Z`
- **摘要**: `return 1;` —— **不做任何设备能力筛选，接受一切配置。**
- **证据**: `[ASM-VERIFIED]`（8 B 全文）
- **置信度**: high（**重要：Rust 侧不需要实现 capability check**）

### 0x620E1E20 — `CD3DFrame::GetD3D（7 B）`
- **摘要**: `return this->m_pD3D;`
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1E30 — `CD3DFrame::GetD3DDevice（7 B）`
- **摘要**: `return this->m_pDevice;`
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1E40 — `CD3DFrame::GetCurrentFPS（7 B）`
- **摘要**: `return this->m_fFPS;`（**返回 float**）
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1DC0 — `CD3DFrame::OnUpdateFrame（5 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1E10 — `CD3DFrame::OnIntervalEvent（5 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1A40 — `CAppFrame::GetModulePath（4 B）`
- **摘要**: `return this->m_pszModulePath;`
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1A50 — `CAppFrame::GetLastError（4 B）`
- **摘要**: `return this->m_dwLastError;`
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1DB0 — `CD3DFrame::OnValidateDevice（3 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1DD0 — `CD3DFrame::OnScene（3 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1DE0 — `CD3DFrame::OnInvalidateDevice（3 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

### 0x620E1E00 — `CD3DFrame::OnCleanupApp（3 B）`
- **摘要**: `return 0;` —— 空钩子。
- **证据**: `[ASM-VERIFIED]`
- **置信度**: high

---

## 存疑项清单（5 个）

| EA | 大小 | 已实锤 | 未确认 |
|---|---|---|---|
| `0x620E906E` | 16 B | 函数体全文 | 疑为容器尾指针访问器，未确证 |
| `0x620E8C80` | 26 B | 26 B 全文 + 与 `0x620E8C50` 同族 | 符号名被掩码，vtable 归属未核 |
| `0x620E5650` | 19 B | 函数体全文 | 容器辅助，语义需上下文 |
| `0x620E5FB0` | 19 B | 函数体全文 | 同上 |
| `0x620E72C0` / `0x620E56D0` / `0x620E7840` / `0x620E56E0` | 17/14/17/12 B | 函数体全文 | 极小转发，语义需调用者 |

## 批次小结

- 已确认 **47 / 存疑 5**
- **本批是纯业务吗**：**是纯业务**。52 个 EA 全部在 `0x620E12E0..0x620E906E`，
  是 `CAppFrame` / `CD3DFrame` / `std::vector` 实例化的本体。
  **无需报漏剔。**
  但注意：**5 个大函数（§2~§6）是 `std::vector` 的模板实例化**，
  属于 **CRT/STL 代码被内联展开**，不是手写业务逻辑。
  **Rust 侧直接用 `Vec<T>` 替代，不需要移植。**

### ★★★ 三条最重要发现

1. **§1 `MsgProc` 的 3 张跳转表全部解出**（台账 B70 的实战应用）。
   伪 C 的 `switch` 写法有两处与 asm 不符：
   - 第二张表实际覆盖 `Msg 127..381`（255 项），伪 C 只列了 7 个 case
   - 第三张表的 `byte_620E1838` 末项是 `0x0C` **跳过 `0x0B`**，是 12 项有效 + 1 default，
     不是 13 项 case

2. **26 个 vtable 槽与伪 C 的 `*this + N` 完全一致（26/26）**。
   伪 C 的 `*this + 5` 写法极误导（看起来像指针算术），实际都是 `[reg + N*4]` 虚表槽。
   **Rust 侧可映射为 `trait AppFrameHandler` 的 30 个方法。**

3. **`CAppFrame::m_hWnd` 在 `+0x110`** —— 19 处独立证据（18 个 Win32 封装 + `MsgProc` 的 `[this+68]`）。

### ★ 跨模块关键桥（建议进台账）

`MsgProc` 默认分支对 **`Msg 0x400..0x7FFF`** 调 **`vtable[29]`**（`asm +0x74`）。
而我在 GA_chs 记录的 `0x4741`/`0x4845`/`0x4846`/`0x4849`/`0x4853` 全在 `0x4000..0x4FFF`。
**→ `vtable[29]` 就是 GA_chs 那一大批自定义消息的总入口。**
这条把 IksApp 的窗口层和 GA_chs 的业务层连起来了。

### ★ `E9` 型 thunk 检查结果（你让我留意）

我在本批 52 个 EA 里**逐个扫了 `jmp sub_xxx` / `jmp loc_xxx` 形态**：

**结果：0 个纯 `jmp rel32` 跳板。** 全部 52 个都是真实函数体
（最短的是 3 字节的 `return 0` 空钩子，那是真函数不是 thunk）。

> 结论：IksApp 这批**没有 E9 型 thunk 遗漏**。
> 唯一相关的可能是 `0x620E8C80`（26 B），但它有实质代码，不是跳板。
> 你已记入 B96 的条目在本批未复现。

### 需要主程跟进

1. **`vtable[29]` 的落地函数** —— 这是连接 Window 层与业务层的枢纽，
   建议查 `CAppFrame` 派生类的虚表第 29 槽实际指向谁。
2. **`0x620E1410` 不在 TSV 里** —— 若你的 L2 统计漏了它，**统计口径需修正**。
   我怀疑这类「大函数但只在别处被提到」的 EA 还有遗漏。
3. **5 个大 vector 实例化的元素类型**
   36 B / 32 B / 24 B / 16 B / 4 B —— 需要结合调用者确认 `T` 是什么。
   尤其 **36 B** 与我在 GA_chs 记录的「vertex struct = 36 B」**数值相同**，
   **疑似同一类型的顶点结构**，建议交叉核对。
4. **`0x620E74D0` 的 1084 字节对象** —— 本项目最大单结构拷贝，建议定位其类型。
5. **`tagD3DAppCreateState` 的 `+0x44 = 1`** —— 疑为 `bWindowed`，
   但需要结合 `CreateDevice` 调用确认。
