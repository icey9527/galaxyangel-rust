# docs/211 SLG 一键门禁新增 `hud_unit` 阶段：HUD 模块全部 8 个单测纳入自动化回归

> 2026-12-20（Round 27）。`tools/verify/check_slg_gate.py` 由 6 阶段扩为 **7 阶段**：新增 `hud_unit`（`cargo test -p desktop --bin desktop slg::hud::tests::`），把 HUD 模块全部单测纳入一键验收，避免此前只跑 `hud_fade_unit` 一个测试而漏掉 HUD 回归。仅测试门禁脚本/文档变更，产品代码与最终 release exe 不变。

## 1. 改动

- `tools/verify/check_slg_gate.py`：
  - 顶部 docstring 更新为“M2 真机自测 + HUD 交互自测 + 台账 + 输入审计 + HUD 淡入单测 + HUD 单元测试 + 方向③”。
  - 在 `hud_fade_unit` 与 `third_direction` 之间新增：
    ```python
    # docs/211：HUD 模块全部单测（图标 HP 三态、PrimeObj 几何、rat_visibility 条件、
    # 真 .rat 载入/关键帧相位/50tick 回绕等）；避免只跑淡入单测漏掉 HUD 回归。
    results.append(("hud_unit", run_stage(
        "hud_unit",
        ["cargo", "test", "-p", "desktop", "--bin", "desktop",
         "slg::hud::tests::"])[0]))
    ```
  - 日志 `/tmp` 实际为 `_tmp/slg_gate/hud_unit.log`；失败时门禁退出码 1 并列出失败阶段。
- 纳入的 8 个 `slg::hud::tests::`：图标 HP 阈值/焦点态相关、PrimeObj 三色竖条几何/比例、光环衰减、`rat_visibility` 边界、真 `.rat` 载入+`plan_quad`（priority/frame/surface/dest/t28）、`real_rat_plan_phase_locks_alpha_keyframes_and_50_tick_loop_wrap` 等（见 hud_unit 日志逐条）。

## 2. 验证

- `F:\python311\python.exe tools\verify\check_slg_gate.py`（`GA_SAVE_DIR=D:\ga`）→ **exit 0**：
  ```
  PASS  slg_m2_beam_selftest   （39/39，真机 release）
  PASS  slg_hud_selftest       （102 断言 / 10 路线，真机 release）
  PASS  behavior_evidence      （21 passed）
  PASS  input_audit
  PASS  hud_fade_unit          （1 passed）
  PASS  hud_unit               （8 passed / 0 failed / 1622 filtered out，0.04s）
  PASS  third_direction
  ✅ SLG gate 全部通过
  ```
  日志 `_tmp/slg_gate/hud_unit.log` 记 `running 8 tests / test result: ok. 8 passed`。
- 最终 release exe 仍为 docs/210 的 **2026-12-20 22:11:52，9,722,880 B，SHA256 `01694DD115BDC0F07E0D1DEDA2CA1DF7BBCEDEAF655BC35C23B480880AB0BFD5`**（`51b6b92` 测试锁定；本轮不改产品/测试代码，无需重建；gate 真机阶段在该 exe 上全过）。
- 本轮提交：`check_slg_gate.py` + docs/211（后续 commit）；已推送 `origin/main`。

## 3. 诚实限制与剩余（同 docs/210）

- `hud_unit` 是模块级单测（真实资产在 `SlgHud::load` 路径内），与真机 release 的 `slg_hud_selftest`（10 路线截图哈希）互补；不替代真机目视。
- `.rat` 循环/重置语义仍未反汇编证实（本实现全局 raw-dt 时钟/tick%50/Show 仅可见性，已由 docs/210 测试锁定为显式假设）；仍未接：`pgcbt03..07` 其余按钮动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、`pgsrc30.rat`；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。Goal 保持 active。
