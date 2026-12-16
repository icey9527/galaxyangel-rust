# 123 — Backlog 回跳判据收口：当前页不红/不点、读档后新页按「读档那套」落位

> 轮次：`fix-backlog-rewind-gate`（基线 **HEAD = `12ff9c8`**；共享 task `p10-rewind-gate`）。
> 用户反馈（2026-12-16 23:20，截图 642×519）：Backlog 最底页「这么一想，就浑身紧张呀～……」
> **整段红底 + 红字，但点它不能跳**。
>
> > 「为什么有时候判定还是会这样，还有跳转的判定，有时候点不了跳转，
> >  那既然点不了，让它颜色变成不一样的呀，就**当前所在的句子点不了，你就不让它变成红色的**；
> >  反正这个回调，你好好认真研究，感觉也可以用通用代码，比如说**用读档的**」
>
> ⚠ Backlog 回跳是 **enhancement**（原版没有回跳，docs/100、docs/111）：原版「怎样」不用考；
> 但配色（`choice::SELECTED_COLOR_INDEX` 的 `\c(4)` + 程序化圆角红底）与命中约定
> （悬停 = 字 ∪ 红底，docs/111；点击 = 仅字）原样保留。
>
> 按铁律本轮**没有启动任何游戏进程**、**没有 commit/push**、**没有改 `behavior_evidence.rs`**；
> 新逆向符号：**无**（全是增强功能的既有状态；未动 `rt-vm`，只用了读档已在用的
> `Vm::start_at_line` / `AdvDriver::current_line()`）。

## 1. 一句话结论

1. **A**：「有时候点不了」不止一种，已逐类复现/钉住：
   ① **当前页 = 最新快照**（截图那一类：悬停/点它弹框后重放到同一页，画面不变）；
   ② **读档恢复出来的 100 行历史**（`restore_saved` 清空快照 ⇒ 无快照，修前静默 return，却照样红）；
   ③ **回绕淘汰的旧页**（`at_or_before` 找不到更早快照 ⇒ 同为无快照）；
   ④ **读档后的新页**（`page_ordinal` 从我方读档点 0 数起，旧 `rewind_to` 却从场景起点重放数 `NextLine`
   ⇒ 落到场景第 1/2 页或超限失败，docs/120 §7.2 遗留）；
   ⑤ 状态不一致：`selected_row`/`kb_page` 回退路径不看可跳性，以及键盘起点本来落在当前页。
2. **B**：新增**唯一定义** `Backlog::rewind_gate(ordinal) -> RewindGate`
   （`Allow / NoSnapshot / CurrentPage / NoReplayBase`，`backlog.rs:214 / :738`）；
   场景层唯一入口 `AdvScene::backlog_rewind_verdict(row)`（`mod.rs:4847`）。
   悬停高亮、文字选中色、悬停音、`hover_page`、点击、回车、`open_rewind_dialog`、`apply_rewind`
   **全部只认它**。不可跳的段/行：**完全无变化（普通文字色）** —— 不画红底、不染 `\c(4)`、
   不写 `hover_page`、不响悬停音、键盘光标跳过；点/回车不弹框且**打印一行原因**（三种）。
3. **C**：**做了统一**。`PageSnapshot` 新增 `resume_line: Option<usize>`（拍快照时
   `AdvDriver::current_line()`）；`rewind_to` 有续播行时**不再从场景起点重放**，改走读档同一条路：
   恢复变量表 / 随机种子 → `Vm::start_at_line(场景, 行)` 直接停到下一句 → 快照 `state` 整体覆盖。
   于是**读档后恢复页（page_ordinal=0）与新页（page_ordinal=1…）都能正确回跳**（真档 ga01 实测）。
   没有续播行的旧式快照仍留「从场景起点重放」后备路径，但**被闸门判 `NoReplayBase` 不可点**。

---

## 2. A —— 「有时候点不了跳转」逐类

「能不能跳」的修前逻辑是两套拼起来的：
`open_rewind_dialog` 只判 `page_snapshot_at_or_before(ordinal).is_some()`；`apply_rewind` →
`driver.rewind_to` 再按 `page_ordinal` 重整一遍；**视觉（悬停/选中红）完全不判**。

| # | 情况 | 修前会发生什么 | 修后判据 | 修后行为 | 证据（测试） |
|---|---|---|---|---|---|
| 1 | **当前页**（画面上正在显示的页 = **最新一条快照**） | `at_or_before` 拿到最新快照 ⇒ 弹框；确认 `rewind_to` 重放到同一页 ⇒ **画面不变**（用户说「点不了」）；且悬停整段红底 + 红字 | `CurrentPage` | 不红（无红底 / 无 `\c(4)`）、不写 `hover_page`、不响悬停音、点击不选中不弹框、回车不弹框；日志「这是当前正在显示的页（最新快照），回跳过去画面不会变」 | `modes::adv::tests::screenshot_current_page_is_not_red_and_not_clickable`（截图复现）；`modes::adv::backlog::rewind_tests::rewind_gate_is_the_single_predicate_for_all_four_verdicts` |
| 2 | **读档恢复出来的历史行**（`Backlog::restore_saved` 恢复 var1 的 100 槽文本、`snapshots.clear()`） | `at_or_before` → `None` ⇒ `open_rewind_dialog` 打印后**静默 return**（不弹框），悬停仍是整段红底红字 | `NoSnapshot` | 不红、不可悬停、点击/回车不弹框；日志「没有可用的页快照（读档恢复出来的历史行没有快照…）」 | `modes::adv::load_backlog_restore_tests::real_save_after_load_new_pages_rewind_by_resume_line_not_page_ordinal`（ga01 真档 `rewind_gate(0)/(99)==NoSnapshot`）；`rewind_gate_is_the_single_predicate_for_all_four_verdicts`（仅文本的 Backlog） |
| 3 | **回绕淘汰的旧页**（`RING` 满） | 与 #2 同一出口：`at_or_before` 找不到 ⇒ `None`；更早的快照也已被淘汰，不会「拿到更早的一页」 | `NoSnapshot` | 同 #2 | 归并进 #2（见下「为什么没有单独复现」） |
| 4 | **读档后的新页**（恢复页被记成 `page_ordinal=0`，后一页 `=1`…） | 快照里没有 VM 位置；`rewind_to` 从**场景起点** `start(scene)` 重放并数 `NextLine` 到 `page_ordinal` ⇒ 读档落在场景中段时，回跳会落到**该场景第 1/2 页（错误页）**或「重放 N 步仍未到第 M 页」报错（docs/120 §7.2） | 修后 `resume_line` 有值 ⇒ `Allow`（不再看 `page_ordinal`） | 直接 `start_at_line` 落位：恢复页回到恢复页、读档后新页回到新页，继续读还是原来的下一页 | `modes::adv::load_backlog_restore_tests::real_save_after_load_new_pages_rewind_by_resume_line_not_page_ordinal`（真档 ga01）；`adv_driver::rewind_tests::rewind_to_uses_recorded_resume_line_like_load_not_replayed_page_ordinal`（合成 3 页，模拟 `start_at_line` 读档点） |
| 5a | **`selected_row` / `kb_page` 回退路径** | `hover_page=None` 时 `backlog_highlight_rows` 走 `rewind.selected_row()`，**不看可跳性** ⇒ 选中不可跳行（当前页 / 无快照）照样红 | `backlog_rewind_verdict(row)` | 不可跳 ⇒ `highlight_rows()=None` ⇒ 红底与文字选中色一起消失 | `screenshot_current_page_is_not_red_and_not_clickable` 第 ⑥ 段（直接 `rewind.select(16,17)` 强制注入当前页选中行）；变异 M3 |
| 5b | **键盘起点 = 当前页最新一句**（`arm_at_newest(&blank_rows)`） | 第一次 ↑ 选中当前页那一句：若只改视觉会「按了键没反应」；若不放闸又会点亮不可跳的行 | `backlog_skip_rows()`（空槽 ∪ 不可回跳行） | 起点 = **最新的可回跳有字行**（如截图场景是段 3 末项 13，而不是当前页 16）；↑/↓ 永远不落在不可跳行上 | `opening_the_backlog_leaves_no_selection_and_arms_the_newest_rewindable_line`；`backlog_has_no_highlight_on_open_and_the_first_arrow_lights_the_newest_line`（改用 skip 表）；`rewind_tests::keyboard_moves_selection_and_keeps_paging_keys` |
| 5c | **`hover_page` 悬停到了某段但只认「候选」不认「可跳」** | `backlog_hover_page` 命中几何就 `Some(page)` ⇒ 写 `hover_page`、响悬停音、整段红 | 先几何命中，再 `backlog_page_rewindable(page)` | 当前页/无快照/缺基准：悬停几何命中但返回 `None`（**与「没有悬停」同一表现**） | `screenshot_current_page_is_not_red_and_not_clickable`（字上、名字右侧红底内都 `None`）；变异 M2 |

**为什么 #3 没有单独构造复现**：快照环与文本环容量都是 `RING = 100`；`push_page` 每页至少
`1 行正文 + 1 个页尾空槽 = 2 行`，一屏文本环最多容 50 页 ⇒ **正常推入路径快照不会先于文本被淘汰**。
所以「回绕淘汰」在当前容量安排下与「无快照」是同一可观测类（`at_or_before` 返回 `None`）；
`rewind_gate` 的 `NoSnapshot` 分支同时覆盖两者，`RewindGate::describe` 也把两种原因一起写出。
即使将来页结构变小导致先淘汰快照，`at_or_before` 也只会返回 `None`（更早快照已不在），不会错取旧页。

**按设计保留、不算本次 bug 的一条**：点击仍只认「字的范围」（docs/111 R4），点在红底的
行尾空白/圆角外不弹框、不选中。悬停仍 = 字 ∪ 该段红底（只对可回跳的段生效）。

**「静默失败」已消掉**：`open_rewind_dialog` 从 `()` 改为 `-> bool`；点击 / `Confirm` /
`apply_rewind` 三处拒绝都会打印 `[Backlog] …不能回跳：{原因}`（`apply_rewind` 用 `eprintln!`），
原因由 `RewindGate::describe()` 给出（`backlog.rs:232`）。

---

## 3. B —— 单一判据与配色

### 3.1 判据（唯一真值）

```rust
// apps/desktop/src/modes/adv/backlog.rs
pub(crate) enum RewindGate { Allow, NoSnapshot, CurrentPage, NoReplayBase } // :214
impl Backlog {
    fn snapshot_index_at_or_before(&self, ordinal: u64) -> Option<usize>;      // :713
    pub(crate) fn page_snapshot_at_or_before(&self, ordinal: u64) -> Option<&PageSnapshot>; // :707
    pub(crate) fn rewind_gate(&self, ordinal: u64) -> RewindGate {             // :738
        let Some(idx) = self.snapshot_index_at_or_before(ordinal) else { return NoSnapshot };
        if idx + 1 == self.snapshots.len() { return CurrentPage }              // 最新快照 = 当前页
        if !self.snapshots[idx].has_rewind_base() { return NoReplayBase }      // 场景 + resume_line
        Allow
    }
}
```

`PageSnapshot::has_rewind_base()`（`adv_driver.rs:978`）= `scene_id` 非空 **且** `resume_line.is_some()`。

场景层唯一入口（`apps/desktop/src/modes/adv/mod.rs`）：

| 函数 | 行 | 作用 |
|---|---|---|
| `AdvScene::backlog_rewind_verdict(row)` | :4847 | 可见行号 → 绝对序号 → `Backlog::rewind_gate`；**所有消费方都调它** |
| `AdvScene::backlog_page_rewindable(page)` | :4860 | 可见段号 → 段首项 → 同上 |
| `AdvScene::backlog_skip_rows()` | :4874 | `blank_rows` ∪ 不可回跳行 = 键盘光标要跳过的表 |

消费点（全部走上面三个 / `Backlog::rewind_gate`）：

| 消费点 | 行 | 闸门 |
|---|---|---|
| `open_backlog` 的 `arm_at_newest` | :4634 | `backlog_skip_rows()` ⇒ 起点 = 最新可回跳行 |
| `backlog_hover_page` 文字命中 | :4953 | `backlog_page_rewindable(page).then_some(page)` |
| `backlog_hover_page` 红底命中循环 | :4959 | `if !backlog_page_rewindable(page) { continue; }` |
| `backlog_highlight_rows` 悬停分支 | :5054 | 段不可回跳 ⇒ `None` |
| `backlog_highlight_rows` 选中行 / `kb_page` 回退 | :5063 | `backlog_rewind_verdict(row).is_err()` ⇒ `None` |
| `backlog_bar_rects`（红底）、`backlog_text_canvas`（`\c(4)` 选中色） | :5117 / :6900 | **只消费** `backlog_highlight_rows()`（不另写判据） |
| `handle_backlog_rewind` Click | :5260 | 先 `verdict(item)`；拒绝 ⇒ 不 `select`、不弹框、只打日志 |
| `handle_backlog_rewind` Up/Down | :5299 | `move_selection(±1, &backlog_skip_rows())` |
| `handle_backlog_rewind` Confirm → `open_rewind_dialog` | :5346 | `match backlog_rewind_verdict(row)`；拒绝 ⇒ 不 `request`、打日志、返回 `false` |
| `apply_rewind` | :5452 | 执行前再判一次 `Backlog::rewind_gate`；拒绝 ⇒ `false`、不截断历史、`eprintln!` |

### 3.2 配色定稿（用户二选一：**完全无变化（普通文字色）**）

* **可回跳**（旧页、有快照、有基准）：保持现状 —— 悬停整段／键盘选中单行画程序化圆角红底
  （`x=88, w=472, h=有字行数×24`，`backlog::segment_bar_rects`），该段有字行文本染
  `choice::SELECTED_COLOR_INDEX`（`\c(4)`，`SELECTED_COLOR_INDEX = 4`）。
* **不可回跳**（当前页 / 无快照 / 缺基准）：**完全无变化（普通文字色）**。
  `hover_page=None` ⇒ 不画红底、不染 `\c(4)`、不响悬停音；键盘光标跳过这些行；即使
  `selected_row` 被外部注入到不可跳行，`backlog_highlight_rows` 也返回 `None`。
  即「点不了的就不让它变红，别让玩家以为能点」。
* 悬停音：只在**进入另一个可回跳段**时响一次（`hover_enters_segment` 口径不变，
  输入改为闸门后的 `hover_page`）。
* 悬停范围、点击命中几何、红底几何、缓存键（`TextLayerKey::backlog` 仍含
  `selected_row` / `hover_page`）均未改。

---

## 4. C —— 「用读档那套」统一了什么 / 没统一什么

### 4.1 统一（已做）

读档路径（`AdvSession::start` + `AdvDriver::restore_saved_scene`）的落位是
`var2.pc → Script::line_at_byte → Vm::start_at_line(scene, line)` + 画面状态由 `var1` 覆盖。
回跳现在走**同一条落位公式**：

1. `PageSnapshot` 新增 `pub resume_line: Option<usize>`（`adv_driver.rs:921`）；
   `capture_page_snapshot` 里填 `resume_line: self.current_line()`（`:1985`）。
   `begin_page` 在 `advance()` 交出 `NextLine` 之后拍快照 ⇒ `current_line()` 正是「这一页之后
   要接着跑的那条指令」的行号；读档后恢复页的快照在构造场景时拍，此时 VM 还停在读档 pc ⇒
   `resume_line` = 读档落位行（再快照/再回跳时 `start_at_line(scene, L)` 是幂等的）。
2. `AdvDriver::rewind_to`（`:2045`）：清瞬态 + `set_var` 全量覆盖 + `set_rng_seed` 之后，
   **若有 `resume_line`**（`:2073`）：
   `vm.start_at_line(scene, line)` → `state = snapshot.state.clone()` →
   `awaiting_choice` / `pending_font_color` 覆盖 → 接回音频 → 返回 `page_ordinal + 1`。
   **不 `start(scene)`、不重放、不数 `NextLine`、不看 `page_ordinal`**。
   历史截断、`page_ordinal_in_scene = snapshot.page_ordinal + 1`、`page_scene_seen`、
   `\gCut`、字号、BGM/语音、立绘三槽对账、文字层重挂 —— 全部保持原样（`apply_rewind` 未改这些）。
3. 没有 `resume_line` 的旧式快照仍走后备的「从场景起点重放 `page_ordinal` 页」
   （`rewind_to_unreachable_page_is_an_error` 显式把 `resume_line` 置 `None` 来验这条后备路），
   但 `has_rewind_base()==false` ⇒ 闸门 `NoReplayBase` ⇒ 玩家点不到、也不会从它悬停出红色。

### 4.2 没统一 / 卡点（如实）

1. **仍是行级落位，不是精确 pc**：`Vm::start_at_line` 取「起始行 ≤ line 的最后一条摊平指令」
   （`crates/rt-vm/src/vm.rs:391`）。若同一源码行里有**多条**语句，`rposition` 会停在最后一条；
   这是读档 `var2.pc → line_at_byte → start_at_line` 已有的近似（本仓真实脚本一语句一行，
   测试与真档均整页落位正确）。要精确到指令下标需给 `rt-vm` 加 `start_at_pc`（本轮写入范围不含
   `crates/rt-vm`，且不必为此破现有读档行为）。
2. **调用栈 / `pending_inline` 不还原**：`Vm::start` 与 `start_at_line` 都会清空它们
   （与旧式「从场景起点重放」和读档路径相同）；跨脚本 `:` call 里的页回跳后不保留返回栈。
3. **读档恢复出来的 100 行历史仍不能回跳**：`var1+9496` 只有文本（没有变量表 / 随机种子 /
   页状态 / VM 行）⇒ `restore_saved` 照旧清空快照，闸门 `NoSnapshot`；这是数据缺口不是代码能补的。
   只有读档后**新出现**的页（恢复页 + 后续页）可回跳。
4. **`save_mirror`（`head28`/`blob`/`trailer_records`）回跳不还原**：上一轮既有局限，本轮未动；
   回跳只覆盖 `vm.vars` 与 `rng_seed`（测试钉住 `\Flag`/w 变量/随机种子回到快照）。
5. **真机 GPU 截图未验收**：铁律禁止启动任何游戏进程；本轮证据为离线单测 / 集成测试
   （含真字体几何、真存档 ga01 的 load→advance→rewind→advance 全链路）+ 5 条变异。

---

## 5. 测试与变异

### 5.1 新增测试（5 条）

| 测试 | 钉住的决策 |
|---|---|
| `modes::adv::backlog::rewind_tests::rewind_gate_is_the_single_predicate_for_all_four_verdicts` | 四类结论：仅文本 ⇒ `NoSnapshot`；旧页（段内首行/空槽行）= `Allow`；最新快照 = `CurrentPage`；旧页缺续播行 = `NoReplayBase`；截断后落点页转 `CurrentPage`、更早页仍 `Allow` |
| `modes::adv::backlog::rewind_tests::snapshot_needs_both_scene_and_resume_line_to_have_a_rewind_base` | `has_rewind_base` = 场景非空 ∧ `resume_line` 有值 |
| `adv_driver::rewind_tests::rewind_to_uses_recorded_resume_line_like_load_not_replayed_page_ordinal` | 模拟读档 `start_at_line(13)` → `page_ordinal=0` 快照 → 回跳落 **PAGE-2**（旧重放会落 PAGE-1）且继续读是 PAGE-3；`page_ordinal=9` 也照落 PAGE-2 |
| `adv_driver::rewind_tests::has_rewind_base_requires_scene_and_resume_line` | 真脚本快照的 `resume_line.is_some()`；缺一不可 |
| `modes::adv::load_backlog_restore_tests::real_save_after_load_new_pages_rewind_by_resume_line_not_page_ordinal` | **真档 ga01**：读档 → 推进一页 → 恢复页（`row=100,page=0`）`Allow`/新页(`page=1`)`CurrentPage`/历史行 `NoSnapshot`；`apply_rewind(100)` 落恢复页并继续读回 new1；再推进后新页 1（`page_ordinal=1`）也 `Allow`，回跳落新页 1 并继续读回 new2 |

### 5.2 重写 / 适配的既有测试（保留原断言主题，改按新语义）

* `literal_pointer_move_after_cancel_hovers_the_bottom_page_name_right_side` → **改名并重写**为
  `modes::adv::tests::screenshot_current_page_is_not_red_and_not_clickable`：截图复现的当前页（段 4）
  悬停（名字右侧红底内 + 正文文字上）`hover_page=None`、`highlight_rows=None`、`bar_rects`/`bar_sprites`
  空、`hover_sounds=0`、文本层零 `SELECTED_COLOR_INDEX` 行；点当前页文字不弹框、`selected_row`
  仍 `None`、`driver.state()`/`pages_shown`/游标不变；回车不弹框；旧页（段 3）仍整段红底+选中色、
  点字弹框、悬停音 +1；键盘第一次 ↑ 跳当前页落到 13；第 ⑥ 段强制注入 `selected_row=16` 也不红不弹框。
* `pointer_moved_while_rewind_dialog_is_open_is_rehovered_after_cancel`：路径 A/B 的关框重算目标
  改为**旧页 2**（悬停旧页 2 整段 7..10、红底 `y=line_y(7)`、`h=72`、回车确认待办序号=槽项 7 的
  绝对序号）；新增路径 C：关框时指针在最底页（当前页）⇒ `hover_page=None`，高亮退回旧的
  可回跳选中行 4 单行（红底只在旧页 1 行 4，不在当前页 15..17）。
* `opening_the_backlog_leaves_no_selection_and_arms_the_newest_line` → 改名
  `opening_the_backlog_leaves_no_selection_and_arms_the_newest_rewindable_line`：起点 = 最新可回跳
  有字行；断言当前页最新有字行是 `CurrentPage` 且在 `backlog_skip_rows()` 里；第一次 ↑ 点亮起点
  并真有高亮。
* `backlog_has_no_highlight_on_open_and_the_first_arrow_lights_the_newest_line`：3 页场景改带快照
  测试页；断言当前页最新有字行进 skip 表，起点 = 最新**可回跳**行，↑↓ 只在可回跳行间移动、
  颜色跟着走。
* `backlog_highlight_lands_on_the_wrapped_canvas_row`：折行长页带快照，后面再推一页（让折行页
  不是当前页），高亮仍落折行后的正确画布行。
* `backlog_hover_sound_fires_only_when_entering_another_segment`：第二段挑**可回跳**段
  （初始页快照在单页测试脚本里 `current_line()==None` ⇒ `NoReplayBase`，不可悬停）。
* `hover_covers_the_whole_red_bar_but_click_still_needs_text`：初始页无回跳基准 ⇒ 相邻段改挑
  下一可回跳段（segs[2]）；其余几何断言（字∪红底、逐像素稳定、红底外 None、点击仅字）全保留。
* 其余靠 `backlog.push_page` / `backlog.push` 造历史的视觉/命中测试（`pointer_over_a_page_…`、
  `wheel_never_creates_a_hover_state`、`wheel_scroll_keeps_the_highlight_pinned_to_its_page`、
  `confirm_without_a_selection_…`、`backlog_selected_row_takes_…`、`backlog_hovered_segment_…`、
  `backlog_draws_no_red_bar_…`、`pointer_leaving_the_text_…`、`click_on_blank_…` 等）改用测试助手
  `push_rewindable_page` / `push_rewindable_line`（带 `has_rewind_base()==true` 的假快照）；
  `backlog_open_scroll_and_esc_close_gate_adv_advance` 先 `advance()` 出第 2 页让第 1 页成为可跳旧页；
  `rewind_tests::keyboard_moves_selection_and_keeps_paging_keys` 与两个测试 `open_backlog` 助手
  改用生产同口径的 `backlog_skip_rows()` / `scene.handle(Up)`。
* `adv_driver::rewind_tests::rewind_to_unreachable_page_is_an_error`：显式 `resume_line=None`
  退到旧式重放来验报错（直接落位分支不看 `page_ordinal`）。

### 5.3 验收输出（offline）

```
cargo test -p desktop --bin desktop --offline
test result: ok. 1293 passed; 0 failed; 7 ignored; 0 measured; 0 filtered out; finished in 33.66s
（基线 12ff9c8：1288 passed / 7 ignored；+5 条新增测试 = 1293）

cargo test -p desktop --test behavior_evidence --offline
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.89s
```

（日志：`_tmp/fix-backlog-rewind-gate/desktop_full.log`、`behavior_evidence.log`；
设置 `GA_SAVE_DIR=D:\ga` 让真档测试执行，未跳过。）

### 5.4 变异验证（`_tmp/fix-backlog-rewind-gate/mutate.py` / `mutations.log`，全部被新测试抓到并已还原）

| 变异 | 结果（捕获它的测试） |
|---|---|
| M1 删 `Backlog::rewind_gate` 的 `CurrentPage` 分支 | FAILED — `rewind_gate_is_the_single_predicate_for_all_four_verdicts`（`backlog.rs:2492`） |
| M2 `backlog_hover_page` 去掉段闸门（`return Some(page)`） | FAILED — `screenshot_current_page_is_not_red_and_not_clickable`（`mod.rs:13392`） |
| M3 `backlog_highlight_rows` 去掉 `selected_row` 的 `verdict` 闸门 | FAILED — `screenshot_current_page_is_not_red_and_not_clickable` 第 ⑥ 段（`mod.rs:13519`） |
| M4 `capture_page_snapshot` 的 `resume_line` 恒 `None` | FAILED — `rewind_to_uses_recorded_resume_line_like_load_not_replayed_page_ordinal`（`adv_driver.rs:8464`） |
| M5 `rewind_to` 的直接 `start_at_line` 分支不执行（`None::<usize>`） | FAILED — 同上（`adv_driver.rs:8489`） |

变异脚本每次先备份原字节、跑完 `finally` 写回并校验字节相等；之后又跑了一遍完整验收（§5.3）。

---

## 6. 改动文件与未做

改动（`git status -s`）：

```
 M apps/desktop/src/adv_driver.rs
 M apps/desktop/src/modes/adv/backlog.rs
 M apps/desktop/src/modes/adv/mod.rs
?? docs/123-Backlog回跳判据与读档统一.md
?? _tmp/fix-backlog-rewind-gate/        （临时日志/脚本，不进交付）
```

* 没有改 `rewind.rs` / `rewind_dialog.rs`（判据不在那里；`RewindState` 的选中状态机不动，
  「跳过不可回跳行」由场景层喂 `blank` 表实现）。
* 没有改 `rt-vm`、`fmt-save`、`behavior_evidence.rs`；没有新键鼠映射。
* 真机 GPU 截图未做（禁止启动游戏进程）；按 §4.2 的其余局限已在代码文档与本文标明。
