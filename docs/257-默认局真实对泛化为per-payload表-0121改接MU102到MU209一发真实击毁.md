# 257 · 默认局真实对泛化为 per-payload 表：0121 改接 MU102→MU209，一发真实 0x1002 击毁

> **状态：已落地、已真机取证、未 commit / 未 push。**
> HEAD=`9e354d98f01ec766fa8a78aa7f3daab524d483ad`（未动）；工作树 = 3 个源文件 + 本文件。
> 最终 release：`target\release\desktop.exe`，**2026-12-25 11:05:02**，**10,838,016 B**，
> SHA256 **`C64CAE602BC4F3C3F220915E9D31974C8106A0FE31F0073DF95069A564C1DBC2`**。
> 前序：`docs/254`（0111 路线 A′：`slg-real` 窄 feature / `m1_real_*` / 坐标桥 / 占位让位 / 钉 `target_mu` / 五图基线 / 4 条 SFX 帧号）、
> `docs/256`（0121 用 MU101 当 owner 的失败尝试，已撤回；其 §5.1「owner 换成真正的 UN1002=MU102」本轮兑现）、
> `docs/255`（WE670，**本轮未碰**）。
> 产物：`_tmp/perpayload/`（`final_0111.log`、`final_0121.log`、`r0121_run1.log`、`shots0111/`、`shots0121_final/`、
> `reg_*.log`、`m2heavy/`、`test_final.log`、`gate_*.log`）。

---

## 1. 结论（先看这条）

- 删除了写死的全局常量 `M1_REAL_OWNER="MU101"` / `M1_REAL_TARGET="MU201"`（改前 `Select-String` 计数：owner 10 处、target 7 处，共 17 处，全在 `scene.rs`；其它文件 0 处），
  改为 **per-payload 表** `M1_REAL_PAIRS`：
  - `0x0111` → `("MU101", "MU201")`（与 docs/254 相同）
  - `0x0121` → `("MU102", "MU209")`
- 0121 首次接入真实对：**MU102（UN1002 功夫战机）** 用真实移动子集飞到 **MU209（UN2110 斯帕德级驱逐舰，HP 10000）** 射程内，
  MU102 的未门控真实 0x1002 **槽 0 第一发命中即击毁 MU209**（HP 10000→0，伤害 10000；raw 13999.99976）。
- 0121 实测：**exit=0 / PASS `outcome=Some(Result)` / `phase=Done` / `frames=2983` / `shots=7`（截图张数）/ 墙钟 26.54 s / ≈112.4 fps**。
- **0111 逐字节不变**：五图哈希全同、默认 0111 的 13 条 `[SLG]` 日志行与 HEAD 干净基线逐字相同、`adv_slg_sfx_pump_noop_on_default_m1` 的 4 条事件帧 1525/1586/1706/1767 断言通过。
- **没有调任何数值、没有压制任何一方火力、没有放宽任何断言、没有改 verify 脚本的任何一行（含 max-frames）。**
- 门禁：`check_slg_m2_beam.py` **45/0**、`check_slg_hud.py` **102/0**、`check_slg_gate.py` **8/8 PASS**（含 `behavior_evidence` 21/21）——**本轮 0 条红**（台账行号未红，如实记录）。

---

## 2. 设计：per-payload 表（唯一真源）

### 2.1 表与查表函数（`apps/desktop/src/modes/slg/scene.rs`）

```rust
/// docs/257：默认可玩流程真实对的 per-payload 表（唯一真源）。
/// payload → (owner_mu, target_mu)
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_PAIRS: &[(u16, &str, &str)] = &[
    (0x0111, "MU101", "MU201"),
    (0x0121, "MU102", "MU209"),
];

#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_ids_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}
```

`SlgScene` 上的两个方法：

```rust
#[cfg(feature = "slg-real")]
fn m1_real_payload(&self) -> bool {
    debug_assert_eq!(
        matches!(self.payload, 0x0111 | 0x0121),
        self.m1_real_pair().is_some(),
        "白名单与 M1_REAL_PAIRS 表必须同口径"
    );
    matches!(self.payload, 0x0111 | 0x0121)
}

/// 本关真实对 (owner_id, target_id) —— per-payload 表查表；表外 → None。
#[cfg(feature = "slg-real")]
fn m1_real_pair(&self) -> Option<(&'static str, &'static str)> {
    m1_real_ids_for_payload(self.payload)
}
```

- 为什么必须 per-payload：0121 的 `MU101` 是 **UN1001 幸运星**（不是 0x1002 类），`step_beam_unit` 第一道 `is_beam_class_1002` 门直接 `return false`；
  0121 里真正的 UN1002 是 `MU102`。同一个 `MU101` 槽位在两关装的舰种不同（docs/256 §1/§3）。
- 原索引版 `fn m1_real_pair(&self) -> Option<(usize, usize)>` 更名 **`m1_real_active_pair`**（语义不变：已建立接近态的 `(owner_idx, target_idx)`），
  2 处调用点跟着改名：`step_units` 里 `let m1_pair = self.m1_real_active_pair();`、`placeholder_pair()` 的 `return self.m1_real_active_pair();`。
- 旧常量名残留：全代码只剩 1 处**注释**（`scene.rs` `m1_real_pair` 的 doc：「docs/254 的全局常量 `M1_REAL_OWNER`/`M1_REAL_TARGET` 已删除」），无任何代码引用。

### 2.2 所有原硬编码点逐一换成查表

| # | 位置（改后行号） | 原来 | 现在 |
|---|---|---|---|
| 1 | 常量定义（~L369） | `M1_REAL_OWNER="MU101"` / `M1_REAL_TARGET="MU201"` | `M1_REAL_PAIRS` 表 + `m1_real_ids_for_payload()` |
| 2 | `read_m1_real_au_rows` 签名与查表（~L428） | 只用常量找 `aw_units`/`ef_units` 的 `display_name` | 增加 `owner_id` / `target_id` 参数，按表里的 id 找 |
| 3 | 构造期 au 读取门（~L2057） | `if payload == 0x0111` 才读 | `if matches!(payload, 0x0111 \| 0x0121)` → `m1_real_ids_for_payload(payload).and_then(\|(o,t)\| read_m1_real_au_rows(&mut read,&stage,o,t))` |
| 4 | `m1_real_payload()` | `self.payload == 0x0111` | `matches!(self.payload, 0x0111 \| 0x0121)` + `debug_assert` 与表同口径 |
| 5 | `m1_real_route()` 找 owner | `u.mu_id == M1_REAL_OWNER` | `let Some((owner_id,_)) = self.m1_real_pair()` → `u.mu_id == owner_id` |
| 6 | `m1_real_approach_init()` 找 owner / target | `M1_REAL_OWNER` / `M1_REAL_TARGET` | `owner_id` / `target_id`（per-payload） |
| 7 | 坐标桥里钉 `target_mu`（~L2613） | `Some(M1_REAL_TARGET.to_owned())` | `Some(target_id.to_owned())` |
| 8 | setup 日志文案（~L2634） | `owner = M1_REAL_OWNER, tgt = M1_REAL_TARGET`，写死「其余 17」 | `owner = owner_id, tgt = target_id, rest = self.units.len().saturating_sub(2)` |
| 9 | `m1_real_approach_step()` 阵亡日志（owner/target） | `M1_REAL_OWNER` / `M1_REAL_TARGET` | `owner_id` / `target_id` = `self.units[st.owner_idx].mu_id.clone()` / `self.units[st.target_idx].mu_id.clone()` |
| 10 | 同函数 3D 读取（停进日志的「3D 实例 P=」） | `debug_unit_world_rows(M1_REAL_OWNER)` | `debug_unit_world_rows(&owner_id)` |
| 11 | 同函数 3D 写回 | `debug_set_unit_world(M1_REAL_OWNER, ..)` | `debug_set_unit_world(&owner_id, ..)` |
| 12 | `issue_all_attack()` 的 `target_mu` 钉死（~L9318） | `if self.m1_real_payload()` + 常量找 owner/target | `if let Some((owner_id,target_id)) = self.m1_real_pair()` 按表 id 找 owner/target 并钉目标 |

未改动的机制（全部照 docs/254）：`slg-real` 窄 feature、`step_beam_unit` 的未门控切片、`in_beam_range` 距离门 (1000,4000)、
占位让位（`m1_pair = m1_real_active_pair()`，`avoid = rj_pair.or(m1_pair)`，`nearest_living_enemy` 走 `placeholder_pair()`）、
接近子集（`489E50`/`47DBB0`/`47EAA0`，`s_max=650`、`accel=200`）、`debug_m2approach`/`debug_beam_only`/`debug_m2battle`/`debug_hold_kill_finish` 让路条件。
`M1_REAL_PAIRS` 与 `m1_real_ids_for_payload` 仅为让 `modes::slg::tests` 能对表做负向断言而 `pub(crate)`。

### 2.3 为什么 0121 这次能成（与 docs/256 的差别）

| 项 | docs/256 的实验（已撤回） | docs/257（本轮） |
|---|---|---|
| 0121 owner | `MU101`（UN1001 幸运星）→ 被 `is_beam_class_1002` 拒绝，零输出 | `MU102`（UN1002 功夫战机）→ 通过舰种门 |
| 0121 target | `MU201`（UN2105，HP40000）——MU101 打不到 | `MU209`（UN2110，HP10000）——MU102 的原始指令目标本来就是它 |
| 初始距离 | 36868.7 | **31289.775** |
| 伤害 | 未开火 | 槽0 raw 13999.99976 → **一发 HP 10000→0** |
| 结果 | 20000 帧未结束，撤回 | frames=2983 → Result，code=1 |

---

## 3. 第 0 步可行性数字（临时只读 probe：真数据、不改生产代码）

probe 做法：在 `modes::slg::tests` 临时加一条只读测试，`SlgScene::start(&assets, 0x0121)` 打印 21 个单位全部字段，
并用既有的 au 读取路径 `SlgReal3d::load_default(0x0121).debug_unit_world_rows(unit_id)`（与 `read_m1_real_au_rows` 同源：STAGE #87 的 `au01_2_1.x` 按 `display_name` 命中 21/21）取坐标；测完已删除该临时测试。

### 3.1 0121 的舰种/数值（真表）

| 单位 | UN / 名 | spawn | 机师 | HP | fuel | SP→sp_ratio | attack | defense | armor | 说明 |
|---|---|---|---|---|---|---|---|---|---|---|
| **MU102**（owner） | UN1002 功夫战机 | GA002 | PI1002 | 5000 | 10000 | 100 → **1.0** | **0.35**（base 0.70，growth_g=1） | **0.10**（base 0.20） | **100** | 0x1002 类；本轮真实对执行者 |
| **MU209**（target） | UN2110 斯帕德级驱逐舰 | ENEMY09 | PI2000 | **10000** | 10000 | 0 → **0.0** | 0.70 | **0.00** | **0** | 本轮真实对目标；M1 占位 `shots_to_kill=30` |
| MU101（对照组） | UN1001 幸运星 | GA001 | PI1001 | 7000 | 10000 | 100 → 1.0 | 0.25（base 0.50） | 0.20 | 100 | **不是 0x1002 类**，0121 上不能当 owner |

其它 0121 单位（probe 原始数据见 `_tmp/perpayload/` 之外无保留；关键量）：MU201=UN2105 扎夫级战列舰 HP40000，MU202/203/207/210=UN2107 HP30000，
MU204/205/206/208/211/212=UN2110 HP10000，9 AW = MU100..MU105 + MU106/107/108。

### 3.2 初始 au 坐标与距离（`au01_2_1.x` 世界矩阵平移）

| 单位 | au 坐标 | 来源 |
|---|---|---|
| MU102 | **(-10900, 1400, -17500)** | `debug_unit_world_rows("MU102")`（spawn `GA002`） |
| MU209 | **(18600, 600, -7100)** | `debug_unit_world_rows("MU209")`（spawn `ENEMY09`） |

- 差向量 `(29500, -800, 10400)` → **初始欧氏距离 31289.775**。
- 对照：旧 `#105` 兜底矩阵里两舰 `pos` 的距离是 20325.354（与真实对无关；坐标桥把两者一次性同步到 au 真值后才算距离门）。
- 时间估算（真实 `s_max=650`、`accel=200`，与 docs/254 同一条 `489E50/47DBB0/47EAA0` 子集）：飞到 `d<4000` 需飞约 27290 →
  `3.25 s` 加速段（约 1056）+ 余下约 40.4 s ≈ **43.6 s 战时钟**；0121 实测进距离门 `t=43.71s`（吻合）。
  再 + 3 s 槽0飞行 → 槽0 命中；MU209 一发即死，判定同帧；+0.6 s 收尾 → 总计约 50 s ≈ 3000 帧，**远小于 10 分钟**，且落在默认 `--max-frames 3600` 内。

### 3.3 有没有舰种/class 门

- `step_beam_unit`（`scene.rs`）：**只对攻击者**有 `if !forced && !is_beam_class_1002(&self.units[i].un_type) { return false; }`（`is_beam_class_1002` 只认 `UN1002`）。
  `forced` 仅 `debug-tools` 的 `debug_m2battle` 演示；默认局恒 `false`。MU102=UN1002 → 通过。
- 目标侧：`step_beam_unit` **没有任何按 target `un_type`/class 的分支**；只要求 `self.units[target_idx].combat` 为 `Some`（机师表 PI2000 存在 → MU209 有 `CombatStats`）。
- `in_beam_range`（`rules.rs`）：`d > params.min_range && d < params.max_range`，只判距离（真值 1000 < d < 4000）。
- 命中/伤害/击毁（`beam_damage_raw` / `apply_beam_damage`）：同样没有舰种门。
- **结论：0x1002 可以打 UN2110；阻断 docs/256 的只是「owner 选错」的 `is_beam_class_1002` 攻击者门，不是目标门。**

### 3.4 伤害 → 能否打死、要几发

`raw = (att.sp_ratio + 1) × base × att.attack − (tgt.sp_ratio + 1) × tgt.defense × tgt.armor`（double，命中时 `(i64)raw` 向零截断）：

- 槽 0（base `20000`，SPAPARAM #250）：`(1.0+1)×20000×0.35 − (0+1)×0.0×0 = 13999.99976` → 截断 **13999**
- 槽 1（base `50000`，#251）：`(1.0+1)×50000×0.35 − 0 = 34999.99940` → 截断 34999
- `apply_beam_damage(hp=10000, raw=13999.99976)` → **`(new_hp=0, dealt=10000, killed=true)`**
- **MU209 HP 10000 被槽 0 第一发直接击杀；不需要槽 1；不需要二发。** MU209 的 defense=0、armor=0、sp_ratio=0（SP=0），目标项恒 0。
- 上述 `attack=0.35` 是默认局无存档成长（a5=0,a6=0，`merge_pilot_coeff(0.70,0,0)=0.35`）的值，CLI 实测日志逐字为 0.35。

**第 0 步判定：可行**（距离 ~31290 不是 >10 分钟量级；MU102 一发击杀；目标无舰种门）→ 继续第 1 步。

---

## 4. 0121 真机实测（最终 release）

命令：

```powershell
$env:GA_SAVE_DIR="D:\ga"
$env:GA_SHOT_DIR="D:\ga_remake\_tmp\perpayload\shots0121_final"
target\release\desktop.exe --debug slg --payload 0x0121 --auto confirm --expect result --max-frames 30000
```

日志：`_tmp/perpayload/final_0121.log`（第一次构建 `_tmp/perpayload/r0121_run1.log`，行为一致）。

| 项 | 实测 |
|---|---|
| exit / 结果 | **exit=0** / `PASS outcome=Some(Result) phase=Done frames=2983 shots=7`（`shots` = 截图张数） |
| 最终 code / outcome / phase | **code=1（全歼敌军舰队，#200 敌方存活数==0）/ `Result` / `Done`** |
| 总帧 / 墙钟 / fps | **2983 帧 / 26.54 s / ≈112.4 fps**（2983/26.54；首测 26.72 s ≈111.6 fps） |
| 初始距离 | **31289.8**（au：MU102=(-10900,1400,-17500) / MU209=(18600,600,-7100)） |
| 进距离门 | **`[SLG-REAL t=43.71s f=2630]`**：`d=3991.3`，规则层 `P=(14827.0,702.3,-8397.6)`，3D 实例 `P` 同值（两者同步）→ 冻结位姿 |
| 槽 0 发射 | **`t=43.69s`**（f≈2629）：距离 3991.3∈(1000,4000)，基数 20000，SP 100→0，倍率 1.00，燃料→8795，预测 `raw=13999.99976→13999` |
| 槽 1 请求 | **`t=44.71s`**：开火持续 1.017s > 1.000s，再扣燃料 8795→7995；槽1 触发（`+1856=1`） |
| 槽 0 命中/伤害 | **`t=46.71s`**：`MU102 光束槽0命中 MU209「斯帕德级驱逐舰」：HP 10000→0，伤害 10000（raw=13999.99976 = (1.00+1)×20000×0.35 − (0+1)×0.00×0）`，距离 3991.3，飞行 3.017s≥3.000s，当前燃料 7995，SP 0 |
| MU209 死亡 | **`t=46.71s` 与槽 0 命中同帧**：`MU102 光束槽0击毁 MU209「斯帕德级驱逐舰」`（alive=false）；槽 1 尚在飞行、未命中（目标已死） |
| 判定 | **`code=1 @t=46.71s frame=2810`** → 0.6 s 收尾 → `收尾完成 → Result（code=1）`；sandbox `frame=2848 SlgScene outcome=Result`，随后进 `SlgResultScene`（count=7 score_total=625 kill_total=5） |
| 占位 | MU209 全程无占位伤害/占位击毁；MU102 全程存活且是唯一 `beam_shots>0` 的单位（new 单测钉死）；其余 19 单位按原 M1 占位 |

### 4.1 0121 的 SFX 事件（AdvScene 口径，新单测实测）

`adv_slg_sfx_real_pair_on_0121_mu102_to_mu209_exact_events`（tick 计数从 Confirm 后第 1 帧起）：

| # | 事件 | 帧 `n` | `battle_elapsed` | 对应 |
|---|---|---|---|---|
| 1 | `BeamStart` | **2629** | 43.691 s | 槽 0 发射（sub_451E30） |
| 2 | `BeamStart` | **2690** | 44.708 s | 槽 1 请求（sub_4520C0 → 457890） |
| 3 | `BeamHit` | **2810** | 46.708 s | 槽 0 命中即击毁（sub_457CA0） |

- 顺序 `[BeamStart, BeamStart, BeamHit]`，**3 个**（不是 4 个）：MU209 被槽 0 一发打死，槽 1 不会命中，因此没有第 4 个 `BeamHit`。
- `SlgSfx` 懒建帧 = 2629（首个事件当帧，且 >60×20）；等待态（Confirm 前）零事件、未构造；每帧队列 tick 后为空；出栈后 `slg_sfx=None`。
- CLI 日志同证：`[SLG-SFX] drain: BeamStart×1 …` ×2 + `BeamHit×1` ×1（`se20 missing seb_0712.wav → silent` 为既有无设备降级，不影响计数）。

### 4.2 0121 截图哈希（SHA256 前 16 位；供 lead 重钉）

| 图 | 旧（HEAD 纯占位，docs/256 §6.2） | 本轮（0121 真实对） |
|---|---|---|
| `slg_0121_01_waiting.png` | `83E7DE331ED38385` | **`83E7DE331ED38385`（未变）** |
| `slg_0121_02_after_command.png` | `5C4B0513E6124819` | **`5C4B0513E6124819`（未变）** |
| `slg_0121_03_mid.png` | `72CC26894A8CE74C` | **`72CC26894A8CE74C`（未变）** |
| `slg_0121_04_verdict.png` | `9ADDF4A7A172E72B` | **`427D31584CBB4EFE`（变）** |
| `slg_0121_result_01_resting.png` | `378EA9AF25553C8D` | **`378EA9AF25553C8D`（未变）** |
| `slg_0121_result_02_fading.png` | `875D67D68A3CE5AB` | **`875D67D68A3CE5AB`（未变）** |
| `slg_0121_result_03_done.png` | `DC95508A57EB86D5` | **`DC95508A57EB86D5`（未变）** |

> 只有 `04_verdict` 变（因为判定从占位 4.01 s 拖到真实 46.71 s，画面/时钟不同）；等待/命令后/结果三屏哈希仍同。
> `check_slg_m2_beam.py` 的 0121 哈希断言是 `result_01_resting=378EA9AF25553C8D` → **仍绿**。

---

## 5. 0111 零变化证据

命令：`target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 3600`，
`GA_SHOT_DIR=_tmp/perpayload/shots0111`，日志 `_tmp/perpayload/final_0111.log`。
结果：**exit=0 / `PASS outcome=Some(Advance) phase=Done frames=1806 shots=5` / 墙钟 16.5 s（≈109.5 fps）**；
判定 `code=1 @t=29.32s frame=1767`；进距离门 `t=25.31s f=1526 d=3993.0`。

| 证据 | 实测 |
|---|---|
| 五图哈希（SHA256 前 16） | `slg_0111_01_waiting.png E66A19EBB786A1DA` / `02_after_command 62D46DAD91007D16` / `03_mid C195789FE8361E55` / `04_verdict 02A0DFC57496F0A6` / `05_finished 4060DC5179394107` —— **全部与 docs/254 §5.1 逐字节相同** |
| 4 条 SFX 事件帧 | `adv_slg_sfx_pump_noop_on_default_m1` 在最终工作树 **通过**：序列 `[BeamStart, BeamStart, BeamHit, BeamHit]`，帧 **1525 / 1586 / 1706 / 1767**（±2），`battle_elapsed` 25.31 / 26.32 / 28.31 / 29.32 s（±0.05），懒建=1525 —— **与 docs/254 钉的值相同** |
| 日志文案 | setup 行：`…MU101→MU201（当前**唯一**接通的一对；其余 17 个单位仍是 M1 占位）…`，长度 357，与 HEAD 干净基线 `_tmp/impl-0121/clean/0111.log` 的同名行**逐字相等**（`-eq` = True） |
| 全部 `[SLG]`/`[M1` 日志行 | 新日志与 HEAD 干净基线日志各 **13 行**，`Compare-Object` **无差异（byte-identical）**（含槽0/槽1 发射/命中/伤害、判定帧、收尾） |
| verify 脚本 | `check_slg_m2_beam.py` **45/0**、`check_slg_hud.py` **102/0**（scripts 一行未改） |

> `adv_slg_sfx_pump_noop_on_default_m1` 的 0111 断言（1525/1586/1706/1767）没有改动一个字；测试通过即证明 per-payload 重构没有改坏 0111。

---

## 6. 预算变化清单（`--max-frames` / 循环上限）

**本轮没有修改任何 `--max-frames`、任何测试循环上限或任何 verify 脚本。** 逐条核对如下：

| 位置 | 预算（改前=改后） | 0121 真实对实测需求 | 是否需要提高 |
|---|---|---|---|
| `tools/verify/check_slg_m2_beam.py` §3 0121 `--expect result` | 未传 `--max-frames` → 默认 **3600**（60 s） | **2983 帧**（判定帧 2810 + 0.6 s 收尾 + Result 画面；战斗 46.71 s） | **否**：2983 < 3600，脚本 45/0 通过；未改脚本 |
| `tools/verify/check_slg_m2_beam.py` §1 beamtest | `--max-frames 320`（0111 专属夹具，m1_real 让路） | 0111 未变（320 帧内完成） | 否 |
| `tools/verify/check_slg_hud.py` | 未传 max-frames（默认 3600），**只跑 0x0111** | 0111 1806 帧不变 | 否 |
| `tools/verify/check_slg_gate.py` | 不直接传 max-frames；调用上面两脚本 + cargo 测试 | 同上 | 否 |
| cargo `mp01_2_1_victory_yields_result_outcome` | 循环上限 `900*60+600` 帧 | 按需运行至 outcome；未改动断言即通过 | 否 |
| cargo 新测 `m1_real_0121_default_route_mu102_real_beam_kills_mu209` | 循环上限 4000 帧；断言 `frames < 3600`（“默认预算内”） | 到 outcome **2845 帧**（f=2810 击毁 + 0.6 s 收尾） | 否（新增的断言是「预算够」的护栏，不是放宽） |
| cargo `adv_slg_sfx_real_pair_on_0121_mu102_to_mu209_exact_events` | 循环上限 `60*120=7200` 帧 | 到出栈 **2845 帧** | 否（新测） |

- 口径变化（不是放宽，是事实）：**0121 战斗从占位时代约 4.01 s（code=1 @frame 248；整局 421 帧 / 4.35 s 墙钟）变为真实对 46.71 s（code=1 @frame 2810；整局 2983 帧 / 26.54 s 墙钟）** —— 变长是因为 MU102 要真实飞 ~43.7 s 到 MU209 射程内；这是真实移动子集的速度上限决定，不是放宽预算。
- 0111 仍是 29.32 s / 1806 帧（未变）。

---

## 7. 文案 bug 修复（docs/256 §4）

`scene.rs` 的 `m1_real_approach_init()` setup 日志第一行原先写死「其余 **17** 个单位仍是 M1 占位」。
现在 `format!` 用命名参数 `rest = self.units.len().saturating_sub(2)`：

```
…（当前**唯一**接通的一对；其余 {rest} 个单位仍是 M1 占位）。…
```

- **0111**：`19 - 2 = 17` → 实测日志仍为「其余 **17** 个单位仍是 M1 占位」，与基线整行逐字相等（§5）。
- **0121**：`21 - 2 = 19` → 实测日志为「其余 **19** 个单位仍是 M1 占位」（`final_0121.log` 第 4 行附近）。
- 其余「17」出现处（`scene.rs` 里 0111 专属的注释与 debug 路线文案，位置见 docs/256 §4 清单）不是默认局运行期日志；本轮只改了这块运行期日志，未动它们。

---

## 8. 回归（最终 release，命令行 / 无真实键鼠自动化）

| 命令 | 结果（实测） |
|---|---|
| `--debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 3600` | **exit 0**；`PASS outcome=Some(Advance) phase=Done frames=1806 shots=5`；五图哈希全同（§5） |
| `--debug slg --payload 0x0121 --auto confirm --expect result --max-frames 30000` | **exit 0**；`PASS outcome=Some(Result) phase=Done frames=2983 shots=7`；26.54 s，≈112.4 fps（§4） |
| `--slg-preview`（`GA_PREVIEW_AUTO_CONFIRM=1`） | **exit 0**（28.39 s）；`PREVIEW ENDED: MU201 destroyed hp=0 alive=false \| MU101 hp=1895 alive=true \| MU103 hp=30000 alive=true \| WE670 fired=27 hits=9 \| last_code=None outcome=None finished=false \| frame=3270 battle_elapsed=54.374s`；`frames=3273 shots=0 → exit 0` —— 与 docs/254 逐项一致 |
| `--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000` | **exit 0**；`PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18`；**18/18 与 `_tmp\slg_shots_246\m2heavy\` 基线逐张同 SHA256 前 16 位**（0 diff） |
| `--debug adv-slg`（默认） | **exit 0**；`断言 7/7 通过；帧数 8122`（docs/254 记 7959；见 §11 说明），`PASS`；M1 段 setup 行仍是「MU101→MU201…其余 17 个单位」 |
| `--debug adv-slg --realjudge` | **exit 0**；`断言 5/5 通过；帧数 4368`（docs/254 记 4260；该路线 `debug_m2approach` 令 m1_real 让路，帧数漂移与本次改动无关）；`PASS` |
| `--debug slg --cam-script m2realjudge --auto confirm --expect advance --max-frames 12000` | **exit 0**；`PASS outcome=Some(Advance) phase=Done frames=3128 shots=5`；`code=1 @t=51.36s frame=3089` —— 与 docs/254 逐项一致 |
| `--debug slg --cam-script m2efduel --auto confirm --expect any --max-frames 12000` | **exit 0**（66.05 s）；`PREVIEW ENDED: MU101 destroyed hp=0 alive=false（by MU201 槽0 WE670）\| MU201 hp=30000 \| MU103 hp=30000 \| WE670 fired=60 hits=15 lastDmg=Some(345) \| last_code=None outcome=None finished=false \| frames=7763 shots=4 → exit 0`（冻结语义不变） |
| `cargo test -p desktop --bin desktop --offline` | **1835 passed / 0 failed / 10 ignored**（基线 1832/10；净 +3：替换 1 条 + 新增 3 条，见 §10） |
| `cargo check -p desktop --offline` | 通过（Finished dev，55 warnings，与基线同量） |
| `cargo check -p desktop --no-default-features --offline` | 通过（Finished dev 2.20 s，9 warnings，无 error） |

---

## 9. 门禁 / verify 脚本（一行未改；只报事实）

| 脚本 | 结果 | 红条目 / 新值 |
|---|---|---|
| `tools/verify/check_slg_m2_beam.py` | **通过断言 45，失败 0**，exit 0 | **无红**。0121 仍断言 `378EA9AF25553C8D`（`result_01_resting` 未变）；0111 四哈希/docs254 值未变；新哈希 `04_verdict 427D31584CBB4EFE` 脚本未断言（见 §4.2，供 lead 决定是否补钉） |
| `tools/verify/check_slg_hud.py` | **通过断言 102，失败 0**，exit 0（162.4 s） | **无红**：0111 路径逐字节不变，所有哈希/帧数旧值照旧成立 |
| `tools/verify/check_slg_gate.py` | **8/8 PASS**，exit 0（274.7 s） | **无红**：`slg_m2_beam_selftest` PASS、`slg_hud_selftest` PASS、`behavior_evidence` **21 passed / 0 failed**、`input_audit` PASS、`hud_fade_unit` PASS、`hud_unit` PASS、`rat_clock_unit` PASS、`third_direction` PASS |

> 与任务书的预期差异（如实）：任务书说「若改了源码行号，台账 `behavior_evidence` 会红」——本轮实测**没有红**（`ledger_matches_head` / `ledger_baseline_commit_has_a_ledger` / 21 条全过），所以无需 lead 重钉台账；verify 脚本也无需重钉（0 红）。
> 凡是脚本输出被本文件引用的，原始输出在 `_tmp/slg_gate/<stage>.log` 与 `_tmp/perpayload/gate_*.log`。

---

## 10. cargo 单测改动（只动测试；口径变更写明）

### 10.1 新增 3 条（`apps/desktop/src/modes/slg/tests/mod.rs` 末尾）

| 测试 | 钉什么 |
|---|---|
| `m1_real_pairs_table_is_per_payload_and_excludes_unknown` | 表的**唯一真源**：`M1_REAL_PAIRS == [(0x0111,"MU101","MU201"),(0x0121,"MU102","MU209")]`；查表 0111/0121 返回对应 id；**负向**：`0x0000/0x0110/0x0112/0x0120/0x0122/0x0211/0xFFFF → None`（「非白名单 → 无真实对」性质的新落点，见 §10.2） |
| `m1_real_0121_mu102_to_mu209_initial_distance_and_slot0_kill` | 0121 的 MU101=UN1001 幸运星、MU102=UN1002 功夫战机、MU209=UN2110 HP10000；`is_beam_class_1002` 对 MU102 真 / MU101 假；`SlgReal3d::load_default(0x0121)` 的 au 行 `(-10900,1400,-17500)` / `(18600,600,-7100)`；**距离 31289.775**；MU102 combat `(sp_ratio 1.0, attack 0.35, defense 0.1, armor 100)`、MU209 `(0,0,0)`；槽0 raw≈13999.99976；`apply_beam_damage(10000, raw) == (0, 10000, true)` |
| `m1_real_0121_default_route_mu102_real_beam_kills_mu209` | 0121 `issue_all_attack` 后 MU102.target_mu=**MU209**；跑到 outcome：`code=1 / Result`、`frames < 3600`（实测 2845）、MU209 只掉血一次 `(10000→0)` 且掉血帧日志含 `MU102 光束槽0命中 MU209`、**无占位击毁 MU209**；接近态 `(owner_idx,target_idx)` 指向 MU102/MU209 且 `stopped=true`；MU102 存活；全队仅 MU102 `beam_shots=1`；其它单位 0 |

### 10.2 替换 1 条（`apps/desktop/src/modes/adv/mod.rs`）

- 删除 `adv_slg_sfx_no_events_on_non_whitelisted_payload_0121`（前提「0121 不在白名单」已被本任务作废）。
- 新增 `adv_slg_sfx_real_pair_on_0121_mu102_to_mu209_exact_events` —— **口径变更**（0121 从白名单外→白名单内），改为**更强**的正向断言：
  - 事件逐条精确 `[BeamStart, BeamStart, BeamHit]`；帧 2629/2690/2810（±2），`battle_elapsed` 43.69/44.71/46.71 s（±0.05）；懒建帧 == 首个事件帧 = 2629，且 > 60×20；等待态不构造；
  - 每帧 tick 后队列为空；出栈后 `slg_sfx=None`；`slg_result.is_some()`（#26=ON → Result）；`slg_gc.len()==1`；
  - 「非白名单 → 零事件」性质不丢：由 §10.1 的表级负向断言承担（未知 payload → `None`）；**没有**构造真实场景跑一个非白名单 payload（`SlgScene::start` 只接受 `M1_SUPPORTED_PAYLOADS=[0x0111,0x0121]`，两者现在都在表内）——如实写明：**运行期「未知 payload 全程零事件」这一条现在只能靠 per-payload 表本身（`m1_real_ids_for_payload` 返回 `None` → `m1_real_route()` 首行 `m1_real_payload()` false）保证，单测只覆盖到表函数层**。
- `adv_slg_sfx_pump_noop_on_default_m1`（0111，1525/1586/1706/1767）**一字未改**，最终工作树通过。
- 测试总数：**1835 passed / 0 failed / 10 ignored**（基线 1832 passed / 10 ignored；净 +3）。

---

## 11. 限制（必须如实读）

1. **真实对仍只有两对**：0111 的 MU101→MU201、0121 的 MU102→MU209；其余单位全是 M1 占位（占位公式 `ceil(max_hp/shots_to_kill)` 未变）。这不是完整真实战斗。
2. **白名单只有 `[0x0111, 0x0121]`**：`M1_REAL_PAIRS` 只有两条；其它 payload 不读 au、不建接近态（`m1_real_payload()` false）。
3. **0121 的 MU201（UN2105 HP40000）不再由 MU102 负责**：它和其余 10 个 EF 一样走 M1 占位（MU102 让位后由另外 8 艘 AW 占位击杀）。0121 选中 MU209 是因为它本来就是 MU102 的指令目标且 HP10000 可被真实槽 0 一发击杀（docs/256 证词）。
4. **无射界角/朝向门、无避碰/路径规划、无逐帧日志**（沿用 docs/254 R4/R5）：接近仍是直线 + 真实加速度/上限，进 (1000,4000) 即冻结；不碰相机、不碰 WE670（docs/255 的丢弃结论不变）。
5. **0121 的槽 1 未命中**：槽 1 在 t=44.71s 请求/启动、需飞到 t≈47.71s，但 MU209 在 t=46.71s 已被槽 0 击毁并同帧判 code=1；`step_beam_unit` 对已死目标不再结算，故只有 3 个 SFX 事件。这是真实一发击杀的必然结果，不是漏测。
6. **帧数/耗时随存档成长记录变化**：CLI 默认局（fresh 记录）MU102 attack=0.35；`--debug adv-slg` 走 `ga01.sav` 成长记录，同一 0111 在 adv 流程里 attack=0.75、槽 0 raw=30000，在 t=28.27s 一发击毁 MU201（这是 docs/254 已有的行为，不是本轮引入）。因此 adv-slg 的帧数（8122）与 docs/254 记录的 7959 不同；**`--debug adv-slg --realjudge`（该路线 `debug_m2approach` 使 m1_real 完全不介入）也从 4260 漂到 4368**，两条都 PASS、断言全过 → 帧数漂移是 adv-slg 夹具/环境的既有波动，不能归因于本改动（0111 纯 SLG 路径的字节级证据见 §5）。
7. **单测不覆盖非白名单 payload 的运行期零事件**（见 §10.2）：未知 payload 现在只在表函数层断言 `None`。
8. `behavior_evidence` 的基准/台账本轮**未改**（实测 21/21 通过，无需重钉）；`docs/254`/`docs/256` 正文未改（docs/256 §5.1 被本轮兑现、§6.2 的 0121 旧哈希由本文件 §4.2 取代）。

---

## 12. release 记录、产物与未完成项

### 12.1 最终 release

| 项 | 值 |
|---|---|
| 构建 | `tools/build_release.ps1`：`Finished release profile [optimized] target(s) in 41.56s`，55 warnings；脚本 `✅ 二进制比最后一次改动新 —— 可以交付` |
| 路径 | `target\release\desktop.exe` |
| mtime | **`2026-12-25 11:05:02`** |
| size | **`10,838,016` 字节** |
| SHA256 | **`C64CAE602BC4F3C3F220915E9D31974C8106A0FE31F0073DF95069A564C1DBC2`** |
| HEAD | `9e354d98f01ec766fa8a78aa7f3daab524d483ad`（未 commit / 未 push） |
| 工作树 | 3 个源码文件改动（`scene.rs`、`adv/mod.rs`、`slg/tests/mod.rs`）+ 本文件；`tools/verify/**` 零改动 |

> 中间构建（10:52:29 / size 10,838,016 / SHA `08DC5AD2…`）只用于第一次 0121 实跑（`r0121_run1.log`：同样 2983 帧 / 26.72 s）；
> 最终构建（11:05:02 / `C64CAE60…`，多了 `pub(crate)` 可见性以支持单测 + 测试区改动）上重跑了 §4/§5/§8/§9 的全部数字。`--no-default-features` 只做了 `cargo check`（未做 release 构建，避免覆盖默认特性 release）。

### 12.2 产物（`_tmp/perpayload/`）

- `final_0111.log`、`final_0121.log`、`r0121_run1.log`、`shots0111/*.png`、`shots0121_final/*.png`、`shots0121/`（首测）
- `reg_preview.log`、`reg_m2heavy.log`、`reg_advslg.log`、`reg_advslg_realjudge.log`、`reg_m2realjudge.log`、`reg_m2efduel.log`、`m2heavy/*.png`、`m2realjudge/`、`m2efduel/`
- `test_run1.log`（改动前基线：1831 passed + 1 failed(0121 旧语义) + 10 ignored）、`test_final.log`（1835/0/10）
- `gate_m2beam.log`、`gate_hud.log`、`gate_all.log`

### 12.3 未完成项

| # | 项 | 状态 | 说明 |
|---|---|---|---|
| 1 | commit / push | **未做（按要求）** | 工作树保留改动；HEAD 仍 `9e354d9` |
| 2 | verify 脚本重钉 | **不需要** | 三个脚本 0 红、一行未改；若 lead 想把 `04_verdict 427D31584CBB4EFE` 补钉进 `check_slg_m2_beam.py` 可另做（本轮不碰） |
| 3 | 台账 `behavior_evidence` 重钉 | **不需要（实测 21/21 绿）** | 行号变动没有让台账红；若 lead 的台账口径不同请以其复跑为准 |
| 4 | `docs/254` §3.1/§3.5、`docs/256` 的勘误回填 | **未做** | 本轮只新增 docs/257；docs/256 §1「0121 只能纯占位」的结论已被本文件 §1/§4 取代 |
| 5 | 0121 的 3D 目视确认「MU102 飞到 MU209 附近」 | **未做（沙箱能力限制同 docs/254 R7）** | `--debug slg` 不支持 `GA_SHOT_EVERY`；位置证据是日志数字：au 初始 (-10900,1400,-17500)→进入门时规则层/3D 实例 P=(14827.0,702.3,-8397.6) 同步、d=3991.3 |
| 6 | 其它 payload 的真实对 | **未做（超出本任务）** | 表里只有 0111/0121 |
