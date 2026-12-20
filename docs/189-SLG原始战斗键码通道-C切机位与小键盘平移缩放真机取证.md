# 189 · SLG 原始战斗键码通道（rt-gfx `InputEvent::SlgKey(VK)`）：C 切 cam1↔cam2、小键盘 2/4/6/8 平移、小键盘 ± 缩放（真机截图）(2026-12-20)

> 依据 docs/185 §4（`sub_417A60` 的 VK 分派表）、docs/182 §5.2（`sub_42DA20` 切相机）、docs/188（相机状态/公式/手柄输入第一版）。上一轮只接了 rt-gfx 已有的方向键/滚轮/鼠标事件；`C`、小键盘、Space、`0..5`、指令键没有对应的 `InputEvent`。本批给 rt-gfx 增加**原始战斗键码事件** `InputEvent::SlgKey(u16)`（Windows VK；按下边沿；Shift 编入 bit15），并把已取证且底层已就绪的三组键在 `SlgScene::handle` 接上：**C 切机位、小键盘 2/4/6/8 平移、小键盘 +/− 缩放**。其余键（Space 对焦、0..5 选 AW、H/M/A/F/G/S/R/I/O 指令）已送入 `handle_slg_key` 但语义未接（静默忽略，不改 M1 状态）。

## 0. 实现

### 0.1 `crates/rt-gfx/src/input.rs`：`InputEvent::SlgKey(u16)`
- 新变体加到 `InputEvent`（`ALL_NAMES`/`name()` 同步）；`slg_key_vk(KeyCode) -> Option<u16>`：`C`=0x43、小键盘 2/4/6/8=0x62/0x64/0x66/0x68、小键盘 +=0x6B / −=0x6D、`Space`=0x20、`Digit0..5`=0x30..0x35、`H/M/A/F/G/S/R/I/O`=0x48/0x4D/0x41/0x46/0x47/0x53/0x52/0x49/0x4F（Win32 VK；与 docs/185 §4 表一致）。
- `key_to_input`：在「其余键只在 Released 发 ADV/map 语义」规则**之前**，`Pressed` 时若命中 `slg_key_vk` 则返回 `Some(InputEvent::SlgKey(vk))`：
  - 小键盘 2/4/6/8/+/- 允许系统自动重复（按住连续平移/缩放）；`C`、`Space`、`0..5`、字母键自动重复被丢弃（只首次按下发）。
  - `Released` 仍走原有语义表：`Space` 抬起仍发 `ToggleUi`、`KeyA` 抬起仍发 `ToggleAuto`、方向键/Enter/Esc 仍在抬起发原事件 —— **ADV/map 既有键位零改动**；其它模式收到 `SlgKey` 一律忽略。
- `apply_modifiers`：`shift && SlgKey(vk)` → `SlgKey(vk | 0x8000)`（为 H/M/A/F/G/S/R 的 Shift→alt 指令预留；本轮未消费）；Tab+Shift→BackTab 不变。
- 影响面：`interactive.rs`、`title/state.rs` 的穷尽 `match InputEvent` 各加一条忽略臂（不消费）；`apps/desktop/tests/input_audit.rs` 的 `INPUT_EVENT_COVERAGE` 登记 `SlgKey`（从 ADV 角度是 `Unimplemented`：ADV/标题/map 不消费，仅 SLG 在屏时由 SLG 闸门转给 `SlgScene::handle`，理由写明已接/未接项）。
- 单测 `input::tests::slg_raw_keys_fire_on_keydown_and_encode_shift`：C/小键盘/±/Space/0..5/H..O 的 Pressed→VK、Released→None、自动重复规则（小键盘可重复、C 等丢弃）、Space/KeyA 抬起原语义保持、Shift bit15。另更新 `all_names_matches_name_method` 采样与 `key_release_and_unknown_keys_are_ignored`（Space/KeyA 按下现在会发 SlgKey，移出「KEYDOWN 静默」循环并注明）。

### 0.2 `slg/real3d.rs`：两套相机 rig + `toggle_camera`（`sub_42DA20`）
- 抽出 `CamRig { yaw, pitch, dist, target, min, max }`；`SlgReal3d` 字段改为 `cam1: CamRig, cam2: CamRig, cam2_active: bool`（对应 `battle+7816`）。
  - cam1 初值 = STAGE#11 yaw125°/pitch−16°/d523 + 焦点 MU103 target(0,0,−12600)、min100/max130000（同 docs/188）。
  - cam2 初值 = yaw0 / pitch0.35π / d119999 / target 原点、min30000/max130000（docs/182）；`--camera cam2` 只是把 `cam2_active` 初值设为 true（调试机位行为不变：target 原点）。
- `rebuild_camera`/`rotate_camera`/`pan_camera`/`zoom_camera`/`camera_pose` 改为作用在当前 active rig；`active_rig/active_rig_mut` 取 cam1/cam2。
- `toggle_camera() -> bool`（= 当前是否 cam2）：翻 `cam2_active`；**切到 cam2 时 `cam2.target = cam1.target`**（= 焦点 MU103；原版 cam2 的 ringB 在成为当前相机后的下一帧由焦点 p 压入，本实现无平滑环故直接取焦点）；cam2 用自身的 yaw/pitch/distance（初值 0 / 0.35π / 119999，之后在 cam2 上的旋转/缩放保留在 cam2）；切回 cam1 恢复 cam1 上次的交互状态（旋转/缩放/平移保留）。未复刻 `sub_42DA20` 把当前 eye 压入另一相机 ringA 的历史（无 ringA 平滑）。
- 新增单测 `camera_toggle_switches_cam1_cam2_and_restores`：真实资产加载 → cam1 旋转/缩放 → C → cam2 yaw0/pitch0.35π/d119999/target=MU103 → cam2 zoom(+96) 夹到 130000 → cam2 旋转不污染 cam1 → C → cam1 恢复 yaw/pitch/d。

### 0.3 `slg/scene.rs`：`InputEvent::SlgKey(vk) => handle_slg_key(vk)`
- `0x43` C：`real3d.toggle_camera()`，stdout 打 `[SLG-CAM] C → 当前相机 cam2（全景机位…）/cam1`（无真实 3D 时 no-op）。
- 小键盘 `0x62`(2)→`pan(0,+32)`、`0x64`(4)→`pan(+32,0)`、`0x66`(6)→`pan(−32,0)`、`0x68`(8)→`pan(0,−32)`（docs/185 §4；同 `sub_44E2F0`）。
- 小键盘 `0x6B`(+)→`zoom(−96)`（拉近）、`0x6D`(−)→`zoom(+96)`（拉远）（docs/185 §4 `sub_44E080`）。
- 其余 VK（Space 0x20、0..5 0x30..0x35、H/M/A/F/G/S/R/I/O 及 Shift 高 bit）→ `_ => {}` 静默忽略，**不改 M1 开打/等待状态**。
- 键盘 `C/小键盘/±` 产生的 `SlgKey` 与方向键/滚轮/鼠标拖动一样不作为 Confirm/Click，不会误开打。

### 0.4 debug 真机自测工具：`--cam-script` 新增三种脚本
- `toggle`：frame 3 注入 1×`SlgKey(0x43)`（C）；
- `numpadpan`：frame 3 注入 2×`SlgKey(0x62)`（小键盘2） + 2×`SlgKey(0x64)`（小键盘4）；
- `numpadzoom`：frame 3 注入 20×`SlgKey(0x6D)`（小键盘−，拉远）。
- `--help` 与 parse/run 白名单同步；仍是 debug-tools CLI 参数（非业务环境变量）。

## 1. 真机验收（手建 release `cargo build --release -p desktop`，2026-12-20 04:2x；最终脚本版见 §3）

```powershell
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script toggle
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script numpadpan
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance --cam-script numpadzoom
```

三路全 **PASS**（Advance 617 帧/5 图；`[SLG-HUD]` 正常无警告）。日志 `_tmp/slg_sandbox_rawkey_3_{toggle,numpadpan,numpadzoom}.log`；图 `_tmp/slg_shots_rawkey_3_*/`。等待帧（frame 2，脚本前）三路与默认均为 `2855866790a157be0cfa9c82bae975a69ba4ac4f15384accc010d6210e3d629b`（docs/187 基线）。`toggle` 日志见 `[SLG-CAM] C → 当前相机 cam2（全景机位；docs/182 初值+对焦目标，未平滑）`。

| 脚本 | 02_after_command（frame 10） | 03_mid | 04_verdict |
|---|---|---|---|
| toggle | `9fafccc1edf95dad9f5c391407a78cc31edba68088c50590cbafe91f79d28409` | `284d2d48be5c54f37ce6a8a844de4de3f613e8d05e12cb2ae7da29eb71a1a685` | `6ddf429f…` |
| numpadpan | `c9b6580fa47986f6d8c49bcf8a38509e70c4d4aed8cca79bc8430391836e7d48` | `29c91b95…` | `205fd310…` |
| numpadzoom | `a45a8eb885eca2e9b4f1a7d781c09aab388ac5382914922d29f4f2e63c835919` | `27559dd2…` | `b1698cf8…` |

### 1.1 目视（代理本人看真机 PNG）
- **toggle `02_after_command.png` / `03_mid.png`**：按 C 后画面从 MU103 近景切到**高空全景**：黑色星场里从上到下散布约 20 块真实纹理小行星（不同大小/朝向/贴图），MU103 缩到几乎不可见的小点（d=119999 从上方看）；真实 HUD（控制台/时间 `014:59.97`→`014:56.84`/左列 6 槽/护栏）仍原位，计时/存活随自动 Confirm 后战斗更新。证明 C 经 `SlgKey(0x43)`→`handle_slg_key`→`toggle_camera` 切到 cam2 并重建视图投影。
- **numpadpan `02_after_command.png`**：小键盘 2、4 各两次后，MU103 从首帧（左侧船身贴边）整体移到**画面中央偏右、完整入镜**（约 x160..530,y190..365），大小/朝向不变；HUD 原位、f=7。证明 `SlgKey(0x62/0x64)`→`pan_camera(0,+32)/(+32,0)`（`sub_44E2F0`）生效，且这些键不触发开打（若 frame 3 误开打，frame 10 f 应为 8；实际 f=7，与自动 Confirm frame 4 后一致）。
- **numpadzoom `02_after_command.png`**：小键盘 − 20 次后（d=523×1.096^20≈**3269.8**），MU103 缩成中央偏右的小舰（约 60px 宽），右上角边缘出现一块巨大的真实贴图小行星局部；HUD 原位、f=7。证明 `SlgKey(0x6D)`→`zoom_camera(+96)` 生效。
- 补充观察（诚实记录）：本轮**第一次**手建 release（rawkey_1，改动全同）等待帧哈希为 `6a5adc51…`，与 docs/187 基线 `28558667…` 逐像素差异仅 120/307200 像素、全部在 MU103 轮廓边缘（单像素级别 1..124 的亮度差，HUD 区域 0 差），放大 8 倍可见孤立边缘点；随后两次同源码重建（rawkey_2/3）等待帧又回到 `28558667…`，默认 0111、orbit 等历史哈希全部复现。判定为**重编译二进制在 MSAA/光栅边缘上的亚像素级非确定性**（非相机/模型/引擎逻辑改动；相机日志 eye/target 完全一致）。最终交付哈希以脚本版 exe 实测为准（§3）。

## 2. 边界（本轮新增/仍未接）

| 项 | 状态 |
|---|---|
| 已接且真机验证 | ✅ rt-gfx 原始键通道 `SlgKey(VK)`（Pressed、Shift bit15、小键盘可重复）；`C` 切 cam1↔cam2；小键盘 2/4/6/8 平移；小键盘 +/− 缩放（`sub_44E080` 的 ±96）。ADV/map 既有键位不变，`input_audit` 已登记。|
| 已送入但**未接语义** | ❌ `Space`(0x20) 对焦选中/清焦（`sub_44F950`→`sub_434540`）；❌ `0..5` 选 AW 槽（`sub_44E860`，需选中状态/槽→单位表/单位 HUD 标记）；❌ `H/M/A/F/G/S/R/I/O` 指令 1..7/9/10 与 Shift+H/M/A/G/S 的 11..16（`sub_44FF40`，需单位选中与指令/任务目标系统）；这些键已在 `handle_slg_key` 收到并静默忽略，**不改 M1 状态**。|
| 相机近似（同 docs/188 + 新） | ⚠ 无 ringA/ringB 4 槽历史与 `len×10×dt` 指数平滑；⚠ 切 cam2 时 target 取 cam1 当前 target（无 ringB 压入/平滑；cam2 初始环形 hist 未模）；⚠ 切回 cam1 保留其交互后的 yaw/pitch/d/pan（原版还涉及 ringA 压入 eye）；⚠ 无地图边界 clamp、无目标盒推出；⚠ cam1 up 固定 (0,1,0)；⚠ cam1 min=100 暂取；滚轮→缩放仍暂定映射（现在有真正小键盘 ± 可用）。|
| 其它 | HUD 仍为 docs/187 第一版（静态控制台/快捷槽，无鼠标点击按钮、无 f/B/L 态、无雷达/消息窗/动态 UnitStatus/pgured/pgumax/淡入）；`C` 切换后 HUD 不随 cam2 变化（原版可能切面板/隐藏项，未做）；小行星仍无随机缩放/旋转/公转/LOD，行星公告板/frea/ob41/ob01/hk/星空未做；M1 占位规则未动；仍无原版运行截图基准，非 1:1。|
| 调试自测 | `--cam-script toggle|numpadpan|numpadzoom` 是直接向 `SlgScene::handle` 注入 `InputEvent::SlgKey(VK)`（与窗口层 `key_to_input` 产出的同变体同 VK；键码映射本身由 rt-gfx 单测覆盖，未在真窗用 OS 级按键自动化验证）。|

## 3. 收口/证据

- 代码：`crates/rt-gfx/src/input.rs`（SlgKey/`slg_key_vk`/Pressed 分发/Shift bit/单测+旧测试更新）、`slg/real3d.rs`（CamRig/cam1/cam2/cam2_active/toggle_camera/测试）、`slg/scene.rs`（SlgKey 分支+handle_slg_key）、`slg/tests/mod.rs`（all_input_events 采样 23、无攻击列表加 SlgKey）、`modes/debug/mod.rs`+`slg.rs`（--cam-script 新三值/帮助/脚本）、`modes/interactive.rs`+`modes/title/state.rs`（SlgKey 忽略臂）、`tests/input_audit.rs`（SlgKey 登记）、`docs/189`。
- 测试：`cargo test -p rt-gfx` → **176 passed / 0 failed / 0 ignored**（0.66s，`_tmp/rawkey_rtgfx_tests.log`）；`cargo test -p desktop --test input_audit` → **11 passed**；`cargo test -p desktop --bin desktop` → **1597 passed / 0 failed / 10 ignored**（48.74s，`_tmp/rawkey_full_tests3.log`；+1 toggle 测试；maps GPU 测试在并发全量中曾偶发 1 次失败、单独与重跑全量均通过）。`behavior_evidence`：见下（台账重钉后 21 passed）。
- 真机（手建 release 04:2x）：toggle/numpadpan/numpadzoom 三路 PASS（617 帧/5 图），哈希/目视见 §1。
- `behavior_evidence`：台账重钉到 `8ec7e40`（`remap_ledger.py 7768344` → 108 条/51 漂移自动重钉）后新增 36 条 `Behavior`（rt-gfx `slg_key_vk` 23 条 + 自动重复白名单 6 条 + Pressed→SlgKey 1 条 + Shift bit15 1 条 + `scene.rs:1229` 原始键分派 1 条 + debug `--cam-script` 4 条）与 2 条 `NON_BEHAVIOR_SITES`（interactive/title 的忽略臂）；**21 passed**（`_tmp/ev_rawkey_2.log`，台账提交 `d54c8b3`）。
- 最终 release：`tools/build_release.ps1` 重建 exe（2026-12-20 **16:01:56**，9,619,968 B，脚本确认「比最后一次改动新」；`_tmp/rawkey_build_release_script2.log`；首次脚本运行因只改了测试台账、cargo 无源变更未重建而被新鲜度检查拦下，touch `apps/desktop/src/main.rs` mtime 强制重建后通过）。最终 exe 复跑七路全 PASS、`[SLG-HUD]` 均无警告：默认 `0111 confirm` 617 帧/5 图（waiting `28558667…`、02 `a1875598…`、03 `f23bd67f…`）、`0111 esc` 197 帧/4 图（waiting `28558667…`、02 `f0c52d41…`）、`0111 cam2` 617 帧/5 图（`a4b52bf8…`/`85860550…`/`ec9c65e5…`）、`0121 confirm` 361 帧/6 图（`aa2ad1bc…`/`1b483192…`/result `378ea9af…`）——全部与 docs/187/188 记录逐一相同；`toggle`/`numpadpan`/`numpadzoom` 三路 617 帧/5 图，`02/03` 哈希与手建版 rawkey_3 逐一相同（`9fafccc1…`/`284d2d48…`、`c9b6580f…`/`29c91b95…`、`a45a8eb8…`/`27559dd2…`），`toggle` 日志见 `[SLG-CAM]` 行。日志 `_tmp/slg_sandbox_final_rawkey2_*.log`、图 `_tmp/slg_shots_final_rawkey2_*/`。
- 下一步：① `Space` 对焦 + `0..5` 选 AW 槽（需要选中状态/槽→单位表；Space 清焦/设焦可先做，选机再视 HUD 焦点态）；② 指令键 H/M/A/F/G/S/R/I/O（`sub_44FF40` 指令/任务目标系统，M2 真实规则核心）；③ HUD 动态与点击（`pgcbt02..07` 按钮动作、f/B/L 态、UnitStatus/HP、pgured/pgumax、雷达、消息窗、淡入）；④ p3d 剩余（行星公告板 DDS/billboard、CFlare、ob41/ob01/hk、小行星随机量/公转/LOD）；⑤ M2 真实战斗规则替换 M1 占位并删左上护栏；相机平滑/边界（可选后置）。
