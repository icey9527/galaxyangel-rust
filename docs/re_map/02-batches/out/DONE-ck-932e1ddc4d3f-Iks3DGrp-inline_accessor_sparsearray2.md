# ck-932e1ddc4d3f · Iks3DGrp · CMScene/CMObjMgr 内联访问器 + 稀疏数组第二实现（10 EA · 仅 asm） (content_key=932e1ddc4d3f)

- 批次 ID: BB031（**部分完成批次的剩余子集**，ID 会漂移，**以 content_key 为准**）
- content_key: **932e1ddc4d3f**
- 模块: **Iks3DGrp**（`Iks3DGrp.dll`，imagebase **0x10000000**）
- 功能域: 3dgrp / inline_accessor
- 处理函数数: **10**
- 已确认: 10 / 存疑: 0
- 完成时间: 2026-12-08T14:30:00+09:00
- 执行者: wa6

## 取证方式（★ 本批无伪 C，纯 asm + master.json）

| 项 | 值 |
|---|---|
| 汇编 | `reverse\ida_asm\Iks3DGrp.dll.asm`（8,812,189 B，1,495 个 `proc near`） |
| 清单 | `docs\re_map\00-raw_inventory\functions.master.json` |
| 伪 C | **不存在** |

`master.json` 的 `old_name`（完整 C++ 修饰名）与 asm 里 `^<name>\s+proc near` 对接，
`size` / `end` 双向自校验。**10/10 全部命中，0 缺失。**

---

## ★★★ 本批核心：**5 个 3–6 B 的内联访问器，把两个类的布局钉死了**

这批里有 **5 个极短的访问器**（3–6 字节，就是一条 `mov` / `fld` + `retn`），
它们的**修饰名 + 函数体**双重确定了字段偏移：

| EA | 大小 | 修饰名 | 函数体 | 结论 |
|---|---|---|---|---|
| `0x10001DF0` | **3 B** | `?GetDevice@CMObjMgr@@QAEPAUIDirect3DDevice8@@XZ` | `mov eax,[ecx]` | **`CMObjMgr+0x00` = `IDirect3DDevice8*`** |
| `0x10001E00` | 4 B | `?GetDCMgr@CMObjMgr@@QAEPAVCDCMgr@@XZ` | `mov eax,[ecx+4]` | **`CMObjMgr+0x04` = `CDCMgr*`** |
| `0x10001E10` | 4 B | `?GetTexMgr@CMObjMgr@@QAEPAVCMTexMgr@@XZ` | `mov eax,[ecx+8]` | **`CMObjMgr+0x08` = `CMTexMgr*`** |
| `0x10001E40` | 4 B | `?GetObjMgr@CMScene@@QAEAAVCMObjMgr@@XZ` | `mov eax,[ecx+0Ch]` | **`CMScene+0x0C` = `CMObjMgr`（内嵌，非指针）** |
| `0x10001E50` | 4 B | `?GetNearClip@CMScene@@QBEMXZ` | `fld dword ptr [ecx+20h]` | **`CMScene+0x20` = `float` 近裁剪面** |
| `0x10001E60` | 4 B | `?GetFarClip@CMScene@@QBEMXZ` | `fld dword ptr [ecx+24h]` | **`CMScene+0x24` = `float` 远裁剪面** |
| `0x10002300` | 4 B | `?GetProjection@CMScene@@QAEABVMatrix@XMath@@XZ` | `mov eax,[ecx+14h]` | **`CMScene+0x14` = `XMath::Matrix*` 投影矩阵** |

> **★ `GetObjMgr` 返回 `CMObjMgr&`（`AAV` = `CMObjMgr&`），不是指针** ——
> **`CMScene+0x0C` 处是内嵌的 `CMObjMgr` 对象**（或至少按引用语义访问）。
> 这与 `CMObjMgr` 自身在 `+0x10` 处内嵌 `CSparseArray` 是同一手法：**引擎普遍用内嵌子对象而非指针**。

### `CMObjMgr` 完整布局（结合上批 `ck-91305763442e`）

| 偏移 | 类型 | 来源 |
|---|---|---|
| `+0x00` | `IDirect3DDevice8*` | 本批 `0x10001DF0` |
| `+0x04` | `CDCMgr*` | 本批 `0x10001E00` |
| `+0x08` | `CMTexMgr*` | 本批 `0x10001E10` |
| `+0x10` | **`CSparseArray` 内嵌** | 上批 13 处 `mov esi,[ecx+10h]` |

> **★ 注意 `+0x0C` 在 `CMObjMgr` 里未出现** —— 三个管理器指针占 `+0x00/+0x04/+0x08`，
> 稀疏数组在 `+0x10`，**`+0x0C` 是一个尚未发现的字段**（4 B 空洞）。

### `CMScene` 完整布局

| 偏移 | 类型 | 来源 |
|---|---|---|
| `+0x0C` | **`CMObjMgr`（内嵌/引用）** | 本批 `0x10001E40` |
| `+0x14` | **`XMath::Matrix`（投影矩阵）** | 本批 `0x10002300` |
| `+0x20` | `float` 近裁剪面 | 本批 `0x10001E50` |
| `+0x24` | `float` 远裁剪面 | 本批 `0x10001E60` |

> **★ `+0x14` 是 4 字节的 `mov eax,[ecx+14h]`，返回 `Matrix const&`** ——
> 说明**矩阵不是内嵌的（`XMath::Matrix` 至少 64 B），而是指针**。
> 这与 `+0x0C` 的 `CMObjMgr&` 形成对比：**`CMObjMgr` 内嵌、`Matrix` 指针。**
> **`+0x18` 也是一个待查空洞**（`+0x14` 与 `+0x20` 之间）。

---

## ★★ 第二个稀疏数组实现：`0x100033F0` / `0x10003450`

上批 `CMObjMgr` 的稀疏数组在 `this+0x10`（`ptrs` 在 `+0x04`、`keys` 在 `+0x14`）。
**本批这两个函数是同一模式的另一份实例，但布局偏移完全不同**：

```asm
; ---- 0x100033F0（90 B）/ 0x10003450（75 B）公共序言 ----
mov     edi, [esp+8+arg_0]    ; Handle
test    edi, edi
jz      fail
mov     esi, [ecx+8]          ; ★ this+0x08 = ptrs begin
mov     eax, edi
and     eax, 0FFFFh           ; ★ 同样是低 16 位索引
test    esi, esi
jz      fail
mov     edx, [ecx+0Ch]        ; ★ this+0x0C = ptrs end
sub     edx, esi
sar     edx, 2
cmp     eax, edx
jnb     fail
...
```

**与 `CMObjMgr` 版本的差异只有基址偏移：**

| | `CMObjMgr`（上批） | 本批 `0x100033F0`/`0x10003450` |
|---|---|---|
| 容器基址 | `this + 0x10` | **`this` 本身** |
| `ptrs begin` | `+0x04` | **`+0x08`** |
| `ptrs end` | `+0x08` | **`+0x0C`** |
| `keys` | `+0x14` | 待查 |
| 索引掩码 | `0xFFFF` | **`0xFFFF`（完全相同）** |

> **★★ 结论：同一个 `CSparseArray` 模板被内嵌在两个不同偏移处，
> 且句柄 ABI（低 16 位索引）在两者中完全一致。**
> **这进一步证实上批的 16/16 结论不是特例，而是全模块的通用约定。**

**本批两个函数的差别**（`0x100033F0` 90 B vs `0x10003450` 75 B）：
- `0x100033F0` 有 **3 个参数**（`arg_0/arg_4/arg_8`），`0x10003450` 只有 **1 个**（`arg_0`）
- 两者都做「取句柄 → 校验 → 解引用」，但 `0x100033F0` 多两个参数用于写入
- **推断：`0x100033F0` 是「设置/写入」类，`0x10003450` 是「读取」类**

### ⚠️ 与上批的 `test esi,esi` 差异

上批 `CMObjMgr` 版里 `test eax,eax`（`lea` 之后）是死分支；
**本批 `test esi,esi` 检查的是 `[ecx+8]`（ptrs begin 指针），这是有意义的**
—— 稀疏数组未初始化时 `begin` 为 NULL，此时应走失败分支。

**所以两个版本的序言不是逐字相同，`test` 的对象不同：**
- `CMObjMgr` 版：先 `mov edx,[esi+4]` 再 `test edx,edx`（检查 begin）→ **有意义**
- 后面还有 `test eax,eax`（lea 结果）→ **死分支**
- 本批版：`mov esi,[ecx+8]` 后 `test esi,esi`（检查 begin）→ **有意义**

**共同点：都检查 `begin` 非空。** 这证实「稀疏数组用 begin==NULL 表示未初始化」。

---

## ★ `sub_10002570` —— 唯一带 `off_100671F4` vtable 写入的构造函数

```asm
sub_10002570    proc near
arg_0           = byte ptr  4
                push    esi
                push    5                   ; ★ 参数 5
                mov     esi, ecx
                call    sub_10001F90        ; 基类构造
                mov     al, [esp+4+arg_0]
                mov     dword ptr [esi], offset off_100671F4   ; ★ 写 vtable
                mov     dword ptr [esi+8], al                  ; ★ +0x08 = byte 参数
                mov     eax, esi
                pop     esi
                retn    4
sub_10002570    endp
```

**`off_100671F4` 是本批唯一出现的 vtable 地址**，类构造以 `push 5` 传给基类
（`sub_10001F90`，**注意这是 IDA 未命名函数 —— 很可能是 `CMObj` 基类构造，
参数 `5` 是对象类型/尺寸类**）。
**`+0x08` 存一个 `byte` 参数** —— 与该类的最小对象头 `+0x00`=vtable、`+0x08`=类型字节吻合。

---

## 函数明细

### `0x10001DF0` — `CMObjMgr::GetDevice`（★ 3 B，全模块最短业务函数之一）
- **大小**: **3 B**（`end=0x10001DF3`）
- **修饰名**: `?GetDevice@CMObjMgr@@QAEPAUIDirect3DDevice8@@XZ`
- **签名**: `IDirect3DDevice8* CMObjMgr::GetDevice()`
- **摘要**: `return *(IDirect3DDevice8**)this;` —— **`CMObjMgr+0x00` 就是设备指针。**
- **证据**: `[ASM-VERIFIED]` — 全部 5 行已逐条读：`mov eax,[ecx]` / `retn`；
  另有 `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call（多经 `off_1006EDB8` 表间接调用）
- **置信度**: high

### `0x10001E00` — `CMObjMgr::GetDCMgr`
- **大小**: 4 B（`end=0x10001E04`）
- **修饰名**: `?GetDCMgr@CMObjMgr@@QAEPAVCDCMgr@@XZ`
- **签名**: `CDCMgr* CMObjMgr::GetDCMgr()`
- **摘要**: `return *(CDCMgr**)(this + 4);` —— **`CMObjMgr+0x04` = `CDCMgr*`。**
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+4]` / `retn`；`DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10001E10` — `CMObjMgr::GetTexMgr`
- **大小**: 4 B（`end=0x10001E14`）
- **修饰名**: `?GetTexMgr@CMObjMgr@@QAEPAVCMTexMgr@@XZ`
- **签名**: `CMTexMgr* CMObjMgr::GetTexMgr()`
- **摘要**: `return *(CMTexMgr**)(this + 8);` —— **`CMObjMgr+0x08` = `CMTexMgr*`。**
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+8]` / `retn`；`DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10001E40` — `CMScene::GetObjMgr`
- **大小**: 4 B（`end=0x10001E44`）
- **修饰名**: `?GetObjMgr@CMScene@@QAEAAVCMObjMgr@@XZ`
- **签名**: **`CMObjMgr& CMScene::GetObjMgr()`（返回引用，不是指针）**
- **摘要**: `return *(CMObjMgr**)(this + 0x0C);` 按引用语义 ——
  **`CMScene+0x0C` 是内嵌 `CMObjMgr` 的起始地址。**
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+0Ch]` / `retn`；
  **修饰名 `AAVCMObjMgr@@` 中的 `AAV` = `CMObjMgr&`（引用返回）**；
  `DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10001E50` — `CMScene::GetNearClip`
- **大小**: 4 B（`end=0x10001E54`）
- **修饰名**: `?GetNearClip@CMScene@@QBEMXZ`（`QBE` = **public 虚** —— 注意有 `E`）
- **签名**: `float CMScene::GetNearClip() const`（`QBEM` 中的 `M` = `float`）
- **摘要**: `return *(float*)(this + 0x20);` —— **`CMScene+0x20` = 近裁剪面。**
- **证据**: `[ASM-VERIFIED]` — `fld dword ptr [ecx+20h]` / `retn`；`DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10001E60` — `CMScene::GetFarClip`
- **大小**: 4 B（`end=0x10001E64`）
- **修饰名**: `?GetFarClip@CMScene@@QBEMXZ`（`QBE`=public 虚）
- **签名**: `float CMScene::GetFarClip() const`
- **摘要**: `return *(float*)(this + 0x24);` —— **`CMScene+0x24` = 远裁剪面。**
  **与 `GetNearClip` 相邻 4 字节，构成一对裁剪面参数。**
- **证据**: `[ASM-VERIFIED]` — `fld dword ptr [ecx+24h]` / `retn`；`DATA XREF: .rdata:off_1006EDB8`。
- **调用者**: 无直接 call
- **置信度**: high

### `0x10002300` — `CMScene::GetProjection`（★ 8 个调用者，本批最热）
- **大小**: 4 B（`end=0x10002304`）
- **修饰名**: `?GetProjection@CMScene@@QAEABVMatrix@XMath@@XZ`
- **签名**: **`XMath::Matrix const& CMScene::GetProjection()`（返回矩阵引用）**
- **摘要**: `return *(XMath::Matrix**)(this + 0x14);`
  —— **`CMScene+0x14` 指向投影矩阵**（指针返回引用语义）。
- **★ 8 个调用者**（本批最多）：`0x10005C90`、`0x10007600`、`0x100076E0`、`0x1000A0A0`、
  `0x1000FFF0`、`0x100152D0`、`0x10015520`、`0x10018550`（`CFlare::Update`）。
- **证据**: `[ASM-VERIFIED]` — `mov eax,[ecx+14h]` / `retn`；
  asm 注释 `; CODE XREF: sub_10005C90+1B2` / `sub_10007600+C3` / …（**8 处 XREF 实测**）。
- **调用者**: 上述 8 个
- **置信度**: high

> **★ `GetProjection` 返回 `Matrix const&` 但函数体是 `mov eax,[ecx+14h]`** ——
> **返回的是指针而非值，但 C++ 签名是引用。**
> 这说明 **`+0x14` 处存的是 `Matrix*`，而 `GetProjection()` 解引用后按引用返回**。
> 编译器把「返回 `T&`」优化成「返回 `T*`」是标准 ABI（引用即指针）。

### `0x10002570` — `sub_10002570`（构造函数，写 vtable `off_100671F4`）
- **大小**: 29 B（`end=0x1000258D`）
- **修饰名**: **`sub_10002570`（无符号名 —— 该函数未被导出/未在 PDB 中）**
- **摘要**: 见上文。`push 5` 调基类构造 `sub_10001F90`；
  写 vtable **`off_100671F4`**；`+0x08` 存 `byte` 参数；返回 `this`。
- **证据**: `[ASM-VERIFIED]` — 全部 13 行已逐条读：
  `push 5` / `call sub_10001F90` / `mov [esi],offset off_100671F4` /
  `mov [esi+8],al` / `retn 4`。
- **调用者**: `0x10002070`（`; CODE XREF: sub_10002070+124`）
- **置信度**: high

> **★ `off_100671F4` 是本批唯一 vtable。** 该类构造以 `push 5` 传给基类 ——
> 推断 `5` 是对象类型 ID 或尺寸类（Iks 引擎常见做法）。
> **建议与 `off_100671F0`/`off_100671F8` 邻域一起查，看这是哪个类的 vtable。**

### `0x100033F0` — `SparseArray_Set`（3 参，第二稀疏数组实现）
- **大小**: 90 B（`end=0x1000344A`）
- **修饰名**: **`sub_100033F0`（无符号名）**
- **摘要**: 见上文。句柄校验（`and 0FFFFh`）→ **`this+0x08`=ptrs begin、
  `this+0x0C`=ptrs end** → 解引用 → **带 2 个额外参数写入**。
- **证据**: `[ASM-VERIFIED]` — 48 行已读：`mov esi,[ecx+8]` / `mov edx,[ecx+0Ch]` /
  `and eax,0FFFFh` / `sar edx,2` / `cmp eax,edx` / `jnb`；3 个栈参 `arg_0/arg_4/arg_8`。
- **调用者**: `0x10006910`、`0x10010FD0`（实测 CODE XREF）
- **置信度**: high

### `0x10003450` — `SparseArray_Get`（1 参，第二稀疏数组实现）
- **大小**: 75 B（`end=0x1000349B`）
- **修饰名**: **`sub_10003450`（无符号名）**
- **摘要**: `0x100033F0` 的同族但**只有 1 个参数** —— 纯读取版。
  同样 `this+0x08`=ptrs begin、`this+0x0C`=ptrs end、`and 0FFFFh` 索引。
- **证据**: `[ASM-VERIFIED]` — 40 行已读；1 个栈参 `arg_0`；
  `; CODE XREF: sub_1000FE50+146`。
- **调用者**: `0x1000FE50`
- **置信度**: high

## 批次小结

- **已确认 10 / 存疑 0**
- **本批是纯业务吗**：**是，纯业务。**
  - 10 个 EA 的 `kind` 全为 `business`，`is_lib_ida=False`。
  - 6 个是 3–4 B 的内联访问器（`CMObjMgr`/`CMScene` getter），4 个是小函数（29–90 B）。
  - **无 CRT / 无 D3DX 痕迹。**
- **关键线索**：
  1. **★★★ 5 个内联访问器把 `CMObjMgr` 与 `CMScene` 的布局钉死**：

     **`CMObjMgr`**：`+0x00`=`IDirect3DDevice8*`、`+0x04`=`CDCMgr*`、`+0x08`=`CMTexMgr*`、`+0x10`=`CSparseArray`

     **`CMScene`**：`+0x0C`=`CMObjMgr`（内嵌/引用）、`+0x14`=`XMath::Matrix*`（投影矩阵）、
     `+0x20`=`float` 近裁剪、`+0x24`=`float` 远裁剪
  2. **★★ 稀疏数组模板的第二份实例**（`0x100033F0`/`0x10003450`）：
     容器在 `this` 本身（不是 `this+0x10`），`ptrs begin`=`+0x08`、`ptrs end`=`+0x0C`，
     **但句柄掩码 `0xFFFF` 与 `CMObjMgr` 版完全相同** ——
     **证实 16/16 句柄 ABI 是全模块通用约定，不是特例。**
  3. **★ `CMObjMgr` 内嵌 vs `CMScene` 矩阵指针的对比**：
     `GetObjMgr` 返 `CMObjMgr&`（内嵌）、`GetProjection` 返 `Matrix const&` 但函数体返回指针 ——
     **引擎普遍内嵌子对象，但大结构（矩阵）用指针。**
  4. **★ `GetNearClip`/`GetFarClip` 是 `QBE`（public 虚）**，而其它 getter 是 `QAE`（public 非虚）——
     **裁剪面访问器被设计为可覆写。**
  5. **★ `GetProjection` 有 8 个调用者**，是本批最热函数，`CMScene` 投影矩阵被渲染各处反复取用。
  6. **★ 两个 `test` 的对象不同**：`CMObjMgr` 版检查 `begin`（有意义）+ 后续 `lea` 结果（死分支）；
     本批版只检查 `begin`（有意义）。**共同点是 `begin==NULL` 表示未初始化。**
- **需要主程跟进**：
  1. **`CMObjMgr+0x0C` 是 4 B 空洞**（`+0x08` 是 `CMTexMgr*`，`+0x10` 是 `CSparseArray`）。
     **推测还有第四个管理器指针**（如 `CShdMgr`/`CMatMgr`），建议查谁写 `[objMgr+0x0C]`。
  2. **`CMScene+0x18` 也是 4 B 空洞**（`+0x14` 矩阵指针，`+0x20` 近裁剪）。
     需查 `GetView`/`GetViewport` 类访问器是否在别的批次。
  3. **`off_100671F4` 是哪个类的 vtable** 待确认。该类构造以 `push 5` 传基类，
     `+0x08` 存 `byte`。**建议查 `off_100671F0`–`off_100671F8` 邻域**，
     这类「vtable 地址 + 紧邻槽位」的表很可能是模块的 vtable 数组。
  4. **`0x10002570` / `0x100033F0` / `0x10003450` 三个函数无 C++ 修饰名** ——
     它们是 **static / 私有 / 内联展开的辅助函数**，未进入导出表。
     **从调用点（`0x10002070`、`0x10006910`、`0x10010FD0`、`0x1000FE50`）反推所属类**，
     建议与这些调用者同批次建档。
  5. **`0x10002300`（`GetProjection`）的 8 个调用者**是本模块渲染路径的关键节点，
     **建议优先建档 `0x10005C90` / `0x10007600` / `0x1000A0A0` / `0x10018550`（`CFlare::Update`）**
     —— 尤其 `CFlare::Update` 在上批已出现 4 次，是 `Iks3DGrp` 的热点。
