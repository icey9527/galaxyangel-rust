//! 打字机效果（逐字显示）—— `docs/34-打字机.md` 的实现。
//!
//! <div class="warning">
//!
//! **本模块目前只有逻辑，还没有接线。** 接线点在 `modes/adv.rs`，
//! 而本次任务的写权限只覆盖 `adv_text.rs` / `typewriter.rs`。
//! 完整的接线清单见「接线清单」一节，代码里不留半成品。
//!
//! </div>
//!
//! # 原版是什么样（**不是**「每帧一个字」）
//!
//! 原版 `Iks2DGrp!sub_62090EC0`（VA `0x62090EC0`）每帧做四件事：
//!
//! 1. `+0x90 -= dt_ms`，减到负数就夹回 0（`0x62090F0x` 的 `sub` + `js`）；
//! 2. **进度 = `floor(32 × 已过时间 / 总时长)`**（`shl eax, 5` + `idiv`），
//!    向下夹到 `count-1`、向上夹到 `revealed + 2`；
//! 3. 把新跨过的每个字发一次淡入动画（时长 = 总时长 / 8，`v9 = 4*v6/32`）；
//! 4. 完成判定：追到最后一个字 **且** 最后一个字的淡入结束（`v13 & 2`）。
//!
//! 所以 1500 ms 档的名义节奏是 **1500 / 32 = 46.875 ms/字**，不是「每帧一个字」。
//! 掉帧时字会「跳着出」（单帧最多 [`MAX_STEP`] 个）—— 这是原版真实行为，
//! `docs/39-Iks基础层核对.md` §5.5 已确认，如实复刻。
//!
//! # 两个时钟，不是一个
//!
//! 这一点很容易实现错，单独说清楚。原版有**两套互相独立的时间源**：
//!
//! | 时间源 | 原版字段 | 是否被夹住 | 驱动什么 |
//! |---|---|---|---|
//! | 剩余时间 | `+0x90`，`-= dt` 后 `if (<0) = 0` | **夹在 0** | 进度 `v20` |
//! | 字形动画各自的时间 | 每个字形对象内部 | 不夹 | 逐字淡入 `v13 & 2` |
//!
//! 第 4 步的「淡入结束」是从**字形对象自己的时钟**来的（`vtbl_glyph+40(g, a2)`），
//! 它不随 `+0x90` 归零而停。所以 `+0x90` 到 0 之后，最后那个字还要再淡入
//! `总时长/8` 才会置 `state = 2`。
//!
//! 若把两者合成一个被夹住的时间，`elapsed` 到 `total` 就再也涨不动，
//! 最后一个字**永远完不成**（本实现的第一版就是这么写的，测试当场抓到了）。
//! 因此这里显式分成 [`LineTyping::elapsed_ms`]（夹住，算进度）与
//! [`LineTyping::clock_ms`]（不夹，算淡入）。
//!
//! # 与 `docs/34` 的一处偏离：修掉「纯 ASCII 34~44 字行卡死」
//!
//! `docs/34` §5 自己记了这个缺陷：原版进度固定 32 步，而完成判定要求追到
//! 第 `count-1` 个**索引**。`count-1 > 32` 时进度永远差一截，`0x4848` 不发出，
//! 这一行永久停在「打了一半」。
//!
//! 这里把步数改成 `max(32, count-1)`（[`progress_steps`]）：
//! `count <= 33` 时与原版**逐位相同**，更长（只可能是单字节行，上限 44）的行
//! 只是把最后几步摊开，不再卡死。回归测试：
//! [`tests::ascii_34_to_44_chars_always_finish`]。
//!
//! 日文/中文行上限 32 字（`sub_62090940` 的 `v7 > 32 → 32` 分支），走不到这条路径，
//! 所以原版从没暴露出来 —— 这正是它值得单独钉住的原因。
//!
//! # 另一处有意偏离：`revealed == 0` 的二义性
//!
//! 原版 `+0x95` 的 0 既表示「一个字都没显示」也表示「第 0 个字已显示」，
//! 于是逻辑上第一帧就能点亮第 0 个字（`docs/34` §3.3 说这是有意设计，让首字立刻出现）。
//! 这里改成用**可见字数**建模（0 = 还没开始），首帧点亮第 0 个字的效果**完全一致**，
//! 但 `max_step = 2` 对每一帧都是同一个不等式，不必再区分「首帧特殊」。
//!
//! # 两层状态机
//!
//! ```text
//! Typewriter（一页）                LineTyping（一行 = 原版一个文本对象）
//!   Idle                              Pending   还没开始（+0x80 == 0）
//!   Typing  ──逐行串行──▶             Typing    逐字中（+0x80 == 1）
//!   WaitConfirm                       Done      完成（+0x80 == 2）
//! ```
//!
//! 一页里的多行**串行**打：DLL 在每行完成时 `PostMessageA(0x4848)`，
//! exe 的 `sub_423850` 把它交给 `sub_424F40(a3)`，后者的 `a2 != 0` 分支做
//! `++*(this+9816); *(this+308) = 1`（行指针 +1、回「准备本行」）——
//! 于是下一帧从 `case 1` 重新 `ResetText`。所以**每行各有自己的完整时长**，
//! 一页 3 行就是 `3 × 时长`，不是总共 1500 ms。
//!
//! 因此「按一次键跳过」补的是**本页剩下的所有行**（`sub_424F40` 的 `a2 == 0`
//! 分支对 `k = 当前行 ..= 末行` 逐个 `ResetText(..., 0)`），不是只补当前行。
//! 这是原版最容易被实现错的一条，见 [`Typewriter::skip_page`]。
//!
//! # 接线清单（`modes/adv.rs`，本任务无权修改）
//!
//! 现在的 `--adv` 是**一次性**画文字层的：`App::on_ready` 里画一次就再也不更新，
//! 所以打字机要动起来，必须让渲染进到**每帧**回调里。需要改的几处：
//!
//! 1. `App::new(...).on_ready(...)` 之外再挂 `.on_frame(Box::new(move |dt, r| ...))`
//!    （`on_frame` 一旦注册就**独占**本帧画面，见 `rt_gfx::App::on_frame`）。
//! 2. 状态从 `Rc<RefCell<...>>` 持有（参考 `modes/interactive.rs` 的写法），
//!    因为 `on_frame` / `on_input` 是 `'static` 闭包，而 `driver` 不是 `Copy`。
//! 3. 每帧顺序：
//!    ```text
//!    tw.sync_page(&adv_text::page_line_counts(driver.state()));
//!    tw.update(dt);                       // dt 是**秒**，Typewriter 内部换算
//!    if ctrl_held() { tw.skip_page(); }    // 原版 sub_424970 case 2/3：无条件连跳
//!    canvas = adv_text::render_adv_layer_typed(&font, state, &tw, speakers)
//!    ```
//! 4. 输入：
//!    ```text
//!    InputEvent::Confirm（Enter / 左键）→ if tw.phase() == Typing { tw.skip_page() }
//!                                          else { driver.advance(); tw.sync_page(...) }
//!    ```
//!    `Space` 原版只在 `state == 2`（逐字中）时跳过，`state == 3` 时才翻页
//!    （`0x42B010`）；[`InputEvent`](rt_gfx::InputEvent) 目前把空格映射成
//!    `ToggleUi`（`docs/31` §3.1 的结论），**不要**为了打字机去改它。
//! 5. 与逐字打字无关的：自动翻页是 `GameData+0x04`（`dword[1]`）的 1500/2500/300 ms
//!    （默认 `dword[9] = 300` 见 `:28092`），走真实计时器（`CMMTimer`），**不属于本模块**，别混进来。

// 本模块**已经实现完整**，但接线点在 `modes/adv.rs`，而本任务的写权限
// 只覆盖 `adv_text.rs` / `typewriter.rs`。于是除测试外还没有生产调用点，
// `dead_code` 会为每个公开项报一次。
//
// 用「整模块 allow + 写清理由」而不是逐个 `#[allow]`：逐个标会把
// 「哪些是真的还没接」这件事淹没在二十行属性里。接线完成后删掉这一行，
// 剩下的真死代码自然会被 lint 抓到。
#![allow(
    dead_code,
    reason = "打字机逻辑已完成，但与 modes/adv.rs 的接线不在本任务写权限内；接线清单见模块文档，接上后删掉本行"
)]

/// 原版把总时长量化的「进度步数」（`sub_62090EC0` 的 `shl eax, 5`）。
///
/// 名义每字 = `duration_ms / 32`：正常档 46.875 ms、慢档 125 ms。
pub const PROGRESS_STEPS: u32 = 32;

/// 单帧最多推进几个字（`0x62090F4x` 的 `mov cl, [esi+95h]; add ecx, 2; cmp eax, ecx`）。
///
/// **必须保留**：掉帧时原版就是靠它把「字跳着出」限制在 2 个以内。
/// 它会让低帧率下的实际打字时间**变长**（一帧 200 ms 名义该跳 4 个字，实际只跳 2 个），
/// 这是原版行为，不要「修正」成按真实时间追赶。
pub const MAX_STEP: u32 = 2;

/// 逐字速度档（原版设置块 `GameData+0x00`，即 `*(*(adv+4)+776)` 的 `dword[0]`）。
///
/// # 数值是硬证，档位标签是推断
///
/// 时长映射来自 `0x4249F2` 的三分支（`dec eax; jz ...` → 1500 / 4000 / 0）。
/// 而「1 = 正常、2 = 慢、其他 = 快」这层**标签**是推断（`docs/34` §2.1）：
/// 依据是时长排序 + 同一块 `GameData+0x04`（`dword[1]`，自动翻页速度 1500/2500/300，
/// 默认 `dword[9] = 300` 见 `:28092`）的极性相同。
/// 设置界面写 `GameData+0x00`（`dword[0]`）的单选框处理没定位到，所以标签不能当硬证用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TypeSpeed {
    /// 「快」：不逐字，一次性全显（原版时长 0，走 `sub_62090940` 的 `else` 分支）。
    Fast,
    /// 「正常」：1500 ms / 32 步 = 46.875 ms/字。**默认档。**
    #[default]
    Normal,
    /// 「慢」：4000 ms / 32 步 = 125 ms/字。
    Slow,
}

impl TypeSpeed {
    /// 该档的总时长（毫秒）。**0 表示「不逐字」**，不是「每字 0 毫秒」。
    ///
    /// 对应 `GA_chs_window.exe!0x4249F2`：
    /// `v == 1 → 0x5DC (1500)`、`v == 2 → 0xFA0 (4000)`、`其他 → 0`。
    pub fn duration_ms(self) -> u32 {
        match self {
            Self::Fast => 0,
            Self::Normal => 1500,
            Self::Slow => 4000,
        }
    }

    /// 从原版设置块的值反解档位（`dword[0]`：1 / 2 / 其他）。
    ///
    /// 照抄原版的分支顺序，包括「0 和 3 以上都落到快档」这个兜底 ——
    /// 设置块被写坏时原版的行为就是「立刻全显」，不是崩溃。
    pub fn from_setting(value: u32) -> Self {
        match value {
            1 => Self::Normal,
            2 => Self::Slow,
            _ => Self::Fast,
        }
    }

    /// 反解回设置块的取值（[`TypeSpeed::from_setting`] 的逆）。
    pub fn setting_value(self) -> u32 {
        match self {
            Self::Fast => 0,
            Self::Normal => 1,
            Self::Slow => 2,
        }
    }

    /// 三档的中文标签（给命令行 / 调试输出用）。
    pub fn label(self) -> &'static str {
        match self {
            Self::Fast => "快",
            Self::Normal => "正常",
            Self::Slow => "慢",
        }
    }
}

/// 单行（一个原版文本对象）的状态，对应 `+0x80`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePhase {
    /// 未开始（`+0x80 == 0`）。
    Pending,
    /// 逐字中（`+0x80 == 1`）。
    Typing,
    /// 完成（`+0x80 == 2`）。
    Done,
}

/// 一行的逐字推进状态机 —— 对标 `Iks2DGrp!sub_62090EC0`。
///
/// # 字段对照（原版偏移 → 这里）
///
/// | 原版 | 含义 | 这里 |
/// |---|---|---|
/// | `+0x80` | 状态 0/1/2 | [`LineTyping::phase`] |
/// | `+0x8C` | 总动画时长 ms | [`LineTyping::total_ms`] |
/// | `+0x90` | 剩余时间 ms（夹在 0） | 反向记 [`LineTyping::elapsed_ms`]（`elapsed = total - remain`） |
/// | `+0x94` | 本行字数 | [`LineTyping::count`] |
/// | `+0x95` | 已显示的**索引** | [`LineTyping::visible`]（改成**字数**，见模块文档） |
/// | 每个字形对象的动画时钟 | （不夹） | [`LineTyping::clock_ms`] |
#[derive(Debug, Clone)]
pub struct LineTyping {
    /// 本行字数（转义已剔除，由调用方给）。
    count: u32,
    /// 总动画时长（ms），0 = 不逐字。
    total_ms: u32,
    /// 进度用的已过时间（ms），夹在 `0..=total_ms`。对应「`+0x90` 减到 0」。
    elapsed_ms: u32,
    /// 字形淡入用的时钟（ms），**不夹**。对应字形对象自己的动画时钟。
    clock_ms: u32,
    /// 当前可见字数（`0..=count`）。
    visible: u32,
    /// 当前状态。
    phase: LinePhase,
    /// 单字淡入时长（ms）= 总时长 / 8（`v9 = 4 * v6 / 32`）。
    fade_ms: u32,
    /// 每个字**被点亮**的时刻（ms，本行 `clock_ms` 体系）。
    ///
    /// 原版给每个字形单独发一个淡入动画（`vtbl_glyph+20`）并各自记住起始时刻，
    /// 这里用「点亮时刻 + 淡入时长」算出同一件事，不必真的建动画对象。
    revealed_at_ms: Vec<u32>,
}

impl LineTyping {
    /// 按字数与总时长建一行。
    ///
    /// `count == 0`（空行）或 `duration_ms == 0`（快档）→ **直接完成**，
    /// 对标 `sub_62090940` 的「时长 0 → 一步全显」分支。
    pub fn new(count: u32, duration_ms: u32) -> Self {
        let mut line = Self {
            count,
            total_ms: duration_ms,
            elapsed_ms: 0,
            clock_ms: 0,
            visible: 0,
            phase: LinePhase::Pending,
            fade_ms: duration_ms / 8,
            revealed_at_ms: vec![0; count as usize],
        };
        if count == 0 || duration_ms == 0 {
            line.finish();
        }
        line
    }

    /// 本行字数。
    pub fn count(&self) -> u32 {
        self.count
    }

    /// 当前可见字数（`0..=count`）。
    pub fn visible(&self) -> u32 {
        self.visible
    }

    /// 当前状态。
    pub fn phase(&self) -> LinePhase {
        self.phase
    }

    /// 进度用的已过时间（ms，夹在总时长内）。
    pub fn elapsed_ms(&self) -> u32 {
        self.elapsed_ms
    }

    /// 单字淡入时长（ms）= 总时长 / 8（正常档 187、慢档 500）。
    pub fn fade_ms(&self) -> u32 {
        self.fade_ms
    }

    /// 第 `index` 个字当前的淡入进度（`0..=255`）。
    ///
    /// 还没显示出来的字返回 0；已显示且淡入结束的字返回 255。
    /// 原版是在 `vtbl_glyph+20` 的动画里做同一件事。
    pub fn alpha(&self, index: usize) -> u8 {
        if index >= self.visible as usize || index >= self.revealed_at_ms.len() {
            return 0;
        }
        if self.fade_ms == 0 {
            return 255;
        }
        let t = self
            .clock_ms
            .saturating_sub(self.revealed_at_ms[index])
            .min(self.fade_ms);
        ((u64::from(t) * 255) / u64::from(self.fade_ms)) as u8
    }

    /// 本行是否已经完全静止（没有字还在淡入）。
    fn settled(&self) -> bool {
        self.visible == self.count
            && (self.count == 0
                || self.clock_ms >= self.revealed_at_ms[(self.count - 1) as usize] + self.fade_ms)
    }

    /// 一步全显（对标 `sub_62090940` 的 `else` 分支 / `sub_62090E20`）。
    ///
    /// 所有字都算作「在本行开头就已点亮」，并把时钟拨到淡入结束之后 ——
    /// 跳过的行必须立刻**完全不透明**，不能停在一半。
    pub fn finish(&mut self) {
        self.revealed_at_ms.fill(0);
        self.visible = self.count;
        self.elapsed_ms = self.total_ms;
        self.clock_ms = self.clock_ms.max(self.fade_ms);
        self.phase = LinePhase::Done;
    }

    /// 推进 `dt_ms`（毫秒）。返回**本行是否在这一帧刚完成**。
    ///
    /// 逐行对应 `sub_62090EC0`（原文见 `docs/34` §3.2）：
    ///
    /// ```c
    /// if (state == 2 || dt == 0) return 0;              // 已完成 / 本帧没走时间
    /// remain -= dt; if (remain < 0) remain = 0;          // ① 扣时间（夹在 0）
    /// v20 = 32 * (total - remain) / total;               // ② 进度（步）
    /// if (v20 >= count-1) v20 = count-1;                 //    向下封顶
    /// if (v20 >= revealed + 2) v20 = revealed + 2;       //    向上封顶（max_step）
    /// for (i = 起点 .. v20) light(i);                    // ③ 点亮（各带 total/8 淡入）
    /// for (i = 0 .. revealed) vtbl_glyph+40(g, dt);      // ④ 推进字形动画
    /// if (revealed == count-1 && (v13 & 2)) { ... }       // ⑤ 完成
    /// ```
    pub fn update(&mut self, dt_ms: u32) -> bool {
        if self.phase == LinePhase::Done || dt_ms == 0 {
            return false;
        }
        if self.phase == LinePhase::Pending {
            self.phase = LinePhase::Typing;
        }

        // ④ 先推进「字形动画时钟」。它不夹 —— 原版字形对象各有自己的计时，
        //    `+0x90` 归零后它们照常跑完，否则最后一个字永远淡不完。
        self.clock_ms = self.clock_ms.saturating_add(dt_ms);

        // ① 扣时间（等价于 `remain -= dt; if (remain < 0) remain = 0`）
        self.elapsed_ms = self.elapsed_ms.saturating_add(dt_ms).min(self.total_ms);

        // ② 进度 → 目标可见字数
        let steps = progress_steps(self.count);
        let step = (u64::from(steps) * u64::from(self.elapsed_ms)) / u64::from(self.total_ms);
        // 原版 `v20` 是**索引**且向下封顶到 `count-1`；这里换成「字数」，
        // 所以 `+1` 就是「第 0 个字在进度 0 时已点亮」，与原版 `revealed == 0`
        // 时也立刻点亮第 0 个的效果一致。
        let target = (step as u32).min(self.count - 1) + 1;
        let next = target.min(self.visible + MAX_STEP);

        // ③ 记录新点亮的字的时刻（原版对区间里每个字各发一次淡入）
        for i in self.visible..next {
            self.revealed_at_ms[i as usize] = self.clock_ms;
        }
        self.visible = next;

        // ⑤ 完成判定：最后一个字已点亮 且 它的淡入结束
        if self.settled() {
            self.phase = LinePhase::Done;
            return true;
        }
        false
    }
}

/// 一页的逐字状态（原版 `*(this+308)`，取值 2/3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagePhase {
    /// 还没有页面。
    ///
    /// 原版没有这个值 —— 它靠「行指针 > 末行」表示同样的事。
    /// 单独列出来是为了让「还没开始画」与「打完了等确认」可区分。
    #[default]
    Idle,
    /// 正在逐字（原版 `*(this+308) == 2`）。
    Typing,
    /// 整页打完，等玩家确认（原版 `== 3`）。
    ///
    /// 原版只在这个状态下挂自动翻页定时器（`0x424DE8`），
    /// 所以必须与 [`PagePhase::Typing`] 分开 —— 见 `docs/34` §4.1。
    WaitConfirm,
}

/// 一页台词的打字机。
///
/// **行数上限不在这里** —— 由调用方按版式给 `counts`（[`Typewriter::start_page`]）：
/// `@1(` 对白 3 行，`@0(` 旁白 17 行（见 `adv_driver::DialogueLayout`）。
/// `lines.len()` 恒等于 `counts.len()`，本类型不自己截断。
///
/// 契约只有三条：
///
/// * [`Typewriter::sync_page`] 传「当前画面每行的字数」；字数变了就重开一页。
/// * 每帧 [`Typewriter::update`] 一次，传 `on_frame(dt)` 的**秒**。
/// * [`Typewriter::skip_page`] 是「Enter / Space / 按住 Ctrl」的唯一入口。
#[derive(Debug, Clone, Default)]
pub struct Typewriter {
    /// 速度档（可运行时改，下一行生效 —— 原版每行 `ResetText` 时才读一次设置）。
    speed: TypeSpeed,
    /// 本页每一行。
    lines: Vec<LineTyping>,
    /// 正在打的行下标（原版 `*(this+9816)`）。
    current: usize,
    /// 页面状态。
    phase: PagePhase,
    /// 本页每行的字数，[`Typewriter::sync_page`] 用它判断「是不是同一条台词」。
    counts: Vec<usize>,
}

impl Typewriter {
    /// 建一个**还没有页面**的打字机。
    pub fn new(speed: TypeSpeed) -> Self {
        Self {
            speed,
            lines: Vec::new(),
            current: 0,
            phase: PagePhase::Idle,
            counts: Vec::new(),
        }
    }

    /// 当前速度档。
    pub fn speed(&self) -> TypeSpeed {
        self.speed
    }

    /// 改速度档。
    ///
    /// **不影响正在打的那一行**：原版在每行 `ResetText(..., dur)` 时才读设置，
    /// 中途改档要等下一行。这不是偷懒，是复刻
    /// （`sub_424530` / `sub_424970` 各读一次 `dword[0]`，行内不会重读）。
    pub fn set_speed(&mut self, speed: TypeSpeed) {
        self.speed = speed;
    }

    /// 页面状态。
    pub fn phase(&self) -> PagePhase {
        self.phase
    }

    /// 正在打的行下标；整页打完时等于行数。
    pub fn current_line(&self) -> usize {
        self.current
    }

    /// 本页行数。
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// 第 `line` 行当前可见字数。
    ///
    /// * 已打完的行 → 整行字数；
    /// * 正在打的行 → 当前进度；
    /// * 还没轮到的行 / 越界 → 0。
    pub fn visible(&self, line: usize) -> usize {
        let Some(l) = self.lines.get(line) else {
            return 0;
        };
        if line < self.current {
            l.count() as usize
        } else if line == self.current {
            l.visible() as usize
        } else {
            0
        }
    }

    /// 第 `line` 行第 `index` 个字的淡入 alpha（`0..=255`）。
    ///
    /// 已打完的行恒 255；还没轮到的行恒 0。
    pub fn alpha(&self, line: usize, index: usize) -> u8 {
        match self.lines.get(line) {
            Some(l) if line <= self.current => l.alpha(index),
            _ => 0,
        }
    }

    /// 整页是否已经打完（不再有字在动）。
    pub fn is_page_done(&self) -> bool {
        self.phase == PagePhase::WaitConfirm
    }

    /// 开一页新台词。`counts` 是**每行的字数**（转义已剔除）。
    ///
    /// 快档（时长 0）一次全显：原版 `ResetText(..., 0)` 走 `sub_62090940` 的
    /// `else` 分支，直接把 `revealed` 拉满、`state = 2`。
    pub fn start_page(&mut self, counts: &[usize]) {
        let duration = self.speed.duration_ms();
        self.counts = counts.to_vec();
        self.lines = counts
            .iter()
            .map(|&c| LineTyping::new(c as u32, duration))
            .collect();
        self.current = 0;
        // 空页 / 快档：没有「正在打」的阶段，直接进待确认
        self.phase = if self.lines.is_empty() || duration == 0 {
            self.current = self.lines.len();
            PagePhase::WaitConfirm
        } else {
            PagePhase::Typing
        };
    }

    /// 按「当前画面每行的字数」同步页面。字数变了就当作换了台词、重开一页。
    ///
    /// # 已知局限
    ///
    /// 连续两句台词**每行字数完全相同**时这里判不出换页 —— `AdvState` 只给了
    /// 文本，没有稳定的页面 id。需要严格区分时用 [`Typewriter::start_page`]
    /// 显式开页：驱动层的 `Advance::NextLine` 本来就是显式时机，接上就直接用它。
    pub fn sync_page(&mut self, counts: &[usize]) {
        if self.phase == PagePhase::Idle || counts != self.counts.as_slice() {
            self.start_page(counts);
        }
    }

    /// 推进 `dt_sec` 秒（[`rt_gfx::App::on_frame`] 给的就是秒）。
    ///
    /// # 为什么截断而不是四舍五入
    ///
    /// 原版在 `0x4235D5` 处是 `(__int64)(dt * 1000.0)` —— C 强制转换**截断**。
    /// 60 fps 下每帧 16.667 ms 被截成 16 ms，节奏比名义慢约 4%。
    /// `docs/39` §5.5 确认了这一点，照抄。
    pub fn update(&mut self, dt_sec: f32) {
        if self.phase != PagePhase::Typing {
            return;
        }
        let dt_ms = ms_from_seconds(dt_sec);
        if dt_ms == 0 {
            return;
        }
        // 已经打完的行不消耗时间，先跳过去。
        //
        // 这类行只可能是「空行」或「快档残留」：它们的 `LineTyping` 在构造时
        // 就是 `Done`（对标 `sub_62090940` 的 `else` 分支 —— 时长 0 直接
        // `state = 2`），不会再收到 `0x4848`。若不在这里跳过，整页会停在
        // 一个永远不完成的空行上（第一版就是这么错的，测试当场抓到）。
        //
        // 严格说原版会多花一帧（`ResetText` 完成 → 下一帧 `0x4848` 才推进），
        // 但空行没有可看的东西，差一帧既不可见也无从观察，不值得复刻。
        while self
            .lines
            .get(self.current)
            .is_some_and(|l| l.phase() == LinePhase::Done)
        {
            self.current += 1;
        }
        let Some(line) = self.lines.get_mut(self.current) else {
            self.current = self.lines.len();
            self.phase = PagePhase::WaitConfirm;
            return;
        };
        if !line.update(dt_ms) {
            return;
        }
        // 这一行打完 → 原版 `0x4848` → `sub_424F40(a3)` 的 `++*(this+9816)`，
        // 下一帧从 `case 1` 重新 `ResetText`。**剩余 dt 不结转给下一行**。
        self.current += 1;
        if self.current >= self.lines.len() {
            self.current = self.lines.len();
            self.phase = PagePhase::WaitConfirm;
        }
    }

    /// 跳过本页**剩余所有行**（Enter / Space / 按住 Ctrl 的唯一入口）。
    ///
    /// 对标 `sub_424F40` 的 `if (*(this+308) == 2 && a2 == 0)` 分支：
    ///
    /// ```c
    /// for (k = *(this+9816); k <= *(this+9824); ++k)
    ///     CGMan::ResetText(cgman, obj[k], text + 516*k, 0);   // 时长 0 = 立即全显
    /// *(this+9816) = k;      // 行指针推到末尾
    /// *(this+308)  = 3;      // 转到「等确认」
    /// ```
    ///
    /// **不是只补当前行** —— 这是最容易实现错的一条。
    /// 已经打完（`WaitConfirm`）时是空操作：原版那时走的是另一条「翻页」分支。
    pub fn skip_page(&mut self) {
        if self.phase != PagePhase::Typing {
            return;
        }
        for line in &mut self.lines[self.current..] {
            line.finish();
        }
        self.current = self.lines.len();
        self.phase = PagePhase::WaitConfirm;
    }
}

/// 进度步数：原版固定 32，这里至少 `count-1`（见模块文档的偏离说明）。
///
/// `count <= 33` 时返回 [`PROGRESS_STEPS`]，与原版**逐位相同**；
/// 更长的行（只可能是单字节行，上限 44 字）把步数摊到 `count-1`，
/// 于是 `elapsed == total` 时进度正好到顶，完成事件能发出来。
fn progress_steps(count: u32) -> u32 {
    PROGRESS_STEPS.max(count.saturating_sub(1))
}

/// 秒 → 整毫秒，语义对齐原版的 `(__int64)(dt * 1000.0)`（**截断**）。
///
/// 负值 / NaN / 无穷一律当 0：原版这些输入在 `__ftol` 里是未定义行为，
/// 这里选「不推进」而不是「回退」，因为回退会让可见字数倒退（视觉上最难解释）。
fn ms_from_seconds(dt_sec: f32) -> u32 {
    let ms = dt_sec * 1000.0;
    if !ms.is_finite() || ms <= 0.0 {
        return 0;
    }
    // `f32 as u32` 自带饱和（Rust 1.45+），巨大 dt 不会回绕
    ms as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 fps 的一帧（秒）。`1.0/60.0 * 1000.0 = 16.667` → 原版截断成 16 ms。
    const FRAME: f32 = 1.0 / 60.0;

    /// 按 16 ms 一帧推进 `total_ms`（必须是 16 的整数倍）。
    ///
    /// 为什么不用「一帧传 750 ms」：`max_step = 2` 会把它压成 2 个字，
    /// 于是测不到「按时间插值」这件事。逐帧推进才是原版的真实节奏。
    fn run_ms(tw: &mut Typewriter, total_ms: u32) {
        assert_eq!(total_ms % 16, 0, "测试用整数帧，{total_ms} 不是 16 的倍数");
        for _ in 0..(total_ms / 16) {
            tw.update(0.016);
        }
    }

    /// 一直推进到整页打完或超时，返回用掉的帧数。
    fn run_until_done(tw: &mut Typewriter, max_frames: u32) -> u32 {
        let mut frames = 0;
        while tw.phase() == PagePhase::Typing && frames < max_frames {
            tw.update(FRAME);
            frames += 1;
        }
        frames
    }

    // ---------------------------------------------------------------- 三档速度

    #[test]
    fn three_speeds_match_original_setting_block() {
        // 0x4249F2: v==1 → 0x5DC(1500)、v==2 → 0xFA0(4000)、其他 → 0
        assert_eq!(TypeSpeed::Normal.duration_ms(), 1500);
        assert_eq!(TypeSpeed::Slow.duration_ms(), 4000);
        assert_eq!(TypeSpeed::Fast.duration_ms(), 0);
        assert_eq!(TypeSpeed::from_setting(1), TypeSpeed::Normal);
        assert_eq!(TypeSpeed::from_setting(2), TypeSpeed::Slow);
        // 兜底：0 和越界值都落到快档（原版 `xor esi, esi`）
        for v in [0, 3, 7, 99, u32::MAX] {
            assert_eq!(TypeSpeed::from_setting(v), TypeSpeed::Fast, "v={v}");
        }
        // 往返
        for s in [TypeSpeed::Fast, TypeSpeed::Normal, TypeSpeed::Slow] {
            assert_eq!(TypeSpeed::from_setting(s.setting_value()), s);
            assert!(!s.label().is_empty());
        }
        assert_eq!(TypeSpeed::default(), TypeSpeed::Normal, "默认必须是正常档");
    }

    // ------------------------------------------------------- 1500 / 4000 ms 档

    #[test]
    fn normal_speed_starts_at_zero_chars() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        assert_eq!(tw.phase(), PagePhase::Typing);
        assert_eq!(tw.visible(0), 0, "0ms 时一个字都不该显示");
        // dt == 0 的帧原地不动（原版 `if (!a2) return 0`）
        tw.update(0.0);
        assert_eq!(tw.visible(0), 0);
    }

    /// 1500 ms 档：750 ms 约一半、1500 ms 全显。
    ///
    /// 用 32 字行是因为「32 步」本来就是照 32 字设计的：名义 46.875 ms/字。
    /// 750 ms 时进度步 = `32 × 750 / 1500 = 16`，可见字数 17
    /// （含首字白送的一个，见模块文档「`revealed == 0` 二义性」）。
    #[test]
    fn normal_speed_half_at_750ms_full_at_1500ms() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);

        run_ms(&mut tw, 736); // 46 帧 ≈ 750 ms
        let half = tw.visible(0);
        assert!(
            (14..=18).contains(&half),
            "750ms 应当约一半（16/17 附近），实际 {half}"
        );

        run_ms(&mut tw, 768); // 合计 1504 ms > 1500
        assert_eq!(tw.visible(0), 32, "1500ms 时应当全显");
    }

    /// 4000 ms 档同上：2000 ms 约一半、4000 ms 全显。
    #[test]
    fn slow_speed_half_at_2000ms_full_at_4000ms() {
        let mut tw = Typewriter::new(TypeSpeed::Slow);
        tw.start_page(&[32]);

        run_ms(&mut tw, 2000);
        let half = tw.visible(0);
        assert!(
            (15..=19).contains(&half),
            "2000ms 应当约一半（16/17 附近），实际 {half}"
        );

        run_ms(&mut tw, 2000); // 合计 4000 ms
        assert_eq!(tw.visible(0), 32, "4000ms 时应当全显");
    }

    #[test]
    fn fast_speed_reveals_everything_at_once() {
        // 时长 0 → ResetText(..., 0) → 一步全显 + state = 2
        let mut tw = Typewriter::new(TypeSpeed::Fast);
        tw.start_page(&[10, 20]);
        assert_eq!(tw.phase(), PagePhase::WaitConfirm, "快档不该有逐字阶段");
        assert_eq!(tw.visible(0), 10);
        assert_eq!(tw.visible(1), 20);
        assert_eq!(tw.alpha(0, 0), 255, "快档的字必须立刻不透明");
        assert_eq!(tw.alpha(1, 19), 255);
        // 没有正在打的行，update 不该 panic
        tw.update(FRAME);
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
    }

    // ------------------------------------------------------------- max_step

    /// `max_step = 2` 必须对**每一帧**成立（包括第一帧）。
    #[test]
    fn max_step_two_per_frame() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);

        let mut prev = tw.visible(0);
        assert_eq!(prev, 0);
        for frame in 0..120 {
            tw.update(FRAME);
            let now = tw.visible(0);
            assert!(
                now >= prev,
                "可见字数不能倒退（{prev} → {now}，第 {frame} 帧）"
            );
            assert!(
                now - prev <= MAX_STEP as usize,
                "单帧最多 +{MAX_STEP} 个字，实际 {prev} → {now}（第 {frame} 帧）"
            );
            prev = now;
        }
        assert_eq!(prev, 32);
    }

    /// 一次长卡顿（500 ms 的巨大 dt）也只能推进 2 个字 —— 原版的掉帧表现。
    ///
    /// 这是**行为**不是 bug：原版就是这样，低帧率下打字会变慢。
    #[test]
    fn a_huge_frame_still_advances_only_two_chars() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        tw.update(0.5);
        assert_eq!(
            tw.visible(0),
            MAX_STEP as usize,
            "500ms 名义该跳 10 个字，但 max_step 把它压到 2"
        );
    }

    /// `dt` 是**秒**。若实现���它当毫秒，250 字的行会慢 1000 倍，这个测试会红。
    #[test]
    fn dt_is_seconds_not_milliseconds() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        // 1.5 秒的一帧：时长直接走满，但 max_step 只放 2 个字
        tw.update(1.5);
        assert_eq!(tw.visible(0), MAX_STEP as usize);

        // 逐帧 16 ms 推进：若 dt 被当成毫秒，32 字要 2000 帧才能走完
        let mut tw2 = Typewriter::new(TypeSpeed::Normal);
        tw2.start_page(&[32]);
        let mut frames = 0;
        while tw2.visible(0) < 32 && frames < 2_000 {
            tw2.update(0.016);
            frames += 1;
        }
        assert_eq!(tw2.visible(0), 32);
        // 1500ms/16ms ≈ 94 帧；max_step 的floor是 16 帧
        assert!(
            (16..=120).contains(&frames),
            "实际 {frames} 帧，dt 单位可能错了"
        );
    }

    #[test]
    fn degenerate_dt_does_not_panic_or_rewind() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        run_ms(&mut tw, 160);
        let before = tw.visible(0);
        assert!(before > 0);
        for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0, 0.0] {
            tw.update(dt);
        }
        assert_eq!(tw.visible(0), before, "非法 dt 不该改动画进度");
    }

    // ------------------------------------------------------------ 逐行串行

    /// 一页多行是**串行**打的：前一行打完才开始下一行，每行都有完整时长。
    #[test]
    fn lines_are_typed_serially() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[10, 10]);
        assert_eq!(tw.current_line(), 0);
        assert_eq!(tw.visible(1), 0, "第二行在第一行打完前一个字都不显示");
        assert_eq!(tw.alpha(1, 0), 0);

        // 推进到第一行刚好完成的那一帧
        let mut frames = 0;
        while tw.current_line() == 0 && frames < 500 {
            tw.update(FRAME);
            frames += 1;
        }
        assert!(frames < 500, "第一行应当能打完");
        assert_eq!(tw.visible(0), 10, "第一行应当已经全显");
        // 第二行此时还一个 dt 都没收到 —— 剩余时间不结转给下一行
        assert_eq!(tw.visible(1), 0, "第二行必须从 0 开始");

        // 再走一点点，第二行才动起来
        tw.update(FRAME);
        assert!(tw.visible(1) > 0);
    }

    #[test]
    fn page_reaches_wait_confirm_when_all_lines_done() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[3, 3, 3]);
        let frames = run_until_done(&mut tw, 1_000);
        assert!(frames < 1_000, "整页应当打完");
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        assert_eq!(tw.current_line(), 3, "行指针应当推到底");
        for i in 0..3 {
            assert_eq!(tw.visible(i), 3);
        }
        assert_eq!(tw.alpha(2, 2), 255, "最后一行的最后一个字也要完全淡入");
    }

    /// 最后一行的淡入必须能在 `elapsed` 夹到总时长之后结束 ——
    /// 这正是「两个时钟」存在的理由。
    ///
    /// 32 字行：最后一个字在 `elapsed ≈ 31/32 × 1500 = 1453 ms` 才点亮，
    /// 它的淡入还要再 187 ms，合计 1640 ms > 1500 ms。
    /// 若把「进度时间」与「淡入时间」合成一个**夹在总时长**的时钟，
    /// `clock` 到 1500 就再也涨不动，最后那个字永远淡不完 → 行卡死。
    /// 所以这个测试一旦超时，就是两个时钟被合并了。
    #[test]
    fn last_glyph_fade_completes_after_progress_clamps() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        let frames = run_until_done(&mut tw, 500);
        assert!(
            frames < 500,
            "行卡住了：最后一个字的淡入没能在进度时钟夹住后结束"
        );
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        assert_eq!(tw.visible(0), 32);
        assert_eq!(tw.alpha(0, 31), 255, "最后一个字必须完全淡入");
        // 完成时刻必须晚于进度到顶（1500 ms），这正是淡入多出来的那一段
        let done_ms = frames * 16;
        assert!(
            done_ms > TypeSpeed::Normal.duration_ms(),
            "完成应当晚于进度到顶：{done_ms} ms 不 > {} ms",
            TypeSpeed::Normal.duration_ms()
        );
    }

    #[test]
    fn empty_page_is_immediately_confirmed() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[]);
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        tw.update(FRAME); // 不 panic
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
    }

    #[test]
    fn zero_length_line_does_not_stall() {
        // 空行（count == 0）必须立刻完成，否则 `count - 1` 会下溢
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[0, 5]);
        assert_eq!(tw.visible(0), 0);
        let frames = run_until_done(&mut tw, 1_000);
        assert!(frames < 1_000, "空行后面的行也必须能打完");
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        assert_eq!(tw.visible(1), 5);
    }

    // -------------------------------------------------------------- 跳过页面

    /// Enter 跳过 = **本页剩余所有行**全部补齐（不是只补当前行）。
    #[test]
    fn skip_reveals_all_remaining_lines() {
        let mut tw = Typewriter::new(TypeSpeed::Slow);
        tw.start_page(&[32, 20, 10]);
        run_ms(&mut tw, 160);
        assert!(tw.visible(0) > 0, "第一行应当已经打了一点");
        assert_eq!(tw.visible(1), 0);

        tw.skip_page();

        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        assert_eq!(
            (tw.visible(0), tw.visible(1), tw.visible(2)),
            (32, 20, 10),
            "跳过必须补齐本页剩下的**所有**行"
        );
        assert_eq!(tw.current_line(), 3);
        assert_eq!(tw.alpha(2, 9), 255, "跳过的行必须立刻完全不透明");
        assert_eq!(tw.alpha(0, 0), 255);
    }

    #[test]
    fn skip_is_idempotent_and_noop_when_done() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[5]);
        tw.skip_page();
        tw.skip_page();
        assert_eq!(tw.phase(), PagePhase::WaitConfirm);
        assert_eq!(tw.visible(0), 5);

        // 还没开页时跳过：什么也不做
        let mut idle = Typewriter::new(TypeSpeed::Normal);
        idle.skip_page();
        assert_eq!(idle.phase(), PagePhase::Idle);
    }

    #[test]
    fn skip_after_some_lines_done_keeps_them_done() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[2, 30, 30]);
        // 推进到第二行（第一行只有 2 字，很快）
        let mut frames = 0;
        while tw.current_line() < 1 && frames < 500 {
            tw.update(FRAME);
            frames += 1;
        }
        assert!(frames < 500, "第一行（2 字）应当能打完");
        run_ms(&mut tw, 160);
        let partial = tw.visible(1);
        assert!(partial > 0 && partial < 30, "第二行应当打了一部分");

        tw.skip_page();
        assert_eq!(tw.visible(0), 2, "打完的第一行不受影响");
        assert_eq!(tw.visible(1), 30);
        assert_eq!(tw.visible(2), 30);
    }

    // -------------------------------------------- 原版 bug 的回归（ASCII 34~44）

    /// **回归测试**：纯 ASCII 34~44 字的行必须能播完。
    ///
    /// 原版进度固定 32 步，而完成判定要求追到第 `count-1` 个；
    /// `count-1 > 32` 时永远差一截，`0x4848` 不发出，行会**永久卡死**。
    /// 这个测试红了就说明 [`progress_steps`] 被改回了固定 32。
    #[test]
    fn ascii_34_to_44_chars_always_finish() {
        for count in 34..=44usize {
            let mut tw = Typewriter::new(TypeSpeed::Normal);
            tw.start_page(&[count]);
            let frames = run_until_done(&mut tw, 500);
            assert!(
                frames < 500,
                "{count} 字的纯 ASCII 行卡住了（原版 bug 复现）"
            );
            assert_eq!(tw.phase(), PagePhase::WaitConfirm, "{count} 字应当播完");
            assert_eq!(tw.visible(0), count, "{count} 字应当全显");
        }
    }

    /// 把原版公式复算一遍，钉住「它为什么会卡」，并锁死短行节奏不受影响。
    ///
    /// 这不是实现的一部分，是给上面那个回归测试留的**可读证据**。
    #[test]
    fn original_fixed_32_steps_would_stall() {
        let count = 40u32; // `sub_62090BD0` 允许的单字节行上限是 44
        let at_end = PROGRESS_STEPS; // elapsed == total 时的进度步数
        assert!(
            at_end < count - 1,
            "原版进度封顶 {at_end} < count-1 = {}，完成事件永远不触发",
            count - 1
        );
        // 修正后步数至少 count-1，所以能到顶
        assert!(progress_steps(count) >= count - 1);
        // 短行必须与原版完全一致（中日文行上限 32 字，不能改到它们的节奏）
        for c in 0..=33u32 {
            assert_eq!(
                progress_steps(c),
                PROGRESS_STEPS,
                "count={c} 不该改动原版节奏"
            );
        }
        assert_eq!(progress_steps(34), 33);
        assert_eq!(progress_steps(44), 43);
    }

    // ---------------------------------------------------------------- 淡入

    #[test]
    fn glyph_fade_ramps_from_transparent_to_opaque() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[8]);
        tw.update(FRAME); // 16ms：第 0 个字被点亮
        assert_eq!(tw.visible(0), 1);
        assert_eq!(tw.alpha(0, 0), 0, "刚点亮时是透明的（原版从 0 开始淡入）");
        assert_eq!(tw.alpha(0, 1), 0, "还没点亮的字 alpha 必须是 0");

        // 淡入时长 = 1500/8 = 187 ms
        tw.update(0.187);
        assert_eq!(tw.alpha(0, 0), 255, "淡入结束后必须完全不透明");
    }

    #[test]
    fn slow_speed_fade_is_500ms() {
        let mut tw = Typewriter::new(TypeSpeed::Slow);
        tw.start_page(&[8]);
        tw.update(0.016);
        // 淡入一半（250 ms）时约 127
        tw.update(0.250);
        let a = tw.alpha(0, 0);
        assert!((120..=140).contains(&a), "慢档淡入应当约 127，实际 {a}");
        tw.update(0.250);
        assert_eq!(tw.alpha(0, 0), 255);
    }

    // -------------------------------------------------------- 页面同步 / 配置

    #[test]
    fn sync_page_restarts_when_line_lengths_change() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.sync_page(&[10, 10]);
        assert_eq!(tw.phase(), PagePhase::Typing);
        run_ms(&mut tw, 160);
        assert!(tw.visible(0) > 0);

        // 换了台词（长度不同）→ 重开一页
        tw.sync_page(&[5]);
        assert_eq!(tw.visible(0), 0, "新台词必须从头开始打");
        assert_eq!(tw.line_count(), 1);
        assert_eq!(tw.phase(), PagePhase::Typing);

        // 同样的字数 → 不重开
        run_ms(&mut tw, 80);
        let v = tw.visible(0);
        assert!(v > 0);
        tw.sync_page(&[5]);
        assert_eq!(tw.visible(0), v, "同一句台词不该被打回重打");
    }

    #[test]
    fn set_speed_applies_to_next_line_only() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[32]);
        assert_eq!(tw.speed(), TypeSpeed::Normal);
        // 行内改档不改当前行（原版每行 ResetText 时读一次设置）
        tw.set_speed(TypeSpeed::Fast);
        assert_eq!(tw.speed(), TypeSpeed::Fast);
        run_ms(&mut tw, 160);
        assert!(
            tw.visible(0) > 0 && tw.visible(0) < 32,
            "当前行仍按正常档走，实际 {}",
            tw.visible(0)
        );
    }

    /// **回归钉（2026-12-11 事故）**：第 4 行起也必须逐字打，不能构造即 `Done`。
    ///
    /// # 为什么要单独钉「第 4 行以后」
    ///
    /// 玩家报告「旁白前三行有打字机，后面瞬间出现」。排障时有两个候选病因，
    /// 这条测试负责把**打字机这一侧**钉死：
    ///
    /// * 若 [`LineTyping::new`] 让普通行构造即 `Done`（`count == 0` /
    ///   `duration_ms == 0` 之外的条件放宽了），[`Typewriter::update`] 的
    ///   `while` 会把它当空行跳过，`visible` 从 0 直接跳到满；
    /// * 若某处把行时长算成 0（速度档映射坏了），同上。
    ///
    /// 两者都会让「某一行的逐字过程」整段消失。判据：9 行旁白里**每一行**
    /// （含第 4~9 行）打完前都必须出现过 `0 < visible < count` 的中间态，
    /// 且至少 3 个 —— 整行瞬间出现的行这里会是 0。
    ///
    /// 注：本次事故的**真因不在本文件**，而在 `modes/adv` 的文字贴图缓存键
    /// 只记前 3 行（见那里 `TypeProgress` 的注释）。这条测试留着是为了
    /// 下次有人往「构造即完成」那条路走时立刻红，而不是又一轮玩家实测才发现。
    #[test]
    fn every_line_types_character_by_character_including_past_third() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        let counts = [8usize; 9];
        tw.start_page(&counts);

        let n = counts.len();
        let mut intermediate = [0usize; 9];
        let mut prev: Vec<usize> = (0..n).map(|i| tw.visible(i)).collect();
        let mut frames = 0u32;

        while tw.phase() == PagePhase::Typing && frames < 600 {
            tw.update(FRAME);
            frames += 1;
            for i in 0..n {
                let v = tw.visible(i);
                if v > 0 && v < counts[i] && v != prev[i] {
                    intermediate[i] += 1;
                }
                prev[i] = v;
            }
        }

        assert_eq!(tw.phase(), PagePhase::WaitConfirm, "9 行旁白应当播完");
        for i in 0..n {
            assert!(
                intermediate[i] >= 3,
                "第 {} 行只观察到 {} 个逐字中间态 —— 它是整行瞬间出现的，\
                 不是逐字打出来的（构造即 Done 或行时长为 0 都会这样）",
                i + 1,
                intermediate[i]
            );
        }
    }

    #[test]
    fn out_of_range_queries_are_safe() {
        let mut tw = Typewriter::new(TypeSpeed::Normal);
        tw.start_page(&[4]);
        assert_eq!(tw.visible(99), 0);
        assert_eq!(tw.alpha(99, 0), 0);
        assert_eq!(tw.alpha(0, 99), 0);
        let idle = Typewriter::new(TypeSpeed::Normal);
        assert_eq!(idle.visible(0), 0);
        assert_eq!(idle.current_line(), 0);
        assert_eq!(idle.line_count(), 0);
        assert!(!idle.is_page_done());
        // 默认构造与 `new(Normal)` 等价
        assert_eq!(Typewriter::default().speed(), TypeSpeed::Normal);
    }
}
