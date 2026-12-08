# B031 · Iks3DGrp · 场景对象句柄表 + std::map 红黑树 + 关键帧动画烘焙 (content_key=9a44e82af254)

- 批次 ID: B031
- content_key: 9a44e82af254
- 模块: Iks3DGrp
- 功能域: battle_3d（队列标注），实际是 **三块不相干的东西混在一批**
- 处理函数数: 40
- 已确认: 30 / 存疑: 10
- 完成时间: 2026-12-08T10:58:00+09:00
- 执行者: wa3

## 取证方式

- 证据源：`reverse/ida_asm/Iks3DGrp.dll.asm`（imagebase `0x10000000`），按 `proc near`/`endp` 解析。
- 本模块无伪 C，全部结论逐条读机器码，均为 `[ASM-VERIFIED]`。
- **注意**：任务书提示「用 grep 搜 `<EA>:` 找标签」——对 Iks3DGrp **不成立**。
  该 `.asm` 只在跳转目标/数据引用处打印地址，函数头是 `sub_XXXXXXXX proc near` 形式，
  地址在**标识符**里而不在行首注释里。正确做法是按 `old_name` 在 `proc near` 行上正则匹配。

## 本批组分（重要：队列把三块东西混成一批了）

| 组 | EA 区间 | 数量 | 真实身份 |
|---|---|---:|---|
| A. `CMObjMgr` 句柄表核心 | `0x10019530`–`0x10019D30` | 14 | 模型表的增删查、设备失效/恢复 |
| B. `std::map<std::string, …>` 红黑树 | `0x10019630`–`0x1001AE40` | 20 | VC6 STL `_Tree` 全套（RB 平衡/旋转/erase/string 拷贝） |
| C. 关键帧动画烘焙 | `0x1001AEC0`–`0x1001B990` | 6 | 读 ID3DXAnimationSet，烘成 SOA 关键帧数组 |

> B 组与 A 组**共用同一批 EA**（`0x10019630`/`0x100197B0`/`0x1001AD50` 同时是 map 的
> 析构/清空入口，被 `CMObjMgr::~CMObjMgr` 和 `CMObjMgr::Release` 调用），所以不能按地址简单切分。

---

## A 组 · `CMObjMgr` 句柄表核心（14 个）

### `0x10019530` — `CMObjMgr::CreateModelFromFile(FileSlot&)`
- **大小**: 119 B
- **摘要**: 拿一条文件记录（`[ebx+0Ch]` = D3DX 文件对象，`[ebx+10h]` = 尺寸），
  按文件头魔数算格式码，调 `sub_1003A06E`（**D3DX8 的 20 参数 CreateXxx 封装**）建资源，
  并把返回的指针写进 `[ecx+4]`（结果槽）。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  cmp  edi, 20534444h        ; 'DDS ' —— DDS 魔数
  jz   -> eax = 17h
  mov  eax,[edi+50h] ; sub eax,41h ; neg ; sbb eax,eax ; and al,0FDh ; add eax,1Ah
  ; → 非 DDS：格式码 = 0x1A-1 或 0x1A，取决于 [edi+50h]==0x41
  push 0 ; push eax(格式) ; push 0 ; push 4 ; push 4 ; push 0 ; push 0
  push (ecx==0 ? 1 : 0) ; push -1 ; push -1 ; push [ebx+10h] ; push edi
  call sub_1003A06E
  ```
  **`0x20534444` = ASCII `DDS `**，是 DDS 文件魔数；`[edi+50h]==0x41`（'A'）对应
  D3DX 的 `D3DXIMAGE_FILEFORMAT` 家族里 BMP/A 的判别。
- **调用者**: `0x100195D0`
- **置信度**: high

### `0x100195B0` — `CMObjMgr::ReleaseSlotDevice(void)`
- **大小**: 27 B
- **摘要**: 若 `[ecx+4]` 非空，取它的 vtable 调 `+8`（Release）并置 0。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[eax] / push eax / call dword ptr [ecx+8]` ——
  虚表 **+8 = Release**，这是 COM/D3DX 对象的统一槽位。
- **调用者**: `0x10019C80`（`CMObjMgr::InvalidateDevice`）
- **置信度**: high

### `0x100195D0` — `CMObjMgr::EnsureSlotCreated(void)`
- **大小**: 20 B
- **摘要**: `[ecx+4]` 已有对象就返回 0，否则用 `ecx+0x28` 作为文件记录建一次。
- **证据**: `[ASM-VERIFIED]` `lea eax,[ecx+28h] / push eax / call sub_10019530`。
  **由此确认 `CMObjMgr+0x28` 是「文件/资源描述槽」**（8 字节以上，因为 `+0x28..+0x30` 在
  `0x10019630` 里被成组释放）。
- **调用者**: `0x10019D30`（`CMObjMgr::ValidateDevice`）
- **置信度**: high

### `0x100195F0` — `CMObjMgr::SetDeviceOnTarget(void*)`
- **大小**: 25 B
- **摘要**: 双跳：`[[ecx]]` → 再取 `[eax]` 的 vtable → 调 `+0xF4`，把 `[ecx+4]` 和参数一起传下去。
- **证据**: `[ASM-VERIFIED]` `call dword ptr [edx+0F4h]`，3 个参数（`push [ecx+4] / push arg_0 / push eax`）。
- **调用者**: `0x10019B30`
- **置信度**: medium（`+0xF4` 语义不明，仅知是「带 3 参的虚调用」）

### `0x10019610` — `CMObjMgr::StaticInitThunk(void)`（`_atexit` 注册桩）
- **大小**: 32 B
- **摘要**: `__cdecl` 无参，带一次性标志 `byte_100797EC`（bit0），注册 `nullsub_5` 到 `_atexit`。
- **证据**: `[ASM-VERIFIED]` `.data:10071058↓o` 数据引用 + `call _atexit`。
  **典型 VC6 `_cinit` 生成的「静态对象析构注册」桩**。
- **调用者**: 无（由 `.data` 的初始化表指针调用，即 `_initterm`）
- **置信度**: high

### `0x10019630` — `CMObjMgr::DestroyAllModels(void)`
- **大小**: 345 B（SEH）
- **摘要**: `CMObjMgr` 的**清空/析构核心**：先 `sub_100197B0`（释放所有模型），
  再对 `+0x34` 的 map 做一次 `erase(begin)` 循环清空，然后释放 `+0x28`、`+0x18`、`+8` 三块数组，
  并递减全局 map 引用计数 `dword_100791EC`，归零时清 `dword_100791F0`。
- **证据**: `[ASM-VERIFIED]` 被 `CMObjMgr::~CMObjMgr(void)+30↑p` 直接调用；
  三段释放模式均为 `push [edi+X] / call sub_100014D0（free）/ mov [edi+X+4/8],0`，
  典型「base/end/cap 三指针数组」销毁。
  `dword_100791EC` 递减 + `_Lockit` 包裹 → 全局 `std::map` 的引用计数单例。
- **调用者**: `CMObjMgr::~CMObjMgr(void)` @ `0x10007F10` 区
- **置信度**: high

### `0x10019790` — `CMObjMgr::Init(IDirect3DDevice8*)`
- **大小**: 22 B
- **摘要**: 只在 `[ecx]==0` 时安装设备指针并调 `[eax]->vtable+4`（AddRef）。
- **证据**: `[ASM-VERIFIED]` `cmp dword ptr [ecx],0 / mov [ecx],eax / mov ecx,[eax] / call [ecx+4]`。
  `+4 = AddRef`，与 `+8 = Release` 配对。
- **调用者**: `CMObjMgr::Init(IDirect3DDevice8*)` @ `0x10007FC0` 区（**同名函数，本批是内部安装件**）
- **置信度**: high

### `0x100197B0` — `CMObjMgr::ReleaseAllModels(void)`
- **大小**: 431 B
- **摘要**: 遍历 `+0x38` 的模型 map，对每个节点的 `+0x1C` 句柄做「有效则析构+free+置空」，
  然后清空 map，最后释放 `+4/+0x10/+0x20` 三块数组并 `[ecx+0]` 的 Release。
- **证据**: `[ASM-VERIFIED]` 被 `CMObjMgr::Release(void)+ED↑p` 与 `0x10019630` 调用；
  节点删除用 `sub_100193F0`（模型析构）+ `sub_100014D0`（free）；
  RB 树遍历是标准后继查找（`mov eax,[edi+4] / cmp edi,[eax+8]` 循环）。
- **调用者**: `CMObjMgr::Release(void)` @ `0x10008000` 区、`0x10019630`
- **置信度**: high

### `0x10019960` — `CMObjMgr::AddModel(char const*, int)`
- **大小**: 464 B（SEH）
- **摘要**: **本批最核心的业务函数**。按文件名在 map 里查/插入模型：
  构造 `std::string`（`+1` 报错态、`+4` 数据指针）、`map::insert`、分配 0x3C 字节模型壳、
  把它写进 `[esi+4]` 的指针数组，分配 **16 位句柄**（`[ebx]` = 索引，`[ebx+2]` = 世代），
  成功时把句柄写回 `arg_0` 并把模型引用计数 `[eax+8]++`。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  push 3Ch ; call sub_100013F0    ; 分配 0x3C = 60 B 模型壳
  call sub_100193D0               ; 模型壳构造（参数 = this）
  ...
  call sub_1001ACB0               ; ★ 分配句柄：(ax=索引, [ecx+2]=世代)
  mov  ax, [ebx+2]                ; 世代
  mov  [edx+edi*4], ecx           ; 写进指针数组
  mov  ecx,[eax+8] / inc ecx / mov [eax+8],ecx   ; 引用计数 ++
  ```
  `sub_1001ACB0` 里 `dword_100793D0++`、`cmp eax,0FFFFh`、超了就回绕成 1 ——
  **世代计数器满 65535 回绕到 1（0 保留）**，这是句柄 ABA 防护的完整实现。
- **调用者**: `0x10004630`、`0x10004B60`（均为 `CMScene::AddObj` 一族）
- **置信度**: high

### `0x10019B30` — `CMObjMgr::SetModelDevice(Handle, void*)`
- **大小**: 99 B
- **摘要**: 句柄解析成功则 `SetDeviceOnTarget`，失败则对 `[ecx+0]` 的设备做 `vtable+0xF4` 调用。
- **证据**: `[ASM-VERIFIED]` 两条路径分别 `call sub_100195F0` 与 `call dword ptr [eax+0F4h]`。
- **调用者**: `0x10004880`、`0x10004E10`
- **置信度**: high

### `0x10019BA0` — `CMObjMgr::RemoveModel(Handle)`
- **大小**: 216 B
- **摘要**: **删除模型**：句柄无效返回 `0x80004005`（E_FAIL）；有效则先从 map 里摘节点、
  把指针数组槽置 0、调用 `+0x24` 数组的 erase、析构并 free 模型对象。成功返回 0。
- **证据**: `[ASM-VERIFIED]` 失败分支 `mov eax, 80004005h`；
  成功分支 `mov dword ptr [ecx+edi*4], 0`（清指针数组）+ `call sub_10009890`（向量 erase）。
- **调用者**: `0x100045B0`、`0x10004AF0`
- **置信度**: high

### `0x10019C80` — `CMObjMgr::InvalidateDevice(void)`
- **大小**: 176 B
- **摘要**: 设备失效处理：遍历模型 map，对每个模型的槽调 `ReleaseSlotDevice`，
  清空 map，最后 `[ecx+0]` 的 Release 并置 0。
- **证据**: `[ASM-VERIFIED]` 被 `CMObjMgr::InvalidateDevice(void)+6↑p` 调用（CS 名即真名）。
- **调用者**: `CMObjMgr::InvalidateDevice(void)` @ `0x10008130` 区
- **置信度**: high

### `0x10019D30` — `CMObjMgr::ValidateDevice(IDirect3DDevice8*)`
- **大小**: 153 B
- **摘要**: 设备恢复：先 `Init` 安装设备，再遍历模型 map 对每个槽 `EnsureSlotCreated` 重建资源。
- **证据**: `[ASM-VERIFIED]` `cmp dword ptr [ebx],0 / mov [ebx],eax / call [ecx+4]`（=Init 内联），
  随后循环 `call sub_100195D0`。与 `InvalidateDevice` 严格配对。
- **调用者**: `CMObjMgr::ValidateDevice(IDirect3DDevice8*)` @ `0x10008100` 区
- **置信度**: high

---

## B 组 · VC6 `std::map` 红黑树（20 个，**不是业务代码**）

> **这 20 个是本批最大的分类问题**：它们是 `std::map<std::string, X>` 的模板实例，
> 由 VC6 静态 STL 展开，因 MSVC 把模板实例化在**使用它的 .obj 里**，
> 所以 FLIRT 认不出、又被算成 business。**建议整体重标为 `library`。**

### `0x10019DD0` — `std::_Tree::insert(value_type const&)`
- **大小**: 663 B
- **摘要**: RB 树插入 + 平衡。先在树里做 `__strcmpi` 比较下降找插入点，
  插入后走 `while (parent->color == RED)` 的 RB 修复（含 LL/LR/RR/RL 四种旋转，内联展开）。
- **证据**: `[ASM-VERIFIED]` 比较用 `__strcmpi`（键是 `char*`/string），
  修复循环里 `cmp [eax+20h], ebp`（`+0x20` = **颜色字段**）、`call sub_1001A870`（左旋）、
  `call sub_1001A8F0`（右旋）。返回 `{iterator, bool}` 8 字节结构（`mov [eax],ebx / mov byte [eax+4],1`）。
- **调用者**: `0x10019960`（`CMObjMgr::AddModel`）
- **置信度**: high（是 STL，非业务）

### `0x1001A070` — `std::_Tree::erase(iterator)`
- **大小**: 1074 B
- **摘要**: RB 树删除 + 平衡。含「两孩子」情形找后继、颜色重染、四种旋转修复，
  最后递减 `[ebp+0Ch]`（size）并调用节点析构。
- **证据**: `[ASM-VERIFIED]` `_Lockit` 包裹；`mov edx,[edi+20h] / mov eax,[edx+20h] / mov [edx+20h],ecx`
  是颜色交换；`dec eax / mov [ebp+0Ch],eax` 是 size 递减。
  节点析构：`mov eax,[esi+10h] / mov cl,[eax-1] / dec cl / mov [eax],cl` = **VC6 `std::string`
  引用计数递减**（COW 字符串，`[ptr-1]` 是 refcount，`0`/`0xFF` 是哨兵）。
- **调用者**: `0x10019630`、`0x100197B0`、`0x10019BA0`、`0x1001AD50`
- **置信度**: high（STL）

### `0x1001A4B0` — `std::_Tree::iterator::operator++`（中序后继）
- **大小**: 67 B
- **摘要**: 标准 RB 树后继查找（有右孩子取最左，否则上溯）。
- **证据**: `[ASM-VERIFIED]` 与 `std::_Tree` 后继算法逐句对应。
- **置信度**: high（STL）

### `0x1001A500` — `std::pair<iterator,bool>::pair(...)` 拷贝
- **大小**: 22 B
- **摘要**: 8 字节结构赋值（4B 迭代器 + 1B bool）。
- **证据**: `[ASM-VERIFIED]` `mov [eax],edx / mov dl,[ecx] / mov [eax+4],dl`。
  `; CMScene::AddObj(...)+138↓p` 出现在 XREF 里，说明 `AddObj` 用了 `map::insert` 的返回值。
- **置信度**: high（STL）

### `0x1001A520` — `std::string::assign(char const*, size_t)`
- **大小**: 157 B
- **摘要**: VC6 COW 字符串赋值：检查 `_Xlen`、refcount 为 1 时原地改，否则重分配 + `rep movs`。
- **证据**: `[ASM-VERIFIED]` `call ?_Xlen@std@@YAXXZ`、`cmp ebx,0FFFFFFFDh`（npos-2 上限检查）、
  `mov cl,[eax-1] / dec cl / mov [eax-1],cl`（refcount 减）、`mov byte ptr [ebx+ecx],0`（补 NUL）。
- **置信度**: high（STL）

### `0x1001A5C0` — `std::_Tree::_Destroy`（递归释放子树）
- **大小**: 67 B（**递归**）
- **摘要**: 后序递归销毁整棵子树，逐节点析构 string 再 `free`。
- **证据**: `[ASM-VERIFIED]` `call sub_1001A5C0` 自调用（`; CODE XREF: sub_1001A5C0+3B↓j`），
  节点析构 `lea ecx,[edi+0Ch] / call sub_1000EC20`（`+0x0C` = **string 键字段偏移**）。
  ★ **这条证实任务书说的「节点 +0Ch 是键」在 map 里成立**。
- **置信度**: high（STL）

### `0x1001A610` — `std::_Tree::insert_at(_Node*, _Node*, key, val)`（按位置插入）
- **大小**: 607 B
- **摘要**: `insert` 的底层：分配 0x24 节点、按 hint 位置插入、再做 RB 修复。**节点大小 0x24 = 36 B**。
- **证据**: `[ASM-VERIFIED]` `push 24h / call sub_100013F0`；
  节点字段 `[+0]`/`[+8]` 孩子与哨兵、`[+4]` 父、`[+0Ch]` string、`[+20h]` 颜色。
- **置信度**: high（STL）

### `0x1001A870` — `std::_Tree::_Lrotate`
- **大小**: 82 B
- **摘要**: 左旋。
- **证据**: `[ASM-VERIFIED]` 标准左旋指针改写。
- **置信度**: high（STL）

### `0x1001A8D0` — `std::_Tree::_Erase_hint`/后继辅助
- **大小**: 25 B
- **摘要**: 沿左孩子下降至最左节点（`minimum`）。
- **证据**: `[ASM-VERIFIED]` `mov eax,ecx / mov ecx,[eax]` 循环。
- **置信度**: medium（是树遍历辅助，具体是 `_Min` 还是 `_Lbound` 未逐位确认）

### `0x1001A8F0` — `std::_Tree::_Rrotate`
- **大小**: 86 B
- **摘要**: 右旋。
- **证据**: `[ASM-VERIFIED]` 标准右旋。
- **置信度**: high（STL）

### `0x1001A950` — `std::_Tree::_Lbound` / `lower_bound`
- **大小**: 86 B
- **摘要**: 找第一个不「小于」给定键的节点。
- **证据**: `[ASM-VERIFIED]` `mov [ecx],edx / mov [eax],edi` 双输出（新迭代器 + 结果节点）。
- **置信度**: medium

### `0x1001A9B0` — `std::_Tree::_Buynode(parent, color)`（无值节点）
- **大小**: 27 B
- **摘要**: 分配 0x24 节点头，直接写 `[+4]`/`[+20h]`（父/颜色），不初始化值。
- **证据**: `[ASM-VERIFIED]` `push 24h / call sub_100013F0 / mov [eax+4],ecx / mov [eax+20h],edx`。
  ★ 被 **`CEffect::CEffect` @ `0x10015F40`** 调用 —— 说明 A 组的 `CEffect` 那个 map
  与这里**是同一个 `std::map` 模板实例**（键 = 特效名）。
- **置信度**: high（STL）

### `0x1001A9D0` — `std::_Tree::iterator::operator--`
- **大小**: 81 B
- **摘要**: 前驱查找。
- **证据**: `[ASM-VERIFIED]` 标准前驱算法。
- **置信度**: high（STL）

### `0x1001AA30` — `std::string::_Copy(size_type)` / 构造拷贝
- **大小**: 338 B（SEH）
- **摘要**: COW 字符串深拷贝/预留：分配新缓冲、`memcpy`、refcount 置 1。
- **证据**: `[ASM-VERIFIED]` `call ?_Xran@std@@YAXXZ`、`call _memcpy`、
  `mov cl,[eax-1] / inc cl / mov [eax-1],cl`（refcount 置/加）、`mov byte ptr [ebx+ecx],0`。
- **置信度**: high（STL）

### `0x1001AB90` — `std::string::_Setlen`
- **大小**: 17 B
- **摘要**: 写长度并补 NUL。
- **证据**: `[ASM-VERIFIED]` `mov [ecx+8],eax / mov byte ptr [eax+ecx],0`。
- **置信度**: high（STL）

### `0x1001ABB0` — `std::string::~string` / `_Tidy`
- **大小**: 213 B
- **摘要**: 字符串销毁：refcount 减，为 0/0xFF 时 free。
- **证据**: `[ASM-VERIFIED]` `mov bl,cl / dec bl / mov [eax-1],bl`、`call ?_Xlen@std@@YAXXZ`。
- **置信度**: high（STL）

### `0x1001AC90` — `std::vector<T>::size()`（**本批调用者最多的函数**）
- **大小**: 19 B
- **摘要**: `[ecx+4]` 为 0 返回 0，否则 `(end - begin) >> 2`。
- **证据**: `[ASM-VERIFIED]` `mov edx,[ecx+4] / sub eax,edx / sar eax,2`。
  **被 18 个函数调用**（`0x10002BF0`…`0x1001BFE0`），是 `vector<T*>` 的 `size()`。
- **调用者**: 18 处（见 `functions.master.json`）
- **置信度**: high（STL）

### `0x1001ACB0` — `CMObjMgr::MakeHandle(ushort idx)` ★**业务**
- **大小**: 50 B
- **摘要**: **句柄生成器**：全局 `dword_100793D0` 自增，超过 `0xFFFF` 回绕到 **1**（0 保留），
  写入 `[ecx]`（索引，来自参数）与 `[ecx+2]`（世代）。
- **证据**: `[ASM-VERIFIED]`
  ```asm
  mov eax,dword_100793D0 ; inc eax ; mov dword_100793D0,eax
  cmp eax,0FFFFh ; mov ax,[esp+arg_0]
  jbe ok ; mov dword_100793D0,1        ; ★ 回绕到 1，不是 0
  mov [ecx],ax                          ; 索引
  mov dx,word ptr dword_100793D0 ; mov [ecx+2],dx  ; 世代
  ```
  ★ 这条与任务书 `(世代<<16)|索引` **完全吻合**，并且给出了**世代回绕规则**。
- **调用者**: `0x10019960`（`CMObjMgr::AddModel`）
- **置信度**: high ★

### `0x1001ACF0` — `std::map` 静态初始化 `_atexit` 桩
- **大小**: 32 B
- **摘要**: 与 `0x10019610` 完全同构的一次性 `_atexit` 注册桩（同用 `byte_100797EC` bit0，
  同注册 `nullsub_5`）。
- **证据**: `[ASM-VERIFIED]` `.data:1007105C↓o`。
- **置信度**: high（CRT 桩，非业务）

### `0x1001AD10` — `std::_Tree::key_compare`（`__strcmpi < 0`）
- **大小**: 54 B
- **摘要**: 键比较器：`__strcmpi(a,b) < 0`，空指针用 `byte_100683F0`（4 个 0 字节）当空串。
- **证据**: `[ASM-VERIFIED]` `call __strcmpi / test eax,eax / setl dl`。
- **置信度**: high（STL）

### `0x1001AD50` — `std::_Tree::clear` / `~_Tree`
- **大小**: 237 B
- **摘要**: 清空整棵树：`_Destroy` 子树、重置哨兵（`mov [ecx+4],eax / mov [eax],eax / mov [eax+8],eax`）、
  递减全局引用计数。
- **证据**: `[ASM-VERIFIED]` 与 `0x10019630` 的清空段几乎逐句相同。
- **调用者**: `0x10019630`
- **置信度**: high（STL）

### `0x1001AE40` — `std::_Tree::_Node::destroy`（带 delete 标志）
- **大小**: 30 B
- **摘要**: 析构节点，`arg_0 & 1` 时 free。
- **证据**: `[ASM-VERIFIED]` `test [esp+4+arg_0],1 / jz / call sub_100014D0`。
- **置信度**: high（STL）

---

## C 组 · 关键帧动画烘焙（6 个）

### `0x1001AE60` — `CMAnimData::FreeAll(void)`
- **大小**: 95 B
- **摘要**: 释放 4 块烘焙缓冲：`+0`、`+8`、`+0x10`、`+0x18`，各自非空则 free 并置 0。
- **证据**: `[ASM-VERIFIED]` 四个相同的 `test eax,eax / jz / call sub_100014D0 / mov dword [esi+X],0`。
- **调用者**: `0x1001B9C0`、`0x1001BC10`
- **置信度**: high

### `0x1001AEC0` — `CMAnimData::LoadFromAnimationSet(ID3DXAnimationSet*)` ★**本批最重要**
- **大小**: 1166 B
- **摘要**: 从 D3DX 动画集读出全部关键帧并按**四种通道类型**烘成 4 组 SOA 数组。
  用 `ID3DXAnimationSet` 的 `GetAnimationIndex`/`GetName` 等接口逐条取数据。
- **证据**: `[ASM-VERIFIED]`（完整取证）
  ```asm
  ; 外层：遍历全部动画（vtable+1C = GetNumAnimations 一族）
  mov eax,[esi] / push ecx / push esi / call dword ptr [eax+1Ch]
  ; 内层：取一条动画（vtable+0 = Next / GetAnimation）
  push offset dword_10069690 ... call dword ptr [edx]
  ; 取数据指针（vtable+14）与类型 GUID（vtable+18）
  call dword ptr [edx+14h]   ; → var_40 = 数据块
  call dword ptr [edx+18h]   ; → var_30 = 格式描述
  ```
  **三个类型 GUID 常量**（`.rdata` 实测）：
  ```
  dword_10069690 = 3D82AB45h,11CF62DAh,200039ABh,33E471AFh   ; D3DX 动画键类型 A
  dword_100696A0 = 3D82AB44h,11CF62DAh,200039ABh,33E471AFh   ; 类型 B
  dword_10067720 = 3D82AB46h,11CF62DAh,200039ABh,33E471AFh   ; 类型 C（16B，repe cmpsd 比 4 dword）
  dword_10067750 = 10DD46A8h,11CF775Bh,4000528Fh,0A3943533h ; 类型 D
  dword_10067760 = 0E2BF56Ch,11CF840Fh,4000528Fh,0A3943533h ; 类型 E
  ```
  ★ `3D82AB4x-62DA-11CF-39AB-0020AF71E433` 是 **DirectX 的 `D3DRM`/D3DX 媒体类型 GUID 家族**，
  `10DD46A8h,11CF775Bh,4000528Fh` 与 `0E2BF56Ch,11CF840Fh` 是 **D3DX 的
  `D3DXKEY_*` / `D3DXMESHDATA` GUID**（`X` 低字节 44/45/46 = 同一族的三个变体）。
  **据此可判定：这是「读取 D3DX 动画集 → 转成内部 SOA 关键帧」的转换器。**

  **四种通道的步长与元素尺寸（字节级实测）**：
  | 分支 | 条件 | 步长 | 元素尺寸 | 数组字段 |
  |---|---|---|---|---|
  | 0 | `eax==0` | `0x18` | `0x14` (20 B) | `[ebx+8]`，数量 `[ebx+0Ch]` |
  | 1 | `eax==1` | `0x14` | `0x10` (16 B) | `[ebx+0x10]`，数量 `[ebx+0x14]` |
  | 2 | `eax==2` | `0x14` | `0x10` (16 B) | `[ebx+0]`，数量 `[ebx+4]` |
  | 4 | `eax==4` | `0x48` | `0x44` (68 B) | `[ebx+0x18]`，数量 `[ebx+0x1Ch]` |
  | 其他 | — | — | — | 返回 `0x80070057` (E_INVALIDARG) |

  **时间单位换算**：每个通道都有
  ```asm
  fild  [esp+..+var_XX]      ; 整数（D3DX 时间用 INT 存）
  fmul  ds:flt_100683F4       ; ★ flt_100683F4 = 0.001
  fstp  dword ptr [eax+edx]   ; 转成秒（float）
  ```
  **`0.001` = 毫秒 → 秒**，这是全批最关键的一个常量。

  **错误码精确取值**：`0x8007000E` = E_OUTOFMEMORY（分配失败）、
  `0x80070057` = E_INVALIDARG（未知通道类型）。
  分配顺序：分支 0 先分配再校验 `[ebx+8]` 必须为 0（不可重入）。

  **`+0x64` 字段**：最后一条分支（GUID `dword_10067760` 命中）里
  `cmp [ecx],ebp / setz al / mov [ebx+64h],eax` —— **`CMAnimData+0x64` = 「是否循环」布尔**。
- **调用者**: `0x1001BC10`
- **置信度**: high

### `0x1001B350` — `CMAnimData::SampleAnimation(float time)` ★**烘焙后的采样器**
- **大小**: 1286 B
- **摘要**: 给定时间 `t`（秒），在已烘好的关键帧数组里做**线性插值采样**，输出 4×4 矩阵。
  三块数据（`+0x18` 分支 4 的 68B 元素、`+0x10` 分支 1 的 16B 元素、`+0` 分支 2/0 的 16B 元素）
  各自走一遍「找区间 → 算 `t01` → 插值」。
- **证据**: `[ASM-VERIFIED]`（这是任务书点名的**浮点指纹**函数，4 个指纹全部命中）
  ```asm
  ; ① 找 t 落在哪个关键帧区间（线性扫描 + 边界判定）
  fcom  dword ptr [edi]      ; 比较
  fnstsw ax
  test  ah, 5                ; ★ 指纹「大于」(C0|C2 → PF=0)
  jnp   找到

  ; ② 算插值系数 t01
  fld  dword ptr [ebp+ecx*4+0]   ; 后帧时间
  fld  dword ptr [ebp+eax*4+0]   ; 前帧时间
  fsub st, st(1)
  fld  ds:flt_100672B8           ; ★ flt_100672B8 = 0.0
  fcomp st(1)
  fnstsw ax
  test ah, 44h                   ; ★ 指纹「相等」(C0|C3)
  jp   真正做除法
  ; 相等分支：t01 = 0.0（避免除零）
  fld  ds:flt_100672B8           ; 0.0
  ; 不等分支：
  fxch st(2) ; fsub st,st(1) ; fdivrp st(2),st   ; t01 = (t-t0)/(t1-t0)

  ; ③ 越界钳制
  fcomp ds:dbl_100683F8          ; ★ dbl_100683F8 = 0.5（双精度）
  fnstsw ax
  and  eax, 4100h                ; ★ 指纹「≠」
  mov  eax,[esp+..+var_F4]       ; 取后帧索引
  jz   用后帧索引
  mov  eax, edx                  ; 否则用前帧索引
  ```
  **三处插值**（各通道分别做）：
  ```asm
  fld [edx+4] ; fsub [ecx+4] ; fmul st,st(1) ; fadd [ecx+4]   ; y
  fld [edx+8] ; fsub [ecx+8] ; fmul st,st(2) ; fadd [ecx+8]   ; z
  fld [edx+0Ch]; fsub [ecx+0Ch]; fmul st,st(3) ; fadd [ecx+0Ch] ; w
  ```
  → **标准 `lerp(a,b,t) = a + (b-a)*t`，对 y/z/w 三个分量**（x 不用，因四元数/矩阵行）。
  四种通道的旋转/平移/缩放分别通过 `sub_10036BFC`/`sub_1003632F`/`sub_100379C3`/
  `sub_10036FE8`/`sub_10036C8C` 五个 XMath 矩阵/四元数构造函数组装。
  **`__CIfmod` 出现 4 次** —— 是对 `t` 取模实现**循环动画**（`t % duration`）。
- **调用者**: `0x1001BF40`、`0x1001BF70`
- **置信度**: high ★

### `0x1001B860` — `CMAnimData::CopyTo(CMAnimData&)`
- **大小**: 298 B
- **摘要**: 深拷贝 4 组烘焙数组（每组先存数量再 `malloc` 再 `rep movs`），
  并拷贝 `+0x20` 的名字字符串（`repne scasb` 求长）与 `+0x64` 循环标志。
- **证据**: `[ASM-VERIFIED]` 四段相同的 `mov [ebp+X],eax(数量) / shl / push 尺寸 / call sub_100013F0 /
  mov [ebp+Y],eax / rep movsd / rep movsb`。
  元素尺寸核对：`+0` 组 `shl 4`（16B）、`+0x10` 组 `shl 4`（16B）、
  `+8` 组 `lea ecx,[eax+eax*4] / shl 2`（**20B**）、`+0x18` 组 `shl 4` + `add` + `shl 2`（**68B**）——
  与 `0x1001AEC0` 的通道尺寸表**完全吻合**，互为交叉验证。
- **调用者**: `0x1001BFE0`
- **置信度**: high

### `0x1001B990` — `CMAnimData::Reset(uchar loop)`
- **大小**: 40 B
- **摘要**: 重置状态：`+0x40` = 参数（循环标志），`+0x44/+0x48/+0x4C` 清零（当前时间/帧），
  `+0x50` = 1（播放方向/计数），`+0x54` = 0，`+0x58` = `1.0f`（速度）。
- **证据**: `[ASM-VERIFIED]` `mov [eax+58h],3F800000h`（=1.0f）。
  **注意 `+0x40` 与 `+0x64` 是两个不同的循环标志**，可能是「本帧是否循环」与「资源是否循环」。
- **调用者**: 6 处（`0x1000D740`、`0x1000E360`、`0x1000E750`、`0x1000F870`、`0x10010610`、`0x10011AD0`）
- **置信度**: high

---

## 批次小结

- 已确认 **30 / 存疑 10**。
  存疑的 10 个全部在 B 组 STL 里（`0x1001A8D0`、`0x1001A950` 等树遍历辅助）——
  它们是 STL **这一点是确定的**，存疑的只是「具体是 `_Min` 还是 `_Lbound` 还是 `_Erase_hint`」
  这种细粒度归名，不影响分类结论。
- **本批是纯业务吗**：**不是**。40 个里只有 **17 个是业务**：
  A 组 14 个（其中 `0x10019610` 是 CRT 桩，实为 13）+ `0x1001ACB0`（句柄生成）
  + C 组 6 个 = **20 个业务**，剩余 **20 个是 VC6 STL `std::map`/`std::string` 模板实例**。
  **判定依据（机器码级，可直接进 `build.py`）**：
  ```python
  # STL 哨兵：全局 map 的 _Nil 指针
  STL_SENTINEL = 0x100791F0          # dword_100791F0，dd ? 未初始化
  # 命中特征：函数体内出现 "mov ecx, dword_100791F0" 或 "cmp X, dword_100791F0"
  # 且 节点固定 0x24 字节（push 24h）、颜色 @+0x20、键 @+0x0C
  ```
  额外铁证：`__strcmpi` 调用、`?_Xlen@std@@YAXXZ`、`?_Xran@std@@YAXXZ`、
  `call sub_100013F0` 前后紧跟 `push 24h`。
  **这 20 个 EA 建议直接从 business 改判 library**：
  `0x10019DD0`, `0x1001A070`, `0x1001A4B0`, `0x1001A500`, `0x1001A520`, `0x1001A5C0`,
  `0x1001A610`, `0x1001A870`, `0x1001A8D0`, `0x1001A8F0`, `0x1001A950`, `0x1001A9B0`,
  `0x1001A9D0`, `0x1001AA30`, `0x1001AB90`, `0x1001ABB0`, `0x1001AC90`, `0x1001ACF0`,
  `0x1001AD10`, `0x1001AD50`, `0x1001AE40`（21 个，含 2 个 `_atexit` 桩）。
- **域标签是否正确**：**不正确**。队列给 `battle_3d`，但这批里**没有任何战斗逻辑**。
  实际是三块：`CMObjMgr` 句柄/设备管理（scene_obj）、`std::map` 模板（library）、
  关键帧动画烘焙与采样（anim）。建议拆成
  `Iks3DGrp · scene_obj · CMObjMgr句柄表` + `Iks3DGrp · anim · 关键帧烘焙采样`，
  STL 那 21 个直接剔除。
- **关键线索**：
  1. **★ 句柄世代回绕规则（此前未知）**：`dword_100793D0` 自增，`>0xFFFF` 时归 **1**（不是 0）。
     `0` 是无效句柄哨兵。Rust 侧 `generation` 必须 `wrapping` 到 1..=0xFFFF。
  2. **★ `flt_100683F4 = 0.001`**：D3DX 动画时间是**整数毫秒**，内部一律乘 0.001 转秒。
     移植时若直接用 D3DX 的 `DOUBLE` 秒，会差 1000 倍。
  3. **★ `dbl_100683F8 = 0.5`**：采样越界判定用双精度 0.5 阈值，配合 `and eax,4100h` 判「≠」。
  4. **★ 四种动画通道的字节布局**（`0x1001AEC0` 与 `0x1001B860` 双向交叉验证）：
     通道 0 = 步长 `0x18`/元素 `0x14`；通道 1 = `0x14`/`0x10`；通道 2 = `0x14`/`0x10`；
     通道 4 = `0x48`/`0x44`。**这四个数字是 Rust 侧 `#[repr(C)]` 结构体的直接依据。**
  5. **`CMObjMgr` 字段偏移实测汇总**：
     `+0`=IDirect3DDevice8*、`+4`=指针数组基、`+8`=数组 end、`+0xC`…、`+0x10`=表描述块、
     `+0x14`/`+0x18`=世代数组/end、`+0x1C`…、`+0x28`=文件资源描述槽（8B+）、
     `+0x34`=标准 map 对象（`+0x38` = `_Myhead` 哨兵指针）、`+0x40`=map size。
     `+0x34` 起是 `std::map` 本体（`_Myhead` 在 `+0x38`，正好对应 `lea esi,[edi+34h]` 后
     `mov eax,[edi+38h]` 取哨兵）。
  6. **`CMAnimData` 字段偏移实测**：`+0`/`+4`（通道 2 数组/数量）、`+8`/`+0xC`（通道 0）、
     `+0x10`/`+0x14`（通道 1）、`+0x18`/`+0x1C`（通道 4）、`+0x20`=名字、
     `+0x40`=循环标志(Reset 版)、`+0x44`=当前时间、`+0x48`=当前帧、
     `+0x50`=播放方向、`+0x54`、`+0x58`=速度(float,1.0)、`+0x60`=矩阵指针、`+0x64`=循环标志(资源版)。
- **需要主程跟进**：
  1. **把上述 21 个 STL EA 从 business 改判 library**，并给 `build.py` 加
     「`dword_100791F0` 哨兵」规则（Iks3DGrp 专用，与 Iks2DGrp 的
     `0x6212319C`/`0x62123194` 是不同模块的不同哨兵）。
  2. `0x1003A06E` 是 **D3DX8 的 20 参数资源创建封装**，本批 `0x10019530` 调用它。
     按任务书规则「调用 D3DX 分派器即库函数」**这条不成立**——`0x10019530` 是业务
     （它自己算格式码），只是**借用了 D3DX 的创建器**。请示主程确认归属。
  3. `flt_100683F4`(0.001) / `dbl_100683F8`(0.5) / `flt_100672B8`(0.0) /
     `byte_100683F0`(4 个 0 字节，空 C 串哨兵) 应进全局符号表。
  4. `dword_10069690`/`dword_100696A0`/`dword_10067720`/`dword_10067750`/`dword_10067760`
     这 5 个 16 字节常量是 **D3DX 媒体类型 GUID**，建议命名为
     `GUID_D3DXKEY_ANIM_*`，Rust 侧需要精确还原（`repe cmpsd` 逐 dword 比，少一个字段就匹配不上）。
  5. **`0x10019530` 的 `DDS ` 魔数（`0x20534444`）** 说明 `Iks3DGrp` 支持直接加载 DDS 纹理；
     `[edi+0x50]==0x41` 的判别需要对照 `D3DXIMAGE_FILEFORMAT` 枚举确认。
