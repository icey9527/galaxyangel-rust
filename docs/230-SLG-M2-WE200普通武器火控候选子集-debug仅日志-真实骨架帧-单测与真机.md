# 230 — SLG M2 debug `m2approach`：WE200 普通武器火控候选子集（仅日志）——真实骨架帧 / 单测 / 真机

状态：**完成（仅 debug-tools；仅 `--cam-script m2approach` + payload 0x0111）**。未 commit/push。
默认局/其他脚本逐字节不变（见 §6.2）。规格来源：[227](227-SLG-M2真实移动与武器交接调用链只读调研-更正早期槽位误读.md)、
[231](231-SLG-M2普通武器链火控只读规格与小行星motion-NULL更正.md) 与 `reverse/ida_pseudo/GA_chs_window.c`
L83131–83855 / L82665–83129、`reverse/ida_asm/GA_chs_window.exe.asm` `sub_479090/479B50/479560`。

> **这不是完整普通武器链，也不是 1:1 每帧时序。** 只做 `489E50` 状态 1/2 的 `4847C0 → 479090
> → 479560(立即返回) → 479B50` 的**火控候选判定**并写 `[SLG-WE200]` 日志；**不生成弹体、不结算命中、
> 不扣目标 HP、不扣燃料、不触发枪口 CEffect/SE**。成功候选只写等价于 `478A80` AW 分支的
> `cooldown=0.15s`；其余 `478A80` 效果全部省略。

## 1. 一句话结论

在既有 `--cam-script m2approach` 单舰无避碰真实移动子集上，给 MU101 槽 0 的 **WE200 机关炮**接入独立的
纯火控模块：每 tick（仅 489E50 状态 1/2 动作帧且 MU201 存活）合并执行一次 `478690` 入口冷却递减 +
一次固定 MU201 目标的 `479090`；炮塔 `ou03_Turret_01`、枪口 `muzzle01_1/2` 的世界姿态来自**真实
`ou03A_frame.x` 骨架命名帧矩阵 × 本 tick 的 MU101 3D 实例世界矩阵**（`debug_unit_world_rows("MU101")`，
已在本 tick 由 `debug_set_unit_world` 同步）。输出 `[SLG-WE200]` 候选日志与 `[SLG-WE200-SUMMARY]`。
画面里既有 0x1002 光束仍是 **451E30 特殊束 debug bridge**（只用于收尾/画面），**不是 WE200 机关炮**；
横幅第 2/3 行与日志逐处分别标注。

真机（release，2026-12-21 最终构建见 §8；`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=_tmp\slg_shots_we200\m2approach`）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover \
    --cam-script m2approach --max-frames 3000
→ exit 0；[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=2540 shots=13
→ [SLG-WE200] 候选 187 次，would_fire 51 次（barrel0 25 / barrel1 26）；rejected range=38 / angle=98
```

## 2. 改动文件（未 commit / 未 push）

| 文件 | 内容 |
|---|---|
| `apps/desktop/src/modes/slg/weapon.rs`（新，仅 debug-tools） | 纯模块：WE200 常数、行主序矩阵/帧姿态、`SkeletonFrames`、`solve_lead_aim`、`WeaponFireControl`（cooldown/preheat/timers[2]/rng_index/aim）、`WeaponTickInputs`/`WeaponTick`/`BarrelCandidate`/`WeaponStats`、32 项类选择表与 `class_selector_for_code`；15 个单测 |
| `apps/desktop/src/modes/slg/mod.rs` | `#[cfg(feature="debug-tools")] #[path="weapon.rs"] mod weapon;`（+注释） |
| `apps/desktop/src/modes/slg/scene.rs` | `M2ApproachWeapon` 运行时 + `M2ApproachDemo.weapon`；`m2approach_build_weapon`（只读 Assets 读 `ou03A_frame.x`，fmt-x `parse_xof+extract_frame_worlds`）；`m2approach_unit_world_rows` 兜底；`debug_m2approach_setup` 建运行时并打印 setup 行；`debug_m2approach_step` 在状态 1/2 驱动（日志）；快照加 8 个 `we200_*` 字段；`debug_m2approach_summary` 追加 `[SLG-WE200-SUMMARY]`；横幅日志/桥日志措辞分别标注 WE200 vs 0x1002 bridge |
| `apps/desktop/src/modes/slg/render.rs` | m2approach debug 横幅 4 行→5 行（高 66→84px）：WE200=仅日志候选 / 画面光束=既有 0x1002 特殊束 debug bridge，非 WE200 机关炮 / 省略项/子集范围；默认局仍一像素不画 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | +1 场景级真数据整局测试 `m2approach_we200_fire_candidates_log_real_frames_rhythm_without_hp_or_fuel_cost` |
| `apps/desktop/src/modes/debug/slg.rs` | `approach_snap()` 测试夹具补 8 个新快照字段默认值（无行为改动） |
| `docs/230-...md`（本文） | 规格/证据/近似/测试/真机/限制 |

不改 `fmt-x`、不改 `verify` 脚本、不新增 `InputEvent` 站点、不新增 `--debug` / `--cam-script` 参数。

## 3. 规格与实现（`weapon.rs`）

### 3.1 WE200 真值常数（WE# / weapon+offset）

| 项 | 值 | 来源/备注 |
|---|---|---|
| 槽 / 武器 | slot 0 / WE200 机关炮（`Wepon1.idx` 段 WE200） | UN1002 4 个武器实例之一 |
| `weapon+56` 管数 | 2 | muzzle01_1、muzzle01_2 |
| `weapon+52` 逐管错峰 | 0.1 s | 重装 `timer[i]=i*0.1` |
| `weapon+148` 兵种掩码 | 0x1C | WE200 #100..#102 = CL11/CL12/CL13 → 4\|8\|16 |
| `weapon+168` 成功冷却 | 0.15 s | 478A80 AW 分支 `cooldown=weapon+168` |
| `weapon+180` 每发燃料 | 5 | **只读**，本子集不扣 |
| `weapon+172` 威力 | 300 | 只读元数据 |
| `weapon+184` 弹速 | 2000 | 提前量二分用 |
| `weapon+216` 提前量上界 | 3.0 s | 二分 `t∈[0,3.0]` |
| `weapon+152` 瞄准容差 | 4° = 0.06981317 rad | WE#10 |
| `weapon+156` 散布半角 | 2° = 0.034906585 rad | WE#30；实际采样角 `(0.5−(byte+1)/256)*2° ∈ (−1°,+1°)` |
| `weapon+160/+164` 射程 | 3500 / 300 | 含端点 |
| `weapon+388[i]` 计时初值/哨兵 | **95000.0f32** | ASM `0x0047952E: mov dword ptr [ecx],0x47b98c00`；伪 C `1203342336` 是 IDA 取整，**以 ASM 为准**，`0x47B98C00==95000.0f32` 有单测锁位 |
| `weapon+324` 初值 | 0.0 | `478690` 入口每帧 `max(0, −dt)` |
| `weapon+384` 初值 | 0.0 | 一份/武器，不按管 |
| `weapon+52` 递减/到期阈值 | `<90000` 才减；`<1e-4` 到期 | ASM `0x4d5728`/`0x4d4728`；到期先写 95000 哨兵再调 479B50 |
| MU101 炮塔角速度 `+24` | 全 0 | `479560` 入口 `fabs(+24)<=1e-4` 立即返回；不旋转/不写 `+224` |

### 3.2 每 tick 顺序（`WeaponFireControl::tick`，**合并模型**）

```
[合并 tick 入口 —— 原版属 478690 首段]
cooldown = max(0, cooldown − dt)                      // 所有武器含禁用；本子集只此一次

[479090，固定 MU201 目标，一次]
aim = solve_lead_aim(target.pos, target.speed, target.forward, turret.pos, 2000, 3.0)
      // t∈[0,3.0] 二分 10 次：err = norm(target.pos+target.forward*(target.speed*t) − turretPos) − 2000*t
      // |err|<=1 早停；err>=−1 → lo=mid；否则 hi=(hi+lo)*0.5；存 aim（+372..380）
      // 静态目标 speed=0 → aim==target.pos（仍走 10 次公式）；本真机 lead_t≈1.98s（射程 3900 级）
479560：MU101 +24=0 → 立即返回（不转炮塔）
门：ctx+448/452 暂停→不加预热不重装（但计时表照跑）
    preheat += dt；<0.1 → 本 tick 不重装
    >=0.1 → 先 preheat -= 0.1（**冷却门失败也照扣**，ASM 0x479465）→ cooldown<=1e-4 →
           (选择表[target+436] & 0x1C)!=0 → 管数>0 → 全过才重装：timer[i] = i*0.1（WE200→[0.0,0.1]）
计时表（无论是否重装）：
    for i in 0..2:
        if timer[i] < 90000: timer[i] -= dt
        if timer[i] < 1e-4:
            timer[i] = 95000.0
            cand = evaluate_candidate(i)      // 479B50
            if cand.would_fire: cooldown = 0.15   // 仅 478A80 的冷却写；其余省略
```

`evaluate_candidate`（479B50）：外层门（`target+1192>0`、`owner_type∉{0x1001,0x1005}`、`weapon+64!=ctx+24`；
夹具恒通过）→ 射程门 `300<=dist(turretPos,targetPos)<=3500`（**用炮塔帧位置与 target.pos，不是 aim**）→
取本管 muzzle 姿态 `muzzlePos=M[12..14]`、`fwd=M[8..10]`、`up=M[4..6]` →
`dirRaw=normalize(aim−muzzlePos)`；`θ=acos(clamp(dot(fwd,dirRaw),−1,1))`（**散布前**）→
散布（确定性替代样本，见 §3.4）→ `θ<=4°` 则 `would_fire=true`，否则 `reject=angle`。

### 3.3 真实骨架帧与单位世界变换

* `ou03A.mox` 的 `[Mesh] #Frame = ou03A_frame.x`、`#Mesh = ou03A_0.x`（只读解包到内存/`_tmp` 检查，未改 `D:\ga\Dat`）。
* `fmt_x::parse_xof` + `fmt_x::extract_frame_worlds` 取 `ou03A_frame.x` 的**21 个命名帧**（`XFrameWorld.name/matrix`
  已是公开 API；未改 fmt-x）。`SkeletonFrames::from_x_bytes` 去首尾空白建查找表，setup 校验 `ou03_Turret_01`、
  `muzzle01_1`、`muzzle01_2` 存在；缺失则 `[SLG-WE200] 未启用：…`，不产生候选。
* 实测局部世界矩阵（骨架/单位空间，行主序，行向量约定 `p'=p·M`）：

| 帧 | 位置 `M[12..14]` | 前向 `M[8..10]`（行2） | 上向 `M[4..6]`（行1） |
|---|---|---|---|
| `ou03_Turret_01` | `(0, −6.45, 0.30)` | `(0,0,1)` | `(0,1,0)` |
| `muzzle01_1` | `(+8.175, −6.45, 0.30)` | `(0,0,1)` | `(0,1,0)` |
| `muzzle01_2` | `(−8.175, −6.45, 0.30)` | `(0,0,1)` | `(0,1,0)` |

  同文件还有 `ou03_Turret_02..04`、`muzzle02_*`/`muzzle03_*`/`muzzle04_*`、`ou03_nozzle_01/02`、`ou03_Ring`、
  `ou03_Claw_01/02`、`ou03`、`ou03_Root_01`、`SCENE_ROOT` 等；本子集只用槽 0 的 3 个。
* 世界姿态 = `frame_world_pose(local, unit_world)`：`local · unit_world`（行主序 4×4 相乘），位置/前向/上向取
  乘积矩阵的第 3/2/1 行——与 479B50 的 `GetFrameWorldMatrix(...)` 取 `out[12..14]/out[8..10]/out[4..6]` 一致。
* `unit_world` 每 tick 取 `self.real3d.debug_unit_world_rows("MU101")`（**本 tick 已 `debug_set_unit_world` 的真实
  3D 实例矩阵**，含移动位置与旋转）；读不到才用 `MotionUnitState.rot/pos` 组行主序矩阵兜底。用 GA002 初值
  `P=(2800,600,−6800)`、`R` 见 docs/229 §3.1 验证：turret=(2799.979,593.55,−6800.299)、
  muzzle01_1=(2791.824,593.55,−6799.729)、muzzle01_2=(2808.134,593.55,−6800.871)；fwd=单位 F=(−0.069757,0,−0.997564)、
  up=(0,1,0)。两管分居单位 x 两侧且距单位原点 ~10.45——**不是**机体原点/机体朝向（单测证明两种 θ 不同）。
* 真机首个驱动帧 f=1527：`turret=(-8402.331,593.550,3284.801)`、`muzzle0=(-8396.744,593.550,3290.768)`、
  `muzzle1=(-8407.919,593.550,3278.833)`、`aim=(-11300,600,6000)`；与单位世界 `pos=(-8402.112,600,3284.596)` 同步。

### 3.4 兵种掩码映射与散布近似（明确标注）

* **兵种掩码**：479090 开头 ASM 在栈上建 32 项 `v44` 表：`v44[0]=0,v44[1]=1,v44[2]=2,v44[17]=4,v44[18]=8,
  v44[19]=16`（其余 0）；检查 `(v44[target+436] & weapon+148) != 0`。WE200 #100..#102 = `CL11/CL12/CL13`，
  `weapon+148=0x1C=4|8|16`。本模块按 `class_selector_for_code("CL11")=17 → bit 4`、CL12→18→8、CL13→19→16，
  MU201（UN2107 `#4=CL11`）→ `4 & 0x1C = 4` 通过。`target+436` 在 47A6C0 读描述符 a4+6（WORD），本轮没有
  再追它的原始数值，只按上述**已被调研确认的位值语义**（docs/231：class11→bit2=4）参数化为选择表索引并在日志
  标明 `选择表索引 17→位值 4`；未映射的类码→`[SLG-WE200] 未启用`（不会乱通过）。
* **散布（近似，非原版 RNG 序列）**：原版 479B50 走 `ctx+508=(ctx+508+1)&0xFFF` 两次，读 `ctx+504` 表**同一最终
  index** 的 byte，`s=(0.5−(byte+1)/256)*weapon+156`，`4A4145(R,s,s,0)` 构旋转矩阵、`4A2D84` 旋转 `dirRaw`；
  **即使 θ 被容差拒绝也已消耗 RNG**。本模块照搬“两次自增 → 同一 byte → s,s”的结构与取值域（±1°），但
  `ctx+504` 表 byte 由 `WeaponFireControl::substitute_rng_byte(index)`（固定 LCG 型确定性替代）给出，`ctx+508`
  初值取 0；旋转用“绕 muzzle up 转 s、再绕右轴转 s”的 Rodrigues 近似（原版 `4A4145/4A2D84` 轴序未逐位复刻）。
  **不复现原版进程 RNG/随机表序列**；`fire_dir` 只作日志/候选方向，不生成弹体/命中。
* **提前量**：`solve_lead_aim` 按 f32 顺序逐行照伪 C（`v23=(hi+lo)*0.5`、`s=v23*speed`、`aim=pos+fwd*s`、
  `err=dist−v23*bullet`）；静态目标仍走 10 次二分（`aim=pos`）。真实首帧 `lead_t=1.9834s`（3990 级距离）。

### 3.5 与完整原版 / 1:1 的偏差（必须一起读）

1. **省略 `478690` 自动索敌全分支、已记录目标分支**；只保留其入口 `cooldown=max(0,−dt)`。
2. **同帧只调用一次 479090**：原版 `489E50` 状态 1/2 每帧 `4847C0→479090`，随后 `47EAA0` 尾部 `478690`
   对已记录目标（有效且 `dist∈[300,3500]`）还会再调一次 → **原版同帧可有两次**。本合并 tick 不是 1:1 每帧时序。
3. **帧内先后不同**：原版 `4847C0` 在 `455C20` 移动前，`478690` 在移动/同步后；本模块把合并 tick 放在移动 +
   3D 世界矩阵同步之后，用**本 tick 当前**的世界矩阵/位置。预热、计时、冷却的数值语义照 ASM，但同一帧内的
   “两轴/两次调用”无法由此复刻。
4. **省略 `478A80` 的其余效果**：燃料 −5（`unit+548`）、`+68/+72` RNG 分支、`4838F0`/`owner+1444|=4`、
   枪口 CEffect（`SLG_EFFECT_MUZZLE_SmallShell000`）、开火 SE（`SLGSE_fire04_`）、`4915E0` 弹体分配、
   `4751E0` 命中/伤害/命中 CEffect/SE 全部未做。成功候选只写 `cooldown=0.15s`。
5. **`479560` 只做 MU101 的立即返回**（`+24=0`）；非零炮塔角速度/限位/`+224` 未实现。
6. **`479B50` 外层门**（`target+1192>0`、`owner_type∉{0x1001,0x1005}`、`weapon+64!=ctx+24`）作为输入标志，
   夹具恒通过（`rejected_outer=0`）；`ctx+448/452` 暂停门在夹具恒 false。`479090` 的非提前量分支不适用 WE200。
7. **散布为确定性替代近似**（见 §3.4）；**MU201 静止** `speed=0`，提前量公式仍执行但 `aim=pos`。
8. **每管计时离散化**：`timer[1]=0.1` 在重装同一 tick 就减一次 dt；60fps 下 barrel1 在重装 tick 后约 **5 帧
   （0.0833s）** 到期（名义 0.1s 的错峰用离散步进体现），不是精确 0.1s 墙钟。重装当 tick 立即到期 barrel0。
9. **不完整武器链**：MU101 其余 3 个槽（WE201×2、WE202×1）与所有其他单位武器均未实现；默认局 M1 占位不变。

## 4. 场景接线与日志

* **只在 m2approach**：`debug_m2approach_setup()` 在既有 au 真值/任务建立后调用 `m2approach_build_weapon`
  （使用 `self.units[target_idx].class_code`）；`debug_m2approach.is_some()` 之外不执行任何新代码路径；
  默认 0111 无 `[SLG-WE200]` 行、无横幅、无新快照字段变化（全 0/false）。
* **驱动条件**：`step.action == TurnAndThrottle(MoveMode::Spare)`（状态 1）或 `FullThrottle`（状态 2）且
  `self.units[target_idx].alive` → 调用一次 `fc.tick(&inputs, dt)`。状态 0（`Normal` 动作）不驱动；迁移当帧按
  **实际执行的动作**（旧状态）驱动；MU201 阵亡后 `alive=false` → 不再驱动，只记一次停止行。目标死后的 tick 计入
  `skipped_target_invalid_ticks`，不推进火控状态。
* **世界矩阵**：每 tick 在 `debug_set_unit_world("MU101", rot, pos)` 与相机更新之后读取
  `debug_unit_world_rows("MU101")`；`turret_world = ou03_Turret_01_local · unit_world`，两 muzzle 同理。
  目标用 `demo.target_pos`（au ENEMY01 静止）与 `demo.target_forward`，`speed=0`。
* **日志（stdout 与 `scene.logs()` 同文）**：
  * `[SLG-WE200] setup：…`（真实骨架 21 帧、turret/muzzle 存在、CL11→17→4 & 0x1C、初值、仅日志声明、近似声明）。
  * `[SLG-WE200 t=..s f=.. state=1|2 TRANSITION|ATTACK-RUN dist=..] 首次驱动（仅日志候选）：…`（含当前单位世界
    pos/F、turret/muzzle 世界坐标、aim、lead_t、初值状态、不扣血/不扣燃料声明）。
  * **每个 479B50 候选一行**（约百行，不刷屏）：
    ```
    [SLG-WE200 t=26.19s f=1579 state=1 TRANSITION dist=3492.46] slot=0 barrel=1 θ=0.1835° tol=4.0000° would_fire=true reject=none | muzzlePos=(-8763.233,593.550,3611.557) aim=(-11300.000,600.000,6000.000) range=3484.22 | cooldown=0.1500 (cd_eval=0.0000) preheat=0.0833 timer=95000.0（到期哨兵） timers=[95000.000,95000.000] | dirRaw=(...) fireDir≈(...) spread=±...°（确定性近似样本，非原版 RNG 序列） | 仅火控候选：未生成弹体/未结算命中/不扣血/不扣燃料（WE200 机关炮，不是画面 0x1002 光束）
    ```
  * `[… ] 周期汇总（每 30 驱动 tick）`：门阻塞 tick 数（preheat_ticks/cooldown_gates/class_gates/barrel_gates/
    paused_ticks）、候选 attempts/would_fire/barrel0/1/rejected(range/angle/outer)、当前冷却/预热/timers/fuel/坐标。
  * `[… ] 停止驱动：MU201 alive=false…`（一次）。
  * 结束时 `[SLG-WE200-SUMMARY] …`（由 `debug_m2approach_summary()` 追加在 `[SLG-MOVE-SUMMARY]` 之后）。
* **横幅（render.rs）**：4→5 行（高 66→84px）：第 2 行 `WE200火控=仅日志候选（未生成弹体/未结算命中/不扣血/不扣燃料；
  散布为确定性近似）`；第 3 行 `画面光束=0x1002特殊束debug bridge(451E30)，非WE200机关炮；状态2动作帧显式触发一次`；
  第 4 行说明省略项与“WE200固定目标子集仅状态1/2驱动”。横幅第 1 行、setup 日志标题与旧测试子串保持兼容。
* 既有 `debug bridge` 日志保留“debug bridge”“非普通武器链”字样，并追加“画面里的光束来自既有 451E30 特殊束
  debug bridge，不是 WE200 机关炮；WE200 输出仅 `[SLG-WE200]` 日志候选”。

## 5. 单测与回归

| 命令（offline） | 结果 |
|---|---|
| `cargo test -p desktop --bin desktop --offline modes::slg` | **128 passed / 0 failed**（原 112 + `weapon.rs` 15 + 场景 1；~7s） |
| `cargo test -p desktop --bin desktop --offline modes::debug::slg` | **13 passed / 0 failed**（未改测试行为，仅 `approach_snap()` 补字段） |
| `cargo test -p fmt-x --offline` | **37 passed**（4+9+17+7；未改 fmt-x，不回归） |
| `cargo check -p desktop --bin desktop --offline` | exit 0 |
| `cargo check -p desktop --bin desktop --offline --no-default-features` | exit 0（新模块全部 cfg 掉） |

### 5.1 `weapon.rs` 15 个单测（要点）

1. `cooldown_decays_each_tick_and_clamps_at_zero` — `max(0,cd−dt)`、1/60 与夹 0；射程外候选被拒不写冷却。
2. `preheat_gate_requires_accumulated_0_1s_and_consumes_it` — 0.05+0.05 达标并 `-=0.1`；1/60 第 6 帧首次到节拍；
   前 5 tick 不重装、timers 保持 [95000,95000]。
3. `reload_sets_timers_0_and_0_1_and_barrel0_triggers_first` — 门全过重装；当 tick 仅 barrel0 到期并写哨兵；
   `timers_after=[95000, 0.1−dt]`；barrel1 在重装后**第 5 个 tick**（=5/60≈0.0833s；名义 0.1s）到期。
4. `reload_timer_nominal_stagger_is_0_1_and_sentinel_95000_from_asm` — `95000.0f32.to_bits()==0x47B98C00`、
   `WE200_FIRE_INTERVAL==0.1`、重装后同 tick `timers[1]=0.1−dt`。
5. `success_sets_cooldown_0_15_and_double_gate_blocks_next_preheat_tick` — 成功候选 → `cooldown=0.15`；
   60fps 候选 `(tick,barrel)`：`(0,0),(5,1),(18,0),(23,1),(36,0),(41,1),(54,0),(59,1)`；冷却门 tick
   `[6,12,24,30,42,48,60]`；重装 tick `[0,18,36,54]`（18 tick=0.3s/2 发 → 平均 0.15s/发）；被拒候选不写冷却。
6. `range_gate_is_inclusive_300_to_3500` — 299 拒/300 过/3500 过/3500.5 拒；成功写 0.15、拒绝保持 0。
7. `angle_gate_uses_pre_spread_theta_4deg_and_spread_is_2deg_deterministic_approx` — 容差 4°=0.06981317、
   半角 2°=0.034906585；θ≈3.9° 过/4.1° 拒；两轴同 byte `s,s`、|s|≤1°、`fire_dir` 与 `dir_raw` 夹角≤2°、
   同状态可复现；未到期不消耗 RNG 索引。
8. `aim_lead_static_is_target_pos_and_moving_target_uses_bisection_formula` — 静态 aim==pos；移动目标
   `aim=pos+F·speed·t`、`err≤1`；t 约 1.52s；远目标 t 贴上界 3.0 不 panic。
9. `class_mask_table_and_mu201_cl11_to_bit_4_pass` — 表 [17]=4/[18]=8/[19]=16；CL11→17→4；`4&0x1C` 通过；
   其他类拒；冷却门优先于掩码门；掩码不过不重装无候选。
10. `paused_flags_skip_preheat_and_reload_but_shoot_armed_timers` — 暂停不预热不重装，已武装计时器照常到期。
11. `outer_gate_failures_are_counted_and_do_not_set_cooldown` — `target_1192=false`/0x1001/0x1005/`special_weapon64`
    → `OuterGate` 且不写冷却（外层先于射程门）。
12. `stats_record_counts_are_separated_between_gate_ticks_and_candidates` — 40 tick 射程外：driven=40、
    reloads=7、would_fire=0、rejected_range=attempts、无冷却门。
13. `mat4_row_major_multiply_and_pose_rows` — 平移矩阵、绕 Y 90° 行向量乘法、姿态取行 3/2/1。
14. `real_ou03a_frame_x_has_turret_and_muzzles_with_reasonable_local_matrices` — **真资产**读 `ou03A_frame.x`：
    21 命名帧、Turret_01/muzzle01_1/2 存在，局部位置 `(0,−6.45,0.3)`/`(±8.175,−6.45,0.3)`、fwd `(0,0,1)`、up `(0,1,0)`。
15. `real_ou03a_frames_times_ga002_unit_world_give_world_muzzles_not_unit_origin` — 真资产 + GA002 单位世界矩阵：
    turret/muzzle 世界坐标≈(2799.979,593.55,−6800.299)/(2791.824,593.55,−6799.729)/(2808.134,593.55,−6800.871)；
    两管分居 unit x 两侧、距原点>5；fwd 随单位旋转；真实 muzzle θ 与“机体原点/朝向”算出的 θ 不同。

（真实资产测试在打不开 `Assets::open_default()`/读不到文件时按仓内约定打印跳过；本机可开，均实际执行。）

### 5.2 场景级真数据整局测试（`m2approach_we200_fire_candidates_log_real_frames_rhythm_without_hp_or_fuel_cost`）

真实 0x0111 表/3D CPU 数据 + `scene.tick(1/60)` 跑到 GameOver（约 2541 tick，~4s）：
`would_fire=51, candidates=187, rejected_range=38, rejected_angle=98, barrels=[25,26]`；首个候选 f=1532（射程拒）；
首个 would_fire f=1579（barrel1，θ=0.18°，state1）；首个 b0 f=1592；b0→b1=5 帧、b1→下一轮 b0=13 帧、每轮 b0→b0=18 帧；
最终 fuel=8055（与无 WE200 的既有真机一致）。逐 tick 断言：
* 状态 0 不驱动（驱动 tick 后 `task_state∈{1,2}`、`!task_done`）；目标阵亡后不再驱动。
* **每个 would_fire 成立当刻**（且 0x1002 bridge 未发射、`beam_shots==0`）：MU201/MU103/MU101 HP 全部不变、
  MU101 fuel 只允许 0 或 15（移动 odometer；绝不出现 −5×would_fire）、`shots_fired` 不变、MU201 仍存活。
* 行数 == 快照候选数：每行含 `slot=0 barrel=`/`θ=`/`tol=`/`would_fire=`/`reject=`/`muzzlePos=`/`aim=`/`range=`/
  `cooldown=`/`preheat=`/`timer=`/`timers=[`/`state=1|2`/"仅火控候选：未生成弹体/未结算命中/不扣血/不扣燃料"/
  "WE200 机关炮，不是画面 0x1002 光束"；`would_fire=true` 行 θ≤4° 且 range∈[300,3500]；
  `reject=angle` 行 θ>170°（只在穿过目标后）、range 在射程内；`reject=range` 行 range 越界。
* 最终：快照 `candidates == would_fire + rejected_range + rejected_angle`（outer=0）；barrel0/1 差 ≤1；
  MU201 HP=0 且 `shots_fired=1`（仅 0x1002 bridge）；摘要包含 `[SLG-WE200-SUMMARY]`、计数、`初始 timers=[95000.00,95000.00]`、
  `cooldown=0.0000`、骨架/类码/近似/不扣血不扣燃料/“不是WE200机关炮”。

## 6. 真机实测（release）

### 6.1 m2approach（带 WE200 候选日志）

命令（`GA_SAVE_DIR=D:\ga`，新目录 `GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_we200\m2approach`）：
```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover \
    --cam-script m2approach --max-frames 3000
```
结果：**exit 0**；`[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=2540 shots=13`；13 张 PNG（既有 5 + m2approach 8）。
日志 `_tmp\_slg_we200_m2approach.log`（UTF-8）。摘要原文（节选，ASCII/中文原样）：
```
[SLG-WE200-SUMMARY] m2approach：槽0 WE200 火控候选子集（仅日志；未生成弹体/未结算命中/不扣血/不扣燃料；非完整普通武器链、非 1:1 每帧时序）：
driven_ticks=878(state1=456,state2=422,skipped_target_invalid_ticks=97) reloads=94；
门阻塞 preheat_ticks=732 cooldown_gates=52 class_gates=0 barrel_gates=0 paused_ticks=0；
候选 attempts=187 would_fire=51(barrel0=25,barrel1=26) rejected(range=38,angle=98,outer=0)；
首个候选 f=Some(1532) 首个would_fire f=Some(1579) 最后would_fire f=Some(2029)；
初始 timers=[95000.00,95000.00] cooldown=0.0000 preheat=0.0000 fuel=10000（只读）→
最终 timers=[95000.000,0.050] cooldown=0.0000 preheat=0.0333 fuel=8055（只读；变化仅来自移动与0x1002 debug bridge，不来自WE200）；
骨架=ou03A_frame.x（21 个命名帧；turret=ou03_Turret_01 muzzle=muzzle01_1/muzzle01_2；局部帧×MU101当前3D实例世界矩阵）；
目标 CL11→选择表索引17→位值4 & mask 0x1C；省略478690自动索敌全分支/已记录目标分支/同帧第二次479090；
合并tick=入口冷却递减+固定MU201目标一次479090（在移动/3D世界矩阵同步后调用，未复刻原版帧内先后）；
preheat冷却门失败也消耗0.1节拍；60fps离散下 timer[1]=0.1 同tick已减dt → 次管约5帧(0.083s)后到期，每轮两发后需0.3s再重装（平均0.15s/发）；
散布=确定性替代样本（ctx+508 两次自增结构照搬；非原版进程RNG/ctx+504随机表序列）；未生成弹体/未结算命中/不扣血/不扣燃料/未触发枪口CEffect/SE；
画面光束=既有0x1002特殊束debug bridge（451E30），不是WE200机关炮
```

时间线/证据：

| 事件 | 帧 / 时刻 | 日志证据 |
|---|---|---|
| setup | f=0（setup 在 frame 3 之前） | `[SLG-WE200] setup`：ou03A_frame.x 21 命名帧、Turret_01/muzzle01_1/muzzle01_2 存在、CL11→17→4 & 0x1C=4、初值 timers [95000,95000] cooldown 0 preheat 0 fuel 10000 |
| state0→1 | f=1526 t=25.31s | 仍由既有 `[SLG-DEMO]`/`[SLG-MOVE]`；WE200 尚未驱动（state0 动作） |
| 首次驱动 | f=1527 t=25.32s | `state=1 TRANSITION dist=3982.13`；turret=(-8402.331,593.550,3284.801) muzzle0=(-8396.744,593.550,3290.768) muzzle1=(-8407.919,593.550,3278.833) aim=(-11300,600,6000) lead_t=1.9834s |
| 首个候选（range 拒） | f=1532 t=25.41s | barrel0 θ=0.1312° tol=4.0000° would_fire=false reject=range；muzzlePos=(-8435.675,593.550,3327.222) range=3917.67 |
| **首个 would_fire** | **f=1579 t=26.19s state=1 dist=3492.46** | **barrel1 θ=0.1835° would_fire=true reject=none；muzzlePos=(-8763.233,593.550,3611.557) aim=(-11300,600,6000) range=3484.22；cooldown=0.1500 preheat=0.0833 timer=95000.0（到期哨兵）** |
| 稳定轮次 | f=1592 起 | `b0@1592 → b1@1597 → b0@1610 → b1@1615 → …`；间隔 **13,5,13,5,…** 帧（b1→下轮 b0 13 帧；b0→b1 5 帧；每轮 b0→b0 18 帧=0.3s/2 发→平均 0.15s/发） |
| 进入 state2 | f=1982 t=32.91s | 既有迁移日志；之后 489E50 动作 FullThrottle 仍驱动 |
| 最后 would_fire | f=2029 t=33.69s state=2 dist=419.62 | barrel1 θ=1.4862° would_fire=true range=410.15 cooldown=0.1500 |
| 穿过目标后 | ~f=2071 起 | θ≈179.8° → reject=angle（全部 angle 拒绝都在穿过后；共 98 次）；范围随后 >3500 → reject=range（共 38 次） |
| 0x1002 debug bridge 发射 | f=2162 t=35.91s | 既有 `[SLG-DEMO]` bridge 日志（注明不是 WE200 机关炮）；WE200 不发射/不伤害 |
| 目标阵亡→停止驱动 | f=2405 t=39.96s | `[SLG-WE200 t=39.96s f=2405] 停止驱动：MU201 alive=false…此前 driven_ticks=878 reloads=94 candidates=187 would_fire=51(barrel0=25,barrel1=26) rejected(range=38,angle=98,outer=0) …` |
| 结束 | frames=2540 shots=13 | PASS GameOver；`MU101.shots_fired=1`（仅 0x1002 bridge 口径） |

* **would_fire=51 次**（barrel0=25 / barrel1=26）；187 个 479B50 候选行可逐条从日志核对 θ/容差/cooldown/preheat/timer/
  muzzlePos/aim/would_fire。事件帧序列：`1579(b1), 1592(b0), 1597(b1), 1610(b0), 1615(b1), …, 2029(b1)`，间隔严格
  `13,5,13,5,…`（详见 §6.4 原始行）。
* **启动相位**：首个 would_fire 是 barrel1，不是 barrel0——进入 3500 射程前 cooldown=0 的重复重装覆盖了 timer[1]；
  预热节拍偶发延迟 1 帧时 barrel1 的 timer=0.1 在无重装帧到期。它成功后 cooldown=0.15，稳定成对 `(b0,b1)`。
  这不是造假：候选帧/桶均来自上述真实代码顺序。纯模块单测从 `preheat=0.099` 起跑给的是理想首轮 b0 的序列
  `b0@0,b1@5,b0@18,b1@23,…`（同一规律，只是相位差）。
* **真机与场景级 CPU 测试计数一致**：would_fire 51 / candidates 187 / range 38 / angle 98 / barrels [25,26] /
  driven 878 / reloads 94 / 最终 timers [95000,0.050] / fuel 8055 / 首个候选 1532 / 首个 would_fire 1579 / 最后 2029。

### 6.2 默认 0111 回归（同命令去掉 `--cam-script`，`GA_SHOT_DIR=_tmp\slg_shots_we200\base0111`）

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --max-frames 3000
→ exit 0；[slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=857 shots=5
→ 日志中 [SLG-WE200 计数 = 0
```
| 截图 | 本次 SHA256 前 16 | 改动前基线前 16 |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA` | `E66A19EBB786A1DA` ✓ |
| `slg_0111_02_after_command.png` | `458F308AF2D39BD8` | `458F308AF2D39BD8` ✓ |
| `slg_0111_03_mid.png` | `3BA4AE06A46788A9` | `3BA4AE06A46788A9` ✓ |
| `slg_0111_04_verdict.png` | `8142111D2AAD7B32` | `8142111D2AAD7B32` ✓ |
| `slg_0111_05_finished.png` | `37434A59602673EE` | `37434A59602673EE` ✓ |

默认 0x0111 帧数/截图数/逐图哈希与改动前完全一致。

### 6.3 m2approach 截图（`_tmp\slg_shots_we200\m2approach`，13 张；人工目检 `read_image`）

* `01_start`：5 行 debug 横幅完整无裁切（首版 4→5 行时第 2/3 行曾裁到“非原版 RNG）”“一次”→ 已缩短并复核）；
  第 2 行明确 `WE200火控=仅日志候选（未生成弹体/未结算命中/不扣血/不扣燃料；散布为确定性近似）`；
  第 3 行明确 `画面光束=0x1002特殊束debug bridge(451E30)，非WE200机关炮；状态2动作帧显式触发一次`；
  MU101/MU201 在过肩取景下清晰同框。
* `07_bridge_beam`：可见 0x1002 光束（既有 debug bridge 画面）；横幅仍标 WE200 仅日志。
* `08_target_killed`：MU201 击毁爆炸为既有 0x1002 切片结果；WE200 未参与伤害。
* 截图哈希（SHA256 前 16，本轮最终构建，均 640×480、1,229,438 B）：

| 文件（`_tmp\slg_shots_we200\m2approach\`） | SHA256 前 16 |
|---|---|
| `slg_0111_m2approach_01_start.png` | `31D0AA4DAC3917F2` |
| `slg_0111_m2approach_02_approach_mid.png` | `3BAA5F88F5F46532` |
| `slg_0111_m2approach_03_near_far.png` | `4FF543F8766C8559` |
| `slg_0111_m2approach_04_state1.png` | `3A00EA51A31D66D5` |
| `slg_0111_m2approach_05_mid_spare.png` | `36AAAB0ACE81FD6A` |
| `slg_0111_m2approach_06_state2.png` | `4FD98BA0C3BB0EF6` |
| `slg_0111_m2approach_07_bridge_beam.png` | `23C3F0BD8689A10C` |
| `slg_0111_m2approach_08_target_killed.png` | `621CC8303D3568FF` |
| `slg_0111_01_waiting.png`（本脚本下受取景/移动影响，与默认局不同属正常） | `E66A19EBB786A1DA` |
| `slg_0111_02_after_command.png` | `DBA129AC09846C62` |
| `slg_0111_03_mid.png` | `20EA08B2933210DE` |
| `slg_0111_04_verdict.png` | `AD3768E6EBDE43AD` |
| `slg_0111_05_finished.png` | `8678FF21431A60DD` |

## 7. 失败点/限制（如实）

* 旧 0x1002 光束与 WE200 同屏时，**画面光束只属 0x1002 特殊束 debug bridge**；WE200 无任何可见/可听输出。
* MU201 最终 HP=0 / fuel=8055 完全来自既有 0x1002 bridge 与移动（fuel 变化与 docs/229 相同；若 WE200 扣 5/发，
  51 发会少 255 → 不会是 8055）。
* 角度拒绝 98 次全是 MU101 全速直飞穿过 MU201 后目标落到背后（θ≈179.8°）；状态 2 的 47E0B0 不转向，故这是真实
  几何结果，不是门放宽/调 dt。
* 未做：完整 478690 自动索敌/已记录目标二次 479090；478A80 其余效果；748B CShot 飞行/碰撞；4751E0 伤害；
  muzzle/hit CEffect/SE；原版进程 RNG 表序列；WE201/WE202 与默认局真实武器链。
* `target+436` 原始描述符数值未重新逐字节验证；本模块以调研确认的 CL11→4 位值语义 + 32 项选择表索引 17 参数化。
* 真机帧时间由引擎决定；场景级测试用固定 `dt=1/60`。真机节奏与测试计数一致，但墙钟时刻/帧号以真机日志为准。

## 8. 最终产物（本轮，未 commit/push）

* `target/release/desktop.exe`：mtime **2026-12-21 21:01:35**，size **10,136,576** B，
  SHA256 **`9CFE4AEFAB5FB1C617B84F367E74ADC4DE94C38872A76F5574B2DD20B72C5256`**
  （最终重建后重跑 m2approach 与默认 0111，两者均 PASS；`tools/build_release.ps1` 报“二进制比最后一次改动新”）。
* 日志：`_tmp\_slg_we200_m2approach.log`、`_tmp\_slg_we200_base0111.log`、`_tmp\_we200_scene_test.log`、
  `_tmp\_we200_build_release.log`；截图：`_tmp\slg_shots_we200\m2approach\`（13 张）、`_tmp\slg_shots_we200\base0111\`（5 张）。
* 未 commit/push（工作区改动 6 个跟踪文件 + 新增 `weapon.rs` + 本文；docs/231 为主代理调研文档，非本代理改动）。
