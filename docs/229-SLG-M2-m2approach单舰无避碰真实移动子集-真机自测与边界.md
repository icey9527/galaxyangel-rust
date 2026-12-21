# 229 — SLG M2 `m2approach`：单舰无避碰真实移动子集（debug 注入）真机自测与边界

状态：**完成（仅 debug-tools；仅 0x0111）**；默认局 / 其它脚本逐字节不变（见 §6 回归）。
规格来源：[227](227-SLG-M2真实移动与武器交接调用链只读调研-更正早期槽位误读.md)（只读调研）与
`reverse/ida_pseudo/GA_chs_window.c` 的伪 C。本文只记实现结果、公式、近似、真机证据与失败点。

## 1. 一句话结论

`--cam-script m2approach` 在**原版 0x0111** 上显式 debug 注入一个 `489E50` 三状态移动任务
（MU101 → MU201），从原版 au 帧出生世界矩阵（GA002 / ENEMY01）起跑，用真实公式
（47DBB0 / 47E0B0 / 47E170 / 455C20 普通分支 / 47EAA0）逐 tick 推进 MU101，
把结果写回 `M1Unit.pos/matrix/fuel` 与 3D 实例世界矩阵，使画面里 **MU101 真的从出生点飞向 MU201**；
日志给出 `state 0 APPROACH → state 1 TRANSITION → state 2 ATTACK-RUN → 目标失效 → 47E170 刹停`
的完整轨迹；状态 2 动作帧内用 **debug bridge** 显式调既有 `0x1002` 特殊束切片发射一次光束，
实测两槽命中击毁 MU201；随后以 debug 收尾夹具压 MU103 阵亡，让既有 M1 judge 自然判
`code=7 → GameOver`，给本 debug 路线一个确定的 outcome。

真机（release，2026-12-21 19:38 构建）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover \
    --cam-script m2approach --max-frames 3000
→ [slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=2540 shots=13（exit=0，墙钟 ≈23s）
```

**这不是默认局、不是完整 1:1**：只实现“无避碰单舰真实移动子集”，其它单位静止；详见 §4。

## 2. 改动文件（未 commit）

| 文件 | 内容 |
|---|---|
| `apps/desktop/src/modes/slg/move.rs`（新） | 纯模块（无 GPU/IO）：UN1002 `MoveSpec`、`MotionUnitState`、`turn_and_throttle_47dbb0`、`full_throttle_47e0b0`、`brake_47e170`、`integrate_velocity_455c20`、`advance_motion_47eaa0`、`MoveTask`/`MoveTarget`/`tick_489e50` + 20 个单测 |
| `apps/desktop/src/modes/slg/mod.rs` | `#[cfg(feature="debug-tools")] #[path="move.rs"] mod r#move;`；`pub(crate) use scene::M2ApproachSnapshot` |
| `apps/desktop/src/modes/slg/scene.rs` | `M2ApproachDemo`/`M2ApproachSnapshot`、`debug_m2approach_setup/view/snapshot/hud_line/summary`、`debug_m2approach_step`（`step_units` 在 m2approach 时接管并 `return`，不跑 M1 占位开火）、`issue_all_attack` 的 m2approach 分支（只启动任务，不下全军攻击令） |
| `apps/desktop/src/modes/slg/real3d.rs` | `debug_unit_world_rows`（读 3D 实例 au 帧世界矩阵作初始 P/朝向）、`debug_set_unit_world`（把移动结果写回 3D 实例）、`debug_frame_m2approach_chase`（初始追踪近景）、`debug_frame_m2approach_shoulder`（过肩双舰取景） |
| `apps/desktop/src/modes/slg/render.rs` | `build_real_hud` 末尾：`debug_m2approach_hud_line()` 非 None 时画 4 行 debug 横幅（默认局一像素不画） |
| `apps/desktop/src/modes/debug/slg.rs` | `--cam-script m2approach` 解析/运行；`M2ApproachShot`（8 张额外截图）+ `m2approach_due` 纯函数；frame 3 调 setup/view；tick 后按真实状态入队；结束时打印摘要；+2 个单测 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | +3 个场景级测试（au 出生真值/不碰其它单位、0x0121 拒绝、真机同路径整局 0→1→2→击毁→GameOver） |
| `apps/desktop/src/modes/debug/mod.rs` | `--cam-script` 帮助文案补 `m2approach` |

`git diff --stat`：7 files changed（另 2 个新文件 `move.rs`、本文档），约 +1700 行；无提交/推送。

## 3. 关键公式与实现

### 3.1 初始真值：au 帧，不是 `M1Unit.pos`
`M1Unit.pos` 对 0x0111 用的是 `#105` 兜底矩阵（MU101 算出 `(-23800,-500,-23500)`），**不是原版出生位**。
`SlgReal3d` 的单位实例世界矩阵来自 au 帧（`GA002`/`ENEMY01`）——这里作为初始 P/朝向的真源
（`debug_unit_world_rows` → 行主序 16 float）：

- MU101 / GA002：`P=(2800,600,-6800)`，行 `[-0.997564,0,0.069757,0, 0,1,0,0, -0.069757,0,-0.997564,0, 2800,600,-6800,1]`，`F=行2=(-0.069757,0,-0.997564)`，`fuel=10000`，`UN1002`，`HP 5000`。
- MU201 / ENEMY01：`P=(-11300,600,6000)`，行 `[-0.873772,0,-0.486335,0, 0,1,0,0, 0.486335,0,-0.873772,0, -11300,600,6000,1]`，`F=行2=(0.486335,0,-0.873772)`，静止，`UN2107`，`HP 30000`，`fuel=30000`。
- **初始直线距离 19043.37**（不是早期根据 `M1Unit.pos` 估的 11420 一类数字）。

setup 只把 MU101/MU201 的 `M1Unit.pos/matrix` 同步成与 3D 实例一致的 au 真值（**不是把舰瞬移**：3D 实例第 0 帧就在那里），并给 MU101 设 `target_mu=Some("MU201")`；`order` 保持待机（`ORDER_IDLE`），不改任何内部 `state`。

### 3.2 规格常数（`MoveSpec::un1002`，从 0x0111 表读得）
| 档 | s_min | s_max | ω(s_min) | ω(s_max) |
|---|---|---|---|---|
| 正常 `MoveMode::Normal`（47DBB0 a4=0 / 47E0B0） | 100 | 650 | 100° | 25° |
| 备用 `MoveMode::Spare`（47DBB0 a4=1，状态1） | 250 | 400 | 70° | 40° |

`A=200`；`far=4000`（dist<4000 → 状态1）；`near=800`（dist<800 → 状态2）；燃料 `#118=15 / 1000` 里程；类型 `0x1000`。

### 3.3 47DBB0 `turn_and_throttle_47dbb0(unit, target_point, dt, mode)`
- 方向 `D = normalize(target_point − P)`；`F = rot 行2`；`θ = angle(F,D)`；`c = θ/dt`；`theta_dt = θ`。
- 若 `|dt| ≤ 1e-4` → 只跳过油门分档（rotation 0）。
- 分档（伪 C `L85877–86118`）：
  - `θ/dt < C/3`：`a=+A`，`+1144=0`，转 `θ`；
  - `C/3 ≤ θ/dt < C/2`：`a=+A`，`mode` 不变，转 `θ`；
  - `θ/dt ≥ C/2` 且 `θ/dt ≥ C`：`+1144=1`，`a=−A`，转 `C`（本帧最大转 `ω_max(s)`）；
  - `θ/dt ≥ C/2` 且 `θ/dt < C`：`+1144=1`，`a=0`，转 `θ`。
  - 燃料 0 且类型低 12 位 `== 0x1000` → `a=−A`。
- 旋转（`sub_434160`）：axis = normalize(F×D)，`θ_rot = min(θ, C)`，四元数 axis-angle → 行主序矩阵（`sub_4A4035`），`rot = rot * R`（`sub_4A336A`）。
- `ω_max(s) = lerp(ω(s_min), ω(s_max), clamp((s−s_min)/(s_max−s_min),0,1))`（f32 端点的温度式线性）；`C = ω_max(s) · dt`。斜率/截距按 f32 复算（`MoveSpec` 内保存 f32 结果值）。

### 3.4 油门动作
- 47DBB0 内按档位把 `accel` 设 `+A` / `−A` / 0（并写 `+1144` 标志）。
- `full_throttle_47e0b0`（状态2 动作）：`s_min=100, s_max=650, a=+200`，`flags=(flags&0xCF)|0x10`（`owner+1184=1`）。
- `brake_47e170`（目标失效 / reduce throttle）：`s_max=650, a=−200, s_min=0`，`flags&=~0x30`。

### 3.5 455C20 普通分支（旧速度位移，`L59950–60098`）
每 tick：`s_new = clamp-ish integrate(s_old, a, dt, s_min, s_max)`（端点多跨/回拉按伪 C）；位移用**旧速度**
`P_new = P + F · (dt · s_old)`；`prev = P_old`。本实现 `integrate_velocity_455c20(s_old, a·dt, s_min, s_max)`
忠实复刻端点/越界；**f32 累加会让 `s` 偶尔瞬时越过 s_max 一步**（真机 `max_s=653.33=650+200·dt`，
随后被端点语义拉回 650）——这是原版 f32 行为，不是本实现的近似。

### 3.6 47EAA0 宏观步
`advance_motion_47eaa0(unit, dt)`：先做 y 夹 `P.y ∈ [−4900, 4900]`（本航线 y=600 不触发），
再 455C20 普通分支，再燃料：类型 `0x1000` 时 `odometer += |ΔP|`；`odometer ≥ 1000` 时
`fuel = max(0, fuel − 15)`、`odometer −= 1000`。

### 3.7 489E50 三状态任务（0.1s 决策节拍）
`MoveTask { clock=task+8, state=task+60, dist=task+64, lead=task+? }`：
- 进入 `tick_489e50` 先 `clock += dt`；`lead = Tpos + 2·vT·FT`（本实现 `vT=0`，即 `Tpos`；`FT` 取 au 的 `F`）。
- `dist = |Tpos − P|`（当前坐标算；非 lead）。
- 若 `clock >= 0.1`：`clock -= 0.1`（f32 余量按原版，节拍点会落到 0.1 的整数倍附近），然后：
  - `state 0`：`dist < 4000` → `state=1`；本 tick 动作按节拍**前**状态执行（先动作后判断的原版顺序 → 迁移帧仍走旧状态动作，见 §3.8）。
  - `state 1`：`dist < 800 || target+48·4 > dist` → `state=2`（`target+48` 语义未证 → 设 0，只走 `near=800`）。动作：47DBB0(owner, task+40, dt, a4=1 备用档) + 交接 4847C0(owner,target,dt) **仅计数**。
  - `state 2`：`owner+1184=1`；`dist ≥ 4000` → `state=0`；动作 47E0B0 + 交接 4847C0 仅计数。
- 目标失效（`alive=false`）→ `47E170` 刹车并 **return 1**（任务结束）；之后仍每 tick 455C20 把速度刹到 0。
- **迁移帧仍执行旧状态动作**（tick 内先动作后节拍判断），状态值从下一 tick 起生效；日志按此标注。
- `lead` 的 `+48` 语义（`target+48` 是否被放大 4 倍）在 227 里标未证；本实现按“只走 near=800”处理，不引入该分支。

### 3.8 日志 / 快照
- 轨迹：`[SLG-MOVE t=..s f=..] state=.. s=.. accel=.. s∈[..] F=(..) P=(..) dist=.. θ=..° fuel=.. | 交接 state1=.. state2=.. bridge_calls=..` 每 30 tick（≈0.5s）一行。
- 迁移：`[SLG-MOVE t=..s f=..] 0.1s节拍状态迁移 → state N ...`；首动作/首次迁移/目标失效/收尾夹具/机位切换/`debug bridge` 发射各一条。
- 结束时：`[SLG-MOVE-SUMMARY] m2approach：…`（含 ticks、初末距离、状态、s、min_dist、max_s、fuel、odometer、进入状态1/2 的 tick/时刻、交接帧数、bridge/beam_shots、阵亡时刻、finish_done、边界声明）。
- `M2ApproachSnapshot`（`debug_m2approach_snapshot()`）：frames、task_state、task_done、dist、pos、forward、speed、accel、theta_deg、target_alive、target_pos、bridge_fired、bridge_fired_age、beam_shots、target_died_age、battle_elapsed、state1/2_entered_frame、finish_done。

### 3.9 3D 同步与 debug 取景（仅显示）
- 每 tick：`M1Unit.pos/matrix` + `fuel` 写回；`real3d.debug_set_unit_world("MU101", rot, pos)` 写 3D 实例世界矩阵（行主序：前三行 = rot，第四行 = [pos,1]）。MU201 静止（au 帧 ENEMY01）。
- 取景（**仅 debug 显示**，不改默认相机初值）：
  - 初始 + `dist > 4500`：追踪 MU101 近景（只框 MU101 的 AABB，固定 yaw=125°/pitch=−16°，角点 NDC ±0.50；真机 d=200，MU101 约 160px）。
  - `dist ≤ 4500`：**过肩双舰取景** `debug_frame_m2approach_shoulder`：相机在 MU101 后方 240、右偏 60、上方 36，看向沿 MU101→MU201 方向前方 90 处的点；由 eye→look 反算 yaw/pitch/dist 写入 cam1 与 cam2（不切 active）。
  - 为什么不用“并集 AABB 8 角点 + 固定 yaw=125° 求最小距离”：真机第一版实测 4000 距离时两舰只剩 ~5px 小点（画面近乎全黑），故改成过肩机位（见 §7 失败点）。

## 4. 近似与未实现（明确边界）

1. **仅 debug-tools**：`move.rs`/场景夹具/3D 方法/截图全部 `#[cfg(feature = "debug-tools")]`；默认构建没有该路径。
2. **仅 0x0111**：其它 payload 调 `debug_m2approach_setup()` 直接拒绝并记日志（`[SLG-DEMO] m2approach 未启用：仅支持 0x0111（…）`），不改任何单位。
3. **显式 debug 注入任务**：原版 0x0111 默认并不会给 MU101 下这个 489E50 任务；本脚本在 `frame 3` 注入，`auto confirm` 只让任务随 tick 起跑（`issue_all_attack` 的 m2approach 分支仅写日志+`return`，**不给其它单位下攻击令、不进入 M1 占位开火/伤害**，其余单位静止、HP 原封不动）。不是原版命令链/AI 的结果。
4. **省略**：`47CBA0` 避碰、`433440` 路径规划、`47C9E0` 滚转、喊话、普通武器链（`4847C0 → 479090 → 47950/479B50`）、目标分配/AI、单位更新其它系统。MU201 按静止（`speed=0`；`lead=Tpos`）。
5. **`target+48`**（state1 第二条件）语义未证 → 按 0 处理，只走 `dist<800`。
6. **4847C0 只计数**：状态1/2 每动作帧 `handoff_frames_state1/2 += 1`（真机 456 / 422），不实际发普通武器、不伤 HP。
7. **0x1002 光束 = debug bridge**：仅在状态2动作帧（`FullThrottle`）且目标存活时显式调用既有 `step_beam_unit`（距离门 1000<dist<4000 落在真机 1007.9 时由切片自身发射）；发射后每 tick 继续调 `step_beam_unit` 以推进切片自身的束飞行/命中计时，直到目标阵亡。它**不是** 4847C0 普通武器链的自然结果，也不由 489E50 自然触发；伤害/飞行/燃料全部沿用既有 0x1002 切片（不新增/不改公式），只发一次（两槽）。
   - 真机：`t=35.91s f=2162` 槽0发射（dist 1007.9，fuel→8900）；`t=38.92s` 槽0命中 HP 30000→16001（dmg 13999）；`t=39.94s` 槽1命中 HP 16001→0 并击毁（dmg 16001）；`beam_shots=1`。
8. **收尾夹具（仅 debug）**：MU201 阵亡后 1.6s（`M2APPROACH_FINISH_DELAY`；或安全上限 80s），把受保护单位 MU103 的 HP 30000→0 / `alive=false`，让既有 M1 占位 judge 自然返回 `code=7 → GameOver`（目的：给本 debug 路线确定 outcome；原版此时并无此效果）。
9. **y 夹 ±4900** 实现但本航线 y 恒 600，不触发；**燃料**按 `odometer ≥ 1000 → fuel −= 15` 每 1000 里程一笔（真机 fuel 10000 → 8055：移动耗油 + 0x1002 两笔各 800）。
10. **`M1Unit.fuel` 是 i64**：每 tick 先读回 `self.units[owner].fuel` 再喂 `advance_motion_47eaa0`（0x1002 切片可能已扣 800/笔），写回后 HUD/日志同步。
11. **`M1Unit.pos/matrix` 的初始 `#105` 兜底坐标被 au 真值覆盖**（只在这两个单位、且仅本 debug 路线 setup 时）：因为 3D 实例从首帧起就是 au 帧位置，规则层占位坐标不同步会让 BEAM 距离门等读错。默认局不受影响。
12. **相机机位与 debug 横幅**：都不是原版规则/原版 HUD 像素（横幅是 debug 叠加，见 `render.rs`；默认局 None → 不画）。
13. **截图**：额外 8 张（`slg_0111_m2approach_*.png`）；既有 5 张照旧生成，但本脚本下其内容同样受 debug 取景/移动影响（非默认局对照用）。

## 5. 真机实测（release，`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=_tmp\slg_shots_m2approach`）

命令：
```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover \
    --cam-script m2approach --max-frames 3000
```
日志：`_tmp/slg_m2approach.log`（SHA256 `A88FB91778668DE83C974164BE462D6955B0113D545BED709AF22B7976A8442E`，58706 B；最终重建后重跑，截图哈希与上一构建一致）。
退出码 0；`PASS outcome=Some(GameOver) phase=Done frames=2540 shots=13`；墙钟 ≈23s。

### 5.1 时间线（`[SLG-MOVE]` / `[SLG-DEMO]`）
| 事件 | tick / 时刻 | 数据 |
|---|---|---|
| setup | f0 | MU101 GA002 `P=(2800,600,-6800)` `F=(-0.0698,0,-0.9976)` `s=0` `fuel=10000`；MU201 ENEMY01 `(-11300,600,6000)`；dist **19043.37** |
| state 0 起步 | t=0.00s f=1 | s=0.21（`a=−200`），turning；第一次 trace dist=19043.4 θ=128.1° |
| 转向完成/加速 | f=61..241 | f=61 s=95，f=121 s=293.33，f=241 s=650.00，F→(-0.730,0,0.683)（对准 MU201） |
| 机位切过肩 | t=24.54s f=1480 | dist 4491.3 ≤ 4500；yaw=-57.2° pitch=6.1° d=337.3；两舰 NDC x[-0.508,0.567] y[-0.486,0.406] |
| **state 0→1** | **t=25.31s f=1526** | 节拍判断 dist=3992.96<4000；本 tick 仍走状态0动作；`47DBB0 a4=1` 备用档（s∈[250,400]）从下一 tick 起 |
| state 1 中段 | t=26.4–32.9s | s 由 633.33 用 `a=−200` 降到 400，再保持 400；`dist` 3993→797；交接计数 state1 每帧 +1 |
| **state 1→2** | **t=32.91s f=1982** | dist=790.46<800；本 tick 仍走状态1动作；`+1184=1`、`47E0B0` 从下一 tick |
| state 2 加速 | f=1983..2071 | s=406.67 → 650（`a=+200`）；f=2071 在 `dist=11.3` 处越过 MU201（θ 179.3°）；**min_dist=0.52**（纯直线飞行、无避碰/路径 → 穿过目标点） |
| 0x1002 槽0发射（debug bridge） | **t=35.91s f=2162** | 状态2 动作帧、dist 1007.9 ∈ (1000,4000)；fuel 9700→8900；`beam_shots=1` |
| 槽0命中 | t=38.92s | HP 30000→16001，dmg 13999，飞行 3.017s≥3.000s |
| 槽1命中/击毁 | t=39.94s | HP 16001→0，dmg 16001；`[M2-0x1002] 槽1击毁` |
| 目标失效→刹车 | t=39.96s f=2405 | `489E50` 见 `valid=false` → `47E170`（s_min=0,a=−200）并 return 1；`task_done=true`；随后 455C20 减速（s=560→460→360…） |
| 收尾夹具 | t=41.56s f=2501 | MU103 HP 30000→0/alive=false → 既有 M1 judge `code=7` → GameOver；`[slg-sandbox] frame=2539 outcome=GameOver`；`PASS frames=2540 shots=13` |

`[SLG-MOVE-SUMMARY]`（真机原文）：
```
[SLG-MOVE-SUMMARY] m2approach：ticks=2501 (≈41.68s) 初始AU距离=19043.37 → 最终 task+64 dist=3618.74；
task state=2 ATTACK-RUN task_done=true；s=326.67 accel=-200 F=(-0.7296,0.0000,0.6838)
P=(-14526.43,600.00,9023.55) prev=(-14522.42,600.00,9019.79)；min_dist=0.52 max_s=653.33 fuel=8055 odometer=531.89；
进入状态1 f=Some(1526) t=Some(25.30812)，状态2 f=Some(1982) t=Some(32.908005)；
武器交接点帧数 state1=456 state2=422；bridge_calls=180 bridge_fired_at=Some(35.90796) beam_shots=1；
目标阵亡 t=Some(39.94123)；finish_done=true；边界=无避碰单舰真实移动子集（省略47CBA0避碰/433440路径/47C9E0滚转/喊话/普通武器链），非默认局/非完整1:1
```
（prompt 摘要中 `task+64 dist=3618.74` 是任务失效后保持的最后值；最终 MU101 实际在 `(-14526.43,600,9023.55)`，已越过 MU201 继续惯性飞出。）

纯模块全流程单测（`move.rs` 的 `full_mission`）与真机差异：状态1 f=1517 / 状态2 f=1973 / 2→0 f=2435（纯 `dt=1/60` 的理想序列，见 §6）；
真机因引擎帧时间与 0.1s 节拍 f32 余量，进入状态1/2 分别晚 ~9 tick（1526 / 1982）。两者同属真实公式，非硬编码帧号。

### 5.2 额外 8 张截图（真机产物目录 `_tmp\slg_shots_m2approach\`；均 640×480，1,229,438 B）

| 文件 | 触发条件（`m2approach_due`） | 账面快照（日志 `[slg-sandbox] m2approach 时点`） | SHA256 |
|---|---|---|---|
| `slg_0111_m2approach_01_start.png` | `frames ≥ 1` | ticks=1 state=0 dist=19043.4 s=0.21 P=(2800,600,-6800) elapsed=0.001s | `740ABD8923BBC9FCAFF8AD5A561C97B9FBE2490737FD24FC52D472B55CD7314E` |
| `slg_0111_m2approach_02_approach_mid.png` | state0，frames>1，dist≤12000 | ticks=787 state=0 dist=11998.8 s=650.00 P=(-2549.3,600,-2193.7) elapsed=12.992s | `13CE37BADF92D941DB7BCFD2E4305114738DC721EDE4047010C9D27B1E4D9C03` |
| `slg_0111_m2approach_03_near_far.png` | state0，frames>0，dist≤4300 | ticks=1498 state=0 dist=4296.3 s=650.00 P=(-8172.8,600,3069.9) elapsed=24.841s | `4678B050B89D961D41CE74BB7B8840AB9C0EC099C93C74A57C502A70728C026C` |
| `slg_0111_m2approach_04_state1.png` | state1 且进入后 ≥6 tick，dist≈3928 | ticks=1532 state=1 dist=3928.5 s=630.00 P=(-8441.0,600,3321.0) elapsed=25.408s | `16C24BDCDFC0EA845837039D6F3B8AF643A89993FF86F23F4F8146AF2AD6BCA5` |
| `slg_0111_m2approach_05_mid_spare.png` | state1 且 dist≤2200 | ticks=1771 state=1 dist=2197.1 s=400.00 P=(-9701.8,600,4502.0) elapsed=29.391s | `82554F7E9AF9D924A00731167E5C1B432DCE268DAA3259940B3A2AEEE74F94CD` |
| `slg_0111_m2approach_06_state2.png` | state2 且进入后 ≥2 tick（dist 777） | ticks=1984 state=2 dist=777.1 s=406.67 P=(-10738.1,600,5473.0) elapsed=32.941s | `3E85EFBACE10DB7F1FC0CD8934AD9C9DFC4F5894C200D702EFF8527A3B968173` |
| `slg_0111_m2approach_07_bridge_beam.png` | `bridge_fired` 且 age≥1.5s | ticks=2253 state=2 dist=1982.9 s=650.00 P=(-12754.9,600,7363.2) elapsed=37.425s bridge_fired=true beam_shots=1 | `B5FA2ED08FD6B4896B4922D1BC14246BAE25942C74FE95B99F979D40EBB344AE` |
| `slg_0111_m2approach_08_target_killed.png` | 目标阵亡 age≥0.35s | ticks=2426 state=2 dist=3618.7 s=576.67 P=(-14113.0,600,8636.0) elapsed=40.308s bridge_fired=true beam_shots=1 | `08C772C4E370B34FF4C8DD50AAC4779F22BE159512F2658A97E2F6A3BAD57C86` |

人工目检（`read_image`）：
- 01：MU101 追尾近景大特写（红白机翼，约 160px），顶部 4 行 debug 横幅：`[SLG-DEMO] m2approach 单舰无避碰真实移动子集（debug注入任务；非默认局/非完整1:1）` / `省略47CBA0避碰/433440路径/47C9E0滚转/喊话/普通武器链；4847C0交接仅计数` / `0x1002特殊束=debug bridge（非普通武器链）· 状态2动作帧内显式触发一次` / `MU101→MU201 state 0 APPROACH s=0 a=-200 dist=19043 P=(2800,600,-6800)`。
- 02：MU101 仍在追尾近景（位置已离开出生点，背景小行星变化），HUD 横幅 dist=11999 P=(-2549,600,-2194)。
- 03：切过肩机位：MU101 大而清（约 145px，画面中下偏左），MU201 作为小点在右上；HUD dist=4296 P=(-8173,600,3070)。
- 04：状态 1 TRANSITION（s=630），两舰同框；HUD `state 1 TRANSITION`。
- 05：状态1 备用档 s=400，两舰更近（MU201 已明显变大）。
- 06：状态2 ATTACK-RUN：MU101（红白战斗艇）与 MU201（深色巡洋舰）两舰同框、相距 <800（MU201 在上方，约 150px 宽）；HUD `state 2 ATTACK-RUN s=407 a=+200 dist=777 P=(-10738,600,5473)`。
- 07：debug bridge 的 0x1002 束在飞：MU101 下方、MU201 右上，屏幕中央一道带放射尖刺的亮白/青色光束；HUD `state 2 ATTACK-RUN s=650 a=+200 dist=1983 P=(-12755,600,7363)`。
- 08：MU201 已被击毁：右上方橙红爆炸火球，MU101 仍在画面中部（s=577，`accel=-200` 开始减速），背景小行星；HUD dist=3619。
（既有 5 张 `01_waiting / 02_after_command / 03_mid / 04_verdict / 05_finished` 也在该目录下，本脚本下其 hash 不用于默认局对照。）

### 5.3 日志里的关键行（原文摘录）
```
[SLG] [SLG-CAM] m2approach 初始观测机位（追踪 MU101 近景）：yaw=125° pitch=-16° d=200.0 target=(2800.4,598.6,-6791.4) NDC x[-0.343,0.365] y[-0.335,0.412]；…>4500 时追踪 MU101 近景，≤4500 后每帧过肩双舰取景…
[SLG] [SLG-MOVE t=25.31s f=1526] 0.1s节拍状态迁移 → state 1 TRANSITION（本 tick 由节拍前状态执行动作；task+64 dist=3992.96；task+8 余 0.0083s）
[SLG] [SLG-DEMO t=25.32s f=1527] 状态1 TRANSITION 动作开始：47DBB0(owner, task+40, dt, a4=1 备用档 s∈[250,400]) 每帧转向/油门；武器交接点 4847C0 … 本 debug 路线仅日志/计数（普通武器链未实现，不实际发弹/不伤 HP）
[SLG] [SLG-MOVE t=32.91s f=1982] 0.1s节拍状态迁移 → state 2 ATTACK-RUN（本 tick 由节拍前状态执行动作；task+64 dist=790.46；task+8 余 0.0083s）
[SLG] [SLG-DEMO t=32.92s f=1983] 状态2 ATTACK-RUN 动作开始：owner+1184=1；47E0B0 加满油门(s_min=100,s_max=650,a=+200)直飞（不转向）；…0x1002 特殊束 debug bridge 仅在状态2动作帧且真实距离门 (1000,4000) 命中时显式调用（非 489E50 自然结果）
[SLG] [M2-0x1002 t=35.91s] MU101 光束槽0发射（sub_451E30）→ MU201「巴莫尔级巡洋舰」：距离1007.9∈(1000,4000)，基数20000，SP 100→0，倍率1.00，燃料→8900；预计命中伤害 raw=13999.99976→13999（飞行满 Q+760×0.001=3.000s 才结算，sub_457CA0）
[SLG] [SLG-DEMO t=35.91s f=2162] debug bridge：状态2 ATTACK-RUN 动作帧内显式调用既有 0x1002 特殊束切片 step_beam_unit（451E30 真实距离门：直线距离 1007.9 ∈ (1000,4000)）；这是 debug bridge 到特殊束路径，**非普通武器链** 4847C0→479090→47950/479B50，也非 489E50 的自然结果；只发一次（此后每 tick 继续调 step_beam_unit 推进切片自身的束飞行/命中计时直到目标阵亡），伤害/计时按既有切片（不新增/不改公式）
[SLG] [M2-0x1002 t=38.92s] MU101 光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→16001，伤害 13999 …
[SLG] [M2-0x1002 t=39.94s] MU101 光束槽1命中 MU201「巴莫尔级巡洋舰」：HP 16001→0，伤害 16001 …
[SLG] [M2-0x1002 t=39.94s] MU101 光束槽1击毁 MU201「巴莫尔级巡洋舰」
[SLG] [SLG-MOVE t=39.94s f=2404] MU201 目标已被 0x1002 光束切片击毁（alive=false, hp=0）；下一 tick 489E50 将走目标失效→47E170/return 1
[SLG] [SLG-MOVE t=39.96s f=2405] 目标失效（MU201 alive=false）→ 489E50 调 47E170 刹车并 return 1（任务结束）；此后仅 455C20 把速度刹到 0
[SLG] [SLG-DEMO t=41.56s f=2501] m2approach 收尾夹具（仅 debug 演示；不改默认局）：受保护单位 MU103 HP 30000→0/阵亡 → 既有 M1 占位 judge 自然判负 code=7 → GameOver（原版此时并无此效果；只为给本 debug 路线确定 outcome）
[slg-sandbox] frame=2539 SlgScene outcome=GameOver code=Some(7)
[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=2540 shots=13（payload=0x0111 auto=confirm expect=gameover）
```

## 6. 测试与回归

### 6.1 单测（`cargo test -p desktop --bin desktop … --offline`）
| 过滤 | 结果 | 说明 |
|---|---|---|
| `modes::slg` | **112 passed / 0 failed**（4.84s） | 基线 89 + `move.rs` 20 + 场景级 m2approach 3 |
| `modes::debug::slg` | **13 passed / 0 failed** | 基线 11 + m2approach 2（parse/文件名、due 条件） |
| `cargo test -p fmt-x --offline` | 4+9+17+7 passed / 0 failed（背景检查，未改 fmt-x） | — |
| `cargo check -p desktop --bin desktop --offline` | exit 0 | debug-tools 构建 |
| `cargo check -p desktop --bin desktop --offline --no-default-features` | exit 0 | 非 debug 构建：新代码全部 cfg 掉，仍可编译 |

`move.rs` 20 个单测要点：θ 分档（<C/3、C/3..C/2、C/2..C、≥C 的转 C 与 a 符号）、`|dt|≤1e-4`、燃料 0→a=−A、转速表两端/插值/夹取、旋转轴与行列式/正交、455C20 端点/越界/一步越速、47EAA0 y 夹/燃料 odometer 跨 1000 的减法、489E50 状态阈值/0.1s 节拍/迁移帧旧动作/目标失效→47E170 return1、以及 **`full_mission`**：纯模块从 au 行矩阵起跑整局：`d0=19043.37 state1@f=1517(t=25.28s,d=3984.93) state2@f=1973(t=32.88s,d=782.49) 2→0@f=2435(t=40.58s,d=4060.03) min_dist=2.44 max_s=653.333 handoff_frames=918 fuel=9655 odometer=493.05`（无光束扣油，故与真机 fuel/odometer 不同）。
（`2→0@2435`：纯模型里第一次 ATTACK-RUN 直飞穿过目标后 `dist≥4000` 回 state 0；真机在 ~f2404 目标已被击毁，故未走到 2→0。）

场景级 3 个测试（`slg/tests/mod.rs`）：`m2approach_setup_uses_au_spawn_truth_and_keeps_other_units_untouched`、`m2approach_setup_rejected_on_0121_without_mutation`、`m2approach_real_run_freezes_placeholder_advances_through_states_and_ends_gameover_via_fixture`（真实 3D CPU 数据 + 真实场景 tick 跑到 2540 左右：断言 state1/2 进入 tick 区间、每帧位移 ≤ (650+200·dt)·dt、max_s≤650+200·dt、其它单位 HP 不动/无攻击令、MU101 `order==IDLE`、beam_shots≥1、目标阵亡、MU103 阵亡、summary 关键字段、迁移/`debug bridge` 日志在事发当刻的环形窗口中出现）。

### 6.2 默认 0111 回归（本构建，同命令去掉 `--cam-script`）
```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 3000
→ [slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=857 shots=5（exit=0）
```
| 截图 | 本次 SHA256 前 16 | 改动前基线前 16 |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA` | `E66A19EBB786A1DA` ✓ |
| `slg_0111_02_after_command.png` | `458F308AF2D39BD8` | `458F308AF2D39BD8` ✓ |
| `slg_0111_03_mid.png` | `3BA4AE06A46788A9` | `3BA4AE06A46788A9` ✓ |
| `slg_0111_04_verdict.png` | `8142111D2AAD7B32` | `8142111D2AAD7B32` ✓ |
| `slg_0111_05_finished.png` | `37434A59602673EE` | `37434A59602673EE` ✓ |
→ 默认 0x0111 的帧数/截图数/逐图哈希与改动前**完全一致**（产物目录 `_tmp\slg_shots_base_0111_final\`；日志 `_tmp\slg_base_0111_final.log`）。
`debug_m2approach_hud_line()` 在默认局返回 None → HUD 不画横幅；`step_units`/`issue_all_attack` 的新分支只在 `debug_m2approach.is_some()` 时进入。

## 7. 失败点与修正记录（真机第一轮抓到的）

1. **只调“发射那一 tick”的 `step_beam_unit` → BeamStart 之后永不 BeamHit**：
   第一版 bridge 仅在 `shots_before==0` 的状态2帧调用切片（帧 2162 出膛），后续帧不再调 → 切片的束飞行/命中计时（+1856 槽1 请求、3.0s 飞行）不推进，`MU201` 一直活着，跑满 `--max-frames 3000` 仍 `state 1`（`FAIL: 超过 --max-frames 3000 仍未完成`，exit=1，仅 10 张图）。
   **修正**：发射后只要目标仍存活就每 tick 继续调 `step_beam_unit`（推进既有切片自身计时，直到阵亡）；重跑 2540 帧 PASS。
2. **`03_near_far` 在 setup 当帧被误触发（ticks=0、dist=0）**：`m2approach_due` 只看 `state==0 && dist<=4300`，而帧 3 setup 后 `task.dist` 还是 0（首 tick 才写入）。
   **修正**：距离类条件加 `frames > 0`；重跑 03 落到 ticks=1498 dist=4296.3。
3. **并集 AABB + 固定 yaw=125° 的最小距离机位在 4000 距把两舰缩成 ~5px 小点**（03/04/05/08 近乎全黑，只有光束帧可见）：这不是规则错，是取景太远。
   **修正**：`dist ≤ 4500` 后改用 `debug_frame_m2approach_shoulder`（MU101 后 240/右 60/上 36、看向前方 90，沿 MU101→MU201 方向；相机 yaw 动态反算，不再固定 125°）；重跑 03..08 两舰同框、MU101 约 120–150px、07 光束/08 爆炸清晰。
4. **横幅被裁切**：初版 3 行字过长（第 2 行裁到“非普通”、第 3 行 telemetry 裁到“handof”）。
   **修正**：横幅带高 50→66px、4 行；第 2/3 行拆短并去重；telemetry 去掉交接/束后缀（日志/摘要里仍有）。
5. **`M1Unit.shots_fired` 会被 0x1002 切片 +1**：测试初版断言 MU101 `shots_fired==0` 失败（实际 1）。核对 `step_beam_unit` L1633 `me.shots_fired += 1` 是既有切片口径（不是 M1 占位开火）；改断言为 1 并注明。
6. **`scene.logs()` 是 LOG_MAX 环形窗口**：测试末尾再查 `debug bridge`/迁移日志已被后续 `[SLG-MOVE]` 挤出 → 改为在事件发生当刻核对并记住。
7. **流程约定仍有未证处**（不阻塞本子集）：`target+48` 第二接近条件、`+1144` 等标志位对后续系统的影响、真实 `4847C0` 普通武器链（未实现）。

## 8. 最终产物

- 二进制：`target/release/desktop.exe`，mtime `2026-12-21 19:43:00`，size `10,116,096` B，SHA256 `D1FEDE38DD1C818536F9D6279C42E742DB9C465AA3D68CA54BAD2BB5281F6F7F`（含 `--cam-script` 帮助文案的最终构建；`--debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2approach` 与默认 0111 回归均在此二进制上重跑）。
- 截图：`_tmp\slg_shots_m2approach\`（13 张：既有 5 + m2approach 8）；默认回归：`_tmp\slg_shots_base_0111_final\`（5 张）。
- 日志：`_tmp/slg_m2approach.log`（58,706 B）、`_tmp/slg_base_0111_final.log`。
- 未 commit / 未 push（工作树保留改动给 lead 集成）。

## 9. 引用辅助符号核对（补登 docs，用于 behavior_evidence traceability）

pps/desktop/src/modes/slg/move.rs 注释里引用了 4 个辅助符号（均为原生数学库等价实现说明，不是新规则入口）；此处补记只读核对，避免“文档里完全找不到”：

- `sub_433F60`：最短弧四元数辅助（伪 C 调用点如 L36181 `sub_433F60(v180,&v168,&v174,0)` 后接 `sub_4A402F(v183,v180)` 构旋转矩阵）；本轮仅在注释中说明“θ 足够小时与轴角实现等价”，并未直接调用；真实转向用 `sub_434160` 轴=normalize(F×D) 的等价公式（docs/227/229）。
- `sub_4A2A61`：向量归一化 thunk（ASM `0x004A2A61: jmp dword ptr [0x4e7304]`；伪 C 多处 `sub_4A2A61(v,v)` 归一化调用点，如 L36611/L37317）；Rust `normalize3` 用 f32 `v*(1/sqrt(v·v))` 等价实现。
- `sub_4A402F` / `sub_4A4035`：四元数/角度→旋转矩阵 thunk（ASM `0x004A402F: jmp dword ptr [0x4e7380]`，`0x004A4035` 为伪 C L119946–119971 的矩阵构造实现）；Rust `rotation_rows` 按伪 C 的分量运算顺序生成行主序矩阵。
- `sub_4A466A`：轴角→四元数 thunk（ASM `0x004A466A: jmp dword ptr [0x4e735c]`）；Rust `rotation_rows` 先归一化轴、`half=angle*0.5`、`w=cos(half), xyz=a*sin(half)` 的等价实现。
- 另：`sub_434160`（转向旋转入口）伪 C 调用点见 docs/227；Rust 以 `rotation_rows` + `rot = rot*R` 实现。以上均只用于 move.rs 数学辅助，不改变既有 FX/相机/默认局。

## 10. 主代理复核收口（2026-12-21 19:43 后）

- 代码提交 `4d0668f`（m2approach 单舰无避碰真实移动子集；docs/227 的公式落地）；remap 自 `bd84081` 52 条 52 漂移；台账重钉 `4d0668f`；`behavior_evidence` 21 passed（补本 §9 后通过）。默认 0111 旧 5 图哈希与骨架合并基线逐张一致，verify 脚本未改。
- 最终 exe 由主代理用提交后代码重建（见回复/日志）；最终 exe 上 m2approach 复跑 **exit 0，PASS GameOver frames=2540 shots=13**，默认 0111 **PASS Advance frames=857 shots=5**，`check_slg_gate.py` 8/8 PASS；详日志 `_tmp/slg_m2approach.log`。
