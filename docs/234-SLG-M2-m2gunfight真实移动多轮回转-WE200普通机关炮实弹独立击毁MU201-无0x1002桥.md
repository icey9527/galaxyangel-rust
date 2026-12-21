# 234 — SLG M2 `m2gunfight`：真实移动子集多轮回转 + WE200 普通机关炮实弹子集独立击毁 MU201（无 0x1002 桥）

> 2026-12-22，子代理 `impl-m2gunfight`；HEAD `46ced41`，**未 commit/push**。仅 debug-tools，仅 0x0111。
> 本文是 docs/227/229（m2approach 真实移动子集 + 0x1002 bridge）、docs/230/231/232（WE200 火控/实弹/包围球命中/315 伤害）、
> docs/233（WE200 真实 CEffect+SE）的下一步收口：**新路线 `--cam-script m2gunfight`** 把真实 `489E50` 多轮回转循环跑起来，
> 并以 WE200 槽0 普通机关炮（真实火控 + 真实参数 + 实弹 + MU201 真实模型包围球近似命中 + 4751E0 315 伤害 + 真实 CEffect/SE）
> 作为**唯一伤害来源**单独击毁 MU201（HP 30000→0）。**不使用 0x1002 debug bridge / `step_beam_unit`**。
> 旧 `m2approach`（含 bridge、旧帧数 2479/shots 15、旧截图时点/哈希）保持原样；默认 0111 旧 5 图哈希逐字节不变。非默认局、非完整 1:1。

## 1. 结论（真机，最终 release exe）

命令（`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=_tmp\slg_shots_m2gunfight\m2gunfight`）：

```
target/release/desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover \
    --cam-script m2gunfight --max-frames 9000
```

日志：`_tmp/slg_m2gunfight.log`；截图目录：`_tmp\slg_shots_m2gunfight\m2gunfight\`。

| 项 | 实测 |
|---|---|
| 结局 | **exit=0，PASS** `outcome=Some(GameOver) phase=Done frames=3326 shots=16`（墙钟 **28.78s**；日志 `frame=3325 SlgScene outcome=GameOver code=Some(7)`） |
| 真实任务时长 | 3287 tick ≈ **54.78s**（`battle_elapsed`；sandbox 帧数 3326 = 3287 + 启动/收尾/结果帧） |
| 真实状态迁移 | `0→1` f=1526 t=25.31s dist=3992.96 → `1→2` f=1982 t=32.91s dist=790.46 → **`2→0` f=2444 t=40.61s dist=4052.07（第 1 次回转）** → **`0→1` 再次 f=2702 t=44.91s dist=3979.55（第 2 轮）** → **`1→2` 再次 f=3152 t=52.41s dist=791.88** |
| 回转/再攻 | `reengage(state2→0)=1`；`entries(state1=2,state2=2)`；state0 飞离→47DBB0 Normal 真实减速+转向（未改 pos/朝向/state 瞬移，无假 dt、无放宽门限） |
| WE200 候选 | attempts=271；would_fire=**97**（barrel0=48, barrel1=49）；rejected range=68 / angle=106 / outer=0；`fired(478A80)`=**97**；rejected_fuel=0；ammo_fuel=**485**（5×97） |
| WE200 命中 | **hits=96**（hpApplied=96，gateClosed=0）；`expired(range=0, maxAge=0, targetDead=1)`；active=0；spawned=97 |
| 伤害 | 每发 4751E0 f32 **dmg=315**；公式伤害合计 **30240 = 96×315**；HP 实扣合计 **30000**（95×315=29925 + 第 96 发实扣 75，`max(0,hp−dmg)` 截断）；目标 **HP 30000→0** |
| 击杀 | **f=3190 t=53.04s，shot=95（0-based）命中 HP 75→0**；`killed_by=Some("WE200")`（槽0；**非 0x1002**）；`[SLG-WE200] KILL` 一条 |
| 弹体结局 | 97 发中 96 命中；第 97 发（shot=96，f=3188 发弹）在飞行中目标已阵亡 → `end=target_dead`（1 发），故 hits=96 |
| 燃料 | **10000 → 9080** = 里程耗 **435**（29 个 1000：29×15；odometer 余 57.43）+ WE200 ammo **485**（5×97）+ bridge **0**；账本闭合 `10000 − 435 − 485 = 9080` |
| 驱动 | driven_ticks=1405（state1=906，state2=499，skipped_target_invalid=98），reloads=136；首个候选 f=1532、首 would_fire/FIRE f=1579、末 would_fire f=3188；首 HIT f=1678、末 HIT f=3190 |
| 目标阵亡/收尾 | 阵亡 f=3190 → 停止驱动 f=3190（下一 tick 起不再驱动）；**仅本路线** debug 收尾夹具 f=3287 t=54.66s：MU103 HP 30000→0→既有 M1 judge 自然判 `code=7` → GameOver（f=3287，0.6s 后 outcome f=3325） |
| **无 0x1002 bridge** | `bridge_calls=0`（step_beam_unit 调用点计数恒 0）、`bridge_fired_at=None`、`beam_shots=0`；日志无 `[M2-0x1002 ...]` / bridge 调用行；无 oe130/oe521/SE20/SE21；WE200 FX 独立自然过期 |
| 其它单位 | MU101 全程存活（目标阵亡后 47E170 Brake）；MU103 仅由收尾夹具压到 0；其余 15 单位未被 WE200/夹具改动、保持待机；`MU101.shots_fired=0`（无 0x1002 切片、无 M1 占位开火） |

### 1.1 真机日志摘录（`_tmp/slg_m2gunfight.log`）

```
[SLG] [SLG-MOVE t=25.31s f=1526] 0.1s节拍状态迁移 → state 1 TRANSITION（…task+64 dist=3992.96；task+8 余 0.0083s）
[SLG] [SLG-MOVE t=32.91s f=1982] 0.1s节拍状态迁移 → state 2 ATTACK-RUN（…task+64 dist=790.46；…）
[SLG] [SLG-MOVE t=40.61s f=2444] 0.1s节拍状态迁移 → state 0 APPROACH（…task+64 dist=4052.07；…）
[SLG] [SLG-MOVE t=40.61s f=2444] m2gunfight 回转：state2→state0（第 1 次 state2→0；state 由 489E50 0.1s 节拍真实迁移；未瞬移 pos/朝向；task+64 dist=4052.07；下一 tick 起由 47DBB0 Normal 真实减速/转向）
[SLG] [SLG-MOVE t=44.91s f=2702] 0.1s节拍状态迁移 → state 1 TRANSITION（…task+64 dist=3979.55；…）
[SLG] [SLG-MOVE t=44.91s f=2702] m2gunfight 再次接近：state0→state1（第 2 轮；第 2 次进入状态1 TRANSITION；task+64 dist=3979.55；…）
[SLG] [SLG-MOVE t=52.41s f=3152] 0.1s节拍状态迁移 → state 2 ATTACK-RUN（…task+64 dist=791.88；…）
[SLG] [SLG-MOVE t=52.41s f=3152] m2gunfight 再次进入攻击：state1→state2（第 2 轮；第 2 次进入状态2 ATTACK-RUN；task+64 dist=791.88；…）
[SLG-WE200 t=53.04s f=3190] KILL：MU201 被 WE200 普通机关炮命中击毁（HP 75→0；…不是 0x1002 debug bridge 顶替；…）
[SLG] [SLG-MOVE t=53.04s f=3190] MU201 目标已被 WE200 击毁（alive=false, hp=0）；下一 tick 489E50 将走目标失效→47E170/return 1；WE200 命中数=96 总伤害=30000…
[SLG] [SLG-DEMO t=54.66s f=3287] m2gunfight 收尾夹具（仅 debug 演示；不改默认局）：受保护单位 MU103 HP 30000→0/阵亡 → 既有 M1 占位 judge 自然判负 code=7 → GameOver…
[slg-sandbox] frame=3325 SlgScene outcome=GameOver code=Some(7)
[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=3326 shots=16（payload=0x0111 auto=confirm expect=gameover）
```

真实回转中段 `[SLG-MOVE]` 轨迹（每 30 tick ≈0.5s 一行；s 先减后增、θ 向目标连续收敛，证明 47DBB0 Normal 真实减速+转向、再加速再接近）：

```
[SLG-MOVE t=41.39s f=2491] state=0 APPROACH | s=493.33 accel=-200 s∈[100,650] | … P=(-14620.7,525.7,9034.0) | dist=4491.2 θ=153.4° fuel=9400 | … bridge_calls=0 | pass=2 entries(state1=1,state2=1) reengage(state2→0)=1 targetHP=13935/30000
[SLG-MOVE t=41.89s f=2521] state=0 APPROACH | s=393.33 accel=-200 … | dist=4667.5 θ=128.7° fuel=9400
[SLG-MOVE t=42.39s f=2551] state=0 APPROACH | s=293.33 accel=-200 … | dist=4739.6 θ=97.3° fuel=9385
[SLG-MOVE t=42.89s f=2581] state=0 APPROACH | s=243.33 accel=+0 … | dist=4718.4 θ=61.9° fuel=9385
[SLG-MOVE t=43.39s f=2611] state=0 APPROACH | s=313.33 accel=+200 … | dist=4632.2 θ=38.3° fuel=9385
[SLG-MOVE t=43.89s f=2641] state=0 APPROACH | s=413.33 accel=+200 … | dist=4478.2 θ=24.1° fuel=9385
[SLG-MOVE t=44.39s f=2671] state=0 APPROACH | s=513.33 accel=+200 … | dist=4262.1 θ=15.3° fuel=9385
[SLG-MOVE t=44.91s f=2702] 再次 state1（dist=3979.55）→ t=52.41s f=3152 再次 state2（dist=791.88）→ WE200 继续命中直至 HP=0
```

周期汇总示例（真机）：`t=53.04s f=3190` 停止驱动行：`driven_ticks=1405 reloads=136 candidates=271 would_fire=97(barrel0=48,barrel1=49) rejected(range=68,angle=106,outer=0) fired=97 rejected_fuel=0 ammo_fuel=485 shots(spawned=97,hits=96,hpApplied=96,gateClosed=0,damage=30000 …) killedBy=Some("WE200")`。

### 1.2 最终 exe

- `target/release/desktop.exe`：mtime **2026-12-22 00:22:19**（本地），size **10,340,352 B**，SHA256 **`0D2D44982FDFFAC0F448F9A816555D155AD2205AC229FB36872CC9DD6D349560`**
- 构建：`cargo build --release -p desktop --offline`（默认 feature 含 debug-tools）。

### 1.3 FX / SFX 计数（本路线真机日志）

- `[SLG-WE200-FX]` 行合计 679：`FIRE shot=` 事件 **97**、`HIT` 事件 **96**（合计 193）；WE200 FX 层 draw 0↔N 状态切换 486；首 FIRE/HIT 近景机位调试行 2（沿用 `09_we200_fire`/`10_we200_hit` 的相机日志文案）。muzzle spawns=97、hit spawns=96，收局时寿命内 active 均 0（自然过期）。
- `[SLG-WE200-SFX]` 行合计 243：`fire04 attempt` **97** / `fire04 play` **33**；`hit05 attempt` **96** / `hit05 play` **13**（其余被 SE#38/SE#60 `#1=2` 实例池 + 45ms 去重 busy 跳过）；全部 waveOut ok，**write_fail 行 0**。
- 0x1002 特殊束音效/特效：`[M2-0x1002 …]` 行 0、bridge 调用行 0、oe130/oe521 提交 0。

## 2. 截图（全部 16 张；既有 5 张 + 新路线 11 张）

`GA_SHOT_DIR=_tmp\slg_shots_m2gunfight\m2gunfight`；全部 640×480、1,229,438 B。新图时点全部由真实状态/事件驱动（见 `m2gunfight_due` 单测）：

| 文件 | SHA256 | 画面/时点（日志） |
|---|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` | 既有 5 图（此路线同样生成） |
| `slg_0111_02_after_command.png` | `6498DC6F2503BF40D1839F3AA7DE0A85703615517AC940CAA271AB10C2249D11` | 既有 |
| `slg_0111_03_mid.png` | `7E72810345D6AA9661983B44427C6D4B20AD501D129FD74B0EF3E30339626F54` | 既有 |
| `slg_0111_04_verdict.png` | `C34657EA9377615D2EB9A00649A2B648D313CB2A42531765A38D9AAA326129D8` | 既有（verdict/code7 负） |
| `slg_0111_05_finished.png` | `D78991A18627699BA00A74E2E8AA09E7104D508B2E70A0B39DC9D8BDA2CEF906` | 既有 |
| `slg_0111_m2gunfight_01_start.png` | `BD34AC595A942B5F9FCFCC87BD3FFD37E2AAB2377694FEF77811A1421EF0829D` | f=1 state0 dist=19043 s=0 HP30000 fuel10000（MU101 近景；6 行新横幅完整可见） |
| `slg_0111_m2gunfight_02_approach_mid.png` | `0D7215720A9A56392AF554952E782885324EAB2B3FAEA7AC28AA3BB709C24467` | f=787 state0 dist≈11999 s=650 HP30000 fuel9895 |
| `slg_0111_m2gunfight_03_state1.png` | `3EB4AA9EB3DC75BB63CF2E58602B78864B8B11A26137DFBB2506F8C560E44F0C` | f=1532 state1 dist=3929 s=630 HP30000 fuel9775（首轮 TRANSITION） |
| `slg_0111_m2gunfight_04_state2.png` | `128F97D18EE292C56F2A8774A792247B13DAA4C5D37DEF81F7CEF19E61E2E2DC` | f=1984 state2 dist=777 s≈407 HP16455 fuel9505 f=45 hit=43（两舰同框；目标在画面上方带命中闪光） |
| `slg_0111_m2gunfight_05_first_we200_fire.png` | `F83BB642BB942CC26309697E7833745F6D1D32963C3DB2BA3A98399C085DAB9F` | f=1583（首 FIRE f=1579 +4）state1 dist=3461 HP30000 fuel9770 **近景：MU101 炮口黄色爆闪+橙色长条火焰** |
| `slg_0111_m2gunfight_06_first_hit.png` | `3300AE104C05717C0517535D051254E2754B2B8D130C0F9EBC03FF605E5FB6A5` | f=1680（首 HIT f=1678 +2）state1 dist=2804 HP29685 fuel9705 **近景：命中黄白火球** |
| `slg_0111_m2gunfight_07_turn_state0_reengage.png` | `4A417CCAE29F5053F235F07C45BE4D3AE53CC4C06B2A59B0E66352BAE7C258A0` | f=2496 state0 dist=4527 s=477 θ≈150° **回转中（第 2 轮 pass=2）HP=13935 fuel=9400 f=51 hit=51** |
| `slg_0111_m2gunfight_08_reengage_state1.png` | `51A6DAB085928F8F5CEF082875F614F067031B67AB6405158D0D975304B7D813` | f=2708 **再次 state1（pass=2，dist=3919，s=597）HP=13935 fuel=9370 f=51 hit=51** |
| `slg_0111_m2gunfight_09_second_pass_state2.png` | `28C1F9B5F488D2970D3CE7D86EBECA4AD7EB78528889B843427F1F17AD1D522F` | f=3154 **第 2 次 state2（dist=778，s=407）HP=1650 fuel=9115 f=93 hit=90** |
| `slg_0111_m2gunfight_10_target_killed_by_we200.png` | `5B70504CDACB20B1D96F6BEA83292FD8A4E45F9D3EF8A4F94F6093F2D4F491A1` | f=3212（击毁 f=3190 +0.35s）state2 dist=502 **HP=0 fuel=9095 f=97 hit=96**；MU101 + 击毁闪光，无光束 |
| `slg_0111_m2gunfight_11_finished.png` | `C34657EA9377615D2EB9A00649A2B648D313CB2A42531765A38D9AAA326129D8` | 收尾夹具当 tick 入队、pending 顺延一帧捕获：**时间 04:05.35，code=7（负），AW 5/6 EF 12/13，HP=0 fuel=9080 f=97 hit=96**（画面与 04_verdict 逐字节相同：verdict 屏保持 0.6s 静止） |

`read_image` 目视（11 张新图）：6 行横幅每行完整不裁切；01/02 MU101 近景与尾焰/舰体清楚；04/07/08/09/10 两舰同框；05 枪口爆闪、06 命中火球清晰；07 HUD `pass=2 state=0 dist=4527 HP=13935 fuel=9400 s=477 f=51 hit=51` 明示回转；09 `HP=1650 f=93 hit=90` 为第二轮；10/11 `HP=0 f=97 hit=96` 无 0x1002 光束；默认 0111 旧 5 图与旧哈希一致。

## 3. 改动文件与关键 diff（7 文件，+1295/−36；未 commit）

| 文件 | 关键改动 |
|---|---|
| `apps/desktop/src/modes/slg/scene.rs` | `M2ApproachDemo.gunfight` + 多轮计数字段（state1_entries/state2_entries/reengage_count/last_*_frame）；`debug_m2approach_setup_impl(gunfight)`（旧 `debug_m2approach_setup` → impl(false)，新 `debug_m2gunfight_setup` → impl(true)）；`debug_m2approach_step` 中 **`if !gunfight && …` 才走 0x1002 bridge**，gunfight 时 `killed_by` 回退不写 0x1002、收尾夹具无 80s 安全上限（仅目标阵亡后 1.6s）、相机在首次回转后恒用过肩双舰取景、回转/再次 state1/state2 显式日志与 trace 追加轮次/HP 字段；`M2ApproachSnapshot` 追加 gunfight/bridge_calls/轮次/last_*/owner_fuel/target_max_hp/we200_formula_damage_total；独立 gunfight HUD 行；`debug_m2gunfight_summary`（独立 MOVE/WE200 摘要，不声称 bridge）；`m2gunfight_demo_enabled`；`issue_all_attack` gunfight 确认日志 |
| `apps/desktop/src/modes/slg/render.rs` | `build_real_hud`：gunfight 时画独立 6 行横幅（586/464/572/599/626 px + 动态 HUD 行 591px，均按 `advance().round()` 实宽核对 ≤632；header C_HINT、4 行 C_DIM、HUD C_TEXT）+ 动态 `MU101→MU201 pass=… state=… dist=… HP=… fuel=… s=… f=… hit=…`；旧 m2approach 分支像素不变 |
| `apps/desktop/src/modes/debug/slg.rs` | 解析/帮助/运行映射接受 `m2gunfight`；`M2GunfightShot`（11 张：01_start/02_approach_mid/03_state1/04_state2/05_first_we200_fire/06_first_hit/07_turn_state0_reengage/08_reengage_state1/09_second_pass_state2/10_target_killed_by_we200/11_finished）+ `m2gunfight_due`（真实状态/事件驱动）；Sandbox 每 tick 调 `debug_m2gunfight_setup` + `debug_m2approach_view`（frame 3）；额外截图队列 `m2gunfight_queue`；时点日志；2 个新单测（解析/命名、due 事件） |
| `apps/desktop/src/modes/slg/move.rs` | **未改运动公式/常数**；新增纯移动多轮回转单测 `full_mission_multipass_reengage_cycles_are_real_and_bounded`（9000 tick 内 ≥2 次 state2→0→1→2，state0 回转 ≥150 帧且 θ 转 ≥60°，逐帧位移/速度上界、燃料 15/1000 账本）——证明 `tick_489e50` 现有 state2 `dist>=4000` 回 state0 实现本来可真实回转（无需修 bug） |
| `apps/desktop/src/modes/slg/weapon_shot.rs` | `WeaponShots.hit_formula_damage_total`（Σ 命中 4751E0 `dmg`，扣血门关闭不计；`hit_damage_total` 仍为 HP 实扣）；旧路线数值不变 |
| `apps/desktop/src/modes/slg/tests/mod.rs` | 新增场景级整局测试 `m2gunfight_real_run_we200_only_kills_times_30000_with_real_reengage_cycles`（见 §4.2） |
| `apps/desktop/src/modes/debug/mod.rs` | `--cam-script` 帮助文案补 `m2gunfight` 与 11 张新图名 |

未改：verify 脚本、默认局/输入站点、`m2approach` 旧截图时点/旧桥/旧限（3500）；`scene.rs`/`debug/slg.rs` 行号已变，主代理后续 remap/重钉。

### 3.1 新路线横幅（6 行，640×480 实机可见）

```
[SLG-DEMO] m2gunfight：真实移动子集+WE200普通机关炮实弹子集
debug注入任务；非默认局/非完整1:1；无0x1002桥(无oe130/oe521)
省略47CBA0避碰/433440路径/完整478690自动索敌/CShot(OcShot)几何；包围球近似
WE200槽0：would_fire→扣5燃料/0.15s冷却→弹速2000/射程3500→4751E0 315伤害/发
真实CEffect+SE(oe150A/oe080A01..03;SE38/60)；回转:2≥4000→0减速转向→1→<800→2
MU101→MU201 pass=2 state=0 dist=4527 HP=13935 fuel=9400 s=477 f=51 hit=51
```

## 4. 测试

### 4.1 全量 / 构建检查

- `cargo test --offline -p desktop --bin desktop`：**1729 passed; 0 failed; 10 ignored**（53.72s；旧 1725 + 新增 4：move 1、debug/slg 2、场景 1）。
- `cargo check --offline -p desktop --no-default-features --bin desktop`：**OK**（dev 2.11s）。
- 旧路线测试：`modes::slg::tests::m2approach` **4 passed**；`modes::slg::r#move::tests` **21 passed**；`modes::debug::slg::tests` **15 passed**（含新 2）。

### 4.2 新路线场景级测试（无 GPU，与真机同路径）

`m2gunfight_real_run_we200_only_kills_times_30000_with_real_reengage_cycles` 实测打印：

```
frames=3322 would_fire=97 fired=97 rejected_fuel=0 hits=96 formula=30240 hp_applied=30000
fuel 10000→9080 (mile=435 ammo=485 blocks=29 odo=57.43)
entries(state1=2,state2=2) reengage=1 kill_frame=3190 finish_frame=3287 bridge_calls=0 beam_shots=0 killer=Some("WE200")
transitions=[(1526,0,1,3992.961),(1982,1,2,790.4575),(2444,2,0,4052.0662),(2702,0,1,3979.5452),(3152,1,2,791.8822)]
```

断言覆盖（每 tick）：`snap.bridge_calls==0 && !bridge_fired && beam_shots==0`；`would_fire Δ == fired Δ + rejected_fuel Δ`，全路线 rejected_fuel==0 → fired==would_fire==97；`ammo_fuel==5×fired`；`formula_damage_total==hits×315` 且 `==30240`；`hits_hp_applied==96`、`gate_closed==0`、`total_damage==30000`；`MU201 hp` 每次下降 == WE200 applied Δ（HP 30000→0 全由 WE200）；`killed_by==Some("WE200")` 且从不出现 0x1002；击杀时 hits==96/HP 0/公式 30240/HP 实扣 30000；至少一次真实 `state2→0→1`（transitions 含 (2444,2,0,4052.07) → (2702,0,1,3979.55)）且之后再次 state2（3152, dist 791.88）；逐帧位移 ≤(650+200dt)dt 无瞬移；驱动只发生在 tick 入口状态 1/2 且目标存活；燃料每 tick 仅减 ammo(5×fired)+里程 0/15（无 bridge 800），收局 `10000−435−485=9080`、odometer/累计位移闭合；弹体去向总和==spawned（hits 96 + targetDead 1），active=0；FX spawns==fired/hits、寿命内 active=0；收尾夹具 ≥ kill+90 tick（f=3287 vs f=3190）且仅目标阵亡后；MU101/MU103/其它 AW 状态与待机、shots_fired=0；摘要含 `reengage_count(state2→0)=1`、`bridge_calls=0`、`beam_shots=0`、`killed_by=Some("WE200")`、`formula_damage_total=30240`、`total_damage=30000`、`hits=96`、`dmg=315/发`、`ou36A.mox`、`radius=166.4759`、`无 0x1002 特殊束/debug bridge/step_beam_unit`。
另：`modes::debug::slg::tests::m2gunfight_cam_script_parses_and_shot_names`（解析大小写/报错文案/11 张文件名/不吞旧脚本）与 `m2gunfight_due_follows_real_state_reengage_and_we200_events`（旧 m2approach 快照永不触发新图；11 张按真实 state1/2、FIRE/HIT delay、reengage θ 60..150°、再次 state1/2、killed_by=WE200≥0.35s、finish_done 逐项到时；0x1002 归因不触发击毁图）。

### 4.3 真机回归（最终 exe）

| 路线/命令 | 结果 |
|---|---|
| 新路线：`--cam-script m2gunfight --payload 0x0111 --auto confirm --expect gameover --max-frames 9000` | **exit=0 PASS frames=3326 shots=16（16 张 PNG）wall 28.78s**；日志 `_tmp/slg_m2gunfight.log` |
| 默认局：`--payload 0x0111 --auto confirm --expect advance --max-frames 1200` | **exit=0 PASS outcome=Some(Advance) phase=Done frames=857 shots=5** wall 7.99s；5 图 SHA256 前 16 位逐张 **E66A19EBB786A1DA / 458F308AF2D39BD8 / 3BA4AE06A46788A9 / 8142111D2AAD7B32 / 37434A59602673EE**（与基线一致）；日志 `_tmp/slg_default0111_m2gunfight.log` |
| 旧路线：`--cam-script m2approach --payload 0x0111 --auto confirm --expect gameover --max-frames 3500` | **exit=0 PASS frames=2479 shots=15** wall 21.72s（旧桥/旧帧数/旧 15 图不变）；日志 `_tmp/slg_m2approach_regress.log`；旧摘要 `killed_by` 仍 0x1002 |

## 5. 限制与失败点（如实）

1. **仍是 debug 注入的“真实子集”**：单舰 MU101 无避碰、无 433440 路径规划、无 47C9E0 滚转/喊话、无完整 478690 自动索敌全分支与同帧第二次 479090；固定目标 MU201；`4847C0` 的其它普通武器/槽1..不驱动（WE200 只槽0）；其它单位静止；收尾靠 debug 夹具压 MU103→code 7 才 PASS；不是默认局/不是完整 1:1。
2. **命中/散布近似**：弹体是结构体 `We200Shot`（非原版 748B CShot/对象池/句柄）；碰撞用 MU201 真实模型 `ou36A.mox` 的包围球（parts=3 vertices=954，center=(-11295.530,588.733,5968.416)，radius=166.4759，aabb 半对角 178.5785，自半径 0）做线段-球近似；散布用 `ctx+508` 确定性替代而非进程 RNG；扣血门 `T+1440 bit0x20` 为部分取证假设（本路线 hits gateClosed=0）；未做回 SP/受击表现；hit 时序为“先推进旧弹结算，再驱动火控/生成新弹”。
3. **只有 1 次真实回转/2 轮就结束**：96 发命中在第二轮 state2 开始后不久（f=3190）击毁目标，因此真机只发生一次 `state2→0→1→2`；多轮能力由纯移动单测覆盖（9000 tick 内 ≥2 次回转，燃料仍 >8000），未为凑更多轮次改参数/伤害/燃料。
4. **97 发中 1 发未命中**：shot=96 于 f=3188 发弹，目标在 f=3190 已阵亡 → `target_dead` 过期；命中数=96（95 发 315 + 第 96 发实扣 75）。公式伤害 30240 与 HP 实扣 30000 的差 240 即末发溢出（`total_damage` 仍按 HP 实扣语义，新增 `formula_damage_total` 记为 Σ dmg=命中数×315）。
5. **11_finished 与 04_verdict 逐字节相同**：收尾夹具与 judge/04_verdict 同 tick，11_finished 因 pending 顺延一帧捕获，而 verdict 画面在 0.6s 收尾期内静止 → 同图；两图都真实显示 `code=7（负）`、HP=0、f=97 hit=96、fuel=9080。
6. **11 张新图的时点命名沿用旧近景相机日志文案**：05/06 近景复用 docs/233 的 `09_we200_fire`/`10_we200_hit` 机位窗口（`[SLG-WE200-FX] debug 新图 09/10…` 日志行只是机位名，落盘文件名仍是 `m2gunfight_05_first_we200_fire` / `06_first_hit`）；旧路线相机/时点未改。
7. CEffect 仅 oe150A01 枪口 + oe080A01/02 真实网格与 oe080A03 粒子单 billboard 图集近似（原版发射器未复刻）；SE 仅 #1=2 实例池+45ms 去重，33/13 次实际 play、其余 busy 跳过（write_fail=0）；不产生 oe130/oe521/SE20/SE21（0x1002 专有）。
8. 旧 `m2approach` 未改结果（真机 frames=2479/shots=15，摘要 `killed_by=0x1002`）；`debug/slg.rs`、`scene.rs` 行号变动，主代理需在收口时 remap/重钉 `reverse/symbols.toml` / behavior_evidence 账本；未改动 verify 脚本、默认局与输入站点。
9. 工作区未 commit/push（HEAD `46ced41`）；`_tmp` 不入库。
