# 241 — SLG 真实战斗预览：从 debug 皮肤改成正常预览，并做非破坏性返回 M1

日期：2026-12-22（实现） / 2026-12-23（收口复核）
前置：[docs/239](239-SLG-玩家可用入口-slg-preview-与M键真实战斗预览装载-m2key.md)（玩家入口 `--slg-preview` / M 键 / `m2key`）、
[docs/240](240-SLG-M2-默认流程真实战斗接入-只读路径与缺口.md)（A1 建议）、
[docs/242](242-正常ADV中到达SLG0x0111的真机验证路径与SLG音效泵接入点.md)（正常 ADV 真机路径 / SLG 音效泵缺口）。

## 1. 这一轮改了什么

docs/239 的预览已经是“玩家不敲 debug 参数也能进”的入口，但还有三处不像正常玩法：

1. 顶部仍画 6 行 `[SLG-DEMO] m2heavy ...` 调试横幅；
2. 收尾靠 debug 夹具把 **MU103 压到 0**，伪造 M1 `code=7` GameOver；
3. 在正常 ADV 驱动的 `SlgScene` 里按 M 后，战斗结束会把整局带进 GameOver，不能回到默认 M1。

本轮把预览做成独立状态，解决这三点：

- **`preview: bool`**：`M2ApproachDemo` 新增 `preview` / `preview_finished`；只有玩家入口（等待态 M / `--slg-preview` 的 `m2key`）为 `true`；
  旧 `--cam-script m2approach / m2gunfight / m2heavy` 恒 `false`，旧演示行为、日志、18 张图逐字不变。
- **正常预览皮肤**：`preview=true` 时不画 `SLG-DEMO` 动态横幅；复用普通护栏标签画三行诚实提示：
  “真实战斗预览 / MU101 对 MU201（单舰子集）/ WE200+WE202 真实实弹，非原版完整战斗/不结算原版胜负”；
  预览结束改为“真实战斗预览结束：MU201 被击毁（WE200/WE202真实子集；不结算原版胜负）/ 按 Backspace 或 Enter 返回 M1 等待 / 不回写剧情”。
  `display_signature` 纳入 preview 状态，保证 HUD 重绘。
- **不再伪造 GameOver**：预览态冻结 M1 timer、跳过 M1 `judge/finalize`；`debug_m2approach_step` 的 preview 分支**绝不压 MU103**。
  MU201 真实 HP→0 后让真实 `oe050A` 击毁爆炸播完（3.0 s），只置 `preview_finished`；不设置 `last_code/outcome/finished`。
- **非破坏性返回 M1**：按 M 装载前保存 `PreviewSnapshot`（全部 `M1Unit`、timer/frame/battle_elapsed/dt 环/胜负字段/统计/log/awaiting/SFX 队列/特效计数，
  以及 `SlgReal3d` 里 MU101/MU201 的世界矩阵和两套相机 rig 状态）；预览结束或 `Backspace` 时恢复、清 `debug_m2approach`、
  回到 `awaiting_order=true`。之后按 Enter/左键仍走原 M1 占位到 Advance/回写，与从未按 M 的基线一致。
- **独立入口收尾**：`--slg-preview` 的预览不再打印 `PASS outcome=GameOver`，而是
  `[slg-preview] PREVIEW ENDED: MU201 destroyed ... MU103 ... last_code=None outcome=None` 并 exit 0；
  自动 smoke 用 `GA_PREVIEW_AUTO_CONFIRM=1`（debug-tools 自动化开关，不写进用户帮助）。

## 2. 玩家用法

```powershell
$env:GA_SAVE_DIR='D:\ga'
target\release\desktop.exe --slg-preview
```

- 默认等待：按 **Enter 或鼠标左键** 开始；**Backspace** 中途结束并回到 M1 等待；**Esc/关窗**在独立窗口直接退出。
- 正常 ADV 流程（标题读档进入 `mp01_1_1.tbl`）的等待态按 **M** 同样装载；装载后仍冻结等待，再 Enter/左键开始；
  预览结束或 Backspace 后回 M1 等待，此时按 Enter 仍走默认 M1 占位（可正常 Advance/写回）。
- 兼容性：预览/预览返回只存在于默认 release（含 debug-tools feature）。显式 `--no-default-features` 构建：
  `--slg-preview` 打印“此构建不含预览”并 exit 1；M 键分支编译为空臂。

## 3. 真机结果（最终 `target\release\desktop.exe`，2026-12-23 22:39:03，10,537,984 B，SHA256 `1D5F26AE8743F1E4…`）

> 开发中间构建 2026-12-22 13:55:56（`D855E0CD…`）与最终构建同尺寸、同行为；下表日志/截图在最终构建上复跑一致。

### 3.1 独立 `--slg-preview` 自动 smoke（`GA_PREVIEW_AUTO_CONFIRM=1`）

- exit 0，wall≈?（沙箱约 55 s 游戏时间）。关键日志：
  - `[SLG-PREVIEW t=54.37s f=3270] 真实战斗预览结束：MU201 被击毁 ... MU103 hp=30000 alive=true（未被夹具改动）；last_code=None win=None outcome=None；不进入 M1 judge/finalize`
  - `[slg-preview] PREVIEW ENDED: MU201 destroyed hp=0 alive=false | MU103 hp=30000 alive=true | last_code=None outcome=None finished=false | AW存活=6 EF存活=12 frame=3270 battle_elapsed=54.374s`
  - `[slg-preview] PREVIEW ENDED ... frames=3274 shots=16 → exit 0`
- 截图目录 `_tmp\slg_preview_241\smoke\`（16 张）。结束帧
  `slg_0111_06_preview_finished.png` SHA256 `147FC9C115C504B593017337D978665925C3EF9C2EEA7324F4319D3B41C9A841`，
  已目视：顶部无 `SLG-DEMO`/`m2heavy` 横幅，只有三行“真实战斗预览 / 单舰子集 / 不结算原版胜负”提示和结束说明。
- 预览内规则计数仍与旧 m2heavy 一致：WE200 would86/fired86/hits82、公式 25830、实扣 25800；WE202 fired1/hit1/dmg4200；
  总 HP 30000→0、killer=WE200、fuel 9149、bridge_calls=0；MU201 hp=0/alive=false，MU103 hp=30000/alive=true。

### 3.2 旧 debug 路线零回归

同一二进制：

- 旧 `--cam-script m2heavy`：18/18 图与 docs/238 基线**同 SHA256**（含 06 `A9D00106…`、03 `B6467CB2…`、07 `73EE6774…`、12 `67059759…`），
  仍为调试横幅 + MU103 夹具 + `PASS GameOver frames=3309 shots=18`。
- 默认 0111：5/5 图同哈希（E66A19EB… / 458F308A… / 3BA4AE06… / 8142111D… / 37434A59…），`PASS Advance frames=857 shots=5`。
- 旧 `m2approach` 15/15、`m2gunfight` 20/20 见同轮日志。

### 3.3 单元/集成测试

- `cargo test --offline -p desktop --bin desktop`：**1767 passed / 0 failed / 10 ignored**（基线 1764/10）。
- 新增测试：
  - `m_key_loads_real_battle_preview_once_waits_for_confirm_and_runs_to_preview_finished`
  - `preview_finish_returns_to_m1_wait_and_confirm_advances_like_untouched_baseline`
  - `preview_can_be_cancelled_mid_fight_timer_frozen_and_m1_still_matches_baseline`
  - `preview_hud_replaces_debug_banner_and_old_heavy_keeps_it`
  - `m_key_preview_accepts_normal_left_click_to_start_and_ignores_cancel_while_loaded`
  - rt-gfx 的 Backspace 映射测试（`backspace_is_only_an_slg_raw_key` 等）
- `cargo check -p desktop --no-default-features --offline` 通过。

## 4. 诚实限制（尚未完成）

1. **这不是完整默认 M2**：真实引擎仍只驱动 MU101↔MU201；其余 18 单位规则层静止，原版 6 AW/13 EF 的多舰 AI、避碰、路径、
   全部武器槽、完整 judge/结算都没有接。默认 Confirm（不按 M）仍走 M1 占位。
2. **正常 ADV 里的 M 键端到端**：本轮代码有独立真机 smoke（`--slg-preview`）和真实数据 SlgScene 单测，
   但“标题读档→ADV→SLG 等待态按 M”的整条正常路径尚未在无人值守真机上完整跑通（人工鼠标可做，但按用户要求已停止桌面自动化）；
   命令行自测请优先用 `--slg-preview` / `--debug slg --cam-script m2key`。
3. ~~**没有音效**~~：已由 [docs/243](243-正常AdvScene的SLG音效泵-方案S1-共享tick计划与懒加载.md) 接入——正常 `AdvScene`
   每帧 `tick → take_outcome → drain_sfx_events → pump_slg_sfx → apply_slg_outcome`；本文件成文时（docs/241）预览静音，
   现状以 docs/243 为准。
4. 预览命中仍是包围球近似；导弹制导/目标偏移/无 AOE 等近似同 docs/237/238。
5. 相机：预览与旧调试路线共用自动跟拍，用户相机输入会被覆盖；返回时恢复快照相机。
6. `--no-default-features` 发布构建没有预览/真实引擎（沿用 docs/239 的边界）。

## 5. 文件

- `apps/desktop/src/modes/slg/scene.rs`：`preview`/`preview_finished`、`PreviewSnapshot`、M 键装载/Backspace 返回、无夹具收尾、冻结 judge。
- `apps/desktop/src/modes/slg/render.rs`：预览皮肤/提示、HUD 重绘签名。
- `apps/desktop/src/modes/slg/real3d.rs`：相机/世界矩阵快照恢复。
- `apps/desktop/src/modes/debug/slg.rs`：独立预览收尾/PREVIEW ENDED/auto smoke。
- `apps/desktop/src/modes/slg/tests/mod.rs`：预览/返回/HUD 单测。
- `crates/rt-gfx/src/input.rs`：Backspace → SlgKey 0x08（仅 SLG 原始键）。
- `apps/desktop/src/cli.rs` / `main.rs` / `modes/debug/mod.rs`：入口说明与分派微调。
