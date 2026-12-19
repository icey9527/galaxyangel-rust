//! 有所有权的原始记录与标量/列表解析助手。
//!
//! `fmt_tbl::Iidx` 是零拷贝借用视图；本 crate 的结构体希望独立于原始字节
//! 存活（方便测试里「读出字节 → 解析 → 丢字节」），所以把每条记录复制成
//! [`RawEntry`]。值保持原始字节，解码只发生在访问时。

use codepage::CodePage;
use fmt_tbl::{Entry, Iidx};

use crate::SlgError;

/// 中文本体（CP936 / GBK）是这些表的实际编码；日文版可能为 CP932。
pub const DEFAULT_CODEPAGE: CodePage = CodePage::Cp936;

/// 把原始字节按 CP936 解码为文本（永不失败：非法序列替换为 U+FFFD）。
///
/// 表里的 ASCII 值（数字、文件名）解码后原样不变。
pub fn decode_text(bytes: &[u8]) -> String {
    DEFAULT_CODEPAGE.decode(bytes)
}

/// 一条 IIDX 记录的**拥有所有权**副本：段名、键、id、名字、原始值字节。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    /// 所属段名（如 `STAGE` / `AW_UNIT` / `UN1000`）。
    pub section: String,
    /// 条目键：ordinal 时是存储的整数下标（如 100），named 时是 [`fmt_tbl::key_hash`]。
    pub key: u32,
    /// `0xFFFF_FFFF` = named；否则 = 该条目的整数下标。
    pub id: u32,
    /// named 条目的名字；ordinal 条目为 `None`。
    pub name: Option<String>,
    /// 原始值字节（已去掉 IIDX 的结尾 NUL，**未做任何编码转换**）。
    pub value: Vec<u8>,
}

impl RawEntry {
    /// 从 [`fmt_tbl::Entry`] 复制一条记录。
    pub fn from_entry(e: &Entry<'_>) -> Self {
        Self {
            section: e.section.to_string(),
            key: e.key,
            id: e.id,
            name: e.name.map(str::to_string),
            value: e.value.to_vec(),
        }
    }

    /// 值按 CP936 解码成字符串。
    pub fn text(&self) -> String {
        self.text_with(DEFAULT_CODEPAGE)
    }

    /// 值按指定代码页解码。
    pub fn text_with(&self, cp: CodePage) -> String {
        cp.decode(&self.value)
    }

    /// 值作为 UTF-8 字符串（只对 ASCII/UTF-8 值成立）；非 UTF-8 时为 `None`。
    pub fn as_utf8(&self) -> Option<&str> {
        std::str::from_utf8(&self.value).ok()
    }

    /// 是否为 named 条目。
    pub fn is_named(&self) -> bool {
        self.name.is_some()
    }

    /// 值按十进制/`0x` 十六进制解析为 `i64`。
    pub fn parse_i64(&self) -> Option<i64> {
        parse_i64(&self.value)
    }

    /// 值按有符号 32 位整数解析。
    pub fn parse_i32(&self) -> Option<i32> {
        parse_i32(&self.value)
    }

    /// 值按无符号 32 位整数解析。
    pub fn parse_u32(&self) -> Option<u32> {
        parse_u32(&self.value)
    }

    /// 值按有限 `f32` 解析。
    pub fn parse_f32(&self) -> Option<f32> {
        parse_f32(&self.value)
    }

    /// 值按 `ON`/`OFF` 解析；其它文本为 `None`。
    pub fn parse_on_off(&self) -> Option<bool> {
        on_off(self.as_utf8()?)
    }
}

/// `ON` → `true`，`OFF` → `false`；其余（含小写、空白变体）不算合法。
pub(crate) fn on_off(s: &str) -> Option<bool> {
    match s.trim() {
        "ON" => Some(true),
        "OFF" => Some(false),
        _ => None,
    }
}

/// 字符串 → `i64`：支持首尾空白、正负号、`0x`/`0X` 十六进制。
pub fn parse_i64(bytes: &[u8]) -> Option<i64> {
    let s = std::str::from_utf8(bytes).ok()?.trim();
    if s.is_empty() {
        return None;
    }
    let (neg, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if body.starts_with('+') || body.starts_with('-') {
        return None;
    }
    let magnitude = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() {
            return None;
        }
        i64::from_str_radix(hex, 16).ok()?
    } else {
        body.parse::<i64>().ok()?.checked_abs()?
    };
    if neg {
        magnitude.checked_neg()
    } else {
        Some(magnitude)
    }
}

/// 字符串 → `i32`（范围检查，溢出为 `None`）。
pub fn parse_i32(bytes: &[u8]) -> Option<i32> {
    i32::try_from(parse_i64(bytes)?).ok()
}

/// 字符串 → `u32`（负数/溢出为 `None`）。
pub fn parse_u32(bytes: &[u8]) -> Option<u32> {
    u32::try_from(parse_i64(bytes)?).ok()
}

/// 字符串 → 有限 `f32`（拒绝 NaN / 无穷与空串）。
pub fn parse_f32(bytes: &[u8]) -> Option<f32> {
    let s = std::str::from_utf8(bytes).ok()?.trim();
    if s.is_empty() {
        return None;
    }
    let v: f32 = s.parse().ok()?;
    v.is_finite().then_some(v)
}

/// 逗号分隔的 `i32` 列表，**必须恰好 `N` 项**。
pub fn parse_i32_list<const N: usize>(bytes: &[u8]) -> Option<[i32; N]> {
    let s = std::str::from_utf8(bytes).ok()?;
    let mut out = [0i32; N];
    let mut it = s.split(',');
    for slot in out.iter_mut() {
        *slot = parse_i32(it.next()?.as_bytes())?;
    }
    if it.next().is_some() {
        return None;
    }
    Some(out)
}

/// 逗号分隔的 `f32` 列表，**必须恰好 `N` 项**且每项都是有限数。
pub fn parse_f32_list<const N: usize>(bytes: &[u8]) -> Option<[f32; N]> {
    let s = std::str::from_utf8(bytes).ok()?;
    let mut out = [0f32; N];
    let mut it = s.split(',');
    for slot in out.iter_mut() {
        *slot = parse_f32(it.next()?.as_bytes())?;
    }
    if it.next().is_some() {
        return None;
    }
    Some(out)
}

/// 把整张 IIDX 表按「段表顺序 → 段内键升序」复制成原始记录列表。
pub(crate) fn collect_raw(iidx: &Iidx<'_>) -> Vec<RawEntry> {
    let mut out = Vec::with_capacity(iidx.len());
    for section in iidx.sections() {
        out.extend(iidx.entries_in(section).map(|e| RawEntry::from_entry(&e)));
    }
    out
}

/// 一个段的拥有所有权的原始视图 + 带错误定位的取值助手（内部用）。
#[derive(Debug, Clone)]
pub(crate) struct RawSection {
    pub(crate) name: String,
    /// `entries_in(section)` 的顺序（键升序；ordinal 与 named 都在）。
    pub(crate) entries: Vec<RawEntry>,
}

impl RawSection {
    /// 取一段；段不存在 → [`SlgError::MissingSection`]。空段是合法的。
    pub(crate) fn take(iidx: &Iidx<'_>, section: &str) -> Result<Self, SlgError> {
        if iidx.section_hash(section).is_none() {
            return Err(SlgError::MissingSection {
                section: section.to_string(),
            });
        }
        let entries = iidx
            .entries_in(section)
            .map(|e| RawEntry::from_entry(&e))
            .collect();
        Ok(Self {
            name: section.to_string(),
            entries,
        })
    }

    /// 按 ordinal 键找原始记录（只看 `name.is_none()` 的条目）。
    pub(crate) fn raw(&self, key: u32) -> Option<&RawEntry> {
        self.entries
            .iter()
            .find(|e| e.name.is_none() && e.key == key)
    }

    /// 按名字找 named 条目的原始记录。
    #[allow(dead_code)]
    pub(crate) fn raw_named(&self, name: &str) -> Option<&RawEntry> {
        self.entries
            .iter()
            .find(|e| e.name.as_deref() == Some(name))
    }

    pub(crate) fn req_raw(&self, key: u32) -> Result<&RawEntry, SlgError> {
        self.raw(key).ok_or_else(|| SlgError::MissingKey {
            section: self.name.clone(),
            key,
        })
    }

    /// 取 ordinal 键的文本；键缺失 → 错误，空串是合法值（返回 `""`）。
    pub(crate) fn req_text(&self, key: u32) -> Result<String, SlgError> {
        Ok(self.req_raw(key)?.text())
    }

    pub(crate) fn req_i32(&self, key: u32) -> Result<i32, SlgError> {
        let e = self.req_raw(key)?;
        parse_i32(&e.value).ok_or_else(|| SlgError::BadValue {
            section: self.name.clone(),
            key,
            expected: "i32",
            got: e.text(),
        })
    }

    pub(crate) fn req_f32(&self, key: u32) -> Result<f32, SlgError> {
        let e = self.req_raw(key)?;
        parse_f32(&e.value).ok_or_else(|| SlgError::BadValue {
            section: self.name.clone(),
            key,
            expected: "f32",
            got: e.text(),
        })
    }

    /// 取 `ON`/`OFF` 开关值。
    pub(crate) fn req_on_off(&self, key: u32) -> Result<bool, SlgError> {
        let e = self.req_raw(key)?;
        let text = e.text();
        on_off(&text).ok_or_else(|| SlgError::BadValue {
            section: self.name.clone(),
            key,
            expected: "ON/OFF",
            got: text,
        })
    }

    pub(crate) fn req_i32_list<const N: usize>(&self, key: u32) -> Result<[i32; N], SlgError> {
        let e = self.req_raw(key)?;
        parse_i32_list(&e.value).ok_or_else(|| SlgError::BadValue {
            section: self.name.clone(),
            key,
            expected: "N 项 i32 列表",
            got: e.text(),
        })
    }

    pub(crate) fn req_f32_list<const N: usize>(&self, key: u32) -> Result<[f32; N], SlgError> {
        let e = self.req_raw(key)?;
        parse_f32_list(&e.value).ok_or_else(|| SlgError::BadValue {
            section: self.name.clone(),
            key,
            expected: "N 项 f32 列表",
            got: e.text(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_accept_decimal_signs_and_hex() {
        assert_eq!(parse_i64(b"4000"), Some(4000));
        assert_eq!(parse_i32(b" -16 "), Some(-16));
        assert_eq!(parse_i32(b"+7"), Some(7));
        assert_eq!(parse_i32(b"0x104"), Some(260));
        assert_eq!(parse_i32(b"-0x10"), Some(-16));
        assert_eq!(parse_i32(b"0x"), None);
        assert_eq!(parse_i32(b""), None);
        assert_eq!(parse_i32(b"4.00"), None);
        assert_eq!(parse_i32(b"abc"), None);
        assert_eq!(parse_i32(b"99999999999999999999"), None);
        assert_eq!(parse_u32(b"-1"), None);
        assert_eq!(parse_u32(b"4294967295"), Some(u32::MAX));
    }

    #[test]
    fn floats_accept_decimals_and_reject_non_finite() {
        assert_eq!(parse_f32(b"0.618409"), Some(0.618409_f32));
        assert_eq!(parse_f32(b"4.00"), Some(4.0));
        assert_eq!(parse_f32(b"-14000.000000"), Some(-14000.0));
        assert_eq!(parse_f32(b" 10 "), Some(10.0));
        assert!(parse_f32(b"NaN").is_none());
        assert!(parse_f32(b"inf").is_none());
        assert!(parse_f32(b"").is_none());
        assert!(parse_f32(b"0.1.2").is_none());
    }

    #[test]
    fn fixed_length_lists_are_strict() {
        let flags: Option<[i32; 8]> = parse_i32_list(b"1,1,0,0,0,0,0,0");
        assert_eq!(flags, Some([1, 1, 0, 0, 0, 0, 0, 0]));
        let short: Option<[i32; 8]> = parse_i32_list(b"1,1,0");
        assert!(short.is_none());
        let long: Option<[i32; 3]> = parse_i32_list(b"1,2,3,4");
        assert!(long.is_none());
        let m: Option<[f32; 2]> = parse_f32_list(b"0.0,-1.0");
        assert_eq!(m, Some([0.0, -1.0]));
        let f: Option<[f32; 16]> = parse_f32_list(b"0,1,0,1,0,1,0,1,0,1,0,1,0,1,0,1");
        assert!(f.is_some());
        let bad: Option<[f32; 2]> = parse_f32_list(b"0.0,NaN");
        assert!(bad.is_none());
    }

    #[test]
    fn on_off_is_exact_uppercase() {
        assert_eq!(on_off("ON"), Some(true));
        assert_eq!(on_off("OFF"), Some(false));
        assert_eq!(on_off("on"), None);
        assert_eq!(on_off(""), None);
        assert_eq!(on_off("1"), None);
    }

    #[test]
    fn cp936_decode_matches_gbk_samples() {
        // mp01_1_1 STAGE #30 的原始字节：·全歼敌军舰队
        let raw: &[u8] = &[
            0xA1, 0xA4, 0xC8, 0xAB, 0xBC, 0xDF, 0xB5, 0xD0, 0xBE, 0xFC, 0xBD, 0xA2, 0xB6, 0xD3,
        ];
        assert_eq!(decode_text(raw), "·全歼敌军舰队");
        // 纯 ASCII 不变
        assert_eq!(decode_text(b"PA_0111.tbl"), "PA_0111.tbl");
        // 保留原始字节不丢
        let e = RawEntry {
            section: "STAGE".into(),
            key: 30,
            id: 30,
            name: None,
            value: raw.to_vec(),
        };
        assert_eq!(e.value, raw);
        assert_eq!(e.text(), "·全歼敌军舰队");
        assert!(e.as_utf8().is_none());
        assert!(!e.text_with(CodePage::Cp932).is_empty());
    }
}
