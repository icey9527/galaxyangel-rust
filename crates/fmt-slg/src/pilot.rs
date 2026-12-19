//! 机师表 `PA_XXXX.tbl` / `PE_XXXX.tbl` / `PN_XXXX.tbl` / `PO_XXXX.tbl`。
//!
//! 真数据（`gadat002.pak`）：每张表若干段 `PI####`，每段一个机师。
//! `#1` = 机师代码（与段名一致）、`#2` = 中文名、`#3` 起为更多数值/参数
//! （各表记录数从 77 到 323 不等，语义未细读，全部保留 raw）。
//!
//! 关卡表 `STAGE #50..#54` 依次引用 PA/PE/PN/PO 表（见 [`crate::StageDef::pilot_tables`]）。

use fmt_tbl::Iidx;

use crate::raw::{RawEntry, RawSection};
use crate::SlgError;

/// 一个机师（`PA/PE/PN/PO_XXXX.tbl` 的一个 `PI####` 段）。
#[derive(Debug, Clone, PartialEq)]
pub struct PilotDef {
    /// 段名 = 机师代码（如 `PI1000`）。
    pub code: String,
    /// `#1` 机师代码（与段名一致）。**A**
    pub id: String,
    /// `#2` 中文名（如 `塔克特·麦雅兹`）。**A**
    pub name: String,
    /// 该段的全部原始记录（`#3` 之后的参数都在这里）。
    pub raw: Vec<RawEntry>,
}

impl PilotDef {
    fn from_section(sec: &RawSection) -> Result<Self, SlgError> {
        Ok(Self {
            code: sec.name.clone(),
            id: sec.req_text(1)?,
            name: sec.req_text(2)?,
            raw: sec.entries.clone(),
        })
    }

    /// 按原始 ordinal 键取记录。
    pub fn raw_entry(&self, key: u32) -> Option<&RawEntry> {
        self.raw.iter().find(|e| e.name.is_none() && e.key == key)
    }

    /// 按原始键取 CP936 文本。
    pub fn text(&self, key: u32) -> Option<String> {
        self.raw_entry(key).map(RawEntry::text)
    }

    /// 按原始键取 `i32`。
    pub fn i32(&self, key: u32) -> Option<i32> {
        self.raw_entry(key)?.parse_i32()
    }

    /// 按原始键取 `f32`。
    pub fn f32(&self, key: u32) -> Option<f32> {
        self.raw_entry(key)?.parse_f32()
    }
}

/// 一张机师表（`PA_0111.tbl` 等）的拥有所有权视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PilotTable {
    pub pilots: Vec<PilotDef>,
}

impl PilotTable {
    /// 解析一张机师表：每个 `PI####` 段要求 `#1`/`#2` 存在。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let mut pilots = Vec::new();
        for section in iidx.sections() {
            // 机师表的段名应当都是 PI####；不满足时仍按段解析，但段名原样保留。
            let sec = RawSection::take(&iidx, section)?;
            pilots.push(PilotDef::from_section(&sec)?);
        }
        Ok(Self { pilots })
    }

    /// 按机师代码（如 `PI1000`，不区分 ASCII 大小写）查找。
    pub fn get(&self, code: &str) -> Option<&PilotDef> {
        self.pilots
            .iter()
            .find(|p| p.code.eq_ignore_ascii_case(code) || p.id.eq_ignore_ascii_case(code))
    }

    /// 按中文名精确查找。
    pub fn find_by_name(&self, name: &str) -> Option<&PilotDef> {
        self.pilots.iter().find(|p| p.name == name)
    }

    pub fn len(&self) -> usize {
        self.pilots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pilots.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, PilotDef> {
        self.pilots.iter()
    }

    /// 所有机师段的原始记录总数。
    pub fn record_count(&self) -> usize {
        self.pilots.iter().map(|p| p.raw.len()).sum()
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "PilotTable {{ pilots={}, records={} }}\n",
            self.pilots.len(),
            self.record_count()
        );
        for p in &self.pilots {
            s.push_str(&format!("  {} {:?}\n", p.code, p.name));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_pilot_table_is_empty() {
        let t = PilotTable::default();
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
        assert_eq!(t.record_count(), 0);
        assert!(t.get("PI1000").is_none());
        assert!(t.find_by_name("塔克特·麦雅兹").is_none());
    }
}
