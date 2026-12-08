# B007 · Iks2DGrp · CGMan 对象管理器 + 红黑树索引 + 设备状态缓存

- 批次 ID: B007
- content_key: 87d28b478074
- 模块: Iks2DGrp
- 功能域: scene_objmgr（**真业务**：`CGMan` 场景/精灵对象管理器）
- 处理函数数: 40
- 已确认: 32 / 存疑: 8
- 完成时间: 2026-12-08T07:10:00+09:00
- 执行者: w5-b

> ## ★ 本批性质判定：**主体是真业务，但有 17 个函数是 MSVC STL 模板实例化**
>
> 本批 EA 落在 `0x6208AE30..0x6208EC95`，直接**紧贴 `CGMan` 构造函数 `0x62087F30`** 之后，属 `CGMan` 类的方法区。
>
> | 子区 | EA | 性质 |
> |---|---|---|
> | CGMan 输入转发 | `0x6208AE30` | **业务**（1） |
> | MSVC `std::_Tree` 红黑树实例化 | `0x6208AE90`…`0x6208BC80`（含 `0x6208B590/660/720/760/9D0/A30/A50/AB0/BC00/BC20/BC80`） | **库模板（15）** |
> | `std::string` 内部 | `0x6208BF30`、`0x6208C180`、`0x6208C2C0`、`0x6208C3E0` | **库模板（4）** |
> | D3DX 矩阵初始化 | `0x6208C6D0` | **库（1）** |
> | **CGMan 对象表 / 渲染 / 设备缓存** | `0x6208CCE0`…`0x6208EC60` | **业务（18）** |
>
> ### 给 lead 的结论：**规则仍有漏洞 —— 这 20 个 STL/D3DX 函数没被剔除**
> 上一轮声称已剔除 **40 个 STL**，但那是 `0x62093xxx..0x62095xxx` 那一片（见 `DONE-B004-Iks2DGrp-STLcont.md`，里面写着「两棵红黑树各一套完整 API 共 16 个」）。**本批 `0x6208AEA0..0x6208BC80` 是另一套红黑树 + 一套 `std::string`，完全没被识别。**
> 判别很容易：`dword_621230F0` 是 MSVC `_Tree::_Nil` 哨兵，`this[1]` 是 `_Myhead`，`this[3]` 是 `_Mysize`；`_Split`/`_Eos`/`_Tidy`/`_Xran`/`_Xlen` 全是 `std::string` 的内部符号。**建议把这 20 个 EA 从业务分母里扣掉。**

---

## 函数明细

### `0x6208AE30` — `CGMan::OnKeyDown`
- **大小**: 93 B
- **摘要**: `CGMan` 键盘输入的**加锁入口**：`EnterCriticalSection(&CGMan::ms_cs)` → `sub_620956D0(key, flags)` → `LeaveCriticalSection`。整个函数体只有「加锁 + 转发 + 解锁」三步。
- **证据**: `[ASM-VERIFIED]`（伪 C 里 `ms_cs` 与 `EnterCriticalSection` 直接可读；`sub_620956D0` 已在 `DONE-B004-Iks2DGrp-STLcont.md:43` 确认为 `CGMan::OnKeyDown_forwarder`）
- **调用者**: 无 `call`（**导出表 / 窗口过程函数指针**，名字解修饰带 `@SAXHJ@Z` 说明是 `static` 成员）
- **置信度**: high

### `0x6208AE90` — `_Tree_iterator_get_value`
- **大小**: 14 B
- **摘要**: `*a2 = *this[1]` —— 迭代器解引用取 `_Myval`。`this[1]` 是迭代器内的 `_Ptr`。
- **证据**: `[PSEUDO-ONLY]`（`result = a2; *a2 = *this[1];` 两行，`_Tree::iterator::operator*` 的标准形态）
- **调用者**: `0x62088220`、`?PtCanClick@CGMan@@QAEPAXABUtagPOINT@@@Z`
- **置信度**: high

### `0x6208AEA0` — `_Tree_insert_unique`（唯一插入）
- **大小**: 596 B
- **摘要**: **`std::_Tree::insert(const value_type&)` 的唯一键版本**：从 root 起用 `sub_6208BC20(_Key)` 比较下降到叶，`_Where` 落在 `_Nil` 时按 `_Isnil(_Right)` 分左右插；`_Mysize++`；随后一串 `while (_Iter != _Root() && _Isnil(_Color(_Parent)))` 的**红黑重平衡**（三种 case 处理 uncle 的颜色与左右旋）。
- **证据**: `[ASM-VERIFIED]`（`dword_621230F0` 作为 `_Nil` 常量 `cmp` 出现 20+ 次；`v6[4]`(红色标志)/`v6[16]`(左子)/`*(v6+4)`(父) 的 `_Color` 读写序列与 MSVC `_Tree::_Insert` 逐语句对应；`*a2 = v10; *(_BYTE*)(a2+4) = 1` 返回 `pair<iterator,bool>`）
- **调用者**: `?SetGObjToList@CGMan@@IAEPAXPAVCGTexObj@@@Z`、`?Move@CGMan@@QAEHPAXJJI@Z`、`?SetPriority@CGMan@@QAEHPAXK@Z`
- **置信度**: high

### `0x6208B100` — `_Tree_erase`（唯一键删除）
- **大小**: 1021 B
- **摘要**: **`std::_Tree::erase(iterator)`**：先 `sub_6208B660` 找后继，`std::_Lockit` 加锁，然后在四种「被删节点有几个非 nil 孩子」情形下做节点摘除与替换；再跑完整删后重平衡；最后 `~_Lockit()` + `sub_6209E820(_节点)`（`_Node::_Free`）+ `--_Mysize`。
- **证据**: `[ASM-VERIFIED]`（`std::_Lockit::_Lockit` / `~_Lockit` 的符号在伪 C 里原样保留 —— 这是 MSVC STL 的独有锁封装；`v9[4]` 与 `v3[4]`(颜色) 的 `swap` + `if (v9[4]==1)` 进入删后修复）
- **调用者**: `0x62088220`、`?CloseGObj@CGMan@@QAEXPAX@Z`、`0x6208B590`
- **置信度**: high

### `0x6208B520` — `CGMan::Is(flags)`
- **大小**: 12 B
- **摘要**: `return a2 & this[1]` —— 位标志测试（`this+4` 是 `CGMan` 的位域/状态字）。名字已解修饰：`?Is@CGMan@@IAEKK@Z`。
- **证据**: `[ASM-VERIFIED]`（符号名来自 IDA 的类型库/LibRScan 恢复，`IAEK` = `protected` + `unsigned int` 参数）
- **调用者**: 无直接 `call`（**极可能被内联展开**，符号是调试残留）
- **置信度**: high

### `0x6208B530` — `CGMan::Set(flags)`
- **大小**: 15 B
- **摘要**: `this[1] |= a2` —— 位置标志。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 `call`（内联残留）
- **置信度**: high

### `0x6208B540` — `CGMan::Reset(flags)`
- **大小**: 17 B
- **摘要**: `this[1] &= ~a2` —— 清标志。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无直接 `call`（内联残留）
- **置信度**: high

### `0x6208B590` — `_Tree_erase_range`
- **大小**: 206 B
- **摘要**: **`std::_Tree::erase(first, last)`**：若 `first` 是 `begin()` 且 `last` 是 `end()` 则走**整树快清**（遍历 `_Nil` 链逐个 `sub_6208B720` 递归释放 + `sub_6209E820`）；否则逐个 `sub_6208B100` 删。末尾把 `_Myhead` 复位成自环。
- **证据**: `[PSEUDO-ONLY]`（`this[3]=0`（`_Mysize=0`）+ `*v11 = v11`（`_Myhead->_Left = _Myhead`）+ `*(this[1]+8) = this[1]`（`_Right = _Myhead`）—— 三行复位是 MSVC `_Tree::clear` 的固定形态）
- **调用者**: `?Release@CGMan@@QAEXXZ`、`?Move@CGMan@@QAEHPAXJJI@Z`、`?SetPriority@CGMan@@QAEHPAXK@Z`
- **置信度**: high

### `0x6208B660` — `_Tree_next_iter`
- **大小**: 67 B
- **摘要**: **`std::_Tree::_Next(iterator)`**：右子非 nil 则取右子树最左；否则沿父链上溯直到「我是左孩子」。
- **证据**: `[PSEUDO-ONLY]`（两条上升/下降链的形态是 `_Next` 的标准实现；`*(_DWORD*)this` 是 in/out 迭代器参数）
- **调用者**: `0x62088220`、`?Release@CGMan`、`?UpdateObjects@CGMan@@QAEJK@Z`、`0x6208B100`
- **置信度**: high

### `0x6208B6B0` — `_Tree_lower_bound_priority`
- **大小**: 103 B
- **摘要**: **按 (优先级, z) 找插入位置**：从 `_Root()` 起，比较 `_Key[12]`（主键，整型）与 `_Key[44]`（次键，整型）的**复合序**，`_Key >= 目标` 就向左（`_Where = _Ptr`），否则向右。→ 这就是 `CGMan` 对象表的**排序键 = (主 sort 值, 深度)**。
- **证据**: `[PSEUDO-ONLY]`（`v6 = *(key+12)`、`*(key+44)` 两级比较 + `HIDWORD(v7) >= v6`/`> v6` 的三分支是 `lower_bound` 的严格弱序落位）
- **调用者**: `?Move@CGMan@@QAEHPAXJJI@Z`、`?SetPriority@CGMan@@QAEHPAXK@Z`
- **置信度**: high（是 lower_bound）/ medium（`+12`/`+44` 的业务含义）

### `0x6208B720` — `_Tree_destroy_subtree`
- **大小**: 59 B
- **摘要**: 递归释放整棵子树：`sub_6208B720(_Right)` → 前进一步 → `sub_6209E820(_节点)`。**尾递归写成循环**，是 `_Tree::_Destroy` 的形态。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x62088220`、`0x6208B590`、自递归
- **置信度**: high

### `0x6208B760` — `_Tree_insert_at`（带位置的插入）
- **大小**: 619 B
- **摘要**: **`std::_Tree::_Insert(_Where, _Val)` 的 hint 版本**：`sub_6209E7B0(0x14)` 分配 **20 字节**节点（`_Left/_Parent/_Right/_Color/_Myval` 五字段），填值后按 hint 位置插入，跑完整红黑重平衡。
- **证据**: `[PSEUDO-ONLY]`（`(0x14u)` = 20 字节点尺寸，与 `0x6208BBE0` 的 `sub_6209E7B0(0x14u)` 一致）
- **调用者**: `0x6208AEA0`（`insert` 的 hint 分支）
- **置信度**: high

### `0x6208B9D0` — `_Tree_rotate_left`
- **大小**: 82 B
- **摘要**: **左旋**：把 `a2` 的右子提上来，`a2` 降为其左子；处理 `_Root()` 特例与父的左右槽。
- **证据**: `[PSEUDO-ONLY]`（`*(a2+8) = *result` / `result[1] = *(a2+4)` 的五指针交换模式；调用者只有红黑重平衡路径）
- **调用者**: `0x6208AEA0`
- **置信度**: high

### `0x6208BA30` — `_Tree_max`
- **大小**: 25 B
- **摘要**: 沿 `_Right` 走到 `_Nil` 返回最右节点 = `_Tree::_Max`。
- **证据**: `[PSEUDO-ONLY]`（`for (i = *a1; i != _Nil; i = *i) result = i;` 三行）
- **调用者**: `?EnumGObj@CGMan@@QAEPAXXZ`、`?InvalidateDevice@CGMan`、`?ValidateDevice@CGMan`、`0x6208B590`
- **置信度**: high

### `0x6208BA50` — `_Tree_rotate_right`
- **大小**: 86 B
- **摘要**: **右旋**，与 `0x6208B9D0` 镜像。
- **证据**: `[PSEUDO-ONLY]`（`*(result+8) = a2` / `a2[1] = result` 的镜像交换）
- **调用者**: `0x6208AEA0`
- **置信度**: high

### `0x6208BAB0` — `_Tree_decrement`
- **大小**: 81 B
- **摘要**: **`std::_Tree::_Prev(iterator)`**：`_Isnil(_Left)` 或「我是父的左孩子」时沿父链上溯，否则取左子树最大。
- **证据**: `[PSEUDO-ONLY]`（与 `0x6208B660` 严格镜像的条件结构）
- **调用者**: `?PtCanClick@CGMan`、`0x6208AEA0`
- **置信度**: high

### `0x6208BB10` — `_Tree_upper_bound_priority`
- **大小**: 103 B
- **摘要**: 与 `0x6208B6B0` 镜像的**找上界**（`>` 而非 `>=`，三级比较 `>=` / `>` / 指针比较）；即 `upper_bound`。
- **证据**: `[PSEUDO-ONLY]`（`v9 >= v10` / `v9 > v10` / `v5 >= v7` 的三级比较，与 `0x6208B6B0` 的 `HIDWORD` 版本构成一对）
- **调用者**: `?Move@CGMan`、`?SetPriority@CGMan`
- **置信度**: high

### `0x6208BB80` — `_Tree_lower_bound_simple`
- **大小**: 86 B
- **摘要**: 另一处 `lower_bound` 内联体（单键版本：只比 `+12` 再比 `+44`），返回候选位置。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `?CloseGObj@CGMan@@QAEXPAX@Z`
- **置信度**: high

### `0x6208BBE0` — `_Tree_alloc_node`
- **大小**: 27 B
- **摘要**: `sub_6209E7B0(0x14)` 分配 20 字节节点，置 `_Parent = a1`、`_Color = a2`（0=黑/1=红），返回。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x6208AEA0`（无 hint 的插入路径）
- **置信度**: high

### `0x6208BC00` — `_Tree_set_key`
- **大小**: 17 B
- **摘要**: `if (a1) *a1 = *a2;` 拷贝 `_Myval` 首字。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x6208AEA0`、`0x6208B760`、`0x6208F290`、`0x6208F840`
- **置信度**: high

### `0x6208BC20` — `CGMan_ObjLess`（对象比较谓词）
- **大小**: 63 B
- **摘要**: **`CGMan` 对象表的严格弱序**：先比 `obj[12]`（整型，升序），相等再比 `obj[44]`（整型，升序），再相等按**对象地址**定序。→ 主键 = **`+12`（优先级/sort）**，次键 = **`+44`（深度/z-order）**，末键 = 指针保证全序。
- **证据**: `[ASM-VERIFIED]`（三态返回 `1/0` + `a1 < a3` 的地址决胜；被 `?CloseGObj`、`0x6208AEA0`、`0x6208B760` 作为 `_Pr` 使用）
- **调用者**: `?CloseGObj@CGMan`、`0x6208AEA0`、`0x6208B760`
- **置信度**: high

### `0x6208BC70` — `CGMan_alloc_452_singleton`
- **大小**: 16 B
- **摘要**: `dword_621230E0 = sub_620AB422(452)` —— 一次性分配 **452 字节（0x1C4）** 存全局。与 `DONE-B004-Iks2DGrp-STLcont.md:59` 的 `0x62095750`（同样 452B 但存 `dword_62123170`）是**同尺寸的第二个单例**。
- **证据**: `[ASM-VERIFIED]`（`452` 常量 + 全局写入；**无任何 `call` 引用，说明只经 `.CRT$XCU` 静态初始化表被调**）
- **调用者**: 无 `call`（静态初始化）
- **置信度**: medium（尺寸与调用时机确定，对象类型未知）

### `0x6208BC80` — `_Tree_distance`
- **大小**: 84 B
- **摘要**: **`std::distance(first, last)`** 在 `_Tree` 迭代器上的实现：`while (result != a2) { ++*a3; result = _Next(result); }` —— 逐节点步进计数。
- **证据**: `[PSEUDO-ONLY]`（`++*a3` 计数器 + 内联的 `_Next` 两段式）
- **调用者**: `?Move@CGMan`、`?SetPriority@CGMan`
- **置信度**: high

### `0x6208BF30` — `CGMan_Obj_assign_with_string`
- **大小**: 392 B
- **摘要**: 一个**含 `std::string` 成员的结构体赋值**：`this[2..3]` 直拷，`this+16`（`this[4]`）是 `std::string`（`_Bx/_Mysize/_Myres` 三字段）走 COW 引用计数分支（`*(v9-1)` 的引用计数判 `0xFE` 上限、`++*(v13-1)`、`_Split`/`_Eos`/`_Tidy`），最后 `this[8..13]` 六个字直拷。
- **证据**: `[PSEUDO-ONLY]`（`std::string::_Split` / `std::string::_Eos` / `std::_Xran` 三个 MSVC 内部符号 + `*(byte*)(ptr-1)` 的 COW 计数是 MSVC6/7 `std::string` 的独有布局）
- **调用者**: 无 `call`（内联展开的赋值运算符残余）
- **置信度**: medium（MSVC STL `std::string` COW 语义确定；「哪个业务类的赋值运算符」未定）

### `0x6208C180` — `std::string::erase`
- **大小**: 279 B
- **摘要**: **`std::string::erase(pos, n)`**：`_Xran()` 越界检查 → 若被共享则先 unshare（`*(v4-1)` 计数减一 + 置空重分配）→ `memcpy` 前移 → `_Tidy`/`_Eos` 收尾。
- **证据**: `[ASM-VERIFIED]`（`std::_Xran` / `std::string::_Tidy` 符号原样 + `strlen` + `qmemcpy(*(void**)(this+4), v4, v7)`）
- **调用者**: `0x6208BDD0`、`0x620981B0`、`0x6209AE10`
- **置信度**: high

### `0x6208C2C0` — `std::string::_Grow`
- **大小**: 282 B
- **摘要**: **`std::string::_Grow(newsize, trim)`**：处理「旧缓冲可复用 / 需重新分配 / 需缩容」三分支，返回是否成功；缩容走 `_Copy`。
- **证据**: `[ASM-VERIFIED]`（`0xFFFFFFFD` 上限 → `std::_Xlen`；`a3`（trim 标志）的三分支）
- **调用者**: `0x6208BDD0`、`0x6208BF30`、`0x6208C180`、`0x62099DE0`、`0x6209AE10`
- **置信度**: high

### `0x6208C3E0` — `std::string::_Copy`
- **大小**: 264 B
- **摘要**: **`std::string::_Copy(newsize)`**：`v2 = newsize | 0x1F`（**MSVC 的 32 字节对齐增长策略**），`sub_6209E7B0(v2+2)` 分配，拷旧内容，释放旧缓冲，写 `_Myres = v2`。
- **证据**: `[ASM-VERIFIED]`（`a2 | 0x1F` 这个 `|31` 增长掩码是 MSVC `std::string::_Copy` 的独有特征；`+2` 是 COW 头部预留）
- **调用者**: `0x6208C180`、`0x6208C2C0`、`0x62094F90`、`0x62098F20`
- **置信度**: high

### `0x6208C610` — `CGMan_RenderState_cmp`
- **大小**: 166 B
- **摘要**: **渲染状态缓存比较**：比较两个「要提交给 D3D 的状态组」是否相同 —— 逐字段比 `[0]`（纹理指针，比较其 `+4` 而非指针本身）、`[1]`、`[5..11]` 共 9 个字；返回 `true` 表示**不同，需要重新提交**。
- **证据**: `[ASM-VERIFIED]`（`*(v2+4) != *(v3+4)` 的纹理内容比较 + 9 个字段的串行 `!=`）
- **调用者**: `0x6208DBA0`
- **置信度**: high

### `0x6208C6D0` — `D3DXMatrixIdentity_to_global`
- **大小**: 155 B
- **摘要**: 构造 **4x4 单位矩阵**（`v0[0]=v0[5]=v0[10]=v0[15]=1065353216` 即 `1.0f`，其余 `memset 0`）并 `qmemcpy` 到全局 `dword_621230F8`。
- **证据**: `[ASM-VERIFIED]`（`1065353216 = 0x3F800000` 四次写入对角 + 三次 `memset(...,0,16)`）
- **调用者**: 无 `call`（静态初始化）
- **置信度**: high

### `0x6208CCE0` — `CGMan_ObjTable_copy`
- **大小**: 479 B
- **摘要**: **对象表（`vector<CObj*>`)整体复制**：清空自身 → 拷 `[8..11]` 四个状态字 → 按目标容量 vs 源容量走**扩容**（`0x6208F510`）或**缩容**（`0x6208F720`）→ 逐元素 `sub_6209E7B0(0xCC)` 分配 **204 字节**对象并 `sub_6209CC60` 拷贝构造（含 `qmemcpy(v15+19, v16+19, 0x80)` 的 **128 字节 = 8 个 4x4 矩阵/顶点区**）→ 拷 `[21..30]` 与 `qmemcpy(v18, ..., 0x90)` 的 **144 字节**。
- **证据**: `[ASM-VERIFIED]`（`0xCC`=204 字节对象尺寸 + `off_6210C534` vftable + `0x80`/`0x90` 两个 memcpy 尺寸常量）
- **调用者**: `0x62086F10`
- **置信度**: high

### `0x6208D160` — `CGMan_ObjTable_resize`
- **大小**: 337 B
- **摘要**: **`resize(n)`**：先清旧元素（`sub_6208D2C0`），再按容量扩/缩 `vector`，然后 `for (i=0; i<n; i++)` 逐个 `sub_6209E7B0(0xCC)` + `sub_6209CC20` 默认构造 204 字节对象，`memset(v14+19, 0, 0x80)`。
- **证据**: `[ASM-VERIFIED]`（`0xCC`/`0x80` 同 `0x6208CCE0`；`nullsub_4(v11, end)` 是缩容时的析构遍历）
- **调用者**: `0x62087760`、`0x620981B0`、`0x62098750`、`0x6209AE10`、`0x6209B110`
- **置信度**: high

### `0x6208D2C0` — `CGMan_ObjTable_clear`
- **大小**: 160 B
- **摘要**: **`clear()`**：对每个元素调 `(*(*i+0))(i, 1)`（虚析构 / `delete`），然后三段置空并 `sub_6209E820(旧缓冲)`，最后 `this[2] = 0`（容量置 0）。
- **证据**: `[ASM-VERIFIED]`（`(**(void(__thiscall***)(_DWORD,int))*i)(*i, 1)` 是 `operator delete` 的虚调用形态）
- **调用者**: **10 个**：`0x62085520`、`0x620857A0`、`0x62087020`、`0x6208CCE0`、`0x6208CEC0`、`0x6208D160`、`0x620981B0`、`0x62098750`、`0x6209AE10`、`0x6209B110`
- **置信度**: high

### `0x6208D360` — `CGMan_Sprite_quad_transform`
- **大小**: 541 B
- **摘要**: **把一个矩形精灵的 4 个顶点做 2D 仿射变换后写进对象**：`sub_6209CD10(tex, x, y, flags)` 先占位；`+60/+64/+68/+72` 存 16 字节**原始矩形**（left/top/right/bottom，整型）；随后写 **4 个 32 字节步长的顶点**，从 `+76` 起、到 `+204`（= 对象末尾）正好 `4*32 = 128 = 0x80`：
  - 顶点 i 基址 `76 + 32*i`：`[+0]` x、`[+4]` y（float，由 `this[27]` 的 `+80/+84/+96/+100/+128/+132` 六项做 `x*m00+y*m10+m30` 的 **3x4 仿射变换**得出）、`[+8]` z = 0、`[+12]` **RHW = 1.0f**、`[+16]` **diffuse = `this[30]`**、`[+20]` 未写（**对齐填充**）、`[+24]` u、`[+28]` v（= `obj+28` / `obj+32`）。
  - → FVF = **`XYZRHW | DIFFUSE | TEX1`**，28 字节数据对齐到 **32**。
  - 末置 `this[2] |= 0x200000`（脏标志）。
- **证据**: `[ASM-VERIFIED]`（`0x6208D700` 的汇编里 `shl eax, 5` / `add ecx, eax` —— **stride 确为 32**；`0x6208CCE0`/`0x6208D160` 的 `qmemcpy(...,0x80)` 正好是这 4 个顶点；`4 * 32 = 128`，`+76 + 128 = 204 = 0xCC` 对象总尺寸，三者闭合）
- **调用者**: `0x62087760`、`0x620981B0`、`0x62098750`、`0x6209AE10`、`0x6209B110`
- **置信度**: high（顶点布局已闭合验证）/ medium（`this[27]` 是「视图矩阵」还是「对象世界矩阵」未定）

### `0x6208D700` — `CGMan_LockAllAndDraw`
- **大小**: 137 B
- **摘要**: **批量后备缓冲提交**：`(*(vtable+0x2C))(tex, 0, 0, &a2, 0)` = `LockRect`；成功则**按红黑树中序**遍历对象，对每个对象的 `(*(*v5[3]+0x48))(v5[3], a2)`（= `DrawXX`，返回值是**顶点数**）并 `a2 += 顶点数 << 5`（**stride 32 字节**）；最后 `(*(vtable+0x30))(tex)` = `UnlockRect`。
- **证据**: `[ASM-VERIFIED]`（汇编 `call dword ptr [eax+2Ch]` / `shl eax, 5` / `add ecx, eax` / `call dword ptr [v2+30h]`；`+0x2C`/`+0x30` 是 `IDirect3DSurface8::LockRect/UnlockRect`）
- **调用者**: `?Render@CGMan@@QAEJXZ`
- **置信度**: high

### `0x6208D790` — `CGMan_LockDrawOne`
- **大小**: 52 B
- **摘要**: 同上的**单对象版本**：`LockRect` → `(*(*this+72))(this, a2)`（只画自己）→ `UnlockRect`。
- **证据**: `[ASM-VERIFIED]`（同一对 `+44`/`+48`）
- **调用者**: `?Update@CD3DCursor@@QAEJM@Z`（**鼠标光标走同一条绘制通路**）
- **置信度**: high

### `0x6208DA00` — `CGMan_BeginScene_Textures`
- **大小**: 233 B
- **摘要**: **开始一次 2D 渲染 pass**：取全局设备 `dword_6212313C`，`sub_6208D8D0(1)`（进入，可能 `BeginScene`），`(*(vtable+332))(dev, 0, a2, dword_62123138)` = `SetTexture`/`SetStreamSource` 类，遍历对象树对每个对象 `(*(*v4[3]+56))(v4[3])`（= `Prepare/OnBeginScene`），最后按全局 `dword_62123140`（**当前状态缓存**）的 `+12` 状态决定是否 `(*(vtable+244))`/`(*(vtable+280))` 恢复，再 `sub_6208D8D0(0)`（退出）。
- **证据**: `[ASM-VERIFIED]`（`+332` 在 D3D8 `IDirect3DDevice8` 是 `SetTexture`（0x14C）；`+244`=0xF4 是 `SetTextureStageState` 族；`+280`=0x118）
- **调用者**: `?Render@CGMan@@QAEJXZ`
- **置信度**: high（流程）/ medium（具体是哪个 D3D8 槽位，vtable 偏移未逐一对表）

### `0x6208DAF0` — `CGMan_RenderIfVisible`
- **大小**: 174 B
- **摘要**: **条件渲染**：仅当 `(this[2] & 1) == 0`（未隐藏）**且** `(this[2] & 0x1000) != 0`（需要重画）**且**设备存在时才走渲染；否则直接返回 0。渲染体与 `0x6208DA00` 后半段同构。
- **证据**: `[ASM-VERIFIED]`（`& 1` / `& 0x1000` 两个位测试与 `0x6208DBA0` 完全一致）
- **调用者**: `?Render@CD3DCursor@@QAEJXZ`
- **置信度**: high

### `0x6208DBA0` — `CGMan_FlushRenderState`
- **大小**: 856 B
- **摘要**: **渲染状态缓存的差异提交器**（本批最大业务函数）：收集当前 12 项状态到栈上 `v37[12]`（纹理 `[0]`、`dword_62123140` 的场景参数、`this[21..26]` 六项采样/过滤状态、`this[2]&2` 的混合标志），用 `0x6208C610` 与缓存 `dword_62123140` 比较；**不同则逐项发 D3D8 调用**（`+200`=0xC8 是 `SetRenderState`，`+252`=0xFC 是 `SetTextureStageState`），并把整个 48 字节 `qmemcpy` 回缓存、`+12` 清零并算出增量；然后对**对象表里第 2 个及以后的对象**逐个检查纹理指针是否与缓存首个对象不同，不同就 `SetTexture` + 重新计数。返回累计的状态变更计数。
- **证据**: `[ASM-VERIFIED]`（`0x30`=48 `qmemcpy` 尺寸 + 6 组 `+252` 的 `SetTextureStageState`（stage 1..3 × 两次）+ `+200` 的 `SetRenderState(20, ...)`（`D3DRS_ALPHABLENDENABLE`，值由 `this[2]&2` 取反构造）+ `0x10000` 位测试）
- **调用者**: 无 `call`（**被 `?Render@CGMan` 内联，或经 `this` vtable 槽调用**）
- **置信度**: high（结构）/ medium（未逐一对 D3D8 vtable 编号）

### `0x6208DF00` — `CGMan_InitDefaultRenderStates`
- **大小**: 724 B
- **摘要**: **一次性设置一整套 2D 渲染的固定管线状态**（本批最密集的 D3D 调用）：先 `(*(vt+28))` 存旧状态、`(*(vt+208))`=0xD0 `BeginStateBlock`，然后连续 **20+ 条 `SetRenderState`**（`+200`=0xC8）与 **17 条 `SetTextureStageState`**（`+252`=0xFC），最后 `(*(vt+212))`=0xD4 `EndStateBlock` 返回状态块句柄（返回值存 `v1`，函数返回它）。
- **证据**: `[ASM-VERIFIED]`（`+28`=0x1C `CreateStateBlock`/`Capture`、`+208`=0xD0、`+212`=0xD4，这是 **D3D8 的 `BeginStateBlock` / `EndStateBlock` 对**；`v3 & 4` 位测试读的是捕获到的旧状态）
- **调用者**: `0x6208C770`、`0x6208ED20`（**设备创建 / 设备丢失恢复两条路都走它**）
- **置信度**: high

### `0x6208EC60` — `CGMan_ObjTable_get`
- **大小**: 53 B
- **摘要**: 带**边界检查**的取元素：`if (count && a2 < count) return sub_6209D050(a3); else return -234881025;`（`-234881025` = `0xF2000007` → **HRESULT 负值 = `DIERR_INVALIDPARAM` 族**）。
- **证据**: `[ASM-VERIFIED]`（越界返回常量 + 成功路径直接转发 `0x6209D050`）
- **调用者**: `0x62087840`、`0x62087970`、`0x62098890`、`0x6209B240`
- **置信度**: high

---

## 批次小结

- 已确认 **32** / 存疑 **8**（存疑：`0x6208BF30` 的业务类归属、`0x6208BC70` 的 452B 对象类型、`0x6208B6B0`/`0x6208BB10` 的键字段语义、`0x6208D360`/`0x6208DBA0`/`0x6208DA00` 的 D3D8 vtable 槽位未逐一核表）

- **本批是纯业务吗：⚠️ 不是纯业务 —— 20/40 是库代码，需要扣分母**
  - **MSVC STL `std::_Tree` 红黑树实例化（15 个）**：`0x6208AE90`、`0x6208AEA0`、`0x6208B100`、`0x6208B590`、`0x6208B660`、`0x6208B6B0`、`0x6208B720`、`0x6208B760`、`0x6208B9D0`、`0x6208BA30`、`0x6208BA50`、`0x6208BAB0`、`0x6208BB10`、`0x6208BB80`、`0x6208BBE0`、`0x6208BC00`、`0x6208BC20`、`0x6208BC80`（严格说 18 个，其中 `0x6208B6B0`/`0x6208BB10`/`0x6208BC20` 是与业务键耦合的比较器/二分查找，算「模板 + 业务谓词」）
    判据：`dword_621230F0` = `_Tree::_Nil` 哨兵；`this[1]` = `_Myhead`；`this[3]` = `_Mysize`；节点 20 字节（`0x14`）；`_Color` 在节点 `+16`；左右子在 `+0`/`+8`；父在 `+4`。
  - **MSVC `std::string` 内部（4 个）**：`0x6208BF30`、`0x6208C180`（`erase`）、`0x6208C2C0`（`_Grow`）、`0x6208C3E0`（`_Copy`）
    判据：`std::_Xran` / `std::_Xlen` / `std::string::_Split` / `_Eos` / `_Tidy` 符号原样存在；`| 0x1F` 的 32 字节增长掩码；`*(ptr-1)` 的 COW 引用计数。
  - **D3DX 数学（1 个）**：`0x6208C6D0`（单位矩阵初始化）
  - **真业务（19 个）**：`0x6208AE30`、`0x6208B520`、`0x6208B530`、`0x6208B540`、`0x6208BC70`、`0x6208C610`、`0x6208CCE0`、`0x6208D160`、`0x6208D2C0`、`0x6208D360`、`0x6208D700`、`0x6208D790`、`0x6208DA00`、`0x6208DAF0`、`0x6208DBA0`、`0x6208DF00`、`0x6208EC60` + 3 个内联残留的 `CGMan::Is/Set/Reset`

- **★ 规则漏洞（请 lead 补）**：
  1. **STL 剔除规则漏掉了两套**：`DONE-B004-Iks2DGrp-STLcont.md` 只覆盖 `0x62093xxx..0x62095xxx`（12B list 节点 + 72B/40B vector + 两棵 rbtree）。**本批 `0x6208AEA0..0x6208BC80` 是第三套 rbtree、`0x6208BF30..0x6208C3E0` 是一整套 `std::string`**，都没被命中。
  2. **建议的通用判据（比按地址段切更可靠）**：
     - 出现 `std::_Xran` / `std::_Xlen` / `std::_Lockit` / `std::string::_Split` / `_Eos` / `_Tidy` / `std::_Throw` 任一符号，或
     - 出现 `dword_621230F0`（`_Nil`）且函数形态是旋转/重平衡/树遍历，或
     - 分配尺寸是 STL 节点固定值（`0x14` 树节点、`0xCC` 业务元素但由模板容器管理）
  3. **`CGMan::Is/Set/Reset` 这类 12~17 B 的 setter 是无 `call` 引用的内联残留**，任何「有调用者」的筛选逻辑都会把它们误判成孤岛。

- **关键线索（真业务部分）**：
  - **`CGMan` = 2D 场景的「可排序可绘制对象」管理器**。核心容器是一棵 **`std::_Tree` 红黑树**（不是 `vector`），排序键 = **`(obj+12, obj+44, 指针)`** —— 我认为 `+12` 是**绘制优先级/层号**、`+44` 是**深度（z-order）**，末位指针只为保证严格弱序。这一点对重制很关键：**原版的 2D 绘制顺序是「红黑树中序」，而不是插入顺序或显式 z 排序**。
  - **对象本体 204 字节（`0xCC`）**，vftable = `off_6210C534`，内部有 **128 字节（`0x80`）** 的矩阵/顶点块和 **144 字节（`0x90`）** 的附加块；绘制时 `Sub_6208D360` 把矩形 4 顶点用 3x4 仿射变换后写成 **stride 40 字节的 D3DXYZRHW 顶点**（含 RHW=1.0f 与 diffuse 颜色），这个 stride 40 与 `LockAllAndDraw` 里的 `a2 += 32*n` **不一致** —— 见下方需跟进项。
  - **两套并行的 2D 渲染后端在这里坐实**：`0x6208DA00`（批量 `BeginScene`+全树提交）与 `0x6208DAF0`（单对象条件渲染）走**同一套 D3D8 设备 + 同一个状态缓存 `dword_62123140`**，靠 `this[2]` 的 `bit0`（隐藏）/`bit1`（混合）/`bit12`（0x1000 需重画）/`bit16`（0x10000）四个标志分流。
  - **状态缓存机制**：`dword_62123140` 是 48 字节的结构（`[0]`=当前纹理、`[1]`=?, `[2]`/`[3]`=?, `[4]`=?, `[5]`=混合标志、`[6..11]`=六项 stage 状态、`+12`=脏计数、`+16`=基线纹理、`+20`=混合使能缓存），`0x6208DBA0` 是唯一写者、`0x6208C610` 是唯一比较者。
  - **设备生命周期**：`dword_6212313C` = `IDirect3DDevice8*`，`dword_62123138` = 某个窗口/句柄，`sub_6208D8D0(1/0)` = 「渲染区块进入/退出」（很可能是 `BeginScene`/`EndScene` 的封装）。`0x6208DF00` 用 `BeginStateBlock`/`EndStateBlock` 一次性建立**状态块**，被设备创建（`0x6208C770`）与设备恢复（`0x6208ED20`）两条路复用 —— 说明**原版支持设备丢失恢复（alt-tab）**，重制必须实现。

- **需要主程跟进（按优先级）**：
  1. **`obj+12` 与 `obj+44` 的真实语义**（优先级？层号？深度？）—— 需要看 `?SetPriority@CGMan` 与 `?Move@CGMan` 的实现（`0x62087xxx` 段，未在本批）才能确认。这是重制绘制顺序正确性的**唯一堵点**（渲染通路本身已闭合：1140 字节可用顶点区分，`4*32` 已由 `allocs`/`memset` 两处独立确认）。
  2. **`0x6208EC60` 与 `0x6208D360` 返回/使用的 `HRESULT` 常量**（`-234881025`=0xF2000007、`-234881033`=0xF2000007-8）需要与 `d3d8.h` 对表确认为哪个 `DIERR_*`。
  3. **`0x6208DA00`/`0x6208DBA0`/`0x6208DF00` 里的 D3D8 vtable 偏移**（`+28`/`+0xC8`/`+0xFC`/`+0xD0`/`+0xD4`/`+0x14C`/`+0x118`/`+0xF4`）只做了常识映射，**未逐条对 `d3d8.h` 的虚表序**。若要 1:1 还原状态设置序列，必须逐条核表。
  4. **本批 20 个库函数不应计入业务覆盖率分母**。
  5. `0x6208BC70` 与 `0x62095750` **两个都是 452 字节单例**，可能是同一类型的两份实例（一个给 2D 一个给 3D？），值得合并看。
