//! 按文件名分派 + 多表集合入口（供 M1/M2 用）。

use std::collections::BTreeMap;
use std::fmt;

use crate::map::StageTable;
use crate::pilot::PilotTable;
use crate::result::ResultTable;
use crate::se::{SlgSeTable, SymbolTable};
use crate::spaparam::SpaParamTable;
use crate::ui::UiTable;
use crate::unit::UnitIndex;
use crate::weapon::WeaponTable;
use crate::SlgError;

/// 规范化表名：去掉 `dat\\gadatNNN.pak+` / 路径前缀，取文件名并转 ASCII 小写。
///
/// 例：`dat\\gadat002.pak+mp01_1_1.tbl` → `mp01_1_1.tbl`；`PA_0111.tbl` → `pa_0111.tbl`。
pub fn normalize_name(name: &str) -> String {
    let base = name
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or(name);
    let base = base.rsplit('+').next().unwrap_or(base);
    base.trim().to_ascii_lowercase()
}

fn is_map_name(lower: &str) -> bool {
    let Some(stem) = lower.strip_suffix(".tbl") else {
        return false;
    };
    let mut parts = stem.split('_');
    let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if parts.next().is_some() {
        return false;
    }
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|x| x.is_ascii_digit());
    let Some(a_num) = a.strip_prefix("mp") else {
        return false;
    };
    a_num.len() == 2 && digits(a_num) && digits(b) && digits(c)
}

/// 一张已解析的 SLG 表（按文件名分派后的枚举）。
#[derive(Debug, Clone, PartialEq)]
pub enum SlgTable {
    /// `mpXX_Y_Z.tbl` 关卡表。
    Map(StageTable),
    /// `Unit_*.idx` 单位定义表。
    Unit(UnitIndex),
    /// `Wepon1.idx` 武器表。
    Weapon(WeaponTable),
    /// `PA/PE/PN/PO_XXXX.tbl` 机师表。
    Pilot(PilotTable),
    /// `SPAPARAM.tbl`。
    SpaParam(SpaParamTable),
    /// `Result.tbl`。
    Result(ResultTable),
    /// `SLG_SE.tbl`。
    SlgSe(SlgSeTable),
    /// `SESm2Nm.tbl` / `EFSm2Nm.tbl`。
    Symbols(SymbolTable),
    /// `SLGF_32.tbl` / `SLGF_16.tbl` / `RMenu32.tbl`。
    Ui(UiTable),
}

impl SlgTable {
    /// 按文件名分派并解析。名字可以是裸文件名或 `dat\\gadatNNN.pak+` 路径形式
    /// （只取最后一段文件名）。
    ///
    /// 未知名字 → [`SlgError::UnknownTable`]；已知名字但字节不是合法 IIDX 或
    /// 字段不符 → 对应 [`SlgError`]。绝不 panic。
    pub fn parse(name: &str, bytes: &[u8]) -> Result<Self, SlgError> {
        let lower = normalize_name(name);
        if is_map_name(&lower) {
            return Ok(Self::Map(StageTable::parse(bytes)?));
        }
        if lower.starts_with("unit_") && lower.ends_with(".idx") {
            return Ok(Self::Unit(UnitIndex::from_bytes(bytes)?));
        }
        match lower.as_str() {
            "wepon1.idx" => Ok(Self::Weapon(WeaponTable::parse(bytes)?)),
            "spaparam.tbl" => Ok(Self::SpaParam(SpaParamTable::parse(bytes)?)),
            "result.tbl" => Ok(Self::Result(ResultTable::parse(bytes)?)),
            "slg_se.tbl" => Ok(Self::SlgSe(SlgSeTable::parse(bytes)?)),
            "sesm2nm.tbl" | "efsm2nm.tbl" => Ok(Self::Symbols(SymbolTable::parse(bytes)?)),
            "slgf_32.tbl" | "slgf_16.tbl" | "rmenu32.tbl" => Ok(Self::Ui(UiTable::parse(bytes)?)),
            _ if is_pilot_name(&lower) => Ok(Self::Pilot(PilotTable::parse(bytes)?)),
            _ => Err(SlgError::UnknownTable {
                name: name.to_string(),
            }),
        }
    }

    /// 类型短名（与枚举变体一致）。
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Map(_) => "Map",
            Self::Unit(_) => "Unit",
            Self::Weapon(_) => "Weapon",
            Self::Pilot(_) => "Pilot",
            Self::SpaParam(_) => "SpaParam",
            Self::Result(_) => "Result",
            Self::SlgSe(_) => "SlgSe",
            Self::Symbols(_) => "Symbols",
            Self::Ui(_) => "Ui",
        }
    }

    /// 该表保有的原始记录总数（IIDX 记录条数）。
    pub fn record_count(&self) -> usize {
        match self {
            Self::Map(t) => t.raw.len(),
            Self::Unit(t) => t.record_count(),
            Self::Weapon(t) => t.record_count(),
            Self::Pilot(t) => t.record_count(),
            Self::SpaParam(t) => t.raw.len(),
            Self::Result(t) => t.raw.len(),
            Self::SlgSe(t) => t.raw.len(),
            Self::Symbols(t) => t.raw.len(),
            Self::Ui(t) => t.record_count(),
        }
    }

    /// 各类型自己的 `dump_summary()`。
    pub fn dump_summary(&self) -> String {
        match self {
            Self::Map(t) => t.dump_summary(),
            Self::Unit(t) => t.dump_summary(),
            Self::Weapon(t) => t.dump_summary(),
            Self::Pilot(t) => t.dump_summary(),
            Self::SpaParam(t) => t.dump_summary(),
            Self::Result(t) => t.dump_summary(),
            Self::SlgSe(t) => t.dump_summary(),
            Self::Symbols(t) => t.dump_summary(),
            Self::Ui(t) => t.dump_summary(),
        }
    }

    /// 一行概要：`[kind] records=N …`。
    pub fn summary_line(&self) -> String {
        match self {
            Self::Map(t) => {
                let c = t.counts();
                format!(
                    "[Map] records={} title={:?} AW={} EF={} MF={} MO={} LF={} scenes={}",
                    t.raw.len(),
                    t.stage.title,
                    c.aw,
                    c.ef,
                    c.mf,
                    c.mo,
                    c.lf,
                    t.scenes.len()
                )
            }
            Self::Unit(t) => format!(
                "[Unit] records={} units={}",
                t.record_count(),
                t.units.len()
            ),
            Self::Weapon(t) => format!(
                "[Weapon] records={} weapons={}",
                t.record_count(),
                t.weapons.len()
            ),
            Self::Pilot(t) => format!(
                "[Pilot] records={} pilots={}",
                t.record_count(),
                t.pilots.len()
            ),
            Self::SpaParam(t) => format!(
                "[SpaParam] records={} PARAMS={} SLGParamsForXBox={}",
                t.raw.len(),
                t.params.len(),
                t.xbox.len()
            ),
            Self::Result(t) => format!(
                "[Result] records={} cells=7x6 total={:?}",
                t.raw.len(),
                t.total
            ),
            Self::SlgSe(t) => format!(
                "[SlgSe] records={} groups={} settings={}",
                t.raw.len(),
                t.groups.len(),
                t.settings.len()
            ),
            Self::Symbols(t) => format!(
                "[Symbols] records={} section={:?} symbols={}",
                t.raw.len(),
                t.section,
                t.map.len()
            ),
            Self::Ui(t) => format!(
                "[Ui] records={} sections={}",
                t.record_count(),
                t.sections.len()
            ),
        }
    }
}

fn is_pilot_name(lower: &str) -> bool {
    let Some(stem) = lower.strip_suffix(".tbl") else {
        return false;
    };
    let Some(rest) = stem
        .strip_prefix("pa_")
        .or_else(|| stem.strip_prefix("pe_"))
        .or_else(|| stem.strip_prefix("pn_"))
        .or_else(|| stem.strip_prefix("po_"))
    else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// 按文件名分派并解析（[`SlgTable::parse`] 的自由函数形式）。
pub fn parse_table(name: &str, bytes: &[u8]) -> Result<SlgTable, SlgError> {
    SlgTable::parse(name, bytes)
}

/// 多张 SLG 表的轻量集合：键是规范化后的文件名（小写）；**无 I/O、无游戏状态**。
///
/// 典型用法：调用方从 `Assets` / `HubArchive` 读出字节后 [`SlgTables::insert`]；
/// M1/M2 用 [`SlgTables::get`] 或类型化访问器（[`SlgTables::map`] 等）取表。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SlgTables {
    tables: BTreeMap<String, SlgTable>,
}

impl SlgTables {
    /// 空集合。
    pub fn new() -> Self {
        Self::default()
    }

    /// 解析并插入一张表（同名会覆盖）。返回插入后的表引用。
    pub fn insert(&mut self, name: &str, bytes: &[u8]) -> Result<&SlgTable, SlgError> {
        let key = normalize_name(name);
        let table = SlgTable::parse(name, bytes)?;
        Ok(self.tables.entry(key).or_insert(table))
    }

    /// 直接插入已解析好的表（同名会覆盖，返回旧值）。
    pub fn insert_table(&mut self, name: &str, table: SlgTable) -> Option<SlgTable> {
        self.tables.insert(normalize_name(name), table)
    }

    /// 按名字取表（不区分路径前缀/ASCII 大小写）。
    pub fn get(&self, name: &str) -> Option<&SlgTable> {
        self.tables.get(&normalize_name(name))
    }

    /// 已加载的表数。
    pub fn len(&self) -> usize {
        self.tables.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tables.is_empty()
    }

    /// 已加载的规范化表名（按字典序）。
    pub fn names(&self) -> Vec<&str> {
        self.tables.keys().map(String::as_str).collect()
    }

    /// 按名字迭代 `(规范化表名, 表)`（字典序）。
    pub fn iter(&self) -> impl Iterator<Item = (&str, &SlgTable)> {
        self.tables.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// 全部表的原始记录总数。
    pub fn record_count(&self) -> usize {
        self.tables.values().map(SlgTable::record_count).sum()
    }

    /// 取关卡表。
    pub fn map(&self, name: &str) -> Option<&StageTable> {
        match self.get(name)? {
            SlgTable::Map(t) => Some(t),
            _ => None,
        }
    }

    /// 取单位定义表。
    pub fn unit_index(&self, name: &str) -> Option<&UnitIndex> {
        match self.get(name)? {
            SlgTable::Unit(t) => Some(t),
            _ => None,
        }
    }

    /// 取武器表。
    pub fn weapon_table(&self, name: &str) -> Option<&WeaponTable> {
        match self.get(name)? {
            SlgTable::Weapon(t) => Some(t),
            _ => None,
        }
    }

    /// 取机师表。
    pub fn pilot_table(&self, name: &str) -> Option<&PilotTable> {
        match self.get(name)? {
            SlgTable::Pilot(t) => Some(t),
            _ => None,
        }
    }

    /// 取 `SPAPARAM.tbl`。
    pub fn spaparam(&self, name: &str) -> Option<&SpaParamTable> {
        match self.get(name)? {
            SlgTable::SpaParam(t) => Some(t),
            _ => None,
        }
    }

    /// 取 `Result.tbl`。
    pub fn result_table(&self, name: &str) -> Option<&ResultTable> {
        match self.get(name)? {
            SlgTable::Result(t) => Some(t),
            _ => None,
        }
    }

    /// 取 `SLG_SE.tbl`。
    pub fn slg_se(&self, name: &str) -> Option<&SlgSeTable> {
        match self.get(name)? {
            SlgTable::SlgSe(t) => Some(t),
            _ => None,
        }
    }

    /// 取符号表。
    pub fn symbols(&self, name: &str) -> Option<&SymbolTable> {
        match self.get(name)? {
            SlgTable::Symbols(t) => Some(t),
            _ => None,
        }
    }

    /// 取通用 UI 名表。
    pub fn ui(&self, name: &str) -> Option<&UiTable> {
        match self.get(name)? {
            SlgTable::Ui(t) => Some(t),
            _ => None,
        }
    }

    /// 多行摘要：头部一行总数 + 每张表一行概要，随后附每张表的 `dump_summary()` 明细。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "SlgTables {{ tables={}, records={} }}\n",
            self.tables.len(),
            self.record_count()
        );
        for (name, table) in &self.tables {
            s.push_str(&format!("  {name}: {}\n", table.summary_line()));
        }
        for (name, table) in &self.tables {
            s.push_str(&format!("===== {name} =====\n{}", table.dump_summary()));
        }
        s
    }
}

impl fmt::Display for SlgTables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.dump_summary())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_name_strips_path_prefix_and_lowercases() {
        assert_eq!(normalize_name("PA_0111.tbl"), "pa_0111.tbl");
        assert_eq!(
            normalize_name("dat\\gadat002.pak+mp01_1_1.tbl"),
            "mp01_1_1.tbl"
        );
        assert_eq!(
            normalize_name("Dat/gadat020.pak+EFSm2Nm.tbl"),
            "efsm2nm.tbl"
        );
        assert_eq!(normalize_name("  Wepon1.idx  "), "wepon1.idx");
    }

    #[test]
    fn map_name_classification() {
        assert!(is_map_name("mp01_1_1.tbl"));
        assert!(is_map_name("mp11_1_1.tbl"));
        assert!(is_map_name("mp06_1_11.tbl"));
        assert!(!is_map_name("mp01_1.tbl"));
        assert!(!is_map_name("mp1_1_1.tbl"));
        assert!(!is_map_name("mp01_1_1a.tbl"));
        assert!(!is_map_name("spaparam.tbl"));
        assert!(!is_map_name("mp01_1_1.idx"));
    }

    #[test]
    fn pilot_name_classification() {
        for n in ["pa_0111.tbl", "pe_0111.tbl", "pn_0411.tbl", "po_0311.tbl"] {
            assert!(is_pilot_name(n), "{n}");
        }
        for n in [
            "pa_.tbl",
            "px_0111.tbl",
            "pa_0111.idx",
            "pa-0111.tbl",
            "pafwin.t32",
        ] {
            assert!(!is_pilot_name(n), "{n}");
        }
    }

    #[test]
    fn unknown_names_and_garbage_bytes_are_errors_not_panics() {
        let err = SlgTable::parse("whatever.bin", b"not a table").unwrap_err();
        assert!(matches!(err, SlgError::UnknownTable { .. }));
        // 名字认识，但字节不是 IIDX → 底层错误，不 panic
        let err = SlgTable::parse("mp01_1_1.tbl", b"").unwrap_err();
        assert!(matches!(err, SlgError::Iidx(_)));
        let err = SlgTable::parse("Wepon1.idx", b"NOPE").unwrap_err();
        assert!(matches!(err, SlgError::Iidx(_)));
        for name in [
            "spaparam.tbl",
            "result.tbl",
            "slg_se.tbl",
            "sesm2nm.tbl",
            "efsm2nm.tbl",
            "slgf_32.tbl",
            "rmenu32.tbl",
            "unit_aw1.idx",
            "pa_0111.tbl",
        ] {
            assert!(SlgTable::parse(name, b"").is_err(), "{name}");
            assert!(
                SlgTable::parse(name, b"IIDX\xff\xff\xff\xff").is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn empty_collection_has_stable_summary_and_typed_accessors() {
        let mut t = SlgTables::new();
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
        assert_eq!(t.record_count(), 0);
        assert!(t.names().is_empty());
        assert_eq!(t.dump_summary(), "SlgTables { tables=0, records=0 }\n");
        assert!(t.map("mp01_1_1.tbl").is_none());
        assert!(t.unit_index("Unit_AW1.idx").is_none());
        assert!(t.weapon_table("Wepon1.idx").is_none());
        assert!(t.pilot_table("PA_0111.tbl").is_none());
        assert!(t.spaparam("SPAPARAM.tbl").is_none());
        assert!(t.result_table("Result.tbl").is_none());
        assert!(t.slg_se("SLG_SE.tbl").is_none());
        assert!(t.symbols("SESm2Nm.tbl").is_none());
        assert!(t.ui("SLGF_32.tbl").is_none());
        assert!(t.insert("nope.bin", b"").is_err());
        assert!(t.is_empty(), "失败的 insert 不应留下空条目");
    }
}
