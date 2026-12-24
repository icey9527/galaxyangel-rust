# 252 — SLG `m2realjudgeloss`：900 s 超时 **code 6 负** 分支（docs/251 R3 收口）

> 改 `.rs`（`slg/scene.rs`、`slg/render.rs`、`debug/slg.rs`、`debug/mod.rs`、`debug/advslg.rs`、`adv/mod.rs`）；
> **未 commit / 未 push**。号位：写前确认 `docs/252*` **不存在**（最新为 251）→ 用 **252**，无顺延。
> 上位：`docs/250`（原版判定/结算链取证，§1.3 七条真值 / §4.2 结算 10 步 / §5.2 推演）、
> `docs/251`（`m2realjudge` 真实战斗 → 真实判定 → 真结算；其 **R3 = 900 s 分支未验证**）。
> **零真实键鼠**：全程没有 `SetCursorPos` / `mouse_event` / `keybd_event` / `PostMessage`；
> 真机只跑 `--debug slg --cam-script m2realjudgeloss`（+ `--time-scale`），单测直调夹具。
> 未 commit（本次因**用户关机时限**提前收尾；见 §7「完成度/未完成」）。

## 0. TL;DR

| 问题 | 结论 | 证据 |
|---|---|---|
| 计时真能走满 900 s 并判 **code 6** 吗 | **能**。`code=6` @ `t=900.02s` / `frame=54019`；`timer_remaining()=0.000000s <= 1e-4` | §5.1 / §5.2 |
| 胜负位 | `win=Some(false)`（等价 `ctx+12684=0`）；HUD 显示 `胜位 ctx+12684=0` | §5.1 截图 |
| 失败写不写存档 | **不写**：`victory_write=None`（无 `P+0x27C/P+0x2DC/P+0xCC98` 结果块）| §5.1 |
| `outcome` | `Some(GameOver)` → 原版 type 17，M1 占位走「回标题/干净退出」策略 | §5.1 / §5.3 |
| 走完 0.6 s 收尾了吗 | **是**。`收尾完成 → GameOver（code=6）`，HUD `收尾 0.60/0.60s` | §5.2 截图 |
| 默认局/旧路线是否变 | 默认 `m2realjudge`（不带开关）逐字节不变；0111 五图哈希见 §6（**未复跑，时间不够 → 未完成**） | §7 |
| MU101 先死 → 立即负 | **未验证**（M1 根本没有 `sub_482480 → 12672=1` 这条规则；见 §7 U1） | §7 |

## 1. 目标与边界

`docs/250 §5.2` 推演的唯一自然收敛是「900 s 到 → code 6 负 → `{17,1,1,0}`」。
`docs/251` 把真实战斗接进了真实判定，但 51 s 就凭「1 真实 + 12 占位」拿到 code 1，
因此 `code 6` 分支（docs/251 **R3**）**从未被验证**。

本轮做法：真实战斗**照常**跑（WE200/WE202/WE670 真值、真炮塔、真 FX/SE、judge **不冻结**），
只**显式压制双方 M1 占位伤害**（5 个非真实 AW + 12 个非 MU201 的 EF 都不发弹/不扣血）→
12 个 EF 永不全灭 ⇒ `#200`（13 EF 全灭）不成立 ⇒ code 1 不可达；MU103 不死 ⇒ code 7 不可达；
于是只剩 **900 s → code 6 负**。

## 2. 设计

### 2.1 开关：`--cam-script m2realjudgeloss`（新增，仅 debug-tools、仅 0x0111）

* `M2ApproachDemo` 新增 `suppress_placeholder_damage: bool`（默认 `false`），
  `M2ApproachSnapshot` 同步新增同名字段（测试可读）。
* 入口 `SlgScene::debug_m2realjudge_loss_setup()` = `debug_m2approach_setup_impl(true,true,true,true)`
  之后置该位，并**明写**日志：
  `[SLG-REALJUDGE] 占位伤害已压制（调试；非原版）…`（见 §5.1 日志原文）。
* `placeholder_damage_suppressed()` = `real_judge && suppress_placeholder_damage`
  （默认局 / `--slg-preview` / `m2efduel` / `m2heavy` / `m2approach` / `m2gunfight` /
  **不带该开关的 `m2realjudge`** 恒 `false`）。

### 2.2 压制点只有一处（最小面）

`step_units()` 里占位循环的上界：

```rust
let n = if self.placeholder_damage_suppressed() { 0 } else { self.units.len() };
for i in 0..n { /* 选敌 / 冷却 / 占位伤害 ceil(max_hp/shots_to_kill) / 击毁计数 */ }
```

`n=0` ⇒ 整段占位（选敌/冷却/伤害/`shots_fired_*`/`ef_destroyed_by_aw`/`aw_lost`）一行不跑；
其它路线 `n = units.len()`，**循环体逐字节不变**（0111 五图与旧路线回归靠这一条）。

### 2.3 `--time-scale N` 的**真机 bug 修正**（docs/251 遗留）

docs/251 把 `debug_set_time_scale(N)` 放在**装载路线之前**调用，而该函数要求
`real_judge_demo_enabled()==true` ⇒ 真机上 `--time-scale` **一直静默不生效**
（docs/251 §5.5 的加速只在单测里跑过，结论数字全是 1×）。

本轮修正：`--debug slg` 的 frame 3 分支改为**先 setup 再 set_time_scale**；
`adv-slg` 的 `debug_load_m2realjudge[_loss]` 本来就是 setup 后设，无此问题。
语义不变：**每渲染帧跑 N 个 1/60 s 子步，每子步 dt 不变**（不改 dt、不改任何公式）。
900 s × 60 fps = 54000 子步 → 64× ≈ 844 渲染帧。

## 3. 与 docs/250 §4.2「结算 10 步」的逐条对照（失败分支）

| 步 | 原版（docs/250 §4.2 / §2） | 本轮实测 | 状态 |
|---:|---|---|---|
| judge | 七条 6→7→1→2→3→4→5，code 6 = `ctx+64 <= 1e-4` → `12684=0`、`ctx+8=0` | `code=6` @ `timer=0.000000s`，`win=false` | ✅ |
| `sub_45F5A0` | `unit+444/460/464`、清指令、`8852=1`、`8856=1`、燃料清 0 | M1 等价：`last_code=Some(6)`、`win=Some(false)`、计时 `timer=0` | ✅（等价实现） |
| 0.6 s 收尾 | `ctx+428 += dt`，`> 0.6f` → 6 槽快照 + `sub_42E020(1)` | `finish_elapsed>0.60` → `finalize()`（HUD `0.60/0.60s`） | ✅ |
| 6 槽快照 / `sub_42E020` | `ctx+13340..`、`12672=1`、`12676=1` | M1 无快照结构（`finalize` 只产出 outcome） | ⚠ 未实现（M1 既有缺口，非本轮） |
| ①–⑥ `v74` 字段 | 由 6 槽快照拼 | **失败不执行** | ✅（不该执行） |
| ⑦ `P+0x27C` | 92 B qmemcpy | **未写**（`victory_write=None`） | ✅ |
| ⑧ `P+0x2DC[i][9..11]` | 6×48 B | **未写** | ✅ |
| ⑨ `P+0xCC98` | 196 B 结果块 | **未写**（`slg_result_soa` 不产生） | ✅ |
| ⑩ 请求 | 负 → `{17,1,1,0}`，`#26=0` | `outcome=GameOver` → type 17 → M1 占位「回标题/干净退出」 | ⚠ 占位（原版 type 17 场景未接） |
| 落盘 | 失败不写 SAVE | `victory_write=None`（+ adv-slg blob 指纹断言，§5.3 **未实跑**） | ✅（沙箱侧） |

## 4. 代码改动清单

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | `M2ApproachDemo.suppress_placeholder_damage`；`M2ApproachSnapshot.suppress_placeholder_damage`；`debug_m2realjudge_loss_setup()`；`placeholder_damage_suppressed()`；`step_units()` 占位上界 `n`；`debug_m2approach_step()` 的 route 标签 `m2realjudgeloss`；REALJUDGE-SUMMARY 增「占位伤害压制=ON/OFF」+ `[SLG-REALJUDGE-LOSS]` 取证行 |
| `apps/desktop/src/modes/slg/render.rs` | 预览面板口径行：压制时改「占位伤害已压制（调试）」（`real_judge=false` 与不带开关的 `m2realjudge` 字符串不变） |
| `apps/desktop/src/modes/debug/slg.rs` | cam-script 白名单 + 第二条 `run()` 白名单加 `m2realjudgeloss`；`--time-scale` 白名单扩到它；未给 `--expect` 时 loss 路线默认 `gameover`；frame 3 分支装载 loss 夹具；**把 `debug_set_time_scale` 移到 setup 之后**（§2.3 bug 修正） |
| `apps/desktop/src/modes/debug/mod.rs` | 帮助节（`--cam-script m2realjudgeloss`、`--time-scale` 说明）；`DebugCmd::AdvSlg.loss` |
| `apps/desktop/src/modes/debug/advslg.rs` | `Opts.loss` / `--loss`（须配 `--realjudge`，与 `--no-m` 互斥）；`Phase::RealJudgeLossSettled`；`Cmd::LoadRealJudgeLoss`；loss 分支状态机；`Baseline.blob_hash`；`check_after_tick` 五个失败分支断言；`--loss` 用 `ReturnToTitle` |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvSlgProbe.blob_hash / victory_write / exiting`；`blob_fingerprint()`；`debug_load_m2realjudgeloss()` |
| `docs/252-…md` | 本文档 |

**未做**：`slg/tests` 新单测（§7 明确标注未完成）。

## 5. 实测（真机，Windows / release）

### 5.1 分支：900 s → code 6 负（`--debug slg --cam-script m2realjudgeloss --time-scale 64`）

```
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudgeloss --time-scale 64
```

| 指标 | 实测 |
|---|---|
| 结果 | `PASS outcome=Some(GameOver)`，exit 0，**frames=849**（渲染帧），`shots=4` |
| 加速 | `--time-scale 64×`（**调试加速，非原版**；每渲染帧 64 个 1/60 s 子步） |
| 判定 | `code=6`（时间耗尽，#220=ON）@ **`t=900.02s` / `frame=54019`（逻辑帧）** |
| code 6 条件 | `timer_remaining=0.000000s <= 1e-4` → **true** |
| 胜负位 | `win=Some(false)`（`ctx+12684=0`） |
| 收尾 | `finish_elapsed > 0.60` → `收尾完成 → GameOver（code=6）` |
| `outcome` | `Some(GameOver)` |
| `victory_write` | **`None`**（失败不产生结果写回包） |
| 存活 | AW 6/6、**EF 12/13**（MU201 被真实武器击毁，其余 12 个因压制不流血） |
| 占位计数 | `shots(aw/ef)=0/0`、`ef_destroyed_by_aw=1`（= 只有真实的 MU201）、`aw_lost=0` ⇒ **双方占位伤害恒 0** |
| MU101 | hp=1895 alive=true（被 WE670 命中 9 次 ×345；MU201 死后停止还击） |
| 墙钟 | 18.9 s（64×）/ 15.2 s（32×，见 §5.2 取证跑） |

日志原文（节选）：

```
[SLG] [SLG-REALJUDGE] 占位伤害已压制（调试；非原版）：双方 M1 占位开火/伤害全部归零 …
[SLG] [M1 开发占位] mp01_1_1.tbl 判定 code=6（时间耗尽（#220=ON，ctx+64 <= 0.0001））@t=900.02s frame=54019 → 0.6s 收尾
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → GameOver（code=6）
[SLG-REALJUDGE-LOSS] m2realjudgeloss：失败分支真机取证（docs/252）｜code 判定条件 ctx+64<=1e-4：timer_remaining=0.000000s → true｜
 win 位 ctx+12684=Some(false)｜victory_write=None｜12 个非 MU201 的 EF 存活=12｜MU103 alive=true｜MU101 hp=1895 alive=true｜
 占位伤害=**已压制（调试；非原版）**｜time_scale=64
[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=849 shots=4（payload=0x0111 auto=confirm expect=gameover）
```

### 5.2 截图（`GA_SHOT_DIR`）+ 目视结论（`--time-scale 32` 跑，5 张齐全）

`--time-scale 32` ⇒ frames=1694、wall 15.2 s、`shots=5`（64× 时 0.6 s 收尾落在同一渲染帧，
`05_finished` 的请求会被 `pending_shot` 吞掉 → 只有 4 张；这是既有截图队列行为，非本轮改动）。

目视（`read_image`）结论：

* `slg_0111_04_verdict.png`：面板 `真实战斗 + 真实判定 · 非原版完整战斗 · 单舰子集` /
  `MU101↔MU201 真实子集 ｜ 占位伤害已压制（调试）｜ judge 不冻结` /
  **`判定 code=6 （负） · 收尾 0.50/0.60s · 胜位 ctx+12684=0`**；右上计时 **`000:00.00`**；
  `MU101 HP 1895/5000 ← WE670 −345（f=3120）`、`WE670：发弹 27 · 命中 9 · 345/发`；
  `观战结束 · judge 接管（不恢复快照/不回 M1）`。
* `slg_0111_05_finished.png`：同上但 **`收尾 0.60/0.60s`**（收尾真正走满）；
  其余数字一致（`code=6`、`（负）`、`胜位 ctx+12684=0`、`000:00.00`）。

⇒ HUD 显示的是**真实的负**（code/win 都来自 judge，不是写死的文案），且收尾 0.60 s 真走完。

### 5.3 `--debug adv-slg --realjudge --loss`（真实存档 → 真结算 → GameOver）

**已实跑**（2026-12-24 16:0x，见 §10.2）：`--loss` → `debug_load_m2realjudgeloss` →
900 s → code 6 → GameOver → `ReturnToTitle` / `title_requested`，5 条失败分支断言
（`loss_code6`、`loss_type17_gameover`、`loss_no_victory_write`、`loss_save_blob_unchanged`
（92 B blob FNV-1a 指纹 + blob[19]/[21]）、`loss_no_chapter_jump`）**全部 ✅**，exit 0。

**但 `--time-scale 64`（§8 原命令）在本机上会假 FAIL**：64× 下「判 code 6 + 0.6 s 收尾 + 出栈」
落在**同一个渲染帧**内，`AdvSlgProbe` 观察不到 `last_code`（详见 §10.3）。改用 **32×** 后 6/6 通过。

## 6. 回归

### 6.1 实测（关机前最后补跑，均在本轮最终 release 二进制上）

| 项 | 结果 |
|---|---|
| `cargo test -p desktop --bin desktop` | **1823 passed / 0 failed / 10 ignored**（与 docs/251 基线一致；本轮**新增单测 0 条**，见 §7.2） |
| 默认 0111 五图（`--debug slg --payload 0x0111 --auto confirm`） | **PASS outcome=Some(Advance) frames=857 shots=5**；五图哈希全同基线（§6.2） |

（第一次跑默认局时窗口初始化失败 exit=-1、0 张图；原样重跑 exit=0 → 属环境瞬态，非代码回归。）

### 6.2 默认局五图哈希

| 图 | SHA256 前 8 | 基线 |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EB` | `E66A19EB` ✅ |
| `slg_0111_02_after_command.png` | `458F308A` | `458F308A` ✅ |
| `slg_0111_03_mid.png` | `3BA4AE06` | `3BA4AE06` ✅ |
| `slg_0111_04_verdict.png` | `8142111D` | `8142111D` ✅ |
| `slg_0111_05_finished.png` | `37434A59` | `37434A59` ✅ |

### 6.3 未复跑（待下次）

`m2heavy` 18 图、`--slg-preview`、`m2efduel`、`--debug adv-slg`（默认与 `--realjudge`）、
`cargo check --no-default-features`、`tools/verify/check_slg_gate.py` 8/8 —— **本轮没跑**。

**为什么预期不变（论证，非实测）**：`n = if suppressed {0} else {len}`；`suppressed`
只有 loss 路线为 `true`；`render.rs` 的分叉只在 `real_judge && suppressed`；
`debug_set_time_scale` 的移位只影响 `--time-scale != 1` 的调用（默认 1，S 层未变）；
`advslg` 的 loss 分支全部 `if self.loss` / `if opts.loss` 门控（默认 false）。

## 7. 限制与完成度（诚实清单）

### 7.1 已完成（真机验证）

- [x] `--cam-script m2realjudgeloss` 开关（显式、可关闭、日志明写，默认关闭）。
- [x] 900 s 走满 → **code 6 负**（`timer<=1e-4`、`win=false`）；0.6 s 收尾走满。
- [x] 失败 **不产生** `victory_write`（`None`）；`ef_destroyed_by_aw=1`、`aw_lost=0`、`shots=0/0`。
- [x] 截图 5 张 + `read_image` 目视（`code=6 (负)`、`收尾 0.60/0.60s`、`ctx+12684=0`、计时 0）。
- [x] `--time-scale` 真机生效（修 docs/251 的时序 bug）；语义仍是「每渲染帧 N 个 1/60 s 子步」。
- [x] `cargo check -p desktop` 0 error。
- [x] 本文档。

### 7.2 未完成（下次优先）

- [x] **单测**：**5 条已写并全绿**（§10.1；原计划 6 条，`--time-scale` 不变量由既有
  `time_scale_only_applies_to_realjudge_and_runs_n_substeps_per_frame` 覆盖，不重复）。
  覆盖面 = 开关语义互斥 / 双方占位伤害恒 0（带"不压制就真开火"的对照） / 真实子集照常打 /
  judge 不冻结（对照 preview 结束后冻结） / code 6 → 负 → 无 `victory_write`。
- [x] **`--debug adv-slg --realjudge --loss` 真机取证**（§5.3 / §10.2）：6/6 断言、exit 0、
  5 张截图目视；**`--time-scale 64` 会假 FAIL（观测窗缺陷，§10.3），实际用 32×**。
- [x] 回归（§6.4 / §10.4）：默认局五图 / `m2heavy` 18 图同哈希、`--slg-preview`、`m2efduel`、
  `--debug adv-slg`（默认 + `--realjudge` + `--realjudge --loss`）、`m2realjudge`、
  `m2realjudgeloss` 全部复跑；`cargo test` 1828 passed / 0 failed / 10 ignored；
  `cargo check --no-default-features` 通过；`check_slg_gate.py` 8/8。
- [ ] **MU101 先死 → 立即负**（docs/250 §5.2 隐藏风险）：**未验证**。原因不是「代价太大」而是
  **M1 根本没有这条规则**：原版 `sub_482480`（RMenu 刷新时当前指令单位句柄失效）会置
  `ctx+12672=1` → 0.6 s 后带 `ctx+8==-1` 结算成负；M1 的 `12672` 武装语义是整个 **U1**
  （docs/250 §7 U1 / docs/251 R5）未闭合的部分。本轮 loss 跑里 MU101 活到了最后（hp=1895），
  所以这条分支**连数据都没采集到**。**不伪造**：留作 U1 未闭合项。
- [ ] 原版 **type 17 场景**仍未接（M1 占位走 `Exit4Policy` 回标题/干净退出）——与 docs/250 §4.3 一致。
- [ ] `--time-scale` 上限仍是 64（本次够用：849 渲染帧 / 18.9 s），未放宽。

### 7.3 本轮的诚实边界

- `m2realjudgeloss` 的**占位压制是调试行为，不是原版**：原版不会关闭占位规则。
  它只用来把 code 6 分支跑出来，**不能被引用成「原版真实战斗 900 s 就会输」**。
- 12 个 EF 的「不流血」是**压制占位**的结果，不是真实规则（docs/250 §5.2 的原始结论：
  真实规则下它们本来就不流血）。
- 时间加速（32×/64×）**非原版**；结论数字按 `battle_elapsed` / 逻辑帧记（900.02 s / 54019）。
- `05_finished` 在 64× 下会丢（0.6 s 收尾落在同一渲染帧、截图队列被占）；32× 才齐 5 张。
  这是既有队列行为，未改。

## 8. 复现命令

```powershell
# ① 900 s → code 6 负（沙箱；默认 expect=gameover；**调试加速，非原版**）
$env:GA_SHOT_DIR="target\slg_loss"
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudgeloss --time-scale 64
# 想拿齐 5 张截图用 32×（0.6 s 收尾才跨渲染帧）：
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudgeloss --time-scale 32

# ② 真实存档 → 真结算 → GameOver → type 17（**本次未跑，下次优先**）
target\release\desktop.exe --debug adv-slg --realjudge --loss --time-scale 32
# ↑ 32× 必须：64× 会把「判 code 6 + 0.6s 收尾 + SLG 出栈」压进同一个渲染帧，
#   探针看不到 last_code → 假 FAIL（见 §10.3）。32× 下 6/6 断言通过。

# ③ 对照：不带开关的 m2realjudge 仍是 51 s code 1（docs/251）
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudge
```

## 9. 产物

```
target\release\desktop.exe
  mtime  = 2026-12-24 12:27:07 (+09:00)  ← 以仓内最终二进制为准（12:25:04 是子代理中途构建，已被覆盖）
  size   = 10823680 bytes
  SHA256 = 14994B3912D798806B2711CC5A2B3BF0C873F141E0F5F67A460B07BBEBC82C3B
```

构建：`cargo build --release --offline -p desktop`（30.23 s，0 error）。
该二进制上实测：§5.1（900 s → code 6 → GameOver）、§5.2（32×/64× 截图）、§6.1–6.2（单测 + 五图哈希）。

> 注：本文件里 §5.1 的 900 s 实测与 §5.2 的截图取自同一套代码的**前一次** release 构建
> （12:0x，仅 adv-slg 侧后续有增量改动，不影响 `--debug slg` 沙箱路径）；最终 §6 回归是在上面
> 这个 12:27:07 二进制上跑的（`build_release.ps1` 最终产物；子代理自己那次 12:25:04 / `AA38E30F…` 的构建已被覆盖，仅作历史）。

未 commit（本次因**用户关机时限**提前收尾；`git status` 只剩一行测试字面量补字段：
`apps/desktop/src/modes/debug/slg.rs` 的 `M2ApproachSnapshot { suppress_placeholder_damage: false }`
—— 没有它 `cargo test` 编译不过，**必须保留**）。

---

## 9. 主代理最终复验（2026-12-24 12:27，关机前收尾）

最终 release：`target\release\desktop.exe`，2026-12-24 **12:27:07**，**10,823,680 B**，
SHA256 `14994B3912D798806B2711CC5A2B3BF0C873F141E0F5F67A460B07BBEBC82C3B`。

| 命令 | 结果 |
|---|---|
| `--debug slg --payload 0x0111 --auto confirm --expect advance` | exit 0；**默认五图哈希不变** `E66A19EB / 458F308A / 3BA4AE06 / 8142111D / 37434A59` |
| `--debug slg --payload 0x0111 --cam-script m2realjudgeloss --time-scale 64 --auto confirm --expect gameover` | exit 0；**PASS outcome=Some(GameOver)** frames=849；`last_code=Some(6) win=Some(false)`、`timer剩=0.000s/初900s`、`finish_elapsed=0.600s`、`ticks=54019` |

`read_image` 目视（`_tmp/slg_shots_252b/realloss/slg_0111_04_verdict.png`）：
`判定：code=6（负）· 收尾 0.60/0.60s · 胜位 ctx+12684=0`，右上计时 `000:00.00`，
第 2 行明写 `占位伤害已压制（调试）`。

### 9.1 仍未闭合（下次第一件事）
1. **单测 0 条**（本分支是硬缺口）。
2. `--debug adv-slg --realjudge --loss` 真机未跑（代码已接好）。
3. `m2heavy` 18 图与 `--debug adv-slg` 默认路线未在最终 exe 上复跑（只复跑了默认五图 + realloss）。
4. MU101 先死 → 立即负 属 U1（M1 没有 `sub_482480` → `12672` 这条规则），未验证。
5. 900s 分支的结论数字全部在 `--time-scale 64` 下取得（**加速属调试，非原版**；每渲染帧 64 个
   1/60s 子步、每子步 dt 不变，故 `battle_elapsed`/`code_frame` 是真实逻辑时间）。

---

## 10. 补充验证（2026-12-24 15:45–16:45，收口 §9.1 的前两项硬缺口）

> **本轮只改测试文件**：`apps/desktop/src/modes/slg/tests/mod.rs` 末尾追加 5 条
> `#[cfg(feature = "debug-tools")]` 单测（+347 行）。**没有改任何生产代码**（`scene.rs` /
> `render.rs` / `debug/*` / `adv/mod.rs` 一行未动），因此 release 二进制不变
> （仍 **12:27:07 / 10,823,680 B / `14994B39…`**，与 §9 同一个 exe），下面所有真机结论都出自它。
> 全程**零真实键鼠**（无 `SetCursorPos` / `mouse_event` / `keybd_event` / `PostMessage`；
> 真机只跑命令行 + 进程内 `InputEvent` 注入，单测直接调夹具）。

### 10.1 单测：0 → 5 条（§9.1 硬缺口 1）

位置：`apps/desktop/src/modes/slg/tests/mod.rs` §18（文件末尾，真数据走既有 `start_real(0x0111)`）。

| 测试名 | 断言要点（逐条） |
|---|---|
| `m2realjudgeloss_switch_flags_are_isolated_from_other_routes` | ① 默认局 `real_judge=false` + `suppressed=false` + 无夹具；② `debug_m2realjudge_setup()` → `real_judge=true`、**`suppressed=false`**、`snapshot.suppress_placeholder_damage=false`、日志有 `[SLG-REALJUDGE]` 且**无**「占位伤害已压制」；③ `debug_m2realjudge_loss_setup()` → 两者均 true、`awaiting_order()` 仍 true、`preview_demo_enabled()` true、`snapshot.real_judge && snapshot.suppress_placeholder_damage`、日志含「占位伤害已压制（调试；非原版）」；④ `m2heavy` / `m2heavy_preview` → 两者均 false 且无该横幅。 |
| `m2realjudgeloss_zeroes_placeholder_shots_on_both_sides_while_control_route_fires` | **对照**（`m2realjudge`，不压制）300 帧：`shots(aw/ef)=39/17`、`ef_destroyed_by_aw=5`、存活 (4,8) → 证明后面的 0 不是空洞；**loss 路线**同样 300 帧，**逐帧**断言 `shots_fired()==(0,0)`、`ef_destroyed_by_aw==0`、`aw_lost==0`（存活 AW==6），末帧双方一人未损 `(6,13)`、无 `code`、`busy()` 且 `take_outcome()==None`。 |
| `m2realjudgeloss_keeps_real_mu101_mu201_subset_fighting_while_others_untouched` | 跑到真实首命中（实测第 **1678** 帧；WE670 首次发弹 = 第 **1514** 帧）：`we670_shots_spawned=6>0`、`MU201 HP 29685/30000`（真掉血）、`MU101 掉血 ⇔ WE670 命中数>0` 一致；**其余 17 个单位 HP/alive/max_hp 逐字节不变**、`aw_lost=0`、逐帧 `shots=(0,0)`、`ef_destroyed=0`、`code=None`。 |
| `m2realjudgeloss_judge_keeps_running_while_preview_route_freezes_after_finished` | loss 逐帧（180 帧）：`battle_elapsed` **严格增**、`timer_remaining` **严格降**、`code=None`，且「初始计时−剩余 == battle_elapsed」（2e-2 容差）；**对照 preview**（`debug_m2heavy_preview_setup`）：`preview_finished` 后 `battle_elapsed` / `frame` / `timer` **三者 0 变化**（120 帧），`last_code=None`、`victory_write=None`。 |
| `m2realjudgeloss_code6_defeat_has_no_victory_write` | 60 帧后 `force_timer_for_test(0)` → `code=6`、`win_bit=Some(false)`、13 个 EF 全在（`#200` 不成立）、`shots=(0,0)`、`ef_destroyed=0`；0.6 s 收尾（≥30 帧）→ `outcome=Some(GameOver)`；`victory_write()==None`、`is_finished()`、日志含 `code=6`+`收尾完成`。 |

**诚实边界（不硬凑）**

* 第 5 条用**既有测试钩子** `force_timer_for_test(0)` 把 `ctx+64` 直接拨到 0（只改这一个字段，
  不改单位/规则/判定顺序，与既有 `timeout_with_220_on_gives_code6_gameover_while_flagship_alive`
  同款）。**没跑满 900 s**——真机把 900 s 走满的那次取证仍在 §5.1（`code=6 @t=900.02s
  frame=54019`）；单测按 1/60 跑满 54000 帧在 debug profile 下约 3 分钟，不放进来。
* 第 4 条的 preview 对照用 `set_unit_hp_for_test("MU201", 1)` 把 MU201 压到 1 HP，只为把
  「跑到 `preview_finished`」从 ~3300 帧压到 **1859 帧**（`set_unit_hp_for_test` 是 docs/224
  既有钩子；**不改火控/伤害公式/判定**，只让首个真实命中直接击毁）。冻结判据本身与 HP 无关。
* 第 2 条的对照跑同时给出「不压制时占位会真的打死 AW/EF」（5 s 内 2 个 AW + 5 个 EF 阵亡），
  所以 loss 路线的 `(6,13)` 是"压制生效"而不是"没人开火"。

耗时：5 条合计 **17.7 s**（debug profile，`--test-threads=1`）。

### 10.2 `--debug adv-slg --realjudge --loss`（§9.1 硬缺口 2）

```powershell
$env:GA_SHOT_DIR="D:\ga_remake\_tmp\slg_shots_252C\advslg_loss32"
target\release\desktop.exe --debug adv-slg --realjudge --loss --time-scale 32
```

结果：**exit 0；断言 6/6 通过（1 条既有 + 5 条失败分支）；帧数 3256；截图 5 张；wall 32.6 s。**

| # | 断言 | 实测（日志原文节选） | 结论 |
|---|---|---|---|
| — | `slg_waiting_state` | `table=mp01_1_1.tbl awaiting=true frame=0 timer=900.000s AW=6/6 EF=13/13 MU201.hp=Some(30000)` | ✅ |
| 1 | `loss_code6` | 在屏 `code=Some(6)` `win=Some(false)` @ `battle_elapsed=900.003s`；`判定 code=6（时间耗尽（#220=ON，ctx+64 <= 0.0001））@t=900.00s frame=90886` | ✅ `ctx+64<=1e-4` 成立 |
| 2 | `loss_type17_gameover` | `title_requested=true exiting=false`；`→ type 17（gameover）：… 暂按 \Exit(4) 的回标题策略交还宿主（ReturnToTitle → 回标题）` | ✅（**M1 占位策略，非原版 type 17 场景**） |
| 3 | `loss_no_victory_write` | `victory_write=false` | ✅ 失败不写 `P+0x27C/P+0x2DC/P+0xCC98` |
| 4 | `loss_save_blob_unchanged` | 92 B blob FNV-1a 指纹 `0x11d1b004f84e16d5 → 0x11d1b004f84e16d5`；`blob[19] 0→0`、`blob[21] 0→0` | ✅ 逐字节不变 |
| 5 | `loss_no_chapter_jump` | 跳转台账含 `IDS0104`=**false**；`script=9998.scn` | ✅ 不跳章 |

**截图 + `read_image` 目视**（`_tmp\slg_shots_252C\advslg_loss32\`）：

| 图 | 目视结论 |
|---|---|
| `advslg_slot0_03_realjudge_loss_combat.png` | HUD：「真实战斗 + 真实判定 · 非原版完整战斗 · 单舰子集」/「MU101↔MU201 真实子集 ｜ **占位伤害已压制（调试）** ｜ judge 不冻结」/「真实判定中 f=128 · 计时刻 898.7s · **EF 存活 13/13**」（不压制时同一时点 12 个 EF 早该开始掉）；右上 `014:58.71`。 |
| `advslg_slot0_04_realjudge_loss_verdict.png` | **「判定 code=6 （负） · 收尾 0.47/0.60s · 胜位 ctx+12684=0」**，右上 `000:00.00`；`MU101 HP 3875/5000 ← WE670 −225（f=2898）`、`WE670：发弹 12 · 命中 5`。 |
| `advslg_slot0_05_realjudge_loss_gameover.png` | **已回到 ADV 场景**：`9998.scn` 的「巡洋舰·舰桥」长舰桥画面（名条 `巡洋舰·舰桥`），SLG 已出栈、无失败面板残留。 |

**两条必须写清的观察（不属本轮改动，交主控判断）**

1. **MU101 掉血与 sandbox 不同**：本跑 `MU101 HP 3875/5000`、WE670 `发弹 12 · 命中 5`，
   与 sandbox（`hp=1895`、`27 发 9 中`、`345/发`，§5.1）不同。原因是 adv-slg 走**真实存档**
   （角色成长/系数字段来自 `ga01.sav`）且 dt 是**真实墙钟**（`frame=90886` vs 固定 1/60 的 54019），
   不是回归。`code=6`/`win=false`/`victory_write=None` 三条结论与路径无关。
2. **HUD 文案硬编码**：`render.rs:642` 把 `WE670：… 345/发（15 发击毁 MU101）` 写死，而同一屏
   `← WE670 −225` 是**真实** `last_dmg`；本例两者不一致（P3 观感问题，仅 debug 面板，未改）。

### 10.3 发现：`--time-scale 64` 会让 `--loss` **假 FAIL**（观测窗缺陷，非生产语义）

用 §8 原命令 `--debug adv-slg --realjudge --loss --time-scale 64` 跑，**exit 1**：

```
[SLG] 判定 code=6（时间耗尽（#220=ON，ctx+64 <= 0.0001））@t=900.02s frame=60260 → 0.6s 收尾
[SLG] 收尾完成 → GameOver（code=6）
[SLG] → type 17（gameover）：… ReturnToTitle → 回标题
[adv-slg] FAIL: m2realjudgeloss：SLG 在判出前出栈（未形成失败结算）
[adv-slg] 断言 1/1 通过；帧数 1285；截图 3 张；最终阶段 RealJudgeRunning
```

**根因（代码级）**：`advslg.rs` 的 `Phase::RealJudgeRunning` loss 分支要求
「先观察到 `o.last_code == Some(6)`，再等价地看到出栈」，判据是
`if !o.slg_present && self.observed_code.is_none() → Fail`。而 64× 下一次
`AdvScene::tick` 里会连跑 **64 个 1/60 s 子步**：判 code 6 之后只需 **37 子步**（0.6 s）就
`finalize` → `apply_slg_outcome` → SLG 出栈，**全部发生在同一个渲染帧**，所以
`debug_slg_probe()` 永远取不到 `slg_present=true && last_code=Some(6)` 的那一帧 →
`observed_code` 恒 None → 走进 `!o.slg_present` 的 Fail 分支。

**证据**：生产语义完全正确（日志里 code 6 / GameOver / type 17 / 回 ADV 一行不缺、存档未写），
只是**调试壳的观察窗太粗**。32× 时 0.6 s 收尾跨 2 个渲染帧，`code 6` 能落在屏幕上 → 6/6 通过。

**候选修法（未改代码，交主控定）**：

* A（最小）：`--loss` 路线把 `--time-scale` 上限夹到 **32** 并打一行明写日志；或直接把 §8 命令
  改成 32×（本轮文档已改）。
* B（更稳）：`AdvScene::apply_slg_outcome` 时把 `slg.last_code()/win_bit()` 记进一个
  `debug-tools` 只读字段，`AdvSlgProbe` 暴露成 `last_code_on_exit`，loss 分支用它兜底
  —— 断言仍严格比 `Some(6)/Some(false)`，不放松。
* **不能**做的：把该 Fail 删掉或改成"没观察到也算过"（那等于放弃取证）。

### 10.4 回归（都在同一个 release exe 上复跑）

| 命令 | 结果 |
|---|---|
| `--debug slg --payload 0x0111 --auto confirm` | exit 0；**frames=857 shots=5**；五图哈希 `E66A19EB / 458F308A / 3BA4AE06 / 8142111D / 37434A59` **与基线逐张相同** |
| `--debug slg --payload 0x0111 --cam-script m2heavy --auto confirm --expect gameover` | exit 0；frames=3309 shots=18；**18/18 与 `_tmp\slg_shots_246\m2heavy\` 逐张同哈希**（`E66A19EB / 42DF42E9 / 46BD00F1 / C4FFACF1 / 02506AE9 / 1A855839 / C3948A2F / B6467CB2 / 83C06E43 / 5C53E3DB / A9D00106 / 73EE6774 / F8A8616D / 8CB5EA67 / A53B4945 / E63D7B19 / 67059759 / 5049DB2D`） |
| `--slg-preview`（+`GA_PREVIEW_AUTO_CONFIRM=1`） | exit 0；`PREVIEW ENDED: MU201 destroyed … MU101 hp=1895 … WE670 fired=27 hits=9 … frame=3270 battle_elapsed=54.374s`（与 docs/251 一致） |
| `--slg-preview`（**不带**该 env） | 按设计**等真人 Esc/关窗** → `--max-frames 200000` 后 FAIL（docs/239 §4.2 已写明；不是回归） |
| `--debug slg --payload 0x0111 --cam-script m2efduel --auto confirm --expect any --max-frames 12000` | exit 0；`PREVIEW ENDED: MU101 destroyed … WE670 fired=60 hits=15 lastDmg=Some(345) … frames=7763`（docs/246 基线一致；默认 3600 上限的"假 FAIL"是 docs/246 已知项） |
| `--debug slg --payload 0x0111 --cam-script m2realjudge` | exit 0；frames=3128 shots=5；**code 1 → Advance**（docs/251 语义不变） |
| `--debug slg --payload 0x0111 --cam-script m2realjudgeloss --time-scale 64` | exit 0；frames=849 shots=4；`code=6 @t=900.02s frame=54019`、`win=Some(false)`、`victory_write=None`、12 个非 MU201 的 EF 存活、MU101 hp=1895 —— 与 §5.1 逐项一致 |
| `--debug adv-slg`（默认） | exit 0；**7/7**；frames=6357；截图 7 张；M 预览→返回 M1→`0140.scn` |
| `--debug adv-slg --realjudge` | exit 0；**5/5**；frames=4360；`code=Some(1) win=Some(true) @31.615s` → 真回写 → `0140.scn` 跳章 |
| `--debug adv-slg --realjudge --loss --time-scale 32` | exit 0；**6/6**；frames=3256（§10.2） |
| `cargo test -p desktop --bin desktop` | **1828 passed / 0 failed / 10 ignored**（基线 1823 → **+5 全绿**；141.67 s） |
| `cargo check -p desktop --no-default-features` | **0 error**（仅既有 warning；7.47 s） |
| `python tools/verify/check_slg_gate.py` | **8/8 PASS**（含 `behavior_evidence`）。注：控制台是 GBK 时最后一行 `✅` 会抛 `UnicodeEncodeError` 使 exit=1，**加 `PYTHONIOENCODING=utf-8` 即 exit 0**；8 个门本身全 PASS，与本次改动无关（测试文件只**追加在末尾**，既有行号零漂移，台账无需重钉）。 |
