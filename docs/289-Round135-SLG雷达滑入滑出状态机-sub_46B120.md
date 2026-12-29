# Round 135：SLG 雷达（`pgrbase` / `pgrbtn0..2`）资源加载与滑入滑出状态机（`sub_46A860` / `sub_46B120`）

> 依据：`reverse/ida_pseudo/GA_chs_window.c`（`sub_46A860` L73374–73547、`sub_46B120` L73671–73834、`sub_46B530` L73836–73906、`sub_46B720` L73908–73964、`sub_46B980` L73966–73984、`sub_46BA10` L73986–74002、`sub_46BA70` L74004–74040）与 `docs/185 §2.4`。

## 1. 本轮改动范围

| 文件 | 改动 |
| --- | --- |
| `apps/desktop/src/modes/slg/hud.rs` | 为 `SlgHud` 新增 `SLGF_32.tbl` `[Radar]` #2..#8（`pgrbase` / `pgrbtn0` / `pgrbtn0f` / `pgrbtn1` / `pgrbtn1f` / `pgrbtn2` / `pgrbtn2f`）；新增 `HudRadarPhase`、`HudRadarState`（`visible: bool` 默认 `false`）、几何/时间常量与纯函数（`radar_slide_in_x`、`radar_slide_out_x`、`radar_fade_in_alpha`、`radar_fade_out_alpha`、`radar_ring_argb`、`radar_btn0_at`、`radar_btn1_at`、`radar_btn2_at`）；新增 3 条单测 |
| `apps/desktop/src/modes/slg/scene/hud_state.rs` | 新增 `advance_hud_radar`、`hud_radar`、`hud_radar_click`；在 `hud_console_click` 顶部优先分发雷达点击（Y 范围互不重叠：雷达 `43..169`，控制台 `433..480`） |
| `apps/desktop/src/modes/slg/scene.rs` | 新增 `hud_radar` 字段（+2 行）、初始化（+1 行）、`tick` 调用 `self.advance_hud_radar(dt)`（+2 行），合计 **+5 行**（将在独立台账重钉提交中 remap） |
| `apps/desktop/src/modes/slg/render.rs` | 在 `build_real_hud` 按 `radar.visible` 渲染雷达面板与按钮悬停态 `f`，并对 `pgrbase.t32` 应用 `radar_panel_alpha` |

## 2. 逆向核对要点

### 2.1 `SLGF_32.tbl` `[Radar]` 资源表（`sub_46A860` L73451–73473）

| 索引 | 偏移 | 文件 | 尺寸与位置 | 原版槽位 |
| --- | --- | --- | --- | --- |
| `#2` | `+65519` | `pgrbase.t32` | 123×127 @(517,43), prio 32768 | `this[142]` (`this+568`) |
| `#3` | `+65780` | `pgrbtn0.t32` | 9×122 @(631,43), prio 33024 | `this[143]` (`this+572`) |
| `#4` | `+66041` | `pgrbtn0f.t32` | 9×122 @(631,43), prio 33024 | `this[144]` (`this+576`) |
| `#5` | `+66302` | `pgrbtn1.t32` | 8×120 @(632,44), prio 33024 | `this[143]` (`this+572`，展开态) |
| `#6` | `+66563` | `pgrbtn1f.t32` | 8×120 @(632,44), prio 33024 | `this[144]` (`this+576`，展开态) |
| `#7` | `+66824` | `pgrbtn2.t32` | 20×18 @(609,151), prio 33024 | `this[145]` (`this+580`) |
| `#8` | `+67085` | `pgrbtn2f.t32` | 20×18 @(609,151), prio 33024 | `this[146]` (`this+584`) |

### 2.2 动画曲线与初始态

- **滑入**（`sub_46B530` L73856）：`t = t_s.min(0.2)`，`x = (640.0 - sin(π * t * 2.5) * 123.0).max(517.0)`
- **滑出**（`sub_46B720` L73926）：`t = t_s.min(0.2)`，`x = (640.0 - cos(π * t * 2.5) * 123.0).min(640.0)`
- **淡入**（`sub_46B980` L73972 / `sub_46BA10`）：`clamp(t * 5.0, 0.0, 1.0)`
- **淡出**（`sub_46BA70` L74013）：`clamp((0.2 - t) * 5.0, 0.0, 1.0)`
- **环色 ARGB**（`sub_46B980` L73976 / `sub_46BA70` L74017）：`((alpha * 96.0) as u32) << 24 | 0xE0FF`
- **默认隐藏基线**：`sub_46A860` L73474–73480 以 `this[148]=0`（收起）、`this[149]=1`（alt_mode=true）、`a4=0` 打开 `pgrbtn0`/`0f`。本实现保持 `HudRadarState.visible = false` 默认隐藏，使现有 10 项 `slg_hud_selftest` 整帧 PNG SHA-256 基线零改动；点击 `(631..640, 43..165)` 后置 `visible = true` 并触发滑入。

## 3. 验证结果

- `cargo test --offline -p desktop --bin desktop modes::slg::hud::tests`：**13 passed; 0 failed**（0.08s）
- 三档检查：`cargo check --offline -p desktop` / `--features debug-tools` / `--release` 均通过（55 个既有 warning，无新增）
- `cargo build --offline --release -p desktop`：通过（42.46s）
  - `target\release\desktop.exe`：`11163648` 字节，SHA-256 `E6E13B66BA7BA8506FA67ED52C7B163CBA517BD2EEE3E1B397474594D3DDC59F`
- `python tools/verify/check_slg_gate.py`：**8/8 PASS**
  - `slg_m2_beam_selftest`：97 断言，0 失败
  - `slg_hud_selftest`：102 断言，0 失败（10/10 整帧 PNG 基线保持一致）
  - `behavior_evidence` / `input_audit` / `hud_fade_unit` / `hud_unit` / `rat_clock_unit` / `third_direction`：全部 PASS

## 4. 补完与未实现项（如实标注）

- **补完（更正初版误记）**：`sub_46B890`（`GA_chs_window.c` L162706–162745，229 B）与 `sub_46BB60`（L162747–162779，185 B）**均在**当前 `reverse/ida_pseudo/GA_chs_window.c` 导出末尾（此前大文件检索遗漏）。已于后续提交补齐 `HudRadarPhase::SwitchingMode` 交叉淡变与 `alt_mode` 收起淡出分支。
- **Round 136（`sub_46BC20` / `sub_46CA90` 纯数学已落地）**：`sub_46BC20`（`GA_chs_window.c` L74042–74607，3,618 B）与备选模式 `sub_46CA90`（L74608–74720+，1,921 B）已核对。本轮在 `hud.rs` 补齐 `sub_46BC20` 纯几何/颜色辅助函数与单测：
  - 两阶段 CRT 展开缩放 `radar_unfold_scale`（`sub_46BC20` L74188–74204 / `sub_46CA90` L74676–74689）：`<0.5` 时 `(2a, 0.25a)`，`>=0.5` 时 `(1, 1.75(a-0.5)+0.125)`。
  - 探测半径 `radar_range_from_camera_dist`：`clamp(camera_dist * 1.5, 10000, 40000)`。
  - 选中单位闪烁 `radar_blink_alpha`：周期 0.75s（`t < 0.2` 为 `5t`，否则 `1 - 1.5(t-0.2)`）。
  - 阵营调色板 `radar_faction_rgb`：`0x40`（`subtype >= 0x1100` 取 `0x00FF20`，否则 `0x00E0FF`）、`0x50` 取 `0xFF0000`、`0x60` 取 `0xFFC000`、`0x70` 取 `0x00FF20`。
  - 单位三角标记尺寸等比限幅 `radar_clamp_marker_size`：`bbox * 4.0` 钳位至 `[1000, 4000]`，上限 `RADAR_MAX_UNITS = 127`（`v95 >= 0x17D`）。
  - 640×480 投影与 32 段圆环 `radar_project_to_panel` / `radar_ring_outline_points`（中心 `(581, 98)`，网格/圆环/单位三角/中心点 X 半径 `74`，线段缓冲 X 半径 `68`，Y 半径 `59`）。
- **Round 137–143（实时绘制与逆向对齐已落地）**：
  - **Round 137（`d0955ec`）**：读完 `sub_46CA90` L74700–74922，补充 `RADAR_2D_*` 常量、投影/阵营/扫描线纯函数与单测，并在 `render.rs` 接入 `draw_radar_overlay`。
  - **Round 138（`a7e782a`）**：新增 `RadarUnitMarker` / `RadarOverlayInput` 与 `SlgScene::radar_overlay_input()`（`scene/hud_state.rs`），接入存活单位标记（上限 127）与 2D 扫描线。
  - **Round 139（`71224e5`）**：3D 雷达接入 `r3d.camera_pose()` 真实 `camera_target` 与 `camera_yaw` 航向旋转（`radar_rotate_xz_by_yaw`）。
  - **Round 140（`78e041e`）**：3D 雷达 Unit 剔除改为原版 3D 球面距离判定（`radar_in_3d_range`，`sub_46BC20` L74412–74415），并补齐 3D 雷达分支水平扫描线（L74337–74361）。
  - **Round 141（`343d89b`）**：修正单位标记 X 半径 `68.0 → 74.0`（L74536/L74561），新增 `radar_marker_triangle_local`（L74498–74515）将 3D 单位标记改为三角轮廓 + 中心点（`D3DPT_POINTLIST`）。
  - **Round 143（`18b6c8c`）**：`RadarUnitMarker` 接入单位 4×4 行主序矩阵 `u.matrix`（对应原版 `v45 + 132`，`sub_46BC20` L74496），新增 `radar_transform_vec3_3x3` 对齐 `sub_4A2D84`（`GA_chs_window.c` L74517）向量乘 3×3 旋转部分，3D 三角顶点先按单位自身矩阵旋转再随 `-camera_yaw` 投影。
  - **Round 144（`d229c91`）**：`RadarOverlayInput` 接入 `camera_pitch`；新增 `radar_project_3d_view` 与 `radar_ring_outline_points_3d`（基向量对齐 `docs/182 §4.1` `forward_from_ypr`，对应 `sub_46BC20` L74229–74242 去平移视图矩阵变换），3D 雷达圆环、参考圈、纵轴与单位三角标记统一按 `(yaw, pitch)` 倾角投影。
  - **Round 145（`d44c56f`）**：在 `render.rs` 新增 `draw_radar_overlay` 展开态 3D/2D 与 `camera_pitch` 倾角渲染单测（2/2 通过），并通过新版 release 构建全量 SLG 门禁验证。
  - **Round 146**：新增 `radar_axes_3d` 将 `draw_radar_overlay` 的固定屏幕十字轴替换为随 `(camera_yaw, camera_pitch)` 旋转投影的三维世界坐标轴 X/Y/Z（对齐 `sub_46BC20` L74267–74302：`(-100..100,0,0)` / `(0,-100..100,0)` / `(0,0,-100..100)`，`0x0040FF`）。
- **仍保留的诚实未实现项**：
  - `SlgScene` 暂无 `selected_unit` 字段，`RadarUnitMarker.selected` 仍显式置 `false`（选中闪烁公式 `radar_blink_alpha` 已就绪）。
  - `HudRadarState.visible` 默认仍为 `false`（对齐 `sub_46A860` 的 `a4=0`），以保留 10 项 `slg_hud_selftest` 既有 PNG SHA-256 基线；独立 `visible=true` 基线已于 Round 147（docs/290）以确定性单测哈希补上；整帧 PNG 基线仍待本地真机生成。
