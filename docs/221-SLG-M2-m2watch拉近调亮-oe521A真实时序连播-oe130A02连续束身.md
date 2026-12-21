# docs/221 SLG M2 m2watch 机位拉近调亮 + 真实 oe521A.tbl 命中连播 + oe130A02 连续束身（第二轮，基于 9a6975a）

> **已被 docs/223 部分取代（2026-12-21，HEAD 9b4f796 + 未提交 motion 改动）**：本文件是「静态首帧网格近似」阶段的记录。docs/223 接入了 8 个真实 `*_motion_0.x` 关键帧（rotation/scale/translation）后，含 FX 的 m2watch 截图哈希已改变（`waiting` 仍为 3FCE77E7…）；**默认 0111/0121、beamtest、HUD 十场景哈希仍不变**。新哈希/新口径以 docs/223 为准；本文件 m2watch 各图哈希与「未解码 motion」的边界描述仅作历史证据。

> 2026-12-21，子代理 `impl-fx-v2`。基线 = `9a6975a`（docs/220），**未 git commit / 未 push**；只动 debug/视觉与真实资源只读读取，不改正式伤害/燃料/HP/规则逻辑，不改 `tools/verify/check_slg_*.py`，**未新增任何 InputEvent 站点**（`input_audit` 11 passed）。
> 结论：真机 `--cam-script m2watch` 四图可见更近的原版 cam1 朝向（yaw=125°、pitch=-16°、d≈2451.0）两舰（MU201 明显更大更亮）、**连续的蓝白光束**（真实 `oe130A02` 横向光束贴图 + `oe130A01` 星芒）与**按真实表时序连播的橙红命中爆炸**（`oe521A01..06.mox`，1.0s）。**仍是静态首帧网格近似，不是原版 CEffect 1:1**（未解码 motion 关键帧/粒子/音效，展示尺度与各段视觉尺寸做了归一化）。

## 1. m2watch 机位：原版 cam1 朝向 yaw=125°、d 2451.0（旧 yaw=0° / 2771.8）

`real3d.rs::debug_frame_m2watch`（L1708）改为调用纯函数 `evaluate_m2watch_yaw`（L1013）评估候选 yaw = `M2WATCH_YAW_CANDIDATES_DEG = [125, 90, 60, 45]`（L237）；`M2WATCH_NDC_MARGIN = 0.86`（L243），pitch=-16° 不变，target 仍是两舰模型顶点世界 AABB 并集中心。

- 选择规则（写进代码注释与日志）：先算 125°（= 原版 mp01_1_1 cam1 首帧朝向/受光面）与旧 m2watch（docs/219）的 **yaw=0 参考距离**；**125° 可行且所需距离 ≤ 旧 yaw=0 参考距离 → 保留 125°**；否则（125° 不可行或比旧机位更远）在 90/60/45° 可行候选中取所需距离最小者（并列取靠前）。
- 实测（`_tmp/fx_v2_m2watch_final.log`，两轮 exe 值一致）：

| 候选 yaw | 所需距离 d | NDC x[min,max] | NDC y[min,max] | 两舰中心投影间距(NDC) | 可行性 |
|---|---|---|---|---|---|
| **125.0°** | **2451.03** | [-0.540, 0.860] | [-0.303, 0.543] | 1.150 | 可行，**选中** |
| 90.0° | 1945.01 | [-0.342, 0.342] | [-0.377, 0.860] | 0.899 | 可行（两舰几乎同一屏幕 x、上下错开，故未选：125° 已比旧机位近） |
| 60.0° | 2325.96 | [-0.860, 0.504] | [-0.322, 0.612] | 1.131 | 可行 |
| 45.0° | 2644.73 | [-0.860, 0.608] | [-0.269, 0.436] | 1.216 | 可行 |
| 0°（旧 m2watch 参考，仅内部比较不进日志候选） | 2771.8 | — | — | — | — |

- 最终 target=`[-10585.645, 588.733, 5968.416]`，eye 由该 target/d/forward 求得；cam1 与 cam2 同设，active 不切。最终用真实 `view·projection` 重算的 NDC = x[-0.540, 0.860] y[-0.303, 0.543] → 逻辑屏 640×480 包围盒 x[147.1, 595.2] y[109.6, 312.6]（宽 448.1px × 高 203.0px，旧 yaw=0 机位两舰只在画面中央很小一团/偏暗）。两舰中心屏幕位置：MU101(186.0, 285.6)、MU201(496.3, 158.6)，水平差 ≈310px，HUD 顶栏/左侧按钮/底栏均不被 3D 包围盒压住。
- 日志（`scene.rs::debug_m2watch_view` L2144）：一行打印选中 yaw/pitch/d/target/NDC/屏幕包围盒 + 每个候选的 `yaw→d/NDC/中心距/是否选中`（不可行会打印「不可行」）；`[SLG-CAM]` 行见 §5。
- 单测 `m2watch_view_moves_mu101_next_to_mu201_and_frames_both` 同步改为：pitch=-16°、选中 yaw=125°、d≈2451.0（<2771.8）、4 个候选全部可行且各自 NDC 在 0.861 内、回退规则的最小者是 90°（≈1945，规则分支验证）、两舰各自 AABB 8 角完整入屏、MU101 在 MU201 左侧且水平间距 >250px。
- **默认机位/默认 M1 局完全不受影响**：只在 `--cam-script m2watch` frame 3 之后设置观测机位；`check_slg_m2_beam.py`（beamtest 5 图 + 默认 0111 4 图 + 0121 result 图哈希）与 `check_slg_hud.py`（10 张默认/HUD 图）全部照旧 PASS。注意：**m2watch 运行里既有 5 张（除 01_waiting）的哈希因相机在 frame 3 改变而变**（见 §6），这属预期。

## 2. 命中连播：真实 `oe521A.tbl` 六段 + 真实 CEffect 时序（原版汇编取证）

### 2.1 表结构（只读探测，`tools/iidx_dump.py dump oe521A.tbl`）
`gadat020.pak #617`，段 `Effect0..Effect5 + Description`；每个 `[EffectN]` 的 ordinal：
`#0` = mox 名，`#1`=起始偏移秒，`#2`=淡入秒，`#3`=保持秒，`#4`=淡出秒（`Description/Num=6`）。

| 段 | mox（真实加载） | #1 起始 | #2 淡入 | #3 保持 | #4 淡出 | 起→止 | 网格 / 贴图 |
|---|---|---|---|---|---|---|---|
| Effect0 | oe521A01.mox | 0.067 | 0.033 | 0.001 | 0.233 | 0.067→0.334 | 3 交叉 quad / 6 三角 / ±211 / `oe521U00.bmp` 128×128 |
| Effect1 | oe521A02.mox | 0.200 | 0.033 | 0.001 | 0.233 | 0.200→0.467 | 同上 / ±222 / `oe521U00.bmp` |
| Effect2 | oe521A03.mox | 0.333 | 0.033 | 0.001 | 0.233 | 0.333→0.600 | 同上 / ±208 / `oe521U00.bmp` |
| Effect3 | oe521A04.mox | 0.133 | 0.100 | 0.001 | 0.499 | 0.133→0.733 | 1 quad / 2 三角 / ±852 / `oe521U21.bmp` 64×64（环） |
| Effect4 | oe521A05.mox | 0.267 | 0.100 | 0.001 | 0.499 | 0.267→0.867 | 1 quad / 2 三角 / ±396 / `oe521U21.bmp` |
| Effect5 | oe521A06.mox | 0.400 | 0.100 | 0.001 | 0.499 | 0.400→1.000 | 1 quad / 2 三角 / ±384 / `oe521U21.bmp` |

→ **表总寿命 = 1.0s**（原 `FX_HIT_LIFETIME=0.6` 改为 `pub(super) FX_HIT_LIFETIME = 1.0`，与真实表最大 `start+fade_in+hold+fade_out` 一致）；`oe521U21.bmp` 是 64×64 橙色环贴图（A04..A06），A01..A03 用 128×128 橙红星芒。

### 2.2 字段语义（Iks3DGrp.dll 导出符号 `CEffect::AddSfx` / `CEffect::Update`，`reverse/ida_asm/Iks3DGrp.dll.asm`）
- `CEffect::AddSfx`（约 L39292–L39375）：对 `Effect%d` 段 `GetStrFromIdx(1..4)` 调 `atof` 存进子效果描述符 `+0/+8/+0xC/+0x10`，`GetIntFromIdx(5)` 存 `+0x14`，`GetStrFromIdx(0)` 交给 `OpenMObj` 得到模型句柄 `+0x18`。
- `CEffect::Update`（L39714–L40193）：`var_30 = elapsed − d[0]`；`t<0` 不启动；`t<d[+8]` → `alpha = t/d[+8]`（淡入）；之后保持到 `t < d[+8]+d[+0xC]`（保持=#3）；再后 `alpha = 1 − (t − d[+8] − d[+0xC]) / d[+0x10]`（淡出=#4）；整个 CEffect 的存活 = 各子效果 `start+fade_in+hold+fade_out` 的最大值。`alpha` 为负/0 即不画。
- 因此本实现 `FxHitStage{mox,start,fade_in,hold,fade_out}` + `alpha_at(age)`（`real3d.rs` L248–L292）与上列原版公式逐分支一致；`hit_sequence_lifetime`（L306）= 各段 `total()` 最大值，A06 给 1.0s。
- `parse_hit_stages`（L333）用 `fmt_tbl::Iidx::parse` 读 `[EffectN]` 的 ordinal `get_by_id_str(section, 0..=4)`；某段键缺失/非法 → 记 warning 跳过该段；表完全不可读/无有效段 → warning + 回退单段 `oe521A01.mox` 0.6s 淡出（仅兜底，真实资源不触发）。

### 2.3 加载与连播（真实资源全部可被现有 `fmt_x::load_static_x_effect` 加载）
- `SlgReal3d::load` 依次：`oe130A01.mox`→`fx_models[0]`、`oe130A02.mox`→`fx_models[1]`、`oe521A01..06.mox`→`fx_models[2..7]`；失败只记 `[M2 特效] … 对应特效跳过` warning（`load_fx_model` L964）。真实 0x0111 加载 **8 个 fx 模型，0 条 M2 warning**；`models.len()==10` / `draws==23` 不变（fx 不进单位/小行星计数）。
- 纯函数 `hit_plan(at, age, beam_model, &fx_hits)`（L529）：`age` 为命中后秒数；总寿命内依次检查 `oe521A.tbl` 顺序 6 段，`model=None`/`alpha<=0` 跳过；可见段画该段真实网格：`fx_model_at(at, base_scale*(0.75+0.65k))`（k=age/lifetime 放大）、`tint=0.95*alpha`；若至少一段可见，再叠一个真实 `oe130A01` 白热核心（`0.75*(1−k)^0.8`，大小 `FX_BEAM_HEAD_SCALE*1.5*(0.8+0.4k)`）。`age<0`/NaN/∞/`>=lifetime`/全失败 → 空。
- **展示尺度归一化（近似，非原版数值）**：A01..A03 的 ±200 burst 与 A04..A06 的 ±850 ring 建模尺度不同，`base_scale = FX_HIT_TARGET_HALF_EXTENT(110.0) / 网格最大坐标绝对值`（L230/L230 附近），使各段统一视觉半尺寸再随 age 放大 0.75→1.40 倍。
- 时序实测（`hit_plan` 单测 + 真机日志）：命中后 `age=0` 无绘制（A01 起始偏移 0.067s 才出现）；`0.066→空`、`0.068→A01 淡入`；`0.092s` A01 淡入完成；`0.133s` A04(ring) 起；`0.2s` A01+A04+核心=3 draw；`0.25s` A01+A02+A04+核心=4；`0.35s` A02/A03/A04/A05+核心=5（A01 0.334s 结束）；`0.42s` A02..A06 五段+核心=6；`1.0s` 过期。真机日志 draw 数逐帧变化（见 §5）与之吻合。

## 3. 光束更连续/更亮：真实 `oe130A02.mox` 横向蓝光束段 + `oe130A01` 星芒

- 探测备选：`oe130A02.mox`→`oe130A02_0.x`（2 张 ±12 交叉 quad、4 三角、真实贴图 `oe131U00.bmp` 64×64 **横向蓝光束**）**可静态加载**；`oe130B01.mox`→`oe130B01_0.x`（3 交叉 quad、6 三角、±10.5、`oe130M00.bmp` 64×64 星芒）与 `oe130C01.mox`（32×32）也可静态加载。
- 采用：`oe130A02` 作**束身**（`FX_BEAM_BODY_MOX`，`fx_beam_body`），`oe130A01`（128×128 星芒）继续作 12 轨迹点 + 头部亮斑 + 枪口。`oe130B01/oe130C01` 贴图比 `oe130A01` 更小，未纳入绘制（仅 `fmt-x` 真实数据测试钉住可加载性）。
- 纯函数 `beam_body_plan`（L432）：沿 `start→head` 等分 `FX_BEAM_BODY_SEGMENTS = 10` 段（L222）；每段世界矩阵行 = `[right·sx, cam_up·sy, forward·sy, pos]`：
  - `right` = 光束方向投影到相机屏幕平面（去掉沿相机 forward 的分量后归一化）→ 真实贴图横向光束线正好落在屏幕上的 `start→head` 连线；
  - `cam_up = forward × cross(up, forward)`（不随光束左右翻转）；`forward` 取当前 active 相机 `forward_from_ypr(yaw,pitch)`；
  - `sx = 段长 × FX_BEAM_BODY_OVERLAP(1.25) / 24`（网格全宽 24，相邻段重叠无缝）；`sy = FX_BEAM_BODY_THICKNESS_SCALE(9.0)×slot_scale`（24×9=216 世界单位粗；槽 1 为 0.86×）；`tint = 1.35 × (槽0 1.0 / 槽1 0.80) × (0.85+0.15·t_mid)`（真实贴图偏暗，加法叠亮；越靠头越亮）。
  - 退化：`length<=1e-3`（progress=0 等）或光束正对相机（投影退化）→ 不画束身，只保留 12+2 星芒。
- `beam_plan(start,end,progress,beam_model,body_model,camera_forward,slot)`（L486）输出顺序：`trail[0..12] → head → muzzle → body[0..10]`（head 恒在 `FX_BEAM_TRAIL_COUNT=12`）；星芒参数与旧版相同（12 点、scale 6/8.5、槽1 0.86×）。单槽飞行=24 draw，双槽飞行=38/48（槽1 p=0 时束身长度为 0 不画=14）；`plan_effect_draws`（L1965）对每槽先飞行后命中输出。
- 真机 02 图：旧版点串 → 新版一条连续明亮蓝白光束（中心亮线 + 沿线星芒 + 头部星芒），HUD 不被遮挡。

## 4. m2watch 截图门槛后移（debug 计时口径，不改规则）

真实表 A01 起始 0.067s、A04 到 0.233s 才满亮；旧门槛 3.04s/4.05s 截在命中后 ~0.03s，真实连播窗口里尚无任何段可见。故只改 debug 相机脚本的**截图时间下界**（`apps/desktop/src/modes/debug/slg.rs` L145–L146）：
`Slot0Hit: elapsed >= 3.04 → 3.24`、`Slot1Kill: elapsed >= 4.05 → 4.26`（仍必须以真实 `beam_hit_done` / `beam_slot1_hit_done` 事件触发；战斗时间到点 3.24/4.26 时命中年龄≈0.23s：A01 淡出中 + A02/A04 满亮 → 橙红星芒+冲击环同时可见）。`m2watch_due` 单测与 `--help`/注释同步更新；帧数/规则结局不变（PASS frames=317）。

## 5. 测试与门禁

- `cargo test -p desktop --bin desktop slg --offline`：**90 passed / 0 failed**（旧 89；`tests/mod.rs` 的 `m2_beam_fx_states_…` 更新为真实表 1.0s 口径：0.67s 时 age 仍在寿命内、槽1命中后再 0.25s 槽0已越过 1.0s 而槽1仍在窗口内）。
- `real3d.rs` 单测（新增/更新）：
  - `hit_stage_alpha_matches_ceffect_update_fade_in_hold_fade_out`（合成段：起始/淡入/保持/淡出/边界与 NaN/∞）；
  - `hit_plan_sequences_multiple_real_mesh_stages_and_expires_at_total_life`（合成 3 段：仅淡入首段→多段同显→先结束段消失→0.6s 总寿命过期、失败段跳过且总寿命不变、全失败/未到起始偏移不画、核心最后）；
  - `real_hit_table_parses_six_stages_with_real_timings_and_all_meshes_load`（真实表 6 段名/时序/模型下标/三角数/贴图/加法无光照/视觉归一化/alpha 曲线/各 age 的可见段序列/1.0s 过期/info 明示近似）；
  - `m2watch_view_moves_mu101_next_to_mu201_and_frames_both`（见 §1）；
  - `beam_plan_uses_real_mesh_instances_from_start_to_progress_head`（旧 12+2 断言 + 束身 10 段位置/局部 X=屏幕光束方向/局部 Y 朝上/覆盖长度=段长×1.25/粗细=216/槽1 0.86×/progress=0 与正对相机退化）；
  - `plan_effect_draws_empty_without_active_slots_and_hit`（空/过期→0；双槽 38；命中 age=0.25 时槽0先出 4 个命中 draw（A01→A02→A04→核心）+ 槽1 24；age=0 无命中段；默认相机路径仍可规划）。
- `cargo test -p fmt-x --offline`：**25 passed**（4 unit + 14 real_data + 7 text_synthetic；新增 `real_hit_sequence_and_alt_beam_effect_meshes_load_statically` 钉住 6 段命中网格/两张贴图 + A02/B01/C01 可静态加载与尺寸/三角数）。
- `tools/verify/check_slg_gate.py`（release exe）：**8/8 PASS**——slg_m2_beam_selftest、slg_hud_selftest、behavior_evidence 21 passed、input_audit 11 passed、hud_fade_unit 1、hud_unit 8、rat_clock_unit 1、third_direction --strict PASS。**默认 M1 局（beam_shots==0）仍 0 个 FX draw**（`plan_effect_draws(&[])` 为空，`beam_fx_states` 为空，默认路线/HUD 哈希全部不变）。

## 6. 真机验收（最终 release）

- 最终源码 mtime 后重建：`target\release\desktop.exe` **2026-12-21 02:44:31，9,856,000 B，SHA256 `A5135AA6600EE1AC726674A054412E76B2ED792B9A9EE031639DFB2795D6F618`**（`build_release.ps1` 判定「二进制比最后一次改动新」）。未 commit/push（HEAD 仍 `e511600`）。
- 命令：`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_fx_v2_final`，`target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2watch --max-frames 650`，日志 `_tmp\fx_v2_m2watch_final.log`（与 02:41:43 首次构建的 `_tmp\slg_shots_fx_v2_run1` 9 张图哈希逐字节一致——确定性）。
- 结果：**exit 0，`[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=317 shots=9`**。
- 日志 `[SLG-CAM]`（节选）：`… 选中 yaw=125.0° pitch=-16.0° d=2451.0（cam1/cam2 同设，active 不切；NDC x[-0.540,0.860] y[-0.303,0.543]；逻辑屏 640×480 包围盒 x[147.1,595.2] y[109.6,312.6]）；候选：[yaw=125°→d=2451.0/…/中心距1.150NDC【选中】；yaw=90°→d=1945.0/…/0.899NDC；yaw=60°→d=2326.0/…/1.131NDC；yaw=45°→d=2644.7/…/1.216NDC] …`
- 时点：01_launch 0.022s HP=30000 alive；02_slot1_request 1.025s HP=30000；03_slot0_hit 3.242s HP=16001 alive=true；04_slot1_kill 4.275s HP=0 alive=false。
- `[SLG-FX]` draw 数变化（battle_elapsed）：`0→14@0.001 →24@0.003 →38@1.008 →48@1.025 →24@3.008 →28@3.092 →29@3.142 →32@3.225 →33@3.292 →36@3.342 →33@3.358 →34@3.425 →31@3.492 →28@3.625 →27@3.742 →26@3.892 →0@4.025 →4@4.108 →5@4.158 →8@4.225 →9@4.308 →12@4.358 →9@4.375 →10@4.425 →7@4.508`。解读：0.001 枪口星芒 14（12 trail+头+枪口，progress≈0 无束身）→0.003 槽0 body 10 段=24；1.008 槽1 请求→+14=38；1.025 槽1 获得进度→+10 束身=48（双槽均飞行，每槽 24）；3.008 槽0 命中、槽1 仍飞 24；3.092（age≈0.084）A01 淡入起；之后随真实表各段依次出现/结束（峰值 36@3.342 = 槽1 24 + A01..A05+核心等 12）；4.025 槽1 命中清空飞行、age=0 无命中段→0；4.108（age≈0.083）槽1 命中 A01 起→4；…；4.508 后约 5.0s 全部过期归 0。
- **四张 m2watch 图（`_tmp\slg_shots_fx_v2_final\`，均 640×480；全 SHA256）**：
  - `slg_0111_m2watch_01_launch.png` **C63BF9329D28C7D5A2F8DDE317A3927A95C6023D719315587DFDD76CF420DB36** —— MU101 处蓝白星芒（发射瞬间），右上是照亮后的 MU201（绿色舰体+橙色引擎）更大更亮。
  - `slg_0111_m2watch_02_slot1_request.png` **8613B54F3AD69DFEE091BFFFBC837873AC9AFC234E25AF8A6172402264BCB6DA** —— 从左侧 MU101 向右上 MU201 延伸的**连续蓝白光束**（真实 oe130A02 横向光束 + 星芒头部；槽1 枪口第二颗星芒）。
  - `slg_0111_m2watch_03_slot0_hit.png` **2B2BD4E22A8F777CE100A534BF3212C3D5029C6D1FEE175117ED6973251A8F30** —— 槽1 光束约 3/4 行程仍在飞；右侧 MU201 处真实橙红命中爆炸（burst + ring + 白热核心，A01 淡出中/A02 满亮/A04 满亮）。
  - `slg_0111_m2watch_04_slot1_kill.png` **000AA77CFB1E49A5376804A30C2341D20819D56C1135CCA1EFC665848F8B3975** —— 槽1 命中后 ~0.25s：MU201 模型已消失，右侧原位一颗明亮橙红星芒爆炸+环；两槽光束均已结束；MU101 在左侧仍在；HUD 完整。
  - 已用 `read_image` 逐张目视 01/02/03/04：两舰（MU101 星芒所在处/右侧 MU201）比旧图更大更亮，光束连续、爆炸位置正确（在 MU201 3D 位置），HUD 顶栏/左侧槽位/底栏清晰未被 3D/爆炸遮挡，无黑块/错位。
- **同次 m2watch 运行的既有 5 张**（相机改变后 02..05 哈希变化，供主代理更新台账；01_waiting 不变）：
  - `slg_0111_01_waiting.png` **3FCE77E7C8B4947974C277D24515087E7E30308FE7A2C72A362766C8A59E0A2E**（不变）
  - `slg_0111_02_after_command.png` **F26DEDF63E58CDC4BB892F0B2113841F7958E52AC108D80C7000CF3A6F998F48**
  - `slg_0111_03_mid.png` **AC6B50F4BEA9FC58BB88E0231BAC463E8EBE47EADA6842026D7685233D866BA4**
  - `slg_0111_04_verdict.png` **2FB50941220FAB79D4BF04BFAE5B0D5F8F63C6EB891E1117C3515C3DC6CBAB57**
  - `slg_0111_05_finished.png` **660D5C50896F683AB02C5EE5C7E82EE16D54A37E3F4D110156E8C86D460216F6**

## 7. 改动文件 / 诚实限制

- 改动：`apps/desktop/src/modes/slg/real3d.rs`（机位候选/命中表解析连播/束身）、`slg/scene.rs`（m2watch 日志候选、FX 日志文案）、`slg/tests/mod.rs`（1.0s 寿命口径）、`debug/slg.rs`（03/04 截图门槛 3.24/4.26 + 单测/注释）、`debug/mod.rs`（--help m2watch 说明）、`crates/fmt-x/tests/real_data.rs`（新增真实命中/备选束身网格可加载测试）、`docs/220`（顶部指向本文的后续说明）、新增 `docs/221`。未改 `tools/verify/check_slg_*.py`，未新增 InputEvent 站点，未 commit/push。
- 限制（仍是静态首帧近似，非 CEffect 1:1）：
  1. 未解析 `oe521A01..06_motion_0.x` / `oe130A02_motion_0.x` 的缩放/旋转关键帧；每段只画静态 `_0.x` 网格，按 `base_scale·(0.75+0.65k)` 统一放大（真实 motion 缩放值未采用）。
  2. 未实现粒子发射器、随机旋转/抖动、原版逐帧颜色/混合状态、音效；命中 alpha 曲线按原版 `CEffect::Update` 公式但用我们自己的 `tint` 乘 `material.diffuse` 实现。
  3. 各命中段网格视觉尺寸做了归一化（±200 burst 与 ±850 ring 原网格尺度不同）；束身沿屏幕光束等分 10 段、粗细 216 世界单位、星芒/核心尺度均为展示近似放大（原版光效小得多）。
  4. `oe130B01/oe130C01` 已验证可加载但未使用；`oe130A02` 的两张交叉 quad 在 billboard 下仅 XY 那张面向相机、XZ 张侧向不可见，属有意取向。
  5. `oe521A.tbl` 的 `#5`（`GetIntFromIdx(5)`，本表无该 ordinal）未使用（原版用于动画索引之类；本静态近似不涉及）。

## 主代理复核收口（2026-12-21 02:52 后）

- 代码提交 `f53efa4`；台账重钉 `f53efa4`（remap 52 条 39 漂移，behavior_evidence 21 passed）；docs/220/221 随后提交。
- 主代理用提交后的代码重建最终 release exe：**2026-12-21 02:52:23，9,856,000 B，SHA256 `F488B4400DB5DA12DB4E1A8BC24EBB3C67F32B1ACCF1C6A6533C651CB2DB093A`**（build_release 判定新于 `f53efa4`）。
- 在最终 exe 上重跑 m2watch：exit 0，PASS outcome=Some(GameOver) frames=317 shots=9；图在 `_tmp/slg_shots_fx_v2_final2/`，四张额外图哈希与 agent 报告一致：01_launch `C63BF9329D28C7D5`、02_slot1_request `8613B54F3AD69DFE`、03_slot0_hit `2B2BD4E22A8F777C`、04_slot1_kill `000AA77CFB1E49A5`；日志 `_tmp/slg_sandbox_fx_v2_final.log` 确认选中 `yaw=125.0° pitch=-16.0° d=2451.0`。最终 exe 上 `check_slg_gate.py` **8/8 PASS**（exit 0；默认路线/HUD/beam 既有哈希全部不变）。
- 主代理目视 `02_slot1_request` / `03_slot0_hit` / `04_slot1_kill`：画面已明显更好看——左中 MU101 蓝白星芒，右上 MU201 舰体（橙黄引擎舱清晰可见）在星空+小行星背景中；一条**连续、明亮、蓝白色的光束**从左下斜射到右上目标，命中点出现大型橙红/白热星芒爆炸+冲击环，尾帧敌舰消失仅余爆炸火光，HUD 仍清晰压顶。这是本轮“精彩战斗”观感的核心增量。
- 仍诚实：以上均为静态首帧网格/真实贴图 + 展示尺度近似；不是原版 CEffect 1:1；仅 m2watch（debug）路线默认启用真实光束切片，正式默认 M1 局（beam_shots==0）无 FX、仍是占位规则。
