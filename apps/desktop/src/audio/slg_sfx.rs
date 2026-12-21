//! SLG 0x1002 真实切片的战斗音效（**仅 `debug-tools` 的 m2watch / m2battle 调试沙箱**使用）。
//!
//! # 真实资源（只读 `D:\ga\Dat\gadat012.pak`，不解包、不回封、不落盘）
//!
//! | 原版 | SE | 符号（`SPAPARAM`） | `SLG_SE.tbl` 组 | 波形 | 现状 |
//! |---|---|---|---|---|---|
//! | 发射 `sub_457890`（`Q+340`） | 20 | `#216` → 符号 20 | 20 | `seb_0712.wav`（hash `0xDFCD8783`） | **全部资源均无此文件** → 如实静默，只打一次日志 |
//! | 命中 `sub_457CA0`（`Q+344`） | 21 | `#217=SLGSE_sparts022_` → 符号 21 | 21 | `seb_0711.wav`（hash `0xDEC75E83`） | `gadat012.pak` 条目 #98，10,842 B RIFF，MS ADPCM 单声道 22050 Hz，0.95 s |
//!
//! 命中时原版 `sub_457CA0` 播 `Q+344`（SE21，击毁同一分支）；SE 描述 `#1=1`
//! 近似「同编号最多 1 个活跃实例」。本模块用**单槽**落实这条语义：
//!
//! * 同一 id 最多一个活跃实例；上一个还在播时先置停止标志（100 ms 淡出），新实例的
//!   后台线程先 `join` 旧线程再开设备 → **严格不并发两个 waveOut 命中音**；
//! * 同一帧（`HIT_DEDUPE_MS` 内）的连续 `play_hit()` 合并为一次（m2battle 六舰同帧
//!   命中只响一次）。
//!
//! # 非阻塞 / 失败降级
//!
//! `play_hit()` 只做「缓存样本 + 起/停线程」，**不**在渲染线程上打开设备（`waveOutOpen`
//! 在没有声卡/被独占时可能阻塞）。线程自己打开 `waveOut`、播放、关设备；失败只打一次
//! `[SLG-SFX]` 警告并静默，不影响渲染 / 规则 / PASS。`Drop` 停止并 `join` 线程。
//!
//! 发射音 SE20 的文件在真实资源里不存在，**绝不用假音替代**；`play_start()` 只记一次
//! `[SLG-SFX] se20 missing seb_0712.wav → silent`，不伪造播放。

// 本模块仅在 debug-tools 下编译；真实资源期望常量与诊断访问器有些只被单测/日志使用。
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use asset_source::AssetKey;
use fmt_audio::{riff, BlockReader};
use fmt_slg::SlgSeTable;

use super::gain;
use super::library::Library;
use super::player::{self, ChunkSource, PlayOptions};

/// `SLG_SE.tbl` 在只读容器里的名字。
pub const SE_TABLE: &str = "SLG_SE.tbl";

/// 命中音 SE 编号：`SPAPARAM #217=SLGSE_sparts022_` → 符号表编号 21 → `SLG_SE.tbl` 组 21。
pub const HIT_SE_ID: u32 = 21;

/// 命中音回退文件名（真实表读不到时按资源名直取）。
pub const HIT_FILE_FALLBACK: &str = "seb_0711.wav";

/// 发射音 SE 编号：`SPAPARAM #216` → 符号 20 → `SLG_SE.tbl` 组 20。
pub const START_SE_ID: u32 = 20;

/// 发射音文件名：真实资源里**不存在**（只用于静默日志，不伪造播放）。
pub const START_FILE: &str = "seb_0712.wav";

/// `nametable::filehash("seb_0711.wav")`（`gadat012.pak` 条目 #98）。
pub const HIT_FILE_HASH: u32 = 0xDEC7_5E83;

/// 真实命中音 RIFF 字节数（`gadat012.pak` 条目 #98，未压缩）。
pub const HIT_FILE_BYTES: usize = 10_842;

/// 真实命中音采样率（MS ADPCM 单声道 22050 Hz）。
pub const HIT_SAMPLE_RATE: u32 = 22_050;

/// 真实命中音解码后的单声道样本数（`fact` 声明）。
pub const HIT_SAMPLES: usize = 20_940;

/// `SLG_SE.tbl` 组 21 的 `#1`（同编号活跃实例上限；实测 `1`）。
pub const HIT_MAX_INSTANCES: i32 = 1;

/// 同一 id 短去重窗口（毫秒）：窗口内连续 `play_hit()` 合并（六舰同帧命中只响一次）。
pub const HIT_DEDUPE_MS: u64 = 60;

/// 被新命中顶替时的停止淡出（毫秒；原版 `StopWave` 内置 100 ms）。
pub const HIT_STOP_FADE_OUT_MS: u32 = super::STOP_FADE_OUT_MS;

/// 发射音缺失的唯一日志行（只打一次；不伪造播放）。
pub const START_MISSING_LOG: &str = "[SLG-SFX] se20 missing seb_0712.wav → silent";

/// 从容器里小资源整块读取（`SLG_SE.tbl` 与 10,842 B 的命中 wav；有 `max` 硬上限）。
fn read_small(lib: &Library, name: &str, max: usize) -> Result<Vec<u8>, String> {
    let key = AssetKey::path(name);
    let (src, key) = lib
        .locate(&key)
        .ok_or_else(|| format!("容器里找不到 {name}"))?;
    src.read_small(&key, max)
        .map_err(|e| format!("{name}: {e}"))
}

/// `SLG_SE.tbl` 的真实解析结果：SE 21 的文件名 + `#1`（活跃实例上限）。
///
/// 纯函数（只吃字节），不碰容器/声卡，测试可直接喂真表字节钉住映射。
pub fn resolve_hit_from_se_table(table_bytes: &[u8]) -> Result<(String, i32), String> {
    let table = SlgSeTable::parse(table_bytes).map_err(|e| format!("SLG_SE.tbl 解析失败：{e}"))?;
    let def = table
        .get(HIT_SE_ID)
        .ok_or_else(|| format!("SLG_SE.tbl 缺组 #{HIT_SE_ID}"))?;
    let file = def.file.trim().to_ascii_lowercase();
    if file.is_empty() {
        return Err(format!("SLG_SE.tbl 组 #{HIT_SE_ID} 的 #0 文件名为空"));
    }
    let max_instances = def.field_i32(0).unwrap_or(-1);
    Ok((file, max_instances))
}

/// `SLG_SE.tbl` 里 SE 20（发射音）的文件名（只用于日志核对；资源缺失不播放）。
pub fn resolve_start_from_se_table(table_bytes: &[u8]) -> Result<String, String> {
    let table = SlgSeTable::parse(table_bytes).map_err(|e| format!("SLG_SE.tbl 解析失败：{e}"))?;
    let def = table
        .get(START_SE_ID)
        .ok_or_else(|| format!("SLG_SE.tbl 缺组 #{START_SE_ID}"))?;
    let file = def.file.trim().to_ascii_lowercase();
    if file.is_empty() {
        return Err(format!("SLG_SE.tbl 组 #{START_SE_ID} 的 #0 文件名为空"));
    }
    Ok(file)
}

/// 已解码的真实命中音（单声道 i16 样本缓存；约 42 KiB，短音一次解码后复用）。
#[derive(Debug, Clone)]
pub struct HitSound {
    /// 真实文件名（来自 `SLG_SE.tbl` 组 21，回退 `seb_0711.wav`）。
    pub file: String,
    /// 原始 RIFF 字节数（真实 10,842）。
    pub source_bytes: usize,
    /// `WAVE_FORMAT_*`（真实 2 = MS ADPCM）。
    pub format_tag: u16,
    /// 源声道数（真实 1）。
    pub channels: u16,
    /// 源采样率（真实 22050 Hz；不做重采样，直接交给 waveOut）。
    pub sample_rate: u32,
    /// 解码后的单声道 i16 样本（真实 20,940 个）。
    pub samples: Vec<i16>,
}

impl HitSound {
    /// 时长（秒）= 样本数 / 采样率（真实 ≈ 0.9497 s）。
    pub fn duration_secs(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.samples.len() as f64 / f64::from(self.sample_rate)
        }
    }

    /// 真实资源摘要（日志/测试用）。
    pub fn describe(&self) -> String {
        let codec = match self.format_tag {
            1 => "PCM".to_owned(),
            2 => "MS ADPCM".to_owned(),
            17 => "IMA ADPCM".to_owned(),
            other => format!("format_tag={other}"),
        };
        format!(
            "hash=0x{:08X}, {} B RIFF, {codec} (tag={}), {} ch, {} Hz, {} samples, {:.3} s",
            nametable::filehash(&self.file),
            self.source_bytes,
            self.format_tag,
            self.channels,
            self.sample_rate,
            self.samples.len(),
            self.duration_secs()
        )
    }
}

/// 用 `fmt-audio` 流式块解码把一个完整 RIFF 缓冲解成单声道 i16 样本。
///
/// 与 `--debug play-audio` 同一解码器（`BlockReader`，tag 2 MS / tag 17 IMA 自动分派）；
/// 这里缓存 0.95 s 短音（20,940 样本）以支持同帧去重后的快速重播。
pub fn decode_hit_wav(bytes: &[u8], file: &str) -> Result<HitSound, String> {
    let info = riff::parse(bytes).map_err(|e| format!("RIFF 解析失败：{e}"))?;
    let end = info
        .data_offset
        .checked_add(info.data_len)
        .ok_or_else(|| "data 范围溢出".to_owned())?;
    if end > bytes.len() {
        return Err(format!("data 超出文件：end={end} > len={}", bytes.len()));
    }
    let data = &bytes[info.data_offset..end];
    let mut reader =
        BlockReader::new(data, info).map_err(|e| format!("BlockReader 构造失败：{e}"))?;
    let sample_rate = reader.sample_rate();
    let channels = reader.channels();
    let mut samples =
        Vec::with_capacity(info.fact_samples.unwrap_or(0).min(1_000_000) as usize);
    while let Some(chunk) = reader
        .next_chunk()
        .map_err(|e| format!("ADPCM 解码失败：{e}"))?
    {
        samples.extend_from_slice(&chunk);
    }
    Ok(HitSound {
        file: file.to_owned(),
        source_bytes: bytes.len(),
        format_tag: info.format.format_tag,
        channels,
        sample_rate,
        samples,
    })
}

/// 一次命中音播放的**实测**结果（日志/测试用；不暴露 `windows-sys` 类型）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HitPlayReport {
    /// 采样率（Hz）。
    pub sample_rate: u32,
    /// 实际提交给设备的缓冲数。
    pub buffers: u64,
    /// 实际提交的字节数。
    pub bytes: u64,
    /// 实际提交的帧数（= 样本数）。
    pub frames: u64,
    /// `waveOutOpen` 返回码（0 = NOERROR）。
    pub open: u32,
    /// `waveOutPrepareHeader` 成功次数。
    pub prepare_ok: u64,
    /// `waveOutWrite` 成功次数。
    pub write_ok: u64,
    /// `waveOutWrite` 失败次数。
    pub write_fail: u64,
    /// `waveOutUnprepareHeader` 成功次数。
    pub unprepare_ok: u64,
    /// `waveOutReset` 返回码。
    pub reset: u32,
    /// `waveOutClose` 返回码。
    pub close: u32,
}

/// 把已解码样本真正送出去的后端。
///
/// 生产实现 = [`WaveOutSink`]（Windows `waveOut`）；测试用记录型假后端验证单槽 /
/// 去重状态机，不依赖真实声卡。
pub trait HitSink: Send + Sync {
    /// 阻塞播放一遍（不循环）；`stop` 置位后在下一个缓冲边界走 100 ms 淡出退出。
    fn play(&self, sound: &HitSound, stop: Arc<AtomicBool>) -> Result<HitPlayReport, String>;
}

/// 生产后端：`audio::waveout` + `audio::player::run_for_channel`（`AudioChannel::Se` 增益/静音）。
pub struct WaveOutSink;

impl HitSink for WaveOutSink {
    #[cfg(target_os = "windows")]
    fn play(&self, sound: &HitSound, stop: Arc<AtomicBool>) -> Result<HitPlayReport, String> {
        use super::{meter, waveout};

        let wave = waveout::WaveOut::open(sound.sample_rate)
            .map_err(|e| format!("waveOutOpen：{e}"))?;
        let mut sink = meter::MeteredSink::new(wave);
        let mut source = SampleSource {
            samples: &sound.samples,
            sample_rate: sound.sample_rate,
            pos: 0,
            stop,
        };
        let opts = PlayOptions {
            gain: 0,
            fade_in: None,
            max_frames: None,
            looping: false,
            fade_out: Some(gain::Fade::fade_out(HIT_STOP_FADE_OUT_MS)),
        };
        let stats = player::run_for_channel(
            &mut sink,
            &mut source,
            &opts,
            Some(super::AudioChannel::Se),
        )
        .map_err(|e| format!("waveOut 播放失败：{e}"))?;
        let mut wave = sink.into_inner();
        wave.close();
        let c = wave.report();
        Ok(HitPlayReport {
            sample_rate: sound.sample_rate,
            buffers: stats.buffers,
            bytes: stats.bytes,
            frames: stats.frames,
            open: c.open,
            prepare_ok: c.prepare_ok,
            write_ok: c.write_ok,
            write_fail: c.write_fail,
            unprepare_ok: c.unprepare_ok,
            reset: c.reset,
            close: c.close,
        })
    }

    #[cfg(not(target_os = "windows"))]
    fn play(&self, _sound: &HitSound, _stop: Arc<AtomicBool>) -> Result<HitPlayReport, String> {
        Err("音频播放目前只支持 Windows（waveOut）".to_owned())
    }
}

/// 已解码样本 → 播放引擎的分块源（至多 `DEFAULT_FRAMES_PER_BUFFER` 帧/块；不循环）。
struct SampleSource<'a> {
    samples: &'a [i16],
    sample_rate: u32,
    pos: usize,
    stop: Arc<AtomicBool>,
}

impl ChunkSource for SampleSource<'_> {
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn next_chunk(&mut self) -> Result<Option<Vec<i16>>, fmt_audio::AudioError> {
        if self.pos >= self.samples.len() {
            return Ok(None);
        }
        let end = (self.pos + player::DEFAULT_FRAMES_PER_BUFFER).min(self.samples.len());
        let chunk = self.samples[self.pos..end].to_vec();
        self.pos = end;
        Ok(Some(chunk))
    }

    fn restart(&mut self) -> Result<(), fmt_audio::AudioError> {
        self.pos = 0;
        Ok(())
    }

    fn should_stop(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// 正在播放的一个命中音实例（单槽）。
struct RunningHit {
    /// 停止标志（`true` → 下一缓冲边界走 100 ms 淡出后退出）。
    stop: Arc<AtomicBool>,
    /// 后台播放线程。
    handle: std::thread::JoinHandle<()>,
}

/// SLG 真实 0x1002 命中音播放器（SE21 / `seb_0711.wav`）。
///
/// 生命周期跟着一个 debug SLG 沙箱（`Sandbox.sfx`）；`Drop` / [`Self::stop`] 停止并
/// `join` 仍在播的线程。`play_hit` / `play_start` 都是**非阻塞**的。
pub struct SlgSfx {
    /// 已解码的真实命中音（读取/解码失败 → `None`，静默降级）。
    hit: Option<Arc<HitSound>>,
    /// 命中音文件名（真实表 SE21 → `seb_0711.wav`）。
    hit_name: String,
    /// 发射音文件名（真实表 SE20 → `seb_0712.wav`；仅日志）。
    start_name: String,
    /// 命中音文件名是否来自真实 `SLG_SE.tbl` 组 21（false = 回退常量名）。
    hit_resolved_by_table: bool,
    /// 诊断（表/资源/设备失败原因；不 panic）。
    diagnostics: Vec<String>,
    /// 真正播放的后端（生产 = waveOut；测试 = 记录型假后端）。
    backend: Arc<dyn HitSink>,
    /// 单槽：当前/最后一个命中音实例。
    running: Option<RunningHit>,
    /// 上一次起播的时刻（`HIT_DEDUPE_MS` 短去重）。
    last_hit_start: Option<Instant>,
    /// `play_hit` 被调用次数。
    requested_hit: u64,
    /// 实际起了播放线程的次数。
    started_hit: u64,
    /// 被短去重合并掉的 `play_hit` 次数。
    deduped_hits: u64,
    /// `play_start` 被调用次数（仅诊断；不播放）。
    requested_start: u64,
    /// 发射音缺失日志是否已打（只打一次）。
    start_logged: bool,
    /// 命中音不可用警告是否已打（只打一次）。
    warned_hit_unavailable: bool,
    /// 后端播放失败警告是否已打（只打一次；不刷屏）。
    play_failed_once: Arc<AtomicBool>,
}

impl SlgSfx {
    /// 生产入口：打开只读容器并装载真实 `SLG_SE.tbl` / `seb_0711.wav`（不解码播放）。
    ///
    /// 任何失败都只记诊断 + 打一次警告，不返回 Err、不 panic。
    pub fn open() -> Self {
        Self::open_with(Library::open_default())
    }

    /// 用现成的只读容器打开（测试/复用调用方的 `Library`）。
    pub fn open_with(lib: Result<Library, String>) -> Self {
        Self::open_with_backend(lib, Arc::new(WaveOutSink))
    }

    /// 同 [`Self::open_with`]，但注入自定义播放后端（测试用假后端，不依赖声卡）。
    pub fn open_with_backend(lib: Result<Library, String>, backend: Arc<dyn HitSink>) -> Self {
        let mut me = Self::empty(backend);
        match lib {
            Ok(lib) => me.load(&lib),
            Err(e) => me.fail_hit(format!("容器打不开：{e}")),
        }
        me
    }

    fn empty(backend: Arc<dyn HitSink>) -> Self {
        Self {
            hit: None,
            hit_name: HIT_FILE_FALLBACK.to_owned(),
            start_name: START_FILE.to_owned(),
            hit_resolved_by_table: false,
            diagnostics: Vec::new(),
            backend,
            running: None,
            last_hit_start: None,
            requested_hit: 0,
            started_hit: 0,
            deduped_hits: 0,
            requested_start: 0,
            start_logged: false,
            warned_hit_unavailable: false,
            play_failed_once: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 从真实资源装载：`SLG_SE.tbl` 组 21 → 文件名 → 只读容器里的原始字节 → `fmt-audio` 解码缓存。
    fn load(&mut self, lib: &Library) {
        // 1) 真实 SLG_SE 表：SE21（命中）与 SE20（发射，仅核对名字）。
        match read_small(lib, SE_TABLE, 1024 * 1024) {
            Ok(bytes) => match SlgSeTable::parse(&bytes) {
                Ok(table) => {
                    if let Some(def) = table.get(HIT_SE_ID) {
                        let file = def.file.trim().to_ascii_lowercase();
                        if !file.is_empty() {
                            self.hit_name = file;
                            self.hit_resolved_by_table = true;
                            println!(
                                "[SLG-SFX] {SE_TABLE} #{HIT_SE_ID} → {}（#1={}，同编号活跃实例上限）",
                                self.hit_name,
                                def.field(0).unwrap_or("?")
                            );
                        } else {
                            self.note(format!(
                                "{SE_TABLE} 组 #{HIT_SE_ID} 的 #0 文件名为空，按回退名 {HIT_FILE_FALLBACK}"
                            ));
                        }
                    } else {
                        self.note(format!(
                            "{SE_TABLE} 缺组 #{HIT_SE_ID}，按回退名 {HIT_FILE_FALLBACK}"
                        ));
                    }
                    if let Ok(start) = resolve_start_from_se_table(&bytes) {
                        self.start_name = start;
                    }
                }
                Err(e) => {
                    self.note(format!("{SE_TABLE} 解析失败（按回退名 {HIT_FILE_FALLBACK}）：{e}"))
                }
            },
            Err(e) => self.note(format!(
                "{SE_TABLE} 读不到（按回退名 {HIT_FILE_FALLBACK}）：{e}"
            )),
        }

        // 2) 命中音 wav：按解析出的真实文件名从只读容器取原始字节（未压缩 10,842 B）。
        match read_small(lib, &self.hit_name, 64 * 1024) {
            Ok(bytes) => match decode_hit_wav(&bytes, &self.hit_name) {
                Ok(sound) => {
                    println!("[SLG-SFX] se21 decoded {} → {}", self.hit_name, sound.describe());
                    self.hit = Some(Arc::new(sound));
                }
                Err(e) => self.fail_hit(format!("se21 {} 解码失败：{e}", self.hit_name)),
            },
            Err(e) => self.fail_hit(format!("se21 {} 读取失败：{e}", self.hit_name)),
        }
    }

    fn note(&mut self, msg: String) {
        println!("[SLG-SFX] note: {msg}");
        self.diagnostics.push(msg);
    }

    fn fail_hit(&mut self, msg: String) {
        if !self.warned_hit_unavailable {
            self.warned_hit_unavailable = true;
            println!("[SLG-SFX] warning: {msg}（命中音静默降级，不影响渲染/规则/PASS）");
        }
        self.diagnostics.push(msg);
    }

    /// 当前装载的命中音（测试/诊断用）。
    pub fn hit_sound(&self) -> Option<&HitSound> {
        self.hit.as_deref()
    }

    /// 解析出的命中音文件名（真实表优先；失败时回退 `seb_0711.wav`）。
    pub fn hit_file_name(&self) -> &str {
        &self.hit_name
    }

    /// 发射音文件名（真实表 SE20 → `seb_0712.wav`；仅日志）。
    pub fn start_file_name(&self) -> &str {
        &self.start_name
    }

    /// 命中音文件名是否来自真实 `SLG_SE.tbl` 组 21。
    pub const fn hit_resolved_by_table(&self) -> bool {
        self.hit_resolved_by_table
    }

    /// 诊断（表/资源/设备失败原因）。
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// 计数快照：`(requested_hit, started_hit, deduped_hits, requested_start, start_logged)`。
    pub const fn counts(&self) -> (u64, u64, u64, u64, bool) {
        (
            self.requested_hit,
            self.started_hit,
            self.deduped_hits,
            self.requested_start,
            self.start_logged,
        )
    }

    /// 是否有命中音实例正在播（线程未结束）。
    pub fn is_hit_active(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|r| !r.handle.is_finished())
    }

    /// 播一次真实 SE21 命中音（**非阻塞**）。
    ///
    /// * 缓存样本 + 起后台线程（waveOut 打开/写入/关闭都在线程里）；
    /// * 同 id `#1=1`：单槽，同一时刻至多一个活跃实例。上一实例还在播时：先置停止
    ///   （100 ms 淡出），新线程 `join` 旧线程后再开设备；`HIT_DEDUPE_MS` 内的连续
    ///   请求直接合并（六舰同帧命中只响一次）。
    /// * 命中音不可用 / 被静音（SE 通道）/ 起线程失败：静默降级，不 panic。
    pub fn play_hit(&mut self) {
        self.requested_hit += 1;
        let Some(sound) = self.hit.as_ref().map(Arc::clone) else {
            if !self.warned_hit_unavailable {
                self.warned_hit_unavailable = true;
                println!("[SLG-SFX] warning: se21 命中音不可用 → silent");
            }
            return;
        };
        if super::is_channel_muted(super::AudioChannel::Se) {
            return;
        }
        // 短去重：刚起播的同一 id 实例仍在播 → 合并（#1=1）。
        if let Some(running) = self.running.as_ref() {
            if !running.handle.is_finished()
                && self
                    .last_hit_start
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(HIT_DEDUPE_MS))
            {
                self.deduped_hits += 1;
                return;
            }
        }
        // 回收旧实例：已结束的直接 join；仍在播的交给新线程先 join（不在渲染线程等待设备）。
        let mut old_handle: Option<std::thread::JoinHandle<()>> = None;
        if let Some(running) = self.running.take() {
            running.stop.store(true, Ordering::Relaxed);
            if running.handle.is_finished() {
                let _ = running.handle.join();
            } else {
                old_handle = Some(running.handle);
            }
        }
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let backend = Arc::clone(&self.backend);
        let sound_for_thread = Arc::clone(&sound);
        let failed_once = Arc::clone(&self.play_failed_once);
        let name = self.hit_name.clone();
        let spawned = std::thread::Builder::new()
            .name("slg-sfx-hit".to_owned())
            .spawn(move || {
                // #1=1：先等被顶替的上一实例线程真正收尾，再打开设备 → 严格单实例。
                if let Some(old) = old_handle {
                    let _ = old.join();
                }
                match backend.play(&sound_for_thread, stop_for_thread) {
                    Ok(r) => println!(
                        "[SLG-SFX] se21 play → {} ok: waveOut open={} prepare_ok={} write_ok={} write_fail={} buffers={} frames={} bytes={} unprepare_ok={} reset={} close={}（{:.3}s @ {} Hz）",
                        name,
                        r.open,
                        r.prepare_ok,
                        r.write_ok,
                        r.write_fail,
                        r.buffers,
                        r.frames,
                        r.bytes,
                        r.unprepare_ok,
                        r.reset,
                        r.close,
                        if r.sample_rate == 0 { 0.0 } else { r.frames as f64 / f64::from(r.sample_rate) },
                        r.sample_rate
                    ),
                    Err(e) => {
                        // 设备不可用/被独占：只警告一次并静默，不刷屏、不影响渲染与 PASS。
                        if !failed_once.swap(true, Ordering::Relaxed) {
                            println!(
                                "[SLG-SFX] warning: se21 play failed: {e}（静默降级；后续同类失败不再刷屏）"
                            );
                        }
                    }
                }
            });
        match spawned {
            Ok(handle) => {
                self.running = Some(RunningHit { stop, handle });
                self.started_hit += 1;
                self.last_hit_start = Some(Instant::now());
            }
            Err(e) => {
                self.diagnostics
                    .push(format!("无法创建 slg-sfx-hit 线程：{e}"));
                println!("[SLG-SFX] warning: 无法创建 slg-sfx-hit 线程：{e}（静默降级）");
            }
        }
    }

    /// 发射音 SE20 → `seb_0712.wav`：**真实资源缺失，只打一次日志，不伪造播放**。
    pub fn play_start(&mut self) {
        self.requested_start += 1;
        if !self.start_logged {
            self.start_logged = true;
            println!("{START_MISSING_LOG}");
        }
    }

    /// 停止并 `join` 当前命中音线程（退出 / Drop / 场景收尾；幂等）。
    ///
    /// 停止标志已置 → 线程在下一个缓冲边界（≤约 1 个缓冲 + 100 ms 淡出）退出，
    /// 不会等到整段播完，也不会留下 `waveOut` 句柄。
    pub fn stop(&mut self) {
        self.last_hit_start = None;
        if let Some(running) = self.running.take() {
            running.stop.store(true, Ordering::Relaxed);
            let _ = running.handle.join();
        }
    }
}

impl Drop for SlgSfx {
    fn drop(&mut self) {
        // 兜底：Sandbox 被丢弃（关窗 / 失败退出）时也停掉并回收播放线程。
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// 记录型假后端：不碰声卡，统计「并发活跃实例数」峰值与调用次数；hold 到 stop 或超时。
    struct FakeSink {
        active: AtomicUsize,
        max_active: AtomicUsize,
        calls: AtomicUsize,
        hold_ms: u64,
    }

    impl FakeSink {
        fn new(hold_ms: u64) -> Arc<Self> {
            Arc::new(Self {
                active: AtomicUsize::new(0),
                max_active: AtomicUsize::new(0),
                calls: AtomicUsize::new(0),
                hold_ms,
            })
        }
    }

    impl HitSink for FakeSink {
        fn play(&self, _sound: &HitSound, stop: Arc<AtomicBool>) -> Result<HitPlayReport, String> {
            let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active.fetch_max(now, Ordering::SeqCst);
            self.calls.fetch_add(1, Ordering::SeqCst);
            let deadline = Instant::now() + Duration::from_millis(self.hold_ms);
            while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(1));
            }
            self.active.fetch_sub(1, Ordering::SeqCst);
            Ok(HitPlayReport {
                sample_rate: HIT_SAMPLE_RATE,
                frames: HIT_SAMPLES as u64,
                ..HitPlayReport::default()
            })
        }
    }

    fn fake_sound() -> HitSound {
        HitSound {
            file: HIT_FILE_FALLBACK.to_owned(),
            source_bytes: HIT_FILE_BYTES,
            format_tag: 2,
            channels: 1,
            sample_rate: HIT_SAMPLE_RATE,
            samples: vec![0i16; HIT_SAMPLES],
        }
    }

    /// 不依赖资源的测试构造：直接注入已解码命中音 + 假后端。
    fn sfx_with_fake(sink: Arc<FakeSink>, with_hit: bool) -> SlgSfx {
        let mut me = SlgSfx::empty(sink);
        if with_hit {
            me.hit = Some(Arc::new(fake_sound()));
        }
        me
    }

    fn wait_until<F: Fn() -> bool>(timeout_ms: u64, f: F) -> bool {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        while Instant::now() < deadline {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        f()
    }

    /// 映射：真实 `seb_0711.wav` → hash 0xDEC75E83；SE20 文件名是 `seb_0712.wav`。
    /// 纯函数（不读资源）：用真实表字节验证 SE21 → `seb_0711.wav` 且 `#1=1`。
    #[test]
    fn se21_mapping_from_real_slg_se_table() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let bytes = read_small(&lib, SE_TABLE, 1024 * 1024).expect("应能读到 SLG_SE.tbl");
        let (file, max_instances) = resolve_hit_from_se_table(&bytes).expect("SLG_SE 组 21");
        assert_eq!(file, "seb_0711.wav", "SPAPARAM #217 → SE21 → SLG_SE.tbl 组 21 → seb_0711.wav");
        assert_eq!(max_instances, HIT_MAX_INSTANCES, "SE 描述 #1=1：同编号最多 1 个活跃实例");
        let start = resolve_start_from_se_table(&bytes).expect("SLG_SE 组 20");
        assert_eq!(start, "seb_0712.wav", "SPAPARAM #216 → SE20 → seb_0712.wav");
        assert_eq!(nametable::filehash(&file), HIT_FILE_HASH, "seb_0711.wav 的真实 hash");
    }

    /// 真资源：`seb_0712.wav`（SE20 发射音）在全部只读容器里不存在 → 只能静默。
    #[test]
    fn se20_start_file_is_absent_from_all_containers() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        assert!(
            lib.locate(&AssetKey::path(START_FILE)).is_none(),
            "seb_0712.wav 不应存在（存在的话就不能再声称资源缺失）"
        );
        assert!(
            lib.locate(&AssetKey::path(HIT_FILE_FALLBACK)).is_some(),
            "seb_0711.wav 必须在只读容器里"
        );
    }

    /// 真资源：打开 → 真实表 SE21 → 取 `seb_0711.wav` 字节 → fmt-audio 解码成功；
    /// 10,842 B / MS ADPCM(2) / 1 ch / 22050 Hz / 20,940 样本 / ≈0.95 s。
    /// 不播放（不碰声卡）。
    #[test]
    fn real_se21_decodes_to_20940_samples_about_095s() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let sfx = SlgSfx::open_with(Ok(lib));
        assert!(sfx.diagnostics().is_empty(), "真实资源不应有诊断：{:?}", sfx.diagnostics());
        assert!(sfx.hit_resolved_by_table(), "命中音文件名必须来自真实 SLG_SE.tbl 组 21");
        assert_eq!(sfx.hit_file_name(), "seb_0711.wav");
        let s = sfx.hit_sound().expect("真实 seb_0711.wav 应解码成功");
        assert_eq!(s.file, "seb_0711.wav");
        assert_eq!(s.source_bytes, HIT_FILE_BYTES, "原始 RIFF 字节数 10,842");
        assert_eq!(s.format_tag, 2, "MS ADPCM");
        assert_eq!(s.channels, 1, "单声道");
        assert_eq!(s.sample_rate, HIT_SAMPLE_RATE, "22050 Hz");
        assert_eq!(s.samples.len(), HIT_SAMPLES, "≈20,940 样本");
        let dur = s.duration_secs();
        assert!((dur - 0.95).abs() < 0.01, "时长 ≈0.95 s：{dur}");
        assert!(s.samples.iter().any(|&x| x != 0), "真实解码样本不应全零");
        let desc = s.describe();
        assert!(desc.contains("0xDEC75E83") && desc.contains("MS ADPCM"), "{desc}");
        // 未播放（fake 之前）：requested/started 均为 0。
        assert_eq!(sfx.counts(), (0, 0, 0, 0, false));
    }

    /// 坏字节 → Err（不 panic）；不伪造播放。
    #[test]
    fn corrupt_wav_bytes_return_err_not_panic() {
        let e = decode_hit_wav(&[0u8; 37], "seb_0711.wav").unwrap_err();
        assert!(e.contains("RIFF"), "{e}");
    }

    /// 容器打不开：`open_with(Err)` 不 panic；`play_hit` 只计数、不起线程；诊断有原因。
    #[test]
    fn missing_library_degrades_silently() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sfx = SlgSfx::open_with(Err("测试用：没有容器".to_owned()));
        assert!(sfx.hit_sound().is_none());
        assert!(!sfx.diagnostics().is_empty());
        sfx.play_hit();
        sfx.play_hit();
        let (req, started, deduped, _, _) = sfx.counts();
        assert_eq!((req, started, deduped), (2, 0, 0), "没有命中音时不得起播放线程");
        assert!(!sfx.is_hit_active());
    }

    /// 发射音缺失处理：只打一次日志，不伪造播放（不增加 started_hit、不起线程）。
    #[test]
    fn start_missing_logs_once_and_never_plays() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(10);
        let mut sfx = sfx_with_fake(Arc::clone(&sink), true);
        for _ in 0..5 {
            sfx.play_start();
        }
        let (_, started_hit, _, requested_start, start_logged) = sfx.counts();
        assert_eq!(requested_start, 5, "每次 BeamStart 都计一次请求");
        assert!(start_logged, "第一次 play_start 后 start_logged=true（日志只打一次）");
        assert_eq!(started_hit, 0, "发射音缺失 → 绝不伪造播放");
        assert_eq!(sink.calls.load(Ordering::SeqCst), 0);
        assert!(START_MISSING_LOG.contains("se20 missing seb_0712.wav → silent"));
        // 再次调用不再改变 start_logged（仍只一次日志）。
        sfx.play_start();
        assert_eq!(sfx.counts().3, 6);
        assert!(sfx.counts().4);
    }

    /// 单实例 / 短去重状态机（假后端，不依赖真实声卡）：
    /// 同一帧连续 6 次 `play_hit` → 只起 1 个实例；超过去重窗口再命中 → 旧的先停、
    /// 新的等旧线程退出后才开始 → 并发峰值恒为 1；`stop` 后 active 归零且幂等。
    #[test]
    fn hit_single_instance_and_short_dedupe_without_sound_card() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(1_000);
        let mut sfx = sfx_with_fake(Arc::clone(&sink), true);
        // 六舰同帧命中：一次 drain 里的多次调用全部落入短去重窗口。
        for _ in 0..6 {
            sfx.play_hit();
        }
        let (req, started, deduped, _, _) = sfx.counts();
        assert_eq!(req, 6);
        assert_eq!(started, 1, "六次同帧命中只应起一次播放");
        assert_eq!(deduped, 5, "其余 5 次被 #1=1 短去重合并");
        assert!(wait_until(500, || sink.active.load(Ordering::SeqCst) == 1));
        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        assert_eq!(sink.max_active.load(Ordering::SeqCst), 1);

        // 超过去重窗口（>60ms）后再次命中：旧实例被停，新实例线程先 join 旧线程再开设备。
        std::thread::sleep(Duration::from_millis(HIT_DEDUPE_MS + 25));
        sfx.play_hit();
        let (req, started, _, _, _) = sfx.counts();
        assert_eq!(req, 7);
        assert_eq!(started, 2, "去重窗口外的新命中应顶替旧实例重新播放");
        assert!(wait_until(1_000, || sink.calls.load(Ordering::SeqCst) == 2));
        assert!(wait_until(500, || sink.active.load(Ordering::SeqCst) == 1));
        assert_eq!(
            sink.max_active.load(Ordering::SeqCst),
            1,
            "同 id 最多 1 个活跃实例（新线程等旧线程退出才开播）"
        );

        // 停止并回收：active 归零、线程结束、重复 stop 幂等。
        sfx.stop();
        assert!(!sfx.is_hit_active());
        assert_eq!(sink.active.load(Ordering::SeqCst), 0);
        sfx.stop();
        assert_eq!(sink.active.load(Ordering::SeqCst), 0);
        assert_eq!(sink.calls.load(Ordering::SeqCst), 2, "不应多起线程");
    }

    /// 假后端报设备错：不 panic、不重试刷屏；状态计数仍前进。
    #[test]
    fn backend_failure_is_silent_and_counted() {
        struct FailingSink {
            calls: AtomicUsize,
        }
        impl HitSink for FailingSink {
            fn play(&self, _s: &HitSound, _stop: Arc<AtomicBool>) -> Result<HitPlayReport, String> {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Err("测试用：没有音频设备".to_owned())
            }
        }
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = Arc::new(FailingSink { calls: AtomicUsize::new(0) });
        let mut sfx = SlgSfx::empty(sink.clone());
        sfx.hit = Some(Arc::new(fake_sound()));
        sfx.play_hit();
        assert!(wait_until(500, || sink.calls.load(Ordering::SeqCst) == 1));
        assert!(wait_until(500, || !sfx.is_hit_active()));
        // 失败后仍可再次尝试（设备可能随后可用），且只警告一次（play_failed_once）。
        assert!(sfx.play_failed_once.load(Ordering::Relaxed));
        assert_eq!(sfx.counts().1, 1);
        sfx.stop();
    }
}
