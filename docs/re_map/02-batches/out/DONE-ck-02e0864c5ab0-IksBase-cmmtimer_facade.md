# ck-02e0864c5ab0 · IksBase · CMMTimer 公开接口（6 个函数）(content_key=02e0864c5ab0)

- 批次 ID: B104（会漂移）
- content_key: **02e0864c5ab0**
- 模块: IksBase
- 功能域: **timer**
- 处理函数数: **6**
- 已确认: 6 / 存疑: 0
- 完成时间: 2026-12-08T16:20:00+09:00
- 执行者: wa8

---

## ⚠️ 先说一个「伪 C 会骗人」的坑 —— 本批最重要的方法论发现

这 6 个函数的伪 C **全部长这样**：

```c
int __thiscall CMMTimer::SetTimerEvent(CMMTimer *this, unsigned int a2, int a3) {
    *(_DWORD *)this = sub_6200BF80(dword_6203066C, &a3, a2, a3);   // ← 把返回值写进 *this ？！
    return a3;
}
```

看起来像「**把函数返回值写到 `this[0]`，然后返回 `a3`**」—— 极不合理。我核了汇编（`IksBase.dll.asm:23563-23582`）：

```asm
mov     eax, [esp+arg_4]        ; eax = a3
push    esi
mov     esi, ecx                ; esi = this
push    eax                     ; 压 a3
mov     ecx, [esp+8+arg_0]      ; ecx = a2  ★ ecx 被改写！
lea     edx, [esp+8+arg_4]
push    ecx                     ; 压 a2
mov     ecx, dword_6203066C     ; ★ ecx = 全局管理器
push    edx
call    sub_6200BF80
mov     [esi], eax              ; ★ 真的写 [this]
mov     eax, [esp+4+arg_4]      ; ★ 真的返回 a3
retn    8
```

### 结论：伪 C 是**对的**，但语义不是「返回值→this」

**真相**：这些是 **`CMMTimer` 的「包装器 / 门面(facade)」函数**，模式是：

```
输入：a2 = 模块标识（真实参数）、a3 = 事件 ID（真实参数）
过程：把真参数转交给全局对象 dword_6203066C 的对应方法 sub_xxxxx
输出：this[0] = 该方法的返回值（★ 写在对象首字段，不是返回）
返回：a3（★ 原样返回事件 ID 参数，符合 CMMTimer API 约定）
```

**★ 为什么这样设计**：`CMMTimer` 的**真实状态全在全局单例 `dword_6203066C`** 里（一个多媒体定时器管理器）。`CMMTimer` 实例只是**持有「最近一次操作返回的句柄/结果」的轻量壳**（`*this` = 最近句柄）。

**★ 移植要点（Rust）**：
- **`CMMTimer` 实例 = `struct CMMTimer { last_handle: usize }`（4 字节）**，不是定时器本体。
- **定时器本体是全局单例**（对应 `dword_6203066C`）→ Rust 侧 `static` 或 `OnceLock<TimerManager>`。
- **`SetTimerEvent` / `ResetEventTime` / `DeleteTimerEvent` / `ForceSignalEvent` / `GetEventHandle` 都返回同一个 `a3`（事件 ID 参数）**，唯一差别是副作用（`*this` 被写、模拟器状态被改）。
- **`GetEventHandle` 是唯一 `return a2`（第二个参数）的**，其余 `return a3`。

---

## 函数明细（全部 `[ASM-VERIFIED]`）

### `0x6200C600` — `CMMTimer::SetTimerEvent`（完整签名，59 B）

```c
int __thiscall CMMTimer::SetTimerEvent(CMMTimer *this, HWND a2, unsigned int a3,
                                       unsigned int a4, int a5, unsigned int a6, int a7)
{ *this = sub_6200BE50(dword_6203066C, &a7, a2, a3, a4, a5, a6, a7);  return a7; }
```
- **★ 8 参数版本**（含 `HWND`），转交 `sub_6200BE50`。
- 参数序列：`(hwnd, u1, u2, i1, u3, i2)` + 返回 `a7`。
- **置信度**: high

### `0x6200C640` — `CMMTimer::SetTimerEvent`（简化版，39 B）★★ 最常用

```c
int __thiscall CMMTimer::SetTimerEvent(CMMTimer *this, unsigned int a2, int a3)
{ *this = sub_6200BF80(dword_6203066C, &a3, a2, a3);  return a3; }
```
- **★ 2 参数版本**：`(周期毫秒, 一次性标志)`，转交 `sub_6200BF80`。
- ★★ **这就是 ck-fbae758dc778 批（EXE timer）里反复调用的那个 `SetTimerEvent(timer, 0x14u, 1)`** —— `0x14` = 20 ms、`1` = 一次性。
- **符号名**：`?SetTimerEvent@CMMTimer@@QAEPAXKH@Z`（`asm:23556` `; Exported entry 92`）
- **置信度**: high

### `0x6200C670` — `CMMTimer::ResetEventTime`（51 B）

```c
int __thiscall CMMTimer::ResetEventTime(CMMTimer *this, void *a2, unsigned int a3) {
    v4 = sub_6200C090(dword_6203066C, a2, a3);
    if (v4) { *this = v4; return 0; }     // ★ 成功 → 返回 0
    else    { *this = 0;  return 1; }     // ★ 失败 → 返回 1
}
```
- ★ **返回值是「错误码」而非句柄**：`0` = 成功、`1` = 失败（`TRUE` 表示失败，**反直觉**）。
- **符号名**：`?ResetEventTime@CMMTimer@@QAEHPAXK@Z`
- **置信度**: high

### `0x6200C6B0` — `CMMTimer::DeleteTimerEvent`（46 B）

```c
int __thiscall CMMTimer::DeleteTimerEvent(CMMTimer *this, void *a2) {
    v3 = sub_6200C160(dword_6203066C, a2);
    if (v3) { *this = v3; return 0; }
    else    { *this = 0;  return 1; }
}
```
- ★ **与 `ResetEventTime` 完全同构**：`0`=成功、`1`=失败。
- **★ 这是 ck-fbae758dc778 批（EXE timer）里 6 个函数全部调用的 `DeleteTimerEvent(timer, handle)`**。
- **符号名**：`?DeleteTimerEvent@CMMTimer@@QAEHPAX@Z`
- **置信度**: high

### `0x6200C6E0` — `CMMTimer::ForceSignalEvent`（25 B）

```c
void __thiscall CMMTimer::ForceSignalEvent(CMMTimer *this, void *a2)
{ *this = sub_6200C240(dword_6203066C, a2); }
```
- ★★ **唯一的 `void` 返回值** —— 不返回状态，只写 `*this`。
- **★ 语义：强制触发一个定时器事件**（立即 `SetEvent`，不等定时到期）。这是**测试/调试或立即回调**用的后门。
- **符号名**：`?ForceSignalEvent@CMMTimer@@QAEXPAX@Z`
- **置信度**: high

### `0x6200C700` — `CMMTimer::GetEventHandle`（34 B）

```c
void *__thiscall CMMTimer::GetEventHandle(CMMTimer *this, void *a2)
{ *this = sub_6200C310(dword_6203066C, &a2, a2);  return a2; }
```
- ★★ **唯一 `return a2` 的**（其余 `return a3`）。
- **★ 语义：把事件 ID（`a2`）翻译成 Win32 事件句柄（`HANDLE`）**，句柄通过**第二个参数指针**写回，同时返回它。
- **★ 这正是 ck-fbae758dc778 批里 `WaitForSingleObject(GetEventHandle(timer, evtId), 0)` 的来源** —— 拿到 `HANDLE` 后用 `WaitForSingleObject(handle, 0)` 非阻塞查询。
- **符号名**：`?GetEventHandle@CMMTimer@@QAEPAXPAX@Z`
- **置信度**: high

---

## ★ 补全 `CMMTimer` 的公开 API 全貌

结合本批 6 个 + 之前批次观察到的调用点，`CMMTimer` 的完整接口：

| 方法 | 参数 | 返回 | 语义 |
|---|---|---|---|
| `SetTimerEvent` | `(u32 ms, int oneshot)` | `evtId`(=a3) | 创建定时事件 |
| `SetTimerEvent`(全参) | `(HWND, u3, i1, u3, i2)` | `a7` | 带窗口的完整版 |
| `ResetEventTime` | `(void* evt, u32 ms)` | **`0`=成功/`1`=失败** | 改事件周期 |
| `DeleteTimerEvent` | `(void* evt)` | **`0`=成功/`1`=失败** | 删除事件 |
| `ForceSignalEvent` | `(void* evt)` | **`void`** | 强制立即触发 |
| `GetEventHandle` | `(void* evt)` | `HANDLE`(=a2) | 事件 ID → Win32 句柄 |

**★ 全局单例 `dword_6203066C`** 是所有真实状态的持有者 —— 内部分派到 `sub_6200BE50` / `sub_6200BF80` / `sub_6200C090` / `sub_6200C160` / `sub_6200C240` / `sub_6200C310` 六个实现函数。

**★ 这与 IksApp 的 `CD3DCursor`、IksSnd 的 `ArgList` 是同一个设计模式**：**公开类只持有 4 字节句柄，真实状态在全局单例里**。这在《银河天使》里是**反复出现的架构惯例**。

---

## 批次小结

- **已确认 6 / 存疑 0**，全部 `[ASM-VERIFIED]`（伪 C + 汇编双核）
- **本批是纯业务吗**：**是，纯业务（6/6）**。`CMMTimer` 是引擎自研类，**不是 CRT/EH**。
- **★★★ 关键发现（强烈建议进台账）**：
  1. **`CMMTimer` 实例只有 4 字节**（`*this` = 最近一次操作的句柄/结果），**真实状态全在全局单例 `dword_6203066C`**。公开方法都是**门面转发**。
  2. **★★ 伪 C 的 `*this = 返回值; return a3;` 是真实的，不是 IDA 错误** —— 但这个模式**极易被误读成「返回错误」**。我核了汇编确认（`asm:23578` `mov [esi], eax` + `asm:23579` `mov eax, [esp+4+arg_4]`）。
  3. **`ResetEventTime`/`DeleteTimerEvent` 返回 `0`=成功、`1`=失败**（`TRUE` 表示失败，**反直觉**，容易写反）。
  4. **`ForceSignalEvent` 是唯一的 `void`**，语义是「强制立即触发事件」（不等到期）。
  5. **`GetEventHandle` 是唯一 `return a2` 的**，把事件 ID 翻译成 Win32 `HANDLE`。
  6. **本批补全了 ck-fbae758dc778 批（EXE timer）的底层依赖** —— 那批 6 个函数的 `SetTimerEvent(timer, 0x14, 1)` / `DeleteTimerEvent` / `GetEventHandle` 全部源自本批。
  7. **设计模式与 `CD3DCursor`(IksApp)、`ArgList`(IksSnd) 一致** —— **「公开类 4 字节壳 + 全局单例真状态」是 Iks 引擎的架构惯例**。
- **需要主程跟进**：
  1. ★★ **`CMMTimer` 在 Rust 侧应实现为「`static` 定时器管理器 + 4 字节 `last_handle` 壳」**，不要做成 `CMMTimer` 自带状态。
  2. **`0`=成功/`1`=失败的返回约定**必须照抄（若 Rust 侧改用 `Result`，注意映射方向：`Ok` ← `0`）。
  3. **`dword_6203066C` 的六个实现函数**（`sub_6200BE50`/`BF80`/`C090`/`C160`/`C240`/`C310`）**不在本批 EA 内**，是 `CMMTimer` 的核心逻辑，**建议后续成批深挖** —— 它们是定时器线程模型的关键。
