# Round 147：SLG 相机平移地图边界 clamp（`sub_43D660` / `sub_445E20`）

> 基线：main `99f5dcb`（Round 146）。分支 `feat/3d-camera-pan-clamp`，不合 main。
> 依据：`reverse/ida_pseudo/GA_chs_window.c` 与 `reverse/ida_asm/GA_chs_window.exe.asm`。

## 1. 缺口（已做勿重做）

相机旋转 `sub_44E6B0`、平移公式 `sub_44E2F0`、缩放 `sub_44E080`、C 键/pgcbt02 切
cam1↔cam2、雷达 yaw/pitch 投影（Round 135–146）均已落地。剩余一处：
`SlgReal3d::pan_camera` 注释明说「地图边界 clamp 未实现（C）」——玩家用小键盘
2/4/6/8 或 pgcpad0 拖动可把相机 target 平移到地图外无限远，原版则夹在地图内。

## 2. 逆向证据（A）

| 环节 | 证据 |
| --- | --- |
| 地图尺寸来源 | `sub_445E20`（伪 C L49304 起）读 STAGE #2/#3：为 0 时取 100，再 ×1000；binder 映射 `sub_4430D0`（L47919 起）`this[1099]=a2+24`、`this[1100]=a2+28`，即写入 `battle+24`（全宽）/ `battle+28`（全深），世界单位。如 mp01_1_1 #2=#3=32 → 32000。`battle+32=1000` 为格宽，`+36/+40` 为格数。 |
| 夹取点 | `sub_43D660`（L44560 起）是 ringB（对焦 target 历史环）唯一压入点：平移 `sub_44E2F0`（L53968 调用）、每帧焦点压入（`sub_43E960`，docs/182 §4.3 S2）、cam2 初始化（L50860）都走它。 |
| 夹取公式 | x 夹 ±((`battle+24`>>1)−500)，y 夹 ±4900，z 夹 ±((`battle+28`>>1)−500)。asm 0x43D684/0x43D694 为 `shr` 无符号右移；先判上界（大于取上界），否则判下界（小于取下界，恰等于上界也继续判下界）；NaN 时 `fcomp` 无序落入下界分支取 `-bound`。 |
| 旁证 | 小地图标记（L72088）与 2D 雷达（L74833）都以 `battle+24/+28` 的一半做坐标归一；单位移动 y 同样夹 ±4900（L88183）。 |

由此 STAGE #2/#3 语义由 C 升为 A：地图全宽/全深格数（`fmt-slg` 注释已同步）。

## 3. 实现（`apps/desktop/src/modes/slg/real3d.rs`）

- `stage_map_extent(v)`：0→100、×1000（32 位 wrapping，与原版 `imul` 一致）。
- `clamp_camera_target(target, map_w, map_d)`：逐分量复刻 `sub_43D660` 分支语义，
  含界为 0（尺寸 1000）、界为负（尺寸 <1000 时上界为负、恰等于上界翻到下界）与 NaN。
  不能用要求上下界有序的 `f32::clamp`。
- `SlgReal3d` 新增 `map_w/map_d`（两套相机共用，对应 `battle+24/+28`），load 时由
  `stage.stage.num_2/num_3` 换算。
- 接入点：`pan_camera`（经 `CamRig::pan`，平移后夹取）；cam1/cam2 初始 target
  （cam2 原版即经 `sub_43D660` 压入；cam1 ctor 原样填焦点、首帧压入才夹取，
  这里提前夹取，界内焦点不变）；`toggle_camera` 切 cam2 拷贝 target 后夹取
  （代替原版下一帧 ringB 压入；切回 cam1 只恢复不重压）。
- 未动：ringA/ringB 平滑环、S4 目标边界盒推出、Space 对焦/选机（仍为已知缺口）。

## 4. 单测

- `camera_target_clamp_mp01`：32000→界 15500，界内/恰在界不变，超界三轴夹取，
  `stage_map_extent(0)=100000`。
- `camera_target_clamp_small_maps`：尺寸 1000 界 0、1003 界 1、999 界 −1 的翻界行为，NaN→`-bound`。
- `camera_pan_stops_at_map_edges`：无资产依赖的 `CamRig::pan` 集成断言，
  连推两次停在界上、反推立即离开。

## 5. 验证

- `cargo check -j2 --offline -p desktop`：通过（70 个既有 warning，无新增）。
- 定向单测 4/4 通过：新增 3 条 + 既有 `camera_input_math_matches_docs_182_185`。
- `camera_` 过滤全量：7 passed；4 failed 均为云端 VM 无 `D:\ga\Dat` 真实资产
  （`camera_toggle_*`、`real_mp01_1_1_camera_input_updates_pose` 等既有资产依赖单测），与本改动无关。
- 真机截图未做（云端 VM 无游戏资产窗口验收条件）；纯数学与既有相机单测口径一致。
