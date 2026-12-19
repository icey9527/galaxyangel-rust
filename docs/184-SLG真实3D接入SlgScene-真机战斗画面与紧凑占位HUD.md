# 184 · SLG 真实 3D 接入 `SlgScene`：真机战斗画面（au 帧单位 + 原版 cam1 + Light 帧灯光）+ 紧凑 M1 占位护栏 HUD（2026-12-20）

> 接 docs/181（3D 首帧）、docs/183（第二批：拓扑修正/文本帧/真实 cam1/灯光方向）。本批把真实 3D 从 `--debug 3d` 沙箱**接进实际 M1 战斗场景**，用 `--debug slg` 自动注入 + 真机 GPU 回读验收。
> 仍然**不是 1:1**：M1 规则/占位 HUD 仍在（只作护栏），真实 HUD `SLGF_32`、场景背景（小行星/行星/光斑/ob41/ob01/hk）、相机控制与完整规则都未做（§6）。

## 0. TL;DR

- 新增 `apps/desktop/src/modes/slg/real3d.rs`：`SlgReal3d::load_default(payload)` 懒加载真实 3D CPU 数据（`mp01_1_1.tbl`/`mp01_2_1.tbl` 全部 AW+EF 单位 → `UnitDef.mox[0]` A 档 → LOD0 `.x` 三角网格 → 24bpp BMP）；`draw(&mut Renderer, &HashSet<String> alive)` 在 `SlgScene::sprites(renderer)` 内先提交 3D（真实 au 帧世界矩阵、原版 cam1 首帧、真实 Light1/Light2 颜色与方向），再提交 2D HUD 叠层。
- `SlgScene` 集成（`scene.rs`）：字段 `real3d/real3d_tried/real3d_failed`；`sprites(Renderer)` 首次调用懒加载，成功→真实 3D + `render::build_overlay` 紧凑半透明叠层；失败→旧 M1 实色占位画面（`sprites_with_sink` 测试路径**完全不变**）；`release_gpu(renderer)` 同时释放 3D mesh/texture（幂等，可再次上传）；阵亡单位（M1 `alive=false`）不再 `draw_mesh3d`。
- **真机结果（release，02:5x 手建 exe；最终由 `tools/build_release.ps1` 重建复验）**：
  - `--debug slg --payload 0x0111 --auto confirm --expect advance` → PASS Advance（617 帧/5 图）；画面：真实 MU103 巴莫尔级巡洋舰（蓝条纹灰白舰体/黄绿舰艏）作为**实际 M1 战斗场景背景**清晰可见，顶部/底部为明确标注「M1 占位 / HUD 占位 / 非 1:1」的紧凑护栏条。
  - `--debug slg --payload 0x0111 --auto esc --expect gameover` → PASS GameOver（197 帧/4 图）；`04_verdict.png` 时 AW 0/6，**画面中 MU103 的 3D 舰体消失**（黑底）→ 存活过滤真实生效（不是画死的静态贴图）。
  - `--debug slg --payload 0x0121 --auto confirm --expect result` → PASS Result（361 帧/6 图）；真实 3D 同样加载（21 实例/AW 9+EF 12、11 模型、34 draws、40422 展开顶点/13474 三角）；`mp01_2_1` 的 STAGE#11 = yaw −134°/pitch −13°/distance 700、焦点 MU201（`eye=[−28909.37,2642.53,−28726.20]`、target `[−29400,2800,−29200]`，来自 UnitSpawn.matrix 兜底），画面为深色战舰；胜利后进入既有 `SlgResultScene` 原版结果画面（2D，未变）。
- 测试：`cargo test -p desktop --bin desktop` → **1589 passed / 0 failed / 10 ignored**（50.62s；新增 `slg::real3d` 2 条纯函数测试，旧 slg/占位测试全过）；`cargo test -p fmt-x` 16 passed（未改 fmt-x）。

## 1. 实现

### 1.1 `slg/real3d.rs`（新 ~600 行）

- **数据加载**（只读 `Assets::open_default()`，全部真实资产）：
  1. `StageTable::parse`：payload 0x0111→`mp01_1_1.tbl`、0x0121→`mp01_2_1.tbl`；全部 AW+EF 槽（0x0111：6+13=19；0x0121：9+12=21）。
  2. 单位表按槽懒加载（`UnitIndex::parse`）→ 按 `unit_type` 找 `UnitDef` → `mox[0]`（A 档）；同 mox 去重（0x0111 19 实例 → 7 模型；0x0121 21 实例 → 11 模型）。
  3. `fmt_x::parse_mox` → `[Mesh] #0`（LOD0）→ `load_static_x`；每 part 顶点展开 `MeshVertex::new(pos,normal,uv)`；`Material3d{diffuse,emissive,specular,ambient:[1,1,1],shininess:power,lighting:mox.description.light!=0}`。
  4. 贴图：`decode_bmp` 24bpp → `fmt_image::Surface`；失败只把该 part 回退无贴图并记 warning（不整体失败）。
  5. 世界矩阵：0x0111 用 `au01_1_1.x` 同名显示帧（`GA001`/`FRIENDLY01`/`ENEMY01`… 19/19 命中；与 `--debug 3d --matrix au` 同源）；缺失或非 0x0111（0x0121）用 `UnitSpawn.matrix` 并记 warning（0x0121 的 au 帧未核实）。
  6. 相机：原版 cam1 首帧最小实现（docs/182 §6.1）——`STAGE #11` yaw/pitch/distance；焦点 `STAGE #10`（0x0111=MU103，0x0121=MU201）的加载世界矩阵平移为 target；up = 焦点世界矩阵第 2 行（`transform_dir([0,1,0])`）；`forward=(cos p·sin y, −sin p, cos p·cos y)`；`eye=target−d·forward`；`look_at_lh(eye,target,up)`；fovY/near/far 取 `SCENE #960`（30,50,188100）。
  7. 灯光：颜色同 docs/179；方向运行时读 `SCENE #1` 场景 x（`aa01_1_1.x`）Light1/Light2 帧世界矩阵第 3 行（docs/183 §3）；场景 x 不可用则回退测试方向并记 warning。
  8. 任一模型/单位加载失败 → 跳过并记 warning；全部实例失败才返回 Err（触发旧占位回退）。`info` 字段给出一行摘要（实例/模型/draws/顶点/三角/相机/灯光）。
- **GPU 懒上传**：`upload(renderer)` 上传全部贴图 `renderer.upload` + 每 part `create_mesh3d`；`create_mesh3d` 失败时回滚已创建 MeshHandle/TextureId 并返回 Err（不留半成品）。`draw` 每帧 `set_camera3d` + `set_lights3d`（rt-gfx 要求每帧重设），按实例×part 提交 `draw_mesh3d`（同模型共享 mesh handle，实例只换 model 矩阵）；`alive` 集合不含的 `mu_id` 跳过。
- **释放**：`release_gpu` 释放全部 `free_mesh3d`/`free_texture` 并置 `uploaded=false`；下次 draw 重新上传。`eye_target()`/`vertices`/`triangles`/`draws` 供诊断。
- 纯函数单测：`cam1_formula_matches_docs_182_for_mu103`、`parse_triple_rejects_bad_input`。

### 1.2 `SlgScene`（`slg/scene.rs`）

- 新字段：`real3d: Option<SlgReal3d>`、`real3d_tried: bool`、`real3d_failed: bool`（构造置 None/false/false）。
- `pub fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw>`（真实 GPU 路径）：
  1. `ensure_real3d()`：每场景只试一次；`SlgReal3d::load_default(payload)` OK → 打 `[SLG-3D] <info>` 日志（stdout + `scene.log`；warning 同样记录）；Err → `[SLG-3D] 真实 3D 未启用…` 并保持旧占位。
  2. 若 real3d 可用且未失败：取 `alive: HashSet<String>` = `self.units.iter().filter(|u| u.alive).map(|u| u.mu_id)`；`r3d.draw(renderer, &alive)`；Ok → `sprites_with_sink_mode(renderer, true)`（叠层）；Err → `real3d_failed=true`、日志、回退旧占位。
  3. 否则走旧 `sprites_with_sink(renderer)`。
- `sprites_with_sink`（无 GPU 测试 sink）**行为/返回完全不变**：始终旧实色占位（`build`、solid 底 + 画布贴图 2 张、上传/更新/释放幂等测试全部保留）。新增 `sprites_with_sink_mode(sink, overlay3d)`：
  - 签名加前缀 `3d|`/`2d|` 避免模式切换复用错画布；
  - `overlay3d` 用 `render::build_overlay`，返回 `[SpriteDraw::new(tex,0,0)]`（**不再返回实色全屏 solid**，透明区域露出 3D）；
  - `!overlay3d` 原逻辑（`build` + solid）。
- `release_gpu(renderer)`：先释放占位贴图（幂等），再 `real3d.release_gpu(renderer)`；`release_gpu_with_sink`（测试）保持只处理占位贴图。
- 未改 `start()` 签名/资产读取/规则/存档/回写；真实 3D 加载不进入 `files_read`/`load_notes`（日志走 `push_log`，不改变 M1 既有断言）。

### 1.3 紧凑 M1 占位护栏 HUD（`slg/render.rs`）

- `build_overlay(scene, font_body, font_title)`：**透明底**（预乘 [0,0,0,0]）+ 顶部不透明标题栏（`SLG M1 占位 · mp01_1_1 · 真实 3D 背景`，右上 `HUD 占位 · 非 1:1`）+ 两条信息行（剩余时间/dt、AW/EF 存活数、等待/开打/胜负 code/帧号/收尾/击毁损失，半透明深条 alpha176）+ y62 分隔线 + 底部提示条（alpha205，Enter/左键提示、M1 占位「命中100%·0.5s/发·非1:1」、`3D: cam1 首帧 · au 帧 · Light 帧方向`）。
- **不在叠层画旧的全屏双面板/单位列表/最近日志**：旧 `build` 仍保留它们（测试 sink 与回退用），这样真实 3D 舰船不被占位列表遮住；所有文字仍明确标 M1 占位/非 1:1，不冒充原版 HUD。这是**护栏简化**，没有新增占位功能/文案体系，也没有删除旧占位路径。
- `unpremultiply` 沿用：预乘 alpha 画布 → 直通 RGBA 上传；2D pass 直通混合（SRC_ALPHA/ONE_MINUS_SRC_ALPHA），透明区域透出 3D pass（已用像素采样验证：面板 alpha 下 3D 与面板按 0.59/0.41 混合；背景 alpha0 处显示 3D 原像素）。
- `premul(rgb,a)` 小工具仅用于叠层。

## 2. 真机验收（release，代理自己开窗 + GPU 回读 PNG）

命令（`$env:GA_SAVE_DIR='D:\ga'`；`GA_SHOT_DIR` 指向目录）：

```powershell
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto esc     --expect gameover
.\target\release\desktop.exe --debug slg --payload 0x0121 --auto confirm --expect result
```

> 手动 `cargo build --release -p desktop` 版（2026-12-20 02:5x）结果；收口时由 `tools/build_release.ps1` 重建最终 exe 并复验（见 §5）。日志在 `_tmp/slg_sandbox_real3d_4_*.log`，图在 `_tmp/slg_shots_real3d_4_*/`。

| 运行 | 日志 | 结果 | 截图（640×480，1,229,438B）sha256 |
|---|---|---|---|
| 0x0111 confirm→advance | `_tmp/slg_sandbox_real3d_4_0111_confirm.log` | PASS Advance，617 帧/5 图；`[SLG-3D]` 实例 19（AW6+EF13，模型 7，draws 20，27801 展开顶点，9267 三角）；焦点 MU103 eye=(−411.82,−144.16,−12311.64) target=(0,0,−12600) | `slg_0111_01_waiting.png` `6ff28bc3…`；`02_after_command.png` `c25c5e0c…`；`03_mid.png` `14b8be62…`；`04_verdict.png` `50b0b331…`；`05_finished.png` `906dc105…` |
| 0x0111 esc→gameover | `_tmp/slg_sandbox_real3d_4_0111_esc.log` | PASS GameOver，197 帧/4 图 | `01_waiting.png` `6ff28bc3…`（同上一致）；`02_after_command.png` `d6d47bdc…`；`04_verdict.png` `53237582…`；`05_finished.png` `d0099051…` |
| 0x0121 confirm→result | `_tmp/slg_sandbox_real3d_4_0121_confirm.log` | PASS Result，361 帧/6 图；`[SLG-3D]` 实例 21（AW9+EF12，模型 11，draws 34，40422 展开顶点，13474 三角）；焦点 MU201 eye=(−28909.37,2642.53,−28726.20) target=(−29400,2800,−29200)，yaw −134° pitch −13° d700，fovY30 near50 far188100 | `01_waiting.png` `70a744da…`；`02_after_command.png` `66d1c9a0…`；`04_verdict.png` `864cd302…`；`result_01_resting.png` `378ea9af…`；`result_02_fading.png` `875d67d6…`；`result_03_done.png` `dc95508a…` |

### 2.1 目视（代理本人看真机 PNG）

- `slg_0111_01_waiting.png`：顶栏「SLG M1 占位 · mp01_1_1 · 真实 3D 背景」+ 右上「HUD 占位 · 非 1:1」；标题/状态行不再重叠；画面主体是清晰的 MU103 蓝条纹灰白巡洋舰（黄绿舰艏、炮管/天线可辨），真实 cam1 首帧视角与 `--debug 3d` 的 MU103 单图一致（HUD 条遮住顶部 y<62 与底部 y>446 的小部分）；底部有「Enter/左键：全军攻击并开打（M1 占位规则）」「M1 占位：命中100% · 0.5s/发 · 非 1:1」与「3D: cam1 首帧 · au 帧 · Light 帧方向」。
- `slg_0111_03_mid.png`：AF 4/6、EF 8/13，倒计时 897s、f=197、code=-- 进行中；3D 舰体仍为 MU103；HUD 计时/计数随 M1 状态更新。
- `slg_0111_04_verdict.png`（esc 路径）：AW 0/6、EF 13/13、code=7（负）、f=158；**MU103 的 3D 舰体消失**，只剩顶部/底部占位条 → 存活过滤生效（MU103 阵亡后不再绘制；EF 虽存活但位于 cam1 焦点外，画面黑底）。
- `slg_0121_01_waiting.png`：`mp01_2_1` 真实 3D 深色战舰（MU201，近景居中，顶部/底部占位条），表格标题/计数为 mp01_2_1（AW 9/9、EF 12/12、900s）；说明同一套真实 3D 管线对 0x0121 也工作（位置用 UnitSpawn.matrix 兜底）。
- 0x0121 胜利后 `result_01/02/03` 仍为既有 `SlgResultScene` 2D 结果画面（真 ppscr00 底图 + 真数字）；3D pass 在 result phase 没有 draw_mesh3d → 自动不渲染 3D（黑底被结果画面覆盖）。

## 3. 与旧行为的关系（回归）

- `sprites_with_sink`（所有无 GPU 的 slg 测试路径）：完全走旧 `build` + solid 底 + 画布贴图，2 张 sprite、上传/更新/释放幂等测试不变（1589 passed 验证）。
- `--debug slg` 自动注入/截图/结算/退出码逻辑未改；同一命令现在首帧会多一行 `[SLG-3D]` 日志（并在 `scene.log` 里追加一条），`logs()` 的“最近事件”在旧实色占位里会多一条 `[SLG-3D] 真实 3D 已接…`（真实 GPU 路径）；无 GPU 测试不触发 real3d，日志断言不变。
- 若真实 3D 加载失败（缺资产/不支持的 mip/全部单位失败）或 draw 失败：`SlgScene::sprites` 自动回退旧实色占位画面（原 M1 行为），不会崩溃；`[SLG-3D]` 日志说明原因。
- `AdvScene` 集成：现有 `AdvScene::sprites(renderer)` 调用 `SlgScene::sprites(renderer)`（adv/mod.rs:8122/8127 附近），因此经 ADV → SLG 正常进入战斗时同样获得真实 3D 背景；`release_gpu` 会一并释放 3D 资源。

## 4. 当前实现口径/限制（不是原版 1:1）

| 项 | 现状 |
|---|---|
| 单位模型 | ✅ 全部 19/21 槽真实模型（A 档 mox[0] LOD0，共享 model；BMP 贴图）；未做 Motion/动画、变体 B/C、LOD 选择（固定 LOD0）。 |
| 单位位置/朝向 | ✅ 0x0111 用 au 帧世界矩阵（19/19）；⚠ 0x0121 暂用 UnitSpawn.matrix 兜底（au 帧未核实）；无移动/无阵型插值（M1 单位静止）。 |
| 相机 | ⚠ 固定原版 cam1 首帧最小实现（焦点 MU103/MU201，yaw/pitch/distance 来自 STAGE#11）；**未**含目标偏移 0xA4、半径 r→d_min clamp、盒碰撞、平滑环；**未**接输入旋转/缩放/平移、cam2 切换、焦点切换；M1 全程同一机位。 |
| 灯光 | ✅ 颜色真实；方向 = 场景 x Light 帧世界矩阵第 3 行（候选，待原版基准核符号）；rt-gfx 只做 Lambert+ambient（specular/Gouraud/雾/透明未做）。 |
| 存活反馈 | ✅ M1 `alive=false` 的单位不再绘制（阵亡消失）；⚠ 由 M1 占位规则决定（100% 命中/0.5s/发/无移动/AI），不是原版规则；无击破动画/爆炸/残骸/子弹。 |
| 场景背景 | ❌ 未画 30 个小行星（ob80A/81A/82A.mox）、行星公告板 ob20A/ob01/ob41、frea 光斑、hk 盒、星空；当前只有黑底清屏 + 单位。 |
| HUD | ⚠ 紧凑 M1 占位护栏条（顶栏+2 行状态+底部提示），明确标「M1 占位/HUD 占位/非 1:1」；**不是**原版 HUD `SLGF_32`，无原版按钮/图标/单位面板。 |
| 规则/结算 | ⚠ M1 占位规则/结果回写/结算 2D 仍沿用旧实现（docs/177/178）；M2 真实战斗规则未做。 |
| 性能/资源 | 首次 `sprites` 同步加载 7~11 模型/贴图（真机启动约一帧延迟，未测量）；`debug/slg.rs` 主场景退出时未显式 `release_gpu`（窗口/渲染器销毁回收）；游戏内 `AdvScene` 释放走 `SlgScene::release_gpu`。 |
| 基准 | ❌ 无原版 3D 战斗截图/录屏基准，不能宣称画面 1:1。 |

## 5. 收口/证据

- 代码提交：`ee369c1`（本批代码+docs/184）；台账 `2927363`（`remap_ledger.py 7be9afe` → 条目 3 漂移 3、重钉到 `ee369c1`；BEHAVIORS 无新增；`behavior_evidence` 21 passed，日志 `_tmp/ev_slg3d_1.log`）。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **02:58:38**，9,548,288 B，脚本确认「比最后一次改动新」；`_tmp/slg3d_build_release_script.log`）；最终 exe 复跑三条路径全部 PASS，等待帧 PNG 哈希与 §2 表一致（`_tmp/slg_sandbox_final3d_{0111_confirm,0111_esc,0121_confirm}.log`、`_tmp/slg_shots_final3d_*/`）：0111_confirm 617 帧/5 图、0111_esc 197 帧/4 图、0121_confirm 361 帧/6 图；`slg_0111_01_waiting.png` `6ff28bc3…`、`slg_0121_01_waiting.png` `70a744da…`。
- 测试日志：`_tmp/slg3d_full_tests.log`（desktop 1589 passed / 0 failed / 10 ignored，50.62s）；`_tmp/fmtx_text_final_tests.log`（16 passed）；`_tmp/ev_*`。
- 真机日志/图：`_tmp/slg_sandbox_real3d_4_{0111_confirm,0111_esc,0121_confirm}.log`；`_tmp/slg_shots_real3d_4_{0111_confirm,0111_esc,0121_confirm}/`；另有中间版本 `real3d_1/2/3` 记录面板半透明试验（`real3d_2`、`real3d_3` 已被紧凑护栏叠层取代，仅作过程证据）。

## 6. 下一步（按优先级）

1. **场景背景**（p3d-scene-bg）：`aa01_1_1.x` 30 小行星（ob80A/81A/82A.mox 实例 + 帧世界矩阵 + 随机缩放/旋转，SCENE #99+ 组）、`ao01_1_1.x` 行星公告板（ob20A.mox/SCENE #55+ Flare 表 `ob60A.tbl`/frea 光斑）、`STAGE #77/#78` ob41/ob01、`hk01_1_1.x`（text 网格已能提取；需顶点色/光照或纯色渲染）。验收仍用 `--debug 3d`/`--debug slg` 真机截图。
2. **相机完整化**：反汇编/实证目标偏移 `0xA4..0xAC`、边界球 r、d_min clamp、盒碰撞、ring 平滑、cam2 切换与输入（旋转/缩放/平移）映射；再替换固定首帧机位。
3. **渲染逼近**：cull 枚举、雾、透明/加法混合、specular/Gouraud、MSAA、顶点色（ob01/hk）、模型 frame 挂点层级/动画（Motion）、变体/ LOD 选择；`0x0121` 的 au 帧（若存在）核实。
4. **真实 HUD**（p3f）：`SLGF_32` 原版 HUD 资源/布局替换紧凑 M1 占位护栏；旧实色占位只能在无 3D 回退时保留。
5. **M2 真实规则**（p3g）：移动/攻击/伤害/命中/AI/任务/时序；替换 M1 占位规则后，3D 的存活/开火/移动/爆炸反馈再按真规则驱动；并继续找原版 3D 基准截图做最终 1:1 对照。
