# 283 — Round129：MU105 / WE821 第六实例（与 MU104 同一 WE821 家族、共享开关 `M1_ENABLE_MU104_WE821`，默认关）

> 2026-12-26，子代理 `impl-mu105-we821-default`；目标 Round129 / goal 第 17 轮。
> 开工基线：HEAD `13158d0e6584acbc11710a9915558810bbc6fafc`、`git status --short` 为空；
> `target\release\desktop.exe` = 2026-12-26 15:43:46 / 11,092,480 B / SHA-256 `2F487236B862973DA33964D3BEBD70C303902A1C9CDE9AB4BA583A88FFFB9FA9`（= Round128 交付物，开工实测一致）。
> 零真实鼠标/键盘自动化；只跑离线 cargo / 只读 python 探针 / 自带 `--debug slg`。未 commit / 未 push。
> 记号：**[源码]** = 本轮直接读改后的源码；**[真表]** = 本轮只读直读 `Unit_AW1.idx`（`_tmp/round129_un1520_probe.log`）/ 夹具实测；**[已证]** = docs/275..282 静态取证/上一轮实测。

## 0. 状态

- [x] 基线：HEAD / 工作树 / release 指纹核对（见上）。
- [x] 只读真表复核（`_tmp/round129_un1520_probe.log`，复用 `_tmp/round128_mu104_probe.py`）：`Unit_AW1.idx` `[UN1520] records=224` —— `#190=7` 槽、`#300=ou22_Turret_01`、`#301..#304=0,0,0,0`、`#305=OFF`、`#306=330`、`#308=WE821`、`#309=2`、`#310=muzzle01_1`、`#311=muzzle01_2`。**UN1520 是 MU104 与 MU105 共用的单位类型表** → MU105 槽0 与 MU104 完全一致（2 管 / 错峰 0.330s / muzzle01_1..2 / 炮塔 ou22_Turret_01 / 限位全 0；WE821 的射程/威力/冷却等在 WE821 profile，同表同 profile）。
- [x] 阶段 A（代码泛化落盘，编译通过）：`m1_real_we821: Vec<M1RealWe821Owner>`（per-owner）+ `m1_real_we821_au` 多 owner 表 + `M1_REAL_WE821_PAIRS` 两行；共享开关 `M1_ENABLE_MU104_WE821=false`；MU105 停点 3800；`M1RealWe821Owner` / `M1RealWe821OwnerSnapshot` 改名；`OWNER_TYPE_MU105 = OWNER_TYPE_MU104 = 0x1500`（weapon.rs，别名单列）。
- [x] 阶段 B：MU105-only 夹具 `enable_m1_mu105_only_fixture_for_test` / `start_mu105_we821_for_test`；route 逐 owner（`m1_real_we821_route_for`）；占位让位改 `Vec<usize>`；`issue_all_attack` 遍历表。
- [x] 阶段 C（定向）：Round128 三条 + Round129 两条 → **5 passed / 0 failed**（`_tmp/round129_targeted_r128.log`、`_tmp/round129_mu105_tests_final.log`）；合并 `-- m1_mu10 un1520` → **16 passed / 0 failed**（`_tmp/round129_targeted_all.log`）。
- [x] 阶段 D（回归全部完成）：全量单测 **1923 passed / 0 failed / 10 ignored**（= 基线 1921 + 2）；三形态 check exit 0（警告计数与 Round128 同日志：55 / 9 / 13）；release 重编 `A52D6BEC…`（16:34:49 / 11,120,128 B）；`check_slg_m2_beam.py` **97/0**；`check_slg_hud.py` **102/0**；`check_slg_gate.py` **8/8 PASS**（exit 0；首次即通过，无 dt 抖动）；`behavior_evidence` **21/0**；默认关 0111/0121 outcome/frames/shots 同基线、五图 / 0121 图逐项同哈希、默认日志 `[SLG-WE821`/`[SLG-WE810`/`[SLG-WE400`/`[SLG-WE100` 各 0 次（§6）；台账漂移未观察到。
- [x] docs/283 定稿。

**结论（阶段 A–D + 回归全部完成）：`M1_ENABLE_MU104_WE821` 仍是默认 `false` 的共享开关，现在同时管 MU104（第五实例）+ MU105（第六实例，per-owner Vec 泛化）；默认关时 0111/0121 逐项不变；Round128 三条测试仍逐位绿（switch_on 仍 1802 帧、断言零改动）；MU105 验收夹具全链通过（state1 f=5751 → 停点 3800 f=5802 → 两管错峰 → 制导 → 10 发命中 raw 3150 → f=7469 击毁 MU201 → 占位零结算）。不 commit/push。**

## 1. 真表 / 初始 au

- UN1520 槽0（[真表] 本轮探针，原文见 `_tmp/round129_un1520_probe.log`）：与 MU104 同表同行 → `WE821`、2 管、`#306=330` ms 错峰、`muzzle01_1/2`、`ou22_Turret_01`、限位全 0。**MU105 与 MU104 同型同武器**，复用同一个 `WE821` / `WE821_SLOT` / `WE821_UNIT_SKELETON` / `WE821_MUZZLE_FRAMES` / `WE821_TURRET_FRAME`，**零新数值**。
- au 出生帧：**MU105 = `FRIENDLY03` `(4200,-1200,-14600)`**；到 `ENEMY01` MU201 `(-11300,600,6000)` 的距离 **25842.793**（docs/276 §1 表 / docs/282 §1；本轮夹具首帧实测 `owner_pos=[4200,-1200,-14600]`、`dist=25842.793`，[源码] 断言）。
- `owner_type`：MU104/MU105 = UN1520 / PI1500 → **0x1500**（docs/277 §1.3）。本轮在 `weapon.rs` 加别名 `OWNER_TYPE_MU105: u16 = OWNER_TYPE_MU104`（同值 0x1500，只为语义清晰；不改 MU104 路径）。

## 2. 设计：把第五实例泛化成 per-owner Vec（共享同一个开关）

选 **(a) 泛化**（不是复制）：

| 维度 | Round128（MU104 第五实例） | Round129（共享开关下的 WE821 家族） |
|---|---|---|
| 表 | `M1_REAL_WE821_PAIRS = [(0x0111,"MU104","MU201")]` | `[(0x0111,"MU104","MU201"), (0x0111,"MU105","MU201")]`（同 payload 多行 = 多 owner，表顺序 MU104 → MU105） |
| 按 payload 查 | `m1_real_we821_for_payload` | 保留为「第一行」（Round128 接口）；新增 `m1_real_we821_pairs_for_payload -> Vec`（全部行，表顺序） |
| 开关 | `M1_ENABLE_MU104_WE821=false` 只管 MU104 | **同一常量**管 MU104 + MU105（名称不变；默认仍 false）。打开 → 表内每个 owner 各自建态；关闭 → 两个 owner 都不建态、不读 au、不驱动、不让位 |
| au 读数 | `m1_real_mu104_au: Option<…>`（只读 MU104） | `m1_real_we821_au: Vec<(owner_id, target_id, owner_rows, target_rows)>`；`enable_mu104 && payload==0x0111` 时按表顺序对每个 owner 调 `read_m1_real_au_rows`（MU104=FRIENDLY02、MU105=FRIENDLY03，目标 ENEMY01）；读不到某个 owner → 该 owner 不建；默认关 → 空表（不读文件、`files_read` 不变） |
| 运行态 | `m1_real_mu104: Option<M1RealMu104>` | `m1_real_we821: Vec<M1RealWe821Owner>`（类型改名；每 owner 自己的 `MotionUnitState` / `MoveTask` / `aw_state` / `M1RealWe821`） |
| route | `m1_real_mu104_route()` | `m1_real_we821_route_for(owner_id)`（同一套开关/血活/ATTACK/debug 门 + 夹具过滤） |
| 每 tick | `m1_real_mu104_step` | `m1_real_we821_step`：按表顺序逐 owner 惰性 `init(owner_id)`；然后 `take Vec` → 逐个 `step_one(st, dt)` → 收回；**顺序固定 MU104 先、MU105 后** |
| 单体步进 | `m1_real_mu104_step` 主体 | `m1_real_we821_step_one`：原主体逐字保留；停点/日志标签按 owner 取（`m1_real_standoff_for_owner(owner_id)` = 3800；`m1_real_we821_label`：MU104=「MU104 第五实例」原文、MU105=「MU105 第六实例」） |
| 建态 | `m1_real_mu104_init` | `m1_real_we821_init(owner_id)`：按 owner 找表行与 au 行；同一套 `MotionUnitState::un1520_from_world_rows`（UN1520 真表）、坐标桥（MU201=ENEMY01 幂等 + owner 自己的 au）、`m1_real_build_we821` |
| 火控/弹体 | 按 MU104 | 同一 `ProfileFireControl::from_profile(WE821_SLOT, WE821)` + `We821Missiles`；`owner_type`：MU104→`OWNER_TYPE_MU104`，MU105→`OWNER_TYPE_MU105`（同 0x1500）；`owner_rng_threshold_sum` 各自 `CombatStats` 实取（同 PI1500 0.10）；`fuel` 读/写各自的 `units[owner].fuel` |
| 目标 HP 账 | 共享 `units[MU201].hp` | **仍然共享同一份** `units[MU201].hp`；同一 tick MU104 先结算，MU105 后结算立即可见（目标已死 → 后手不再火控、在飞弹继续推进到 TargetDead） |
| 占位 | `m1_real_mu104_owner_idx() -> Option<usize>` | `m1_real_we821_owner_idxs() -> Vec<usize>`；占位循环 `m1_we821_owners.contains(&i) → continue`；`issue_all_attack` 对表里每行各自显式钉 `owner→MU201` |
| 快照接口 | `m1_real_mu104_snapshot()` / `m1_real_we821_stats()` | 保留（= `…owner_snapshot("MU104")` / `…stats_for_owner("MU104")`，Round128 测试零改）；新增 `m1_real_we821_owner_snapshot(owner_id)` / `m1_real_we821_stats_for_owner(owner_id)` / `m1_real_mu105_snapshot()` / `m1_real_we821_stats_mu105()` |
| 夹具 | `m1_mu104_only_fixture` | 保留（现在还限定 WE821 家族里只有 MU104 建态 → Round128 的垂直验收仍 MU104-only、逐位不变）；新增 `m1_mu105_only_fixture`：只让 MU105 建态（MU104 不建）；`enable_m1_mu105_only_fixture_for_test` / `start_mu105_we821_for_test`（与 `start_mu104_we821_for_test` 同一共享开关）。旧夹具（MU100/102/103 only、`force_m1_real_off_for_test`、`placeholder_damage_suppressed`）加 `m1_real_we821.clear()` / `m1_mu105_only_fixture` |
| 默认关 | `m1_mu104_we821_on=false` → 空操作 | 同（`m1_mu104_we821_on=false` → `pairs_for_payload` 仍返回两行，但 route 首行 `!on` → false；`m1_real_we821` 空 → 不建/不推进/不让位/不钉目标；au 表空 → 不读文件）。**0111/0121 默认路径逐字不变** |

**没有改的**：`M1_ENABLE_MU100_WE100` / `M1_ENABLE_MU102_WE400` / `M1_ENABLE_MU103_WE810`（仍 false）、`M1_ENABLE_MU104_WE821`（仍 false）、`M1_REAL_PAIRS` / `M1_REAL_STANDOFF` / `M1_REAL_WE100_PAIRS` / `M1_REAL_WE400_PAIRS` / `M1_REAL_WE810_PAIRS`、`WE821` / `WeaponProfile` / `ProfileFireControl` / `We821Missiles` / `slew_turret_479560`、`MoveSpec::un1520` / `MotionUnitState::un1520_from_world_rows`、任何数值/阈值/验证脚本/台账。

## 3. 验收夹具（`#[cfg(test)]`；默认 0111 行为未改）

### 3.1 为什么只能用夹具

默认 0111 关着共享开关 → 两个 owner 都不建态、不读 `FRIENDLY02`/`FRIENDLY03`/`ENEMY01` 的 au 帧、不建 WE821；默认局实测 29.32s 全歼（code=1 @f=1767 → 1806 帧 Advance）。MU105 初距 25842.793、UN1520 `A=40`、`s_max_normal=240`：MU105-only 夹具实测进 state1 在 **f=5751（t≈95.85s，dist 3988.5923）**、判停 **f=5802（t≈96.7s）**、击毁 **f=7469（t≈124.5s）** → 默认局完全看不到 WE821。验收用 `#[cfg(all(feature = "slg-real", test))]` 夹具（生产路径没有入口）。

### 3.2 两条新测试（`apps/desktop/src/modes/slg/tests/mod.rs` 末尾）

| 测试 | 断言摘要 |
|---|---|
| `m1_mu105_we821_sixth_instance_vertical_slice` | `start_mu105_we821_for_test(0x0111)`（= 共享开关开，多读 `FRIENDLY02`/`FRIENDLY03`/`ENEMY01`）+ `enable_m1_mu105_only_fixture_for_test`（只放行 MU105；压占位伤害）→ 首帧坐标桥/初值 → state1 → 停 3800 → 两管错峰 → 制导 → 命中 → raw 3150 → MU201 HP 0 → 占位零结算（§3.3 全表）。 |
| `m1_mu105_we821_switch_on_default_rules_shared_switch_builds_both_owners` | 共享开关开 + **默认规则**：MU104 与 MU105 **同时**被真实 489E50 接管；Round128 的 switch_on 结果逐位不变（Advance / code=1 / 1767 判 / **1802 帧**）；MU105 自己 frames=1767、stopped=false、未进 state1、占位零开火、WE821 零驱动/零发弹，hp 6666（被 EF 占位伤害）、fuel 9950（§4）。 |

### 3.3 MU105 验收数字（`m1_mu105_we821_sixth_instance_vertical_slice` 实测，确定性 1/60s）

```
[MU105-WE821-ACCEPT] state1=f5751 d=3988.5923 | stop=f5802 d=3798.7593 frames=5801 pos=[-9019.162, 335.11703, 2973.7502] |
  theta_min=[0.10653118, 19.220812]° theta_first=[0.10653118, inf]° |
  launched=12 (volleys=6, barrels=[6, 6]) hits=10 raw=3150×10 (formula=31500, hp_applied=30000) |
  mu201_hp=0 killed_by=Some("WE821") kill=fSome(7469) |
  hit_frames=[6161, 6183, 6469, 6497, 6794, 6821, 7116, 7148, 7441, 7469] |
  age0=6.7500334s traveled0=3592.8931 speed0=600.0000 | max_speed=600 min_speed=301.66666 max_turn=0.0058287857 guidance_hits=10 |
  mu105_fuel=9768 | mu105_placeholder_shots=0 | beam_logs=0 | expired(dead=2, maxage=0) | first_fire=Some(5756)
```

| 验收点 | 实测 | 断言 |
|---|---|---|
| 坐标桥 | MU105 = `(4200,-1200,-14600)`（FRIENDLY03）、MU201 = `(-11300,600,6000)`（ENEMY01） | 逐位相等 |
| 初距 | **25842.793** | `abs(…−25842.793)<0.01` |
| 首帧初值 | `owner_idx=5`、`target_idx=6`、frames=1、task_state=0、aw_state=0、fuel=10000（#102）；`initial_cooldown=0`、`initial_preheat=0`、`initial_timers=[95000.0, 95000.0]`、`initial_fuel=10000`、`driven_ticks=0` | 等值 |
| 夹具隔离 | `m1_real_mu104_snapshot()==None`、`m1_real_we821_stats()==None`、MU100/MU102/MU103 快照 None、WE100/WE400/WE810 统计 None | 等值 |
| 进 state1（dist<far=4000） | **f=5751**（t≈95.85s），`first_state1=Some((5751, 3988.5923))`；`aw_state=1`、`task_state=1` | 帧=5751；`3988.5923±0.01`；`<4000 && >3900` |
| 首候选（0.1s 预热节拍） | **f=5756**；首候选帧只有 0 号管：`θ=[0.10653118, inf]`；1 号管 19 帧后（f=5775）才出现 θ≈19.2208° | `first_attempt_frame==Some(5756)`；`first_would_fire_frame==Some(5756)`；`first_candidate_theta_deg[1]==inf` |
| 两管 θ / 炮塔不转 | `min_theta_deg=[0.10653118, 19.220812]`（均 ≤ 30° 容差；与 MU104 的 [0.0989, 19.2252] 略差来自 FRIENDLY03 方向的不同几何，不是改配置）；`rejected_angle=0` | 逐管 ≤30°；≈实测 ±1e-3 |
| 停点 | **f=5802**（t≈96.7s），dist=**3798.7593**（`dist<=3800` 首个 tick）；冻结后 dist 不变；`frames=5801`；`task_state=1`、`aw_state=1`；pos=(-9019.162,335.11703,2973.7502) | 帧=5802；`abs(stop−3800)≤10`；≈3798.7593±0.01；∈[2000,4000]；`<4000 && >500`；`frames==stop_frame−1`；pos 逐位 |
| 两管错峰 0.33s | 第 1 轮：f=5756 `shot=0 barrel=0` → f=5775 `shot=1 barrel=1`（19 帧≈0.3167s，离散相位）；第 2 轮 f=6080/6099；末轮第 2 管 f=7395 | `would_fire_barrel==[6,6]`、`would_fire_barrel_2==0`、`would_fire==shots_spawned==12`；日志含 f=5756/5775/6080/6099 的 LAUNCH 行；去重日志恰 12 条 ` LAUNCH] shot=` |
| 冷却 5.0s | 各轮 0 号管 f=5756→6080→…（每轮 +324 帧 = 5.4s，含重装节拍）；末轮 f=7395（= 5756 + 5×324 + 19） | `last_would_fire_frame==Some(7395)`；`cooldown_blocked_gates==280` |
| 火控驱动 | `driven_ticks=state1_ticks=1718`（=7469−5751）；`state2_ticks=0`；`preheat_blocked_ticks=1432`；`cooldown_blocked_gates=280`；`reloads=6`；`candidate_attempts=12`；`would_fire=12`；`ammo_fuel_spent=12` | 等值 |
| 门 | `rejected_outer=0`、`rejected_angle=0`、`rejected_fuel=0`、`rejected_range=0`、`class_blocked_gates=0`、`barrel_blocked_gates=0` | 等值（进 state1 时 dist 3988.59 已在射程内 → 0 次 Range 拒） |
| RNG 非确定 | `fired_rng_substituted=12`、`fired_rng_certain=0`；LAUNCH 日志 `rng_threshold_sum=0.10`、`rng_substituted=true`、`owner_type=0x1500` | 12/0；日志含 `rng_substituted=true` |
| 实发/实中 | `launched=12`（6 轮）、`hits=10`、`hits_hp_applied=10`、`hit_formula_damage_total=31500`、`hit_damage_total=30000` | 等值 |
| 每发伤害 | 10 条 `hit_rows` 全部 `raw=3150.0`、`dmg=3150`、`power=3000`、`gate_open && hp_applied`；`hp_before=30000−3150·i`、`hp_after=max(0,hp_before−3150)`；第 10 发前 1650 → 后 0 | 逐条 |
| MU201 HP 账 | 30000 → 26850 → 23700 → 20550 → 17400 → 14250 → 11100 → 7950 → 4800 → 1650 → **0**（第 10 发 f=7469）；公式合计 31500 / HP 实扣 30000 | 等值 |
| 命中帧 | `[6161, 6183, 6469, 6497, 6794, 6821, 7116, 7148, 7441, 7469]`；末条 7469 = 击毁帧 | 逐条 |
| 命中几何 | 10 条：`(speed,traveled,age)` 每发 `speed=600.0`、`traveled∈(3000,3700)`、`age∈(6.0,7.0)`；首条 `(600.00, 3592.8931, 6.7500334s)`；`hit_geometry` 10 条 `|offsetLocal|∈(0,0.5R]`、`closestDist≤R`、`aimPoint` 距球心 `(-11295.53,588.733,5968.416)` ≤R（首条：aim=(-11285.9,581.83704,6004.292)、offset=(-10.232726,-18.16298,-10.607737)、closestDist=161.95047、R=166.47588） | 逐条 + 首条容差 |
| 弹体运动诊断 | `max_speed_seen=600`、`min_speed_seen=301.66666`、`max_turn_step_rad=0.0058287857`（≤ dt×20°/s + 2e-5）、`hits_during_guidance=10` | 逐项（同 Round128 口径） |
| 目标阵亡后 | `expired_target_dead=2`（12−10，在飞的 2 发）；`expired_max_age=0`、`expired_range=0` | 等值 |
| 击毁 | `alive=false`、`hp=0`、`killed_by=Some("WE821")`、`ef_destroyed_by_aw_for_test()==1`、`MU105 alive=true`、KILL 日志 `KILL：MU201 被 MU105 槽0 真实 WE821` | 等值 |
| 燃料 | MU105 10000 → **9768** = 10000 − 12 发×1 − floor(走 ~22044/1000)=22 ×10；写回 `M1Unit.fuel` 与快照 fuel | 等值 |
| 不被占位重复结算 | MU105 占位 `shots_fired` 恒 0、`cooldown` 恒 0；MU104 占位 `shots_fired` 恒 0（本夹具 `n=0` 压制全部占位伤害）；MU201 `hits_taken` 恒 0；无 `[M1占位 t=` 日志 | 等值 |
| 零 `step_beam_unit` / 夹具隔离 | 无 `[M2-0x1002`、`[SLG-WE200`、`[SLG-WE670`、`[SLG-WE100`、`[SLG-WE400`、`[SLG-WE810` 日志；无 `setup（MU104 第五实例` / `setup（默认可玩流程第五实例`；无 `MU105 已阵亡` | 不存在 |
| 日志 | setup（MU105 第六实例：UN1520 真表 12 值 + 停点 3800 口径 + 骨架 48 帧）/ state1（f=5751）/ 停进（f=5802，写明「MU105 是 UN1520，不是 0x1002 类」）/ LAUNCH（θ、range、`E+0=2081 E+8=3000 E+16=1 E+20=300 E+48=20.0 E+68=1 E+72=1`、`raw=3150.0000 → dmg=3150`、`owner_type=0x1500`、`rng_threshold_sum=0.10`、`rng_substituted=true`）/ HIT（speed=600、age、aimPoint/offsetLocal、closestDist、raw/dmg/HP before→after/gate/hpApplied）/ KILL / EXPIRE（2 条 TargetDead） | 关键字段均出现 |
| 其他 | `last_code=None`、`busy()` 仍真；`m1_real_we821_owner_snapshot("MU105").owner_idx==Some(5)` | 等值 |

**timeline（观测，确定性 1/60s）**：f=1 首帧（MU105=`FRIENDLY03` `(4200,-1200,-14600)`，初距 25842.79）；f=5751 进 state1（dist 3988.59；aw_state=1）；f=5756 首候选 + 0 号管首发（θ=0.1065°）；f=5775 1 号管首发（θ=19.2208°，错峰 0.33s）；f=5802 判停 dist=3798.76；**f=6161 / 6183 首轮两发命中**（age≈6.75s，speed=600）→ HP 30000→26850→23700；第二轮 f=6080/6099 发射 → f=6469/6497 命中；… 第六轮 f=7376/7395 → f=7441/7469 命中，**f=7469 第 10 发命中 → HP 0 → 击毁**（`killed_by=WE821`）；之后 2 发在飞弹 TargetDead（f=7469 当帧即停，`loop` 条件看 MU201 alive）。**默认关时整族一行都不跑**（`M1_ENABLE_MU104_WE821=false`）；默认局看不到 WE821（§3.1）。

## 4. 共享开关开 + 默认规则：两个 owner 都真实（文档化，不是可玩性验收）

`m1_mu105_we821_switch_on_default_rules_shared_switch_builds_both_owners`（`start_mu105_we821_for_test`，**不**启用 only 夹具、默认规则全开；`attach_real3d_for_test(0x0111)`）实测：

- `frames=1802`、`outcome=Some(Advance)`、`last_code=Some(1)`。**与 Round128 MU104-only switch_on 逐位相同**（Round128 的 `m1_mu104_we821_switch_on_default_rules_owner_sunk_at_f158_so_switch_stays_off` 在本轮共享开关下仍 **passed**，其断言未改成新数值）。
- MU104 第五实例：`frames=158`、`stopped=true`、`stopped_at=Some((159, 18109.58))`、`owner_pos=(-3318.6895,1098.8314,-10248.283)`、`fuel=10000`（同 Round128）。
- MU105 第六实例**也建态**（`setup（MU105 第六实例` + `setup（默认可玩流程第六实例` 各 1 次）：`frames=1767`、`stopped=false`、`stopped_at=None`、`dist=19920.682`、`owner_pos=(656.7795,-788.5418,-9872.647)`、`task_state=0`、`aw_state=0`、`first_state1=None`、`fuel=9950`（= 10000 − floor(走 ~5910/1000)=5×10）、`alive=true`、`hp=6666`（被 EF 占位伤害过）、占位 `shots_fired=0`、`cooldown=0`、`target_mu=Some("MU201")`。
- 两个 owner 的 WE821 都**零驱动/零发弹/零命中**（`driven_ticks=0`、`shots_spawned=0`、`hits=0`、`would_fire=0`、`first_fire_frame=None`）；`[SLG-WE821` 行里没有 ` LAUNCH] shot=` / ` HIT] shot=`；MU104 的 `已阵亡 → 停止接近` 日志仍在。
- 结论：共享开关把 MU104 + MU105 **同时**交给真实规则；默认 0111 的占位平衡因此变化（MU104 占位零开火且 f=158 阵亡；MU105 占位零开火、只挨打），但全歼判定帧（f=1767）与收尾（1802 帧 Advance）与 Round128 的 MU104-only switch_on **一致** → Round128 的 3 条测试仍逐位绿。**共享开关必须保持默认 `false`**（默认关是 1806 帧）。

## 5. 既有断言的最小改动（诚实记录）

| 位置（tests/mod.rs） | 旧 | 新 | 理由 |
|---|---|---|---|
| Round126 `m1_mu102_we400_switch_off_…` 停点断言 | `m1_real_standoff_for_owner("MU105") == None`（「未接的 owner」） | `"MU105" == Some(3800.0)`；新增 `"MU106" == None` | MU105 本轮接上自己的停点 3800；「未接的 owner 无停点」改由不存在的 MU106 钉住 |
| Round127 `m1_mu103_we810_switch_off_…` 停点断言 | 同上 | 同上 | 同上 |
| Round128 `m1_mu104_we821_switch_off_…` | `"MU105" == None`；`M1_REAL_WE821_PAIRS == [(0x0111,"MU104","MU201")]` | `"MU105" == Some(3800.0)`；`"MU106" == None`；表 = `[(0x0111,"MU104","MU201"), (0x0111,"MU105","MU201")]`；补 `m1_real_we821_for_payload(0x0111)==Some(("MU104","MU201"))`（仍第一行）与 `m1_real_we821_pairs_for_payload(0x0111)==[("MU104","MU201"),("MU105","MU201")]`；补默认关时 `m1_real_mu105_snapshot()==None` / `m1_real_we821_stats_mu105()==None` | 表从 1 行变 2 行是 MU105 接入的**预期结果**；不是放宽，反而多钉了 MU105 默认关 |
| Round128 `m1_mu104_we821_fifth_instance_vertical_slice` | — | **零改动**（仍 passed；MU104-only 夹具让它仍只建 MU104，f=5507 等全部实测值不变） | 泛化保持旧夹具语义 |
| Round128 `m1_mu104_we821_switch_on_default_rules_owner_sunk_at_f158_so_switch_stays_off` | — | **零改动**（仍 passed；共享开关下 MU105 也真实，但 outcome/frames/last_code 未变，仍是 1802 / Advance / code=1 @1767） | 实测兼容；新增 §4 测试补 MU105 观测 |

未改任何数值、阈值、验证脚本、台账文件；未加新开关。

## 6. 回归（全部实跑）

### 6.1 单测 / 三形态 / 构建 / release

| 项 | 结果 | 日志 |
|---|---|---|
| 全量 `cargo test -p desktop --bin desktop --offline` | **1923 passed / 0 failed / 10 ignored**（finished in 101.66s；基线 1921 passed → **+2**：`tests/mod.rs` 两条新测试；零删除/零 ignore 新增） | `_tmp/round129_full_test.log` |
| 定向 `-- m1_mu105_we821 --nocapture` | **2 passed / 0 failed** | `_tmp/round129_mu105_tests_final.log` |
| 定向 `-- m1_mu10 un1520`（Round125 M100 / M102 / M103 / M104 / M105 + un1520） | **16 passed / 0 failed**（14 + 2；含 Round128 三条全部 passed） | `_tmp/round129_targeted_all.log` |
| Round128 三条原样重跑 `-- m1_mu104_we821 --nocapture` | **3 passed / 0 failed**（与 Round128 日志同样的 3 条；垂直验收仍 f=5507；switch_on 仍 f=1802） | `_tmp/round129_targeted_r128.log` |
| `cargo check -p desktop --offline` | exit 0；警告 **55**（= Round128 同日志计数 `generated 55 warnings`；docs/282 表里写的 58 为按 "warning:" 行计数口径） | `_tmp/round129_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0；警告 **9**（= Round128 同日志计数） | `_tmp/round129_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0；警告 **13**（= Round128 同日志计数） | `_tmp/round129_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | exit 0；`Finished release profile [optimized] target(s) in 35.38s` | `_tmp/round129_build_release.log` |

`git diff --check` exit 0；三个源文件工作树行尾 `i/lf w/lf`（无 CRLF 变更）。未做全仓 `cargo fmt`。**未 commit / 未 push**；`git status --short` = 3 个源文件 M + 本文 `??`（`_tmp` 探针/日志不入库）。
`git diff --numstat`：`scene.rs` +296/−119、`tests/mod.rs` +458/−5、`weapon.rs` +3/−0。

**release 基线 → 本轮**：`target\release\desktop.exe`
- 基线（开工实测）：2026-12-26 15:43:46 / 11,092,480 B / SHA-256 `2F487236B862973DA33964D3BEBD70C303902A1C9CDE9AB4BA583A88FFFB9FA9`
- **本轮（重编后实测）：2026-12-26 16:34:49 / 11,120,128 B / SHA-256 `A52D6BEC4C051CA95D33E04F6AA79BCA01CDFC45140DCC4E8033B73CBFFCBAF2`**
- 大小 11,092,480 → 11,120,128 B（+27,648）；exe mtime 16:34:49 晚于全部改后源文件（weapon.rs 16:18:43 / scene.rs 16:22:10 / tests/mod.rs 16:30:52）。

### 6.2 脚本回归（在本轮 release `A52D6BEC…` 上实跑；`PYTHONIOENCODING=utf-8`）

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py`（单独重跑） | **通过断言 97，失败 0**，exit 0（含 `[4/5] adv-slg --no-m`；首次即通过，未遇 dt 抖动） | `_tmp/round129_check_m2_beam.log`、`_tmp/m2_selftest/` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/round129_check_hud.log` |
| `tools/verify/check_slg_gate.py`（整条重跑） | **8/8 PASS**，exit 0（slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round129_check_slg_gate.log`、`_tmp/slg_gate/` |
| `behavior_evidence`（gate 内） | **21 passed / 0 failed** → 未观察到台账漂移；本轮未改台账 | `_tmp/slg_gate/behavior_evidence.log` |
| `input_audit`（gate 内） | **11 passed / 0 failed** | `_tmp/slg_gate/input_audit.log` |
| `hud_fade_unit` / `hud_unit` / `rat_clock_unit`（gate 内） | 1/0 · 8/0 · 1/0 passed | `_tmp/slg_gate/` |
| `third_direction --strict`（gate 内） | PASS（「未发现调试开关在业务文件里被实际读取」「方向 ③ 全部已登记」） | `_tmp/slg_gate/third_direction.log` |

### 6.3 开关关时 0111 / 0121 逐项同哈希（release 实跑，gate 内；`_tmp/m2_selftest/`）

| 路线 | 实测 | 与基线（docs/282 §5.3） |
|---|---|---|
| 0111 `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5`（脚本 PASS） | 同 outcome/frames/shots |
| 0121 `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7`（脚本 PASS） | 同 outcome/frames/shots |

**0111 五图**（SHA-256 前 16 位，`_tmp/m2_selftest/default/` 实算）：`slg_0111_01_waiting=E66A19EBB786A1DA` / `02_after_command=62D46DAD91007D16` / `03_mid=C195789FE8361E55` / `04_verdict=54D93D195E9C9AAD` / `05_finished=2241F28C4B424F14` —— **逐一与 docs/282 §5.3 基线相同**。
**0121**（`_tmp/m2_selftest/result0121/` 实算）：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5` —— **与 docs/282 §5.3 基线相同**；`result_01` 由脚本 `expect_hash` 钉住并 PASS（脚本退出 0）。
**默认日志里 `[SLG-WE821` / `[SLG-WE810` / `[SLG-WE400` / `[SLG-WE100` 出现 0 次**（`default.log`、`result0121.log` 实算均 0）→ 默认关：零第五/第六实例 setup/火控/制导，也未串开第二/三/四实例。
**台账漂移：未观察到**（`behavior_evidence` 21/0、`third_direction --strict` PASS、`git status --short` 无台账文件改动）。

## 7. 改了什么（文件 / 位置，行号为改后工作树）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | 常量/表：`M1_ENABLE_MU104_WE821` 注释改为 WE821 家族共享开关（仍 `= false`）、`M1_REAL_WE821_PAIRS` 两行（L559）、`m1_real_we821_pairs_for_payload`（L575，新增）、`M1_REAL_MU105_STANDOFF=3800.0`（L595）+ `m1_real_standoff_for_owner("MU105")`、`m1_real_we821_label` / `m1_real_we821_ordinal`。类型：`M1RealMu104` → `M1RealWe821Owner`（L1087）、`M1RealMu104Snapshot` → `M1RealWe821OwnerSnapshot`（L1110 附近）。字段：`m1_real_mu104_au: Option<…>` → `m1_real_we821_au: Vec<(owner,target,owner_rows,target_rows)>`（L2619）、`m1_real_mu104: Option<…>` → `m1_real_we821: Vec<M1RealWe821Owner>`（L2624）、新增 `m1_mu105_only_fixture`（L2668）。`start_with_opts`：按表 loop 读每个 owner 的 au（L3081–3092）；`step_units` 调 `m1_real_we821_step`（L3336）；占位让位改 `m1_real_we821_owner_idxs()` / `contains(&i)`（L3371 附近）。实现：`m1_real_we821_route_for`（L6433）、`m1_real_we821_owner_idxs`（L6475）、`m1_real_we821_step`（L6483）、`m1_real_we821_step_one`（L6510）、`m1_real_we821_init`（L6633）、`m1_real_build_we821`（L6775，日志/失败文案按 owner，MU104 原文保持）、`m1_real_drive_we821(&mut self, st: &mut M1RealWe821Owner, …)`（L6952；`owner_type` 按 owner 取 `OWNER_TYPE_MU104`/`OWNER_TYPE_MU105`，同 0x1500）。快照：`m1_real_we821_owner_snapshot`（L8126）/ `m1_real_mu105_snapshot`（L8159）/ `m1_real_we821_stats_for_owner`（L8165）/ `m1_real_we821_stats_mu105`（L8232），保留 `m1_real_mu104_snapshot` / `m1_real_we821_stats` 委托 MU104。夹具：新增 `enable_m1_mu105_only_fixture_for_test`（L8369）/ `start_mu105_we821_for_test`（L8400）；`enable_m1_mu104_only_fixture_for_test` 补 `m1_real_we821.clear()`；4 处旧 `self.m1_real_mu104 = None` → `self.m1_real_we821.clear()`；`m1_real_approach_step` / `m1_real_mu100_route` / `m1_real_mu102_route` / `m1_real_mu103_route` / `placeholder_damage_suppressed` 加 `m1_mu105_only_fixture` 分支。`issue_all_attack` 的 WE821 钉目标改 `for (owner_id,target_id) in m1_real_we821_pairs_for_payload(...)`。 |
| `apps/desktop/src/modes/slg/weapon.rs` | 仅新增 `pub(crate) const OWNER_TYPE_MU105: u16 = OWNER_TYPE_MU104;`（L1242，值同 0x1500）。未改火控/公式/数值/既有断言。 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | 末尾新增 2 条测试：`m1_mu105_we821_sixth_instance_vertical_slice`（L8850）、`m1_mu105_we821_switch_on_default_rules_shared_switch_builds_both_owners`（L9185）；既有断言最小改动见 §5（Round126/127/128 的停点/表断言）。Round128 垂直验收与 switch_on 两条测试零改动。 |
| `docs/283-…md` | 本文。 |
| `_tmp/round129_un1520_probe.log` 等 | 只读探针/测试日志/脚本日志（不入库）。 |

未改：`M1_ENABLE_MU100_WE100` / `M1_ENABLE_MU102_WE400` / `M1_ENABLE_MU103_WE810`（仍 false）、`M1_ENABLE_MU104_WE821`（仍 false）、`M1_REAL_PAIRS` / `M1_REAL_STANDOFF` / `M1_REAL_WE100_PAIRS` / `M1_REAL_WE400_PAIRS` / `M1_REAL_WE810_PAIRS`、`move.rs`（`MoveSpec::un1520` 等）、`WE821` / `WeaponProfile` / `ProfileFireControl` / `We821Missiles` / `slew_turret_479560`、任何验证脚本、任何台账文件、`Cargo.toml`/lock。

## 8. 限制 / 未完成 / 口径

1. **默认关**：`M1_ENABLE_MU104_WE821` 仍 `false`（现在同时管 MU104 + MU105）；默认 0111/0121 逐字不变（§6.3 哈希同基线）；没有新增 CLI 入口；验收只用 `#[cfg(test)]` 夹具（与 Round125–128 同口径）。
2. **共享开关开仍是 NO-GO**：默认规则下 MU104 仍在 f=158 被 EF 占位 MU206 击毁、f=159 判停；MU105 也真实（frames=1767、hp 6666、未被击毁）→ 两个 owner 都退出占位攻击者，占位平衡已变；全歼判定仍 f=1767 → 1802 帧 Advance（与 Round128 MU104-only switch_on 同值；默认关是 1806）。**没有把任何既有断言改成新数值**：Round128 的 switch_on 断言原样通过。开关必须保持默认 `false`。
3. **夹具不是默认可玩**：`enable_m1_mu105_only_fixture_for_test` 关掉 MU101 主实例、MU100/MU102/MU103、同族 MU104 并压制全部占位伤害（`n=0`），只为让 MU105 飞完 ~95.85s（state1）并在 ~124.5s 打完 10 发命中；不计作默认可玩，也不声称原版在默认 0111 会这么打。
4. **`owner_type=0x1500`（PI1500 → docs/277 §1.3）是静态真值**；`weapon+64=0x0821` 是命名规律推断（docs/275 §5.1 未证），仍只透传 `WE821.code`（LAUNCH 日志 `E+0=2081`）。`OWNER_TYPE_MU105` 与 MU104 同值，只是别名。
5. **RNG 非确定（PI1500 `v17=0.10<1.0`）**：沿用 `ProfileFireControl` 既定政策 —— `rng_flags_certain=false` 时按 1/1 发弹并置 `rng_substituted=true`；**3150/发只是 1/1 替代分支的标称值**（表值威力 3000）；不声称原版必然 1/1。MU105 实测 12 发全部 `rng_substituted=true`、0 发确定分支。
6. **制导与命中是既有近似**（`We821Missiles`）：线段-球（目标真实模型包围球半径 166.47588、自半径 0）、旧速度积分、`age<13.333334s` 制导 / 之后直飞、20s 到寿、不按累计距离失效；目标局部偏移是 SplitMix64 确定性替身（|offset|≤0.5R）。不是原版 748B CShot / `sub_434B60` 几何碰撞。MU105 实测 10 发全部在制导段命中（age≈6.5–6.8s）。
7. **FX/SE/模型/二级数组未接**：WE821 的 `muzzle_ceffect`/`fire_se`/`hit_ceffect`/`hit_se` 只随 profile/事件存在；`#199..#213` 二级数组（nozzle / 飞行 SE / oe402 模型）不建模、不播；`ou22A_frame.x` 只用于火控帧（真实解析的 `ou22_Turret_01` + 两 muzzle 局部帧 × 该 owner 本 tick 世界矩阵）。
8. **炮塔不转**：WE821 profile `turret_rate=0`、UN1520 `#301..#304=0,0,0,0` → `slew_turret_479560` 立即返回。MU105 两管最小 θ = 0.1065° / 19.2208°（与 MU104 的 0.0989° / 19.2252° 略差，因 `FRIENDLY03` 进场方向不同；都在 30° 容差内，`rejected_angle=0`），不是改配置。
9. **首发在停点之前**：MU105 进 state1（f=5751，dist 3988.59）时已在 WE821 射程 [2000,4000] 内 → f=5756 首候选即首发；f=5802 才判停（dist 3798.76）。
10. **离散节拍**：连续配置错峰 0.33s / 冷却 5.0s 在 1/60s 离散下观测为 19 帧（0.3167s）与每轮 +324 帧（5.4s，含重装节拍）；`max_turn_step_rad=0.0058287857` 与 Round128 同值（f32 acos 舍入，容差 +2e-5，不是改配置）。
11. **只接了槽0 WE821（MU104 与 MU105 都只槽0）**；UN1520 槽1..6 WE820/WE822 未碰。
12. **同 target 共享 HP 账**：两个 owner 都指向 MU201；同一 tick 按表顺序 MU104 先、MU105 后。本轮 MU105-only 夹具里只有 MU105 一个 owner；没有做「两个 owner 同时开火打同一个 MU201」的专门夹具（共享开关下的默认规则测试里两者都远未进 state1，WE821 零发弹）。因此「同 tick 先手击毁 → 后手立即看到目标已死」的代码路径只由既有 We821 驱动逻辑保证（`target_alive` 检查），**未单独实测**。
13. **未完成 / 未做**：`--debug slg` 命令行入口；默认开的新基线；HUD 对 MU104/MU105 真实态的显示改动；多目标/多敌人通用化；四个开关同时开启的组合单测（代码允许并存，夹具互斥已写）；`MU105` 的 `m1_real_mu105_snapshot` 之外的诊断展示。
