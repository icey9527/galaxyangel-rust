# 186 · SLG 场景背景第一批：真实 `aa` 小行星接入 `SlgReal3d`（0x0111 30 实例 / 0x0121 160 实例）+ `--camera cam2` 调试视角（2026-12-20）

> 接 docs/184（真实 3D 单位接入 `SlgScene`）。本批把 **aa 主场景帧树的小行星**（真实 mox/网格/BMP 贴图/世界矩阵）接进 `SlgReal3d`，并给 `--debug slg` 加一个**仅调试用**的 `--camera cam2`（docs/182 §6.2 cam2 初值公式）用于真机查看全场景。
> **仍是部分实现（p3d-scene-bg 未完成）**：小行星只做静态帧矩阵（无随机缩放/自转/公转/LOD）；未做行星公告板 `ob20A`/DDS、`frea` CFlare 光斑、`ob41`/`ob01`、`hk01` 盒、星空；正常首帧相机仍是 cam1 固定机位（此机位下小行星不在视野内，`mp01_1_1` 画面与 docs/184 仅差右下角文案一处，舰体/位置/灯光逐像素同）。

## 0. TL;DR

- `SlgReal3d::load` 新增场景背景加载（`apps/desktop/src/modes/slg/real3d.rs`）：
  - 场景帧：`SCENE #1`（`mp01_1_1 → aa01_1_1.x`；`mp01_2_1 → aa01_2_1.x`）`read_frames` 一次；灯光帧与背景共用同一地图（不再重复读 x）。
  - `SCENE #99=3` 组；组 i（0..3）取 `#(100+10i)` 帧前缀、`#(101+10i)` mox、`#(105+10i)` 数量（上限 512）：
    - **mp01_1_1**：`ast01_` / `ob80A.mox` / 5；`ast02_` / `ob81A.mox` / 10；`ast03_` / `ob82A.mox` / 15 → **30 实例**（贴图 `ob80U_0.bmp`/`ob81U_0.bmp`/`ob82U_0.bmp`；`aa01_1_1.x` 33 帧=ROOT+30+Light1/2）。
    - **mp01_2_1**：`ast01_` / `ob80A.mox` / 30；`ast02_` / `ob81A.mox` / 50；`ast03_` / `ob82A.mox` / 80 → **160 实例**（`aa01_2_1.x` 163 帧=ROOT+160+Light1/2；已核对 `ast01_01..30`/`ast02_01..50`/`ast03_01..80` 全部存在）。初版曾把数量上限写成 64 导致 0x0121 第三组（80）被跳过 → 已改为 512 并补真实资产测试；重建后日志无小行星 warning。
  - 每实例世界矩阵 = aa 帧世界矩阵（`fmt_x::extract_frame_worlds`；与 docs/182 同源）；`Instance.is_background=true`，**不受 M1 单位存活集合过滤**（始终绘制）；焦点单位查找排除背景。
  - 模型缓存键 `bg:<mox 小写>`；复用既有 `load_model`（mox → `[Mesh] #0` LOD0 → `fmt_x::load_static_x` → 逐 part 上传；`decode_bmp` 24bpp → Surface；`Material3d` 取 part 材质；`lighting=mox.description.light!=0`）。单组/单帧失败只 warning 跳过，不影响单位/整体。
  - 汇总日志：`背景小行星 30 实例（3 组…）`（0x0111）/ `背景小行星 160 实例（3 组…）`（0x0121）；`mp01_1_1` 总模型 10（7 单位+3 小行星）、draws 23、展开顶点 53691、三角 17897（此前单位：7 模型/20 draws/27801 顶点/9267 三角）。
- 调试相机：`--debug slg --camera cam2`（**仅 debug-tools 下的调试选项**；默认 `cam1` 不变）→ 用 docs/182 §6.2 cam2 初值公式：`yaw=0, pitch=0.35π, distance=119999, target=(0,0,0), up=(0,1,0)` → `eye=(0.00,106919.89,-54478.41)`，同 `fovY=30° near=50 far=188100`；`info`/日志 cam_note 明写「`--debug slg --camera cam2` 调试…不是原版首帧路径，仅用于查看场景背景/小行星」。
  - 实现：`DebugCmd::SlgSandbox` 加 `camera: String`（parse `--camera cam1|cam2`，非法值报错）；`Sandbox` on_ready 在 `SlgScene::start` 后调用 `#[cfg(feature="debug-tools")] SlgScene::debug_set_camera_cam2()`；`SlgScene` 字段 `cam2_debug: bool`；`ensure_real3d` 按它调 `SlgReal3d::load_default_cam2(payload)`（feature 门控）。**不在业务文件读任何环境变量**（初版 `GA_SLG_CAM` 被 `tools/verify/check_third_direction.py --strict` 判为调试开关越界，已删除并改为 debug-tools 门控的 CLI 参数）。
- 叠层 HUD 右下文案从「3D: cam1 首帧 · au 帧 · Light 帧方向」改为更准确的「3D: 真实模型 · au 帧 · Light 方向」（cam2 调试时不再假称 cam1；正常首帧仅此一处文案像素变化）。
- 测试：desktop --bin desktop **1591 passed / 0 failed / 10 ignored**（59.12s；新增 3 条：`real_mp01_1_1_loads_30_asteroids_with_unit_models`、`real_mp01_2_1_loads_160_asteroids_with_unit_models` 真实资产只读加载；`--camera cam2` 解析断言在 `parse_defaults_and_errors` 内）。

## 1. 真机验收（release 手建版 `cargo build --release -p desktop`，2026-12-20 03:1x；最终脚本版见 §4）

命令（`$env:GA_SAVE_DIR='D:\ga'`；`GA_SHOT_DIR` 各自目录）：

```powershell
# 正常路径（默认 cam1）：回归
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance
# 调试视角（cam2 初值公式，仅用于看全场景小行星；不是原版首帧/正式相机控制）
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --camera cam2
# 0x0121 回归（正常 cam1；真实背景 160 小行星）
.\target\release\desktop.exe --debug slg --payload 0x0121 --auto confirm --expect result
```

- 三次都 **PASS**（0111 两路：Advance，617 帧/5 图；0121：Result，361 帧/6 图）；`[SLG-3D]` 首行：
  - 0111：`真实 3D 已接：单位实例 19（AW 6 + EF 13），背景小行星 30 实例（3 组，aa 帧矩阵，未含随机缩放/公转），模型 10，draws 23，展开顶点 53691，三角 17897；相机=…`
  - 0121（最终 release 复验）：`单位实例 21（AW 9 + EF 12），背景小行星 160 实例（3 组，aa 帧矩阵，未含随机缩放/公转），模型 14，draws 37，展开顶点 178902，三角 59634；相机=原版 cam1 首帧最小实现（焦点 MU201，yaw=-134° pitch=-13° distance=700…）`，**无小行星 warning**。
- **正常 cam1（0111）**：`slg_0111_01_waiting.png` sha256 `63af084bae35c29effdb717899b26ae7d92fd4cc448c323aa45452eae777c055` —— 与 docs/184 的 `6ff28bc3…` 仅差右下文案（「cam1 首帧」→「真实模型」），舰体/小行星/灯光/相机位置完全一致；`03_mid` 同样只差该处。
  - 原因（A，由 aa 帧世界平移计算）：所有小行星中心距 MU103 ≥5912 世界单位，cam1 机位在 MU103 旁 523 单位、fovY 30°、焦点紧贴 MU103（舰体约 500 单位）；小行星模型半径最大约 2500（ob80A），最近的 ast03_07 在 MU103 下方 −5699、ob82A 半径约 640 → 首帧视野内看不到小行星（并非没加载；见 cam2 图与测试）。
- **cam2 调试（0111）**：`_tmp/slg_shots_bg2_cam2/slg_0111_01_waiting.png` sha256 `644b4c0e…`（最终脚本版见 §4）；**目视**：黑底星域散布约 30 个真实贴图小行星（灰褐/蓝灰岩石，近大远小；上方中央一块 ob80 大岩石、左侧/右侧/底部多块 ob81/ob82…），透视/朝向/相互位置来自真实 aa 帧矩阵与真实网格；上下仍是 M1 占位护栏条（标题「SLG M1 占位 · mp01_1_1 · 真实 3D 背景」、底部提示条、右下「3D: 真实模型 · au 帧 · Light 方向」）。
  - cam2 初值下 19 艘单位舰船位于 12k~40k 远处、每个只有几像素到 1~2 像素（在星域中几乎不可辨）；这张图只用于验证背景场景数据/渲染；不代表原版 cam2 正式状态（正常路径不启用）。
- **0x0121**：`slg_0121_01_waiting.png` sha256 `6437b029c1bbc24250ec13e069c247d3b689a024f1b224195be65976ebcd3eed`（修正上限后最终重建版与手建版一致；首帧焦点 MU201 近景不显示小行星，但日志显示 160 实例已加载、无小行星 warning）；胜利后仍进既有 2D 结算画面。

## 2. 数据/公式依据

- `SCENE #99='3'`、`#100='ast01_'`、`#101='ob80A.mox'`、`#105='5'`；`#110='ast02_'`、`#111='ob81A.mox'`、`#115='10'`；`#120='ast03_'`、`#121='ob82A.mox'`、`#125='15'`（`_tmp/survey-battle-mode/mp01_1_1.dump.txt`，docs/179 §5 表）。`mp01_2_1.tbl`：`#1='aa01_2_1.x'`、`#100='ast01_'`/`#101='ob80A.mox'`/`#105='30'`、`#110='ast02_'`/`#111='ob81A.mox'`/`#115='50'`、`#120='ast03_'`/`#121='ob82A.mox'`/`#125='80'`。
- `ob80A.mox`：`[Mesh]` 4 个 LOD（`ob80A_0..3.x`）+ `ob80A_motion_0.x`；`ob80A_0.x` 273 顶点 / 819 浮点 / 1729 面索引，extents x±1795 y±1685 z±2496，贴图 `ob80U_0.bmp`。`ob81A_0.x` 251 顶点 / 贴图 `ob81U_0.bmp`；`ob82A_0.x` 122 顶点 / 贴图 `ob82U_0.bmp`（`_tmp/3d-assets/xof_probe.py --stats` 实测）。占位实现固定 LOD0，未按原版 LOD 距离阈值切档。
- `aa01_1_1.x` 帧（bin；`fmt_x::extract_frame_worlds`，docs/182/183）：`SCENE_ROOT` + 30 个 `astXX_YY` + `Light1/Light2`；世界矩阵是纯平移（旋转/缩放=单位），例：`ast01_01=(2830.4,5737.0,22213.3)`、`ast02_02=(−9893.4,11075.0,−18506.0)`、`ast03_07=(1175.8,−5699.0,−11555.7)`、`ast03_15=(−15374.2,9142.8,−1005.7)`。`aa01_2_1.x` 163 帧：`ast01_` 30 / `ast02_` 50 / `ast03_` 80 + `Light1/2` + `SCENE_ROOT`。
- cam2 初值（docs/182 §6.2，B 级静态）：`yaw=0`、`pitch=0.35π`（63°）、`d=119999`；`forward=(0,−sin(0.35π),cos(0.35π))=(0,−0.891007,0.453990)`；`eye=target−d·forward=(0,106919.89,−54478.41)`；`target=(0,0,0)`、`up=(0,1,0)`。**未含** cam2 的目标环/切换过渡/输入控制；仅 `--camera cam2` 调试入口（正常略过）。

## 3. 当前边界（仍未 1:1）

| 项 | 状态 |
|---|---|
| 小行星（0x0111 30 / 0x0121 160） | ✅ 真实模型 LOD0 + 真实 BMP 贴图 + 真实 aa 帧世界矩阵 + 始终绘制（不受单位 alive 过滤）；✅ 两条真实资产单测 + 真机 cam2 图。⚠ **未做**原版 `sub_4A3C37` 随机缩放/旋转（SCENE #106..#109+10i 的 [0.8,1.1]/[0.8,1.2] 等随机范围）、运动/公转相位、距离 LOD 切档、透明/剔除/双面标志；固定 LOD0+静态帧矩阵。|
| 行星公告板 `ob20A/B/C.mox` | ❌ 未做：`ao01_1_1.x planet_01` 帧 `(−41852.4,0,115131.9)`；`[Billboard]` mox `Tex=ob20A_0.dds`（64×64 DDS）需 DDS 解码与 billboard 朝向相机/尺寸；当前 `fmt_x::decode_bmp` 不支持 DDS。cam1 背向该点、cam2 初值下其方向与 forward 夹角约 32.7°（水平半 fov≈19.65°）也在画面外。|
| `frea_01` CFlare 光斑 | ❌ 未做（`ob60A.tbl` flare 表/加法混合/公告板定位；`fmt-x` 已有 ao 帧 `frea_01=(12770.9,17191.9,121568.9)` 仅数据）。|
| `ob41.mox` / `ob01.mox`（STAGE #77/#78） | ❌ 未加入场景：`ob41_0.x` 24 顶点/12 三角 ±2.3、贴图 `ob41A_0.bmp`；`ob01_0.x` 2103 顶点/2928 三角 ±30、无贴图/无 UV、有 `MeshVertexColors`（当前 `fmt_x` 不消费顶点色）；两者加入世界矩阵/绘制位置/用途未取证（docs/179 仅列资源）。|
| `hk01_1_1.x` 大盒 | ❌ 未加入：8 顶点/4 四边面/8 三角 ±16000×±5000×±16000、无贴图、材质 Overwrite=1；用途/是否透明/绘制时机未取证；贸然实心绘制会遮挡全场。|
| 星空/背景底 | ❌ 仅 rt-gfx 清屏色 [13,13,18]（cam2 图背景）；原版是否有星空/星云贴图未查。|
| 相机/输入 | ⚠ 正常路径 cam1 固定首帧；cam2 仅 `--debug slg --camera cam2` 调试静态初值；无真实输入旋转/缩放/平移、无 cam 切换过渡/平滑；该选项在 debug-tools feature 下，发布无调试构建不含此入口。|
| 其他 | 同 docs/184：M1 占位规则/紧凑占位 HUD、无真实 HUD/规则/动画/爆炸等。|

## 4. 收口/证据

- 代码：`apps/desktop/src/modes/slg/real3d.rs`（场景背景 + cam2 调试加载 + 2 条真实资产单测）、`apps/desktop/src/modes/slg/render.rs`（右下文案）、`apps/desktop/src/modes/slg/scene.rs`（`cam2_debug` + `#[cfg(feature="debug-tools")] debug_set_camera_cam2`）、`apps/desktop/src/modes/debug/slg.rs` + `debug/mod.rs`（`--camera cam1|cam2` 解析/help/测试）。
- 测试：`_tmp/slg_bg_full_tests2.log`（1591 passed / 0 failed / 10 ignored，59.12s）。
- 真机日志（手建 03:1x）：`_tmp/slg_sandbox_bg2_{cam1,cam2,0121_cam1}.log`；图：`_tmp/slg_shots_bg2_{cam1,cam2,0121_cam1}/`（旧文案/旧计数版，cam1 waiting `63af084b…`、cam2 waiting `644b4c0e…`、0121 waiting `6437b029…`）。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **03:23:36**，9,569,280 B，脚本确认「比最后一次改动新」；`_tmp/slg_bg_build_release_script.log`）；最终 exe 复跑三条路径全 PASS：`0111 cam1` 617帧/5图（waiting `63af084b…`）、`0111 cam2` 617帧/5图（waiting `644b4c0e…`）、`0121 cam1` 361帧/6图（waiting `6437b029…`），与手建 release 哈希完全一致；日志 `_tmp/slg_sandbox_final_bg_{0111_cam1,0111_cam2,0121_cam1}.log`，图 `_tmp/slg_shots_final_bg_*/`。
- 第三向审计：`tools/verify/check_third_direction.py --strict` 已无未登记环境变量（`GA_SLG_CAM` 删除；`--camera` 为 debug-tools CLI 参数）；其余历史未登记项见脚本既有输出（不属本批）。
- 下一批（p3d 剩余 / p3f）：小行星随机量/公转与 LOD、行星公告板 DDS + billboard、CFlare/ob41/ob01/hk 取证；原版 HUD `SLGF_32` 布局/输入（子代理 `rev-slg-hud` 取证中，预计 `docs/185`），随后实现真实 HUD 与 cam 输入控制。
