# docs/239 — SLG 玩家可用入口 `--slg-preview` 与 M 键真实战斗预览装载（`m2key`）

> 日期：2026-12-22（Asia/Tokyo）。基线 HEAD `d2420b6`；**未 commit、未 push**（工作树改动，由主代理代为提交）。
> 本文件记录：面向玩家的顶层入口 `desktop.exe --slg-preview`、正常 SLG 等待指令界面按 `M` 装载同一预览、
> debug 自证入口 `--cam-script m2key`（frame 3 注入真实 `SlgKey(0x4D)` 走 `SlgScene::handle`）、真机日志/帧数/图哈希、
> 旧路线回归、测试、最终 exe 与诚实边界。

## 1. 结论（TL;DR）

- **玩家可用入口已接通**：`target\release\desktop.exe --slg-preview`（无需 `--debug` / `--cam-script`）
  → 640×480 真窗口，frame 3 通过真实 `SlgScene::handle(InputEvent::SlgKey(0x4D))` 的 **M 键入口**装载
  m2heavy 真实战斗预览（WE200+WE202，debug 注入任务）→ **auto=none 等待真实玩家 Enter/左键**（日志 0 次自动 Confirm）
  → 玩家确认后走正常 Confirm/`issue_all_attack` 开打 → PASS GameOver。
  Esc/关窗正常退出（exit=0，**不发送 Cancel、不误开打**）。
- **自动化 smoke**（环境变量 `GA_PREVIEW_AUTO_CONFIRM=1`，仅测试用、不写进 `--help`）：
  `desktop.exe --slg-preview` → **PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18**，
  18 张图与旧 m2heavy 基线 **逐张 SHA256 相同**，规则计数同 m2heavy（见 §4/§5）。
- **正常输入路径的 M 键**（仅 `debug-tools`，仅 `awaiting_order && payload==0x0111 && debug_m2approach.is_none()`）：
  `SlgKey(0x4D)` → `debug_m2heavy_setup()` + `debug_m2approach_view()`；装载后 **仍 `awaiting_order=true`**；
  打印（stdout `[SLG] ` 前缀 + `push_log` 原文）：
  `真实战斗预览已装载（WE200+WE202，debug 注入任务/非原版默认局）；按 Enter 或鼠标左键开始；M 只装载一次`。
  重复按 M（含 Shift+M 0x804D）不重复 setup/日志；未按 M 的默认 0111 路径行为/像素/哈希不变；其它键/相机键不变；
  `--no-default-features` 构建里 M 臂为空（无效）。
- **`--cam-script m2key`**（仅 `debug-tools`，仅 0x0111；真机自证 M 键路径）：
  frame 3 **不直接调用 `debug_m2heavy_setup`**，而是向真实 `SlgScene::handle` 注入 `InputEvent::SlgKey(0x4D)`；
  由 M 键入口装载；frame 4 既有自动 Confirm 照常开打；后续复用 m2heavy 引擎 / 13 张截图 / 日志 / SUMMARY / 收尾。
  真机：`PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18`
  （日志 L36 `frame=3 相机输入脚本 m2key（1 个事件）` → L43 M 装载提示 → L45 `frame=4 自动注入 Confirm` → L2147 PASS）。
  **与旧 m2heavy 18/18 图同 SHA256**；4 条 SUMMARY 规则行逐字相同；旧 `--cam-script m2heavy` 仍直接 setup、输出不变。
- **旧回归零漂移**（同一最终 exe；对比本次改动前同机 release 基线）：m2heavy 18/18、默认 0111 5/5、
  m2approach 15/15、m2gunfight 20/20 逐张 SHA256 相同（帧数/outcome 也相同）。
- **测试**：全量 `cargo test --offline -p desktop --bin desktop` → **1764 passed; 0 failed; 10 ignored**（基线 1754/10，+10 新测）。
  `cargo check -p desktop --no-default-features --offline` → OK。无 `debug-tools` 真构建 `--slg-preview` → exit=1 并打印
  `此构建不含预览（--slg-preview 需要 debug-tools feature；当前是不含调试功能的发布构建）。`
- **最终 exe**：`target\release\desktop.exe`，mtime **2026-12-22 12:38:37**（本地），size **10,488,832 B**，
  SHA256 **`21A9F343F94939B8148A4844B68142AFED9771C9119F26941DA94251B150651A`**。
  其后仅新增 `#[cfg(test)]` 测试（不参与 release bin 编译），再 `cargo build --offline --release` 为 up-to-date（0.27s），
  exe mtime/size/SHA256 未变；本次全部真机 run 用的就是该 exe。

## 2. 规格与用法

### 2.1 顶层玩家入口 `--slg-preview`

- `cli.rs`：新增 `Action::SlgPreview`；解析 `--slg-preview`（顶层玩家动作，**不进** `--debug`）。
  可与 `--fullscreen` / `--logical-size` / `--encoding` 等通用开关共存；不改变已有 `--adv`/无参数/`--debug` 语义。
- 冲突（解析期 `Err`，`main` 打印到 stderr 并 exit 1，不 panic；`--help` 仍优先）：
  - `--slg-preview` 与 `--adv`（任意顺序）→ `--slg-preview 不能与 --adv 混用：真实战斗预览是独立玩家入口；请单独运行 desktop --slg-preview（或改用 desktop --adv）。`
  - `--slg-preview` 与 `--debug`（含 `--debug slg ...`，任意顺序）→ `--slg-preview 不能与 --debug 混用：它是顶层玩家入口，不是调试子命令；请单独运行 desktop --slg-preview（调试沙箱用 desktop --debug slg ...）。`
  - 旧的平铺调试开关（如 `--ui`）仍按既有 `legacy_switch_error` 拒绝。
- `--help`（游戏节）新增：
  ```
    --slg-preview  真实战斗预览：MU101 对 MU201，按 Enter/左键开始，Esc/关窗退出；
                   当前为 debug 注入任务的预览，不是完整原版默认局
  ```
  （无 `debug-tools` 构建的帮助多一行 `（此构建不含预览：需要 debug-tools feature）`）。
- `main.rs` 分派：`Action::SlgPreview => run_slg_preview()`；
  `#[cfg(feature="debug-tools")]` → `modes::debug::slg::run_preview()`；无 feature → 打印「此构建不含预览…」并 `ExitCode::FAILURE`。
- `modes::debug::slg::run_preview()`（仅 debug-tools）：复用现有 `sandbox_run`（同一真窗口/GPU/真实 3D/截图/summary/收尾），参数固定：
  `payload=0x0111`、`cam_script="m2key"`（frame 3 注入 M 键走真实 handle）、`auto=none`（**等待真实玩家，不自动开打**）、
  `expect=any`、`max_frames=200000`、`camera="cam1"`。窗口标题：
  `GA - SLG 真实战斗预览（Enter/左键开始；Esc/关窗退出）`，640×480。
- 真实窗口输入：`auto==None` 时 `Sandbox::input` 本就原样把窗口事件交给 `SlgScene::handle`（既有路径）：
  Enter（Released 边沿）→ `InputEvent::Confirm`；鼠标左键 press+release → `PointerDown` + `Click` → `issue_all_attack`。
  预览不会自动 Confirm（无环境变量时日志 `auto=none`，帧循环不会调用 `auto_event()`）。
- Esc/关窗退出：`sandbox_run` 显式 `App::new(...).exit_on_escape(true)`（与 rt-gfx 默认相同）。rt-gfx `window.rs`
  在 `exit_on_escape` 时把 Esc → `dispatch(InputEvent::Quit)` + `event_loop.exit()`，**不会**把 `Cancel` 交给
  `SlgScene::handle`（避免 awaiting 时 Esc 走「不下令开打」→ GameOver）。关窗同理。没有 outcome 且未 failed =
  预览正常退出（exit 0，日志 `[slg-sandbox] 预览结束（玩家 Esc/关窗；未形成 outcome，属正常退出）：frames=… shots=…`）；
  已形成 outcome（含 smoke）仍走 `verdict`/`PASS` 逻辑。
- `GA_PREVIEW_AUTO_CONFIRM=1`（**仅自动化 smoke，不写进用户帮助**）：`run_preview` 改用既有 `auto=confirm` +
  `expect=gameover`（frame 4 注入一次 Confirm；同一 m2key/M 键装载路径）；其余值/未设 → `auto=none/expect=any`。

### 2.2 正常 SLG 输入路径：M 键装载同一预览（`SlgScene::handle_slg_key`）

- 触发条件（全部满足才生效）：`awaiting_order==true`、`payload==0x0111`、`debug_m2approach.is_none()`
  （尚未启用任何 debug_m2approach / 旧 m2heavy 直装 / 已按过 M）、且仅 `debug-tools` feature。
  `SlgKey(0x4D)`（`M`；`handle_slg_key` 既有 `vk & 0x7FFF` → Shift+M 0x804D 也走同一入口）。
- 动作：`debug_m2heavy_setup()` + `debug_m2approach_view()`（与 `--cam-script m2heavy` 同一引擎/机位/规则）；
  **不修改 `awaiting_order`**（保持 true）；不调用 `issue_all_attack`；不自动开打。
- 装载成功（`m2heavy_demo_enabled()`）时打印：stdout `[SLG] 真实战斗预览已装载（WE200+WE202，debug 注入任务/非原版默认局）；按 Enter 或鼠标左键开始；M 只装载一次`
  + `push_log` 同文（无前缀）。`debug_m2heavy_setup` 自己的日志/幂等防护保留（`已设置，跳过重复 setup` 不会在 M 重复时出现，因为 M 入口先判 `debug_m2approach.is_none()` 直接 no-op）。
- 重复按 M：no-op（不重复 setup、不重复提示、不推进任务）。
- 未按 M：`handle_slg_key` 仅新增 `0x4D` 臂（此前落 `_ => {}`），其它键/Confirm/Click/Cancel/相机操作逐字未动；
  默认 0111 画面/哈希/帧数不变（见 §6）。无 `debug-tools` 构建该臂为空（M 无效）。
- 不改变原版指令 M 的未实现状态：这是 **debug-tools 的预览装载键**（仅等待态 + 0x0111 + 尚未启用路线），不是原版 `sub_44FF40` 指令迁移。

### 2.3 `--cam-script m2key`（仅 debug-tools，仅 0x0111）

- `debug/slg.rs` 的 parse/run 的 cam-script 列表加入 `m2key`（大小写/首尾空白归一，如 `M2Key`/`  M2KEY  `）；
  错误文案列出 `m2key`。`--debug slg` 帮助（`SUBCOMMANDS` 表驱动，`--help` 调试节直接打印）的参数摘要加入 `m2heavy`/`m2key`，
  并各加一行说明（m2key 行含 `SlgKey(0x4D)` / `M 键` / `frame 3 不直接 setup`）。
- frame 3（`cam_script != "none"` 的既有分支）：`"m2key" =>` 若 `payload==0x0111` 则 `evs.push(InputEvent::SlgKey(0x4D))`，
  由 `for ev in evs { scene.handle(ev) }` 送入真实 `SlgScene::handle` → 新 M 臂装载；**沙箱不直接调用 `debug_m2heavy_setup`**。
  其它 payload：打印「cam-script m2key 仅支持 payload=0x0111…不注入 M 键」，后续按默认局流程。
- frame 4 及以后：既有 auto confirm（`AUTO_INPUT_FRAME=4`）/截图/日志/SUMMARY/收尾全复用；不新增规则。
- 所有 `cam_script == "m2heavy"` 的判定逐一处理：
  - `extra_pump`：`"m2heavy" | "m2key"`（复用 13 个 `M2HeavyShot` 队列/文件名/日志）；
  - frame 3 装载分支：`m2key` 新臂；`m2heavy` 旧臂保持直接 setup + view 不变；
  - `m2heavy_due` 截图触发：`if cam_script == "m2heavy" || cam_script == "m2key"`；
  - parse/run 列表与帮助：见上。
  渲染/物理侧不按 cam_script 名字判定，而按 `scene.m2heavy_demo_enabled()`（由 `debug_m2heavy_setup` 设置 `heavy=true`）：
  M 键装载后同样为 true，因此 heavy 横幅/近景/WE202 真实弹体 `oe403A`（`ensure_real3d` 的 heavy 追加模型路径）等全部照常生效。
- 截图命名：`m2key` **复用 m2heavy 的 13 张命名** `slg_<payload>_m2heavy_XX_…png` + 既有 5 张 = 18；日志标签也复用 `m2heavy`。
  这样同目录/异目录可直接逐文件 SHA256 对比（本次 `m2key` 与 `m2heavy` 18/18 完全相同）。沙箱日志另有 `cam_script=m2key` 与
  `frame=3 …（1 个事件）` 及真实 M 装载提示可区分入口。

## 3. 改动文件 / 关键 diff（7 个源码文件 + 本文档，均未提交）

`git diff --stat`（不含新文档）：7 files changed, 634 insertions(+), 67 deletions(-)。

1. **`apps/desktop/src/cli.rs`**（+195/-47）：
   - `Action::SlgPreview` 变体与解析：`--slg-preview` 顶层玩家动作；与 `--adv`/`--debug` 冲突即 `Err`（在 `debug_action` 之前判，`--help` 优先）；与通用显示/编码开关共存。
   - `print_help` 主体抽成纯函数 `help_text() -> String`（`print_help` 输出顺序/文案保持，多 `--slg-preview` 两行；无 feature 多一行说明），便于单测 `--help` 文案。
   - 新增 3 个单测：`slg_preview_parses_as_top_level_game_action`、`slg_preview_conflicts_are_clear_errors`、`help_text_describes_slg_preview`。
2. **`apps/desktop/src/main.rs`**（+24）：
   - 模块文档分派表加 `--slg-preview`；`match cli.action` 新增 `Action::SlgPreview => run_slg_preview()`；
     `run_slg_preview()` 在 `#[cfg(feature="debug-tools")]` 下调用 `modes::debug::slg::run_preview()`，无 feature 打印「此构建不含预览…」并 `ExitCode::FAILURE`。
3. **`apps/desktop/src/modes/slg/scene.rs`**（+32）：
   - `handle_slg_key`：`match vk & 0x7FFF` 新增 `0x4D => { #[cfg(feature="debug-tools")] self.debug_preview_load_on_m(); }`（无 feature 空臂）。
   - 新增 `#[cfg(feature="debug-tools")] fn debug_preview_load_on_m(&mut self)`：条件检查 → `debug_m2heavy_setup()` + `debug_m2approach_view()` →
     `m2heavy_demo_enabled()` 时打印并 `push_log` 装载提示；不改 `awaiting_order`。
   - `handle`/`handle_slg_key` 文档注释补齐 M 键语义（非原版指令 M）。
4. **`apps/desktop/src/modes/debug/slg.rs`**（+186/-18）：
   - parse/run cam-script 列表加 `m2key`（错误文案同列）；frame 3 新增 `"m2key"` 臂（仅 0x0111 推 `InputEvent::SlgKey(0x4D)`，不直接 setup）；
     `extra_pump` 与 `m2heavy_due` 判定加入 `m2key`；`m2heavy` 旧臂/旧路径不变。
   - 新增预览常量/纯函数/入口：`PREVIEW_PAYLOAD=0x0111`、`PREVIEW_MAX_FRAMES=200_000`、`PREVIEW_CAMERA="cam1"`、`PREVIEW_CAM_SCRIPT="m2key"`；
     `preview_run_params(smoke)`（false → `AutoInput::None`/`Expected::Any`；true → `Confirm`/`GameOver`）；`pub(crate) fn run_preview() -> ExitCode`。
   - `sandbox_run` 新增 `preview: bool` 参数（`run()` 传 false，`run_preview()` 传 true；`--debug slg` 行为不变）：
     启动日志 `预览启动（--slg-preview）`、窗口标题按 preview 切换、显式 `.exit_on_escape(true)`、
     末尾 preview 且 `outcome.is_none() && failed.is_none()` → 打印「预览结束…」并返回 SUCCESS。
   - 把 `Sandbox::auto_event` 的 AutoInput→InputEvent 映射抽成纯函数 `auto_input_event`（行为不变，便于单测 `None → None`）。
   - 新增 2 个纯单测：`m2key_cam_script_parses_and_keeps_old_scripts`、`preview_run_params_wait_for_real_player_and_use_m2key`。
5. **`apps/desktop/src/modes/debug/mod.rs`**（+4/-2）：`mod slg;` → `pub(crate) mod slg;`；slg 子命令 args 摘要加 `m2heavy|m2key`；
   帮助新增 `--cam-script m2heavy` / `--cam-script m2key` 两行说明。
6. **`apps/desktop/src/modes/debug/tests.rs`**（+27）：`slg_help_lists_m2key_and_m2heavy`（帮助表须列 m2key/m2heavy 且 m2key 行说明 SlgKey(0x4D)/M 键）。
7. **`apps/desktop/src/modes/slg/tests/mod.rs`**（+166，全部 `#[cfg(feature="debug-tools")]`、真数据缺失即跳过）：
   `default_0111_without_m_stays_default_waiting_confirm_path`、`m_key_loads_real_battle_preview_once_waits_for_confirm_and_runs_m2heavy`、
   `m_key_does_not_trigger_for_other_payloads_or_after_battle_started`、`m_key_preview_accepts_normal_left_click_to_start`。
8. 新文档：`docs/239-SLG-玩家可用入口-slg-preview-与M键真实战斗预览装载-m2key.md`（本文件）。

**未改**：`crates/rt-gfx/**`、`reverse/**`、verify 脚本、旧路线截图/旧日志、`behavior_evidence.rs` 台账、默认局非 M 路径、任何规则/数值/时序/相机公式。

## 4. 真机验证（最终 release exe：12:38:37 / 10,488,832 B / SHA256 21A9F343…）

环境：Windows；`GA_SAVE_DIR=D:\ga`；每个用例设独立 `GA_SHOT_DIR`。日志/截图目录：`_tmp\slg_preview\`（均不入库）。

### 4.1 `--cam-script m2key`（M 键真实路径自证）

命令：
```
target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2key --max-frames 12000
```
`GA_SHOT_DIR=_tmp\slg_preview\m2key`，日志 `_tmp\slg_preview\m2key.log`。结果：**exit=0**。

关键日志（行号来自该日志）：
```
L2:    [slg-sandbox] 启动：payload=0x0111 auto=confirm expect=gameover max_frames=12000 camera=cam1 cam_script=m2key shots=…\m2key
L36:   [slg-sandbox] frame=3 相机输入脚本 m2key（1 个事件）
L43:   [SLG] 真实战斗预览已装载（WE200+WE202，debug 注入任务/非原版默认局）；按 Enter 或鼠标左键开始；M 只装载一次
L45:   [slg-sandbox] frame=4 自动注入 Confirm
L2141: [slg-sandbox] frame=3308 SlgScene outcome=GameOver code=Some(7)
L2147: [slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18（payload=0x0111 auto=confirm expect=gameover）
```
规则结果（`[SLG-MOVE/WE200/WE202/KILLFX-SUMMARY]` 与 `m2heavy` 的 4 行逐字相同）：
- WE200：would_fire=86、shots_spawned=86、hits=82、HP 实扣 25800、公式 25830（82×315）、ammo_fuel=430、expired targetDead=4、弹体 active=0。
- WE202：would_fire=1、spawned=1、hits=1、HP 实扣 4200、公式 4200、ammo_fuel=1、expired=0。
- MU201 HP：30000 →（WE200 累计 25 命中后 22125）→ WE202 命中 f=1858 → 17925 → … → 0（WE200 末发 f=3089）→ **killer=WE200**。
- MU101 fuel=9149；`bridge_calls=0 bridge_fired=false beam_shots=0`；`state1_entries=2 state2_entries=1 reengage_count=1`；
  `ticks=3270`、`finish_done=true`、收尾夹具 f=3270、GameOver f=3308；WE202 真实弹体（oe403A）与 06 跟拍自然生效。
- 日志差异（与 `m2heavy.log` 同机对比）：过滤墙钟相关的 `[SLG-WE200-SFX]/[SLG-WE202-SFX]/[SLG-SFX]` 池调度行、
  归一化截图目录后，**仅差 2 行**：`frame=3` 事件数（m2key 1 个 vs m2heavy 0 个）与 M 装载提示（m2key 独有）；
  其余 **1762 行逐行相同**（规则/事件/时点/SUMMARY/收尾全同）。原始日志行数 m2key=2147、m2heavy=2135（SFX 实时池日志因墙钟/45ms 去重自然不同：383 vs 372 行）。

### 4.2 旧 `--cam-script m2heavy`（直接 setup 的旧路径不变）

```
target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect gameover --cam-script m2heavy --max-frames 12000
```
`GA_SHOT_DIR=_tmp\slg_preview\m2heavy`，日志 `_tmp\slg_preview\m2heavy.log`：
`L42 frame=3 相机输入脚本 m2heavy（0 个事件）`（无 M 提示）→ `L44 frame=4 自动注入 Confirm` →
`L2129 frame=3308 SlgScene outcome=GameOver code=Some(7)` →
**`L2135 PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18`**。与改动前基线（旧 exe）18/18 图同 SHA256；
与 `m2key` 18/18 图同 SHA256。

### 4.3 `--slg-preview` + `GA_PREVIEW_AUTO_CONFIRM=1`（自动化 smoke，完整跑到 PASS）

命令：
```
set GA_PREVIEW_AUTO_CONFIRM=1
set GA_SHOT_DIR=D:\ga_remake\_tmp\slg_preview\slgpreview
target\release\desktop.exe --slg-preview
```
日志 `_tmp\slg_preview\slgpreview_smoke.log`，wall=29.69s，**exit=0**：
```
L2:  [slg-preview] --slg-preview：真实战斗预览（640x480 真窗口；MU101 对 MU201；debug 注入任务/非原版默认局）
L3:  [slg-preview] 按 Enter 或鼠标左键开始；Esc 或关窗退出（Esc 直接退出，不会开打）
L4:  [slg-preview] GA_PREVIEW_AUTO_CONFIRM=1（仅自动化 smoke）：auto=confirm expect=gameover（frame 4 注入一次 Confirm）
L5:  [slg-sandbox] 预览启动（--slg-preview）：payload=0x0111 auto=confirm expect=gameover max_frames=200000 camera=cam1 cam_script=m2key shots=…\slgpreview
L39: [slg-sandbox] frame=3 相机输入脚本 m2key（1 个事件）
L46: [SLG] 真实战斗预览已装载（WE200+WE202，debug 注入任务/非原版默认局）；按 Enter 或鼠标左键开始；M 只装载一次
L48: [slg-sandbox] frame=4 自动注入 Confirm
L2154 [slg-sandbox] PASS outcome=Some(GameOver) phase=Done frames=3309 shots=18（payload=0x0111 auto=confirm expect=gameover）
```
`_tmp\slg_preview\slgpreview\` 18 张 PNG 与 m2heavy 基线 **18/18 同 SHA256**；规则计数同上。

### 4.4 `--slg-preview` 不带环境变量：真实 640×480 窗口等待 + 真实窗口 Enter 开打

命令（无 `GA_PREVIEW_AUTO_CONFIRM`）：`target\release\desktop.exe --slg-preview`（`GA_SHOT_DIR=…\slgpreview_manual`，日志 `slgpreview_manual.log`）。

实测：
1. 启动后 4 秒检查：进程存活、Responding=true；`MainWindowTitle = GA - SLG 真实战斗预览（Enter/左键开始；Esc/关窗退出）`
   （`MainWindowHandle=8258702`）；日志 `auto=none`、`frame=3 …（1 个事件）`、M 装载提示已打印；
   **`自动注入 Confirm` 0 次、无 `PASS outcome`**，仍在等待（`等待指令（未开打）… frame=0 … busy=true`）。
2. cua 路线受限：本子代理调用 `cua.getApp` 报 `APP_APPROVAL_UNAVAILABLE`（delegated task 无桌面 app 授权），未使用/绕过 cua。
   按主代理允许的「简单窗口输入自动化」，用 Win32 `PostMessage` 向该窗口（真实 winit WndProc / 窗口事件循环）发送
   `WM_KEYDOWN` + `WM_KEYUP`（`VK_RETURN=0x0D`，scan code 0x1C）：rt-gfx 的 Enter→`InputEvent::Confirm`（Released 边沿）生效。
3. 结果：日志出现 `[SLG] [SLG-DEMO] m2gunfight：收到确认（auto confirm）→ debug 注入的 489E50 任务启动…`（既有 issue_all_attack 文案）→
   正常开打 → `PASS outcome=Some(GameOver) phase=Done frames=22226 shots=17（payload=0x0111 auto=none expect=any）`，
   **exit=0，wall=187.03s**（含等待玩家输入的墙钟时间；从 Enter 到结束约 53s 实时战斗）。
   规则计数与 m2heavy 同（WE200 86/86/82、25800/25830；WE202 1/1、4200；fuel 9149；killer=WE200；GameOver code=7）。
4. 与自动 smoke 的实际差异（如实记录，**仅在这条手动等待路径**）：
   - `frames=22226`：`Sandbox::frame` 是渲染帧计数，包含玩家等待期间的帧（`auto=none` 时 `frame` 照常递增，`SlgScene::tick` 等待态冻结）；
   - `shots=17`（缺 `slg_0111_02_after_command.png`）：既有 5 张中的 `02_after_command` 条件是 `frame==10 && auto_fired`，
     `auto=none` 时 `auto_fired` 恒 false → 永不触发；`03_mid` 因 `frame>=200` 在开打当刻就截（不是中段）、`04_verdict/05_finished` 与 m2heavy 图不同；
     13 张 heavy 事件驱动图除 `01_start`（等待期间 HUD 淡入已完成，画面自然不同）/`13_finished`（排队时点随等待改变）外与自动路径同哈希。
     这是 `GA_SHOT_DIR` 调试截图的固定帧门槛只面向自动路径的既有设计所致，不影响规则/玩家画面/退出码；自动化 smoke（§4.3）已给出 18/18 同哈希。
5. 左键路径：`M → InputEvent::Click {x:320,y:240}` 已由场景单测 `m_key_preview_accepts_normal_left_click_to_start` 覆盖（开打、heavy 保持、任务推进）；
   真实窗口的左键合成需要真实光标/焦点（本环境无 cua app 授权，PostMessage 的 `WM_LBUTTONDOWN` 未被 winit 当作用户鼠标输入，未开打），
   故**物理鼠标左键端到端未实测**（历史/现有窗口鼠标映射与 `SlgScene::Click` 未改动）。

### 4.5 `--slg-preview` 真实窗口 Esc：正常退出且不误开打

再次不带环境变量启动 → 4 秒后确认 `auto=none`、`自动注入 Confirm`/`收到确认`/`PASS` 均 0 次；向窗口 PostMessage
`VK_ESCAPE=0x1B` 的 `WM_KEYDOWN/UP` → 进程立即结束（desktop 进程数 0），日志：
```
L5:  [slg-sandbox] 预览启动（--slg-preview）：payload=0x0111 auto=none expect=any max_frames=200000 camera=cam1 cam_script=m2key …
L39: [slg-sandbox] frame=3 相机输入脚本 m2key（1 个事件）
L46: [SLG] 真实战斗预览已装载（WE200+WE202，debug 注入任务/非原版默认局）；按 Enter 或鼠标左键开始；M 只装载一次
L51: [slg-sandbox] 预览结束（玩家 Esc/关窗；未形成 outcome，属正常退出）：frames=1568 shots=1
```
**exit=0，wall=14.23s**；日志无 `收到确认`/`全军攻击`/`GameOver`/`PASS`，任务未推进（MOVE-SUMMARY ticks=0），
即 Esc 由 rt-gfx 的 `exit_on_escape(true)` 走 Quit，**没有**向 SlgScene 发送 Cancel 误开打。
（另一次左键合成实验窗口同样用 Esc 干净退出：`frames=4473 shots=1`、exit=0。）

## 5. 图哈希

### 5.1 m2key / m2heavy / slg-preview smoke 三者 18/18 同 SHA256（均 640×480、每张 1,229,438 B）

目录：`_tmp\slg_preview\m2key\`、`_tmp\slg_preview\m2heavy\`、`_tmp\slg_preview\slgpreview\`（以及改动前基线 `_tmp\slg_preview\baseline\m2heavy\`）。

| 文件 | SHA256（18 张全部） |
|---|---|
| `slg_0111_01_waiting.png` | `E66A19EBB786A1DA54AD18CF94FED50B453199A23D38CC471277E1E6B38F6CB4` |
| `slg_0111_02_after_command.png` | `42DF42E9564FAD1CBC49E1BD1C45FFCDC9D3F2CFAB6B5CC36347166F8A1FF61E` |
| `slg_0111_03_mid.png` | `46BD00F11F5359057D782709D2C727FF06D2099685BC9290D3AD3E4B9A772C52` |
| `slg_0111_04_verdict.png` | `C4FFACF1F2D5739935783CC87CABAB2A237EE1BEA76A29E41C0DFACE5C1EBB54` |
| `slg_0111_05_finished.png` | `02506AE94649DD0FA4719CE42E18EF41F0008A7855E7B62C8E152C6C919D2B81` |
| `slg_0111_m2heavy_01_start.png` | `1A8558399446C1797E70E250DB10C75409E13276930679345A4F33FAFEB20191` |
| `slg_0111_m2heavy_02_approach_mid.png` | `C3948A2FB5C63D43932D9F45D529AFFACBDC43FAB4CDA7C3D93CEA434ABEF9F6` |
| `slg_0111_m2heavy_03_state1.png` | `B6467CB2312FCE454007C04445F52DA484C9AF38DA3E40CEDEA1D6781DE0ED3D` |
| `slg_0111_m2heavy_04_state2.png` | `83C06E43618B46FF949555D6DCBB88E4933615DA40D0C9C8B5276672E903F858` |
| `slg_0111_m2heavy_05_first_we202_launch_muzzle.png` | `5C53E3DBBAF9C0DE14BFDF716631DE9C00331F5635BB8535258696CFDA23A785` |
| `slg_0111_m2heavy_06_we202_missile_flight.png` | `A9D00106DE130BFB3356071A2DFC8F86D229902B7F0FB1C4522E100EBD0A8DE5` |
| `slg_0111_m2heavy_07_we202_hit_explosion.png` | `73EE677489A963B10867C1C48480A2DE28098E63B5DA0BC0DF2998AA0709A316` |
| `slg_0111_m2heavy_08_turn_state0_reengage.png` | `F8A8616D61B7BBA792D439F8DC9426740D4EC1BC23CA6068AA306C476DC8424E` |
| `slg_0111_m2heavy_09_reengage_state1.png` | `8CB5EA672FA90EA4F4145AB8A081976180DE91717A31F60CE56E6535F8C00D1A` |
| `slg_0111_m2heavy_10_reengage_we200_fire.png` | `A53B49450D6729CA31F91ED6537A4A06211F0DB7C8C231EA6EAF078F4E5A7F4F` |
| `slg_0111_m2heavy_11_target_killed.png` | `E63D7B19D014376F668B713F28CD795A5A85439FFD5877386C7D460DAFBEE697` |
| `slg_0111_m2heavy_12_kill_explosion_mid.png` | `67059759FFAEB5E97429510B191DA537DBC075057F08B65CE8316DE154E8E858` |
| `slg_0111_m2heavy_13_finished.png` | `5049DB2DA787B8BE60476BFF47DC041D62E8B6FB471A1483D89AF7246F31FFE0` |

> 它们与 docs/238 §5 留档的 18 张（含 `06 A9D00106…`、`03 B6467CB2…`、`05 5C53E3DB…`）一致；本次改动前基线（旧 exe）先复跑得到同一组。

### 5.2 旧路线回归（同一最终 exe vs 改动前基线）

| 用例 / 命令（`--debug slg --payload 0x0111 --auto confirm …`） | 结果（日志） | 对比改动前基线 |
|---|---|---|
| 旧 m2heavy：`--expect gameover --cam-script m2heavy --max-frames 12000` | exit=0 PASS GameOver **frames=3309 shots=18**（`_tmp\slg_preview\m2heavy.log`） | **18/18 同 SHA256** |
| 默认 0111：`--expect advance --max-frames 1200`（无 cam-script） | exit=0 PASS Advance **frames=857 shots=5**（`regress_default0111.log`） | **5/5 同 SHA256** |
| 旧 m2approach：`--expect gameover --cam-script m2approach --max-frames 3500` | exit=0 PASS GameOver **frames=2479 shots=15**（`regress_m2approach.log`） | **15/15 同 SHA256** |
| 旧 m2gunfight：`--expect gameover --cam-script m2gunfight --max-frames 10000` | exit=0 PASS GameOver **frames=3410 shots=20**（`regress_m2gunfight.log`） | **20/20 同 SHA256** |

基线来自改动前同一机器上的 release exe（04:16:02、10,491,392 B、SHA256 `6E7C9B4A2D4D101B…`）：
`_tmp\slg_preview\baseline\{m2heavy,default0111,m2approach,m2gunfight}`（各 PASS 帧数/张数与上表一致）。

## 6. 测试

- **全量**：`cargo test --offline -p desktop --bin desktop` → **1764 passed; 0 failed; 10 ignored**（75.63s；日志 `_tmp\slg_preview\fulltests.log`）。
  基线 1754/10（docs/238）→ 本次 +10 个新测。
- 新增单测（10）：
  - `cli::tests::{slg_preview_parses_as_top_level_game_action, slg_preview_conflicts_are_clear_errors, help_text_describes_slg_preview}`：
    解析为 `Action::SlgPreview`、与 `--fullscreen/--logical-size/--encoding` 共存、与 `--adv`/`--debug`（含 debug 子命令）冲突明确报错、`--help` 文案含预览说明与非完整默认局声明、不改变 `--adv`/默认动作。
  - `modes::debug::slg::tests::{m2key_cam_script_parses_and_keeps_old_scripts, preview_run_params_wait_for_real_player_and_use_m2key}`：
    `m2key`（含 `M2Key`/空白）解析、错误文案列 m2key、旧脚本保留、13 张 m2heavy 命名复用、`preview` 默认 `auto=None/expect=Any/max_frames=200000/cam1/m2key` 且 `auto_input_event(None)==None`、smoke 才映射 Confirm/GameOver。
  - `modes::debug::tests::slg_help_lists_m2key_and_m2heavy`：调试帮助表列 m2key/m2heavy 且 m2key 说明含 `SlgKey(0x4D)`/`M 键`。
  - `modes::slg::tests::{default_0111_without_m_stays_default_waiting_confirm_path, m_key_loads_real_battle_preview_once_waits_for_confirm_and_runs_m2heavy, m_key_does_not_trigger_for_other_payloads_or_after_battle_started, m_key_preview_accepts_normal_left_click_to_start}`：
    未按 M：等待冻结 60 帧、C 键/Confirm 不装载、Confirm 走默认 Advance、无 m2heavy 日志；M：仍 awaiting、heavy+gunfight+WE200+WE202 启用、提示/setup 各 1 条、重复 M（含 0x804D）不重复、60 帧不自动开打、Confirm 后跑完 3305 tick → GameOver 且计数同 m2heavy
    （测试打印 `[m-key-m2heavy-test] frames=3305 outcome=Some(GameOver) hp=0 fuel=9149 we200(would=86,fired=86,hits=82,dmg=25800,formula=25830) we202(would=1,fired=1,hits=1,dmg=4200,formula=4200) killer=Some("WE200")`）；
    非 0x0111 的 M 无效；已 Confirm 后 M 不改任何单位；Cancel 仍是既有不下令开打语义；M 后左键 Click 正常开打并推进任务。
- **`--no-default-features`**：
  - `cargo check -p desktop --no-default-features --offline` → OK（0 error；exit=0）。
  - 在独立 `--target-dir _tmp\slg_preview\nofeature_target` 真构建 debug exe 并运行：
    `desktop.exe --slg-preview` → **exit=1**，输出
    `此构建不含预览（--slg-preview 需要 debug-tools feature；当前是不含调试功能的发布构建）。` + `看可用开关：desktop --help`；
    `--help` 仍列出 `--slg-preview` 但标注 `（此构建不含预览：需要 debug-tools feature）`。
  - 默认 release 未受影响（未用 no-feature 覆盖 `target\release\desktop.exe`）。
- **CLI 真机核对**（最终 exe）：`--help` exit=0，含预览两行与 m2key/m2heavy 帮助；`--slg-preview --adv`、`--adv --slg-preview`、
  `--slg-preview --debug slg …`、`--debug slg --cam-script m2key --slg-preview` 均 exit=1 并打印对应冲突用法；
  `--slg-preview --ui` 仍按旧开关报错。

## 7. 最终产物索引

- 源码 7 文件（§3；工作树未提交）；新文档 `docs/239-…-m2key.md`（本文件）。
- 最终 exe：`target\release\desktop.exe`，mtime **2026-12-22 12:38:37**，size **10,488,832 B**，
  SHA256 **`21A9F343F94939B8148A4844B68142AFED9771C9119F26941DA94251B150651A`**。
- 真机日志：`_tmp\slg_preview\m2key.log`（M 键路径）、`m2heavy.log`、`slgpreview_smoke.log`（GA_PREVIEW_AUTO_CONFIRM=1）、
  `slgpreview_manual.log`（无 env 等待 + 真实窗口 Enter）、`slgpreview_esc.log`（无 env 等待 + 真实窗口 Esc）、
  `slgpreview_click.log`（左键 PostMessage 尝试，未开打；Esc 退出）、`regress_default0111.log`、`regress_m2approach.log`、`regress_m2gunfight.log`、
  `fulltests.log`、`nofeature_preview.log`、`help.txt`。
- 截图：`_tmp\slg_preview\m2key\`（18）、`m2heavy\`（18）、`slgpreview\`（18）、`regress_{default0111,m2approach,m2gunfight}\`（5/15/20）、
  `slgpreview_manual\`（17，手动等待路径实际）、`baseline\…`（改动前基线）。
- 无 commit / 无 push。

## 8. 限制 / 诚实边界

1. **是预览入口，不是完整原版默认局**：`--slg-preview` 进入真实战斗引擎（真实 3D/船体移动 489E50 回转状态机、WE200 槽0、WE202 槽3、
   真实弹体 oe403A、真实 CEffect/SE、真实 HUD），但**任务/规则夹具是 debug 注入**：m2heavy 的真实移动子集（省略 47CBA0 避碰 / 433440 路径规划 /
   完整 478690 自动索敌 / CShot 几何；包围球近似命中；WE200 发散用确定性替代 RNG；WE202 命中后不移动目标/省略 wobble；收尾用 debug 夹具让 MU103 HP→0
   触发既有 judge code=7→GameOver）。它**不是**原版 M2 默认流程/完整 1:1，也不改正常默认局。
2. **仅默认 release（含 `debug-tools`）提供预览与 M 键装载**：`apps/desktop/Cargo.toml` 的 `default=["debug-tools"]` 当前默认开启，所以
   `target\release\desktop.exe --slg-preview` 可用；显式 `--no-default-features` 构建会打印「此构建不含预览」并 exit 1，M 键在该构建无效。
   这依赖默认 feature 的选择（docs/238 注的「release 默认带 debug-tools」现状），若将来发布配置关掉 debug-tools，则需要另立正式入口（本次未做）。
3. **`m2key` 复用 m2heavy 的 13 张文件名/日志标签**（`slg_0111_m2heavy_*`、`[SLG-…-SUMMARY] m2heavy`、`[SLG-WE202] …仅 debug m2heavy`）：
   规则/渲染/截图与 m2heavy 一致是目的；入口差异只能从 `cam_script=m2key`、frame 3 事件数与 M 装载提示行看出。两脚本输出到同一 `GA_SHOT_DIR` 会互相覆盖同名文件。
4. **手动等待路径的 `frames`/截图**：`auto=none` 时 `Sandbox::frame` 含等待帧（实测 `frames=22226`）；既有 5 张固定帧门槛只服务自动路径
   （缺 `02_after_command`，`03_mid` 在开打当刻截），等待期间 HUD 淡入也会自然改变 `01_start` 等图。因此手动路径 `shots=17` 且部分哈希不同，
   **不是** m2key/m2heavy/smoke 的规则差异（自动化三路 18/18 同哈希）；没有放宽任何断言，smoke 仍要求 exact `frames=3309 shots=18` / 18 同哈希（对照基线）。
5. **真实鼠标左键端到端未实测**：cua `getApp` 在本子代理报 `APP_APPROVAL_UNAVAILABLE`；PostMessage 的 `WM_LBUTTONDOWN` 未被 winit 采纳（真实光标/焦点未建立），
   该路径由 `m_key_preview_accepts_normal_left_click_to_start` 单测（M→Click→开打）与既有未改动的 rt-gfx 鼠标映射/`SlgScene::Click` 覆盖。
   Enter 与 Esc 已对真实 release 窗口验证；关窗路径复用同一 `event_loop.exit()`/preview 退出分支（未单独用物理关闭按钮实测）。
6. **Esc 的语义是「预览直接退出」**：窗口层 `exit_on_escape(true)` 使真实 Esc→Quit（不是 SlgScene 的 Cancel「不下令开打」）。调试沙箱
   `--debug slg --auto esc` 仍直接注入 Cancel（既有 GameOver 占位测试路径不变）。已开打后按 Esc 同样直接退出（未单独实测，沿用同一窗口层路径）。
7. **台账未改**：按指示未动 `apps/desktop/tests/behavior_evidence.rs`/verify 脚本/旧截图。该 integration test 以 `git show HEAD:` 读已提交代码
   （`LEDGER_BASELINE_COMMIT=ac28c5b`），本次未提交的 7 文件行号漂移（scene.rs/cli.rs/debug mod/slg 等）需主代理提交时 remap；
   其中 KeyM 的台账条目（`crates/rt-gfx/src/input.rs:571` 的 `what/Unverified reason` 写「仅送入 handle_slg_key 后忽略」）在默认 release 开启 debug-tools 后
   已有等待态 0x0111 的预览装载行为，建议主代理同步更新该条措辞/证据等级（本次未改 rt-gfx 映射本身）。
8. **日志里的既有文案**：M 装载后 Confirm 进入 `issue_all_attack` 的 heavy 分支会打印既有的
   `[SLG-DEMO] m2gunfight：收到确认（auto confirm）→…`（即使手动 Enter/Click）；这是复用既有 heavy 分支文案（未为预览另造一套规则分支），
   不应据此误判为「自动 Confirm」——沙箱日志里 `自动注入 Confirm` 仅出现在自动路径（手动等待实测 0 次）。
