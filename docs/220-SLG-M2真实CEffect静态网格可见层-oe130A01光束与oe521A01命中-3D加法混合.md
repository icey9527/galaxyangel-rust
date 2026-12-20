# docs/220 SLG M2 0x1002 真实 CEffect 静态网格可见层（oe130A01 光束 + oe521A01 命中，3D 加法混合）

> **后续（docs/221）**：本文是 commit `9a6975a` 阶段（yaw=0° / d=2771.8 / 单段 oe521A01 0.6s）的记录。
> 第二轮增强已把 `m2watch` 机位改为原版 cam1 朝向 yaw=125°（d≈2451.0，NDC 边距 0.86）、束身加真实
> `oe130A02.mox`（横向蓝光束，10 段 billboard）、命中按真实 `oe521A.tbl` 六段 `oe521A01..06.mox`
> 起播/淡入/保持/淡出连播 1.0s。本文的哈希/距离/段数/`FX_HIT_LIFETIME=0.6` 等均为旧值，以上以 docs/221 为准。

> 2026-12-21（Round 49，子代理 impl-beameffect）。目标：让真实 0x1002 光束在真机 `--cam-script m2watch` 画面里**可见**。
> **结论：真实 CEffect 资源可见（非手绘假贴图）；但只是静态首帧近似，不是原版 CEffect 1:1。**
> 仅规则层 `beam_shots>0` 且飞行中/命中后 0.6s 内提交 effect draw；默认 M1 局（`beam_shots==0`）不提交任何 effect draw。

## 1. 真实资源与只读探测

| 用途 | SPAPARAM → Effects id | 表 / mox | `.x`（`fmt_x::load_static_x_effect`） | 贴图（24bpp BMP） |
|---|---|---|---|---|
| 光束/枪口 | `#214 SLG_EFFECT_MUZZLE_SmallLaser000` → **130** | `oe130A.tbl` Effect0 → `oe130A01.mox` | `[Mesh] #0 = oe130A01_0.x`：3 张交叉 quad（XY/XZ/YZ 平面，每张 ±10.5 世界单位 → 21×21×21），12 顶点 / 6 三角 | `oe130U00.bmp` 128×128（蓝白星芒） |
| 命中 | `#215 SLG_EFFECT_SPATTACK_GA002_000` → **520** | `oe521A.tbl` Effect0 → `oe521A01.mox` | `[Mesh] #0 = oe521A01_0.x`：3 张 ±320 世界单位 quad（各自带真实旋转+平移帧矩阵），6 三角 | `oe521U00.bmp` 128×128（橙色爆炸星芒） |

- 探测全部只读 `D:\ga\Dat`（`tools/iidx_dump.py` 的 `find_file/read_payload` 读 `gadat020.pak`），**未解包/回封** `D:\ga\Dat`。
- `.mox` 是 IIDX：`[Motion] #0 = oe130A01_motion_0.x`、`[Mesh] #0/#Num/Frame`、`[Description] Light=0`。
  两资源都是**动画帧格式**（`oe130A01_motion_0.x` 有 3 组 `AnimationKey`：旋转 quaternion / 缩放 0→0.193→0.372 / 平移 0；`oe521A01_motion_0.x` 每 quad 各有 rotation/scale/translation 三组关键帧）。
  **本实现只取静态网格 + 静态贴图**，不解析 motion 关键帧。
- **关键实测（占位矩阵）**：`oe130A01_0.x`（以及 `oe130A02_0.x` / `oe130B01_0.x` / `oe050A01_0.x`）的 `FrameTransformMatrix` 是 `3×3 全零 + 末尾 1.0` 的占位值；普通 `fmt_x::load_static_x` 应用它会把 12 个顶点全部压到原点（网格消失）。`oe521A01_0.x` 的帧矩阵则是真实非零旋转/平移（不能跳过）。
  → 新增 `fmt_x::load_static_x_effect`：仅把「3×3 块全零」的帧矩阵替换为单位阵，其余帧矩阵原样应用；`load_static_x` 对普通模型语义不变。

## 2. 实现（改动文件）

### crates/fmt-x
- `src/xof.rs` 新增 `load_static_x_effect(bytes)` + `neutralize_placeholder_frame_matrices`（递归 Frame 树）；`src/lib.rs` 导出。
- `tests/real_data.rs` 新增 `real_effect_meshes_and_texture_load_with_placeholder_frames_ignored`：真实 `oe130A01_0.x`（12 原始顶点 / 6 三角 / 18 展开角顶点 / 包围盒 ±10.5）、`oe521A01_0.x`（3 quad / 6 三角）、两张 128×128 BMP、mox schema（`Light=0`、`oe130A01_0.x` / `oe521A01_0.x`）；并断言普通 `load_static_x` 仍被占位矩阵压成 0。
- `tests/text_synthetic.rs` 新增 `effect_loader_ignores_zero_placeholder_frame_matrix`：合成文本 `.x` 验证「全零 3×3 → 单位阵；非零平移矩阵照常生效」。

### crates/rt-gfx（3D 加法混合 FX 管线）
- `src/renderer3d.rs`：`Material3d` 新增 `pub additive: bool`（默认 `false`）；`Gfx3d` 新增 `pipeline_additive` 并在 `Gfx3d::new` 用同一着色器/布局构建：
  色 `SrcAlpha/One + Add`、alpha `One/One + Add`、`depth_write_enabled=false`、`depth_compare=LessEqual`。不透明 `pipeline` 原样（`blend=None`、写深度、`Less`）。把原内联管线创建抽成 `build_3d_pipeline(...)`。
- `src/renderer.rs::record_3d_batches`：按每条 draw 的 `material.additive` 切管线（首次绑 frame bind group；两管线布局相同，object 动态 offset 不变）。
- 为什么需要：真实 CEffect 贴图是 24bpp BMP（`fmt_x::decode_bmp` 输出 alpha=255、黑底）；用原不透明 3D 管线会把整张 quad 画成黑块，只有加法混合才能把黑底当透明并让多张交叉 quad / 多实例累加发光。
- 其他 `Material3d { ... }` 字面量补 `additive: false`：`apps/desktop/src/modes/debug/d3.rs`、`crates/rt-gfx/src/renderer3d.rs` 测试。

### apps/desktop（SlgReal3d + SlgScene）
- `real3d.rs`：
  - 新增 `BeamFxState`（`attacker_id/target_id/slot0_progress/slot1_progress/slot0_hit_age/slot1_hit_age`）与 `FxDrawCpu { model, world, tint }`。
  - 真实资产加载：`SlgReal3d::load` 用改造后的 `load_model(..., effect=true)`（`load_static_x_effect` + `lighting=false` + `additive=true`）加载 `oe130A01.mox` / `oe521A01.mox` 到**独立** `fx_models` / `fx_gpu_models`（不进 `models`/`draws`/顶点计数，不改变既有单位/小行星测试与绘制）。失败只记 warning，`draw_effects` 自然为空。`upload`/`release_gpu` 一并管理 fx 网格（失败全回滚）。
  - 纯函数：`beam_head_pos(start,end,progress)`（`sub_457CA0` 的线性插值，clamp 到 0..1、NaN→start）；`beam_plan`（起点→头部均匀排布 12 个真实 `oe130A01` 实例 + 头部亮斑 + 枪口闪光；越靠头越大越亮；槽 1 略小 0.86×）；`hit_plan`（命中后 0.6s 内：真实 `oe521A01` 随 age 放大/变暗 + 目标点 `oe130A01` 亮斑；`age<0`/NaN/`>=FX_HIT_LIFETIME` 不画）。
  - `plan_effect_draws`：用 `attacker_id`/`target_id` 查 **3D 实例世界平移**（`world.transform_point([0,0,0])`；m2watch 调试移动后自动跟随），不读规则层 `M1Unit.pos`。目标已阵亡仍用其 3D 实例位置做命中点。
  - `draw_effects(renderer, fx)`：在 `draw()` 之后、`end_frame` 之前对每个 part `draw_mesh3d`；`material.diffuse` RGB 乘 `tint`；缺真实贴图则跳过；`fx` 为空时完全不提交 draw（也不重复 set camera/lights）。返回本帧提交的 mesh draw 数。
  - `info` 明示：`M2 0x1002 CEffect 静态首帧近似（真实资产 oe130A01.mox（1 part / 18 展开顶点 / 6 三角 / 贴图 oe130u00.bmp） + oe521A01.mox（3 part / 18 展开顶点 / 6 三角 / 贴图 oe521u00.bmp）；3D 加法混合；未实现原版 CEffect 关键帧/旋转/粒子/混合/音效，沿光束重复同一真实网格且展示尺度经放大，非 1:1）`。
- `rules.rs::CombatStats` 新增（仅可视计时，不改任何规则/伤害）：`beam_target_mu: Option<String>`（开火当帧记录真实目标）、`beam_hit_at` / `beam_slot1_hit_at: Option<f32>`（命中分支记录 `battle_elapsed`）。
- `scene.rs`：
  - `step_beam_unit`：开火分支写 `beam_target_mu` 并清命中时刻；槽 0/槽 1 命中分支写 `beam_hit_at` / `beam_slot1_hit_at = Some(self.battle_elapsed)`（不触碰 SP/燃料/HP/门控）。
  - `SlgScene::beam_fx_states()`：仅 `combat.beam_shots>0` 的单位产生条目；槽 0 飞行中 `progress = clamp(beam_flight/(Q+760×0.001),0,1)`，命中后 `progress=None` 且 `hit_age = battle_elapsed − beam_hit_at`；槽 1 仅 `beam_slot1_requested && !beam_slot1_hit_done` 时给 `progress = clamp(beam_slot1_flight/3.0,0,1)`；命中后给 `hit_age`。无活动槽且无命中年龄 → 不产生条目。
  - `SlgScene::sprites()`：每帧采集 `fx_inputs` → `r3d.draw()` 后 `r3d.draw_effects()`；draw 数变化时打印 `[SLG-FX]` 一行（默认局 0→0 无日志）。
- **未新增任何 `InputEvent` 分支/字段**（`input_audit` 11 passed；`behavior_evidence` 21 passed）。
- 未改 `tools/verify/check_slg_*.py`。

## 3. 触发/时序（与规则一一对应）

- 默认 M1 局：全部单位 `beam_shots==0` → `beam_fx_states()` 空 → **0 个 effect draw**、无 `[SLG-FX]` 日志 → 截图逐字节不变。
- 开火当帧（`[M2-0x1002] 光束槽0发射`）：`slot0_progress ≈ 0` → 枪口处 14 个 `oe130A01` draw（12 轨迹 + 头 + 枪口，进度 0 时都聚在起点 → 可见蓝白星芒）。
- 槽 0 飞行：头部 = `start + (end−start)·progress`（`start/end` 为 3D 实例世界平移，m2watch 下 = `MU101'`/`MU201`），轨迹从枪口铺到头部 → 随 `battle_elapsed` 前进（真实 `beam_flight` 计时，不是墙钟）。
- 开火持续 >1.0s（`beam_slot1_requested`）后：槽 1 也出现 `progress≈0` 的枪口星芒；随后两槽各自按 `beam_flight`/`beam_slot1_flight` 独立推进。
- 槽 0 命中：`slot0_progress=None`，目标点进入 0.6s 的 `oe521A01` 命中闪光；槽 1 仍飞（18 个 draw = 槽1 14 + 命中 2 + 槽0 已无）。
- 槽 1 命中（目标阵亡）：`slot1_progress=None`，仅剩目标点 `oe521A01` 4 个 draw（3 part + 1 个 `oe130A01` 亮斑）；0.6s 后过期归 0。

## 4. 单测

`cargo test -p desktop --bin desktop slg --offline`：**89 passed / 0 failed**（原 83 + 新增 6：real3d 5 个 + tests/mod.rs 1 个）。
- `real3d::tests::beam_head_pos_is_sub_457ca0_linear_progress_and_clamped`：p=0/0.25/0.5/1、越界 clamp、NaN→start。
- `real3d::tests::beam_plan_uses_real_mesh_instances_from_start_to_progress_head`：12 个轨迹实例位置/scale/tint 单调性、头部=插值进度点、枪口固定起点、p=0 全部聚到起点、槽 1 0.86×。
- `real3d::tests::hit_plan_fades_grows_and_expires_for_distant_route`：命中 2 个 draw（`oe521A01` model=1 + `oe130A01`）、位置、tint 衰减、scale 增长、0.6s/负/NaN/∞ 过期为空。
- `real3d::tests::real_effect_assets_load_into_separate_fx_models_without_changing_unit_counts`：真实资产加载 `oe130A01.mox`+`oe521A01.mox`（1 part/6 三角/18 顶点/±10.5；3 part/6 三角）、贴图 `oe130u00.bmp`/`oe521u00.bmp` 128×128、`models.len()` 仍 10 / `draws` 仍 23、info 明示近似边界。
- `real3d::tests::plan_effect_draws_empty_without_active_slots_and_hit`：空输入/过期命中/缺单位 → 空；m2watch 机位下进度 0.5 头部 = `MU201.x+750`；命中位于 `MU201` 位置；默认 cam1（未移实例）中点 = −4250。
- `tests::m2_beam_fx_states_follow_real_0x1002_timers_and_are_empty_without_beam`（无 GPU）：默认/仅摆位 → 空；开火→进度≈0；1.0s→槽0≈0.33、槽1≈0；3.0s→槽0 命中年龄≈0、槽1≈0.67；+0.6s 槽0 年龄过期而槽1 仍飞；槽1 命中→年龄≈0、槽0>0.9、目标仍记 MU201。

其他：`cargo test -p fmt-x --offline` **24 passed**（4 unit + 13 real_data + 7 text_synthetic）；`cargo test -p rt-gfx --offline` **176 + 4 passed**（含无窗口 wgpu `gpu_3d_pipeline_renders_lit_textured_triangle`：在同一 stage 追加第二条 `additive=true` 纯蓝三角形，断言底层绿色保留且蓝通道 +255 → 确认真的走了加法 FX 管线，而不是不透明覆盖或没画）；`behavior_evidence` **21 passed**；`input_audit` **11 passed**；HUD 单测 8 / rat_clock 1 / hud_fade 1 passed；`check_third_direction.py --strict` **方向③全部已登记**。

## 5. 真机验收（release）

- 构建：`powershell -ExecutionPolicy Bypass -File tools/build_release.ps1` → `target\release\desktop.exe`，9,832,448 B，mtime 2026-12-21 02:03:19，SHA256 `CADDC821758AB807DC2C2FB8A3439E3F83401D1B97A53EEDB3DB0FC44BA7F0FF`；脚本判定「二进制比最后一次改动新」。
- 命令：`target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2watch --max-frames 650`，`GA_SAVE_DIR=D:\ga`、`GA_SHOT_DIR=D:\ga_remake\_tmp\slg_shots_beamfx_final`（两轮 exe 逐字节同图：首次 01:55:28 build 的 `_tmp/slg_shots_beamfx` 与最终 02:03:19 build 的 `_tmp/slg_shots_beamfx_final` 四张 m2watch 图及 5 张既有图哈希完全一致）。
- 结果：**exit 0，PASS outcome=Some(GameOver) phase=Done frames=317 shots=9**；日志 `_tmp/beamfx_m2watch_final.log`。
- `[SLG-FX]` / 时点关键日志（节选）：
  - `[SLG-FX] … draw 数 0 → 14（battle_elapsed=0.001s …）`；时点 `01_launch：battle_elapsed=0.022s MU201 HP=30000 alive=true`
  - `[SLG-FX] … 14 → 28（battle_elapsed=1.008s …）`；时点 `02_slot1_request：battle_elapsed=1.025s MU201 HP=30000 alive=true`
  - `[SLG-FX] … 28 → 18（battle_elapsed=3.008s …）`；时点 `03_slot0_hit：battle_elapsed=3.042s MU201 HP=16001 alive=true`
  - `[SLG-FX] … 18 → 14（battle_elapsed=3.625s …）`（槽 0 命中闪光 0.6s 过期 → 只剩槽 1 光束）
  - `[SLG-FX] … 14 → 4（battle_elapsed=4.025s …）`；时点 `04_slot1_kill：battle_elapsed=4.058s MU201 HP=0 alive=false`
  - `[SLG-3D] … 模型 10，draws 23 …`（effect 不进单位/小行星计数）；info 末尾含静态首帧近似声明（见 §2）。
- 四张 `m2watch` 截图（`_tmp/slg_shots_beamfx_final/`，均为 640×480，SHA256 前 16 位）：
  - `slg_0111_m2watch_01_launch.png` **A8B3D49F35248519**：MU101 处蓝白星芒（发射/枪口光斑；进度≈0，轨迹聚于起点）。
  - `slg_0111_m2watch_02_slot1_request.png` **C1C1FC1D4A06E772**：从 MU101（右）向 MU201（左）约 1/3 行程的蓝白点串光束（真实 `oe130A01` 12+ 实例加法叠加）+ 槽1 枪口星芒。
  - `slg_0111_m2watch_03_slot0_hit.png` **D759AB3230C1DE13**：MU201 处橙红星芒（真实 `oe521A01` 命中闪光）+ 仍在飞向 MU201 的槽1 蓝白光束（约 2/3 行程）。
  - `slg_0111_m2watch_04_slot1_kill.png` **F3328EA6036FA33A**：MU201 处橙红星芒（槽1 命中）、MU201 模型消失、两槽光束均已结束。
  - 目视已用 `read_image` 逐张看过：四张均清晰可见上列星芒/光束；HUD 仍叠在最上层。
  - 同次 5 张既有图哈希（供主代理更新台账）：`slg_0111_01_waiting.png` **3FCE77E7C8B49479**（不变）；`02_after_command` **7712A58AE8FEB3EB**；`03_mid` **A852922C597920AC**；`04_verdict` **01B7C82F5022BFEF**；`05_finished` **9EB314E7ACD1AFF0**。
- 既有门禁（未修改脚本）用新 exe 重跑：
  - `tools/verify/check_slg_hud.py`：**通过 102 / 失败 0，exit 0**（设 `PYTHONIOENCODING=utf-8` 复跑；10 条 HUD/默认路线截图哈希全部保持。若控制台是 GBK，脚本末尾打印 ✅ 会 UnicodeEncodeError —— 仅输出编码问题）。
  - `tools/verify/check_slg_m2_beam.py`（`PYTHONIOENCODING=utf-8`）：**通过断言 39 / 失败 0，exit 0**——beamtest 5 图、默认 0111 4 图、0121 result 图哈希全部不变。beamtest 日志已有 `[SLG-FX] 0→14→28→18→14→4`（draw 已提交），但默认 cam1（焦点 MU103，d=523）下 MU101↔MU201 的星芒不在可见像素上，故哈希不变；**要看可见效果必须用 `m2watch`**。

## 6. 诚实限制（不是原版 CEffect 1:1）

1. **只取静态首网格/静态贴图**：`oe130A01.mox [Mesh] #0`、`oe521A01.mox [Mesh] #0`；未解析 `*_motion_0.x` 的旋转/缩放/平移关键帧、`[LOD]`、`EffectsA/B/C` 变体（A01/A02/… 全部帧时序）、`oe521A02..06` 的命中分阶段。
2. **未实现**：CEffect 粒子发射器（`oe050A03` 等的 `[Particle]/[Emitter]/[Anim_0]`）、随机旋转、逐帧透明度/混合权重、音效（`sub_491FD0` SE）、原版 `sub_457CA0` 里光束对象 `this+556` 模型本体与 `this+132` 旋转矩阵。
3. **沿光束排布重复网格 + 放大展示尺度是近似**：原版 motion 把 `oe130A01` 放大到 0.372×21≈7.8 世界单位（在 m2watch d≈2771.8 下 <3px 不可见）。本实现把同一真实 `oe130A01` 网格放大到 6×/8.5×（≈126/178 世界单位）并在枪口→头部间铺 12 个实例，让「光束」可见；命中 `oe521A01` 用 0.55×320×2 基线（0.75→1.40 倍）并 0.6s 淡出。**这些只是展示近似，不是原版关键帧/尺度数值**。
4. **命中目标**：使用开火当帧记录的真实目标（`beam_target_mu`）的 3D 实例位置；未实现槽 1 独立重新索敌（`sub_484A40` 每槽刷新）导致的不同目标。
5. **depth 语义**：加法 FX 管线 `LessEqual` + 不写深度；与遮挡物的前后关系只按现有 3D 深度缓冲判断（不做原版透明排序/粒子深度）。
6. **规则层仍为切片**：`beam_shots==0` 单发上限、无连射/SP 回充；本改动只加可视特效，不改任何战斗规则/伤害/燃料/命中门限。

## 7. 下一步（建议）

- 若要更接近原版：解码 `*_motion_0.x` 关键帧（quaternion→矩阵、scale/translation 插值）按 `battle_elapsed` 采样；按 `oe130A.tbl`/`oe521A.tbl` 的 `EffectN` 起始/时长字段实现多段命中闪光；用 `oe050A03` 的 Particle/Anim 表做爆炸粒子。
- 主代理需更新截图哈希台账/门禁：`m2watch` 5 图（上面 5 个新哈希）+ 可能在 `check_slg_m2_beam.py` 加 `[SLG-FX]` 断言或 m2watch 哈希；既有 `check_slg_hud.py`/`check_slg_m2_beam.py` 断言无需改动（本次实测全部仍通过）。

## 主代理复核收口（2026-12-21 02:07 后）

- 代码提交 `9a6975a`；台账重钉基线 `9a6975a`（behavior_evidence 21 passed）；docs/220 随本段提交推送。
- 主代理重建最终 release exe：**2026-12-21 02:07:42，9,832,448 B，SHA256 `EB5D2B34B2C9B41258EBA365E9261D0C42B3FD7C2ADF118F054B61020DEB75CC`**（build_release 确认新于 `9a6975a`）。
- 最终 exe 上重跑 m2watch：exit 0，PASS outcome=Some(GameOver) frames=317 shots=9（日志 `_tmp/slg_sandbox_m2watch_beamfx_final.log`，图 `_tmp/slg_shots_beamfx_final2/`）；四张额外图哈希与 §4 相同：01_launch `A8B3D49F35248519`、02_slot1_request `C1C1FC1D4A06E772`、03_slot0_hit `D759AB3230C1DE13`、04_slot1_kill `F3328EA6036FA33A`。
- 主代理目视 `02_slot1_request` 与 `03_slot0_hit`：真实蓝白星芒串成一条横向光束从左侧 MU101 射向右侧头部，命中帧在左侧目标处出现橙红色星芒爆炸（真实 `oe521A01` 贴图/网格，加法混合），HUD 仍压最上层；这是真正“看得见的光束/命中爆炸”里程碑，但仍是静态首帧网格近似（见 §5 限制），不能称原版 CEffect 1:1。
- 最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**，既有默认路线/HUD/beam 39 断言全部通过（默认 M1 局无 beam_shots 不提交 FX，哈希不变）。
