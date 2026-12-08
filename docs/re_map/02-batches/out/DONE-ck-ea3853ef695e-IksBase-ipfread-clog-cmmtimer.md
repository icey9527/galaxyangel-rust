# B106 · IksBase · IPF 归档读取 / 日志 / 多媒体定时器 (content_key=ea3853ef695e)

- 批次 ID: B106
- content_key: ea3853ef695e
- 模块: IksBase
- 功能域: 队列标注 `scene`；**实测为 file-io + logging + timer**（三块无 `scene` 相关，域标注有误，见小结）
- 处理函数数: 13
- 已确认: 12 / 存疑: 1
- 完成时间: 2026-12-08T10:58:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`（逐函数读 `proc near` … `endp` 全文）
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- imagebase `0x62000000`；`.text` 段 vaddr `0x1000`，size `0x2463A`
- 全部 13 个 EA 的汇编与伪 C **双向对照过**，结论一致处标 `[ASM-VERIFIED]`

## 关键上下文（非本批，但被反复调用，必须先钉住）

**`CIpfRead` 对象布局**（`this` = ecx）：

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x00` | `??_7CIpfRead@@6B@` vftable | `62006160`: `mov dword ptr [esi], offset ??_7CIpfRead@@6B@` |
| `+0x04` | `ms_status`（最近一次操作返回码/HRESULT 风格） | 各方法 `mov [esi+4], edi` |
| `+0x08` | `m_pIpf`（IPF 目录索引对象，`sub_620052B0` 构造） | `OpenIPF` `mov [esi+8], eax` |
| `+0x0C` | `m_pReader`（IPF 数据流对象，`sub_62005A80` 构造） | `OpenIPF` `mov [esi+0Ch], eax` |

**`AdmIpfRead::tagInternalFile` 布局**（多层指针，实测）：

| 偏移 | 含义 | 证据 |
|---|---|---|
| `+0x1C` | 当前读写游标（字节偏移） | `sub_62006070`: `mov ecx,[esi+1Ch]` 作游标；`sub_62005FC0`: `mov dword ptr [esi+1Ch], 0` |
| `+0x20` | → `AdmIpfRead::tagFileEntry`（目录项） | `sub_62006070`: `mov edx,[esi+20h]` |
| `+0x24` | → 底层 stream（`[+4]` 为 `hFile`） | `sub_62006070`: `mov ecx,[esi+24h]` / `mov edi,[ecx+4]` |

`tagFileEntry + 0x08` = **文件大小**（字节数）。证据：`sub_62006070` 中 `mov eax,[edx+8]` 后 `sub eax,ecx`（大小 − 游标）再与请求长度取 min；`sub_62005FC0` 中 `mov edi,[eax+8]` 直接作为 `ReadFile` 的长度。

**统一加锁模式**：本类所有公开方法（含构造/析构）都在入口 `EnterCriticalSection(&CIpfRead::ms_cs)`、出口 `LeaveCriticalSection`，且用 SEH (`__unwind`) 保证异常路径也放锁。`ms_cs` 定义在 `0x62030670` 附近（`?ms_cs@CIpfRead@@0U_RTL_CRITICAL_SECTION@@A _RTL_CRITICAL_SECTION <0>`），`ms_ref` 初值 **`-1`**（`?ms_ref@CIpfRead@@0JA dd 0FFFFFFFFh`，`0x620318xx` 数据区）。这解释了构造里 `InterlockedIncrement` 返回 0 才 `InitializeCriticalSection`：初值 −1 → 首个实例加到 0。

---

## 函数明细

### `0x62006160` — `CIpfRead::CIpfRead` (`??0CIpfRead@@QAE@PBD@Z`)
- **大小**: 151 B
- **摘要**: IPF 读取器构造。清 `+4/+8/+0C`，装 vftable，按 `ms_ref` 引用计数懒初始化全局临界区，加锁；若传入文件名则直接 `OpenIPF`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `10720–10767` 与伪 C `5684–5700` 逐指令对齐。`push offset ?ms_ref@CIpfRead@@0JA` → `call edi(InterlockedIncrement)` → `test eax,eax` / `jnz loc_620061AF` → `InitializeCriticalSection`；随后 `cmp eax,ebx`(`ebx=0`) 判 `a2 != NULL` 才 `call ?OpenIPF@CIpfRead@@QAEHPBD@Z`。
- **调用者**: `CIpfRead::\`default constructor closure'(void)+2`；`sub_62006B70+19B`（IPF 打开主流程）
- **置信度**: high

### `0x62006280` — `CIpfRead::~CIpfRead` (`??1CIpfRead@@UAE@XZ`)
- **大小**: 127 B
- **摘要**: 析构。重装 vftable 后加锁 `CloseIPF`，再 `InterlockedDecrement(ms_ref)`，减到 0 时再减一次并 `DeleteCriticalSection`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `10860–10896`。`mov dword ptr [esi], offset ??_7CIpfRead@@6B@` → `EnterCriticalSection` → `call ?CloseIPF@CIpfRead@@QAEHXZ` → `LeaveCriticalSection` → `call InterlockedDecrement` → `jnz` → 再 `Decrement` + `DeleteCriticalSection`。注意「减到 0 再减一次」使计数回到 −1，与静态初值 −1 对称，属自研引用计数惯用法，**不是** 双释放 bug。
- **调用者**: `0x62006203`（vector 析构闭包内联点）；`sub_62006220+3A`（`'eh vector destructor iterator'` 包装）
- **置信度**: high

### `0x62006300` — `CIpfRead::OpenIPF` (`?OpenIPF@CIpfRead@@QAEHPBD@Z`)
- **大小**: 252 B
- **摘要**: 打开 IPF 归档。加锁 → 若已有句柄先 `CloseIPF` → 内存池分配 `0x10` 字节目录对象 → 分配 `0x30` 字节并 `sub_62005A80` 构造数据流对象 → `sub_620052B0` 打开文件+解析头 → `sub_62005C90` 建索引 → 失败写 `ms_status` 返回 0，成功返回 1。
- **证据**: `[ASM-VERIFIED]` — 汇编 `10918–11016`。`push 10h; call sub_6200DBE0`（自研 size-class 池分配器，非 CRT `malloc`）、`push 30h; call sub_6200DBE0` + `call sub_62005A80`；`call sub_620052B0`（内含 `CreateFileA` + 读 8 字节头）、`call sub_62005C90`（内含 `repne scasb` 求串长建索引）。返回分支 `xor eax,eax` vs `mov eax,1` 两出口均 `LeaveCriticalSection`。
- **注意**: 伪 C `*(_BYTE *)v3 = (_BYTE)lpFileName;` 与汇编 `mov cl, byte ptr [esp+20h+lpFileName] / mov [eax], cl` 一致，即**确实**把文件名指针的低字节存进新对象 `+0` 字节位。这是把「指针非空」压成 1 字节标志的退化写法（IDA 未能折叠成 `!= NULL`），语义按 `m_bOwned = (lpFileName != NULL)` 理解即可。
- **调用者**: `CIpfRead::CIpfRead+0x71`（`0x620061D6` 前）；`sub_62006B70+1D4`
- **置信度**: high

### `0x620064A0` — `CIpfRead::OpenInternalFile` (`?OpenInternalFile@...`)
- **大小**: 167 B
- **摘要**: 在归档内按文件名打开成员。加锁 → `sub_62005440` 用 `MakeFileID` 做**二分查找**（`imul` 幻数 `0x2AAAAAAB` 除以 12 = 每项 12 字节的排序数组）定位目录项 → `sub_62005E60` 建立成员读写上下文并回填 out 参数 → 成功返回 `tagInternalFile*`；查找失败写 `ms_status = 0xF1FFFFFF`（`-234881025`）返回 NULL。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11118–11163`；`sub_62005440` 内 `call ?MakeFileID@AdmIpfRead@@YAKPBD@Z` + `mov eax,2AAAAAABh / imul edx / sar edx,1` + `jbe` 比较循环 = 标准 `std::lower_bound` 展开。`mov dword ptr [esi+4], 0F1FFFFFFh` 与伪 C `-234881025` 同值。
- **调用者**: `sub_62006B70+0x233`；`.rdata:off_62029918` 导出表（vtable slot）
- **置信度**: high

### `0x620065C0` — `CIpfRead::LockInternalFile` (`?LockInternalFile@...`)
- **大小**: 103 B
- **摘要**: 把成员**整块读进内存**（"lock"=驻留）。加锁 → `sub_62005FC0`：引用计数 `[esi]` 自增，若由 0 变 1 则 `SetFilePointer` 归位、`CMem::Alloc(entry->size)` 分配整块、`ReadFile` 一次读完，并把 out 参数写为 `entry->size`；返回驻留缓冲指针。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11246–11273`；`sub_62005FC0` 汇编 `10478–10520` 内含 `call ?Alloc@CMem@@QAEPAXI@Z`、`call ds:__imp_ReadFile`、`mov [eax], edi`（out = `entry->size`）。`retn 8` 两参确认。
- **注意**: 伪 C 把首参命名 `NumberOfBytesRead`、返回 `int`，均为 IDA 误命名，实际是 `void* LockInternalFile(tagInternalFile*, int* pSize)`（汇编 `retn 8`、返回 `mov eax,esi` 指针）。
- **调用者**: `sub_62006B70+0x2AE`；`.rdata:off_62029918`
- **置信度**: high

### `0x62006630` — `CIpfRead::UnlockInternalFile` (`?UnlockInternalFile@...`)
- **大小**: 94 B
- **摘要**: 释放上一步的驻留块。加锁 → `sub_62006040` 把 `[esi]` 引用计数减一，减到 0 时释放缓冲并把成员上下文复位。返回 void。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11299–11322`，`retn 4`，出口无返回值（`pop esi` 后直接 `retn`），与伪 C `void` 一致。配对函数为 `0x620065C0`。
- **调用者**: `sub_62006B70+0x339`、`sub_62006B70+0x363`
- **置信度**: high

### `0x62006690` — `CIpfRead::ReadInternalFile` (`?ReadInternalFile@...`)
- **大小**: 123 B
- **摘要**: 从成员当前游标读一段。加锁 → `sub_62006070`：`SetFilePointer(hFile, streamBase + cursor)`，长度取 `min(请求, entry->size − cursor)`，`ReadFile` 后推进游标，返回码写 `ms_status`；本函数返回 `(status == 0)`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11351–11388`（`retn 10h` = 4 参），`setz al` 生成布尔返回。`sub_62006070` 汇编 `10570–10610`：`mov eax,[edx+8] / sub eax,ecx / cmp ebp,eax / jb` → 即 `min(nRemaining, requested)`，随后 `call ds:__imp_SetFilePointer` + `ReadFile`。
- **调用者**: `sub_62007280+0x85`、`sub_62007330+0xAA`（`MMIOPROC pIOProc` 的 `MMIOM_READ` 路径）
- **置信度**: high

### `0x62006790` — `CIpfRead::GetInternalFileSize` (`?GetInternalFileSize@...`)
- **大小**: 62 B
- **摘要**: 取成员原始大小。加锁 → 空指针返回 0，否则读 `(*[a2+0x20])+8` 即 `tagFileEntry.size`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11460–11489`：`mov eax,[esp+4+arg_0] / test eax,eax / jz loc_620067BB`；`mov eax,[eax+20h] / mov esi,[eax+8]`。与伪 C `*(_DWORD *)(*((_DWORD *)a2 + 8) + 8)` 等价（`+0x20` = 第 8 个 dword）。
- **调用者**: 仅 `.rdata:off_62029918` 导出/vtable 分发（无直接 `call`）
- **置信度**: high

### `0x620067D0` — `CIpfRead::GetInternalFilePointer` (`?GetInternalFilePointer@...`)
- **大小**: 59 B
- **摘要**: 取成员当前游标。加锁 → 空指针返回 0，否则返回 `a2+0x1C`。
- **证据**: `[ASM-VERIFIED]` — 汇编 `11500–11527`：`mov esi,[eax+1Ch]`。与 `ReadInternalFile`/`SetInternalFilePointer` 用的同一偏移，交叉一致。
- **调用者**: `sub_62007410+0x91`（`pIOProc` 的 `MMIOM_SEEK` 路径）；`.rdata:off_62029918`
- **置信度**: high

### `0x6200BBD0` — `CMMTimer` 内部：启动多媒体定时器（`StartTimerThread` 主体）
- **大小**: 183 B
- **摘要**: 启动 Win32 多媒体定时器。`timeGetDevCaps` 取最小周期并夹紧 → `timeBeginPeriod` → `timeSetEvent(uDelay, uResolution, [this+0x18], 0, 0x11)`（`0x11 = TIME_PERIODIC|TIME_CALLBACK_EVENT_SET`，周期触发 `[this+0x18]` 那个事件）→ 记录 `[this+0x20] = timerId`、置 `[this+0x50] |= 1`（运行标志）。三个失败点各返回自有错误码。
- **证据**: `[ASM-VERIFIED]` — 汇编 `22248–22334`。错误码字面量：`0x81140200`（`timeGetDevCaps` 失败）、`0x81140201`（`timeBeginPeriod` 失败）、`0x81140202`（`timeSetEvent` 失败）；伪 C 的 `-2129395200 / -2129395199 / -2129395198` 与之同值。夹紧逻辑 `cmp eax,[ptc.wPeriodMin] / ja / mov eax,ecx` = `max(,wPeriodMin)`。
- **调用者**: `StartAddress+7`（`_beginthreadex` 的线程体，见 `sub_6200BAF0`）
- **置信度**: high

### `0x6200BC90` — `CMMTimer` 内部：停止多媒体定时器
- **大小**: 45 B
- **摘要**: 若运行标志 `[this+0x50] & 1` 则 `timeKillEvent([this+0x20])` + `timeEndPeriod([this+0x28])`，全程持锁。与 `0x6200BBD0` 严格配对。
- **证据**: `[ASM-VERIFIED]` — 汇编 `22343–22362`：`test byte ptr [esi+50h],1 / jz`；`mov eax,[esi+20h] / call timeKillEvent`；`mov ecx,[esi+28h] / call timeEndPeriod`。
- **调用者**: `sub_6200B940+0x28`（`CMMTimer::~CMMTimer` 的清理链首步）
- **置信度**: high

### `0x6200A5A0` — `CLog::CLog` (`??0CLog@@QAE@XZ`)
- **大小**: 33 B
- **摘要**: 日志器构造。仅按静态 `ms_ref` 做引用计数自增（初值 −1，首实例加到 0 时再补加一次），无成员初始化、无锁。
- **证据**: `[ASM-VERIFIED]` — 汇编 `19442–19457`：`push offset ?ms_ref@CLog@@0JA / call InterlockedIncrement / test eax,eax / jnz loc_6200A5BC`，`0x6200A5BC` 处 `mov eax,esi` 返回 `this`。静态初值确认为 `?ms_ref@CLog@@0JA dd 0FFFFFFFFh`。
- **调用者**: `Logging+0x1B`（全局 `Logging(char const*)` 的静态局部派生）
- **置信度**: high

### `0x6200A5D0` — `CLog::~CLog` (`??1CLog@@QAE@XZ`)
- **大小**: 38 B
- **摘要**: 日志器析构。`InterlockedDecrement(ms_ref)`，减到 0 再减一次并 `CLog::Close()` 关日志文件句柄。
- **证据**: `[ASM-VERIFIED]` — 汇编 `19471–19487`：`call edi(InterlockedDecrement) / test eax,eax / jnz loc_6200A5F3`；`call ?Close@CLog@@AAEJXZ`。与构造函数完全镜像。
- **调用者**: `unknown_libname_2+5`（`_initterm` 的 atexit 析构表项，CRT 已认）
- **置信度**: high

---

## 批次小结

- **已确认 12 / 存疑 1**（存疑项为 `0x62006300` 中「把文件名指针低字节写进对象 `+0`」的原始意图 —— 汇编与伪 C 互相印证了这条指令本身，但 `m_bOwned = (lpFileName != NULL)` 这层语义还原是推断）
- **本批是纯业务吗：是。** 13 个 EA 全部为 Ikusabu 自研实现：
  - `CIpfRead`（9 个）—— 自研 IPF 归档读取器，不是 `mmio` 系统概念上的标准实现，它自己注册 `pIOProc` 挂进 Win32 MMIO，索引查找用 `std::lower_bound` 展开、分配走自研池 `sub_6200DBE0`、`CMem::Alloc` 也是自研
  - `CLog`（2 个）—— 自研日志器（`WriteFile` 直写 ASCII，文件名默认 `"appstate.log"`）
  - `CMMTimer`（2 个）—— 自研多媒体定时器封装（`timeSetEvent` + 事件 + 工作线程）
  - **未发现落入 zlib 区间 `0x6200E280–0x620156E0` 或 STL map 区间 `0x6200A6B0–0x6200B6B0` 的 EA**，批次选择正确，FLIRT 剔除规则无漏
- **关键线索**：
  1. `CIpfRead` 与 `pIOProc`/`InstallIPFProc` 联动：`pIOProc`（`0x62006B70` 等）把 `.ipf` 注册成 MMIO 子系统能认的扩展名，游戏上层走 `mmioOpen` 就自动落到这个类。**移植时必须一并移植 `pIOProc` 分派，否则 IPF 读不到。**
  2. 所有返回码走 `ms_status @ +0x04`，且用 `0xF1FFFFFF = -234881025` 一类的 `0xF1xxxxxx` 私有域，和 `0x811402xx`（定时器）、`0x8114xxxx` 明显分属不同子系统，**不要混用错误码判定**。
  3. `CMem::Alloc` 用于整块驻留（`LockInternalFile`），所以大文件锁定会等比占堆；`LockInternalFile` 的引用计数在 `tagInternalFile @ +0x00`，重复 lock 不重复读盘。
- **需要主程跟进**：
  1. **域标注错误**：queue 里 B106 标 `scene`，实测三块内容属 file-io / logging / timer，与 `scene` 无关。建议改域，否则按 `scene` 检索会误命中。
  2. `sub_6200DBE0` 池分配器在 `LockInternalFile` 与 `OpenIPF` 里都被使用，确认它返回的块**不经 CRT 堆**，移植时 `CMem::Alloc`/`CMem::Free` 必须与池一一配对，不能与 `malloc/free` 混用。
  3. IPF 索引项 stride = **12 字节**（由 `0x2AAAAAAB` 幻数反推），`MakeFileID` 为文件名 → 32 位 ID 的哈希；这两点需在主程建档时与 `CIdxRead` 的同类代码对齐，避免两套 ID 算法。
