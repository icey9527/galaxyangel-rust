# IksSnd — 函数摘要（Stage 1-A 基线）

> 自动生成：每个函数一句话。`certain`=有符号名可直接读，`evidence`=有字符串/虚表线索，`opaque`=待 Stage 1-B 深挖。

## 置信度分布

| 置信度 | 数量 |
|---|---:|
| `certain` | 36 |
| `verified` | 68 |
| `evidence` | 39 |
| `opaque` | 35 |
| `thunk` | 120 |
| `library` | 278 |

## 函数摘要

| VA | 大小 | 现名 | 摘要 | 置信 |
|---|---:|---|---|---|
| `0x62041000` | 10 | `?SetLastError@CDS@@ABEXH@Z` | CDS::SetLastError | certain |
| `0x62041010` | 15 | `??4CDS@@QAEAAV0@ABV0@@Z` | 赋值运算符，只拷 `CDS+4`（错误码字段）：`this[1] = *(a2+4)`。**注意：不拷贝 `CDS+0`（wave 句柄）**——`CDS` 的句柄由构造/析构独占管理，赋值只传错误码。 | verified |
| `0x62041020` | 4 | `?GetLastError@CDS@@QBEKXZ` | CDS::GetLastError | certain |
| `0x62041030` | 96 | `sub_62041030` | ```c | verified |
| `0x62041090` | 1155 | `sub_62041090` | 用 `mmioOpenA/mmioDescend/mmioRead/mmioAscend` 手工解析 RIFF/WAVE：`fmt `(0x45564157... 实际 `fccType=WAVE`)、`data`、可选 `fact`，读 `WAVEFORMATEX` 18 B，若 `wFormatTag != 1`(PCM) 则 `acmStreamOpen` 建解码流。 | verified |
| `0x62041530` | 69 | `sub_62041530` | 调用 mmioClose（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；调用 2 个内部函数；被 4 处调用 | evidence |
| `0x62041580` | 43 | `sub_62041580` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x620415B0` | 46 | `sub_620415B0` | 调用 mmioSeek（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；被 3 处调用 | evidence |
| `0x620415E0` | 514 | `sub_620415E0` | 调用 mmioRead, mmioSeek（RIFF/WAV 文件 IO（WINMM 多媒体 IO））；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x620417F0` | 169 | `sub_620417F0` | 调用 2 个内部函数；被 2 处调用 | opaque |
| `0x620418A0` | 212 | `sub_620418A0` | 调用 ??1CMem@@UAE@XZ；调用 3 个内部函数；被 5 处调用 | evidence |
| `0x62041980` | 96 | `sub_62041980` | 调用 ??1CMem@@UAE@XZ；调用 1 个内部函数；被 1 处调用 | evidence |
| `0x620419E0` | 1156 | `sub_620419E0` | 大型函数；调用 CreateEventA（事件/同步对象操作）；调用 13 个内部函数；被 2 处调用 | evidence |
| `0x62041E70` | 311 | `sub_62041E70` | 调用 InterlockedDecrement（原子计数操作）；调用 10 个内部函数；被 2 处调用 | evidence |
| `0x62041FB0` | 4 | `sub_62041FB0` | [跳板] 转发到目标函数（4B） | thunk |
| `0x62041FC0` | 660 | `sub_62041FC0` | 调用 3 个内部函数；被 3 处调用 | opaque |
| `0x62042260` | 382 | `sub_62042260` | 调用 1 个内部函数；被 1 处调用 | opaque |
| `0x620423E0` | 480 | `sub_620423E0` | 调用 InterlockedDecrement, InterlockedIncrement（原子计数操作）；调用 5 个内部函数；被 3 处调用 | evidence |
| `0x620425C0` | 680 | `sub_620425C0` | 调用 InterlockedDecrement, InterlockedIncrement（原子计数操作）；调用 7 个内部函数；被 1 处调用 | evidence |
| `0x62042870` | 26 | `sub_62042870` | 被 1 处调用 | opaque |
| `0x62042890` | 33 | `sub_62042890` | 被 1 处调用 | opaque |
| `0x620428C0` | 66 | `sub_620428C0` | 调用 2 个内部函数；被 3 处调用 | opaque |
| `0x62042910` | 155 | `sub_62042910` | 调用 CloseHandle（事件/同步对象操作）；调用 1 个内部函数；被 3 处调用 | evidence |
| `0x620429B0` | 31 | `sub_620429B0` | 读音量节点当前音量（厘贝）：经 this[4] 的 vtable+0x18 取，节点无后端时返回 0。 | verified |
| `0x620429D0` | 41 | `sub_620429D0` | 立即写音量（厘贝）到 DS 后端：this[1]=值，再调 this[4] 的 vtable+0x3C。失败返回 0x510A0801。 | verified |
| `0x62042A00` | 373 | `sub_62042A00` | 设定淡入/淡出方向、起止值、起始时刻与 `ω=π*500/duration`。见上文 §3。 | verified |
| `0x62042B80` | 77 | `sub_62042B80` | 被 1 处调用 | opaque |
| `0x62042BD0` | 82 | `sub_62042BD0` | 被 1 处调用 | opaque |
| `0x62042C30` | 36 | `sub_62042C30` | 被 1 处调用 | opaque |
| `0x62042C60` | 36 | `sub_62042C60` | 被 1 处调用 | opaque |
| `0x62042C90` | 43 | `sub_62042C90` | 调用 2 个内部函数；被 1 处调用 | opaque |
| `0x62042CC0` | 172 | `sub_62042CC0` | `sin((t-t0)*ω)` → 方向取反 → 线性插值 → `SetVolume(槽+0x3C)`；到点清位/转 `0x4000000`。见上文 §4。 | verified |
| `0x62042D70` | 536 | `sub_62042D70` | 单个 wave 对象（0x134 B，内含嵌入的 `DSBUFFERDESC`）每帧一次的泵：先判断本轮能否喂数据（流式用 `WaitForSingleObject`／`IDirectSoundBuffer::GetStatus`，非流式用 `WaitForMultipleObjects` 等它注册的通知事件），再按 `flags & 0x7F000000` 的 3 个播放状态分派 `0x1000000`(喂数据/解码) / `0x2000000`(转 `0x4000000`) / `0x4000000`(释放缓冲 + **向宿主窗口 PostMessage(0x4853, waveHandle)**)。 | verified |
| `0x62042F90` | 330 | `sub_62042F90` | 构造 0x60 B 的设备对象：清零所有字段、装 `CTimeCounter`(+0x50) 与 `CMMTimer`(+0x58)、`InitializeCriticalSection(+0x24)`、`InstallIPFProc()`，然后**预分配 wave 向量**到 0x20 个元素（0x100 B = 32×8）。 | verified |
| `0x62043110` | 316 | `sub_62043110` | 若 `flags&1`（已初始化）：`SetEvent(+0x18)` 唤醒音频线程 → `WaitForSingleObject(+0x14, 3000)` 等它退出 → 关两个句柄 → `DeleteTimerEvent` → 进临界区把**所有活动 wave 逐个析构+释放** → `Stop`+`Release` 那两个 buffer(+0x10, +0x0C) → 出临界区；再 `UnInstallIPFProc`、删临界区、`~CMMTimer`、`~CTimeCounter`、释放向量并清零。 | verified |
| `0x62043260` | 212 | `sub_62043260` | 在 `this[17]..this[18]`（stride 8，元素 `{id, wave*}`）上**手写二分查找** `a2`，命中返回 `*(node+4)`（wave 指针），未命中返回 0。 | verified |
| `0x62043340` | 825 | `sub_62043340` | DirectSound8 全量初始化：`DirectSoundCreate8` → `SetCooperativeLevel(hwnd, DSSCL_PRIORITY=2)` → 建 **primary buffer** 并 `SetFormat(16-bit mono @ arg_4 Hz)` → 建 **4 字节循环静音缓冲**(`esi+0x10`) 并 `Play(0,0,1)` 循环 → `CreateEventA` + `SetTimerEvent(8ms)` + `_beginthreadex(StartAddress)` 起音频线程 → 按 `2*voices` 扩容 wave 向量 → `flags |= 1`。 | verified |
| `0x62043680` | 12 | `StartAddress` | 薄封装；调用 1 个内部函数；无内部调用者（入口/回调/导出） | opaque |
| `0x62043690` | 348 | `sub_62043690` | 音频工作线程体（线程入口 `StartAddress`/`0x62043680` 12 B 跳板，`this` 走 `ecx`）。`WaitForMultipleObjects(2, {timerEvent, wakeEvent}, FALSE, 3000)`；定时到（0）或超时（0x102）→ 进临界区取 `CTimeCounter` 当前时间 → 对每个活动 wave 调 `0x62042C90(wave, t)`（**泵 + 音量曲线**）→ 移除 `flags & 0x100000` 的已结束 wave 并前移压实 → 出临界区 → 循环。唤醒事件（1）→ 线程退出返回 0。 | verified |
| `0x620437F0` | 30 | `sub_620437F0` | 调用 2 个内部函数；被 1 处调用 | opaque |
| `0x62043810` | 365 | `sub_62043810` | 调用 4 个内部函数；被 5 处调用 | opaque |
| `0x62043980` | 197 | `??0CDS@@QAE@XZ` | 完整的两级惰性初始化： | verified |
| `0x62043A50` | 204 | `??0CDS@@QAE@ABV0@@Z` | 与默认构造**逐行相同**，唯一差别是先 `this[1] = *(a2+1)`（拷错误码）再走同一套惰性设备创建。 | verified |
| `0x62043B20` | 80 | `??1CDS@@QAE@XZ` | ```c | verified |
| `0x62043B70` | 45 | `?Init@CDS@@QAEHPAUHWND__@@KK@Z` | CDS::Init | certain |
| `0x62043BA0` | 50 | `?OpenWave@CDS@@QBEPAXPBDK@Z` | CDS::OpenWave | certain |
| `0x62043BE0` | 418 | `sub_62043BE0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 9 个内部函数；被 1 处调用 | evidence |
| `0x62043D90` | 45 | `?CopyWave@CDS@@QBEPAXPAX@Z` | CDS::CopyWave | certain |
| `0x62043DC0` | 297 | `sub_62043DC0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 5 个内部函数；被 1 处调用 | evidence |
| `0x62043EF0` | 45 | `?PlayWave@CDS@@QBEHPAXKK@Z` | CDS::PlayWave | certain |
| `0x62043F20` | 142 | `sub_62043F20` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62043FB0` | 35 | `?PauseWave@CDS@@QBEHPAX@Z` | CDS::PauseWave | certain |
| `0x62043FE0` | 132 | `sub_62043FE0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62044070` | 35 | `?StopWave@CDS@@QBEHPAX@Z` | CDS::StopWave | certain |
| `0x620440A0` | 256 | `sub_620440A0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 3 个内部函数；被 1 处调用 | evidence |
| `0x620441A0` | 35 | `?CloseWave@CDS@@QBEHPAX@Z` | CDS::CloseWave | certain |
| `0x620441D0` | 420 | `sub_620441D0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 5 个内部函数；被 1 处调用 | evidence |
| `0x62044380` | 19 | `?IsPlaying@CDS@@QBEHPAX@Z` | CDS::IsPlaying | certain |
| `0x620443A0` | 129 | `sub_620443A0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 2 处调用 | evidence |
| `0x62044430` | 19 | `?IsInEffect@CDS@@QBEHPAX@Z` | CDS::IsInEffect | certain |
| `0x62044450` | 40 | `?SetFadeOut@CDS@@QBEHPAXK@Z` | 薄包装 → `0x62044480`，返回值存 `CDS+4`。 | verified |
| `0x62044480` | 188 | `sub_62044480` | `0x20000` 幂等守卫 → 置 `0x10000` → `sub_62042A00(handle, -4700, ms)`；handle 找不到返回 `-234881025`。 | verified |
| `0x62044540` | 40 | `?GetVolume@CDS@@QBEHPAXPAJ@Z` | 包装 → `0x62044570`，`*a3` 输出当前 dB 值。 | verified |
| `0x62044570` | 136 | `sub_62044570` | 临界区 → 按 handle 查 wave（`0x62043260`）→ `sub_620429B0`（`IDirectSoundBuffer::GetVolume` 槽 +0x18）。 | verified |
| `0x62044600` | 50 | `?SetVolume@CDS@@QBEHPAXJHK@Z` | 薄包装，转调 `0x62044640`，把返回值存 `CDS+4`，返回 `==0`。 | verified |
| `0x62044640` | 261 | `sub_62044640` | 三模式音量设置 + 钳位 `[-4700,0]`，见上文数学。 | verified |
| `0x62044750` | 40 | `?GetBufferParams@CDS@@QBEHPAXPAU_DS3DBUFFER@@@Z` | CDS::GetBufferParams | certain |
| `0x62044780` | 137 | `sub_62044780` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62044810` | 45 | `?SetBufferParams@CDS@@QBEHPAXPBU_DS3DBUFFER@@K@Z` | CDS::SetBufferParams | certain |
| `0x62044840` | 142 | `sub_62044840` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x620448D0` | 35 | `?GetListenerParams@CDS@@QBEHPAU_DS3DLISTENER@@@Z` | CDS::GetListenerParams | certain |
| `0x62044900` | 193 | `sub_62044900` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；被 1 处调用 | evidence |
| `0x620449D0` | 40 | `?SetListenerParams@CDS@@QBEHPBU_DS3DLISTENER@@K@Z` | CDS::SetListenerParams | certain |
| `0x62044A00` | 198 | `sub_62044A00` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；被 1 处调用 | evidence |
| `0x62044AD0` | 28 | `?CommitDeferredSettings@CDS@@QBEHXZ` | CDS::CommitDeferredSettings | certain |
| `0x62044AF0` | 182 | `sub_62044AF0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；被 1 处调用 | evidence |
| `0x62044BB0` | 28 | `?GetDefaultFrequency@CDS@@QBEKXZ` | CDS::GetDefaultFrequency | certain |
| `0x62044BD0` | 101 | `sub_62044BD0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；被 1 处调用 | evidence |
| `0x62044C40` | 40 | `?GetFrequency@CDS@@QBEHPAXPAK@Z` | CDS::GetFrequency | certain |
| `0x62044C70` | 137 | `sub_62044C70` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62044D00` | 40 | `?SetFrequency@CDS@@QBEHPAXK@Z` | CDS::SetFrequency | certain |
| `0x62044D30` | 137 | `sub_62044D30` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62044DC0` | 282 | `sub_62044DC0` | 把相对路径拼到模块目录后。调用 `std::string` 系列（`_Split`/`_Eos`/`_Tidy`，`asm:7609/7638/7643/7714`）做拼接。 | verified |
| `0x62044EE0` | 189 | `sub_62044EE0` | 把路径拆成（盘符/目录/文件名/扩展名）四段写进 `a3` 指向的栈结构，供 `0x62043BE0`(OpenWave) 传给 `0x620419E0`(装载器)。 | verified |
| `0x62044FA0` | 62 | `??1?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAE@XZ` | [库] CRT/STL 运行库代码（62B） | library |
| `0x62045010` | 19 | `sub_62045010` | 薄封装；被 1 处调用 | opaque |
| `0x62045030` | 602 | `sub_62045030` | 调用 8 个内部函数；被 4 处调用 | opaque |
| `0x62045290` | 6 | `sub_62045290` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620452A0` | 72 | `?_Tidy@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEX_N@Z` | [库] CRT/STL 运行库代码（72B） | library |
| `0x620452F0` | 579 | `sub_620452F0` | 调用 2 个内部函数；被 1 处调用 | opaque |
| `0x62045540` | 56 | `sub_62045540` | 被 1 处调用 | opaque |
| `0x62045580` | 19 | `sub_62045580` | 薄封装；被 1 处调用 | opaque |
| `0x620455A0` | 3 | `nullsub_1` | [跳板] 转发到目标函数（3B） | thunk |
| `0x620455B0` | 279 | `sub_620455B0` | 调用 7 个内部函数；被 2 处调用 | opaque |
| `0x620456D0` | 17 | `?_Eos@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEXI@Z` | [库] CRT/STL 运行库代码（17B） | library |
| `0x620456F0` | 282 | `sub_620456F0` | 调用 3 个内部函数；被 5 处调用 | opaque |
| `0x62045810` | 579 | `sub_62045810` | 调用 2 个内部函数；被 3 处调用 | opaque |
| `0x62045A60` | 52 | `sub_62045A60` | 被 1 处调用 | opaque |
| `0x62045AA0` | 264 | `sub_62045AA0` | 调用 2 个内部函数；被 4 处调用 | opaque |
| `0x62045BB0` | 201 | `?_Split@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AAEXXZ` | [库] CRT/STL 运行库代码（201B） | library |
| `0x62045C80` | 43 | `sub_62045C80` | 被 1 处调用 | opaque |
| `0x62045CB0` | 111 | `sub_62045CB0` | 调用 InterlockedIncrement（原子计数操作）；调用 2 个内部函数；被 1 处调用 | evidence |
| `0x62045D60` | 23 | `sub_62045D60` | 薄封装；被 1 处调用 | opaque |
| `0x62045D80` | 201 | `sub_62045D80` | 被 4 处调用 | opaque |
| `0x62045E50` | 44 | `unknown_libname_1` | [库] CRT/STL 运行库代码（44B） | library |
| `0x62045E80` | 1 | `nullsub_3` | [跳板] 转发到目标函数（1B） | thunk |
| `0x62045E90` | 22 | `sub_62045E90` | 薄封装；被 1 处调用 | opaque |
| `0x62045EB0` | 27 | `sub_62045EB0` | 调用 2 个内部函数；被 1 处调用 | opaque |
| `0x62045ED0` | 65 | `sub_62045ED0` | 被 2 处调用 | opaque |
| `0x62045F20` | 65 | `sub_62045F20` | 被 2 处调用 | opaque |
| `0x62045F70` | 10 | `sub_62045F70` | 薄封装；调用 1 个内部函数；无内部调用者（入口/回调/导出） | opaque |
| `0x62045F80` | 345 | `sub_62045F80` | 调用 DeleteCriticalSection, InitializeCriticalSection；调用 3 个内部函数；被 1 处调用 | evidence |
| `0x620460E0` | 78 | `sub_620460E0` | 调用 4 个内部函数；被 18 处调用 | opaque |
| `0x62046130` | 65 | `sub_62046130` | 调用 4 个内部函数；被 31 处调用 | opaque |
| `0x62046180` | 26 | `_DllMain@12` | 调用 OutputDebugStringA；引用字符串 `IksSnd.dll - (c) 2002 Ikusab`；被 1 处调用 | evidence |
| `0x620461A0` | 61 | `sub_620461A0` | ```c | verified |
| `0x620461E0` | 82 | `sub_620461E0` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 1 个内部函数；被 1 处调用 | evidence |
| `0x62046240` | 23 | `?Init@CMusic@@QAEHPAUHWND__@@KK@Z` | CMusic::Init | certain |
| `0x62046260` | 18 | `?OpenWave@CMusic@@QBEPAXPBDK@Z` | CMusic::OpenWave | certain |
| `0x62046280` | 23 | `?PlayWave@CMusic@@QBEHPAXKK@Z` | CMusic::PlayWave | certain |
| `0x620462A0` | 63 | `sub_620462A0` | 与档 1 **唯一差别**是两处常量： | verified |
| `0x620462E0` | 13 | `?PauseWave@CMusic@@QBEHPAX@Z` | CMusic::PauseWave | certain |
| `0x620462F0` | 13 | `?StopWave@CMusic@@QBEHPAX@Z` | CMusic::StopWave | certain |
| `0x62046300` | 13 | `?CloseWave@CMusic@@QBEHPAX@Z` | CMusic::CloseWave | certain |
| `0x62046310` | 85 | `sub_62046310` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；调用 1 个内部函数；被 1 处调用 | evidence |
| `0x62046370` | 13 | `?CopyWave@CMusic@@QBEPAXPAX@Z` | CMusic::CopyWave | certain |
| `0x62046380` | 13 | `?IsPlaying@CMusic@@QBEHPAX@Z` | CMusic::IsPlaying | certain |
| `0x62046390` | 18 | `?SetFadeOut@CMusic@@QBEHPAXK@Z` | CMusic::SetFadeOut | certain |
| `0x620463B0` | 28 | `?SetVolume@CMusic@@QBEHPAXJHK@Z` | CMusic::SetVolume | certain |
| `0x620463D0` | 18 | `?GetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@@Z` | CMusic::GetBufferParams | certain |
| `0x620463F0` | 23 | `?SetBufferParams@CMusic@@QBEHPAXPAU_DS3DBUFFER@@K@Z` | CMusic::SetBufferParams | certain |
| `0x62046410` | 13 | `?GetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@@Z` | CMusic::GetListnerParams | certain |
| `0x62046420` | 18 | `?SetListnerParams@CMusic@@QBEHPAU_DS3DLISTENER@@K@Z` | CMusic::SetListnerParams | certain |
| `0x62046440` | 5 | `?CommitDeferredSettings@CMusic@@QBEHXZ` | CMusic::CommitDeferredSettings | certain |
| `0x62046450` | 5 | `?GetDefaultFrequency@CMusic@@QBEKXZ` | CMusic::GetDefaultFrequency | certain |
| `0x62046460` | 66 | `sub_62046460` | 调用 EnterCriticalSection, LeaveCriticalSection（临界区同步）；被 1 处调用 | evidence |
| `0x620464B0` | 18 | `?GetFrequency@CMusic@@QBEHPAXPAK@Z` | 纯转发，直接 `return CDS::GetFrequency(this, a2, a3)`；`a3` 输出采样率。 | verified |
| `0x620464D0` | 18 | `?SetFrequency@CMusic@@QBEHPAXK@Z` | 纯转发到 `CDS::SetFrequency`（采样率设置，`a3`=Hz）。 | verified |
| `0x620464F0` | 4 | `?GetLastError@CMusic@@QBEKXZ` | CMusic::GetLastError | certain |
| `0x62046500` | 12 | `??0CMusic@@QAE@XZ` | `CDS::CDS(this); return this;` —— 纯转发。 | verified |
| `0x62046510` | 88 | `sub_62046510` | 「指针是否属于 512 字节步长内部池」的判定 + 入链。池基址 `this+0x1C`，槽距 `0x200`(512)，最多 32 槽；命中则进临界区 `this+4`，把 `*(a2+0x1FC)` 置为原链表头 `*(this+0x20)`，再把 `a2` 设为新链表头（典型空闲链 push），返回 0；不命中返回 -1。 | verified |
| `0x62046570` | 19 | `??0CMusic@@QAE@ABV0@@Z` | `CDS::CDS(this, a2); return this;` | verified |
| `0x62046590` | 15 | `??4CMusic@@QAEAAV0@ABV0@@Z` | 与 `CDS::operator=` 字节级相同。 | verified |
| `0x620465A0` | 5 | `??1CMusic@@QAE@XZ` | `CDS::~CDS(this);` —— **纯跳板**。队列说「已剔除 0 个 thunk」，说明判定 thunk 的条件没覆盖到「写在同一段但带 attributes: thunk 注释」这种形态。 | verified |
| `0x62046670` | 6 | `CreateEventA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046676` | 6 | `InterlockedDecrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204667C` | 6 | `InterlockedIncrement` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046682` | 6 | `CloseHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046688` | 6 | `WaitForMultipleObjects` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204668E` | 6 | `WaitForSingleObject` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046694` | 6 | `InitializeCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204669A` | 6 | `DeleteCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466A0` | 6 | `LeaveCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466A6` | 6 | `EnterCriticalSection` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466AC` | 6 | `SetEvent` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466B2` | 6 | `OutputDebugStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466B8` | 6 | `PostMessageA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466BE` | 6 | `??1CMem@@UAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466C4` | 6 | `??0CMem@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466CA` | 6 | `?Alloc@CMem@@QAEPAXI@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466D0` | 6 | `??1CMMTimer@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466D6` | 6 | `??1CTimeCounter@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466DC` | 6 | `?InstallIPFProc@@YAHXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466E2` | 6 | `??0CMMTimer@@QAE@XZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466E8` | 6 | `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466EE` | 6 | `?UnInstallIPFProc@@YAXXZ` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466F4` | 6 | `?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620466FA` | 6 | `?SetTimerEvent@CMMTimer@@QAEPAXKH@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046700` | 6 | `?GetEventHandle@CMMTimer@@QAEPAXPAX@Z` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046706` | 90 | `?_Xlen@std@@YAXXZ` | [库] std::_Xlen | library |
| `0x62046760` | 100 | `sub_62046760` | `std::length_error` 的「由 char* 消息构造」版本：先 `exception::exception(char const* const*)`，再把 `a2` 的字符串拷进内嵌 `std::string`（`+0x0C`），最后装 `std::logic_error::vftable`（派生类再把 vftable 覆写成 `length_error`）。 | verified |
| `0x620467C4` | 13 | `sub_620467C4` | 薄封装；虚表槽 off_620554F8[0x04]；无内部调用者（入口/回调/导出） | evidence |
| `0x620467D1` | 29 | `sub_620467D1` | 虚表槽 off_62055518[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620467EE` | 61 | `unknown_libname_2` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6204682B` | 28 | `sub_6204682B` | 虚表槽 off_62055518[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62046847` | 93 | `sub_62046847` | `std::logic_error` 的**拷贝构造基类部分**：`exception::exception(copy)` + 拷 `[+0x0C]` 字节 + 重建内嵌 `std::string`（`_Tidy` + `assign`），装 `logic_error::vftable`。被 `length_error` / `out_of_range` 的拷贝构造复用。 | verified |
| `0x620468A4` | 61 | `unknown_libname_3` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620468E1` | 29 | `sub_620468E1` | 虚表槽 off_620554F8[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620468FE` | 28 | `sub_620468FE` | 虚表槽 off_620554F8[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x6204691A` | 24 | `sub_6204691A` | `std::length_error` 拷贝构造：调 `sub_62046847` 后把 vptr 换成 `??_7length_error@std@@6B@`。 | verified |
| `0x62046932` | 90 | `?_Xran@std@@YAXXZ` | [库] std::_Xran | library |
| `0x6204698C` | 61 | `unknown_libname_4` | [库] CRT/STL 运行库代码（61B） | library |
| `0x620469C9` | 29 | `sub_620469C9` | 虚表槽 off_6205552C[0x08]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x620469E6` | 28 | `sub_620469E6` | 虚表槽 off_6205552C[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62046A02` | 24 | `sub_62046A02` | `std::out_of_range` 拷贝构造：同上，vptr 换 `??_7out_of_range@std@@6B@`。 | verified |
| `0x62046A1A` | 206 | `?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@ABV12@II@Z` | [库] CRT/STL 运行库代码（206B） | library |
| `0x62046AE8` | 53 | `?assign@?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@QAEAAV12@PBDI@Z` | [库] CRT/STL 运行库代码（53B） | library |
| `0x62046B1D` | 42 | `unknown_libname_5` | [库] CRT/STL 运行库代码（42B） | library |
| `0x62046B47` | 12 | `sub_62046B47` | CRT 静态析构注册桩，`atexit(nullsub_3)`（对应某个全局对象的析构登记）。 | verified |
| `0x62046B5F` | 1 | `nullsub_4` | [跳板] 转发到目标函数（1B） | thunk |
| `0x62046B60` | 6 | `acmStreamClose` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B66` | 6 | `acmStreamPrepareHeader` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B6C` | 6 | `acmStreamSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B72` | 6 | `acmStreamOpen` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B78` | 6 | `acmStreamUnprepareHeader` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B7E` | 6 | `acmStreamConvert` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B84` | 6 | `DirectSoundCreate8` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B8A` | 6 | `mmioAscend` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B90` | 6 | `mmioRead` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B96` | 6 | `mmioClose` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046B9C` | 6 | `mmioDescend` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046BA2` | 6 | `mmioSeek` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046BA8` | 6 | `mmioOpenA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62046BAE` | 45 | `?_JumpToContinuation@@YGXPAXPAUEHRegistrationNode@@@Z` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62046BE2` | 7 | `sub_62046BE2` | [库] CRT/STL 运行库代码（7B） | library |
| `0x62046BE9` | 7 | `sub_62046BE9` | [库] CRT/STL 运行库代码（7B） | library |
| `0x62046BF0` | 7 | `sub_62046BF0` | [库] CRT/STL 运行库代码（7B） | library |
| `0x62046BF7` | 79 | `?_UnwindNestedFrames@@YGXPAUEHRegistrationNode@@PAUEHExceptionRecord@@@Z` | [库] CRT/STL 运行库代码（79B） | library |
| `0x62046C46` | 54 | `___CxxFrameHandler` | [库] CRT/STL 运行库代码（54B） | library |
| `0x62046C7C` | 26 | `___CxxLongjmpUnwind@4` | [库] CRT/STL 运行库代码（26B） | library |
| `0x62046C96` | 84 | `?_CallCatchBlock2@@YAPAXPAUEHRegistrationNode@@PBU_s_FuncInfo@@PAXHK@Z` | [库] _CallCatchBlock2 | library |
| `0x62046CEA` | 37 | `?CatchGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUCatchGuardRN@@PAX2@Z` | [库] CatchGuardHandler | library |
| `0x62046D0F` | 182 | `?_CallSETranslator@@YAHPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAX2PBU_s_FuncInfo@@H1@Z` | [库] _CallSETranslator | library |
| `0x62046DC5` | 117 | `?TranslatorGuardHandler@@YA?AW4_EXCEPTION_DISPOSITION@@PAUEHExceptionRecord@@PAUTranslatorGuardRN@@PAX2@Z` | [库] TranslatorGuardHandler | library |
| `0x62046E3A` | 123 | `?_GetRangeOfTrysToCheck@@YAPBU_s_TryBlockMapEntry@@PBU_s_FuncInfo@@HHPAI1@Z` | [库] _GetRangeOfTrysToCheck | library |
| `0x62046EB8` | 32 | `__global_unwind2` | [库] CRT/STL 运行库代码（32B） | library |
| `0x62046ED8` | 34 | `__unwind_handler` | [库] CRT/STL 运行库代码（34B） | library |
| `0x62046EFA` | 104 | `__local_unwind2` | [库] CRT/STL 运行库代码（104B） | library |
| `0x62046F62` | 35 | `__abnormal_termination` | [库] CRT/STL 运行库代码（35B） | library |
| `0x62046F85` | 9 | `__NLG_Notify1` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62046F8E` | 24 | `__NLG_Notify` | [库] CRT/STL 运行库代码（24B） | library |
| `0x62046FB0` | 821 | `_memcpy` | [库] CRT/STL 运行库代码（821B） | library |
| `0x620472E5` | 23 | `__fpmath` | [库] CRT/STL 运行库代码（23B） | library |
| `0x620472FC` | 1 | `nullsub_2` | [跳板] 转发到目标函数（1B） | thunk |
| `0x620472FD` | 56 | `__cfltcvt_init` | [库] CRT/STL 运行库代码（56B） | library |
| `0x62047335` | 16 | `sub_62047335` | 经典 CRT 存取器：返回旧的 `dword_6205B7DC` 并写入新值 —— 与 `_set_purecall_handler` / `_set_terminate` 的源码形态完全一致（`{ old = g; g = p; return old; }`）。**具体是哪一个 handler 未定**：`.asm` 中 `dword_6205B7DC` 仅有本函数两处引用（读 + 写），初值 `dd 0`，无其他访问者。 | verified |
| `0x62047348` | 39 | `__ftol` | [库] CRT/STL 运行库代码（39B） | library |
| `0x6204736F` | 107 | `__beginthreadex` | [库] CRT/STL 运行库代码（107B） | library |
| `0x620473DA` | 101 | `__threadstartex@4` | [库] CRT/STL 运行库代码（101B） | library |
| `0x62047476` | 48 | `__endthreadex` | [库] CRT/STL 运行库代码（48B） | library |
| `0x620474A8` | 126 | `__onexit` | [库] CRT/STL 运行库代码（126B） | library |
| `0x62047526` | 18 | `_atexit` | [库] CRT/STL 运行库代码（18B） | library |
| `0x62047538` | 47 | `___onexitinit` | [库] CRT/STL 运行库代码（47B） | library |
| `0x62047567` | 233 | `sub_62047567` | CRT `free()`。按 `dword_6205BEC8`（堆类型，`_heap_select` 结果）三路分派：3 = `__sbh` 小堆（`_lock(9)` → `__sbh_find_block` → 调本批的 `__sbh_free_block` 归还到块，失败则走 `HeapFree`）；2 = 虚拟内存堆（`sub_6204AD0A` 定位 → `sub_6204AD61` 归还）；其它 = 直接 `HeapFree(hHeap)`。 | verified |
| `0x62047650` | 18 | `_malloc` | [库] CRT/STL 运行库代码（18B） | library |
| `0x62047662` | 44 | `__nh_malloc` | [库] CRT/STL 运行库代码（44B） | library |
| `0x6204768E` | 252 | `sub_6204768E` | CRT `malloc()`。`__sbh` 堆走 `__sbh_alloc_block`（请求量 ≤ `dword_6205BEC0` 时）；虚拟内存堆走 `sub_6204ADA6(size>>4)`；其它路径把请求量向上取整到 16 字节并 `HeapAlloc`（`size==0` 记作 1）。 | verified |
| `0x6204778A` | 37 | `_div` | [库] CRT/STL 运行库代码（37B） | library |
| `0x620477AF` | 217 | `__CRT_INIT@12` | [库] CRT/STL 运行库代码（217B） | library |
| `0x62047888` | 157 | `DllEntryPoint` | [库] CRT/STL 运行库代码（157B） | library |
| `0x62047925` | 51 | `__amsg_exit` | [库] CRT/STL 运行库代码（51B） | library |
| `0x62047969` | 28 | `sub_62047969` | 虚表槽 off_62055594[0x00]；调用 2 个内部函数；无内部调用者（入口/回调/导出） | evidence |
| `0x62047985` | 61 | `??0exception@@QAE@ABQBD@Z` | [库] exception::exception构造 | library |
| `0x620479C2` | 74 | `??0exception@@QAE@ABV0@@Z` | [库] exception::exception构造 | library |
| `0x62047A0C` | 31 | `??4exception@@QAEAAV0@ABV0@@Z` | `std::exception` 的赋值运算符（MSVC 装饰名 `??4exception@@QAEAAV0@ABV0@@Z`）： | verified |
| `0x62047A2B` | 22 | `sub_62047A2B` | `std::exception::~exception()`：把 vptr 设回基类 `??_7exception@@6B@`，若 `[+8]`（名字缓冲区标志）非 0，则 `free(this+4)`（`sub_62046130`）。 | verified |
| `0x62047A41` | 13 | `?what@exception@@UBEPBDXZ` | [库] exception::what | library |
| `0x62047A4E` | 41 | `??1type_info@@UAE@XZ` | [库] type_info::type_info 析构 | library |
| `0x62047A77` | 28 | `??_Gtype_info@@UAEPAXI@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x62047A93` | 27 | `??8type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62047AAE` | 28 | `??9type_info@@QBEHABV0@@Z` | [库] CRT/STL 运行库代码（28B） | library |
| `0x62047ACA` | 31 | `?before@type_info@@QBEHABV1@@Z` | [库] type_info::before | library |
| `0x62047AE9` | 4 | `sub_62047AE9` | [跳板] 转发到目标函数（4B） | thunk |
| `0x62047AED` | 11 | `sub_62047AED` | `type_info` 构造：`*this = &type_info::vftable`，`retn 4` 吞掉一个参数。 | verified |
| `0x62047AF8` | 5 | `sub_62047AF8` | [跳板] 转发到目标函数（5B） | thunk |
| `0x62047B00` | 123 | `_strlen` | [库] CRT/STL 运行库代码（123B） | library |
| `0x62047B7C` | 31 | `__EH_prolog` | [库] CRT/STL 运行库代码（31B） | library |
| `0x62047B9B` | 58 | `__CxxThrowException@8` | [库] CRT/STL 运行库代码（58B） | library |
| `0x62047BE0` | 821 | `_memcpy_0` | [库] CRT/STL 运行库代码（821B） | library |
| `0x62047F15` | 155 | `___InternalCxxFrameHandler` | [库] CRT/STL 运行库代码（155B） | library |
| `0x62047FB0` | 435 | `?FindHandler@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@EH1@Z` | [库] FindHandler | library |
| `0x62048163` | 170 | `?FindHandlerForForeignException@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@HH1@Z` | [库] FindHandlerForForeignException | library |
| `0x6204820D` | 93 | `?TypeMatch@@YAHPBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_ThrowInfo@@@Z` | [库] TypeMatch | library |
| `0x6204826A` | 158 | `___FrameUnwindToState` | [库] CRT/STL 运行库代码（158B） | library |
| `0x62048308` | 22 | `unknown_libname_6` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6204831E` | 123 | `?CatchIt@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PAXPBU_s_FuncInfo@@PBU_s_HandlerType@@PBU_s_CatchableType@@PBU_s_TryBlockMapEntry@@H1E@Z` | [库] CatchIt | library |
| `0x62048399` | 283 | `?CallCatchBlock@@YAPAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PAU_CONTEXT@@PBU_s_FuncInfo@@PAXHK@Z` | [库] CallCatchBlock | library |
| `0x620484B4` | 42 | `?ExFilterRethrow@@YAHPAU_EXCEPTION_POINTERS@@@Z` | [库] ExFilterRethrow | library |
| `0x620484DE` | 452 | `?BuildCatchObject@@YAXPAUEHExceptionRecord@@PAUEHRegistrationNode@@PBU_s_HandlerType@@PBU_s_CatchableType@@@Z` | [库] BuildCatchObject | library |
| `0x620486A2` | 103 | `unknown_libname_7` | [库] CRT/STL 运行库代码（103B） | library |
| `0x62048709` | 35 | `?AdjustPointer@@YAPAXPAXABUPMD@@@Z` | [库] AdjustPointer | library |
| `0x62048730` | 76 | `__CallSettingFrame@12` | [库] CRT/STL 运行库代码（76B） | library |
| `0x6204877C` | 84 | `__mtinit` | [库] CRT/STL 运行库代码（84B） | library |
| `0x620487D0` | 30 | `__mtterm` | [库] CRT/STL 运行库代码（30B） | library |
| `0x620487EE` | 19 | `__initptd` | [库] CRT/STL 运行库代码（19B） | library |
| `0x62048801` | 103 | `__getptd` | [库] CRT/STL 运行库代码（103B） | library |
| `0x62048868` | 160 | `__freeptd` | [库] CRT/STL 运行库代码（160B） | library |
| `0x62048908` | 6 | `GetCurrentThreadId` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204890E` | 6 | `GetCurrentThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62048914` | 97 | `?terminate@@YAXXZ` | [库] terminate | library |
| `0x62048975` | 24 | `?unexpected@@YAXXZ` | [库] unexpected | library |
| `0x6204898D` | 86 | `sub_6204898D` | `__try/__finally` 保护下先调 `off_620582B4`（全局 terminate 回调指针）再调 `terminate()`；函数本身 `__noreturn`。CRT 里 `_inconsistency()` 的写法与之吻合（`if (_pTerminate) _pTerminate(); terminate();`）。 | verified |
| `0x620489E3` | 18 | `__setdefaultprecision` | [库] CRT/STL 运行库代码（18B） | library |
| `0x620489F5` | 62 | `__ms_p5_test_fdiv` | [库] CRT/STL 运行库代码（62B） | library |
| `0x62048A33` | 41 | `__ms_p5_mp_test_fdiv` | [库] CRT/STL 运行库代码（41B） | library |
| `0x62048A5C` | 90 | `__forcdecpt` | [库] CRT/STL 运行库代码（90B） | library |
| `0x62048AB6` | 78 | `__cropzeros` | [库] CRT/STL 运行库代码（78B） | library |
| `0x62048B04` | 24 | `__positive` | [库] CRT/STL 运行库代码（24B） | library |
| `0x62048B1C` | 62 | `__fassign` | [库] CRT/STL 运行库代码（62B） | library |
| `0x62048B5A` | 97 | `__cftoe` | [库] CRT/STL 运行库代码（97B） | library |
| `0x62048BBB` | 194 | `__cftoe2` | [库] CRT/STL 运行库代码（194B） | library |
| `0x62048C7D` | 85 | `__cftof` | [库] CRT/STL 运行库代码（85B） | library |
| `0x62048CD2` | 167 | `__cftof2` | [库] CRT/STL 运行库代码（167B） | library |
| `0x62048D79` | 147 | `__cftog` | [库] CRT/STL 运行库代码（147B） | library |
| `0x62048E0C` | 81 | `__cfltcvt` | [库] CRT/STL 运行库代码（81B） | library |
| `0x62048E5D` | 37 | `__shift` | [库] CRT/STL 运行库代码（37B） | library |
| `0x62048E82` | 115 | `__dosmaperr` | [库] CRT/STL 运行库代码（115B） | library |
| `0x62048EF5` | 9 | `__errno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62048EFE` | 9 | `___doserrno` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62048F07` | 317 | `sub_62048F07` | CRT `calloc(n, size)`：`n*size` 溢出保护（`>0xFFFFFFE0` 直接失败），按堆类型分派 `__sbh_alloc_block` / `sub_6204ADA6` / `HeapAlloc(HEAP_ZERO_MEMORY=8)`，成功路径 `memset(0)`，失败时循环调 `_callnewh` 重试（`dword_6205B8A0` 即 `_newmode`）。 | verified |
| `0x62049044` | 45 | `__cinit` | [库] CRT/STL 运行库代码（45B） | library |
| `0x62049071` | 17 | `_exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x62049082` | 17 | `__exit` | [库] CRT/STL 运行库代码（17B） | library |
| `0x62049093` | 15 | `__cexit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620490A2` | 15 | `__c_exit` | [库] CRT/STL 运行库代码（15B） | library |
| `0x620490B1` | 163 | `_doexit` | [库] CRT/STL 运行库代码（163B） | library |
| `0x62049156` | 9 | `__lockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x6204915F` | 9 | `__unlockexit` | [库] CRT/STL 运行库代码（9B） | library |
| `0x62049168` | 26 | `__initterm` | [库] CRT/STL 运行库代码（26B） | library |
| `0x62049182` | 318 | `__XcptFilter` | [库] CRT/STL 运行库代码（318B） | library |
| `0x620492C0` | 58 | `_xcptlookup` | [库] CRT/STL 运行库代码（58B） | library |
| `0x62049304` | 189 | `__except_handler3` | [库] CRT/STL 运行库代码（189B） | library |
| `0x620493C1` | 27 | `__seh_longjmp_unwind@4` | [库] CRT/STL 运行库代码（27B） | library |
| `0x620493DC` | 815 | `sub_620493DC` | CRT `realloc()`。`p==NULL` → `malloc`；`size==0` → `free` + 返回 NULL；否则按堆类型：`__sbh` 走 `__sbh_find_block` → `__sbh_resize_block`（失败则 `__sbh_alloc_block` + `memcpy` + 旧块归还），虚拟内存堆走 `sub_6204AD0A`/`sub_6204B0D2`/`sub_6204ADA6`，其它走 `HeapReAlloc`；失败循环 `_callnewh`。 | verified |
| `0x6204970B` | 238 | `sub_6204970B` | CRT `_msize()`：`__sbh` 堆用 `__sbh_find_block` + 块头 `*(p-1)-9`；虚拟内存堆用 `sub_6204AD0A` 再取 `16 * *chain`；其它 `HeapSize`。 | verified |
| `0x620497F9` | 45 | `sub_620497F9` | 不调 `GetVersionExA`，直接从主模块 PE 头读 `OptionalHeader.MajorSubsystemVersion`/`MinorSubsystemVersion`（`e_lfanew` → `+0x1A`/`+0x1B`）写入 `a1[0..1]`，即「用链接时子系统版本近似 OS 版本」。 | verified |
| `0x62049826` | 328 | `sub_62049826` | 决定 CRT 堆实现：Win32 且 `MajorVersion>=5`（NT5+）→ 返回 1（系统堆）；否则读环境变量 `__MSVCRT_HEAP_SELECT`（大写化后匹配 `__GLOBAL_HEAP_SELECTED` 或当前模块名，取逗号后的数字 1/2/3）；兜底用 PE 子系统版本判断：`3 - (subsys_major < 6)`，即默认返回 3（`__sbh` 小堆）。 | verified |
| `0x6204996E` | 93 | `sub_6204996E` | CRT `_heap_init`：`HeapCreate(flOptions=(arg==0)?1:0, 0x1000, 0)`，然后 `_heap_select()` 写入 `dword_6205BEC8`；=3 则 `__sbh_heap_init(1016)`，=2 则 `sub_6204AAAE()`；初始化失败 `HeapDestroy` 并返回 0。 | verified |
| `0x620499CB` | 168 | `sub_620499CB` | CRT `_heap_term`：`__sbh` 模式下遍历 region（`dword_6205BEB8` 个）逐个 `VirtualFree` 保留区与已提交区、`HeapFree` 位图，最后 `HeapFree(lp)`；虚拟内存堆模式遍历环形 region 链 `VirtualFree(...,0x8000)`；收尾 `HeapDestroy(hHeap)`。 | verified |
| `0x62049B45` | 72 | `___sbh_heap_init` | [库] CRT/STL 运行库代码（72B） | library |
| `0x62049B8D` | 43 | `___sbh_find_block` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62049BB8` | 809 | `sub_62049BB8` | `__sbh` 小堆的「块归还」：合并前后相邻空闲单元（16 字节粒度，`>>4` 索引 63/64 位图），维护 `a1[0]`/`a1[1]`/`result[v4+17]`/`result[v4+49]` 两套位图与 `+4` 起的计数数组；整块 32 KB 全空时 `VirtualFree(...,0x4000)` 反提交并压缩 region 数组。 | verified |
| `0x62049EE1` | 777 | `___sbh_alloc_block` | [库] CRT/STL 运行库代码（777B） | library |
| `0x6204A1EA` | 177 | `___sbh_alloc_new_region` | [库] CRT/STL 运行库代码（177B） | library |
| `0x6204A29B` | 251 | `___sbh_alloc_new_group` | [库] CRT/STL 运行库代码（251B） | library |
| `0x6204A396` | 758 | `___sbh_resize_block` | [库] CRT/STL 运行库代码（758B） | library |
| `0x6204A75D` | 815 | `___sbh_heap_check` | [库] CRT/STL 运行库代码（815B） | library |
| `0x6204AA8C` | 6 | `sub_6204AA8C` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204AAAE` | 324 | `sub_6204AAAE` | 虚拟内存（类型 2）堆的 region 初始���：`HeapAlloc(0x2020)` 取 region 描述符 + `VirtualAlloc(0x400000, MEM_RESERVE)` + `VirtualAlloc(0x10000, MEM_COMMIT)`；初始化 1024 项 `{size=240, 241}` 目录，前 16 项 size 记 -1，并挂入全局环形链 `off_620584C8`/`lpMem`。 | verified |
| `0x6204ABF2` | 86 | `sub_6204ABF2` | 释放一个 region 描述符：`VirtualFree(desc[4], 0, 0x8000)`；若是当前缓存 region（`off_6205A4E8`）则前移；若是静态首 region（`&off_620584C8`）则把 `dword_620584D8` 置 -1，否则从双向链摘除并 `HeapFree`。 | verified |
| `0x6204AC48` | 194 | `sub_6204AC48` | 按需 `VirtualFree(...,0x1000,0x4000)` 反提交空闲页，每反提交一页把目录项置 -1、`--dword_6205B83C`（该全局是「已提交页数」计数器）、维护最低空目录指针 `v1[3]`，计数减到 0 提前结束；某 region 目录全空则调 `sub_6204ABF2` 释放该 region。 | verified |
| `0x6204AD0A` | 87 | `sub_6204AD0A` | 由用户指针反查所属 region 与块内位置：在全局 region 环形链中找 `desc[4] < p < desc[5]`；要求 16 字节对齐且页内偏移 `>=0x100`；输出 `*a2`=region 描述符、`*a3`=`p & 0xFFFFF000`（页基址），返回该块首地址（`page + 8 + ((off-0x100)>>4)`）。不命中返回 0。 | verified |
| `0x6204AD61` | 69 | `sub_6204AD61` | 把块归还到 region 目录：`*(region + 8*((addr-region[4])>>12) + 24) += *chain`、清 `*chain`、`next=241(0xF1)`；当目录项累计到 `0xF0(240)` 时 `++dword_6205B83C`，到 32 就 `sub_6204AC48(16)` 反提交页。 | verified |
| `0x6204ADA6` | 520 | `sub_6204ADA6` | 虚拟内存（类型 2）堆的「分配 n 个 16 字节单元」：先扫每个 region 的目录找连续空闲段（`sub_6204AFAE`），找不到就 `VirtualAlloc(...,0x1000,4)` 提交新页并造 240 项目录，再把首段标记已用、更新目录/计数器，返回块指针（`i+64`），块首字节记 `n`。 | verified |
| `0x6204AFAE` | 292 | `sub_6204AFAE` | 在单个 region 的目录里找 `a3` 个连续空闲单元并标记占用（`*p = a3`），处理「当前块尾部剩余空间」（`a1+4`）与从块头回卷扫描两种情况，返回块指针（等价式 `16*(block+8) - 15*a1`）。 | verified |
| `0x6204B0D2` | 169 | `sub_6204B0D2` | 在**不移动数据**的前提下调整块大小：若现有单元数 `v4 > a4` 就缩短（`*chain=a4`、目录计数加回差量，返回 1）；若 `v4 < a4` 则检查后面是否有足够连续空单元，够则延长并移动 region 的「当前块游标」，否则返回 0（由调用方退化为重新分配 + 拷贝）。 | verified |
| `0x6204B2D9` | 41 | `__mtinitlocks` | [库] CRT/STL 运行库代码（41B） | library |
| `0x6204B302` | 108 | `__mtdeletelocks` | [库] CRT/STL 运行库代码（108B） | library |
| `0x6204B36E` | 97 | `__lock` | [库] CRT/STL 运行库代码（97B） | library |
| `0x6204B3CF` | 21 | `__unlock` | [库] CRT/STL 运行库代码（21B） | library |
| `0x6204B3FB` | 1 | `nullsub_5` | [跳板] 转发到目标函数（1B） | thunk |
| `0x6204B3FC` | 36 | `?_set_new_handler@@YAP6AHI@ZP6AHI@Z@Z` | [库] _set_new_handler | library |
| `0x6204B420` | 6 | `sub_6204B420` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6204B426` | 27 | `__callnewh` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6204B441` | 444 | `__ioinit` | [库] CRT/STL 运行库代码（444B） | library |
| `0x6204B5FD` | 84 | `__ioterm` | [库] CRT/STL 运行库代码（84B） | library |
| `0x6204B651` | 185 | `__setenvp` | [库] CRT/STL 运行库代码（185B） | library |
| `0x6204B70A` | 153 | `__setargv` | [库] CRT/STL 运行库代码（153B） | library |
| `0x6204B7A3` | 436 | `_parse_cmdline` | [库] CRT/STL 运行库代码（436B） | library |
| `0x6204B957` | 306 | `___crtGetEnvironmentStringsA` | [库] CRT/STL 运行库代码（306B） | library |
| `0x6204BA89` | 57 | `__FF_MSGBANNER` | [库] CRT/STL 运行库代码（57B） | library |
| `0x6204BAC2` | 339 | `__NMSG_WRITE` | [库] CRT/STL 运行库代码（339B） | library |
| `0x6204BC50` | 7 | `_strcpy` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6204BC60` | 224 | `_strcat` | [库] CRT/STL 运行库代码（224B） | library |
| `0x6204BD40` | 132 | `_strcmp` | [库] CRT/STL 运行库代码（132B） | library |
| `0x6204BDC4` | 70 | `?__CxxUnhandledExceptionFilter@@YGJPAU_EXCEPTION_POINTERS@@@Z` | [库] CRT/STL 运行库代码（70B） | library |
| `0x6204BE0A` | 17 | `sub_6204BE0A` | `SetUnhandledExceptionFilter(__CxxUnhandledExceptionFilter)` 并缓存旧值到 `lpfn`（C++ 运行库构造期安装自己的 UEF）。 | verified |
| `0x6204BE1B` | 13 | `sub_6204BE1B` | 恢复原 UEF：`SetUnhandledExceptionFilter(lpfn)`。 | verified |
| `0x6204BE28` | 28 | `?_ValidateRead@@YAHPBXI@Z` | [库] _ValidateRead | library |
| `0x6204BE44` | 28 | `?_ValidateWrite@@YAHPAXI@Z` | [库] _ValidateWrite | library |
| `0x6204BE60` | 24 | `?_ValidateExecute@@YAHP6GHXZ@Z` | [库] _ValidateExecute | library |
| `0x6204BE78` | 23 | `_abort` | [库] CRT/STL 运行库代码（23B） | library |
| `0x6204BE8F` | 19 | `__statusfp` | [库] CRT/STL 运行库代码（19B） | library |
| `0x6204BEA2` | 20 | `__clearfp` | [库] CRT/STL 运行库代码（20B） | library |
| `0x6204BEB6` | 53 | `__control87` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6204BEEB` | 22 | `__controlfp` | [库] CRT/STL 运行库代码（22B） | library |
| `0x6204BF01` | 43 | `__fpreset` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6204BF2C` | 146 | `__abstract_cw` | [库] CRT/STL 运行库代码（146B） | library |
| `0x6204BFBE` | 137 | `__hw_cw` | [库] CRT/STL 运行库代码（137B） | library |
| `0x6204C047` | 53 | `__abstract_sw` | [库] CRT/STL 运行库代码（53B） | library |
| `0x6204C07C` | 117 | `__isctype` | [库] CRT/STL 运行库代码（117B） | library |
| `0x6204C0F1` | 8 | `__tolower` | [库] CRT/STL 运行库代码（8B） | library |
| `0x6204C0F9` | 111 | `_tolower` | [库] CRT/STL 运行库代码（111B） | library |
| `0x6204C168` | 203 | `_tolower_0` | [库] CRT/STL 运行库代码（203B） | library |
| `0x6204C233` | 73 | `__ZeroTail` | [库] CRT/STL 运行库代码（73B） | library |
| `0x6204C27C` | 86 | `__IncMan` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6204C2D2` | 140 | `__RoundMan` | [库] CRT/STL 运行库代码（140B） | library |
| `0x6204C35E` | 27 | `__CopyMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6204C379` | 12 | `__FillZeroMan` | [库] CRT/STL 运行库代码（12B） | library |
| `0x6204C385` | 27 | `__IsZeroMan` | [库] CRT/STL 运行库代码（27B） | library |
| `0x6204C3A0` | 141 | `__ShrMan` | [库] CRT/STL 运行库代码（141B） | library |
| `0x6204C42D` | 364 | `__ld12cvt` | [库] CRT/STL 运行库代码（364B） | library |
| `0x6204C599` | 22 | `sub_6204C599` | 12 字节 MS 长双精度 → `double`：`_ld12cvt(a1, a2, dword_6205A888)`。 | verified |
| `0x6204C5AF` | 22 | `sub_6204C5AF` | 同上但目标为 `float`：`_ld12cvt(a1, a2, dword_6205A8A0)`。 | verified |
| `0x6204C5C5` | 122 | `__ld12told` | [库] CRT/STL 运行库代码（122B） | library |
| `0x6204C63F` | 45 | `sub_6204C63F` | `__strgtold12` 把字符串解析成 MS 长双精度，再 `sub_6204C599` 转 `double` 存回 `*a1`（`atof` 家族的 `_atodbl`）。 | verified |
| `0x6204C66C` | 46 | `__atoldbl` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6204C69A` | 45 | `sub_6204C69A` | 同上但输出 `float`（`_atoflt`）。 | verified |
| `0x6204C6C7` | 119 | `__fptostr` | [库] CRT/STL 运行库代码（119B） | library |
| `0x6204C73E` | 92 | `__fltout2` | [库] CRT/STL 运行库代码（92B） | library |
| `0x6204C79A` | 182 | `___dtold` | [库] CRT/STL 运行库代码（182B） | library |
| `0x6204C850` | 88 | `_memset` | [库] CRT/STL 运行库代码（88B） | library |
| `0x6204C8A8` | 7 | `__fptrap` | [库] CRT/STL 运行库代码（7B） | library |
| `0x6204C8B1` | 23 | `_strtol` | [库] CRT/STL 运行库代码（23B） | library |
| `0x6204C8C8` | 517 | `_strtoxl` | [库] CRT/STL 运行库代码（517B） | library |
| `0x6204CB00` | 188 | `_strchr` | [库] CRT/STL 运行库代码（188B） | library |
| `0x6204CBC0` | 128 | `_strstr` | [库] CRT/STL 运行库代码（128B） | library |
| `0x6204CC40` | 56 | `_strncmp` | [库] CRT/STL 运行库代码（56B） | library |
| `0x6204CC80` | 47 | `__alloca_probe` | [库] CRT/STL 运行库代码（47B） | library |
| `0x6204CCAF` | 429 | `__setmbcp` | [库] CRT/STL 运行库代码（429B） | library |
| `0x6204CE5C` | 74 | `_getSystemCP` | [库] CRT/STL 运行库代码（74B） | library |
| `0x6204CEA6` | 51 | `_CPtoLCID` | [库] CRT/STL 运行库代码（51B） | library |
| `0x6204CED9` | 41 | `_setSBCS` | [库] CRT/STL 运行库代码（41B） | library |
| `0x6204CF02` | 389 | `_setSBUpLow` | [库] CRT/STL 运行库代码（389B） | library |
| `0x6204D087` | 16 | `__getmbcp` | [库] CRT/STL 运行库代码（16B） | library |
| `0x6204D097` | 28 | `___initmbctable` | [库] CRT/STL 运行库代码（28B） | library |
| `0x6204D0B3` | 137 | `___crtMessageBoxA` | [库] CRT/STL 运行库代码（137B） | library |
| `0x6204D140` | 254 | `_strncpy` | [库] CRT/STL 运行库代码（254B） | library |
| `0x6204D23E` | 386 | `_signal` | [库] CRT/STL 运行库代码（386B） | library |
| `0x6204D3C0` | 98 | `_ctrlevent_capture@4` | [库] CRT/STL 运行库代码（98B） | library |
| `0x6204D422` | 386 | `_raise` | [库] CRT/STL 运行库代码（386B） | library |
| `0x6204D5A4` | 61 | `_siglookup` | [库] CRT/STL 运行库代码（61B） | library |
| `0x6204D5EA` | 9 | `___pxcptinfoptrs` | [库] CRT/STL 运行库代码（9B） | library |
| `0x6204D5F3` | 329 | `___crtGetStringTypeA` | [库] CRT/STL 运行库代码（329B） | library |
| `0x6204D73C` | 582 | `_setlocale` | [库] CRT/STL 运行库代码（582B） | library |
| `0x6204D982` | 283 | `__setlocale_set_cat` | [库] CRT/STL 运行库代码（283B） | library |
| `0x6204DA9D` | 185 | `__setlocale_get_all` | [库] CRT/STL 运行库代码（185B） | library |
| `0x6204DB56` | 280 | `__expandlocale` | [库] CRT/STL 运行库代码（280B） | library |
| `0x6204DC6E` | 3 | `sub_6204DC6E` | [库] CRT/STL 运行库代码（3B） | library |
| `0x6204DC71` | 37 | `__strcats` | [库] CRT/STL 运行库代码（37B） | library |
| `0x6204DC96` | 204 | `___lc_strtolc` | [库] CRT/STL 运行库代码（204B） | library |
| `0x6204DD62` | 83 | `___lc_lctostr` | [库] CRT/STL 运行库代码（83B） | library |
| `0x6204DDB5` | 548 | `___crtLCMapStringA` | [库] CRT/STL 运行库代码（548B） | library |
| `0x6204DFD9` | 43 | `_strncnt` | [库] CRT/STL 运行库代码（43B） | library |
| `0x6204E004` | 33 | `___addl` | [库] CRT/STL 运行库代码（33B） | library |
| `0x6204E025` | 94 | `___add_12` | [库] CRT/STL 运行库代码（94B） | library |
| `0x6204E083` | 46 | `___shl_12` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6204E0B1` | 45 | `___shr_12` | [库] CRT/STL 运行库代码（45B） | library |
| `0x6204E0DE` | 199 | `___mtold12` | [库] CRT/STL 运行库代码（199B） | library |
| `0x6204E1A5` | 1185 | `___strgtold12` | [库] CRT/STL 运行库代码（1185B） | library |
| `0x6204E676` | 60 | `___STRINGTOLD` | [库] CRT/STL 运行库代码（60B） | library |
| `0x6204E6B2` | 659 | `_$I10_OUTPUT` | [库] CRT/STL 运行库代码（659B） | library |
| `0x6204E945` | 8 | `__toupper` | [库] CRT/STL 运行库代码（8B） | library |
| `0x6204E94D` | 111 | `_toupper` | [库] CRT/STL 运行库代码（111B） | library |
| `0x6204E9BC` | 204 | `_toupper_0` | [库] CRT/STL 运行库代码（204B） | library |
| `0x6204EA88` | 145 | `___init_time` | [库] CRT/STL 运行库代码（145B） | library |
| `0x6204EB19` | 846 | `__get_lc_time` | [库] CRT/STL 运行库代码（846B） | library |
| `0x6204EE67` | 400 | `__free_lc_time` | [库] CRT/STL 运行库代码（400B） | library |
| `0x6204EFF7` | 469 | `___init_numeric` | [库] CRT/STL 运行库代码（469B） | library |
| `0x6204F1CC` | 55 | `_fix_grouping` | [库] CRT/STL 运行库代码（55B） | library |
| `0x6204F203` | 203 | `___init_monetary` | [库] CRT/STL 运行库代码（203B） | library |
| `0x6204F2CE` | 290 | `__get_lc_lconv` | [库] CRT/STL 运行库代码（290B） | library |
| `0x6204F3F0` | 55 | `_fix_grouping_0` | [库] CRT/STL 运行库代码（55B） | library |
| `0x6204F427` | 78 | `__free_lc_lconv` | [库] CRT/STL 运行库代码（78B） | library |
| `0x6204F475` | 581 | `___init_ctype` | [库] CRT/STL 运行库代码（581B） | library |
| `0x6204F6BA` | 3 | `sub_6204F6BA` | [跳板] 转发到目标函数（3B） | thunk |
| `0x6204F6C0` | 62 | `_strcspn` | [库] CRT/STL 运行库代码（62B） | library |
| `0x6204F700` | 58 | `_strpbrk` | [库] CRT/STL 运行库代码（58B） | library |
| `0x6204F73A` | 381 | `___get_qualified_locale` | [库] CRT/STL 运行库代码（381B） | library |
| `0x6204F8B7` | 88 | `_TranslateName` | [库] CRT/STL 运行库代码（88B） | library |
| `0x6204F90F` | 135 | `_GetLcidFromLangCountry` | [库] CRT/STL 运行库代码（135B） | library |
| `0x6204F996` | 516 | `_LangCountryEnumProc@4` | [库] CRT/STL 运行库代码（516B） | library |
| `0x6204FB9A` | 86 | `_GetLcidFromLanguage` | [库] CRT/STL 运行库代码（86B） | library |
| `0x6204FBF0` | 189 | `_LanguageEnumProc@4` | [库] CRT/STL 运行库代码（189B） | library |
| `0x6204FCAD` | 55 | `_GetLcidFromCountry` | [库] CRT/STL 运行库代码（55B） | library |
| `0x6204FCE4` | 134 | `_CountryEnumProc@4` | [库] CRT/STL 运行库代码（134B） | library |
| `0x6204FD6A` | 26 | `_GetLcidFromDefault` | [库] CRT/STL 运行库代码（26B） | library |
| `0x6204FD84` | 102 | `_ProcessCodePage` | [库] CRT/STL 运行库代码（102B） | library |
| `0x6204FDEA` | 31 | `_TestDefaultCountry` | [库] CRT/STL 运行库代码（31B） | library |
| `0x6204FE09` | 98 | `_TestDefaultLanguage` | [库] CRT/STL 运行库代码（98B） | library |
| `0x6204FE6B` | 54 | `_IsThisWindowsNT` | [库] CRT/STL 运行库代码（54B） | library |
| `0x6204FEA1` | 230 | `_crtGetLocaleInfoA@16` | [库] CRT/STL 运行库代码（230B） | library |
| `0x6204FF87` | 57 | `_LcidFromHexString` | [库] CRT/STL 运行库代码（57B） | library |
| `0x6204FFC0` | 33 | `_GetPrimaryLen` | [库] CRT/STL 运行库代码（33B） | library |
| `0x6204FFE1` | 544 | `___ld12mul` | [库] CRT/STL 运行库代码（544B） | library |
| `0x62050201` | 124 | `___multtenpow12` | [库] CRT/STL 运行库代码（124B） | library |
| `0x6205027D` | 143 | `__Getdays` | [库] CRT/STL 运行库代码（143B） | library |
| `0x6205030C` | 149 | `__Getmonths` | [库] CRT/STL 运行库代码（149B） | library |
| `0x620503A1` | 562 | `__Gettnames` | [库] CRT/STL 运行库代码（562B） | library |
| `0x620505EE` | 250 | `sub_620505EE` | 带 `%` 格式化的时间串生成器：`InterlockedIncrement(&dword_6205BB60)` 做重入保护（`dword_6205BB5C` 非 0 时改用 `_lock(19)`），逐字符拷贝，遇 `%` 时处理可选的 `#` 修饰位（写 `dword_6205BB54`）后 `_expandtime(fmtch, a4, &out, &remain, buffer)`；对 `off_6205A67C` 双字节字符前导（`[..+1] & 0x80`）多输出一个字节；缓冲耗尽返回 0，否则补 `'\0'` 并返回已写长度。 | verified |
| `0x620506E8` | 1007 | `__expandtime` | [库] CRT/STL 运行库代码（1007B） | library |
| `0x62050AD7` | 39 | `__store_str` | [库] CRT/STL 运行库代码（39B） | library |
| `0x62050AFE` | 111 | `__store_num` | [库] CRT/STL 运行库代码（111B） | library |
| `0x62050B6D` | 73 | `__store_number` | [库] CRT/STL 运行库代码（73B） | library |
| `0x62050BB6` | 719 | `__store_winword` | [库] CRT/STL 运行库代码（719B） | library |
| `0x62050E85` | 312 | `___getlocaleinfo` | [库] CRT/STL 运行库代码（312B） | library |
| `0x62050FBD` | 6 | `sub_62050FBD` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62050FC3` | 453 | `___crtGetStringTypeW` | [库] CRT/STL 运行库代码（453B） | library |
| `0x62051188` | 45 | `__itoa` | [库] CRT/STL 运行库代码（45B） | library |
| `0x620511B5` | 92 | `_xtoa` | [库] CRT/STL 运行库代码（92B） | library |
| `0x62051211` | 42 | `__ltoa` | [库] CRT/STL 运行库代码（42B） | library |
| `0x6205123B` | 27 | `__ultoa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62051256` | 49 | `__i64toa` | [库] CRT/STL 运行库代码（49B） | library |
| `0x62051287` | 134 | `_x64toa@20` | [库] CRT/STL 运行库代码（134B） | library |
| `0x6205130D` | 27 | `__ui64toa` | [库] CRT/STL 运行库代码（27B） | library |
| `0x62051330` | 208 | `__strcmpi` | [库] CRT/STL 运行库代码（208B） | library |
| `0x62051400` | 257 | `__strnicmp` | [库] CRT/STL 运行库代码（257B） | library |
| `0x62051501` | 139 | `_atol` | [库] CRT/STL 运行库代码（139B） | library |
| `0x62051597` | 186 | `__atoi64` | [库] CRT/STL 运行库代码（186B） | library |
| `0x62051651` | 46 | `___tzset` | [库] CRT/STL 运行库代码（46B） | library |
| `0x6205167F` | 22 | `__tzset` | [库] CRT/STL 运行库代码（22B） | library |
| `0x62051695` | 647 | `__tzset_lk` | [库] CRT/STL 运行库代码（647B） | library |
| `0x6205193D` | 428 | `__isindst_0` | [库] CRT/STL 运行库代码（428B） | library |
| `0x62051AE9` | 320 | `_cvtdate` | [库] CRT/STL 运行库代码（320B） | library |
| `0x62051C29` | 275 | `___crtGetLocaleInfoW` | [库] CRT/STL 运行库代码（275B） | library |
| `0x62051D3C` | 286 | `___crtGetLocaleInfoA` | [库] CRT/STL 运行库代码（286B） | library |
| `0x62051E60` | 104 | `__aulldiv` | [库] CRT/STL 运行库代码（104B） | library |
| `0x62051ED0` | 117 | `__aullrem` | [库] CRT/STL 运行库代码（117B） | library |
| `0x62051F50` | 52 | `__allmul` | [库] CRT/STL 运行库代码（52B） | library |
| `0x62051FA5` | 125 | `_getenv` | [库] CRT/STL 运行库代码（125B） | library |
| `0x62052022` | 63 | `__mbsnbicoll` | [库] CRT/STL 运行库代码（63B） | library |
| `0x62052061` | 110 | `___wtomb_environ` | [库] CRT/STL 运行库代码（110B） | library |
| `0x620520CF` | 637 | `___crtCompareStringA` | [库] CRT/STL 运行库代码（637B） | library |
| `0x6205234C` | 43 | `_strncnt_0` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62052377` | 391 | `___crtsetenv` | [库] CRT/STL 运行库代码（391B） | library |
| `0x620524FE` | 88 | `_findenv` | [库] CRT/STL 运行库代码（88B） | library |
| `0x62052556` | 103 | `_copy_environ` | [库] CRT/STL 运行库代码（103B） | library |
| `0x620525BD` | 151 | `__mbschr` | [库] CRT/STL 运行库代码（151B） | library |
| `0x62052654` | 43 | `__strdup` | [库] CRT/STL 运行库代码（43B） | library |
| `0x62052680` | 6 | `RtlUnwind` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052686` | 6 | `GetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205268C` | 6 | `CreateThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052692` | 6 | `GetCurrentThreadId_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052698` | 6 | `TlsSetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205269E` | 6 | `ExitThread` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526A4` | 6 | `HeapFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526AA` | 6 | `HeapAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526B0` | 6 | `GetCommandLineA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526B6` | 6 | `GetVersion` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526BC` | 6 | `RaiseException` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526C2` | 6 | `TlsAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526C8` | 6 | `TlsFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526CE` | 6 | `SetLastError` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526D4` | 6 | `TlsGetValue` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526DA` | 6 | `GetCurrentThread_0` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526E0` | 6 | `GetProcAddress` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526E6` | 6 | `GetModuleHandleA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526EC` | 6 | `ExitProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526F2` | 6 | `TerminateProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526F8` | 6 | `GetCurrentProcess` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620526FE` | 6 | `UnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052704` | 6 | `HeapReAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205270A` | 6 | `HeapSize` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052710` | 6 | `GetModuleFileNameA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052716` | 6 | `GetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205271C` | 6 | `GetVersionExA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052722` | 6 | `HeapDestroy` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052728` | 6 | `HeapCreate` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205272E` | 6 | `VirtualFree` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052734` | 6 | `VirtualAlloc` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205273A` | 6 | `IsBadWritePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052740` | 6 | `FatalAppExitA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052746` | 6 | `SetHandleCount` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205274C` | 6 | `GetStdHandle` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052752` | 6 | `GetFileType` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052758` | 6 | `GetStartupInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205275E` | 6 | `FreeEnvironmentStringsA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052764` | 6 | `FreeEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205276A` | 6 | `WideCharToMultiByte` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052770` | 6 | `GetEnvironmentStrings` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052776` | 6 | `GetEnvironmentStringsW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205277C` | 6 | `WriteFile` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052782` | 6 | `SetUnhandledExceptionFilter` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052788` | 6 | `IsBadReadPtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205278E` | 6 | `IsBadCodePtr` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052794` | 6 | `GetCPInfo` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205279A` | 6 | `GetACP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527A0` | 6 | `GetOEMCP` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527A6` | 6 | `LoadLibraryA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527AC` | 6 | `SetConsoleCtrlHandler` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527B2` | 6 | `MultiByteToWideChar` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527B8` | 6 | `GetStringTypeA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527BE` | 6 | `GetStringTypeW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527C4` | 6 | `Sleep` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527CA` | 6 | `LCMapStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527D0` | 6 | `LCMapStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527D6` | 6 | `IsValidLocale` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527DC` | 6 | `IsValidCodePage` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527E2` | 6 | `GetLocaleInfoA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527E8` | 6 | `EnumSystemLocalesA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527EE` | 6 | `GetUserDefaultLCID` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527F4` | 6 | `GetTimeZoneInformation` | [跳板] 转发到目标函数（6B） | thunk |
| `0x620527FA` | 6 | `GetLocaleInfoW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052800` | 6 | `CompareStringA` | [跳板] 转发到目标函数（6B） | thunk |
| `0x62052806` | 6 | `CompareStringW` | [跳板] 转发到目标函数（6B） | thunk |
| `0x6205280C` | 6 | `SetEnvironmentVariableA` | [跳板] 转发到目标函数（6B） | thunk |