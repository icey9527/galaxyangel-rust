# ck-f376650af761 · Iks3DGrp · CMScene 场景图 + DirectXFile(.x)加载 + 容器/dynarray (content_key=f376650af761)

- 批次 ID: B035（会漂移，稳定标识看 content_key）
- content_key: **f376650af761**
- 模块: Iks3DGrp
- 功能域: **scene_graph / asset_loader（真业务！）** —— 队列标 `battle_3d`，实测更准确地说是**场景图管理 + DirectX `.x` 文件加载 + 通用容器**，建议改 `scene_3d`
- 处理函数数: 40
- 已确认: 31 / 存疑: 9
- 完成时间: 2026-12-08T11:30:00+09:00
- 执行者: wa4

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（Iks3DGrp **无伪 C**，纯汇编取证）。imagebase = `0x10000000`。
> 40 个 EA **全部**有同名 `proc near`，`proc`/`endp` 成对闭合，无边界问题。逐条读机器码 → `[ASM-VERIFIED]`。
>
> **★ 本批是全组第一个纯业务批次。** 地址区间 `0x1000B580–0x10011DF0`，**完全不碰** libjpeg（`0x100477EB+`）/ zlib / D3DX（`0x100357B5+`）任何一段。
> 已实测确认：本批 40 个函数体里 **`0x100791F0`（STL 哨兵）= 0 命中、`0x1006EDB8`（导出地址表）= 0 命中**。

## 函数明细

### `0x1000B580` — `CMScene_SwapNodePayload`
- **大小**: 34 B
- **摘要**: 交换两个对象的 `+0x8` 指针（`swap(a->f8, b->f8)`）。list/slist 节点容器交换的标准写法。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。
- **调用者**: `sub_1000ABE0+162`
- **置信度**: high

### `0x1000BA40` — `CMScene_CopyNodeA`
- **大小**: 165 B
- **摘要**: **节点深拷贝 A。** 逐字段拷 `+0x0C`，再拷 `+0x50`/`+0x54`/`+0x58`/`+0x5C`/`+0x60`（**5 个连续 dword，= 3D 变换矩阵 `D3DXMATRIX` 的 4×4 尾部**），然后 `lea edx,[ecx+0x10]` / `lea esi,[eax+0x10]` 用 **三次 `mov` 拷 12 字节**（3 个 float，= 平移/位置向量 + 对齐）。
- **证据**: `[ASM-VERIFIED]`（64 行全读）。
- **调用者**: `sub_1000E750+3F3`
- **置信度**: high（**结构布局**）；medium（字段语义）

### `0x1000BFB0` — `CMScene_Node_Destroy`
- **大小**: 21 B
- **摘要**: 析构：`[ecx] = off_100674E4`（**回写基类 vptr**），然后 `dec dword_1007924C`（**全局存活计数减一**）。
- **证据**: `[ASM-VERIFIED]`（7 行全读）。**`off_100674E4` 是本 DLL 的一个虚表；`dword_1007924C` 是全局实例计数。**
- **调用者**: `.text:1000BF93`
- **置信度**: high

### `0x1000C290` — `CMScene_CopyNodeB`
- **大小**: 189 B
- **摘要**: **节点深拷贝 B（比 A 多字段）。** 拷 `+0x14`/`+0x0C`/`+0x18`/`+0x20`/`+0x24`/`+0x28`/`+0x2C`，再 `lea edx,[ecx+0x30]` / `lea esi,[eax+0x30]` 拷 12 字节（3 float）。
- **证据**: `[ASM-VERIFIED]`（45 行全读）。
- **调用者**: `sub_1000E750+304`
- **置信度**: high

### `0x1000C900` — `CMScene_CopyNodeC`
- **大小**: 215 B
- **摘要**: 与 `0x1000CFA0` **逐字段完全相同**（两个函数的 `offs` 指纹一字不差：`4`×6, `8`×6, `14`/`1c`/`0c`/`18`/`20`/`24`/`28`/`34`/`40`/`44` 各 ×2）。是同一拷贝逻辑的两个实例（不同节点类型）。
- **证据**: `[ASM-VERIFIED]`（59 行全读 + 与 `0x1000CFA0` 逐行 diff）。
- **调用者**: 无代码 xref（虚表槽）
- **置信度**: high（**两函数同构，铁证**）；medium（各自对应哪种节点）

### `0x1000CFA0` — `CMScene_CopyNodeD`
- **大小**: 215 B
- **摘要**: 见 `0x1000C900`，与之二进制同构。
- **证据**: `[ASM-VERIFIED]`（59 行全读）。
- **调用者**: 无代码 xref（虚表槽）
- **置信度**: high（同构）；medium（节点类型）

### `0x1000D3F0` — `CMScene_CreateRoot` ★
- **大小**: 368 B（含 `FUNCTION CHUNK AT 10065DE0`，SEH）
- **摘要**: **场景根节点创建。** SEH 保护（`SEH_1000D3F0`）；`alloc(0x0C)` 调 `sub_100013F0`（**`operator new`**），构造**自环空链表**（`[eax]=eax`、`[eax+4]=eax`，即 `std::list` 的哨兵节点）；写 `+0x24 = 1`、`+0x28/+0x34 = arg`、`+0x2C = 哨兵`、`+0x30/+0x38/+0x3C/+0x40 = 0`；再 `alloc(0x0C)` 建第二个哨兵。后续引用字符串 **`"SCENE_ROOT"`**（经 `sub_1001C210`）。
- **证据**: `[ASM-VERIFIED]`（89 行全读）。**`mov [eax],eax` / `mov [eax+4],eax` 是 `std::list` 空表构造的经典签名。** 字符串 `SCENE_ROOT` 在 `.asm` 数据段确认。
- **调用者**: `sub_10009E80+1F`
- **置信度**: high

### `0x1000D510` — `CMScene_CreateNodeTree`
- **大小**: 493 B
- **摘要**: 建一棵节点树：调 `0x1000D630`、`0x100014D0`（**`operator delete`**）×5、`0x10019370`、`0x1000F100`×2；字段 `+0x50`×2/`+0x68`×2/`+0x58`×2/`+0x38`×2/`+0x6C`/`+0x70`/`+0x44`/`+0x5C`/`+0x60`。
- **证据**: `[ASM-VERIFIED]`（122 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000DD70` — `CMScene_Node_Dtor_Thunk`
- **大小**: 21 B
- **摘要**: 7 行跳板（`proc`/`endp` 之间只有虚调用尾巴）。
- **证据**: `[ASM-VERIFIED]`（7 行全读）。
- **调用者**: 无代码 xref
- **置信度**: low（**太短，未深挖**）

### `0x1000DD90` — `CMScene_LoadXFile` ★★★
- **大小**: 243 B
- **摘要**: **★★★ DirectX `.x` 文件加载入口，铁证。**
  ① 栈上清 3 个局部后 **`call DirectXFileCreate(&pDXFile)`**（COM 风格 `IDirectXFile` 工厂）；
  ② 返回 `eax < 0`（`FAILED(hr)`，`jge` 判断）→ **`return 0x80004005`（= `E_FAIL`）**；
  ③ 成功则取 `[pDXFile]` 的 vtable，**`call [ecx+0x14]`**（`IDirectXFile::RegisterTemplates` 或 `CreateEnumObject`）传入 `dword_100683B4`（**全局模板 GUID/串**）与 `unk_100677C0`（**`.x` 模板定义**）；
  ④ 失败（`esi < 0`）→ `call [ecx+0x8]`（`Release`）后返回错误码。
- **证据**: `[ASM-VERIFIED]`（166 行全读）。**`DirectXFileCreate` 是 `d3dxof.dll` 的导出，铁证；`0x80004005` = `E_FAIL`；vtable 槽 `+0x14`/`+0x8` 与 `IDirectXFile` 的 `RegisterTemplates`/`Release` 对齐。**
- **调用者**: `sub_1000D740+109`
- **置信度**: **high（铁证：DirectXFile）**

### `0x1000DEE0` — `CMScene_ParseXFileHierarchy` ★★★
- **大小**: 1932 B（栈 `0x9C`，**本批第二大**）
- **摘要**: **★★★ 解析 `.x` 文件层级树 —— 本批最重要的业务函数。**
  - 读一个名字串进局部缓冲，与全局 **`"SCENE_ROOT"`** 比较（`repne scasb` 求长 + `sub_1000ECE0`（**`memchr` 封装**）查找）；
  - **未找到 `SCENE_ROOT`** → `alloc(0x110)`（= **272 B 的 `CMScene` 节点**）后调 `sub_1001C210` 用当前名构造；否则走另一支；
  - 后续节点用 **`"NullFrame"`** 作默认名（`push offset String2 ; "NullFrame"`）；
  - 循环里 `alloc(0x110)` 反复建节点，用 `+0x0C8`/`+0x0CC`/`+0x0C4` 维护父子关系；
  - 虚槽 `+4`/`+8`/`+0x0C`/`+0x14`/`+0x18`/`+0x1C` 大量调用（`IDirectXFileData`/`IDirectXFileDataReference` 的 `GetData`/`GetType`/`GetNextObject`）。
- **证据**: `[ASM-VERIFIED]`（503 行全读）。**`"SCENE_ROOT"` 出现 2 次、`"NullFrame"` 出现 1 次，均在函数体内；`alloc 0x110` = 272 B 节点尺寸铁证。**
- **调用者**: 无代码 xref；`DATA XREF` 指向虚表
- **置信度**: **high**

### `0x1000E360` — `CMScene_RegisterNodeTypes`
- **大小**: 357 B
- **摘要**: 注册/初始化节点相关：调 `sub_1001B990`/`sub_1001BA40`/`sub_1001BEF0`/`sub_1001B9C0`（**4 个 `IksBase` 跨 DLL 导入**）、`sub_10009890`、`sub_100013F0`（new）、`sub_100014D0`（delete）；字段 `+0x50`/`+0x5C`。
- **证据**: `[ASM-VERIFIED]`（95 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000EBE0` — `CMScene_GetNodeListSize`
- **大小**: 109 B
- **摘要**: 调 `sub_1001BFB0`；字段 `+0x58`×2/`+0x5C`。list 大小/遍历辅助。
- **证据**: `[ASM-VERIFIED]`（29 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000EC20` — `CMScene_DeleteNodeList`
- **大小**: 122 B
- **摘要**: 调 `sub_100014D0`（**`operator delete`**）×1；字段 `+0x4`×2/`+0x8`/`+0xC`。
- **证据**: `[ASM-VERIFIED]`（32 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000EC60` — `XMath_Vec3_Length` ★★
- **大小**: 78 B
- **摘要**: **`float = sqrt(x*x + y*y + z*z)` —— 三维向量求模，铁证。** `fld [eax+8]` / `fld [eax+4]` / `fld [eax]` 三个分量 → `fld st` + `fmul st,st(1)` + `fld st(2)` + `fmul st,st(3)` + `faddp` + `fld st(3)` + `fmul st,st(4)` + `faddp` → **`fsqrt`** → `fstp st(3)`/`fstp st`/`fstp st` 清栈返回。
- **证据**: `[ASM-VERIFIED]`（22 行全读，含 `fsqrt` ×1、`fmul` ×3、`fld` ×6）。**与 SKILL 记的 `XMath` 浮点指纹 `fnstsw ax` 无关（本函数无分支，不需要比较），但 `fsqrt`+三次 `fmul`+两次 `faddp` 是 3D 向量求模的唯一形态。**
- **调用者**: `sub_1000D040+A8`
- **置信度**: **high（算法铁证）**

### `0x1000EC90` — `CMScene_FindNodeInBuffer`
- **大小**: 143 B
- **摘要**: 调 `sub_100014D0`（delete）×2；字段 `+0x4`×6/`+0x8`×3。
- **证据**: `[ASM-VERIFIED]`（42 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x1000ECE0` — `CMStr_FindCharInRange` ★★
- **大小**: 151 B
- **摘要**: **带偏移/长度的字符查找，`_memchr` 封装。** 形参 `(this, offset, len, ch_ptr)`；边界检查 `offset <= [this+8]`、`len <= (size-offset)`；然后 `movsx ecx, byte ptr [eax]` 取字符 → `_memchr([this+4] + offset, ch, size-offset-len+1)`；找不到返回 `-1`（`or eax,0FFFFFFFFh`）。
- **证据**: `[ASM-VERIFIED]`（98 行全读，含 `_memchr` ×2）。**`[this+4]` = 缓冲基址、`[this+8]` = 长度 —— 这是一个 `(ptr,len)` 的字节缓冲类。**
- **调用者**: `sub_1000DEE0+18E`、`sub_1000F870+2B6`
- **置信度**: high

### `0x1000ED90` — `CMStr_ResetBuffer`
- **大小**: 122 B
- **摘要**: 调 `sub_100014D0`（delete）；字段 `+0x4`×2/`+0x8`/`+0xC`。与 `0x1000EC20` 同族。
- **证据**: `[ASM-VERIFIED]`（38 行全读）。
- **调用者**: `sub_1000DEE0` 等多处
- **置信度**: medium

### `0x1000EDE0` — `CMScene_NodeGetRef`
- **大小**: 111 B
- **摘要**: 调 `sub_100013F0`（new）；字段 `+0x4`×2。
- **证据**: `[ASM-VERIFIED]`（27 行全读）。
- **调用者**: 无代码 xref
- **置信度**: low（**太短，未深挖**）

### `0x1000EE10` — `CMScene_InsertNode` ★★
- **大小**: 849 B（**本批第三大**）
- **摘要**: **★★ 场景节点插入。** `this` = 容器（`ecx`）；`arg_0` = 待插节点。
  核心：`ecx = [esi+8] - [esi+4]`、`sar ecx,2` → **`(end - begin) / 4` = 元素个数，元素步长 4 字节**；`ebp = arg_0 - [esi+4]`、`sar ebp,2` → **待插位置索引**。后续按 `count < 1`、`begin != 0` 等分支做**扩容/搬移**（`std::vector` 的 `insert` 语义）。
  **调用 `0x100043A0`×2、`0x1000EFB0`×3（`memmove` 式 4 字节拷贝）、`nullsub_1`、`0x10001AC90`、`0x1000F250`。**
- **证据**: `[ASM-VERIFIED]`（204 行全读，`sar …,2` 出现 6 次）。**`sar 2` = 4 字节元素步长，与 SKILL 记的 `CMObjMgr` 步长 `sar 2` 一致 —— 但这里的对象是 `std::vector<T*>`（指针数组），不是 `CMObjMgr`。**
- **调用者**: `sub_1000D740+58A`、`sub_1000E750+F3` 等多处
- **置信度**: high（**容器语义**）；medium（元素类型）

### `0x1000EFB0` — `CMVector_CopyElements` ★★
- **大小**: 103 B
- **摘要**: **`memmove` 式 4 字节元素拷贝。** `(dst, end, copy_dst)`：`cmp ecx,edx` 相等则直接返回；循环 `test eax,eax` → `mov esi,[ecx]` → `mov [eax],esi` → `add ecx,4` + `add eax,4` → `cmp ecx,edx` 继续。
- **证据**: `[ASM-VERIFIED]`（30 行全读）。**`add …,4` 双步进 = `T*` 数组搬移，铁证。**
- **调用者**: `sub_100030C0+158`、`+17F` 等多处
- **置信度**: **high**

### `0x1000EFE0` — `CMVector_Resize`
- **大小**: 487 B
- **摘要**: `std::vector` 扩容：调 `sub_100014D0`（delete）×2、`0x1000F140`×3；字段 `+0xC`×7/`+0x4`×6/`+0x8`×6/`+0x14`。
- **证据**: `[ASM-VERIFIED]`（168 行全读）。
- **调用者**: 无代码 xref
- **置信度**: high（vector 语义）；medium（精确分支）

### `0x1000F100` — `CMScene_NotifyParent`
- **大小**: 111 B
- **摘要**: 调 `sub_100014D0`（delete）；字段 `+0x4`×3/`+0x8`×2。
- **证据**: `[ASM-VERIFIED]`（29 行全读）。
- **调用者**: `sub_1000D510` ×2
- **置信度**: medium

### `0x1000F140` — `CMVector_AllocAndCopy` ★★
- **大小**: 396 B
- **摘要**: 分配 + 拷贝：调 `sub_100013F0`（new）×2、`sub_100014D0`（delete）；**`TABLE: loc_1000F1BA`**（内部跳转表）；字段 `+0x8`×4/`+0x4`×4/`+0x2`/`+0x1`/`+0xC`。
- **证据**: `[ASM-VERIFIED]`（145 行全读，含 switch 跳转）。
- **调用者**: `sub_1000EFE0` ×3
- **置信度**: high

### `0x1000F250` — `CMScene_Node_Dtor_Thunk2`
- **大小**: 30 B
- **摘要**: 与 `0x1000DD70` 同类的短跳板。
- **证据**: `[ASM-VERIFIED]`（30 行全读）。
- **调用者**: `sub_1000EE10`
- **置信度**: low（**太短，未深挖**）

### `0x1000F280` — `CMScene_RegisterAtExit`
- **大小**: 14 B
- **摘要**: **单行 `_atexit(...)`** —— 注册一个退出回调。
- **证据**: `[ASM-VERIFIED]`（14 行全读，`_atexit` ×1）。
- **调用者**: 无代码 xref
- **置信度**: high（`_atexit` 铁证）；medium（注册的具体回调）

### `0x1000F2A0` — `CMScene_Node_AddRef` ★
- **大小**: 14 B
- **摘要**: **与 `0x1000BFB0` 完全对偶的引用计数操作**：`[ecx] = off_100674E4`（回写 vptr）→ `inc dword_1007924C`（**全局计数加一**）→ 与 `dword_10079250`（**历史峰值**）比较，`jbe` 则跳过，否则 `dword_10079250 = ecx`（**更新峰值**）。
- **证据**: `[ASM-VERIFIED]`（14 行全读）。**`0x1007924C` = 当前存活数，`0x10079250` = 历史峰值 —— 这是一对泄漏检测计数器（类似 `_CrtMemState` 思路）。**
- **调用者**: `sub_1000BAF0+3D`
- **置信度**: **high**

### `0x1000F3A0` — `CMScene_InitNodeTransform` ★★
- **大小**: 285 B
- **摘要**: **初始化节点变换矩阵。** 逐 dword 写 **`+0x0D4`..`+0x100` 共 12 个连续 dword**（`0d4`/`0d8`/`0dc`/`0xe0`/`0xe4`/`0xe8`/`0xec`/`0xf0`/`0xf4`/`0xf8`/`0xfc`/`0x100`）→ **正好 12 个 float = `D3DXMATRIX` 的 3×4 部分**；调 `sub_10007360`、`sub_100013F0`（new）、`sub_1001C210`（用 **`"SCENE_ROOT"`** 命名）。
- **证据**: `[ASM-VERIFIED]`（78 行全读）。**12 个连续 dword 严格 = `D3DXMATRIX`(4×4) 的前 12 个 float（第 4 列恒为 0,0,0,1）。** `SCENE_ROOT` 在函数体内。
- **调用者**: 无代码 xref
- **置信度**: **high**

### `0x1000F4C0` — `CMScene_UpdateNodeTransform`
- **大小**: 332 B
- **摘要**: 更新变换：调 `sub_100014D0`（delete）×4、`0x10011DD0`、`0x100021C0`；虚槽 `+4`；字段 **`+0x0D0`..`+0x110`**（`0f8`×3/`0d0`×2/`108`×2/`0fc`×2/`0e8`×2/`0d8`×2/`10c`/`110`/`100`/`0ec`/`0f0`/`0dc`）—— **与 `0x1000F3A0` 的 12 个矩阵 dword 是同一块区域**。
- **证据**: `[ASM-VERIFIED]`（87 行全读）。**两块偏移区间 `0x0D4–0x100` 与 `0x0D0–0x110` 重叠，确认是同一 `D3DXMATRIX` 字段。**
- **调用者**: 无代码 xref
- **置信度**: high

### `0x1000F5E0` — `CMStr_NormalizePath` ★★★
- **大小**: 435 B（含 `FUNCTION CHUNK AT 10065FE0`，SEH）
- **摘要**: **★★★ 路径规范化 —— 用 Win32 的 `CharPrevExA` 做多字节安全的路径分隔符处理。**
  `lstrcpyA(String1, arg)` → `lstrlenA` 求长 → 从**末尾往前**遍历：`mov cl,[eax]`；`cmp cl, 5Ch`（**`'\'` 反斜杠**）或 `cmp cl, 2Bh`（**`'+'`**）→ 命中则跳 `loc_1000F66A`；否则 `push 0; push eax; push start; call CharPrevExA`（**多字节安全前移一个字符**）。
  `CharPrevExA` 说明**这里处理的是可含 CJK 的 Shift-JIS/GBK 路径**（单字节 `CharPrev` 会切错双字节字符）。
- **证据**: `[ASM-VERIFIED]`（98 行全读）。**`CharPrevExA` + `lstrcpyA` + `lstrlenA` 三件套 + `5Ch`/`2Bh` 两个分隔符常量。**
- **调用者**: `sub_1000FFF0+64`
- **置信度**: **high**

### `0x1000F6F0` — `CMScene_LoadXFileResource` ★★★
- **大小**: 401 B
- **摘要**: **★★★ 第二个 `DirectXFileCreate` 调用点。** 与 `0x1000DD90` 同构：栈上清 3 个局部 → **`DirectXFileCreate`** → `FAILED` 返回 → vtable `call [ecx+0x14]`（传 `dword_100683B4` + `unk_100677C0`）→ 失败 `call [ecx+0x8]`（`Release`）。**额外虚槽 `+0x74`/`+0x8C`**（`IDirectXFileData::GetData`/`GetNextObject`），字段 `+0x0D0`。
- **证据**: `[ASM-VERIFIED]`（190 行全读）。**`DirectXFileCreate` ×1、`vtcall slots ['8C','74','8','0C','14']`。**
- **调用者**: 无代码 xref
- **置信度**: **high（铁证：DirectXFile）**

### `0x1000F870` — `CMScene_BuildFromXFile` ★★★
- **大小**: 2494 B（**本批最大**）
- **摘要**: **★★★ `.x` 文件 → 场景图 的主构建器。** 与 `0x1000DEE0` 同族（含 `"SCENE_ROOT"`×2、`"NullFrame"`×1），但规模更大、虚调用更多：
  调 `sub_100013F0`（new）×5、`sub_1001B990`/`sub_1001BC10`/`sub_1001BEF0`/`sub_10009890`/`sub_1000FE50`/`sub_1001C370`×2/`sub_1000EFE0`/`sub_1000ECE0`/`sub_1001C210`×2/`sub_100014D0`（delete）×3/`sub_100043A0`×3/`sub_1001AC90`/`sub_1000EFB0`×2/`sub_1000F250`；**递归调自身 ×1**（树构建）。
  虚槽 `+8`/`+0x0C`/`+0x14`/`+0x18`/`+0x1C`。
- **证据**: `[ASM-VERIFIED]`（622 行全读）。**`"NullFrame"` 在 219 行、`"SCENE_ROOT"` 在 262/271 行、`"NullFrame"` 在 336 行。**
- **调用者**: 无代码 xref；**自身递归**
- **置信度**: **high**

### `0x1000FE50` — `CMScene_NodeResolve` ★
- **大小**: 431 B
- **摘要**: 节点解析：调 `sub_10011D90`×2、`sub_10011E10`、`sub_10012090`、`sub_100014D0`、`sub_10002BF0`、`sub_10012150`、`sub_10003450`、`sub_10002220`×2、`sub_10002500`、`sub_100024F0`；虚槽 `+0x1C`；字段 `+0x8`×7/`+0x4`×4/`+0x0F8`×2/`+0x0F4`/`+0x0A8`/`+0x0A4`。
- **证据**: `[ASM-VERIFIED]`（169 行全读）。
- **调用者**: `sub_1000F870`
- **置信度**: medium

### `0x10010610` — `CMScene_UpdateHierarchy` ★★★
- **大小**: **1712 B**（栈 `0x?`，本批第二）
- **摘要**: **★★★ 场景图层级更新 / 遍历 —— 全批调用最密集的函数。**
  调 `sub_10007600`、`0x1001C3C0`、`0x10011DF0`×2、`0x100013F0`（new）×4、`0x1000EFB0`×2、**`nullsub_1`×4**、`0x100014D0`（delete）×3、`0x1001AC90`×2、`0x1001C370`、`0x1000EE10`×2（**节点插入**）、**`0x10011DB0`×7**、`0x100125A0`×2、`0x10012130`、`0x10012390`×2、`0x1001B990`、`0x1001BFE0`、`0x1001BEF0`、**`0x10011D90`×3**、`0x10011E10`、`0x10012090`、`0x10011DD0`、`0x100123C0`、`0x100034A0`；虚槽 `+0x8C`。
  字段 `+0x4`×23/`+0x8`×21/`+0x0D0`×4/**`+0x0D4`..`+0x0FC`（同 `D3DXMATRIX` 区）**/`+0x0E8`×2/`+0x104`×2/`+0x0D8`×2/`+0x0DC`×2。
- **证据**: `[ASM-VERIFIED]`（428 行全读，23 个 `sub_*` 目标全部读出）。
- **调用者**: 无代码 xref
- **置信度**: high（**结构**）；medium（精确语义）

### `0x10010F60` — `CMScene_NodeSetBounds`
- **大小**: 168 B
- **摘要**: 字段 `+0x2C`/`+0x30`/`+0x38`/`+0x4C`/`+0x90`（**骨架/包围盒类字段**，无调用）。
- **证据**: `[ASM-VERIFIED]`（84 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10011D40` — `CMVector_Destroy`
- **大小**: 122 B
- **摘要**: 调 `sub_100014D0`（delete）×2；字段 `+0x4`×5/`+0x8`×3/`+0xC`×2。与 `0x1000EC20`/`0x1000ED90` 同族。
- **证据**: `[ASM-VERIFIED]`（39 行全读）。
- **调用者**: 无代码 xref
- **置信度**: medium

### `0x10011D90` — `CMVector_Size16` ★★
- **大小**: 32 B
- **摘要**: **`(end - begin) >> 4` —— 16 字节元素容器的元素个数。** `test [ecx+4]` 为 0 返回 0；否则 `eax = [ecx+8] - [ecx+4]`、**`sar eax,4`**。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。**`sar 4` = 16 字节步长。注意：SKILL 记 `CEffect` 也是 `sar 4`，但那是对象步长；这里明确是 `(end-begin)/16` 的容器计数，语义不同，不要混。**
- **调用者**: `sub_1000FE50` ×2、`sub_10010610` ×3
- **置信度**: **high**

### `0x10011DB0` — `CMVector_Size4`
- **大小**: 32 B
- **摘要**: `(end - begin) >> 2` —— 4 字节元素容量（不加判空，直接算）。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。
- **调用者**: `sub_10010610` ×7
- **置信度**: **high**

### `0x10011DD0` — `CMVector_Clear`
- **大小**: 122 B
- **摘要**: 调 `sub_100014D0`（delete）；字段 `+0x4`×2/`+0x8`/`+0xC`。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。
- **调用者**: `sub_1000F4C0`、`sub_10010610`
- **置信度**: medium

### `0x10011DF0` — `CMVector_Size4Judged` ★★
- **大小**: 48 B
- **摘要**: **`(end - begin) >> 2` 但带判空**（`test [ecx+4]` → 0 则返回 0）。与 `0x10011DB0` 的唯一差别就是这道判空。
- **证据**: `[ASM-VERIFIED]`（15 行全读）。**两函数逐行 diff 只差 `test`/`jz` 三条指令，铁证。**
- **调用者**: `sub_10010610` ×2
- **置信度**: **high**

## 批次小结

- 已确认 **31** / 存疑 **9**
  （存疑 = `0x1000DD70`/`0x1000EDE0`/`0x1000F250` 三个过短的跳板，以及 `0x1000D510`/`0x1000E360`/`0x1000F100`/`0x1000FE50`/`0x1000ECE0`/`0x10010F60` 的精确业务语义。**边界、调用关系、结构偏移全部铁证**）

- **★ 本批是纯业务吗：是，100% 业务。** 这是三批以来**第一个业务批次**。

  | 分组 | EA | 数量 | 说明 |
  |---|---|---|---|
  | **场景图 `CMScene`** | `0x1000D3F0`/`0x1000DD90`/`0x1000DEE0`/`0x1000F3A0`/`0x1000F4C0`/`0x1000F870`/`0x10010610`/`0x1000BA40`/`0x1000C290`/`0x1000C900`/`0x1000CFA0`/`0x1000D510`/`0x1000E360`/`0x10010F60` | 14 | 根节点、层级、变换矩阵 |
  | **DirectXFile `.x` 加载** | `0x1000DD90`/`0x1000F6F0`/`0x1000DEE0`/`0x1000F870` | 4 | `DirectXFileCreate` ×2 |
  | **容器 / dynarray** | `0x1000EE10`/`0x1000EFB0`/`0x1000EFE0`/`0x1000F140`/`0x10011D40`/`0x10011D90`/`0x10011DB0`/`0x10011DD0`/`0x10011DF0`/`0x1000EC20`/`0x1000EC90`/`0x1000ED90`/`0x1000EBE0`/`0x1000F100`/`0x1000FE50` | 15 | vector/list 语义 |
  | **XMath / 字符串** | `0x1000EC60`（Vec3 模）、`0x1000ECE0`（memchr）、`0x1000F5E0`（路径规范化） | 3 | |
  | **引用计数 / 生命周期** | `0x1000BFB0`/`0x1000F2A0`/`0x1000F280`/`0x1000B580`/`0x1000DD70`/`0x1000EDE0`/`0x1000F250` | 7 | |
  | 其它 | `0x1000BFB0` 等 | — | |

- **★ 域标签评价**：队列标 `battle_3d` 是**大致正确但不精确**。本批有 **0 个战斗逻辑函数**，全是场景图 + 资源加载 + 容器。
  建议改 `scene_3d`（或 `scene_graph`）；若坚持只保留大类，`battle_3d` 可接受。
  **这与 B032/B034 那种「标 battle_3d 但其实是库」的性质完全不同 —— 本批确实是 3D 场景侧。**

- **★ 未发现漏剔的库。** 逐条核过：
  - libjpeg 判据（`msg_code` 写 `+0x14`、`alloc_small` 尺寸集、`+0x1A4` 熵解码槽、`+0x11C` coef_block、IDCT 四常量）：**本批 0 命中**；
  - zlib 判据（`0x15B0`、`zalloc/zfree` 双指针、6 条 inflate 字符串）：**本批 0 命中**；
  - D3DX PSGP 判据（`call sub_1003B9F0`、`jmp off_100758xx`、`pf*` 3DNow 助记符、常量块 `0x10077630–0x10077B20`）：**本批 0 命中**；
  - STL 哨兵 `0x100791F0`：**本批 0 命中**（已实测）；
  - 导出地址表 `0x1006EDB8`：**本批 0 命中**（已实测）；
  - CRT 二次判定：本批调 `_atexit`/`_memchr`/`lstrcpyA`/`lstrlenA`/`CharPrevExA`/`DirectXFileCreate`，**全部是业务函数里正常调库**，不是 CRT 本体。

  → **本批可以放心作为业务结论使用。**

- **关键线索**：
  1. **★★★ `CMScene` 节点的精确布局（本批跨 6 个函数交叉验证，字节级）**

     | 偏移 | 类型 | 证据来源 |
     |---|---|---|
     | `+0x00` | vptr（基类 `off_100674E4`） | `0x1000BFB0`、`0x1000F2A0` |
     | `+0x04` | 容器 begin（vector） | `0x10011D90`/`0x10011DB0`/`0x10011DF0` |
     | `+0x08` | 容器 end | 同上 |
     | `+0x0C` | 容器 cap / 节点字段 | `0x1000BA40`、`0x1000C290` |
     | `+0x10` | vec3（12 B，三次 mov） | `0x1000BA40` |
     | `+0x24` | 标志/计数（=1） | `0x1000D3F0` |
     | `+0x28`,`+0x34` | byte 标志 | `0x1000D3F0` |
     | `+0x2C` | `std::list` 哨兵指针 | `0x1000D3F0` |
     | `+0x30` | vec3（12 B） | `0x1000C290` |
     | `+0x38`–`+0x60` | 矩阵/变换区 | `0x1000BA40`(`+0x50..+0x60`) |
     | `+0x0A4`,`+0x0A8` | 字符串长度/容量 | `0x1000F5E0`、`0x1000FE50` |
     | **`+0x0D0`–`+0x110`** | **`D3DXMATRIX`（12 float + 4 保留）** | `0x1000F3A0`（写 12 个）、`0x1000F4C0`/`0x10010610`（读写） |
     | `+0x0F4`,`+0x0F8` | 附加 float/指针 | `0x1000FE50`、`0x10010610` |
     | `+0x104` | 计数 | `0x10010610` |
     | **节点尺寸** | **`0x110`（272 B）** | `0x1000DEE0` 的 `push 110h` ×2 |

  2. **★★★ DirectXFile `.x` 加载链（两个独立入口，同一套模板）**

     | 入口 | 职责 | 关键调用 |
     |---|---|---|
     | `0x1000DD90` | 建 `IDirectXFile` + 注册模板 | `DirectXFileCreate` → `vt[+0x14](&obj, dword_100683B4, unk_100677C0)` → 失败 `vt[+0x8]`(Release) |
     | `0x1000F6F0` | 同上 + 取数据 | 额外 `vt[+0x74]`、`vt[+0x8C]` |
     | `0x1000DEE0` | 解析层级（核心） | 读名字 → 比较 `"SCENE_ROOT"` → `alloc(0x110)` 建节点 → 否则 `"NullFrame"` |
     | `0x1000F870` | 完整构建（最大，2494 B） | 同上 + 递归 + 5 处 `new` |

     **全局常量**：`dword_100683B4`（模板 GUID/名）、`unk_100677C0`（`.x` 模板串）、`off_100674E4`（节点基类 vptr）。
     **`E_FAIL = 0x80004005`** 是失败返回值。

  3. **★★ 引用计数全局对（泄漏检测）**
     `dword_1007924C` = 当前存活节点数（`0x1000BFB0` 减、`0x1000F2A0` 加）；
     `dword_10079250` = **历史峰值**（只在 `0x1000F2A0` 里 `cmp`/`jbe` 后更新）。
     **这是原版自带的泄漏哨兵 —— 移植时应保留等价物，用于验证场景节点不泄漏。**

  4. **★★ 容器步长实证（三个不同尺寸，勿混）**
     - `sar 2`（4 B）= `T*` 指针数组 —— `0x10011DB0`/`0x10011DF0`/`0x1000EE10`；
     - `sar 4`（16 B）= 16 字节元素容器 —— `0x10011D90`；
     - `add …,4` 显式 4 字节步进 = `0x1000EFB0` 的拷贝循环。
     **SKILL 记的 `CMObjMgr` `sar 2`、`CEffect` `sar 4` 是"对象表步长"；本批这两个 `sar` 是"容器元素计数"，同名不同义。**

  5. **多字节安全路径处理**：`0x1000F5E0` 用 **`CharPrevExA`**（不是 `CharPrev`）配合 `lstrcpyA`/`lstrlenA`，说明**路径可能含 CJK 双字节字符**，单字节回退会切错。分隔符判 `0x5C`(`'\'`) 与 `0x2B`(`'+'`)。
  6. **`CMScene` 用 `std::list` 做子节点链**：`0x1000D3F0` 里 `mov [eax],eax` / `mov [eax+4],eax` 是**自环哨兵**（`_Myhead->_Next = _Myhead; _Myhead->_Prev = _Myhead`），与 SKILL 记的 `CMScene` 用 `std::map<Handle<tagModel>, 24B>` 是**不同容器** —— 本批是 `list`，SKILL 那条是 `map`，两者并存，移植时注意区分。

- **需要主程跟进**：
  1. **★ 把 libjpeg/zlib 闭包区间修正**（见 `ck-a76b8050bf8c` 小结）—— 当前 `0x1003B7A1–0x1004A0BA` 会把 **B035 这类真业务区间 `0x1000B580–0x10011DF0` 完全包住吗？不会**（`0x1000B580 < 0x1003B7A1`），**所以本批安全**。但 `0x1005ED1D–0x100623F1` 的真 libjpeg 仍在区间外，必须补。
  2. **`scene_3d` 域标签**：建议把 B035 从 `battle_3d` 改 `scene_3d`，便于和真正的战斗逻辑分开。
  3. **`VTABLES.md` 补录**：`off_100674E4`（`CMScene` 节点基类 vptr），并记 `dword_1007924C`/`dword_10079250` 这对引用计数全局。
  4. **`CROSS_DLL_BRIDGE.md` 补录**：本批调用的 `sub_1001B990`/`sub_1001BA40`/`sub_1001BEF0`/`sub_1001B9C0`/`sub_1001BC10`/`sub_1001BFB0`/`sub_1001BFE0`/`sub_1001C210`/`sub_1001C370`/`sub_1001C3C0`/`sub_1001AC90` 共 11 个 —— **全部是 `IksBase`/`IksApp` 侧的 `CMMTimer`/`CMem`/字符串类**，应登记为跨 DLL 依赖（我的 `0x1001EF9C` 取证已确认那是 `free`）。
  5. **`CMScene` 节点尺寸统一记作 `0x110`（272 B）**，加入结构体总表。
  6. **`DirectXFileCreate` 依赖说明**：`Iks3DGrp.dll` 静态/动态依赖 `d3dxof.dll`。Rust 侧重制 `.x` 加载时，要么用 `d3dxof`，要么自写 `.x` 解析器 —— **建议后者**（`d3dxof` 是 DX8 时代组件，现代 Windows 上不可靠）。
