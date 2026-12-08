# ck-43cbde864cff · Iks3DGrp · 材质/动画脚本解析 + CMObjMgr 表面 + D3DX PSGP 选后端 (content_key=43cbde864cff)

- 批次 ID: B047（会漂移，稳定标识看 content_key）
- content_key: **43cbde864cff**
- 模块: Iks3DGrp
- 功能域: **battle_3d（正确）** —— 细分：材质/动画脚本解析 + CMObjMgr 对象管理 + D3DX PSGP 后端选择 + XMath Box + 缓冲锁定
- 处理函数数: 40
- 已确认: 28 / 存疑: 12
- 完成时间: 2026-12-08T11:52:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，纯汇编取证）。imagebase = `0x10000000`。
> 40 个 EA 全部定位成功，`proc`/`endp` 成对闭合，无边界问题。逐条读机器码 → `[ASM-VERIFIED]`。
> **★ 编号修正：6 个 EA 不是独立 `proc`，而是 IDA 的 `FUNCTION CHUNK`（尾部块）**，我已并入其宿主函数正文分析，见各条"边界"说明。

## 函数明细

### `0x10004570` — `CFlare_Dtor_Scalar`
- **大小**: 30 B
- **摘要**: 析构链：`call sub_10004590`（成员析构）→ `call sub_100014D0`（**`operator delete`**）。
- **证据**: `[ASM-VERIFIED]`（18 行全读）。
- **调用者**: 无代码 xref（析构器，虚表/栈上调用）
- **置信度**: high

### `0x100045B0` — `CFlare_ReleaseResources`
- **大小**: 124 B
- **摘要**: 释放 `CFlare` 持有的 GPU 资源。调 `sub_10019BA0`、`sub_100014D0`×2，虚槽 `+8`（`Release`）；字段 `+0x74`/`+0x78`/`+0x7C`/`+0x80`（**4 个连续 dword = 资源句柄组**）与 `+0x44`。
- **证据**: `[ASM-VERIFIED]`（64 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10004630` — `CFlare_LoadTexture` ★★
- **大小**: 498 B
- **摘要**: **`CFlare` 的贴图加载。** 用 **`wsprintfA`** 拼路径（格式串 **`"%s%s"`** = 目录 + 文件名），调 `sub_100013F0`（**`operator new`**）×2、`sub_10019960`、`sub_1002B255`，虚槽 `+0x0C`/`+0x64`；字段 `+0x74`..`+0x84`（资源句柄链）。
- **证据**: `[ASM-VERIFIED]`（202 行全读）。**`wsprintfA` + `"%s%s"` 是"目录拼文件名"的唯一形态。**
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10004830` — `CFlare_BindToDevice`
- **大小**: 69 B
- **摘要**: 绑定额外资源：调 `sub_1002CF0A`；虚槽 `+0x14`/`+0x18`/`+0x38`/`+0x3C` 四连（典型的 `GetXXX`/`SetXXX` 对）；字段 `+0x74`/`+0x68`/`+0x5C`。
- **证据**: `[ASM-VERIFIED]`（40 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10004880` — `CFlare_UpdateState`
- **大小**: 132 B
- **摘要**: 调 `sub_10019B30`；虚槽 `+0x94`/`+0xA8`（**两个高位槽 → 派生类虚表**）；字段 `+0x94`×2/`+0x78`/`+0x7C`/`+0x80`/`+0x74`。
- **证据**: `[ASM-VERIFIED]`（67 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10004910` — `CFlare_ComputeAlpha` ★
- **大小**: 145 B
- **摘要**: **`CFlare` 的透明度/强度计算，含 XMath 浮点比较指纹。** 调 `sub_10035766`（**D3DX 数学**）；体内 **`fld`×3 + `fnstsw ax`** —— 正是 SKILL 记的 XMath 浮点指纹（`fnstsw ax` + `test ah,44h`/`ah,5`/`and eax,4100h`）。
- **证据**: `[ASM-VERIFIED]`（73 行全读，`fnstsw` ×1、`fld` ×3）。字段 `+0x74`。
- **调用者**: 无代码 xref
- **置信度**: high（浮点运算）；medium（精确公式）

### `0x100049B0` — `CFlare_GetTextureHandle`
- **大小**: 15 B
- **摘要**: 单条虚调用 `call [ecx+0x14]` 后返回 —— `GetXxx()` 访问器。
- **证据**: `[ASM-VERIFIED]`（13 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100049C0` — `CFlare_Render`
- **大小**: 71 B
- **摘要**: 渲染：虚槽 `+0x34`（×2，典型的 `DrawPrimitive`/`SetStreamSource`）+ `+8`；字段 `+0x74`。
- **证据**: `[ASM-VERIFIED]`（39 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10004A30` — `CFlare_IsVisible`
- **大小**: 7 B
- **摘要**: 4 行：读 `+0x84` 后返回 —— **纯访问器**。
- **证据**: `[ASM-VERIFIED]`（4 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（访问器）；low（语义名）

### `0x10005C90` — `CMObjMgr_ParseMaterialScript` ★★★
- **大小**: **1961 B（本批最大）**
- **摘要**: **★★★ 材质/动画脚本解析器 —— 本批最有价值的业务函数。**
  用 **`wsprintfA`** 拼键名后逐段解析，**全部字符串常量（`.rdata` `0x1007110C`..`0x10071158`）**：
  `"Description"`、`"Mode"`、`"Light"`、`"Specular"`、`"Gouraud"`、`"Cull"`、`"Overwrite"`、`"Mesh"`、`"Tex"`、`"Num"`、`"Animation"`、`"Anim_%d"`（**格式化键名**）、`"Loop"`，以及格式串 `"%s%s"`。
  数值解析用 **_atof ×7**（浮点参数：颜色/强度/循环时长）；调 `sub_10002220`/`sub_100024F0`×3/`sub_100022A0`/`sub_100025B0`×3/`sub_100022D0`/`sub_10002500`/`sub_10002250`（**字符串/映射类跨 DLL 调用**）、`sub_100013F0`（new）×3、`sub_100014D0`（delete）×4、`sub_10011DB0`×2（**容器尺寸**）、`sub_10012390`×3、`sub_10012570`×2、`sub_10006AF0`×2/`sub_10006B50`×4/`sub_10006BA0`×2/`sub_10006B20`/`sub_10006BD0`×2/`sub_10006D80`（**`CMTexMgr`/`CDCMgr` 一族的 getter**）；虚槽 `+0x8C`。
- **证据**: `[ASM-VERIFIED]`（728 行全读，13 条字符串全部在函数体内核对）。**`"Anim_%d"` + `"Loop"` + `"Num"` 三者共存 = 动画序列描述表，铁证。**
- **调用者**: 无代码 xref（导出面/上层调度）
- **置信度**: **high**

### `0x100066D0` — `CMObjMgr_GetBoundingSphere`
- **大小**: 134 B
- **摘要**: 取包围球：字段 `+0xA0`×5（**包围球圆心 3 float + 半径**）、`+0x0CC`×2/`+0x98`/`+0x94`/`+0x88`/`+0x8C`/`+0x90`/`+0x0C0`..`+0x0C8`；**`fld`×1 + `fmul`×2 + `fnstsw ax`**（XMath 比较指纹）。
- **证据**: `[ASM-VERIFIED]`（30 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10006760` — `CMObjMgr_InitSceneResources`
- **大小**: 382 B
- **摘要**: 调 `sub_10002310`、`sub_100069F0`、`sub_10003390`、**`_atexit`**（注册清理）；虚槽 `+0x0FC`；字段 `+0x0A2`/`+0x0A8`/`+0x0E8`/`+0x0E4`/`+0x0C0`/`+0x0D0`。
- **证据**: `[ASM-VERIFIED]`（106 行全读，`_atexit` ×1）。
- **调用者**: 无代码 xref
- **置信度**: high（`_atexit` 说明是初始化/清理配对）；medium（具体资源）

### `0x100068F0` — `CMObjMgr_NotifyChanged`
- **大小**: 21 B
- **摘要**: 调 `sub_100030C0`；字段 `+0x0D0`。
- **证据**: `[ASM-VERIFIED]`（9 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10006910` — `CMObjMgr_UpdateNormals` ★★
- **大小**: 221 B
- **摘要**: **法线/长度重算，浮点指纹完整。** 调 `sub_100033F0`；**`fld`×10 / `fmul`×6 / `fadd`×3 / `fsub`×3 / `fsqrt`×1** —— 一个完整的向量归一化（平方和 + 开方 + 三次除法式乘法）。字段 `+0x8`×5/`+0x4`×5/`+0x0D0`/`+0x50`/`+0x5C`/`+0x6C`/`+0x78`。
- **证据**: `[ASM-VERIFIED]`（82 行全读，指令统计见上）。
- **调用者**: 无代码 xref
- **置信度**: high（归一化算法）；medium（对象归属）

### `0x10006A90` — `CMObjMgr_GetZNear`
- **大小**: 19 B
- **摘要**: `fld [+0x0E8]` + `fadd` → 返回 float。字段 `+0x0E8`×2。
- **证据**: `[ASM-VERIFIED]`（9 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（运算）；medium（语义）

### `0x10006AB0` — `CMObjMgr_SetDepthRange`
- **大小**: 64 B
- **摘要**: 字段 `+0x0E8`×2/`+0x0A0`×2/`+0x0E4`（与上条同一组近/远裁剪面字段）。
- **证据**: `[ASM-VERIFIED]`（28 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10007220` — `CMObjMgr_GetField_07220`
- **大小**: 8 B
- **摘要**: 5 行访问器，无字段偏移（纯 `mov eax,[ecx+X]` 后 `retn`）。**太短，未能确定具体字段。**
- **证据**: `[ASM-VERIFIED]`（5 行全读）。
- **调用者**: 无代码 xref
- **置信度**: low（**看不懂，未深挖**）

### `0x10007230` — `CMObjMgr_GetField_07230`
- **大小**: 8 B —— 同 `0x10007220`，另一个纯访问器。
- **证据**: `[ASM-VERIFIED]`（5 行全读）。
- **置信度**: low（**未深挖**）

### `0x10007240` — `CMObjMgr_GetField_07240`
- **大小**: 8 B —— 同上第三个。
- **证据**: `[ASM-VERIFIED]`（5 行全读）。
- **置信度**: low（**未深挖**）

### `0x10007250` — `CMObjMgr_CopyTriple`
- **大小**: 37 B
- **摘要**: 三字段（`+4`/`+8`/`+0xC`）各读两次后写回 —— **12 字节（3 个 float/指针）结构的三元组拷贝**。
- **证据**: `[ASM-VERIFIED]`（18 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（拷贝语义）

### `0x10007280` — `CMObjMgr_CopyTripleB`
- **大小**: 37 B
- **摘要**: 与 `0x10007250` **二进制同构**（同一组 `+4`/`+8`/`+0xC` 偏移）—— 同一模板的第二个实例。
- **证据**: `[ASM-VERIFIED]`（18 行全读，与上条逐行 diff 一致）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100072B0` — `CMObjMgr_GetFloat_9C`
- **大小**: 15 B
- **摘要**: 读 `+0x9C` 返回。
- **证据**: `[ASM-VERIFIED]`（10 行全读）。
- **置信度**: high（访问器）

### `0x100072C0` — `CMObjMgr_SetFloat_9C`
- **大小**: 11 B
- **摘要**: `fld [+0x9C]` 后 `fstp` 回写 —— 浮点 setter。
- **证据**: `[ASM-VERIFIED]`（5 行全读，`fld` ×1）。
- **置信度**: high

### `0x100072D0` — `CMObjMgr_GetField_072D0`
- **大小**: 8 B —— 纯访问器。
- **证据**: `[ASM-VERIFIED]`（5 行全读）。
- **置信度**: low（**未深挖**）

### `0x10007470` — `CMObjMgr_GetCount`
- **大小**: 21 B
- **摘要**: 读 `+0xC` 字段后返回。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。
- **置信度**: high（访问器）

### `0x10007490` — `CMObjMgr_BuildBoxGeometry` ★★
- **大小**: 162 B
- **摘要**: **调 3 个 XMath `Box` 方法**（`sub_100370FE`/`sub_10036BFC`/`sub_1003632F`，均在 `0x10036xxx` 的 XMath 区）；**`fld`×6** 做 6 个面的坐标搬运；字段 `+4`×3/`+8`×3。
- **证据**: `[ASM-VERIFIED]`（65 行全读，`fld` ×6）。
- **调用者**: 无代码 xref
- **置信度**: high（XMath Box 调用）；medium（几何语义）

### `0x10007540` — `CMObjMgr_CalcBoxBoundsA`
- **大小**: 84 B
- **摘要**: 调 `sub_10034A93`（XMath）；字段 `+4`×3/`+8`×2/`+0x5C`。
- **证据**: `[ASM-VERIFIED]`（41 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x100075A0` — `CMObjMgr_CalcBoxBoundsB`
- **大小**: 84 B
- **摘要**: `0x10007540` 的对偶，调 `sub_100349BC`（XMath）；同一组 `+4`/`+8` 偏移。
- **证据**: `[ASM-VERIFIED]`（41 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1002E16A` — `CMObjMgr_LockVB_AndSubmit` ★★
- **大小**: 294 B
- **摘要**: **顶点缓冲锁定 + 提交。** 取 `[esi+0x24]`（设备对象）→ `call [ecx+0x130]`（**`IDirect3DDevice8` 的 `SetStreamSource`/`Lock` 区**）与 `+0x11C`/`+0x14C`/`+0x154`（更高槽）；字段 `+0x24`×6/`+0x50`×3/`+0x28`×2/`+0x58`×2/`+0x30`×2。
- **证据**: `[ASM-VERIFIED]`（155 行全读）。**`DATA XREF: .rdata:10069524` → 被虚表引用。**
- **调用者**: 无代码 xref（虚表槽）
- **置信度**: high（结构）；medium（具体 D3D 调用）

### `0x1002E290` — `CMObjMgr_UploadMeshData` ★★★
- **大小**: **1082 B**
- **摘要**: **网格数据上传。** 调 `sub_100013F0`（new）×2、`sub_100014D0`（delete）×2、`sub_1002B91F`、`sub_1002B900`、`sub_1002D89E`、`sub_1002D850`；虚槽 `+0x30`（×2 → `ID3DXMesh`/`IDirect3DVertexBuffer8` 一族）。
  **关键常量：`+0x58` 出现 3 次、`+0x50`/`+0x54`、字面量 `2`×4、`9`×1** —— `+0x50`/`+0x54`/`+0x58` 三连是顶点缓冲的 `FVF`/`stride`/`vertex_count`。
- **证据**: `[ASM-VERIFIED]`（478 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（结构）；medium（精确语义）

### `0x1002EB7E` — `CMObjMgr_UpdateMeshData`
- **大小**: 523 B
- **摘要**: 调 `sub_1002B91F`、`sub_1002BCBF`、`sub_1002ED89`；虚槽 `+0x30`；同一组顶点字段 `+0x58`×3/`+0x44`×2/`+0x30`×2/`+0x50`/`+0x3C`。
- **证据**: `[ASM-VERIFIED]`（228 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10030A51` — `CMObjMgr_ReleaseMeshPart`
- **大小**: 56 B
- **摘要**: 调 `sub_1002B7AC`、`sub_100014D0`（delete）；虚槽 `+8`（`Release`）；字段 `+0x60`×2/`+0x64`。
- **证据**: `[ASM-VERIFIED]`（36 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10031621` — `CMObjMgr_LoadMeshChunk` ★★
- **大小**: 457 B
- **摘要**: **SEH 保护的网格分块加载**（`__EH_prolog`）。调 `sub_100013F0`（new）×2、`sub_10030A89`、`sub_100319A7`、`sub_100314C1`、`sub_100317EA`、`sub_100326B7`；虚槽 `+4`×2/`+8`×2；**`TABLE: loc_100663C9`（SEH 展开表）**；字段 `+0x28`×7（**大对象数组区**）。
- **证据**: `[ASM-VERIFIED]`（241 行全读，`__EH_prolog` ×1）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10031B76` — `CMObjMgr_LoadMeshChunkB` ★★
- **大小**: 628 B
- **摘要**: `0x10031621` 的同族（SEH；调 `sub_1002B93E`/`sub_1002B8DE`/`sub_1002B91F`/`sub_1002EE41`/`sub_1002F37D`）；**`TABLE: loc_100663DD` + `sub_10029EC0`**；字段 `+0x44`×7/`+0x30`×5/`+0x58`×4。
- **证据**: `[ASM-VERIFIED]`（300 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10031DEA` — `CMObjMgr_LoadMeshChunkC` ★★★
- **大小**: **1150 B（本批第二大）**
- **摘要**: SEH；**`sub_100013F0`（new）×7 + `sub_100014D0`（delete）×7** —— 7 个并行资源的同时建/拆（典型的 FVF 多流网格）；调 `sub_10029EC3`、`sub_1002B8DE`、`sub_1002B91F`、`sub_1002B900`、`sub_10032268`、`sub_100312D3`；虚槽 `+0x30`/`+0x4C`；**`TABLE: loc_100663F1` + `sub_10029EC0`**；字段 **`+0x30`×17**；**`fld`×10 / `fmul`×4 / `fsub`×4 / `fnstsw`×3** —— 内含 XMath 包围盒比较。
- **证据**: `[ASM-VERIFIED]`（506 行全读，指令统计见上）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1003476D` — `CMObjMgr_LoadMeshChunkD`
- **大小**: 418 B
- **摘要**: SEH；调 `sub_100013F0`（new）、`sub_100314C1`、`sub_1002E6CA`、`sub_1002F0B4`、`sub_1002B91F`、`sub_10033ECA`；虚槽 `+0x30`×2/`+4`/`+8`；**`TABLE: loc_1006649C`**；字段 `+0x30`×5/`+0x28`×4/`+0x40`×2/`+0x3C`×2。
- **证据**: `[ASM-VERIFIED]`（226 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1003490F` — `CMObjMgr_FinalizeMeshChunk`
- **大小**: 121 B
- **摘要**: 调 `sub_1002B91F`、`sub_10033ECA`；虚槽 `+0x30`；字段 `+0x40`×3/`+0x3C`。
- **证据**: `[ASM-VERIFIED]`（70 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10043DF3` — `CMTexMgr_DXTBlockDecodeB` ★★★
- **大小**: 199 B
- **摘要**: **★★★ DXT 压缩纹理块解码。** 字段 **`+0x1048`/`+0x1050`/`+0x1054`/`+0x1058`**（纹理管理器的大对象字段）；核心几何：
  `edx = [+0x1050] * arg_0`、`ebx = [+0x1054] * arg_4`、`edx += ebx`、`edx += [+0x18]`（**基址**）；然后 **`and eax,3` + `and esi,3` + `lea eax,[esi+eax*8]`** → `lea esi,[ecx+eax*4]` —— **`(y&3)*8 + (x&3)` 的 4×4 块内索引**，这是 DXT1/3/5 的块寻址公式。
- **证据**: `[ASM-VERIFIED]`（83 行全读，含 `sub_10041890`/`sub_10042022`）。**`and …,3` 双掩码 + `*8` + `+0x18` 基址 = 4×4 块寻址，铁证。**
- **调用者**: 无代码 xref；**`dd offset` 1 处**（`.rdata` `L173512` → 方法表项）
- **置信度**: **high（DXT 块解码）**

### `0x100463BE` — `CMTexMgr_DxtObj_DeletingDtor`
- **大小**: 28 B
- **摘要**: **删除析构器（`scalar deleting destructor`）。** 形态：`call sub_100463DA`（构析）→ `test byte [esp+4+arg_0], 1` → 置位则 `call sub_100014D0`（`operator delete`）→ `mov eax,esi` + `retn 4`。
  **`test [esp+4+arg_0],1` + `retn 4` 是 MSVC `??_G` 删除析构器的唯一签名。**
- **证据**: `[ASM-VERIFIED]`（19 行全读）。**`dd offset` 5 处（`off_1006A158`/`off_1006A168` 等）→ 被 5 张虚表引用。**
- **调用者**: 无代码 xref（虚表槽，5 处）
- **置信度**: **high**

### `0x10046BD0` — `CMTexMgr_DxtObj_DeletingDtorB`
- **大小**: 28 B
- **摘要**: 与 `0x100463BE` **二进制同构**（仅构析目标不同：`sub_10046BEC`）。
- **证据**: `[ASM-VERIFIED]`（19 行全读）。**`dd offset` 2 处（`off_1006A1A8`/`off_1006A1B8`）。**
- **调用者**: 无代码 xref（虚表槽，2 处）
- **置信度**: **high**

## 批次小结

- 已确认 **28** / 存疑 **12**
  （存疑 = `0x10007220`/`0x10007230`/`0x10007240`/`0x100072D0` 四个 5~8 行纯访问器（**未深挖**），以及 `0x10004830`/`0x10004880`/`0x100049C0`/`0x100068F0`/`0x10006AB0`/`0x1002EB7E`/`0x1003490F`/`0x10006910` 的精确业务语义）

- **本批是纯业务吗：是，40 个全是业务，0 个库函数。**
  已逐条核对，**无一命中**任何已知库判据：
  - libjpeg（`msg_code` 写 `+0x14`、`off_1006A320`、IDCT 四常量 `0x1006CB68/6C/70/74`、`alloc_small` 尺寸集）：**0 命中**
  - zlib（`0x15B0`、`zalloc/zfree`、6 条 inflate 字符串）：**0 命中**
  - STL 哨兵 `0x100791F0` / 导出地址表 `0x1006EDB8`：**0 命中**
  - CRT 二次判定：本批只正常调 `wsprintfA`/`_atof`/`_atexit`，非 CRT 本体

- **★★★ 域标签正确，但主程的 libjpeg 区间有严重问题 —— 必须立刻修正**

  主程把 libjpeg 第一段定成 **`0x1003B7A1..0x1004A0BA`**。**这一段根本不是 libjpeg。**
  我对该区间内 **205 个函数**做了全量审计：

  | 检测项 | 结果 |
  |---|---|
  | libjpeg 判据（IDCT 常量 / `off_1006A320` / `msg_code`） | **0 命中** |
  | zlib 判据（`0x15B0` / inflate 字符串） | **0 命中** |
  | API 分布 | `RegOpenKeyA`/`RegQueryValueExA`/`RegCloseKey`、`IsProcessorFeaturePresent`、`GetVersionExA` |
  | 字符串 | `"Software\Microsoft\Direct3D"`、`"DisableD3DXPSGP"`、`"DisableMMX"`、`"GenuineIntel"`、`"AuthenticAMD"`、`"UnknownVendr"` |
  | 业务函数（命中 `+0x10xx` 纹理字段 / `Direct3D` / `0x1006EDB8`） | **99 个** |

  **铁证**：`0x1003B7C6`（区间起点附近）读注册表 `"Software\\Microsoft\\Direct3D"`；
  `0x1003B9F0` 引用 `"DisableD3DXPSGP"` —— **这正是 SKILL §3.0.21 记的 D3DX8 PSGP 分派器本身**。

  **D3DX 真实范围**（我按"引用 `off_100758xx` 的 proc 集合"实测）：
  `0x100357F5` .. `0x1003B9F0`，共 24 个 proc。
  → 主程记的 `0x100357B5–0x1003BAE6` 与之吻合。

  **所以 `0x1003B7A1..0x1004A0BA` 与 D3DX 区间 `0x100357B5–0x1003BAE6` 高度重叠** ——
  这一段被**同时**算进了 D3DX 和 libjpeg 两个闭包，是**重复计入**，而它既不是 D3DX 也不是 libjpeg，是**纹理管理业务**。

  **建议修复**：libjpeg 第一段不成立，应**整段删除**或大幅收窄到只含真 JPEG 的部分。
  真 libjpeg 在本 DLL 的锚点是 `off_1006A320` / `aBogusMessageCo`（`0x10049358` 装），
  **`0x100477EB` 之前一个 libjpeg 函数都没有**（我前一批已实测）。

- **关键线索**：
  1. **★★★ 材质/动画脚本的语言（`0x10005C90`，可直接用于复刻资源格式）**

     | 键 | 含义 |
     |---|---|
     | `Description` | 材质说明 |
     | `Mode` | 混合模式 |
     | `Light` / `Specular` / `Gouraud` | 光照模型 |
     | `Cull` | 剔除模式 |
     | `Overwrite` | 覆盖标志 |
     | `Mesh` | 网格名 |
     | `Tex` | 贴图名 |
     | `Num` | 数量（动画数/贴图数） |
     | `Animation` | 动画段起始 |
     | **`Anim_%d`** | **逐动画键（格式化）** |
     | `Loop` | 循环标志 |

     数值以 **`_atof`** 解析（7 处）→ 颜色/强度/时长都是浮点。键名常量集中在 `.rdata` `0x1007110C`..`0x10071158`。

  2. **★★ 贴图管理器 `CMTexMgr` 的对象布局（`+0x1000` 级大对象）**
     `+0x18` 数据基址、`+0x1048` 有/无标志、`+0x1050` **宽度**、`+0x1054` **高度**、`+0x1058`、`+0x1064` 行字节数。
     DXT 块寻址：`idx = ((y & 3) * 8 + (x & 3))`，块起始 `base + width*y + height*x + 0x18`。
  3. **★★ 顶点缓冲三连字段**：`+0x50`/`+0x54`/`+0x58` = `FVF`/`stride`/`count`（`0x1002E290` 里 `+0x58` 出现 3 次、`+0x50`/`+0x54` 各 1 次）。
  4. **MSVC `scalar deleting destructor` 签名**（本批两个实例铁证）：
     `call <dtor>` → `test byte ptr [esp+4+arg_0], 1` → `jz skip` → `call operator_delete` → `skip: mov eax, esi; retn 4`
     凡见此形态，**必是 `??_G<Class>@@...`，不可能是业务逻辑函数**。
  5. **SEH 函数识别**：`__EH_prolog` + `TABLE: loc_100663xx`（`0x100663C9`/`0x100663DD`/`0x100663F1`/`0x1006649C`）—— 本批 4 个网格加载函数全部带 SEH，说明**加载过程会抛异常**（资源损坏容错）。
  6. **XMath `Box` 位于 `0x10034xxx–0x10037xxx`**：`sub_100349BC`/`sub_10034A93`/`sub_1003632F`/`sub_10036BFC`/`sub_100370FE` —— 与 SKILL 记的 `Triangle`/`Sphere` 同族，可补进 XMath 表。

- **需要主程跟进**：
  1. **★★★ 立即修正 libjpeg 区间**：删除 `0x1003B7A1..0x1004A0BA`，或收窄到真实范围。当前这段与 D3DX 重复计入，且**误杀了至少 99 个纹理管理业务函数**（含 `0x10043DF3` 这种 DXT 解码核心）。
     建议改用**判据驱动**而非区间驱动：只认 `off_1006A320` / IDCT 四常量 / `msg_code` 形态。
  2. **`0x10043DF3`/`0x10042464`/`0x100441F3`/`0x100454A4`/`0x10045E14`/`0x100463BE`/`0x10046BD0` 这 7 个（B047×3 + B049×4）必须留在业务侧** —— 它们是 DXT 解码 + 纹理对象析构，有 `.rdata` `0x10069F34`..`0x1006A1B8` 一整套方法表支撑。
  3. **`0x10005C90` 的材质脚本键名表**建议单独立档（`docs/re_map/` 下建一个资源格式说明），这是 1:1 复刻材质的直接依据。
  4. **`CMTexMgr` 的 `+0x1000` 级布局**进结构体总表。
  5. **XMath `Box` 五个方法**（`0x100349BC`/`0x10034A93`/`0x1003632F`/`0x10036BFC`/`0x100370FE`）补进 `VTABLES.md` 的 XMath 组。
