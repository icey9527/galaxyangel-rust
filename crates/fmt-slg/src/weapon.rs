//! `Wepon1.idx` 武器表：92 个 `WE###` 段，每段一个武器定义。
//!
//! 真数据（`gadat002.pak` #328，解压 137834 B，4524 条记录）：
//! 每段含 `#1` 武器代码、`#2` 类型码（`BS1F`/`MS1F`/`SA1F` …）、`#3` 中文名、
//! `#4..#6` 模型 `.mox`（或 `NULL`）、`#7` 类别码（`WC04`…）、`#8` 开火 SE 符号、
//! `#9` 命中 SE 符号、**`#10..#23` 14 个数值字段（原始文本）**、`#24` RGB、
//! 以及 `#30` 之后的更多字段（原样保留）。
//!
//! 这 14 个数值在 docs/171 §2.2 里只按顺序列出（`WE001: 5, 4000, 1000, 4.00, 400,
//! 0.75, 5, 1000, 0, 8, 0, 0, 0, 1`），**没有逐个取证其战斗语义**，所以这里
//! 只保留 `fields: [String; 14]` 原始文本 + 有类型的取值 helper，不猜名字。

use fmt_tbl::Iidx;

use crate::raw::{parse_f32, parse_i32, RawEntry, RawSection};
use crate::SlgError;

/// 武器段里 14 个数值字段的 ordinal 键（`#10..#23`，连续）。
pub const WEAPON_FIELD_KEYS: [u32; 14] = [10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];

/// 14 个数值字段的个数。
pub const WEAPON_FIELDS: usize = 14;

/// 一把武器的定义（`Wepon1.idx` 的一个 `WE###` 段）。
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponDef {
    /// 段名（如 `WE001`）。
    pub section: String,
    /// `#1` 武器代码（如 `WE001`，与段名一致）。**A**
    pub code: String,
    /// `#2` 类型码（如 `BS1F` / `SA1F` / `MS1F`）。**A**（值）
    pub type_code: String,
    /// `#3` 中文名（如 `光束炮`）。**A**
    pub name: String,
    /// `#4`/`#5`/`#6` 模型 `.mox` 名（真数据多为 `NULL`，`WE002` 为 `oe402A/B/C.mox`）。**A**（值）
    pub mox: [String; 3],
    /// `#7` 类别码（如 `WC04`）。**A**（值）/ C（语义）
    pub category: String,
    /// `#8` 开火音效符号（如 `SLGSE_fire20_`）。**A**（值）
    pub se_fire: String,
    /// `#9` 命中音效符号（如 `SLGSE_hit01_`）。**A**（值）
    pub se_hit: String,
    /// `#10..#23` 的 14 个数值字段，**原始文本**（如 `"4.00"` / `"0.75"` / `"999999"`）。**A**（原样）
    pub fields: [String; WEAPON_FIELDS],
    /// `#24` RGB 颜色（`r,g,b`）。**A**（值）
    pub rgb_24: [i32; 3],
    /// 该段的全部原始记录（`#30` 之后未命名的键都在这里）。
    pub raw: Vec<RawEntry>,
}

impl WeaponDef {
    fn from_section(sec: &RawSection) -> Result<Self, SlgError> {
        let mut fields: [String; WEAPON_FIELDS] = Default::default();
        for (slot, key) in fields.iter_mut().zip(WEAPON_FIELD_KEYS) {
            *slot = sec.req_text(key)?;
        }
        Ok(Self {
            section: sec.name.clone(),
            code: sec.req_text(1)?,
            type_code: sec.req_text(2)?,
            name: sec.req_text(3)?,
            mox: [sec.req_text(4)?, sec.req_text(5)?, sec.req_text(6)?],
            category: sec.req_text(7)?,
            se_fire: sec.req_text(8)?,
            se_hit: sec.req_text(9)?,
            fields,
            rgb_24: sec.req_i32_list::<3>(24)?,
            raw: sec.entries.clone(),
        })
    }

    /// 第 `i` 个数值字段（0-based，对应键 `#10 + i`）的原始文本。
    pub fn field(&self, i: usize) -> Option<&str> {
        self.fields.get(i).map(String::as_str)
    }

    /// 第 `i` 个数值字段按整数解析；像 `"4.00"` 这种带小数的文本返回 `None`。
    pub fn field_i32(&self, i: usize) -> Option<i32> {
        parse_i32(self.fields.get(i)?.as_bytes())
    }

    /// 第 `i` 个数值字段按 `f32` 解析（整数写法也能解析）。
    pub fn field_f32(&self, i: usize) -> Option<f32> {
        parse_f32(self.fields.get(i)?.as_bytes())
    }

    /// 按原始 ordinal 键取记录（如 `#30`、`#100`、`#213`）。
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

/// `Wepon1.idx` 的拥有所有权视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeaponTable {
    /// 92 个武器定义（按段表顺序）。
    pub weapons: Vec<WeaponDef>,
}

impl WeaponTable {
    /// 解析 `Wepon1.idx`。真数据 92 段，全部段都要求 `#1..#24` 所需的键存在。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let mut weapons = Vec::new();
        for section in iidx.sections() {
            let sec = RawSection::take(&iidx, section)?;
            weapons.push(WeaponDef::from_section(&sec)?);
        }
        Ok(Self { weapons })
    }

    /// 按段名/代码（`WE001` 等，不区分 ASCII 大小写）查找。
    pub fn get(&self, code: &str) -> Option<&WeaponDef> {
        self.weapons
            .iter()
            .find(|w| w.section.eq_ignore_ascii_case(code) || w.code.eq_ignore_ascii_case(code))
    }

    pub fn len(&self) -> usize {
        self.weapons.len()
    }

    pub fn is_empty(&self) -> bool {
        self.weapons.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, WeaponDef> {
        self.weapons.iter()
    }

    /// 全部武器定义占用的原始记录总数（真数据 4524）。
    pub fn record_count(&self) -> usize {
        self.weapons.iter().map(|w| w.raw.len()).sum()
    }

    /// 人类可读摘要。
    pub fn dump_summary(&self) -> String {
        let mut s = format!(
            "WeaponTable {{ weapons={}, records={} }}\n",
            self.weapons.len(),
            self.record_count()
        );
        for w in &self.weapons {
            s.push_str(&format!(
                "  {} {} {} fields=[{}]\n",
                w.code,
                w.type_code,
                w.name,
                w.fields.join(", ")
            ));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_keys_are_contiguous_10_to_23() {
        assert_eq!(WEAPON_FIELD_KEYS[0], 10);
        assert_eq!(WEAPON_FIELD_KEYS[WEAPON_FIELDS - 1], 23);
        for (i, k) in WEAPON_FIELD_KEYS.iter().enumerate() {
            assert_eq!(*k, 10 + i as u32);
        }
    }

    #[test]
    fn empty_weapon_table_is_empty() {
        let t = WeaponTable::default();
        assert!(t.is_empty());
        assert_eq!(t.len(), 0);
        assert_eq!(t.record_count(), 0);
        assert!(t.get("WE001").is_none());
    }
}
