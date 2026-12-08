# B103 · IksBase · IPF 关闭/挂载与 CMem 锁封装 (content_key=f94f3c22d8a2)

- 批次 ID: B103
- content_key: f94f3c22d8a2
- 模块: IksBase
- 功能域: 队列标注 `audio`；**实测为 file-io + mem + log 混合**（无 audio 相关，域标注有误，见小结）
- 处理函数数: 10
- 已确认: 10 / 存疑: 0
- 完成时间: 2026-12-08T11:19:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`（逐函数读 `proc near` … `endp` 全文）
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- imagebase `0x62000000`
- 10 个 EA 全部汇编/伪 C 双向对照，一致处标 `[ASM-VERIFIED]`

## 承接上下文（来自本人上一批 `ea3853ef695e`）

`CIpfRead` 布局已钉死：`+0` vftable / `+4` `m_status` / `+8` `m_pIpf`（目录索引）/ `+0xC` `m_pReader`（数据流）。
本批的 `SetLastError`（`0x620034C0`）**从汇编正面确认了 `+4` 就是状态字**，与上一批由「各方法写 `[esi+4]`」反推的结论完全吻合，互为佐证。

---

## 函数明细

### `0x620034C0` — `CIpfRead::SetLastError` (`?SetLastError@CIpfRead@@IAEXK@Z`)
- **大小**: 10 B
- **摘要**: 写状态字。`this->m_status = a2`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `4651–4660`：`mov eax,[esp+arg_0] / mov [ecx+4],eax / retn 4`。伪 C `2424–2427` 一致。
- **调用者**: 仅 `.rdata:off_62029918` 导出表（无直接 `call`）
- **置信度**: high
- **备注**: 同批未收但同族：`0x620034D0` `ResetLastError`（置 0）、`0x620034E0` `GetLastError`（读回），三者一组，语义明确。

### `0x62003500` — `AdmCMem::CRITICAL_SECTIONEX::CRITICAL_SECTIONEX` (`??0CRITICAL_SECTIONEX@AdmCMem@@QAE@XZ`)
- **大小**: 14 B
- **摘要**: 临界区封装构造。`InitializeCriticalSection(this)`，返回 `this`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `4712–4722`：`mov esi,ecx / push esi / call ds:__imp_InitializeCriticalSection / mov eax,esi / retn`。伪 C `2452–2456` 一致。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **备注**: `CRITICAL_SECTIONEX` 的 `this` **就是** `_RTL_CRITICAL_SECTION` 本体（直接传 `ecx` 给 `InitializeCriticalSection`），即这是个零开销的 RAII 包装，不是持有指针的智能句柄。

### `0x62003520` — `AdmCMem::CRITICAL_SECTIONEX::operator=` (`??4CRITICAL_SECTIONEX@AdmCMem@@QAEAAU01@ABU01@@Z`)
- **大小**: 22 B
- **摘要**: 临界区按值拷贝。`rep movsd` 搬 **6 个 dword = 0x18 字节**，返回 `this`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `4746–4762`：`mov ecx,6 / rep movsd`。伪 C `qmemcpy(this, a2, 0x18u)` 一致，`0x18 = 6*4` 印证 `CRITICAL_SECTIONEX` 结构体大小恰为 24 字节。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **重要**: 这是**逐字节复制一个已初始化的 `CRITICAL_SECTION`**，复制出来的副本与原对象共享内核事件、但 `LockCount`/`OwningThread` 等字段被各自独立维护 —— 这是个**危险操作**，Win32 文档明确不支持按值拷贝临界区。见小结「需要主程跟进」。

### `0x62006400` — `CIpfRead::CloseIPF` (`?CloseIPF@CIpfRead@@QAEHXZ`)
- **大小**: 153 B
- **摘要**: 关闭归档，两级释放。先释放 `+0xC` 数据流（`sub_62005BA0` 收尾 + 池释放）并清零；再释放 `+8` 目录索引（先池释放其 `+4` 子指针，再把 `+4/+8/+0xC` 清零，最后池释放对象本身）并清零。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11030–11096`。`mov esi,[edi+0Ch]` → `cmp esi,ebx`(`ebx=0`) → `call sub_62005BA0` → `call sub_6200DC70` → `mov [edi+0Ch],ebx`；随后 `mov esi,[edi+8]` → `mov eax,[esi+4]` → `call sub_6200DC70`（释放子指针）→ `mov [esi+4],ebx`/`[esi+8]`/`[esi+0Ch]` 三清 → `call sub_6200DC70`（释放外层）→ `mov [edi+8],ebx`。全程持 `ms_cs`，SEH 保护。返回 1（伪 C `return 1`）。
- **调用者**: `CIpfRead::~CIpfRead+0x3C`、`CIpfRead::OpenIPF+0x44`
- **置信度**: high
- **备注**: 与 `OpenIPF`（`0x62006300`）严格配对；`OpenIPF` 开头的「若 `this[2] || this[3]` 先 CloseIPF」正是这两个成员，交叉一致。

### `0x62006550` — `CIpfRead::CloseInternalFile` (`?CloseInternalFile@CIpfRead@@QAEHPAUtagInternalFile@AdmIpfRead@@@Z`)
- **大小**: 108 B
- **摘要**: 关闭归档内成员文件。加锁 → `sub_62005F50` 从成员表摘除并释放 → 返回码存 `m_status` → 返回 `(status == 0)`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11177–11221`（`retn 4` 单参）。`mov [esi+4],edi` 后 `xor eax,eax / test edi,edi / setz al` 生成布尔返回。伪 C `5844–5853` 一致。
- **调用者**: `sub_62006B70+0x350`、`sub_62006F60+0x5B`
- **置信度**: high
- **备注**: 与 `OpenInternalFile`（`0x620064A0`，上批已建档）配对，两者都用 `+0xC`（`m_pReader`）作 `this` 传给底层。

### `0x62006710` — `CIpfRead::SetInternalFilePointer` (`?SetInternalFilePointer@...`)
- **大小**: 118 B
- **摘要**: 定位成员读写游标。加锁 → 三参转调 `sub_620060F0(m_pReader, file, offset, origin)` → 返回码存 `m_status` → 返回 `(status == 0)`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11415–11450`（`retn 0Ch` 三参）。`mov eax,[esp+18h+arg_8] / mov ecx,[esp+18h+arg_4] / mov edx,[esp+18h+arg_0] / push eax / push ecx / mov ecx,[esi+0Ch] / push edx / call sub_620060F0` 参数顺序完整可见；`setz al` 布尔返回；`mov [esi+4],edi` 存状态。
- **调用者**: `sub_62007280+0x68`、`sub_62007410+0x7F`（`pIOProc` 的 `MMIOM_SEEK` 与 `MMIOM_WRITE` 路径）；`.rdata:off_62029918`
- **置信度**: high
- **备注**: 伪 C 签名 `(this, tagInternalFile*, unsigned int, int)` 与汇编三参 + `retn 0Ch` 一致。

### `0x62006880` — `InstallIPFProc` (`?InstallIPFProc@@YAHXZ`)
- **大小**: 84 B
- **摘要**: 向 MMIO 子系统注册 IPF 两个扩展名。按 `Addend` 引用计数懒注册：首次注册 `'IPFE'`（`0x20465049`）与 `'PAK '`（`0x204B4150`），flags `0x10010000`；任一失败返回 0，否则 1。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11617–11653`。`push offset Addend / call InterlockedIncrement / test eax,eax / jnz loc_620068CD`；`push 20465049h / push offset pIOProc / push 10010000h / call mmioInstallIOProcA`，第二次 `push 204B4150h`。`Addend` 静态初值确认为 `Addend dd 0FFFFFFFFh`（`50808`），故首个调用 `Increment` 返回 0 进入注册体。
- **FOURCC 解码**（小端，直接由字面量得出）：
  - `0x20465049` → `'I','P','F',' '` = **`.IPF`**（含尾随空格）
  - `0x204B4150` → `'P','A','K',' '` = **`.PAK`**（含尾随空格）
- **调用者**: `CIdxRead::CIdxRead(void)+0x1D`、`CIdxRead::CIdxRead(CIdxRead const&)+0x48`
- **置信度**: high
- **重要**: 上一批我只推断了「`pIOProc` 挂进 MMIO」，本函数**正面确认了挂载点与两个扩展名**，并把入口条件钉在 `CIdxRead` 构造上 —— 即**任何 `CIdxRead` 实例化都会触发 IPF/PAK 注册**。

### `0x6200A580` — `CLog::Close` (`?Close@CLog@@AAEJXZ`)
- **大小**: 30 B
- **摘要**: 关日志文件。句柄非 `INVALID_HANDLE_VALUE` 时 `CloseHandle` 并复位为 `-1`；恒返回 0。
- **证据**: `[ASM-VERIFIED]` — 汇编 `19417–19432`：`mov eax,?ms_hFile@CLog@@0PAXA / cmp eax,0FFFFFFFFh / jz loc_6200A59B`；`push eax / call ds:__imp_CloseHandle / mov ?ms_hFile@CLog@@0PAXA,0FFFFFFFFh`。伪 C `10519–10527` 一致。
- **调用者**: `CLog::~CLog+0x1E`（唯一调用点）
- **置信度**: high
- **备注**: `ms_hFile` 初值即 `dd 0FFFFFFFFh`（`50826`），故「未打开过」与「已关闭」用同一个哨兵，`Close` 幂等。

### `0x6200A600` — `CLog::SetLogFileName` (`?SetLogFileName@CLog@@QAEJPBD@Z`)
- **大小**: 30 B
- **摘要**: 设置日志文件名（仅在尚未打开时）。若已有句柄返回 `0x0F1210201`（`-249495039`，已在用错误）；否则转 `CLog::Open(a2)`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `19499–19514`：`cmp ?ms_hFile@CLog@@0PAXA,0FFFFFFFFh / jz loc_6200A611`；非空支 `mov eax,0F1210201h / retn 4`；空支 `mov eax,[esp+arg_0] / push eax / call ?Open@CLog@@AAEJPBD@Z / retn 4`（尾调，`Open` 的返回值直接成为本函数返回值）。伪 C `10551–10557` 的 `-249495039` 同值。
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **`CLog::Open` 行为（`0x6200A4xx` 区，非本批 EA，但本函数依赖，一并记录）**: `sub_6200A530` 取模块目录拼路径 → `lstrcatA` 接文件名 → `CreateFileA(0x40000000=GENERIC_WRITE, share=1, CREATE_ALWAYS=4, flags=0x8000080)` → `SetEndOfFile` 截断。即**每次打开都清空日志**。失败码 `0x41210101`。

### `0x620068E0` — `UnInstallIPFProc` (`?UnInstallIPFProc@@YAXXZ`)
- **大小**: 445 B（本批最大）
- **摘要**: 反注册 IPF 并拆掉全局归档缓存。引用计数归零后：懒建全局 `std::map` 缓存 → 遍历所有缓存的 `CIpfRead*`，逐个「收尾子对象（`sub_62007740`）→ `~CIpfRead` → 池释放」→ 清空 map → `mmioInstallIOProcA(.., NULL, 0x20000)` 卸载两个扩展名 → 再按第二层引用计数释放 map 本体（`_Lockit` 保护下取 `dword_62030620` 全局块并释放）。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11664–11792`（含 `FUNCTION CHUNK AT 6200A040`）。要点：
  - 双层引用计数：`Addend`（`0xFFFFFFFF` 初值，与 `InstallIPFProc` 共享）与 `dword_6202B2C4`（同为 `0xFFFFFFFF` 初值，`50816`）
  - `push 10h / call sub_6200DBE0` → 池分配 16 字节 map 壳 → `call sub_6200A3A0` 就地构造（`sub_6200A3A0` 写 `[esi]`、`[esi+1]`、`[esi+8]` 三字节后转 `sub_6200A3D0`，是 `std::map` 的就地初始化）
  - 遍历：`mov esi,[eax+10h]` 取容器 `+0x10` 处的元素指针 → `lea ecx,[esi+10h] / call sub_62007740`（清 `CIpfRead` 的 `+0x10` 子对象）→ `mov ecx,esi / call ??1CIpfRead@@UAE@XZ` → `push esi / call sub_6200DC70`
  - 迭代：`lea ecx,[esp+28h+var_14] / call sub_62008F70`（`std::_Tree` increment，内部用 `dword_62030620` 作哨兵）
  - 卸载：`push 20000h / push ebx(0) / push 20465049h / call mmioInstallIOProcA`，`0x204B4150` 同
  - 二次释放：`??0_Lockit@std@@QAE@XZ` → `dec dword_62030624`，归零则取 `dword_62030620` 并置 0 → `??1_Lockit` → 非空则 `sub_6200DC70` → 最后 `sub_6200DC70`(map 壳) + `mov dword_62030628, ebx(0)`
- **调用者**: `CIdxRead::~CIdxRead+0xC`、`.rdata:off_62029918`
- **置信度**: high（控制流完整可见；`sub_6200A3A0`/`sub_6200A3D0`/`sub_62007740`/`sub_62008F70`/`sub_62009870` 五个 helper 只做了签名与首尾读取，未逐条深挖 —— 但它们在 `UnInstall` 中的作用位可从调用点上下文确定，故整体判 high）
- **重要发现**: 本函数**证明 IksBase 维护一张全局 `CIpfRead*` 缓存表**（`dword_62030628` 指向的 map 壳，元素在 `+0x10`），且反注册时会主动析构所有缓存实例。`dword_62030620` 在这条路径里是 `_Tree` 的**哨兵空结点**，`dword_62030624` 是其引用计数 —— 这是我在上一批报告之外的**第三个 STL 相关全局**，见小结。

---

## 批次小结

- **已确认 10 / 存疑 0**
- **本批是纯业务吗：是。** 10 个 EA 全部自研：
  - `CIpfRead` 4 个（CloseIPF / CloseInternalFile / SetInternalFilePointer / SetLastError）
  - `CLog` 2 个（Close / SetLogFileName）
  - `AdmCMem::CRITICAL_SECTIONEX` 2 个（构造 / 拷贝赋值）
  - IPF 子系统注册 2 个（InstallIPFProc / UnInstallIPFProc）
  - **未命中 zlib 区间 `0x6200E280–0x620156E0`，也未命中 STL map 区间 `0x6200A6B0–0x6200B6B0`**（注意 `0x6200A580`/`0x6200A600` 虽落在 `0x6200A6B0` 之前，属 `CLog`，边界正确）
- **关键线索**：
  1. **IPF 注册的两个 FOURCC 已确定**：`0x20465049` = `.IPF␠`、`0x204B4150` = `.PAK␠`（各带尾随空格）。`InstallIPFProc` 由 `CIdxRead` 构造触发 —— 上次我只说「要一并移植 `pIOProc`」，现在是确定结论。
  2. **`CRITICAL_SECTIONEX` 是零开销 RAII 包装**，`this` 即临界区本体，结构体 `0x18` 字节；但它提供了**按值拷贝**语义（`rep movsd` 6 次），这在 Win32 下是未定义行为。
  3. **`UnInstallIPFProc` 揭露了全局 `CIpfRead` 缓存表**：`dword_62030628` = map 壳指针，元素偏移 `+0x10`；`dword_62030620` = `_Tree` 哨兵空结点，`dword_62030624` = 该哨兵引用计数。
  4. 错误码族：`0x4111xxxx`（IPF 读侧，如 `0x411100FF` 打开失败 / `0x411100FE` 求大小失败 / `0x411100FC` 读失败）、`0x311100FD`（内存不足）、`0x0F12xxxx`（`CLog`，如 `0x0F1210201` 已占用）、`0x41210101`（`CLog::Open` 失败）。
- **需要主程跟进**：
  1. **域标注错误（第三次）**：queue 标 `audio`，本批无任何 audio 代码。实测 = file-io（IPF）+ mem（临界区封装）+ log（CLog）。建议改域。
  2. **`operator=` 的临界区按值拷贝必须处理**：`0x62003520` 复制 24 字节已初始化的 `CRITICAL_SECTION`。若移植时保留该赋值，会有两个对象共享同一内核事件但各自 `LockCount`，导致解锁错乱。**建议移植时改为不可拷贝（删除 `operator=`）**，或在所有调用点改为重新 `InitializeCriticalSection`。
  3. **`SetLogFileName` 只能设一次**：一旦 `ms_hFile != -1` 就永久返回错误，且 `CLog::Open` 用 `CREATE_ALWAYS` 清空文件。移植时若中途换日志文件名会静默失败（返回 `0x0F1210201`），上层未必检查 —— 建议在移植里显式处理该错误码。
  4. **新增第三个 STL 全局 `dword_62030620`（+ 计数 `dword_62030624`）**，与已采纳的 `0x62030660`、`0x62030668` 不是同一个。这三个哨兵分属：`0x62030660`（STL map 区那批）、`0x62030668`（`CMMTimer`）、`0x62030620`（IPF 全局缓存表）。**建议一并加入哨兵表**，否则 `sub_62008F70` / `sub_62009870` 这类 `_Tree` 函数仍会被当业务代码误分类。

## 附：待补派函数跟踪

主程点名关注的两个 `CMMTimer` 关键函数 **均未出现在本批 EA 列表中**（本批 10 个 EA 已逐一核对，无 `0x6200BCC0` / `0x6200B940`）。按约定在此记一笔：

| EA | 名称 | 状态 |
|---|---|---|
| `0x6200BCC0` | `CMMTimer` 工作线程循环（`WaitForMultipleObjects(2, , FALSE, 5000)`，`WAIT_OBJECT_0` → `sub_6200BD10`，`WAIT_OBJECT_0+1` → 退出） | **仍未建档** |
| `0x6200B940` | `CMMTimer::~CMMTimer` 清理链（`sub_6200BC90` 停表 → `CloseHandle` 线程/事件 → `sub_6200C980` 清表 → `~CTimeCounter`） | **仍未建档** |

本人已建档的相关联函数：`0x6200BBD0`（启表）、`0x6200BC90`（停表）、`0x6200BD10`（派发扫描）—— 见 `DONE-ck-ea3853ef695e-IksBase-ipfread-clog-cmmtimer.md` 与 `DONE-ck-2d4f277f1b62-IksBase-cmmtimer-dispatch.md`。上面两个一旦被抽到，建议与这三个合并成完整的 `CMMTimer` 生命周期档案。
