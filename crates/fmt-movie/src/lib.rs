//! `fmt-movie` —— 把游戏里的 `gadat1xx.pak`（MPEG-1 Program Stream）解成 RGBA 帧。
//!
//! # 为什么是这个形态（docs/110）
//!
//! * 影片文件是 `D:\ga\Dat\gadat1xx.pak`，内容是 **MPEG-1 Program Stream**：
//!   第 0 扇区有三种变体（明文 / 按字节取反 / 特殊头），第 1 扇区起是明文 MPEG-PS。
//!   本 crate 的 [`MovieDecoder::new`] 按同样的分类规则做首扇区归一化。
//! * 视频解码全部由纯 Rust 的 [`oxideav_mpeg12video`](https://crates.io/crates/oxideav-mpeg12video)
//!   （MIT）完成，**编译进二进制**；不调用 `ffmpeg.exe`、不链接系统 ffmpeg、
//!   不 spawn 任何子进程。
//! * 解复用（MPEG-PS → 视频 ES）是本 crate 自己的极小子集 `ps`。
//! * 音轨（MP2，音频 PES `0xC0..0xDF`）由 [`MovieAudioDecoder`] 单独解：同样编译进
//!   二进制的纯 Rust `oxideav-mp2 = 0.0.12`（MIT，跨平台）→ 交错 i16 PCM；
//!   `MoviePlayer` 按墙钟（`elapsed_ms × sample_rate`）把 PCM 交给播放输出（docs/119）。
//!
//! # 接口
//!
//! ```no_run
//! use std::fs::File;
//! use std::io::BufReader;
//! use fmt_movie::MovieDecoder;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let f = BufReader::new(File::open(r"D:\ga\Dat\gadat110.pak")?);
//! let mut dec = MovieDecoder::new(f)?;
//! while let Some(frame) = dec.next_frame()? {
//!     let _ = (frame.width, frame.height, frame.index, frame.rgba.len());
//! }
//! if let Some(info) = dec.info() {
//!     println!("{}x{} @ {}/{} fps", info.width, info.height, info.fps_num, info.fps_den);
//! }
//! # Ok(()) }
//! ```
//!
//! 流式：`next_frame()` 只在需要时从 reader 读 32 KiB，并只保留未消费的 PS 窗口；
//! 解码器自身按「一帧 + 两个参考帧」有界（`SequenceDecoder` 的文档）。
//! 不整部解到内存（145 MB 的 `gadat132` 也只是一帧一帧吐）。

use std::io::Read;

use oxideav_mpeg12video::sequence_extension::ChromaFormat;
use oxideav_mpeg12video::{DecodedFrame, SequenceDecoder};

mod audio;
mod player;
mod ps;

pub use audio::{AudioInfo, AudioStats, MovieAudioDecoder, MovieAudioFrame};
pub use player::{AudioState, MoviePlayer, AUDIO_LEAD_SAMPLES};

/// 从 reader 一次读取的块大小。
const READ_CHUNK: usize = 32 * 1024;
/// 一个扇区的大小（`gadat1xx.pak` 的扇区网格）。
const SECTOR: usize = 2048;

/// 影片流参数（来自 MPEG-1 video sequence header，由解码器给出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovieInfo {
    /// 可见画面宽（像素），实际影片是 640。
    pub width: u32,
    /// 可见画面高（像素），实际影片是 480。
    pub height: u32,
    /// 帧率分子（例如 24 或 30000）。
    pub fps_num: u32,
    /// 帧率分母（例如 1 或 1001）。
    pub fps_den: u32,
}

impl MovieInfo {
    /// 帧率（帧/秒）。
    pub fn fps(&self) -> f64 {
        if self.fps_den == 0 {
            0.0
        } else {
            f64::from(self.fps_num) / f64::from(self.fps_den)
        }
    }

    /// 一帧的展示时长（毫秒）。
    pub fn frame_ms(&self) -> f64 {
        if self.fps_num == 0 {
            0.0
        } else {
            1000.0 * f64::from(self.fps_den) / f64::from(self.fps_num)
        }
    }
}

/// 一帧解码结果（RGBA8，行优先，无行尾填充，长度 = `width * height * 4`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovieFrame {
    /// 宽（像素）。
    pub width: u32,
    /// 高（像素）。
    pub height: u32,
    /// RGBA8 像素。
    pub rgba: Vec<u8>,
    /// 展示序号（按显示顺序，从 0 开始）。
    pub index: u64,
    /// `temporal_reference`（§6.3.10；诊断用）。
    pub temporal_reference: u16,
}

/// 解码错误。
#[derive(Debug)]
pub enum MovieError {
    /// 读文件失败。
    Io(std::io::Error),
    /// 数据不是可播放的 MPEG-1 流 / 解码器报错。
    Decode(String),
}

impl std::fmt::Display for MovieError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MovieError::Io(e) => write!(f, "读取影片失败：{e}"),
            MovieError::Decode(s) => write!(f, "影片解码失败：{s}"),
        }
    }
}

impl std::error::Error for MovieError {}

impl From<std::io::Error> for MovieError {
    fn from(e: std::io::Error) -> Self {
        MovieError::Io(e)
    }
}

/// 解复用统计（诊断/测试用）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MovieStats {
    /// 视频 PES 包数（喂给视频解码器的）。
    pub video_packets: u64,
    /// 音频 PES 包数（`0xC0..0xDF`）。视频解码器只计数、丢弃载荷；
    /// 真正取音频 PCM 用 [`MovieAudioDecoder`]（或 `MoviePlayer` 的音频时钟）。
    pub audio_packets: u64,
    /// 因对齐/未知起始码被丢弃的字节数。
    pub discarded_bytes: u64,
    /// 解码器自行 conceal 的坏帧数。
    pub concealed: u64,
    /// 解码器在 conceal 模式下丢弃的帧数。
    pub skipped: u64,
}

/// 影片解码器：`R` 通常是 `BufReader<File>`。
pub struct MovieDecoder<R: Read> {
    reader: R,
    /// 尚未消费的 PS 字节；`buf[start..]` 是当前游标。
    buf: Vec<u8>,
    start: usize,
    /// reader 已到 EOF。
    eof: bool,
    /// 见到 MPEG Program End（`00 00 01 B9`）或已无数据可喂。
    saw_end: bool,
    /// 已对视频解码器调用 `finish()`。
    es_finished: bool,
    /// 是否能继续向解码器要数据；`false` = 最后一次 `next_frame()` 已返回 `None`。
    exhausted: bool,
    seq: SequenceDecoder,
    info: Option<MovieInfo>,
    mpeg2_system: bool,
    frames: u64,
    stats: MovieStats,
}

impl<R: Read> MovieDecoder<R> {
    /// 打开一条 MPEG-PS 影片字节流。
    ///
    /// 会先读前 2048 字节（1 个扇区）并按原版 `CDShow::CamouflageFile`
    /// （`0x62081E90`）恢复被 XOR 伪装的 `.pak`：
    ///
    /// | 形态 | 判据 | 处理 |
    /// |---|---|---|
    /// | A 明文 | 头 4 字节 = `00 00 01 BA` | 原样 |
    /// | 伪装 `.pak`（旧称 B/C 类） | 前 1024 字节与 `+0x400` 的 1024 字节 XOR 后 = `00 00 01 BA` | 对该扇区做同一 XOR |
    /// | 兜底：B 取反 / C 丢扇区 | 仅当上面的 XOR 不成立（合成夹具/非伪装数据） | 保持旧规则 |
    ///
    /// 这是只读的：不改磁盘上的任何字节。
    pub fn new(mut reader: R) -> Result<Self, MovieError> {
        let mut first = Vec::with_capacity(SECTOR);
        reader
            .by_ref()
            .take(SECTOR as u64)
            .read_to_end(&mut first)?;
        let buf = normalize_first_sector(first)?;
        Ok(Self {
            reader,
            buf,
            start: 0,
            eof: false,
            saw_end: false,
            es_finished: false,
            exhausted: false,
            seq: SequenceDecoder::with_concealment(),
            info: None,
            mpeg2_system: false,
            frames: 0,
            stats: MovieStats::default(),
        })
    }

    /// 影片参数（第一帧解出后才有值；实际在第一帧之前解析到 sequence header 时也会有）。
    pub fn info(&self) -> Option<MovieInfo> {
        self.info
    }

    /// 已解出的帧数。
    pub fn frames_decoded(&self) -> u64 {
        self.frames
    }

    /// 解复用/解码统计。
    pub fn stats(&self) -> MovieStats {
        let mut s = self.stats;
        s.concealed = self.seq.concealed() as u64;
        s.skipped = self.seq.skipped() as u64;
        s
    }

    /// 下一帧（按显示顺序）。`Ok(None)` = 影片结束。
    ///
    /// 流式：内部按需从 reader 读入并解析 PS 元素；只把视频 ES 载荷 push 给
    /// MPEG-1 解码器。
    pub fn next_frame(&mut self) -> Result<Option<MovieFrame>, MovieError> {
        loop {
            if self.exhausted {
                return Ok(None);
            }
            match self.seq.next_frame() {
                Ok(Some(decoded)) => {
                    let frame = convert_frame(&decoded, self.frames);
                    let w = frame.width;
                    let h = frame.height;
                    if self.info.is_none()
                        || self
                            .info
                            .map(|i| i.width != w || i.height != h)
                            .unwrap_or(false)
                    {
                        let (num, den) = self.seq.frame_rate().unwrap_or((0, 0));
                        self.info = Some(MovieInfo {
                            width: w,
                            height: h,
                            fps_num: num,
                            fps_den: den,
                        });
                    }
                    self.frames += 1;
                    return Ok(Some(frame));
                }
                Ok(None) => {}
                Err(e) => {
                    return Err(MovieError::Decode(format!("{e:?}")));
                }
            }
            if self.es_finished {
                // 已经 finish 且解码器也说没有了 ⇒ 流真的结束
                self.exhausted = true;
                return Ok(None);
            }
            // 向解码器喂更多数据
            let progressed = self.pump_available()?;
            if self.saw_end || (self.eof && !progressed) {
                // 把所有该喂的都喂完后收尾（release 最后缓存的 anchor）
                self.seq.finish();
                self.es_finished = true;
            }
            if !progressed && self.eof && !self.saw_end {
                // eof 且没解析出任何新元素：把剩余缓冲清掉，下一轮 finish
                if self.start < self.buf.len() {
                    self.stats.discarded_bytes += (self.buf.len() - self.start) as u64;
                }
                self.start = self.buf.len();
                self.buf.clear();
                self.start = 0;
                self.saw_end = true;
            }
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

    /// 解析缓冲里所有能完整解析的 PS 元素，把视频 ES 载荷 push 给解码器。
    ///
    /// 返回这次调用是否取得了进展（解析了至少一个完整元素或推进了扫描位置）。
    fn pump_available(&mut self) -> Result<bool, MovieError> {
        use ps::{element_size, find_program_start_code, find_start_code, ElementSize};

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
            // 要求游标处是 00 00 01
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
                // 保留最后 2 个字节（可能是被拆开的起始码前缀）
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
                            // 文件截在半个头部里：没有可解析的了
                            self.stats.discarded_bytes += avail as u64;
                            self.start = self.buf.len();
                            return Ok(progressed);
                        }
                        if self.fill_more()? {
                            continue;
                        }
                        return Ok(progressed);
                    }
                    // 已经够了（理论上不会到这里）—— 重新按 Unbounded 处理不合理，直接跳 4
                    self.start += 4;
                    progressed = true;
                    continue;
                }
                ElementSize::Unbounded => {
                    match find_program_start_code(&self.buf, self.start + 6) {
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
                    }
                }
                ElementSize::Known(total) => total,
            };
            // 包未收齐
            if avail < need {
                if self.eof {
                    // EOF 截断的最后一个包：按现有字节处理（能解多少算多少）
                    self.process_element(code, avail)?;
                    self.start = self.buf.len();
                    progressed = true;
                    continue;
                }
                if self.fill_more()? {
                    continue;
                }
                continue;
            }
            self.process_element(code, need)?;
            self.start += need;
            progressed = true;
        }
    }

    /// 处理一个完整（或 EOF 截断）的 PS 元素。
    fn process_element(&mut self, code: u8, len: usize) -> Result<(), MovieError> {
        use ps::video_pes_payload_offset;
        match code {
            0xBA => {
                // 记录系统层版本：MPEG-1 pack header 首字节高四位 0010，MPEG-2 为 01xx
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
                self.stats.audio_packets += 1;
            }
            0xE0..=0xEF => {
                let pkt = &self.buf[self.start..self.start + len];
                if let Some(off) = video_pes_payload_offset(pkt, self.mpeg2_system) {
                    if off < len {
                        self.seq.push(&pkt[off..]);
                        self.stats.video_packets += 1;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// 首扇区归一化（视频/音频解码器共用；docs/110 §A，docs/121 更正）：
///
/// | 形态 | 判据 | 处理 |
/// |---|---|---|
/// | A 明文 | 头 4 字节 = `00 00 01 BA` | 原样 |
/// | 伪装 `.pak`（旧 B/C） | 前 1024 字节 XOR `+0x400` 的 1024 字节后是 pack 头 | 只做这个 XOR（原版 `CamouflageFile` 的恢复方向） |
/// | 兜底 B 取反 | 头 4 字节取反 = pack | 首 2048 字节逐字节 `^ 0xFF` |
/// | 兜底 C 丢扇区 | 以上都不是且至少有 2048 字节 | 丢弃首扇区（返回空缓冲） |
///
/// 不足一个扇区又无法识别 ⇒ `Decode` 错（不静默空播）。
pub(crate) fn normalize_first_sector(mut first: Vec<u8>) -> Result<Vec<u8>, MovieError> {
    if first.starts_with(&[0x00, 0x00, 0x01, 0xBA]) {
        Ok(first)
    } else if first.len() >= SECTOR && decamouflage_first_sector(&mut first) {
        // 原版 `CDShow::CamouflageFile`（0x62081E90）：
        //   v11 = &buf[0x400]（跳过前面连续为 0 的 dword）；前 256 个 dword 与 v11 起的
        //   256 个 dword 逐字节 XOR；这里只保留本仓真档用到的 key 起点 0x400。
        // B/C 两类的“伪首扇区”其实是同一层 XOR：解开后 0x000 就是 pack header，
        // 首扇区里的第一段 MPEG 视频（含 sequence header / GOP / I 帧）也能解出来。
        Ok(first)
    } else if first.len() >= 4 && is_inverted_pack(&first[..4]) {
        // 兜底：合成夹具/非伪装数据仍按旧 B 类规则处理。
        for b in &mut first {
            *b = !*b;
        }
        Ok(first)
    } else if first.len() < SECTOR {
        Err(MovieError::Decode(
            "不是可识别的 MPEG-PS（首扇区不足 2048 字节且无 pack 起始码）".into(),
        ))
    } else {
        // 兜底：无法还原成 pack 头时仍丢弃首扇区（旧 C 类路径）。
        Ok(Vec::new())
    }
}

/// `CamouflageFile` 的逆变换（XOR 自逆）：用首扇区 `+0x400` 起的 1024 字节
/// XOR 前 1024 字节。成功（变换后以 MPEG-PS pack 头开始）返回 `true`。
///
/// 原版按 `GetFileAttributesA & FILE_ATTRIBUTE_READONLY` 决定是否对 `.pak` 做这步；
/// 本移植按内容判定，因为只读流式读取的归档副本不保证保留只读位。真档 `gadat100/101/102`
/// 的 `+0x400` dword 都非 0，实测 XOR 后 `00 00 01 BA` 成立。
fn decamouflage_first_sector(first: &mut [u8]) -> bool {
    if first.len() < SECTOR {
        return false;
    }
    let key_start = 0x400;
    let key_end = key_start + 1024;
    if key_end > first.len() || first[key_start..key_end].iter().all(|&b| b == 0) {
        return false;
    }
    let mut key = [0u8; 1024];
    key.copy_from_slice(&first[key_start..key_end]);
    for (dst, k) in first[..1024].iter_mut().zip(key) {
        *dst ^= k;
    }
    first.starts_with(&[0x00, 0x00, 0x01, 0xBA])
}

/// 头 4 字节是否是「取反后的 pack start code」（`FF FF FE 45`）。
fn is_inverted_pack(head: &[u8]) -> bool {
    head.len() >= 4
        && head[0] ^ 0xFF == 0
        && head[1] ^ 0xFF == 0
        && head[2] ^ 0xFF == 1
        && head[3] ^ 0xFF == 0xBA
}

/// 把一帧 `DecodedFrame` 转成 [`MovieFrame`]（BT.601 limited range YUV → RGBA8）。
fn convert_frame(decoded: &DecodedFrame, index: u64) -> MovieFrame {
    let fb = &decoded.frame;
    let w = fb.width;
    let h = fb.height;
    let (cw, ch) = fb.visible_chroma_dims();
    let y = fb.y.packed_rect(w, h);
    let cb = fb.cb.packed_rect(cw, ch);
    let cr = fb.cr.packed_rect(cw, ch);
    let rgba = yuv_to_rgba(&y, &cb, &cr, w, h, cw, ch, fb.chroma_format);
    MovieFrame {
        width: w as u32,
        height: h as u32,
        rgba,
        index,
        temporal_reference: decoded.temporal_reference,
    }
}

/// BT.601 limited-range YCbCr → RGBA8。
///
/// 整数系数来自 ITU-R BT.601：`R = 1.164(Y-16) + 1.596(Cr-128)` 等，
/// 这里用 ×256 定点（298 / 409 / 100 / 208 / 516）并四舍五入。
#[allow(clippy::too_many_arguments)]
fn yuv_to_rgba(
    y: &[u8],
    cb: &[u8],
    cr: &[u8],
    w: usize,
    h: usize,
    cw: usize,
    ch: usize,
    chroma: ChromaFormat,
) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    if w == 0 || h == 0 {
        return out;
    }
    let (sx, sy) = match chroma {
        ChromaFormat::Yuv420 => (1usize, 1usize),
        ChromaFormat::Yuv422 => (1usize, 0usize),
        ChromaFormat::Yuv444 => (0usize, 0usize),
    };
    for row in 0..h {
        let cy = (row >> sy).min(ch.saturating_sub(1));
        for col in 0..w {
            let cx = (col >> sx).min(cw.saturating_sub(1));
            let yv = i32::from(y[row * w + col]);
            let cbv = i32::from(cb.get(cy * cw + cx).copied().unwrap_or(128)) - 128;
            let crv = i32::from(cr.get(cy * cw + cx).copied().unwrap_or(128)) - 128;
            let c = 298 * (yv - 16) + 128;
            let r = ((c + 409 * crv) >> 8).clamp(0, 255) as u8;
            let g = ((c - 100 * cbv - 208 * crv) >> 8).clamp(0, 255) as u8;
            let b = ((c + 516 * cbv) >> 8).clamp(0, 255) as u8;
            let o = (row * w + col) * 4;
            out[o] = r;
            out[o + 1] = g;
            out[o + 2] = b;
            out[o + 3] = 255;
        }
    }
    out
}

/// 测试用：把 RGBA 帧转成平均亮度（0..=255）。
pub fn mean_luma_rgba(rgba: &[u8]) -> f64 {
    let n = rgba.len() / 4;
    if n == 0 {
        return 0.0;
    }
    let mut sum = 0u64;
    for px in rgba.chunks_exact(4) {
        sum += u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2]);
    }
    (sum as f64) / (3.0 * n as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 首扇区形态判据（docs/02 / docs/25 / docs/110）：
    /// * A 类：字节即 `00 00 01 BA`（明文）
    /// * B 类：`FF FF FE 45` —— 取反后是 pack start code（gadat100/111 实测）
    #[test]
    fn inverted_pack_sector_is_recognised() {
        assert!(is_inverted_pack(&[0xFF, 0xFF, 0xFE, 0x45]));
        assert!(!is_inverted_pack(&[0x00, 0x00, 0x01, 0xBA]), "明文不是取反");
        assert!(
            !is_inverted_pack(&[0x52, 0x94, 0x89, 0x03]),
            "C 类特殊头不是取反 pack"
        );
        assert!(!is_inverted_pack(&[0xFF, 0xFF, 0xFE]));
    }

    /// 原版 `CamouflageFile` 的 XOR 逆变换只动前 1024 字节；key 在 `+0x400`，
    /// 解开后 pack 头成立。`normalize_first_sector` 必须先走这条路径，
    /// 不能把伪装首扇区（旧 B/C）直接丢掉。
    #[test]
    fn camouflaged_first_sector_is_restored_with_key_at_0x400() {
        let mut first = vec![0u8; SECTOR];
        // key 区写一条可辨识模式（非全 0）。
        for (i, b) in first[0x400..0x800].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(37).wrapping_add(11);
        }
        // 明文前 1024 字节：pack 头 + 任意内容；伪装 = 明文 ^ key。
        let mut plain = vec![0u8; 1024];
        plain[..4].copy_from_slice(&[0x00, 0x00, 0x01, 0xBA]);
        for i in 0..1024 {
            first[i] = plain[i] ^ first[0x400 + i];
        }
        assert!(!first.starts_with(&[0, 0, 1, 0xBA]), "夹具本身必须是伪装态");
        let restored = normalize_first_sector(first.clone()).expect("伪装态应能还原");
        assert_eq!(&restored[..1024], &plain[..], "前 1024 字节必须回到明文");
        assert_eq!(&restored[1024..], &first[1024..], "1024..2048 不动");
        // 不可伪装成 pack 头的垃圾仍走兜底（不足扇区 → Err）。
        let junk = vec![0xAAu8; 100];
        assert!(normalize_first_sector(junk).is_err());
    }

    #[test]
    fn mean_luma_of_black_white_and_mixed_pixels() {
        assert_eq!(mean_luma_rgba(&[0, 0, 0, 255, 0, 0, 0, 255]), 0.0);
        assert_eq!(mean_luma_rgba(&[255, 255, 255, 255]), 255.0);
        // (255+0+0)/3 = 85
        assert!((mean_luma_rgba(&[255, 0, 0, 255, 0, 0, 0, 255]) - 42.5).abs() < 1e-9);
        assert_eq!(mean_luma_rgba(&[]), 0.0);
    }

    /// BT.601 limited range：Y=16/Cb=Cr=128 → 黑；Y=235 → 白；纯色偏置要落对通道。
    #[test]
    fn bt601_limited_range_conversion_black_white_and_primaries() {
        let black = yuv_to_rgba(&[16], &[128], &[128], 1, 1, 1, 1, ChromaFormat::Yuv444);
        assert_eq!(black, vec![0, 0, 0, 255]);
        let white = yuv_to_rgba(&[235], &[128], &[128], 1, 1, 1, 1, ChromaFormat::Yuv444);
        assert_eq!(white, vec![255, 255, 255, 255]);
        // 红：Y=81, Cr=240, Cb=90 → R≈255, G≈0, B≈0
        let red = yuv_to_rgba(&[81], &[90], &[240], 1, 1, 1, 1, ChromaFormat::Yuv444);
        assert!(red[0] > 240 && red[1] < 30 && red[2] < 30, "red={red:?}");
        // 蓝：Y=41, Cb=240, Cr=110 → B≈255
        let blue = yuv_to_rgba(&[41], &[240], &[110], 1, 1, 1, 1, ChromaFormat::Yuv444);
        assert!(
            blue[2] > 240 && blue[0] < 30 && blue[1] < 30,
            "blue={blue:?}"
        );
    }

    /// 4:2:0 色度下采样：相邻 2×2 像素共用同一个 Cb/Cr。
    #[test]
    fn yuv420_chroma_is_subsampled_two_by_two() {
        // 2×2 亮度的 Y 全 16（黑），Cb/Cr 给红 → 4 个像素都应是红而不是黑
        let rgba = yuv_to_rgba(
            &[81, 81, 81, 81],
            &[90],
            &[240],
            2,
            2,
            1,
            1,
            ChromaFormat::Yuv420,
        );
        assert_eq!(rgba.len(), 16);
        for px in rgba.chunks_exact(4) {
            assert!(px[0] > 240 && px[1] < 30 && px[2] < 30, "px={px:?}");
        }
        // 4:2:2：2×2 里两行共用一行色度
        let rgba = yuv_to_rgba(
            &[81, 81, 81, 81],
            &[90, 90],
            &[240, 240],
            2,
            2,
            2,
            1,
            ChromaFormat::Yuv422,
        );
        for px in rgba.chunks_exact(4) {
            assert!(px[0] > 240, "px={px:?}");
        }
    }
}
