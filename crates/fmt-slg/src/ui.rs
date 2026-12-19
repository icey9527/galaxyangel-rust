//! 通用「多段 ordinal 字符串表」：`SLGF_32.tbl` / `SLGF_16.tbl`（14 段，282 条记录）
//! 与 `RMenu32.tbl`（4 段，214 条记录）。
//!
//! 这些表的值几乎全是资源名 / 路径前缀 / 数字文本，段内以 ordinal 键排列；
//! 本模块只做**无字段猜测**的通用解析（段 → 键 → 文本 + raw），
//! 具体哪个键是哪个 UI 资源名由后续 M3 消费方按原版代码确认。

use std::collections::BTreeMap;

use fmt_tbl::Iidx;

use crate::raw::{RawEntry, RawSection};
use crate::SlgError;

/// 一个段：`键 → 文本`（`BTreeMap`，按 key 升序） + 原始记录。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UiSection {
    pub name: String,
    pub entries: BTreeMap<u32, String>,
    pub raw: Vec<RawEntry>,
}

impl UiSection {
    /// 按键取文本。
    pub fn get(&self, key: u32) -> Option<&str> {
        self.entries.get(&key).map(String::as_str)
    }

    /// 该段 ordinal 记录数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 按键取原始记录。
    pub fn raw_entry(&self, key: u32) -> Option<&RawEntry> {
        self.raw.iter().find(|e| e.name.is_none() && e.key == key)
    }
}

/// 多段通用字符串表的拥有所有权视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UiTable {
    /// 各段（按 IIDX 段表顺序 = 段哈希升序；不是 docs 里列举的顺序）。
    pub sections: Vec<UiSection>,
}

impl UiTable {
    /// 解析任意多段 ordinal 字符串表（`SLGF_32/16`、`RMenu32`）。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let mut sections = Vec::new();
        for name in iidx.sections() {
            let sec = RawSection::take(&iidx, name)?;
            let mut entries = BTreeMap::new();
            for e in &sec.entries {
                if e.name.is_none() {
                    entries.insert(e.key, e.text());
                }
            }
            sections.push(UiSection {
                name: name.to_string(),
                entries,
                raw: sec.entries,
            });
        }
        Ok(Self { sections })
    }

    /// 按段名取段。
    pub fn section(&self, name: &str) -> Option<&UiSection> {
        self.sections.iter().find(|s| s.name == name)
    }

    /// 按 `(段名, 键)` 取文本。
    pub fn get(&self, section: &str, key: u32) -> Option<&str> {
        self.section(section)?.get(key)
    }

    /// 某段的 ordinal 记录数（段不存在为 0）。
    pub fn count(&self, section: &str) -> usize {
        self.section(section).map(UiSection::len).unwrap_or(0)
    }

    /// 全部段的 ordinal 记录总数。
    pub fn record_count(&self) -> usize {
        self.sections.iter().map(UiSection::len).sum()
    }

    /// 段名列表（IIDX 段表顺序）。
    pub fn section_names(&self) -> Vec<&str> {
        self.sections.iter().map(|s| s.name.as_str()).collect()
    }

    /// 人类可读摘要（段名按字典序输出，便于跨 32/16 位表对比）。
    pub fn dump_summary(&self) -> String {
        let mut order: Vec<&UiSection> = self.sections.iter().collect();
        order.sort_by(|a, b| a.name.cmp(&b.name));
        let mut s = format!(
            "UiTable {{ sections={}, records={} }}\n",
            self.sections.len(),
            self.record_count()
        );
        for sec in order {
            s.push_str(&format!("  [{}] {} records\n", sec.name, sec.len()));
            for (k, v) in &sec.entries {
                s.push_str(&format!("    #{k} = {v:?}\n"));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_ui_table_has_no_sections() {
        let t = UiTable::default();
        assert_eq!(t.record_count(), 0);
        assert!(t.section("Info").is_none());
        assert_eq!(t.count("Info"), 0);
        assert_eq!(t.get("Info", 1), None);
        assert!(t.section_names().is_empty());
    }
}
