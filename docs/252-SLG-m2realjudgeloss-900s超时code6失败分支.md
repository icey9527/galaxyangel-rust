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

**本次未实跑（关机时限）**。代码路径已接好（`--loss` → `debug_load_m2realjudgeloss` →
900 s → code 6 → GameOver → `ReturnToTitle` / `title_requested`），并新增 5 条断言：
`loss_code6`、`loss_type17_gameover`、`loss_no_victory_write`、`loss_save_blob_unchanged`
（92 B blob FNV-1a 指纹 + blob[19]/[21]）、`loss_no_chapter_jump`。
**未经真机验证 = 未完成**，下次优先跑它（命令见 §7）。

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

- [ ] **单测**（原计划 6 条）：开关语义（on/off/与其它 cam-script 互斥）、压制后双方占位伤害为 0、
  code 6 条件、失败无 `victory_write`、`outcome=GameOver`、`--time-scale` 不变量。
  **全部未写** —— 本工作树目前**没有**新增任何单测。
- [ ] **`--debug adv-slg --realjudge --loss` 真机取证**（§5.3）：真实存档 → 900 s → code 6 →
  GameOver → type 17 → **blob 逐字节不变** + `victory_write=None` 的可执行证据。
  命令：`target\release\desktop.exe --debug adv-slg --realjudge --loss --time-scale 64`
  （默认 `max_frames=20000`，64× 约需 850 帧 + ADV 阶段，够用）。
- [ ] 回归五项（§6）—— **一个都没复跑**，因此「默认局与旧路线逐字节不变」目前只有**代码论证**。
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
target\release\desktop.exe --debug adv-slg --realjudge --loss --time-scale 64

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