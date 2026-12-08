# B011 · IksSnd · audio（DirectSound 音频引擎） · 静态 CRT 运行时函数（非 CDS/CMusic 成员）

- 批次 ID: B011
- 模块: IksSnd (`session_id = iks-snd`)
- 功能域: audio
- 类/虚表: 无（本批 37 个函数全部是 VC6 静态链接进来的 CRT/STL 支撑函数 + 2 个 CMusic 转发 thunk）
- 处理函数数: 37
- 已确认: 26 / 存疑: 11
- 完成时间: 2026-12-08T03:41:00+09:00
- 执行者: worker-b011

## 取证方法与额度

- MCP：3 次（`idb_list`×2 均返回空会话、`find_tools`×1）。**`iks-snd` IDA 会话当时不存在**（`{"sessions":[],"count":0}`），无法调用 `decompile`/`disasm`/`xrefs_to`。
- 改用仓库内已导出的静态取证文件：
  - `reverse/ida_pseudo/IksSnd.c`（574 个函数伪 C，本批 37 个全部命中）
  - `reverse/ida_asm/IksSnd.dll.asm`（IDA Pro 完整反汇编导出，含符号名与交叉引用注释）
- 因此本文件里 `[ASM-VERIFIED]` 指**确实读了 `.asm` 反汇编文本**；`[PSEUDO-ONLY]` 指只读了伪 C。

> ⚠️ 先说结论以免误读：**本批不含 CDS/CMusic 的音频业务逻辑**。37 个函数里 34 个是 VC6 CRT 的堆管理（`malloc`/`free`/`realloc`/`_msize` 及其 `__sbh_*` 小堆后端、`_heap_select`、`_heap_init`/`_heap_term` 等）、C++ 异常类构造、`type_info`、`atexit`、`terminate` 路径、`_ld12cvt`/`__strgtold12`（long double 转换）、`strftime` 变体、`_CxxUnhandledExceptionFilter` 存取器；剩下 2 个是 `CMusic::GetFrequency`/`SetFrequency` 的纯转发 thunk，1 个 `type_info` 构造。
> **本批没有任何音量换算 / 厘贝 / 淡入淡出 / `acmStream*` / ADPCM 代码。** 与 Bug #6 的关系见「批次小结」——相关常量在**本批外**，已顺手定位。

## 函数明细

### `0x620464B0` — `CMusic_GetFrequency`
- **大小**: 18 B
- **签名**: `BOOL __thiscall CMusic::GetFrequency(CMusic *this, void *a2, unsigned int *a3)`（符号名 `?GetFrequency@CMusic@@QBEHPAXPAK@Z`）
- **摘要**: 纯转发，直接 `return CDS::GetFrequency(this, a2, a3)`；`a3` 输出采样率。
- **证据**: `[PSEUDO-ONLY]` 函数体仅一行转发；被调者 `0x62044C40`（`CDS::GetFrequency`）与符号名一致。
- **被调者**: `0x62044C40`
- **跨DLL**: 无
- **Rust 对照**: `crates/fmt-audio` 中不含该接口（未实现）。
- **置信度**: high

### `0x620464D0` — `CMusic_SetFrequency`
- **大小**: 18 B
- **签名**: `BOOL __thiscall CMusic::SetFrequency(CMusic *this, void *a2, unsigned int a3)`（符号名 `?SetFrequency@CMusic@@QBEHPAXK@Z`）
- **摘要**: 纯转发到 `CDS::SetFrequency`（采样率设置，`a3`=Hz）。
- **证据**: `[PSEUDO-ONLY]`
- **被调者**: `0x62044D00`
- **跨DLL**: 无
- **置信度**: high

### `0x62046510` — `CRT_InternalPool512_TryLink`
- **大小**: 88 B
- **签名**: `int __thiscall sub_62046510(int this, unsigned int a2)`
- **摘要**: 「指针是否属于 512 字节步长内部池」的判定 + 入链。池基址 `this+0x1C`，槽距 `0x200`(512)，最多 32 槽；命中则进临界区 `this+4`，把 `*(a2+0x1FC)` 置为原链表头 `*(this+0x20)`，再把 `a2` 设为新链表头（典型空闲链 push），返回 0；不命中返回 -1。
- **证据**: `[ASM-VERIFIED]` 反汇编确认 `mov ecx,[edi+1Ch]`、`push 200h`、`call _div`、`test edx,edx` 判余数、`cmp eax,20h`/`jge` 退化路径、`[esi+1FCh]`。
- **调用者**: `0x62046130`（内部对象释放路径）
- **注意**: 同族兄弟 `0x620461E0`（步长 32 / 64 槽 / next@+28）、`0x62046310`（步长 128 / 32 槽 / next@+124）**不在本批**。三者返回 -1=「不属于」，0=「属于并已入链」，故 `0x62046130` 里的 `if (A && B && C)` 实际语义是「三者都不命中」→ 才走普通 `free`。
- **置信度**: medium（判定与入链逻辑确定；「属于哪个 CRT 池」未确定）

### `0x62046760` — `std_length_error_ctor_char`
- **大小**: 100 B
- **签名**: `exception *__thiscall sub_62046760(exception *this, _BYTE *a2)`
- **摘要**: `std::length_error` 的「由 char* 消息构造」版本：先 `exception::exception(char const* const*)`，再把 `a2` 的字符串拷进内嵌 `std::string`（`+0x0C`），最后装 `std::logic_error::vftable`（派生类再把 vftable 覆写成 `length_error`）。
- **证据**: `[ASM-VERIFIED]` 反汇编确认 `??0exception@@QAE@ABQBD@Z`、`?_Tidy@?$basic_string...`、`[esi+0Ch]`。
- **调用者**: `std::_Xlen`（本批外）
- **被调者**: `0x620452A0`, `0x62046A1A`, `0x62047985`, `0x62047B7C`
- **置信度**: high

### `0x62046847` — `std_logic_error_ctor_copy`
- **大小**: 93 B
- **签名**: `exception *__thiscall sub_62046847(exception *this, struct exception *a2)`
- **摘要**: `std::logic_error` 的**拷贝构造基类部分**：`exception::exception(copy)` + 拷 `[+0x0C]` 字节 + 重建内嵌 `std::string`（`_Tidy` + `assign`），装 `logic_error::vftable`。被 `length_error` / `out_of_range` 的拷贝构造复用。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620467D1`, `0x6204691A`, `0x62046A02`
- **被调者**: `0x620452A0`, `0x62046A1A`, `0x620479C2`, `0x62047B7C`
- **置信度**: high

### `0x6204691A` — `std_length_error_ctor_copy`
- **大小**: 24 B
- **签名**: `exception *__thiscall sub_6204691A(exception *this, struct exception *a2)`
- **摘要**: `std::length_error` 拷贝构造：调 `sub_62046847` 后把 vptr 换成 `??_7length_error@std@@6B@`。
- **证据**: `[ASM-VERIFIED]` `mov dword ptr [esi], offset ??_7length_error@std@@6B@`
- **调用者**: `0x620468E1`
- **置信度**: high

### `0x62046A02` — `std_out_of_range_ctor_copy`
- **大小**: 24 B
- **签名**: `exception *__thiscall sub_62046A02(exception *this, struct exception *a2)`
- **摘要**: `std::out_of_range` 拷贝构造：同上，vptr 换 `??_7out_of_range@std@@6B@`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `0x620469C9`
- **置信度**: high

### `0x62046B47` — `crt_atexit_registrar`
- **大小**: 12 B
- **签名**: `int __cdecl sub_62046B47(void)`
- **摘要**: CRT 静态析构注册桩，`atexit(nullsub_3)`（对应某个全局对象的析构登记）。
- **证据**: `[ASM-VERIFIED]` `push offset nullsub_3` / `call _atexit`
- **调用者**: `unknown_libname_5` 的 `loc_62046B2D`（本批外）
- **置信度**: high

### `0x62047335` — `CRT_set_purecall_handler`
- **大小**: 16 B
- **签名**: `int __cdecl sub_62047335(int a1)`
- **摘要**: 经典 CRT 存取器：返回旧的 `dword_6205B7DC` 并写入新值 —— 与 `_set_purecall_handler` / `_set_terminate` 的源码形态完全一致（`{ old = g; g = p; return old; }`）。**具体是哪一个 handler 未定**：`.asm` 中 `dword_6205B7DC` 仅有本函数两处引用（读 + 写），初值 `dd 0`，无其他访问者。
- **证据**: `[ASM-VERIFIED]` `mov ecx,[esp+arg_0]` / `mov eax,dword_6205B7DC` / `mov dword_6205B7DC,ecx` / `retn`
- **调用者**: 无（IDA 未记录交叉引用，疑为导出或经函数指针调用）
- **置信度**: medium（形态确定，被存取的全局变量名未定）

### `0x62047567` — `_free`
- **大小**: 233 B
- **摘要**: CRT `free()`。按 `dword_6205BEC8`（堆类型，`_heap_select` 结果）三路分派：3 = `__sbh` 小堆（`_lock(9)` → `__sbh_find_block` → 调本批的 `__sbh_free_block` 归还到块，失败则走 `HeapFree`）；2 = 虚拟内存堆（`sub_6204AD0A` 定位 → `sub_6204AD61` 归还）；其它 = 直接 `HeapFree(hHeap)`。
- **证据**: `[ASM-VERIFIED]`（读了函数头与 `TryLevel` 结构）+ `___sbh_find_block` 调用点经 `.asm` 交叉引用定位到本函数。
- **调用者**: 23 处（`0x62045F80`, `0x62046130`, `0x6204736F`, `0x62047A4E`, `0x62048868`, `0x620493DC`, `0x6204B302`, `0x6204B36E`, `0x6204B5FD`, `0x6204B651`, `0x6204B957`, `0x6204D73C`, `0x6204D982`, `0x6204DA9D`, `0x6204EA88`, `0x6204EE67`, `0x6204EFF7`, `0x6204F203`, `0x6204F427`, `0x6204F475`, `0x62050E85`, `0x62051695`, `0x62052377`）
- **被调者**: `0x62049B8D`, `0x62049BB8`, `0x6204AD0A`, `0x6204AD61`, `0x6204B36E`, `0x6204B3CF`
- **置信度**: high

### `0x6204768E` — `_malloc`
- **大小**: 252 B
- **摘要**: CRT `malloc()`。`__sbh` 堆走 `__sbh_alloc_block`（请求量 ≤ `dword_6205BEC0` 时）；虚拟内存堆走 `sub_6204ADA6(size>>4)`；其它路径把请求量向上取整到 16 字节并 `HeapAlloc`（`size==0` 记作 1）。
- **证据**: `[ASM-VERIFIED]`（`__sbh_alloc_block` / `HeapAlloc` 调用点经 `.asm` 交叉引用定位到本函数）+ `[PSEUDO-ONLY]` 分支细节
- **调用者**: `0x62047662`
- **被调者**: `0x62049EE1`, `0x6204ADA6`, `0x6204B36E`, `0x6204B3CF`
- **置信度**: high

### `0x62047A2B` — `std_exception_dtor`
- **大小**: 22 B
- **摘要**: `std::exception::~exception()`：把 vptr 设回基类 `??_7exception@@6B@`，若 `[+8]`（名字缓冲区标志）非 0，则 `free(this+4)`（`sub_62046130`）。
- **证据**: `[ASM-VERIFIED]` `cmp dword ptr [ecx+8],0` / `mov dword ptr [ecx],offset ??_7exception@@6B@` / `push dword ptr [ecx+4]` / `call sub_62046130`
- **调用者**: `unknown_libname_2`、`unknown_libname_3` 等 7 处（本批外）
- **被调者**: `0x62046130`
- **置信度**: high

### `0x62047AED` — `type_info_ctor`
- **大小**: 11 B
- **摘要**: `type_info` 构造：`*this = &type_info::vftable`，`retn 4` 吞掉一个参数。
- **证据**: `[ASM-VERIFIED]` `mov eax,ecx` / `mov dword ptr [eax],offset ??_7type_info@@6B@` / `retn 4`
- **调用者**: 无（IDA 未记录）
- **置信度**: high

### `0x6204898D` — `crt_terminate_with_callback`
- **大小**: 86 B
- **摘要**: `__try/__finally` 保护下先调 `off_620582B4`（全局 terminate 回调指针）再调 `terminate()`；函数本身 `__noreturn`。CRT 里 `_inconsistency()` 的写法与之吻合（`if (_pTerminate) _pTerminate(); terminate();`）。
- **证据**: `[ASM-VERIFIED]` `mov eax,off_620582B4` / `test eax,eax` / `call eax` + 末尾 `call terminate`，含 `__except_handler3` 注册。
- **调用者**: IDA 注释给出 `_GetRangeOfTrysToCheck+23↑p` 等，**该交叉引用看起来是 IDA 把相邻区块误并**（本函数是独立 `__noreturn` 助手，正常不会被 `_GetRangeOfTrysToCheck` 调用），实际调用者未确认。
- **置信度**: medium

### `0x62048F07` — `_calloc`
- **大小**: 317 B
- **摘要**: CRT `calloc(n, size)`：`n*size` 溢出保护（`>0xFFFFFFE0` 直接失败），按堆类型分派 `__sbh_alloc_block` / `sub_6204ADA6` / `HeapAlloc(HEAP_ZERO_MEMORY=8)`，成功路径 `memset(0)`，失败时循环调 `_callnewh` 重试（`dword_6205B8A0` 即 `_newmode`）。
- **证据**: `[ASM-VERIFIED]`（`__sbh_alloc_block` / `HeapAlloc` / `_callnewh` 调用点经 `.asm` 交叉引用定位到本函数）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x6204736F`, `0x6204877C`, `0x62048801`, `0x6204EA88`, `0x6204F203`
- **被调者**: `0x62049EE1`, `0x6204ADA6`, `0x6204B36E`, `0x6204B3CF`, `0x6204B426`, `0x6204C850`
- **置信度**: high

### `0x620493DC` — `_realloc`
- **大小**: 815 B
- **摘要**: CRT `realloc()`。`p==NULL` → `malloc`；`size==0` → `free` + 返回 NULL；否则按堆类型：`__sbh` 走 `__sbh_find_block` → `__sbh_resize_block`（失败则 `__sbh_alloc_block` + `memcpy` + 旧块归还），虚拟内存堆走 `sub_6204AD0A`/`sub_6204B0D2`/`sub_6204ADA6`，其它走 `HeapReAlloc`；失败循环 `_callnewh`。
- **证据**: `[ASM-VERIFIED]`（`__sbh_resize_block` 与 `_callnewh`/`HeapReAlloc` 调用点经 `.asm` 交叉引用定位到本函数）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x620474A8`, `0x62052377`
- **被调者**: `0x62047567`, `0x62047650`, `0x62047BE0`, `0x62049B8D`, `0x62049BB8`, `0x62049EE1`, `0x6204A396`, `0x6204AD0A`, `0x6204AD61`, `0x6204ADA6`, `0x6204B0D2`, `0x6204B36E`, `0x6204B3CF`, `0x6204B426`
- **置信度**: high

### `0x6204970B` — `_msize`
- **大小**: 238 B
- **摘要**: CRT `_msize()`：`__sbh` 堆用 `__sbh_find_block` + 块头 `*(p-1)-9`；虚拟内存堆用 `sub_6204AD0A` 再取 `16 * *chain`；其它 `HeapSize`。
- **证据**: `[ASM-VERIFIED]`（函数头 + `___sbh_find_block` 调用点交叉引用定位）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x620474A8`
- **被调者**: `0x62049B8D`, `0x6204AD0A`, `0x6204B36E`, `0x6204B3CF`
- **置信度**: high

### `0x620497F9` — `crt_get_osver_from_pe`
- **大小**: 45 B
- **摘要**: 不调 `GetVersionExA`，直接从主模块 PE 头读 `OptionalHeader.MajorSubsystemVersion`/`MinorSubsystemVersion`（`e_lfanew` → `+0x1A`/`+0x1B`）写入 `a1[0..1]`，即「用链接时子系统版本近似 OS 版本」。
- **证据**: `[PSEUDO-ONLY]`（`*(_WORD*)h==0x5A4D` 即 MZ、`+0x3C` 即 e_lfanew、`+26`/`+27` 即 SubsystemVersion 两字节）
- **调用者**: `0x62049826`
- **置信度**: high

### `0x62049826` — `_heap_select`
- **大小**: 328 B
- **摘要**: 决定 CRT 堆实现：Win32 且 `MajorVersion>=5`（NT5+）→ 返回 1（系统堆）；否则读环境变量 `__MSVCRT_HEAP_SELECT`（大写化后匹配 `__GLOBAL_HEAP_SELECTED` 或当前模块名，取逗号后的数字 1/2/3）；兜底用 PE 子系统版本判断：`3 - (subsys_major < 6)`，即默认返回 3（`__sbh` 小堆）。
- **证据**: `[ASM-VERIFIED]` `.asm` 中 `Name db '__MSVCRT_HEAP_SELECT',0`、`aGlobalHeapSele db '__GLOBAL_HEAP_SELECTED',0` 的 `DATA XREF` 全部指向 `sub_62049826+4F`/`+8E`；`[PSEUDO-ONLY]` 返回值语义
- **调用者**: `0x6204996E`
- **被调者**: `0x620497F9`, `0x6204C8B1`, `0x6204CB00`, `0x6204CBC0`, `0x6204CC40`, `0x6204CC80`
- **置信度**: high

### `0x6204996E` — `_heap_init`
- **大小**: 93 B
- **摘要**: CRT `_heap_init`：`HeapCreate(flOptions=(arg==0)?1:0, 0x1000, 0)`，然后 `_heap_select()` 写入 `dword_6205BEC8`；=3 则 `__sbh_heap_init(1016)`，=2 则 `sub_6204AAAE()`；初始化失败 `HeapDestroy` 并返回 0。
- **证据**: `[ASM-VERIFIED]` `push 0` / `push 1000h` / `call HeapCreate`；`call sub_62049826` / `cmp eax,3` / `mov dword_6205BEC8,eax`；`push 3F8h` / `call ___sbh_heap_init`
- **调用者**: `_CRT_INIT`（`0x620477AF` 区域，本批外）
- **被调者**: `0x62049826`, `0x62049B45`, `0x6204AAAE`
- **置信度**: high

### `0x620499CB` — `_heap_term`
- **大小**: 168 B
- **摘要**: CRT `_heap_term`：`__sbh` 模式下遍历 region（`dword_6205BEB8` 个）逐个 `VirtualFree` 保留区与已提交区、`HeapFree` 位图，最后 `HeapFree(lp)`；虚拟内存堆模式遍历环形 region 链 `VirtualFree(...,0x8000)`；收尾 `HeapDestroy(hHeap)`。
- **证据**: `[ASM-VERIFIED]`（`___sbh_find_block` 调用点交叉引用定位到本函数）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x620477AF`（`_CRT_INIT` 退出路径，本批外）
- **置信度**: high

### `0x62049BB8` — `__sbh_free_block`
- **大小**: 809 B
- **摘要**: `__sbh` 小堆的「块归还」：合并前后相邻空闲单元（16 字节粒度，`>>4` 索引 63/64 位图），维护 `a1[0]`/`a1[1]`/`result[v4+17]`/`result[v4+49]` 两套位图与 `+4` 起的计数数组；整块 32 KB 全空时 `VirtualFree(...,0x4000)` 反提交并压缩 region 数组。
- **证据**: `[PSEUDO-ONLY]`（`VirtualFree`/`HeapFree`/`__sbh_alloc_block` 调用点经 `.asm` 交叉引用定位到本函数）
- **调用者**: `0x62047567`（`_free`）, `0x620493DC`（`_realloc`）
- **被调者**: `0x62046FB0`
- **置信度**: medium（判定为 `__sbh_free_block` 属强推断：与 `_free`/`_realloc` 的调用关系、`>>4` 粒度 63 槽位图、32 KB region 尺寸全部吻合；但 `.asm` 里 `___sbh_*` 是折叠的独立条目，符号名未逐字落到本函数地址）

### `0x6204AAAE` — `__sbh_heap_init_region`
- **大小**: 324 B
- **摘要**: 虚拟内存（类型 2）堆的 region 初始���：`HeapAlloc(0x2020)` 取 region 描述符 + `VirtualAlloc(0x400000, MEM_RESERVE)` + `VirtualAlloc(0x10000, MEM_COMMIT)`；初始化 1024 项 `{size=240, 241}` 目录，前 16 项 size 记 -1，并挂入全局环形链 `off_620584C8`/`lpMem`。
- **证据**: `[ASM-VERIFIED]`（`VirtualAlloc`/`HeapAlloc` 调用点交叉引用定位）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x6204996E`（`_heap_init`）, `0x6204ADA6`
- **被调者**: `0x6204C850`
- **置信度**: medium

### `0x6204ABF2` — `__sbh_region_release`
- **大小**: 86 B
- **摘要**: 释放一个 region 描述符：`VirtualFree(desc[4], 0, 0x8000)`；若是当前缓存 region（`off_6205A4E8`）则前移；若是静态首 region（`&off_620584C8`）则把 `dword_620584D8` 置 -1，否则从双向链摘除并 `HeapFree`。
- **证据**: `[PSEUDO-ONLY]`（`VirtualFree`/`HeapFree` 调用点经 `.asm` 交叉引用定位到本函数）
- **调用者**: `0x6204AC48`
- **置信度**: medium

### `0x6204AC48` — `__sbh_decommit_pages`
- **大小**: 194 B
- **摘要**: 按需 `VirtualFree(...,0x1000,0x4000)` 反提交空闲页，每反提交一页把目录项置 -1、`--dword_6205B83C`（该全局是「已提交页数」计数器）、维护最低空目录指针 `v1[3]`，计数减到 0 提前结束；某 region 目录全空则调 `sub_6204ABF2` 释放该 region。
- **证据**: `[PSEUDO-ONLY]`（`VirtualFree` 调用点交叉引用定位；`dword_6205B83C` 的 `dec` 在 `.asm` 中可见）
- **调用者**: `0x6204AD61`（`dword_6205B83C` 达 32 时以参数 `0x10` 调用）
- **被调者**: `0x6204ABF2`
- **置信度**: medium

### `0x6204AD0A` — `__sbh_ptr_to_block`
- **大小**: 87 B
- **摘要**: 由用户指针反查所属 region 与块内位置：在全局 region 环形链中找 `desc[4] < p < desc[5]`；要求 16 字节对齐且页内偏移 `>=0x100`；输出 `*a2`=region 描述符、`*a3`=`p & 0xFFFFF000`（页基址），返回该块首地址（`page + 8 + ((off-0x100)>>4)`）。不命中返回 0。
- **证据**: `[ASM-VERIFIED]` `cmp eax,[ecx+10h]`/`jbe`、`test al,0Fh`、`and cx,0F000h`、`sar eax,4`、`lea eax,[eax+ecx+8]`
- **调用者**: `0x62047567`（`_free`）, `0x620493DC`（`_realloc`）, `0x6204970B`（`_msize`）
- **置信度**: high

### `0x6204AD61` — `__sbh_block_release`
- **大小**: 69 B
- **摘要**: 把块归还到 region 目录：`*(region + 8*((addr-region[4])>>12) + 24) += *chain`、清 `*chain`、`next=241(0xF1)`；当目录项累计到 `0xF0(240)` 时 `++dword_6205B83C`，到 32 就 `sub_6204AC48(16)` 反提交页。
- **证据**: `[ASM-VERIFIED]` `sar ecx,0Ch`、`lea eax,[eax+ecx*8+18h]`、`cmp dword ptr [eax],0F0h`、`mov dword ptr [eax+4],0F1h`、`cmp dword_6205B83C,20h`、`push 10h` / `call sub_6204AC48`
- **调用者**: `0x62047567`, `0x620493DC`
- **被调者**: `0x6204AC48`
- **置信度**: high

### `0x6204ADA6` — `__sbh_alloc_units`
- **大小**: 520 B
- **摘要**: 虚拟内存（类型 2）堆的「分配 n 个 16 字节单元」：先扫每个 region 的目录找连续空闲段（`sub_6204AFAE`），找不到就 `VirtualAlloc(...,0x1000,4)` 提交新页并造 240 项目录，再把首段标记已用、更新目录/计数器，返回块指针（`i+64`），块首字节记 `n`。
- **证据**: `[ASM-VERIFIED]`（`VirtualAlloc` 与 `sub_6204AFAE` 调用点交叉引用定位）+ `[PSEUDO-ONLY]` 细节
- **调用者**: `0x6204768E`（`_malloc`）, `0x62048F07`（`_calloc`）, `0x620493DC`（`_realloc`）
- **被调者**: `0x6204AAAE`, `0x6204AFAE`, `0x6204C850`
- **置信度**: medium

### `0x6204AFAE` — `__sbh_alloc_in_block`
- **大小**: 292 B
- **摘要**: 在单个 region 的目录里找 `a3` 个连续空闲单元并标记占用（`*p = a3`），处理「当前块尾部剩余空间」（`a1+4`）与从块头回卷扫描两种情况，返回块指针（等价式 `16*(block+8) - 15*a1`）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x6204ADA6`
- **置信度**: medium（「找连续空闲单元并打标记」确定；回卷分支的边界条件未逐条核汇编）

### `0x6204B0D2` — `__sbh_resize_in_block`
- **大小**: 169 B
- **摘要**: 在**不移动数据**的前提下调整块大小：若现有单元数 `v4 > a4` 就缩短（`*chain=a4`、目录计数加回差量，返回 1）；若 `v4 < a4` 则检查后面是否有足够连续空单元，够则延长并移动 region 的「当前块游标」，否则返回 0（由调用方退化为重新分配 + 拷贝）。
- **证据**: `[PSEUDO-ONLY]`
- **调用者**: `0x620493DC`（`_realloc`）
- **置信度**: medium

### `0x6204BE0A` — `_CxxSetUnhandledExceptionFilter`
- **大小**: 17 B
- **摘要**: `SetUnhandledExceptionFilter(__CxxUnhandledExceptionFilter)` 并缓存旧值到 `lpfn`（C++ 运行库构造期安装自己的 UEF）。
- **证据**: `[ASM-VERIFIED]` `push offset ?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` / `call ds:__imp_SetUnhandledExceptionFilter` / `mov lpfn,eax`
- **调用者**: 无（经 `.data:62058020` 的 C++ 初始化表调用）
- **置信度**: high

### `0x6204BE1B` — `_CxxRestoreUnhandledExceptionFilter`
- **大小**: 13 B
- **摘要**: 恢复原 UEF：`SetUnhandledExceptionFilter(lpfn)`。
- **证据**: `[ASM-VERIFIED]` `push lpfn` / `call ds:__imp_SetUnhandledExceptionFilter`
- **调用者**: 无（经 `.data:62058034` 的 C++ 退出表调用）
- **置信度**: high

### `0x6204C599` — `_ld12tod`
- **大小**: 22 B
- **摘要**: 12 字节 MS 长双精度 → `double`：`_ld12cvt(a1, a2, dword_6205A888)`。
- **证据**: `[ASM-VERIFIED]` `push offset dword_6205A888` / `call __ld12cvt`
- **调用者**: `0x6204C63F`
- **置信度**: high

### `0x6204C5AF` — `_ld12tof`
- **大小**: 22 B
- **摘要**: 同上但目标为 `float`：`_ld12cvt(a1, a2, dword_6205A8A0)`。
- **证据**: `[ASM-VERIFIED]` `push offset dword_6205A8A0` / `call __ld12cvt`
- **调用者**: `0x6204C69A`
- **置信度**: high

### `0x6204C63F` — `_atodbl`
- **大小**: 45 B
- **摘要**: `__strgtold12` 把字符串解析成 MS 长双精度，再 `sub_6204C599` 转 `double` 存回 `*a1`（`atof` 家族的 `_atodbl`）。
- **证据**: `[ASM-VERIFIED]` `call ___strgtold12` + `call sub_6204C599`
- **调用者**: `__fassign+0x12`（本批外）
- **被调者**: `0x6204C599`, `0x6204E1A5`
- **置信度**: high

### `0x6204C69A` — `_atoflt`
- **大小**: 45 B
- **摘要**: 同上但输出 `float`（`_atoflt`）。
- **证据**: `[ASM-VERIFIED]` `call ___strgtold12` + `call sub_6204C5AF`
- **调用者**: `__fassign+0x2D`（本批外）
- **被调者**: `0x6204C5AF`, `0x6204E1A5`
- **置信度**: high

### `0x620505EE` — `_strftime_impl`
- **大小**: 250 B
- **摘要**: 带 `%` 格式化的时间串生成器：`InterlockedIncrement(&dword_6205BB60)` 做重入保护（`dword_6205BB5C` 非 0 时改用 `_lock(19)`），逐字符拷贝，遇 `%` 时处理可选的 `#` 修饰位（写 `dword_6205BB54`）后 `_expandtime(fmtch, a4, &out, &remain, buffer)`；对 `off_6205A67C` 双字节字符前导（`[..+1] & 0x80`）多输出一个字节；缓冲耗尽返回 0，否则补 `'\0'` 并返回已写长度。
- **证据**: `[ASM-VERIFIED]` `cmp al,25h`、`and dword_6205BB54,0`、`cmp byte ptr [esi],23h`、`call __expandtime`、`test byte ptr [edx+ecx*2+1],80h`、`_lock(0x13)`/`_unlock(0x13)`
- **调用者**: 无（IDA 未记录；`.asm` 仅一处 `620505E5↑p`，属 CRT 内部间接引用）
- **被调者**: `0x6204B36E`, `0x6204B3CF`, `0x620506E8`
- **置信度**: medium（`_expandtime` 与 `%`/`#` 处理把它锁定为 `strftime` 家族；**但 5 个参数的顺序与标准 `strftime(buf,size,fmt,tm)` 不符**，可能是 VC6 内部变体，具体形参语义未定）

## 批次小结

### 本批发现的关键线索（按价值排序）

1. **⚠️ 本批与 Bug #6（音量偏小）基本无关 —— 必须说清楚，避免档案污染。**
   37 个函数里 34 个是 VC6 静态 CRT（堆 / 异常 / long double / strftime），2 个是 `CMusic` 纯转发 thunk，1 个 `type_info` 构造。**本批没有任何音量换算、厘贝、淡入淡出、`acmStream*`、ADPCM 代码。** 任务书里对 B011 的预期（「可能是 `CDS::SetVolume` 的上游/辅助换算」）**经核实不成立**。

2. **真正与 Bug #6 相关的常量在【本批外】，已顺手定位，建议主程派专批：**
   - `0x62044450` `CDS::SetFadeOut(this, obj, ms)` → `sub_62044480`，后者调 `sub_62042A00(v5, -4700, ms)`。
     **`-4700` 就是厘贝**（DirectSound 音量单位 = 1/100 dB，`-4700` = **-47 dB**）。淡出目标取 **-47 dB 而不是 -10000（-100 dB 静音）**，这是「淡出后仍有残响 / 整体偏小」的直接嫌疑点。
   - `0x62042A00`（373 B）含本区域唯一的 **1000 倍数量级换算 + 插值**：
     - `this[71] = (double)a3 * 0.001 + this[70]` ← `a3`(ms) × 0.001 = **秒**，即淡变时长换算
     - `this[72] = 3.1415926535 * 500.0 / (double)a3` ← 把 ms 换算成角速度（`π*500/ms`），作为逐帧/sample 的线性步长
     - `this[68]`/`this[69]` 存「起点音量」与「差值」，`*this &= ~0x30` 后 `|= 0x10 / 0x20` 是**淡入/淡出方向标志位**
     - `sub_620429B0`（`GetVolume` 的实际取值）只做 `vtable[+24](obj, &v)`，即向 DirectSound 对象要当前音量
     → **结论：IksSnd 的音量曲线不是「对数曲线算出来的」，而是「厘贝线性插值」**（`-4700` 起点 + 按 ms 线性步进）。若 Rust 侧按线性幅度（0.0–1.0）插值，听感会明显偏小 —— 很可能就是 Bug #6 的根因，值得优先验证。
   - `CDS::GetVolume`（`0x62044540`）→ `sub_62044570`（读 `sub_620429B0`）；`CDS::SetVolume`（`0x62044600`）→ `sub_62044640`（**本批外，未读**）。

3. **`0x62049826` = `_heap_select`，解释了本模块的堆行为**：NT5+ 返回 1（纯系统堆），否则默认 3（`__sbh` 小堆，1016 字节阈值）。这说明本批这些 `__sbh_*` 函数在 XP 及以上**通常是死代码**（`dword_6205BEC8` 运行时恒为 1），对音频行为无影响 —— 排除它们可以省掉大量无用功。

4. **`0x62046510` 的 `&&` 语义陷阱**（记录备查）：`0x620461E0`/`0x62046310`/`0x62046510` 三兄弟「命中返回 0、不命中返回 -1」，所以 `0x62046130` 里的 `if (A && B && C)` 读起来像「三者都命中」，实际是「**三者都不命中才走普通 free**」。后续任何人读这段伪 C 都会被绊到。

### 需要主程跟进的事项

- **B011 的批次划分有问题**：`queue.json` 把 `IksSnd` 一大片 CRT 函数分进了 audio 功能域，导致本批 90% 产出对逆向无价值。建议在 `queue.json` 里把这 34 个 CRT 函数改标 `func_domain=crt`（`functions.summary.json` 中它们多数已计入 `library`，但 `func_domain` 仍是 `audio`），避免下一轮重复派人。
- **IDA 会话 `iks-snd` 不存在**（`idb_list` 返回 `{"sessions":[],"count":0}`），本批全程用 `reverse/ida_pseudo/` + `reverse/ida_asm/` 静态文件取证。若后续批次需要 `xrefs_to` 这类只能走 IDB 的查询，需先把 IDB 开起来。
- **Bug #6 建议专门开一批**：`0x62042A00` / `0x620429B0` / `0x620429D0` / `0x62042F90` / `0x62044640`（`SetVolume` 实现体）/ `0x62044480`（`SetFadeOut` 实现体）—— 这 6 个函数构成完整的 IksSnd 音量链路，且都不大（188–373 B）。

### 建议下一批

优先级 1：`CDS` 音量链路专批（上述 6 个函数）。
优先级 2：`IksSnd` 的 `CDS::Play`/`Load` 与 `acmStream*` 音频格式转换（Bug #6 的第二个怀疑点：8-bit/16-bit 混用或 ADPCM 解码增益）。
优先级 3：本批的 CRT 尾巴一次性归档，不必再单独派人。
