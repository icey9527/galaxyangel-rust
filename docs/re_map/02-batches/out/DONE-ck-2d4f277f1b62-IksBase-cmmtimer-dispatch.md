# B107 · IksBase · 定时器事件派发扫描 (content_key=2d4f277f1b62)

- 批次 ID: B107
- content_key: 2d4f277f1b62
- 模块: IksBase
- 功能域: 队列标注 `input`；**实测为 timer（CMMTimer 定时事件派发）**，域标注有误，见小结
- 处理函数数: 1
- 已确认: 1 / 存疑: 0
- 完成时间: 2026-12-08T11:02:00+09:00
- 执行者: wa7

## 取证方式

- 汇编：`D:\ga_remake\reverse\ida_asm\IksBase.dll.asm` `22420–22578`（`sub_6200BD10 proc near` … `endp`）
- 伪 C：`D:\ga_remake\reverse\ida_pseudo\IksBase.c` `12156–12238`
- 汇编与伪 C 逐指令对照，结论一致 → `[ASM-VERIFIED]`

---

## 函数明细

### `0x6200BD10` — `CMMTimer::SignalPendingEvents`（内部，无符号名 `sub_6200BD10`）
- **大小**: 317 B（本批最大，含 SEH）
- **摘要**: **定时器到期扫描与派发**。持 `this` 的临界区锁，取当前时间（毫秒），遍历内部「到期时间 → 定时器事件」有序表，把 `deadline <= now` 的条目逐个触发：有窗口句柄则 `PostMessageA`，否则有事件句柄则 `SetEvent`，两者皆无则只置一次性标志；触发后按一次性标志决定「删除该条」还是「deadline += 周期」重排，直到遇到第一个 `deadline > now` 的条目停止。
- **证据**: `[ASM-VERIFIED]`
  - `this` 加锁/解锁：`22443` `push ebx; call ds:__imp_EnterCriticalSection`，`22567` `push ebx; call ds:__imp_LeaveCriticalSection`，全程 SEH `__unwind { // SEH_6200BD10 ... }`
  - **取当前毫秒**：`22444` `mov ecx,[ebx+44h]`（`m_TimeCounter`，`CTimeCounter` 子对象，在 `sub_6200B720` 里由 `lea ecx,[esi+44h]` + `??0CTimeCounter@@QAE@W4CTIMECOUNTER_TYPE@@@Z` 构造）→ `22446-22447` `mov eax,[ecx]; call dword ptr [eax+14h]`。`CTimeCounter` 的虚表槽位已从同模块导出函数交叉确认：`+8 = Stop`、`+0Ch = GetTime`、`+10h = GetElapsedTime`、`**+14h = GetAbsoluteTime**`（`?GetAbsoluteTime@CTimeCounter@@QAEMXZ` 尾跳 `jmp dword ptr [eax+14h]`）。→ `22448` `fmul ds:flt_6202630C`（常量确认为 `flt_6202630C dd 1000.0`，`48183`）→ `22449` `call __ftol` → `22451` `mov [ebx+4Ch], ebp`（缓存的 now-ms）。
  - **有序表遍历**：`22452-22454` `mov eax,[ebx+38h] / mov edi,[eax] / cmp edi,eax` → `22456` `mov ecx, dword_62030668`（STL `_Tree` 的 `_Nil` 空哨兵，全局，初值 `dd 0` @ `52090`，运行时由 `sub_6200B720` 用 20 字节堆结点填成自环）→ 循环体 `22459…` 到 `22562` `cmp edi,[ebx+38h] / jnz loc_6200BD6C`。树遍历形态 `[edi]`=left / `[edi+8]`=right / `[edi+4]`=parent、`[edi+0Ch]`=mapped value 指针，是 VC6 `std::_Tree` 的 `increment` 展开（无符号名，FLIRT 未命中），与 `sub_6200C740`（insert）/ `sub_6200C980`（erase）/ `sub_6200CD80`（increment 辅助）三位一体。
  - **到期判据**：`22460-22462` `mov esi,[edi+0Ch] / cmp [esi], ebp / ja loc_6200BDF8` —— 即 `value->deadline > now` 则**跳出触发、只做迭代器前进**（升序表 → 后面全部未到期）。
  - **三种派发方式**（在 `value` 结构上，偏移由本函数自身读指令确定，高置信）：
    - `22463-22465` `mov eax,[esi+0Ch] / test eax,eax / jz` → `+0x0C` = **hWnd**；`22466-22473` 取 `[esi+18h]`、`[esi+14h]`、`[esi+10h]` 入栈 → `call ds:__imp_PostMessageA`
    - `22478-22482` `mov eax,[esi+1Ch] / test eax,eax / jz` → `+0x1C` = **hEvent**；`call ds:__imp_SetEvent`
    - `22486-22487` 两者皆无 → `mov dword ptr [esi+8], 1`（强制一次性）
  - **一次性 / 周期分派**：`22491-22493` `mov eax,[esi+8] / test eax,eax / jz loc_6200BDE9`。`+0x08 == 0` → 周期：`22520-22523` `mov eax,[esi+4] / mov ecx,[esi] / add ecx,eax / mov [esi],ecx` 即 `deadline += period`（`+0x04`=周期）。`+0x08 != 0` → 一次性：`22494-22509` `mov esi,[edi+0Ch]` 取 value → `if ([esi+1Ch]) CloseHandle` → `call sub_6200DC70`（**自研池释放**，非 `free`）→ `lea ecx,[ebx+34h]` + `call sub_6200C980` 从树中 erase，`edi = 下一个迭代器`。
  - `retn` 无显式出口值（`void`），末尾 `mov ecx,[esp+20h+var_C]; mov large fs:0,ecx` 恢复 SEH 链。
- **调用者**: `sub_6200BCC0+0x37`（唯一调用点）。`sub_6200BCC0` 是定时器工作线程体：`Handles[0]=[this+0x18]`、`Handles[1]=[this+0x1C]`，`WaitForMultipleObjects(2, Handles, FALSE, 5000)`；返回 `WAIT_OBJECT_0`（`[+0x18]` 被 `timeSetEvent` 周期置位）→ **调 `sub_6200BD10` 做一轮扫描** → 继续等；返回 `WAIT_OBJECT_0+1`（`[+0x1C]` 停止事件）→ 退出线程；超时（5000ms）重新等待。
  - `[this+0x18]`/`[this+0x1C]` 两个 `CreateEventA` 句柄由 `sub_6200B720`（`CMMTimer` 构造）建立：`mov [esi+18h],eax` / `mov [esi+1Ch],eax`，对应 `_RTL_CRITICAL_SECTION[1].DebugInfo`(+0x18) 与 `[1].LockCount`(+0x1C)。
  - `[this+0x18]` 同时作为 `timeSetEvent(..., 0x11)` 的回调目标：`0x11 = TIME_PERIODIC(1) | TIME_CALLBACK_EVENT_SET(0x10)`，见 `0x6200BBD0`（本批 B106 已建档）。
- **置信度**: high（控制流、三种派发、周期重排、一次性删除、时间基准 1000.0 全部有指令级证据）

**`CMMTimer` 定时器事件节点（`value`）布局** —— 由本函数读指令 + `sub_6200BE50`（`SetTimerEvent`）写指令双向确认：

| 偏移 | 含义 | 双向证据 |
|---|---|---|
| `+0x00` | 到期时刻（`CTimeCounter::GetAbsoluteTime()*1000` 同一时间基准，ms） | BD10 读 `cmp [esi],ebp`；BE50 写 `ecx=[esi+4Ch]+ebp; mov [eax],ecx` |
| `+0x04` | 周期（ms） | BD10 读 `[esi+4]` 加回 deadline；BE50 写 `mov [edx+4],ebp` |
| `+0x08` | 一次性标志（≠0 → 触发后销毁；==0 → 周期重排） | BD10 读判分支并可在无目标时强置 1；BE50 写入参数值 |
| `+0x0C` | `HWND` 目标 | BD10 `PostMessageA` 首参 |
| `+0x10` | `UINT Msg` | BD10 `PostMessageA` 第 2 参 |
| `+0x14` | `WPARAM` | BD10 `PostMessageA` 第 3 参 |
| `+0x18` | `LPARAM` | BD10 `PostMessageA` 第 4 参 |
| `+0x1C` | `HANDLE hEvent`（无窗口时用事件通知） | BD10 `SetEvent` 实参 + 销毁时 `CloseHandle` |

---

## 批次小结

- **已确认 1 / 存疑 0**
- **本批是纯业务吗：是。** 该函数是 Ikusabu 自研 `CMMTimer` 的核心派发逻辑：
  - 外层 `timeSetEvent` + `CreateEventA` + 工作线程 + `WaitForMultipleObjects` 的组合是自研调度器（不是 Win32 `SetTimer`，也不是任何公开库）
  - 内存分配/释放走自研池 `sub_6200DBE0` / `sub_6200DC70`，**不是** CRT 堆
  - 时间基准是自研 `CTimeCounter`（`+0x44` 子对象）
  - **未发现 zlib 区间 `0x6200E280–0x620156E0` 或 STL map 区间 `0x6200A6B0–0x6200B6B0` 内的代码**；本函数只有 `_Tree` 遍历的**内联展开**，不是被 FLIRT 剔除的独立库函数
- **关键线索**：
  1. 到期表是 `std::map<到期 tick, 事件*>` 的 VC6 `_Tree`，哨兵/空结点是**全局共享**的 `dword_62030668`（`dd 0` @ `0x62030668`），与 STL map 区那些函数用的 `dword_62030660` **不是同一个**。两个哨兵在本模块并存，读代码时不要混。
  2. `0x62030668` 在 `0x6200B720`（`CMMTimer` 构造）里被初始化为一个 20 字节堆结点（`[+4]=0`、`[+0x10]=1`），属 `_Nil` 自环化。**移植时这张表必须先建哨兵再用**，否则 `sub_6200C740` 的插入会踩空。
  3. 时间单位链：`CTimeCounter::GetAbsoluteTime()`（秒，float）`× 1000.0` → `__ftol` → 毫秒整数，与 `SetTimerEvent` 里 `[this+0x4C] + delay` 完全同基准。**这条 1000.0 倍率是硬编码浮点常量 `flt_6202630C`，不是 `CLOCKS_PER_SEC`**，移植不要换成别的刻度。
  4. 派发优先级：hWnd（`PostMessageA`，异步入队）> hEvent（`SetEvent`）> 无目标（只置标志）。**`PostMessageA` 而非 `SendMessageA`**，即不阻塞定时器线程 —— 目标窗口的处理时机由消息泵决定，不能据此推断事件时序。
  5. 扫描是**提前退出**的：表按 deadline 升序，遇到第一条未到期即 `return`，所以单次扫描是 `O(k + log n)`，k=到期条数。**不要在移植里改成全表扫描**，否则每秒 60 次派发会退化成 `O(n)`。
  6. 一次性条目删除路径里先 `CloseHandle(hEvent)` 再池释放、再 `erase`，顺序不能换（`sub_6200C980` 的 erase 会解引用结点）。
- **需要主程跟进**：
  1. **域标注错误**：queue 里 B107 标 `input`，实测是 timer 派发，与输入无关。建议改 `timer`（同 B106 的 `scene` 也是错标，见 `DONE-B106-IksBase-ipfread-clog-cmmtimer.md`）。
  2. `sub_6200BD10` 的 `__thiscall` 形参被 IDA 识别成 `LPCRITICAL_SECTION`（因为首个动作是 `EnterCriticalSection(this)`），实际 `this` 是 `CMMTimer*`，**`+0x00` 处即为 `_RTL_CRITICAL_SECTION`** —— 即本类的临界区被放在对象首地址，不存在独立 `CRITICAL_SECTION*` 成员。移植时不要把锁对象当外部句柄。
  3. 本函数依赖的 `CTimeCounter` 虚表槽 `+0x14 = GetAbsoluteTime` 是**跨类契约**，已在 `?GetAbsoluteTime@CTimeCounter@@QAEMXZ` 的尾跳里确认；主程做 `CTimeCounter` 建档时应把这套槽位（`+8/+0xC/+0x10/+0x14`）一并钉死，否则定时器整链会算错时间。
  4. `0x6200BCC0`（工作线程循环，含 `WaitForMultipleObjects` 的 5000ms 超时语义）与 `0x6200B940`（`CMMTimer` 析构链）不在本批 EA 内，建议指派到同域批次，否则 `CMMTimer` 建档不完整。
