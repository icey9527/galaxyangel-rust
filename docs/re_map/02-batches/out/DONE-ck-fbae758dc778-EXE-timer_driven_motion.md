# ck-fbae758dc778 · GA_chs · 定时器事件驱动的位移与状态推进 (content_key=fbae758dc778)

- 批次 ID: B071（会漂移，以 content_key 为准）
- content_key: **fbae758dc778**
- 模块: `GA_chs`（`GA_chs_window`，主 EXE）
- 功能域: **timer**
- 处理函数数: **6**
- 已确认: 6 / 存疑: 0
- 完成时间: 2026-12-08T15:15:00+09:00
- 执行者: wa8

---

## ★ 本批的统一模式：`CMMTimer` 一次性事件 → 检查 → 移动 → 重设

6 个函数结构完全一致，是本项目**动画/演出时序的底层驱动**：

```c
if (WaitForSingleObject(timerHandle, 0) != 0)   // ★ 超时=0 的非阻塞查询，事件未触发就直接返回
    return;
// ... 动作：移动 / 换特效 / 推进状态 ...
if (timerHandle) { CMMTimer::DeleteTimerEvent(timer, timerHandle); timerHandle = 0; }
newHandle = CMMTimer::SetTimerEvent(timer, <周期>, <一次性标志>);
```

**★ 关键：全部用 `WaitForSingleObject(handle, 0)` 做「事件是否已触发」的非阻塞轮询** —— 事件由 `CMMTimer` 在另一线程/多媒体定时器上 `SetEvent`。这与 IksSnd 的 **8 ms 音频泵**、IksApp 的 **`IntervalEvent` 固定步长累加器**构成**三层独立时序**。

---

## 函数明细

### `0x00416620` — `SignalAndWaitWorker`（59 B）★ 唯一的**阻塞等待**
```c
int __thiscall sub_416620(int this) {
    if (*(this + 48)) {
        SetEvent(*(HANDLE*)(this + 14724));                       // ★ 唤醒工作线程
        WaitForSingleObject(*(HANDLE*)(this + 14380), 0x3A98u);   // ★ 阻塞等待，超时 15000 ms
        ResetEvent(*(HANDLE*)(this + 14724));
    }
    return -1;
}
```
- ★★ **`0x3A98` = 15000 ms = 15 秒**（唯一一个非 0 超时）。
- **双事件握手**：`+14724`（发信号）→ 等 `+14380`（完成信号）→ `+14724` 复位。
- **返回固定 `-1`**。
- **`this+48` 是「工作线程存在」标志**。
- **置信度**: high（`[ASM-VERIFIED]`）

### `0x00425F10` — `TickTwoStageAnimation`（135 B）
```c
result = *(this + 61548);                  // 当前定时器事件句柄
if (result && !WaitForSingleObject(result, 0)) {
    v3 = *(this + 61540);                  // ★ 阶段号
    if (v3 == 33)      sub_425970(this);   // 阶段 33
    else if (v3 == 34) sub_425A70(this);   // 阶段 34
    if (*(this + 61544)) {                 // 清旧事件
        CMMTimer::DeleteTimerEvent(*(this + 40), *(this + 61544));
        *(this + 61544) = 0;  *(this + 61548) = 0;
    }
    v4 = CMMTimer::SetTimerEvent(*(this + 40), 0x14u, 1);   // ★ 周期 20 ms，一次性
    *(this + 61544) = v4;
    result = CMMTimer::GetEventHandle(*(this + 40), v4);
    *(this + 61548) = result;
}
```
- **★ 周期 `0x14` = 20 ms**（= 50 fps 的显示节拍）。
- **★ 阶段号 33 / 34** 是枚举值，可能对应「入场」/「出场」。
- **★ `*(this+40)` 是共享的 `CMMTimer*`**（所有函数都用它）。
- **置信度**: high

### `0x00426650` — `TickIfWindowActive`（108 B）★ 唯一带**焦点门控**
```c
if (*(BYTE*)(this + 61768)                       // ★ 总开关
 && *(this + 304) == 5 && *(this + 308) == 3     // ★ 状态机双条件：(5, 3)
 && *(this + 9700)) {                            // 事件句柄非空
    v2 = *(this + 4);
    v3 = v2 ? *(HWND*)(v2 + 272) : 0;
    if (GetActiveWindow() == v3 && !WaitForSingleObject(*(this + 9700), 0)) {  // ★ 窗口必须在前台
        sub_424F40(this, 0);
        sub_4266C0(this);
    }
}
```
- ★★ **`GetActiveWindow() == hwnd` 门控** —— **窗口非前台时整条动画链冻结**。这是原版的「失焦暂停」实现。
- **★ 状态机双条件 `(this+304) == 5 && (this+308) == 3`**。
- **`this+4` 是「上级对象」，其 `+272` 是 HWND**（`0x110`）。
- **置信度**: high

### `0x004294E0` — `RandomJitterMove`（228 B）★★ 随机抖动位移
```c
v2 = *(this + 61744);
if (!v2 || WaitForSingleObject(v2, 0)) return 0;
v3 = *(this + 61748);                        // ★ 振幅 X
v4 = rand() % v3;
v5 = v3;
v6 = *(this + 61752);                        // ★ 振幅 Y
*(this + 61756) = v4 - v5 / 2;               // ★ 偏移 X = rand()%A − A/2   → 范围 [−A/2, A/2)
v7 = rand() % v6 - v6 / 2;                   // ★ 偏移 Y
*(this + 61760) = v7;
v8 = *(this + 61564);
if (v8) CGMan::Move(*(this + 36), v8,
                    *(this + 61756) + *(this + 61552),   // ★ 基准位置 + 抖动
                    v7 + *(this + 61556), 1u);
// ★ 另外 3 个子对象同样抖动
v9 = 0; v10 = this + 61660;
do {
    v11 = *(this + 4*(v9 + 2*J + J) + 61684);   // ★ 3 元素数组，stride 8
    if (v11) CGMan::Move(*(this + 36), v11, *v10 + *(this + 61756), *(this + 61760) + v10[1], 1u);
    ++v9; v10 += 2;
} while (v9 < 3);
```
- ★★ **这是「画面震动/对象抖动」的标准实现**：
  ```
  offset = rand() % amplitude − amplitude/2      // 中心化到 [−A/2, A/2)
  final  = base + offset
  ```
  **`− A/2` 的居中处理是关键**（否则抖动只朝正方向偏）。
- **★ 1 个主对象 + 3 个子对象同步抖动**，子对象基准坐标在 `this+61660` 起（stride 8 = 2 个 DWORD）。
- **★ 每次触发都重新 `rand()`** → 非确定性。
- **置信度**: high

### `0x00429880` — `AdvanceEffectFrames`（174 B）
```c
result = *(this + 61788);
if (result && !WaitForSingleObject(result, 0)) {
    v3 = *(this + 536);                      // ★ 总帧数（上限）
    v4 = *(this + 61792) + 1;                // ★ 当前计数 +1
    *(this + 61792) = v4;
    if ((v4 >> 1) < v3) {                    // ★ 每 2 次 +1 才推进 1 帧
        return CGMan::SetEffect(*(this + 36), *(this + 61780),
                                ((v4 & 1) != 0) + 1,   // ★ 效果号在 1/2 间交替
                                50, 0, 0);
    } else {
        // 播完：关对象、删事件、交给阶段推进
        if (*(this + 61780)) { CGMan::CloseGObj(*(this + 36), *(this + 61780)); *(this + 61780) = 0; }
        if (*(this + 61784)) { CMMTimer::DeleteTimerEvent(*(this + 40), *(this + 61784));
                               *(this + 61784) = 0;  *(this + 61788) = 0; }
        return sub_423FD0(this);
    }
}
```
- ★★ **`(v4 >> 1) < v3` 是「每两次 tick 才推进一帧」** —— 即**动画速度是 tick 频率的一半**。
- ★ **`((v4 & 1) != 0) + 1`** = 效果号在 **1 和 2 之间交替**（奇偶帧用不同特效，即两帧循环动画）。
- ★ **`50` 是第三个参数**（可能是优先级/混合模式）。
- **置信度**: high

### `0x00429B20` — `EdgeClampMove`（267 B）★★ 四方向边界钳位
```c
result = *(this + 62068);
if (result && !WaitForSingleObject(result, 0)) {
    CGMan::GetRect(*(this + 36), *(this + 61564), &rect);
    v4 = *(this + 61580) + rect.top;     // ★ 新 top
    v5 = *(this + 61584) + rect.right;   // ★ 新 right（注意是 +61584 加到 right 上）
    rect.top = v4;  rect.right = v5;
    switch (*(this + 532)) {                       // ★ 方向枚举
        case 0: if (v5 <= *(this+61556)) { v5 = *(this+61556); rect.right = v5; goto CLAMPED; } break;
        case 1: if (v4 >= *(this+61552)) goto CLAMP; break;
        case 2: if (v5 >= *(this+61556)) { v5 = *(this+61556); rect.right = v5; goto CLAMPED; } break;
        case 3: if (v4 <= *(this+61552)) goto CLAMP; break;
    }
    CGMan::Move(*(this + 36), *(this + 61564), v4, v5, 1u);
```
- ★★ **`*(this+532)` 是方向枚举 0..3**，与 `(this+61552, this+61556)` 这一对边界配合：
  | case | 检查 | 边界 | 语义 |
  |---:|---|---|---|
  | 0 | `v5 <= boundB` | `+61556` | 向右移到 ≥ 右界 停 |
  | 1 | `v4 >= boundA` | `+61552` | 向下移到 ≥ 下界 停 |
  | 2 | `v5 >= boundB` | `+61556` | 向左移到 ≤ 右界 停 |
  | 3 | `v4 <= boundA` | `+61552` | 向上移到 ≤ 下界 停 |
  → **四个方向各自的钳位**，命中后 `*(this+308) = 2`（状态机进入「2」= 已到位）。
- **★ `+61552`/`+61556` 是移动基准点，`+61580`/`+61584` 是每 tick 的增量（速度）**。
- **置信度**: high

---

## 批次小结

- **已确认 6 / 存疑 0**，全部 `[ASM-VERIFIED]`（伪 C 全文逐行读过）
- **本批是纯业务吗**：**是，纯业务（6/6）**。EXE 内业务函数，**无 CRT/EH 库代码**。
- **★ 关键线索（可进台账）**：
  1. **统一模式**：`WaitForSingleObject(handle, 0)` 非阻塞轮询 `CMMTimer` 事件 → 动作 → `DeleteTimerEvent` + `SetTimerEvent` 重设。**6/6 函数全是这个骨架**。
  2. ★★ **`0x416620` 是唯一的阻塞等待，超时 `0x3A98` = 15000 ms**，且是**双事件握手**（`SetEvent(+14724)` → `Wait(+14380)` → `ResetEvent(+14724)`）。
  3. ★★ **`0x426650` 有 `GetActiveWindow() == hwnd` 焦点门控** —— **窗口非前台时动画链冻结**。这是原版「失焦暂停」的实现，配合状态机双条件 `(this+304)==5 && (this+308)==3`。
  4. ★★ **`0x4294E0` 是随机抖动位移**：`offset = rand() % A − A/2`（**必须居中**），1 主 + 3 子对象同步。**非确定性。**
  5. ★★ **`0x429880` 的动画是「每 2 次 tick 推进 1 帧」**（`(v4>>1) < total`），且**效果号在 1/2 间按奇偶交替**（`((v4&1)!=0)+1`）—— 两帧循环动画。
  6. ★★ **`0x429B20` 的四方向边界钳位**：`*(this+532)` ∈ 0..3，配合 `+61552`(A 界)/`+61556`(B 界)，命中后置 `*(this+308)=2`。
  7. **周期 `0x14` = 20 ms**（`0x425F10`），对应 50 fps 显示节拍。
  8. **`*(this+40)` 是全模块共享的 `CMMTimer*`**；**`*(this+36)` 是共享的 `CGMan*`**（图形管理器）。
- **需要主程跟进**：
  1. **随机抖动（`0x4294E0`）用 `rand()`，非确定性** —— 若要做逐帧对照验收（`GA_SHOT_DIR`），**必须先固定随机种子**，否则画面永远对不上。这是**验收基础设施的一个硬需求**。
  2. **焦点门控（`0x426650`）** 需确认 Rust 侧是否复刻（窗口失焦时冻结动画）。这会影响「后台运行时动画是否推进」的行为。
  3. `CMMTimer` 的线程模型（多媒体定时器 vs 独立线程）未确认，但**所有事件都由 `WaitForSingleObject` 查询**，说明是跨线程 `SetEvent`。
