//! 音频接线层：**把已经验证好的解码器接到系统声卡上**。
//!
//! # 为什么要有这一层（而不是在 `modes/` 里直接调 `waveOut`）
//!
//! 在这之前 `apps/desktop` **一行都没引用 `fmt_audio`** —— 解码器（与 ffmpeg
//! 逐样本比对通过，max diff = 1）躺在那里没人用，游戏全程静音。
//!
//! 本模块只做几件事，每件都能独立测试：
//!
//! ```text
//! library.rs  资源键 → 哪一层容器能提供它               （只读索引，不开流）
//! source.rs   容器流 → wav 头 + 可重开的 data 流        （不碰系统 API）
//! gain.rs     增益 / sin 淡变 / i16 → PCM 字节          （纯函数）
//! player.rs   解码 → 定长缓冲池 → 交给 sink 的驱动循环  （不碰系统 API）
//! meter.rs    submit 时刻的内存采样                     （证明不囤数据）
//! waveout.rs  sink 的 Windows 实现                      （唯一 unsafe 的地方）
//! sys_sfx.rs  系统音效（悬停/确认/取消）→ `ga_syssnd.idx`（`docs/97` §2）
//! ```
//!
//! # 两条铁律在这里怎么落地
//!
//! | 铁律 | 落地方式 |
//! |---|---|
//! | **真流式**：不许整块解进内存 | `BlockReader::next_chunk` 一块一块取，填进**固定大小**缓冲池后立刻丢弃 |
//! | **内存恒定** | 缓冲池是 `Box<[[u8; 4096]; 4]>`（`waveout.rs`），大小写在类型里 |
//!
//! `decode_all_mono` **一次都没被调用**（那是整块解码，只该用于测试对账）。
//!
//! # 平台
//!
//! Windows 走 `waveOut`。其它平台编译通过，[`play`] 返回「本平台暂不支持」。
//! 这是**故意**的：Android 要 `AudioTrack`、iOS 要 `AVAudioEngine`，
//! 那是另外的任务；在这里塞一个假实现会让「静音」看起来像「没接线」。

pub mod adv_audio;
pub mod gain;
pub mod library;
pub mod meter;
/// 影片音轨的 PCM 输出（`fmt_movie::MoviePlayer` → 降混单声道队列 → waveOut；docs/119）。
pub mod movie;
pub mod player;
pub mod source;
pub mod sys_sfx;

/// SLG 真实 0x1002 切片（仅 debug-tools 的 m2watch/m2battle）的 SE21 命中音 / SE20 静默日志。
#[cfg(feature = "debug-tools")]
pub mod slg_sfx;

#[cfg(target_os = "windows")]
pub mod waveout;

use std::time::Instant;

use asset_source::AssetKey;

use crate::audio::library::Library;
use crate::audio::player::{PlayOptions, PlayStats, WavChunkSource};
use crate::audio::source::WavSource;

/// `StopWave` 内置的停止淡出时长（毫秒）。
///
/// `sub_620440A0` 在停止前调 `sub_62042A00(v4, -4700, 0x64)`，
/// `0x64 = 100`。见 `docs/38` §4.7(B)。BGM / 语音这类**能被打断**的
/// 长播放都该用它，换曲才不是硬切。
pub const STOP_FADE_OUT_MS: u32 = 100;

/// 标题 BGM 的停止淡出（`SetFadeOut(h, 0xC8)` = 200ms）。
///
/// 标题画面与 ADV 用的是**两条不同的停止路径**：`sub_41AB70`（标题）
/// 显式传 `0xC8`，而 ADV 的 BGM 走通用 `StopWave`（内置 100ms）。
/// 这里分开常量是为了别把「标题的 200」错套到「ADV 的 100」上。
pub const TITLE_STOP_FADE_OUT_MS: u32 = 200;

/// `CONFIG` 退场时 BGM 试听的停止淡出（`SetFadeOut(h, 0x1F4)` = 500ms）。
pub const CONFIG_STOP_FADE_OUT_MS: u32 = 500;

/// 运行期全局音频通道（对应 `Gas1` 中的 BGM / VOICE / SE 音量与静音标志）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioChannel {
    Bgm,
    Voice,
    Se,
}

struct RuntimeAudioState {
    bgm_gain: std::sync::atomic::AtomicI32,
    voice_gain: std::sync::atomic::AtomicI32,
    se_gain: std::sync::atomic::AtomicI32,
    bgm_muted: std::sync::atomic::AtomicBool,
    voice_muted: std::sync::atomic::AtomicBool,
    se_muted: std::sync::atomic::AtomicBool,
}

static RUNTIME_AUDIO: RuntimeAudioState = RuntimeAudioState {
    bgm_gain: std::sync::atomic::AtomicI32::new(gain::DEFAULT_BGM_GAIN),
    voice_gain: std::sync::atomic::AtomicI32::new(gain::DEFAULT_VOICE_GAIN),
    se_gain: std::sync::atomic::AtomicI32::new(gain::DEFAULT_SE_GAIN),
    bgm_muted: std::sync::atomic::AtomicBool::new(false),
    voice_muted: std::sync::atomic::AtomicBool::new(false),
    se_muted: std::sync::atomic::AtomicBool::new(false),
};

#[cfg(test)]
pub(crate) static TEST_AUDIO_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

static ACTIVE_STOPS: std::sync::Mutex<Vec<std::sync::Weak<std::sync::atomic::AtomicBool>>> =
    std::sync::Mutex::new(Vec::new());

fn register_active_stop(flag: &std::sync::Arc<std::sync::atomic::AtomicBool>) {
    let mut guard = ACTIVE_STOPS.lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|w| w.strong_count() > 0);
    guard.push(std::sync::Arc::downgrade(flag));
}

/// 淡出并停止所有正在播放的流式音频（对应原版 `0x00403540(100)`，供 `GoTitle` 回标题清场使用）。
///
/// 触发所有已注册播放流（BGM / VOICE / SE）的停止标志；各播放线程会在下一个缓冲边界
/// 进入各自的 `fade_out_ms` 淡出收尾（`STOP_FADE_OUT_MS = 100`）。
pub(crate) fn fade_out_all_ms(duration_ms: u32) {
    let _ = duration_ms;
    let mut guard = ACTIVE_STOPS.lock().unwrap_or_else(|e| e.into_inner());
    guard.retain(|w| {
        if let Some(flag) = w.upgrade() {
            flag.store(true, std::sync::atomic::Ordering::Relaxed);
            false
        } else {
            false
        }
    });
}

/// 将 `GasSettings` 的 BGM/VOICE/SE 音量与静音标志即时写入全局运行期状态。
pub fn apply_gas_settings(s: &fmt_save::GasSettings) {
    use std::sync::atomic::Ordering::Relaxed;
    RUNTIME_AUDIO.bgm_gain.store(s.volume_a, Relaxed);
    RUNTIME_AUDIO.voice_gain.store(s.volume_b, Relaxed);
    RUNTIME_AUDIO.se_gain.store(s.volume_c, Relaxed);
    RUNTIME_AUDIO.bgm_muted.store(s.unknown_18 != 0, Relaxed);
    RUNTIME_AUDIO.voice_muted.store(s.unknown_20 != 0, Relaxed);
    RUNTIME_AUDIO.se_muted.store(s.unknown_28 != 0, Relaxed);
}

/// 读取指定通道当前的运行期增益（`Gas1` 原始值）。
pub fn runtime_gain(channel: AudioChannel) -> i32 {
    use std::sync::atomic::Ordering::Relaxed;
    match channel {
        AudioChannel::Bgm => RUNTIME_AUDIO.bgm_gain.load(Relaxed),
        AudioChannel::Voice => RUNTIME_AUDIO.voice_gain.load(Relaxed),
        AudioChannel::Se => RUNTIME_AUDIO.se_gain.load(Relaxed),
    }
}

/// 读取指定通道当前的运行期静音状态。
pub fn is_channel_muted(channel: AudioChannel) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    match channel {
        AudioChannel::Bgm => RUNTIME_AUDIO.bgm_muted.load(Relaxed),
        AudioChannel::Voice => RUNTIME_AUDIO.voice_muted.load(Relaxed),
        AudioChannel::Se => RUNTIME_AUDIO.se_muted.load(Relaxed),
    }
}

/// 计算指定通道当前的线性振幅（静音时为 `0.0`）。
///
/// 播放路径已改为在 `player::effective_amplitude` 里先合成厘贝再单次夹位，
/// 不再单独取运行期振幅相乘；本函数只剩单测在用。
#[cfg(test)]
pub fn runtime_amplitude(channel: AudioChannel) -> f32 {
    if is_channel_muted(channel) {
        0.0
    } else {
        gain::gain_to_amplitude(runtime_gain(channel))
    }
}

/// 播放一个 wav 的一次请求。
#[derive(Debug, Clone)]
pub struct PlayRequest {
    /// 资源键（名字或 hash）。
    pub key: AssetKey,
    /// 增益（原版 `SetVolume` 的 `a3`，0 = 满音量）。
    pub gain: i32,
    /// 淡入时长（毫秒）。`0` = 不淡入。
    pub fade_in_ms: u32,
    /// 是否循环。
    pub looping: bool,
    /// 只播前多少秒（`None` = 播完/一直循环）。验收脚本用它拿报告。
    pub max_secs: Option<f64>,
    /// 被要求停止时的淡出时长（毫秒，`0` = 立刻停）。
    ///
    /// 原版 `StopWave` 内置 **100ms**（`docs/38` §4.7(B)），所以
    /// 「能被打断的长播放」（BGM、语音）应当填 100，让换曲/关窗是收尾而不是硬切。
    pub fade_out_ms: u32,
}

impl PlayRequest {
    /// 按名字播一个 wav：满音量、不循环、不淡入。
    pub fn by_name(name: &str) -> Self {
        Self {
            key: AssetKey::path(name),
            gain: 0,
            fade_in_ms: 0,
            looping: false,
            max_secs: None,
            fade_out_ms: 0,
        }
    }

    /// 用原版 BGM 的默认参数（3000ms sin 淡入、循环；通道默认增益 700 由 `AudioChannel::Bgm` 提供）。
    ///
    /// 依据：`sub_41AB70`（标题 BGM）——`SetVolume(..., cfg+20 = 700, 0, 0)`
    /// 然后 `PlayWave(h, flags, 0xBB8)`（3 秒淡入）。见 `docs/38` §4.7。
    /// `BackgroundBgm` 绑定 `AudioChannel::Bgm`，因此此处附加增益为 `0`，避免与运行期通道增益双重衰减。
    pub fn title_bgm(name: &str) -> Self {
        Self {
            key: AssetKey::path(name),
            gain: 0,
            fade_in_ms: gain::DEFAULT_FADE_IN_MS,
            looping: true,
            max_secs: None,
            // 标题 BGM 停止是 `SetFadeOut(h, 0xC8)` = 200ms（`sub_41AB70`，`docs/38` §4.7）
            fade_out_ms: TITLE_STOP_FADE_OUT_MS,
        }
    }

    /// 加一个「只播 N 秒」的限制（验收用）。
    pub fn with_max_secs(mut self, secs: Option<f64>) -> Self {
        self.max_secs = secs;
        self
    }

    /// 覆盖增益。
    pub fn with_gain(mut self, gain: i32) -> Self {
        self.gain = gain;
        self
    }

    /// 覆盖淡入时长。
    pub fn with_fade_in_ms(mut self, ms: u32) -> Self {
        self.fade_in_ms = ms;
        self
    }

    /// 覆盖是否循环。
    pub fn with_looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }
}

/// `waveOut` 返回码的人在报告里的样子（不依赖 `windows-sys` 类型）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallReportView {
    /// `waveOutOpen` 返回码（0 = `MMSYSERR_NOERROR`）。
    pub open: u32,
    /// `waveOutPrepareHeader` 成功次数。
    pub prepare_ok: u64,
    /// `waveOutWrite` 成功次数。
    pub write_ok: u64,
    /// `waveOutWrite` 失败次数（正常应恒为 0）。
    pub write_fail: u64,
    /// `waveOutUnprepareHeader` 成功次数。
    pub unprepare_ok: u64,
    /// `waveOutReset` 返回码（`Drop` 里那一次）。
    pub reset: u32,
    /// `waveOutClose` 返回码（`Drop` 里那一次）。
    pub close: u32,
}

/// 一次播放的结果（验收要的全部数字）。
#[derive(Debug, Clone, Copy)]
pub struct PlayReport {
    /// 采样率（Hz）。
    pub sample_rate: u32,
    /// `fact` 声明的每声道总帧数。
    pub fact_frames: Option<u32>,
    /// 容器里声明的块数。
    pub block_count: usize,
    /// 实际提交给设备的缓冲数。
    pub buffers: u64,
    /// 实际提交的字节数。
    pub bytes: u64,
    /// 实际提交的帧数。
    pub frames: u64,
    /// 播了几遍。
    pub passes: u32,
    /// 播放耗时（墙钟秒数）。
    pub wall_secs: f64,
    /// 缓冲池字节数（内存上界，**常数**）。
    pub pool_bytes: usize,
    /// 内存采样（峰值 / 漂移）。
    pub mem: meter::MemSample,
    /// `waveOut` 各调用的返回码（非 Windows 为 `None`）。
    pub call_report: Option<CallReportView>,
}

impl PlayReport {
    /// 实际播放时长（秒），按帧数与采样率算（可与 `wall_secs` 对照）。
    pub fn audio_secs(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames as f64 / f64::from(self.sample_rate)
        }
    }

    /// 解码帧数是否与 `fact` 一致（只对「没被 `max_secs` 截断且没循环」有意义）。
    pub fn matches_fact(&self) -> Option<bool> {
        self.fact_frames.map(|f| self.frames == u64::from(f))
    }
}

/// 后台 BGM 句柄：`--title` 用它「开窗时开始播、关窗时停」。
///
/// # 为什么播放要跑在单独一个线程上
///
/// `--title` 的主线程被 winit 事件循环占满（`ControlFlow::Poll` 每帧都在跑），
/// 而没有音频驱动时让主线程阻塞等设备（`WaitForSingleObject`）会把画面卡住。
/// 把播放放后台线程之后：
///
/// * 画面帧率与音频互不影响；
/// * 关窗时置停止标志，播放线程在一个缓冲（≤46 ms）内退出。
///
/// 线程只持有 `Library` 的**只读**借用不行（`'static` 要求），所以这里
/// 让 `Library` 自己 `move` 进线程 —— 它只有 12 个容器索引（每个 ≤152 KiB），
/// 独占一份完全划算。
pub struct BackgroundBgm {
    /// 停止标志（`true` = 请退出）。
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// 线程句柄（`stop()` 时 join）。
    handle: Option<std::thread::JoinHandle<Result<PlayReport, String>>>,
}

impl BackgroundBgm {
    /// 起一个后台线程播 BGM。
    ///
    /// `locate` 在**线程内**执行（`Library` 也 move 进去），所以调用方
    /// 不会因为打开容器/解 wav 头而卡住开窗。
    pub fn start(lib: Library, req: PlayRequest) -> Self {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        register_active_stop(&stop);
        let stop_for_thread = std::sync::Arc::clone(&stop);

        let handle = std::thread::spawn(move || -> Result<PlayReport, String> {
            // 在后台线程里做「找资源 → 读头 → 播」。任何失败都变成字符串，
            // 主线程在 `stop()` 时报告（不能 eprintln 到主线程的 stdout 顺序里）。
            let (src, key) = lib
                .locate(&req.key)
                .ok_or_else(|| format!("容器里找不到 {}", req.key))?;
            let wav = WavSource::open(src, key).map_err(|e| e.to_string())?;
            let sample_rate = wav.sample_rate();
            let fact_frames = wav.fact_frames();
            let block_count = wav.block_count();

            let opts = PlayOptions {
                gain: req.gain,
                fade_in: if req.fade_in_ms == 0 {
                    None
                } else {
                    Some(gain::Fade::fade_in(req.fade_in_ms))
                },
                max_frames: once_play_marker(req.max_secs, sample_rate),
                looping: req.looping,
                fade_out: if req.fade_out_ms == 0 {
                    None
                } else {
                    Some(gain::Fade::fade_out(req.fade_out_ms))
                },
            };

            let mut source = WavChunkSource::new(wav, req.looping)
                .map_err(|e| e.to_string())?
                .with_stop_flag(std::sync::Arc::clone(&stop_for_thread));

            #[cfg(target_os = "windows")]
            {
                let started = Instant::now();
                let wave = waveout::WaveOut::open(sample_rate).map_err(|e| e.to_string())?;
                let pool_bytes = wave.pool_bytes();
                let mut sink = meter::MeteredSink::new(wave);
                let stats = player::run_for_channel(
                    &mut sink,
                    &mut source,
                    &opts,
                    Some(AudioChannel::Bgm),
                )
                .map_err(|e| e.to_string())?;
                let mem = sink.sample();
                let mut wave = sink.into_inner();
                wave.close();
                let c = wave.report();
                Ok(PlayReport {
                    sample_rate,
                    fact_frames,
                    block_count,
                    buffers: stats.buffers,
                    bytes: stats.bytes,
                    frames: stats.frames,
                    passes: stats.passes,
                    wall_secs: started.elapsed().as_secs_f64(),
                    pool_bytes,
                    mem,
                    call_report: Some(CallReportView {
                        open: c.open,
                        prepare_ok: c.prepare_ok,
                        write_ok: c.write_ok,
                        write_fail: c.write_fail,
                        unprepare_ok: c.unprepare_ok,
                        reset: c.reset,
                        close: c.close,
                    }),
                })
            }

            #[cfg(not(target_os = "windows"))]
            {
                let _ = (opts, source);
                Err("音频播放目前只支持 Windows（waveOut）".to_owned())
            }
        });

        Self {
            stop,
            handle: Some(handle),
        }
    }

    /// 请求停止（非阻塞）。播放线程会在下一个缓冲边界退出。
    pub fn request_stop(&self) {
        self.stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// 停止并等线程收尾，返回播了多少（失败时是错误串）。
    ///
    /// 关窗时调用。最多等 `一个缓冲 + 设备排空` 的时间（~200 ms），
    /// 不会因为「歌还没放完」而挂住进程。
    pub fn stop(mut self) -> Result<PlayReport, String> {
        self.request_stop();
        match self.handle.take() {
            Some(h) => h
                .join()
                .unwrap_or_else(|_| Err("播放线程 panic 了".to_owned())),
            None => Err("播放线程已经取走过".to_owned()),
        }
    }
}

/// 「只播 N 秒」→ 帧数。抽出来是因为前台/后台两条路都要用同一套换算
/// （两处各写一遍就会在采样率不同的 wav 上漂移）。
fn once_play_marker(max_secs: Option<f64>, sample_rate: u32) -> Option<u64> {
    max_secs.map(|s| {
        if sample_rate == 0 {
            0
        } else {
            (s.max(0.0) * f64::from(sample_rate)).round() as u64
        }
    })
}

/// 播放一个 wav。**这是整个音频层对外的主入口。**
///
/// 从容器流式打开 → 读头 → 循环解码 → 喂设备。全程不缓存、不落盘、不整块解。
///
/// # 回传给调用方的数字
///
/// [`PlayReport`] 里的每一项都是**实测**值，不是推算：
/// `buffers` 是真实 `waveOutWrite` 次数，`bytes` 是真实字节数，
/// `mem` 是每次 `submit` 时刻采样的内存。
pub fn play(lib: &Library, req: &PlayRequest) -> Result<PlayReport, Box<dyn std::error::Error>> {
    play_with_stop(lib, req, None)
}

/// 同 [`play`]，但可以挂一个**外部停止标志**。
///
/// # 为什么需要单独这个入口
///
/// ADV 的 `\Bgm` / `\Voice` 是**能被打断**的：换曲、换场景、玩家跳过，
/// 都要在下一个缓冲边界（≤46 ms）停下来并走 100ms 淡出。
/// 打断信号来自**另一个线程**（脚本执行线程），所以只能是一个
/// `Arc<AtomicBool>`；而 [`play`] 是同步的、阻塞到播完，没法从外面置位。
///
/// 调用方（[`adv_audio`]）把它放进自己的线程里跑，主线程持有另一份
/// `Arc` 随时置位 —— 这是本文件唯一新增的能力，
/// 「一次播放」的语义没有变，所以两条入口共用同一段实现。
pub fn play_with_stop(
    lib: &Library,
    req: &PlayRequest,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
) -> Result<PlayReport, Box<dyn std::error::Error>> {
    play_with_stop_channel(lib, req, stop, None)
}

/// 同 [`play_with_stop`]，并可选绑定一个全局运行期通道（实时读取音量/静音）。
pub fn play_with_stop_channel(
    lib: &Library,
    req: &PlayRequest,
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    channel: Option<AudioChannel>,
) -> Result<PlayReport, Box<dyn std::error::Error>> {
    // ① 找到能提供这个资源的那一层（只查索引，不开流）。
    let (src, key) = lib.locate(&req.key).ok_or_else(|| {
        format!(
            "容器里找不到 {}；标题 BGM 在 gadat010.pak，可用 GA_DAT_DIR 指定数据目录",
            req.key
        )
    })?;

    // ② 流式读头（只读前缀 64 字节左右，不读 4 MB）。
    let wav = WavSource::open(src, key)?;
    let sample_rate = wav.sample_rate();
    let fact_frames = wav.fact_frames();
    let block_count = wav.block_count();

    let opts = PlayOptions {
        gain: req.gain,
        fade_in: if req.fade_in_ms == 0 {
            None
        } else {
            Some(gain::Fade::fade_in(req.fade_in_ms))
        },
        max_frames: once_play_marker(req.max_secs, sample_rate),
        looping: req.looping,
        fade_out: if req.fade_out_ms == 0 {
            None
        } else {
            Some(gain::Fade::fade_out(req.fade_out_ms))
        },
    };

    // ③ 打开第一遍的块流。之后每一块由 `BlockReader` 现解现给。
    let mut source = WavChunkSource::new(wav, req.looping)?;
    if let Some(flag) = stop {
        register_active_stop(&flag);
        source = source.with_stop_flag(flag);
    }

    #[cfg(target_os = "windows")]
    {
        let started = Instant::now();

        let wave = waveout::WaveOut::open(sample_rate)?;
        let pool_bytes = wave.pool_bytes();
        let mut sink = meter::MeteredSink::new(wave);

        let stats: PlayStats = player::run_for_channel(&mut sink, &mut source, &opts, channel)?;
        let mem = sink.sample();

        // 显式 `close`（而不是靠 `Drop`）：只有显式调用才能拿到
        // `waveOutReset` / `waveOutClose` 的返回码 —— 验收要贴这两个数。
        let mut wave = sink.into_inner();
        wave.close();
        let c = wave.report();
        let call_report = CallReportView {
            open: c.open,
            prepare_ok: c.prepare_ok,
            write_ok: c.write_ok,
            write_fail: c.write_fail,
            unprepare_ok: c.unprepare_ok,
            reset: c.reset,
            close: c.close,
        };

        let wall_secs = started.elapsed().as_secs_f64();
        Ok(PlayReport {
            sample_rate,
            fact_frames,
            block_count,
            buffers: stats.buffers,
            bytes: stats.bytes,
            frames: stats.frames,
            passes: stats.passes,
            wall_secs,
            pool_bytes,
            mem,
            call_report: Some(call_report),
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (opts, source);
        Err("音频播放目前只支持 Windows（waveOut）。\
             Android 要 AudioTrack、iOS 要 AVAudioEngine，是另外的任务。"
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `title_bgm` 必须与 `docs/38` §4.7 的标题 BGM 参数一致，且不与 `AudioChannel::Bgm` 双重衰减。
    #[test]
    fn title_bgm_matches_documented_parameters() {
        let r = PlayRequest::title_bgm("title.wav");
        assert_eq!(r.gain, 0, "通道默认增益 700 由 AudioChannel::Bgm 提供，请求自身不再重复衰减");
        assert_eq!(r.fade_in_ms, 3000, "0xBB8 = 3 秒淡入");
        assert!(r.looping, "标题 BGM 是循环的");
    }

    /// `by_name` 是「原样播一遍」，不能偷偷开增益或循环。
    #[test]
    fn by_name_is_plain_playback() {
        let r = PlayRequest::by_name("title.wav");
        assert_eq!(r.gain, 0);
        assert_eq!(r.fade_in_ms, 0);
        assert!(!r.looping);
        assert!(r.max_secs.is_none());
    }

    /// 报告里的 `matches_fact` 在没有 `fact` 时必须返回 `None` 而不是 `false`
    /// （后者会被读成「对不上」）。
    #[test]
    fn matches_fact_is_none_without_fact() {
        let r = PlayReport {
            sample_rate: 44100,
            fact_frames: None,
            block_count: 1,
            buffers: 1,
            bytes: 100,
            frames: 50,
            passes: 1,
            wall_secs: 0.0,
            pool_bytes: 16384,
            mem: meter::MemSample::default(),
            call_report: None,
        };
        assert_eq!(r.matches_fact(), None);
        assert!((r.audio_secs() - 50.0 / 44100.0).abs() < 1e-9);
    }

    /// 有 `fact` 时，帧数一致就是 `true`、不一致就是 `false`。
    #[test]
    fn matches_fact_compares_exactly() {        let base = PlayReport {
            sample_rate: 44100,
            fact_frames: Some(4_414_394),
            block_count: 2163,
            buffers: 0,
            bytes: 0,
            frames: 4_414_394,
            passes: 1,
            wall_secs: 0.0,
            pool_bytes: 16384,
            mem: meter::MemSample::default(),
            call_report: None,
        };
        assert_eq!(base.matches_fact(), Some(true));
        let off = PlayReport {
            frames: 4_414_393,
            ..base
        };
        assert_eq!(off.matches_fact(), Some(false));
    }

    /// 「只播 N 秒」→ 帧数的换算，前台与后台两条路共用同一个函数，
    /// 这里钉住它的边界（`None`、采样率 0、负秒数）。
    #[test]
    fn play_marker_converts_secs_to_frames() {
        assert_eq!(once_play_marker(None, 44100), None);
        assert_eq!(once_play_marker(Some(3.0), 44100), Some(132_300));
        assert_eq!(once_play_marker(Some(0.1), 44100), Some(4_410));
        // 采样率 0 时不能除零、也不能算出巨大的帧数
        assert_eq!(once_play_marker(Some(3.0), 0), Some(0));
        // 负秒数钳到 0（而不是变成「播到天荒地老」）
        assert_eq!(once_play_marker(Some(-5.0), 44100), Some(0));
    }

    #[test]
    fn runtime_audio_state_tracks_gas_settings_and_mutes() {
        let _guard = TEST_AUDIO_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        struct RestoreGuard;
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                apply_gas_settings(&fmt_save::GasSettings::default());
            }
        }
        let _restore = RestoreGuard;

        let s = fmt_save::GasSettings {
            volume_a: 1510,
            volume_b: 868,
            volume_c: 1327,
            unknown_18: 1,
            unknown_20: 0,
            unknown_28: 1,
            ..fmt_save::GasSettings::default()
        };
        apply_gas_settings(&s);

        assert_eq!(runtime_gain(AudioChannel::Bgm), 1510);
        assert_eq!(runtime_gain(AudioChannel::Voice), 868);
        assert_eq!(runtime_gain(AudioChannel::Se), 1327);
        assert!(is_channel_muted(AudioChannel::Bgm));
        assert!(!is_channel_muted(AudioChannel::Voice));
        assert!(is_channel_muted(AudioChannel::Se));
        assert_eq!(runtime_amplitude(AudioChannel::Bgm), 0.0);
        assert_eq!(
            runtime_amplitude(AudioChannel::Voice),
            gain::gain_to_amplitude(868)
        );
        assert_eq!(runtime_amplitude(AudioChannel::Se), 0.0);
        assert_eq!(CONFIG_STOP_FADE_OUT_MS, 500);
    }

    #[test]
    fn fade_out_all_ms_signals_active_streams() {
        let _guard = TEST_AUDIO_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        register_active_stop(&flag);
        assert!(!flag.load(std::sync::atomic::Ordering::Relaxed));
        fade_out_all_ms(STOP_FADE_OUT_MS);
        assert!(flag.load(std::sync::atomic::Ordering::Relaxed));
    }
}
