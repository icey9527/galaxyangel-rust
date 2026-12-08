# B124 · IksSnd · CDS 设备对象生命周期与音频线程 (content_key=6f3a85ef58f1)

- 批次 ID: B124（会漂移，仅作参考；以 content_key 为准）
- content_key: 6f3a85ef58f1
- 模块: IksSnd
- 功能域: **audio**（pick_batch 标成 `scene`，是启发式误判；4 个函数全部是 DirectSound 设备对象/音频线程，见证据）
- 处理函数数: 4
- 已确认: 4 / 存疑: 0
- 完成时间: 2026-12-08T11:05:00+09:00
- 执行者: wa8

## 先说清对象（4 个函数共用同一个 `this`，0x60 B 的**设备对象**）

本批 4 个函数全部围绕同一块 0x60 字节堆对象（全局 `ArgList`，`asm:19481`）。
`0x62042F90` 构造它、`0x62043110` 析构它、`0x62043340` 填它、`0x62043690` 用它的定时器跑泵循环。

字段表（**全部 `[ASM-VERIFIED]`**，数字为字节偏移）：

| 偏移 | 类型 | 语义 | 证据 |
|---|---|---|---|
| `+0x00` | DWORD | flags；**bit0 = "DS8 及缓冲已建好"** | `asm:4302` `test al,1`；`asm:4593` `or ecx,1` |
| `+0x04` | HWND | `CDS::Init` 传入的宿主窗口 | `asm:4519` `mov [esi+4], eax`(arg_0)；`0x62042D70` `asm:3748` 当 `PostMessageA` 的 hWnd |
| `+0x08` | `IDirectSound8*` | `DirectSoundCreate8` 输出 | `asm:4309-4313` `lea ebp,[esi+8]; push ebp; call DirectSoundCreate8` |
| `+0x0C` | `IDirectSoundBuffer*` | **primary buffer**（已 `SetFormat`） | `asm:4329` `[ecx+0x18]`=CreateSoundBuffer 输出到 `esi+0xC` |
| `+0x10` | `IDirectSoundBuffer*` | **4 字节循环静音缓冲** | `asm:4421` CreateSoundBuffer 输出到 `esi+0x10` |
| `+0x14` | HANDLE | 音频线程（`_beginthreadex`） | `asm:4506-4516` |
| `+0x18` | HANDLE | 唤醒/退出事件（`CreateEventA(0,0,0,0)`） | `asm:4500-4504` |
| `+0x1C` | HANDLE | 定时器事件（`SetTimerEvent(8ms)`） | `asm:4501-4507` |
| `+0x20` | DWORD | 容量 = **2 × voice 数** | `asm:4520-4521` `lea eax,[ecx+ecx]; mov [esi+0x20],eax` |
| `+0x24` | CRITICAL_SECTION | 36 B 临界区 | `asm:3869-3872` |
| `+0x3C` | DWORD | 0（本批未见用途） | `asm:3857` |
| `+0x40` | BYTE | 未初始化残留（`mov [esi+40h], al` 读的是未初始化栈字节，属原版 UB） | `asm:3843`+`3858` |
| `+0x44` | `wave**` | 活动 wave 指针向量 begin | `0x62043690` `asm:4693/4711` |
| `+0x48` | `wave**` | 向量 cur | 同上 |
| `+0x4C` | `wave**` | 向量 cap end（stride 8） | `asm:4573` |
| `+0x50` | `CTimeCounter` | IksBase 计时器 | `asm:3862-3865` |
| `+0x58` | `CMMTimer` | IksBase 多媒体定时器 | `asm:3866-3868` |

> `0x60` = 96 B；向量元素是 8 B（`{id, wave*}`, 见 `0x62043BE0` 尾部 `*a2 = *(v26+3)`）。

---

## 函数明细

### `0x62042F90` — `CDSEngine_ctor`（设备对象构造，非标号名 `sub_62042F90`）

- **大小**: 330 B（`62042F90..620430DA`）
- **摘要**: 构造 0x60 B 的设备对象：清零所有字段、装 `CTimeCounter`(+0x50) 与 `CMMTimer`(+0x58)、`InitializeCriticalSection(+0x24)`、`InstallIPFProc()`，然后**预分配 wave 向量**到 0x20 个元素（0x100 B = 32×8）。
- **证据**: `[ASM-VERIFIED]`（`asm:3824-3962`）
- **调用者**: `0x620423E0`、`0x620425C0`、`0x62042A00`、`0x62042D70`、`0x62043980`(=`CDS::CDS`)、`0x62043A50`(=`CDS::CDS` copy)、`0x62045CB0`
- **置信度**: high

#### 关键证据

1. 字段初始化顺序（`asm:3849-3861`）：`[+0]=[+4]=[+8]=[+0xC]=[+0x10]=[+0x14]=[+0x1C]=0`、`[+0x20]=0x10`、`[+0x3C]=0`、`[+0x40]=al`、`[+0x44]=[+0x48]=[+0x4C]=0`。
   **`[+0x20]=0x10` 与后续 `0x62043340` 的 `2*voices` 同单位** → 0x10 是默认容量，不是元素数以外的量纲，可确认容量单位是「元素个数」。
2. `asm:3862-3865` `push 7FFFFFFFh; lea ecx,[esi+50h]; call CTimeCounter::CTimeCounter` → 计时器上限 0x7FFFFFFF（与 IksBase 同款）。
3. `asm:3873` `call InstallIPFProc()`（IksBase 导出）—— 音频线程要用的浮点/异常保护安装点。**配对析构在 `0x62043110` 的 `asm:4103` `UnInstallIPFProc()`。**
4. 向量扩容（`asm:3874-3881`）：若 `begin != 0 && (cap-end - begin)>>3 >= 0x20` 就直接 `return this`（**已经是 32 槽就不再分配**）；否则 `sub_620460E0(0x100)` 新分配 0x100 B，逐 8 B 线性拷贝旧内容，`sub_62046130` 释放旧块，`[+0x4C]=new+0x100`、`[+0x44]=new`、`[+0x48]=new+8*oldCount`（`asm:3916-3943`）。
5. `sub_620460E0` = **本 DLL 自带的分级内存池分配器**（`asm:10053`：`size<=0x20` / `<=0x80` / `<=0x200` 走三张不同的池表 `dword_6205B770 / dword_6205B794 / dword_6205B7B8`，更大走 `sub_62047567`），`sub_62046130` 是对称释放。

- **存疑/看不懂**: `+0x40` 那个字节 `mov [esi+40h], al` 取自**未初始化的栈字节**（`asm:3843` `mov al,[esp+14h+var_11]`），是原版未定义行为，无业务含义。**未深挖**，不影响功能。

---

### `0x62043110` — `CDSEngine_dtor`（设备对象析构，非标号名 `sub_62043110`）

- **大小**: 316 B（`62043110..6204324C`）
- **摘要**: 若 `flags&1`（已初始化）：`SetEvent(+0x18)` 唤醒音频线程 → `WaitForSingleObject(+0x14, 3000)` 等它退出 → 关两个句柄 → `DeleteTimerEvent` → 进临界区把**所有活动 wave 逐个析构+释放** → `Stop`+`Release` 那两个 buffer(+0x10, +0x0C) → 出临界区；再 `UnInstallIPFProc`、删临界区、`~CMMTimer`、`~CTimeCounter`、释放向量并清零。
- **证据**: `[ASM-VERIFIED]`（`asm:3994-4128`）
- **调用者**: `0x62041E70`、`0x620423E0`、`0x620425C0`、`0x62042A00`、`0x62042D70`、`0x62043B20`(=`CDS::~CDS`)
- **置信度**: high

#### 关键证据

1. `asm:4019-4022` `mov al,[esi]; test al,1; jz 620431F5` → **未初始化则整段跳过**（只做 `UnInstallIPFProc` 之后的收尾），说明构造/析构是「半初始化安全」的。
2. 线程收尾三步（`asm:4028-4044`）：`SetEvent([esi+18h])` → `WaitForSingleObject([esi+14h], 0xBB8=3000)` → `CloseHandle([esi+14h])`、`CloseHandle([esi+18h])`。**3000 ms 超时是硬值**，与 `0x62043690` 里 `WaitForMultipleObjects(..., 0xBB8)` 的 3000 ms 对应。
3. `asm:4047-4050` `DeleteTimerEvent([esi+58h], [esi+1Ch])` —— 注意 timer 事件**只在这里删**，`0x62042D70` 不删。
4. wave 清理（`asm:4055-4077`）：`begin=[+0x44]`、`end=[+0x48]`，stride 8，取 `[edi+4]` 为 wave 指针；非空则 `call 0x620418A0`（wave 析构）+ `sub_62046130`（free）。
5. buffer 释放（`asm:4079-4095`）：先 `[[+0x10]]` → `call [ecx+0x48]`(**Stop**)、`call [edx+8]`(**Release**)；再对 `[+0x0C]` 同样两下。**顺序是静音缓冲先、primary 后。**
6. `asm:4103-4112`：`UnInstallIPFProc()` → `DeleteCriticalSection(+0x24)` → `~CMMTimer(+0x58)` → `~CTimeCounter(+0x50)`。**与 ctor 严格逆序**（ctor 是 TCC→MMTimer→CS，dtor 是 CS→MMTimer→TCC，注意 TCC/MMTimer 顺序其实是同序，仅 CS 提前）。
7. `asm:4113-4122` 释放 `[+0x44]` 并三字段全清零 —— 可重入调用安全。

---

### `0x62043340` — `CDSEngine_Init`（= `CDS::Init` 的实际实现，非标号名 `sub_62043340`）

- **大小**: 825 B（`62043340..62043679`）
- **摘要**: DirectSound8 全量初始化：`DirectSoundCreate8` → `SetCooperativeLevel(hwnd, DSSCL_PRIORITY=2)` → 建 **primary buffer** 并 `SetFormat(16-bit mono @ arg_4 Hz)` → 建 **4 字节循环静音缓冲**(`esi+0x10`) 并 `Play(0,0,1)` 循环 → `CreateEventA` + `SetTimerEvent(8ms)` + `_beginthreadex(StartAddress)` 起音频线程 → 按 `2*voices` 扩容 wave 向量 → `flags |= 1`。
- **证据**: `[ASM-VERIFIED]`（`asm:4258-4613`）
- **调用者**: **`CDS::Init`（`0x62043B70`）**，`asm:4259` 的 CODE XREF 明写 `CDS::Init(HWND__ *,ulong,ulong)+18↓p`；`pseudo:2419` `v5 = sub_62043340((char *)ArgList, (int)a2, a3, a4)`
- **置信度**: high

#### 参数

`int sub_62043340(void *this /*=ArgList 设备对象*/, int a2 /*HWND*/, int a3 /*采样率*/, int a4 /*voice 数*/)`
—— 采样率证据：`asm:4388-4395` `mov eax,[esp+arg_4]; mov [var_40],eax`（WAVEFORMATEX.nSamplesPerSec），`lea edx,[eax+eax]; mov [var_3C],edx`（nAvgBytesPerSec = 2×采样率，即 16-bit 单声道）；
—— voice 数证据：`asm:4515-4521` `mov ecx,[esp+80h+arg_8]; lea eax,[ecx+ecx]; mov [esi+20h],eax`。

#### 关键证据（错误码是本函数最硬的指纹）

| 失败点 | 汇编 | 返回码 |
|---|---|---|
| `DirectSoundCreate8` < 0 | `asm:4313-4318` | **`0x510A1001`** = 1359613953 |
| `[ecx+0x18]`(=`IDirectSound8::SetCooperativeLevel`) < 0 | `asm:4329-4343` | **`0x510A1002`** = 1359613954 |
| `[edx+0x0C]`(=`CreateSoundBuffer`) < 0 | `asm:4363-4378` | **`0x510A1003`** = 1359613955 |

与 `CDS::Init` 对照：`BOOL CDS::Init(...) { v5 = sub_62043340(...); *((_DWORD*)this+1) = v5; return v5 == 0; }`（`pseudo:2419-2425`）→ **`CDS+4` 存的是错误码，不是句柄**。

1. 临界区全程持有（`asm:4296-4299` 进，`asm:4599` 出），所有失败路径都先 `LeaveCriticalSection` 再返回。
2. **重入保护**：`asm:4300-4305` `test al,1; jz ok` → 若 `flags&1` 已置位，直接 `LeaveCriticalSection; return 0`（**幂等**）。
3. `SetCooperativeLevel(hwnd, 2)`：`asm:4324-4329` `push 2; push edx(arg_0=HWND); push eax(DS8); call [ecx+0x18]` → **2 = DSSCL_PRIORITY**。
4. **primary buffer**：`asm:4347-4363` 用 `rep stosd` 把 36 B 的 `DSBUFFERDESC` 清零，置 `dwSize=0x24(36)`、`dwFlags=0x11`，`CreateSoundBuffer` 输出到 `esi+0xC`。
5. **`SetFormat` 到 16-bit 单声道**：`asm:4382-4403` WAVEFORMATEX 组装为
   `wFormatTag=1(PCM)`, `nChannels=1`, `nSamplesPerSec=arg_4`, `nAvgBytesPerSec=2*arg_4`, `nBlockAlign=2`, `wBitsPerSample=0x10(16)`，
   然后 `push &var_44; push eax(primary); call [ecx+0x38]` → **`IDirectSoundBuffer::SetFormat`（槽 +0x38）**。
6. **`esi+0x10` 的 4 字节循环静音缓冲**：`asm:4404-4421` 第二个 `DSBUFFERDESC` 置 `dwBufferBytes=4`、`dwFlags=8`、`lpwfxFormat=&上述 WAVEFORMATEX`，`CreateSoundBuffer` 输出到 `esi+0x10`；随后 `asm:4424-4481` `Lock(0,0,...,DSBLOCK_ENTIREBUFFER=2)` → 两段 `memset 0` → `Unlock` → `Play(0,0,1)`（loop=TRUE）。
   - **语义未深挖**：这块 4 B 缓冲既不写数据也不设通知位置，最可能是「让 DirectSound 混音线程保持活跃 / 兼容某些驱动的静音 carrier」。**标为看不懂，未深挖**，但不影响移植（Rust 侧用 cpal/rodio 无需此 hack）。
7. **音频线程装配**（`asm:4496-4516`）：
   ```
   [esi+0x18] = CreateEventA(0,0,0,0)
   [esi+0x1C] = SetTimerEvent(&timer@+0x58, 8, 0)      // 8 ms
   [esi+0x14] = _beginthreadex(0, 0, StartAddress, esi, 0, &ThrdAddr)
   [esi+0x04] = arg_0                                   // HWND
   [esi+0x20] = 2*arg_8
   ```
   → **泵的节拍是 8 ms（≈125 Hz）**，这是音频时序的关键常量，Rust 侧需对齐（否则淡入淡出时长会有量化偏差）。
8. 向量扩容到 `2*voices`（`asm:4522-4589`）：逻辑与 ctor 同款，逐 8 B `sub_62045D60`（拷贝构造）+ 释放旧块 + 修 begin/cur/cap。
9. 成功收尾 `asm:4591-4600`：`or ecx,1; mov [esi],ecx; LeaveCriticalSection; xor eax,eax` → **返回 0**。

---

### `0x62043690` — `CDSEngine_PumpThread`（音频线程主循环，非标号名 `sub_62043690`）

- **大小**: 348 B（`62043690..620437EC`）
- **摘要**: 音频工作线程体（线程入口 `StartAddress`/`0x62043680` 12 B 跳板，`this` 走 `ecx`）。`WaitForMultipleObjects(2, {timerEvent, wakeEvent}, FALSE, 3000)`；定时到（0）或超时（0x102）→ 进临界区取 `CTimeCounter` 当前时间 → 对每个活动 wave 调 `0x62042C90(wave, t)`（**泵 + 音量曲线**）→ 移除 `flags & 0x100000` 的已结束 wave 并前移压实 → 出临界区 → 循环。唤醒事件（1）→ 线程退出返回 0。
- **证据**: `[ASM-VERIFIED]`（`asm:4637-4805` + 线程创建点 `asm:4506-4514` + 入口 `asm:4621-4629`）
- **调用者**: 只有 `StartAddress`（`asm:4627` `call sub_62043690`）；`StartAddress` 由 `0x62043340` `_beginthreadex` 作为 `lpStartAddress` 传入（`asm:4511` `push offset StartAddress`，`asm:4622` 的 DATA XREF 也是 `sub_62043340+256↑o`）。
- **置信度**: high

#### 关键证据

1. **两个等待句柄**（`asm:4661-4667`）：`Handles[0] = CMMTimer::GetEventHandle(&timer@+0x58, [edi+0x1C])`、`Handles[1] = [edi+0x18]`（wake 事件）。
2. **等待与分派**（`asm:4671-4682`）：
   ```
   WaitForMultipleObjects(2, Handles, FALSE, 0xBB8)
   sub eax,0    ; ==0 → 定时器
   dec eax      ; ==1 → 退出
   sub eax,101h ; ==0x102 → WAIT_TIMEOUT(3000ms) 也继续泵
   jnz loop
   ```
   → **定时器到** 与 **3000 ms 超时** 两个路径都执行泵；只有 index 1 退出。**这是"宁可多泵也不卡死"的设计**。
3. **时间取自 `CTimeCounter` 的虚函数**（`asm:4689-4695`）：`mov ecx,[edi+0x50]; mov eax,[ecx]; call [eax+0x0C]; fstp [var_1C]` —— 返回 `double`（`fstp` 存 8 B），即 **`CTimeCounter::GetTime()` 类虚槽 +0x0C**。该 `double` 被直接当 `float` 参数传给 `0x62042C90`（`asm:4698` `mov ebx,[var_1C]` 取低 32 位 → 精度被截成 float）。**可能是原版的一个精度损失 bug，值得主程记录。**
4. **逐 wave 泵**（`asm:4696-4707`）：`begin=[edi+0x44]`、`end=[edi+0x48]`，stride 8，`mov ecx,[esi+4]`（wave 指针）→ `push ebx(t); call 0x62042C90`。
   `0x62042C90`（`asm:3480-3505`）= `ret = 0x62042D70(wave); if ((flags&0x30) && (flags&0x7F000000)) 0x62042CC0(wave, t); return ret;` → **泵完再跑音量/淡出曲线**。
5. **回收已结束 wave**（`asm:4710-4791`）：
   - 找第一个 `[wave] & 0x100000` 非 0 的槽（`asm:4715-4722`）；**`0x100000` = 播放结束标志**。
   - 命中则 `sub_620437F0(wave, 1)`（`asm:4730`；`0x620437F0` = `sub_620418A0`(wave 析构) + 若 `a2&1` 再 `sub_62046130`(free)，`pseudo:2249-2256`）。
   - 之后继续扫描，**凡是带 `0x100000` 的一律 `sub_62045EB0` 释放**（`asm:4740-4747`），否则 `[ebp]=[esi]; [ebp+4]=[esi+4]` 原地前移（`asm:4750-4755`）→ 这是 **remove_if + erase 的手写压实**。
   - 尾部把剩余元素再 memmove 到 `[edi+0x48]`（`asm:4766-4788`）→ 更新 cur。
   - 注意 `esi`（写入游标）在循环中被复用为扫描指针，容易读错；已被 `sub_62045EB0` 释放的那次也把 `esi` 前移，逻辑上等价于 `erase` 后不跳。
6. **`0x620437F0` 是删除器**：`char* sub_620437F0(char* this, char a2) { sub_620418A0(this); if (a2 & 1) sub_62046130(this); return this; }`（`pseudo:2249-2256`，`asm:4812` 起）→ **`a2&1` 才是 free 位**。

- **存疑/未深挖**: 为什么「第一个」结束的 wave 用 `0x620437F0(1)` 而后续用 `sub_62045EB0` —— 两者都释放，差别只在 `sub_62045EB0` 可能只是 `operator delete` 包装。**未深挖**（不影响行为等价性）。

## 批次小结

- 已确认 4 / 存疑 0
- **本批是纯业务吗**: **是，纯业务**。4 个函数全部是 `CDS`/`CMusic` 自研的 DirectSound 封装层，无一是库代码：
  - `0x62042F90`/`0x62043110` 有 `InstallIPFProc`/`UnInstallIPFProc`（IksBase 导出）与 `CTimeCounter`/`CMMTimer` 构造析构，
  - `0x62043340` 有 `DirectSoundCreate8` + `_beginthreadex` + 3 个 `0x510A10xx` 私有错误码，
  - `0x62043690` 有 8 ms 定时器泵循环。
  - **未发现漏剔的库代码**（本批无 STL、无 D3DX、无 CRT 桩）。
- 关键线索：
  - **设备对象 0x60 B 完整字段表**（见文首表格），全局单体在 `ArgList`（`asm:19481`）。
  - 泵节拍 = **`SetTimerEvent(8 ms)`**；线程等待超时 = **3000 ms**；线程退出用 `SetEvent` + `Wait 3000` + `CloseHandle`。
  - `flags&1` = 设备已初始化；`flags & 0x100000` = 单个 wave 播放结束。
  - primary buffer 固定为 **PCM / 单声道 / 16-bit / 采样率 = `CDS::Init` 的 a3**；`SetCooperativeLevel(hwnd, DSSCL_PRIORITY)`。
  - `CDS+4` 存的是 `0x510A100x` 错误码，**不是句柄**——移植时别把它当资源。
- 需要主程跟进：
  1. **`0x62044640` = `CDS_SetVolumeByMode` 本批未覆盖。** 本次 `pick_batch --module IksSnd --n 2` 给的两批（`8a8b8a9a3348` 1 个 + `6f3a85ef58f1` 4 个 = 5 个）全部落在 `0x62042D70..0x620437EC` 的设备/泵区，**一个都没进 `0x62044xxx` 音量区**。Bug #6 的 `-4700/0/1` 三模式、默认 700/179/658、`omega=π*500/duration` 需另开批次取 `0x62044640`、`0x62042A00`、`0x62044480`、`0x62042CC0`。
  2. `CTimeCounter::GetTime()` 的 `double` 被截成 `float` 再传入 `0x62042C90`（`asm:4695-4698`）——若 Rust 侧用 f64 计算音量曲线，可能与原版有细微相位差。
  3. 8 ms 定时器 + 3000 ms 超时双路径泵，Rust 侧若用单一路径（如仅按缓冲回调）会改变 wave 状态机的推进节奏。
