//! `Unit_*.idx` 单位定义表：每张表多段 `UNxxxx`，每段是一个单位。
//!
//! 真数据（6 张，均在 `gadat002.pak`）：
//!
//! | 文件 | pak# | 段数 | 记录数 |
//! |---|---|---:|---:|
//! | `Unit_AW1.idx` | 252 | 12 | 2616 |
//! | `Unit_AW2.idx` | 262 | 12 | 2616 |
//! | `Unit_AW3.idx` | 271 | 12 | 2616 |
//! | `Unit_EF1.idx` | 141 | 13 | 3006 |
//! | `Unit_MO1.idx` | 282 | 5 | 490 |
//! | `Unit_MF1.idx` | 195 | 3 | 381 |
//!
//! 每段内是 ordinal 记录（键从 1 起、稀疏）：`#1` 单位代码、`#2` 中文名、
//! `#3` 阵营/系列码（`SI11`）、`#4` 职业/舰种码（`CL01`）、`#5` 中文定位、
//! `#10`/`#11` 数值、`#15` RGB、`#20..#22` 三个 `.mox` 模型；
//! 武器槽在 `#308 + 20*k`（值 `WE###`，指向 `Wepon1.idx` 的段名）。
//! 其余（`#100`/`#102`/`#104` 数值、`#110..#119`、`#130..#134` 等）保留 raw，
//! 可用 [`UnitDef::i32`] / [`UnitDef::f32`] / [`UnitDef::text`] 按原键读取。

use fmt_tbl::Iidx;

use crate::raw::{RawEntry, RawSection};
use crate::SlgError;

/// 一个单位定义（`Unit_*.idx` 的一个 `UNxxxx` 段）。
#[derive(Debug, Clone, PartialEq)]
pub struct UnitDef {
    /// 段名 = 单位代码（如 `UN1000`）。
    pub code: String,
    /// `#1` 单位代码（如 `UN1000`，与段名一致）。**A**
    pub id: String,
    /// `#2` 中文名（如 `艾尔西欧鲁`）。**A**
    pub name: String,
    /// `#3` 系列/阵营码（如 `SI11` / `SI20` / `SI80` / `SI30`）。**A**（值）
    pub series: String,
    /// `#4` 类别码（如 `CL01` 航母 / `CL02` 纹章机 / `CL11` …）。**A**（值）
    pub class_code: String,
    /// `#5` 中文定位（如 `挖掘用航母`）。**A**
    pub role: String,
    /// `#10` 数值（如 780 / 50 / 300；也可能 0）。语义未证（B: 疑似耐久相关）。
    pub field_10: i32,
    /// `#11` 数值（如 240 / 28 / 50）。语义未证（B）。
    pub field_11: i32,
    /// `#15` RGB 颜色（`r,g,b`）。**A**（值）
    pub color_15: [i32; 3],
    /// `#20`/`#21`/`#22` 三个 `.mox` 模型名（6 张表 57 个单位全部存在且非 NULL）。**A**
    pub mox: [String; 3],
    /// 武器槽（键 `308 + 20*k`，值为 `WE###`；按槽号升序；MO/MF 单位没有武器）。**A**
    pub weapons: Vec<String>,
    /// 该段的全部原始记录（含 `#100` 等未在结构体里命名的键）。
    pub raw: Vec<RawEntry>,
}

impl UnitDef {
    fn from_section(sec: &RawSection) -> Result<Self, SlgError> {
        let weapons = sec
            .entries
            .iter()
            .filter(|e| e.name.is_none())
            .filter(|e| e.value.len() == 5 && e.value.starts_with(b"WE"))
            .map(RawEntry::text)
            .collect();
        Ok(Self {
            code: sec.name.clone(),
            id: sec.req_text(1)?,
            name: sec.req_text(2)?,
            series: sec.req_text(3)?,
            class_code: sec.req_text(4)?,
            role: sec.req_text(5)?,
            field_10: sec.req_i32(10)?,
            field_11: sec.req_i32(11)?,
            color_15: sec.req_i32_list::<3>(15)?,
            mox: [sec.req_text(20)?, sec.req_text(21)?, sec.req_text(22)?],
            weapons,
            raw: sec.entries.clone(),
        })
    }

    /// 按原始 ordinal 键取记录（如 `#100`、`#104`、`#932`）。
    pub fn raw_entry(&self, key: u32) -> Option<&RawEntry> {
        self.raw.iter().find(|e| e.name.is_none() && e.key == key)
    }

    /// 按原始键取 CP936 文本。
    pub fn text(&self, key: u32) -> Option<String> {
        self.raw_entry(key).map(RawEntry::text)
    }

    /// 按原始键取 `i32`（支持 `0x` 十六进制，如 `#120 = 0x00000397`）。
    pub fn i32(&self, key: u32) -> Option<i32> {
        self.raw_entry(key)?.parse_i32()
    }

    /// 按原始键取 `u32`。
    pub fn u32(&self, key: u32) -> Option<u32> {
        self.raw_entry(key)?.parse_u32()
    }

    /// 按原始键取 `f32`。
    pub fn f32(&self, key: u32) -> Option<f32> {
        self.raw_entry(key)?.parse_f32()
    }

    /// 按原始键取 `ON`/`OFF`。
    pub fn on_off(&self, key: u32) -> Option<bool> {
        self.raw_entry(key)?.parse_on_off()
    }
}

/// 解析 `Unit_*.idx` 的拥有所有权视图：段名 → [`UnitDef`]（按段表顺序）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UnitIndex {
    pub units: Vec<UnitDef>,
}

impl UnitIndex {
    /// 按题目约定返回 `Vec<UnitDef>`：表中每个 `UNxxxx` 段一个 [`UnitDef`]。
    ///
    /// 输入必须是合法 IIDX；任何段的必需字段缺失/类型不符都返回 [`SlgError`]。
    pub fn parse(bytes: &[u8]) -> Result<Vec<UnitDef>, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let mut units = Vec::new();
        for section in iidx.sections() {
            let sec = RawSection::take(&iidx, section)?;
            units.push(UnitDef::from_section(&sec)?);
        }
        Ok(units)
    }

    /// 与 [`UnitIndex::parse`] 相同，但包成集合条目类型（供 [`crate::SlgTable`] 用）。
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SlgError> {
        Ok(Self {
            units: Self::parse(bytes)?,
        })
    }

    /// 按单位代码（段名，如 `UN1000`）或 `#1` 字段查找；ASCII 不区分大小写。
    pub fn get(&self, code: &str) -> Option<&UnitDef> {
        self.units
            .iter()
            .find(|u| u.code.eq_ignore_ascii_case(code) || u.id.eq_ignore_ascii_case(code))
    }

    pub fn len(&self) -> usize {
        self.units.len()
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, UnitDef> {
        self.units.iter()
    }

    /// 该表里所有单位定义占用的原始记录总数（各段 `raw.len()` 之和）。
    pub fn record_count(&self) -> usize {
        self.units.iter().map(|u| u.raw.len()).sum()
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "UnitIndex {{ units={}, records={} }}\n",
            self.units.len(),
            self.record_count()
        );
        for u in &self.units {
            s.push_str(&format!(
                "  {} {:?} {} {} {} field10={} field11={} rgb={:?} mox={:?} weapons={}\n",
                u.code,
                u.name,
                u.series,
                u.class_code,
                u.role,
                u.field_10,
                u.field_11,
                u.color_15,
                u.mox,
                u.weapons.join(",")
            ));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_unit_index_is_empty() {
        let idx = UnitIndex::default();
        assert!(idx.is_empty());
        assert_eq!(idx.len(), 0);
        assert_eq!(idx.record_count(), 0);
        assert!(idx.get("UN1000").is_none());
    }
}
