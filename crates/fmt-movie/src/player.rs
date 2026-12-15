//! 纯解码 / 时序播放器（**无 GPU**）：`gadat1xx.pak` → 按帧率推进的 RGBA 帧。
//!
//! 为什么单独抽出来（docs/113）：
//!
//! * ADV 的 `\Movie(n)` 与标题 director 的 `LOGO_MOVIE(n)` / 鉴赏的 `Movie` 条目
//!   在原版里走**同一个** `type 9`（`movie`）director：`{9, 2, 1, 0x10000 | movie_id}`
//!   （`0x41A9F3` / `0x407E6B` / `0x429E90`）。
//! * 解码与时序（dt 累加、按 `fps` 取整、EOF 后停最后一帧、Esc 跳过、失败不卡死）
//!   只应有一份实现。GPU 上传 / 四边形拼装留在各自的 UI 层
//!   （`apps/desktop/src/modes/adv/movie_scene.rs` 与
//!   `apps/desktop/src/modes/title/movie.rs`）。
//!
//! 语义与原版 `sub_412FC0` / `sub_4132C0` / `sub_413400` 的对应：
//!
//! | 原版 | 本播放器 |
//! |---|---|
//! | `CDShow::Load` 失败 / `Play` 失败 → 状态 5 | `open` / `tick` 出错 → `finished=true` + `decode_error` |
//! | `sub_413400`：`a2 == 27`（VK_ESCAPE）→ `CDShow::Abort` + 状态 5 | [`MoviePlayer::request_skip`] |
//! | `CDShow` 播放结束（消息 `18502`）→ 状态 5 | `tick` 到达总时长 → `finished=true` |
//! | 影片编号在 `req[3]` 高 16 位非 0 时才允许 Esc | 调用方只在 `arg3 & 0x10000 != 0` 时把 Esc 转给 `request_skip` |

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use fmt_image::Surface;

use crate::{MovieDecoder, MovieError};

/// 一张按时间轴推进的影片。
pub struct MoviePlayer {
    /// 流式解码器（`BufReader<File>`，只在 `tick()` 里拉帧）。
    decoder: MovieDecoder<BufReader<File>>,
    /// 最近一次解出的当前帧（RGBA8，直接作为上传源）。
    surface: Option<Surface>,
    /// 当前显示的帧序号（展示顺序，从 0 开始）。
    current_index: u64,
    /// 已经解码并被时间轴消费过的帧数（= current_index + 1，在首帧之后）。
    decoded_frames: u64,
    /// 解到 EOF 才知道的总帧数。
    total_frames: Option<u64>,
    /// 影片开播以来累加的墙钟毫秒。
    elapsed_ms: f64,
    /// 帧率（第一帧解出后由 `MovieDecoder::info()` 给出）。
    fps_num: u32,
    fps_den: u32,
    /// 已播完 / 失败终止 / 被跳过。`tick()` 不再做事。
    finished: bool,
    /// 已对解码器调用过 EOF 之后返回 `None`，不再拉帧。
    eof: bool,
    /// 播放中不可恢复的错误（只用于日志）。
    decode_error: Option<String>,
    /// 用户按 Esc 请求跳过（原版 `sub_413400` 只认 VK_ESCAPE）。
    skip_requested: bool,
    /// 当前帧还没被 GPU 上传方消费（`tick` 里换了新帧就置位）。
    dirty: bool,
}

impl MoviePlayer {
    /// 打开一条 MPEG-PS 影片文件。失败对应原版 `CDShow::Load` 失败（状态 5 → 回退）。
    pub fn open(path: &Path) -> Result<Self, MovieError> {
        let file = File::open(path)?;
        let reader = BufReader::with_capacity(256 * 1024, file);
        let decoder = MovieDecoder::new(reader)?;
        Ok(Self {
            decoder,
            surface: None,
            current_index: 0,
            decoded_frames: 0,
            total_frames: None,
            elapsed_ms: 0.0,
            fps_num: 0,
            fps_den: 0,
            finished: false,
            eof: false,
            decode_error: None,
            skip_requested: false,
            dirty: false,
        })
    }

    /// 是否已结束（播完 / 解码失败 / Esc 跳过）。
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// 当前显示的帧序号。
    pub fn current_index(&self) -> u64 {
        self.current_index
    }

    /// 已解出的帧数。
    pub fn frames_decoded(&self) -> u64 {
        self.decoded_frames
    }

    /// 已解出的总帧数；`None` = 还没到 EOF。
    pub fn total_frames(&self) -> Option<u64> {
        self.total_frames
    }

    /// 头文件给出的帧率 `(分子, 分母)`；首帧之前是 `(0, 0)`。
    pub fn fps(&self) -> (u32, u32) {
        (self.fps_num, self.fps_den)
    }

    /// 当前帧尺寸（首帧之前 `None`）。
    pub fn frame_size(&self) -> Option<(u32, u32)> {
        self.surface.as_ref().map(|s| (s.width, s.height))
    }

    /// 播放中遇到的解码错误（若已降级结束）。
    pub fn decode_error(&self) -> Option<&str> {
        self.decode_error.as_deref()
    }

    /// Esc 请求跳过（`sub_413400` 只认 VK 27）。立即结束。
    pub fn request_skip(&mut self) {
        self.skip_requested = true;
        self.finished = true;
    }

    /// 是否收到过跳过请求。
    pub fn skip_requested(&self) -> bool {
        self.skip_requested
    }

    /// 是否已经有一帧可画。
    pub fn has_frame(&self) -> bool {
        self.surface.is_some()
    }

    /// 当前显示帧（RGBA8 Surface）。GPU 上传方读它。
    pub fn surface(&self) -> Option<&Surface> {
        self.surface.as_ref()
    }

    /// 自上次调用以来是否换过帧（`dirty` 标志，读一次清一次）。
    ///
    /// 上传方用它在「首帧 upload / 后续 update_texture」之间切换。
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// 推进影片时间轴：`elapsed_ms += dt_ms`；按帧率取整决定要显示第几帧。
    ///
    /// 只在 `target > current_index` 时才向解码器要帧；一帧解出后立即替换 `surface`。
    /// `dt` 为 0 不会多解帧。
    pub fn tick(&mut self, delta_ms: u32) {
        if self.finished {
            return;
        }
        // 起播：先把第 0 帧解出来（同时拿到 fps/宽高）。
        if self.surface.is_none() && !self.pull() {
            self.finish_with_error_if_any();
            return;
        }
        if self.fps_den == 0 || self.fps_num == 0 {
            // 畸形数据（fps 为 0）：不许把宿主永久冻住。
            self.decode_error = Some(format!("畸形帧率 {}/{}", self.fps_num, self.fps_den));
            self.finished = true;
            return;
        }
        self.elapsed_ms += f64::from(delta_ms);
        let fps = f64::from(self.fps_num) / f64::from(self.fps_den);
        let target = (self.elapsed_ms * fps / 1000.0).floor() as u64;
        while self.current_index < target {
            if self.total_frames.is_some() {
                break;
            }
            if !self.pull() {
                // EOF：最后一帧的展示时长还没走完的话继续显示它
                self.total_frames = Some(self.current_index + 1);
                break;
            }
        }
        if let Some(total) = self.total_frames {
            if target >= total {
                self.finished = true;
            }
        }
    }

    /// 向解码器要下一帧。`false` = EOF 或出错（错误记在 `decode_error`）。
    fn pull(&mut self) -> bool {
        if self.eof {
            return false;
        }
        match self.decoder.next_frame() {
            Ok(Some(frame)) => {
                if let Some(info) = self.decoder.info() {
                    self.fps_num = info.fps_num;
                    self.fps_den = info.fps_den;
                }
                self.current_index = frame.index;
                self.decoded_frames = frame.index + 1;
                self.surface = Some(Surface {
                    width: frame.width,
                    height: frame.height,
                    pixels: frame.rgba,
                });
                self.dirty = true;
                true
            }
            Ok(None) => {
                self.eof = true;
                false
            }
            Err(e) => {
                self.eof = true;
                self.decode_error = Some(e.to_string());
                false
            }
        }
    }

    /// `pull()` 返回 false 时收尾：出过错就标记 finished；正常结束留给 `tick` 的
    /// `total_frames` 判断（首帧都解不出时也直接 finished，避免空转）。
    fn finish_with_error_if_any(&mut self) {
        if self.decode_error.is_some() {
            self.finished = true;
        } else if self.surface.is_none() {
            // 一帧都没解出来（空流）：直接结束，回宿主。
            self.decode_error = Some("没有解码出任何帧".to_owned());
            self.finished = true;
        }
    }
}
