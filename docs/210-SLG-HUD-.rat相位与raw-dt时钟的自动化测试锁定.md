# docs/210 SLG HUD：`.rat` 相位/50tick 循环与 `hud_rat_tick` raw-dt 时钟的自动化测试锁定（仅测试）

> 2026-12-20（Round 26）。为 docs/208/209 的 HUD `.rat` 实现补两组**确定性单测**，锁定关键帧相位/循环回绕与时钟推进语义（含等待冻结期与非法 dt），不改变产品逻辑；最终 release exe 重编（仅测试代码变化，视觉/行为同一）。全量 desktop 1620 passed（较 docs/209 +2），behavior_evidence 21 passed（基线 `51b6b92`，remap 0 漂移）。

## 1. 新增测试

### 1.1 `hud.rs::tests::real_rat_plan_phase_locks_alpha_keyframes_and_50_tick_loop_wrap`
用真资产 `SlgHud::load` 取 `pgured0` / `pgumax1`，对 `HudRat::plan_quad(t)` 断言：
- **pgured**（keys t0/7 alpha00、t28 alphaFF stretch97、t42 alphaFF stretch106、t50 alpha00）：
  - `t=0..=7` 全部 `None`（alpha0 不可见）；
  - t28 `alpha=255`；t42 `alpha=255` 且 `dest.w(t42) > dest.w(t28)`（stretch 97→106 变大）；
  - t49 `alpha ∈ (0,40]`（42→50 淡出途中接近透明但非 0）；
  - t50 `None`（取模回 t0 alpha0）；t56（=6）`None`；t78（=28）`alpha=255`（第二圈同相位）。
- **pgumax**（keys t0/7 alpha00、t28 FF、t42 FF，无 t50 key）：
  - `t=0..=7` `None`；t28 `alpha=255`；
  - t49 `alpha=255`（末键 t42 之后保持 FF 到 frame 末）；`dest=(22×22)` stretch100 恒定；
  - t50 `None`（回 t0 alpha0）。
- 这两组断言把 docs/208 的“tick 对 frame=50 取模循环”实现假设固化；若未来反汇编证实原版 Show 重置/停帧，只需改 `plan_quad`/时钟并更新此测试。

### 1.2 `hud::tests` 之外的 `modes::slg::tests::hud_rat_clock_advances_by_raw_dt_while_waiting_and_during_battle`
- `start_real(0x0111)` 后 `hud_rat_tick()==0`；
- 等待冻结态 `tick(0.5)` → `awaiting_order` 仍 true、`frame_count()==0`，但 `hud_rat_tick()==30`（60fps，0.5s raw dt）；证明时钟不随 M1 等待冻结停（与 hud_fade/console 一致）；
- `tick(NaN)`、`tick(-1.0)`、`tick(0.0)` → 时钟保持 30（非有限/非正 dt 不推进）；
- `tick(0.25)` → `hud_rat_tick()==45`，仍等待、frame 0；
- `issue_all_attack()` 后 `tick(1/60)` → `hud_rat_tick()` 为 45 或 46（浮点截断边界允许），`frame_count()==1`；再 `tick(0.1)` → 至少 +6 tick（15 tick/0.1s 的理论值下界）。证明进入战斗后同一时钟按 raw dt 继续推进。

## 2. 验证与交付

- 代码提交 `51b6b92`（仅 `hud.rs` tests 模块与 `tests/mod.rs` 新增测试；产品逻辑与 `ed652e7` 相同）；台账 `a4e3877`（基线 `51b6b92`，behavior_evidence 21 passed，remap 报告 0 漂移）。
- 全量 `cargo test -p desktop --bin desktop`：**1620 passed / 0 failed / 10 ignored**（67.54s）。
- 最终 release exe：**2026-12-20 22:11:52，9,722,880 B，SHA256 `01694DD115BDC0F07E0D1DEDA2CA1DF7BBCEDEAF655BC35C23B480880AB0BFD5`**；build_release 确认 exe 新于 `51b6b92`。
- 产品代码（`ed652e7`）上 docs/209 已验：`check_slg_gate.py` 6/6、`check_slg_m2_beam.py` 39/39、`check_slg_hud.py` 102 断言 / 10 路线全过（所有既有截图哈希不变）；本轮仅新增 `#[cfg(test)]` 测试并重编 exe，画面/行为无变化（如需最终 exe 全门禁可再跑 gate 复核）。

## 3. 仍未接（同 docs/209）

`CGRat::Show/Update` 的循环/重置引擎语义仍未反汇编证实（本实现全局 raw-dt 时钟、tick%50 循环、Show 仅可见性——现已由上述测试锁定为显式假设）；`pgcbt03..07` 其余按钮动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、`pgsrc30.rat`；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。
提交链：`51b6b92` → `a4e3877` → docs/210（后续 commit）；已推送 `origin/main`。
