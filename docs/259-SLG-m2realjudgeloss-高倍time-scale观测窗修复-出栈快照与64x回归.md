# 259 — SLG `m2realjudgeloss` 高倍 `--time-scale` 观测窗修复：`apply_slg_outcome` 出栈快照 + 64× 回归

> 日期：2026-12-25（+09:00）。基线 HEAD `ca64523`（工作树干净）。
> 基线 release：`target\release\desktop.exe`，2026-12-25 13:11:26，10,849,792 B，
> SHA256 `F63426F3E7A42AA6227F0A7B9236E643ABEA9B69474B6C382E31A899F4EBD169`。
> 本轮**只改** `apps/desktop/src/modes/debug/advslg.rs` 与 `apps/desktop/src/modes/adv/mod.rs`
> （外加本文档）；**未 commit/push**；**未碰 SLG 生产语义/数值**；真机只用命令行，无任何真实键鼠自动化。

## 0. 结论

`--debug adv-slg --realjudge --loss --time-scale 64` 的假 FAIL 是**调试观测窗缺陷**，不是生产语义缺陷。
按 docs/252 §10.3 候选修法 **B** 实现（`apply_slg_outcome` 出栈快照 → `AdvSlgProbe` → `Obs` → loss 分支兜底），
并补上本次复现到的**第二条同源时序**（在屏采到 code 后同帧出栈 → 旧逻辑空转到 `--max-frames`）以及
**04 截图真伪门控**（64× 下旧逻辑会把出栈后的 ADV 舰桥图挂成 `04_realjudge_loss_verdict`）。

| 项 | 结果 |
|---|---|
| `--debug adv-slg --realjudge --loss --time-scale 64` | **exit 0；6/6 PASS；最终阶段 Done**（连跑 4 次全绿；其中第 4 次命中「整帧未见 code」的出栈快照兜底路径） |
| `--debug adv-slg --realjudge --loss --time-scale 32` | **exit 0；6/6 PASS；5 张截图（仍拍 04，目视为判定屏）**；与改前同 HEAD 基线结构逐行一致 |
| `--debug adv-slg --realjudge`（1×） | exit 0；**5/5 PASS**；code=Some(1) win=Some(true) @31.606s；回写 +750/+6 |
| `--debug adv-slg`（默认） | exit 0；**7/7 PASS**；7 张截图；Done |
| `cargo test -p desktop --bin desktop --offline` | **1843 passed / 0 failed / 10 ignored**（基线 1837 + 本轮新增 6 条） |
| `cargo check --offline -p desktop` / `--no-default-features` | 均 exit 0（仅既有 warning） |
| `check_slg_gate.py` | **8/8 PASS**（exit 0，302.4 s） |

## 1. 缺陷现象（改前 release `F63426F3…` 实测）

docs/252 §10.3 记录：64× 下 `--realjudge --loss` 假 FAIL，报
`FAIL: m2realjudgeloss：SLG 在判出前出栈（未形成失败结算）`，最终阶段 `RealJudgeRunning`。
本轮在**同一未改 release** 上复现到的是**同一观测窗缺陷的另一时序分支**（`--max-frames 6000` 仅为快速收尾）：

```
[SLG] [M1 开发占位] mp01_1_1.tbl 判定 code=6（时间耗尽（#220=ON，ctx+64 <= 0.0001））@t=900.02s frame=63004 → 0.6s 收尾
[adv-slg] m2realjudgeloss 判定：code=6 win=Some(false) battle_elapsed=900.022s（等 0.6s 收尾 → finalize → GameOver）
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → GameOver（code=6）
  [SLG] 收尾（code=6）：…  [SLG] → type 17（gameover）：…
[adv-slg] ✓ loss_code6：在屏观测 code=Some(6) win=Some(false) battle_elapsed=900.022s …
[adv-slg] ✓ loss_type17_gameover / loss_no_victory_write / loss_save_blob_unchanged / loss_no_chapter_jump …（6 项断言都过）
[adv-slg] 截图 #4 → …\advslg_slot0_04_realjudge_loss_verdict.png
[adv-slg] FAIL: 超过 --max-frames 6000（停在阶段 RealJudgeRunning）
[adv-slg] 断言 6/6 通过；帧数 6001；截图 4 张；最终阶段 RealJudgeRunning
[adv-slg] FAIL：全链路未通过（exit 1）
```

- 生产链一行不缺（code=6 → 收尾 0.6s → GameOver → type 17 回标题；victory_write=false；92 B blob 指纹
  `0x11d1b004f84e16d5` 前后相同；无 `IDS0104` 跳章）——**生产语义正确**。
- 但调试壳失败：`Phase::RealJudgeRunning` 在 `observed_code=Some(6)`、`slg_present=false`、`last_code=None`
  时既不走首条 `Fail`（因 `observed_code` 已是 Some），也不进 `if let Some(code)=o.last_code`，
  于是停在本阶段空转，直到 `--max-frames`。
- 且 `截图 #4` 的字节（SHA256 `97ED9B33…`）**目视是出栈后的 ADV 舰桥 CG**（`9998.scn`），不是判定屏——
  一张挂错名字的假证据。
- docs/252 §10.3 的「直接 Fail」是另一时序：若渲染帧边界整帧都没落在「code 已写、SLG 未出栈」的窗口，
  `decide` 第一眼就是 `!slg_present && last_code=None` → 首条 `Fail`。两者同根因。

## 2. 根因（代码级）

`AdvScene::tick` 的 SLG 分支（`adv/mod.rs`）：

```rust
let (outcome, events) = {
    let slg = self.slg.as_mut()...;
    slg.tick(dt.max(0.0));                 // 64×：一次渲染帧连跑最多 64 个 step_once
    (slg.take_outcome(), slg.drain_sfx_events())
};
if let Some(out) = outcome { self.apply_slg_outcome(out); }   // 同一帧内 take() + 出栈
```

`SlgScene::tick` 的 `for _ in 0..effective_time_scale()` 每子步 `step_once`；`finished` 即 break。
判 code=6 后 0.6 s 收尾只需约 37 子步，**全部可以落在同一个 `AdvScene::tick` 里**。

而 `advslg.rs::Auto::tick_frame` 的观测顺序是：

```
obs = probe()  →  decide(&obs)  →  session.tick(dt)  →  sprites(renderer)  →  request_shot()  →  after=probe() → check_after_tick()
```

`decide` 看到的 `last_code` 只来自**上一帧 tick 结束后的状态**。于是 64× 下：
- 若上一帧边界没落在「code 已写、尚未出栈」窗口 → `decide` 永远看不到 `last_code`（docs/252 分支）；
- 若恰好落在窗口 → `decide` 看到 `last_code=Some(6)` 并返回 `Shot("04…")`，但**本帧 tick 随即完成 0.6 s
  收尾并出栈**；截图却在 tick 之后才请求，`sprites` 已画回 ADV → 04 截到 ADV 舰桥（本轮实测分支），
  下一帧 `last_code=None`、`slg_present=false` → 旧逻辑空转到 `--max-frames`。

32× 时 0.6 s 收尾通常跨渲染帧，`code=6` 能在屏上稳定存在，04 也在 SLG 仍在屏时截到 → 旧逻辑 6/6。

## 3. 修法（最小面；断言只换取证来源、不放宽）

### 3.1 `adv/mod.rs`：出栈快照字段 + 记录 + 透传

| 位置 | 改动 |
|---|---|
| `AdvScene`（约 L1581–1592） | 新增 `#[cfg(feature = "debug-tools")]` 只读观测字段 `slg_exit_code: Option<u8>`、`slg_exit_win: Option<bool>`、`slg_exit_elapsed: f32`；构造函数（约 L2677–2681）初始化为 `None / None / 0.0`。**非 debug-tools 构建完全不占字段**。 |
| `AdvScene::apply_slg_outcome`（约 L4018–4028） | 在 `let Some(mut slg) = self.slg.take()` **之后**、`let code = slg.last_code();` 之后、`slg` 进 `slg_gc` 之前，记 `self.slg_exit_code = code; self.slg_exit_win = slg.win_bit(); self.slg_exit_elapsed = slg.battle_elapsed();`（`#[cfg(feature = "debug-tools")]`）。纯读取，不改变 `outcome` 路由 / victory 回写 / 任何数值。 |
| `AdvSlgProbe`（约 L10699–10701） | 新增 `pub last_code_on_exit: Option<u8>`、`pub win_on_exit: Option<bool>`、`pub elapsed_on_exit: f32`。 |
| `debug_slg_probe`（约 L10850–10852） | 从 `scene.slg_exit_*` 透传。未出栈时保持 `None / None / 0.0`。 |

### 3.2 `advslg.rs`：`Obs` / `Pilot` / loss 分支

- `Obs` 新增 `last_code_on_exit: Option<u8>` / `win_on_exit: Option<bool>` / `elapsed_on_exit: f32`，
  `Obs::from_probe` 从 `AdvSlgProbe` 拷贝（`..Obs::default()` 的既有测试字面量无需改）。
- `Pilot` 新增 `time_scale: u32`（只用于日志倍率）与 `observed_at_exit: bool`（取证来源标记）。
- `Phase::RealJudgeRunning` loss 分支（约 L599–652）：

  1. **出栈快照兜底**（docs/252 分支）：`if !o.slg_present && self.observed_code.is_none()`：
     - `let Some(code) = o.last_code_on_exit` 才继续；否则**仍 Fail**（原 `SLG 在判出前出栈`，消息补充
       `出栈快照 last_code=None`）。
     - 有快照：`observed_code = Some(code)`、`observed_win = o.win_on_exit`、
       `observed_elapsed = o.elapsed_on_exit`、`observed_at_exit = true`，打印
       `m2realjudgeloss 出栈快照：…（64× 无在屏判定帧…跳过 04_realjudge_loss_verdict 截图…）`，
       `goto(RealJudgeLossSettled)` 并返回空指令。**不发 04**。
  2. 原有在屏路径 `if let Some(code) = o.last_code { … shot("04…") … }` 保持原样。
  3. **同帧出栈的第二时序**：`if self.observed_code.is_some() && !o.slg_present { goto(RealJudgeLossSettled); return Vec::new(); }`
     ——在屏采到 code 后 tick 里已出栈，下一帧直接转收尾阶段等 05，不再空转到 `--max-frames`。
  4. 其余（03 中段图等）不动。

### 3.3 断言不放宽

- 唯一判据抽成 `fn loss_code6_verdict_ok(code: Option<u8>, win: Option<bool>) -> bool`
  `= code == Some(6) && win == Some(false)`；`loss_code6` 无论来源是在屏观测还是出栈快照都用它。
- 其余 5 项 `loss_type17_gameover` / `loss_no_victory_write` / `loss_save_blob_unchanged` /
  `loss_no_chapter_jump` 一字未改；`loss_code6` 的期望值仍是 `Some(6)/Some(false)`。
- 只有 `loss_code6` 的 detail 前缀随 `observed_at_exit` 变：在屏仍打印 `在屏观测 …`（32× 逐字不变），
  出栈快照打印 `出栈快照（无在屏判定帧）观测 …`；`run()` 的 loss PASS 行同理（在屏文案逐字不变）。

### 3.4 04 截图门控（如实处理）

`tick_frame` 在 `session.tick(dt)` 之后、`sprites`/`request_shot` 之前新增检查：仅当
`want_shot == Some("04_realjudge_loss_verdict")` 且 tick 后 `after_tick.slg_present && after_tick.last_code.is_some()`
时才真正请求截图；否则打印

```
[adv-slg] 64× 无在屏判定帧（tick 前 last_code=Some(6)；tick 后 slg_present=false last_code=None，判定与 0.6s 收尾/出栈落在同一渲染帧）：跳过 04_realjudge_loss_verdict 截图（判据改用 apply_slg_outcome 出栈快照 last_code=Some(6) win=Some(false) @900.019s）
```

并把 `want_shot` 清空（`shot_tags` 已记 04，不再重试）。**32× 下 tick 后 SLG 仍带 `last_code` 在屏 → 照旧同帧请求**。
后续阶段 `RealJudgeLossSettled → VerifyDone → Done` 只依赖 `slg_present=false`，**不依赖 04 是否拍到**。

## 4. 64× 实测（新 release，默认 `--max-frames 20000`，同一命令连跑 4 次）

| run | exit | 断言 | 帧数 | 截图 | 最终阶段 | 取证路径 |
|---|---|---|---|---|---|---|
| 1 | 0 | 6/6 | 1486 | 4 | Done | 在屏采到 `last_code=Some(6)` → tick 后门控跳过 04；`loss_code6` 用**在屏观测** `@900.019s` |
| 2 | 0 | 6/6 | 1597 | 4 | Done | 同上；在屏 `@900.056s` |
| 3 | 0 | 6/6 | 1763 | 4 | Done | 同上；在屏 `@900.091s` |
| 4 | 0 | 6/6 | 1560 | 4 | Done | **整帧未见 code → 出栈快照兜底**：`code=6 win=Some(false) battle_elapsed=899.992s` |

**run 1（在屏采到、同帧出栈）关键行**：

```
[adv-slg] m2realjudgeloss 判定：code=6 win=Some(false) battle_elapsed=900.019s（等 0.6s 收尾 → finalize → GameOver）
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → GameOver（code=6）
[adv-slg] 64× 无在屏判定帧（tick 前 last_code=Some(6)；tick 后 slg_present=false last_code=None，…）：跳过 04_realjudge_loss_verdict 截图（判据改用 apply_slg_outcome 出栈快照 last_code=Some(6) win=Some(false) @900.019s）
[adv-slg] ✓ loss_code6：在屏观测 code=Some(6) win=Some(false) battle_elapsed=900.019s（期望 Some(6)/Some(false)；ctx+64<=1e-4）
…（另 4 项 loss_* 全 ✓）
[adv-slg] 阶段 RealJudgeRunning → RealJudgeLossSettled（全局帧 1424）
[adv-slg] 截图 #4 → …\after64\advslg_slot0_05_realjudge_loss_gameover.png (640x480)
[adv-slg] 阶段 RealJudgeLossSettled → VerifyDone（全局帧 1426）
[adv-slg] 阶段 VerifyDone → Done（全局帧 1486）
[adv-slg] 断言 6/6 通过；帧数 1486；截图 4 张；最终阶段 Done
[adv-slg] PASS：…（在屏 code=Some(6) win=Some(false) @900.019s）…（exit 0；仅 debug-tools 自测；无真实键鼠）
```

**run 4（整帧未见 code；docs/252 §10.3 的直接 Fail 分支）关键行**：

```
[SLG] [M1 开发占位] mp01_1_1.tbl 判定 code=6（时间耗尽（#220=ON，ctx+64 <= 0.0001））@t=899.99s frame=73286 → 0.6s 收尾
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → GameOver（code=6）
[adv-slg] m2realjudgeloss 出栈快照：code=6 win=Some(false) battle_elapsed=899.992s（64× 无在屏判定帧：判定与 0.6s 收尾/出栈落在同一渲染帧 → 跳过 04_realjudge_loss_verdict 截图；断言仍要求 code=6/win=false）
[adv-slg] 阶段 RealJudgeRunning → RealJudgeLossSettled（全局帧 1498）
[adv-slg] ✓ loss_code6：出栈快照（无在屏判定帧）观测 code=Some(6) win=Some(false) battle_elapsed=899.992s（期望 Some(6)/Some(false)；ctx+64<=1e-4）
[adv-slg] ✓ loss_type17_gameover：… title_requested=true exiting=false …
[adv-slg] ✓ loss_no_victory_write：victory_write=false …
[adv-slg] ✓ loss_save_blob_unchanged：92B blob 指纹 0x11d1b004f84e16d5 → 0x11d1b004f84e16d5 … blob[19] 0 → 0｜blob[21] 0 → 0 …
[adv-slg] ✓ loss_no_chapter_jump：… IDS0104=false … script=9998.scn | EF 存活=0
[adv-slg] 截图 #4 → …\after64_4\advslg_slot0_05_realjudge_loss_gameover.png (640x480)
[adv-slg] 断言 6/6 通过；帧数 1560；截图 4 张；最终阶段 Done
[adv-slg] PASS：…（出栈快照 code=Some(6) win=Some(false) @899.992s；64× 无在屏判定帧，04 截图已按实跳过）…（exit 0；仅 debug-tools 自测；无真实键鼠）
```

> 注：出栈快照的 `battle_elapsed` 是**出栈那一刻**的 `slg.battle_elapsed()`（约 899.99–900.09 s，随真实 dt 抖动）；
> 在屏观测的 `battle_elapsed` 是 judge 判出那一刻（约 900.02 s）。两者都只用于打印/记录，**断言只看 code 与 win**。

**64× 截图清点**：4 个 run 的目录都只有
`01_slg_waiting / 02_realjudge_loaded / 03_realjudge_loss_combat / 05_realjudge_loss_gameover`，**无 04 文件**；
run 1 的 `01/02/05` 哈希与 32× 基线逐字节相同（`EDA8032D… / 460B718C… / 6B84A86F…`）。
旧逻辑在 64× 拍出的 `04_realjudge_loss_verdict.png`（`97ED9B33…`）已确认是 ADV 舰桥，不再产生。

## 5. 32× 改前 / 改后不变证据

| | 改前（release `F63426F3…`） | 改后（release `69D068A0…`） |
|---|---|---|
| 命令 | `--debug adv-slg --realjudge --loss --time-scale 32` | 同左 |
| exit / 断言 | 0 / 6/6 PASS | 0 / 6/6 PASS |
| 最终阶段 / 截图 | Done / **5 张（含 04）** | Done / **5 张（含 04）** |
| 墙钟 | 32.4 s | 32.7 s（复跑 32.7 s） |
| 帧数 | 3671 | 3244（复跑 3633） |
| code=6 在屏观测 | `@900.011s` | `@900.002s`（复跑 `@899.990s`） |
| 01/02/05 哈希 | `EDA8032D… / 460B718C… / 6B84A86F…` | **逐字节相同** |
| 04 目视 | 判定屏（code=6 负、收尾 0.49/0.60s、胜位 ctx+12684=0） | **判定屏**（code=6 负、收尾 0.42/0.60s、胜位 ctx+12684=0；哈希 `A990AB7C…`） |

- **`[adv-slg]` 日志结构对比**：把两份日志的 `[adv-slg]` 行统一把路径/数字归一后 `git diff --no-index`，
  唯一差异是进 SLG 前多了一行 `phase=ToSlg 注入 Confirm`（真实 dt 抖动导致 SLG 晚一个 Confirm 周期出现）；
  所有阶段迁移、6 条 `✓`、5 条截图、断言/PASS 行**逐行同构**。`loss_code6` 仍打印 `在屏观测 …`。
- **04 仍拍、仍真**：改后 `tick_frame` 门控在 32× 下 tick 后 `slg_present=true && last_code=Some(6)`，
  与旧逻辑同一帧请求 capture；`after32\…04…png` 目视确认判定屏。
- **关于 docs/252 的 `frames 3256 / wall 32.6 s / code=6@900.003s`**：本轮改后为 `3244 / 32.7 s / 900.002 s`，
  同一 HEAD **改前**一次为 `3671 / 32.4 s / 900.011 s`，改后复跑又为 `3633 / 32.7 s / 899.990 s`。
  即帧数/elapsed 的**真实 dt 抖动**本身就在 3244–3671 之间（每子步用渲染帧真实 `dt`，`--time-scale` 只定
  每帧子步数）；docs/252 的数字是 12-24 旧构建的一次观测，**不是可逐字复现的稳定基线**。本轮以
  「同 HEAD 改前 vs 改后：断言行/阶段/截图集合/哈希稳定项不变」作为 32× 不变证据；没有发现补丁导致的行为差异。

## 6. 1× 与默认路线回归（新 release）

| 命令 | 结果 |
|---|---|
| `--debug adv-slg --realjudge` | exit 0；**5/5 PASS**；帧数 4307；截图 5 张；Done；`m1_verdict：在屏观测 code=Some(1) win=Some(true) battle_elapsed=31.606s`；`victory_writeback：blob[19] +750 / blob[21] +6`；`m1_advance：IDS0104=true` |
| `--debug adv-slg`（默认） | exit 0；**7/7 PASS**；帧数 8083；截图 7 张；Done；`slg_waiting_state / m_loaded_preview / preview_return_restored / m1_advance / m1_verdict / victory_writeback / adv_alive_after_slg` 全 ✓ |

（帧数与 docs/252 旧构建的 4360 / 6357 不同，同属真实 dt 抖动；断言集合与结论不变。）

## 7. 单测 / 编译 / gate

- `cargo test -p desktop --bin desktop --offline`：**1843 passed / 0 failed / 10 ignored**，119.8 s。
  基线 1837；`advslg.rs` 新增 6 条（`modes::debug::advslg::tests::loss_*` 5 条 + `obs_from_probe_carries_exit_snapshot`），
  该模块单跑 16 passed。新增用例钉住：
  1. `loss_falls_back_to_exit_snapshot_when_no_on_screen_verdict_frame`：无在屏帧 → 出栈快照兜底、不 Fail、
     不空转、`observed_at_exit=true`、无 04 Shot、继续 05 → VerifyDone；
  2. `loss_verdict_predicate_stays_strict_for_exit_snapshot`：`(6,true)/(6,None)/(1,false)/(None,false)/(5,false)/(7,false)` 全不过；
  3. `loss_exit_snapshot_is_ignored_while_slg_still_present`：SLG 还在屏时快照不得抢先覆盖；
  4. `loss_transitions_to_settled_when_slg_pops_in_same_tick_after_on_screen_code`：在屏采到 code 后同帧出栈 →
     转 `RealJudgeLossSettled`、保留在屏 elapsed、`observed_at_exit=false`；
  5. `loss_fails_when_slg_pops_without_code_and_without_exit_snapshot`：无 code 且无快照 → 仍 `Fail`；
  6. `obs_from_probe_carries_exit_snapshot`：探针 → Obs 透传与缺省值。
- `cargo check --offline -p desktop`：exit 0（55 条既有 warning）；`--no-default-features`：exit 0（9 条既有 warning）。
- `F:\python311\python.exe tools\verify\check_slg_gate.py`（`PYTHONIOENCODING=utf-8`）：**8/8 PASS，exit 0，302.4 s**：
  `slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction` 全 PASS；
  日志在 `_tmp\slg_gate\`。**没有红条目需要重钉台账**。

## 8. 限制与说明

- **64× 不保证有 04 截图**（按设计）：判定 code 与 0.6 s 收尾/出栈落在同一渲染帧时，没有可截的在屏判定帧；
  日志明确写「64× 无在屏判定帧 … 跳过 04_realjudge_loss_verdict 截图」。64× 的 5 张变 4 张（无 04），
  05（回 ADV/GameOver 后）仍照拍；32× 仍拍 5 张，04 仍是判定屏。
- **04 门控只在 loss 路线**（`want_shot == "04_realjudge_loss_verdict"`）；其它截图/其它路线不受影响。
- **出栈快照只在 debug-tools 构建存在**，字段纯只读；`--no-default-features` 已编译验证。
- **断言未放宽**：仍要求 `code==Some(6) && win==Some(false)`；无快照/无 code 仍 Fail；其余 5 项失败分支断言未改。
- **未改 SLG 生产语义/数值**：`scene.rs` 等零改动；`apply_slg_outcome` 只多记三个观测字段，`outcome` 路由与回写原样。
- 64× 是**调试加速，非原版**；本修复只让调试壳在加速下也能取证，不改变原版时序语义。
- 未 commit/push。工作树只有两个源码文件改动 + 本文档（`git status --short` 预期仅 `M apps/desktop/src/modes/adv/mod.rs`、`M apps/desktop/src/modes/debug/advslg.rs` 与 `?? docs/259-…`）。

## 9. 改动文件 / 产物

- `apps/desktop/src/modes/adv/mod.rs`：`AdvScene::slg_exit_code / slg_exit_win / slg_exit_elapsed`（debug-only）、
  `apply_slg_outcome` 记录、`AdvSlgProbe::last_code_on_exit / win_on_exit / elapsed_on_exit`、`debug_slg_probe` 透传。
- `apps/desktop/src/modes/debug/advslg.rs`：`Obs` 三字段、`Pilot::time_scale / observed_at_exit`、
  loss 分支出栈快照兜底 + 同帧出栈转阶段、tick 后 04 截图门控、`loss_code6_verdict_ok` 严格谓词、
  detail/PASS 行按来源如实标注、6 条新单测。
- 产物（最终 release，重编后未被后续步骤改写）：
  - `target\release\desktop.exe`
  - mtime **2026-12-25 14:05:18（+09:00）**
  - size **10,854,400 B**
  - SHA256 **`69D068A02D95EE992338244AA9125BCEFCF83532D1BE4B0363F24B2F2FFF3BE6`**
  - 构建：`cargo build --release --offline -p desktop`，43.6 s，0 error（55 条既有 warning）。
- 证据日志/截图（未入库，`_tmp`）：`_tmp\advslg_loss_259\` 下 `baseline32.log`、`baseline64.log`、
  `after32.log`、`after32_b.log`、`after64*.log`、`after_realjudge1x.log`、`after_default.log`、
  `cargo_test_bin_desktop.log`、`check_slg_gate.log` 及对应 `baseline*/after*` 截图目录。
