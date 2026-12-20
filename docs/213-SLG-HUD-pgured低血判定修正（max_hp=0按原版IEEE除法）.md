# docs/213 SLG HUD：`pgured` 低血判定修正——`max_hp=0` 按原版 IEEE double 除法（`_2B` 失效槽不再叠红闪）

> 2026-12-20（Round 29）。回看 docs/209 的 `rat_visibility`：把 `max_hp<=0` 的比值按 0 处理 → `0≤0.25` → 显示红闪。这不符合原版 `sub_46E940` L76266 的 double 除法 `r = unit+540 / unit+536`：`max_hp=0,hp>0` 在 C 语义为 `+inf`，`+inf>0.5` → Show(pgured,0) 隐藏；`0/0` 为 NaN，比较 `<=0.25` 为 false → 隐藏。本轮修正为保留 ±∞/NaN 语义，新增边界断言，并在真机 hpstates/hpstateshover 路线确认 `_2B` 槽（MU102 max_hp=0、hp=30000）不再被红方块覆盖。

## 1. 改动

- `hud.rs::rat_visibility`：
  ```rust
  let ratio = if max_hp > 0 { hp as f64 / max_hp as f64 }
      else if hp > 0 { f64::INFINITY }
      else if hp < 0 { f64::NEG_INFINITY }
      else { f64::NAN };
  (ratio <= 0.25, slot > 0 && sp >= 100)
  ```
  `slot>=6` 仍 `(false,false)`；绿条件不变。
- 单测 `rat_visibility_matches_sub_46e940_thresholds_and_slot0_rule` 更新：`(slot2,30000,0) → (false,false)`（+inf 不红）；新增 `(slot2,0,0) → (false,false)`（NaN 不红）；其余 0.25/0.25014/0.5/阵亡 hp0,maxhp>0/SP99/100/槽0/槽6/低血+满SP 断言不变。
- 修正 docs/209 §1 中“`max_hp<=0` 比值按 0 → 显示”的错误描述；docs/209 作为历史记录保留，以本文为准。

## 2. 真机回归与新哈希（最终 release exe 2026-12-20 22:25:50，9,722,880 B，SHA256 `76D03C5F6B59A9F1FC292AFFF16AA46FBF9AE66D39812C55D1C1D440923EF4AA`）

- 代码 `40bb61c`（`51b6b92` 之后仅此 hud.rs 判定修正）；台账见 `git log`（基线 `40bb61c`，behavior_evidence 21 passed）。
- 只有 `hpstates` / `hpstateshover` 两路线的 after_command 与 verdict 改变（这两路线 debug 把 MU102 的 max_hp 置 0 → `_2B` 槽；此前该槽被红闪误叠，现在只保留 `_2B` 深蓝底色）：
  - hpstates：02 `75C99ADA99765CCF → A49E53A2292EDF62`；04 `E26C335643820588 → DCF9A136262840FE`；01 `3FCE…`、03 `AE80…`、05 `4357…` 不变。
  - hpstateshover：02 `50114654BD4A7124 → 676FE201423C6168`；04 `5E3A78A0290580A5 → D46600655BAA7B1C`；01/03/05 不变。
  - 其余 8 路线（default/beam/lowfuel/hoverslot/collapse/collapseexpand/collapseaway/cambutton/cambuttontwice/ratgreen 中全部 max_hp>0）哈希全部不变。
- `check_slg_hud.py`：更新上述 4 哈希后 **102 断言 / 10 路线全过**；`check_slg_gate.py` **8/8 PASS**（真机 beam 39/39、HUD 102、behavior 21、input_audit、hud_fade_unit 1、hud_unit 8、rat_clock_unit 1、third_direction）；`rat_visibility_matches` 单测通过。
- 说明：本轮未重跑全量 `cargo test -p desktop --bin desktop`（上次全量 1620 passed 在 `51b6b92`；本次只改一处判定+一条断言，门禁内 hud_unit 8 与 rat_clock_unit 1 已覆盖相关模块）。

## 3. 诚实限制与剩余（同 docs/212）

- 该修正依据伪 C 的 double 语义；原版若对 `max_hp=0` 有额外保护而走不同分支，仍需反汇编确证（现有伪 C 即 `r = hp/max_hp` double 比较）。
- `CGRat::Show/Update` 循环/重置语义未证实（全局 raw-dt 时钟/tick%50 循环假设已被 docs/210 测试锁定）；SP 回充运行期常量不可静态确证，未实现；仍未接 pgcbt03..07 其余动作、雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor、B 禁用态、按钮音效、pgsrc30.rat；M2 再开火/三标志/最后攻击者/槽1目标细节/射界/提前量/朝向/真实光束特效/AI/移动/任务；3D 背景行星/CFlare/ob41/ob01/hk/星空。Goal 保持 active。
