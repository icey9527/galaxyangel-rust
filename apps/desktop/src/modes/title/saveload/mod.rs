//! `SAVELOAD` 存取档子模块：`pfscr00.rat`（读档）/ `pfscr10.rat`（存档）+ 11 个 `GAP0` 存档槽。
//!
//! 规格来源：
//!
//! * `docs/97-2D界面虚表与音效高亮逆向.md` §5.2（虚表 `0x004D40C8`、11 槽、`FillSlotText`
//!   `0x00415940`、`FindNewestSlot` `0x00415320`、读档 / 写盘闭环）
//! * `docs/95-菜单动画与存取档按钮逆向.md` §2.2（`sub_415F70` 的按钮跳表）
//! * `docs/52-存档格式.md`（`Z0` + `GAP0` 的真实字节布局）
//! * `crates/fmt-save`（`Save::decode` / `Save::encode` / `ProgressSave` / `SaveTime`）
//!
//! # 一屏 11 槽，没有翻页
//!
//! 原版把一个界面拆成两张 `.rat`，槽位按钮编号也随之分成两组：
//!
//! | 模式 | `scene_id` | `.rat` | 槽位按钮 | 返回按钮 |
//! |---|---:|---|---|---|
//! | [`SaveLoadMode::Load`] | 12 | `pfscr00.rat` | `210..=220`（`pffbt00..10.t32`） | `222` |
//! | [`SaveLoadMode::Save`] | 13 | `pfscr10.rat` | `230..=240`（`pffbt00..10.t32`） | `242` |
//!
//! 槽位按钮的屏幕位置两模式相同：`(66, 73 + 30*i)`、尺寸 `510x27`（`docs/95` §2.2）。
//! 槽索引 `0..11` ↔ 文件 `ga01.sav..ga11.sav`（`ga_base.tbl` 的 `SAVEDATA = 'save\ga%02d.sav'`，
//! 写入时 `+1`，即 1-based）。`ga00.sav` 是 **`GAS1` 设置档**，不在本模块范围。
//!
//! # 三种「按钮状态」的来源各不相同
//!
//! 1. **空槽禁用**：只在读档模式做（`0x004151C7..0x004151F4` 对每个空槽
//!    `EnableRatButton(210 + i, 0)`）。存档模式 11 个槽全部可写，不禁用任何槽。
//! 2. **最新槽锁定高亮**：两模式都做。`FindNewestSlot`（`0x00415320`）按
//!    `SystemTimeToFileTime` + `CompareFileTime`（`0x00415510`）选时间最新的槽，
//!    再 `LockRatButton(newest + 210/230, 1)`（`0x0041516F..0x00415193`）。
//!    ⚠ 发行数据 `pffbt00..10.t32` 只有 常态 / `%sf` / `%sb`，**没有 `%sl`**；
//!    原版 `LockRatButton` 在 `%sl == NULL` 时直接返回 0（`0x620930C4..C9`），
//!    `lock_button` 同样设不上。这个「当前槽」（原版 `[this+9]`）的可见高亮改由
//!    `title/state.rs::overlay_button_draw` 用同一资源族里唯一存在的高亮变体
//!    `%sf` 回退绘制（docs/132）；键盘游标也从这个槽出发。
//! 3. **悬停焦点**：由 [`rt_rat_scene::RatButtonManager`] 自己管，本模块不碰。
//!
//! 所以 [`SlotTable::sync_button_states`] 是「一次把 1+2 同步到按钮管理器」的唯一入口，
//! 上层不必（也不许）自己再写一遍「哪个槽禁用 / 哪个槽锁定」。
//!
//! # 本模块负责
//!
//! * `SaveLoadMode` 与「场景名 / `scene_id` / 按钮编号」的双向换算（[`SaveLoadMode::from_scene_name`]）
//! * 11 槽扫描、时间戳 / 章节 / 摘要的元信息（[`slots::SlotTable`]）
//! * 槽位文本格式化与绘制基点（[`text_format`]）
//! * 真实读写盘：`Z0` + `GAP0` 编解码、临时文件 + 原子 rename（[`io`]）
//! * 点击某槽之后该弹哪个确认框（[`io::SaveLoadDecision`]）
//!
//! # 本模块不负责
//!
//! * 弹窗本身（`pdscr00..05.rat`，`dialog` 子模块）；这里只交出「该弹什么」的枚举
//! * 存档字节格式（`crates/fmt-save`）
//! * 切场景（`router` / 上层 `request_scene_change`）
//!
//! # 与主线的接线状态
//!
//! Layer 2 集成已完成：`title/state.rs` 的 `enter_submode`（扫 11 槽 + 同步
//! 空槽禁用 / 最新槽锁定）、`build_slot_overlay`（`render_slots` 画 11 行字）、
//! `on_saveload_button`（`decide` → 弹窗）、`perform_dialog_action`
//! （`load_slot` / `write_slot`）真的用上了本模块，所以模块级的
//! `#![allow(dead_code)]` 已经删掉 —— 以后再没人调用就是真告警。

pub(crate) mod io;
mod script_for_save;
mod script_for_save_fs;
#[cfg(test)]
mod script_for_save_real;
mod resume_plan;
mod slots;
pub(crate) mod text_format;

#[cfg(test)]
mod tests;

// 统一 API 面：`title/state.rs` 用 `saveload::decide` / `load_slot` /
// `write_slot` / `SlotTable` / `render_slots` 这些名字，所以下面这批
// `pub(crate) use` 都是真实入口（不再是「给集成层准备的」）。
pub(crate) use io::{
    decide, load_slot, make_minimal_progress_snapshot, mark_warning, now_as_save_time, write_slot,
    LoadedSaveGame, SaveLoadDecision,
};
pub(crate) use slots::{default_save_dir, slot_file_name, SlotTable, SLOT_COUNT};
pub(crate) use text_format::render_slots;

// 读档续播落点（docs/114）：var2 文件名+字节 PC 优先，其次 w101 → id.tbl 的 CODE 场景块。
// （旧的 `script_of_save` 重导出已删：adv/mod.rs 改用 `resume_plan`；
//  `script_for_save` 本身仍是小档回退链的实现，被 `resume_plan` 调用。）
pub(crate) use resume_plan::{resume_plan, ResumeOrigin, ResumePlan};

impl SlotTable {
    /// 查找第一个空槽索引（`sub_4152D0`：`0x004152D0`），全满返回 `None`（原版返回 `-1`）。
    /// SAVE 模式当前槽优先首空槽（`slots::SlotTable::locked_button_id`）即走这里。
    pub(crate) fn first_free(&self) -> Option<usize> {
        (0..SLOT_COUNT).find(|&i| self.is_empty(i))
    }
}

/// 读档界面的槽位按钮基号（`210` = `0xD2`，`docs/95` §2.2）。
pub(crate) const LOAD_SLOT_BUTTON_BASE: i32 = 210;

/// 存档界面的槽位按钮基号（`230` = `0xE6`）。
pub(crate) const SAVE_SLOT_BUTTON_BASE: i32 = 230;

/// 读档界面的返回按钮（`222` = `0xDE`）。
pub(crate) const LOAD_RETURN_BUTTON_ID: i32 = 222;

/// 存档界面的返回按钮（`242` = `0xF2`）。
pub(crate) const SAVE_RETURN_BUTTON_ID: i32 = 242;

/// 读档界面的 `.rat`（`scene_id = 12`）。
pub(crate) const LOAD_SCENE_NAME: &str = "pfscr00.rat";

/// 存档界面的 `.rat`（`scene_id = 13`）。
pub(crate) const SAVE_SCENE_NAME: &str = "pfscr10.rat";

/// 读档场景号（`docs/97` §5.2）。
///
/// 生产路径按**文件名**认界面（[`SaveLoadMode::from_scene_name`]）；
/// 场景号只用于诊断与测试（原版 `RequestSceneChange` 才吃它）。
#[cfg(test)]
pub(crate) const LOAD_SCENE_ID: u32 = 12;

/// 存档场景号。
#[cfg(test)]
pub(crate) const SAVE_SCENE_ID: u32 = 13;

/// 存取档界面的两个模式。
///
/// 枚举而不是 `bool`：`SAVELOAD` 的虚表是**同一个**（`0x004D40C8`），两种模式靠
/// `[this+0x1C] & 1` 区分（`0x00414B2A: cmp [node],0xD` → `or eax,1`）。
/// 那个位就是这里的 `mode` —— 写成 `bool` 之后「`true` 是读还是存」每处都得回去查。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum SaveLoadMode {
    /// 读档（`scene_id = 12`，`pfscr00.rat`，槽位按钮 `210..=220`，返回 `222`）。
    Load,
    /// 存档（`scene_id = 13`，`pfscr10.rat`，槽位按钮 `230..=240`，返回 `242`）。
    Save,
}

impl SaveLoadMode {
    /// `.rat` 文件名（`pfscr00.rat` / `pfscr10.rat`，全小写）。
    pub(crate) const fn scene_name(self) -> &'static str {
        match self {
            Self::Load => LOAD_SCENE_NAME,
            Self::Save => SAVE_SCENE_NAME,
        }
    }

    /// 引擎里的场景号（`12` / `13`；原版 `RequestSceneChange` 吃它）。
    #[cfg(test)]
    pub(crate) const fn scene_id(self) -> u32 {
        match self {
            Self::Load => LOAD_SCENE_ID,
            Self::Save => SAVE_SCENE_ID,
        }
    }

    /// 槽位按钮基号（`210` / `230`）。
    pub(crate) const fn slot_button_base(self) -> i32 {
        match self {
            Self::Load => LOAD_SLOT_BUTTON_BASE,
            Self::Save => SAVE_SLOT_BUTTON_BASE,
        }
    }

    /// 返回按钮编号（`222` / `242`）。
    pub(crate) const fn return_button_id(self) -> i32 {
        match self {
            Self::Load => LOAD_RETURN_BUTTON_ID,
            Self::Save => SAVE_RETURN_BUTTON_ID,
        }
    }

    /// 槽索引（`0..11`，对应 `ga01..ga11.sav`）→ 本模式的槽位按钮编号。
    ///
    /// 越界返回 `None`（**不**回绕、**不**兜底成第一个槽）。
    pub(crate) const fn slot_button_id(self, slot: usize) -> Option<i32> {
        if slot < SLOT_COUNT {
            Some(self.slot_button_base() + slot as i32)
        } else {
            None
        }
    }

    /// 按钮编号 → 槽索引（只认**本模式**那 11 个编号）。
    pub(crate) const fn button_id_to_slot(self, button_id: i32) -> Option<usize> {
        let offset = button_id - self.slot_button_base();
        if offset >= 0 && (offset as usize) < SLOT_COUNT {
            Some(offset as usize)
        } else {
            None
        }
    }

    /// 是否为「返回上级」按钮（`222` / `242`）。
    pub(crate) const fn is_return_button(self, button_id: i32) -> bool {
        button_id == self.return_button_id()
    }

    /// 场景名（`.rat` 文件名，大小写不敏感）→ 模式；不是存取档界面时返回 `None`。
    ///
    /// 大小写不敏感：场景名来自命令行 / 配置表，两种写法在原版都是同一个文件
    /// （Windows 文件系统不区分大小写，`pfscr00.rat` 与 `PFSCR00.RAT` 命中同一份）。
    pub(crate) fn from_scene_name(name: &str) -> Option<Self> {
        if name.eq_ignore_ascii_case(LOAD_SCENE_NAME) {
            Some(Self::Load)
        } else if name.eq_ignore_ascii_case(SAVE_SCENE_NAME) {
            Some(Self::Save)
        } else {
            None
        }
    }

    /// 场景号 → 模式；不是 `12` / `13` 时返回 `None`。
    #[cfg(test)]
    pub(crate) const fn from_scene_id(id: u32) -> Option<Self> {
        match id {
            LOAD_SCENE_ID => Some(Self::Load),
            SAVE_SCENE_ID => Some(Self::Save),
            _ => None,
        }
    }
}

/// 槽索引（`0..11`）的**读档**槽位按钮编号（`210 + slot`）。
///
/// 这是 `docs/97` §5.2(1) 里 `EnableRatButton(210 + i, 0)` 用的那一套编号，
/// 也是「槽位按钮编号」的规范形式（同一槽在存档界面是 `230 + slot`，见
/// [`SaveLoadMode::slot_button_id`]）。两种模式的换算一律走
/// [`SaveLoadMode`]，本函数只是 `Load` 基号的便捷入口。
///
/// 越界时**照样**给出算式结果（`210 + slot`）：调用方用它拼诊断信息时
/// 不希望拿到一个「静默变成 210」的值。合法性判断用
/// [`SaveLoadMode::slot_button_id`]。
#[allow(
    dead_code,
    reason = "Load 模式槽位编号的便捷入口：行为路径统一走 SaveLoadMode::slot_button_id"
)]
pub(crate) const fn slot_button_id(slot: usize) -> i32 {
    LOAD_SLOT_BUTTON_BASE + slot as i32
}

/// 任意模式的槽位按钮编号（`210..=220` / `230..=240`）→ 槽索引（`0..11`）。
///
/// 返回 `None` = 这个编号不是槽位按钮（例如返回按钮 `222` / `242`，
/// 或 `docs/95` §2.2 表里那些「没有对应对象」的空返回编号 `221`、`223..229`、`241`）。
pub(crate) fn button_id_to_slot(button_id: i32) -> Option<usize> {
    SaveLoadMode::Load
        .button_id_to_slot(button_id)
        .or_else(|| SaveLoadMode::Save.button_id_to_slot(button_id))
}

/// 返回按钮编号：**读档**界面的 `222`。
///
/// 存档界面是 `242`，用 [`SaveLoadMode::return_button_id`]。
/// 两个编号都认的判定用 [`SaveLoadMode::is_return_button`]。
#[allow(
    dead_code,
    reason = "222 的便捷常量入口：行为路径统一走 SaveLoadMode::return_button_id"
)]
pub(crate) const fn return_button_id() -> i32 {
    LOAD_RETURN_BUTTON_ID
}
