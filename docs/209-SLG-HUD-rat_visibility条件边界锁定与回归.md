# docs/209 SLG HUD：`rat_visibility` 显示条件锁定与边界回归（docs/208 行为不变）

> 2026-12-20（Round 25）。把 docs/208 中内联在 `render.rs::build_real_hud` 的 `pgured/pgumax` 显示条件提为 `hud.rs::rat_visibility(slot, hp, max_hp, sp) -> (bool, bool)`，lock 住原版 `sub_46E940` 的边界语义并用单测覆盖；渲染行为与 docs/208 逐像素一致（全部真机基线路由哈希不变），最终 release exe 重编交付。未接新功能。

## 1. 改动

- `hud.rs` 新 `pub(super) fn rat_visibility(slot: usize, hp: i64, max_hp: i64, sp: i64) -> (bool, bool)`（`(pgured低血红闪, pgumax满SP绿闪)`）：
  - `slot >= 6` → `(false, false)`；
  - 红：`max_hp>0` 时 `hp as f64 / max_hp as f64 ≤ 0.25`；`max_hp<=0` 比值按 0 → 显示；阵亡 `hp=0` → `0≤0.25` → 显示（与 `sub_46E940` L76262-89 的 `r≤0.25 → Show(pgured,1)` 条件一致，docs/208 §1）。
  - 绿：`slot>0 && sp≥100`（槽0 无 `pgumax0`，L76317-29）。
- `render.rs`：`build_real_hud` 收集 rat 层处改用 `let (show_red, show_green) = hud::rat_visibility(slot, u.hp, u.max_hp, u.sp);`，其余优先/绘制时序不变。
- 新单测 `rat_visibility_matches_sub_46e940_thresholds_and_slot0_rule`（`hud.rs` tests）：
  - `(slot0,1750/7000,sp0) → (true,false)`（0.25 边界含）；`1751/7000 → (false,false)`（0.25014 不红）；`3500/7000 → (false,false)`（0.5 不红，中血 `_1`）；`slot2,0/12000 → (true,false)`（阵亡红闪）；`slot2,30000/0 → (true,false)`（max_hp=0 比值按 0）；
  - `slot3,7000/7000,sp100 → (false,true)`；`slot1,5000/5000,sp99 → (false,false)`；`slot0,...,sp100 → (false,false)`（槽0 永不绿）；`slot6,0/100,sp100 → (false,false)`；`slot1,1000/5000,sp100 → (true,true)`（低血+满SP 同时，绿 prio33153 盖红33121）。
- `behavior_evidence.rs` 基线 `eff71df → ed652e7`（remap 报告 0 行漂移）；21 passed。

## 2. 验证（最终 release exe 2026-12-20 22:00:26，9,722,880 B，SHA256 `FEB91A9E8740FA126DA3DED77BF0AB8B5E86AF785DF3D3628AE4EA79E156A400`）

- 代码 `ed652e7`（由 `eff71df` 演进；行为不变）；台账 `4ac532b`（基线 `ed652e7`，21 passed）；build_release 确认 exe 新于 `ed652e7`。
- 全量 `cargo test -p desktop --bin desktop`：**1618 passed / 0 failed / 10 ignored**（51.49s；docs/208 时 1617 + 新单测 1）。
- `check_slg_gate.py` **6/6 PASS**（exit 0）；`check_slg_m2_beam.py` **39/39**；`check_slg_hud.py` **102 断言 / 10 路线全过**（docs/208 的全部哈希——含 default verdict `C389…`、hpstates after `75C9…`、ratgreen 五图等——在最终 exe 上原样命中 → 提取 helper 零回归）；rt-gfx 176+4。
- 真机目视证据与 docs/208 相同（红闪 `_tmp/hud_rats_default_verdict_col.png`、`_tmp/hud_rats_hpstates_after_col.png`；绿闪 `_tmp/hud_rats_green_04_verdict_col.png`）；本轮未新增截图。

## 3. 边界与剩余（同 docs/208）

- `.rat` 关键帧/条件/优先级为真资产与伪 C；**`CGRat::Show/Update` 的循环/重置语义仍未反汇编证实**（本实现全局 raw-dt 时钟、`tick%50` 循环、Show 仅可见性；若原版 Show 重置或停帧，相位/出现时刻需校正）。
- 仍未接：`pgcbt03..07` 其余动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、`pgsrc30.rat`；M2（p3g active）：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束/轨迹/特效、AI/移动/任务；3D 背景（p3d pending）：行星/CFlare/ob41/ob01/hk/星空。
- 提交链：`ed652e7`（代码 helper+单测）→ 台账 → docs/209（后续 commit）；已推送 `origin/main`。
