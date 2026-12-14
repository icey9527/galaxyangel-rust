//! `DIALOG` 确认弹窗子模块：6 种弹窗类型、按钮语义与「待确认业务动作」。
//!
//! 依据：`docs/97-2D界面虚表与音效高亮逆向.md` §5.1（`dialog.tbl` 的 6 条、
//! `0x004D4478` 枚举表、`0x0040DDD0` 的返回值回写）。
//!
//! ```text
//! dialog 场景构造 sub_40DA30
//!   type = 请求[+12]                    ← 1..6（sub_41AD20 写、sub_40DA30 读）
//!   name = sub_41B290(type)             ← 'exit' / 'load' / …（0x004D4478）
//!   rat  = dialog.tbl[DIALOG:name]      ← 'pdscr00.rat' .. 'pdscr05.rat'
//! ```
//!
//! 三条容易写错的事实，本模块用类型钉住：
//!
//! 1. **`pdscrNN` 的 `NN` = `type - 1`**，且 `save = 6` 对应 `pdscr05` —— 不是 0 起的 5 种。
//! 2. **6 张 `.rat` 的按钮 ID 完全相同**：`110`（是）/ `111`（否）/ `112`（备用确认）。
//!    按钮编号与「弹窗类型」无关，所以按钮 → 决定 的映射只有一份（[`decide_button`]）。
//! 3. **确认只管「点了哪个按钮」，不管「确认之后做什么」**。原版 `0x0040DDD0` 只写
//!    `parent+0xC = 1/2` 并把 `parent+8` 置 5（完成），真正的业务动作由调用方
//!    （`SAVELOAD` / 标题菜单）自己读 `result` 之后决定。所以本模块把「要做什么」
//!    单独建模成 [`DialogAction`]，由 [`PendingDialog`] 把两者绑在一起。
//!
//! # 本模块负责
//!
//! * `type` ↔ `dialog.tbl` 键名 ↔ `.rat` 文件名（[`DialogKind`]）
//! * `110 / 111 / 112` → 确认 / 取消（[`DialogDecision`]）
//! * 「这个弹窗是为哪个动作弹的」以及它被确认/取消之后的结论（[`PendingDialog`]）
//!
//! # 本模块不负责
//!
//! * 读 `dialog.tbl` / 加载 `.rat`（`fmt-tbl` / `fmt-rat` / `title::load`）
//! * 淡入淡出、`0x4845` 消息、场景切换（`title::state`，接线由 Layer 2 集成完成）
//! * 存档读写（`title::config::gas1_io` / `fmt-save`）
//
// Layer 2 集成已完成：`title/state.rs` 的 `enter_submode` / `confirm` /
// `request_cancel` 真的用上了本模块（弹窗 pending、110/111/112 分发），
// 所以模块级的 `dead_code` 放行已经删掉 —— 以后再没人调用就是真告警。

/// `dialog.tbl` `[DIALOG]` 段里 6 条的名字 + 对应 `.rat` + `type` 号（`0x004D4478`）。
///
/// # 为什么存三列而不是三个函数各写一份 `match`
///
/// 三列**必须同时正确**：`type` 写对了但 `.rat` 写成 `pdscr05` 给 `exit`，
/// 弹出来的是「确定要存档至此槽位吗？」—— 画面看起来完全正常，只是问错了话。
/// 写在一张表里，单测可以逐行比对，改一行不会漏掉另外两列。
const DIALOG_TABLE: [(&str, &str, u32); 6] = [
    // (dialog.tbl 键名, .rat 文件, type 号)
    ("exit", "pdscr00.rat", 1),
    ("load", "pdscr01.rat", 2),
    ("overwrite", "pdscr02.rat", 3),
    ("go_title", "pdscr03.rat", 4),
    ("go_next", "pdscr04.rat", 5),
    ("save", "pdscr05.rat", 6),
];

/// 6 种确认弹窗（`dialog.tbl` 的 `[DIALOG]` 段，`docs/97` §5.1）。
///
/// 变体顺序与 [`DIALOG_TABLE`] 一致（`Exit` 是 `type = 1`），但**编号不靠声明顺序**：
/// [`DialogKind::type_id`] 走显式表，将来有人调整这里不会静默改掉协议。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum DialogKind {
    /// `1` / `exit` / `pdscr00.rat` —— 退出游戏确认。
    Exit,
    /// `2` / `load` / `pdscr01.rat` —— 读档确认（`SAVELOAD` 触发）。
    Load,
    /// `3` / `overwrite` / `pdscr02.rat` —— 覆盖已有存档确认。
    Overwrite,
    /// `4` / `go_title` / `pdscr03.rat` —— 返回标题确认。
    GoTitle,
    /// `5` / `go_next` / `pdscr04.rat` —— 进入下一章/阶段确认。
    GoNext,
    /// `6` / `save` / `pdscr05.rat` —— 写入空槽位确认。
    ///
    /// ⚠ `save = 6` 对应 `pdscr05`（`NN = type - 1`），这条最容易写成 `pdscr06`。
    Save,
}

impl DialogKind {
    /// 全部 6 种，**顺序即 `0x004D4478` 表顺序**。
    pub(crate) const ALL: [DialogKind; 6] = [
        DialogKind::Exit,
        DialogKind::Load,
        DialogKind::Overwrite,
        DialogKind::GoTitle,
        DialogKind::GoNext,
        DialogKind::Save,
    ];

    /// 本类型在 [`DIALOG_TABLE`] 里的行号（显式 `match`，不依赖判别值/声明顺序）。
    const fn row(self) -> usize {
        match self {
            Self::Exit => 0,
            Self::Load => 1,
            Self::Overwrite => 2,
            Self::GoTitle => 3,
            Self::GoNext => 4,
            Self::Save => 5,
        }
    }

    /// `dialog.tbl` `[DIALOG]` 段的键名（`exit` / `load` / …）。
    pub(crate) fn table_key(self) -> &'static str {
        DIALOG_TABLE[self.row()].0
    }

    /// 这张弹窗的 `.rat` 文件名（`pdscr00.rat` .. `pdscr05.rat`）。
    ///
    /// 注意它是 **`.rat` 裸名**：真实路径还要拼 `config.tbl` 的 `FN_BASE`
    /// （`dat\gadat032.pak+`，`docs/35` §4.1）。本模块不碰容器路径。
    pub(crate) fn rat_name(self) -> &'static str {
        DIALOG_TABLE[self.row()].1
    }

    /// 引擎里的 `type` 号（`1..=6`，写进请求 `[+12]` 后经 `sub_41B290` 查名）。
    pub(crate) fn type_id(self) -> u32 {
        DIALOG_TABLE[self.row()].2
    }

    /// `type` 号 → 弹窗类型。未知编号返回 `None`。
    ///
    /// **不能**把未知编号兜底成 `Exit`：那会让「表读错了」表现成
    /// 「弹了退出确认框」—— 玩家一点「是」就退出了游戏。
    #[cfg(test)]
    pub(crate) fn from_type_id(id: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.type_id() == id)
    }

    /// `.rat` 文件名 → 弹窗类型（**大小写不敏感**）。
    ///
    /// 接受三种形态，因为调用方手里的名字可能来自不同的层：
    ///
    /// ```text
    /// "pdscr00.rat"                        ← dialog.tbl 的裸值
    /// "PDSCR00.RAT"                        ← 大小写不同的资源包
    /// "dat\gadat032.pak+pdscr00.rat"       ← FN_BASE 拼好的成员路径
    /// ```
    ///
    /// 认不出返回 `None`（不猜）。
    pub(crate) fn from_rat_name(name: &str) -> Option<Self> {
        let leaf = rat_leaf(name);
        Self::ALL
            .into_iter()
            .find(|k| k.rat_name().eq_ignore_ascii_case(leaf))
    }
}

/// 从「`FN_BASE` + 裸名」拼出来的成员路径里取出裸文件名。
///
/// `dat\gadat032.pak+pdscr00.rat` → `pdscr00.rat`；`pdscr00.rat` → 原样。
/// 只做字符串切分，不碰文件系统（`AssetKey::path` 之前的那一步）。
pub(crate) fn rat_leaf(name: &str) -> &str {
    let after_pak = match name.rsplit_once('+') {
        Some((_, leaf)) => leaf,
        None => name,
    };
    match after_pak.rsplit_once(['\\', '/']) {
        Some((_, leaf)) => leaf,
        None => after_pak,
    }
}

/// 弹窗三个按钮的 ID（6 张 `.rat` 完全相同，`docs/97` §5.1）。
///
/// `112` 被 `0x0040DDD0` 与 `110` 分到同一个分支（`result = 1`），
/// 反编译注释称它「备用确认」；用途未确认，但**语义确定**：它也等于「是」。
pub(crate) const CONFIRM_BUTTONS: [i32; 2] = [110, 112];
/// 取消按钮（`result = 2`）。
pub(crate) const CANCEL_BUTTON: i32 = 111;

/// 玩家在确认弹窗上给出的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum DialogDecision {
    /// `result = 1`（原版写 `parent[+0xC] = 1`）。
    Confirmed,
    /// `result = 2`（原版写 `parent[+0xC] = 2`）。
    Cancelled,
}

/// `0x0040DDD0` 的移植：按钮 ID → 结论。
///
/// 反编译（`docs/97` §5.1）：
///
/// ```asm
/// mov eax, [ecx+0x18]      ; button_id
/// sub eax, 0x6e            ; 110 → 0
/// je  confirm              ; result = 1
/// dec eax                  ; 111 → 0
/// je  cancel               ; result = 2
/// dec eax                  ; 112 → 0
/// je  confirm              ; result = 1
/// ```
///
/// 其它按钮号返回 `None`：**不兜底**成取消。兜底成取消会让「按钮 ID 抄错」
/// 表现成「玩家点了否」，而正确表现是「这条消息没人处理」。
pub(crate) fn decide_button(button_id: i32) -> Option<DialogDecision> {
    match button_id {
        id if id == CONFIRM_BUTTONS[0] || id == CONFIRM_BUTTONS[1] => {
            Some(DialogDecision::Confirmed)
        }
        CANCEL_BUTTON => Some(DialogDecision::Cancelled),
        _ => None,
    }
}

/// 弹窗被确认后要执行的业务动作。
///
/// # 为什么动作不在原版弹窗里
///
/// `DIALOG::OnMsg` 确认后只写 `result = 1` 与 `state = 5`（完成），
/// 具体的「读哪个槽 / 退不退出」由**发起方**决定：
///
/// | 发起方 | 弹窗类型 | 确认后的动作 |
/// |---|---|---|
/// | 标题菜单「关闭」 | `Exit` | 结束进程 |
/// | `SAVELOAD` 槽位（读档） | `Load` | 把槽位数据回填 `GameData`（`docs/97` §5.2） |
/// | `SAVELOAD` 槽位（已有存档） | `Overwrite` | 写盘到该槽 |
/// | `SAVELOAD` 槽位（空槽） | `Save` | 写盘到该槽 |
/// | 游戏内菜单 | `GoTitle` / `GoNext` | 切 `TITLE` / 推进章节 |
///
/// 所以本枚举是**调用方**填的，`DIALOG` 只负责在玩家点「是」时把它原样交回来。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DialogAction {
    /// 结束进程（`Exit` 弹窗确认后）。
    ExitGame,
    /// 回到标题画面（`docs/97` §5.1：`0x00403540(100)` 淡 BGM + 切 `TITLE`）。
    ReturnToTitle,
    /// 读取某个存档槽（槽号是 `SAVELOAD` 的 `0..=10`，对应 `ga01.sav..ga11.sav`）。
    LoadSlot {
        /// 槽位下标（**0 起**，`SAVELOAD` 的 `210..220` → `0..=10`）。
        slot: usize,
    },
    /// 写入某个存档槽。
    SaveSlot {
        /// 槽位下标（0 起）。
        slot: usize,
        /// 是否覆盖已有存档（`true` = 弹的是 `Overwrite`，`false` = 弹的是 `Save`）。
        ///
        /// 原版靠**弹窗类型**区分（`docs/97` §5.2：非空槽弹 `type=3`、空槽弹 `type=6`），
        /// 所以这个字段是「类型的事实」的搬运，不是新判据。
        overwrite: bool,
    },
    /// 进入下一章 / 下一阶段。
    ///
    /// 由 `pdscr04.rat`（`dialog.tbl` 的 `go_next`，`0x0040DDD0` 的 type = 5）
    /// 承载。标题模式里没有章节推进，所以本模块与宿主目前都不会构造它 ——
    /// 但「确认了 `go_next` 该怎么办」必须有一个明确的答案，
    /// 否则六种弹窗里就有一种点「是」会静默无事发生。
    #[allow(
        dead_code,
        reason = "pdscr04(go_next) 已接线为「回标题」，但标题模式不发起它（见上）"
    )]
    GoNext,
    /// ★ **enhancement（新增功能，不是对齐原版）**：ADV 的 Backlog「回跳」。
    ///
    /// # 这是维护者要的新功能，原版没有
    ///
    /// 玩家在 Backlog 里单击某一行 ⇒ 弹一个确认框 ⇒ 点「是」就**真的倒流**：
    /// 变量（`\Flag`）、背景、立绘、字号色全部回到那一页，且这一句之后的
    /// Backlog 记录被丢弃。
    ///
    /// # 弹窗类型是**临时复用** `go_next`
    ///
    /// 原版 6 种弹窗的**文字是烘进 `.t32` 图里的**（我方 `dialog` 模块没有
    /// 动态文本渲染），所以本轮借用 `go_next`（`pdscr04.rat`，语义「要跳过去吗」）。
    ///
    /// ⚠ **这是临时替代**：专用美术（`.rat` / `.t32`）就绪后应换成它自己的
    /// 弹窗类型，届时本变体的 `kind` 也要跟着改。
    RewindTo {
        /// 目标行在 Backlog 历史里的**绝对序号**（`Backlog` 的 `row_ordinal`）。
        ///
        /// 用绝对序号而不是「第几行」：弹窗开着时历史理论上可能被别的路径
        /// 改动（例如读档），绝对序号不会因为窗口滑动而指到别的一行。
        row_ordinal: u64,
    },
}

/// 一个「已弹出、等玩家点按钮」的确认框。
///
/// 三件事必须一起记：**弹的是哪种框**（[`DialogKind`]，决定看哪张 `.rat`）、
/// **确认后做什么**（[`DialogAction`]）、**取消后回哪**（`return_scene`）。
///
/// 少任何一项都会逼调用方在别处再存一份，然后两份不同步
/// （`docs/01` 事故 7 的形状）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingDialog {
    /// 弹窗类型（`dialog.tbl` 的 6 条之一）。
    pub kind: DialogKind,
    /// 玩家点「是」之后要执行的动作。
    pub action: DialogAction,
    /// 玩家点「否」之后回到哪个场景（`.rat` 名或场景条目名，调用方约定）。
    pub return_scene: String,
}

/// [`PendingDialog::resolve`] 的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DialogResolution {
    /// 点了「是」（`110` / `112`）：执行这个动作。
    Confirmed(DialogAction),
    /// 点了「否」（`111`）：回到这个场景。
    Cancelled {
        /// 弹窗之前的场景（`PendingDialog::return_scene` 的原样搬运）。
        return_scene: String,
    },
}

impl DialogResolution {
    /// 结论本身（不管动作/场景）。
    pub(crate) const fn decision(&self) -> DialogDecision {
        match self {
            Self::Confirmed(_) => DialogDecision::Confirmed,
            Self::Cancelled { .. } => DialogDecision::Cancelled,
        }
    }

    /// 确认的话取出动作；取消返回 `None`。
    #[cfg(test)]
    pub(crate) const fn confirmed_action(&self) -> Option<DialogAction> {
        match self {
            Self::Confirmed(action) => Some(*action),
            Self::Cancelled { .. } => None,
        }
    }

    /// 取消的话取出返回场景；确认返回 `None`。
    #[cfg(test)]
    pub(crate) fn cancelled_scene(&self) -> Option<&str> {
        match self {
            Self::Confirmed(_) => None,
            Self::Cancelled { return_scene } => Some(return_scene),
        }
    }
}

impl PendingDialog {
    /// 造一个待确认弹窗。
    pub(crate) fn new(
        kind: DialogKind,
        action: DialogAction,
        return_scene: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            action,
            return_scene: return_scene.into(),
        }
    }

    /// 玩家点了 `button_id`：给出结论，或者 `None`（不是这个弹窗的按钮）。
    ///
    /// 走 [`decide_button`]，与 `0x0040DDD0` 共用同一份按钮语义 ——
    /// 弹窗类型**不参与**判断（6 张 `.rat` 的按钮 ID 相同）。
    pub(crate) fn resolve(&self, button_id: i32) -> Option<DialogResolution> {
        match decide_button(button_id)? {
            DialogDecision::Confirmed => Some(DialogResolution::Confirmed(self.action)),
            DialogDecision::Cancelled => Some(DialogResolution::Cancelled {
                return_scene: self.return_scene.clone(),
            }),
        }
    }
}

#[cfg(test)]
mod tests;
