# L3 终补 · IksApp 16 个 EA（RLE 解码器 + PE 头解析 + 自定义堆块解析）(L3-IksApp)

- 模块: **IksApp**（EA 范围 `0x620E1000..0x620F606E`）
- 处理函数数: **16**
- 已确认: 13 / 存疑: 3
- 完成时间: 2026-12-08T17:45:00+09:00
- 执行者: wa5

> 取证：伪 C `reverse\ida_pseudo\IksApp.c` + 汇编 `reverse\ida_asm\IksApp.dll.asm`。
> **本批 16/16 都有独立 `proc near` 头与 asm 全文**，全部回汇编核对（台账 B70）。未用 MCP。

## ⚠️ 一个必须先说的取证陷阱

**`IksApp.index.json` 在 `0x620E72xx` / `0x620EB8xx` / `0x620E1Axx` 一带索引错位严重。**

举例：查 `0x620E7240`（`sub_620E7240`，37 B 的 `copy4` 循环），
索引返回的伪 C 内容却是 **`_mtdeletelocks()` / `TlsFree(dwTlsIndex)`** —— 完全无关。
`0x620E1A30` 返回的是 `sub_620E8C20(32 * v10)` 的分配循环。

**根因**：这些 EA 是 IDA 在**函数中间切出的块**（`sub_620E7240` 的 `proc near` 存在，
但伪 C 里它被合进了更大的函数）。索引的 `line` 字段指向了**包含它的那个大函数的起始行**。

**处理**：本批一律**以 asm 为准**，伪 C 只用来交叉验证语义；
伪 C 与 asm 冲突时**采信 asm**。这是台账 B70 的又一次实战。

---

## ★★ §1 `sub_620ED026`（292 B）—— **零游程标记写入器（RLE 编码端）**

这是本批最复杂的函数。伪 C 有一句写得很清楚：

```c
return 16 * (int)v8 - 15 * a1;
```

**`16*x - 15*base` 是 `base + 16*(x - base)` 的展开 —— x86 编译器把「以 16 为步长的索引」**
优化成了 `shl eax,4; imul ecx,0Fh; sub`。对应 asm 尾部：

```asm
loc_620ED139:
    imul ecx, 0Fh        ; ★ ecx = base * 15
    shl  eax, 4          ; ★ eax = ptr * 16
    sub  eax, ecx        ; ★ 16*ptr - 15*base
```

### 参数结构（`a1` = 一个 256 字节的「块描述符」）

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x00` | `_Next` 当前写指针 | `mov edi, [ecx]` |
| `+0x04` | `_Count` 剩余计数 | `mov esi, [ecx+4]` |
| `+0x08` | 内联缓冲起点 | `lea eax, [ecx+8]` |
| `+0xF8` | 缓冲终点（`256-8`） | `lea ebx, [ecx+0F8h]` |

**`+0xF8 = 248`，`248 + 8 = 256` → 这是 256 字节的块，前 8 字节是控制头。**

### 核心逻辑

```c
// 快路径：剩余计数够
if (count >= n) {
    *ptr = (BYTE)n;
    if (ptr + n >= limit) { count = 0; ptr = buf; }     // 回卷
    else                   { ptr += n; count -= n; }
    return 16 * (ptr + 8) - 15 * base;                   // ★ 返回 (ptr+8) 的 16 字节索引
}

// 慢路径：扫描已有的零游程
cur = ptr + count;
if (*cur) start = cur;
while (...) {
    if (*p) { p += *p; }        // ★ 非零字节 = 跳转长度（游程跳过编码）
    else {
        q = p + 1; len = 1;
        while (!*q) { ++q; ++len; }   // ★ 统计连续零个数
        if (len >= n) {               // 找到足够长的零游程
            *p = (BYTE)n;
            ... return 16 * (p+8) - 15 * base;
        }
        remain -= len;
        if (remain < n) return 0;
        p = q;
    }
}
return 0;
```

**★ 三条关键语义**：
1. **写 `*ptr = (BYTE)n`** —— 用单字节记录「跳过 n 字节」
2. **非零字节本身就是跳转长度**（`movzx esi, bl; add eax, esi`）
3. **返回 `(ptr+8) * 16 - base * 15`** —— 16 字节对齐的槽位索引

**这是「稀疏数组 / 脏块标记」的编码端**，不是通用 RLE。
每个 256 字节块用 1 字节记录跳过量，**典型的游戏资源差分/脏区压缩**。

## ★★ §2 `sub_620ED14A`（169 B）—— 同族的**参数调整端**

```c
v5 = (a1 + 8 * ((a2 - *(a1+16)) >> 12) + 24);   // ★ 块索引：(addr - base) >> 12 = /4096
if (v4 > a4) {           // 缩短
    *a3 = a4;
    *v5 += v4 - a4;
    v5[1] = 241;          // ★ 0xF1
    return 1;
}
if (v4 < a4) {           // 延长
    // 逐字节检查 a3[a4] 之前的字节是否全零
    ...
    *v5 += v4 - a4;
    return 1;
}
```

**`>> 12` = 除以 4096 = 每个块 4 KB。**
`v5[1] = 241 (0xF1)` 是**块状态标记**。

**与 §3 `sub_620ECDD9` 的 `v3[1] = 241` 完全一致 —— `0xF1` 是"块已修改"标记。**

## ★★ §3 `sub_620ECDD9`（69 B）—— 块标记 + 全局计数器

```asm
mov  eax, [esp+arg_0]        ; 堆对象
mov  ecx, [esp+arg_4]
sub  ecx, [eax+10h]          ; ★ addr - base
sar  ecx, 0Ch                ; ★ >> 12 = /4096
lea  eax, [eax+ecx*8+18h]    ; ★ 块描述符 = base + idx*8 + 0x18
mov  ecx, [esp+arg_8]
movzx edx, byte ptr [ecx]
add  [eax], edx              ; ★ 累加
and  byte ptr [ecx], 0       ; ★ 原字节清零
cmp  dword ptr [eax], 0F0h   ; ★ 到 240 了？
mov  dword ptr [eax+4], 0F1h ; ★ 标记 0xF1
jnz  short locret
inc  dword_620FEF3C          ; ★ 全局计数器
cmp  dword_620FEF3C, 20h     ; ★ == 32？
jnz  short locret
push 10h
call sub_620ECCC0            ; ★ 触发整理（参数 16）
```

**★ 三个 magic number：**
- **`0xF0` = 240** —— 块容量阈值（`0x100 - 0x10` = 256-16，留 16 字节余量）
- **`0xF1` = 241** —— 块状态「已修改」
- **`32`** —— 全局计数器阈值，满 32 个脏块触发 `sub_620ECCC0(16)`

**`dword_620FEF3C` 是全局脏块计数，到 32 就整理。这是 GC / 压缩触发机制。**

## ★ `sub_620ECD82`（87 B）—— **自定义堆的地址→块反查**

```asm
mov  edx, offset off_620FB790     ; ★ 堆块环形链表头
loc_620ECD8E:
    cmp  eax, [ecx+10h]           ; addr <= block.start ?
    jbe  next
    cmp  eax, [ecx+14h]           ; addr <  block.end ?
    jb   found
next:
    mov  ecx, [ecx]               ; next
    cmp  ecx, edx
    jz   fail                     ; 回到头 = 遍历完
found:
    test al, 0Fh                  ; ★ 地址必须 16 字节对齐
    jnz  fail
    and  esi, 0FFFh               ; ★ 低 12 位
    cmp  esi, 100h                ; ★ 必须 >= 0x100
    jb   fail
    *out1 = ecx                   ; 块指针
    *out2 = eax & 0xF000          ; ★ 高 4 位
    return ((eax - (eax & 0xF000) - 0x100) >> 4) + (eax & 0xF000) + 8;
```

**结构（每个堆块描述符）：**
| 偏移 | 含义 |
|---|---|
| `+0x00` | 链表 next |
| `+0x10` | 块起始地址 |
| `+0x14` | 块结束地址 |

**★ 这是自定义 allocator 的 `addr → block` 反查**，
与我在 GA_chs 记录的 `0x491090`（11 档 size-class pool）+ `0x403140`（raw malloc）
是**完全不同的第三套分配器**。

**⚠️ 这是本项目发现的第 3 套独立内存管理：**
1. GA_chs `0x403140` / `0x403300`（raw malloc/free 包装）
2. GA_chs `0x491090`（11 档 size-class pool）+ `0x491430`（free）+ `0x491500`（pool 释放）
3. **IksApp `off_620FB790` 环形块堆（本批 §1~§4）**

**Rust 侧如果混用会崩溃 —— 这条必须进台账。**

## ★ `sub_620EB871`（45 B）—— **PE 头解析（读子系统版本）**

```asm
push 0                       ; lpModuleName = NULL → 当前进程
and  dword ptr [esi], 0      ; 输出清零
call ds:__imp_GetModuleHandleA
cmp  word ptr [eax], 5A4Dh   ; ★ 'MZ' (0x5A4D)
jnz  fail
mov  ecx, [eax+3Ch]          ; ★ e_lfanew（PE 头偏移）
test ecx, ecx
jz   fail
add  eax, ecx                ; eax = PE header
mov  cl, [eax+1Ah]           ; ★ PE+0x1A = MajorSubsystemVersion
mov  [esi], cl
mov  al, [eax+1Bh]           ; ★ PE+0x1B = MinorSubsystemVersion
mov  [esi+1], al
```

**★ `0x5A4D` = `'MZ'`（DOS 签名），`[eax+0x3C]` = `e_lfanew`。**

**`PE + 0x1A` / `+0x1B` 是 `IMAGE_OPTIONAL_HEADER.MajorSubsystemVersion` / `MinorSubsystemVersion`**
（因为 `PE` 签名 4 字节 + `IMAGE_FILE_HEADER` 20 字节 = 0x18，`OptionalHeader` 从 `+0x18` 开始，
`MajorSubsystemVersion` 在 `OptionalHeader + 0x02`）。

**输出 2 字节：`[0]=Major`, `[1]=Minor`。**

**用途推测**：检查系统版本决定是否启用某些 API（如 `SetLayeredWindowAttributes` 需 Win2000+）。
**Rust 侧不需要 —— 现代 Windows 全部满足。**

## ★ `sub_620E7220`（27 B）—— 0x14 字节对象分配器

```asm
push 14h                  ; ★ Size = 0x14 = 20
call sub_620E8C20         ; ★ operator new
mov  ecx, [esp+4+arg_0]
mov  edx, [esp+4+arg_4]
add  esp, 4
mov  [eax+4], ecx         ; ★ +0x04 = arg0
mov  [eax+10h], edx       ; ★ +0x10 = arg4
retn 8
```

**分配 20 字节，写两个字段（`+4` 和 `+0x10`）。**
`sub_620E8C20` 与 §14 的 `sub_620E8C50` 是同一分配器族（`new` / `delete`）。

## ★ `sub_620E1A30`（14 B）—— `CAppFrame::operator HWND`

```asm
??BCAppFrame@@QBEPAUHWND__@@XZ proc near
    test ecx, ecx        ; ★ this 为空？
    jz   loc_620E1A3B
    mov  eax, [ecx+110h] ; ★ m_hWnd
    retn
loc_620E1A3B:
    xor  eax, eax
    retn
```

**这是隐式转换运算符 `operator HWND()`，带 NULL 检查。**
**`+0x110` 再次确认 `CAppFrame::m_hWnd` —— 这是第 20 处独立证据。**

## ★ `?SetCapture@CAppFrame`（14 B）

```asm
mov  eax, [ecx+110h]
push eax             ; hWnd
call ds:__imp_SetCapture
retn
```
**`return SetCapture(m_hWnd);` —— 第 21 处 `+0x110` 证据。**

## ★ `?SetLastError@CAppFrame@@QBEXK@Z`（10 B）

```asm
mov  eax, [esp+arg_0]
mov  [ecx+4], eax    ; ★ this->+0x04 = err
retn 4
```

**`this->m_dwLastError = err;` —— `CAppFrame::m_dwLastError` 在 `+0x04`。**
与 §12 `GetLastError`（`return this->m_dwLastError`）配对。

## ★ `sub_620E5A00`（14 B）—— `operator delete` 转发

```asm
mov  eax, [esp+arg_0]
push eax
call sub_620E8C50    ; ★ operator delete
pop  ecx
retn 4
```

## ★ `?CheckWheelMessage@CAppFrame@@IAEXI@Z`（3 B）—— **空函数**

```asm
?CheckWheelMessage@CAppFrame@@IAEXI@Z proc near
    retn 4
?CheckWheelMessage@CAppFrame@@IAEXI@Z endp
```

**`IAE` = `protected` 虚函数，`XZ` = 无返回值（void），`I` = 一个 UINT 参数。**
**函数体只有 `retn 4` —— 完全空实现。**

> ⚠️ **这是重要信息**：`CheckWheelMessage` 是 `CAppFrame` 为**鼠标滚轮消息（`WM_MOUSEWHEEL` 0x20A）**
> 预留的钩子，但 **IksApp 版本没实现**。
> 而我在上批 `MsgProc` 里看到 `0x20A` 走 `vtable[19]`（`+0x4C`）——
> **说明滚轮处理在派生类里，基类这里是空的。**

## ★ `sub_620E55E0`（56 B）—— `vector<32B>` 清空

```asm
mov  ebx, [edi+8]     ; _Mylast
mov  esi, [edi+4]     ; _Myfirst
cmp  esi, ebx
jz   done
loc_620E55EF:
    mov  ecx, esi
    call sub_620E34E0  ; ★ 逐个析构
    add  esi, 20h      ; ★ ★ 元素步长 0x20 = 32
    cmp  esi, ebx
    jnz  short loc_620E55EF
done:
    mov  eax, [edi+4]
    push eax
    call sub_620E8C50  ; operator delete
    ... 三指针清零
```

**★ 元素步长 `0x20 = 32` —— 正好对应上批 §3 `sub_620E5FD0` 的 `sar 5`（÷32）。**

**→ 这是「5 个 vector 的 `T`」问题的一个答案：**
**`0x620E5FD0` 的 `vector<32B>` 与 `0x620E55E0` 是同一个容器**（扩容 + 清空）。
`sub_620E34E0` 是 `T` 的析构函数（8 B 步长，见 `0x620E1A30` 的伪 C 串：`for (k = v34[1]; k != v17; k += 8) sub_620E34E0(k);`
—— **注意伪 C 那里写 `k += 8`，与 asm 的 `0x20` 矛盾，采信 asm 的 32。**）

## ★ `0x620E7240`（37 B）—— `copy4` 带 NULL 检查

```asm
loc_620E7253:
    test eax, eax        ; ★ dst 为空则跳过写
    jz   short loc_620E725B
    mov  esi, [edx]
    mov  [eax], esi
loc_620E725B:
    add  eax, 4
    dec  ecx
    jnz  short loc_620E7253
```

**与上批 §12 `0x620E65D0`（46 B）几乎完全同构** —— 都是 `copy4(src, n, dst)` 且 `dst` 可为 NULL。
**两者是同一模板的两个实例（一个 `dec/jnz` 计数版，一个 `cmp` 边界版）。**

---

## 函数明细（16 条，逐 EA 独立小节）

### 0x620ED026 — `零游程标记写入器（292 B）`
- **摘要**: 见 §1。256 字节块（头 8 + 数据 248），写 `*ptr=(BYTE)n` 记录跳过量，
  返回 `16*(ptr+8) - 15*base` 的槽位索引。
- **证据**: `[ASM-VERIFIED]`（asm 全文 ~130 指令）：`lea ebx, [ecx+0F8h]` /
  `movzx esi, bl; add eax, esi` / `imul ecx, 0Fh; shl eax, 4; sub eax, ecx`
- **置信度**: high

### 0x620ED14A — `零游程参数调整端（169 B）`
- **摘要**: 见 §2。`(addr - base) >> 12` 定位 4 KB 块；缩短/延长两种路径；
  写 `v5[1] = 0xF1` 标记。
- **证据**: `[ASM-VERIFIED]`（asm 全文）+ 伪 C 交叉验证：`>> 12` /
  `*v5 += v4 - a4` / `v5[1] = 241`
- **置信度**: high

### 0x620ECD82 — `★ 自定义堆块反查（87 B）`
- **摘要**: 见 §4。遍历 `off_620FB790` 环形链表，按 `[block+0x10] <= addr < [block+0x14]` 定位；
  要求 16 字节对齐且低 12 位 `>= 0x100`。
- **证据**: `[ASM-VERIFIED]`（asm 全文 21 指令）+ 伪 C 完全一致
- **置信度**: high

### 0x620ECDD9 — `★ 块标记 + 全局脏块计数（69 B）`
- **摘要**: 见 §3。累加块大小 → 原字节清零 → `[block+4] = 0xF1` →
  若块满 `0xF0` 则 `++dword_620FEF3C`，到 `32` 触发 `sub_620ECCC0(16)`。
- **证据**: `[ASM-VERIFIED]`（asm 全文 24 指令）：`cmp dword ptr [eax], 0F0h` /
  `mov dword ptr [eax+4], 0F1h` / `cmp dword_620FEF3C, 20h`
- **置信度**: high

### 0x620E55E0 — `vector<32B>_清空（56 B）`
- **摘要**: 见 §7。逐个析构（步长 `0x20`=32）→ `operator delete` → 三指针清零。
- **证据**: `[ASM-VERIFIED]`（asm 全文 24 指令）：`add esi, 20h`
- **置信度**: high

### 0x620EB871 — `★ PE 头解析_读子系统版本（45 B）`
- **摘要**: 见 §5。`GetModuleHandleA(NULL)` → `'MZ'`(0x5A4D) 校验 →
  `e_lfanew`@`+0x3C` → `PE+0x1A`/`+0x1B` = Major/MinorSubsystemVersion → 写入 2 字节输出。
- **证据**: `[ASM-VERIFIED]`（asm 全文 16 指令）：`cmp word ptr [eax], 5A4Dh` /
  `mov ecx, [eax+3Ch]` / `mov cl, [eax+1Ah]` / `mov al, [eax+1Bh]`
- **置信度**: high

### 0x620E7240 — `copy4_带NULL检查（37 B）`
- **摘要**: 见 §8。与上批 `0x620E65D0` 同构（计数版）。
- **证据**: `[ASM-VERIFIED]`（asm 全文 15 指令）
- **置信度**: high

### 0x620E7220 — `0x14 字节对象分配（27 B）`
- **摘要**: 见 §6。`p = new(0x14); p[1] = arg0; p[4] = arg4;`（dword 索引）
- **证据**: `[ASM-VERIFIED]`（asm 全文 9 指令）：`push 14h` / `mov [eax+4], ecx` /
  `mov [eax+10h], edx`
- **置信度**: high

### 0x620E1A30 — `★ CAppFrame::operator HWND（14 B）`
- **符号**: `??BCAppFrame@@QBEPAUHWND__@@XZ`
- **摘要**: 见 §9。NULL 检查后返回 `m_hWnd`（`+0x110`）。
- **证据**: `[ASM-VERIFIED]`（asm 全文 7 指令）：`test ecx, ecx` / `mov eax, [ecx+110h]`
  + `DATA XREF: .rdata:off_620F9378↓o`
- **置信度**: high

### 0x620E1C40 — `CAppFrame::SetCapture（14 B）`
- **摘要**: 见 §10。`return SetCapture(m_hWnd);`
- **证据**: `[ASM-VERIFIED]`（asm 全文 5 指令）+ `DATA XREF: .rdata:off_620F9378↓o`
- **置信度**: high

### 0x620E5A00 — `operator delete 转发（14 B）`
- **摘要**: 见 §11。`return operator_delete(p);`（`sub_620E8C50`）
- **证据**: `[ASM-VERIFIED]`（asm 全文 6 指令）
- **置信度**: high

### 0x620E1A60 — `★ CAppFrame::SetLastError（10 B）`
- **符号**: `?SetLastError@CAppFrame@@QBEXK@Z`
- **摘要**: 见 §12。`this->m_dwLastError = err;`（`+0x04`）
- **证据**: `[ASM-VERIFIED]`（asm 全文 4 指令）：`mov [ecx+4], eax`
- **置信度**: high

### 0x620E1A90 — `★ CAppFrame::CheckWheelMessage（3 B，空实现）`
- **符号**: `?CheckWheelMessage@CAppFrame@@IAEXI@Z`（`I` = protected）
- **摘要**: 见 §13。**函数体只有 `retn 4` —— 完全空**。
- **证据**: `[ASM-VERIFIED]`（asm 全文 2 指令）：`retn 4`
- **置信度**: high（**空函数是明确结论，不是"看不懂"**）

### 0x620E1D90 — `CD3DFrame::OnInitApp（3 B，空钩子）`
- **符号**: `?OnInitApp@CD3DFrame@@MAEJXZ`
- **摘要**: `xor eax,eax; retn` → **`return 0;`**
- **证据**: `[ASM-VERIFIED]`（asm 全文 2 指令）+ `DATA XREF: .rdata:620F7420↓o` +
  `.rdata:off_620F9378↓o`
- **置信度**: high

### 0x620E1DA0 — `CD3DFrame::OnInitDevice（3 B，空钩子）`
- **符号**: `?OnInitDevice@CD3DFrame@@MAEJXZ`
- **摘要**: `return 0;`
- **证据**: `[ASM-VERIFIED]`（asm 全文 2 指令）+ `DATA XREF: .rdata:620F7424↓o`
- **置信度**: high

### 0x620E1DF0 — `CD3DFrame::OnDeleteDevice（3 B，空钩子）`
- **符号**: `?OnDeleteDevice@CD3DFrame@@MAEJXZ`
- **摘要**: `return 0;`
- **证据**: `[ASM-VERIFIED]`（asm 全文 2 指令）+ `DATA XREF: .rdata:620F7438↓o`
- **置信度**: high

---

## 存疑项清单（3 个）

| EA | 大小 | 已实锤 | 未确认 |
|---|---|---|---|
| `0x620ED026` | 292 B | asm 全文 + 伪 C 一致 | **块头部 `+0x00/+0x04/+0x08` 的精确语义**（"写指针/剩余计数/内联缓冲"是从用法反推的） |
| `0x620ED14A` | 169 B | asm 全文 + 伪 C 一致 | **`a2` 指针的确切含义**（伪 C 里既当 `_DWORD*` 又当 `+248` 基准） |
| `0x620EB871` | 45 B | asm 全文，PE 偏移完全确认 | **调用者为何要读子系统版本**（推测是 API 可用性判断，未找到消费点） |

## 批次小结

- 已确认 **13 / 存疑 3**
- **本批是纯业务吗**：**是纯业务**。16 个 EA 全在 `0x620E1A30..0x620ED14A`。
  **无需报漏剔。**
  但 **§1~§4（`0x620ECD82`/`0x620ECDD9`/`0x620ED026`/`0x620ED14A`）是自定义堆管理器的实现**，
  属于**基础设施**而非游戏逻辑。Rust 侧应换成 `Vec`/`HashMap`/`Box`，不需要移植。

### ★★★ 最重要发现：这是**第 3 套独立内存管理器**

我在 GA_chs 已确认两套：
1. `0x403140` / `0x403300` —— raw `malloc`/`free` 包装
2. `0x491090`（11 档 pool）+ `0x491430`（free）+ `0x491500`（pool 释放）

**本批发现第三套，在 IksApp 里，完全是另一套设计：**

| 特征 | GA_chs pool | **IksApp 堆（本批）** |
|---|---|---|
| 结构 | 11 档固定 size-class | **4 KB 块 + 环形链表** |
| 定位 | size → pool | **`addr → block` 反查（`>>12`）** |
| 元数据 | 8 字节头 | **块描述符 `base + idx*8 + 0x18`** |
| 回收 | free-list | **脏块计数满 32 → 压缩** |
| 链表头 | 22 个全局 | **`off_620FB790`** |
| 标记 | `0xCDCDCDCD` 填充 | **`0xF0` 满 / `0xF1` 脏** |

**→ Rust 侧绝不能把这两套混用。这条建议立刻进台账。**

### ★ 「5 个 vector 的 `T`」部分答案

| 容器 | 元素大小 | 扩容函数 | 清空函数 | 析构 |
|---|---:|---|---|---|
| vector A | **32 B** | `0x620E5FD0`（`sar 5`） | **`0x620E55E0`（`add esi,20h`）** | `0x620E34E0` |
| vector B | 36 B | `0x620E5A10`（`0x38E38E39`÷36） | `0x620E5570`（`add esi,24h`） | `0x620E35D0` |
| vector C | 4 B | `0x620E6EA0` / `0x620E6420`（`sar 2`） | — | — |
| vector D | 24 B | — | — | — |
| vector E | 16 B | `0x620E62E0`（`lea esi,[ecx+10h]`） | — | — |

**32 B 这个容器已完整闭环（扩容+清空+析构），是最确定的一个。**

> **36 B 仍与 GA_chs 的 vertex struct 数值相同**，但本批没找到交叉证据，**仍列待跟进**。

### ★ `CAppFrame::m_hWnd = +0x110` 证据累计 **21 处**

本批新增 2 处（`operator HWND`、`SetCapture`）。
**`m_dwLastError = +0x04`** 也有 2 处配对证据（`GetLastError` / `SetLastError`）。

### ★ 三条 3 字节空钩子 + 一条空实现

本批 4 个"空函数"：`CheckWheelMessage`(3B 空)、`OnInitApp`/`OnInitDevice`/`OnDeleteDevice`(3B `return 0`)。
加上上批 6 个 `return 0`，**`CD3DFrame`/`CAppFrame` 的钩子体系已完整确认是"基类留空、派生类覆写"**。

> **`CheckWheelMessage` 特别值得注意**：它是唯一一个**连 `return 0` 都没有、纯粹 `retn 4`** 的空函数。
> 而 `MsgProc` 里 `0x20A`（`WM_MOUSEWHEEL`）走 `vtable[19]` ——
> **说明滚轮消息在 `MsgProc` 里就直接分派了，`CheckWheelMessage` 是个未启用的遗留接口。**

### 需要主程跟进（你点名的三项，我这轮的进展）

**1. `vtable[29]` 的落地函数 —— ❌ 本轮未找到**

`vtable[29]` = `asm +0x74`。我从 IksApp 侧查了 `off_620F9378`（`CAppFrame` 的 `WNDCLASS.lpfnWndProc` 引用处），
但**虚表第 29 槽的实际函数地址需要读 `.rdata`，而 IksApp.dll.asm 不含数据段内容**（与本轮 GA_chs 同样问题）。

**建议**：用 IDA 打开 `IksApp.dll`，在 `0x620F9378` 附近找 `CAppFrame` 虚表，
读第 29 个 dword。或者从 `0x620E1410` 的 `MovProc` 反查哪个派生类的虚表被装进 `off_620F9378`。

**2. `0x620E74D0` 的 1084 字节对象类型 —— ❌ 不在 L3 清单里**

L3 的 16 条里没有它。**仍列待跟进。**

**3. 5 个 vector 的 `T` —— ⚠️ 部分完成**

**32 B 那个已闭环**（见上表）。其余 4 个缺析构/清空函数，本轮数据不足。

### 其他跟进

4. **`0xF0`/`0xF1`/`32`/`4096` 这组常量**建议进常量表 —— 它们是 IksApp 堆管理器的核心参数。
5. **`checkWheelMessage` 空实现** —— 建议确认是否所有派生类都覆写了它。
6. **`sub_620ECCC0(16)`** —— 堆压缩函数，参数 16 未解，建议单独看。
7. **`sub_620E34E0`(8 B) vs `0x20` 步长矛盾** —— 伪 C 在 `0x620E1A30` 处写 `k += 8`，
   asm 是 `0x20`。**这是台账 B70 的又一实例：伪 C 的步长/算术不可信。**
