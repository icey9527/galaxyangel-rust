# 286 — Round132：EF 开火 —— MU202 EF 机动实例消费 handoff → 槽0 WE670 火控（默认关）

> Round132（goal 第 21 轮）· 子代理 `impl-ef-mu202-fire` · 2026-12-26 18:5x–（Asia/Tokyo）
> 开工：HEAD=`79f6b5f`，工作树干净；release 基线 `target\release\desktop.exe` 2026-12-26 17:48:00，
> 11,129,856 B，SHA-256 `277BD8620875E818A80DCCCB40BD48472334DA37B97C7668807A3D058AB9A21E`。
> **零真实鼠标/键盘自动化**（只读文件 / 伪 C / 单测 / release 既有命令行自测）。
> 不 commit/push。未调任何数值、未放宽任何既有断言。
> 状态：**完成**（A 取证 ✅ / B 代码 ✅ / C 验收夹具 ✅ / D 回归 ✅；未完成项见 §E）

---

## 0. 一句话

- Round131 的 `M1RealMu202Mover`（默认关 `M1_ENABLE_MU202_MOVE`）每帧调 `tick_489e50` 拿到
  `TaskStep { handoff, .. }`，当时**直接忽略**（只移动）。
- 本轮新增默认关开关 **`M1_ENABLE_MU202_FIRE: bool = false`**（需 `M1_ENABLE_MU202_MOVE` 也开）：
  MU202 自己的 `EfReturnFire`（槽0 WE670，真实 `ou36A_frame.x`：`ou36_Turret_01` + `muzzle01_1..3`）建在
  `M1RealMu202Mover.ef_return_fire` 里，**目标 = MU100**（MU202 的初始目标；不是 MU101），
  `owner_type=0x2001`（MU202=PI2001），伤害系数取 `units[MU100].combat` 的 `CombatStats` 真值。
- `TaskStep.handoff`（state1 TRANSITION / state2 ATTACK-RUN 动作帧）→ 允许本 tick 驱动 WE670 火控；
  state0 / 阵亡 → 不驱动火控（已发弹体仍推进）。
- MU201 的现有还击（→MU101，345/发，9 发 2 中）**不变**：同一份 `ef_return_fire_step`，`handoff=true`、
  `owner_type=0x2001`、MU 名来自 drive（默认仍是 `MU201`/`MU101`，日志逐字不变）。
- 默认两开关都关 → 0111/0121 行为不变（§D 待实测回填）。

---

## A. 取证：MU100 作为 WE670 目标的真值（不是 345/发）

`4751E0` f32 公式（docs/245 §3、`weapon_shot.rs::raw_4751e0_with`）：

```
raw = ((A+564+1)*W+172*A+988 − (T+564+1)*int(T+948)*T+980) * ((E+72?A+964:0)+1) * v53
v53 = (hp_ratio > ctx_13292) ? T+952 : 1.0
```

- **射手 MU202 = MU201 同型同机师**：UN2107 / PI2001 → `A+564=0.0`、`A+988=0.50`、`A+964=0.50`、
  `A+960=0.05`、`A+968=0.0`（docs/245 §3.2/§3.3；`M1Unit.combat` 实取）。WE670 `power +172=500`。
- **目标 MU100 = UN1001 / PI1001**（docs/271 §3.3、docs/277 §1.3）：
  - `T+564` = PI1001 `#4=100` → `sp_ratio = 1.0`（`PilotCombat::sp_ratio(100, .70)` → 1.0）
  - `T+948` = UN1001 `#133` = **100**
  - `T+980` = PI1001 `#11=0.40`、`#14=1` → g=0 → `merge_pilot_coeff(0.40,0,0)` = **0.20**
  - `T+952` = UN1001 `#134` = **0.70**
  - 对照 MU101 = UN1002 / PI1002：`T+564=1.0`、`T+948=100`、`T+980=0.10`、`T+952=1.0` → 345。
- **MU100 的 `ctx_13292`**：`v53` 阈值仍未取证（docs/245 §8-5、docs/232 同一口径）。既有
  `WeaponShots::advance(..., ctx_13292=None)` 对 `T+952 != 1.0` 的 `v53_coeff` 返回 `None` →
  `unwrap_or(1.0)`。因此本轮沿用既有口径 `v53=1.0`：
  - `raw = ((0+1)*500*0.50 − (1+1)*100*0.20) * (0.50+1) * 1.0 = (250−40)*1.5 = 315.0` → **dmg = 315/发**。
  - 若真实 `ctx_13292` 使满血时走 `T+952=0.70` 分支 → `220.5 → 220/发`；该阈值未取证，**不猜**，如实列入未完成项。
  - **不是 345**（345 只对 MU101 的系数成立）。
- MU100 HP = UN1001 `#100` = **7000**（不是 5000；docs/277 §1.3 真表）。`ceil(7000/315) = 23` 发击毁。

---

## B. 代码改动（`apps/desktop/src/modes/slg/scene.rs`）

1. 新常量 `M1_ENABLE_MU202_FIRE: bool = false`（独立于 Round131 的 `M1_ENABLE_MU202_MOVE`，两者都开才建火控）。
   理由：保持 Round131「只移动」夹具与其断言原样（开关只开 MOVE 时行为逐字节不变）。
2. `EfReturnFire` 加 `owner_type_used: u16`（默认 `OWNER_TYPE_MU201=0x2001`）；`EfReturnFireDrive` 加
   `owner_type: u16` 与 `handoff: bool`；`ef_return_fire_step` 的火控段门改为
   `if target_alive && owner_alive && drive.handoff`，`ProfileTickInputs.owner_type = drive.owner_type`。
   事件级日志里的 `MU201`/`MU101`/`345` 改为来自 drive 的 shooter/mover（默认调用仍传 `"MU201"`/`"MU101"`，
   文本逐字不变；verbose 的 preview 专属行保持原样）。
3. `M1RealMu202Mover` 加 `ef_return_fire: Option<EfReturnFire>`、`last_handoff: bool`、`handoff_frames: u64`；
   `M1RealMu202Snapshot` 加 `last_handoff` / `handoff_frames` / `we670_built`。
4. `SlgScene.m1_mu202_fire_on: bool`（初值 `M1_ENABLE_MU202_FIRE`；test-only `force_m1_mu202_fire_for_test`）。
5. `m1_real_mu202_build_we670(owner_idx, target_idx, owner_id, target_id)`：走同一个
   `m2approach_build_ef_return_fire`（真实骨架/3 根 muzzle/WE670 profile/class mask），目标系数取
   `units[MU100].combat`，目标包围球取 `real3d.debug_unit_bounding_sphere("MU100")`，`ef.target_mox="ou02A.mox"`，
   setup 行打印全部真值（T+564/T+948/T+980/T+952、v53、raw、dmg、owner_type、需弹数）。前置不可用 → 事件级日志 + None。
6. `m1_real_mu202_init`：火控开关开时把目标 MU100 的 3D 世界矩阵也对齐 au `GA001`，调 builder 建 `ef_return_fire`；
   setup 日志按是否建火控选择「只移动、不含开火」或「含 WE670 槽0 火控…」。
7. `m1_real_mu202_step`：`st.last_handoff = step.handoff`；每帧（含阵亡停滞后）调
   `m1_real_drive_mu202_we670(&mut st, dt, step.handoff)`：
   - `handoff=true` → `ef_return_fire_step`（①推进旧弹 ②驱动火控 → 生成新弹）；
   - `handoff=false` → `ef_return_fire_step` 只推进旧弹，火控不 tick；
   - `EfReturnFireDrive`：`shooter_mu=MU202`、`mover_mu=MU100`、`owner_idx= MU202 idx`、`target_idx=MU100 idx`、
     `target_speed=0.0`（本子集 MU100 静止于 GA001）、`fire_gate=true`（同默认局火控门）、`owner_type=0x2001`。
   - 伤害写回走既有 `ef_return_fire_step`：`self.units[target_idx].hp`（MU100）；击毁 → `aw_lost += 1`。
   - **燃料同一本账**：WE670 每发 -5 写在 `units[MU202].fuel`；每 tick 开头先 `st.unit.fuel = units[MU202].fuel`
     读回（EF 0x2000 类移动本身不扣油），否则本函数末尾 `units.fuel = st.unit.fuel` 会把射击消耗覆盖回 30000。
     实弹扣油 → `fuel 30000→29835`（33 发）。
8. `m1_real_mu202_we670_stats()`（test-only）返回 `M1RealMu202We670Snapshot`（spawned/hits/hp 实扣/公式伤害/
   last_hit/首射程帧/killed/owner_type_used/target_coeffs/fuel）。
9. 既有 Round131 夹具（只开 MOVE）**不改**：`ef_return_fire=None` → 无 WE670 日志/零伤害，原断言继续成立。
10. 新增验收夹具（`tests/mod.rs`，见 §C）。

未改：`weapon.rs` / `weapon_shot.rs` / `move.rs` 的公式与数值；MU201 的 `m1_real_drive_ef_return_fire` 除补
`owner_type`/`handoff` 两个字段外无改动；其它 `M1_ENABLE_*` 仍 false；验证脚本未改。

---

## C. 验收夹具与实测数字（`apps/desktop/src/modes/slg/tests/mod.rs`）

### C.1 新增两条单测

1. `m1_mu202_ef_fire_switch_is_default_off_and_requires_move`（`slg-real`）：`M1_ENABLE_MU202_MOVE == false`
   且 `M1_ENABLE_MU202_FIRE == false`。
2. `m1_mu202_ef_we670_fire_via_handoff_vertical_slice`（`slg-real + debug-tools`）：
   `start_mu202_move_for_test(0x0111)` → `enable_m1_mu202_only_fixture_for_test()`（关其它真实实例+压制全部占位伤害）
   → `force_m1_mu202_fire_for_test(true)` → `attach_real3d_for_test(0x0111)`（真实 3D 骨架/包围球/世界矩阵）
   → `issue_all_attack()` → `tick(1/60)`，推 12000 帧，逐帧采 handoff / 火控 tick / 实弹 / HP / fuel。

### C.2 实测（本机确定性；最终版日志 `_tmp/round132_mu202_fire_test.log`）

| 项 | 实测 |
|---|---|
| 首帧 f=1（state0） | `we670_built=true`、`last_handoff=false`、`handoff_frames=0`、`driven_ticks=0`、spawned=0、hits=0；MU100 HP=7000、MU202 fuel=30000 |
| 目标系数（`CombatStats` 实取） | `T+564=1.0`、`T+948=100`、`T+980=0.20`、`T+952=0.70`（PI1001/UN1001） |
| setup | `[SLG-WE670] setup（MU202 EF 机动实例 → MU100）`：真实 `ou36A_frame.x`（`ou36_Turret_01` + `muzzle01_1..3`）、`owner_type=0x2001（MU202 = PI2001）`、`v53=1.000`、`raw=315.0000 → dmg=315`、需 23 发击毁 |
| state1 | **f=6158**，dist=4987.2725 < far=5000（同 Round131 只移动）；迁移当帧仍 state0 动作：f=6158 `last_handoff=false, handoff_frames=0, driven_ticks=0, spawned=0` |
| handoff 开始消费 | **f=6159**（state1 第一个动作帧）：`last_handoff=true, handoff_frames=1, driven_ticks=1`；f=6523 时 handoff 已消费 365 帧、仍未发弹（火控门未开） |
| 火控门打开 | **f=6504**：真实 muzzle→MU100 真实包围球表面最短 **3998.10** ≤ WE670 max_range 4000 |
| 首轮实弹 | **f=6524**：3 管同帧（`muzzle01_1/2/3`，`muzzleFrameId=5/6/7`）；此时 driven_ticks=handoff_frames=366 |
| state2 | **f=7868**，dist=988.82385 < near=1000（同 Round131）；迁移当帧 `attack_run=false`；`handoff_frames=1710`、`driven_ticks=1710`（= 7868−6158；**不是 7868** → 只在 handoff 帧 tick 火控） |
| f=7868 累计 | `spawned=33`（11 轮 × 3 管，2.0s 冷却：6524/6644/…/7724）、`hits=14`、`hits_hp_applied=14`、`hit_damage_total=4410`、`hit_formula_damage_total=4410`、`last_hit_dmg=315` @ f=7771 |
| MU100 HP | **7000 → 2590**（−4410 = 14×315）；9 个掉血 tick：6792:7000→6370 / 7009→6055 / 7118→5740 / 7227→5110 / 7445→4795 / 7553→4165 / 7554→3850 / 7662→3220 / 7771→2590；每 tick 掉血均为 315 的整数倍（部分 tick 落 2 发） |
| MU202 fuel | 30000 → **29835**（33 发 × −5；`units[MU202].fuel` 与快照同值） |
| f=7869（ATTACK-RUN） | `attack_run=true`、`last_handoff=true`、`handoff_frames=1711`、`driven_ticks=1711`、spawned 仍 33、HP 2590 |
| f=7869..12000 | state2 继续 → 远离到 state0（`handoff=false`）**1368 tick**（火控不 tick、不生成新弹；driven 不增）→ 再进 state1 恢复消费；逐帧 `driven_ticks == handoff_frames`，handoff=false 帧 spawned 不增 |
| f=12000 | state=1、`handoff_frames=4474 = driven_ticks`、`spawned=39`、`hits=14`、`hit_damage_total=4410`、MU100 HP=2590（存活）、MU202 fuel=29805（39×5）、owner_type=0x2001、killed=None |
| 只影响 MU202 | 夹具内 `m1_real_we670_stats()==None`（MU201 还击实例未建）；MU201 HP=30000；MU202 HP=30000；MU100/MU202 占位 `shots_fired=0`；`living()==(6,13)`（无死亡）；无 `[SLG-WE100`/`[SLG-WE200`/`[SLG-WE821` 日志 |
| 日志 | FIRE 33 条、HIT 14 条（到 f=7868）；HIT 行 `raw=315.0000 → dmg=315`、`T+564=1.00 T+948=100 T+980=0.20 T+952=0.70`、`MU100 HP … hpApplied=true`；FIRE 行 `MU202 fuel …→…`、`MU100 的武器另计`，**无 MU201 还击日志**；无 KILL |

> 任务书括注「MU100 HP 5000→…」与真表不符：MU100 = UN1001 `#100` = **7000**（docs/277 §1.3、docs/285 §C.2 已记 7000）；
> 本轮按真值 7000→2590，未改数值。
> 任务书括注「345/发」对 MU100 不成立：MU100 的 CombatStats 真值（T+564=1.0、T+948=100、T+980=0.20、T+952=0.70）
> 代入同一 `raw_4751e0_with` → **315/发**（不是 345）。未调数值。

### C.3 既有 Round131 两条测试

**未改断言**，`cargo test … m1_mu202_ef -- --nocapture` → 2 passed（`_tmp/round132_mu202_baseline.log`）：
只开 MOVE（FIRE 默认 false）→ `ef_return_fire=None` → 无 WE670 日志/零伤害/MU100 HP 恒 7000，逐项同 Round131。

---

## D. 回归

### D.1 单测 / 三形态 / 构建

| 项 | 结果 | 日志 |
|---|---|---|
| 定向：`cargo test -p desktop --bin desktop --offline m1_mu202_ef -- --nocapture`（既有 Round131 两条，未改断言） | 2 passed / 0 failed（1935 filtered） | `_tmp/round132_mu202_baseline.log` |
| 定向：`… --offline m1_mu202_ef_we670_fire_via_handoff_vertical_slice -- --nocapture` | **1 passed** / 0 failed（1938 filtered，30.32s） | `_tmp/round132_mu202_fire_test.log` |
| 全量：`cargo test -p desktop --bin desktop --offline` | **1929 passed / 0 failed / 10 ignored**（finished 136.07s；基线 1927 → **+2**：tests/mod.rs 2 条新测试；零删除、零新增 ignore、零改旧断言） | `_tmp/round132_full_test.log` |
| `cargo check -p desktop --offline` | exit 0；`generated 55 warnings`（同基线） | `_tmp/round132_check_default.log` |
| `cargo check -p desktop --offline --no-default-features` | exit 0；`generated 9 warnings`（同基线） | `_tmp/round132_check_nodefault.log` |
| `cargo check -p desktop --offline --no-default-features --features slg-real` | exit 0；`generated 13 warnings`（同基线） | `_tmp/round132_check_slgreal.log` |
| `cargo build --release -p desktop --offline` | exit 0 | `_tmp/round132_build_release.log` |

**release 基线 → 本轮**：`target\release\desktop.exe`
- 基线（开工实测）：2026-12-26 17:48:00 / 11,129,856 B / SHA-256 `277BD8620875E818A80DCCCB40BD48472334DA37B97C7668807A3D058AB9A21E`
- **本轮（重编后实测）：2026-12-26 19:38:33 / 11,142,144 B / SHA-256 `83606A59822E81C5503FEB787237065CA4A5FE7A9CA5AB5E4A86756683AFBC01`**

### D.2 脚本回归（新 release 上实跑；`PYTHONIOENCODING=utf-8`）

| 项 | 结果 | 日志 |
|---|---|---|
| `python tools\verify\check_slg_m2_beam.py` | exit 0；**通过断言 97，失败 0** | `_tmp/round132_verify_m2beam.log` |
| `python tools\verify\check_slg_hud.py` | exit 0；**通过断言 102，失败 0** | `_tmp/round132_verify_hud.log` |
| `python tools\verify\check_slg_gate.py` | exit 0；**8/8 PASS**（slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） | `_tmp/round132_verify_gate.log`、`_tmp/slg_gate/*.log` |

### D.3 开关关时 0111 / 0121 逐项同哈希

- 基线：开工时 `_tmp/m2_selftest/` 既有产物实算 → `_tmp/round132_hash_baseline.txt`；新 release 跑完 m2_beam/hud 后实算 → `_tmp/round132_hash_after.txt`。
- **12/12 逐项相同**（程序化整行比对 `all_lines_identical=True`；包含 result_01，脚本 `expect_hash` 也 PASS）：
  - 0111 五图：`E66A19EBB786A1DA` / `62D46DAD91007D16` / `C195789FE8361E55` / `54D93D195E9C9AAD` / `2241F28C4B424F14`
  - 0121 六图 + result_01（`_tmp/round132_hash_after.txt`）：与基线逐项相同，`result_02=875D67D68A3CE5AB`、`result_03=DC95508A57EB86D5`
- 默认日志（`_tmp/m2_selftest/default.log` 实算）：`[SLG-EF-MOVE` **0** 次、`MU202 EF 机动实例 → MU100` **0** 次、`[SLG-WE670] setup（默认可玩流程真实对）` **1** 次（MU201 的现有还击照旧建态）→ 两开关默认关时行为未变。

### D.4 改了什么（文件）

| 文件 | 改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | +`M1_ENABLE_MU202_FIRE`（默认 false）、`EfReturnFireDrive.owner_type/handoff`、`EfReturnFire.owner_type_used`、`M1RealMu202Mover.ef_return_fire/last_handoff/handoff_frames`、`M1RealMu202Snapshot` +3 字段、`M1RealMu202We670Snapshot`、`m1_mu202_fire_on` 字段/初始化、`m1_real_mu202_build_we670`、`m1_real_drive_mu202_we670`、`m1_real_mu202_init/step` 接线、燃料读回、test-only `force_m1_mu202_fire_for_test`/`m1_real_mu202_we670_stats`；`ef_return_fire_step` 事件级日志改为 drive 名字（默认文本不变） |
| `apps/desktop/src/modes/slg/tests/mod.rs` | +2 条测试（默认关护栏、MU202→MU100 WE670 垂直验收 12000 帧） |
| `docs/286-…md` | 本文 |

未改：`weapon.rs` / `weapon_shot.rs` / `move.rs` 的公式与数值；其它 `M1_ENABLE_*` 仍 false；验证脚本/台账/`Cargo.toml`/lock；未 commit/push。

---

## E. 未完成项 / 交接

1. **`ctx_13292` 未取证**：MU100 的 `T+952=0.70` 使 `v53` 非恒等。本轮沿用既有 `ctx_13292=None → v53=1.0` 口径 → 315/发。
   若原版阈值使满血走 `0.70` 分支 → 220/发。需从原版 `ctx+13292` 取证后再定；`WeaponShots::advance` 已参数化 `ctx_13292`。
2. **MU100 静止子集**：本实例不驱动 MU100 的机动（speed=0，au `GA001`）；原版 MU100 的 `#111=移动` 走 `48C740`（docs/285 §B.3 ⑨）。
3. **`4847C0` 通用槽循环**：MU202 走的是我们自己的 `ef_return_fire_step`（与 MU201 还击同一个），不是 `4847C0` 的通用武器槽循环；
   `TaskStep.handoff` 只是「state1/2 会调 4847C0」的使能标记。`owner_type` 已参数化（0x2001）。
4. **EF 火控的 `E+68/E+72`** 仍是 PI2001 的确定性替代（1/1，约 94.9%）；5.1% 的 `34/发` 分支未建模（同 docs/245/258）。
5. **默认局**：两开关都关 → 默认 0111 里 MU202 仍走旧占位，MU201 的 WE670 还击不变；MU202 真实开火只在测试夹具/未来打开开关时发生。
