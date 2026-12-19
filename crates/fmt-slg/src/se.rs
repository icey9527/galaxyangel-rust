//! 音效 / 特效符号表：
//!
//! - `SLG_SE.tbl`：1 段 `SoundElements`，518 条记录 = 512 条 ordinal（64 组 × 8 键）
//!   + 6 条 named 全局设置（`Path/Distance/Num/Rolloff/Doppler/VOICE`）。
//!   每组：`#0` 波形文件名（如 `ses_0201.wav`），`#1..#7` 七个参数文本。
//! - `SESm2Nm.tbl`：1 段 `SE_Symbol2Number`，64 条 named：音效符号名 → 编号（0..63）。
//! - `EFSm2Nm.tbl`：1 段 `EFFECT_Symbol2Number`，320 条 named：特效符号名 → 编号。

use std::collections::BTreeMap;

use fmt_tbl::Iidx;

use crate::raw::{collect_raw, parse_f32, parse_i32, parse_u32, RawEntry, RawSection};
use crate::SlgError;

/// 一条音效定义（`SLG_SE.tbl` 里 8 条 ordinal 记录一组）。
#[derive(Debug, Clone, PartialEq)]
pub struct SeDef {
    /// 组号（= `base_key / 10`，真数据 0..=63）。
    pub index: u32,
    /// 组基址（`#0`, `#10`, …, `#630`）。
    pub base_key: u32,
    /// `#0` 波形文件名（如 `ses_0201.wav` / `seb_0101.wav`）。**A**
    pub file: String,
    /// `#1..#7` 七个参数的原始文本（真数据如 `3,0,0,0,0,0,0` 或 `1,360,360,0,800,1200,0.1`）。**A**（原样）
    pub fields: [String; 7],
    /// 本组的 8 条原始记录（按绝对键升序）。
    pub raw: Vec<RawEntry>,
}

impl SeDef {
    /// 第 `i` 个参数（0-based，对应键 `#1 + i`）的原始文本。
    pub fn field(&self, i: usize) -> Option<&str> {
        self.fields.get(i).map(String::as_str)
    }

    /// 第 `i` 个参数按 `i32` 解析。
    pub fn field_i32(&self, i: usize) -> Option<i32> {
        parse_i32(self.fields.get(i)?.as_bytes())
    }

    /// 第 `i` 个参数按 `f32` 解析。
    pub fn field_f32(&self, i: usize) -> Option<f32> {
        parse_f32(self.fields.get(i)?.as_bytes())
    }

    /// 取本组某个偏移（0..=7）的原始记录。
    pub fn entry(&self, offset: u32) -> Option<&RawEntry> {
        self.raw.iter().find(|e| e.key == self.base_key + offset)
    }
}

/// `SLG_SE.tbl` 的拥有所有权视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SlgSeTable {
    /// 64 组音效定义（按组号升序）。
    pub groups: Vec<SeDef>,
    /// 6 条 named 全局设置（键名 → 文本值）。
    pub settings: BTreeMap<String, String>,
    /// 全表 518 条原始记录。
    pub raw: Vec<RawEntry>,
}

impl SlgSeTable {
    /// 解析 `SLG_SE.tbl`。要求 `SoundElements` 段存在、每组 8 键齐全。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let sec = RawSection::take(&iidx, "SoundElements")?;
        let mut groups_map: BTreeMap<u32, Vec<RawEntry>> = BTreeMap::new();
        let mut settings = BTreeMap::new();
        for e in &sec.entries {
            if let Some(name) = &e.name {
                settings.insert(name.clone(), e.text());
            } else {
                let base = e.key - e.key % 10;
                groups_map.entry(base).or_default().push(e.clone());
            }
        }
        let mut groups = Vec::with_capacity(groups_map.len());
        for (base_key, mut entries) in groups_map {
            entries.sort_by_key(|e| e.key);
            let group_sec = RawSection {
                name: sec.name.clone(),
                entries: entries.clone(),
            };
            let mut fields: [String; 7] = Default::default();
            for (i, slot) in fields.iter_mut().enumerate() {
                *slot = group_sec.req_text(base_key + 1 + i as u32)?;
            }
            groups.push(SeDef {
                index: base_key / 10,
                base_key,
                file: group_sec.req_text(base_key)?,
                fields,
                raw: entries,
            });
        }
        let raw = collect_raw(&iidx);
        Ok(Self {
            groups,
            settings,
            raw,
        })
    }

    /// 按组号（0 起）取音效定义。
    pub fn get(&self, index: u32) -> Option<&SeDef> {
        self.groups.iter().find(|g| g.index == index)
    }

    /// named 设置的文本值（`Path`/`Distance`/`Num`/`Rolloff`/`Doppler`/`VOICE`）。
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings.get(key).map(String::as_str)
    }

    /// named 设置按 `i32` 解析（如 `Num` = 64、`VOICE` = 65）。
    pub fn setting_i32(&self, key: &str) -> Option<i32> {
        parse_i32(self.setting(key)?.as_bytes())
    }

    /// named 设置按 `f32` 解析（如 `Distance` = 1.0、`Rolloff` = 4.0、`Doppler` = 2.5）。
    pub fn setting_f32(&self, key: &str) -> Option<f32> {
        parse_f32(self.setting(key)?.as_bytes())
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "SlgSeTable {{ groups={}, settings={}, records={} }}\n",
            self.groups.len(),
            self.settings.len(),
            self.raw.len()
        );
        for (k, v) in &self.settings {
            s.push_str(&format!("  setting {k}={v:?}\n"));
        }
        for g in &self.groups {
            s.push_str(&format!(
                "  #{} {} fields=[{}]\n",
                g.index,
                g.file,
                g.fields.join(", ")
            ));
        }
        s
    }
}

/// 符号 → 编号表（`SESm2Nm.tbl` / `EFSm2Nm.tbl`）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SymbolTable {
    /// 唯一的段名（`SE_Symbol2Number` 或 `EFFECT_Symbol2Number`）。
    pub section: String,
    /// 符号名 → 编号（`BTreeMap` 保证顺序确定）。
    pub map: BTreeMap<String, u32>,
    /// 全部原始记录（保留原始顺序与文本）。
    pub raw: Vec<RawEntry>,
}

impl SymbolTable {
    /// 解析符号表：要求**恰好 1 段**、全部是 named 记录、值都能解析成 `u32`。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let sections = iidx.sections();
        if sections.len() != 1 {
            return Err(SlgError::BadFormat {
                what: "符号表（SESm2Nm/EFSm2Nm）应恰好有 1 个段",
            });
        }
        let section = sections[0].to_string();
        let sec = RawSection::take(&iidx, &section)?;
        let mut map = BTreeMap::new();
        for e in &sec.entries {
            let Some(name) = &e.name else {
                return Err(SlgError::BadFormat {
                    what: "符号表的记录应全部是 named（名字→编号）",
                });
            };
            let number = parse_u32(&e.value).ok_or_else(|| SlgError::BadValue {
                section: section.clone(),
                key: e.key,
                expected: "u32 编号",
                got: e.text(),
            })?;
            map.insert(name.clone(), number);
        }
        let raw = collect_raw(&iidx);
        Ok(Self { section, map, raw })
    }

    /// 按符号名取编号（如 `SLGSE_riper_` → 17）。
    pub fn get(&self, symbol: &str) -> Option<u32> {
        self.map.get(symbol).copied()
    }

    /// 编号 → 所有映射到它的符号（稀有；主要给 dump/调试用）。
    pub fn symbols_for(&self, number: u32) -> Vec<&str> {
        self.map
            .iter()
            .filter(|(_, &n)| n == number)
            .map(|(s, _)| s.as_str())
            .collect()
    }

    /// 记录数（= 符号数）。
    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "SymbolTable {{ section={:?}, symbols={}, records={} }}\n",
            self.section,
            self.map.len(),
            self.raw.len()
        );
        for (k, v) in &self.map {
            s.push_str(&format!("  {k} = {v}\n"));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_se_and_symbol_tables() {
        let se = SlgSeTable::default();
        assert!(se.get(0).is_none());
        assert_eq!(se.setting("Path"), None);
        assert_eq!(se.setting_i32("Num"), None);
        let sym = SymbolTable::default();
        assert!(sym.is_empty());
        assert_eq!(sym.get("SLGSE_focus_"), None);
        assert!(sym.symbols_for(0).is_empty());
    }
}
