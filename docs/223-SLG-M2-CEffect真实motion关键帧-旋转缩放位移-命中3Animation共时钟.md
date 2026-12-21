# docs/223 SLG M2 CEffect 真实 motion 关键帧（8 个 `*_motion_0.x`：四元数旋转 nlerp / scale / translation）

> 2026-12-21，子代理 `impl-motionfx2`。基线 HEAD = `9b4f796`（docs/222 之后）；**未 git commit / 未 push**。
> 只动视觉/解析：`crates/fmt-x`（新增 `motion.rs` + `xof.rs` 的 `Animation` 引用块/局部网格提取）、
> `apps/desktop/src/modes/slg/real3d.rs`（FX 绘制）、`scene.rs`（仅 `[SLG-FX]` 日志文案）、docs。
> **未改**规则/伤害/HP/SP/燃料/默认路线/相机公式/夹具/`tools/verify/check_slg_*.py`；**未新增 InputEvent 站点**。
> 结论：release 真机 `m2watch` **PASS frames=317 shots=9**、`m2battle` **PASS frames=357 shots=10**（均 exit 0）；
> 02/03/04 六张关键图目视确认光束/爆炸姿态随时间变化、锚定在真实枪口/头部/目标点、HUD 无遮挡。
> **默认 0111/0121、beamtest、HUD 十场景哈希全部不变**（verify 脚本 39/39、102/102）；m2watch/m2battle 含 FX 的图哈希改变（见 §5）。
> **仍非原版 1:1**：nlerp 近似 slerp；展示尺度按 motion 峰值归一（非原版世界尺度）；束身 3s 展示寿命/分段 billboard/白热核心/宽景倍率仍是展示近似；未实现粒子/音效/混合。

## 1. 格式与时间尺度的只读确证（复现证据，不重新猜）

- 8 个真实 motion 均在 `gadat020.pak`：`oe130A01_motion_0.x`、`oe130A02_motion_0.x`、`oe521A01..06_motion_0.x`；均为 `xof 0303bin 0032`，现有 `fmt_x::parse_xof` 能解析。
- **结构（实测，已用 `fmt_x::parse_motion_x` 在真实资产上断言）**：
  - 每个文件 **恰 1 个 `AnimationSet`**（名字 = 资源名，如 `oe521A01`）。
  - `oe130A01` / `oe130A02`：1 个 `Animation`（Ref `oe130U` / `oe131U`）；
  - `oe521A01/02/03`：**1 个 `AnimationSet` 内含 3 个 `Animation`**（Ref 分别 `oe521U_00_1..3` / `_4..6` / `_7..9`），**不是 3 个 AnimationSet**；
  - `oe521A04/05/06`：各 1 个 `Animation`（Ref `oe521U_21_1/2/3`）。
- `AnimationKey` 布局：`IntList(4)=[keyType,nKeys,0,nValuesPerKey]` → `FloatList(nValues)=首帧(t=0)值` → 重复 `nKeys-1` 次 `IntList(2)=[time_ms,nValues]` + `FloatList(nValues)`。keyType `0`=rotation（4 floats）、`1`=scale（3）、`2`=translation（3）。
  - `oe130A01/02`：31 keys，times 0,16,32,50,…,500 ms（0..0.5 s）；
  - `oe521A01..03`：每个 Animation 9 keys，times 0,32,65,100,133,166,200,233,266 ms（0..0.266 s）；
  - `oe521A04..06`：19 keys，times 0,32,65,…,600 ms（0..0.600 s）。
- **四元数顺序是 `(w,x,y,z)`**（实测：按此顺序代入旋转矩阵公式得到的三行 + 平移行与静态 `.x` 的 `FrameTransformMatrix` 完全一致；`tests/motion.rs::real_motion_t0_matches_static_frame_transform_matrices` 逐顶点对拍，误差 < 2e-2）。旋转矩阵（行主序、行向量约定 `p'=p*M`）：
  `row0=[1-2(y²+z²), 2(xy-zw), 2(xz+yw)]`、`row1=[2(xy+zw), 1-2(x²+z²), 2(yz-xw)]`、`row2=[2(xz-yw), 2(yz+xw), 1-2(x²+y²)]`；
  **scale 乘在矩阵的行上**（实测 `oe521A04` t=0 `scale=[3.8151,3.8151,1.0]` 与静态矩阵三行范数 `[3.82,3.815,1.0]` 一致）；平移在矩阵第 4 行。
- **关键帧是 Frame 的绝对局部变换，不是相对静态网格的增量**：`oe521A01..06_0.x` 的静态 `FrameTransformMatrix` 就是 `motion` 的 t=0 姿势（位置/旋转/缩放全等）；`oe130A01/02_0.x` 的静态矩阵是零占位。所以不能把关键帧矩阵乘在已烘焙的静态网格上（双重变换），必须用 **Frame 局部几何**（新 `fmt_x::load_static_x_animated`：把所有 `FrameTransformMatrix` 重置为单位阵、并记录每个 part 的所属 Frame 名）。
- 二进制 xof 的 `Animation` 目标引用 `Ref` 编码为**匿名花括号块** `{ <Frame 名> }`（`OBRACE NAME … CBRACE`），旧 `parse_xof` 直接跳过；本轮在 `xof.rs` 中让 `Animation` 的匿名块保留为 `Ref` 子节点（其它匿名块仍忽略，不影响静态网格提取）。
- `AnimationOptions = [1, 0]`（openclosed=1 → 非循环，超末帧夹末帧）。
- 时间尺度（继承调研结论；`Iks3DGrp.dll.asm` / EXE asm）：`tick × 0.001 = 秒`；`CEffect::Update(float)` 收实时秒，内部 `groupTime += dt`，子项 `elapsed = groupTime − start`、`UpdateMotion(handle, dt)` 原样传 `dt`；播放器 `time += dt*speed`（speed=1.0），采样器直接把秒与 key time 比较、非循环夹末帧；**没有 348 / 0.348 / 1000 倍率**（348 是光束飞行秒累加字段）。因此本实现 `t` 一律为**秒**，不乘任何系数。
- 真实 `oe521A.tbl` 各段（既有 `parse_hit_stages` 原样使用）：A01 start 0.067 / total 0.334；A02 0.200 / 0.467；A03 0.333 / 0.600；A04 0.133 / 0.733；A05 0.267 / 0.867；A06 0.400 / 1.000；总寿命 1.000 s。
  每段局部时间 `t_local = age − stage.start`（秒）；motion 采样 `t.clamp` 语义由采样器处理（`t<=首帧→首值`、区间插值、`t>=末帧→末值`）。A01–03 的 3 个 `Animation` 用**同一个** `t_local`；A04–06 各自 1 个 `Animation`。

## 2. `crates/fmt-x`

### 2.1 新增 `src/motion.rs`（`pub mod motion`，`lib.rs` 导出）

| 项 | 说明 |
|---|---|
| `parse_motion_x(bytes) -> Result<MotionFile, XError>` | `parse_xof` + `extract_motion_keys`；空/垃圾/无 `AnimationSet` 返回 `Err`（不 panic） |
| `extract_motion_keys(&XFile) -> Result<MotionFile, XError>` | 遍历顶层 `AnimationSet` |
| `MotionFile { sets }` / `MotionSet { name, animations }` | `first_set()`、`animation_for_frame(frame)`、`duration()`、`peak_scale()` |
| `MotionAnimation { target_frame, rotation: Vec<QuatKey>, scale: Vec<Vec3Key>, translation: Vec<Vec3Key>, open_closed }` | `duration()`；`sample(t_sec) -> MotionSample`（缺轨道回退单位四元数 / `[1,1,1]` / `[0,0,0]`）；`peak_scale()` |
| `QuatKey { time, quat: [f32;4] }` | 文件顺序 `(w,x,y,z)`，time 秒 |
| `Vec3Key { time, value: [f32;3] }` | time 秒 |
| `MotionSample { rotation, scale, translation }` | `IDENTITY`；`local_matrix() -> [[f32;4];4]`（`scale[i]×R[i]`，第 4 行平移；非有限 scale→1、translation→0；四元数归一化失败→单位） |
| `sample_vec3(&[Vec3Key], t)` / `sample_quat(&[QuatKey], t)` | 纯函数；空轨道 `None`；`t<=首帧`（含负 t / NaN / −∞）→首值；区间线性 / shortest-arc **nlerp**（dot<0 翻转后键、再归一化）；`t>=末帧`（含 +∞）→末值；单键任意 t→该键 |

严格校验（`extract_motion_keys` 返回 `XError`，不 panic）：
- `AnimationKey` 首项必须是长度 4 的 `IntList`；keyType 只允许 0/1/2；`nValuesPerKey` 必须等于 4/3/3；`zero flag` 必须 0（零值压缩不支持）；`nKeys>=1`；数据项数必须恰为 `2 + 2×(nKeys−1)`；
- 第 2 项为首帧 `FloatList(nVals)`；每帧 `IntList` 长度必须 2、`[time_ms, nVals]` 的 nVals 与 header 一致、`FloatList` 长度必须 nVals；**时间严格升序**（首帧隐式 t=0，之后每个 time_ms 必须大于前一帧）；所有关键帧值必须有限（NaN/Inf 拒绝）；
- 同一 `Animation` 内 `AnimationKey` 的 keyType 必须按 0/1/2 严格升序、不可重复；未知 keyType 拒绝；`Animation` 必须至少一个 key、必须有非空 `Ref`；`AnimationSet` 必须有名且有 Animation；
- 未知的其它子节点（如 `AnimationOptions`）忽略；`AnimationOptions` 的可选首值 `1` → `open_closed=true`。

### 2.2 `src/xof.rs` 新增

- `pub struct XAnimatedMesh { pub mesh: XStaticMesh, pub part_frames: Vec<String> }`；
- `extract_animated_mesh(&XFile) -> Result<XAnimatedMesh, XError>`（Extractor 记录当前 Frame 名到每个 part）；
- `load_static_x_animated(bytes) -> Result<XAnimatedMesh, XError>`：解析后把所有 `FrameTransformMatrix` 重置为单位阵 + 逐 part 记 Frame 名（**只用于 motion 播放**；`load_static_x` / `load_static_x_effect` 行为不变）；
- `skip_anonymous_block` 现在返回顶层第一个 NAME；`parse_contents` 只在 `node.kind == "Animation"` 时把它存为 `Ref` 子节点（其它节点的 children/values 不变 → 静态网格/既有测试不变）。

### 2.3 测试（`crates/fmt-x/tests/motion.rs`，新增 8 个）

- 真实：`real_eight_motion_files_parse_with_exact_structure_and_key_counts`（8 文件/AnimSet 数/Animation 数/Ref 名/轨道 key 数/首末时间/逐 ms 时间序列/open_closed）；`real_beam_motion_scale_rotation_and_translation_values`（A01 scale 0→1.8、四元数首末；A02 scale x 0→3.0 y/z 0→1.5、旋转恒 `(0.7071,0,0.7071,0)`、trans 恒 −0.01；采样/夹末帧/负 t）；`real_hit_motions_have_three_animations_and_real_scale_curves`（A01–03 各 1 AnimSet/3 Animation、scale 1→2@32ms→1、translation 首末；A04–06 1 Animation/19 keys/0.6s、scale 3.815/1.704→8.038）；`real_motion_t0_matches_static_frame_transform_matrices`（t=0 局部矩阵×局部顶点 == 静态烘焙顶点；局部 quad ±160；±10.5/±12）；
- 合成边界（不依赖真实数据）：`synthetic_sampling_handles_before_between_after_nan_and_infinity`（t<0/0/中点/键点/末帧/>末帧/+∞/−∞/NaN/空/单键）；`synthetic_quaternion_nlerp_is_shortest_arc_normalized_and_clamped`；`synthetic_motion_animation_sample_and_local_matrix_layout`（矩阵布局/行缩放/点变换/空轨道默认/非有限兜底）；`synthetic_parser_accepts_minimal_and_rejects_malformed_keys`（20+ 种畸形输入全部 `Err`）。

## 3. `apps/desktop/src/modes/slg/real3d.rs`（真实 motion 应用到 FX 绘制）

### 3.1 加载与回退

- `ModelCpu` 新增 `motion: Option<ModelMotion>`。`ModelMotion { animations: Vec<fmt_x::MotionAnimation>, duration, peak_scale }`，`animations[p] ↔ parts[p]`（每 part 绑定其 Frame 的 Animation；`A01–03` 3 个、其余 1 个），`peak_scalar()` = 各轴 scale 峰值最大（A01 1.8、A02 3.0、A01–03 hit 2.0、A04–06 8.0377）。
- `load_fx_model`：先按原逻辑加载静态网格（回退基线 + 贴图/材质），再 `bind_fx_motion` → `attach_fx_motion`：
  - 资源名 = `<mox 去 .mox>_motion_0.x`（`oe130A01.mox`→`oe130A01_motion_0.x`；mox 内无 motion 引用字段，实测 8 个按此命名全部命中）；
  - `parse_motion_x` 取 `AnimationSet` → `load_static_x_animated` 取 Frame 局部几何与 part→Frame 名 → 逐 part `animation_for_frame`；成功后把 parts 的顶点/索引换成局部几何（±160 quad），材质/贴图沿用静态加载结果（同一 Mesh 同一材质顺序）；
  - 任何一步失败（缺文件/解析失败/无 AnimSet/part 数不符/part 的 Frame 绑不上 Animation/局部网格为空）**只记 warning 并保持静态首帧回退**，不会留下半改状态，不崩；
  - 成功时 `fx_loaded` 摘要追加 `motion <名>_motion_0.x N Animation（keys/帧, 时长s, 峰值scale×X）`；info 明示 8 个文件、nlerp、t_local、末帧夹紧、0.266s/0.600s 等（真实资产运行 0 条 `[M2 特效]` warning）。
- `FxHitSlot` 新增 `motion: bool`；`base_scale` 口径：
  - 有 motion：`FX_HIT_TARGET_HALF_EXTENT(110) × FX_HIT_PEAK_GROWTH(1.4) / (局部网格最大坐标 160 × motion scale 峰值)` → **峰值 footprint = 154 世界单位**（= 旧版 `base_scale×(0.75+0.65k)` 在 k=1 的峰值），没有双重放大；
  - 无 motion 回退：旧公式 `110/ext`，`hit_plan` 仍乘 `(0.75+0.65k)`（旧行为）。
- `FxDrawCpu` 新增 `motion_t: Option<f32>`（秒）；`draw_effects` 对每个 part 用 `fx_motion_world(motion, motion_t, part, world) = 局部关键帧矩阵(part, t) × world`（行向量 `p'=p*local*world`）；无 motion / `motion_t=None` → `world` 原样。最终每帧乘 GPU 的 `Mat4` 仍只有一个矩阵，不新增 draw call/part。

### 3.2 采样时刻

| 对象 | `motion_t` | 说明 |
|---|---|---|
| 命中段（`hit_plan_with_motion`） | `max(0, age − stage.start)` | 每条可见段独立；A01–03 的 3 个 Animation 共用该 `t_local`；A01–03 duration 0.266 s（在淡出末段 0.266–0.267 s 之间自然夹末帧），A04–06 0.600 s；采样器对超末帧一律夹末帧（不循环） |
| 命中白热核心（展示辅助，`oe130A01`） | `age` | 保留旧 fade `0.75·(1−k)^0.8` 与 `(0.8+0.4k)` 展示缩放，除以 A01 峰值 1.8；`age≥0.5` 夹末帧 |
| 光束星芒（`beam_plan_animated`，`oe130A01`） | `elapsed = clamp(progress,0,1) × 3.0s` | `BeamFxState` 只带飞行进度；3.0 s 来自规则 `Q+760×0.001`（`FX_BEAM_FLIGHT_SECONDS`）；前 0.5 s 按关键帧 growth（scale 0→1.8），之后夹末帧直到 3.0 s 命中；旧 3 s 展示寿命保留 |
| 光束束身（`beam_body_plan`，`oe130A02`） | 同上 `elapsed` | rotation 恒 90°绕 Y、scale x 0→3.0 / y,z 0→1.5、translation 恒 (−0.01,0,0)；0.5 s 后夹末帧（束身持续到命中，末帧保持） |

- **重做/去除的启发式**：有 motion 的命中段 `world` 展示基线恒定 = `base_scale`（不再乘 `(0.75+0.65k)`）；真实尺寸变化由 scale 关键帧（1→2→1 或 3.8/1.7→8.04）与旋转/位移驱动。无 motion 的静态回退保留旧公式。
- **峰值归一化（诚实说明）**：旧实现为了看清把每段网格归一到 ±110 世界单位并随 k 放大到 154；新实现把"motion 峰值姿势"对齐到同一 footprint（154），因此：
  - 命中 A01–03：t=0 尺寸 77 → 32 ms 峰值 154 → 末帧 77（旧版是 82→154 单调增大；现在是真实脉冲）；
  - A04：73→154；A05/A06：33→154；真实翻译偏移 = `base_scale × translation`（A01 最大约 20 world、A04–06 约 5 world，相对锚点很小，不破坏目标锚定；核心锚点不动）。
- **束身展示基（docs/223 关键修正）**：A02 的 motion rotation 恒为 90°绕 Y，把网格局部 X（长度轴）转到局部 Z。因此带 motion 时 `beam_body_plan` 的展示基改为 `rows[0] = camera forward·sy`（另一交叉 quad 宽度）、`rows[1] = camera up·sy`（宽度）、`rows[2] = 屏幕上光束方向 right·sx`（**长度**）；乘上局部矩阵后长度 = `3.0 × sx × 24 = seg_len × 1.25`（峰值，与旧展示覆盖一致）、粗细 = `1.5 × sy × 24 = 24 × FX_BEAM_BODY_THICKNESS_SCALE`。`sx` 除以 `peak[0]=3.0`、`sy` 除以 `peak[1]=1.5` 做峰值归一。无 motion 回退的展示基与旧实现逐位相同（`rows[0]=right·sx, rows[1]=up·sy, rows[2]=forward·sy`）。
- **`fx_view_zoom`（m2battle 1.70）保留**：星芒/命中仍绕各自真实锚点把线性部分 ×zoom（`rows[3]` 不动）；束身带 motion 时新增 `scale_fx_thickness_motion` 只放大 `rows[0]/rows[1]`（横向两轴），**不放大 `rows[2]`（长度）**——长度仍是真实 `start→head` 进度；无 motion 回退仍用旧的 `scale_fx_thickness`（rows[1]/rows[2]）。默认/m2watch `fx_view_zoom=1.0` 不进入缩放分支。
- **`scene.rs`**：仅 `[SLG-FX]` 日志文案从「静态网格/静态首帧近似」改为「motion 关键帧/真实 `*_motion_0.x`」，draw 数/触发条件/规则输入未变（默认 `beam_shots==0` → `fx` 为空 → 仍 0 draw）。

### 3.3 诚实边界（不是原版 1:1）

- rotation 用 shortest-arc **nlerp** 再归一化（与 slerp 同端点、同路径，角速度略异，非逐位复刻 D3DXQuaternionSlerp）。
- 展示尺度是归一化的（见上），不是原版 CEffect 的世界尺度；束身依旧是 10 段相机朝向 billboard 拼出的连续束（不是原版一个网格一次 draw）；`oe130A01` 星芒实例数（12+头+枪口）与白热核心是展示近似。
- 光束以 `progress×3.0s` 作局部时间、0.5 s 后夹末帧——保留了旧 3 s 展示寿命（原版 CEffect 的实际分组/销毁时刻未在本轮重新逆向）。
- 未实现：粒子发射器、音效、多层动画混合/循环、顶点色、`AnimTicksPerSecond`（真实 8 文件无此块）。
- **发射瞬间的星芒变小是真实关键帧的结果**：A01 的 scale 从 0 起，t=0.022 s 时仅约 0.26（峰值 1.8 的 14%），再除以峰值归一后 `01_launch` 帧的枪口星芒只剩小亮点（旧静态首帧把它显示为满尺寸 1.0 是近似）；到 ~1 s 的 `02_slot1_request` 已夹末帧 1.8/1.8=1.0，与旧图同尺寸。

## 4. 测试（离线，全部 `--offline`）

| 命令 | 结果 |
|---|---|
| `cargo test -p fmt-x --offline` | lib 4 + **motion 8（新）** + real_data 14 + text_synthetic 7 = **33 passed**（旧 25 全过 + 8 新） |
| `cargo test -p rt-gfx --offline` | **176 passed** + Doc-tests **4 passed** |
| `cargo test -p desktop --bin desktop --offline slg` | **100 passed**（旧 98 + 新 2：`motion_hit_plan_samples_real_keyframes_clamps_end_and_drops_heuristic_growth`、`motion_beam_plan_uses_progress_time_real_keyframes_and_peak_normalized_display`） |
| `cargo test -p desktop --bin desktop --offline` | **1646 passed, 0 failed, 10 ignored**（旧 1644 + 新 2） |
| `python tools/verify/check_slg_gate.py` | **8/8 PASS**（slg_m2_beam_selftest / slg_hud_selftest / behavior_evidence / input_audit / hud_fade_unit / hud_unit / rat_clock_unit / third_direction） |
| gate 内各阶段 | m2 beam 自测 **39 断言/0 失败**；HUD 自测 **102 断言/0 失败**；`behavior_evidence` **21 passed**；`input_audit` **11 passed**；方向③ `--strict` PASS |

更新/新增的既有测试：
- `real_hit_table_parses_six_stages_with_real_timings_and_all_meshes_load`：改为断言 `slot.motion==true`、局部 quad ±160、`base_scale×160×peak==154`、8 个模型 motion 的 Animation 数/duration/峰值、info 含 8 个 `_motion_0.x` 与 nlerp/t_local/夹末帧文案；
- `m2battle_view_moves_twelve_instances_into_six_pair_formation_and_frames_all`：zoom 对照改为与 `beam_plan_animated`/`hit_plan_with_motion` 同参对照；束身分支按 motion 展示基断言 `rows[2]`（长度）不变、`rows[0]/rows[1]` ×zoom，`motion_t` 不被 zoom 改变；
- `synthetic_hit_slots` 增补 `motion: false`（纯函数旧回退路径测试保持原样）。

## 5. 真机验收（release）

- 构建：`(Get-Item apps\desktop\src\main.rs).LastWriteTime=Get-Date; powershell -ExecutionPolicy Bypass -File tools/build_release.ps1` → **exit 0**（`✅ 二进制比最后一次改动新`）。
- 最终 exe：`target\release\desktop.exe`，mtime **2026-12-21 15:58:02**，size **9,925,632 B**，SHA256 **`AAD01AA207BC77C8CC6FE5694BA974F9033FF7C5D395D24195368FBEAAE2F125`**。
- 环境：`GA_SAVE_DIR=D:\ga`，`GA_SHOT_DIR` 分别为 `_tmp\slg_shots_motionfx\m2watch` 与 `_tmp\slg_shots_motionfx\m2battle`（同一新根目录下按路线分两子目录，避免同名通用图互覆盖）。
- 命令与结果：
  - `target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2watch --max-frames 650` → **exit 0**，日志 `_tmp/motionfx_m2watch.log`：`[slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=317 shots=9`；`[SLG-FX]` draw 数 `0→14→24→38→48→24→28→…`（与旧时序一致）；info 明示 8 个 motion 文件、0 条 `[M2 特效]` warning。
  - `target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2battle --max-frames 650` → **exit 0**，日志 `_tmp/motionfx_m2battle.log`：`PASS outcome=Some(GameOver) phase=Done frames=357 shots=10`；机位/包围盒/宽景倍率与旧日志一致（yaw=125° d=7626.9 zoom 1.70）；0 条 `[M2 特效]` warning。
- 回归：`check_slg_m2_beam.py` → **39 断言/0 失败**（beamtest 5 图、默认 0111 4 图、0121 result 图哈希全部不变）；`check_slg_hud.py` → **102 断言/0 失败**；`check_slg_gate.py` → **8/8 PASS**。

### 5.1 m2watch PNG（640×480，1,229,438 B；新 SHA256；旧值来自 `_tmp/slg_shots_m2watch_recheck`）

| 文件 | 新 SHA256 | 旧 SHA256 | 变化 |
|---|---|---|---|
| `slg_0111_01_waiting.png` | `3FCE77E7C8B4947974C277D24515087E7E30308FE7A2C72A362766C8A59E0A2E` | 同 | 不变（无 FX） |
| `slg_0111_m2watch_01_launch.png` | `1AE919895D7B31E7FE48CF585F9AB020BD96943E1B0D82A3E391319452E3827E` | `C63BF9329D28C7D5A2F8DDE317A3927A95C6023D719315587DFDD76CF420DB36` | 变（A01 真实 scale≈0.26 起步 → 枪口星芒很小） |
| `slg_0111_02_after_command.png` | `F2115A05AA41665900562B05669AC55F5955FB4195869356FF2D9039DE4A9D54` | `F26DEDF63E58CDC4BB892F0B2113841F7958E52AC108D80C7000CF3A6F998F48` | 变（该图在开火后 f=7 截，含枪口星芒） |
| `slg_0111_m2watch_02_slot1_request.png` | `B61802D0A32D477C61B449940173492AF7A3A9C2FAC31E59A5EB45A753E9CB8E` | `8613B54F3AD69DFEE091BFFFBC837873AC9AFC234E25AF8A6172402264BCB6DA` | 变（星芒真实旋转后的末帧姿态；束身/位置不变） |
| `slg_0111_03_mid.png` | `8490AEBFC2923F947497AF70AE798A4ADA092D5EFAB084AC03415799FD36880A` | `AC6B50F4BEA9FC58BB88E0231BAC463E8EBE47EADA6842026D7685233D866BA4` | 变（含光束） |
| `slg_0111_m2watch_03_slot0_hit.png` | `5484C42DEB696F102F496B99A3C9899A294444DF9D60D14E017FD587FC29FBFA` | `2B2BD4E22A8F777CE100A534BF3212C3D5029C6D1FEE175117ED6973251A8F30` | 变（命中 burst 真实旋转/缩放：放射状尖刺形态） |
| `slg_0111_m2watch_04_slot1_kill.png` | `A77DB1E811A819D17229CD1B91C6ABB96D136166A829250A2FB1E084945577DD` | `000AA77CFB1E49A5376804A30C2341D20819D56C1135CCA1EFC665848F8B3975` | 变（槽 1 命中爆炸新姿态） |
| `slg_0111_04_verdict.png` | `7F3D2A45D81B2297C8B8BD4BA8A3CBAC64B1DB20EB17B5157AE46913A14F2190` | `2FB50941220FAB79D4BF04BFAE5B0D5F8F63C6EB891E1117C3515C3DC6CBAB57` | 变（该帧仍在槽 1 命中 1.0s 寿命内，残留爆炸尾迹姿态改变） |
| `slg_0111_05_finished.png` | `7D522E92C9F5DE5C857BCD5822AA7F62C3B31CB7037A9694A23E92F63E1247BB` | `660D5C50896F683AB02C5EE5C7E82EE16D54A37E3F4D110156E8C86D460216F6` | 变（同上，仍可见淡出尾迹） |

### 5.2 m2battle PNG（新 SHA256；旧值来自 `_tmp/slg_shots_m2battle`）

| 文件 | 新 SHA256 | 旧 SHA256 | 变化 |
|---|---|---|---|
| `slg_0111_01_waiting.png` | `3FCE77E7C8B4947974C277D24515087E7E30308FE7A2C72A362766C8A59E0A2E` | 同 | 不变 |
| `slg_0111_m2battle_01_launch.png` | `C5E6DDEA4354326FC33F15FBF90F7BDF670844A972B6F208E538E54B8D4CE4F5` | `9156930948D22E1213D3D976FE3300F27CBA8DFF38234FE37292B1DD5C4521F5` | 变（真实 scale 起步小） |
| `slg_0111_02_after_command.png` | `F22F9B362AFA6E55F60AFD022F971F281C04507D30761A775C41A14BAB0B683E` | `52A1538F46AF17D2A4EAD713AD1EDDA4B03DC725BF498FE017FA3F5A339E5BCB` | 变（此图在开火后截，含枪口星芒） |
| `slg_0111_m2battle_02_beams.png` | `C7E54872F7EC989B49C00E38E82B9E001C28721D0551DEE07DE21FE24B970DA7` | `6151936DB0786BA5B353E7B5DAD061F03E894D1586A71EAB858B8D646A590E8F` | 变（星芒/束身末帧姿态） |
| `slg_0111_03_mid.png` | `CE6E21B3C90FB037C05796ADE60CADEC1C6E25F3E944206772CD31A310278905` | `750A7A8037CFF1E28CFF95882FC03660004F1DB0CD92C694A7E5A4B8EB19E0DA` | 变（含光束） |
| `slg_0111_m2battle_03_slot0_hit.png` | `EC09A8B9FB96C7AF734338A455BD3978B063D3D53278CA83FB881CC8D1DB0BCC` | `C64DDED5DF998BD7DDEDEFB2F78D5A23891736ACEDC307BAC2F495C779DBC52D` | 变（六处命中爆发真实旋转/缩放） |
| `slg_0111_m2battle_04_slot1_kill.png` | `80039AEB7A35EA30B5C9EE4806CF93E141C35626AC5700A718381893C22A867A` | `A1B94C5C327B4A0518E04D12FF50208BC0A259F7195D568FA8D8CFA0392140FB` | 变（六处击毁爆炸新姿态） |
| `slg_0111_04_verdict.png` | `AD128F29B54A1646D10C4CDD4AF8B8F05405BB0574C0ECD972FA32B7E38E44CF` | 同 | 不变（此刻无 FX） |
| `slg_0111_05_finished.png` | `330D4489E412D4ADCEE178684A79DD703CBC10DF7EE008A1B2F32377EE34B707` | 同 | 不变 |
| `slg_0111_m2battle_05_aftermath.png` | `DD033A9815076432402034E9147C1A880DDD1C7C4BA097A415E6FE53D28D5F78` | 同 | 不变（余波无 FX） |

（未列入的 wav/内存字节：全部 PNG 均 640×480、1,229,438 B。）

### 5.3 目视（`read_image` 逐张）

- `m2watch_02_slot1_request`：斜向蓝白连续光束，星芒串 + 亮头 + 束身都在真实枪口→头部连线上；舰体位置/大小不变。
- `m2watch_03_slot0_hit`：MU201 位置上是橙红**放射状尖刺** burst（A01/A02/A04 + 白热核心；与旧图更紧凑的环状 burst 形态明显不同），槽 1 光束仍在飞行，HUD 完整。
- `m2watch_04_slot1_kill`：MU201 已消失，目标原位一颗橙红大爆炸（白热核心 + 放射星芒），无光束残留，MU101 在左，HUD 完整。
- `m2battle_02_beams`：2×3 六对水平亮蓝白连续光束（六束同屏），星芒/束身与目标舰锚定正确，舰体未被遮挡、HUD 完整。
- `m2battle_03_slot0_hit`：六个目标处各自的橙红放射状 burst（比旧图更"刺"、更大但仍局限在各自目标周围，不互相重叠），槽 1 光束仍飞；顶部 HUD 文字（y<44）与底部控制台未被 3D 遮挡。
- `m2battle_04_slot1_kill`：六个目标已消失，六个原位橙白爆炸星芒（真实旋转姿态），无闲杂舰；HUD 6/6、EF 7/13 完整。
- `m2watch_01_launch` / `m2battle_01_launch`：f=6/7（t≈0.02 s）枪口星芒很小（A01 真实 scale≈0.26；见 §3.3），这是与旧图的预期差异。
- `m2battle_05_aftermath`：无 FX 余波（与旧图哈希一致）。

## 6. 改动文件清单

- `crates/fmt-x/src/motion.rs`（新）、`crates/fmt-x/src/xof.rs`、`crates/fmt-x/src/lib.rs`、`crates/fmt-x/tests/motion.rs`（新）
- `apps/desktop/src/modes/slg/real3d.rs`、`apps/desktop/src/modes/slg/scene.rs`（仅日志文案）
- `docs/223-…md`（本文件）、`docs/221-…md` / `docs/222-…md` 顶部加"已被 docs/223 部分取代"提示（正文历史证据不改）
- 未改：`tools/verify/check_slg_*.py`、规则/伤害/HP/SP/燃料/相机公式/默认 M1 局/夹具/`behavior_evidence.rs`/`input_audit`；未新增 InputEvent 站点；未 commit/push。

## 主代理复核收口（2026-12-21 16:11 后）

- 代码提交 `dbd0589`；台账重钉 `dbd0589`（remap 13 条 0 漂移，behavior_evidence 21 passed）；docs/221/222 顶部旧值提示与 docs/223 随本段提交推送。
- 主代理用提交后的代码重建最终 release exe：**2026-12-21 16:11:19，9,925,632 B，SHA256 `381D231E5E2FF32603D0B28353D485F0CC0AED79740BE8F1980A3EBC42E5B10C`**（build_release 判定新于 `dbd0589`）。
- 最终 exe 上 m2watch：**exit 0，PASS outcome=Some(GameOver) frames=317 shots=9**；新图在 `_tmp/slg_shots_motionfx_final/m2watch/`，哈希：01_launch `1AE919895D7B31E7`、02_slot1_request `B61802D0A32D477C`、03_slot0_hit `5484C42DEB696F10`、04_slot1_kill `A77DB1E811A819D1`。
- 最终 exe 上 m2battle：**exit 0，PASS outcome=Some(GameOver) frames=357 shots=10**；新图在 `_tmp/slg_shots_motionfx_final/m2battle/`，哈希：01_launch `C5E6DDEA4354326F`、02_beams `C7E54872F7EC989B`、03_slot0_hit `EC09A8B9FB96C7AF`、04_slot1_kill `80039AEB7A35EA30`、05_aftermath `DD033A9815076432`。
- 最终 exe 上 `check_slg_gate.py` **8/8 PASS（exit 0）**：默认 0111/0121/HUD 十场景/beamtest 旧哈希全部不变；仅含真实 FX 的 m2watch/m2battle 图按真实 motion 动画变化。
- 主代理目视 `m2battle/03_slot0_hit` 与 `m2watch/03_slot0_hit`：命中爆炸由旧版较紧凑的环/圆斑变为**真实 motion 关键帧形成的放射状橙红尖刺 burst**（六处各自锚定目标，规模更大更亮）；m2watch 单舰大图里 MU201 舰体轮廓在橙红放射爆炸中清晰，槽1蓝白光束仍飞向右上，HUD 无遮挡。m2battle 02_beams 仍为六束连续蓝白光束。新的光束/爆炸姿态均来自真实 `oe130A02/oe130A01/oe521A01..06_motion_0.x` 关键帧（秒制、非循环夹末帧、四元数 nlerp、scale/translation 全应用），不再用旧的启发式爆炸放大。
- 诚实边界：motion 旋转用 nlerp 非逐位 D3DX slerp；展示尺度仍按真实 motion 峰值归一（不是原版世界尺度）；束身仍是 10 段相机朝向 billboard；白热核心是展示辅助；粒子/音效/混合/循环未实现；光束用规则 progress×3.0s 作局部时间（0.5s 后夹末帧、保留 3s 展示寿命）；m2watch/m2battle 仍为 debug 演示（m2battle 5/6 艘 AW 非原版 UN1002、固定配对/无移动AI/收尾夹具），默认正式局不变。新发现已如实记录：真实 A01 motion scale 从 0 起，01_launch 帧枪口星芒很小（约14%峰值），到 02 图已夹末帧恢复旧尺寸。
