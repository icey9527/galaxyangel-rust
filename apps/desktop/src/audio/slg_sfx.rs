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
use fmt_slg::{SlgSeTable, SymbolTable};

use super::gain;
use super::library::Library;
use super::player::{self, ChunkSource, PlayOptions};
use crate::modes::slg::SlgSfxEvent;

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

// ---------------------------------------------------------------------------
// docs/233：WE200 普通机关炮（仅 debug m2approach 的 WE200 FIRE/HIT）真实 SE
// ---------------------------------------------------------------------------
//
// 真值链（只读容器，`_tmp/we200fx_probe` / docs/233 §2）：
//   WE 字段 #8 `SLGSE_fire04_` → `SESm2Nm.tbl`(SE_Symbol2Number) → SE id **38**
//     → `SLG_SE.tbl` 组 38 → `seb_0504.wav`（`gadat012.pak #90`，4,186 B RIFF）；
//   WE 字段 #9 `SLGSE_hit05_` → 同一符号表 → SE id **60**
//     → `SLG_SE.tbl` 组 60 → `seb_0605.wav`（`gadat012.pak #119`，10,842 B RIFF）。
// **绝不按编号猜**：每次启动都用符号表按名查 id、再用 id 查 `SLG_SE.tbl` 组；日志把三段都打出来。
// 注意：SLG_SE.tbl 里存在多组同名波形（如 `seb_0711.wav` 也出现在 SE21），所以不能按文件名反查组号。
//
// 并发（`SLG_SE.tbl` 组 `#1`）：SE38 #1=2、SE60 #1=2（SE21 #1=1）。按与 SE21 相同的解释
// （`#1` = 同编号活跃实例上限），两个 WE200 SE 各自维护一个**最多 2 线程/2 waveOut 句柄**的
// 实例池，而不是每发新起一个线程：
//   * 同 tick 多次请求（`WE200_DEDUPE_MS` 内）合并（dedupe）；
//   * 池满（2 个仍在播）→ 该次请求跳过（busy skip），不排队、不抢占、不再 spawn 线程；
//   * 已经播完的线程在下次请求时 `join` 回收；`stop()`/`Drop` 停并 join 全部槽位。
// 51 发 × 0.15s 间隔：fire04 0.356s → 最多 2 个并发；hit05 0.933s → 最多 2 个并发。

/// 真实 SE 符号表（`SE_Symbol2Number`，64 条）在只读容器里的名字。
pub const SE_SYMBOL_TABLE: &str = "SESm2Nm.tbl";

/// WE200 开火 SE 名（WE 字段 #8；符号 → id 38 → `seb_0504.wav`）。
pub const WE200_FIRE_SYMBOL: &str = "SLGSE_fire04_";
/// WE200 命中 SE 名（WE 字段 #9；符号 → id 60 → `seb_0605.wav`）。
pub const WE200_HIT_SYMBOL: &str = "SLGSE_hit05_";
/// 表读不到时的回退文件名（仅用于日志/诊断；真实路径始终由符号表+SE 表解析）。
pub const WE200_FIRE_FILE_FALLBACK: &str = "seb_0504.wav";
pub const WE200_HIT_FILE_FALLBACK: &str = "seb_0605.wav";
/// `nametable::filehash("seb_0504.wav")`（`gadat012.pak` #90）。
pub const WE200_FIRE_FILE_HASH: u32 = 0xDE64_CF6B;
/// `nametable::filehash("seb_0605.wav")`（`gadat012.pak` #119）。
pub const WE200_HIT_FILE_HASH: u32 = 0xE090_EAFC;
/// 真实开火 SE 原始 RIFF 字节数 / 解码样本数（`fact` 0x1EA0=7840 → 0.3556 s @22050）。
pub const WE200_FIRE_FILE_BYTES: usize = 4_186;
pub const WE200_FIRE_SAMPLES: usize = 7_840;
/// 真实命中 SE 原始 RIFF 字节数 / 解码样本数（`fact` 0x505F=20575 → 0.9331 s @22050）。
pub const WE200_HIT_FILE_BYTES: usize = 10_842;
pub const WE200_HIT_SAMPLES: usize = 20_575;
/// 真实 WE200 开火/命中 SE 的采样率（两者都是 MS ADPCM 单声道 22050 Hz）。
pub const WE200_SE_SAMPLE_RATE: u32 = 22_050;
/// `SLG_SE.tbl` 组 38 / 组 60 的 `#1`（实测都是 2）。
pub const WE200_FIRE_MAX_INSTANCES: i32 = 2;
pub const WE200_HIT_MAX_INSTANCES: i32 = 2;
/// 同 id 短去重窗口（毫秒）：合并同一 tick 的重复请求（< 两发之间的 0.15s 间隔）。
pub const WE200_DEDUPE_MS: u64 = 45;
/// 实例池硬上限（防御坏表 `#1` 过大；真实 2）。
const WE200_POOL_CAP: usize = 4;

/// `SE 符号名 → SE id → SLG_SE.tbl 组 → wav 文件名 / #1` 的真实映射结果（docs/233）。
#[derive(Debug, Clone, PartialEq)]
pub struct SlgSeMapping {
    /// 符号名（如 `SLGSE_fire04_`）。
    pub symbol: String,
    /// 符号表里的编号（= `SLG_SE.tbl` 组号）。
    pub id: u32,
    /// 小写 wav 文件名（如 `seb_0504.wav`）。
    pub file: String,
    /// 组 `#1`（同编号活跃实例上限；读不到 = -1）。
    pub max_instances: i32,
    /// 组 `#1..#7` 原始文本（原样记录）。
    pub fields: [String; 7],
}

/// 按**符号名**解析真实 SE：`符号表(SymbolTable) → id → SLG_SE.tbl 组 → 文件名/#1`。
///
/// 纯函数（只吃两段真实表字节，不读容器/声卡）；任何一步缺失都返回 `Err`，不猜编号/不猜文件名。
pub fn resolve_se_by_symbol(
    se_table_bytes: &[u8],
    symbol_table_bytes: &[u8],
    symbol: &str,
) -> Result<SlgSeMapping, String> {
    let symbols = SymbolTable::parse(symbol_table_bytes)
        .map_err(|e| format!("{SE_SYMBOL_TABLE} 解析失败：{e}"))?;
    let id = symbols
        .get(symbol)
        .ok_or_else(|| format!("{SE_SYMBOL_TABLE} 里没有符号 {symbol}"))?;
    let table = SlgSeTable::parse(se_table_bytes).map_err(|e| format!("SLG_SE.tbl 解析失败：{e}"))?;
    let def = table
        .get(id)
        .ok_or_else(|| format!("SLG_SE.tbl 缺组 #{id}（{symbol}）"))?;
    let file = def.file.trim().to_ascii_lowercase();
    if file.is_empty() {
        return Err(format!("SLG_SE.tbl 组 #{id}（{symbol}）的 #0 文件名为空"));
    }
    Ok(SlgSeMapping {
        symbol: symbol.to_owned(),
        id,
        file,
        max_instances: def.field_i32(0).unwrap_or(-1),
        fields: def.fields.clone(),
    })
}

/// WE200 的两个 SE 种类（开火 / 命中）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum We200SeKind {
    Fire,
    Hit,
}

impl We200SeKind {
    fn symbol(self) -> &'static str {
        match self {
            Self::Fire => WE200_FIRE_SYMBOL,
            Self::Hit => WE200_HIT_SYMBOL,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Fire => "fire04",
            Self::Hit => "hit05",
        }
    }
    fn fallback_file(self) -> &'static str {
        match self {
            Self::Fire => WE200_FIRE_FILE_FALLBACK,
            Self::Hit => WE200_HIT_FILE_FALLBACK,
        }
    }
    fn thread_name(self) -> &'static str {
        match self {
            Self::Fire => "slg-we200-fire",
            Self::Hit => "slg-we200-hit",
        }
    }
}

// ---------------------------------------------------------------------------
// docs/237：WE202 槽3 中型导弹真实 SE（docs/236 §7.2）
//   fire   `SLGSE_fire15_` → SE#49 → `seb_0515.wav`（#1=1）
//   hit    `SLGSE_hit03_`  → SE#58 → `seb_0603.wav`（#1=2）
//   flying `SLGSE_flying07_`→ SE#33 → `seb_0307.wav`（#1=2）
// 全部按符号表名查 id，再按 id 查 SLG_SE.tbl 组，不硬编码编号。飞行 SE 的原版触发点/二级数组读者
// 未闭合（docs/236 §7.2/§8.6）→ 本实现只在 WE202 发射成功时近似播一次（日志标 `flying07 launch-approx`）。
// 三个 voice 与 WE200 的 fire04/hit05 完全独立（独立池/独立线程名/`[SLG-WE202-SFX]` 前缀）。
// ---------------------------------------------------------------------------
pub const WE202_FIRE_SYMBOL: &str = "SLGSE_fire15_";
pub const WE202_HIT_SYMBOL: &str = "SLGSE_hit03_";
pub const WE202_FLYING_SYMBOL: &str = "SLGSE_flying07_";
pub const WE202_FIRE_FILE_FALLBACK: &str = "seb_0515.wav";
pub const WE202_HIT_FILE_FALLBACK: &str = "seb_0603.wav";
pub const WE202_FLYING_FILE_FALLBACK: &str = "seb_0307.wav";

/// WE202 的三个 SE 种类（开火 / 命中 / 飞行（发射时近似一次））。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum We202SeKind {
    Fire,
    Hit,
    Flying,
}

impl We202SeKind {
    fn symbol(self) -> &'static str {
        match self {
            Self::Fire => WE202_FIRE_SYMBOL,
            Self::Hit => WE202_HIT_SYMBOL,
            Self::Flying => WE202_FLYING_SYMBOL,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Fire => "fire15",
            Self::Hit => "hit03",
            Self::Flying => "flying07 launch-approx",
        }
    }
    fn fallback_file(self) -> &'static str {
        match self {
            Self::Fire => WE202_FIRE_FILE_FALLBACK,
            Self::Hit => WE202_HIT_FILE_FALLBACK,
            Self::Flying => WE202_FLYING_FILE_FALLBACK,
        }
    }
    fn thread_name(self) -> &'static str {
        match self {
            Self::Fire => "slg-we202-fire",
            Self::Hit => "slg-we202-hit",
            Self::Flying => "slg-we202-flying",
        }
    }
}

// ---------------------------------------------------------------------------
// docs/245：MU201 槽0 真实武器 **WE670** 的 SE（docs/245 §4.5 实测真值）
//   fire `SLGSE_fire02_` → SE#36 → `seb_0502.wav`（#1=3，三管齐射；与 WE200 的 fire04 不同 wav）
//   hit  `SLGSE_hit05_`  → SE#60 → `seb_0605.wav`（与 WE200 命中同一个真实 SE id/wav）
// 事件类型独立（`SlgSfxEvent::We670Fire/We670Hit`），voice 池独立（独立前缀/线程名/实例计数），
// 便于日志与测试区分「谁打谁」；命中的 wav 与 WE200 相同是**真值**，不是复制粘贴错误。
// ---------------------------------------------------------------------------
pub const WE670_FIRE_SYMBOL: &str = "SLGSE_fire02_";
pub const WE670_HIT_SYMBOL: &str = "SLGSE_hit05_";
pub const WE670_FIRE_FILE_FALLBACK: &str = "seb_0502.wav";
pub const WE670_HIT_FILE_FALLBACK: &str = "seb_0605.wav";

/// 一个 WE200 SE 的实例池（最多 `#1` 个并发；真实 2）+ 计数器。日志前缀 `[SLG-WE200-SFX]`。
struct We200Voice {
    kind: We200SeKind,
    /// 日志前缀：WE200 = `[SLG-WE200-SFX]`；WE202 复用本池时 = `[SLG-WE202-SFX]`。
    prefix: &'static str,
    label: &'static str,
    thread_name: &'static str,
    sound: Option<Arc<HitSound>>,
    file: String,
    se_id: Option<u32>,
    resolved_by_symbol: bool,
    max_instances: i32,
    dedupe_ms: u64,
    slots: Vec<Option<RunningHit>>,
    last_start: Option<Instant>,
    requested: u64,
    started: u64,
    deduped: u64,
    skipped_busy: u64,
    skipped_unavailable: u64,
    skipped_muted: u64,
    logged_unavailable: bool,
    failed_once: Arc<AtomicBool>,
}

impl We200Voice {
    fn new(kind: We200SeKind) -> Self {
        Self::with_prefix(kind, "[SLG-WE200-SFX]")
    }

    fn new_we202(kind: We202SeKind) -> Self {
        Self {
            kind: We200SeKind::Fire,
            prefix: "[SLG-WE202-SFX]",
            label: kind.label(),
            thread_name: kind.thread_name(),
            sound: None,
            file: kind.fallback_file().to_owned(),
            se_id: None,
            resolved_by_symbol: false,
            max_instances: -1,
            dedupe_ms: WE200_DEDUPE_MS,
            slots: Vec::new(),
            last_start: None,
            requested: 0,
            started: 0,
            deduped: 0,
            skipped_busy: 0,
            skipped_unavailable: 0,
            skipped_muted: 0,
            logged_unavailable: false,
            failed_once: Arc::new(AtomicBool::new(false)),
        }
    }

    /// docs/245：WE670 的两个 SE 复用同一实例池实现（只换前缀/标签/线程名/回退文件名）；
    /// 不与 WE200/WE202 共享计数与去重状态。
    fn new_we670(prefix: &'static str, label: &'static str, file: &str, thread: &'static str) -> Self {
        let mut me = Self::with_prefix(We200SeKind::Fire, prefix);
        me.label = label;
        me.thread_name = thread;
        me.file = file.to_owned();
        me
    }

    fn with_prefix(kind: We200SeKind, prefix: &'static str) -> Self {
        Self {
            kind,
            prefix,
            label: kind.label(),
            thread_name: kind.thread_name(),
            sound: None,
            file: kind.fallback_file().to_owned(),
            se_id: None,
            resolved_by_symbol: false,
            max_instances: -1,
            dedupe_ms: WE200_DEDUPE_MS,
            slots: Vec::new(),
            last_start: None,
            requested: 0,
            started: 0,
            deduped: 0,
            skipped_busy: 0,
            skipped_unavailable: 0,
            skipped_muted: 0,
            logged_unavailable: false,
            failed_once: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 应用真实表解析结果：文件名、SE id、`#1` → 实例池槽位数（`#1<=0` 时按 1 槽保守处理）。
    fn configure(&mut self, m: &SlgSeMapping) {
        self.file = m.file.clone();
        self.se_id = Some(m.id);
        self.resolved_by_symbol = true;
        self.max_instances = m.max_instances;
        let n = if m.max_instances > 0 {
            (m.max_instances as usize).min(WE200_POOL_CAP)
        } else {
            1
        };
        self.slots = (0..n).map(|_| None).collect();
        self.last_start = None;
    }

    fn counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        (
            self.requested,
            self.started,
            self.deduped,
            self.skipped_busy,
            self.skipped_unavailable,
            self.skipped_muted,
        )
    }

    /// 仍占着槽位（线程未结束）的实例数。
    fn live(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.as_ref().is_some_and(|r| !r.handle.is_finished()))
            .count()
    }

    /// 请求播一次（非阻塞）：回收已结束线程 → 静音/不可用/去重/池满判断 → 有空槽才 spawn 一个线程。
    fn play(&mut self, backend: &Arc<dyn HitSink>) {
        let label = self.label;
        let prefix = self.prefix;
        let thread_name = self.thread_name;
        self.requested += 1;
        let n = self.requested;
        // 回收已播完的槽位（join 线程，不泄漏）。
        for slot in self.slots.iter_mut() {
            let done = slot
                .as_ref()
                .is_some_and(|r| r.handle.is_finished());
            if done {
                if let Some(r) = slot.take() {
                    let _ = r.handle.join();
                }
            }
        }
        let live = self.live();
        let Some(sound) = self.sound.as_ref().map(Arc::clone) else {
            self.skipped_unavailable += 1;
            if !self.logged_unavailable {
                self.logged_unavailable = true;
                println!(
                    "{prefix} warning: {label} 不可用（{}）→ silent（后续同类只计数不刷屏）",
                    self.file
                );
            }
            println!("{prefix} {label} attempt #{n} → skip=unavailable");
            return;
        };
        if super::is_channel_muted(super::AudioChannel::Se) {
            self.skipped_muted += 1;
            println!("{prefix} {label} attempt #{n} → skip=muted(SE)");
            return;
        }
        // 同一 id 短去重：窗口内连续请求合并（同 tick 多次 WE200 HIT/FIRE 只响一次）。
        if live > 0
            && self
                .last_start
                .is_some_and(|t| t.elapsed() < Duration::from_millis(self.dedupe_ms))
        {
            self.deduped += 1;
            println!(
                "{prefix} {label} attempt #{n} → skip=dedupe({}ms, active={live})",
                self.dedupe_ms
            );
            return;
        }
        // 同 id 活跃实例上限（真实 #1=2）：池满就跳过，不抢占/不排队/不再起线程。
        let cap = self.slots.len();
        let free = self.slots.iter().position(|s| s.is_none());
        let (Some(free_idx), true) = (free, live < cap) else {
            self.skipped_busy += 1;
            println!(
                "{prefix} {label} attempt #{n} → skip=busy(active={live}/{cap}；SE#{} #1={} 活跃实例上限)",
                self.se_id.unwrap_or(0),
                self.max_instances
            );
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let backend = Arc::clone(backend);
        let failed_once = Arc::clone(&self.failed_once);
        let name = self.file.clone();
        let name_for_thread = name.clone();
        let spawned = std::thread::Builder::new()
            .name(thread_name.to_owned())
            .spawn(move || match backend.play(&sound, stop_for_thread) {
                Ok(r) => println!(
                    "{prefix} {label} play → {name_for_thread} ok: waveOut open={} prepare_ok={} write_ok={} write_fail={} buffers={} frames={} bytes={} unprepare_ok={} reset={} close={}（{:.3}s @ {} Hz）",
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
                    if !failed_once.swap(true, Ordering::Relaxed) {
                        println!(
                            "{prefix} warning: {label} play failed: {e}（静默降级；后续同类失败不再刷屏）"
                        );
                    }
                }
            });
        match spawned {
            Ok(handle) => {
                self.slots[free_idx] = Some(RunningHit { stop, handle });
                self.started += 1;
                self.last_start = Some(Instant::now());
                println!(
                    "{prefix} {label} attempt #{n} → started slot={free_idx}/{cap} file={name}（SE#{} #1={}）",
                    self.se_id.unwrap_or(0),
                    self.max_instances
                );
            }
            Err(e) => {
                self.skipped_unavailable += 1;
                println!("{prefix} warning: 无法创建 {thread_name} 线程：{e}（静默降级）");
            }
        }
    }

    /// 停止并 `join` 所有槽位（退出 / Drop；幂等）。
    fn stop(&mut self) {
        self.last_start = None;
        for slot in self.slots.iter_mut() {
            if let Some(r) = slot.take() {
                r.stop.store(true, Ordering::Relaxed);
                let _ = r.handle.join();
            }
        }
    }
}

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

/// 一帧真实 SLG 音效事件的归并结果（docs/242 §6.1；`#1=1`：同 id 最多一个活跃实例）。
///
/// 由 [`plan_sfx_tick`] 从 [`SlgSfxEvent`] 纯数据归并而来，**不碰音频**：两个宿主
/// （`--debug slg` 沙箱与正常 `AdvScene` 的 SLG 分支）共用同一份归并/派发实现，
/// 避免两份 7 臂 match 漂移（docs/242 §6.1 的「为什么抽共享」）。
///
/// m2battle 六舰同一 tick 命中会产生 6 条 `BeamHit`，只调一次 [`SlgSfx::play_hit`]；
/// 六条 `BeamStart` 只调一次 [`SlgSfx::play_start`]（SE20 缺失日志自身只打一次）。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SfxTickPlan {
    pub(crate) hit: bool,
    pub(crate) start: bool,
    /// docs/233：本 tick 真实 WE200 FIRE 事件数（每个发弹成功一次）→ `play_we200_fire()` × n。
    pub(crate) we200_fire: u32,
    /// docs/233：本 tick 真实 WE200 HIT 事件数（每次命中一次）→ `play_we200_hit()` × n。
    pub(crate) we200_hit: u32,
    /// docs/237：本 tick 真实 WE202 LAUNCH 成功数 → `play_we202_fire()` × n（SE49）。
    pub(crate) we202_fire: u32,
    /// docs/237：本 tick 真实 WE202 HIT 数 → `play_we202_hit()` × n（SE58）。
    pub(crate) we202_hit: u32,
    /// docs/237：本 tick WE202 飞行 SE（SE33）近似请求数 → `play_we202_flying()` × n
    /// （原版触发点未闭合；发射成功时各入队一次）。
    pub(crate) we202_fly: u32,
    /// docs/245：本 tick 真实 WE670 FIRE 事件数（三管齐射 → 每管一条）→ `play_we670_fire()` × n。
    pub(crate) we670_fire: u32,
    /// docs/245：本 tick WE670 命中 MU101 事件数 → `play_we670_hit()` × n（SE60，与 WE200 同 wav）。
    pub(crate) we670_hit: u32,
}

/// 一帧事件 → 归并结果（纯函数；只按事件类型计数，**不**读资源/不碰设备）。
///
/// 从 `modes/debug/slg.rs` 原样搬到本模块（docs/242 §6.1 改 1），让正常 `AdvScene`
/// 的 SLG 分支也能用；debug 沙箱改为调用这里的同名函数，行为/日志零变化。
pub(crate) fn plan_sfx_tick(events: &[SlgSfxEvent]) -> SfxTickPlan {
    let mut plan = SfxTickPlan::default();
    for ev in events {
        match ev {
            SlgSfxEvent::BeamStart => plan.start = true,
            SlgSfxEvent::BeamHit => plan.hit = true,
            SlgSfxEvent::We200Fire => plan.we200_fire += 1,
            SlgSfxEvent::We200Hit => plan.we200_hit += 1,
            SlgSfxEvent::We202Fire => plan.we202_fire += 1,
            SlgSfxEvent::We202Hit => plan.we202_hit += 1,
            SlgSfxEvent::We202Fly => plan.we202_fly += 1,
            SlgSfxEvent::We670Fire => plan.we670_fire += 1,
            SlgSfxEvent::We670Hit => plan.we670_hit += 1,
        }
    }
    plan
}

/// 一帧事件 →（空则直接返回，不构造 `SlgSfx`）→ 打 drain 日志 → 懒建/复用播放器 → 派发。
///
/// 两个宿主共用：
/// * `--debug slg` 沙箱（`Sandbox::drain_sfx_events`，docs/219/233/237）；
/// * 正常 `AdvScene` 的 SLG 分支（docs/242 §6.1 改 3，M 键真实战斗预览）。
///
/// **空事件立即 return**：不构造 `SlgSfx`、不读容器、不建线程、**不打印任何日志**
/// —— 默认 M1（占位开火从不产生事件）因此零行为/零日志变化。
///
/// 非空时打印的那一行 `[SLG-SFX] drain: …` 与 `modes/debug/slg.rs` 的沙箱现状**逐字相同**
/// （格式、参数顺序、空格都不动；docs/239 的 stdout 基线不受影响），随后按
/// [`Self::play_plan`] 的固定顺序调用播放接口。
pub(crate) fn play_sfx_tick(slot: &mut Option<SlgSfx>, events: &[SlgSfxEvent]) {
    play_sfx_tick_with(slot, events, SlgSfx::open);
}

/// [`play_sfx_tick`] 的可注入版：`open` 只在**首次非空事件**时被调用一次（懒建）。
///
/// 生产调用方用 [`SlgSfx::open`]（读只读容器 + 真实 SE 表）；单测可以用
/// `|| SlgSfx::open_with_backend(Err(...), 假后端)` 证明「懒建」与「无设备降级」而
/// **不打开声卡、不放出声**。
pub(crate) fn play_sfx_tick_with<F: FnOnce() -> SlgSfx>(
    slot: &mut Option<SlgSfx>,
    events: &[SlgSfxEvent],
    open: F,
) {
    if events.is_empty() {
        return;
    }
    let plan = plan_sfx_tick(events);
    let hits = events.iter().filter(|e| **e == SlgSfxEvent::BeamHit).count();
    let starts = events.iter().filter(|e| **e == SlgSfxEvent::BeamStart).count();
    println!(
        "[SLG-SFX] drain: BeamStart×{starts} BeamHit×{hits} → play_start={} play_hit={}（同 id #1=1 合并）；[SLG-WE200-SFX] drain: We200Fire×{} We200Hit×{} → play_we200_fire×{} play_we200_hit×{}（SE38/SE60 #1=2 实例池）；[SLG-WE202-SFX] drain: We202Fire×{} We202Hit×{} We202Fly×{} → play_we202_fire×{} play_we202_hit×{} play_we202_flying×{}（SE49 #1=1 / SE58 #1=2 / SE33 #1=2，独立 voice 池）",
        plan.start, plan.hit, plan.we200_fire, plan.we200_hit, plan.we200_fire, plan.we200_hit,
        plan.we202_fire, plan.we202_hit, plan.we202_fly, plan.we202_fire, plan.we202_hit, plan.we202_fly
    );
    if plan.we670_fire > 0 || plan.we670_hit > 0 {
        println!(
            "[SLG-WE670-SFX] drain: We670Fire×{} We670Hit×{} → play_we670_fire×{} play_we670_hit×{}（SE36 seb_0502.wav / SE60 seb_0605.wav；独立 voice 池）",
            plan.we670_fire, plan.we670_hit, plan.we670_fire, plan.we670_hit
        );
    }
    slot.get_or_insert_with(open).play_plan(&plan);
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
    /// docs/233：WE200 开火 SE（`SLGSE_fire04_` → SE38 → `seb_0504.wav`）实例池。
    we200_fire: We200Voice,
    /// docs/233：WE200 命中 SE（`SLGSE_hit05_` → SE60 → `seb_0605.wav`）实例池。
    we200_hit: We200Voice,
    /// docs/237：WE202 开火 SE（`SLGSE_fire15_` → SE#49 → `seb_0515.wav`，#1=1）实例池。
    we202_fire: We200Voice,
    /// docs/237：WE202 命中 SE（`SLGSE_hit03_` → SE#58 → `seb_0603.wav`，#1=2）实例池。
    we202_hit: We200Voice,
    /// docs/237：WE202 飞行 SE（`SLGSE_flying07_` → SE#33 → `seb_0307.wav`，#1=2）实例池；
    /// 原版触发点未闭合 → 只在发射成功时近似播一次。
    we202_flying: We200Voice,
    /// docs/245：WE670（MU201 槽0）开火 SE（`SLGSE_fire02_` → SE#36 → `seb_0502.wav`）实例池。
    we670_fire: We200Voice,
    /// docs/245：WE670 命中 MU101 的 SE（`SLGSE_hit05_` → SE#60 → `seb_0605.wav`，与 WE200 命中
    /// 同一个真实 SE id）实例池；独立计数/去重。
    we670_hit: We200Voice,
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
            we200_fire: We200Voice::new(We200SeKind::Fire),
            we200_hit: We200Voice::new(We200SeKind::Hit),
            we202_fire: We200Voice::new_we202(We202SeKind::Fire),
            we202_hit: We200Voice::new_we202(We202SeKind::Hit),
            we202_flying: We200Voice::new_we202(We202SeKind::Flying),
            we670_fire: We200Voice::new_we670(
                "[SLG-WE670-SFX]",
                "fire02",
                WE670_FIRE_FILE_FALLBACK,
                "slg-we670-fire",
            ),
            we670_hit: We200Voice::new_we670(
                "[SLG-WE670-SFX]",
                "hit05",
                WE670_HIT_FILE_FALLBACK,
                "slg-we670-hit",
            ),
        }
    }

    /// 从真实资源装载：`SLG_SE.tbl` 组 21 → 文件名 → 只读容器里的原始字节 → `fmt-audio` 解码缓存。
    fn load(&mut self, lib: &Library) {
        let mut se_bytes: Option<Vec<u8>> = None;
        // 1) 真实 SLG_SE 表：SE21（命中）与 SE20（发射，仅核对名字）。
        match read_small(lib, SE_TABLE, 1024 * 1024) {
            Ok(bytes) => {
                match SlgSeTable::parse(&bytes) {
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
                }
                se_bytes = Some(bytes);
            }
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

        // 3) docs/233：WE200 两个 SE（符号名 → SE id → SLG_SE.tbl 组 → wav）与解码。
        let symbol_bytes = read_small(lib, SE_SYMBOL_TABLE, 64 * 1024);
        let mut resolved: [Option<SlgSeMapping>; 2] = [None, None];
        match (&se_bytes, &symbol_bytes) {
            (Some(se), Ok(sym)) => {
                for (i, kind) in [We200SeKind::Fire, We200SeKind::Hit].into_iter().enumerate() {
                    let symbol = kind.symbol();
                    match resolve_se_by_symbol(se, sym, symbol) {
                        Ok(m) => {
                            let head: Vec<&str> = m.fields.iter().map(String::as_str).take(4).collect();
                            println!(
                                "[SLG-WE200-SFX] {symbol} → SE#{} → {SE_TABLE} #{} → {}（#1={}，字段=[{}]）",
                                m.id,
                                m.id,
                                m.file,
                                m.max_instances,
                                head.join(", ")
                            );
                            self.voice_mut(kind).configure(&m);
                            resolved[i] = Some(m);
                        }
                        Err(e) => {
                            println!("[SLG-WE200-SFX] warning: {symbol} 映射失败（静默降级）：{e}");
                            self.diagnostics.push(e);
                        }
                    }
                }
            }
            (None, _) => {
                let msg = format!("{SE_SYMBOL_TABLE} 读不到（WE200 SE 静默降级）");
                println!("[SLG-WE200-SFX] warning: {msg}");
                self.diagnostics.push(msg);
            }
            (_, Err(e)) => {
                let msg = format!("{SE_SYMBOL_TABLE} 读取失败：{e}（WE200 SE 静默降级）");
                println!("[SLG-WE200-SFX] warning: {msg}");
                self.diagnostics.push(msg);
            }
        }
        for (i, kind) in [We200SeKind::Fire, We200SeKind::Hit].into_iter().enumerate() {
            let Some(m) = resolved[i].as_ref() else {
                continue;
            };
            match read_small(lib, &m.file, 64 * 1024) {
                Ok(bytes) => match decode_hit_wav(&bytes, &m.file) {
                    Ok(sound) => {
                        println!(
                            "[SLG-WE200-SFX] se{} {} decoded → {}",
                            m.id,
                            kind.label(),
                            sound.describe()
                        );
                        self.voice_mut(kind).sound = Some(Arc::new(sound));
                    }
                    Err(e) => {
                        let msg = format!("se{} {} 解码失败：{e}", m.id, m.file);
                        println!("[SLG-WE200-SFX] warning: {msg}（静默降级）");
                        self.diagnostics.push(msg);
                    }
                },
                Err(e) => {
                    let msg = format!("se{} {} 读取失败：{e}", m.id, m.file);
                    println!("[SLG-WE200-SFX] warning: {msg}（静默降级）");
                    self.diagnostics.push(msg);
                }
            }
        }
        // docs/237：WE202 三个独立 SE（fire15/hit03/flying07）——同一真实符号表/SE 表链，独立池/前缀。
        let mut resolved202: [Option<SlgSeMapping>; 3] = [None, None, None];
        match (&se_bytes, &symbol_bytes) {
            (Some(se), Ok(sym)) => {
                for (i, kind) in [We202SeKind::Fire, We202SeKind::Hit, We202SeKind::Flying].into_iter().enumerate() {
                    let symbol = kind.symbol();
                    match resolve_se_by_symbol(se, sym, symbol) {
                        Ok(m) => {
                            let head: Vec<&str> = m.fields.iter().map(String::as_str).take(4).collect();
                            println!(
                                "[SLG-WE202-SFX] {symbol} → SE#{} → {SE_TABLE} #{} → {}（#1={}，字段=[{}]）",
                                m.id,
                                m.id,
                                m.file,
                                m.max_instances,
                                head.join(", ")
                            );
                            self.voice_we202_mut(kind).configure(&m);
                            resolved202[i] = Some(m);
                        }
                        Err(e) => {
                            println!("[SLG-WE202-SFX] warning: {symbol} 映射失败（静默降级）：{e}");
                            self.diagnostics.push(e);
                        }
                    }
                }
            }
            (None, _) => println!("[SLG-WE202-SFX] warning: {SE_TABLE} 读不到（WE202 SE 静默降级）"),
            (_, Err(e)) => println!("[SLG-WE202-SFX] warning: {SE_SYMBOL_TABLE} 读取失败：{e}（WE202 SE 静默降级）"),
        }
        for (i, kind) in [We202SeKind::Fire, We202SeKind::Hit, We202SeKind::Flying].into_iter().enumerate() {
            let Some(m) = resolved202[i].as_ref() else {
                continue;
            };
            match read_small(lib, &m.file, 64 * 1024) {
                Ok(bytes) => match decode_hit_wav(&bytes, &m.file) {
                    Ok(sound) => {
                        println!(
                            "[SLG-WE202-SFX] se{} {} decoded → {}",
                            m.id,
                            kind.label(),
                            sound.describe()
                        );
                        self.voice_we202_mut(kind).sound = Some(Arc::new(sound));
                    }
                    Err(e) => {
                        let msg = format!("se{} {} 解码失败：{e}", m.id, m.file);
                        println!("[SLG-WE202-SFX] warning: {msg}（静默降级）");
                        self.diagnostics.push(msg);
                    }
                },
                Err(e) => {
                    let msg = format!("se{} {} 读取失败：{e}", m.id, m.file);
                    println!("[SLG-WE202-SFX] warning: {msg}（静默降级）");
                    self.diagnostics.push(msg);
                }
            }
        }

        // docs/245：WE670 两个 SE（fire02/hit05）——同一真实符号表/SE 表链，独立池/前缀。
        let mut resolved670: [Option<SlgSeMapping>; 2] = [None, None];
        match (&se_bytes, &symbol_bytes) {
            (Some(se), Ok(sym)) => {
                for (i, symbol) in [WE670_FIRE_SYMBOL, WE670_HIT_SYMBOL].into_iter().enumerate() {
                    match resolve_se_by_symbol(se, sym, symbol) {
                        Ok(m) => {
                            let head: Vec<&str> =
                                m.fields.iter().map(String::as_str).take(4).collect();
                            println!(
                                "[SLG-WE670-SFX] {symbol} → SE#{} → {SE_TABLE} #{} → {}（#1={}，字段=[{}]）",
                                m.id,
                                m.id,
                                m.file,
                                m.max_instances,
                                head.join(", ")
                            );
                            if i == 0 {
                                self.we670_fire.configure(&m);
                            } else {
                                self.we670_hit.configure(&m);
                            }
                            resolved670[i] = Some(m);
                        }
                        Err(e) => {
                            println!("[SLG-WE670-SFX] warning: {symbol} 映射失败（静默降级）：{e}");
                            self.diagnostics.push(e);
                        }
                    }
                }
            }
            (None, _) => println!("[SLG-WE670-SFX] warning: {SE_TABLE} 读不到（WE670 SE 静默降级）"),
            (_, Err(e)) => println!(
                "[SLG-WE670-SFX] warning: {SE_SYMBOL_TABLE} 读取失败：{e}（WE670 SE 静默降级）"
            ),
        }
        for (i, m) in resolved670.iter().flatten().enumerate() {
            match read_small(lib, &m.file, 64 * 1024) {
                Ok(bytes) => match decode_hit_wav(&bytes, &m.file) {
                    Ok(sound) => {
                        println!("[SLG-WE670-SFX] se{} decoded → {}", m.id, sound.describe());
                        if i == 0 {
                            self.we670_fire.sound = Some(Arc::new(sound));
                        } else {
                            self.we670_hit.sound = Some(Arc::new(sound));
                        }
                    }
                    Err(e) => {
                        let msg = format!("se{} {} 解码失败：{e}", m.id, m.file);
                        println!("[SLG-WE670-SFX] warning: {msg}（静默降级）");
                        self.diagnostics.push(msg);
                    }
                },
                Err(e) => {
                    let msg = format!("se{} {} 读取失败：{e}", m.id, m.file);
                    println!("[SLG-WE670-SFX] warning: {msg}（静默降级）");
                    self.diagnostics.push(msg);
                }
            }
        }
    }

    fn voice_mut(&mut self, kind: We200SeKind) -> &mut We200Voice {
        match kind {
            We200SeKind::Fire => &mut self.we200_fire,
            We200SeKind::Hit => &mut self.we200_hit,
        }
    }

    fn voice_we202_mut(&mut self, kind: We202SeKind) -> &mut We200Voice {
        match kind {
            We202SeKind::Fire => &mut self.we202_fire,
            We202SeKind::Hit => &mut self.we202_hit,
            We202SeKind::Flying => &mut self.we202_flying,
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

    /// docs/233：播一次 WE200 开火 SE（`SLGSE_fire04_` → SE38 → `seb_0504.wav`，**非阻塞**）。
    ///
    /// 仅由 WE200 FIRE（`478A80` 发弹成功）触发；与 0x1002 的 SE20/SE21 完全独立。
    /// 同 id 活跃实例上限按真实表 `#1=2`（最多 2 个槽位 / 2 个后台线程）；同 tick 短去重；
    /// 池满跳过并计数。日志前缀 `[SLG-WE200-SFX] fire04 ...`。
    pub fn play_we200_fire(&mut self) {
        self.we200_fire.play(&self.backend);
    }

    /// docs/233：播一次 WE200 命中 SE（`SLGSE_hit05_` → SE60 → `seb_0605.wav`，**非阻塞**）。
    ///
    /// 仅由 WE200 HIT（弹体命中 MU201 / 4751E0 HP 结算）触发；与 0x1002 的 SE21 独立。
    pub fn play_we200_hit(&mut self) {
        self.we200_hit.play(&self.backend);
    }

    /// docs/237：播一次 WE202 开火 SE（`SLGSE_fire15_` → SE#49 → `seb_0515.wav`，#1=1，非阻塞）。
    /// 仅由 `m2heavy` 的 WE202 LAUNCH 成功触发；与 WE200 的 fire04 池独立。
    pub fn play_we202_fire(&mut self) {
        self.we202_fire.play(&self.backend);
    }

    /// docs/237：播一次 WE202 命中 SE（`SLGSE_hit03_` → SE#58 → `seb_0603.wav`，#1=2，非阻塞）。
    pub fn play_we202_hit(&mut self) {
        self.we202_hit.play(&self.backend);
    }

    /// docs/237：播一次 WE202 飞行 SE（`SLGSE_flying07_` → SE#33 → `seb_0307.wav`，#1=2）。
    /// **近似触发点**：原版在二级数组 +292 的读者/飞行中触发时机未闭合（docs/236 §7.2），
    /// 这里只在 WE202 发射成功时播一次（不是原版 1:1 时序）。
    pub fn play_we202_flying(&mut self) {
        self.we202_flying.play(&self.backend);
    }

    /// docs/245：播一次 WE670 开火 SE（`SLGSE_fire02_` → SE#36 → `seb_0502.wav`，**非阻塞**）。
    /// 仅由 preview 的 EF 还击 FIRE（`478A80` 发弹成功）触发；与 WE200 的 fire04 池独立。
    pub fn play_we670_fire(&mut self) {
        self.we670_fire.play(&self.backend);
    }

    /// docs/245：播一次 WE670 命中 MU101 的 SE（`SLGSE_hit05_` → SE#60 → `seb_0605.wav`）。
    /// **真值**：与 WE200 命中同一个 SE id/wav，但本池独立计数/去重。
    pub fn play_we670_hit(&mut self) {
        self.we670_hit.play(&self.backend);
    }

    /// WE670 两个 SE 的解析结果：`(fire SE id, hit SE id)`（未解析 = None）。
    pub fn we670_se_ids(&self) -> (Option<u32>, Option<u32>) {
        (self.we670_fire.se_id, self.we670_hit.se_id)
    }
    pub fn we670_resolved_by_table(&self) -> (bool, bool) {
        (
            self.we670_fire.resolved_by_symbol,
            self.we670_hit.resolved_by_symbol,
        )
    }
    pub fn we670_fire_file_name(&self) -> &str {
        &self.we670_fire.file
    }
    pub fn we670_hit_file_name(&self) -> &str {
        &self.we670_hit.file
    }
    pub fn we670_fire_sound(&self) -> Option<&HitSound> {
        self.we670_fire.sound.as_deref()
    }
    pub fn we670_hit_sound(&self) -> Option<&HitSound> {
        self.we670_hit.sound.as_deref()
    }
    pub fn we670_fire_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we670_fire.counts()
    }
    pub fn we670_hit_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we670_hit.counts()
    }

    /// WE202 各 SE 的解码缓存（测试/诊断）。
    pub fn we202_fire_sound(&self) -> Option<&HitSound> {
        self.we202_fire.sound.as_deref()
    }
    pub fn we202_hit_sound(&self) -> Option<&HitSound> {
        self.we202_hit.sound.as_deref()
    }
    pub fn we202_flying_sound(&self) -> Option<&HitSound> {
        self.we202_flying.sound.as_deref()
    }
    /// `(fire, hit, flying)` 解析出的 SE id（未解析 = None）。
    pub fn we202_se_ids(&self) -> (Option<u32>, Option<u32>, Option<u32>) {
        (self.we202_fire.se_id, self.we202_hit.se_id, self.we202_flying.se_id)
    }
    /// `(fire, hit, flying)` 是否都由真实符号表+SLG_SE.tbl 解析成功。
    pub fn we202_resolved_by_table(&self) -> (bool, bool, bool) {
        (
            self.we202_fire.resolved_by_symbol,
            self.we202_hit.resolved_by_symbol,
            self.we202_flying.resolved_by_symbol,
        )
    }
    pub fn we202_fire_file_name(&self) -> &str {
        &self.we202_fire.file
    }
    pub fn we202_hit_file_name(&self) -> &str {
        &self.we202_hit.file
    }
    pub fn we202_flying_file_name(&self) -> &str {
        &self.we202_flying.file
    }
    pub fn we202_fire_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we202_fire.counts()
    }
    pub fn we202_hit_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we202_hit.counts()
    }
    pub fn we202_flying_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we202_flying.counts()
    }
    pub fn we202_max_instances(&self) -> (i32, i32, i32) {
        (self.we202_fire.max_instances, self.we202_hit.max_instances, self.we202_flying.max_instances)
    }

    /// WE200 开火音（解码缓存；诊断/测试用）。
    pub fn we200_fire_sound(&self) -> Option<&HitSound> {
        self.we200_fire.sound.as_deref()
    }

    /// WE200 命中音（解码缓存；诊断/测试用）。
    pub fn we200_hit_sound(&self) -> Option<&HitSound> {
        self.we200_hit.sound.as_deref()
    }

    /// 解析出的 WE200 开火音文件名（真实表优先；失败时是回退常量名）。
    pub fn we200_fire_file_name(&self) -> &str {
        &self.we200_fire.file
    }

    /// 解析出的 WE200 命中音文件名。
    pub fn we200_hit_file_name(&self) -> &str {
        &self.we200_hit.file
    }

    /// WE200 两个 SE 的解析结果：`(fire SE id, hit SE id)`（未解析 = None）。
    pub fn we200_se_ids(&self) -> (Option<u32>, Option<u32>) {
        (self.we200_fire.se_id, self.we200_hit.se_id)
    }

    /// WE200 两个 SE 是否都由真实符号表+`SLG_SE.tbl` 解析成功。
    pub fn we200_resolved_by_table(&self) -> (bool, bool) {
        (
            self.we200_fire.resolved_by_symbol,
            self.we200_hit.resolved_by_symbol,
        )
    }

    /// WE200 两个 SE 的 `#1`（活跃实例上限）实测值 / 池槽位数。
    pub fn we200_max_instances(&self) -> (i32, i32) {
        (self.we200_fire.max_instances, self.we200_hit.max_instances)
    }

    /// WE200 开火 SE 计数：`(requested, started, deduped, skipped_busy, skipped_unavailable, skipped_muted)`。
    pub fn we200_fire_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we200_fire.counts()
    }

    /// WE200 命中 SE 计数（同 [`Self::we200_fire_counts`]）。
    pub fn we200_hit_counts(&self) -> (u64, u64, u64, u64, u64, u64) {
        self.we200_hit.counts()
    }

    /// WE200 开火音当前仍活跃的实例数（诊断/测试）。
    pub fn we200_fire_active(&self) -> usize {
        self.we200_fire.live()
    }

    /// WE200 命中音当前仍活跃的实例数（诊断/测试）。
    pub fn we200_hit_active(&self) -> usize {
        self.we200_hit.live()
    }

    /// 按一帧归并结果真正派发（docs/242 §6.1）。
    ///
    /// 调用顺序与 `modes/debug/slg.rs` 沙箱原有 `drain_sfx_events` **完全一致**：
    /// `hit` → `start` → WE200 fire/hit → WE202 fire/hit/fly。
    /// 同一帧的 `BeamStart`/`BeamHit` 已由 [`plan_sfx_tick`] 合并成 bool（`#1=1`），
    /// WE200/WE202 按条数循环（`#1=2` 的池/短去重由各 `We200Voice` 自己处理，
    /// **不要在这里再加去重**，否则与沙箱/原版语义漂移）。
    pub(crate) fn play_plan(&mut self, plan: &SfxTickPlan) {
        if plan.hit {
            self.play_hit();
        }
        if plan.start {
            self.play_start();
        }
        for _ in 0..plan.we200_fire {
            self.play_we200_fire();
        }
        for _ in 0..plan.we200_hit {
            self.play_we200_hit();
        }
        for _ in 0..plan.we202_fire {
            self.play_we202_fire();
        }
        for _ in 0..plan.we202_hit {
            self.play_we202_hit();
        }
        for _ in 0..plan.we202_fly {
            self.play_we202_flying();
        }
        for _ in 0..plan.we670_fire {
            self.play_we670_fire();
        }
        for _ in 0..plan.we670_hit {
            self.play_we670_hit();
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
        self.we200_fire.stop();
        self.we200_hit.stop();
        self.we202_fire.stop();
        self.we202_hit.stop();
        self.we202_flying.stop();
        self.we670_fire.stop();
        self.we670_hit.stop();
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

    // -----------------------------------------------------------------------
    // docs/233：WE200 开火/命中 SE（符号名 → id → SLG_SE.tbl 组 → wav → 解码；实例池）
    // -----------------------------------------------------------------------

    /// 不依赖资源的测试构造：注入 WE200 两个假音 + 池（`#1=2` 槽位；dedupe 45ms）。
    fn sfx_with_fake_we200(sink: Arc<FakeSink>, with_sounds: bool, max_instances: i32) -> SlgSfx {
        fn setup(voice: &mut We200Voice, file: &str, id: u32, max_instances: i32, with_sounds: bool) {
            voice.max_instances = max_instances;
            voice.file = file.to_owned();
            voice.dedupe_ms = WE200_DEDUPE_MS;
            voice.se_id = Some(id);
            let n = if max_instances > 0 { max_instances as usize } else { 1 };
            voice.slots = (0..n).map(|_| None).collect();
            if with_sounds {
                let mut s = fake_sound();
                s.file = file.to_owned();
                voice.sound = Some(Arc::new(s));
            }
        }
        let mut me = SlgSfx::empty(sink);
        setup(&mut me.we200_fire, WE200_FIRE_FILE_FALLBACK, 38, max_instances, with_sounds);
        setup(&mut me.we200_hit, WE200_HIT_FILE_FALLBACK, 60, max_instances, with_sounds);
        me
    }

    /// 真表：符号名 → id → SLG_SE.tbl 组 → wav 文件名 / `#1`；不能按编号猜，也不能按波形名反查。
    #[test]
    fn we200_se_symbols_map_to_real_ids_38_and_60_with_real_wav_names() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let se_bytes = read_small(&lib, SE_TABLE, 1024 * 1024).expect("SLG_SE.tbl");
        let sym_bytes = read_small(&lib, SE_SYMBOL_TABLE, 64 * 1024).expect("SE 符号表");
        let fire = resolve_se_by_symbol(&se_bytes, &sym_bytes, WE200_FIRE_SYMBOL)
            .expect("SLGSE_fire04_ 映射");
        assert_eq!(fire.id, 38, "SLGSE_fire04_ = 38（不是别的 fire 号）");
        assert_eq!(fire.file, "seb_0504.wav", "SLG_SE.tbl 组 38 → seb_0504.wav");
        assert_eq!(fire.max_instances, WE200_FIRE_MAX_INSTANCES, "组 38 #1=2");
        assert_eq!(
            &fire.fields[0..4],
            ["2", "90", "180", "-600"],
            "组 38 #1..#4 原始字段（#1=2, #2/#3=90/180, #4=-600）"
        );
        assert_eq!(nametable::filehash(&fire.file), WE200_FIRE_FILE_HASH);
        let hit = resolve_se_by_symbol(&se_bytes, &sym_bytes, WE200_HIT_SYMBOL)
            .expect("SLGSE_hit05_ 映射");
        assert_eq!(hit.id, 60, "SLGSE_hit05_ = 60");
        assert_eq!(hit.file, "seb_0605.wav", "SLG_SE.tbl 组 60 → seb_0605.wav");
        assert_eq!(hit.max_instances, WE200_HIT_MAX_INSTANCES, "组 60 #1=2");
        assert_eq!(&hit.fields[0..4], ["2", "360", "360", "0"], "组 60 #1..#4 原始字段");
        assert_eq!(nametable::filehash(&hit.file), WE200_HIT_FILE_HASH);
        // 未知符号 / 坏字节 → Err，不猜。
        assert!(resolve_se_by_symbol(&se_bytes, &sym_bytes, "SLGSE_nope_").is_err());
        assert!(resolve_se_by_symbol(&[0u8; 8], &sym_bytes, WE200_FIRE_SYMBOL).is_err());
        assert!(resolve_se_by_symbol(&se_bytes, &[0u8; 8], WE200_FIRE_SYMBOL).is_err());
        // 两个 wav 必须都在只读容器里（gadat012.pak #90 / #119）。
        assert!(lib.locate(&AssetKey::path(WE200_FIRE_FILE_FALLBACK)).is_some());
        assert!(lib.locate(&AssetKey::path(WE200_HIT_FILE_FALLBACK)).is_some());
    }

    /// 真资源：`SlgSfx::open_with` 用真实表链装载 WE200 两个 SE 并通过 fmt-audio `BlockReader`
    /// 解出样本；SE21（seb_0711.wav）既有装载不受影响；不播放（不碰声卡）。
    #[test]
    fn we200_real_wavs_decode_with_fmt_audio_block_reader() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let sfx = SlgSfx::open_with(Ok(lib));
        assert!(sfx.diagnostics().is_empty(), "真实 WE200 SE 不应有诊断：{:?}", sfx.diagnostics());
        assert_eq!(sfx.we200_se_ids(), (Some(38), Some(60)), "符号表解析出的真实 SE 号");
        assert_eq!(sfx.we200_resolved_by_table(), (true, true));
        assert_eq!(sfx.we200_max_instances(), (2, 2), "表 #1 活跃实例上限");
        assert_eq!(sfx.we200_fire_file_name(), "seb_0504.wav");
        assert_eq!(sfx.we200_hit_file_name(), "seb_0605.wav");

        let fire = sfx.we200_fire_sound().expect("seb_0504.wav 应解码成功");
        assert_eq!(fire.file, "seb_0504.wav");
        assert_eq!(fire.source_bytes, WE200_FIRE_FILE_BYTES, "4,186 B RIFF");
        assert_eq!(fire.format_tag, 2, "MS ADPCM");
        assert_eq!(fire.channels, 1, "单声道");
        assert_eq!(fire.sample_rate, WE200_SE_SAMPLE_RATE, "22050 Hz");
        assert_eq!(fire.samples.len(), WE200_FIRE_SAMPLES, "fact 7840 样本");
        assert!((fire.duration_secs() - 0.35556).abs() < 0.002, "≈0.356 s：{}", fire.duration_secs());
        assert!(fire.samples.iter().any(|&x| x != 0), "真实解码样本不应全零");

        let hit = sfx.we200_hit_sound().expect("seb_0605.wav 应解码成功");
        assert_eq!(hit.file, "seb_0605.wav");
        assert_eq!(hit.source_bytes, WE200_HIT_FILE_BYTES, "10,842 B RIFF");
        assert_eq!(hit.format_tag, 2, "MS ADPCM");
        assert_eq!(hit.channels, 1);
        assert_eq!(hit.sample_rate, WE200_SE_SAMPLE_RATE);
        assert_eq!(hit.samples.len(), WE200_HIT_SAMPLES, "fact 20575 样本");
        assert!((hit.duration_secs() - 0.93311).abs() < 0.002, "≈0.933 s：{}", hit.duration_secs());
        assert!(hit.samples.iter().any(|&x| x != 0));

        // 既有 0x1002 SE21 / SE20 装载不变（seb_0711.wav 10,842 B / 20,940 样本）。
        assert_eq!(sfx.hit_file_name(), "seb_0711.wav");
        assert_eq!(sfx.hit_sound().map(|s| s.samples.len()), Some(HIT_SAMPLES));
        assert_eq!(sfx.start_file_name(), "seb_0712.wav");
        assert_eq!(sfx.counts(), (0, 0, 0, 0, false), "仅装载未播放");
    }

    /// 实例池状态机（假后端，不碰声卡）：`#1=2` → 至多 2 个活跃；同 tick 合并；池满跳过不 spawn；
    /// 播完后可复用槽位；`stop` 回收全部线程（active=0，幂等）。
    #[test]
    fn we200_voice_pool_caps_at_two_dedupes_and_recycles_without_sound_card() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(1_000);
        let mut sfx = sfx_with_fake_we200(Arc::clone(&sink), true, 2);
        // 同 tick 6 次开火请求 → 1 次起播 + 5 次 dedupe（都在 45ms 窗口内）。
        for _ in 0..6 {
            sfx.play_we200_fire();
        }
        let c = sfx.we200_fire_counts();
        assert_eq!(c, (6, 1, 5, 0, 0, 0), "requested/started/deduped/busy/unavailable/muted");
        assert!(wait_until(500, || sink.active.load(Ordering::SeqCst) == 1));
        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        // 超过去重窗口再请求 → 第 2 个并发实例（#1=2 允许）。
        std::thread::sleep(Duration::from_millis(WE200_DEDUPE_MS + 25));
        sfx.play_we200_fire();
        let c = sfx.we200_fire_counts();
        assert_eq!(c, (7, 2, 5, 0, 0, 0));
        assert!(wait_until(500, || sink.active.load(Ordering::SeqCst) == 2));
        assert_eq!(sink.max_active.load(Ordering::SeqCst), 2, "并发峰值 = #1 = 2");
        // 再超过去重窗口：2 个槽位都还在播（fake hold 1s）→ 跳过 busy，不 spawn 第 3 个线程。
        std::thread::sleep(Duration::from_millis(WE200_DEDUPE_MS + 25));
        sfx.play_we200_fire();
        let c = sfx.we200_fire_counts();
        assert_eq!(c, (8, 2, 5, 1, 0, 0), "第 3 个并发越过 #1=2 → busy skip");
        assert_eq!(sink.calls.load(Ordering::SeqCst), 2, "busy 时不得 spawn 新线程");
        assert_eq!(sink.max_active.load(Ordering::SeqCst), 2);
        // 命中 SE 是独立实例池：同 tick 3 次 → 1 起播 + 2 dedupe（不与开火共享上限）。
        for _ in 0..3 {
            sfx.play_we200_hit();
        }
        let h = sfx.we200_hit_counts();
        assert_eq!(h, (3, 1, 2, 0, 0, 0));
        assert!(wait_until(500, || sink.active.load(Ordering::SeqCst) == 3));
        assert_eq!(sink.max_active.load(Ordering::SeqCst), 3, "fire×2 + hit×1 = 3 ≤ 2+2");
        // 回收：stop 停并 join 全部槽位，active 归零、重复 stop 幂等。
        sfx.stop();
        assert_eq!(sfx.we200_fire_active(), 0);
        assert_eq!(sfx.we200_hit_active(), 0);
        assert_eq!(sink.active.load(Ordering::SeqCst), 0);
        let calls = sink.calls.load(Ordering::SeqCst);
        sfx.stop();
        assert_eq!(sink.calls.load(Ordering::SeqCst), calls, "重复 stop 不应多起线程");
        assert!(!sfx.is_hit_active(), "SE21 槽不受影响");
    }

    /// 资源/容器缺失：WE200 两个 SE 计数并静默，不起线程、不 panic。
    #[test]
    fn we200_missing_sound_degrades_silently() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(10);
        let mut sfx = sfx_with_fake_we200(Arc::clone(&sink), false, 2);
        sfx.play_we200_fire();
        sfx.play_we200_fire();
        sfx.play_we200_hit();
        assert_eq!(sfx.we200_fire_counts(), (2, 0, 0, 0, 2, 0), "不可用 → skip=unavailable，不起线程");
        assert_eq!(sfx.we200_hit_counts(), (1, 0, 0, 0, 1, 0));
        assert_eq!(sink.calls.load(Ordering::SeqCst), 0);
        assert_eq!(sfx.we200_fire_active(), 0);
        // 坏 RIFF → Err，不伪造样本。
        assert!(decode_hit_wav(&[0u8; 13], "seb_0504.wav").is_err());
        assert!(decode_hit_wav(&[0u8; 13], "seb_0605.wav").is_err());
    }

    // -----------------------------------------------------------------------
    // docs/242 §7.1：共享 plan / dispatch（debug 沙箱与正常 AdvScene 泵共用）
    // -----------------------------------------------------------------------

    /// **空事件是彻底 no-op**：不构造 `SlgSfx`（`slot` 仍是 `None`）、不读容器、不建线程。
    /// 这是「默认 M1 零音频开销」的唯一保证点 —— 只要它成立，默认 0111 行为不可能变化。
    #[test]
    fn play_sfx_tick_empty_events_never_constructs_player() {
        let mut slot: Option<SlgSfx> = None;
        play_sfx_tick(&mut slot, &[]);
        assert!(slot.is_none(), "空事件绝不能懒建 SlgSfx（不读容器/不建线程/不打日志）");
        // 已有播放器时也不得被停掉/重建（只 no-op）。
        let sink = FakeSink::new(1);
        let mut slot = Some(sfx_with_fake(Arc::clone(&sink), true));
        play_sfx_tick(&mut slot, &[]);
        assert!(slot.is_some());
        assert_eq!(slot.as_ref().unwrap().counts().0, 0, "空事件不得调 play_hit");
        assert_eq!(slot.as_ref().unwrap().counts().3, 0, "空事件不得调 play_start");
        assert_eq!(sink.calls.load(Ordering::SeqCst), 0);
    }

    /// 共享 plan：逐事件类型/槽位生成计数，与 debug 沙箱 `sfx_tick_plan_coalesces_*` 同口径。
    /// 只依赖事件类型（不碰资源/声卡）。
    #[test]
    fn plan_sfx_tick_covers_all_nine_event_kinds() {
        assert_eq!(plan_sfx_tick(&[]), SfxTickPlan::default(), "空事件 → 全零计划");
        // 0x1002：同 id #1=1 → bool 合并（多舰同帧只请求一次）。
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::BeamStart; 6]),
            SfxTickPlan { start: true, ..SfxTickPlan::default() },
            "6×BeamStart → play_start 一次"
        );
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::BeamHit; 6]),
            SfxTickPlan { hit: true, ..SfxTickPlan::default() },
            "6×BeamHit → play_hit 一次"
        );
        // 单事件逐项（**9 个变体全覆盖**，含飞行/命中各自独立计数）。
        let cases = [
            (SlgSfxEvent::We200Fire, SfxTickPlan { we200_fire: 1, ..SfxTickPlan::default() }),
            (SlgSfxEvent::We200Hit, SfxTickPlan { we200_hit: 1, ..SfxTickPlan::default() }),
            (SlgSfxEvent::We202Fire, SfxTickPlan { we202_fire: 1, ..SfxTickPlan::default() }),
            (SlgSfxEvent::We202Hit, SfxTickPlan { we202_hit: 1, ..SfxTickPlan::default() }),
            (SlgSfxEvent::We202Fly, SfxTickPlan { we202_fly: 1, ..SfxTickPlan::default() }),
            // docs/245：WE670 是**独立事件类型**（不复用 WE200 的），三管齐射 → 每管一条。
            (SlgSfxEvent::We670Fire, SfxTickPlan { we670_fire: 1, ..SfxTickPlan::default() }),
            (SlgSfxEvent::We670Hit, SfxTickPlan { we670_hit: 1, ..SfxTickPlan::default() }),
        ];
        for (ev, expected) in cases {
            assert_eq!(plan_sfx_tick(&[ev]), expected, "{ev:?} 的计划");
        }
        // 混合帧：WE200 两发 + WE200 三命中 + 0x1002 起手/命中，互不冒充。
        let mixed = [
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::We200Fire,
            SlgSfxEvent::We200Fire,
            SlgSfxEvent::BeamHit,
            SlgSfxEvent::We200Hit,
            SlgSfxEvent::We200Hit,
            SlgSfxEvent::We200Hit,
            SlgSfxEvent::We202Fire,
            SlgSfxEvent::We202Hit,
            SlgSfxEvent::We202Fly,
        ];
        assert_eq!(
            plan_sfx_tick(&mixed),
            SfxTickPlan {
                hit: true,
                start: true,
                we200_fire: 2,
                we200_hit: 3,
                we202_fire: 1,
                we202_hit: 1,
                we202_fly: 1,
            ..SfxTickPlan::default() }
        );
        // docs/245：WE670 三管齐射 → we670_fire=3；且**不得**串到 we200_fire（事件类型独立）。
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::We670Fire; 3]),
            SfxTickPlan { we670_fire: 3, ..SfxTickPlan::default() },
            "3×We670Fire → we670_fire=3 且 we200_fire 必须为 0（独立事件类型）"
        );
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::We670Hit; 3]),
            SfxTickPlan { we670_hit: 3, ..SfxTickPlan::default() },
            "3×We670Hit → we670_hit=3 且 we200_hit 必须为 0"
        );
    }

    /// `SlgSfx::play_plan` 的调用顺序与 debug 沙箱原内联实现一致：
    /// `hit` → `start` → WE200 fire → WE200 hit → WE202 fire → WE202 hit → WE202 fly。
    ///
    /// 用假后端 + 直接读各池的 `requested` 计数证明「计划里的 n 就是请求了 n 次」；
    /// 不打开声卡、不依赖资源。
    #[test]
    fn play_plan_dispatches_each_kind_with_plan_counts() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(1);
        let mut sfx = sfx_with_fake(Arc::clone(&sink), true);
        // 全零计划：一个接口都不调（不打印、不起线程）。
        sfx.play_plan(&SfxTickPlan::default());
        assert_eq!(sfx.counts().0, 0);
        assert_eq!(sfx.counts().3, 0);
        assert_eq!(sfx.we200_fire_counts().0, 0);
        assert_eq!(sink.calls.load(Ordering::SeqCst), 0);
        // 单帧混合计划：每类按计数字段请求对应次数（voices 自己的去重/池上限另算 requested）。
        sfx.play_plan(&SfxTickPlan {
            hit: true,
            start: true,
            we200_fire: 2,
            we200_hit: 3,
            we202_fire: 1,
            we202_hit: 1,
            we202_fly: 1,
        ..SfxTickPlan::default() });
        assert_eq!(sfx.counts().0, 1, "hit → play_hit 一次");
        assert_eq!(sfx.counts().3, 1, "start → play_start 一次");
        assert_eq!(sfx.we200_fire_counts().0, 2, "we200_fire=2 → play_we200_fire×2");
        assert_eq!(sfx.we200_hit_counts().0, 3, "we200_hit=3 → play_we200_hit×3");
        assert_eq!(sfx.we202_fire_counts().0, 1);
        assert_eq!(sfx.we202_hit_counts().0, 1);
        assert_eq!(sfx.we202_flying_counts().0, 1);
        sfx.stop();
    }

    /// 共享入口的非空路径：懒建播放器 + 派发（后端坏 → 静默降级，不 panic）。
    /// 这里用 `open_with_backend(Err(容器))`：WE200/WE202 声音不可用 → 只计数跳过；
    /// 证明「无设备/坏资源时泵仍然跑完、不 panic」。
    #[test]
    fn play_sfx_tick_nonempty_lazily_opens_and_degrades_without_device() {
        let _guard = crate::audio::TEST_AUDIO_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = FakeSink::new(1);
        let mut slot: Option<SlgSfx> = None;
        // 首次非空事件 → 走可注入的 `open`（生产是 `SlgSfx::open`；这里用「容器打不开」
        // 的构造器，与生产无设备降级路径完全一致，且不依赖资源目录）。
        let sink_for_open = Arc::clone(&sink);
        play_sfx_tick_with(&mut slot, &[SlgSfxEvent::We200Fire, SlgSfxEvent::BeamHit], || {
            SlgSfx::open_with_backend(
                Err("测试用：没有容器".to_owned()),
                sink_for_open as Arc<dyn HitSink>,
            )
        });
        let sfx = slot.as_ref().expect("非空事件后播放器应被懒建");
        assert_eq!(sfx.we200_fire_counts().0, 1, "事件被消费 → plan → play_we200_fire");
        assert_eq!(sfx.counts().0, 1, "BeamHit → play_hit");
        assert!(!sfx.diagnostics().is_empty(), "容器打不开 → 有诊断，未 panic");
        assert_eq!(sink.calls.load(Ordering::SeqCst), 0, "声音不可用 → 后端一次都不被调");
        // 已有播放器时，`open` 闭包绝不能再被调用（懒建只发生一次）。
        play_sfx_tick_with(&mut slot, &[SlgSfxEvent::We202Fire], || {
            panic!("已有播放器时不得重新 open")
        });
        assert_eq!(slot.as_ref().unwrap().we202_fire_counts().0, 1);
        // 非空 → 不 panic，且事件真的到达播放器（计数可观察）。
        slot = None;
    }
}
