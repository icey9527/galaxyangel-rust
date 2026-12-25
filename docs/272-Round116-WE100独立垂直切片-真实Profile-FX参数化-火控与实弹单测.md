# 272 — Round116：WE100 独立垂直切片（真实 profile、FX 参数化、火控/实弹单测）

> 2026-12-25（Round116，子代理 `impl-we100-slice`，树 `tree-135b6a18ab638727`）。**未 commit / 未 push**。
> 起点：`HEAD=9b3ba91`，工作树干净。**未使用任何真实鼠标/键盘自动化**；本轮只跑离线单测、`cargo check/build`、release exe 自带 debug 沙箱/自动脚本。
> 基线 release（重编前实测）：2026-12-25 22:36:38 / 10,906,112 B / `A694924A3BA3621B229091239413D66D8368241EF6FA00698A201466F26D675B`。
> 本轮 release（重编后实测）：**2026-12-25 23:24:21 / 10,906,112 B / `E828D33AE390829F14C05BC51A963EF02E983B0F1BBEC93E2121B12A3B732F22`**。
> 改动文件：`apps/desktop/src/modes/slg/weapon.rs`（+462）、`apps/desktop/src/modes/slg/weapon_shot.rs`（+7/−6）、本文。**没有改 scene.rs / M1_REAL_AW_WEAPONS / 验证脚本 / 台账**。
> 证据主源：`docs/271` §1.1/§1.2/§1.3/§1.4/§3.2/§3.3/§4.2/§4.3/§7.1/§7.2；交叉引用 `docs/230/232/233/236/245/265`。**没有新造或调整任何数值。**

## 0. 一句话 / 交付口径

**做成了“独立垂直切片”，不是默认可玩接入**：新增 WE100 真实 `WeaponProfile`；把 profile 的枪口/命中 CEffect、开火/命中 SE 做成 per-profile 数据；`WeaponShots::spawn_from_profile_candidate` 现在从传入 profile 取命中 FX（不再写死 WE670）；用现有 `ProfileFireControl` + `WeaponShots` 的纯模块夹具跑通 **PI1001→MU201 两发、raw=150.0/发、实扣 300、HP 30000→29700**。真资产 `ou02A_frame.x` 的炮塔/两枪口由 fmt-x 实解命中。

**默认局 0111/0121 一行行为未改**：`M1_REAL_AW_WEAPONS` 仍是 `[(0x0111,"MU101","MU201")]`；默认 release 实跑的 outcome/frames/shots 与五图哈希逐项不变（§4）。**没有 `--debug slg` 的 WE100 可观察入口**；本轮 WE100 只能由单测观察，如实记录，不冒充真机验收。

## 1. WE100 真值表（实现里用的就是这些）

### 1.1 `WeaponProfile` / UN1001 槽0

| 项 | 实现值 | 证据 |
|---|---|---|
| 单位/槽 | MU100 = UN1001，槽 0 | docs/271 §1.2（`Unit_AW1.idx` #190=6，槽0） |
| `weapon+64` 类型字 | **暂填 0x0100，未证推断** | docs/271 §1.1 命名规律推断、§7.2 明确未运行时确认；**单测不把它当表值断言** |
| 管数 `+56` | 2 | docs/271 §1.2 UN1001 槽0（`muzzle01_1/2`） |
| 错峰 `+52` | 0.10 s | docs/271 §1.2 `#306=100 × 0.001` |
| 冷却 `+168` | 0.20 s | docs/271 §1.1 WE100 `#13` |
| 威力 `+172` | 150 | docs/271 §1.1 WE100 `#14` |
| 每发燃料 `+180` | 1 | docs/271 §1.1 WE100 `#16` |
| 弹速 `+184` | 2500 | docs/271 §1.1 WE100 `#17` |
| 提前量上界/寿命 `+216` | 3.0 s | docs/271 §1.1 WE100 `#19` |
| 容差 `+152` | 4°（0.06981317 rad） | docs/271 §1.1 WE100 `#10` |
| 散布半角 `+156` | 1°（0.017453292 rad） | docs/271 §1.1 WE100 `#30` |
| 射程 `[min,max]` | [500, 2000] | docs/271 §1.1 WE100 `#12/#11` |
| 兵种掩码 `+148` | 0x1C（CL11/12/13） | docs/271 §1.1 `#100..#102`；CL11→17→位值4 |
| 转向率 `+188` | 0；`missile_like=false` | docs/271 §1.1/§2.2；普通高速弹，**不是 0x1002 光束、不是导弹** |
| 炮塔角 `+24` | 0（`#301..#304` 全 0） | docs/271 §1.2/§3.1；`479560` 立即返回 |
| 骨架 | `ou02A_frame.x` | docs/271 §1.3（UN1001 #20=`ou02A.mox [Mesh] #Frame`） |
| 炮塔帧 | `ou02_Turret_01` | docs/271 §1.3 |
| 两管 muzzle 帧 | `muzzle01_1`, `muzzle01_2` | docs/271 §1.3 |

### 1.2 CEffect / SE（符号级真值；未编造）

| 项 | WE100 值 | 证据 / 说明 |
|---|---|---|
| `#50` 枪口 CEffect | `SLG_EFFECT_MUZZLE_SmallShell000` | docs/271 §1.4；与 WE200 逐字相同（WE200 路径/资产映射见 docs/233） |
| `#52` 命中 CEffect | `SLG_EFFECT_HIT_SmallShell000` | docs/271 §1.4；与 WE200 逐字相同（docs/233） |
| `#8` 开火 SE | `SLGSE_fire03_` | docs/271 §1.4；EF `WE673` 同串见 docs/245 §1.4 |
| `#9` 命中 SE | `SLGSE_hit06_` | docs/271 §1.4；EF `WE673` 同串见 docs/245 §1.4 |

> **没有沿用 WE200 的 SE**：docs/271 §1.4 已直接给出 WE100 的 `#8/#9`，所以采用 WE100 自己的 `SLGSE_fire03_`/`SLGSE_hit06_`；WE200 是 `SLGSE_fire04_`/`SLGSE_hit05_`（docs/231/232），两者命中 SE 不同。  
> 边界：以上是**表内符号真值**。本轮没有重跑 `SE_Symbol2Number`/`EffectsA` 到具体编号/wav/tbl 的映射（docs/271 §1.4/§7.2 已标）；CEffect 两串与 WE200 同款，可复用既有 docs/233 资产路径，但本轮未接真机播放，也不声称已做音画验收。

## 2. 实现

### 2.1 `weapon.rs`：profile + 真值常量

- `WeaponProfile` 新增四个 per-profile FX 字段（`weapon.rs:159-165`）：
  `muzzle_ceffect`（#50）、`fire_se`（#8）、`hit_ceffect`（#52）、`hit_se`（#9），类型 `&'static str`。
- 既有 `WE670`（`weapon.rs:171`）与只读 `WE672`（`weapon.rs:433`）的 profile 字面量补上各自**原已取证**的 FX 常量；WE670 的命中仍是 `LargeShell000`/`hit05`，WE672 仍是 `LargeExplosion000`/`hit03`，没有换值。
- 新增 WE100 常量组（`weapon.rs:228-270`）与 `WE100: WeaponProfile`（`weapon.rs:277`），字段全照 §1 真值。`WE100_TYPE_CODE=0x0100` 有显眼“未证推断”注释；真值测试**不包含 code 断言**。
- 新常量：`WE100_SLOT/BARREL_COUNT/STAGGER/COOLDOWN/POWER/FUEL_COST/BULLET_SPEED/LEAD_MAX/AIM_TOLERANCE_RAD/SPREAD_HALF_RAD/MAX_RANGE/MIN_RANGE/CLASS_MASK/TURRET_RATE/UNIT_SKELETON/TURRET_FRAME/MUZZLE_FRAMES/MUZZLE_CEFFECT/HIT_CEFFECT/FIRE_SE_SYMBOL/HIT_SE_SYMBOL`。

### 2.2 `weapon_shot.rs`：命中 FX 参数化

- `We200Event::from_profile_candidate`（`weapon_shot.rs:224`）原来写死：
  `hit_ceffect: WE670_HIT_CEFFECT` / `hit_se: WE670_HIT_SE_SYMBOL`；
  现在改为 `profile.hit_ceffect` / `profile.hit_se`（`weapon_shot.rs:265-266`）。
- 其余 `E+0/+4/+8/+16/+20/+48/+136` 本来就取 profile；伤害仍只有一份 `raw_4751e0_with` / `damage_4751e0_int`，没有第二条公式。
- `WeaponShots::spawn_from_profile_candidate` 走同一事件构造，因此 WE100 的 `E+148/E+152` 自动变成 `SmallShell`/`hit06`，WE670 仍是 `LargeShell`/`hit05`。
- `muzzle_ceffect`/`fire_se` 仅作为 profile 数据保存，供以后外循环用；`We200Event` 原 schema 只有 `E+148/E+152`（命中 CEffect/SE），**没有伪造**枪口/开火事件字段，`WeaponShots` 本轮也不播 FX/SE。真机音画接入不在本切片。

### 2.3 复用路径 / 不碰默认局

- 复用既有 `ProfileFireControl`（docs/245 参数化火控）与 `WeaponShots`（docs/232 普通弹实弹）：
  `ProfileFireControl::from_profile(WE100_SLOT, WE100)` → `tick` 的 478690/479090/479560/479B50/478A80 子集 → `spawn_from_profile_candidate` → `advance` 线段-球命中 → `4751E0`。
- **没有**新火控类、**没有**新资产加载路径、**没有**改 `WeaponFireControl`/`We202FireControl`。
- **没有**改 `M1_REAL_AW_WEAPONS`（仍 `[(0x0111,"MU101","MU201")]`）、`m1_real_drive_aw_weapons`、`aw_weapon`、WE200/WE202/WE670 默认驱动；没有新增 `--debug slg` 入口。WE100 只活在 `#[cfg(test)] mod we100_tests` 的夹具里。

## 3. 单测与实测数字

### 3.1 新增 7 个测试（`weapon.rs` `mod we100_tests`，从 `weapon.rs:3600`）

| # | 测试（行） | 断言/观察 |
|---:|---|---|
| 1 | `we100_profile_matches_real_table`（3660） | 2 管、0.10 错峰、0.20 冷却、150 威力、1 燃料、2500 弹速、3s 上界、4°容差、1°散布、[500,2000]、0x1C、turn 0、炮塔全 0、骨架/帧名、4 个 FX 符号；`hit06`≠WE200 `hit05`；**不断言未证 code** |
| 2 | `real_ou02a_frame_x_has_we100_turret_and_two_muzzles`（3702） | `Assets::open_default().read_path("ou02A_frame.x")` → `SkeletonFrames::from_x_bytes`（fmt-x）；真资产名字+局部矩阵断言（见 3.2） |
| 3 | `we100_two_barrels_are_staggered_0_10s_and_cooldown_0_20s`（3746） | PI1001 `v17=1.50`→RNG 确定 1/1；0/1 管先后发；1ms 步长观察错峰与冷却（见 3.3）；每次成功发弹 `cooldown_after=0.20`；每发扣 1 燃料 |
| 4 | `we100_range_gate_is_inclusive_500_to_2000`（3787） | 499 拒、500 过、2000 过、2001 拒；拒时 `RejectReason::Range`、不扣燃料；过时实发、每发燃料 1 |
| 5 | `we100_damage_vs_mu201_is_150_per_shot`（3814） | PI1001/MU201 真系数走真 f32 `raw_4751e0_with`：raw=150.0→dmg 150；反向对照 E+68=0→15 |
| 6 | `we100_profile_fire_to_mu201_hits_for_150_each`（3833） | 完整纯模块垂直切片：火控实发两管→profile 事件→`WeaponShots::advance` 命中→扣 HP；见 3.4 |
| 7 | `profile_hit_fx_is_per_profile_we670_keeps_its_own_symbols`（3922） | 参数化回归：WE670 事件仍 `LargeShell000`/`hit05`、power 500；不串 WE100 的 `SmallShell`/`hit06` |

定向运行：`cargo test -p desktop --bin desktop --offline we100 -- --nocapture` → **7 passed / 0 failed / 0 ignored**（1864 filtered；日志 `_tmp/round116_we100_targeted.log`）。

### 3.2 真资产 `ou02A_frame.x`（fmt-x 实解，不是只查 ASCII）

`Assets::open_default().read_path(WE100_UNIT_SKELETON)` 读到真实 `ou02A_frame.x`，`SkeletonFrames::from_x_bytes` 解析成功，含 `ou02_Turret_01` / `muzzle01_1` / `muzzle01_2`。实解 `frame_pose` 局部值（`_tmp/round116_we100_targeted.log`）：

| 帧 | pos | forward / up |
|---|---|---|
| `ou02_Turret_01` | `[0.0, -9.000006, 4.76]` | `[0,0,1]` / `[0,1,0]` |
| `muzzle01_1` | `[8.690002, -9.000006, 4.76]` | `[0,0,1]` / `[0,1,0]` |
| `muzzle01_2` | `[-8.710001, -9.000006, 4.76]` | `[0,0,1]` / `[0,1,0]` |

两枪口相对炮塔 `z=0`、x≈±8.7，和 docs/271 §1.3 的“x=±8.7、z=0（相对炮塔）、炮塔 (0,-9,4.76)”一致；两枪口无自带偏转。测试对位置容差 0.02、方向精确断言。

### 3.3 错峰 / 冷却（1ms 步长，实发时间）

`[WE100-FIRE]` 实测（dt=0.001s，650 tick 窗口）：

| 序号 | 管 | 累计时间 |
|---:|---:|---:|
| 0 | 0 | 0.100000024 s |
| 1 | 1 | 0.19900022 s |
| 2 | 0 | 0.3999984 s |
| 3 | 1 | 0.49899712 s |

- **错峰**：`t1−t0 = 0.0990002 s`。配置真值 `stagger=0.10s`；既有 `479090` 在同一 tick 重装后立刻执行 `timer -= dt`，所以 1ms 步长下第二管比第一管晚 `0.10 − dt = 0.099s`。测试断言 `(obs + dt − 0.10).abs()<0.002`，**不是改小数值**，也不是把 0.099 说成 0.10。连续极限/配置值为 0.10s。
- **冷却**：每次成功发弹后 `cooldown_after == 0.20`（容差 1e-6）；第二管（0.19900022s）成功重置冷却后，下一轮首管在 0.3999984s 才发 → `cooldown_gap_obs = 0.20099817s`（≥0.20s，含 1ms 预热节拍相位）。窗口内实发 4 次、燃料共扣 4（每发 1）。
- RNG：`owner_rng_threshold_sum = a968(0)+a960(0.50)+A+564(1.0)=1.50≥1.0` → `rng_nondeterministic=false`、每候选 `e68=e72=1`、`rng_flags_certain=true`、`rng_substituted=false`。散布字节仍走既有 `substitute_rng_byte` 确定性替代（不是原版 RNG 表，见 §5）。

### 3.4 伤害 / 命中（PI1001→MU201，零成长新档）

真系数（docs/271 §3.3）：

- PI1001：`A+564=1.0`、`A+960=.50`、`A+964=1.00`、`A+968=0`、`A+988=.25`（#13=.50 × #6=.50）。
- MU201/PI2001：`T+564=0`、`T+948=0`、`T+980=0`、`T+952=1.00` → `v53=1.0`。

`raw_4751e0_with(1,1,150.0,…) = 150.0`（f32 路径），`damage_4751e0_int=150`。完整夹具 `[WE100-HIT]` 实测：

```text
spawned=2 hits=2 formula_total=300 hp_applied_total=300 mu201_hp=29700 raws=[150.0, 150.0]
```

- 两发分别来自 barrel 0/1，各 `raw=150.0 → dmg=150`，`hp_before−hp_after=150`；`gate_open=true`/`hp_applied=true`；`hit_formula_damage_total=300`、`hit_damage_total=300`；MU201 HP `30000→29700`。
- 事件断言：`hit_ceffect=SLG_EFFECT_HIT_SmallShell000`（与 WE200 同款）、`hit_se=SLGSE_hit06_`（WE100 自己，不是 WE200/WE670 的 hit05）、`power=150`、`fuel_cost=1`、`speed=2500`、`max_age=3.0`、`range=2000`、`class_mask=0x1C`。
- **夹具性质**：纯模块，无 GPU/窗口/默认局；MU201 包围球用真实半径 `166.476`（docs/265 §1.4），中心沿夹具直线放在 `(0,0,1000)`；两枪口用 `x=±8.7,y=z=0` 的直线夹具姿态（不是从单位世界矩阵取的实机姿态）。这是对火控→事件→弹道→伤害的垂直验证，不是实机命中率/原版逐项碰撞几何的取证。

## 4. 回归（新 release 实跑）

### 4.1 单测 / 三形态 / 构建

| 项 | 结果 | 日志 |
|---|---|---|
| 改后全量 `cargo test -p desktop --bin desktop --offline` | **1861 passed / 0 failed / 10 ignored**（153.25s；基线 1854 → **+7**） | `_tmp/round116_full_test.log` |
| `cargo check -p desktop --offline` | exit 0（55 warnings，既有） | `_tmp/round116_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0（9 warnings） | `_tmp/round116_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0（13 warnings） | `_tmp/round116_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | Finished release in 49.77s；55 warnings | `_tmp/round116_build_release.log` |

`git diff --check` 通过；未做全仓 `cargo fmt`（避免无关格式漂移）。

### 4.2 脚本回归（新 release `E828D33A…` 上实跑）

| 脚本 | 结果 | 日志 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 97，失败 0**，exit 0 | `_tmp/round116_check_slg_m2_beam.log` |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0 | `_tmp/round116_check_slg_hud.log` |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（m2_beam / hud / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round116_check_slg_gate.log`、`_tmp/slg_gate/` |

> 首次 m2_beam 因控制台 GBK 无法打印末尾 `✅` 而 exit 1（断言已 97/0）；设置 `PYTHONIOENCODING=utf-8`/`PYTHONUTF8=1` 后重跑 exit 0，上表是重跑结果。与代码无关。
> `behavior_evidence` 门禁 PASS；本轮未改台账文件，未观察到台账漂移。

### 4.3 0111 / 0121 默认局（逐项同哈希）

新 release 实跑（check_slg_m2_beam 的默认 case；截图 SHA-256 前 16 位）：

| 路线 | 实测结果 | 与 docs/270 基线 |
|---|---|---|
| 0111 `--debug slg --payload 0x0111 --auto confirm --expect advance` | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` | 同 outcome/frames/shots |
| 0121 `--debug slg --payload 0x0121 --auto confirm --expect result` | `PASS outcome=Some(Result) phase=Done frames=2983 shots=7` | 同 outcome/frames/shots |

**0111 五图**：`01=E66A19EBB786A1DA` / `02=62D46DAD91007D16` / `03=C195789FE8361E55` / `04=54D93D195E9C9AAD` / `05=2241F28C4B424F14` —— **逐一与 docs/270 §4.3 相同**。

**0121**：`01=83E7DE331ED38385` / `02=5C4B0513E6124819` / `03=72CC26894A8CE74C` / `04=427D31584CBB4EFE` / `result_02=875D67D68A3CE5AB` / `result_03=DC95508A57EB86D5`；`result_01` 由脚本 `expect_hash` 钉住并 PASS —— **与 docs/270 §4.3 相同**。

默认日志里只有**既有占位行** `WE100「火神炮」4发/击破(占位 #10=4)`（MU100 待机展示）；`[SLG-WE100` 前缀出现 **0** 次，没有 WE100 profile setup/火控/实发。默认 0111/0121 的 WE200/WE202/WE670/0x1002 行为与像素未动。

## 5. 限制 / 未证 / 明确未做

1. **`code=0x0100` 未证**：只是 docs/271 §1.1 的命名规律推断，没有运行时打印真实 `weapon+64`。本轮为让 profile 能填 `E+0` 暂用，代码/文档均标未证，真值单测不断言它。接默认局前必须先从真实武器对象打日志确认，不能把它写成已证表值。
2. **未接默认可玩流程**：`M1_REAL_AW_WEAPONS` 未改、没有 MU100 目标绑定/接敌/外循环；docs/271 §4.2 已述 MU100 初始距 MU201 约 11361 > WE100 2000。本轮没有新增 `--debug slg` WE100 入口，**没有真机 WE100 画面/音效验收**，只有纯模块单测；不能宣称“默认局可玩 WE100”。
3. **FX/SE 仅符号级**：CEffect/SE 符号来自 docs/271 §1.4；没有重跑 SE 编号→wav、CEffect→tbl 映射，也没有播放/渲染。`muzzle_ceffect`/`fire_se` 只存 profile，`WeaponShots` 不消费；事件仅带真实已有语义的 `E+148/E+152`（命中 FX），没有伪造枪口事件字段。
4. **散布 RNG 仍是既有确定性替代**：WE100 的 `E+68/E+72` 由 `v17=1.50` 数学确定 1/1（不是近似），但 `479B50` 的散布字节仍用 `WeaponFireControl::substitute_rng_byte`，非原版 `ctx+504/+508` 随机表；本切片不声称逐次落点与原版随机序列一致。
5. **碰撞/实弹仍是现有近似**：`WeaponShots::advance` 的移动弹线段-球、自半径 0、真实模型包围球近似沿用 docs/232；夹具球心是人为直线摆位，非实机 CShot 几何逐项取证。
6. **伤害只断言零成长新档**：150/发来自 PI1001/MU201 当前真系数；实际存档成长会改 `A+988` 等，集成时必须走 `CombatStats`，不得写死 150。本实现只传系数快照，公式本身未写死。
7. **未证项未扩面**：WE100 的 `#15=.75`/第二抽阈值未参与（v17≥1 必 else）；未做 WE400 零速支、WE810、WE821，未改任何其它武器数值/断言。
8. **release 大小与基线同为 10,906,112 B** 但 mtime/SHA 已变（23:24:21 / `E828D33A…`）；以 SHA 为准，未沿用旧基线。

## 6. 证据边界三问（诚实口径）

- 这轮改的**原版有吗**？有：WE100 的 Wepon1/Unit_AW1 字段、FX 符号与骨架帧见 docs/271；per-profile 字段只是把既有普通武器链真实参数化，没有新增玩家可见玩法。
- 依赖是**游戏资产还是别处**？真资产 `ou02A_frame.x` 经 `Assets::open_default()` 从游戏数据只读解析；参数/符号来自原表取证文档；测试的弹道球心是夹具几何（已明确标注），不是游戏资源替代品。
- 差异单/台账有没有这一项？本轮是独立 debug/test 子集、默认局零行为变化，`behavior_evidence` 门禁 PASS；未改台账，未观察到漂移。后续若接默认局，必须另立可玩行为回归与台账条目。
