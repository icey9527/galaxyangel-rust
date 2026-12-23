# 248 — MU201 槽3 WE672（反舰导弹）：真值落地 + **class gate 恒拒的结论** + docs/245 勘误

> 2026-12-24，子代理 `impl-we672`。承接 docs/245（WE670 规格取证）、docs/246（479560 子集收口）、
> docs/247（炮塔网格随累积角转）。
> **本轮是"取证结论 + 真值常量"轮，不是"把槽3 接进火控"轮** —— 因为**真表证明槽3 打不了 MU101**。
> 无任何真实鼠标/键盘自动化；全部证据来自只读表 dump + 单测 + 命令行真机。

---

## 0. 一句话结论（先看这段）

1. **WE672 槽3 在真表下不可能打 MU101**：`weapon+148 = 0x0D`，MU101 的 `CL02` 位值是 `2`，
   `2 & 0x0D == 0` → `479090` 的第 4 道门恒假 → **永不出候选**。这不是实现难度，是数据事实。
2. **槽3 炮塔永不转**：UN2107 槽3 `#301..#304 = 0,0,0,0` → `weapon+24 = 0` → `479560` 入口
   `fabs(+24) <= 1e-4` 立即 return。
3. **docs/245 §1.4 的 WE672 行有两处错**（见 §2 勘误）：mask 不是 `0x07` 而是 **`0x0D`**；
   「四把全部能打 MU101 ✓」对 WE672 是**错的**。
4. 因此本轮**只落真值常量 + 只读 gate + 机器可验证的拒发证明 + HUD 诚实口径**，
   **不接火控**（接了恒 0 发，是只能空转的假路径，违反"第三方向"）。
5. **回归零变化**：默认 0111 五图同哈希、`m2heavy` **18/18 逐张同哈希**、`preview`/`efduel`/
   `adv-slg` 全 exit 0、`cargo test` 1812 passed（基线 1803，**+9**）、
   `--no-default-features` 通过、`check_slg_gate.py` 8/8。

---

## 1. WE672 真值表（`Wepon1.idx` + `Unit_EF1.idx` UN2107 槽3）

真值全部由 `_tmp/we672_probe.py`（`tools/iidx_dump.py` 只读流式，未改 `D:\ga\Dat`）逐键 dump，
**没有一条是猜的**。既有 recon 产物 `_tmp/recon245_we_tables.txt` 的 WE672 段已交叉核对一致。

### 1.1 `Wepon1.idx` 段 `WE672`（61 条记录，`gadat002.pak` idx 328，pool_off 13019）

| 键 | 真值 | 落点 / 语义 | Rust 常量 |
|---|---|---|---|
| `#1` | `WE672` | 段名 | `WE672_TYPE_CODE = 0x0672` |
| `#2` | `MS2E` | 类型码（**MS = 导弹类**） | `WE672_TYPE_CODE_STR` |
| `#3` | `反舰导弹`（GBK `b7 b4 bd a2 b5 bc b5 af`） | 名称 | `WE672_NAME` |
| `#4`/`#5`/`#6` | `oe412A.mox` / `oe412B.mox` / `oe412C.mox` | **弹体模型**（真实存在，非 `NULL`） | `WE672_BODY_MODELS` |
| `#7` | `WC02` | 类别码 | `WE672_CATEGORY` |
| `#8` | `SLGSE_fire14_` | 开火 SE → `SE#48` → `seb_0514.wav`（`#1=1`） | `WE672_FIRE_SE_SYMBOL` |
| `#9` | `SLGSE_hit03_` | 命中 SE → `SE#58` → `seb_0603.wav`（`#1=2`） | `WE672_HIT_SE_SYMBOL` |
| `#10` | `50` | 瞄准容差 → `+152` = **50°** = 0.8726646 rad | `WE672_AIM_TOLERANCE_RAD` |
| `#11` | `5000` | 最大射程 → `+160` | `WE672_MAX_RANGE` |
| `#12` | `2500` | 最小射程 → `+164` | `WE672_MIN_RANGE` |
| `#13` | `30` | 冷却 → `+168` = **30 s** | `WE672_COOLDOWN_AFTER_FIRE` |
| `#14` | `3000` | 威力 → `+172` | `WE672_POWER` |
| `#15` | `0.75` | （与 WE670 同值，未接入） | — |
| `#16` | `1` | 每发燃料 → `+180` | `WE672_FUEL_COST` |
| `#17` | `300` | 弹速 → `+184` | `WE672_BULLET_SPEED` |
| `#18` | `20` | 转向角速率 → `+188` = **20°/s** → **导弹分支** | `WE672_TURN_RATE` / `WE672_MISSILE_LIKE` |
| `#19` | `20` | 提前量/寿命上界 → `+216` | `WE672_LEAD_MAX` |
| `#24` | `189,231,251` | 颜色（HUD/轨迹用，未接） | — |
| `#30` | `0` | 散布半角 → `+156` = **0°** | `WE672_SPREAD_HALF_RAD` |
| `#31` | `0` | （未接入） | — |
| `#35`/`#36`/`#37` | `600`/`300`/`100` | 导弹加减速块 → `+196/+200/+204` | `WE672_SPEED_MAX/MIN`、`WE672_ACCEL` |
| `#38`/`#39` | `0.25`/`0.75` | `×π` → `+208/+212` | `WE672_ANGLE_LIMIT_PI` 等 |
| `#50` | `SLG_EFFECT_MUZZLE_LargeBeam001` | 枪口 CEffect | `WE672_MUZZLE_CEFFECT` |
| `#51` | `ON` | （FX 开关） | — |
| `#52` | `SLG_EFFECT_HIT_LargeExplosion000` | 命中 CEffect | `WE672_HIT_CEFFECT` |
| `#100`/`#101`/`#102` | `CL11`/`CL12`/`CL01` | 兵种掩码 → `+148` | `WE672_CLASS_MASK = 0x0D` |
| `#199` | `1` | 二级数组项数 | `WE672_SECONDARY_COUNT` |
| `#200` | `10` | （二级项，未接入） | — |
| `#211` | `oe412_nozzle_01` | 弹体 nozzle 帧 | `WE672_NOZZLE_FRAME` |
| `#212` | `ON` | （nozzle 开关） | — |
| `#213` | `SLGSE_flying07_` | **飞行 SE** → `SE#33` → `seb_0307.wav`（`#1=2`） | `WE672_FLYING_SE_SYMBOL` |

### 1.2 CEffect 链（逐段查表，**不是**按 WE670 抄）

表列语义 = `#0 mox` / `#1 start` / `#2 fade_in` / `#3 hold` / `#4 fade_out`；
段寿命 = `start + fade_in + hold + fade_out`，**表总寿命 = 各段最大值**（与
`real3d::FxHitStage::total()` 同一公式；已用 `FX_WE670_MUZZLE_LIFETIME = 0.466` 对
`oe101A` max 0.467、`FX_WE670_HIT_LIFETIME = 1.31` 对 `oe070A` max 1.310 反向校验通过）。

| 符号 | `EFSm2Nm` | `EffectsA` | 表 | 段（`mox` / start / hold / fade_out / 段寿命） | 表总寿命 |
|---|---|---|---|---|---|
| `SLG_EFFECT_MUZZLE_LargeBeam001`（`#50`） | **#102** | #102 = `oe102A.tbl` | `oe102A` | `oe102A01` 0.100/0.003/0.130 → **0.233**<br>`oe102A02` 0.000/0.600/1.000 → **1.600** | **1.600 s** |
| `SLG_EFFECT_HIT_LargeExplosion000`（`#52`） | **#40** | #40 = `oe040A.tbl` | `oe040A` | `A01` 0.033/0.034/0.033 → 0.133<br>`A02` 0.000/0.167/0.433 → 0.600<br>`A03` 0.167/0.010/0.490 → 0.667<br>`A04` 0.050/1.850/1.000 → **2.910** | **2.910 s** |

Mox 真实存在性（`iidx_dump` 只读解析）：
`oe102A01.mox`（329B→510B，纯网格）、`oe102A02.mox`（1627B→5329B，**粒子** `[Particle]/[Emitter]/[Anim_0]`）、
`oe040A01/02/03.mox`（各 329B→510B 网格）、`oe040A04.mox`（1624B→5360B **粒子**）。

> **与 WE670 不同表**：WE670 枪口是 `#101`→`oe101A.tbl`（6 段 0.466s）、命中 `#70`→`oe070A.tbl`
> （3 段 1.31s）。若照抄 WE670 的符号会是 bug —— 单测 `we672_symbols_are_real_table_values_and_differ_from_we670`
> 用 `assert_ne!` 钉死。

### 1.3 SE 链（`SE_Symbol2Number` → `SLG_SE.tbl`，逐名查 id，不按编号猜）

| 符号 | SE id | 组 `#0` 波形 | `#1` 并发上限 | 组参数（`#2..#7`） |
|---|---|---|---|---|
| `SLGSE_fire14_`（`#8`） | **48** | `seb_0514.wav`（32,858B RIFF） | 1 | `360,360,0,1400,2500,0.250` |
| `SLGSE_hit03_`（`#9`） | **58** | `seb_0603.wav`（28,762B RIFF） | 2 | `360,360,0,1200,1800,0.15` |
| `SLGSE_flying07_`（`#213`） | **33** | `seb_0307.wav` | 2 | — |

> `SLGSE_hit03_` 与 **WE202 命中是同一个 SE id 58**（真值，不是复制错误）。

### 1.4 UN2107 槽3（`Unit_EF1.idx`，`#360..#371`，槽步长 20，`#190=6`）

| 键 | 真值 | 语义 |
|---|---|---|
| `#360` | `ou36_Turret_04` | 炮塔帧名 |
| `#361`/`#362`/`#363`/`#364` | **`0`/`0`/`0`/`0`** | `+24/+28/+32/+36` 全 0 → **`479560` 立即 return** |
| `#365` | **`OFF`** | `+40 = 0`（走 `4847C0` 的 OFF 语义；不是 `478690` 的 ON 自动索敌路） |
| `#366` | `0` | `+52 = 0` → 两管同帧齐发 |
| `#368` | `WE672` | 武器段名 |
| `#369` | `2` | 管数 |
| `#370`/`#371` | `muzzle04_1`/`muzzle04_2` | 两根炮管的 muzzle 帧 |

**真实骨架 `ou36A_frame.x` 实测**（33 命名帧；`fmt_x::extract_frame_worlds`）：

- `ou36_Turret_04` 世界枢轴 = **`(0, 0, 0)`**（局部单位阵）—— 与槽0 的 `ou36_Turret_01`
  **`(0, 12.299999, 126.21545)`** 是**不同**节点、不同枢轴。
- `muzzle04_1` 局部 `(-31.30296, -8.45, 24.24221)`、`muzzle04_2` 局部 `(31.30300, -8.45, 24.24221)`，
  两者 `fwd=(0,0,1)`、`up=(0,1,0)`。
- 网格 part→Frame 映射（`ou36A_0.x`，LOD0）：3 个 part = `ou36_body` / `ou36_cannon_1` / `ou36_cannon_2`。
  **`ou36_Turret_04` 子树（`ou36_Turret_04` + `muzzle04_1/2`）里一个网格 part 都没有** ——
  即使强行施加旋转，屏幕上也不会有任何像素变化（muzzle 帧是无网格的锚点）。

---

## 2. ⚠ 勘误 docs/245 §1.4（供后续引用时不要被误导）

docs/245 §1.4 表格的 WE672 行原文：

> `| 3 | ou36_Turret_04 | 0,0,0,0 | OFF | 0→0.0 | WE672 | 2 | muzzle04_1,muzzle04_2 | （#367 缺键） |`

并在其下写：**「class gate 通过」/「四把全部能打 MU101 ✓」**。两处都错：

| 项 | docs/245 §1.4 写的 | **真值（本轮核实）** | 依据 |
|---|---|---|---|
| WE672 mask | `0x07`（并注 `CL11/12/01`） | **`0x0D`** | `CL11→0x11=17→|=4`、`CL12→0x12=18→|=8`、`CL01→0x01=1→|=1` → `4\|8\|1 = 0x0D` |
| 能否打 MU101 | 「✓ 能打」 | **不能** | MU101 `CL02`→选择表索引 2→位值 **2**；`2 & 0x0D == 0` |

补充：`0x07` 与它自己列的 `CL11/CL12/CL01` **也不自洽**（`CL01` 位值是 1，`0x07` 的 bit0 是 1，
但另外两位对不上），说明那一行是推算笔误，不是真表值。

**判据链（可复现）**：
1. `sub_431CB0`（`0x00431CB0`，117 B）：`sscanf(Buffer, "%x", &a1)`，`Buffer` = 去掉前两字符后的
   `CLxx` 的两位十六进制 → `CL11 = 0x11 = 17`。
2. `sub_448990` L51511–51541：`switch (sub_431CB0(...))` → `case 1: |= 1`、`case 2: |= 2`、
   `case 17: |= 4`、`case 18: |= 8`、`case 19: |= 16` → 累加进 `weapon+604`（= `+148` 的来源）。
3. `479090`：`(v44[target+436] & weapon+148) == 0` → 直接跳过重装（门恒假）。
4. 对照：WE670 `#100..#103 = CL11/CL12/CL02/CL01` → `4|8|2|1 = 0x0F`，含 CL02 → **通过**。
   这才是槽0 WE670 能还击 MU101 的真正原因。

---

## 3. 为什么**不**接火控（这是**结论**，不是「未完成」）

| 理由 | 后果 | 若强行接会怎样 |
|---|---|---|
| class gate 恒拒（§2） | 永不出候选 | 帧循环空转、日志刷屏、HUD 显示一个恒 0 的假槽 |
| 槽3 炮塔速率 0（§1.4 `#301=0`） | `479560` 入口即 return | 多炮塔子树覆盖**永不可达**；落了就是「原版没有、Rust 多了」 |
| 子树内**无网格 part**（§1.4） | 旋转不改变任何像素 | 同上，纯死代码 |

**因此**：
- **不伪造 mask**（改成 `0x0F` 就是编数据，直接违反「真值优先」）。
- **不落多炮塔子树基础设施**：`real3d` 的 `turret_subtree` 保持只标 `ou36_Turret_01` 一棵子树。
  若将来槽1（`ou36_Turret_02`，速率 45°/s、`+40=ON`）要接，那需要先解决 `+40` 极性（docs/245 §2.6），
  届时再按需改成 `Vec<(pivot, parts)>` —— 现在加就是无人使用的抽象。
- 槽3 的**真值常量**（§1）保留在 `weapon.rs`，供 HUD 文案、只读 gate 查询与单测使用。

---

## 4. 实现落点

| 位置 | 内容 |
|---|---|
| `modes/slg/weapon.rs` | 35 个 `WE672_*` 真值常量（§1 全字段）+ `WE672: WeaponProfile`（只读）+ `we672_class_gate(class_code) -> Option<(索引, 位值, 掩码, 是否通过)>`（`479090` 第 4 道门的可执行形式）；顶部大段注释记录「为何不接」与 §2 勘误 |
| `modes/slg/scene.rs` | `preview_we672_slot_line()`（仅 debug-tools；非预览 → `None`）：`槽3 WE672「反舰导弹」mask 0x0D 不含 CL02 → 不参与（真表）`；无 debug-tools 构建同名函数恒 `None` |
| `modes/slg/render.rs` | 预览 HUD 第 **10** 行（y=132）画槽3 行；按键提示下移到 y=148；面板高 `148 → 164` |

**未改动**：`EfReturnFire`（保持单槽，未扩成 `Vec<EfSlot>` —— 没有第二个真正可用的槽，
扩了就是空容器）、`weapon_shot.rs`、`real3d.rs`（含 `turret_subtree` / `ModelTurret` / `set_preview_turret_pose`）、
`audio/slg_sfx.rs`（**没加新事件类型**：槽3 从不发弹，加了就是死事件）。
既有 9 类 SFX 事件的文案/行为**逐字未变**。

---

## 5. 单测（+9，全部 `cargo test -p desktop --bin desktop`）

| 测试 | 断言要点 |
|---|---|
| `we672_profile_matches_real_table` | §1.1 全字段逐条（含 `mask == 0x0D`、`assert_ne!(mask, 0x07)` 钉死勘误、`missile_like == true`、炮塔四参全 0） |
| `we672_class_mask_is_derived_from_sub_431cb0_hex_parse` | `parse("CL11")==0x11` 等四个类码 + `bit_of` switch 落点 `4\|8\|1 == 0x0D` + 与 `class_selector_*` 两条独立映射互证 |
| `we672_class_gate_rejects_mu101_cl02` | `CL02 → (2, 2, 0x0D, false)`；`2 & 0x0D == 0`；对照 WE670 `0x0F` 通过；`CL11/12/01` 各自通过；`CL99 → None`（不猜） |
| `we672_hypothetical_damage_vs_mu101_is_2220_but_unreachable` | 先断言 gate 是拒的；再用 `raw_4751e0_with` **实算** `((0+1)×3000×0.50 − 20)×1.5 = 2220`（**不写死**），同公式对 WE670 仍 345；明确标为**不可达假设值** |
| `we672_turret_slew_is_noop_because_rate_is_zero` | 目标在正后方也要 180°，速率 0 → `turned=false`、pose **一位不改**、累积角恒 0 |
| `we672_symbols_are_real_table_values_and_differ_from_we670` | 三个 SE 符号 + 两个 CEffect 符号 + `oe412A/B/C` + nozzle 逐字；`assert_ne!` 与 WE670 不同表 |
| `we672_profile_would_be_class_blocked_even_if_driven` | 用真 profile 驱动 60 帧（目标在 3000，**射程内**，排除射程门干扰）→ `reload_block == ClassMask`、`candidates == 0`、`fired == 0`；`class_passes(2)` WE670 true / WE672 false |
| `preview_we672_slot_line_states_real_mask_reason_and_absent_on_old_routes` | 旧 m2heavy → `None`；预览行含 `槽3/WE672/反舰导弹/0x0D/CL02/不参与`；**禁止**含「还击/待接/TODO/未接/稍后/以后」；宽度上界 ≤470px |
| `we672_never_fires_in_preview_and_mu101_hp_comes_only_from_we670` | 规则层：900 帧内**零**槽3 火控/发弹日志；槽0 WE670 仍在驱动；MU101 `HP == 5000 − hits×345` 恒等式 |

---

## 6. 真机实测（`target/release/desktop.exe`，2026-12-24 08:09:16，10,786,304 B，SHA256 `C8DD85AC9E98E1CE…`）

全部命令行，**无任何桌面鼠标/键盘自动化**。

| 命令 | 结果 |
|---|---|
| `--slg-preview`（`GA_PREVIEW_AUTO_CONFIRM=1`） | exit 0；`PREVIEW ENDED: MU201 destroyed / MU101 hp=1895 / WE670 fired=27 hits=9`；`frames=3274 shots=16` |
| `--debug slg --cam-script m2efduel --max-frames 20000` | exit 0；`MU101 destroyed hp=0（by MU201 槽0 WE670）| MU201 hp=30000 alive | WE670 fired=60 hits=15 lastDmg=345`；`frames=7763 shots=4` |
| `--debug adv-slg --slot 0 --max-frames 20000` | **PASS** exit 0（AdvScene→SLG→M 预览→返回 M1→默认 M1→0140.scn 全链路） |
| `--debug slg --cam-script m2heavy --max-frames 3500` | **PASS GameOver frames=3309 shots=18**；**18/18 与基线逐张同哈希** |
| 默认 `--payload 0x0111 --auto confirm --expect advance` | **PASS frames=857 shots=5**；5 图 `E66A19EB/458F308A/3BA4AE06/8142111D/37434A59` **全不变** |
| `cargo test -p desktop --bin desktop` | **1812 passed / 0 failed / 10 ignored**（基线 1803，**+9**） |
| `cargo check --no-default-features` | 通过 |
| `tools/verify/check_slg_gate.py` | **8/8 PASS** |

### 6.1 实测诚实记录：谁先死

- **`--slg-preview`（双方都开火）：MU201 先死。** 真实数值下 MU201（HP 30000）被 MU101 的
  WE200+WE202 打光，MU101 还剩 **1895**（= 5000 − 9×345）。WE670 只打出 **27 发 / 9 命中**。
  **没有为了让 MU101 死而调任何数值** —— 27 发 / 9 命中就是真值下的结果。
- **`m2efduel`（调试压制 MU101 发弹）：MU101 被击毁**，需 **15 发 × 345 = 5175 ≥ 5000**
  （fired=60 hits=15：60 发里 15 发命中，其余被散布/角度门拒或飞失）。
  这是**调试压制**场景，不是原版行为。

### 6.2 目视证据（`read_image`）

| 图 | 观察 |
|---|---|
| `_tmp/slg_shots_248/efduel/slg_0111_06_preview_finished.png` | HUD **10 行齐全**：第 6 行 `WE670：发弹 60 · 命中 15 · 345/发（15 发击毁 MU101）`；第 8 行 `炮塔 yaw 132.4° / pitch 51.3°（479560 子集，画面已转）`；**第 9 行 `槽3 WE672「反舰导弹」mask 0x0D 不含 CL02 → 不参与（真表）` 完整未被截断**；`MU101 HP 0/5000 ← WE670 −345（f=7698）` |
| `_tmp/slg_shots_248/preview/slg_0111_03_mid.png` | 早段 `炮塔 yaw -16.4° / pitch 0.1°`；`MU101 HP 5000/5000（未被 WE670 命中）`；MU201 舰体/炮塔可见；槽3 行同样完整 |

> 两条**必须说清**的目视限制：
> 1. **看不到「槽3 炮塔也转向」** —— 因为真值上槽3 根本不转（`#301=0`），且其子树内无网格 part。
>    本轮**不画**任何槽3 炮塔旋转，这是**正确**的，不是缺失。
> 2. **看不到槽3 的枪口 FX/命中 FX** —— 因为槽3 从不发弹。HUD 第 9 行已把原因写在屏幕上。

### 6.3 HUD 每行实测宽度（硬要求：≤470px，`PIL ImageFont.truetype("C:\\Windows\\Fonts\\simhei.ttf", 15)`）

面板 `512×164`（y=2..166），10 行 y=4,20,…,148；全部 ≤470px，无一行被 `draw_text` 的 `max_w` 截断。

| # | y | 实测 | 内容 |
|---:|---:|---:|---|
| 1 | 4 | 317.0 | `真实战斗预览 · 非原版完整战斗 · 单舰子集` |
| 2 | 20 | 443.0 | `MU101 对 MU201 ｜ WE200+WE202 → MU201 ｜ WE670 → MU101` |
| 3 | 36 | 303.0 | `预览结束：MU101 被击毁（不结算原版胜负）` |
| 4 | 52 | 316.0 | `MU101 HP 0/5000 ← WE670 −345（f=7698）` |
| 5 | 68 | 419.0 | `WE670：发弹 60 · 命中 15 · 345/发（15 发击毁 MU101）` |
| 6 | 84 | **466.0** | `MU201 槽0 WE670「电磁轨道炮」×3管 2.0s/齐射 → MU101 345/发`（**最宽的一行**） |
| 7 | 100 | 430.0 | `射程[1000,4000] 容差3° 散布3° · 子集仅槽0 其余5槽未接` |
| 8 | 116 | 435.0 | `炮塔 yaw 132.4° / pitch 51.3°（479560 子集，画面已转）` |
| 9 | 132 | 447.0 | `槽3 WE672「反舰导弹」mask 0x0D 不含 CL02 → 不参与（真表）`（**本轮新增**） |
| 10 | 148 | 372.0 | `按 Backspace 或 Enter 返回 M1 等待 · 不回写剧情` |

> 最坏情况校核：第 8 行在 `yaw=-179.9° / pitch=-10.0°` 时实测 **451.0px**，仍 ≤470。

---

## 7. 回归证据（硬断言）

| 项 | 基线 | 本轮 | 结论 |
|---|---|---|---|
| 默认 0111 五图 | `E66A19EB/458F308A/3BA4AE06/8142111D/37434A59` | 逐张同哈希 | 不变 |
| `m2heavy` 18 图 | `_tmp/slg_shots_247f/m2heavy` | 18/18 **逐张同哈希** | **`preview=false` 零侵入** |
| `cargo test` | 1803 passed / 10 ignored | 1812 passed / 10 ignored | +9 只增不减 |
| `--no-default-features` | 通过 | 通过 | 不变 |
| `check_slg_gate.py` | 8/8 | 8/8 | 不变 |

> `--slg-preview` / `m2efduel` 的截图**哈希必然变化**（预览 HUD 多了第 9 行、面板 148→164），
> 这是预期内的**有意变化**；`preview=false` 路线（m2heavy / 默认局）才是零侵入判据，两者都已逐张核对。

---

## 8. 限制 / 未闭合（如实）

1. **槽1/2/4/5 未接**：它们走 `478690` 的 `+40 != 0`（ON）自动索敌路，与 `4847C0` 的 `+40 == 0`
   极性相反（docs/245 §2.6 **仍未证**）。在极性闭合前不接。
2. **槽3 的「导弹完整飞行」未实现**：WE672 是导弹（`#18=20`、`oe412A/B/C`、`#199=1`、`#211` nozzle、
   `#213` flying SE、`#35..#39` 加减速块），真实 CShot 二级/制导/喷口链路未取证。**因为 gate 恒拒，
   这条链路在当前场景永远不会被走到**，所以本轮不做。
3. **`E+68/E+72` 的第二抽仍未取证**（docs/245 §3.4，PI2001 约 5.1% 分支）——槽0 WE670 的既有
   限制，本轮未涉及。
4. **`oe102A02` / `oe040A04` 是粒子 mox**（`[Particle]/[Emitter]/[Anim_0]`），即使将来接槽3 FX，
   也只能走既有"单 billboard 粒子近似"（docs/226 同款近似），不是逐位复刻发射器。
5. **`#200 = 10` 二级项、`#15 = 0.75`** 等字段语义未接入（不影响 gate/伤害结论）。
6. 本轮的 `WE672` 常量**没有**驱动任何火控/弹道/FX —— 它是真值台账 + 只读 gate + HUD 口径。
   这是刻意的，理由见 §3。

---

## 9. 本轮产物

- 探针（只读，可复现）：`_tmp/we672_probe.py`（WE672/UN2107/UN1002 dump）、
  `_tmp/we672_fx_probe2.py`（EFSm2Nm/EffectsA 链）、`_tmp/we672_parts.py` 系列的 `_tmp/we672_parts/`
  （mesh part→Frame 与 turret 子树探针，`fmt-x` + `extract_animated_mesh`）
- 提取的只读文件：`_tmp/recon245_files/ou36A_0.x`..`ou36A_4.x`（LOD0..4，用于核 part→Frame）
- 截图：`_tmp/slg_shots_248/{preview,efduel,m2heavy,default0111,advslg}/`
