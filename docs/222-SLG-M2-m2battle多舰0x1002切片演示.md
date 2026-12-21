# docs/222 SLG M2 `--cam-script m2battle`：多舰 0x1002 切片演示（6 AW × 6 独立 EF 目标，仅 debug-tools）

> **已被 docs/223 部分取代（2026-12-21，HEAD 9b4f796 + 未提交 motion 改动）**：本文件记录的是「静态首帧网格近似」阶段的演示哈希。docs/223 接入 8 个真实 `*_motion_0.x` 关键帧后，m2battle 的 `02_after_command` / `03_mid` / `01_launch` / `02_beams` / `03_slot0_hit` / `04_slot1_kill` 6 图哈希已改变，`01_waiting` / `04_verdict` / `05_finished` / `05_aftermath` 4 图不变；**默认 0111/0121、beamtest、HUD 十场景哈希仍不变**，规则/伤害/相机/夹具未动。新哈希表与 motion 口径以 docs/223 为准。

> 2026-12-21，子代理 `impl-m2battle`。基线/HEAD = `b286bb2`（docs/221 之后）；**未 git commit / 未 push**；未改 `tools/verify/check_slg_*.py`；**未新增 InputEvent 站点**（只在注释里提到 InputEvent；`input_audit` 仍 PASS）。
> 结论：release 真机 `--cam-script m2battle` **PASS outcome=Some(GameOver) frames=357 shots=10、exit 0**；一屏同时看到 6 艘 AW 一起开火（6 条真实 `oe130A02`+`oe130A01` 连续蓝白光束）、6 个 EF 各自被独立命中（橙色 burst+ring）并各自击毁（六颗白热爆炸）。**这是 debug 演示夹具，不是原版多舰 AI**：只有 MU101 原版是 `UN1002`，其余 5 艘 AW 由 debug 白名单临时按 0x1002 真实公式/计时器代打一轮；默认 M1 局、旧 `m2watch`、beamtest 的行为与哈希均不变。

## 1. 目标与边界（真实 vs 演示夹具）

| 项 | 真实 / 来源 | 演示夹具（仅 debug-tools，仅 `0x0111`） |
|---|---|---|
| 6 艘 AW 与目标 | `mp01_1_1.tbl` 真单位：MU100/101/102/103/104/105；6 个 `UN2107` EF：MU201/202/204/206/208/211（HP 30000，机师 PI2001/PI2003） | 固定配对表 `scene.rs::M2BATTLE_PAIRS`（L194）：`MU100→MU201, MU101→MU202, MU102→MU204, MU103→MU206, MU104→MU208, MU105→MU211`。**每舰独立目标、每目标独立 `CombatStats`**，无共享 target |
| 0x1002 公式/计时 | `step_beam_unit` 原样：SP 倍率、燃料 800+800、距离门 (1000,4000)、1.0s 持续窗口 → 槽 1 请求、每槽独立 3.0s 飞行门、槽 0 基数 20000 / 槽 1 基数 50000、`(sp_ratio+1)*base*attack − (tgt_ratio+1)*defense*armor`、f32→f64→向零截断、HP→0 击毁、`beam_shots==1` 单发上限 | **不改公式/基数/伤害/目标 HP/SP/燃料**。只多一个白名单：`step_beam_unit` 对 `M2BATTLE_PAIRS` 的 6 个 AW 强制进入真实切片（`#[cfg(feature="debug-tools")] let forced = self.debug_m2battle && …`，正式/非 debug 构建常量 false）。其中仅 MU101 原版 `un_type=UN1002`；MU100=UN1001、MU102=UN1004、MU103=UN1530、MU104/105=UN1520 → **这 5 艘是“临时按 0x1002 代打”，不是原版真实行为**（setup 日志逐舰写明） |
| 进射程 | 原版出生距离最近 EF >11000，不满足距离门；本仓未实现移动/AI | setup 在规则层把每艘 AW 的 `M1Unit.pos` 与 `matrix[12..15]` 设为配对 EF 的 `pos + (1500,0,0)`（沿用 m2watch 的 1500，严格在门内）；目标位置不动。**没有移动/接近过程**，是一次摆位 |
| AW 存活到 3.0s | EF 的初始攻击仍走 M1 占位（MU201/202/207→MU100、MU206→MU102） | 6 艘 AW `hp += 200000`（不改 `max_hp`）防 M1 占位 EF 在飞行命中前打死射击手（沿用 m2watch 的 debug 防护先例）；EF 占位开火照常、日志可见。其余 7 个非演示 EF 未被改 HP、也未被光束伤害 |
| EF 目标被击毁 | 各目标独立 HP/`hits_taken`；槽 0 命中→扣血不死；槽 1 命中→HP 0、`alive=false`；`ef_destroyed_by_aw` 每舰 +1 | 不改。目标死后本舰 `beam_shots==1` → 后续 tick 不再开火（每舰只打一轮、每目标恰 2 次命中，无重复结算） |
| 战局收尾 | 既有 `judge()` code 7（保护单位 MU103 阵亡）→ GameOver → 0.6s 收尾 | **debug 收尾夹具**（`scene.rs::debug_m2battle_step_finish` L2403，`step_units` 末尾一次性）：当 6 舰两槽都已真实结算 **且 `battle_elapsed ≥ 5.15s`**（已过槽 1 命中连播 1.0s 寿命）时：受保护 MU103 HP 压到 1；原本待机、存活的 M1 占位 EF `MU203` 临时改令攻击 MU103 → 下一 tick 既有 M1 占位开火击毁 MU103 → 既有 `judge()` code 7 → 0.6s 收尾 → `GameOver`（不是原版失败，也不是伪造的光束伤害） |
| 3D 展示 | 真实 au 帧单位实例/模型/贴图/灯光/相机公式 | 3D 层把 12 个演示实例保留旋转、只平移 `world.rows[3]`：2 列 × 3 行编队（`M2BATTLE_COL_PITCH=2500`、`ROW_PITCH=1350`），每对目标在布局点、攻击方在 `目标 − right0 × 1500`（`right0` = yaw=125°/pitch=−16° 的屏幕右向 → 光束水平、各对同深度）。仅展示布局，规则层坐标独立（不要求两套坐标系一致，FX 查 3D 实例 id） |
| CEffect | 真实 `oe130A01/oe130A02/oe521A01..06.mox` 静态首帧近似（docs/220/221 的时序/alpha，原样） | **宽景展示倍率 ×1.70**（`M2BATTLE_FX_ZOOM`，`plan_effect_draws` L2342；默认/m2watch=1.0 不经过缩放分支 → 位级不变）：星芒/轨迹/头部/枪口与 `oe521A` 命中连播绕各自**真实锚点**放大；`oe130A02` 束身只加粗（rows[1]/rows[2]）**不拉长**（rows[0] 仍是真实 `start→head` 分段）；真实 timer/位置/伤害不变。目的：相机比 m2watch 远 ~3.1×，否则命中爆炸只剩十几像素 |

## 2. 相机（`SLG-CAM` / `debug_frame_m2battle`）

- `real3d.rs::evaluate_m2watch_yaw` 泛化为 `evaluate_framing_yaw`（L1138）：支持对称 NDC 框 `±margin_x/±margin_y` 与多对焦点；m2watch 传 `0.86/0.86`、单对 → 数值与原实现一致（旧 m2watch 四图哈希位级不变）。
- `debug_frame_m2battle`（L2002）：候选 yaw `[125, 90, 60, 45]`、pitch=−16°；**首选原版 cam1 首帧朝向 125° 可行即选中**（实测选中）。`target` = 12 实例世界 AABB 并集中心 `[-10875.104, 585.644, 6529.721]`；cam1/cam2 同设、active 不切、min/max 不改。
- 取景角点 = **每个实例自己的世界 AABB 8 角（12×8=96 个）**，不是 12 实例并集大盒的 8 角（后者是透视下把不同实例极值自由组合的“幻影”角点，会把距离放大 ~1.5×）。NDC 允许框 **±0.84 / ±0.74** → 屏 x[51.2, 588.8] y[62.4, 417.6]，避开左上护栏（y<56）、右上时间、左列快捷槽（x<34）、底部真实控制台（y>434）。
- 实测：**d=7626.9**（125° 可行；90°/60°/45° 分别 9739.3/11068.0/11251.4 → 均更远），最终 NDC `x[-0.840,0.779] y[-0.692,0.727]` → 逻辑屏包围盒 `x[51.2,569.2] y[65.6,406.1]`（518×340.5 px），**无任何非演示单位落入画内**（`other_instances_visible=[]`）。各对屏幕中心：行 y=77.6 / 236.9 / 396.3；左列 (75.4→252.4)、右列 (370.5→547.5)，束长 177 px、行距 159 px，互不重叠。
- 日志：`[SLG-CAM] m2battle 多舰观测机位：6 对 12 实例；…target=…选中 yaw=125.0° pitch=-16.0° d=7626.9…；宽景 CEffect 展示倍率 ×1.70…；各对屏幕中心：…；候选：[…]；其他落入画内的非演示单位：无`（完整见 `_tmp/m2battle_run2.log`）。

## 3. `--cam-script m2battle` 流程（`debug/slg.rs`）

- 解析：`parse()` 小写匹配 + 错误文案 + `run()` 允许列表新增 `"m2battle"`；`--cam-script m2battle`（混合大小写也接受），旧脚本/拒绝列表不变；`debug/mod.rs` usage 同步（args 列表、cam-script 说明、新增 5 张图名）。
- frame 3：`scene.debug_m2battle_setup(); scene.debug_m2battle_view();`（不注入 InputEvent）。frame 4 的既有自动 Confirm → `issue_all_attack()` 的 debug_m2battle 分支（在 `debug_beam_only` 分支之前）：6 个白名单 AW 各自 `order=ATTACK, order_text="攻击", target_mu=配对 EF` 后 return；其余 AW 在 setup 设为待机。
- 额外截图（`M2BattleShot`，既有 5 张命名/入队逻辑不动；`m2watch_pump` 泛化为 `extra_pump` 同时服务 m2watch/m2battle 队列）：

| 文件名（payload 0x0111） | 触发（6 舰聚合真实状态 + 时间下界） | 实测 battle_elapsed |
|---|---|---|
| `slg_0111_m2battle_01_launch.png` | `launched==6` 且 ≥0.02s | 0.022s |
| `slg_0111_m2battle_02_beams.png` | `slot1_requested==6` 且 ≥2.45s | 2.458s |
| `slg_0111_m2battle_03_slot0_hit.png` | `slot0_hit==6` 且 ≥3.24s | 3.242s |
| `slg_0111_m2battle_04_slot1_kill.png` | `slot1_hit==6` 且 ≥4.26s | 4.275s |
| `slg_0111_m2battle_05_aftermath.png` | `slot1_hit==6` 且 ≥5.15s（= `M2BATTLE_FINISH_AT`） | 5.158s |

  `m2battle_due` 同 `m2watch_due` 口径：事件未发生不提前截；`ended=true` 时按 `ALL` 顺序补发事件已发生的剩余项；5 张都截过后不再触发。
- 说明：槽 0 与槽 1 的规则状态同时存在（`02_beams` 时槽 0 进度≈81%、槽 1≈48%），但两槽共用同一条 `attacker→target` 直线 → 槽 1 束叠在槽 0 束内部，**画面上每对只看到一条连续亮束（共 6 条）**，不是 12 条分离光束。
- 日志前缀：`[SLG-DEMO] m2battle 多舰 0x1002 切片演示（仅 debug-tools；非原版多舰 AI/编制/移动；各舰临时按 0x1002 真实公式与真实 oe130/oe521 网格特效代打一轮；默认局不变）`；每舰夹具/下令/发射/槽 1 触发/槽 0 命中/槽 1 命中/槽 1 击毁沿用既有 `[M2-0x1002 …]` 格式（hex 的 6 艘各一份）；收尾夹具另有 `[M2-0x1002 调试] m2battle 收尾（…）`。HUD 文案未加新字（默认/HUD 哈希不变）。

## 4. 真机运行（release exe，最终值）

- 命令：`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_m2battle`，
  `target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2battle --max-frames 650`
- 日志 `_tmp/m2battle_run2.log`：`[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=357 shots=10（payload=0x0111 auto=confirm expect=gameover）`，exit 0。
- 关键时点（日志）：6 舰 t=0.00s 同帧槽 0 发射（raw 10000 / 13999.99976→13999 / 16000.00024→16000 / 10000 / 13999.99976→13999 / 13999.99976→13999）；t=1.01s 六舰 `开火持续 1.007s > 1.000s` 各再扣 800、槽 1 触发；t=3.01s 六舰槽 0 命中（目标 HP→20000 / 16001 / 14000 / 20000 / 16001 / 16001，各 `hits_taken=1`）；t=4.02s 六舰槽 1 命中并各自击毁 6 个独立目标（HP 20000→0 / 16001→0 / 14000→0 / 20000→0 / 16001→0 / 16001→0；`EF 13/13 → 7/13`）；5.16s 收尾夹具（MU103 230000→1、MU203 改令攻击）；frame 318 `判定 code=7`；frame 356 收尾完成 `→ GameOver`；frame 357 PASS。
- FX draw 数随 6 条光束/命中连播变化（`[SLG-FX]`），例如 144→168（命中段起）、156→0（4.025s 六处槽 1 命中后的过期/切换）等；未出现 panic/GPU 错误。
- 帧数：`--max-frames 650` 余量充足（实测 357；`scene.frame`=353、`code_frame=318`）。

### 各 PNG（`_tmp/slg_shots_m2battle/`，均 640×480、1,229,438 B；SHA256）

| 文件 | SHA256 | 目视 |
|---|---|---|
| `slg_0111_01_waiting.png` | `3FCE77E7C8B4947974C277D24515087E7E30308FE7A2C72A362766C8A59E0A2E` | 默认等待态（与旧默认图同哈希） |
| `slg_0111_02_after_command.png` | `52A1538F46AF17D2A4EAD713AD1EDDA4B03DC725BF498FE017FA3F5A339E5BCB` | m2battle 机位下等待/下令后（此运行专属） |
| `slg_0111_03_mid.png` | `750A7A8037CFF1E28CFF95882FC03660004F1DB0CD92C694A7E5A4B8EB19E0DA` | frame 200 附近既有 mid（m2battle 下可见六束与命中前） |
| `slg_0111_04_verdict.png` | `AD128F29B54A1646D10C4CDD4AF8B8F05405BB0574C0ECD972FA32B7E38E44CF` | 判定 code=7（负）、AW 5/6、EF 7/13、MU103 图标红 |
| `slg_0111_05_finished.png` | `330D4489E412D4ADCEE178684A79DD703CBC10DF7EE008A1B2F32377EE34B707` | outcome=GameOver 后收尾画面 |
| `slg_0111_m2battle_01_launch.png` | `9156930948D22E1213D3D976FE3300F27CBA8DFF38234FE37292B1DD5C4521F5` | 6 处蓝白枪口星芒同时出膛（0.022s），12 艘舰就位，HUD 完整 |
| `slg_0111_m2battle_02_beams.png` | `6151936DB0786BA5B353E7B5DAD061F03E894D1586A71EAB858B8D646A590E8F` | 2×3 六对横向亮蓝白连续光束（槽 0+槽 1 规则槽都在飞，同线叠合）；目标舰与橙色引擎可见 |
| `slg_0111_m2battle_03_slot0_hit.png` | `C64DDED5DF998BD7DDEDEFB2F78D5A23891736ACEDC307BAC2F495C779DBC52D` | 六处独立橙红 burst+ring 命中（槽 0），同时槽 1 亮束仍在飞行 |
| `slg_0111_m2battle_04_slot1_kill.png` | `A1B94C5C327B4A0518E04D12FF50208BC0A259F7195D568FA8D8CFA0392140FB` | 六个目标模型已消失、六颗白热爆炸星芒各自在目标原位；HUD 显示 EF 7/13 |
| `slg_0111_m2battle_05_aftermath.png` | `DD033A9815076432402034E9147C1A880DDD1C7C4BA097A415E6FE53D28D5F78` | 余波：目标全灭、无 CEffect（5.158s 已过 1.0s 寿命），6 艘 AW 仍在，HUD 6/6、EF 7/13 |

（目视：HUD 清晰不被遮——内容包围盒 x[51,569]×y[66,406] 完全在顶栏/左栏/底部控制台之外的干净区；无错位；背景仍为真实小行星/行星/光斑，飞机朝向真实 au 帧。）

## 5. 测试 / 回归

- 新增 8 个测试：
  - `debug::slg::tests::m2battle_cam_script_parses`、`m2battle_extra_shot_names`、`m2battle_due_requires_all_six_events_and_time_thresholds`；
  - `slg::tests::m2battle_setup_six_pairs_in_range_with_independent_targets`、`m2battle_six_ships_fire_real_slices_kill_own_targets_and_naturally_gameover`、`m2battle_default_0111_stays_m1_no_forced_beam_no_fx`、`m2battle_setup_rejected_on_0121_without_mutation`；
  - `slg::real3d::tests::m2battle_view_moves_twelve_instances_into_six_pair_formation_and_frames_all`（含 FX 倍率逐项对照：锚点/束长不变、只放大尺寸/加粗）。
- `cargo test -p desktop --bin desktop --offline slg` → **98 passed**（原 slg 90 + 新增 8）。
- `cargo test -p desktop --bin desktop --offline`（全 bin 测试）→ **1644 passed, 0 failed, 10 ignored**（exit 0；含 behavior_evidence / input_audit）。
- `python tools/verify/check_slg_m2_beam.py`（PYTHONIOENCODING=utf-8）→ **通过断言 39、失败 0**（beamtest 5 图 + 默认 0111 5 图 + 0121 result 全部哈希与旧值一致）。
- 旧 `--cam-script m2watch` 重跑（`_tmp/slg_shots_m2watch_recheck/`，最终 exe）：PASS frames=317 shots=9；**四张额外图哈希与 docs/221 完全一致**（`C63B…DB36` / `8613…B6DA` / `2B2B…8F30` / `000A…3975`），既有 5 张亦与 docs/221 §6 逐项一致。
- 默认 0111（`_tmp/slg_shots_m2battle_default_recheck/`，最终 exe）：PASS frames=857 shots=5；哈希 `3FCE77E7C8B49479…` / `E485B08F9A5601FC…` / `5858425B6DA87864…` / `C389A8471A0EED56…` / `4042D79F297DAA6C…` 与旧值一致。
- 最终 release exe：`target\release\desktop.exe` **2026-12-21 15:22:19，9,880,064 B，SHA256 `3E7C3E8A4932A160D71666FAF86829F84568DBEF2AA6272C627BA4AAAE6E0333`**（`tools/build_release.ps1` 判定「二进制比最后一次改动新」；构建前按流程 touch `apps/desktop/src/main.rs`）。

## 6. 改动文件 / 关键位置

- `apps/desktop/src/modes/slg/scene.rs`：`M2BATTLE_PAIRS/GAP/FINISH_AT/GUARD_HP/FINISH_EF`（L194 起）；`debug_m2battle`/`debug_m2battle_finish_done` 字段；`step_units` 末尾调用收尾夹具；`step_beam_unit` 的白名单 `forced`；`debug_m2battle_setup`（L2279）、`debug_m2battle_step_finish`（L2403）、`debug_m2battle_view`（L2471）、`m2battle_demo_enabled`；`issue_all_attack`（L2725）debug_m2battle 分支。
- `apps/desktop/src/modes/slg/real3d.rs`：`M2BattlePairView`/`M2BattleView`；常量（COL/ROW pitch、NDC margins、FX zoom）；`evaluate_framing_yaw`（L1138）与 `evaluate_m2watch_yaw` 包装；`debug_frame_m2battle`（L2002）；`fx_view_zoom` 字段/`scale_fx_draw_about_anchor`/`scale_fx_thickness`；`plan_effect_draws`（L2342）zoom 分支（1.0 时完全跳过）；新测试。
- `apps/desktop/src/modes/debug/slg.rs`：`M2BattleShot`/`M2BattleCombat`/`m2battle_due`；解析/允许列表/错误文案；`extra_pump` 泛化；frame 3 分支；m2battle 时点入队/pump；3 个单测。
- `apps/desktop/src/modes/debug/mod.rs`：usage/args/m2battle 说明 + 5 张图名。
- `apps/desktop/src/modes/slg/mod.rs`：debug-tools 下 re-export `M2BATTLE_PAIRS/M2BATTLE_FINISH_AT`。
- `apps/desktop/src/modes/slg/tests/mod.rs`：4 个场景/默认/拒绝单测。
- 本文件 `docs/222-…md`。**未改** `tools/verify/check_slg_*.py`、`scene.rs` 的正式（非 debug）分支逻辑、默认 M1 伤害/占位、旧 m2watch/beamtest 路径、ledger；**未 commit/push**。

## 7. 限制 / 诚实说明

1. **不是原版多舰 AI/编制/移动**：6 舰是一次性 debug 摆位（规则层 `pos` = 目标 `pos+(1500,0,0)`），没有接近/转向/索敌/路径；目标是固定配对，不随战况重选。
2. **5/6 艘 AW 不是原版 UN1002**：仅 MU101 按原版真实类型走切片；MU100/102/103/104/105 是 debug 白名单强制进入同一套真实公式/计时（日志逐舰标注“代打”）。它们的战斗系数/HP/SP/燃料来自真表（sp=0 的 MU103/104/105 → sp_ratio=0、单槽伤害减半；MU100 初始 SP=100 → ratio=1），不是为演示伪造的数值。
3. **HP +200000 防护**只是让射击手活过 3.0s 飞行门的 debug 夹具（不改 max_hp、不改 EF 占位伤害公式；因此 HUD 的 HP 细条/无低血状态可能被防护 HP 影响——仅演示局）。
4. **收尾是夹具**：MU103 HP→1 并由待机 EF MU203 临时改令攻击，借既有 M1 占位 + code 7 判定形成 GameOver；这不是真实光束击毁 MU103，也不代表原版关卡失败条件被复现。
5. **视觉**：仍是真实资产静态首帧/归一化尺度近似（docs/221 的限制全部继承）；6 对同屏时相机 d≈7627，舰体本身只有 ~20–30px（640×480 一屏塞 12 艘舰的取舍）；宽景 CEffect ×1.70 是**纯显示放大**（真实计时/锚点/束长/伤害不变）。槽 0/槽 1 光束同线，画面只呈一条连续亮束/对。
6. `m2battle` 仅支持 0x0111；在 0x0121 上 setup 被完整拒绝（不改任何状态、不产生 M2 FX），仍按原 5 张图流程运行。
7. 实测 `scene.frame=353` / sandbox `frames=357` 是本次 release 的值；若后续改动影响开火/判定时点，额外图的入队时机会按状态/时间下界自动顺延（`ended` 时补发）。

## 主代理复核收口（2026-12-21 15:28 后）

- 代码提交 `ee6240c`；台账重钉 `ee6240c`（remap 52 条 52 漂移，behavior_evidence 21 passed）；docs/222 随本段提交推送。
- 主代理用提交后的代码重建最终 release exe：**2026-12-21 15:28:45，9,880,064 B，SHA256 `4E8FD227826BD4B1D21C60A8851B609F87B0682D300BABDD43EB507DF4E09209`**（build_release 判定新于 `ee6240c`）。
- 最终 exe 上重跑 m2battle：**exit 0，PASS outcome=Some(GameOver) frames=357 shots=10**（日志 `_tmp/slg_sandbox_m2battle_final.log`，图 `_tmp/slg_shots_m2battle_final/`）；五张额外图哈希与 agent 报告一致：01_launch `9156930948D22E12`、02_beams `6151936DB0786BA5`、03_slot0_hit `C64DDED5DF998BD7`、04_slot1_kill `A1B94C5C327B4A05`、05_aftermath `DD033A9815076432`。最终 exe 上 `check_slg_gate.py` **8/8 PASS**（exit 0；默认/HUD/beam 既有哈希全不变）。
- 主代理目视 `02_beams`/`03_slot0_hit`/`04_slot1_kill`：一屏 6 束（上/中/下三行、左右两列各 3）明亮蓝白连续光束横贯画面，左右两侧为 6 艘 AW；槽0命中时 6 个目标处同时炸开橙红/白热星芒+冲击环；槽1命中后 6 个目标模型全部消失，仅余 6 颗白热爆炸火光，HUD 左列 AW 6 艘仍在、顶栏 EF 从 13 变 7，HUD 清晰压顶无遮挡。这是目前最接近“多舰交火”观感的一张图。
- 诚实口径不变：**仅 debug-tools 的 0x0111 多舰 0x1002 切片演示**；6 对固定配对、无移动/AI/换目标，每舰只打一轮；只有 MU101 原版是 UN1002，其余 5 艘由 debug 白名单临时按 0x1002 代打；射击手 +200000 HP、收尾 MU103→1HP + MU203 改令走 M1 占位均为演示夹具；宽景 CEffect 展示倍率 1.70（仅视觉，不改真实计时/锚点/伤害）；6 对同屏相机较远舰体约 20–30px；CEffect 仍是静态首帧/归一化近似。默认 0111/0121 正式局完全不变。
