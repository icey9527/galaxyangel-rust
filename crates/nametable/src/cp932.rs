//! Win32 CP932 文件名哈希。版本、调用地址及码页实测见容器规格 §3.5。

use super::FileId;

/// 对原始路径取哪一部分作文件名哈希。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FilenameScope {
    /// 初代的 `MakeFileID` 使用传入的完整路径。
    FullPath,
    /// 两部续作先调用 `PathFindFileNameA`。
    Basename,
}

/// 计算以 CP932 编码的文件名 ID，最多处理到第一个 NUL。
///
/// 输入应由调用方按日本版 ACP 932 编码。遇到缺少尾字节或尾字节
/// 不符合双字节布局时返回 `None`。
pub fn filehash_cp932(mut path: &[u8], scope: FilenameScope) -> Option<u32> {
    let mut id = FileId::default();
    while let Some((&first, rest)) = path.split_first() {
        if first == 0 {
            break;
        }
        path = rest;
        if codepage::CodePage::Cp932.is_lead_byte(first) {
            let (&trail, rest) = path.split_first()?;
            if !codepage::CodePage::Cp932.is_trail_byte(trail) {
                return None;
            }
            path = rest;
            let pair = cp932_lower(u16::from_be_bytes([first, trail]));
            for byte in pair.to_be_bytes() {
                id.push(i32::from(byte as i8) as u32);
            }
        } else if scope == FilenameScope::Basename
            && matches!(first, b'/' | b'\\' | b':')
            && path
                .first()
                .is_some_and(|&next| !matches!(next, 0 | b'/' | b'\\'))
        {
            id = FileId::default();
        } else {
            id.push(i32::from(first.to_ascii_lowercase() as i8) as u32);
        }
    }
    Some(id.finish())
}

/// `CharLowerBuffA` under ACP 932 maps both letter case and duplicate encodings.
/// The latter are significant because the ID hashes bytes, including alias bytes
/// normalized by the Windows ANSI-to-Unicode-to-ANSI conversion.
fn cp932_lower(unit: u16) -> u16 {
    match unit {
        0x8260..=0x8279 => unit - 0x8260 + 0x8281, // Fullwidth Latin
        0x839F..=0x83B6 => unit - 0x839F + 0x83BF, // Greek
        0x8440..=0x844E => unit - 0x8440 + 0x8470, // Cyrillic, before trail gap
        0x844F..=0x8460 => unit - 0x844F + 0x8480,
        0x8754..=0x875D => unit - 0x8754 + 0xFA40, // Roman numerals
        0x8790 => 0x81E0,
        0x8791 => 0x81DF,
        0x8792 => 0x81E7,
        0x8795 => 0x81E3,
        0x8796 => 0x81DB,
        0x8797 => 0x81DA,
        0x879A => 0x81E6,
        0x879B => 0x81BF,
        0x879C => 0x81BE,
        // The NEC-selected IBM extension aliases use the IBM bytes on re-encoding.
        0xED40..=0xED62 => unit - 0xED40 + 0xFA5C,
        0xED63..=0xED7E => unit - 0xED63 + 0xFA80,
        0xED80..=0xEDE0 => unit - 0xED80 + 0xFA9C,
        0xEDE1..=0xEDFC => unit - 0xEDE1 + 0xFB40,
        0xEE40..=0xEE62 => unit - 0xEE40 + 0xFB5C,
        0xEE63..=0xEE7E => unit - 0xEE63 + 0xFB80,
        0xEE80..=0xEEE0 => unit - 0xEE80 + 0xFB9C,
        0xEEE1..=0xEEEC => unit - 0xEEE1 + 0xFC40,
        0xEEEF..=0xEEF8 => unit - 0xEEEF + 0xFA40,
        0xEEF9 => 0x81CA,
        0xEEFA..=0xEEFC => unit - 0xEEFA + 0xFA55,
        0xFA4A..=0xFA53 => unit - 0xFA4A + 0xFA40, // Roman numerals
        0xFA54 => 0x81CA,
        0xFA58 => 0x878A,
        0xFA59 => 0x8782,
        0xFA5A => 0x8784,
        0xFA5B => 0x81E6,
        _ => unit,
    }
}

#[cfg(test)]
mod tests {
    use super::{filehash_cp932, FilenameScope::*};

    // Calls to the original three DLL exports under Wine with GetACP() == 932.
    #[test]
    fn native_path_vectors() {
        let cases: &[(&[u8], u32, u32)] = &[
            (b"", 0, 0),
            (b"GAE01001.wav", 0x9B61_6CCC, 0x9B61_6CCC),
            (b"Dat\\sub\\GAE01001.wav", 0xD63F_FFAC, 0x9B61_6CCC),
            (b"Dat/sub/GAE01001.wav", 0x7C9C_9495, 0x9B61_6CCC),
            (b"C:GAE01001.wav", 0x38FF_1312, 0x9B61_6CCC),
            (b"foo::bar", 0xED18_0E00, 0x3562_6172),
            (b"foo\\bar//", 0x338C_C080, 0x93D0_430A),
            (b"Dat\\", 0x9563_DC60, 0x9563_DC60),
            (b"Dat\\gadat000.pak+ga_base.tbl", 0xEDD1_AE12, 0x5869_C3FF),
            (b"a\0discard", 0x6100_0061, 0x6100_0061),
        ];
        for &(path, full, basename) in cases {
            assert_eq!(filehash_cp932(path, FullPath), Some(full), "{path:?}");
            assert_eq!(filehash_cp932(path, Basename), Some(basename), "{path:?}");
        }
    }

    #[test]
    fn native_signed_bytes_and_ansi_case_vectors() {
        let cases: &[(&[u8], u32, u32)] = &[
            (b"\x83\x41.TBL", 0x34B7_4654, 0x34B7_4654), // ASCII A is a trail byte
            (b"Dat\\\x83\x5C.TBL", 0xE489_401E, 0x4F5D_9F7D), // Backslash trail byte
            (b"\x82\x60\x82\x61.TBL", 0x77E1_BBE6, 0x77E1_BBE6), // Fullwidth uppercase
            (b"\x83\xB0\x84\x40.TBL", 0xB797_E889, 0xB797_E889), // Greek and Cyrillic
            (b"\xC0\xC1.TBL", 0xF170_C011, 0xF170_C011), // Halfwidth katakana
        ];
        for &(path, full, basename) in cases {
            assert_eq!(filehash_cp932(path, FullPath), Some(full), "{path:?}");
            assert_eq!(filehash_cp932(path, Basename), Some(basename), "{path:?}");
        }
        assert_eq!(
            filehash_cp932(b"\xED\x40.ABC", FullPath),
            filehash_cp932(b"\xFA\x5C.ABC", FullPath)
        );
    }

    #[test]
    fn malformed_double_byte_input_is_rejected() {
        assert_eq!(filehash_cp932(b"a\x83", FullPath), None);
        assert_eq!(filehash_cp932(b"a\x83\x7f", Basename), None);
    }
}
