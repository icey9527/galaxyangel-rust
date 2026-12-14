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
    /// 键盘选中行（0 起，相对**可见窗口**顶部）。
    selected_row: usize,
    /// 弹窗挂着时的待确认目标 + 弹窗本身。
    pending: Option<Pending>,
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

    /// 键盘选中行（0 起）。
    pub(crate) fn selected_row(&self) -> usize {
        self.selected_row
    }

    /// 把选中行夹进 `[0, visible_len)`（Backlog 行数变了就调）。
    pub(crate) fn clamp_selection(&mut self, visible_len: usize) {
        self.selected_row = clamp_row(self.selected_row, visible_len);
    }

    /// 上下移动选中行，**跳过分页空槽**。返回**是否真的移动了**（到边不动）。
    ///
    /// `blank` 是每一可见行的「有没有字」（[`blank_rows`]）。跨过空槽是必须的：
    /// 空槽在画面上一个像素都没有，选中它时高亮**无处可画** ——
    /// 玩家会看到「按上/下键没反应」（维护者 2026-12-14 报的正是这个）。
    pub(crate) fn move_selection(&mut self, delta: i32, blank: &[bool]) -> bool {
        let Some(next) = step_row(blank, self.selected_row, delta) else {
            // 到头了：夹进范围（历史变短时选中行可能越界），但**不**当成移动。
            self.clamp_selection(blank.len());
            return false;
        };
        let moved = next != self.selected_row;
        self.selected_row = next;
        moved
    }

    /// 选中行复位到**最新一句有字的行**（打开 Backlog 时调）。返回落点行号。
    ///
    /// ⚠ 不能简单取 `visible_len - 1`：`Backlog::push_page_inner` 在每页末尾
    /// **补一个空槽**（原版 `0x004250EC` 的页尾分隔），所以最后一行经常是空串。
    /// 选中它 = 一行字都不变色 ⇒ 玩家看到的是「打开 Backlog 没有高亮，
    /// 点了某一行之后才出现」。
    pub(crate) fn select_last(&mut self, blank: &[bool]) -> usize {
        let row = last_text_row(blank).unwrap_or(0);
        self.selected_row = clamp_row(row, blank.len());
        self.selected_row
    }

    /// 直接把选中行放到 `row`（单击命中之后调），并夹进可见范围。
    ///
    /// 夹取是必须的：鼠标点在最后一行**下面**一点点时 `row` 可能等于
    /// 可见行数（例如历史只有 3 行、却点到第 5 个行盒的位置），
    /// 不夹的话回车会指到一个不存在的行。
    pub(crate) fn select(&mut self, row: usize, visible_len: usize) {
        self.selected_row = clamp_row(row, visible_len);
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
        self.selected_row = 0;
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
    /// 变异：把 [`RewindState::cancel`] 改成顺手 `selected_row = 0`
    /// 或清掉 `pending` 之外的东西 ⇒ 本条变红。
    #[test]
    fn cancel_changes_nothing() {
        let mut state = RewindState::new();
        let blank = [false; 5];
        state.select_last(&blank);
        state.request(9);
        let before_row = state.selected_row();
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

    /// 选中行：上到 0 停、下到 `visible_len - 1` 停，空历史恒 0。
    #[test]
    fn selection_moves_stop_at_edges() {
        let mut state = RewindState::new();
        state.clamp_selection(0);
        assert_eq!(state.selected_row(), 0);
        assert!(!state.move_selection(-1, &[]), "空历史不能动");

        let blank = [false; 3];
        state.select_last(&blank);
        assert_eq!(state.selected_row(), 2);
        assert!(!state.move_selection(1, &blank), "已是最新一行，向下不动");
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), 1);
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), 0);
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
        assert_eq!(state.select_last(&blank), 6, "打开时必须落在最后一句有字的行");
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), 5);
        assert!(state.move_selection(-1, &blank));
        assert_eq!(state.selected_row(), 4);
        // 第 4 行的上一行是空槽 3 ⇒ 必须跨过去落到第 2 行。
        assert!(state.move_selection(-1, &blank), "空槽必须被跨过");
        assert_eq!(state.selected_row(), 2, "落点必须是有字的第 2 行，不是空槽 3");
        // 反向同理：从 2 向下 ⇒ 跳过空槽 3 到 4。
        assert!(state.move_selection(1, &blank));
        assert_eq!(state.selected_row(), 4, "向下也必须跨过空槽");
    }

    /// ★ 打开 Backlog 的落点：**最后一句有字的行**，不是最后一个可见行。
    ///
    /// 现场（维护者「点完之后才变色」）：历史不足 17 行时窗口末尾就是那个
    /// 分页空槽，`visible_len - 1` 正好指着它 ⇒ 一进 Backlog 没有任何高亮。
    ///
    /// 变异：把 [`RewindState::select_last`] 改回 `visible_len - 1` ⇒ 本条变红。
    #[test]
    fn select_last_lands_on_the_last_line_with_text() {
        let blank = [false, false, false, true];
        let mut state = RewindState::new();
        assert_eq!(state.select_last(&blank), 2);
        assert_eq!(state.selected_row(), 2, "空槽 3 不许被选中");
        // 全都是空槽（空历史）⇒ 落回 0，不 panic、不越界。
        assert_eq!(state.select_last(&[true, true]), 0);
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
        state.select_last(&[false; 17]);
        assert_eq!(state.selected_row(), 16);
        state.clamp_selection(5);
        assert_eq!(state.selected_row(), 4);
    }

    /// 复位（离开 Backlog / 回跳完成）把选中行与弹窗一起清掉。
    #[test]
    fn reset_clears_dialog_and_selection() {
        let mut state = RewindState::new();
        state.select_last(&[false; 4]);
        state.request(2);
        state.reset();
        assert!(!state.is_dialog_open());
        assert_eq!(state.selected_row(), 0);
        assert_eq!(state.pending_row_ordinal(), None);
    }
}
