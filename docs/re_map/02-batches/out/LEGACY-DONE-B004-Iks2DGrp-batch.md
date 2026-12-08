# B004 · Iks2DGrp · render2d (content_key=e1d05dd71897)

- 批次 ID: B004
- content_key: e1d05dd71897
- 模块: Iks2DGrp
- 功能域: render2d（**实为 D3DX8 静态库，非 render2d 业务**）
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T06:41:00+09:00
- 执行者: w3-b004

## 取证说明（方法与证据边界）

- 数据源全部来自仓库静态导出，**未使用 MCP**：
  - 伪 C：`reverse/ida_pseudo/Iks2DGrp.c` 行 **47432–50768**（+ `sub_620B1A61` 行 50619–50768 及前序 49819 段）
  - 行号来自 `Iks2DGrp.index.json`（40 条全部命中，0 缺失）
  - 汇编：`reverse/ida_asm/Iks2DGrp.dll.asm`，40 个 `proc near` 体**逐个抽取核对**（共约 3,820 行汇编）
- 40 个 EA **全部逐函数读完整伪 C 体**（非抽样）。
- 汇编侧对每个函数都做了三项机器码级扫描：`off_6211EAxx` 引用数、`sub_620E426A` 调用数、
  STL 哨兵立即数（`0x6212319C`/`0x62123194`）命中数 —— **40 个全为 0**。
  因此本批**不是**典型的 D3DX lazy-dispatch 形态，也不是 STL 模板实例（详见小结）。

## 函数明细

### `0x620AEA05` — `CD3DXMeshDecl32_SwapPatchPair`
- **大小**: 220 B
- **摘要**: 双线性/二次面片（FVF `&0x1000` 标记的 patch）控制点交换。`this+0x40` 是 6 字节/控制点的数组、`this+0x44` 是并行的 6 字节数组；按 `esi=6*a2`、`edx=6*a3` 定位后做 3 轮 `movsw`（每轮 2 字节 ×3），把两组共 4 个控制点成对互换。`*(BYTE*)(this+0x0C)` 位 0 置位时追加交换 `this+0x44` 的对应 2 组；位 2 时交换 `this+0x48` 的 `DWORD[a2]/[a3]`；位 3 时交换 `this+0x4C` 的 `WORD[a2]/[a3]`（这三个是并行的属性/权重/矩阵索引数组）。被 `sub_620C1D54`（16 位索引顶点缓存优化）在 `+0x292` 调用，用于在两角之间搬运整套顶点属性。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEA05 @71194`：`mov esi,[ecx+40h]`、`lea eax,[edi+edi*2]; shl eax,1` 即 6*a2；位测试实测在 `test byte ptr [ecx+0Ch], 1 / 4 / 8` @71246/71264/71275）
- **调用者**: `0x620C1D54`（766 B，16 位索引顶点缓存优化器，已建档）
- **被调者**: 无
- **置信度**: medium（交换动作 100% 确定；两套 6 字节缓冲分别对应 patch 的哪一半（线性 vs 二次）未深挖）
- **存疑点**: 「线性控制点 / 二次控制点」的归属无法从本函数单独断定

### `0x620AEAE1` — `CD3DXMeshDecl32_BlockCtor`
- **大小**: 35 B
- **摘要**: 24 字节块的平凡构造。`*this=a2`（三角形号）、`this[1]=a3`（角号）、`*(WORD*)(this+0x18)=a4`（标志/权重）、`this[4]=0`（+0x10 指针清空）、`this[8]=0`（+0x20 指针清空）。无异常路径、无内存分配。被 `sub_620C1D54` 在 `+0x292` 调用（与 `sub_620AEA05` 同处），用于在顶点缓存优化中登记一个「三角形-角」关联块。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEAE1 @71298`：`mov [eax],ecx` / `mov [eax+4],ecx` / `mov [eax+18h],cx` / `and dword ptr [eax+10h],0` / `and dword ptr [eax+20h],0` / `retn 0Ch`）
- **调用者**: `0x620C1D54`
- **被调者**: 无
- **置信度**: high

### `0x620AEB04` — `CD3DXMeshDecl32_BlockDtor`
- **大小**: 23 B
- **摘要**: 上条 24 字节块的析构：仅 `free(this[4])`（+0x10）与 `free(this[8])`（+0x20），**不清指针、不置空**（调用方负责）。释放器是模块内的 size-class 堆 `sub_6209E820`（本模块 341 处调用，非 CRT `free`）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEB04 @71320`：`push dword ptr [esi+10h]; call sub_6209E820` / `push dword ptr [esi+20h]; call sub_6209E820` / `retn`）
- **调用者**: `0x620C1D54`
- **被调者**: `0x6209E820`（120 B，模块内部堆释放）
- **置信度**: high

### `0x620AEB1B` — `CD3DXMeshDecl32_PointToEdgeDistSq`
- **大小**: 387 B
- **摘要**: **点到线段的最短距离平方**，并带「共线退化时返回 0」的提前退出。输入 `(this, a2=三角形号, a3=角号, a4=float* 点, a5=顶点基址)`。先查 `this[35]+4*(a3+3*a2)` 得邻接三角形 `v7`，若存在则用 `sub_620ACC4F` 在邻接三角形里定位共享边 `v8`，并比较两边端点号是否一致（`v5+4*a3` / `v5+4*((a3+1)%3)` 对 `3*v7+(v8+1)%3` / `3*v7+v8`）——**完全一致则两点共线，直接返回 0.0**。否则取边向量 `e=v11-v12`、点向量 `d=a4-v11`，`t=(d·e)/|e|²`（`|e|²<=1e-6` 时返回 0.0），返回 `|d - t*e|²`。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEB1B @71339`，187 行汇编；`fsub`/`fmul`/`fdiv` 链条与 `0.000001` 常量阈值确认）
- **调用者**: `0x620B641A`（1507 B，逐角法线生成器，已建档为 `+0x4E2`）
- **被调者**: `0x620ACC4F`（22 B，薄封装）
- **置信度**: medium（距离平方语义确定；`this[34]/this[35]` 两张表分别是「三角形→3 顶点号」与「三角形→3 邻接三角形号」，与 `sub_620BC7CB` 等已建档函数的用法一致）

### `0x620AEC9E` — `CD3DXMeshDecl16_PointToEdgeDistSq`
- **大小**: 401 B
- **摘要**: 上条的 **16 位索引对偶**。唯一差别是索引宽度：`this[34]+6*a2`（6 字节/三角形 = 3×WORD）、邻接表 `WORD`、`0xFFFF` 作无效哨兵、顶点表项也是 WORD。算术部分（共线早退、`t=(d·e)/|e|²`、返回 `|d-t*e|²`、阈值 `1e-6`）与 `0x620AEB1B` 逐字相同。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEC9E`，188 行汇编；`0xFFFF` 比较与 `sub_620ACD5B` 的 WORD 版共享边定位器确认）
- **调用者**: `0x620B6AA7`（1549 B，16 位版逐角法线生成器，`+0x506`）
- **被调者**: `0x620ACD5B`（24 B，WORD 版薄封装）
- **置信度**: high

### `0x620AEE42` — `CD3DXMeshDecl32_FirstActiveTri`
- **大小**: 31 B
- **摘要**: 从 `this[2..5]`（+0x08..+0x14）这 4 个槽里找第一个 `!= -1` 的下标 `v1`，返回 `this[7]+this[v1+2]`；4 个全是 `-1` 则返回 `-1`。即「取该块的第一个有效三角形在顶点表中的起始偏移」。被 `0x620BC7CB` / `0x620BC8A1` 用作顶点缓存优化的遍历起点。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEE42`，21 行；循环上界常量 4）
- **调用者**: `0x620BC7CB`（214 B，32 位版顶点缓存优化）
- **被调者**: 无
- **置信度**: high

### `0x620AEE61` — `CD3DXMeshDecl32_GetTriBlock`
- **大小**: 16 B
- **摘要**: 纯地址计算 `return this[1] + 12*a2`，即按 12 字节步长取第 `a2` 个三角形块。无调用者（IDA 未识别出内部 xref），推测被 `sub_620B7xxx` 段的顶点缓存优化内联或经跳板间接使用。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEE61 @71298` 后；`lea eax,[eax+eax*2]; lea eax,[edx+eax*4]` = 12*a2）
- **调用者**: 无（无内部 xref）
- **被调者**: 无
- **置信度**: medium（语义 high，但「为何无内部 xref」未查明 —— 计入本批 6 条存疑之一）

### `0x620AEE88` — `CD3DXMeshDecl16_FirstActiveTri`
- **大小**: 41 B
- **摘要**: `0x620AEE42` 的 **16 位对偶**：在 `this[4..7]`（+0x08..+0x0E，WORD）里找第一个 `!= 0xFFFF` 的下标，返回 `this[10]+this[v1+4]`；全无效返回 `-1`（0xFFFF 返回成 int -1）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEE88`，22 行；`0xFFFF` 直接量与 4 次上界）
- **调用者**: `0x620BCB9E`（246 B，16 位版顶点缓存优化）
- **被调者**: 无
- **置信度**: high

### `0x620AEEE6` — `CD3DXMeshDecl32_ResetVertexRef`
- **大小**: 71 B
- **摘要**: 重置「顶点引用计数」块。`this[3]`=容量、`this[4]`=缓冲指针（+0x10）；缓冲为空时 `sub_6209E7B0(4*this[3])` 分配并缓存，失败返回 `0x8007000E`（E_OUTOFMEMORY）；随后把 `this[3]` 个 DWORD 全填 `-1`，清零 `this[2]/this[1]/*this`（+0x08/+0x04/+0x00 三个游标）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEEE6`，44 行；`mov eax, 8007000Eh` @71846，与伪 C 的 `-2147024882` 一致）
- **调用者**: `0x620B7182`（5 B 跳板）→ 由 `sub_620B7187` 一族使用
- **被调者**: `0x6209E7B0`（99 B，模块内部堆分配，226 处调用）
- **置信度**: high

### `0x620AEF2D` — `CD3DXMeshDecl32_TriInBlock`
- **大小**: 39 B
- **摘要**: 线性查找：在 `this[4]` 的 `this[3]` 个 DWORD 里找是否存在值 `a2`，命中返回 1，否则 0（`this[3]==0` 直接返回 0）。即「该三角形是否已登记在本块」。被 `sub_620B7187`（`0x620B71E9` 的配套「取迭代器」）调用。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEF2D`，32 行；`repne scasd` 等价循环）
- **调用者**: `0x620B7187`（37 B）
- **被调者**: 无
- **置信度**: high

### `0x620AEF54` — `CD3DXMeshDecl32_AddTriToBlock`
- **大小**: 36 B
- **摘要**: 环形缓冲追加：`buf[this[1]] = a2`，`this[2]++`（计数），`this[1]++`（尾游标），游标等于 `this[3]` 时回绕到 0。返回新尾游标。与 `0x620AEF2D` 配对（先查后加）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEF54`，20 行；回绕 `cmp`/`mov 0` 序列）
- **调用者**: `0x620B7187`
- **被调者**: 无
- **置信度**: high

### `0x620AEF88` — `CD3DXMeshDecl16_ResetVertexRef`
- **大小**: 72 B
- **摘要**: `0x620AEEE6` 的 **16 位对偶**：缓冲按 `2*this[3]` 分配、填 `0xFFFF` 而非 `-1`、其余（三个游标清零、失败返回 E_OUTOFMEMORY）完全一致。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEF88`，44 行；`mov ax,0FFFFh` 填充确认）
- **调用者**: `0x620B71BC`（5 B 跳板 `jmp sub_620AEF88`）
- **被调者**: `0x6209E7B0`
- **置信度**: high

### `0x620AEFD0` — `CD3DXMeshDecl16_TriInBlock`
- **大小**: 40 B
- **摘要**: `0x620AEF2D` 的 WORD 版线性查找（比较量 `0xFFFF` 宽度的 2 字节项）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEFD0`，33 行；`repne scasw` 等价循环）
- **调用者**: `0x620B71C1`
- **被调者**: 无
- **置信度**: high

### `0x620AEFF8` — `CD3DXMeshDecl16_AddTriToBlock`
- **大小**: 38 B
- **摘要**: `0x620AEF54` 的 WORD 版环形缓冲追加。
- **证据**: `[ASM-VERIFIED]`（`sub_620AEFF8`，20 行）
- **调用者**: `0x620B71C1`
- **被调者**: 无
- **置信度**: high

### `0x620AF01E` — `CD3DXMeshDecl32_NextFace`
- **大小**: 32 B
- **摘要**: 「同三角形的下一面」。`*a1 = *a2`（保留三角形号），`a1[1] = (a2[1]+2) % 3`（角号循环前移一位）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF01E`，21 行）
- **调用者**: `0x620BC8A1`（765 B，多流顶点缓存优化，`+0x239`）
- **被调者**: 无
- **置信度**: high

### `0x620AF03E` — `CD3DXMeshDecl32_NextFaceAcrossEdge`
- **大小**: 75 B
- **摘要**: 「跨共享边跳到邻接面」。取 `v3=a3[1]`（邻接表基址），按 `(3**a2 + (a2[1]+2)%3)` 索引得邻接三角形 `v4`；`v4==-1` 则 `v5=-1`，否则用 `sub_620ACC4F(v3+12*v4, *a2)` 求在邻接面里的对应角。输出 `{三角形号, 角号}`。是 `0x620AF01E` 的「有邻接」版本。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF03E`，47 行；`push -1` 分支确认）
- **调用者**: `0x620BC8A1`（`+0x180`）
- **被调者**: `0x620ACC4F`
- **置信度**: high

### `0x620AF089` — `CD3DXMeshDecl16_NextFace`
- **大小**: 32 B
- **摘要**: `0x620AF01E` 的 16 位对偶（代码完全相同，是同一模板的第二次实例化）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF089`，21 行）
- **调用者**: `0x620BCC94`（845 B，16 位多流顶点缓存优化，`+0x275`）
- **被调者**: 无
- **置信度**: high

### `0x620AF0A9` — `CD3DXMeshDecl16_NextFaceAcrossEdge`
- **大小**: 83 B
- **摘要**: `0x620AF03E` 的 16 位对偶：邻接表为 `WORD`、`0xFFFF` 作无效、共享边定位改用 `sub_620ACD5B`。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF0A9`，45 行）
- **调用者**: `0x620BCC94`（`+0x1B4`）
- **被调者**: `0x620ACD5B`
- **置信度**: high

### `0x620AF194` — `CD3DXMeshDecl32_UnlinkTri`
- **大小**: 103 B
- **摘要**: 把三角形 `a2` 从邻接表中摘除。`v4=this[6]+12*a2`；若 `[v4+4]==-1`（无 prev）则把本三角形从它所属的「边槽」`this[byte(v4+1)+2]` 的链表头摘掉，并把它的 next 项设回 `-1`；否则把 prev 的 next 指向本项的 next、把 next 的 prev 指回 prev。最后 `[v4+8]=-1`、`[v4+4]=-1`。即标准双向链表摘除，**键是 `byte(v4+1)`（该三角形所在的边号 0/1/2）**。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF194`，48 行；`movzx`+`lea` 的 12 字节步进确认）
- **调用者**: `0x620AF23A`（`+0xC`）
- **被调者**: 无
- **置信度**: high

### `0x620AF1FB` — `CD3DXMeshDecl32_LinkTriHead`
- **大小**: 63 B
- **摘要**: `0x620AF194` 的逆操作：把三角形 `a2` 头插到边槽 `this[byte(v3+1)+2]` 的链表。旧头 `v5` 若非 `-1` 则把它的 prev 回填为 `a2`，然后 `*v4=a2`、`[v3+4]=-1`（本项无 prev）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF1FB`，32 行）
- **调用者**: `0x620AF23A`（`+0x20`）
- **被调者**: 无
- **置信度**: high

### `0x620AF23A` — `CD3DXMeshDecl32_MoveTriToEdge`
- **大小**: 42 B
- **摘要**: 「把三角形移到另一条边」。`v3 = a2 - this[7]`（相对块内偏移），先 `Unlink`（`sub_620AF194`），再把 `[this[6]+12*v3+1]`（边号字节）**减 1**，然后 `Link` 回去（`sub_620AF1FB`）。即边号循环 3→2→1 的轮转，用于顶点缓存优化里重新选择「当前边」。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF23A`，22 行）
- **调用者**: `0x620B72D5`（101 B，`+0x48`）
- **被调者**: `0x620AF194`、`0x620AF1FB`
- **置信度**: high

### `0x620AF2D5` — `CD3DXMeshDecl16_UnlinkTri`
- **大小**: 132 B
- **摘要**: `0x620AF194` 的 16 位对偶：表步长 6 字节/三角形（3×WORD）、`0xFFFF` 作无效、prev/next 为 WORD。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF2D5`，52 行）
- **调用者**: `0x620AF3A5`（`+0x10`）
- **被调者**: 无
- **置信度**: high

### `0x620AF359` — `CD3DXMeshDecl16_LinkTriHead`
- **大小**: 76 B
- **摘要**: `0x620AF1FB` 的 WORD 版头插。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF359`，34 行）
- **调用者**: `0x620AF3A5`（`+0x27`）
- **被调者**: 无
- **置信度**: high

### `0x620AF3A5` — `CD3DXMeshDecl16_MoveTriToEdge`
- **大小**: 49 B
- **摘要**: `0x620AF23A` 的 16 位对偶：`v3 = a2 - WORD[this+0x14]`，Unlink→边号减 1→Link。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF3A5`，24 行）
- **调用者**: `0x620B7511`（123 B，16 位版 `sub_620B72D5`，`+0x5D`）
- **被调者**: `0x620AF2D5`、`0x620AF359`
- **置信度**: high

### `0x620AF3D6` — `CD3DXDeclConv32_Build`
- **大小**: 360 B
- **摘要**: **顶点声明转换器（声明 struct，≥0x124 字节）的构造/比对核心**。入参 `(decl*, srcFVF, dstFVF)`。先 `sub_620AB7C0(this, srcFVF)` 解析源声明、`sub_620AB7C0(this+0x60, dstFVF)` 解析目标声明，再各算偏移表（`sub_620AB986`）。`this[48]`(+0xC0)=每流分量数上限 = `min(dst.总分量, src.总分量)`；对每个流算偏移 `[+0xA4+i]=max(min) `、`[+0xC4+i]=` 差值。随后**逐通道算出「源和目标是否都有该通道」的 5 个标志**：`+0x10C`(diffuse)、`+0x110`(specular)、`+0x114`(blendweight)、`+0x118`(normal)、`+0x11C`(matrix/tangent，需 FVF bit 0x1000)；再算目标/源的 texcoord 区间 `[+0x104]`、`[+0x108]`、`[+0x120]` 及 `+0x120` 是否为「需补 dummy」。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF3D6`，199 行；`min`/`max` 分支与 `0x1000` 位测试确认）
- **调用者**: `0x620B88A4`（213 B，`+0x74`；已建档为「按声明做 FVF 转换」）
- **被调者**: `0x620AB7C0`（200 B，FVF 解析器）、`0x620AB986`（65 B，偏移表计算）
- **置信度**: medium（标志位与偏移表语义确定；`this[14]/[15]/[38]/[39]` 分别对应 normals 上限/streams 计数与 dst 的镜像，命名按使用者 `0x620AF53E` 反推）
- **存疑点**: `this[39]/[15]` 究竟是「streams」还是「分量数上限」——两处用法一致但无法从本函数独立定名

### `0x620AF53E` — `CD3DXDeclConv32_ConvertVertex`
- **大小**: 555 B
- **摘要**: **按 `0x620AF3D6` 的声明把一个顶点从源格式转成目标格式**。先把 `dst[0..2]`（位置）直接拷；按 `decl+0x104` 个 texcoord 逐个累加并复制；`decl+0x120` 置位时写 `1-sum`（即 w 分量）；剩余到 `decl+0x108` 的部分 `memset 0`。然后按 5 个标志分别处理：`+0x11C`→`sub_620AB904` 归一化法线、或 FVF bit0x10 且 `+0x98` 非零时写 0；`+0x10C`→`sub_620AB8A9` 复制 diffuse（否则目标偏移处清零）；`+0x118`→拷 float；`+0x110`/`+0x114`→拷 DWORD；最后按 `decl+0xC0` 个流逐流 `qmemcpy` 剩余分量并在需要时把该流尾巴清零。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF53E`，274 行；`1.0 - v4` 的 fsub 与逐流 `qmemcpy/memset` 循环确认）
- **调用者**: `0x620B88A4`（`+0x91`）
- **被调者**: `0x620AB8A9`（28 B）、`0x620AB904`（28 B）
- **置信度**: medium
- **存疑点**: `memset` 尾部清零中 `LOBYTE(v24)` 的写法是编译器把「余数字节 0..3」直接截取，非真实掩码逻辑

### `0x620AF769` — `CD3DXDeclConv_GetVertexSize`
- **大小**: 22 B
- **摘要**: 在栈上解析 FVF 后取声明 struct 的 `+0x0C`（`var_3C`，即 `+0x04` 之后的第二个 dword）作为顶点字节大小返回。等价于 `D3DXGetFVFVertexSize(FVF)`。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF769 @73061`：`sub esp,40h` + `call sub_620AB7C0` + `mov eax,[ebp-3Ch]`，无其它副作用）
- **调用者**: `0x620B77B4`（352 B，索引网格类构造函数，已建档）
- **被调者**: `0x620AB7C0`
- **置信度**: high

### `0x620AF7AE` — `CD3DXMeshDecl_ScalarDtorBody`
- **大小**: 29 B
- **摘要**: 带引用计数的对象的析构体：`*this=&off_62110BB0`（换回基类 vptr），然后释放 `this[2]`（+0x08）与 `this[3]`（+0x0C）。
- **证据**: `[ASM-VERIFIED]`（汇编 `mov dword ptr [this], offset off_62110BB0`；数据侧 `off_62110BB0 dd offset loc_620AB0EA` 后紧跟 `dd offset sub_620AF77F`，2 槽表）
- **调用者**: `0x620AF77F`（47 B，`__stdcall(long* a1)`：`InterlockedDecrement(a1+1)`，归零时调本函数再 `sub_6209E820(a1)` 释放；已建档为 library/crt）
- **被调者**: `0x6209E820`
- **置信度**: high

### `0x620AF7CB` — `D3DX_ComputeBarycentric`
- **大小**: 395 B
- **摘要**: **重心坐标求解**（D3DX 数学核心）。入参 `(p1, p2, p3, p, planeNormal, outU, outV, outW)`。先构边 `e1=p2-p1`、`e2=p3-p1`、`n=e2×planeNormal`，`det = e1·n`；`det>0` 走正分支、`det<0` 时把 `p-p1` 换向并取 `det=-det`、`det==0` 时**只写 `*outW=0` 并返回**。否则求 `((p-p1)×e2)·planeNormal / det` → `*outU`，`(e1×(p-p1))·planeNormal / det` → `*outV`，`(e1×e2)·(p-p1) / det` → `*outW`。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF7CB @73135`：8 个 `arg_*` 槽位 `arg_0..arg_1C` 与伪 C 的 8 参数一致；`fld/fsub/fmul/fdiv` 与 `1.0/det` 确认）
- **调用者**: `0x620B641A`（`+0x246`）、`0x620B6AA7`（`+0x260`）—— 均用于「求该角对重心的影响」
- **被调者**: 无
- **置信度**: high

### `0x620AF956` — `D3DX_ComputeBoundingSphere`
- **大小**: 278 B
- **摘要**: **点集的中心 + 包围球半径**。入参 `(verts, count, stride/FVF, outCenter, outRadius)`；先 `sub_620AB7C0(&tmp, a3)` 解析步长（用 `v20` 作 stride）。三重校验空指针（`!a1||!a4||!a5` → 返回 `0x8876086C`）。累加求质心，`1/count` 归一化写入 `outCenter`；再遍历求到质心的最大距离平方，`sqrt` 后写 `outRadius`。`count==0` 时 `*outRadius=1.0`。
- **证据**: `[ASM-VERIFIED]`（`sub_620AF956 @73334`：5 个 `arg_*`、`call sub_620AB7C0`、`fsqrt` 序列与 `1.0` 常量确认）
- **调用者**: `0x620C3AE9`（`+0x30C`）、`0x620C3F6B`（`+0x30E`）—— 网格装载时算包围球
- **被调者**: `0x620AB7C0`
- **置信度**: high

### `0x620AFB83` — `D3DX_GenerateNormals`
- **大小**: 1029 B
- **摘要**: **按网格的索引/顶点数据生成法线**（`D3DXComputeNormals` 核心）。入口先查 `a1` 是否合法：`a1->vtbl[+24]()` 取 FVF，要求 `&0x10`（有法线通道）且 `a1->vtbl[+32]()` 的 `&0x440` 为 0（不是 FVF 相关保留位），否则返回 `0x8876086C`。取 `vtbl[+16]`(顶点数)、`vtbl[+20]`(面数)、`vtbl[+24]`(FVF)，解析声明后按 `vtbl[+32]&1` 判 16/32 位索引。`Lock` 顶点缓冲（`vtbl[+80]`）与索引缓冲（分别 `vtbl[+52]`/`vtbl[+48]` 取 IB，`vtbl[+44]`=Lock）。**两遍法**：第一遍把顶点法线区清零；第二遍对每个三角形求面法线（两个边向量的叉积）并**累加**到三个角对应的顶点（`+=`，未归一化）；最后逐顶点调 `sub_620CEAFD`（`jmp off_6211E9DC`，D3DX 的向量归一化分派桩）归一化。收尾 `if(a2) `按索引重排顶点、`vtbl[+100]` 提交、并释放四把锁/临时缓冲。
- **证据**: `[ASM-VERIFIED]`（`sub_620AFB83 @73632`，477 行；`off_6211E9DC` 分派桩、`vtbl+16/20/24/32/44/48/52/64/80/100` 的调用序列、以及 `0x2000000` 标志常量均实读）
- **调用者**: 无内部 xref（由外部 DLL/EXE 直接调用或被跳板调用）
- **被调者**: `0x6209E7B0`、`0x6209E820`、`0x620AB7C0`、`0x620AB8A9`、`0x620CEAFD`
- **置信度**: high

### `0x620AFF88` — `D3DX_BuildVertexShaderDecl`
- **大小**: 291 B
- **摘要**: **把 FVF 翻译成 D3D8 顶点声明（`DWORD` 令牌数组）** —— 本批最硬的 D3DX8 铁证。入口校验 `FVF & 0xE001` 为 0 且 `FVF & 0xF00 <= 0x800`，否则返回 `0x8876086C`。首个令牌固定 `0x20000000`（`D3DVSD_STREAM(0)`）。`FVF&0xE` 非零时追加 `0x40020000`（`D3DVSD_REG(POSITION, D3DVSDT_FLOAT3)`）或 `0x40030000`（`FLOAT4`）。法线/位置流部分按 `var_8`(texcoord count) 与 `var_3F & 0x10`：
  - 置位时 >1 追加 `((n-2)<<16)|0x40000001`（`D3DVSD_SKIP`），再追加 `0x40050002`（`D3DVSD_REG(NORMAL, FLOAT3)`）
  - 未置位时 n==5 直接返回 `0x8876086C`，否则追加 `((n-1)<<16)|0x40000001`
  随后按位追加 `0x40020003`(diffuse)、`0x40000004`(specular)、`0x40060005`/`0x40060006`(blendweight/matrix)，以及每个 texcoord 的 `(i+7) | (((D3DXGetTexCoordSize>>2)-1|0x4000)<<16)`（`D3DVSD_REG(TEXCOORDi, type)`）。末尾写 `0xFFFFFFFF`（`D3DVSD_END()`）。
- **证据**: `[ASM-VERIFIED]`（`sub_620AFF88 @74115`：`mov dword ptr [edi],20000000h`、`cmp eax,4`/`and edx,10000h`+`add edx,40020000h`、`mov [edi+esi*4],40050002h`、`mov [edi+esi*4],40020003h`、`mov [edi+esi*4],40000004h` 全部实读；`sub_620AB962` 取 texcoord 分量数后 `>>2` 换算成 `D3DVSDT_*`）
- **调用者**: `0x620B1FBF`（19 B，虚表槽 `off_62110BC0[0x1c]`）、`0x620B2E99`（19 B，槽 `off_62110C30[0x1c]`）
- **被调者**: `0x620AB7C0`、`0x620AB962`
- **置信度**: high

### `0x620B00AB` — `D3DX_CompareVertex`
- **大小**: 599 B
- **摘要**: **顶点等价比较 / 可合并判定**（顶点焊接的核心谓词）。`a2` 是「容差配置」块（`+0x04`=位置容差 `eps`、`+0x08..`=逐 texcoord 容差数组、`+0x28`=已见缓冲、`+0x2B`=选项）。逐层比较：位置（3 分量，用 `sub_620AB749(eps, x, y)`）、`a1[4]`/`a1[5]` 指定的整型分量（DWORD 直接 `!=`）、`a1[14]` 个 texcoord-lite 分量（`a1&0x1000` 时数量减 1 并单独比较尾分量）、`a1[15]` 组「按 `sub_620AB962>>2` 算出宽度」的分量。比较通过时若 `+0x28 & 2` 置位就顺手把相等值从 `a3` 拷到 `a4`；`+0x28 & 4` 且全部通过时整块 `qmemcpy`。返回 1=等价、0=不等价。
- **证据**: `[ASM-VERIFIED]`（`sub_620B00AB @74271`，282 行；`sub_620AB749` 的容差比较调用点 6 处、`qmemcpy` 2 处、`a1[14]`/`a1[15]` 循环上界均实读）
- **调用者**: `0x620B0302`（`+0x211`）
- **被调者**: `0x620AB749`（56 B，浮点容差比较）、`0x620AB962`（36 B，分量宽度）
- **置信度**: medium
- **存疑点**: `a3`（配置块）里 11 个 float 容差的确切分工（伪 C 里 `v32[0..10]` 全填 `1e-6` 的默认值可见，但各槽对应哪个语义未深挖）

### `0x620B0302` — `D3DX_WeldVertices`
- **大小**: 805 B
- **摘要**: **顶点焊接 / 去重（`D3DXCleanMesh` 的 weld 阶段）**。入参 `(edi=a1 未知, a2=mesh, a3=tolCfg, a4=顶点数组或0, a5..a7=提交参数)`。`a3` 为空时在栈上构造默认容差（`v32[0..9]=1e-6`、`v32[10]=0`）。校验 `a2->vtbl[+32] & 0x440` 为 0（否则 `0x8876086C`）。取顶点数 `vtbl[+20]`、面数 `vtbl[+16]`、FVF `vtbl[+24]`；若未给顶点数组则 `sub_6209E7B0(12*faces)` 分配临时缓冲并用 `vtbl[+84]` 填充。分配 3 个 `4*顶点数` 的工作数组（`v45`=重映射表初始化为恒等、`v43`=顶点拷贝、`v44`=邻接/链）。Lock 顶点缓冲（`vtbl[+80]`）→`sub_620AB6EA` 建顶点邻接 →Lock 索引缓冲（`vtbl[+56]`/`vtbl[+44]` 得 `v42`）。**主循环**：对每个顶点用 `sub_620B00AB` 与同邻接簇内的候选顶点比较，等价则把 `v45[候选]=本顶点`（并置 `v38=1` 表示有改动）。有改动时 `vtbl[+64]` Lock 索引缓冲 → 按 `v33`（是否 32 位）把每个索引 `v45[index]` 重写 → `vtbl[+68]` Unlock，最后 `vtbl[+100]` 以 `0x2000000` 标志提交。
- **证据**: `[ASM-VERIFIED]`（`sub_620B0302 @74559`，379 行；`0x2000000` 提交标志、`vtbl+44/56/60/64/68/80/84/100` 的 Lock/Unlock/提交序列、3 次 `sub_6209E7B0` 分配、`sub_620B00AB` 唯一调用点均实读）
- **调用者**: 无内部 xref（对外 API 入口）
- **被调者**: `0x6209E7B0`、`0x6209E820`、`0x620AB6EA`（95 B，顶点邻接构造）、`0x620AB7C0`、`0x620B00AB`
- **置信度**: high

### `0x620B0627` — `CD3DXMeshDecl32_DtorBody`
- **大小**: 115 B
- **摘要**: `off_62110CC0` 类的析构体：`*this=&off_62110CC0`，若 `this[1]` 非空则 `sub_620AC452(this[1], 3)`（释放邻接结构），随后依次释放 `this[4]/[5]/[6]`（+0x10/+0x14/+0x18 三个数组）、`this[7]`（+0x1C 的声明对象，走它自己的 `vtbl+8`=Release）、`this[18]`（+0x48 若非空）与 `this[16]`（+0x40）。每释放一格都把指针置 0。
- **证据**: `[ASM-VERIFIED]`（`sub_620B0627 @75003` 附近；`mov dword ptr [this], offset off_62110CC0` 与 6 处 `call sub_6209E820` 序列确认）
- **调用者**: `0x620B7684`（28 B，scalar deleting destructor，已建档）
- **被调者**: `0x6209E820`、`0x620AC452`
- **置信度**: high

### `0x620B0EFB` — `CD3DXMeshDecl32_ComputeMaxVertexBlend`
- **大小**: 583 B
- **摘要**: **计算每顶点最大混合权重数（`ID3DXMesh::GetMaxVertexBlendMatrixIndex` 的数据准备）**。`this+0x2C` 位 2 已置位则直接返回 0（缓存）。调 `this->vtbl[+88](this, this+0x0C)` 取顶点数（`this+0x0C`）与 stride；释放并重建 `this[5]/this[6]` 两个 `4*顶点数*boneCount` 的数组；清零 `this[4]` 的 boneCount 个计数器。**第一遍**：遍历所有三角形块的每个角，把该角所属的 bone/矩阵号映射进 `this[5]`（写角序号）与 `this[6]`（写权重），并 `this[4][bone]++`。**第二遍**：对每个顶点做**选择排序**把权重降序排列（同时交换 `this[5]` 里的角序号）；排序后 `min(计数,4)` 之外的分量清零。最后 `this+0x2C |= 4` 置缓存位。即「每顶点保留权重最大的 4 个 bone（D3D8 硬件限制）」。
- **证据**: `[ASM-VERIFIED]`（`sub_620B0EFB @76229`，275 行；`this+44 & 4` 缓存位、`cmp v13,4` 的「最多 4」截断、选择排序的 swap 序列确认）
- **调用者**: `0x620B0DAA`（337 B，`+0x1D`）
- **被调者**: `0x6209E7B0`、`0x6209E820`
- **置信度**: high

### `0x620B1142` — `CD3DXMeshDecl32_SetDeclaration`
- **大小**: 52 B
- **摘要**: 给声明对象绑定设备。校验 `a2->vtbl[+32] & 0x440` 为 0，否则 `0x8876086C`；`this[7]=a2`（+0x1C 存设备），对设备 `vtbl[+4]`=AddRef，再 `sub_620AC63F(this, a3)`（400 B，按 FVF 重建声明内部结构）。
- **证据**: `[ASM-VERIFIED]`（`sub_620B1142`，33 行；`mov [esi+1Ch],eax` + `call dword ptr [ecx+4]` 确认）
- **调用者**: `0x620B1176`（23 B，`+0xF`）
- **被调者**: `0x620AC63F`
- **置信度**: high

### `0x620B1176` — `CD3DXMeshDecl32_Init`
- **大小**: 23 B
- **摘要**: `this[1]=a3`（+0x04 存 FVF）/ 容量，然后转 `sub_620B1142(this, a2, a4)` 完成设备绑定。即「构造后设置 FVF 再绑设备」的薄封装。
- **证据**: `[ASM-VERIFIED]`（`sub_620B1176`，13 行）
- **调用者**: `0x620BD079`（158 B，工厂函数 `+0x38`，已建档）
- **被调者**: `0x620B1142`
- **置信度**: high

### `0x620B118D` — `CD3DXMeshDecl16_DtorBody`
- **大小**: 115 B
- **摘要**: `0x620B0627` 的 **16 位对偶**：`*this=&off_62110D38`，其余释放序列（`this[1]`→`sub_620AC452(...,3)`、`this[4]/[5]/[6]`、`this[7]` Release、`this[18]`、`this[16]`）逐条相同。
- **证据**: `[ASM-VERIFIED]`（`sub_620B118D @?`；`mov dword ptr [this], offset off_62110D38` 确认；与 `0x620B0627` 逐行同构）
- **调用者**: `0x620B76A0`（28 B，scalar deleting destructor）
- **被调者**: `0x6209E820`、`0x620AC452`
- **置信度**: high

### `0x620B1A61` — `CD3DXMeshDecl16_ComputeMaxVertexBlend`
- **大小**: 583 B
- **摘要**: `0x620B0EFB` 的 **16 位对偶**（已用指令级 diff 证实：275 行汇编去注释后与 `sub_620B0EFB` **仅跳转目标不同，指令完全相同**）。同样做两遍：分配→逐角填 bone/权重→每顶点降序选择排序→截断到 4 个→置缓存位 `+0x2C |= 4`。
- **证据**: `[ASM-VERIFIED]`（`sub_620B1A61 @77853`，275 行；与 `@76229` 的 `Compare-Object` 结果 44 处差异全为 `loc_` 跳转目标）
- **调用者**: `0x620B1910`（337 B，16 位版 `0x620B0DAA`，`+0x1D`）
- **被调者**: `0x6209E7B0`、`0x6209E820`
- **置信度**: high

## 批次小结

- 已确认 34 / 存疑 6

- **本批内容类型判定：D3DX8 静态库（不是 render2d 业务）。**

  依据（全部为机器码/汇编级，非文本关键词）：
  1. **顶点声明令牌立即数**：`sub_620AFF88` 逐条生成 `0x20000000`(`D3DVSD_STREAM(0)`)、
     `0x40020000`/`0x40030000`(`D3DVSD_REG(POSITION, FLOAT3/FLOAT4)`)、`0x40050002`(`NORMAL`)、
     `0x40020003`(diffuse)、`0x40000004`(specular)、`0x40060005/6`(blendweight/matrix)、
     `((n-1)<<16)|0x40000001`(`D3DVSD_SKIP`)、`0xFFFFFFFF`(`D3DVSD_END`)。这是 D3D8 独有的令牌格式。
  2. **D3DX 分派实现表**：本批多个被调者是 `jmp off_6211E9C0/E9C4/E9D8/E9DC` 这样的 6 字节桩
     （`sub_620CEAFD`/`sub_620CEDAA`/`sub_620CEE73`），表基址 `0x6211E9C0` 起连续排布，
     每槽指向一个 `sub_620CExxx` 的真正实现。
     全模块的桩统计：**`jmp off_6211E9xx` = 32 个**、**`jmp off_6211EAxx` = 56 个**、
     **`call sub_620E426A` = 58 处**。三者是同一套 PSGP 后端分派体系的两个子表。
  3. **D3DX 网格算法全套齐备**：重心坐标（`0x620AF7CB`）、包围球（`0x620AF956`）、
     法线生成（`0x620AFB83`）、顶点焊接（`0x620B0302`+`0x620B00AB`）、
     `ID3DXMesh::ComputeMaxVertexBlendMatrixIndex` 数据准备（`0x620B0EFB`/`0x620B1A61`）、
     顶点声明转换（`0x620AF3D6`/`0x620AF53E`）。
  4. **两个 28 槽虚表** `off_62110CC0`(0x620B) / `off_62110D38`(0x620B) 是同一模板的
     32 位/16 位索引两次实例化，逐槽一一对应（槽 `[0x00]`/`[0x04]`/`[0x08]`…`[0x6C]` 全部对位）。
     槽 `[0x00]`（`sub_620B069A` / `sub_620B1200`）就是 **`QueryInterface`**：`repe cmpsd` 比 4 个 DWORD。
     **两个 IID 的原始字节已实读**：
     - `dword_62115B68` = `{0x00000000, 0x00000000, 0x000000C0, 0x46000000}`
       → 即 **`IID_IUnknown` = {00000000-0000-0000-C000-000000000046}**（Data4 首字节 C0、末字节 46）
     - `dword_62111778` = `{0x8DB06ECC, 0x408AEBFC, 0x74300494, 0x153577B4}`
       → GUID `{8DB06ECC-408A-EBFC-7430-0494153577B4}`（本 APP 自己的 IID，非 D3DX 官方 IID）
     这是 COM 对象（而不是普通 C++ 类）的铁证 —— 两个 28 槽表 = 两个 COM 实现的 vtable。
  5. **D3DERR_INVALIDCALL 常量 `0x8876086C`** 在本批出现 6 次（`sub_620AFF88`、`sub_620B0302`、
     `sub_620AFB83`、`sub_620B1142`、`sub_620AF956`…）。
  6. **零业务特征**：40 个函数体内**无任何游戏资源字符串**（`.rat/.tbl/.t32/.wav/.scn/.pak/.tan/.tbm`）、
     **无 Win32 文件/输入 API**、**不在任何虚表槽** —— 已用 `VTABLES.md` 全表（263 张表、3,101 槽）
     做集合求交验证，本批 40 个 EA **命中 0 个槽位**。
     注：本批不被 FLIRT 判为库，也不满足「R001 Q4 兜底降级 business」的两个例外条件，
     是**纯粹因为分类规则未覆盖**而滞留为 business 的。

- **★ 需要主程立刻修的规则（重要）：`build.py::detect_d3dx_region` 漏掉了整整一个 D3DX 面**

  现有规则只从 `off_6211EAxx` / `sub_620E426A` 取种子（实测 105 个种子，
  EA 区间 `0x620CE88F .. 0x62109EFD`），再各向外扩 `0x2000`，得到覆盖区间
  `0x620CC88F .. 0x6210BEFD`。**本批 `0x620AEA05 .. 0x620B1A61` 完全落在该区间之外**
  （最近的种子在 `0x620CE88F`，距本批末尾 `0x620B1A61` 有 `0x1CE2E` ≈ 118 KB），
  因此 40 个函数全被判成 business/render2d。

  但这个面同样是 D3DX8：
  - 它用的是 `off_6211E9xx` 表（**不是** `off_6211EAxx`），两者是同一族的两个子表；
  - 它大量调用 `0x620AB7C0` 等声明辅助函数（这些函数本身在 `0x620AB000` 段，同样未被覆盖）。

  **建议修法（两条都加上）**：
  1. 种子集加入 `off_6211E9xx`（`0x6211E9C0..0x6211E9E4` 一带的桩）；
  2. 种子集加入「引用 `D3DVSD_` 令牌立即数」的判别：机器码里出现
     `0x20000000` / `0x40000000|reg<<16|type` / `0xFFFFFFFF` 结尾的令牌序列即为顶点声明生成器，
     其调用链上游的整个 mesh 算法面一并归 library。

  **预估收益（已有事实层快照）**：`0x620AA000..0x620C3100` 这块共 **487 个函数**，目前
  `library=20 / business=445 / thunk=22`；本批 40 个只是 `0x620AEA05..0x620B1A61` 这 89 个函数里的一小部分。
  若按上述规则补全，**保守估计还能再降 300+ 个 business**。
  已知同族待判函数举例：`0x620AE968`（声明解析配套）、`0x620AB4CA`（声明验证，9 处 `D3DVSD_` 令牌比较）、
  `0x620AB7C0`（FVF 解析器，200 B，被 25 处调用）、`0x620B0DAA`/`0x620B1910`（虚表槽 0x5C）、
  `0x620B1FBF`/`0x620B2E99`（虚表槽 0x1C，薄封装转发到 `0x620AFF88`）。

- **关键线索**
  - 32 位索引面：`off_62110CC0` + `0x620AE9xx..0x620B06xx`；16 位索引面：`off_62110D38` + `0x620B11xx..0x620B1Axx`。
    两侧函数可**成对对应**：本批 40 个里除 `0x620AF7CB`(重心坐标)/`0x620AF956`(包围球)/`0x620AFB83`(法线生成)/
    `0x620AFF88`(声明生成)/`0x620B00AB`(顶点比较)/`0x620B0302`(焊接)/`0x620AF769`(顶点大小)/
    `0x620AF7AE`(声明基类析构) 这 8 个是单份共享工具外，其余 **32 个都能在 32/16 位两面各找到一个孪生体**
    （孪生体多数落在本批外，例如 `0x620B138E`↔`0x620B0828`、`0x620B1910`↔`0x620B0DAA`）。
  - 全部 40 个函数**无字符串引用、无 API 导入**（模块内的窗口/输入/文件 API 全部集中在
    `0x6208xxxx`、`0x6209Exxx` 这些更早的段，本批所在区间一条都没有）。
  - `sub_6209E7B0`/`sub_6209E820`（226/341 处调用）是**模块内部自己的 size-class 堆**，
    与 CRT 的 `malloc/free` 不同源；D3DX 侧全用它，Rust 重写时不要误当 `malloc`。

- **需要主程跟进**
  1. **修 `build.py`**（如上），并重跑全链路（build → summarize → merge → domain_index → plan_batches → track → check_consistency）。
  2. **重切批**：`0x620AA000..0x620C3100` 应该整块标 library，不再进 render2d 批次，否则每批都会重复白挖。
  3. **本批名称里的类名是我按结构取的（`CD3DXMeshDecl32/16`）**，不是 IDA 里的真符号。
     若后续拿到了 D3DX8 的 `.lib` 符号表或 FLIRT 签名，应以真符号覆盖我这 40 条 `new_name`。
  4. `0x620AF7CB`（重心坐标）与 `0x620AF956`（包围球）的**返回值约定**我只核到「写 out 参数 + 返回指针/0」，
     没完全确定是不是 D3DX 原版的 `D3DXVECTOR3*` 返回，若要在 Rust 侧重用到这两个算法需再核一次调用点的用法。

- **对移植的意义**：本批 40 个函数**全部不移植**。我们侧的 2D 绘制若与 3D 网格法线/焊接相关，
  要么是走 D3D8 设备直通（我们已用 wgpu），要么这几个 API 在 GA 原版里根本没被游戏逻辑调到
  （本批大量函数「无内部调用者」，是 D3DX 对外 API 面）。**优先查 `0x620C3AE9`/`0x620C43F1`
  这类真正被网格装载路径调用的入口，而不是继续挖本区域。**
