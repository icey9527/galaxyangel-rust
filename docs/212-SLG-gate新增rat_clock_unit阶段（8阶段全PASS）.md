# docs/212 SLG 一键门禁扩为 8 阶段：新增 `rat_clock_unit`（HUD `.rat` raw-dt 时钟单测纳入）

> 2026-12-20（Round 28）。docs/211 的 `hud_unit` 过滤 `slg::hud::tests::` 不含位于 `modes::slg::tests` 的 `hud_rat_clock_advances_by_raw_dt_while_waiting_and_during_battle`；本轮将其单列为 `rat_clock_unit` 阶段，使 HUD `.rat` 时钟/等待冻结/非法 dt 回归也进入一键门禁。仅门禁脚本+文档；产品/测试代码与 release exe 均不变。

## 1. 改动

`tools/verify/check_slg_gate.py` 在 `hud_unit` 与 `third_direction` 之间新增：
```python
# docs/212：HUD `.rat` raw-dt 时钟单测在 modes::slg::tests 模块（非 slg::hud::tests），单列阶段纳入门禁。
results.append(("rat_clock_unit", run_stage(
    "rat_clock_unit",
    ["cargo", "test", "-p", "desktop", "--bin", "desktop",
     "hud_rat_clock_advances_by_raw_dt_while_waiting_and_during_battle"])[0]))
```
日志 `_tmp/slg_gate/rat_clock_unit.log`。

## 2. 验证（最终 release exe 不变：22:11:52，9,722,880 B，SHA256 `01694DD115BDC0F07E0D1DEDA2CA1DF7BBCEDEAF655BC35C23B480880AB0BFD5`）

`F:\python311\python.exe tools\verify\check_slg_gate.py`（`GA_SAVE_DIR=D:\ga`）→ **exit 0，8/8 PASS**：
```
PASS slg_m2_beam_selftest   (39/39 真机)
PASS slg_hud_selftest       (102 断言/10 路线 真机)
PASS behavior_evidence      (21 passed)
PASS input_audit
PASS hud_fade_unit          (1 passed)
PASS hud_unit               (8 passed)
PASS rat_clock_unit         (1 passed / 0 failed / 1629 filtered out，0.05s)
PASS third_direction
✅ SLG gate 全部通过
```
- 日志 `_tmp/slg_gate/rat_clock_unit.log`：`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1629 filtered out`。
- 真机阶段截图哈希仍全部命中既有基线（红/绿闪 docs/208/209；产品代码 `ed652e7` / 测试锁定 `51b6b92` 未变）。
- 本轮提交：`check_slg_gate.py` + docs/212（后续 commit），已推送 `origin/main`。

## 3. 诚实限制与剩余（同 docs/211）

- 门禁仍以单测+真机 release 路线截图哈希为主，不能替代目视；`.rat` 循环/重置引擎语义仍未反汇编证实；SP 回充依 docs/193/196 仍因运行期常量 `B[13276..13288]`/`unit+972` 真值不可静态确证、无定时被动回充、开火后再置态 3 未证，未实现（不臆造）。
- 仍未接：`pgcbt03..07` 其余按钮动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、`pgsrc30.rat`；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。Goal 保持 active。
