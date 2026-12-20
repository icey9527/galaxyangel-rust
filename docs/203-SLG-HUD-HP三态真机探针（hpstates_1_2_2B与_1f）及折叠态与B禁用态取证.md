# docs/203 SLG HUD HP 三态真机探针 `hpstates`/`hpstateshover`（`_1/_2/_2B` + `_1f`）+ `pgcbt00` 折叠态与 B 禁用态取证（本轮不做 B）

> 2026-12-20（Round 19）。本轮在 docs/202 HP 图标三态基础上新增两个 debug 相机脚本，用真实 release 窗口直接看到 **`_1` 中血黄、`_2` 低血红、`_2B` 深蓝、`_1f` 黄白悬停**（此前正常局只自然出现 `_0/_1/_2`，`_2B` 与 `_1f` 仅单测/推断）。另记录子代理对 `pgcbt00` 折叠态与 `pgcbt04B/05B/pgcpad0B` 的只读取证：折叠态可做（下一轮候选），B 禁用态依赖未接的相机距离/边界球/任务态，**本轮不做**。无 M2 规则改动。

## 1. 新增 debug 探针（仅 `debug-tools`，不改真实战斗/默认局）

- `scene.rs::debug_hp_states()`：按真表初值改 HUD 字段并日志明示：
  - MU100 HP `7000→5600`（80%，等待态 `_0`；开打后 EF 占位首击约 -1/3 最大 HP，把它打入 `0.25<r≤0.5` → **`_1` 中血，黄/金框**）。
  - MU101 HP `5000→500`（10% → **`_2` 低血，红/粉**）。
  - MU102 `max_hp 12000→0`、当前 HP 12000 保留、`alive` 不变 → `hp_icon_state(12000,0)=3` → **`_2B` 失效，深蓝**。
  - 其他 AW（MU103..105）仍满血 `_0` 青蓝。
  - 注：40% 初版在 after_command 前已被占位首击打到 <0.25（实测显示 `_2`），故调为 80%，让「受击首击后」正好落 `_1`；这是为真机取证调参，不是原版数值。
- `debug/slg.rs` 新增 `--cam-script hpstates`（0 个 Pointer 事件，仅改字段）与 `hpstateshover`（同上 + `PointerMove{x:25,y:305}` 悬停占用槽0 MU100）；`debug/mod.rs` usage 与错误提示已列两脚本。
- `behavior_evidence`：新增 debug/slg.rs PointerMove 站点登记（仅 debug-tools 自测工具）；台账基线随代码提交更新（`c795676`，21 passed）。
- 单测：`debug_hp_states_maps_mid_low_broken_for_shortcut_icons`（真资产 0111）：断言 MU100 `(5600,7000)`、MU101 `(500,5000)`、MU102 `(12000,0)` 且 alive、`hp_icon_state` 初始 0/2/3、MU103 仍 `_0`，以及三条 `[HUD-调试]` 日志原文。

## 2. 真机验收（最终 release exe 2026-12-20 20:18:51，9,690,112 B，SHA256 `0F3F180340F168957EC1F67A1C80A7B5684613592D0DABF3504E74A559BFF8A5`）

- 代码提交：`abaf6fa`（探针主体）→ `c795676`（MU100 80% 调参）；台账 `e24c568`（基线 `c795676`，21 passed）；`build_release.ps1` 确认 exe 比 `c795676` 新。
- 全量 `cargo test -p desktop --bin desktop` → **1612 passed / 0 failed / 10 ignored**（44.73s）；`rt-gfx` 176+4 passed；`check_slg_gate.py` 6 阶段 **6/6 PASS**（exit 0）。
- 自测脚本 `check_slg_hud.py` 扩为 4 条路线（lowfuel / hoverslot / hpstates / hpstateshover）→ **38 通过 / 0 失败**；`check_slg_m2_beam.py` 仍 **39/39**（beam/default/0121 基线不变，证明新增 debug 字段改动零回归）。
- 两个新路线实跑（默认 0111 `--auto confirm --expect advance`）：均 **exit 0，PASS Advance frames=407 shots=5**，`code=1 @t=6.01s frame=368 → 0.6s 收尾`；`shots=5`（waiting/after_command/mid/verdict/finished）。日志 `_tmp/slg_sandbox_hpstates.log` / `_tmp/slg_sandbox_hpstateshover.log`，截图 `_tmp/slg_shots_hpstates/`、`_tmp/slg_shots_hpstateshover/`。

| 路线 | 截图 | 哈希（sha256 前16） | 目视结果（已 `read_image` 放大图） |
|---|---|---|---|
| hpstates | 01_waiting | `69DA8DD12A3CBE30` | debug 在 frame3 才生效，waiting 与默认一致 |
| hpstates | 02_after_command | `9175C4213DF3AECF` | `_tmp/hud_hpstates_col.png`：槽0 **黄/金 `_1`**、槽1 **红/粉 `_2`**、槽2 **深蓝 `_2B`**、槽3..5 青蓝 `_0` |
| hpstates | 03_mid | `80E0ED99FE1B423E` | 同上三态/正常态持续（随后战斗推进按真实占位扣血） |
| hpstates | 04_verdict / 05_finished | `199306AC82C29E73` | code=1（勝）收尾，冻结画面 |
| hpstateshover | 01_waiting | `69DA8DD12A3CBE30` | 同上 |
| hpstateshover | 02_after_command | `156123C13759B10E` | `_tmp/hud_hpstateshover_col.png`：槽0 **黄/白 `_1f` + 右侧白指针 `pgusel`（x42..52）**；槽1 红 `_2`、槽2 深蓝 `_2B`、槽3..5 青蓝 `_0` |
| hpstateshover | 03_mid | `4E2A431CA764B00E` | 同上（mid 仍悬停 `_1f`+pgusel） |
| hpstateshover | 04_verdict / 05_finished | `AAFC3F7A2A0ABC23` | 冻结后 pgusel 消失、槽0 仍 `_1f` 黄白；其余同 hpstates |
| hpstateshover vs hpstates | 02/03_mid 差异 bbox | PIL `ImageChops` | **(16,291,52,317)** = `_1f` 图标（16..41）+ pgusel（42..52） |
| hpstateshover vs hpstates | 04/05 差异 bbox | 同上 | **(16,291,42,317)** = 仅 `_1f` 图标；指针冻结后隐藏，与 docs/198/202 行为一致 |

- 旧路线均未受影响：`check_slg_m2_beam.py` 39/39 全过（beam 02 `1B9F67169AE8C526`、03 `F511D3F57F464CDD`、04/05 `2FC6A48B343F0333`；默认 0111 03 `638E9B633DEDB161`、04/05 `2ECD71F1E01FEAE5`；0121 全不变）；`check_slg_hud.py` 的 lowfuel 18 项与 hoverslot 项全部通过（旧 02 等哈希不变）。
- 说明：`_2B` 是「解析失败/失效」态；本探针用 `max_hp=0` 在真机触发（对象仍在表、alive 不变），因此**不是**原版对象解析失败的逐指令复现，只验证同映射的渲染结果。

## 3. 取证结论：`pgcbt00` 折叠态（下一轮候选）与 B 禁用态（本轮不做）

- **折叠态**（子代理 hud-collapse，只读核对伪 C）：
  - `sub_45B290` L63459：命中矩形 `952/956`；展开时 `pgcbt01` @(218,473) 204×7；折叠时 `pgcbt00` @(217,472) 206×8，prio33024。
  - 单击 = 同一对象 press/release（`45D4A0/4F0`，L63616），无双击；展开点击 → L63940 淡出 200ms，`+1228` 到期 L63621 关闭 `948..1040`（base/01..07/f/pad），**仅留 `00/00f`**；折叠点击条 → L64002 重开淡入。
  - 仅 HUD：隐藏项失去命中，不改全局输入。→ 不依赖相机/任务态，**可作为下一轮真实 HUD 候选**（需新增 `pgcbt00` 真实贴图、点击命中、200ms 淡出状态机、隐藏其余控制台图、冻结/空闲条件，并与现有 hover/press/pgusel 交互协调）。
- **B 禁用态**：
  - `pgcbt04B`(#27)：`d = cam[144]`；`(ctx[7816] ? 30000.1 : 3.1*R) > d`，`R`=目标边界球半径（无效 40）（L44682/L64387）。
  - `pgcbt05B`(#26)：`d > 129999`（L64438）。
  - `pgcpad0B`(#25)：常态 `S && !ctx[8872]`，`S`=选柄有效且 `∀(+80>0 目标: +1408==0)`（L63766）。
  - M1 缺少上述 d/cam2/边界球/任务态，**无法忠实映射，三 B 不做**；不能为出图硬造条件。

## 4. 边界与提交

- 本轮交付：debug 探针 + 真机四态/悬停证据 + 自测脚本 38 断言 + 折叠态/B 态取证；release exe 更新为 `c795676` 构建的 20:18:51 版；M2/HUD 渲染主逻辑（docs/202）未改。
- 仍未接（p3f pending）：`pgcbt00` 折叠态（下轮候选）、B 禁用态（不做，缺状态）、PrimeObj 真实 HP 细条、`pgured/pgumax` `.rat`；雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor。p3g active：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；0x1001/0x1004 已证不可按武器做。
- 提交：`abaf6fa` → `c795676` → 台账 `e24c568` → docs/203 + `tools/verify/check_slg_hud.py` 更新（后续 commit）；已推送 `origin/main`。
