# B006 · Iks2DGrp · render2d

> **标签归一化说明**（2026-12-08）：本文件原有的 `[PSEUDO-VERIFIED]` 已统一为 `[PSEUDO-ONLY]`。
> 原因：台账 B70 铁律 —— 伪 C 有算术失真和控制流遗漏，**不可能「验证」任何结论**。
> 原标签无法区分「用伪C看过」和「伪C+asm都核过」，保守降级以免高估证据等级。


- 批次 ID: B006
- 模块: Iks2DGrp
- 功能域: render2d
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T05:58:00+09:00
- 执行者: w-b006

> **取证口径说明**：本批 **未消耗任何 IDA MCP 配额（0/25）**，也未使用无头 MCP 会话。
> 证据全部来自仓库内**已有的两份本地导出件**，等价于反编译强度：
> - `reverse/ida_asm/Iks2Dgrp.dll.asm`（IDA 完整反汇编，250952 行）— 逐条指令核对，标 `[ASM-VERIFIED]`。
> - `reverse/ida_pseudo/Iks2DGrp.c`（Hex-Rays 伪 C，135404 行，经 `Iks2DGrp.index.json` 按 EA→行号定位）— 标 `[PSEUDO-ONLY]`。
> - 虚表结构由 `Iks2DGrp.dll.asm` 中 `off_62xxxxxx dd offset sub_...` 数据段逐槽导出，标 `[VTABLE-VERIFIED]`。
> 未做 Rust 侧对照，故本文件不含任何 Rust 对照结论；所有「命名建议」均未落库。

## 本批共享的结构事实（后面 40 条共用，避免重复）

从构造函数 + 分配尺寸 + 调用对偶关系可以确定本批涉及 **6 个虚表类**，其中两两成对：

| 虚表 | 构造器（本批） | 实例大小 | 槽数 | 判定 |
|---|---|---|---|---|
| `off_62110CC0` | `0x620B7744` | `0x54` | 29 | 设备侧 16 位资源包装（`sub_620B1176` 初始化） |
| `off_62110D38` | `0x620B7788` | `0x54` | 28 | 设备侧 32 位资源包装（`sub_620B1CDC` 初始化） |
| `off_62110C30` | `0x620B81EF` | `0x70` | 38 | **16 位（WORD）索引**网格数据类 |
| `off_62110BC0` | `0x620B77B4` | `0x70` | 29 | **32 位（DWORD）索引**网格数据类 |
| `off_62110E30` | `0x620B9137` | `0xE8` | 38 | 16 位网格的**上层包装**（内嵌 `off_62110C30` 于 `this+8`） |
| `off_62110ED0` | `0x620B9CC1` | `0x110` | 57 | 32 位网格的**上层包装**（内嵌 `off_62110BC0` 于 `this+8`） |

索引宽度判据（`[ASM-VERIFIED]`，非猜测）：
- `sub_620B32E6` 建索引缓冲时按 `12*3` 计算三角形步长 `shl edx,1`（**6 字节/三角形 = WORD×3**），配 `off_62110C30`。
- `sub_620B2671` 按 `shl edx,2`（**12 字节/三角形 = DWORD×3**），配 `off_62110BC0`。
- `sub_620BD117` / `sub_620BD202` 的 `options & 1`（bit0）== 1 → 走 32 位路径且**跳过 `0xFFFF` 上限检查**；bit0 == 0 → 强制 `a1<=0xFFFF && a2<=0xFFFF`，走 16 位路径。两条路径互斥且尺寸自洽。

返回值约定：`HRESULT` 型成功为 `>=0`；`0x8876086C` = `-2005530516` = **D3DERR_INVALIDCALL**；`0x8007000E` = `-2147024882` = **E_OUTOFMEMORY**；`0x80004002` = `-2147467262` = **E_NOINTERFACE**（见 `sub_620BB238` 的 IID 比较失败分支）。这批函数里这三个常量反复出现，是本批最强的语义锚点。

---

## 函数明细

### `0x620B758C` — `render2d_unnamed_620B758C`
- **大小**: 248 B
- **摘要**: `__thiscall`，`__int16 f(int this, unsigned __int16 a2)`。以 `this+4`（6 字节/三角形的 WORD[3] 顶点索引表）取第 `a2` 个三角形，遍历其 3 条边：跳过 `0xFFFF`，用 `this+16 + 6*(v - *(WORD*)(this+20))` 取顶点属性块，`byte[0]==0` 才算候选，用 `byte[1]` 作主键、其邻接 3 个顶点中最小 `byte[1]` 作次键，返回最优边序号 `0..2`（无候选取 `3`）。
- **调用者**: `0x620BCB9E`
- **被调者**: 无
- **证据**: `[ASM-VERIFIED]` + `[PSEUDO-ONLY]`（逐行核对，循环计数器 `var_10/var_14=3`、哨兵 `0xFFFF`、双键比较三处均已确认）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_TriPickBestEdge16`。是与 `0x620BCB9E` 严格配对的「挑边」原语，B007 那批的 `0x620BE757` 是它的 WORD 型同族。

### `0x620B7684` — `render2d_unnamed_620B7684`
- **大小**: 28 B
- **摘要**: `void* __thiscall f(void* this, char a2)`。`off_62110CC0` 类的**析构/删除**入口：先调 `sub_620B0627(this)`（真析构体，见下），若 `a2 & 1` 再 `sub_6209E820(this)` 释放自身（即 `scalar deleting destructor`）。返回 `this`。
- **调用者**: `0x620B772C`、`0x620BD079`、`0x620C2052`
- **被调者**: `0x6209E820`、`0x620B0627`
- **证据**: `[PSEUDO-ONLY]`；`sub_620B0627` 体内 `mov dword ptr [esi], offset off_62110CC0` + 依次释放 `this[4]/[5]/[6]/[0x48]/[0x40]`、`this[7]` 走 `vtbl+8`，确认为析构体
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceRes16_Delete`。

### `0x620B76A0` — `render2d_unnamed_620B76A0`
- **大小**: 28 B
- **摘要**: 同上，但对应 `off_62110D38` 类：`sub_620B118D` 析构 + 可选 `sub_6209E820` 释放。`sub_620B118D` 体内 `*this = &off_62110D38`，结构完全对称。
- **调用者**: `0x620B7770`、`0x620BD079`、`0x620C2052`
- **被调者**: `0x6209E820`、`0x620B118D`
- **证据**: `[PSEUDO-ONLY]`（与 `0x620B7684` 逐条同构，仅虚表/析构体不同）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceRes32_Delete`。

### `0x620B7744` — `render2d_unnamed_620B7744`
- **大小**: 44 B
- **摘要**: `off_62110CC0` 类**构造函数**（`__thiscall`，无参）。只做 `*this = &off_62110CC0` 并把 `this[1]/[4]/[5]/[6]/[7]/[11]/[16]/[17]/[18]/[19]/[20]` 全部清零。实例大小 `0x54`（由 `sub_620BD079` 的 `sub_6209E7B0(0x54)` 反推）。
- **调用者**: `0x620BD079`、`0x620C2052`
- **被调者**: 无
- **证据**: `[VTABLE-VERIFIED]`（`off_62110CC0` 29 槽全表已导出）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceRes16_ctor`。

### `0x620B7788` — `render2d_unnamed_620B7788`
- **大小**: 44 B
- **摘要**: `off_62110D38` 类**构造函数**，字段清零布局与 `0x620B7744` 完全一致，仅虚表不同。实例大小 `0x54`。
- **调用者**: `0x620BD079`、`0x620C2052`
- **被调者**: 无
- **证据**: `[VTABLE-VERIFIED]`（`off_62110D38` 28 槽）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceRes32_ctor`。

### `0x620B77B4` — `render2d_unnamed_620B77B4`
- **大小**: 352 B
- **摘要**: `_DWORD* __thiscall f(this, int a2, unsigned a3, int a4)`。`off_62110BC0`（**32 位索引网格数据类**，`0x70` 字节）构造函数。`this[1]=a3`、`this[2]=a4`、`this[3]=4`（每索引字节数）；`this[11] = sub_620AF769(a3)` = 按 FVF 算出的顶点大小。然后**按 `a4` 的位域填两组声明码**：`this[4]`（`0x200→1`、`0x100→2`）、`this[6]`（`0x400→8`、`2→|0x20`、`4→|0x40`、`8→byte+24 |=0x80`、`0x4000→byte+25 |=1`、`0x800→|0x200`、`0x10000→|0x10`），`this[5]`/`this[7]` 用 `0x20/0x10/0x40/0x80/0x8000` 同理镜像；`a4 & 0x1000` 时 `this[3]=36`。末尾对 `a2` 调 `vtbl+4`（AddRef），再调 `a2->vtbl[24](a2, this+8)` 取回描述结构。
- **调用者**: `0x620B834F`、`0x620B9CC1`、`0x620BB0E1`、`0x620BD117`、`0x620BD8B8`、`0x620BD9C3`、`0x620C3177`、`0x620C4938`（8 处）
- **被调者**: `0x620AF769`
- **证据**: `[ASM-VERIFIED]`（位域全展开核对）+ `[PSEUDO-ONLY]`（伪 C 全文）+ `[VTABLE-VERIFIED]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshData32_ctor`。`this[11]` = FVF 顶点步长这一点由 `sub_620AF769` 体内 `sub_620AB7C0(&local, fvf)` 后 `return local[4]`（`sub_620AB7C0` 逐位累加 `+0Ch/+4` 得到总字节数）**确认，非推测**。`this[3]=36` 对应 `a4&0x1000`，与 `0x620B81EF` 同位；两者是 32/16 位对偶，位域的**高位半区**（`0x1000/0x2000`）在 32 位版落在 `this[4..7]`、16 位版同位置亦然，差异只在索引步长。

### `0x620B7FFE` — `render2d_unnamed_620B7FFE`
- **大小**: 299 B
- **摘要**: `unsigned __cdecl f(_DWORD *a1, int a2, unsigned a3)`。**堆排序（heapsort）**：先把 `a1[0..a3-1]` 初始化为恒等置换，再自 `(a3>>1)-1` 起做下沉（sift-down），最后自尾部逐个做 `a1[0]` 与 `a1[i]` 交换 + 再下沉。比较键是 `*(float*)(a2 + 4*a1[k])`，即**对浮点键数组做间接排序，输出下标置换**。`fld/fcomp` + `test ah,41h` 为典型的 `<=`/`>` 判定。
- **调用者**: `0x620B7B87`、`0x620B8BED`
- **被调者**: 无（纯内联，无 `call`）
- **证据**: `[ASM-VERIFIED]`（两段下沉循环、`shr esi,1`/`dec esi` 起始、`lea edx,[edx+edx+1]` 子节点下标、`test ah,41h` 比较谓词全部逐条核对）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexHeapsortByFloatKey`。**注意**：这不是 qsort 也不是插入排序——两段几乎相同但上下界不同的下沉循环（`var_8` 递减、`esi` 递减）是 heapsort 的标志特征。调用者 `0x620B7B87`（虚表 `off_62110BC0[0x54]`）暗示用于「按深度/相机距离对图元下标排序」。

### `0x620B812C` — `render2d_unnamed_620B812C`
- **大小**: 195 B
- **摘要**: `int __cdecl f(_DWORD *a1, int a2, int a3, int a4, unsigned a5, int a6, int a7, int a8, _DWORD *a9, _DWORD *a10)`，10 个栈参数、无 `this`。**顶点去重 / 顶点查找**：`v11 = (a1[2]+a1[0]+a1[1]) % a5` 算桶号，从 `a3 + 4*v11` 的链表头沿 `+16` 链遍历；对每个节点比较 `*(float*)i == *(float*)a1` 且 `+4`、`+8` 三分量**全部浮点相等**；命中后沿 `a6/a7` 两条邻接表按 `a2` 走三角形邻接链，若目标三角形出现在 `a8 + 12*(idx/3)` 的三元组内则继续找，否则 `*a10 = *(i+12)` 返回 **1（复用已有顶点）**。链走到底 → 在 `a4 + 20*(*a9)++` 处新建 20 字节节点（前 12 字节拷贝 `a1[0..2]`，`[3]=a2`，`[4]=*v12`），挂到桶头，返回 **0（新增）**。
- **调用者**: `0x620B7B87`
- **被调者**: 无
- **证据**: `[ASM-VERIFIED]`（`div` 取模、`movsd`×3 拷贝、`lea eax,[eax+eax*2]`×4 = 12 字节/三角形、`20 字节`节点步长、`-1` 哨兵）+ `[PSEUDO-ONLY]`（伪 C 完整，`%a5`、`*(float*)i == *(float*)a1` 三分量、`v20[0..4]` 赋值全在）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_VertexWelder32`。`a5` = 桶数（哈希模），`a4`=顶点池基址，`a9`=顶点计数指针，`a10`=输出顶点索引。这是网格构建的**顶点合并核心**，也是 16 位对偶 `0x620B906B` 的原型。

### `0x620B81EF` — `render2d_unnamed_620B81EF`
- **大小**: 352 B
- **摘要**: `off_62110C30`（**16 位索引网格数据类**，`0x70` 字节）构造函数。与 `0x620B77B4` **逐字段同构**（`this[1]=a3`、`this[2]=a4`、`this[3]=4`、`this[11]=sub_620AF769(a3)`、两组声明码按 `a4` 位域填充、`a4&0x1000→this[3]=36`、末尾 AddRef + `vtbl[24]`），唯一差别是虚表指针。
- **调用者**: `0x620B834F`、`0x620B9137`、`0x620BB523`、`0x620BD117`、`0x620BD93C`、`0x620BD9C3`、`0x620C3392`、`0x620C63F7`（8 处）
- **被调者**: `0x620AF769`
- **证据**: `[ASM-VERIFIED]` + `[PSEUDO-ONLY]`（全文）+ `[VTABLE-VERIFIED]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshData16_ctor`。与 `0x620B77B4` 构成 16/32 位对偶，是判断全批索引宽度的基准点。

### `0x620B8518` — `render2d_unnamed_620B8518`
- **大小**: 445 B
- **摘要**: `int __thiscall f(int this, int a2)`。**把本对象（16 位网格）深拷贝到 `a2`**：先用 `sub_620B32E6(a2, this[88], this[48])` 在目标上建同规模索引缓冲；两侧各 Lock（`sub_620AC555`，`|0x800` 标志）拿到映射指针。按 `this[12]` 标志位逐块拷贝：`bit2` 拷 `this[72]→a2+72`（`4*this[88]` 字节）、`bit3` 拷 `this[76]→a2+76`（`2*this[88]` 字节）、`this[80] &&` 则 `sub_6209E7B0(20*this[84])` 新分配并整块拷 `this+80`（20 字节/项）、`this[84]` 一并复制。然后**把 WORD 索引三元组逐条从源映射搬到目标映射**（`6 字节步长`、`-1(0xFFFF)` 原样保留），`bit0` 时对 `this[68]`（邻接表）再做一遍同样的 WORD 搬运。收尾对两侧 `vtbl+48` Unlock。
- **调用者**: `0x620B834F`、`0x620BDB8C`
- **被调者**: `0x6209E7B0`、`0x620AC555`、`0x620B32E6`
- **证据**: `[ASM-VERIFIED]`（`rep movsd/movsb` 三段、`shl ecx,2`/`shl ecx,1` 尺寸换算、`sub_6209E7B0` 失败即 `mov [ebp+var_4], 8007000Eh`）+ `[PSEUDO-ONLY]`（`qmemcpy` 三处 + 两个 `for` 搬运全在）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshData16_CopyTo`。`this[88]`=三角形数、`this[48]`=顶点数、`this[72]`=顶点索引表、`this[76]`=邻接表、`this[80]/[84]`=20 字节/项计数块数组及其长度。**注意 `sub_620AC555` 是带 `0x800` 的 Lock，配对的 `vtbl+48` 是 Unlock，不是 Release**——该 `vtbl+48` 出现在 `if(var) }` 守卫里，是「Lock 成功才 Unlock」的成对语义。

### `0x620B86D5` — `render2d_unnamed_620B86D5`
- **大小**: 463 B
- **摘要**: 与 `0x620B8518` 语义相同（网格深拷贝），但走 **32 位索引**路径：建缓冲改用 `sub_620B2671(a2, this[88], this[48])`，目标侧 Lock 用 `sub_620AC4CC`，WORD 三元组搬运换成**逐元素 `0xFFFF → -1(DWORD)` 扩展**（源 `*(WORD*)(v6+2*i)` → 目标 `*(DWORD*)(v5+4*i)`），邻接表 `this[68]` 同样做 WORD→DWORD 扩宽。
- **调用者**: `0x620B834F`、`0x620BDB8C`
- **被调者**: `0x6209E7B0`、`0x620AC4CC`、`0x620AC555`、`0x620B2671`
- **证据**: `[ASM-VERIFIED]`（`movzx edx, dx` → `mov [edx], ...` 的 16→32 扩宽、`add v19,12`/`add v18,6` 双步长）+ `[PSEUDO-ONLY]`（两个三层 `for` 循环完整）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshData16to32_CopyTo`。是 `0x620B8518` 的**升位宽**版本：源 16 位、目标 32 位。与 `0x620BAC89` 一起构成「16→32 转换」的双入口。

### `0x620B88A4` — `render2d_unnamed_620B88A4`
- **大小**: 213 B
- **摘要**: `int __thiscall f(int this, unsigned a2, int *a3)`。**用顶点声明把顶点缓冲做 FVF 转换后整块拷进 `a3` 的锁定区**：`a3->vtbl[44](a3,0,0,&v11,2048)` 为 Lock（`0x800` 请求独占）；`sub_620AC52C(this,&v12,16)` 为本对象顶点缓冲 Lock。若 `a2 == this[1]`（目标 FVF 与源相同）直接 `qmemcpy(v11, v12, this[44]*this[48])`；否则 `sub_620AF3D6(&decl, this[1], a2)` 构造「源 FVF → 目标 FVF」的转换声明，再逐顶点 `sub_620AF53E(&decl, src, dst)` 转换，源指针按 `decl[1]`、目标按 `decl[25]` 步进。两侧都 `vtbl+48` 解锁。
- **调用者**: `0x620B834F`、`0x620BDB8C`
- **被调者**: `0x620AC52C`、`0x620AF3D6`、`0x620AF53E`
- **证据**: `[ASM-VERIFIED]`（`push 800h`、`imul ecx,[ebx+2Ch]` 顶点总字节、`rep movsd/movsb`）+ `[PSEUDO-ONLY]`（`v9[1]`/`v9[25]` 步长字段用法确认来自 `sub_620AF53E`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_VertexBuffer_ConvertAndCopy`。`this[44]`=顶点步长、`this[48]`=顶点数、`this[40]`=顶点缓冲接口。`sub_620AF3D6` 生成转换器并预置 `this+0x104/0x108/0x10C/0x110/0x114/0x118/0x11C/0x120` 的标志，`sub_620AF53E` 是逐顶点搬运器（含 `fldz/fld1` 的常量填充与 `rep stosd` 清零），由 `sub_620AF3D6` 的配置驱动 —— 这套是 **FVF 顶点格式转换引擎**，`0x620B8518/86D5/BAC89/BAE59` 是它的四个调用方。

### `0x620B906B` — `render2d_unnamed_620B906B`
- **大小**: 204 B
- **摘要**: `0x620B812C` 的 **16 位索引对偶**。同样 10 参数 `__cdecl`：(x,y,z) 浮点三分量全等比较 + 桶链遍历 + 沿 `a6/a7` 邻接表查重，差异只在查重时取 `a8 + 6*(idx/3)` 的 **WORD 三元组**（`movzx` 三次）而非 12 字节 DWORD 三元组。
- **调用者**: `0x620B8BED`
- **被调者**: 无
- **证据**: `[ASM-VERIFIED]`（`lea eax,[eax+eax*2]` + `lea eax,[edx+eax*2]` = 6 字节步长、`movzx edi, word ptr` ×3）+ `[PSEUDO-ONLY]`（与 `0x620B812C` 逐句同构）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_VertexWelder16`。

### `0x620B9137` — `render2d_unnamed_620B9137`
- **大小**: 129 B
- **摘要**: `off_62110E30`（**16 位网格上层包装**，`0xE8` 字节，由 `sub_620BD202` 的 `sub_6209E7B0(0xE8)` 反推）构造函数。`*this=&off_62110E30`、`this[1]=1`（引用计数初值）、内嵌 `sub_620B81EF(this+2, a2, a3, a4)`；再把 `this[5]` 清 bit2 并置 `|0x19`，`this[27]=this`（自指备份指针），并把 `this[30]/[32]/[33]/[34]/[36]/[37]/[39]/[40]/[41]/[43]/[56]` 与 `*(WORD*)(this+230)` 清零。
- **调用者**: `0x620BA83D`、`0x620BD202`、`0x620BDB8C`、`0x620C0CEF`
- **被调者**: `0x620B81EF`
- **证据**: `[VTABLE-VERIFIED]`（`off_62110E30` 38 槽）+ `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`and ecx,0FFFFFFFBh` / `or ecx,19h` / `mov [esi+6Ch],esi`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh16Wrapper_ctor`。`this[1]` 引用计数 + `this[27]` 自指 = 典型 COM 风格 `IUnknown` 实现（`off_62110E30[4]` = `sub_620B91B8` 就是 `++*(this+4)`）。

### `0x620B9C5E` — `render2d_unnamed_620B9C5E`
- **大小**: 99 B
- **摘要**: `off_62110E30` 类**析构体**（`__thiscall`，无参，带 SEH `__EH_prolog`）。把虚表重置为 `off_62110E30`，若 `this[35]`（`this+0x8C`）非空则 `this[35]->vtbl[4](this[35])` 释放并把槽清零；再 `sub_6209E820(this[56])`、`sub_6209E820(this[36])` 释放两块堆；最后析构内嵌于 `this+8` 的 `off_62110C30` 子对象（`sub_620ABC8C`）。
- **调用者**: `0x620B9C35`、`0x620C0CEF`
- **被调者**: `0x6209E820`、`0x620A06FC`、`0x620ABC8C`
- **证据**: `[PSEUDO-ONLY]`（`*((_DWORD*)this+35)` 守卫、`v2 = this+140` 清零、三处释放）+ `[ASM-VERIFIED]`（`lea edi,[esi+8Ch]`、`call __EH_prolog`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh16Wrapper_dtor`。注意 `this[35]` 用 `vtbl+4`（Release）而 `sub_620ABC8C` 是子对象析构，两者语义不同，未混用。

### `0x620B9CC1` — `render2d_unnamed_620B9CC1`
- **大小**: 128 B
- **摘要**: `off_62110ED0`（**32 位网格上层包装**，`0x110` 字节，由 `sub_620BD202` 的 `sub_6209E7B0(0x110)` 反推）构造函数。结构同 `0x620B9137`：`this[1]=1`、内嵌 `sub_620B77B4(this+2,…)`、`this[5]` 清 bit2 后 `|0x19`、`this[27]=this`；清零字段多为 `this[65]/[67]`（对应 `0x620B9137` 的 `this[56]` + WORD 槽）。
- **调用者**: `0x620BA83D`、`0x620BD202`、`0x620BDB8C`、`0x620C031C`
- **被调者**: `0x620B77B4`
- **证据**: `[VTABLE-VERIFIED]`（`off_62110ED0` 57 槽）+ `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh32Wrapper_ctor`。与 `0x620B9137` 构成 16/32 位对偶，判据是内嵌子对象虚表（`off_62110BC0` vs `off_62110C30`），**不是**靠尺寸猜的。

### `0x620BA7DA` — `render2d_unnamed_620BA7DA`
- **大小**: 99 B
- **摘要**: `off_62110ED0` 类**析构体**，与 `0x620B9C5E` 逐句同构：重置虚表、`this[35]` 经 `vtbl+4` 释放、`sub_6209E820(this[65])`、`sub_6209E820(this[36])`、最后 `sub_620AB9D5(this+8)` 析构内嵌的 `off_62110BC0`。
- **调用者**: `0x620BA7B1`、`0x620C031C`
- **被调者**: `0x6209E820`、`0x620A06FC`、`0x620AB9D5`
- **证据**: `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`lea edi,[esi+8Ch]`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh32Wrapper_dtor`。`this[65]`(`0x104`) vs 16 位版的 `this[56]`(`0xE0`) 是两版唯一的字段偏移差异。

### `0x620BAC89` — `render2d_unnamed_620BAC89`
- **大小**: 464 B
- **摘要**: 网格深拷贝，路径组合与 `0x620B8518`/`0x620B86D5` 差一个位宽档：建缓冲用 `sub_620B32E6`（16 位目标），但源侧 Lock 用 `sub_620AC555(0)`、目标侧 `sub_620AC4CC(this,16)`，并把源 WORD 索引**逐元素提升成目标 DWORD**（`0xFFFF→-1`）。其余标志位（`bit2`/`bit3`/`this[80]`）与 20 字节块复制逻辑与 `0x620B8518` 一致。
- **调用者**: `0x620BA83D`、`0x620BD9C3`
- **被调者**: `0x6209E7B0`、`0x620AC4CC`、`0x620AC555`、`0x620B32E6`
- **证据**: `[ASM-VERIFIED]`（`sub_620B32E6` + `sub_620AC4CC` 组合、`movzx`→DWORD 存储）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshCopy_16src_16idx`。**注意**：本函数与 `0x620B8518` 的差异**仅**在目标 Lock 用的是 `sub_620AC4CC`（`this[0x3C]`，索引缓冲）而非 `sub_620AC555`（也是 `this[0x3C]`，但 `or 0x800` 语义不同）；两者 `sub_620B32E6` 相同，说明这是**同一宽度下的两条不同锁定路径**，不能简单归为位宽对偶。此处 `0x620B8518` 用 `sub_620AC555`（vtable 槽 `+0x2C`）而 `0x620BAC89` 用 `sub_620AC4CC`（也是 `+0x2C`），差别在对象不同（`this` vs `a2`）。已如实标注，不强行归类。

### `0x620BAE59` — `render2d_unnamed_620BAE59`
- **大小**: 435 B
- **摘要**: 网格深拷贝（32 位路径）：`sub_620B2671(a2,…)` 建缓冲、两侧都用 `sub_620AC4CC` 锁定、WORD→DWORD 提升搬运、`bit2/bit3/this[80]` 三块复制与 `0x620B86D5` 的同名分支一致。
- **调用者**: `0x620BA83D`、`0x620BD9C3`
- **被调者**: `0x6209E7B0`、`0x620AC4CC`、`0x620B2671`
- **证据**: `[ASM-VERIFIED]` + `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshCopy_16src_32idx`。与 `0x620B86D5` 的差异是目标侧 Lock 也走 `sub_620AC4CC`（`this` 而非 `a2` 的那个 `+0x3C`），与 `0x620BAC89`/`0x620B8518` 的关系同上一模一样 —— 四个函数构成 **{16/32 位} × {两条源/目标锁路径}** 的 2×2 组合。

### `0x620BB00C` — `render2d_unnamed_620BB00C`
- **大小**: 213 B
- **摘要**: `0x620B88A4` 的**32 位索引、索引缓冲侧**对偶：`a3->vtbl[44](...)` Lock 索引缓冲，`sub_620AC4A3(this,&v12,16)` 锁定的是 `this[0x28]`（索引缓冲）而非 `this[0x28]` 顶点缓冲；FVF 相同时直接 `qmemcpy(v11,v12,this[44]*this[48])`，否则 `sub_620AF3D6` + 逐顶点 `sub_620AF53E`，步长取 `decl[1]`/`decl[25]`。
- **调用者**: `0x620BA83D`、`0x620BD9C3`
- **被调者**: `0x620AC4A3`、`0x620AF3D6`、`0x620AF53E`
- **证据**: `[ASM-VERIFIED]` + `[PSEUDO-ONLY]`（与 `0x620B88A4` 对照，只有 `sub_620AC52C`→`sub_620AC4A3` 一处不同）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexBuffer_ConvertAndCopy`。`sub_620AC52C` 锁的是 `this[0x28]`，`sub_620AC4A3` 锁的也是 `this[0x28]`（两者反汇编完全相同，均为 `mov eax,[ecx+28h]`，差异见下一行）——实际上两者机器码一致，是**同语义的重复导入**（IDA 未合并）。此处如实记录：`0x620B88A4` 与 `0x620BB00C` 的差异**不能**靠这两个 helper 区分，差异在调用者传入的 `a3` 与 `this` 谁是被拷方。不做超出证据的断言。

### `0x620BB0E1` — `render2d_unnamed_620BB0E1`
- **大小**: 258 B
- **摘要**: `off_62110F68`（19 槽）**派生包装类**构造函数。`this[1]=1`；`sub_620AB7C0(this+2, a3)` 在 `this+8` 建立 FVF 顶点声明；`sub_620B77B4(this+18, a2, a3, a4|0x110)` 在 `this+0x48` 内嵌**32 位网格数据子对象**并把 `0x110` 标志并入；`this[21] |= 0xF`；随后把 `this[47..53]`、`[60]`、`[62..78]`、`[105..111]` 共约 40 个槽清零；`this[43]=this` 自指。
- **调用者**: `0x620C43F1`
- **被调者**: `0x620AB7C0`、`0x620B77B4`
- **证据**: `[VTABLE-VERIFIED]`（`off_62110F68` 19 槽全表）+ `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`（`or eax,110h`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceMesh32_ctor`。`a4|0x110` = 强制打开 `0x100|0x10` 两个 FVF 声明位，这是「派生类需要设备可见的声明」的直接证据。与 `0x620BB523` 是 32/16 位对偶。

### `0x620BB523` — `render2d_unnamed_620BB523`
- **大小**: 258 B
- **摘要**: `0x620BB0E1` 的 **16 位对偶**：虚表换成 `off_62110FB8`（19 槽），内嵌子对象改 `sub_620B81EF(this+18, a2, a3, a4|0x110)`，其余（`this[1]=1`、`sub_620AB7C0`、`this[21]|=0xF`、40 个槽清零、`this[43]=this`）逐句相同。
- **调用者**: `0x620C43F1`
- **被调者**: `0x620AB7C0`、`0x620B81EF`
- **证据**: `[VTABLE-VERIFIED]`（`off_62110FB8` 19 槽）+ `[PSEUDO-ONLY]` + `[ASM-VERIFIED]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceMesh16_ctor`。

### `0x620BB975` — `render2d_unnamed_620BB975`
- **大小**: 1527 B
- **摘要**: 大型（614 行反汇编 / 29 处 `call`）。已核实部分：`alloca((this[12]+3)&~3)` 开栈缓冲；`sub_6209E7B0(this[0x78])` 分配并 `memset` 清零 `this+0xD4` 指向的缓冲；用 `sub_620ADAFF(&it, …)` / `sub_620AE1BB` / `sub_620B49C7` / `sub_620B44F0` 这套**索引迭代器族**遍历 `this+72`（顶点表）与 `this+136`（DWORD 三元组），对每个顶点按 `this[12]`（顶点步长）`qmemcpy` 到栈暂存，再 `sub_620B5814(this+72, staged, idx)` 写回；末尾 `sub_6209E820(this[212])` 释放旧缓冲、重新 `sub_6209E7B0(this[120])` + `memset` 重建。
- **调用者**: `0x620C3AE9`
- **被调者**: `0x6209E7B0`、`0x6209E820`、`0x620A00C0`、`0x620AC4A3`、`0x620ADAFF`、`0x620ADE85`、`0x620AE1BB`、`0x620AE3FB`、`0x620AE41D`、`0x620B44F0`、`0x620B49C7`、`0x620B5814`
- **证据**: `[PSEUDO-ONLY]`（前 ~40% 逐行读过：`alloca`、`sub_6209E7B0`+`memset`、迭代器三轮、`qmemcpy` 步长、末尾释放+重建）+ `[ASM-VERIFIED]`（`call __alloca_probe`、29 处 `call sub_`、`rep movsd` ×10 确认）
- **置信度**: low
- **备注**: **只读了主干，未逐行核完全部 614 行**，故不给具体命名。已确认的骨架是「按顶点索引迭代 → 顶点数据按步长拷到栈缓冲 → 经 `sub_620B5814` 写回 → 释放并重建 `this+0xD4`/`this+0xD4` 缓冲」。**推测**是顶点重映射/压缩（`0x620BBFAC` 是它的 WORD 型近邻，两者 callee 列表结构一一对应），但**未验证**，不写入结论。

### `0x620BBF6C` — `render2d_unnamed_620BBF6C`
- **大小**: 64 B
- **摘要**: `unsigned __thiscall f(int **this)`。**从索引池弹出并归还一个槽**：`result = this[1]`，为 0 直接返回；`v3 = **this`（池首元素）；`this[1] > 1` 时先 `sub_620AE3C2(this, 0, this[1]-1)` 做删除前调整；`this[1]--`；`>1` 再 `sub_620B69FD(this, 0, 0, 1)` 做堆下沉；把 `*(v3+12) = -1` 标记为空闲；返回 `v3`。
- **调用者**: `0x620C7B39`、`0x620C91ED`
- **被调者**: `0x620AE3C2`、`0x620B69FD`
- **证据**: `[ASM-VERIFIED]`（`or dword ptr [edi+0Ch], 0FFFFFFFFh`、两次 `dec dword ptr [esi+4]`）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexPool_Pop32`。与 `0x620BC65B`（Push）严格配对：Push 里 `*(a2+12) = this[1]++` 写的正是 Pop 里清成 `-1` 的 `+12` 字段。

### `0x620BBFAC` — `render2d_unnamed_620BBFAC`
- **大小**: 1647 B
- **摘要**: 大型（638 行 / 29 处 `call`）。骨架与 `0x620BB975` 同构但**全程走 WORD（16 位）索引**：`this[0xA0]` 是 WORD 型标志、`alloca((this[12]+3)&~3)`、`sub_6209E7B0(this[0x78])` + `memset`、用 `sub_620ADE85`/`sub_620B49C7`/`sub_620B44F0` 迭代、末尾 `sub_6209E820` + 重建。callee 列表与 `0x620BB975` 有 6 个公共项（`9E7B0`/`9E820`/`A00C0` 系/`B44F0`/`B454E`/`B4A8A` 族），且 `620AE168/620AE28A/620AE52E/620AE552` 是 `620ADAFF/620ADE85/620AE3FB/620AE41D` 的 16 位对偶。
- **调用者**: `0x620C3F6B`
- **被调者**: `0x6209E7B0`、`0x6209E820`、`0x620A00C0`、`0x620AC52C`、`0x620ADB62`、`0x620AE168`、`0x620AE28A`、`0x620AE52E`、`0x620AE552`、`0x620B454E`、`0x620B4A8A`、`0x620B622B`
- **证据**: `[PSEUDO-ONLY]`（前 ~35% 核对：`alloca`、分配+清零、迭代器、WORD 字段 `mov ax,[ebx+0A0h]`）+ `[ASM-VERIFIED]`（`call __alloca_probe`、29 处 `sub_` 调用）
- **置信度**: low
- **备注**: 与 `0x620BB975` 的关系（16/32 位对偶）**只从 callee 结构与 WORD/DWORD 标志字段推出，未逐行确认**，故同样不给命名。两者必然是同一算法的两个位宽实现（共同 caller 家族的 `0x620C3AE9`/`0x620C3F6B` 相邻、虚表 `off_62110ED0`/`off_62110E30` 成对），但**具体算法语义（顶点重映射？索引压实？）未验证**。

### `0x620BC61B` — `render2d_unnamed_620BC61B`
- **大小**: 64 B
- **摘要**: `0x620BBF6C` 的 16 位对偶：`sub_620AE4F5(this,0,n-1)` + `this[1]--` + `sub_620B70B4(this,0,0,1)` + `*(v3+8) = -1`（标记字段是 `+8` 而非 `+12`）。
- **调用者**: `0x620C92B5`、`0x620CAC3E`
- **被调者**: `0x620AE4F5`、`0x620B70B4`
- **证据**: `[ASM-VERIFIED]`（`or dword ptr [edi+8], 0FFFFFFFFh`）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexPool_Pop16`。与 `0x620BC711`（Push）配对：`0x620BC711` 写 `*(a2+8) = this[1]++`。

### `0x620BC65B` — `render2d_unnamed_620BC65B`
- **大小**: 43 B
- **摘要**: `int __thiscall f(_DWORD *this, int a2)`。**索引池 Push（32 位）**：`*(_DWORD*)(*this + 4*this[1]) = a2`（放进池数组尾）、`*(_DWORD*)(a2+12) = this[1]++`（回写池下标）、然后 `sub_620B69FD(this, this[1]-1, 1, 0)` 做堆上浮，返回 0。
- **调用者**: `0x620C16F5`、`0x620C91CA`
- **被调者**: `0x620B69FD`
- **证据**: `[ASM-VERIFIED]`（`mov [edi+esi*4], edx` / `mov [edx+0Ch], esi` / `inc dword ptr [eax]` / `push 0;push 1;push eax`）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexPool_Push32`。`sub_620B69FD(this, idx, up, down)` 参数序为 `(池, 起始下标, 是否上浮, 是否下沉)`，从 `0x620B69FD` 体内 `cmp [ebp+arg_4],0` + `lea esi,[ebx-1]; shr esi,1` 的父节点计算可确认。

### `0x620BC711` — `render2d_unnamed_620BC711`
- **大小**: 43 B
- **摘要**: `0x620BC65B` 的 16 位对偶：池数组写 `+4*this[1]`、回写下标到 `a2+8`、`sub_620B70B4(this, this[1]-1, 1, 0)` 上浮，返回 0。
- **调用者**: `0x620C18AA`、`0x620CAC1B`
- **被调者**: `0x620B70B4`
- **证据**: `[ASM-VERIFIED]`（`mov [edx+8], esi`）+ `[PSEUDO-ONLY]`
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_IndexPool_Push16`。

### `0x620BC7CB` — `render2d_unnamed_620BC7CB`
- **大小**: 214 B
- **摘要**: `int __thiscall f(_DWORD *this, _DWORD *a2, int a3, int a4)`。**建立「三角形→顶点顺序」映射并生成反查表**：对 `this[21]` 个 20 字节记录块（`this[20] + 20*i`），用 `sub_620B71E9(a2, rec[+4], rec[+8], 0)` 取迭代器；循环 `sub_620AEE42(a2)` 取三角形下标 `v8`（`-1` 结束），内层用 `sub_620B72D5` 选边、`sub_620B733A` 得邻接下标 `v9`，`*(_DWORD*)(a3 + 4*v8) = v6 + v18++` 写「三角形起始顶点偏移」；`v9==3` 时跳出，否则沿 `a2[1] + 4*(v9 + 3*v8)` 走邻接表。收尾：`a4` 全部填 `-1`，再按 `a3[j]` 反查把 `a4[idx] = j`。
- **调用者**: `0x620C1A54`
- **被调者**: `0x620AEE42`、`0x620B71E9`、`0x620B72D5`、`0x620B733A`
- **证据**: `[ASM-VERIFIED]`（`add [ebp+var_8], 14h` = 20 字节/块、`or dword ptr [edx+eax*4], 0FFFFFFFFh` 填 -1、反查 `mov [edx+ecx*4], eax`）+ `[PSEUDO-ONLY]`（全文，含 `v9==3` 终止条件）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_TriVertexOrderMap32`。与 `0x620BCB9E` 是 32/16 位对偶（后者用 `sub_620B758C` 挑边）。`this[21]`=记录块数、`this[20]`=记录块数组、`this[22]`=顶点数上限。

### `0x620BC8A1` — `render2d_unnamed_620BC8A1`
- **大小**: 765 B
- **摘要**: 大型（372 行）。与 `0x620BC7CB` 同族但**多一层**：`sub_620AEEE6(&hdr, …)` 先取块头并校验返回值 `<0` 即失败；其余 `sub_620B71E9`/`sub_620AEE42`/`sub_620B72D5` 同 `0x620BC7CB`；`arg_C - this[0x6C]` 参与 `var_28`。已核实骨架（20 字节步长、`-1` 填充、反查表），但 372 行的后半段（`0x620BC8A1` 在 `0x620BC928` 之后的分支）未逐行核完。
- **调用者**: `0x620C1A54`
- **被调者**: `0x6209E820`、`0x620A06FC`、`0x620AEE42`、`0x620AEEE6`、`0x620AF01E`、`0x620AF03E`、`0x620B7187`、`0x620B71E9`、`0x620B72D5`
- **证据**: `[PSEUDO-ONLY]`（前 ~30%：`__EH_prolog`、`sub 78h` 栈帧、`sub_620AEEE6` 块头校验、`sub_620B71E9`/`sub_620AEE42` 迭代、`-1` 填充、反查写入）+ `[ASM-VERIFIED]`（`add [ebp+var_18], 14h`、`or dword ptr [ecx+eax*4], 0FFFFFFFFh`）
- **置信度**: low
- **备注**: 与 `0x620BC7CB` 的差异只在开头多一次块头获取与末尾多一段处理，**未逐行确认**，故不宣称与 `0x620BC7CB` 完全等价。是 `0x620BCC94`（16 位版，845 B / 395 行）的同尺寸近邻。

### `0x620BCB9E` — `render2d_unnamed_620BCB9E`
- **大小**: 246 B
- **摘要**: `0x620BC7CB` 的 **16 位索引对偶**。对 `this[21]` 个 20 字节块，`sub_620B7415(a2, rec[+4], rec[+8], 0)` 取迭代器；`sub_620AEE88(a2)` 取 WORD 三角形下标（`0xFFFF` 结束）；内层 `sub_620B7511(a2, v21)` 设置当前、`sub_620B758C(a2, v21)` 返回最优边 `v20`，写 `*(_DWORD*)(a3 + 4*v21) = v4 + v7`；`v20==3` 跳出，否则沿 `*(WORD*)(a2[1] + 2*(v20 + 3*v21))` 走邻接。收尾 `a4` 填 `0xFFFF` 再按 `a3` 反查回填。
- **调用者**: `0x620C1D54`
- **被调者**: `0x620AEE88`、`0x620B7415`、`0x620B7511`、`0x620B758C`
- **证据**: `[ASM-VERIFIED]`（`add [ebp+var_8], 14h`、`mov dword ptr [esi+eax*4], 0FFFFh`、`movzx eax, word ptr`）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_TriVertexOrderMap16`。**它是本批唯一调用 `0x620B758C` 的函数**，两者构成「挑边 → 写映射」的完整链路，这也是把 `0x620B758C` 定为「挑边」而非别的用途的**决定性证据**（`v20` 直接当边索引做邻接跳转）。

### `0x620BCC94` — `render2d_unnamed_620BCC94`
- **大小**: 845 B
- **摘要**: 大型（395 行），`0x620BC8A1` 的 16 位对偶：`this[0x18]` 用作 WORD 标志、`sub_620AEE88`/`sub_620B7187`/`sub_620B71C1` 为 `620AEE42`/`620B71E9`/`620B72D5` 的 WORD 型对偶。已核实开头与迭代骨架，后半段未逐行核完。
- **调用者**: `0x620C1D54`
- **被调者**: `0x6209E820`、`0x620A06FC`、`0x620AEE88`、`0x620AEF88`、`0x620AF089`、`0x620AF0A9`、`0x620B71C1`、`0x620B7415`、`0x620B7511`
- **证据**: `[PSEUDO-ONLY]`（前 ~30%）+ `[ASM-VERIFIED]`（`__EH_prolog`、`sub esp,80h`、`mov edi,0FFFFh` 哨兵）
- **置信度**: low
- **备注**: 与 `0x620BC8A1` 的关系仅从 callee 对偶性推出，未逐行确认。

### `0x620BD079` — `render2d_unnamed_620BD079`
- **大小**: 158 B
- **摘要**: `int __stdcall f(int a1, int a2, int a3, _DWORD *a4)`，**无内部调用者**（导出/入口型）。**工厂函数**：`a1->vtbl[32](a1)` 取设备能力字，`& 1` 为真 → `sub_6209E7B0(0x54)` 分配后走 `sub_620B7744`（`off_62110CC0` 类）+ `sub_620B1176(v5,a1,a3,a2)`；否则同样分配 0x54 走 `sub_620B7788`（`off_62110D38` 类）+ `sub_620B1CDC`。初始化失败（`<0`）时分别调 `sub_620B7684(v5,1)` / `sub_620B76A0(v5,1)` 回收，成功则 `*a4 = v5`、返回 0；分配失败返回 `E_OUTOFMEMORY`。
- **调用者**: 无（`.text:620D5D9C` 外部调用；属导出/回调/入口）
- **被调者**: `0x6209E7B0`、`0x620B1176`、`0x620B1CDC`、`0x620B7684`、`0x620B76A0`、`0x620B7744`、`0x620B7788`
- **证据**: `[ASM-VERIFIED]`（`call dword ptr [eax+20h]` 即 vtbl `0x20`、`push 54h`、两条 `jz` 分支 + `8007000Eh`）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_DeviceResource_Create`。`a1->vtbl[32] & 1` 的语义（能力位 bit0）与 `0x620BD202` 的 `vtbl[32] & 1` 判定**完全一致**，两处交叉印证：bit0 = 「32 位索引可用」。这是把 `off_62110CC0`/`off_62110D38` 判为 16/32 位对的关键第二证据。

### `0x620BD117` — `render2d_unnamed_620BD117`
- **大小**: 235 B
- **摘要**: `int __stdcall f(unsigned a1, unsigned a2, int a3, unsigned a4, int a5, _DWORD *a6)`。**按选项位创建网格数据对象**：`a3 & 0xFFFE3000` 非零 / `!a5 || !a6 || !a4 || (a4&1) || (a4&0xE)==4 || !a1 || !a2` → 返回 `D3DERR_INVALIDCALL`。`*a6=0`。`a3 & 1` → 分配 `0x70` 走 `sub_620B77B4`（32 位）+ `sub_620B2671`；否则要求 `a1<=0xFFFF && a2<=0xFFFF`，分配 `0x70` 走 `sub_620B81EF`（16 位）+ `sub_620B32E6`。成功且 `result>=0` 才 `*a6 = v6`，失败一律 `E_OUTOFMEMORY`/原 HRESULT 返回。
- **调用者**: `0x620D432D`、`0x620D6FF6`、`0x620E4FB0`
- **被调者**: `0x6209E7B0`、`0x620B2671`、`0x620B32E6`、`0x620B77B4`、`0x620B81EF`
- **证据**: `[ASM-VERIFIED]`（`test [ebp+arg_8], 0FFFE3000h`、`cmp a1,0FFFFh` 两处、`push 70h` 两处）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshData_Create`。**这是全批 16/32 位索引判定的第三个独立证据点**：`a3&1`（即 options bit0）为 1 时**完全不检查 `0xFFFF` 上限**，为 0 时强制检查 —— 与 `0x620BD202` 的 `vtbl[32]&1` 完全对应。`a3 & 0xFFFE3000` 的掩码同时否定了 `0x1000/0x2000/0x4000/0x8000/0x10000/0x20000/0x40000/0x80000/0x100000/0x200000/0x400000/0x800000` 这些高位。

### `0x620BD202` — `render2d_unnamed_620BD202`
- **大小**: 287 B
- **摘要**: `int __stdcall f(int a1, int a2, unsigned *a3, int *a4, int a5, _DWORD *a6)`，**无内部调用者**（导出型）。从已有对象 `a1` 派生新网格包装：先 `a1->vtbl[36](a1,&a1)` 再 `a1->vtbl[8](a1)`（= AddRef 后 Release 原引用，即 QI 式取接口）。`a1->vtbl[32](a1) & 1` == 0 → 分配 `0xE8` 走 `sub_620B9137`（16 位包装）并 `sub_620B39FF` 填充；否则分配 `0x110` 走 `sub_620B9CC1`（32 位包装，`a2|1` 强制置位）并 `sub_620B3F7F` 填充。成功 `*a6 = …` 并返回值，两侧均对临时对象 `vtbl+8` Release，失败一率 `E_OUTOFMEMORY`。
- **调用者**: 无（`.text:620D5C87` 外部调用；属导出/回调/入口）
- **被调者**: `0x6209E7B0`、`0x620B39FF`、`0x620B3F7F`、`0x620B9137`、`0x620B9CC1`
- **证据**: `[ASM-VERIFIED]`（`push 0E8h`/`push 110h`、`or eax,ebx` 即 `a2|1`、5 处 `call dword ptr [` 的槽号 `0x24/0x8/0x20/0x18/0x8`）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_MeshWrapper_CreateFromDevice`。`a2|1` 直接置 options bit0 → 32 位路径，与 `0x620BD117` 的 `a3&1` 判定构成同一协议的两端，**闭环确认**。

### `0x620BD8B8` — `render2d_unnamed_620BD8B8`
- **大小**: 132 B
- **摘要**: `int __thiscall f(this, unsigned a2, unsigned a3, int a4, int a5, unsigned a6, int a7)`。**建 32 位网格子对象并上传**：`a2>0xFFFFFFFF` 或 `a3` 超界（`cmp …, 0FFFFFFFFh; ja`）→ `D3DERR_INVALIDCALL`；`sub_6209E7B0(0x70)` → `sub_620B77B4(…, a7, a6, a5)`；结果存 `this[7]`，为空返回 `E_OUTOFMEMORY`；再 `sub_620B2671(v9, a2, a3)` 建实际缓冲，成功（返回 0）则 `sub_620AC63F(this, a4)` 收尾。
- **调用者**: `0x620C2052`
- **被调者**: `0x6209E7B0`、`0x620AC63F`、`0x620B2671`、`0x620B77B4`
- **证据**: `[ASM-VERIFIED]`（`cmp [ebp+arg_0],0FFFFFFFFh; ja`、`push 70h`、`mov eax,8007000Eh`）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh32_InitBuffers`。上界是 `0xFFFFFFFF`（无 `0xFFFF` 限制）→ **32 位索引路径**；与 `0x620BD93C`（上界 `0xFFFF`，16 位）严格成对。

### `0x620BD93C` — `render2d_unnamed_620BD93C`
- **大小**: 135 B
- **摘要**: `0x620BD8B8` 的 **16 位对偶**：`a2 > 0xFFFF || a3 > 0xFFFF` → `D3DERR_INVALIDCALL`；`sub_6209E7B0(0x70)` → `sub_620B81EF(a7,a6,a5)`；`this[7]=` 结果，空 → `E_OUTOFMEMORY`；`sub_620B32E6(v9,a2,a3)` 建缓冲，成功则 `sub_620AC7F8(this,a4)`。
- **调用者**: `0x620C2052`
- **被调者**: `0x6209E7B0`、`0x620AC7F8`、`0x620B32E6`、`0x620B81EF`
- **证据**: `[ASM-VERIFIED]`（`mov eax,0FFFFh; cmp [ebp+arg_0],eax; ja`）+ `[PSEUDO-ONLY]`（全文）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_Mesh16_InitBuffers`。上界 `0xFFFF` 是**全批把 `off_62110C30` 定为 16 位索引类的直接证据**（不是从名字或猜测来的）。

### `0x620BE0C8` — `render2d_unnamed_620BE0C8`
- **大小**: 525 B
- **摘要**: `__int16 __thiscall f(this, int a2)`。先 `sub_620AC5FA(&hdr, this+8)` 取顶点声明头、`sub_620BE2D5(this, a2)` 解析三角形记录（`a2` 是 WORD 记录指针）；读 `this[0xBC]`/`this[0xCC]` 两个 WORD 进 `sub_620B454E(&hdr, …)`。若 `this[0xB8] != 0`（拆分标志）：按 `*(WORD*)(a2+4)+1` 次循环，`sub_620B4A8A(&hdr)` 取一次索引 + 用 `idiv 3` 算旋转分量，写 `this[0x48] + 6*idx + 2*comp` 处的 WORD（来自 `this[0xBE]` 或 `this[0xC2]`）；随后按 `this[0xD2]`/`this[0xD0]`/`this[0xD6]`/`this[0xD4]` 四个 WORD 槽，用 `sub_620ACD5B` 计算旋转后的目标偏移并回写 `this[0x4C]` 表。
- **调用者**: `0x620BDFD9`、`0x620BEC92`
- **被调者**: `0x620AC5FA`、`0x620ACD5B`、`0x620B454E`、`0x620B4A8A`、`0x620BE2D5`
- **证据**: `[PSEUDO-ONLY]`（前 ~65%：`sub_620BE2D5` 调用、三处 `sub_620B4A8A` 循环、`idiv 3`、四处 `sub_620ACD5B` 回写）+ `[ASM-VERIFIED]`（`cdq; idiv ebx`、`lea eax,[ecx+ecx*2]` = 6 字节 WORD 表步长、`add [ebp+var_8], 14h` 无）
- **置信度**: low
- **备注**: 骨架确定是**「三角形拆分后的顶点/索引回填」**（`idiv 3` 取旋转分量 + 6 字节 WORD 三元组写入 + 0x14 步长表），但 525 行中约 35% 未逐行核（`sub_620B4A8A` 的上界语义、`this[0xB8]` 分支的另一半）。与 B007 批的 `0x620BE757`（三角扇化准备）同族，但**未做逐行比对**，不宣称同构。

### `0x620BE2D5` — `render2d_unnamed_620BE2D5`
- **大小**: 545 B
- **摘要**: `__int16 __thiscall f(this, _WORD *a2)`。**解析一条 4×WORD 三角形记录并做计数簿记**：`*(this+184) = (a2[2] != 0)`（拆分标志）；`this[132] -= (a2[3]>>14)&1`；`this[208] = a2[0]`（顶点索引）；`this[216] = a2[3] & 3`（边号）；`this[186] = this[72][3*a2[0] + 边号]`（顶点表取值）；`this[204] = this[76][3*a2[0] + dword_62110B90[边号]]`（邻接表取值，含**旋转常量表 `dword_62110B90`**）；`this[200] = this[84][this[204]]`；再 `this[88][20*this[200] + 8]--`、`this[168]--`、`this[132] -= a2[3]>>15` 等递减。
- **调用者**: `0x620BE0C8`
- **被调者**: 无（全内联，只读常量表 `dword_62110B90`）
- **证据**: `[PSEUDO-ONLY]`（前 ~50%：字段偏移、`dword_62110B90` 索引、三处 `--`）+ `[ASM-VERIFIED]`（`dec dword ptr [ecx+0A8h]`、`shr edx,0Eh`/`shr eax,0Fh` 取标志位、`lea edx,[edx+edx*2]` 6 字节步长）
- **置信度**: low
- **备注**: **只核了前半段**（约 545 行中的 50%），后半段（`this[0xC0..0xDA]` 一批 WORD 槽的填充）未逐行核完，故不给命名。已确认的部分与 B007 批 `0x620BF4CA`（`Render2D_TriDetachAccounting16`）**高度相似**（同样的 `this+132/168/88+8` 三处递减 + `dword_62110B90` 旋转表），B007 已独立得出该结论，本批仅记录相似性，**不宣称同一函数**。

### `0x620BE4F6` — `render2d_unnamed_620BE4F6`
- **大小**: 609 B
- **摘要**: `__int16 __thiscall f(this, int a2)`。**把拆分结果「安装」回网格表**：先 `sub_620BE757(a2)`（B007 批已建档的三角扇化准备）；再对 `this[228]` 个 DWORD 项按 `this[224]` 表逐项把 `this[186]`/`this[192]` 写回；然后**成批回写四张表**：`this[72]`（顶点三元组，3 个 WORD）、`this[76]`（邻接三元组）、`this[84]`（WORD）、`this[54]`；`this[210]`/`this[208]` 非 `0xFFFF` 时把 `this[204]` 反向写进 `this[76]` 的邻接位（`this[220] + 3*v` 与 `dword_62110B90[this[216]] + 3*v` 两种偏移）；`this[184]`（拆分标志）成立时对 `this[206]`/`this[194]`/`this[198]` 再走一遍同样的回写。
- **调用者**: `0x620BDFD9`、`0x620BEC92`
- **被调者**: `0x620BE757`
- **证据**: `[PSEUDO-ONLY]`（全文主干：`sub_620BE757` 调用、9 处 `*(_WORD*)(...(this+72/76/84/54) ...) = ...` 回写、两处 `dword_62110B90` 偏移、`0xFFFF` 守卫）+ `[ASM-VERIFIED]`（`lea eax,[eax+eax*2]` 6 字节步长 ×多、`add eax, ds:dword_62110B90[ecx*4]`、`cmp ax,0FFFFh`）
- **置信度**: evidence
- **备注**: 命名建议 `Render2D_TriInstall16`。它是「`0x620BE2D5` 拆除簿记 → `0x620BE4F6` 重新安装」这条链的出口，`sub_620BE757`（B007 已建档 `Render2D_TriFanPrepare16`）在这里被调用 → **跨批次调用链已闭合**，B007 与本批的三角拆分族是同一套。

---

## 批次小结

- **已确认 34 个 / 存疑 6 个**（存疑：`0x620BB975`、`0x620BBFAC`、`0x620BC8A1`、`0x620BCC94`、`0x620BE0C8`、`0x620BE2D5` —— 均为 500~1650 行的大型函数，只核了主干，未逐行核完，故给 low 且不给命名）。
- **MCP 配额消耗 0 / 25**，每个函数 0 次调用。全部证据来自仓库内已存在的 `ida_asm` 与 `ida_pseudo` 两份导出件。

### 本批发现的关键线索

1. **`render2d` 域的 16/32 位索引双轨结构被彻底坐实，且有三处独立交叉印证**：
   - `0x620BD93C` 的 `>0xFFFF` 上界 vs `0x620BD8B8` 的 `>0xFFFFFFFF` 上界；
   - `0x620BD117` 的 `options bit0` 决定是否跳过 `0xFFFF` 检查；
   - `0x620BD079` / `0x620BD202` 都用 `device->vtbl[32] & 1` 选 16 位或 32 位实现。
   → **所有 6 个虚表类的 16/32 归属都不是猜的**，是靠上界检查 + Lock 路径 + `shl` 步长三重锁定。

2. **`0x620B758C` 的语义被其唯一调用者反证确定**：`0x620BCB9E` 里 `sub_620B758C` 的返回值 `v20` 直接作为边索引去做邻接跳转 `*(WORD*)(a2[1] + 2*(v20 + 3*v21))`，且 `v20==3` 即终止 —— 这是「返回最优边序号 0..2，3 表示无」的**唯一自洽解释**，排除了「返回顶点下标」等其他可能。

3. **`0x620B7FFE` 是 heapsort 而非 qsort**：两段几乎相同但上下界不同的下沉循环 + `lea edx,[edx+edx+1]` 子节点公式 + `(a3>>1)-1` 起始，三点同时成立。调用者 `0x620B7B87` 是虚表 `off_62110BC0[0x54]`（32 位网格类）→ 大概率是「按浮点键（深度/距离）对图元下标排序」。

4. **超长偏移（>0x100）的类布局已被测绘**：`0x620B9137` 起一批 0xE8/0x110/0x1BC 偏移字段（`this[56]`=`0xE0`、`this[65]`=`0x104` 等）在本批都有可验证的读写点，可与 B007 的 `0x620BE757`/`0x620BF4CA` 那套 `this+720..` 偏移合并成完整的结构图。

5. **跨批次调用链闭合**：本批 `0x620BE4F6` → `0x620BE757`（B007 已建档）。B007 独立得出的「三角扇化 + 计数簿记」结论与本批 `0x620BE2D5`/`0x620BE4F6` 的字段递减/回写模式一致，**两条独立取证路径互相印证**，这条链现在是可信的。

### 需要主程跟进的事项

1. **6 个大型函数需要第二轮**（`0x620BB975` 1527B、`0x620BBFAC` 1647B、`0x620BC8A1` 765B、`0x620BCC94` 845B、`0x620BE0C8` 525B、`0x620BE2D5` 545B）。它们是顶点重映射 / 索引压实的核心，**Rust 侧若已实现任何「顶点去重/重建顶点缓冲」逻辑，必须优先与这 6 个对照**。建议按「先读 `sub_620ADAFF`~`sub_620AE552` 的迭代器族 → 再读主函数」的顺序，否则孤立读主函数无法定性。

2. **`sub_620AC52C` 与 `sub_620AC4A3` 是同一实现的两个导入**（反汇编逐字节相同，均 `mov eax,[ecx+28h]`），`sub_620AC555` 与 `sub_620AC4CC` 亦然（均 `[ecx+3Ch]`）。这导致 `0x620B8518`/`0x620B86D5`/`0x620BAC89`/`0x620BAE59` 四者无法仅靠 Lock helper 区分语义，只能靠**传入的 `this` 与 `a2` 谁是被拷方**来判（本批已如实标注，未强行分类）。**建议在 `functions.master.json` 里把这 4 个 helper 合并注释**，避免后续批次重复困惑。

3. **`dword_62110B90` 需要单独建档**：它是 4 项整数旋转常量表（`{0,1,2}`、`{1,2,0}`、`{2,0,1}` 之类的边号轮转），在 `0x620BE2D5`、`0x620BE4F6` 里作为 `3*edge + dword_62110B90[edge]` 的偏移基础使用。B007 批的 `0x620BF4CA`/`0x620BF8CD` 也用同一张表。**这张表是「半边/邻接表旋转」的核心，值得提升为全局符号。**

4. **未做 Rust 对照**：本批严格按任务约束，未修改任何 `.rs`/`.c`/`functions.master.json`/`PROGRESS.md`，也未对 Rust 侧做任何比对断言。所有「命名建议」均为本文件内的建议文本，未落库到任何索引文件。
