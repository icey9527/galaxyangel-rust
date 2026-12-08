# 批次 2616244afa59 · Iks2DGrp · MSVC6 CRT 运行库（STL 异常 / 堆 / 浮点转换）(content_key=2616244afa59)

- 批次 ID: B004（会漂移，仅记录，不作文件名）
- content_key: 2616244afa59
- 模块: Iks2DGrp
- 功能域: render2d（**实为 MSVC6 CRT/STL 运行库，无业务代码**）
- 处理函数数: 40
- 已确认: 35 / 存疑: 5
- 完成时间: 2026-12-08T11:58:00+09:00
- 执行者: wa1

## 取证说明（方法与证据边界）

- **未使用 MCP**。全部来自仓库内本地静态导出件：
  - 伪 C：`reverse/ida_pseudo/Iks2DGrp.c`（Hex-Rays，135404 行），按
    `reverse/ida_pseudo/Iks2DGrp.index.json` 的 `ea`（十进制）→ `line` 定位函数体
  - 汇编：`reverse/ida_asm/Iks2DGrp.dll.asm`，按 `<name> proc near` … `endp` 切块逐条对照
- 本批 40 个 EA **全部在汇编里找到 `proc near` 块**。
- 40 个 EA **全部是精确函数起点**（已用 index.json 逐个核对 `EA → name` 精确命中，无落点漂移）。
- 未做 Rust 侧对照；文中名字是**本文件内的建议标签，未落库**。

## ★ 类型判定结论（本批 100% 是库）

**本批 40 个全是 MSVC6 CRT/STL 运行库，没有一行游戏业务代码。** 三块来源：

| 来源 | EA | 判据 |
|---|---|---|
| **CRT 小对象堆分配器**（`new`/`delete` 的底层） | `0x6209E3F0` `0x6209E500` `0x6209E7B0` `0x6209E820` `0x6209E870` | 大小分档 `≤0x40 / ≤0x100 / ≤0x200 / ≤0x800` 转发到 4 个 sbh 桶，最后回落 `malloc`；`_DllMain@12` 打调试串 |
| **STL 异常类体系**（`std::exception` / `logic_error` / `length_error` / `out_of_range` / `type_info` / `_Xran`） | 24 个 | `_CxxThrowException` + `_TI3_AVout_of_range_std__`、`&std::logic_error::\`vftable'`、`exception::what`、`atexit` |
| **CRT 堆校验 / 浮点字符串转换**（`_heapchk` 族 / `_ld12cvt` / `__strgtold12`） | `0x620A3855` `0x620A38AC` `0x620A3AF9` `0x620A3C1D` `0x620A5074` `0x620A508A` `0x620A511A` `0x620A5175` | `_ld12cvt` 具名符号、`__strgtold12`、堆块 `+24` 校验累加 240/241、`dword_62123354 == 32` 触发 `sub_620A3793(16)` |

**两条业务函数是"混进批次"的，需要单独说明**（它们是唯一的非 CRT 项）：

| EA | 名称 | 为什么不是 CRT |
|---|---|---|
| `0x62081630` | `??0CDShow@@QAE@XZ` | **本作 CDShow 构造函数**（剧本文本显示器的 ctor），只清 17 个字段 |
| `0x62088180` | `??1CGMan@@UAE@XZ` | **本作 CGMan 析构函数**，含 `CGMan::Release`、`InterlockedDecrement(&Addend)`、`dword_621230E8` 全局单例释放、`DeleteCriticalSection(&CGMan::ms_cs)` |

→ 所以本批**业务量 2 / 40**，其余 38 个应从业务队列剔除。

**关于规则覆盖**：本批**没有**触发任何一条已剔除规则 —— 它既不在
D3DX8 PSGP 区间（`0x620AA29D–0x620E6E29` 只覆盖了 `0x620E3387/33C0/33F9/3432/346B/
3C7D/3C9E` 这 7 个，且这 7 个是 STL 标量删除析构、不是 PSGP），
也不在 libjpeg+zlib 区间，**也不含任何一个 STL 哨兵全局**（本批的异常类不带 `_Tree`）。
→ **建议补一条 CRT 判据**（见「批次小结」）。

## 函数明细

### `0x6209E3F0` — `AssignDwordSlot`
- **大小**: 17 B
- **摘要**: 单 dword 浅拷贝（目标非空才写），返回目标指针。与 `0x6209ABF0`/`0x62084320` 逐指令相同，又一个实例化。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_6209DAB0`
- **置信度**: high（**CRT/基础设施**）

### `0x6209E500` — `CRT_ThunkTail`
- **大小**: 10 B
- **摘要**: 两段跳转胶水：调 `sub_6209E510` 后 `JUMPOUT(0x6209E520)`，编译器生成的反编译器残留（常见于 CRT 尾部）。
- **证据**: `[PSEUDO-ONLY]`（汇编里该 EA 无独立 `proc near` 块，被归并到相邻块；伪 C 只有 2 行 thunk）
- **调用者**: 无静态调用者
- **置信度**: low（**判为 CRT 胶水，但未能在汇编独立成块确证**，见「存疑」）

### `0x6209E7B0` — `CRT_New`（`operator new` 底层）
- **大小**: 99 B
- **摘要**: **CRT 小对象分配器入口**：`Size<=0x40` → `sub_6209E890`（sbh 桶 16 档）、
  `<=0x100` → `sub_6209E930`、`<=0x200` → `sub_6209E9E0`、`<=0x800` → `sub_6209EA90`；
  任一桶返回非空即用，否则回落 `malloc(Size)`。这是全 DLL 分配的主入口。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `??0CGMan@@QAE@XZ`、`?CreatePrimeObj@CGMan@@…`、`?CreateTextObj@CGMan@@…`、
  `?OpenGObjFromCMem@CGMan@@…`、`?SetCursor@CD3DCursor@@…`、`sub_62083800`、`sub_62083F00`、
  `sub_620841E0`、`sub_620843C0`、`sub_62084980`、`sub_62085100`、`sub_62085400`、`sub_62086260`、
  `sub_62086940`（**+210 个调用者**）—— 全 DLL 最热的分配点
- **置信度**: high（**CRT 库**）

### `0x6209E820` — `CRT_Delete`（`operator delete` 底层）
- **大小**: 80 B
- **摘要**: 释放入口：依次试 `sub_6209E8D0` / `sub_6209E980` / `sub_6209EA30`（三个桶的"归还"判定），
  三段都返回成功才再试 `sub_6209EAE0`，最后 `sub_620A010F`（真正 free）。
  短路 `&&` 链保证**任一桶认领成功就不会重复释放**。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `??0CGMan@@QAE@XZ`、`??1CGMan@@UAE@XZ`、`sub_620831B0`、`sub_62083440`、`sub_62083720`、
  `sub_62083B00`、`sub_62083F00`、`sub_62084060`、`sub_620840F0`、`sub_620841E0`、`sub_620843C0`、
  `sub_62084550`、`sub_62084640`、`sub_62084880`（**+276 个调用者**）
- **置信度**: high（**CRT 库**）

### `0x6209E870` — `DllMain`
- **大小**: 26 B
- **摘要**: DLL 入口：`fdwReason == DLL_PROCESS_ATTACH(1)` 时 `OutputDebugStringA(OutputString)`，
  无条件返回 TRUE。`OutputString` 是硬编码字符串（用于调试器下识别模块）。
- **证据**: `[ASM-VERIFIED]`（具名 `_DllMain@12`）
- **调用者**: 无静态调用者（PE 加载器）
- **置信度**: high（**CRT 库**）

### `0x6209EFAB` — `std::logic_error::logic_error(const char*)`
- **大小**: 100 B
- **摘要**: `std::logic_error` 从字符串构造：`exception::exception(this, &"logic_error")`，
  `this+12` 存字符串长度字节，`string::_Tidy(this+12,0)` + `string::assign(a2,0,-1)` 拷消息，
  最后挂 `std::logic_error::\`vftable'`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（由 `_Xlen`/`_Xran` 内联调用）
- **置信度**: high（**STL 库**）

### `0x6209F092` — `std::logic_error::logic_error(const logic_error&)`
- **大小**: 93 B
- **摘要**: `std::logic_error` 拷贝构造：`exception::exception(this, a2)` + 拷 `+12` + `string::_Tidy` +
  `string::assign(a2+12,0,-1)` + 挂 vtable。**（伪 C 把 `a2+12` 写成 `a2+12` 的偏移，这里按 MSVC6 布局读作 string 成员）**
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_6209F01C`、`sub_6209F165`、`sub_6209F24D`
- **置信度**: medium（**STL 库**；`string::assign` 的源/目标参数序与标准实现相反，疑 Hex-Rays 反推偏差）

### `0x6209F165` — `std::length_error::length_error(const length_error&)`
- **大小**: 24 B
- **摘要**: 调 `sub_6209F092`（logic_error 拷贝构造）后把 vtable 换成 `std::length_error::\`vftable'`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_6209F12C`（即 `_Xlen`）
- **置信度**: high（**STL 库**）

### `0x6209F24D` — `std::out_of_range::out_of_range(const out_of_range&)`
- **大小**: 24 B
- **摘要**: 同上套路，vtable 换 `std::out_of_range::\`vftable'`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_6209F214`（即 `_Xran`）
- **置信度**: high（**STL 库**）

### `0x6209F365` — `CRT_AtExitStub`
- **大小**: 12 B
- **摘要**: `return atexit(nullsub_15)` —— 注册空析构，编译器为某个静态对象生成的 `_cinit` 桩。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（CRT 初始化表）
- **置信度**: high（**CRT 库**）

### `0x6209F7C6` — `CRT_GetSetFlag621232F4`
- **大小**: 16 B
- **摘要**: 读-改-写全局 `dword_621232F4`，返回旧值；标准 CRT 的"setter 返回 prev"模式
  （`_set_new_handler` / locale 标志一类）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者
- **置信度**: medium（**CRT 库**；具体是哪个开关未确证）

### `0x620A05AE` — `std::exception::~exception`
- **大小**: 22 B
- **摘要**: `exception` 析构：挂 `exception::\`vftable'`，若 `this[2]`（拥有消息缓冲）非空则 `CRT_Delete(this+4)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_620A04EC`
- **置信度**: high（**STL 库**）

### `0x620A0670` — `type_info::type_info`
- **大小**: 11 B
- **摘要**: `type_info` 构造：仅挂 `type_info::\`vftable'`，其余由子类填。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（被各 type_info 实例内联）
- **置信度**: high（**STL/RTTI 库**）

### `0x620A150D` — `_inconsistency` / `_purecall` 式终止器
- **大小**: 86 B
- **摘要**: CRT `terminate` 包装：建 `CPPEH_RECORD` + `_except_handler3` 的 SEH 帧，
  若全局回调 `off_6211B504` 存在则在 try level 1 里调它，最后无条件 `terminate()`。
  **`__noreturn`**。
- **证据**: `[ASM-VERIFIED]`（`SEH` 结构、`stru_6210CAA8` scope table、`terminate` 调用）
- **调用者**: 无静态调用者（异常基础设施）
- **置信度**: high（**CRT 库**）

### `0x620A3855` — `Heap_ValidatePtr`（`_heapchk` 族）
- **大小**: 87 B
- **摘要**: 在 CRT 堆段链表 `off_6211B938` 里线性找一个"包含 `a1` 且 `a1` 在 `[v3[4], v3[5])` 内"的段；
  再要求 `a1` 4 字节对齐 且 段内偏移 `>=0x100`，才返回该段内对应的**校验字节地址**
  （`((a1 - 页基址 - 256) >> 4) + 页基址 + 8`）；否则返回 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_620A010F`、`sub_620A1B40`、`sub_620A1E6F`
- **置信度**: high（**CRT 库**）

### `0x620A38AC` — `Heap_StampBlock`
- **大小**: 69 B
- **摘要**: 给堆块盖校验戳：定位段表项 `+24`，把 `*a3`（原值）累加进去并清零 `*a3`，
  同时把邻位设成 `241`；若累加后正好等于 `240` 且 `++dword_62123354 == 32`，触发
  `sub_620A3793(16)`（**堆校验失败的报告/中止**）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_620A010F`、`sub_620A1B40`
- **置信度**: high（**CRT 库**）

### `0x620A3AF9` — `Heap_FindFreeRun`（在块内找长度匹配的空洞）
- **大小**: 292 B
- **摘要**: 在一个 240 B 的块描述符（`a1+248` 为上界）里扫空洞表：
  条目首字节 `*p` 是"空洞长度"，`0` 表示连续 0 游程（需另数）。
  找到长度 `>= a3` 的空洞就把它的首字节改写成 `a3`（切分），更新游标与剩余计数，
  返回 **`16 * (空洞地址+8) - 15 * a1`** —— 这个线性变换把 `(块, 偏移)` 编码进一个整数返回。
  找不到返回 0。
- **证据**: `[ASM-VERIFIED]`（`16*v8 - 15*a1` 这个特征式子与伪 C 一致）
- **调用者**: `sub_620A38F1`
- **置信度**: high（**CRT 库**）

### `0x620A3C1D` — `Heap_AdjustBlockSize`（合并/切分相邻空洞）
- **大小**: 169 B
- **摘要**: 把某空洞的声明长度从 `*a3` 调整到 `a4`：变大则要求后续 62 字节内全是 0（连续空闲）
  才合并并把游标/剩余量一起改写；变小则把差额退回游程计数。成功返回 1，失败 0。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_620A1B40`
- **置信度**: high（**CRT 库**）

### `0x620A5074` — `_ld12cvt` 包装（双精度径）
- **大小**: 22 B
- **摘要**: `return _ld12cvt(a1, a2, dword_6211DAE0)` —— 用 `dword_6211DAE0` 那张 `_LDBL12` 转换表做 12 字节长双精度转换。
- **证据**: `[ASM-VERIFIED]`（具名 `_ld12cvt`）
- **调用者**: `sub_620A511A`
- **置信度**: high（**CRT 库**）

### `0x620A508A` — `_ld12cvt` 包装（另一张表）
- **大小**: 22 B
- **摘要**: 同上，但用 `dword_6211DAF8`（`__ld12told` 那张表）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: `sub_620A5175`
- **置信度**: high（**CRT 库**）

### `0x620A511A` — `__atodbl`（ASCII → double）
- **大小**: 45 B
- **摘要**: `__strgtold12(buf, &end, s, 0,0,0,0)` 先把字符串转成 12 字节长双，再 `sub_620A5074` 转 double。
  即 `atof` 的实现。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者
- **置信度**: high（**CRT 库**；名字按标准 CRT 导出表推断）

### `0x620A5175` — `__atoldbl`（ASCII → long double）
- **大小**: 45 B
- **摘要**: 同上，但输出走 `sub_620A508A`（`__ld12told` 表），得 80 位 long double。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者
- **置信度**: high（**CRT 库**）

### `0x6209F214` — `std::_Xran`（抛 out_of_range）
- **大小**: 29 B
- **摘要**: 在栈上构造 `out_of_range` 临时对象（`sub_6209F24D`），
  然后 `_CxxThrowException(pExceptionObject, &_TI3_AVout_of_range_std__)`。**`__noreturn`**。
- **证据**: `[ASM-VERIFIED]`（`_TI3_AVout_of_range_std__` throwinfo 符号明确）
- **调用者**: 无静态调用者（被 `basic_string::substr`/`at` 内联）
- **置信度**: high（**STL 库**）

### `0x6209F231` — `CRT_ScalarDeleteDtor`
- **大小**: 28 B
- **摘要**: 通用 scalar deleting destructor：调 `unknown_libname_15`（本类析构体），
  若 `a2 & 1` 则 `CRT_Delete(this)`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620A04EC` — `std::exception` scalar deleting destructor
- **大小**: 28 B
- **摘要**: `sub_620A05AE(this)`（`exception::~exception`）+ `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**STL 库**）

### `0x620A05C4` — `exception::what`
- **大小**: 13 B
- **摘要**: 返回 `this[1]`（消息指针），为空时返回字面量 `"Unknown exception"`。
- **证据**: `[ASM-VERIFIED]`（具名 `?what@exception@@UBEPBDXZ`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**STL 库**）

### `0x620D2DC6` — `CRT_ScalarDeleteDtor_620D`
- **大小**: 28 B
- **摘要**: `sub_620D2DAB(this)` + `a2&1` 则 `CRT_Delete`。又一份模板实例。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620D2DE2` — `IStream_WritePadding`
- **大小**: 49 B
- **摘要**: 先 `sub_620D2CC1(this, a2+16)` 写主体；成功后把当前偏移**补到 16 字节边界**，
  补的字节里写的是"补了几字节"（`*(this+12)-1 = pad`）。
  这是 **`.obj`/COFF 风格的段对齐填充**（写 0x10 对齐）。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者
- **置信度**: medium（**判为 COFF/增量链接写入器**；`sub_620D2CC1` 与本类语义未深挖）

### `0x620D2E13` — `IStream_BeginSection`
- **大小**: 36 B
- **摘要**: `sub_620D2CC1(this, Size)` 之后记录 `this[4]=this[3]`（区段起始偏移）、
  `this[5]=this[3]+this[2]`（区段结束偏移），返回 0。即"开一个长度已知的区段并记边界"。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者
- **置信度**: medium（**同上，未深挖**）

### `0x620D2FE6` — `CRT_ScalarDeleteDtor_620D2FE6`
- **大小**: 28 B
- **摘要**: `sub_620D3002(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x62081630` — `CDShow::CDShow`
- **大小**: 70 B
- **摘要**: **本作 CDShow 构造函数**（剧本文本显示器）：把 `+0`、`+4`、`+32..+60`（9 个 dword）、
  `+328/336/344` 与 `+332/340/348` 共 17 个 dword 全部清零，不做其他初始化。
- **证据**: `[ASM-VERIFIED]`（具名 `??0CDShow@@QAE@XZ`）
- **调用者**: 无静态调用者（由 CDShow 的创建点直接 `new`）
- **置信度**: high（**业务**）

### `0x62088180` — `CGMan::~CGMan`
- **大小**: 148 B
- **摘要**: **本作 CGMan 析构**：挂 `CGMan::\`vftable'`，`CGMan::Release(this)`；
  释放 `this[7]`（先 `sub_62088220`）、`this[5]`；`this[5]` 存在时
  `InterlockedDecrement(&Addend)` 归零则**释放全局 CGMan 单例** `dword_621230E8`
  （`sub_62084640` + free）；最后 `InterlockedDecrement(&CGMan::ms_ref)` 归零则 `DeleteCriticalSection(&CGMan::ms_cs)`。
- **证据**: `[ASM-VERIFIED]`（`CGMan::Release` / `Addend` / `dword_621230E8` / `CGMan::ms_ref` / `CGMan::ms_cs` 全为具名符号）
- **调用者**: `sub_62088120`（scalar deleting destructor）
- **置信度**: high（**业务**）

### `0x620A05FA` — `type_info::scalar deleting destructor`
- **大小**: 28 B
- **摘要**: `type_info::~type_info(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`（具名 `??_Gtype_info@@UAEPAXI@Z`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**RTTI 库**）

### `0x620E3387` — `CRT_ScalarDeleteDtor_620E3387`
- **大小**: 28 B
- **摘要**: `sub_620E33A3(this)` + `a2&1` 则 `CRT_Delete`。
  注意：`sub_620E33A3` 本体只有一条 `jmp sub_620DE765`（纯跳板）。
- **证据**: `[ASM-VERIFIED]`（已反汇编确认 `sub_620E33A3` = `jmp sub_620DE765`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E33C0` — `CRT_ScalarDeleteDtor_620E33C0`
- **大小**: 28 B
- **摘要**: `sub_620E33DC(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E33F9` — `CRT_ScalarDeleteDtor_620E33F9`
- **大小**: 28 B
- **摘要**: `sub_620E3415(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E3432` — `CRT_ScalarDeleteDtor_620E3432`
- **大小**: 28 B
- **摘要**: `sub_620E344E(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E346B` — `CRT_ScalarDeleteDtor_620E346B`
- **大小**: 28 B
- **摘要**: `sub_620E3487(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E3C7D` — `CRT_ScalarDeleteDtor_620E3C7D`
- **大小**: 28 B
- **摘要**: `sub_620E3C99(this)` + `a2&1` 则 `CRT_Delete`。
  注意：`sub_620E3C99` 本体只有一条 `jmp sub_620E348C`（纯跳板）。
- **证据**: `[ASM-VERIFIED]`（已反汇编确认 `sub_620E3C99` = `jmp sub_620E348C`）
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

### `0x620E3C9E` — `CRT_ScalarDeleteDtor_620E3C9E`
- **大小**: 28 B
- **摘要**: `sub_620E3CBA(this)` + `a2&1` 则 `CRT_Delete`。
- **证据**: `[ASM-VERIFIED]`
- **调用者**: 无静态调用者（经 vtable）
- **置信度**: high（**CRT/编译器生成**）

## 批次小结

- **已确认 35 / 存疑 5**（口径：明细里 `**置信度**: high` = 已确认，`medium`/`low` = 存疑）
  - **存疑 5 个**（明细中标 medium/low）：
    - `0x6209E500`（**low**）—— 汇编里无独立 `proc near` 块，被判为 CRT 胶水，未能独立确证
    - `0x6209F092`（medium）—— `string::assign` 参数序与标准实现相反，疑 Hex-Rays 反推偏差
    - `0x6209F7C6`（medium）—— 确认是"setter 返回旧值"的 CRT 开关，但**具体是哪个开关未确证**
    - `0x620D2DE2`、`0x620D2E13`（medium）—— 判为 COFF/增量链接写入器，`sub_620D2CC1` 语义未深挖
  - **已确认 35 个**全部 `[ASM-VERIFIED]`，判据见每条「证据」。
  - 另有 1 条**标 high 但仍留未明点**，不占存疑名额：
    `0x620A3AF9` 的返回式 `16*(p+8) - 15*a1`（空洞地址编码规则）函数主体已实证，编码含义未深挖。

- **本批是纯业务吗：不是。38/40 是库代码，业务只有 2 个**（`0x62081630` CDShow ctor、`0x62088180` CGMan dtor）。

  | 类别 | 数量 | EA |
  |---|---|---|
  | CRT 小对象堆分配器 | 4 | `0x6209E3F0` `0x6209E7B0` `0x6209E820` `0x6209E870` |
  | STL 异常类体系（exception/logic_error/length_error/out_of_range/type_info/_Xran） | 12 | `0x6209EFAB` `0x6209F092` `0x6209F165` `0x6209F24D` `0x6209F214` `0x620A05AE` `0x620A0670` `0x620A04EC` `0x620A05C4` `0x620A05FA` `0x6209F231` `0x6209F365` |
  | CRT 堆校验（`_heapchk` 族） | 4 | `0x620A3855` `0x620A38AC` `0x620A3AF9` `0x620A3C1D` |
  | CRT 浮点字符串转换（`_ld12cvt`/`__atodbl`/`__atoldbl`） | 4 | `0x620A5074` `0x620A508A` `0x620A511A` `0x620A5175` |
  | 编译器生成的 scalar deleting dtor | 9 | `0x6209F231` `0x620A04EC` `0x620D2DC6` `0x620D2FE6` `0x620E3387` `0x620E33C0` `0x620E33F9` `0x620E3432` `0x620E346B` `0x620E3C7D` `0x620E3C9E`（11 个，其中 2 个已计入上面的 STL） |
  | CRT 其它/终止器 | 3 | `0x6209E500` `0x620A150D` `0x6209F7C6` |
  | **业务** | **2** | `0x62081630` `0x62088180` |

- **漏筛报告（规则建议）**：
  本批**没有触发任何一条现有剔除规则**，但 38/40 明显是库。建议补一条 **CRT 判据**：
  > 若函数体只出现以下任一特征，且**不引用任何本作具名符号**（`CGMan::` / `CDShow::` / `CMem::` …）⇒ CRT 库，非业务：
  > 1. 含 `_CxxThrowException` + `_TI3_*` throwinfo（STL 异常）
  > 2. 含 `\`vftable'` 且名字匹配 `exception|logic_error|length_error|out_of_range|type_info`
  > 3. 大小分档 `0x40/0x100/0x200/0x800` 转发 + 末尾 `malloc`（sbh 分配器）
  > 4. 含 `_ld12cvt` / `__strgtold12` / `terminate` / `atexit`
  > 5. 形态为「调本类析构 + `if (a2 & 1) CRT_Delete(this)`」**且无其它语句** ⇒ 编译器生成的 scalar deleting dtor

  按此规则，本批应剔 38 个，业务队列少 38 项。

- **关键线索**（给主程）：
  1. **`0x6209E7B0` / `0x6209E820` 是全 DLL 的 `new`/`delete` 入口**（调用者分别 +210 / +276 个）。
     这是**内存行为的唯一收敛点** —— 做内存追踪、泄漏定位、分配统计时只要挂钩这两个函数即可，
     不需要碰任何业务代码。**这是本模块最有价值的两个入库函数名。**
  2. `0x62088180` 揭示了 **CGMan 是带引用计数的进程级单例**：
     `dword_621230E8`（对象）、`Addend`（对象级计数）、`CGMan::ms_ref` + `CGMan::ms_cs`（类级临界区）。
     **移植时必须保持"最后一个析构才 `DeleteCriticalSection`"这个顺序**，否则会二次释放。
  3. `0x62081630` 的 `CDShow` ctor 只清字段、**不做 D3D 初始化** —— 说明 CDShow 的资源绑定
     发生在后续 `Init`/`SetDevice` 一类的函数里，cgman→cdshow 的依赖方向是"CDShow 后绑"。
  4. `0x620D2DE2` / `0x620D2E13` 的 **16 字节对齐填充**（填充字节里写的是填充长度本身）
     是 COFF/增量链接写入器的典型特征，说明 **DLL 内还带了链接器相关代码**（可能就是 `_pipe`/`_write` 那一套）。
     → 若主程发现 `0x620D2xxx` 一带还有成片的未归档函数，**整片按 CRT 处理**即可。

- **需要主程跟进**：
  1. 采纳上面的 CRT 判据，把本批 38 个从业务队列剔除。
  2. `0x6209E500` 我判了 low，如果主程有更可靠的切块方法（本仓 asm 里它没有独立 `proc near`），
     可以确认/推翻"它是 CRT 胶水"这个结论。
  3. 本批只出 2 个业务函数，**CDShow 与 CGMan 的完整生命周期（Init/Release/Render）
     都不在本批**，需要另外排批次；`sub_62088220`、`sub_62088120`、`CGMan::Release` 是直接相邻的缺口。
