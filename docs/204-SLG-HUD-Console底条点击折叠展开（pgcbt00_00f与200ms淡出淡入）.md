# docs/204 SLG 真实 HUD 第六轮：Console 底条点击折叠/展开（`pgcbt00/00f`、`pgcbt01f`、200ms 淡出/淡入、0.25s 换条）

> 2026-12-20（Round 20）。按 docs/203 子代理取证并回读伪 C `sub_45B290` L63459-63764 / L63906-64304，接入底部细条点击折叠：展开态点 `pgcbt01` → 控制台（base+按钮+手柄）200ms 淡出，0.25s 后换折叠底条 `pgcbt00`、其余控制台项关闭；折叠态点 `pgcbt00` → `pgcbase` 等 200ms 重开淡入、底条换回 `pgcbt01`。只折叠 HUD 控制台，不触发 M1 开打、不解除等待冻结；M2 规则无改动。

## 1. 取证要点（回读伪 C；与本实现对应）

- `sub_45B290` 对象映射（docs/185 §2.1）：控制台项初始对象 `948=pgcbase`、`952/956` 为底条对象（初始 `pgcbt01`/`pgcbt01f`），`960..1040` 为 `pgcbt02..07`、`pgcpad0/1` 及其 f/L/B 变体。
- **展开→折叠**（`this+1176 != 0`，L63940-64001）：对 `pgcbase`(948) 与可见的 960..1040 调 `SetEffect(2,200)` 淡出；**不含底条 952/956**；`+1228=0.25f`（L63987 `1048576000`）。计时在 `sub_45B290` 开头（L63621-63664）：`+1228 -= dt`，≤0 时 CloseGObj 948..1040（含 952/956），然后 L63747-63762：`+1176` 翻转=0（折叠），用 CMem `+530/+791` 重开 `952/956` = **`pgcbt00`/`pgcbt00f`**（206×8@(217,472)，prio33024/33026）。
- **折叠→展开**（`+1176==0`，L64002-64304）：先重开 `pgcbase`(948) 并 `SetEffect(1,200)` 两次（L64011/14）；`+1176` 翻转=1；关闭 `pgcbt00`；L64148-64157 重开 `952/956` = **`pgcbt01`/`pgcbt01f`**（204×7@(218,473)，prio33024/33026）；再重开所有控制台项，对其中 8 个常态可见项调 `SetEffect(1,200)`（L64267-64290）；**底条 952/956 不在淡入列表**（立即全亮）。
- **悬停**：底条对象与鼠标命中关系在 L63906-63924（`PtCanClick` == this+952/956 → 显示 f 对象 956、隐藏常态 952；否则相反）；`this+1288` 记录是否悬停底条。折叠态同样用 `pgcbt00/00f` 这一对，悬停切 `pgcbt00f`。
- **输入**：`+1228>0` 的淡出计时中函数直接 `goto LABEL_461`（L63621-63665），不处理按钮输入；底条点击只在展开/折叠静息态触发切换（L63940/L64002）；HUD 只隐藏自己的对象，不改全局输入。

## 2. Rust 实现

- `hud.rs`：`SlgHud` 新增三张真 T32：
  - `bar_expanded_f = pgcbt01f`（Console #6，204×7@(218,473) prio33026）；
  - `bar_collapsed = pgcbt00`（#3，206×8@(217,472) prio33024）；
  - `bar_collapsed_f = pgcbt00f`（#4，同尺寸布局 prio33026）。
  - 三者不进 `hover`/`console` 计数（仍 14 / 10）；缺失/错误记 warnings；`real_slgf32_first_frame_textures_load` 追加名称/布局/prio 断言。
- `scene.rs`：
  - `HUD_COLLAPSE_FADE_MS=200`、`HUD_COLLAPSE_SWITCH_MS=250`；`HudConsoleMode { Open, Collapsing{elapsed_ms}, Collapsed, Expanding{elapsed_ms} }`；`SlgScene.hud_console_mode` 初始 `Open`。
  - `tick()` 在等待冻结 return 前调用 `advance_hud_console(dt)`（渲染时钟，不乘倍速）：Collapsing 累计 raw ms，到 250ms → Collapsed；Expanding 每 tick `+= min(dt_ms,17)`（同 `SetEffect(1,200)`），满 200ms → Open；Open/Collapsed 不变。
  - `hud_console_click(x,y)`（由 `InputEvent::Click{x,y}` 在 M1 开打前调用）：Open/Expanding 命中 `pgcbt01/01f` 矩形 (218..422,473..480) → `Collapsing{0}`；Collapsed 命中 `pgcbt00/00f` 矩形 (217..423,472..480) → `Expanding{0}`；Collapsing 中底条点击被吞且不重置计时（原版 +1228>0 早退）；底条外 Click 仍按 M1 占位开打。折叠/展开日志 `[HUD-折叠] …（sub_45B290 L63940/L63621 或 L64002/L64148）`，并 push_log。
  - `hud_console_items_alpha()`：Collapsing=1-elapsed/200、Expanding=elapsed/200，其余 1；`hud_console_mode()` getter。
- `render.rs`：
  - Collapsed：**只**绘制 `pgcbt00`（命中鼠标时 `pgcbt00f`）；`pgcbase`、`pgcbt01..07`、`pgcpad0/1` 全不画/不命中；时间/左列图标/pguem/pgusel/M1 护栏等其它 HUD 不变（与原版只 CloseGObj 948..1040 一致）。
  - Open：与原实现完全一致（开场 `pgcbase`/`pgcbt01` 按 `hud_fade_elapsed_ms` 200ms 淡入）；`state_tex` 增加 `bar_expanded_f`/`bar_collapsed_f`，展开底条悬停显示 `pgcbt01f`、折叠底条悬停显示 `pgcbt00f`。
  - Collapsing/Expanding：仅控制台项 `pgcbase`、`pgcbt02..07(f)`、`pgcpad0/1(f/L)` 乘 `hud_console_items_alpha()`；底条 `pgcbt01/00` 全亮；时间/左列图标/pguem/pgusel 等非控制台层不受影响（修复初版误把时间/图标一起淡出的问题，见 `5813181`）。
- `debug/slg.rs`：新增 `--cam-script collapse`（frame3 `PointerMove(320,476)`+`Click(320,476)` 折叠）与 `collapseexpand`（frame3 折叠；frame24 再 `Click(320,476)` 点折叠底条重开）；`debug/mod.rs` usage 更新；`behavior_evidence` 登记 5 个新 debug 输入站点，并把旧 `SlgScene::handle` Click 条目更新到新行号（1663）与 docs/204 语义。

## 3. 测试

- 新增 `hud_console_bottom_bar_click_collapses_fades_then_expands_without_issuing_attack`（真资产 0111）：
  - 展开态 Click(300,476) → `Collapsing{0}`、仍 `awaiting_order`；6 tick≈100ms → elapsed≈100、alpha≈0.5；淡出中再点底条不重置；再 9 tick（共 15 tick≈250ms）→ `Collapsed`、frame 仍 0、未开打。
  - Collapsed Click → `Expanding{0}`；6 tick→elapsed≈100、alpha≈0.5；再 6 tick→`Open`；全程 awaiting。
  - 底条外 Click(100,100) → `awaiting_order=false`（M1 开打仍生效），模式 Open。
  - 日志校验两条 `[HUD-折叠]` 原文。
- `cargo test -p desktop --bin desktop` → **1613 passed / 0 failed / 10 ignored**（59.40s）；`rt-gfx` 176+4 passed；`behavior_evidence` 21 passed（基线 `5813181`）；`check_slg_gate.py` **6/6 PASS**（exit 0）。
- `check_slg_hud.py` 扩为 **6 条路线**（lowfuel/hoverslot/hpstates/hpstateshover/collapse/collapseexpand）→ **58 通过 / 0 失败**；`check_slg_m2_beam.py` **39/39** 不变（beam/default/0121 基线未变 → 新 HUD 折叠逻辑对默认局零回归）。

## 4. 真机验收（最终 release exe 2026-12-20 20:41:23，9,684,992 B，SHA256 `ADCC18B6112898551C18AFB5FB7073E486B2ABE7AEA9933945B64B1396A1BA53`）

- 提交：代码 `3746b79`（主体）→ `5813181`（淡出只乘控制台项修复）；台账 `9a3939f`（基线 `5813181`，21 passed）；build_release 确认 exe 比 `5813181` 新。
- 两个新路线均默认 0111 `--auto confirm --expect advance`，**exit 0，PASS Advance frames=857 shots=5**，`code=1 @t=13.51s frame=818 → 0.6s 收尾`（与默认局相同 → frame3 点底条没有提前开打，战斗仍由 frame4 auto confirm 启动）；日志 `_tmp/slg_sandbox_collapse.log` / `_tmp/slg_sandbox_collapseexpand.log`，截图 `_tmp/slg_shots_collapse/`、`_tmp/slg_shots_collapseexpand/`。

| 路线 | 截图 | 新哈希（前16） | 与默认 0111（`638E9B63…` mid 等）PIL 差异 bbox | 已目视（`read_image` 放大裁切 `_tmp/hud_*_console.png`） |
|---|---|---|---|---|
| collapse | 01_waiting | `69DA8DD12A3CBE30` | None | 与默认一致 |
| collapse | 02_after_command | `EB72719AC042775A` | **(217,433,423,480)** 仅控制台矩形 | `_tmp/hud_collapse02_console.png`：控制台整体半透明（~42%），底条 **`pgcbt01f` 粉色全亮**（鼠标在 320,476 悬停）；时间/左列图标正常 |
| collapse | 03_mid | `3A8624BD716A3084` | **(217,433,423,480)** 整个控制台区域 | `_tmp/hud_collapse03_console.png`：console/base/按钮/手柄全消失，仅底条 **`pgcbt00f`（206×8 粉色条+白箭头）**；上方区域为空 |
| collapse | 04_verdict / 05_finished | `B6FE6ED35DCBDC86` | **(217,433,423,480)** | `_tmp/hud_collapse04_console.png`：冻结/收尾后仍只有 `pgcbt00f`（折叠态保持） |
| collapseexpand | 01_waiting | `69DA8DD12A3CBE30` | None | 同默认 |
| collapseexpand | 02_after_command | `EB72719AC042775A`（同 collapse） | **(217,433,423,480)** | 同 collapse：淡出中（此时第二击还未到 frame24） |
| collapseexpand | 03_mid | `05798554B9581E67` | **(218,473,422,480)** 仅底条 | `_tmp/hud_expand03_console.png`：frame24 点击 `pgcbt00` 后重开，**完整控制台恢复**（与默认 mid 像素相同，唯一差异是底条仍悬停 → `pgcbt01f` 粉色） |
| collapseexpand | 04_verdict / 05_finished | `5C85A7DC5139EDC7` | **(218,473,422,480)** 仅底条 | 收尾时控制台保持展开；仅底条 f 态与默认不同 |
| collapse vs collapseexpand | 02 | 同哈希 | None | 第二击 frame24 前两者相同 |
| collapse vs collapseexpand | 03/04/05 | 不同 | **(217,433,423,480)** | 折叠只剩底条 vs 重开完整 console |

- 说明：真机截图里鼠标停在点击坐标 (320,476)，所以折叠显示的是悬停态 `pgcbt00f`（粉色），未悬停的普通 `pgcbt00` 路径由同一渲染分支与单测/贴图布局断言覆盖；实际鼠标移开即显示普通 `pgcbt00`。
- 默认/旧路线零回归：`check_slg_m2_beam.py` 39/39 全过（beam 02 `1B9F67169AE8C526`、03 `F511D3F57F464CDD`、04/05 `2FC6A48B343F0333`；默认 0111 02 `C9DBC1530CF58074`、03 `638E9B633DEDB161`、04/05 `2ECD71F1E01FEAE5`；0121 全部不变）；`check_slg_hud.py` 前 4 路线旧哈希全过。

## 5. 边界与剩余

- 本轮只接底条“展开↔折叠”视觉/点击；**未接**其它按钮 `pgcbt02..07`/手柄的点击动作语义（仍只悬停 f/L 视觉与手柄拖动）、B 禁用态（docs/203：缺相机 d/边界球/任务态，不做）、折叠时其它对象（时间/左列）在原版也不隐藏（保持）。
- 简化点（与伪 C 可能有的细微差异）：原版淡出各对象单独 `SetEffect(2,200)`，本实现用统一 `elapsed/200` 线性 alpha 乘在控制台项源 alpha 上；展开淡入原版只对 base + 8 个常态项 `SetEffect(1,200)`（底条立即全亮），本实现对所有非底条控制台项统一淡入（这些项默认可见集合同为那 8 个）；原版展开时 `pgcbt02f` 等焦点态/`L` 态也算控制台项，本实现若此时悬停/拖动会同样随整体 alpha 淡入；淡出计时用 raw ms（原版 `+1228` 减 dt；`SetEffect` 200ms 内部每 tick 封顶 17ms，在 60fps 下一致）；原版 `sub_45B290` 还含 `PtCanClick`/音效等，本轮只实现显隐/alpha/底条点击切换，未播音效。
- 仍未接（p3f pending）：PrimeObj 真实 HP 细条、`pgured/pgumax` `.rat`、按钮点击动作、B 禁用态；雷达/消息窗/UnitStatus/BossMarker/整屏页/Cursor。p3g active：SP 回充/再开火/三标志/最后攻击者、槽1目标细节、射界/提前量/朝向、真实光束对象/轨迹/特效、AI/移动/任务；0x1001/0x1004 已证不可按武器做；p3d 3D 背景同前。
- 提交：`3746b79` → `5813181` → 台账 `9a3939f` → docs/204 + `tools/verify/check_slg_hud.py` 更新（后续 commit）；已推送 `origin/main`。最终 exe 为 `5813181` 构建的 20:41:23 版本。
