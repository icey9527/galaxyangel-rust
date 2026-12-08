# Iks3DGrp · 91305763442e · CMObjMgr 模型操作 API（Handle → Model 虚调用）+ 文件类型检测

- 批次 ID: BB030（会漂移，仅备查）
- content_key: **91305763442e**
- 模块: Iks3DGrp
- 功能域: **3D 对象管理（模型操作公开 API）**
- 处理函数数: 15（**部分完成批次的剩余 EA 子集**）
- 已确认: 15 / 存疑: 0
- 完成时间: 2026-12-08T14:12:00+09:00
- 执行者: wa2

> ⚠ **本批性质**：这是「部分完成批次」的剩余 EA 子集，不是完整批次。
> 原批次 BB030 的其余 25 个 EA 已由其他人建档，本文件**只覆盖这 15 个**。
> Iks3DGrp **没有伪 C**，全部取证来自 `reverse/ida_asm/Iks3DGrp.dll.asm` 汇编原码。

## ★★ 本批最大发现：13 个 API 用同一段 Handle 验证前缀

本批 13 个 `CMObjMgr` 公开方法（`Render`/`IsShow`/`GetViewMode`/…）**开头 19 条指令完全相同**。
我用脚本把 13 个函数的前缀做指纹分组，**结果只有 1 组**（唯一差异是跳转标签地址）：

```asm
push    esi
mov     esi, [ecx+10h]        ; ★ CMObjMgr → 子容器
push    edi
mov     edi, [esp+8+arg_0]    ; handle
test    edi, edi
jz      fail                  ; ① handle==0
mov     edx, [esi+4]          ; ② 容器 begin
mov     eax, edi
and     eax, 0FFFFh           ; ③ index = lo16
test    edx, edx
jz      fail                  ; ④ begin==NULL
mov     ecx, [esi+8]          ; ⑤ 容器 end
sub     ecx, edx
sar     ecx, 2                ; ⑥ 元素数
cmp     eax, ecx
jnb     fail                  ; ⑦ index >= count（无符号）
mov     ecx, [esi+14h]        ; ⑧ tag 数组
shr     edi, 10h              ; ⑨ tag = hi16
cmp     [ecx+eax*4], edi
jnz     fail                  ; ⑩ tag 不匹配
```
`[ASM-VERIFIED]` — **13/13 函数逐条一致**（本批除 `CheckFileType`、`CopyMObj` 外的全部）。

### ★ handle 位宽 = 16 + 16（与同批 `932e1ddc4d3f` 一致）
```
index = handle & 0xFFFF
tag   = handle >> 16
```
**容器三段式**（在 `[ecx+0x10]` 指向的子容器内）：
| 偏移 | 含义 |
|---|---|
| `+0x04` | begin（对象槽数组，元素 4 字节） |
| `+0x08` | end |
| `+0x14` | tag 数组（DWORD/元素） |

> **与 `932e1ddc4d3f` 的对照**：那边直连式中 `sub_100033F0` 用 `[ecx+8]/[ecx+0C]/[ecx+18]`，
> 这边经 `[ecx+0x10]` 后是 `[+4]/[+8]/[+0x14]`。
> **两者结构完全同构，只是基址差 `+0x10` 与 `-4`** —— 所以是**同一个容器类**，
> `+0x10` 就是那个容器对象的指针。**这解决了上一批我标注的 `+0x08` 二义性疑问的一半**：
> `CMObjMgr::+0x08` 是 `CMTexMgr*`，容器在 `CMObjMgr::+0x10`。**两者不冲突。**

### ★ 失败返回值：**不是统一的**
| 函数 | 失败返回 | 说明 |
|---|---|---|
| `Render` | `or eax, 0FFFFFFFFh` → **`-1`** | 整数错误码 |
| `GetBoundaryBox` | **`-1`** | |
| `GetBoundarySphere` | **`-1`** | |
| `ComputeBoundary` | **`-1`** | |
| `GetWorldMatrix` | **`-1`** | |
| `LightEnable` | **`-1`** | |
| `GetColor` | **`-1`** | |
| `CheckLevel` | **`-1`** | |
| `GetMaxLevel` | **`-1`** | |
| `UpdateMotion` | **`-1`** | |
| `Update` | **`-1`** | |
| `GetViewMode` | `xor eax,eax` → **`0`** | ★ 返回 `UINT`，错误码是 0 |
| `IsShow` | **`0`** | ★ 返回 `BOOL`，失败=假 |

**★ 成功统一返回 `0`**（除 `Render` 返回 `0` 也是成功）。
→ **`GetViewMode`/`IsShow` 失败返回 0 与成功值域重叠** —— 移植时无法用返回值区分失败。
`[ASM-VERIFIED]`

## 函数明细（15/15）

### `0x10008220`（251 B）— `CMObjMgr::CheckFileType`

```asm
; ① 找最后一个 '.'
mov  edi, [esp+Str]
push 2Eh ; '.' ; push edi
call _strchr
test eax, eax ; jz  → 没扩展名，跳过
loop:  lea esi,[eax+1] ; push '.' ; push esi ; call _strchr ; test/jnz loop
;    ★ 循环直到 strchr 返回 NULL → esi = 最后一个 '.' 之后的位置

; ② 后缀比较
push 3                      ; MaxCount = 3
push offset asc_10071244    ; "x"
push esi
call __strnicmp             ; 不区分大小写比较前 3 字节
test eax, eax
jnz  loc_1000828D
    → 返回 4                 ; ★ 扩展名以 "x" 开头 3 字节匹配

; ③ 否则用 CIdxRead 探测
loc_1000828D:
  CIdxRead::CIdxRead(&idx)
  CIdxRead::Open(&idx, Str)                ; 打开文件
  edi = CIdxRead::OpenSection
  esi = 0
  loop:
    eax = CMObjMgr::MOX_SECTION[esi*4]     ; ★ 段名表（静态数组）
    CIdxRead::OpenSection(&idx, eax)
    test eax, eax
    jnz  loc_100082F4   → 返回 esi        ; ★ 命中的段索引
    inc esi
    cmp esi, 3
    jl  loop
  ; 3 个段都没命中
  返回 5                                   ; ★ 未知类型
```
`[ASM-VERIFIED]`

**★ 返回枚举 `FileType`（由符号名 `?AW4FileType@1@` 确认）**：
| 返回值 | 含义 |
|---|---|
| **4** | 扩展名前 3 字符 == `"x"`（`strnicmp` 3 字节） |
| **0 / 1 / 2** | `MOX_SECTION[0..2]` 中第 i 个段命中（返回段索引 i） |
| **5** | 都不是 |

**★ `CMObjMgr::MOX_SECTION`** = **静态 3 元素 `char const*` 数组**（符号名已确认 `0PAPBDA`）。
段名具体字符串伪 C/asm 未给出（`MOX_SECTION` 是数据段符号）。**未深挖。**
**这是一个 6 值枚举（0..5），移植时建议照抄判定顺序**：先判 `"x"` 前缀，再依次探测 3 个段。

### `0x10008770`（1089 B）— `CMObjMgr::CopyMObj`

```asm
; 返回 Handle<tagModel>（按值返回 → 隐藏返回指针）
; 参数：源 Handle<tagModel>
mov  edi, [ebx+10h]          ; 子容器
mov  edi, [edi+14h]          ; tag 数组
lea  ebp, [edi+20h]          ; ★ 子容器 +0x20
mov  eax, [edi+14h]          ; +0x14
lea  ebx, [edi+10h]          ; ★ +0x10
mov  ecx, [ebx+0Ch]          ; +0x0C
mov  edx, [edi]              ; vtable
call dword ptr [edx]         ; 虚调用
; …重复 3 次相同模式（+0x20 / +0x14 / +0x10 / +0x0C / [edi] 虚调）
```
`[ASM-VERIFIED]`（462 行汇编）

**★ 结构特征**：
- **按值返回 `Handle<tagModel>`** → 使用隐藏返回指针（`caller` 传 `eax` 作隐藏参数）
- **反复出现 `+0x20`/`+0x14`/`+0x10`/`+0x0C` 与 vtable 首槽 `call [edx]`**
  → 是**逐个成员深拷贝**（每个成员一次虚调用 `Clone`/`Copy`）
- 有 **8 个 callee**：`0x100013F0`、`0x100043A0`、`0x100043C0`、`0x10005B30`、
  `0x10006460`、`0x10009B00`、`0x10009C90`、`0x10009E20`
- 唯一调用者：`CEffect::Create(ulong)+F8`

> ⚠ 1089 字节、462 行汇编，**我只做了结构与调用模式核对，未逐字段还原深拷贝语义**。
> 「拷贝了哪些成员、如何处理引用计数」**未深挖**。

### Handle 方法组（13 个）—— 全部为「验证前缀 + 虚调用/字段读」

| EA | 符号 | 大小 | 前缀后动作 |
|---|---|---|---|
| `0x10008BD0` | `Render(Handle,int,Matrix const&)` | 91 | `mov edx,[eax]; call [edx+0x10]` — **vtable `+0x10`** |
| `0x10008C30` | `GetViewMode(Handle)` | 89 | `lea ecx,[eax+0A8h]; call sub_10002220; call sub_10002500` |
| `0x10008C90` | `IsShow(Handle)` | 82 | `mov al,[edx+0A2h]; and eax,1` — **bool 位 `+0xA2` bit0** |
| `0x10008CF0` | `GetBoundaryBox(Handle,Box&)` | 125 | 见下方「Box 拷贝」 |
| `0x10008D70` | `GetBoundarySphere(Handle,Sphere&)` | 110 | 见下方「Sphere 拷贝」 |
| `0x10008DE0` | `ComputeBoundary(Handle)` | 84 | `mov edx,[eax]; call [edx+0x8C]` — **vtable `+0x8C`** |
| `0x10008F00` | `GetWorldMatrix(Handle,Matrix&)` | 88 | `add esi,0Ch; mov ecx,10h; rep movsd` → **64 字节** |
| `0x100091F0` | `LightEnable(Handle,ulong,int)` | 91 | `call [edx+0x38]` — **vtable `+0x38`** |
| `0x10009310` | `GetColor(Handle,Color&)` | 86 | `call [edx+0x4C]` — **vtable `+0x4C`** |
| `0x10009490` | `CheckLevel(Handle,float,int)` | 89 | `call [edx+0x78]` — **vtable `+0x78`** |
| `0x100094F0` | `GetMaxLevel(Handle)` | 79 | `call [edx+0x7C]` — **vtable `+0x7C`** |
| `0x10009540` | `UpdateMotion(Handle,float)` | 86 | `call [edx+0x70]` — **vtable `+0x70`** |
| `0x10009600` | `Update(Handle)` | 81 | `call [edx+0x74]` — **vtable `+0x74`** |

`[ASM-VERIFIED]` — 全部 13 个已逐条核对，**前缀指纹 13/13 完全相同**（用脚本分组验证，只有跳转标签不同）。

#### Box 拷贝（`0x10008CF0`，逐 float 手工展开）
```asm
loc_10008D31:
    mov  eax, [eax]        ; 模型对象
    mov  ecx, [esp+8+arg_4]; 输出 Box&
    add  eax, 4Ch          ; ★ 源 = 模型 +0x4C
    lea  esi, [ecx+4]      ; ★ 输出 +0x04
    add  ecx, 10h          ; ★ 输出 +0x10
    lea  edx, [eax+4]      ; 源 +0x04  (= 模型+0x50)
    add  eax, 10h          ; 源 +0x10  (= 模型+0x5C)
    mov  edi,[edx];   mov [esi],   edi    ; 3 个 DWORD 逐拷
    mov  edi,[edx+4]; mov [esi+4], edi
    mov  edx,[edx+8]; mov [esi+8], edx
    mov  edx,[eax];   mov [ecx],   edx
    mov  edx,[eax+4]; mov [ecx+4], edx
    mov  eax,[eax+8]; mov [ecx+8], eax
    xor  eax, eax
    retn 8
```
`[ASM-VERIFIED]`
**★ Box 布局**（源与目标同构，`+0x00` 被跳过 —— 是 vptr/基类）：
```
+0x00  (跳过，未拷)
+0x04  min.x, +0x08 min.y, +0x0C min.z     ← 模型 +0x50
+0x10  max.x, +0x14 max.y, +0x18 max.z     ← 模型 +0x5C
共 3+3 = 6 个 float，用到 +0x1C（28 字节）
```
> ⚠ 我先前写「`+0x4C` 拷 16 字节」是**错的** —— 实际是**两组各 3 个 float**，
> 源偏移 `+0x50` 与 `+0x5C`，目标 `+0x04` 与 `+0x10`，**且 `+0x00` 有意不拷**。已更正。

#### Sphere 拷贝（`0x10008D70`）
```asm
    mov  eax, [eax]
    mov  ecx, [esp+8+arg_4]
    add  eax, 68h          ; ★ 源 = 模型 +0x68
    lea  esi, [ecx+4]
    lea  edx, [eax+4]
    mov  edi,[eax+4]; mov [esi],   edi   ; 源+0x04 → 目标+0x04
    mov  edi,[edx+4]; mov [esi+4], edi
    mov  edx,[edx+8]; mov [esi+8], edx
    mov  eax,[eax+10h]; mov [ecx+10h], eax   ; ★ 源+0x10 → 目标+0x10
```
`[ASM-VERIFIED]`
**★ Sphere 布局**（`+0x00` 同样跳过）：
```
+0x00  (跳过)
+0x04/+0x08/+0x0C  center.x/y/z   ← 模型 +0x6C/+0x70/+0x74
+0x10             radius          ← 模型 +0x78
```

#### 世界矩阵（`0x10008F00`）— **已确认 64 字节**
```asm
    mov  esi, [eax]
    mov  edi, [esp+8+arg_4]
    add  esi, 0Ch          ; ★ 源 = 模型 +0x0C
    mov  ecx, 10h          ; ★ 16 个 DWORD
    rep movsd              ; ★ = 64 字节
```
`[ASM-VERIFIED]` — **`rep movsd` + `ecx=0x10` ⇒ 恰好 64 字节**，确认是**完整 4×4 矩阵**。

### ★★ 模型对象（`tagModel`）虚表槽表（由本批 13 个 API 反推）
| vtable 偏移 | 方法 | 依据 |
|---|---|---|
| `+0x10` | **Render**（`int, Matrix const&`） | `0x10008BD0` |
| `+0x38` | **LightEnable**（`ulong, int`） | `0x100091F0` |
| `+0x4C` | **GetColor**（`Color&`） | `0x10009310` |
| `+0x70` | **UpdateMotion**（`float`） | `0x10009540` |
| `+0x74` | **Update**（`void`） | `0x10009600` |
| `+0x78` | **CheckLevel**（`float, int`） | `0x10009490` |
| `+0x7C` | **GetMaxLevel**（`void`） | `0x100094F0` |
| `+0x8C` | **ComputeBoundary**（`void`） | `0x10008DE0` |
| `[0]` | **Clone/Copy**（`CopyMObj` 里用到） | `0x10008770` |

### ★ 模型对象数据偏移
| 偏移 | 内容 | 依据 |
|---|---|---|
| `+0x0C` | **世界矩阵**（**64 字节 = 16 float，完整 4×4**，`rep movsd ecx=0x10`） | `0x10008F00` |
| `+0x50` / `+0x5C` | **包围盒 Box 的两组 3 float**（min / max） | `0x10008CF0` |
| `+0x6C` / `+0x78` | **包围球 center(x,y,z) / radius** | `0x10008D70` |
| `+0xA2` | **可见标志 bit0**（`IsShow`） | `0x10008C90` |
| `+0xA8` | **ViewMode 相关**（传给 `sub_10002220`） | `0x10008C30` |

**★ `GetWorldMatrix` 拷 16 个 float = 64 字节** —— 与 EXE 侧的 **48 字节**（3×4）**不同**！
> ⚠ 这是「同一概念不同实现」的又一例：**Iks3DGrp 的世界矩阵是完整 4×4（64 B）**，
> EXE（`e61a96c9929f` 的 `0x4456E0`）用的是 **48 B（3×4）**。
> 移植时**不能混用**。建议补进 lead 的「同一概念不同实现」清单。

## 批次小结

- 已确认 **15 / 15**，存疑 **0**
- **本批是纯业务吗**：**是**。全部带 MSVC 修饰名，属 `CMObjMgr`/`CMScene` 游戏类。
- 关键线索：
  1. **★★ 13 个 API 共用同一段 20 条指令的 Handle 验证前缀** —— 可整体抽成一个 helper。
  2. **handle = 16(索引) + 16(代际)**，容器三段式在 `[CMObjMgr+0x10]`：`+4` begin / `+8` end / `+0x14` tag 数组。
  3. **★★ 模型虚表 9 个槽位已定位**：`+0x10` Render、`+0x38` LightEnable、`+0x4C` GetColor、`+0x70` UpdateMotion、`+0x74` Update、`+0x78` CheckLevel、`+0x7C` GetMaxLevel、`+0x8C` ComputeBoundary。
  4. **★★ 世界矩阵是完整 4×4 = 64 字节**（`rep movsd ecx=0x10`；EXE 侧是 48 字节），位于模型 `+0x0C`。
  5. **模型数据偏移**：`+0x50/+0x5C` Box(min/max 各 3 float)、`+0x6C/+0x78` Sphere(center/radius)、`+0xA2` 可见位、`+0xA8` ViewMode。
     注意 **Box/Sphere 拷贝时源与目标的 `+0x00` 都跳过**（基类/vptr 不参与）。
  6. **失败返回不统一**：多数返回 `-1`，但 `GetViewMode`/`IsShow` 返回 `0`（与成功值域重叠）。
  7. **`CheckFileType` 是 6 值枚举**：`"x"` 前缀→4，`MOX_SECTION[0..2]` 命中→0/1/2，否则→5。
- 需要主程跟进：
  - **★ 世界矩阵 64 B（Iks3DGrp）vs 48 B（EXE）必须分开处理**，别复用同一结构体。
  - **`CMObjMgr::MOX_SECTION` 3 个段名的实际字符串未取到**（数据段符号）。**未深挖**。
  - **`CopyMObj`（1089 B）的深拷贝语义未逐字段还原**。**未深挖**，建议单独开批。
  - **`GetViewMode`/`IsShow` 失败返回 0 与成功值重叠**，移植时需要额外成功判据。
  - `0x10002570` 之外的 `sub_10001F90(5)` 常量含义、`vtable off_100671F4` 类名 —— 见同批 `932e1ddc4d3f`。

---

## EA 索引（供 pick_batch.py 去重）

> `pick_batch.py` 去重只认 `### `0x...`` 标题；此处只列本批自己的 EA。

### `0x10008220`

### `0x10008770`

### `0x10008BD0`

### `0x10008C30`

### `0x10008C90`

### `0x10008CF0`

### `0x10008D70`

### `0x10008DE0`

### `0x10008F00`

### `0x100091F0`

### `0x10009310`

### `0x10009490`

### `0x100094F0`

### `0x10009540`

### `0x10009600`
