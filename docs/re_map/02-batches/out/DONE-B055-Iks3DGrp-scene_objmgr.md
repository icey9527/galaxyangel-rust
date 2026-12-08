# B055 · Iks3DGrp · 场景对象管理 (CMObjMgr/CDebris/CEffect/CFlare/CMScene) (content_key=18a84f08efa0)

- 批次 ID: B055
- content_key: 18a84f08efa0
- 模块: Iks3DGrp
- 功能域: scene / objmgr（**队列原标 `audio`，实测判定为场景与 3D 对象管理，见小结**）
- 处理函数数: 37
- 已确认: 35 / 存疑: 2
- 完成时间: 2026-12-08T06:40:00+09:00
- 执行者: w3-3d

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**无 `Iks3DGrp.c` 伪 C，本批纯汇编取证**）。
> imagebase = 0x10000000。函数边界取自 `.asm` 的 `<name> proc near` / `<name> endp`（1495 条 proc，
> 其中 1372 条名字自带地址）；本批 37 个 EA **全部**在 `.asm` 中找到对应 `proc near`，边界问题=无。
> 所有条目均逐条读过机器码，故一律标 `[ASM-VERIFIED]`。

## 函数明细

### `0x10008000` — `CMObjMgr_Release`
- **大小**: 256 B（`proc` 至 `endp` 完整读完）
- **摘要**: `CMObjMgr` 析构/释放主流程：遍历对象链表对每个节点先 `call [vtbl+4]` 再 `push 1; call [vtbl+0]`（释放+引用计数），逐个摘链并 `sub_100014D0`（free）；再对 3 个嵌入的变长数组（`+0x10`、`+0x10+0x10`、`+0x10+0x24`）做 `memmove(dst=begin,src,end)` 式收缩并把 end 指针回写；若 `this->[0]`（device 指针）非空则 `call [vtbl+8]`（Release）并清 0；最后 `sub_100197B0(this->[8])`、`sub_100028F0(this->[4])`。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。xref `CMObjMgr::~CMObjMgr(void)+6↑p`，且处于 `.rdata:off_1006EDB8` 表内。
- **调用者**: `0x10007F10`（`CMObjMgr::~CMObjMgr`）
- **置信度**: high

### `0x10008BC0` — `CMObjMgr_SetBaseState`
- **大小**: 14 B
- **摘要**: `sub_100076E0(this->[0])` 后返回 0。`this->[0]` 是 `IDirect3DDevice8*`，即"恢复设备基准渲染状态"（SetBaseState）的薄封装。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[ecx]; push eax; call sub_100076E0; xor eax,eax; retn`）。
- **调用者**: `CMScene::Render(void)+B↑p`（0x1001D570 附近）
- **置信度**: high

### `0x10008E40` — `CMObjMgr_SetWorldMatrix`
- **大小**: 86 B
- **摘要**: 句柄解析后转调。句柄编码为 `低16位=索引 / 高16位=世代`：`idx = h & 0xFFFF`，校验 `idx < (arr_end-arr_begin)/4`（`sar 2`），再比对 `gen_tbl[idx] == h>>16`，通过则 `model = arr_begin[idx]`，最后 `model->vtbl[+0x14](&matrix)`。任一校验失败返回 `-1`，成功返回 0。
- **证据**: `[ASM-VERIFIED]`。`retn 8`，实参 `(Handle, const Matrix&)`。
- **调用者**: `0x10017050`（`CEffect::SetWorldMatrix`）、`0x10018550`（`CFlare::Update`）
- **置信度**: medium（**语义确证**；`vtbl+0x14` 落在被管理模型对象的虚表上，该表未以 `off_` 符号出现，槽名未能定位）

### `0x10008EA0` — `CMObjMgr_SetWorldTransform`
- **大小**: 96 B
- **摘要**: 同上句柄解析，通过后 `model->vtbl[+0x18](&pos, &rot, &scale)`（三个 `Vector3` 逐次 push，`retn 10h`）。失败返回 -1。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（仅 `.rdata:off_1006EDB8` 表内引用，属导出 API 面）
- **置信度**: medium（虚槽 `+0x18` 未定位）

### `0x100090E0` — `CMObjMgr_SetFrameLocalMatrix`
- **大小**: 91 B
- **摘要**: 句柄校验同前，通过后 `model->vtbl[+0x2C](frameIndex, &matrix)`。**失败路径返回全局 `dword_10071108`**（其初值 `dd 0FFFFFFFFh`，是"最后错误码/无效句柄"哨兵），与其他 setter 的 `or eax,-1` 一致但走全局。
- **证据**: `[ASM-VERIFIED]`（含 `dword_10071108` 的 `mov eax, ds:`）。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium

### `0x10009140` — `CMObjMgr_ResetFrameLocalMatrix`
- **大小**: 71 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x30]()`（无参）复位该帧的局部矩阵。**无返回值**（`void`，`retn 4`，失败直接跳过）。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium

### `0x10009190` — `CMObjMgr_SetLight`
- **大小**: 96 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x34](lightIndex, const _D3DLIGHT8*, enable)`，`retn 10h`。参数 3 是原始 D3D 光照结构指针，说明本模块直接以 `D3DLIGHT8` 对外。
- **证据**: `[ASM-VERIFIED]`（形参名 `_D3DLIGHT8` 由 IDA 从 PDB 恢复）。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium

### `0x10009250` — `CMObjMgr_SetEffect`
- **大小**: 91 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x3C](ModelEffectType, float)`。`ModelEffectType` 是模块自有枚举（失焦/半透/描边一类）。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `0x10016900`（`CEffect::Update`）、`0x10016D90`（`CEffect::Create`）
- **置信度**: medium

### `0x100092B0` — `CMObjMgr_SetColor`
- **大小**: 86 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x48](XMath::Color&)`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `0x10016900`（`CEffect::Update`）
- **置信度**: medium

### `0x10009370` — `CMObjMgr_SetTimeScale`
- **大小**: 91 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x60](animIndex, float scale)`——按动画通道设时间缩放。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium

### `0x100093D0` — `CMObjMgr_SetAnimation`
- **大小**: 96 B
- **摘要**: 句柄校验通过后 `model->vtbl[+0x64](animIndex, ModelAnimation, float)`，`retn 10h`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `0x10016900`（`CEffect::Update`）
- **置信度**: medium

### `0x10009810` — `CMObjMgr_SetForce16BitColor`
- **大小**: 13 B
- **摘要**: 纯存取器：`this->[8]->[0x48] = arg`。即把"强制 16bit 色彩"开关写进某个内部渲染配置块（`[8]` 为配置/状态对象，偏移 `0x48`）。无返回值。
- **证据**: `[ASM-VERIFIED]`（`mov eax,[ecx+8]; mov ecx,[esp+4]; mov [eax+48h],ecx; retn 4`）。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x10015280` — `CDebris_Release`
- **大小**: 69 B
- **摘要**: 释放碎片对象持有的两块内存：`this->[4]`（`sub_100014D0` 后置 0）；`this->[0xC]`：先 free 其 `+4` 子指针，再把 `+4/+8/+0xC` 清零，然后 free 自身，`this->[0xC]=0`。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（仅 `.rdata:off_1006EDB8`）
- **置信度**: high

### `0x100152D0` — `CDebris_Reset`
- **大小**: 584 B（栈帧 `sub esp,164h`）
- **摘要**: 碎片（爆散粒子）重置/初始化。① `scene = this->[0]`；`this->[0]->[0xC]`（ObjMgr）→ `[0]`（device）调 `vtbl+0xA4` 取当前渲染状态到 `var_118`；② 两次 `CMScene::GetProjection()`/`CMScene::GetView()` 各拷 16 dword（`rep movsd`）到本地矩阵，再 `sub_1003683B(proj, view, &out)`（D3DX 转调，见小结）合成视图投影；③ 零初始化累加向量 `var_13C/138/134`；④ 若 `this->[0x10]`（粒子数）>0，循环 `n` 次：4 次 `rand()` 拼出两个 `[0,1)` 随机数（乘 `flt_100674D4 = 0.000030518509`＝1/32767，再乘 `flt_100674D0 = 3.1415927`＝π，得 `[0,π)` 角度），`sub_100370FE(&dir, angleX, angleY, 0.0f)`（D3DX 转调）生成方向向量；`rand()*scale*this->[0x14] + scene->[0x20]`（`CMScene::GetNearClip` 的字段，近裁剪面）作初速；`sub_10035D36(&p0,&p1)` 求中点、`sub_10035DC0(projview, &v, ...)` 变换到屏幕空间；把累计偏移加进去；把 5 个 dword（20 字节）`rep movsd` 写入 `this->[0xC]->[4] + i*0x14`。恒返回 0。
- **证据**: `[ASM-VERIFIED]`（完整读完 230 行）。常量 `flt_100674D4=0.000030518509`、`flt_100674D0=3.1415927` 在 `.asm` 数据段可查（0x100674D0/D4）。
- **调用者**: `CDebris::Update(float)+11E↑p`（0x10015520）
- **置信度**: medium（逻辑确证；`this->[0xC]->[4]` 元素布局按 **0x14 步长、5 个 dword** 实测，但各字段语义为按浮点用途推断）

### `0x10016270` — `CEffect_SetBasePath`
- **大小**: 83 B
- **摘要**: 效果资源基路径设置。`lstrcpyA(this+0x10, src)` 后 `lstrlenA`，**从串尾向前用 `CharPrevExA` 反向扫描**，遇到 `\`（0x5C）或 `+`（0x2B）就停；停在分隔符上则写 `[eax+1]=0`（保留分隔符），扫到串首则写 `[eax]=0`（整段清空）。即"把路径剥到最后一个分隔符之前"。返回 void。
- **证据**: `[ASM-VERIFIED]`（含 `ds:lstrcpyA` / `ds:lstrlenA` / `ds:CharPrevExA` 三个导入调用）。
- **调用者**: 无代码 xref（`.rdata:off_1006EDB8` 导出面）
- **置信度**: high

### `0x10016730` — `CEffect_Release`
- **大小**: 461 B
- **摘要**: 效果对象全量释放，三段：① 遍历 `this->[0xC]` 的有序链表（`[+4]` 为哨兵头），每个节点用 `this->[8]`（ObjMgr 句柄表）做句柄解析（`sar 4`，**元素步长 0x10**，与 CMObjMgr 的 `sar 2` 不同 → 这是另一张表），对每个子项 `+0x1C` 数组内每 0x1C 字节取 `+0x18` 处句柄调 `CMObjMgr::CloseMObj`；随后 free 该节点的 `+0xC` 数组并置 0；② `sub_10019380(&node, node->[4], node->[4]->[0])` 拆链；③ 遍历 `this->[4]` 链表，对每节点 `+0x1C` 数组（步长 0x1C）取 `+0x18` 句柄再次 `CloseMObj`、free、`sub_100172F0` 迭代器推进、`sub_10017340` 解链；④ 处理 `this->[4]->[0xC]` 的树/链结构，逐节点 `sub_10017750(node->[8])` + free，最后把哨兵自指复位。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: `CEffect::~CEffect(void)+6↑p`（0x100160E0）、`0x100162D0`（`CEffect::Init` 开头）
- **置信度**: high

### `0x10017050` — `CEffect_SetWorldMatrix`
- **大小**: 131 B
- **摘要**: 效果句柄解析（表步长 `sar 4`、元素 0x10 字节）→ 得到 effect 节点 `edi`。失败返回 `0x80070006`（`E_HANDLE`）。成功则按 `edi->[4]` 的子对象计数循环，每次从 `edi->[0xC] + i*0x1C + 0x18` 取模型句柄，调 `CMObjMgr::SetWorldMatrix` 批量施加同一矩阵。
- **证据**: `[ASM-VERIFIED]`。`mov eax, 80070006h` 在两条失败路径出现。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x100170E0` — `CEffect_SetAlpha`
- **大小**: 83 B
- **摘要**: 效果句柄解析（步长 `sar 4`），失败返回 `0x80070006`；成功直接 `effect_node->[8] = alpha(float)`。比 `SetWorldMatrix` 轻得多——只写一个字段，不广播到子模型。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x10018400` — `CFlare_Release`
- **大小**: 129 B
- **摘要**: 光斑释放：先 `CMObjMgr::CloseMObj(this->[4], this->[0x10]->[0])`（句柄取自 `[0x10]` 指针的第一个 dword）；再对 `this->[8]` 与 `this->[0xC]` 两个有序链表各做一遍"摘链 + free + `[+8]` 计数减 1"。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x10018530` — `CFlare_SetPos`
- **大小**: 28 B
- **摘要**: 极简 setter：`v = this->[0x14]`（`Vector3*`）；`v->x/y/z = arg`（`retn 0Ch`，按值传 3 个 float）。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x1001CE80` — `CMScene_SetProjection`
- **大小**: 82 B
- **摘要**: 透视投影设置。先把 4 个参数分别存进 `this+0x28`(near)、`+0x2C`(far)、`+0x20`(?)、`+0x24`(?)——注意 `+0x20/+0x24` 与 `CMScene::GetNearClip/GetFarClip` 读取的偏移一致，故 `+0x20=nearClip`、`+0x24=farClip`，而 `+0x28/+0x2C` 存的是本次入参（按 `MMMM` 签名 = fov/aspect/near/far 的另一种排列）；随后 `sub_10037222(this+0x14 /*投影矩阵*/, fov, aspect, near, far)` 构造矩阵，再 `sub_1001C720(this+0x10, ...)` 同步给渲染侧。恒返回 0。
- **证据**: `[ASM-VERIFIED]`（`GetNearClip`=`fld [ecx+20h]`、`GetFarClip`=`fld [ecx+24h]` 已交叉核对；`GetProjection`=`mov eax,[ecx+14h]`）。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x1001CEE0` — `CMScene_SetView`
- **大小**: 25 B
- **摘要**: `rep movsd` 16 个 dword（64 字节 4x4 矩阵）从 `arg` 拷到 `this->[0x18]`（与 `CMScene::GetView` 返回 `[ecx+18h]` 一致）。恒返回 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: high

### `0x1001D6A0` — `CMScene_SetFogParam`
- **大小**: 138 B
- **摘要**: 雾参数设置。先用 `sub_1001E460(&node, &handleKey)` 在 `this->[8]` 容器里查句柄 `arg_0` 对应节点；`arg_4` 存进 `node+0x14`；`arg_8/arg_C/arg_10` 三个 `float*` **非空才解引用**并按序写入 `node+0x18/+0x1C/+0x20`（即"只更新显式给出的分量"，允许传 NULL 跳过）。查不到返回 `-1`，否则 0。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium（字段语义按"雾起始/结束/密度/颜色"推断，未深挖）

### `0x10008150` — `CMObjMgr_CloseMObj`
- **大小**: 197 B（`retn 4`，形参 `Handle<tagModel>`）
- **摘要**: 关闭并回收一个模型对象。句柄校验（`h&0xFFFF` 索引 < `(end-begin)/4`，`gen_tbl[idx]==h>>16`）失败返回 -1。通过后：`model = begin[idx]`；`model->vtbl[+4]`（`Release`）；若 `model` 非空再 `push 1; model->vtbl[0]`（引用计数 -1）；把 `gen_tbl[idx]` 写 0（世代失效）；调 `sub_10009890(&pool, 1, pool->[+0x28], idx)` 从空闲池回收索引；最后在 `this->[0xC]` 链表里按 `node+8 == model` 查找并摘链、free、计数 -1。返回 0。
- **证据**: `[ASM-VERIFIED]`（完整读完）。虚表槽 `off_1006EDB8[0x50]`。
- **调用者**: `0x10016730`(`CEffect::Release`)、`0x10016900`、`0x10017140`、`0x10017E60`、`0x10018400`(`CFlare::Release`)
- **置信度**: high

### `0x10009660` — `CMObjMgr_IntersectBox`
- **大小**: 86 B
- **摘要**: 句柄解析（同 `sar 2` 表）通过后 `model->vtbl[+0x80](const XMath::Line&)`，**返回值直接透传**（不做真假归一化）。失败返回 0。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_1006EDB8[0x120]`。
- **调用者**: `CFlare::Update(float)+430↑p`（0x10018550）
- **置信度**: medium（包裹逻辑确证；`+0x80` 槽实为"与包围盒求交"，槽名未定位）

### `0x100096C0` — `CMObjMgr_IntersectSphere`
- **大小**: 86 B
- **摘要**: 同上，转调 `model->vtbl[+0x84](const XMath::Line&)`，返回值透传。失败返回 0。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_1006EDB8[0x128]`。
- **调用者**: 无代码 xref（导出面）
- **置信度**: medium

### `0x10009720` — `CMObjMgr_IntersectDetail`
- **大小**: 111 B
- **摘要**: 7 参数（`Handle, int level, const Line&, ulong* outFlag, float* outA, float* outB, float* outC`）全部原样 push 后转调 `model->vtbl[+0x88]`，返回值透传。失败返回 0。
- **证据**: `[ASM-VERIFIED]`（`retn 1Ch` 与 7 个参数一致）。虚表槽 `off_1006EDB8[0x124]`。
- **调用者**: `CFlare::Update(float)+48D↑p`（0x10018550）
- **置信度**: medium

### `0x10012D50` — `XMath_RangedSegment_GetIntersect`
- **大小**: 680 B（栈 `sub esp,90h`）
- **摘要**: 有界线段与线段求交。`this` = RangedSegment `{p0@+4, p1@+0x10, len@+0x1C}`；先算出 `len²` 存 `var_90`。① 用 `sub_10014C30`/`sub_10014BC0` 求 `p1-p0` 及其模平方；② 用 `sub_10014C30`/`sub_10014C60` 对两方向做点积、`fdiv` 得参数 `t`；`sub_10014B90`（标量乘）、`sub_10014B60`（向量加）得候选交点并写入 `*arg_0`；③ 对 `t` 做区间判定：与自身 `len²` 比较（`test ah,41h` → 越界）；再用 3 段"`a[i] <= p[i] <= b[i]`"式分量比较（每段都是 `test ah,5` 得布尔后 `xor`）判断候选点是否落在两端点包围盒内；④ 若在盒内直接返回 1；否则分别用 `(arg_4 - p0)` 与 `(p1 - p0)` 的模平方与 `len²` 比较，命中则把对应端点写回 `*arg_0` 并返回 1；全不命中返回 0。
- **证据**: `[ASM-VERIFIED]`（完整读完 300 行）。虚表槽 `off_1006EDB8[0xa4]`。
- **调用者**: 无代码 xref（导出面/虚表调用）
- **置信度**: medium（"两端点夹取"与 `len` 的钳制关系基本可读，但 `+0x1C` 的 `len` 究竟是"半径"还是"平方长度"存疑——代码里先 `fmul st,st(1)` 自乘再与距离平方比较，倾向"距离上限，平方后比较"）

### `0x100136D0` — `XMath_PlaneNormal_GetIntersect_Line`
- **大小**: 223 B
- **摘要**: 射线/直线与平面求交，**与 `0x10013000`（`Line::GetIntersect(PlaneNormal)`）是同一函数的镜像版**（逐条 diff 仅 20 行差异，全是 `ecx`/`arg_4` 互换与跳转标签）。算法：`denom = dot(n, dir)`；`denom == 0` → 平行，返回 0；`t = dot(n, planePos - linePos) / denom`；`*out = linePos + dir*t`；返回 1。`n` 取 `[plane+4/+8/+0xC]`，`planePos` 取 `[plane+0x10/+0x14/+0x18]`，`linePos` 取 `[line+4/+8/+0xC]`，`dir` 取 `[line+0x10/+0x14/+0x18]`。
- **证据**: `[ASM-VERIFIED]`（完整读完 + 与 0x10013000 逐条 diff，diff 见 tmp_p11 结果）。虚表槽 `off_1006EDB8[0x9c]`。
- **调用者**: 无代码 xref（导出面/虚表）
- **置信度**: high

### `0x100137B0` — `XMath_PlaneNormal_GetIntersect_Segment`
- **大小**: 310 B
- **摘要**: 平面与**线段**求交，镜像版对应 `0x10012830`（`Segment::GetIntersect(PlaneNormal)`），diff 仅 38 行。比 `Line` 版多一层：算出 `t` 后额外用 `test ah,5` 检查 `t` 是否为 0、再用 `fcomp flt_100672B4 (=1.0)` + `and eax,4100h` 检查 `t == 1`，**只接受 `t ∈ (0,1)` 的开区间**（端点视为不交）。
- **证据**: `[ASM-VERIFIED]`。常量 `flt_100672B4 dd 1.0`、`flt_100672B8 dd 0.0` 在 `.asm` 数据段已核对。虚表槽 `off_1006EDB8[0xa0]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x100138F0` — `XMath_Triangle_GetIntersectFace_Line`
- **大小**: 248 B
- **摘要**: 三角面与直线求交（"命中面"语义），镜像版对应 `0x100133D0`（`Line::GetIntersectFace(Triangle)`），diff 33 行。流程：`denom = dot(tri_normal, line.dir)`；`denom == 0` 返回 0；算 `t = dot(n, triPoint - linePos)/denom`；用 `test ah,41h` 再验一次 `t != 0`；`*out = linePos + dir*t`；**末尾把 `*out` 转交给另一对象的虚表 `+0x10` 槽并直接返回其结果**（见"存疑"）。
- **证据**: `[ASM-VERIFIED]`（完整读完）。
- **调用者**: 无代码 xref。虚表槽 `off_1006EDB8[0xc8]`、`[0xd8]`（双槽同指）。
- **置信度**: high（主体算法）；尾部虚派目标 = 存疑

### `0x100139F0` — `XMath_PlaneNormal_GetIntersectFace_Segment`
- **大小**: 321 B
- **摘要**: 平面与线段求交的 "Face" 变体，对应 `0x10012AB0`（`Segment::GetIntersectFace(PlaneNormal)`），diff 46 行。前半用 `test ah,44h`（`t != 0` 判定）与 `test ah,41h` 第二道判定；`fdiv` 得 `t` 后同样用 `0`/`1.0` 双比较把 `t` 钳在开区间；然后 `*out = segStart + segDir*t`。
- **证据**: `[ASM-VERIFIED]`。
- **调用者**: 无代码 xref。虚表槽 `off_1006EDB8[0xcc]`。
- **置信度**: high

### `0x10013CB0` — `XMath_Triangle_GetIntersect_Line`
- **大小**: 232 B
- **摘要**: 三角面与直线求交（"求交点"语义，不要求点在面内），对应 `0x100130E0`（`Line::GetIntersect(Triangle)`），diff 仅 20 行。`denom` 判定 → `t` → `*out = linePos + dir*t` → 尾转 `+0x10` 虚槽。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_1006EDB8[0xb4]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10013DA0` — `XMath_Triangle_GetIntersect_Segment`
- **大小**: 315 B
- **摘要**: 三角面与线段求交，对应 `0x10012970`（`Segment::GetIntersect(Triangle)`），diff 38 行。比 Line 版多 `t ∈ (0,1)` 开区间钳制。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_1006EDB8[0xb8]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10013EE0` — `XMath_Triangle_GetIntersectFace_Segment`
- **大小**: 334 B
- **摘要**: 三角面 × 线段 "Face" 变体，对应 `0x10012C00`（`Segment::GetIntersectFace(Triangle)`），diff 46 行。含 `t!=0` / `t!=1` 双判定 + `fdiv` + `*out` 写入 + 尾转 `+0x10`。
- **证据**: `[ASM-VERIFIED]`。虚表槽 `off_1006EDB8[0xdc]`。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10014030` — `XMath_Triangle_GetIntersectFace_Sphere`
- **大小**: 216 B
- **摘要**: 三角面与球的"面命中"判定。`d = dot(tri_normal, sphereCenter - triPoint)`；若 `sphereRadius <= d` 返回 0（球整个在平面同侧之外）；若 `d == 0` 返回 0；否则 `p = d * tri_normal` 的缩放分量，构造 `sphereCenter - p` 作为探针点，调 `this->vtbl[+0x10](&probe)`（即三角形自己的"点在面内/probe"判定），结果用 `neg/sbb/neg` 归一化成 0/1 返回。
- **证据**: `[ASM-VERIFIED]`（完整读完 98 行，`neg eax; sbb eax,eax; neg eax` 三连确认）。球布局 = `{vptr@0, center@+4/+8/+0xC, radius@+0x10}`（与 `0x100131D0`/`0x100145E0` 交叉验证一致）。
- **调用者**: 无代码 xref。虚表槽 `off_1006EDB8[0xe0]`。
- **置信度**: high

### `0x10014110` — `XMath_Triangle_GetIntersectEdge_Sphere`
- **大小**: 773 B（栈 `sub esp,0CCh`，最大的一支）
- **摘要**: 三角面与球的**最近点/边命中**判定。① 建 3 条 `Segment`（用 `sub_10014C80` 安装 `off_100675E0` 虚表，端点取自三角形顶点表：边0=(`this+0x1C`,`this+0x28`)，边1 递增 `0x0C`，边2=(`this+0x1C`,`this+0x34`)）；② 每条边：用 `sub_10014CC0`（取 `seg[+0x18]-seg[+0xC]` 等 = 方向）、`sub_10014BC0`（模平方）、`sub_10014C30`/`sub_10014C60`（点积）、`fdiv`、`sub_10014B90`（缩放）、`sub_10014B60`（加法）算出边上距球心最近的点写入 `*arg_0`；③ 用 `test ah,41h` + 三次 `test ah,5` 的分量夹取判定该点是否在边上区间内；④ 若 3 条边全部越界，则退化为"取 3 个顶点里距球心最近的那个"（`var_CC` 初值 `0x7F7FFFFF`＝FLT_MAX，`ebx` 记索引），命中则把该顶点拷进 `*arg_0`；⑤ **恒返回 1**（`loc_100143F4` 无条件 `mov eax,1`），只有"3 顶点都没找到"才返回 0。
- **证据**: `[ASM-VERIFIED]`（完整读完 335 行）。`0x7F7FFFFF` 存于 `var_CC` 的 `mov [esp+0DCh+var_CC], 7F7FFFFFh`。
- **调用者**: 无代码 xref。虚表槽 `off_1006EDB8[0xbc]`。
- **置信度**: medium（**存疑**：函数名 `GetIntersectEdge` + 恒返回 1 的写法，更像"求三角形上距球心最近点"而非"是否相交"；`+0x10` 探针槽与 `0x10014030` 是否同一语义也未确证）

## 批次小结

- 已确认 **35** / 存疑 **2**（`0x10014110`、`0x10012D50`）

- **本批内容类型判定**：**业务**（100%）。37 个 EA 全部是 Iks3DGrp 自有类的方法：
  - `CMObjMgr`（16 个：Release / CloseMObj / SetBaseState / 8 个 Set* / SetForce16BitColor / 3 个 Intersect*）
  - `CDebris`（2）、`CEffect`（4）、`CFlare`（2）、`CMScene`（3）
  - `XMath::` 几何求交（10：Segment/PlaneNormal/Triangle/Sphere 的 `GetIntersect` / `GetIntersectFace` / `GetIntersectEdge` 交叉组合）
  - **无 CRT、无 STL、无 D3DX 混入本批 EA**（逐个核对：本批 37 个函数体内均不引用 `sub_1003B9F0`）

- **★ 队列域标签错误（需主程修数据）**：队列给 B055/B056 标 `domain=audio`、`subsystem=2个类合并/3个类合并`，
  但实测两批共 46 个 EA 全是 **3D 场景/对象管理 + XMath 立体几何求交**，与音频零关系。
  `domain` 应改为 `scene`/`objmgr`，`subsystem` 应为 `CMObjMgr+CDebris+CEffect+CFlare+CMScene`。
  **原因推测**：`summarize.py` 的功能域判别在 `Iks3DGrp` 上完全失效（该模块无 `index.json`，`pseudo_line` 全 null，`apis` 绝大多数为空），
  落到了某个兜底分支。

- **边界问题**：**无**。本批 37 个 EA 全部在 `.asm` 中找到同名 `proc near`，`proc`/`endp` 成对闭合。
  - 但**全局口径确实存在 491 的缺口**，我实测到的是 **368** 个 IDA 函数没有 `proc near`：
    `1863 (master.json total) - 1495 (asm proc) = 368`。
    这 368 个的构成：`library 350 / business 10 / thunk 8`；按大小 `>24B 289 / ≤24B 59 / ≤6B 20`。
    例：`_malloc @0x1001F085`、`_atexit @0x1001EF5B`、`__nh_malloc @0x1001F097`、`__cfltcvt_init_3 @0x10014D30`、
    `??_Gfacet@locale@std@@UAEPAXI@Z @0x10002620`——**它们在 `.asm` 里只作为 `call _malloc` 的目标名出现，没有自己的 `proc` 块**。
    → 结论：`.asm` 导出**省略了大部分 CRT/库函数的 `proc` 声明**（只保留被业务直接调用的名字），
    所以 1,372 / 1,495 与 IDA 的 1,863 之差是**导出裁剪**，不是反汇编缺失。本批不受影响。
  - 另：`.asm` 里 `proc near` 实测 **1,495** 条（1372 条自带地址 + 123 条 MSVC 装饰名），
    与任务书写的 1,372 条不矛盾——1,372 是"名字里带地址"那部分。

- **★★ 关键发现：Iks3DGrp 确实静态链接了 D3DX8（判据已闭环）**
  1. **注册表字符串**：`aDisabled3dxpsg db 'DisableD3DXPSGP',0 @0x10075xxx`，唯一 XREF 是 `sub_1003B9F0+5E`。
  2. **分派器 `sub_1003B9F0`**（221 B）：
     `cmp [ebp+Data],0` → 首个分支 `push 39h; pop ecx; mov esi,off_10075978; mov edi,off_10075890; rep movsd`
     （拷 **0x39 = 57 个槽**）；第二分支先 `mov dword_10075A64,0` 再同样拷 57 槽，然后
     `sub_1003B745(4, "DisableD3DXPSGP", &Data, 4)`（**读注册表**），
     `sub_1003B93C(7)` / `sub_1003B93C(0xA)`（**CPUID 特性探测**），
     按结果 `sub_10046EF5` / `sub_10046D10` 覆盖实现表并写 `dword_10075A64 = 1 / 2` 记后端编号。
     → 这与 Iks2DGrp 里挖出的 D3DX PSGP 纯软件管线分派**是同一套模式**。
  3. **lazy-dispatch 桩**（5 组，形状统一）：
     `sub_10035A1F/…2C`、`sub_10035D29/…36`、`sub_1003682E/…3B`、`sub_10035DAF/…C0`、`sub_100370D0/…FE`，
     体内都是 `push 1; call sub_1003B9F0; jmp off_100758xx`（**先装后端再跳实现表槽**）。
  4. **实现表**：`off_10075890` 57 槽（运行时表）/ `off_10075978` 57 槽（母表，槽 [0] 就是 `sub_10037F91`）。
     已枚举前 45 槽目标，实现体是 3D 向量/矩阵数学（`sub_100380B8`/`sub_10038158`/`sub_10038217`/`sub_10036841` 等，
     `sub_10036841` 里出现 `qword ptr -5Ch` 的 `X` 变量与 `fld/fstp qword` → 双精度版例程）。
  5. **D3DX 区域量化**：`0x100357B5 – 0x1003BB00` 这一段共 **172 个 `proc near`**，
     `master.json` 把它们标成 `business 151 / thunk 21` —— **这 151 个 "business" 是误判，实为 D3DX8 静态库**。
     另有辅助证据：字符串 `"ID3DXMeshOptimize: Cannot do AttributeSort because %d vertex need..."`（2 处）、
     `d3dxof.dll` 导入描述符。
  6. **对本批的影响**：`CDebris::Reset @0x100152D0` 直接调用 4 个 D3DX 桩
     （`sub_1003683B`=合成视图投影、`sub_10035D36`、`sub_10035DC0`=变换、`sub_100370FE`=按欧拉角生成方向），
     `0x100131D0`/`0x100145E0` 调用 `sub_10035A2C`（槽 7 → `sub_100380B8`）。
     → **这些是"业务代码调 D3DX"，属于正常依赖，不改变本批的函数类型判定**；
     但移植时必须把这些数学原语（vec3 sub/add/scale/dot、sqrtf、矩阵乘、欧拉角→方向）另行实现。

- **关键线索**：
  1. **句柄编码统一为 `(世代<<16) | 索引`**，且不同类的"元素步长"不同：
     `CMObjMgr::Set*/Intersect*` 用 `sar 2`（元素 **4 B**，存的是指针），
     `CEffect::Set*` 用 `sar 4`（元素 **16 B**，存的是内联节点）——**移植时绝不能共用一张表**。
     校验式固定为：`idx < (end-begin)/步长 && genTbl[idx] == h>>16`。
  2. **`XMath` 基础类布局（本批交叉验证得出）**：
     - `Line`    `{vptr@0, pos@+4/+8/+0xC, dir@+0x10/+0x14/+0x18}`，28 B
     - `Segment` 同上，但 `+4..+0xC`=起点、`+0x10..+0x18`=终点，28 B
     - `RangedSegment` 再多 `+0x1C`（长度/半径），32 B
     - `PlaneNormal` `{vptr@0, normal@+4/+8/+0xC, point@+0x10/+0x14/+0x18}`
     - `Triangle` **继承 PlaneNormal**：`+4..+0xC` 法线、`+0x10..+0x18` 平面点、**三顶点 @ `+0x1C`/`+0x28`/`+0x34`**（步长 0x0C），约 64 B
     - `Sphere` `{vptr@0, center@+4/+8/+0xC, radius@+0x10}`
  3. **`CMScene` 字段**：`+0x14`=投影矩阵指针、`+0x18`=视图矩阵指针、`+0x20`=nearClip、`+0x24`=farClip、
     `+0x28/+0x2C`=SetProjection 最近一次的入参、`+0x08`=句柄容器、`+0x0C`=ObjMgr。
  4. **求交算法族存在成体系的"镜像重复"**：同一算法在 `A::GetIntersect(B)` 与 `B::GetIntersect(A)`
     各出现一份，逐条 diff 只差 `ecx`/`arg_4` 互换 + 跳转标签（20/33/38/46 行差异）。
     **移植时可只实现一份，另一份走转发**——但要注意"Face"变体比普通版**多一道 `t!=0`/`t!=1` 的开区间钳制**，
     且 `Line` 版**没有**区间钳制（`Line::GetIntersect(PlaneNormal)` 无任何分支，只 `denom==0` 一个出口）。
  5. 常量：`flt_100672B4 = 1.0`、`flt_100672B8 = 0.0`、`flt_100674D0 = 3.1415927`、
     `flt_100674D4 = 0.000030518509`（= 1/32767，把 `rand()` 归一到 `[0,1)` 的经典写法）。
     `dword_10071108` 初值 `-1`，是 Setter 失败返回值。

- **需要主程跟进**：
  1. **改队列域标签**：B055/B056 的 `domain=audio` → `scene`；否则后续 agent 会按"音频"去理解这批 3D 数学。
  2. **把 D3DX8 区域 `0x100357B5–0x1003BB00`（172 个 proc）加进 `build.py::classify()`**，
     判别信号用机器码级（`call sub_1003B9F0` / `jmp off_100758xx` / 是 `off_10075978` 表里的目标），
     与 Iks2DGrp 的 D3DX 规则合并。**这一带会让 Iks3DGrp 的 business 数从 1428 降到约 1277。**
  3. **尾部虚派 `vtbl+0x10`（`Triangle`/`Line` 面内判定）槽名未定位**——本批 10 个几何函数都靠它收尾，
     若主程能从 `off_1006EDB8` 之外的 class 专属虚表（`.rdata` 原始槽）里定位到该槽，
     可一次性把 10 个函数的"是否判面内"语义钉死。
  4. `CDebris::Reset` 用的 4 个 D3DX 数学原语需要移植方自备实现（不要试图搬 D3DX 二进制）。
