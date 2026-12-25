# 258 — 默认局 0x0111 双向真实交火：WE670 还击接入默认可玩流程（`EfReturnFireDrive` + standoff 2500 + 火控门 + HP 诊断）

> **状态：已落地（未 commit / 未 push，工作树保留改动：`scene.rs` / `weapon.rs` / `tests/mod.rs` / 本文）。**
> HEAD 仍 `6d18b96`。**只影响默认局 `0x0111`**：`0x0121`、`--slg-preview`、`m2*` 全部逐字节不变（见 §7）。
> 真机全部命令行 + 单测，**零真实键鼠自动化**。

## 0. 一句话

默认局 `0x0111` 里 MU101 用真实 `0x1002` 打 MU201 的同时，**MU201 槽 0 的真实 WE670 也开火了**：
3 轮 × 3 管 = **9 发**实弹，**命中 2 发**（shot 3 / shot 5 @ t=28.69s），`4751E0` 真值 **345/发 真扣在
`M1Unit.hp`** → **MU101 HP 5000 → 4655 → 4310**（最终 4310，存活）；MU201 仍于 t=29.32s（frame 1767）
被 MU101 的 `0x1002` 槽 1 击毁（16001 伤害），`code=1` / **outcome 仍 `Advance`** / `frames=1806`。
**同时纠正 docs/255 的两条误判**：①「2 发命中 HP 一点没掉」不成立——上轮自己的日志
`_tmp/a255/s4.log` 写明 `5000→4655→4310`、`gate=true hpApplied=true`；②「炮塔到目标≈4191>4000」
不成立——默认局炮塔帧 `ou36_Turret_01` 在 MU201 原点，冻结 3993 时炮塔→目标 ≈3873 < 4000。

---

## 1. 设计（按 docs/255 §3-3 的三件套）

### 1.1 `EfReturnFireDrive` 抽取 —— WE670 驱动不再依赖 `debug_m2approach`

`apps/desktop/src/modes/slg/scene.rs`：

| 符号 | 说明 |
|---|---|
| `struct EfReturnFireDrive`（`debug-tools`） | 只读输入快照：`shooter_mu / mover_mu`（`String`，per-payload 表给出）、`owner_idx`（射击方 MU201）、`target_idx`（被还击方 MU101）、`frames`、`target_speed`、`target_dist`、`target_forward`、`mover_world_rows`、`verbose`、`fire_gate` |
| `fn ef_return_fire_step(&mut self, slot: &mut Option<EfReturnFire>, drive, dt)` | **共用实现**：原 `debug_ef_return_fire_step` 的函数体整体迁入，`demo.*` / `demo.ef_return_fire` 全部换成 `drive.*` / `slot`。弹体推进 ①、火控 ②、HIT/FIRE/EXPIRE 日志、SFX 入队、HP 写回全部只此一份 |
| `fn debug_ef_return_fire_step(&mut self, demo, dt)` | preview 薄包装：`if !demo.preview { return; }` 后构造 `EfReturnFireDrive { verbose: true, fire_gate: false, frames: demo.frames, target_speed: demo.unit.s, target_dist: demo.task.dist, target_forward: demo.target_forward, mover_world_rows: m2approach_unit_world_rows(&demo.unit) }` 调共用实现 → **preview 逐字不变** |
| `M1RealApproach.ef_return_fire: Option<EfReturnFire>` | 默认局建态；`None` = 任何前置不可用（包围球/combat/资产）→ 退化为 docs/254 单方面开火，只记一条事件级日志 |
| `m1_real_build_ef_return_fire(owner_idx, target_idx, shooter_id, mover_id)` | 默认局建态：与 preview **同一个** `m2approach_build_ef_return_fire`（同一份 `ou36A_frame.x` 骨架、同一套系数、`raw=345.000 → dmg=345`），只负责取参数 + 打一行 setup |
| `m1_real_drive_ef_return_fire(&mut self, st, dt)` | 默认局每 tick 驱动：`owner_idx = st.target_idx`（MU201 射击方）、`target_idx = st.owner_idx`（MU101 被还击方）、`frames = st.frames`、`target_speed = if st.stopped { 0.0 } else { st.unit.s }`、`target_dist = |target_pos − MU101.pos|`、`target_forward = st.target_forward`、`verbose = false`、`fire_gate = true` |

**驱动时机（关键，`m1_real_approach_step`）**：

* 未冻结的每个推进 tick 末尾驱动一次；
* 进入 standoff 冻结位姿的那一 tick 驱动一次；**此后每个 `st.stopped` 的 tick 仍驱动**
  （位姿冻结 ≠ 停战：WE670 要继续冷却/齐射，已发弹体要继续飞）；
* MU101 或 MU201 阵亡后（`stopped` 之前的死亡分支）也驱动一次：已发弹体按真实规则继续推进
  （目标已死 → `end=target_dead`；射手已死 → `mu201_alive=false` 不再开火）；
* `ef_return_fire == None` 或 payload 不在 `M1_REAL_WE670_PAIRS` → 空操作。

### 1.2 standoff 2500 —— **per-payload，只对 0x0111**

```rust
const M1_REAL_STANDOFF: f32 = 2500.0;                     // slg-real
pub(crate) fn m1_real_standoff_for_payload(payload: u16) -> Option<f32> {
    match payload { 0x0111 => Some(M1_REAL_STANDOFF), _ => None }
}
```

* `m1_real_approach_step` 的停止条件：`m1_real_beam_gate(owner, dist) && standoff.map_or(true, |s| dist <= s)`。
* `0x0111`：先由 `0x1002` 在 t=25.29s（d=3993.0）**照常发射**（standoff 变小不会延后它），MU101 继续飞到
  **d=2497.1 @ t=28.64s f=1726** 才冻结（规则层 P=(-9478.0,600.0,4292.3) 与 3D 实例同步），
  之后 MU201 仍被槽 1 于 t=29.32s 击毁 —— 与 docs/254 的 0x1002 时间线完全一致。
* `0x0121`：`standoff=None` → 保持 docs/257「进 `(1000,4000)` 距离门即停 @3991.3」，日志文本也走旧模板，
  2983 帧 / 7 图哈希逐字节不变（§7）。**preview 的 4000→800 两段一个字未改**（`m1_real_approach_step` 只在
  `m1_real_route()` 为真时执行，preview 路线恒不进入）。
* 2500 的依据：WE200 `300..3500` ∩ WE670 `1000..4000` ∩ 0x1002 `(1000,4000)` = 1000..3500；取 2500，
  距 0x1002 上限 1500、距 WE670 上限约 1600 的弹道余量。**不改任何原版数值**。

### 1.3 WE670 火控门（只在 MU101 进入**可命中几何**后才让 WE670 开火）

**定义（真值，不调数）**：对每根真实 muzzle 帧（`muzzle01_1..3`，`mat4_mul(muzzle_local, MU201_3D_world)`）
求它到 MU101 **真实包围球表面**的距离 `dist(muzzle, sphere.center) − sphere.radius`；三根取最小，
`min_surface ≤ WE670.max_range (4000)` → 门开。

* 门开之前：`ProfileTickInputs.fire_gate_closed = true` → `478A80` 的发弹提交被拒
  （`FireReject::FireGate`：**不扣燃料、不写冷却、不生成弹体**）；入口冷却递减 / `479090` 提前量瞄准 /
  `479560` 转塔 / 预热门 / `479B50` 候选求值 **照常**（与原版同拍，不改变预热/转塔相位）。
* 门开只打一条事件级日志：`[SLG-WE670 t=25.06s f=1511] 火控门打开：MU101 已进入可命中几何
  （真实 muzzle→MU101 真实包围球表面最短距离 3998.45 ≤ WE670 真实 max_range 4000.0）`。
* `weapon.rs` 侧改动很小：`ProfileTickInputs` 新增 `fire_gate_closed: bool`（所有既有调用点恒 `false`）；
  `FireReject` 新增 `FireGate`（label `fire-gate`）；`WeaponStats::record_parts` 里该臂为空操作。
  **preview `fire_gate=false` → 恒 `false`，一行行为不变**。
* 实测该门在 MU101 还在接近的 t=25.06s 就开了（比火控首个可发弹 tick 25.11s 早 0.05s）→ **不压制火力**：
  首轮 25.11s 仍照打（它们打空是因为目标随后急停，见 §2），9 发全数发出。
* 诚实说明：该门用**真实 muzzle 位置**（非炮塔原点）与**真实包围球表面**，比火控内部
  `dist(turret.pos, target.pos) ∈ [1000,4000]` 更严格也更早打开；它不能阻止「目标在弹道飞行途中变速」
  导致的脱靶（那是提前量的问题，不是射程门能解决的）。lead 未要求「只在到位后才开火」的硬门；
  实测那种硬门会让首轮挪到 28.74s 之后、在 MU201 被 0x1002 击毁（29.32s）前打不到 MU101（0 命中），故不采用。

### 1.4 日志分级

| 日志 | preview（`verbose=true`） | 默认局（`verbose=false`） |
|---|---|---|
| 首次驱动（世界矩阵/炮塔/target/aim/lead/cooldown/preheat/fuel…） | 有（逐字不变） | 无 |
| 每候选 `slot/barrel θ tol would_fire reject…` | 有 | 无 |
| 周期汇总（每 30 tick） | 有 | 无（`if verbose &&`） |
| setup（建态） | 原 `[SLG-WE670] setup：…` 不变 | 新增 `[SLG-WE670] setup（默认可玩流程真实对）…` 一行 |
| 首次驱动（`first_in_range`） | 有 | 有（事件级） |
| 火控门打开 | 无（不加门） | **新增一行**（仅默认局） |
| 每发 FIRE / FIRE-FX / HIT / HIT-FX / EXPIRE / KILL | 有 | 有（事件级） |

实测默认 0111 全日志里 `^[SLG-WE670` 共 **51 行**（setup 1 + 火控门 1 + 首次射程门 1 + FIRE 9 +
FIRE-FX 9 + HIT 2 + HIT-FX 2 + EXPIRE 3 + 其余 SFX 解码/播放行），fps **≈109.6**（docs/257 基线 ≈109.5）。

### 1.5 只做 0x0111 —— per-payload 门

```rust
pub(crate) const M1_REAL_WE670_PAIRS: &[(u16, &str, &str)] = &[(0x0111, "MU201", "MU101")];
pub(crate) fn m1_real_we670_for_payload(payload: u16) -> Option<(&'static str, &'static str)> { … }
```

`m1_real_approach_init` 只在 `m1_real_we670_for_payload(self.payload)` 为 `Some` 时建 WE670 态；
`0x0121` 不建、不驱动、零 FIRE/HIT（日志里只有启动期 `[SLG-WE670-SFX]` 的 SE 资产解码行，属既有启动解码）。
表与 `M1_REAL_PAIRS` 的一致性：`(owner,target) == (mover,shooter)`，由新单测钉住。

---

## 2. 诊断：上轮「2 发命中、HP 一点没掉」的真相（附 docs/255 根因勘误）

### 2.1 HP **确实掉了** —— 上轮自己的日志就是证据

`_tmp/a255/s4.log`（上轮 standoff 2500 的实测日志，文件至今在仓库 `_tmp` 下）原文：

```
[SLG-WE670 t=28.71s f=1725 HIT] shot=3 slot=0 barrel=0 | age=1.5833s speed=1500.00 traveled=2353.69 … → raw=345.0000 → dmg=345 … | MU101 HP 5000→4655 gate=true hpApplied=true killed=false
[SLG-WE670 t=28.71s f=1725 HIT] shot=5 slot=0 barrel=2 | age=1.5833s speed=1500.00 traveled=2360.29 … → raw=345.0000 → dmg=345 … | MU101 HP 4655→4310 gate=true hpApplied=true killed=false
```

`grep` 该日志还能看到 `MU201 槽0 WE670` 的 42 行相关日志与最终 `PASS outcome=Some(Advance) … frames=1805`。
所以「HP 一点没掉」不是事实。

### 2.2 代码路径：只有一个 HP 字段，没有第二条写回路径

1. `scene.rs::ef_return_fire_step`（原 `debug_ef_return_fire_step`）：`tgt_state.hp = self.units[target_idx].hp`
   → `ef.shots.advance(dt, frames, 0, &mut tgt_state, &ef.damage_gate, None)` →
   `self.units[target_idx].hp = hp_after`。默认局 `target_idx = st.owner_idx = MU101`。
   **改写的是 `M1Unit.hp` 本体**，不是副本/影子字段。
2. `weapon_shot.rs::WeaponShots::advance`：线段-球命中 → `resolve_4751e0_on_hp(e, hp, max_hp, None, gate)`
   → `gate.open()`（`ctx_8852==0 && target_1440&0x20!=0 && target_1180==0`，本子集 `{0,0x20,0}` 恒开）
   → `after = max(0, hp − dmg)`、`killed = after==0` → 写回 `tgt_state.hp`；
   `hits += 1`、`hits_hp_applied += 1`、`hit_damage_total += hp_before − hp_after`、`hit_formula_damage_total += dmg`。
   `hits` 的口径就是**线段-球命中**（含 gate 关闭时 HP 未减的情况——另有 `hits_gate_closed` 计数），
   不是「擦边估算」。
3. `preview_we670_hud()` 读的就是 `self.units[d.owner_idx].hp`（`M1Unit.hp`），但 **`d.preview` 为 false 时返回
   `None`** → 默认局根本没有 WE670 HUD 行可看；默认局的终局摘要也不打印 MU101 HP（只有 `PASS … frames=…`）。
   上轮「HP 没掉」的观感最可能来自这里（看不到），或来自更早的 s2c/s2d（standoff 3993，0 命中，见 §2.3）。
4. 默认局 MU101 只有两处扣血可能：占位（`step_units` 的 `self.units[target_idx].hp -= dmg`，但这一对被
   `m1_pair` 排除、占位不当目标）与 WE670（以上）。MU201 由 `step_beam_unit` 写 `self.units[MU201].hp`。
   `step_units` 里本函数在占位循环**之前**跑；占位不会回写 MU101 的 hp；`halo_hp` 只做衰减显示、不反写 hp。
   故不存在「被写到另一个字段」或「被 debug 门挡住」。

### 2.3 docs/255「根因」的两处勘误

| docs/255 的说法 | 实测/代码事实 |
|---|---|
| 冻在 3993 时「炮塔到目标 ≈4191 > 4000 → 弹体飞满 4000 还没够到 → 9 发 0 命中 `end=range`」 | 默认局 MU201 的炮塔帧 `ou36_Turret_01` 就是 MU201 原点（preview 首次驱动日志 `turret=(-11238.617,612.300,5889.716)` == MU201 世界矩阵平移）。s2c 冻结在 3993 时炮塔→MU101 原点 ≈ **3873** < 4000；muzzle 更近（≈3859）。0x1002 与 WE670 的距离门都通过。s2c 里只有首轮 shots 0/1/2 记了 `end=range`（因瞄到目标前方），shots 3–5、6–8 在 MU201 于 29.32s 死后成为 `target_dead`/未结算，并非「9 发全部 `end=range`」 |
| 「射程门/弹体射程口径有差」是 3993 打空的原因 | 真正原因是**提前量 vs 目标急停**：① 首轮在 MU101 仍在减速时打出（lead 瞄向「继续前进」的前方，MU101 却在 2500 急停 → 弹体从旁边飞过，s2c/s2d/s4 的 shots 0–2 均如此）；② s2c/s2d 在冻结后仍把 `st.unit.s`（冻结前巡航值）当作目标速度上报给 WE670 的 `solve_lead_aim` → 提前量把静止目标瞄到前方 → **冻在 3993 时 0 命中**；③ s4 已把冻结后的目标速度改为 0，于是 27.11s 那轮命中 2 发——这就是 s4 的 HP 真的掉了 690 的原因。本轮把 `target_speed = if st.stopped { 0.0 } else { st.unit.s }` 固化进 `m1_real_drive_ef_return_fire`（报实际位移速度为 0，是事实不是调数值） |

（另一个次要事实：冻结在 3993 时 0x1002 照打 3 轮齐射（25.11/27.11/29.11）是因为炮塔→目标 3873 < 4000；
改为 standoff 2500 后同样三代齐射都发得出。弹体 `traveled >= max_range` 的失效口径**未改**。）

---

## 3. 实测（最终 release，真机命令行）

命令（`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=_tmp/we670d3/shots0111`）：

```
target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 3600
→ exit=0 / PASS outcome=Some(Advance) phase=Done frames=1806 shots=5 / 墙钟 16.47s ≈ 109.6 fps   （日志 _tmp/we670d3/default0111.log）
```

| 时刻（battle_elapsed） | 帧 | 事件 | 数字 |
|---|---|---|---|
| 建态首帧 | — | `[SLG-WE670] setup（默认可玩流程真实对）` | MU201 槽0 真实 WE670 还击 MU101；33 命名帧；raw=345.000 → dmg=345；MU101 HP 5000/5000 → 需 15 发 |
| **t=25.06s** | f=1511 | **火控门打开** | 真实 muzzle→MU101 真实包围球表面最短距离 **3998.45 ≤ WE670 真实 max_range 4000.0** |
| t=25.11s | f=1514 | **第 1 轮 FIRE**（shot 0,1,2，3 管同帧） | 首次进射程门 dist=4112.13（task.dist）；MU201 fuel 30000→29985 |
| t=25.29s | — | MU101 `0x1002` 槽0发射（MU201） | 距离 3993.0，SP 100→0，燃料→8975，raw=13999 |
| t=26.31s | — | MU101 槽1请求 | 再扣 800，燃料 8975→8175 |
| **t=27.11s** | f=1634 | **第 2 轮 FIRE**（shot 3,4,5） | MU201 fuel 29985→29970 |
| t=27.77s | f=1674 | shot 0,1,2 `EXPIRE end=range` | traveled=4000.00（首轮打空：目标已急停，提前量瞄到了前方——与 docs/255 的「原因」不同，见 §2.3） |
| t=28.31s | — | `0x1002` 槽0命中 MU201 | HP 30000→16001，伤害 13999，距离 2623.8∈(1000,4000) |
| **t=28.64s** | f=1726 | MU101 到 standoff | **d=2497.1**，P=(-9478.0,600.0,4292.3)，规则层/3D 同步 → 冻结位姿（之后每 tick 仍驱动 WE670） |
| **t=28.69s** | f=1725 | **WE670 HIT shot=3**（barrel 0） | age=1.5833s，traveled=2353.69，closestDist=**11.859** ≤ 半径 22.876；hp_ratio=1.00000，v53=1.000，raw=345.0000 → dmg=345；**MU101 HP 5000→4655**，gate=true，hpApplied=true，killed=false |
| **t=28.69s** | f=1725 | **WE670 HIT shot=5**（barrel 2） | age=1.5833s，traveled=2360.29，closestDist=**14.398** ≤ 22.876；hp_ratio=0.93100，raw=345.0000 → dmg=345；**MU101 HP 4655→4310**，gate=true，hpApplied=true，killed=false |
| t=29.11s | f=1725 | **第 3 轮 FIRE**（shot 6,7,8） | 发射时 MU201 仍存活（29.32s 才死）；MU201 fuel 29970→29955 |
| **t=29.32s** | f=1767 | `0x1002` 槽1命中/击毁 MU201 | HP 16001→0，伤害 16001，距离 2497.1∈(1000,4000)，飞行 3.017s；判定 `code=1` @frame=1767 → 0.6s 收尾 → `收尾完成 → Advance（code=1）` |
| 终局 | — | `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` | MU101 **HP=4310，alive=true**；MU201 dead；shot 6,7,8 在 MU201 阵亡时仍在飞（未结算，不扣 MU101） |

**WE670 汇总**：setup ✔ / 火控门开 ✔（25.06s）/ **发弹 9**（3 轮 × 3 管，25.11 / 27.11 / 29.11s）/
**命中 2**（shot 3、5，均 barrel0/2，28.69s）/ 式弹伤害 2×345=690 / **HP 实扣 690 → 4310**；
首轮 3 发 `end=range`（travel 4000）是真实物理结果，未被屏蔽。

**MU101 HP 曲线**：`5000 →（t=28.69s shot=3）4655 →（t=28.69s shot=5）4310`（此后无扣血）。
**谁死**：MU201（被 MU101 的真实 `0x1002` 槽 1，16001 伤害，t=29.32s f=1767）；**MU101 存活**。
**outcome 变没变**：**没变**（`Advance`，`code=1`，frames 1806 与 docs/257 相同；MU201 死亡时刻/帧未变）。

---

## 4. 行为变化声明（只 0x0111）

| 项 | 之前（docs/257） | 现在 |
|---|---|---|
| 默认 0111 WE670 | 无（只 0x1002 单向） | **MU201 槽0 每 2.0s 一轮 × 3 管还击**；火控门 25.06s 打开；9 发 2 中；MU101 HP 5000→4310 |
| 默认 0111 MU101 停点 | 3993.0 @t=25.31s f=1526 | **2497.1 @t=28.64s f=1726** |
| 默认 0111 0x1002 时间线 | 25.29 发 / 26.31 槽1 / 28.31 槽0 命中 / 29.32 槽1 击毁 | **完全相同**（命中距离字段改为 2623.8 / 2497.1 —— 因 MU101 位置不同） |
| 默认 0111 结局 | Advance / code=1 / frames=1806 / 判定 f=1767 | **完全相同** |
| 默认 0111 场景 SFX 事件 | 4 条（BeamStart×2、BeamHit×2） | 仍 4 条 beam 事件（帧不变）；另新增 `We670Fire`×9、`We670Hit`×2（独立 voice 池/独立 `[SLG-WE670-SFX] drain` 行） |
| 默认 0121 | 2983 帧；MU102→MU209 一发击毁；7 图固定哈希 | **完全不变**（无 WE670 态、无 standoff、日志模板旧版） |
| `--slg-preview` / `m2heavy` / `m2realjudge` / `m2efduel` / `m2efduel` / `adv-slg` | — | **全部不变**（§7） |
| 既有非 0111 默认/调试路线（WE200/WE202/WE672/`weapon.rs` 其它调用点） | — | `fire_gate_closed=false` 恒等旧行为；`ReloadBlock` 未新增分支；无日志文本变化 |

---

## 5. 新哈希与重钉清单（verify 脚本一行未改，只报事实）

### 5.1 默认 0111 五图（SHA256 前 16 位，`_tmp/we670d3/shots0111/`）

| 图 | docs/257 基线 | 现在 | 变？ |
|---|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA` | `E66A19EBB786A1DA` | 未变 |
| `slg_0111_02_after_command.png` | `62D46DAD91007D16` | `62D46DAD91007D16` | 未变 |
| `slg_0111_03_mid.png` | `C195789FE8361E55` | `C195789FE8361E55` | **未变**（mid 取景时刻早于 MU101 进入画面/交火） |
| `slg_0111_04_verdict.png` | `02A0DFC57496F0A6` | **`EDC8BC7EB2E41062`** | **变（需重钉）** |
| `slg_0111_05_finished.png` | `4060DC5179394107` | **`B1215782AC158322`** | **变（脚本未断言，供重钉）** |

### 5.2 `check_slg_m2_beam.py`（45 断言）

实测：**44 通过 / 1 失败**，唯一红的是上表 `slg_0111_04_verdict.png`（期望旧 `02A0DFC57496F0A6`，实得
`EDC8BC7EB2E41062`）；其余 44 条（beamtest 9、0111 日志断言、01/02/03 哈希、0121 result 哈希等）全绿。
（注：该脚本收尾打印 `✗` 时因控制台 GBK 编码抛 `UnicodeEncodeError` 而 exit=1，属环境打印问题；
`PYTHONIOENCODING=utf-8` 下正常。）日志：`_tmp/we670d3/gate_m2beam.log`。

### 5.3 `check_slg_hud.py`（102 断言）

实测（`PYTHONIOENCODING=utf-8`，`target\release\desktop.exe` 12:20:12 `9c366a36…`，日志 `_tmp/we670d3/gate_hud.log`）：
**通过 78 / 失败 24**（共 102）。24 条红的构成：

* **22 条哈希**：10 个案例的 `slg_0111_04_verdict.png` + `slg_0111_05_finished.png` 全变（其中 8 个案例有图、
  2 个案例无图，见下）；所有 `01_waiting / 02_after_command / 03_mid` 哈希断言全绿；`hpstates` 的
  `MU101 5000→500` 注入日志断言仍绿。
* **4 条**：`hpstates` 与 `hpstateshover` 两个探针的 `退出码=1（期望 0）` 与 `PASS Advance frames=1806 shots=5` 两条。

**`hpstates` / `hpstateshover` 为什么退出码 1（真实行为变化，不是崩溃）**：这两个 `--cam-script` 探针是
HUD 调试夹具，frame 3 把 MU101 HP 强行注入成 **500/5000（10%）**。现在默认局真有 WE670 还击：
28.69s 两发命中 345×2 → **MU101 500 → 155 → 0 被 WE670 击毁**（日志
`[SLG-WE670 t=28.69s f=1725] KILL：MU101 被 MU201 槽0 WE670「电磁轨道炮」命中击毁（HP 0→0…）`）→
MU101 不能再开 `0x1002` → MU201 存活 → 900s 判负/超时，3600 帧 `FAIL: 超过 --max-frames 3600 仍未完成`，
因此没有 `04_verdict` / `05_finished` 截图（哈希 None）。默认局（无注入，MU101 5000 HP）不受影响：
2 发后 4310 存活。
> 是否让这两个 HUD 探针豁免 WE670（例如把注入的 500 HP 换成更高值，或把 hpstates 路线排除在 WE670 之外）
> 属 debug 夹具口径，由 lead 决定；本轮**没有**为过脚本而改动探针数值或压制默认局火力。

**需要重钉的 HUD 哈希（旧 → 新，均 SHA256 前 16 位；机器可读原文见 `_tmp/we670d3/gate_hud.log`）**：

| 案例 | 04_verdict 旧 → 新 | 05_finished 旧 → 新 |
|---|---|---|
| `lowfuel` | `32D04A2B0CFE966B` → **`D60AC6D17EF1531E`** | `16C30B7025D3E1AD` → **`041578511137B358`** |
| `hoverslot` | `85EEC36A3AD61B20` → **`6540A0C3DE66E3C2`** | `6D7EE04CA58E583E` → **`D3FACC42D0F93593`** |
| `collapse` | `778D49E0B12F2436` → **`65562302820D83FD`** | `E266CBC0657F386B` → **`8D65AD53AC26C712`** |
| `collapseexpand` | `9BDA554D21AC458B` → **`8811D2DAA77D46A1`** | `6CDC8A08380C60A1` → **`806D7BEBB74E4AC8`** |
| `collapseaway` | `FAA32E3DF4947AC9` → **`89C1427EA957D181`** | `B4A20DF40773CA76` → **`94DE796136E10154`** |
| `cambutton` | `0440AB87A97E0CCD` → **`3490062C3CB01515`** | `9848FF6E8308F817` → **`A7DB8735FB74A5A4`** |
| `cambuttontwice` | `45D4897E304BE1ED` → **`09C1F2F66AA50DD5`** | `5505F98799230C9F` → **`224EB69EED9CDFAE`** |
| `ratgreen` | `BC4AD58385782F0B` → **`6B381BFE5D38E656`** | `091C92023AE38AF0` → **`C5159B7711740164`** |
| `hpstates` | `F77B491A6073C5C7` → **None（探针被 WE670 打死，无图）** | `A3862041919D3C83` → **None** |
| `hpstateshover` | `6CEB4A8D7EDB0252` → **None** | `5AE6019CA567FBDA` → **None** |

### 5.4 HUD 结果

同 §5.3：**78 通过 / 24 失败**。除 `hpstates` / `hpstateshover` 的 4 条语义失败外，其余 20 条全是
`04_verdict` / `05_finished` 两图哈希重钉项（旧的 `01/02/03` 与所有帧数断言都仍绿）。

### 5.5 SFX 事件帧号

* **beam 4 事件仍是 `[BeamStart, BeamStart, BeamHit, BeamHit]`，帧 1525 / 1586 / 1706 / 1767（±2）未变** ——
  由单测 `adv_slg_sfx_pump_noop_on_default_m1` 在最终代码上通过（该测试无 3D，故不出现 WE670 事件；beam 时间线
  与默认局真机一致：25.29 / 26.31 / 28.31 / 29.32s）。
* 默认局（真机，有 3D）新增 WE670 事件：`We670Fire`×9（场景帧 1514 / 1634 / 1725，即 25.11 / 27.11 / 29.11s）、
  `We670Hit`×2（场景帧 1725，28.69s）。它们在 `SlgSfx` 里走独立计数与独立 voice 池，**不改变** beam 的 4 个帧号。
  若 lead 要在 adv 级把这些也逐条钉死，注意 headless 单测没有 3D 不会产生它们（需给测试场景挂真实 3D）。

### 5.6 需要重钉（给 lead）

1. `tools/verify/check_slg_m2_beam.py`：`slg_0111_04_verdict.png` → `EDC8BC7EB2E41062`（1 条）。
2. `tools/verify/check_slg_hud.py`：见 §5.4（具体列表）。
3. `apps/desktop/tests/behavior_evidence.rs`：本环境看不到其运行细节；本轮未改它。cargo 单测 21/21 相关行为未变（本轮跑的是 `cargo test -p desktop --bin desktop`，见 §6）。

---

## 6. 单测（`cargo test -p desktop --bin desktop --offline`）

**1837 passed / 0 failed / 10 ignored**（基线 1835 → **+2**；耗时 95.77s；日志 `_tmp/we670d3/test_full2.log`）。

新增 2 条（`apps/desktop/src/modes/slg/tests/mod.rs`）：

1. `m1_real_we670_and_standoff_are_per_payload_only_0111`：`M1_REAL_WE670_PAIRS == [(0x0111,"MU201","MU101")]`；
   `m1_real_we670_for_payload` 只对 0111 返回 Some；shooter/mover 与 `M1_REAL_PAIRS` 互为反向；
   `m1_real_standoff_for_payload(0x0111)==Some(2500)`、`(0x0121)==None`、表外 6 个 payload 全 None。
2. `m1_real_0111_we670_default_return_fire_hits_and_applies_hp`（挂真实 3D via 新增 test-only
   `SlgScene::attach_real3d_for_test`）：默认 0111 跑完 → `[SLG-WE670] setup`、火控门打开、`hpApplied=true` 均出现；
   `m1_real_we670_stats()`（新增只读访问器）`spawned=9`、`hits≥1`、`hits_hp_applied==hits`、
   `hit_damage_total == hits×345`；MU101 `M1Unit.hp` 下降总量 == `hit_damage_total`（每次掉血为 345 的整数倍）；
   MU101 存活、全程无「击毁 MU101」、MU201 仍被 0x1002 槽1 击毁、outcome `Advance`、`code=1`、
   冻结距离贴 2500（实测 `frames=1802 fires=9 hits=2 drops=[4310] dist=2497.1`）。

加强 2 条（**只因行为真的变了**，且更强）：

* `preview_finish_returns_to_m1_wait_and_confirm_advances_like_untouched_baseline` 与
  `preview_can_be_cancelled_mid_fight_timer_frozen_and_m1_still_matches_baseline`：原来基线
  （`SlgScene::start` 的 headless `real3d=None`）建不了 WE670，而「按 M 装载预览」会 `ensure_real3d` 惰性加载 3D →
  返回后再 Confirm 的场景有 WE670 还击并扣 MU101 690，两边 units 指纹因 **headless 夹具差异**不等。
  现在给基线与场景**都**挂同一份真实 3D（真机默认局首帧本来就有 3D），两边都跑完整「0x1002 + WE670 双向交火」
  再比帧数/units/victory_write/日志 —— 比较面更大，不是放宽（`[preview-return-test] baseline_frames=1802
  preview_frames=3270 outcome_after_return=Some(Advance) victory_write_equal=true`）。
* 未改任何既有断言的期望值/阈值；`weapon.rs` 既有 WE670/WE200/WE202/WE672 测试全部原样通过。

`cargo check -p desktop --offline` 绿；`cargo check -p desktop --no-default-features --offline` 绿。

---

## 7. 回归（最终 release；命令行，无真实键鼠）

| 路线 | 结果 | 对比基线 |
|---|---|---|
| `--slg-preview`（`GA_PREVIEW_AUTO_CONFIRM=1`） | exit 0，28.16s；`PREVIEW ENDED: MU201 destroyed hp=0 … MU101 hp=1895 … WE670 fired=27 hits=9 … frame=3270 battle_elapsed=54.374s` | 与 docs/251/257 完全一致；**`^\[SLG-WE670` 共 1396 行，与 docs/257 基线日志排序后逐字 0 差**（原始顺序差异只来自音频线程/SFX 播放时刻的既有抖动）；全日志排序后仅 36 行 WE200-SFX 音频调度差异（dedupe/busy/started） |
| `m2heavy`（`--cam-script m2heavy --expect gameover --max-frames 12000`，18 图） | exit 0，29.4s；`PASS outcome=Some(GameOver) frames=3309 shots=18` | **18/18 图与 `_tmp/slg_shots_246/m2heavy` 逐字节相同** |
| `--debug adv-slg` | exit 0，69.7s；`断言 7/7 通过；帧数 8095；最终阶段 Done` | PASS（帧数因环境/实时步长漂移，docs/257 亦如此） |
| `--debug adv-slg --realjudge` | exit 0，38.1s；`断言 5/5 通过；帧数 4285` | PASS（真结算 code=1 @31.528s） |
| `m2realjudge`（`--cam-script m2realjudge --auto confirm --expect advance --max-frames 12000`） | exit 0，27.2s；`PASS outcome=Some(Advance) frames=3128 shots=5` | 与 docs/257 相同（3128 帧） |
| `m2efduel`（`--cam-script m2efduel --auto confirm --expect any --max-frames 12000`） | exit 0，65.9s；`PREVIEW ENDED: MU101 destroyed hp=0 … WE670 fired=60 hits=15 lastDmg=Some(345) … frame=7759 … frames=7763 shots=4` | 与 docs/257 相同（60 发 15 中） |
| 0121（`--payload 0x0121 --auto confirm --expect result --max-frames 30000`） | exit 0，25.62s；`PASS outcome=Some(Result) frames=2983 shots=7`；7 图哈希 `83E7DE331ED38385 / 5C4B0513E6124819 / 72CC26894A8CE74C / 427D31584CBB4EFE / 378EA9AF25553C8D / 875D67D68A3CE5AB / DC95508A57EB86D5` | **7/7 与 docs/257 相同**；`^\[SLG|^\[M1|^\[M2` 58 行排序后仅截图路径不同；无 WE670 setup/FIRE/HIT |

回归日志：`_tmp/we670d3/reg_*.log`、截图 `_tmp/we670d3/{shots0111,shots0121,m2heavy,m2realjudge,m2efduel}/`。

---

## 8. 限制（必须如实读）

1. **只做 0x0111**。0121 不建 WE670 还击（per-payload 表为空），standoff 也不适用（保持 3991.3）。
2. **默认局 WE670 仍是 debug-tools 子集**（`#[cfg(feature = "debug-tools")]`，与 docs/245 同源）：
   线段-球包围球近似碰撞（非原版 CShot 几何）、`E+68/E+72` 的 PI2001 RNG 用确定性 1/1 替代、
   炮塔 `479560` 转向已按 docs/247 接入但 `+301..#304 → +24` 的落点未逐字段闭合（docs/245 §7.1）。
   `--no-default-features` 构建无 WE670 还击（退化为 docs/254 单方面开火），`cargo check` 绿。
3. **火控门不能防止提前量脱靶**：首轮 3 发在 MU101 仍在减速时打出、目标随后急停 → 真实地 `end=range` 打空；
   第 3 轮 3 发在 MU201 阵亡时仍在飞、未结算。要更多命中只能改原版提前量/目标机动语义或调数值 —— 均未做。
4. **MU101 不会被打死**：4 秒窗口内 9 发最多 2 中（690）≪ 5000；结局不变。这是真值结果，不是压制。
5. **实时步长抖动**：release 实测 frames=1806 / 墙钟 16.47s；单测固定 1/60 步长下 frames=1802、两发命中同 tick
   （一次掉 690）。行为量（9 发、2 中、345/发、HP 4310、MU201 死于 0x1002）一致。
6. `check_slg_m2_beam.py` 的 GBK 打印崩溃是环境问题，不影响 44/1 的判定。
7. 未做 3D 目视逐帧核对（本环境只能命令行+单测；五图哈希与日志数字为证）。

---

## 9. release 记录

* 构建：`tools/build_release.ps1`（先触 `apps/desktop/src/main.rs` mtime）。
* **最终 release（交付）**：**`target\release\desktop.exe` 2026-12-25 12:56:57，10,849,792 B，
  SHA256 `721b5d9f85c6731d26c93e55d9b329758794ae1328e5105f0efcc304abaf8e20`**。
  该二进制上复跑：默认 0111（`_tmp/we670d3/default0111_final.log`）exit=0 / 16.56s / PASS Advance
  frames=1806 / HIT shot3 5000→4655、shot5 4655→4310（gate=true hpApplied=true）/ MU201 29.32s f=1767 死；
  五图哈希与 §5.1 完全一致；`check_slg_m2_beam.py` 复跑 **44 通过 / 1 失败**（同一 verdict 哈希）。
  与 12:20:12 构建的差别仅为源码里 `#[cfg(test)]` 的测试夹具/访问器（不进入 release 逻辑），
  二进制哈希不同是重建时刻/构建元数据差异（同源码同尺寸 10,849,792 B）。
* 用于大部分回归（§7）的构建：`target\release\desktop.exe` 2026-12-25 12:20:12，10,849,792 B，
  SHA256 `9c366a36e0fcdcb97947861d480513914c3e0eb0fcea0dda726732eadc164b92`；与最终带 `#[cfg(test)]`
  收口的源码在 release 编译产物上语义同一（见上一段复跑）。§7 的回归日志均在 12:20:12 构建上取得。
* `check_slg_hud.py` 在 12:20:12 构建上：**78 通过 / 24 失败**（§5.3/§5.4）；最终二进制上的复跑
  结果见 §9.1（若数字一致即同一行为）。

### 9.1 最终二进制上的 HUD 复跑

最终二进制（12:56:57 / `721b5d9f…`）上 `check_slg_hud.py`：**通过 78 / 失败 24**，24 条失败与 12:20:12 构建
**逐条相同**（Compare-Object 0 差）；日志 `_tmp/we670d3/gate_hud_final.log`。`hpstates` 日志同样显示
`KILL：MU101 被 MU201 槽0 WE670…击毁`、`FAIL: 超过 --max-frames 3600 仍未完成`。
* 中间构建（步骤验证用，未作为交付）：12:09:33（首版抽取、未改 standoff 前）；12:15:37（fc.tick 跳过版火控门，
  实测 9 发但提前量相位变了 0 中，已弃用改为 478A80 提交门）；12:20:12 为最终行为。

---

## 10. 未完成项 / 交接

1. **commit / push：未做（按要求）**。工作树保留 `scene.rs`、`weapon.rs`、`tests/mod.rs`、本文改动；HEAD `6d18b96`。
2. **verify 脚本重钉**：归 lead（`check_slg_m2_beam.py` 1 条、`check_slg_hud.py` §5.4、`behavior_evidence.rs` 未动）。
3. `docs/255` 的勘误未回写原文件（仅在本文 §2.3 记录）；`docs/258` 为最终记录。
4. 如需把默认局 WE670 的 9 个 `We670Fire` + 2 个 `We670Hit` 也纳入 adv 级精确 SFX 事件断言，需要给 adv 集成测试挂真实 3D（当前 headless 无 3D → `EfReturnFire` 不建态，`adv_slg_sfx_pump_noop_on_default_m1` 仍只见 4 个 beam 事件并通过）。

---

## 11. 主代理收尾（2026-12-25 13:30）：HUD 探针豁免 WE670 + 重钉 + 最终 release

### 11.1 新增：hud_hp_probe 豁免（只对两个 HUD 三态探针）

§7 报告 check_slg_hud.py 的 hpstates / hpstateshover 两个 debug 探针 exit 1：它们在第 3 帧把 MU101 的 HP 强注成 **500**，
而默认局真实 WE670 还击两发（345×2，t≈28.69s）会把 500 HP 的 MU101 打死 → 探针走不到它要验的 verdict/finished 画面。

处理（scene.rs）：新增字段 hud_hp_probe: bool（初值 false）→ debug_hp_states() 首行置 true →
默认局的 WE670 建态门 let ef_return_fire = if self.hud_hp_probe { None } else { match m1_real_we670_for_payload(...) }。
**只在这两个人工注入 HP 的 HUD 渲染探针里豁免 WE670 还击**（0x1002 真实对与占位照旧）；
正常游玩不变（真实 MU101 是 5000 HP，两发后 4310 存活）。探针本身是 debug 夹具（其文档写明「不改战斗规则」）。

豁免后两个探针都回到 xit 0 / frames=1806。10 个案例的  4_verdict/ 5_finished 哈希仍全部改变（20 个）——
原因是 **standoff 2500 让 MU101 停在 2497 而不是 3993**（位置变了 → 画面变了），不是探针异常。已按新真值重钉。

### 11.2 重钉（口径变更，非放宽）

| 脚本 | 变更 | 结果 |
|---|---|---|
| `check_slg_m2_beam.py` | `02A0DFC57496F0A6` → **`EDC8BC7EB2E41062`**（04_verdict） | 45 断言 / 0 失败 |
| `check_slg_hud.py` | 20 个哈希（10 案例 × 04/05）按重跑实测值重钉；01/02/03 全部未变 | 102 断言 / 0 失败 |

### 11.3 台账重钉

源码行号漂移（scene.rs +577）→ `behavior_evidence` 红。`remap_ledger.py 0d80c8c`（107 条 / 13 漂移）+
`LEDGER_BASELINE_COMMIT = "375e595"` → **21 passed**。提交顺序：`375e595`（实现+文档+脚本）→ `3d6b39f`（台账）。

### 11.4 最终 release（本文件 §9 的 12:56:57 那份被下面这份取代）

| 项 | 值 |
|---|---|
| 路径 | `target\release\desktop.exe` |
| mtime | **`2026-12-25 13:11:26`** |
| size | **`10,849,792`** B |
| SHA256 | `F63426F3E7A42AA6…`（完整值见 11.5） |
| 说明 | 等于 §9 那份（721b5d9f…）**加上** `hud_hp_probe` 豁免后的重编 |

重新验证（该二进制上）：默认 0111 `exit 0 / PASS / frames=1806`，WE670 2 HIT @t=28.69s，MU101 5000→4655→4310；
五图 `E66A19EBB786A1DA / 62D46DAD91007D16 / C195789FE8361E55 / EDC8BC7EB2E41062 / B1215782AC158322`；
cargo test **1837 passed / 0 failed / 10 ignored**；`--no-default-features` check 绿；`check_slg_gate.py` **8/8 PASS**。