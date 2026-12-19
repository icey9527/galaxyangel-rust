//! SLG（战斗模式）只读数据层：在 [`fmt_tbl::Iidx`] 之上把各张 IIDX 表解析成
//! 有类型的视图，同时**原样保留**每一条记录（[`RawEntry`]）。
//!
//! 本 crate 只做「字节 → 结构」，不读文件、不碰容器、无 GPU、无游戏状态，
//! 也不含任何战斗规则（移动/攻击/胜负判定在后续 M1/M2）。调用方负责把表
//! 读出来（例如真实数据走 `fmt-hub::HubArchive` 或游戏的 `Assets`），再把字节
//! 交给这里的 `parse`。
//!
//! # 数据来源与可信度
//!
//! 字段语义来自 `docs/171-战斗模式SLG调研与准备报告.md` §2（对真实
//! `D:\ga\Dat` 的只读 dump）。本 crate 的文档用以下等级标注：
//!
//! - **A**：真数据直接可见 / 在同型表里 100% 一致（如 `#1` 是标题、`#2` 是名字）；
//! - **B**：按真数据分布或报告推断，但未逐条核对原版消费代码；
//! - **C**：仅按存储位置/形态解析，语义未证；只保证原始字节可通过 [`RawEntry`] 取回。
//!
//! 编码：真实表的非 ASCII 文本是 **GBK（CP936）**。所有 `String` 字段用
//! [`codepage::CodePage::Cp936`] 解码；原始字节仍在 [`RawEntry::value`] 里，
//! 日文版（CP932）调用方可用 [`RawEntry::text_with`] 重新解码。解析本身不依赖
//! 全局代码页状态。
//!
//! # 入口
//!
//! - [`SlgTable::parse`]：**按文件名分派** + 解析（`mp01_1_1.tbl` → [`StageTable`]，
//!   `Unit_AW1.idx` → [`UnitIndex`]，`Wepon1.idx` → [`WeaponTable`]，…）。
//! - [`parse_table`]：上面函数的自由函数形式。
//! - [`SlgTables`]：一个按名字保存多张表的轻量集合，带 [`SlgTables::dump_summary`]。
//! - 各类型的 `parse` / `parse_from_bytes`：只有字节、没有文件名时直接用。
//!
//! ```
//! use fmt_slg::{SlgTable, SlgTables};
//!
//! # fn load(_: &str) -> Vec<u8> { Vec::new() }
//! # fn demo() -> Result<(), fmt_slg::SlgError> {
//! let mut tables = SlgTables::new();
//! tables.insert("mp01_1_1.tbl", &load("mp01_1_1.tbl"))?;
//! tables.insert("Wepon1.idx", &load("Wepon1.idx"))?;
//!
//! if let Some(fmt_slg::SlgTable::Map(map)) = tables.get("mp01_1_1.tbl") {
//!     println!("{}: 我方 {} 个出生槽", map.stage.title, map.counts().aw);
//! }
//! println!("{}", tables.dump_summary());
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]

use std::fmt;

pub mod collection;
pub mod map;
pub mod pilot;
pub mod raw;
pub mod result;
pub mod se;
pub mod spaparam;
pub mod ui;
pub mod unit;
pub mod weapon;

pub use collection::{normalize_name, parse_table, SlgTable, SlgTables};
pub use map::{Faction, SceneEntry, StageDef, StageTable, UnitCounts, UnitSpawn, MAP_SECTIONS};
pub use pilot::{PilotDef, PilotTable};
pub use raw::{
    decode_text, parse_f32, parse_f32_list, parse_i32, parse_i32_list, parse_i64, parse_u32,
    RawEntry, DEFAULT_CODEPAGE,
};
pub use result::{ResultTable, RESULT_COLS, RESULT_ROWS};
pub use se::{SeDef, SlgSeTable, SymbolTable};
pub use spaparam::SpaParamTable;
pub use ui::{UiSection, UiTable};
pub use unit::{UnitDef, UnitIndex};
pub use weapon::{WeaponDef, WeaponTable, WEAPON_FIELDS, WEAPON_FIELD_KEYS};

/// 解析失败原因。所有携带定位信息；**任何输入都不会 panic**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlgError {
    /// 底层 IIDX 解析失败（魔数/截断/越界等）。
    Iidx(fmt_tbl::IidxError),
    /// 表里没有必需的段。
    MissingSection { section: String },
    /// 段里缺少必需的 ordinal 键。
    MissingKey { section: String, key: u32 },
    /// 段里缺少必需的 named 键。
    MissingNamedKey { section: String, name: String },
    /// 值存在，但不能按期望的类型解析。
    BadValue {
        section: String,
        key: u32,
        expected: &'static str,
        got: String,
    },
    /// 值存在，但整体形态不符合该表的固定布局（如坐标组数不对）。
    BadFormat { what: &'static str },
    /// 按文件名分派时遇到未知表名。
    UnknownTable { name: String },
    /// [`SlgTables::get`] 找不到该名字。
    NotFound { name: String },
}

impl fmt::Display for SlgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Iidx(e) => write!(f, "IIDX 解析失败: {e}"),
            Self::MissingSection { section } => write!(f, "表里没有段 {section:?}"),
            Self::MissingKey { section, key } => {
                write!(f, "段 {section:?} 缺少必需的键 #{key}")
            }
            Self::MissingNamedKey { section, name } => {
                write!(f, "段 {section:?} 缺少必需的命名键 {name:?}")
            }
            Self::BadValue {
                section,
                key,
                expected,
                got,
            } => write!(f, "段 {section:?} 的 #{key} 不是合法的 {expected}: {got:?}"),
            Self::BadFormat { what } => write!(f, "表格式不符: {what}"),
            Self::UnknownTable { name } => write!(f, "未知的 SLG 表名: {name:?}"),
            Self::NotFound { name } => write!(f, "集合里没有表 {name:?}"),
        }
    }
}

impl std::error::Error for SlgError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Iidx(e) => Some(e),
            _ => None,
        }
    }
}

impl From<fmt_tbl::IidxError> for SlgError {
    fn from(e: fmt_tbl::IidxError) -> Self {
        Self::Iidx(e)
    }
}
