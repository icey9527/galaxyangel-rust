# 243 — 正常 AdvScene 的 SLG 音效泵（方案 S1）：共享 tick 计划 + 懒加载播放器

日期：2026-12-23（Asia/Tokyo），子代理 `impl-adv-sfx` 实现。
前置：[docs/242](242-正常ADV中到达SLG0x0111的真机验证路径与SLG音效泵接入点.md) §5/§6（S1 草案）、
[docs/241](241-SLG-真实战斗预览-去debug皮肤-无夹具收尾-非破坏性返回M1.md)（预览快照含 `sfx_events`）、
[docs/239](239-SLG-玩家可用入口-slg-preview-与M键真实战斗预览装载-m2key.md)（M 键 / `m2key` / `--slg-preview`）。

基线 HEAD `3f690c4`（docs/241 最终 release `1D5F26AE…` 已入档）。**未 commit、未 push。**

---

## 0. TL;DR

1. **缺口已补**：正常 ADV 驱动的 `SlgScene`（标题读档 → `\Exit(2)` → `mp01_1_1.tbl`）里按 M 装载的真实战斗预览
   现在**有声音**。此前 `AdvScene` 没有任何 SLG 音效泵，`SlgScene::sfx_events` 只被 `--debug slg` 沙箱消费，
   预览在正常剧情里全程静音，队满 64 条后最旧事件被静默丢弃（docs/242 §5.1）。
2. **实现 = docs/242 §6.1 方案 S1**：`SfxTickPlan`/`plan_sfx_tick` 从 `modes/debug/slg.rs` 搬到
   `audio/slg_sfx.rs`（`pub(crate)`），新增共享入口 `play_sfx_tick`（空事件立即 return）与
   `SlgSfx::play_plan`；debug 沙箱改成薄封装（**stdout 逐字不变**）；`AdvScene` 加一个
   `#[cfg(feature="debug-tools")] slg_sfx: Option<SlgSfx>` + 一个 `pump_slg_sfx` 小函数，在 tick 的 SLG 分支
   按 `tick → take_outcome → drain → play → apply_slg_outcome` 派发。
3. **默认 M1 零变化**：占位开火从不 `push_sfx_event` → 事件恒空 → 共享入口首行 return，
   **不构造 `SlgSfx`、不读容器、不建线程、不打印任何日志**。默认 0111 的 5/5 截图哈希与 docs/241 基线**完全相同**。
4. **非 debug 构建不编译**：字段/泵/事件类型全部 `#[cfg(feature="debug-tools")]`；
   `cargo check/build --no-default-features` 通过，且该构建的 `--slg-preview` 仍打印「此构建不含预览」。
5. **测试**：全 bin **1774 passed / 0 failed / 10 ignored**（docs/241 基线 1767 → 净增 7 条）；
   `behavior_evidence` **21 passed**；gate 见 §6。
6. **诚实限制**：正常 ADV 里的泵**尚无窗口端到端真机证据**（需标题读档，禁用桌面自动化），
   见 §7。

---

## 1. 改动清单

| 文件 | 改动 | 规模 |
|---|---|---|
| `apps/desktop/src/audio/slg_sfx.rs` | 新增 `SfxTickPlan`、`plan_sfx_tick`、`play_sfx_tick`、`play_sfx_tick_with`、`SlgSfx::play_plan`；新增 4 条单测 | +~230 |
| `apps/desktop/src/modes/debug/slg.rs` | 删本地 `SfxTickPlan`/`plan_sfx_tick`（36 行，**纯搬移**）；`Sandbox::drain_sfx_events` 39 行内联体 → 4 行薄封装；import 调整；测试模块补 import（断言一字未改） | −40 / +8 |
| `apps/desktop/src/modes/adv/mod.rs` | 字段 `slg_sfx`、构造 `None`、`pump_slg_sfx`、tick 分支、`apply_slg_outcome` 清空、2 个测试辅助、3 条集成/顺序测试 | +~250 |
| `apps/desktop/src/modes/slg/scene.rs` | 只加 `pending_sfx_event_count_for_test()`（测试辅助）+ `push_sfx_event` 注释更新（纯注释） | +11 |

**没有**新增文件、没有改 CLI/入口、没有动 `SlgScene` 的事件生产/队列类型/`drain_sfx_events` 语义、
没有动 `audio/slg_sfx` 的播放器逻辑/池/去重/日志格式。

---

## 2. 关键接口与 diff

### 2.1 `audio/slg_sfx.rs`（共享面，模块本身已是 `debug-tools`-only）

```rust
use crate::modes::slg::SlgSfxEvent;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SfxTickPlan {
    pub(crate) hit: bool,
    pub(crate) start: bool,
    pub(crate) we200_fire: u32,
    pub(crate) we200_hit: u32,
    pub(crate) we202_fire: u32,
    pub(crate) we202_hit: u32,
    pub(crate) we202_fly: u32,
}

/// 纯函数：只按事件类型/槽位计数，不读资源、不碰设备。
pub(crate) fn plan_sfx_tick(events: &[SlgSfxEvent]) -> SfxTickPlan { /* 7 臂 match，原样搬移 */ }

/// 两宿主共用：空 → 立即 return（不建 SlgSfx / 不打日志）；非空 → 打同一行 drain 日志 → 懒建 → 派发。
pub(crate) fn play_sfx_tick(slot: &mut Option<SlgSfx>, events: &[SlgSfxEvent]) {
    play_sfx_tick_with(slot, events, SlgSfx::open);
}

/// 可注入 open（单测用假后端，不开声卡）；`open` 只在首次非空事件时调用一次。
pub(crate) fn play_sfx_tick_with<F: FnOnce() -> SlgSfx>(
    slot: &mut Option<SlgSfx>, events: &[SlgSfxEvent], open: F,
) { /* is_empty → return; println!(同一行); slot.get_or_insert_with(open).play_plan(&plan) */ }

impl SlgSfx {
    /// 顺序：hit → start → we200 fire/hit → we202 fire/hit/fly（与沙箱原内联版完全一致）
    pub(crate) fn play_plan(&mut self, plan: &SfxTickPlan) { … }
}
```

**日志逐字保持**：`play_sfx_tick` 里的 `println!("[SLG-SFX] drain: BeamStart×… BeamHit×… → …")` 与
`modes/debug/slg.rs` 原 `Sandbox::drain_sfx_events` 的那一行**同格式、同参数顺序、同空格、同全角标点**。
`--debug slg` 的 stdout 因此逐字不变（§6 已实测）。

### 2.2 `modes/debug/slg.rs`（薄封装，行为/日志零变化）

```rust
use crate::audio::slg_sfx::{play_sfx_tick, SlgSfx};   // 原 `use crate::audio::slg_sfx::SlgSfx;`

fn drain_sfx_events(&mut self) {
    let Some(scene) = self.scene.as_mut() else { return; };
    let events = scene.drain_sfx_events();
    play_sfx_tick(&mut self.sfx, &events);   // 原 39 行内联体（plan/println/懒建/7 次 play_*）→ 这一行
}
```

原 `struct SfxTickPlan` + `fn plan_sfx_tick`（文件内 1106–1141）整块删除，**内容一字不改**地移到
`audio/slg_sfx.rs`。`Sandbox` 的其它部分（`on_frame` 的 `tick → drain`、`stop_sfx`、`Drop`）未动。
`mod tests` 只补了两行 import，`sfx_tick_plan_coalesces_same_frame_multi_ship_events` 的断言一字未改。

### 2.3 `modes/adv/mod.rs`

```rust
// ① 字段（`slg` / `slg_gc` 之后）
#[cfg(feature = "debug-tools")]
slg_sfx: Option<crate::audio::slg_sfx::SlgSfx>,

// ② 构造（`slg: None,` / `slg_gc: Vec::new(),` 之后）
#[cfg(feature = "debug-tools")]
slg_sfx: None,

// ③ tick 的 SLG 分支（原：tick + take_outcome + apply）
if self.slg.is_some() {
    let (outcome, events) = {
        let slg = self.slg.as_mut().expect("刚判过 is_some，这里必有值");
        slg.tick(dt.max(0.0));
        (slg.take_outcome(), slg.drain_sfx_events())
    };
    self.pump_slg_sfx(&events);
    if let Some(out) = outcome { self.apply_slg_outcome(out); }
    return;
}

// ④ 泵（全文件唯一派发点）
#[cfg(feature = "debug-tools")]
fn pump_slg_sfx(&mut self, events: &[crate::modes::slg::SlgSfxEvent]) {
    crate::audio::slg_sfx::play_sfx_tick(&mut self.slg_sfx, events);
}
#[cfg(not(feature = "debug-tools"))]
fn pump_slg_sfx<T>(&mut self, _events: &[T]) {}

// ⑤ 出栈清理（`apply_slg_outcome` 开头，`self.slg.take()` 之后）
#[cfg(feature = "debug-tools")]
{
    self.slg_sfx = None;   // Drop → SlgSfx::stop()：置停止标志并 join 全部线程
}
```

### 2.4 `modes/slg/scene.rs`

```rust
/// 宿主必须每 tick drain；这个访问器让测试直接断言「泵已取空」。
#[cfg(all(test, feature = "debug-tools"))]
pub(crate) fn pending_sfx_event_count_for_test(&self) -> usize { self.sfx_events.len() }
```

---

## 3. SFX 顺序（docs/242 §5.4 的约定已固化）

`AdvScene::tick` 的 SLG 分支顺序**必须**是：

```
slg.tick(dt)  →  slg.take_outcome()  →  slg.drain_sfx_events()  →  pump_slg_sfx(&events)  →  apply_slg_outcome(out)
```

理由（三条，缺一条就会出 bug）：

1. **每 tick 无条件 drain**（不是「预览结束才 drain」）：docs/241 的 `PreviewSnapshot` 会把 `sfx_events`
   一起拍快照/恢复；若队列里残留未消费事件，Backspace 返回时它们被恢复进队列，
   下一次预览会**补播上一局的枪声**。
2. **drain 在 `apply_slg_outcome` 之前**：后者会把 `slg_sfx` 置 `None`（Drop → stop/join），
   必须先把这一帧最后一批事件派发完，否则**丢掉最后一帧**（尤其是击毁那一发）。
3. **泵在 `take_outcome` 之后**：保证「预览返回前」的最后事件已经播出，且 outcome 处理不依赖音频状态。

这条顺序有专门的源码顺序断言测试（§5 的 `adv_slg_tick_branch_orders_tick_outcome_drain_pump_apply`），
把 pump 挪到 apply 之后、或把 drain 变成条件调用，都会立刻变红。

---

## 4. 降级路径（无设备 / 坏资源不 panic）

三层都是既有机制，本轮只保证「泵不会绕过它们」：

| 场景 | 行为 | 证据 |
|---|---|---|
| 容器打不开（`Library::open_default()` 失败） | `open_with_backend(Err)` → `fail_hit()` 打一次 `[SLG-SFX] warning: …静默降级…` + 记诊断；`play_hit` 只计数不起线程 | `missing_library_degrades_silently`、`play_sfx_tick_nonempty_lazily_opens_and_degrades_without_device` |
| 单个 SE 资源缺失 | 各 `We200Voice` 只打一次 `… 不可用（file）→ silent` 并计数 `skipped_unavailable` | `we200_missing_sound_degrades_silently` |
| `waveOut` 打开失败 / 被独占 | 后台线程里 `Err` → 只警告一次（`play_failed_once`），不刷屏、不影响渲染/规则 | `backend_failure_is_silent_and_counted` |
| 线程创建失败 | 记诊断 + 一次 warning，不 panic | `play_hit` 的 `spawned Err` 分支 |

泵本身**不引入任何新失败点**：它只做 `is_empty` 判断、`println!`、`get_or_insert_with` 和 7 个既有
`play_*` 调用。无设备时整局静音但**一切照常跑完**（本轮集成测试就是在这个路径上跑的）。

---

## 5. 测试

### 5.1 新增（7 条）

**`audio/slg_sfx.rs`（4 条，纯函数/假后端，不依赖声卡）**

| 测试 | 钉住什么 |
|---|---|
| `play_sfx_tick_empty_events_never_constructs_player` | 空事件 → `slot` 仍 `None`（**不懒建**）；已有播放器时也一个接口都不调 → 「默认 M1 零音频开销」的唯一保证点 |
| `plan_sfx_tick_covers_all_seven_event_kinds` | 空/6×BeamStart/6×BeamHit/7 个变体逐一/混合帧；只按类型计数，不依赖资源 |
| `play_plan_dispatches_each_kind_with_plan_counts` | 全零计划不调任何接口；混合计划 → 每类 `requested` 等于计划里的 n（顺序/次数） |
| `play_sfx_tick_nonempty_lazily_opens_and_degrades_without_device` | 非空 → 懒建一次（再用同一 slot 时 `open` 闭包**绝不**再被调，用 `panic!` 闭包证明）；容器打不开 → 有诊断、后端 0 次调用、不 panic |

**`modes/adv/mod.rs`（3 条，真实数据 + 真实 `AdvScene`）**

| 测试 | 钉住什么 |
|---|---|
| `adv_slg_sfx_pump_noop_on_default_m1` | 默认 M1：构造后/等待 60 帧/Confirm 到 Advance 的**每一帧** `slg_sfx` 都是 `None`、队列恒空；流程、`IDS0104` 跳转、回写 750 全不变 |
| `adv_slg_sfx_pump_consumes_m_preview_events_without_audio_device` | 按 M 装载 → Confirm → 真实预览跑到 `preview_finished`（3270 帧级）：**每帧**断言队列被取空；`we200_fire_counts().0 > 0`（事件真被消费）；假后端 0 次（无设备静音降级）；Backspace 返回后队列空、播放器仍在；再 Enter 走默认 M1 到 Advance → `slg_sfx` 被释放 |
| `adv_slg_tick_branch_orders_tick_outcome_drain_pump_apply` | 源码顺序断言：`tick < take_outcome ≤ drain < pump < apply`，且分支里 `drain`/`pump` 各恰好一次（无条件） |

新测试用的 `CountingSink` 实现 `HitSink::play` → 只 `fetch_add` 并返回 `HitPlayReport::default()`，
**不打开 waveOut**；播放器用 `SlgSfx::open_with_backend(Err("test: no audio device"), sink)` 构造，
即生产「无设备」降级路径。

### 5.2 结果

```
cargo test --offline -p desktop --bin desktop
  → 1774 passed; 0 failed; 10 ignored   （docs/241 基线 1767/10；净增 7）
cargo test --offline -p desktop --test behavior_evidence
  → 21 passed; 0 failed
cargo check  --offline -p desktop --no-default-features        → 通过
cargo build  --offline -p desktop --release --no-default-features → 通过
cargo build  --offline -p desktop --release                    → 通过
```

`--no-default-features` 构建的 `--slg-preview` 实测仍输出：
`此构建不含预览（--slg-preview 需要 debug-tools feature；当前是不含调试功能的发布构建）。`

---

## 6. 回归（旧 debug 路线，同一最终二进制）

### 6.1 `--debug slg --cam-script m2heavy --auto confirm --expect gameover`

```
[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18（payload=0x0111 auto=confirm expect=gameover）
exit=0
```

18/18 张图，与 docs/238/241 基线**同 SHA256**（抽查）：
`slg_0111_m2heavy_03_state1.png` `B6467CB2`、`06_we202_missile_flight.png` `A9D00106`、
`07_we202_hit_explosion.png` `73EE6774`、`12_kill_explosion_mid.png` `67059759` —— 全部一致。

SFX 日志仍正常（同一行 drain + 各池 play 行）：
`drain=164` 行、`[SLG-WE200-SFX]` 714 行、`[SLG-WE202-SFX]` 180 行；
`play → seb_0504.wav ok` / `seb_0605.wav ok` / `seb_0515.wav ok` / `seb_0307.wav ok` / `seb_0603.wav ok` 均出现。

> 注：`--expect` 默认是 `advance`，跑 m2heavy 必须显式 `--expect gameover`（旧文档已有此约定，本轮踩过一次）。

### 6.2 默认 0111（`--debug slg --auto confirm --expect advance`）

```
[slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=857 shots=5
exit=0
```

5/5 图与 docs/241 基线**同哈希**：
`E66A19EB` / `458F308A` / `3BA4AE06` / `8142111D` / `37434A59`。
**全程 0 条 `[SLG-SFX]` / `[SLG-WE200-SFX]` / `[SLG-WE202-SFX]`**（默认 M1 无事件，泵完全空转）。

### 6.3 `--slg-preview`（`GA_PREVIEW_AUTO_CONFIRM=1`）

```
exit=0（wall≈29 s）
[slg-preview] PREVIEW ENDED: MU201 destroyed hp=0 alive=false | MU103 hp=30000 alive=true |
              last_code=None outcome=None finished=false | AW存活=6 EF存活=12 frame=3270 battle_elapsed=54.374s
[slg-preview] PREVIEW ENDED: ... frames=3274 shots=16 → exit 0
```

16 张图；结束帧 `slg_0111_06_preview_finished.png` SHA256 `147FC9C1…`，与 docs/241 记录**完全一致**。
`[SLG-SFX] drain:` 行在预览中正常出现（WE200/WE202 事件被沙箱消费）。

---

## 7. 真机命令与结果（全部命令行，**未使用任何桌面自动化**）

按用户明确要求：**不控制鼠标、不发真键、不开普通标题流程**。所有真机证据都是
`--debug slg` / `--slg-preview` 的命令行沙箱（它们自注入输入，天然不需要鼠标）。

```powershell
$env:GA_SAVE_DIR='D:\ga'; $env:GA_DAT_DIR='D:\ga\Dat'
# 1) 旧 m2heavy（SFX 日志 + 18 图）
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\docs243_m2heavy'
target\release\desktop.exe --debug slg --cam-script m2heavy --auto confirm --expect gameover
# 2) 默认 0111（5 图 + 必须 0 条 SFX 日志）
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\docs243_default0111'
target\release\desktop.exe --debug slg --auto confirm --expect advance
# 3) 独立预览
$env:GA_PREVIEW_AUTO_CONFIRM='1'; $env:GA_SHOT_DIR='D:\ga_remake\_tmp\docs243_preview'
target\release\desktop.exe --slg-preview
```

结果见 §6。**正常 AdvScene 的泵本身没有窗口端到端真机证据** —— 原因与边界：

- docs/242 §2 已确认：命令行无法直达「正常 ADV → SLG」（`--adv` 不读档、`--adv --script 0130.scn`
  要走 15 屏对白 + 选项，且冷启动缺前文 flag）。最短路径是**标题 → 读档 ga01 → 真实 Enter**，
  这只能是真人鼠标/键盘或桌面自动化。
- 用户明确禁止桌面自动化（要继续用电脑），所以本轮**没有**为真机强行造一个「假 AdvScene」入口
  （那会污染 debug 沙箱、也不是真实路径）。
- 替代证据：`adv_slg_sfx_pump_consumes_m_preview_events_without_audio_device` 用**真实资源 + 真实
  `AdvScene` + 真实 `SlgScene` 预览**跑完整条链路（M 装载 → Confirm → 真实 WE200/WE202 开火命中 →
  preview_finished → Backspace → 默认 M1 Advance），并逐帧断言队列被取空、事件被消费、播放器按序创建/释放。
  这与真机只差「窗口渲染 + 真人按 M」这一层。
- **待办**：若后续需要无人值守 e2e，按 docs/242 §4 的方案 D1 加一个 debug-only「存档起点」入口
  （`windowed_adv` 里从 `ga01.sav` 直接起 ADV），就能完全命令行跑通；本轮按任务书要求**不做**。

---

## 8. 最终 release

| 项 | 值 |
|---|---|
| 文件 | `target\release\desktop.exe` |
| mtime | 2026-12-23 23:32:23 |
| size | 10,609,664 B |
| SHA256 | `3CF7D1C1D639322CF1CEAA0E8F9804F114D389260320A72477CFB85BB2CB513A` |

（相对 docs/241 的 `1D5F26AE…` / 10,537,984 B：+71,680 B，来自共享 plan/dispatch + 泵 + 测试辅助代码。
该二进制已复跑 §6 三条回归，哈希/结果与上面一致。）

---

## 9. 对默认 M1 的影响：逐项核对

| 项 | 结论 | 证据 |
|---|---|---|
| 是否构造 `SlgSfx` | **从不**（默认局） | `adv_slg_sfx_pump_noop_on_default_m1` 逐帧断言 `slg_sfx.is_none()` |
| 是否打印日志 | **零条** SFX 行 | 默认 0111 真机 run：`[SLG-SFX]`/`[SLG-WE200-SFX]`/`[SLG-WE202-SFX]` 计数 = 0 |
| 是否读容器 | **否**（`open` 只在非空事件时调） | 同上 + `play_sfx_tick_empty_events_never_constructs_player` |
| 每帧额外开销 | 一次空 `VecDeque::drain(..).collect::<Vec<_>>()`（空时无堆分配）+ 一次函数调用 + 一次 `is_empty` | 代码事实 |
| 截图哈希 | 5/5 完全一致 | `E66A19EB/458F308A/3BA4AE06/8142111D/37434A59` |
| `AdvScene` 回写 | 不变（blob[19]=750、record 9/10/11） | `adv_slg_sfx_pump_noop_on_default_m1` 断言 |
| 既有测试 | 全绿（1774 passed） | §5.2 |

**自检「原版有吗」三问（iks-re-porting §10）**：
1. 本轮改的东西原版有吗？→ 原版 SLG 战斗本来就有 SE（`SLG_SE.tbl` SE20/SE21、`SESm2Nm.tbl` 的
   `SLGSE_fire04_`/`hit05_`/`fire15_`/`hit03_`/`flying07_`），本轮只是把**已经实现好的播放器**接到
   正常 ADV 宿主上，没有发明新音效或新资源。
2. 依赖的东西是从游戏里读的吗？→ 是。所有波形都来自只读容器（`gadat012.pak`），
   无设备/缺资源时**如实静音**（不伪造）。
3. 差异单里有没有这一项？→ docs/242 §5.1 已登记该缺口，本轮按 §6.1 关闭；docs/241 §4.3 的
   「没有音效」条目随之作废（见 §10）。

---

## 10. 需要同步的既有文档

- **docs/241 §4 限制 3**「**没有音效**：正常 `AdvScene` 还没接 SLG 音效泵……预览在正常剧情里静音」——
  已被本文关闭（代码已接、沙箱零回归）。docs/241 正文按规范不覆写历史记录，此处显式标注：
  **该条限制在 docs/243 之后不再成立**（正常 ADV 泵已存在；缺的只是窗口 e2e 证据，见 §7）。
- docs/242 §6.1 标着「未改实际文件」——本文是其落地实现；§6.2（S0）/§6.3（S2）按草案**未做**。
- docs/242 §10「未验证边界」的第 4 项（泵合入后行为/测试未做）已由本文 §5/§6 关闭。

---

## 11. 未做 / 边界（诚实清单）

1. **正常 AdvScene 泵的窗口 e2e 未做**（§7 已详述）。命令行走不到那条路，用户禁桌面自动化。
2. **S2（非 debug 构建也编译泵）未做** —— 按 docs/242 §6.3 的结论「现在不做」：正式构建既没有
   M 预览也没有 `SlgSfxEvent` 生产者，泵无事可做。因此 `SlgSfxEvent`/音频泵**不进发布构建**。
3. **首帧卡顿风险仍在**（docs/242 §8 风险 1）：首次非空事件时同步 `SlgSfx::open()` 会读容器 +
   解码 wav，预览第一发可能掉 1 帧。本轮**没有**做「M 装载成功后预热」的优化（会让默认路径
   之外多一个构造点，扩大 diff）。若真机感知明显，再单独加。
4. **出栈 `join` 阻塞**（docs/242 §8 风险 2）：`apply_slg_outcome` 里 `slg_sfx = None` 会 join
   播放线程（最坏约 0.1–0.3 s）。发生在章节切换那一帧，可接受；未改为 detached drop。
5. **预览命中仍是包围球近似、导弹制导/飞行 SE 触发点近似** —— 这些是 docs/237/238/241 的既有边界，
   本轮未触碰。
6. 本轮**未**修改 `modes/debug/advslg.rs`（docs/244 另一代理在写）：全 bin 测试里该文件有 2 条
   未完成断言失败（`no_m_goes_straight_to_m1_without_pressing_m`、`shot_tags_cover_the_full_chain`），
    **与本轮改动无关**（我的 7 条新测试与全部 SFX/SLG 旧测试均绿）。合并时以该代理收口为准。
