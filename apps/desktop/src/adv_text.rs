//! ADV 文字层：把 [`AdvState`](crate::adv_driver::AdvState) 画成一张全屏 RGBA8 纹理。
//!
//! # 为什么不改 `rt-gfx`
//!
//! `rt-gfx` 的 [`SpriteDraw`](rt_gfx::SpriteDraw) 只有 `(texture, x, y)`，尺寸取贴图自身。
//! 文字是**动态内容**——每句台词都要重新光栅化。最省事且不污染 `rt-gfx` 的做法：
//!
//! 1. 用 `fmt-font` 在一张 **640×480 透明画布**上画字
//! 2. 把这张画布当作一张普通贴图上传
//! 3. 画在所有 UI 窗口**之后**（最上层）
//!
//! 代价是每句台词要重传一次 640×480 纹理（约 1.2 MB）。
//! M3 阶段完全可以接受；后续若成瓶颈，可以只画正文框那块（504×134，约 270 KB），
//! 或改成字形图集 + 逐字 sprite。**先正确，再快。**
//!
//! # 与原版的一致性
//!
//! 坐标、行距、字号全部来自 `fmt-font::layout` 的常量，那些常量有 IDA 证据：
//!
//! | 常量 | 值 | 证据 |
//! |---|---|---|
//! | `BODY_X` | 144 | `docs/10` §2 |
//! | `BODY_Y` | 384 | `docs/10` §2 |
//! | `BODY_LINE_HEIGHT` | 24 | `docs/10` §2 |
//! | `BODY_CELL_HEIGHT` | 20 | `CreateFontA(cHeight=-20)` @ `0x40EE0D` |
//! | `NAME_X / NAME_Y` | 172 / 349 | `docs/10` §2 |

use fmt_font::font::GlyphBitmap;
use fmt_font::layout;
use fmt_font::render::{self, Canvas};
use fmt_font::SystemFont;
use rt_gfx::{SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::adv_driver::AdvState;

/// 打字机（`docs/34` 的实现）挂在 `adv_text` 下面。
///
/// # 为什么要写 `#[path]`
///
/// 本任务允许写的文件只有 `adv_text.rs` 与新建的 `typewriter.rs`，
/// 而 `main.rs`（管 `mod` 声明的那份）不在许可范围内。
/// 若在 `adv_text.rs` 里直接写 `mod typewriter;`，Rust 会去找
/// `apps/desktop/src/adv_text/typewriter.rs`（子目录），
/// 与允许的路径不符。`#[path = "typewriter.rs"]` 把查找位置掰回
/// `apps/desktop/src/typewriter.rs`，**不需要动 `main.rs`**。
///
/// 将来若可以改 `main.rs`，把它提到顶层 `mod typewriter;` 会更常规，
/// 届时这里换成 `pub use crate::typewriter::*;` 即可（对外的路径不变）。
#[path = "typewriter.rs"]
pub mod typewriter;

pub use typewriter::Typewriter;

/// 超采样倍数：字形按 2 倍光栅化再缩小，边缘更平滑。
///
/// 排版几何仍按 1 倍算（`docs/20` 的陷阱：直接除以倍数会逐字漂移）。
const SUPERSAMPLE: u32 = 2;

/// 绘制缩放：1.0 = 原版像素尺寸。
const DRAW_SCALE: f32 = 1.0;

/// 把当前 ADV 状态画成一张 640×480 的 RGBA8 纹理（透明底）。
///
/// # 只给测试用
///
/// 正式渲染走 [`render_adv_layer_typed`]（带逐字显隐）。保留这个版本是因为
/// [`render_adv_layer_typed`] 的测试需要一个**独立的**逐像素基准：
/// 两个函数各自算坐标、各自取字形，只要有一处漂移（行距、advance、
/// `\c(n)` 色分组、转义跳过），像素就对不上。删了它就没有这个保证了。
///
/// # 返回值的 alpha 是**预乘**的
///
/// [`Canvas::blend`] 用预乘公式（`rgb = color*src_a/255 + dst*inv/255`），
/// 所以 `pixels` 里的 RGB 已经乘过 alpha。上传给 `rt-gfx` 之前必须反预乘
/// （见 `modes::adv::unpremultiply`），否则抗锯齿边缘和淡入中间帧会平方衰减。
#[cfg(test)]
pub fn render_adv_layer(font: &SystemFont, state: &AdvState) -> Canvas {
    render_adv_layer_with(font, state, None)
}

/// 带说话人名表的版本。
///
/// `speakers` 为 `None` 时退回 `#n` 占位（旧行为）；
/// 传了名表就显示真实人名（例如 `#2` → 「梅尔优」）。
///
/// # 为什么做成参数而不是全局状态
///
/// 名表来自 `adv_sys.tbl`，是**数据**。做成参数让无 GPU／无资源的
/// 测试也能跑（传 `None`），不必为了画一行字去读容器。
///
/// # 只给测试用
///
/// 理由同 [`render_adv_layer`]：它是 [`render_adv_layer_typed`] 的逐像素基准。
#[cfg(test)]
pub fn render_adv_layer_with(
    font: &SystemFont,
    state: &AdvState,
    speakers: Option<&crate::speakers::SpeakerNames>,
) -> Canvas {
    let mut canvas = Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT);

    if state.finished {
        return canvas;
    }

    // 版式按块类型选：`@1(` = (144, 384) 3 行 / `@0(` = (96, 100) 17 行。
    //
    // 这里用「单一原点 + 行距」画，而 [`draw_body_lines_typed`] 用
    // `dl.line_y(row)` 逐行算 —— 两者等价，因为 `line_y(i) = y0 + lh*i`。
    // 必须保持一致，否则 `typed_render_matches_plain_render_when_fully_shown`
    // 那条逐像素比对的测试会红。
    let dl = crate::adv_driver::DialogueLayout::for_kind(&state.dialogue_kind);

    if !state.lines.is_empty() {
        // 换行规则集中在 [`body_lines`]：打字机的「每行字数」也来自那里，
        // 两处必须看到同一份行划分，否则进度和实际字数会对不上。
        let lines = body_lines(state);
        render::draw_lines(
            &mut canvas,
            font,
            &lines,
            (dl.x as i32, dl.y0 as i32),
            dl.line_height as i32,
            SUPERSAMPLE,
            DRAW_SCALE,
        );
    }

    // 说话人名字：原版在 (172, 349)，独立 ResetText（0x4245F9）单行绘制，不折行进正文区。
    // `@0(` 旁白没有名字条（见 `dl.name_bar`）。
    if dl.name_bar {
        if let Some(n) = state.speaker {
            let name = speaker_name(n, speakers);
            draw_speaker_name(&mut canvas, font, &name);
        }
    }

    canvas
}

fn draw_speaker_name(canvas: &mut Canvas, font: &SystemFont, name: &str) {
    // 传 `width = 0` 使 `layout::wrap` 仅解析转义、不折行，保证单行渲染（D7）。
    let name_lines = layout::wrap(name, 0);
    render::draw_lines(
        canvas,
        font,
        &name_lines,
        (layout::NAME_X as i32, layout::NAME_Y as i32),
        layout::BODY_LINE_HEIGHT as i32,
        SUPERSAMPLE,
        DRAW_SCALE,
    );
}

/// 把当前对白**按原版规则**换成最多 `line_cap` 行。
///
/// # 行数上限取决于块类型（由 `DialogueLayout` 决定）
///
/// | 块型 | 上限 | x | y 起点 |
/// |---|---:|---:|---:|
/// | `@1(` 普通台词 | 3 | 144 | 384 |
/// | `@0(` 旁白 | **17** | 96 | 100 |
///
/// # 为什么抽出来
///
/// 打字机需要的「每行字数」必须与真实绘制的行**完全一致**，否则
/// 「进度 32 步」和「实际字数」对不上，轻则节奏漂移，重则永远打不完。
/// 一次 wrap 同时喂给绘制与计数，是最省心的保证方式。
///
/// # 为什么不重写 wrap
///
/// 换行是 `fmt-font::layout::wrap` 的职责（46 字节 + SJIS 禁则表，有 IDA 证据）。
/// 这里只是**多喂几行直到凑满上限** —— 因为 `state.lines` 里的每一项本身
/// 就可能再被 wrap 成多行。
///
/// # 这个上限有两处，必须一致
///
/// 1. `adv_driver::layout_lines_with_cap` —— **数据层**保留多少行
/// 2. 本函数 —— **渲染层**再 wrap 一次后的截断
///
/// 两处都从 [`DialogueLayout`](crate::adv_driver::DialogueLayout) 取，
/// 所以不会漂。**如果只改一处**，会出现「数据层有 9 行、渲染层只画 3 行」
/// 或反过来 —— 前者让玩家看不到旁白，后者让打字机永远打不完。
pub fn body_lines(state: &AdvState) -> Vec<layout::Line> {
    body_lines_with_layout(state, layout_for_state(state))
}

/// [`body_lines`] 的显式版式版本 —— 给 **Backlog** 用。
///
/// # 为什么需要显式传版式（而不是从 `state.dialogue_kind` 推）
///
/// Backlog 的行数与 [`DialogueLayout::NARRATION`](crate::adv_driver::DialogueLayout::NARRATION)
/// 一样是 17，但**坐标是另一套**（`(92, 36)` vs `(96, 100)`）。
/// 它既不是 `@0(` 也不是 `@1(`，所以没有任何 `kind` 字符串能表达它 ——
/// 上一轮就是靠把 `dialogue_kind` 伪造成 `"0"` 来「借用」旁白版式，
/// 结果整页画低 64 px、溢出 `BS_WIN`。
///
/// 版式是**数据**，不是从这个 `&str` 里猜出来的：调用方知道自己在画什么，
/// 就由调用方把 [`DialogueLayout`](crate::adv_driver::DialogueLayout) 传进来。
pub fn body_lines_with_layout(
    state: &AdvState,
    dl: crate::adv_driver::DialogueLayout,
) -> Vec<layout::Line> {
    let mut lines = Vec::new();
    for text in state.lines.iter().take(dl.line_cap) {
        let mut wrapped = layout::wrap(text, layout::LINE_BYTES);
        lines.append(&mut wrapped);
        if lines.len() >= dl.line_cap {
            break;
        }
    }
    lines.truncate(dl.line_cap);
    lines
}

/// 从 `state.dialogue_kind` 取版式 —— 这是**脚本块**（`@0(`/`@1(`）的唯一入口。
///
/// Backlog 不走这里：它没有块类型码，版式由调用方显式给
/// （见 [`body_lines_with_layout`]）。把 Backlog 也塞进本函数，
/// 就等于又把「回顾层」当成一种块类型去猜。
fn layout_for_state(state: &AdvState) -> crate::adv_driver::DialogueLayout {
    crate::adv_driver::DialogueLayout::for_kind(&state.dialogue_kind)
}

/// 把「**每个 `state.lines` 项**的字号」展开成「**每一折行**的字号」。
///
/// # 为什么必须做这一步（而不是直接按行号索引）
///
/// [`body_lines`] 会把 `state.lines` 里的每一项**再 wrap 一次**（一项可能
/// 折成 2~3 行）。原版的行槽是**折行后**的粒度（17 个文本对象对应 17 个
/// 折行槽），而 backlog 的「每槽 1 bit 大字」也是**按折行槽**记的
/// （`0x426500` 的下标就是折行槽号 `edi`）。
///
/// 但调用方拿到的 `sizes` 是按 `state.lines` 的项给的（一行台词一项）。
/// 若直接用行号索引 `sizes`，任何一次折行都会让后续所有行的档位**串行**。
/// 这里按与 [`body_lines`] **完全相同的循环**展开，保证两者逐步对齐。
///
/// # 与 [`body_lines`] 的耦合
///
/// 两处必须用同一套 `take(line_cap)` / `append(wrap(..))` / `truncate(line_cap)`。
/// 改一处不改另一处，就会让字号和文本错位 —— 这正是
/// `page_line_counts` 与 `body_lines` 之间的同款约束。
fn body_line_sizes(state: &AdvState, sizes: &[bool]) -> Vec<bool> {
    body_line_sizes_with_layout(state, sizes, layout_for_state(state))
}

/// [`body_line_sizes`] 的显式版式版本 —— 与 [`body_lines_with_layout`] 配对。
///
/// 两处必须看到**同一个** `dl`：行数上限不同会让 `body_lines` 与
/// `body_line_sizes` 的循环提前/推后 break，字号就整体串行。
fn body_line_sizes_with_layout(
    state: &AdvState,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
) -> Vec<bool> {
    let mut rows = Vec::new();
    for (i, text) in state.lines.iter().take(dl.line_cap).enumerate() {
        let big = sizes.get(i).copied().unwrap_or(false);
        let wrapped = layout::wrap(text, layout::LINE_BYTES);
        for _ in &wrapped {
            rows.push(big);
        }
        if rows.len() >= dl.line_cap {
            break;
        }
    }
    rows.truncate(dl.line_cap);
    rows
}

// ───────────── 一行的**字形范围**（Backlog 的命中矩形与高亮范围用） ─────────────

/// 一行文字在画布上的水平范围 —— **左闭右开** `[left, right)`，单位像素。
///
/// `has_text == false`（空行 / 纯转义行）时 `left == right`，
/// 调用方应当把它当成「这一行一个像素都没有」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowSpan {
    /// 行起点（恒等于 `dl.x`，与绘制一致）。
    pub left: i32,
    /// 行终点 = 起点 + 逐字 `advance` 之和。
    pub right: i32,
    /// 这一行有没有**可见字符**（空白字符不算）。
    pub has_text: bool,
}

/// 逐行的字形范围 —— **与 [`draw_body_lines_typed`] 完全同一套 x 推进**。
///
/// # 度量口径（为什么必须与绘制同源）
///
/// 绘制循环里每个字符做的是：
///
/// ```text
/// x += (f.advance(ch) * DRAW_SCALE).round() as i32;
/// ```
///
/// 其中 `f` 是**该行**选中的字体（大字行走 `big`，其余走 `font`）。
/// 本函数逐字复制这条式子 —— 不按「字数 × 平均宽度」估算，也不另挑一个
/// 行宽常量。否则 Backlog 的高亮框/命中区与实际排版会**逐字累积错位**
/// （半角字母、空格、标点的 advance 都不是全角宽度）。
///
/// # 与 `font.measure()` 的关系
///
/// [`SystemFont::measure`] 算的是 `Σ advance`（f32）后向上取整；
/// 绘制走的是**逐字取整**再累加。两者在半角字多的时候会差几个像素 ——
/// 差几像素恰好就是「点字尾点不到 / 点空白却选中」。
/// 所以这里**不用** `measure()`，而是逐步复刻绘制。
///
/// # 参数
///
/// * `state` —— 行内容（**折行前**的槽项，本函数自己折）
/// * `sizes` —— 每个**槽项**的字号位（[`body_line_sizes_with_layout`] 负责展开到折行行）
pub fn body_row_spans(
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
) -> Vec<RowSpan> {
    let lines = body_lines_with_layout(state, dl);
    let row_sizes = body_line_sizes_with_layout(state, sizes, dl);
    row_spans(font, big, &lines, &row_sizes, dl)
}

/// [`body_row_spans`] 的「已经折好行」版本。
///
/// `lines` 必须是 [`body_lines_with_layout`] 的输出、`sizes` 是**折行后**的
/// 逐行字号（[`body_line_sizes_with_layout`] 的输出），否则字号与行会串位。
pub fn row_spans(
    font: &SystemFont,
    big: Option<&SystemFont>,
    lines: &[layout::Line],
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
) -> Vec<RowSpan> {
    let mut out = Vec::with_capacity(lines.len());
    for (row, line) in lines.iter().enumerate() {
        let f = match (sizes.get(row).copied().unwrap_or(false), big) {
            (true, Some(b)) => b,
            _ => font,
        };
        let left = dl.x as i32;
        let mut x = left;
        let mut has_text = false;
        for run in &line.runs {
            for ch in run.text.chars() {
                if !ch.is_whitespace() {
                    has_text = true;
                }
                x += (f.advance(ch) * DRAW_SCALE).round() as i32;
            }
        }
        out.push(RowSpan {
            left,
            right: x,
            has_text,
        });
    }
    out
}

// ───────────── 两套行号之间的换算（Backlog 选中行/单击命中用） ─────────────

/// **可见行下标**（`state.lines` / Backlog 环缓冲槽项号）→ **画布行下标**。
///
/// # 为什么必须有这个换算
///
/// [`body_lines_with_layout`] 会把 `state.lines` 里的**每一项再折一次行**
/// （一项可能折成 2–3 行），而画布上的高亮、坐标 `dl.line_y(row)` 用的是
/// **折行后**的下标。Backlog 的选中行、单击命中的行盒也是折行后的行号。
///
/// 数据层（`adv_driver::layout_lines_with_cap`）已经按同一个 46 字节规则折过
/// 一次，所以**绝大多数**行「项号 == 画布行号」—— 但这不是恒等式：
/// 任何绕过数据层折行的推入路径（选项行 / 道具行 / 测试里的 `push_line`）
/// 只要超过 46 字节，两者就会错开，错的形状是「高亮画在**上面**一行」。
///
/// 所以这里不假设，直接按与 [`body_lines_with_layout`] **完全相同的循环**
/// 数一遍折行数。两处循环必须同步改（与 `body_line_sizes_with_layout` 同一约束）。
///
/// 超出 `line_cap` 的项返回最后一行的下标（画布上不存在更靠下的行）。
///
/// 取证（为什么「恒等」是错的）见 `docs/101` §3.2。
pub fn canvas_row_of_item(
    lines: &[String],
    item: usize,
    dl: crate::adv_driver::DialogueLayout,
) -> usize {
    let mut row = 0usize;
    for (i, text) in lines.iter().take(dl.line_cap).enumerate() {
        if i == item {
            return row.min(dl.line_cap.saturating_sub(1));
        }
        let wrapped = layout::wrap(text, layout::LINE_BYTES).len().max(1);
        row += wrapped;
        if row >= dl.line_cap {
            break;
        }
    }
    row.min(dl.line_cap.saturating_sub(1))
}

/// **画布行下标**（屏幕行盒）→ **可见行下标** —— [`canvas_row_of_item`] 的反函数。
///
/// 单击某一行时，`backlog::row_at` 交出的是**屏幕行盒**的编号（= 折行后的
/// 画布行号）；而选中行状态记的是槽项号。没有这次换算，「一行折成两行」时
/// 玩家点下面那一行、高亮会落在上面那一行。
///
/// 越界（`row >= line_cap` 或整页没有行）返回 `None`。
pub fn item_of_canvas_row(
    lines: &[String],
    row: usize,
    dl: crate::adv_driver::DialogueLayout,
) -> Option<usize> {
    if row >= dl.line_cap {
        return None;
    }
    let mut start = 0usize;
    for (i, text) in lines.iter().take(dl.line_cap).enumerate() {
        let wrapped = layout::wrap(text, layout::LINE_BYTES).len().max(1);
        if row < start + wrapped {
            return Some(i);
        }
        start += wrapped;
        if start > row {
            break;
        }
    }
    None
}

/// 槽项区间 `[first_item, last_item]` 占用的**画布行区间**（左闭右开）。
///
/// # 为什么需要（Backlog 高亮按「段」）
///
/// 维护者要的「段」是**一页**（名字行 + 正文若干行），而画布高亮的粒度是
/// **折行后的行号**。两者之间隔着一次折行，所以必须按与
/// [`body_lines_with_layout`] **同一个循环**数一遍，不能拿项号当行号，
/// 也不能把「段内每项的折行数」假设成 1。
///
/// 返回 `None` = 区间落在可见行之外 / `last_item < first_item` / 没有这些项。
pub fn canvas_row_range_of_items(
    lines: &[String],
    first_item: usize,
    last_item: usize,
    dl: crate::adv_driver::DialogueLayout,
) -> Option<core::ops::Range<usize>> {
    if last_item < first_item || last_item >= dl.line_cap {
        return None;
    }
    let mut start = 0usize;
    let mut begin: Option<usize> = None;
    let mut end: Option<usize> = None;
    for (i, text) in lines.iter().take(dl.line_cap).enumerate() {
        let wrapped = layout::wrap(text, layout::LINE_BYTES).len().max(1);
        if i == first_item {
            begin = Some(start);
        }
        if i == last_item {
            // 段尾 = 这一项的最后一行之后（不含页尾空槽 —— 空槽是**另一个槽项**）。
            end = Some((start + wrapped).min(dl.line_cap));
            break;
        }
        start += wrapped;
        if start >= dl.line_cap {
            break;
        }
    }
    let begin = begin?;
    // 段被行数上限截断（最后一项没走完）时，段尾就是画布底。
    let end = end.unwrap_or(dl.line_cap).min(dl.line_cap);
    (end > begin).then_some(begin..end)
}

/// 当前对白**每行的可见字数**（转义已剔除），交给 [`Typewriter`] 用。
///
/// 与 [`body_lines`] 走同一个 wrap，所以两边的行划分一定一致。
#[allow(
    dead_code,
    reason = "打字机逻辑已完成，接线点在 modes/adv.rs（不在本任务写权限内），见 typewriter 模块文档的接线清单"
)]
pub fn page_line_counts(state: &AdvState) -> Vec<usize> {
    page_line_counts_with_layout(state, layout_for_state(state))
}

/// [`page_line_counts`] 的显式版式版本。
///
/// Backlog 的「每行字数」必须与它**自己的**版式（[`DialogueLayout::BACKLOG`]）
/// 用同一个 `line_cap` 算，否则打字机会按旁白的 17 行去切页 ——
/// 行数碰巧也都是 17，所以这条错**不会自己暴露**，只会让行划分和绘制错位。
pub fn page_line_counts_with_layout(
    state: &AdvState,
    dl: crate::adv_driver::DialogueLayout,
) -> Vec<usize> {
    body_lines_with_layout(state, dl)
        .iter()
        .map(|l| l.text().chars().count())
        .collect()
}

/// 带打字机的文字层：只画已经「打出来」的字，且逐字按淡入 alpha 混合。
///
/// # 与 [`render_adv_layer_with`] 的关系
///
/// 说话人名字**不参与打字**（原版名字在人名框里，不是逐字对象），
/// 所以那张 `name` 照旧走 `render::draw_lines`。
/// 正文则逐字算 alpha，见 [`draw_body_lines_typed`]。
#[allow(
    dead_code,
    reason = "打字机逻辑已完成，接线点在 modes/adv.rs（不在本任务写权限内），见 typewriter 模块文档的接线清单"
)]
pub fn render_adv_layer_typed(
    font: &SystemFont,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
) -> Canvas {
    // 正式对白页**没有**逐行字号：整页统一走小号。
    //
    // 这不是简化 —— 原版对白页的 17 个文本对象同样从不用大字 HFONT，
    // 只有 backlog（历史回顾）那一路才按 `AdvScene+0xF048` 的每槽 1 bit
    // 逐行选字体（`0x00425FEB`-`0x00426031`，见 [`render_adv_layer_typed_sized`]）。
    // `\FontSize` 在 313 份剧本里出现 **0 次**，所以这条分支在实战里恒为小号。
    render_adv_layer_typed_sized(font, None, state, typing, speakers, &[])
}

/// 带**逐行字号**的版本：backlog（历史回顾）用。
///
/// # 为什么必须有这个版本（而不是整页统一放大）
///
/// 原版 `0x425FA0` 的渲染循环**逐行**做「读位 → 选 HFONT → `SetFont` → `ResetText`」：
///
/// ```text
/// 00425FEB  cmp      edi, 0x64                       ; 槽号 >= 100 ⇒ 回绕到 0
/// 00425FF2  push     edi
/// 00425FF3  mov      ecx, esi
/// 00425FF5  call     0x426500                        ; 读第 edi 槽的属性位
/// 00425FFA  mov      eax, dword ptr [esi + eax*4 + 0x25D0] ; [小号|大号] HFONT
/// 00426001  mov      ecx, dword ptr [esi + 0x24]     ; CGMan*
/// 00426005  call     dword ptr [0x4D307C]            ; CGMan::SetFont(hfont)
/// 00426016  lea      edx, [esi + ecx*4 + 0x26BC]     ; 该槽文本（stride 0x204）
/// 00426022  call     ebp                             ; [0x4D3078] = CGMan::ResetText
/// 00426028  add      ebx, 4                          ; 下一个句柄（[esi+0x2668] 起）
/// 0042602B  inc      edi                            ; 下一槽
/// 00426031  jne      0x425FEB                        ; ↑ 循环体首
/// ```
///
/// `SetFont`（`0x00426005`）在 `ResetText`（`0x00426022`）**之前**、
/// 且两者都在循环体内 —— 所以同一屏里「小字行、大字行、小字行」
/// 是原版支持的真实状态。整页统一（全小或全大）**不等价**。
///
/// 循环结束后 `0x00426043`-`0x0042605F` 把**剩余**行用 `0x4EBE0C`
/// （空串）清掉，那一段**不**调 `SetFont` —— 清空不需要字体。
///
/// # 行距**不**随字号变（这是原版行为，不是遗漏）
///
/// 17 个文本对象的 y 在**创建时**就定死了（`y = 0x64 + i*0x18`，
/// 即 100 + 24i），此后 `0x425FA0` 全程从不写坐标 —— 它只调
/// `SetFont` 与 `ResetText`。所以原版就是把 40 px 的字形塞进 24 px 的
/// 固定行槽里，相邻大字行会重叠。这里照抄，不"修正"。
///
/// # 参数
///
/// * `big` —— 大号字体（`BIG_CELL_HEIGHT`）。`None` 时所有行退回 `font`
///   （等价于原版**没有**大号 HFONT 的降级，不会 panic）。
/// * `sizes` —— 每行是否用大字，`true` = 大字。**下标是 `state.lines` 的项号
///   （折行前），不是折行后的行号** —— [`body_line_sizes`] 负责把它展开到
///   与 [`body_lines`] 相同的行划分上。短于 `state.lines` 时缺的按小字。
pub fn render_adv_layer_typed_sized(
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
    sizes: &[bool],
) -> Canvas {
    render_adv_layer_typed_sized_with_layout(
        font,
        big,
        state,
        typing,
        speakers,
        sizes,
        layout_for_state(state),
    )
}

/// [`render_adv_layer_typed_sized`] 的显式版式版本 —— **Backlog 走这条**。
///
/// # 版式不从这个 `state` 里猜
///
/// 上面的包装用 `state.dialogue_kind` 选版式，那是给**脚本块**用的。
/// Backlog 没有块类型码，硬要表达它就被迫伪造一个 `kind`（上一轮伪造
/// `"0"` → 借用旁白 `(96, 100)` → 整页溢出 `BS_WIN`）。
///
/// 这里由调用方显式给 `dl`，与 [`render_adv_layer_typed_sized`] 的
/// 唯一区别就是「版式从哪来」；字重、逐行字号、名字条判据全部沿用，
/// 所以 Backlog 的「每槽 1 bit 大字」（`docs/re_map/…S2-1b`）不会丢。
pub fn render_adv_layer_typed_sized_with_layout(
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
) -> Canvas {
    render_adv_layer_typed_sized_with_layout_highlighted(
        font, big, state, typing, speakers, sizes, dl, None,
    )
}

/// [`render_adv_layer_typed_sized_with_layout`] + **一行高亮**（Backlog 选中行用）。
///
/// `highlight = Some((row, color_index))` 时，第 `row` 行（**折行后**的行号，
/// 与 [`DialogueLayout::line_y`] 同一套下标）的每个字形改用
/// `color_index` 指定的 `Font.tbl` 色，行内原有的 `\c(n)` 被覆盖。
///
/// # 为什么单独开一个函数而不是给旧函数加参数
///
/// 旧函数的 5 个调用点（ADV 正文页 / 选项文字 / 其它）都不该被这件事影响，
/// 加一个 `Option` 参数会让它们全部要改一行 `, None`。多一层包装零成本，
/// 而且让「只有 Backlog 那条路径会高亮」在类型上就成立。
///
/// # 为什么高亮只改色、不改字体/透明度
///
/// 原版 `\c(n)` 的效果就是把该 run 的每个字形换成色表里的颜色
/// （`fmt_font::render::color_for_index`）。打字机的逐字 alpha 与逐行字号
/// 是**另一条**通道，两者互不影响 —— 高亮行照样要按打字机进度淡入。
pub fn render_adv_layer_typed_sized_with_layout_highlighted(
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
    highlight: Option<(usize, u8)>,
) -> Canvas {
    render_adv_layer_typed_sized_with_layout_highlighted_rows(
        font,
        big,
        state,
        typing,
        speakers,
        sizes,
        dl,
        highlight.map(|(row, index)| (row..row.saturating_add(1), index)),
    )
}

/// [`render_adv_layer_typed_sized_with_layout_highlighted`] 的**整段**版本。
///
/// `highlight = Some((rows, color_index))` 时，`rows`（**折行后**的行号区间，
/// 左闭右开）里的每一行都改用 `color_index` 指定的色。
///
/// # 为什么是「区间」而不是「一串行号」
///
/// Backlog 的「段」在环缓冲里是**连续的一串槽**（名字行 + 正文第 1..n 行），
/// 折行之后在画布上仍然是连续的若干行 ⇒ 区间就够，不必传 `Vec`。
/// 传 `Vec` 会让「段不连续」变成一种**可表达**的状态，而它不该存在
/// （维护者：「要分成段」—— 一页就是一段）。
pub fn render_adv_layer_typed_sized_with_layout_highlighted_rows(
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
    highlight: Option<(core::ops::Range<usize>, u8)>,
) -> Canvas {
    let mut canvas = Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT);

    if state.finished {
        return canvas;
    }

    let lines = body_lines_with_layout(state, dl);
    let rows = body_line_sizes_with_layout(state, sizes, dl);
    draw_body_lines_typed(&mut canvas, font, big, &lines, typing, dl, &rows, highlight);

    // 说话人名字：原版在 (172, 349)，不参与逐字。
    //
    // `@0(` 旁白**没有名字条** —— 不是我们偷懒，exe 里 17 行那一段
    // 整段 0x6E 字节没有任何 `ResetText` 调用（`docs/72` §3.2）。
    // 判据用 `dl.name_bar`，**不另写 `if kind == "0"`**：两处判据会漂。
    if dl.name_bar {
        if let Some(n) = state.speaker {
            let name = speaker_name(n, speakers);
            draw_speaker_name(&mut canvas, font, &name);
        }
    }

    canvas
}

/// 按打字机进度画正文。
///
/// # 为什么不用 [`render::draw_lines`]
///
/// 那个函数要么画整个字（覆盖率不缩放），要么全不画 —— 没有「半透明的字」。
/// 而原版每个字都带独立淡入（`vtbl_glyph+20` 传 `0x1000000` 与
/// `HIBYTE(glyph+120)`，即 alpha）。这里把覆盖率和 alpha 相乘后直接调
/// [`Canvas::blend`]，是唯一能表达逐字 alpha 的路径。
///
/// # 字序
///
/// 打字机的下标是**行内可见字数**（转义已剔除）。这里按
/// `line.runs` 顺序展开字符、跨 run 递增同一个下标 —— 与
/// [`layout::Line::text`] 的字符序完全一致，所以
/// [`page_line_counts`] 给出的字数在这里数得回来。
fn draw_body_lines_typed(
    canvas: &mut Canvas,
    font: &SystemFont,
    big: Option<&SystemFont>,
    lines: &[layout::Line],
    typing: &Typewriter,
    dl: crate::adv_driver::DialogueLayout,
    sizes: &[bool],
    highlight: Option<(core::ops::Range<usize>, u8)>,
) -> usize {
    let mut drawn = 0usize;

    for (row, line) in lines.iter().enumerate() {
        let spec = OneRowSpec {
            font,
            big,
            line,
            use_big: sizes.get(row).copied().unwrap_or(false),
            highlight_color: highlight_color_at(highlight.as_ref(), row),
            x: dl.x as i32,
            y: dl.line_y(row) as i32,
            typing,
            row,
        };
        drawn += render_one_row(canvas, &spec).drawn;
    }

    drawn
}

// ───────────── 段 1：**单行渲染**的唯一入口 ─────────────

/// 画一行所需的**全部**输入（画布本身另传）。
///
/// # 为什么抽成结构体而不是 10 个位置参数
///
/// 10 个参数里有一半是 `i32`（`x` / `y` / `row`），位置传参时
/// 「把 `x` 和 `y` 写反」编译得过、golden 也会红 —— 但排查时看不出是谁的错。
/// 结构体让每个值都带上名字，也让「按行缓存」那条路径可以**只换原点**
/// （整页路径 `y = dl.line_y(row)`，行画布路径 `y = 0`）而共用同一份代码。
///
/// # 跨行累加量：**一个都没有**（这是抽函数能逐字节等价的前提）
///
/// 整页循环原本每个像素相关的量都是**行内**的：
///
/// | 量 | 作用域 | 依据 |
/// |---|---|---|
/// | `x`（x 游标） | 每行重置为 `dl.x` | 循环体内 `let mut x = dl.x as i32` |
/// | `index`（打字机下标） | 每行重置为 0 | 循环体内 `let mut index = 0usize` |
/// | `y` | 每行由 `dl.line_y(row)` 算出 | 原版 17 个文本对象的 y 在创建时定死 |
/// | `f`（字体） | 每行由 `sizes[row]` 选 | `0x00425FF8` 逐行 `SetFont` |
///
/// 唯一的跨行量是 `drawn`，而它只是**返回计数**、不参与任何像素运算，
/// 所以改成「逐行返回、外层累加」是等价的（`draw_body_lines_typed` 就是这么做的）。
pub struct OneRowSpec<'a> {
    /// 小号字体（正文 `BODY_CELL_HEIGHT`）。
    pub font: &'a SystemFont,
    /// 大号字体（`BIG_CELL_HEIGHT`）。`None` = 加载失败，所有行退回小号。
    pub big: Option<&'a SystemFont>,
    /// 这一行的折行结果（转义已剥离、`\c(n)` 已分组）。
    pub line: &'a layout::Line,
    /// 是否用大号（`sizes[row]`）。
    pub use_big: bool,
    /// 高亮色（RGB）。`Some` 时覆盖行内 `\c(n)`。
    pub highlight_color: Option<[u8; 3]>,
    /// 行起点 x（整页 = `dl.x`；行画布 = 同一个 `dl.x`，见 [`RowCache`]）。
    pub x: i32,
    /// 行顶 y（整页 = `dl.line_y(row)`；行画布 = `0`）。
    pub y: i32,
    /// 打字机（逐字 alpha）。
    pub typing: &'a Typewriter,
    /// 这一行在打字机里的行号（`typing.alpha` 的第一个参数）。
    pub row: usize,
}

/// [`render_one_row`] 的结果。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OneRowDraw {
    /// 实际对齐到字形的字符数（原 [`draw_body_lines_typed`] 的返回值口径）。
    pub drawn: usize,
    /// 这一行**字形墨迹**的包围盒（左闭右开，目标画布坐标）：`(x0, y0, x1, y1)`。
    /// `None` = 这一行一个像素都没有。
    pub ink: Option<(i32, i32, i32, i32)>,
    /// 有没有墨迹落在目标画布**外**（被 [`Canvas::blend`] 静默裁掉）。
    ///
    /// 行缓存靠它判断「这条行画布能不能代表整行」：只要有任何一笔被裁掉，
    /// 这条行画布就不完整，必须退回整页直画（见 [`RowCache`]）。
    pub clipped: bool,
}

/// 画**一行**正文 —— 整页路径与按行缓存路径的**唯一**落笔点。
///
/// 逐字做四件事，顺序与整页实现完全相同（所以 golden 逐字节相同）：
/// 1. `typing.alpha(row, index)` 取逐字淡入；
/// 2. `f.rasterize_supersampled` 取字形；
/// 3. [`draw_glyph_alpha`] 把覆盖率乘 alpha 后混合；
/// 4. `x += (f.advance(ch) * DRAW_SCALE).round()`。
///
/// 逐行选字体的判据与 `0x00425FF8` 的 `[esi + eax*4 + 0x25D0]` 一一对应；
/// `big` 缺失时降级为小号（不 panic、不画空白）。
pub fn render_one_row(canvas: &mut Canvas, spec: &OneRowSpec<'_>) -> OneRowDraw {
    // 逐行选字体 —— 对应 0x00425FF8 的 `[esi + eax*4 + 0x25D0]`。
    let f = match (spec.use_big, spec.big) {
        (true, Some(b)) => b,
        _ => spec.font,
    };
    let mut out = OneRowDraw::default();
    let mut x = spec.x;
    let mut index = 0usize;

    for run in &spec.line.runs {
        // 高亮行：整行改用色表里的那个色（行内 `\c(n)` 被覆盖）。
        let color = spec
            .highlight_color
            .unwrap_or_else(|| render::color_for_index(run.color));
        for ch in run.text.chars() {
            let alpha = spec.typing.alpha(spec.row, index);
            if alpha > 0 {
                if let Some(bmp) = f.rasterize_supersampled(ch, SUPERSAMPLE) {
                    // 墨迹包围盒只在**真有不透明像素**时扩张。
                    //
                    // 走 `ink_pixels()` 而不是直接拿位图尺寸：空白字形（如空格）
                    // 的位图是一个透明大框，拿它当墨迹会把「这一行有墨」和
                    // 「这一行溢出行槽」双双误判 —— 前者让后面的行白白退回直画，
                    // 后者让整页永远用不上缓存。位图很小（20×40），且这条路径
                    // 只在**栅格化发生的那一帧**（缓存未命中 / 大字节直画）才走。
                    if bmp.ink_pixels() > 0 {
                        let (gx, gy) = (x + bmp.left, spec.y + bmp.top);
                        let (gx2, gy2) = (gx + bmp.width as i32, gy + bmp.height as i32);
                        out.ink = Some(match out.ink {
                            None => (gx, gy, gx2, gy2),
                            Some((ix0, iy0, ix1, iy1)) => {
                                (ix0.min(gx), iy0.min(gy), ix1.max(gx2), iy1.max(gy2))
                            }
                        });
                        if gx < 0
                            || gy < 0
                            || gx2 > canvas.width as i32
                            || gy2 > canvas.height as i32
                        {
                            out.clipped = true;
                        }
                    }
                    draw_glyph_alpha(canvas, &bmp, x, spec.y, color, alpha, DRAW_SCALE);
                    out.drawn += 1;
                }
            }
            x += (f.advance(ch) * DRAW_SCALE).round() as i32;
            index += 1;
        }
    }

    out
}

/// 第 `row` 行的高亮色号（`None` = 这一行不高亮）。
///
/// 判据是**折行后的行号**，与 `dl.line_y(row)` 同一套下标 ——
/// 用 `state.lines` 的项号会让「一行折成两行」时高亮跑到隔壁行。
fn highlight_index_at(
    highlight: Option<&(core::ops::Range<usize>, u8)>,
    row: usize,
) -> Option<u8> {
    match highlight {
        Some((hrows, index)) if hrows.contains(&row) => Some(*index),
        _ => None,
    }
}

fn highlight_color_at(
    highlight: Option<&(core::ops::Range<usize>, u8)>,
    row: usize,
) -> Option<[u8; 3]> {
    highlight_index_at(highlight, row).map(render::color_for_index)
}

/// 画一个字形，并把覆盖率乘上 `alpha`（`0..=255`）。
///
/// 搬的是 [`Canvas::draw_glyph`] 的 1 倍分支（`scale == 1.0`），
/// 只多了一步 `coverage * alpha / 255`。不复用是因为那个函数不接受 alpha，
/// 而给 `fmt-font` 加参数属于改 `crates/`，不在本任务范围内
/// （如果将来要加，符合同一个理由：这个需求会反复出现）。
fn draw_glyph_alpha(
    canvas: &mut Canvas,
    bmp: &GlyphBitmap,
    x: i32,
    y: i32,
    color: [u8; 3],
    alpha: u8,
    scale: f32,
) {
    // 这里只支持 1 倍绘制（DRAW_SCALE = 1.0）。放大路径是调试用的，
    // 打字机不需要；真要用时按 `Canvas::draw_glyph` 的最近邻分支照抄一份。
    debug_assert!((scale - 1.0).abs() < f32::EPSILON, "打字机只按 1 倍绘制");
    for row in 0..bmp.height {
        for col in 0..bmp.width {
            let cov = bmp.coverage(col, row);
            if cov == 0 {
                continue;
            }
            let scaled = (u32::from(cov) * u32::from(alpha) / 255) as u8;
            canvas.blend(
                x + bmp.left + col as i32,
                y + bmp.top + row as i32,
                color,
                scaled,
            );
        }
    }
}

// ============= 段 2：Backlog 文字层的**按行缓存** =============

/// 一行缓存的键 —— **决定这一行画布能不能复用**的全部输入。
///
/// # 字段与理由
///
/// | 字段 | 为什么必须在键里 |
/// |---|---|
/// | `line`（[`layout::Line`]：`raw` + `runs{color,text}`） | 行文本与 `\c(n)` **逐段字色**；`Line` 自带 `PartialEq`，整行比对不会漏字段 |
/// | `big` | 字号档位（逐行 `SetFont`，`0x00425FF8`）—— 同文本大/小两版像素不同 |
/// | `highlight` | 高亮色号（`\c(4)` 覆盖整行）；`None` 与 `Some(0)`（白）**必须不同键**，否则「取消高亮」那一帧会命中旧的高亮画布 |
/// | `x` | 行起点 x（`dl.x`）。字形按**绝对 x** 落笔（行画布与整页共用同一条），换版式/换窗时 x 变，键必须跟着变 |
/// | `font` | 字体身份 = 小号+大号两条路径的**路径 + `cell_height`** 哈希（见 [`font_identity`]）。换了字体文件或换了 `-cHeight` 必须失效 |
/// | `alpha` | 这一行**逐字**的淡入 alpha（`Typewriter::alpha`）。打字机推进时只有当前行的 alpha 在变，所以只有它未命中 |
///
/// # 为什么 `dl.line_y(row)` **不在**键里
///
/// 行画布是**行内坐标**：字形一律画在 `y = 0` 起，合成时再用
/// `dl.line_y(row)` 当目标 y（[`copy_rows_into`]）。`line_y` 是**合成位置**，
/// 不是**画布内容** —— 把它放进键等于把「内容」和「位置」混成一件事。
///
/// 后果是硬的：Backlog 翻一格时内容整体平移一个槽（第 k 行 = 原来的
/// 第 k+1 行），`line_y` 全部变了。若它在键里，翻一格的命中数就是
/// **0 hit / 17 miss**，正好与「翻一格只有 1 行未命中」的验收相反。
///
/// 位置正确性不靠键保证，而靠**合成时用同一个 `dl.line_y(row)`**：
/// 命中的画布一定被放到这一行该在的地方（`backlog_text_starts_at_y_36`
/// 一类测试钉的就是这条）。`scroll_by_one_row_hits_sixteen_misses_one`
/// 另外钉住「键里不能有 y」这个决定本身。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowKey {
    /// 行文本 + 逐段字色（`\c(n)`）。
    pub line: layout::Line,
    /// 是否大号。
    pub big: bool,
    /// 高亮色号（`None` = 不高亮）。
    pub highlight: Option<u8>,
    /// 行起点 x。
    pub x: i32,
    /// 字体身份（[`font_identity`]）。
    pub font: u64,
    /// 逐字 alpha。
    pub alpha: Vec<u8>,
}

impl RowKey {
    /// 这一行**可见字数**（alpha > 0 的字的个数）。
    ///
    /// 键里存的是逐字 alpha 而不是这个计数：逐字淡入期间（`0 < alpha < 255`）
    /// 计数**不变**而像素**在变** —— 只存计数会让淡入动画卡在第一帧。
    /// 这个计数只是给测试/日志看的派生量。
    #[allow(
        dead_code,
        reason = "行缓存的观测口：生产路径不需要，测试与 measure_row_cache_perf 用它解释 key"
    )]
    pub fn visible_chars(&self) -> usize {
        self.alpha.iter().filter(|&&a| a > 0).count()
    }
}

/// 一帧里行缓存的命中情况（给测试与性能统计用）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RowCacheStats {
    /// 命中：直接复用缓存画布。
    pub hits: usize,
    /// 未命中：栅格化到行画布、写回缓存。
    pub misses: usize,
    /// 退回**整页直画**的行数（行画布会裁掉墨迹，或目标行槽已被上一行溢出）。
    pub direct: usize,
}

impl RowCacheStats {
    /// 参与统计的总行数。
    #[allow(
        dead_code,
        reason = "行缓存的观测口：测试用它断言「17 行都被统计到」"
    )]
    pub fn rows(&self) -> usize {
        self.hits + self.misses + self.direct
    }
}

/// 一条缓存：键 + 行画布（640 x `dl.line_height`，行内坐标）。
#[derive(Debug, Clone)]
struct RowEntry {
    key: RowKey,
    canvas: Canvas,
    /// 最近一次使用的序号（LRU 淘汰用）。
    last_used: u64,
}

/// Backlog 文字层的**按行缓存**。
///
/// # 它嵌在哪一层
///
/// ```text
/// TextLayerKey（整屏一级缓存，mod.rs）
///   - RowCache（本结构，逐行二级缓存）
///        - render_one_row（单行渲染）
/// ```
///
/// 一级缓存判「整屏一个字节都没变」，所以翻一格时它必然失配、整页重画。
/// 二级缓存接住的正是这种「只翻一格」的场景：17 行里 16 行的**内容**没变
/// （只是 y 平移了一个槽），复用之。
///
/// # 为什么命中的合成是**逐字节拷贝**而不是 alpha 混合
///
/// [`Canvas::blend`] 是「非预乘 src-over、画布内部存预乘」，拿它去合成一张
/// 预乘的行画布会把 src 的 RGB **再乘一次 alpha**（半透明边缘直接变暗）。
/// 而这里连混合都不需要：
///
/// * 行画布里的字形是**从透明底**开始按 `blend` 累积的；
/// * 合成前，目标行槽 `[y, y + line_height)` 在页面画布上**全是 alpha 0**
///   （用单调推进的 `clean_from` 保证，见 [`draw_body_rows_cached`]）；
/// * `blend` 作用在 `dst == 0` 的像素上，结果**恒等于** src 本身。
///
/// 所以「拷过去」与「当场按同样顺序 blend 一遍」逐字节相同 ——
/// 这是本缓存**不需要任何 ±1 容差**的原因，也是 golden 与
/// `row_cache_matches_uncached_pixels` 都要求严格相等的前提。
///
/// # 容量
///
/// 固定 = 可见行数上限（[`DialogueLayout::line_cap`]），不随翻页增长；
/// 满了按 LRU 淘汰。换版式（`line_cap` 变）时整表清空。
#[derive(Debug, Clone, Default)]
pub struct RowCache {
    entries: Vec<RowEntry>,
    capacity: usize,
    clock: u64,
    stats: RowCacheStats,
}

impl RowCache {
    /// 空缓存。
    pub fn new() -> Self {
        Self::default()
    }

    /// 最近一帧的命中统计。
    #[allow(
        dead_code,
        reason = "行缓存的观测口：测试/性能测量用它断言命中数，生产路径只写 stats 字段"
    )]
    pub fn stats(&self) -> RowCacheStats {
        self.stats
    }

    /// 当前缓存了多少行。
    #[allow(
        dead_code,
        reason = "行缓存的观测口：容量上界测试要断言 len() <= line_cap"
    )]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否一条都没有。
    #[allow(dead_code, reason = "与 len() 配对的惯用接口，测试里一并钉住")]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 容量上界（= 上一帧的 `dl.line_cap`）。
    #[allow(
        dead_code,
        reason = "行缓存的观测口：容量上界测试要断言它等于 line_cap"
    )]
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// 设定容量。**变了就整表清空** —— 行画布高度与「可见行数」同源，
    /// 版式一换（对白 3 行 / Backlog 17 行），旧画布的行槽也不再可信。
    pub fn set_capacity(&mut self, capacity: usize) {
        if self.capacity != capacity {
            self.entries.clear();
            self.capacity = capacity;
        }
    }

    /// 清空整表。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    fn begin_frame(&mut self, capacity: usize) {
        self.set_capacity(capacity);
        self.stats = RowCacheStats::default();
    }

    /// 查键；命中则刷新 LRU 并返回下标。
    fn lookup(&mut self, key: &RowKey) -> Option<usize> {
        let idx = self.entries.iter().position(|e| &e.key == key)?;
        self.clock += 1;
        let now = self.clock;
        self.entries[idx].last_used = now;
        Some(idx)
    }

    /// 写回一条；满了按 LRU 淘汰。
    fn insert(&mut self, key: RowKey, canvas: Canvas) {
        if self.capacity == 0 {
            return;
        }
        if self.entries.len() >= self.capacity {
            if let Some((idx, _)) = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.last_used)
            {
                self.entries.swap_remove(idx);
            }
        }
        self.clock += 1;
        let last_used = self.clock;
        self.entries.push(RowEntry {
            key,
            canvas,
            last_used,
        });
    }
}

/// 字体身份：小号 + 大号两条路径的「文件 + 单元格高」。
///
/// `cell_height` 就是原版 `CreateFontA(cHeight = -N)` 的 `N`
/// （见 [`fmt_font::BODY_CELL_HEIGHT`] / [`fmt_font::BIG_CELL_HEIGHT`]），
/// 所以它加上路径能唯一确定「字形从哪来、多大」。
///
/// 不用 `as *const _ as usize` 那种地址身份：字体对象可以换一份实例
/// （同路径同尺寸重新加载）而字形完全一样，地址一变就白丢整表缓存。
pub fn font_identity(font: &SystemFont, big: Option<&SystemFont>) -> u64 {
    fn feed(mut h: u64, bytes: &[u8]) -> u64 {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
        h
    }
    fn one(h: u64, f: &SystemFont) -> u64 {
        let h = feed(h, f.path().to_string_lossy().as_bytes());
        feed(h, &f.cell_height().to_bits().to_le_bytes())
    }
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    h = one(h, font);
    match big {
        Some(b) => feed(one(feed(h, b"\x01"), b), b""),
        None => feed(h, b"\x00"),
    }
}

/// 这一行逐字的 alpha（打字机）。
fn row_alphas(typing: &Typewriter, row: usize, line: &layout::Line) -> Vec<u8> {
    let n: usize = line.runs.iter().map(|r| r.text.chars().count()).sum();
    (0..n).map(|i| typing.alpha(row, i)).collect()
}

/// 把一张行画布整行拷到页面画布的 `y` 处（**逐字节**，不做混合）。
///
/// 调用方必须自证「页面 `[y, y + src.height)` 全是 alpha 0」——
/// [`draw_body_rows_cached`] 用单调推进的 `clean_from` 保证这一点。
/// 在透明底上 blend 等于原样写入，所以拷贝与逐笔重画等价。
///
/// # 为什么整行拷、不按墨迹包围盒缩范围（实测结论，别再"优化"）
///
/// 试过两种更省的写法：①只拷墨迹包围盒的矩形；②只拷墨迹的行区间。
/// release 下两者**都没有更快**（1.60 / 1.90 ms vs 整行 1.37 ms，同一台机器
/// 交替测；单次测量有 ±15% 抖动，所以只能说"没测得收益"而不是"确定更慢"）。
/// 24 行 × 17 次的短拷贝把小段拷贝的调用开销放大了，而整行只要 61 KB。
/// 所以这里保持「一行一条 `copy_from_slice`」——也是最简单、最难写错的形状。
fn copy_rows_into(page: &mut Canvas, src: &Canvas, y: i32) {
    debug_assert_eq!(src.width, page.width, "行画布必须与页面同宽");
    if y < 0 || y as u32 >= page.height {
        return;
    }
    let stride = src.width as usize * 4;
    let rows = src.height.min(page.height - y as u32) as usize;
    for r in 0..rows {
        let dst_y = y as usize + r;
        let src_at = r as usize * stride;
        let dst = dst_y * stride;
        page.pixels[dst..dst + stride].copy_from_slice(&src.pixels[src_at..src_at + stride]);
    }
}

/// 逐行缓存地画正文（[`draw_body_lines_typed`] 的按行缓存版）。
///
/// # 逐行的三种走法（顺序即像素顺序，与整页直画完全一致）
///
/// ```text
/// for row in 0..lines.len():
///     y = dl.line_y(row)
///     if 目标行槽 [y, y+line_height) 还没被任何墨迹碰过（y >= clean_from）:
///         if 缓存命中          -> 拷回去                      (hit)
///         else 栅格化到行画布:
///              if 行画布没裁掉墨迹 -> 写回缓存 + 拷回去       (miss)
///              else                -> 落到下面的直画
///     直画: render_one_row(page, ..., y = dl.line_y(row))    (direct)
/// ```
///
/// `clean_from` 是**单调推进**的「干净线」：页面画布从全透明开始，
/// 一行画完（或拷完）后它下面那一段仍是空的，所以 `clean_from = y + line_height`;
/// 除非这一行**溢出**了行槽（40 px 大字塞进 24 px 槽，原版就是这样，不"修正"），
/// 那就把 `clean_from` 推到这个字形的下沿，让后面被压到的行**必须直画**。
///
/// 这条规则是「重叠也逐字节正确」的全部秘密：任何一行只要它的行槽不是干净的，
/// 就老老实实按原顺序 blend，一像素都不重复采样。
#[allow(clippy::too_many_arguments)]
fn draw_body_rows_cached(
    page: &mut Canvas,
    cache: &mut RowCache,
    font: &SystemFont,
    big: Option<&SystemFont>,
    lines: &[layout::Line],
    typing: &Typewriter,
    dl: crate::adv_driver::DialogueLayout,
    sizes: &[bool],
    highlight: Option<&(core::ops::Range<usize>, u8)>,
) -> RowCacheStats {
    cache.begin_frame(dl.line_cap);
    // 行槽高按字算；`line_height == 0` 只可能来自被写坏的版式，兜一下。
    let band = dl.line_height.max(1);
    let font_id = font_identity(font, big);
    let mut clean_from: i32 = 0;
    let mut stats = RowCacheStats::default();

    for (row, line) in lines.iter().enumerate() {
        let y = dl.line_y(row) as i32;
        let use_big = sizes.get(row).copied().unwrap_or(false);
        let hl_index = highlight_index_at(highlight, row);
        let hl_color = hl_index.map(render::color_for_index);

        if y >= clean_from {
            let key = RowKey {
                line: line.clone(),
                big: use_big,
                highlight: hl_index,
                x: dl.x as i32,
                font: font_id,                alpha: row_alphas(typing, row, line),
            };
            if let Some(idx) = cache.lookup(&key) {
                copy_rows_into(page, &cache.entries[idx].canvas, y);
                stats.hits += 1;
                // 缓存的条目**一定**没裁过墨迹（见下面的 `!drawn.clipped`），
                // 所以这一行的墨迹全在 [y, y + band) 内，干净线直接推到这里。
                clean_from = y + band as i32;
                continue;
            }

            let mut row_canvas = Canvas::new(SCREEN_WIDTH, band);
            let spec = OneRowSpec {
                font,
                big,
                line,
                use_big,
                highlight_color: hl_color,
                x: dl.x as i32,
                y: 0,
                typing,
                row,
            };
            let drawn = render_one_row(&mut row_canvas, &spec);
            if !drawn.clipped {
                copy_rows_into(page, &row_canvas, y);
                cache.insert(key, row_canvas);
                stats.misses += 1;
                clean_from = y + band as i32;
                continue;
            }
        }

        let spec = OneRowSpec {
            font,
            big,
            line,
            use_big,
            highlight_color: hl_color,
            x: dl.x as i32,
            y,
            typing,
            row,
        };
        let drawn = render_one_row(page, &spec);
        stats.direct += 1;
        if let Some((_x0, _y0, _x1, y1)) = drawn.ink {
            clean_from = clean_from.max(y1);
        }
    }

    cache.stats = stats;
    stats
}

/// [`render_adv_layer_typed_sized_with_layout_highlighted_rows`] 的**按行缓存**版。
///
/// 像素结果与不带缓存的那条**逐字节相同**（`row_cache_matches_uncached_pixels`
/// 与段 1 的 golden 一起钉住）；区别只在「有多少行是重画的」。
/// 缓存本身由调用方持有（`AdvScene::backlog_row_cache`），所以翻页时不必重建。
///
/// # 为什么不给旧函数加一个 `Option<&mut RowCache>` 参数
///
/// 旧函数的 7 个调用点（对白页 / 选项文字 / 十几个测试）都不该被这件事影响；
/// 多一层包装零成本，而且让「只有 Backlog 那条路径走行缓存」在类型上就成立。
#[allow(clippy::too_many_arguments)]
pub fn render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
    cache: &mut RowCache,
    font: &SystemFont,
    big: Option<&SystemFont>,
    state: &AdvState,
    typing: &Typewriter,
    speakers: Option<&crate::speakers::SpeakerNames>,
    sizes: &[bool],
    dl: crate::adv_driver::DialogueLayout,
    highlight: Option<(core::ops::Range<usize>, u8)>,
) -> Canvas {
    let mut canvas = Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT);

    if state.finished {
        cache.stats = RowCacheStats::default();
        cache.clear();
        return canvas;
    }

    let lines = body_lines_with_layout(state, dl);
    let rows = body_line_sizes_with_layout(state, sizes, dl);
    draw_body_rows_cached(
        &mut canvas,
        cache,
        font,
        big,
        &lines,
        typing,
        dl,
        &rows,
        highlight.as_ref(),
    );

    // 名字条在正文**之后**画，且 y 远离正文（`(172, 349)`），
    // 所以它不影响上面那条「干净线」的推导。
    if dl.name_bar {
        if let Some(n) = state.speaker {
            let name = speaker_name(n, speakers);
            draw_speaker_name(&mut canvas, font, &name);
        }
    }

    canvas
}

/// 说话人编号 → 显示名。
///
/// # 数据来源（2026-12-03 解出）
///
/// `ga_base.tbl:BASE.ADV_SYS` → `adv_sys.tbl` 的 `SPEAKER` 段，70 条。
/// 键是 3 位十进制字符串，值是 GBK 人名。见 [`crate::speakers`]。
///
/// # 为什么保留占位分支
///
/// 名表可能缺号（脚本里出现了表里没有的编号）。这时显示 `#n`
/// 比显示空白好 —— 至少能看出"编号确实传进来了"，
/// 而不是伪造一个名字（章程第二条：宁可交白卷也不要猜）。
fn speaker_name(n: u32, speakers: Option<&crate::speakers::SpeakerNames>) -> String {
    match speakers {
        Some(sp) => sp.get_or_placeholder(n),
        None => format!("#{n}"),
    }
}

/// 游戏的四个模式（负责人说明，见 `docs/21-游戏模式与状态机.md`）。
///
/// 游戏不是"一条 ADV 线"，而是四种模式互相切换，共用同一套资源，
/// 但 UI 布局、输入方式、渲染内容完全不同。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameMode {
    /// 剧情：ADV 对话推进。**默认模式。**
    #[default]
    Story,
    /// 舰内游走（自由行动）：在舰船内部走动、触发事件。
    ShipWalk,
    /// 战斗。
    Battle,
    /// 过场动画。
    Cutscene,
}

impl GameMode {
    /// 该模式下常驻显示的 UI 窗口键。
    ///
    /// 该模式**常驻**显示哪些窗口。
    ///
    /// # 这一段 2026-12-03 经 IDA 验证，已从 [D] 级升级为 [A] 级
    ///
    /// 四个返回值**全部有证据**，完整推导见 `docs/29-模式窗口表.md`。
    /// 原来的注释说这是"观察推测"——值虽然恰好对了，但**对的原因是错的**。
    ///
    /// ## 原版其实没有「模式 → 窗口集」这张表
    ///
    /// 这是最关键的心智模型修正。原版的机制是：
    ///
    /// ```text
    /// ga_base.tbl:BASE:ENTRY = "adv"/"map"/"slg"/"movie" ...
    ///         ↓ sub_41B240 查表转类型号（adv=1 map=5 slg=2 movie=9 new=11）
    /// 场景工厂 sub_405C70  switch(类型号) new 对应的场景类
    ///         ↓ 同一时刻只有一个场景类活着
    /// 该场景类的 vtable 里挂着它要开的 .t32 名字
    ///         ↓ AdvUi_CreateWindows(0x40ED80) 无条件全开
    /// 屏幕上就是那些窗口
    /// ```
    ///
    /// 所以"模式"不是一个开关，而是**当前活着的是哪个场景类**。
    /// `AdvUi_CreateWindows` 内部**没有**任何 `if (mode == ...)`，
    /// 它只会打开自己这个类定义的全部窗口。
    ///
    /// ## 窗口集的真正来源：两张 vtable
    ///
    /// | 场景类 | 由谁创建 | 窗口键指针在 |
    /// |---|---|---|
    /// | class **A** | **只有** `map`(5)，唯一 xref `0x405DCC` | `0x4D3D88` 起 5 个 |
    /// | class **B** | **只有** `adv`(1)/`new`(11)，`0x42B673`←`0x405E47` | `0x4D4554` 起 8 个 |
    ///
    /// 全程序扫描 10 个窗口键字符串的引用，**总共只有 13 处**，
    /// 全部落在这两张表里（class A 5 + class B 8）。
    /// **SLG 类和影片类的 vtable 一个窗口键都没有** —— 这是 `Battle`/`Cutscene`
    /// 返回空的**证据**，不是"没查到所以先空着"。
    ///
    /// ## `TIME_WIN` / `SEMICOLON` 只在 class A
    ///
    /// 与负责人说的「那个『天』的图层是舰内游走模式才显示的」**完全吻合**，
    /// 而且找到了机制层面的原因：`TIME_WIN` 在整个程序里只被 class A 引用，
    /// class B 连它的字符串都取不到。
    ///
    /// 另外 `TIME_WIN` 在 class A 内**没有独立开关**，恒随 `sub_410BE0` 整组显隐。
    ///
    /// ## 这里**不该**放什么
    ///
    /// 只放**常驻**窗口。以下都不是常驻，绝不能加进这个函数：
    ///
    /// * `BS_WIN`（backlog）/ `TELOP_WIN`（面板弹窗）—— **模态**，用户触发才出
    /// * `ITEM_WIN` / `SEL_WIN1` / `SEL_WIN2` —— **按需**，剧情需要才出
    ///
    /// 这正是 `docs/22` 里把 `PREVIOUS MESSAGE` 放出来那个错误的配方：
    /// 把模态窗当成常驻，结果它盖住了整个画面。
    ///
    /// ## 尚存的推测（`docs/29` §6.2 的 S1）
    ///
    /// 「`map`(5) 就等于负责人说的舰内游走」是**两条独立证据夹逼**出来的：
    /// `TIME_WIN` 只在 class A，class A 只属于 `map`，加上负责人确认。
    /// 但"map 即舰内游走"这个**命名**本身没人直接说过，所以那一层仍是高置信推测。
    /// 不影响本函数的返回值。
    ///
    /// # 各窗口是什么（已用 `--dump-window` 逐张看过资源）
    ///
    /// * `TALK_WIN`（`pawwin.t32`）—— 对话框底板
    /// * `FACE_WIN`（`pafwin.t32`）—— 立绘框
    /// * `PLACE_WIN`（`papwin.t32`）—— **场景名框**。资源是一条空蓝框，
    ///   场景名文字是游戏运行时画进去的。
    /// * `TIME_WIN`（`Patwin.t32`，来自 `map.tbl`）—— **日期/曜日**控件，
    ///   资源里烤着「天」和一块品红方块。
    /// * `SEMICOLON`（`Patsc.t32`）—— 3×11 的小分隔符，夹在 `TIME_WIN` 旁。
    /// * `BS_WIN`（`pabwin.t32`）—— backlog（历史记录）大窗，
    ///   右上角的 `PREVIOUS MESSAGE` 是**这个窗的标题装饰**，不是常驻 HUD。
    /// * `TELOP_WIN` / `ITEM_WIN` / `SEL_WIN1` / `SEL_WIN2` —— 各类弹出窗。
    ///
    /// # 依据（负责人 2026-12-03 说明）
    ///
    /// 游戏有四个模式：剧情 / 舰内游走（自由行动）/ 战斗 / 过场动画。
    /// 负责人原话：「那个『天』的图层正常情况下也不是不显示的，
    /// 它是舰内游走模式才显示的」—— 所以 `TIME_WIN` 只在 `ShipWalk` 出现，
    /// 而**场景名框 `PLACE_WIN` 在剧情模式也显示**。
    ///
    /// `Battle` / `Cutscene`：窗口集**未逆向**，暂时返回空
    /// —— 宁可什么都不画，也不让全屏模态窗糊住画面。
    pub fn ambient_windows(self) -> &'static [&'static str] {
        match self {
            // 剧情：对话框 + 立绘 + **场景名框**（负责人确认场景名在剧情也显示）
            Self::Story => &["TALK_WIN", "FACE_WIN", "PLACE_WIN"],
            // 舰内游走：再加日期/曜日控件与分隔符（负责人："那个『天』的图层
            // 正常情况下不显示，是舰内游走模式才显示的"）
            Self::ShipWalk => &["TALK_WIN", "FACE_WIN", "PLACE_WIN", "TIME_WIN", "SEMICOLON"],
            Self::Battle | Self::Cutscene => &[],
        }
    }

    /// 该窗口键是否属于本模式的常驻层。
    pub fn shows(self, key: &str) -> bool {
        self.ambient_windows().contains(&key)
    }

    /// 命令行名字。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Story => "story",
            Self::ShipWalk => "shipwalk",
            Self::Battle => "battle",
            Self::Cutscene => "cutscene",
        }
    }

    /// 从命令行名字解析。
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "story" | "adv" => Some(Self::Story),
            "shipwalk" | "ship" | "walk" => Some(Self::ShipWalk),
            "battle" => Some(Self::Battle),
            "cutscene" | "movie" => Some(Self::Cutscene),
            _ => None,
        }
    }
}

/// `BS_WIN` 里 `PREVIOUS MESSAGE` 标题装饰在贴图内的矩形 `(x, y, w, h)`。
///
/// # ⚠ 目前**未使用**，保留作备用
///
/// 这是 backlog 窗的标题装饰，正常情况下跟着 `BS_WIN` 一起隐藏，
/// 不需要单独显示。保留这个常量与 `UiLayout::set_clip` 是因为
/// 「一张 T32 里有多个逻辑部件、要分别控制可见性」这种情况还会遇到
/// （见 `docs/22-UI分层细化.md`），届时直接可用。
///
/// # 怎么量出来的（不是猜的）
///
/// 用 `desktop --dump-window BS_WIN` 导出原始像素（`pabwin.t32`，523×454），
/// 再逐行统计 alpha>8 的像素：
///
/// ```text
///   y=  0  n=128  x: 390 .. 517
///   y=  1  n=129  x: 390 .. 518
///   y=  4  n=132  x: 390 .. 521     ← 标题条到 y=4 结束
///   y=  5  n=519  x:   3 .. 522     ← 底板从这里开始
/// ```
///
/// 所以标题占 `x 390..=522`（宽 133）、`y 0..=14`（高 15）。
#[allow(
    dead_code,
    reason = "backlog 标题装饰；正常随窗隐藏，保留供拆分部件时用"
)]
pub const BS_WIN_TITLE_RECT: (u32, u32, u32, u32) = (390, 0, 133, 15);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adv_text::typewriter::TypeSpeed;

    /// 字体加载失败时跳过（不制造假失败）。
    fn font() -> Option<SystemFont> {
        let path = fmt_font::font::find_heiti()?;
        SystemFont::load(path, fmt_font::BODY_CELL_HEIGHT).ok()
    }

    #[test]
    fn empty_state_draws_nothing() {
        let Some(font) = font() else { return };
        let state = AdvState::default();
        let canvas = render_adv_layer(&font, &state);
        assert_eq!(canvas.width, SCREEN_WIDTH);
        assert_eq!(canvas.height, SCREEN_HEIGHT);
        assert!(
            canvas.pixels.chunks_exact(4).all(|p| p[3] == 0),
            "空状态不应画出任何像素"
        );
    }

    #[test]
    fn dialogue_draws_pixels() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["测试文字".into()],
            ..Default::default()
        };
        let canvas = render_adv_layer(&font, &state);
        let painted = canvas.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(painted > 50, "应该画出文字，实际只有 {painted} 个像素");
    }

    #[test]
    fn finished_draws_nothing() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["不该显示".into()],
            finished: true,
            ..Default::default()
        };
        let canvas = render_adv_layer(&font, &state);
        assert!(
            canvas.pixels.chunks_exact(4).all(|p| p[3] == 0),
            "结束后不应再画字"
        );
    }

    // ------------------------------------------------------ 打字机接线（逻辑侧）

    #[test]
    fn body_lines_wraps_like_the_renderer() {
        // 双重职责的护栏：`body_lines` 既喂绘制也喂打字机计数，
        // 它必须是真正按 46 字节换行的结果（不是原样返回）。
        let state = AdvState {
            lines: vec!["一".repeat(40)], // 40 个汉字 = 80 字节 → 必须换行
            ..Default::default()
        };
        let lines = body_lines(&state);
        assert!(!lines.is_empty(), "应当至少产出一行");
        assert!(lines.len() >= 2, "40 个汉字（80 字节）应当换行");
        assert!(
            lines.len() <= layout::BODY_LINE_COUNT,
            "最多只保留 {} 行",
            layout::BODY_LINE_COUNT
        );
    }

    #[test]
    fn page_line_counts_matches_body_lines() {
        let state = AdvState {
            lines: vec!["测试文字".into(), "\\c(1)红色".into()],
            ..Default::default()
        };
        let counts = page_line_counts(&state);
        let lines = body_lines(&state);
        assert_eq!(counts.len(), lines.len(), "两边行数必须一致");
        for (c, l) in counts.iter().zip(&lines) {
            // 关键：转义序列**不计入**字数（`\c(1)` 不占格）
            assert_eq!(*c, l.text().chars().count(), "字数必须与真实绘制一致");
        }
        assert_eq!(counts[0], 4, "「测试文字」4 个字");
        assert_eq!(counts[1], 2, "「\\c(1)红色」去掉转义只剩 2 个字");
    }

    #[test]
    fn page_line_counts_respects_three_line_cap() {
        let state = AdvState {
            lines: vec!["一".into(), "二".into(), "三".into(), "四".into()],
            ..Default::default()
        };
        assert_eq!(
            page_line_counts(&state).len(),
            layout::BODY_LINE_COUNT,
            "原版正文只有 3 行，第 4 行不该出现在计数里"
        );
    }

    #[test]
    fn typed_render_starts_blank_and_fills_in() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["测试文字".into()],
            ..Default::default()
        };
        let counts = page_line_counts(&state);
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&counts);

        // 0 ms：一个字都没打出来 → 正文区不该有像素
        let blank = render_adv_layer_typed(&font, &state, &tw, None);
        let painted_blank = blank.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert_eq!(painted_blank, 0, "0ms 时正文应当是空的");

        // 跳过整页 → 必须画出与一次性渲染等量的墨迹
        tw.skip_page();
        let full = render_adv_layer_typed(&font, &state, &tw, None);
        let painted_full = full.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(painted_full > 50, "全显后应当画出文字，实际 {painted_full}");
    }

    #[test]
    fn typed_render_is_partial_at_half_time() {
        let Some(font) = font() else { return };
        // 20 字：1500 ms 档在 736 ms 时只走到第 16 字（进度 32×736/1500 = 15），
        // 所以确实还有字没画出来。行短到 10 字时半程就全显了，测不到「部分」。
        let state = AdvState {
            lines: vec!["一二三四五六七八九十一二三四五六七八九十".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        assert_eq!(page_line_counts(&state), vec![20], "这一行应当是 20 个字");

        let blank = render_adv_layer_typed(&font, &state, &tw, None);
        let none = blank.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();

        // 推到大约一半
        for _ in 0..46 {
            tw.update(1.0 / 60.0);
        }
        assert_eq!(tw.visible(0), 16, "736ms 应当显示 16 个字");
        let half = render_adv_layer_typed(&font, &state, &tw, None);
        let some = half.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert_eq!(none, 0);
        assert!(some > 0, "半程应当已经画出一部分字");

        tw.skip_page();
        let full = render_adv_layer_typed(&font, &state, &tw, None);
        let all = full.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(some < all, "半程的墨迹应当少于全显：{some} 不应 >= {all}");
    }

    /// 打字机全部显示完之后，输出必须与**现有**渲染路径**逐像素相同**。
    ///
    /// 这是「只加了逐字显隐、没有偷偷改几何/字色/字序」的最强保证：
    /// 两个函数各自算坐标、各自取字形，只要有一处漂移（行距、advance、
    /// `\c(n)` 色分组、转义跳过），像素就对不上。
    #[test]
    fn typed_render_matches_plain_render_when_complete() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec![
                "普通一行台词".into(),
                "\\c(1)红字\\c(0)与白字".into(),
                "第三行".into(),
            ],
            speaker: Some(2),
            ..Default::default()
        };

        let plain = render_adv_layer_with(&font, &state, None);

        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page(); // 立刻全显
        let typed = render_adv_layer_typed(&font, &state, &tw, None);

        assert_eq!(plain.width, typed.width);
        assert_eq!(plain.height, typed.height);
        assert_eq!(
            plain.pixels, typed.pixels,
            "全显后的打字机输出必须与普通渲染逐像素相同"
        );
    }

    #[test]
    fn typed_render_keeps_speaker_name_fully_drawn() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["台词".into()],
            speaker: Some(1),
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        // 正文一个字都还没打，但名字不参与逐字，应当已经画出来
        let canvas = render_adv_layer_typed(&font, &state, &tw, None);
        let mut name_band = 0usize;
        for y in layout::NAME_Y..layout::NAME_Y + 24 {
            for x in 0..SCREEN_WIDTH {
                if canvas.get(x, y).unwrap_or([0; 4])[3] > 0 {
                    name_band += 1;
                }
            }
        }
        assert!(name_band > 0, "说话人名字不参与打字，应当立刻可见");
    }

    // ------------------------------------------------ `@0(` 17 行旁白版式

    /// 构造一个 `@0(` 旁白状态：9 行短文本。
    ///
    /// 9 是实测的真实上限（全库 29 个 `@0` 块，最多 9 个非空行）。
    fn narration_state(n: usize) -> AdvState {
        AdvState {
            lines: (0..n).map(|i| format!("行{i}")).collect(),
            speaker: Some(1), // 故意给一个 speaker，验证 `@0` 不画它
            dialogue_kind: "0".to_owned(),
            ..Default::default()
        }
    }

    /// **`@0` 块 9 行必须全部保留**，不能被截到 3 行。
    ///
    /// 这是 P1 的核心断言：修复前 `@0` 共 209 行只显示 84 行（丢 59.8%）。
    #[test]
    fn narration_keeps_all_nine_lines() {
        let state = narration_state(9);
        let lines = body_lines(&state);
        assert_eq!(
            lines.len(),
            9,
            "`@0(` 旁白必须保留 9 行，实际只有 {} 行 —— 又被截到 3 行了？",
            lines.len()
        );
    }

    /// 回归保护：`@1` 的 3 行行为**完全不变**。
    ///
    /// `@1` 占 98.4% 的块，把它改坏等于全游戏台词都没了。
    #[test]
    fn talk_layout_still_caps_at_three_lines() {
        let state = AdvState {
            lines: (0..9).map(|i| format!("行{i}")).collect(),
            dialogue_kind: "1".to_owned(),
            ..Default::default()
        };
        assert_eq!(
            body_lines(&state).len(),
            layout::BODY_LINE_COUNT,
            "`@1(` 必须仍然只显示 3 行"
        );
    }

    /// `@0` 旁白**不画名字条**，即使 `state.speaker` 有值。
    ///
    /// 机器码依据：exe 里 17 行那一段整段 0x6E 字节没有任何 `ResetText`
    /// 调用（`docs/72` §3.2）。`@0` 样本前面跟的 `\Face(000,0,0,0)` 是零号脸。
    #[test]
    fn narration_draws_no_name_bar() {
        let Some(font) = font() else { return };

        let narration = narration_state(2);
        let canvas = render_adv_layer(&font, &narration);
        let band = |c: &Canvas| {
            let mut n = 0usize;
            for y in layout::NAME_Y..layout::NAME_Y + 24 {
                for x in 0..SCREEN_WIDTH {
                    if c.get(x, y).unwrap_or([0; 4])[3] > 0 {
                        n += 1;
                    }
                }
            }
            n
        };

        assert_eq!(
            band(&canvas),
            0,
            "`@0(` 旁白不该有名字条（17 行版式整段无 ResetText）"
        );

        // 对照：同样的 speaker + 同样的文本，`@1` 必须画出名字条。
        // 没有这个对照，上一条在「名字根本没画」的实现下也会通过。
        let talk = AdvState {
            dialogue_kind: "1".to_owned(),
            ..narration.clone()
        };
        assert!(
            band(&render_adv_layer(&font, &talk)) > 0,
            "同样条件下 `@1(` 必须画名字条，否则上一条断言是空的"
        );
    }

    /// `@0` 的第一行必须画在 **y=100** 附近，`@1` 在 **y=384** 附近。
    ///
    /// 用「最上面一个不透明像素的 y」来判断：`@0` 落在 100 附近，
    /// `@1` 落在 384 附近。数值容差放到 30 px（字号 ~20，基线偏移未确认）。
    #[test]
    fn narration_starts_near_y_100_and_talk_near_y_384() {
        let Some(font) = font() else { return };

        let top_ink = |state: &AdvState| -> Option<u32> {
            let c = render_adv_layer(&font, state);
            (0..SCREEN_HEIGHT).find(|&y| {
                (0..SCREEN_WIDTH).any(|x| c.get(x, y).unwrap_or([0; 4])[3] > 0)
            })
        };

        let nar = top_ink(&narration_state(1)).expect("旁白必须画出东西");
        assert!(
            (100..=130).contains(&nar),
            "`@0(` 首行应当从 y=100 附近开始，实际最上面的墨迹在 y={nar}"
        );

        let talk_state = AdvState {
            lines: vec!["行0".to_owned()],
            speaker: None, // 排除名字条干扰
            dialogue_kind: "1".to_owned(),
            ..Default::default()
        };
        let talk = top_ink(&talk_state).expect("台词必须画出东西");
        assert!(
            (384..=414).contains(&talk),
            "`@1(` 首行应当从 y=384 附近开始，实际最上面的墨迹在 y={talk}"
        );
    }

    // ------------------------------------------- Backlog 版式（`BS_WIN` 内）

    /// 同一份文本：`BACKLOG` 版式首行落在 **y≈36**，`NARRATION` 落在 **y≈100**。
    ///
    /// # 为什么两条都要测
    ///
    /// 只测 Backlog 那一条的话，「版式参数被忽略、永远画同一个位置」也能通过
    /// （只要那个位置恰好是 36）。两条一起测才排除了「参数没传进去」这种失败：
    /// 同一个 `state`（`dialogue_kind` 故意给 `"1"`，与两种版式都无关）、
    /// 同一份文本、只换 `dl`，墨迹必须跟着 `dl` 走。
    ///
    /// # 为什么用 `TypeSpeed::Fast`
    ///
    /// Backlog 是整页瞬时显示（`ResetText(..., 0)` 的「时长 0 → 一步全显」），
    /// 用快档才能在第一帧就把 17 行全打出来。这里**不是**在给 Backlog 接打字机。
    #[test]
    fn backlog_layout_starts_near_y_36_and_narration_near_y_100() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["行0".to_owned()],
            // 故意不是 "0"：版式只由 `dl` 参数决定，不能被 `dialogue_kind` 左右。
            dialogue_kind: "1".to_owned(),
            ..Default::default()
        };

        let top_ink = |dl: crate::adv_driver::DialogueLayout| -> Option<u32> {
            let mut tw = Typewriter::new(TypeSpeed::Fast);
            tw.start_page(&page_line_counts_with_layout(&state, dl));
            let c = render_adv_layer_typed_sized_with_layout(
                &font, None, &state, &tw, None, &[], dl,
            );
            (0..SCREEN_HEIGHT).find(|&y| {
                (0..SCREEN_WIDTH).any(|x| c.get(x, y).unwrap_or([0; 4])[3] > 0)
            })
        };

        let backlog = top_ink(crate::adv_driver::DialogueLayout::BACKLOG)
            .expect("Backlog 版式必须画出东西");
        assert!(
            (36..=66).contains(&backlog),
            "Backlog 首行必须从 y=36 附近起（机器码 `0x00422E4B mov edi,0x24`），\
             实际最上面的墨迹在 y={backlog}"
        );

        let narration = top_ink(crate::adv_driver::DialogueLayout::NARRATION)
            .expect("旁白版式必须画出东西");
        assert!(
            (100..=130).contains(&narration),
            "同一份文本换成旁白版式必须落到 y=100 附近，实际 y={narration} —— \
             两条不该相同"
        );
        assert!(
            backlog < narration,
            "Backlog 版式必须比旁白版式**高**（36 < 100）；现在 {backlog} vs {narration}"
        );
    }

    /// Backlog 17 行**不许画到 `BS_WIN` 底边（y=461）以下**；旁白版式会。
    ///
    /// 这是「不溢出」的**像素级**判据，与 `adv_driver` 里那条算术判据互补：
    /// 那边钉参数，这边钉「参数真的影响到了像素」。
    #[test]
    fn backlog_seventeen_rows_stay_above_bs_win_bottom() {
        let Some(font) = font() else { return };
        // 17 行短文本 ⇒ 每个 `lines` 项折行后正好 1 行 ⇒ 17 个行槽全用满。
        let state = AdvState {
            lines: (0..17).map(|i| format!("行{i}")).collect(),
            ..Default::default()
        };

        let ink_bottom = |dl: crate::adv_driver::DialogueLayout| -> u32 {
            let mut tw = Typewriter::new(TypeSpeed::Fast);
            tw.start_page(&page_line_counts_with_layout(&state, dl));
            let c = render_adv_layer_typed_sized_with_layout(
                &font, None, &state, &tw, None, &[], dl,
            );
            (0..SCREEN_HEIGHT)
                .rev()
                .find(|&y| {
                    (0..SCREEN_WIDTH).any(|x| c.get(x, y).unwrap_or([0; 4])[3] > 0)
                })
                .expect("应当画出了墨迹")
        };

        // BS_WIN（`pabwin.t32`）矩形 = x=61 y=7 w=523 h=454 ⇒ 底边 y=461。
        const BS_WIN_BOTTOM: u32 = 7 + 454;

        let backlog = ink_bottom(crate::adv_driver::DialogueLayout::BACKLOG);
        assert!(
            backlog < BS_WIN_BOTTOM,
            "Backlog 17 行不得画到 BS_WIN 底边 y={BS_WIN_BOTTOM} 以下，实际最低墨迹 y={backlog}"
        );

        // 反证：复用旁白版式（上一版的 bug）必须越过窗底 —— 否则上一条断言是空的。
        let narration = ink_bottom(crate::adv_driver::DialogueLayout::NARRATION);
        assert!(
            narration >= BS_WIN_BOTTOM,
            "旁白版式（y0=100）本应溢出 BS_WIN（末行 y=484），实际最低墨迹 y={narration}，\
             说明对照失效了"
        );
    }

    #[test]
    fn font_color_prefix_survives_into_render_runs() {
        let state = AdvState {
            lines: vec!["\\c(3)红字\\c(0)白字".into()],
            ..Default::default()
        };
        let lines = body_lines(&state);
        assert_eq!(lines[0].runs.len(), 2);
        assert_eq!(
            lines[0].runs[0].color, 3,
            "\\c(3) 必须留存到 runs，不能被 wrap_to_strings 剥掉"
        );
        assert_eq!(lines[0].runs[0].text, "红字");
        assert_eq!(lines[0].runs[1].color, 0);
        assert_eq!(lines[0].runs[1].text, "白字");
        assert_eq!(lines[0].text(), "红字白字");
    }

    #[test]
    fn long_speaker_name_does_not_reach_body_rows() {
        let Some(font) = font() else { return };
        let long_name = "A".repeat(60);
        let speakers = crate::speakers::SpeakerNames::from_pairs(&[(1, &long_name)]);

        let state_with_speaker = AdvState {
            lines: vec!["台词".into()],
            speaker: Some(1),
            dialogue_kind: "1".to_owned(),
            ..Default::default()
        };
        let state_no_speaker = AdvState {
            speaker: None,
            ..state_with_speaker.clone()
        };

        let with_name = render_adv_layer_with(&font, &state_with_speaker, Some(&speakers));
        let body_only = render_adv_layer_with(&font, &state_no_speaker, Some(&speakers));

        for y in layout::BODY_Y..layout::BODY_Y + layout::BODY_LINE_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                assert_eq!(
                    with_name.get(x, y),
                    body_only.get(x, y),
                    "长说话人名不得折行侵入正文首行区域 ({x}, {y})"
                );
            }
        }
    }

    // ------------------------------------------------------------------
    // 逐行字号（backlog 专用，`0x00425FE3`-`0x0042602C`）
    // ------------------------------------------------------------------

    /// 大号字体；系统字体缺失或加载失败时跳过（不制造假失败）。
    fn font_big() -> Option<SystemFont> {
        let path = fmt_font::font::find_heiti()?;
        SystemFont::load(path, fmt_font::BIG_CELL_HEIGHT).ok()
    }

    /// 空 `sizes` 时，带逐行字号的路径必须与不带字号的路径**逐像素相同**。
    ///
    /// 这是「加这条分支没有偷偷改动对白页渲染」的最强保证：对白页走
    /// [`render_adv_layer_typed`]（内部传 `sizes = &[]`），而这条测试直接
    /// 传空切片，两条路必须落到同一批像素。
    #[test]
    fn empty_sizes_matches_unsized_render() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["普通一行台词".into(), "第二行".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page();

        let plain = render_adv_layer_typed(&font, &state, &tw, None);
        let sized = render_adv_layer_typed_sized(&font, None, &state, &tw, None, &[]);
        assert_eq!(plain.pixels, sized.pixels, "空 sizes 必须逐像素相同");
    }

    /// 全 `false` 的 `sizes` 也必须与不带字号时逐像素相同 —— 即使**传了大号字体**。
    ///
    /// 前者证明「默认值没变」，后者证明「有大号字体但该行不用时，不会误用」。
    #[test]
    fn all_small_sizes_ignore_big_font() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["小字行".into(), "也是小字".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page();

        let plain = render_adv_layer_typed(&font, &state, &tw, None);
        let sized = render_adv_layer_typed_sized(&font, None, &state, &tw, None, &[false, false]);
        assert_eq!(plain.pixels, sized.pixels, "全小字必须逐像素相同");

        let Some(big) = font_big() else { return };
        let with_big = render_adv_layer_typed_sized(
            &font,
            Some(&big),
            &state,
            &tw,
            None,
            &[false, false],
        );
        assert_eq!(
            plain.pixels, with_big.pixels,
            "传了大号字体但 sizes 全 false 时，不得用大号"
        );
    }

    /// **核心断言**：同一页里「小字行 + 大字行」的行数墨迹必须**多于**两行全小字。
    ///
    /// # 为什么这样判据，而不是直接比像素
    ///
    /// 40 px 与 20 px 是同一套字形缩放两倍，像素级比对没有可预期的常量。
    /// 但「大字行占的墨迹更多」是稳健的：覆盖率面积随字号平方增长，
    /// 而两行文本相同、行槽位置相同（原版就不改行距），所以只差字号。
    ///
    /// 如果逐行字号**没接上**（比如实现退回整页统一），两种渲染会完全相同，
    /// 这条就红。
    #[test]
    fn per_line_large_font_paints_more_ink_on_that_row() {
        let Some(font) = font() else { return };
        let Some(big) = font_big() else { return };

        let state = AdvState {
            lines: vec!["小字第一行".into(), "大字第二行".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page();

        let all_small =
            render_adv_layer_typed_sized(&font, Some(&big), &state, &tw, None, &[false, false]);
        let mixed =
            render_adv_layer_typed_sized(&font, Some(&big), &state, &tw, None, &[false, true]);

        // 只统计**第二行**的行槽（原版 `0x00422D81` 之后不再改 y，
        // 所以大字行仍然画在 `dl.line_y(1)` 的位置上）。
        let dl = crate::adv_driver::DialogueLayout::for_kind("1");
        let y1 = dl.line_y(1);
        let row_ink = |c: &Canvas| -> usize {
            let mut n = 0;
            for y in y1..(y1 + dl.line_height).min(SCREEN_HEIGHT) {
                for x in 0..SCREEN_WIDTH {
                    if c.get(x, y).is_some_and(|p| p[3] > 0) {
                        n += 1;
                    }
                }
            }
            n
        };
        let small_row = row_ink(&all_small);
        let big_row = row_ink(&mixed);
        assert!(small_row > 0, "第二行小字应当有墨迹，实际 {small_row}");
        assert!(
            big_row > small_row,
            "第二行改用大字后墨迹必须更多：大字 {big_row} 应 > 小字 {small_row}"
        );

        // 反向对照：第一行始终保持小字，两种渲染在该行槽内应当一致。
        let y0 = dl.line_y(0);
        let row0_ink = |c: &Canvas| -> usize {
            let mut n = 0;
            for y in y0..(y0 + dl.line_height).min(SCREEN_HEIGHT) {
                for x in 0..SCREEN_WIDTH {
                    if c.get(x, y).is_some_and(|p| p[3] > 0) {
                        n += 1;
                    }
                }
            }
            n
        };
        assert_eq!(
            row0_ink(&all_small),
            row0_ink(&mixed),
            "第一行档位没变，墨迹不应改变 —— 变了说明逐行选择串行了"
        );
    }

    /// 大号字体缺失（`big = None`）时 `sizes` 里的 `true` 必须**降级为小号**，
    /// 不能 panic、也不能画空白。
    #[test]
    fn missing_big_font_degrades_to_small_without_panic() {
        let Some(font) = font() else { return };
        let state = AdvState {
            lines: vec!["降级测试行".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page();

        let plain = render_adv_layer_typed(&font, &state, &tw, None);
        let degraded = render_adv_layer_typed_sized(&font, None, &state, &tw, None, &[true]);
        assert_eq!(
            plain.pixels, degraded.pixels,
            "大号字体缺失时必须退回小号逐像素一致"
        );
        let painted = degraded.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(painted > 50, "降级后仍然要画出字，实际 {painted}");
    }

    /// `sizes` 比行数短时，多出来的行按小字处理（不 panic、不越界）。
    #[test]
    fn short_sizes_treats_missing_rows_as_small() {
        let Some(font) = font() else { return };
        let Some(big) = font_big() else { return };
        let state = AdvState {
            lines: vec!["第一行".into(), "第二行".into()],
            ..Default::default()
        };
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&page_line_counts(&state));
        tw.skip_page();

        let short = render_adv_layer_typed_sized(&font, Some(&big), &state, &tw, None, &[true]);
        let all_small =
            render_adv_layer_typed_sized(&font, Some(&big), &state, &tw, None, &[false, false]);

        // 第一行是大字，所以整页墨迹必须多于全小字
        let ink = |c: &Canvas| c.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(
            ink(&short) > ink(&all_small),
            "第一行所谓大字应当生效：{} 应 > {}",
            ink(&short),
            ink(&all_small)
        );
    }

    /// ★ 两套行号的换算：**槽项号 ↔ 画布行号**，折行时必须互逆。
    ///
    /// # 为什么必须存在（维护者 2026-12-14：「点完之后才变色」的第三层）
    ///
    /// Backlog 的选中行状态按**槽项号**记（环缓冲一项 = 一行台词），
    /// 而画布高亮与屏幕行盒按**折行后**的行号。数据层已经折过一次行，
    /// 所以正常台词两者相等 —— 但选项行 / 道具行 / 测试 `push_line` 绕过数据层，
    /// 一旦超过 46 字节就会折成两行，高亮此时会画到**别人那一行**上。
    ///
    /// 变异：把 [`canvas_row_of_item`] 改成 `item`（恒等）⇒ 本条变红
    /// （第 2 项会算成第 2 行，而它其实是第 3 行）。
    /// 变异：把 [`item_of_canvas_row`] 改成 `Some(row)` ⇒ 本条变红
    /// （折行尾巴会被判成下一项）。
    #[test]
    fn canvas_row_and_item_index_are_inverse_under_wrapping() {
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        // 23 个双字节字符 = 46 字节 ⇒ 正好 1 行；40 个 = 80 字节 ⇒ 2 行。
        let long = "あ".repeat(40);
        let lines = vec![long, "短句一".to_owned(), "短句二".to_owned()];

        assert_eq!(canvas_row_of_item(&lines, 0, dl), 0, "第 0 项从画布第 0 行开始");
        assert_eq!(
            canvas_row_of_item(&lines, 1, dl),
            2,
            "第 0 项折成 2 行 ⇒ 第 1 项在画布第 2 行"
        );
        assert_eq!(canvas_row_of_item(&lines, 2, dl), 3);

        assert_eq!(item_of_canvas_row(&lines, 0, dl), Some(0));
        assert_eq!(
            item_of_canvas_row(&lines, 1, dl),
            Some(0),
            "画布第 1 行是第 0 项的**折行尾巴**，仍属第 0 项"
        );
        assert_eq!(item_of_canvas_row(&lines, 2, dl), Some(1));
        assert_eq!(item_of_canvas_row(&lines, 3, dl), Some(2));
        assert_eq!(
            item_of_canvas_row(&lines, 9, dl),
            None,
            "末行之下没有任何一项（点这里不算任何一行）"
        );

        // 不折行时两者恒等（绝大多数真实台词的形状）。
        let plain = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        for i in 0..plain.len() {
            assert_eq!(canvas_row_of_item(&plain, i, dl), i);
            assert_eq!(item_of_canvas_row(&plain, i, dl), Some(i));
        }
    }

    /// **关键不变量**：一项歌词折成多行时，档位必须跟着**该项**走，不得串行。
    ///
    /// # 这条测试挡的是什么
    ///
    /// [`body_lines`] 会把每个 `state.lines[i]` 再 wrap。如果
    /// [`body_line_sizes`] 偷懒直接按折行后的行号去索引 `sizes`，
    /// 那么「第 0 项折成 2 行」之后，第 1 项就会拿到 `sizes[1]`
    /// 而它本该拿 `sizes[1]`…… 看起来对 —— 但只要有一项折行，
    /// 后面的**全部**错一位。这条用「一项折成多行 + 最后一项是大字」
    /// 把这个错误逼出来：正确实现下大字只落在**最后那个折行槽**。
    #[test]
    fn wrapped_item_keeps_its_own_size() {
        let Some(font) = font() else { return };
        let Some(big) = font_big() else { return };

        // 23 个「あ」在 46 字节规则下正好折成 2 行（每字 2 字节）。
        // 于是 state.lines 有 2 项 → 折行后有 3 行。
        let long = "あ".repeat(23);
        let state = AdvState {
            lines: vec![long, "小字末行".into()],
            dialogue_kind: "0".to_string(),
            ..Default::default()
        };
        let lines = body_lines(&state);
        assert!(lines.len() >= 3, "前置条件：第一项应当折成多行，实得 {}", lines.len());

        // 展开结果必须与 fold 出来的行数一一对应，且**最后一项**的档位
        // 只落在它自己那几行上。
        let rows = body_line_sizes(&state, &[false, true]);
        assert_eq!(rows.len(), lines.len(), "展开后的档位数必须等于折行数");
        let n_first = lines.len() - 1; // 假设末项折成 1 行
        for (i, big_here) in rows.iter().enumerate() {
            if i + 1 == rows.len() {
                assert!(*big_here, "末行（第二项）应当是大字");
            } else {
                assert!(
                    !*big_here,
                    "第 {i} 行属于第一项（小字），不得被末项的大字串到"
                );
            }
        }
        let _ = n_first;
        let _ = (&font, &big);
    }

    #[test]
    fn body_line_sizes_matches_body_lines_length() {
        let state = AdvState {
            lines: vec![
                "短行".into(),
                "あ".repeat(23),
                "第三个".into(),
                "第四".into(),
            ],
            dialogue_kind: "0".to_string(),
            ..Default::default()
        };
        let n = body_lines(&state).len();
        let empty = body_line_sizes(&state, &[]);
        assert_eq!(empty.len(), n, "空 sizes 展开后仍须与折行数一致");
        assert!(empty.iter().all(|b| !*b), "空 sizes 必须全小字");
    }

    // ───────────── 段 1 的硬门槛：整页像素的 golden ─────────────

    /// 重构**之前**的整页像素哈希（FNV-1a 64）。
    ///
    /// 取法：在动 [`render_one_row`] 之前，先让本条测试以 `0` 为期望值跑一次，
    /// 从失败输出里抄下实际值填进来；确认它**在重构前就是绿的**，再开始重构。
    /// 这样它只会因重构引入的漂移而变红，不会把「本来就有的差异」算成回归。
    const GOLDEN_MIXED_PAGE_FNV64: u64 = 1_400_929_773_306_309_778;

    /// 整页画布像素的 64 位哈希（FNV-1a，逐字节）。
    ///
    /// 不用「数像素个数 / 比包围盒」那种弱指标：要挡住的是
    /// 「把整页循环拆成逐行调用」时最容易出现的字节级漂移
    /// （pixel 少乘一次 alpha、行原点偏移 1 px、字形叠放顺序反了）。
    fn page_hash(canvas: &Canvas) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in &canvas.pixels {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
        h
    }

    /// golden 页的固定输入：**大小字混排 + 一行高亮 + Backlog 版式**。
    ///
    /// 三样都塞进一页是有意的：
    /// * 大小字混排 ⇒ 覆盖「逐行选字体」这条分支（`sizes[row]`）；
    /// * 一行高亮 ⇒ 覆盖 `highlight_color` 覆盖 `\c(n)` 这条分支；
    /// * Backlog 版式 ⇒ 覆盖 `dl.line_y(row)` 而不是「原点 + 行距 × i」。
    fn golden_page() -> Option<(SystemFont, SystemFont, Canvas)> {
        let font = font()?;
        let big = font_big()?;
        let state = AdvState {
            lines: vec![
                "第一行：名字行写在环缓冲里".into(),
                "第二行用大字：四十像素字形会溢出行槽".into(),
                "第三行 ordinary ascii text 混排".into(),
                "\\c(1)第四行带颜色段\\c(0)回白".into(),
                "第五行 短".into(),
            ],
            ..Default::default()
        };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let sizes = vec![false, true, false, false, false];
        let mut typing = Typewriter::new(TypeSpeed::Fast);
        let counts = page_line_counts_with_layout(&state, dl);
        typing.start_page(&counts);
        let canvas = render_adv_layer_typed_sized_with_layout_highlighted_rows(
            &font,
            Some(&big),
            &state,
            &typing,
            None,
            &sizes,
            dl,
            Some((1..3, 4)),
        );
        Some((font, big, canvas))
    }

    /// ★ 段 1 的验收判据：**整页像素逐字节不变**。
    ///
    /// 期望值是**重构之前**用当前整页实现跑出来的哈希（不是重构后取的）。
    /// 哈希覆盖 640×480×4 = 1 229 800 字节，所以它等价于「逐字节相同」。
    ///
    /// 变异：把 [`render_one_row`] 里 `y` 换成 `y + 1`（或让
    /// `draw_glyph_alpha` 少乘一次 alpha）⇒ 本条必红。
    #[test]
    fn whole_page_pixels_are_byte_identical_to_pre_refactor_golden() {
        let Some((_font, _big, canvas)) = golden_page() else {
            return;
        };
        assert_eq!(
            page_hash(&canvas),
            GOLDEN_MIXED_PAGE_FNV64,
            "整页像素必须与重构前逐字节相同（golden 见 GOLDEN_MIXED_PAGE_FNV64）"
        );
    }

    // ───────────── 段 2：按行缓存 ─────────────

    /// 一页 Backlog：`n` 行互不相同的短文本（每项都短于 46 字节 = 一项一行）。
    ///
    /// `salt` 让「换页」测试能造出**完全不同的另一页**。
    fn page_state(n: usize, salt: usize) -> AdvState {
        AdvState {
            lines: (0..n).map(|i| format!("行{salt}号{i}")).collect(),
            ..Default::default()
        }
    }

    /// 已打完（快档）的打字机：每个字 alpha 都是 255。
    fn done_typing(state: &AdvState, dl: crate::adv_driver::DialogueLayout) -> Typewriter {
        let mut typing = Typewriter::new(TypeSpeed::Fast);
        typing.start_page(&page_line_counts_with_layout(state, dl));
        typing
    }

    /// 不带缓存的那一屏（基准）。
    fn render_plain(
        font: &SystemFont,
        big: Option<&SystemFont>,
        state: &AdvState,
        typing: &Typewriter,
        sizes: &[bool],
        dl: crate::adv_driver::DialogueLayout,
        highlight: Option<(core::ops::Range<usize>, u8)>,
    ) -> Canvas {
        render_adv_layer_typed_sized_with_layout_highlighted_rows(
            font, big, state, typing, None, sizes, dl, highlight,
        )
    }

    /// ★ 行缓存的第一硬性质：**像素与不带缓存那条逐字节相同**。
    ///
    /// 每次都从透明页面开始，命中的行靠「逐字节拷贝」落到行槽里 ——
    /// 只要有一处用了 `blend` 去合成预乘的行画布，半透明边缘就会变暗，
    /// 这里立刻红（不会有 ±1 的余地）。
    #[test]
    fn row_cache_matches_uncached_pixels() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let state = page_state(17, 0);
        let sizes = vec![false; 17];
        let typing = done_typing(&state, dl);
        let want = render_plain(&font, None, &state, &typing, &sizes, dl, Some((2..4, 4)));

        let mut cache = RowCache::new();
        let got = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache,
            &font,
            None,
            &state,
            &typing,
            None,
            &sizes,
            dl,
            Some((2..4, 4)),
        );

        assert_eq!(
            got.pixels, want.pixels,
            "行缓存的整页像素必须与不带缓存逐字节相同"
        );
        assert_eq!(
            cache.stats(),
            RowCacheStats {
                hits: 0,
                misses: 17,
                direct: 0
            },
            "第一屏全部未命中（缓存是空的）"
        );
    }

    /// ★ 验收：**翻一格只有 1 行未命中**（16 hit / 1 miss）。
    ///
    /// 这条同时钉住一个决定：`RowKey` **不能**含 `dl.line_y(row)`。
    /// 翻一格时内容整体平移一个槽，`line_y` 全都变了；把它放进键，
    /// 这里就会是 `0 hit / 17 miss`（即「缓存完全没用」）。
    ///
    /// 变异：给 [`RowKey`] 加一个 `y: i32` 字段并在建键时填
    /// `dl.line_y(row)` ⇒ 本条变红（hits 变 0）。
    #[test]
    fn scroll_by_one_row_hits_sixteen_misses_one() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let sizes = vec![false; 17];
        let mut cache = RowCache::new();

        // 第一屏：行0..行16。
        let first = page_state(17, 0);
        let t1 = done_typing(&first, dl);
        render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &first, &t1, None, &sizes, dl, None,
        );
        assert_eq!(cache.stats().misses, 17, "第一屏必须全部现栅格化");

        // 翻一格之后的那一屏：行1..行17（内容整体上移一个槽）。
        let mut second = page_state(18, 0);
        second.lines.remove(0);
        let t2 = done_typing(&second, dl);
        let got = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &second, &t2, None, &sizes, dl, None,
        );
        assert_eq!(
            cache.stats(),
            RowCacheStats {
                hits: 16,
                misses: 1,
                direct: 0
            },
            "翻一格只该重画新露出的那一行"
        );

        // 命中的 16 行不能是「拷错位置」——整页仍须与不带缓存逐字节相同。
        let want = render_plain(&font, None, &second, &t2, &sizes, dl, None);
        assert_eq!(got.pixels, want.pixels, "翻一格之后的整页像素必须一模一样");
    }

    /// ★ 高亮变化只重画**相关的两行**（旧选中行 + 新选中行）。
    ///
    /// 选择的是「按行失效」而不是「整体失效」：段高亮是 Backlog 最热的
    /// 交互路径（鼠标每移过一段都要变色），整体失效等于把行缓存白扔掉。
    ///
    /// 变异：把 `RowKey::highlight` 从键里删掉 ⇒ 本条变红（hits 变 17，
    /// 画面却还停在上一个高亮段）。
    #[test]
    fn highlight_change_redraws_only_the_two_affected_rows() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let state = page_state(17, 1);
        let sizes = vec![false; 17];
        let typing = done_typing(&state, dl);
        let mut cache = RowCache::new();

        render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache,
            &font,
            None,
            &state,
            &typing,
            None,
            &sizes,
            dl,
            Some((3..4, 4)),
        );
        assert_eq!(cache.stats().misses, 17);

        let got = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache,
            &font,
            None,
            &state,
            &typing,
            None,
            &sizes,
            dl,
            Some((5..6, 4)),
        );
        assert_eq!(
            cache.stats(),
            RowCacheStats {
                hits: 15,
                misses: 2,
                direct: 0
            },
            "只该重画「旧高亮行」与「新高亮行」"
        );
        let want = render_plain(&font, None, &state, &typing, &sizes, dl, Some((5..6, 4)));
        assert_eq!(got.pixels, want.pixels, "新高亮段必须真的画出来");
    }

    /// ★ 换页 / 截断后**无残影**。
    ///
    /// 页面画布每帧都是新建的透明画布，所以唯一可能留下残影的路径是
    /// 「旧页的缓存条目被新页命中」。键里带着行文本，这一条挡住的就是
    /// 「为了复用而把文本从键里拿掉」那种加速优化。
    #[test]
    fn page_change_leaves_no_ghost_rows() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let sizes = vec![false; 17];
        let mut cache = RowCache::new();

        let full = page_state(17, 2);
        let t = done_typing(&full, dl);
        render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &full, &t, None, &sizes, dl, None,
        );
        assert_eq!(cache.stats().misses, 17);

        // 换成一页只有 3 行的（截断）：第 3 行以下必须一个像素都没有。
        let short = page_state(3, 3);
        let t2 = done_typing(&short, dl);
        let got = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &short, &t2, None, &sizes, dl, None,
        );
        let first_empty = dl.line_y(3);
        for y in first_empty..SCREEN_HEIGHT {
            for x in 0..SCREEN_WIDTH {
                assert_eq!(
                    got.get(x, y).map(|p| p[3]),
                    Some(0),
                    "第 {y} 行还留着上一页的墨迹（换页残影）"
                );
            }
        }
        let want = render_plain(&font, None, &short, &t2, &sizes, dl, None);
        assert_eq!(got.pixels, want.pixels, "截断后整页必须与不带缓存相同");
    }

    /// ★ 缓存容量上界固定 = 可见行数上限，不随翻页增长。
    ///
    /// 变异：把 `insert` 里的 LRU 淘汰删掉（只 push）⇒ 本条变红
    /// （`len()` 会涨到 5 页 x 17 行）。
    #[test]
    fn row_cache_capacity_is_bounded_by_line_cap() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let sizes = vec![false; 17];
        let mut cache = RowCache::new();

        for salt in 0..5 {
            let state = page_state(17, 100 + salt);
            let typing = done_typing(&state, dl);
            render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
                &mut cache, &font, None, &state, &typing, None, &sizes, dl, None,
            );
        }

        assert_eq!(cache.capacity(), dl.line_cap, "容量上界 = 可见行数上限");
        assert!(
            cache.len() <= dl.line_cap,
            "5 页不同的内容之后缓存条数仍须 <= {}，实际 {}",
            dl.line_cap,
            cache.len()
        );
    }

    /// ★ 退路：大字行的字形溢出行槽时，**那一行（及被压到的行）退回整页直画**，
    /// 大小字混排的整页像素仍与不带缓存**逐字节相同**。
    ///
    /// 为什么必须退：40 px 字形塞进 24 px 行槽会压到下一行槽里。
    /// 若把这种行也塞进行画布，溢出的那部分会被 [`Canvas::blend`] 裁掉；
    /// 若给行画布加 padding，相邻行画布就会**重叠**，逐字节拷贝必然覆盖掉
    /// 上一行的墨迹（正确做法要 alpha 混合，而混合正是 ±1 的来源）。
    /// 所以这里不「猜」一个容差，而是让被压到的行按原顺序 blend。
    ///
    /// 变异：把 `if !drawn.clipped` 改成恒真 ⇒ 本条变红（big 行的字形被裁）。
    #[test]
    fn mixed_big_and_small_rows_fall_back_but_stay_exact() {
        let Some(font) = font() else { return };
        let Some(big) = font_big() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let state = page_state(17, 4);
        let mut sizes = vec![false; 17];
        sizes[5] = true;
        sizes[9] = true;
        let typing = done_typing(&state, dl);
        let mut cache = RowCache::new();

        let got = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache,
            &font,
            Some(&big),
            &state,
            &typing,
            None,
            &sizes,
            dl,
            None,
        );
        let want = render_plain(&font, Some(&big), &state, &typing, &sizes, dl, None);
        assert_eq!(
            got.pixels, want.pixels,
            "大小字混排的整页像素必须与不带缓存逐字节相同"
        );
        let stats = cache.stats();
        assert!(
            stats.direct > 0,
            "大字行必须真的走了「整页直画」的退路，实际统计 {stats:?}"
        );
        assert_eq!(stats.rows(), 17, "17 行都要被统计到：{stats:?}");
    }

    /// ★ 打字机推进时只重画**当前行**。
    ///
    /// 这条钉住 `RowKey::alpha`（逐字 alpha 向量）这个字段：
    /// 只存「可见字数」不够 —— 同一个字的淡入期间计数不变、像素在变。
    #[test]
    fn typing_progress_redraws_only_the_current_row() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let state = page_state(17, 5);
        let sizes = vec![false; 17];
        let counts = page_line_counts_with_layout(&state, dl);
        let mut typing = Typewriter::new(TypeSpeed::Normal);
        typing.start_page(&counts);
        typing.update(0.20);
        let mut cache = RowCache::new();

        let a = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &state, &typing, None, &sizes, dl, None,
        );
        assert_eq!(cache.stats().misses, 17);

        typing.update(0.20);
        let b = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &state, &typing, None, &sizes, dl, None,
        );
        assert_eq!(
            cache.stats(),
            RowCacheStats {
                hits: 16,
                misses: 1,
                direct: 0
            },
            "打字机推进只该重画正在打的那一行"
        );
        assert_ne!(
            a.pixels, b.pixels,
            "本测试必须有区分力：两帧画布应当不同（更多字露出来了）"
        );
    }

    /// 性能对照（默认 `#[ignore]`，手动跑）：
    ///
    /// ```text
    /// cargo test -p desktop --bin desktop measure_row_cache_perf -- --ignored --nocapture
    /// ```
    ///
    /// 交替渲染「第 0 屏」与「翻一格后的第 1 屏」各 200 帧，比「每帧都整页
    /// 重栅格化」与「按行缓存」的平均耗时。**只测 CPU 侧栅格化**：不含 GPU
    /// 上传（上传仍走一级缓存 `TextLayerKey`，本次没动它）。
    ///
    /// 不放进门禁：机器负载会让绝对数字抖动，而门禁要的是确定性的红绿。
    #[test]
    #[ignore = "性能测量，不进两道门禁"]
    fn measure_row_cache_perf() {
        let Some(font) = font() else { return };
        let dl = crate::adv_driver::DialogueLayout::BACKLOG;
        let sizes = vec![false; 17];
        let a = page_state(17, 0);
        let mut b = page_state(18, 0);
        b.lines.remove(0);
        let ta = done_typing(&a, dl);
        let tb = done_typing(&b, dl);
        const FRAMES: usize = 200;

        let t0 = std::time::Instant::now();
        for i in 0..FRAMES {
            let (st, ty) = if i % 2 == 0 { (&a, &ta) } else { (&b, &tb) };
            let _ = render_plain(&font, None, st, ty, &sizes, dl, None);
        }
        let plain_ms = t0.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;

        let mut cache = RowCache::new();
        let _ = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut cache, &font, None, &a, &ta, None, &sizes, dl, None,
        );
        let t1 = std::time::Instant::now();
        for i in 0..FRAMES {
            let (st, ty) = if i % 2 == 0 { (&a, &ta) } else { (&b, &tb) };
            let _ = render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
                &mut cache, &font, None, st, ty, None, &sizes, dl, None,
            );
        }
        let cached_ms = t1.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;

        // 固定开销基准：空页（0 行）也要新建 640x480 画布 —— 两条路径都付这笔钱。
        let empty = AdvState::default();
        let te = done_typing(&empty, dl);
        let t2 = std::time::Instant::now();
        for _ in 0..FRAMES {
            let _ = render_plain(&font, None, &empty, &te, &[], dl, None);
        }
        let empty_ms = t2.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;

        // 逐行开销基准：17 行**全空格**（一个字形都栅格化不了，但 17 行的
        // 折行/建键/循环照跑）。它把「每行固定成本」与「字形栅格化成本」分开。
        let blank = AdvState {
            lines: vec![" ".to_string(); 17],
            ..Default::default()
        };
        let tblank = done_typing(&blank, dl);
        let t3 = std::time::Instant::now();
        for _ in 0..FRAMES {
            let _ = render_plain(&font, None, &blank, &tblank, &sizes, dl, None);
        }
        let blank_ms = t3.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64;

        println!(
            "整页直画 {plain_ms:.3} ms/格 | 按行缓存 {cached_ms:.3} ms/格 | 空页固定开销 {empty_ms:.3} ms/格 | 17 行空行逐行开销 {blank_ms:.3} ms/格 | 加速 {:.2}x | 最后一帧 {:#?}",
            plain_ms / cached_ms,
            cache.stats()
        );
        assert!(
            cached_ms < plain_ms,
            "按行缓存必须更快：{cached_ms:.3} ms vs {plain_ms:.3} ms"
        );
    }
}
