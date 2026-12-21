# 235 — SLG M2 `m2gunfight`：WE200 普通机关炮击毁 MU201 复用真实 `oe050A` 三段击毁爆炸（事件驱动截图 11..14）

> 2026-12-22，子代理 `impl-gunfightkillfx`；HEAD `c9a0b1d`，**未 commit / 未 push**。仅 debug-tools、仅 0x0111、仅 `--cam-script m2gunfight`。
> 本文是 docs/224/226/233/234 的收口：`m2gunfight` 中 MU201 被 WE200 普通机关炮（4751E0 实弹子集，无 0x1002 bridge）击毁的**同一 tick**，
> 把真实 `oe050A.tbl` 三段击毁爆炸链（A01/A02 真实网格+motion，A03 真实粒子发射器近似）挂到既有 `KillFxState`/`kill_plan_with_fireball` 绘制上；
> 锚点/朝向 = MU201 阵亡当 tick 的真实世界矩阵（au 帧 `ENEMY01`）。**属于 debug 击毁演出接线，不是原版通用死亡状态机**。
> 旧 0x1002 / 旧 `m2approach` 行为、默认 0111 5 图哈希均未变；未调用 `step_beam_unit`、不产生 oe130/oe521/SE20/SE21。

## 1. 结论（真机，最终 release）

命令（`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=_tmp\slg_shots_m2gunfightkillfx\m2gunfight`）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm \
    --expect gameover --cam-script m2gunfight --max-frames 10000
```

日志 `_tmp/slg_m2gunfightkillfx.log`；截图目录 `_tmp\slg_shots_m2gunfightkillfx\m2gunfight\`（20 张 PNG）。

| 项 | 实测 |
|---|---|
| 结局 | **exit=0，PASS** `outcome=Some(GameOver) phase=Done frames=3410 shots=20`；`frame=3409 SlgScene outcome=GameOver code=Some(7)` |
| 帧数变化 | 旧 docs/234 `frames=3326 shots=16` → 新 **frames=3410 shots=20**；`+84 tick = 1.4s` 正好只来自 m2gunfight 收尾夹具 1.6s→**3.0s**（详见 §2.4），不是规则/命中时序变化 |
| 真实击杀 | **f=3190 t=53.041s**（最后 HIT，HP 75→0；`killed_by=Some("WE200")`；第 95 号弹，0-based）；`[SLG-WE200] KILL` 一条 |
| WE200 计数 | `would_fire=97(barrel0=48,barrel1=49)` / `fired=97` / `rejected_fuel=0` / `ammo_fuel=485` / `hits=96(hpApplied=96,gateClosed=0)` / `total_damage=30000` / `formula_damage_total=30240`（96×315，末发溢出 240 截断）；`activeLeft=0` |
| 燃料 | `fuel 10000 → 9080`（里程 435 + WE200 ammo 485 + bridge 0；与 docs/234 一致）；终局 HUD `fuel=9080` |
| 击杀者 | `killed_by=Some("WE200")`（唯一；从不写 0x1002） |
| 无 0x1002 | `bridge_calls=0`、`bridge_fired=false`、`beam_shots=0`；日志无 `[M2-0x1002...]` / bridge 调用行 / `[SLG-FX]` 行（0 行）；无 oe130/oe521 提交、无 SE20/SE21 |
| `[SLG-WE200-FX]` | FIRE 事件 **97**、HIT 事件 **96**（与 docs/234 相同）；muzzle spawns=97、hit spawns=96 |
| `[SLG-WE200-KILLFX]` | **TRIGGER 1 条**（f=3190）；`draw` 状态变化 **33 行**；爆炸近景机位日志 **4 条**（仅新图 11..14）；首 `draw 0→1` @elapsed=53.041s age=0.000s；峰值 **8 draw**（稳态 A03 粒子并发 8）；末 `draw 8→0` @elapsed=55.458s age≈2.4166s（阵亡后 145 tick），**在收尾夹具 f=3371 之前自然结束** |
| 收尾/GameOver | `[SLG-DEMO t=56.06s f=3371] m2gunfight 收尾夹具：MU103 HP 30000→0/阵亡 → 既有 judge code=7`；`outcome frame=3409`；`PASS frames=3410` |
| 旧 `m2approach` 真机回归 | **PASS frames=2479 shots=15**（exit=0，旧 15 图哈希与 docs/234 基线逐张相同，见 §4.3） |
| 默认 0111 真机回归 | **PASS outcome=Some(Advance) frames=857 shots=5**；5 图哈希与基线逐字节相同（见 §4.3） |

击杀处真机日志摘录：

```
[SLG-WE200 t=53.04s f=3190 state=2 HIT] shot=95 ... HP 75→0 ... hpApplied=true killed=true
[SLG-WE200-KILLFX t=53.041s f=3190] TRIGGER：MU201 被 WE200 普通机关炮命中击毁（HP 75→0；killer=WE200；非 0x1002 bridge）→ 启动真实 oe050A.tbl 击毁爆炸链（EffectsA #50）：
  Effect0 oe050A01.mox 真实网格+真实 motion 0.133s / Effect1 oe050A02.mox 真实网格+真实 motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似 2.410s ...｜
  锚点 = MU201 阵亡当 tick 的真实世界矩阵（source=real3d.debug_unit_world_rows(MU201)=ENEMY01 au 世界矩阵（3D 实例当前帧））
  pos=(-11300.000,600.000,6000.000) world=[-0.873772,0.000000,-0.486335,0.000000, 0.000000,1.000000,0.000000,0.000000, 0.486335,0.000000,-0.873772,0.000000, -11300.000000,600.000000,6000.000000,1.000000] ...｜仅此一次 ...｜无 0x1002 bridge/step_beam_unit/oe130/oe521/SE20/SE21
[SLG-WE200-KILLFX] draw 0 → 1（battle_elapsed=53.041s；kill_age=Some(0.0)s；...）
...
[SLG-WE200-KILLFX] draw 8 → 0（battle_elapsed=55.458s；kill_age=Nones；...）
[SLG] [SLG-DEMO t=56.06s f=3371] m2gunfight 收尾夹具 ... MU103 HP 30000→0/阵亡 → ... code=7 → GameOver
[slg-sandbox] frame=3409 SlgScene outcome=GameOver code=Some(7)
[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=3410 shots=20
```

## 2. 既有 `oe050A` 归属 / 锚点 / 本轮接线

### 2.1 读清既有实现（docs/224/226）

- 数据与绘制都在 **`real3d.rs`**：`fx_kills: Vec<FxHitSlot>`（`oe050A.tbl` 三段：A01 `.mox` 真网格 + 真 `_motion_0.x`；A02 同；A03 是粒子图集 → docs/226 固定种子、静止、多粒子、逐粒子年龄近似）、`fx_kill_fireball`。
  共用纯函数 `kill_plan_with_fireball(at, age, ...)`（`age = 击毁后秒数`，表 alpha / motion 采样 / 真实总寿命 2.41s）。
- **旧触发归属**：`CombatStats.kill_fx_at: Option<f32>` + `kill_fx_target_mu: Option<String>`（`rules.rs`；`mark_kill_fx` 只写第一次、保留首杀）。
  只有 `scene.rs::step_beam_unit` 的真实 **0x1002 槽 0/1 命中 `killed` 分支**写它；旧 `kill_fx_states()` 还要求攻击者 `beam_shots>0` 且 `last_code.is_none()`（判定后停发）。
  `m2approach` 的 08 大爆炸就是该 0x1002 路径产物；`m2gunfight` 没有 `step_beam_unit`/beam_shots=0，因此旧触发**必然不出现**。
- **旧锚点**：`plan_effect_draws_full` 用 `self.instance_translation(&k.target_id)` = 目标单位 3D 实例（au 帧世界矩阵）的**世界平移**，不是硬编码坐标。
  `fx_model_at(at, scale)` 只做平移+统一缩放：A01/A02 网格**不使用目标朝向**（朝向来自自身三交叉 quad 与 motion）；A03 是相机向 billboard + 世界空间粒子偏移（`[Emitter] #13 local_space=0`）。
  因此旧 08 的坐标 = MU201 `ENEMY01` 实例的真实平移 `(-11300,600,6000)`；旧实现未消费目标朝向。
- **阵亡后刚体**：gunfight 的 WE200 击杀分支把 `units[target_idx].alive=false`、`target_mu=None`、写 `killed_by=Some("WE200")`；3D 存活集合由 `alive` 决定 → MU201 网格不再画，
  但 `instances`/世界矩阵仍在（MU201 静止，au 帧 `ENEMY01` 矩阵不变），爆炸绘制不依赖 `alive`，故可在阵亡后独立播完。

### 2.2 本轮接线（复用真实段数据与绘制函数，旧路径不动）

- `scene.rs` 新增 `M2ApproachDemo.we200_kill_fx: Option<We200KillFx>`（仅 gunfight；`We200KillFx { target_id:"MU201", world:[f32;16], killed_at, frame, view_dir }`）。
  写入点 = `debug_m2approach_step` 中 WE200 `advance()` 把目标 HP 打到 0 的**同一分支**（`!tgt_state.alive && self.units[target_idx].alive`，即 HP>0→0）内：
  条件 `gunfight && w.killed_by.is_none() && demo.we200_kill_fx.is_none()` → **一次写入**；后续 HIT / 目标已死不会再次进入该分支（96 次命中只有最后击毁发触发）。
  矩阵来源 `self.real3d.debug_unit_world_rows("MU201")`（ENEMY01 au 世界矩阵，3D 实例当前帧），读不到才回退 `self.units[target_idx].matrix`（setup 时已由同一矩阵同步）；
  真机日志显示两条路径一致（`source=real3d...`）。
- `kill_fx_states()`：保留旧 0x1002 分支（`anchor_world: None`，仍要求 `beam_shots>0`、`CombatStats.kill_fx_at`）**不变**；
  在 `last_code.is_none()` 时额外追加 `we200_kill_fx` 一条：`target_id="MU201"`, `kill_seq` 顺延（gunfight 无 0x1002 kill 记录 → **0**），`killed_at = 阵亡 tick 的 battle_elapsed`，`age = battle_elapsed − killed_at`，
  `anchor_world = Some(world)`；仅 `age < FX_KILL_LIFETIME(2.41s)` 提交，**到点自然结束**（不需要判定停发兜底；实测 f3335 age≥2.41 后状态为空）。
- `real3d.rs`：`KillFxState` 增 `anchor_world: Option<[f32;16]>`。`plan_effect_draws_full` 的 kills 部分抽到 `plan_kill_draws`：
  * `Some(rows)`：锚点 = `rows[12..15]`；A01/A02 世界矩阵线性部分 = `scale × rows[0..2][0..2]`（真实 MU201 朝向；平移仍为真实锚点；motion/alpha/计时不变）。
  * `None`：原 `instance_translation(target_id)` + 恒等朝向 —— **旧 0x1002 路径逐位不变**。
  * A03 仍走 docs/226 的固定种子静止多粒子近似，镜像真实 `[Emitter] local_space=0`（世界空间）与相机 billboard，所以偏移/quad 不乘目标朝向；2.0 展示倍率、0.125s 间隔、每粒 1.0s、帧15 纯黑跳过等全部沿用。
- 新 `kill_plan_with_fireball_anchored(at, anchor_rot: Option<[[f32;3];3]>, ...)`：旧 `kill_plan_with_fireball` 传 `None`（结果与 docs/226 相同）。
- 日志：`[SLG-WE200-KILLFX ...] TRIGGER` 记录启动 tick/锚点 16 float/三段名称与寿命；`[SLG-WE200-KILLFX] draw X → Y（battle_elapsed=...；kill_age=...）` 记录各阶段真实 draw 数（独立于 `[SLG-FX]` 0x1002 层与 `[SLG-WE200-FX]` 枪口/命中层）。
  `sprites()` 里把 gunfight kill draw 从 `[SLG-FX]` 计数中扣除（`SlgReal3d::fx_gunfight_kill_draws_last`，只读计数），所以本路线 `[SLG-FX]` 仍 0 行；`[SLG-WE200-FX]` 计数日志逻辑未改。
- 摘要 `debug_m2gunfight_summary` 追加 `[SLG-WE200-KILLFX-SUMMARY]` 一行（触发帧/真实世界矩阵/三段/2.410s/仅一次）。

### 2.3 锚点/朝向数值（单测 + 真机一致）

MU201 = `ENEMY01` au 帧世界矩阵（行主序，行向量约定；docs/229）：

```
world = [-0.873772, 0.000000, -0.486335, 0.000000,
          0.000000, 1.000000,  0.000000, 0.000000,
          0.486335, 0.000000, -0.873772, 0.000000,
        -11300.000000, 600.000000, 6000.000000, 1.000000]
pos = (-11300, 600, 6000)；朝向 = 绕 Y 的纯 yaw（rows[0..2][0..2]），模长 1；阵亡当 tick t=53.041s / f=3190。
```

场景级测试逐 tick 断言 `KillFxState.anchor_world == Some(该矩阵)`，且 `rows[12..15] == M1Unit(MU201).pos == 快照 target_pos`（不是硬编码、不是拍脑袋坐标）；
real3d 纯测试断言 A01/A02 世界矩阵线性部分 = `scale × 该 3×3`，平移恒为锚点（与旧 `None` 路径在 A03 阶段逐位一致）。

### 2.4 真实寿命与收尾夹具（仅 debug m2gunfight 延后 1.6s→3.0s）

- 真实表（docs/224/226）：A01 `0.133s`、A02 `0.400s`、A03 `2.410s`；总寿命 2.410s。A01 只在 `age ∈ [0.033, 0.133)` 可见（超过 8 tick 即过期），A02 到 0.400s，A03 每 0.125s 出生 1 粒（19 粒）、每粒 1.0s 内层 alpha、稳态最多 8 并发、帧15 纯黑跳过、外层 alpha 2.41s 到 0。
- 真机 draw 轨迹（`[SLG-WE200-KILLFX] draw`）：`0→1` @53.041s(age 0.000) → 1→2 @0.033 → 2→3 @0.267(A01 过期后 A02+首粒) → 3→4 @0.383 → 4→3 @0.417(A02 过期瞬间) → 3→4 @0.517 → 4→5 @0.633 → 5→6 @0.767 → 6→7 @0.883 → **7→8 @1.0167** → 之后 8↔7（最老粒子 age .96 落入帧15纯黑被跳过）到 late 段 → 最后 **8→0 @55.458s(age 2.4166s)**；`KILLFX draw` 行共 33 条。
- 旧收尾夹具：gunfight 目标阵亡后 `M2APPROACH_FINISH_DELAY=1.6s` 触发 MU103→code=7→GameOver；旧 GameOver 会停发 `kill_fx_states()`，无法播满 2.41s。
  本轮新增 **`M2GUNFIGHT_FINISH_DELAY = 3.0s`**（仅 `if gunfight` 使用；旧 `m2approach` 仍 `1.6s` + 80s 安全上限）；`3.0 > 2.41` → 爆炸在 GameOver **之前**自然播满，f3335(age≈2.4166s) 起 `kill_fx_states()` 为空，f3371 才收尾夹具。
  - 真实 `finish_frame`: 旧 3287 → 新 **3371**（+84 tick）；`outcome frame`: 旧 3325 → 新 **3409**；`PASS frames`: 旧 3326 → 新 **3410**（只来自 debug 夹具延迟）。
  - 旧的 `11_finished` 顺序后移为 **`15_finished`**，与 verdict 图不同哈希（0.6s 收尾期间时钟多进 1 帧；内容仍是 code=7/HP0/fuel9080/f=97 hit=96）。

### 2.5 新图 11..14 的仅 debug 爆炸近景机位

第一版沿用标准过肩机位时，MU101 击毁后继续飞近/穿过 MU201，A03 粒子在 late 段占满全屏并压住顶栏 HUD（13/14 无法看清团簇与 HUD）；于是为**仅新图 11..14 的到时窗口**加了 debug 取景（不改任何规则/爆炸锚点/朝向/资产尺度/计时）：

- `real3d.rs::debug_frame_killfx_closeup(anchor, dir, up, back, side, lift, look_shift)`：`eye = anchor − dir·back + right·side + up·lift`，`look = anchor + world_up·look_shift`。
- 方向 `view_dir` 在阵亡当 tick 由 `MU101→MU201` 水平方向绕 Y 侧转 **70°** 并存入 `We200KillFx`（之后不随 MU101 飞过而旋转）。
- 只在这 4 个 age 窗口生效（窗口宽 0.04s ≈ 2–3 tick，恰好覆盖该图入队帧；每 tick 开头标准过肩/追尾取景已先设，窗口过后下一 tick 自动恢复）：
  | 新图 | age 门槛（到时 → 实际） | 真机 tick（kill+） | back | 说明 |
  |---|---|---:|---:|---|
  | 11_…a01_a02 | ≥0.095 → 0.100s | +6 | 1500 | A01 近峰值（scale≈4、alpha=1）+ A02 成长 |
  | 12_…early | ≥0.19 → 0.200s | +12 | 1500 | A02 真实网格+motion（半尺寸≈115、alpha≈0.86）+ A03 第1粒 |
  | 13_…mid | ≥0.99 → 1.000s | +60 | 2200 | A03 稳态 8 粒子并发、外层 hold 满亮 |
  | 14_…late | ≥1.84 → 1.850s | +111 | 2200 | A03 外层淡出中（α≈0.56）、8 粒尾段 |
- `look_shift = back × 0.0558`（≈让锚点落到画面中心下方 50px，位于 HUD 顶栏 y≈58..158 与底栏 y≈425..480 之间）。真机 4 条日志：
  `debug 新图 11..14 爆炸近景机位 ... eye=(-10900.44,600,7445.80) look=(-11300,683.70,6000) dist=1502.3 back=1500 view_dir=(-0.266,0,-0.964)`（11/12）；
  `eye=(-10713.97,600,8120.51) look=(-11300,722.76,6000) dist=2203.4 back=2200`（13/14）。
- 旧 `m2approach` / 默认局 / m2gunfight 其它 16 张均不走该机位（`gunfight && we200_kill_fx Some && age∈窗口` 才生效）。

## 3. 截图（全部 20 张；既有 5 张 + m2gunfight 15 张）

目录 `_tmp\slg_shots_m2gunfightkillfx\m2gunfight\`；全部 640×480、1,229,438 B，SHA256 如下。旧 01..09 与 docs/234 哈希相同；10 时点从旧 ≥0.35s 调为最后 HIT +2 tick（age≈0.033s，见下）；旧 11_finished 后移为 15_finished。

| 文件 | SHA256 | 画面/时点（日志） |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` | 既有 5 图 |
| `slg_0111_02_after_command.png` | `6498DC6F2503BF40D1839F3AA7DE0A85703615517AC940CAA271AB10C2249D11` | 既有 |
| `slg_0111_03_mid.png` | `7E72810345D6AA9661983B44427C6D4B20AD501D129FD74B0EF3E30339626F54` | 既有 |
| `slg_0111_04_verdict.png` | `9EB5A60F686402E1D6A2C07A4C36483FC5BF5EE4B5DA27EE131395E81991957C` | 既有 verdict（hud 时钟帧随收尾后移变化，仍 code=7 负） |
| `slg_0111_05_finished.png` | `FEA250CD1443D5ECF058BDA20CDB5A89F42BB3CCC160297FA4307421CF31566D` | 既有 finished |
| `slg_0111_m2gunfight_01_start.png` | `BD34AC595A942B5F9FCFCC87BD3FFD37E2AAB2377694FEF77811A1421EF0829D` | 与 docs/234 相同 |
| `slg_0111_m2gunfight_02_approach_mid.png` | `0D7215720A9A56392AF554952E782885324EAB2B3FAEA7AC28AA3BB709C24467` | 相同 |
| `slg_0111_m2gunfight_03_state1.png` | `3EB4AA9EB3DC75BB63CF2E58602B78864B8B11A26137DFBB2506F8C560E44F0C` | 相同 |
| `slg_0111_m2gunfight_04_state2.png` | `128F97D18EE292C56F2A8774A792247B13DAA4C5D37DEF81F7CEF19E61E2E2DC` | 相同 |
| `slg_0111_m2gunfight_05_first_we200_fire.png` | `F83BB642BB942CC26309697E7833745F6D1D32963C3DB2BA3A98399C085DAB9F` | 相同 |
| `slg_0111_m2gunfight_06_first_hit.png` | `3300AE104C05717C0517535D051254E2754B2B8D130C0F9EBC03FF605E5FB6A5` | 相同 |
| `slg_0111_m2gunfight_07_turn_state0_reengage.png` | `4A417CCAE29F5053F235F07C45BE4D3AE53CC4C06B2A59B0E66352BAE7C258A0` | 相同 |
| `slg_0111_m2gunfight_08_reengage_state1.png` | `51A6DAB085928F8F5CEF082875F614F067031B67AB6405158D0D975304B7D813` | 相同 |
| `slg_0111_m2gunfight_09_second_pass_state2.png` | `28C1F9B5F488D2970D3CE7D86EBECA4AD7EB78528889B843427F1F17AD1D522F` | 相同 |
| `slg_0111_m2gunfight_10_target_killed_by_we200.png` | `2C47CD7A442879C1C1DC1193D51A68C82E5375A14B60B373D5AABE2A239C12E5` | **f=3192（最后 HIT f3190 +2 tick；age=0.033s）**：黄色命中火球+目标消失/HP=0/f=97 hit=96，无 oe050A 大爆炸（A01 尚未起亮）；旧图是 +0.35s |
| `slg_0111_m2gunfight_11_we200_kill_explosion_a01_a02.png` | `4B091EE163EA3C9FD599C1ED3A03F12DE4E69E0C468D1989394B27FFA00162D1` | **f=3196（kill+6 tick，age=0.100s）**：近景中央 A01 白热径向光芒+圆环状真实网格（约 210px），A02 同层成长；MU101 在右侧，HUD 6 行完整压顶不遮挡爆炸团 |
| `slg_0111_m2gunfight_12_we200_kill_explosion_early.png` | `78A35571774683382FA5B0F9C0CFC3177B376E85A8D5FEAE4DC1CE0ACEE0065D` | **f=3202（kill+12，age=0.200s）**：中央橙红多瓣火花团（A02 网格+motion 淡出中 + A03 首粒），完全位于安全区 |
| `slg_0111_m2gunfight_13_we200_kill_explosion_mid.png` | `4294496DE50727930E65BDA387595DB21EC2D1175E2507FE553364942EA64B51` | **f=3250（kill+60，age=1.000s）**：大团黄白/橙黄火球（A03 8 粒并发团簇，白热核心+橙瓣），MU101 小点在团簇内，HUD 顶/底栏未被遮 |
| `slg_0111_m2gunfight_14_we200_kill_explosion_late.png` | `02432B5DBDEF8468537C447D28A1C912D693892947128A841E09C91D50AAD9E3` | **f=3301（kill+111，age=1.850s）**：明显变暗的棕橙/黄尾段团簇（外层 α≈0.56、8 粒内层不同 alpha），仍清楚可见，HUD 完整 |
| `slg_0111_m2gunfight_15_finished.png` | `825855A34A3D4D92B3BCD64889691E81FF8F14342EA7C86053BE50790543EFB5` | **f=3371（收尾夹具当 tick，阵亡后 3.0s）**：时间 04:03.95、code=7（负）、AW 5/6 EF 12/13、HP=0 fuel=9080 f=97 hit=96；爆炸已自然结束，HUD 6 行完整 |

`read_image` 目视（本次最终图）：11 为中央白热真实径向光芒（不是旧 10 的小黄火球、不是黑屏、未被 HUD 挡）；12 橙红火花团；13 大团黄白 8 粒火焰，14 渐暗棕橙尾团；15 finished 无爆炸残留、HUD 完整。全部 640×480。

### 3.1 截图代码（`debug/slg.rs` `M2GunfightShot`）

`COUNT` 11 → **15**；`ALL/index/suffix` 新增 `KillExplosionA01A02`(11)/`KillExplosionEarly`(12)/`KillExplosionMid`(13)/`KillExplosionLate`(14)；旧 `Finished` 后移为 `15_finished`。
`m2gunfight_due` 新条件（全部事件驱动，不按固定帧号；`we200_killed_by==Some("WE200")` 才触发，0x1002 归因不触发）：
`TargetKilledByWe200: age≥0.033`；`KillExplosionA01A02: age≥0.095`；`KillExplosionEarly: age≥0.19`；`KillExplosionMid: age≥0.99`；`KillExplosionLate: age≥1.84`；`Finished: finish_done`。
时点日志追加 `kill_fx(trigger_f=..., age=..., active=..., died_age=...)`。帮助文案 `debug/mod.rs` 同步 15 张/3.0s/oe050A 说明。

## 4. 测试与回归

### 4.1 全量 / 构建

- `cargo test --offline -p desktop --bin desktop`：**1730 passed; 0 failed; 10 ignored**（旧 1729 + 新增 1 个 real3d 纯测试；56.00s）。
- `cargo check --offline -p desktop --no-default-features --bin desktop`：**Finished OK**（旧 8 条 warning，无新增 error）。
- `modes::debug::slg::tests`：**15 passed**（shot 名称/COUNT=15/due 新时点更新；0x1002 不触发任何击毁/爆炸图）。
- `m2gunfight_real_run_we200_only_kills_times_30000_with_real_reengage_cycles`（无 GPU，与真机同路径）：**passed**，打印
  `frames=3406 would_fire=97 fired=97 rejected_fuel=0 hits=96 formula=30240 hp_applied=30000 fuel 10000→9080 (mile=435 ammo=485 blocks=29 odo=162.49) ... kill_frame=3190 finish_frame=3371 bridge_calls=0 beam_shots=0 killer=Some("WE200") killfx(trigger_f=3190,active_frames=145,end_age=2.4166,shots=+6/+12/+60/+111,age=0.100/0.200/1.000/1.850)`。
  新增逐 tick 断言：目标存活期 `kill_fx_states()` 为空；阵亡 tick 写入恰好 1 条、`anchor_world == Some(MU201 阵亡时真实世界矩阵)`（逐元素对比 ENEMY01 16 float，平移 == M1Unit.pos）、`killed_at == 阵亡 tick battle_elapsed`、`kill_seq=0`；阵亡后 age<2.41 每 tick 恰好 1 条（145 tick，age 0…2.40），age≥2.41 起为空/active=false 且发生在 GameOver 前；`[SLG-WE200-KILLFX] TRIGGER` 日志恰 1 条且含 `oe050A01/02/03.mox`、`2.410s`、锚点 `pos=(-11300.000,600.000,6000.000)`、真实朝向行 `-0.873772/-0.486335`、`仅此一次`、`无 0x1002 bridge/...`；收尾年龄 ≥3.0s、`finish_frame ≥ kill+180`；原规则/HP/燃料/命中/`bridge_calls=0`/`beam_shots=0`/`killed_by=WE200` 断言全部保留。
  摘要还断言新增 `[SLG-WE200-KILLFX-SUMMARY]` 含三段/2.410s/`killer=WE200`/`触发 f=3190`。
- 新增 real3d 测试 `kill_fx_explicit_mu201_world_anchor_and_orientation`：`anchor_world=Some` 的锚点=MU201 真实世界矩阵平移 `(-11300,600,6000)`、A01/A02 世界矩阵线性部分=`scale×真实 3×3`（`-0.873772/-0.486335` 等，保持正交）；A03 阶段与旧 `None` 路径同锚点/同种子**逐位一致**；`target_id` 不存在时显式世界矩阵仍能锚定；非法朝向回退恒等但不崩；旧 `None` 路径缺 id 仍跳过。
- 旧路径保护：`CombatStats.kill_fx_at`/`mark_kill_fx`/`step_beam_unit`、旧 `kill_fx_states` 的 0x1002 分支、`kill_plan_with_fireball` 旧入口（传 `None`）均未改语义；旧 `m2watch/m2battle/m2approach` 测试全部通过。

### 4.2 真机 `m2gunfight` 最终结果

`GA_SAVE_DIR=D:\ga`、`GA_SHOT_DIR=_tmp\slg_shots_m2gunfightkillfx\m2gunfight`、`target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2gunfight --max-frames 10000`：
**exit=0，`PASS outcome=Some(GameOver) phase=Done frames=3410 shots=20`**；日志 `_tmp/slg_m2gunfightkillfx.log`（1887 行）。
`[SLG-WE200] FIRE` 97 / `HIT]` 96 / `KILL：` 1；`[SLG-WE200-FX]` FIRE 97 / HIT 96；`[SLG-WE200-SFX]` fire04 attempt 97 / play 33、hit05 attempt 96 / play 12（真实 waveOut 忙跳过随墙钟可差 1；全部 `write_fail=0`，未新增音效）；`[SLG-FX]` 0 行、bridge 0 行。
停止驱动行：`would_fire=97(barrel0=48,barrel1=49) fired=97 rejected_fuel=0 ammo_fuel=485 shots(spawned=97,hits=96,hpApplied=96,gateClosed=0,damage=30000) killedBy=Some("WE200")`。
`[SLG-WE200-KILLFX]`：TRIGGER 1、draw 行 33、近景机位行 4。

### 4.3 真机回归（最终 exe）

| 路线/命令 | 结果 |
|---|---|
| 默认局：`--payload 0x0111 --auto confirm --expect advance --max-frames 1200`（`GA_SHOT_DIR=_tmp\slg_shots_m2gunfightkillfx\default0111`） | **exit=0 PASS outcome=Some(Advance) frames=857 shots=5**；5 图哈希（SHA256 前16）**E66A19EBB786A1DA / 458F308AF2D39BD8 / 3BA4AE06A46788A9 / 8142111D2AAD7B32 / 37434A59602673EE** 与基线逐字节相同；日志 `_tmp\slg_default0111_killfx.log` |
| 旧路线：`--cam-script m2approach --payload 0x0111 --auto confirm --expect gameover --max-frames 3500`（`...\m2approach`） | **exit=0 PASS frames=2479 shots=15**；15 张 PNG 哈希与基线 `_tmp\slg_shots_m2gunfight\m2approach_old`（docs/234 留档）逐张相同（含旧 `08_target_killed 1152A018BB27D0BF`、`09 32C4D43419F994F4`、`10 91162D8BFB77C137`）；日志 `_tmp\slg_m2approach_killfx_regress.log` |

### 4.4 最终 exe

- `target/release/desktop.exe`：mtime **2026-12-22 01:19:05**（本地；`2026-12-22T01:19:05.5068294+09:00`），size **10,352,128 B**，SHA256 **`C42ADCEABA1D6FA2DE6DE498E88F8341415FA2C1F099B1FB14EE89C1B91534E3`**
- 构建：`cargo build --release -p desktop --offline`（默认 feature 含 debug-tools；最终源码改动后重建，随后全量测试/真机均用此二进制）。

## 5. 改动文件与关键 diff（5 文件，+837/−56；未 commit）

| 文件 | 关键改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | `M2GUNFIGHT_FINISH_DELAY=3.0`（仅 gunfight；旧 `M2APPROACH_FINISH_DELAY=1.6` 不动）；`We200KillFx` + `M2ApproachDemo.we200_kill_fx: Option`；WE200 杀目标分支同 tick 快照真实世界矩阵并写一次 + `[SLG-WE200-KILLFX] TRIGGER` 日志；`kill_fx_states()` 追加 gunfight 条目（`anchor_world=Some(world)`，age<2.41 自然结束；旧分支不动）；`[SLG-WE200-KILLFX] draw` 状态日志（扣除 0x1002 计数，`[SLG-FX]` 仍 0 行）；收尾夹具 gunfight 3.0s；4 个时点窗口的 debug 爆炸近景机位；摘要新增 `[SLG-WE200-KILLFX-SUMMARY]`；HUD 6 行未改 |
| `apps/desktop/src/modes/slg/real3d.rs` | `KillFxState.anchor_world: Option<[f32;16]>`；`kill_plan_with_fireball_anchored`（A01/A02 网格继承真实目标 3×3 朝向；旧入口 `None` 逐位不变）；`plan_kill_draws` 抽出（`Some` 用世界矩阵平移/朝向；`None` 仍 `instance_translation`）；`fx_gunfight_kill_draws_last` 独立只读 draw 计数；`debug_frame_killfx_closeup` 仅 debug 机位；新增 real3d 单测 `kill_fx_explicit_mu201_world_anchor_and_orientation` |
| `apps/desktop/src/modes/debug/slg.rs` | `M2GunfightShot` 11→15 张（+11 A01/A02、12 early、13 mid、14 late；`Finished`→15_finished）；新 age 门槛常量；`m2gunfight_due` 新条件（10 改为最后 HIT+2 tick；11..14 只认 `killed_by=WE200` 且按真实 age 到时）；时点日志追加 kill_fx 字段；单测名称/计数/due 更新 |
| `apps/desktop/src/modes/debug/mod.rs` | `--cam-script m2gunfight` 帮助：oe050A 击毁爆炸复用/锚点/寿命/仅一次/3.0s 收尾夹具、11..15 新图名 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | 场景级整局测试新增逐 tick `oe050A` kill FX 断言（恰一次/真实世界矩阵锚点/朝向/寿命 145 tick/2.41s 自然结束/GameOver 前/新阶段 tick +6/+12/+60/+111/TRIGGER 日志/摘要），收尾断言 1.6s→3.0s、frames 上限不变 |

未改：`rules.rs` 的 `CombatStats.kill_fx_at`/`mark_kill_fx`、0x1002 `step_beam_unit`、`weapon_shot.rs`、`weapon.rs`、`render.rs`（HUD 6 行保持原样）、verify 脚本、默认局/输入站点、`m2approach` 时点/桥/限。`_tmp` 不入库；**未 git commit/push**。

## 6. 限制与诚实边界

1. **debug 击毁演出接线，不是原版通用死亡状态机**：仅在 `--cam-script m2gunfight` 且 WE200 普通机关炮把 MU201 从 HP>0 打到 0 时触发一次；未改正式默认局、其它路线或原版 CUnit 死亡流程；旧 0x1002 击毁仍走 `CombatStats.kill_fx_at` 且行为逐位不变。
2. **A03 仍是 docs/226 的真实发射器展示近似**：固定种子 SplitMix64/FNV、连续出生 `(k+1)·0.125s`、静止多粒子、quad×2.0、帧15 纯黑跳过、稳态 8 并发；非原版 RNG/逐位发射时钟；A01/A02 只播 A 套、motion 用 nlerp；展示尺度按 motion 峰值归一，非原版世界尺度。未新增 oe050A 专属音效（真实表无 WAV）。
3. **朝向使用范围**：真实 MU201 3×3 朝向乘入 A01/A02 网格世界矩阵；A03 按真实 `[Emitter] #13 local_space=0` 为世界空间偏移 + 相机向 billboard，故不乘目标朝向。无证据表明原版对 A03 施加父级旋转，这里保持 docs/226 语义。
4. **收尾夹具 3.0s 是仅 debug 的时点调整**：仅 m2gunfight 从 1.6s 延到 3.0s（>2.41s），让爆炸自然播满并在 GameOver 前拍到 late；因此本路线 `04_verdict`/`05_finished`/`15_finished` 及 PASS 帧数（3326→3410）相应变化，旧 `m2approach`（2479/15 图）与默认 0111（857/5 图）不变。
5. **新图 11..14 使用仅 debug 的爆炸近景机位**：在固定 4 个真实 age 窗口把相机临时放到 MU201 锚点侧 70°、距 1500/1500/2200/2200 处并让锚点居中偏下，避免 MU101 贴身飞过时 A03 满屏遮住 HUD；仅取景，不改爆炸锚点/朝向/缩放/时钟/资产。标准过肩/追尾机位其余时刻不变。
6. **10 号图时点调整**：docs/234 的 10（≥0.35s）改回任务要求的“最后 HIT +2 tick”（age≈0.033s），以便新 11（+6 tick，A01 峰值）能清楚区分命中火球与击毁大爆炸；旧 01..09 哈希不变。
7. **游戏确实自然结束**：爆炸在 f3335（age≈2.4166s）起无 draw，收尾夹具 f3371、code=7，PASS；未改 PASS 判定/--expect/--max-frames，也不依赖 GameOver 后继续绘制。
8. SE `play` 次数是真机 waveOut 忙跳过（本次 fire04 33 / hit05 12，attempt 仍 97/96，write_fail=0；与 docs/234 的 33/13 差 1 属墙钟调度，不影响规则/画面哈希验证）；未做音频听检。
9. 工作区未 commit/push（HEAD `c9a0b1d`）；最终 exe 为未提交工作树的 release 构建；主代理收口需 remap/重钉台账与 docs 索引。
