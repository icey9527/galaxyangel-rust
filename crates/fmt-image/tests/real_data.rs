//! 真实资源验证：从 `D:\ga\Dat` 经 `fmt-hub` 读出贴图条目再解码。
//!
//! 原则：
//!
//! * 原始 `*.pak` / `*.pNN` **只读**，全程不落散文件；
//! * 数据目录不存在时**跳过**（`return`），不制造假失败；
//! * 大范围扫描一律「只读前若干字节」，只对取样条目做完整解码。
//!
//! 手动跑全量（4701 条）：
//! ```text
//! cargo test --offline --release -p fmt-image -- --ignored full_scan
//! ```

mod common;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use fmt_image::{DecodeOptions, Header, ImageKind, Surface, Tbm16Layout};

/// 本作含贴图的容器（docs/03 §1.3）。
const TEXTURE_PAKS: [u32; 5] = [30, 31, 32, 41, 42];

/// 默认取样：每种 (magic, colorBits) 组合取多少条。
const PER_KEY_LIMIT: usize = 16;
/// TBM 16bpp 分歧裁决的取样条数。
const TBM16_LIMIT: usize = 60;

/// 一条取样：容器号 + hash + 已读出的载荷。
struct Sample {
    pak: u32,
    hash: u32,
    kind: ImageKind,
    color_bits: Option<u32>,
    payload: Vec<u8>,
}

/// 分组键：`TBM ` 还要按 `colorBits` 分开（16 与 24 是两种像素格式）。
fn key_of(kind: ImageKind, color_bits: Option<u32>) -> (ImageKind, u32) {
    (kind, color_bits.unwrap_or(0))
}

fn same_key(
    kind: ImageKind,
    bits: Option<u32>,
    want_kind: ImageKind,
    want_bits: Option<u32>,
) -> bool {
    kind == want_kind && bits == want_bits
}

/// 只读头部，拿到 (kind, colorBits)；不完整就返回 `None`。
fn peek(archive: &fmt_hub::HubArchive, entry: &fmt_hub::Entry) -> Option<(ImageKind, Option<u32>)> {
    use std::io::Read;
    let mut reader = archive.open_reader(entry).ok()?;
    let mut head = [0u8; 0x28];
    reader.read_exact(&mut head).ok()?;
    let kind = Surface::sniff(&head)?;
    let bits = if kind == ImageKind::Tbm {
        Some(u32::from_le_bytes([
            head[0x20], head[0x21], head[0x22], head[0x23],
        ]))
    } else {
        None
    };
    Some((kind, bits))
}

/// 取样：只对通过 `want` 的条目读完整载荷，每组上限 `limit`。
fn sample_filtered<F>(limit: usize, want: F) -> Vec<Sample>
where
    F: Fn(ImageKind, Option<u32>) -> bool,
{
    let mut out = Vec::new();
    let mut seen: BTreeMap<(ImageKind, u32), usize> = BTreeMap::new();
    for pak in TEXTURE_PAKS {
        let Some(archive) = common::open(pak) else {
            return Vec::new();
        };
        for entry in archive.entries() {
            let Some((kind, bits)) = peek(&archive, entry) else {
                continue;
            };
            if !want(kind, bits) {
                continue;
            }
            let key = key_of(kind, bits);
            let n = seen.entry(key).or_default();
            if *n >= limit {
                continue;
            }
            *n += 1;
            out.push(Sample {
                pak,
                hash: entry.hash,
                kind,
                color_bits: bits,
                payload: common::payload(&archive, entry),
            });
        }
    }
    out
}

/// 默认取样集合（进程内只读一次；几个测试共用，避免重复解压）。
fn samples() -> &'static [Sample] {
    static CACHE: OnceLock<Vec<Sample>> = OnceLock::new();
    CACHE.get_or_init(|| sample_filtered(PER_KEY_LIMIT, |_, _| true))
}

/// TBM 16bpp 取样集合。
fn tbm16_samples() -> &'static [Sample] {
    static CACHE: OnceLock<Vec<Sample>> = OnceLock::new();
    CACHE.get_or_init(|| {
        sample_filtered(TBM16_LIMIT, |kind, bits| {
            same_key(kind, bits, ImageKind::Tbm, Some(16))
        })
    })
}

/// 结构自校验：偏移表紧贴头部、末块终点等于载荷长度（docs/03 §3.2 / §3.3）。
fn assert_layout(header: &Header, data: &[u8], ctx: &str) {
    use fmt_image::BLOCK_HEADER_LEN;

    let table_end = header.table_offset + 4 * header.parts as usize;
    let first = u32::from_le_bytes(
        data[header.table_offset..header.table_offset + 4]
            .try_into()
            .unwrap(),
    );
    assert_eq!(
        first as usize, table_end,
        "{ctx}: 首块偏移应紧贴偏移表（0x{table_end:X}）"
    );

    let mut max_end = 0u64;
    for (i, tile) in header.tiles(data).enumerate() {
        let tile = tile.unwrap_or_else(|e| panic!("{ctx}: 第 {i} 块解析失败: {e}"));
        // 每块必须落在画布内（实测 4701/4701 成立，所以这里可以当断言用）
        assert!(
            tile.x as u64 + tile.width as u64 <= header.width as u64
                && tile.y as u64 + tile.height as u64 <= header.height as u64,
            "{ctx}: 第 {i} 块越出画布"
        );
        assert_eq!(
            tile.pixels.len(),
            tile.pitch * tile.height as usize,
            "{ctx}: 第 {i} 块像素长度与 pitch*h 不符"
        );
        assert_eq!(tile.pitch % 4, 0, "{ctx}: 第 {i} 块行距未 4 字节对齐");
        let expect_end =
            u64::from(tile.offset) + BLOCK_HEADER_LEN as u64 + tile.pixels.len() as u64;
        assert_eq!(tile.end(), expect_end, "{ctx}: 第 {i} 块终点计算不一致");
        max_end = max_end.max(tile.end());
    }
    assert_eq!(
        max_end as usize,
        data.len(),
        "{ctx}: 末块终点应精确等于载荷长度（实测无尾部填充）"
    );
}

// ----------------------------------------------------------------------
// 验收 2：magic 分布（流式只读 4 字节，不解整条）
// ----------------------------------------------------------------------

#[test]
fn magic_distribution_matches_spec() {
    if common::dat_dir().is_none() {
        println!("跳过：找不到 {}", fmt_hub::DEFAULT_DAT_DIR);
        return;
    }

    let mut counts: BTreeMap<ImageKind, usize> = BTreeMap::new();
    let mut other = 0usize;
    let mut total = 0usize;

    for pak in TEXTURE_PAKS {
        let archive = common::open(pak).expect("打开容器");
        for entry in archive.entries() {
            total += 1;
            match Surface::sniff(&common::magic(&archive, entry)) {
                Some(kind) => *counts.entry(kind).or_default() += 1,
                None => other += 1,
            }
        }
    }

    println!("gadat030/031/032/041/042 共 {total} 条；贴图按 magic 分布：");
    for (kind, n) in &counts {
        println!("  {:>5} : {n}", kind.label());
    }
    println!("  非贴图 : {other}");

    assert_eq!(
        counts.get(&ImageKind::T32).copied(),
        Some(1987),
        "T32  条数"
    );
    assert_eq!(
        counts.get(&ImageKind::T32_4444).copied(),
        Some(1064),
        "4444 条数"
    );
    assert_eq!(
        counts.get(&ImageKind::T32_1555).copied(),
        Some(898),
        "1555 条数"
    );
    assert_eq!(counts.get(&ImageKind::Tbm).copied(), Some(752), "TBM  条数");
    assert_eq!(counts.values().sum::<usize>(), 4701, "贴图条目总数");
    assert_eq!(other, total - 4701, "非贴图条目数");
}

/// 同目录里的非贴图类型（RAT / PRM / TAN）不能被误判成贴图。
#[test]
fn sniff_rejects_non_texture_payloads() {
    if common::dat_dir().is_none() {
        return;
    }
    let archive = common::open(32).expect("容器");
    let mut seen: BTreeMap<[u8; 4], usize> = BTreeMap::new();
    for entry in archive.entries() {
        let m = common::magic(&archive, entry);
        if Surface::sniff(&m).is_none() {
            *seen.entry(m).or_default() += 1;
        }
    }
    println!("gadat032 里被 sniff 拒绝的前缀：{seen:?}");

    assert!(
        seen.contains_key(b"RAT "),
        "gadat032 应当含 RAT 条目（实测 479 条）"
    );
    for magic in [*b"RAT ", *b"PRM ", *b"TAN ", *b"BM80"] {
        assert_eq!(
            Surface::sniff(&magic),
            None,
            "{:?} 不是贴图，不能被 sniff 认下",
            String::from_utf8_lossy(&magic)
        );
    }
}

// ----------------------------------------------------------------------
// 验收 3：至少解码 10 张真实贴图
// ----------------------------------------------------------------------

#[test]
fn decodes_at_least_ten_real_textures() {
    if common::dat_dir().is_none() {
        println!("跳过：找不到 {}", fmt_hub::DEFAULT_DAT_DIR);
        return;
    }

    let mut by_kind: BTreeMap<(ImageKind, u32), Vec<String>> = BTreeMap::new();
    let mut decoded = 0usize;

    for s in samples() {
        let img = Surface::decode(&s.payload)
            .unwrap_or_else(|e| panic!("gadat{:03}/{:08X} 解码失败: {e}", s.pak, s.hash));
        assert!(
            img.width > 0 && img.width < 4096,
            "宽度不合理: {}",
            img.width
        );
        assert!(
            img.height > 0 && img.height < 4096,
            "高度不合理: {}",
            img.height
        );
        assert_eq!(
            img.pixels.len(),
            img.width as usize * img.height as usize * 4
        );
        decoded += 1;
        by_kind
            .entry(key_of(s.kind, s.color_bits))
            .or_default()
            .push(format!("{:08X} {}×{}", s.hash, img.width, img.height));
    }

    println!("解码 {decoded} 张真实贴图：");
    for ((kind, bits), list) in &by_kind {
        println!(
            "  {} cb={} : {}",
            kind.label(),
            if *bits == 0 {
                "-".to_string()
            } else {
                bits.to_string()
            },
            list.join(", ")
        );
    }

    assert!(decoded >= 10, "至少解码 10 张，实际 {decoded}");
    assert_eq!(
        by_kind.len(),
        5,
        "应覆盖 T32 / 4444 / 1555 / TBM16 / TBM24 五种像素格式"
    );
}

/// 取样条目：结构自校验 + 完整解码，一条都不能失败。
#[test]
fn sampled_entries_decode_and_layout_is_exact() {
    if common::dat_dir().is_none() {
        return;
    }

    let mut total_pixels = 0u64;
    let mut per_key: BTreeMap<(ImageKind, u32), (usize, String)> = BTreeMap::new();

    for s in samples() {
        let ctx = format!("gadat{:03}/{:08X}", s.pak, s.hash);
        let header = Header::parse(&s.payload).unwrap_or_else(|e| panic!("{ctx} 头部失败: {e}"));
        assert_eq!(
            header
                .pixel_format(DecodeOptions::default())
                .bytes_per_pixel(),
            header.bytes_per_pixel
        );
        assert_layout(&header, &s.payload, &ctx);

        let img = Surface::decode(&s.payload).unwrap_or_else(|e| panic!("{ctx} 解码失败: {e}"));
        assert_eq!((img.width, img.height), (header.width, header.height));
        total_pixels += u64::from(img.width) * u64::from(img.height);

        let entry = per_key
            .entry(key_of(s.kind, s.color_bits))
            .or_insert_with(|| (0, String::new()));
        entry.0 += 1;
        if entry.1.is_empty() {
            entry.1 = format!(
                "{}×{} parts={} bpp={}",
                img.width, img.height, header.parts, header.bytes_per_pixel
            );
        }
    }

    println!(
        "结构 + 解码校验 {} 条，共 {total_pixels} 像素",
        samples().len()
    );
    for ((kind, bits), (n, desc)) in &per_key {
        println!(
            "  {} cb={} : {n} 条（例：{desc}）",
            kind.label(),
            if *bits == 0 {
                "-".to_string()
            } else {
                bits.to_string()
            }
        );
    }
    assert!(samples().len() >= 40, "取样太少：{}", samples().len());
    assert!(total_pixels > 1_000_000, "取样像素太少：{total_pixels}");
}

// ----------------------------------------------------------------------
// 分歧裁决：TBM colorBits=16 的位段
//
// `docs/03` §10#1 与 `docs/06` §4.1 留了两个候选：A1R5G5B5（文档主张）
// 与 X1R5G5B5（C# 注释说法）。这一节有两个测试：
//
//   * `tbm16_a1_is_smoother_than_x1`：复现文档当年的证据，说明它为什么选 A1；
//   * `tbm16_bit_structure_is_three_5bit_channels`：bit 级证据，结论是真实布局为
//     `R=15..11 / G=10..6 / B=4..0`（[`Tbm16Layout::Rgb555`]），**bit5 恒为 0**，
//     所以 A1 把 B 放在 `5..1` 是错的（相当于把蓝通道亮度减半）。
// ----------------------------------------------------------------------

/// 复现 `docs/03` §10#1 的三条证据，并给出它为什么会被「更平滑」误导。
///
/// 文档的三条证据（bit15 占 46.3%、水平相邻一致率 95.5%、15/11/6/1 的邻域色差
/// 7.53 对 19.80）在本测试里全部复现。但「更平滑」有系统性偏差：
/// **把通道整体右移一位会让它的绝对色差减半**，看起来自然更平滑。
/// 下面同时量化这个偏差（A1 的蓝通道均值约为 Rgb555 的一半）。
#[test]
fn tbm16_a1_is_smoother_than_x1() {
    if common::dat_dir().is_none() {
        println!("跳过：找不到 {}", fmt_hub::DEFAULT_DAT_DIR);
        return;
    }
    let samples = tbm16_samples();
    if samples.is_empty() {
        println!("跳过：没有取到 TBM 16bpp 条目");
        return;
    }

    let a1 = DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5);
    let x1 = DecodeOptions::with_tbm16(Tbm16Layout::X1R5G5B5);

    let mut pixels = 0u64;
    let mut bit15_set = 0u64;
    let mut pairs = 0u64;
    let mut agree = 0u64;
    let mut a1_diff = 0u64;
    let mut x1_diff = 0u64;
    let mut a1_blue_sum = 0u64;
    let mut rgb_blue_sum = 0u64;

    for s in samples {
        let header = Header::parse(&s.payload).expect("头部");
        let img_a1 = Surface::decode_with(&s.payload, a1).expect("A1 解码");
        let img_x1 = Surface::decode_with(&s.payload, x1).expect("X1 解码");

        for px in img_a1.pixels.chunks_exact(4) {
            pixels += 1;
            if px[3] == 0xFF {
                bit15_set += 1;
            }
        }

        for tile in header.tiles(&s.payload) {
            let tile = tile.expect("块");
            let w = tile.width as usize;
            if w < 2 {
                continue;
            }
            for row in 0..tile.height as usize {
                let line = &tile.pixels[row * tile.pitch..row * tile.pitch + w * 2];
                for i in 0..w {
                    let v = u16::from_le_bytes([line[2 * i], line[2 * i + 1]]);
                    a1_blue_sum += u64::from(expand5((v >> 1) & 0x1F));
                    rgb_blue_sum += u64::from(expand5(v & 0x1F));
                }
            }
            for row in 0..tile.height {
                let y = tile.y as u32 + row;
                for col in 0..tile.width.saturating_sub(1) {
                    let x = tile.x as u32 + col;
                    let p0a = img_a1.pixel(x, y).expect("A1 像素");
                    let p1a = img_a1.pixel(x + 1, y).expect("A1 像素");
                    let p0x = img_x1.pixel(x, y).expect("X1 像素");
                    let p1x = img_x1.pixel(x + 1, y).expect("X1 像素");

                    pairs += 1;
                    if (p0a[3] == 0xFF) == (p1a[3] == 0xFF) {
                        agree += 1;
                    }
                    a1_diff += rgb_delta(p0a, p1a) as u64;
                    x1_diff += rgb_delta(p0x, p1x) as u64;
                }
            }
        }
    }

    let bit15_ratio = bit15_set as f64 / pixels as f64;
    let agree_ratio = agree as f64 / pairs as f64;
    let a1_mean = a1_diff as f64 / pairs as f64;
    let x1_mean = x1_diff as f64 / pairs as f64;
    let a1_blue = a1_blue_sum as f64 / pixels as f64;
    let rgb_blue = rgb_blue_sum as f64 / pixels as f64;

    println!("TBM 16bpp 取样 {} 条，共 {pixels} 像素", samples.len());
    println!("  bit15=1 占比            : {:.1}%", bit15_ratio * 100.0);
    println!(
        "  水平相邻 bit15 一致率   : {:.1}%（随机应为 50%）",
        agree_ratio * 100.0
    );
    println!("  水平邻域平均 |ΔRGB|     : A1R5G5B5 {a1_mean:.2} vs X1R5G5B5 {x1_mean:.2}");
    println!(
        "  蓝通道均值              : A1（位段 5..1）{a1_blue:.1} vs Rgb555（位段 4..0）{rgb_blue:.1}"
    );

    // 文档证据 1：bit15 大量为 1 —— 不可能是「未用位」
    assert!(
        bit15_ratio > 0.05 && bit15_ratio < 0.95,
        "bit15 占比 {bit15_ratio:.3} 像恒定值"
    );
    // 文档证据 2：结构性强于随机
    assert!(
        agree_ratio > 0.8,
        "水平相邻 bit15 一致率 {agree_ratio:.3} 太接近随机"
    );
    // 文档证据 3：15/11/6/1 的邻域色差明显更小（注意下面解释的偏差）
    assert!(
        a1_mean * 1.3 < x1_mean,
        "A1 邻域色差 {a1_mean:.2} 没有明显优于 X1 的 {x1_mean:.2}"
    );
    // 「更平滑」的来源：A1 的 B 位段是 5..1，整体右移一位 → 亮度约为一半
    assert!(
        (a1_blue / rgb_blue - 0.5).abs() < 0.05,
        "A1 的蓝通道应约为 Rgb555 的一半（实测 {:.3}）",
        a1_blue / rgb_blue
    );
}

/// 位级证据：三个 5 位通道的边界一目了然，且 **bit5 恒为 0**。
///
/// 如果 bit5 是恒 0 的，那么 `B = bit5..1` 就不可能是正确的位段
/// （它等于真正的蓝通道右移一位）；而 `bit15` 与 G 通道同向变化，
/// 说明它是 R 的最高位，不是独立的 alpha。
#[test]
fn tbm16_bit_structure_is_three_5bit_channels() {
    if common::dat_dir().is_none() {
        println!("跳过：找不到 {}", fmt_hub::DEFAULT_DAT_DIR);
        return;
    }
    let samples = tbm16_samples();
    if samples.is_empty() {
        println!("跳过：没有取到 TBM 16bpp 条目");
        return;
    }
    // bit 级统计是逐像素的，debug 下慢，取样 8 张（≥200 万像素）；
    // 全量 421 张 / 7158 万像素的同类统计见 `full_scan_all_textures_decode`。
    let take = 8.min(samples.len());

    let mut ones = [0u64; 16];
    let mut agree = [0u64; 16];
    let mut total = 0u64;
    let mut pairs = 0u64;
    let mut g_by_bit15 = [0u64; 2];
    let mut n_by_bit15 = [0u64; 2];
    let mut rgb_sum = [0u64; 3];

    for s in &samples[..take] {
        let header = Header::parse(&s.payload).expect("头部");
        for tile in header.tiles(&s.payload) {
            let tile = tile.expect("块");
            let w = tile.width as usize;
            if w < 2 {
                continue;
            }
            for row in 0..tile.height as usize {
                let line = &tile.pixels[row * tile.pitch..row * tile.pitch + w * 2];
                let mut prev: Option<u16> = None;
                for i in 0..w {
                    let v = u16::from_le_bytes([line[2 * i], line[2 * i + 1]]);
                    total += 1;
                    for (b, slot) in ones.iter_mut().enumerate() {
                        *slot += u64::from((v >> b) & 1);
                    }
                    let hi = usize::from((v >> 15) & 1);
                    g_by_bit15[hi] += u64::from((v >> 6) & 0x1F);
                    n_by_bit15[hi] += 1;
                    rgb_sum[0] += u64::from((v >> 11) & 0x1F);
                    rgb_sum[1] += u64::from((v >> 6) & 0x1F);
                    rgb_sum[2] += u64::from(v & 0x1F);
                    if let Some(p) = prev {
                        pairs += 1;
                        let x = p ^ v;
                        for (b, slot) in agree.iter_mut().enumerate() {
                            *slot += u64::from((x >> b) & 1 == 0);
                        }
                    }
                    prev = Some(v);
                }
            }
        }
    }

    println!("TBM 16bpp bit 级统计（{take} 张图，{total} 像素，{pairs} 水平相邻对）");
    println!(" bit  ones%   相邻一致率");
    for b in (0..16).rev() {
        println!(
            "  {:>2}  {:>5.1}%  {:>6.2}%",
            b,
            100.0 * ones[b] as f64 / total as f64,
            100.0 * agree[b] as f64 / pairs as f64
        );
    }

    // ① bit5 恒为 0 —— B 不可能落在 5..1
    assert_eq!(ones[5], 0, "bit5 应当恒为 0，实测有 {} 个 1", ones[5]);
    assert_eq!(agree[5], pairs, "恒 0 的 bit5 相邻一致率应为 100%");

    // ② 三个 5 位通道的「MSB→LSB 一致性斜坡」必须单调下降
    for (hi, lo) in [(15usize, 11usize), (10, 6), (4, 0)] {
        for b in (lo + 1)..=hi {
            assert!(
                agree[b] > agree[b - 1],
                "通道 {hi}..{lo} 的一致性斜坡在 bit{b}/bit{} 处断裂",
                b - 1
            );
        }
    }

    // ③ bit0 是有数据的（不是填充位）：否则 B 不可能在 4..0
    let bit0_ratio = ones[0] as f64 / total as f64;
    assert!(
        (0.05..=0.95).contains(&bit0_ratio),
        "bit0 占比 {bit0_ratio:.3} 像恒定位"
    );

    // ④ bit15 是 R 的最高位而不是 alpha：bit15=1 的像素 G 明显更亮
    let g_hi = g_by_bit15[1] as f64 / n_by_bit15[1] as f64;
    let g_lo = g_by_bit15[0] as f64 / n_by_bit15[0] as f64;
    println!("  bit15=1 的平均 G5 = {g_hi:.2}，bit15=0 的平均 G5 = {g_lo:.2}");
    assert!(
        g_hi > g_lo + 1.0,
        "bit15 与亮度无关（{g_hi:.2} vs {g_lo:.2}）才像 alpha"
    );

    // ⑤ 与「同尺寸」的 TBM 24bpp 图做 3×3 矩阵比对：
    //    每个 5 位字段在自己的通道上应当几乎完全吻合，在别的通道上明显更低。
    //    这一条同时确认了两件事：字段边界（15-11 / 10-6 / 4-0）和通道顺序（高→R）。
    let matrix = field_channel_matrix();
    let Some((matrix, pairs, sampled)) = matrix else {
        println!("  （没有唯一的同尺寸 TBM 24bpp 对照图，跳过通道顺序验证）");
        return;
    };
    println!("  3×3「字段 × 通道」吻合率（{pairs} 对唯一同尺寸对照，{sampled} 像素）：");
    println!("      字段\\通道        R        G        B");
    for (i, name) in ["高 15-11", "中 10-06", "低 04-00"].iter().enumerate() {
        let row = matrix[i];
        println!(
            "      {name}   {:6.1}%  {:6.1}%  {:6.1}%",
            row[0], row[1], row[2]
        );
    }
    for (i, row) in matrix.iter().enumerate() {
        // 自己的通道必须几乎完全吻合
        assert!(
            row[i] > 90.0,
            "第 {i} 段字段与对应通道只有 {:.1}% 吻合",
            row[i]
        );
        // 且必须是本行最大（G/B 在一些偏灰的 CG 上本就接近，所以只要求「严格最大」）
        let (best_j, best) = row
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .expect("三列");
        assert_eq!(
            best_j, i,
            "第 {i} 段字段在通道 {best_j} 上更吻合（{best:.1}% vs {:.1}%）",
            row[i]
        );
    }
    // 高位字段（R）应当与 G/B 有明显区分，这是通道顺序的关键证据
    assert!(
        matrix[0][0] > matrix[0][1] + 30.0 && matrix[0][0] > matrix[0][2] + 30.0,
        "高 5 位与 R 的吻合率 {:.1}% 没有明显高于 G({:.1}%) / B({:.1}%)",
        matrix[0][0],
        matrix[0][1],
        matrix[0][2]
    );
}

/// 3×3「字段 × 通道」吻合率矩阵（百分比），以及用到的配对数、像素数。
///
/// 只使用**尺寸唯一对应**的 TBM 16bpp/24bpp 配对：同一尺寸在 24bpp 里只有一张图时，
/// 两张必然是同一张 CG 的两个色深版本（本作 `gadat030/032/042` 就是这种成对关系）。
///
/// 返回 `None` 表示一张可用的对照都没有。
fn field_channel_matrix() -> Option<([[f64; 3]; 3], usize, u64)> {
    use std::io::Read;

    /// 只读 `0x1C` 字节头，拿 (宽, 高, colorBits)。
    fn size_of(
        archive: &fmt_hub::HubArchive,
        entry: &fmt_hub::Entry,
    ) -> Option<(u32, u32, Option<u32>)> {
        let mut head = [0u8; 0x24];
        let mut r = archive.open_reader(entry).ok()?;
        r.read_exact(&mut head).ok()?;
        let kind = Surface::sniff(&head)?;
        if kind != ImageKind::Tbm {
            return None;
        }
        let w = u32::from_le_bytes([head[0x14], head[0x15], head[0x16], head[0x17]]);
        let h = u32::from_le_bytes([head[0x18], head[0x19], head[0x1A], head[0x1B]]);
        let bits = u32::from_le_bytes([head[0x20], head[0x21], head[0x22], head[0x23]]);
        Some((w, h, Some(bits)))
    }

    // 第一遍：统计 24bpp 的尺寸表，找出「尺寸唯一」的那些
    let mut index: BTreeMap<(u32, u32), Vec<(u32, u32)>> = BTreeMap::new();
    // 第二遍要用的 16bpp 候选（只在尺寸唯一时才真的读载荷）
    let mut candidates: Vec<(u32, u32, u32, u32)> = Vec::new(); // (pak, hash, w, h)

    for pak in TEXTURE_PAKS {
        let archive = common::open(pak)?;
        for entry in archive.entries() {
            let Some((w, h, bits)) = size_of(&archive, entry) else {
                continue;
            };
            match bits {
                Some(24) => index.entry((w, h)).or_default().push((pak, entry.hash)),
                Some(16) => candidates.push((pak, entry.hash, w, h)),
                _ => {}
            }
        }
    }

    let mut hit = [[0u64; 3]; 3];
    let mut total = 0u64;
    let mut pairs = 0usize;

    for (pak, hash, w, h) in candidates {
        let Some(cands) = index.get(&(w, h)) else {
            continue;
        };
        if cands.len() != 1 {
            continue; // 尺寸不唯一就有歧义，跳过
        }
        let (p24, h24) = cands[0];

        let s16 = find_entry(pak, hash);
        let Ok(header) = Header::parse(&s16.payload) else {
            continue;
        };
        let other = find_entry(p24, h24);
        let Ok(img24) = Surface::decode(&other.payload) else {
            continue;
        };

        let mut used = false;
        for tile in header.tiles(&s16.payload) {
            let Ok(tile) = tile else { continue };
            for row in 0..tile.height as usize {
                let line =
                    &tile.pixels[row * tile.pitch..row * tile.pitch + tile.width as usize * 2];
                for (i, b) in line.chunks_exact(2).enumerate() {
                    let v = u16::from_le_bytes([b[0], b[1]]);
                    let x = tile.x as u32 + i as u32;
                    let y = tile.y as u32 + row as u32;
                    let Some(px) = img24.pixel(x, y) else {
                        continue;
                    };
                    used = true;
                    let fields = [(v >> 11) & 0x1F, (v >> 6) & 0x1F, v & 0x1F];
                    for (fi, f) in fields.iter().enumerate() {
                        for (ci, ch) in px[..3].iter().enumerate() {
                            hit[fi][ci] += u64::from(*f == u16::from(*ch >> 3));
                        }
                    }
                    total += 1;
                }
            }
        }
        if used {
            pairs += 1;
        }
    }

    if total == 0 {
        return None;
    }
    let mut out = [[0.0f64; 3]; 3];
    for (i, row) in hit.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            out[i][j] = 100.0 * *v as f64 / total as f64;
        }
    }
    Some((out, pairs, total))
}

/// 5 位 → 8 位扩展（与 crate 内实现一致），测试里要独立算一遍做对照。
fn expand5(c: u16) -> u8 {
    (((c << 3) | (c >> 2)) & 0xFF) as u8
}

fn rgb_delta(a: [u8; 4], b: [u8; 4]) -> u32 {
    a[0].abs_diff(b[0]) as u32 + a[1].abs_diff(b[1]) as u32 + a[2].abs_diff(b[2]) as u32
}

// ----------------------------------------------------------------------
// 每种像素格式的实测性质
// ----------------------------------------------------------------------

fn first_of(kind: ImageKind, bits: Option<u32>) -> Option<&'static Sample> {
    samples_of(kind, bits).next()
}

/// 按 (kind, colorBits) 过滤默认取样集合。
fn samples_of(kind: ImageKind, bits: Option<u32>) -> impl Iterator<Item = &'static Sample> {
    samples()
        .iter()
        .filter(move |s| same_key(s.kind, s.color_bits, kind, bits))
}

#[test]
fn t32_alpha_is_eight_bit() {
    let Some(s) = first_of(ImageKind::T32, None) else {
        return;
    };
    let img = Surface::decode(&s.payload).unwrap();
    let mut values: BTreeMap<u8, u64> = BTreeMap::new();
    for px in img.pixels.chunks_exact(4) {
        *values.entry(px[3]).or_default() += 1;
    }
    println!(
        "{:08X} {}×{} alpha 取值数 = {}",
        s.hash,
        img.width,
        img.height,
        values.len()
    );
    assert!(values.len() > 2, "32bpp 应是 8 位渐层 alpha");
}

#[test]
fn alpha1555_has_one_bit_alpha() {
    let Some(s) = first_of(ImageKind::T32_1555, None) else {
        return;
    };
    let img = Surface::decode(&s.payload).unwrap();
    let mut values: Vec<u8> = img.pixels.chunks_exact(4).map(|p| p[3]).collect();
    values.sort_unstable();
    values.dedup();
    println!("{:08X} 的 1555 alpha 取值：{values:?}", s.hash);
    assert_eq!(values, vec![0u8, 255u8], "1 位 alpha 应恰好两个取值");
}

#[test]
fn alpha4444_has_four_bit_alpha() {
    let Some(s) = first_of(ImageKind::T32_4444, None) else {
        return;
    };
    let img = Surface::decode(&s.payload).unwrap();
    let values: Vec<u8> = img.pixels.chunks_exact(4).map(|p| p[3]).collect();
    let mut unique = values.clone();
    unique.sort_unstable();
    unique.dedup();
    println!("{:08X} 的 4444 alpha 取值：{unique:?}", s.hash);
    assert!(unique.len() <= 16, "4 位 alpha 最多 16 个取值");
    assert!(
        unique.iter().all(|v| v % 17 == 0),
        "4 位 alpha 扩展后应是 17 的倍数"
    );
}

#[test]
fn tbm24_is_fully_opaque() {
    let Some(s) = first_of(ImageKind::Tbm, Some(24)) else {
        return;
    };
    let img = Surface::decode(&s.payload).unwrap();
    assert!(img.is_opaque(), "TBM 24bpp 没有 alpha 通道，应全不透");
}

/// A1 解释下的 alpha 只可能是 0 / 255。
///
/// 注意：这只说明 `A1R5G5B5` 这个解释**内部自洽**，并不能证明 bit15 就是 alpha
/// —— 见 [`tbm16_bit_structure_is_three_5bit_channels`] 的反证。
/// 显式指定 A1 布局，不依赖编译期默认值（默认值由 feature 决定）。
#[test]
fn tbm16_a1_alpha_is_binary() {
    let Some(s) = first_of(ImageKind::Tbm, Some(16)) else {
        return;
    };
    let img =
        Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5)).unwrap();
    let mut unique: Vec<u8> = img.pixels.chunks_exact(4).map(|p| p[3]).collect();
    unique.sort_unstable();
    unique.dedup();
    println!("{:08X} 的 TBM16(A1) alpha 取值：{unique:?}", s.hash);
    assert_eq!(unique, vec![0u8, 255u8]);
}

/// 实测支持的 `Rgb555` 解释下，TBM 16bpp 恒为完全不透明。
#[test]
fn tbm16_rgb555_is_fully_opaque() {
    let Some(s) = first_of(ImageKind::Tbm, Some(16)) else {
        return;
    };
    let img =
        Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::Rgb555)).unwrap();
    assert!(img.is_opaque(), "Rgb555 没有 alpha 通道，应全不透");
}

/// docs/155：原版加载器对 TBM `colorBits == 16` 选择 D3DFMT_R5G6B5（无 alpha）。
/// 默认 feature（`tbm16-rgb565`）下 `Surface::decode` 必须全不透明，且与 `Rgb555`
/// 只在 G 的扩展舍入上不同（R/B/A 相同，G 差 ≤4）。
#[test]
#[cfg(feature = "tbm16-rgb565")]
fn tbm16_default_rgb565_is_opaque_and_matches_original_r5g6b5() {
    let samples = tbm16_samples();
    if samples.is_empty() {
        println!("跳过：没有取到 TBM 16bpp 条目");
        return;
    }
    assert_eq!(Tbm16Layout::DEFAULT, Tbm16Layout::Rgb565);
    let mut any_diff_from_a1 = false;
    let mut any_diff_from_555 = false;
    for s in samples {
        let ctx = format!("gadat{:03}/{:08X}", s.pak, s.hash);
        let img = Surface::decode(&s.payload).unwrap_or_else(|e| panic!("{ctx}: {e}"));
        assert!(
            img.is_opaque(),
            "{ctx}: 默认 Rgb565 应全不透明（旧 A1 默认会大量透明）"
        );
        let a1 = Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5))
            .unwrap();
        any_diff_from_a1 |= a1 != img;
        let r555 = Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::Rgb555))
            .unwrap();
        assert_eq!(img.pixels.len(), r555.pixels.len());
        for (p565, p555) in img.pixels.chunks_exact(4).zip(r555.pixels.chunks_exact(4)) {
            assert_eq!(
                (p565[0], p565[2], p565[3]),
                (p555[0], p555[2], p555[3]),
                "{ctx}: R/B/A 必须与 Rgb555 相同"
            );
            assert!(
                p565[1] <= p555[1] && p555[1] - p565[1] <= 4,
                "{ctx}: G565={} G555={}（6→8 扩展应比 5→8 低 0..4）",
                p565[1],
                p555[1]
            );
            any_diff_from_555 |= p565[1] != p555[1];
        }
    }
    assert!(
        any_diff_from_a1,
        "默认 Rgb565 必须与旧默认 A1 有区别（否则 feature 没生效）"
    );
    assert!(any_diff_from_555, "真实样本里 G 的舍入差应至少出现一次");
}

/// docs/155：真 `PMBASE.TBM`（`gadat032` / hash `E91F4B7C`，640×480，colorBits=16）。
/// 旧默认 A1 把 bit15 当 alpha → 305303/307200 像素透明；默认改成 Rgb565 后
/// `Surface::decode` 直接全不透明、红网格回显（红像素 11466 > 5000）。
#[test]
#[cfg(feature = "tbm16-rgb565")]
fn pmbase_tbm_default_decode_is_opaque_with_red_grid() {
    if common::dat_dir().is_none() {
        return;
    }
    let s = find_entry(32, 0xE91F_4B7C);
    assert_eq!(s.kind, ImageKind::Tbm);
    assert_eq!(s.color_bits, Some(16));
    let header = Header::parse(&s.payload).unwrap();
    assert_eq!((header.width, header.height, header.parts), (640, 480, 1));
    assert_eq!(header.priority, 256);

    let img = Surface::decode(&s.payload).expect("默认布局解 PMBASE.TBM");
    assert_eq!((img.width, img.height), (640, 480));
    assert_eq!(img.pixels.len(), 640 * 480 * 4);
    let transparent = img.pixels.chunks_exact(4).filter(|p| p[3] == 0).count();
    assert_eq!(
        transparent, 0,
        "默认布局下 PMBASE.TBM 不允许再有 alpha=0 的像素"
    );
    assert!(img.is_opaque());
    let is_red =
        |p: &[u8]| p[0] as i32 > p[1] as i32 + 30 && p[0] as i32 > p[2] as i32 + 30 && p[0] > 60;
    let red = img.pixels.chunks_exact(4).filter(|p| is_red(p)).count();
    assert!(red > 5000, "默认布局下红网格像素数 {red}（实测 11466）");
    assert_eq!(img.pixel(0, 0), Some([57, 0, 16, 255]));
    assert_eq!(img.pixel(600, 460), Some([74, 97, 140, 255]));

    // 与显式 Rgb565 完全一致；旧默认 A1 仍可用显式选项复现（供 map 旧测试/对照）。
    let r565 =
        Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::Rgb565)).unwrap();
    assert_eq!(img, r565);
    let a1 =
        Surface::decode_with(&s.payload, DecodeOptions::with_tbm16(Tbm16Layout::A1R5G5B5)).unwrap();
    let a1_transparent = a1.pixels.chunks_exact(4).filter(|p| p[3] == 0).count();
    assert_eq!(a1_transparent, 305_303, "显式 A1 复现旧 bug 的 305303 透明");
}

// ----------------------------------------------------------------------
// 与 docs/samples 里三张参考 PNG 逐像素对比
// ----------------------------------------------------------------------

fn sample_png(name: &str) -> common::Png {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/samples")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("读 {} 失败: {e}", path.display()));
    common::decode_png(&bytes).unwrap_or_else(|| panic!("{} 不是受支持的 PNG", path.display()))
}

fn find_entry(pak: u32, hash: u32) -> Sample {
    let archive = common::open(pak).expect("容器");
    let entry = archive
        .find_by_hash(hash)
        .unwrap_or_else(|| panic!("gadat{pak:03} 里找不到 {hash:08X}"));
    let (kind, bits) = peek(&archive, entry).expect("头部");
    Sample {
        pak,
        hash,
        kind,
        color_bits: bits,
        payload: common::payload(&archive, entry),
    }
}

/// 通道最大差值。
fn max_diff(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len(), "像素个数不一致");
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

#[test]
fn matches_reference_png_t32() {
    if common::dat_dir().is_none() {
        return;
    }
    let s = find_entry(31, 0x5F00_C9E1);
    let img = Surface::decode(&s.payload).unwrap();
    let png = sample_png("T32_5F00C9E1_102x120.png");
    println!(
        "T32 参考：{:08X} {}×{} vs PNG {}×{}",
        s.hash, img.width, img.height, png.width, png.height
    );
    assert_eq!((img.width, img.height), (png.width, png.height));
    // 32bpp 没有位扩展误差，必须逐字节相同 —— 这一条同时证明通道序 B,G,R,A 正确
    assert_eq!(
        max_diff(&img.pixels, &png.pixels),
        0,
        "T32 解码与参考 PNG 不一致"
    );
}

#[test]
fn matches_reference_png_1555() {
    if common::dat_dir().is_none() {
        return;
    }
    let s = find_entry(41, 0x5228_80C9);
    let img = Surface::decode(&s.payload).unwrap();
    let png = sample_png("1555_522880C9_102x120.png");
    println!(
        "1555 参考：{:08X} {}×{} vs PNG {}×{}",
        s.hash, img.width, img.height, png.width, png.height
    );
    assert_eq!((img.width, img.height), (png.width, png.height));
    // 5 位→8 位扩展可能用 `c<<3` 或 `(c<<3)|(c>>2)`，两者最多差 7；alpha 必须完全一致
    let diff = max_diff(&img.pixels, &png.pixels);
    println!("  与参考的最大通道差 = {diff}（位扩展方式差异 ≤ 7）");
    assert!(diff <= 7, "1555 与参考 PNG 的最大通道差 {diff} > 7");
    assert_eq!(
        img.pixels.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>(),
        png.pixels.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>(),
        "1555 的 alpha 必须与参考完全一致"
    );
}

#[test]
fn matches_reference_png_tbm24() {
    if common::dat_dir().is_none() {
        return;
    }
    let s = find_entry(32, 0x1A93_933A);
    assert_eq!(s.color_bits, Some(24));
    let img = Surface::decode(&s.payload).unwrap();
    let png = sample_png("TBM_cb3_1A93933A_67x67.png");
    println!(
        "TBM24 参考：{:08X} {}×{} vs PNG {}×{}",
        s.hash, img.width, img.height, png.width, png.height
    );
    assert_eq!((img.width, img.height), (png.width, png.height));
    assert_eq!(
        max_diff(&img.pixels, &png.pixels),
        0,
        "TBM 24bpp 解码与参考 PNG 不一致"
    );
}

// ----------------------------------------------------------------------
// 全量（手动）
// ----------------------------------------------------------------------

/// 全量：4701 条贴图全部解码，一条都不许失败。
///
/// 用 `cargo test --offline --release -p fmt-image -- --ignored full_scan` 手动运行。
#[test]
#[ignore = "全量 4701 条，耗时较长，手动运行"]
fn full_scan_all_textures_decode() {
    if common::dat_dir().is_none() {
        println!("跳过：找不到 {}", fmt_hub::DEFAULT_DAT_DIR);
        return;
    }
    let mut decoded = 0usize;
    let mut pixels = 0u64;
    let mut per_kind: BTreeMap<(ImageKind, u32), usize> = BTreeMap::new();
    let mut tbm16_words = 0u64;
    let mut tbm16_bit5 = 0u64;
    let mut tbm16_nonopaque = 0u64;

    for pak in TEXTURE_PAKS {
        let archive = common::open(pak).expect("容器");
        for entry in archive.entries() {
            let Some((kind, bits)) = peek(&archive, entry) else {
                continue;
            };
            let data = common::payload(&archive, entry);
            let ctx = format!("gadat{pak:03}/{:08X}", entry.hash);
            let img = Surface::decode(&data).unwrap_or_else(|e| panic!("{ctx} 解码失败: {e}"));
            let header = Header::parse(&data).unwrap();
            assert_layout(&header, &data, &ctx);
            assert!(img.width > 0 && img.width < 4096 && img.height > 0 && img.height < 4096);

            // 全量复核：TBM 16bpp 的 bit5 必须一个 1 都没有
            if kind == ImageKind::Tbm && bits == Some(16) {
                if !img.is_opaque() {
                    tbm16_nonopaque += 1;
                }
                for tile in header.tiles(&data) {
                    let tile = tile.expect("块");
                    for row in 0..tile.height as usize {
                        let line = &tile.pixels
                            [row * tile.pitch..row * tile.pitch + tile.width as usize * 2];
                        for b in line.chunks_exact(2) {
                            let v = u16::from_le_bytes([b[0], b[1]]);
                            tbm16_words += 1;
                            tbm16_bit5 += u64::from((v >> 5) & 1);
                        }
                    }
                }
            }

            pixels += u64::from(img.width) * u64::from(img.height);
            decoded += 1;
            *per_kind.entry(key_of(kind, bits)).or_default() += 1;
        }
    }
    println!("全量解码 {decoded} 条贴图，共 {pixels} 像素：{per_kind:?}");
    println!("TBM 16bpp 全量复核：{tbm16_words} 个像素字，bit5=1 的有 {tbm16_bit5} 个");
    println!("TBM 16bpp 默认布局下不全不透明的张数：{tbm16_nonopaque}");
    assert_eq!(decoded, 4701);
    assert_eq!(tbm16_bit5, 0, "bit5 应当在全量数据里恒为 0");
    assert_eq!(
        tbm16_nonopaque, 0,
        "默认布局下 421 张 TBM16 必须全都完全不透明"
    );
}
