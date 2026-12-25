# 273 — Round118：WE810 独立垂直切片（真实 Profile、三管齐射/2s 冷却、炮塔转向、非确定 RNG 与单测）

> 2026-12-25（Round118，子代理 `impl-we810-slice`，树 `tree-135b6a18ab638727`）。**未 commit / 未 push**。
> 起点：`HEAD=bafeeed`，工作树干净。**未使用任何真实鼠标/键盘自动化**；本轮只跑离线单测、`cargo check/build`、release exe 自带 debug 沙箱/自动脚本。
> 基线 release（重编前实测）：2026-12-25 23:24:21 / 10,906,112 B / `E828D33AE390829F14C05BC51A963EF02E983B0F1BBEC93E2121B12A3B732F22`。
> 本轮 release（重编后实测）：**2026-12-26 00:00:28 / 10,906,112 B / `A37DB70505EACD55D45CAB3948007C1BF77B10B3E9B93BEF75E8E62DDEC38886`**。
> 改动文件：`apps/desktop/src/modes/slg/weapon.rs`（+625）、本文；`weapon_shot.rs` **未改**（per-profile FX 参数化在 Round116 已完成）。**没有改 scene.rs / M1_REAL_AW_WEAPONS / 验证脚本 / 台账**。
> 证据主源：`docs/271` §1.1/§1.2/§1.3/§1.4/§3.1/§3.2/§3.3/§4.1/§7.2；交叉引用 `docs/245/247/230/232/236/240`。本轮另用 `tools/iidx_dump.py` 只读直读复核了 `Wepon1.idx` WE810 与 `Unit_AW1.idx` UN1530 槽0（§1.3），没有新造或调整任何数值。

## 0. 一句话 / 交付口径

**做成了“独立垂直切片”，不是默认可玩接入**：新增 WE810 真实 `WeaponProfile`（3 管 / 错峰 0（同帧齐射）/ 冷却 2.0s / 威力 500 / 燃料 5 / 弹速 1500 / 提前量上界 8s / 容差 3° / 散布 3° / 射程 [1000,4000] / mask 0x1C / 炮塔 45°/s、水平限位 165°、垂直窗口 [−10°,60°]）；复用现有 `ProfileFireControl`（含既有 `slew_turret_479560`）与 `WeaponShots`，纯模块夹具跑通 **PI1000→MU201 三管齐射、1/1 替代分支 raw=375.0/发、实扣 1125、HP 30000→28875**；真资产 `ou17A_frame.x` 经 fmt-x 实解命中 `ou17_Turret_01` 与三根 `muzzle01_1/2/3`。

**PI1000 的 `v17=0.20<1.0` → `E+68/E+72` 非确定**：本轮只断言 `rng_substituted=true` 的 1/1 确定性替代分支（375/发）；不声称原版必然 1/1，也不把 375 写成固定伤害。

**默认局 0111/0121 一行行为未改**：`M1_REAL_AW_WEAPONS` 仍 `[(0x0111,"MU101","MU201")]`，outcome/frames/shots 与五图哈希逐项不变（§4.3）。没有 `--debug slg` 的 WE810 入口；WE810 只活在 `#[cfg(test)] mod we810_tests` 里，不冒充真机验收。

## 1. WE810 真值表（实现里用的就是这些）

### 1.1 `WeaponProfile` / UN1530 槽0

| 项 | 实现值 | 证据 |
|---|---|---|
| 单位/槽 | MU103 = UN1530，槽 0 | docs/271 §1.2（`Unit_AW1.idx` #190=6，槽0）；本轮直读 `#308=WE810`、`#190=6` |
| `weapon+64` 类型字 | **暂填 0x0810，未证推断** | docs/271 §1.1 命名规律推断、§7.2 明确未运行时确认；**单测不把 0x0810 当表值断言** |
| 管数 `+56` | 3 | docs/271 §1.2（UN1530 槽0 `#309=3`，`muzzle01_1/2/3`）；本轮直读一致 |
| 错峰 `+52` | 0.0 s（三管同帧齐射） | docs/271 §1.2 `#306=0`；本轮直读 `#306=0` |
| 冷却 `+168` | 2.0 s | docs/271 §1.1 WE810 `#13=2.00`；本轮直读 `#13=2.00` |
| 威力 `+172` | 500 | docs/271 §1.1 `#14=500`；本轮直读一致 |
| 每发燃料 `+180` | 5 | docs/271 §1.1 `#16=5`；本轮直读一致 |
| 弹速 `+184` | 1500 | docs/271 §1.1 `#17=1500`；本轮直读一致 |
| 提前量上界/寿命 `+216` | 8.0 s | docs/271 §1.1 `#19=8`；本轮直读一致 |
| 容差 `+152` | 3°（0.05235988 rad） | docs/271 §1.1 `#10=3`；本轮直读一致 |
| 散布半角 `+156` | 3°（0.05235988 rad） | docs/271 §1.1 `#30=3`；本轮直读一致 |
| 射程 `[min,max]` | [1000, 4000] | docs/271 §1.1 `#12/#11=1000/4000`；本轮直读一致 |
| 兵种掩码 `+148` | 0x1C（CL11/CL12/CL13） | docs/271 §1.1 `#100..#102`；本轮直读 `CL11,CL12,CL13` |
| 转向率 `+188` | 0；`missile_like=false` | docs/271 §1.1/§2.2；`GS1F` 普通高速弹，**不是 0x1002 光束、不是导弹** |
| 炮塔 `+24` | 45°/s = 0.78539816 rad/s（两轴共同速率） | docs/271 §1.2/§3.1 `#301=45`；本轮直读 `#301=45` |
| 炮塔水平限位 `+28` | 165° = 2.8797933 rad | docs/271 §1.2 `#302=165`；本轮直读一致 |
| 炮塔垂直上限 `+32` | 60° = 1.0471976 rad | docs/271 §1.2 `#304=60`；本轮直读一致 |
| 炮塔垂直下限 `+36` | −10° = −0.17453293 rad | docs/271 §1.2 `#303=10`（取负）；本轮直读一致 |
| 骨架 | `ou17A_frame.x` | docs/271 §1.3（UN1530 `#20=ou17A.mox [Mesh] #Frame`）；本轮直读 `#20=ou17A.mox` |
| 炮塔帧 | `ou17_Turret_01` | docs/271 §1.2/§1.3；本轮 fmt-x 实解（§3.2） |
| 三管 muzzle 帧 | `muzzle01_1`, `muzzle01_2`, `muzzle01_3` | docs/271 §1.2/§1.3；本轮 fmt-x 实解（§3.2） |

补充（读表得到、但**不参与本切片**的字段，如实列出）：

- `#15=0.75`：只出现在 `478A80` 的第二次随机阈值 `weapon+176 + E+76 + E+96`（docs/271 §1.1 补充 / docs/245 §3.4），**不参与 4751E0 伤害**；本切片没有建模第二次随机。
- `#51=ON`、`#4..#6` 全 `NULL`（无弹体模型）；`#7=WC04`、`#2=GS1F`。
- `#305=OFF`：UN1530 槽0 初始 OFF，走 `4847C0` 的 `if (!weapon+40) 479090` 路线（docs/271 §1.2）；槽1 的 WE810 是 ON，**不在本切片**。
- `#307=SLGSE_turret01_`：炮塔转动 SE；现有 `WeaponProfile` 无此字段，本切片未存/未播（§5）。
- UN1530 槽0 `#300=ou17_Turret_01`、`#301..#304=45,165,60,10`、`#306=0`、`#309=3`、`#310..#312=muzzle01_1/2/3`（本轮直读，与 docs/271 §1.2 一致）。

### 1.2 CEffect / SE（符号级真值；未编造）

| 项 | WE810 值 | 证据 / 说明 |
|---|---|---|
| `#50` 枪口 CEffect | `SLG_EFFECT_MUZZLE_LargeBeam000` | docs/271 §1.4；本轮直读 `#50` 一致；与 WE670 `#50` 同串（docs/245 §4.1：id 101 → `oe101A.tbl`） |
| `#52` 命中 CEffect | `SLG_EFFECT_HIT_LargeShell000` | docs/271 §1.4；本轮直读 `#52` 一致；与 WE670 `#52` 同串（docs/245 §4.1：id 70 → `oe070A.tbl`） |
| `#8` 开火 SE | `SLGSE_fire02_` | docs/271 §1.4；本轮直读 `#8` 一致；与 WE670 `#8` 同串（docs/245 §4.2：SE#36 → `seb_0502.wav`） |
| `#9` 命中 SE | `SLGSE_hit05_` | docs/271 §1.4；本轮直读 `#9` 一致；与 WE670/WE200 同串（docs/245 §4.2：SE#60 → `seb_0605.wav`） |

> **没有沿用 WE200 的命中 CEffect**：WE810 `#52` 是 `LargeShell000`，WE200/WE100 是 `SmallShell000`，两者不同（单测断言）。
> **符号串与 WE670 逐字相同**：docs/271 §1.4 表值四串与 docs/245 §4 的 WE670 四串一致；该节末尾“其余是新符号”一句与本表/§245 不一致，本轮以表值 + 本轮 `Wepon1.idx` 直读为准。**这是符号级事实**：本轮没有重跑 `SE_Symbol2Number`/`EffectsA` 到编号/wav/tbl 的映射，没有播放/渲染，也不据此声称 WE810 的资产编号已复核或已接入。
> `muzzle_ceffect`/`fire_se` 只作为 profile 数据保存；`We200Event` 只有 `E+148/E+152`（命中 CEffect/SE），`WeaponShots` 本轮不播 FX/SE。没有伪造枪口/开火事件字段。

### 1.3 本轮只读直读复核（没有改表、没有调数值）

用 `tools/iidx_dump.py` 的 `find_file/read_payload/parse`（只读 `D:\ga\Dat`）写两个只读探针，日志：

- `_tmp/round118_we810_probe.py` → `_tmp/round118_we810_probe.log`：`Wepon1.idx <- gadat002.pak #328 comp=27081 decomp=137834 records=4524`；`[WE810]` 段 `#2=GS1F`、`#8=SLGSE_fire02_`、`#9=SLGSE_hit05_`、`#10=3`、`#11=4000`、`#12=1000`、`#13=2.00`、`#14=500`、`#15=0.75`、`#16=5`、`#17=1500`、`#18=0`、`#19=8`、`#30=3`、`#50=SLG_EFFECT_MUZZLE_LargeBeam000`、`#51=ON`、`#52=SLG_EFFECT_HIT_LargeShell000`、`#100..#102=CL11/CL12/CL13`、`#4..#6=NULL`。
- `_tmp/round118_un1530_probe.py` → `_tmp/round118_un1530_probe.log`：`Unit_AW1.idx <- gadat002.pak #252 comp=17052 decomp=82709 records=2616`；`[UN1530]` `#20=ou17A.mox`、`#190=6`、`#300=ou17_Turret_01`、`#301=45`、`#302=165`、`#303=60`、`#304=10`、`#305=OFF`、`#306=0`、`#307=SLGSE_turret01_`、`#308=WE810`、`#309=3`、`#310..#312=muzzle01_1/muzzle01_2/muzzle01_3`。

这两份直读只作为 docs/271 的交叉复核；实现值仍以 docs/271 表值为准，两者一致。

## 2. 实现

### 2.1 `weapon.rs`：WE810 常量组 + `WeaponProfile`

- 新增 WE810 区块（`weapon.rs:303-406`，紧接 WE100 之后）：注释说明证据来源、`0x0810` 未证、`v17=0.20` 非确定政策、与 WE670 的差异、不是 0x1002。
- 常量组（`weapon.rs:325-374`）：`WE810_SLOT/TYPE_CODE/BARREL_COUNT/STAGGER/COOLDOWN/POWER/FUEL_COST/BULLET_SPEED/LEAD_MAX/AIM_TOLERANCE_RAD/SPREAD_HALF_RAD/MAX_RANGE/MIN_RANGE/CLASS_MASK/TURRET_RATE/TURRET_YAW_LIMIT/TURRET_PITCH_HI/TURRET_PITCH_LO/UNIT_SKELETON/TURRET_FRAME/MUZZLE_FRAMES/MUZZLE_CEFFECT/HIT_CEFFECT/FIRE_SE_SYMBOL/HIT_SE_SYMBOL`。
- `WE810: WeaponProfile`（`weapon.rs:382-406`）：字段全照 §1.1；`code: WE810_TYPE_CODE`（0x0810 未证，只用于 `E+0` 与日志）；`turret_rate/yaw_limit/pitch_hi/pitch_lo` 照 UN1530 槽0 的 `45/165/60/10`；`muzzle_ceffect/fire_se/hit_ceffect/hit_se` 照 §1.2。
- **没有改** 既有 `WE200_*` 常量、`WE670`/`WE672`/`WE100` profile、`WeaponFireControl`、`We202FireControl`、`WeaponProfile` 字段集合。

### 2.2 `weapon_shot.rs`：本轮**未改**

Round116 已把 `We200Event::from_profile_candidate` 的命中 CEffect/SE 改成取传入 profile（`profile.hit_ceffect`/`profile.hit_se`），`E+0/+4/+8/+16/+20/+48/+136` 本来就取 profile；`spawn_from_profile_candidate` 走同一事件构造。WE810 直接复用：

- `E+0` = `profile.code`（WE810 暂用推断 0x0810；单测只验透传，不断言真值）
- `E+4` = `profile.class_mask` = 0x1C（≠ WE670 的 0x0F）
- `E+8` = `profile.power` = 500
- `E+16` = `profile.fuel_cost` = 5
- `E+20` = `profile.bullet_speed` = 1500
- `E+48` = `profile.lead_max` = 8.0
- `E+136` = `profile.max_range` = 4000
- `E+148` = `profile.hit_ceffect` = `SLG_EFFECT_HIT_LargeShell000`
- `E+152` = `profile.hit_se` = `SLGSE_hit05_`
- `E+68/E+72` 取候选的 RNG 结果；WE810/PI1000 的候选恒带 `rng_substituted=true`（见 §3.4）。

伤害仍只有一份 `raw_4751e0_with` / `damage_4751e0_int`，没有第二条公式。

### 2.3 复用路径 / 不碰默认局

- 复用既有 `ProfileFireControl::from_profile(WE810_SLOT, WE810)` → `tick` 的 478690/479090/479560/479B50/478A80 子集 → `spawn_from_profile_candidate` → `advance` 线段-球命中 → `4751E0`。
- `479560` 炮塔转向复用既有 `slew_turret_479560`（docs/245/247 的已标注近似）；WE810 的 `turret_rate=45°/s` 等字段接到这条既有路径，**没有新写转向状态机**。
- **没有**新火控类、**没有**新资产加载路径、**没有**改 `WeaponFireControl`/`We202FireControl`。
- **没有**改 `M1_REAL_AW_WEAPONS`（仍 `[(0x0111,"MU101","MU201")]`）、`m1_real_drive_aw_weapons`、`aw_weapon`、WE200/WE202/WE670 默认驱动；没有新增 `--debug slg` 入口。WE810 只活在 `#[cfg(test)] mod we810_tests`（`weapon.rs:4073`）。

## 3. 单测与实测数字

### 3.1 新增 8 个测试（`weapon.rs` `mod we810_tests`，从 `weapon.rs:4073`）

| # | 测试（行） | 断言/观察 |
|---:|---|---|
| 1 | `we810_profile_matches_real_table`（4136） | 3 管、错峰 0、冷却 2.0、威力 500、燃料 5、弹速 1500、上界 8s、3°容差、3°散布、[1000,4000]、0x1C、turn 0、炮塔 45/165/60/−10°、骨架/帧名、4 个 FX 符号；CL11 位值 4 过 mask、CL02 不过；**不断言未证 code** |
| 2 | `real_ou17a_frame_x_has_we810_turret_and_three_muzzles`（4198） | `Assets::open_default().read_path("ou17A_frame.x")` → `SkeletonFrames::from_x_bytes`（fmt-x）；真资产帧名 + 实解局部矩阵断言（§3.2） |
| 3 | `we810_three_barrels_fire_same_tick_and_cooldown_is_2s`（4255） | PI1000 `v17=0.20` → `rng_nondeterministic=true`、每个 fired 候选 `e68=e72=1` 且 `rng_flags_certain=false`、`rng_substituted=true`；第 0.1s 三管同 tick 齐射；每发写 `cooldown_after=2.0`；下一轮不早于 2.0s；每发扣 5 燃料（§3.3） |
| 4 | `we810_range_gate_is_inclusive_1000_to_4000`（4302） | 999 拒、1000 过、4000 过、4001 拒；拒时 `RejectReason::Range`、不扣燃料；过时三管实发、燃料 15（§3.3） |
| 5 | `we810_damage_vs_mu201_substituted_1_1_branch_is_375`（4342） | PI1000/MU201 真系数走真 f32 `raw_4751e0_with`：`v17=0.20<1.0`；**1/1 分支 raw=375 → dmg 375**；反向对照 E+68=0→37.5→37、E+72=0→250、0/0→25（§3.4） |
| 6 | `we810_profile_fire_to_mu201_hits_for_375_each_substituted`（4376） | 完整纯模块垂直切片：三管齐射 → profile 事件 → `WeaponShots::advance` 命中 → 扣 HP；3×375=1125，HP 30000→28875（§3.5） |
| 7 | `we810_turret_slews_at_45deg_per_s_then_fires_when_aligned`（4469） | 偏航 40° 目标：首帧 yaw 增量 0.75°（45°/s×dt）、先角度门拒；第 54 帧 yaw=40° 时三管齐射（§3.6） |
| 8 | `we810_event_carries_we810_profile_fields_and_symbols`（4539） | `from_profile_candidate` 的字段来自 WE810：code 透传 0x0810（≠ WE670 0x0670）、mask 0x1C（≠ WE670 0x0F）、命中 CEffect 不是 WE200/WE100 的 SmallShell；WE810 四符号与 WE670 同串（符号级） |

定向运行：`cargo test -p desktop --bin desktop --offline we810 -- --nocapture` → **8 passed / 0 failed / 0 ignored**（1871 filtered out；日志 `_tmp/round118_we810_targeted.log`）。

### 3.2 真资产 `ou17A_frame.x`（fmt-x 实解，不是只查 ASCII）

`Assets::open_default().read_path(WE810_UNIT_SKELETON)` 读到真实 `ou17A_frame.x`，`SkeletonFrames::from_x_bytes` 解析成功，含 `ou17_Turret_01` / `muzzle01_1` / `muzzle01_2` / `muzzle01_3`（共 33 个命名帧）。本轮实解 `frame_pose` 局部值（`_tmp/round118_we810_targeted.log`）：

| 帧 | pos | forward / up |
|---|---|---|
| `ou17_Turret_01` | `[0.0, 12.299999, 126.21545]` | `[0,0,1]` / `[0,1,0]` |
| `muzzle01_1` | `[0.0, 18.089321, 140.23094]` | `[0,0,1]` / `[0,1,0]` |
| `muzzle01_2` | `[-2.35, 19.149998, 135.07567]` | `[0,0,1]` / `[0,1,0]` |
| `muzzle01_3` | `[2.399999, 19.149998, 135.07567]` | `[0,0,1]` / `[0,1,0]` |

- 炮塔 `(0,12.3,126.21545)` 与本仓既有 fmt-x 真资产测试（`crates/fmt-x/tests/real_data.rs` `real_units_place_cannon_submeshes_on_skeleton_turrets...`：`ou17_Turret_01 (0,12.3,126.22)`）一致。
- 三根 muzzle 的世界位置与 docs/245 §4.3 的 `ou36A_frame.x`（WE670）三 muzzle **同值**；forward/up 无自带偏转。docs/271 §1.3 只做了 `ASCII_FOUND`，没有逐项 dump UN1530 帧矩阵；上表是本轮 fmt-x 实解后钉住的实测值（容差 0.02）。
- 测试**不**从真骨架取整舰世界矩阵来驱动火控；火控/实弹夹具用直线几何（§5.6）。

### 3.3 三管齐射 / 冷却（1ms 步长，实发时间）

`[WE810-FIRE]` 实测（dt=0.001s，2300 tick 窗口；`_tmp/round118_we810_targeted.log`）：

| 序号 | 管 | 累计时间 |
|---:|---:|---:|
| 0 | 0 | 0.100000024 s |
| 1 | 1 | 0.100000024 s |
| 2 | 2 | 0.100000024 s |
| 3 | 0 | 2.1000302 s |
| 4 | 1 | 2.1000302 s |
| 5 | 2 | 2.1000302 s |

- **三管同帧齐射**：`#306=0` → 重装后 `timer[i]=0`，三管都在预热满 0.1s 的同一 tick 到期；首轮三管 elapsed 完全相同（不是错峰）。断言三管按 0/1/2 同 tick。
- **冷却**：每次成功发弹后 `cooldown_after == 2.0`（容差 1e-6）；第二轮首管在 2.1000302s 才发 → `cooldown_gap_obs = 2.00003s`（≥2.0s，含 0.1s 预热节拍相位）。窗口内实发 6 次、燃料共扣 30（每发 5）。
- **RNG**：`owner_rng_threshold_sum = a968(0)+a960(0.20)+A+564(0) = 0.20 < 1.0` → `rng_nondeterministic=true`；每个候选 `e68=e72=1`、`rng_flags_certain=false`、`rng_substituted=true`。**1/1 是确定性替代，不是原版必然**。
- 散布字节仍走既有 `substitute_rng_byte` 确定性替代（不是原版 `ctx+504/+508` 表，§5.7）。

### 3.4 伤害 / RNG 非确定（PI1000→MU201，零成长新档）

真系数（docs/271 §3.3）：

- PI1000：`A+564=0`、`A+960=.20`、`A+964=.50`、`A+968=0`、`A+988=.50`（#13=.50；#14=0 → 不合并）。
- MU201/PI2001：`T+564=0`、`T+948=0`、`T+980=0`、`T+952=1.00` → `v53=1.0`。
- `v17 = A+968 + A+960 + A+564 = 0.20`（<1.0 → `E+68/E+72` 非确定）。

`raw_4751e0_with(e68, e72, 500.0, &src, &tgt, 1.0)` 的真 f32 结果（单测 `we810_damage_vs_mu201_substituted_1_1_branch_is_375`）：

| `E+68/E+72` | raw | dmg（向零截断） | 说明 |
|---|---:|---:|---|
| **1/1** | **375.0** | **375** | 现有 `rng_substituted` 政策实际走的**确定性替代分支**；`(1×500×0.50)×(0.50+1)×1.0 = 375` |
| 0/1 | 37.5 | 37 | `E+68==0 → raw×0.1`；说明 375 不是原版必然 |
| 1/0 | 250.0 | 250 | `E+72==0 → A+964 不计` |
| 0/0 | 25.0 | 25 | 折价 + 无 A+964 |

- **如实口径**：docs/271 §3.3 只给了“若 1/1 → 375；若最终 E+68=0 → ×0.1；不能写成固定 375”。本轮**只断言 1/1 分支的 375**（因为现有政策以 `rng_substituted=true` 明确替代），并把 37/250/25 作为同一公式的反向对照；**不声称原版 RNG 分布、第二抽结果或 375 的必然性**。原版 `ctx+504/+508` 随机表与第二抽（`weapon+176 + E+76 + E+96`，`A+984` 未取证）没有建模。
- `v53` 由 `T+952=1.0` 恒为 1.0；实际存档成长会改 `A+988` 等，集成时必须走 `CombatStats`，不得写死 375/37。

### 3.5 完整垂直切片（PI1000→MU201）

`[WE810-HIT]` 实测（`_tmp/round118_we810_targeted.log`）：

```text
spawned=3 hits=3 formula_total=1125 hp_applied_total=1125 mu201_hp=28875 raws=[375.0, 375.0, 375.0] (rng_substituted=true; 1/1 branch only)
```

- 三发来自 barrel 0/1/2，同帧生成；各 `raw=375.0 → dmg=375`，`hp_before−hp_after=375`；`gate_open=true`/`hp_applied=true`；`hit_formula_damage_total=1125`、`hit_damage_total=1125`；MU201 HP `30000→28875`。
- 事件断言：`power=500`、`fuel_cost=5`、`speed=1500`、`max_age=8.0`、`range=4000`、`class_mask=0x1C`、`hit_ceffect=SLG_EFFECT_HIT_LargeShell000`、`hit_se=SLGSE_hit05_`；`e68=e72=1` 是替代分支。
- **夹具性质**：纯模块，无 GPU/窗口/默认局；MU201 包围球用真实半径 `166.476`（docs/265 §1.4），中心沿夹具直线放到 `(0,0,1000)`；三枪口用 `x=-10/0/+10,y=z=0` 的**夹具直线姿态**（不是从 UN1530 实机世界矩阵取的姿态）。这是对火控→事件→弹道→伤害的垂直验证，不是实机命中率/原版逐项碰撞几何的取证。

### 3.6 炮塔转向（复用既有 479560）

`[WE810-SLEW]` 实测：`first_cand=6 first_fire=54 yaw_at_fire=40°`（dt=1/60，目标 `[2000·sin40°,0,2000·cos40°]`，距离 2000）：

- 首帧 `slew.turned=true`、`yaw_rate_limited=true`、`yaw_delta=0.75°`（=45°/s×1/60）、`pitch_delta=0`。
- 预热满 0.1s 的第 6 帧产生首个候选，此时 yaw 仅 4.5°，`theta≈35.5° > 3°` → `RejectReason::Angle`；之后每个 0.1s 节拍（6 帧）候选一次，直到第 54 帧 yaw 到 40°（`40°/45°·s⁻¹ = 0.8889s = 53.33 帧`），theta 在 3° 内 → 三管同帧齐射。
- 断言 `first_fire == first_cand + 48`（8 个 0.1s 节拍）、开火时 `yaw≈40°`（容差 0.05°）、pitch=0、fired barrels `[0,1,2]`。
- 这证明 WE810 profile 的炮塔字段接到了既有 `slew_turret_479560`；**不是**对原版帧系统写回/炮塔网格旋转的 1:1 复刻（§5.5）。

## 4. 回归（新 release 实跑）

### 4.1 单测 / 三形态 / 构建

| 项 | 结果 | 日志 |
|---|---|---|
| 改后全量 `cargo test -p desktop --bin desktop --offline` | **1869 passed / 0 failed / 10 ignored**（122.85s；基线 1861 → **+8**） | `_tmp/round118_full_test.log` |
| `cargo check -p desktop --offline` | exit 0（55 warnings，既有） | `_tmp/round118_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0（9 warnings） | `_tmp/round118_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0（13 warnings） | `_tmp/round118_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | Finished release in 49.51s；55 warnings | `_tmp/round118_build_release.log` |

`git diff --check` 通过；未做全仓 `cargo fmt`（避免无关格式漂移）。

### 4.2 脚本回归（新 release `A37DB705…` 上实跑）

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0 | `_tmp/round118_check_slg_m2_beam.log` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/round118_check_slg_hud.log` |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（m2_beam / hud / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round118_check_slg_gate.log`、`_tmp/slg_gate/` |

`behavior_evidence` 门禁 PASS；本轮未改台账文件，未观察到台账漂移。

### 4.3 0111 / 0121 默认局（逐项同哈希）

新 release 实跑（check_slg_m2_beam 的默认 case；截图 SHA-256 前 16 位）：

| 路线 | 实测结果 | 与 docs/270/272 基线 |
|---|---|---|
| 0111 `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` | 同 outcome/frames/shots |
| 0121 `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7` | 同 outcome/frames/shots |

**0111 五图**：`01=E66A19EBB786A1DA` / `02=62D46DAD91007D16` / `03=C195789FE8361E55` / `04=54D93D195E9C9AAD` / `05=2241F28C4B424F14` —— **逐一与 docs/270 §4.3 / docs/272 §4.3 相同**。

**0121**：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5`；`result_01` 由脚本 `expect_hash` 钉住并 PASS —— **与 docs/270 §4.3 / docs/272 §4.3 相同**。

默认日志里 WE810 只出现**既有占位行** `WE810「电磁轨道炮」3发/击破(占位 #10=3)`（MU103 待机展示）；`[SLG-WE810`/`[WE810` 前缀出现 **0** 次（0111 与 0121 日志均 0），没有 WE810 profile setup/火控/实发。默认 0111/0121 的 WE200/WE202/WE670/0x1002 行为与像素未动。

## 5. 限制 / 未证 / 明确未做

1. **`code=0x0810` 未证**：只是 docs/271 §1.1 的命名规律推断，没有运行时打印真实 `weapon+64`。本轮为让 profile 能填 `E+0` 暂用，代码/文档均标未证，真值单测不断言它（只验 `profile.code → event.weapon_type` 透传）。接默认局前必须先从真实武器对象打日志确认，不能把它写成已证表值。
2. **`E+68/E+72` 非确定（PI1000 `v17=0.20`）**：本轮沿用 `ProfileFireControl` 的既定政策：`rng_flags_certain=false` 时按 1/1 发弹并置 `rng_substituted=true`。**375/发只是 1/1 替代分支的标称值**；E+68=0 → 37、E+72=0 → 250、0/0 → 25（同一公式反向对照）。原版 `ctx+504/+508` 随机表序列、第二抽（`#15=0.75 + A+984 + A+564`，`A+984` 未取证）与真实概率分布**没有建模**；不能把本切片当原版随机序列的 1:1。
3. **未接默认可玩流程**：`M1_REAL_AW_WEAPONS` 未改、没有 MU103 目标绑定/接敌/外循环；docs/271 §7.2 已述 MU103 初始距 MU201 约 14061 > WE810 4000。没有新增 `--debug slg` WE810 入口，**没有真机 WE810 画面/音效验收**，只有纯模块单测；不能宣称“默认局可玩 WE810”。
4. **FX/SE 仅符号级**：CEffect/SE 符号来自 docs/271 §1.4（本轮直读复核）；没有重跑 SE 编号→wav、CEffect→tbl 映射，也没有播放/渲染。`muzzle_ceffect`/`fire_se` 只存 profile，`WeaponShots` 不消费；事件仅带真实已有语义的 `E+148/E+152`（命中 FX），没有伪造枪口事件字段。`#307=SLGSE_turret01_` 炮塔转动 SE 没有进入 profile（无字段），未播。
5. **炮塔转向是既有近似**：复用 `slew_turret_479560`（docs/245/247）：用“把 aim−turretPos 投到局部基再 atan2”求两轴角（原版用矩阵求逆+夹角），只改本 tick 的 `FramePose`、不写回 Iks3D 帧系统（真实 3D 炮塔网格不会转），不建模原版“本帧到限”标志的副作用。本切片证明 WE810 的炮塔字段接上了这条近似路径，不声称逐指令 1:1。
6. **夹具几何非实机姿态**：完整切片/射程/冷却用直线夹具（三枪口 `x=-10/0/+10,y=z=0`，forward +Z；目标球心 `(0,0,1000)`，半径 166.476）；转向测试用偏航 40° 的夹具目标。真资产 `ou17A_frame.x` 只验解析/帧名/局部矩阵（§3.2），没有把整舰世界矩阵接进火控。
7. **散布 RNG 仍是既有确定性替代**：`479B50` 的散布字节用 `WeaponFireControl::substitute_rng_byte`，非原版 `ctx+504/+508` 随机表；本切片不声称逐次落点与原版随机序列一致。
8. **碰撞/实弹仍是现有近似**：`WeaponShots::advance` 的移动弹线段-球、自半径 0、真实模型包围球近似沿用 docs/232；WE810 没有新弹体模型（`#4..#6=NULL`），也不是 0x1002 光束。
9. **伤害只断言零成长新档**：375/37/250/25 来自 PI1000/MU201 当前真系数；实际存档成长会改 `A+988` 等，集成时必须走 `CombatStats`，不得写死。本实现只传系数快照，公式本身未写死。
10. **未证项未扩面**：`#15=0.75` 第二随机阈值未参与；UN1530 槽0 初始 OFF（`#305=OFF`），槽1 的 WE810(ON)/WE811/WE812/WE813 未碰；WE400 零速支、WE821 制导未做；没有改任何其它武器数值/断言。夹具的 `owner_type=0x1000` 只为通过 479B50 外层门，UN1530 的完整单位类型字本轮未取证。
11. **release 大小与基线同为 10,906,112 B** 但 mtime/SHA 已变（2026-12-26 00:00:28 / `A37DB705…`）；以 SHA 为准，未沿用旧基线。

## 6. 证据边界三问（诚实口径）

- 这轮改的**原版有吗**？有：WE810 的 `Wepon1.idx`/`Unit_AW1.idx` 字段、FX 符号与骨架帧见 docs/271（本轮直读复核一致）；`WeaponProfile` 只是把既有普通武器链真实参数化，没有新增玩家可见玩法，也没有新增原版没有的机制。
- 依赖是**游戏资产还是别处**？真资产 `ou17A_frame.x` 经 `Assets::open_default()` 从游戏数据只读解析；参数/符号来自原表取证文档（并由本轮只读直读复核）；测试的弹道球心/枪口姿态是夹具几何（已明确标注），不是游戏资源替代品。
- 差异单/台账有没有这一项？本轮是独立 debug/test 子集、默认局零行为变化，`behavior_evidence` 门禁 PASS；未改台账，未观察到漂移。后续若接默认局，必须另立可玩行为回归与台账条目。
