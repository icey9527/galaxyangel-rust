# 178 · SLG 自主真机沙箱命令 `--debug slg` 与 GPU 截图验收（2026-12-20）

> 用户 2026-12-20 要求：「不要让我测」——代理自己启动真机窗口、自己注入输入、自己回读截图、自己看结果；并停止继续堆 2D 占位，朝真实 3D 推进。
> 本文件记录 **自测命令工具** 的实现、用法、本次真机自测证据（三路：mp01_1_1 胜 / mp01_2_1 胜→结算 / mp01_1_1 Esc→GameOver 占位），以及截图中看到的问题。
> 关联：`docs/177`（M1 范围与占位口径）、`docs/171`（SLG 调研，M2/M3 计划）、`docs/174`/`docs/175`（取证与契约）；技能 `iks-re-porting` §2（必须 release + `GA_SHOT_DIR` 真开窗 GPU 回读 PNG 目视）。

## 0. TL;DR

- 新增调试子命令 **`--debug slg`**（`debug-tools` feature，默认构建带；正式 `--no-default-features` 发布不含）：开**真 640×480 GPU 窗口**直接起 `SlgScene`（`#26=ON` 时自动接 `SlgResultScene`），按固定 `1/60s` 模拟帧推进，在指定帧**自动注入** `Confirm`/`Click`/`Cancel`，设了 `GA_SHOT_DIR` 就自动 `renderer.request_capture()` → 下一帧 `take_capture()` → `save_captured_frame` 写 PNG；跑完按 `--expect` 打印 PASS/FAIL 并返回退出码（0/1）。
- 本次用 release（手动 `cargo build --release -p desktop`，exe 2026-12-20 00:55:36）实跑三路全部 **PASS**：
  | 命令 | 结果 | 证据 |
  |---|---|---|
  | `--payload 0x0111 --auto confirm --expect advance` | PASS `Advance`，code=1 @t=9.51s frame=578，outcome frame=616，frames=617，shots=5 | `_tmp/slg_sandbox_0111_run1.log`，`_tmp/slg_shots_0111/` |
  | `--payload 0x0121 --auto confirm --expect result` | PASS `Result`，code=1 @t=3.01s frame=188，outcome frame=226；结算 fade_in 后静止帧、ESC 淡出、is_done 全部走到；frames=361，shots=6 | `_tmp/slg_sandbox_0121_run1.log`，`_tmp/slg_shots_0121/` |
  | `--payload 0x0111 --auto esc --expect gameover` | PASS `GameOver`，code=7 @t=2.51s frame=158，outcome frame=196，frames=197，shots=4 | `_tmp/slg_sandbox_0111_esc_run1.log`，`_tmp/slg_shots_0111_esc/` |
- **首次真机 GPU 看到 `slg_result`**：真 `ppscr00.rat` 底图（ppbase/ppwin0/ppbtn/ppeff）+ 真 `Result.tbl` 7 行×6 列数字 + TOTAL 全部出图（截图见 §4）。
- 本工具只驱动现有 `SlgScene`/`SlgResultScene`，**不改规则/占位口径**；3D 真实画面接入后，同一个沙箱就是逐帧截图对照入口（不需要用户再手测）。

## 1. 用法

```powershell
# 0111：进等待态 → 自动 Confirm（全攻击）→ 约 9.5s 全歼 → Advance；GA_SHOT_DIR 自动截图
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\slg_shots_0111'
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto confirm --expect advance

# 0121：胜 → 自动进 slg_result → 静止帧截图 → 自动 ESC 淡出 → Result
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\slg_shots_0121'
.\target\release\desktop.exe --debug slg --payload 0x0121 --auto confirm --expect result

# 0111 失败占位：等待态自动 Esc（不下令开打）→ 约 2.5s 全灭 → GameOver
$env:GA_SHOT_DIR='D:\ga_remake\_tmp\slg_shots_0111_esc'
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto esc --expect gameover

# 不自动注入：真实键鼠交给场景（手动沙箱），关窗/结束退出
.\target\release\desktop.exe --debug slg --payload 0x0111 --auto none --expect any

# 帮助
.\target\release\desktop.exe --debug     # 列表里 slg 一项
.\target\release\desktop.exe --help       # 调试节
```

| 参数 | 语义 |
|---|---|
| `--payload HEX` | `0x0111`（默认）→ `mp01_1_1`；`0x0121` → `mp01_2_1`；其它走 `SlgScene::start` 的 Err → FAIL（不伪造）。接受 `0x0111` / `0111` / `111`。 |
| `--auto MODE` | `confirm`（默认，注入 `InputEvent::Confirm`）/ `click`（`InputEvent::Click{x:320,y:240}`）/ `esc`（`InputEvent::Cancel`）/ `none`（不注入、`on_input` 把真实事件转给场景）。自动输入在进 SLG 后的**第 4 个渲染帧**（`AUTO_INPUT_FRAME`）注入；对 `#26=ON` 的结算画面在 `res_frame==86` 再自动注入一次 `Cancel`。 |
| `--expect OUTCOME` | `advance`/`result`/`gameover`/`any`；不符合或超时/失败 → 退出码 1。默认：confirm/click+0x0111→advance，confirm/click+0x0121→result，esc→gameover，none→any。 |
| `--max-frames N` | 渲染帧上限（默认 3600 = 60s 模拟时间）；超限 FAIL。 |
| `GA_SHOT_DIR` | 设了就截图（走 `debug_hooks::shot_dir()`，与 adv/title 同一套 `save_captured_frame`）；未设只跑行为+退出码。 |

## 2. 实现（`apps/desktop/src/modes/debug/slg.rs`，约 700 行；`mod.rs` 注册 `slg` 子命令）

- 入口：`DebugCmd::SlgSandbox { payload, auto, expect, max_frames }`（`debug/mod.rs` 的 `SUBCOMMANDS` 表 + 变体 + parse + run；帮助由表生成，不手写第二份）。
- 真实窗口：`rt_gfx::App::new("GA - SLG sandbox", (640,480))` → `on_ready` 里 `Assets::open_default()` + `SlgScene::start(&assets,payload)`（打印 `summary()`）；`on_frame` 里每帧固定 `tick(1/60.0)`，自绘 `slg.sprites(renderer)`；`on_input` 只在 `--auto none` 时把真实输入交给当前场景。
- 状态机（`Sandbox::frame`）：`Phase::Slg → (outcome=Result) → Phase::Result → Phase::Done`；每帧顺序：`flush_shot`（取回上一帧读回的 PNG）→ 自动输入/截图请求 → `tick` → `take_outcome`/路由 → `sprites` → 返回 `(sprites, can_exit)`；`can_exit = phase==Done && pending_shot.is_none()`，这样才能把最后一张截图刷完再关窗。
- 截图请求时机（`GA_SHOT_DIR` 设了才生效；文件名见下）：
  - `slg_<payload>_01_waiting.png`：frame 2（等待态，未注入输入）；
  - `slg_<payload>_02_after_command.png`：frame 10（自动输入后；`auto none` 不会请求）；
  - `slg_<payload>_03_mid.png`：frame≥200 且未判定、已开打（非等待态）；
  - `slg_<payload>_04_verdict.png`：`last_code().is_some()` 的第一帧；
  - `slg_<payload>_05_finished.png`：Advance/GameOver 的 `take_outcome()` 帧；
  - 结算：`slg_<payload>_result_01_resting.png`（res_frame 78，fade_in=69 之后）、`result_02_fading.png`（res_frame 110，Cancel@86 后 24 帧）、`result_03_done.png`（`is_done()` 帧）。
- 截图路径/格式：`renderer.request_capture()` → `Renderer::take_capture()` → `crate::modes::save_captured_frame(dir,name,&frame)` → `fmt_font::png::write_rgba`（RGBA PNG，640×480；注意当前写盘是**未压缩 PNG**，所以每张恰好 1,229,438 字节 —— 大小相同不代表内容相同，要用 sha256/目视区分）。
- 结算构造（仅沙箱演示用）：`outcome=Result` 时取 `scene.victory_write()`：`soa` 原样；`records`=fresh 6×48B 全 0 后对 k=0..4 写 `dword9=a_i[k]`、`dword10=a_i[k]`、`dword11=b_i[k]`；`blob`=92B 全 0 后 `dword19=score_total`、`dword21=kill_total`；调 `SlgResultScene::start(&assets,&soa,&records,&blob)`。这等价于 `AdvDriver::note_slg_victory` 对 fresh SaveMirror 的写回结果（真实存档里还有旧累计值，故 TOTAL 会不同；本工具只验证画面/时序/投影，不改存档）。
- 退出码：`Sandbox::verdict()`：有 `failed` → Err；`outcome` 非 None 且 `expected.accepts(out)` → Ok；否则 FAIL（打印 outcome/phase/frames/shots）。`App::run()` 出错也失败。
- 不改正式版：`slg.rs` 只在 `#[cfg(feature="debug-tools")] mod debug` 下编译；正式 `--no-default-features` 构建无 `--debug`、无此文件代码。`--debug slg` 被 `debug/tests.rs` 的子命令表/未知子命令测试自动覆盖；新增 4 条纯解析单测（payload/auto/expect/默认值/错误）。
- 台账：`debug/slg.rs` 生产代码里有 `InputEvent::Confirm` / `Click` / `Cancel` 三处字面量（自动注入映射，debug-only）→ 台账提交中作为 `Unverified`（调试沙箱自动输入，不是原版玩家行为；正式版剔除）登记，**不冒充原版证据**。

## 3. 本次真机自测记录（release，2026-12-20 00:55:36）

> 说明：这三路是**代理自己启动 release exe、自己注入、自己回读**，无需用户操作。窗口为真实 WGPU 窗口（本机桌面会话），PNG 为 GPU 回读。
> 测试时 `GA_SAVE_DIR=D:\ga`（不影响直接沙箱），exe 为 `target\release\desktop.exe`（`cargo build --release -p desktop`，debug-tools 默认带）。

### 3.1 `0x0111` auto=confirm（mp01_1_1 胜利 → 回 ADV 判定端）

日志要点（`_tmp/slg_sandbox_0111_run1.log`）：
```
[slg-sandbox] 启动：payload=0x0111 auto=confirm expect=advance max_frames=3600 shots=...slg_shots_0111
[slg-sandbox] SlgScene::start 成功（payload=0x0111）
状态: 等待指令（未开打）… | busy=true | frame=0 …
[slg-sandbox] 截图 #1 → …slg_0111_01_waiting.png (640x480)
[slg-sandbox] frame=4 自动注入 Confirm
[SLG] [M1 开发占位] mp01_1_1.tbl 全军攻击：6 个我方 → [("MU100", Some("MU201")), …]
[slg-sandbox] 截图 #2 → …slg_0111_02_after_command.png
[slg-sandbox] 截图 #3 → …slg_0111_03_mid.png
[SLG] [M1 开发占位] mp01_1_1.tbl 判定 code=1（全歼敌军舰队（#200，敌方存活数 == 0））@t=9.51s frame=578 → 0.6s 收尾
[slg-sandbox] 截图 #4 → …slg_0111_04_verdict.png
[SLG] [M1 开发占位] mp01_1_1.tbl 收尾完成 → Advance（code=1）
[slg-sandbox] frame=616 SlgScene outcome=Advance code=Some(1)
[slg-sandbox] 截图 #5 → …slg_0111_05_finished.png
[slg-sandbox] PASS outcome=Some(Advance) phase=Done frames=617 shots=5
```
退出码 0。PNG：`_tmp/slg_shots_0111/`（5 张，每张 640×480）。文本与 `M1` 单测口径一致（9.51s/code 1/Advance）。

### 3.2 `0x0121` auto=confirm（mp01_2_1 胜利 → slg_result → ESC → Result）

日志要点（`_tmp/slg_sandbox_0121_run1.log`）：
```
[slg-sandbox] SlgScene::start 成功（payload=0x0121）
[slg-sandbox] 截图 #1 → …slg_0121_01_waiting.png
[slg-sandbox] frame=4 自动注入 Confirm
[SLG] [M1 开发占位] mp01_2_1.tbl 全军攻击：9 个我方 → …
[SLG] [M1 开发占位] mp01_2_1.tbl 判定 code=1（…）@t=3.01s frame=188 → 0.6s 收尾
[slg-sandbox] 截图 #3 → …slg_0121_04_verdict.png
[SLG] [M1 开发占位] mp01_2_1.tbl 收尾完成 → Result（code=1）
[slg-sandbox] frame=226 SlgScene outcome=Result code=Some(1)
[slg-sandbox] 胜利 outcome=Result → 起 SlgResultScene（count=7 score_total=625 kill_total=5；fresh 记录/blob 演示写回口径）
[slg-sandbox] SLG M1 结算占位 · slg_result（M1 占位，非 1:1）
[slg-sandbox] 截图 #4 → …slg_0121_result_01_resting.png
[slg-sandbox] result frame=86 自动注入 Cancel(ESC)
[slg-sandbox] 截图 #5 → …slg_0121_result_02_fading.png
[slg-sandbox] result frame=134 is_done → 退出
[slg-sandbox] 截图 #6 → …slg_0121_result_03_done.png
[slg-sandbox] 结果块 count=7 arrC=[7, 4, 0, 0, 0, 1, 0, 0] arrF=[875, 500, 0, 0, 0, 125, 0, 0]
[slg-sandbox] PASS outcome=Some(Result) phase=Done frames=361 shots=6
```
退出码 0。PNG：`_tmp/slg_shots_0121/`（6 张）。

### 3.3 `0x0111` auto=esc（等待态 Esc → 不下令开打 → GameOver 占位）

`_tmp/slg_sandbox_0111_esc_run1.log` 要点：`frame=4 自动注入 Cancel` → `Esc：不下令直接开打（M1 占位）…` → `判定 code=7（保护单位全灭…）@t=2.51s frame=158 → 0.6s 收尾` → `outcome=GameOver code=Some(7)` @frame=196 → `PASS outcome=Some(GameOver) phase=Done frames=197 shots=4`，退出码 0。PNG：`_tmp/slg_shots_0111_esc/`。

## 4. 截图目视（代理本人看真机 GPU 回读 PNG，非合成预览）

### 4.1 `slg_0111_01_waiting.png`（等待态）
- 深色面板 640×480；标题 `SLG M1 开发占位 · mp01_1_1`、右上 `2D 占位 · 非 1:1`；`剩余 900s / 900s`、`AW 6/6 EF 13/13`、`等待指令（未开打） f=0` / `冻结在 frame 0，等玩家第一条指令`；左 6 AW（MU100 幸运星 HP 7000/7000 …）、右 13 EF（MU201 … MU213）；底部黄色 `Enter / 左键：全军攻击并开打（M1 占位）`、`Esc：不下令开打（看失败占位）`。**文字清晰可读、HP 条可见、无重叠/错位**（M1 占地占位版式，不是原版 HUD）。

### 4.2 `slg_0111_03_mid.png`（开打后约 3.3s / f=197）
- 顶部 `剩余 897s / 900s dt=0.0167s`、`AW 4/6 EF 8/13`、`code=-- 进行中 f=197`、`击毁 EF 5 · 损失 AW 2`；左 AW100 460/7000、MU101 0/5000 阵亡、MU102 0/12000 阵亡、MU103/MU104/MU105 存活；右 EF 多个 HP 已扣（MU206 2500/30000、MU207 6164/10000 等）。
- **发现（M1 占位画面的外观问题，非逻辑错）**：左下「最近事件」每行限宽 298px（`render::draw_text(..., 298)`），长日志被硬裁成 `MU100(WE100) 击毁 MU` 这种半截（如 `_tmp/slg_shots_0111/crop_mid_log.png` 所示）；M1 占位画面将被真实 3D+HUD 替换，不在占位版上继续投入；若在替换前还需用占位版做演示，可把日志缩成短句/多行再调。日志文本本身（`scene.logs()`/stdout）是完整的。

### 4.3 `slg_0121_result_01_resting.png`（真结算画面，fade_in 之后静止帧）
- 真 `ppscr00.rat` 完整出图：星云底图 + `战斗结算` 标题框 + 表格窗 + 右下 `继续` 按钮；行标题 `艾尔西欧鲁/幸运星/功夫战机/戏法大师/快感扳机/收获者/其他/共`（7 个机种行 + 合计）；列 `击毁数/战斗评价/额外得分/得 分/累积击坠/累计得分`；数字白色（`ppnums*.t32`/`pphyp.t32`）**全部出图**。
- 截图逐行（列顺序：击毁数 / 战斗评价 / 额外得分 / 得分 / 累积击坠 / 累计得分）：
  - 艾尔西欧鲁 `7 / 700 / 175 / 875 / 0 / 0`；幸运星 `4 / 400 / 100 / 500 / 4 / 500`；功夫战机 `0 / 0 / 0 / 0 / 0 / 0`；戏法大师 `0 / 0 / 0 / 0 / 0 / 0`；快感扳机 `0 / 0 / 0 / 0 / 0 / 0`；收获者 `1 / 100 / 25 / 125 / 1 / 125`；其他 `- / - / - / - / - / -`；`共` `12 / 1200 / 300 / 1500 / 10 / 1250`。
  - 对照 §3.2：本项目 `soa.count=7`；日志 `arrC=[7,4,0,0,0,1,0,0]`（各机种击毁数，行 0..5）、`arrF=[875,500,0,0,0,125,0,0]`；`arrA[i]` 仅作行启用位（本帧启用行 0/1/5，其余行画 `-`）；`blob[21]=kill_total=5`、`blob[19]=score_total=625`。累积两列来自 `records[i-1].dword11/dword10`（fresh：k=0→`4/500`，k=4→`1/125`，其余 0），所以行 1 累积 `4/500`、行 5 累积 `1/125`；TOTAL 累计击坠 `5+(4+1)=10`、累计得分 `625+(500+125)=1250`。数字与 `SlgResultScene::project_cells`/`display_cells` 口径一致。
- **发现（M1 占位提示条）**：底部 `SLG M1 结算占位 · slg_result` / `ESC / 点击：返回` 系统字体提示条画在 y=422..478，**压住了原版底图右下的 `继续` 按钮（ppbtn.t32 @498,423）**，视觉上重叠。这是 M1 故意加的占位提示（docs/177 §5），不是原版画面；真实 HUD 化时将去掉提示条、改用原版按钮 350 的命中/焦点态。除此之外底图/窗口/数字层序正确（ppbase→ppwin0→数字→ppbtn→提示）。
- 另：`ppscr00.rat` 背景本身已含英文小字装饰（ELIOS 等），数字清晰；未看到缺字/乱码。

### 4.4 `slg_0121_result_02_fading.png`（ESC 淡出中途）
- 只剩星云底图（数字/窗口/按钮/提示条已隐藏），符合「退场起隐藏」；随后 `is_done` 触发退出。

### 4.5 结论
- 真机 GPU 回读证明：等待态、开打/军令/HP 推进、判定、收尾、`slg_result` 真底图+真数字+TOTAL、ESC 淡出、`is_done` 全部出图并走到，且与离线单测/集成测试口径一致。
- 本沙箱**不**覆盖 `AdvScene` 层的读档→`\Exit(2)`→SLG→`0140.scn` 跳章/写回（那部分已有 `slg_m1_integration_tests`、`backlog` 真实存档单测和用户 12-20 的真机成功日志）；本工具的未来版本会加 `--via-adv`/直接 `--script` 入口以把整链也纳入代理自测（见 §6）。

## 5. 与 M1 改动的边界

- 本工具不改 `SlgScene`/`SlgResultScene`/`AdvScene` 的任何逻辑、不改数值/时序；只新增 `debug/slg.rs` + `debug/mod.rs` 的 `slg` 子命令注册。
- 测试：`cargo test -p desktop --bin desktop modes::debug::slg` → 4 passed（纯解析）；全量 desktop（`_tmp/m1_fix_full1.log` 后）待本次收口重跑（见提交信息/`docs/177` 更新）；`behavior_evidence` 将在台账提交后重钉并新增 `debug/slg.rs` 的 3 条自动输入台账（`Unverified`）。
- 没有引入新依赖；没有改 Cargo.toml。
- 顺带修复一处**并行测试暴露的进程级缓存竞态**（`apps/desktop/src/modes/map/mod.rs` `load_speakers_cached`）：首轮全量测试 `real_map_open_caches_headers_masks_and_tables_across_scenes` 报 `SPEAKER 表缓存复用同一 Arc` 失败——与 docs/177 修过的 `load_tbi_cached` 同型：两线程同时 miss → 各自 parse → 后插者覆盖、先插者返回自己的 Arc。现第二次检查+insert 同锁；单测重跑通过。非玩家可见逻辑变化，属测试稳定性修复。

## 6. 下一步（与 docs/171 M2/M3 的衔接；用户 12-20 指示：不再扩占位，朝 3D 一步到位）

1. **本工具增强（近）**：`--debug slg --via-adv --save ...`？用 `AdvScene`/真实存档驱动整链（读档→`\Exit(2)`→SLG→跳章）并自动截图/断言，替代用户手测；或加 `--script` 入口。也可输出截图 hash 清单/像素差异阈值供回归。
2. **3D 真实化（下一步主线，独立立项）**：`.mox`/`.x` 解析 → wgpu 3D 管线（深度、相机/投影、光照/材质、蒙皮）→ 真实舰队模型与场景 → 真实 HUD（`SLGF_32` `.rat`）→ 真实规则（M2：AI/任务状态机/伤害/技能）；M1 占位只保留到新画面/规则接管为止，不继续加功能，接管后删除占位文案与提示条。详见本轮后续 `docs/179`（3D 路线/差量）。
