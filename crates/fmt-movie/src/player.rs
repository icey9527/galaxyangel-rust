//! 纯解码 / 时序播放器（**无 GPU**）：`gadat1xx.pak` → 按帧率推进的 RGBA 帧 + 音轨时钟。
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
//! | `CDShow` 播放结束（整条流 `EC_COMPLETE` → 消息 `18502`）→ 状态 5 | 视频到末帧后停在最后一帧等音频尾奏；**视频 END 且音频 END** → `finished=true` |
//! | 影片编号在 `req[3]` 高 16 位非 0 时才允许 Esc | 调用方只在 `arg3 & 0x10000 != 0` 时把 Esc 转给 `request_skip` |
//!
//! # 音频时钟（docs/119）
//!
//! 原版 `CDShow` 的 MPEG Audio Decoder 与画面按同一个时钟播。这里：
//!
//! * `audio_clock_samples()` = `floor(elapsed_ms × sample_rate / 1000)` —— **应该已经听到**
//!   的采样帧位置（每声道采样数），完全由视频墙钟 `elapsed_ms` 决定；
//! * `tick()` 把 PCM 解到 `clock + AUDIO_LEAD_SAMPLES`（默认 4096 采样帧 ≈ 93 ms @44.1 kHz，
//!   输出后端 waveOut 缓冲池的 2 个缓冲）：这是提前交给声卡垫底的量，不是"听到的位置"；
//! * 调用方每次 `tick` 后用 [`MoviePlayer::take_audio_pcm`] 取走新增的交错 i16 PCM
//!   （`audio_emitted_samples()` 是累计发出去的每声道采样帧数）；
//! * 音频位流解完（`audio_total` 已知）后 `clock` / `emitted` 都封顶在总采样帧数；
//! * 视频到末帧（或解出错）后**不立刻 finished**：`surface` 保持最后一帧，`tick` 继续按墙钟
//!   出音频尾奏；直到音频总长也走完、所有 PCM 都已被 `take_audio_pcm` 取走，
//!   才置 `finished` + [`AudioState::Finished`]（原版 `CDShow::MovieWork` 的
//!   `IMediaEvent::GetEvent` 收到整图 `EC_COMPLETE` 才回 18502，见 docs/121）。
//!   没有音轨 / 音轨失败时行为不变：视频完即结束。
//! * [`MoviePlayer::request_skip`] → [`AudioState::Skipped`]：立即结束、`pending` PCM 清空；
//!   自然播完后 `pending` 也已为空（最后一个采样必须在 finished 之前被取走）。
//!   **输出设备侧的停止**（waveOut Reset / 停线程）在 `apps/desktop` 的 `MovieLayer` 里做。

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use fmt_image::Surface;

use crate::{AudioInfo, MovieAudioDecoder, MovieDecoder, MovieError};

/// 提前交给输出后端的音频量（采样帧/每声道）。
///
/// 4096 采样帧 = 2 × 2048（`apps/desktop/src/audio/player.rs` 的 `DEFAULT_FRAMES_PER_BUFFER`）
/// ≈ 92.9 ms @44.1 kHz。`tick` 把 PCM 解到 `clock + 本值`：设备缓冲池有 2 个缓冲垫底，
/// 渲染循环抖动（≤46 ms）时不至于断音；**听到的位置仍是 `clock`**（设备播的是提前量里最早的
/// 样本，steady-state 下声音约领先画面 1 个缓冲 ≈46 ms，见 docs/119「同步」）。
pub const AUDIO_LEAD_SAMPLES: u64 = 4096;

/// 影片音轨的播放状态（无设备也可断言；docs/119）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioState {
    /// 没有音轨 / 音轨是空流：影片静音播放。
    Silent,
    /// 音轨就绪，还没有在 `tick` 里出过 PCM。
    Ready,
    /// 正在按墙钟出 PCM。
    Playing,
    /// 影片自然播完：音轨已停，`pending` 已清空，不再出 PCM。
    Finished,
    /// Esc 跳过：音轨已停，`pending` 已清空，不再出 PCM。
    Skipped,
    /// 音轨解码器报错：降级静音（视频继续播）；`audio_error()` 有原因。
    Failed,
}

/// 一张按时间轴推进的影片（视频帧 + 音轨 PCM 时钟）。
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
    /// 视频轨是否已到末帧（含解码出错）。到末帧后 surface 保持最后一帧，
    /// 音频尾奏由 [`Self::tick`] / [`Self::finish_if_audio_drained`] 继续推进。
    video_done: bool,
    /// 已对解码器调用过 EOF 之后返回 `None`，不再拉帧。
    eof: bool,
    /// 播放中不可恢复的错误（只用于日志）。
    decode_error: Option<String>,
    /// 用户按 Esc 请求跳过（原版 `sub_413400` 只认 VK_ESCAPE）。
    skip_requested: bool,
    /// 当前帧还没被 GPU 上传方消费（`tick` 里换了新帧就置位）。
    dirty: bool,
    // ---------------- 音轨（docs/119） ----------------
    /// 音轨解码器（独立文件句柄；第二个参数是 `BufReader`）。拿不到音轨时为 `None`。
    audio: Option<MovieAudioDecoder<BufReader<File>>>,
    /// 音轨参数（首帧 MP2 解出后才有值）。
    audio_info: Option<AudioInfo>,
    /// 音轨状态（起播 / 跳过 / 结束 / 失败）。
    audio_state: AudioState,
    /// 当前 MP2 帧的 PCM（交错 i16）和已发出的采样帧位置。
    cur_pcm: Vec<i16>,
    cur_pos: usize,
    cur_frames: usize,
    cur_channels: usize,
    /// 已解出的采样帧数（每声道采样）。
    audio_decoded: u64,
    /// 已通过 `take_audio_pcm` 交给调用方的采样帧数（每声道采样）。
    audio_emitted: u64,
    /// 音轨总采样帧数（每声道）；`None` = 还没到音轨 EOF。
    audio_total: Option<u64>,
    /// 音轨解码错误（降级静音的原因）。
    audio_error: Option<String>,
    /// 解码好、尚未被 `take_audio_pcm` 取走的交错 i16 PCM（L R L R …）。
    pending_pcm: Vec<i16>,
}

impl MoviePlayer {
    /// 打开一条 MPEG-PS 影片文件。失败对应原版 `CDShow::Load` 失败（状态 5 → 回退）。
    ///
    /// 音轨用第二个文件句柄（同一文件只读）：音轨打开失败不影响视频，降级静音。
    pub fn open(path: &Path) -> Result<Self, MovieError> {
        let file = File::open(path)?;
        let reader = BufReader::with_capacity(256 * 1024, file);
        let decoder = MovieDecoder::new(reader)?;
        let audio = File::open(path)
            .ok()
            .and_then(|f| MovieAudioDecoder::new(BufReader::with_capacity(64 * 1024, f)).ok());
        let audio_state = if audio.is_some() {
            AudioState::Ready
        } else {
            AudioState::Silent
        };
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
            video_done: false,
            eof: false,
            decode_error: None,
            skip_requested: false,
            dirty: false,
            audio,
            audio_info: None,
            audio_state,
            cur_pcm: Vec::new(),
            cur_pos: 0,
            cur_frames: 0,
            cur_channels: 0,
            audio_decoded: 0,
            audio_emitted: 0,
            audio_total: None,
            audio_error: None,
            pending_pcm: Vec::new(),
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

    /// Esc 请求跳过（`sub_413400` 只认 VK 27）。立即结束；音轨同时停掉、待播 PCM 丢弃。
    pub fn request_skip(&mut self) {
        self.skip_requested = true;
        self.finished = true;
        if self.audio_state != AudioState::Silent {
            self.audio_state = AudioState::Skipped;
        }
        self.pending_pcm.clear();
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

    // ---------------- 音轨 API（docs/119） ----------------

    /// 音轨参数（采样率/声道数，来自 MP2 帧头）；有音频流且 `tick` 过之后才有值。
    pub fn audio_info(&self) -> Option<AudioInfo> {
        self.audio_info
    }

    /// 音轨播放状态。
    pub fn audio_state(&self) -> AudioState {
        self.audio_state
    }

    /// 音轨解码错误（降级静音的原因）。
    pub fn audio_error(&self) -> Option<&str> {
        self.audio_error.as_deref()
    }

    /// 音频时钟：按影片墙钟**应该已经听到**的采样帧位置（每声道采样数）。
    ///
    /// `= floor(elapsed_ms × sample_rate / 1000)`，音轨 EOF 后封顶在音轨总采样帧数。
    /// 没有音轨/参数未知时为 0。
    pub fn audio_clock_samples(&self) -> u64 {
        let Some(info) = self.audio_info else {
            return 0;
        };
        let raw = (self.elapsed_ms * f64::from(info.sample_rate) / 1000.0).floor() as u64;
        match self.audio_total {
            Some(total) => raw.min(total),
            None => raw,
        }
    }

    /// 已经通过 [`Self::take_audio_pcm`] 交给调用方的采样帧数（每声道采样）。
    ///
    /// 正常播放中 `≈ audio_clock_samples() + AUDIO_LEAD_SAMPLES`（封顶在音轨总长）；
    /// 停止（Finished / Skipped）后不再增长。
    pub fn audio_emitted_samples(&self) -> u64 {
        self.audio_emitted
    }

    /// 已经解出的采样帧数（每声道采样；含还在 `pending` 里没被取走的）。
    pub fn audio_decoded_samples(&self) -> u64 {
        self.audio_decoded
    }

    /// 音轨总采样帧数（每声道）；音轨 EOF 前是 `None`。
    pub fn audio_total_samples(&self) -> Option<u64> {
        self.audio_total
    }

    /// 音轨总时长（毫秒）；音轨 EOF 前是 `None`。
    pub fn audio_duration_ms(&self) -> Option<f64> {
        let info = self.audio_info?;
        let total = self.audio_total?;
        if info.sample_rate == 0 {
            None
        } else {
            Some(1000.0 * total as f64 / f64::from(info.sample_rate))
        }
    }

    /// 取走自上次调用以来新解出的 PCM（**交错 i16**：`L R L R …`，声道数见
    /// [`Self::audio_info`]）。自然播完 / 跳过 / 失败后恒为空。
    pub fn take_audio_pcm(&mut self) -> Vec<i16> {
        std::mem::take(&mut self.pending_pcm)
    }

    /// 推进影片时间轴：`elapsed_ms += dt_ms`；按帧率取整决定要显示第几帧。
    ///
    /// 只在 `target > current_index` 时才向解码器要帧；一帧解出后立即替换 `surface`。
    /// `dt` 为 0 不会多解帧。随后按音频时钟把 PCM 解到 `clock + AUDIO_LEAD_SAMPLES`
    /// 放进 `pending`（`take_audio_pcm` 取走）。
    ///
    /// 视频到末帧后**保持最后一帧继续 `tick`**，音频尾奏照常按墙钟解出；只有
    /// 「视频 END 且音频 END（含累计发出、待取 PCM 已取空）」才置 `finished`。
    /// 没有音轨 / 音轨解码失败时，视频 END 即结束（不会冻住宿主）。
    pub fn tick(&mut self, delta_ms: u32) {
        if self.finished {
            return;
        }
        // 起播：先把第 0 帧解出来（同时拿到 fps/宽高）。
        if self.surface.is_none() && !self.pull() {
            self.finish_with_error_if_any();
            if self.finished {
                self.stop_audio(AudioState::Finished);
            }
            return;
        }
        if self.fps_den == 0 || self.fps_num == 0 {
            // 畸形数据（fps 为 0）：不许把宿主永久冻住。
            self.decode_error = Some(format!("畸形帧率 {}/{}", self.fps_num, self.fps_den));
            self.finished = true;
            self.stop_audio(AudioState::Finished);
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
        let video_done = self.total_frames.is_some_and(|total| target >= total);
        self.video_done = video_done;
        // 视频已经停在最后一帧时也要继续出音频尾奏；pump_audio 自己会处理 EOF / 失败。
        self.pump_audio();
        if video_done && self.audio_has_finished() {
            // 自然结束：此时全部 PCM 已发出且已被取走（pending 为空）。
            self.finished = true;
            self.stop_audio(AudioState::Finished);
        }
    }

    /// 供把 PCM 取走的调用方（`MovieLayer`）在 [`Self::tick`] 之后调用：
    /// 若视频已到末帧、音频已到尾、`pending` 也刚被取空，就在**同一拍**完成自然收尾。
    ///
    /// 为什么不在 [`Self::tick`] 里直接判：`tick` 生成的最后一批 PCM 还要由调用方
    /// `take_audio_pcm()` 取走；取走之后才知道尾奏没有丢。纯 `MoviePlayer` 调用方
    /// 可以下一拍 `tick(0)`，效果相同。
    pub fn finish_if_audio_drained(&mut self) {
        if self.finished {
            return;
        }
        if self.video_done && self.audio_has_finished() {
            self.finished = true;
            self.stop_audio(AudioState::Finished);
        }
    }

    /// 音轨是否已经完整播完（自然结束判定；`video_done` 为真后才会被采用）。
    ///
    /// * 无音轨 / 空音轨 / 解码失败 ⇒ 视为已结束（静音降级，永不阻塞视频）；
    /// * 有音轨 ⇒ 必须已知总采样帧数、墙钟 `clock` 已走到总长、全部 PCM 已发出，
    ///   且调用方已把最后一轮 `pending` 取走（否则再等一拍，避免丢掉尾奏的最后一个缓冲）。
    fn audio_has_finished(&self) -> bool {
        match self.audio_state {
            AudioState::Silent
            | AudioState::Failed
            | AudioState::Finished
            | AudioState::Skipped => true,
            AudioState::Ready | AudioState::Playing => {
                let Some(total) = self.audio_total else {
                    return false;
                };
                let Some(info) = self.audio_info else {
                    return false;
                };
                if info.sample_rate == 0 {
                    return true;
                }
                self.audio_clock_samples() >= total
                    && self.audio_emitted >= total
                    && self.pending_pcm.is_empty()
            }
        }
    }

    /// 停止音轨：置终态（Finished/Skipped）并丢弃待取 PCM。`Silent` 保持 `Silent`。
    fn stop_audio(&mut self, terminal: AudioState) {
        if self.audio_state != AudioState::Silent {
            self.audio_state = terminal;
        }
        self.pending_pcm.clear();
        self.cur_pcm.clear();
        self.cur_pos = 0;
        self.cur_frames = 0;
    }

    /// 按音频时钟把 PCM 解到 `clock + AUDIO_LEAD_SAMPLES`，放进 `pending_pcm`。
    ///
    /// 解到音轨 EOF 时记下 `audio_total`（总采样帧数）；解码器报错 → `Failed` 降级静音。
    fn pump_audio(&mut self) {
        if self.audio.is_none() || self.audio_state == AudioState::Failed {
            return;
        }
        if self.audio_info.is_none() {
            // 第一帧还没解出来：先解一帧拿采样率/声道数/帧长。
            if !self.decode_next_audio_frame() {
                return;
            }
        }
        if self.audio_state == AudioState::Ready {
            self.audio_state = AudioState::Playing;
        }
        self.pump_audio_emit_target();
    }

    /// 取音轨下一帧；成功返回 true（更新 `audio_info` / `cur_*` / `audio_decoded`）。
    /// EOF → `audio_total = Some(audio_decoded)`；错误 → `Failed`。
    fn decode_next_audio_frame(&mut self) -> bool {
        let next = match self.audio.as_mut() {
            Some(dec) => dec.next_frame(),
            None => return false,
        };
        match next {
            Ok(Some(frame)) => {
                let info = AudioInfo {
                    sample_rate: frame.sample_rate,
                    channels: frame.channels,
                };
                self.audio_info = Some(info);
                self.cur_channels = frame.channels as usize;
                self.cur_frames = frame.frames as usize;
                self.cur_pos = 0;
                self.audio_decoded += u64::from(frame.frames);
                self.cur_pcm = frame.pcm;
                true
            }
            Ok(None) => {
                self.audio_total = Some(self.audio_decoded);
                if self.audio_decoded == 0 {
                    // 空音轨（没有音频 PES / 没有完整 MP2 帧）：静音。
                    self.audio_state = AudioState::Silent;
                    self.audio = None;
                }
                false
            }
            Err(e) => {
                self.audio_error = Some(e.to_string());
                self.audio_state = AudioState::Failed;
                self.audio = None;
                self.pending_pcm.clear();
                false
            }
        }
    }

    /// 把已解码的 PCM 发到 `emitted == min(total, clock + lead)` 为止。
    fn pump_audio_emit_target(&mut self) {
        let Some(info) = self.audio_info else {
            return;
        };
        if info.sample_rate == 0 || self.cur_channels == 0 {
            return;
        }
        let clock = (self.elapsed_ms * f64::from(info.sample_rate) / 1000.0).floor() as u64;
        let want = clock + AUDIO_LEAD_SAMPLES;
        loop {
            if self.cur_pos >= self.cur_frames {
                if self.audio_total.is_some() {
                    break; // 音轨已 EOF，没有更多帧可解。
                }
                if !self.decode_next_audio_frame() {
                    break; // EOF 或解码失败（状态已更新）
                }
                continue;
            }
            // 已知总能发出的上限：提前量目标，音轨 EOF 后封顶在总采样帧数。
            let goal = match self.audio_total {
                Some(total) => want.min(total),
                None => want,
            };
            if self.audio_emitted >= goal {
                break;
            }
            let avail = (self.cur_frames - self.cur_pos) as u64;
            let take = (goal - self.audio_emitted).min(avail) as usize;
            if take == 0 {
                break;
            }
            let ch = self.cur_channels;
            let start = self.cur_pos * ch;
            self.pending_pcm
                .extend_from_slice(&self.cur_pcm[start..start + take * ch]);
            self.cur_pos += take;
            self.audio_emitted += take as u64;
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
