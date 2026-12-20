# docs/215 SLG HUD：`rat_visibility` 负 HP / max_hp=0 负比值 / SP 边界断言（仅测试）

> 2026-12-20（Round 31）。补强 docs/213 的 IEEE double 除法语义：负 HP 时 `-1/100=-0.01≤0.25` → 红；`-1/0=-inf≤0.25` → 红；`SP=150`（槽5）→ 绿；`SP=-1` → 不绿。仅新增 `hud.rs` 单测断言，不改产品逻辑；最终 release exe 重编（测试代码变化）。

## 改动与验证

- `hud.rs::tests::rat_visibility_matches_sub_46e940_thresholds_and_slot0_rule` 新增 4 条断言：
  - `(slot3, -1, 100, 0) → (true, false)`：负 HP/正 max → 负比值 ≤0.25 → 红（C double 语义）；
  - `(slot3, -1, 0, 0) → (true, false)`：负 HP/max=0 → `-inf` → 红；
  - `(slot5, 5000, 5000, 150) → (false, true)`：SP=150 → 绿；
  - `(slot5, 5000, 5000, -1) → (false, false)`：SP=-1 → 不绿。
- 代码 `dce8661`（仅测试）；台账见 `git log`（基线 `dce8661`，`behavior_evidence` **21 passed**，remap **0 漂移**）。
- 最终 release exe：**2026-12-20 22:34:55，9,722,880 B，SHA256 `E63E333941D7409A4A33464615E58E95351B8AC8E01140FAF324CA3119D73974`**（build_release 确认新于 `dce8661`）。
- 产品行为与 `40bb61c` 相同：真机截图哈希/门禁 8 阶段基线不变（上一轮 `check_slg_gate.py` 8/8 PASS 在 `40bb61c` 上；本轮仅测试断言，未重跑真机阶段）。本轮 `rat_visibility_matches...` 1 passed（1629 filtered）。
- 仍未接/未证实同 docs/214：`.rat` 循环重置引擎语义未反汇编证实；SP 回充运行期常量未证不实现；pgcbt03..07/雷达/消息窗/UnitStatus/Boss/整屏/Cursor/B禁用/音效；M2 再开火/三标志/最后攻击者/槽1细节/射界/提前量/朝向/真实光束特效/AI/移动/任务；3D 行星/CFlare/ob41/ob01/hk/星空。Goal 保持 active。提交链：`dce8661` → 台账 → docs/215 → 推送 `origin/main`。
