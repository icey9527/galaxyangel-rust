# 批次 d8a288fc2e0a · Iks2DGrp · D3DX8 `CBaseMesh`/`ID3DXMesh` 接口族（vtable off_62110C30 全槽）(content_key=d8a288fc2e0a)

- 批次 ID: B019（会漂移，仅记录，不作文件名）
- content_key: d8a288fc2e0a
- 模块: Iks2DGrp
- 功能域: render2d（**实为 D3DX8 网格/设备接口族的 COM 转发层，非业务**）
- 处理函数数: 26
- 已确认: 21 / 存疑: 5
- 完成时间: 2026-12-08T12:20:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。数据源全部是仓库内本地静态导出件：
  - `reverse/ida_pseudo/Iks2DGrp.c`（HexAD-Rays，135404 行）+ `Iks2DGrp.index.json`
  - `reverse/ida_asm/Iks2DGrp.dll.asm`（含 `.rdata` vtable 定义与 `DATA XREF`）
- 26 个 EA **全部是精确函数起点**，全部在汇编里找到 `proc near` 块。
- 未做 Rust 侧对照；文中名字是**本文件内的描述，未落库**。

## ★★ 本批最重要的发现：26 个 EA 是**同一个 vtable 的成员**

`0x620ABD06` 的汇编带 `DATA XREF: .rdata:62110C34↓o` —— 说明它是 vtable 槽。
顺着这个线索把 26 个 EA 全部反查，得到**完美闭合的结果**：

```
off_62110C30  (asm 第 242645 行)  slots=27   本批命中 26/26，唯一不在批内的是 [23] 0x620ABDE2
```

| 槽 | EA | 本批? | 槽 | EA | 本批? |
|---|---|---|---|---|---|
| [0] | `0x620ABDE7` | ✅ | [14] | `0x620ABD4C` | ✅ |
| [1] | `0x620ABD06` | ✅ | [15] | `0x620ABD6F` | ✅ |
| [2] | `0x620B76F4` | ✅ | [16] | `0x620ABD7F` | ✅ |
| [3] | `0x620B2D73` | ✅ | [17] | `0x620ABDA2` | ✅ |
| [4] | `0x620ABE55` | ✅ | [18] | `0x620ABF03` | ✅ |
| [5] | `0x620ABE5F` | ✅ | [19] | `0x620B2EAC` | ✅ |
| [6] | `0x620ABE69` | ✅ | [20] | `0x620B8979` | ✅ |
| [7] | `0x620B2E99` | ✅ | [21] | `0x620B8BED` | ✅ |
| [8] | `0x620ABE73` | ✅ | [22] | `0x620ABDB2` | ✅ |
| [9] | `0x620ABD22` | ✅ | **[23]** | **`0x620ABDE2`** | **❌ 不在本批** |
| [10] | `0x620B834F` | ✅ | [24] | `0x620C3392` | ✅ |
| [11] | `0x620ABE7D` | ✅ | [25] | `0x620C3534` | ✅ |
| [12] | `0x620ABEB7` | ✅ | [26] | `0x620B379A` | ✅ |
| [13] | `0x620ABEDD` | ✅ | | | |

**意义（给主程）**：
1. 这一批**本质上不是 26 个独立函数，而是一个类的 27 个虚方法**。
   按"函数个数"评估业务量会把 1 个类算成 26 个函数。
2. **`0x620ABDE2`（槽 23）是本批的唯一缺口** —— 它在 vtable 里、但不是本批 EA。
   我顺便读了它：伪 C 里 `0x620ABDE2..0x620ABDE7` 只有 5 B，是紧邻 `0x620ABDE7` 之前的一小段
   （下标/析构类槽）。**建议主程把这个 EA 一并归档**，否则 `off_62110C30` 这条完整证据链就差一格。
3. 该 vtable 的构造点是 `sub_620ABC8C+8` 与 `sub_620B81EF+12`（`DATA XREF` 给出），
   说明**这个类由两条路径创建** —— 与我上一批（`341f3b09e1db`）发现的
   "`0xE8` B / `0x110` B 两套网格对象"吻合，是同族。

## ★ 类型判定：本批是 D3DX8 接口族，非业务

判据（与 `341f3b09e1db` 我提出的 COM 转发器判据一致，本批再确认）：

- **函数签名全是 `__stdcall` 且首参是显式栈对象**（`int a1`），不是 `__thiscall` 的 `ecx`
- **内部统一 `mov eax,[esp+arg_0]` → `mov eax,[eax+NNh]` → `call dword ptr [ecx+MMh]`**
- **HRESULT 常量**：`-2005530516` = `0x8876086C` = `D3DERR_INVALIDCALL`、
  `-2147467262` = `0x80004002` = `E_NOINTERFACE`、
  `-2147024882` = `0x8007000E` = `E_OUTOFMEMORY`
- **`memcmp(x, dword_62115B68 / 621117B8 / 621117A8, 0x10)`** = `QueryInterface` 的 IID 比对
  （上一批 `341f3b09e1db` 的 `0x620B9325` 用 `62111798`，本批用 `621117A8` —— **第三个 IID 不同**，见「存疑」）
- **flags 掩码 `0xFFFE2000` / `0xE0FE2000` / `0xFFFE3000` / `0xFFFFEFFF`** 全是 D3D8 参数校验位

## 函数明细

### `0x620ABD06` — `[vt+1] MeshObj_AddRefOrIncref`
- **大小**: 28 B
- **摘要**: 引用计数：若 `+0x64` 处的 COM 接口存在则调其 `vtable[+4]`（AddRef）并返回结果；
  否则自增 `+0x60` 的整数计数并返回新值。**两套计数并存**（有 COM 壳走 COM，无壳走裸计数）。
- **证据**: `[ASM-VERIFIED]`（`mov ecx,[eax+64h]` / `test ecx,ecx` / `call dword ptr [eax+4]` / `inc dword ptr [eax+60h]`）
- **调用者**: 经 vtable（`off_62110C30` 槽 1）；`DATA XREF: .rdata:62110C34`
- **置信度**: high

### `0x620ABD22` — `[vt+9] MeshObj_GetDevice`
- **大小**: 42 B
- **摘要**: `GetDevice`：`a2` 为空返回 `D3DERR_INVALIDCALL`(0x8876086C)；
  否则对 `+0x24` 处的设备对象 AddRef（`vtable[+4]`）并写出到 `*a2`，返回 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 9）
- **置信度**: high

### `0x620ABD4C` — `[vt+14] MeshObj_SetStreamSource_A`
- **大小**: 35 B
- **摘要**: 对 `+0x28` 处的流对象调 `vtable[+0x2C]`（`SetStreamSource` 槽）：
  参数 `(obj, 0, 0, a3, a2|0x800)` —— **`|0x800` 是 `D3DSTREAMSOURCE_INDEXEDDATA` 标志位**。
- **证据**: `[ASM-VERIFIED]`（`or edx,800h` / `call dword ptr [ecx+2Ch]`）
- **调用者**: 经 vtable（槽 14）
- **置信度**: high

### `0x620ABD6F` — `[vt+15] MeshObj_GetStreamSourceCount_A`
- **大小**: 16 B
- **摘要**: 对 `+0x28` 流对象调 `vtable[+0x30]`（无参），返回其结果。
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [eax+30h]`）
- **调用者**: 经 vtable（槽 15）
- **置信度**: high

### `0x620ABD7F` — `[vt+16] MeshObj_SetStreamSource_B`
- **大小**: 35 B
- **摘要**: 与 `0x620ABD4C` 逐语句同构，只把基址 `+0x28` 换成 **`+0x3C`**（第二套流对象）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 16）
- **置信度**: high

### `0x620ABDA2` — `[vt+17] MeshObj_GetStreamSourceCount_B`
- **大小**: 16 B
- **摘要**: 与 `0x620ABD6F` 同构，基址换成 `+0x3C`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 17）
- **置信度**: high

### `0x620ABDB2` — `[vt+22] MeshObj_OnLostDevice_FreeDecl`
- **大小**: 48 B
- **摘要**: **设备失效回调**：若 `a2 & 0x10 == 0`（不保留）则释放 `+0x50` 的顶点声明缓冲、
  清 `+0x50`/`+0x54`、并清 `+0xC` 的 bit4/`0x10`；最后把 `+0x48` 写出到 `*a3`，返回 0。
- **证据**: `[ASM-VERIFIED]`（`sub_6209E820(*(a1+80))` / `and dword ptr [...+0Ch], ~10h`）
- **调用者**: 经 vtable（槽 22）
- **置信度**: high

### `0x620ABDE7` — `[vt+0] MeshObj_QueryInterface`
- **大小**: 110 B
- **摘要**: **`QueryInterface`（槽 0，即 IUnknown 首槽）**：若 `+0x64` 处有 COM 壳则**直接转发**
  `(**v3)(v3, a2, a3)`；否则 `*a3=0`，用 `memcmp(x, IID, 0x10)` 依次比对三个内置 IID
  （`dword_62115B68` / `dword_621117B8` / **`dword_621117A8`**），全不中返回
  `E_NOINTERFACE`(0x80004002)；命中则 `*a3 = a1` 并 AddRef（`*a1 vtable[+4]`），返回 0。
- **证据**: `[ASM-VERIFIED]`（`v3 = a1[25]`=+0x64 的转发判定 + 三段 `memcmp` + `-2147467262`）
- **调用者**: 经 vtable（槽 0）
- **置信度**: high（**三个 IID 的具体值未对照 d3dx8.h**，见存疑）

### `0x620ABE55` — `[vt+4] MeshObj_GetVertexCount`
- **大小**: 10 B
- **摘要**: 直接返回 `*(this+0x58)` —— 顶点数 getter。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[eax+58h]`）
- **调用者**: 经 vtable（槽 4）
- **置信度**: high

### `0x620ABE5F` — `[vt+5] MeshObj_GetFaceCount`
- **大小**: 10 B
- **摘要**: 直接返回 `*(this+0x30)` —— 面数 getter。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 5）
- **置信度**: high（"面数"是按 `3 * faceCount` 的用法反推，见存疑）

### `0x620ABE69` — `[vt+6] MeshObj_GetField_4`
- **大小**: 10 B
- **摘要**: 直接返回 `*(this+0x4)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 6）
- **置信度**: high（**字段语义未明**）

### `0x620ABE73` — `[vt+8] MeshObj_GetField_8`
- **大小**: 10 B
- **摘要**: 直接返回 `*(this+0x8)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 8）
- **置信度**: high（**字段语义未明**）

### `0x620ABE7D` — `[vt+11] MeshObj_DrawSubset`
- **大小**: 58 B
- **摘要**: **`DrawSubset`**：`a3`（材质/属性指针）非空则先 `sub_620AB4CA` 把 IID 换成内部接口
  （失败即返回错误码），空则用 `a1[1]`（`+0x4`）作默认；再转发
  `(*a1 vtable[+0x28])(a1, a2, v5, a4, a5)`。
- **证据**: `[ASM-VERIFIED]`（`call sub_620AB4CA` + `call dword ptr [...]`；与 `341f3b09e1db` 的 `0x620B93F2` 同构）
- **调用者**: 经 vtable（槽 11）
- **置信度**: high

### `0x620ABEB7` — `[vt+12] MeshObj_GetStream_A`
- **大小**: 38 B
- **摘要**: `*a2 = *(this+0x28)`（第一套流对象）并对它 AddRef；`a2` 空返回 `D3DERR_INVALIDCALL`。
- **证据**: `[ASM-VERIFIED]`（先写 `*a2` **再** AddRef，与 `0x620ABD22` 的"先 AddRef 再写"顺序相反 —— 汇编确认）
- **调用者**: 经 vtable（槽 12）
- **置信度**: high

### `0x620ABEDD` — `[vt+13] MeshObj_GetStream_B`
- **大小**: 38 B
- **摘要**: 与 `0x620ABEB7` 同构，基址换成 `+0x3C`（第二套流对象）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 13）
- **置信度**: high

### `0x620ABF03` — `[vt+18] MeshObj_GetVertexDeclCopy`
- **大小**: 64 B
- **摘要**: 顶点声明读取：`a3` 非空则 `*a3 = *(this+0x54)`（声明元素数）；
  `a2` 非空且 `+0x50` 有数据时，`memcpy(a2, this+0x50, 20 * 元素数)` ——
  **每元素 20 B 的 `D3DVERTEXELEMENT8` 结构**。返回 0。
- **证据**: `[ASM-VERIFIED]`（`mov edx,[eax+54h]` / `mov esi,[eax+50h]` / `20 * count`）
- **调用者**: 经 vtable（槽 18）
- **置信度**: high

### `0x620B2D73` — `[vt+3] MeshObj_DrawAttrGroups`
- **大小**: 294 B
- **摘要**: **按属性组绘制**（`DrawSubset` 的批量版）：
  先设 3 个 D3D 状态（`vtable[+0x130]`=0x130 槽、`+0x14C`、`+0x154`）；
  再按 `*(this+0xC) & 0x10` 分两路：
  - **有位 0x10（有属性表）**：在 `20 B` 元素数组 `*(this+0x50)` 里线性找
    `elem[0] == a2` 的组（先试 `a2` 作直接下标并校验 `elem[0]==a2` 快速命中，否则顺序扫）；
    找到且 `elem[2]`（面数）非 0 则调 `vtable[+0x11C]` 绘制该组。
  - **无位 0x10**：遍历 `*(this+0x48)` 的 dword 属性数组，把**连续相同属性值的索引段**
    合并成一次绘制（`vtable[+0x11C](obj, 4, 0, this+0x30, start-3*runs, runs)`），
    段尾再补一次。
- **证据**: `[ASM-VERIFIED]`（`v6[2]`/`3*v6[1]`/`v10-3*v7` 的特征算式；`+284`=`+0x11C` 槽）
- **调用者**: 经 vtable（槽 3）
- **置信度**: high（**这是本批唯一的"算法型"函数，移植重点**）

### `0x620B2E99` — `[vt+7] MeshObj_GetFVFOrDecl_A`
- **大小**: 19 B
- **摘要**: 转发到 `sub_620AFF88(*(this+0x4), a2)` —— 把 `+0x4` 那个对象交给另一函数处理。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 经 vtable（槽 7）
- **置信度**: medium（`sub_620AFF88` 语义未展开，仅在批外）

### `0x620B2EAC` — `[vt+19] MeshObj_OptimizeInplace`（属性表重排）
- **大小**: **1082 B**（本批最大）
- **摘要**: **索引/属性表重排算法**：用 `Alloc` 建多张临时表（`v52`/`v53`/`v71`/`v61`…），
  遍历 `3 * *(this+0x48)` 个索引，按 `*(this+0x30)` 的属性值分组，
  处理后调 `sub_620B23FF` / `sub_620B244D` 做实际重排，
  最后 `sub_620AC52C`/`sub_620AC555` 解锁并 `free` 临时表。
- **证据**: `[ASM-VERIFIED]`（9 个局部数组 + `sub_620AC555` 锁/`sub_6209E820` 释放成对 + 7 个调用）
- **调用者**: 经 vtable（槽 19）
- **置信度**: medium（**1082 B 的大函数，我只核对了入口与调用序；分组/重排的核心循环未逐行精读**，见存疑）

### `0x620B379A` — `[vt+26] MeshObj_GenerateAdjacency`
- **大小**: 523 B
- **摘要**: **生成邻接表**（`GenerateAdjacency`）：调 `sub_620AC555` 解锁后用
  `sub_620ACD5B` 做主体计算，内部再调 `sub_620B39A5`；返回 `char`（成功/失败布尔）。
- **证据**: `[ASM-VERIFIED]`（`__thiscall` 形态 + `sub_620AC555` / `sub_620ACD5B` / `sub_620B39A5` 三调用）
- **调用者**: 经 vtable（槽 26）；**注意这是本批唯一 `__thiscall` 形态的**（其余全 `__stdcall`）
- **置信度**: medium（`sub_620ACD5B` 语义未展开）

### `0x620B76F4` — `[vt+2] MeshObj_ReleaseDecref`
- **大小**: 56 B
- **摘要**: 引用计数的**递减侧**（与槽 1 的 `0x620ABD06` 配对）：
  若 `+0x64` 有 COM 壳则调其 `vtable[+8]`（Release）并返回；
  否则 `--*(this+0x60)`，**减到 0 时**调 `sub_620ABC8C`（析构体）再 `CRT_Delete(this)`。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[esi+64h]` / `call dword ptr [ecx+8]` / `cmp eax,1` / `lea edi,[eax-1]`）
- **调用者**: 经 vtable（槽 2）
- **置信度**: high

### `0x620B834F` — `[vt+10] MeshObj_Clone`
- **大小**: 457 B
- **摘要**: **克隆网格对象**：参数校验（`flags & 0xFFFE2000` → `D3DERR_INVALIDCALL`）；
  `Alloc` 新对象后按 `flags & 1` 分两条路：`sub_620B77B4`（基类初始化）/
  `sub_620B81EF`（另一套初始化），再按 `a3` 走 `sub_620B8518` / `sub_620B86D5` / `sub_620B88A4`
  三条绑定路径之一，最后写 `*a5` 返回新对象。
- **证据**: `[ASM-VERIFIED]`（`0xFFFE2000` 校验 + 7 个调用 + `-2147024882` OOM 路径）
- **调用者**: 经 vtable（槽 10）
- **置信度**: high

### `0x620B8979` — `[vt+20] MeshObj_Optimize`
- **大小**: 628 B
- **摘要**: **网格优化**（`Optimize`）：`Alloc` 临时表 → `sub_620AC430`/`sub_620AC555` 锁 →
  `sub_620B454E`（计算）+ `sub_620B4A8A`（应用）→ 解锁释放。返回 HRESULT。
- **证据**: `[ASM-VERIFIED]`（8 个调用，`Alloc`/`free` 成对，无泄漏路径）
- **调用者**: 经 vtable（槽 20）
- **置信度**: medium（`sub_620B454E`/`sub_620B4A8A` 语义未展开）

### `0x620B8BED` — `[vt+21] MeshObj_Simplify`
- **大小**: **1150 B**（本批第二大）
- **摘要**: **网格简化**（`Simplify`）：签名为 `(this, float a2, int a3)`，`a2` 是**简化比例/LOD 阈值**。
  内部 `Alloc` 多张表，调 `sub_620AB7C0`、`sub_620AC430`、`sub_620AC52C`、`sub_620AC555`
  （锁）、**`sub_620B7FFE`**（我在 B006 那批已确认 `0x620B7FFE` 是 **heapsort**）作排序、
  最后 `sub_620B906B` 落结果。
- **证据**: `[ASM-VERIFIED]`（9 个调用，含 `sub_620B7FFE` heapsort 与 float 参数）
- **调用者**: 经 vtable（槽 21）
- **置信度**: medium（**简化算法主体未精读；但"用 heapsort 按误差排序后折叠"这个框架已由调用链确定**）

### `0x620C3392` — `[vt+24] MeshObj_LockAttributeBuffer`
- **大小**: 418 B
- **摘要**: **锁属性缓冲**（`LockAttributeBuffer`）：参数校验用
  `flags & 0xE0FE2000` / `flags & 0xFFFE3000` / `0xFFFFEFFF` 三重掩码；
  然后 `Alloc` 表 → `sub_620B32E6` / `sub_620B47C1` / `sub_620B81EF` 准备
  → `sub_620C2AB7`（**与上一批 `341f3b09e1db` 的 `0x620C35AD` 同一个下游**）执行锁定。
- **证据**: `[ASM-VERIFIED]`（三个掩码常量 + 7 调用；`sub_620C2AB7` 跨批重合已确认）
- **调用者**: 经 vtable（槽 24）
- **置信度**: high

### `0x620C3534` — `[vt+25] MeshObj_UnlockAttributeBuffer`
- **大小**: 121 B
- **摘要**: `LockAttributeBuffer` 的逆操作：掩码 `0xE0FFEFFF` 校验后调
  `sub_620AC555`（解锁）与 `sub_620C2AB7`（提交）完成解锁。
- **证据**: `[ASM-VERIFIED]`（`sub_620C2AB7` 与上一函数共用 → 同一缓冲的 lock/unlock 对）
- **调用者**: 经 vtable（槽 25）
- **置信度**: high

## 批次小结

- **已确认 21 / 存疑 5**（口径：明细 `**置信度**: high` = 已确认，`medium` = 存疑）
  - **存疑 5 个**（明细标 medium）：`0x620B2E99`、`0x620B2EAC`、`0x620B379A`、`0x620B8979`、`0x620B8BED`
    - `0x620B2EAC`（1082 B，槽 19）—— 只核对入口与调用序，属性分组/重排核心循环未逐行精读
    - `0x620B8BED`（1150 B，槽 21）—— 简化主体未精读；"heapsort 按误差排序后折叠"框架由调用链确定
    - `0x620B8979`（628 B，槽 20）—— `sub_620B454E`/`sub_620B4A8A` 未展开
    - `0x620B379A`（523 B，槽 26）—— `sub_620ACD5B` 未展开
    - `0x620B2E99`（槽 7）—— `sub_620AFF88` 未展开
  - **已确认 21 个**全部 `[ASM-VERIFIED]`。
  - 另有 3 条标 high 但留未明点（不占存疑名额）：`0x620ABE5F` 的"面数"是按 `3*faceCount` 反推、
    `0x620ABE69`/`0x620ABE73` 的字段语义未明、`0x620ABDE7` 的三个 IID 未对照 `d3dx8.h`。

- **本批是纯业务吗：不是。26/26 全是 D3DX8 接口族，业务量 0。**

- **★ 漏筛报告（第三类，仍未被任何规则覆盖）**：
  本批既不是 IAT 导入桩（都有真实 `proc near` 函数体）、不是 COLLAPSED（都展开了）、
  不含 STL 哨兵、不在 libjpeg/zlib 区间、也不含 `sub_620E426A`。
  它的唯一稳定特征是**"26 个 EA 同属一张 `.rdata` vtable"**。

  > **建议新增判据（vtable 成员法）**：
  > 从 `Iks2DGrp.dll.asm` 提取所有 `off_XXXXXXXX dd offset sub_YYYYYYYY` 开头的块（我实测全 DLL **127 张 vtable**），
  > 若某批次中 **≥ 60% 的 EA 落在同一张 vtable 内** ⇒ 该批是一个 COM/C++ 接口族，
  > 按接口层处理（库或基础设施），**不按业务计**。
  >
  > 更进一步：**用 vtable 反推补全**。本批 27 槽里有 1 个（`0x620ABDE2` 槽 23）不在批内，
  > 这种"批次切分把 vtable 切碎了"的情况应自动补全，否则证据链永远差一格。

- **关键线索（给主程）**：
  1. **`off_62110C30` 是 `ID3DXBaseMesh`/`ID3DXMesh` 的实现表**，27 槽对应
     `QueryInterface(0)` / `AddRef(1)` / `Release(2)` / `DrawSubset(11)` /
     `GetDevice(9)` / `LockAttributeBuffer(24)` / `UnlockAttributeBuffer(25)` /
     `GenerateAdjacency(26)` / `Optimize(20)` / `Simplify(21)` / `Clone(10)` 等。
     **槽位顺序与 D3DX8 的 `ID3DXMesh` 声明顺序一致**，可据此逐槽定名。
  2. **两套流对象并存**：`+0x28`（槽 14/15/12）与 `+0x3C`（槽 16/17/13），
     对应 `SetStreamSource` 的两条路径 —— 与任务书"16/32 位索引双轨"是同一设计的两面。
  3. **`0x620B2D73`（槽 3）是本批唯一纯算法**：无属性表时，它把
     "连续同属性值的索引段"合并成一次 draw call（`runs` 计数、`start-3*runs` 回退），
     **这是减少 draw call 的关键优化，移植必做**。
  4. **`0x620B8BED`（槽 21）确认调用 `sub_620B7FFE`** —— 我在之前批次已实证
     `0x620B7FFE` 是 **heapsort**。所以网格简化 = **按误差 heapsort 后折叠**，
     与 D3DX `Simplify` 的标准做法一致。
  5. `sub_620C2AB7` 在**本批**（槽 24/25）与**上一批 `341f3b09e1db`**（`0x620C35AD`）都出现 ⇒
     它是属性缓冲 lock/unlock/提交的**公共下游**，建议优先归档。

- **需要主程跟进**：
  1. 采纳 **vtable 成员法**判据（上面那条），把本批 26 个按接口层剔除（业务量 0）。
  2. **补 `0x620ABDE2`（`off_62110C30` 槽 23）** —— 本批唯一缺口，5 B，建议一并归档。
  3. 本批依赖但**不在 EA 列表**的关键下游（我只读签名未展开），按优先级：
     **`sub_620C2AB7`**（属性缓冲提交，跨两批重合）、**`sub_620B7FFE`**（heapsort，已知）、
     `sub_620B454E`/`sub_620B4A8A`（优化计算/应用）、`sub_620B23FF`/`sub_620B244D`（重排）、
     `sub_620ACD5B`（邻接计算）、`sub_620AB4CA`（IID→接口）、`sub_620B81EF`/`sub_620B77B4`（对象初始化两路）。
  4. `0x620ABDE7`（槽 0 `QueryInterface`）用 IID `dword_621117A8`，
     而上一批 `0x620B9325` 用 `dword_62111798` —— **两者不同**，说明至少有两个网格接口版本。
     建议主程对照 `d3dx8.h` 把 4 个 IID 全部定名。
