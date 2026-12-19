//! `SPAPARAM.tbl`：必杀技/特效参数表。
//!
//! 真数据（`gadat002.pak` #311，解压 6874 B）：**198 条记录、2 段**
//! （docs/171 §2.2 写「各 99 条」，以真数据为准）：
//!
//! - `PARAMS`：**189 条** ordinal，键 `#100..#980`（稀疏）；
//! - `SLGParamsForXBox`：**9 条** ordinal，键 `#100,#101,#102,#103,#110,#111,#112,#120,#121`。
//!
//! 键同名、值不同（PC vs Xbox 参数），例如 `PARAMS.#100=4000` 对
//! `SLGParamsForXBox.#100=10000`。值有整数、十六进制（`#104=0x104`）、
//! 符号名（`#105=SLG_EFFECT_SPATTACK_GA001_000`）与资源名（`#200=ou07A.mox`）。
//!
//! 这里保留为 `键 → CP936 文本` 的映射（`BTreeMap` 而不是 `HashMap`，为了
//! dump/测试的确定性；查询语义相同）外加 typed helper 与原始记录。

use std::collections::BTreeMap;

use fmt_tbl::Iidx;

use crate::raw::{collect_raw, parse_f32, parse_i32, RawEntry, RawSection};
use crate::SlgError;

/// `SPAPARAM.tbl` 的拥有所有权视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpaParamTable {
    /// `PARAMS` 段（PC 参数；真数据 189 键）。
    pub params: BTreeMap<u32, String>,
    /// `SLGParamsForXBox` 段（Xbox 参数；真数据 9 键）。
    pub xbox: BTreeMap<u32, String>,
    /// 两段的全部原始记录（段表顺序 → 键升序）。
    pub raw: Vec<RawEntry>,
}

impl SpaParamTable {
    /// 解析 `SPAPARAM.tbl`；要求 `PARAMS` 与 `SLGParamsForXBox` 两段都在。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let params = RawSection::take(&iidx, "PARAMS")?;
        let xbox = RawSection::take(&iidx, "SLGParamsForXBox")?;
        let raw = collect_raw(&iidx);
        Ok(Self {
            params: ordinal_map(&params),
            xbox: ordinal_map(&xbox),
            raw,
        })
    }

    /// PC `PARAMS` 段的文本值。
    pub fn get(&self, key: u32) -> Option<&str> {
        self.params.get(&key).map(String::as_str)
    }

    /// Xbox `SLGParamsForXBox` 段的文本值。
    pub fn get_xbox(&self, key: u32) -> Option<&str> {
        self.xbox.get(&key).map(String::as_str)
    }

    /// PC 参数按 `i32` 解析（支持 `0x104` → 260）。
    pub fn get_i32(&self, key: u32) -> Option<i32> {
        parse_i32(self.get(key)?.as_bytes())
    }

    /// PC 参数按 `u32` 解析。
    pub fn get_u32(&self, key: u32) -> Option<u32> {
        crate::raw::parse_u32(self.get(key)?.as_bytes())
    }

    /// PC 参数按 `f32` 解析。
    pub fn get_f32(&self, key: u32) -> Option<f32> {
        parse_f32(self.get(key)?.as_bytes())
    }

    /// Xbox 参数按 `i32` 解析。
    pub fn get_xbox_i32(&self, key: u32) -> Option<i32> {
        parse_i32(self.get_xbox(key)?.as_bytes())
    }

    /// 按 `(段名, 键)` 取原始记录。
    pub fn raw_entry(&self, section: &str, key: u32) -> Option<&RawEntry> {
        self.raw
            .iter()
            .find(|e| e.section == section && e.name.is_none() && e.key == key)
    }

    /// 两段记录总数（真数据 198）。
    pub fn record_count(&self) -> usize {
        self.params.len() + self.xbox.len()
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "SpaParamTable {{ PARAMS={}, SLGParamsForXBox={}, records={} }}\n",
            self.params.len(),
            self.xbox.len(),
            self.raw.len()
        );
        for (k, v) in &self.params {
            match self.xbox.get(k) {
                Some(x) => s.push_str(&format!("  #{k}: {v:?} (Xbox: {x:?})\n")),
                None => s.push_str(&format!("  #{k}: {v:?}\n")),
            }
        }
        for (k, v) in &self.xbox {
            if !self.params.contains_key(k) {
                s.push_str(&format!("  Xbox-only #{k}: {v:?}\n"));
            }
        }
        s
    }
}

fn ordinal_map(sec: &RawSection) -> BTreeMap<u32, String> {
    sec.entries
        .iter()
        .filter(|e| e.name.is_none())
        .map(|e| (e.key, e.text()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_spaparam_is_empty() {
        let t = SpaParamTable::default();
        assert!(t.get(100).is_none());
        assert!(t.get_xbox(100).is_none());
        assert_eq!(t.record_count(), 0);
        assert_eq!(t.raw_entry("PARAMS", 100), None);
    }
}
