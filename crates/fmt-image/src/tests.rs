//! 合成数据的单元测试：逐格式核对像素，再加上畸形输入的「不 panic」验证。
//!
//! 真实资源验证在 `tests/real_data.rs`（需要 `D:\ga\Dat`）。

use crate::{DecodeOptions, Header, ImageError, ImageKind, PixelFormat, Surface, Tbm16Layout};

// ----------------------------------------------------------------------
// 合成 Data 构造器
// ----------------------------------------------------------------------

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_i32(buf: &mut [u8], off: usize, v: i32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

/// 一块合成数据：矩形 + 还没按 `pitch` 补齐的像素。
struct Block {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    /// 长度必须是 `((w*bpp+3)&!3) * h`
    pixels: Vec<u8>,
}

fn block(x: i32, y: i32, w: i32, h: i32, pixels: Vec<u8>) -> Block {
    Block { x, y, w, h, pixels }
}

/// 按规格拼一张合法贴图载荷。
fn build(
    magic: &[u8; 4],
    width: u32,
    height: u32,
    color_bits: Option<u32>,
    blocks: &[Block],
) -> Vec<u8> {
    let table_off = if magic == b"TBM " { 0x28 } else { 0x20 };
    let mut out = vec![0u8; table_off];
    out[..4].copy_from_slice(magic);
    put_u32(&mut out, 0x04, 0x0100_0C00); // status
    put_u32(&mut out, 0x08, 0x0000_1110); // priority
    put_i32(&mut out, 0x0C, 18); // posX
    put_i32(&mut out, 0x10, 343); // posY
    put_u32(&mut out, 0x14, width);
    put_u32(&mut out, 0x18, height);
    put_u32(&mut out, 0x1C, blocks.len() as u32);
    if magic == b"TBM " {
        put_u32(&mut out, 0x20, color_bits.unwrap_or(24));
        put_u32(&mut out, 0x24, 0);
    }

    let first_block = table_off + 4 * blocks.len();
    let mut body = Vec::new();
    let mut offsets = Vec::with_capacity(blocks.len());
    for b in blocks {
        offsets.push((first_block + body.len()) as u32);
        body.extend_from_slice(&b.x.to_le_bytes());
        body.extend_from_slice(&b.y.to_le_bytes());
        body.extend_from_slice(&b.w.to_le_bytes());
        body.extend_from_slice(&b.h.to_le_bytes());
        body.extend_from_slice(&b.pixels);
    }
    for o in offsets {
        out.extend_from_slice(&o.to_le_bytes());
    }
    out.extend_from_slice(&body);
    out
}

/// 把一行 `u16` 像素按小端打包成 16bpp 源字节。
fn row_u16(pixels: &[u16]) -> Vec<u8> {
    let mut v = Vec::with_capacity(pixels.len() * 2);
    for &p in pixels {
        v.extend_from_slice(&p.to_le_bytes());
    }
    v
}

/// 自动按 `pitch = (w*bpp+3)&!3` 补齐一行（补 0）并拼成整块像素。
fn padded_rows(rows: &[Vec<u8>], w: usize, bpp: usize) -> Vec<u8> {
    let pitch = (w * bpp + 3) & !3;
    let mut out = Vec::with_capacity(pitch * rows.len());
    for r in rows {
        assert!(r.len() <= pitch, "测试数据超出一行容量");
        out.extend_from_slice(r);
        out.resize(out.len() + (pitch - r.len()), 0);
    }
    out
}

/// 单块整图的便捷构造：`w×h`，行数据由 `rows` 逐行给出。
fn single(magic: &[u8; 4], w: u32, h: u32, color_bits: Option<u32>, rows: &[Vec<u8>]) -> Vec<u8> {
    let bpp = match magic {
        b"T32 " => 4,
        b"4444" | b"1555" => 2,
        b"TBM " => match color_bits {
            Some(16) => 2,
            Some(24) => 3,
            Some(32) => 4,
            other => panic!("测试里给 TBM 的 colorBits 非法: {other:?}"),
        },
        other => panic!("测试里 unknown magic {other:?}"),
    };
    let pixels = padded_rows(rows, w as usize, bpp);
    build(
        magic,
        w,
        h,
        color_bits,
        &[block(0, 0, w as i32, h as i32, pixels)],
    )
}

// ----------------------------------------------------------------------
// magic 判别
// ----------------------------------------------------------------------

#[test]
fn sniff_detects_all_four_kinds() {
    assert_eq!(Surface::sniff(b"T32 \0\0\0\0"), Some(ImageKind::T32));
    assert_eq!(Surface::sniff(b"4444\0\0\0\0"), Some(ImageKind::T32_4444));
    assert_eq!(Surface::sniff(b"1555\0\0\0\0"), Some(ImageKind::T32_1555));
    assert_eq!(Surface::sniff(b"TBM \0\0\0\0"), Some(ImageKind::Tbm));
    // 自由函数与关联函数是同一份逻辑
    assert_eq!(crate::sniff(b"TBM "), Surface::sniff(b"TBM "));
}

#[test]
fn sniff_rejects_short_and_unknown() {
    assert_eq!(Surface::sniff(&[]), None);
    assert_eq!(Surface::sniff(b"T3"), None);
    assert_eq!(Surface::sniff(b"T32"), None); // 差一个空格，不能算 T32
    assert_eq!(Surface::sniff(b"RAT \0\0"), None);
    assert_eq!(Surface::sniff(b"TBMD\0\0"), None); // Xbox 变体不是本作格式
    assert_eq!(Surface::sniff(b"BM80\0\0"), None);
}

#[test]
fn kind_metadata_is_consistent() {
    for kind in [
        ImageKind::T32,
        ImageKind::T32_4444,
        ImageKind::T32_1555,
        ImageKind::Tbm,
    ] {
        assert_eq!(ImageKind::from_magic(kind.magic()), Some(kind));
        assert_eq!(kind.table_offset(), if kind.is_tbm() { 0x28 } else { 0x20 });
        assert!(!kind.label().is_empty());
    }
    assert_eq!(ImageKind::T32.fixed_bytes_per_pixel(), Some(4));
    assert_eq!(ImageKind::T32_4444.fixed_bytes_per_pixel(), Some(2));
    assert_eq!(ImageKind::T32_1555.fixed_bytes_per_pixel(), Some(2));
    assert_eq!(ImageKind::Tbm.fixed_bytes_per_pixel(), None);
}

// ----------------------------------------------------------------------
// 逐格式的像素核对
// ----------------------------------------------------------------------

#[test]
fn pixel_format_table_is_consistent() {
    let opts = DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5);
    let cases = [
        ((ImageKind::T32, None), PixelFormat::Bgra8888),
        ((ImageKind::T32_4444, None), PixelFormat::Argb4444),
        ((ImageKind::T32_1555, None), PixelFormat::Argb1555),
        ((ImageKind::Tbm, Some(24)), PixelFormat::Bgr888),
        (
            (ImageKind::Tbm, Some(16)),
            PixelFormat::Tbm16Rgb555(Tbm16Layout::A1R5G5B5),
        ),
        ((ImageKind::Tbm, Some(32)), PixelFormat::Bgra8888),
    ];
    for ((kind, bits), expect) in cases {
        let got = PixelFormat::from_parts(kind, bits, opts).expect("合法组合");
        assert_eq!(got, expect, "{kind:?} {bits:?}");
        // 字节数必须与 Header 的推断一致
        let data = single(
            kind.magic(),
            1,
            1,
            bits,
            &[vec![0u8; got.bytes_per_pixel()]],
        );
        assert_eq!(
            Header::parse(&data).unwrap().bytes_per_pixel,
            got.bytes_per_pixel()
        );
    }
    assert!(matches!(
        PixelFormat::from_parts(ImageKind::Tbm, Some(20), opts),
        Err(ImageError::BadColorBits(20))
    ));
    assert!(matches!(
        PixelFormat::from_parts(ImageKind::Tbm, None, opts),
        Err(ImageError::BadColorBits(_))
    ));
}

#[test]
fn t32_is_bgra() {
    // 两个像素：B,G,R,A = 1,2,3,4 与 5,6,7,8
    let data = single(b"T32 ", 2, 1, None, &[vec![1, 2, 3, 4, 5, 6, 7, 8]]);
    let img = Surface::decode(&data).expect("合法 T32");
    assert_eq!((img.width, img.height), (2, 1));
    assert_eq!(img.pixel(0, 0), Some([3, 2, 1, 4]));
    assert_eq!(img.pixel(1, 0), Some([7, 6, 5, 8]));
    assert_eq!(img.pixels.len(), 8);
}

#[test]
fn argb4444_expands_by_17() {
    // v = 0xF123 → A=F R=1 G=2 B=3
    let row = row_u16(&[0xF123]);
    let data = single(b"4444", 1, 1, None, &[row]);
    let img = Surface::decode(&data).expect("合法 4444");
    assert_eq!(img.pixel(0, 0), Some([17, 34, 51, 255]));
}

#[test]
fn argb1555_has_one_bit_alpha() {
    // bit15=1, R=21, G=10, B=7
    let v: u16 = 0x8000 | (21 << 10) | (10 << 5) | 7;
    let data = single(b"1555", 1, 1, None, &[row_u16(&[v])]);
    let img = Surface::decode(&data).expect("合法 1555");
    assert_eq!(img.pixel(0, 0), Some([173, 82, 57, 255]));
    assert!(img.is_opaque());

    // bit15=0 → alpha 0，且只有两个 alpha 取值这一性质来自 1 位 alpha
    let data = single(
        b"1555",
        1,
        1,
        None,
        &[row_u16(&[(21 << 10) | (10 << 5) | 7])],
    );
    let img = Surface::decode(&data).expect("合法 1555");
    assert_eq!(img.pixel(0, 0), Some([173, 82, 57, 0]));
}

#[test]
fn tbm24_is_bgr_with_opaque_alpha() {
    let data = single(b"TBM ", 1, 1, Some(24), &[vec![0x10, 0x20, 0x30]]);
    let img = Surface::decode(&data).expect("合法 TBM 24bpp");
    assert_eq!(img.pixel(0, 0), Some([0x30, 0x20, 0x10, 255]));
    assert!(img.is_opaque());
}

#[test]
fn tbm16_header_color_bits_16_is_parsed_and_selects_tbm16() {
    // TBM 的 `colorBits` 在 0x20（不是 T32 的块偏移表），16 → 2 B/px、块表从 0x28 起。
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0x7FFF])]);
    let h = Header::parse(&data).expect("TBM16 头");
    assert_eq!(h.kind, ImageKind::Tbm);
    assert_eq!(h.color_bits, Some(16));
    assert_eq!(h.bytes_per_pixel, 2);
    assert_eq!(h.reserved, 0);
    assert_eq!(h.table_offset, 0x28);
    assert_eq!(
        h.pixel_format(DecodeOptions::default()).bytes_per_pixel(),
        2
    );
    assert!(matches!(
        h.pixel_format(DecodeOptions::default()),
        PixelFormat::Tbm16Rgb555(_)
    ));
    // 24bpp 的同一字段走 BGR888；两个位深由 0x20 区分。
    let data24 = single(b"TBM ", 1, 1, Some(24), &[vec![1, 2, 3]]);
    let h24 = Header::parse(&data24).unwrap();
    assert_eq!((h24.color_bits, h24.bytes_per_pixel), (Some(24), 3));
    assert_eq!(
        h24.pixel_format(DecodeOptions::default()),
        PixelFormat::Bgr888
    );
}

#[test]
fn tbm16_a1r5g5b5_bit_layout() {
    // A=1, R=0b10101, G=0b01010, B=0b00111  → 0xAA8E
    let v: u16 = 0x8000 | (21 << 11) | (10 << 6) | (7 << 1);
    assert_eq!(v, 0xAA8E);
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let img = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5))
        .expect("合法 TBM 16bpp");
    assert_eq!(img.pixel(0, 0), Some([173, 82, 57, 255]));
}

#[test]
fn tbm16_x1r5g5b5_bit_layout() {
    // 同一个字 0xAA8E 按 X1 读：R=10, G=20, B=14，alpha 恒 255
    let v: u16 = 0xAA8E;
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let img = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::X1R5G5B5))
        .expect("合法 TBM 16bpp");
    assert_eq!(img.pixel(0, 0), Some([82, 165, 115, 255]));

    // bit15=0 时 X1 依旧不透明，A1 会变全透 —— 这是两种解释最直观的差别
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0x2A8E])]);
    let x1 = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::X1R5G5B5)).unwrap();
    let a1 = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5)).unwrap();
    assert_eq!(x1.pixel(0, 0).unwrap()[3], 255);
    assert_eq!(a1.pixel(0, 0).unwrap()[3], 0);
}

#[test]
fn tbm16_rgb555_bit_layout() {
    // 按位统计拟合的对照布局（docs/155 证明原版实际是 Rgb565）：
    // R=15..11、G=10..6、B=4..0，bit5 空出，无 alpha
    let v: u16 = (21 << 11) | (10 << 6) | 7;
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let img = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::Rgb555))
        .expect("合法 TBM 16bpp");
    assert_eq!(img.pixel(0, 0), Some([173, 82, 57, 255]));
    assert!(img.is_opaque());

    // bit5 被忽略：把它置 1 不影响任何通道
    let v5: u16 = v | 0x20;
    let data5 = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v5])]);
    let img5 = Surface::decode_with(&data5, DecodeOptions::with_tbm16(Tbm16Layout::Rgb555))
        .expect("合法 TBM 16bpp");
    assert_eq!(img5.pixel(0, 0), img.pixel(0, 0));
}

#[test]
fn tbm16_rgb565_bit_layout_matches_original_d3dfmt_r5g6b5() {
    // 原版 D3DFMT_R5G6B5：R=15..11、G=10..5（6 位）、B=4..0，无 alpha。
    // v = R 21 / G6 42 / B 7；G6=42 的最高 5 位恰是 21，但 6 位扩展后比 5 位少 3。
    let v: u16 = (21 << 11) | (42 << 5) | 7;
    assert_eq!(v, 0xAD47);
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let img = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::Rgb565))
        .expect("合法 TBM 16bpp");
    assert_eq!(img.pixel(0, 0), Some([173, 170, 57, 255]));
    assert!(img.is_opaque());

    // bit5 是 G 的最低位：置 1 后 G6 从 42 → 43，扩展从 170 → 174（Rgb555 会丢掉它）
    let v5: u16 = v | 0x20;
    let data5 = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v5])]);
    let img5 = Surface::decode_with(&data5, DecodeOptions::with_tbm16(Tbm16Layout::Rgb565))
        .expect("合法 TBM 16bpp");
    assert_eq!(img5.pixel(0, 0), Some([173, 174, 57, 255]));
    let as_rgb555 = Surface::decode_with(&data5, DecodeOptions::with_tbm16(Tbm16Layout::Rgb555))
        .expect("合法 TBM 16bpp");
    assert_eq!(as_rgb555.pixel(0, 0), Some([173, 173, 57, 255]));

    // 全 1 → 三个通道都到 255（6 位扩展也到顶）；bit15=0 的暗色仍不透明。
    let white = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0xFFFF])]);
    let white =
        Surface::decode_with(&white, DecodeOptions::with_tbm16(Tbm16Layout::Rgb565)).unwrap();
    assert_eq!(white.pixel(0, 0), Some([255, 255, 255, 255]));
    let dark = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0x2A8E])]);
    let dark = Surface::decode_with(&dark, DecodeOptions::with_tbm16(Tbm16Layout::Rgb565)).unwrap();
    // 0x2A8E：R5=5 → 41、G6=20 → 81、B5=14 → 115，alpha 恒 255。
    assert_eq!(dark.pixel(0, 0), Some([41, 81, 115, 255]));
    assert_eq!(
        dark.pixel(0, 0).unwrap()[3],
        255,
        "bit15=0 只是 R 的最高位为 0，不是 alpha=0"
    );
}

#[test]
fn default_tbm16_layout_follows_feature() {
    let expected = if cfg!(feature = "tbm16-x1r5g5b5") {
        Tbm16Layout::X1R5G5B5
    } else if cfg!(feature = "tbm16-rgb555") {
        Tbm16Layout::Rgb555
    } else if cfg!(feature = "tbm16-a1r5g5b5") {
        Tbm16Layout::A1R5G5B5
    } else {
        // tbm16-rgb565 或一个 feature 都没开
        Tbm16Layout::Rgb565
    };
    assert_eq!(Tbm16Layout::DEFAULT, expected);
    assert_eq!(DecodeOptions::default().tbm16, expected);

    // `decode` 必须与 `decode_with(default)` 完全一致
    let v: u16 = 0x8000 | (21 << 11) | (10 << 6) | 7;
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let a = Surface::decode(&data).unwrap();
    let b = Surface::decode_with(&data, DecodeOptions::default()).unwrap();
    assert_eq!(a, b);
}

#[test]
#[cfg(feature = "tbm16-rgb565")]
fn default_tbm16_layout_is_rgb565_not_a1() {
    // 默认 feature = tbm16-rgb565：bit15=0 的像素不能再被当成透明。
    assert_eq!(Tbm16Layout::DEFAULT, Tbm16Layout::Rgb565);
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0x2A8E])]);
    let default = Surface::decode(&data).unwrap();
    assert_eq!(default.pixel(0, 0).unwrap()[3], 255);
    let a1 = Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5)).unwrap();
    assert_eq!(a1.pixel(0, 0).unwrap()[3], 0);
    assert_ne!(default, a1);
}

#[test]
fn four_tbm16_layouts_disagree_on_purpose() {
    // 同一个字在四种解释下必须给出四组不同颜色，证明开关真的生效
    let v: u16 = 0xE759; // 实测里最常见的一类背景像素
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[v])]);
    let pick = |layout| {
        Surface::decode_with(&data, DecodeOptions::with_tbm16(layout))
            .unwrap()
            .pixel(0, 0)
            .unwrap()
    };
    let a1 = pick(Tbm16Layout::A1R5G5B5);
    let x1 = pick(Tbm16Layout::X1R5G5B5);
    let rgb = pick(Tbm16Layout::Rgb555);
    let rgb565 = pick(Tbm16Layout::Rgb565);
    assert_ne!(a1, x1);
    assert_ne!(a1, rgb);
    assert_ne!(x1, rgb);
    assert_ne!(a1, rgb565);
    assert_ne!(x1, rgb565);
    assert_ne!(rgb, rgb565);
    // Rgb555 与 A1 的 R/G 相同、B 不同（A1 的 B 是右移一位的版本）
    assert_eq!((a1[0], a1[1]), (rgb[0], rgb[1]));
    assert_ne!(a1[2], rgb[2]);
    // Rgb565 与 Rgb555：R/B/A 相同，只有 G 的位扩展不同（这里 235 vs 239）
    assert_eq!((rgb565[0], rgb565[2], rgb565[3]), (rgb[0], rgb[2], rgb[3]));
    assert_eq!((rgb[1], rgb565[1]), (239, 235));
}

#[test]
fn five_bit_expansion_reaches_full_range() {
    // 0x1F 必须扩到 255（`c << 3` 只会得到 248）
    let data = single(b"1555", 1, 1, None, &[row_u16(&[0x7FFF])]);
    let img = Surface::decode(&data).unwrap();
    assert_eq!(img.pixel(0, 0), Some([255, 255, 255, 0]));
    let data = single(b"TBM ", 1, 1, Some(16), &[row_u16(&[0xFFFE])]);
    let img =
        Surface::decode_with(&data, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5)).unwrap();
    assert_eq!(img.pixel(0, 0), Some([255, 255, 255, 255]));
}

#[test]
fn pitch_is_four_byte_aligned_for_odd_widths() {
    // 4444 宽 3 → 6 字节 → pitch 8，每行有 2 字节填充
    let row = vec![0x11, 0x11, 0x22, 0x22, 0x33, 0x33];
    let data = single(
        b"4444",
        3,
        2,
        None,
        &[row.clone(), vec![0x44, 0x44, 0x55, 0x55, 0x66, 0x66]],
    );
    let header = Header::parse(&data).unwrap();
    let tiles: Vec<_> = header.tiles(&data).map(|t| t.unwrap()).collect();
    assert_eq!(tiles.len(), 1);
    assert_eq!(tiles[0].pitch, 8, "3 像素 × 2 字节应补齐到 8");
    assert_eq!(tiles[0].pixels.len(), 16, "pitch × h");

    let img = Surface::decode(&data).unwrap();
    assert_eq!(img.pixel(0, 0), Some([0x11, 0x11, 0x11, 0x11]));
    assert_eq!(img.pixel(2, 0), Some([0x33, 0x33, 0x33, 0x33]));
    assert_eq!(img.pixel(0, 1), Some([0x44, 0x44, 0x44, 0x44]));
    // T32 宽 3 → 12 字节，已经 4 对齐，pitch 不补
    let data = single(b"T32 ", 3, 1, None, &[vec![0u8; 12]]);
    let header = Header::parse(&data).unwrap();
    let t = header.tiles(&data).next().unwrap().unwrap();
    assert_eq!(t.pitch, 12);
}

#[test]
fn header_fields_match_bytes() {
    let data = single(
        b"T32 ",
        2,
        3,
        None,
        &[vec![0u8; 8], vec![0u8; 8], vec![0u8; 8]],
    );
    let h = Header::parse(&data).unwrap();
    assert_eq!(h.kind, ImageKind::T32);
    assert_eq!((h.width, h.height), (2, 3));
    assert_eq!(h.parts, 1);
    assert_eq!(h.table_offset, 0x20);
    assert_eq!(h.bytes_per_pixel, 4);
    assert_eq!(h.color_bits, None);
    assert_eq!(h.status, 0x0100_0C00);
    assert_eq!(h.priority, 0x0000_1110);
    assert_eq!((h.pos_x, h.pos_y), (18, 343));
    assert_eq!(h.pixel_count(), 6);

    let data = single(b"TBM ", 2, 2, Some(24), &[vec![0u8; 8], vec![0u8; 8]]);
    let h = Header::parse(&data).unwrap();
    assert_eq!(h.kind, ImageKind::Tbm);
    assert_eq!(h.table_offset, 0x28);
    assert_eq!(h.color_bits, Some(24));
    assert_eq!(h.bytes_per_pixel, 3);
    assert_eq!(h.reserved, 0);
}

// ----------------------------------------------------------------------
// 多块 / 裁剪
// ----------------------------------------------------------------------

#[test]
fn blocks_are_placed_and_clipped_to_canvas() {
    // 画布 4×2，两块：第一块 2×2 放在 (0,0)，第二块 3×2 放在 (2,0) 且右边界超出画布 → 裁到 2 列
    let mut left = Vec::new();
    for _ in 0..2 {
        left.extend_from_slice(&[10, 11, 12, 13, 20, 21, 22, 23]); // 两个像素
    }
    let mut right = Vec::new();
    for _ in 0..2 {
        right.extend_from_slice(&[30, 31, 32, 33, 40, 41, 42, 43, 50, 51, 52, 53]);
    }
    let data = build(
        b"T32 ",
        4,
        2,
        None,
        &[block(0, 0, 2, 2, left), block(2, 0, 3, 2, right)],
    );
    let img = Surface::decode(&data).unwrap();
    assert_eq!(img.pixel(0, 0), Some([12, 11, 10, 13]));
    assert_eq!(img.pixel(1, 0), Some([22, 21, 20, 23]));
    assert_eq!(img.pixel(2, 0), Some([32, 31, 30, 33]));
    assert_eq!(img.pixel(3, 0), Some([42, 41, 40, 43]));
    // 第三列被裁掉，画布外的像素没有写进来
    assert_eq!(img.pixels.len(), 4 * 2 * 4);
}

#[test]
fn block_fully_outside_canvas_is_skipped() {
    let data = build(
        b"T32 ",
        2,
        2,
        None,
        &[
            block(0, 0, 2, 2, vec![9u8; 16]),
            block(5, 5, 1, 1, vec![7u8; 4]),
        ],
    );
    let img = Surface::decode(&data).unwrap();
    assert_eq!(img.pixel(0, 0), Some([9, 9, 9, 9]));
    assert_eq!(img.pixel(1, 1), Some([9, 9, 9, 9]));
}

#[test]
fn tile_end_matches_payload_length() {
    let data = simple_three_block_image();
    let header = Header::parse(&data).unwrap();
    let last_end = header
        .tiles(&data)
        .map(|t| t.unwrap().end())
        .max()
        .expect("至少一块");
    assert_eq!(last_end as usize, data.len(), "末块终点应等于载荷长度");
}

/// 3 块、每块不等大的合成图（用来验证逐块解析）。
fn simple_three_block_image() -> Vec<u8> {
    let b1 = vec![1u8; 4 * 2]; // 1×2, T32
    let b2 = vec![2u8; 8]; // 2×1
    let b3 = vec![3u8; 4 * 3]; // 1×3
    build(
        b"T32 ",
        3,
        3,
        None,
        &[
            block(0, 0, 1, 2, b1),
            block(1, 0, 2, 1, b2),
            block(2, 0, 1, 3, b3),
        ],
    )
}

// ----------------------------------------------------------------------
// 畸形输入：必须 Err，不能 panic
// ----------------------------------------------------------------------

#[test]
fn empty_and_short_inputs_error() {
    assert!(matches!(
        Surface::decode(&[]),
        Err(ImageError::TooShort { need: 4, got: 0 })
    ));
    assert!(matches!(
        Surface::decode(b"T3"),
        Err(ImageError::TooShort { .. })
    ));
    // 有 magic 但头不完整
    assert!(matches!(
        Surface::decode(b"T32 \0\0\0\0"),
        Err(ImageError::TooShort { need: 0x20, .. })
    ));
    assert!(matches!(
        Surface::decode(b"TBM \0\0\0\0"),
        Err(ImageError::TooShort { need: 0x28, .. })
    ));
}

#[test]
fn unknown_and_xbox_magics_error() {
    assert!(matches!(
        Surface::decode(b"RAT \0\0\0\0\0\0\0\0"),
        Err(ImageError::UnknownMagic(m)) if &m == b"RAT "
    ));
    for magic in crate::header::NON_PC_MAGICS {
        let mut data = magic.to_vec();
        data.resize(64, 0);
        match Surface::decode(&data) {
            Err(ImageError::XboxVariant(m)) => assert_eq!(m, magic),
            other => panic!("{magic:?} 应当报 XboxVariant，实际 {other:?}"),
        }
    }
}

#[test]
fn zero_parts_errors() {
    let mut data = single(b"T32 ", 1, 1, None, &[vec![0u8; 4]]);
    put_u32(&mut data, 0x1C, 0);
    assert!(matches!(Surface::decode(&data), Err(ImageError::NoParts)));
}

#[test]
fn bad_dimensions_error() {
    let base = single(b"T32 ", 1, 1, None, &[vec![0u8; 4]]);
    for (w, h) in [
        (0u32, 1u32),
        (1, 0),
        (0, 0),
        (u32::MAX, 1),
        (1, u32::MAX),
        (9000, 1),
    ] {
        let mut data = base.clone();
        put_u32(&mut data, 0x14, w);
        put_u32(&mut data, 0x18, h);
        match Surface::decode(&data) {
            Err(ImageError::BadDimensions { .. }) => {}
            other => panic!("{w}×{h} 应当报 BadDimensions，实际 {other:?}"),
        }
    }
    // 单边合法但总量超上限
    let mut data = base;
    put_u32(&mut data, 0x14, 8192);
    put_u32(&mut data, 0x18, 8192);
    assert!(matches!(
        Surface::decode(&data),
        Err(ImageError::TooLarge { .. })
    ));
}

#[test]
fn bad_tbm_color_bits_error() {
    let base = single(b"TBM ", 1, 1, Some(24), &[vec![0u8; 3]]);
    for bits in [0u32, 8, 15, 20, 25, 48] {
        let mut data = base.clone();
        put_u32(&mut data, 0x20, bits);
        match Surface::decode(&data) {
            Err(ImageError::BadColorBits(b)) => assert_eq!(b, bits),
            other => panic!("colorBits={bits} 应当报错，实际 {other:?}"),
        }
    }
    // 32bpp 是保留的兼容分支，本作未出现，但不应 panic
    let mut data = base;
    put_u32(&mut data, 0x20, 32);
    let h = Header::parse(&data).unwrap();
    assert_eq!(h.bytes_per_pixel, 4);
}

#[test]
fn block_table_out_of_range_errors() {
    let mut data = single(b"T32 ", 1, 1, None, &[vec![0u8; 4]]);
    put_u32(&mut data, 0x1C, 1000); // 表本身放不下
    assert!(matches!(
        Surface::decode(&data),
        Err(ImageError::BlockTableOutOfRange { .. })
    ));
}

#[test]
fn block_offset_out_of_range_errors() {
    let mut data = single(b"T32 ", 1, 1, None, &[vec![0u8; 4]]);
    put_u32(&mut data, 0x20, 0xFFFF_FFF0); // 块偏移指向数据尾部之外
    assert!(matches!(
        Surface::decode(&data),
        Err(ImageError::BlockHeaderOutOfRange { .. })
    ));
}

#[test]
fn block_pixels_out_of_range_errors() {
    let mut data = single(
        b"T32 ",
        4,
        4,
        None,
        &[vec![0u8; 16], vec![0u8; 16], vec![0u8; 16], vec![0u8; 16]],
    );
    // 把块宽改成 100 而数据只有 4×4 → 像素区越界
    put_i32(&mut data, 0x24 + 8, 100);
    match Surface::decode(&data) {
        Err(ImageError::BlockPixelsOutOfRange { index, .. }) => assert_eq!(index, 0),
        other => panic!("应当报 BlockPixelsOutOfRange，实际 {other:?}"),
    }
}

#[test]
fn bad_block_rects_error() {
    let cases: [(i32, i32, i32, i32); 6] = [
        (-1, 0, 1, 1),
        (0, -1, 1, 1),
        (0, 0, 0, 1),
        (0, 0, 1, 0),
        (0, 0, -2, 1),
        (0, 0, 1, -2),
    ];
    for (x, y, w, h) in cases {
        let data = build(b"T32 ", 4, 4, None, &[block(x, y, w, h, vec![0u8; 64])]);
        match Surface::decode(&data) {
            Err(ImageError::BadBlockRect { .. }) => {}
            other => panic!("({x},{y},{w},{h}) 应当报 BadBlockRect，实际 {other:?}"),
        }
    }
}

#[test]
fn truncated_every_prefix_is_err_and_never_panics() {
    for magic in [*b"T32 ", *b"4444", *b"1555", *b"TBM "] {
        let data = single(&magic, 3, 2, Some(16), &[vec![0u8; 8], vec![0u8; 8]]);
        for len in 0..data.len() {
            let got = Surface::decode(&data[..len]);
            assert!(got.is_err(), "{magic:?} 截断到 {len} 字节竟然解码成功");
            // sniff 也要安全
            let _ = Surface::sniff(&data[..len]);
        }
        // 完整数据必须成功
        assert!(Surface::decode(&data).is_ok(), "{magic:?} 完整数据解码失败");
    }
}

#[test]
fn mutated_bytes_never_panic() {
    // 确定性 LCG：不引入随机 crate，也不用时间种子（结果可复现）
    let mut state = 0x1234_5678u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        state
    };

    let seeds = [
        single(b"T32 ", 3, 2, None, &[vec![0u8; 12], vec![0u8; 12]]),
        single(b"4444", 3, 2, None, &[vec![0u8; 8], vec![0u8; 8]]),
        single(b"1555", 3, 2, None, &[vec![0u8; 8], vec![0u8; 8]]),
        single(b"TBM ", 3, 2, Some(16), &[vec![0u8; 8], vec![0u8; 8]]),
        single(b"TBM ", 3, 2, Some(24), &[vec![0u8; 12], vec![0u8; 12]]),
    ];

    for seed in &seeds {
        for _ in 0..400 {
            let mut data = seed.clone();
            let flips = 1 + (next() as usize % 4);
            for _ in 0..flips {
                let at = next() as usize % data.len();
                data[at] = next() as u8;
            }
            let _ = Surface::sniff(&data);
            if let Ok(img) = Surface::decode(&data) {
                // 如果居然解码成功，输出必须是自洽的
                assert_eq!(
                    img.pixels.len(),
                    img.width as usize * img.height as usize * 4
                );
                assert!(img.width <= crate::MAX_SIDE && img.height <= crate::MAX_SIDE);
            }
        }
    }
}

#[test]
fn random_sized_garbage_never_panics() {
    let mut state = 0xDEAD_BEEFu32;
    let mut next = move || {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        state
    };
    for _ in 0..2000 {
        let len = (next() as usize) % 512;
        let mut data = Vec::with_capacity(len);
        for _ in 0..len {
            data.push(next() as u8);
        }
        if next() % 3 == 0 && data.len() >= 4 {
            data[..4].copy_from_slice(b"TBM ");
        }
        let _ = Surface::sniff(&data);
        if let Ok(img) = Surface::decode(&data) {
            assert_eq!(
                img.pixels.len(),
                img.width as usize * img.height as usize * 4
            );
        }
    }
}

// ----------------------------------------------------------------------
// Surface 的辅助接口
// ----------------------------------------------------------------------

#[test]
fn surface_accessors_are_bounds_checked() {
    let data = single(b"T32 ", 2, 2, None, &[vec![7u8; 8], vec![7u8; 8]]);
    let img = Surface::decode(&data).unwrap();
    assert_eq!(img.stride(), 8);
    assert_eq!(img.row(0).unwrap().len(), 8);
    assert_eq!(img.row(1).unwrap().len(), 8);
    assert!(img.row(2).is_none());
    assert_eq!(img.pixel(0, 0), Some([7, 7, 7, 7]));
    assert!(img.pixel(2, 0).is_none());
    assert!(img.pixel(0, 2).is_none());
    assert_eq!(img.pixels.len(), 16);
    // Debug 实现不打印整块像素，日志才安全
    assert!(format!("{img:?}").len() < 120);
}
