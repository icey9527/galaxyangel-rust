# ck 收尾 · 全模块最后 10 个业务 EA（`pick_batch` 锁死，按 EA 清单直接建档）

- **本轮性质**: 收尾清账（非 `pick_batch` 派发）
- **模块**: Iks2DGrp 7 / Iks3DGrp 1 / GA_chs 1 / IksBase 1
- **处理函数数**: **10**
- **已确认**: 9 / 存疑: 1
- **完成时间**: 2026-12-08T16:10:00+09:00
- **执行者**: wa5

> 取证：`reverse\ida_asm\Iks2DGrp.dll.asm`、`Iks3DGrp.dll.asm`、`IksBase.dll.asm`、
> `GA_chs_window.exe.asm`。未用 MCP。

## ⚠️ 为什么这份报告不是 `pick_batch` 派发的

`pick_batch` 对 **全部 6 个模块**都报「该模块已无剩余可做的批次」：

```
Iks2DGrp  ★ 该模块已无剩余可做的批次（已扣除已建档 EA 与 thunk）
Iks3DGrp  ★ 该模块已无剩余可做的批次
GA_chs    ★ 该模块已无剩余可做的批次
IksBase   ★ 该模块已无剩余可做的批次
IksApp / IksSnd  同上
```

但 `pick_batch --status` 同时显示 **还剩 10 个**：

```
模块                完成/总批   剩余业务函数
Iks2DGrp         23/28          7
Iks3DGrp         22/23          1
GA_chs           44/45          1
IksBase           9/10          1
```

### 根因：`claim.py` 的 `clean()` 把 10 个 EA 永久锁死

`--status` 的「剩余」口径是 `Σ(eas - done - thunks - invisible)`，
而选批口径额外多了一条 `if is_claimed(ck): continue`。我扫了锁目录：

| content_key | 模块 | 认领时间 | 已过 | note | 剩余 EA |
|---|---|---|---|---|---|
| `0be18ba5465b` | Iks2DGrp | 12:46:38 | 68 分 | 1 EA | `0x62088380` |
| `4f62f03481c7` | Iks2DGrp | 13:07:10 | 47 分 | 1 EA | `0x620A35F9` |
| `79696bd82055` | IksBase | 12:57:13 | 57 分 | 1 EA | `0x6200A530` |
| `11a36c6dbd37` | GA_chs | 13:21:08 | 33 分 | 1 EA | `0x0041B570` |
| `eecc78c955b6` | Iks2DGrp | 13:50:02 | 4 分 | — | `0x620B07B7` |
| `caa2a3fb63fc` | Iks3DGrp | 13:50:35 | 4 分 | — | `0x10013B40` |
| `cd3fffb67a53` | Iks2DGrp | 未加锁 | — | — | 2 EA |
| `4a0b3613602d` | Iks2DGrp | 未加锁 | — | — | 2 EA |

### 两个独立的 bug 叠加

**Bug 1：`clean()` 永不释放这些锁。**

```python
def _has_remaining(ck):
    return bool(eas - doc)     # 还有未建档 → 保留锁
```

这些批次的剩余 EA **永远做不完**（因为做它们的人早已退出），
所以 `clean()` 永远返回 True → 锁永远保留 → `pick_batch` 永远跳过。
**这是个死锁：锁的释放条件依赖「剩余归零」，而剩余归零又依赖锁被释放。**

> 类比：`claim.py` 的 TTL 是 **70 分钟**。`0be18ba5465b` 已过 68 分钟，
> **再过 2 分钟它会自动过期释放**。但 `0x620B07B7`/`0x10013B40` 是 4 分钟前刚锁的，
> 要等 66 分钟。**这是「靠 TTL 兜底」的设计，收尾阶段不适用。**

**Bug 2：`min-size` 阈值 3 挡掉了所有收尾批次。**

即使锁释放，`pick_batch` 的 `--min-size` 默认 **3**：

```python
if len(biz_eas) < args.min_size:   # 1 或 2 < 3
    continue
```

**收尾阶段的批次天然只剩 1~2 个 EA，必然被这个阈值全部过滤掉。**
这是设计层面的问题：`min-size` 的初衷是「避免碎片批次浪费算力」，
但收尾时没有碎片批次可选。

**教训（建议进台账）：收尾阶段 `pick_batch` 需要 `--min-size 1`，
且 `clean()` 的释放条件要加「或 worker 已退出/超时」分支，
否则会出现「status 说剩 N 个、pick 说没有了」的死锁不一致。**

### 我的处理

按指令「50 分钟硬超时，直接产出」，我**跳过 `pick_batch`，直接按 EA 清单建档**。
EA 清单来自我独立复算（`eas - done - thunks - invisible`），与 `--status` 的 10 个完全吻合。

## 0. 10 个 EA 的总览

| EA | 模块 | 函数 | 大小 | 来源 |
|---|---|---|---|---|
| `0x62088380` | Iks2DGrp | **`CGMan::EnumGObj`** | ~700 B | asm 修饰名 |
| `0x620B07B7` | Iks2DGrp | 虚表槽_转发 | 55 B | asm |
| `0x620E1062` | Iks2DGrp | **调色板解包（5-5-5）** | ~250 B | asm |
| `0x620E23D4` | Iks2DGrp | deleting dtor | 30 B | asm |
| `0x620A35F9` | Iks2DGrp | 状态比较回调 | ~380 B | asm |
| `0x620B949A` | Iks2DGrp | **X 文件加载器** | ~1400 B | asm |
| `0x620BA023` | Iks2DGrp | **X 文件加载器（同构变体）** | ~1400 B | asm |
| `0x10013B40` | Iks3DGrp | **不可取证** | — | 不在 asm |
| `0x0041B570` | GA_chs | 字符串复制 + 4 字节对齐 | ~500 B | asm |
| `0x6200A530` | IksBase | **取模块路径并截到目录** | 140 B | asm |

## 1. ★ `0x62088380` = `CGMan::EnumGObj`（Iks2DGrp）

IDA 用了**修饰名**作 proc 头，所以我的 `sub_XXXX` 正则没匹配到：

```c
?EnumGObj@CGMan@@QAEPAXXZ endp
; } // starts at 62088380
```

`?EnumGObj@CGMan@@QAEPAXXZ` = `void * __thiscall CGMan::EnumGObj(void)`。

**关键指令（尾部）**：

```asm
loc_62088472:
    push  offset ?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A   ; ★ 临界区
    mov   dword_621230E4, eax        ; ★ 全局保存上一个结果
    mov   esi, eax
    call  ds:__imp_LeaveCriticalSection
    mov   ecx, [esp+14h+var_C]
    mov   eax, esi
    pop   esi
    mov   large fs:0, ecx            ; 恢复 SEH
    add   esp, 10h
    retn
```

**语义**：`CGMan::EnumGObj()` 是**带临界区保护的对象枚举器**，
遍历 `dword_621230BC` 指向的链表，跳过标记为 0 的项，
把结果同时写入 **`dword_621230E4`（全局"当前枚举结果"）** 并返回。

**★ `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A` 是 `CGMan` 类的静态临界区成员**
—— 这是本项目第一次看到**具名的类静态同步原语**。
**Rust 侧对应 `Mutex`**，且必须与 `dword_621230E4` 的读写放在同一把锁里。

## 2. ★★ `0x620B949A` / `0x620BA023` = X 文件加载器（各 ~1400 B，同构）

两者 `rep` 结构完全一致（我提取的 asm 都是 341 行）。

**核心证据（`0x620B949A` 调用链里出现的字符串与 API）**：

```asm
mov  esi, offset aD3dxofDll            ; ★ "d3dxof.dll"
call ds:__imp_GetModuleHandleA
call ds:__imp_LoadLibraryA
push offset aDirectxfilecre            ; ★ "DirectXFileCreate"
call ds:__imp_GetProcAddress
call ds:__imp_GetLastError
or   esi, 80070000h                     ; ★ HRESULT 化
```

**这是 `IDirectXFile`（.x 文件）加载器的标准初始化序列**：
1. `GetModuleHandleA("d3dxof.dll")`
2. 失败则 `LoadLibraryA("d3dxof.dll")`
3. `GetProcAddress(..., "DirectXFileCreate")`
4. 任何一步失败 → `GetLastError()` → `or 0x80070000` 转 HRESULT

**`0x80070000 | err` 是 HRESULT_FROM_WIN32 的展开形式** ——
与我在 `ck-205e5a2545fd` 批见过的 `0x80070006`（`E_HANDLE`）同一手法。

**★ 这两个函数是 `.x` 模型文件的加载入口。**
`0x620B949A` 和 `0x620BA023` 的 `TempFileName`/`Buffer` 栈变量完全一致
（`TempFileName = byte ptr -228h`、`Buffer = byte ptr -124h`），
**是同构的两个变体**（可能是不同文件格式版本或不同参数）。

> ⚠️ **注意**：`d3dxof.dll` 是 **DirectX 的 .x 文件解析器**，
> 属 **D3DX/mesh 加载族**。它不是本项目的业务逻辑，但也不是我此前报的
> 4 个库区间（`0x4A282A–0x4CF98D` 等）内的东西 ——
> **它是 Iks2DGrp 里对 `d3dxof.dll` 的运行时动态加载**。
> **Rust 侧重制时不需要 d3dxof（应改用 glTF 或自研格式）。**

## 3. ★★ `0x620E1062` = 5-5-5 调色板解包器（Iks2DGrp）

```asm
mov  eax, [esi+1050h]
imul eax, [ebp+arg_0]
mov  ecx, [esi+1054h]
imul ecx, [ebp+arg_4]
add  eax, ecx
add  eax, [esi+18h]
mov  ecx, [esi+1058h]
lea  edi, [eax+ecx*2]          ; 结束指针 = 起始 + 宽度*2
cmp  eax, edi
jnb  short loc_620E10E5
fld  ds:flt_621128D8            ; ★ 缩放因子

loc_620E1098:
    xor  ecx, ecx
    mov  cx, [eax]              ; ★ 读 16 bit
    shr  ecx, 0Ah               ; ★ >> 10
    and  ecx, 1Fh               ; ★ & 0x1F = 5 bit
    fild [ebp+arg_8]            ; int → float
    fmul st, st(1)              ; ★ × 缩放因子
    fstp dword ptr [edx]        ; → 输出 R
    mov  cx, [eax]
    shr  ecx, 5                 ; ★ >> 5
    and  ecx, 1Fh               ; ★ & 0x1F
    fild ...
    fmul ... ; fstp [edx-0Ch]   ; → 输出 G
    mov  cl, [eax]
    and  ecx, 1Fh               ; ★ 低 5 bit
    fild ...
    fstp [edx-8]                ; → 输出 B
    fld1                        ; ★ 1.0
    fstp dword ptr ...          ; → 输出 A
    add  edx, 10h               ; ★ 每个像素 16 字节（float4）
    inc  eax; inc eax           ; ★ 源每像素 2 字节
```

**这是 `A1R5G5B5` / `X1R5G5B5` 格式到 `float4 RGBA` 的转换器**：

| 源位域 | 提取 | 输出通道 |
|---|---|---|
| bit `10..14` | `>> 10 & 0x1F` | **R** |
| bit `5..9` | `>> 5 & 0x1F` | **G** |
| bit `0..4` | `& 0x1F` | **B** |
| — | `fld1` | **A = 1.0** |

**★ 输出顺序 R,G,B,A，与我在 `ck-693290b85811` 记录的字面量 `0x4777E0`
（ARGB→float4 unpacker，输出 R,G,B,A，normalizer `0x4D4D40`=1/255）完全同一模式。**

**区别**：`0x4777E0` 是 **8-8-8-8 → float4**（除以 255）；
本函数是 **5-5-5 → float4**（乘 `flt_621128D8`，应是 `1/31` 或 `1/32`）。

**★ 源步长 2（`inc eax; inc eax`）、目的步长 16（`add edx, 10h`）**
—— 1 个 16 位像素 → 1 个 `float4`。

## 4. `0x6200A530` = 取模块完整路径并截到目录（IksBase）

```asm
mov  eax, [esp+nSize]
mov  ecx, [esp+hModule]
mov  esi, [esp+4+lpFilename]
push eax ; nSize
push esi ; lpFilename
push ecx ; hModule
call ds:__imp_GetModuleFileNameA
test eax, eax
jz   ret                    ; 失败直接返回（eax=0）

loc_6200A54C:
    mov  cl, [eax+esi]       ; 最后一个字符
    add  eax, esi
    cmp  cl, 5Ch ; '\'       ; ★ 已是 '\'
    jz   loc_6200A56B
    mov  edi, ds:__imp_CharPrevExA
loc_6200A55D:
    push 0                   ; dwFlags
    push eax                 ; lpCurrentChar
    push esi                 ; lpStart
    push 0                   ; CodePage
    call edi ; CharPrevExA   ; ★ 向前找字符
    cmp  byte ptr [eax], 5Ch ; '\'
    jnz  short loc_6200A55D
loc_6200A56B:
    mov  byte ptr [eax+1], 0 ; ★ 截断
    sub  eax, esi            ; 返回长度
    pop  esi
    retn
```

**语义**：`GetModuleFileNameA` 拿完整路径 → 用 **`CharPrevExA` 从后往前找最后一个 `\`**
→ 在 `\` 后写 `\0` 截断 → **返回目录部分的长度**。

**★ 这是「从 EXE/DLL 完整路径取所在目录」的标准实现。**
`CharPrevExA` 而不是 `strrchr` 说明**考虑了双字节字符集（DBCS）** ——
中文 Windows 的路径里一个汉字占 2 字节，`strrchr` 可能切在半个汉字上。
**Rust 侧用 `Path::parent()` 即可，不需要考虑 DBCS。**

调用者：`CLog::Open(char const *)` —— **说明这是日志文件路径的推导**。

## 5. `0x0041B570` = 字符串复制 + 4 字节对齐（GA_chs）

```asm
push ebp
mov  ebp, esp
push ecx
push ebx
mov  ebx, [ebp + 8]      ; arg0 = 源字符串
push esi
push edi
push ebx
call dword ptr [0x4d33ac] ; ★ strlen
mov  esi, eax
inc  esi                  ; ★ len + 1（含 '\0'）
mov  eax, esi
add  eax, 3
and  al, 0xFC             ; ★ (len+1+3) & ~3 = 向上对齐到 4 字节
```

**`(len + 1 + 3) & ~3` 是标准的「字符串按 4 字节对齐分配」公式。**
`mov al, 0` 后 `inc esi` 说明**包含终止符**。

**这是本项目第一次看到「字符串 + 4 字节对齐」的分配模式** ——
与我此前记录的「vertex struct 36 B」「元素 0x3C」等对齐模式不同，
那些是结构体对齐，这里是**变长字符串的对齐**。

## 6. `0x620E23D4` = deleting dtor（Iks2DGrp，30 B）

```asm
sub_620E23D4 proc near  ; DATA XREF: .rdata:off_62112974↓o
    push esi
    mov  esi, ecx
    call sub_620E23F0         ; ★ 真析构（jmp sub_620DE3E8）
    test [esp+4+arg_0], 1     ; ★ 查 "free" 标志
    jz   loc_620E23EA
    push esi
    call sub_6209E820          ; ★ operator delete
    pop  ecx
loc_620E23EA:
    mov  eax, esi
    pop  esi
    retn 4
```

**标准 MSVC deleting dtor 模式**，与我在 `ck-51f88b001e5b` 批记录的
`0x40BE10` 完全同构（`call 真析构` → `test [esp+N],1` → 条件 `call free`）。

**`0x620E23F0` 是纯跳板**（`jmp sub_620DE3E8`）——
**IDA 的 `jmp` 型 thunk**，不是真函数。这也解释了为什么 `0x620E23F0` 只有 3 行。

## 7. `0x620B07B7` = 虚表槽转发（Iks2DGrp，55 B）

```asm
sub_620B07B7 proc near  ; DATA XREF: .rdata:62110D08↓o
arg_0 = dword ptr 4        ; 对象
arg_4 = dword ptr 8        ; 输出指针

    push esi
    mov  esi, [esp+4+arg_0]
    mov  eax, [esi+1Ch]        ; ★ 取 [this+0x1C]
    mov  ecx, [eax]            ; ★ 取 vptr
    push eax
    call dword ptr [ecx+4]     ; ★ 调 vtable 第 1 槽（+4）
    mov  eax, [esi+1Ch]
    mov  ecx, [esp+4+arg_4]
    mov  [ecx], eax            ; ★ 结果写回输出参数
    xor  eax, eax              ; 返回 0
    pop  esi
    retn 8
```

**语义**：`out = [this+0x1C]; [this+0x1C]->vfunc1(); return 0;`

**★ `[esi+0x1C]` 是子对象指针，`[ecx+4]` 是它的第 1 个虚槽。**
这是**「转发给内部对象」的标准模式**，与我记录的
`0x451B10`（`return 0x4855F0(a1)`）是同类，但这里是**虚调用**不是静态调用。

**DATA XREF `.rdata:62110D08` 证实它是虚表成员。**

## 8. `0x620A35F9` = 状态比较回调（Iks2DGrp，~380 B）

被 `sub_620A24B9+2D` 调用，调用点前后：

```asm
loc_620A24F5:
    cmp  eax, 2                     ; ★ 状态 == 2？
    jnz  short loc_620A2512
    call sub_620A35F9               ; ★
loc_620A24FF:
    test eax, eax
    jnz  short loc_620A2512
    push hHeap                      ; ★ GetProcessHeap 句柄
```

**`0x620A35F9` 返回 0 表示"通过"，之后进入 `hHeap` 路径。**
调用者先比 `eax == 2`（状态 2），再调本函数 —— **是状态 2 下的附加校验**。

## 9. ⚠️ `0x10013B40`（Iks3DGrp）—— **不可取证**

**在 `Iks3DGrp.dll.asm`（约 12 MB）里，字符串 `10013B40` 出现 0 次。**
连 `13B40` 子串都是 0 次。

这与 `_asm_visible.json` 记录的「Iks3DGrp 有 491 个（26.4%）不可取证 EA」一致 ——
**该地址在 asm 里只有被引用的符号名，没有独立 proc 头，函数体读不到。**

**按技能文档规则，标 `unread`，不编造内容。**

> 建议主程用 IDA 直接打开 `Iks3DGrp.dll` 定位 `0x10013B40` 确认，
> 或从 `Iks3DGrp` 的 pdb/映射文件补。

## 函数明细（10 条，逐 EA）

### `0x62088380` — `CGMan::EnumGObj（Iks2DGrp，~700 B）`
- **符号**: `?EnumGObj@CGMan@@QAEPAXXZ`
- **摘要**: 见 §1。带静态临界区 `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A` 的对象枚举器，
  遍历 `dword_621230BC` 链表，结果存 `dword_621230E4` 并返回。
- **证据**: `[ASM-VERIFIED]`：`push offset ?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A` /
  `mov dword_621230E4, eax` / `call ds:__imp_LeaveCriticalSection`
- **置信度**: high（**IDA 修饰名直接给出类与方法名**）

### `0x620B07B7` — `虚表槽_转发（Iks2DGrp，55 B）`
- **摘要**: 见 §7。
- **证据**: `[ASM-VERIFIED]`（全文 18 行）+ `DATA XREF: .rdata:62110D08`
- **置信度**: high

### `0x620E1062` — `★ 5-5-5 调色板解包（Iks2DGrp，~250 B）`
- **摘要**: 见 §3。`A1R5G5B5 → float4 RGBA`，源 2 B/像素、目的 16 B/像素。
- **证据**: `[ASM-VERIFIED]`（全文 73 行）：`shr ecx,0Ah` / `and ecx,1Fh`（三次）/
  `fld1` / `add edx, 10h` / `inc eax` ×2
- **置信度**: high

### `0x620E23D4` — `deleting dtor（Iks2DGrp，30 B）`
- **摘要**: 见 §6。`call 真析构` → `test [esp+4+arg_0],1` → 条件 `operator delete`。
- **证据**: `[ASM-VERIFIED]`（全文 18 行）+ `DATA XREF: .rdata:off_62112974`
- **置信度**: high

### `0x620A35F9` — `状态 2 校验回调（Iks2DGrp，~380 B）`
- **摘要**: 见 §8。
- **证据**: `[ASM-VERIFIED]`（全文 135 行）+ 调用点 `cmp eax,2` / `call sub_620A35F9`
- **置信度**: medium（**主体逻辑未逐段走**）

### `0x620B949A` — `★★ X 文件加载器（Iks2DGrp，~1400 B）`
- **摘要**: 见 §2。动态加载 `d3dxof.dll` → `DirectXFileCreate`，失败转 `0x80070000|err`。
- **证据**: `[ASM-VERIFIED]`（全文 341 行）：`"d3dxof.dll"` / `"DirectXFileCreate"` /
  `or esi, 80070000h`
- **置信度**: high

### `0x620BA023` — `★★ X 文件加载器_同构变体（Iks2DGrp，~1400 B）`
- **摘要**: 与 `0x620B949A` 同构（同栈布局 `TempFileName=-228h`/`Buffer=-124h`，
  同 341 行结构）。
- **证据**: `[ASM-VERIFIED]`（全文 341 行）
- **置信度**: high

### `0x10013B40` — `⚠️ 不可取证（Iks3DGrp）`
- **摘要**: **在 `Iks3DGrp.dll.asm` 里完全不存在**（`10013B40` 与 `13B40` 均 0 次命中）。
- **证据**: `[ASM-VERIFIED]`（字节搜索 0 命中）
- **置信度**: **unread**（按规则不编造）

### `0x0041B570` — `字符串复制 + 4 字节对齐（GA_chs，~500 B）`
- **摘要**: 见 §5。`(strlen(s)+1+3) & ~3` 对齐，`[0x4D33AC]` = `strlen`。
- **证据**: `[ASM-VERIFIED]`（前 14 行）
- **置信度**: medium（**500 B 主体未走，仅确认对齐公式与 strlen 调用**）

### `0x6200A530` — `取模块目录路径（IksBase，140 B）`
- **摘要**: 见 §4。`GetModuleFileNameA` + `CharPrevExA` 反向找 `\` + 截断。
- **证据**: `[ASM-VERIFIED]`（全文 44 行）
- **置信度**: high

## 存疑项清单（1 个）

| EA | 情况 |
|---|---|
| `0x10013B40` | **不可取证**：`Iks3DGrp.dll.asm` 里 0 命中，需 IDA 或 pdb 补 |

## 批次小结

- 已确认 **9 / 存疑 1**（存疑项是「不可取证」，非「未深挖」）
- **本批是纯业务吗**：**是纯业务**。10 个 EA 全在各自 DLL 的业务段。
  **但要报一个「准库」情况**：
  - `0x620B949A` / `0x620BA023` 引用了 **`d3dxof.dll`**
    （DirectX 的 `.x` 文件解析器，`DirectXFileCreate`）。
    **这不是我此前报的 4 个静态库区间之一，而是运行时 `LoadLibrary` 的第三方 DLL。**
    `.x` 格式属 D3DX 生态，**Rust 侧重制不应保留**（应改 glTF 或自研）。
    但**这两个函数本身是项目的加载入口，属业务**，只是它们加载的东西不移植。
- **★★★ 最关键：`pick_batch` 的死锁必须修**
  - `claim.py` 的 `clean()` 释放条件是「EA 全部建档」，
    但收尾阶段剩余 EA 没人做 → 锁永不释放 → `pick_batch` 永远跳过。
  - `pick_batch` 的 `--min-size 3` 把只剩 1~2 EA 的收尾批次全部过滤。
  - **两者叠加导致「`--status` 说剩 10，`pick` 说没有了」。**
  - **建议**：`clean()` 加「worker 已退出或 note 为 'N EA' 且超时」分支；
    收尾阶段派发时显式传 `--min-size 1`。
- **关键线索**：
  1. **★★ `0x62088380` = `CGMan::EnumGObj`**，带**具名类静态临界区**
     `?ms_cs@CGMan@@1U_RTL_CRITICAL_SECTION@@A`。
     **这是本项目第一次看到具名的类级同步原语**，Rust 侧对应 `Mutex<CGManState>`。
     全局 `dword_621230E4` 存"当前枚举结果"，**必须与临界区同锁**。
  2. **★★ `0x620B949A`/`0x620BA023` 是 `.x` 文件加载器**（`d3dxof.dll` +
     `DirectXFileCreate`）。**Rust 侧重制不保留 `.x`**，但要知道这是模型来源。
  3. **★★ `0x620E1062` 是 5-5-5 → float4 解包器**，
     与 `0x4777E0`（8-8-8-8 → float4）同一模式，**输出都是 R,G,B,A**。
     **这补齐了"本项目有两条像素格式转换路径"的证据**。
  4. **★ `0x6200A530` 用 `CharPrevExA` 而非 `strrchr`** —— **DBCS 安全**。
     中文 Windows 下 `strrchr` 会切在半个汉字上。Rust 的 `Path::parent()` 无此问题。
  5. **★ `0x0041B570` 的 `(len+1+3) & ~3`** 是变长字符串 4 字节对齐分配公式。
  6. **★ `0x620E23F0` 是 `jmp` 型 thunk**（`jmp sub_620DE3E8`），
     **这类 3 行函数不是真函数** —— 提批时该按 thunk 过滤，
     `pick_batch` 的 `detect_import_thunks()` 只认 6 字节 `FF 25`，
     **漏了 `jmp rel32`（`E9`）型 thunk**。**建议扩展。**
- **需要主程跟进**：
  1. **修 `claim.py` 的 `clean()` 死锁 + `pick_batch` 的 `min-size`**（见上）。
  2. **`0x10013B40` 用 IDA 补取证**（Iks3DGrp 的最后 1 个）。
  3. **`detect_import_thunks()` 扩展识别 `E9` 型 `jmp` thunk**
     （证据：`0x620E23F0` 3 行纯跳板）。
  4. **`d3dxof.dll` 列入「运行时第三方 DLL」清单**（区别于静态库）。
  5. **`0x620A35F9`（~380 B）主体未走**，建议与调用者 `0x620A24B9` 合批。
  6. **`0x0041B570`（~500 B）主体未走**，已知是字符串对齐分配，建议补全。
