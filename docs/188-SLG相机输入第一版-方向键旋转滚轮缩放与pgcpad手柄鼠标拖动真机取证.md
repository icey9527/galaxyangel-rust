# 188 · SLG 相机输入第一版：方向键旋转 / 滚轮缩放 / `pgcpad1` 旋转拖动 / `pgcpad0` 平移拖动（真机截图 + 根部公式）(2026-12-20)

> 依据 docs/185 §4（输入映射只读取证）、docs/182（相机状态/公式：`sub_43E960`、`sub_44E6B0`、`sub_44E2F0`、`sub_44E080`）。本批把 `SlgReal3d` 的固定相机改成**可交互相机状态**（yaw/pitch/distance/target/min/max），并把 `SlgScene::handle` 里已有 `InputEvent` 的相机输入接上：**方向键旋转、滚轮缩放、鼠标在 `pgcpad1`/`pgcpad0` 上拖动旋转/平移**；`--debug slg` 新增 `--cam-script orbit|zoom|drag|pan` 真机注入自测。`C` 切 cam1↔cam2、小键盘 2/4/6/8/±、Space 对焦、`0..5` 选机、H/M/A/F/G/S/R/I/O 指令键仍**未接**（需先给 rt-gfx 增加原始键码事件，见 §4）。

## 0. TL;DR

- `slg/real3d.rs`：
  - 新增纯函数（可单测）：
    - `forward_from_ypr(yaw,pitch)`：docs/182 §4.1 `(cos p·sin y, −sin p, cos p·cos y)`；
    - `apply_rotate(yaw,pitch,a2,a3)` = `sub_44E6B0`：`pitch += a3*0.0049999999`（仅 `|new| < 0.4π` 才写入，否则保持原值）、`yaw += a2*0.0049999999`（仅当 >2π 时 `% 2π`）；
    - `apply_pan(target,forward,d,a2,a3)` = `sub_44E2F0`：`v21 = −forward`（= normalize(ringA−ringB) 的即时值）；`v18=d*0.0022222223`；`v24=v18*a2`、`v20=v18*a3`；`target.x += v21.x*v20 + v21.z*v24`；`target.z += v21.z*v20 − v21.x*v24`；`target.y` 不变；
    - `apply_zoom(d,min,max,a)` = `sub_44E080`：`d' = d + d*a*0.001`，夹 `[min,max]`（a=+96 拉远、−96 拉近）。
  - `SlgReal3d` 新字段：`cam_yaw/cam_pitch/cam_dist/cam_target/cam_min_dist/cam_max_dist/fov_y_rad/near/far`；初值（docs/182 §5）：cam1 = STAGE#11 的 yaw 125°、pitch −16°、d 523、target=(0,0,−12600)（MU103 位置；偏移项未做，与 docs/184 相同）、min=100（原版有目标时 `max(100,min(3r,3W+r))`，r/W 数值 C，先取下界 100）、max=130000；cam2（仅 `--debug slg --camera cam2` 初值）= yaw 0、pitch 0.35π、d 119999、target=(0,0,0)、min=30000、max=130000。
  - 新方法：`rebuild_camera()`（forward→eye=target−d·forward→`Mat4::look_at_lh(eye,target,[0,1,0])`，fov/near/far 保持 SCENE#960）；`rotate_camera(a2,a3)`、`pan_camera(a2,a3)`、`zoom_camera(a)`；`camera_pose()`（测试/诊断）。
- `slg/scene.rs`：
  - `SlgScene::handle` 在**真实 3D 已加载**时（否则安全忽略）：`Up/Down`→`rotate(0,±32)`、`Left/Right`→`rotate(±32,0)`；`Wheel{delta}`→`delta>0` 拉近 `zoom(−96)` / `delta<0` 拉远 `zoom(+96)`（**滚轮→缩放的映射是暂定语义**：原版小键盘 ± 是 `sub_44E080(∓96)`（A）；滚轮来源 docs/185 §4 标 C，未在 `sub_417A60` 找到）；`PointerDown` 命中 `pgcpad1`(270..307,434..471)→进入 Rotate 拖动；命中 `pgcpad0`(333..370,434..471)→进入 Pan 拖动；`PointerMove` 按 `dx,dy`→`rotate(dx,dy)`、`dx,-dy`→`pan(dx,-dy)`（docs/185 §4 鼠标拖动口径）；`PointerUp`/`PointerLeave` 清拖动状态。
  - **点击保护**：按在手柄上时 `cam_click_suppressed=true`（窗口层释放时会在按下点合成 `Click`），该 `Click` 被吞掉，不触发 M1 全体攻击；未按在手柄上的 `Click` 与 `Confirm` 仍走 M1 开打；`Confirm` 清标志。新增 `cam_pad_at(x,y)` 命中函数。
  - `cam_drag: Option<CamPadDrag>`（Rotate{last}/Pan{last}）、`cam_click_suppressed: bool` 字段。
- `debug`（真机自测工具）：`DebugCmd::SlgSandbox` 新增 `--cam-script orbit|zoom|drag|pan`（默认 none；`--help` 有说明）；`Sandbox` 于 **frame 3**（等待截图之后、自动 Confirm frame 4 之前）注入脚本事件：
  - `orbit`：8×`Left` + 2×`Up` → yaw +8×0.16 rad=+73.34° → 198.34°；pitch +2×0.16 rad=+18.33° → +2.33°；
  - `zoom`：50×`Wheel{delta:-1}` → d=523×1.096^50≈**51171.6**（在 [100,130000] 内）；
  - `drag`：`PointerDown(288,452)`（pgcpad1 内）→`PointerMove(500,452)`（dx=212）→`PointerUp(500,452)` → yaw +212×0.005=+1.06 rad=+60.73° → 185.73°；
  - `pan`：`PointerDown(351,452)`（pgcpad0 内）→`PointerMove(471,452)`（dx=120,dy=0）→`PointerUp(471,452)` → target=(76.90, 0, −12490.18)（x + v21.z·v24=76.90；z − v21.x·v24=+109.82）。
  - 说明：脚本事件在 `SlgScene::handle` 之前由 Sandbox 直接送入（与真机窗口收到 `InputEvent` 后走同一条 `handle` 路径）；`--cam-script` 是 debug 工具 CLI 参数，不是业务环境变量。
- 测试：新增 `real3d::tests::camera_input_math_matches_docs_182_185`（纯数学：旋转 ±0.16 rad、pitch 限、zoom 0.904/夹紧、pan 位移与 y 不变）、`real3d::tests::real_mp01_1_1_camera_input_updates_pose`（真实资产：初值 125°/−16°/523/target，Left 后 yaw+0.16、zoom−96 后 d≈472.79、eye 转动）、`slg::tests::camera_pad_drag_and_scroll_do_not_issue_m1_attack`（无 3D 测试 sink 上方向键/滚轮/手柄拖动/释放 Click 不触发 M1 开打；非手柄位置 Click 仍开打）；debug 解析测试加 `--cam-script orbit` 与非法值拒绝。全量：**1596 passed / 0 failed / 10 ignored**（58.02s；+3）。

## 1. 真机验收（release 手建版 `cargo build --release -p desktop`，2026-12-20 03:58 前后）

命令（`GA_SAVE_DIR=D:\ga`；`GA_SHOT_DIR` 各目录）：

```powershell
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script orbit
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script zoom
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script drag
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script pan
```

四路全 **PASS**（Advance 617 帧/5 图）；日志 `_tmp/slg_sandbox_caminput_1_{orbit,zoom,drag,pan}.log` 均见 `frame=3 相机输入脚本 <name>（N 个事件）`；`[SLG-HUD]` 正常载入无警告。截图目录 `_tmp/slg_shots_caminput_1_<name>/`。等待帧（frame 2，脚本注入之前）四路均为 `2855866790a157be0cfa9c82bae975a69ba4ac4f15384accc010d6210e3d629b`（与 docs/187 一致 → 默认首帧未变）。

| 脚本 | 02_after_command（frame 10） | 03_mid | 04_verdict / 05_finished |
|---|---|---|---|
| orbit | `88d78ad5d899908be27e2520fc825026e7508b4f13961aff758c184e19c4d232` | `92ea0aeab7789b87…` | `ac6bb88bc069fad3…` |
| zoom | `204022eddb9c763c…` | `db3ebc861f4f6b6f…`（`_tmp/slg_shots_caminput_1_zoom/slg_0111_03_mid.png`） | `01163a3a4c3c3680…` |
| drag | `e4dcc0e1fe3f9cd9f5a4181d0ea4506e1fdbdf9617ded73ff2bdd1025a40a52b` | `415751d31b476891…` | `b90498932989b3e6…` |
| pan | `3f5444ed2e557d07da9a6539fd81975f4239184c5f40a9a37a7f5859f588b2a0` | `98dc9dd08ab4e7f0…` | `23c6a04317b2945b…` |

### 1.1 目视（代理本人看真机 PNG）

- **orbit `02_after_command.png`**：MU103 从首帧的左后方大侧面变成**右前方/机头朝右**视角（船头白色驾驶舱与黄色环在左、尾喷口在右），大小仍约半屏；真实 HUD（控制台/时间 `014:59.97`/左列 6 槽/左上护栏标签）保持原位完好。证明方向键旋转经 `SlgScene::handle`→`rotate_camera` 进入真实相机矩阵（不是换截图/换模型）。
- **zoom `03_mid.png`**：拉到 d≈51,172 后，画面从「只有 MU103 特写」变成**黑色星场中散布二十余块真实纹理小行星**（不同大小/朝向，贴图清晰），MU103 变成画面中心偏右的一个小亮点/小舰；真实 HUD 仍叠在最上层（控制台/时间 `014:56.84`/左列快捷槽/护栏 `AW 4/6 EF 8/13 f=197`）。证明滚轮缩放真实改 `cam_dist` 并重建视图投影；顺带首次在**正常 cam1 战场规则下**展示了 docs/186 接入的真实小行星背景（此前只在 `--camera cam2` 调试相机或 0x0121 看到小行星；此刻 AIM/背景仍是真实实例，非调试相机）。
- **drag `02_after_command.png`**：鼠标在 `pgcpad1` 旋转手柄上从 (288,452) 拖到 (500,452) 后，MU103 呈**近正前/机腹对镜头**的视角（三台发动机喷口/对称挂架正对画面，左右对称），与 orbit 的机头朝右视角不同；HUD 原位；时间 `014:59.97`、护栏 `进行中 f=7`。`drag` 的释放 Click 未在 frame 3 偷跑开打：若偷跑，frame 10 的 f 应为 8，实际 f=7 且 `AW 6/6 EF 12/13` 与自动 Confirm（frame 4）后 7 帧一致；另有单元测试锁定该行为。
- **pan `02_after_command.png`**：鼠标在 `pgcpad0` 平移手柄上从 (351,452) 拖到 (471,452) 后，MU103 整体**向右平移**到画面右半（船头白舱/黄环在右侧，左侧留出大片黑色），大小/朝向不变（dx=120 → target.x+76.9 / target.z+109.8）；HUD 原位；f=7。证明 `sub_44E2F0` 公式驱动的 ringB 平移生效。
- 四路画面中 HUD 各元素（右上时间底+7 数字、底部控制台+7 按钮+两只手柄、左列 6 槽）均未被相机输入破坏；`pgcbt`/`pgubt` 仍为静态贴图（拖动中无按下态高亮，未做）。

## 2. 公式核对（A 级：机器码/伪 C）

- `sub_44E6B0(this,a2,a3)`（`reverse/ida_pseudo/GA_chs_window.c` 54044 起，asm 0x44E6B0）：`v5 = a3*0.0049999999 + cam[412]`；`if (π*0.4 > |v5|) cam[412]=v5`；`v7 = a2*0.0049999999 + cam[416]`；`cam[416]=v7`；`if (v7 > 2π) cam[416]=fmod(v7,2π)`。本实现 `apply_rotate` 逐条件照搬（pitch 超界不写入；yaw 只在 >2π 时 fmod；负 yaw 不归一到正）。
- `sub_44E2F0(this,a2,a3)`（53902 起，asm 0x44E2F0）：伪 C 漏印 `v23[1]`；asm 0x44E3F2..0x44E4A2 确认 y 分量原样保留、仅改 x/z：`x += v21.x*v20 + v21.z*v24`、`z += v21.z*v20 − v21.x*v24`；`v21 = normalize(ringA−ringB)`（伪 C：`v21[0]=x、v21[1]=y、v22=z`，归一化后 `v21 = −forward`，与实测平移方向一致）；`v18 = cam[144]*0.0022222223`；`v23[1]=ringB.y` 未改（asm 中 `fchs` 作用于 x87 栈上的 `−v21[0]*v24`，并非对 ringB.y 取反——伪 C 的 `fchs` 行具误导性，以 asm 为准）。本实现用即时 `v21 = −forward_from_ypr(yaw,pitch)`（无平滑环时 ringA−ringB 即 −d·forward，归一化后 = −forward）。
- `sub_44E080(this,a2)`（53792 起）：`v4 = cam[144]*a2*0.001 + cam[144]`；若低于 `[148]` 写 min；若高于 `[152]` 写 max。本实现 `apply_zoom` 相同。小键盘 ± 对应 `a=∓96`（docs/185 §4）；滚轮暂映射同值（未取证）。
- 旋转/缩放后下一帧 `sub_43E960`：`forward=(0,0,1)·Rx(pitch)·Ry(yaw)`，`desiredEye=ringB−d·forward`，`lookAt(eye,target,up)`（docs/182 §4.3 S3/S7）——本实现 `rebuild_camera` 即该步（未做 S5 平滑与 S4 碰撞、未做 S2 ringB 压入/地图边界 clamp）。

## 3. 真机路径说明

- 在无 GPU 的 `FakeSink` 测试路径（`SlgScene::sprites_with_sink`）不会懒加载 `real3d`；此时 `cam_rotate/cam_pan/cam_zoom` 是 no-op（`real3d=None`），输入状态机（拖动命中/Click 抑制）仍正确。
- 真实窗口（正式 ADV 的 SLG 分支与 `--debug slg`）：`AdvScene::handle` 在 SLG 在屏时把所有 `InputEvent` 交给 `SlgScene::handle`（现有转发无需改动）；本批只扩 `SlgScene::handle` 的 Up/Down/Left/Right/Wheel/PointerDown/PointerMove/PointerUp/PointerLeave 分支。
- 真实窗口里方向键/滚轮/鼠标拖动已可实际用（rt-gfx `key_to_input` 已把 Arrow* 映射为 Up/Down/Left/Right、Wheel 映射为 `Wheel{delta}`、鼠标左键产生 PointerDown/Move/Up + 释放合成 Click；见 `crates/rt-gfx/src/input.rs`）。真机自测脚本为了可重复才直接向 `scene.handle` 注入同款 `InputEvent`（窗口层事件→`AdvScene`→`SlgScene::handle` 链路未改，见 §1 证据）。

## 4. 当前边界（相机输入仍非完整原版）

| 项 | 状态 |
|---|---|
| 已接且真机验证 | ✅ 方向键旋转（Up/Down/Left/Right → ±32 → yaw/pitch ±0.16 rad/次，pitch 限 \|pitch\|<0.4π）；滚轮缩放（暂定映射，±96/格，夹 [min,max]）；鼠标按 `pgcpad1` 拖动旋转（`dx,dy`→yaw,pitch，×0.005/px）；按 `pgcpad0` 拖动平移（`dx,−dy`→ringB x/z，`d/450` 步长）；手柄拖动释放的 Click 不误开打。|
| 未接（需原始键码事件） | ❌ **`C` 切 cam1↔cam2**（`sub_42DA20`；rt-gfx `InputEvent` 只有 Confirm/Cancel/Up/Down/Left/Right/Tab/BackTab/ToggleUi/Pointer*/Wheel 等，**没有字母键/数字键/小键盘事件**；`KeyA` 被映射为 ToggleAuto 与 SLG 无关）；❌ 小键盘 2/4/6/8 平移（`sub_44E2F0(0,±32)/(±32,0)` 的键盘入口；底层 `pan_camera` 已实现，只差键码→事件映射）；❌ 小键盘 +/− 缩放（同上，底层 `zoom_camera` 已实现；当前只能滚轮/脚本）；❌ `Space` 对焦/清焦（现有 `InputEvent::ToggleUi` 是空格但语义为切 UI 显隐，未接 SLG 对焦）；❌ `0..5` 选 AW、`H/M/A/F/G/S/R`（+Shift）指令 1..7/11..13/15/16、`I/O` 9/10、`Esc` 仍是 M1 语义（不下令直接开打，不是原版退出）。|
| 相机行为近似 | ⚠ 无平滑：原版 `sub_43E960` S5 有 ringA/ringB 4 槽历史 + `len>1 && !snap` 时指数平滑 `step=len*10*dt`、输入置 `cam[0x88]=1` 下一帧吸附；本实现每次输入立即写 eye=target−d·forward（等价 snap 后最终值）。⚠ 无地图边界 clamp（`sub_43D660` 对 ringB 的 x/z 夹取）；⚠ 无 S4 目标边界盒把相机推出表面×1.1；⚠ cam1 `up` 固定 (0,1,0)（原版用焦点世界矩阵第 2 行；MU103 静态帧该行即 (0,1,0)，一致）；⚠ cam1 min 距离用 100（原版有目标时按 `max(100,min(3r,3W+r))` 重算，r/W 数值 C 未定）。|
| 输入语义近似/未验 | ⚠ 滚轮→缩放是**本实现暂定映射**（原版机码只证明小键盘 ± 走 `sub_44E080(∓96)`；滚轮来源未找到，docs/185 标 C）；滚轮 `delta` 只取符号（每次事件 ±1 格 96，不按 \|delta\| 倍增）；⚠ 鼠标拖动按像素增量 `dx*0.005` 直接旋转（原版 `sub_45B290` 拖动累加/中心回弹细节未逐指令还原）；⚠ HUD 手柄拖动时无按下态贴图/悬停态（`pgcpad` f 态未接）；非手柄区域左键仍是 M1 全体攻击（原版左键是选中/UI 确认分支，未接）。|
| 其它 | `--camera cam2` 仍只是 debug 初值机位（可叠加相机输入）；`--cam-script` 仅 debug 工具（orbit/zoom/drag/pan，事件数与顺序固定，见 §0）；HUD/3D 其余缺口同 docs/186/187。|

## 5. 收口/证据

- 代码：`apps/desktop/src/modes/slg/real3d.rs`（相机状态字段、4 个纯函数、rebuild_camera/rotate_camera/pan_camera/zoom_camera/camera_pose、+2 测试）、`slg/scene.rs`（CamPadDrag/cam_pad_at/字段、handle 相机分支+Click 抑制、cam_rotate/cam_pan/cam_zoom）、`slg/tests/mod.rs`（+1 测试）、`modes/debug/mod.rs`（`--cam-script` 解析/帮助/字段）、`modes/debug/slg.rs`（解析/校验、Sandbox 字段/构造、frame 3 脚本注入、+解析测试）。
- 测试：`_tmp/caminput_full_tests.log`（desktop --bin desktop：**1596 passed / 0 failed / 10 ignored**，58.02s）。
- 真机（手建 release 03:58 前后）：四路 `--cam-script` PASS（617 帧/5 图），日志/图路径与哈希见 §1；等待帧与 docs/187 完全一致 `28558667…`；`[SLG-HUD]` 无警告。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **04:07:03**，9,607,168 B，脚本确认「比最后一次改动新」；`_tmp/caminput_build_release_script.log`）；最终 exe 复跑七路全 PASS：默认回归 `0111 confirm` 617 帧/5 图、`0111 cam2` 617 帧/5 图、`0121 confirm` 361 帧/6 图——等待帧哈希与 docs/187 完全一致（`28558667…`/`a4b52bf8…`/`aa2ad1bc…`），`0111 02 a1875598…/03 f23bd67f…` 与 `cam2 02 85860550…/03 ec9c65e5…`、`0121 02 1b483192…` 也逐一相同（默认路径零回归）；`orbit`/`zoom`/`drag`/`pan` 四路 617 帧/5 图，`02_after_command` 哈希与手建版逐一相同（`88d78ad5…`/`204022ed…`/`e4dcc0e1…`/`3f5444ed…`），`03_mid` 为 `92ea0aea…`/`db3ebc86…`/`415751d3…`/`98dc9dd0…`；日志 `_tmp/slg_sandbox_final_cam_*.log`、图 `_tmp/slg_shots_final_cam_*/`。代码提交 `6caa48a`；台账重钉提交见 git log（`remap_ledger.py 99cf0c8` → 7 漂移，手工修 2 条 Confirm/Click 失配 + 新增 18 条相机输入 Unverified 登记；behavior_evidence **21 passed**，`_tmp/ev_caminput_2.log`）。
- 下一步：① rt-gfx 增加**原始键码事件**（如 `InputEvent::RawKey(u16)`/SLG 专用键码变体）并在窗口层接 KeyC/Numpad2/4/6/8/NumpadAdd/Subtract/Space/Digit0..5/H/M/A/F/G/S/R/I/O → `SlgScene::handle` 接 `C` 切 cam1/2、小键盘平移缩放、Space 对焦、0..5 选机与指令键（同时更新 behavior_evidence 台账）；② 相机平滑 ringA/ringB + 地图边界 clamp + 目标盒推出；③ HUD 动态项/点击/悬停（f/B 态、UnitStatus/HP、pgured/pgumax、雷达、消息窗、淡入）；④ p3d 剩余（行星公告板 DDS/billboard、CFlare、ob41/ob01/hk、小行星随机量/公转/LOD）；⑤ M2 真实规则替换 M1 占位并删左上护栏。
