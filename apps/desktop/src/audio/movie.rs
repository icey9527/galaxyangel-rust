//! 影片音轨的 PCM 输出：把 `fmt_movie` 按墙钟解出的交错 i16 PCM 接到声卡上。
//!
//! # 为什么是「队列 + 播放线程」而不是在 `tick` 里直接 `waveOutWrite`
//!
//! * `MovieLayer::tick` 在渲染线程里跑。设备缓冲只有 4×2048 帧（185 ms）：一次大 `dt`
//!   （窗口被拖动/卡顿后 `elapsed` 跳几百毫秒）会在 `free_buffer` 上阻塞渲染线程。
//!   所以 `tick` 只把 PCM 推进队列（`push_interleaved`，不阻塞），独立的 `movie-audio`
//!   线程按自己的节奏取数据 → `run_for_channel` → `WaveOut`。
//! * 线程沿用仓里 BGM/SE 的同一条驱动循环 [`super::player::run_for_channel`]：
//!   固定 4×4096 字节缓冲池、gain、`should_stop` 边界退出、`drain`/`close` 都不重写。
//!   本文件只提供两样新东西：
//!   1. [`MoviePcmSource`] —— 一个 [`ChunkSource`]，从队列里吐**单声道** i16（立体声在这里
//!      降混成单声道，因为 `WaveOut` 是 44100 Hz / 1 ch / 16 bit，与 BGM/SE 同格式）；
//!   2. [`MovieAudioOutput`] —— 起/停线程、推 PCM、**立刻停**（`AtomicBool` stop +
//!      `waveOutReset` 句柄；见 `waveout::WaveOutResetHandle`）。
//!
//! # 生命周期（由 `modes::title::movie::MovieLayer` 调用）
//!
//! ```text
//! MovieLayer::open   → audio: None（还没解出音轨参数，不开设备）
//! 第一次 tick        → player.audio_info() 有值 → MovieAudioOutput::start(info)
//!                       → 每次 tick 后把 player.take_audio_pcm() 推进队列
//! 播完 / Esc 跳过 / Drop → MovieLayer::stop_audio() → MovieAudioOutput::stop()
//!                       → 停标志 + 清队列 + waveOutReset（丢弃在飞缓冲）+ join 线程
//! ```
//!
//! # 影片音量（docs/121）
//!
//! 原版 `sub_4132C0` 把配置块 `+0x14`（BGM 音量 `GasSettings::volume_a`）送进
//! `sub_40C610` 得到衰减值，取负后作为 `CDShow::Play` 的第三参 → `IBasicAudio::put_Volume`。
//! 这里把原版两张表照抄成 [`movie_gain_from_bgm`]：表驱动，不临场套 `-volume_a`；
//! 起播时只读一次 `runtime_gain(AudioChannel::Bgm)`，不乘 `unknown_18` 的静音标志
//! （原版影片路径没读它）。
//!
//! # 没有声卡 / 非 Windows
//!
//! * Windows 上 `WaveOut::open` 失败：打印一行 `[影片音频] 打开音频输出失败… 静音继续`，
//!   线程结束，队列不再增长（`closed`），影片照常播。
//! * 非 Windows：不链接任何系统音频库，打印一行「本平台暂无影片音频输出后端…静音继续」。
//!   解码（`fmt-movie`，纯 Rust `oxideav-mp2`）在所有平台都一样能跑；**输出**目前只有
//!   Windows waveOut 后端（与原 BGM/SE 相同，见 `audio/mod.rs` 的平台说明）。
//! * `cfg(test)`：不打开真设备，用 [`NullSink`]（记账 sink）跑**同一条** `run_for_channel`
//!   循环 —— 起播 / 推入 / 停止 / 队列排空全部可在无 GPU 无设备的单测里验证。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use fmt_audio::AudioError;
use fmt_movie::AudioInfo;

use crate::audio::player::{
    ChunkSource, PcmSink, PlayOptions, BUFFER_BYTES, DEFAULT_FRAMES_PER_BUFFER,
};

/// 一次从队列里取多少采样帧（单声道样本数）。与输出缓冲容量一致（2048 帧 ≈ 46 ms）。
const CHUNK_SAMPLES: usize = DEFAULT_FRAMES_PER_BUFFER;

/// 原版 `sub_40C610`（`0x40C610`）的两张表，按下标一一对应。
///
/// * 左列 `0x4D3A64 + 8*i`：BGM 音量档位（也是 CONFIG 的 6 个按钮值）；
/// * 右列 `0x4D3A48 + 4*i`：查到的衰减绝对值（`put_Volume(-右列)`，单位 0.01 dB）。
///
/// 默认 BGM 音量 700 落在最后一行 → `put_Volume(0)` = 满音量；不在表里的值
/// 走原版 `xor eax,eax` 返回 0 → 同样 `put_Volume(0)`。
pub(crate) const BGM_LEVEL_TO_MOVIE_ATTENUATION: [(i32, i32); 6] = [
    (4700, 4700),
    (3050, 2350),
    (2151, 1451),
    (1389, 689),
    (879, 179),
    (700, 0),
];

/// `Gas1` 的 BGM 音量（原版配置块 `+0x14`）→ 本仓播放器的正增益
/// （等价于 `IBasicAudio::put_Volume` 的相反数）。
pub(crate) fn movie_gain_from_bgm(volume_a: i32) -> i32 {
    for &(level, attenuation) in &BGM_LEVEL_TO_MOVIE_ATTENUATION {
        if volume_a == level {
            return attenuation;
        }
    }
    0
}

/// 递归「立刻停」句柄槽：播放线程打开设备后把 `WaveOut::reset_handle()` 放进来，
/// `stop()` 从这里拿出去调 `reset_now()`（`waveOutReset`）。非 Windows 为 `()`。
#[cfg(target_os = "windows")]
type ResetSlot = Arc<Mutex<Option<crate::audio::waveout::WaveOutResetHandle>>>;
#[cfg(not(target_os = "windows"))]
type ResetSlot = ();

#[cfg(target_os = "windows")]
fn new_reset_slot() -> ResetSlot {
    Arc::new(Mutex::new(None))
}
#[cfg(not(target_os = "windows"))]
fn new_reset_slot() -> ResetSlot {}

/// 队列共享状态。
struct QueueState {
    /// 已降混成单声道的 i16 样本。
    buf: VecDeque<i16>,
    /// 生产者侧关闭（或后端已退出）：队列取空后 `next_chunk` 返回 `None`。
    closed: bool,
    /// 硬停：丢弃内容，`next_chunk` 立刻返回 `None`、`should_stop` 为真。
    stop: bool,
}

struct Shared {
    state: Mutex<QueueState>,
    ready: Condvar,
}

impl Shared {
    fn new() -> Self {
        Self {
            state: Mutex::new(QueueState {
                buf: VecDeque::new(),
                closed: false,
                stop: false,
            }),
            ready: Condvar::new(),
        }
    }
}

/// 播放线程侧的 [`ChunkSource`]：从队列里取单声道 i16；队列空就等 `Condvar`。
///
/// `restart` 是空操作：影片音频只播一遍（`looping = false`）。
pub(crate) struct MoviePcmSource {
    shared: Arc<Shared>,
    sample_rate: u32,
}

impl MoviePcmSource {
    fn new(shared: Arc<Shared>, sample_rate: u32) -> Self {
        Self {
            shared,
            sample_rate,
        }
    }
}

impl ChunkSource for MoviePcmSource {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if st.stop {
                return Ok(None);
            }
            if !st.buf.is_empty() {
                let n = st.buf.len().min(CHUNK_SAMPLES);
                let chunk: Vec<i16> = st.buf.drain(..n).collect();
                return Ok(Some(chunk));
            }
            if st.closed {
                return Ok(None);
            }
            st = self
                .shared
                .ready
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
        }
    }

    fn restart(&mut self) -> Result<(), AudioError> {
        Ok(())
    }

    fn should_stop(&self) -> bool {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stop
    }
}

/// 记账 sink（单测 / 无设备）：缓冲池固定 4096 字节，不碰系统 API。
///
/// 用它跑 `run_for_channel` 时，引擎写进来的字节会被校验（长度、提交帧数），
/// 所以「起播 → 推 PCM → 提交 → 停止」这条循环在无设备的测试里也真的被执行。
struct NullSink {
    buf: Vec<u8>,
    submitted_buffers: u64,
    submitted_frames: u64,
    drained: bool,
}

impl NullSink {
    fn new() -> Self {
        Self {
            buf: vec![0u8; BUFFER_BYTES],
            submitted_buffers: 0,
            submitted_frames: 0,
            drained: false,
        }
    }
}

impl PcmSink for NullSink {
    fn free_buffer(&mut self, buffer_bytes: usize) -> Result<&mut [u8], AudioError> {
        if buffer_bytes > self.buf.len() {
            self.buf.resize(buffer_bytes, 0);
        }
        Ok(&mut self.buf[..buffer_bytes])
    }

    fn submit(&mut self, len: usize, frames: usize) -> Result<(), AudioError> {
        if len == 0 || len > BUFFER_BYTES || frames * 2 != len {
            return Err(AudioError::Io(std::io::Error::other(format!(
                "NullSink: 非法提交 len={len} frames={frames}"
            ))));
        }
        self.submitted_buffers += 1;
        self.submitted_frames += frames as u64;
        Ok(())
    }

    fn drain(&mut self) -> Result<(), AudioError> {
        self.drained = true;
        Ok(())
    }
}

/// 把交错 i16 PCM 降混成单声道追加到 `out`；返回追加的采样帧数。
///
/// * 1 声道：原样拷贝；
/// * 2 声道：`(L + R) / 2`（i32 求和防溢出后截断到 i16；`(L+R)/2` 不会超出 i16 范围）；
/// * 其它：各声道算术平均。尾部不足一帧的样本忽略。
fn downmix_to_mono(pcm: &[i16], channels: usize, out: &mut VecDeque<i16>) -> usize {
    if channels == 0 {
        return 0;
    }
    let frames = pcm.len() / channels;
    out.reserve(frames);
    match channels {
        1 => {
            out.extend(pcm[..frames].iter().copied());
        }
        2 => {
            for pair in pcm[..frames * 2].chunks_exact(2) {
                let sum = i32::from(pair[0]) + i32::from(pair[1]);
                out.push_back((sum / 2) as i16);
            }
        }
        n => {
            let n_i32 = n as i32;
            for frame in pcm[..frames * n].chunks_exact(n) {
                let sum: i32 = frame.iter().map(|&s| i32::from(s)).sum();
                out.push_back((sum / n_i32) as i16);
            }
        }
    }
    frames
}

/// 一条正在播放的影片音轨输出（播放线程 + 队列 + 停止标志）。
pub(crate) struct MovieAudioOutput {
    shared: Arc<Shared>,
    /// 推入队列的采样帧数（单声道帧 = 每声道采样数）。
    pushed_frames: u64,
    /// 停止标志（“沿用 AtomicBool stop”）。
    stopped: Arc<AtomicBool>,
    /// 线程还活着（设备打开失败 / 播放出错 / 已退出 → false，`push_interleaved` 停止入队）。
    alive: Arc<AtomicBool>,
    /// 采样率（来自 MP2 帧头）。
    sample_rate: u32,
    /// 声道数（输入的 PCM 的交错声道数；输出侧总是单声道）。
    channels: usize,
    /// 起播时按 `Gas1` BGM 音量查表得到的正增益（0 = 满音量；见 [`movie_gain_from_bgm`]）。
    gain: i32,
    /// 播放线程句柄（`stop()` 时 join）。
    thread: Option<JoinHandle<()>>,
    /// 播放线程打开设备后放的 `waveOutReset` 句柄。
    #[allow(
        dead_code,
        reason = "非 Windows 上该字段不存在；Windows 上由 stop() 取用"
    )]
    reset: ResetSlot,
}

impl MovieAudioOutput {
    /// 起一条播放线程（不阻塞）。
    ///
    /// `info` 来自 `MoviePlayer::audio_info()`（MP2 帧头解出来的采样率/声道数）。
    /// 设备打不开时线程打印一行并结束；调用方无需处理。
    pub(crate) fn start(info: AudioInfo, gain: i32) -> Self {
        let sample_rate = info.sample_rate.max(1);
        let channels = usize::from(info.channels.max(1));
        let shared = Arc::new(Shared::new());
        let stopped = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicBool::new(true));
        let reset = new_reset_slot();
        let shared2 = Arc::clone(&shared);
        let alive2 = Arc::clone(&alive);
        #[cfg(target_os = "windows")]
        let reset2 = Arc::clone(&reset);
        #[cfg(not(target_os = "windows"))]
        let reset2 = reset;

        let spawned = std::thread::Builder::new()
            .name("movie-audio".to_owned())
            .spawn(move || playback_thread(shared2, sample_rate, gain, alive2, reset2));

        let thread = match spawned {
            Ok(h) => Some(h),
            Err(e) => {
                // 线程都起不来：当静音处理（不卡住影片）。把状态收尾成“已关闭”。
                println!("  [影片音频] 启动播放线程失败（{e}）→ 静音继续");
                {
                    let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                    st.closed = true;
                    st.stop = true;
                }
                alive.store(false, Ordering::Relaxed);
                None
            }
        };
        Self {
            shared,
            pushed_frames: 0,
            stopped,
            alive,
            sample_rate,
            channels,
            gain,
            thread,
            reset,
        }
    }

    /// 推入一帧交错 i16 PCM（来自 `MoviePlayer::take_audio_pcm`，声道数见 `audio_info`）。
    ///
    /// 立体声在这里降混成单声道；增益是起播时传入的 `gain`（原版 `IBasicAudio::put_Volume`
    /// 的衰减值取反，见 [`movie_gain_from_bgm`]），不做淡变。非阻塞：只入队并唤醒播放线程。
    pub(crate) fn push_interleaved(&mut self, pcm: &[i16]) {
        if pcm.is_empty()
            || self.stopped.load(Ordering::Relaxed)
            || !self.alive.load(Ordering::Relaxed)
        {
            return;
        }
        let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if st.stop || st.closed {
            return;
        }
        let frames = downmix_to_mono(pcm, self.channels, &mut st.buf);
        drop(st);
        self.pushed_frames += frames as u64;
        self.shared.ready.notify_all();
    }

    /// 立刻停：停标志 → 清队列 → 唤醒等待的线程 → `waveOutReset`（丢弃在飞缓冲）→ join。
    ///
    /// 幂等。`Drop` 也调它。播完 / Esc 跳过 / 释放三条路径共用这一个入口。
    pub(crate) fn stop(&mut self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.stop = true;
            st.closed = true;
            st.buf.clear();
        }
        self.shared.ready.notify_all();
        #[cfg(target_os = "windows")]
        {
            let handle = self.reset.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(h) = handle {
                h.reset_now();
            }
        }
        if let Some(th) = self.thread.take() {
            let _ = th.join();
        }
    }

    /// 是否已经停止（`stop()` / `Drop` 后恒为 true）。
    pub(crate) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }

    /// 停止标志的共享句柄（测试用：检查 Drop 之后标志是否已置位）。
    pub(crate) fn stop_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stopped)
    }

    /// 已推入队列的采样帧数（单声道帧 = 每声道采样数）。
    #[allow(dead_code, reason = "测试/诊断读取")]
    pub(crate) fn pushed_frames(&self) -> u64 {
        self.pushed_frames
    }

    /// 采样率（来自 MP2 帧头）。
    #[allow(dead_code, reason = "诊断/测试读取；接线本身只用它打开设备")]
    pub(crate) fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// 起播时使用的正增益（0 = 满音量）。测试/诊断用。
    #[allow(dead_code, reason = "测试/诊断读取")]
    pub(crate) fn gain(&self) -> i32 {
        self.gain
    }
}

impl Drop for MovieAudioOutput {
    fn drop(&mut self) {
        self.stop();
    }
}

/// 把队列收尾成「已关闭」并清空（后端退出 / 打开失败时）。
fn mark_closed(shared: &Shared) {
    let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    st.closed = true;
    st.buf.clear();
}

/// `movie-audio` 播放线程主体。
///
/// Windows 非测试：`WaveOut::open(sample_rate)`（单声道 16-bit）→ `run_for_channel`。
/// 打不开 → 打印一行 → 静音（线程结束）。
/// 单测 / 非 Windows：不碰设备，用 [`NullSink`] 跑同一条 `run_for_channel` 循环。
fn playback_thread(
    shared: Arc<Shared>,
    sample_rate: u32,
    gain: i32,
    alive: Arc<AtomicBool>,
    reset: ResetSlot,
) {
    let opts = PlayOptions {
        gain,
        ..PlayOptions::default()
    };
    #[cfg(target_os = "windows")]
    {
        if !cfg!(test) {
            match crate::audio::waveout::WaveOut::open(sample_rate) {
                Ok(mut out) => {
                    {
                        let mut slot = reset.lock().unwrap_or_else(|e| e.into_inner());
                        *slot = Some(out.reset_handle());
                    }
                    let mut source = MoviePcmSource::new(Arc::clone(&shared), sample_rate);
                    if let Err(e) =
                        crate::audio::player::run_for_channel(&mut out, &mut source, &opts, None)
                    {
                        println!("  [影片音频] 输出中断（{e}）→ 静音继续");
                    }
                }
                Err(e) => {
                    println!("  [影片音频] 打开音频输出失败（{e}）→ 静音继续");
                }
            }
            mark_closed(&shared);
            alive.store(false, Ordering::Relaxed);
            return;
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = reset;
        if !cfg!(test) {
            println!("  [影片音频] 本平台暂无影片音频输出后端（waveOut 仅 Windows）→ 静音继续");
        }
    }
    let mut sink = NullSink::new();
    let mut source = MoviePcmSource::new(Arc::clone(&shared), sample_rate);
    let stats = crate::audio::player::run_for_channel(&mut sink, &mut source, &opts, None);
    let _ = stats;
    mark_closed(&shared);
    alive.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::player::run as run_plain;

    #[test]
    fn downmix_stereo_mono_and_multichannel_average() {
        let mut q = VecDeque::new();
        let n = downmix_to_mono(&[1000, 3000, -1000, -3000, 10, 20], 2, &mut q);
        assert_eq!(n, 3);
        assert_eq!(q.into_iter().collect::<Vec<_>>(), vec![2000, -2000, 15]);

        let mut q = VecDeque::new();
        let n = downmix_to_mono(&[10, 20, 30, -5], 1, &mut q);
        assert_eq!(n, 4);
        assert_eq!(q.into_iter().collect::<Vec<_>>(), vec![10, 20, 30, -5]);

        // 4 声道：平均（i32 求和后除 4）。
        let mut q = VecDeque::new();
        let n = downmix_to_mono(&[100, 200, 300, 400, -100, -200, -300, -400, 7], 4, &mut q);
        assert_eq!(n, 2);
        assert_eq!(q.into_iter().collect::<Vec<_>>(), vec![250, -250]);

        // 0 声道 / 空输入：不产出、不 panic。
        let mut q = VecDeque::new();
        assert_eq!(downmix_to_mono(&[1, 2], 0, &mut q), 0);
        assert_eq!(downmix_to_mono(&[], 2, &mut q), 0);
        assert!(q.is_empty());

        // 极端值不溢出：i16::MIN + i16::MIN 求平均仍落在 i16 内。
        let mut q = VecDeque::new();
        downmix_to_mono(&[i16::MIN, i16::MIN, i16::MAX, i16::MAX], 2, &mut q);
        assert_eq!(q.into_iter().collect::<Vec<_>>(), vec![i16::MIN, i16::MAX]);
    }

    #[test]
    fn pcm_source_yields_chunks_then_none_after_close_or_stop() {
        let shared = Arc::new(Shared::new());
        {
            let mut st = shared.state.lock().unwrap();
            st.buf.extend(0..5000i16);
        }
        let mut src = MoviePcmSource::new(Arc::clone(&shared), 44100);
        assert_eq!(src.sample_rate(), 44100);
        // 第一次取 2048 个（CHUNK_SAMPLES 上限），不等待。
        let a = src.next_chunk().unwrap().unwrap();
        assert_eq!(a.len(), CHUNK_SAMPLES);
        assert_eq!(a[0], 0);
        assert_eq!(a[a.len() - 1], 2047);
        // 队列还剩 2952，第二块再取 2048。
        let b = src.next_chunk().unwrap().unwrap();
        assert_eq!(b.len(), 2048);
        assert_eq!(b[0], 2048);
        // 剩 904：第三次全取走。
        let c = src.next_chunk().unwrap().unwrap();
        assert_eq!(c.len(), 904);
        assert_eq!(c[0], 4096);
        assert!(!src.should_stop());
        // 队列空了且没关闭 → 再取会等（这里只验证关闭/停止的行为）。
        shared.state.lock().unwrap().closed = true;
        assert_eq!(
            src.next_chunk().unwrap(),
            None,
            "closed + 空队列 → None（播完）"
        );
        shared.state.lock().unwrap().stop = true;
        assert!(src.should_stop(), "stop → should_stop 为真");
        shared.state.lock().unwrap().closed = false;
        assert_eq!(src.next_chunk().unwrap(), None, "stop 优先于排队的数据");
    }

    /// `run_for_channel`（BGM/SE 同一条驱动循环）从队列里取完所有样本，
    /// 提交给 `NullSink` 的字节数 = 推入的采样数；退出后 `drained` 为真。
    #[test]
    fn driver_loop_submits_all_queued_mono_samples_to_sink() {
        let shared = Arc::new(Shared::new());
        let producer = {
            let shared = Arc::clone(&shared);
            std::thread::spawn(move || {
                for batch in 0..5 {
                    let mut st = shared.state.lock().unwrap();
                    for i in 0..1000i16 {
                        st.buf.push_back(batch * 1000 + i);
                    }
                    drop(st);
                    shared.ready.notify_all();
                }
                let mut st = shared.state.lock().unwrap();
                st.closed = true;
                drop(st);
                shared.ready.notify_all();
            })
        };
        let mut sink = NullSink::new();
        let mut source = MoviePcmSource::new(Arc::clone(&shared), 44100);
        let stats = run_plain(&mut sink, &mut source, &PlayOptions::default()).unwrap();
        producer.join().unwrap();
        assert_eq!(stats.frames, 5000, "5000 个单声道采样必须全部提交");
        assert_eq!(stats.bytes, 10_000, "16-bit 单声道 = 2 字节/帧");
        assert_eq!(sink.submitted_frames, 5000, "sink 实际收到的帧数");
        assert_eq!(sink.submitted_buffers, stats.buffers);
        assert!(sink.drained, "run_for_channel 收尾时 drain 被调用");
        // 2048 + 2048 + 904 → 3 个缓冲。
        assert_eq!(stats.buffers, 3);
    }

    /// 停止标志在缓冲边界生效：推入的数据还没取完，`stop` 后循环立刻退出、剩余样本不再提交。
    #[test]
    fn stop_flag_stops_the_driver_loop_before_queue_is_exhausted() {
        // 先推入远超一个缓冲的数据，但把队列标成 stop 前先让循环至少取一个缓冲：
        // 用一个会自己置 stop 的 source 包装太绕 —— 这里直接推入 100 个样本并立刻 stop，
        // 校验 stop 优先：should_stop 为真，next_chunk 返回 None，run 退出且 stats.frames == 0。
        let shared = Arc::new(Shared::new());
        {
            let mut st = shared.state.lock().unwrap();
            st.buf.extend(0..100i16);
            st.stop = true;
        }
        let mut sink = NullSink::new();
        let mut source = MoviePcmSource::new(Arc::clone(&shared), 44100);
        let stats = run_plain(&mut sink, &mut source, &PlayOptions::default()).unwrap();
        assert_eq!(stats.frames, 0, "stop 后不再提交任何样本");
        assert_eq!(stats.buffers, 0);
        assert!(sink.drained);
    }

    /// 起播 → 推入 → 停止：`MovieAudioOutput` 的状态机（cfg(test) 下不打开真设备）。
    #[test]
    fn movie_audio_output_start_push_stop_is_idempotent() {
        let mut out = MovieAudioOutput::start(
            AudioInfo {
                sample_rate: 44100,
                channels: 2,
            },
            0,
        );
        assert_eq!(out.sample_rate(), 44100);
        assert!(!out.is_stopped());
        // 立体声交错：256 帧 × 2 声道。
        let pcm: Vec<i16> = (0..256).flat_map(|i| [i as i16, -(i as i16)]).collect();
        out.push_interleaved(&pcm);
        assert_eq!(
            out.pushed_frames(),
            256,
            "推入帧数 = 每声道采样数（不含 2 声道倍数）"
        );
        assert_eq!(out.stop_flag().load(Ordering::SeqCst), false);

        // 停止：幂等；停止后再推的数据被忽略，帧数不变。
        out.stop();
        assert!(out.is_stopped());
        out.stop();
        out.push_interleaved(&pcm);
        assert_eq!(out.pushed_frames(), 256);
        drop(out); // Drop 再次 stop：幂等、不挂。
    }

    /// 空 PCM / 停止之后的 push 是 no-op；`Drop` 等价于 `stop()`（标志在 drop 时被置位）。
    #[test]
    fn drop_sets_the_stop_flag_without_explicit_stop() {
        let mut out = MovieAudioOutput::start(
            AudioInfo {
                sample_rate: 44100,
                channels: 1,
            },
            0,
        );
        let flag = out.stop_flag();
        out.push_interleaved(&[1, 2, 3, 4]);
        assert_eq!(out.pushed_frames(), 4);
        assert!(!flag.load(Ordering::SeqCst));
        out.push_interleaved(&[]);
        assert_eq!(out.pushed_frames(), 4, "空 PCM 不计数");
        drop(out);
        assert!(flag.load(Ordering::SeqCst), "Drop 必须把停止标志置位");
    }

    /// 原版 `sub_40C610`：BGM 音量档位 → 影片衰减绝对值。表值必须逐项照抄，
    /// 不在表里的输入返回 0（满音量）。`put_Volume(-gain)` 与仓里 `gain_to_amplitude(gain)` 等价。
    #[test]
    fn movie_gain_table_matches_original_bgm_volume_levels() {
        assert_eq!(
            BGM_LEVEL_TO_MOVIE_ATTENUATION,
            [
                (4700, 4700),
                (3050, 2350),
                (2151, 1451),
                (1389, 689),
                (879, 179),
                (700, 0)
            ],
            "`0x4D3A64` 档位 → `0x4D3A48` 衰减表"
        );
        for (level, attenuation) in BGM_LEVEL_TO_MOVIE_ATTENUATION {
            assert_eq!(movie_gain_from_bgm(level), attenuation, "输入 {level}");
        }
        // 出厂 BGM 音量 700 → put_Volume(0) = 满音量。
        assert_eq!(movie_gain_from_bgm(700), 0);
        assert_eq!(
            crate::audio::gain::gain_to_amplitude(movie_gain_from_bgm(700)),
            1.0
        );
        // 不满档时按表衰减：879 → -1.79 dB；4700 → -47.0 dB（不是按 -volume_a 线性映射）。
        assert!(
            (crate::audio::gain::gain_to_amplitude(movie_gain_from_bgm(879))
                - 10f32.powf(-1.79 / 20.0))
            .abs()
                < 1e-6
        );
        assert!(
            (crate::audio::gain::gain_to_amplitude(movie_gain_from_bgm(4700))
                - 10f32.powf(-47.0 / 20.0))
            .abs()
                < 1e-6
        );
        // 原版 `sub_40C610` 未命中：`xor eax,eax` → 0（不是静音、也不是原值）。
        for v in [-1, 0, 123, 701, 9999] {
            assert_eq!(movie_gain_from_bgm(v), 0, "未知档位 {v} → 0");
        }
    }

    /// 起播时传入的 gain 必须保存在输出对象上；后端线程用它构造 `PlayOptions.gain`。
    #[test]
    fn movie_output_keeps_the_gain_derived_from_gas_bgm_volume() {
        let out = MovieAudioOutput::start(
            AudioInfo {
                sample_rate: 44100,
                channels: 2,
            },
            movie_gain_from_bgm(1389),
        );
        assert_eq!(out.gain(), 689, "volume_a=1389 → put_Volume(-689)");
        assert_eq!(out.sample_rate(), 44100);
    }
}
