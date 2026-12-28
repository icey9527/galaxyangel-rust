//! ADV 界面按钮：`Adv.tbl` 的 **28 个 ordinal 下标**（`#0..#27`）→ 三组 × 三态的按钮贴图。
//!
//! # 这个模块解决什么
//!
//! 原版对话界面上有一排小按钮（`Auto` + `↕` + `✕`）。它们的贴图以前完全没有接进
//! 渲染。而 `Adv.tbl` 里恰好有 28 条**没有名字**的 ordinal 记录（`docs/11` §4.1），
//! 值全是 `pabtnNN.t32` / `pabtnNNl.tan`。本模块把它们变成「组 × 图标 × 态」的
//! 可绘制槽位。
//!
//! # 三条铁律（对应任务书的三条硬约束）
//!
//! 1. **文件名不写死在这个文件里。** 这里只有**下标**（`Adv.tbl` 的 `id`），
//!    资源名一律在运行期用 [`fmt_tbl::Iidx::get_by_id`] 从表里读出来。
//! 2. **位置尺寸不自己算。** [`ButtonAsset::header`] 是 T32 头，`pos_x/pos_y/w/h/priority`
//!    全部来自它。本模块里**没有任何一个按钮屏幕坐标常量**。
//! 3. **语义不清楚就不装懂。** 「哪一组什么时候显示」「`f` 到底是悬停还是闪烁」
//!    都**没有**逆向证据，所以它们是**调用方传入的参数**（[`Visible`]、
//!    [`ButtonStates`]），不是本模块的默认结论。默认值 [`Visible::ALL`] 与
//!    [`ButtonStates::all_normal`] 只用于 debug 截图，**不是**原版行为。
//!
//! # 三组 × 三态：实测几何（T32 头，逐字节可核）
//!
//! `pos_x@0x0C / pos_y@0x10 / w@0x14 / h@0x18 / priority@0x08`
//! （`crates/fmt-image` 的 [`fmt_image::Header`] 就是这套偏移）。
//!
//! | 组 | 图标 | 常态 `id` | `f` 态 `id` | `b` 态 `id` | 位置 | priority |
//! |---|---|---|---|---|---|---|
//! | A | `✕` | 3 | 7 | 9 | (597,357) 23×23 | 4384 / f 4386 / b 4384 |
//! | A | `↕` | 2 | 6 | — | (574,360) 23×23 | 4384 / 4386 |
//! | A | `Auto` | 1 | 5 | — | (534,357) **40**×23 | 4384 / 4386 |
//! | B | `✕` | 13 | 17 | 19 | (538,395) 23×23 | 6416 / 6418 |
//! | B | `↕` | 12 | 16 | — | (515,389) 23×23 | 6416 / 6418 |
//! | B | `Auto` | 11 | 15 | — | (475,395) **40**×23 | 6416 / 6418 |
//! | C | `↰` | 20 | 23 | — | (566,412) 23×23 | 6416 / 6418 |
//! | C | `↓` | 22 | 25 | **27** | (566,370) 23×23 | 6416 / 6418 |
//! | C | `↑` | 21 | 24 | **26** | (566,342) 23×23 | 6416 / 6418 |
//!
//! ## ⚠ C 组的 `b` 文件「名字与内容交叉」——照位置走，不能照名字
//!
//! 任务书已指出 `pabtn22b` 在 y=342、`pabtn23b` 在 y=370，与常态 22=370 / 23=342
//! **互换**。我进一步做了**像素内容**比对（外框以内，归一化互相关）：
//!
//! | 文件 | 头部 `pos` | 内容最像谁 |
//! |---|---|---|
//! | `pabtn22b` | (566,342) | `pabtn23`（↑）**r=+0.957**（对 `pabtn22` 是 +0.886） |
//! | `pabtn23b` | (566,370) | `pabtn22`（↓）**r=+0.956**（对 `pabtn23` 是 +0.887） |
//!
//! **位置与内容互相印证**：`pabtn22b` 就是「y=342 那个 ↑」的按下态。
//! 所以 `id=26 → ↑ 槽`、`id=27 → ↓ 槽`。按名字直接连会在按下时把图标
//! **挪到另一个位置**（把 342 的图放到 370）。这正是「T32 头的 pos 是唯一权威」
//! 这条约束的实际价值。
//!
//! ## `b` 态本来就不齐：9 个槽只有 4 个有按下态
//!
//! 实测缺 `pabtn02b`/`pabtn03b`（A 组 `↕`/`Auto`）、`pabtn12b`/`pabtn13b`
//! （B 组 `↕`/`Auto`）、`pabtn21b`（C 组 `↰`）。不是我们没找到：表里 28 条已全部
//! 逐条核过，`id=9/19/26/27` 是仅有的四个 `b`。所以 [`SlotDef::id`] 对缺态的槽
//! 返回 `None`，调用方必须自己决定降级（见 [`SlotDef::id_or_fallback`]）。
//!
//! # `f` 与 `b` 两个态：**性质相反**，都不是「换形状」
//!
//! 6 对（A 组 3 对 + C 组 3 对）逐通道比对，`f` 的情况：
//!
//! ```text
//! alpha 通道逐字节相同：6/6（差异像素 0/529 或 0/920）
//! RGB 平均绝对差：73~82（青蓝描边+深蓝底 → 品红底+金边）
//! ```
//!
//! `b` 的情况（`pabtn01` vs `pabtn01b`）：
//!
//! ```text
//! alpha 覆盖率 0.955 → 0.955，alpha 满值率 0.758 → 0.758，平均 alpha 218.5 → 218.5
//! 内部亮度 sd 43.8 → 30.8，p90 145 → 105      ← 对比度**下降**
//! 而 f 态是 sd 43.8 → 62.8，p90 145 → 210     ← 对比度**上升**
//! ```
//!
//! **两个态的 alpha 都与常态逐位相同**，所以：
//!
//! * `f` / `b` 都**不需要**重新算坐标或裁剪（形状没变）；
//! * `b` **不是**「加了填充」—— 我第一版凭肉眼看图时写错成「实心青蓝」，
//!   量化后 alpha 三个态完全一致，纠正为「降对比度」。
//!
//! 方向相反这一点**支持**（不是证明）`f`=悬停/激活、`b`=按下的 UI 惯例。
//! 但两者**何时出现**都没有证据，见下面的未确认清单。
//! 复现：`python target/uibtn_fill.py`。
//!
//! # `l` 变体：已知存在、格式不同（`.tan`）、**不实现**
//!
//! `pabtn03l.tan` / `pabtn13l.tan`（各 30052 字节，magic `TAN `）是 `Auto` 的第三种
//! 变体；`pacsr.tan` / `patcsr.tan`（各 4524 字节）是光标，不属于按钮组。
//!
//! **为什么不做**：`TAN ` 不是 T32，[`fmt_image::sniff`] 不认识它，
//! `assets::load_texture` 会明确报「不是已知贴图」。解码它要先逆出 TAN 的文件结构，
//! 那是另一个任务的活，且**没有本任务的任何证据**说明 `l` 何时出现。
//!
//! **已观察到的字节结构**（只记录、不做实现；**不能**当规格用，我没逐字段验证）：
//!
//! ```text
//! TAN 头 0x28 字节：
//!   0x00 "TAN "   0x04 u32 版本/标志（两族分别 0x01020500 / 0x01020D02）
//!   0x08 u32 ?=1  0x0C u32 帧数（pabtn03l=8，pacsr=10 —— 与文件里 "T32 " 出现次数相同）
//!   0x10 u32 ?=0  0x14 u32 priority（pabtn03l=4385，夹在常态 4384 与 f 4386 之间；
//!                  pabtn13l=6417，夹在 6416 与 6418 之间 —— 两族都「夹在中间」）
//!   0x18 posX   0x1C posY   0x20 W   0x24 H（与同族 T32 的 pos/size 完全一致）
//!   0x28 起帧数据（pabtn03l 第一个内嵌 "T32 " 在 0xC4=196）
//! ```
//!
//! 文件体里能搜到恰好「帧数」个 `T32 ` magic，所以**很可能**是「串 T32 帧 + 时间轴」，
//! 但帧间时间、播放顺序都没验证。本任务明确要求不实现 `.tan`，所以没有继续追。
//!
//! # 未确认清单（**不要**当成原版行为）
//!
//! | 问题 | 状态 | 现在的做法 |
//! |---|---|---|
//! | A 组是对话界面常驻栏 | **有实证**：位置与原版截图吻合，且三个矩形都完整落在 `TALK_WIN` 内、从左到右是 Auto→↕→✕（[`talk_win_overlap`] 测试逐条断言） | 调用方传 [`Visible`]，起点可用 [`Visible::TALK_BAR`] |
//! | B 组何时显示 | **未确认**。位置 (475..561, 389..418) 也落在 `TALK_WIN` 内，像「第二排」，但无代码证据 | 调用方传 [`Visible`] |
//! | C 组何时显示 | **未确认**。`↰/↓/↑` 是**形状判断**，不是代码证据 | 同上 |
//! | `f` 是悬停还是闪烁 | **未确认**（`task-63` 在查） | 由调用方切换 [`ButtonStates`] |
//! | `b` 的确切触发 | **弱推断**：三组都有 `b`；C 组这批文件头 `status` 是 `0x01000C00`，常态是 `0x01000D00`，像是「按下」 | 由调用方切换 |
//! | 缺 `b` 态的 5 个槽按下时画什么 | **未确认** | [`SlotDef::id_or_fallback`] 退回常态；这是**取舍**，接线时要重议 |
//! | `.tan` 的帧时序 | **未查**（本任务不做） | 不实现 |
//!
//! # 接线（由 lead 在 `modes/adv/mod.rs` 做，本文件不碰）
//!
//! 本文件是独立模块，**尚未被 `mod` 声明**（所以现在不在 `cargo test` 里跑；
//! 模块级 `allow(dead_code)` 就是为此）。接上后要做三件事：
//!
//! 1. `mod ui_buttons;`（挨着 `mod choice;`）
//! 2. 起场景时 `ButtonSet::load(&assets, &adv_tbl)`，把结果留在 `AdvScene`
//! 3. 每帧 `ButtonPlan::build(&set, &states, visible)`，按顺序 `sprites.push(...)`；
//!    层序**用 `sprite.priority` 与其他 sprite 全局比较**，不要按返回顺序硬拼
//!    （本模块只保证自己内部按 priority 升序）

#![allow(
    dead_code,
    reason = "接线点在 modes/adv/mod.rs（本任务写作用域不含，lead 统一接线），见模块文档「接线」"
)]

use std::collections::BTreeMap;
use std::path::Path;

use crate::adv_text::GameMode;
use crate::assets;
use crate::assets_source::Assets;

// ---------------------------------------------------------------------------
// 常量：只有「表里的下标」，没有一个文件名
// ---------------------------------------------------------------------------

/// `Adv.tbl` 的 `ADV` 段。
const ADV_SECTION: &str = "ADV";

/// 按钮贴图占用的下标个数：`id = 0..=27`（`docs/11` §4.1，实测 40 条记录里前 28 条）。
///
/// 这是**数量**不是文件名 —— 具体每个下标是什么，运行期从表里读。
pub const BUTTON_ID_COUNT: u32 = 28;

/// `Adv.tbl` 自身的位置（`ga_base.tbl` 的 `TEX32.ADV` 指向它，`docs/11` §6.1）。
///
/// 为什么不走 `ga_base.tbl` 那两跳：它最终只换来一个「`gadat000.pak+Adv.tbl`」，
/// 而 [`Assets`] 本来就按文件名在全部容器里找（`AssetKey::Path` 走 hash）。
/// 这与 `place.rs` / `bg.rs` 的决定一致。
const ADV_TABLE: &str = "Adv.tbl";

/// 全部槽位数（3 组 × 3 图标）。数组下标就是 [`SLOTS`] 的下标。
pub const SLOT_COUNT: usize = 9;

// ---------------------------------------------------------------------------
// 组 / 图标 / 态
// ---------------------------------------------------------------------------

/// 三组按钮。**组的语义没有逆到**，这里只按实测的位置聚类命名。
///
/// 为什么用 `A`/`B`/`C` 而不是 `Talk`/`Scroll` 这种「有意义」的名字：那会把
/// 「我知道它什么时候出现」这个**没验证过**的假设写进类型系统。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// 对话界面右侧一排（与原版截图吻合，见模块文档）
    A,
    /// 第二排，位置同样落在 `TALK_WIN` 内
    B,
    /// 竖排 `↰/↓/↑`（x 恒为 566）
    C,
}

impl Group {
    /// 全部组，顺序即 [`SLOTS`] 的分组顺序（也是绘制兜底顺序）。
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::C];

    /// 给日志/测试用的组名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    /// 该组在 [`SLOTS`] 里的起始下标。
    pub const fn slot_base(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 3,
            Self::C => 6,
        }
    }
}

/// 图标（按钮上的图形）。**这是形状判断，不是代码证据**。
///
/// `↰` / `↓` / `↑` 是逐行看 ASCII 亮度图得出的（C 组三个图标的内部图案分别是
/// 「左侧竖笔 + 右上钩」「上宽下窄」「上尖下宽」），与任务书的
/// 「21=↰ / 22=↓ / 23=↑」一致。但我**没有**找到代码里哪个分支用哪个图标，
/// 所以 [`Icon`] 只描述「长得像什么」，不描述「点了会发生什么」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Icon {
    /// `✕`：A/B 组第 1 列
    Close,
    /// `↕`：双向箭头（自动/跳过？**未确认**）
    Toggle,
    /// `Auto` 药丸（40×23，比另两个宽）
    Auto,
    /// `↰`：U 型返回
    Back,
    /// `↓`：向下翻
    Down,
    /// `↑`：向上翻
    Up,
    /// 翻页光标（A 组 `0/4`，B 组 `10/14`，等待翻页时显示）
    PageCursor,
}

impl Icon {
    /// 该图标在它所属组里的列下标（0/1/2），用于绘制兜底顺序。
    pub const fn column(self) -> usize {
        match self {
            Self::Close | Self::Back => 0,
            Self::Toggle | Self::Down => 1,
            Self::Auto | Self::Up => 2,
            Self::PageCursor => 3,
        }
    }
}

/// 按钮的三态。
///
/// `f`/`b` 两个后缀的含义**没有逆向证据**（`docs/11` §4.1 只写了
/// 「`f` = frame/焦点态，`l` = loop，`b` = back/按下态」这类推断）。
/// 本枚举的命名是**描述性的**：`Focus` = 表里 `f` 后缀那套，`Pressed` = `b` 那套。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// 常态（表里无后缀那套）
    Normal,
    /// `f` 态：**alpha 与常态逐位相同，只换配色并提高对比度**
    /// （内部亮度 sd 43.8 → 62.8，p90 145 → 210）
    Focus,
    /// `b` 态：**alpha 与常态逐位相同，降低对比度**
    /// （内部亮度 sd 43.8 → 30.8，p90 145 → 105）。只有 4/9 槽存在
    Pressed,
    /// 禁用态（`.rat`/`.tan` 动画期间 `Close` 切至 `b` 图 `9`/`19`，且不响应悬停/点击）
    Disabled,
}

impl State {
    /// 全部态，顺序即 `SlotDef::ids` 的存储顺序。
    pub const ALL: [Self; 3] = [Self::Normal, Self::Focus, Self::Pressed];

    /// 在该槽的 id 表里的下标。
    pub const fn index(self) -> usize {
        match self {
            Self::Normal => 0,
            Self::Focus => 1,
            Self::Pressed | Self::Disabled => 2,
        }
    }

    /// 给日志用的后缀名（与 `Adv.tbl` 的命名一致）。
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Normal => "",
            Self::Focus => "f",
            Self::Pressed | Self::Disabled => "b",
        }
    }
}

// ---------------------------------------------------------------------------
// 槽位定义：唯一的「下标 ↔ 组/图标/态」事实表
// ---------------------------------------------------------------------------

/// 一个槽位（组 + 图标）的三态 `Adv.tbl` 下标。
///
/// # 为什么这张表只能有一个定义点
///
/// 「`id=26` 是 ↑ 的按下态」这种事实，一旦在读取处、绘制处、测试处各写一遍就会
/// 漂移。所以它只在 [`SLOTS`] 里出现一次，其余地方一律查表。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotDef {
    /// 哪一组
    pub group: Group,
    /// 哪个图标
    pub icon: Icon,
    /// 三态各自的 `Adv.tbl` 下标；`None` = 表里没有这一态
    ids: [Option<u32>; 3],
}

impl SlotDef {
    /// 取某个态的表下标；该态不存在时为 `None`。
    pub const fn id(&self, state: State) -> Option<u32> {
        self.ids[state.index()]
    }

    /// 该槽是否有某个态。
    pub const fn has(&self, state: State) -> bool {
        self.ids[state.index()].is_some()
    }

    /// 取某态的下标，缺态时**退回常态**。
    ///
    /// # 这是取舍，不是原版行为
    ///
    /// 9 个槽里 5 个没有 `b` 态。原版在按下那 5 个按钮时画什么**没有证据**
    /// （可能复用常态、可能复用 `f`、也可能根本不响应）。本方法选「退回常态」，
    /// 理由是它至少不会把图标或位置画错。这个选择**必须在接线时重新决定**，
    /// 所以它是单独的方法，不是 [`SlotDef::id`] 的默认行为。
    pub const fn id_or_fallback(&self, state: State) -> Option<u32> {
        match self.id(state) {
            Some(id) => Some(id),
            None => self.ids[State::Normal.index()],
        }
    }
}

/// 9 个槽位的定义表。**这是本模块唯一的事实表**。
///
/// 每一条都能在模块文档的几何表里逐项对上；`real_headers_match_documented_geometry`
/// 测试拿真实 T32 头把这些下标**再验一遍**（位置/尺寸/priority 三向自洽）。
pub const SLOTS: [SlotDef; SLOT_COUNT] = [
    // ---- A 组（与原版截图吻合的那一排）----
    SlotDef {
        group: Group::A,
        icon: Icon::Close,
        ids: [Some(3), Some(7), Some(9)],
    },
    SlotDef {
        group: Group::A,
        icon: Icon::Toggle,
        ids: [Some(2), Some(6), None],
    },
    SlotDef {
        group: Group::A,
        icon: Icon::Auto,
        ids: [Some(1), Some(5), None],
    },
    // ---- B 组 ----
    SlotDef {
        group: Group::B,
        icon: Icon::Close,
        ids: [Some(13), Some(17), Some(19)],
    },
    SlotDef {
        group: Group::B,
        icon: Icon::Toggle,
        ids: [Some(12), Some(16), None],
    },
    SlotDef {
        group: Group::B,
        icon: Icon::Auto,
        ids: [Some(11), Some(15), None],
    },
    // ---- C 组 ----
    // ⚠ ↰ 槽没有 b 态：id=26/27 是两个翻页键的按下态（见模块文档的交叉表格）
    SlotDef {
        group: Group::C,
        icon: Icon::Back,
        ids: [Some(20), Some(23), None],
    },
    SlotDef {
        group: Group::C,
        icon: Icon::Down,
        ids: [Some(22), Some(25), Some(27)],
    },
    SlotDef {
        group: Group::C,
        icon: Icon::Up,
        ids: [Some(21), Some(24), Some(26)],
    },
];

/// A/B 组 slot 0 翻页光标定义（`0/4` 与 `10/14`，仅在等待翻页时显示）。
pub const PAGE_CURSOR_SLOTS: [SlotDef; 2] = [
    SlotDef {
        group: Group::A,
        icon: Icon::PageCursor,
        ids: [Some(0), Some(4), None],
    },
    SlotDef {
        group: Group::B,
        icon: Icon::PageCursor,
        ids: [Some(10), Some(14), None],
    },
];

/// `Auto` 槽的 `l` 动画层（`.tan`）在 `Adv.tbl` 里的下标：A 组 `8`、B 组 `18`。
///
/// # 依据（机器码 + 表，不是猜的）
///
/// * `docs/93` §4.3：建 A/B 两栏时 `slot 1`（`Auto`）的第 4 张图取 `+0x50`
///   （`l` 槽）——A 组 `Adv.tbl[8]`、B 组 `Adv.tbl[18]`。建栏循环
///   （`0x00425877` / `0x004258BF` 两轮、`base + 8`）还把这几个下标直接验过：
///   「`0..3`/`4..7`/`8`/`9` 与 `10..13`/`14..17`/`18`/`19`」。
/// * `docs/57` §2 的表里是实测名字：`Adv.tbl[8] = pabtn03l.tan`、
///   `Adv.tbl[18] = pabtn13l.tan`（`python tools/iidx_dump.py dump Adv.tbl` 可复核）。
///
/// `C` 组没有 `Auto` 槽、也没有 `l` 图 —— 返回 `None`，不编一个下标出来。
///
/// ⚠ **这里只有下标**：具体文件名由 [`ButtonSet::resource_of`] 从表里取。
pub const fn auto_loop_layer_id(group: Group) -> Option<u32> {
    match group {
        Group::A => Some(8),
        Group::B => Some(18),
        Group::C => None,
    }
}

/// 按 (组, 图标) 找槽位定义。
///
/// 返回**值**而不是引用：`SLOTS` 是 `const`，每次使用都会物化一份临时值，
/// 借出去的生命周期活不过调用点。`SlotDef` 本身 `Copy`（全是指标量），
/// 按值返回没有额外代价也不会被误改（字段全部私有，只能通过方法读）。
pub fn slot_def(group: Group, icon: Icon) -> Option<SlotDef> {
    if icon == Icon::PageCursor {
        return PAGE_CURSOR_SLOTS
            .iter()
            .find(|s| s.group == group)
            .copied();
    }
    SLOTS
        .iter()
        .find(|s| s.group == group && s.icon == icon)
        .copied()
}

/// 某组包含哪三个图标（顺序即列顺序）。
///
/// A/B 组是 `✕ ↕ Auto`，C 组是 `↰ ↓ ↑`。这是**实测的位置顺序**：A 组 x=597/574/534
/// 从左到右是 Auto(列2)/↕(列1)/✕(列0)；C 组 y=342/370/412 从上到下是 ↑/↓/↰。
pub const fn group_icons(group: Group) -> [Icon; 3] {
    match group {
        Group::A | Group::B => [Icon::Close, Icon::Toggle, Icon::Auto],
        Group::C => [Icon::Back, Icon::Down, Icon::Up],
    }
}

// ---------------------------------------------------------------------------
// 载入：`Adv.tbl` 下标 → 资源名 → T32 头
// ---------------------------------------------------------------------------

/// 一个载入成功的按钮贴图：资源名 + T32 头。
///
/// 只带**头**不带像素：屏幕位置/尺寸/priority 全在头里，像素由接线层上传
/// （与 `ui_layout::WindowAsset` 的分工一致）。调试预览走 [`load_surface`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonAsset {
    /// `Adv.tbl` 的 ordinal 下标（`0..=27`）
    pub id: u32,
    /// 表里给的文件名（`pabtn03.t32` 这种）。**原样保留，不拼不改大小写**
    pub resource: String,
    /// T32 头：`pos_x / pos_y / width / height / priority` 的唯一权威
    pub header: fmt_image::Header,
}

impl ButtonAsset {
    /// 左上角屏幕坐标（来自 T32 头）。
    pub const fn pos(&self) -> (i32, i32) {
        (self.header.pos_x, self.header.pos_y)
    }

    /// 尺寸（来自 T32 头）。
    pub const fn size(&self) -> (u32, u32) {
        (self.header.width, self.header.height)
    }

    /// 绘制 priority（来自 T32 头）。
    pub const fn priority(&self) -> u32 {
        self.header.priority
    }

    /// 该贴图的屏幕占用 `(x, y, w, h)` —— 与 T32 头同构，正好能喂给
    /// [`talk_win_overlap`] / [`PreviewCanvas::stroke_rect`]。
    pub fn bounds(&self) -> (i32, i32, u32, u32) {
        let (x, y) = self.pos();
        let (w, h) = self.size();
        (x, y, w, h)
    }

    /// 右下角坐标 `(x1, y1)`（半开区间：`x1`/`y1` 本身不在矩形内）。
    pub fn corner(&self) -> (i32, i32) {
        let (x, y, w, h) = self.bounds();
        (x + w as i32, y + h as i32)
    }
}

/// 一个「`Adv.tbl` 里有、但**不走这条路**画」的下标及原因。
///
/// 目前只有 6 条 `.tan`：`ButtonSet` 只收「一张静态图 = 一个 `T32 ` 头」的资源，
/// 而 `.tan` 是多帧动画，由 `page_cursor`（▼）与 `auto_layer`（`Auto` 的 `l` 层）
/// 各自的 TAN 播放器画。仍然列出来是为了**可诊断**：表里有、这里没有的东西
/// 不许静默消失（`docs/01` §4.1 第 4 条：降级路径要有，不能 panic、不能静默）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedId {
    /// `Adv.tbl` 下标
    pub id: u32,
    /// 表里的文件名（`.tan` 那种）
    pub resource: String,
    /// 人话原因
    pub reason: &'static str,
}

/// 一个「表里写了下标、但取不到可用的 T32 头」的下标。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingId {
    /// `Adv.tbl` 下标
    pub id: u32,
    /// 表里的文件名；表里连这条都没有时为空串
    pub resource: String,
    /// 人话原因
    pub reason: String,
}

/// 全部 28 个下标的载入结果。
#[derive(Debug, Clone, Default)]
pub struct ButtonSet {
    /// 成功解析出 T32 头的按钮，按下标排序
    assets: BTreeMap<u32, ButtonAsset>,
    /// 表里有但没接的（`.tan`）
    skipped: Vec<SkippedId>,
    /// 取不到的下标
    missing: Vec<MissingId>,
}

impl ButtonSet {
    /// 从 `Adv.tbl` 的原始字节 + 资源访问层载入 28 个下标。
    ///
    /// # 降级策略
    ///
    /// * 单个下标在容器里找不到 → 记进 [`Self::missing`]，继续；
    /// * 单个下标是 `.tan` → 记进 [`Self::skipped`]，继续（任务要求的不实现项）；
    /// * 表本身解析失败 → 返回 `Err`（整条链路断了，没有继续的意义）。
    ///
    /// 绝不 panic。
    pub fn load(assets: &Assets, table: &fmt_tbl::Iidx<'_>) -> Self {
        let mut set = Self::default();
        for id in 0..BUTTON_ID_COUNT {
            let Some(value) = table.get_by_id(ADV_SECTION, id) else {
                set.missing.push(MissingId {
                    id,
                    resource: String::new(),
                    reason: format!("{ADV_TABLE} 的 {ADV_SECTION} 段没有下标 {id}"),
                });
                continue;
            };
            let name = String::from_utf8_lossy(value).to_string();
            if name.is_empty() {
                set.missing.push(MissingId {
                    id,
                    resource: name,
                    reason: "表里的值是空串".to_string(),
                });
                continue;
            }
            // `.tan` 是另一种容器格式（`TAN `）：它没有 `T32 ` 头，进不了
            // `ButtonSet::assets`（那里面只放「一张静态图 = 一个 T32 头」）。
            // 但它**不是**「没人管」：`▼` 翻页光标由 `page_cursor` 画、
            // `Auto` 的 `l` 亮态层由 `auto_layer` 画，两者都按表里的下标取名字。
            // 这里仍然记进 `skipped`，是为了让「表里有、这条路不画」这件事
            // 可被诊断（`docs/01` §4.1：降级路径要有，不能 panic、不能静默）。
            if !is_t32_name(&name) {
                set.skipped.push(SkippedId {
                    id,
                    resource: name,
                    reason: "TAN 变体（magic `TAN `）：无 T32 头，不进静态表；\
                             由 page_cursor / auto_layer 的 TAN 播放器按表下标绘制",
                });
                continue;
            }
            match read_header(assets, &name) {
                Ok(header) => {
                    set.assets.insert(
                        id,
                        ButtonAsset {
                            id,
                            resource: name,
                            header,
                        },
                    );
                }
                Err(e) => set.missing.push(MissingId {
                    id,
                    resource: name,
                    reason: format!("{e}"),
                }),
            }
        }
        set
    }

    #[cfg(test)]
    pub fn insert_for_test(&mut self, id: u32, resource: &str, pos_x: i32, pos_y: i32, priority: u32) {
        self.assets.insert(
            id,
            ButtonAsset {
                id,
                resource: resource.to_owned(),
                header: fmt_image::Header {
                    kind: fmt_image::ImageKind::T32,
                    width: 16,
                    height: 16,
                    parts: 1,
                    table_offset: 0x20,
                    bytes_per_pixel: 4,
                    color_bits: None,
                    reserved: 0,
                    status: 0,
                    priority,
                    pos_x,
                    pos_y,
                },
            },
        );
    }

    /// 从资源层读 `Adv.tbl` 再 [`Self::load`]。表读不到/解析不了时返回 `Err`。
    pub fn load_default(assets: &Assets) -> Result<Self, String> {
        let bytes = assets.read_path(ADV_TABLE).map_err(|e| e.to_string())?;
        let table = fmt_tbl::Iidx::parse(&bytes).map_err(|e| format!("{ADV_TABLE}: {e}"))?;
        Ok(Self::load(assets, &table))
    }

    /// 某个下标载入结果。
    ///
    /// ⚠ `.tan`（id 0/4/10/14/8/18）**不在这里** —— 它们没有 `T32 ` 头，
    /// 被记进 [`Self::skipped`]。想知道「表里那一项叫什么」请用
    /// [`Self::resource_of`]。
    pub fn get(&self, id: u32) -> Option<&ButtonAsset> {
        self.assets.get(&id)
    }

    /// `Adv.tbl` 里某个下标**原样的资源名**，不管它能不能当 `T32` 载入。
    ///
    /// # 为什么需要它
    ///
    /// 翻页光标 `pacsr.tan` / `patcsr.tan` 是 **TAN 动画**（`docs/57`），
    /// 它进不了 [`Self::assets`]（那里只放有 `T32 ` 头的按钮），
    /// 但「A 组的第 4 个槽是哪个文件」这个事实仍然**只有表说了算**。
    /// 让调用方自己写 `"pacsr.tan"` 就把文件名焊死在代码里了。
    ///
    /// 这里把两处索引合成一个答案：成功载入的取 [`ButtonAsset::resource`]，
    /// 跳过的（`.tan`）取 [`SkippedId::resource`]。
    pub fn resource_of(&self, id: u32) -> Option<&str> {
        if let Some(asset) = self.assets.get(&id) {
            return Some(asset.resource.as_str());
        }
        self.skipped
            .iter()
            .find(|s| s.id == id)
            .map(|s| s.resource.as_str())
    }

    /// 载入成功的按钮数。
    pub fn len(&self) -> usize {
        self.assets.len()
    }

    /// 是否一个都没载入。
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// 被跳过的下标（`.tan`）。
    pub fn skipped(&self) -> &[SkippedId] {
        &self.skipped
    }

    /// 取不到的下标。
    pub fn missing(&self) -> &[MissingId] {
        &self.missing
    }

    /// 全部已载入的按钮，按下标升序。
    pub fn iter(&self) -> impl Iterator<Item = &ButtonAsset> + '_ {
        self.assets.values()
    }

    /// 某槽某态的按钮；不存在（缺态或没载入）时 `None`。
    pub fn slot(&self, group: Group, icon: Icon, state: State) -> Option<&ButtonAsset> {
        let def = slot_def(group, icon)?;
        self.get(def.id(state)?)
    }

    /// 该槽**所有存在**的态，按 [`State::ALL`] 顺序。
    pub fn slot_states(&self, group: Group, icon: Icon) -> Vec<(State, &ButtonAsset)> {
        if slot_def(group, icon).is_none() {
            return Vec::new();
        }
        State::ALL
            .iter()
            .filter_map(|&s| self.slot(group, icon, s).map(|a| (s, a)))
            .collect()
    }
}

/// 文件名是否 T32 家族（按扩展名判断，**不看内容**）。
///
/// 只看 `.t32` 是因为内容判别由 `fmt-image` 在 [`read_header`] 里做；这里提前
/// 分流是为了把 `.tan` 归类成**已知不实现**，而不是混进 missing 当「坏文件」。
fn is_t32_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".t32")
}

/// 读一个 T32 头。**只读头，不解像素**（`Header::parse` 不分配画布）。
///
/// `Assets::read_path` 的错误类型是 `String`（`assets_source` 的约定），
/// 这里包成 [`assets::LoadError::Chain`] 是为了让上层只需要处理一种错误类型 ——
/// 与 `place.rs` / `bg.rs` 对同一层的处理一致。
fn read_header(assets: &Assets, name: &str) -> Result<fmt_image::Header, assets::LoadError> {
    let bytes = assets
        .read_path(name)
        .map_err(|e| assets::LoadError::Chain(format!("读不到 {name}: {e}")))?;
    fmt_image::Header::parse(&bytes)
        .map_err(|e| assets::LoadError::Chain(format!("{name} 头部解析失败: {e}")))
}

/// 解码一张按钮贴图的像素（**只给调试预览用**，正常渲染由接线层上传）。
///
/// docs/154：走进程级解码 LRU，返回共享 `Arc`（命中不再 read/decode）；错误文案不变。
pub fn load_surface(
    assets: &Assets,
    name: &str,
) -> Result<std::sync::Arc<fmt_image::Surface>, assets::LoadError> {
    crate::tex_cache::with_cache(|cache| load_surface_in(cache, assets, name))
}

/// [`load_surface`] 的缓存注入版（测试用独立缓存数 miss/hit；生产走进程级单例）。
fn load_surface_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    name: &str,
) -> Result<std::sync::Arc<fmt_image::Surface>, assets::LoadError> {
    match crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    ) {
        Ok(image) => Ok(std::sync::Arc::clone(&image.surface)),
        Err(crate::tex_cache::DecodeFailure::Read(e)) => Err(assets::LoadError::Chain(format!(
            "读不到 {name}: {e}"
        ))),
        Err(crate::tex_cache::DecodeFailure::Header(e))
        | Err(crate::tex_cache::DecodeFailure::Pixels(e)) => Err(assets::LoadError::Chain(format!(
            "{name} 解码失败: {e}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// 可见性：哪一组显示 —— **没有逆向结论，所以是调用方参数**
// ---------------------------------------------------------------------------

/// 三组各自是否可见。
///
/// 为什么是「调用方传入」而不是模块里的常量：任务书硬约束第 2 条 ——
/// 不许猜哪组按钮何时显示。本模块只提供结构，不给默认结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visible {
    /// A 组是否可见
    pub a: bool,
    /// B 组是否可见
    pub b: bool,
    /// C 组是否可见
    pub c: bool,
}

impl Visible {
    /// 三组全可见。**只用于 debug 截图/对照**，不是原版行为。
    pub const ALL: Self = Self {
        a: true,
        b: true,
        c: true,
    };

    /// 全不可见。
    pub const NONE: Self = Self {
        a: false,
        b: false,
        c: false,
    };

    /// 只有 A 组可见。
    ///
    /// ⚠ 这是**方便接线用的起点**，不是「原版对话界面只有 A 组」的结论：
    /// A 组有与原版截图吻合的实证（[`talk_win_overlap`]）；B/C 组可见条件见
    /// [`Self::for_adv`] 与 `docs/93-BC组按钮显示条件逆向.md`。
    pub const TALK_BAR: Self = Self {
        a: true,
        b: false,
        c: false,
    };

    /// 按当前游戏模式与 ADV 状态解析 A/B/C 按钮组可见性。
    ///
    /// 依据 `docs/93-BC组按钮显示条件逆向.md` §0, §2.2, §4.2–§4.4（`GA_chs.exe` 机器码实证）：
    /// - `GameMode::ShipWalk`（Class A `0x0040ED80`）、`Battle`、`Cutscene`：从不创建 A/B/C 按钮栏，恒返回 [`Self::NONE`]；
    /// - `GameMode::Story`（Class B `0x00422700`）：
    ///   - `!ui_visible`（`[adv+0xF148] == 0`）：`0x0042B210` 统一隐藏全部按钮，返回 [`Self::NONE`]；
    ///   - `in_backlog`（`[adv+0x130] == 0x10`）：`0x00425BA0` / `0x00426080` 切至 **C 组**（且 `0x0042B210` 跳过 `[adv+0x25CD]` 判空）；
    ///   - `in_choice`（`[adv+0x130] == 6`）：`0x0042B210` 跳过 `[adv+0x25CD]` 判空，显示 A/B 尾槽；
    ///   - `!has_active_text && !in_choice`（`[adv+0x25CD] == 0` 且非选项/Backlog）：`0x0042B210` 隐藏，返回 [`Self::NONE`]；
    ///   - `narration`（`[adv+0x25CC] == 0`，`@0(` `TELOP_WIN`）：`0x00424738` 激活 **B 组**；
    ///   - 其余（`[adv+0x25CC] != 0`，`@1(` `TALK_WIN`）：`0x00424738` 激活 **A 组**。
    pub const fn for_adv(
        mode: GameMode,
        ui_visible: bool,
        in_backlog: bool,
        in_choice: bool,
        has_active_text: bool,
        narration: bool,
    ) -> Self {
        match mode {
            GameMode::Story => {
                if !ui_visible {
                    Self::NONE
                } else if in_backlog {
                    Self {
                        a: false,
                        b: false,
                        c: true,
                    }
                } else if !has_active_text && !in_choice {
                    Self::NONE
                } else if narration {
                    Self {
                        a: false,
                        b: true,
                        c: false,
                    }
                } else {
                    Self {
                        a: true,
                        b: false,
                        c: false,
                    }
                }
            }
            GameMode::ShipWalk | GameMode::Battle | GameMode::Cutscene => Self::NONE,
        }
    }

    /// 某组是否可见。
    pub const fn of(self, group: Group) -> bool {
        match group {
            Group::A => self.a,
            Group::B => self.b,
            Group::C => self.c,
        }
    }

    /// 置某组可见性（builder 风格）。
    pub const fn with(mut self, group: Group, on: bool) -> Self {
        match group {
            Group::A => self.a = on,
            Group::B => self.b = on,
            Group::C => self.c = on,
        }
        self
    }

    /// 可见组的数量。
    pub const fn count(self) -> usize {
        self.a as usize + self.b as usize + self.c as usize
    }
}

// ---------------------------------------------------------------------------
// 状态机
// ---------------------------------------------------------------------------

/// 9 个槽各自当前处于哪个态。
///
/// # 为什么用「定长数组」而不是 `HashMap`
///
/// 槽位编译期固定 9 个。`HashMap` 会引入哈希与堆分配，还会让「遍历顺序不稳定」
/// 变成潜在 bug（同 priority 的绘制顺序必须可复现）。数组索引就是 [`SLOTS`] 下标，
/// 用 `group.slot_base() + icon.column()` 直接算。
///
/// # 状态机规则（**全部来自调用方**，不是原版结论）
///
/// | 动作 | 方法 | 说明 |
/// |---|---|---|
/// | 置某槽状态 | [`Self::set`] | 该态不存在时返回 `false` 且不改，不 panic |
/// | 悬停进入/离开 | [`Self::hover`] / [`Self::unhover`] | 进入 → `Focus`，离开 → `Normal` |
/// | 按下/抬起 | [`Self::press`] / [`Self::release`] | 抬起回 `Normal`（不回 `Focus`，因为「抬起时指针还在不在按钮上」本模块不知道） |
/// | 整组/全部复位 | [`Self::reset_group`] / [`Self::reset_all`] | 关组时调用，避免「下次打开还是按下态」 |
/// | Auto 开关 | [`Self::apply_auto`] | 开 = `flags 8`（常态图 + `l` 动画层），关 = `0` |
/// | `l` 层可不可见 | [`Self::auto_loop_visible`] | `flags & 0x08` 且该槽不在 `Focus`（悬停）态 |
///
/// `hover`/`press` 只描述**状态转移**，不描述语义：`f` 到底是不是悬停、`b` 是不是
/// 按下，都还没证据（见模块文档未确认清单）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonStates {
    states: [State; SLOT_COUNT],
    page_cursor: [State; 2],
    /// `Auto` 槽 `l` 动画层的显示位（原版 `flags[slot 1] & 0x08`）。
    ///
    /// `[0] = A 组`、`[1] = B 组`。**不是**第四个 [`State`]：原版它是 `flags`
    /// 的**一位**，与 `normal`/`f`/`b` 那三个图元槽并列而不是互斥
    /// （`docs/93` §3.1 的 `+0x50` 与 §3.2 的显隐矩阵）。`Auto` 开启时
    /// 程序写 `flags = 8`（`0x004247EC`），这一位就是「非悬停时把 `l` 也画出来」。
    ///
    /// 与 [`State`] 的耦合只有一处，见 [`Self::auto_loop_visible`]：
    /// 悬停（`State::Focus`）时原版走的是 `flags & 0x02` 分支，而 `Auto` 没有
    /// 那一位 ⇒ `l` 隐藏。
    auto_loop: [bool; 2],
}

impl Default for ButtonStates {
    fn default() -> Self {
        Self::all_normal()
    }
}

impl ButtonStates {
    /// 9 个槽全部常态、`l` 层全隐藏。**这是 debug 起点，不是原版初态结论。**
    pub const fn all_normal() -> Self {
        Self {
            states: [State::Normal; SLOT_COUNT],
            page_cursor: [State::Normal; 2],
            auto_loop: [false; 2],
        }
    }

    /// 槽 -> [`SLOTS`] 下标。
    const fn index(group: Group, icon: Icon) -> usize {
        group.slot_base() + icon.column()
    }

    /// 某槽当前状态。
    pub const fn get(&self, group: Group, icon: Icon) -> State {
        if matches!(icon, Icon::PageCursor) {
            return match group {
                Group::A => self.page_cursor[0],
                Group::B => self.page_cursor[1],
                Group::C => State::Normal,
            };
        }
        self.states[Self::index(group, icon)]
    }

    /// 置某槽状态。**该槽没有这个态时返回 `false` 且不改**（不 panic）。
    ///
    /// 返回值存在的理由：接线层可以据此打印「A 组 Auto 没有 b 态」这类信息，
    /// 而不是让一次无效的 `set` 看起来像成功了。
    pub fn set(&mut self, group: Group, icon: Icon, state: State) -> bool {
        match slot_def(group, icon) {
            Some(def) if def.has(state) => {
                if icon == Icon::PageCursor {
                    match group {
                        Group::A => self.page_cursor[0] = state,
                        Group::B => self.page_cursor[1] = state,
                        Group::C => return false,
                    }
                } else {
                    self.states[Self::index(group, icon)] = state;
                }
                true
            }
            _ => false,
        }
    }

    /// 指针进入该槽 → `Focus`（若该槽没有 `f` 态则不动）。
    pub fn hover(&mut self, group: Group, icon: Icon) -> bool {
        self.set(group, icon, State::Focus)
    }

    /// 指针离开该槽 → `Normal`。
    pub fn unhover(&mut self, group: Group, icon: Icon) -> bool {
        self.set(group, icon, State::Normal)
    }

    /// 该槽被按下 → `Pressed`（若该槽没有 `b` 态则不动）。
    pub fn press(&mut self, group: Group, icon: Icon) -> bool {
        self.set(group, icon, State::Pressed)
    }

    /// 该槽抬起 → `Normal`。
    pub fn release(&mut self, group: Group, icon: Icon) -> bool {
        self.set(group, icon, State::Normal)
    }

    /// 整组回到常态（关组/换场景时调用）。
    ///
    /// `l` 动画层一起清掉：`flags[i]` 归零时原版 `ShowSlot` 对 `+0x50` 恒取 0
    /// （`docs/93` §3.2 矩阵的「非悬停 ⇒ `(flags & 0x08) ? 显示 : 0`」）。
    /// 调用方若仍需「Auto 开」的样子，随后调 [`Self::apply_auto`] 恢复即可 ——
    /// [`super::AdvScene::button_states`] 每帧都会这么做，所以不会留在错的状态。
    pub fn reset_group(&mut self, group: Group) {
        for icon in group_icons(group) {
            self.states[Self::index(group, icon)] = State::Normal;
        }
        match group {
            Group::A => {
                self.page_cursor[0] = State::Normal;
                self.auto_loop[0] = false;
            }
            Group::B => {
                self.page_cursor[1] = State::Normal;
                self.auto_loop[1] = false;
            }
            Group::C => {}
        }
    }

    /// 全部回到常态。
    pub fn reset_all(&mut self) {
        for group in Group::ALL {
            self.reset_group(group);
        }
    }

    /// 根据自动播页开关同步 A/B 组 `Auto` 按钮视觉态（原版写 `flags[1] = on ? 8 : 0`）。
    ///
    /// # 原版做什么（机器码）
    ///
    /// * `0x004247EC`（进对白/旁白块）与 `0x004265BE`（开关切换）：
    ///   `flags[1] = (on) ? 8 : 0`；
    /// * `0x00402341`（`ShowSlot` `0x00402130` 的**非悬停**分支）：
    ///   `flags & 0x08` ⇒ 显示 `l` 动画层（`+0x50`）；
    /// * 悬停分支只认 `flags & 0x02`（`0x00402277`），而 `Auto` 拿的是 `8`
    ///   ⇒ **悬停时 `l` 隐藏、改显 `f`**；移开鼠标又恢复播放 `.tan`
    ///   （`docs/93` §3.2 末尾「关键动画细节」、`docs/95` §3）。
    ///
    /// 所以「Auto 开」= **常态图 + `l` 动画层**，`f` 只在悬停时出现。
    ///
    /// # 修的是什么（玩家可见）
    ///
    /// 旧实现把「开」直接写成 [`State::Focus`] ⇒ 未悬停时画的是 `f` 图
    /// （发亮/变色的那一张），而原版此刻画的是 `normal` + 循环播放的 `l`
    /// （`pabtn03l.tan` / `pabtn13l.tan`）。玩家报告「自动播放的按钮，显示状态
    /// 不对啊……他不是变成红色的」就是这一条。
    ///
    /// # 为什么显式写回 [`State::Normal`]
    ///
    /// `flags` 里既没有 `0x02` 也没有任何 `f` 位：开 Auto **不改变**常态图，
    /// 只是把 `l` 挂上去。所以这里既设 `l` 位、又把状态拨回 `Normal` ——
    /// 哪怕别的路径（旧版本遗留、将来的键盘导航）把 Auto 写成过 `Focus`，
    /// 这一步也负责纠正。
    pub fn apply_auto(&mut self, on: bool) {
        // `flags[1] = on ? 8 : 0`（`0x004247EC`）。8 只带「非悬停显示 l」这一位。
        self.auto_loop = [on, on];
        self.set(Group::A, Icon::Auto, State::Normal);
        self.set(Group::B, Icon::Auto, State::Normal);
    }

    /// `Auto` 槽的 `l` 动画层这一帧可不可见（`ShowSlot` 的 `+0x50` 分支）。
    ///
    /// # 依据（`docs/93` §3.2 的显隐矩阵 + §4.3 的 `flags` 写法）
    ///
    /// ```text
    /// 正常且非悬停： l = (flags & 0x08) ? 显示 : 0      ← 0x00402341
    /// 正常且悬停：   l = (flags & 0x02) ? 显示 : 0      ← 0x00402277
    /// Auto 开启时 flags = 8（不含 0x02）                ← 0x004247EC
    /// ```
    ///
    /// ⇒ `l` 只在「`l` 位为真 **且** 该槽不在悬停态」时可见。
    ///
    /// 「悬停态」用 `State::Focus` 表达（[`Self::hover`] 写的那个态）——
    /// 也就是说**判据不是调用方传进来的鼠标坐标**，而是这一帧真正会画的那张图。
    /// 这样 `l` 与 `f` 天然互斥：不会出现「悬停时两层一起画」的重影，
    /// 也不会出现「鼠标移开后忘了恢复 `l`」。
    pub const fn auto_loop_visible(&self, group: Group) -> bool {
        let flag = match group {
            Group::A => self.auto_loop[0],
            Group::B => self.auto_loop[1],
            Group::C => false,
        };
        if !flag {
            return false;
        }
        // 悬停（`f` 态）时原版走 `flags & 0x02` 分支，Auto 没有那一位 ⇒ 隐藏。
        !matches!(self.get(group, Icon::Auto), State::Focus)
    }

    /// 根据 `.rat`/`.tan` 动画忙碌态同步 A/B 组 `Close` 按钮禁用态（`0x004247BD`：`sub_42A360(0x10)` 为真时 `flags[3] = 4`，切 `b` 图且禁点）。
    pub fn apply_rat_busy(&mut self, busy: bool) {
        for group in [Group::A, Group::B] {
            if busy {
                self.set(group, Icon::Close, State::Disabled);
            } else if self.get(group, Icon::Close) == State::Disabled {
                self.set(group, Icon::Close, State::Normal);
            }
        }
    }

    /// 按 Backlog 的「还能不能向上/向下翻」同步 C 组 `↑`/`↓` 的禁用态。
    ///
    /// # 依据（机器码，不是习惯）
    ///
    /// `docs/93` §4.4 第 3 步：进入 Backlog 时（`sub_425BA0` `0x00425C9A..0x00425D38`）
    ///
    /// * `flags[2]`（`↓`，游标已停在最新一端）置 **`4`**；
    /// * `flags[1]`（`↑`）按「历史是否超过 1 页」置 **`0x40`** 或 **`4`**。
    ///
    /// 而 `ShowSlot`（`0x00402130`）对 `flags & 4` 的槽位**隐藏 `normal` / `f`、
    /// 显示 `b`**（`docs/93` §3.2 的显隐矩阵）⇒ 玩家看到的是**变灰的箭头**
    /// （`pabtn22b` / pabtn23b，对比度更低，见模块文档的像素统计）。
    ///
    /// # 修的是什么（玩家可见）
    ///
    /// 之前这两个槽**永远**是 `Normal`：一进 Backlog 两颗箭头都是亮的、可点的，
    /// 但按下去不动（游标已在端上），看起来就是「按钮显示不对」。
    ///
    /// # 参数
    ///
    /// 传的是 `Backlog::can_prev` / `Backlog::can_next`（`modes/adv/backlog.rs`）的
    /// **只读**结果 —— 不要在这里试探着调 `prev()`/`next()`，那会每帧移动游标。
    pub fn apply_backlog_edges(&mut self, can_prev: bool, can_next: bool) {
        self.set(
            Group::C,
            Icon::Up,
            if can_prev {
                State::Normal
            } else {
                State::Disabled
            },
        );
        self.set(
            Group::C,
            Icon::Down,
            if can_next {
                State::Normal
            } else {
                State::Disabled
            },
        );
    }

    /// 根据鼠标位置计算各槽悬停态（`ShowSlot` `0x00402130`）。
    ///
    /// 依据 `docs/93-BC组按钮显示条件逆向.md` §3.2：`0x00402130` 在未禁用槽位命中悬停
    /// （`idx == +0x38`）时切至 `focus f (+0x48)` 贴图，其余槽位保持 `Normal`。
    pub fn with_hover(
        set: &ButtonSet,
        visible: Visible,
        mouse_pos: Option<(f32, f32)>,
    ) -> Self {
        Self::with_hover_from(set, visible, mouse_pos, Self::all_normal())
    }

    /// 以 `base` 为底叠加鼠标悬停态（保留 `Auto` ON 与 `Disabled` 等持久态）。
    pub fn with_hover_from(
        set: &ButtonSet,
        visible: Visible,
        mouse_pos: Option<(f32, f32)>,
        base: Self,
    ) -> Self {
        Self::with_hover_adv(set, visible, false, mouse_pos, base)
    }

    /// 以 `base` 为底叠加鼠标悬停态，并按 `show_page_cursor` 决定是否参与 `PageCursor` 命中。
    pub fn with_hover_adv(
        set: &ButtonSet,
        visible: Visible,
        show_page_cursor: bool,
        mouse_pos: Option<(f32, f32)>,
        base: Self,
    ) -> Self {
        let mut states = base;
        if let Some((x, y)) = mouse_pos {
            let plan = ButtonPlan::build_adv(set, &states, visible, show_page_cursor);
            if let Some(hit) = hit_test(&plan, x, y) {
                states.hover(hit.group, hit.icon);
            }
        }
        states
    }
}

// ---------------------------------------------------------------------------
// 绘制计划
// ---------------------------------------------------------------------------

/// 一个要画的按钮贴图（不含 GPU 句柄 —— 那是接线层的事）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonSprite<'a> {
    /// 哪一组
    pub group: Group,
    /// 哪个图标
    pub icon: Icon,
    /// **实际画的是哪个态**（缺态降级后会变成 `Normal`）
    pub state: State,
    /// `Adv.tbl` 下标（调试与日志用）
    pub id: u32,
    /// 贴图文件名，**借自 [`ButtonAsset`]**（不是常量、不是拼出来的）
    pub resource: &'a str,
    /// 左上角 x（T32 头 `pos_x`）
    pub x: i32,
    /// 左上角 y（T32 头 `pos_y`）
    pub y: i32,
    /// 宽（T32 头 `width`）
    pub width: u32,
    /// 高（T32 头 `height`）
    pub height: u32,
    /// 层序（T32 头 `priority`）；**越大越靠上**
    pub priority: u32,
    /// 加法混合（T32 头 `status & 0x02`，绘制时传 `SpriteDraw::with_additive`）。
    pub additive: bool,
}

/// 一帧要画的全部按钮，**已按 priority 升序排好**（后者盖前者）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonPlan<'a> {
    /// 按 `(priority, group, icon)` 排好序
    pub sprites: Vec<ButtonSprite<'a>>,
}

/// 一次点击命中的按钮（**纯数据**，不带生命周期，便于跨函数传递与单测）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// 哪一组
    pub group: Group,
    /// 哪个图标
    pub icon: Icon,
    /// `Adv.tbl` 下标（日志用）
    pub id: u32,
    /// 命中的屏幕矩形 `(x, y, w, h)`（日志用）
    pub rect: (i32, i32, u32, u32),
}

/// 点击 `(x, y)` 落在哪个按钮上；没命中返回 `None`。
///
/// # 为什么单独抽成自由函数而不是 `ButtonPlan` 的方法
///
/// `ButtonPlan<'a>` 借着 `ButtonSet`（内部有 `&'a str` 贴图名），
/// 而 `AdvScene::handle()` 里同时还要可变借 `self`（改 `auto_mode` 等）。
/// 返回一个**不带生命周期**的 [`Hit`]，借用就在函数内结束，
/// 调用方拿着纯数据去做动作，不会与 `&mut self` 打架。
///
/// 命中区就是每张图 T32 头里的 `(pos_x, pos_y, width, height)` ——
/// 与 `push_buttons`/`cursor_hot_rects` 用的是**同一份**数据，
/// 不另写一套坐标常量（换高清 mod 时自动跟上）。
///
/// # 重叠时谁赢
///
/// `plan.sprites` 已按 `priority` **升序**排好（后者盖前者），
/// 这里直接委托给 [`rt_rat_scene::hit_test_rects`]（`CGMan::PtCanClick` 逆绘制序原语），
/// 先问最上面那个；输赢顺序与画出来的视觉层序完全一致。
pub fn hit_test(plan: &ButtonPlan<'_>, x: f32, y: f32) -> Option<Hit> {
    // 悬停时同一槽有 normal+f 两张叠画 sprite（docs/290）：命中只认最上层
    // 那张，否则 hit.id 会报成 normal 的下标。sprites 已按 priority 升序，
    // 同槽靠后者胜出。
    let mut seen: Vec<(Group, Icon)> = Vec::new();
    let mut deduped: Vec<&ButtonSprite<'_>> = Vec::new();
    for s in plan.sprites.iter().rev() {
        if seen.contains(&(s.group, s.icon)) {
            continue;
        }
        seen.push((s.group, s.icon));
        deduped.push(s);
    }
    deduped.reverse();
    let targets: Vec<rt_rat_scene::ClickTarget<Hit>> = deduped
        .into_iter()
        .filter(|s| s.state != State::Disabled)
        .map(|s| {
            rt_rat_scene::ClickTarget::clickable(
                rt_rat_scene::Rect::new(s.x, s.y, s.width, s.height),
                Hit {
                    group: s.group,
                    icon: s.icon,
                    id: s.id,
                    rect: (s.x, s.y, s.width, s.height),
                },
            )
        })
        .collect();
    rt_rat_scene::hit_test_rects(&targets, x, y).copied()
}

impl<'a> ButtonPlan<'a> {
    /// 出一帧的画法。
    ///
    /// # 缺态时怎么办
    ///
    /// 用 [`SlotDef::id_or_fallback`]（缺态退回常态）。sprite 里的 `state` 报的是
    /// **实际画的那个态**，所以调用方拿 `states.get(..)` 与 `sprite.state` 一比
    /// 就能看出哪几个槽发生了降级。
    ///
    /// # 层序来自哪里
    ///
    /// 排序键是 `(priority, group, icon)`，其中 `priority` **直接读 T32 头**。
    /// `f` 态头里 priority 比常态高 2（4384→4386、6416→6418），所以同一槽切到
    /// `f` 态时会自动压到上面 —— 这正是「T32 头是唯一权威」的意思，本模块
    /// **没有**任何 `+2` 之类的补偿常量。
    ///
    /// 同 priority 内用 `(group, icon)` 兜底，保证结果稳定可复现
    /// （`Group`/`Icon` 都按声明顺序派生 `Ord`）。
    pub fn build(set: &'a ButtonSet, states: &ButtonStates, visible: Visible) -> Self {
        Self::build_adv(set, states, visible, false)
    }

    /// 出一帧的画法，并按 `show_page_cursor` 决定是否绘制 A/B 组 slot 0 翻页光标。
    pub fn build_adv(
        set: &'a ButtonSet,
        states: &ButtonStates,
        visible: Visible,
        show_page_cursor: bool,
    ) -> Self {
        let mut sprites = Vec::with_capacity(SLOT_COUNT + 2);
        for group in Group::ALL {
            if !visible.of(group) {
                continue;
            }
            for icon in group_icons(group) {
                // 悬停叠画（docs/290）：原版正常悬停时 normal 与 f 同时 Show
                // （docs/93 §3.2、GA_chs_window.c:875/883），不是用 f 替换
                // normal。priority 排序保证 normal 在下、f 在上；命中去重
                // 在 hit_test 里做。缺 f 降级成 normal 时不重复推。
                if states.get(group, icon) == State::Focus {
                    if let (Some(normal), Some(focus)) = (
                        Self::build_slot_state(set, group, icon, State::Normal),
                        Self::build_slot_state(set, group, icon, State::Focus),
                    ) {
                        if normal.id != focus.id {
                            sprites.push(normal);
                        }
                        sprites.push(focus);
                        continue;
                    }
                }
                if let Some(sprite) = Self::build_slot(set, states, group, icon) {
                    sprites.push(sprite);
                }
            }
            if show_page_cursor && matches!(group, Group::A | Group::B) {
                if let Some(sprite) = Self::build_slot(set, states, group, Icon::PageCursor) {
                    sprites.push(sprite);
                }
            }
        }
        sprites.sort_by_key(|s| (s.priority, s.group, s.icon));
        Self { sprites }
    }

    fn build_slot(
        set: &'a ButtonSet,
        states: &ButtonStates,
        group: Group,
        icon: Icon,
    ) -> Option<ButtonSprite<'a>> {
        Self::build_slot_state(set, group, icon, states.get(group, icon))
    }

    fn build_slot_state(
        set: &'a ButtonSet,
        group: Group,
        icon: Icon,
        wanted: State,
    ) -> Option<ButtonSprite<'a>> {
        let def = slot_def(group, icon)?;
        let id = def.id_or_fallback(wanted)?;
        let asset = set.get(id)?;
        let (x, y) = asset.pos();
        let (width, height) = asset.size();
        Some(ButtonSprite {
            group,
            icon,
            // 报「实际画的是哪个态」，不是「想要哪个态」
            state: if def.id(wanted) == Some(id) {
                wanted
            } else {
                State::Normal
            },
            id,
            resource: asset.resource.as_str(),
            x,
            y,
            width,
            height,
            priority: asset.priority(),
            additive: asset.header.is_additive(),
        })
    }

    /// 数量。
    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    /// 是否空。
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    /// 某组画了几个。
    pub fn count_group(&self, group: Group) -> usize {
        self.sprites.iter().filter(|s| s.group == group).count()
    }

    /// 某组某图的 sprite（悬停叠画时取最上层那张，即 f）。
    pub fn find(&self, group: Group, icon: Icon) -> Option<&ButtonSprite<'a>> {
        self.sprites
            .iter()
            .rev()
            .find(|s| s.group == group && s.icon == icon)
    }

    /// 某组某图某态的 sprite（如悬停叠画里的 normal 底层）。
    pub fn find_state(
        &self,
        group: Group,
        icon: Icon,
        state: State,
    ) -> Option<&ButtonSprite<'a>> {
        self.sprites
            .iter()
            .find(|s| s.group == group && s.icon == icon && s.state == state)
    }
}

// ---------------------------------------------------------------------------
// 与原版截图的位置核对（纯算术，可测）
// ---------------------------------------------------------------------------

/// 一个按钮矩形与 `TALK_WIN` 的关系，用来把任务书那句对照事实变成可断言的算术。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TalkWinOverlap {
    /// 按钮矩形是否完整落在 `TALK_WIN` 内
    pub inside: bool,
    /// 按钮矩形与 `TALK_WIN` 的重叠面积（像素）
    pub overlap: i64,
    /// 按钮中心到 `TALK_WIN` 垂直中心的距离（像素）
    pub dy_center: i32,
}

/// 算一个按钮矩形与 `TALK_WIN` 的关系。
///
/// `talk` 传 `(x, y, w, h)`，**调用方从 `ui_layout` 读**，本模块不重复定义那张表
/// （`ui_layout::EXPECTED_RECTS` 是唯一的事实来源）。
pub fn talk_win_overlap(
    button: (i32, i32, u32, u32),
    talk: (i32, i32, u32, u32),
) -> TalkWinOverlap {
    let (tx, ty, tw, th) = talk;
    let (bx, by, bw, bh) = button;
    let (tx1, ty1) = (tx + tw as i32, ty + th as i32);
    let (bx1, by1) = (bx + bw as i32, by + bh as i32);

    let ix = (bx1.min(tx1) - bx.max(tx)).max(0);
    let iy = (by1.min(ty1) - by.max(ty)).max(0);

    TalkWinOverlap {
        inside: bx >= tx && by >= ty && bx1 <= tx1 && by1 <= ty1,
        overlap: i64::from(ix) * i64::from(iy),
        dy_center: (by + bh as i32 / 2) - (ty + th as i32 / 2),
    }
}

// ---------------------------------------------------------------------------
// 调试预览（**只给人眼看**，不是渲染路径）
// ---------------------------------------------------------------------------

/// 一张 RGBA8 画布（预览用；不做字形，字形走 `fmt_font`）。
#[derive(Debug, Clone)]
pub struct PreviewCanvas {
    /// 宽
    pub width: u32,
    /// 高
    pub height: u32,
    /// `width * height * 4` 的 RGBA8
    pub pixels: Vec<u8>,
}

impl PreviewCanvas {
    /// 新建一张给定底色（不透明）的画布。
    pub fn filled(width: u32, height: u32, rgb: [u8; 3]) -> Self {
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..width as usize * height as usize {
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// 以 `(dx, dy)` 为左上角把一张 RGBA8 贴图 source-over 上去。
    ///
    /// 混合用**直通 alpha**（`src*a + dst*(1-a)`），与 `rt-gfx` 的 sprite 管线
    /// （`SrcAlpha/OneMinusSrcAlpha`）一致。**不做**预乘补偿：UI 的 T32 是直通的，
    /// 只有字体层需要 `unpremultiply`（见 `modes/adv/mod.rs` 的长注释）。
    pub fn blit(&mut self, surface: &fmt_image::Surface, dx: i32, dy: i32) {
        for row in 0..surface.height as i32 {
            let y = dy + row;
            if y < 0 || y >= self.height as i32 {
                continue;
            }
            for col in 0..surface.width as i32 {
                let x = dx + col;
                if x < 0 || x >= self.width as i32 {
                    continue;
                }
                let si = (row as usize * surface.width as usize + col as usize) * 4;
                let a = surface.pixels[si + 3] as u32;
                if a == 0 {
                    continue;
                }
                let di = (y as usize * self.width as usize + x as usize) * 4;
                let inv = 255 - a;
                for c in 0..3 {
                    let s = surface.pixels[si + c] as u32 * a;
                    let d = self.pixels[di + c] as u32 * inv;
                    self.pixels[di + c] = ((s + d) / 255).min(255) as u8;
                }
                // 画布始终不透明：预览是用来「看位置」的，透出来只会更难读
                self.pixels[di + 3] = 255;
            }
        }
    }

    /// 画一个 1px 矩形框（调试标注用）。
    pub fn stroke_rect(&mut self, x: i32, y: i32, w: u32, h: u32, rgb: [u8; 3]) {
        if w == 0 || h == 0 {
            return;
        }
        let (x1, y1) = (x + w as i32 - 1, y + h as i32 - 1);
        for px in x..=x1 {
            self.set(px, y, rgb);
            self.set(px, y1, rgb);
        }
        for py in y..=y1 {
            self.set(x, py, rgb);
            self.set(x1, py, rgb);
        }
    }

    /// 写一个像素（越界忽略）。
    pub fn set(&mut self, x: i32, y: i32, rgb: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels[at] = rgb[0];
        self.pixels[at + 1] = rgb[1];
        self.pixels[at + 2] = rgb[2];
        self.pixels[at + 3] = 255;
    }

    /// 存成 PNG（走 `fmt-font` 的最小编码器，落 `target/` 的调试产物）。
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        fmt_font::png::write_rgba(path, &self.pixels, self.width, self.height)
    }

    /// 取一个像素；越界 `None`。
    pub fn get(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        self.pixels
            .get(at..at + 4)
            .map(|s| [s[0], s[1], s[2], s[3]])
    }

    /// 最近邻放大 `factor` 倍，返回新画布。
    ///
    /// 只给「截图给人眼看」用：23×23 的按钮在 640×480 里只有指甲盖大，
    /// 存成原尺寸图根本看不出 `f`/`b` 差别。放大是**纯整数倍最近邻**，
    /// 不引入任何插值（插值会伪造出原版没有的边）。
    pub fn scaled(&self, factor: u32) -> Self {
        let factor = factor.max(1);
        let (width, height) = (self.width * factor, self.height * factor);
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            let sy = y / factor;
            for x in 0..width {
                let sx = x / factor;
                let at = (sy as usize * self.width as usize + sx as usize) * 4;
                pixels.extend_from_slice(&self.pixels[at..at + 4]);
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

/// 预览选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewOptions {
    /// 画布宽（默认 640，与原版逻辑分辨率一致）
    pub width: u32,
    /// 画布高（默认 480）
    pub height: u32,
    /// 底色
    pub background: [u8; 3],
    /// 是否给每个按钮描 1px 品红边框（看位置用）
    pub outline: bool,
}

impl Default for PreviewOptions {
    fn default() -> Self {
        Self {
            width: 640,
            height: 480,
            background: [18, 18, 24],
            outline: true,
        }
    }
}

/// **原位**预览：按 T32 头的 `pos` 画（位置就是原版的），层序按 priority。
///
/// `base` 是可选底图（通常 `TALK_WIN`），先画它再画按钮，一眼能看出
/// 「三个按钮是不是压在正文框右上角」。
pub fn preview_in_place(
    assets: &Assets,
    set: &ButtonSet,
    states: &ButtonStates,
    visible: Visible,
    base: Option<&fmt_image::Surface>,
    base_pos: (i32, i32),
    opts: &PreviewOptions,
) -> PreviewCanvas {
    let mut canvas = PreviewCanvas::filled(opts.width, opts.height, opts.background);
    if let Some(surface) = base {
        canvas.blit(surface, base_pos.0, base_pos.1);
    }
    let plan = ButtonPlan::build(set, states, visible);
    for sprite in &plan.sprites {
        if let Ok(surface) = load_surface(assets, sprite.resource) {
            canvas.blit(&surface, sprite.x, sprite.y);
        }
        if opts.outline {
            canvas.stroke_rect(
                sprite.x,
                sprite.y,
                sprite.width,
                sprite.height,
                [255, 0, 255],
            );
        }
    }
    canvas
}

/// **对照表**预览：每行一个态，每列一个槽，把九态并排摆出来。
///
/// # 为什么需要第二张图
///
/// 三组在原位互相重叠（A 组 y≈357、B 组 y≈395、C 组竖排 x=566），一屏里同时打开
/// 九态会糊在一起，看不清三态差别。这张图把**每个槽的三个态**摆成网格
/// （行 = 态，列 = 槽），坐标只是网格位置 —— 贴图本身仍是真实 T32 像素。
///
/// 返回值里 `cells` 是「每个格子画的是哪个 (组, 图标, 态, 下标)」，方便测试核对。
pub fn preview_grid(
    assets: &Assets,
    set: &ButtonSet,
    visible: Visible,
    opts: &PreviewOptions,
) -> (PreviewCanvas, Vec<GridCell>) {
    const GAP: u32 = 10;
    /// 组之间的额外间隔（视觉分组用）
    const GROUP_GAP: u32 = 18;
    /// 单格宽：`Auto` 是 40 宽，留 44 装得下
    const CELL: u32 = 44;

    let mut canvas = PreviewCanvas::filled(opts.width, opts.height, opts.background);
    let mut cells = Vec::new();

    for (row, state) in State::ALL.iter().enumerate() {
        // `col_x` 是这一行里当前格子的横坐标；每换一组再加一个 GROUP_GAP，
        // 这样就不需要往列清单里塞「间隔占位」——占位元素会破坏
        // 「格子数 = 槽数 × 态数」这条断言（第一版就是这么错的）。
        let mut col_x = GAP as i32;
        for group in Group::ALL {
            if !visible.of(group) {
                continue;
            }
            if col_x > GAP as i32 {
                col_x += GROUP_GAP as i32;
            }
            for icon in group_icons(group) {
                let Some(def) = slot_def(group, icon) else {
                    continue;
                };
                let x = col_x;
                let y = GAP as i32 + row as i32 * (CELL + GAP) as i32;
                col_x += (CELL + GAP) as i32;

                if x + CELL as i32 > canvas.width as i32 || y + CELL as i32 > canvas.height as i32 {
                    continue;
                }
                // 该态**存在**时才画；缺态（5 个槽没有 b）留空 ——
                // 空着比画一个降级态更诚实地反映「表里没有这一态」。
                let Some(id) = def.id(*state) else {
                    continue;
                };
                let Some(asset) = set.get(id) else {
                    continue;
                };
                if let Ok(surface) = load_surface(assets, &asset.resource) {
                    // 每个格子左对齐、垂直居中（Auto 宽 40、其余宽 23，高都是 23）
                    let dy = (CELL as i32 - surface.height as i32) / 2;
                    canvas.blit(&surface, x, y + dy);
                }
                if opts.outline {
                    canvas.stroke_rect(x, y, CELL, CELL, [70, 70, 90]);
                }
                cells.push(GridCell {
                    group,
                    icon,
                    state: *state,
                    id,
                    x,
                    y,
                });
            }
        }
    }

    (canvas, cells)
}

/// [`preview_grid`] 里一个格子的元数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCell {
    /// 组
    pub group: Group,
    /// 图标
    pub icon: Icon,
    /// 态
    pub state: State,
    /// `Adv.tbl` 下标
    pub id: u32,
    /// 格子左上角 x
    pub x: i32,
    /// 格子左上角 y
    pub y: i32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_layout;

    /// 真实数据目录存在才跑（与其他 crate 的约定一致）。
    fn dat_ok() -> bool {
        let dir = fmt_hub::data_dir();
        dir.join("gadat000.pak").is_file() || dir.join("gadat032.pak").is_file()
    }

    /// 真实按钮集；资源不在时 `None`，测试静默跳过。
    fn real() -> Option<(Assets, ButtonSet)> {
        if !dat_ok() {
            return None;
        }
        let assets = Assets::open_default().ok()?;
        let set = ButtonSet::load_default(&assets).ok()?;
        Some((assets, set))
    }

    // ------------------------------------------------------- 事实表自洽

    /// 9 个槽位的 `(组, 图标)` 互不重复，且覆盖 `Group::ALL × group_icons()`。
    ///
    /// 这条钉住「槽位表没有漏项/重项」—— 漏一个槽的症状是「有个按钮永远不显示」，
    /// 重一个则是「两个槽抢同一个下标」，两种都不会报错。
    #[test]
    fn slot_table_covers_all_nine_slots_exactly_once() {
        assert_eq!(SLOTS.len(), SLOT_COUNT);
        let mut seen = Vec::new();
        for def in &SLOTS {
            assert!(
                !seen.contains(&(def.group, def.icon)),
                "槽位 ({:?}, {:?}) 重复",
                def.group,
                def.icon
            );
            seen.push((def.group, def.icon));
        }
        for group in Group::ALL {
            for icon in group_icons(group) {
                assert!(
                    seen.contains(&(group, icon)),
                    "缺少槽位 ({:?}, {:?})",
                    group,
                    icon
                );
            }
        }
        assert_eq!(seen.len(), SLOT_COUNT);
    }

    /// 每个槽的常态必须有；`b` 态只允许出现在实测的 4 个下标上。
    ///
    /// 这条是**证据的断言**：`b` 文件只有 `id=9/19/26/27` 四个（表里 28 条已逐条核过）。
    /// 如果有人「顺手补一个 b 态」，这条会红，因为补的那个下标在表里不存在。
    #[test]
    fn only_four_slots_have_pressed_state() {
        let mut pressed = Vec::new();
        for def in &SLOTS {
            assert!(
                def.has(State::Normal),
                "({:?},{:?}) 没有常态",
                def.group,
                def.icon
            );
            assert!(
                def.has(State::Focus),
                "({:?},{:?}) 没有 f 态",
                def.group,
                def.icon
            );
            if let Some(id) = def.id(State::Pressed) {
                pressed.push(id);
            }
        }
        pressed.sort_unstable();
        assert_eq!(pressed, vec![9, 19, 26, 27], "有 b 态的只有这四个下标");
    }

    /// C 组两个翻页键的 `b` 态**索引互换**（内容与位置双向印证，见模块文档）。
    ///
    /// 如果谁「按名字对号入座」把 `id=26` 连回 `↓`、`id=27` 连回 `↑`，
    /// 这条测试会红。这是本模块里最容易犯又最难发现的一个错。
    #[test]
    fn c_group_pressed_states_are_crossed_by_position_not_name() {
        let up = slot_def(Group::C, Icon::Up).expect("↑ 槽");
        let down = slot_def(Group::C, Icon::Down).expect("↓ 槽");
        assert_eq!(
            up.id(State::Pressed),
            Some(26),
            "↑ 的按下态是 id=26（pabtn22b）"
        );
        assert_eq!(
            down.id(State::Pressed),
            Some(27),
            "↓ 的按下态是 id=27（pabtn23b）"
        );
        // ↰ 没有按下态
        let back = slot_def(Group::C, Icon::Back).expect("↰ 槽");
        assert_eq!(back.id(State::Pressed), None);
    }

    /// 全部 28 个下标在 `SLOTS` 里出现的次数：T32 组共 22 个 + `b` 4 个，
    /// 加上 4 个 `.tan`（0/4/8/10/14/18 里的 8/18 是 `l`，0/4/10/14 是光标）不走表。
    ///
    /// 逐下标核对，保证「表里的 28 项每一项都有归属」：
    /// 22 个进 `SLOTS`，6 个是 `.tan`（其中 `id=8/18` 是 `Auto` 的 `l` 变体，
    /// `id=0/4/10/14` 是光标）。
    #[test]
    fn every_documented_id_is_either_a_slot_state_or_a_known_tan() {
        let mut used: Vec<u32> = Vec::new();
        for def in &SLOTS {
            for state in State::ALL {
                if let Some(id) = def.id(state) {
                    used.push(id);
                }
            }
        }
        used.sort_unstable();
        assert_eq!(used.len(), 22, "22 个 T32 下标进槽位表");
        assert_eq!(
            used,
            vec![1, 2, 3, 5, 6, 7, 9, 11, 12, 13, 15, 16, 17, 19, 20, 21, 22, 23, 24, 25, 26, 27],
            "进槽位表的 22 个下标（docs/11 §4.1 的 T32 项）"
        );
        // 剩下 6 个必须是 `.tan`：8/18 是 Auto 的 l 变体，0/4/10/14 是光标
        let tan: Vec<u32> = (0..BUTTON_ID_COUNT).filter(|i| !used.contains(i)).collect();
        assert_eq!(
            tan,
            vec![0, 4, 8, 10, 14, 18],
            "没进槽位表的 6 个下标全是 .tan"
        );
    }

    /// `group_icons` 的顺序就是**屏幕上**从左到右 / 从上到下的顺序。
    ///
    /// 依据（真实 T32 头）：A 组 x=534(Auto)/574(↕)/597(✕)；C 组 y=342(↑)/370(↓)/412(↰)。
    #[test]
    fn icons_are_ordered_left_to_right_as_on_screen() {
        assert_eq!(
            group_icons(Group::A),
            [Icon::Close, Icon::Toggle, Icon::Auto]
        );
        assert_eq!(
            group_icons(Group::B),
            [Icon::Close, Icon::Toggle, Icon::Auto]
        );
        assert_eq!(group_icons(Group::C), [Icon::Back, Icon::Down, Icon::Up]);
        // 列下标必须是 0/1/2 的一个排列
        let mut cols: Vec<usize> = group_icons(Group::C).iter().map(|i| i.column()).collect();
        cols.sort_unstable();
        assert_eq!(cols, vec![0, 1, 2]);
    }

    // ------------------------------------------------------- 状态机

    /// ★ Backlog 到边时 C 组 `↑`/`↓` 必须切到 `b` 图（变灰），而且**不可点**。
    ///
    /// # 依据
    ///
    /// * `docs/93` §4.4 第 3 步：进 Backlog 时 `flags[2]`（`↓`，游标停在最新端）
    ///   置 `4`；`flags[1]`（`↑`）按「历史是否超过 1 页」置 `0x40` 或 `4`；
    /// * `docs/93` §3.2 的 `ShowSlot`（`0x00402130`）显隐矩阵：
    ///   `flags & 4` ⇒ 隐藏 `normal`/`f`、**显示 `b`**，且命中测试跳过该槽。
    ///
    /// # 这条测试守的是什么
    ///
    /// 之前这两个槽恒 `Normal`，玩家看到「两颗箭头一直亮着、按了不动」。
    /// 只测状态机（`apply_backlog_edges` 改没改状态）不够 —— 还得证明
    /// **画出来的 `id` 是 `b` 那一张、位置没挪**，否则「状态对了但画错图」照样看不出来。
    ///
    /// 用真实资源（`Adv.tbl` + `dat`）跑，所以 `id → 贴图名` 的映射不是自己编的。
    #[test]
    fn backlog_edges_paint_b_textures_and_block_hits() {
        let Some((_assets, set)) = real() else { return };
        let visible = Visible::NONE.with(Group::C, true);

        // ① 两端都不可滚：↑ ↓ 都禁用
        let mut states = ButtonStates::all_normal();
        states.apply_backlog_edges(false, false);
        assert_eq!(states.get(Group::C, Icon::Up), State::Disabled);
        assert_eq!(states.get(Group::C, Icon::Down), State::Disabled);

        let plan = ButtonPlan::build_adv(&set, &states, visible, false);
        assert_eq!(plan.count_group(Group::C), 3, "禁用不是隐藏，三个槽都还在画");

        let up = plan.find(Group::C, Icon::Up).expect("↑ 槽必须画");
        assert_eq!(up.id, 26, "↑ 的禁用态 = `Adv.tbl[26]`");
        assert_eq!(up.state, State::Disabled, "sprite 必须报实际画的态");
        assert_eq!((up.x, up.y), (566, 342), "禁用态不换位置");

        let down = plan.find(Group::C, Icon::Down).expect("↓ 槽必须画");
        assert_eq!(down.id, 27, "↓ 的禁用态 = `Adv.tbl[27]`");
        assert_eq!(down.state, State::Disabled);
        assert_eq!((down.x, down.y), (566, 370));

        // 禁用的是 `b` 图，不是常态：资源名必须换掉
        let up_normal = set
            .get(21)
            .expect("↑ 常态 pabtn23 必须载入")
            .resource
            .to_owned();
        let down_normal = set
            .get(22)
            .expect("↓ 常态 pabtn22 必须载入")
            .resource
            .to_owned();
        assert_ne!(up.resource, up_normal, "↑ 禁用态不能还是常态那张图");
        assert_ne!(down.resource, down_normal, "↓ 禁用态不能还是常态那张图");

        // ↰ 没有 `b` 态（表里就 4 个 b：9/19/26/27）⇒ 永远画常态
        let back = plan.find(Group::C, Icon::Back).expect("↰ 槽必须画");
        assert_eq!(back.id, 20);
        assert_eq!(back.state, State::Normal);

        // ② `flags & 4` 的槽不参与命中（原版隐藏 normal/f，`PtCanClick` 打不中）
        assert!(
            hit_test(&plan, 570.0, 345.0).is_none(),
            "禁用的 ↑ 不许被点到（否则箭头灰着却还能翻）"
        );
        assert!(
            hit_test(&plan, 570.0, 373.0).is_none(),
            "禁用的 ↓ 不许被点到"
        );
        assert!(
            hit_test(&plan, 570.0, 418.0).is_some_and(|h| h.icon == Icon::Back),
            "↰ 必须仍然可点"
        );

        // ③ 只禁 ↓（已滚上去、还能继续上翻）：↑ 必须回到常态可点
        let mut s2 = ButtonStates::all_normal();
        s2.apply_backlog_edges(true, false);
        let plan2 = ButtonPlan::build_adv(&set, &s2, visible, false);
        let up2 = plan2.find(Group::C, Icon::Up).expect("↑ 槽");
        assert_eq!(up2.id, 21, "可滚时 ↑ 回到常态 `Adv.tbl[21]`");
        assert_eq!(up2.state, State::Normal);
        assert_eq!((up2.x, up2.y), (566, 342));
        assert_eq!(
            plan2.find(Group::C, Icon::Down).expect("↓ 槽").id,
            27,
            "↓ 仍禁用"
        );
        assert!(
            hit_test(&plan2, 570.0, 345.0).is_some_and(|h| h.icon == Icon::Up),
            "可滚时 ↑ 必须可点"
        );
    }

    /// 状态机：置态、缺态拒绝、悬停/按下/抬起、整组复位。
    #[test]
    fn state_machine_transitions() {
        let mut s = ButtonStates::all_normal();
        assert_eq!(s.get(Group::A, Icon::Close), State::Normal);

        // 有 f 态的槽能进 Focus
        assert!(s.hover(Group::A, Icon::Close));
        assert_eq!(s.get(Group::A, Icon::Close), State::Focus);
        assert!(s.unhover(Group::A, Icon::Close));
        assert_eq!(s.get(Group::A, Icon::Close), State::Normal);

        // 有 b 态的槽能进 Pressed
        assert!(s.press(Group::A, Icon::Close));
        assert_eq!(s.get(Group::A, Icon::Close), State::Pressed);
        assert!(s.release(Group::A, Icon::Close));
        assert_eq!(s.get(Group::A, Icon::Close), State::Normal);

        // 没有 b 态的槽：press 返回 false 且**不改状态**
        assert!(!s.press(Group::A, Icon::Auto), "Auto 没有 b 态");
        assert_eq!(
            s.get(Group::A, Icon::Auto),
            State::Normal,
            "一次无效的 press 不能悄悄改成别的态"
        );
        assert!(!s.press(Group::C, Icon::Back), "↰ 没有 b 态");

        // 有 f 态但没 b 态的槽：进 Focus 后 press 无效，Focus 保留
        assert!(s.hover(Group::A, Icon::Auto));
        assert!(!s.press(Group::A, Icon::Auto));
        assert_eq!(
            s.get(Group::A, Icon::Auto),
            State::Focus,
            "无效 press 不该清掉 Focus"
        );

        // 整组复位
        s.hover(Group::B, Icon::Close);
        s.hover(Group::B, Icon::Toggle);
        s.reset_group(Group::B);
        for icon in group_icons(Group::B) {
            assert_eq!(s.get(Group::B, icon), State::Normal, "B 组复位");
        }

        // 全部复位
        for group in Group::ALL {
            s.hover(group, group_icons(group)[0]);
        }
        s.reset_all();
        for group in Group::ALL {
            for icon in group_icons(group) {
                assert_eq!(s.get(group, icon), State::Normal);
            }
        }
    }

    /// `set` 对「不存在的态」返回 false；对存在的态返回 true。
    #[test]
    fn set_rejects_states_the_slot_does_not_have() {
        let mut s = ButtonStates::all_normal();
        for def in &SLOTS {
            for state in State::ALL {
                let want = def.has(state);
                assert_eq!(
                    s.set(def.group, def.icon, state),
                    want,
                    "({:?},{:?}) 设置 {:?} 的返回值",
                    def.group,
                    def.icon,
                    state
                );
                if want {
                    assert_eq!(s.get(def.group, def.icon), state);
                }
            }
        }
    }

    /// 缺态降级：`id_or_fallback` 缺 `b` 时退回常态，有 `b` 时用 `b`。
    #[test]
    fn fallback_only_kicks_in_for_missing_states() {
        for def in &SLOTS {
            for state in State::ALL {
                let got = def.id_or_fallback(state);
                if def.has(state) {
                    assert_eq!(got, def.id(state), "有该态时必须用它");
                } else {
                    assert_eq!(got, def.id(State::Normal), "缺态时退回常态");
                }
            }
        }
    }

    // ------------------------------------------------------- 绘制计划

    /// 三组全可见时：9 个 sprite，按 priority 升序，坐标/尺寸/资源名全部来自头。
    #[test]
    fn plan_all_normal_has_nine_sprites_ordered_by_priority() {
        let Some((_assets, set)) = real() else { return };
        let plan = ButtonPlan::build(&set, &ButtonStates::all_normal(), Visible::ALL);
        assert_eq!(plan.len(), SLOT_COUNT, "三组全可见应有 9 个 sprite");
        assert_eq!(plan.count_group(Group::A), 3);
        assert_eq!(plan.count_group(Group::B), 3);
        assert_eq!(plan.count_group(Group::C), 3);

        // 按 priority 升序（A 组 4384 在前，B/C 组 6416 在后）
        let prios: Vec<u32> = plan.sprites.iter().map(|s| s.priority).collect();
        let mut sorted = prios.clone();
        sorted.sort_unstable();
        assert_eq!(prios, sorted, "必须按 priority 升序");
        assert!(
            prios[..3].iter().all(|p| *p == 4384),
            "A 组常态 priority 4384"
        );
        assert!(
            prios[3..].iter().all(|p| *p == 6416),
            "B/C 组常态 priority 6416"
        );

        // 每个 sprite 的坐标/尺寸/资源名必须与「按下标从表里读到的那个资源」一致
        for sprite in &plan.sprites {
            let asset = set.get(sprite.id).expect("sprite 的 id 必须载入过");
            assert_eq!(sprite.resource, asset.resource, "资源名借自表");
            assert_eq!((sprite.x, sprite.y), asset.pos(), "坐标取 T32 头");
            assert_eq!((sprite.width, sprite.height), asset.size(), "尺寸取 T32 头");
            assert_eq!(sprite.priority, asset.priority(), "priority 取 T32 头");
            assert_eq!(sprite.state, State::Normal);
        }
    }

    /// 只开 A 组：3 个 sprite，且不含 B/C 组的资源。
    #[test]
    fn plan_respects_visibility() {
        let Some((_assets, set)) = real() else { return };
        let plan = ButtonPlan::build(&set, &ButtonStates::all_normal(), Visible::TALK_BAR);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan.count_group(Group::A), 3);
        assert_eq!(plan.count_group(Group::B), 0);
        assert_eq!(plan.count_group(Group::C), 0);

        let none = ButtonPlan::build(&set, &ButtonStates::all_normal(), Visible::NONE);
        assert!(none.is_empty());

        // 单组切换都不串味
        for (visible, group) in [
            (Visible::NONE.with(Group::A, true), Group::A),
            (Visible::NONE.with(Group::B, true), Group::B),
            (Visible::NONE.with(Group::C, true), Group::C),
        ] {
            let plan = ButtonPlan::build(&set, &ButtonStates::all_normal(), visible);
            assert_eq!(plan.len(), 3, "{:?} 组单独开应有 3 个", group);
            assert_eq!(plan.count_group(group), 3);
            assert_eq!(visible.count(), 1);
        }
    }

    /// 切到 `f` 态：坐标与尺寸**不变**（实测 f 只是换色），priority +2（来自头）。
    ///
    /// priority 的变化是**读头读出来的**，本模块里没有 `+2` 常量；
    /// 这条测试同时钉住「没有补偿常量」这件事（一旦有人手写 +2，这个等式仍成立，
    /// 但 `real_headers...` 那条会通过头发现矛盾）。
    #[test]
    fn focus_state_keeps_geometry_and_uses_header_priority() {
        let Some((_assets, set)) = real() else { return };
        for def in &SLOTS {
            let normal = set.slot(def.group, def.icon, State::Normal);
            let focus = set.slot(def.group, def.icon, State::Focus);
            let (Some(n), Some(f)) = (normal, focus) else {
                continue;
            };
            assert_eq!(
                n.pos(),
                f.pos(),
                "{:?}/{:?} f 态坐标必须与常态相同",
                def.group,
                def.icon
            );
            assert_eq!(
                n.size(),
                f.size(),
                "{:?}/{:?} f 态尺寸必须与常态相同",
                def.group,
                def.icon
            );
            assert_eq!(
                f.priority(),
                n.priority() + 2,
                "f 态 priority 比常态高 2（读头）"
            );

            // 计划里也必须是同一套几何
            let mut states = ButtonStates::all_normal();
            assert!(states.set(def.group, def.icon, State::Focus));
            let plan = ButtonPlan::build(&set, &states, Visible::ALL);
            let sprite = plan.find(def.group, def.icon).expect("该槽必须在计划里");
            assert_eq!(sprite.state, State::Focus);
            assert_eq!((sprite.x, sprite.y), n.pos());
            assert_eq!(sprite.priority, f.priority());
        }
    }

    /// `b` 态：有 `b` 的槽画 `b`（`state` 如实上报），没 `b` 的槽降级成常态。
    #[test]
    fn pressed_state_reports_actual_state_and_falls_back() {
        let Some((_assets, set)) = real() else { return };
        let mut states = ButtonStates::all_normal();
        for def in &SLOTS {
            states.set(def.group, def.icon, State::Pressed);
        }
        let plan = ButtonPlan::build(&set, &states, Visible::ALL);
        assert_eq!(
            plan.len(),
            SLOT_COUNT,
            "缺 b 态的槽也要画（降级，不是消失）"
        );
        for def in &SLOTS {
            let sprite = plan.find(def.group, def.icon).expect("每槽都要有 sprite");
            if def.has(State::Pressed) {
                assert_eq!(
                    sprite.state,
                    State::Pressed,
                    "({:?},{:?}) 应画 b",
                    def.group,
                    def.icon
                );
                assert_eq!(sprite.id, def.id(State::Pressed).unwrap());
            } else {
                assert_eq!(
                    sprite.state,
                    State::Normal,
                    "({:?},{:?}) 没有 b 态，应当降级为常态并如实上报",
                    def.group,
                    def.icon
                );
                assert_eq!(sprite.id, def.id(State::Normal).unwrap());
            }
        }
    }

    /// **`f` 与 `b` 的像素性质相反**：`f` 提高对比度，`b` 降低对比度，
    /// 但**两个态的 alpha 都与常态逐位相同**。
    ///
    /// # 这条测试纠正了一个凭肉眼写错的结论
    ///
    /// 第一版模块文档写「`b` = 青蓝实心填充」。量化后发现：alpha 覆盖率在
    /// 常态/f/b 三个态里**完全相同**（0.955 / 0.758 / 218.5 一字节不差），
    /// 所以根本没有「多填充」这回事 —— 真正变化的是内部亮度分布：
    ///
    /// ```text
    /// 内部亮度（去外框 3px，alpha>128 的像素）
    ///              均值    sd     p90
    /// pabtn01 常态  89.7   43.8   145
    /// pabtn01f      109.8  62.8   210   ← 对比度上升（高亮/悬停）
    /// pabtn01b      72.2   30.8   105   ← 对比度下降（按下）
    /// ```
    ///
    /// 本测试把「alpha 相同」「方向相反」两件事都钉住。它依赖像素解码，
    /// 所以只在真实资源在场时跑（与模块里其它 `real_*` 测试同一个开关）。
    #[test]
    fn pressed_lowers_contrast_while_focus_raises_it_alpha_unchanged() {
        let Some((assets, _set)) = real() else { return };

        /// 一个贴图的 alpha 统计 + 内部亮度统计。
        fn stats(surface: &fmt_image::Surface) -> (f64, f64, f64, f64) {
            let (w, h) = (surface.width as i32, surface.height as i32);
            let (mut opaque, mut full, mut total) = (0u32, 0u32, 0u32);
            let mut lums = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let a =
                        surface.pixels[(y as usize * surface.width as usize + x as usize) * 4 + 3];
                    total += 1;
                    if a > 0 {
                        opaque += 1;
                    }
                    if a == 255 {
                        full += 1;
                    }
                    // 内部区域（去外框 3px）参与亮度统计
                    if x < 3 || y < 3 || x >= w - 3 || y >= h - 3 || a <= 128 {
                        continue;
                    }
                    let i = (y as usize * surface.width as usize + x as usize) * 4;
                    // ⚠ 通道顺序：`fmt_image::Surface` 是 **RGBA8**，而
                    // `target/uibtn_*.py` 直接读容器里的原始 **BGRA8888**。
                    // 第一版这里照抄了 Python 的 `b,g,r = px[0],px[1],px[2]`，
                    // 于是 R/B 权重吃反了，sd 从 43.8 变成 56.8。
                    let (r, g, b) = (
                        surface.pixels[i] as f64,
                        surface.pixels[i + 1] as f64,
                        surface.pixels[i + 2] as f64,
                    );
                    // 与 `target/uibtn_b_contrast.py` 的 `lum()` 同一个权重
                    lums.push(0.114 * b + 0.587 * g + 0.299 * r);
                }
            }
            let n = lums.len() as f64;
            let mean = if n > 0.0 {
                lums.iter().sum::<f64>() / n
            } else {
                0.0
            };
            let sd = if n > 0.0 {
                (lums.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n).sqrt()
            } else {
                0.0
            };
            let mut sorted = lums.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let p90 = if sorted.is_empty() {
                0.0
            } else {
                sorted[sorted.len() * 9 / 10]
            };
            (
                opaque as f64 / total as f64,
                full as f64 / total as f64,
                sd,
                p90,
            )
        }

        let load = |name: &str| {
            load_surface(&assets, name).unwrap_or_else(|e| panic!("{name} 解码失败: {e}"))
        };

        let (cov_n, full_n, sd_n, p90_n) = stats(&load("pabtn01.t32"));
        let (cov_f, full_f, sd_f, p90_f) = stats(&load("pabtn01f.t32"));
        let (cov_b, full_b, sd_b, p90_b) = stats(&load("pabtn01b.t32"));

        // ① alpha 三个态完全相同 —— 这是「b 不是加填充」的硬证据
        for (name, cov, full) in [("f", cov_f, full_f), ("b", cov_b, full_b)] {
            assert!(
                (cov - cov_n).abs() < 1e-9,
                "{name} 态的 alpha 覆盖率必须与常态相同：{cov_n} vs {cov}"
            );
            assert!(
                (full - full_n).abs() < 1e-9,
                "{name} 态的 alpha 满值率必须与常态相同：{full_n} vs {full}"
            );
        }

        // ② 方向相反：f 提对比度，b 降对比度
        assert!(
            sd_f > sd_n + 5.0,
            "f 态应当提高对比度：常态 sd={sd_n:.1}，f sd={sd_f:.1}"
        );
        assert!(
            sd_b < sd_n - 5.0,
            "b 态应当降低对比度：常态 sd={sd_n:.1}，b sd={sd_b:.1}"
        );
        assert!(p90_f > p90_n, "f 的高光被提亮：{p90_n:.0} → {p90_f:.0}");
        assert!(p90_b < p90_n, "b 的高光被压暗：{p90_n:.0} → {p90_b:.0}");

        // ③ 实测值范围（防止换成别的图后断言仍然通过）
        assert!(
            (40.0..48.0).contains(&sd_n),
            "常态内部亮度 sd 实测 ≈43.8，实际 {sd_n:.1}"
        );
        assert!(
            (58.0..68.0).contains(&sd_f),
            "f 态内部亮度 sd 实测 ≈62.8，实际 {sd_f:.1}"
        );
        assert!(
            (27.0..35.0).contains(&sd_b),
            "b 态内部亮度 sd 实测 ≈30.8，实际 {sd_b:.1}"
        );
    }

    // ------------------------------------------------------- 真实表读数

    /// 真实 `Adv.tbl`：28 个下标的值与 `docs/11` §4.1 的记录**逐条**一致。
    ///
    /// 这条是「资源必须还是原来那些」的回归线：只要表被换过/下标错位就会红。
    #[test]
    fn real_table_names_match_documented_ids() {
        if !dat_ok() {
            return;
        }
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let Ok(bytes) = assets.read_path(ADV_TABLE) else {
            return;
        };
        let t = fmt_tbl::Iidx::parse(&bytes).expect("Adv.tbl 是合法 IIDX");
        assert_eq!(t.len(), 40, "docs/11 §4.2：Adv.tbl 共 40 条记录");

        let want = [
            "pacsr.tan",
            "pabtn03.t32",
            "pabtn02.t32",
            "pabtn01.t32",
            "pacsr.tan",
            "pabtn03f.t32",
            "pabtn02f.t32",
            "pabtn01f.t32",
            "pabtn03l.tan",
            "pabtn01b.t32",
            "patcsr.tan",
            "pabtn13.t32",
            "pabtn12.t32",
            "pabtn11.t32",
            "patcsr.tan",
            "pabtn13f.t32",
            "pabtn12f.t32",
            "pabtn11f.t32",
            "pabtn13l.tan",
            "pabtn11b.t32",
            "pabtn21.t32",
            "pabtn23.t32",
            "pabtn22.t32",
            "pabtn21f.t32",
            "pabtn23f.t32",
            "pabtn22f.t32",
            "pabtn22b.t32",
            "pabtn23b.t32",
        ];
        assert_eq!(want.len(), BUTTON_ID_COUNT as usize);
        for (id, name) in want.iter().enumerate() {
            let got = t
                .get_by_id_str(ADV_SECTION, id as u32)
                .unwrap_or_else(|| panic!("Adv.tbl 缺下标 {id}"));
            assert_eq!(&got, name, "下标 {id} 的值");
        }
        // 28 之后没有 ordinal 了（剩下的全是 named）
        assert_eq!(t.get_by_id(ADV_SECTION, BUTTON_ID_COUNT), None);
        assert_eq!(
            t.ids_in(ADV_SECTION),
            (0..BUTTON_ID_COUNT).collect::<Vec<u32>>(),
            "ordinal 下标恰好是 0..=27，无跳号"
        );
    }

    /// 真实载入：22 个 T32 全部成功，6 个 `.tan` 全被跳过，没有 missing。
    #[test]
    fn real_load_yields_22_buttons_and_6_skipped_tan() {
        let Some((_assets, set)) = real() else { return };
        assert_eq!(set.len(), 22, "22 个 T32 按钮");
        assert!(
            set.missing().is_empty(),
            "不该有取不到的下标：{:?}",
            set.missing()
        );
        assert_eq!(set.skipped().len(), 6, "6 个 .tan 被跳过");
        let ids: Vec<u32> = set.skipped().iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![0, 4, 8, 10, 14, 18], "被跳过的下标");
        for skipped in set.skipped() {
            assert!(
                skipped.resource.to_ascii_lowercase().ends_with(".tan"),
                "跳过的必须是 .tan：{}",
                skipped.resource
            );
        }
    }

    /// `resource_of` 必须能拿到**没被当作 T32 载入**的那几张（翻页光标 `.tan`）。
    ///
    /// 这是 [`super::page_cursor`] 的数据来源：ADV 的 ▼ 不能把文件名写死在代码里，
    /// 只能问表。这条同时钉住 A/B 两组光标槽的下标 → 资源名映射（`docs/57` §2）。
    #[test]
    fn resource_of_covers_skipped_tan_ids() {
        let Some((_assets, set)) = real() else { return };
        // A 组（普通对话）第 4 槽 = id 0/4，B 组（旁白）第 4 槽 = id 10/14
        for id in [0u32, 4] {
            assert_eq!(
                set.resource_of(id),
                Some("pacsr.tan"),
                "A 组光标槽 id {id} 必须是 pacsr.tan"
            );
            assert!(set.get(id).is_none(), "它没有 T32 头，不该进 assets");
        }
        for id in [10u32, 14] {
            assert_eq!(
                set.resource_of(id),
                Some("patcsr.tan"),
                "B 组光标槽 id {id} 必须是 patcsr.tan"
            );
            assert!(set.get(id).is_none(), "它没有 T32 头，不该进 assets");
        }
        // 正常 T32 也要走同一条查询路径
        assert_eq!(set.resource_of(1), Some("pabtn03.t32"));
        // 表里没有的下标 → None（不许编一个名字）
        assert_eq!(set.resource_of(9999), None);
    }

    /// 真实几何：三个等效说法必须互相对得上 ——
    /// ① T32 头里的 `pos/size/priority`
    /// ② 模块文档表格里的字面量
    /// ③ 同组同态内「尺寸只有两档（23 或 40 ×23）」「同组 priority 相同」这两条统计规律。
    ///
    /// 三者任一被改错都会红。特别地，`f` 态 priority 恰好 = 常态 + 2 这条
    /// 在逐槽验证时已经做过，这里再从「整组」角度验一次。
    #[test]
    fn real_headers_match_documented_geometry() {
        let Some((_assets, set)) = real() else { return };

        // (id, pos_x, pos_y, w, h, priority) —— 逐条抄自模块文档的几何表
        let want: [(u32, i32, i32, u32, u32, u32); 22] = [
            (1, 534, 357, 40, 23, 4384),
            (2, 574, 360, 23, 23, 4384),
            (3, 597, 357, 23, 23, 4384),
            (5, 534, 357, 40, 23, 4386),
            (6, 574, 360, 23, 23, 4386),
            (7, 597, 357, 23, 23, 4386),
            (9, 597, 357, 23, 23, 4384),
            (11, 475, 395, 40, 23, 6416),
            (12, 515, 389, 23, 23, 6416),
            (13, 538, 395, 23, 23, 6416),
            (15, 475, 395, 40, 23, 6418),
            (16, 515, 389, 23, 23, 6418),
            (17, 538, 395, 23, 23, 6418),
            (19, 538, 395, 23, 23, 6416),
            (20, 566, 412, 23, 23, 6416),
            (21, 566, 342, 23, 23, 6416),
            (22, 566, 370, 23, 23, 6416),
            (23, 566, 412, 23, 23, 6418),
            (24, 566, 342, 23, 23, 6418),
            (25, 566, 370, 23, 23, 6418),
            (26, 566, 342, 23, 23, 6416),
            (27, 566, 370, 23, 23, 6416),
        ];
        for (id, px, py, w, h, prio) in want {
            let a = set.get(id).unwrap_or_else(|| panic!("下标 {id} 没载入"));
            assert_eq!(a.pos(), (px, py), "下标 {id}（{}）的 pos", a.resource);
            assert_eq!(a.size(), (w, h), "下标 {id}（{}）的 size", a.resource);
            assert_eq!(a.priority(), prio, "下标 {id}（{}）的 priority", a.resource);
        }

        // ② 与 ③ 的交叉核对：Auto 是唯一的 40 宽；其余全是 23×23
        for a in set.iter() {
            let (w, h) = a.size();
            assert_eq!(h, 23, "{} 的高必须是 23", a.resource);
            if a.resource.contains("03") || a.resource.contains("13") {
                assert_eq!(w, 40, "Auto 药丸宽 40：{}", a.resource);
            } else {
                assert_eq!(w, 23, "其余宽 23：{}", a.resource);
            }
        }
    }

    /// **与原版截图的位置核对**（任务书给的那条对照事实）。
    ///
    /// 三个断言，全部用真实 T32 头 + `ui_layout::EXPECTED_RECTS` 的 `TALK_WIN`：
    /// 1. A 组三个矩形都**完整落在** `TALK_WIN` 内；
    /// 2. 从左到右是 `Auto`(x=534) → `↕`(x=574) → `✕`(x=597)；
    /// 3. 三者**贴着 `TALK_WIN` 的上边缘**（顶边距 16~19 px，即落在框的上沿）。
    ///
    /// # ⚠ 第 3 条纠正了我自己的第一版假设
    ///
    /// 第一版写的是「中心距 `TALK_WIN` 垂直中心 30 px 内」，实测**红了**：
    /// A 组按钮中心距窗中心 **-40 px**（窗中心 y=408，按钮中心 y≈368）。
    /// 也就是说这排按钮是**贴着正文框上沿**的，不是垂直居中。这是原版截图的真实
    /// 情况（`Auto`/`↕`/`✕` 在正文框右上角），所以断言按「上沿」写，不按「居中」写。
    #[test]
    fn talk_win_overlap_confirms_group_a_is_the_talk_bar() {
        let Some((_assets, set)) = real() else { return };
        let (tx, ty, tw, th) =
            ui_layout::expected_rect("TALK_WIN").expect("ui_layout 必须给出 TALK_WIN 的实测矩形");
        let talk = (tx, ty, tw, th);
        assert_eq!(talk, (122, 341, 504, 134), "TALK_WIN 实测矩形");

        let mut xs = Vec::new();
        let mut top_offsets = Vec::new();
        for icon in group_icons(Group::A) {
            let a = set.slot(Group::A, icon, State::Normal).expect("A 组常态");
            let (x, y, w, h) = a.bounds();
            let rel = talk_win_overlap((x, y, w, h), talk);
            assert!(
                rel.inside,
                "A 组 {:?}（{}）应当完整落在 TALK_WIN 内，实际 bounds=({x},{y},{w},{h})",
                icon, a.resource
            );
            assert_eq!(
                rel.overlap,
                i64::from(w) * i64::from(h),
                "完整落在窗内时重叠面积应等于自身面积"
            );
            // 贴着上沿：顶边距窗顶 16~19 px（实测 357-341=16、360-341=19）
            let top = y - ty;
            assert!(
                (0..=20).contains(&top),
                "A 组 {:?} 的顶边距 TALK_WIN 顶 {top} px，应当贴上沿（0..=20）",
                icon
            );
            assert!(
                rel.dy_center < 0,
                "A 组 {:?} 应当在窗的上半部分（中心偏移 {})",
                icon,
                rel.dy_center
            );
            top_offsets.push(top);
            xs.push((icon, x));
        }
        // Active check on the measured values so the "upper edge" claim is pinned,
        // not just "somewhere above center".
        assert_eq!(
            top_offsets,
            vec![16, 19, 16],
            "三个按钮的顶边距（Auto/↕/✕）"
        );

        // 从左到右：Auto(534) < ↕(574) < ✕(597)
        let auto_x = xs.iter().find(|(i, _)| *i == Icon::Auto).unwrap().1;
        let toggle_x = xs.iter().find(|(i, _)| *i == Icon::Toggle).unwrap().1;
        let close_x = xs.iter().find(|(i, _)| *i == Icon::Close).unwrap().1;
        assert!(
            auto_x < toggle_x && toggle_x < close_x,
            "原版截图里从左到右是 Auto → ↕ → ✕，实测 x 是 {auto_x} / {toggle_x} / {close_x}"
        );
        // 三者左边缘都在正文左边界（144）右侧，不会压到台词
        assert!(auto_x > 144, "Auto 在正文左侧边界右边");
    }

    /// B 组三个矩形也落在 `TALK_WIN` 内 —— 所以它「像第二排」。
    ///
    /// 这条只断言**几何事实**，不断言语义（B 组何时显示仍未确认）。
    #[test]
    fn group_b_also_sits_inside_talk_win_but_semantics_unknown() {
        let Some((_assets, set)) = real() else { return };
        let (tx, ty, tw, th) = ui_layout::expected_rect("TALK_WIN").unwrap();
        for icon in group_icons(Group::B) {
            let a = set.slot(Group::B, icon, State::Normal).expect("B 组常态");
            let (x, y, w, h) = a.bounds();
            let rel = talk_win_overlap((x, y, w, h), (tx, ty, tw, th));
            assert!(
                rel.inside,
                "B 组 {:?}（{}）落在 TALK_WIN 内，这是「第二排」这个猜想的几何前提",
                icon, a.resource
            );
        }
    }

    /// `Adv.tbl` 的 `PATH` 前缀与「22 个按钮实际都在同一个容器」这两件事自洽。
    ///
    /// # 为什么要单独验这条
    ///
    /// 「资源必须还是原来那些」这条约束光断言文件名不够 —— 还得断言我们**从哪个
    /// 容器读**。`Adv.tbl` 的 `PATH` 是段级前缀 `dat\gadat032.pak+`；
    /// 如果某个按钮其实在别的容器里，说明我们对表结构的理解有偏差。
    ///
    /// 本模块载入走 [`Assets::read_path`]（按文件名在全部容器里找），所以它
    /// **不依赖** `PATH`。这条测试的作用是反过来确认「那条捷径确实也指向它们」：
    /// 将来若要按 `PATH` 精确开容器，这层关系已被验证过。
    #[test]
    fn adv_tbl_path_prefix_points_at_the_container_holding_every_button() {
        let Some((assets, set)) = real() else { return };
        let Ok(bytes) = assets.read_path(ADV_TABLE) else {
            return;
        };
        let t = fmt_tbl::Iidx::parse(&bytes).expect("Adv.tbl 是合法 IIDX");

        // PATH 是 named 条目（不是 ordinal），所以按名字取。
        // 值实测 `dat\gadat032.pak+` —— 以 `+` 结尾、文件名部分是空的。
        // 注意**不能**用 `split_pak_path`：那个函数在文件名空时故意返回 `None`
        // （它的约定是「值必须指向具体条目」），而段前缀恰恰没有条目名。
        let path = t
            .get_str(ADV_SECTION, "PATH")
            .expect("Adv.tbl 的 ADV 段必须有 PATH");
        assert_eq!(path, "dat\\gadat032.pak+", "PATH 实测值");
        let head = path
            .strip_suffix('+')
            .expect("段前缀必须以 + 结尾")
            .strip_suffix(".pak")
            .expect("段前缀必须指向 .pak");
        let pak: u32 = head
            .rsplit(|c: char| !c.is_ascii_digit())
            .next()
            .and_then(|d| d.parse().ok())
            .expect("PATH 里应当能读出容器号");
        assert_eq!(pak, 32, "PATH 指向 gadat032");

        // 22 个按钮必须**全部**能从 gadat032 里读出来
        let dir = fmt_hub::data_dir();
        assert_eq!(set.len(), 22);
        for a in set.iter() {
            let via_pak = crate::assets::load_texture_from_pak(&dir, pak, &a.resource);
            assert!(
                via_pak.is_ok(),
                "{} 不在 PATH 指定的 gadat{pak:03} 里：{:?}",
                a.resource,
                via_pak.err()
            );
        }
    }

    /// C 组是**竖排**：x 恒为 566，y 从 342 到 412。
    ///
    /// 这条钉住「C 组不是横排」——它决定了 C 组不可能和 A/B 是同一排按钮。
    #[test]
    fn group_c_is_a_vertical_column_at_x_566() {
        let Some((_assets, set)) = real() else { return };
        let mut ys = Vec::new();
        for icon in group_icons(Group::C) {
            let a = set.slot(Group::C, icon, State::Normal).expect("C 组常态");
            assert_eq!(a.pos().0, 566, "C 组 x 恒为 566：{}", a.resource);
            ys.push(a.pos().1);
        }
        ys.sort_unstable();
        assert_eq!(ys, vec![342, 370, 412], "C 组三个 y 值");
    }

    /// `f` 态与常态的**屏幕矩形完全一致** —— 这是「f 只是换色」这条实测结论的
    /// 几何侧断言（像素侧的可信度由模块文档记录的 alpha 逐字节比对支撑）。
    ///
    /// 更精确地说：本测试证明「切到 f 态时，画面上不会有任何位移或尺寸变化，
    /// 唯一变化是 priority +2 ⇒ 层序」。这正是接线层可以直接交换贴图的前提。
    #[test]
    fn switching_to_focus_never_moves_a_button() {
        let Some((_assets, set)) = real() else { return };
        for def in &SLOTS {
            let mut states = ButtonStates::all_normal();
            let normal = ButtonPlan::build(&set, &states, Visible::ALL);
            let n = normal.find(def.group, def.icon).unwrap().clone();
            assert!(states.set(def.group, def.icon, State::Focus));
            let focus = ButtonPlan::build(&set, &states, Visible::ALL);
            let f = focus.find(def.group, def.icon).unwrap();
            assert_eq!(
                (f.x, f.y, f.width, f.height),
                (n.x, n.y, n.width, n.height),
                "({:?},{:?}) 切 f 态后几何必须完全不变",
                def.group,
                def.icon
            );
            assert_ne!(f.resource, n.resource, "但贴图必须换（否则 f 态没意义）");
            assert!(f.priority > n.priority, "f 态 priority 更高");
        }
    }

    // ------------------------------------------------------- 预览

    /// 对照表预览：**只画存在的态** —— 22 格（27 个「槽 × 态」里缺 5 个 `b`）。
    ///
    /// # 为什么不是 27
    ///
    /// 9 槽 × 3 态 = 27 个组合，但 5 个槽没有 `b` 态（实测，见模块文档）。
    /// 对照表的作用是「让人看清表里到底有什么」，所以缺的格子**留空**，
    /// 不画一个降级态去凑数 —— 凑数会让人误以为原版有那张图。
    #[test]
    fn grid_preview_draws_only_existing_states() {
        let Some((assets, set)) = real() else { return };
        let opts = PreviewOptions::default();
        let (canvas, cells) = preview_grid(&assets, &set, Visible::ALL, &opts);
        assert_eq!(canvas.width, opts.width);
        assert_eq!(canvas.height, opts.height);
        assert_eq!(canvas.pixels.len(), (opts.width * opts.height * 4) as usize);

        // 22 = 9 槽 × 3 态 - 5 个缺失的 b
        assert_eq!(cells.len(), 22, "9 槽 × 3 态 − 5 个缺 b = 22 格");
        let mut seen = Vec::new();
        for cell in &cells {
            let key = (cell.group, cell.icon, cell.state);
            assert!(!seen.contains(&key), "格 {key:?} 重复");
            seen.push(key);
        }
        // 每个格子都必须是「槽位表里真有这个态」，且下标对得上
        for cell in &cells {
            let def = slot_def(cell.group, cell.icon).expect("格子必须有槽位定义");
            assert_eq!(
                def.id(cell.state),
                Some(cell.id),
                "格子 ({:?},{:?},{:?}) 的下标必须来自槽位表",
                cell.group,
                cell.icon,
                cell.state
            );
        }
        // 反过来：每个存在的态都必须有格子；每个缺失的态都必须没有格子
        for def in &SLOTS {
            for state in State::ALL {
                let present = seen.contains(&(def.group, def.icon, state));
                assert_eq!(
                    present,
                    def.has(state),
                    "({:?},{:?},{:?}) 格子存在性必须与槽位表一致",
                    def.group,
                    def.icon,
                    state
                );
            }
        }
        // 画布上确实有像素被非底色覆盖（避免「什么都没画」的假绿）
        let bg = opts.background;
        let painted = canvas
            .pixels
            .chunks_exact(4)
            .filter(|p| p[0] != bg[0] || p[1] != bg[1] || p[2] != bg[2])
            .count();
        assert!(painted > 5000, "对照表上应当画出不少像素，实际 {painted}");
    }

    /// 原位预览：只开 A 组时，像素变化全部落在 A 组的三个矩形里。
    ///
    /// 这条钉住「原位画」这件事：如果实现把坐标算错（比如忘记加 `pos`），
    /// 变化像素会跑到左上角，这个断言立刻红。
    #[test]
    fn in_place_preview_paints_only_inside_button_rects() {
        let Some((assets, set)) = real() else { return };
        let opts = PreviewOptions {
            outline: false,
            ..PreviewOptions::default()
        };
        let canvas = preview_in_place(
            &assets,
            &set,
            &ButtonStates::all_normal(),
            Visible::TALK_BAR,
            None,
            (0, 0),
            &opts,
        );

        let mut rects = Vec::new();
        for icon in group_icons(Group::A) {
            let a = set.slot(Group::A, icon, State::Normal).unwrap();
            let (x, y, w, h) = a.bounds();
            rects.push((x, y, x + w as i32, y + h as i32));
        }
        let bg = opts.background;
        for (y, row) in canvas
            .pixels
            .chunks_exact(canvas.width as usize * 4)
            .enumerate()
        {
            for (x, px) in row.chunks_exact(4).enumerate() {
                if px[0] == bg[0] && px[1] == bg[1] && px[2] == bg[2] {
                    continue;
                }
                let (x, y) = (x as i32, y as i32);
                let inside = rects
                    .iter()
                    .any(|&(x0, y0, x1, y1)| x >= x0 && x < x1 && y >= y0 && y < y1);
                assert!(
                    inside,
                    "像素 ({x},{y}) 落在三个按钮矩形之外，说明原位绘制的位置算错了"
                );
            }
        }
    }

    /// `talk_win_overlap` 的纯算术：完全包含 / 部分重叠 / 完全不沾。
    #[test]
    fn talk_win_overlap_arithmetic() {
        let talk = (100, 100, 200, 100); // 100..300 x 100..200

        let inside = talk_win_overlap((120, 120, 40, 20), talk);
        assert!(inside.inside);
        assert_eq!(inside.overlap, 800, "40×20 全在窗内");

        let partial = talk_win_overlap((280, 190, 40, 20), talk);
        assert!(!partial.inside, "右/下越界 ⇒ 不是完整包含");
        assert_eq!(partial.overlap, 20 * 10, "只剩 20×10 重叠");

        let outside = talk_win_overlap((400, 400, 23, 23), talk);
        assert!(!outside.inside);
        assert_eq!(outside.overlap, 0);
        assert!(outside.dy_center > 0);

        // 垂直中心：窗中心 y = 150
        assert_eq!(talk_win_overlap((120, 100, 23, 100), talk).dy_center, 0);
        assert_eq!(talk_win_overlap((120, 150, 23, 100), talk).dy_center, 50);
    }

    /// `scaled` 是纯整数倍最近邻：尺寸、逐点一致、不插值。
    #[test]
    fn scaled_is_nearest_neighbour_without_interpolation() {
        let mut c = PreviewCanvas::filled(2, 2, [0, 0, 0]);
        c.set(0, 0, [255, 0, 0]);
        c.set(1, 1, [0, 255, 0]);
        let s = c.scaled(3);
        assert_eq!((s.width, s.height), (6, 6));
        // 左上 3×3 全红（不是渐变）
        for y in 0..3 {
            for x in 0..3 {
                assert_eq!(s.get(x, y), Some([255, 0, 0, 255]));
            }
        }
        // 右下 3×3 全绿
        for y in 3..6 {
            for x in 3..6 {
                assert_eq!(s.get(x, y), Some([0, 255, 0, 255]));
            }
        }
        // 中间一定有两种颜色的硬边界（没有第三种混合色）
        let mid = s.get(2, 2);
        assert!(
            mid == Some([255, 0, 0, 255])
                || mid == Some([0, 255, 0, 255])
                || mid == Some([0, 0, 0, 255]),
            "不能出现插值色：{mid:?}"
        );
    }

    // ------------------------------------------------------- 截图（人工验收）

    /// **生成交付用的三张 PNG**（`#[ignore]`：要真实资源，不进默认测试）。
    ///
    /// ```powershell
    /// cargo test --offline -p desktop ui_buttons_render_screenshots -- --ignored --nocapture
    /// ```
    ///
    /// 产物（全部落 `target/`）：
    ///
    /// | 文件 | 内容 |
    /// |---|---|
    /// | `uibtn_group_a_in_talk_win.png` | **原位**：`TALK_WIN` 底图 + A 组三个按钮（验证位置） |
    /// | `uibtn_three_groups_in_place.png` | **原位**：三组九个常态同时可见（位置关系，会重叠） |
    /// | `uibtn_groups_x_states_grid.png` | **对照表**：9 槽 × 现存态（3 倍放大，看清三态差异） |
    /// | `uibtn_group_a_zoom.png` | A 组三态放大对照（Auto/↕/✕ × 常态/f/b） |
    #[test]
    #[ignore = "要真实资源 + 写 target/ 下的 PNG，手动跑"]
    fn ui_buttons_render_screenshots() {
        let Some((assets, set)) = real() else {
            panic!("需要真实资源 D:\\ga\\Dat");
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("target");

        // ① A 组原位 + TALK_WIN 底图
        let talk_name = "pawwin.t32";
        let talk = load_surface(&assets, talk_name).expect("TALK_WIN 必须能解");
        let (tx, ty, ..) = ui_layout::expected_rect("TALK_WIN").unwrap();
        let opts = PreviewOptions {
            outline: true,
            ..PreviewOptions::default()
        };
        let shot = preview_in_place(
            &assets,
            &set,
            &ButtonStates::all_normal(),
            Visible::TALK_BAR,
            Some(&talk),
            (tx, ty),
            &opts,
        );
        shot.save(&dir.join("uibtn_group_a_in_talk_win.png"))
            .expect("写 PNG");

        // ② 三组九态原位全开
        let shot = preview_in_place(
            &assets,
            &set,
            &ButtonStates::all_normal(),
            Visible::ALL,
            Some(&talk),
            (tx, ty),
            &opts,
        );
        shot.save(&dir.join("uibtn_three_groups_in_place.png"))
            .expect("写 PNG");

        // ③ 对照表（放大 2 倍，640×480 太小看不清三态）
        let grid_opts = PreviewOptions {
            outline: true,
            ..PreviewOptions::default()
        };
        let (grid, cells) = preview_grid(&assets, &set, Visible::ALL, &grid_opts);
        assert_eq!(cells.len(), 22);
        grid.scaled(2)
            .save(&dir.join("uibtn_groups_x_states_grid.png"))
            .expect("写 PNG");

        // ④ A 组三态放大：每列一个图标，每行一个态
        let mut canvas = PreviewCanvas::filled(3 * 50 + 20, 3 * 34 + 20, [18, 18, 24]);
        for (row, state) in State::ALL.iter().enumerate() {
            for (col, icon) in group_icons(Group::A).iter().enumerate() {
                let Some(a) = set.slot(Group::A, *icon, *state) else {
                    continue; // 缺态留空
                };
                let surface = load_surface(&assets, &a.resource).expect("A 组资源");
                canvas.blit(&surface, 10 + col as i32 * 50, 10 + row as i32 * 34);
                canvas.stroke_rect(
                    10 + col as i32 * 50 - 1,
                    10 + row as i32 * 34 - 1,
                    surface.width + 2,
                    surface.height + 2,
                    [60, 60, 80],
                );
            }
        }
        canvas
            .scaled(4)
            .save(&dir.join("uibtn_group_a_zoom.png"))
            .expect("写 PNG");

        println!(
            "截图已写入 {}：\n  uibtn_group_a_in_talk_win.png\n  uibtn_three_groups_in_place.png\n  \
             uibtn_groups_x_states_grid.png\n  uibtn_group_a_zoom.png",
            dir.display()
        );
    }

    // --------------------------------------------------------------- 点击命中
    //
    // # 为什么这批测试是「用户实测驱动」的
    //
    // 用户原话：「**点按钮没反应，但点画面空白处能推进**」。
    // 实测（`target/click_real.ps1`，真实光标点击）确认了准确机制：
    // 点 Auto 按钮和点 ✕ 按钮在日志里产生的都是 `[输入] Click` 然后**推进一页**，
    // 完全没有按钮动作 —— 因为 `handle()` 里 `Click` 直接落进了推进分支。
    //
    // 下面这批钉住「命中判定」本身。判断逻辑一旦错位，
    // 症状是「点 A 按钮触发了 B 动作」这种极难从截图看出来的问题。

    /// 造一个只有 A 组三个按钮的 plan，几何取 `docs/80` §1.1 的实测值。
    fn group_a_plan<'a>() -> ButtonPlan<'a> {
        ButtonPlan {
            sprites: vec![
                ButtonSprite {
                    group: Group::A,
                    icon: Icon::Auto,
                    state: State::Normal,
                    id: 1,
                    resource: "auto.t32",
                    x: 534,
                    y: 357,
                    width: 40,
                    height: 23,
                    priority: 4384,
                    additive: false,
                },
                ButtonSprite {
                    group: Group::A,
                    icon: Icon::Toggle,
                    state: State::Normal,
                    id: 2,
                    resource: "toggle.t32",
                    x: 574,
                    y: 360,
                    width: 23,
                    height: 23,
                    priority: 4384,
                    additive: false,
                },
                ButtonSprite {
                    group: Group::A,
                    icon: Icon::Close,
                    state: State::Normal,
                    id: 3,
                    resource: "close.t32",
                    x: 597,
                    y: 357,
                    width: 23,
                    height: 23,
                    priority: 4384,
                    additive: false,
                },
            ],
        }
    }

    /// 三个按钮的**中心**各自命中自己 —— 这是最基本的正确性。
    #[test]
    fn hit_test_finds_each_group_a_button_at_its_centre() {
        let plan = group_a_plan();
        for (cx, cy, want) in [
            (554.0, 368.5, Icon::Auto),
            (585.5, 371.5, Icon::Toggle),
            (608.5, 368.5, Icon::Close),
        ] {
            let hit = hit_test(&plan, cx, cy)
                .unwrap_or_else(|| panic!("({cx},{cy}) 应当命中 {want:?}，实际没命中任何按钮"));
            assert_eq!(hit.icon, want, "({cx},{cy}) 命中了 {:?}", hit.icon);
            assert_eq!(hit.group, Group::A);
        }
    }

    /// 按钮**之间**的空隙不命中 —— 否则会「点空白却触发按钮」。
    ///
    /// Auto 右边界 574，Toggle 左边界 574；Toggle 右边界 597，Close 左边界 597。
    /// 三个按钮横向紧邻，纵向 y 357..380 / 360..383。
    #[test]
    fn hit_test_misses_gaps_and_far_areas() {
        let plan = group_a_plan();
        for (x, y) in [
            (200.0, 150.0), // 画面左上，远离按钮栏
            (350.0, 300.0), // 正文中部
            (533.0, 368.0), // Auto 左边一格
            (620.0, 368.0), // Close 右边
            (554.0, 340.0), // Auto 上方
            (554.0, 385.0), // Auto 下方（略超）
        ] {
            assert!(
                hit_test(&plan, x, y).is_none(),
                "({x},{y}) 不该命中任何按钮，实际命中 {:?}",
                hit_test(&plan, x, y)
            );
        }
    }

    /// 边界是**左闭右开**：左上角命中，右下角不命中。
    #[test]
    fn hit_test_bounds_are_half_open() {
        let plan = group_a_plan();
        // Auto: x 534..574, y 357..380
        assert!(hit_test(&plan, 534.0, 357.0).is_some(), "左上角应当命中");
        assert!(
            hit_test(&plan, 573.99, 379.99).is_some(),
            "右下角内侧应当命中"
        );
        assert!(
            hit_test(&plan, 574.0, 368.0).is_none() || hit_test(&plan, 574.0, 368.0).unwrap().icon != Icon::Auto,
            "x=574 已出 Auto 右边界（可能命中紧邻的 Toggle，但**不能**算 Auto）"
        );
    }

    /// 重叠时**上层（priority 大）先赢**。
    ///
    /// `plan.sprites` 按 priority 升序，所以命中要从后往前找。
    /// 如果写成从前向后，玩家点到的是「被盖住的那个」——
    /// 现象是「点了没反应」或「触发了别的按钮」。
    #[test]
    fn hit_test_prefers_the_topmost_sprite() {
        let plan = ButtonPlan {
            sprites: vec![
                ButtonSprite {
                    group: Group::A,
                    icon: Icon::Auto,
                    state: State::Normal,
                    id: 1,
                    resource: "below",
                    x: 100,
                    y: 100,
                    width: 50,
                    height: 50,
                    priority: 100, // 先画，压在下面
                    additive: false,
                },
                ButtonSprite {
                    group: Group::A,
                    icon: Icon::Close,
                    state: State::Normal,
                    id: 3,
                    resource: "above",
                    x: 110,
                    y: 110,
                    width: 50,
                    height: 50,
                    priority: 200, // 后画，盖在上面
                    additive: false,
                },
            ],
        };
        // (120,120) 同时在两者内：应当是后画的 Close 赢。
        let hit = hit_test(&plan, 120.0, 120.0).expect("应当命中");
        assert_eq!(hit.icon, Icon::Close, "重叠区应当由 priority 大的赢");
        // 只有下层覆盖到的点，仍然命中下层。
        let hit = hit_test(&plan, 105.0, 105.0).expect("应当命中下层");
        assert_eq!(hit.icon, Icon::Auto);
    }

    /// 空 plan 不该 panic（按钮资源加载失败时就是这个状态）。
    #[test]
    fn hit_test_on_empty_plan_returns_none() {
        let plan = ButtonPlan::default();
        assert!(hit_test(&plan, 0.0, 0.0).is_none());
        assert!(hit_test(&plan, 554.0, 368.0).is_none());
    }

    /// 负坐标与画面外不该 panic，也不该误命中。
    #[test]
    fn hit_test_handles_out_of_screen_coords() {
        let plan = group_a_plan();
        assert!(hit_test(&plan, -100.0, -100.0).is_none());
        assert!(hit_test(&plan, 1e9, 1e9).is_none());
    }

    // ------------------------------------------------------- M4: B/C 可见性与悬停态

    /// 构造一个不依赖容器文件的合成 `ButtonSet`（几何取实测值），让纯 CPU 单测永远执行。
    fn synthetic_button_set() -> ButtonSet {
        let specs: [(u32, &str, i32, i32, u32, u32, u32); 22] = [
            (1, "pabtn03.t32", 534, 357, 40, 23, 4384),
            (2, "pabtn02.t32", 574, 360, 23, 23, 4384),
            (3, "pabtn01.t32", 597, 357, 23, 23, 4384),
            (5, "pabtn03f.t32", 534, 357, 40, 23, 4386),
            (6, "pabtn02f.t32", 574, 360, 23, 23, 4386),
            (7, "pabtn01f.t32", 597, 357, 23, 23, 4386),
            (9, "pabtn01b.t32", 597, 357, 23, 23, 4384),
            (11, "pabtn13.t32", 475, 395, 40, 23, 6416),
            (12, "pabtn12.t32", 515, 389, 23, 23, 6416),
            (13, "pabtn11.t32", 538, 395, 23, 23, 6416),
            (15, "pabtn13f.t32", 475, 395, 40, 23, 6418),
            (16, "pabtn12f.t32", 515, 389, 23, 23, 6418),
            (17, "pabtn11f.t32", 538, 395, 23, 23, 6418),
            (19, "pabtn11b.t32", 538, 395, 23, 23, 6416),
            (20, "pabtn21.t32", 566, 412, 23, 23, 6416),
            (21, "pabtn23.t32", 566, 342, 23, 23, 6416),
            (22, "pabtn22.t32", 566, 370, 23, 23, 6416),
            (23, "pabtn21f.t32", 566, 412, 23, 23, 6418),
            (24, "pabtn23f.t32", 566, 342, 23, 23, 6418),
            (25, "pabtn22f.t32", 566, 370, 23, 23, 6418),
            (26, "pabtn22b.t32", 566, 342, 23, 23, 6416),
            (27, "pabtn23b.t32", 566, 370, 23, 23, 6416),
        ];
        let mut set = ButtonSet::default();
        for (id, res, pos_x, pos_y, width, height, priority) in specs {
            set.assets.insert(
                id,
                ButtonAsset {
                    id,
                    resource: res.to_string(),
                    header: fmt_image::Header {
                        kind: fmt_image::ImageKind::T32,
                        width,
                        height,
                        parts: 1,
                        table_offset: 0x20,
                        bytes_per_pixel: 4,
                        color_bits: None,
                        reserved: 0,
                        status: 0,
                        priority,
                        pos_x,
                        pos_y,
                    },
                },
            );
        }
        set
    }

    #[test]
    fn visible_for_adv_story_dialogue_shows_group_a_only() {
        let v = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        assert_eq!(
            v,
            Visible {
                a: true,
                b: false,
                c: false,
            }
        );
    }

    #[test]
    fn visible_for_adv_story_narration_shows_group_b_only() {
        let v = Visible::for_adv(GameMode::Story, true, false, false, true, true);
        assert_eq!(
            v,
            Visible {
                a: false,
                b: true,
                c: false,
            }
        );
    }

    #[test]
    fn visible_for_adv_story_backlog_shows_group_c_even_without_active_text() {
        for has_active_text in [false, true] {
            for in_choice in [false, true] {
                for narration in [false, true] {
                    let v = Visible::for_adv(
                        GameMode::Story,
                        true,
                        true,
                        in_choice,
                        has_active_text,
                        narration,
                    );
                    assert_eq!(
                        v,
                        Visible {
                            a: false,
                            b: false,
                            c: true,
                        },
                        "Backlog (in_choice={in_choice}, has_active_text={has_active_text}, narration={narration}) 必须只开 C 组"
                    );
                }
            }
        }
    }

    #[test]
    fn visible_for_adv_story_in_choice_shows_trailing_controls_without_active_text() {
        assert_eq!(
            Visible::for_adv(GameMode::Story, true, false, true, false, false),
            Visible {
                a: true,
                b: false,
                c: false,
            }
        );
        assert_eq!(
            Visible::for_adv(GameMode::Story, true, false, true, false, true),
            Visible {
                a: false,
                b: true,
                c: false,
            }
        );
    }

    #[test]
    fn visible_for_adv_story_without_active_text_shows_none() {
        for narration in [false, true] {
            assert_eq!(
                Visible::for_adv(GameMode::Story, true, false, false, false, narration),
                Visible::NONE
            );
        }
    }

    #[test]
    fn visible_for_adv_shipwalk_battle_cutscene_show_none() {
        for mode in [GameMode::ShipWalk, GameMode::Battle, GameMode::Cutscene] {
            for ui_visible in [false, true] {
                for in_backlog in [false, true] {
                    for in_choice in [false, true] {
                        for has_active_text in [false, true] {
                            for narration in [false, true] {
                                assert_eq!(
                                    Visible::for_adv(
                                        mode,
                                        ui_visible,
                                        in_backlog,
                                        in_choice,
                                        has_active_text,
                                        narration,
                                    ),
                                    Visible::NONE,
                                    "{mode:?} 模式绝不显示 A/B/C 按钮"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn visible_for_adv_hidden_ui_shows_none() {
        for in_backlog in [false, true] {
            for in_choice in [false, true] {
                for has_active_text in [false, true] {
                    for narration in [false, true] {
                        assert_eq!(
                            Visible::for_adv(
                                GameMode::Story,
                                false,
                                in_backlog,
                                in_choice,
                                has_active_text,
                                narration,
                            ),
                            Visible::NONE
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn with_hover_sets_focus_on_hit_slot_only_and_leaves_others_normal() {
        let set = synthetic_button_set();

        // 1) 无鼠标位置或未命中 → 全部 Normal
        let none_states = ButtonStates::with_hover(&set, Visible::TALK_BAR, None);
        for icon in group_icons(Group::A) {
            assert_eq!(none_states.get(Group::A, icon), State::Normal);
        }
        let miss_states = ButtonStates::with_hover(&set, Visible::TALK_BAR, Some((10.0, 10.0)));
        for icon in group_icons(Group::A) {
            assert_eq!(miss_states.get(Group::A, icon), State::Normal);
        }

        // 2) A 组悬停 Auto (534..574, 357..380) → 只有 Auto 为 Focus
        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let a_hover = ButtonStates::with_hover(&set, vis_a, Some((550.0, 368.0)));
        assert_eq!(a_hover.get(Group::A, Icon::Auto), State::Focus);
        assert_eq!(a_hover.get(Group::A, Icon::Toggle), State::Normal);
        assert_eq!(a_hover.get(Group::A, Icon::Close), State::Normal);
        let plan_a = ButtonPlan::build(&set, &a_hover, vis_a);
        assert_eq!(plan_a.find(Group::A, Icon::Auto).unwrap().id, 5);
        assert_eq!(plan_a.find(Group::A, Icon::Close).unwrap().id, 3);

        // 3) B 组悬停 Close (538..561, 395..418) → 只有 B 组 Close 为 Focus (id=17)
        let vis_b = Visible::for_adv(GameMode::Story, true, false, false, true, true);
        let b_hover = ButtonStates::with_hover(&set, vis_b, Some((545.0, 405.0)));
        assert_eq!(b_hover.get(Group::B, Icon::Close), State::Focus);
        assert_eq!(b_hover.get(Group::B, Icon::Toggle), State::Normal);
        assert_eq!(b_hover.get(Group::B, Icon::Auto), State::Normal);
        let plan_b = ButtonPlan::build(&set, &b_hover, vis_b);
        assert_eq!(plan_b.find(Group::B, Icon::Close).unwrap().id, 17);
        assert_eq!(plan_b.find(Group::B, Icon::Auto).unwrap().id, 11);

        // 4) 不可见组即使鼠标落在其坐标上也不得进入 Focus
        let hidden_hover = ButtonStates::with_hover(&set, Visible::NONE, Some((550.0, 368.0)));
        assert_eq!(hidden_hover.get(Group::A, Icon::Auto), State::Normal);
    }

    /// ★ **决策**：悬停是 normal+f **叠画**，不是 f 替换 normal（docs/290）。
    ///
    /// 原版正常悬停时两张同时 Show（docs/93 §3.2）；命中只认最上层 f，
    /// `find` 也报 f。变异靶子：删掉 build_adv 的叠画分支 → normal 底层消失。
    #[test]
    fn hover_overlays_focus_on_top_of_normal() {
        let set = synthetic_button_set();
        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let hover = ButtonStates::with_hover(&set, vis_a, Some((550.0, 368.0)));
        let plan = ButtonPlan::build(&set, &hover, vis_a);
        let normal = plan
            .find_state(Group::A, Icon::Auto, State::Normal)
            .expect("悬停时 normal 底层必须还在");
        assert_eq!(normal.id, 1);
        let focus = plan
            .find_state(Group::A, Icon::Auto, State::Focus)
            .expect("悬停时 f 必须在");
        assert_eq!(focus.id, 5);
        assert!(focus.priority > normal.priority, "f 压在 normal 之上");
        assert_eq!(plan.find(Group::A, Icon::Auto).unwrap().id, 5, "find 报最上层");
        let hit = hit_test(&plan, 550.0, 368.0).expect("Auto 应可命中");
        assert_eq!(hit.id, 5, "命中认 f，不报 normal 下标");
        // 非悬停槽不叠画：Close 只有一张。
        assert_eq!(
            plan.sprites
                .iter()
                .filter(|s| s.group == Group::A && s.icon == Icon::Close)
                .count(),
            1
        );
    }

    /// ★ **决策**：`Auto` 开 = `normal` + `l` 动画层；`Auto` 关 = 只有 `normal`。
    ///
    /// # 这条钉住哪个决策
    ///
    /// 玩家报告「自动播放的按钮，显示状态不对啊……他不是变成红色的」。
    /// 旧实现把「开」写成 [`State::Focus`]（= 画 `f` 图），而原版开 Auto 时
    /// `flags = 8`（`0x004247EC`）：**常态图不变**，只是多画一层 `l` 动画
    /// （`docs/93` §3.2 矩阵：非悬停 ⇒ `l = (flags & 8) ? 显示 : 0`）。
    ///
    /// 变异靶子：
    /// * 把 `apply_auto` 改回 `State::Focus` → 「状态是 Normal」这两条红；
    /// * 把 `auto_loop` 恒置 `false` → 「`l` 可见」这两条红。
    #[test]
    fn auto_on_is_normal_plus_loop_layer_and_off_is_normal_only() {
        let mut states = ButtonStates::all_normal();
        assert_eq!(states.get(Group::A, Icon::Auto), State::Normal);
        assert_eq!(states.get(Group::B, Icon::Auto), State::Normal);
        assert!(!states.auto_loop_visible(Group::A), "关着的时候没有 l 层");
        assert!(!states.auto_loop_visible(Group::B), "关着的时候没有 l 层");

        // `flags[1] = 8`：常态图 + l 层，**不是** f 图。
        states.apply_auto(true);
        assert_eq!(
            states.get(Group::A, Icon::Auto),
            State::Normal,
            "Auto 开启时画的仍是常态图（f 只在悬停时出现）"
        );
        assert_eq!(states.get(Group::B, Icon::Auto), State::Normal);
        assert!(states.auto_loop_visible(Group::A), "A 组开 → 画 l 层");
        assert!(states.auto_loop_visible(Group::B), "B 组开 → 画 l 层");
        // 别的槽一位都不许动（`flags` 是**逐槽**的）。
        assert_eq!(states.get(Group::A, Icon::Close), State::Normal);
        assert_eq!(states.get(Group::A, Icon::Toggle), State::Normal);
        assert!(!states.auto_loop_visible(Group::C), "C 组没有 Auto 槽，也就没有 l 层");

        // `flags[1] = 0`：回到只有常态图。
        states.apply_auto(false);
        assert_eq!(states.get(Group::A, Icon::Auto), State::Normal);
        assert_eq!(states.get(Group::B, Icon::Auto), State::Normal);
        assert!(!states.auto_loop_visible(Group::A), "关掉后 l 层必须消失");
        assert!(!states.auto_loop_visible(Group::B));
    }

    /// ★ **决策**：悬停到 `Auto` 上 ⇒ 切 `f` 图、`l` 层隐藏；移开 ⇒ `f` 消失、
    /// `l` 层恢复。
    ///
    /// 依据 `docs/93` §3.2：悬停分支只认 `flags & 0x02`（`0x00402277`），
    /// 而 Auto 开时写的是 `8` ⇒ 悬停时 `l` 必隐藏、改显 `f`；
    /// 原文还补了一句「鼠标移开后恢复播放 `.tan` 动画」。
    ///
    /// 这条同时钉住「别让两套机制打架」：悬停是**叠加**在 base 上的
    /// （[`ButtonStates::with_hover_from`]），既不能把 base 的 `l` 位抹掉，
    /// 也不能让 `l` 和 `f` 同帧都画出来。
    #[test]
    fn hovering_auto_switches_to_focus_and_hides_the_loop_layer() {
        let set = synthetic_button_set();
        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let mut base = ButtonStates::all_normal();
        base.apply_auto(true);
        assert!(base.auto_loop_visible(Group::A), "前置：开着的时候 l 在播");

        // A 组 Auto 的矩形是 (534,357) 40×23，取中心 (554,368.5) 悬停。
        let hovered = ButtonStates::with_hover_from(&set, vis_a, Some((554.0, 368.5)), base);
        assert_eq!(
            hovered.get(Group::A, Icon::Auto),
            State::Focus,
            "悬停时必须切到 f 图"
        );
        assert!(
            !hovered.auto_loop_visible(Group::A),
            "悬停时 l 层必须被 Show(0) 隐藏（悬停分支只认 flags & 0x02）"
        );

        // 鼠标移开（不给坐标 = 没悬停）：回到「常态图 + l 层」。
        let moved_away = ButtonStates::with_hover_from(&set, vis_a, None, base);
        assert_eq!(moved_away.get(Group::A, Icon::Auto), State::Normal);
        assert!(
            moved_away.auto_loop_visible(Group::A),
            "移开后必须恢复播放 .tan（docs/93 §3.2 原文）"
        );

        // 悬停/离开都是逐帧重算的：同一份 base 反复叠加不许「漏掉」l 位。
        for _ in 0..3 {
            let h = ButtonStates::with_hover_from(&set, vis_a, Some((554.0, 368.5)), base);
            let u = ButtonStates::with_hover_from(&set, vis_a, None, base);
            assert!(!h.auto_loop_visible(Group::A));
            assert!(u.auto_loop_visible(Group::A), "反复悬停/移开之后 l 位仍在");
        }
    }

    /// ★ **决策**：悬停在**别的**按钮上不许打断 `l` 动画。
    ///
    /// 玩家最容易看到的一种错：「鼠标移到 ✕ 上，Auto 突然不闪了」。
    /// 原版 `flags` 是逐槽的，悬停别处写的是别处的 `+0x38`，
    /// 与 Auto 的 `flags & 8` 无关（`docs/93` §3.2）。
    #[test]
    fn hovering_another_button_keeps_the_auto_loop_layer_running() {
        let set = synthetic_button_set();
        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let mut base = ButtonStates::all_normal();
        base.apply_auto(true);

        // A 组 ✕ 的矩形是 (597,357) 23×23，取中心 (608.5, 368.5)。
        let on_close = ButtonStates::with_hover_from(&set, vis_a, Some((608.5, 368.5)), base);
        assert_eq!(on_close.get(Group::A, Icon::Close), State::Focus);
        assert_eq!(
            on_close.get(Group::A, Icon::Auto),
            State::Normal,
            "悬停别处不改 Auto 的常态图"
        );
        assert!(
            on_close.auto_loop_visible(Group::A),
            "悬停 ✕ 不该把 Auto 的 l 动画停掉"
        );

        // 关掉 Auto 之后，悬停别处也不能凭空冒出 l 层。
        let mut off = ButtonStates::all_normal();
        off.apply_auto(false);
        let off_hover = ButtonStates::with_hover_from(&set, vis_a, Some((608.5, 368.5)), off);
        assert!(!off_hover.auto_loop_visible(Group::A));
    }

    /// `l` 层的下标来自 `Adv.tbl`：A 组 `8`、B 组 `18`，且这两条真的是 `.tan`。
    ///
    /// # 这条钉住什么
    ///
    /// `docs/93` §4.3 的机器码给了「`+0x50` 取 `base + 8`」，而**具体是哪两个
    /// 下标**必须与真实表对上 —— 写错一位就会给 Auto 挂上翻页光标或 ✕ 的动画。
    /// 所以这里既查 [`auto_loop_layer_id`]，也查 `ButtonSet::load_default` 从表里
    /// 读出来的资源名（`pabtn03l.tan` / `pabtn13l.tan`），而不是相信任何常量。
    ///
    /// 数据目录不存在时静默跳过（与其他 `real()` 测试同一约定）。
    #[test]
    fn auto_loop_layer_ids_point_at_the_real_l_tan_in_the_table() {
        assert_eq!(auto_loop_layer_id(Group::A), Some(8));
        assert_eq!(auto_loop_layer_id(Group::B), Some(18));
        assert_eq!(auto_loop_layer_id(Group::C), None, "C 组没有 Auto 槽");

        let Some((_, set)) = real() else {
            println!("跳过：找不到 Adv.tbl 所在的数据目录");
            return;
        };
        for (group, want) in [
            (Group::A, "pabtn03l.tan"),
            (Group::B, "pabtn13l.tan"),
        ] {
            let id = auto_loop_layer_id(group).expect("A/B 组都有 l 层下标");
            let got = set
                .resource_of(id)
                .unwrap_or_else(|| panic!("Adv.tbl 里应有下标 {id}"));
            assert_eq!(
                got, want,
                "{group:?} 组的 Auto l 层下标 {id} 在表里应当叫 {want}"
            );
            assert!(got.ends_with(".tan"), "{want} 必须是 TAN 动画，不是静态 T32");
            // `l` 层不走 `ButtonSet::assets`（那里只收 `T32 ` 头），必须记在 skipped ——
            // 否则「加载了但没画」这件事会被静默吞掉。
            assert!(
                set.get(id).is_none(),
                "下标 {id} 是 .tan，不该被当成 T32 载入"
            );
            assert!(
                set.skipped().iter().any(|s| s.id == id),
                "下标 {id} 必须出现在 skipped 里（可诊断性）"
            );
            // 而「Auto 的常态图」是另一个下标，两者不许混。
            let normal = slot_def(group, Icon::Auto).expect("Auto 槽必须有定义");
            assert_ne!(
                normal.id(State::Normal),
                Some(id),
                "l 层下标不能等于 Auto 的常态图下标"
            );
        }
    }

    #[test]
    fn disabled_close_uses_b_texture_and_ignores_clicks() {
        let set = synthetic_button_set();
        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let mut base = ButtonStates::all_normal();
        base.apply_rat_busy(true);
        assert_eq!(base.get(Group::A, Icon::Close), State::Disabled);
        assert_eq!(base.get(Group::B, Icon::Close), State::Disabled);

        let plan = ButtonPlan::build(&set, &base, vis_a);
        let close_sprite = plan.find(Group::A, Icon::Close).unwrap();
        assert_eq!(close_sprite.id, 9, "Close 禁用态必须映射到 b 贴图 id=9");
        assert_eq!(close_sprite.state, State::Disabled);

        // 命中测试跳过禁用槽位且不吞点击
        assert!(hit_test(&plan, 608.0, 368.0).is_none());
        // 悬停也不能把 Disabled 改成 Focus
        let hovered = ButtonStates::with_hover_from(&set, vis_a, Some((608.0, 368.0)), base);
        assert_eq!(hovered.get(Group::A, Icon::Close), State::Disabled);

        // 解除 rat_busy 后恢复 Normal
        base.apply_rat_busy(false);
        assert_eq!(base.get(Group::A, Icon::Close), State::Normal);
        assert_eq!(base.get(Group::B, Icon::Close), State::Normal);
    }

    #[test]
    fn page_cursor_slot_shown_and_hit_when_enabled() {
        let mut set = synthetic_button_set();
        for (id, res, pos_x, pos_y) in [
            (0, "pabtn00.t32", 500, 440),
            (4, "pabtn00f.t32", 500, 440),
            (10, "pabtn10.t32", 500, 440),
            (14, "pabtn10f.t32", 500, 440),
        ] {
            set.assets.insert(
                id,
                ButtonAsset {
                    id,
                    resource: res.to_string(),
                    header: fmt_image::Header {
                        kind: fmt_image::ImageKind::T32,
                        width: 24,
                        height: 24,
                        parts: 1,
                        table_offset: 0x20,
                        bytes_per_pixel: 4,
                        color_bits: None,
                        reserved: 0,
                        status: 0,
                        priority: 4384,
                        pos_x,
                        pos_y,
                    },
                },
            );
        }

        let vis_a = Visible::for_adv(GameMode::Story, true, false, false, true, false);
        let base = ButtonStates::all_normal();
        let plan_off = ButtonPlan::build_adv(&set, &base, vis_a, false);
        assert!(plan_off.find(Group::A, Icon::PageCursor).is_none());

        let hovered = ButtonStates::with_hover_adv(&set, vis_a, true, Some((510.0, 450.0)), base);
        assert_eq!(hovered.get(Group::A, Icon::PageCursor), State::Focus);
        let plan_on = ButtonPlan::build_adv(&set, &hovered, vis_a, true);
        let cursor_sprite = plan_on.find(Group::A, Icon::PageCursor).unwrap();
        assert_eq!(cursor_sprite.id, 4);

        let hit = hit_test(&plan_on, 510.0, 450.0).expect("PageCursor 应可命中");
        assert_eq!(hit.group, Group::A);
        assert_eq!(hit.icon, Icon::PageCursor);
        assert_eq!(hit.id, 4);
    }

    /// docs/154：`load_surface`（调试预览用的解码入口）走进程级解码 LRU。
    /// 注入独立缓存验证：同一按钮第二次命中同一 `Arc`、miss 不增、字节账目正确。
    #[test]
    fn real_load_surface_hits_decode_cache_and_returns_shared_arc() {
        let Some((assets, set)) = real() else { return };
        let name = set.get(1).expect("下标 1 的按钮应能载入").resource.clone();
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = load_surface_in(&mut cache, &assets, &name).expect("按钮贴图应能解码");
        let s1 = cache.stats();
        let b = load_surface_in(&mut cache, &assets, &name).expect("again");
        let s2 = cache.stats();
        assert!(
            std::sync::Arc::ptr_eq(&a, &b),
            "{name} 第二次必须命中缓存（同一个 Arc，不再 read+decode）"
        );
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        assert_stats_unchanged(&s1, &s2);
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!(s1.bytes, a.pixels.len(), "缓存字节 = RGBA 像素字节数");
        assert_eq!((a.width, a.height), (set.get(1).unwrap().header.width, set.get(1).unwrap().header.height));
    }

    /// 同一按钮第二次加载：`misses` 不变、`hits` +1、条数不变。
    fn assert_stats_unchanged(
        before: &crate::tex_cache::CacheStats,
        after: &crate::tex_cache::CacheStats,
    ) {
        assert_eq!(after.misses, before.misses, "第二次不得再 miss");
        assert_eq!(after.entries, before.entries, "条数不变");
        assert_eq!(after.bytes, before.bytes, "字节账目不变");
    }
}
