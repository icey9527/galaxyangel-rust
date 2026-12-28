//! 流式播放引擎：**把「解码 → 定长缓冲池 → 送设备」这条循环写一遍**，
//! 但不认识任何具体设备（设备由 [`PcmSink`] 实现，Windows 的实现见 [`super::waveout`]）。
//!
//! # 为什么不直接把 waveOut 调用写在这个循环里
//!
//! 有两点只能在「设备无关」的前提下证明：
//!
//! 1. **内存恒定**：整个播放过程中同时驻留的 PCM 字节数**恒等于缓冲池容量**，
//!    与 wav 多长无关。这条用假 sink（记账 sink）就能断言，不需要声卡。
//! 2. **字节数对得上**：吐出的总帧数 / 总字节数必须等于 `fact` 与块数推出来的值。
//!
//! 这两条是验收里最容易被「看起来能跑」糊弄过去的，所以它们必须能单测。
//!
//! # 真流式的具体含义
//!
//! ```text
//!   容器流 ──BlockReader──▶ 一块 PCM(≈2041 帧)
//!                              │ 叠加 gain / fade
//!                              ▼
//!                        [缓冲池 4 × 4096 字节]  ← 只有这块是常驻的
//!                              │ waveOutWrite
//!                              ▼
//!                            声卡
//! ```
//!
//! **不缓存、不整块解**：`BlockReader::next_chunk` 出来的 `Vec<i16>` 在填进缓冲池
//! 之后立刻被丢弃，下一块重新解。峰值额外内存 = 缓冲池 + 一块 PCM，
//! 常数级，与 `title.wav` 的 4.4 MB / 100 秒无关。
//!
//! # 循环怎么做
//!
//! 一段放完就 `source.restart()`：对 `WavSource` 来说就是**重新打开一条流**，
//! 与原版「读到 data 末尾 mmioSeek 回 data 起点」等价（`docs/38` §4.6）。
//! 缓冲池不重建，所以循环接缝处没有「重新分配」造成的空档。

use crate::audio::gain::{self, Fade};
use crate::audio::source::{DataStream, WavSource};
use fmt_audio::{AudioError, BlockReader};

/// 缓冲池里 buffers 个缓冲，每个缓冲装多少帧。
///
/// # 为什么是 4 × 2048 帧
///
/// - **2048 帧 ≈ 46 ms @44100 Hz**：刚好和 `title.wav` 的 IMA ADPCM 块容量
///   （2041 帧/块）同量级，一块 ADPCM 解出来基本填满一个缓冲。
/// - **4 个缓冲 = 185 ms 的提前量**：`waveOut` 的经典双缓冲在 Windows 上
///   遇到调度抖动会断续；4 个给两次重试的余量。
/// - 池子总共 `4 × 4096 = 16 KiB`，是个**常数**。
pub const DEFAULT_BUFFER_COUNT: usize = 4;

/// 每个缓冲的帧数（理由见 [`DEFAULT_BUFFER_COUNT`]）。
///
/// 必须严格大于一个 IMA ADPCM 块解出的帧数（本作 2041），
/// 否则「一块填不满一个缓冲」的假设失效（引擎会报错，不会静默丢样本）。
pub const DEFAULT_FRAMES_PER_BUFFER: usize = 2048;

/// 输出格式：单声道 16-bit。
///
/// 原版 DS 主缓冲就是这个格式（`docs/38` §4.2 的 `WAVEFORMATEX` 摊开结果：
/// `nChannels=1, wBitsPerSample=16, nSamplesPerSec=44100`），
/// 源 wav 的立体声在 `fmt_audio::BlockReader` 里已经降混成单声道。
pub const OUTPUT_CHANNELS: u16 = 1;

/// 每个输出帧的字节数（单声道 × 16 bit）。
pub const BYTES_PER_FRAME: usize = 2;

/// 一个缓冲的字节数（引擎会拿着这个数去要内存，设备不许给少）。
pub const BUFFER_BYTES: usize = DEFAULT_FRAMES_PER_BUFFER * BYTES_PER_FRAME;

/// 播放参数。
///
/// 默认值：满音量（增益 0）、不淡变、不限长、不循环 —— 也就是**原样播一遍**。
/// 这是最不容易误解的默认：任何「更好听」的默认（例如 700 增益 + 3s 淡入）
/// 都会让「为什么声音这么小」变成一个需要查文档的问题。
#[derive(Debug, Clone, Copy, Default)]
pub struct PlayOptions {
    /// 增益（原版 `CDS::SetVolume` 的 `a3`，**数值越大越响**，0 = 满音量）。
    pub gain: i32,
    /// 淡入（`None` = 不做淡变，直接满幅）。
    pub fade_in: Option<Fade>,
    /// 最多播多少帧（`None` = 不限制）。验收时用来「只播几秒就出报告」。
    pub max_frames: Option<u64>,
    /// 放完一遍后是否重头再来。
    pub looping: bool,
    /// **被要求停止时**的淡出曲线（`None` = 立刻停）。
    ///
    /// # 为什么淡出必须做在引擎里，而不是调用方
    ///
    /// 原版 `StopWave`（`sub_620440A0`）不是直接关 buffer，而是先
    /// `sub_62042A00(v4, -4700, 0x64)` —— 用 **100ms** 的 `sin()` 斜坡
    /// 把音量推到 `-4700`（「引擎定义的无声」）再停（`docs/38` §4.7(B)）。
    ///
    /// 这个斜坡必须**逐帧乘在样本上**。调用方只持有「停止标志」这一个
    /// `AtomicBool`，拿不到样本流；能乘包络的只有本文件的驱动循环。
    /// 所以标志一置上，这里再吐 `duration_ms` 那么长的衰减尾巴，然后才退出。
    ///
    /// 少了这一段，「换曲」和「关窗」都会以满幅硬切 —— 听感是「咔」，
    /// 而不是原版那种 100ms 的收尾。
    pub fade_out: Option<Fade>,
}

/// 一次播放的统计量（验收要的全部数字都在这里）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayStats {
    /// 实际提交给设备的缓冲数（`waveOutWrite` 调用次数）。
    pub buffers: u64,
    /// 实际提交的字节数。
    pub bytes: u64,
    /// 实际提交的帧数（每声道；单声道即样本数）。
    pub frames: u64,
    /// 播了几遍（循环时 >1）。
    pub passes: u32,
}

impl PlayStats {
    /// 按采样率换算的播放时长（秒）。
    ///
    /// 只在报告与测试里用；引擎本身不需要它（时长由设备决定）。
    #[allow(dead_code, reason = "报告接口，验收脚本按这个数对账")]
    pub fn duration_secs(&self, sample_rate: u32) -> f64 {
        if sample_rate == 0 {
            0.0
        } else {
            self.frames as f64 / f64::from(sample_rate)
        }
    }
}

/// 播放端（设备）。**所有缓冲都在实现方手里**，引擎只借用。
///
/// `free_buffer` 借出的是实现方预留的**固定**内存，因此引擎不需要
/// 也无法让它变大 —— 这就是「内存上界」的强制手段（不是靠自觉）。
pub trait PcmSink {
    /// 取一个空闲缓冲来填。长度必须正好是 `buffer_bytes`。
    ///
    /// 没有空闲槽时实现方自己阻塞等（`waveOut` 用 event 等）。
    fn free_buffer(&mut self, buffer_bytes: usize) -> Result<&mut [u8], AudioError>;

    /// 提交刚填好的 `len` 字节（`frames` 帧）。
    ///
    /// 提交之后那块缓冲归设备所有，下次 `free_buffer` 才会还回来。
    fn submit(&mut self, len: usize, frames: usize) -> Result<(), AudioError>;

    /// 等在飞的缓冲全部播完（收尾用）。
    fn drain(&mut self) -> Result<(), AudioError>;
}

/// 能一块一块吐 PCM 的源。
pub trait ChunkSource {
    /// 采样率（Hz）。
    fn sample_rate(&self) -> u32;

    /// 取下一块单声道 PCM（`None` = 这一段放完了；是否重启由 `restart` 决定，
    /// 引擎会自己调）。
    fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError>;

    /// 从头开始（循环时由引擎调用）。
    fn restart(&mut self) -> Result<(), AudioError>;

    /// 已经播了几遍（第一遍是 1）。
    fn passes(&self) -> u32 {
        1
    }

    /// 是否该提前停止（默认永不）。
    ///
    /// 这是 `--title` 内嵌 BGM 用的：关窗时主线程把标志置上，
    /// 播放线程在下一个缓冲边界（≤46 ms）退出，而不是一直循环到进程被杀。
    /// 做成默认方法是为了不逼所有实现（尤其单测里的假源）都写一遍。
    fn should_stop(&self) -> bool {
        false
    }
}

/// `WavSource` → 流式块源（每次 `restart` 重开一条容器流）。
pub struct WavChunkSource<'a> {
    /// wav 头 + 重开流的能力。
    src: WavSource<'a>,
    /// 当前这一遍的块读取器。
    reader: BlockReader<DataStream<'a>>,
    /// 是否符合「循环」语义（非循环时 `restart` 不做事，引擎也不会调）。
    looping: bool,
    /// 已经播了几遍（第一遍是 1）。
    passes: u32,
    /// 外部停止标志（`--title` 关窗时置位）。
    stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl<'a> WavChunkSource<'a> {
    /// 打开一条 wav 流。
    pub fn new(src: WavSource<'a>, looping: bool) -> Result<Self, AudioError> {
        let reader = src.reopen()?;
        Ok(Self {
            src,
            reader,
            looping,
            passes: 1,
            stop: None,
        })
    }

    /// 挂一个外部停止标志（长播放时用来「关窗就停」）。
    pub fn with_stop_flag(
        mut self,
        flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        self.stop = Some(flag);
        self
    }
}

impl ChunkSource for WavChunkSource<'_> {
    fn sample_rate(&self) -> u32 {
        self.src.sample_rate()
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
        self.reader.next_chunk()
    }

    fn restart(&mut self) -> Result<(), AudioError> {
        if !self.looping {
            return Ok(());
        }
        // `reopen` 会重新读一次容器、重新定位到 data 起点。
        // 不缓存任何已解样本 —— 这正是「真流式」的代价也是它的定义。
        self.reader = self.src.reopen()?;
        self.passes = self.passes.saturating_add(1);
        Ok(())
    }

    fn passes(&self) -> u32 {
        self.passes
    }

    fn should_stop(&self) -> bool {
        self.stop.as_ref().is_some_and(|f| {
            f.load(std::sync::atomic::Ordering::Relaxed)
        })
    }
}

/// 跑一遍完整播放循环，返回统计量。
///
/// 这是整个音频链路唯一的「驱动」：它自己不解码、不碰设备，
/// 只按 [`BUFFER_BYTES`] 从 `source` 取、往 `sink` 塞。
///
/// 退出条件（任一）：
/// - 非循环且源到底；
/// - 达到 `opts.max_frames`；
/// - `sink` / `source` 报错（真错误，往上抛）。
///
/// # 为什么需要 `carry`（残留样本）
///
/// 缓冲是 2048 帧，而 `title.wav` 的 IMA ADPCM 一块解出 **2041 帧** ——
/// 装完一块剩 7 帧，下一块（2041 帧）塞不下。如果这时报错或丢弃，
/// 前者是「播放不了」，后者是「丢样本 → 循环接缝处咔哒」。
///
/// 所以留一个**至多一块大小**的残留缓冲（≈4 KiB，常数），
/// 上一块没塞完的尾部留到下一个缓冲继续塞。
/// 内存上界因此是 `缓冲池 + 一块 PCM`，与 wav 总长仍然无关。
pub fn run<S, C>(sink: &mut S, source: &mut C, opts: &PlayOptions) -> Result<PlayStats, AudioError>
where
    S: PcmSink,
    C: ChunkSource,
{
    run_for_channel(sink, source, opts, None)
}

/// 合成运行期通道音量/静音与请求自带的通道增益（`Gains` / `--gain`）。
///
/// 当 `channel` 为 `Some(ch)` 时，先在**厘贝域**把 `GAS1` 运行期增益与请求
/// 增益相加，单次夹到 `0..=4700`，再转成线性振幅（静音仍为 `0.0`）。
///
/// 不能把两边各自 `gain_to_amplitude`（各自先夹到 `[-4700, 0]` 厘贝）后再
/// 相乘：原版 `sub_41FB00` 是 `clamp(配置块 SE 基增益 + 档位修正, 0, 4700)`
/// 一次合成。分开夹会让负修正（如 SE 档位 4/5 的 `-940` / `-1880`）被先夹
/// 成满音量、抵不掉运行期基增益（默认 658），结果比原版小约 6.6 dB；
/// 档位 0 的 `658 + 4699` 也会被乘成 -53.6 dB 而不是夹到 -47 dB。
pub fn effective_amplitude(channel: Option<super::AudioChannel>, gain: i32) -> f32 {
    match channel {
        Some(ch) if super::is_channel_muted(ch) => 0.0,
        Some(ch) => {
            let combined = super::runtime_gain(ch)
                .saturating_add(gain)
                .clamp(0, -gain::MIN_ATTENUATION_CB);
            gain::gain_to_amplitude(combined)
        }
        None => gain::gain_to_amplitude(gain),
    }
}

/// 同 [`run`]，当 `channel` 为 `Some` 时每个缓冲都会实时读取全局运行期音量与静音状态。
pub fn run_for_channel<S, C>(
    sink: &mut S,
    source: &mut C,
    opts: &PlayOptions,
    channel: Option<super::AudioChannel>,
) -> Result<PlayStats, AudioError>
where
    S: PcmSink,
    C: ChunkSource,
{
    let sample_rate = source.sample_rate();

    let mut stats = PlayStats::default();
    let mut filled = 0usize; // 当前缓冲已填字节
    let mut filled_frames = 0usize; // 当前缓冲已填帧
    let mut elapsed_frames: u64 = 0; // 这一遍已经吐了多少帧（淡变要用）
    let mut exhausted = false;

    // 残留样本：上一块没塞进缓冲的尾部。**至多一块**，常数内存。
    //
    // 这个 `Vec` 的容量跨块复用（`clear` + `extend_from_slice`），
    // 不每块重新分配。早期版本写 `carry = c`（直接接管 `next_chunk` 的 Vec），
    // 每块都要新分配一次 4082 字节 —— 2156 块下来实测让进程私有内存
    // 多涨了 320 KiB（堆碎片）。容量复用后这个数字应接近 0。
    let mut carry: Vec<i16> = Vec::new();
    let mut carry_at = 0usize; // 已从 carry 取出多少帧

    // 淡变取值：给定「这一遍已吐了多少帧」，返回包络。
    let level_at = |frames_done: u64| -> f32 {
        match opts.fade_in {
            None => 1.0,
            Some(f) => {
                let secs = if sample_rate == 0 {
                    0.0
                } else {
                    frames_done as f32 / sample_rate as f32
                };
                f.level(secs)
            }
        }
    };

    // ---- 停止淡出（原版 `StopWave` 的 100ms，`docs/38` §4.7(B)）----
    //
    // `fade_out_frames` 是这段衰减尾巴的总帧数；`stop_fade_done` 是
    // 「已经开始淡出，且已经淡了多少帧」。两者同时为 `Some` 才算在淡出。
    let fade_out_frames: Option<u64> = opts.fade_out.map(|f| {
        if sample_rate == 0 {
            0
        } else {
            (f64::from(f.duration_ms()) / 1000.0 * f64::from(sample_rate)).round() as u64
        }
    });
    let mut stop_fade_done: Option<u64> = None;
    // 淡出包络：`1 - sin(π/2·t/dur)`，与淡入是同一套曲线的镜像。
    let stop_level = |frames_done: u64| -> f32 {
        match opts.fade_out {
            None => 1.0,
            Some(f) => {
                let secs = if sample_rate == 0 {
                    0.0
                } else {
                    frames_done as f32 / sample_rate as f32
                };
                f.level(secs)
            }
        }
    };

    'outer: loop {
        if let Some(max) = opts.max_frames {
            if stats.frames >= max {
                break;
            }
        }
        // 外部请求停止（`--title` 关窗 / `--adv` 换曲）：在缓冲边界处理，
        // 最多晚一个缓冲（46 ms），不会卡住进程退出。
        //
        // 配了 `fade_out` 时**不能立刻 break** —— 那样是满幅硬切（听感是「咔」）。
        // 原版 `StopWave` 是先用 100ms 斜坡推到 -4700 再停，这里等价：
        // 进入「淡出尾巴」状态继续吐 `fade_out_frames` 帧，淡完才退出。
        if source.should_stop() {
            let total = fade_out_frames.unwrap_or(0);
            match stop_fade_done {
                None if total == 0 => break,
                None => stop_fade_done = Some(0),
                // 还在淡，继续吐
                Some(done) if done < total => {}
                // 淡完了
                Some(_) => break,
            }
        }

        let gain_amp = effective_amplitude(channel, opts.gain);

        // 借一个固定大小的缓冲。它的大小由设备决定（= [`BUFFER_BYTES`]），
        // 引擎没有任何途径让它变大 —— 内存上界在这里被钉死。
        let buf = sink.free_buffer(BUFFER_BYTES)?;

        // 把 PCM 填进这个缓冲，直到填满 / 源到底 / 到帧上限。
        loop {
            if filled == BUFFER_BYTES {
                break;
            }
            if let Some(max) = opts.max_frames {
                if stats.frames + filled_frames as u64 >= max {
                    break;
                }
            }
            // 淡出尾巴剩多少帧：淡完就不要再解码了（解码出来的也放不出去）。
            //
            // 这里只比 `done`，**不能**加 `filled_frames` —— `done` 在下面
            // 每 `take` 一次就同步累加，已经包含当前缓冲里已填的部分。
            // 两者相加会把进度算成两倍，100ms 的尾巴会缩成 50ms。
            if let (Some(done), Some(total)) = (stop_fade_done, fade_out_frames) {
                if done >= total {
                    break;
                }
            }

            // 优先消费上一块剩下的尾部。
            let have_carry = carry_at < carry.len();
            if !have_carry {
                match source.next_chunk()? {
                    Some(c) => {
                        // 搬运而不是接管：`carry` 的容量留着下一块继续用。
                        // 每块接管一个新 Vec 会让堆在 4082 字节附近反复切分，
                        // 100 秒下来私有内存会多涨几百 KiB（实测 320 KiB）。
                        carry.clear();
                        carry.extend_from_slice(&c);
                        carry_at = 0;
                    }
                    None => {
                        if opts.looping {
                            source.restart()?;
                            // 循环回到开头时这一遍的计时归零 ——
                            // 原版每次 `PlayWave` 的淡入都重新起算（`sub_62042A00` 重设起点）。
                            elapsed_frames = 0;
                            continue;
                        }
                        exhausted = true;
                        break;
                    }
                }
                if carry.is_empty() {
                    // 空块：跳过，别死循环。
                    continue;
                }
            }

            let remain_chunk = carry.len() - carry_at;
            let room_frames = (BUFFER_BYTES - filled) / BYTES_PER_FRAME;
            let mut take = remain_chunk.min(room_frames);
            // 帧上限可能比这更紧。
            if let Some(max) = opts.max_frames {
                let already = stats.frames + filled_frames as u64;
                let allow = max.saturating_sub(already);
                take = take.min(usize::try_from(allow).unwrap_or(usize::MAX));
                if take == 0 {
                    break;
                }
            }
            // 淡出尾巴也不能越过终点：否则最后一个缓冲会在 100ms 之外
            // 继续按 `level(>=dur) = 0` 写成静音，白白多播几毫秒空气。
            if let (Some(done), Some(total)) = (stop_fade_done, fade_out_frames) {
                let allow = total.saturating_sub(done);
                take = take.min(usize::try_from(allow).unwrap_or(usize::MAX));
                if take == 0 {
                    break;
                }
            }

            let slice = &carry[carry_at..carry_at + take];
            let start = level_at(elapsed_frames);
            let end = level_at(elapsed_frames + take as u64);
            // 淡出尾巴期间再叠一层停止包络。两个包络**相乘**而不是取小：
            // 淡入还没走完就被要求停止时，样本必须同时满足「淡入曲线」
            // 和「淡出曲线」，乘起来是唯一保证单调趋零的合成方式
            // （取 min 会在淡入上升段跟着上升，听感上是先响一下再收）。
            let dst = &mut buf[filled..filled + take * BYTES_PER_FRAME];
            match (stop_fade_done, fade_out_frames) {
                (Some(done), Some(_)) => {
                    let s0 = stop_level(done);
                    let s1 = stop_level(done + take as u64);
                    gain::write_pcm_ramped(dst, slice, gain_amp, start * s0, end * s1);
                }
                _ => gain::write_pcm_ramped(dst, slice, gain_amp, start, end),
            }

            filled += take * BYTES_PER_FRAME;
            filled_frames += take;
            elapsed_frames += take as u64;
            carry_at += take;
            if let Some(done) = stop_fade_done.as_mut() {
                *done += take as u64;
            }
        }

        if filled > 0 {
            sink.submit(filled, filled_frames)?;
            stats.buffers += 1;
            stats.bytes += filled as u64;
            stats.frames += filled_frames as u64;
            filled = 0;
            filled_frames = 0;
        }

        if exhausted {
            break 'outer;
        }
    }

    sink.drain()?;
    stats.passes = source.passes();
    Ok(stats)
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    /// 记账 sink：不碰设备，池子预分配，能自证「引擎借到多少」。
    ///
    /// 这就是内存上界的**可执行证明**：引擎只能从 `free_buffer` 拿到
    /// 池子里的固定缓冲，多一个字节都拿不到。
    ///
    /// # 为什么每次 `submit` 都存一份快照
    ///
    /// 缓冲池只有 4 个槽、会轮转复用。播放结束后去读 `pool` 看到的是
    /// **最后 4 个**缓冲，而不是「淡入刚开始那一刻」的缓冲 ——
    /// 早期版本就是这么误判「淡入没生效」的。所以要断言某个时刻的内容，
    /// 必须在那个时刻当场快照。
    struct CountingSink {
        pool: Vec<Vec<u8>>,
        free: Vec<usize>,
        current: Option<usize>,
        in_flight: usize,
        peak_in_flight: usize,
        submitted: Vec<usize>,
        submitted_frames: Vec<usize>,
        /// 每次提交时缓冲里的前若干样本（快照）。
        submitted_head: Vec<Vec<i16>>,
        drained: bool,
    }

    /// 快照保留多少个样本：一个缓冲 2048 帧，全留也才 4 KiB × 提交次数。
    /// 测试里提交次数最多几百，这是测试代码，不必抠内存。
    const SNAPSHOT_FRAMES: usize = DEFAULT_FRAMES_PER_BUFFER;

    impl CountingSink {
        fn new(slots: usize, buffer_bytes: usize) -> Self {
            Self {
                pool: (0..slots).map(|_| vec![0u8; buffer_bytes]).collect(),
                free: (0..slots).rev().collect(),
                current: None,
                in_flight: 0,
                peak_in_flight: 0,
                submitted: Vec::new(),
                submitted_frames: Vec::new(),
                submitted_head: Vec::new(),
                drained: false,
            }
        }

        fn total_bytes(&self) -> usize {
            self.submitted.iter().sum()
        }

        /// 第 `idx` 次提交的样本快照。
        fn head_of(&self, idx: usize) -> &[i16] {
            &self.submitted_head[idx]
        }

        /// 所有提交里出现过的最大绝对样本值。
        fn peak_over_all(&self) -> u16 {
            self.submitted_head
                .iter()
                .flatten()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap_or(0)
        }
    }

    impl PcmSink for CountingSink {
        fn free_buffer(&mut self, buffer_bytes: usize) -> Result<&mut [u8], AudioError> {
            while self.free.is_empty() {
                // 没有空闲槽 = 设备还没播完。测试里直接「播完最老的那个」。
                self.in_flight = self.in_flight.saturating_sub(1);
                self.free.push(0);
            }
            let idx = self.free.pop().unwrap();
            assert_eq!(
                self.pool[idx].len(),
                buffer_bytes,
                "池子槽位大小必须与引擎要求一致（引擎不许要求更大的缓冲）"
            );
            self.in_flight += 1;
            self.peak_in_flight = self.peak_in_flight.max(self.in_flight);
            self.current = Some(idx);
            Ok(&mut self.pool[idx])
        }

        fn submit(&mut self, len: usize, frames: usize) -> Result<(), AudioError> {
            assert_eq!(len, frames * BYTES_PER_FRAME, "字节数必须等于帧数×2");
            let idx = self.current.expect("submit 前必有 free_buffer");
            let snapshot: Vec<i16> = self.pool[idx][..len]
                .chunks_exact(2)
                .take(SNAPSHOT_FRAMES)
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect();
            self.submitted.push(len);
            self.submitted_frames.push(frames);
            self.submitted_head.push(snapshot);
            Ok(())
        }

        fn drain(&mut self) -> Result<(), AudioError> {
            self.drained = true;
            self.in_flight = 0;
            Ok(())
        }
    }

    /// 合成源：产生锯齿波，可循环。
    ///
    /// 振幅上限 1500（远小于 i16 满刻度），这样增益/淡变生效后还能分辨。
    struct SynthSource {
        sample_rate: u32,
        frames_left: u64,
        chunk: usize,
        phase: i32,
        restarts: u32,
        looping: bool,
        total_per_pass: u64,
        pass_no: u32,
    }

    impl SynthSource {
        fn new(frames: u64, sample_rate: u32, looping: bool) -> Self {
            Self {
                sample_rate,
                frames_left: frames,
                chunk: 2041,
                phase: 0,
                restarts: 0,
                looping,
                total_per_pass: frames,
                pass_no: 1,
            }
        }
    }

    impl ChunkSource for SynthSource {
        fn sample_rate(&self) -> u32 {
            self.sample_rate
        }

        fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
            if self.frames_left == 0 {
                return Ok(None);
            }
            let n = (self.chunk as u64).min(self.frames_left) as usize;
            let mut v = Vec::with_capacity(n);
            for _ in 0..n {
                self.phase = (self.phase + 97) % 3000;
                v.push((self.phase - 1500) as i16);
            }
            self.frames_left -= n as u64;
            Ok(Some(v))
        }

        fn restart(&mut self) -> Result<(), AudioError> {
            assert!(self.looping, "非循环时引擎不许调 restart");
            self.restarts += 1;
            self.pass_no += 1;
            self.frames_left = self.total_per_pass;
            Ok(())
        }

        fn passes(&self) -> u32 {
            self.pass_no
        }
    }

    /// **核心**：100 秒（4,410,000 帧）的流，同时在飞的缓冲数必须恒定为池容量。
    ///
    /// 这是「不随文件大小线性增长」的可执行版本：
    /// 4.4 MB 的 title.wav 与 440 MB 的合成流，峰值驻留完全一样。
    #[test]
    fn peak_in_flight_is_constant_regardless_of_length() {
        let slots = DEFAULT_BUFFER_COUNT;

        for total_frames in [44_100u64, 441_000, 4_410_000] {
            let mut sink = CountingSink::new(slots, BUFFER_BYTES);
            let mut src = SynthSource::new(total_frames, 44100, false);
            let stats = run(&mut sink, &mut src, &PlayOptions::default()).unwrap();

            assert_eq!(stats.frames, total_frames, "帧数不能丢");
            assert_eq!(
                sink.peak_in_flight, slots,
                "同时驻留的缓冲数必须恒等于池容量 {slots}（{total_frames} 帧时是 {}）",
                sink.peak_in_flight
            );
            assert!(
                sink.pool.iter().all(|b| b.len() == BUFFER_BYTES),
                "每个缓冲必须还是启动时的 {BUFFER_BYTES} 字节"
            );
            assert!(sink.drained, "收尾必须 drain");
        }
    }

    /// 总字节数 = 总帧数 × 2，且**每次**提交都不超过一个缓冲。
    #[test]
    fn bytes_match_frames_and_buffers_are_bounded() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(10_000, 44100, false);
        let stats = run(&mut sink, &mut src, &PlayOptions::default()).unwrap();

        assert_eq!(stats.bytes, 10_000 * 2, "总字节 = 帧 × 2");
        assert_eq!(sink.total_bytes(), 10_000 * 2, "sink 收到的必须一致");
        assert!(
            sink.submitted.iter().all(|&b| b <= BUFFER_BYTES),
            "任何一次提交都不得超过缓冲大小 {BUFFER_BYTES}"
        );
        // 10,000 帧 / 2048 = 4.88 → 5 个缓冲（最后一个不满）
        assert_eq!(stats.buffers, 5, "应当 5 次提交");
        assert_eq!(*sink.submitted_frames.last().unwrap(), 10_000 - 4 * 2048);
    }

    /// 循环：1000 帧的源循环 3 遍，总帧数正好 3 倍，
    /// 且 `restart` 只在到底时调（不是每块都重开）。
    #[test]
    fn looping_repeats_source_exactly() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(1000, 44100, true);
        let opts = PlayOptions {
            looping: true,
            max_frames: Some(3000),
            ..PlayOptions::default()
        };
        let stats = run(&mut sink, &mut src, &opts).unwrap();
        assert_eq!(stats.frames, 3000, "3 遍 × 1000 帧");
        assert_eq!(stats.passes, 3, "循环计数");
        assert_eq!(src.restarts, 2, "1000 帧只够 1 遍时，播 3 遍要重开 2 次");
    }

    /// `max_frames` 是**硬**上限：只播前 0.1 秒就必须只提交 4410 帧。
    #[test]
    fn max_frames_limits_exactly() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(4_410_000, 44100, false);
        let opts = PlayOptions {
            max_frames: Some(4410),
            ..PlayOptions::default()
        };
        let stats = run(&mut sink, &mut src, &opts).unwrap();
        assert_eq!(stats.frames, 4410, "恰好 0.1 秒");
        assert_eq!(stats.bytes, 8820);
        assert!((stats.duration_secs(44100) - 0.1).abs() < 1e-9);
    }

    /// 增益 -47dB（clamp 下界）时输出几乎全零但**不是**全零
    /// （原版 `-4700` 是「无声阈值」而不是硬静音，见 `docs/38` §3.4）。
    #[test]
    fn min_gain_is_nearly_but_not_exactly_silent() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(2048, 44100, false);
        let opts = PlayOptions {
            gain: 4700,
            ..PlayOptions::default()
        };
        run(&mut sink, &mut src, &opts).unwrap();

        let peak = sink.peak_over_all();
        // 源振幅 1500 × 10^(-4700/2000) = 1500 × 0.00447 ≈ 6.7 → 7
        assert!(
            (1..=10).contains(&peak),
            "-47dB 时峰值应在 1..=10（不是 0，也不是原幅 1500），实际 {peak}"
        );
    }

    /// 增益 0（满音量）时输出必须与源**逐样本相同**（不打折、不四舍五入）。
    #[test]
    fn zero_gain_is_bit_exact() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(2041, 44100, false);
        let expected: Vec<i16> = {
            let mut s = SynthSource::new(2041, 44100, false);
            let mut out = Vec::new();
            while let Some(c) = s.next_chunk().unwrap() {
                out.extend_from_slice(&c);
            }
            out
        };
        run(&mut sink, &mut src, &PlayOptions::default()).unwrap();
        let got = sink.head_of(0);
        assert_eq!(&got[..expected.len()], &expected[..], "满音量必须逐样本相同");
    }

    /// 淡入必须真的作用到输出上：**第一次提交**的峰值远小于满幅。
    ///
    /// 第一次提交对应 t ∈ [0, 46ms)，sin(π/2 · 0.046/1.0) ≈ 0.072，
    /// 所以 1500 振幅的源这时峰值应 < 375（早期的 `pool[0]` 写法会误读）。
    #[test]
    fn fade_in_attenuates_the_start() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(44100, 44100, false); // 1 秒
        let opts = PlayOptions {
            fade_in: Some(Fade::fade_in(1000)),
            ..PlayOptions::default()
        };
        run(&mut sink, &mut src, &opts).unwrap();

        let first = sink
            .head_of(0)
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(
            first < 1500 / 4,
            "淡入起点应显著衰减（sin 包络下峰值应 < 375），实际 {first}"
        );
        // 最后一段（t≈1s）应该回到满幅附近
        let last = sink
            .submitted_head
            .last()
            .unwrap()
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap_or(0);
        assert!(
            last > 1500 / 2,
            "淡入结束后应回到满幅附近，实际 {last}"
        );
    }

    /// 块比缓冲大时必须**残留 carry 而不是丢样本**。
    ///
    /// 这不是假想情况：`title.wav` 的 IMA ADPCM 一块正好解出 **2041 帧**，
    /// 而缓冲是 2048 帧 —— 一块填完剩 7 帧，下一块（2041）塞不下。
    /// 早期版本在这里报错，实测直接导致「播不出来」。
    #[test]
    fn oversized_chunk_is_carried_not_lost() {
        /// 每块 2041 帧（与真实 `title.wav` 一致），共 10 块。
        struct RealisticSource {
            blocks_left: usize,
        }
        impl ChunkSource for RealisticSource {
            fn sample_rate(&self) -> u32 {
                44100
            }
            fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
                if self.blocks_left == 0 {
                    return Ok(None);
                }
                self.blocks_left -= 1;
                Ok(Some(vec![7i16; 2041]))
            }
            fn restart(&mut self) -> Result<(), AudioError> {
                Ok(())
            }
        }
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = RealisticSource { blocks_left: 10 };
        let stats = run(&mut sink, &mut src, &PlayOptions::default()).unwrap();

        assert_eq!(stats.frames, 10 * 2041, "一块都不能丢");
        assert_eq!(stats.bytes, 10 * 2041 * 2);
        // 每次提交的**全部**样本都必须是 7（证明 carry 拼回去时没有错位/丢样本）
        for idx in 0..sink.submitted.len() {
            for &s in sink.head_of(idx) {
                assert_eq!(s, 7, "第 {idx} 次提交出现了非源数据");
            }
        }
        // 提交的帧数总和必须精确等于源总帧数（不是 round up 到缓冲边界）
        let total: usize = sink.submitted_frames.iter().sum();
        assert_eq!(total, 10 * 2041);
    }

    /// 空源（0 帧）必须干净收尾，不写空缓冲、不死循环。
    #[test]
    fn empty_source_submits_nothing() {
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(0, 44100, false);
        let stats = run(&mut sink, &mut src, &PlayOptions::default()).unwrap();
        assert_eq!(stats.buffers, 0, "不许提交空缓冲（waveOut 会拒绝 0 长度）");
        assert_eq!(stats.bytes, 0);
        assert!(sink.drained);
    }

    /// 源吐空块时不能死循环。
    #[test]
    fn empty_chunks_do_not_hang() {
        struct EmptyThenDone {
            left: usize,
        }
        impl ChunkSource for EmptyThenDone {
            fn sample_rate(&self) -> u32 {
                44100
            }
            fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
                if self.left == 0 {
                    return Ok(None);
                }
                self.left -= 1;
                Ok(Some(Vec::new()))
            }
            fn restart(&mut self) -> Result<(), AudioError> {
                Ok(())
            }
        }
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = EmptyThenDone { left: 3 };
        let stats = run(&mut sink, &mut src, &PlayOptions::default()).unwrap();
        assert_eq!(stats.buffers, 0);
    }

    /// `should_stop` 必须能在**下一个缓冲边界**就生效，而不是等到播完。
    ///
    /// `--title` 关窗时靠这条：如果引擎只在「源到底」时检查停止标志，
    /// 循环播放的 BGM 会永远不退出，进程只能被强杀。
    ///
    /// # 为什么断言「置位后还取了几个块」而不是「过了多少毫秒」
    ///
    /// 测试里的 sink 不碰设备，取块是纯内存操作，一秒能跑上万个缓冲。
    /// 用墙钟时间断言的话，一个「50ms 后置位」的测试会看到几百个缓冲，
    /// 看起来像「标志生效很慢」—— 那测的是假 sink 的速度，不是引擎的延迟。
    #[test]
    fn stop_flag_exits_within_one_buffer() {
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::Arc;

        struct StoppableSource {
            stop: Arc<AtomicBool>,
            /// 停止标志置位之后又服务了几个块。
            after_stop: Arc<AtomicU32>,
            /// 一共服务了几个块。
            served: u32,
        }
        impl ChunkSource for StoppableSource {
            fn sample_rate(&self) -> u32 {
                44100
            }
            fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, AudioError> {
                if self.stop.load(Ordering::Relaxed) {
                    self.after_stop.fetch_add(1, Ordering::Relaxed);
                }
                self.served += 1;
                // 每块 2041 帧（真实 title.wav 的块大小）。
                Ok(Some(vec![1i16; 2041]))
            }
            fn restart(&mut self) -> Result<(), AudioError> {
                Ok(())
            }
            fn should_stop(&self) -> bool {
                self.stop.load(Ordering::Relaxed)
            }
        }

        let stop = Arc::new(AtomicBool::new(false));
        let after_stop = Arc::new(AtomicU32::new(0));
        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        // 无限循环的源：**只能**靠停止标志退出（否则这个测试会挂死）。
        let mut src = StoppableSource {
            stop: Arc::clone(&stop),
            after_stop: Arc::clone(&after_stop),
            served: 0,
        };
        let opts = PlayOptions {
            looping: true,
            ..PlayOptions::default()
        };

        let stopper = {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                // 让引擎先跑起来，再置位。
                std::thread::sleep(std::time::Duration::from_millis(20));
                stop.store(true, Ordering::Relaxed);
            })
        };
        let stats = run(&mut sink, &mut src, &opts).unwrap();
        stopper.join().unwrap();

        assert!(stats.buffers > 0, "置位前应该已经播了一些");
        assert!(sink.drained, "停止后仍要 drain");
        // 检查点在 `'outer` 循环顶部，所以置位后最多把**当前这一个**缓冲填完：
        // 4096 字节 / 2041 帧一块 → 一个缓冲最多再取 2 块。
        let extra = after_stop.load(Ordering::Relaxed);
        assert!(
            extra <= 3,
            "停止标志生效太慢：置位后又取了 {extra} 个块（应 ≤ 3，即不超过当前缓冲）"
        );
    }

    /// `PlayStats::duration_secs` 的边界：采样率 0 不能除零。
    #[test]
    fn duration_handles_zero_sample_rate() {
        let s = PlayStats {
            frames: 100,
            ..PlayStats::default()
        };
        assert_eq!(s.duration_secs(0), 0.0);
        assert!((s.duration_secs(50) - 2.0).abs() < 1e-9);
    }

    /// `apply_gas_settings` 的衰减与静音必须与 `opts.gain`（`Gains`）共同作用于 ADV 通道。
    #[test]
    fn config_volume_reaches_adv_channel() {
        use super::super::{apply_gas_settings, AudioChannel, TEST_AUDIO_LOCK};

        let _guard = TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct RestoreGuard;
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                apply_gas_settings(&fmt_save::GasSettings::default());
            }
        }
        let _restore = RestoreGuard;

        // ① 满音量 GAS1 + opts.gain = 700（Gains::DEFAULT.bgm）：opts.gain 必须生效。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_a: 0,
            volume_b: 0,
            volume_c: 0,
            unknown_18: 0,
            unknown_20: 0,
            unknown_28: 0,
            ..fmt_save::GasSettings::default()
        });
        let bgm_default_amp = effective_amplitude(Some(AudioChannel::Bgm), gain::DEFAULT_BGM_GAIN);
        assert!(
            (bgm_default_amp - gain::gain_to_amplitude(gain::DEFAULT_BGM_GAIN)).abs() < 1e-6,
            "GAS1=0 时应保留 opts.gain={} 的衰减，实际 {bgm_default_amp}",
            gain::DEFAULT_BGM_GAIN
        );

        // ② GAS1 衰减必须叠加到 Bgm / Voice / Se 三个通道上。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_a: 2000,
            volume_b: 1500,
            volume_c: 1200,
            unknown_18: 0,
            unknown_20: 0,
            unknown_28: 0,
            ..fmt_save::GasSettings::default()
        });
        let amp_bgm = effective_amplitude(Some(AudioChannel::Bgm), gain::DEFAULT_BGM_GAIN);
        let expected_bgm =
            gain::gain_to_amplitude(2000) * gain::gain_to_amplitude(gain::DEFAULT_BGM_GAIN);
        assert!((amp_bgm - expected_bgm).abs() < 1e-6);
        assert!(amp_bgm < bgm_default_amp, "CONFIG 衰减后振幅必须更小");

        let amp_voice = effective_amplitude(Some(AudioChannel::Voice), gain::DEFAULT_VOICE_GAIN);
        let expected_voice =
            gain::gain_to_amplitude(1500) * gain::gain_to_amplitude(gain::DEFAULT_VOICE_GAIN);
        assert!((amp_voice - expected_voice).abs() < 1e-6);

        let amp_se = effective_amplitude(Some(AudioChannel::Se), gain::DEFAULT_SE_GAIN);
        let expected_se =
            gain::gain_to_amplitude(1200) * gain::gain_to_amplitude(gain::DEFAULT_SE_GAIN);
        assert!((amp_se - expected_se).abs() < 1e-6);

        // ③ 静音标志必须将各通道有效振幅压成 0.0，并在真实播放循环里输出全零样本。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_a: 0,
            volume_b: 0,
            volume_c: 0,
            unknown_18: 1,
            unknown_20: 1,
            unknown_28: 1,
            ..fmt_save::GasSettings::default()
        });
        assert_eq!(effective_amplitude(Some(AudioChannel::Bgm), 0), 0.0);
        assert_eq!(effective_amplitude(Some(AudioChannel::Voice), 0), 0.0);
        assert_eq!(effective_amplitude(Some(AudioChannel::Se), 0), 0.0);

        let mut sink = CountingSink::new(DEFAULT_BUFFER_COUNT, BUFFER_BYTES);
        let mut src = SynthSource::new(2048, 44100, false);
        let opts = PlayOptions {
            gain: gain::DEFAULT_BGM_GAIN,
            ..PlayOptions::default()
        };
        run_for_channel(&mut sink, &mut src, &opts, Some(AudioChannel::Bgm)).unwrap();
        assert_eq!(sink.peak_over_all(), 0, "静音时 BGM 通道输出必须全零");
    }

    /// SE 档位修正必须与运行期基增益**单次合成**后才夹位（原版 `sub_41FB00`：
    /// `clamp(配置块 SE 基增益 + 档位修正, 0, 4700)`），不能两边分别夹位再相乘。
    ///
    /// 分开夹的旧实现下，默认基增益 658 时档位 0/4/5 都比原版小约 6.6 dB：
    /// 档位 4/5 的负修正先被夹成满音量、抵不掉 658；档位 0 被乘成
    /// `658 + 4699 = 5357` 厘贝衰减，而不是夹到 4700。
    #[test]
    fn se_volume_level_combines_with_runtime_gain_before_clamp() {
        use super::super::{
            adv_audio::se_volume_level_gain, apply_gas_settings, AudioChannel, TEST_AUDIO_LOCK,
        };

        let _guard = TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct RestoreGuard;
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                apply_gas_settings(&fmt_save::GasSettings::default());
            }
        }
        let _restore = RestoreGuard;

        // 默认运行期 SE 基增益 658：六档逐档对单次合成公式。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_c: gain::DEFAULT_SE_GAIN,
            unknown_28: 0,
            ..fmt_save::GasSettings::default()
        });
        for level in 0..=5u8 {
            let combined = (gain::DEFAULT_SE_GAIN + se_volume_level_gain(level)).clamp(0, 4700);
            let amp = effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(level));
            assert_eq!(
                amp,
                gain::gain_to_amplitude(combined),
                "档位 {level} 应为 clamp(658 + {}, 0, 4700) = {combined}",
                se_volume_level_gain(level)
            );
        }
        // 三个曾经偏小的档位单独钉住，防止公式与实现一起漂移。
        assert_eq!(
            effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(0)),
            gain::gain_to_amplitude(4700),
            "档位 0：658 + 4699 夹到 4700（-47 dB），不是 -53.6 dB"
        );
        assert_eq!(
            effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(4)),
            1.0,
            "档位 4：658 - 940 夹到 0 = 满音量"
        );
        assert_eq!(
            effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(5)),
            1.0,
            "档位 5：658 - 1880 夹到 0 = 满音量"
        );

        // 非默认运行期基增益同样先相加：3000 - 1880 = 1120，不夹位。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_c: 3000,
            unknown_28: 0,
            ..fmt_save::GasSettings::default()
        });
        assert_eq!(
            effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(5)),
            gain::gain_to_amplitude(1120)
        );

        // 静音仍压过一切档位修正。
        apply_gas_settings(&fmt_save::GasSettings {
            volume_c: gain::DEFAULT_SE_GAIN,
            unknown_28: 1,
            ..fmt_save::GasSettings::default()
        });
        assert_eq!(
            effective_amplitude(Some(AudioChannel::Se), se_volume_level_gain(5)),
            0.0
        );
    }
}
