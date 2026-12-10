//! 选项框（`@(ss` … `@)ss`）的**纯计算**布局层：给定选项数 → 版式；给定光标 → 画什么。
//!
//! # 本模块只算，不画、不读资源、不碰键盘
//!
//! 这里没有一个 `SpriteDraw`、没有一个 `TextureId`、没有一次容器读取，也没有
//! 一行输入处理。它只回答两个问题：
//!
//! 1. **n 个选项该用哪张窗口图、行距多少、每行摆在哪个 y**（[`ChoiceLayout`]）
//! 2. **光标在第 k 行时，要画哪些贴图 + 每行文本什么颜色**（[`ChoiceLayout::draw_plan`]）
//!
//! 把「算」和「画」切开，是因为画那一侧需要 GPU 句柄、要管理纹理上传与缓存，
//! 而这里可以在没有资源、没有窗口、没有 GPU 的测试里把**每一个坐标**钉死。
//! 原版的这些坐标全是从 `.text` 段里 90 条 `mov [esp+..], imm` 抄出来的常量
//! （`0x427B8F`–`0x427E1F`），一旦有人「顺手拟合成公式」，观感就会整体错位 ——
//! 所以本模块的测试逐格对照常量表，而不是只测「单调整齐」。
//!
//! # 已逆向证据（`docs/32-选项框.md` §2/§3/§4/§7，`docs/10` §6.2 + D8）
//!
//! | 事实 | 值 | 证据 |
//! |---|---|---|
//! | 窗口切换阈值 | `n <= 3` → `SEL_WIN1`，否则 `SEL_WIN2` | `0x42863C cmp eax,3` / `0x428644 jle` |
//! | 窗口矩形 | `SEL_WIN1` = (117,144) 406×116；`SEL_WIN2` = (117,119) 406×166 | `docs/11` §5（读 `.t32` 头） |
//! | 行距 | n=2→35、3→28、4→30、5→25（**无公式**） | `0x427B8F`–`0x427E1F` 常量表 |
//! | 高亮条 `SEL_BAR2` | `pasel.t32` 375×25（红色实心条），x=136，`y = 锚点 - 3` | `0x42803B` `OpenGObj(...,0)` + `0x428183` `Move(136,189)` |
//! | 背景条 `SEL_BAR1` | `pasbar.t32` 360×20（只有一条淡青下划线），x=139，`y = 锚点` | `0x427FC9` `OpenGObj(...,1)` + `0x42816E` `Move(139,192)` |
//! | 文本 | x=160，`y = 行锚点 - 1`（**行顶**，不是基线） | 常量表「文本层」；`0x4281DF` `CreateTextObj` 的实参 |
//! | 居中判据 | 文字 20px 在 25px 红条里居中：`锚点+9.0` vs `锚点+9.5` | 见 [`Y_HIGHLIGHT_OFFSET`] 的换算 |
//! | 选中色 | `\c(4)` = 黄色（`Font.tbl` 色表第 4 项 = `0xFFFF00`） | `sub_4289B0` `0x428B05` 的 `"\c(4)%s\c(0)"` |
//!
//! ## 为什么 n>3 换窗口不是「美学选择」
//!
//! WIN1 高 116：3 行时 `2*28 + 20 = 76` 装得下，4 行要 `3*30 + 20 = 110`
//! 加上顶部留白就溢出；WIN2 高 166 装 5 行只要 `4*25 + 20 = 120`。
//! 所以换图是**装不下**逼出来的，`0x42863C` 的 `>3` 与坐标表互相印证
//! （`docs/32` §1 末段）。本模块把这两个数分开存：窗口按 `n > 3` 选，
//! 行距按 n 查表，**不互相推导** —— 它们是两张独立的证据表。
//!
//! ## 为什么行距存成字面量表、不写公式
//!
//! 35 / 28 / 30 / 25 这组数**没有任何规律**（`docs/32` §3.2 明说「是美术手调常量」）。
//! 任何拟合（比如按窗口高度均分、按行数线性插值）都会在某一档上错几个像素，
//! 而选项框是每行都要对齐的东西，错 2px 就看得出来。所以这里只有
//! [`ANCHOR_Y`] 一张字面量表和 [`ROW_SPACING`] 一张字面量表，
//! 测试逐格对照 `docs/32` §3.2 的 15 行坐标。
//!
//! # 未确认 / 边界（不要当成定论）
//!
//! 1. **`n = 0`**：原版 `switch` 没有 `case 0`，`v35`/`v33` 未初始化就用（UB，
//!    `docs/32` §13.4）。本模块按「**不构建任何行**」处理，窗口仍按 `n<=3`
//!    报 `SEL_WIN1`（这一档在对空框上没有意义）。这是移植的取舍，不是复刻。
//! 2. **`n > 5`**：原版 `sub_4202C0` 数到 5 就截断（`if (++n >= 5) break`），
//!    所以**线上不可能出现 6 项以上**，也就没有任何一档版式被逆向过。
//!    本模块把 n **钳到 5**（与「原版直接丢弃多余项」一致），并用
//!    [`ChoiceLayout::overflow`] 把「脚本给了几项、丢掉几项」如实报出去 ——
//!    **不猜第 6/7 项的 y**。见 `more_than_five_options_are_clamped` 测试。
//! 3. ~~文本层的 x~~ **已于 2026-12-11 结案**：`docs/32` §5 说
//!    `CreateTextObj` 的实参是**背景层**坐标 `(136, 锚点-3)`，那是伪 C 的误读。
//!    逐条读 `0x4281C5`–`0x4281DF` 的字节可见两个 int 实参都落在**文本层指针**
//!    `v33` 上（`*(_DWORD *)&v6[v10]` = `v33[0]`、`*(_DWORD *)((char *)v7 + v9)`
//!    = `v33[1]`），即 `(160, 锚点-1)`。§5 那段警告作废，`docs/32` §14 已更正。
//! 4. **选中行文字是不是黄色**：`\c(4)` 只在 `sub_4289B0` 写**履历/存档文本**时
//!    被证实；「选中那一行当场显示成黄色」是 `docs/32` §13 的**中等置信推测**。
//!    本模块按它实现（[`SELECTED_COLOR_INDEX`]），并把它标成推测。
//! 5. **高亮条 `/8` 缓动的符号方向**：`0x402750` 只写了 `if (v == 0) v = ±1`，
//!    文档没给出符号。本模块按「朝目标方向」走（否则永远到不了），见
//!    [`ease_step`]，该符号属**推断**。
//!
//! # 接线（由 lead 在 `modes/adv/mod.rs` 做，本文件不碰）
//!
//! 本文件是独立模块，**尚未被 `mod` 声明**，所以现在不在 `cargo test` 里跑
//! （模块级 `allow(dead_code)` 就是为此）。接上后需要做四件事：
//!
//! 1. `mod choice;`（挨着 `mod bg;`）
//! 2. `Advance::Choices` 时 `ChoiceLayout::new(options.len())`，并加载
//!    [`ChoiceWindow::resource`] / `pasbar.t32` / `pasel.t32` 四张贴图
//! 3. 每帧用 [`ChoiceLayout::draw_plan`] 出贴图与文本，文本画进现有文字层
//!    （`adv_text` 那张 640×480 画布），颜色取 [`Color::rgb`]
//! 4. ↑↓←→ 改光标、Enter 走 `driver.choose(k)` —— **输入与 VM 语义都在 mod.rs**，
//!    本模块一行都不碰
#![allow(
    dead_code,
    reason = "纯计算模块，接线点在 modes/adv/mod.rs（不在本任务写权限内），见模块文档「接线」"
)]

use fmt_font::layout;
use fmt_font::render::color_for_index;

// ---------------------------------------------------------------------------
// 常量：全部来自反编译常量表，逐值可核
// ---------------------------------------------------------------------------

/// 原版选项数上限（`sub_4202C0`：`if ( ++n >= 5 ) { 吞剩余行; return; }`）。
///
/// 用途有两个：一是把法外的 `n` 钳回被逆向过的范围（[`ChoiceLayout::new`]），
/// 二是让调用方能把「脚本给了 7 项」这件事报出去（[`ChoiceLayout::overflow`]）。
pub const MAX_OPTIONS: usize = 5;

/// 高亮条层的 x（`SEL_BAR2`，`pasel.t32`）。5 组 × 5 行**全是 136**。
///
/// ⚠ 2026-12-11 更正：`docs/32` §3.2 把 3 张表按「高亮 / 文本 / 背景」命名，
/// 但**没有核过哪张表喂给哪个 GObj**。IDA 复核 `sub_427B70`（见 §14）：
///
/// ```asm
/// ; n=1 的 case（0x4280BE），三张表按「A / B / C」分到三个局部指针
/// 4280be  lea edx, [esp+0x48]      ; 表 A = (139,192)  → [esp+0x18]
/// 4280c2  lea eax, [esp+0x50]      ; 表 B = (160,191)  → [esp+0x10]
/// 4280ce  lea edi, [esp+0x58]      ; 表 C = (136,189)  → edi
/// ; 两次 Move（__thiscall，参数自右向左压栈；push 会改 esp，注意偏移）
/// 42814e  mov eax, [esp+0x18]      ; 表 A
/// 428158  push 1 / 428166 push ecx / 428167 push edx
/// 428162  mov eax, [esp+0x28]      ; esp 已 -4 ⇒ 实取 [esp0+0x24] = v38
/// 42816e  call Move                ; Move(man, *v38, 139, 192, 1)
/// 428170  mov edx, [edi+4]         ; 表 C 的 y
/// 428173  mov ecx, [esp+0x28]      ; v39
/// 428183  call Move                ; Move(man, *v39, 136, 189, 1)
/// ; v38 = "SEL_BAR1" 键 OpenGObj(..., 1) 的结果（0x427FC9 段）
/// ; v39 = "SEL_BAR2" 键 OpenGObj(..., 0) 的结果（0x42803B 段）
/// ```
///
/// 即 **`SEL_BAR1`（`pasbar.t32`，360×20）吃表 A（x=139）**，
/// **`SEL_BAR2`（`pasel.t32`，375×25，红色选中条）吃表 C（x=136）**。
/// 解码两张贴图的像素也能独立佐证：`pasel.t32` 是实心暗红（`R=152,G=43,B=23,A=217`），
/// `pasbar.t32` 只有一条淡青色下划线（透明率 91%），红色高亮条不可能是后者。
pub const X_HIGHLIGHT: i32 = 136;

/// 文本层的 x。理由同上：全表恒定 160（另见模块文档「未确认」第 3 条）。
pub const X_TEXT: i32 = 160;

/// 背景条层的 x（`SEL_BAR1`，`pasbar.t32`）。全表恒定 139。
pub const X_BACKGROUND: i32 = 139;

/// 文本层相对「行锚点」的 y 偏移：`文本_y = 锚点_y - 1`。
///
/// 三层共用同一个行锚点，各自只差一个贴图基线（`docs/32` §3.2 规律 2）。
/// 原版 `CGMan::CreateTextObj` 的第 2 个 int 实参**就是表 B 的 y**
/// （`4281c5`/`4281cd`：`*(_DWORD *)&v6[v10]` / `*(_DWORD *)((char *)v7 + v9)`
/// 都指向表 B），所以这条不是拟合出来的，是实参本身。
///
/// 它的语义是**文字行顶**、不是基线：`docs/12` §3.4 已核
/// `基线 = 字体表项 +80(tmAscent) + 起始Y`，`fmt-font` 的 `GlyphBitmap::top`
/// 也是「相对行顶」（`font.rs` 注释「定位在 (0, ascent)」）。
pub const Y_TEXT_OFFSET: i32 = -1;

/// 高亮条层相对行锚点的 y 偏移：`高亮_y = 锚点_y - 3`。
///
/// 25 高的红条比 20 高的文字高 5px，上下各让 2（向下取整），所以取 `-3`：
///
/// ```text
/// 红条   [锚点-3, 锚点+22)   25px   中心 锚点+9.5
/// 文字   [锚点-1, 锚点+19)   20px   中心 锚点+9.0    ← 差 0.5px，即「居中」
/// ```
///
/// 对齐测试 [`tests::choice_text_is_centered_within_the_red_sel_bar2`] 就是钉这条。
pub const Y_HIGHLIGHT_OFFSET: i32 = -3;

/// 背景条层相对行锚点的 y 偏移：`背景_y = 锚点_y + 0`。
///
/// `pasbar.t32` 只有最底一行有像素（下划线），所以它贴的是**行底**：
/// 条顶 = 锚点，下划线落在 `锚点+19`，和文字最后一行（`锚点+18`）齐平。
pub const Y_BACKGROUND_OFFSET: i32 = 0;

/// `SEL_BAR1`（`pasbar.t32`）尺寸，读 `.t32` 头实测（`docs/32` §1）。
pub const SEL_BAR1_SIZE: (u32, u32) = (360, 20);
/// `SEL_BAR2`（`pasel.t32`）尺寸，读 `.t32` 头实测（`docs/32` §1）。
pub const SEL_BAR2_SIZE: (u32, u32) = (375, 25);

/// 选项文字的字号（= `BODY_CELL_HEIGHT`；`docs/39` 已核 `MulDiv(15,96,72) = 20`）。
///
/// 选项文本是 `CGMan::CreateTextObj` 直接建的 20px 文本对象（`docs/32` §5），
/// 用**行顶**定位（`docs/12` §3.4：`基线 = tmAscent + 起始Y`），
/// 所以在屏幕上的纵向跨度是 `[text_y, text_y + 20)`。
///
/// 它是「文字是否在 25px 红条里居中」这条判据的另一半 —— 没有它就算不出版心。
pub const CHOICE_TEXT_HEIGHT: i32 = 20;

/// 选中行文字用的色号：`\c(4)`。
///
/// 证据：`sub_4289B0 @ 0x428B05` 写 `wsprintfA("\\c(4)%s\\c(0)", ...)`。
/// `Font.tbl` 第 4 项 = `0xFFFF00`，即黄色（见 `fmt_font::layout::FONT_COLORS`）。
pub const SELECTED_COLOR_INDEX: u8 = 4;

/// 每档选项数的**行锚点 y**（高亮条层的 y），逐格抄自常量表（`docs/32` §3.2）。
///
/// ```text
/// n  行锚点 y（高亮条层）
/// 1  192
/// 2  175, 210
/// 3  164, 192, 220
/// 4  147, 177, 207, 237
/// 5  143, 168, 193, 218, 243
/// ```
///
/// 下标就是 n，所以第 0 项是空表（n=0 原版是 UB，见模块文档）。
/// **不要**把它换成「起始 y + i × 行距」的公式：行距本身是手调常量，
/// 起始 y 也随之手调（n=5 的 143 与 n=1 的 192 之间没有任何可推的关系）。
const ANCHOR_Y: [&[i32]; MAX_OPTIONS + 1] = [
    &[],
    &[192],
    &[175, 210],
    &[164, 192, 220],
    &[147, 177, 207, 237],
    &[143, 168, 193, 218, 243],
];

/// 每档选项数的行距，逐值抄自常量表（`docs/32` §3.2）。
///
/// 下标就是 n。n<=1 时无行距可言，填 0。
/// 35 / 28 / 30 / 25 **没有公式**，别拟合（模块文档已说明）。
const ROW_SPACING: [i32; MAX_OPTIONS + 1] = [0, 0, 35, 28, 30, 25];

// ---------------------------------------------------------------------------
// 窗口
// ---------------------------------------------------------------------------

/// 选项框用哪张窗口底图。
///
/// 只有两张，判据是**严格大于 3**（`0x42863C` 的 `cmp eax, 3` + `0x428644 jle`
/// 跳到 `SEL_WIN1`），所以 1/2/3 项全用 WIN1，4/5 项用 WIN2。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChoiceWindow {
    /// `SEL_WIN1`（`paswin1.t32`）—— 1~3 项
    SelWin1,
    /// `SEL_WIN2`（`paswin2.t32`）—— 4~5 项
    SelWin2,
}

impl ChoiceWindow {
    /// 按选项数选窗口：`n <= 3` → WIN1，否则 WIN2。
    ///
    /// 单独做成函数而不是让 [`ChoiceLayout::new`] 内联，是为了让「阈值 3」
    /// 只有一处，测试能直接钉它（`window_switch_is_strictly_greater_than_three`）。
    pub const fn for_count(count: usize) -> Self {
        // `> 3` 是**严格大于**：`cmp eax,3` / `jle` 说明 n==3 走 WIN1。
        if count > 3 {
            Self::SelWin2
        } else {
            Self::SelWin1
        }
    }

    /// `Adv.tbl` 里的窗口键名（查资源用这个名字）。
    pub const fn key(self) -> &'static str {
        match self {
            Self::SelWin1 => "SEL_WIN1",
            Self::SelWin2 => "SEL_WIN2",
        }
    }

    /// 容器里的贴图文件名。**表里给什么用什么**，不要按号拼。
    pub const fn resource(self) -> &'static str {
        match self {
            Self::SelWin1 => "paswin1.t32",
            Self::SelWin2 => "paswin2.t32",
        }
    }

    /// 窗口左上角的屏幕坐标 `(x, y)`，读 `.t32` 头实测（`docs/11` §5）。
    pub const fn pos(self) -> (i32, i32) {
        match self {
            Self::SelWin1 => (117, 144),
            Self::SelWin2 => (117, 119),
        }
    }

    /// 窗口尺寸 `(w, h)`，读 `.t32` 头实测。
    pub const fn size(self) -> (u32, u32) {
        match self {
            Self::SelWin1 => (406, 116),
            Self::SelWin2 => (406, 166),
        }
    }
}

// ---------------------------------------------------------------------------
// 行
// ---------------------------------------------------------------------------

/// 选项框里的一行：**只有一个行锚点**，三层各自按固定偏移落位。
///
/// # 为什么只存锚点 y
///
/// 三层（高亮条 `SEL_BAR2` / 文本 / 背景条 `SEL_BAR1`）的 x 分别恒为
/// 136 / 160 / 139，y 分别是 `锚点-3` / `锚点-1` / `锚点` —— 这是
/// `docs/32` §3.2 的「规律 2」+ §14 的层归属更正，全 5 档 × 每档所有行无一例外。
/// 把三个 y 都存下来就等于把同一个事实写三遍，改一处忘两处。所以只存锚点，
/// 另外两个由方法算。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceRow {
    /// 行下标（0 起）
    pub index: usize,
    /// 行锚点 y（三层共同基准，屏幕坐标）
    pub anchor_y: i32,
}

impl ChoiceRow {
    /// 高亮条 `SEL_BAR2` 该行的左上角 `(x, y)`（`y = 锚点 - 3`）。
    pub const fn highlight_pos(self) -> (i32, i32) {
        (X_HIGHLIGHT, self.highlight_y())
    }

    /// 文本该行的绘制原点 `(x, y)`（`text_y = 锚点 - 1`）。
    ///
    /// 注意这是**文字绘制原点**，不是某个贴图的左上角 —— 文本层没有贴图，
    /// 原版是 `CGMan::CreateTextObj` 直接建 20px 字号的文本对象（`docs/32` §5）。
    pub const fn text_pos(self) -> (i32, i32) {
        (X_TEXT, self.text_y())
    }

    /// 背景条 `SEL_BAR1` 该行的左上角 `(x, y)`（`y = 锚点 + 0`）。
    pub const fn background_pos(self) -> (i32, i32) {
        (X_BACKGROUND, self.background_y())
    }

    /// 高亮条 y（屏幕坐标）。25px 红条的**贴图顶边**。
    pub const fn highlight_y(self) -> i32 {
        self.anchor_y + Y_HIGHLIGHT_OFFSET
    }

    /// 文本行 y（屏幕坐标）。是**文字行顶**（基线 = 行顶 + 字体 tmAscent）。
    pub const fn text_y(self) -> i32 {
        self.anchor_y + Y_TEXT_OFFSET
    }

    /// 背景条 y（屏幕坐标）。
    pub const fn background_y(self) -> i32 {
        self.anchor_y + Y_BACKGROUND_OFFSET
    }

    /// 该行在窗口内的局部 y（`锚点 - 窗口 pos_y`）。
    ///
    /// `docs/32` §3.3 用这张表说明「4 行确实塞不进 WIN1」，
    /// 也是将来要做窗口内裁剪时唯一需要的坐标。
    pub const fn local_anchor_y(self, window: ChoiceWindow) -> i32 {
        self.anchor_y - window.pos().1
    }
}

// ---------------------------------------------------------------------------
// 版式
// ---------------------------------------------------------------------------

/// 一次选项框的版式：窗口 + 行距 + 每行锚点。
///
/// 构造只做查表，没有 IO、没有 panic 路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceLayout {
    /// 调用方要的选项数（**未钳位**，用来如实报告被丢掉几项）
    requested: usize,
    /// 实际布局的选项数（已钳到 `MAX_OPTIONS`）
    count: usize,
    /// 每行锚点，长度恒为 `count`
    rows: Vec<ChoiceRow>,
    /// 用哪张窗口底图
    window: ChoiceWindow,
    /// 行距（n<=1 为 0）
    spacing: i32,
}

impl ChoiceLayout {
    /// 按选项数算出整份版式。
    ///
    /// # 超范围的处理（**不是猜**）
    ///
    /// * `count == 0`：原版走 `default` 分支拿未初始化的栈值摆条（UB，
    ///   `docs/32` §13.4），移植按「不构建」处理 → 0 行。
    /// * `count > 5`：原版 `sub_4202C0` 数到 5 就停，多出来的**根本不会进选项框**。
    ///   这里同样钳到 5，并把差额留在 [`Self::overflow`] 里让人看见。
    ///   **没有**逆向过第 6 项的坐标，因此不发明它。
    pub fn new(count: usize) -> Self {
        // 先留一份**原始**选项数：`requested()` 要能如实报出「脚本给了 7 项」，
        // 钳位后的 5 只是布局用的。两者混成一个字段，日志里就再也看不出丢弃了。
        let requested = count;
        let count = count.min(MAX_OPTIONS);
        let anchors = ANCHOR_Y[count];
        // 防御：常量表自身写错时不要静默地少画一行。这是纯算术自检，
        // 正常永远不触发；用 debug_assert 而不是 panic，免得让版式表成为崩溃点。
        debug_assert_eq!(
            anchors.len(),
            count,
            "常量表 ANCHOR_Y[{count}] 的行数与 n 不一致"
        );
        let rows: Vec<ChoiceRow> = anchors
            .iter()
            .enumerate()
            .map(|(index, &anchor_y)| ChoiceRow { index, anchor_y })
            .collect();
        Self {
            requested,
            count,
            rows,
            window: ChoiceWindow::for_count(count),
            spacing: ROW_SPACING[count],
        }
    }

    /// 实际布局的选项数（已钳到 [`MAX_OPTIONS`]）。
    pub fn count(&self) -> usize {
        self.count
    }

    /// 是否是空框（n=0）。
    ///
    /// 存在的理由：`count()` 会钳位，调用方需要判断「这次到底有没有东西画」。
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// 调用方要的选项数（**未钳位**）。
    ///
    /// 与 [`Self::count`] 不同点在于它保留了「脚本给了 7 项」这个事实 ——
    /// 原版会静默丢弃多出的项，我们至少要能把它打到日志里。
    pub fn requested(&self) -> usize {
        self.requested
    }

    /// 被钳掉的项数（`requested - count`，正常恒为 0）。
    ///
    /// 非 0 说明脚本给了原版上限以外的选项数。**这不是错误但值得说一声**：
    /// 第 6 项及以后的坐标从未被逆向过，本实现不猜它们。
    pub fn overflow(&self) -> usize {
        self.requested.saturating_sub(self.count)
    }

    /// 该用哪张窗口底图（`n <= 3` → WIN1，`n > 3` → WIN2）。
    pub fn window(&self) -> ChoiceWindow {
        self.window
    }

    /// 行距（n=1/0 时为 0）。
    pub fn row_spacing(&self) -> i32 {
        self.spacing
    }

    /// 所有行，按 y 递增。
    pub fn rows(&self) -> &[ChoiceRow] {
        &self.rows
    }

    /// 取第 `i` 行；越界返回 `None`。
    pub fn row(&self, i: usize) -> Option<&ChoiceRow> {
        self.rows.get(i)
    }

    /// 第 `i` 行的行锚点 y（= 高亮条层的 y）。
    ///
    /// 越界时 panic：调用方拿到的 `i` 来自光标，越界说明**光标与版式脱节**，
    /// 那是接线 bug，静默返回 0 会把 bug 变成「第一行莫名高亮」这种更难查的现象。
    /// 想避免 panic 的调用方用 [`Self::row`] / [`Self::row_y_opt`]。
    pub fn row_y(&self, i: usize) -> i32 {
        self.row_y_opt(i)
            .unwrap_or_else(|| panic!("选项行下标 {i} 越界（只有 {} 行）", self.count))
    }

    /// 同 [`Self::row_y`]，但越界返回 `None`。
    pub fn row_y_opt(&self, i: usize) -> Option<i32> {
        self.rows.get(i).map(|r| r.anchor_y)
    }

    /// 第 `i` 行高亮条的**目标**位置 `(x, y)`。
    ///
    /// 只给目标，不给缓动中间值：`/8` 缓动是**每帧**的动画状态
    /// （`0x402750` 用 5ms 定时器重入），属于调用方的时序，不属于版式。
    /// 调用方拿这个目标配 [`ease_step`] 即可。
    pub fn highlight_target(&self, i: usize) -> Option<(i32, i32)> {
        self.rows.get(i).map(|r| r.highlight_pos())
    }

    /// 鼠标命中：`(x, y)` 落在第几行的**命中矩形**里。
    ///
    /// # 命中矩形 = `SEL_BAR2`（375×25 红条）的矩形
    ///
    /// `docs/10` §1 第 4 行（`:22`）给的判据是
    /// 「鼠标命中走**对象矩形** + **索引顺序 = 优先级**」。具体是哪个对象，
    /// `sub_402070` 给了唯一答案（`0x402070`）：
    ///
    /// ```c
    /// sub_401DB0(idx, &rc, 0);          // 0x401DB0：CGMan::GetRect(this[11], this[18][idx])
    /// return rc.left <= pt->x && pt->x < rc.right && rc.top <= pt->y && pt->y < rc.bottom;
    /// ```
    ///
    /// `this[18]` = `sub_427B70` 里 `CopyGObj(*v39, 0)` 那一族，而 `*v39` 是
    /// **"SEL_BAR2" 键**开出来的对象（`0x42803B`），即 `pasel.t32` 375×25，
    /// 摆位用表 C `(136, 锚点-3)`。所以命中矩形 = **红条矩形**，不是背景条。
    ///
    /// ⚠ 2026-12-11 更正：这里原先用 `SEL_BAR1_SIZE`（360×20）@ `background_pos()`，
    /// 与汇编不符（对象错了、位置也跟着错）。改坐标后必须同步改命中，
    /// 否则「红条画在哪」和「点哪算选中」会差 3px（上沿）/3px（左沿）。
    ///
    /// # 为什么要 `count`
    ///
    /// 版式来自查表（最多 5 档），脚本给的选项数可能**少于**版式行数。
    /// 只对真实存在的行做命中，否则会返回一个 `options` 里没有的下标。
    ///
    /// # `y` 开区间
    ///
    /// 上闭下开 `[y, y+h)`：n=5 时行距 25 = 条高 25，相邻两行贴边，
    /// 用闭区间会让边界像素同时命中两行，取到哪一个取决于遍历顺序 ——
    /// 那是不可预期的，所以要排除掉。（n=2/3/4 的行距比 25 大，
    /// 行间留缝，缝里不命中任何行 —— 原版 `sub_401F00` 在缝里同样返回 -1。）
    pub fn hit_test(&self, count: usize, x: f32, y: f32) -> Option<usize> {
        let n = self.count.min(count);
        let (bw, bh) = SEL_BAR2_SIZE;
        self.rows.iter().take(n).find_map(|row| {
            let (rx, ry) = row.highlight_pos();
            let x0 = rx as f32;
            let y0 = ry as f32;
            (x >= x0 && x < x0 + bw as f32 && y >= y0 && y < y0 + bh as f32).then_some(row.index)
        })
    }

    /// 算出「光标在第 k 行」时该画什么。
    ///
    /// # 层序**按原版 priority 升序**，顺序即绘制顺序（后者盖前者）
    ///
    /// | 层 | priority | 数量 |
    /// |---|---|---|
    /// | 窗口底图 | `0x1110` | 1 |
    /// | 背景条 `SEL_BAR1` | `0x1111` | n（每行一个，**光标行不画**） |
    /// | 高亮条 `SEL_BAR2` | `0x1112` | 1（只有光标行） |
    /// | 文本 | `0xF000` | n（在 `labels` 里，永远最后画） |
    ///
    /// 这就是 `docs/32` §1/§4 的两条 priority 结论的落地：高亮条压在背景条上、
    /// 文本压在两者之上。`labels` 单独成一个列表而不是塞进 `sprites`，
    /// 是因为文本**没有贴图**，走的是另一条绘制路径。
    ///
    /// # 光标行为什么不画 `SEL_BAR1`
    ///
    /// `sub_402130`（`0x402130`，逐行刷新可见性）有明显的两支：
    ///
    /// ```c
    /// if ( row != this[14] || (flags[row] & 4) ) {      // A 支：非选中行 / 禁用行
    ///     Show(man, this[17][row], v13 == 0 ? vis : 0); //   SEL_BAR1 显示
    ///     Show(man, this[18][row], 0);                  //   SEL_BAR2 隐藏
    /// } else {                                          // B 支：选中且启用
    ///     Show(man, this[17][row], (flags[row] & 0x10) ? vis : 0); // SEL_BAR1 隐藏
    ///     Show(man, this[18][row], vis);                //   SEL_BAR2 显示
    /// }
    /// ```
    ///
    /// 真实行的 `flags` 恒为 0（`sub_427B70` 先把 `flags[0..count+4]` 全清 0，
    /// 只有第 `count`/`count+1`/`count+3` 三个人造项才写 `0x80000000`/`8`/`4`），
    /// 所以 `flags[row] & 0x10 == 0` ⇒ **选中行的 `SEL_BAR1` 一定是隐藏的**。
    /// 这也符合贴图内容：`pasbar.t32` 只有一条淡青色下划线，红色高亮条
    /// 盖上去以后那根线还从 alpha 217 的红条里透出来 —— 那是复刻里多出来的东西。
    ///
    /// # `cursor`
    ///
    /// `Some(k)` = 第 k 行选中；`None` = 还没选中（原版 `this[14] == -1` 的初态）。
    /// 越界的 `k` 按 `None` 处理（原版也是「越界即无有效选中」，
    /// `sub_401DF0` 的 `this[14] == -1` 分支）。
    pub fn draw_plan(&self, options: &[String], cursor: Option<usize>) -> ChoiceDrawPlan {
        // 版式与文本条数对不上时按**较少的那个**画：版式是查表来的，
        // 文本是运行期给的，少画一行比越界读 options 安全。
        let n = self.count.min(options.len());
        let cursor = cursor.filter(|k| *k < n);

        let mut sprites = Vec::with_capacity(n * 2 + 2);
        let mut labels = Vec::with_capacity(n);

        if n > 0 {
            // ① 窗口底图（最底）
            let (wx, wy) = self.window.pos();
            let (ww, wh) = self.window.size();
            sprites.push(ChoiceSprite {
                layer: ChoiceLayer::Window,
                resource: self.window.resource(),
                x: wx,
                y: wy,
                width: ww,
                height: wh,
                row: None,
            });

            // ② 每行的背景条（固定不动；原版 `CopyGObj(*v38, 1)` → 每行一份）
            //
            // 光标行**不画**：`sub_402130` B 支把选中行的 `SEL_BAR1` 明确隐藏
            // （见上方「光标行为什么不画 SEL_BAR1」）。
            for row in self.rows.iter().take(n) {
                if cursor == Some(row.index) {
                    continue;
                }
                let (x, y) = row.background_pos();
                sprites.push(ChoiceSprite {
                    layer: ChoiceLayer::Background,
                    resource: SEL_BAR1_RESOURCE,
                    x,
                    y,
                    width: SEL_BAR1_SIZE.0,
                    height: SEL_BAR1_SIZE.1,
                    row: Some(row.index),
                });
            }

            // ③ 唯一那条高亮条，只出现在光标行（原版 `CopyGObj(*v39, 0)`）
            //
            // 原版给每行都复制了一份 `SEL_BAR2`，但 `sub_402130` A/B 两支把
            // 非光标行的全部 `Show(..., 0)` 隐藏，屏幕上同时只有光标行那一条
            // 可见 —— 所以这里按「1 个 sprite」出图等价，位置取光标行的目标
            // `(136, 锚点-3)`（表 C；见 [`X_HIGHLIGHT`] 的更正说明）。
            if let Some(k) = cursor {
                let (x, y) = self.highlight_target(k).unwrap_or((X_HIGHLIGHT, 0));
                sprites.push(ChoiceSprite {
                    layer: ChoiceLayer::Highlight,
                    resource: SEL_BAR2_RESOURCE,
                    x,
                    y,
                    width: SEL_BAR2_SIZE.0,
                    height: SEL_BAR2_SIZE.1,
                    row: Some(k),
                });
            }

            // ④ 文本（每行一条，最后画）
            for row in self.rows.iter().take(n) {
                let selected = cursor == Some(row.index);
                let (x, y) = row.text_pos();
                labels.push(ChoiceLabel {
                    row: row.index,
                    x,
                    y,
                    runs: label_runs(&options[row.index], selected),
                });
            }
        }

        ChoiceDrawPlan { sprites, labels }
    }
}

/// `SEL_BAR1` 的贴图文件名（每行背景条，`pasbar.t32`）。
///
/// # ⚠ 这是**兜底默认值**，正常路径应该从 `Adv.tbl` 读
///
/// 用户的要求是「资源必须还用原来那些只是更换启动器」——
/// 文件名写死在代码里，就无法保证它和 `Adv.tbl` 里那条记录一致。
/// 如果哪天换了语言版、或者表里那一条改了名，写死的常量会**静默用错图**。
///
/// 所以真正的资源名应该走 [`Adv.tbl` 的 `SEL_BAR1` 记录](docs/11)，
/// 由上层（`modes/adv/mod.rs`）读表后传进来。
///
/// 现在保留这个常量是因为：`choice.rs` 目前是纯布局模块，不持有资源句柄，
/// 读表逻辑在 `mod.rs`。**这是一个已知的债，`adv_table_audit.rs` 会盯着它**：
/// 那条审计要求 `Implemented` 的表记录必须在代码里有读者 ——
/// 等 `mod.rs` 改成读表后，这里的硬编码常量就可以删掉。
///
/// 值本身是核实的（`docs/11` §3.3：`SEL_BAR1` = `pasbar.t32`），
/// 只是**来源应该是表而不是字面量**。
pub const SEL_BAR1_RESOURCE: &str = "pasbar.t32";

/// `SEL_BAR2` 的贴图文件名（高亮条，`pasel.t32`）。
///
/// 同 [`SEL_BAR1_RESOURCE`]：兜底默认值，正常路径应读 `Adv.tbl`。
pub const SEL_BAR2_RESOURCE: &str = "pasel.t32";

// ---------------------------------------------------------------------------
// 颜色与文本
// ---------------------------------------------------------------------------

/// 一个 RGB 颜色（直通 alpha，逐通道 0..=255）。
///
/// # 为什么不自己写色表
///
/// `\c(n)` 的色表在 `Font.tbl` 的 `FONT_COLOR` 段，`fmt-font` 已经把它钉成
/// [`fmt_font::layout::FONT_COLORS`] 并有真实资源回归测试。这里只是把
/// 那个 32 位值拆成三个字节，**不复制表、不重新解释索引语义**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color([u8; 3]);

impl Color {
    /// 白色（`\c(0)`，也是未指定色号时的默认）。
    pub const WHITE: Self = Self([0xFF, 0xFF, 0xFF]);
    /// 黄色（`\c(4)`，选中项）。
    pub const YELLOW: Self = Self([0xFF, 0xFF, 0x00]);

    /// `Font.tbl` 色表下标 → RGB（索引越界时回退 0 号白，与 `fmt-font` 一致）。
    pub fn from_index(index: u8) -> Self {
        Self(color_for_index(index))
    }

    /// 直接用三个通道构造（测试与调试用）。
    pub const fn from_rgb(rgb: [u8; 3]) -> Self {
        Self(rgb)
    }

    /// 三个通道 `[r, g, b]`，交给绘制侧。
    pub const fn rgb(self) -> [u8; 3] {
        self.0
    }
}

/// 把一段带 `\c(n)` 转义的文本切成「同色片段」。
///
/// # 为什么复用 `fmt_font::layout::wrap` 而不是自己解析
///
/// `\c(n)` 的解析已经在 `fmt_font::layout` 里做了，而且它不是「随便找 `\c(`」：
///
/// * 转义**不计入**行宽（原版 `sub_41F650` 只把正文接进行缓冲）；
/// * 色号**饱和到 0..=7**（`\c(99)` → 7 号黑，不是白的）；
/// * `\FontSize(...)` 等其它转义形态也要跳过。
///
/// 自己再写一份必然在某个边界上和它不一致，而这里要的正是**和正文同一套**
/// 色号语义。`width = 0` 表示不换行，所以返回的是一行、`runs` 已按色分组。
///
/// 返回 `(文本, 颜色)`，**转义本身已被剥掉**（不会出现在文本里）。
pub fn parse_color_codes(text: &str) -> Vec<(String, Color)> {
    let mut lines = layout::wrap(text, 0);
    let runs = lines.pop().map(|l| l.runs).unwrap_or_default();
    if runs.is_empty() {
        // `wrap(text, 0)` 对任何输入都返回恰好一行且至少一个 run
        // （`build_line` 保证），所以这条分支只是防 `fmt-font` 将来改语义。
        return vec![(String::new(), Color::from_index(0))];
    }
    runs.into_iter()
        .map(|r| (r.text, Color::from_index(r.color)))
        .collect()
}

/// 一行的文字片段：选中行整体改成高亮色，未选中行保留行内 `\c(n)`。
///
/// # 选中行为什么是整行一个颜色
///
/// 原版把选中的选项文本用 `"\c(4)%s\c(0)"` 包起来写进履历（`0x428B05`），
/// 也就是**整条**染成 4 号色，而不是只染行内某一段。所以这里把该行所有
/// run 统一改成 [`SELECTED_COLOR_INDEX`]，行内自带的其他色号被覆盖。
///
/// ⚠ 「选中那一行当场显示成黄色」仍是 `docs/32` §13 的**中等置信推测**
/// （履历上肯定黄，画面上未被单独证实）；实现按它走，但不是定论。
pub fn label_runs(text: &str, selected: bool) -> Vec<(String, Color)> {
    let mut runs = parse_color_codes(text);
    if selected {
        let c = Color::from_index(SELECTED_COLOR_INDEX);
        for run in &mut runs {
            run.1 = c;
        }
    }
    runs
}

// ---------------------------------------------------------------------------
// 绘制计划
// ---------------------------------------------------------------------------

/// 绘制层次，**声明顺序即 priority 升序**（先画 = 在下面）。
///
/// | 层 | 原版 priority | 说明 |
/// |---|---|---|
/// | [`ChoiceLayer::Window`] | `0x1110` | 窗口底图 |
/// | [`ChoiceLayer::Background`] | `0x1111` | `SEL_BAR1`，每行一份 |
/// | [`ChoiceLayer::Highlight`] | `0x1112` | `SEL_BAR2`，整框一份 |
/// | [`ChoiceLayer::Text`] | `0xF000` | 文本，永远最上 |
///
/// 派生 `Ord` 后，按它排序等价于按 priority 排序 —— 这个等价关系有测试
/// 用**字面量 priority** 钉住，免得将来有人调换枚举顺序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChoiceLayer {
    /// 窗口底图（`SEL_WIN1` / `SEL_WIN2`）
    Window,
    /// 每行的背景条（`SEL_BAR1`）
    Background,
    /// 唯一的高亮条（`SEL_BAR2`）
    Highlight,
    /// 文本（无贴图）
    Text,
}

impl ChoiceLayer {
    /// 该层的原版 priority（`docs/32` §1/§4）。用于测试与调试打印。
    pub const fn priority(self) -> u32 {
        match self {
            Self::Window => 0x1110,
            Self::Background => 0x1111,
            Self::Highlight => 0x1112,
            Self::Text => 0xF000,
        }
    }
}

/// 一个要画的贴图（不含 GPU 句柄 —— 那是接线层的事）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChoiceSprite {
    /// 属于哪一层（决定绘制先后）
    pub layer: ChoiceLayer,
    /// 贴图文件名（在容器里按这个名字找，别按号拼）
    pub resource: &'static str,
    /// 左上角屏幕坐标 x
    pub x: i32,
    /// 左上角屏幕坐标 y
    pub y: i32,
    /// 贴图宽（取自 `.t32` 头实测值）
    pub width: u32,
    /// 贴图高
    pub height: u32,
    /// 属于哪一行；窗口底图为 `None`
    pub row: Option<usize>,
}

/// 一行要画的文字（已按色分组，没有贴图）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceLabel {
    /// 行下标
    pub row: usize,
    /// 文字绘制原点 x
    pub x: i32,
    /// 文字绘制原点 y
    pub y: i32,
    /// 同色片段（`\c(n)` 已剥离）
    pub runs: Vec<(String, Color)>,
}

/// 一帧的绘制计划：贴图 + 文本。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChoiceDrawPlan {
    /// 贴图，**已按 priority 升序排好**，直接按顺序 push 即可
    pub sprites: Vec<ChoiceSprite>,
    /// 文本，每行一条，最后画
    pub labels: Vec<ChoiceLabel>,
}

impl ChoiceDrawPlan {
    /// 某层的贴图数量（测试与调试用）。
    pub fn count_layer(&self, layer: ChoiceLayer) -> usize {
        self.sprites.iter().filter(|s| s.layer == layer).count()
    }

    /// 高亮条那一条（整框最多一条）。
    pub fn highlight(&self) -> Option<&ChoiceSprite> {
        self.sprites
            .iter()
            .find(|s| s.layer == ChoiceLayer::Highlight)
    }
}

// ---------------------------------------------------------------------------
// 高亮条缓动
// ---------------------------------------------------------------------------

/// 高亮条朝目标走一步：`delta = (target - current) / 8`，差值为 0 时走 ±1。
///
/// # 证据
///
/// `sub_402750 @ 0x402750`（`docs/32` §6.3）：
///
/// ```c
/// this[31] = (cx - pt.x) / 8;  if (this[31] == 0) this[31] = ±1;
/// this[32] = (cy - pt.y) / 8;  if (this[32] == 0) this[32] = ±1;
/// CMMTimer::SetTimerEvent(this[24], 5u, 0);     // 5ms 后重入
/// ```
///
/// 也就是「每 8 像素一档」的平滑追随，不是瞬间跳过去。这条行为在
/// `docs/32` §12 的「必须照抄的三条行为」里排第三。
///
/// # 未确认
///
/// 文档只写了 `±1`，**没给符号**。这里取「朝目标方向」（唯一能收敛的选择），
/// 属于**推断**而非证据。C 的整数除法向零截断，所以差值小于 8 时商为 0，
/// 靠这一步兜底，Rust 的 `/` 语义与 C 相同，不必改写。
pub fn ease_step(current: i32, target: i32) -> i32 {
    let diff = target - current;
    if diff == 0 {
        return current;
    }
    let step = diff / 8;
    if step == 0 {
        // 差值 1..=7：整档为 0，强制走 1 像素，否则永远差几个像素到不了
        current + diff.signum()
    } else {
        current + step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 把选项文本转成 `Vec<String>`（测试里少写点样板）。
    fn opts(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("选项{i}")).collect()
    }

    // ---------------------------------------------------------------- 行距

    /// 行距逐档对照常量表：**2→35、3→28、4→30、5→25**。
    ///
    /// 这组数没有公式（`docs/32` §3.2 明说是美术手调），所以只能逐值断言。
    /// 顺便钉住 n<=1 时行距为 0（只有一行，谈不上行距）。
    #[test]
    fn row_spacing_matches_reverse_engineered_table() {
        let want = [(2usize, 35i32), (3, 28), (4, 30), (5, 25)];
        for (n, spacing) in want {
            assert_eq!(
                ChoiceLayout::new(n).row_spacing(),
                spacing,
                "n={n} 的行距必须是常量表里的 {spacing}"
            );
        }
        assert_eq!(ChoiceLayout::new(1).row_spacing(), 0, "1 行无行距");
        assert_eq!(ChoiceLayout::new(0).row_spacing(), 0, "空框无行距");
    }

    /// 行距与锚点表必须自洽：相邻锚点之差 == 查表得到的行距。
    ///
    /// 两张表是**独立抄**的（一张 15 个 y，一张 4 个行距），抄错任意一边这条都会红。
    #[test]
    fn anchors_step_by_exactly_the_row_spacing() {
        for n in 2..=MAX_OPTIONS {
            let l = ChoiceLayout::new(n);
            let spacing = l.row_spacing();
            assert_eq!(
                l.rows().len(),
                n,
                "n={n} 应当有 {n} 行（而不是 {} 行）",
                l.rows().len()
            );
            for i in 1..n {
                let delta = l.rows()[i].anchor_y - l.rows()[i - 1].anchor_y;
                assert_eq!(
                    delta,
                    spacing,
                    "n={n} 的第 {i} 行与第 {} 行的间距应是 {spacing}，实际 {delta}",
                    i - 1
                );
            }
        }
    }

    // ---------------------------------------------------------------- 版式

    /// 窗口选择：`n <= 3` → `SEL_WIN1`，`n > 3` → `SEL_WIN2`（严格大于）。
    ///
    /// 阈值来自 `0x42863C cmp eax,3` + `0x428644 jle`：n==3 走 WIN1。
    /// 资源名与矩形一并钉住（`docs/11` §5 / `docs/32` §1）。
    #[test]
    fn window_switch_is_strictly_greater_than_three() {
        for n in 1..=3 {
            assert_eq!(
                ChoiceLayout::new(n).window(),
                ChoiceWindow::SelWin1,
                "n={n} 应当用 SEL_WIN1（阈值是严格大于 3）"
            );
        }
        for n in 4..=5 {
            assert_eq!(
                ChoiceLayout::new(n).window(),
                ChoiceWindow::SelWin2,
                "n={n} 应当用 SEL_WIN2"
            );
        }

        // 资源真值（读 `.t32` 头实测，不是猜的）
        assert_eq!(ChoiceWindow::SelWin1.key(), "SEL_WIN1");
        assert_eq!(ChoiceWindow::SelWin1.resource(), "paswin1.t32");
        assert_eq!(ChoiceWindow::SelWin1.pos(), (117, 144));
        assert_eq!(ChoiceWindow::SelWin1.size(), (406, 116));
        assert_eq!(ChoiceWindow::SelWin2.key(), "SEL_WIN2");
        assert_eq!(ChoiceWindow::SelWin2.resource(), "paswin2.t32");
        assert_eq!(ChoiceWindow::SelWin2.pos(), (117, 119));
        assert_eq!(ChoiceWindow::SelWin2.size(), (406, 166));
    }

    /// 锚点表逐格对照 `docs/32` §3.2 的「高亮条层」y 值（5 档共 15 个数）。
    ///
    /// 不抽样：n=1..5 的每一个 y 都在里面。
    #[test]
    fn anchors_match_the_constant_table_cell_by_cell() {
        // 直接从文档表格抄一遍（独立于实现里的常量，抄错任一边都会红）
        let table: [&[i32]; 6] = [
            &[],
            &[192],
            &[175, 210],
            &[164, 192, 220],
            &[147, 177, 207, 237],
            &[143, 168, 193, 218, 243],
        ];
        // 用 `enumerate` 而不是下标循环：`n` 既是「选项数」也是 `table` 的下标，
        // 拆开后 clippy 的 `needless_range_loop` 也不会再来。
        for (n, want) in table.iter().enumerate() {
            let l = ChoiceLayout::new(n);
            let got: Vec<i32> = l.rows().iter().map(|r| r.anchor_y).collect();
            assert_eq!(&got[..], *want, "n={n} 的锚点表");
            // row_y 与 rows() 必须是同一份数据
            for (i, y) in got.iter().enumerate() {
                assert_eq!(l.row_y(i), *y, "n={n} 的 row_y({i})");
                assert_eq!(l.row_y_opt(i), Some(*y), "n={n} 的 row_y_opt({i})");
            }
            // 越界是 None（不 panic 的那个接口）
            assert_eq!(l.row_y_opt(n), None, "n={n} 的第 {n} 行不存在");
        }
    }

    /// 三层坐标换算：x 恒为 136/160/139，高亮 `y=锚点-3`、文本 `y=锚点-1`、背景 `y=锚点`。
    ///
    /// 这是 `docs/32` §3.2 的「规律 1 和 2」+ §14 的层归属更正：
    /// x 与选项数无关，三层共享同一个行锚点。全 5 档 × 所有行逐一验算，不抽样。
    ///
    /// ⚠ 2026-12-11 更正：原先高亮 x 写 139、背景 x 写 136，是把表 A（139）当成了
    /// `SEL_BAR2`。IDA 复核 `0x42816E` / `0x428183` 两次 `Move` 的实参 + 解码两张
    /// 贴图像素（`pasel` 是红色实心、`pasbar` 只有下划线），双重证据见
    /// [`X_HIGHLIGHT`] 的文档。
    #[test]
    fn layer_offsets_and_x_are_constant_across_all_n() {
        for n in 1..=MAX_OPTIONS {
            let l = ChoiceLayout::new(n);
            for row in l.rows() {
                assert_eq!(
                    row.highlight_pos(),
                    (136, row.anchor_y - 3),
                    "n={n} 行{} 的高亮条坐标（x=136，y=锚点-3）",
                    row.index
                );
                assert_eq!(
                    row.text_pos(),
                    (160, row.anchor_y - 1),
                    "n={n} 行{} 的文本坐标（y=锚点-1）",
                    row.index
                );
                assert_eq!(
                    row.background_pos(),
                    (139, row.anchor_y),
                    "n={n} 行{} 的背景条坐标（x=139，y=锚点）",
                    row.index
                );
                assert_eq!(row.highlight_y(), row.anchor_y - 3);
                assert_eq!(row.text_y(), row.anchor_y - 1);
                assert_eq!(row.background_y(), row.anchor_y);
            }
        }

        // n=1 的**绝对坐标**必须等于反编译常量表的原值（0x427B8F 段的三张表）：
        //   表 C = 高亮条 (136, 189) / 表 B = 文本 (160, 191) / 表 A = 背景条 (139, 192)
        // 这条钉的是「层 ↔ 表」的对应关系 —— 如果有人把三个 x 再对调回去，这里必红。
        let one = ChoiceLayout::new(1);
        let row = one.row(0).expect("n=1 有且只有一行");
        assert_eq!(row.highlight_pos(), (136, 189), "n=1 高亮条 = 表 C 原值");
        assert_eq!(row.text_pos(), (160, 191), "n=1 文本 = 表 B 原值");
        assert_eq!(row.background_pos(), (139, 192), "n=1 背景条 = 表 A 原值");

        // 贴图尺寸也一并钉住（`.t32` 头实测）
        assert_eq!(SEL_BAR1_SIZE, (360, 20));
        assert_eq!(SEL_BAR2_SIZE, (375, 25));
        assert_eq!(CHOICE_TEXT_HEIGHT, 20);
    }

    /// **对齐铁律**：20px 的文字必须落在 25px 的红色 `SEL_BAR2` 里、且垂直居中（±1px）。
    ///
    /// # 这条测试为什么存在
    ///
    /// 玩家实测：选项文字**贴着红色高亮条的上沿**，条下方空出一截（红条在第 1 行、
    /// 第 2 行都一样偏）。根因不是美术，而是本模块把两张条的坐标表配错了：
    /// 红条 375×25（`SEL_BAR2`）被摆在 `(139, 锚点)` —— 跨度 `[锚点, 锚点+25)`，
    /// 中心 `锚点+12.5`；而文字 20px 在 `[锚点-1, 锚点+19)`，中心 `锚点+9`。
    /// 文字因此比条心高了 **3.5px**，看起来就是「贴上沿、下面空」。
    ///
    /// 正确的原版关系（`docs/32` §3.2 + §14）：红条 `[锚点-3, 锚点+22)`，中心
    /// `锚点+9.5`；文字中心 `锚点+9` —— 差 0.5px，即**居中**（原版取整向下）。
    ///
    /// # 判据用「2×中心」避免浮点
    ///
    /// `中心 = 顶 + 高/2` → 比较 `2*中心 = 2*顶 + 高`。差 1px 的容差 ⇒
    /// `|2*条心 - 2*文字心| <= 2`。（当前实数差 0.5px ⇒ 2×差 = 1。）
    #[test]
    fn choice_text_is_centered_within_the_red_sel_bar2() {
        for n in 1..=MAX_OPTIONS {
            let l = ChoiceLayout::new(n);
            for row in l.rows() {
                let (bar_x, bar_y) = row.highlight_pos();
                let bar_h = SEL_BAR2_SIZE.1 as i32; // 25
                let bar_bottom = bar_y + bar_h; // 开区间下沿
                let text_top = row.text_y();
                let text_bottom = text_top + CHOICE_TEXT_HEIGHT; // 20

                // ① 文字必须整块落在红条**可见范围**内（贴图 25 行全有像素，见像素解码）
                assert!(
                    text_top >= bar_y,
                    "n={n} 行{}：文字顶 {text_top} 跑到红条上沿 {bar_y} 上面去了",
                    row.index
                );
                assert!(
                    text_bottom <= bar_bottom,
                    "n={n} 行{}：文字底 {text_bottom} 超出红条下沿 {bar_bottom}",
                    row.index
                );

                // ② 垂直居中，容差 ±1px（用 2×中心比较，全整数）
                let bar_center2 = bar_y + bar_bottom;
                let text_center2 = text_top + text_bottom;
                let delta2 = (bar_center2 - text_center2).abs();
                assert!(
                    delta2 <= 2,
                    "n={n} 行{}：文字相对红条不居中（文字心 {text_center2}/2 vs 条心 \
                     {bar_center2}/2，差 {}px，容差 1px）；\
                     红条 (x={bar_x}, y={bar_y}, {bar_h}px)，文字 (x={}, y={text_top}, \
                     {CHOICE_TEXT_HEIGHT}px)",
                    row.index,
                    delta2 as f32 / 2.0,
                    row.text_pos().0,
                );
            }
        }
    }

    /// 反向守护：**旧的错误摆法必须被上面那条测试判红**。
    ///
    /// 直接构造「红条摆在 (139, 锚点)」这个历史错误的矩形，算一遍居中度，
    /// 断言它超差 —— 这样如果有人把常量改回去，不只 centering 测试会红，
    /// 这条也会指出「这不是能容忍的偏差，而是 3px 级」。
    #[test]
    fn the_old_wrong_highlight_offset_is_detectably_off_center() {
        let l = ChoiceLayout::new(2);
        let row = l.row(0).expect("n=2 有两行");
        let old_bar_y = row.anchor_y; // 旧实现：高亮条 y = 锚点
        let bar_center2 = old_bar_y + (old_bar_y + SEL_BAR2_SIZE.1 as i32);
        let text_center2 = row.text_y() + (row.text_y() + CHOICE_TEXT_HEIGHT);
        let delta2 = (bar_center2 - text_center2).abs();
        assert!(
            delta2 > 2,
            "若旧摆法（红条 y=锚点）仍在容差内，说明居中判据根本钉不住错位"
        );
        assert_eq!(delta2, 7, "旧摆法的偏差应为 3.5px（2×中心差 7）");
    }

    /// 窗口局部坐标对照 `docs/32` §3.3 的表。
    ///
    /// 这张表是「4 行塞不进 WIN1、5 行才需要 WIN2」的算术依据，
    /// 也是将来做窗口内裁剪时唯一需要的局部坐标。
    #[test]
    fn window_local_rows_match_docs_3_3() {
        let cases: [(usize, ChoiceWindow, &[i32]); 5] = [
            (1, ChoiceWindow::SelWin1, &[48]),
            (2, ChoiceWindow::SelWin1, &[31, 66]),
            (3, ChoiceWindow::SelWin1, &[20, 48, 76]),
            (4, ChoiceWindow::SelWin2, &[28, 58, 88, 118]),
            (5, ChoiceWindow::SelWin2, &[24, 49, 74, 99, 124]),
        ];
        for (n, window, want) in cases {
            let l = ChoiceLayout::new(n);
            assert_eq!(l.window(), window, "n={n} 的窗口");
            let got: Vec<i32> = l.rows().iter().map(|r| r.local_anchor_y(window)).collect();
            assert_eq!(got, want, "n={n} 的窗口局部行锚点");
        }

        // 每档**实际用的**窗口都装得下自己的内容。
        //
        // 内容高 = 行数间距之和 + **红条高（`SEL_BAR2` 25）** =
        // `(n-1)*行距 + 25`。一行里最高的层就是红色高亮条（`pasel` 25 高，
        // 且从 `锚点-3` 起），背景条 20 高、文字 20 高都更矮，所以取 25。
        // 这是常量表与 `.t32` 头尺寸两者直接相减，不是推断。实测就三档：
        //
        // ```text
        // n=1  25  <= 116 (WIN1)
        // n=3  2*28+25 = 81  <= 116 (WIN1)
        // n=4  3*30+25 = 115 <= 166 (WIN2)
        // n=5  4*25+25 = 125 <= 166 (WIN2)
        // ```
        //
        // ⚠ `docs/32` §1 里「4 行用 WIN1 会溢出」那句（`110 + 顶部留白 > 116`）
        // 是文档自己的推导，**本模块不复算也不断言它** —— 顶部留白不是一个
        // 逆向出来的量，把它写进断言就等于替文档背书。
        for n in 1..=MAX_OPTIONS {
            let l = ChoiceLayout::new(n);
            let content = (n as i32 - 1) * l.row_spacing() + SEL_BAR2_SIZE.1 as i32;
            let window_height = l.window().size().1 as i32;
            assert!(
                content <= window_height,
                "n={n} 的内容高 {content} 超过了 {} 的高度 {window_height}",
                l.window().key()
            );
        }
    }

    /// `n = 0`：不构建任何行。原版是 UB，移植按「不构建」处理（**未确认**）。
    #[test]
    fn zero_options_build_nothing() {
        let l = ChoiceLayout::new(0);
        assert!(l.is_empty());
        assert_eq!(l.count(), 0);
        assert_eq!(l.requested(), 0);
        assert_eq!(l.overflow(), 0);
        assert!(l.rows().is_empty(), "0 项不该凭空造出行");
        assert_eq!(l.row_spacing(), 0);
        // 窗口按 `n<=3` 报 WIN1；空框上这一项没有意义，但语义要保持一致
        assert_eq!(l.window(), ChoiceWindow::SelWin1);

        let plan = l.draw_plan(&[], None);
        assert!(plan.sprites.is_empty(), "空框不该画任何贴图");
        assert!(plan.labels.is_empty(), "空框不该画任何文字");
    }

    /// `n > 5`：钳到 5，并把「丢了几项」如实报出去。
    ///
    /// # 为什么是钳位而不是报错
    ///
    /// 原版 `sub_4202C0` 数到 5 就停（`if (++n >= 5) break`），第 6 项
    /// **根本不会进选项框**。所以线上不可能出现 6 项版式，也就没有一档
    /// 被逆向过。钳位 = 复刻「原版丢弃多余项」的行为，`overflow()` = 让
    /// 调用方能把这件事写进日志。**第 6/7 项的 y 一律不猜**（未确认）。
    #[test]
    fn more_than_five_options_are_clamped() {
        let five = ChoiceLayout::new(5);
        for n in 6..=9 {
            let l = ChoiceLayout::new(n);
            assert_eq!(l.count(), MAX_OPTIONS, "n={n} 应钳到 5");
            assert_eq!(l.requested(), n, "requested 要保留原值以便报告");
            assert_eq!(
                l.overflow(),
                n - MAX_OPTIONS,
                "n={n} 应报告丢了 {} 项",
                n - 5
            );
            assert_eq!(l.rows(), five.rows(), "钳到 5 后版式必须与 n=5 完全一致");
            assert_eq!(l.row_spacing(), 25);
            assert_eq!(l.window(), ChoiceWindow::SelWin2);
        }
    }

    // ---------------------------------------------------------------- 颜色

    /// `\c(4)` → **黄色**，`\c(0)` → 白。色表来自 `Font.tbl`（`fmt-font` 已证）。
    #[test]
    fn color_4_is_yellow() {
        assert_eq!(Color::from_index(4), Color::YELLOW);
        assert_eq!(Color::from_index(4).rgb(), [255, 255, 0]);
        assert_eq!(Color::from_index(0), Color::WHITE);
        assert_eq!(Color::from_index(0).rgb(), [255, 255, 255]);

        let runs = parse_color_codes("\\c(4)高亮\\c(0)正常");
        assert_eq!(runs.len(), 2, "两个色段：{runs:?}");
        assert_eq!(runs[0].0, "高亮", "转义要从文本里剥掉");
        assert_eq!(runs[0].1, Color::YELLOW, "\\c(4) 必须是黄色");
        assert_eq!(runs[1].0, "正常");
        assert_eq!(runs[1].1, Color::WHITE, "\\c(0) 是白色");
    }

    /// 色号越界按 `fmt-font` 的既有语义**饱和到 7**（黑），不是回退成白。
    ///
    /// 这条是在钉「复用而不是重写」：自己写解析很容易把 `\c(99)` 当成非法、
    /// 退回默认色，而 `fmt_font::layout::take_escape` 明确把它 clamp 到 7。
    #[test]
    fn out_of_range_color_is_clamped_not_ignored() {
        let runs = parse_color_codes("\\c(99)x");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "x");
        assert_eq!(runs[0].1, Color::from_index(7), "越界色号饱和到 7 号");
        assert_eq!(runs[0].1.rgb(), [0, 0, 0], "7 号是黑色（Font.tbl 第 7 项）");
    }

    /// 无转义 / 空串也要给回一个片段，不能返回空 vec（调用方会少画一行）。
    #[test]
    fn plain_text_yields_one_white_run() {
        assert_eq!(
            parse_color_codes("普通选项"),
            vec![("普通选项".to_string(), Color::WHITE)]
        );
        assert_eq!(
            parse_color_codes(""),
            vec![(String::new(), Color::WHITE)],
            "空串也应有一个（空的）白色片段"
        );
    }

    /// 选中行整行染成 4 号黄色，未选中行保留行内各自的 `\c(n)`。
    #[test]
    fn selected_label_is_forced_yellow() {
        let plain = label_runs("选项", true);
        assert_eq!(plain, vec![("选项".to_string(), Color::YELLOW)]);

        // 行内本来有红色段，选中后也必须整行变黄（原版是整条包进 `\c(4)…\c(0)`）
        let mixed = label_runs("\\c(1)红\\c(0)白", true);
        assert_eq!(mixed.len(), 2);
        assert!(mixed.iter().all(|(_, c)| *c == Color::YELLOW), "{mixed:?}");

        // 未选中时行内色号保留
        let idle = label_runs("\\c(1)红\\c(0)白", false);
        assert_eq!(idle[0].1, Color::from_index(1));
        assert_eq!(idle[1].1, Color::WHITE);
    }

    // ---------------------------------------------------------------- 绘制计划

    /// 绘制计划的构成与顺序：窗口 1 + 背景条（n，光标行除外）+ 高亮条 1 + 文本 n。
    ///
    /// ⚠ 光标行的 `SEL_BAR1` 不画：`sub_402130` B 支对「选中且启用」的行明确
    /// `Show(..., 0)` 隐藏背景条（真实行 `flags==0`，`flags & 0x10` 不成立），
    /// 见 [`ChoiceLayout::draw_plan`] 的「光标行为什么不画 SEL_BAR1」。
    #[test]
    fn draw_plan_has_one_window_one_bar_per_row_and_one_highlight() {
        for n in 1..=MAX_OPTIONS {
            let options = opts(n);
            let l = ChoiceLayout::new(n);
            let plan = l.draw_plan(&options, Some(0));

            assert_eq!(plan.count_layer(ChoiceLayer::Window), 1, "n={n} 窗口底图");
            assert_eq!(
                plan.count_layer(ChoiceLayer::Background),
                n - 1,
                "n={n} 背景条：光标行（0）不画，其余 n-1 行各一条"
            );
            assert_eq!(
                plan.count_layer(ChoiceLayer::Highlight),
                1,
                "n={n} 高亮条整框只有一条"
            );
            assert_eq!(plan.labels.len(), n, "n={n} 文本每行一条");

            // 窗口贴图就是版式选的那张
            let win = plan
                .sprites
                .iter()
                .find(|s| s.layer == ChoiceLayer::Window)
                .expect("必须有窗口底图");
            assert_eq!(win.resource, l.window().resource());
            assert_eq!((win.x, win.y), l.window().pos());
            assert_eq!((win.width, win.height), l.window().size());
            assert_eq!(win.row, None, "窗口不属于任何一行");

            // 非光标行：位置 = 版式给的坐标，每行恰好一条
            for row in l.rows().iter().filter(|r| r.index != 0) {
                let bars: Vec<&ChoiceSprite> = plan
                    .sprites
                    .iter()
                    .filter(|s| s.layer == ChoiceLayer::Background && s.row == Some(row.index))
                    .collect();
                assert_eq!(bars.len(), 1, "n={n} 行{} 必须恰好一条背景条", row.index);
                assert_eq!((bars[0].x, bars[0].y), row.background_pos());
                assert_eq!(bars[0].resource, SEL_BAR1_RESOURCE);
                assert_eq!(
                    (bars[0].width, bars[0].height),
                    SEL_BAR1_SIZE,
                    "背景条尺寸取 .t32 头实测值"
                );
            }
            // 光标行：一条背景条都不该有（`sub_402130` B 支隐藏）
            assert_eq!(
                plan.sprites
                    .iter()
                    .filter(|s| s.layer == ChoiceLayer::Background && s.row == Some(0))
                    .count(),
                0,
                "n={n} 光标行 0 的背景条必须被隐藏"
            );
        }
    }

    /// 高亮条只有 1 条，且跟着光标行移动（`sub_402130` A/B 两支的净效果）。
    #[test]
    fn highlight_follows_the_cursor_row() {
        let options = opts(4);
        let l = ChoiceLayout::new(4);
        for cursor in 0..4 {
            let plan = l.draw_plan(&options, Some(cursor));
            let hl = plan.highlight().expect("有光标就该有高亮条");
            assert_eq!(hl.resource, SEL_BAR2_RESOURCE);
            assert_eq!((hl.width, hl.height), SEL_BAR2_SIZE);
            assert_eq!(hl.row, Some(cursor), "高亮条必须落在光标行");
            // ⚠ 2026-12-11：原先钉的是 `(X_HIGHLIGHT, row_y)`，等于把「红条摆在
            // 行锚点上」这个**错位 3px 的坏摆法**写进了测试。修正后红条的 y 是
            // `锚点 + Y_HIGHLIGHT_OFFSET(-3)` —— 只有这样才能让 20px 字在 25px
            // 条里居中（见 `choice_text_is_centered_within_the_red_sel_bar2`）。
            assert_eq!(
                (hl.x, hl.y),
                (X_HIGHLIGHT, l.row_y(cursor) + Y_HIGHLIGHT_OFFSET),
                "高亮条位置 = (136, 该行锚点 - 3)"
            );
            assert_eq!((hl.x, hl.y), l.row(cursor).unwrap().highlight_pos());
        }

        // 没光标 → 不画高亮条（原版 this[14] == -1 的初态）
        let none = l.draw_plan(&options, None);
        assert_eq!(none.count_layer(ChoiceLayer::Highlight), 0);
        assert_eq!(none.count_layer(ChoiceLayer::Background), 4, "背景条照画");
        assert_eq!(none.labels.len(), 4, "文字照画");
        // 越界光标按「无选中」处理，不 panic
        assert_eq!(
            l.draw_plan(&options, Some(99))
                .count_layer(ChoiceLayer::Highlight),
            0
        );
    }

    /// 计划的贴图顺序必须按 priority 升序（后者盖前者），且文本永远最后。
    #[test]
    fn draw_plan_is_ordered_by_priority() {
        let l = ChoiceLayout::new(3);
        let plan = l.draw_plan(&opts(3), Some(1));
        let layers: Vec<ChoiceLayer> = plan.sprites.iter().map(|s| s.layer).collect();
        let mut sorted = layers.clone();
        sorted.sort();
        assert_eq!(layers, sorted, "贴图必须按 priority 升序排好：{layers:?}");

        // 字面量 priority 钉住枚举顺序（有人调换枚举顺序这条会红）
        assert_eq!(ChoiceLayer::Window.priority(), 0x1110);
        assert_eq!(ChoiceLayer::Background.priority(), 0x1111);
        assert_eq!(ChoiceLayer::Highlight.priority(), 0x1112);
        assert_eq!(ChoiceLayer::Text.priority(), 0xF000);
        assert!(
            ChoiceLayer::Window < ChoiceLayer::Background
                && ChoiceLayer::Background < ChoiceLayer::Highlight
                && ChoiceLayer::Highlight < ChoiceLayer::Text,
            "枚举的 Ord 必须与 priority 同序"
        );
        assert!(
            ChoiceLayer::Highlight.priority() < ChoiceLayer::Text.priority(),
            "文本 0xF000 必须压在两条之上"
        );
    }

    /// 文本位置与颜色：x=160、y=锚点-1，选中行整行黄。
    #[test]
    fn labels_use_text_layer_coordinates_and_yellow_for_selected_row() {
        let options = vec![
            "第一项".to_string(),
            "\\c(6)第二项".to_string(),
            "第三项".to_string(),
        ];
        let l = ChoiceLayout::new(3);
        let plan = l.draw_plan(&options, Some(0));

        for (i, label) in plan.labels.iter().enumerate() {
            assert_eq!(label.row, i);
            assert_eq!(label.x, 160, "文本层 x 恒为 160");
            assert_eq!(label.y, l.row_y(i) - 1, "文本层 y = 锚点 - 1（第 {i} 行）");
        }
        // 选中行（第 0 行）整行黄
        assert!(plan.labels[0].runs.iter().all(|(_, c)| *c == Color::YELLOW));
        // 未选中的第 1 行保留行内自己的 \c(6) 青色
        assert_eq!(plan.labels[1].runs[0].1, Color::from_index(6));
        assert_eq!(plan.labels[1].runs[0].0, "第二项", "转义不进文本");
        // 未选中的第 2 行是默认白
        assert_eq!(plan.labels[2].runs[0].1, Color::WHITE);
    }

    /// 文本条数与版式不一致时按少的画（不越界读）。
    #[test]
    fn draw_plan_tolerates_fewer_options_than_rows() {
        let l = ChoiceLayout::new(5);
        let plan = l.draw_plan(&opts(3), Some(2));
        assert_eq!(
            plan.count_layer(ChoiceLayer::Background),
            2,
            "只画给得出的 3 行，且光标行 2 的那条背景条被隐藏（3-1=2）"
        );
        assert_eq!(plan.labels.len(), 3);
        assert_eq!(plan.count_layer(ChoiceLayer::Highlight), 1);
        assert_eq!(plan.highlight().expect("有光标").row, Some(2));

        // 光标落在版式有、文本没有的那一行（4）：按「无选中」处理
        let plan = l.draw_plan(&opts(3), Some(4));
        assert_eq!(plan.count_layer(ChoiceLayer::Highlight), 0);
        assert_eq!(
            plan.count_layer(ChoiceLayer::Background),
            3,
            "没有有效光标 ⇒ 每行都画背景条"
        );
    }

    // ---------------------------------------------------------------- 缓动

    /// `/8` 缓动：朝目标收敛、不越过、差值 1..=7 时走 1 像素。
    ///
    /// 证据 `0x402750`（`docs/32` §6.3）。符号方向是推断（模块文档「未确认」5）。
    #[test]
    fn ease_step_converges_without_overshoot() {
        // 差值 64 → 一步 8（正好 1/8）
        assert_eq!(ease_step(0, 64), 8);
        assert_eq!(ease_step(0, -64), -8);
        // 差值 7 → 商 0 → 强制 1 像素（否则永远差最后几像素）
        assert_eq!(ease_step(0, 7), 1);
        assert_eq!(ease_step(0, -7), -1);
        // 差值 1 → 走 1，正好到
        assert_eq!(ease_step(0, 1), 1);
        assert_eq!(ease_step(1, 0), 0);
        // 已经在目标上（C 的 /8 也是 0，但绝不能「原地 ±1」抖起来）
        assert_eq!(ease_step(42, 42), 42);

        // 从 139 走到 243（n=5 首末行）：单调、不越界、有限步内到达
        let target = 243;
        let mut y = 139;
        let mut steps = 0;
        while y != target {
            let next = ease_step(y, target);
            assert!(next > y, "朝正方向走：{y} → {next}");
            assert!(next <= target, "不能越过目标：{next} > {target}");
            y = next;
            steps += 1;
            assert!(steps < 200, "应当有限步到达，实际还没到（y={y}）");
        }
        assert_eq!(y, target);

        // 反过来向下走也收敛
        let mut y = 243;
        while y != 139 {
            y = ease_step(y, 139);
        }
        assert_eq!(y, 139);
    }

    // -----------------------------------------------------------------
    // hit_test：鼠标命中（`docs/10` §1/§5，`sub_402070`/`sub_401DB0`）
    // -----------------------------------------------------------------

    /// 每行的**命中矩形**（375×25 红条）都要命中到**那一行自己的下标**。
    ///
    /// 这条是「鼠标移到选项上要出高亮条」的地基：命中错了就会高亮错行。
    ///
    /// ⚠ 命中对象是 `SEL_BAR2`（红条）而不是 `SEL_BAR1`：`sub_402070` 走
    /// `sub_401DB0` → `CGMan::GetRect(this[11], this[18][idx])`，`this[18]` 就是
    /// `SEL_BAR2` 那一族（见 [`ChoiceLayout::hit_test`] 的文档）。
    #[test]
    fn hit_test_maps_each_row_rect_to_its_own_index() {
        for n in 1..=5usize {
            let l = ChoiceLayout::new(n);
            for i in 0..n {
                let row = l.row(i).expect("版式行必须存在");
                let (rx, ry) = row.highlight_pos();
                // 取矩形内两个点：左上角内 1px、右下角内 1px
                for (x, y) in [
                    (rx as f32 + 1.0, ry as f32 + 1.0),
                    (
                        rx as f32 + SEL_BAR2_SIZE.0 as f32 - 1.0,
                        ry as f32 + SEL_BAR2_SIZE.1 as f32 - 1.0,
                    ),
                ] {
                    assert_eq!(
                        l.hit_test(n, x, y),
                        Some(i),
                        "n={n} 第 {i} 行矩形内 ({x},{y}) 应命中第 {i} 行"
                    );
                }
            }
        }
    }

    /// 命中矩形必须**盖住文字**：文字左上角那一点要能点中那一行。
    ///
    /// 这是「看到的那一行 = 点得到的那一行」的直接判据 —— 红条比文字宽（375 vs
    /// 文本层起于 160），如果哪天有人把命中矩形换回 360×20 的 `SEL_BAR1`，
    /// 文字左端 `x=160` 仍在范围内、但 `y` 会从红条上沿的 `锚点-3` 变成 `锚点`，
    /// 这条就会把「贴着上沿那 3px 点不中」抓出来。
    #[test]
    fn hit_test_covers_the_text_top_edge() {
        for n in 1..=MAX_OPTIONS {
            let l = ChoiceLayout::new(n);
            for i in 0..n {
                let row = l.row(i).expect("版式行必须存在");
                let (tx, ty) = row.text_pos();
                assert_eq!(
                    l.hit_test(n, tx as f32, ty as f32),
                    Some(i),
                    "n={n} 第 {i} 行：文字左上角 ({tx},{ty}) 必须可命中"
                );
                // 文字行底那一行（20px 字 ⇒ 最后一行像素是 ty+19）
                assert_eq!(
                    l.hit_test(n, tx as f32, (ty + CHOICE_TEXT_HEIGHT - 1) as f32),
                    Some(i),
                    "n={n} 第 {i} 行：文字底边必须可命中"
                );
            }
        }
    }

    /// 光标行以外的行不会被误命中，行与行之间不重叠。
    ///
    /// 相邻行间距若不是条高的整数倍，中间会留缝 —— 缝里必须**不命中**任何行，
    /// 否则鼠标滑过缝隙时会随机高亮（取到遍历顺序里的第一条）。
    #[test]
    fn hit_test_does_not_cross_rows() {
        let l = ChoiceLayout::new(5);
        // 第 0 行矩形下方 1px：要么是缝（None），要么是第 1 行（Some(1)），
        // 绝不是第 0 行
        let (_, ry0) = l.row(0).unwrap().highlight_pos();
        let below = ry0 as f32 + SEL_BAR2_SIZE.1 as f32;
        let hit = l.hit_test(5, X_HIGHLIGHT as f32, below);
        assert_ne!(hit, Some(0), "第 0 行矩形下方不该再命中第 0 行");
        if let Some(k) = hit {
            assert!(k >= 1, "只可能落到后面的行，实际 {k}");
        }
    }

    /// 版式行数多于真实选项数时，只认前 `count` 行。
    ///
    /// 否则会返回一个 `options` 里不存在的下标，调用方 `confirm_choice(k)` 越界。
    #[test]
    fn hit_test_respects_count_not_layout_count() {
        let l = ChoiceLayout::new(5);
        let row3 = l.row(3).unwrap();
        let (rx, ry) = row3.highlight_pos();
        let x = rx as f32 + 1.0;
        let y = ry as f32 + 1.0;
        // 版式有 5 行，但只有 3 个选项 → 第 3 行不该被命中
        assert_eq!(l.hit_test(3, x, y), None, "count=3 时第 3 行不可命中");
        assert_eq!(l.hit_test(5, x, y), Some(3), "count=5 时第 3 行可命中");
    }

    /// 矩形外（左侧、上方、下方远处）不命中。
    #[test]
    fn hit_test_rejects_outside_points() {
        let l = ChoiceLayout::new(3);
        let (rx, ry) = l.row(0).unwrap().highlight_pos();
        for (x, y) in [
            (rx as f32 - 1.0, ry as f32 + 1.0), // 左外
            (rx as f32 + 1.0, ry as f32 - 1.0), // 上外
            (rx as f32 + 1.0, ry as f32 + SEL_BAR2_SIZE.1 as f32 + 100.0), // 下远
        ] {
            let hit = l.hit_test(3, x, y);
            assert_ne!(hit, Some(0), "({x},{y}) 不该命中第 0 行");
        }
    }
}
