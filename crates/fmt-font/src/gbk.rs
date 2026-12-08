//! 文本解码边界（薄封装，底层委托给 [`codepage`]）。
//!
//! 根据启动时配置的 [`codepage::CodePage`]（`GBK` 或 `CP932`）把原始字节串转为
//! UTF-8 `String` 与字节偏移映射，供排版与渲染层统一使用。

pub use codepage::Decoded;

/// 前导字节下界（GBK 双字节首字节）。
pub const GBK_LEAD_MIN: u8 = 0x81;
/// 前导字节上界（含）。
pub const GBK_LEAD_MAX: u8 = 0xFE;
/// 尾字节下界。
pub const GBK_TRAIL_MIN: u8 = 0x40;
/// 尾字节上界（含）。
pub const GBK_TRAIL_MAX: u8 = 0xFE;
/// 尾字节里被跳过的那个：`0x7F` 不是合法的 GBK 尾字节。
pub const GBK_TRAIL_SKIP: u8 = 0x7F;

/// 该字节在当前全局代码页下是否是双字节前导字节（DBCS lead byte）。
pub fn is_lead(b: u8) -> bool {
    codepage::get().is_lead_byte(b)
}

/// 从字节流里解出**下一个**字符（不消费整个串）。
pub fn next(bytes: &[u8]) -> Decoded {
    codepage::get().next(bytes)
}

/// 字节串 → `String`。无效序列替换成 `U+FFFD`，**永不 panic**。
pub fn decode(bytes: &[u8]) -> String {
    codepage::get().decode(bytes)
}

/// **本 crate 唯一的编码边界入口**：脚本原始字节 → `(UTF-8 文本, 每个字符的原始字节偏移)`。
pub fn decode_script_text(raw: &[u8]) -> (String, Vec<u32>) {
    codepage::get().decode_with_offsets(raw)
}

/// 把一组**2 字节码**逐个解码成字符（供禁则表这类"字节表 → 字符集"的转换用）。
pub fn decode_pairs_to_chars(pairs: &[[u8; 2]]) -> Vec<char> {
    codepage::get().decode_pairs_to_chars(pairs)
}

/// 该串是否全部是 ASCII。
pub fn is_ascii(bytes: &[u8]) -> bool {
    bytes.iter().all(|b| b.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;

    const REAL_GBK: &[u8] = &[
        0xA1, 0xAD, 0xA1, 0xAD, 0xB2, 0xBB, 0xB9, 0xFD, 0xA3, 0xAC, 0xCB, 0xE4, 0xCB, 0xB5, 0xCC,
        0xEC, 0xCA, 0xB9, 0xB6, 0xD3, 0xCA, 0xDC, 0xC8, 0xCB, 0xD6, 0xF6, 0xC4, 0xBF, 0xCA, 0xC7,
        0xC0, 0xED, 0xCB, 0xF9, 0xB5, 0xB1, 0xC8, 0xBB, 0xB5, 0xC4, 0xA3, 0xAC,
    ];

    #[test]
    fn decodes_real_gbk_sentence() {
        let got = decode(REAL_GBK);
        assert_eq!(got, "……不过，虽说天使队受人嘱目是理所当然的，");
        let cps: Vec<u32> = got.chars().map(u32::from).collect();
        assert_eq!(
            cps,
            vec![
                0x2026, 0x2026, 0x4E0D, 0x8FC7, 0xFF0C, 0x867D, 0x8BF4, 0x5929, 0x4F7F, 0x961F,
                0x53D7, 0x4EBA, 0x5631, 0x76EE, 0x662F, 0x7406, 0x6240, 0x5F53, 0x7136, 0x7684,
                0xFF0C,
            ]
        );
    }

    #[test]
    fn ascii_passes_through_unchanged() {
        assert_eq!(decode(b"HELLO, World! 123"), "HELLO, World! 123");
        assert!(is_ascii(b"ABC"));
        assert!(!is_ascii(REAL_GBK));
    }

    #[test]
    fn classic_hanzis_decode_correctly() {
        assert_eq!(decode(&[0xBA, 0xDA, 0xCC, 0xE5]), "黑体");
        assert_eq!(decode(&[0xD6, 0xD0, 0xCE, 0xC4]), "中文");
        assert_eq!(decode(&[0xA3, 0xAC]), "，");
        assert_eq!(decode(&[0xA1, 0xA3]), "。");
        assert_eq!(decode(&[0xA1, 0xAD]), "…");
    }

    #[test]
    fn ascii_is_one_byte_and_dbcs_is_two() {
        assert_eq!(next(b"A"), Decoded::Char { ch: 'A', len: 1 });
        assert_eq!(next(&[0xD6, 0xD0]), Decoded::Char { ch: '中', len: 2 });
    }

    #[test]
    fn truncated_lead_byte_is_invalid_not_panic() {
        assert_eq!(next(&[0xD6]), Decoded::Invalid { len: 1 });
        assert_eq!(decode(&[0xD6]), "\u{FFFD}");
        assert_eq!(
            next(&[0xD6, b'A']),
            Decoded::Char {
                ch: '\u{8AE5}',
                len: 2
            }
        );
    }

    #[test]
    fn lead_byte_followed_by_invalid_trail_consumes_one() {
        assert_eq!(next(&[0xD6, 0xFF]), Decoded::Invalid { len: 1 });
        assert_eq!(decode(&[0xD6, 0xFF, b'A']), "\u{FFFD}\u{FFFD}A");
        assert_eq!(decode(&[0xD6, 0xD0, b'A']), "中A");
    }

    #[test]
    fn unknown_pair_is_replacement_char() {
        assert_eq!(next(&[0xFD, 0xFE]), Decoded::Invalid { len: 2 });
        assert_eq!(decode(&[0xFD, 0xFE]), "\u{FFFD}");
    }

    #[test]
    fn invalid_trail_byte_backs_off_one_byte() {
        assert_eq!(next(&[0xB2, 0x7F]), Decoded::Invalid { len: 1 });
    }

    #[test]
    fn every_valid_slot_decodes_without_panic() {
        let mut ok = 0usize;
        for lead in GBK_LEAD_MIN..=GBK_LEAD_MAX {
            for trail in GBK_TRAIL_MIN..=GBK_TRAIL_MAX {
                if trail == GBK_TRAIL_SKIP {
                    continue;
                }
                if codepage::CodePage::Gbk.decode_pair(lead, trail).is_some() {
                    ok += 1;
                }
            }
        }
        assert_eq!(ok, 21791, "有效码位数与生成表时不符");
    }
}
