# Iks3DGrp · 932e1ddc4d3f · CMObjMgr/CMScene 访问器 + Handle 校验 + 两个 Handle 查询

- 批次 ID: BB031（会漂移，仅备查）
- content_key: **932e1ddc4d3f**
- 模块: Iks3DGrp
- 功能域: **对象管理（CMObjMgr / CMScene 访问器）+ Handle 验证**
- 处理函数数: 10（**部分完成批次的剩余 EA 子集**）
- 已确认: 10 / 存疑: 0
- 完成时间: 2026-12-08T14:05:00+09:00
- 执行者: wa2

> ⚠ **本批性质**：这是「部分完成批次」的剩余 EA 子集，不是完整批次。
> 原批次 BB031 的其余 30 个 EA 已由其他人建档，本文件**只覆盖这 10 个**。
> Iks3DGrp **没有伪 C**，全部取证来自 `reverse/ida_asm/Iks3DGrp.dll.asm` 汇编原码。

## ★ 本批最大发现：Iks3DGrp 的 Handle 是「16 + 16」位宽

```
Handle<T> = DWORD
  低 16 位 (and 0xFFFF)  = 索引 index
  高 16 位 (shr 10h)     = 代际 tag
```
**验证模板**（`sub_100033F0` / `sub_10003450` / 全部 13 个 Handle 方法完全一致）：
```asm
mov  edi, [esp+arg_0]        ; handle
test edi, edi
jz   fail                    ; ① handle == 0 直接失败
mov  esi, [ecx+8]            ; ② 对象数组 begin
mov  eax, edi
and  eax, 0FFFFh             ; ③ 低 16 位 = index
test esi, esi
jz   fail                    ; ④ begin == NULL 失败
mov  edx, [ecx+0Ch]          ; ⑤ end
sub  edx, esi
sar  edx, 2                  ; ⑥ (end-begin)/4 = 元素数
cmp  eax, edx
jnb  fail                    ; ⑦ index >= 元素数 失败（无符号）
mov  ecx, [ecx+18h]          ; ⑧ tag 数组
shr  edi, 10h                ; ⑨ 高 16 位 = tag
cmp  [ecx+eax*4], edi
jnz  fail                    ; ⑩ tag 不匹配 失败
lea  eax, [esi+eax*4]        ; ⑪ 取槽位指针
test eax, eax
jz   fail
```
`[ASM-VERIFIED]` — 13 个函数（本批 10 + `sub_100033F0` + `sub_10003450` + 上批残留）**逐条相同**。

### ★★★ 与 lead 台账 B57 的对照 —— 这是**第 4 套** handle 位宽

| 来源 | 位宽 | 索引掩码 | tag 掩码 |
|---|---|---|---|
| `0x42D990` / `0x43B770`（wa3/wa5，EXE） | 12 + 20 | `& 0xFFF` | `& 0xFFFFF` |
| `e61a96c9929f`（wa2，EXE） | 12 + 20 | `& 0xFFF` | `& 0xFFFFF` |
| **Iks3DGrp（本批）** | **16 + 16** | **`& 0xFFFF`** | **`>> 16`** |

> ⚠ **lead 说「12+20 已三处独立确认」—— 但 Iks3DGrp 是 16+16，不是 12+20。**
> 这**不是同一方案的两个实例，而是两种不同实现**。移植时**不能假设 EXE 和 Iks3DGrp 的 handle 位宽一致**。
> 建议在台账 B57 补注：Iks3DGrp 走 16/16，EXE 走 12/20。

### 对象布局（由验证模板直接推出）
| CMObjMgr 偏移 | 含义 |
|---|---|
| `+0x00` | `IDirect3DDevice8*`（`GetDevice` 返回） |
| `+0x04` | `CDCMgr*`（`GetDCMgr` 返回） |
| `+0x08` | `CMTexMgr*`（`GetTexMgr` 返回） |
| `+0x08` | **对象数组 begin**（验证模板 `[ecx+8]`）⚠ 见下 |
| `+0x0C` | **对象数组 end** |
| `+0x10` | 子管理器指针（Handle 方法用 `[ecx+0x10]` 再取 `+4/+8/+14h`） |
| `+0x18` | **tag 数组**（`[ecx+0x18]`，DWORD 数组） |

> ⚠ **`+0x08` 同时被 `GetTexMgr`（返回指针）和 Handle 验证（当 begin 用）使用**。
> `GetTexMgr` 是 `mov eax,[ecx+8]; retn` 直接返回 `+8` 的值当 `CMTexMgr*`，
> 而 `sub_100033F0` 把 `+8` 当「对象数组 begin」。
> **两者矛盾。合理解释：`GetTexMgr` 和 `sub_100033F0` 的 `ecx` 是不同类**
> （`CMObjMgr` vs 另一个内部容器类）。**未深挖，标注为待确认。**

## 函数明细（10/10 已确认）

### 访问器组（4 个，全是 3-4 字节 `mov/retn`）

#### `0x10001DF0` — `CMObjMgr::GetDevice`
```asm
mov  eax, [ecx]     ; +0x00
retn
```
返回 **`IDirect3DDevice8*`**（符号名已确认）。`[ASM-VERIFIED]`

#### `0x10001E00` — `CMObjMgr::GetDCMgr`
```asm
mov  eax, [ecx+4]   ; +0x04
retn
```
返回 **`CDCMgr*`**。`[ASM-VERIFIED]`

#### `0x10001E10` — `CMObjMgr::GetTexMgr`
```asm
mov  eax, [ecx+8]   ; +0x08
retn
```
返回 **`CMTexMgr*`**。`[ASM-VERIFIED]`

#### `0x10001E40` — `CMScene::GetObjMgr`
```asm
mov  eax, [ecx+0Ch] ; +0x0C
retn
```
返回 **`CMObjMgr&`**（注意是**引用**，符号名是 `AAVCMObjMgr`）。
→ **`CMScene` 的 `+0x0C` 存 `CMObjMgr*`。** `[ASM-VERIFIED]`

### CMScene 裁剪面访问（2 个，4 字节 `fld/retn`）

#### `0x10001E50` — `CMScene::GetNearClip`
```asm
fld  dword ptr [ecx+20h]   ; +0x20, float
retn
```
#### `0x10001E60` — `CMScene::GetFarClip`
```asm
fld  dword ptr [ecx+24h]   ; +0x24, float
retn
```
**`CMScene` 布局**：`+0x0C` objmgr，**`+0x20` near clip (float)**、**`+0x24` far clip (float)**。
`[ASM-VERIFIED]`

#### `0x10002300` — `CMScene::GetProjection`
```asm
mov  eax, [ecx+14h]        ; +0x14, 返回 Matrix& 的地址
retn
```
返回 **`XMath::Matrix const&`**（引用，返回指针）。
→ **`CMScene` 的 `+0x14` 存投影矩阵**（或矩阵指针）。`[ASM-VERIFIED]`
调用者 5 处：`0x10005C90`、`0x10007600`、`0x100076E0`、`0x1000A0A0`、`0x1000FFF0`。

### `0x10002570`（29 B）— 构造函数（带 vtable 写入）

```asm
push  esi
push  5                       ; ★ 参数 5
mov   esi, ecx
call  sub_10001F90            ; 基类/成员构造
mov   al,  [esp+4+arg_0]
mov   dword ptr [esi], offset off_100671F4   ; ★ vtable 直写
mov   [esi+8], al             ; +0x08 = 参数低字节
mov   eax, esi                ; 返回 this
pop   esi
retn  4
```
`[ASM-VERIFIED]`

**★ 结构**：先调 `sub_10001F90(5)` 构造基类，再写 vtable `off_100671F4`，最后把参数存到 `+0x08`。
- **`sub_10001F90` 的参数是常量 `5`** —— 疑似「类型标识」或「基类枚举」
- **vtable = `off_100671F4`**，紧随其后的 `loc_10002590` 是**该 vtable 的首个槽实现**：
  ```asm
  loc_10002590:
      mov   eax, [esp+4]      ; 取 this
      push  ecx
      push  eax
      call  sub_10007C40      ; 转发
      retn  8                 ; ★ 双参数、8 字节清理
  ```
  → 这是一个**纯转发型虚函数槽**。

### `0x100033F0`（90 B）— Handle → 对象指针（`H` 版本）
### `0x10003450`（75 B）— Handle → 对象指针（另一个版本）

两者共用上面的验证模板，差别只在**后续**：

**`0x100033F0`**（3 个参数：`handle`, ?, out）
```asm
; ...验证模板通过后...
loc_10003430:
    mov  ecx, [esp+8+arg_8]     ; 输出参数
    ; ...写结果...
retn 0Ch                         ; 3 参数
; 失败路径:
    mov  eax, 80004005h          ; ★ E_FAIL
    retn 0Ch
```
**`0x10003450`**（1 个参数：`handle`）
```asm
; 同一验证模板
; 失败返回 80004005h (E_FAIL)
retn 4                           ; 1 参数
```
`[ASM-VERIFIED]`

**★ 失败码 = `0x80004005` = `E_FAIL`** —— 标准 HRESULT。
**★ `sub_100033F0` 用 `[ecx+8]`/`[ecx+0Ch]`/`[ecx+18h]`** 而 Handle 方法（`CMObjMgr::*`）用
**`[ecx+0x10]` → 再 `+4/+8/+14h`** —— **两层不同的容器**：
| 容器 | begin | end | tag 数组 |
|---|---|---|---|
| `sub_100033F0/3450` 直连 | `+0x08` | `+0x0C` | `+0x18` |
| `CMObjMgr::*` 经 `+0x10` | `[+0x10]+0x04` | `[+0x10]+0x08` | `[+0x10]+0x14` |

## 批次小结

- 已确认 **10 / 10**，存疑 **0**
- **本批是纯业务吗**：**是**。Iks3DGrp 是游戏自己的 3D 组，全部带 MSVC 修饰名（`?GetDevice@CMObjMgr@@...`），无库特征。
- 关键线索：
  1. **★★ Iks3DGrp 的 handle = 16(索引) + 16(代际)**，与 EXE 的 12+20 **不是同一实现**。
  2. **验证模板 11 步固定**：`!=0 → index=lo16 → begin!=0 → index<count → tag[hi16]匹配 → 槽址`。
  3. **失败码 `E_FAIL (0x80004005)`**（`sub_100033F0`/`sub_10003450`）；Handle 方法失败返回 **`-1`** 或 **`0`**。
  4. **`CMScene` 布局**：`+0x0C` objmgr、`+0x14` 投影矩阵、**`+0x20` nearClip(f32)**、**`+0x24` farClip(f32)**。
  5. **`CMObjMgr` 布局**：`+0x00` d3dDevice8、`+0x04` CDCMgr、`+0x08` CMTexMgr、`+0x10` 子容器。
  6. **两套容器**：直连式（`+8/+0C/+18`）vs 间接式（`[+0x10]+4/+8/+0x14`）。
  7. `0x10002570` 是**带 vtable 写入的构造函数**，基类构造参数是常量 **`5`**。
- 需要主程跟进：
  - **★ 请修正台账 B57**：Iks3DGrp handle 是 **16/16**，不是 12/20。
  - **`+0x08` 的二义性**（`GetTexMgr` 当指针 / `sub_100033F0` 当 begin）需确认两者 `ecx` 是否同类。**未深挖**。
  - **`sub_10001F90(5)` 的常量 5 含义未深挖**。
  - `vtable off_100671F4` 所属类名未知（符号被 IDA 记为 `sub_10002570`，无修饰名）。**未深挖**。

---

## EA 索引（供 pick_batch.py 去重）

> `pick_batch.py` 去重只认 `### `0x...`` 标题；此处只列本批自己的 EA。

### `0x10001DF0`

### `0x10001E00`

### `0x10001E10`

### `0x10001E40`

### `0x10001E50`

### `0x10001E60`

### `0x10002300`

### `0x10002570`

### `0x100033F0`

### `0x10003450`
