//! 影片音轨解码：MPEG-1 Program Stream 的音频 PES（`0xC0..0xDF`）→ MP2 → PCM。
//!
//! # 链路（docs/119）
//!
//! ```text
//! gadat1xx.pak（PS）─ 首扇区归一化 ─▶ PS 元素 ─ 0xC0..DF ─▶ PES 头（STD buffer / PTS）
//!     → MP2 基本流（跨 PES 的帧在 es 缓冲里拼接）
//!     → oxideav-mp2::frame::decode_frame_with（纯 Rust，MIT，MPEG-1/2 LSF Layer II）
//!     → 1152 采样/声道/帧的 f64 PCM → i16 交错 PCM（L R L R …）
//! ```
//!
//! 为什么单独一个 [`MovieAudioDecoder`] 而不是塞进 `MovieDecoder`：
//! * 视频要 `next_frame()` 一帧一帧拉（重、有参考帧重排），音频每帧只有 1152 采样，
//!   两者节拍不同（24192 采样/秒 vs 24000/30000/1001 帧/秒）。`MoviePlayer` 按**墙钟**
//!   取音频（`elapsed_ms × rate`），独立解码器不需要为音频而多解视频帧；
//! * 音频解码失败（坏帧/没有音轨）绝不能让视频失败 —— 单独一个 `Option` 即可降级静音；
//! * 只读流式：PS 窗口与 MP2 ES 缓冲都是常数级；不整部解码进内存。
//!
//! 解码器全部来自现成库 `oxideav-mp2 = 0.0.12`（与视频的 `oxideav-mpeg12video` 同族）：
//! 本文件只做 PES→ES 的拼接（`ps::audio_pes_payload_offset`）与 f64→i16 的量化。

use std::io::Read;

use oxideav_mp2::frame::{decode_frame_with, FrameDecodeState};
use oxideav_mp2::header::{find_sync, FrameHeader};

use crate::ps::{audio_pes_payload_offset, element_size, find_program_start_code, find_start_code, ElementSize};
use crate::{MovieError, READ_CHUNK, SECTOR};

/// 影片音轨参数（来自 MP2 帧头，**不是**代码里的常量）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioInfo {
    /// 采样率（Hz；实测 44100）。
    pub sample_rate: u32,
    /// 声道数（实测 2 = 立体声）。
    pub channels: u16,
}

/// 一帧解码后的 MP2 PCM（每声道 1152 采样，交错 i16）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieAudioFrame {
    /// 采样率（Hz）。
    pub sample_rate: u32,
    /// 声道数。
    pub channels: u16,
    /// 每声道采样数（MPEG Layer II 固定 1152）。
    pub frames: u32,
    /// 解码出的帧序号（从 0 开始，按解码顺序）。
    pub index: u64,
    /// 交错 16-bit PCM：`L0 R0 L1 R1 …`，长度 = `frames * channels`，满幅 i16。
    pub pcm: Vec<i16>,
}

impl MovieAudioFrame {
    /// 采样帧（每声道采样）数，即 `pcm.len() / channels`。
    pub fn sample_frames(&self) -> usize {
        if self.channels == 0 {
            0
        } else {
            self.pcm.len() / usize::from(self.channels)
        }
    }

    /// 本帧时长（毫秒）。
    pub fn duration_ms(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            1000.0 * self.frames as f64 / f64::from(self.sample_rate)
        }
    }
}

/// 音频解复用/解码统计（诊断/测试用）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AudioStats {
    /// 被喂进 MP2 ES 缓冲的音频 PES 包数。
    pub packets: u64,
    /// 喂进 MP2 ES 缓冲的载荷字节数。
    pub bytes: u64,
    /// 解出的 MP2 帧数（含用静音顶替的坏帧，见 [`AudioStats::concealed`]）。
    pub frames: u64,
    /// 在 ES 里为重新同步而丢弃的字节数。
    pub discarded_bytes: u64,
    /// 解码器报错、用「等长静音帧」顶替的帧数（**不压缩时间轴**）。
    ///
    /// gadat100 的音轨里有坏帧（ffmpeg 同样把它们当坏帧、输出静音）：
    /// 库里没有 conceal 接口，这里用等长静音占住这段时间，后续好帧仍落在正确的时间点。
    pub concealed: u64,
}

/// 影片音轨解码器：`R` 通常是第二个 `BufReader<File>`（与视频解码器各读各的文件句柄）。
///
/// 只消费音频 PES（`0xC0..0xDF`），视频/私有流元素只做长度跳过。
pub struct MovieAudioDecoder<R: Read> {
    reader: R,
    /// 尚未消费的 PS 字节；`buf[start..]` 是当前游标。
    buf: Vec<u8>,
    start: usize,
    eof: bool,
    saw_end: bool,
    /// 不再向解码器要更多 ES（PS 已到 End / EOF）。
    es_done: bool,
    /// 已对调用方返回过 `None`。
    exhausted: bool,
    mpeg2_system: bool,
    /// 待解的 MP2 基本流字节（跨 PES 的帧在这里拼接）。
    es: Vec<u8>,
    es_start: usize,
    state: FrameDecodeState,
    info: Option<AudioInfo>,
    frames: u64,
    stats: AudioStats,
}

impl<R: Read> MovieAudioDecoder<R> {
    /// 打开一条 MPEG-PS 影片字节流（只取音轨）。
    ///
    /// 首扇区归一化规则与 `MovieDecoder::new` 完全相同（明文 / 取反 / 特殊头丢弃）。
    pub fn new(mut reader: R) -> Result<Self, MovieError> {
        let mut first = Vec::with_capacity(SECTOR);
        reader.by_ref().take(SECTOR as u64).read_to_end(&mut first)?;
        let buf = crate::normalize_first_sector(first)?;
        Ok(Self {
            reader,
            buf,
            start: 0,
            eof: false,
            saw_end: false,
            es_done: false,
            exhausted: false,
            mpeg2_system: false,
            es: Vec::new(),
            es_start: 0,
            state: FrameDecodeState::new(),
            info: None,
            frames: 0,
            stats: AudioStats::default(),
        })
    }

    /// 音轨参数（解出第一帧后才有值）。
    pub fn info(&self) -> Option<AudioInfo> {
        self.info
    }

    /// 已解出的 MP2 帧数。
    pub fn frames_decoded(&self) -> u64 {
        self.frames
    }

    /// 解复用/解码统计。
    pub fn stats(&self) -> AudioStats {
        self.stats
    }

    /// 下一帧 PCM。`Ok(None)` = 音轨结束（没有音频流也是 `None`，不报错）。
    pub fn next_frame(&mut self) -> Result<Option<MovieAudioFrame>, MovieError> {
        loop {
            if self.exhausted {
                return Ok(None);
            }
            if let Some(frame) = self.try_decode()? {
                return Ok(Some(frame));
            }
            if self.es_done {
                // 收尾：ES 里不够一帧的尾巴丢弃并如实计数。
                if self.es.len() > self.es_start {
                    self.stats.discarded_bytes += (self.es.len() - self.es_start) as u64;
                    self.es_start = self.es.len();
                }
                self.exhausted = true;
                return Ok(None);
            }
            let progressed = self.pump_available()?;
            if self.saw_end || (self.eof && !progressed) {
                self.es_done = true;
            }
            if !progressed && self.eof && !self.saw_end {
                // eof 且没解析出新元素：剩余缓冲清掉，下一轮收尾。
                if self.start < self.buf.len() {
                    self.stats.discarded_bytes += (self.buf.len() - self.start) as u64;
                }
                self.buf.clear();
                self.start = 0;
                self.saw_end = true;
                self.es_done = true;
            }
        }
    }

    /// 从 ES 缓冲里尝试解一帧；数据不够/没有同步时返回 `None`（等 pump 再喂）。
    fn try_decode(&mut self) -> Result<Option<MovieAudioFrame>, MovieError> {
        loop {
            let avail = self.es.len() - self.es_start;
            if avail < 4 {
                self.compact_es();
                return Ok(None);
            }
            // 1) 找 12-bit 同步字（oxideav-mp2 的 find_sync）；之前的垃圾字节丢弃。
            match find_sync(&self.es[self.es_start..]) {
                None => {
                    // 保留最后 1 个字节（可能是 0xFF 同步字首字节）。
                    let keep = 1.min(avail);
                    let drop = avail - keep;
                    self.es_start += drop;
                    self.stats.discarded_bytes += drop as u64;
                    self.compact_es();
                    return Ok(None);
                }
                Some(rel) if rel > 0 => {
                    self.es_start += rel;
                    self.stats.discarded_bytes += rel as u64;
                    continue;
                }
                Some(_) => {}
            }
            // 2) 解析帧头（库做 §2.4.2.3 合法性校验）；不合法就跳过 1 字节重找同步。
            let header = match FrameHeader::parse_tolerant(&self.es[self.es_start..]) {
                Ok(h) => h,
                Err(_) => {
                    self.es_start += 1;
                    self.stats.discarded_bytes += 1;
                    continue;
                }
            };
            let size = header.frame_size_bytes();
            if avail < size {
                // 帧还没收齐（可能跨 PES / 跨 read 块）：等更多 ES。
                self.compact_es();
                return Ok(None);
            }
            // 3) 用库解一帧（带跨帧的 polyphase 滤波器状态，保持连续）。
            let result = decode_frame_with(&self.es[self.es_start..self.es_start + size], &mut self.state);
            match result {
                Ok(decoded) => {
                    let channels = decoded.pcm.len();
                    let frames = decoded.pcm.first().map(Vec::len).unwrap_or(0);
                    let mut pcm = Vec::with_capacity(frames * channels);
                    for n in 0..frames {
                        for ch in 0..channels {
                            let s = decoded.pcm[ch].get(n).copied().unwrap_or(0.0);
                            pcm.push(f64_to_i16(s));
                        }
                    }
                    let info = AudioInfo {
                        sample_rate: header.sample_rate,
                        channels: channels as u16,
                    };
                    if self.info != Some(info) {
                        self.info = Some(info);
                    }
                    let frame = MovieAudioFrame {
                        sample_rate: header.sample_rate,
                        channels: channels as u16,
                        frames: frames as u32,
                        index: self.frames,
                        pcm,
                    };
                    self.es_start += size;
                    self.frames += 1;
                    self.stats.frames += 1;
                    self.compact_es();
                    return Ok(Some(frame));
                }
                Err(_e) => {
                    // 坏帧：库拒绝（实测 gadat100 有这类帧，ffmpeg 也当坏帧输出静音）。
                    // **不丢帧、不重同步压缩时间轴**：输出一帧等长静音顶替，游标仍前进
                    // 一个帧长，后面的好帧落在原来的时间点（与 ffmpeg 的静音位置逐帧一致）。
                    self.stats.concealed += 1;
                    let channels = header.channels();
                    let frames = header.samples_per_channel();
                    let info = AudioInfo {
                        sample_rate: header.sample_rate,
                        channels: channels as u16,
                    };
                    if self.info.is_none() {
                        self.info = Some(info);
                    }
                    let frame = MovieAudioFrame {
                        sample_rate: header.sample_rate,
                        channels: channels as u16,
                        frames: frames as u32,
                        index: self.frames,
                        pcm: vec![0i16; frames * channels],
                    };
                    self.es_start += size;
                    self.frames += 1;
                    self.stats.frames += 1;
                    self.compact_es();
                    return Ok(Some(frame));
                }
            }
        }
    }

    /// ES 缓冲压缩：只在游标很大时搬一次，保持常数级内存。
    fn compact_es(&mut self) {
        if self.es_start == self.es.len() {
            self.es.clear();
            self.es_start = 0;
        } else if self.es_start >= 64 * 1024 {
            self.es.drain(..self.es_start);
            self.es_start = 0;
        }
    }

    /// 从 reader 再读一块；返回是否读到了字节（文件结束返回 `false` 并置 `eof`）。
    fn fill_more(&mut self) -> Result<bool, MovieError> {
        if self.eof {
            return Ok(false);
        }
        if self.start > 0 {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        let mut tmp = [0u8; READ_CHUNK];
        let n = self.reader.read(&mut tmp)?;
        if n == 0 {
            self.eof = true;
            return Ok(false);
        }
        self.buf.extend_from_slice(&tmp[..n]);
        Ok(true)
    }

    /// 解析缓冲里所有能完整解析的 PS 元素：音频 PES 载荷进 `es`，其它只按长度跳过。
    ///
    /// 与 `MovieDecoder::pump_available` 同一套 PS 定界规则（`element_size` 等）。
    fn pump_available(&mut self) -> Result<bool, MovieError> {
        let mut progressed = false;
        loop {
            if self.saw_end {
                return Ok(progressed);
            }
            if self.start >= self.buf.len() {
                self.buf.clear();
                self.start = 0;
                if self.eof {
                    return Ok(progressed);
                }
                if self.fill_more()? {
                    continue;
                }
                return Ok(progressed);
            }
            if self.start > 1 << 20 {
                self.buf.drain(..self.start);
                self.start = 0;
            }
            let avail = self.buf.len() - self.start;
            let at_prefix = avail >= 3
                && self.buf[self.start] == 0
                && self.buf[self.start + 1] == 0
                && self.buf[self.start + 2] == 1;
            if !at_prefix {
                if let Some(rel) = find_start_code(&self.buf, self.start + 1) {
                    self.stats.discarded_bytes += (rel - self.start) as u64;
                    self.start = rel;
                    progressed = true;
                    continue;
                }
                let keep = self.buf.len().saturating_sub(2).max(self.start + 1);
                if keep > self.start {
                    self.stats.discarded_bytes += (keep - self.start) as u64;
                    self.start = keep.min(self.buf.len());
                    progressed = true;
                }
                if self.eof {
                    return Ok(progressed);
                }
                if self.fill_more()? {
                    continue;
                }
                return Ok(progressed);
            }
            if avail < 4 {
                if self.eof {
                    return Ok(progressed);
                }
                if self.fill_more()? {
                    continue;
                }
                continue;
            }
            let code = self.buf[self.start + 3];
            let need = match element_size(&self.buf[self.start..], code, self.mpeg2_system) {
                ElementSize::Need(n) => {
                    if avail < n {
                        if self.eof {
                            self.stats.discarded_bytes += avail as u64;
                            self.start = self.buf.len();
                            return Ok(progressed);
                        }
                        if self.fill_more()? {
                            continue;
                        }
                        return Ok(progressed);
                    }
                    self.start += 4;
                    progressed = true;
                    continue;
                }
                ElementSize::Unbounded => match find_program_start_code(&self.buf, self.start + 6) {
                    Some(rel) => rel - self.start,
                    None => {
                        if !self.eof {
                            if self.fill_more()? {
                                continue;
                            }
                            continue;
                        }
                        avail
                    }
                },
                ElementSize::Known(total) => total,
            };
            if avail < need {
                if self.eof {
                    // EOF 截断的最后一个包：按现有字节处理。
                    self.process_element(code, avail);
                    self.start = self.buf.len();
                    progressed = true;
                    continue;
                }
                if self.fill_more()? {
                    continue;
                }
                continue;
            }
            self.process_element(code, need);
            self.start += need;
            progressed = true;
        }
    }

    /// 处理一个完整（或 EOF 截断）的 PS 元素。
    fn process_element(&mut self, code: u8, len: usize) {
        match code {
            0xBA => {
                if len >= 5 {
                    let b4 = self.buf[self.start + 4];
                    if b4 & 0xC0 == 0x40 {
                        self.mpeg2_system = true;
                    }
                }
            }
            0xB9 => {
                self.saw_end = true;
            }
            0xC0..=0xDF => {
                let len = len.min(self.buf.len() - self.start);
                let pkt = &self.buf[self.start..self.start + len];
                if let Some(off) = audio_pes_payload_offset(pkt, self.mpeg2_system) {
                    if off < len {
                        self.es.extend_from_slice(&pkt[off..]);
                        self.stats.packets += 1;
                        self.stats.bytes += (len - off) as u64;
                    }
                } else {
                    self.stats.discarded_bytes += len as u64;
                }
            }
            _ => {}
        }
    }
}

/// 库输出的 f64 样本（标称 `[-1.0, +1.0]`）→ i16（满幅 32768，四舍五入，截幅）。
///
/// 与 ffmpeg `s16` 输出的换算一致（`av_clip_int16(lrintf(s * 32768.0))`），
/// 仅保留 1 LSB 以内的舍入差；NaN/Inf 归零。
fn f64_to_i16(s: f64) -> i16 {
    if !s.is_finite() {
        return 0;
    }
    (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f64_to_i16_is_full_scale_rounded_and_clamped() {
        assert_eq!(f64_to_i16(0.0), 0);
        assert_eq!(f64_to_i16(1.0), 32767, "+1.0 截到 i16::MAX");
        assert_eq!(f64_to_i16(-1.0), -32768);
        assert_eq!(f64_to_i16(0.5), 16384);
        assert_eq!(f64_to_i16(-0.5), -16384);
        assert_eq!(f64_to_i16(0.25 / 32768.0), 0, "不足半 LSB 舍入到 0");
        assert_eq!(f64_to_i16(1.5 / 32768.0), 2, "0.5 LSB 以上进位");
        assert_eq!(f64_to_i16(2.0), 32767);
        assert_eq!(f64_to_i16(-2.0), -32768);
        assert_eq!(f64_to_i16(f64::NAN), 0);
        assert_eq!(f64_to_i16(f64::INFINITY), 0);
    }

    #[test]
    fn audio_frame_duration_and_sample_frames() {
        let f = MovieAudioFrame {
            sample_rate: 44100,
            channels: 2,
            frames: 1152,
            index: 0,
            pcm: vec![0; 1152 * 2],
        };
        assert_eq!(f.sample_frames(), 1152);
        assert!((f.duration_ms() - 1000.0 * 1152.0 / 44100.0).abs() < 1e-9);
        let mono = MovieAudioFrame {
            sample_rate: 0,
            channels: 0,
            frames: 0,
            index: 0,
            pcm: Vec::new(),
        };
        assert_eq!(mono.sample_frames(), 0);
        assert_eq!(mono.duration_ms(), 0.0);
    }

    /// 空流（只有几个 pack 头、没有音频 PES）：必须 Ok(None)，不是 Err、不是 panic。
    #[test]
    fn stream_without_audio_frames_decodes_to_none() {
        // 不足一个扇区的全零：不是可识别 MPEG-PS → Decode 错。
        let short: Vec<u8> = std::iter::repeat_n(0u8, 16).collect();
        let err = MovieAudioDecoder::new(std::io::Cursor::new(short)).err();
        assert!(err.is_some(), "首扇区不足 2048 字节且无 pack 起始码 → Decode 错");
        // C 类（2048 字节全零）首扇区被丢弃 → 没有音频帧，Ok(None)。
        let zeros: Vec<u8> = std::iter::repeat_n(0u8, 2048).collect();
        let mut dec = MovieAudioDecoder::new(std::io::Cursor::new(zeros)).unwrap();
        assert_eq!(dec.next_frame().unwrap(), None);
        assert_eq!(dec.info(), None);
        assert_eq!(dec.frames_decoded(), 0);
        // 合法的 MPEG-1 pack header + program end：0 帧。
        let mut ps = vec![0u8; 12];
        ps[..4].copy_from_slice(&[0, 0, 1, 0xBA]);
        ps[4] = 0x21;
        ps.extend_from_slice(&[0, 0, 1, 0xB9]);
        let mut dec = MovieAudioDecoder::new(std::io::Cursor::new(ps)).unwrap();
        assert_eq!(dec.next_frame().unwrap(), None);
        assert_eq!(dec.info(), None);
        assert_eq!(dec.frames_decoded(), 0);
    }
}
