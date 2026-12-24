# 251 — SLG `m2realjudge`：真实战斗 → 真实判定 → 真结算 → 跳章（路线 B 加强版）

> 改 `.rs`（`slg/scene.rs`、`slg/render.rs`、`slg/mod.rs`、`debug/slg.rs`、`debug/advslg.rs`、
> `debug/mod.rs`、`adv/mod.rs`、`slg/tests/mod.rs`）；**未 commit / 未 push**。
> 号位：写前确认 `docs/251*` **不存在**（最新为 250）→ 用 **251**，无顺延。
> 上位文档：`docs/250`（原版判定/结算链取证，结论见其 §5.2）、`docs/241`（M 键真实战斗预览，
> **冻结 judge**）、`docs/245`（预览的 `--debug adv-slg` 闭环）、`docs/237`（`m2heavy`）、
> `docs/234`（`m2gunfight`）、`docs/227`（`m2approach`）。
> **零真实键鼠**：本路线全程没有 `SetCursorPos` / `mouse_event` / `keybd_event` / `PostMessage`；
> 真机只跑 `--debug slg --cam-script m2realjudge`、`--debug adv-slg --realjudge`、单测。
> `behavior_evidence` 的 `scanned_sites_are_all_registered` 结构未变（本路线**不新增任何输入站点**：
> 装载走 debug 夹具调用，不开打任何新键；`InputEvent::Confirm` 是既有已登记站点）。

## 0. TL;DR（先看这张表）

| 问题 | 结论 | 证据 |
|---|---|---|
| 能否让真实战斗进 M1 七条判定（不冻结 judge） | **能**。新增 `real_judge` 开关，`preview` 的冻结门改成 `preview && !real_judge` | §2 / §5.1 |
| 真实战斗能不能在合理时间收敛出 **code 1** | **能，51.36 s**（`--debug slg` 沙箱）/ **31.62 s**（真实存档 `--debug adv-slg`） | §5.1 / §5.3 |
| code 1 是怎么来的（诚实拆账） | **1 个真实 + 12 个占位**：MU201 由真实 WE200/WE202 打死；其余 12 个 EF 由 M1 占位打死。**不是伪造死亡**，但 12 个的"死因"是占位规则（占位伤害 = `ceil(max_hp/所需发数)`），不是真实武器链 | §5.2 |
| 只击毁 MU201 能不能拿 code 1 | **不能**（docs/250 §5.2 正确）：`#200=ON` 要求 13 个 EF 全灭 | §5.2 |
| 900 s 超时分支（code 6） | 本路线**跑不到**（51 s 就已经全歼）。要验证"只剩 code 6"必须压制占位，本条**未做** | §7 限制 R3 |
| 真 finalize → outcome → 回写 → 跳章 | **闭环通过**：blob[19] +750 / blob[21] +6、`IDS0104` 跳章入账、`adv_ended=false busy=true` | §5.3 |
| 默认局 / 旧 debug 路线是否一行不变 | **是**：0111 五图哈希逐字节相同；preview/m2efduel 仍冻结；m2heavy/m2approach/m2gunfight 夹具语义不变 | §6 |
| 单测 | **1823 passed / 10 ignored**（基线 1812/10，**+11**，0 failed） | §6.1 |

## 1. 目标与边界

`docs/250 §5.2` 的结论是"真实数值喂原版 judge 得不到任何 code，只剩 900 s 超时 code 6 负"。
本轮要**验证这条结论在本仓库现有子集下的真实后果**，并把"真实战斗 → 真实判定 → 真结算 → 跳章"
这条链打通到可复现的命令行级别。做法（路线 B 加强版）：

- **真实战斗照常跑**：`WE200` 槽 0 机关炮、`WE202` 槽 3 中型导弹、`MU201` 槽 0 `WE670` 还击、
  真实 `489E50` 移动回转、真炮塔、真 `CEffect` / `SE`（与 `docs/241` 预览**同一套子集**）。
- **judge 不再冻结**：`battle_elapsed` / `timer` 照常累加，`M1` 七条判定（6→7→1→2→3→4→5）照常跑，
  `last_code` / `win` / `outcome` / `victory_write` 正常产生。
- **真结算**：`finalize` → `take_outcome` → `AdvScene::apply_slg_outcome` → 回写 → 跳章。
  **不拍/不恢复 `PreviewSnapshot`**（本路线没有"返回 M1 等待"这个语义）。
- **其余 17 个单位仍是 M1 占位**（5 AW + 12 EF）：占位互打、占位伤害、0.5 s 间隔；
  **占位不把 MU101/MU201 当攻击者或目标**（`real_judge_pair()` 双向排除），
  保证 `MU201` 的 HP 只被真实武器扣、`MU101` 不会被占位提前打死。
- 默认局与所有旧路线（`m2approach` / `m2gunfight` / `m2heavy` / `m2efduel` / preview / `m2key`）
  **一行不变**（§6 哈希与单测守着）。

## 2. 设计

### 2.1 语义开关：`real_judge` 与 `preview` 解耦

`M2ApproachDemo` 新增 `real_judge: bool`（`M2ApproachSnapshot` 同步加 `pub real_judge`）。
`debug_m2approach_setup_impl(gunfight, heavy, preview, real_judge)` 的**旧调用全部补第 4 参数
`false`**，新入口只有一条：

```rust
pub fn debug_m2realjudge_setup(&mut self) {
    self.debug_m2approach_setup_impl(true, true, true, true);   // gunfight + heavy + preview 皮肤 + real_judge
}
```

- `preview=true` 表示**复用预览皮肤**（`real3d` HUD 面板、`[SLG-CAM]` 取景、不画 debug 横幅）
  与 `preview_loaded` 标志；**它不再等于"冻结 judge"**。
- 冻结门改成：`preview_active = d.preview && !d.real_judge`、
  `preview_done = d.preview && !d.real_judge && d.preview_finished`。

### 2.2 `tick()` 拆成 `tick()` + `step_once(dt)`

为支持时间加速（§2.4）且**不改变任何逐帧语义**，原来一整帧的逻辑原样搬进 `step_once(dt)`：

```rust
pub fn tick(&mut self, dt: f32) {              // 外层：HUD 淡入、控制台、rat 时钟、awaiting 冻结
    if self.awaiting_order() { ... return }
    for _ in 0..self.effective_time_scale() {  // 默认 1 → 与旧代码逐字节等价
        self.step_once(dt);
        if self.finished { break }
    }
}
```

`step_once` 内部**重新计算** `preview_active`（因为 `real_judge` 只在 runtime 变），
所以 1× 时调用序列与旧 `tick` 完全一致（0111 五图哈希不变是硬证据）。

### 2.3 占位与真实子集的互斥（`real_judge_pair`）

```rust
fn real_judge_pair(&self) -> Option<(usize, usize)>   // 仅 real_judge 时 Some((MU101_idx, MU201_idx))
```

`step_units()` 里三处用它：

1. **占位攻击者跳过这一对**（`MU101` 不下 M1 占位令、`MU201` 也不下）。
2. **占位选目标跳过这一对**（`nearest_living_enemy` 排除）。
3. **继承的 `target_mu` 若指向这一对 → 重选最近存活敌人（仍避开）**，选不到就 `continue` 并清 `target_mu`
   （避免"占位打 MU101"这种污染）。

`debug_m2approach_step()`（真实子集）之后：旧路线 `return`，realjudge `if !real_judge { return; }` 继续跑占位循环。

### 2.4 `--time-scale N`：**N 个 1/60 s 子步骤**（不是把 dt 乘 N）

- 字段 `real_judge_time_scale: u32`（默认 1）、`const MAX_TIME_SCALE: u32 = 64`（`slg/mod.rs` 导出）。
- `effective_time_scale()` 只在 `real_judge` 时返回设置值，否则恒 1。
- `debug_set_time_scale(n)`：非本路线 / `n == 0` / `n > 64` → `Err`，**不改状态**。
- **每子步 dt 不变**（16 帧 dt 环 / 0.16 s 钳位 / 冷却 / judge 逐子步与 1× 完全一致），
  所以加速只改变"一渲染帧走几逻辑帧"，不改变单步物理/判定。§6.1 有解析判据的单测。

### 2.5 输入语义（不开新键）

| 输入 | realjudge 行为 | 旧路线 |
|---|---|---|
| `Confirm`（Enter / 左键）awaiting | 启动真实子集 + **继续**走"全军攻击"占位下令（旧路线 `return`） | 不变 |
| `Confirm` / `Click` 非 awaiting | **直接忽略**（不重开、不 finalize 二次） | 不变 |
| `SlgKey(0x08)` Backspace | **拒绝**并记日志（本路线无"返回 M1"语义） | preview 返回键 |
| `Esc` / `Cancel` | 等待态仍是"不下令开打"（M1 GameOver 占位），装载后忽略 | 不变 |

`debug_preview_return()` 开头也加了 realjudge 拒绝兜底（防止任何路径误回 M1）。

### 2.6 观测面

- `[SLG-REALJUDGE]` 横幅（长期有效，写明"不冻结 judge / 其余 17 单位占位 / code 1 需要 13 EF 全灭"）。
- `[SLG-REALJUDGE-SUMMARY]`：`ticks` / `battle_elapsed` / `timer剩` / `preview_finished` /
  `last_code` / `win` / `code_frame` / `finish_elapsed` / `outcome` / `finished` / `victory_write` /
  存活数 / `ef_destroyed_by_aw` / `aw_lost` / `shots` / `time_scale`。
- `[SLG-REALJUDGE-WRITEBACK]`：`count` / `arrA..F` / `score_total` / `kill_total`。
- `SlgScene::win_bit()`（= `ctx+12684` 的等价物，原版是独立位、M1 用 `code<=5` 推断）。

## 3. 与 `docs/250 §5.2` 的对照

| docs/250 §5.2 的说法 | 本轮实测 | 是否一致 |
|---|---|---|
| "只击毁 MU201 拿不到 code 1（`#200=ON` 要 13 EF 全灭）" | **一致**。MU201 阵亡**当帧**才 EF=0 → code 1；若压制占位则 EF 只少 1 个，永远到不了 0 | ✅ |
| "其余 12 个 EF 无真实 HP 下降" | **前提部分成立**：真实规则确实不碰它们；但**M1 占位会碰**（占位伤害 = `ceil(max_hp/所需发数)`）。所以本路线的 12 个是被占位打死的 | ⚠ 需拆账（§5.2） |
| "真实数值喂原版 judge 得不到 code 1–5，只剩 900 s code 6" | **在本路线不成立**：51.36 s 就收敛出 code 1。原因是占位把 12 个 EF 清得比 MU101 打完 MU201 更快 | ⚠ 结论被绕过（诚实记录 §5.2） |
| "`code<=5` 判胜是 M1 的等价推断（原版 `ctx+12684` 独立位）" | **一致**，且 `win_bit()` 实测 `Some(true)` ↔ `code<=5` | ✅ |
| "U1（`ctx+12672` 武装时机）未闭合" | **仍未闭合**（本路线没碰它） | ✅ 如实保留 |

**要点**：`docs/250 §5.2` 的取证结论本身没错（真实规则下确实只有 MU201 掉血），
但它描述的是"**真实规则全量接管**"的场景。本轮 `m2realjudge` 明确**只让 MU101↔MU201 一对走真实**、
其余 17 个仍走 M1 占位 —— 于是 code 1 变成了"1 真实 + 12 占位"的混合结果。
这条边界在 `[SLG-REALJUDGE]` 横幅、SUMMARY、本文 §5.2 三处都写明，
**不许把它当成"真实战斗赢了一整场"**。

## 4. 代码改动清单

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | `M2ApproachDemo.real_judge` / `M2ApproachSnapshot.real_judge`；`debug_m2approach_setup_impl` 加第 4 参数（旧调用补 `false`）；`debug_m2realjudge_setup()`；`tick()` 拆出 `step_once(dt)`；冻结门加 `&& !real_judge`；`real_judge_pair()` + `nearest_living_enemy` / `step_units` / `issue_all_attack` / `handle` / `handle_slg_key` / `debug_preview_return` 的 realjudge 分支；preview 结束判定处"只置 `preview_finished` 不结算"；`debug_m2approach_summary()` 的 realjudge 段；`win_bit()` / `real_judge_demo_enabled()` / `time_scale()` / `debug_set_time_scale()` / `MAX_TIME_SCALE` |
| `apps/desktop/src/modes/slg/render.rs` | `build_real_hud` 的预览面板按 realjudge 分叉（判定 code / 收尾 / 胜位）；`real_judge=false` 时字符串逐字节不变 |
| `apps/desktop/src/modes/slg/mod.rs` | 导出 `pub(crate) use scene::MAX_TIME_SCALE;` |
| `apps/desktop/src/modes/debug/slg.rs` | `Sandbox.time_scale`；`parse()` 白名单加 `--time-scale` / cam-script 加 `m2realjudge`（含互斥与范围校验）；`run` / `sandbox_run` 透传；frame 3 的 `m2realjudge` 分支（`debug_set_time_scale` + `debug_m2realjudge_setup` + `debug_m2approach_view`） |
| `apps/desktop/src/modes/debug/advslg.rs` | `Opts.realjudge` / `Opts.time_scale`；`--realjudge` 与 `--no-m`/`--interrupt-frames` 互斥；`Cmd::LoadRealJudge`；`Phase::RealJudgeLoaded` / `RealJudgeRunning`；在屏抓 `observed_code` / `observed_win` / `observed_elapsed`；`AdvSlgProbe` 加 `win` / `finished` |
| `apps/desktop/src/modes/debug/mod.rs` | `DebugCmd::AdvSlg { realjudge, time_scale }`；`DebugCmd::SlgSandbox { time_scale }`；帮助节加 `m2realjudge` / `--time-scale` / `--realjudge` |
| `apps/desktop/src/modes/adv/mod.rs` | `AdvSlgProbe.win` / `.finished` 填充；`debug_load_m2realjudge(time_scale)`（唯一 debug 装载入口，只调夹具不改玩家键） |
| `apps/desktop/src/modes/slg/tests/mod.rs` | 第 17 节：8 个 realjudge 单测（§6.1） |

## 5. 实测（真机，Windows / release）

### 5.1 分支 a：跑满 → 真实判定收敛（`--debug slg --cam-script m2realjudge`）

```
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudge
```

（`auto=confirm` / `expect=advance` 为默认值；`--max-frames` 默认 3600 够用，本路线未指定。）

| 指标 | 实测 |
|---|---|
| 结果 | `PASS outcome=Some(Advance)`，exit 0，`frames=3128` |
| 判定 | `code=1`（全歼敌军舰队，#200：敌方存活数 == 0）@ `t=51.36 s` / `frame=3089` |
| 收尾 | `finish_elapsed=0.600 s` → `Advance` |
| `battle_elapsed` | `51.358 s`（**不冻结**，preview 会停在这里） |
| M1 计时 | `848.654 s / 900 s`（掉了 51.35 s） |
| `preview_finished` | `false`（判定先发生，观战结束逻辑没机会跑） |
| `win` | `Some(true)`（= `ctx+12684` 等价位） |
| `victory_write` | `Some`：`count=7 arrA=[10,7,1,0,1,0,0,0] arrC=[7,6,0,…] arrD=[700,600,…] arrE=[175,150,…] arrF=[875,750,…] score_total=750 kill_total=6` |
| 存活 | `AW 4/6`、`EF 0/13`；`ef_destroyed_by_aw=13`、`aw_lost=2`、`shots(aw/ef)=88/18` |
| `time_scale` | `1`（未加速） |

### 5.2 诚实拆账：谁打死了谁

| 单位 | HP | 死因 | 证据 |
|---|---|---|---|
| `MU201`（UN2107） | 30000 → 0 | **真实** `WE200` 槽 0（315/发）+ `WE202` 槽 3（4200/发）；`4751E0` 公式真算 | `[SLG-WE200 HIT]` / `[SLG-WE202 HIT]` 逐发日志 `HP 30000→…→0`；`[SLG-KILLFX-SUMMARY] killer=WE200 击毁 MU201` |
| `MU202`..`MU213`（12 个） | 未真实下降 | **M1 占位**（`ceil(max_hp/所需发数)` 每 0.5 s 一发） | `ef_destroyed_by_aw` 从 12 涨到 13；占位日志；`real_judge_pair()` 保证占位不碰 MU101/MU201 |

**顺序钉死**（单测 `m2realjudge_placeholder_clears_other_efs_before_real_mu201_dies` 实测）：

```
MU201 生前最后一帧 EF 存活 = 1  →  MU201 阵亡帧 EF 存活 = 0（frames=3089, code=Some(1)）
```

即：12 个占位 EF **先**被清完，MU201 是**最后一个**死的 → `code 1` 与 "MU201 死" **同一 tick**。
这直接说明：

- 只击毁 MU201（其余 EF 不掉血）→ EF 存活恒 ≥ 12 → **永远拿不到 code 1**（`docs/250 §5.2` 一致）。
- 本路线拿到 code 1 是因为**占位把另外 12 个清了**；这是"混合结算"，不是"真实战斗赢了一整场"。

### 5.3 真结算 → 回写 → 跳章（`--debug adv-slg --realjudge`，真实存档）

```
target\release\desktop.exe --debug adv-slg --realjudge        # 真实 ga01.sav，走正常 AdvScene
```

| 阶段 | 实测 |
|---|---|
| `frame=331 phase=RealJudgeLoaded` | 装载 `m2realjudge`（debug 夹具调用，**不新增玩家按键**） |
| `frame=352 phase=RealJudgeRunning` | 注入 `Confirm`（既有已登记站点）→ 真实战斗开始 |
| `frame=3926` | **在屏观测** `code=1 win=Some(true) battle_elapsed=31.622 s`（真实存档带机师成长，比沙箱快，符合 docs/241 "不要对齐沙箱哈希"） |
| `M1Running → BackToAdv` | `胜利回写（M1 最小集合）：mp01_1_1.tbl 记录 dword9/10/11 += a_i/b_i；blob[19]+=750、blob[21]+=6；P+0xCC98 结果块 count=7` |
| 断言 5/5 | `m1_advance`：跳转台账含 `IDS0104=true`；`m1_verdict`：在屏 `code=Some(1)` + EF 存活 0；`victory_writeback`：`blob[19] +750`、`blob[21] +6`；`adv_alive_after_slg`：`adv_ended=false script=9999.scn busy=true` |
| 结果 | `PASS`，exit 0，`frames=4135`，截图 5 张 |

截图（`GA_SHOT_DIR`）：`advslg_slot0_01_slg_waiting` / `02_realjudge_loaded` / `03_realjudge_combat` /
`04_realjudge_verdict` / `07_back_to_adv`。

### 5.4 分支 b：`--max-frames` 卡在判出之前 → `code=None`

| 观测点 | `last_code` | `MU201` | EF 存活 | `timer剩` | `battle_elapsed` |
|---|---|---|---|---|---|
| 600 帧（≈10 s） | `None` | alive | 4 | 890.1 s | 9.88 s |

**如实说明**：本轮做不到"MU201 死后立刻停到 `code=None`"——因为 MU201 死的那一帧就是 13 EF 全灭，
judge 在同一 `step_once` 里已经判出 code 1（§5.2 顺序）。所以"未判"只剩"停得更早"这一种。

### 5.5 加速分支（`--time-scale`）

`--time-scale N` 的语义已由单测钉死（§6.1 `time_scale_only_applies_to_realjudge_and_runs_n_substeps_per_frame`）：

- `frame` 恒为 N 倍（子步 = 逻辑帧）；
- `battle_elapsed` 与 1× 的差是**固定常数**（`dt` 环前 16 子步的 warm-up 欠账 = `22.5 × dt`），
  不随帧数增长 → 证明"每子步 dt 与 1× 逐位相同"，**不是把 dt 乘 N**。

本路线的 51 s 在 1× 下已经可以接受（沙箱无实时限制时为秒级墙钟），因此 §5.1/§5.3 的**结论数字
全部是 `time_scale=1`**（未加速）。`--time-scale` 保留为调试加速开关（例如要在真机上肉眼观察
900 s 超时分支时用 8×/64×），SUMMARY 里恒打印 `time_scale=N` 以标注"**调试加速，非原版**"。

## 6. 回归

### 6.1 单测

```
cargo test -p desktop --bin desktop
```

| 项 | 结果 |
|---|---|
| 总数 | **1823 passed / 10 ignored / 0 failed**（基线 1812 / 10 → **+11**） |
| 新增（`slg/tests` 第 17 节） | `m2realjudge_setup_keeps_waiting_and_differs_from_preview_only_by_judge`、`m2realjudge_does_not_freeze_judge_and_produces_real_code_and_outcome`、`m2realjudge_reaches_code1_by_real_mu201_plus_placeholder_rest`、`m2realjudge_frame_limited_before_verdict_stays_code_none`、`m2realjudge_placeholder_clears_other_efs_before_real_mu201_dies`、`only_preview_freezes_judge_and_old_debug_routes_keep_their_fixture_semantics`、`time_scale_only_applies_to_realjudge_and_runs_n_substeps_per_frame`、`m2realjudge_rejects_backspace_and_return_to_m1` |
| 新增（`debug/slg.rs`） | `m2realjudge_cam_script_parses_and_keeps_old_scripts`、`time_scale_is_whitelisted_to_m2realjudge_only`、`m2realjudge_is_mutually_exclusive_with_other_routes` |
| `behavior_evidence` | **21 passed / 0 failed**（`scanned_sites_are_all_registered` 未变红） |
| `input_audit` | **11 passed / 0 failed** |

> **已知既有 flaky（非本轮引入）**：`modes::map::tests::map_textures_go_through_tex_cache_with_default_gpu_key_and_keep_pixels`
> 在整包并行跑时偶发失败（GPU 纹理缓存相关），**单独跑必过**；同一命令连跑两次，第一次该测失败
> （1822 passed / 1 failed），第二次全绿（**1823 passed / 0 failed**）。`modes::map` 不在本轮改动范围。

### 6.2 默认局五图哈希（`--debug slg --payload 0x0111 --auto confirm`）

| 图 | SHA256 前 8 | 基线 |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EB` | `E66A19EB` ✅ |
| `slg_0111_02_after_command.png` | `458F308A` | `458F308A` ✅ |
| `slg_0111_03_mid.png` | `3BA4AE06` | `3BA4AE06` ✅ |
| `slg_0111_04_verdict.png` | `8142111D` | `8142111D` ✅ |
| `slg_0111_05_finished.png` | `37434A59` | `37434A59` ✅ |

（`0x0122/0x0123/0x0124` 仍按既有行为报"不支持"并 exit 1 —— 与本次改动无关。）

### 6.3 真机其它路线

> **本节状态：见 §6.4「回归收尾」**（`m2heavy` 18 图、`--slg-preview`、`m2efduel`、
> `--debug adv-slg` 默认路线、`cargo check --no-default-features`、`check_slg_gate.py` 的实测结果）。

### 6.4 回归收尾（实测记录）

```
| 命令（真机，最终 release） | 结果 |
|---|---|
| 默认 `--debug slg --payload 0x0111 --auto confirm` | **PASS `outcome=Some(Advance)` frames=857 shots=5**，五图哈希全同（§6.2） |
| `--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000` | **PASS GameOver frames=3309 shots=18**；**18/18 与 `docs/238 §5` 留档逐张同哈希**（见下） |
| `--slg-preview`（`GA_PREVIEW_AUTO_CONFIRM=1`） | **exit 0**；`MU201 destroyed hp=0 / MU101 hp=1895 / MU103 hp=30000 / WE670 fired=27 hits=9`；**`last_code=None` `outcome=None` `finished=false`**，`frames=3274` → **预览仍冻结 judge、仍回 M1**，逐项与基线一致 |
| `--debug slg --cam-script m2efduel --auto confirm --expect any --max-frames 20000` | **exit 0**；`MU101 destroyed（by MU201 槽0 WE670, fired=60 hits=15 lastDmg=345）`；`last_code=None outcome=None finished=false` → 冻结语义不变 |
| `--debug adv-slg`（默认路线） | **PASS，断言 7/7，frames=6367，截图 7 张**，exit 0 → 旧「M 预览→返回 M1→默认 M1 Advance」链路不变 |
| `--debug slg --cam-script m2realjudge`（本轮新增，1×） | **PASS `outcome=Some(Advance)` frames=3128 shots=5**；`code=1 @51.36s/f=3089`（§5.1） |
| `--debug adv-slg --realjudge`（本轮新增） | **PASS，断言 5/5，frames=4365，截图 5 张**，exit 0（§5.3） |
| `cargo check -p desktop --no-default-features` | **通过**（本路线新增的 `MAX_TIME_SCALE` 走 `#[cfg(feature="debug-tools")]`、`real_judge_route` 只在 debug 分支定义 → 非 debug 构建无新增 warning） |
| `tools/verify/check_slg_gate.py`（`PYTHONIOENCODING=utf-8`） | **8/8 PASS** |

**m2heavy 18 图逐张同哈希（对比 `docs/238 §5` 的权威留档；`docs/237` 的 03/05/06 行已被 238 更新）**：

| 图 | SHA256 |
|---|---|
| `01_start` | `1A8558399446C1797E70E250DB10C75409E13276930679345A4F33FAFEB20191` ✅ |
| `02_approach_mid` | `C3948A2FB5C63D43932D9F45D529AFFACBDC43FAB4CDA7C3D93CEA434ABEF9F6` ✅ |
| `03_state1` | `B6467CB2312FCE454007C04445F52DA484C9AF38DA3E40CEDEA1D6781DE0ED3D` ✅ |
| `04_state2` | `83C06E43618B46FF949555D6DCBB88E4933615DA40D0C9C8B5276672E903F858` ✅ |
| `05_first_we202_launch_muzzle` | `5C53E3DBBAF9C0DE14BFDF716631DE9C00331F5635BB8535258696CFDA23A785` ✅ |
| `06_we202_missile_flight` | `A9D00106DE130BFB3356071A2DFC8F86D229902B7F0FB1C4522E100EBD0A8DE5` ✅ |
| `07_we202_hit_explosion` | `73EE677489A963B10867C1C48480A2DE28098E63B5DA0BC0DF2998AA0709A316` ✅ |
| `08_turn_state0_reengage` | `F8A8616D61B7BBA792D439F8DC9426740D4EC1BC23CA6068AA306C476DC8424E` ✅ |
| `09_reengage_state1` | `8CB5EA672FA90EA4F4145AB8A081976180DE91717A31F60CE56E6535F8C00D1A` ✅ |
| `10_reengage_we200_fire` | `A53B49450D6729CA31F91ED6537A4A06211F0DB7C8C231EA6EAF078F4E5A7F4F` ✅ |
| `11_target_killed` | `E63D7B19D014376F668B713F28CD795A5A85439FFD5877386C7D460DAFBEE697` ✅ |
| `12_kill_explosion_mid` | `67059759FFAEB5E97429510B191DA537DBC075057F08B65CE8316DE154E8E858` ✅ |
| `13_finished` | `5049DB2DA787B8BE60476BFF47DC041D62E8B6FB471A1483D89AF7246F31FFE0` ✅ |

（`03/05/06` 与 `docs/237` 表不同、与 `docs/238` 表相同 —— 那是 `docs/238` 加"真实弹体 `oe403A` 网格"后
有意更新过的三张，不是本轮回归偏差。）
```

## 7. 限制（必须如实读）

- **R1 占位混合**：`code 1` 是"1 真实 + 12 占位"。12 个 EF 的死亡来源是 M1 占位公式，
  **不是真实武器链**。真实规则下它们不流血（`docs/250 §5.2`）。
- **R2 结果数字仍是占位公式**：`arrC/D/E/F`（`875/750` 等）来自 M1 占位口径，
  **不是** `sub_435840` 原版口径。回写 `blob[19]+750 / blob[21]+6` 因此也是 M1 口径。
- **R3 900 s 超时（code 6）未验证**：本路线 51 s 就全歼，跑不到 900 s。要验证"只剩 code 6"
  必须**压制占位**（要么给 12 个 EF 真实 HP 且真实扣血，要么加"占位不参战"开关）——**未做**。
- **R4 真实子集仍是子集**：省略避碰(`47CBA0`)、路径(`433440`)、完整自动索敌、`CShot` 几何
  （线段-包围球近似）、`WE202` 无 AOE/近炸/多目标、散布为确定性替代 RNG、`0x1002` 特殊束
  （`oe130/oe521` 恒 0）、`WE670` 回 SP 未做。
- **R5 U1 未闭合**：`ctx+12672`（收尾进行位）的正常武装时机仍未取证闭合（`docs/250`）。
- **R6 只验证了 `0x0111`**：`m2realjudge` 只在 `mp01_1_1.tbl`（0x0111）上装载；
  其它 payload 走 `--debug slg` 的既有"不支持"路径。
- **R7 胜负位**：`win` 是 M1 的 `code<=5` 等价推断，原版独立位 `ctx+12684` 的**写入时机**
  本路线没有独立验证（只用了"值等价"）。
- **R8 `--time-scale` 非原版**：纯调试加速，只对 `m2realjudge` 生效；结论数字都在 1× 下取得。

## 8. 复现命令

```powershell
# ① 真实战斗 + 真实判定（沙箱，默认 auto=confirm/expect=advance）
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudge

# ② 真结算 → 回写 → 跳章（真实存档；零真实键鼠）
target\release\desktop.exe --debug adv-slg --realjudge

# ③ 只看到"未判"（停早）
#    --max-frames 600（默认 3600 也够；判出需 ≈3090 frame）

# ④ 调试加速（非原版；仅本路线）
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2realjudge --time-scale 8
target\release\desktop.exe --debug adv-slg --realjudge --time-scale 8

# ⑤ 回归
cargo test -p desktop --bin desktop
cargo test -p desktop --test behavior_evidence
cargo test -p desktop --test input_audit
target\release\desktop.exe --slg-preview
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2heavy
target\release\desktop.exe --debug slg --payload 0x0111 --cam-script m2efduel
target\release\desktop.exe --debug adv-slg
```

## 9. 产物

```
target\release\desktop.exe
  mtime  = 2026-12-24 11:39:11 (+09:00)
  size   = 10797568 bytes
  SHA256 = 7C2FD290B36A2DEF7D2A6F8373B13A07D999D746C446C91F9A57AD72048989E0
```

构建：`cargo build --release --offline -p desktop`（39.62 s，0 error）。
**该二进制上复跑过** §5.1 / §5.3 / §6.2 / §6.4 全部真机项（`--debug slg --cam-script m2realjudge`
与 `--debug adv-slg --realjudge` 均在最终二进制上重跑并通过）。

未 commit / 未 push。`git status` 变更文件：
`apps/desktop/src/modes/{slg/scene.rs, slg/render.rs, slg/mod.rs, slg/tests/mod.rs, adv/mod.rs,
debug/slg.rs, debug/advslg.rs, debug/mod.rs}` + 本文档（`docs/251-…md`）。
