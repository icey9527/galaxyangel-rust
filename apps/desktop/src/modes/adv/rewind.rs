//! Backlog「回跳」的交互状态机。
//!
//! # ★ enhancement：这是**新增功能**，不是对齐原版
//!
//! 原版《银河天使》**没有** Backlog 回跳。本模块实现的是维护者拍板的新功能：
//!
//! 1. **副作用一起回退** —— `\Flag` 置位、道具、分支标记全部还原（真倒流）
//! 2. **历史截断** —— 跳回之后，那一句之后的 Backlog 记录丢弃
//! 3. **操作方式** —— 在 Backlog 里**鼠标单击某一行** ⇒ 弹**游戏内确认对话框**
//!    （退出游戏 / 读档时那种）⇒ 确认后跳回
//!
//! # 为什么单独一个模块
//!
//! 把「选哪一行 / 弹窗开着吗 / 确认还是取消」这三件事从 `AdvScene` 的巨大
//! `handle()` 里拆出来，它们才能被单元测试直接驱动 —— 与
//! [`crate::modes::adv::portrait::PortraitLayer`] /
//! [`crate::modes::adv::effects::Effects`] 同一条理由：
//! 真实脚本里几乎不可能手动点出「弹窗开着 + 取消」这种组合。
//!
//! # 弹窗类型：**临时复用** `go_next`
//!
//! 原版 6 种弹窗的文字是**烘进 `.t32` 图里的**（`title::dialog` 没有动态
//! 文本渲染），所以本轮借用 `go_next`（`pdscr04.rat`，语义「要跳过去吗」）。
//!
//! ⚠ 这是**临时替代**，不是设计终态：专用美术（`.rat` / `.t32`）就绪后应换成
//! 它自己的弹窗类型。[`REWIND_DIALOG_KIND`] 是唯一写死这个选择的地方，
//! 届时只改它一处。
//!
//! # 取消的语义
//!
//! 取消（按钮 `111` / `Esc`）**什么都不做**：不截断历史、不动游标、不动
//! 快照 —— 玩家留在 Backlog 里。这条有测试钉住（`cancel_changes_nothing`），
//! 因为「取消顺手清了点东西」是最容易被后续改动带出来的 bug。

use crate::modes::title::dialog::{DialogAction, DialogKind, DialogResolution, PendingDialog};

/// 本轮借用的弹窗类型（`pdscr04.rat`）—— **临时替代**，见模块文档。
pub(crate) const REWIND_DIALOG_KIND: DialogKind = DialogKind::GoNext;

/// 取消后「回到哪个场景」。
///
/// ADV 的弹窗是**叠在 Backlog 上面**的一层，取消就留在 Backlog，
/// 没有场景跳转，所以这个字段在 ADV 侧不被消费（`PendingDialog` 要求
/// 有一个值而已）。空串是如实的「没有场景」。
pub(crate) const REWIND_RETURN_SCENE: &str = "";

/// Backlog 回跳的交互状态。
#[derive(Debug, Default, Clone)]
pub(crate) struct RewindState {
    /// ★ **键盘显式选中**的可见行（0 起，相对可见窗口顶部）；`None` = 没有选中。
    ///
    /// # 本轮语义变更（维护者 2026-12-14）
    ///
    /// > 「这个光标**应该是不存在**才对，但是结果是**默认的**」
    ///
    /// 以前这里是非 `Option` 的 `usize`（默认 `0`），而 `open_backlog` 又把它
    /// 置成「最新一句有字的行」⇒ **一进 Backlog 就有一行是亮的**，哪怕玩家
    /// 既没悬停、也没按过方向键。玩家感知就是「光标是默认的/一直在」。
    ///
    /// 现在「没有选中」是一等状态。只有三件事能把它从 `None` 变成 `Some`：
    ///
    /// 1. **第一次按 ↑ / ↓**（落点 = [`Self::anchor`]，见 [`Self::move_selection`]）；
    /// 2. 鼠标点中某一段的**文字**（[`Self::select`]，随后弹确认框）；
    /// 3. 滚轮 / C 组 ↑↓ 翻页时把既有选中行钉回同一段
    ///    （[`super::AdvScene::restore_backlog_anchor`]）。
    ///
    /// 打开 Backlog、`Esc` / 关窗、回跳完成都把它清回 `None`。
    ///
    /// 高亮的**另一个**来源是指针悬停（[`super::AdvScene`] 的 `hover_page`），
    /// 不在本结构里：悬停是「待点击态」（整段），键盘选中是「回车/跳转落点」
    /// （单行），两者不是同一个量，高亮时悬停优先。
    selected: Option<usize>,
    /// 键盘**起点**：打开 Backlog 时 = 最新一处有字行，**但不点亮**。
    ///
    /// 第一次按 ↑/↓ 才把它变成 [`Self::selected`]（维护者：「第一次按方向键
    /// 才出现光标」）。为什么不干脆不记 —— 因为「第一次按键落在哪一行」
    /// 必须确定：取最新的有字行 = 玩家在 Backlog 里最想回跳的位置。
    ///
    /// ⚠ **方向不参与**这次落点判定：从「没有光标」出发，按 ↑ 和按 ↓
    /// 都先出现在起点行上，之后才逐行移动。否则按一下 ↓ 会直接跳到
    /// 可见窗口最底下（往往就是分页空槽），玩家看到的仍是「没反应」。
    anchor: Option<usize>,
    /// 弹窗挂着时的待确认目标 + 弹窗本身。
    pending: Option<Pending>,
}

/// 指针从「上一段」移到「这一段」时，该不该响一次悬停音（`se_id = 0`）。
///
/// # 口径照搬主界面按钮的 `SetFocus`（`docs/97` §1.3）
///
/// 原版按钮的悬停音**不是**「鼠标在按钮上就持续响」，而是
/// `SetFocus`（`0x62093A70`）里发 `PostMessageA(hwnd, 0x484A, 0, 0)` →
/// `PlaySysSE(0)`（`ses_0001.wav`）；`KillFocus` **不发音效**。
/// 也就是：
///
/// * 进入一个新焦点 ⇒ 响**一次**；
/// * 焦点不变（在同一行上蹭来蹭去）⇒ **不响**；
/// * 焦点变空（移出可点区域）⇒ **不响**（`KillFocus` 那一半）。
///
/// Backlog 的段不是按钮，没有 `CanFocus` 链，所以把「焦点」落到**段号**
/// 这个量上：`Some(a) → Some(b)`（`a != b`）或 `None → Some(_)` 才算进入。
/// `None → None` / `Some(_) → None` / `Some(a) → Some(a)` 都不响。
///
/// 为什么不直接复用 [`rt_rat_scene::buttons::FocusChange`]：它带的是
/// **按钮 id**（`i32`），而段号是 `u32` 且「没有段」是 `None` —— 硬套一个
/// 无关类型只会让「段」和「按钮」在类型层面假装同一件事。反正判据只有一行，
/// 写在段语义的地方、加注释对齐口径，比借类型更清楚。
pub(crate) fn hover_enters_segment(previous: Option<u32>, current: Option<u32>) -> bool {
    match current {
        None => false,
        Some(page) => previous != Some(page),
    }
}

/// 已单击/回车选定、等玩家在弹窗上点按钮的那一次回跳。
#[derive(Debug, Clone)]
struct Pending {
    /// 目标行在 Backlog 历史里的绝对序号。
    row_ordinal: u64,
    /// 弹窗（复用 `title::dialog` 的 `PendingDialog`，不另造一套状态）。
    dialog: PendingDialog,
}

impl RewindState {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 弹窗是否挂着。
    pub(crate) fn is_dialog_open(&self) -> bool {
        self.pending.is_some()
    }

    /// 挂着的弹窗（测试诊断用）。
    pub(crate) fn dialog(&self) -> Option<&PendingDialog> {
        self.pending.as_ref().map(|p| &p.dialog)
    }

    /// 待确认的目标行绝对序号。
    pub(crate) fn pending_row_ordinal(&self) -> Option<u64> {
        self.pending.as_ref().map(|p| p.row_ordinal)
    }

    /// 键盘选中行（0 起）。`None` = **没有选中**（不画高亮、回车不弹框）。
    pub(crate) fn selected_row(&self) -> Option<usize> {
        self.selected
    }

    /// 键盘起点（打开 Backlog 时记下的「最新一处有字行」，**不点亮**）。
    pub(crate) fn anchor_row(&self) -> Option<usize> {
        self.anchor
    }

    /// 把选中行 / 起点夹进 `[0, visible_len)`（Backlog 行数变了就调）。
    ///
    /// `visible_len == 0` ⇒ 两个量都清回 `None`（没有行可选）。
    pub(crate) fn clamp_selection(&mut self, visible_len: usize) {
        if visible_len == 0 {
            self.clear_selection();
            return;
        }
        self.selected = self.selected.map(|row| clamp_row(row, visible_len));
        self.anchor = self.anchor.map(|row| clamp_row(row, visible_len));
    }

    /// 上下移动选中行，**跳过分页空槽**。返回**是否真的改变了选中行**。
    ///
    /// `blank` 是每一可见行的「有没有字」（[`blank_rows`]）。跨过空槽是必须的：
    /// 空槽在画面上一个像素都没有，选中它时高亮**无处可画** ——
    /// 玩家会看到「按上/下键没反应」（维护者 2026-12-14 报的正是这个）。
    ///
    /// # 第一次按键：从「没有光标」变成「有光标」
    ///
    /// `selected == None` 时**方向不参与**判定：落点恒为 [`Self::anchor`]
    /// （= 打开 Backlog 时记下的最新一处有字行，若历史变过则退到最近的有字行）。
    /// 这一次算作「改变了状态」（屏幕上确实多出一行高亮），返回 `true`。
    pub(crate) fn move_selection(&mut self, delta: i32, blank: &[bool]) -> bool {
        if delta == 0 || blank.is_empty() {
            return false;
        }
        let Some(from) = self.selected else {
            let Some(row) = self
                .anchor
                .or_else(|| last_text_row(blank))
                .and_then(|row| nearest_text_row(blank, row))
            else {
                return false;
            };
            self.selected = Some(row);
            return true;
        };
        let Some(next) = step_row(blank, from, delta) else {
            // 到头了：夹进范围（历史变短时选中行可能越界），但**不**当成移动。
            self.clamp_selection(blank.len());
            return false;
        };
        self.selected = Some(next);
        true
    }

    /// 打开 Backlog 时调：把键盘**起点**记在最新一处有字行，但**不点亮任何行**。
    ///
    /// 返回起点行号（整页都是空槽时 `None`）。
    ///
    /// # ⚠ 这是上一轮 `select_last` 的语义变更（维护者要求）
    ///
    /// 旧版本在这里直接 `selected = 最新行` ⇒ 一打开就有一条高亮，
    /// 玩家说「这个光标应该是不存在才对，但是结果是默认的」。
    /// 现在只记起点、不点亮；第一次按 ↑/↓ 才点亮它。
    ///
    /// 起点**仍然不能取最后一个可见行**：`Backlog::push_page_inner` 在每页
    /// 末尾补一个空槽（原版 `0x004250EC`），历史不足 17 行时最后一行就是空串。
    pub(crate) fn arm_at_newest(&mut self, blank: &[bool]) -> Option<usize> {
        self.selected = None;
        self.anchor = last_text_row(blank);
        self.anchor
    }

    /// 直接把选中行放到 `row`（单击命中之后调），并夹进可见范围。
    ///
    /// 夹取是必须的：鼠标点在最后一行**下面**一点点时 `row` 可能等于
    /// 可见行数（例如历史只有 3 行、却点到第 5 个行盒的位置），
    /// 不夹的话回车会指到一个不存在的行。
    pub(crate) fn select(&mut self, row: usize, visible_len: usize) {
        self.selected = (visible_len > 0).then(|| clamp_row(row, visible_len));
    }

    /// 清掉键盘选中与起点（回到「屏幕上不该有光标」）。弹窗不动。
    pub(crate) fn clear_selection(&mut self) {
        self.selected = None;
        self.anchor = None;
    }

    /// 打开确认弹窗（玩家单击/回车了某一行）。
    ///
    /// 已经在弹窗上时**不再开第二个**：重复单击不叠加弹窗，
    /// 否则取消一次只关掉最上面那个，玩家会觉得「点了一次否没关掉」。
    pub(crate) fn request(&mut self, row_ordinal: u64) {
        if self.pending.is_some() {
            return;
        }
        let dialog = PendingDialog::new(
            REWIND_DIALOG_KIND,
            DialogAction::RewindTo { row_ordinal },
            REWIND_RETURN_SCENE,
        );
        self.pending = Some(Pending {
            row_ordinal,
            dialog,
        });
    }

    /// 玩家点了弹窗上的 `button_id`（`110`/`112` = 是，`111` = 否）。
    ///
    /// 走 [`PendingDialog::resolve`] —— 与标题/存档弹窗**同一份**按钮语义
    /// （`0x0040DDD0`），不是这里再写一遍 `match id`。
    pub(crate) fn resolve(&self, button_id: i32) -> Option<DialogResolution> {
        self.pending.as_ref()?.dialog.resolve(button_id)
    }

    /// 处理一次按钮并收尾。
    ///
    /// 返回 `Some(row_ordinal)` = **确认了**、调用方应当去执行回跳；
    /// `None` = 取消 / 不是这个弹窗的按钮（弹窗已关闭）。
    ///
    /// ⚠ 不是弹窗按钮（例如 `123`）时**弹窗保持打开**：那条消息本来就不该
    /// 被这个弹窗消费（`decide_button` 返回 `None`），关掉它等于「点了个别的按钮
    /// 弹窗自己消失了」。
    pub(crate) fn on_button(&mut self, button_id: i32) -> Option<u64> {
        let resolution = self.resolve(button_id)?;
        let pending = self.pending.take()?;
        match resolution {
            DialogResolution::Confirmed(_) => Some(pending.row_ordinal),
            DialogResolution::Cancelled { .. } => None,
        }
    }

    /// 取消：关掉弹窗，**别的什么都不动**。
    pub(crate) fn cancel(&mut self) {
        self.pending = None;
    }

    /// 彻底清空（离开 Backlog / 回跳完成之后）。
    pub(crate) fn reset(&mut self) {
        self.pending = None;
        self.clear_selection();
    }
}

/// 把行号夹进 `[0, visible_len)`；`visible_len == 0` 时恒 `0`。
///
/// 单独抽成自由函数，是为了让「到边不动」这条判据能被直接测，
/// 而不是只能通过 [`RewindState::move_selection`] 的副作用去猜。
fn clamp_row(row: usize, visible_len: usize) -> usize {
    if visible_len == 0 {
        0
    } else {
        row.min(visible_len - 1)
    }
}

/// 把行号挪到**最近的有字行**（本身有字就原样返回）。
///
/// 起点（[`RewindState::anchor`]）是打开那一刻算出来的，之后历史可能变
/// （新页推入会把起点那一格变成空槽）。方向键第一次点亮时必须保证落点
/// **有字**，否则玩家看到的是「按了键但屏幕没变化」——空槽一个像素都没有。
///
/// 先朝更旧的方向找（玩家的下一个动作通常是往上翻），再朝新的方向找。
fn nearest_text_row(blank: &[bool], row: usize) -> Option<usize> {
    if blank.is_empty() {
        return None;
    }
    let row = row.min(blank.len() - 1);
    if !blank[row] {
        return Some(row);
    }
    (0..row)
        .rev()
        .find(|r| !blank[*r])
        .or_else(|| (row + 1..blank.len()).find(|r| !blank[*r]))
}

/// 一行的**可见文字**是否为空（只剩转义 / 空白）。
///
/// 用 `fmt_font::layout` 解析，而不是 `starts_with('\\')` 这种字符串判断：
/// 环缓冲里的行是带 `\c(n)` 前缀的**原始串**（`0x004E3228` 的 `"\c(0)%s"`），
/// 只有走一遍折行器才能拿到「真的一格字都没有」这个结论。
fn is_blank_line(line: &str) -> bool {
    fmt_font::layout::wrap(line, fmt_font::layout::LINE_BYTES)
        .iter()
        .all(|l| l.text().chars().all(char::is_whitespace))
}

/// 每一可见行「是不是分页空槽」。
///
/// # 为什么必须有这份表（维护者 2026-12-14：「点完之后才变色」）
///
/// `Backlog::push_page_inner` 在整页推完之后**额外清一个槽并前进游标**
/// （原版 `0x004250EC` 区段），所以历史里每隔几行就有一个**空串槽**。
/// `visible_lines()` 会把这些空槽原样交出来 —— 它们**看不到、点得到**。
///
/// 于是「取最后一个可见行」在高亮这件事上是错的：最后一行常常就是空的，
/// 高亮落在空行上等于**没有高亮**。点击某一行（有字）之后才「突然有色」。
///
/// `blank` 与 [`RewindState::selected_row`] 用同一套下标（可见行号）。
///
/// 取证与三个连带的坑见 `docs/101` §3。
pub(crate) fn blank_rows(lines: &[String]) -> Vec<bool> {
    lines.iter().map(|l| is_blank_line(l)).collect()
}

/// 最后一个**有字**的可见行。整页都空（理论上不会）时返回 `None`。
pub(crate) fn last_text_row(blank: &[bool]) -> Option<usize> {
    blank.iter().rposition(|b| !*b)
}

/// 从 `from` 起朝 `delta` 方向找下一个**有字**的可见行（到边返回 `None`）。
///
/// 纯函数：不碰状态，所以「跨过空槽」「到边不动」「空历史」三条边界
/// 都能在 `rewind.rs` 里直接钉住，不必靠 `AdvScene` 的场景测试去猜。
pub(crate) fn step_row(blank: &[bool], from: usize, delta: i32) -> Option<usize> {
    if delta == 0 || blank.is_empty() {
        return None;
    }
    let step = i64::from(delta.signum());
    let mut at = from as i64;
    loop {
        at += step;
        if at < 0 {
            return None;
        }
        let idx = at as usize;
        if idx >= blank.len() {
            return None;
        }
        if !blank[idx] {
            return Some(idx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 弹窗类型**只能**是 `go_next`（`pdscr04.rat`）—— 唯一写死这处取舍的地方。
    ///
    /// 钉住的决策：mild 弹窗文字烘在 `.t32` 里、我方没有动态文本渲染，
    /// 所以本轮借用 `go_next`（语义「要跳过去吗」），**不是**新建第 7 种弹窗。
    ///
    /// 变异：把 [`REWIND_DIALOG_KIND`] 改成 `DialogKind::Exit` ⇒ 本条变红
    /// （弹出的会是「确定要退出游戏吗」，玩家点「是」就退出游戏）。
    #[test]
    fn dialog_is_temporarily_go_next_pdscr04() {
        let mut state = RewindState::new();
        state.request(42);
        let dialog = state.dialog().expect("必须挂上弹窗");
        assert_eq!(dialog.kind, REWIND_DIALOG_KIND);
        assert_eq!(dialog.kind, DialogKind::GoNext);
        assert_eq!(dialog.kind.rat_name(), "pdscr04.rat");
        assert_eq!(
            dialog.action,
            DialogAction::RewindTo { row_ordinal: 42 },
            "弹窗必须记住**要跳回哪一行**（绝对序号），而不是「当前选中行」"
        );
    }

    /// 确认（`110`）必须交出目标行；`112` 也是「是」（`0x0040DDD0` 同一分支）。
    #[test]
    fn confirm_buttons_return_the_target_row() {
        for id in [110, 112] {
            let mut state = RewindState::new();
            state.request(7);
            assert_eq!(state.on_button(id), Some(7), "按钮 {id} 应判为确认");
            assert!(!state.is_dialog_open(), "确认之后弹窗必须关掉");
        }
    }

    /// ★ 取消（`111`）**什么都不改变**：历史长度、游标、快照、选中行全不动。
    ///
    /// 钉住的决策：维护者第三条「取消 ⇒ 什么都不做，留在 Backlog」。
    ///
    /// 变异：把 [`RewindState::cancel`] 改成顺手 `selected = None`
    /// 或清掉 `pending` 之外的东西 ⇒ 本条变红。
    #[test]
    fn cancel_changes_nothing() {
        let mut state = RewindState::new();
        state.select(2, 5);
        state.request(9);
        let before_row = state.selected_row();
        assert_eq!(before_row, Some(2), "前提：先真的选中一行");
        assert_eq!(state.on_button(111), None, "111 是取消，不该交出目标行");
        assert!(!state.is_dialog_open(), "取消之后弹窗必须关掉");
        assert_eq!(
            state.selected_row(),
            before_row,
            "取消不许改键盘选中行（玩家点「否」之后画面该原样停在那）"
        );
        assert_eq!(state.pending_row_ordinal(), None);
    }

    /// 不是弹窗的按钮（`123`）**不许关掉弹窗**，也不许当成「取消」。
    #[test]
    fn foreign_button_is_ignored_and_keeps_dialog_open() {
        let mut state = RewindState::new();
        state.request(3);
        assert_eq!(state.on_button(123), None);
        assert!(
            state.is_dialog_open(),
            "不是弹窗按钮 ⇒ 这条消息没人处理，弹窗必须还在（不能静默消失）"
        );
    }

    /// 重复单击不叠加弹窗：第二次单击不许把第一次的目标换掉。
    ///
    /// 钉住的决策：「一次只有一个确认框」。若允许覆盖，玩家点了第 3 行、
    /// 又点了第 7 行，弹窗文字还是同一张（`pdscr04`），但确认后跳到第 7 行 ——
    /// 看起来正常，实际上玩家点的是「取消」按钮的位置也可能被换掉。
    #[test]
    fn second_click_does_not_stack_a_dialog() {
        let mut state = RewindState::new();
        state.request(1);
        state.request(2);
        assert_eq!(state.pending_row_ordinal(), Some(1));
    }

    /// 选中行：上到 0 停、下到 `visible_len - 1` 停；没有选中时按方向键
    /// **先点亮起点**（最新一处有字行），空历史什么都不发生。
    #[test]
    fn selection_moves_stop_at_edges() {
        let mut state = RewindState::new();
        state.clamp_selection(0);
        assert_eq!(state.selected_row(), None, "空历史 ⇒ 没有选中行");
        assert!(!state.move_selection(-1, &[]), "空历史不能动");
        assert_eq!(state.selected_row(), None);

        let blank = [false; 3];
        state.arm_at_newest(&blank);
        assert_eq!(state.selected_row(), None, "打开 Backlog 时不点亮任何行");
        assert!(state.move_selection(-1, &blank), "第一次按方向键必须点亮起点");
        assert_eq!(state.selected_row(), Some(2), "起点 = 最新一处有字行");
        assert!(!state.move_selection(1, &blank), "已是最新一行，向下不动");
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), Some(1));
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), Some(0));
        assert!(!state.move_selection(-1, &blank), "已在第 0 行，向上不动");
    }

    /// ★ 上下键**跨过分页空槽**（维护者 2026-12-14：「上/下键移动时不变色」）。
    ///
    /// # 现场
    ///
    /// `Backlog::push_page_inner` 每页末尾补一个空槽（`0x004250EC`），所以
    /// 真实历史长这样：`[名牌, 行1, 行2, "", 名牌, 行3, 行4, ""]`。
    /// 空槽在屏幕上**一个像素都没有** —— 选中它时高亮无处可画，
    /// 玩家的感受就是「按了键但没变色」。
    ///
    /// 钉住的决策：方向键只落在**有字**的行上（空槽不可选）。
    ///
    /// 变异：把 [`RewindState::move_selection`] 换回 `clamp_row(move_row(..))`
    /// （逐格移动、不跳空槽）⇒ 本条变红（从第 2 行按下会停在空槽上）。
    #[test]
    fn arrow_keys_skip_the_page_separator_slots() {
        // 0..3 有字，3 是分页空槽，4..6 有字，7 又是空槽。
        let blank = [
            false, false, false, true, false, false, false, true,
        ];
        let mut state = RewindState::new();
        assert_eq!(
            state.arm_at_newest(&blank),
            Some(6),
            "起点必须是最新一处有字的行"
        );
        // 第一次按 ↑：只是**点亮起点**（还没有移动）。
        assert!(state.move_selection(-1, &blank), "第一次按键点亮起点");
        assert_eq!(state.selected_row(), Some(6));
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), Some(5));
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), Some(4));
        // 第 4 行的上一行是空槽 3 ⇒ 必须跨过去落到第 2 行。
        assert!(state.move_selection(-1, &blank), "空槽必须被跨过");
        assert_eq!(state.selected_row(), Some(2), "落点必须是有字的第 2 行，不是空槽 3");
        // 反向同理：从 2 向下 ⇒ 跳过空槽 3 到 4。
        assert!(state.move_selection(1, &blank));
        assert_eq!(state.selected_row(), Some(4), "向下也必须跨过空槽");
    }

    /// ★ 打开 Backlog：**只记起点、不点亮**（维护者要求的新语义）。
    ///
    /// > 「这个光标**应该是不存在**才对，但是结果是**默认的**」
    ///
    /// 旧语义（上一轮 `select_last`）：打开就把 `selected` 置成最新有字行
    /// ⇒ 一进 Backlog 屏幕上就有一条默认高亮。
    /// 新语义：`selected == None`、`anchor == 最新有字行`；
    /// **第一次按 ↑/↓ 才点亮**，且落点必须是有字行（空槽不许被选中）。
    ///
    /// 变异：把 [`RewindState::arm_at_newest`] 改回「顺手 `self.selected = anchor`」
    /// ⇒ 第一条 `assert_eq!(selected_row(), None)` 立刻变红。
    /// 变异：把起点改回 `visible_len - 1` ⇒ 起点落在空槽 3 上，第三条变红。
    #[test]
    fn arm_at_newest_marks_the_start_without_lighting_it() {
        let blank = [false, false, false, true];
        let mut state = RewindState::new();
        assert_eq!(state.arm_at_newest(&blank), Some(2), "起点 = 最新有字行");
        assert_eq!(
            state.selected_row(),
            None,
            "打开 Backlog 不许点亮任何行（维护者：「光标应该是不存在」）"
        );
        assert_eq!(state.anchor_row(), Some(2), "起点仍要记着，供第一次按键用");
        // 第一次按 ↑ ⇒ 点亮起点行。
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), Some(2), "空槽 3 不许被选中");

        // 全都是空槽（空历史）⇒ 没有起点，方向键什么都不发生。
        state.clear_selection();
        assert_eq!(state.arm_at_newest(&[true, true]), None);
        assert!(!state.move_selection(-1, &[true, true]), "没有可点亮的行");
        assert_eq!(state.selected_row(), None);
    }

    /// 空槽识别：只有转义 (`\c(0)`) 或空白的行算空，真文字不算。
    #[test]
    fn blank_rows_sees_through_color_escapes() {
        let lines = vec![
            String::new(),
            "\\c(0)".to_owned(),
            "   ".to_owned(),
            "\\c(0)台词".to_owned(),
        ];
        assert_eq!(blank_rows(&lines), vec![true, true, true, false]);
        assert_eq!(last_text_row(&blank_rows(&lines)), Some(3));
        // 步进：从 3 向上，跨过两个空槽之后到不了任何有字的行 ⇒ None。
        assert_eq!(step_row(&blank_rows(&lines), 3, -1), None);
    }

    /// 历史变短之后选中行必须被夹回范围内（否则回车会指到一个不存在的行）。
    #[test]
    fn clamp_after_history_shrinks() {
        let mut state = RewindState::new();
        state.arm_at_newest(&[false; 17]);
        assert!(state.move_selection(-1, &[false; 17]));
        assert_eq!(state.selected_row(), Some(16));
        state.clamp_selection(5);
        assert_eq!(state.selected_row(), Some(4));
    }

    /// 复位（离开 Backlog / 回跳完成）把选中行、起点与弹窗一起清掉。
    ///
    /// 变异：把 [`RewindState::reset`] 里的 `clear_selection()` 删掉 ⇒ 本条变红
    /// （下次再进 Backlog 会带着上一次的光标回来）。
    #[test]
    fn reset_clears_dialog_and_selection() {
        let mut state = RewindState::new();
        state.arm_at_newest(&[false; 4]);
        assert!(state.move_selection(1, &[false; 4]));
        assert_eq!(state.selected_row(), Some(3));
        state.request(2);
        state.reset();
        assert!(!state.is_dialog_open());
        assert_eq!(state.selected_row(), None, "复位之后不许还点着一行");
        assert_eq!(state.anchor_row(), None, "起点也要清掉");
        assert_eq!(state.pending_row_ordinal(), None);
    }
}
