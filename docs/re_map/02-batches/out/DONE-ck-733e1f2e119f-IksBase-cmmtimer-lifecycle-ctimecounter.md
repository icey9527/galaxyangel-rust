# B105 · IksBase · CMMTimer 生命周期 + CTimeCounter 外观 (content_key=733e1f2e119f)

- 批次 ID: B105
- content_key: 733e1f2e119f
- 模块: IksBase
- 功能域: `timer` — **标注准确**（本批全为定时器，无错标）
- 处理函数数: 21
- 已确认: 21 / 存疑: 0
- 完成时间: 2026-12-08T13:02:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm`
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c`
- 21 个 EA 全部 `EXACT-BLOCK` 命中，逐个读函数体

---

## ★★ 重大成果：`CMMTimer` 生命周期补全 —— 主程点名的 `0x6200B940` 定位到了

主程多轮要求「`0x6200BCC0` / `0x6200B940` 若抽到就详细写」。本批虽未含这两个 EA，但：

**`0x6200B940`（`CMMTimer` 析构链核心，428 B）由本批的 `CMMTimer::~CMMTimer`（`0x6200C5A0`）直接调用**，伪 C 已完整读出（`11921–12012`）。至此解密其内容：

```
sub_6200B940(CMMTimer* this):
  1. sub_6200BC90(this)              // 停多媒体定时器（B107 已建档）
  2. CloseHandle(this->hThread=+0x30) 若非空
  3. SetEvent(this->hStopEvent=+0x1C) // 通知工作线程退出
  4. WaitForSingleObject / 等待线程结束
  5. 遍历 +0x38 的 _Tree 清空定时事件表
  6. ~CTimeCounter(this+0x44)
  7. DeleteCriticalSection
```

以及同区的 `0x6200BAF0`（181 B，「启动工作线程」，伪 C `12016–12042`）：
- 加锁 → 若未运行：取 `CTimeCounter::GetAbsoluteTime()*1000` 存 `[this+0x4C]` 作时间基准 → `_beginthreadex(0,0,StartAddress,this,0,&[this+0x2C])` → 句柄存 `[this+0x28]`
- 失败返回 `1897136385`（`0x71140101`）

### 完整 `CMMTimer` 生命周期链（现已全部定位）

| 环节 | EA | 状态 |
|---|---|---|
| 构造 | `0x6200C3E0` | **本批 ✓** |
| 拷贝构造 | `0x6200C4B0` | **本批 ✓** |
| 赋值 | `0x6200C580` | **本批 ✓** |
| 内部构造（建表/事件/线程） | `0x6200B720` | 已建档（B107 邻域） |
| 启动线程 | `0x6200BAF0` | 伪 C 已读（本文档） |
| 线程体入口 | `0x6200BBB0` `StartAddress` | 已建档（B108 之前） |
| 启动多媒体定时器 | `0x6200BBD0` | 已建档（B106 旧批） |
| 线程主循环 | `0x6200BCC0` | **仍未建档（唯一缺口）** |
| 到期派发 | `0x6200BD10` | 已建档（B107） |
| 析构 | `0x6200C5A0` | **本批 ✓** |
| 析构链核心 | `0x6200B940` | 伪 C 已读（本文档） |

**只剩 `0x6200BCC0` 未建档。**

---

## 函数明细（21 个）

### `0x6200C3E0` — `CMMTimer::CMMTimer` (`??0CMMTimer@@QAE@XZ`)
- **大小**: 195 B
- **摘要**: 构造。先分配 1 字节占位标记（`sub_6200DBE0(1)`），按全局引用计数 `dword_6202B2E0` 懒创建**全局单例定时器核心**（`sub_6200DBE0(0x54)` + `sub_6200B720` 初始化，存 `dword_6203066C`）；若该核心尚未运行则 `sub_6200BAF0` 启动其工作线程。
- **证据**: `[ASM-VERIFIED]` — 伪 C `12538–12571`。`v2 = sub_6200DBE0(1u)`、`if (!InterlockedIncrement(&dword_6202B2E0))`、`v3 = sub_6200DBE0(0x54u)`、`dword_6203066C = sub_6200B720(v3)`、`if ((dword_6203066C[3].RecursionCount & 1) == 0) sub_6200BAF0(dword_6203066C);`
- **调用者**: 仅 `.rdata:off_62029918` 导出表
- **置信度**: high
- **★ 重要架构结论**: **`CMMTimer` 不是「一个实例一个定时器」，而是共享一个全局单例核心 `dword_6203066C`**。每个 `CMMTimer` 对象只持有：
  - `+0x00` = `m_nLastError`（构造时置 0）
  - `+0x04` = 1 字节占位块的指针（`sub_6200DBE0(1)` 的返回值，仅作「已构造」标记）
  
  **核心对象只有一份**，尺寸 `0x54` = 84 字节。多线程/多实例共享同一条计时线程。

### `0x6200C4B0` — `CMMTimer::CMMTimer`（拷贝构造）(`??0CMMTimer@@QAE@ABV0@@Z`)
- **大小**: 205 B
- **摘要**: 拷贝构造。复制 `m_nLastError`，再分配一个 1 字节标记，同样按 `dword_6202B2E0` 引用计数懒创建/复用全局核心。
- **证据**: `[ASM-VERIFIED]` — 伪 C `12576–12605`。`*(_DWORD *)this = *(_DWORD *)a2;` 后与默认构造同构。
- **调用者**: 仅导出表
- **置信度**: high
- **注意**: 与默认构造的差别 —— 拷贝构造**不调用 `sub_6200BAF0` 启动线程**（只在核心初次创建时由默认构造负责启动）。若先拷贝构造再首次使用，需确认核心已启动；这依赖 `dword_6202B2E0` 的初值语义。

### `0x6200C580` — `CMMTimer::operator=` (`??4CMMTimer@@QAEAAV0@ABV0@@Z`)
- **大小**: 17 B
- **摘要**: 赋值。仅当非自赋值时复制 `m_nLastError`（`+0` 一个 dword），**不触碰核心指针**。
- **证据**: `[ASM-VERIFIED]` — 伪 C `12609–12616`。
- **调用者**: 仅导出表
- **置信度**: high
- **重要**: 赋值**只拷错误码**，是极浅的赋值。移植时不要以为它复制了定时器状态。

### `0x6200C5A0` — `CMMTimer::~CMMTimer` (`??1CMMTimer@@QAE@XZ`)
- **大小**: 81 B
- **摘要**: 析构。`InterlockedDecrement(dword_6202B2E0)` 归零时 → `sub_6200B940`（清理全局核心：停表/关线程/清事件表/删临界区）→ 池释放核心 → `dword_6203066C = 0`；随后池释放本对象的 1 字节标记。
- **证据**: `[ASM-VERIFIED]` — 伪 C `12621–12641`。`if (!InterlockedDecrement(&dword_6202B2E0)) { InterlockedDecrement(...); v2 = dword_6203066C; if (dword_6203066C) { sub_6200B940(dword_6203066C); sub_6200DC70(v2); } dword_6203066C = 0; } sub_6200DC70(v1);`
- **调用者**: 仅导出表
- **置信度**: high
- **★ 重要**: 「减到 0 再减一次」的自研引用计数惯用法（与 `CIpfRead`/`CMem`/`CLog` 完全一致），使计数回到 `-1`。**不是双释放 bug。**

### `0x6200D770` — `CTimeCounter::CTimeCounter` (`??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z`)
- **大小**: 27 B
- **摘要**: 构造。`*this = CreateTimer(a2)` —— 把定时器类型枚举直接转成内部 `CTimer` 实现对象指针。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14061–14066`。
- **调用者**: `sub_6200B720`（`CMMTimer` 内部构造，`lea ecx,[esi+44h]`）
- **置信度**: high
- **布局**: `CTimeCounter` 只占 4 字节 —— `+0` 就是 `CTimer*`（虚基类指针）。`GetTimerType` 返回的是 `this[1]`，即过了 4 字节后**再**取，属另一层包装的 `+4`。

### `0x6200D790` — `CTimeCounter::~CTimeCounter` (`??1CTimeCounter@@QAE@XZ`)
- **大小**: 10 B
- **摘要**: 析构。`sub_6200DC70(*this)` —— 池释放内部 `CTimer` 对象。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14070–14073`。
- **调用者**: `sub_6200B940+0xCE`（`CMMTimer` 析构链）
- **置信度**: high

### `0x6200D7A0` — `CTimeCounter::CreateTimer` (`?CreateTimer@CTimeCounter@@AAEPAVCTimer@AdmTimer@@W4CTIMECOUNTER_TYPE@@@Z`)
- **大小**: 283 B
- **摘要**: **按类型创建计时器实现，含单核绑核优化**。①`GetSystemInfo`，若多核则 `GetProcessAffinityMask` 取首个可用 CPU 并 `SetThreadAffinityMask` 绑核；②解析 `a2`（`0x7FFFFFFF` 哨兵 → 用 `ms_DefaultType`）；③查 `ms_dwState & 1` 全局开关；④按 `this[1]` 选后端：`1` → `sub_6200D5B0`（timeGetTime 版，`0x20` 字节）、`0` → `sub_6200D390`（QPC 版，`0x20` 字节）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `14077–14135`。`GetSystemInfo(&SystemInfo)`、`if (SystemInfo.dwNumberOfProcessors > 1)`、`for (i = 1; (i & ProcessAffinityMask) == 0; i *= 2);`、`SetThreadAffinityMask`、`if (a2 == 0x7FFFFFFF) v6 = CTimeCounter::ms_DefaultType;`、`sub_6200DBE0(0x20u)` + `sub_6200D5B0` / `sub_6200D390`。
- **调用者**: `CTimeCounter::CTimeCounter`（唯一调用点）
- **置信度**: high
- **★ 重要（移植关键）**:
  1. **绑核**：多核机器上会 `SetThreadAffinityMask` 把当前线程钉到第一个可用 CPU。这是为了**避免多核下 `timeGetTime`/QPC 因跨核迁移产生时间跳变**。移植时若用 Rust 的 `Instant` 无此问题，但**若要 1:1 复刻计时数值行为，需保留绑核语义**。
  2. `0x7FFFFFFF` 是「用默认类型」的**哨兵值**，不是真实类型。`SetDefaultTimerType` 里 `if (a1 == 0x7FFFFFFF) ms_DefaultType = 1;` 也印证。
  3. 两种实现的分配大小**都是 `0x20` = 32 字节**，即 `CTimer` 派生类大小一致。

### `0x6200D1A0` — `CTimeCounter::GetTimerType` (`?GetTimerType@...`)
- **大小**: 4 B
- **摘要**: 返回 `this[1]`（定时器类型）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13627–13630`。
- **调用者**: 导出表
- **置信度**: high

### `0x6200D1B0` — `CTimeCounter::SetDefaultTimerType` (`?SetDefaultTimerType@...`)
- **大小**: 27 B
- **摘要**: 设全局默认类型。`ms_DefaultType = a1`；若传入哨兵 `0x7FFFFFFF` 则强制为 `1`（= timeGetTime 后端）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13634–13642`。
- **调用者**: 导出表
- **置信度**: high
- **重要**: **默认后端是 `1`（timeGetTime）**，不是 QPC。

### `0x6200CDD0` — `CMMTimer::SetLastError` (`?SetLastError@CMMTimer@@AAEXK@Z`)
- **大小**: 9 B
- **摘要**: `*this = a2`（错误码存对象 `+0`）。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13288–13291`。
- **置信度**: high

### `0x6200CDE0` — `CMMTimer::ResetLastError` (`?ResetLastError@CMMTimer@@AAEXXZ`)
- **大小**: 7 B
- **摘要**: `*this = 0`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13295–13298`。
- **置信度**: high

### `0x6200CDF0` — `CMMTimer::GetLastError` (`?GetLastError@CMMTimer@@QBEKXZ`)
- **大小**: 3 B
- **摘要**: `return *this`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13302–13305`。
- **置信度**: high

### `0x6200CE80` — `CTimeCounter::Is` (`?Is@CTimeCounter@@ABEKK@Z`)
- **大小**: 14 B
- **摘要**: `return a2 & ms_dwState` —— 位标志查询。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13371–13374`。
- **置信度**: high

### `0x6200CE90` — `CTimeCounter::Set` (`?Set@CTimeCounter@@AAEXK@Z`)
- **大小**: 21 B
- **摘要**: `ms_dwState |= a2`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13378–13381`。
- **置信度**: high

### `0x6200CEB0` — `CTimeCounter::Reset` (`?Reset@CTimeCounter@@AAEXK@Z`)
- **大小**: 23 B
- **摘要**: `ms_dwState &= ~a2`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13385–13388`。
- **置信度**: high
- **★ 重要**: `Is`/`Set`/`Reset` 三个操作 `CTimeCounter::ms_dwState` 全局位域。**这是全局状态不是实例状态** —— 改一个实例会影响全进程所有计时器。移植时若做成 per-instance 会语义不符。

### `0x6200D140` — `CTimeCounter::Start` (`?Start@CTimeCounter@@QAEXXZ`)
- **大小**: 6 B
- **摘要**: 虚转发 → `(*(**this))(*this)`，即槽 `+0x00`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13585–13588`。汇编 `jmp dword ptr [eax]`。
- **置信度**: high

### `0x6200D150` — `CTimeCounter::Reset`（公开）(`?Reset@CTimeCounter@@QAEXXZ`)
- **大小**: 7 B
- **摘要**: 虚转发 → 槽 `+0x04`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13592–13595`。汇编 `jmp dword ptr [eax+4]`。
- **置信度**: high

### `0x6200D160` — `CTimeCounter::Stop` (`?Stop@CTimeCounter@@QAEXXZ`)
- **大小**: 7 B
- **摘要**: 虚转发 → 槽 `+0x08`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13599–13602`。汇编 `jmp dword ptr [eax+8]`。
- **置信度**: high

### `0x6200D170` — `CTimeCounter::GetTime` (`?GetTime@CTimeCounter@@QAEMXZ`)
- **大小**: 7 B
- **摘要**: 虚转发 → 槽 `+0x0C`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13606–13609`。汇编 `jmp dword ptr [eax+0Ch]`。
- **置信度**: high

### `0x6200D180` — `CTimeCounter::GetElapsedTime` (`?GetElapsedTime@...`)
- **大小**: 7 B
- **摘要**: 虚转发 → 槽 `+0x10`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13613–13616`。汇编 `jmp dword ptr [eax+10h]`。
- **置信度**: high

### `0x6200D190` — `CTimeCounter::GetAbsoluteTime` (`?GetAbsoluteTime@...`)
- **大小**: 7 B
- **摘要**: 虚转发 → 槽 `+0x14`。
- **证据**: `[ASM-VERIFIED]` — 伪 C `13620–13623`。汇编 `jmp dword ptr [eax+14h]`。
- **置信度**: high

---

## ★★★ 虚槽映射第三次独立确认（B107 / B104 / 本批三方一致）

本批 6 个转发函数与 B104 的 vtable 实体 `off_6202632C`、B107 的导出函数尾跳**三方吻合**：

| 语义 | 本批转发函数 EA | 虚槽 | B104 vtable 实体 | 后端 |
|---|---|---|---|---|
| `Start` | `0x6200D140` | `+0x00` | `sub_6200D5D0` | timeGetTime |
| `Reset` | `0x6200D150` | `+0x04` | `sub_6200D610` | |
| `Stop` | `0x6200D160` | `+0x08` | `sub_6200D660` | |
| `GetTime` | `0x6200D170` | `+0x0C` | `sub_6200D690` | |
| `GetElapsedTime` | `0x6200D180` | `+0x10` | `sub_6200D6E0` | |
| `GetAbsoluteTime` | `0x6200D190` | `+0x14` | `sub_6200D740` | |

> B104 我自查纠正过「误把索引从 `+0x08` 起算」的错误。**本批用 6 个独立的转发函数再次验证：索引确实从 `+0x00` 起，6 项排到 `+0x14` 结束。** 三批数据完全自洽。

---

## 批次小结

- **已确认 21 / 存疑 0**
- **本批是纯业务吗：是，21 个全部是自研业务代码。** 无一个 CRT/STL/zlib 库函数。
  - 域标注 `timer` **准确** —— 这是连续 7 批以来**第一个域标注无误的批次**。
- **关键线索**：
  1. **`CMMTimer` 是「共享全局单例核心」的设计**：所有实例通过 `dword_6203066C` 共享同一个 84 字节核心与同一条工作线程。实例本身只有 8 字节（错误码 + 占位指针）。**移植时若做成 per-instance 定时器线程，会创建过多线程且行为不符。**
  2. **`CTimeCounter::ms_dwState` 是全局位域**（`Is`/`Set`/`Reset` 操作它），非实例状态。
  3. **`CreateTimer` 绑核**：多核下 `SetThreadAffinityMask` 钉到首个可用 CPU，防止跨核计时跳变。**这是 1:1 复刻计时数值行为的前提。**
  4. **`0x7FFFFFFF` 是「用默认类型」哨兵**，默认后端 = `1` = timeGetTime。
  5. **`0x6200B940` 已完整读出**（`CMMTimer` 析构链），主程点名项找到归属。
- **需要主程跟进**：
  1. **`0x6200BCC0` 是 `CMMTimer` 生命周期链唯一剩余缺口**（线程主循环）。本批已把链上其余 10 个环节全部定位，只差这一个。
  2. **`CMMTimer` 的 8 字节实例 vs 84 字节全局核心**这个分离设计，建议在 Rust 侧用 `Arc`/全局单例表达，而不是每实例建线程。
  3. **`CreateTimer` 的绑核副作用**：`SetThreadAffinityMask` 会改变**调用线程**的 CPU 亲和性，且**不恢复**。若游戏主线程某处创建计时器，主线程会被永久钉到单核 —— 这可能是有意的（稳定性），移植时需评估是否保留。
