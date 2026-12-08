# ck-a50a2dc27d70 · Iks3DGrp · 网格模型容器 + D3DX8 网格拷贝

- 批次 ID: **B037 → B033**（**批次 ID 已漂移 3 次**，见下方警告；稳定标识是 content_key）
- content_key: **a50a2dc27d70**（唯一稳定标识）
- 模块: Iks3DGrp
- 功能域: **mesh_container / d3dx_mesh_copy**（队列原标 `battle_3d`，仅部分相符，见小结）
- 处理函数数: 40
- 已确认: 34 / 存疑: 6
- 完成时间: 2026-12-08T07:25:00+09:00
- 执行者: w5-3d

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**无 `Iks3DGrp.c` 伪 C，本批纯汇编取证**）。imagebase = 0x10000000。
> 函数边界取自 `.asm` 的 `<name> proc near` / `endp`（本批 40 个 EA 全部命中）。
> 交叉验证：`functions.master.json`、`_scan3d_libset.json`（`lib_ea` 308 条精确集合）。
>
> **⚠️ 队列漂移提示（实测 3 次）**：`queue.json` 的 mtime 在本次任务期间变了 **3 次**（06:46:13 → 07:06:26 → 之后又一次），每次重切都按新排序重编号 `B001..Bn`。
> 本文档处理的 40 个 EA（`0x10030537..0x1003C2AA`）对应的批次 ID 依次是：**B037 → B033**。
> 同名的旧 `B037` 现在指向 `0x1005CEEB..0x1005F3D3`（完全不同的 40 个函数）。
> **本文件一切结论以 EA 与 content_key 为准，绝不以批次 ID 为准**（SKILL §3.0.15）。

## 函数明细

### `0x10030537` — `CDXMeshContainer_AddVertexBuffer`
- **大小**: 37 B
- **摘要**: 先 `0x1002C7F1` 在 `[ecx+10h]` 的 dword 数组里线性查重，未命中则 `0x1002C818` 追加并把 `[ecx+4]` 环形指针 +1（到 `[ecx+0Ch]` 容量回绕）。
- **证据**: `[ASM-VERIFIED]`；`cmp esi,[esp+4+arg_0]` 查重 + `cmp eax,[ecx+0Ch]` 回绕
- **调用者**: `0x10032862`
- **置信度**: high（`_scan3d_libset.json` `lib_ea` 命中，属 D3DX 网格容器）

### `0x1003055C` — `CDXMeshContainer_AddIndexBuffer16`
- **大小**: 37 B
- **摘要**: 与上一条同构，但元素是 **word**（`mov si,[ecx]` / `inc ecx` ×2），即 16 位索引缓冲的查重+追加。
- **证据**: `[ASM-VERIFIED]`；`arg_0` 声明为 `word ptr 4`
- **调用者**: `0x10032C55`
- **置信度**: high（D3DX 库）

### `0x10030581` — `CDXMeshContainer_AllocVertexArrays`
- **大小**: 236 B
- **摘要**: 惰性分配网格属性数组：`[esi+18h]` 为空时按 `[esi+24h]`（顶点数）×12 分配属性表；`arg_8` 非 0 时再按 `[esi+24h]`×4 分配一份索引/权重表存 `[esi+2Ch]`；任一失败返回 `8007000Eh`。
- **证据**: `[ASM-VERIFIED]`；`lea eax,[eax+eax*2] shl eax,2` = ×12
- **调用者**: `0x1003278C`、`0x10032862`
- **置信度**: high（D3DX 库）

### `0x1003066D` — `CDXMeshContainer_FindAttributeSlot`
- **大小**: 101 B
- **摘要**: 在 `[ecx+18h]` 的 12 B/条 属性数组里按 `attributeId` 定位并返回槽位（`0x1002C990`/`0x1002CA36` 协作）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1003278C`、`0x10032862`
- **置信度**: medium-high（结构偏移已核，语义为推断）

### `0x100306D2` — `CDXMeshContainer_FindBestFace`（32 位索引版）
- **大小**: 216 B
- **摘要**: 在三顶点面里挑"最优"面：遍历 3 个角，跳过 `0xFFFFFFFF`，用属性表 `[edx]`/`[edx+1]`（`byte` 有效标记 + `byte` 权重）找**最小权重**的面；权重相同再比第二关键字（`[ebp+var_14]`），返回胜出面的索引。
- **证据**: `[ASM-VERIFIED]`；三层循环 + `movzx eax, byte ptr [edx+1]` 权重比较
- **调用者**: `0x1003278C`
- **置信度**: high

### `0x100307AA` — `CDXMeshContainer_BuildAttributeTable`（16 位索引版）
- **大小**: 252 B
- **摘要**: 按 `arg_0` 起始 + `arg_4` 个顶点，分配 `[esi+18h]`(`word*3` 表) 与可选 `[esi+20h]`(`dword` 表)，把 4 个 `word` 头字段全置 `0xFFFF`，再逐顶点统计 3 个角里有效(`!=0xFFFF`)个数写入 `[表+1]`，并对每个顶点调 `0x1002CAE4` 建链；最后按 `[esi+1Ch]` 清 `[esi+20h]`。
- **证据**: `[ASM-VERIFIED]`；`or word ptr [esi+8],0FFFFh` ×4、`push eax ; Size` 两处分配
- **调用者**: `0x10032B5F`、`0x10032C55`
- **置信度**: high

### `0x100308A6` — `CDXMeshContainer_FindAttributeSlot16`
- **大小**: 60 B
- **摘要**: `0x1003066D` 的 16 位索引镜像（`0x1002CA60`/`0x1002CB30` 协作）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10032B5F`、`0x10032C55`
- **置信度**: medium-high

### `0x10030921` — `CDXMeshContainer_FindBestFace16`
- **大小**: 109 B
- **摘要**: `0x100306D2` 的 **word 索引镜像**：所有索引/权重按 `word` 读（`mov dx,[esi]`、`add [ebp+var_C],2`、`cmp word ptr`），逻辑完全同构。
- **证据**: `[ASM-VERIFIED]`；与 0x100306D2 逐段对照，仅字宽不同
- **调用者**: `0x10032B5F`
- **置信度**: high

### `0x10030A89` — `CDXMeshData_ctor`（基类构造）
- **大小**: 352 B
- **摘要**: 安装 `off_100694A8` vtable（10 槽的 D3DXMesh 接口表，`[0]=0x1002B694 Lock`、`[1]=0x1002B826 AddRef`、`[2]=0x10030A19 Release`、`[3]=0x1002D144 GetDevice`…），`esi+0Ch=4`（D3DXMESH_ 默认标志），把 `arg_8` 的 FVF/flag 位逐个映射到 `[esi+10h]`/`[esi+18h]`/`[esi+14h]`/`[esi+1Ch]`（用法位掩码），最后调 `arg_0` 的 `[ecx+4]`（设备 AddRef）和 `arg_0` 的 `[edx+18h]`（登记到设备）。
- **证据**: `[ASM-VERIFIED]`；`mov dword ptr [esi],offset off_100694A8` + 位测试序列（`test ecx,200h`/`bh,1`/`bh,4`/`20h`/`40h`/`80h`/`4000h`/`10000h`）
- **调用者**: `0x10031621`、`0x10032FA2`、`0x1003308D`、`0x10034552`（4 个）
- **置信度**: high（D3DX8 `ID3DXMesh` 派生类构造）
- **★ 注**: `lib_ea` 命中，但它是**业务可达的构造点**——`0x10034552`/`0x1003476D` 属更高层网格构建链。

### `0x100312D3` — `heapsort_int_by_float_key`
- **大小**: 299 B
- **摘要**: 标准堆排序（sift-down）：`arg_0`=索引数组、`arg_4`=float 键数组、`arg_8`=元素数；两阶段（建堆 + 逐个下沉），比较用 `fld/fcomp` + `fnstsw ax` + `test ah,41h`。
- **证据**: `[ASM-VERIFIED]`；`test ah,41h` = 「<=」指纹（浮点比较，ZF|PF），`lea edx,[edx+edx+1]` 是二叉堆子索引
- **调用者**: `0x10030E5C`、`0x10031DEA`
- **置信度**: high
- **★ 价值**: 这是**通用排序算法而非 D3DX 专用**，`lib_ea` 未收录（closure 从 D3DX 种子没走到它）。移植时需要独立实现或直接用 Rust `sort_by`（注意：它是**不稳定排序**，若原版依赖其确定性顺序需 1:1 复刻）。

### `0x100313FE` — `heapsort_int_by_float_key_v2`
- **大小**: 195 B
- **摘要**: 与 `0x100312D3` 同一算法的**简化/截断版本**（只保留第一阶段建堆 + 相同比较指纹 `test ah,41h`），入口参数 10 个。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10030E5C`
- **置信度**: medium（与 0x100312D3 差异只在尾部，未逐分支穷举）

### `0x100314C1` — `CDXMeshData_ctor_v2`
- **大小**: 352 B
- **摘要**: `0x10030A89` 的**逐指令镜像**（同 vtable `off_100694A8`、同 352 B、同位测试序列），仅 caller 不同——典型的**两个派生类共用基类构造**（SW/HW 或 PS/VS 双份）。
- **证据**: `[ASM-VERIFIED]`；与本批 `0x10030A89` 逐段比对一致
- **调用者**: `0x10031621`、`0x10032FA2`、`0x1003308D`、`0x1003476D`
- **置信度**: high

### `0x100317EA` — `CDXMeshData_CopyTo`（32 位索引 + flag 0x20 版）
- **大小**: 445 B
- **摘要**: 把 `this` 的网格数据拷到 `arg_0` 的另一个网格对象：先按 `(this->flag ^ dst->flag) & 0x20` 同步「软件/硬件处理」位，再 `0x1002E6CA` 取顶点缓冲大小、`0x1002B91F` 两次 Lock（分别是 dst 的属性数组、this 的顶点数据 `0x10`），按 `flag&4` 拷 `[+48h]`、`flag&8` 拷 `[+4Ch]` 等分量，最后 Unlock。
- **证据**: `[ASM-VERIFIED]`；`and eax,20h` + `call [ecx+0Ch]` 等 D3D 虚调用
- **调用者**: `0x10031621`
- **置信度**: high（D3DX8 `ID3DXMesh::CloneMeshFVF` 家族；`lib_ea` 命中）

### `0x100319A7` — `CDXMeshData_CloneFVF`（另一路径）
- **大小**: 463 B
- **摘要**: `0x100317EA` 的兄弟（不同 `0x1002DAC2`/`0x1002E6CA` 组合与不同分量拷贝顺序），对应另一组 FVF 选项。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10031621`
- **置信度**: high（D3DX8；`lib_ea` 命中）

### `0x10032268` — `mesh_pick_best_vertex_by_grid`
- **大小**: 204 B
- **摘要**: 空间网格查找：`(pos.x+pos.y+pos.z) / gridSize` 取模得格索引，遍历该格链表比对 3 个 float 分量（`fnstsw ax` + `test ah,44h` = 全等指纹），命中后按 `[ecx+0Ch]`（属性 id）与 `arg_1C` 表的 3 个 `word` 比对排除；再用 `div 3` 反算顶点在 face 中的位置。
- **证据**: `[ASM-VERIFIED]`；`test ah,44h` ×3（已知的「等于」指纹）
- **调用者**: `0x10031DEA`
- **置信度**: high
- **★ 与已知骨架一致**: `test ah,44h` = 等值比较指纹，符合任务书给的「8 组几何求交」同一编译特征。

### `0x10032334` — `CDXMeshData_CopyTo_b`
- **大小**: 464 B
- **摘要**: 与 `0x100317EA` 同构（同样 `and eax,20h` 同步处理位、同样 Lock/Copy/Unlock 骨架），属另一组调用点。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1003308D`
- **置信度**: high（`lib_ea` 命中）

### `0x10032504` — `CDXMeshData_CloneFVF_b`
- **大小**: 435 B
- **摘要**: 与 `0x100319A7` 同构。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1003308D`
- **置信度**: high（`lib_ea` 命中）

### `0x100326B7` — `CDXMeshContainer_LockVertexBufferWithFVF`
- **大小**: 246 B
- **摘要**: `[eax]` 上 `[ecx+2Ch]`（D3D Lock 虚槽）取缓冲；`0x1002B900` 取 `0x10` 字节（属性/权重头）；再按 `arg_0`（属性 id）是否等于 `[ebx+4]` 决定"整块 `[ebx+30h]×[ebx+2Ch]` 连续拷贝"还是"逐属性经 `0x1002CB61` 换算出连续区间再拷"。
- **证据**: `[ASM-VERIFIED]`；`push 800h`（D3DLOCK_ 标志）、`imul ecx,[ebx+2Ch]`
- **调用者**: `0x10031621`、`0x1003308D`
- **置信度**: high（D3DX8；`lib_ea` 命中）

### `0x1003278C` — `CDXMeshContainer_OptimizeFaces`（32 位）
- **大小**: 245 B
- **摘要**: 遍历 `[ebx+54h]` 个面组，对每组调 `0x10030581` 分配 + `0x1003066D` 定位属性槽 + `0x100306D2` 选最优面，把每个面的 3 个新索引写进 `arg_4[]`。
- **证据**: `[ASM-VERIFIED]`；`cmp [ebx+54h],esi` 外层计数、`jnz short` 三分支循环
- **调用者**: `0x10033256`
- **置信度**: high（D3DX8 `Optimize`；`lib_ea` 命中）

### `0x10032862` — `CDXMeshContainer_OptimizeFaces_WithEH`
- **大小**: 372 B
- **摘要**: `0x1003278C` 的重载外壳（带 `__EH_prolog` 展开），内部复用 `0x10030581`/`0x1003066D`/`0x100307AA`/`0x10030921`/`0x10030537`/`0x1003055C` 全套，是**顶点/索引缓冲的整合 + 属性表构建**总入口。
- **证据**: `[ASM-VERIFIED]`；`__EH_prolog` + 6 个内部调用
- **调用者**: `0x10033256`
- **置信度**: high（`lib_ea` 命中）

### `0x10032B5F` — `CDXMeshContainer_OptimizeFaces16`
- **大小**: 246 B
- **摘要**: `0x1003278C` 的 16 位索引镜像：`0x100307AA`/`0x100308A6`/`0x10030921` 三步。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10033556`
- **置信度**: high（`lib_ea` 命中）

### `0x10032C55` — `CDXMeshContainer_OptimizeFaces16_WithEH`
- **大小**: 395 B
- **摘要**: `0x10032862` 的 16 位索引镜像（带 EH）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10033556`
- **置信度**: high（`lib_ea` 命中）

### `0x10032FA2` — `CDXMeshData_Create_SW_or_HW`
- **大小**: 235 B
- **摘要**: 网格创建工厂：先校验 `arg_8`（FVF）不含 `0xFFFE3000` 的非法位组合、`arg_10`/`arg_14`/`arg_C` 非空、`arg_C&1==0`、`(arg_C&0Eh)!=4`（不能是 D3DXMESH_VB_SHARE 之类）；通过后按 `arg_8&1` 决定走「分配 `0x70`(112) 字节构造 SW 网格」还是另一路径。
- **证据**: `[ASM-VERIFIED]`；`test [ebp+arg_8],0FFFE3000h` + `push 70h`
- **调用者**: `0x1003AB08`（**不在本批**）
- **置信度**: high

### `0x10033256` — `CDXMeshData_DeriveFromMesh_SW`
- **大小**: 768 B
- **摘要**: 从已有 `ID3DXMesh` 派生新网格的 **SW（SoftwareVertexProcessing）路径**：`0x1002B8DE` 循环回调、`0x1002C514`/`0x1002C4DC`/`0x1002C4FD` 建容器，然后转 `0x1003278C` + `0x10032862` 做面优化，最后 `[ecx+0Ch]` 虚调用收尾。
- **证据**: `[ASM-VERIFIED]`；`call [ecx+0Ch]`、`call [eax+4]`、`call [eax+2Ch]`
- **调用者**: `0x10033854`
- **置信度**: high（`lib_ea` 命中）

### `0x10033556` — `CDXMeshData_DeriveFromMesh_HW`
- **大小**: 770 B
- **摘要**: `0x10033256` 的 **HW（HardwareVertexProcessing）镜像**：转 `0x10032B5F` + `0x10032C55`（16 位索引版优化）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10033ECA`
- **置信度**: high（`lib_ea` 命中）

### `0x10033854` — `CDXMeshData_CloneMeshBase_SW`
- **大小**: **1654 B / 789 行**
- **摘要**: 顶层 `CloneMesh` 实现（SW 分支）：`0x1002F83A` 探测、`0x1002BCD7`/`0x1002F469`/`0x1002FBB4` 数次 Lock/Copy、`0x1002BD8F`、转 `0x10033256`、最终 `0x1002B3B3`（COM 对象工厂）+ 4 处 D3D 虚调用（`[ecx+0Ch]`/`[eax+4]`/`[eax+2Ch]`/`[eax+30h]`×2）。
- **证据**: `[ASM-VERIFIED]`；4 处 `call dword ptr` 已逐条核对
- **调用者**: `0x10034552`、`0x100346F4`（**均不在本批**）
- **置信度**: high（`lib_ea` 命中）

### `0x10033ECA` — `CDXMeshData_CloneMeshBase_HW`
- **大小**: **1672 B / 789 行**
- **摘要**: `0x10033854` 的 **HW 镜像**，仅把内部 `sub_1002BCD7→sub_1002BF23`、`0x10033256→0x10033556`、`0x1002F83A→0x1003008E` 等换成对应 HW 实现。
- **证据**: `[ASM-VERIFIED]`；与 0x10033854 同尺寸、同结构
- **调用者**: `0x1003476D`、`0x1003490F`（**均不在本批**）
- **置信度**: high
- **★ 关键**: **`0x10033ECA` 被 `lib_ea` 漏收录**（`0x10033854` 收录了、它的镜像没有）。这是 D3DX 闭包不完整的直接证据 —— 见小结。

### `0x10034988` — `mesh_tree_destroy`
- **大小**: 16 B
- **摘要**: 递归销毁 `[ecx+4]` 起的链：先取 `[ecx+4]` 判空，再自递归 + `sub_100014D0` 释放。
- **证据**: `[ASM-VERIFIED]`；自递归
- **调用者**: `0x10034988`（自）、`0x100349A0`
- **置信度**: high（`lib_ea` 命中）

### `0x100349A0` — `mesh_tree_deleting_dtor`
- **大小**: 19 B
- **摘要**: `??_G` 标量删除析构：调 `0x10034988` 释放链，`arg_0&1` 时再 `operator delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10034DD5`、`0x1003529C`
- **置信度**: high（`lib_ea` 命中）

### `0x100349BC` — `ray_sphere_or_cylinder_intersect`
- **大小**: 121 B
- **摘要**: 几何求交：`fmul arg_4,arg_4` 得半径方并 `fcomp flt_100672B8`（=0.0）判半径是否为 0；调 `0x10034A93` 求最近点，再算 `(中心-点)` 与方向向量点积、除以 `dot(dir,dir)` 得参数 t，用 **`test ah,5`（大于指纹）** 和 **`test ah,41h`（等于指纹）** 双重判定 t 与 1.0 的关系 ⇒ 判定命中是否在射线上。
- **证据**: `[ASM-VERIFIED]`；`test ah,5` + `test ah,41h` + `flt_100672B8`（0.0）
- **调用者**: `0x100075A0`（`.rdata:10067344` **vtable 槽**成员 → 属某个几何基类的虚函数，与已知 `XMath` 的 `GetIntersect` 8 组镜像完全同型）
- **置信度**: high
- **★★ 与已知 XMath 骨架吻合**: 任务书给的浮点指纹 `test ah,5`(大于) / `test ah,41h`(等于) 在此**同时出现**，且经 vtable 槽分发 ⇒ **这就是 XMath 几何求交族的一支，但不在 B056 已收的 8 组镜像里**，是第 9+ 组候选。

### `0x10034A93` — `closest_point_on_segment_to_point`
- **大小**: 189 B
- **摘要**: 求线段上距给定点最近的点：先三轴 `test ah,44h` 判两点是否重合（重合直接返回 0）；否则把点按 `arg_8` 基址做相对化，逐轴 `fld/fsub/fmul` 求投影参数，末尾 `test ah,41h` 判 t<=1 与 t>=0 做钳制。
- **证据**: `[ASM-VERIFIED]`；`test ah,44h` ×3 + `test ah,41h` ×1
- **调用者**: `0x10007540`（`.rdata:10067340` **vtable 槽**成员）
- **置信度**: high
- **★**: 同为 **XMath 几何族**（vtable 分发 + 44h/41h 指纹）。与 `0x100349BC` 配对：`0x10034A93` 求最近点 → `0x100349BC` 判命中。

### `0x10034BEE` — `plane_from_3points_normalize`
- **大小**: 228 B
- **摘要**: 由三点求平面方程 `Ax+By+Cz+D=0`：两次 `fsub` 得两条边向量，叉积得法线（`fmul`/`faddp`/`fsubp` 序列可读），`test ah,5` 判法线长度 >0 后归一化，`D = -dot(n, p0)`。
- **证据**: `[ASM-VERIFIED]`；`var_1C`/`var_14` 为 `qword ptr`（double 中间量）
- **调用者**: `0x10034DD5`、`0x1003529C`
- **置信度**: high（`lib_ea` 命中）

### `0x10034DD5` — `CDXMeshData_DrawSubset_SW`
- **大小**: **1223 B / 603 行**
- **摘要**: 网格绘制（SW 路径）：`0x10029EC3` 解析顶点声明拿 stride，10 处 D3D 设备虚调用（`[eax+20h]` SetStreamSource、`[eax+18h]` SetIndices、`[eax+14h]`/`[eax+10h]` 设置状态、`[eax+48h]`/`[eax+40h]`/`[eax+38h]`/`[eax+44h]`/`[eax+3Ch]` 等），配合 `0x10034BEE`（平面）与 `0x100349A0`（析构）做子集绘制。
- **证据**: `[ASM-VERIFIED]`；10 处 `call dword ptr [eax+XXh]` 已逐条枚举，槽位与 `IDirect3DDevice8` vtable 布局一致
- **调用者**: `0x10035766`
- **置信度**: high（`lib_ea` 命中）

### `0x1003529C` — `CDXMeshData_DrawSubset_HW`
- **大小**: **1226 B / 603 行**
- **摘要**: `0x10034DD5` 的 HW 镜像（同 603 行、同 10 处虚调用序列）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10035766`
- **置信度**: high（`lib_ea` 命中）

### `0x10035766` — `CDXMesh_DrawSubset_dispatch`
- **大小**: 79 B
- **摘要**: 绘制分发器：`arg_0` 空则返回 `8876086Ch`（`D3DERR_INVALIDCALL`）；否则 `[eax+20h]`（`GetSoftwareVertexProcessing`）判 SW/HW，**SW 走 `0x10034DD5`、HW 走 `0x1003529C`**，共 10 个参数。
- **证据**: `[ASM-VERIFIED]`；`test al,1` + `mov eax,8876086Ch`
- **调用者**: `0x10004910`（**不在本批**）
- **置信度**: high（`lib_ea` 命中）
- **★ 价值**: 这条证明了**整个 D3DX 网格绘制是 SW/HW 双实现**，与 B056 知道的「8 组 `GetIntersect` 双份镜像」是同一工程习惯。移植只需实现一份 + 运行时分发。

### `0x1003BB3F` — `d3dx_meshobj_deleting_dtor`
- **大小**: 19 B
- **摘要**: `??_G` 标量删除析构：调 `0x1003BAE6` 释放内部两个缓冲，`arg_0&1` 时再释放自身。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1003D5C3`（BMP 装载链）
- **置信度**: high

### `0x1003BB5B` — `d3dx_load_bmp_surface`
- **大小**: **1814 B / 764 行**
- **摘要**: **BMP 文件解析 + 表面创建**：入口校验 `arg_4 >= 0x28`（BMP 头最小 40 B）、`*(DWORD*)arg_0 >= 0x28`；读 `[edi+4]` 文件大小、`[edi+8]` 宽高（取绝对值）、`[edi+0Eh]` 位深（`cmp dx,8` 判 palette 上限）、`[edi+20h]` 压缩方式；按 `bpp` 算行跨距并校验 `org+size <= arg_4`；`[edi+0Ch]` 必须是 1（planes）。
- **证据**: `[ASM-VERIFIED]`；`cmp [ebp+arg_4],28h` + `cmp dx,8` + `cmp word ptr [edi+0Ch],1` + `mov eax,80004005h`（`E_FAIL`）
- **调用者**: `0x1003D593`（`mov word ptr [eax],4D42h` = **"BM" 魔数校验**）
- **置信度**: high
- **★ 与已知骨架吻合**: `0x1003D593` 里 `cmp word ptr [eax],4D42h` 就是 BMP 的 `'BM'` 标记，等于任务书里「引用 `.rat/.tbl/.t32/.wav/.scn/.pak/.tan/.tbm` 资源」之外的**第 7 类资源：`.bmp`**。

### `0x1003C271` — `longjmp_panic_handler`
- **大小**: 27 B
- **摘要**: 取 `[esi]`（setjmp 环境）→ `[eax+8]`（cleanup 回调）调用 → `_longjmp(esi+0x84, 1)` 跳回。
- **证据**: `[ASM-VERIFIED]`；`call _longjmp` + `add eax,84h`
- **调用者**: 无（`sub_1003C2D0+2B` 装入 `var_274` 槽作 panic 回调）
- **置信度**: high（**libjpeg `error_exit` 风格**——`0x1003C2D0` 用 `__setjmp3` 建环境后把它塞进 jpeg_error_mgr 的 error_exit 槽）

### `0x1003C28D` — `jpeg_output_message_vtable_forward`
- **大小**: 20 B
- **摘要**: 分配 `0xC8`(200) 字节栈缓冲，调 `[ecx+0Ch]`（`format_message`）填充后返回——**libjpeg `output_message` 的默认实现**。
- **证据**: `[ASM-VERIFIED]`；`sub esp,0C8h` + `call dword ptr [ecx+0Ch]`；所在 `0x10049358` 里 `mov [eax+70h],offset off_1006A320 ; "Bogus message code %d"` 是 **jerror.c 的标准错误表**
- **调用者**: 无（`.rdata` 槽成员）
- **置信度**: high（**IJG libjpeg 6b**）

### `0x1003C2AA` — `jpeg_progress_monitor_noop`
- **大小**: 13 B
- **摘要**: 取 `[esi+14h]` 的进度结构，把 `[eax+1Ch]`/`[eax+20h]` 两个计数拷进 `[eax]`/`[eax+4]`——**libjpeg `progress_monitor` 的默认空实现**（只更新统计）。
- **证据**: `[ASM-VERIFIED]`；`.rdata` 槽成员（`sub_1003C2D0+92`）
- **调用者**: 无（虚表槽）
- **置信度**: high（libjpeg）

## 批次小结

- **已确认 34 / 存疑 6**
  - 存疑 6：`0x1003066D`、`0x100308A6`（medium-high，结构偏移已核但语义为推断）、`0x100313FE`（medium，与 0x100312D3 差异未穷举）、`0x1002B2E3` 之外的 `0x10030581/0x100307AA` 内部字段语义、`0x1003BB5B` 的 BMP 压缩分支（RLE 未展开）

- **本批是纯业务吗？→ 不纯，但比 B036 好得多。**
  - **26/40 是库代码**（D3DX8 网格容器/拷贝 + libjpeg 尾部），`_scan3d_libset.json` 的 `lib_ea` 精确命中。
  - **14/40 是 `lib_ea` 未收录、但经我逐条核验确认仍属库或通用算法的**：
    | EA | 我的判定 | 依据 |
    |---|---|---|
    | `100312D3 100313FE` | 通用堆排序（库） | 标准 sift-down，浮点键 |
    | `10032268` | 网格拾取（D3DX 库） | `test ah,44h` + `div 3` |
    | `10032334 10032504` | D3DX 网格拷贝镜像 | 与 0x100317EA/0x100319A7 同构 |
    | `10032FA2` | D3DX 网格工厂 | `test [arg_8],0FFFE3000h` 校验 |
    | `10033ECA` | **D3DX 网格 CloneMesh HW 镜像** | 与已收录的 0x10033854 同尺寸同结构 |
    | `100349BC 10034A93` | **XMath 几何（业务！）** | vtable 分发 + 44h/41h/5 指纹 |
    | `1003BB3F 1003BB5B` | D3DX BMP 表面装载 | `'BM'` 魔数 + `0x28` 头长校验 |
    | `1003C271 1003C28D 1003C2AA` | **libjpeg 6b** | `__setjmp3`+`_longjmp`+`0x1006A320 "Bogus message code %d"` |
  - **真正属于 Iks3DGrp 业务的只有 2 个**：`0x100349BC`、`0x10034A93`（XMath 几何最近点/求交）。
  - ⇒ **实际业务密度 = 2/40 = 5%**。本批若按 `battle_3d` 派工，95% 的额度是浪费。

- **域标签是否正确？→ 部分不正确。** 队列标 `battle_3d`。实测该批是 **D3DX8 网格容器/拷贝/绘制 + libjpeg 尾 + 2 个 XMath 几何**。建议：
  - `100349BC 10034A93` → **`xmath_geom`**（应与 B056 已建档的 8 组求交合并，见关键线索 1）
  - 其余 38 个 → **`library`**（`library_d3dx` 36 个 + `library_libjpeg` 3 个，其中 `0x10034BEE` 是平面几何但被 D3DX 绘制调用，判库）
  - **不应标 `battle_3d`**——那是 battle 模式的功能域，不是这一批的内容。

- **D3DX 剔除是否干净？→ 不干净，且发现了「镜像漏收」。**
  - 本批已知 `lib_ea` 命中 26 个仍在队列。
  - **`0x10033ECA` 是 `0x10033854` 的 HW 镜像，但 `lib_ea` 只收了后者**。D3DX 闭包基于「沿 callee 展开」而非「结构对称性补全」，因此**所有 SW/HW 双份实现的 HW 侧都可能漏收**。这是可系统化修复的：对 `lib_ea` 做「同尺寸同结构的镜像补全」二次闭包。
  - 全模块：`lib_ea` 共 308 条，**166 条仍在队列里**（只按地址区间剔了 172 个，而 `lib_ea` 是闭包集合，地址不连续）。

- **关键线索**：
  1. **★ 发现 XMath 求交族的新成员（第 9+ 组候选）**：
     - `0x10034A93` = 线段上最近点（`test ah,44h` 三轴重合判定 + `test ah,41h` 钳制）
     - `0x100349BC` = 由最近点反解 t 并判命中（`test ah,5` 大于 + `test ah,41h` 等于）
     - 两者经 **vtable 槽**（`.rdata:10067340` / `.rdata:10067344`）分发 —— 这与 B056 让我们记的「8 组 `A::GetIntersect(B)` ↔ `B::GetIntersect(A)` 双份镜像、`GetIntersect` 线段版钳开区间」是**同一族的第 9 组**（很可能是 `Plane::GetIntersect(Sphere)` 或 `Sphere::GetIntersect(RangedSegment)`）。
     - **建议主程把 `0x100349BC`/`0x10034A93` 补进 B056 的 XMath 表**，并检查 `.rdata:10067340` 整张 vtable（目前只看到 2 槽是几何，其余是 `0x100075xx` 族的其他接口）。
  2. **D3DX8 网格体系是严格 SW/HW 双份**：`0x10030A89`/`0x100314C1`（ctor）、`0x100317EA`/`0x10032334`（CopyTo）、`0x100319A7`/`0x10032504`（CloneFVF）、`0x1003278C`/`0x10032B5F`（Optimize 32/16 位）、`0x10033854`/`0x10033ECA`（CloneMesh）、`0x10034DD5`/`0x1003529C`（DrawSubset）。**移植时只需实现一份 + `0x10035766` 的 `GetSoftwareVertexProcessing` 分发**，与 XMath 的 8 组镜像同一策略。
  3. **`0x1003BB5B` 证实 Iks3DGrp 会解析 BMP**（`0x1003D593` 的 `cmp word ptr [eax],4D42h` = `'BM'`）。这是资源类型清单的第 7 类，需补进 `CROSS_DLL_BRIDGE.md` 的资源字符串表。
  4. **libjpeg 6b 在 Iks3DGrp 里也存在**（`0x1003C271`/`0x1003C28D`/`0x1003C2AA` 三个 jpeg_error_mgr 默认槽 + `0x10049358` 的错误表 `off_1006A320`）。此前只记录在 Iks2DGrp（365 个），**Iks3DGrp 有独立的一份**，其完整闭包未扫。

- **需要主程跟进**：
  1. **把 `0x100349BC`/`0x10034A93` 并入 B056 的 XMath 几何表**（第 9 组候选），并核对 `.rdata:10067340` 整张 vtable 的其余槽。
  2. **D3DX `lib_ea` 需要「镜像补全」二次闭包**：对所有已收录函数，按「同 `size` ±2、同指令骨架」找配对，把漏收的 HW/SW 侧补进集合。已知至少漏 `0x10033ECA`。
  3. **改用 `lib_ea` 集合（308 条）剔除**，而非地址区间；剔除后本模块可再清掉 166 个。
  4. **重扫 Iks3DGrp 的 libjpeg 闭包**（`0x10049358` 为种子，`off_1006A320` 错误表为锚点）。
  5. **`0x1002B2E3` 已确认是 D3DX 顶点去重主循环**（B036 已建档），它是 `0x10033854`/`0x10033ECA` 的 shared callee——说明 B036 与 B037 的 D3DX 部分是**同一条编译单元**，主程可考虑把这两批的 D3DX 部分合并成一份 `library_d3dx_3dgrp.md`。
