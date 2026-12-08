//! 统一编码边界层：基于 `encoding_rs` 支持简体中文（CP936 / 936）与日文（CP932 / 932）
//! 在运行期按启动配置切换一次。
//!
//! 外部容器与脚本的原始字节在读取/写盘边界由 [`CodePage`] 转为 UTF-8 `String` 或编码回原版字节，
//! INI 配置文件与内部排版/渲染层直接使用 UTF-8。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::sync::OnceLock;

use encoding_rs::{CoderResult, Encoding, GBK, SHIFT_JIS};

/// 支持的原版代码页（按 Windows 代码页编号命名）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CodePage {
    /// 简体中文版（Windows CP936，默认；对应 GDI charset `0x86` = 134）。
    #[default]
    Cp936,
    /// 日文版（Windows CP932 / Shift-JIS；对应 GDI charset `0x80` = 128）。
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

/// 读取全局代码页；尚未显式设置时默认返回 [`CodePage::Cp936`]。
pub fn get() -> CodePage {
    GLOBAL_CODEPAGE.get().copied().unwrap_or_default()
}

/// 若已显式设置则返回 `Some(CodePage)`，否则返回 `None`（供测试或启动探针检查）。
pub fn try_get() -> Option<CodePage> {
    GLOBAL_CODEPAGE.get().copied()
}

impl CodePage {
    /// 对应的 `encoding_rs` 权威编码实例。
    #[inline]
    pub fn encoding(self) -> &'static Encoding {
        match self {
            Self::Cp936 => GBK,
            Self::Cp932 => SHIFT_JIS,
        }
    }

    /// Windows 代码页数字编号（`936` / `932`）。
    #[inline]
    pub const fn codepage_id(self) -> u32 {
        match self {
            Self::Cp936 => 936,
            Self::Cp932 => 932,
        }
    }

    /// Win32 GDI `lfCharSet` 编号（`0x86` = 中文 / `0x80` = 日文）。
    #[inline]
    pub const fn charset_id(self) -> u8 {
        match self {
            Self::Cp936 => 0x86,
            Self::Cp932 => 0x80,
        }
    }

    /// 从数字编号解析（支持 Windows 代码页 `936`/`932` 以及 GDI `lfCharSet` `134`/`128`）。
    pub const fn from_id(id: u32) -> Option<Self> {
        match id {
            936 | 134 => Some(Self::Cp936),
            932 | 128 => Some(Self::Cp932),
            _ => None,
        }
    }

    /// 从配置/命令行字符串解析代码页。
    ///
    /// 优先支持纯数字（`936` / `932`、`0x86` / `0x80`、`134` / `128`），
    /// 同时兼容 `cp936` / `cp932` / `gbk` / `gb2312` / `shift_jis` / `sjis`。
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if let Some(hex) = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
        {
            return u32::from_str_radix(hex, 16).ok().and_then(Self::from_id);
        }
        if let Ok(num) = trimmed.parse::<u32>() {
            return Self::from_id(num);
        }
        match trimmed.to_ascii_lowercase().as_str() {
            "cp936" | "gbk" | "gb2312" => Some(Self::Cp936),
            "cp932" | "shift_jis" | "shift-jis" | "sjis" => Some(Self::Cp932),
            _ => None,
        }
    }

    /// 规范化配置值（数字字符串 `"936"` / `"932"`）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cp936 => "936",
            Self::Cp932 => "932",
        }
    }

    /// 该字节在当前代码页下是否是双字节前导字节（由 `encoding_rs` 流式解码器判定）。
    #[inline]
    pub fn is_lead_byte(self, b: u8) -> bool {
        if b < 0x80 {
            return false;
        }
        let mut dec = self.encoding().new_decoder_without_bom_handling();
        let mut buf = [0u8; 8];
        let (res, read, written, err) = dec.decode_to_utf8(&[b], &mut buf, false);
        matches!(res, CoderResult::InputEmpty) && read == 1 && written == 0 && !err
    }

    /// 解码一对双字节序列；无效返回 `None`。
    pub fn decode_pair(self, lead: u8, trail: u8) -> Option<char> {
        let pair = [lead, trail];
        let (cow, had_errors) = self.encoding().decode_without_bom_handling(&pair);
        if had_errors {
            return None;
        }
        let mut chars = cow.chars();
        let ch = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        Some(ch)
    }

    /// 一个 Unicode 字符在当前原版代码页下占几字节（用于行宽计数）。
    ///
    /// * CP936：ASCII 占 1 字节，其余（含 `€` `0xA2 0xE3`）均占 2 字节；
    /// * CP932：由 `encoding_rs::SHIFT_JIS` 编码长度决定（ASCII 与半角假名占 1 字节，全角占 2 字节）。
    #[inline]
    pub fn byte_width(self, ch: char) -> usize {
        if ch.is_ascii() {
            return 1;
        }
        match self {
            Self::Cp936 => 2,
            Self::Cp932 => {
                let mut utf8 = [0u8; 4];
                let s = ch.encode_utf8(&mut utf8);
                let (bytes, _, unmappable) = SHIFT_JIS.encode(s);
                if unmappable {
                    2
                } else {
                    bytes.len()
                }
            }
        }
    }

    /// 从字节流头部解出**下一个**字符（不消费整个串）。
    pub fn next(self, bytes: &[u8]) -> Decoded {
        if bytes.is_empty() {
            return Decoded::Invalid { len: 0 };
        }
        let mut dec = self.encoding().new_decoder_without_bom_handling();
        let mut out = [0u8; 8];
        let (res1, read1, written1, err1) =
            dec.decode_to_utf8(&bytes[..1], &mut out, bytes.len() == 1);
        if written1 > 0 {
            let s = std::str::from_utf8(&out[..written1]).unwrap_or("\u{FFFD}");
            let ch = s.chars().next().unwrap_or('\u{FFFD}');
            if err1 || ch == '\u{FFFD}' {
                return Decoded::Invalid { len: read1.max(1) };
            }
            return Decoded::Char {
                ch,
                len: read1.max(1),
            };
        }
        if err1 || matches!(res1, CoderResult::OutputFull) || bytes.len() == 1 {
            return Decoded::Invalid { len: 1 };
        }

        let (_, read2, written2, err2) = dec.decode_to_utf8(&bytes[1..2], &mut out, true);
        let consumed = (read1 + read2).max(1);
        if err2 || written2 == 0 {
            return Decoded::Invalid {
                len: if bytes[1] < 0x80 || bytes[1] == 0xFF {
                    1
                } else {
                    consumed.min(2)
                },
            };
        }
        let s = std::str::from_utf8(&out[..written2]).unwrap_or("\u{FFFD}");
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (Some(ch), None) if ch != '\u{FFFD}' => Decoded::Char { ch, len: 2 },
            _ => Decoded::Invalid { len: 1 },
        }
    }

    /// 字节串 → UTF-8 `String`。无效序列替换为 `U+FFFD`，永不 panic。
    pub fn decode(self, bytes: &[u8]) -> String {
        self.encoding()
            .decode_without_bom_handling(bytes)
            .0
            .into_owned()
    }

    /// 将 UTF-8 文本编码回当前原版代码页字节（写回原版格式边界用）。
    pub fn encode(self, text: &str) -> Vec<u8> {
        self.encoding().encode(text).0.into_owned()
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
/// 当两者同样无错或样本全为 ASCII 时默认偏向 [`CodePage::Cp936`]。
pub fn detect_bytes(sample: &[u8]) -> CodePage {
    let (_, cp936_err) = GBK.decode_without_bom_handling(sample);
    let (cp932_text, cp932_err) = SHIFT_JIS.decode_without_bom_handling(sample);
    if !cp932_err && cp936_err {
        CodePage::Cp932
    } else if !cp936_err && cp932_err {
        CodePage::Cp936
    } else {
        let has_kana = cp932_text.chars().any(|c| {
            matches!(
                c,
                '\u{3041}'..='\u{3096}' | '\u{30A1}'..='\u{30FA}' | '\u{FF66}'..='\u{FF9F}'
            )
        });
        if has_kana {
            CodePage::Cp932
        } else {
            CodePage::Cp936
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_recognizes_numeric_ids_and_aliases() {
        assert_eq!(CodePage::parse("936"), Some(CodePage::Cp936));
        assert_eq!(CodePage::parse("0x86"), Some(CodePage::Cp936));
        assert_eq!(CodePage::parse("134"), Some(CodePage::Cp936));
        assert_eq!(CodePage::parse("cp936"), Some(CodePage::Cp936));
        assert_eq!(CodePage::parse("932"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("0x80"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("128"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("cp932"), Some(CodePage::Cp932));
        assert_eq!(CodePage::parse("utf-8"), None);
        assert_eq!(CodePage::Cp936.codepage_id(), 936);
        assert_eq!(CodePage::Cp932.codepage_id(), 932);
        assert_eq!(CodePage::Cp936.charset_id(), 0x86);
        assert_eq!(CodePage::Cp932.charset_id(), 0x80);
    }

    #[test]
    fn cp932_halfwidth_kana_and_fullwidth_decode_correctly() {
        assert_eq!(CodePage::Cp932.decode(&[0xB1]), "ｱ");
        assert_eq!(CodePage::Cp932.decode(&[0xA1]), "｡");
        assert_eq!(CodePage::Cp932.byte_width('ｱ'), 1);
        assert_eq!(CodePage::Cp936.byte_width('ｱ'), 2);

        assert_eq!(CodePage::Cp932.decode(&[0x82, 0xA0]), "あ");
        assert_eq!(CodePage::Cp932.decode(&[0x83, 0x41]), "ア");
        assert_eq!(CodePage::Cp932.byte_width('あ'), 2);

        assert_eq!(CodePage::Cp932.decode(&[0x93, 0xFA]), "日");
        assert_eq!(CodePage::Cp936.decode(&[0xC8, 0xD5]), "日");
        assert_eq!(CodePage::Cp932.encode("日"), vec![0x93, 0xFA]);
        assert_eq!(CodePage::Cp936.encode("日"), vec![0xC8, 0xD5]);

        assert_eq!(CodePage::Cp932.decode(&[0x81, 0x78]), "』");
        assert_ne!(
            CodePage::Cp936.decode(&[0x81, 0x78]),
            CodePage::Cp932.decode(&[0x81, 0x78])
        );
    }

    #[test]
    fn cp936_and_cp932_exhaustive_pairs_never_panic() {
        for b0 in 0x80u8..=0xFF {
            for b1 in 0x00u8..=0xFF {
                let s1 = CodePage::Cp936.decode(&[b0, b1]);
                let s2 = CodePage::Cp932.decode(&[b0, b1]);
                assert!(!s1.is_empty());
                assert!(!s2.is_empty());
            }
        }
    }

    #[test]
    fn detect_bytes_identifies_sjis_and_cp936_samples() {
        assert_eq!(detect_bytes(&[0xB3, 0xBF, 0x82, 0xA0]), CodePage::Cp932);
        assert_eq!(
            detect_bytes(&[0xA1, 0xAD, 0xB2, 0xBB, 0xB9, 0xFD]),
            CodePage::Cp936
        );
    }
}
