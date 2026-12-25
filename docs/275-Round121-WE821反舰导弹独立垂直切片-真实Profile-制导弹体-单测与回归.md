# 275 — Round121：WE821「反舰导弹」独立垂直切片（真实 Profile、制导弹体、单测与回归）

> 2026-12-26（Round121，子代理 `impl-we821-slice`，树 `tree-135b6a18ab638727`）。**未 commit / 未 push**。
> 起点：`HEAD=e73dbae`，工作树干净。**未使用任何真实鼠标/键盘自动化**；只跑离线单测、`cargo check/build`、release exe 自带 debug 沙箱/自动脚本。
> 基线 release（重编前实测）：2026-12-26 01:06:06 / 10,906,624 B / `5C19585A69190D846F780F80ED26A3770B08761ADB5263ABD9B77285F11C956B`。
> 本轮 release（重编后实测）：**2026-12-26 01:53:16 / 10,906,624 B / `09D8E3CEB1543B601946CFC968094D3086EDE64B6ED7654D333FD4A6AD0041E2`**（与基线同大小，mtime/SHA 已变；以 SHA 为准）。
> 改动文件：`apps/desktop/src/modes/slg/weapon.rs`、`apps/desktop/src/modes/slg/weapon_shot.rs`、本文。**没有改 scene.rs / M1_REAL_AW_WEAPONS / 验证脚本 / 台账**。
> 证据主源：`docs/271` §1.1/§1.2/§1.3/§1.4/§2.2/§3.1–§3.3；交叉引用 `docs/236`（WE202 同族 MS2F 语义）、`docs/237/238`（WE202 既有调试近似）、`docs/272/273/274`（Profile/单测/回归写法）。本轮另用 `_tmp/round121_we821_probe.py` 只读直读 `Wepon1.idx` WE821 与 `Unit_AW1.idx` UN1520 槽0（`_tmp/round121_we821_probe.log`）。**没有新造或调整任何数值。**

## 0. 一句话 / 交付口径

**做成了“独立垂直切片”，不是默认可玩接入**：新增 WE821「反舰导弹」真实 `WeaponProfile`（MU104/MU105 = UN1520 槽0：2 管、错峰 0.33s、冷却 5s、威力 3000、燃料 1/发、初速 300、寿命 20s、容差 30°、散布 0°、射程 [2000,4000]、mask 0x0C、弹体转向 20°/s、炮塔不转）；火控复用既有参数化 `ProfileFireControl`（`aim=target.pos` 非提前量支，不改该类）；`weapon_shot.rs` 新增 **WE821 专用制导弹体近似** `We821Missiles`（照既有 WE202 同族结构，但表值独立：初速 300、加减速 ±100/s、速度夹 [300,600]、最大转向 20°/s、寿命前 2/3≈13.333s 制导、20s 到寿、线段-包围球命中、同一 `4751E0` 伤害）。

纯模块夹具跑通 **PI1500→MU201**：两管错峰实发（首帧 1/20，dt=1/60）、两发命中、显式 RNG 替代分支 `1/1` 下每发 `raw=3150 → dmg=3150`，实扣 **6300**、HP **30000→23700**；同时钉住 `E+68=0 → 315`、`E+72=0 → 2100`、`0/0 → 210`。真资产 `ou22A_frame.x` 经 fmt-x 实解 48 帧，含 `ou22_Turret_01` / `muzzle01_1` / `muzzle01_2`（两 muzzle 姿态不同，见 §1.4）。

**RNG 口径**：PI1500 的 `v17 = A+968(0)+A+960(.10)+A+564(0) = 0.10 < 1.0` → `E+68/E+72` 非确定。本切片沿用既有 `ProfileFireControl` 政策：候选显式 `rng_flags_certain=false`、`rng_substituted=true`，以 `1/1` 分支作为**确定性替代**发弹；**3150 只是该替代分支的标称值，不是原版必然**，不声称原版随机序列/第二抽已复刻。

**默认局 0111/0121 行为未改**：`M1_REAL_AW_WEAPONS` 仍 `[(0x0111,"MU101","MU201")]`；WE821 只活在 `#[cfg(test)]` 纯模块夹具里，没有 `--debug slg` WE821 入口，不冒充实机验收。

## 1. 取证（限时；只读直读 + docs/271/236 对照）

### 1.1 本轮只读直读复核（`_tmp/round121_we821_probe.py` → `_tmp/round121_we821_probe.log`）

- `Wepon1.idx <- gadat002.pak #328 comp=27081 decomp=137834 records=4524`。
- `[WE821]`：`#2=MS2F`、`#3=反舰导弹`（GBK 字节原样）、`#4/#5/#6=oe402A.mox/oe402B.mox/oe402C.mox`、`#7=WC02`、`#8=SLGSE_fire14_`、`#9=SLGSE_hit03_`、`#10=30`、`#11=4000`、`#12=2000`、`#13=5`、`#14=3000`、`#15=0.75`、`#16=1`、`#17=300`、`#18=20`、`#19=20`、`#30=0`、`#35/#36/#37=600/300/100`、`#38/#39=0.25/0.75`、`#50=SLG_EFFECT_MUZZLE_LargeBeam001`、`#51=ON`、`#52=SLG_EFFECT_HIT_LargeExplosion000`、`#60..#68=0`、`#100/#101=CL11/CL12`。
- `[WE821]` 二级数组键：`#199=1`、`#200=10`、`#201=176,255,202`、`#202=1,1`、`#203..#205=NULL`、`#206..#208=oe250A.mox/oe250B.mox/oe250C.mox`、`#209=64,16`、`#210=0.05`、`#211=oe402_nozzle_01`、`#212=ON`、`#213=SLGSE_flying07_`。
- `Unit_AW1.idx <- gadat002.pak #252 comp=17052 decomp=82709 records=2616`；`[UN1520]`：`#20=ou22A.mox`、`#190=7`、`#300=ou22_Turret_01`、`#301..#304=0,0,0,0`、`#305=OFF`、`#306=330`、`#308=WE821`、`#309=2`、`#310=muzzle01_1`、`#311=muzzle01_2`。
- 结论：docs/271 表值与本轮直读**逐项一致**；`weapon+64=0x0821` 仍只是命名规律推断（未运行时打印），不作为表值断言。

### 1.2 `WeaponProfile` / UN1520 槽0 表值（实现值）

| 项 | 实现值 | 证据 |
|---|---|---|
| 单位/槽 | MU104/MU105 = UN1520，槽 0 | docs/271 §1.2；本轮 `#190=7`、`#308=WE821` |
| `weapon+64` 类型字 | **暂填 0x0821，未证推断** | docs/271 §1.1 命名规律；**单测不断言其真值**，只验 profile→event 透传 |
| 管数 `+56` | 2 | `#309=2`；`muzzle01_1/2` |
| 错峰 `+52` | 0.33 s | `#306=330 × 0.001` |
| 冷却 `+168` | 5.0 s | `#13=5` |
| 威力 `+172` | 3000 | `#14=3000`（公式输入，不是最终伤害） |
| 每发燃料 `+180` | 1 | `#16=1` |
| 弹速 `+184`（初速） | 300 | `#17=300` |
| 最大转向 `+188` | 20°/s ≈ 0.34906585 rad/s | `#18=20`；`>1e-4` → 非提前量直瞄 + 弹体制导上限 |
| 寿命/上界 `+216` | 20.0 s | `#19=20`；导弹不用它做提前量 |
| 容差 `+152` | 30° ≈ 0.5235988 rad | `#10=30` |
| 散布半角 `+156` | 0° | `#30=0`（仍消耗两次 RNG 索引） |
| 射程 `[min,max]` | [2000, 4000] | `#12=2000`、`#11=4000`（只作候选门） |
| 兵种掩码 `+148` | 0x0C（CL11/CL12） | `#100/#101`；CL11→位值 4、CL12→8、CL02 不在 |
| 炮塔 `+24` / 限位 | 全 0 | `#301..#304=0,0,0,0` → 479560 立即返回，炮塔不转 |
| 骨架 | `ou22A_frame.x` | `#20=ou22A.mox`；本轮 fmt-x 实解（§1.4） |
| 炮塔帧 / muzzle | `ou22_Turret_01`、`muzzle01_1`、`muzzle01_2` | `#300/#310/#311`；本轮实解 |
| `#50/#52` CEffect | `SLG_EFFECT_MUZZLE_LargeBeam001` / `SLG_EFFECT_HIT_LargeExplosion000` | docs/271 §1.4；本轮直读一致 |
| `#8/#9` SE | `SLGSE_fire14_` / `SLGSE_hit03_` | docs/271 §1.4；本轮直读一致 |

补充：`#35/#36/#37=600/300/100` → 弹体最大/最小速度与加速度；`#38/#39=.25/.75`（×π）→ 加速/减速角阈值，`angle>0.75π(135°)` 减速，否则加速；`#60..#68` 全 0 → 无 wobble 参数块（docs/271 §1.1）。`#15=.75` 只属于 `478A80` 第二次随机阈值，不参与 `4751E0` 伤害。`#305=OFF`；槽 1..4 WE820、槽 5/6 WE822 是 ON 子武器，不在本切片，未改 `478690` 自动索敌路。

### 1.3 伤害 / RNG 口径（PI1500→MU201，零成长新档）

- `4751E0` 移动弹公式（docs/271 §3.2）：
  ```text
  raw = ((A+564 + 1) * W+172 * A+988 - (T+564 + 1) * int(T+948) * T+980)
        * ((E+72 ? A+964 : 0) + 1) * v53
  if E+68 == 0 { raw *= 0.1 }
  raw = max(raw, 10.0); dmg = trunc(raw)
  ```
- PI1500：`A+564=0`（#4=0）、`A+960=.10`（#5）、`A+964=.50`（#6，原值不合并）、`A+968=0`（#7）、`A+988=.70`（#13=.70；#14=0 不合并）→ `v17=0.10<1.0`。
- MU201（PI2001）：`T+564=0`、`T+948=0`、`T+980=0`、`T+952=1.0` → 目标项 0、`v53=1.0`。
- 真 f32 路径实测（`we821_damage_vs_mu201_substituted_1_1_branch_is_3150`）：`raw(1/1)=3150.0 → dmg=3150`；`0/1 → 315.0 → 315`；`1/0 → 2100.0 → 2100`；`0/0 → 210.0 → 210`。
- **3150 的来源**：仅 `E+68=1,E+72=1` 分支 `1×3000×0.70×1.50×1.0=3150`；表值威力仍是 **3000**。因 `v17<1.0`，原版 `E+68/E+72` 由未复刻的 `ctx+504/+508` 随机表/第二抽决定，不能写成固定 3150。本切片按既有 `ProfileFireControl` 政策：1/1 作为显式 `rng_substituted=true` 的确定性替代分支；单测同时验 0/1、1/0、0/0 与弹体实际消费 `E+68=0` → 315。
- 实际存档成长会改 `A+988` 等；接入时必须走 `CombatStats`，不能写死 3150/315。

### 1.4 真资产 `ou22A_frame.x`（fmt-x 实解）

`Assets::open_default().read_path("ou22A_frame.x")` → `SkeletonFrames::from_x_bytes` 解析成功，**48 个命名帧**，含 `ou22_Turret_01`、`muzzle01_1`、`muzzle01_2`。实解局部值（`_tmp/round121_we821_targeted.log`）：

| 帧 | pos | forward | up |
|---|---|---|---|
| `ou22_Turret_01` | `[0.0, 0.0, 0.0]` | `[0, 0, 1]` | `[0, 1, 0]` |
| `muzzle01_1` | `[0.0, -6.75, 179.4185]` | `[0, 0, 1]` | `[0, 1, 0]` |
| `muzzle01_2` | `[0.0, -54.5, 79.79379]` | `[0, -0.315649, 0.948876]` | `[0, 0.948876, 0.315649]` |

- 两 muzzle **不是同一局部姿态**：`muzzle01_2` 带明显俯仰（forward 的 y 分量 −0.315649），与 `muzzle01_1` 的 +Z 不同。单测按 fmt-x 实解值钉住（位置容差 0.02、方向容差 1e-4/5e-4）。
- docs/271 §1.3 只做 ASCII_FOUND；上表是本轮 fmt-x 实解新增钉住。夹具的直线弹道仍用原点/朝 +Z 的纯模块几何，**不**声称从整舰世界矩阵取实机姿态。

### 1.5 二级数组 `#199..#213` 是什么、是否必需

- 同族 WE202 的只读取证（docs/236 §2.3）：`#199` 是二级数组项数，每项 652B，字段含颜色 `#201`、两个布尔 `#202`、三个 Billboard 模型 `#206..#208`（WE202 为 `oe250A/B/C.mox`）、nozzle 帧名 `#211`、开关 `#212`、飞行 SE `#213`（经 `sub_44D370` 转 SE id）；`478A80` 在发弹时对每项做 `CopyMObj(+300/+304)`（只复制模型句柄），而 `4748C0/4751E0` 的伪 C **没有读 `E+268/E+272`**；`oe250A/B/C` 最终由谁渲染、`#213` 何时播均**未闭合**。
- WE821 的二级数组与 WE202 同构但值不同：`#199=1`、`#200=10`（WE202 为 18）、`#201=176,255,202`、`#202=1,1`、`#206..#208=oe250A/B/C.mox`（与 WE202 同名，**不是** WE821 独有的已证归属）、`#209=64,16`、`#210=.05`、`#211=oe402_nozzle_01`、`#212=ON`、`#213=SLGSE_flying07_`。
- **是否必需**：就本切片覆盖的火控候选/发弹/制导/命中/伤害而言，按现有证据**不需要**二级数组字段；它看起来是视觉/附属/飞行 SE 参数，且现有伪 C 在 `4748C0/4751E0` 未见读取。**未证**：`#200/#209/#210` 等具体语义、WE821 二级项是否在其它渲染/音效路径被消费、`#213` 的触发点。本切片**不建模**二级数组挂载/渲染/飞行 SE，故不声称视觉/音效 1:1。`#213` 仅作为资料（`WE821_EVENT_FLY_SE` 常量，未使用/未播放）。

## 2. 实现

### 2.1 `weapon.rs`：WE821 常量组 + `WeaponProfile`（复用 `ProfileFireControl`）

- 在 WE400 后新增 WE821 区块：常量 `WE821_SLOT/TYPE_CODE/BARREL_COUNT/STAGGER/COOLDOWN/POWER/FUEL_COST/BULLET_SPEED/LEAD_MAX/AIM_TOLERANCE_RAD/SPREAD_HALF_RAD/MAX_RANGE/MIN_RANGE/CLASS_MASK/TURN_RATE/TURRET_RATE/UNIT_SKELETON/TURRET_FRAME/MUZZLE_FRAMES/MUZZLE_CEFFECT/HIT_CEFFECT/FIRE_SE_SYMBOL/HIT_SE_SYMBOL`。
- `WE821: WeaponProfile` 字段全照 §1.2：`code=WE821_TYPE_CODE`（0x0821 未证，仅透传）、`barrel_count=2`、`stagger=0.33`、`cooldown=5.0`、`power=3000.0`、`fuel_cost=1`、`bullet_speed=300.0`、`lead_max=20.0`、`tolerance_rad=0.5235988`、`spread_rad=0.0`、`min/max_range=2000/4000`、`class_mask=0x0C`、`turn_rate=0.34906585`、`missile_like=true`、`turret_rate=0.0`、四 FX 符号。
- **未改** `WeaponProfile` 字段集合、`ProfileFireControl`、`WeaponFireControl`、`We202FireControl`、WE200/WE670/WE672/WE100/WE400/WE810 既有常量/profile。WE821 火控走既有 `ProfileFireControl::from_profile(WE821_SLOT, WE821)`：
  - 瞄准：`missile_like/turn_rate>eps` 且 `bullet_speed>=eps` → `aim=target.pos`，`lead_time=0`，不做二分/提前量（P L83179–83212）。
  - 预热 0.1s 节拍 → 冷却门 → class mask（CL11/CL12 过，CL02 拒）→ 重装 `timer[i]=i×0.33` → 每管到期 `479B50`（射程 [2000,4000] 含端点、muzzle 前向与 aim 夹角 ≤30°）→ 燃料 1/发、写冷却 5s。
  - 散布 0° 仍消耗两次确定性 RNG 索引；`v17=0.10<1.0` → `tick.rng_nondeterministic=true`；候选 `e68=e72=1` 且 `rng_flags_certain=false`、`rng_substituted=true`（既有政策；不是新造分支）。

### 2.2 `weapon_shot.rs`：WE821 专用制导弹体近似 `We821Missiles`

- 在 `We202Missiles` 之后新增独立 WE821 区块（不改 `We202Missiles` / `WeaponShots` 既有路径）：
  - 常量：`WE821_EVENT_MAX_AGE=20.0`、`WE821_GUIDANCE_END_AGE=20×0.6666667≈13.333334`、`WE821_TURN_ANGLE_RATE=0.34906585`（20°/s）、`WE821_SPEED_ACCEL=100.0`、`WE821_SPEED_MAX=600.0`、`WE821_SPEED_MIN=300.0`、`WE821_INITIAL_SPEED=300.0`、`WE821_ACCEL_ANGLE_LIMIT=0.75π`、`WE821_SHOT_SELF_RADIUS=0.0`、`WE821_EVENT_FLY_SE="SLGSE_flying07_"`（仅资料）。
  - `we821_target_offset_local(shot_id, radius)`：目标局部空间固定偏移，长度 ∈(0, 0.5R]；SplitMix64 确定性替身（**非**原版 `ctx+504/+508` 随机表），独立种子域，不改 WE202 的偏移序列。
  - `We821Missile` / `We821Hit` / `We821Missiles`：字段/计数与 WE202 调试近似同构（spawned/hits/hits_hp_applied/hit_damage_total/hit_formula_damage_total/expired_max_age/expired_target_dead/end_log/max_speed_seen/min_speed_seen/max_turn_step_rad）。
  - `spawn_from_candidate`：只接受 `fired`；事件走既有 `We200Event::from_profile_candidate(cand, &WE821, src, tgt, muzzle_frame_id)` → `E+0=WE821.code`（未证推断 0x0821 透传）、`E+4=0x0C`、`E+8=3000`、`E+16=1`、`E+20=300`、`E+48=20`、`E+136=4000`、`E+148=SLG_EFFECT_HIT_LargeExplosion000`、`E+152=SLGSE_hit03_`；初速 `300`、出生 `pos=muzzlePos`、age=0。
  - `spawn_event`：由事件直接生成（测试/诊断）；初速恒 300。
  - `advance(dt, frame, state, &mut target, target_pos, target_rot, gate, ctx_13292)`：
    1. 目标死亡/HP≤0 → `TargetDead`，不扣血。
    2. `age += dt`；`guided = age < 13.333334`（寿命前 2/3）。制导时 `aimPoint = target_pos + target_rot×offset_local`；`dirTo=norm(aimPoint−prev)`；`angle=acos(dir·dirTo)`；`angle>135° → accel=−100`，否则 `+100`；转向步长 ≤`dt×0.34906585`（先绕 `dir×dirTo` 轴转，差值小于一步则对齐）。
    3. 位置积分 `pos_new = prev + dir×speed_before×dt`（旧速度积分，照既有 WE202 近似/`sub_455C20` 口径）；线段 `prev→pos_new` 与目标包围球（`radius + 0`）求交。
    4. 命中：同一 `raw_4751e0_with` / `damage_4751e0_int`（power 3000、事件系数），扣血门/HP 截断/`killed` 与 WE202 同口径；置 `Hit`/inactive，**只结算一次**；记录 hit_log 与计数器。
    5. 未命中：`speed_new=clamp(speed_before+accel·dt,300,600)`；`age≥20s → MaxAge`；**不按累计距离 Range 失效**（射程只用于火控候选门；同 WE202 既有近似）。制导结束后方向/速度保持不变（`accel=0`，明确近似）。
- 没有改 `WeaponShots::spawn_from_profile_candidate` / `advance` 的旧路径；WE821 仅由新增 `We821Missiles` 纯模块路径驱动。没有新增真实资产加载/渲染/音效接线。

### 2.3 默认局零改动

- 未改 `M1_REAL_AW_WEAPONS`、`m1_real_drive_aw_weapons`、`aw_weapon`、`scene.rs`、`real3d.rs`、`slg_sfx.rs`、任何验证脚本/台账。
- 未新增 `--debug slg` WE821 入口；没有真机 WE821 画面/音效/命中率验收；本切片只是火控→事件→制导→命中→伤害的纯模块垂直验证。

## 3. 单测与实测数字

### 3.1 新增 17 个测试（定向 `cargo test -p desktop --bin desktop --offline we821 -- --nocapture` → **17 passed / 0 failed / 0 ignored**；1888 filtered；日志 `_tmp/round121_we821_targeted.log`）

`weapon.rs` `mod we821_tests`（7 条）：

| # | 测试 | 断言/观察 |
|---:|---|---|
| 1 | `we821_profile_matches_real_table` | 2 管、0.33 错峰、冷却 5、威力 3000、燃料 1、初速 300、寿命 20、容差 30°、散布 0°、[2000,4000]、0x0C（CL11→4、CL12→8、CL02→0）、转向 20°/s、`missile_like=true`、炮塔全 0、骨架/帧名、四 FX；不把未证 0x0821 当表值断言 |
| 2 | `real_ou22a_frame_x_has_we821_turret_and_two_muzzles` | fmt-x 实解 48 帧；含炮塔与两 muzzle；钉住 §1.4 的局部 pos/forward/up（两 muzzle 姿态不同） |
| 3 | `we821_aim_is_direct_target_pos_not_lead_or_zero_speed` | 目标运动 speed=200、forward=[1,0,0]：`aim==target.pos`、`lead_time=0`；不是简单提前/二分 |
| 4 | `we821_two_barrels_stagger_0_33s_and_cooldown_is_5s_substituted` | 1ms 步长 6.6s：`fired=[(0,0.100000024),(1,0.42899802),(0,5.499784),(1,5.82876)]`；`stagger_obs=0.328998s`（+dt≈0.33）；次轮间隔 `5.070786s`（≥5s，≤5.11s）；每发扣 1；每个 fired 候选 `e68=e72=1`、`rng_flags_certain=false`、`rng_substituted=true`、`tick.rng_nondeterministic=true` |
| 5 | `we821_range_gate_is_inclusive_2000_to_4000` | 1999.9 拒 / 2000 过 / 4000 过 / 4000.1 拒；拒→`RejectReason::Range`、不扣燃料；过→fired、燃料 100→99 |
| 6 | `we821_damage_vs_mu201_substituted_1_1_branch_is_3150` | `v17=0.10<1.0`；真 f32 `raw(1/1)=3150→dmg 3150`；反向对照 0/1→315、1/0→2100、0/0→210；表值威力仍 3000 |
| 7 | `we821_profile_fire_to_mu201_hits_for_3150_each_substituted` | 完整纯模块垂直切片（§3.2）：`spawned=2 hits=2 hp_applied=2 formula_total=6300 hp_total=6300 mu201_hp=23700 raws=[3150,3150] dmg=[3150,3150] spawned_frames=[1,20] hit_ages=[3.8166637,3.8333304] speed_at_hit=[600,600] rng_substituted=true`；再次 advance 不重复扣血 |

`weapon_shot.rs` `mod we821_tests`（10 条）：

| # | 测试 | 断言/观察 |
|---:|---|---|
| 8 | `we821_initial_speed_300_spawn_pose_and_first_step_uses_old_speed` | 初速 300、出生 pos=muzzle、age=0；首 tick `pos.z=105`（100+300×dt）、`speed=301.66666`（+100×dt）、`last_accel=100`；不是 WE202 的 250/250 |
| 9 | `we821_accelerates_clamped_to_max_600` | 900 tick：速度 ∈[300,600]、每 tick 增量 ≤100×dt+1e-3；最终 600、`max_speed_seen=600`、仍 active |
| 10 | `we821_over_135deg_decelerates_and_clamps_to_min_300` | 初始 −Z、目标 +Z → angle=π>135°、`last_accel=-100`、`speed=300`（clamp）、`min_speed_seen=300` |
| 11 | `we821_turn_rate_limited_to_20deg_per_s_axis_angle` | 目标 +X：首 tick `turned=0.005818551 rad`（`max_step=0.0058177644`，差 7.9e-7 为 acos 舍入，断言容差 1e-5）；30 tick 累计 `0.17427962 rad`（≤30×max_step=0.17453294）；`last_accel=100`、不得瞬转 |
| 12 | `we821_guidance_only_before_13_333s_then_flies_straight` | 到 `age≥13.333334s`（约 800 tick）后 120 tick：dir/speed 不变、accel=0、angle=0、turn=0、仍 active；制导 tick>700 |
| 13 | `we821_lifetime_20s_expires_as_max_age` | 20s 到寿：`ticks=1201`、`age=20.016533`、`end=MaxAge`、`expired_max_age=1`、`hits=0`、HP 不变；失效后不再推进；不是 30s/不是 Range |
| 14 | `we821_segment_sphere_hits_once_and_deals_3150_as_f32_formula` | 目标 [0,0,600] r=60：`tick=88` 命中一次，`raw=3150→dmg=3150`、`age=1.466666`、`speed=444.9991`、HP 30000→26850、Hit 后不再扣；`a964=.5/a988=.70/power=3000/sp=.0` |
| 15 | `we821_hit_with_e68_zero_deals_315_branch` | 事件 `e68=0,e72=1` 经弹体命中路径 → `raw=315→dmg=315`、HP 30000→29685；证明 3150 仅 1/1 分支 |
| 16 | `we821_target_offset_is_deterministic_bounded_and_world_rotated` | 0..32 id：固定偏移、长度 ∈(0,0.5R]；目标世界 3×3 绕 Y 90° 时 aim=target.pos+R×offset=(100,0,−1)；同输入重跑逐位一致 |
| 17 | `we821_target_dead_marks_target_dead_without_damage` | 目标已死 → `TargetDead`、inactive、`expired_target_dead=1`、hits=0、HP 不变 |

### 3.2 完整垂直切片实测（PI1500→MU201，纯模块）

- 夹具：炮塔/两 muzzle 原点朝 +Z；目标 `[0,0,2000]`（射程门最小端点，两枚在 5s 冷却后的第二波之前命中，避免第二波混入）、MU201 真实包围半径 `166.476`、HP 30000/max 30000；`ProfileFireControl(WE821)` 预热到点后首帧实发；`We821Missiles` 先推进旧弹再生成当 tick 新弹（新弹 age=0 当 tick 不前进）。
- 实测日志：
  ```text
  [WE821-HIT] spawned=2 hits=2 hp_applied=2 formula_total=6300 hp_total=6300 mu201_hp=23700 raws=[3150,3150] dmg=[3150,3150] spawned_frames=[1,20] hit_ages=[3.8166637,3.8333304] speed_at_hit=[600,600] rng_substituted=true
  ```
- 两发来自 barrel 0/1（帧 1、20；dt=1/60 → 0.0167s/0.3167s 差 ≈0.3s 离散相位；连续配置 0.33s 由 §3.1 的 1ms 测试钉住），各 `raw=3150→dmg=3150`，HP 30000→26850→23700，`gate_open=true`/`hp_applied=true`；`hit_damage_total=hit_formula_damage_total=6300`；MU201 仍存活；两弹均 `ShotEnd::Hit`。
- 事件断言：`weapon_type=WE821_TYPE_CODE`（0x0821 未证，仅透传）、`class_mask=0x0C`、`power=3000`、`fuel_cost=1`、`speed=300`、`max_age=20`、`range=4000`、`hit_ceffect=SLG_EFFECT_HIT_LargeExplosion000`、`hit_se=SLGSE_hit03_`。
- **口径**：3150/发是 `rng_substituted=true` 的 1/1 替代分支；目标球心/枪口姿态是明确标注的直线夹具几何，不是实机世界矩阵/默认局；`hit_ages≈3.82s` 远小于 20s 寿命，命中前处于制导段，`speed_at_hit=600` 为加速到上限后的旧速度。

### 3.3 其他实测数字

- 首步：`speed0=300 pos_z0=100 pos_z1=105 speed1=301.66666 accel=100`。
- 转向：`first_step=0.005818551 rad max_step=0.0058177644 total30=0.17427962 rad (limit 0.17453294)`；单 tick 差值 7.9e-7 rad 为 acos 舍入，断言 `<=max_step+1e-5`。
- 寿命：`ticks=1201 age=20.016533 end=MaxAge`（f32 逐 tick 累加 1/60 导致 1200 或 1201 tick 到 20s；不是放宽配置）。
- 单发命中：`tick=88 dmg=3150 hp=30000→26850 speed=444.9991 age=1.466666 raw=3150`。
- E+68=0 命中：`raw=315 dmg=315 hp=29685`。

## 4. 回归（新 release 实跑）

### 4.1 单测 / 三形态 / 构建 / release

| 项 | 结果 | 日志 |
|---|---|---|
| 改后全量 `cargo test -p desktop --bin desktop --offline` | **1895 passed / 0 failed / 10 ignored**（143.05s；基线 1878 → **+17**，只增不减） | `_tmp/round121_full_test.log` |
| `cargo check -p desktop --offline` | exit 0（55 warnings，既有；无新增） | `_tmp/round121_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0（9 warnings，既有） | `_tmp/round121_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0（13 warnings，既有） | `_tmp/round121_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | exit 0；Finished release in 58.03s；55 warnings（既有）；新 exe **2026-12-26 01:53:16 / 10,906,624 B / `09D8E3CEB1543B601946CFC968094D3086EDE64B6ED7654D333FD4A6AD0041E2`**（基线 10,906,624 B / `5C19585A…`，大小相同、SHA 变） | `_tmp/round121_build_release.log` |

`git diff --check` 通过；未做全仓 `cargo fmt`（避免无关格式漂移）。改动仅两个 Rust 源文件 + 本文；没有新增编译警告（默认构建仍 55，三形态计数同既有）。

### 4.2 脚本回归

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0；日志 sha256 前缀 `09d8e3ceb1543b60…` 对应新 exe | `_tmp/round121_check_slg_m2_beam.log`、`_tmp/m2_selftest/` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/round121_check_slg_hud.log` |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round121_check_slg_gate.log`、`_tmp/slg_gate/` |

- `behavior_evidence`：**21 passed / 0 failed**（`_tmp/slg_gate/behavior_evidence.log`）。
- `third_direction.py --strict`：PASS，输出“方向 ③ 全部已登记”。
- **台账漂移：未观察到**。`git status --short` 只有 `weapon.rs`、`weapon_shot.rs`、本文三项（前两项 M、本文 ??）；未改任何台账/脚本/默认局文件。

### 4.3 0111 / 0121 默认局逐项同哈希

新 release 实跑（`check_slg_m2_beam.py` 的默认 case；截图 SHA-256 前 16 位）：

| 路线 | 实测结果 | 与 docs/270 §4.3 / docs/274 §4.3 基线 |
|---|---|---|
| 0111 `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` | 同 outcome/frames/shots |
| 0121 `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7` | 同 outcome/frames/shots |

**0111 五图**（`_tmp/m2_selftest/default/`）：`01=E66A19EBB786A1DA` / `02=62D46DAD91007D16` / `03=C195789FE8361E55` / `04=54D93D195E9C9AAD` / `05=2241F28C4B424F14` —— **逐一与 docs/270 §4.3 / docs/274 §4.3 相同**。

**0121**（`_tmp/m2_selftest/result0121/`）：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5`；`result_01` 由脚本 `expect_hash` 钉住并 PASS —— **与 docs/270 §4.3 / docs/274 §4.3 相同**。

默认日志 `_tmp/m2_selftest/default.log`、`_tmp/m2_selftest/result0121.log` 中 `[WE821`/`we821_` 运行时标签出现 **0** 次；只有既有占位展示行 4 条（0111：MU104/MU105，0121：MU107/MU108，`WE821「反舰导弹」30发/击破(占位 #10=30)`），没有 WE821 profile setup/火控/实发/命中。默认 0111/0121 的 WE200/WE202/WE670/0x1002 行为与像素未动。WE821 本轮只由纯模块单测观察，**没有真机 WE821 画面/音效验收**。

## 5. 限制 / 未证 / 明确未做

1. **`code=0x0821` 未证**：仅命名规律推断，未运行时打印真实 `weapon+64`；真值单测不断言该数，只验透传。接默认局前须从真实武器对象日志确认。
2. **RNG 非确定**：PI1500 `v17=0.10<1.0`；`E+68/E+72` 原版依赖 `ctx+504/+508` 随机表与第二抽（`A+984` 未取证）。本切片只把 `1/1` 当 `rng_substituted=true` 的确定性替代分支，**不声称 3150 是原版必然**，也未复刻原版 RNG 序列；0/1、1/0、0/0 由同公式反向对照与 `E+68=0` 弹体命中测试覆盖。
3. **目标偏移是确定性替身**：原版 `CShot+600..608` 用 `ctx+508` 三次自增生成目标包围球内 ≤0.5R 偏移；本切片用 SplitMix64(shot_id) 固定替身（WE821 独立种子域），不是原版随机序列。WE821 的偏移块本身未逐行重读伪 C，按 WE202 同族结构处理并明确标注。
4. **二级数组 `#199..#213` 未闭合/未建模**：WE821 的 `#200=10`、`#201..#213` 语义未逐项追消费点；按 docs/236 对 WE202 的取证，`4748C0/4751E0` 未读二级数组，暂视为视觉/附属/飞行 SE 参数，不影响本切片最小飞行/命中/伤害；`oe250A/B/C` 归属/渲染、`#213` 飞行 SE 触发点未证，未播/未画/未挂载。
5. **制导后半段/碰撞是近似**：照既有 WE202 调试近似：`age≥2/3 寿命` 后方向/速度冻结直飞；位置用旧速度×dt；碰撞用目标真实模型包围球（半径 166.476 夹具）而非原版 `sub_434B60` 几何；未建模 748B CShot 布局、句柄/模型加载、`CShot+528` 等原版对象状态。
6. **射程/寿命口径**：射程 [2000,4000] 只用于 479B50 候选门；飞行阶段未做 Range 失效，只按 20s 寿命/目标死亡/命中结束（同 WE202 既有近似；WE821 自身 CShot 销毁路径未逐行重证）。
7. **wobble 省略**：WE821 `#60..#68` 全 0（表值），本切片无 wobble；不因全 0 推断 WE821 整体比 WE202 简单，其余表值/二级数组差异仍独立处理。
8. **FX/SE 仅符号级**：`#50/#52/#8/#9` 来自 docs/271 + 本轮直读；未重跑 `EffectsA`/`SE_Symbol2Number` 到编号/wav/tbl，未播放/渲染/加载 `oe402A/B/C.mox`、`oe250A/B/C.mox`、nozzle 帧。`We200Event` 只带命中 CEffect/SE（`E+148/E+152`）；枪口/开火 SE 只在 profile；飞行 SE `#213` 仅资料。
9. **未接默认可玩流程**：未改 `M1_REAL_AW_WEAPONS`/scene/默认驱动；无 `--debug slg` WE821 入口；没有真机 WE821 画面/音效/命中率验收；没有改任何默认局测试/脚本/台账。WE821 只活在 `#[cfg(test)]` 两个模块的纯模块夹具。
10. **伤害只断言零成长新档**：3150/315/2100/210 来自 PI1500/MU201 当前真系数；实际 ADV 存档成长会改 `A+988` 等，集成时必须走 `CombatStats`，不得写死。表值 `WE821.power` 始终 3000。
11. **其它未做**：槽 1..6 的 WE820/WE822（ON）未做；未改 ON 自动索敌路；未做整舰外循环/接敌；未改默认局 0111/0121；未 commit/push。

## 6. 证据边界三问（诚实口径）

- 这轮改的**原版有吗**？有：WE821 的 Wepon1/Unit_AW1 表值、MS2F 制导分支（`CShot+452=+188`、前 2/3 寿命转向、加减速/限速块）、`4751E0` 同一伤害公式；本切片把已取证的普通武器链/同族 WE202 制导语义参数化并落地为纯模块垂直切片，没有新增玩家可见玩法/默认局行为。
- 依赖是**游戏资产还是别处**？参数/符号来自原版 `Wepon1.idx`/`Unit_AW1.idx`（只读直读）；真资产 `ou22A_frame.x` 经 `Assets::open_default()` 只读 fmt-x 解析；测试的弹道/球心/枪口姿态是明确标注的纯模块夹具，不是游戏世界姿态替代品；RNG/目标偏移是显式标注的确定性替身，不是原版随机表。
- 差异单/台账有没有这一项？本轮是独立测试子集、默认局零行为变化；未改台账/验证脚本。`behavior_evidence` 21/21 PASS、`third_direction --strict` PASS、gate 8/8 PASS（§4）；未观察到台账漂移。后续若接默认局，必须另立可玩行为回归与台账条目。
