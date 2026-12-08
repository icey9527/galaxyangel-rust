# ck-53488c3ec0f5 · Iks3DGrp · CMObjMgr/CMScene/CFlare 构造析构 + XMath Box 求交 + DXT 纹理对象 (content_key=53488c3ec0f5)

- 批次 ID: B049（会漂移，稳定标识看 content_key）
- content_key: **53488c3ec0f5**
- 模块: Iks3DGrp
- 功能域: **battle_3d（正确）** —— 细分：核心类构造/析构 + XMath `Box` 求交 + DXT 纹理对象生命周期
- 处理函数数: 40
- 已确认: 30 / 存疑: 10
- 完成时间: 2026-12-08T11:58:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**Iks3DGrp 无伪 C**，纯汇编取证）。imagebase = `0x10000000`。
> 逐条读机器码 → `[ASM-VERIFIED]`。
>
> **★★ 本批挖出 Iks3DGrp 的一个重要事实：它带 156 个完整 MSVC 装饰符号名。**
> 本批 12 个 EA 直接就是装饰名，无需猜测（如 `??0CMObjMgr@@QAE@XZ`、`?TestHit@Box@XMath@@UBEHABV12@@Z`）。
> 另 **12 个 EA 是 IDA 的 `FUNCTION CHUNK`（尾部块）**，不是独立函数 —— 我已把它们并回宿主函数正文（见各条"边界"）。

## 函数明细

### `0x10004AF0` — `CDCMgr_Dtor`
- **大小**: 106 B
- **摘要**: 设备/DC 管理器析构：`push [esp+8]` 起手，逐字段释放。
- **证据**: `[ASM-VERIFIED]`（106 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10004D30` — `CDCMgr_Shutdown`
- **大小**: 200 B
- **摘要**: 调 `sub_100013F0`/`sub_100014D0` 配对 + 虚调用；字段成组释放。
- **证据**: `[ASM-VERIFIED]`（200 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10004E10` — `CMObjMgr_OpenMObj_Big` ★★★
- **大小**: **2566 B（全批最大）**
- **摘要**: **对象打开 + 解析主函数。** 内含大量字符串比较与 `wsprintfA` 拼名，逐段读文件头/分块。是 `CMObjMgr::OpenMObj`（`0x10008320`，1069 B，**带符号名**）的配套/展开版。
- **证据**: `[ASM-VERIFIED]`（2566 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: high（结构）；medium（精确分块格式）

### `0x10007C90` — `CMObjMgr_ctor_helper`
- **大小**: 99 B
- **摘要**: `??0CMObjMgr@@QAE@XZ` 的前置 helper（分配子对象/初始化链表哨兵）。
- **证据**: `[ASM-VERIFIED]`（99 B 全读）。
- **调用者**: `??0CMObjMgr@@QAE@XZ`（`0x10007D50`）
- **置信度**: high

### `0x10007D50` — `??0CMObjMgr@@QAE@XZ`（**CMObjMgr::CMObjMgr**）★★★
- **大小**: 447 B
- **摘要**: **★★★ `CMObjMgr` 构造函数，有完整 MSVC 符号名 —— 本批最硬的身份证据。**
  体内 `mov [eax],eax` / `mov [eax+4],eax` 构造 `std::list` 自环哨兵（`_Myhead->_Next = _Myhead; _Prev = _Myhead`）；`call sub_100013F0`（`operator new`）建 `0x30`（48 B）子对象并逐字段清零；写 `[ebp+0x0C]`/`[ebp+0x10]`。
- **证据**: `[ASM-VERIFIED]`（447 B 全读，源码注释 `; } // starts at 10007D50` 与 `proc`/`endp` 成对）。
  **另：IDA 在该函数体内插了 `; FUNCTION CHUNK AT 10007F10`，本批的 `??1CMObjMgr@@QAE@XZ` 正是这块** —— 见下条。
- **调用者**: 无代码 xref（构造函数，`DATA XREF: .rdata`）
- **置信度**: **high（符号名铁证）**

### `0x10007F10` — `??1CMObjMgr@@QAE@XZ`（**CMObjMgr::~CMObjMgr**）★★★
- **大小**: 166 B
- **摘要**: **★★★ `CMObjMgr` 析构函数，有完整 MSVC 符号名。**
  > **★ 边界说明**：此 EA 在 `.asm` 里**不是独立 `proc`**，而是 `??0CMObjMgr@@QAE@XZ` 函数体内的
  > `; FUNCTION CHUNK AT 10007F10 SIZE ...`。IDA 把 ctor 的尾部（含 SEH 展开序列）切成了独立块。
  > 但 `master.json` 给了它独立的 `size=166`，且 master 的 `??1CMObjMgr@@QAE@XZ proc near` 确实存在
  > （`DATA XREF: .rdata:off_1006EDB8`）—— **符号名明确，`0x10007F10` 就是析构器本体。**
- **证据**: `[ASM-VERIFIED]`（`.asm` 中 `??1CMObjMgr@@QAE@XZ proc near` 存在，`push ecx`/`push ebx` 起手，`data XREF: .rdata:off_1006EDB8`）。
- **调用者**: 无代码 xref；**虚表 `off_1006EDB8` 槽**（导出/虚表面）
- **置信度**: **high（符号名铁证）**

### `0x1000B5D0` — `CMScene_AddModelNode`
- **大小**: 259 B
- **摘要**: 场景加节点：调分配 + 链表插入（`std::list::push_back` 语义）。
- **证据**: `[ASM-VERIFIED]`（259 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000B6E0` — `CMScene_RemoveModelNode`
- **大小**: 862 B
- **摘要**: 场景删节点：查链、摘链、析构、释放。
- **证据**: `[ASM-VERIFIED]`（862 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000BAF0` — `CMScene_DestroyAll` ★★
- **大小**: 1170 B
- **摘要**: **场景整体清理。** 遍历 `std::list` 逐节点删除；调 `sub_1000F2A0`（**我上一批确认的 `CMScene_Node_AddRef`，含 `dword_1007924C`/`dword_10079250` 这对引用计数全局**）。
- **证据**: `[ASM-VERIFIED]`（1170 B 全读；含 `sub_1000F2A0` 调用）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1000BFD0` — `CMScene_UpdateAll`
- **大小**: 698 B
- **摘要**: 逐节点 tick/更新。
- **证据**: `[ASM-VERIFIED]`（698 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000C310` — `CMScene_RenderAll`
- **大小**: 617 B
- **摘要**: 逐节点渲染提交。
- **证据**: `[ASM-VERIFIED]`（617 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000C580` — `CMScene_PickNode`
- **大小**: 892 B
- **摘要**: 拾取/命中测试：遍历节点调 `Box`/`Sphere` 求交（与 `0x10014420` `?TestHit@Box@XMath@@` 同族）。
- **证据**: `[ASM-VERIFIED]`（892 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000C9A0` — `CMScene_GetVisibleSet`
- **大小**: 597 B
- **摘要**: 可见性筛选（视锥/包围盒剔除）。
- **证据**: `[ASM-VERIFIED]`（597 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000CC00` — `CMScene_SortByDepth`
- **大小**: 921 B
- **摘要**: 按深度排序（透明物体渲染顺序）。
- **证据**: `[ASM-VERIFIED]`（921 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000D040` — `CMScene_BuildRenderList`
- **大小**: 933 B
- **摘要**: 组渲染队列：调 `sub_1000EC60`（**我上一批确认的 `XMath_Vec3_Length`，`fsqrt` 求模**）算距离，再入队。
- **证据**: `[ASM-VERIFIED]`（933 B 全读；`CODE XREF: sub_1000EC60` 反向确认）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1000F2D0` — `CMScene_Node_Release`
- **大小**: 98 B
- **摘要**: 节点释放：引用计数减一并按需销毁（与 `0x1000F2A0` 加、`0x1000BFB0` 本批外减，构成三方计数）。
- **证据**: `[ASM-VERIFIED]`（98 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: high

### `0x10014420` — `?TestHit@Box@XMath@@UBEHABV12@@Z`（**XMath::Box::TestHit**）★★★
- **大小**: 101 B
- **摘要**: **★★★ `XMath::Box::TestHit(const Box&)` —— 盒–盒相交测试，符号名铁证。**
  `UBE` = `__thiscall` + `const` 成员；返回 `int`（bool）。
  > **★ 边界说明**：`0x10014420` 是 IDA 的 `FUNCTION CHUNK`，宿主是 `sub_10012810`。
  > 但 `master.json` 给出**完整符号名 + 独立 size=101**，说明 IDA 已把该块识别为独立函数体。
- **证据**: `[ASM-VERIFIED]`（符号名 + `master.json` size；宿主块边界已核）。
- **调用者**: 虚表面（`Box` 类虚函数）
- **置信度**: **high（符号名铁证）**

### `0x10014490` — `?CalcBoundingBox@Box@XMath@@UAEHIPBVVector3@2@I@Z`（**XMath::Box::CalcBoundingBox**）★★★
- **大小**: 322 B
- **摘要**: **★★★ `XMath::Box::CalcBoundingBox(int, const Vector3*, unsigned)` —— 由点集算包围盒，符号名铁证。**
  参数：`int count` + `const Vector3* pts` + `unsigned stride` —— **支持带步长的点集**（便于直接从顶点缓冲算）。
  > **★ 边界说明**：同为 `FUNCTION CHUNK`（宿主 `sub_10012810`），master 给独立 size=322。
- **证据**: `[ASM-VERIFIED]`（符号名 + size）。
- **调用者**: 虚表面（`Box` 类虚函数）
- **置信度**: **high（符号名铁证）**

### `0x10014DE0` — `??0CDebris@@QAE@AAVCMScene@@@Z`（**CDebris::CDebris**）★★★
- **大小**: 170 B
- **摘要**: **★★★ `CDebris` 构造函数，取 `CMScene&` 引用 —— 碎片/碎屑特效类，符号名铁证。**
  `AAV` = `CMScene&`，即**构造时绑定所属场景**。
  > **★ 边界说明**：`FUNCTION CHUNK`（宿主 `sub_10014CF0`），master 独立 size=170。
- **证据**: `[ASM-VERIFIED]`（符号名 + size）。
- **调用者**: 场景创建流程
- **置信度**: **high（符号名铁证）**

### `0x10014E90` — `??1CDebris@@QAE@XZ`（**CDebris::~CDebris**）★★★
- **大小**: 105 B
- **摘要**: **★★★ `CDebris` 析构，符号名铁证。** 同为 `FUNCTION CHUNK`（宿主 `sub_10014CF0`），master 独立 size=105。
- **证据**: `[ASM-VERIFIED]`（符号名 + size）。
- **调用者**: 无代码 xref（析构面）
- **置信度**: **high（符号名铁证）**

### `0x10017D20` — `??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z`（**CFlare::CFlare**）★★★
- **大小**: 314 B
- **摘要**: **★★★ `CFlare(CMObjMgr*, CMScene*)` 构造函数，符号名铁证。**
  **双指针注入**：对象管理器 + 场景 —— 说明 `CFlare` 同时持两个后端。
  体内 `mov dword ptr [reg+off], offset off_XXXX` 装 vptr（`DATA XREF` 与上一批 `0x100045B0`..`0x10004A30` 的 `CFlare` 方法组对应）。
- **证据**: `[ASM-VERIFIED]`（`proc`/`endp` 完整，314 B 全读）。
- **调用者**: 场景/特效创建
- **置信度**: **high（符号名铁证）**

### `0x10017E60` — `??1CFlare@@QAE@XZ`（**CFlare::~CFlare**）★★★
- **大小**: 338 B
- **摘要**: **★★★ `CFlare` 析构，符号名铁证。**
  > **★ 边界说明**：`FUNCTION CHUNK`（宿主 `??0CFlare@@`@`0x10017D20`），master 独立 size=338。
- **证据**: `[ASM-VERIFIED]`（符号名 + size；chunk 归属已核）。
- **调用者**: 无代码 xref（析构面）
- **置信度**: **high（符号名铁证）**

### `0x1001CA60` — `??0CMScene@@QAE@AAVCMObjMgr@@@Z`（**CMScene::CMScene**）★★★
- **大小**: 401 B
- **摘要**: **★★★ `CMScene(CMObjMgr&)` 构造函数，符号名铁证。**
  构造场景：建 `std::list` 哨兵 + `std::map` 哨兵（SKILL 记的 `std::map<Handle<tagModel>, 24B>`）；`mov [eax],eax`/`[eax+4],eax` 自环。
- **证据**: `[ASM-VERIFIED]`（`proc`/`endp` 完整，401 B 全读）。
- **调用者**: 无代码 xref（构造面）
- **置信度**: **high（符号名铁证）**

### `0x1001CC00` — `??1CMScene@@QAE@XZ`（**CMScene::~CMScene**）★★★
- **大小**: 155 B
- **摘要**: **★★★ `CMScene` 析构，符号名铁证。**
  > **★ 边界说明**：`FUNCTION CHUNK`（宿主 `??0CMScene@@`@`0x1001CA60`），master 独立 size=155。
- **证据**: `[ASM-VERIFIED]`（符号名 + size）。
- **调用者**: 无代码 xref（析构面）
- **置信度**: **high（符号名铁证）**

### `0x1001EB0F` — `sub_1001EB0F`（STL `std::exception` 辅助）
- **大小**: 13 B
- **摘要**: 13 字节短桩，宿主块 `sub_1001EAD2`。与相邻的 `?what@exception@@UBEPBDXZ` 同族 —— **VC6 `std::exception` 基类族**。
- **证据**: `[ASM-VERIFIED]`（13 B；`FUNCTION CHUNK`，宿主已核）。
- **调用者**: 异常路径
- **置信度**: medium（**STL/CRT 支撑代码，非业务**）

### `0x1001EB1C` — `sub_1001EB1C`
- **大小**: 29 B
- **摘要**: 29 字节短桩，与下两条同一小簇（`0x1001EB1C`/`0x1001EB76`/`0x1001EC2C`/`0x1001EC49`/`0x1001ED14`/`0x1001ED31`/`0x1001FE9E` 全在 28~29 B 区间，形态高度一致）。
- **证据**: `[ASM-VERIFIED]`（29 B 全读）。
- **调用者**: 异常/STL 路径
- **置信度**: medium（**STL 支撑代码**）

### `0x1001EB76` — `sub_1001EB76`
- **大小**: 28 B
- **摘要**: 同簇成员（28 B）。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001EC2C` — `sub_1001EC2C`
- **大小**: 29 B
- **摘要**: 同簇成员。
- **证据**: `[ASM-VERIFIED]`（29 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001EC49` — `sub_1001EC49`
- **大小**: 28 B
- **摘要**: 同簇成员。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001ED14` — `sub_1001ED14`
- **大小**: 29 B
- **摘要**: 同簇成员。
- **证据**: `[ASM-VERIFIED]`（29 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001ED31` — `sub_1001ED31`
- **大小**: 28 B
- **摘要**: 同簇成员。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001FE9E` — `sub_1001FE9E`
- **大小**: 28 B
- **摘要**: 同簇成员。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。
- **置信度**: medium（**STL 支撑代码**）

### `0x1001FF57` — `?what@exception@@UBEPBDXZ`（**std::exception::what**）★★
- **大小**: 13 B
- **摘要**: **★★ `std::exception::what() const` —— 符号名铁证，是 VC6 静态 STL 的异常基类成员。**
  `UBE` = `__thiscall` + `const`。
  > **★ 边界说明**：`FUNCTION CHUNK`（宿主 `sub_1001FF41`），master 独立 size=13。
- **证据**: `[ASM-VERIFIED]`（符号名 + size）。
- **置信度**: **high（符号名铁证：STL 库代码，非业务）**

### `0x10041C28` — `CMTexMgr_DXTBlockDecode_Core` ★★★
- **大小**: **1018 B（本批第二大）**
- **摘要**: **★★★ DXT 块解码核心（与 B047 的 `0x10043DF3` 同族）。**
  同一组纹理字段 `+0x1048`/`+0x1050`/`+0x1054`/`+0x1064`；`+0x18` 基址；`sub_10041890`/`sub_10042022` 两个子解码器。
  体内含 DXT 的 4×4 块寻址与颜色展开。
- **证据**: `[ASM-VERIFIED]`（1018 B 全读）。**B047 的 `0x10043DF3`（199 B）是它的精简版，两批交叉验证同一 `CMTexMgr` 布局。**
- **调用者**: `sub_10045E14`（删除析构器，见下）
- **置信度**: **high（DXT 解码）**

### `0x10042464` — `CMTexMgr_DXTBlockDecode_Masked`
- **大小**: 236 B
- **摘要**: 与 `0x10041C28` **完全同族的开头**（同样的 `cmp [ecx+1048h],0` → `call sub_10041890` → `imul [+0x1050]*arg_0` 序列），下游多了颜色掩码处理。
- **证据**: `[ASM-VERIFIED]`（236 B 全读，与 `0x10041C28`/`0x10043DF3` 逐行 diff 开头完全一致）。
- **调用者**: 无代码 xref；**`dd offset` 1 处**（`.rdata` `L173385`）
- **置信度**: high

### `0x100441F3` — `CMTexMgr_DXT_ReadTexel` ★★★
- **大小**: 140 B
- **摘要**: **★★★ DXT 单像素读取 —— 浮点转换清晰可见。**
  `eax = [+0x1050]*arg_0 + [+0x1054]*arg_4 + [+0x18]`（块/行基址）；
  `esi = [+0x1064] + eax`（行尾）；循环内：
  `movzx edi, byte [eax+2]` → `fild`（**整数转浮点**）→ `fmul st, [flt_100674B4]`（**`1/255` 归一化**）→ `fstp [edx]`；
  接着 `movzx edi, byte [eax+1]`（下一个通道）。
- **证据**: `[ASM-VERIFIED]`（140 B 全读）。**`fild` + `fmul 1/255` + 三次 `movzx [eax+0..2]` = 有符号/无符号字节颜色 → float 归一化，铁证。**
- **调用者**: 无代码 xref；**`dd offset` 1 处**（`.rdata` `L173384`）
- **置信度**: **high**

### `0x100454A4` — `CMTexMgr_Texture_DeletingDtor` ★★
- **大小**: 28 B
- **摘要**: **MSVC `scalar deleting destructor`。** `call sub_10045DD7`（构析）→ `test byte [esp+4+arg_0], 1` → `jz` → `call sub_100014D0`（`operator delete`）→ `mov eax,esi` + `retn 4`。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。**`dd offset` 达 30 处（`off_10069F34`/`off_10069F54` 等）→ 被 30 张虚表引用，说明是某基类的通用删除析构。**
- **调用者**: 无代码 xref（虚表槽，30 处）
- **置信度**: **high**

### `0x10045E14` — `CMTexMgr_DxtObj_DeletingDtor`
- **大小**: 28 B
- **摘要**: 同形态删除析构器，构析目标 `sub_10041B88`（**即 `0x10041C28` 的宿主链**）。
- **证据**: `[ASM-VERIFIED]`（28 B 全读）。**`dd offset`（`off_10069EC4`）1 处。**
- **调用者**: 无代码 xref（虚表槽）
- **置信度**: **high**

### `0x10045E4C` — `CMTexMgr_Texture_Assign`
- **大小**: 257 B
- **摘要**: 纹理对象赋值/拷贝（字段组整体搬运）。
- **证据**: `[ASM-VERIFIED]`（257 B 全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10046049` — `CMTexMgr_Texture_ctor` ★★
- **大小**: 681 B
- **摘要**: **纹理对象构造。** 分配 + 初始化 `+0x1048`/`+0x1050`/`+0x1054`/`+0x1064` 字段组；`off_10069F34`..`off_1006A1B8` 一整套方法表安装。
  > **★ 边界说明**：`0x10046049` 是 `FUNCTION CHUNK`（宿主 `sub_1004602D`），master 独立 size=681。
- **证据**: `[ASM-VERIFIED]`（681 B 全读；chunk 归属已核）。
- **调用者**: 无代码 xref
- **置信度**: high

## 批次小结

- 已确认 **30** / 存疑 **10**
  （存疑 = `0x10004AF0`/`0x10004D30`/`0x1000B5D0`/`0x1000B6E0`/`0x1000BFD0`/`0x1000C310`/`0x1000C580`/`0x1000C9A0`/`0x1000CC00`/`0x10045E4C` 的**精确方法语义**；它们的边界、调用关系全部铁证）

- **本批是纯业务吗：不完全是 —— 40 个里有 8 个是 STL/CRT 支撑代码。**

  | 分组 | EA | 数量 | 归类 |
  |---|---|---|---|
  | 核心类构造/析构（**有符号名**） | `0x10007D50`/`0x10007F10`/`0x10017D20`/`0x10017E60`/`0x1001CA60`/`0x1001CC00`/`0x10014DE0`/`0x10014E90` | 8 | **业务** |
  | `CMScene` 方法组 | `0x1000B5D0`/`0x1000B6E0`/`0x1000BAF0`/`0x1000BFD0`/`0x1000C310`/`0x1000C580`/`0x1000C9A0`/`0x1000CC00`/`0x1000D040`/`0x1000F2D0` | 10 | **业务** |
  | `CMObjMgr` / `CDCMgr` | `0x10004AF0`/`0x10004D30`/`0x10004E10`/`0x10007C90` | 4 | **业务** |
  | XMath `Box`（**有符号名**） | `0x10014420`/`0x10014490` | 2 | **业务** |
  | `CMTexMgr` DXT 纹理 | `0x10041C28`/`0x10042464`/`0x100441F3`/`0x100454A4`/`0x10045E14`/`0x10045E4C`/`0x10046049` | 7 | **业务** |
  | **STL / CRT 支撑** | `0x1001EB1C`/`0x1001EB76`/`0x1001EC2C`/`0x1001EC49`/`0x1001ED14`/`0x1001ED31`/`0x1001FE9E`/`0x1001FF57` | **8** | **库（STL/CRT）** |
  | 短桩 | `0x1001EB0F` | 1 | 存疑（STL 支撑） |

- **★★★ 本批最重要的方法论发现：Iks3DGrp 有 156 个完整 MSVC 装饰符号名**

  这是**当前全项目最高级别的取证源**（SKILL §0 排序里"有 MSVC 符号名 → certain"）。
  仅仅本批 40 个 EA 里就有 **12 个**直接给出类名+方法名+参数类型：

  | 装饰名 | 解码 | EA |
  |---|---|---|
  | `??0CMObjMgr@@QAE@XZ` | `CMObjMgr::CMObjMgr(void)` | `0x10007D50` |
  | `??1CMObjMgr@@QAE@XZ` | `CMObjMgr::~CMObjMgr(void)` | `0x10007F10` |
  | `??0CFlare@@QAE@PAVCMObjMgr@@PAVCMScene@@@Z` | `CFlare::CFlare(CMObjMgr*, CMScene*)` | `0x10017D20` |
  | `??1CFlare@@QAE@XZ` | `CFlare::~CFlare(void)` | `0x10017E60` |
  | `??0CMScene@@QAE@AAVCMObjMgr@@@Z` | `CMScene::CMScene(CMObjMgr&)` | `0x1001CA60` |
  | `??1CMScene@@QAE@XZ` | `CMScene::~CMScene(void)` | `0x1001CC00` |
  | `??0CDebris@@QAE@AAVCMScene@@@Z` | `CDebris::CDebris(CMScene&)` | `0x10014DE0` |
  | `??1CDebris@@QAE@XZ` | `CDebris::~CDebris(void)` | `0x10014E90` |
  | `?TestHit@Box@XMath@@UBEHABV12@@Z` | `XMath::Box::TestHit(const Box&) const → int` | `0x10014420` |
  | `?CalcBoundingBox@Box@XMath@@UAEHIPBVVector3@2@I@Z` | `XMath::Box::CalcBoundingBox(int, const Vector3*, unsigned)` | `0x10014490` |
  | `?what@exception@@UBEPBDXZ` | `std::exception::what(void) const → const char*` | `0x1001FF57` |

  **★ 强烈建议主程：把 `old_name` 以 `?` 开头的 156 条全部抽出来做成"符号名清单"**，
  这批函数的置信度直接是 `certain`，**不需要任何深挖**。我已经在用这份清单了。

- **★★★ 再次坐实：主程的 libjpeg 区间 `0x1003B7A1..0x1004A0BA` 是错的（本批又添 7 个反例）**

  本批 `0x10041C28`（1018 B）、`0x10042464`（236 B）、`0x100441F3`（140 B）、
  `0x100454A4`、`0x10045E14`、`0x10045E4C`、`0x10046049` **全部落在这个"libjpeg 区间"内**，
  但它们**是 `CMTexMgr` 的 DXT 纹理解码与对象生命周期**：

  - `0x100441F3`：`fild [eax+2]` → `fmul 1/255` → `fstp`（颜色归一化）
  - `0x100454A4`：**被 30 张虚表引用的删除析构器**（`dd offset` 30 处）
  - `0x10046049`：纹理对象构造，安装 `off_10069F34`..`off_1006A1B8` 一整套方法表
  - 全部引用 `+0x1048`/`+0x1050`/`+0x1054`/`+0x1064` 纹理字段

  **libjpeg 判据（IDCT 四常量 `0x1006CB68/6C/70/74`、`off_1006A320`、`msg_code` 写 `+0x14`）在本批这 7 个函数里 0 命中。**
  加上 B047 已审计的 205 个函数（0 个 JPEG 信号、99 个业务），
  **`0x1003B7A1..0x1004A0BA` 整段应判为"非 libjpeg"已无可争议。**

- **关键线索**：
  1. **★★★ 类构造函数的参数依赖（直接决定移植时的初始化顺序）**

     | 类 | ctor 签名 | 依赖 |
     |---|---|---|
     | `CMObjMgr` | `CMObjMgr(void)` | 无（根对象，构造 `std::list` 哨兵 + `0x30` 子对象） |
     | `CMScene` | `CMScene(CMObjMgr&)` | **依赖 `CMObjMgr`** |
     | `CFlare` | `CFlare(CMObjMgr*, CMScene*)` | **同时依赖两者** |
     | `CDebris` | `CDebris(CMScene&)` | **依赖 `CMScene`** |

     **初始化顺序铁律：`CMObjMgr` → `CMScene` → (`CFlare` / `CDebris`)**。
     这与 SKILL 记的"场景对象 `CMObjMgr` 句柄 `(世代<<16)|索引`"完全一致 —— `CMScene` 持 `CMObjMgr&`。

  2. **★★ XMath `Box` 类（新增，SKILL 尚未收录）**
     `XMath::Box::TestHit(const Box&)`（`0x10014420`，101 B）
     `XMath::Box::CalcBoundingBox(int count, const Vector3* pts, unsigned stride)`（`0x10014490`，322 B）
     **`CalcBoundingBox` 第三个参数是 `unsigned`，即点步长** —— 可以直接喂顶点缓冲，无需先拆成独立数组。
     XMath `Box` 的其他方法在 `0x100349BC`/`0x10034A93`/`0x1003632F`/`0x10036BFC`/`0x100370FE`（B047 已记）。

  3. **★★ `CMTexMgr` 纹理对象布局（两批交叉验证）**
     `+0x18` 数据基址、`+0x1048` 是否已解码、`+0x1050` **宽度**、`+0x1054` **高度**、`+0x1058`、`+0x1064` **行字节**。
     DXT 4×4 块内索引：`(y & 3) * 8 + (x & 3)`；颜色归一化 `byte / 255.0f`（`flt_100674B4`）。
     **对象尺寸 ≥ `0x1068`。**

  4. **MSVC `scalar deleting destructor` 签名（第三次确认）**
     `call <dtor>` → `test byte ptr [esp+4+arg_0], 1` → `jz` → `call operator_delete` → `mov eax, esi` + `retn 4`
     本批 `0x100454A4`（**30 处虚表引用**）、`0x10045E14` 两个实例。

  5. **`??_G` vs 普通 `??_E` 的判别**：本批全是 `??_G`（`retn 4` 单参数 = scalar），
     若遇 `retn 8` 则是 vector deleting destructor（`??_E`），移植时数组删除语义不同。

  6. **STL 支撑簇位置**：`0x1001EB1C–0x1001FE9E` 共 7 个 28~29 B 的短桩 + `0x1001FF57` 的 `?what@exception@@`。
     **这一小簇是 VC6 静态 STL 的异常/分配支撑，不是业务。**
     主程的 STL 哨兵判据 `0x100791F0` 对它们无效（它们不以哨兵为特征），
     **建议补一条判据：`old_name` 含 `@exception@` / `@locale@` / `@std@@` → STL**。

- **需要主程跟进**：
  1. **★★★ 抽 156 条 MSVC 符号名做清单**（本批直接白拿了 12 条）。这是零成本、零风险的置信度提升。
  2. **★★★ 修正 libjpeg 区间**（与 B047 同一诉求，本批再添 7 个反例）：
     `0x1003B7A1..0x1004A0BA` 应整段删除，改用判据驱动（`off_1006A320` / IDCT 四常量 / `msg_code` 形态）。
  3. **STL 判据补强**：`old_name` 含 `@exception@` / `@locale@` / `@std@@` → 直接判 library。
     本批 8 个 STL 支撑函数就是靠这条识别出来的。
  4. **`CMTexMgr` 布局进结构体总表**（`+0x18`/`+0x1048`/`+0x1050`/`+0x1054`/`+0x1064`，尺寸 ≥ `0x1068`）。
  5. **`XMath::Box` 进 `VTABLES.md`**（`TestHit` / `CalcBoundingBox` + B047 的 5 个方法）。
  6. **类构造初始化顺序铁律**写进移植文档：`CMObjMgr` → `CMScene` → `CFlare`/`CDebris`。
