# docs/237 — SLG M2 `m2heavy`：WE200 槽0 机关炮 + WE202 槽3 中型导弹（debug 路线、独立火控、真实实弹/FX/SE、无 0x1002 桥）

> 日期：2026-12-22（Asia/Tokyo）。基线 HEAD `3ded309`；**未 commit、未 push**。
> 本文件记录 `--cam-script m2heavy` 的只增路线实现、真机实跑结果、截图哈希、回归、最终 exe 与限制。
> 旧的 `--cam-script m2gunfight` / `m2approach` / 默认 `0x0111` 局不启用 WE202，行为/画面逐字节不变（见 §7）。
> 真值来源：`docs/236-SLG-M2-MU101其余武器槽-WE201近程导弹与WE202中型导弹只读规格.md`（下称 docs/236）。
> 非默认局、非完整 1:1；WE201 槽1/2 仅做 class 门只读记录。

## 1. 结论（TL;DR）

- `target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000`
  → **exit=0、PASS、outcome=GameOver、frames=3309、18 张 PNG、wall≈29.39s**（日志 `_tmp/slg_m2heavy.log`）。
- 新路线 = 真实 `m2gunfight` 移动多轮回转基础（真实 state1/state2/回转/收尾）**+ WE202 槽3 独立火控/导弹/伤害/FX/SE**。
- **WE202 实弹 1 发**：f=1532（t=25.408s）`WOULD_FIRE=true` → `LAUNCH shot=0`；f=1858（t=30.841s）命中 MU201；
  **飞行 age=5.4333s（326 tick），速度 250→800，traveled=3735.01**；`4751E0` f32 **dmg=4200**，HP **22125→17925**。
- 该局最终 **killer=WE200 槽0**（最后一发 WE200 HP 285→0；f=3089，t=51.358s）；WE202 贡献 4200 实扣但不是最后一击。
- 总账：HP 30000 → 0 = WE200 实扣 **25800** + WE202 实扣 **4200**；公式伤害 WE200=25830（82×315，末发溢出 30 被 HP 截断）、WE202=4200（1×4200）。
- 燃料：初始 10000 → 最终 **9149**（− WE200 弹耗 430 − WE202 弹耗 1 − 里程/机动 420；无 bridge 800）。
- 无 0x1002 桥：`bridge_calls=0 bridge_fired=false beam_shots=0`；无 WE201 导弹发射。
- `cargo test --offline -p desktop --bin desktop` → **1751 passed; 0 failed; 10 ignored**（docs/235 基线 1730+10 → 新增 21 个测试）。
- 默认 `0x0111`（5 图）、旧 `m2approach`（15 图）、旧 `m2gunfight`（20 图）截图与 docs/235 留档**逐张 SHA256 相同**。
- 最终 exe：mtime **2026-12-22 03:12:11**（本地）、size **10,458,112 B**、SHA256 **`5C45C8FA96F09EFA02167E478A1F79C5598925C268A4CEDA5E06B150D0E36415`**。

## 2. 范围 / 真值口径（来自 docs/236）

只增 `--cam-script m2heavy`（仅 `debug-tools`、仅 debug SLG 沙箱），`m2heavy` 置 `heavy=true, gunfight=true`：
沿用 gunfight 的真实移动状态机/真实 WE200 实弹/FX/击毁 `oe050A` 链，另加 WE202 槽3。默认局/`m2gunfight`/`m2approach`/`m2watch`/`m2battle` 均不变。

WE202（Wepon1.idx `WE202`；Unit_AW1.idx UN1002 槽3；`ou03A_frame.x` 命名帧 `ou03_Turret_04` / `muzzle04_1`）：

| 项 | 真值 | 实现 |
|---|---|---|
| 类型码 / 槽 / 管数 / 间隔 | `0x0202` / 3 / 1 / `+52=0` | `WE202_*` 常量；单管立即 |
| class mask | `+148=0x04` | MU201 CL11→选择表索引 17→位值 4；`4 & 0x04 = 4` 通过（日志） |
| 冷却 / 单发耗燃料 / 功率 | `+168=20s` / `+180=1` / `+172=4000` | 独立 `We202FireControl`（不与 WE200 共用 cooldown/preheat/timer/fuel 状态） |
| 弹速 / 最大寿命 | `+184=250` 初速 / `+216=30s` | 导弹 `age<30` |
| 瞄准容差 / 散布 | `+152=10°`（0.17453292）/ `+156=0` | θ≤tol；spread=0 但仍做两次 RNG 自增/字节替换（确定性） |
| 射程 | `+164/+160 = min 2000 / max 4000` | `dist(turret04 world pos, target.pos) ∈ [2000,4000]`（WE200 用 muzzle 外门；WE202 按只读取证的 turret→target） |
| 转向 / 加速限制 | `+188=45°/s`（0.78539813）/ `+200/+196/+204 = min250/max800/accel250` | `+208/+212 = 0.25π/0.75π`（≤135° 加速、>135° 减速） |
| 其它 | `+24=0`，`+40=0`，`+68=+72=1`，`+140=0`，`+144=1` | setup 日志/LAUNCH 日志均记录 |
| E+68/E+72 说明 | docs/236 §2.1：+392=1 是武器构造器初值（对所有武器）；PI1002/MU101 RNG v17=1.30 → E+68=E+72=1（不是 PI2002 的 0） | 记录在 setup/LAUNCH 日志；本实现取 1/1，使 `4751E0` v53=1.00 |

WE201 槽1/2（只读，未实现其火控/导弹）：`WE201_CLASS_MASK=0x10`（只收 CL13）；MU201 CL11→位值 4，`4 & 0x10 = 0` → 永不过；
setup 时记录 `[SLG-WE201] class_gate=拒 …（只读记录，未做其火控/导弹）`；`we201_class_gate(class_code)` 只读返回表值。

伤害（`4751E0`，同 WE200 公式，f32）：
`A+564=1.00, W+172=4000, A+988=0.35, A+964=0.50, E+68=1, E+72=1, T+564=0.00, T+948=0, T+980=0.00, T+952=1.000`
→ `v53=1.000`，raw = 4200.000，trunc/max10 → **dmg=4200/发**。扣血门 `ctx+8852==0 / T+1440&0x20!=0（假设）/ T+1180==0`；
HP 用 `max(0, hp − dmg)` 截断；公式累计仍记满额 4200（与 WE200 口径一致）。

## 3. 实现（改动文件，9 个，全部在工作树未提交）

`git diff --stat`：9 files changed, 3940 insertions(+), 60 deletions(-)（删除主要是既有行替换/测试计数更新，不是删功能）。

1. **`apps/desktop/src/modes/slg/weapon.rs`**（只增）
   - WE202 常量（上表）、`We202FireControl`（独立于 `WeaponFireControl`）、`tick()`：
     冷却 `max(0, cd − dt)`（合并 tick 入口，只在状态1/2 驱动帧调用，与 WE200 debug 子集一致）；aim = `target.pos`（turn_rate>0 且 speed≥eps，无提前量、不二分）；
     preheat 0.1s 节拍（先加 dt，满 0.1 先减 0.1）；门：cooldown≤1e-4、mask&class、管数>0 → timer=0；
     到期 `479B50`：射程 `dist(turret04世界, target.pos)`∈[2000,4000]、`θ=acos(fwd(muzzle04_1世界)·dirRaw)≤10°`、spread=0 → would_fire；
     成功 `cooldown=20`；fuel<1 → `InsufficientFuel`（不写冷却/不扣燃料/不生成弹）；否则 `fuel−=1`、fired。
   - `WE201_CLASS_MASK=0x10`、`we201_class_gate()` 只读。
   - `tests::we202_tests`：7 个纯单测（常量/构造、mask 与整链 class 拒、非提前量 aim、射程端点 1999.9/2000/4000/4000.1、θ 10° 边界、cooldown20/fuel1/interval0/timer0/第二发/燃料不足、与 WE200 独立）。
2. **`apps/desktop/src/modes/slg/weapon_shot.rs`**（只增）
   - `We202Missile`、`We202Hit`、`We202Missiles`、`We202FireCandidate`→`We200Event` 等价结构（`0x0202`/power4000/speed250/maxAge30/E+68/E+72=1/E+144=1/命中字符串 `SLG_EFFECT_HIT_MiddleExplosion000`/`SLGSE_hit03_` 等）。
   - 导弹 tick（dt=1/60）：年龄<20s 制导；aimPoint=`target.pos + 目标世界3×3 × offsetLocal`；offset 由 `SplitMix64(shot_id,...)` 确定性单位向量 × (0,0.5]×半径（**替身，不是原版 RNG/wobble**）；
     最大转向 45°/s：绕 `dir×dirTo` 归一化轴旋转 `dt·45°/s`，差值小于一步则直接对齐（不瞬转）；当前方向与期望夹角 ≤135° 加速 +250/s，>135° 减速 −250/s；速度 clamp[250,800]；
     位置 `pos += dir×speed_old×dt`（455C20 旧速度）；`age≥20s` 恒速直飞（明确近似）；寿命 30s 或目标死亡失效；
     线段(prev→new)-MU201 包围球（目标真实模型半径 166.4759 + 自半径 0）命中一次→弹死；无 AOE/近炸/多目标；命中一次结算 `4751E0`。
   - `tests::we202_tests`：11 个纯单测（初速 250/出生位姿、加速到 800 截断、>135° 减速到 250 截断、转向≤45°/s、20s 后停止制导、30s 到寿、4200 伤害/HP截断/只命中一次、确定性 offset≤0.5R、阵亡入口、事件生成等）。
3. **`apps/desktop/src/modes/slg/scene.rs`**（主要集成，约 +1000 行）
   - `SlgSfxEvent::{We202Fire, We202Hit, We202Fly}`；`We200KillFx.killer`；`We200FxRuntime` 增 `last_fire_frame`（不改 WE200 既有字段语义）。
   - `We202Runtime { fc, stats: WeaponStats, initial_fuel, shots: We202Missiles, fx: We200FxRuntime, … }`；`M2ApproachWeapon.we202: Option<_>`；`M2ApproachDemo.heavy: bool`。
   - `debug_m2heavy_setup()` = 既有 gunfight 设置 + 真实骨架校验 `ou03_Turret_04`/`muzzle04_1` + `We202Runtime::new(fuel)`；日志 `[SLG-WE201] class_gate=…只读`、`[SLG-WE202] setup：…`。`debug_m2approach_setup()`/`debug_m2gunfight_setup()` 行为不变（heavy=false）。
   - tick 中 WE200 之后：WE202 导弹推进（目标真实 3×3 世界朝向 → 世界瞄准偏移；线段-球；HP 扣减写回 `M1Units[target].hp`）→ HIT/EXPIRE/KILL 日志、`[SLG-WE202-FX]` 记录、入队 `[SLG-WE202-SFX]`；若该 tick 把目标打到 0 且还没有 kill-fx：按 `killer="WE202"` 采 MU201 阵亡当 tick 真实世界矩阵（`m2_kill_fx_from_world`），写 `killed_by=Some("WE202")`；本次真机最终是 WE200 击杀（killer="WE200"）。
   - 状态1/2 驱动块内、WE200 之后：WE202 `fc.tick()`（输入 turret04/muzzle04_1 真实世界位置），写回 `units[owner].fuel` 与 participant fuel；WOULD_FIRE 候选日志、LAUNCH 日志 + `spawn_from_candidate` + `fx.record_muzzle` + 入队 Fire/Fly；每 30 驱动 tick 周期汇总。
   - `M2ApproachSnapshot` 新增 `heavy, we202_*` 计数、`we200_fx_last_fire_frame`、`kill_fx_killer` 等；`debug_m2heavy_summary()`（`[SLG-MOVE-SUMMARY] m2heavy` / `[SLG-WE200-SUMMARY] m2heavy` / `[SLG-WE202-SUMMARY] m2heavy` / `[SLG-KILLFX-SUMMARY] m2heavy：killer=…`）；旧路线仍走原 summary 函数。
   - HUD 动态行（仅 heavy）：`MU101→MU201 p1 st1 d=1564 HP=17295 F=9584 | W200 32/27 W202 1/1 dmg4200 cd14`（重跑已确认完整不截断）。
   - 相机（仅 heavy、仅若干 tick，debug）：05 枪口近景 `(60,150,-25)`；07 命中近景瞄准命中点 `back=900`、shift=back×0.0558（`hit+8..hit+18` 窗口）；11 击毁瞬间近景 `back=1500`（阵亡后 0.033..0.095s，killer 按实际）；12 及之后复用既有 oe050A 各阶段近景（back=1500/1500/2200/2200，0.095/0.19/0.99/1.84s），heavy 下日志前缀 `[SLG-KILLFX]`、标签 `heavy_kill_explosion_*`；旧 gunfight 文本逐字节不变。
   - `WE202_FX` 可视输入 `we202_fx_states()`（枪口 0.133s / 命中 2.410s）；`sprites()` 调 `draw_effects_with_weapons`，单独 `[SLG-WE202-FX] draw` 计数（不混入 0x1002 `[SLG-FX]`；`fx_drawn = total − we200 − we202 − gunfight_kill`）。
   - `m2heavy_demo_enabled()`；`WE202_HIT_CLOSEUP_BACK=900`、`M2HEAVY_WE202_FIRE_SHOT_DELAY=2`、`M2HEAVY_WE202_HIT_SHOT_DELAY=8`。
4. **`apps/desktop/src/modes/slg/real3d.rs`**（只增/计数更新）
   - `We202FxState/We202FxKind`、`fx_we202_muzzle`、`fx_we202_draws_last`；`load_we202_fx()`：`SLG_EFFECT_MUZZLE_LargeBeam002`→EFSm2Nm#103→EffectsA#103=`oe103A.tbl`→`oe103A01.mox`（真实网格+motion，base_scale=1.0，0.133s）；`SLG_EFFECT_HIT_MiddleExplosion000`→EFSm2Nm#50→EffectsA#50=`oe050A.tbl`（核对与已加载击毁表相同后**复用** `fx_kills` + `fx_kill_fireball`，A01/A02 网格+motion、A03 粒子图集，2.410s）。
   - `we202_muzzle_plan()`、`plan_we202_draws()`：命中用 `kill_plan_with_fireball(st.at, age, …)`，种子 `kill_fx_seed("WE202-HIT", seq, shot_id + born_at)`；锚点 = 真实命中点 `hitPos`（弹体线段-球命中点），不是目标中心/世界原点。
   - `plan_effect_draws_full4()` / `draw_effects_with_weapons()`（旧入口保留并转调），三层计划 `[(base),(we200),(we202)]`。
   - 既有真实资产计数测试更新：`fx_models.len()` 30→**31**（新增 `oe103A01` 1 个；命中复用 `fx_kills` 不加模型）。
5. **`apps/desktop/src/modes/slg/render.rs`**（只增分支）
   - `if scene.m2gunfight_demo_enabled()` 内先 `if scene.m2heavy_demo_enabled()` 画 **6 行 heavy 横幅 + 1 行动态行**（面板 58..174，文字宽度 ≤632px，实际截图目视完整）；`else` 保留原 gunfight 分支像素不变。
6. **`apps/desktop/src/modes/debug/slg.rs`**（只增 + 旧测试字面量补默认字段）
   - cam-script 解析/分发/错误列表接受 `m2heavy`；setup 分支 `scene.debug_m2heavy_setup(); scene.debug_m2approach_view();`。
   - `SfxTickPlan` + `we202_fire/hit/fly`；`plan_sfx_tick` 三个 arm；drain 日志追加 `[SLG-WE202-SFX] drain: …` 并调用 `play_we202_fire()/hit()/flying()`。
   - `M2HeavyShot`（13 项）+ `m2heavy_due()` + sandbox `m2heavy_done/queue` + extra pump 分支 → `slg_0111_m2heavy_*.png`。
   - 测试：`m2heavy_cam_script_parses_and_shot_names`、`m2heavy_due_events_drive_13_shots`；旧 `SfxTickPlan` 字面量补 `we202_*: 0` 默认字段。
7. **`apps/desktop/src/modes/slg/mod.rs`**：re-export 两个 `M2HEAVY_WE202_*_SHOT_DELAY`。
8. **`apps/desktop/src/audio/slg_sfx.rs`**（只增）
   - `We202SeKind {Fire, Hit, Flying}`、`We200Voice::new_we202/with_prefix`（WE200 输出不变）；符号→EFSm2Nm→`SLG_SE.tbl`→`seb_*.wav` 解析/解码/播放；`we202_fire/hit/flying` 独立 voice 池（`#1=1 / #1=2 / #1=2`）、stop/join 一并回收。
   - `SLGSE_fire15_` → SE#49 → `seb_0515.wav`；`SLGSE_hit03_` → SE#58 → `seb_0603.wav`；`SLGSE_flying07_` → SE#33 → `seb_0307.wav`。
9. **`apps/desktop/src/modes/slg/tests/mod.rs`**：新增 `m2heavy_real_run_we200_we202_kill_mu201_with_real_counts_and_fuel`（无 GPU 场景级真实跑：守恒/归因/kill fx/cooldown 等；本次 passed）。旧 `m2gunfight_real_run_*` 不改，仍 passed。

## 4. 真机运行（最终 exe，2026-12-22 03:12:11 构建后）

命令（`GA_SAVE_DIR=D:\ga`、`GA_SHOT_DIR=_tmp\slg_shots_m2heavy\m2heavy`）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000
```

结果：**exit=0、wall≈29.39s、PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18**（5 张既有命名 + 13 张 `m2heavy` 新图）。
日志：`_tmp/slg_m2heavy.log`。测试（无 GPU 同路径）打印：`frames=3270 killer=WE200 finalHP=0 fuel=9149 WE200(would=86 fired=86 hits=82 dmg=25800 formula=25830) WE202(would=1 fired=1 hits=1 dmg=4200 formula=4200 max_active=1 expiredMaxAge=0 expiredTargetDead=0) launch_frames=[1532] hit_frames=[1858] launch_driven_gaps=[]`。

### 4.1 关键时间线（battle tick / battle_elapsed）

| 事件 | 帧 | 时间/值 |
|---|---|---|
| task 启动 | — | 初始 AU 距离 19043.37；捕获 `01_start` f=1 |
| 进入状态1（首次） | 1526 | t=25.30812s；`driven` 起 f=1527（WE202 首次驱动日志） |
| **WE202 WOULD_FIRE / LAUNCH** | **1532** | t=25.408s；state=1 dist=3928.52；range=3914.842（turret04.pos→target.pos）；θ=0.10835° ≤ tol 10°；dirRaw=(-0.72970,0.00192,0.68376)；spread=0°（RNG 两次自增 idx=2）；cooldown 写入 20.0000；fuel 9775→9774；shot=0 barrel=0；muzzlePos=(-8443.3242,592.5000,3323.1853) |
| 状态2 首次进入 | 1982 | t=32.908005s；捕获 `04_state2` f=1984 |
| state2→state0 回转 | 2444 | `reengage_count=1`；捕获 `08` f=2496 |
| 再次进入状态1 | 2702 | 捕获 `09` f=2708；`10_reengage_we200_fire` f=2783（再攻 WE200 FIRE+4） |
| **WE202 HIT** | **1858** | t=30.841s；**age=5.4333s（326 tick）**；speed=800.00；traveled=3735.01；prevPos=(-11136.384,612.792,5894.811)；hitPos=(-11144.534,612.853,5902.593)；aimPoint=(-11262.258,613.740,6015.003)；offsetLocal=(-25.681,13.740,-31.464)；targetCenter=(-11295.530,588.733,5968.416) r=166.476；closestDist=164.561；raw=4200.0000 → dmg=4200；HP **22125→17925**；gate=true；killed=false |
| MU201 阵亡（WE200 最后一击） | 3089 | t=51.357723s；HP 285→0；killer=**WE200**；kill fx 触发 f=3089；`11_target_killed` 捕获 f=3091（age 0.033s+） |
| kill fx 中段 | 3149 | died_age=0.99s；`12_kill_explosion_mid` |
| 收尾夹具 finish | 3270 | t=54.374s；`13_finished`；GameOver judge f=3309 |

> 注：`04_state2` 的 due 时间（f=1984）晚于 `07_we202_hit_explosion`（f=1866），属真实状态机顺序（第一次状态2 在 WE202 命中之后才进入）；文件名编号是逻辑顺序不是时间顺序。

### 4.2 WE202 真机计数（`[SLG-WE202-SUMMARY] m2heavy`）

- `enabled=true`；真实骨架 `ou03_Turret_04` / `muzzle04_1` 存在；帧下标 muzzleFrameId=18；真实符号链/表/模型均加载。
- `driven_ticks=1304`（state1=842，state2=462，skipped_target_invalid_ticks=182）；`reloads=17`。
- 门阻塞：`preheat_ticks=1087`、`cooldown_gates=200`、`class_gates=0`、`barrel_gates=0`、`paused_ticks=0`。
- 候选 `attempts=17`；`would_fire=1`；`rejected(range=16, angle=0, outer=0)`（再攻后目标距离多次落在 <2000 min range / 其它门；唯一通过者即首发）。
- 实际发弹 `shots_spawned=1`；`rejected_fuel=0`；`ammo_fuel=1`（1×fired）；`first_would_fire=Some(1532)`、`last_would_fire=Some(1532)`。
- 弹体：`spawned=1 active=0 hits=1 hpApplied=1 gateClosed=0`；`HP实扣 total_damage=4200`；`formula_damage_total=4200`；`expired(maxAge=0, targetDead=0)`。
- 最终独立状态：cooldown=0.0000s、preheat=0.0333、timer=95000.0；fuel 读取自 M1Unit（初始 10000）。
- 燃料：`9775→9774`（−1；不含里程耗；里程已在 M1Unit 同步扣除）。
- 在本局 **没有第二发 WE202**：20s 冷却按 driven tick 衰减到 0 后，preheat 节拍到期的 16 次候选都被 range 门拒绝（目标已进入 2000 内/瞄准条件），最后一发是 WE200。`launch_driven_gaps=[]`。

### 4.3 WE200 真机计数（`[SLG-WE200-SUMMARY] m2heavy`，未被 WE202 干扰）

`driven_ticks=1304`（state1=842，state2=462，skipped=182）；`reloads=130`；`attempts=260`；`would_fire=86`（barrel0=42，barrel1=44）；`rejected(range=68, angle=106, outer=0)`；
`shots_spawned=86`，`rejected_fuel=0`，`ammo_fuel=430`；首个候选 f=1532、首个 would_fire f=1579、最后 would_fire f=3085；
`hits=82`（hpApplied=82，gateClosed=0）；`total_damage=25800`；`formula_damage_total=25830`（82×315；最后一发 HP 285→0 实扣 285、公式计 315，溢出 30）；
`expired(range=0, maxAge=0, targetDead=4)`；`killed_by=Some("WE200")`。
包围球：`ou36A.mox`，954 顶点，center=(-11295.530,588.733,5968.416)，radius=166.4759，selfRadius=0。
FX：枪口 spawn 86 / 命中 spawn 82 / 结束 active 0/0；SE fire04(SE38)/hit05(SE60)。

### 4.4 HP 轨迹

`30000` →（25×WE200 命中，每次 315，至 WE202 命中前）`22125` → **WE202 命中 4200** → `17925` →
（57×WE200 命中：56×315 + 末发实扣 285）→ `0`（f=3089，killed by WE200；公式 82×315=25830）。
总实扣 = 25800 + 4200 = 30000；总公式 = 25830 + 4200 = 30030（溢出 30 由 HP 截断吸收）。

### 4.5 燃料轨迹

初始 10000。`[SLG-WE202] LAUNCH` 写 M1Unit fuel 9775→9774（WE202 −1）；WE200 发出 86 发各 −5 = −430；里程/机动耗 420。
最终 `units[MU101].fuel = 9149`。核对：`10000 − 430 − 1 − 420 = 9149`。
（WE200-SUMMARY 的 "odometer余=421" 是 WE200-only 口径 `10000−final−WE200ammo`，其中含 WE202 的 1，故里程耗实际为 420；总账以 9149 为准。）

### 4.6 归因 / 击毁爆炸

- `killer=WE200`（槽0）：f=3089，最后一发 WE200 HP 285→0；`we200_killed_by=Some("WE200")`，`kill_fx_killer=Some("WE200")`。
- `[SLG-WE200-KILLFX …] TRIGGER … killer=WE200` 仅 1 次；锚点 = MU201 阵亡当 tick 真实世界矩阵（pos=(-11300,600,6000)，world 行主序记录于 summary）。
- oe050A 击毁爆炸 1 次（A01 0.133s / A02 0.400s / A03 粒子≈2.410s），**自然寿命 2.410s**；`finish` 延后 3.0s（>2.41s）让爆炸播满；`we200_kill_fx_active` 在 age<2.41 为 true、之后 false 且 `kill_fx_states()` 为空。
- WE202 的命中 `oe050A` 是**独立实例**：锚点=hitPos，f=1858 记录，draw 到 battle_elapsed=33.258s（30.841+2.417s）归 0；不与击毁实例共享/不重复触发击毁。
- 本局 WE202 不是 killer（4200 未击杀）；WE202 为 killer 的分支在场景代码中按同一 `killed_by`/`killer="WE202"` 路径实现，但**本次真机未走到**（纯单测覆盖 4200/HP 截断/多目标失效，场景级真机归因只实测了 WE200 击杀）。

### 4.7 CEffect / SE 实机日志摘要

CEffect（`[SLG-WE202-FX]`）：
- LAUNCH f=1532：`SLG_EFFECT_MUZZLE_LargeBeam002`→EFSm2Nm #103→`oe103A.tbl`→`oe103A01.mox` 真实网格+motion；`draw 0→1`（battle_elapsed=25.408s），`draw 1→0`（25.541s，≈0.133s）；spawn 1，active 峰值 1。
- HIT f=1858：`SLG_EFFECT_HIT_MiddleExplosion000`→#50→`oe050A.tbl`（与击毁同表，复用模型/图集）；`draw 0→1`（30.841s）… 命中粒子阶段 draw 在 7↔8 间随粒子年龄变化，`draw 8→0`（33.258s）；spawn 1，寿命 2.410s。
- 独立计数：`[SLG-FX]`/WE200 层未被污染；`[SLG-WE202-FX] draw` 仅由 WE202 输入产生。
- `oe050A` 命中锚点实测 = hitPos (-11144.534,612.853,5902.593)，与目标包围球中心 (-11295.530,588.733,5968.416) 相距约 155；07 截图（hit+8 tick、近景 back=900）目视：目标深色舰体在画面左中、命中点橙红大火花+碎片在目标右侧、HP=17295、HUD 动态行完整。
  （初跑 07 在 hit+2 tick、back=1500 时火球 A03 粒子尚未出生、观感小；已改为 hit+8/back=900 并重跑，最终哈希见 §5。背景左上的青蓝色环是场景天体/星云，不是 CEffect。）

SE（`[SLG-WE202-SFX]`，独立 voice 池）：
- `SLGSE_fire15_` → SE#49 → `SLG_SE.tbl #49` → `seb_0515.wav`（#1=1，字段 [1,360,360,0]）；decode hash=0xE0941D61，36442 B RIFF，MS ADPCM tag=2，1ch 22050Hz，71676 samples，3.251s；attempt #1 started slot=0/1；play ok（waveOut open=0 prepare_ok=4 write_ok=35 write_fail=0 buffers=35 frames=71676 bytes=143352 unprepare_ok=4 reset=0 close=0）。
- `SLGSE_hit03_` → SE#58 → `SLG_SE.tbl #58` → `seb_0603.wav`（#1=2，字段 [2,360,360,0]）；decode hash=0xDE8498FC，28762 B，1ch 22050Hz，55807 samples，2.531s；attempt #1 started slot=0/2；play ok（prepare_ok=4 write_ok=28 write_fail=0 buffers=28 frames=55807 bytes=111614 unprepare_ok=4）。
- `SLGSE_flying07_` → SE#33 → `SLG_SE.tbl #33` → `seb_0307.wav`（#1=2，字段 [2,360,360,0]）；decode hash=0xDF2B6549，37978 B，1ch 22050Hz，74672 samples，3.386s；attempt #1 started slot=0/2；play ok（prepare_ok=4 write_ok=37 write_fail=0 buffers=37 frames=74672 bytes=149344 unprepare_ok=4）。**触发点近似**：原版 flying07 触发点未闭合 → 发射成功时播一次（日志标签 `flying07 launch-approx`）。
- drain 计数：LAUNCH tick `We202Fire×1 We202Fly×1`（→ play fire×1 flying×1）；HIT tick `We202Hit×1`（→ play hit×1）；本次发/中均各 1 次，未出现 busy/dedupe 跳过（fire #1=1、hit/fly #1=2 池容量充足）。

## 5. 截图（18 张，640×480，每张 1,229,438 B）

目录 `_tmp\slg_shots_m2heavy\m2heavy\`（最终 exe 重跑、已清空旧图）。`shots=18` = 既有命名 5 张 + `m2heavy` 13 张。
13 张新图为真实事件驱动（`m2heavy_due`）；03/04/06 为真实机位/时点；05/07/11/12 为仅该时点窗口的 debug 近景（不改锚点/朝向/计时/资产尺度/规则）。

| # | 文件 | due tick（battle_elapsed） | 内容 | SHA256 |
|---|---|---|---|---|
| 01 | `slg_0111_m2heavy_01_start.png` | 1（0.001s） | 启动首帧，追尾近景 + heavy 横幅/动态行 | `1A8558399446C1797E70E250DB10C75409E13276930679345A4F33FAFEB20191` |
| 02 | `slg_0111_m2heavy_02_approach_mid.png` | 787（12.992s） | 状态0 接近（dist≤12000） | `C3948A2FB5C63D43932D9F45D529AFFACBDC43FAB4CDA7C3D93CEA434ABEF9F6` |
| 03 | `slg_0111_m2heavy_03_state1.png` | 1532（25.408s） | 首次状态1，WE202 首发同 tick | `A8DF8F48EB6C7ECD1E038859436F3FFA90BAC5097D00307F99F2867A298AA3C2` |
| 04 | `slg_0111_m2heavy_04_state2.png` | 1984（32.941s） | 首次状态2（ATTACK-RUN，dist≈777） | `83C06E43618B46FF949555D6DCBB88E4933615DA40D0C9C8B5276672E903F858` |
| 05 | `slg_0111_m2heavy_05_first_we202_launch_muzzle.png` | 1534（25.441s） | LAUNCH+2：枪口 `oe103A01` 近景（紫蓝白闪光） | `A8FC4B8C3CBEC5AB27D82C33B7CA997276C9E0610E399355AFAA34C9BC646DDB` |
| 06 | `slg_0111_m2heavy_06_we202_missile_flight.png` | 1546（25.641s） | LAUNCH+14：真实飞行期的过肩机位（**弹体模型未绘制**，仅轨迹日志/FX；见 §8） | `2421BC7DC1B7F65DD54751F555D14B68753E9A8C9E5C021F1A59BA8734A2C18F` |
| 07 | `slg_0111_m2heavy_07_we202_hit_explosion.png` | 1866（30.975s） | HIT+8：命中点 `oe050A` 橙红大火花+碎片、目标在左、HP=17295、HUD 完整 | `73EE677489A963B10867C1C48480A2DE28098E63B5DA0BC0DF2998AA0709A316` |
| 08 | `slg_0111_m2heavy_08_turn_state0_reengage.png` | 2496（41.475s） | state2→state0 真实回转中段（θ≈ 60..150°） | `F8A8616D61B7BBA792D439F8DC9426740D4EC1BC23CA6068AA306C476DC8424E` |
| 09 | `slg_0111_m2heavy_09_reengage_state1.png` | 2708（45.008s） | 再攻进入状态1 +6 | `8CB5EA672FA90EA4F4145AB8A081976180DE91717A31F60CE56E6535F8C00D1A` |
| 10 | `slg_0111_m2heavy_10_reengage_we200_fire.png` | 2783（46.258s） | 再攻阶段 WE200 FIRE+4（last_fire>reengage f=2444）；该轮在状态1 即击杀，未再进状态2 | `A53B49450D6729CA31F91ED6537A4A06211F0DB7C8C231EA6EAF078F4E5A7F4F` |
| 11 | `slg_0111_m2heavy_11_target_killed.png` | 3091（51.391s） | 阵亡 f=3089 +2：击毁瞬间（killer=WE200）近景；HP=0 | `E63D7B19D014376F668B713F28CD795A5A85439FFD5877386C7D460DAFBEE697` |
| 12 | `slg_0111_m2heavy_12_kill_explosion_mid.png` | 3149（52.358s） | 阵亡后 0.99s：`oe050A` 击毁爆炸中段（独立于命中实例） | `67059759FFAEB5E97429510B191DA537DBC075057F08B65CE8316DE154E8E858` |
| 13 | `slg_0111_m2heavy_13_finished.png` | 3270（54.374s） | 收尾夹具 → GameOver 前最后一帧 | `5049DB2DA787B8BE60476BFF47DC041D62E8B6FB471A1483D89AF7246F31FFE0` |

同一 heavy 目录里 5 张既有命名（非默认局基线；仅 01_waiting 与默认局同哈希）：

| 文件 | SHA256 |
|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` |
| `slg_0111_02_after_command.png` | `42DF42E9564FAD1CBC49E1BD1C45FFCDC9D3F2CFAB6B5CC36347166F8A1FF61E` |
| `slg_0111_03_mid.png` | `46BD00F11F5359057D782709D2C727FF06D2099685BC9290D3AD3E4B9A772C52` |
| `slg_0111_04_verdict.png` | `C4FFACF1F2D5739935783CC87CABAB2A237EE1BEA76A29E41C0DFACE5C1EBB54` |
| `slg_0111_05_finished.png` | `02506AE94649DD0FA4719CE42E18EF41F0008A7855E7B62C8E152C6C919D2B81` |

## 6. 测试 / 构建

- `cargo test --offline -p desktop --bin desktop`：**1751 passed; 0 failed; 10 ignored**（53.87s；docs/235 基线 1730 passed/10 ignored；+21 = weapon 7 + weapon_shot 11 + debug/slg 2 + slg/tests 1）。日志 `_tmp/slg_fulltests_we202.log`。
- `cargo check --offline -p desktop --no-default-features --bin desktop`：**Finished**（无 error；非 debug 构建零额外绘制/WE202 路径）。
- `cargo build --offline --release -p desktop --bin desktop`：Finished（32.86s，54 warnings 既有/新增 dead_code 警告，无 error）。
- 既有 `m2gunfight_real_run_we200_only_kills_times_30000_with_real_reengage_cycles` 仍 passed；旧 gunfight 测试不依赖本次新增的 heavy 字段默认值之外的行为。
- 新增测试覆盖：常量/mask 0x10 拒与 0x04 通过/非提前量 aim/射程端点/10° 边界/cooldown20·fuel1·interval0·第二发/独立状态；导弹初速250、加速限800、减速限250、45°/s、20s 停制导、30s 寿终、4200 伤害+HP 截断、确定性 offset≤0.5R、TargetDead、线段球；`m2heavy` 解析/13 个文件名/时点驱动；场景级真机同路径守恒（WOULD_FIRE=fired+rej、WE202 公式=4200×hits、FX spawn=发/中、HP 账本、燃料账本、killer 归因与 kill fx 唯一触发、2.41s 自然结束、cooldown 间隔、无 bridge/beam 日志、旧路线不触发 heavy 图等）。

## 7. 回归（最终 exe，全部与 docs/235 留档逐张 SHA256 相同）

| 用例 | 命令（env `GA_SAVE_DIR=D:\ga`，独立 GA_SHOT_DIR） | 结果 | 对比 |
|---|---|---|---|
| 默认 `0x0111` | `--debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 1200` → `_tmp\slg_shots_m2heavy\regress_default0111`，日志 `_tmp\slg_default0111_we202_regress.log` | **exit=0 PASS outcome=Advance frames=857 shots=5** | 与 `_tmp\slg_shots_m2gunfightkillfx\default0111` 5/5 同哈希：`E66A19EB…` / `458F308A…` / `3BA4AE06…` / `8142111D…` / `37434A59…` |
| 旧 `m2approach` | `--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2approach --max-frames 3500` → `regress_m2approach`，日志 `_tmp\slg_m2approach_we202_regress.log` | **exit=0 PASS outcome=GameOver frames=2479 shots=15** | 与 `_tmp\slg_shots_m2gunfightkillfx\m2approach` 15/15 同哈希 |
| 旧 `m2gunfight` | `--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2gunfight --max-frames 10000` → `regress_m2gunfight`，日志 `_tmp\slg_m2gunfight_we202_regress.log` | **exit=0 PASS outcome=GameOver frames=3410 shots=20** | 与 `_tmp\slg_shots_m2gunfightkillfx\m2gunfight` 20/20 同哈希 |

未改 verify 脚本/输入/旧路线截图目录（仅新增 `_tmp\slg_shots_m2heavy\*` 与 `_tmp\slg_*we202*.log`）；未 commit/push。

## 8. 明确近似 / 限制（非 1:1，均仅 debug route）

1. **导弹弹体模型未绘制**：发射/飞行仅规则层实体 + 日志 + 枪口/命中 CEffect；`oe403A/oe250A` 等弹体主模型未加载。`06_we202_missile_flight.png` 是真实飞行时刻的过肩机位（不是“导弹可见”图）；弹道可从 LAUNCH/HIT 日志获得。若需目视弹体，需另加弹体模型绘制（本次未做，以免新增资产风险）。
2. **非 CShot 748B**：`We202Missile` 是 debug 替身；无 CShot 几何/物理；`age≥20s` 恒速直飞是近似；offsetLocal 用确定性 SplitMix64 单位向量（≤0.5R=83.2379）代替原版随机方向；**wobble（CShot+712..740）省略**；无提前量/二分瞄准（aim=target.pos）；无 AOE/近炸/多目标。
3. **碰撞为线段-包围球**：MU201 真实模型 `ou36A.mox` 的 AABB 中心/半径（954 顶点；r=166.4759），自半径 0；非逐三角形/非 CShot 几何。每枚弹最多命中一次。目标死亡后弹体下一 tick 按 TargetDead 失效（本局无在飞残留，expired=0）。
4. **扣血门**：`ctx+8852==0 / T+1440&0x20!=0（部分取证假设）/ T+1180==0`；与 WE200 docs/232 同口径。伤害 4751E0 的系数部分为只读取证（A+564/A+988/A+964 等）；f32/trunc/max10 后 4200。WE202 为 killer 的分支真机本局未命中（见 §4.6）。
5. **合并 tick 只在状态1/2 驱动帧调用**（WE200 既有口径）：冷却/preheat 只在驱动 tick 累计，墙钟冷却可能长于 20s；本局 cooldown 衰减到 0 后 16 次候选被 range 拒（目标进入 2000 内），故只发 1 发。未实现“每帧 478690 对全武器”的完整时序。
6. **真实移动子集既有限制**：省略 47CBA0 避碰/433440 路径/完整 478690 自动索敌/CShot 几何；目标真实骨架位置 + 包围球；`state2→0` 回转条件沿用真实移动子集；`m2heavy` 收尾延后 3.0s 仅为让 oe050A 爆炸播满（仅 debug）。
7. **CEffect 近似**：`oe103A01` 真实网格+motion、真实尺度 base_scale=1.0（无展示归一）；`oe050A` 命中复用击毁表：A01/A02 真实网格+motion、A03 为固定种子静止粒子 + 真实图集（每粒 1.0s、0.064s/帧、帧15跳过、稳态≤8 并发，展示近似非原版发射器）；命中锚点 = hitPos，朝向为恒等（未取目标真实朝向），与 MU201 击毁实例（取阵亡当 tick 真实世界矩阵朝向）独立。`oe050A` 同表用于命中与击毁是资产真值。
8. **SE 触发近似**：fire15/hit03 在 LAUNCH/HIT 真实事件时派发；flying07 的原版触发点未闭合 → LAUNCH 时近似播一次，标签 `launch-approx`。三个 SE 的符号→SE 号→`SLG_SE.tbl`→`seb_*.wav`、MS ADPCM 解码、`#1` 实例上限/池/日志/回收已实机。未做 3D 声像/多普勒/距离衰减等（与既有 SE 层同）。
9. **WE201 槽1/2 未实现**：仅 class 门只读记录（0x10 拒 MU201 CL11→位值 4），无 WE201 火控/导弹/FX/SE（按 docs/236 要求只做 setup 只读记录）。
10. **+392=1 说明**：docs/236 §2.1 指出 `+392=1` 为武器构造器初值（对所有武器，非 WE202 独有）；PI1002/MU101 的 RNG v17=1.30 → E+68=E+72=1（不是 PI2002 的 0）。实现按 1/1 记录并使用（v53=1.00 → 4200）；该常量/取值依据已在 setup/LAUNCH 日志中注明，未据此改动 WE200 的 315 公式。
11. **调试外观层**：heavy 6 行横幅 + 动态行仅 `--cam-script m2heavy` 绘制，占 58..174 px；`03_state1`/`04_state2`/`05`/`07`/`11`/`12` 的机位仅在对应 debug 窗口生效，之后恢复标准过肩/追尾机位；不改规则/计时/资产尺度。首版 07（hit+2、back=1500）火球观感小且 HUD 行过长被裁 → 已改为 hit+8、back=900、动态行缩短并重跑；**最终哈希以 §5 为准**（首版哈希作废）。
12. 非默认局、非完整 1:1；未 commit/push。

## 9. 最终产物索引

- 代码：见 §3 的 9 个文件（工作树未提交，HEAD `3ded309`）。
- exe：`target\release\desktop.exe`，mtime **2026-12-22 03:12:11**，size **10,458,112 B**，SHA256 **`5C45C8FA96F09EFA02167E478A1F79C5598925C268A4CEDA5E06B150D0E36415`**（上一基线 docs/235：`C42ADC…` / 10,352,128 B）。
- 真机日志：`_tmp\slg_m2heavy.log`；回归日志：`_tmp\slg_default0111_we202_regress.log`、`_tmp\slg_m2approach_we202_regress.log`、`_tmp\slg_m2gunfight_we202_regress.log`；全量测试日志：`_tmp\slg_fulltests_we202.log`。
- 截图：`_tmp\slg_shots_m2heavy\m2heavy\`（18 张，§5）；回归截图：`_tmp\slg_shots_m2heavy\regress_default0111`、`regress_m2approach`、`regress_m2gunfight`。
- 无 commit / 无 push。
