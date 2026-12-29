//! 行为证据审计 —— 用户原话：**「以后是不是都得靠我来发现这种问题然后才告诉你啊」**。
//!
//! # 这个文件为什么存在
//!
//! 已经发生过的两次事故，根因是同一个：
//!
//! | # | 事故 | 代码里曾经的写法 | 真实情况 |
//! |---|---|---|---|
//! | 1 | Esc | 直接实现成「退出程序」 | 原版是**四级级联**（`0x423C02`）：关 backlog → 开 UI → 关自动 → 进菜单 |
//! | 2 | 右键 | `MouseButton::Right => Some(InputEvent::Cancel)` | 原版 ADV 里右键**什么都不做**（`docs/63`） |
//!
//! 两次都不是「实现能力不够」，而是**「没查清就动手」**（`docs/01` §事故序列表）。
//! 而且两次都是**用户玩的时候发现的** —— 这就是他问「是不是以后都得靠我来发现」的原因。
//!
//! 单靠人盯着不行：`docs/58:288` 与 `docs/59:517` 早就把「右键 → Cancel 未验证」
//! 记在未确认清单里了 —— **记了，但没拦住**。所以要把「证据」变成**可执行的断言**。
//!
//! # 这个文件在管什么
//!
//! 它回答一个机械问题：**代码里每一个玩家可见的行为，在 `docs/` 里有没有证据？**
//!
//! 三件事，缺一不可：
//!
//! 1. **台账**（[`BEHAVIORS`]）：每条行为都标 `MachineCode` / `Resource` / `Unverified`。
//!    标 `Unverified` 不是罪 —— **有理由地空着，比编一个证据好**。
//!    标错才是罪：把没有证据的东西标成有证据。
//! 2. **校验**（[`evidence_citations_are_real`]）：`docs/<文件>:<行>` 必须真的存在，
//!    而且**那一行必须真的提到你宣称的地址/资源**。这一条专治「行号漂移」——
//!    文档一改、代码一挪，行号就全错了，而错的行号看起来和没漂移的一模一样。
//! 3. **扫描**（[`scanned_sites_are_all_registered`]）：台账只有人想得起来的时候才全。
//!    扫描器从**源码**里把键鼠映射全部找出来，台账里没有就是红。
//!    这条才是「以后不用靠用户发现」的真正机制 —— 新加一个键位映射，CI 立刻红。
//!
//! # 为什么 `Unverified` 必须写 ≥ 40 字理由
//!
//! 一句话就能写「TODO」「未确认」，那等于没写。40 字逼你说清**卡在哪**：
//! 是没查到？文档没有？还是查了但结论矛盾？下一个人才知道从哪继续。
//!
//! # 已知限制（写在前面，不装）
//!
//! * 这是**静态**审计：它保证「行为有登记、登记的证据是真的」，
//!   不保证运行期行为真的和证据一致。运行期由各模式的单元测试管。
//! * 扫描器只看得到**字面量形态**的映射（`KeyCode::X` / `MouseButton::X` /
//!   `InputEvent::X` / `WindowEvent::X`）。用变量中转的映射它看不到。
//!   这条由 [`scan_is_not_blind`] 用「命中的文件数与符号下界」压着，
//!   防止扫描器坏掉之后一片绿。
//! * 它**不判断证据本身对不对**。把一句「这是编造的」当成「已确认」引用，
//!   它只能靠 [`doc_cross_validation`] 抓到一部分，人力审阅仍然不可替代。
//! # 已知盲点（按优先级）
//!
//! ## 1. `RepeatKey` 家族不在扫描器白名单里
//!
//! `crates/rt-gfx/src/repeat.rs` 的 `RepeatKey` 是**键位映射枚举**
//! （`PageUp`/`PageDown` 各对应一个 VK），但 `INPUT_FAMILIES` 只认
//! `KeyCode`/`MouseButton`/`WindowEvent`/`InputEvent`，所以扫不到它。
//!
//! 后果：**将来有人给 `RepeatKey` 加第三个变体（比如 `Left`），
//! 不会被任何测试拦下。** 而 `repeat.rs` 里那条
//! `only_page_keys_can_repeat` 只守住「不能有方向键」，
//! 守不住「加了必须有证据」。
//!
//! 修法：把 `RepeatKey` 加进 `INPUT_FAMILIES`，然后给现有两个变体
//! 在 `BEHAVIORS` 里登记（证据指向 `docs/75` §0：
//! 「只有 PageUp / PageDown 走这套」）。预计新增 2 条台账 + 改 1 个常量。
//!
//! 注：`window.rs:517/518/534/535` 那四处接线**已经登记**在 `BEHAVIORS`里了，
//! 盲点只在 `repeat.rs` 自己那两个变体的**定义处**。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// 数据结构
// ---------------------------------------------------------------------------

/// 一条证据。**宁可空着（[`Evidence::Unverified`]），也不猜测。**
#[derive(Debug, Clone, Copy)]
pub enum Evidence {
    /// 有**机器码**证据：反汇编地址 + 它出现在哪份文档的哪一行。
    MachineCode {
        /// 文档文件名（含 `.md`），对应 `docs/` 下。
        doc: &'static str,
        /// 1 基行号。
        line: u32,
        /// 地址串（`0x423C02` / `sub_42B9F0`）。**必须真的出现在 `doc:line` 上。**
        addr: &'static str,
    },
    /// 有**资源/数据**证据：这张表/这个资源里本来就有它。
    Resource {
        /// 文档文件名（含 `.md`）。
        doc: &'static str,
        /// 1 基行号。
        line: u32,
    },
    /// **没有证据**，或证据不足以支撑当前实现。
    ///
    /// 这不是失败，**如实记录**才是正确姿势。理由见模块文档。
    Unverified {
        /// 卡在哪。**必须 ≥ [`MIN_UNVERIFIED_REASON_LEN`] 字**。
        reason: &'static str,
    },
}

impl Evidence {
    /// 报告里用的短标签。
    const fn tag(self) -> &'static str {
        match self {
            Self::MachineCode { .. } => "机器码",
            Self::Resource { .. } => "资源",
            Self::Unverified { .. } => "★未验证",
        }
    }

    /// 有没有证据。`Unverified` ⇒ `false`。
    const fn proven(self) -> bool {
        !matches!(self, Self::Unverified { .. })
    }
}

/// 一条玩家可见的行为。
#[derive(Debug, Clone, Copy)]
pub struct Behavior {
    /// 代码位置，`文件:行`。**必须真的存在这个文件、真的有这一行。**
    location: &'static str,
    /// 这个行为是什么（一句话，玩家视角）。
    what: &'static str,
    /// 证据。
    evidence: Evidence,
}

/// `Unverified` 的理由最短长度。
///
/// 见模块文档「为什么 `Unverified` 必须写 ≥ 40 字理由」。
pub const MIN_UNVERIFIED_REASON_LEN: usize = 40;

// ---------------------------------------------------------------------------
// 台账：键鼠行为
// ---------------------------------------------------------------------------

/// 键鼠行为的台账。
///
/// 排列顺序：先底层（物理输入 → `InputEvent`），再各模式的消费者。
/// 扫描器能找出来的每一处 `家族::名字`（`scanned_sites_are_all_registered` 守着），
/// 要么在这里登记，要么在 [`NON_BEHAVIOR_SITES`] 里说明它为什么不是行为。
pub const BEHAVIORS: &[Behavior] = &[
    // ---- 2026-12-11 选项框方向键归一化补登记 ----
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7413",
        what: "选项框里 `Left`→`Up`、`Right`→`Down` 归一化：四个方向键都能移动高亮光标",
        evidence: Evidence::Unverified {
            reason: "归一化本身（Left 等价 Up、Right 等价 Down）尚未在机器码里逐条核对；\
                     方向键移动光标这一行为本身见 docs/31-输入映射.md 的选项框方向键条目，\
                     但「左右键也生效」这一条只在本轮台账收口时补登记，证据未落实。",
        },
    },
    // ---- 2026-12-11 Backlog C 组按钮状态补登记 ----
    // ---- 2026-12-10 右键 PointerCancel 改造时补登记 ----
    //
    // 这 4 条是「同一行为、两个扫描行」的补登记：原有条目落在 `if matches!`
    // 那一行，扫描器同时也认 `return ...` 那一行，两边都要有。
    Behavior {
        location: "crates/rt-gfx/src/input.rs:601",
        what: "Ctrl 按住态的**事件构造行**（`SkipHeld(state == Pressed)`）：按下发 true、松开发 false，与原版 `GetAsyncKeyState` 轮询等价",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 160,
            addr: "Ctrl",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:644",
        what: "PageUp 的**键判定行**：只认 `PageUp`，映射成 `BacklogPrev`（KEYDOWN 唯一出口，两个边沿都发是误读 `docs/74`）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 149,
            addr: "PageUp",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5616",
        what: "ADV 分派：`PointerCancel` → `handle_pointer_cancel()`，照 `sub_423E30` 级联（① Backlog → 退出；② 状态5..8 → 切 UI 显隐）",
        evidence: Evidence::MachineCode {
            doc: "63-鼠标右键语义.md",
            line: 726,
            addr: "sub_423E30",
        },
    },
    // =====================================================================
    // 一、物理键 → InputEvent（`crates/rt-gfx/src/input.rs`）
    // =====================================================================
    Behavior {
        location: "crates/rt-gfx/src/input.rs:600",
        what: "Ctrl（左右任一，按住）→ InputEvent::SkipHeld(true)",
        evidence: Evidence::MachineCode { doc: "31-输入映射.md", line: 160, addr: "Ctrl" },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:714",
        what: "Ctrl 松开 → InputEvent::SkipHeld(false)",
        evidence: Evidence::MachineCode { doc: "31-输入映射.md", line: 160, addr: "Ctrl" },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:694",
        what: "方向键 ↑ → InputEvent::Up",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 153,
            addr: "0x423BBD",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:695",
        what: "方向键 ↓ → InputEvent::Down",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 154,
            addr: "0x423B9C",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:696",
        what: "方向键 ← → InputEvent::Left",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 153,
            addr: "0x423BBD",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:697",
        what: "方向键 → → InputEvent::Right",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 154,
            addr: "0x423B9C",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:711",
        what: "回车 / 小键盘回车 → InputEvent::Confirm",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 146,
            addr: "0x423AE2",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:714",
        // `docs/70` 把门控查清了：空格在 `[+0x130]` 为 5/6/8 时走二级 VK 表
        // （`0x423A47` → `0x423A01`），为 7 时走 `0x4239FC` 的**专属空格分支**，
        // 两条都调 `0x42B010`。
        //
        // ⚠ **有证据的是「空格调 0x42B010 翻转 [0xF148]」，不是「这就叫隐藏/显示 UI」。**
        // `[0xF148]` 对应屏幕上什么元素仍是 `docs/70:216` 的 U1（未确认），
        // 所以 `ToggleUi` 这个**事件名**是移植侧取的。
        // 事件名与语义分开登记：语义那条在 adv 的 `ToggleUi` 消费者那里（未验证）。
        what: "空格 → InputEvent::ToggleUi（事件名是移植侧取的：原版只证明它调 0x42B010 翻转 [0xF148]）",
        evidence: Evidence::MachineCode {
            doc: "71-空格键复核.md",
            line: 314,
            addr: "0x42B010",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:718",
        what: "A → InputEvent::ToggleAuto（自动播页开关）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 158,
            addr: "0x423BD9",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:639",
        what: "PageUp → InputEvent::BacklogPrev（开 backlog / 上一条）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 149,
            addr: "0x423A4D",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:639",
        what: "PageDown → InputEvent::BacklogNext（backlog 下一条）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 151,
            addr: "sub_425A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5739",
        what: "ADV 消费 `BacklogNext`：Backlog 内向下翻一条（`sub_425A70` 消费侧）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 151,
            addr: "sub_425A70",
        },
    },
    // ---- 2026-12-14 Backlog 回跳（**enhancement，原版没有**）----
    //
    // 原版 Backlog 是只读历史：`0x425BA0` 打开后只有翻页（`sub_425970` / `sub_425A70`）
    // 与关闭（`0x425DA0`），没有任何「跳回」入口。下面 6 处是维护者新要的功能，
    // 所以**没有**也不可能有机码证据 —— 统一走 `Unverified` 并写明原因，
    // 不许借用 Backlog 那几条已有的地址冒充。
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6503",
        what: "回跳确认框：回车 = 按「是」（110），执行跳回（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能，原版无回跳：`0x425BA0` 打开后只有翻页与关闭两条路径，不存在「跳回某一句」的入口与确认框。此处复用 `pdscr04.rat`（`go_next`）作为临时美术，语义是「要跳过去吗」。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6504",
        what: "回跳确认框：Esc = 按「否」（111），什么都不改（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能，原版无回跳确认框。取消必须零副作用（不改快照、不改游标、不截断历史），这条由 `rewind::tests::cancel_changes_nothing` 与 `modes::adv::rewind_tests::cancel_changes_nothing_at_all` 钉住。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6510",
        what: "Backlog 内鼠标单击某一行 → 弹回跳确认框（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能。单击命中用 `backlog::row_at`（行矩形 `x=92, y=36+24k`，该几何本身来自原版 `0x422E37..0x422E85`，但「点了要跳回」是新增语义）。页面已被淘汰时**不弹框**——弹一个只能点「否」的框是骗玩家。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6602",
        what: "回跳选中行上移（↑），不推进台词（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能。原版 Backlog 里 ↑ 不参与选行；此处占用它做选中移动，`PageUp`/`PageDown` 仍保持原版翻页语义（`sub_425970` / `sub_425A70`），由 `keyboard_moves_selection_and_keeps_paging_keys` 钉住。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6609",
        what: "回跳选中行下移（↓），不推进台词（enhancement）",
        evidence: Evidence::Unverified {
            reason: "同 ↑：新增的选行语义，边界由 `rewind::tests::selection_moves_stop_at_edges` 钉住。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6614",
        what: "回跳：回车 = 对当前选中行弹确认框（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能。回车是鼠标单击的键盘等价路径，两条路径走同一个 `open_rewind_dialog`，避免「鼠标能、键盘不能」的半套实现。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6493",
        what: "回跳确认框：鼠标只认弹窗自己的按钮矩形（110/111），点框外不生效（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能。原版 `0x4845` 是引擎做完命中测试之后才发的消息，弹窗本身不处理原始坐标；我方没有那一层引擎，所以在这里显式只认自己的按钮矩形，点框外不许穿透到底下的 Backlog 选行。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6500",
        what: "回跳确认框：指针移动只更新按钮悬停焦点，不吞掉其它语义（enhancement）",
        evidence: Evidence::Unverified {
            reason: "新增功能（enhancement）。悬停高亮对应原版的 `%sf` 变体切换，但那套属于 Backlog/菜单按钮；回跳框是新增 UI，悬停语义按同仓 MenuScene 的既有做法对齐。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:728",
        what: "Esc → InputEvent::Cancel（Esc 本身只发 Cancel，不在这一层决定退出）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 159,
            addr: "0x423C02",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:732",
        what: "W / S / D 故意不映射（落到 `_ => None`），与原版一致",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 179,
            addr: "不认",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:732",
        what: "Backspace 故意不映射（落到 `_ => None`），与原版一致",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 180,
            addr: "不认",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:899",
        what: "button_to_input（单条原始消息）：鼠标左键按下（视口内）→ PointerDown{x,y}；Click 合成由 MouseButtonTracker 负责",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:995",
        what: "MouseButtonTracker：左键松开若曾记录按下点 → 先发 PointerUp 再补发 Click{x:按下点}（供其余界面；地图闸门丢弃合成 Click）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        // ⚠ 2026-12-10 右键语义改写（`ToggleUi` → 独立的 `PointerCancel`）。
        //
        // 台账按设计对着 **HEAD** 跑（见文件头的「仓储扫描基础设施」），所以
        // `location` 仍然是改造前的行号。**提交时必须重排一遍**：
        //   · `crates/rt-gfx/src/input.rs` 的 `location`（`BEHAVIORS` +
        //     `PAGE_KEY_EDGE_SITES`）全部因枚举 / 文档加长而下移；
        //   · `apps/desktop/src/modes/adv/mod.rs` 的条目因新增
        //     `set_auto_off` / `handle_pointer_cancel` 而下移；
        //   · 另需**新增**一条台账，记 ADV 侧的消费分支
        //     （`handle()` 里的 `InputEvent::PointerCancel => self.handle_pointer_cancel()`，
        //     改造后在工作区第 2410 行；扫描器要求它必须登记，
        //     否则 `scanned_sites_are_all_registered` 会红）。
        location: "crates/rt-gfx/src/input.rs:917",
        what: "鼠标右键按下 → InputEvent::PointerCancel（原版 `sub_423E30` 的按状态分派：\
               ① 状态 16(Backlog) → 退 Backlog；② 状态 5..8 且自动播页开着 → 只关自动；\
               ③ 否则切 UI 显隐。旧的 `ToggleUi` 映射跳过了 ①②，\
               于是 Backlog 里按右键会隐藏 UI 而不是返回）",
        // 这条曾经是 `MouseButton::Right => Some(InputEvent::Cancel)`（编造），
        // 随后一度改成 `None`（`docs/63` §2.5 只追了 `0x423D10` 单链而漏追 `CGMan::OnRButtonDown`），
        // 再后来改成 `ToggleUi`（实机观察只覆盖了常规对白那一个分支）。
        // 2026-12-10 用 `sub_423E30` 的伪 C + 汇编定案，完整分派见
        // `docs/63` §十；下面 `right_click_must_not_be_cancel` 仍守住不产出 Cancel。
        evidence: Evidence::MachineCode {
            doc: "63-鼠标右键语义.md",
            line: 766,
            addr: "0x423E30",
        },
    },

    // =====================================================================
    // 二、窗口事件 → InputEvent（`crates/rt-gfx/src/window.rs`）
    // =====================================================================
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1368",
        what: "F11 → 切换全屏",
        evidence: Evidence::Unverified {
            reason: "docs/31 的「原版不认的键」表（182-184 行）把 F1~F12 列为「无证据」，而 window.rs:749-751 自己也承认「原版根本没有全屏键」。这是移植侧加的便利功能，属于 docs/01 的 C 类（表现层），但没有把差异写进任何文档。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1388",
        what: "Esc 的 `InputEvent::Cancel` 语义在窗口层被先判一次（注：与下一条 1324 是同一处判定，扫描器把 `semantic == InputEvent::Cancel` 这个比较表达式单独命中）",
        evidence: Evidence::Unverified {
            reason: "同 1324 那条：原版 Esc 一进消息循环就交给游戏层做四级级联（docs/31:313-330），没有「窗口层先判断要不要退出」这一道。1320 是这条判定的比较式，1324 是 `if` 体，二者构成同一个分叉点，都属移植侧设计、无逐模式逆向证据。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1422",
        what: "`WindowEvent::CloseRequested` → 关窗按钮（扫描器按 `WindowEvent` 家族命中；实际退出动作在 1356 行的 `dispatch(InputEvent::Quit)`）",
        evidence: Evidence::MachineCode {
            doc: "42-对白推进语义.md",
            line: 408,
            addr: "窗口",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1392",
        what: "Esc 的去向判定：`semantic == Cancel` 且物理键是 Escape 且 `exit_on_escape`",
        // 这条是窗口层的**分叉点**：满足就走 Quit（见下一条），不满足就把
        // Cancel 原样交给模式层（ADV 的四级级联在 `adv/mod.rs:1373`）。
        // 原版没有这个「窗口层先截一道」的结构，所以它整体是移植侧设计。
        evidence: Evidence::Unverified {
            reason: "原版的 Esc 一进消息循环就交给游戏层做四级级联（docs/31:313-330），没有「窗口层先判断要不要退出、否则再往下传」这一道。我们为了兼容「根菜单 Esc=退出」而加了它（docs/31:371），但这一层的确切边界没有任何逆向证据。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1392",
        what: "Esc 且 `exit_on_escape` 为真 → 再发一个 InputEvent::Quit",
        evidence: Evidence::Unverified {
            reason: "docs/31:371 只确认「Esc = 退出游戏」在标题/根菜单那一层成立，同一份文档 584-585 行又明确写「根层 sub_412290 之后做什么没继续跟」。exit_on_escape 默认 true 意味着没显式关掉它的模式一律 Esc=退出，这个默认值没有逐模式证据。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1389",
        what: "上面那条退出的键位限定：只认物理 Escape，不认右键",
        evidence: Evidence::Unverified {
            reason: "把「退出」限定在物理 Escape 上是移植侧的决定，目的是不让右键（参考 Cancel 语义）也触发退出。原版这一层在根菜单之后是什么，docs/31:584-585 明说没跟完，所以这个限定的边界没有文档依据。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1392",
        what: "发出 InputEvent::Quit 并请求退出事件循环",
        evidence: Evidence::Unverified {
            reason: "Quit 这个事件的产生条件全部依赖 exit_on_escape 的默认值，而该默认值本身缺乏逐模式证据（见同文件 1034 行那条）。原版「退出进程」的确切触发点没有被逆向出来，docs/31:584-585 是明确的自认缺口。",
        },
    },
    Behavior {
        // `ControlFlow::Poll` → `Wait` 之后必须补的：静止时没人请求重绘，
        // 窗口被盖住再露出来会保持空白。这条是**渲染正确性**，
        // 不是玩家输入，登记它是为了让扫描器有对应条目。
        location: "crates/rt-gfx/src/window.rs:1517",
        what: "窗口从被遮挡恢复（`Occluded(false)`）→ 请求重绘，避免空白",
        evidence: Evidence::Unverified {
            reason: "这是把事件循环从 Poll 改成 Wait 之后**必须补回来**的一条，属于移植侧的窗口管理，原版是 SDK 内部固定帧率循环、没有对应概念。它没有也不可能有逆向证据，登记它只是让扫描器有台账条目、让重绘路径被显式记录。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1424",
        what: "点窗口关闭按钮 → 走退出路径",
        evidence: Evidence::MachineCode {
            doc: "42-对白推进语义.md",
            line: 408,
            addr: "窗口",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1424",
        what: "关窗 → InputEvent::Quit（代码注释称这是唯一的无条件退出路径）",
        evidence: Evidence::MachineCode {
            doc: "42-对白推进语义.md",
            line: 408,
            addr: "窗口",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1428",
        what: "WindowEvent::KeyboardInput → 交给 `key_to_input` 翻译",
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 257,
            addr: "OnKeyDown",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1441",
        what: "WindowEvent::CursorMoved → 计算视口内坐标并入帧内移动合并器",
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 263,
            addr: "OnMouseMove",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1093",
        what: "光标在视口内（经帧内合并去重）→ InputEvent::PointerMove{x,y}（黑边上不发）",
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 263,
            addr: "OnMouseMove",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1455",
        what: "窗口：CursorEntered → 自绘指针模式下重新隐藏系统光标",
        evidence: Evidence::MachineCode {
            doc: "DSH-往来/005-DSH汇报-三Bug全部收口.md",
            line: 159,
            addr: "ShowCursor",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1463",
        what: "WindowEvent::CursorLeft → 清掉光标缓存坐标",
        evidence: Evidence::Unverified {
            reason: "清缓存是为了让「窗口刚建好就点」不发出假坐标 (0,0)，属于移植侧的防御性处理。原版里鼠标离开客户区的行为（是否有 WM_MOUSELEAVE 追踪）没有逆向过，docs/39 的虚表表也没有对应槽位。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1473",
        what: "WindowEvent::CursorLeft → 派发 InputEvent::PointerLeave 通知场景清除自绘指针位置",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1476",
        what: "WindowEvent::MouseInput → 交给 `button_to_input` 翻译",
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 260,
            addr: "OnLButtonDown",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1488",
        what: "WindowEvent::MouseWheel → 折算成行数",
        // 注意：这里与 `docs/31:181` 直接冲突。`docs/39` §8.1 说 doc31 的
        // 「不认滚轮」是**双重错误**，并给出真函数 `0x004048A0`。
        // 冲突本身由 `doc_cross_validation` 报出来，不藏。
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 1104,
            addr: "0x004048A0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1493",
        what: "滚动增量非零 → InputEvent::Wheel{delta}",
        evidence: Evidence::MachineCode {
            doc: "39-Iks基础层核对.md",
            line: 1104,
            addr: "0x004048A0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1497",
        what: "窗口尺寸变化 → 重算视口（等比缩放 + 黑边）",
        evidence: Evidence::Unverified {
            reason: "等比缩放与黑边策略是移植侧选的呈现方案。docs/01 把这类归到 C 类（表现层，允许现代化但必须记录差异），而仓库里没有任何文档写下「我们选择了等比缩放 + 黑边」这个决定及其与原版的差异。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1523",
        what: "重绘请求 → 走渲染（不是玩家输入，但在窗口事件表里）",
        evidence: Evidence::Unverified {
            reason: "重绘节流完全由 winit 的 RedrawRequested 驱动，原版是 SDK 内部的消息循环加固定帧率，两者机制不同，无法逐条对照。这里登记是让扫描器有对应条目，不代表需要逆向。",
        },
    },

    // =====================================================================
    // 二·B、按键重复（长按连翻）—— `crates/rt-gfx/src/repeat.rs` + window.rs 接线
    //
    // 原版**不用**键盘自带的自动重复，而是自己挂 Windows 一次性定时器链：
    // 首次 800ms，之后每 20ms 一次，靠 KEYUP 删定时器来停。
    // **只有 PageUp / PageDown 走这套，四个方向键没有重复定时器。**
    // 证据：`docs/75` §0/§1（`0x423DCE push 0x320` = 800ms、`0x425F77 push 0x14` = 20ms）。
    // =====================================================================
    Behavior {
        location: "crates/rt-gfx/src/window.rs:579",
        what: "长按连翻：`RepeatKey::PageUp` → 每次触发补发一个 InputEvent::BacklogPrev（上一条）",
        evidence: Evidence::MachineCode {
            doc: "75-按键重复定时器.md",
            line: 61,
            addr: "0x425970",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:580",
        what: "长按连翻：`RepeatKey::PageDown` → 每次触发补发一个 InputEvent::BacklogNext（下一条）",
        evidence: Evidence::MachineCode {
            doc: "75-按键重复定时器.md",
            line: 63,
            addr: "0x425A70",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:596",
        what: "只有物理 PageUp 会被喂给重复调度器（方向键**不**连发）",
        evidence: Evidence::MachineCode {
            doc: "75-按键重复定时器.md",
            line: 60,
            addr: "cmp  eax,0x21",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:597",
        what: "只有物理 PageDown 会被喂给重复调度器（方向键**不**连发）",
        evidence: Evidence::MachineCode {
            doc: "75-按键重复定时器.md",
            line: 62,
            addr: "cmp  eax,0x22",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1432",
        what: "窗口失焦（`Focused(false)`）→ 显式断掉按键重复链",
        // 原版靠「KEYUP 一定会来」断链；winit 不保证失焦时还收得到 KEYUP，
        // 所以这里必须显式断，否则切出去再回来会持续自动翻页。
        // 「失焦兜底断链」本身是移植侧补充，但**原版的 KEYUP 断链机制**有证据，
        // 我们只是换了一个等价触发点。
        evidence: Evidence::MachineCode {
            doc: "75-按键重复定时器.md",
            line: 179,
            addr: "Focused(false)",
        },
    },

    // =====================================================================
    // 三、ADV 模式（`apps/desktop/src/modes/adv/mod.rs`）
    // =====================================================================
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7496",
        what: "选项框：鼠标划过选项（PointerMove 命中 SEL_BAR1 矩形）→ 红条跟到该行；移开则消失（仅限鼠标设的红条，键盘设的保留）",
        evidence: Evidence::Resource {
            doc: "10-UI交互逻辑.md",
            line: 22,
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5473",
        what: "ADV：左键 Click → 先过 `handle_button_click` 按钮命中测试，未命中再推进一页",
        evidence: Evidence::MachineCode {
            doc: "92-CGMan按钮系统逆向.md",
            line: 319,
            addr: "0x0042D244",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5479",
        what: "ADV：Confirm → 跳过打字机或推进一页",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 146,
            addr: "0x423AE2",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5095",
        what: "ADV：handle 最前无条件记录 SkipHeld(held)（Ctrl 按住=快进，菜单/过场/参数窗/章节卡/影片在屏时也更新并在松开时复位；原版各层 Update 自己轮询 GetAsyncKeyState(17)）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 69,
            addr: "0x424970",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5484",
        what: "ADV：SkipHeld(held) → 按住 Ctrl 无条件解除 `\\Wait` 与阻塞性过渡并每帧推进一屏",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 63,
            addr: "0x41F5E0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5513",
        what: "ADV：ToggleAuto → 翻转 `auto_mode` 并重置自动播页计时器",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 261,
            addr: "0x00423BE9",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7170",
        what: "ADV：UI 隐藏（`!ui_visible`）或 Backlog 中按 `A` 不改写 `auto_mode`（`sub_426540` 守卫）",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 332,
            addr: "0x00426568",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:4990",
        what: "ADV：开启 `auto_mode` 且打字完成、UI 可见、无菜单/选项/过渡/停顿且语音播完后，按 `AutoSpeed`（300/1500/2500 ms）自动翻页",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 297,
            addr: "0x00424DC6",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5517",
        what: "ADV：ToggleUi → 翻转 `ui_visible`（同步隐藏/恢复文本框与 A/B/C 按钮栏，对应 `[adv+0xF148]` / `sub_42B010`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 197,
            addr: "sub_42B010",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:4918",
        what: "ADV：`transition_pending` 期间继续逐帧（过渡刚排队、`fade_running()` 还是 false 的那一帧）",
        evidence: Evidence::Unverified {
            reason: "原版没有「逐帧开关」这个概念：帧循环是 SDK 内部固定帧率的独立驱动（docs/39 §3.2 那 45 个 CD3DFrame 回调），不需要谁来「打开」。`transition_pending` 是移植侧为了在需求驱动的事件循环里不漏帧而引入的判据，属于 docs/01 §3.0 事故 7 的同一形状（「状态存在」≠「过程进行中」），没有也不可能有原版机器码。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:4929",
        what: "ADV：`\\Wait(t)` 停等期间脚本暂停 —— 用 `tick` 的 dt 累减 `wait_left`（原版是 `GetTickCount()+秒×1000` 的截止时刻）",
        // 证据支持的是「停顿按**毫秒时长**计时」，不是「必须用 dt 累减」。
        // 两者语义等价（都是「到点才继续」），但实现机制不同，见 `what` 里的括注。
        evidence: Evidence::MachineCode {
            doc: "64-VM指令逐条核实.md",
            line: 670,
            addr: "GetTickCount",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7094",
        what: "ADV：`\\Wait(t)` 停等期间**不吃回车**（玩家按键不跳过停顿）",
        // 这是**移植侧取舍**，不是复刻。原版只证明了 Ctrl 能加速（docs/64:674
        // 「完全不设截止时刻，直接返回 2 → 状态码 0 → 本帧照常推进」），
        // 普通回车能不能跳过没有任何机器码。
        evidence: Evidence::Unverified {
            reason: "docs/64:674 只证明「Ctrl 按住时完全不设截止时刻、本帧照常推进」，说明原版确实有「按键跳过停顿」的机制，但那是 Ctrl 专有的分支；普通回车是否也能跳过没有任何机器码证据。我们取「不能跳过」是保守取舍：猜错只让玩家多等一会儿，而猜「能跳过」若错了会让全库 771 次 `\\Wait` 的停顿全部失效。卡在 `sub_421D00` 的 `\\Wait` 分支有没有把 deadline 写进「可被按键清掉」的字段。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7883",
        what: "ADV：驱动层报 `Advance::Wait{ms}` → 置 `wait_left` 后**直接 return**，不设 `pending_page`（画面停在这一屏）",
        // 引的是 `docs/04` 的指令总表那一行（`\\Wait` / `\\wait` 共 644 + 140 次，
        // 语义「等待」）—— 它证明的是**这条指令就是停顿**。
        // 时长语义（`GetTickCount() + 秒×1000`）记在上面 `1823` 那条里，
        // 两条合起来才是完整的「停多久 + 停在哪一屏」。
        //
        // 「不设 `pending_page`」是移植侧的结构选择：原版没有 `pending_page`
        // 这个概念，那是我方用来暂存「下一屏该显示什么」的字段。
        evidence: Evidence::MachineCode {
            doc: "04-脚本与音频规格.md",
            line: 313,
            addr: "\\Wait",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7594",
        what: "ADV：`busy()` 决定「下一轮还要不要逐帧」—— 任一时间驱动状态（含 `auto_busy()` 与 `shot_pending`）在跑就得继续",
        evidence: Evidence::Unverified {
            reason: "`busy()` 是移植侧**发明**的判据函数，原版没有对应物：原版帧循环恒跑，不存在「这一帧该不该醒」的问题。它只在「事件循环可以从 Poll 改成 Wait」这个前提成立时才有意义，而那个前提本身就是性能改动的产物。函数文档自己承认这是一份手写 OR 清单、「加第 7 个时间驱动状态时又是一次会不会卡死的赌博」，而这份清单没有任何原版行为可以验证。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:3278",
        what: "ADV：`GA_SHOT_DIR` 截图请求后 `shot_pending` 保活至少 1 帧等待 `flush_shot` 落盘",
        evidence: Evidence::Unverified {
            reason: "GA_SHOT_DIR 是移植侧用于 GPU 帧缓冲读回验收的诊断能力，原版 Direct3D 帧循环恒速运行，不存在按需唤醒保活 1 帧落盘的概念；未设置 GA_SHOT_DIR 时该标志恒为 false。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:898",
        what: "ADV：每帧末尾（截图钩子之后）`anim.set(scene.busy())` —— 静止画面关掉逐帧重绘（`rt_gfx::AnimateHandle`）",
        evidence: Evidence::Unverified {
            reason: "原版帧循环是 SDK 内部固定帧率独立运行的（docs/39 §3.2 的 45 个 CD3DFrame 回调），不存在「关掉逐帧」这个开关。`docs/70` 能证明的只是「按键分派只在有消息时走到 `0x4239CF`」，并没有把帧循环本身改成事件驱动 —— 两者不是一个东西，不能拿来给这条当证据。这是纯移植侧的性能机制。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5081",
        what: "ADV：PointerMove（外层提前更新 `mouse_pos`，确保菜单开着时自绘指针不冻结）",
        evidence: Evidence::Unverified {
            reason: "原版菜单态会销毁 ADV 场景并切入独立菜单场景，各自驱动光标；本移植把菜单盖在 AdvScene 上一层，必须在 menu.handle 消费事件前先记录 mouse_pos 防止自绘指针冻结，属于移植侧窗口适配。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5084",
        what: "ADV：PointerLeave（外层同步清除 `mouse_pos`，确保菜单开着时离开客户区也不保留旧光标位置）",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5566",
        what: "ADV：PointerMove → 只更新指针位置；悬停换图已冻结（`hover` 恒 false）",
        // `docs/63` §4.8 把这条钉死了：原版 ADV 里指针恒为普通态。
        evidence: Evidence::MachineCode {
            doc: "63-鼠标右键语义.md",
            line: 584,
            addr: "悬停恒为普通态",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5587",
        what: "ADV：PointerLeave → 清除 `mouse_pos` 并重置指针悬停态",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5608",
        what: "ADV：Cancel → 进入 `handle_cancel` 四级级联",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 313,
            addr: "0x423C02",
        },
    },
    Behavior {
        // 2026-12-14 这条被改判了两次，最终结论记在这里，免得后人再翻错：
        //
        // ① 最初（机器码链条存在）实现成「上滚开 Backlog」。
        // ② 维护者说「还有滚动，为什么会触发？」，我们误读成「滚轮不该触发」，
        //    改成 ADV 里纯 no-op —— **这是过度反应**。
        // ③ 维护者澄清：「**滚轮照旧**；我说的是在滚轮滚动这个界面的时候，
        //    不触发**跳转的光标**」。于是恢复成「开/翻 Backlog」，
        //    另加约束：Wheel 分支只清 `hover_page`，**永不设置**悬停态
        //    （待点击态只能由 `PointerMove` 产生）。见 `docs/103`。
        //
        // 机器码那一半始终没变：`0x425BA0` 挂在滚轮消息表
        // （`.rdata 0x4D4640 → 0x42BA70 → sub_423970`，`0x4239AD call 0x425BA0`）；
        // `0x418180` 的三道闸门里 `[scene+0x31D8]`/`[scene+0x31D4]` 全 EXE 无写入点，
        // 只否掉了「共用滚动引擎」，**没有**否掉这张独立消息表。
        location: "apps/desktop/src/modes/adv/mod.rs:5711",
        what: "ADV：Wheel → 上滚打开或上翻 Backlog、下滚下翻；**不推进台词、不产生悬停/待点击态**",
        evidence: Evidence::MachineCode {
            doc: "re_map/03-stage2_diffs/S2-1b-ADV驱动与Backlog与输入分发.md",
            // 269 → 459：本批向该文档 §0.1 插入了收口内容，整节前移。
            // 这类漂移正是 evidence_citations_are_real 要抓的东西，不是噪音。
            line: 459,
            addr: "0x00418140",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5218",
        what: "ADV：\\movie 影片在屏时鼠标左键 Click → skippable 则 request_skip（原版 vtable[16] OnLButtonDown 0x413450，与 Esc 同一 skippable 门）",
        evidence: Evidence::MachineCode {
            doc: "124-Backlog整段点击高亮与影片左键跳过.md",
            line: 94,
            addr: "0x413450",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:1682",
        what: "标题/鉴赏影片在屏时鼠标左键 Click → skippable 则 request_skip（原版 vtable[16] OnLButtonDown 0x413450，与 Esc 同一 skippable 门）",
        evidence: Evidence::MachineCode {
            doc: "124-Backlog整段点击高亮与影片左键跳过.md",
            line: 94,
            addr: "0x413450",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5385",
        what: "ADV：章节卡在屏时 Confirm / Cancel / ToggleUi 交给卡片（`request_exit`），不落到 ADV 推进",
        evidence: Evidence::MachineCode {
            doc: "105-章节标题卡覆盖层.md",
            line: 160,
            addr: "0x40C550",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5386",
        what: "ADV：章节卡在屏时 Click 交给卡片（`request_exit`）",
        evidence: Evidence::MachineCode {
            doc: "105-章节标题卡覆盖层.md",
            line: 160,
            addr: "0x40C580",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5393",
        what: "ADV：章节卡在屏时 SkipHeld 继续记账（原版 Ctrl 由 `GetAsyncKeyState(17)` 每帧轮询）",
        evidence: Evidence::MachineCode {
            doc: "105-章节标题卡覆盖层.md",
            line: 26,
            addr: "0x40C2A0",
        },
    },    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5265",
        what: "ADV：eyecatch 在屏时 PointerMove 交给过场按钮管理器（命中已解禁按钮 → focus → 换 %sf 高亮 + 悬停音 0x484A；不穿透给 ADV）",
        evidence: Evidence::MachineCode {
            doc: "133-rat按钮焦点选中态通用修复-过场确认框.md",
            line: 57,
            addr: "0x62093E10",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5286",
        what: "ADV：eyecatch 在屏时 PointerLeave 清过场按钮焦点（回到常态；不穿透给 ADV）",
        evidence: Evidence::MachineCode {
            doc: "133-rat按钮焦点选中态通用修复-过场确认框.md",
            line: 58,
            addr: "0x62093A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:8317",
        what: "ADV：observe_host_pointer —— 叠层挂起期间把宿主的 PointerMove/Click 记进 ADV 的 mouse_pos（不派发、不翻页），恢复后自绘指针就在真实指针位置",
        evidence: Evidence::MachineCode {
            doc: "134-继续之后双箭头与回旧章末屏-根因与修复.md",
            line: 50,
            addr: "CD3DCursor::Render",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:8320",
        what: "ADV：observe_host_pointer —— 叠层挂起期间 PointerLeave 清 ADV 的 mouse_pos（恢复后不画在旧位置）",
        evidence: Evidence::MachineCode {
            doc: "134-继续之后双箭头与回旧章末屏-根因与修复.md",
            line: 50,
            addr: "CD3DCursor::Render",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5127",
        what: "ADV：舰内游走地图在屏（菜单未开）时 PointerMove 交给 MapScene 悬停（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5139",
        what: "ADV：地图在屏时合成的 Click 被丢弃（MapOutcome::None，不穿透 ADV）——同一次物理点击已由 PointerDown/PointerUp 分开处理（原版 WM_LBUTTONDOWN/WM_LBUTTONUP 两条独立消息）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5170",
        what: "ADV：舰内游走地图在屏时 SkipHeld 仍同步 skip_held 并返回（不穿透）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2056",
        what: "舰内游走：PointerMove → 命中房间按钮（鼠标悬停即焦点，换悬停图）；只走 2D 地图",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2065",
        what: "舰内游走：PointerLeave → 清 hover（按钮回常态）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2071",
        what: "舰内游走：Click 命中房间按钮 → 4+ 且可用则置焦点并 select（tbi 事件 ID → ADV）；0..3 块切换 M1 不响应",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 266,
            addr: "0x4110C0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2081",
        what: "舰内游走：Confirm（Enter）→ 选中当前焦点可用按钮 → 该 tbi 事件",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2097",
        what: "舰内游走：Cancel（Esc）→ MapOutcome::Menu（进现有暂停菜单）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2100",
        what: "舰内游走：Down / Right → 焦点移到下一个可用按钮",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2105",
        what: "舰内游走：Up / Left → 焦点移到上一个可用按钮",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5150",
        what: "ADV：地图在屏时 Confirm（Enter）交给 MapScene：选中焦点按钮 → 该 tbi 事件（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5151",
        what: "ADV：地图在屏时 Cancel（Esc）交给 MapScene → MapOutcome::Menu（进现有暂停菜单）（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5152",
        what: "ADV：地图在屏时 Up 交给 MapScene → 焦点移到上一个可用按钮（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5153",
        what: "ADV：地图在屏时 Down 交给 MapScene → 焦点移到下一个可用按钮（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5154",
        what: "ADV：地图在屏时 Left 交给 MapScene → 焦点移到上一个可用按钮（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5155",
        what: "ADV：地图在屏时 Right 交给 MapScene → 焦点移到下一个可用按钮（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5156",
        what: "ADV：地图在屏时 PointerLeave 交给 MapScene → 清 hover（只走地图，不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "137-舰内游走map模式M1.md",
            line: 341,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5162",
        what: "ADV：舰内游走地图在屏（菜单未开）时 Tab 交给 MapScene → 焦点移向下一个可用按钮（淡变中忽略）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5166",
        what: "ADV：舰内游走地图在屏（菜单未开）时 BackTab（Shift+Tab）交给 MapScene → 焦点移向上一个可用按钮（淡变中忽略）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2110",
        what: "舰内游走：Tab → handle_tab(false) 焦点移到下一个可用按钮（Armed 才响应，原版 0x4026E0 next）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2111",
        what: "舰内游走：BackTab → handle_tab(true) 焦点移到上一个可用按钮（原版 0x402670 prev）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:703",
        what: "rt-gfx 键盘映射：物理 KeyCode::Tab → InputEvent::Tab（Released 边沿、repeat 丢弃）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:744",
        what: "rt-gfx apply_modifiers：Shift 按住时的 Tab → InputEvent::BackTab（其余事件原样；Shift 不单独产事件）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/window.rs:1438",
        what: "rt-gfx 窗口：WindowEvent::ModifiersChanged → 记 modifiers.state()（供 Tab+Shift 归一为 BackTab）",
        evidence: Evidence::MachineCode {
            doc: "147-舰内游走map模式M4-淡变相位与Tab输入等.md",
            line: 123,
            addr: "0x410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2026",
        what: "舰内游走：Cancel（Esc）淡变期只锁存 esc_latched，Armed 后下一帧转 MapOutcome::Menu 打开暂停菜单；Armed 时直接开菜单（原版 0x410AF0 case 27 写 this+4416，不看重播淡入）",
        evidence: Evidence::MachineCode {
            doc: "153-舰内游走map模式M5-按钮flags按下态音效与Esc锁存.md",
            line: 130,
            addr: "sub_410AF0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2046",
        what: "舰内游走：Pressed（state 4，按住）期间 PointerUp 与 PointerMove 同样放行（由 pointer_up 判定确认/取消；原版 state 4 继续 sub_401F00 轮询后走 WM_LBUTTONUP）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2045",
        what: "舰内游走：Pressed（按钮管理器 state 4，鼠标按住）期间 PointerMove / PointerUp 仍放行 → 焦点跟随鼠标；松开时按当前目标确认或取消（原版 state 4 继续 sub_401F00 轮询）",
        evidence: Evidence::MachineCode {
            doc: "153-舰内游走map模式M5-按钮flags按下态音效与Esc锁存.md",
            line: 77,
            addr: "sub_401F00",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5142",
        what: "ADV：地图在屏时 PointerDown（左键按下）交给 MapScene → 仅 Armed/Armed 时 Pressed 并轮询悬停（原版 WM_LBUTTONDOWN 0x4023F0；不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5146",
        what: "ADV：地图在屏时 PointerUp（左键松开）交给 MapScene → 命中==焦点且可用才 Released(5)→下一帧淡出，否则回 Armed 取消（原版 WM_LBUTTONUP 0x4024B0；不穿透 ADV）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5339",
        what: "ADV：ParamWin（好感度参数窗）在屏时 PointerMove 交给 ParamWin → 悬停命中按钮切 %sf 高亮并在 NOTIFY_HOVER_SOUND 时播悬停音（按钮 170 → psbtn00f.t32）",
        evidence: Evidence::MachineCode {
            doc: "168-ParamWin回跳重入与关闭按钮焦点态.md",
            line: 26,
            addr: "SetFocus",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5357",
        what: "ADV：ParamWin 在屏时 PointerLeave → 清掉悬停焦点，按钮灰度/常态贴图恢复（SetFocus 移开 → psbtn00.t32）",
        evidence: Evidence::MachineCode {
            doc: "168-ParamWin回跳重入与关闭按钮焦点态.md",
            line: 27,
            addr: "psbtn00f",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2059",
        what: "舰内游走：PointerDown（左键按下）→ pointer_down：仅 Armed/Armed 时进入 Pressed(4) 并轮询悬停，flags&0x40 时此刻播点击音（不确认、不改相位）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/map/mod.rs:2064",
        what: "舰内游走：PointerUp（左键松开）→ pointer_up：仅 Armed/Pressed；重命中==焦点且可用 → Released(5)（下一帧淡出），否则回 Armed(3) 取消；非 &0x40 播 Confirm 音",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:891",
        what: "button_to_input（单条原始映射）：鼠标左键松开（视口内）→ PointerUp{x,y}；黑边/无光标 → None（由 MouseButtonTracker 发未裁剪坐标）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:894",
        what: "button_to_input：左键松开 → InputEvent::PointerUp{x,y}（视口内逆变换到游戏坐标）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:904",
        what: "button_to_input：左键按下（视口内）→ InputEvent::PointerDown{x,y}（无 CursorMoved 时不发假坐标）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:968",
        what: "MouseButtonTracker：左键按下（视口内）→ 记下按下点，黑边/无光标不发事件（不记按下）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:976",
        what: "MouseButtonTracker：左键按下 → InputEvent::PointerDown{x,y}",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4023F0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:978",
        what: "MouseButtonTracker：左键松开 → 取走按下记录，随后发 PointerUp（视口内正常坐标；视口外未裁剪坐标；无光标 (-1,-1)）",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:990",
        what: "MouseButtonTracker：左键松开（有光标）→ InputEvent::PointerUp{x,y}",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:991",
        what: "MouseButtonTracker：左键松开（无光标缓存）→ InputEvent::PointerUp{x:-1,y:-1}",
        evidence: Evidence::MachineCode {
            doc: "164-map精确点击命中与真窗口pointer-down-up.md",
            line: 19,
            addr: "0x4024B0",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:1000",
        what: "MouseButtonTracker：右键按下 → 一次 InputEvent::PointerCancel（松开不重复）；中键/其它键无事件（原版右键 0x423E30）",
        evidence: Evidence::MachineCode {
            doc: "63-鼠标右键语义.md",
            line: 766,
            addr: "0x423E30",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5252",
        what: "ADV：eyecatch 在屏时左键 Click 交给过场按钮（命中 .rat 的 104..108 → 场景请求；点不中则吞掉，不穿透 ADV；原版 OnKeyDown/OnLButtonDown 空桩，按钮走 CGMan OnMsg）",
        evidence: Evidence::MachineCode {
            doc: "126-eyecatch过场按钮与等待输入.md",
            line: 50,
            addr: "0x40E420",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5248",
        what: "ADV：eyecatch 在屏时 SkipHeld 继续记账（原版 Update 每帧轮询 GetAsyncKeyState(17)，按住 Ctrl 时 dt ×10）",
        evidence: Evidence::MachineCode {
            doc: "107-Exit导演接线与eyecatch.md",
            line: 90,
            addr: "0x40E082",
        },
    },    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5307",
        what: "ADV：参数窗在屏时 Esc 交给窗口（`press_escape`，仅入场完成后生效），不落到 ADV",
        evidence: Evidence::MachineCode {
            doc: "108-ParamWin参数窗覆盖层.md",
            line: 254,
            addr: "0x414260",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5319",
        what: "ADV：参数窗在屏时 Click 交给窗口（命中按钮 170 才关，无入场门槛）",
        evidence: Evidence::MachineCode {
            doc: "108-ParamWin参数窗覆盖层.md",
            line: 243,
            addr: "0x414170",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5362",
        what: "ADV：参数窗在屏时 SkipHeld 继续记账（原版 Update 每帧轮询 GetAsyncKeyState(17)，入场段 Ctrl ×10）",
        evidence: Evidence::MachineCode {
            doc: "108-ParamWin参数窗覆盖层.md",
            line: 135,
            addr: "0x413630",
        },
    },    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5208",
        what: "ADV：影片在屏时 Esc（Cancel）→ 跳过影片（原版 sub_413400 只认 VK_ESCAPE=27）",
        evidence: Evidence::MachineCode {
            doc: "110-影片播放与MPEG解码.md",
            line: 130,
            addr: "0x413400",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5228",
        what: "ADV：影片在屏时 SkipHeld 只记账、不加速时间轴（原版 CDShow 没有 Ctrl 加速）",
        evidence: Evidence::Unverified {
            reason: "原版 CDShow 的输入回调 sub_413400 只认 VK_ESCAPE(27) 做 Abort；docs/110 核对过 Ctrl 轮询不在 CDShow 的播放路径里，所以这里只把 Ctrl 记账给 ADV，不改变影片播放速度。",
        },
    },    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:1671",
        what: "标题/鉴赏影片在屏时 Esc（Cancel）→ 跳过（仅 skippable，原版 a2==27 且 this+0x170!=0）",
        evidence: Evidence::MachineCode {
            doc: "113-标题影片与鉴赏Movie接线.md",
            line: 184,
            addr: "0x413400",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:1693",
        what: "标题/鉴赏影片在屏时 SkipHeld（Ctrl）只打印、不跳过不加速（原版影片只认 Esc）",
        evidence: Evidence::Unverified {
            reason: "原版 type 9 的输入回调 sub_413400 只比较 VK_ESCAPE(27)，CDShow 没有 Ctrl 加速；本轮只把 Ctrl 记账打印，未找到更多机器码证据。",
        },
    },    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6589",
        what: "ADV：PointerMove 命中 Backlog 某段 ⇒ 该段进入「待点击态」（enhancement，效仿选项/主界面按钮的悬停）",
        evidence: Evidence::Unverified {
            reason: "回跳是新增功能，原版 Backlog 没有「点一行跳回去」这回事，也就没有对应的悬停态。语义按维护者要求对齐主界面按钮/选项的悬停（变色），命中范围用字的实际宽度而不是整行宽条。滚轮分支**不写**这个状态，只有真实指针移动才写，见 docs/103。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6598",
        what: "ADV：PointerLeave ⇒ 待点击态消失（enhancement）",
        evidence: Evidence::Unverified {
            reason: "同上：新增的悬停态必须在指针离开画面时清掉，否则鼠标移出窗口后屏幕上会留一块假的「选中」颜色，玩家无法判断自己点到的是哪一段。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5732",
        what: "ADV：BacklogPrev（PageUp）→ 非 Backlog 时打开 Backlog（`sub_425BA0`），Backlog 内向上翻一条（`sub_425970`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 271,
            addr: "sub_425970",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6908",
        what: "ADV：BacklogNext（PageDown）→ Backlog 内向下翻一条（`sub_425A70`），非 Backlog 时不动作",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 271,
            addr: "sub_425A70",
        },
    },
    // ★ 左右方向键：原版 `Left` 与 `Up`、`Right` 与 `Down` **共享同一跳转目标**，
    // 不是「行为相似」而是同一个入口。`docs/31` L153 的表格里 `0x25`(Left)/`0x26`(Up)
    // 同指 `0x423BBD`，`0x27`(Right)/`0x28`(Down) 同指 `0x423B9C`。
    //
    // 代码侧在 `handle_choice_key` 内做归一化（`Left => Up`、`Right => Down`），
    // 所以扫描器在这两行各看到两个变体 —— 四个都登记，缺一个测试就红。
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7412",
        what: "ADV 选项框：`Left` 归一化为 `Up`（原版 `0x25` 与 `0x26` 同指 `0x423BBD`）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 153,
            addr: "0x423BBD",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7412",
        what: "ADV 选项框：`Up`（归一化后）→ 光标上移，到顶回绕到末项",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 153,
            addr: "0x423BBD",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7427",
        what: "ADV 选项框：`Right` 归一化为 `Down`（原版 `0x27` 与 `0x28` 同指 `0x423B9C`）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 154,
            addr: "0x423B9C",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7427",
        what: "ADV 选项框：`Down`（归一化后）→ 光标下移，到底回绕到首项",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 154,
            addr: "0x423B9C",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:5739",
        what: "ADV：BacklogNext（PageDown）→ Backlog 内向下翻一条（`sub_425A70`）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 151,
            addr: "sub_425A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6896",
        what: "ADV：Esc ① —— backlog 开着时关闭 backlog（`sub_425DA0`）并返回",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 320,
            addr: "sub_425DA0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6908",
        what: "ADV：Esc ② —— UI 关着时先打开 UI，然后 return",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 323,
            addr: "sub_42B010",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6908",
        what: "ADV：Esc ③ —— 自动播页开着时关掉它（并清计时器），然后 return",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 327,
            addr: "0x423C4A",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:6961",
        what: "ADV：Esc ④ —— 其余情况置「请求去菜单」，进菜单态",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 330,
            addr: "13Ch",
        },
    },
    Behavior {
        // 锚在**真正执行**的那两行（`menu_open = true` / `request_open()`），
        // 不是锚在解释偏差的注释上：偏差本身正是「这两行**没有**任何前置 if」，
        // 所以锚在这里才是准的。
        location: "apps/desktop/src/modes/adv/mod.rs:6962",
        what: "ADV：Esc ④ 缺少原版前置条件 `state ∈ {5,6}` 且 `[eax+0x34] == 3`",
        // 已知行为差异，如实登记为「未验证」而不是装作做到了。
        evidence: Evidence::Unverified {
            reason: "docs/31:328-329 的机器码里有 cmp eax,5 与 cmp [eax+34h],3 两道前置判断，我们这一级无条件执行。docs/59:516 把它记为已知行为差异，但从没写清在哪些 state 下玩家会看到区别、也没决定要不要补，所以差异只躺在未确认清单里。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7272",
        what: "ADV：A/B 组翻页光标（slot 0 / `PageCursor`）点击 → 调用 `advance_from_input()` 推进一页（`0x00424EDF` → `sub_424F40`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 240,
            addr: "0x00424EDF",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7276",
        what: "ADV：C 组 `↰` 按钮（pabtn21）点击 → 调用 `close_backlog()` 退出 Backlog（`sub_425DA0`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 267,
            addr: "sub_425DA0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7255",
        what: "ADV：C 组 `↑` 按钮（pabtn22）点击 → 向上滚动 Backlog 历史（`sub_425970`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 268,
            addr: "sub_425970",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7287",
        what: "ADV：C 组 `↓` 按钮（pabtn23）点击 → 向下滚动 Backlog 历史（`sub_425A70`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 269,
            addr: "sub_425A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7417",
        what: "ADV 选项框：Up → 光标上移（到顶回绕到末项）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 153,
            addr: "0x423BBD",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7427",
        what: "ADV 选项框：Down → 光标下移（到底回绕到首项）",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 154,
            addr: "0x423B9C",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7437",
        what: "ADV 选项框：Confirm → 先落到第一项，再按一次才真正选定",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 157,
            addr: "0x423AA8",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7454",
        what: "ADV 选项框：Click → 按 `SEL_BAR2_SIZE`（375×25 红条）矩形命中测试选中并确认第 `k` 项（原版 `0x402070`→`0x401DB0` 取 `this[18][idx]` 的 `CGMan::GetRect`；`this[18]`=`SEL_BAR2`）",
        evidence: Evidence::MachineCode {
            doc: "32-选项框.md",
            line: 22,
            addr: "0x401F00",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:2482",
        what: "ADV：`button_visibility` 按 Story `@1(`→A / `@0(`→B / `in_backlog`→C / `ShipWalk`→无 与 `ui_visible` 解析按钮栏显隐",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 186,
            addr: "sub_42B210",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:9459",
        what: "ADV：`push_buttons` 按 `button_visibility` 与 `button_states` 绘制 A/B 组按钮（含悬停 `f` 态）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 186,
            addr: "sub_42B210",
        },
    },
    Behavior {
        location: "apps/desktop/src/adv_driver.rs:3563",
        what: "驱动层：`\\Wait(t)` 且 `ms > 0` → 报出 `Advance::Wait{ms}` 并**立刻返回**，不让脚本越过停顿",
        // 这条曾经是缺陷：`Action::Wait` 落在 `| Action::Other { .. }` 分支里
        // 被 `..` 吃掉，全库 771 次 `\\Wait` 的停顿全部无声消失。
        // 「停顿按秒计时」的证据在 docs/64（`GetTickCount()+秒×1000`），
        // 但「VM 停住 vs 表现层倒计时」谁负责，是移植侧的结构选择。
        //
        // 2026-12 细化：现在多了 `ms > 0` 前置判断（`adv_driver.rs:1098`）——
        // `ms == 0` 是「不用等」，报出去反而让调用方白起一个倒计时。
        // 这是**行为细化，不是漂移**：`ms > 0` 那支的语义（报出并返回）没变，
        // 所以这里改的是行号 + 把新条件写进 `what`，而不是换一条行为。
        evidence: Evidence::MachineCode {
            doc: "64-VM指令逐条核实.md",
            line: 670,
            addr: "GetTickCount",
        },
    },
    Behavior {
        location: "apps/desktop/src/adv_driver.rs:4102",
        what: "驱动层：跨文件跳转时把每次 `\\>` 的目标按序记进 `jumps`（**观测点**）",
        // ── 为什么这条的证据不指向测试自己 ────────────────────────────
        //
        // `reusing_assets_does_not_change_the_story_chain` 里断言了
        // `JUMPS|IDS0100,IDS0101,IDS2100,IDS3000` 这个绝对基线。
        // 但**测试断言不能给测试自己作证** —— 那样台账只是在说「我断言我对」
        // （`docs/01` 事故 9 的变体：拿不可验证的东西当证据）。
        //
        // 所以这里钉的是**观测点存在**：`jumps.push` 是个真实的落点，
        // 而它记下的 `target` 来自 `.scn` 里 `>` 的操作数，
        // 经 `id.tbl` 的 `CODE`/`FILENAME` 映射解析（`docs/62:50-56`，800/800 段规律）。
        // **数据是原版的，我们只负责不把它解析错** —— 这才是外部事实。
        //
        // 期望的具体数值见 `docs/82:296`（`JUMPS|IDS0100,IDS0101,IDS2100,IDS3000`）。
        // 该测试还额外挡了一个「一致地坏掉」的假绿：只断言两条路径相等时，
        // 两边同时失败也满足相等（`docs/82` §6.3 变异验证踩到的坑）。
        evidence: Evidence::MachineCode {
            doc: "62-剧本ID表与偏移表.md",
            line: 56,
            addr: "ID_0100",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/effects.rs:730",
        what: "表现层：`fade_running()` 只在「在淡**且**还没到点」时为真（淡出到点后遮罩仍保留，但不再阻塞脚本）",
        // 这条保护的是一个真实卡死（docs/01 §3.0 事故 7）：
        // 曾经只判「overlay 里有没有 Fade」，而淡出到点后遮罩**故意保留**
        // （原版那个全屏矩形没有 CloseGObj，见 docs/01:106），
        // 于是 `fade_running()` 永真 ⇒ 脚本再也不自己往前走。
        evidence: Evidence::MachineCode {
            doc: "01-移植准则.md",
            line: 106,
            addr: "CloseGObj",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:9716",
        what: "ADV：`cursor_hot_rects` 的悬停热区（自绘指针命中范围）",
        evidence: Evidence::Unverified {
            reason: "mod.rs 里这段自己写明「移植侧的推断，不是逆向结论」，其中选项框整块热区更直接写了「依据是手感取舍，不是逆向」。docs/63 §4.8 又证了原版 ADV 指针恒普通态，所以热区做得再准也没有对应的原版表现。",
        },
    },

    // =====================================================================
    // 四、ADV 菜单（`apps/desktop/src/modes/adv/menu.rs`）
    // =====================================================================
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:982",
        what: "菜单：Up / Left / BacklogPrev → 选中项上移",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 415,
            addr: "sub_402670",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:986",
        what: "菜单：Down / Right / BacklogNext → 选中项下移",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 417,
            addr: "sub_4026E0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:990",
        what: "菜单：Wheel → 选中项上下移动",
        evidence: Evidence::Unverified {
            reason: "滚轮在原版确实被消费（docs/39:1103 的 0x004048A0），但「在菜单里滚轮 = 移动选中项」这一步没有任何文档把两者绑起来。docs/31:448 的菜单键位表只列了 Tab/Shift+Tab/Enter/Esc/方向，没提滚轮，所以这一步是移植侧补的。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:995",
        what: "菜单：Confirm → 执行当前选中项",
        evidence: Evidence::MachineCode {
            doc: "31-输入映射.md",
            line: 412,
            addr: "sub_4029F0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:1002",
        what: "菜单：PointerMove → 委托 `RatButtonManager::on_mouse_move_reported`（独占模式下 `PtCanClick` 逆序更新焦点切 `%sf` 并播悬停音 `ses_0001.wav`）",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 73,
            addr: "0x62093A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:1010",
        what: "菜单：PointerLeave → 返回 `MenuEvent::Ignored`（外层已同步清零 `mouse_pos`）",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:1013",
        what: "菜单：Click → 委托 `RatButtonManager`（独占模式 + `PtCanClick` 逆序命中 `91..95`）执行，播确认音 `ses_0003.wav`，点空白处忽略",
        evidence: Evidence::MachineCode {
            doc: "92-CGMan按钮系统逆向.md",
            line: 302,
            addr: "0x48AB",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:1039",
        what: "菜单：Esc → 触发 `SetEffect(2)` 退场动画（`t=11..23`）后关闭菜单并恢复 ADV（不播 `PlaySysSE(2)`）",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 168,
            addr: "0x00412DEA",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:233",
        what: "菜单：`MENU_BUTTON_FORWARD` 把 buttonID 91..95 映射到 Load/Save/Config/GoTitle/Close",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 170,
            addr: "sub_412C00",
        },
    },
    Behavior {
        // 原来指向 `MENU_MASK_PRM` 常量 + `load_prm_mask`（已删）。
        // 现在遮罩不再是「按名字特判 + 硬编码 640×480」的一张贴图，而是
        // `.prm` 引用解析出的纯色四边形；改指这条分流本身（`quad.solid`）。
        location: "apps/desktop/src/modes/adv/menu.rs:413",
        what: "菜单：`pqeff00.prm` 640×480 半透明黑遮罩，颜色/alpha 取自 `.rat` 关键帧（0→127→0），以纯色四边形提交（`SceneQuad::argb()` + `SolidFill.additive`）",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 155,
            addr: "CPRMObj::Update",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/menu.rs:1067",
        what: "菜单：`select` 越界时**回绕**（首尾相接）",
        evidence: Evidence::Unverified {
            reason: "menu.rs 自己在注释里写「越界是否回绕没有直接证据」，然后按手感做了回绕。docs/31:412-417 的 sub_410AF0 反汇编只证明方向键调用 sub_402670/sub_4026E0，没有交代列表末端的行为。",
        },
    },

    // =====================================================================
    // 五、标题与子画面模式（`apps/desktop/src/modes/title/state.rs`）
    //     docs/26-标题菜单.md 全文 261 行对按键 / 鼠标 / 选择**一个字都没有**。
    // =====================================================================
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4442",
        what: "标题：Up / Left → 选中项上移",
        evidence: Evidence::Unverified {
            reason: "docs/26-标题菜单.md 全文 261 行对按键、鼠标、选择一个字都没有（方向键/回车/点击/鼠标/选择 全部 0 命中）。标题模式的输入处理在整个 docs/ 里没有证据，这一条是照 ADV 的习惯平移过来的。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4443",
        what: "标题：Down / Right → 选中项下移",
        evidence: Evidence::Unverified {
            reason: "同上：docs/26-标题菜单.md 没有任何按键证据。方向键在标题菜单里是否可用、上下与左右是否等价，都还没有查过，目前只是跟着 ADV 的写法走。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4444",
        what: "标题：Wheel → 选中项上下移动",
        evidence: Evidence::Unverified {
            reason: "docs/26-标题菜单.md 没有任何鼠标证据，滚轮更没提。这一条是在 ADV 侧确认滚轮被消费（docs/39:1103）之后顺手平移到标题模式的，标题模式本身没有对应证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4448",
        what: "标题：Confirm → 确认选中项",
        evidence: Evidence::Unverified {
            reason: "docs/26-标题菜单.md 里没有「回车」二字，确认键在标题菜单里落到哪个按钮没有逆向证据。目前实现是按按钮顺序执行，属于移植侧推断，连「标题菜单有没有键盘操作」都还没确认。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/router/request.rs:167",
        what: "存取档：`saveload_button_target` 将 `210..220`/`230..240` 路由为槽位 `0..10`、`222`/`242` 路由为返回上级",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 194,
            addr: "0x00415F70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/router.rs:57",
        what: "appendix 路由的两级间址**可被独立验证**：`--debug router appendix` → `pxscr02.rat`（4680 字节）",
        // ── 这条登记的是「原版行为的可验证性」，不是「我们有个调试命令」 ──
        //
        // 台账的语义是「原版行为对照表」。收一条自己的调试命令进这份表，
        // 是在污染基准 —— 除非它验证的是**原版**的决策结果。
        // 这一条正是后者：
        //
        //   原版行为：`ALBUM:ENTRY` = "999" → id=999 的条目 = "SELECT"
        //             → `SELECT.BASE` = "pxscr02.rat"
        //             （三级数据事实，见 `docs/85:518-523`，独立复算过）
        //   验证点：  `--debug router appendix` 打印出的就是这个结果，
        //             而且**带解压后真实字节数**（`docs/85:815`）
        //
        // ⇒ 命令是实现，但它输出的**是原版的答案**。
        // 所以这条钉的是「这个原版答案在我们这里可被独立复核到」，
        // 而不是「我们新加了一个工具」。
        //
        // # 为什么必须带「字节数」而不能只有路径
        //
        // 只打印路径的话，「规则写对了」和「规则错了但资源恰好不存在」
        // 在日志上是**同一个字符串**。加上真实解压大小，
        // 「路径存在但规则指错文件」才变成可判定的。
        // 这是 `docs/01` 第 11 条（假绿比红更危险）在诊断输出上的应用。
        evidence: Evidence::Resource {
            doc: "85-新游戏与存档载入路径.md",
            line: 815,
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:613",
        what: "标题：buttonID 1 → `ConfirmAction::NewGame`（切模式，不是换场）",
        // ── 证据为什么是 `Resource` 而不是 `MachineCode` ─────────────
        //
        // 「按钮 1 = 新游戏」这件事，`docs/85` 里**没有机器码证据**，
        // 全部是**数据 + 实测**两路：
        //
        //   数据：`ptbtn00.t32` 的 `buttonID` 实测是 1（`docs/85` §6 与
        //         `state.rs:23` 的注释都记了 `ptbtn00..04` 的 buttonID 是 1..5）
        //   实测：`docs/85:778` 的端到端日志「回车 → 选中 buttonID 1 · 新游戏」
        //
        // 我试过自己从数据里独立验证 `ptbtn00.rat` 的 buttonID，
        // 结果 **5 个贴图包（30/31/32/41/42）里都没有这个文件** ——
        // 它不在 `.rat` 里，所以 `probe_rat.py` 查不到。
        // **⇒ 我无法独立复核这个数字，只能采信 `docs/85` 的实测记录。**
        //
        // 所以这里用 `Resource`（数据表里本来就有它），
        // **不是** `MachineCode` —— 我没有地址可以填，
        // 硬填一个不相关的地址就是造假证据。
        //
        // 机制侧的真证据在 `docs/85` §1.1：type 11(`new`) 与 type 1(`adv`)
        // **共用同一个 ctor** `0x42B620`、同样分配 `0x127B0`，
        // 区别只有进入前重置 `[save+0x90]` 的 28 字节（`docs/85:494-499`）。
        // 那条能证明「new 和 adv 是同一个东西」，但**不能**证明
        // 「标题菜单的按钮 1 对应 type 11」—— 中间那一步只有数据。
        evidence: Evidence::Resource {
            doc: "85-新游戏与存档载入路径.md",
            line: 778,
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:3935",
        what: "标题：选中「退出」按钮（buttonID 5）→ 跳入 `pdscr00.rat`（`PendingDialog::Exit`）问「是/否」；确认 `110` 才置 `exit_requested`",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 456,
            addr: "0x0040DDD0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/mod.rs:432",
        what: "标题：确认退出（`DIALOG` 点 `110` 或根菜单 `Esc`）后由宿主读 `take_exit_request()` → `request_exit()` 关窗（帧末执行）",
        evidence: Evidence::MachineCode {
            doc: "36-菜单跳转.md",
            line: 807,
            addr: "0x41B0F9",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/mod.rs:1375",
        what: "标题/子界面：PointerMove / Click → 同步更新自绘游戏光标（`SLGF_32.tbl` 热点 `(0,0)`）位置与悬停态",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/mod.rs:1378",
        what: "标题/子界面：PointerLeave → 调用 `CursorLayer::leave()` 清除自绘指针位置",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4457",
        what: "标题/子画面：Cancel → 有上级历史（如 `pfscr00.rat` / `pfscr10.rat`）时返回上级场景（并先播 `ses_0002.wav`），否则请求退出",
        evidence: Evidence::MachineCode {
            doc: "95-菜单动画与存取档按钮逆向.md",
            line: 245,
            addr: "0x00416120",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4469",
        what: "标题：ToggleUi → 只打印「本模式无 UI 层可切」",
        evidence: Evidence::Unverified {
            reason: "docs/26-标题菜单.md 没有空格键的任何记载，也没有说明标题模式有没有可切换的 UI 层。目前打一行日志了事，属于占位实现：既不是原版行为，也没有证据说原版这里什么都不做。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4484",
        what: "标题：ToggleAuto → 只打印「本模式无对白，忽略」",
        evidence: Evidence::Unverified {
            reason: "自动播页是 ADV 专有的东西（docs/31:158 的 0x423BD9 位于 ADV 的键处理函数里），它不在标题模式生效是可推的；但「按 A 在标题菜单里到底有没有反应」没有被逆向过，所以只算合理推断而非证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4479",
        what: "标题：SkipHeld → 只打印「快进 按住 / 松开」",
        evidence: Evidence::Unverified {
            reason: "Ctrl 快进的证据（docs/31:160、196 的 GetAsyncKeyState(17)）全部来自 ADV 的键处理函数 0x4239D0，标题菜单是否也读 Ctrl 没有查过。这里打印一行日志既不是实现也不是证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4482",
        what: "标题：BacklogPrev / BacklogNext → **挪用**成选中项上下移动",
        evidence: Evidence::Unverified {
            reason: "state.rs 自己写着「本模式无 backlog，改成移动选择」。PageUp/PageDown 在标题模式的原版行为没有任何文档记载（docs/31:149 的证据只覆盖 ADV 的 backlog），把翻页键挪用成选择键是移植侧改造。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4484",
        what: "标题：上面那条挪用里判断方向（BacklogPrev = -1，其余 +1）",
        evidence: Evidence::Unverified {
            reason: "同上：把 PageUp 当「上」、PageDown 当「下」是移植侧的约定，仓库里没有任何文档说过标题菜单的翻页键语义，也没说原版标题菜单认不认这两个键。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4491",
        what: "标题/子画面：PointerMove → 委托 `RatButtonManager::on_mouse_move_reported` 更新悬停焦点切 `%sf` 并播悬停音 `ses_0001.wav`",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 73,
            addr: "0x62093A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4492",
        what: "标题/子画面：PointerLeave → 忽略（自绘光标层已通过 `track_cursor_coords` 清除位置）",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4493",
        what: "标题/子画面：Click → 委托 `RatButtonManager`（`PtCanClick` 逆序命中按钮）并执行对应动作（含 `DIALOG` / `CONFIG` / `ALBUM` / `SAVELOAD`）",
        evidence: Evidence::MachineCode {
            doc: "92-CGMan按钮系统逆向.md",
            line: 301,
            addr: "0x48AB",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4508",
        what: "标题：Quit → 只打印「收到 Quit」",
        evidence: Evidence::Unverified {
            reason: "Quit 事件在标题模式只被打印、不真正退出，而退出实际由 window.rs 的 exit_on_escape 完成。两者谁该负责退出没有文档规定，原版在根菜单的退出路径（docs/31:585 的 sub_412290 之后）也没逆向出来。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4347",
        what: "模态弹窗：Up / Left → 选项「是/否」焦点左移/上移",
        evidence: Evidence::Unverified {
            reason: "DIALOG 弹窗（0x0040DE20）原版主要通过鼠标点击 110/111 与 Esc 取消，方向键切换「是/否」沿用标题模式键盘习惯。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4348",
        what: "模态弹窗：Down / Right → 选项「是/否」焦点右移/下移",
        evidence: Evidence::Unverified {
            reason: "DIALOG 弹窗（0x0040DE20）原版主要通过鼠标点击 110/111 与 Esc 取消，右/下方向键切换「是/否」沿用标题模式键盘习惯，尚未验证原版弹窗是否响应方向键。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4349",
        what: "模态弹窗：Wheel → 选项「是/否」焦点移动",
        evidence: Evidence::Unverified {
            reason: "DIALOG 弹窗（0x0040DE20）原版主要通过鼠标点击 110/111 与 Esc 取消，鼠标滚轮切换「是/否」沿用标题模式习惯，尚未验证原版弹窗是否响应滚轮。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4350",
        what: "模态弹窗：PointerMove → 独占更新弹窗 `RatButtonManager` 悬停态 `%sf` 与悬停音",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 73,
            addr: "0x62093A70",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4358",
        what: "模态弹窗：PointerLeave → 忽略（自绘光标层已同步清除位置）",
        evidence: Evidence::MachineCode {
            doc: "55-鼠标指针语义.md",
            line: 630,
            addr: "SetCursorPos",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4359",
        what: "模态弹窗：Click → 独占命中 `110/111/112` 并触发 `SetEffect(2)` 退场后执行结论",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 456,
            addr: "0x0040DDD0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4372",
        what: "模态弹窗：Confirm → 确认当前选中的「是/否」按钮并播退场动画",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 456,
            addr: "0x0040DDD0",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/title/state.rs:4379",
        what: "模态弹窗：Cancel → 播取消音并等价「否」退场返回父场景",
        evidence: Evidence::MachineCode {
            doc: "97-2D界面虚表与音效高亮逆向.md",
            line: 456,
            addr: "0x0040DDD0",
        },
    },

    // =====================================================================
    // 六、interactive 调试模式（`apps/desktop/src/modes/interactive.rs`）
    //     原版没有这个界面，所以整块「没有也不可能有原版证据」。
    //     登记它不是为了逆向，而是为了让扫描器有对应条目、让计数诚实。
    // =====================================================================
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:164",
        what: "interactive：Confirm → 确认 / 下一步",
        evidence: Evidence::Unverified {
            reason: "interactive.rs 是 debug-tools feature 下的移植侧调试界面，原版没有对应场景，因此不可能有原版证据。登记它只是为了让扫描器有台账条目、让报告里的未验证计数诚实，不代表需要逆向。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:171",
        what: "interactive：ToggleUi → 切换调试面板显隐",
        evidence: Evidence::Unverified {
            reason: "同上：调试界面是移植侧新增的，原版没有面板可切，所以 ToggleUi 在这里的含义与 ADV 的「隐藏/显示 UI」不是同一件事，也没有原版可对。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:185",
        what: "interactive：ToggleAuto → 切换调试用的自动步进",
        evidence: Evidence::Unverified {
            reason: "调试界面的自动步进是移植侧实现，用于观察脚本执行，与 ADV 的自动播页（docs/31:158）不是同一机制，原版没有对应行为，因此没有也不该有原版证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:190",
        what: "interactive：BacklogPrev → 调试列表上一条",
        evidence: Evidence::Unverified {
            reason: "调试界面的列表是移植侧新加的，原版没有这个界面，所以「上一条」在这里指调试列表而不是原版 backlog（docs/31:462 的 backlog 属于 ADV 场景），没有原版证据可引。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:194",
        what: "interactive：BacklogNext → 调试列表下一条",
        evidence: Evidence::Unverified {
            reason: "同 interactive.rs:190：调试界面的翻页是移植侧实现，原版没有对应界面，docs/31 里关于 PageUp/PageDown 的证据全部属于 ADV 的 backlog 或选项滚动，不能套到这里。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:199",
        what: "interactive：SkipHeld → 按住 Ctrl 时加速调试步进",
        evidence: Evidence::Unverified {
            reason: "Ctrl 快进的机器码证据（docs/31:160/196）来自 ADV 的 0x4239D0，调试界面借用同一个 InputEvent 但语义是自己定的，属于移植侧实现，没有也不可能有原版证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:208",
        what: "interactive：Cancel → 返回 / 关闭当前调试层",
        evidence: Evidence::Unverified {
            reason: "调试界面的 Cancel 语义由移植侧定义，原版 ADV 的 Esc 是四级级联（docs/31:313-330）、菜单里是关菜单（docs/63 附近的菜单层），都与调试界面无关，因此没有原版证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:214",
        what: "interactive：Up / Left → 调试列表选中项上移",
        evidence: Evidence::Unverified {
            reason: "调试界面的选择列表是移植侧新加的东西，原版没有这个界面。方向键行为照搬 ADV 的习惯，没有也不可能有原版证据。登记在这里是为了让扫描器有对应的台账条目，不是因为它需要逆向。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:215",
        what: "interactive：Down / Right → 调试列表选中项下移",
        evidence: Evidence::Unverified {
            reason: "同 interactive.rs:210：调试界面的列表导航是移植侧实现，原版没有对应界面，方向键语义是照 ADV 的习惯写的，没有原版证据可引，也不需要逆向。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:216",
        what: "interactive：Wheel → 调试列表滚动",
        evidence: Evidence::Unverified {
            reason: "调试界面的滚轮滚动是移植侧实现。滚轮在 ADV 里被消费有机器码证据（docs/39:1103 的 0x004048A0），但那证明的是原版引擎的滚动行为，与调试界面无关。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:224",
        what: "interactive：PointerMove → 更新调试界面里的指针位置",
        evidence: Evidence::Unverified {
            reason: "调试界面的指针是移植侧绘制，原版没有这个界面。docs/63 §4.8 证明的是 ADV 场景里指针恒普通态，不覆盖调试界面，因此没有原版证据也不需要。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:256",
        what: "interactive：PointerLeave → 清除调试界面里的悬停格子与悬停窗口记录",
        evidence: Evidence::Unverified {
            reason: "interactive.rs 是 debug-tools feature 下的移植侧调试界面，原版没有对应场景，清除悬停记录只是避免指针离开窗口后仍保留旧状态，没有也不可能有原版证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:256",
        what: "interactive：Click → 命中测试后点选调试列表项",
        evidence: Evidence::Unverified {
            reason: "同 interactive.rs:210：这是调试界面的鼠标点选，原版没有这个界面，命中测试也是移植侧自己写的（interactive.rs:146 的 hit_test），没有也不可能有原版证据。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/interactive.rs:264",
        what: "interactive：Quit → 退出调试模式",
        evidence: Evidence::Unverified {
            reason: "调试模式的退出路径由移植侧定义。原版在根菜单是否直接结束进程（docs/31:584-585 的自认缺口）都还没逆向清楚，更谈不上调试界面的对应行为。",
        },
    },
    // ── docs/177：SLG M1 最小闭环（开发占位）—— **不是原版 1:1** ─────────────────────
    // 2026-12-19 新增。这些行是 M1 占位交互（docs/177 §4.3 / §5 / §9 明确未做原版输入映射），
    // 不是「已实现的原版行为」；标 Unverified 并写明卡在哪：原版真实输入（RMenu/命令环/任务
    // 状态机、按钮 350 命中与焦点/SE）属 M2/M3，M1 不做。
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10253",
        what: "SLG M1 开发占位：Confirm（Enter）→ 全军攻击（占位交互，非原版输入映射；docs/177 §4.3）",
        evidence: Evidence::Unverified {
            reason: "M1 开发占位：`SlgScene::handle` 把 Confirm 映射到 `issue_all_attack()`，只为让 mp01_1_1/mp01_2_1 的简化战斗能打完、验证 \\Exit(2)→SLG→ADV/结算接线。原版战斗输入走 RMenu/命令环/`sub_44FF40`（docs/174 §4.5），没有「Enter=全军攻击」这条映射；真实输入与任务状态机未做（docs/177 §9）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10273",
        what: "SLG M1 开发占位：Click（左键）→ 全军攻击（占位交互，非原版输入映射；docs/177 §4.3）；docs/204 起先经 hud_console_click：命中底部细条 pgcbt01/00 时被 HUD 折叠/展开消费，不开打",
        evidence: Evidence::Unverified {
            reason: "同 Confirm 一条：`SlgScene::handle` 把未按在相机手柄/底部细条上的左键 Click 映射到 `issue_all_attack()`，是 M1 占位交互；docs/188 起按在 `pgcpad1/pgcpad0` 上拖动释放合成的 Click 被吞掉；docs/204 起命中 pgcbt01/01f(218..422,473..480) 或 pgcbt00/00f(217..423,472..480) 的 Click 只切换 HUD 控制台折叠/展开（sub_45B290 L63940/L64002），不解等待冻结、不开打（真机 collapse/collapseexpand 见 docs/204）。原版左键在战斗里走按钮管理器/RMenu（docs/174 §4.5），不是点哪儿都全军攻击。真实输入未做（docs/177 §9）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10295",
        what: "SLG M1 开发占位：Cancel（Esc）→ 不下令直接开打（等待态解除冻结，用于真机观察 GameOver 占位；非原版输入映射；docs/177 §4.6）",
        evidence: Evidence::Unverified {
            reason: "2026-12-20 真机反馈修正新增的 M1 占位交互：进 SLG 后先冻结等待第一条指令（避免转场吞点击 → 2.5s 自动全灭回标题），`SlgScene::handle` 的 Cancel 分支只在等待态把 `awaiting_order` 置 false（不写场景 logs、不改 AW 待机命令）让战斗按初始命令开打以观察 GameOver 占位。原版 Esc 在战斗中只开暂停菜单（docs/175 §6.1），没有「Esc=不下令开打」；真实输入属 M2/M3，未做（docs/177 §9）。",
        },
    },
    // ── docs/188：SLG 相机输入第一版（方向键旋转 / 滚轮缩放 / pgcpad1·0 手柄鼠标拖动）
    // 依据 docs/185 §4 + docs/182；真机 `--cam-script orbit|zoom|drag|pan` 四路截图见 docs/188 §1。
    // 现状属「按已取证映射接入的第一版」：无 ringA/ringB 平滑、无地图边界 clamp、无目标盒推出、
    // cam1 up 固定 (0,1,0)、cam1 min 暂取 100、滚轮→缩放为暂定映射 → 全部标 Unverified。
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10210",
        what: "SLG 相机输入：方向键 ↑（Up）→ `sub_44E6B0(0,+32)`：pitch +0.16 rad/次（仅 |pitch|<0.4π 写入）；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "按 docs/185 §4 默认战斗相机映射接入（原版 sub_44E6B0 的 a3=+32 路径；docs/182 §4.3）。已用 --cam-script orbit 真机截图验证 pitch 变化（docs/188 §1）。未复刻 ringA/ringB 平滑、选中/UI 占用方向键时的分支、目标盒推出；属第一版近似，待原版运行截图逐帧核对。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10211",
        what: "SLG 相机输入：方向键 ↓（Down）→ `sub_44E6B0(0,-32)`：pitch −0.16 rad/次（仅 |pitch|<0.4π 写入）；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：方向键 ↑↓ pitch ±0.005/单位、±32/次（sub_44E6B0 a3=∓32）；本批接入，轨迹同 Up 一条；真机仅注入了 Up（orbit），Down 未单独真机截图；无平滑/UI 分支，待核对。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10212",
        what: "SLG 相机输入：方向键 ←（Left）→ `sub_44E6B0(+32,0)`：yaw +0.16 rad/次（>2π 才 fmod 2π）；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：←→ yaw ±0.005/单位、±32/次（sub_44E6B0 a2=±32；docs/182 §4.3）。已用 --cam-script orbit（8×Left）真机截图验证 MU103 转视角（docs/188 §1）；无平滑/ringB 边界 clamp，待原版运行核对。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10213",
        what: "SLG 相机输入：方向键 →（Right）→ `sub_44E6B0(-32,0)`：yaw −0.16 rad/次（>2π 才 fmod 2π）；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：←→ yaw ±32；本批接入，轨迹同 Left 一条（sub_44E6B0 a2=−32）；真机仅注入了 Left（orbit/drag），Right 未单独真机截图；无平滑，待核对。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10214",
        what: "SLG 相机输入：滚轮 Wheel{delta>0}→`zoom_camera(-96)` 拉近、delta<0→`zoom_camera(+96)` 拉远（`sub_44E080`：d'=d+d*a*0.001 夹 [min,max]）；滚轮→缩放为暂定映射；docs/188",
        evidence: Evidence::Unverified {
            reason: "原版机器码只证明小键盘 +/−（107/109）→ sub_44E080(∓96)（docs/185 §4）；滚轮在 sub_417A60 未找到（docs/185 标 C）。rt-gfx 目前没有小键盘事件，故本实现暂用已有 Wheel 事件按同值缩放，且 delta 只取符号。已用 --cam-script zoom（50×Wheel{-1}）真机验证 d→≈51171.6、小行星背景可见（docs/188 §1）；映射本身未取证。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10221",
        what: "SLG 相机输入：PointerDown 命中 `pgcpad1`（270..307,434..471）→进入旋转拖动；命中 `pgcpad0`（333..370,434..471）→进入平移拖动；并按在手柄上时抑制释放合成的 Click；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "手柄位置取自 docs/185 §2.1 的 T32 头坐标（pgcpad1 旋转 270,434 37×37；pgcpad0 平移 333,434 37×37）；拖动映射按 docs/185 §4（鼠标悬停手柄左键拖动）。未做悬停/按下态贴图（f 态）、中心回弹/惯性、按钮命中动画；已用 --cam-script drag/pan 真机验证旋转/平移且不误触开打（docs/188 §1）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10230",
        what: "SLG 相机输入：按住手柄时 PointerMove 按像素增量驱动相机——Rotate：`sub_44E6B0(dx,dy)`（pitch+=dy*0.005, yaw+=dx*0.005）；Pan：`sub_44E2F0(dx,-dy)`（只动 ringB x/z）；docs/185 §4 / docs/188",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4 鼠标拖动口径（pgcpad1 旋转 dx/dy→yaw/pitch；pgcpad0 平移 dx,−dy→sub_44E2F0）；公式见 docs/182 §4.3 与 docs/188 §2。未复刻原版拖动中心回弹/逐帧队列细节；真机 --cam-script drag/pan 截图验证（docs/188 §1）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10247",
        what: "SLG 相机输入：PointerUp 结束 `pgcpad0/1` 拖动；docs/188",
        evidence: Evidence::Unverified {
            reason: "本实现用 PointerUp 清 cam_drag 结束拖动；原版鼠标拖动结束的精确状态（释放后是否回弹/继续平滑）未逐指令取证；--cam-script drag/pan 注入 PointerUp 后相机保持最终姿态（docs/188 §1），无回弹。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10248",
        what: "SLG 相机输入：PointerLeave 清 cam_drag 与 mouse_pos（离开窗口/内容区结束拖动并清悬停态；docs/188 / docs/190）",
        evidence: Evidence::Unverified {
            reason: "防御性结束拖动（避免指针离开后丢 PointerUp 卡住）+ docs/190 清悬停位置；原版鼠标离开/失焦时行为未取证；未做真机 PointerLeave 注入（仅单元测试 hud_hover_and_drag_state_tracks_pointer 覆盖）。",
        },
    },
    // ── docs/189：rt-gfx 原始战斗键码通道 InputEvent::SlgKey(VK)（真机 --cam-script toggle/numpadpan/numpadzoom）
    // 映射表 slg_key_vk（crates/rt-gfx/src/input.rs）：VK 码按 Win32 定义 + docs/185 §4 表。
    Behavior {
        location: "crates/rt-gfx/src/input.rs:559",
        what: "SLG 原始键映射 slg_key_vk：Backspace → VK 0x08（Pressed 发 SlgKey(0x08) → handle_slg_key → 真实战斗预览结束/中途返回 M1 等待；docs/241）",
        evidence: Evidence::Unverified {
            reason: "docs/241：Backspace 只为“结束真实战斗预览并返回 M1 等待”新增，仅在 SlgKey 按下时发事件、Released 不发；不改任何既有键。真实数据 SlgScene 单测覆盖“中途 Backspace 返回、计时冻结、返回后再 Confirm 与基线一致”；`--slg-preview` 自动 smoke 走自然结束，未做 OS 级 Backspace 真机自动化，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:560",
        what: "SLG 原始键映射 slg_key_vk：KeyC → VK 0x43（Pressed 发 SlgKey(0x43) → handle_slg_key → toggle_camera 切 cam1↔cam2；docs/185 §4 / docs/189）",
        evidence: Evidence::Unverified {
            reason: "按 docs/185 §4 的 VK 表与 Win32 VK_C=0x43 映射；原版 sub_417A60 读 WM_KEYDOWN。已用 --cam-script toggle 真机验证按 C 切到 cam2 全景（docs/189 §1）。切 cam2 时 target 取 cam1 焦点、无 ringA/ringB 平滑属近似（docs/189 §2）；键码只在 rt-gfx 单测与注入脚本中验证，未做 OS 级按键自动化，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:561",
        what: "SLG 原始键映射 slg_key_vk：Numpad2 → VK 0x62（Pressed 发 SlgKey(0x62) → handle_slg_key → pan(0,+32) 相机向下平移；docs/185 §4 sub_44E2F0）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 2 → sub_44E2F0(0,+32) 平移 ringB；已用 --cam-script numpadpan（2×SlgKey(0x62)）真机截图验证（docs/189 §1）。无地图边界 clamp/平滑属近似，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:562",
        what: "SLG 原始键映射 slg_key_vk：Numpad4 → VK 0x64（SlgKey(0x64) → pan(+32,0) 相机向左平移；docs/185 §4 sub_44E2F0）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 4 → sub_44E2F0(+32,0)；已用 --cam-script numpadpan（2×SlgKey(0x64)）真机验证 MU103 移到中央偏右完整入镜（docs/189 §1）。无边界 clamp/平滑，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:563",
        what: "SLG 原始键映射 slg_key_vk：Numpad6 → VK 0x66（SlgKey(0x66) → pan(−32,0) 相机向右平移；docs/185 §4 sub_44E2F0）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 6 → sub_44E2F0(−32,0)。映射已接入 handle_slg_key；真机 --cam-script numpadpan 只注入了 Numpad2/Numpad4（0x62/0x64），Numpad6 未单独真机截图（rt-gfx 单测覆盖 VK），无边界 clamp/平滑，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:564",
        what: "SLG 原始键映射 slg_key_vk：Numpad8 → VK 0x68（SlgKey(0x68) → pan(0,−32) 相机向上平移；docs/185 §4 sub_44E2F0）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 8 → sub_44E2F0(0,−32)。映射已接入 handle_slg_key；真机 --cam-script numpadpan 未注入 0x68（用 2/4 演示），rt-gfx 单测覆盖 VK；无边界 clamp/平滑，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:565",
        what: "SLG 原始键映射 slg_key_vk：NumpadAdd → VK 0x6B（SlgKey(0x6B) → zoom_camera(−96) 拉近；docs/185 §4 sub_44E080）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 +（VK 107）→ sub_44E080(−96.0) 拉近；本仓接入 zoom_camera(−96)（d'=d+d*a*0.001 夹 [min,max]）。rt-gfx 单测覆盖 VK；真机 --cam-script numpadzoom 只注入了 Numpad−（0x6D），+ 未单独真机截图，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:566",
        what: "SLG 原始键映射 slg_key_vk：NumpadSubtract → VK 0x6D（SlgKey(0x6D) → zoom_camera(+96) 拉远；docs/185 §4 sub_44E080）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：小键盘 −（VK 109）→ sub_44E080(+96.0) 拉远；已用 --cam-script numpadzoom（20×SlgKey(0x6D)）真机验证 d=523→≈3269.8、MU103 缩小且右上角出现真实小行星（docs/189 §1）。d 只取单步无平滑惯性，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:567",
        what: "SLG 原始键映射 slg_key_vk：Space → VK 0x20（只在 Pressed 发 SlgKey(0x20)；Released 仍发既有 ToggleUi 给 ADV 切 UI；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "原版 docs/185 §4：Space(sub_44F950) 对焦选中单位/无选中清焦；本批只建立原始键通道并送入 handle_slg_key，选中状态已接（docs/290）但对焦语义未接，仍静默忽略；映射与 ADV 既有 ToggleUi 共存由 rt-gfx 单测覆盖，SLG 对焦未实现，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:568",
        what: "SLG 原始键映射 slg_key_vk：Digit0 → VK 0x30（Pressed 发 SlgKey(0x30)；为 0..5 选 AW 槽预留；docs/185 §4 sub_44E860）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：数字 0..5 → sub_44E860(0..5) 选 AW 槽并令相机/焦点跟随；本批只映射到原始 VK 并送入 handle_slg_key，docs/290 起送入 handle_slg_key 选 AW 槽写 selected_unit（只选不对焦）；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:569",
        what: "SLG 原始键映射 slg_key_vk：Digit1 → VK 0x31（为 0..5 选 AW 槽预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上一条（0..5 选 AW 槽，docs/185 §4 sub_44E860）：只建立原始键通道，docs/290 起选 AW 槽写 selected_unit；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:570",
        what: "SLG 原始键映射 slg_key_vk：Digit2 → VK 0x32（为 0..5 选 AW 槽预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（0..5 选 AW 槽，docs/185 §4 sub_44E860）：只建立原始键通道，docs/290 起选 AW 槽写 selected_unit；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:571",
        what: "SLG 原始键映射 slg_key_vk：Digit3 → VK 0x33（为 0..5 选 AW 槽预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（0..5 选 AW 槽，docs/185 §4 sub_44E860）：只建立原始键通道，docs/290 起选 AW 槽写 selected_unit；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:572",
        what: "SLG 原始键映射 slg_key_vk：Digit4 → VK 0x34（为 0..5 选 AW 槽预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（0..5 选 AW 槽，docs/185 §4 sub_44E860）：只建立原始键通道，docs/290 起选 AW 槽写 selected_unit；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:573",
        what: "SLG 原始键映射 slg_key_vk：Digit5 → VK 0x35（为 0..5 选 AW 槽预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（0..5 选 AW 槽，docs/185 §4 sub_44E860）：只建立原始键通道，docs/290 起选 AW 槽写 selected_unit；真机未截图，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:574",
        what: "SLG 原始键映射 slg_key_vk：KeyH → VK 0x48（为指令 H=1 待机 / Shift+H=11 预留；仅送入 handle_slg_key 后忽略；docs/185 §4 sub_44FF40）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：H/M/A/F/G/S/R → sub_44FF40(cmd) 指令 1..7，Shift(alt)→11..16；本批只建立原始键通道（含 Shift bit15 编码），尚无单位选中/指令任务目标系统 → handle_slg_key 静默忽略，未实现，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:575",
        what: "SLG 原始键映射 slg_key_vk：KeyM → VK 0x4D（为指令 M=2 移动 / Shift+M=12 预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（docs/185 §4 指令键 sub_44FF40）：只建立原始键通道，指令语义未接、静默忽略；Shift+M→12 语义 C 未定，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:576",
        what: "SLG 原始键映射 slg_key_vk：KeyA → VK 0x41（为指令 A=3 攻击 / Shift+A=13 预留；Pressed 发 SlgKey，Released 仍发 ToggleAuto 给 ADV；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：A→sub_44FF40(3) 攻击（Shift+A→13 任务对象 C）；本批只映射 VK，handle_slg_key 静默忽略；ADV 自动模式抬起仍 ToggleAuto（rt-gfx 单测覆盖两事件独立），未实现 SLG 指令，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:577",
        what: "SLG 原始键映射 slg_key_vk：KeyF → VK 0x46（为指令 F=4 必杀预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（docs/185 §4 指令键 sub_44FF40）：只建立原始键通道，必杀指令/技能系统未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:578",
        what: "SLG 原始键映射 slg_key_vk：KeyG → VK 0x47（为指令 G=5 护卫 / Shift+G=15 预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（docs/185 §4 指令键 sub_44FF40）：只建立原始键通道，指令语义未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:579",
        what: "SLG 原始键映射 slg_key_vk：KeyS → VK 0x53（为指令 S=6 补给 / Shift+S=16 预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（docs/185 §4 指令键 sub_44FF40）：只建立原始键通道，指令语义未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:580",
        what: "SLG 原始键映射 slg_key_vk：KeyR → VK 0x52（为指令 R=7 修理预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "同上（docs/185 §4 指令键 sub_44FF40）：只建立原始键通道，修理/补给指令系统未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:581",
        what: "SLG 原始键映射 slg_key_vk：KeyI → VK 0x49（为指令码 9 预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：I→sub_44FF40(9)（疑命令环/详细信息，B）；只建立原始键通道，命令环/详细信息 UI 未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:582",
        what: "SLG 原始键映射 slg_key_vk：KeyO → VK 0x4F（为指令码 10 预留；仅送入 handle_slg_key 后忽略；docs/185 §4）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：O→sub_44FF40(10)（疑打开 RMenu，B）；只建立原始键通道，RMenu 未接、静默忽略，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:659",
        what: "SLG 原始键自动重复：Numpad2 在 repeatable 白名单（按住时系统自动重复仍发 SlgKey(0x62)，连续平移；docs/189）",
        evidence: Evidence::Unverified {
            reason: "原版 sub_417A60 每个 WM_KEYDOWN（含系统重复）都会处理小键盘平移；本实现允许小键盘 2/4/6/8/+/− 的 winit repeat 继续发 SlgKey。没做原版精确重复率/时间戳过滤，真机脚本未发送 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:660",
        what: "SLG 原始键自动重复：Numpad4 在 repeatable 白名单（按住连续平移；docs/189）",
        evidence: Evidence::Unverified {
            reason: "同 Numpad2（原版每个 WM_KEYDOWN 含重复都处理小键盘平移）；允许 repeat 继续发 SlgKey(0x64)。精确重复率未对照、真机脚本未发 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:661",
        what: "SLG 原始键自动重复：Numpad6 在 repeatable 白名单（按住连续平移；docs/189）",
        evidence: Evidence::Unverified {
            reason: "同 Numpad2：允许 repeat 继续发 SlgKey(0x66)；精确重复率未对照、真机未发 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:662",
        what: "SLG 原始键自动重复：Numpad8 在 repeatable 白名单（按住连续平移；docs/189）",
        evidence: Evidence::Unverified {
            reason: "同 Numpad2：允许 repeat 继续发 SlgKey(0x68)；精确重复率未对照、真机未发 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:663",
        what: "SLG 原始键自动重复：NumpadAdd 在 repeatable 白名单（按住连续 zoom_camera(−96)；docs/189）",
        evidence: Evidence::Unverified {
            reason: "允许小键盘 + 的 repeat 继续发 SlgKey(0x6B) 连续拉近；原版重复率/过滤未逐指令核对、真机未发 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:664",
        what: "SLG 原始键自动重复：NumpadSubtract 在 repeatable 白名单（按住连续 zoom_camera(+96)；docs/189）",
        evidence: Evidence::Unverified {
            reason: "允许小键盘 − 的 repeat 继续发 SlgKey(0x6D) 连续拉远；原版重复率/过滤未逐指令核对、真机未发 repeat=true，Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:667",
        what: "key_to_input：Pressed 且命中 slg_key_vk 时返回 Some(InputEvent::SlgKey(vk))（C/小键盘/Space/0..5/H..O；只有 SlgScene::handle 消费；docs/189）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4 原版 sub_417A60 读 WM_KEYDOWN；本仓 ADV/map 既有键语义仍只在 Released 发生（docs/74 §5.1），SlgKey 只在 Pressed 新增，Space/KeyA 抬起原语义保留（rt-gfx 单测覆盖）；真机 --cam-script 直接注入 SlgKey，winit→key_to_input 链路由 rt-gfx 单测覆盖而非 OS 级按键自动化，故标 Unverified。",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:745",
        what: "apply_modifiers：Shift 按住时 SlgKey(vk) → SlgKey(vk | 0x8000)（为 Shift+H/M/A/G/S→11..16 指令预留；当前 handle_slg_key 未消费高 bit；docs/189）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4：this[14] Shift 修饰位决定 alt 指令 11..16；本仓在窗口层 ModifiersChanged→apply_modifiers 中给 SlgKey 写 bit15。仅单测覆盖编码（Shift+H=0x8048）；SLG 指令语义未接、未做真机 Shift 注入，Unverified。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10383",
        what: "SLG 目标选择柄：数字键 0..5（VK 0x30..0x35）→ select_aw_slot 选 AW 槽写 selected_unit（docs/185 §4 sub_44E860；docs/290）",
        evidence: Evidence::Unverified {
            reason: "docs/185 §4 取证 0..5→sub_44E860(0..5) 选中 ctx+12184+8*n 槽单位（A 级分派）；本实现槽序同 aw_slot_*（units 前 6 个 AW），空槽/阵亡/判定冻结不改选择为保守口径（令牌表失效语义未取证），只选不下令/不对焦（sub_434540 未接）。单测 digit_keys_select_aw_slot_for_radar_and_status 覆盖雷达恰一选中/UnitStatus 数据源/不开打；未做真机截图，故标 Unverified。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg/scene.rs:10252",
        what: "SLG 原始战斗键分派 InputEvent::SlgKey(vk) → handle_slg_key：C(0x43) 切 cam1↔cam2；小键盘 2/4/6/8(0x62/64/66/68) 平移 (0,+32)/(+32,0)/(−32,0)/(0,−32)；小键盘 +/− (0x6B/0x6D) 缩放 ∓96；0..5 选 AW 槽（docs/290）；其余 VK（Space/H..O 含 Shift）静默忽略，不改 M1 等待/开打；docs/185 §4 / docs/189",
        evidence: Evidence::Unverified {
            reason: "按 docs/185 §4 sub_417A60 表接入（docs/189）。已真机 --cam-script toggle / numpadpan / numpadzoom 三路 PASS（617 帧/5 图；docs/189 §1）。C 切 cam2 的 target 取 cam1 焦点且无 ringA/ringB 平滑、cam1 min=100 暂取、无地图边界 clamp/盒推出、Space 对焦/H..O 指令未接语义；0..5 选 AW 已接只选不对焦（docs/290） → 属第一版近似，标 Unverified。",
        },
    },
    // docs/189：--cam-script 新增 toggle/numpadpan/numpadzoom 真机注入（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1590",
        what: "调试沙箱 --debug slg --cam-script toggle：frame 3 注入 1×SlgKey(0x43)（模拟按 C 切 cam2；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/189）：--cam-script toggle 注入 InputEvent::SlgKey(0x43)，走与真机 C 键相同的 handle_slg_key→toggle_camera 路径，截图见 docs/189 §1；仅 debug-tools，正式发布不含。产品侧映射见 crates/rt-gfx/src/input.rs:556 与 scene.rs:1229 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1594",
        what: "调试沙箱 --debug slg --cam-script numpadpan：frame 3 注入 2×SlgKey(0x62)（模拟小键盘 2 向下平移；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/189）：--cam-script numpadpan 注入 2 次 SlgKey(0x62)（Numpad2→pan(0,+32)）+ 2 次 SlgKey(0x64)（Numpad4→pan(+32,0)）；仅 debug-tools；真机截图 docs/189 §1。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1597",
        what: "调试沙箱 --debug slg --cam-script numpadpan：frame 3 注入 2×SlgKey(0x64)（模拟小键盘 4 向左平移；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/189）：同 numpadpan 脚本，注入 SlgKey(0x64)；仅 debug-tools；真机截图 docs/189 §1。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1602",
        what: "调试沙箱 --debug slg --cam-script numpadzoom：frame 3 注入 20×SlgKey(0x6D)（模拟小键盘 − 拉远；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/189）：--cam-script numpadzoom 注入 20 次 SlgKey(0x6D)（NumpadSubtract→zoom(+96)）→ d=523→≈3269.8；仅 debug-tools；真机截图 docs/189 §1。",
        },
    },
    // docs/190：--cam-script hoverbtn/hoverpad/draghold 真机注入（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1606",
        what: "调试沙箱 --debug slg --cam-script hoverbtn：frame 3 注入 PointerMove(385,460)（悬停 pgcbt06，真机 02 截图见真实焦点态 pgcbt06f；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/190 §1）：注入 PointerMove{x:385,y:460} 落在 pgcbt06 矩形(374..394,450..470)内 → SlgScene::hud_mouse 记录 → build_real_hud 选 pgcbt06f；仅 debug-tools；正式窗口鼠标经 rt-gfx PointerMove 同变体，未做 OS 级自动化。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1609",
        what: "调试沙箱 --debug slg --cam-script hoverpad：frame 3 注入 PointerMove(288,452)（悬停 pgcpad1，真机 02 截图见真实焦点态 pgcpad1f；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/190 §1）：注入 PointerMove{x:288,y:452} 落在 pgcpad1 矩形(270..307,434..471)内 → 显示 pgcpad1f 39×39；仅 debug-tools；未做 OS 级鼠标自动化。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1616",
        what: "调试沙箱 --debug slg --cam-script draghold：frame 3 注入 PointerDown(288,452)（按住 pgcpad1 旋转手柄；保持到 frame 12 才释放；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/190 §1）：draghold 在 frame 3 按下 pgcpad1 并移动 500,452，frame 10 截图 02 可见 L 按下态 pgcpad1L 与已旋转的 MU103；frame 12 PointerUp 后 03_mid 与 docs/188 drag 的 03_mid 哈希相同；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1617",
        what: "调试沙箱 --debug slg --cam-script draghold：frame 3 注入 PointerMove(500,452)（按住拖动旋转相机 yaw+60.73°；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/190 §1）：与 docs/188 drag 相同的按下-移动路径（dx=212 → yaw+60.73°），但延迟到 frame 12 释放以让 02 截图看到 L 态；真机 PASS。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1826",
        what: "调试沙箱 --debug slg --cam-script draghold：frame 12 注入 PointerUp(500,452) 释放相机手柄拖动（松开后回静息/悬停态；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/190 §1）：延迟释放使 02 截到 L 态、03_mid 与自己松开后的画面一致（哈希 415751d3… = docs/188 drag 的 03_mid）；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1613",
        what: "调试沙箱 --debug slg --cam-script hoverslot：frame 3 注入 PointerMove(25,305)（悬停占用槽0图标 MU100 → pgubt1_0f + pgusel；docs/198；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/198）：注入 PointerMove{x:25,y:305} 落在图标槽0 矩形(16..42,291..317) 内 → SlgScene::hud_mouse 记录 → build_real_hud 绘制真实 pgubt1_0f 与 pgusel@(42,295)，冻结(code 判定后)时不绘 pgusel；真机截图与像素 diff 见 docs/198；仅 debug-tools。",
        },
    },
    // docs/203：--cam-script hpstates/hpstateshover 真机 HP 三态探针（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1644",
        what: "调试沙箱 --debug slg --cam-script hpstateshover：frame 3 注入 PointerMove(25,305)（在 docs/203 的 HP 三态上再悬停槽0 MU100 → 中血 _1f + pgusel；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/203）：debug_hp_states 先把 MU100 HP 置 80%（7000→5600）；开打后 EF 占位首击使其落入 0.25<r≤0.5 的 _1 区间；PointerMove{x:25,y:305} 命中图标槽0 → build_real_hud 选真实 pgubt1_1f.t32 + pgusel@(42,295)，冻结后仅剩 _1f；待 docs/203 真机截图/哈希验收；仅 debug-tools。",
        },
    },
    // docs/204：--cam-script collapse/collapseexpand 真机底条折叠证据（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1648",
        what: "调试沙箱 --debug slg --cam-script collapse：frame 3 注入 PointerMove(320,476)（悬停展开底条 pgcbt01 → pgcbt01f；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/204）：(320,476) 落在 pgcbt01/01f 矩形 (218..422,473..480)；build_real_hud 经 bar_expanded_f 选 pgcbt01f；仅 debug-tools，由 docs/204 真机截图验收。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1649",
        what: "调试沙箱 --debug slg --cam-script collapse：frame 3 注入 Click(320,476) 点击展开底条 → 控制台折叠（不触发 M1 开打；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/204）：SlgScene::handle(Click) → hud_console_click 命中 pgcbt01 矩形 → HudConsoleMode::Collapsing；等待冻结保持；真机 after_command 半透明淡出、mid/verdict 仅剩 pgcbt00f；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1653",
        what: "调试沙箱 --debug slg --cam-script collapseexpand：frame 3 注入 PointerMove(320,476)（底条悬停 f；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/204）：与 collapse 相同的底条悬停路径，用于先折叠再展开的往返验证；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1654",
        what: "调试沙箱 --debug slg --cam-script collapseexpand：frame 3 注入 Click(320,476) 折叠控制台（随后 frame 24 再点折叠底条重开；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/204）：与 collapse 相同的点击折叠；第二击由 debug/slg.rs:609 定时注入；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1833",
        what: "调试沙箱 --debug slg --cam-script collapseexpand：frame 24 注入 Click(320,476) 点击折叠底条 pgcbt00 → 控制台重新展开淡入（仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/204）：frame 3 折叠后 21 帧（≈0.35s，已过 0.25s 换条）→ 模式 Collapsed；Click(320,476) 命中 pgcbt00 矩形 (217..423,472..480) → Expanding；200ms 后回 Open；mid 截图恢复控制台；仅 debug-tools。",
        },
    },
    // docs/205：--cam-script collapseaway 验证鼠标移开后折叠态显示普通 pgcbt00（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1659",
        what: "调试沙箱 --debug slg --cam-script collapseaway：frame 3 注入 PointerMove(320,476)（悬停展开底条后点击折叠；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/205）：与 docs/204 collapse 相同的底条悬停路径，用于折叠后移开鼠标验证普通 pgcbt00；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1660",
        what: "调试沙箱 --debug slg --cam-script collapseaway：frame 3 注入 Click(320,476) 折叠控制台（随后 frame 22 移开鼠标；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/205）：与 docs/204 collapse 相同的底条点击折叠；第二击后 frame 22 PointerMove(100,100) 由 debug/slg.rs:627 注入；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1840",
        what: "调试沙箱 --debug slg --cam-script collapseaway：frame 22 注入 PointerMove(100,100) 鼠标移开底条（折叠态由 pgcbt00f 悬停切回普通 pgcbt00；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/205）：frame 3 折叠 → 0.25s 后 Collapsed 且鼠标仍在 (320,476) 命中 pgcbt00 → 显示 00f；frame 22 移开鼠标 → build_real_hud hit(pgcbt00)==false → 普通 pgcbt00（206×8 深色条），mid 截图验收；仅 debug-tools。",
        },
    },
    // docs/206：--cam-script cambutton 悬停+点击 pgcbt02 相机按钮（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1666",
        what: "调试沙箱 --debug slg --cam-script cambutton：frame 3 注入 PointerMove(232,460)（悬停控制台相机按钮 pgcbt02 20×20@(222,450) → pgcbt02f 22×22@(221,449)；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/206）：(232,460) 落在 pgcbt02/02f 矩形内；build_real_hud 经 hud.hover 的 pgcbt02f 选 f 贴图；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1667",
        what: "调试沙箱 --debug slg --cam-script cambutton：frame 3 注入 Click(232,460) 点击 pgcbt02 → HUD 消费（不开打）并调 sub_42DA20 cam1↔cam2；仅 debug-tools",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/206）：SlgScene::handle(Click) → hud_console_click 命中 HUD_CAM_BUTTON_RECT → toggle_camera 与 C 键同路径；随后 auto confirm 才开打；仅 debug-tools。",
        },
    },
    // docs/207：--cam-script cambuttontwice 同一 pgcbt02 连点两次 cam1→cam2→cam1（仅 debug-tools）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1671",
        what: "调试沙箱 --debug slg --cam-script cambuttontwice：frame 3 注入 PointerMove(232,460)（悬停 pgcbt02 → pgcbt02f；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/207）：与 docs/206 cambutton 相同的悬停路径；第二次点击后鼠标仍在按钮上显示 f；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1672",
        what: "调试沙箱 --debug slg --cam-script cambuttontwice：frame 3 注入 Click(232,460) 第一次点 pgcbt02 → cam2（仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/207）：HUD 消费点击 → toggle_camera cam1→cam2；frame24 第二次 Click 由 debug/slg.rs:652 定时注入回 cam1；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1847",
        what: "调试沙箱 --debug slg --cam-script cambuttontwice：frame 24 注入 Click(232,460) 第二次点 pgcbt02 → 回 cam1（验证按钮可反复切换且始终不开打；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/207）：frame3 切 cam2，frame24 再切回 cam1；mid/verdict 应与默认 cam1 仅差 pgcbt02f 悬停区 (221,449,243,471)；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg_result/mod.rs:541",
        what: "SLG 结算 M1 占位：Cancel（ESC）→ 退场淡出（`SlgResultScene::begin_exit`；对应原版 ESC 退场，已简化）",
        evidence: Evidence::Unverified {
            reason: "只读取证 docs/175 §4.1：原版 slg_result ESC/按钮 350 → `SetEffect(2)` 隐藏完 → `sub_40B210(1,1,0)` → 请求 `{1}` → 回 ADV。M1 实现了真实的 effect 淡出播放头（fade_in=69 → fade_out=118）与 ESC→退场→回 ADV 路由，但 ESC 不要求「画面已显示过」、不判按钮 350 命中区/焦点/SE，且未做逐指令对照（docs/177 §5/§9），故标 Unverified 而非 MachineCode。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/slg_result/mod.rs:541",
        what: "SLG 结算 M1 占位：Click（任意左键）→ 退场淡出（不判按钮 350 命中区；docs/177 §5）",
        evidence: Evidence::Unverified {
            reason: "M1 简化：`SlgResultScene::handle` 对任意左键 Click 调 `begin_exit()`；原版是按钮 350 被命中（CGMan 按钮管理器）才退场（docs/175 §4.1）。未做按钮命中区/`ppbtnf.t32` 焦点态/SE（docs/177 §9）。",
        },
    },
    // ── docs/178：`--debug slg` 真机沙箱的自动输入注入（debug-tools only，非原版行为）
    // 2026-12-20 新增。这 4 处只是「代理自测时模拟玩家按键」的驱动代码：
    // 真正的产品交互在 scene.rs / slg_result/mod.rs（上面已各立 Unverified 台账）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:883",
        what: "调试沙箱 --debug slg：--auto confirm 在第 4 帧自动注入 Confirm（模拟玩家按 Enter；仅 debug-tools 构建，不是原版输入映射）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/178）：`auto_event()` 把 `--auto confirm` 映射为 `InputEvent::Confirm`，经 `on_frame` 送给当前 `SlgScene::handle`；不改变 SLG 规则。它只存在于 `debug-tools` feature 的 `--debug` 子命令，正式 `--no-default-features` 发布不含；被送入的 SlgScene Confirm→全军攻击 是 M1 占位交互，原版无此映射（见 scene.rs:1143 台账）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:884",
        what: "调试沙箱 --debug slg：--auto click 在第 4 帧自动注入 Click{x:320,y:240}（模拟左键点击画面中央；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/178）：`auto_event()` 把 `--auto click` 映射为中央点 `InputEvent::Click{x:320.0,y:240.0}` 送给 `SlgScene::handle`，用于走 M1 占位的 Click→全军攻击 路径；不是原版点击语义。正式发布不含该代码；产品侧 Click 占位见 scene.rs:1143 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:888",
        what: "调试沙箱 --debug slg：--auto esc 在第 4 帧自动注入 Cancel（模拟玩家按 Esc；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/178）：`auto_event()` 把 `--auto esc` 映射为 `InputEvent::Cancel` 送给 `SlgScene::handle`，用于等待态「不下令开打」→ 观察 GameOver 占位路径；原版 Esc 在战斗中只开暂停菜单。正式发布不含该代码；产品侧 Cancel 占位见 scene.rs:1147 台账。",
        },
    },
    // 2026-12-20 docs/188 新增：--cam-script 相机输入真机自测脚本（仅 debug-tools；共 9 个 InputEvent 注入点）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1568",
        what: "调试沙箱 --debug slg --cam-script orbit：frame 3 注入 8×Left（方向键 ←，仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：仅 debug-tools 的 --cam-script orbit 会在 frame 3（等待截图后、自动 Confirm 前）向 SlgScene::handle 注入 8 次 InputEvent::Left，用来走与真机方向键相同的相机旋转路径并截图取证；正式发布不含该代码。产品侧 Left→sub_44E6B0(+32,0) 映射见 scene.rs:1194 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1571",
        what: "调试沙箱 --debug slg --cam-script orbit：frame 3 注入 2×Up（方向键 ↑，仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script orbit 在 8×Left 之后注入 2 次 Up（pitch +0.16 rad/次）；仅 debug-tools；产品侧 Up 映射见 scene.rs:1192 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1576",
        what: "调试沙箱 --debug slg --cam-script zoom：frame 3 注入 50×Wheel{delta:-1}（滚轮向下拉远，仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script zoom 注入 50 次 Wheel{delta:-1}，让相机 d=523→≈51171.6，真机截到小行星背景（docs/188 §1）；仅 debug-tools。产品侧 Wheel→sub_44E080 暂定映射见 scene.rs:1196 台账（滚轮来源 docs/185 标 C）。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1580",
        what: "调试沙箱 --debug slg --cam-script drag：frame 3 注入 PointerDown{x:288,y:452}（落在 pgcpad1 旋转手柄内；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script drag 在 pgcpad1（270..307,434..471）中心附近按下，模拟鼠标左键按住旋转手柄；仅 debug-tools。产品侧 PointerDown 命中逻辑见 scene.rs:1203 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1581",
        what: "调试沙箱 --debug slg --cam-script drag：frame 3 注入 PointerMove{x:500,y:452}（dx=212，驱动相机旋转；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script drag 注入一次 PointerMove(288→500)，经 SlgScene::handle 的 PointerMove 分支调用 sub_44E6B0(212,0)→yaw +1.06 rad；仅 debug-tools。产品侧 PointerMove 逻辑见 scene.rs:1211 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1582",
        what: "调试沙箱 --debug slg --cam-script drag：frame 3 注入 PointerUp{x:500,y:452}（结束旋转拖动；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script drag 注入 PointerUp 清 cam_drag；不合成 Click（真机窗口层的 Click 合成由 scene.rs 的 cam_click_suppressed 吞掉，单元测试覆盖）；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1585",
        what: "调试沙箱 --debug slg --cam-script pan：frame 3 注入 PointerDown{x:351,y:452}（落在 pgcpad0 平移手柄内；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script pan 在 pgcpad0（333..370,434..471）中心附近按下，模拟鼠标握住平移手柄；仅 debug-tools。产品侧 PointerDown 见 scene.rs:1203 台账。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1586",
        what: "调试沙箱 --debug slg --cam-script pan：frame 3 注入 PointerMove{x:471,y:452}（dx=120，驱动相机平移；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script pan 注入一次 PointerMove(351→471)，经 SlgScene::handle 调用 sub_44E2F0(120,0)→target(76.90,0,−12490.18)；仅 debug-tools。产品侧 PointerMove 见 scene.rs:1211。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1587",
        what: "调试沙箱 --debug slg --cam-script pan：frame 3 注入 PointerUp{x:471,y:452}（结束平移拖动；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/188）：--cam-script pan 注入 PointerUp 清 cam_drag；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:2171",
        what: "调试沙箱 --debug slg：结算画面静止帧（res_frame=86）后自动注入 Cancel（模拟玩家按 Esc；仅 debug-tools 构建）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/178）：`SlgResultScene` 静止帧被截图后，`Sandbox::frame` 在第 86 个结算帧自动 `handle(InputEvent::Cancel)`，让真实的 fade_out 播放头（69→118）与 `is_done()` 在真窗中走到并可截图；不改变结算逻辑。正式发布不含该代码；产品侧的结算 Cancel 是 M1 简化（见 slg_result/mod.rs:541 台账）。",
        },
    },
    // docs/218：--cam-script horizon 太空元素真机验收（仅 debug-tools；cam2 抬到地平线并拉近）。
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1691",
        what: "调试沙箱 --debug slg --cam-script horizon：frame 3 注入 7×Down（cam2 俯仰抬到地平线上方 ~1.17°；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/218）：horizon 仅用于把真实 planet_01/frea_01 投影进屏内做 release+PNG 目视验收；7×Down 是现有相机输入事件，不改变正式玩法相机/规则；仅 debug-tools。",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/debug/slg.rs:1694",
        what: "调试沙箱 --debug slg --cam-script horizon：frame 3 注入 14×Wheel(+1) 拉近 cam2（使世界点落在 3D 远平面内且屏幕内；仅 debug-tools）",
        evidence: Evidence::Unverified {
            reason: "代理真机自测工具（docs/218）：现有滚轮输入，仅用于真机验收史实行星/光斑投影；不写正式相机常量；仅 debug-tools。",
        },
    },
];

// ---------------------------------------------------------------------------
// A 组按钮：几何有证据，点击→动作没有
// ---------------------------------------------------------------------------

/// A 组三个按钮的**存在与几何**证据（`docs/56` §1 的 28 项表）。
///
/// 拆开登记的理由：`docs/56:39-41` 能证明这三个按钮在 `Adv.tbl` 里、
/// 坐标尺寸 priority 都对，但**点下去执行什么**没有证据。
/// 把「有几何」当成「有行为」，正是这次要拦的错。
pub const ADV_A_GROUP_BUTTONS: &[(&str, &str, u32)] = &[
    ("pabtn03", "56-ADV按钮系统.md", 39),
    ("pabtn02", "56-ADV按钮系统.md", 40),
    ("pabtn01", "56-ADV按钮系统.md", 41),
];

/// ★ PageUp / PageDown 的**边沿选择**行（`docs/74` §5.1 结论的落地点）。
///
/// # 为什么单独登记这两行
///
/// 这两个键是**唯一**同时挂在 KEYDOWN 与 KEYUP 上的 VK
/// （`0x423D10` 全文只有 `cmp eax,0x21` 和随后的 `dec eax` 判 `0x22`；
/// `0x4239D0` 里也各有分支）。所以它们必须在
/// 「只有 Released 才发」那条规则**之前**返回 —— 那个 `if` 就是决策点本身。
///
/// 原来的写法是走 `match` 分支（受 Released 规则约束），**会吞掉 KEYDOWN 那一半**，
/// 表现为「按住 PageUp 打开 backlog 但不翻页」。
pub const PAGE_KEY_EDGE_SITES: &[Behavior] = &[
    Behavior {
        location: "crates/rt-gfx/src/input.rs:639",
        what: "PageUp/PageDown 在「只认 KEYUP」规则之前提前返回（两键共用同一个 if）",
        evidence: Evidence::MachineCode {
            doc: "74-按键触发时机核查.md",
            line: 360,
            addr: "0x423D4D",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:645",
        what: "PageUp 的 BacklogPrev 事件构造行（KEYDOWN 唯一出口）",
        evidence: Evidence::MachineCode {
            doc: "74-按键触发时机核查.md",
            line: 360,
            addr: "0x423D4D",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:647",
        what: "PageDown 的 BacklogNext 事件构造行（KEYDOWN 唯一出口）",
        evidence: Evidence::MachineCode {
            doc: "74-按键触发时机核查.md",
            line: 360,
            addr: "0x423D4D",
        },
    },    Behavior {
        location: "crates/rt-gfx/src/input.rs:714",
        what: "PageUp 的返回分支（`if matches!(code, PageUp)` 内层）",
        evidence: Evidence::MachineCode {
            doc: "74-按键触发时机核查.md",
            line: 342,
            addr: "0x423D4D",
        },
    },
    Behavior {
        location: "crates/rt-gfx/src/input.rs:726",
        what: "`match` 里的 PageUp | PageDown 兜底分支（提前返回后必然走不到，仅保穷尽性）",
        evidence: Evidence::Unverified {
            reason: "这是**死代码**：两个键已在函数开头的 if 里提前返回，match 永远收不到它们。\
                     保留分支只是为了让 match 穷尽、不留编译错误；\
                     语义上它不产生任何行为。之所以登记而不放进 NON_BEHAVIOR_SITES，\
                     是因为扫描器会命中这一行，且它涉及按键语义 —— \
                     万一日后有人删掉提前返回，这一行就会**变成活的**，必须有人复核。",
        },
    },

    // =====================================================================
    // 六、5 个最小模式（`task-11`：gameover / chaptertitle / menu /
    //     eyecatch / param）的输入消费点。
    //
    // 这 5 个模式共用 `modes/minimal.rs::run_mode` 的事件循环，各自只做
    // 「按键 → 状态转移」。原版每个模式的 `OnKeyDown` / `OnLButtonDown`
    // 都是 vtable 槽位（`[13]` / `[16]`），地址见各模块的文档表。
    // =====================================================================
    Behavior {
        location: "apps/desktop/src/modes/chaptertitle.rs:187",
        what: "章节标题：Enter / Esc / Space 都触发 `key_down()`（与 `Cancel`、`ToggleUi` 同路）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 200,
            addr: "0x40C550",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/chaptertitle.rs:191",
        what: "章节标题：任何左键**无条件**推进（`0x40C580` 不判 vk）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 201,
            addr: "0x40C580",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/gameover.rs:149",
        what: "GameOver：Esc 置 `leaving`（`0x40E950` 的 `cmp eax,1Bh`；`flags&1` 时已退场则不重放）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 188,
            addr: "0x40E950",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/gameover.rs:156",
        what: "GameOver：左键点按钮 360（`0x40E8F3` 的 `cmp [esp+4+arg_4],168h`）后按 `leaving` 退出",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 191,
            addr: "0x40E8F3",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/menu.rs:299",
        what: "菜单：Esc 请求关闭（`0x412D20` 的 `cmp arg,1Bh`；`flags & 0x2000000` 时忽略）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 210,
            addr: "0x412D20",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/menu.rs:301",
        what: "菜单：左键点按钮（91 Load / 92 Save / 93 Config / 94 回标题 / 95 回 ADV）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 212,
            addr: "0x412C00",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/eyecatch.rs:245",
        what: "过场插画：左键点按钮（104 Load / 105 Save / 106 Config / 107 回标题 / 108 继续）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 228,
            addr: "0x40E420",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/param.rs:275",
        what: "参数画面：Esc 请求关闭（`0x414260`，**仅在 `leaving` 时才生效**）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 238,
            addr: "0x414260",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/param.rs:282",
        what: "参数画面：左键点按钮 170（关闭）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 239,
            addr: "0x414170",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/minimal.rs:653",
        what: "5 个模式共用：按住 `SkipHeld` 时帧推进 ×10（原版 `GetAsyncKeyState(17)` 判 Ctrl）",
        evidence: Evidence::MachineCode {
            doc: "98-最小模式辅助函数建档.md",
            line: 122,
            addr: "0x4127F0",
        },
    },
];
/// A 组按钮的**点击 → 动作**映射（M1/M2/M3/M4 已同步）：
/// - `Auto` (`pabtn03`) 与 `✕` (`pabtn01`) 与 `↕` (`pabtn02`) 均已由 `docs/92` §4.3 / `docs/93` §4.3 机器码确认并接线。
pub const ADV_A_GROUP_CLICK_ACTIONS: &[Behavior] = &[
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7260",
        what: "ADV：A 组 `Auto` 按钮（pabtn03）点击 → 命中后调用 `toggle_auto()` 翻转自动标志并启用/重置 `AutoSpeed` 计时器（与 B 组共用）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 241,
            addr: "0x00424EB9",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7287",
        what: "ADV：A 组 `↕` 按钮（pabtn02）点击 → 命中后调用 `open_backlog()` 进入 Backlog（`sub_425BA0`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 242,
            addr: "0x00424EA8",
        },
    },
    Behavior {
        location: "apps/desktop/src/modes/adv/mod.rs:7260",
        what: "ADV：A 组 `✕` 按钮（pabtn01）点击 → 命中后翻转 `ui_visible` 切换 UI 显隐（与空格 / 右键 / B 组同调 `sub_42B010`）",
        evidence: Evidence::MachineCode {
            doc: "93-BC组按钮显示条件逆向.md",
            line: 243,
            addr: "0x00424E8B",
        },
    },
];

// ---------------------------------------------------------------------------
// 扫描命中但不是「玩家可见行为」的位置
// ---------------------------------------------------------------------------

/// 扫描器会命中、但**不是**玩家可见行为的位置。
///
/// 存在的理由：扫描器只认字面量形态，它分不清「这一行在决定玩家按键做什么」
/// 和「这一行只是把某几个事件从日志里排掉」。把后者硬塞进 `BEHAVIORS` 会让
/// 台账语义变浑；直接忽略又会让扫描器悄悄漏掉真行为。
///
/// 所以：**必须显式列出并写清为什么它不是行为**，而且
/// [`non_behavior_sites_are_real`] 会反向确认每一条都真的还能被扫到（防死条目）。
pub const NON_BEHAVIOR_SITES: &[(&str, &str)] = &[
    // ---- 2026-12-10 右键 PointerCancel 改造时补登记 ----
    (
        "apps/desktop/src/modes/interactive.rs:252",
        "演示模式的 `PointerLeave` 处理，同上：演示壳内部的指针状态，不对应原版任何行为。",
    ),
    (
        "apps/desktop/src/modes/title/state.rs:4472",
        "标题画面收到 `PointerCancel` 只记日志：标题没有 ADV 状态机（`0x40C550` 只认 Enter/Esc/Space 三个**键**），\
         右键属于另一条 vtable 槽、无证据，所以**不冒充键盘输入**，也不改任何状态。",
    ),
    (
        "apps/desktop/src/modes/title/state.rs:4478",
        "标题画面的 `ToggleAuto` 分支同样只记日志：标题没有「自动播放」概念（自动是 ADV 的对白推进模式）。",
    ),
    (
    "apps/desktop/src/modes/adv/mod.rs:5063",    "这是输入诊断日志的**过滤名单**（`if !matches!(event, Confirm | Up | Down | PointerMove { .. })` 才打印），\
     作用是避免按住方向键或高频移动鼠标时刷屏卡顿，不改变任何行为：被列出的事件照常往下面的 match 走。\
     真正的按键行为在 `mod.rs:2231`（Confirm 推进）、`mod.rs:2311`（PointerMove）与 `mod.rs:2663`/`2670`（选项框方向键 Up/Down），\
     均已单独登记。",
    ),
    // ---- 2026-12-17 docs/124：标题影片左键跳过 + 测试夹具里的输入事件（不是生产行为）----
    (
        "apps/desktop/src/modes/title/tests.rs:4409",
        "单测 real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed：验证 SkipHeld（Ctrl）在影片在屏时被吞掉；测试代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4416",
        "单测 real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed：验证 Confirm 在影片在屏时被吞掉（不穿透标题）；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4414",
        "单测 real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed：验证 Down 在影片在屏时被吞掉；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4422",
        "单测 real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed：验证 Esc（Cancel）跳过影片回标题；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4452",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：Confirm 不跳；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4453",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：Down 不跳；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4451",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：PointerCancel（右键）不跳；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4459",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：鼠标左键 Click 跳过 skippable 影片回标题；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4476",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：skippable=false 的影片 Click 不跳；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4481",
        "单测 real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc：skippable=false 的影片 Esc 不跳；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4551",
        "单测 real_album_play_movie_starts_full_screen_movie_and_returns_to_album：验证 Esc 跳过鉴赏影片回鉴赏；测试夹具代码，非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/tests.rs:4561",
        "单测 real_album_play_movie_starts_full_screen_movie_and_returns_to_album：第二段影片按 Esc 跳过回鉴赏；测试夹具代码，非生产行为。",
    ),
    // ---- 2026-12-18 docs/142：立绘淡入保活测试里的夹具输入 ----
    (
        "apps/desktop/src/modes/adv/mod.rs:11374",
        "测试夹具：`portrait_fade_keeps_the_frame_loop_alive_even_after_script_ends` 里调用 `scene.handle(InputEvent::Confirm)` 推进一页，\n\
         让脚本走到 `\\Face`→`\\Wait(0.03)`→End，以复现「剧本结束后立绘淡入停在半透明」的缺陷（docs/142）；\n\
         它不是生产输入路径（生产的 Confirm 推进在 mod.rs 的 handle 里，已另登记），仅测试用。",
    ),
    // ---- 2026-12-18 docs/147：Tab/BackTab 新变体导致的穷尽匹配 ignore 臂 ----
    (
        "apps/desktop/src/modes/interactive.rs:269",
        "交互演示模式（`--interactive` 调试壳）没有 Tab/Shift+Tab 语义：新 `InputEvent::Tab | BackTab` 变体只为穷尽匹配而忽略，不改任何状态。",
    ),
    (
        "apps/desktop/src/modes/title/state.rs:4510",
        "标题/CONFIG/ALBUM/SAVELOAD 等 title 模块界面没有 Tab 语义（原版 0x410AF0 case 9 只属舰内游走 map）：新 `InputEvent::Tab | BackTab` 变体在此仅为穷尽匹配忽略。",
    ),
    // ---- 2026-12-19 docs/164/168：PointerDown/PointerUp 新变体导致的穷尽匹配 ignore 臂 ----
    (
        "apps/desktop/src/modes/interactive.rs:272",
        "交互演示模式（`--interactive` 调试壳）不消费 PointerDown/PointerUp：新变体只为穷尽匹配忽略（仍消费 Click）；非游戏生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/state.rs:4513",
        "title 模块界面（标题/SAVELOAD/CONFIG/ALBUM/对话框等）只用合成的 Click；PointerDown/PointerUp 新变体在此仅为穷尽匹配忽略，非生产行为（map 由 AdvScene 地图闸门消费）。",
    ),
    (
        "apps/desktop/src/modes/interactive.rs:274",
        "交互演示模式（--interactive 调试壳）不消费 SLG 战斗原始键 InputEvent::SlgKey；为穷尽 match 忽略（docs/189）。非生产行为。",
    ),
    (
        "apps/desktop/src/modes/title/state.rs:4515",
        "标题/鉴赏等 title 模块界面不消费 SLG 战斗原始键 InputEvent::SlgKey；为穷尽 match 忽略（docs/189）。非生产行为。",
    ),
    (
        "apps/desktop/src/modes/debug/slg.rs:1790",
        "调试沙箱 --cam-script m2key 仅在 frame 3 注入 InputEvent::SlgKey(0x4D)（M）以走真实 SlgScene::handle 的预览装载分支（docs/239）；仅 debug-tools 自测驱动，不是原版输入映射，也不改变默认局。玩家入口是顶层 --slg-preview 与正常等待态 M 键（产品行为已由 scene.rs 的 M 键分支及单测覆盖）。",
    ),
    // docs/244：--debug adv-slg 的进程内输入注入（不是原版输入映射，也不经过 OS）
    (
        "apps/desktop/src/modes/debug/advslg.rs:503",
        "仅 debug-tools 的 --debug adv-slg 自测：ADV 对话页自动注入 InputEvent::Confirm 推进剧本（模拟玩家按 Enter，但直接走 AdvSession::handle，不经过 OS/鼠标/键盘）；不是玩家可见行为，不改变默认局。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:537",
        "仅 debug-tools 的 --debug adv-slg 自测：到达真实 SlgScene 等待态后注入 InputEvent::SlgKey(0x4D)（M）走生产输入入口装载预览；不是原版输入映射，只是自测驱动。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:562",
        "仅 debug-tools 的 --debug adv-slg 自测：预览装载后注入 InputEvent::Confirm 开始真实子集战斗（走 AdvSession::handle，不经过 OS）；不是玩家可见行为。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:589",
        "仅 debug-tools 的 --debug adv-slg --realjudge 自测（docs/251）：装载 `m2realjudge` 后注入 InputEvent::Confirm 开打真实战斗（走 AdvSession::handle → issue_all_attack 的 realjudge 分支）；不是原版输入映射，也不改变默认局。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:710",
        "仅 debug-tools 的 --debug adv-slg 自测：--interrupt-frames 支路注入 InputEvent::SlgKey(0x08)（Backspace）中途结束预览并返回 M1；不是原版输入映射。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:745",
        "仅 debug-tools 的 --debug adv-slg 自测：预览结束/返回 M1 等待后注入 InputEvent::Confirm 恢复默认 M1 进军/开打；不是玩家可见行为。",
    ),
    (
        "apps/desktop/src/modes/debug/advslg.rs:780",
        "仅 debug-tools 的 --debug adv-slg 自测：默认 M1 判定后注入 InputEvent::Confirm 继续 ADV 取指；不是玩家可见行为。",
    ),
];

// ---------------------------------------------------------------------------
// 文档间冲突台账（交叉验证）
// ---------------------------------------------------------------------------

/// 两份文档对同一件事给出相反结论。
///
/// 这种冲突**必须显式登记**，因为它是「证据链本身出问题」的唯一可见信号。
/// 登记了就由 [`doc_cross_validation`] 机械检查：两边都还在才算「已知冲突」，
/// 谁被修好了就得把这条删掉，否则 [`doc_cross_validation`] 会红。
#[derive(Debug, Clone, Copy)]
pub struct DocConflict {
    /// 冲突主题。
    topic: &'static str,
    /// 主张「原版会这么做」的一方：`(文档, 行, 该行必须含有的串)`。
    supports: (&'static str, u32, &'static str),
    /// 主张「原版不这么做」的一方。
    contradicts: (&'static str, u32, &'static str),
    /// 我们代码站在哪一边，为什么。
    resolution: &'static str,
}

/// 已知的文档间冲突。
pub const DOC_CONFLICTS: &[DocConflict] = &[DocConflict {
    topic: "原版是否消费鼠标滚轮",
    supports: ("39-Iks基础层核对.md", 1104, "0x004048A0"),
    contradicts: ("31-输入映射.md", 181, "不认"),
    resolution: "代码站在 docs/39 一边（window.rs:1104 → Wheel）。docs/39 §8.1 明确说 docs/31 关于滚轮的说法是「双重错误」，并给出真函数 0x004048A0 与 vtable +0x4C。docs/31:181 没有更正，属于**残留错误**，应报告给文档作者；本次不改 docs/。",
}];

// ---------------------------------------------------------------------------
// 仓储扫描基础设施
// ---------------------------------------------------------------------------
//
// # 为什么源码一律从 `git show HEAD:<path>` 读，而不是直接读工作区文件
//
// 这个台账记录的是「**已提交的代码**有什么行为」。工作区随时可能有人正在改
// （本仓库就长期有 3~4 个并行代理），如果读工作区：
//
// * 别人写到一半（甚至编译不过）的代码会让测试无缘无故变红；
// * 「行号漂移」和「别人刚敲了三个字符」混在一起，报错失去意义；
// * 更难堪的是：台账会**追着未提交的代码跑**，而那份代码最终可能被丢弃。
//
// 所以把口径钉死在 HEAD：**测试永远对着一个确定的、可复现的提交跑。**
// 工作区的未提交改动不归这个测试管（提交之后自然会跑到）。
//
// 代价：需要 `git` 可用。拿不到 HEAD 就**明确失败**，不静默降级成读工作区——
// 静默降级会让「我到底验的是哪份代码」变得不可知，那比红更糟。

/// 本台账编写时对应的提交。
///
/// 见 [`ledger_matches_head`]：HEAD 一变它就红，逼人重新核对行号。
///
/// # 为什么这条元检查是必要的
///
/// 「台账落后于 HEAD」是本设计**唯一无法自证**的失效模式：
/// 如果 HEAD 把某个行为挪了 3 行，而台账还指着旧行号，
/// [`behavior_locations_are_real`] 会红 —— 这没问题。
/// 但如果有人改了行为、行号**恰好没变**（改的是同一行），
/// 那所有测试都会绿，台账却在撒谎。
///
/// 所以再加一道：**HEAD 变了，台账就必须由人确认一次**。确认的动作就是
/// 把 `LEDGER_BASELINE_COMMIT` 改成新 commit —— 改动本身出现在 diff 里，
/// 审阅的人一眼就能看到「哦，他核对过了」。
pub const LEDGER_BASELINE_COMMIT: &str = "61946a2";

/// 仓库根目录（`apps/desktop` 往上两级）。
fn repo_root() -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.pop(); // apps
    p.pop(); // 仓库根
    p
}

/// 跑一条 git 命令，返回 stdout。失败就带着 stderr 一起 panic。
fn git(args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(repo_root())
        .output()
        .unwrap_or_else(|e| panic!("执行 git 失败（这个测试需要 git 在 PATH 里）：{e}"));
    if !out.status.success() {
        panic!(
            "git {:?} 失败：{}",
            args,
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// 当前 HEAD 的短 hash。
fn head_commit() -> String {
    git(&["rev-parse", "--short=7", "HEAD"]).trim().to_string()
}

/// 从 HEAD 读一个文件成行。**统一按 `\n` 切、去掉行尾 `\r`。**
///
/// 行号口径与编辑器 / `grep -n` 一致。
fn read_lines_at_head(path: &str) -> Vec<String> {
    let s = git(&["show", &format!("HEAD:{path}")]);
    s.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect()
}

/// 读一个**工作区**文件成行（只用于 `docs/`：文档没有未提交改动时等价于 HEAD）。
fn read_lines(p: &Path) -> Vec<String> {
    let s = std::fs::read_to_string(p).unwrap_or_else(|e| panic!("读不到 {}：{e}", p.display()));
    s.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
        .collect()
}

/// 参与扫描的源码文件（相对仓库根的 `/` 分隔路径，排序稳定）。
///
/// 范围：`crates/**/*.rs` + `apps/desktop/src/**/*.rs`，**内容取自 HEAD**。
fn scanned_files() -> Vec<(String, Vec<String>)> {
    let listing = git(&[
        "ls-tree",
        "-r",
        "--name-only",
        "HEAD",
        "--",
        "crates",
        "apps/desktop/src",
    ]);
    let mut out = Vec::new();
    for rel in listing.lines() {
        let rel = rel.trim().replace('\\', "/");
        if !rel.ends_with(".rs") {
            continue;
        }
        // 与工作区版一致的排除规则
        if rel.contains("/tests/")
            || rel.contains("/benches/")
            || rel.contains("/examples/")
            || rel.contains("/testdata/")
        {
            continue;
        }
        let lines = read_lines_at_head(&rel);
        out.push((rel, lines));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}


/// `#[cfg(test)]` 区域从哪一行开始（0 基）。没有就返回 `lines.len()`。
///
/// 判据与 `no_hardcoded_resources.rs` 保持一致：找到 `mod tests {`，往上跳过空行，
/// 如果上一行是 `#[cfg(test)]`，从这里开始算测试区。
fn cfg_test_start(lines: &[String]) -> usize {
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        if !(t.starts_with("mod tests {")
            || t.starts_with("pub mod tests {")
            || t.starts_with("mod tests{"))
        {
            continue;
        }
        let mut k = i;
        while k > 0 {
            k -= 1;
            if lines[k].trim().is_empty() {
                continue;
            }
            return if lines[k].trim_start().starts_with("#[cfg(test)]") {
                k
            } else {
                lines.len()
            };
        }
        return lines.len();
    }
    lines.len()
}

/// 去掉注释与字符串字面量，只留**代码**。
///
/// 为什么必须去：`input.rs` 的注释里大量出现 `InputEvent::Cancel` / `KeyCode::F11`，
/// 而**注释里提到某个变体往往正是因为它没被实现**（比如现在 `input.rs:555-556`
/// 就在解释右键为什么返回 `None`）。不去掉的话扫描器会被「说明这件事是错的」
/// 的注释喂饱，反过来看不见真正的代码。
fn code_only(line: &str) -> String {
    let b: Vec<char> = line.chars().collect();
    let n = b.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    while i < n {
        let c = b[i];
        // 行注释
        if c == '/' && i + 1 < n && b[i + 1] == '/' {
            break;
        }
        // 字符串字面量
        if c == '"' {
            i += 1;
            while i < n {
                if b[i] == '\\' {
                    i += 2;
                    continue;
                }
                if b[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // 字符字面量（只处理 'a' / '\n' 这种短的，避免把生命周期 'static 吃掉）
        if c == '\'' {
            if let Some(rel) = b[i + 1..].iter().position(|&x| x == '\'') {
                if rel <= 3 {
                    i += rel + 2;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// 扫描器认的四种「键鼠映射」形态。
const INPUT_FAMILIES: &[&str] = &["KeyCode", "MouseButton", "WindowEvent", "InputEvent"];

/// 台账里那些**行内不一定带 `家族::名字`** 的条目允许出现的额外标记。
///
/// 这些行决定行为，但形态不是「变体 → 变体」（`how` 一类的辅助函数、
/// `_ => None` 兜底、级联里的 `if` 判断）。列出来是为了让
/// [`behavior_locations_are_real`] 既不误报，又能拒绝「指向空白行」的假条目。
const EXTRA_BEHAVIOR_MARKERS: &[&str] = &[
    "_ => None",
    "exit_on_escape",
    "hover",
    "MENU_BUTTON_FORWARD",
    "handle_cancel",
    "cursor_hot_rects",
    "push_buttons",
    "hit_test",
    "ui_visible",
    "auto_mode",
    "menu_open",
    "request_open",
    "select(",
    "select_aw_slot",
    // ---- 2026-12（`7b664ec` → `b5ec309`）新增的行为位置 ----
    //
    // 这些行同样「决定玩家看到什么」，但形态不是「变体 → 变体」，
    // 所以扫描器抓不到、下面的行内形态检查也需要显式放行。
    //
    // **每一条都对应一条已在账的 `Behavior`**，不是为了消噪点而加的：
    // 加到这里而不加 `Behavior` 才是消噪点（那会让检查对它们睁一只眼闭一只眼）。
    "busy(",              // adv（逐帧开关的判据）
    "wait_left",          // adv（`\Wait` 停等倒计时 / 停等期间不吃回车）
    "Advance::Wait",      // adv（驱动层把停顿交给表现层）
    "transition_pending", // adv（过渡还没开始那一帧也要继续逐帧）
    "fade_running",       // adv::effects（「在淡」的判据）
    "exit_requested",     // title::state（退出按钮 → 置位）
    "take_exit_request",  // title::mod（宿主读位）
    "request_exit",       // title::mod / rt-gfx（帧末关窗）
    // ---- 2026-12（`e45ba1f`）新增 ----
    // 跨文件跳转的观测落点。它不是「输入家族」形态，但决定玩家走哪条剧情线。
    "jumps.push",         // adv_driver（`\>` 目标按序入账）
    // ---- 2026-12（`2047105`）新增 ----
    // 下面两条都是「新游戏链路」的决策点：不是输入家族形态，
    // 但决定玩家点「新游戏」之后进哪、以及能不能查证。
    "TITLE_BUTTON_NEW",   // title/state（buttonID 1 → 切模式）
    "fn run(kind: SceneKind)",  // debug/router（场景路由诊断输出）
    // ---- 2026-12（M1–M4 / e8c4e91）新增 ----
    "Visible::for_adv",   // adv（A/B 组与 ShipWalk/Story 按钮栏显隐）
    "toggle_auto",        // adv（A/B 组 Auto 按钮点击）
    "hit.icon",           // adv（A/B 组 ↕ / C 组未实现点击日志分派）
    "tick_auto_advance",  // adv（auto_mode 计时器推进）
    "shot_pending",       // adv（GA_SHOT_DIR 保活 1 帧写盘）
    // 原来是 `MENU_MASK_PRM`（按名字特判 + 硬编码 640×480 的一张 1×1 贴图）。
    // `.prm` 接线后那条路径已删，遮罩改为 `.rat` 引用解析出的纯色四边形，
    // 落点是 `sprites()` 里查 `ids` **之前**的那条分流。
    "quad.solid",         // adv/menu（pqeff00.prm 遮罩 → SpriteDraw::solid）
    "saveload_button_target", // router（pfscr00/pfscr10 按钮 210..242 分发）
    // ---- 2026-12（Step 3 Batch 3 / e98d7a1）新增 ----
    "in_backlog",            // adv（Esc ① 关闭 backlog）
    "open_backlog",          // adv（A/B 组 ↕ 打开 backlog）
    "advance_from_input",    // adv（A/B 组 slot 0 翻页光标点击推进）
    "close_backlog",         // adv（C 组 ↰ 关闭 backlog）
    "backlog.prev",          // adv（C 组 ↑ 向上滚动历史）
    "backlog.next",          // adv（C 组 ↓ 向下滚动历史）
    // ---- 2026-12（`5ac62b9`）新增 ----
    "set_ui_visible",        // adv（Esc ② 打开 UI）
];

/// 一处扫描命中。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    /// 相对路径。
    file: String,
    /// 1 基行号。
    line: u32,
    /// `家族::名字`，如 `KeyCode::Space`。
    symbol: String,
}

/// 扫全部生产代码，返回命中列表。
fn scan_input_sites() -> Vec<Hit> {
    let mut hits = Vec::new();
    for (rel, lines) in scanned_files() {
        let cut = cfg_test_start(&lines);
        for (i, raw) in lines.iter().enumerate().take(cut) {
            let code = code_only(raw);
            if code.is_empty() {
                continue;
            }
            let mut rest = code.as_str();
            while let Some(pos) = rest.find("::") {
                let head = &rest[..pos];
                let id_start = head
                    .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .map_or(0, |x| x + 1);
                let family = &head[id_start..];
                let tail = &rest[pos + 2..];
                let id_end = tail
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(tail.len());
                let name = &tail[..id_end];
                if INPUT_FAMILIES.contains(&family) && !name.is_empty() {
                    hits.push(Hit {
                        file: rel.clone(),
                        line: i as u32 + 1,
                        symbol: format!("{family}::{name}"),
                    });
                }
                rest = &rest[pos + 2..];
            }
        }
    }
    hits.sort();
    hits.dedup();
    hits
}

/// `location` → `(文件, 行号)`。
fn split_location(loc: &str) -> (&str, u32) {
    let (f, l) = loc
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("location 格式必须是 `文件:行`，实际 {loc}"));
    (
        f,
        l.parse()
            .unwrap_or_else(|_| panic!("location 行号不是数字：{loc}")),
    )
}

/// ★ **A 组三个按钮必须逐项都有「点击→动作」台账条目**。
///
/// # 为什么需要这条（变异验证发现的实际盲点）
///
/// 我把 `ADV_A_GROUP_CLICK_ACTIONS` 里的 `Auto` 那一条**整条删掉**做变异验证，
/// 结果 **18 条测试全绿** —— 因为其他测试只是**遍历**这个数组，
/// 遍历一个「少了一条」的数组不会报错。
///
/// ⇒ **遍历 ≠ 覆盖。** 少一条台账，所有 `for b in ...` 照常跑，什么都不会红。
///
/// # 这条断言怎么补洞
///
/// `ADV_A_GROUP_BUTTONS` 是**几何证据表**（`docs/56` 逐行证过，3 条），
/// `ADV_A_GROUP_CLICK_ACTIONS` 是**行为台账**（全部 Unverified）。
/// 两者必须**一一对应**：既然 geometrically 存在三个按钮，
/// 就不能只在台账里登记两个 —— 那样第三个的「点击没实现」就被静默丢掉了。
///
/// 匹配方式：几何表的 `("pabtn03", …)` 对应台账 `what` 里含 `` `pabtn03` `` 的那条。
#[test]
fn every_a_group_button_has_a_click_ledger_entry() {
    assert_eq!(
        ADV_A_GROUP_CLICK_ACTIONS.len(),
        ADV_A_GROUP_BUTTONS.len(),
        "A 组几何表有 {} 个按钮，但点击台账只有 {} 条。\n\
         少一条意味着那个按钮的「点击 → 动作」连「未验证」都没登记，\n\
         会被静默忽略（遍历数组的测试不会发现少了元素）。\n\
         几何表：{:?}\n\
         台账 what：{:?}",
        ADV_A_GROUP_BUTTONS.len(),
        ADV_A_GROUP_CLICK_ACTIONS.len(),
        ADV_A_GROUP_BUTTONS
            .iter()
            .map(|(n, _, _)| *n)
            .collect::<Vec<_>>(),
        ADV_A_GROUP_CLICK_ACTIONS
            .iter()
            .map(|b| b.what)
            .collect::<Vec<_>>(),
    );

    for (name, _doc, _line) in ADV_A_GROUP_BUTTONS {
        // 匹配 `what` 里出现这个名字即可 —— 不假定被什么包围。
        //
        // ⚠ 第一版要求 `what` 含 `` `pabtn03` ``（反引号包裹），
        // 实测**立刻红了**：台账里写的是「A 组 `Auto` 按钮（pabtn03）」，
        // 用的是全角括号不是反引号。
        //
        // 这不是台账写错，是我的判据太脆 —— 把一个**排版细节**当成了契约。
        // 改成「名字作为子串出现」即可，既不放松「必须登记」，也不再挑剔格式。
        assert!(
            ADV_A_GROUP_CLICK_ACTIONS
                .iter()
                .any(|b| b.what.contains(name)),
            "几何表里有 `{name}`，但点击台账里没有任何 `what` 提到它。\n\
             每个有几何证据的按钮都必须在台账里有一条对应的「点击做什么」，\n\
             哪怕结论是「未实现」——**不许因为没做就不登记**。\n\
             现有台账：{:?}",
            ADV_A_GROUP_CLICK_ACTIONS
                .iter()
                .map(|b| b.what)
                .collect::<Vec<_>>(),
        );
    }
}

/// 台账里所有被占用的 `(文件, 行号)`。
fn registered_sites() -> BTreeSet<(String, u32)> {
    BEHAVIORS
        .iter()
        .chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES)
        .map(|b| {
            let (f, l) = split_location(b.location);
            (f.to_string(), l)
        })
        .chain(NON_BEHAVIOR_SITES.iter().map(|(loc, _)| {
            let (f, l) = split_location(loc);
            (f.to_string(), l)
        }))
        .collect()
}

// ---------------------------------------------------------------------------
// 元检查：台账是否还跟得上 HEAD
// ---------------------------------------------------------------------------

/// **HEAD 变了，台账就必须由人确认一次。**
///
/// 「台账落后于 HEAD」是本设计唯一无法自证的失效模式：如果有人在改了行为
/// **但行号恰好没变**（改的就是同一行），所有其它测试都会绿，台账却在撒谎。
///
/// 所以再加一道：`LEDGER_BASELINE_COMMIT` 必须等于当前 HEAD 的前 7 位。
/// 变红时的处理**不是**改一个常量了事，而是：
///
/// 1. 看 `git diff <旧>..<新> -- <台账里引用的文件>` 改了什么；
/// 2. 逐条确认台账里的「行为描述」是否还成立；
///    —— 行号变了要改行号；**行为变了要改描述**（见模块文档）。
/// 3. 确认完了再把 `LEDGER_BASELINE_COMMIT` 改成新 HEAD。
///
/// 这个「改常量」的动作会出现在 diff 里，审阅的人一眼能看到「他核对过了」。
#[test]
fn ledger_matches_head() {
    let head = head_commit();
    let baseline = LEDGER_BASELINE_COMMIT;

    // ---------------------------------------------------------------------
    // 为什么不再用 `assume(head == baseline)`
    // ---------------------------------------------------------------------
    //
    // 最初的判据是 `assert_eq!(head, LEDGER_BASELINE_COMMIT)`。**它在逻辑上不可能成立**：
    // baseline 只能写在**提交之前**，而提交本身会产生新 hash ——
    // 于是「提交后的那份文件」永远满足不了自己的断言。
    //
    // 实测 7 个提交（`7b664ec` … `bd6145e`）**没有一个**满足，全部是
    // 「工作区绿、HEAD 红」。这不是它们改坏了，是判据形状错了。
    //
    // 新判据保留**原意**（代码一改就逼人复核台账），去掉**不可能的部分**：
    //
    //   ① baseline 必须确实存在于仓库（不是随手编的字符串）
    //   ② baseline 必须是 HEAD 的祖先（顺序不能反 —— 那说明台账指着未来）
    //   ③ baseline..HEAD 之间 **`crates/` 与 `apps/desktop/src/` 必须无 diff**
    //      ⇒ 只要有代码改动，这条就红，人必须复核台账
    //
    // 这样一来：提交本身（改 docs/tests）不会再让等式破裂，
    // 而**真正的风险**（代码变了台账没跟上）依然被拦住。
    // ---------------------------------------------------------------------

    // ① baseline 是个真实提交
    let resolve = std::process::Command::new("git")
        .args(["rev-parse", "--verify", &format!("{baseline}^{{commit}}")])
        .current_dir(repo_root())
        .output()
        .expect("执行 git 失败（这个测试需要 git 在 PATH 里）");
    assert!(
        resolve.status.success(),
        "\n\n`LEDGER_BASELINE_COMMIT = \"{baseline}\"` **不是一个真实提交**。\n\
         \n台账基准必须是仓库里真实存在的提交（不是随手编的短串）。\n\
         \n当前 HEAD 是 `{head}`。"
    );

    // ② baseline 必须是 HEAD 的祖先
    let is_ancestor = std::process::Command::new("git")
        .args(["merge-base", "--is-ancestor", baseline, "HEAD"])
        .current_dir(repo_root())
        .output()
        .expect("执行 git 失败");
    assert!(
        is_ancestor.status.success(),
        "\n\n台账基准 `{baseline}` **不是当前 HEAD `{head}` 的祖先**。\n\
         \n这通常意味着：\n\
         \n  · 台账指向了一个还没合并的分支，或\n\
         \n  · 仓库被 rebase / reset 过，历史被改写\n\
         \n请确认台账核对的是**已经发生过的**代码状态。"
    );

    // ③ baseline..HEAD 之间代码必须无改动 —— 这是整条断言的**实质**
    let diff = git(&[
        "diff",
        "--name-only",
        &format!("{baseline}..HEAD"),
        "--",
        "crates/",
        "apps/desktop/src/",
    ]);
    let changed: Vec<&str> = diff.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    assert!(
        changed.is_empty(),
        "\n\n台账基准是 `{baseline}`，当前 HEAD 是 `{head}`，\
         两者之间有 **{} 个代码文件变了**：\n\
         \n{}\n\
         \n这不一定错误，但**必须人工确认一次**：\n\
         \n  1. git diff {baseline}..{head} -- crates apps/desktop/src\n\
         \n  2. 逐条检查 BEHAVIORS 里的行为描述是否还成立：\n\
         \n     行号漂移     ⇒ 把 location 改成新行号\n\
         \n     行为真变了   ⇒ **改 what 和 evidence**（不能只改行号，\n\
         \n                     那是用新位置掩盖旧错误）\n\
         \n     行为被删了   ⇒ 把那条从台账里删掉\n\
         \n  3. 全部复核完后把 `LEDGER_BASELINE_COMMIT` 改成 \"{head}\"\n\
         \n     （改动会出现在 diff 里，审阅的人能看到「他核对过了」）",
        changed.len(),
        changed
            .iter()
            .map(|f| format!("  · {f}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
}

/// ★ 台账判据本身的自检：`baseline` 指向的提交里，台账文件必须存在。
///
/// # 为什么需要这条
///
/// 新判据（见 [`ledger_matches_head`]）依赖「baseline 是个真实提交」。
/// 如果 baseline 指到一个**台账文件还不存在**的提交（比如台账刚建的那个提交
/// 的前一个），`git diff` 会退化成「整个文件都是新增」，其余检查照样能过，
/// 但语义是错的。
///
/// 这条把那个边界钉死。
#[test]
fn ledger_baseline_commit_has_a_ledger() {
    let baseline = LEDGER_BASELINE_COMMIT;
    let out = std::process::Command::new("git")
        .args([
            "show",
            &format!("{baseline}:apps/desktop/tests/behavior_evidence.rs"),
        ])
        .current_dir(repo_root())
        .output()
        .expect("执行 git 失败");
    assert!(
        out.status.success(),
        "\n\n`LEDGER_BASELINE_COMMIT = \"{baseline}\"` 指向的提交里\
         **没有 `apps/desktop/tests/behavior_evidence.rs`**。\n\
         \n基准提交必须是台账文件**已经存在**的提交。\n\
         否则「基准」没有意义 —— 它核对的状态不包括台账本身。"
    );
}




/// 每条 `location` 都要真的存在，且那一行要真的像在写输入相关的东西。
///
/// 这条专治「台账写了但代码已经删了」和「行号漂移」——代码一重构，
/// 738 行的 `adv/mod.rs` 就能让全部行号错位，而错的行号看起来和没错的一样。
#[test]
fn behavior_locations_are_real() {
    let mut bad = Vec::new();
    let mut all: Vec<&Behavior> = BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES).collect();
    for b in all.drain(..) {
        let (file, line) = split_location(b.location);
        let lines = read_lines_at_head(file);
        if line == 0 || line as usize > lines.len() {
            bad.push(format!(
                "{}（{}）行号越界：文件只有 {} 行",
                b.location,
                b.what,
                lines.len()
            ));
            continue;
        }
        let code = code_only(&lines[line as usize - 1]);
        let looks_right = INPUT_FAMILIES.iter().any(|f| code.contains(f))
            || EXTRA_BEHAVIOR_MARKERS.iter().any(|m| code.contains(m));
        if !looks_right {
            bad.push(format!(
                "{}（{}）那一行不像输入相关代码：{:?}",
                b.location,
                b.what,
                lines[line as usize - 1].trim()
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "台账里有 {} 条位置的代码已经不在了 / 行号漂移：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}

/// 每条 `MachineCode` / `Resource` 引用的文档行都**真的存在**，
/// 而且**那一行真的提到你宣称的地址**。
///
/// 这是整套审计的根：行号一漂，所有「有证据」全是假的，而从输出上看不出来。
#[test]
fn evidence_citations_are_real() {
    let root = repo_root().join("docs");
    let mut bad = Vec::new();

    let mut check = |doc: &str, line: u32, what: &str, token: Option<&str>| {
        let p = root.join(doc);
        if !p.exists() {
            bad.push(format!("{what}：文档 {doc} 不存在"));
            return;
        }
        let lines = read_lines(&p);
        if line == 0 || line as usize > lines.len() {
            bad.push(format!(
                "{what}：{doc}:{line} 行号越界（文件 {} 行）",
                lines.len()
            ));
            return;
        }
        let text = &lines[line as usize - 1];
        if let Some(tok) = token {
            if !text.to_lowercase().contains(&tok.to_lowercase()) {
                bad.push(format!(
                    "{what}：{doc}:{line} 里找不到 `{tok}`，实际内容是：{}",
                    text.trim()
                ));
            }
        }
    };

    for b in BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES) {
        match b.evidence {
            Evidence::MachineCode { doc, line, addr } => check(doc, line, b.what, Some(addr)),
            Evidence::Resource { doc, line } => check(doc, line, b.what, None),
            Evidence::Unverified { .. } => {}
        }
    }
    for (name, doc, line) in ADV_A_GROUP_BUTTONS {
        check(doc, *line, name, Some("pabtn"));
    }

    assert!(
        bad.is_empty(),
        "有 {} 条证据引用是假的（行号漂移 / 地址对不上）：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}

/// `Unverified` 的理由必须 ≥ [`MIN_UNVERIFIED_REASON_LEN`] 字。
///
/// 「TODO」「未确认」这种一句话理由等于没写：下一个接手的人还是不知道从哪继续。
#[test]
fn unverified_entries_explain_themselves() {
    let mut bad = Vec::new();
    for b in BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES) {
        if let Evidence::Unverified { reason } = b.evidence {
            let n = reason.chars().count();
            if n < MIN_UNVERIFIED_REASON_LEN {
                bad.push(format!(
                    "{}（{}）理由只有 {} 字，至少要 {} 字：{:?}",
                    b.location, b.what, n, MIN_UNVERIFIED_REASON_LEN, reason
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "有 {} 条未验证项没写清理由：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}

/// 每条行为的 `what` 与 `Unverified` 理由都不许为空 / 占位。
#[test]
fn entries_are_not_placeholders() {
    let mut bad = Vec::new();
    for b in BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES) {
        if b.what.chars().count() < 6 {
            bad.push(format!("{} 的 what 太短：{:?}", b.location, b.what));
        }
        if let Evidence::Unverified { reason } = b.evidence {
            for word in ["TODO", "todo", "FIXME", "待补", "占位符…"] {
                if reason.contains(word) {
                    bad.push(format!("{} 的理由含占位符 `{word}`", b.location));
                }
            }
        }
    }
    assert!(bad.is_empty(), "有占位条目：\n  {}", bad.join("\n  "));
}

/// 同一个 `(location, what)` 不许登记两次。
///
/// 重复登记会让报告计数虚高，也会让「删掉一条就红」的变异验证变得不灵敏。
#[test]
fn registry_has_no_duplicate_entries() {
    let mut seen = BTreeSet::new();
    let mut dup = Vec::new();
    for b in BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES) {
        if !seen.insert((b.location, b.what)) {
            dup.push(format!("{}  {}", b.location, b.what));
        }
    }
    assert!(dup.is_empty(), "台账里有重复条目：\n  {}", dup.join("\n  "));
}

// ---------------------------------------------------------------------------
// 测试 2：扫描器 —— 台账之外不许有键鼠映射
// ---------------------------------------------------------------------------

/// 扫描器找出来的每一处键鼠映射，都必须能在台账（或 [`NON_BEHAVIOR_SITES`]）里找到。
///
/// **这是「以后不用靠用户发现」的真正机制。** 新加一个 `KeyCode::X => ...`，
/// 台账里没有对应条目，CI 立刻红，逼人交代证据。
///
/// 匹配粒度是 `(文件, 行号)`：台账登记的就是「这一行在决定玩家按键做什么」，
/// 换行就会红，逼人回头确认证据还在不在。
#[test]
fn scanned_sites_are_all_registered() {
    let known = registered_sites();
    let unregistered: Vec<_> = scan_input_sites()
        .into_iter()
        .filter(|h| !known.contains(&(h.file.clone(), h.line)))
        .collect();
    if unregistered.is_empty() {
        return;
    }
    let mut msg = String::new();
    for h in &unregistered {
        msg.push_str(&format!("  {}:{}  {}\n", h.file, h.line, h.symbol));
    }
    panic!(
        "扫描器找到 {} 处键鼠映射，台账里没有登记：\n{}\
         \n每一条都要在 `BEHAVIORS` 里加条目，写清 `what` 与 `evidence`；\
         \n如果它确实不是玩家可见行为，就加到 `NON_BEHAVIOR_SITES` 并写清为什么。\
         \n真查不到证据就标 `Unverified` 并写清卡在哪 —— **不许为了变绿而放宽。**",
        unregistered.len(),
        msg
    );
}

/// [`NON_BEHAVIOR_SITES`] 里的每一条都必须**真的还能被扫到**，且理由够长。
///
/// 否则它就是一条「代码早改过了」的死条目，只会让人误以为那里还有东西要看。
#[test]
fn non_behavior_sites_are_real() {
    let hits: BTreeSet<(String, u32)> = scan_input_sites()
        .into_iter()
        .map(|h| (h.file, h.line))
        .collect();
    let mut bad = Vec::new();
    for (loc, why) in NON_BEHAVIOR_SITES {
        let (f, l) = split_location(loc);
        if !hits.contains(&(f.to_string(), l)) {
            bad.push(format!("{loc} 已经扫不到了（代码改过？），请删掉这条"));
        }
        if why.chars().count() < MIN_UNVERIFIED_REASON_LEN {
            bad.push(format!("{loc} 的说明太短，没说清为什么不是行为"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n  "));
}

/// 反向校验：扫描器本身没瞎。
///
/// 一个「什么都不报」的扫描器和「代码是干净的」在输出上完全一样，
/// 那是最危险的失败模式。所以下面这些下界必须成立。
#[test]
fn scan_is_not_blind() {
    let files = scanned_files();
    assert!(
        files.len() >= 100,
        "只扫到 {} 个 .rs 文件，太少 —— 扫描根目录是不是坏了？",
        files.len()
    );

    let hits = scan_input_sites();
    assert!(
        hits.len() >= 60,
        "只找到 {} 处键鼠映射，明显偏少 —— 扫描器是不是坏了？",
        hits.len()
    );

    let hit_files: BTreeSet<&str> = hits.iter().map(|h| h.file.as_str()).collect();
    for expected in [
        "crates/rt-gfx/src/input.rs",
        "crates/rt-gfx/src/window.rs",
        "apps/desktop/src/modes/adv/mod.rs",
        "apps/desktop/src/modes/adv/menu.rs",
        "apps/desktop/src/modes/title/state.rs",
        "apps/desktop/src/modes/interactive.rs",
    ] {
        assert!(
            hit_files.contains(expected),
            "扫描器在 {expected} 里一个键鼠映射都没找到 —— 那 6 个文件是已知的输入处理点，\
             这里为空说明扫描器瞎了。已知命中文件：{hit_files:?}"
        );
    }

    // 物理键层面的 14 个键码必须都在（`docs/31` §3.1 那张表的代码侧）。
    let symbols: BTreeSet<&str> = hits.iter().map(|h| h.symbol.as_str()).collect();
    for k in [
        "KeyCode::ArrowUp",
        "KeyCode::ArrowDown",
        "KeyCode::ArrowLeft",
        "KeyCode::ArrowRight",
        "KeyCode::Enter",
        "KeyCode::Space",
        "KeyCode::KeyA",
        "KeyCode::PageUp",
        "KeyCode::PageDown",
        "KeyCode::Escape",
        "KeyCode::ControlLeft",
        "KeyCode::ControlRight",
        "MouseButton::Left",
        "MouseButton::Right",
    ] {
        assert!(
            symbols.contains(k),
            "扫描器没找到 {k} —— 输入层少了一个键，或者扫描器瞎了"
        );
    }

    // 测试区必须真的被排除掉：`#[cfg(test)]` 里有大量 `KeyCode::` 调用。
    let test_region_hits = files
        .iter()
        .map(|(_, lines)| {
            let cut = cfg_test_start(lines);
            lines[cut..]
                .iter()
                .map(|l| code_only(l))
                .filter(|c| INPUT_FAMILIES.iter().any(|f| c.contains(f)))
                .count()
        })
        .sum::<usize>();
    assert!(
        test_region_hits > 20,
        "测试区里只找到 {test_region_hits} 处输入引用 —— 说明排除了一个本来就空的区域，\
         这个反向校验没有意义"
    );
}

/// 词法器本身的行为被钉住：**看得见代码，看不见注释。**
///
/// 这一条防的是「把 `code_only` 写坏了」：如果注释没被剥掉，`input.rs` 里
/// 大量「这个键我们不认」「右键为什么是空操作」的注释会把扫描结果撑大，
/// 看起来一切正常。
#[test]
fn lexer_sees_code_but_not_comments() {
    assert_eq!(code_only("KeyCode::Space => x"), "KeyCode::Space => x");
    assert_eq!(code_only("// KeyCode::Space"), "");
    assert_eq!(code_only("let a = 1; // InputEvent::Cancel"), "let a = 1; ");
    assert_eq!(
        code_only(r#"println!("InputEvent::Quit"); KeyCode::Enter"#),
        "println!(); KeyCode::Enter"
    );
    // 生命周期不能被当成字符字面量吃掉
    assert_eq!(code_only("fn f<'a>(x: &'a str)"), "fn f<'a>(x: &'a str)");
    assert_eq!(code_only("'\\n' => KeyCode::Enter"), " => KeyCode::Enter");
}

// ---------------------------------------------------------------------------
// Action 变体证据（`crates/rt-vm/src/action.rs`）
// ---------------------------------------------------------------------------

/// 一个 VM 动作变体的证据。
///
/// # 为什么复用 [`Evidence`] 而不是自己定义一套 `doc`/`line`/`token`
///
/// 一开始这张表有自己的三字段（`doc`/`line`/`token`），结果 `Action::Finished`
/// 一出现就卡住了：它是**移植侧哨兵**，既没有机器码也没有资源行，
/// 那三个字段一个都填不了。
///
/// 于是想把结构改成「可证明 / 不可证明」两种形态 —— 那就是在重新发明
/// [`Evidence`]。所以直接复用：`Evidence::MachineCode` 的 `addr` 字段
/// 本来就是「必须出现在那一行上的串」，语义与 `token` 完全一样。
///
/// 好处：`Finished` 用 `Evidence::Unverified` 就能表达，校验逻辑也不用写第二份。
#[derive(Debug, Clone, Copy)]
pub struct ActionEvidence {
    /// 变体名，**必须真的在 `action.rs` 的 `enum Action` 里**。
    variant: &'static str,
    /// 证据。`MachineCode{addr}` 里的 `addr` 就是「那一行必须含有的串」。
    evidence: Evidence,
}

/// VM 动作变体的证据台账。
///
/// # 为什么需要单独一张表
///
/// `Action` 是「脚本能要求引擎做的事」的全集 —— 也就是**玩家最终会看到什么**
/// 的上游。一个 `Action` 变体如果没有任何文档能证明它的存在，
/// 那它就是移植侧发明的，玩家看到的效果也就没有原版依据。
///
/// # 为什么不用「变体名出现在 docs 里」这种弱判据
///
/// 试过，**不行**。18 个变体名全都在 docs 里出现过，但其中好几个是**撞词**：
///
/// * `Other` 出现在 `52-存档格式.md`（讨论存档里的 `Other` 字段，与 VM 无关）
/// * `Unknown` 出现在 `03-图像格式规格.md`（讨论调色板未知项）
/// * `Exit` 出现在 31 份文档里，绝大多数指「退出程序」而不是 `\Exit` 指令
///
/// 用「名字出现过」当判据 ⇒ 18/18 全绿 ⇒ **什么都没证明**，比没有测试更糟，
/// 因为它会让人以为查过了。所以这里坚持**盯行号 + 盯 token**，
/// 而且是 IDA 反汇编地址或指令名这种撞不了车的东西。
pub const ACTION_EVIDENCE: &[ActionEvidence] = &[
    ActionEvidence { variant: "Dialogue", evidence: Evidence::MachineCode { doc: "04-脚本与音频规格.md", line: 273, addr: "@1(" } },
    ActionEvidence { variant: "ShowFace", evidence: Evidence::MachineCode { doc: "07-脚本指令语义.md", line: 49, addr: "\\Face(" } },
    ActionEvidence { variant: "PlayBgm", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 262, addr: "\\Bgm(" } },
    ActionEvidence { variant: "PlayVoice", evidence: Evidence::MachineCode { doc: "04-脚本与音频规格.md", line: 307, addr: "\\Voice" } },
    ActionEvidence { variant: "PlaySe", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 264, addr: "sub_41FD10" } },
    ActionEvidence { variant: "SeStateChg", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 284, addr: "sub_4209D0" } },
    ActionEvidence { variant: "Wait", evidence: Evidence::MachineCode { doc: "04-脚本与音频规格.md", line: 313, addr: "\\Wait" } },
    ActionEvidence { variant: "Choice", evidence: Evidence::MachineCode { doc: "08-脚本控制流.md", line: 582, addr: "@(ss" } },
    ActionEvidence { variant: "SceneChange", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 248, addr: "sub_41F460" } },
    ActionEvidence { variant: "SceneChg", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 109, addr: "sub_424010" } },
    ActionEvidence { variant: "GFade", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 252, addr: "sub_41F520" } },
    ActionEvidence { variant: "GCut", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 116, addr: "sub_429930" } },
    ActionEvidence { variant: "GFlash", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 110, addr: "sub_429660" } },
    ActionEvidence { variant: "GShakeStart", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 111, addr: "sub_429450" } },
    ActionEvidence { variant: "GShakeOff", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 112, addr: "sub_4295D0" } },
    ActionEvidence { variant: "Exit", evidence: Evidence::MachineCode { doc: "INDEX-逆向索引.md", line: 28, addr: "\\Exit" } },
    ActionEvidence { variant: "BMove", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 253, addr: "sub_41F4C0" } },
    ActionEvidence { variant: "FontColor", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 260, addr: "sub_41F650" } },
    ActionEvidence { variant: "FontSize", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 261, addr: "sub_41F710" } },
    ActionEvidence { variant: "SaveLabel", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 266, addr: "sub_420020" } },
    ActionEvidence { variant: "ItemWin", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 271, addr: "sub_41F5A0" } },
    ActionEvidence { variant: "TimeSet", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 273, addr: "sub_420700" } },
    ActionEvidence { variant: "TimeAdd", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 274, addr: "sub_4207B0" } },
    ActionEvidence { variant: "ParamWin", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 276, addr: "sub_428FF0" } },
    ActionEvidence { variant: "TimeCheck", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 277, addr: "sub_4208D0" } },
    ActionEvidence { variant: "Chapter", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 281, addr: "sub_41F5A0" } },
    ActionEvidence { variant: "SaveEnable", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 283, addr: "sub_41F5A0" } },
    ActionEvidence { variant: "Other", evidence: Evidence::MachineCode { doc: "04-脚本与音频规格.md", line: 340, addr: "HideRat" } },
    ActionEvidence { variant: "Unknown", evidence: Evidence::MachineCode { doc: "64-VM指令逐条核实.md", line: 29, addr: "未登録" } },

    // ---- 下面这条是**唯一**一个没有机器码证据的变体 ----
    //
    // `Finished` 不是原版脚本指令，而是 `Vm::step()` 的**控制流哨兵**。
    // 原版 `\Exit` 不终止脚本（`docs/78` §4：出口 `0x4235D5` 是普通 `ret 4`，无 halt），
    // 所以原版**不需要**「脚本跑完了」这个信号 —— 它根本没有这个概念。
    //
    // 它的**必要性由证据推出**：正因为 `\Exit` 不终止脚本，
    // 我们才必须有一个独立信号区分「遇到 `\Exit` 指令」和「真的跑完了」。
    //
    // 但「推出必要」不等于「原版有」，所以标 `Unverified` 而不是伪造机器码。
    ActionEvidence {
        variant: "Finished",
        evidence: Evidence::Unverified {
            reason: "`Finished` **不是原版脚本指令**。原版 `\\Exit` 不终止脚本（docs/78 §4：出口 `0x4235D5` 是普通 `ret 4`，无 halt），所以原版**不需要**「脚本跑完了」这个信号。它是**移植侧哨兵**：`Vm::step()` 在「执行器状态已不是 Running」「`}/` 或裸 `/` 在调用栈为空时」返回它。它的必要性**由证据推出**：正因为 `\\Exit` 不终止脚本，我们才必须有一个独立信号区分「遇到 `\\Exit` 指令」和「真的跑完了」。但「推出必要」不等于「原版有」，所以标 Unverified 而不伪造机器码。",
        },
    },];

/// `action.rs` 里 `enum Action` 的变体名（按源码顺序）。
///
/// 直接从源码抽，**不写死** —— 写死的话新加一个变体测试不会红，
/// 而这个测试存在的全部意义就是「新加变体必须有证据」。
fn action_variants() -> Vec<String> {
    let lines = read_lines_at_head("crates/rt-vm/src/action.rs");
    let mut out = Vec::new();
    let mut inside = false;
    let mut depth = 0i32;
    for raw in &lines {
        let code = code_only(raw);
        if !inside {
            if code.contains("enum Action") && code.contains('{') {
                inside = true;
                depth = 1;
            }
            continue;
        }
        depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
        // 变体行：以大写字母开头的标识符，后面是 `{` / `(` / `,` 或行尾
        let t = code.trim();
        if let Some(first) = t.chars().next() {
            if first.is_ascii_uppercase() && !t.starts_with("pub ") {
                let name: String = t
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if name.len() >= 2 && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        if depth <= 0 {
            break;
        }
    }
    out
}

/// **每个 `Action` 变体都必须有证据条目，每个证据条目都必须对应真实变体。**
///
/// 双向都管：
/// * 有变体没证据 ⇒ 红（可能是移植侧发明的动作）；
/// * 有证据没变体 ⇒ 红（变体被删/改名了，条目成了死条目）。
///
/// 这是把 `docs/01` §硬性规则 1「写第一行代码之前必须能回答证据在哪」
/// 变成机械可执行的一步。
#[test]
fn action_variants_all_have_evidence() {
    let real = action_variants();
    assert!(
        real.len() >= 15,
        "只从 action.rs 抽到 {} 个变体（{:?}）—— 解析器坏了？",
        real.len(),
        real
    );

    let mut bad = Vec::new();
    for v in &real {
        if !ACTION_EVIDENCE.iter().any(|e| e.variant == v) {
            bad.push(format!(
                "Action::{v} 没有证据条目 —— 先在 docs/ 里找到它的依据再实现"
            ));
        }
    }
    for e in ACTION_EVIDENCE {
        if !real.iter().any(|v| v == e.variant) {
            bad.push(format!(
                "ACTION_EVIDENCE 里的 {} 在 enum Action 里不存在（改名/删除了？）",
                e.variant
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "Action 变体与证据台账对不上：\n  {}\n\
         \ndocs/01 §硬性规则 1：写第一行代码之前必须能回答「证据在哪」。\
         \n拿不到证据的变体不应该存在；确实要保留就说明理由，不许默默放着。",
        bad.join("\n  ")
    );
}

/// 每条 `Action` 证据引用的文档行都真的存在，且真的含那个 token。
#[test]
fn action_evidence_citations_are_real() {
    let root = repo_root().join("docs");
    let mut bad = Vec::new();
    for e in ACTION_EVIDENCE {
        let (doc, line, token) = match e.evidence {
            Evidence::MachineCode { doc, line, addr } => (doc, line, Some(addr)),
            Evidence::Resource { doc, line } => (doc, line, None),
            // 未验证条目没有引用可查；它自己的理由由
            // `action_unverified_entries_explain_themselves` 守着。
            Evidence::Unverified { .. } => continue,
        };
        let p = root.join(doc);
        if !p.exists() {
            bad.push(format!("{}：文档 {doc} 不存在", e.variant));
            continue;
        }
        let lines = read_lines(&p);
        if line == 0 || line as usize > lines.len() {
            bad.push(format!(
                "{}：{doc}:{line} 行号越界（文件 {} 行）",
                e.variant,
                lines.len()
            ));
            continue;
        }
        let Some(token) = token else { continue };
        let text = &lines[line as usize - 1];
        if !text.contains(token) {
            bad.push(format!(
                "{}：{doc}:{line} 里找不到 `{token}`，实际内容是：{}",
                e.variant,
                text.trim()
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "有 {} 条 Action 证据是假的：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}



/// `ACTION_EVIDENCE` 里标 `Unverified` 的条目必须写足理由。
///
/// 目前只有 `Action::Finished` 一条。它是**移植侧哨兵**，
/// 原版没有对应概念 —— 这种情况最容易被一句「TODO」混过去，
/// 所以用和 `BEHAVIORS` 一样的长度下界卡住。
#[test]
fn action_unverified_entries_explain_themselves() {
    let mut bad = Vec::new();
    for e in ACTION_EVIDENCE {
        if let Evidence::Unverified { reason } = e.evidence {
            let n = reason.chars().count();
            if n < MIN_UNVERIFIED_REASON_LEN {
                bad.push(format!(
                    "Action::{} 的理由只有 {} 字，至少要 {} 字",
                    e.variant, n, MIN_UNVERIFIED_REASON_LEN
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "有 {} 条 Action 未验证项没写清理由：\n  {}",
        bad.len(),
        bad.join("\n  ")
    );
}
/// **右键不许再被映射成 `Cancel`。**
///
/// 这是本次审计的起因本身，钉死成断言：右键有自己的链（`sub_423E30`，
/// 见 `docs/63` §十），谁把它改回 `Some(InputEvent::Cancel)`，这里立刻红。
/// （右键专用的 `PointerCancel` 不是 `Cancel`，下面会把事件名剔掉再判。）
///
/// 检查的是**源码文本**而不是运行期行为，因为要连「加回去」这个动作本身也拦住。
#[test]
fn right_click_must_not_be_cancel() {
    let lines = read_lines_at_head("crates/rt-gfx/src/input.rs");
    let cut = cfg_test_start(&lines);
    let mut hits = Vec::new();
    for (i, raw) in lines.iter().enumerate().take(cut) {
        let code = code_only(raw);
        let Some(pos) = code.find("MouseButton::Right") else {
            continue;
        };
        let tail = &code[pos + "MouseButton::Right".len()..];
        // 取这一行的箭头右边，看它是不是 Cancel
        //
        // ⚠ 2026-12-10：新增了右键专用事件 `PointerCancel`，名字里含 `Cancel`。
        // 先把事件名剔掉再判，否则**正确的**写法也会让这条误报。
        // 判据仍然是「右键右箭头后出现 `Cancel` 这个事件」，不是放宽。
        let tail = tail.replace("PointerCancel", "");
        if tail.contains("Cancel") {
            hits.push(format!("input.rs:{}", i + 1));
        }
    }
    assert!(
        hits.is_empty(),
        "右键又被映射成 Cancel 了：{}。\
         \n原版 ADV 的右键走 `sub_423E30`（`0x4D4650`(+0x90) → `sub_42BAA0`）：\
         \n状态 16(Backlog) → 退 Backlog；状态 5..8 → 自动播页开着就只关自动，否则切 UI 显隐。\
         \n正确写法是 `MouseButton::Right => Some(InputEvent::PointerCancel)`（见 `docs/63` §十）。",
        hits.join(", ")
    );
}

/// 台账里**没有**把「已知的编造行为」标成有证据。
///
/// 这条是 `right_click_must_not_be_cancel` 的台账侧补充：即使代码改对了，
/// 如果台账把「右键 → Cancel」标成 `MachineCode`，那也是在撒谎。
#[test]
fn known_fabrications_are_not_marked_proven() {
    let mut bad = Vec::new();
    for b in BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES) {
        // 任何「右键 + Cancel」组合都必须是没有证据的。
        //
        // ⚠ 2026-12-10：右键现在有**自己的**事件 `PointerCancel`，名字里含 `Cancel`。
        // 这条检查的本意是「不许把右键标成 **`Cancel`（Esc 的级联）**」，
        // 所以先剔掉新事件名再判 —— 否则**正确的**台账会误报。
        // 判据没有放宽：「右键 → Cancel」照样红。
        let text = b.what.replace("PointerCancel", "");
        if text.contains("右键") && text.contains("Cancel") && b.evidence.proven() {
            bad.push(format!(
                "{}（{}）把「右键 → Cancel」标成了有证据（{}）",
                b.location,
                b.what,
                b.evidence.tag()
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{}。docs/63 用机器码证明这是编造的，不许标成有证据。",
        bad.join("; ")
    );
}

/// 文档之间的冲突必须**还真的冲突**，而且**必须显式登记**。
///
/// 两个方向都管：
/// * 登记了但有一边被修好了 ⇒ 红（[`DOC_CONFLICTS`] 过期了，删掉它）；
/// * 已知的滚轮冲突没登记 ⇒ 红（防止有人把冲突藏起来当没看见）。
#[test]
fn doc_cross_validation() {
    let root = repo_root().join("docs");
    let mut bad = Vec::new();

    for c in DOC_CONFLICTS {
        for (side, (doc, line, tok)) in [("支持方", c.supports), ("反对方", c.contradicts)] {
            let p = root.join(doc);
            if !p.exists() {
                bad.push(format!("冲突「{}」的{side} {doc} 不存在", c.topic));
                continue;
            }
            let lines = read_lines(&p);
            if line as usize > lines.len() {
                bad.push(format!(
                    "冲突「{}」的{side} {doc}:{line} 越界（文件 {} 行）",
                    c.topic,
                    lines.len()
                ));
                continue;
            }
            let text = &lines[line as usize - 1];
            if !text.to_lowercase().contains(&tok.to_lowercase()) {
                bad.push(format!(
                    "冲突「{}」的{side} {doc}:{line} 已经不含 `{tok}` —— \
                     这份文档被改过，请复核冲突是否还在：{}",
                    c.topic,
                    text.trim()
                ));
            }
        }
        assert!(
            c.resolution.chars().count() >= MIN_UNVERIFIED_REASON_LEN,
            "冲突「{}」没写清我们站哪一边",
            c.topic
        );
    }

    assert!(
        DOC_CONFLICTS.iter().any(|c| c.topic.contains("滚轮")),
        "docs/31:181（滚轮不认）与 docs/39:1103（0x004048A0 证明原版真消费滚轮）\
         是已知的直接冲突，必须在 `DOC_CONFLICTS` 里登记。删掉它等于假装文档是一致的。"
    );

    assert!(bad.is_empty(), "交叉验证失败：\n  {}", bad.join("\n  "));
}

// ---------------------------------------------------------------------------
// 测试 4：代码里引用的逆向符号必须能在 docs 里找到
// ---------------------------------------------------------------------------

/// 代码注释里引用的 `sub_XXXXXX` 必须能在 `docs/` 里找到。
///
/// 这条抓的是本次审计发现的**文档缺口**：`menu.rs` 引用了 `sub_412D20`、
/// `sub_412C00` 两个符号，但它们在 70 份文档里**一个都没有**。
/// 代码里贴一段反汇编不等于证据进了文档 —— 下一个人 grep 不到就只能重查。
///
/// # 为什么用「已登记缺口」而不是直接把这两个符号加白名单
///
/// 直接把名字写进白名单 = 永久豁免，下一个人再引用第三个 doc-less 符号
/// 也能混过去。所以改成 [`UNTRACEABLE_SYMBOL_BACKLOG`]：
///
/// * 白名单里没登记的 doc-less 符号 ⇒ **红**（新债当场拦住）；
/// * 登记了但这个符号**代码里已经不再引用** ⇒ **红**（还清了要删条目）；
/// * 每条必须写清「为什么没归档 + 谁来补」。
///
/// 也就是说：**旧的债看得见、有主，新的债一分都不许欠。**
#[test]
fn doc_references_are_traceable() {
    let root = repo_root();
    let docs_dir = root.join("docs");
    let mut all_docs = String::new();
    let mut names: Vec<_> = std::fs::read_dir(&docs_dir)
        .expect("读不到 docs/")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    names.sort();
    for p in names {
        all_docs.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
        all_docs.push('\n');
    }
    let hay = all_docs.to_lowercase();

    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (rel, lines) in scanned_files() {
        if !rel.contains("/modes/") {
            continue;
        }
        let cut = cfg_test_start(&lines);
        for raw in lines.iter().take(cut) {
            if !raw.trim_start().starts_with("//") {
                continue;
            }
            for sym in extract_function_symbols(raw) {
                if !hay.contains(&sym.to_lowercase()) {
                    missing.entry(sym).or_default().push(rel.clone());
                }
            }
        }
    }

    let mut bad = Vec::new();

    // 旧的债：必须在 backlog 里登记过
    for (sym, files) in &missing {
        let entry = UNTRACEABLE_SYMBOL_BACKLOG.iter().find(|(s, _, _)| s == sym);
        let Some((_, why, todo)) = entry else {
            let mut f = files.clone();
            f.sort();
            f.dedup();
            bad.push(format!(
                "{sym}（{}）在 docs/ 里完全找不到，也没登记在 UNTRACEABLE_SYMBOL_BACKLOG",
                f.join(", ")
            ));
            continue;
        };
        if why.chars().count() < MIN_UNVERIFIED_REASON_LEN {
            bad.push(format!("{sym} 的 backlog 理由太短，没说清为什么没归档"));
        }
        if todo.trim().is_empty() {
            bad.push(format!("{sym} 的 backlog 没写「谁来补」"));
        }
    }

    // 还清了的债：代码里已经不再引用，条目要删掉
    for (sym, _, _) in UNTRACEABLE_SYMBOL_BACKLOG {
        if !missing.contains_key(*sym) {
            bad.push(format!(
                "{sym} 已经不在代码里引用了（或者已经被写进 docs/），\
                 请删掉 UNTRACEABLE_SYMBOL_BACKLOG 里这条"
            ));
        }
    }

    assert!(
        bad.is_empty(),
        "代码注释里的逆向符号有问题：\n  {}\n\
         \n代码里贴一段反汇编不算证据入了档：下一个人 grep 不到就只能重查。\
         \n新引用的符号**必须**先把核对写进 `docs/` 再引用，不许再加 backlog 条目。",
        bad.join("\n  ")
    );
}

/// 已知的「代码引用了、但 `docs/` 里还没有」的函数符号。
///
/// **[`doc_references_are_traceable`] 的豁免清单 —— 只许变短，不许变长。**
///
/// 这不是白名单，是**欠债台账**：每一条都得写清为什么没归档、谁来补。
/// 新引用一个 doc-less 符号时不许往这里加 —— 要先把核对写进 `docs/`。
///
/// 结构：`(符号, 为什么现在还没归档, 谁来补)`。
pub const UNTRACEABLE_SYMBOL_BACKLOG: &[(&str, &str, &str)] = &[];

/// 从一行注释里抽出 `sub_XXXXXX` 形式的函数符号。
fn extract_function_symbols(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if chars[i] == 's' {
            let head: String = chars[i..n.min(i + 4)].iter().collect();
            if head == "sub_" {
                let mut j = i + 4;
                while j < n && (chars[j].is_ascii_hexdigit() || chars[j] == '_') {
                    j += 1;
                }
                // 至少要 4 位十六进制，避免误抽 `sub_x`
                if j - (i + 4) >= 4 {
                    out.push(chars[i..j].iter().collect::<String>());
                }
                i = j;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// `extract_function_symbols` 自己不能瞎抽。
#[test]
fn symbol_extractor_is_not_greedy() {
    assert_eq!(
        extract_function_symbols("call sub_412D20"),
        vec!["sub_412D20"]
    );
    assert_eq!(
        extract_function_symbols("// sub_41AD20 与 sub_41ACE0"),
        vec!["sub_41AD20", "sub_41ACE0"]
    );
    assert!(extract_function_symbols("sub_ is not a symbol").is_empty());
    assert!(extract_function_symbols("第 4416 字节").is_empty());
}

// ---------------------------------------------------------------------------
// 测试 5：人类可读报告
// ---------------------------------------------------------------------------

/// 打印人类可读的汇总。`cargo test -- --nocapture` 可见。
#[test]
fn print_behavior_summary() {
    let all: Vec<&Behavior> = BEHAVIORS.iter().chain(ADV_A_GROUP_CLICK_ACTIONS).chain(PAGE_KEY_EDGE_SITES).collect();
    let proven: Vec<&&Behavior> = all.iter().filter(|b| b.evidence.proven()).collect();
    let unverified: Vec<&&Behavior> = all.iter().filter(|b| !b.evidence.proven()).collect();
    let total = all.len();
    let hits = scan_input_sites();
    let hit_sites: BTreeSet<(&str, u32)> =
        hits.iter().map(|h| (h.file.as_str(), h.line)).collect();

    println!();
    println!("================== 行为证据审计 ==================");
    println!(
        "扫描源码      : {} 个 .rs 文件，命中 {} 处键鼠映射（{} 个位置）",
        scanned_files().len(),
        hits.len(),
        hit_sites.len()
    );
    println!("台账条目      : {total} 条");
    println!(
        "  有证据      : {:>3} 条（{:>5.1}%）",
        proven.len(),
        proven.len() as f64 / total as f64 * 100.0
    );
    println!(
        "  ★ 未验证    : {:>3} 条（{:>5.1}%）",
        unverified.len(),
        unverified.len() as f64 / total as f64 * 100.0
    );
    println!(
        "A 组按钮几何  : {} 张（docs/56 几何 + docs/92/93 点击链路；Auto/✕ 已接线，↕/Backlog 未实现）",
        ADV_A_GROUP_BUTTONS.len()
    );
    println!("文档间冲突    : {} 条", DOC_CONFLICTS.len());
    println!(
        "非行为位置    : {} 处（扫描会命中但不是玩家可见行为）",
        NON_BEHAVIOR_SITES.len()
    );
    println!();

    println!("------------------ ★ 未验证清单 ------------------");
    let mut by_file: BTreeMap<&str, Vec<&&Behavior>> = BTreeMap::new();
    for b in &unverified {
        let (f, _) = split_location(b.location);
        by_file.entry(f).or_default().push(b);
    }
    for (file, items) in &by_file {
        println!("{file}  ({} 条)", items.len());
        for b in items {
            let (_, line) = split_location(b.location);
            let why = match b.evidence {
                Evidence::Unverified { reason } => reason,
                _ => "",
            };
            println!("  :{line:<5} {}", b.what);
            println!("          理由：{}", truncate(why, 92));
        }
    }
    println!();

    println!("------------------ 已确认（{}）------------------", proven.len());
    for b in &proven {
        match b.evidence {
            Evidence::MachineCode { doc, line, addr } => {
                println!("  [{:>10}] {:<50} {}:{}", addr, b.what, doc, line)
            }
            Evidence::Resource { doc, line } => {
                println!("  [{:>10}] {:<50} {}:{}", "资源", b.what, doc, line)
            }
            Evidence::Unverified { .. } => {}
        }
    }
    println!();

    println!("------------------ 文档间冲突 ------------------");
    for c in DOC_CONFLICTS {
        println!("  「{}」", c.topic);
        println!(
            "    站队 {}:{}  (含 `{}`)",
            c.supports.0, c.supports.1, c.supports.2
        );
        println!(
            "    反对 {}:{}  (含 `{}`)",
            c.contradicts.0, c.contradicts.1, c.contradicts.2
        );
        println!("    处理：{}", truncate(c.resolution, 96));
    }
    println!("==================================================");
    println!();
}

/// 按**字符**截断（中文按字算，不会切坏 UTF-8）。
fn truncate(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}
