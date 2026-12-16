//! MPEG Program Stream 元素解析（`gadat1xx.pak` 用到的那一子集）。
//!
//! 参考 ISO/IEC 11172-1（MPEG-1 Systems）：
//! * pack header `00 00 01 BA`：MPEG-1 固定 12 字节；MPEG-2 14 字节 + stuffing
//! * system header / PSM / padding / private2：`00 00 01 xx` + 2 字节大端长度 + 载荷
//! * PES（audio `C0..DF` / video `E0..EF` / private1 `BD`）：`00 00 01 id` + 2 字节长度 + PES 头 + 载荷
//!
//! 只做两件事：把视频 PES 载荷喂给 MPEG-1 视频解码器、把音频 PES 载荷
//! （MP2 基本流）拼出来交给 `oxideav-mp2`（见 docs/119）。

/// `buf[0..4] == 00 00 01 code` 时，该元素占多少字节。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ElementSize {
    /// 已经能确定的完整字节数（含起始码与长度字段）。
    Known(usize),
    /// 至少还要 `n` 字节才能判定（缓冲不足，继续读）。
    Need(usize),
    /// PES_packet_length == 0：一直延伸到下一个 PS 起始码或 EOF。
    Unbounded,
}

pub(crate) fn be16(b: &[u8]) -> usize {
    ((b[0] as usize) << 8) | (b[1] as usize)
}

/// 起始码 `code` 是否是**系统层**（PS 层）的起始码。
pub(crate) fn is_program_start_code(code: u8) -> bool {
    code == 0xB9 || (0xBA..=0xBF).contains(&code) || (0xC0..=0xEF).contains(&code)
}

/// 在 `buf[from..]` 里找第一个 `00 00 01`，返回其在 `buf` 内的下标。
pub(crate) fn find_start_code(buf: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 3 <= buf.len() {
        if buf[i] == 0 && buf[i + 1] == 0 && buf[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// 在 `buf[from..]` 里找下一个**系统层**起始码（`00 00 01` + PS 层 id）。
///
/// 用于 `PES_packet_length == 0` 的视频包定界；载荷里偶然出现的
/// `00 00 01 B3` 之类视频起始码不会命中（不是 PS 层 id）。
pub(crate) fn find_program_start_code(buf: &[u8], from: usize) -> Option<usize> {
    let mut i = from;
    while i + 4 <= buf.len() {
        if buf[i] == 0 && buf[i + 1] == 0 && buf[i + 2] == 1 && is_program_start_code(buf[i + 3]) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// 给定起始码 id，算出元素大小（仅根据已经缓冲的前缀；不读载荷）。
///
/// `buf[0..4]` 必须是 `00 00 01 code`。`pack_mpeg2` 是「最近一次 pack header
/// 是否为 MPEG-2 形态」——MPEG-1 的 pack header 固定 12 字节，MPEG-2 的看
/// stuffing length。
pub(crate) fn element_size(buf: &[u8], code: u8, pack_mpeg2: bool) -> ElementSize {
    match code {
        // pack header
        0xBA => {
            if buf.len() < 5 {
                return ElementSize::Need(5);
            }
            let kind = buf[4] & 0xF0;
            if kind == 0x20 {
                ElementSize::Known(12) // MPEG-1
            } else if buf[4] & 0xC0 == 0x40 {
                if buf.len() < 14 {
                    return ElementSize::Need(14);
                }
                ElementSize::Known(14 + usize::from(buf[13] & 0x07))
            } else {
                // 未知形态：按 MPEG-1 头长兜底，靠起始码扫描重新对齐。
                ElementSize::Known(12)
            }
        }
        // program end
        0xB9 => ElementSize::Known(4),
        // program stream map / padding / private2
        0xBC | 0xBE | 0xBF => {
            if buf.len() < 6 {
                return ElementSize::Need(6);
            }
            ElementSize::Known(6 + be16(&buf[4..6]))
        }
        // 其余 PES（system header 0xBB 也是 6+len；private_stream_1/audio/video 同理）
        _ if code == 0xBB || code == 0xBD || (0xC0..=0xEF).contains(&code) => {
            if buf.len() < 6 {
                return ElementSize::Need(6);
            }
            let len = be16(&buf[4..6]);
            if len == 0 {
                ElementSize::Unbounded
            } else {
                ElementSize::Known(6 + len)
            }
        }
        _ => {
            let _ = pack_mpeg2;
            ElementSize::Known(4)
        }
    }
}

/// 视频 PES 包（`00 00 01 E0..EF`）里 ES 载荷的起始偏移（相对包首）。
///
/// * MPEG-2 PES（`pack_mpeg2` 为真，或首字节高两位为 `10`）：6 字节 + 3 字节
///   flags/length + `PES_header_data_length`。
/// * MPEG-1 PES：6 字节后先跳过 `0xFF` stuffing；若下一字节高两位为 `01`
///   则跳过 2 字节 STD buffer info；随后按高半字节 `0010`（PTS only → 5 字节）
///   / `0011`（PTS+DTS → 10 字节）跳过时间戳；其余情况直接是 ES。
pub(crate) fn video_pes_payload_offset(pkt: &[u8], mpeg2_system: bool) -> Option<usize> {
    if pkt.len() < 7 || pkt[0..3] != [0, 0, 1] || !(0xE0..=0xEF).contains(&pkt[3]) {
        return None;
    }
    if mpeg2_system {
        if pkt.len() < 9 {
            return Some(pkt.len());
        }
        if pkt[6] & 0xC0 == 0x80 {
            let hdl = usize::from(pkt[8]);
            return Some((9 + hdl).min(pkt.len()));
        }
        // 虽然外层是 MPEG-2 pack，这个 PES 没有 MPEG-2 的 '10' 标志 —— 交给
        // MPEG-1 规则继续解析，避免把载荷当成长度字段。
    }
    let mut i = 6usize;
    while i < pkt.len() && pkt[i] == 0xFF {
        i += 1;
    }
    if i < pkt.len() && pkt[i] & 0xC0 == 0x40 {
        i += 2; // STD_buffer_scale + STD_buffer_size
    }
    if i < pkt.len() {
        match pkt[i] & 0xF0 {
            0x20 => i += 5, // PTS
            0x30 => i += 10, // PTS + DTS
            // 实测（ffmpeg 为对照，gadat100/102/110 三类首扇区全试过）：
            // 无时间戳的 MPEG-1 视频 PES 在载荷前还有 1 个 `0x0F` 头字节。
            // 不少它：ffmpeg 解出来的 ES 出现 2600+ 条 `ac-tex damaged / skipped MB`；
            // 跳过它：0 条告警、总帧数与 ffmpeg 一致。见 docs/110 §B。
            0x00 if pkt[i] == 0x0F => i += 1,
            _ => {}
        }
    }
    Some(i.min(pkt.len()))
}

/// MP2 帧头第 2 字节是否可能是合法候选（sync 续 3 位 `111` + layer `10`）。
///
/// 只用来区分「PES stuffing 的 0xFF」与「MP2 同步字的 0xFF」；真正校验交给
/// `oxideav-mp2` 的 `FrameHeader::parse_tolerant`。
fn is_mp2_sync_second_byte(b: u8) -> bool {
    b & 0xE6 == 0xE4
}

/// 音频 PES 包（`00 00 01 C0..DF`）里 MP2 基本流载荷的起始偏移（相对包首）。
///
/// MPEG-1 audio PES 的头与视频同一个形状（ISO/IEC 11172-1 §2.4.3.7）：
/// 6 字节包首之后是 `0xFF` stuffing、可选的 2 字节 STD buffer info
/// （高两位 `01`）、可选的 5/10 字节 PTS/DTS（高半字节 `0010`/`0011`）；
/// 之后直接是 MP2 帧（`FF FD ...`），没有视频那种无时间戳时的 `0x0F` 头字节。
///
/// 实测（docs/119）：
/// * `gadat100` 第 1 个音频包 `00 00 01 c0 07 ee | 40 20 | 21 00 03 09 59 | ff fd a0 00` → 13；
/// * `gadat101` 第 1 个音频包 `00 00 01 c0 07 fa | 21 00 03 7c dd | ff fd e2 00` → 11。
pub(crate) fn audio_pes_payload_offset(pkt: &[u8], mpeg2_system: bool) -> Option<usize> {
    if pkt.len() < 7 || pkt[0..3] != [0, 0, 1] || !(0xC0..=0xDF).contains(&pkt[3]) {
        return None;
    }
    if mpeg2_system && pkt.len() >= 9 && pkt[6] & 0xC0 == 0x80 {
        // MPEG-2 PES 形态（与视频同一个规则）：9 字节 + PES_header_data_length。
        let hdl = usize::from(pkt[8]);
        return Some((9 + hdl).min(pkt.len()));
    }
    let mut i = 6usize;
    // 跳过 `0xFF` stuffing —— 但**不能**把 MP2 同步字的首字节 `0xFF` 当 stuffing：
    // 没时间戳的音频 PES 在 6 字节包首之后直接就是 `FF FD/FE/FC/F4/F5`。
    // （视频载荷以 `00 00 01 B3` 开头没有这个歧义；音频有。）
    while i + 1 < pkt.len() && pkt[i] == 0xFF && !is_mp2_sync_second_byte(pkt[i + 1]) {
        i += 1;
    }
    if i < pkt.len() && pkt[i] & 0xC0 == 0x40 {
        i += 2; // STD_buffer_scale + STD_buffer_size
    }
    if i < pkt.len() {
        match pkt[i] & 0xF0 {
            0x20 => i += 5, // PTS
            0x30 => i += 10, // PTS + DTS
            _ => {}
        }
    }
    Some(i.min(pkt.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // 从真实 gadat100.pak（首扇区取反后）偏移 2060 读到的 32 字节：
    // 00 00 01 e0 07 ee 60 81 31 00 03 09 59 11 00 01 f1 e3 00 00 01 b3 ...
    // 6 字节包首 + 2 字节 buffer info + 10 字节 PTS/DTS = 18 → 正好是 00 00 01 b3。
    #[test]
    fn mpeg1_pes_with_buffer_info_and_pts_dts() {
        let pkt = [
            0x00, 0x00, 0x01, 0xe0, 0x07, 0xee, 0x60, 0x81, 0x31, 0x00, 0x03, 0x09, 0x59, 0x11,
            0x00, 0x01, 0xf1, 0xe3, 0x00, 0x00, 0x01, 0xb3,
        ];
        assert_eq!(video_pes_payload_offset(&pkt, false), Some(18));
        assert_eq!(&pkt[18..21], &[0x00, 0x00, 0x01]);
    }

    // gadat110（明文）偏移 30：6 字节包首 + 10 字节 PTS/DTS → 00 00 01 b3。
    #[test]
    fn mpeg1_pes_with_pts_dts_only() {
        let pkt = [
            0x00, 0x00, 0x01, 0xe0, 0x07, 0xdc, 0x31, 0x00, 0x03, 0x7c, 0xdd, 0x11, 0x00, 0x03,
            0x5f, 0x91, 0x00, 0x00, 0x01, 0xb3,
        ];
        assert_eq!(video_pes_payload_offset(&pkt, false), Some(16));
    }

    // gadat110 偏移 4096：无时间戳 → 6 字节包首 + 1 字节 0x0F 头后是 ES。
    #[test]
    fn mpeg1_pes_without_timestamps_has_the_0x0f_header_byte() {
        let pkt = [0x00, 0x00, 0x01, 0xe0, 0x07, 0xfa, 0x0f, 0x00, 0xcf, 0x80];
        assert_eq!(video_pes_payload_offset(&pkt, false), Some(7));
    }

    // 首字节 0x80..0xBF 的 MPEG-1 载荷不能被误判成 MPEG-2 PES 头。
    #[test]
    fn mpeg1_payload_beginning_with_0x80_is_not_mpeg2_header() {
        let pkt = [0x00, 0x00, 0x01, 0xe0, 0x00, 0x10, 0x80, 0x81, 0x90];
        assert_eq!(video_pes_payload_offset(&pkt, false), Some(6));
    }

    // MPEG-2 PES：6 + 3 + header_data_length。
    #[test]
    fn mpeg2_pes_skips_header_data_length() {
        let pkt = [
            0x00, 0x00, 0x01, 0xe0, 0x00, 0x10, 0x80, 0x80, 0x05, 1, 2, 3, 4, 5, 0xaa,
        ];
        assert_eq!(video_pes_payload_offset(&pkt, true), Some(14));
    }

    #[test]
    fn pack_sizes_are_mpeg1_twelve_and_mpeg2_with_stuffing() {
        let m1 = [0x00, 0x00, 0x01, 0xba, 0x21, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(element_size(&m1, 0xBA, false), ElementSize::Known(12));
        let mut m2 = [0u8; 16];
        m2[..5].copy_from_slice(&[0x00, 0x00, 0x01, 0xba, 0x44]);
        m2[13] = 2; // stuffing length 2
        assert_eq!(element_size(&m2, 0xBA, true), ElementSize::Known(16));
        assert_eq!(element_size(&m2[..10], 0xBA, true), ElementSize::Need(14));
    }

    #[test]
    fn pes_sizes_and_unbounded() {
        let p = [0x00, 0x00, 0x01, 0xe0, 0x07, 0xfa];
        assert_eq!(element_size(&p, 0xe0, false), ElementSize::Known(6 + 0x7fa));
        let p0 = [0x00, 0x00, 0x01, 0xe0, 0x00, 0x00];
        assert_eq!(element_size(&p0, 0xe0, false), ElementSize::Unbounded);
        let sys = [0x00, 0x00, 0x01, 0xbb, 0x00, 0x0c, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9];
        assert_eq!(element_size(&sys, 0xbb, false), ElementSize::Known(18));
    }

    // gadat100 第 1 个音频 PES（磁盘偏移 4108）：6 + 2 字节 STD buffer info + 5 字节 PTS
    // → 载荷从 13 开始，正好是 `FF FD A0 00`（MPEG-1 Layer II、无 CRC、192 kbit/s、44.1 kHz、立体声）。
    #[test]
    fn mpeg1_audio_pes_with_buffer_info_and_pts_starts_at_the_mp2_syncword() {
        let pkt = [
            0x00, 0x00, 0x01, 0xc0, 0x07, 0xee, 0x40, 0x20, 0x21, 0x00, 0x03, 0x09, 0x59, 0xff,
            0xfd, 0xa0, 0x00, 0x33, 0x33, 0x33, 0x55, 0x66,
        ];
        assert_eq!(audio_pes_payload_offset(&pkt, false), Some(13));
        assert_eq!(&pkt[13..17], &[0xFF, 0xFD, 0xA0, 0x00]);
    }

    // gadat101 第 1 个音频 PES（偏移 2048）：6 字节包首 + 5 字节 PTS，没有 buffer info → 11。
    #[test]
    fn mpeg1_audio_pes_with_pts_only_starts_at_the_mp2_syncword() {
        let pkt = [
            0x00, 0x00, 0x01, 0xc0, 0x07, 0xfa, 0x21, 0x00, 0x03, 0x7c, 0xdd, 0xff, 0xfd, 0xe2,
            0x00, 0x55, 0x55, 0x66, 0x88, 0x99, 0x88, 0x88,
        ];
        assert_eq!(audio_pes_payload_offset(&pkt, false), Some(11));
        assert_eq!(&pkt[11..15], &[0xFF, 0xFD, 0xE2, 0x00]);
    }

    // 没时间戳的音频 PES：`FF FD ...` 紧跟在 6 字节包首后。同步字的 0xFF 不能被当成 stuffing 吃掉。
    #[test]
    fn audio_pes_without_timestamp_keeps_the_leading_0xff_of_the_syncword() {
        let pkt = [0x00, 0x00, 0x01, 0xc0, 0x00, 0x10, 0xff, 0xfd, 0xa0, 0x00, 0x33];
        assert_eq!(audio_pes_payload_offset(&pkt, false), Some(6));
        // 1 个 0xFF stuffing 之后才是同步字。
        let stuffed = [0x00, 0x00, 0x01, 0xc0, 0x00, 0x11, 0xff, 0xff, 0xfd, 0xa0, 0x00];
        assert_eq!(audio_pes_payload_offset(&stuffed, false), Some(7));
        // stuffing + STD buffer info（01…）之后是同步字。
        let std = [0x00, 0x00, 0x01, 0xc0, 0x00, 0x12, 0xff, 0x40, 0x20, 0xff, 0xfd, 0xa0];
        assert_eq!(audio_pes_payload_offset(&std, false), Some(9));
    }

    // MPEG-2 PES 形态（外层是 MPEG-2 pack 且首字节高两位 10）：9 字节 + header_data_length。
    #[test]
    fn mpeg2_audio_pes_skips_header_data_length() {
        let pkt = [
            0x00, 0x00, 0x01, 0xc0, 0x00, 0x10, 0x80, 0x80, 0x05, 1, 2, 3, 4, 5, 0xff, 0xfd,
            0xa0, 0x00,
        ];
        assert_eq!(audio_pes_payload_offset(&pkt, true), Some(14));
        // 不是音频 stream id 的包必须拒绝（不会误吃视频/私有流）。
        let video = [0x00, 0x00, 0x01, 0xe0, 0x00, 0x10, 0x80, 0x80, 0x00];
        assert_eq!(audio_pes_payload_offset(&video, true), None);
    }

    #[test]
    fn finds_start_codes() {
        let b = [9, 8, 0, 0, 1, 0xba, 0, 0, 1, 0xb3, 0, 0, 1, 0xe0];
        assert_eq!(find_start_code(&b, 0), Some(2));
        // 从 4 起扫：跳过 0xB3（视频起始码，不是系统层），第一个 PS 层起始码是 10 处的 0xE0。
        assert_eq!(find_program_start_code(&b, 4), Some(10));
    }
}
