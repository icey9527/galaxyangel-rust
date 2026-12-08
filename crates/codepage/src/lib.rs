//! 统一编码边界层：支持简体中文（GBK / CP936）与日文（CP932 / Shift-JIS）在运行期按启动配置切换一次。
//!
//! 外部容器、脚本、INI 文本均在读取边界由 [`CodePage`] 转为 UTF-8 `String`，
//! 内部排版与渲染层只处理 UTF-8 / `char`。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::sync::OnceLock;

/// 简体中文 GBK 映射表（126 前导 × 190 尾字节 × u16LE = 47880 字节）。
const GBK_TABLE: &[u8] = include_bytes!("gbk.bin");
/// 日文 CP932 映射表（60 前导 × 188 尾字节 × u16LE = 22560 字节）。
const CP932_TABLE: &[u8] = include_bytes!("cp932.bin");

const GBK_LEAD_MIN: u8 = 0x81;
const GBK_LEAD_MAX: u8 = 0xFE;
const GBK_TRAIL_MIN: u8 = 0x40;
const GBK_TRAIL_MAX: u8 = 0xFE;
const GBK_TRAIL_SKIP: u8 = 0x7F;
const GBK_TRAIL_COUNT: usize = 190;

const CP932_TRAIL_COUNT: usize = 188;

/// 支持的原版代码页。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CodePage {
    /// 简体中文版（Windows CP936 / GBK，默认）。
    #[default]
    Gbk,
    /// 日文版（Windows CP932 / Shift-JIS）。
    Cp932,
}

/// 一个「字节 → 字符」的解码步结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decoded {
    /// 正常解出一个字符，消耗 `len` 个输入字节。
    Char {
        /// 解出的字符。
        ch: char,
        /// 消耗的字节数（1 = 单字节，2 = DBCS）。
        len: usize,
    },
    /// 该序列在当前代码页里没有对应字符，消耗 `len` 字节并产出 `U+FFFD`。
    Invalid {
        /// 消耗的字节数。
        len: usize,
    },
}

static GLOBAL_CODEPAGE: OnceLock<CodePage> = OnceLock::new();

/// 设置全局代码页（启动时调用一次；若已设置则保持首次设置的值）。
pub fn set(cp: CodePage) {
    let _ = GLOBAL_CODEPAGE.set(cp);
}

/// 读取全局代码页；尚未显式设置时默认返回 [`CodePage::Gbk`]。
pub fn get() -> CodePage {
    GLOBAL_CODEPAGE.get().copied().unwrap_or_default()
}

/// 若已显式设置则返回 `Some(CodePage)`，否则返回 `None`（供测试或启动探针检查）。
pub fn try_get() -> Option<CodePage> {
    GLOBAL_CODEPAGE.get().copied()
}

impl CodePage {
    /// 从配置/命令行字符串解析代码页。
    ///
    /// 识别 `gbk` / `gb2312` / `936` / `cp936` 以及 `cp932` / `shift_jis` / `shift-jis` / `sjis` / `932`。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "gbk" | "gb2312" | "cp936" | "936" => Some(Self::Gbk),
            "cp932" | "shift_jis" | "shift-jis" | "sjis" | "932" => Some(Self::Cp932),
            _ => None,
        }
    }

    /// 规范化短名（`"gbk"` / `"cp932"`）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gbk => "gbk",
            Self::Cp932 => "cp932",
        }
    }

    /// 单字节在当前代码页下是否合法。
    ///
    /// * GBK：`0x00..=0x7F`（ASCII）
    /// * CP932：`0x00..=0x7F`（ASCII）与 `0xA1..=0xDF`（半角片假名与日文半角标点）
    #[inline]
    pub const fn is_single_byte(self, b: u8) -> bool {
        match self {
            Self::Gbk => b < 0x80,
            Self::Cp932 => b < 0x80 || (b >= 0xA1 && b <= 0xDF),
        }
    }

    /// 该字节在当前代码页下是否是双字节前导字节（DBCS lead byte）。
    ///
    /// * GBK：`0x81..=0xFE`
    /// * CP932：`0x81..=0x9F` 与 `0xE0..=0xFC`
    #[inline]
    pub const fn is_lead_byte(self, b: u8) -> bool {
        match self {
            Self::Gbk => b >= GBK_LEAD_MIN && b <= GBK_LEAD_MAX,
            Self::Cp932 => (b >= 0x81 && b <= 0x9F) || (b >= 0xE0 && b <= 0xFC),
        }
    }

    /// 该字节在当前代码页下是否是合法的双字节尾字节（DBCS trail byte）。
    ///
    /// * GBK：`0x40..=0xFE` 且跳过 `0x7F`
    /// * CP932：`0x40..=0x7E` 与 `0x80..=0xFC`
    #[inline]
    pub const fn is_trail_byte(self, b: u8) -> bool {
        match self {
            Self::Gbk => b >= GBK_TRAIL_MIN && b <= GBK_TRAIL_MAX && b != GBK_TRAIL_SKIP,
            Self::Cp932 => (b >= 0x40 && b <= 0x7E) || (b >= 0x80 && b <= 0xFC),
        }
    }

    /// 解码一对双字节序列；无效返回 `None`。
    pub fn decode_pair(self, lead: u8, trail: u8) -> Option<char> {
        match self {
            Self::Gbk => decode_pair_gbk(lead, trail),
            Self::Cp932 => decode_pair_cp932(lead, trail),
        }
    }

    /// 一个 Unicode 字符在当前原版代码页下占几字节（用于行宽计数）。
    ///
    /// * ASCII（`ch.is_ascii()`）在两版中均占 1 字节；
    /// * CP932 下半角假名与日文半角标点（`U+FF61..=U+FF9F`，对应 `0xA1..=0xDF`）占 1 字节；
    /// * 其余非 ASCII 字符占 2 字节。
    #[inline]
    pub const fn byte_width(self, ch: char) -> usize {
        if ch.is_ascii() {
            return 1;
        }
        if matches!(self, Self::Cp932) && matches!(ch, '\u{FF61}'..='\u{FF9F}') {
            return 1;
        }
        2
    }

    /// 从字节流头部解出**下一个**字符（不消费整个串）。
    pub fn next(self, bytes: &[u8]) -> Decoded {
        let Some(&b0) = bytes.first() else {
            return Decoded::Invalid { len: 0 };
        };
        if self.is_single_byte(b0) {
            let ch = match self {
                Self::Gbk => b0 as char,
                Self::Cp932 => {
                    if b0 < 0x80 {
                        b0 as char
                    } else {
                        // CP932 0xA1..=0xDF 精确映射到 Unicode U+FF61..=U+FF9F
                        char::from_u32(0xFF61 + u32::from(b0 - 0xA1)).unwrap_or('\u{FFFD}')
                    }
                }
            };
            return Decoded::Char { ch, len: 1 };
        }
        if !self.is_lead_byte(b0) {
            return Decoded::Invalid { len: 1 };
        }
        let Some(&b1) = bytes.get(1) else {
            return Decoded::Invalid { len: 1 };
        };
        if !self.is_trail_byte(b1) {
            return Decoded::Invalid { len: 1 };
        }
        match self.decode_pair(b0, b1) {
            Some(ch) => Decoded::Char { ch, len: 2 },
            None => Decoded::Invalid { len: 2 },
        }
    }

    /// 字节串 → UTF-8 `String`。无效序列替换为 `U+FFFD`，永不 panic。
    pub fn decode(self, bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match self.next(&bytes[i..]) {
                Decoded::Char { ch, len } => {
                    out.push(ch);
                    i += len;
                }
                Decoded::Invalid { len } => {
                    out.push('\u{FFFD}');
                    i += len.max(1);
                }
            }
        }
        out
    }

    /// 带原始字节偏移的解码（脚本正文专用：`offsets[i]` 是第 `i` 个字符在 `raw` 的起点）。
    pub fn decode_with_offsets(self, raw: &[u8]) -> (String, Vec<u32>) {
        let mut text = String::with_capacity(raw.len());
        let mut offsets = Vec::with_capacity(raw.len());
        let mut i = 0usize;
        while i < raw.len() {
            offsets.push(i as u32);
            match self.next(&raw[i..]) {
                Decoded::Char { ch, len } => {
                    text.push(ch);
                    i += len;
                }
                Decoded::Invalid { len } => {
                    text.push('\u{FFFD}');
                    i += len.max(1);
                }
            }
        }
        (text, offsets)
    }

    /// 禁则表专用：把 2 字节码数组转成 `Vec<char>`（跳过 ASCII 项与无法解码项）。
    pub fn decode_pairs_to_chars(self, pairs: &[[u8; 2]]) -> Vec<char> {
        let mut out = Vec::with_capacity(pairs.len());
        for &pair in pairs {
            if pair[0].is_ascii() {
                continue;
            }
            for ch in self.decode(&pair).chars() {
                if ch != '\u{FFFD}' {
                    out.push(ch);
                }
            }
        }
        out
    }
}

/// 仅用于启动时的一次性启发式探测（对一组样本字节统计无效序列与日文假名特征）。
///
/// 当两者同样无错或样本全为 ASCII 时默认偏向 [`CodePage::Gbk`]。
pub fn detect_bytes(sample: &[u8]) -> CodePage {
    let gbk_bad = count_invalid(CodePage::Gbk, sample);
    let cp932_bad = count_invalid(CodePage::Cp932, sample);
    if cp932_bad < gbk_bad {
        CodePage::Cp932
    } else if gbk_bad < cp932_bad {
        CodePage::Gbk
    } else {
        // 两边都无错时，若出现典型的 Shift-JIS 平假名/片假名或半角假名而 GBK 下不会出现它们
        let cp932_text = CodePage::Cp932.decode(sample);
        let has_kana = cp932_text
            .chars()
            .any(|c| matches!(c, '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | '\u{FF66}'..='\u{FF9F}'));
        if has_kana {
            CodePage::Cp932
        } else {
            CodePage::Gbk
        }
    }
}

fn count_invalid(cp: CodePage, bytes: &[u8]) -> usize {
    let mut bad = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match cp.next(&bytes[i..]) {
            Decoded::Char { len, .. } => i += len,
            Decoded::Invalid { len } => {
                bad += 1;
                i += len.max(1);
            }
        }
    }
    bad
}

fn decode_pair_gbk(lead: u8, trail: u8) -> Option<char> {
    if !CodePage::Gbk.is_lead_byte(lead) || !CodePage::Gbk.is_trail_byte(trail) {
        return None;
    }
    let lead_idx = usize::from(lead - GBK_LEAD_MIN);
    let trail_idx = if trail < GBK_TRAIL_SKIP {
        usize::from(trail - GBK_TRAIL_MIN)
    } else {
        usize::from(trail - GBK_TRAIL_MIN) - 1
    };
    let at = (lead_idx * GBK_TRAIL_COUNT + trail_idx) * 2;
    let lo = *GBK_TABLE.get(at)? as u32;
    let hi = *GBK_TABLE.get(at + 1)? as u32;
    let cp = lo | (hi << 8);
    if cp == 0 {
        None
    } else {
        char::from_u32(cp)
    }
}

fn decode_pair_cp932(lead: u8, trail: u8) -> Option<char> {
    let lead_idx = match lead {
        0x81..=0x9F => usize::from(lead - 0x81),
        0xE0..=0xFC => (0x9F - 0x81 + 1) + usize::from(lead - 0xE0),
        _ => return None,
    };
    let trail_idx = match trail {
        0x40..=0x7E => usize::from(trail - 0x40),
        0x80..=0xFC => (0x7E - 0x40 + 1) + usize::from(trail - 0x80),
        _ => return None,
    };
    let at = (lead_idx * CP932_TRAIL_COUNT + trail_idx) * 2;
    let lo = *CP932_TABLE.get(at)? as u32;
    let hi = *CP932_TABLE.get(at + 1)? as u32;
    let cp = lo | (hi << 8);
    if cp == 0 {
        None
    } else {
        char::from_u32(cp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_recognizes_aliases() {
        assert_eq!(CodePage::parse("gbk"), Some(CodePage::Gbk));
        assert_eq!(CodePage::parse("GB2312"), Some(CodePage::Gbk));
        assert_eq!(CodePage::parse("936"), Some(CodePage::Gbk));
        assert_eq!(CodePage::parse("cp932"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("Shift_JIS"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("sjis"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("932"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("utf-8"), None);
    }

    #[test]
    fn cp932_halfwidth_kana_and_fullwidth_decode_correctly() {
        // 1. 半角假名（CP932 单字节 0xA1..=0xDF，GBK 无单字节非 ASCII）
        assert_eq!(CodePage::Cp932.decode(&[0xB1]), "ｱ");
        assert_eq!(CodePage::Cp932.decode(&[0xA1]), "｡");
        assert_eq!(CodePage::Cp932.byte_width('ｱ'), 1);
        assert_eq!(CodePage::Gbk.byte_width('ｱ'), 2);

        // 2. 全角假名
        assert_eq!(CodePage::Cp932.decode(&[0x82, 0xA0]), "あ");
        assert_eq!(CodePage::Cp932.decode(&[0x83, 0x41]), "ア");
        assert_eq!(CodePage::Cp932.byte_width('あ'), 2);

        // 3. 汉字（同一汉字在两套编码里字节不同）
        assert_eq!(CodePage::Cp932.decode(&[0x93, 0xFA]), "日");
        assert_eq!(CodePage::Gbk.decode(&[0xC8, 0xD5]), "日");

        // 4. 同一字节对在两版解出不同字 → 证明切换有效
        assert_eq!(CodePage::Cp932.decode(&[0x81, 0x78]), "』");
        assert_ne!(
            CodePage::Gbk.decode(&[0x81, 0x78]),
            CodePage::Cp932.decode(&[0x81, 0x78])
        );
    }

    #[test]
    fn gbk_and_cp932_exhaustive_pairs_never_panic() {
        for b0 in 0x80u8..=0xFF {
            for b1 in 0x00u8..=0xFF {
                let s1 = CodePage::Gbk.decode(&[b0, b1]);
                let s2 = CodePage::Cp932.decode(&[b0, b1]);
                assert!(!s1.is_empty());
                assert!(!s2.is_empty());
            }
        }
    }

    #[test]
    fn detect_bytes_identifies_sjis_and_gbk_samples() {
        // "この" (Shift-JIS A4 B3 A4 CE) vs GBK "楷体" (BF AC CC E5)
        assert_eq!(detect_bytes(&[0xB3, 0xBF, 0x82, 0xA0]), CodePage::Cp932);
        // "……不过" (GBK)
        assert_eq!(
            detect_bytes(&[0xA1, 0xAD, 0xB2, 0xBB, 0xB9, 0xFD]),
            CodePage::Gbk
        );
    }
}
