# ck-bf5bf8cbbcd8 · Iks3DGrp · CRT/STL/D3DX 支持层

- 批次 ID: **B036 → B032**（**批次 ID 已漂移 3 次**，见下方警告；稳定标识是 content_key）
- content_key: **bf5bf8cbbcd8**（唯一稳定标识）
- 模块: Iks3DGrp
- 功能域: **library / crt+stl+heap**（**队列原标 `battle_3d`，实测不符，见小结**）
- 处理函数数: 40
- 已确认: 36 / 存疑: 4
- 完成时间: 2026-12-08T07:10:00+09:00
- 执行者: w5-3d

> 取证源：`reverse/ida_asm/Iks3DGrp.dll.asm`（**无 `Iks3DGrp.c` 伪 C，本批纯汇编取证**）。imagebase = 0x10000000。
> 函数边界取自 `.asm` 的 `<name> proc near` / `endp`（本批 40 个 EA 全部命中，均为 `sub_XXXXXXXX` 形态）。
> 交叉验证源：`00-raw_inventory/functions.master.json`、`_scan3d_libset.json`（D3DX 闭包精确集合 `lib_ea`，308 条）、`_scan3d_d3dx_3grp.json`。
>
> **⚠️ 队列漂移提示（实测 3 次）**：`queue.json` 的 mtime 在本次任务期间变了 **3 次**（06:46:13 → 07:06:26 → 之后又一次），每次重切都按新排序重编号 `B001..Bn`。
> 本文档处理的 40 个 EA（`0x1001E460..0x1002B3B3`）对应的批次 ID 依次是：**B036 → B032**。
> 同名的旧 `B036` 现在指向 `0x1005A397..0x1005CE0E`（完全不同的 40 个函数）。
> **本文件一切结论以 EA 与 content_key 为准，绝不以批次 ID 为准**（SKILL §3.0.15）。

## 函数明细

### `0x1001E460` — `std_Tree_map_HashMap_find_lower_bound`
- **大小**: 51 B
- **摘要**: `std::map` 的 `lower_bound`：`this=[ecx+4]` 取树根，沿 `[eax]/[eax+8]` 左右子树下行，`cmp [eax+0Ch], key` 比较键，返回插入点前驱。
- **证据**: `[ASM-VERIFIED]`；哨兵全局 `dword_100793E0`；`+0Ch` 为键偏移
- **调用者**: `?SetFogParam@CMScene@@QAEHV?$Handle@UtagModel@@@@HPAM11@Z` (0x1001E460 的唯一 caller)
- **置信度**: high

### `0x1001E4A0` — `std_Tree_erase_subtree_recursive`
- **大小**: 59 B
- **摘要**: 递归销毁整棵子树：对每个节点先递归 `[esi+8]`(右子)，再 `sub_100014D0` 释放节点，`[esi]`(左子) 继续；以 `dword_100793E0` 哨兵为终止。
- **证据**: `[ASM-VERIFIED]`；自递归（callers 含自身）
- **调用者**: `0x1001CD90`、`?RemoveObj@CMScene@@QAEHV?$Handle@UtagModel@@@@@Z`
- **置信度**: high

### `0x1001E4E0` — `std_Tree_ctor_alloc_head_node`
- **大小**: 145 B
- **摘要**: `std::map` 构造：分配 `0x28`(40) 字节头节点，`_Lockit` 加锁保护哨兵 `dword_100793E0` 的首次初始化，`[esi+24h]=1`（红/黑标志位，此为头节点标记），`dword_100793DC` 计数器 +1，再分配第二个 0x28 节点做 `_Head` 并自环。
- **证据**: `[ASM-VERIFIED]`；`??0_Lockit@std@@QAE@XZ` / `??1_Lockit@std@@QAE@XZ`；`push 28h`
- **调用者**: `??0CMScene@@QAE@AAVCMObjMgr@@@Z`（CMScene 构造函数）
- **置信度**: high

### `0x1001E580` — `std_Tree_erase_advance_guard`
- **大小**: 25 B
- **摘要**: 沿 `[ecx]` 链一直走到哨兵 `dword_100793E0`，把最后一个有效节点写回 `[arg_0]`；erase 后的迭代器修复。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `?RemoveObj@CMScene@@QAEHV?$Handle@UtagModel@@@@@Z`
- **置信度**: high

### `0x1001E5A0` — `std_Tree_set_erase_advance_guard`
- **大小**: 25 B
- **摘要**: 与 `0x1001E580` 同构，但哨兵换成 `dword_100793D8`（**第二棵容器**，说明 CMScene 内有 map 与 set 两套容器）。
- **证据**: `[ASM-VERIFIED]`；哨兵 `dword_100793D8`
- **调用者**: `0x1001D770`
- **置信度**: high

### `0x1001E5C0` — `std_Tree_insert_rebalance`
- **大小**: 613 B
- **摘要**: `std::_Tree::insert` 的完整红黑树插入+再平衡（左旋/右旋四类情形、父/叔/祖父着色）。**并直接给出 CMScene 容器节点布局**：`+0`left / `+4`parent / `+8`right / `+0Ch` 键（`Handle` dword）/ `+0Ch..+24h` 值块 24 B / `+24h` 颜色，节点 0x28=40 B。`[ebx+0Ch]` 是本容器元素计数。
- **证据**: `[ASM-VERIFIED]`；`push 28h` 分配、`call sub_1001E960` 拷贝 6 dword、`mov dword ptr [ecx+24h], 1` 染黑
- **调用者**: `?AddObj@CMScene@@QAEHV?$Handle@UtagModel@@@@HMMM@Z`
- **置信度**: high
- **★ 业务价值**: 证实 **CMScene 用 `std::map<Handle<tagModel>, 20B 值>` 管理场景对象**，键即 `CMObjMgr` 的句柄 dword。移植时不能换成 `HashMap` 而丢掉有序性（`+0Ch` 键比较用于 `SetFogParam`/`GetLevel` 的区间查找）。

### `0x1001E830` — `std_Tree_find_key_in_subtree`
- **大小**: 45 B
- **摘要**: 从 `[ecx+4]` 的 `[eax+4]`（根）开始按 `cmp [ecx+0Ch], key` 下行的查找变体（`GetLevel`/`RemoveObj` 用）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `?RemoveObj@CMScene@@...`、`?GetLevel@CMScene@@...`
- **置信度**: high

### `0x1001E860` — `std_Tree_prev_node`
- **大小**: 55 B（+ 分离 chunk）
- **摘要**: 红黑树前驱 `--it`：有左子则取左子树最右，否则向上找第一个"我是右子"的父节点；哨兵 `dword_100793D8`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001CCA0`、`0x1001D890`
- **置信度**: high

### `0x1001E8B0` — `std_Tree_find_le`
- **大小**: 45 B
- **摘要**: 查找最后一个 `键 <= key` 的节点（`jnb` 反向分支），与 `0x1001E460` 的 lower_bound 互为镜像。
- **证据**: `[ASM-VERIFIED]`；与 0x1001E460 逐指令对照仅比较方向相反
- **调用者**: `?RemoveObj@CMScene@@...`
- **置信度**: high

### `0x1001E8E0` — `std_Tree_next_node`
- **大小**: 55 B
- **摘要**: 红黑树后继 `++it`：有右子取右子树最左，否则向上回溯；哨兵 `dword_100793E0`。
- **证据**: `[ASM-VERIFIED]`；`test edx,edx` on `[eax+24h]` 判断是否 `_Head`
- **调用者**: `?AddObj@CMScene@@QAEHV?$Handle@UtagModel@@@@HMMM@Z`
- **置信度**: high

### `0x1001E940` — `copy_3dword_small`
- **大小**: 19 B
- **摘要**: 若 dst 非空，从 src 拷贝 3 个 dword（12 B），逐 dword `mov`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001DD80`
- **置信度**: medium（**是 STL 元素拷贝还是业务结构拷贝未定**；12 B 恰好是 `Line/Segment` 的 3 个分量，也可能属于 XMath）

### `0x1001E960` — `copy_6dword_value`
- **大小**: 19 B
- **摘要**: 若 dst 非空，`rep movsd` 拷贝 6 个 dword（24 B）——正是上面 `0x1001E5C0` 里 map 的值块宽度（键 +20 B 值）。
- **证据**: `[ASM-VERIFIED]`；`mov ecx,6 / rep movsd`
- **调用者**: `0x1001E5C0`（`std::_Tree::insert` 内部）
- **置信度**: high（map 值块拷贝）

### `0x1001E980` — `crt_atexit_register_1`
- **大小**: 32 B
- **摘要**: CRT `_onexit` 注册：`test al, byte_100797EC` 做一次性守卫，然后 `_atexit(nullsub_5)`。
- **证据**: `[ASM-VERIFIED]`；`call _atexit`；守卫字节 `byte_100797EC`
- **调用者**: 无（`.data:10071064` 初始化器表引用）
- **置信度**: high（CRT）

### `0x1001EAAB` — `std_logic_error_ctor_from_str`
- **大小**: 100 B
- **摘要**: `std::logic_error` 构造：`??0exception@@QAE@ABQBD@Z` 建基类，再 `basic_string::assign` 填消息，最后安装 `??_7logic_error@std@@6B@` vftable；带 `__EH_prolog` 展开。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `?_Xlen@std@@YAXXZ`、`?_Xran@std@@YAXXZ`（STL 越界抛异常）
- **置信度**: high（STL）

### `0x1001EB92` — `std_logic_error_ctor_copy`
- **大小**: 93 B
- **摘要**: `std::logic_error` 拷贝构造：`??0exception@@QAE@ABV0@@Z` + 字符串 `assign` + vftable 安装。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001EB1C`、`0x1001EC65`、`0x1001ED4D`
- **置信度**: high（STL）

### `0x1001EC65` — `std_length_error_ctor`
- **大小**: 24 B
- **摘要**: `std::length_error` 构造：转调 `0x1001EB92` 后换上 `??_7length_error@std@@6B@` vftable。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001EC2C`
- **置信度**: high（STL）

### `0x1001ED4D` — `std_length_error_copy_ctor`
- **大小**: 24 B
- **摘要**: `std::length_error` 的另一个构造变体（同一 `0x1001EB92` 转调，`.rdata` 另有一槽）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001ED14`
- **置信度**: high（STL）

### `0x1001EEC4` — `crt_atexit_register_2`
- **大小**: 6 B
- **摘要**: 纯 `_atexit(nullsub_5)` 调用，无守卫。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `unknown_libname_4`
- **置信度**: high（CRT）

### `0x1001F1E4` — `crt_cinit_float_env`
- **大小**: 9 B
- **摘要**: CRT `__cinit` 的浮点环境初始化：`__cfltcvt_init_4` → `__ms_p5_mp_test_fdiv`（探测 FDIV bug，结果存 `dword_10079408`）→ `__setdefaultprecision` → `fnclex`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `__cinit`
- **置信度**: high（CRT）

### `0x1001FF41` — `std_exception_dtor`
- **大小**: 22 B
- **摘要**: `std::exception` 析构：装回 `??_7exception@@6B@` vftable，若 `[ecx+8]` 非空则释放 `[ecx+4]` 的消息缓冲。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1001EAAB`/`0x1001EB92`/`unknown_libname_1`/`unknown_libname_2`（6 个）
- **置信度**: high（STL）

### `0x1002192E` — `sbh_region_lookup_by_ptr`
- **大小**: 87 B
- **摘要**: VC6 小堆 `__sbh` 的**指针→区段(region)反查**：沿自环链表 `off_10071438` 遍历，比较 `[ecx+10h]`(lo) / `[ecx+14h]`(hi) 命中区间；再用 `test al,0Fh`（须 16 字节对齐）、`and esi,0FFFh` / `cmp esi,100h`（须过前 0x100 字节头）校验，返回页基址 `(ptr&0xF000)+((ptr&0xFFF)-0x100)>>4 + 8`。
- **证据**: `[ASM-VERIFIED]`；`D:\ga_remake\docs\re_map\00-raw_inventory\_scan3d_libset.json` 的 `lib_ea` 命中
- **调用者**: `0x1001EF9C`、`0x100204F4`、`0x10020823`
- **置信度**: high（CRT `__sbh`；**XP+ 上是死代码**，`_heap_select` 在 NT5+ 返回 1 走 `HeapAlloc`）

### `0x10021985` — `sbh_page_release_accounting`
- **大小**: 69 B
- **摘要**: `__sbh` 页回收记账：把释放的块数加进页条目 `[eax]`，标记 `[eax+4]=0xF1`；当 `[eax]==0xF0` 时把全局计数器 `dword_10079464` 加 1，累计到 `0x20`(32) 就调 `0x1002186C` 归还页。
- **证据**: `[ASM-VERIFIED]`；`cmp dword ptr [eax],0F0h` / `cmp dword_10079464,20h`
- **调用者**: `0x1001EF9C`、`0x100204F4`
- **置信度**: high（CRT `__sbh`）

### `0x10021BD2` — `sbh_block_alloc_mark`
- **大小**: 292 B
- **摘要**: `__sbh` 分配路径：`[ecx]`=空闲链头、`[ecx+4]`=剩余计数，向上取 `+0F8h`(248) 为区段边界；`[edi]=len` 打标记、维护 `[ecx+4]`，超界则 `and [ecx+4],0` 并把 `[ecx]` 重挂到 `[ecx+8]`。
- **证据**: `[ASM-VERIFIED]`；`lea ebx,[ecx+0F8h]`、`cmp byte ptr [esi],0` 空闲标记
- **调用者**: `0x100219CA`
- **置信度**: medium-high（CRT `__sbh` 区段/页管理，逐分支未全解）

### `0x10021CF6` — `sbh_block_free_coalesce`
- **大小**: 169 B
- **摘要**: `__sbh` 释放 + 合并：`byte ptr [edx]` 是块计数，`sub eax,[edi+10h] / sar eax,0Ch` 定位页条目（`+18h` 起、8 字节步长），合并时把相邻空闲块计数相加并置 `[edi+4]=0F1h`。
- **证据**: `[ASM-VERIFIED]`；`sar eax,0Ch` / `0F1h` 标记与 `0x10021985` 一致
- **调用者**: `0x100204F4`
- **置信度**: medium-high（与 0x10021985 的 `0xF0/0xF1` 记账协议同源）

### `0x10022E99` — `crt_terminate_handler`
- **大小**: 86 B
- **摘要**: CRT `terminate()` 实现：`off_10073544` 非空则间接调用（自定义 terminate handler），外层 `__try/__except` 过滤返回 1，`__finally` 恢复注册链。
- **证据**: `[ASM-VERIFIED]`；`__except_handler3`、`stru_100685F0`
- **调用者**: `?_GetRangeOfTrysToCheck@@...`、`___InternalCxxFrameHandler`、`?FindHandler@@...`、`___FrameUnwindToState`
- **置信度**: high（CRT / C++ EH 运行时）

### `0x1002551E` — `crt_ld12cvt_raw`
- **大小**: 26 B
- **摘要**: `__ld12cvt` 的薄封装：把 `_LDOUBLE` 结果落到 `[arg_0]`。
- **证据**: `[ASM-VERIFIED]`；`call __ld12cvt`
- **调用者**: `__fltin2`、`0x1002554A`
- **置信度**: high（CRT 浮点转换）

### `0x10025534` — `crt_ld12cvt_raw_v2`
- **大小**: 24 B
- **摘要**: 与 `0x1002551E` 同构（另一调用点/另一目标类型）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10025577`
- **置信度**: high（CRT）

### `0x1002554A` — `crt_strgtold12_wrapper`
- **大小**: 48 B
- **摘要**: 字符串→`long double`：`___strgtold12` 解析后经 `0x1002551E` 落 `__fassign` 的目标。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `__fassign`
- **置信度**: high（CRT `scanf`/`strtod` 家族）

### `0x10025577` — `crt_strgtold12_wrapper_v2`
- **大小**: 48 B
- **摘要**: 与 `0x1002554A` 同构，走 `0x10025534`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `__fassign`
- **置信度**: high（CRT）

### `0x10029EC3` — `d3dx_vertexdecl_parse`
- **大小**: 200 B
- **摘要**: **D3DX8 顶点声明解析**：入参是 FVF 风格位掩码。按 `arg & 0Eh`（位置类型 2/4/6+）选基础偏移 0Ch/10h/(0Ch+4n)，按位 `10h/20h/40h/80h` 依次追加纹理坐标/法线/漫反射/高光偏移，再把 `(arg>>8)&0Fh` 的每分量类型当 2 位索引查 `dword_1006940C = {8, 0Ch, 10h, 4}`（分量字节数）累加总步长，最后 `[eax+4]` 存 stride、`[eax+3Ch]` 存分量数（上限 8）。
- **证据**: `[ASM-VERIFIED]`；`dword_1006940C dd 8, 0Ch, 10h, 4`（`_scan3d_libset.json` `lib_ea` 命中）
- **调用者**: `0x1002CB61`、`0x1002CEF4`、`0x1002CF0A`、`0x1002D021`（9 个）
- **置信度**: high（D3DX8 库）

### `0x10029F8B` — `d3dx_vertexdecl_get_component_type`
- **大小**: 40 B
- **摘要**: 取第 n 个分量的类型：`[eax]` 是位掩码，`shr eax, (n*2+0x10)`、`and eax,3`，查 `dword_1006940C` 返回字节数；`n >= [eax+3Ch]` 返回 0。
- **证据**: `[ASM-VERIFIED]`；`lea ecx,[ecx+ecx+10h]` 即 `n*2+16`
- **调用者**: `0x1002D021`、`0x1003AB08`
- **置信度**: high（D3DX8）

### `0x10029FAF` — `d3dx_vertexdecl_get_all_component_types`
- **大小**: 65 B
- **摘要**: 批量版本：从 bit 16 起每 2 位解一个分量类型写入 `esi[]`（最多 8 项），不足 8 项 `rep stosd` 补 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x1002CB61`、`0x1003AB08`
- **置信度**: high（D3DX8）

### `0x10029FF0` — `d3dx_scalar_deleting_dtor`
- **大小**: 46 B
- **摘要**: MSVC 标量删除析构 `??_G`：按 flag bit1 决定是否 `??_M@YGXPAXIHP6EX0@Z@Z`（数组析构）再 `sub_100014D0` 释放；bit0 决定是否 `operator delete`。
- **证据**: `[ASM-VERIFIED]`；`call ??_M@YGXPAXIHP6EX0@Z@Z`
- **调用者**: `0x1002A03B`
- **置信度**: high（编译期生成的析构桩）

### `0x1002A03B` — `[未定名]`
- **大小**: **4634 B / 1932 行**（本批最大）
- **摘要**: **看不懂，未深挖到位。** 已确认的事实：①栈帧 `sub esp,0E8h`，参数 15 个，返回 D3D HRESULT（失败返回 `8007000Eh` = `E_OUTOFMEMORY`）；②对 4 张 16 字节常量表 `dword_1006933C/4C/5C/6C/7C/8C/9C/AC/BC/CC/DC/EC/FC` 与 `dword_10069690`(=`{3D82AB45,11CF62DA,200039AB,33E471AF}`)、`dword_100696A0`(=`{3D82AB44,...}`) 做 `rep movsd`——这些是 **D3DX8 对象/格式 GUID 表**；③`_setlocale(0,"C")` ×3 + `__strdup` + `__ftol` ×4 + 14 处 `call dword ptr [reg+off]` 的 D3D device 虚调用 ⇒ 高度像 **D3DX8 着色器/格式描述串的解析器**（AssembleShader/Parse 类）；④调用 4 个 D3DX 内部函数 `0x1003A308/0x1003A41E/0x1003AA40/0x1003B44E/0x1003A1DD/0x1003AB08/0x1003B60D/0x1003B65E`。
- **证据**: `[ASM-VERIFIED]`（结构与常量表已逐条核对；**语义未定**）
- **调用者**: `0x1002B255`；其上游 `0x10004630` 是 `.rdata:10067244` 的虚表槽成员 ⇒ 属 D3DX 对象 vtable 链路
- **置信度**: **low**（判定为「库代码但未证」；`lib_ea` 闭包**未**收录它，闭包在它处停下不是因为它引用了业务符号，而是 D3DX 闭包未展开到此）

### `0x1002B255` — `thunk_parser_15args`
- **大小**: 30 B
- **摘要**: 把 7 个真实参数 + 6 个 `0` 拼成 13 个实参后转调 `0x1002A03B` 的**参数填充桩**。
- **证据**: `[ASM-VERIFIED]`；连续 `push eax`×6 + `retn 1Ch`
- **调用者**: `0x10004630`（D3DX vtable 槽 `.rdata:10067244` 的成员调用链）
- **置信度**: high（纯 thunk，无独立语义）

### `0x1002B27E` — `d3dx_swap_vertex_3dword`
- **大小**: 32 B
- **摘要**: 交换两个顶点：`[arg_0*3*4]` 与 `[arg_4*3*4]` 起各 3 个 dword（12 B）互换。
- **证据**: `[ASM-VERIFIED]`；`lea eax,[eax+eax*2]` + `3` 次循环
- **调用者**: `0x1002B2E3`
- **置信度**: high（D3DX8 顶点去重辅助；`lib_ea` 命中）

### `0x1002B2B2` — `d3dx_remap_index_3`
- **大小**: 34 B
- **摘要**: 把某顶点的 3 个索引经 `arg_4` 查表重映射，`0xFFFFFFFF`（无效）保持无效。
- **证据**: `[ASM-VERIFIED]`；`cmp eax,0FFFFFFFFh`
- **调用者**: `0x1002B2E3`
- **置信度**: high（D3DX8；`lib_ea` 命中）

### `0x1002B2E3` — `d3dx_vertex_dedup_pass`
- **大小**: 164 B
- **摘要**: **顶点去重/索引压缩主循环**：分配 `Size` 字节的"已访问"位图并清零，逐顶点：无效索引跳过、已访问跳过，否则反复用 `0x1002B27E` 交换到目标位置 + `0x1002B2B2` 重映射三个索引，置位图标志。失败路径返回 `8007000Eh`。
- **证据**: `[ASM-VERIFIED]`；`rep stosd/rep stosb` 清位图、双循环结构完整可读
- **调用者**: `0x10033854`、`0x10033ECA`（**均在 B037**，且是一对 SW/HW 镜像函数）
- **置信度**: high（D3DX8 库；`lib_ea` 命中）

### `0x1002B394` — `d3dx_free_two_buffers`
- **大小**: 15 B
- **摘要**: 释放 `[esi+4]`、`[esi+8]` 两个缓冲并清零指针（析构子程序）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x10029FF0`（标量删除析构）
- **置信度**: high（D3DX8；`lib_ea` 命中）

### `0x1002B3B3` — `d3dx_create_object_by_vtable`
- **大小**: 83 B
- **摘要**: 工厂函数：分配 16 B → `0x1003B5BE` 装 `off_10069DA0` vtable（引用计数=1）→ 失败返回 `8007000Eh`；成功则调 `[eax+18h]` 做初始化，初始化后把对象写回 `[arg_4]`，失败时调 `[eax+14h]`（Release）回收。
- **证据**: `[ASM-VERIFIED]`；`call sub_1003B5BE` 里 `mov dword ptr [eax], offset off_10069DA0` / `mov [eax+4],1`
- **调用者**: `0x10033854`、`0x10033ECA`、`0x10034DD5`、`0x1003529C`（6 个，分布在 B036/B037）
- **置信度**: high（D3DX8 COM 对象工厂；`lib_ea` 命中）

## 批次小结

- **已确认 36 / 存疑 4**
  - 存疑 4：`0x1002A03B`（low，D3DX 库但语义未定）、`0x1001E940`、`0x10021BD2`、`0x10021CF6`（medium，`__sbh` 分支未全解）

- **本批是纯业务吗？→ 不是。** 本批 40 个 EA 里 **36 个是库代码**，**0 个是真正的 Iks3DGrp 业务函数**：

  | 类别 | 数量 | EA |
  |---|---:|---|
  | VC6 STL（`std::map`/`set` 红黑树 + `logic_error`/`length_error`/`exception`） | 15 | `1001E460 1001E4A0 1001E4E0 1001E580 1001E5A0 1001E5C0 1001E830 1001E860 1001E8B0 1001E8E0 1001EAAB 1001EB92 1001EC65 1001ED4D 1001FF41` |
  | VC6 静态 CRT（`_atexit`/`__cinit`/`__ld12cvt`/`__fassign`/`terminate`） | 8 | `1001E980 1001EEC4 1001F1E4 10022E99 1002551E 10025534 1002554A 10025577` |
  | VC6 `__sbh` 小堆（**XP+ 死代码**） | 4 | `1002192E 10021985 10021BD2 10021CF6` |
  | D3DX8 库（`lib_ea` 闭包已确认） | 9 | `10029EC3 10029F8B 10029FAF 10029FF0 1002B27E 1002B2B2 1002B2E3 1002B394 1002B3B3` |
  | 编译器生成析构/拷贝桩 | 2 | `1001E940 1001E960` |
  | D3DX 库（**未证**，`lib_ea` 未收录） | 2 | `1002A03B 1002B255` |

  **`FLIRT` 一个都没认出来**（`is_lib_ida` 全为 `false`），`build.py` 也全判 `kind=business`——这正是 skill §3.0.19/§3.0.6 记录的「FLIRT 只认 CRT、对静态第三方库无效」陷阱在本模块的又一次实例。

- **域标签是否正确？→ 不正确。** 队列给的是 `battle_3d`，实测是 **CRT/STL/`__sbh`/D3DX 支持层**，与战斗 3D 语义无关。建议改 `domain = "library"`（或按子类拆 `library_crt` / `library_stl` / `library_d3dx`）。本批**不应再派发给业务建档代理**，会 100% 浪费额度。

- **D3DX 剔除是否干净？→ 不干净。**
  - 本批 9 个 D3DX 库函数**仍在队列里**（`10029EC3 10029F8B 10029FAF 10029FF0 1002B27E 1002B2B2 1002B2E3 1002B394 1002B3B3`）。
  - 全模块统计：`_scan3d_libset.json` 的 `lib_ea` 共 **308** 条，**其中 166 条仍留在队列的批次里**（只剔除了 172 个地址连续的 `0x100357B5–0x1003BB00` 区间，而 `lib_ea` 是**闭包集合、地址并不连续**）。剔除以「区间」而非「集合」做，是本次漏剔的根因。

- **关键线索**：
  1. **CMScene 的容器布局已字节级确认**（借 `std::_Tree` 实现反推）：`std::map`，节点 0x28 B，`+0`left/`+4`parent/`+8`right/`+0Ch` **键 = `Handle<tagModel>` dword**/`+0Ch–0x24h` 24 B 值块/`+24h` 颜色。**场景对象是按句柄有序索引的**，与已知 `CMObjMgr` 的 `(世代<<16)|索引` 编码一致。移植时若换 `HashMap` 会丢失 `SetFogParam`/`GetLevel` 依赖的区间有序语义。
  2. **CMScene 内有 2 个独立容器**：哨兵 `dword_100793E0`（map 式，键在 `+0Ch`）与 `dword_100793D8`（set 式）。别混成一张表——与已知的「`CMObjMgr` 步长 `sar 2` / `CEffect` 步长 `sar 4` 绝不能共用表」是同类错误。
  3. `__sbh` 全套（区段查找/页记账/合并）**在 XP+ 上是死代码**，`_heap_select` 在 NT5+ 直接返回 1 走 `HeapAlloc`。这些函数对行为无影响，可直接排除在移植清单外。

- **需要主程跟进**：
  1. **改用 `lib_ea` 集合（308 条）而非地址区间剔除 D3DX**，并把 `build.py::classify()` 的 D3DX 规则从「区间」改成「`_scan3d_libset.json` 的 `lib_ea` 精确集合 + 此前的 57 槽表种子」。否则每个踩进这段的批次都会重复白挖。
  2. **重跑 `plan_batches.py` 前先按 skill §3.0.15 给 `out/` 里的旧批次改名**（本轮 06:46:13 已发生一次 ID 漂移，`B035`/`B036` 前后指向不同 EA）。
  3. 把 `is_lib_ida=False` 但命中 STL 哨兵（`0x100793E0`/`0x100793D8`）/`__sbh`（`off_10071438`、`0xF0/0xF1` 记账）/`??_7*@std@@6B@` vftable 三类机器码信号的函数，加进 `classify()` 且优先级高于 FLIRT。
  4. `0x1002A03B` 需要单独深挖（1932 行、13 张 GUID 表、`_setlocale`+`__strdup`+`__ftol` 组合），疑似 D3DX8 着色器/格式解析器。若确认可再剔 2 个。
