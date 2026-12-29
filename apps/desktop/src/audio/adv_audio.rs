//! ADV 场景音频：把 `\Bgm` / `\Se` / `\Voice` 三个脚本动作变成**真能听见的声音**。
//!
//! # 这个文件解决什么问题
//!
//! 在它之前，`adv_driver.rs` 把 `Action::PlayBgm` / `PlaySe` / `PlayVoice`
//! 全部吞进 `side_effects += 1` —— 数字在涨，但**一个采样都没进设备**。
//! 本模块补上「查表 → 找容器 → 起播放线程 → 换曲时收掉上一路」这条链路。
//!
//! # 三层结构（每层的职责边界是硬的）
//!
//! | 层 | 在这 | 做什么 |
//! |---|---|---|
//! | 语义层 | [`ChannelSet`] | 编号 → 文件名（`adv_sound.tbl`）、几路并发、谁该打断谁 |
//! | 线程层 | [`VoiceChannel`] | 每一路一个线程 + 一个停止标志 |
//! | 设备层 | [`crate::audio::play_with_stop`] | 已有代码，一行没改语义 |
//!
//! # 为什么「一路一个线程」而不是自己写 mixer
//!
//! 原版是**软件混音**：9 路（7 SE + 1 语音 + 1 BGM）的声音在 exe 里
//! 相加成一路再交给 DirectSound 的**单个** buffer（`docs/38` §4.4）。
//! 我们没有那台 mixer，但 `waveOut` 本身支持**多个设备句柄**，
//! 于是让 Windows 的混音器替我们做件事：
//!
//! * 每一路 `waveOutOpen` 一个句柄，操作系统混；
//! * 每路一条线程，互不阻塞（BGM 无限循环时不会挡住 SE）；
//! * 停止 = 置标志，线程在 ≤46 ms 内收尾（并走 100ms 淡出）。
//!
//! **代价**（必须写清楚，不能假装没有）：原版是**一个** buffer、一段
//! 确定的软件混音；我们是 N 个 buffer 交给系统混。两者听感等价，
//! 但**采样级不等价** —— 所以 `PlayReport` 的数字只能证明「这一路自己
//! 吐了多少样本」，不能证明「原版在同一时刻是什么波形」。
//!
//! # 与 `BackgroundBgm`（`--title` 用的那个）的区别
//!
//! `BackgroundBgm` 是**一次性**的：起一个线程、播一首、关窗时停，生命周期
//! 等于窗口。ADV 需要的是**可反复换曲的通道**：播 35 次不同的 BGM、
//! 76 次不同的 SE，中间还要互相打断。所以这里不复用 `BackgroundBgm`，
//! 而是把「一路声音」抽象成 [`VoiceChannel`]（名字沿用「声道」的旧义），
//! 由 [`ChannelSet`] 管多路。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use fmt_tbl::Iidx;

use super::library::Library;
use super::{play_with_stop_channel, AudioChannel, PlayReport, PlayRequest};
use asset_source::AssetKey;

/// `adv_sound.tbl` 的容器位置：`gadat000.pak` 第 7 条（`docs/35` §6.2 实测）。
///
/// 不写死「打开哪个容器」而是按名字全局搜（[`SoundTable::open`]），
/// 是因为写死编号会在换数据版本时静默失效 —— 而静默失效的音频最难查。
const SOUND_TABLE_NAME: &str = "adv_sound.tbl";

/// BGM 表段名（字节级证据：exe 里 `0x000E2318` 处有字面量 `ADV_BGM`）。
const SECTION_BGM: &str = "ADV_BGM";

/// 音效表段名（字节级证据：exe 里 `0x000E2E34` 处有字面量 `ADV_SE`）。
const SECTION_SE: &str = "ADV_SE";

/// ADV 场景最多几路音效并发（`sub_41D960` 的 `v10 = 7`，`docs/38` §4.4）。
///
/// 槽号是 **1-based**（1..=7，`docs/50` 的 `if (v3 && v3 <= 7)`），
/// 数组是 0-based，转换在 [`ChannelSet::play_se`] 里。
pub const MAX_SE_CHANNELS: usize = 7;

/// 同上，但作为 `u8` —— 槽号来自脚本，用 `u8` 判范围最直接。
pub const MAX_SE_CHANNELS_U8: u8 = 7;

/// 一个脚本里的音频动作，已经解析成「要播哪个文件」。
///
/// # 为什么要把「编号」和「文件名」分开
///
/// `\Bgm(0,35,3,2.0,3.0)` 里的 `35` 是**表的键**，不是文件名。
/// 表把 `35` 映射到 `BGM_A16.wav`（`ADV_BGM` 段）。
/// 直接把 `35` 拼成 `BGM_A35.wav` 会静默找不到文件 ——
/// 这正是本任务开始前的状态（而且 `BGM_A35` 根本不存在，只到 A24）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdvSound {
    /// 播这一首 BGM（文件名已查表得到，如 `BGM_A16.wav`）。
    Bgm { file: String },
    /// 停 BGM（脚本里 `\Bgm(0,0,...)`；id 0 在 `ADV_BGM` 里没有条目）。
    StopBgm,
    /// 播这个音效。
    Se { file: String, id: u32 },
    /// 这个 SE 编号在表里有条目但值是空的（`ADV_SE` 的 4、5）——
    /// **不是错误**，是原版数据里就「没有声音」。
    SeSilent { id: u32 },
    /// 编号在表里查不到。附上编号与段名，报告里能直接看出是哪张表的洞。
    Missing { section: &'static str, id: u32 },
}

/// `adv_sound.tbl` 的样子：两张「编号 → 文件名」的映射。
///
/// # 为什么要在内存里解析成 `HashMap` 而不是每次查表
///
/// `Iidx` 的 `get_by_index` 是**线性扫描**（`records.iter().find(...)`）。
/// 一个 30 分钟的 ADV 场景会发上百次音频动作，每次线性扫 134 条记录
/// 加起来仍然是微秒级 —— 但更要紧的是：解析成 map 之后，
/// 「这个编号在不在表里」变成**一次哈希**，错误处理路径变短，
/// 而错误处理正是这里最容易出 bug 的地方（见 [`AdvSound::Missing`]）。
pub struct SoundTable {
    /// BGM：编号 → 文件名。
    bgm: std::collections::HashMap<u32, String>,
    /// SE：编号 → 文件名（空串表示「这条声音是空的」）。
    se: std::collections::HashMap<u32, String>,
}

impl SoundTable {
    /// 从资源库找到并解析 `adv_sound.tbl`。
    ///
    /// # 为什么整块读进内存
    ///
    /// 表只有 **1315 字节**（`tools/iidx_dump.py` 实测 decomp=1315）。
    /// 「真流式」铁律针对的是 4 MB 的 wav，不是 1.3 KB 的索引 ——
    /// 为了 1.3 KB 去搞一个流式表解析器是本末倒置。
    pub fn open(lib: &Library) -> Result<Self, String> {
        let key = AssetKey::path(SOUND_TABLE_NAME);
        let (src, key) = lib
            .locate(&key)
            .ok_or_else(|| format!("容器里找不到 {SOUND_TABLE_NAME}"))?;
        let size = src.size(&key).map_err(|e| e.to_string())?;
        // 设上限防止把「一个 4 MB 的同名 wav」当表读进来。
        const MAX_TABLE_BYTES: u64 = 256 * 1024;
        if size > MAX_TABLE_BYTES {
            return Err(format!(
                "{SOUND_TABLE_NAME} 有 {size} 字节，超过 {MAX_TABLE_BYTES} 的上限，疑似认错文件"
            ));
        }
        let buf = src.read_small(&key, MAX_TABLE_BYTES as usize)
            .map_err(|e| e.to_string())?;
        let table = Iidx::parse(&buf).map_err(|e| format!("{SOUND_TABLE_NAME} 解析失败: {e}"))?;

        Ok(Self {
            bgm: collect_section(&table, SECTION_BGM),
            se: collect_section(&table, SECTION_SE),
        })
    }

    /// 直接从一个表的字节构造（单测用，不碰容器）。
    #[cfg(test)]
    #[allow(dead_code, reason = "留给将来的合成表单测；当前所有测试都走真实容器")]
    fn from_bytes(buf: &[u8]) -> Result<Self, String> {
        let table = Iidx::parse(buf).map_err(|e| e.to_string())?;
        Ok(Self {
            bgm: collect_section(&table, SECTION_BGM),
            se: collect_section(&table, SECTION_SE),
        })
    }

    /// BGM 编号对应的文件名。`None` = 表里没有这一条。
    pub fn bgm_file(&self, id: u32) -> Option<&str> {
        self.bgm.get(&id).map(String::as_str).filter(|s| !s.is_empty())
    }

    /// SE 编号对应的文件名。空串也返回 `Some("")`，由调用方区分「空条目」。
    pub fn se_file(&self, id: u32) -> Option<&str> {
        self.se.get(&id).map(String::as_str)
    }

    /// 表里有多少条 BGM（诊断用）。
    pub fn bgm_len(&self) -> usize {
        self.bgm.len()
    }

    /// 表里有多少条 SE（诊断用）。
    pub fn se_len(&self) -> usize {
        self.se.len()
    }

    /// 把 `\Bgm` 的编号解析成动作。
    ///
    /// # id 0 = 「停 BGM」是**推断**，不是实证
    ///
    /// 依据（三条都只是强相关，不是直接读到分支）：
    /// 1. `ADV_BGM` 段里**没有** 0 这一条；
    /// 2. 脚本里 `\Bgm(0,0,...)` 出现 17 次，**每次都紧跟** `\gfade` / `\gCut` /
    ///    `\SceneChg` —— 全是「场景要换掉了」的位置；
    /// 3. 其余 1402 次 `\bgm` 的第 2 参从不落在 0 以外的空档。
    ///
    /// 反向证据不存在（没有哪一处 `\Bgm(0,...)` 看起来像要播东西）。
    /// 所以按「停」实现，**但调用方必须知道这是推断**：
    /// 万一是「播 BGM 编号 0」，我们的行为是不出声，而不是放错曲子。
    pub fn resolve_bgm(&self, id: u32) -> AdvSound {
        if id == 0 {
            return AdvSound::StopBgm;
        }
        match self.bgm_file(id) {
            Some(f) => AdvSound::Bgm { file: f.to_owned() },
            None => AdvSound::Missing {
                section: SECTION_BGM,
                id,
            },
        }
    }

    /// 把 `\Se` 的编号解析成动作。
    pub fn resolve_se(&self, id: u32) -> AdvSound {
        match self.se_file(id) {
            Some("") => AdvSound::SeSilent { id },
            Some(f) => AdvSound::Se {
                file: f.to_owned(),
                id,
            },
            None => AdvSound::Missing {
                section: SECTION_SE,
                id,
            },
        }
    }
}

/// 把一个段里的 ordinal 条目收成 `编号 → 文件名`。
///
/// # 为什么值要按 Latin-1 解
///
/// 文件名字段是**纯 ASCII**（`BGM_A16.wav`），但 `Iidx` 的值是原始字节，
/// 若某条含 0x80 以上的字节，`from_utf8` 会整条失败并把它变成「查不到」——
/// 那是**静默丢声音**。`value_latin1` 永远不会失败，最坏情况是名字里
/// 出现几个乱码字符（随后 `locate` 找不到，报 `Missing`，可诊断）。
fn collect_section(table: &Iidx<'_>, section: &str) -> std::collections::HashMap<u32, String> {
    let mut out = std::collections::HashMap::new();
    for entry in table.entries_in(section) {
        // `adv_sound.tbl` 的两段都是 **ordinal** 条目：名字字段为空
        // （`name_off == 0`，物化后就是 `Entry::name == None`），
        // 编号存在 `key` 里。named 条目没有编号，强行当编号用会跟真正的
        // 编号撞车（同段里若两者都有），所以跳过。
        if entry.name.is_some() {
            continue;
        }
        out.insert(entry.key, entry.value_latin1());
    }
    out
}

/// 一路声音（BGM / 一句语音 / 一个音效）的播放线程。
///
/// # 生命周期
///
/// `start` 起线程 → 线程自己跑 `play_with_stop` 到播完/被打断 → 主线程
/// 要么 `stop`（打断，等线程收尾），要么让它自己跑完再 `collect` 取报告。
///
/// **`Drop` 会 stop**：一路声音忘在手里不能变成「进程退了还在响」，
/// 也不能变成「线程泄漏」。所以这里宁可多等一个缓冲（≤46 ms + 100ms 淡出）。
pub struct VoiceChannel {
    /// 停止标志（`true` = 请收尾）。
    stop: Arc<AtomicBool>,
    /// 线程句柄。`stop`/`collect` 会取走它。
    handle: Option<std::thread::JoinHandle<Result<PlayReport, String>>>,
    /// 这一路在播什么（报告用）。
    label: String,
}

impl VoiceChannel {
    /// 起一路。`label` 只用于报告。
    ///
    /// # 为什么 `Library` 要 `move` 进去
    ///
    /// 线程需要 `'static`。`Library` 里有 `HubArchive`，而 `HubArchive`
    /// 里的文件句柄池是 `Mutex`（见 `crates/fmt-hub/src/archive.rs`），
    /// 结构上**不能**廉价共享给多个线程的 `'static` 生命周期。
    /// 所以每个通道各持一份 `Library`（12 个容器索引，每个 ≤152 KiB，
    /// 实测总计约 1.2 MB）。9 路并发最多 11 MB —— 相比 16 GB 内存可接受，
    /// 而且**这就是不写 mixer 的代价**，明写在这里而不是藏起来。
    fn start(lib: Library, req: PlayRequest, label: String, channel: AudioChannel) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);

        let handle = std::thread::spawn(move || -> Result<PlayReport, String> {
            play_with_stop_channel(&lib, &req, Some(stop_for_thread), Some(channel))
                .map_err(|e| e.to_string())
        });

        Self {
            stop,
            handle: Some(handle),
            label,
        }
    }

    /// 这一路在播什么（`BGM_A16.wav` / `SE sea_0003.wav` 之类）。
    pub fn label(&self) -> &str {
        &self.label
    }

    /// 请求停止，并**等线程收尾**（含 100ms 淡出）。
    ///
    /// 返回这一路实际播了多少；线程 panic 或出错时返回 `Err`。
    pub fn stop(mut self) -> Result<PlayReport, String> {
        self.stop.store(true, Ordering::Relaxed);
        match self.handle.take() {
            Some(h) => h.join().unwrap_or_else(|_| Err("播放线程 panic 了".to_owned())),
            None => Err("线程已经取走过".to_owned()),
        }
    }

    /// **非阻塞**回收：线程已经结束就 `join` 并交出报告，否则 `None` 原样返回自己。
    ///
    /// 用于「打断语音但不想卡渲染线程」——见 [`AdvAudio::stop_voice_nonblocking`]。
    pub fn try_join(mut self) -> Result<Option<PlayReport>, VoiceChannel> {
        let finished = self
            .handle
            .as_ref()
            .map(|h| h.is_finished())
            .unwrap_or(true);
        if !finished {
            return Err(self);
        }
        match self.handle.take() {
            // 线程 panic 时没有报告可给：算作已回收（不算失败 —— 语音是提示层）。
            Some(h) => Ok(h.join().unwrap_or_else(|_| Err("播放线程 panic 了".to_owned())).ok()),
            None => Ok(None),
        }
    }

    /// 不等：只置标志。用于「要收好几路，先一起置位再一起等」。
    fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// 线程是否已经结束（非阻塞，用于 SE 回收）。
    fn is_finished(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| h.is_finished())
    }

    /// 取回一个**已经结束**的线程的报告（未结束则返回 `None`，不阻塞）。
    fn take_if_finished(&mut self) -> Option<Result<PlayReport, String>> {
        if !self.is_finished() {
            return None;
        }
        self.handle
            .take()
            .map(|h| h.join().unwrap_or_else(|_| Err("播放线程 panic 了".to_owned())))
    }
}

impl Drop for VoiceChannel {
    fn drop(&mut self) {
        // 兜底：不 join 会泄漏线程；不置标志会一直循环下去。
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// 一个 ADV 场景的全部音频通道。
///
/// # 通道上限（照 `docs/38` §4.4）
///
/// | 通道 | 路数 | 原版证据 |
/// |---|---:|---|
/// | BGM | 1（换曲即打断旧的） | `sub_41D860` → `sub_4033B0` 单槽 |
/// | 语音 | 1（新语音打断旧语音） | `sub_41FBE0` 单槽 `this+234` |
/// | 音效 | 7（按槽号固定 7 槽、同槽替换） | `sub_41FD10` `v3 <= 7`（`sub_41D960` 的 `v10 = 7` 为槽数上限） |
///
/// 7 路 SE 是**按槽号索引的固定 7 槽**（`1..=7`）：同槽占用时先停后播、同槽替换，
/// 槽号越界则整体跳过，不存在「满了丢最旧」的轮转淘汰。
pub struct ChannelSet {
    /// 共享的「编号 → 文件名」表（所有通道一份）。
    table: SoundTable,
    /// 数据目录（每起一路要新开一份 `Library`）。
    lib_dir: std::path::PathBuf,
    /// 当前 BGM（`None` = 没在放）。
    bgm: Option<VoiceChannel>,
    /// 当前正在播放的 BGM 编号（用于同号 `\Bgm` 去重）。
    current_bgm_id: Option<u32>,
    /// 当前语音。
    voice: Option<VoiceChannel>,
    /// 已经 `request_stop` 但**还没收完**的语音（淡出中）。
    ///
    /// 打断语音时**不 join**，否则渲染线程要等一次 100 ms 淡出
    /// （实测占重帧 96%，见 `_tmp/diag-perf/PERF-REPORT.md`）。
    /// 这些通道在下一次 `play_voice`/`poll` 时顺带 `try_join` 回收。
    dying_voice: Vec<VoiceChannel>,
    /// 已 `request_stop` 但**还没收完**的 SE（同槽覆盖 / `\Se(gate=0)` 清槽）。
    ///
    /// 与 [`Self::dying_voice`] 同一条理由：停旧 SE **不许同步 `join`**。
    /// `docs/142` 实测（真声卡）：同槽覆盖一个正在播的 SE，`stop()` 让调用线程
    /// 阻塞 **571 ms**；清槽阻塞 **489 ms**。脚本里 `\Se` 的 1551 次播放中约
    /// 86% 落在「该槽上一路尚未自然播完」的线性段里 ⇒ 每次换页/转场里出现
    /// 效果音就是一次 0.5 s 级掉帧。改成只置标志，线程自己在后台淡出退出，
    /// 由 [`Self::reap_dying_se`] 在后续 SE 操作里非阻塞回收。
    dying_se: Vec<VoiceChannel>,
    /// 已 `request_stop` 但**还没收完**的 BGM（停曲 / 换曲），带收尾报告标签。
    ///
    /// 实测：`stop_bgm` 同步 `join` 阻塞调用线程 **295 ms**；换曲 **326 ms**。
    /// 脚本里 602 次 `\Bgm(0,…)`、274 次带曲目切换，且大量紧邻
    /// `\gFade`/`\RatShow`/`\SceneChg`（`docs/142`）。同样改成后台淡出、
    /// 由 [`Self::reap_dying_bgm`] 回收。
    dying_bgm: Vec<(VoiceChannel, &'static str)>,
    /// **固定的 7 个音效槽**（下标 0..7 对应原版槽号 1..7）。
    ///
    /// # 为什么是定长数组而不是 `Vec`
    ///
    /// 原版的音效槽是**按槽号索引的固定 7 槽**，不是动态池
    /// （`docs/50`，伪 C `sub_41FD10` @ `0x41FD10`）：
    ///
    /// ```c
    /// v3 = *(_DWORD *)(this + 11836);   // arg1 = 槽号
    /// if (v3 && v3 <= 7) {              // 越界【整体跳过】
    ///   ... *(_DWORD*)(this + 4*v3 + 904) = 新句柄;   // 第 v3 号槽
    /// }
    /// ```
    ///
    /// 槽号是脚本直接给的，**同一个槽号第二次播会覆盖上一次**
    /// （原版先 `StopWave` + `CloseWave` 再放新的）。
    /// 用 `Vec` + 「满了踢最旧」是**我们发明的策略，原版没有** ——
    /// 那会让「脚本指定第 3 槽」变成「实际进了某个随机空槽」。
    se: [Option<VoiceChannel>; MAX_SE_CHANNELS],

    /// 下一次 [`Self::play_bgm`] 调用要用的淡入时长（毫秒）。
    ///
    /// # 这是权宜之计，不是设计
    ///
    /// `\Bgm(a,b,c,d,e)` 的第 4 参是淡入、第 5 参是淡出（浮点秒），
    /// 由 `adv_driver` 解出来。但 `play_bgm(id)` 的签名只有编号，
    /// 而 `ChannelSet` 里也没有别的地方能带这两个值进来。
    ///
    /// 与其把 `play_bgm` 的签名改宽（会让另外 3 个测试调用点都要改），
    /// 先用一个「一次性参数」字段：`play_bgm_with_fade` 设它，`play_bgm` 读完就清零。
    ///
    /// **如果将来 `play_bgm` 的调用点变多，应该改成显式参数而不是这个字段。**
    pending_bgm_fade_in_ms: u32,
    /// 下一次 BGM 起播的**停止淡出**时长（毫秒）。`None` → 默认
    /// [`super::STOP_FADE_OUT_MS`]（100ms）。
    ///
    /// 地图 BGM 用：原版 `sub_403420` 起播（loop、无淡入）后，选事件时
    /// `sub_403540(B, sub_4121F0(200))` 把同一个 wave 的淡出设为 200ms
    /// （配置关动画时 1ms）—— StopWave 的 100ms 默认**不适用**这条路径。
    /// 我方播放线程的淡出时长在起播时就定在 `PlayRequest.fade_out_ms`，
    /// 所以地图起播时把它设为 `200`（或 `1`），之后 `stop_bgm()` 就是
    /// 「SetFadeOut + StopWave」的等价（线程在后台淡出，不阻塞渲染）。
    pending_bgm_fade_out_ms: Option<u32>,
    /// 全局增益（原版配置块里的三路音量）。
    gains: Gains,
    /// 累计起了多少路（报告用：证明「真的有声音进了设备」）。
    started: u64,
    /// 累计正常播完多少路。
    finished: u64,
    /// 已播完各路的报告（序号、标签、报告），报告里贴实测数字。
    pub reports: Vec<(String, PlayReport)>,
    /// 起线程失败的次数（容器打不开之类）。
    pub failures: Vec<String>,
    /// 已停止的 BGM 次数（`\Bgm(0,...)`）。
    pub bgm_stops: u64,
    /// 槽号越界（`\Se`/`\SeStateChg` 的槽号不在 1..=7）被整体跳过的次数。
    ///
    /// 原版是「静默跳过」，我们要能**看见**它发生了 —— 否则脚本里
    /// 写错槽号会表现为「这个音效莫名其妙没响」而无从排查。
    pub se_slot_out_of_range: u64,
    /// 收到的 `\SeStateChg` 次数（只为报告可见，见 [`ChannelSet::se_state_chg`]）。
    pub se_state_chg_count: u64,
    /// 因为表里没有而跳过的次数（按段名分组）。
    pub missing: std::collections::BTreeMap<(&'static str, u32), u64>,
    /// 单调递增的「总播出帧数」，供外部采样（证明在动）。
    pub frames_total: Arc<AtomicU64>,
    /// 仅测试：`true` 时 `spawn` 不打开资源/声卡，只装一个永不结束的假线程
    /// （供 map BGM 宿主接线测试计数，见 [`Self::test_only_with_bgm_map`]）。
    #[cfg(test)]
    test_only_fake_audio: bool,
    /// 仅测试：上一次 `build_bgm_request` 实际用的 `fade_out_ms`（验证 map 的 200/1ms）。
    #[cfg(test)]
    last_bgm_fade_out_ms: Option<u32>,
}

/// 三路增益（原版配置块的 `+20` / `+28` / `+36`）。
///
/// # 为什么单独一个结构体
///
/// `docs/38` 与任务书对「语音 / 音效」哪个是 179、哪个是 658 **说法相反**
/// （见 [`Gains::DEFAULT`] 的注释）。把它们收进一个结构体之后，
/// 将来仲裁结果出来只需要改**一处**，不必去三个调用点各改一遍。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gains {
    /// BGM（配置块 `+20`，`sub_40C650` 返回 700）。
    pub bgm: i32,
    /// 语音（配置块 `+28`，`sub_40C660` 返回 179）。
    pub voice: i32,
    /// 音效（配置块 `+36`，`sub_40C670` 返回 658）。
    pub se: i32,
}

impl Gains {
    /// 原版默认值。
    ///
    /// # ⚠ 语音/音效这两个数存在文档冲突，这里跟 exe 反汇编
    ///
    /// * `docs/38` L233-244 / L464-468：`sub_40C660()` 返回 **179** 标为
    ///   **语音**（`+28`），`sub_40C670()` 返回 **658** 标为 **音效**（`+36`）。
    /// * 任务书说「阶段 2 音效 179」「阶段 3 语音 658」—— **正好相反**。
    ///
    /// 这里采用 `docs/38` 的版本，因为它是**按地址逐函数抄下来的**，
    /// 而任务书那一行没有给地址。若仲裁结果相反，改 `DEFAULT` 三行即可。
    /// 默认附加增益为 0（原版默认值 700/179/658 由 `AudioChannel` 的 `RUNTIME_AUDIO` 统一提供，
    /// 避免在 `effective_amplitude` 中与 `GAS1` 通道增益双重衰减）。
    pub const DEFAULT: Self = Self {
        bgm: 0,
        voice: 0,
        se: 0,
    };
}

/// 原版 SE 音量档位表 `dword_4D44D8`（`docs/122`）：`[4699, 1880, 940, 0, -940, -1880]`。
///
/// `sub_41FB00(this, level, 1)`（`0x41FB00`）= `clamp(配置块 SE 基增益 + 本表[clamp(level,5)], 0, 4700)`；
/// 档位 3（脚本里 `\Se(1,3,0,id)` 的默认档）修正为 0，档位 4/5 更响（原版会夹到 0）。
pub const SE_VOLUME_LEVEL_GAIN: [i32; 6] = [4699, 1880, 940, 0, -940, -1880];

/// `sub_41FB00` 的档位修正部分（不含配置块的 SE 基增益）；`level > 5` 夹到 5。
pub fn se_volume_level_gain(level: u8) -> i32 {
    SE_VOLUME_LEVEL_GAIN[usize::from(level.min(5))]
}

impl ChannelSet {
    /// 打开表并准备通道（**不起任何声音**）。
    pub fn open() -> Result<Self, String> {
        let lib = Library::open_default()?;
        let table = SoundTable::open(&lib)?;
        Ok(Self {
            table,
            lib_dir: fmt_hub::data_dir(),
            bgm: None,
            current_bgm_id: None,
            voice: None,
            dying_voice: Vec::new(),
            dying_se: Vec::new(),
            dying_bgm: Vec::new(),
            // `[None; 7]` 要求 `Option<VoiceChannel>: Copy`，`VoiceChannel` 不是。
            // 用 `std::array::from_fn` 逐个生成，语义一样且不要求 `Copy`。
            se: std::array::from_fn(|_| None),
            pending_bgm_fade_in_ms: 0,
            pending_bgm_fade_out_ms: None,
            gains: Gains::DEFAULT,
            started: 0,
            finished: 0,
            reports: Vec::new(),
            failures: Vec::new(),
            bgm_stops: 0,
            se_slot_out_of_range: 0,
            se_state_chg_count: 0,
            missing: std::collections::BTreeMap::new(),
            frames_total: Arc::new(AtomicU64::new(0)),
            #[cfg(test)]
            test_only_fake_audio: false,
            #[cfg(test)]
            last_bgm_fade_out_ms: None,
        })
    }

    /// 覆盖三路增益（单测 / 验收用）。
    pub fn with_gains(mut self, gains: Gains) -> Self {
        self.gains = gains;
        self
    }

    /// 表里有几条 BGM / SE（诊断）。
    pub fn table_sizes(&self) -> (usize, usize) {
        (self.table.bgm_len(), self.table.se_len())
    }

    /// 只查表、不出声：编号 → BGM 解析结果（`--play-adv-sound` 的解析预览）。
    pub fn resolve_bgm_for_report(&self, id: u32) -> AdvSound {
        self.table.resolve_bgm(id)
    }

    /// 只查表、不出声：编号 → SE 解析结果。
    pub fn resolve_se_for_report(&self, id: u32) -> AdvSound {
        self.table.resolve_se(id)
    }

    /// 起了多少路 / 正常播完多少路。
    pub fn counts(&self) -> (u64, u64) {
        (self.started, self.finished)
    }

    /// 当前 BGM 的标签（`None` = 没在放）。
    pub fn bgm_label(&self) -> Option<&str> {
        self.bgm.as_ref().map(VoiceChannel::label)
    }

    /// 当前 BGM 的**编号**（`adv_sound.tbl` 的 `ADV_BGM` 键；`None` = 没在放）。
    ///
    /// # 为什么不能拿 [`Self::bgm_label`] 比对
    ///
    /// `bgm_label()` 给的是 `"BGM BGM_A16.wav"`（带前缀的**显示名**），
    /// 而重播要的是 `play_bgm_with_fade(id)` 的**编号** —— 同一个文件可能被
    /// 多个编号指向，用文件名当身份会在「35 与别的键都指向 A16」时认错。
    ///
    /// 唯一调用方是回跳快照（`PageSnapshot::bgm_restore`）：它要判断
    /// 「回跳之后音乐该不该重播」（同号不重播，否则每跳一次音乐就从头再来）。
    pub fn current_bgm_id(&self) -> Option<u32> {
        self.current_bgm_id
    }

    /// 当前语音的标签。
    pub fn voice_label(&self) -> Option<&str> {
        self.voice.as_ref().map(VoiceChannel::label)
    }

    /// 当前是否仍有语音在播放（`docs/95` §3.2 `sub_422230`: `IsVoicePlaying`）。
    ///
    /// 播放线程自然结束时返回 `false`，避免尚未被下一次 `\Voice` 覆盖时误判为仍在播放。
    pub fn is_voice_playing(&self) -> bool {
        self.voice.as_ref().is_some_and(|ch| !ch.is_finished())
    }

    /// 当前在放的音效标签（最多 7 个）。
    ///
    /// 顺序是**槽号顺序**（槽 1 在前），不是为了好看 —— 报告里对照脚本
    /// 的槽号时，位置即槽号（下标 `i` 对应槽号 `i + 1`）。
    pub fn se_labels(&self) -> Vec<&str> {
        self.se
            .iter()
            .filter_map(|s| s.as_ref().map(VoiceChannel::label))
            .collect()
    }

    /// 某个槽号当前在放什么（`None` = 空槽或槽号越界）。
    pub fn se_slot_label(&self, slot: u8) -> Option<&str> {
        if !(1..=MAX_SE_CHANNELS_U8).contains(&slot) {
            return None;
        }
        self.se[usize::from(slot - 1)]
            .as_ref()
            .map(VoiceChannel::label)
    }

    /// 有几个槽正在放。
    pub fn se_slots_busy(&self) -> usize {
        self.se.iter().filter(|s| s.is_some()).count()
    }

    /// 起一路新声音（内部用）。
    ///
    /// `Library::open_default()` 在这里调用 —— **每路一份**，理由见
    /// [`VoiceChannel::start`] 的注释。失败只记进 `failures` 不 panic：
    /// 一次容器打不开不该让整个 ADV 卡死（画面还要继续）。
    fn spawn(&mut self, req: PlayRequest, label: String, channel: AudioChannel) -> Option<VoiceChannel> {
        #[cfg(test)]
        if self.test_only_fake_audio {
            self.started += 1;
            return Some(VoiceChannel::test_only_dummy(&label));
        }
        let lib = match Library::open_dir(&self.lib_dir) {
            Ok(l) => l,
            Err(e) => {
                self.failures.push(format!("{label}: 打开容器失败 {e}"));
                return None;
            }
        };
        self.started += 1;
        Some(VoiceChannel::start(lib, req, label, channel))
    }

    /// 构造 BGM 播放请求（`fade_out_x10 == Some(0)` 时不循环）。
    ///
    /// # 换曲不再同步等旧曲（docs/142 改判）
    ///
    /// 原版 `sub_4033B0` 是单槽覆盖，`StopWave` 带 100ms 淡出。旧实现为了
    /// 「换曲时不叠音」在 `reap_stopped_bgm` 里同步 `join` 旧曲，注释曾写
    /// 「最多阻塞约 350ms，不会被感知」—— **实测是 326ms（换曲）/ 295ms（停曲）
    /// 卡在渲染线程上**，紧邻 `\gFade`/`\RatShow` 的效果帧直接掉帧。
    /// 现在旧曲只 `request_stop` 进 `dying_bgm` 后台淡出，新曲立即起播
    /// （代价：最多约一个淡出时长的叠化）；退出时才在 `shutdown` 里统一 `join`。
    fn build_bgm_request(
        &mut self,
        file: &str,
        fade_in_ms: u32,
        fade_out_x10: Option<i64>,
    ) -> PlayRequest {
        let fade_out_ms = self
            .pending_bgm_fade_out_ms
            .take()
            .unwrap_or(super::STOP_FADE_OUT_MS);
        #[cfg(test)]
        {
            self.last_bgm_fade_out_ms = Some(fade_out_ms);
        }
        PlayRequest {
            key: AssetKey::path(file),
            gain: self.gains.bgm,
            fade_in_ms,
            looping: fade_out_x10 != Some(0),
            max_secs: None,
            fade_out_ms,
        }
    }

    /// 当前 BGM 槽是否**真的在播**（有句柄且播放线程未结束）。
    ///
    /// 地图状态机 `this+16 → sub_403520`（`CDS::IsPlaying`）的等价物：
    /// 选事件时据此决定 `4417` 是否置位（200ms 淡出等待）。没有音频通道
    /// （`AdvDriver::audio() == None`）时宿主给 map 的 `bgm_playing` 恒 false。
    pub fn is_bgm_playing(&self) -> bool {
        self.bgm.as_ref().is_some_and(|ch| !ch.is_finished())
    }

    /// 地图 BGM 起播（原版 `0x40ED80` 12017-12018 / `0x412470` 14194-14195）：
    /// `sub_4033B0(B, this+4418)` 打开 `BGM_Axx.wav` → `sub_403420(B, 1, 0, 0)`。
    ///
    /// * flags=1 → **循环**（`play_bgm_with_fade(..., None)` 的 `looping = true`）；
    /// * 无淡入（`fade_in_x10 = Some(0)` → 0ms）；
    /// * 之后的停止走 `SetFadeOut(sub_4121F0(200))`：把 `fade_out_ms` 记为 200（或
    ///   `skip_transitions` 时 1），`stop_bgm()` 即开始这段淡出。
    ///
    /// 与 `\Bgm` 的差别：原版 map **不**做同号去重（Init 时先 StopWave+CloseWave
    /// 再 OpenWave+PlayWave），所以这里先 `stop_bgm()` 旧曲再由调用方调本函数。
    pub fn play_map_bgm(&mut self, id: u32, fade_out_ms: u32) {
        self.pending_bgm_fade_out_ms = Some(fade_out_ms);
        // 原版 `PlayWave(..., flags=1, 0)`：循环 + 无淡入（fade_in_x10 = Some(0)）。
        self.play_bgm_with_fade(id, Some(0), None);
    }

    /// 播 BGM，并显式指定淡入/淡出时长（**这是 `\Bgm` 的正确入口**）。
    ///
    /// # 两个参数的来源
    ///
    /// `\Bgm(a,b,c,d,e)` 的第 4/5 参，单位是**浮点秒**，`rt-vm` 已按 0.1 秒
    /// 转成整数（[`rt_vm::Action::PlayBgm::fade_in_x10`]）。
    ///
    /// # 同号去重与 `fade_out == 0`
    ///
    /// * 同号 `\Bgm` 且当前曲目仍在播放时直接返回，不打断重起（`sub_41F8C8` `*(this+940) == arg1`）。
    /// * `fade_out_x10 == Some(0)` 时 `looping = false`（`v13 == 0.0`）。
    pub fn play_bgm_with_fade(
        &mut self,
        id: u32,
        fade_in_x10: Option<i64>,
        fade_out_x10: Option<i64>,
    ) {
        if self.current_bgm_id == Some(id)
            && self.bgm.as_ref().is_some_and(|ch| !ch.is_finished())
        {
            // 同号去重：不重建请求，消费掉本次的一次性淡出参数，避免残留给下一首。
            self.pending_bgm_fade_out_ms = None;
            return;
        }
        // 0.1 秒单位 → 毫秒。负数或离谱值一律当 0（不淡入），
        // 不钳到某个「看起来合理」的上限 —— 那会掩盖解析错误。
        let fade_in_ms = match fade_in_x10 {
            Some(x) if x > 0 && x <= 600 => (x * 100) as u32, // ≤ 60 秒
            _ => 0,
        };
        self.play_bgm_inner(id, fade_in_ms, fade_out_x10);
    }

    /// 播 BGM（不带淡入参数；淡入取 [`Self::pending_bgm_fade_in_ms`]）。
    ///
    /// 外部代码应优先用 [`Self::play_bgm_with_fade`] —— 它带 `\Bgm` 的真实参数。
    /// 本函数保留给测试和「没有 fade 信息」的调用点。
    pub fn play_bgm(&mut self, id: u32) {
        let fade_in_ms = std::mem::take(&mut self.pending_bgm_fade_in_ms);
        self.play_bgm_inner(id, fade_in_ms, None);
    }

    fn play_bgm_inner(&mut self, id: u32, fade_in_ms: u32, fade_out_x10: Option<i64>) {
        if self.current_bgm_id == Some(id)
            && self.bgm.as_ref().is_some_and(|ch| !ch.is_finished())
        {
            self.pending_bgm_fade_out_ms = None;
            return;
        }
        match self.table.resolve_bgm(id) {
            AdvSound::StopBgm => {
                self.pending_bgm_fade_out_ms = None;
                self.stop_bgm();
            }
            AdvSound::Bgm { file } => {
                let req = self.build_bgm_request(&file, fade_in_ms, fade_out_x10);
                let label = format!("BGM {file}");
                // 先收旧的（若有），保证单槽语义。
                self.reap_stopped_bgm();
                if let Some(ch) = self.spawn(req, label, AudioChannel::Bgm) {
                    self.bgm = Some(ch);
                    self.current_bgm_id = Some(id);
                }
            }
            AdvSound::Missing { section, id } => {
                self.pending_bgm_fade_out_ms = None;
                *self.missing.entry((section, id)).or_insert(0) += 1;
            }
            // BGM 通道不会收到这两种（它们在 SE 段），保守地忽略而不是 panic。
            AdvSound::Se { .. } | AdvSound::SeSilent { .. } => {}
        }
    }

    /// 停 BGM（`\Bgm(0,...)`）。
    pub fn stop_bgm(&mut self) {
        self.bgm_stops += 1;
        self.current_bgm_id = None;
        self.reap_dying_bgm();
        if let Some(ch) = self.bgm.take() {
            // ★ 非阻塞（docs/142）：只置停止标志，线程在后台淡出。同步 `join` 实测
            // 阻塞调用线程 ≈ 295 ms（渲染线程上一整段 `\Bgm(0,…)` 后面紧跟的效果全掉帧）。
            ch.request_stop();
            self.dying_bgm.push((ch, "BGM(停止)"));
        }
    }

    /// 播一个音效，**按原版的固定槽号语义**。
    ///
    /// # 槽号语义（`docs/50`，伪 C `sub_41FD10` @ `0x41FD10`）
    ///
    /// ```c
    /// v3 = *(_DWORD *)(this + 11836);   // arg1 = 槽号
    /// if (v3 && v3 <= 7) {              // ① 越界 → 整体跳过
    ///   if (*(_DWORD*)(this + 4*v3 + 904)) {   // ② 该槽已有声音
    ///     if (CDS::IsPlaying(...)) CDS::StopWave(...);
    ///     CDS::CloseWave(...);                 //    → 先停旧的
    ///   }
    ///   ... 放新的 ...
    /// }
    /// ```
    ///
    /// 三条都必须照做，而且**越界不是钳位**：
    ///
    /// * `slot == 0` 和 `slot > 7` → **直接 return，什么都不做**。
    ///   不钳到 1 或 7，也不借用别的槽 —— 原版那个 `if` 是门卫，
    ///   不是取边界值。钳位会让「脚本写错槽号」变成「在某槽放出声音」，
    ///   比静默跳过更难查。
    /// * 该槽已有声音 → **先停掉**再起新的（单槽覆盖）。
    ///
    /// # 我们和原版唯一的差异
    ///
    /// 原版 `StopWave` 内置 100ms 淡出（`docs/38` §4.7(B)），我们一样走
    /// 100ms 淡出，所以这里是「停」而不是「砍」。差别只在实现：
    /// 原版是把同一个句柄重新填数据，我们是把线程收掉再起一条。
    pub fn play_se(&mut self, slot: u8, id: u32) {
        self.play_se_with_gain(slot, id, self.gains.se, false);
    }

    /// 读档重播一个 SE 槽 —— 原版 `sub_41C920` 的 `0x41D1E2`–`0x41D227`
    /// （`OpenWave → sub_41FB00(vol,1) → CDS::SetVolume → CDS::PlayWave`）。
    ///
    /// * `volume`：槽 `+2` 的档位字节；原版 `sub_41FB00(this, level, 1)`，本端口
    ///   以 `SE_VOLUME_LEVEL_GAIN[level.min(5)]` 叠加在运行时 SE 基增益（配置块
    ///   +36，默认 658）之上；档位 3 → 修正 0，即与普通 `\Se` 同响度。
    /// * `looping`：槽 `+4` 是否 `== 1`（`PlayWave(..., 1, 0)` 的循环位）。
    ///
    /// **调用方必须先按原版四项门卫过滤**（`SeSlot::replays_on_load`：
    /// `id / looping / volume / active` 全非 0）；本函数不再重复检查，
    /// 因为原版读档路径进门卫后是**无条件** `PlayWave`。
    pub fn play_se_restored(&mut self, slot: u8, id: u32, volume: u8, looping: bool) {
        let gain = self.gains.se.saturating_add(se_volume_level_gain(volume));
        self.play_se_with_gain(slot, id, gain, looping);
    }

    /// `play_se` / `play_se_restored` 的共同实现：固定 1..=7 槽，先停旧再起新。
    fn play_se_with_gain(&mut self, slot: u8, id: u32, gain: i32, looping: bool) {
        // ① 越界门卫：整体跳过。
        //
        // `slot` 是 `u8`，所以只需要判 `1..=7`（`0` 天然被排除）。
        if !(1..=MAX_SE_CHANNELS_U8).contains(&slot) {
            self.se_slot_out_of_range += 1;
            return;
        }
        // 槽号 1-based → 数组 0-based。
        let idx = usize::from(slot - 1);

        // 顺手回收其它槽里已经自然播完的声音（不影响本槽语义）。
        self.reap_finished_se();

        match self.table.resolve_se(id) {
            AdvSound::SeSilent { .. } => {
                // 表里有条目、值是空串 —— 原版数据就是「这条没声音」。
                //
                // 这里**仍然要先停掉本槽旧的**：原版是先 `StopWave`+
                // `CloseWave` 清槽、然后才去查表放新的。查表发现没声音，
                // 旧的已经停了。若我们跳过停止，行为就变了：
                // 「播一条空音效」会变成「上一首继续响」。
                self.stop_se_slot(idx);
            }
            AdvSound::Se { file, .. } => {
                // ② 该槽已有声音 → 先停旧的（对应 StopWave + CloseWave）。
                self.stop_se_slot(idx);

                let req = PlayRequest {
                    key: AssetKey::path(&file),
                    gain,
                    fade_in_ms: 0,
                    looping, // 脚本 \Se 是单次；读档只有 looping 槽才循环
                    max_secs: None,
                    fade_out_ms: super::STOP_FADE_OUT_MS,
                };
                let label = format!("SE[{slot}] {file}");
                if let Some(ch) = self.spawn(req, label, AudioChannel::Se) {
                    self.se[idx] = Some(ch);
                }
            }
            AdvSound::Missing { section, id } => {
                *self.missing.entry((section, id)).or_insert(0) += 1;
            }
            AdvSound::Bgm { .. } | AdvSound::StopBgm => {}
        }
    }

    /// 清空指定 1-based 音效槽（`gate == 0` 时只停旧声不播新声，`sub_41FD10`）。
    pub fn clear_se_slot(&mut self, slot: u8) {
        if !(1..=MAX_SE_CHANNELS_U8).contains(&slot) {
            self.se_slot_out_of_range += 1;
            return;
        }
        let idx = usize::from(slot - 1);
        self.reap_finished_se();
        self.stop_se_slot(idx);
    }

    /// 停掉第 `idx`（0-based）个音效槽。空槽什么也不做。
    fn stop_se_slot(&mut self, idx: usize) {
        let Some(ch) = self.se.get_mut(idx).and_then(Option::take) else {
            return;
        };
        // ★ 非阻塞（docs/142）：只置停止标志。同步 `join` 实测 ≈ 571 ms（同槽覆盖）、
        // 489 ms（清槽）—— 脚本里同槽覆盖一个尚未播完的 SE 是常态（效果音循环使用
        // 固定槽 1..7），不能让它等一个 100 ms 淡出 + 缓冲排空。
        ch.request_stop();
        self.dying_se.push(ch);
        self.reap_dying_se();
    }

    /// `\SeStateChg(slot)`：**只把该槽标记为空闲，不停止正在播的声音**。
    ///
    /// # 为什么不能真停（这是原版明确的行为）
    ///
    /// 伪 C `sub_4209D0` @ `0x4209D0` 只做一行赋值：
    ///
    /// ```c
    /// sub_41F410(this, 1);
    /// result = this[2959];              // slot
    /// if (result && result <= 7) {
    ///   this[result * 3 + 203] = 0;     // 清「正在播」标志
    /// }
    /// ```
    ///
    /// **没有 `StopWave`，没有 `CloseWave`。** 它清的只是 exe 内部那个
    /// 「这一槽还占着」的布尔量。
    ///
    /// 如果我们「顺手真停」，行为会比原版**更激进**：本来能自然播完的
    /// 音效会被提前切断。在那之前 `Drop`/`stop` 还有 100ms 淡出，
    /// 听感上是「音效尾巴被吞掉」—— 而这种差异极难从现象反推原因。
    ///
    /// # 那我们到底要做什么
    ///
    /// 我们的槽里存的是**线程句柄**，不是「标志」。原版把标志清零之后，
    /// 那个句柄槽（`this + 4*v3 + 904`）仍然指向还在播的 wave ——
    /// 也就是说「标志」和「句柄」是**两个不同的字段**，原版只清前者。
    ///
    /// 我们的模型里没有独立的标志位（`Some(ch)` 就代表占着），
    /// 所以「清标志但不停声音」这件事在这里的正确表达是：
    /// **什么都不做** —— 线程照常跑到播完，届时 `reap_finished_se`
    /// 自然把它收掉。若强行 `take()` 掉句柄再 `Drop`，就会真的停掉声音，
    /// 那正是原版没做的事。
    ///
    /// 代价：这条指令在我们这里**没有可观测效果**。这是诚实的映射 ——
    /// 我们缺的原版那个字段是个纯内部标志，没有它对外行为不变。
    pub fn se_state_chg(&mut self, slot: u8) {
        // 越界同样整体跳过（原版 `if (result && result <= 7)`）。
        if !(1..=MAX_SE_CHANNELS_U8).contains(&slot) {
            self.se_slot_out_of_range += 1;
            return;
        }
        // 计数只为报告能看到「脚本确实发了这条指令」。
        self.se_state_chg_count += 1;
        // 不动 `self.se[idx]`：见上面的注释。
    }

    /// 播一句语音（新语音打断旧语音，`sub_41FBE0` 单槽）。
    pub fn play_voice(&mut self, name: &str) {
        // 原版语音槽只有一个：先收旧的。
        self.stop_voice();
        // 语音文件名不带扩展名（脚本里是 `GAE01002`），表里存的也是裸名。
        // 加 `.wav` 是因为容器里的键带扩展名（`gae01002.wav` 实测存在）。
        let file = if name.to_ascii_lowercase().ends_with(".wav") {
            name.to_owned()
        } else {
            format!("{name}.wav")
        };
        let req = PlayRequest {
            key: AssetKey::path(&file),
            gain: self.gains.voice,
            fade_in_ms: 0,
            // 语音是单次；播完要能通知脚本推进（原版靠 `WM_USER` 完成通知，
            // 我们暂不接那套，见 docs/38 §4.8 —— 只在报告里体现播完）。
            looping: false,
            max_secs: None,
            fade_out_ms: super::STOP_FADE_OUT_MS,
        };
        let label = format!("VOICE {file}");
        if let Some(ch) = self.spawn(req, label, AudioChannel::Voice) {
            self.voice = Some(ch);
        }
    }

    /// 记一条播放报告，**保持有上界**。
    ///
    /// # 为什么需要上界
    ///
    /// Ctrl 快进时每页都可能触发 `\Voice`，打断/自然播完各记一条；
    /// 长时间快进会累积成千上万条。这些报告只在关停时消费一次，
    /// 中间过程没有任何人读 —— 无界增长纯粹是内存浪费。
    ///
    /// 只保留最近 [`MAX_REPORTS`] 条（旧报告对排查没有价值，
    /// 出问题时要看的是「最近的」）。
    fn push_report(&mut self, label: impl Into<String>, r: PlayReport) {
        const MAX_REPORTS: usize = 256;
        if self.reports.len() >= MAX_REPORTS {
            // 一次丢一半，避免每条都做 O(n) 的 remove(0)
            self.reports.drain(..MAX_REPORTS / 2);
        }
        self.reports.push((label.into(), r));
    }

    /// 对白块边界的语音释放（原版 `0x421D83..0x421DBB`）。
    ///
    /// # 为什么必须有这一步
    ///
    /// `play_voice`（`sub_41FBE0`）自己会先停旧语音，但它**只在有 `\Voice` 时**被调。
    /// 主角这类**没有配音**的台词根本没有 `\Voice` —— 于是上一句的语音会一直播下去。
    ///
    /// 原版的做法与「本句有没有 `\Voice`」无关：`@` 块交出后子状态置 3
    /// （`0x421F23`），**玩家推进到下一页的那一刻**（下一帧 `adv+2820 == 3` 的分支）
    /// 无条件走一次 `0x421D83`：
    ///
    /// ```text
    /// 0x421D83  mov eax,[esi+0x3a8] / test / je 跳过   ; 句柄空则什么都不做
    /// 0x421D91  call [0x4d3344]  ; CDS::IsPlaying
    /// 0x421D99  je 0x421dab      ; 没在播 → 不调 StopWave
    /// 0x421DA5  call [0x4d333c]  ; CDS::StopWave   ← 真打断声卡输出
    /// 0x421DB5  call [0x4d334c]  ; CDS::CloseWave  ← 句柄非空即无条件
    /// 0x421DBB  mov [esi+0x3a8], 0
    /// ```
    ///
    /// 注意顺序：**先判 `IsPlaying` 再决定要不要 `StopWave`**，但 `CloseWave`
    /// 与清句柄是无条件的 —— 所以「已经播完的语音」也会在这里被彻底回收。
    ///
    /// ⚠ **不要**改成阻塞的 `stop()`：`diag-perf` 实测旧写法（`join()` 等 100 ms
    /// 淡出）在 Ctrl 快进时占重帧的 96%。这里沿用 `stop_voice` 的非阻塞语义
    /// （只置停止标志，线程自己在后台淡出退出）。
    pub fn release_voice_at_page_break(&mut self) {
        self.stop_voice();
    }

    /// 停当前语音（打断）。
    fn stop_voice(&mut self) {
        // 先把上一轮淡出的收掉（非阻塞：只捡已经结束的）。
        self.reap_dying_voice();
        if let Some(ch) = self.voice.take() {
            // ★ **只置停止标志，不等线程收尾**。
            //
            // 原版的语音槽只有一个（`sub_41FBE0`），换句时直接换，不等旧的那条
            // 播完/淡完。我们早期版本调 `stop()` 会 `join()` 等待 100 ms 淡出，
            // 而 `\Voice` 在 Ctrl 快进时**每推进一页就触发一次** —— 实测占重帧
            // 115ms 的 **96%**，把快进压到 1.3~2.8 页/秒（`diag-perf` 报告）。
            //
            // 改成置标志后线程自己在后台淡出退出，渲染线程立刻返回。
            ch.request_stop();
            self.dying_voice.push(ch);
        }
    }

    /// 回收已经结束的「淡出中」语音（**非阻塞**）。
    ///
    /// `try_join` 在线程还没结束时把通道原样还回来，这里再放回列表。
    fn reap_dying_voice(&mut self) {
        let mut still: Vec<VoiceChannel> = Vec::with_capacity(self.dying_voice.len());
        for ch in std::mem::take(&mut self.dying_voice) {
            match ch.try_join() {
                Ok(Some(r)) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report("VOICE(打断)", r);
                }
                Ok(None) => {}
                Err(back) => still.push(back),
            }
        }
        self.dying_voice = still;
    }

    /// 回收已经结束的「淡出中」SE（**非阻塞**；由 [`Self::stop_se_slot`] / SE 入口调）。
    ///
    /// 每个被停掉的 SE 在后台走完淡出（`fade_out_ms = 100 ms`，实测 `join` 要等
    /// 0.5 s 左右：一个缓冲 + 淡出 + `waveOutReset`/`Close` 排空）。这里只对
    /// `is_finished()` 的通道 `join`，把报告补记进 `reports`（标签仍是
    /// `SE[槽] 文件名`，与自然播完的报告同一格式）。
    fn reap_dying_se(&mut self) {
        let mut still: Vec<VoiceChannel> = Vec::with_capacity(self.dying_se.len());
        for mut ch in std::mem::take(&mut self.dying_se) {
            let label = ch.label().to_owned();
            match ch.try_join() {
                Ok(Some(r)) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report(label, r);
                }
                Ok(None) => {}
                Err(back) => still.push(back),
            }
        }
        self.dying_se = still;
    }

    /// 回收已经结束的「淡出中」BGM（**非阻塞**）。标签在请求停止时已定好
    /// （`BGM(停止)` / `BGM(换曲)`），与旧的同步路径记的报告同名。
    fn reap_dying_bgm(&mut self) {
        let mut still: Vec<(VoiceChannel, &'static str)> = Vec::with_capacity(self.dying_bgm.len());
        for (mut ch, label) in std::mem::take(&mut self.dying_bgm) {
            match ch.try_join() {
                Ok(Some(r)) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report(label, r);
                }
                Ok(None) => {}
                Err(back) => still.push((back, label)),
            }
        }
        self.dying_bgm = still;
    }

    /// 把已经自己播完的 SE 槽收出来（不进 `reports` 就永远看不到数字）。
    ///
    /// 只清「已经结束」的槽 —— 还在播的一律不动。
    /// 这**不是** `\SeStateChg` 的替代：那条指令按原版语义什么都不做，
    /// 而这里是真的在播完了之后回收句柄。
    pub fn reap_finished_se(&mut self) {
        self.reap_dying_se();
        for idx in 0..MAX_SE_CHANNELS {
            let Some(ch) = self.se[idx].as_mut() else {
                continue;
            };
            let Some(res) = ch.take_if_finished() else {
                continue;
            };
            let ch = self.se[idx].take().expect("刚判过 Some");
            let label = ch.label().to_owned();
            match res {
                Ok(r) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report(label, r);
                }
                Err(e) => self.failures.push(format!("{label}: {e}")),
            }
        }
    }

    /// 若 BGM 线程仍在运行，先停掉；若已自己结束，也必须取走句柄并记录收尾报告。
    fn reap_stopped_bgm(&mut self) {
        self.current_bgm_id = None;
        self.reap_dying_bgm();
        let Some(old) = self.bgm.take() else {
            return;
        };
        let was_finished = old.is_finished();
        if !was_finished {
            // ★ 非阻塞（docs/142）：换曲不 `join` 旧曲（实测阻塞 ≈ 326 ms）。只置停止
            // 标志，旧曲在后台自己淡出；新曲由调用方立即起播（叠化 ≤ 一个淡出时长）。
            old.request_stop();
            self.dying_bgm.push((old, "BGM(换曲)"));
            return;
        }
        match old.stop() {
            Ok(r) => {
                self.finished += 1;
                self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                let label = if was_finished {
                    "BGM(自然结束)"
                } else {
                    "BGM(换曲)"
                };
                self.push_report(label, r);
            }
            Err(e) => {
                let prefix = if was_finished {
                    "收尾已结束 BGM"
                } else {
                    "换曲停旧 BGM"
                };
                self.failures.push(format!("{prefix}: {e}"));
            }
        }
    }

    /// 收尾：停掉全部通道（场景结束 / 进程退出）。
    ///
    /// # 顺序
    ///
    /// SE → 语音 → BGM。BGM 最后停，因为它是 100ms 淡出里最长听感的一项，
    /// 先停会让「结尾拖一条声音的尾巴」变成「BGM 在 SE 之后突兀消失」。
    ///
    /// # 唯一允许同步 `join` 的地方（docs/142）
    ///
    /// 平时的停 SE / 停 BGM 都是非阻塞的（见 [`Self::stop_se_slot`] /
    /// [`Self::stop_bgm`]）；但**退出**时必须等所有通道线程收尾，否则报告会丢、
    /// 线程可能活过 `ChannelSet`。所以这里在全部置位后统一 `join`（一次性，
    /// 不在逐帧路径上）。
    pub fn shutdown(&mut self) {
        // 一起置位（并行收尾），再逐个 join —— 总耗时是 max(各路) 而不是 sum。
        for ch in self.se.iter().flatten() {
            ch.request_stop();
        }
        if let Some(ch) = &self.voice {
            ch.request_stop();
        }
        if let Some(ch) = &self.bgm {
            ch.request_stop();
        }
        for idx in 0..MAX_SE_CHANNELS {
            self.stop_se_slot(idx);
        }
        self.stop_voice();
        self.stop_bgm();
        // 关停时把「淡出中」的三类通道都等完 —— 平时打断/停曲是非阻塞的，
        // 但退出这里是唯一能安全等待的时机，否则报告会丢、线程可能活过进程。
        for ch in std::mem::take(&mut self.dying_voice) {
            ch.request_stop();
            match ch.stop() {
                Ok(r) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report("VOICE(打断)", r);
                }
                Err(e) => self.failures.push(format!("停语音: {e}")),
            }
        }
        for ch in std::mem::take(&mut self.dying_se) {
            ch.request_stop();
            let label = ch.label().to_owned();
            match ch.stop() {
                Ok(r) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report(label, r);
                }
                Err(e) => self.failures.push(format!("{label}: {e}")),
            }
        }
        for (ch, label) in std::mem::take(&mut self.dying_bgm) {
            ch.request_stop();
            match ch.stop() {
                Ok(r) => {
                    self.finished += 1;
                    self.frames_total.fetch_add(r.frames, Ordering::Relaxed);
                    self.push_report(label, r);
                }
                Err(e) => self.failures.push(format!("{label}: {e}")),
            }
        }
        self.current_bgm_id = None;
    }

    /// 有没有还在响的声音。
    pub fn is_playing(&self) -> bool {
        self.bgm.is_some() || self.voice.is_some() || self.se.iter().any(Option::is_some)
    }
}

/// 仅测试：不碰声卡的「假播放线程」（等 `request_stop` 才结束）。
#[cfg(test)]
impl VoiceChannel {
    pub(crate) fn test_only_dummy(label: &str) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let handle = std::thread::spawn(move || -> Result<PlayReport, String> {
            while !stop_for_thread.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Ok(PlayReport {
                sample_rate: 44100,
                fact_frames: None,
                block_count: 1,
                buffers: 0,
                bytes: 0,
                frames: 0,
                passes: 1,
                wall_secs: 0.0,
                pool_bytes: 0,
                mem: crate::audio::meter::MemSample::default(),
                call_report: None,
            })
        });
        Self {
            stop,
            handle: Some(handle),
            label: label.to_owned(),
        }
    }
}

/// 仅测试：**不打开任何音频设备**的 [`ChannelSet`] 计数替身。
///
/// 让宿主/地图的真实 `play_map_bgm → play_bgm_inner → resolve_bgm →
/// build_bgm_request → spawn` 路径在无声卡机器上也能被断言：
/// `started` / `bgm_stops` / `current_bgm_id` / `bgm_label` / `bgm_failures`。
/// `test_only_fake_audio = true` 时 `spawn` 只装一个 `test_only_dummy` 线程。
#[cfg(test)]
impl ChannelSet {
    pub(crate) fn test_only_with_bgm_map(bgm: &[(u32, &str)]) -> Self {
        let mut set = Self {
            table: SoundTable {
                bgm: std::collections::HashMap::new(),
                se: std::collections::HashMap::new(),
            },
            lib_dir: std::path::PathBuf::new(),
            bgm: None,
            current_bgm_id: None,
            voice: None,
            dying_voice: Vec::new(),
            dying_se: Vec::new(),
            dying_bgm: Vec::new(),
            se: std::array::from_fn(|_| None),
            pending_bgm_fade_in_ms: 0,
            pending_bgm_fade_out_ms: None,
            gains: Gains::DEFAULT,
            started: 0,
            finished: 0,
            reports: Vec::new(),
            failures: Vec::new(),
            bgm_stops: 0,
            se_slot_out_of_range: 0,
            se_state_chg_count: 0,
            missing: std::collections::BTreeMap::new(),
            frames_total: Arc::new(AtomicU64::new(0)),
            test_only_fake_audio: true,
            last_bgm_fade_out_ms: None,
        };
        for (id, file) in bgm {
            set.table.bgm.insert(*id, (*file).to_owned());
        }
        set
    }

    pub(crate) fn test_only_add_se(&mut self, id: u32, file: &str) {
        self.table.se.insert(id, file.to_owned());
    }

    /// 测试用：直接装入一个「正在播」的假 BGM 槽（不经过 play 路径）。
    pub(crate) fn test_only_install_playing_bgm(&mut self, id: u32) {
        self.bgm = Some(VoiceChannel::test_only_dummy("BGM test.wav"));
        self.current_bgm_id = Some(id);
    }

    /// 测试用：上一次 `build_bgm_request` 实际用的淡出毫秒数。
    pub(crate) fn test_only_last_bgm_fade_out_ms(&self) -> Option<u32> {
        self.last_bgm_fade_out_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 数据目录不存在就跳过（CI 上没有游戏数据，项目里的统一约定）。
    fn set_or_skip() -> Option<ChannelSet> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            eprintln!("跳过：{} 不存在", dir.display());
            return None;
        }
        match ChannelSet::open() {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("跳过：打开 adv_sound.tbl 失败 {e}");
                None
            }
        }
    }

    // ------------------------------------------------------- 查表（纯逻辑）

    /// 编号 **必须** 经过 `adv_sound.tbl`，不能自己拼 `BGM_A{id}.wav`。
    ///
    /// `35 → BGM_A16.wav` 是本文件存在的全部理由：`\Bgm(0,35,...)` 出现
    /// 15 次，而 `BGM_A35.wav` **不存在**（容器里只有 A01..A24）。
    /// 自己拼名字的话，玩家听到的是「这首歌没有声音」而不是报错。
    #[test]
    fn bgm_id_maps_through_table_not_by_name() {
        let Some(set) = set_or_skip() else { return };
        assert_eq!(
            set.table.resolve_bgm(35),
            AdvSound::Bgm {
                file: "BGM_A16.wav".to_owned()
            },
            "编号 35 必须是 BGM_A16.wav（A 族只到 A24，35 拼不出来）"
        );
        assert_eq!(
            set.table.resolve_bgm(39),
            AdvSound::Bgm {
                file: "title.wav".to_owned()
            },
            "编号 39 是标题曲"
        );
    }

    /// **编号 35 找不到 `BGM_A35.wav`** 这条要作为「反向证据」钉住：
    /// 如果哪天有人把查表改回拼名字，这个断言会先失败。
    #[test]
    fn naive_filename_scheme_would_miss() {
        let Some(set) = set_or_skip() else { return };
        for id in [35u32, 36, 37, 40, 41, 42, 44] {
            let naive = format!("BGM_A{id:02}.wav");
            let via_table = match set.table.resolve_bgm(id) {
                AdvSound::Bgm { file } => Some(file),
                _ => None,
            };
            assert!(
                via_table.is_some(),
                "编号 {id} 应在表里（拼名方案给的是 {naive}）"
            );
            assert_ne!(
                via_table.as_deref(),
                Some(naive.as_str()),
                "编号 {id} 不该恰好等于拼名结果 —— 若相等这条反向证据就失效了"
            );
        }
    }

    /// `\Bgm(0,...)` = 停 BGM。**这是推断**（见 [`SoundTable::resolve_bgm`]）。
    ///
    /// 断言的是「我们的选择」，不是「原版如此」—— 所以测试名里写 inferred。
    #[test]
    fn bgm_id_zero_is_inferred_as_stop() {
        let Some(set) = set_or_skip() else { return };
        assert_eq!(
            set.table.resolve_bgm(0),
            AdvSound::StopBgm,
            "id 0 在 ADV_BGM 里没有条目，按「停」处理"
        );
    }

    /// `ADV_SE` 的 4、5 两条**值是空串**：原版数据就是「这条没声音」。
    ///
    /// 必须与「编号不在表里」区分开 —— 前者是合法的静音，后者是数据洞。
    #[test]
    fn empty_se_entries_are_silent_not_missing() {
        let Some(set) = set_or_skip() else { return };
        for id in [4u32, 5] {
            assert_eq!(
                set.table.resolve_se(id),
                AdvSound::SeSilent { id },
                "ADV_SE 的 {id} 是空条目，应判为「静音」而不是「缺失」"
            );
        }
    }

    /// `ADV_SE` 的**全部**编号必须与实测一致。
    ///
    /// # 为什么钉全表而不是抽样
    ///
    /// 初版这条测试用了 `[6, 10, 11, 20, 27, 100, 130, 151, ...]` —— 其中
    /// **100 根本不在表里**（真表是 `90..99` 然后跳到 `110`），于是测试
    /// 立刻失败。这正说明「凭想象填编号」必然出错：`ADV_SE` 的编号是
    /// 稀疏的、有洞的（缺 8、9、14-17、31、35、39、45-59、73-89、100-109、
    /// 208、306-899、906+）。把**全部 97 个**键钉死之后，任何「表变了」
    /// 或「解析漂了」都会立刻暴露。
    #[test]
    fn adv_se_has_exactly_the_measured_keys() {
        let Some(set) = set_or_skip() else { return };
        let mut keys: Vec<u32> = set.table.se.keys().copied().collect();
        keys.sort_unstable();
        let expected: Vec<u32> = vec![
            1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
            30, 32, 33, 34, 36, 37, 38, 40, 41, 42, 43, 44, 60, 61, 62, 63, 64, 65, 66, 67, 68,
            69, 70, 71, 72, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 110, 111, 112, 113, 114,
            115, 130, 131, 132, 133, 134, 135, 136, 150, 151, 200, 201, 202, 203, 204, 205, 206,
            207, 209, 210, 211, 212, 300, 301, 302, 303, 304, 305, 900, 901, 902, 903, 904, 905,
        ];
        assert_eq!(keys, expected, "ADV_SE 的编号集合必须与实测一致");
        assert_eq!(keys.len(), 97, "实测 97 条");
    }

    /// `ADV_BGM` 的编号集合与文件名映射必须与实测一致。
    ///
    /// 关键几条：`35 → BGM_A16.wav`（不是 A35）、`39 → title.wav`、
    /// `43 → BGM_S04.wav`。`ADV_BGM` 里**没有 0**，这就是「id 0 = 停」的
    /// 主要依据之一。
    #[test]
    fn adv_bgm_has_exactly_the_measured_keys() {
        let Some(set) = set_or_skip() else { return };
        let mut keys: Vec<u32> = set.table.bgm.keys().copied().collect();
        keys.sort_unstable();
        let expected: Vec<u32> = vec![
            1, 2, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28,
            29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44,
        ];
        assert_eq!(keys, expected, "ADV_BGM 的编号集合必须与实测一致");
        assert_eq!(keys.len(), 37, "实测 37 条");
        assert!(!keys.contains(&0), "ADV_BGM 里没有 0（这是 id 0 = 停的依据）");
    }

    /// 真实脚本里出现过的 SE 编号必须都能解析出文件名。
    ///
    /// 这组编号是上一条「全表钉死」的子集，取的是**真实脚本里出现过**的
    /// 那些（`\Se` 第 4 参的实测分布），并且刻意覆盖 `sea_` / `ses_` 两族
    /// 与 900 段。
    #[test]
    fn script_se_ids_all_resolve() {
        let Some(set) = set_or_skip() else { return };
        let ids = [6u32, 7, 10, 13, 20, 27, 30, 44, 60, 99, 110, 151, 200, 212, 300, 305, 900];
        for id in ids {
            match set.table.resolve_se(id) {
                AdvSound::Se { file, .. } => {
                    assert!(
                        file.to_ascii_lowercase().ends_with(".wav"),
                        "编号 {id} 的文件名应带 .wav，实际 {file:?}"
                    );
                }
                other => panic!("编号 {id} 应有音效文件，实际 {other:?}"),
            }
        }
    }

    /// 不存在的编号必须报 `Missing`（而不是 panic、也不是静默当成静音）。
    #[test]
    fn unknown_id_reports_missing() {
        let Some(set) = set_or_skip() else { return };
        assert_eq!(
            set.table.resolve_bgm(9999),
            AdvSound::Missing {
                section: SECTION_BGM,
                id: 9999
            }
        );
        assert_eq!(
            set.table.resolve_se(9999),
            AdvSound::Missing {
                section: SECTION_SE,
                id: 9999
            }
        );
    }

    // ------------------------------------------------------------ 真出声

    // ------------------------------------------------- 固定槽号语义（docs/50）

    /// 原版 SE 音量档位表 `dword_4D44D8`（`docs/122`；`sub_41FB00` 的档位修正）。
    #[test]
    fn se_volume_level_gain_matches_original_table() {
        assert_eq!(super::SE_VOLUME_LEVEL_GAIN, [4699, 1880, 940, 0, -940, -1880]);
        assert_eq!(se_volume_level_gain(0), 4699);
        assert_eq!(se_volume_level_gain(3), 0, "默认档 3 不加不减（= 运行时 SE 基增益）");
        assert_eq!(se_volume_level_gain(4), -940);
        assert_eq!(se_volume_level_gain(5), -1880);
        assert_eq!(se_volume_level_gain(6), -1880, "level > 5 夹到 5（sub_41FB00 的 cmp eax,5）");
        assert_eq!(se_volume_level_gain(255), -1880);
    }

    /// **槽号越界 → 整体跳过**，不钳位、不借用别的槽。
    ///
    /// 原版 `sub_41FD10`：`if (v3 && v3 <= 7) { ... }` —— 那个 `if` 是门卫。
    /// 钳位（把 0 当 1、把 9 当 7）会让「脚本写错槽号」变成
    /// 「在某个槽里放出声音」，比静默跳过难查得多。
    #[test]
    fn se_slot_out_of_range_is_skipped_entirely() {
        let Some(mut set) = set_or_skip() else { return };
        for bad in [0u8, 8, 9, 200, 255] {
            set.play_se(bad, 3); // 3 = ses_0003.wav，本身是合法音效
            assert_eq!(
                set.se_slots_busy(),
                0,
                "槽号 {bad} 越界，不该占用任何槽"
            );
            assert_eq!(
                set.se_labels(),
                Vec::<&str>::new(),
                "槽号 {bad} 越界，不该有任何标签"
            );
        }
        assert_eq!(set.se_slot_out_of_range, 5, "5 次越界都应计数");
        // 越界不该起线程（起了就会真出声）。
        let (started, _) = set.counts();
        assert_eq!(started, 0, "越界的 \\Se 不该起播放线程");
    }

    /// 槽号 1..=7 全部可用，且**占的是它自己那一格**。
    ///
    /// `slot` 是 1-based，数组是 0-based —— 这条测试专门防「差一」。
    #[test]
    fn se_slot_indexing_is_one_based() {
        let Some(mut set) = set_or_skip() else { return };
        // 槽 1 → 数组下标 0
        set.play_se(1, 3);
        assert!(
            set.se_slot_label(1).is_some_and(|l| l.contains("ses_0003")),
            "槽 1 应放 ses_0003.wav，实际 {:?}",
            set.se_slot_label(1)
        );
        // 槽 7 → 数组下标 6（最后一个合法槽）
        set.play_se(7, 3);
        assert!(
            set.se_slot_label(7).is_some_and(|l| l.contains("ses_0003")),
            "槽 7 应放 ses_0003.wav，实际 {:?}",
            set.se_slot_label(7)
        );
        assert_eq!(set.se_slots_busy(), 2, "槽 1 和槽 7 各占一路");
        // 中间的槽都没被碰。
        for s in 2..=6u8 {
            assert!(set.se_slot_label(s).is_none(), "槽 {s} 不该被占用");
        }
    }

    /// **同一槽第二次播 → 先停旧的再放新的**（单槽覆盖）。
    ///
    /// 原版：`if (槽非空) { StopWave; CloseWave; 置0 }` 然后才放新的。
    /// 换成「池」策略的话，第二次会进另一个空槽 —— 那就变成
    /// 「两个音效同时响」，与原版不符。
    #[test]
    fn se_same_slot_replaces_previous() {
        let Some(mut set) = set_or_skip() else { return };
        set.play_se(1, 3);
        let first = set.se_slot_label(1).map(str::to_owned).expect("槽 1 应有声音");
        assert!(first.contains("ses_0003"));

        // 同一槽换一个音效号（131 = sea_0502.wav）。
        set.play_se(1, 131);
        let second = set.se_slot_label(1).map(str::to_owned).expect("槽 1 应仍有声音");
        assert!(
            second.contains("sea_0502"),
            "槽 1 应已换成 sea_0502，实际 {second}"
        );
        assert_eq!(set.se_slots_busy(), 1, "覆盖后仍只占 1 个槽，不是 2 个");
        // 旧的被停掉时会留下报告（StopWave 的等价物）。
        // ★ docs/142：停旧改成非阻塞（只置停止标志，后台淡出），报告由
        // `reap_dying_se` 在线程退出后补记 —— 这里轮询等它出现（最多 5 秒；
        // 整套音频测试并行跑时声卡/线程调度会拖慢后台淡出的退出）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !set.reports.iter().any(|(l, _)| l == &first)
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            set.reap_dying_se();
        }
        assert!(
            set.reports.iter().any(|(l, _)| l == &first),
            "被覆盖的旧音效应留下报告，实际 reports = {:?}",
            set.reports.iter().map(|(l, _)| l).collect::<Vec<_>>()
        );
    }

    /// **7 个槽可以同时占满**，第 8 个不同的槽不存在（只有 1..=7）。
    ///
    /// # 为什么用 id 72
    ///
    /// `id 72 = sea_0213.wav`，实测 **30.001 秒** —— 全表最长。
    /// 第一版这里用的是 `ses_0003.wav`（1.149s），结果只数到 3 个槽：
    /// 起一路要解容器 + 开 waveOut + 起线程，7 路下来超过 1.1 秒，
    /// 前面的**已经自然播完并被 `reap_finished_se` 回收**了。
    /// 那不是槽位逻辑错，是测试挑的音效太短 —— 换成 30 秒的就不会边起边完。
    #[test]
    fn se_all_seven_slots_can_be_busy() {
        let Some(mut set) = set_or_skip() else { return };
        // 先确认这个 id 真的在表里、真的能解析（不靠猜）。
        let Some(file) = set.table.se_file(72).map(str::to_owned) else {
            eprintln!("跳过：ADV_SE 里没有 id 72");
            return;
        };
        println!("用 id 72 = {file}");
        for slot in 1..=7u8 {
            set.play_se(slot, 72);
        }
        assert_eq!(
            set.se_slots_busy(),
            7,
            "7 个槽应全部占满，实际 {:?}",
            (1..=7u8)
                .map(|s| (s, set.se_slot_label(s).map(str::to_owned)))
                .collect::<Vec<_>>()
        );
        assert_eq!(set.se_labels().len(), 7);
        // 再往槽 8 放会被门卫挡掉，槽数不变。
        set.play_se(8, 72);
        assert_eq!(set.se_slots_busy(), 7, "槽 8 越界，不该改变任何槽");
        assert_eq!(set.se_slot_out_of_range, 1);
    }

    /// `\SeStateChg` **不停止正在播的声音**（原版只清标志位）。
    ///
    /// 这是本任务最容易被「顺手做多」的地方：看到「StateChg」很自然会
    /// 想「那就是要停吧」，但伪 C 里没有 `StopWave`/`CloseWave`。
    /// 真停了就会把本该播完的音效切断 —— 比原版激进。
    #[test]
    fn se_state_chg_does_not_stop_audio() {
        let Some(mut set) = set_or_skip() else { return };
        set.play_se(1, 3);
        let before = set.se_slot_label(1).map(str::to_owned);
        assert!(before.is_some(), "槽 1 应先有声音");

        set.se_state_chg(1);

        assert_eq!(
            set.se_slot_label(1).map(str::to_owned),
            before,
            "\\SeStateChg 不该动正在播的那一路（原版只清标志，不 StopWave）"
        );
        assert_eq!(set.se_slots_busy(), 1, "槽 1 应仍然占着");
        assert_eq!(set.se_state_chg_count, 1, "应记下收到过这条指令");
        // 不该产生「被停掉」的报告（那会说明我们真停了）。
        assert!(
            set.reports.is_empty(),
            "\\SeStateChg 不该产生任何停止报告，实际 {:?}",
            set.reports
        );
    }

    /// `\SeStateChg` 的槽号越界同样整体跳过。
    #[test]
    fn se_state_chg_out_of_range_is_skipped() {
        let Some(mut set) = set_or_skip() else { return };
        for bad in [0u8, 8, 255] {
            set.se_state_chg(bad);
        }
        assert_eq!(set.se_state_chg_count, 0, "越界的不算收到");
        assert_eq!(set.se_slot_out_of_range, 3, "3 次越界都应计数");
    }

    /// `\SeStateChg` 后声音仍会**自然播完并被回收**（不是永远占着）。
    ///
    /// 结合上一条：我们没有「标志位」可清，所以 `\SeStateChg` 什么都不做，
    /// 线程照常跑到结束，由 `reap_finished_se` 收掉。这条证明那个收尾
    /// 路径是通的，不会因为 `\SeStateChg` 而卡住。
    #[test]
    #[ignore = "要真开声卡并等音效播完；验收时用 --ignored"]
    fn se_state_chg_still_lets_sound_finish() {
        let Some(mut set) = set_or_skip() else { return };
        let t0 = std::time::Instant::now();
        set.play_se(1, 1); // ses_0001.wav = 0.284s（最短）
        println!("起播耗时 {:?}", t0.elapsed());
        set.se_state_chg(1);
        // 轮询而不是死等固定时长：0.284s 的音频 + 起线程/开设备开销，
        // 固定 sleep 很容易短几百毫秒就误判。每 50ms 看一眼，最多 5 秒。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            set.reap_finished_se();
            if set.se_slots_busy() == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        println!("从起播到收回用了 {:?}", t0.elapsed());
        assert_eq!(
            set.se_slots_busy(),
            0,
            "播完后槽应被回收为空（等了 {:?}）",
            t0.elapsed()
        );
        let reports: Vec<_> = set
            .reports
            .iter()
            .filter(|(l, _)| l.starts_with("SE["))
            .collect();
        assert_eq!(reports.len(), 1, "应留下一条完整播完的报告");
        assert!(reports[0].1.frames > 0, "应真的播出过样本");
        println!(
            "{}: 帧 {} / {:.3}s（\\SeStateChg 后仍完整播完）",
            reports[0].0,
            reports[0].1.frames,
            reports[0].1.audio_secs()
        );
    }

    /// **实际播放验证**：起 BGM / SE / 语音三路，让它真播，再核对数字。
    ///
    /// # 这个测试证明什么
    ///
    /// 1. `waveOutOpen` 返回 0（设备真的打开了）；
    /// 2. `waveOutWrite` 成功次数 > 0，字节数 ≈ 秒数 × 44100 × 2；
    /// 3. 循环 BGM 的 `passes >= 2`（真的从头重播了）；
    /// 4. 三路**同时**存在（7 SE + 1 语音 + 1 BGM 的上限允许）；
    /// 5. 换曲时旧的被打断（`BGM(换曲)` 报告里有非零帧数）。
    ///
    /// # 为什么要 `--ignored`
    ///
    /// 它要真开声卡、真出声 3 秒。默认 `cargo test` 跑上千个测试，
    /// 不该让其中一个把音频设备占住、还在 CI 上必然失败。
    /// 所以标 `#[ignore]`，验收时显式跑：
    ///
    /// ```text
    /// cargo test --offline -p desktop --all-targets -- --ignored --nocapture adv_audio
    /// ```
    #[test]
    #[ignore = "要真开声卡并出声约 3 秒；验收时用 --ignored 显式跑"]
    fn real_playback_bgm_se_voice() {
        let Some(mut set) = set_or_skip() else { return };
        println!("=== 实际播放验证 ===");

        // ① BGM：编号 39 = title.wav（100 秒，循环）。放 2 秒后换曲。
        set.play_bgm(39);
        assert_eq!(
            set.bgm_label(),
            Some("BGM title.wav"),
            "BGM 应已起播"
        );
        std::thread::sleep(std::time::Duration::from_millis(2000));

        // ② 换曲：编号 43 = BGM_S04.wav。旧的必须被收掉（进 reports）。
        set.play_bgm(43);
        assert_eq!(set.bgm_label(), Some("BGM BGM_S04.wav"), "应已换曲");
        let switched: Vec<_> = set
            .reports
            .iter()
            .filter(|(l, _)| l.contains("换曲") || l.contains("停止"))
            .collect();
        assert!(
            !switched.is_empty(),
            "换曲后应留下上一首的报告（被打断的那一路）"
        );
        for (label, r) in &switched {
            println!(
                "{label}: 帧 {} | 缓冲 {} | 字节 {} | 音频 {:.3}s | 遍数 {}",
                r.frames,
                r.buffers,
                r.bytes,
                r.audio_secs(),
                r.passes
            );
            assert!(r.frames > 0, "{label} 被打断前应真的播出过样本");
            assert!(r.buffers > 0, "{label} 应真的 write 过缓冲");
            if let Some(c) = r.call_report {
                assert_eq!(c.open, 0, "waveOutOpen 必须成功");
                assert!(c.write_ok > 0, "waveOutWrite 必须成功过");
                assert_eq!(c.write_fail, 0, "不该有失败的 write");
                println!(
                    "  waveOut: open={} write_ok={} write_fail={} reset={} close={}",
                    c.open, c.write_ok, c.write_fail, c.reset, c.close
                );
            }
        }

        // ③ SE：起 3 路。
        //
        // 历史：补 MS ADPCM 解码器之前，`ADV_SE` 的 97 条里只有 6 条能播
        // （其余 89 条是 wFormatTag=2）。解码器接入后 **93/93 全部可解码**
        // （见 `se_format_census_ima_vs_ms_adpcm`），所以这里可以随便挑。
        //
        // 挑的这 3 路刻意**混着两种格式**，这样一次就能覆盖两条解码路径：
        //   id 3   = ses_0003.wav  tag=17（IMA ADPCM）1.149s
        //   id 131 = sea_0502.wav  tag=17（IMA ADPCM）1.000s
        //   id 903 = ses_0304.wav  tag=2 （**MS ADPCM**）1.513s ← 最长
        //
        // **实测时长**（wav 头 fact/rate，非估算，全是 22050 Hz）：
        // 三路放在**不同槽号**（1 / 2 / 3）—— 槽是固定的，撞槽会互相覆盖。
        let se_before = set.se_slots_busy();
        set.play_se(1, 3);
        set.play_se(2, 131);
        set.play_se(3, 903);
        let se_now = set.se_slots_busy();
        println!("SE 槽位：起 3 路前 {se_before} 个，起完 {se_now} 个");
        assert_eq!(se_now, 3, "3 个不同槽号应各占一路");
        assert!(
            se_now <= MAX_SE_CHANNELS,
            "并发 SE 不得超过 {MAX_SE_CHANNELS} 路（原版 7 个固定槽）"
        );

        // ④ 语音：GAE01002（真实脚本里出现过的名字）。
        //
        // 语音是 **MS ADPCM(2)**，解码器补齐后**能出声了**。
        // 这里断言它真的播出样本（帧数 > 0），而不只是「通道接受了动作」——
        // 「能打开」和「能出声」是两件事，必须验证到帧。
        set.play_voice("GAE01002");
        assert_eq!(set.voice_label(), Some("VOICE GAE01002.wav"));

        // ⑤ 三路并发：BGM + SE + 语音的槽位必须能同时在。
        assert!(set.is_playing(), "应有多路同时在播");

        // ⑥ 等语音放一会儿（它 4.02 秒，比 SE 长），确认它在真的吐样本。
        std::thread::sleep(std::time::Duration::from_millis(1900));
        // `reap_finished_se` 只在 `play_se` / `shutdown` 里被调 —— 播完的 SE
        // 不会自己「冒」进 `reports`。这里必须显式收一次，否则下面数到 0。
        set.reap_finished_se();
        let se_reports: Vec<_> = set
            .reports
            .iter()
            .filter(|(l, _)| l.starts_with("SE["))
            .collect();
        println!("自然播完的 SE 报告数：{}", se_reports.len());
        // 3 路 SE 都必须是 IMA ADPCM、都该完整播完。
        assert_eq!(
            se_reports.len(),
            3,
            "3 路 IMA SE 都应完整播完；失败：{:?}",
            set.failures
        );
        // 播完的 SE 必须真的吐过样本（不是空跑）。
        let se_frames: u64 = set
            .reports
            .iter()
            .filter(|(l, _)| l.starts_with("SE["))
            .map(|(_, r)| r.frames)
            .sum();
        println!("SE 合计帧数：{se_frames}");
        assert!(se_frames > 0, "SE 应真的播出过样本");

        // ⑥ 收尾（每路走 100ms 淡出）。
        set.shutdown();
        assert!(!set.is_playing(), "shutdown 后不应还有声音");

        let (started, finished) = set.counts();
        println!("起播 {started} 路 | 收尾 {finished} 路");
        println!("累计帧数 {}", set.frames_total.load(Ordering::Relaxed));
        for (label, r) in &set.reports {
            println!(
                "  {label}: 帧 {} 缓冲 {} 字节 {} {:.3}s 遍 {}",
                r.frames,
                r.buffers,
                r.bytes,
                r.audio_secs(),
                r.passes
            );
        }
        assert!(started >= 6, "应起过至少 6 路（2 BGM + 3 SE + 1 语音）");
        // 解码器补齐后，**不该再有格式导致的失败**。
        //
        // 这条断言以前写的是「恰好 1 条语音 MS ADPCM 失败」——
        // 那是当时的真实现状。现在 MS ADPCM 能解了，所以改成「零失败」。
        // 若它再变红，说明又出现了放不出声音的资源，必须查清而不是放宽。
        assert!(
            set.failures.is_empty(),
            "不该有失败（语音 MS ADPCM 已支持）：{:?}",
            set.failures
        );
        // 语音必须真的播出过样本 —— 这是「语音能出声了」的硬证据。
        let voice_reports: Vec<_> = set
            .reports
            .iter()
            .filter(|(l, _)| l.starts_with("VOICE"))
            .collect();
        for (label, r) in &voice_reports {
            println!("{label}: 帧 {} | {:.3}s", r.frames, r.audio_secs());
            assert!(r.frames > 0, "{label} 应真的播出过样本");
        }
        assert_eq!(
            set.missing.len(),
            0,
            "用的编号都该在表里，缺的是 {:?}",
            set.missing
        );
    }

    /// **格式盘点**：把「哪些 SE 能播、哪些不能」用实测钉住。
    ///
    /// # 这个测试为什么必须存在
    ///
    /// 它是一台**能力缺口的报警器**。第一版写它的时候，
    /// `ADV_SE` 97 条里有 **89 条是 MS ADPCM（wFormatTag = 2）**，
    /// 而 `crates/fmt-audio` 只解 PCM(1) / IMA ADPCM(17) ——
    /// 于是脚本里绝大多数音效根本放不出声音，能播的只有 6 个。
    ///
    /// 当时这条测试把「只有 6 个能播」钉死，并在注释里写明
    /// 「将来补了 MS ADPCM 解码器，这条测试会失败并提醒更新」。
    /// **它确实在解码器接入后失败了**，这就是它该有的行为：
    /// 能力变了，报告和注释必须跟着变，不能靠人记得去改。
    ///
    /// 现在解码器已补齐，断言改为「全部可解码」。
    #[test]
    fn se_format_census_ima_vs_ms_adpcm() {
        let Some(set) = set_or_skip() else { return };
        let lib = match Library::open_default() {
            Ok(l) => l,
            Err(e) => {
                eprintln!("跳过：{e}");
                return;
            }
        };

        let mut ima = Vec::new();
        let mut ms = Vec::new();
        let mut missing = Vec::new();
        for (id, name) in &set.table.se {
            if name.is_empty() {
                continue;
            }
            let key = AssetKey::path(name);
            let Some((src, k)) = lib.locate(&key) else {
                missing.push(*id);
                continue;
            };
            // 只用 `WavSource::open` 判定：它内部会流式读头并做格式校验，
            // 正是我们要区分的那件事。
            //
            // **不要**先用 `read_small` 探一眼 —— `read_small` 对超过内部
            // 上限的资源直接拒绝（`sea_0103.wav` 就超了），于是所有 SE
            // 都会被误判成「容器缺失」。第一版就是这么错的：
            // 报「容器缺失 95 个、可播 0 个」，而真相是 6 个可播、89 个
            // 是 MS ADPCM。
            match super::super::source::WavSource::open(src, k) {
                Ok(_) => ima.push(*id),
                Err(e) => match err_tag(&e) {
                    // 格式认得、只是别的原因失败 —— 算可播。
                    Some(17) | Some(1) => ima.push(*id),
                    _ => ms.push(*id),
                },
            }
        }

        ima.sort_unstable();
        ms.sort_unstable();
        println!(
            "ADV_SE 格式盘点：能打开 {} 个 | 打不开 {} 个 {:?} | 容器缺失 {:?}",
            ima.len(),
            ms.len(),
            ms,
            missing
        );

        // 这是「解码器补齐之后」的实测基线：**95 个 SE 全部能打开**。
        //
        // 算术（实测，不是推算）：
        //   `ADV_SE` 段共 **97** 条记录
        //   − **2** 条空值（id 4、5，合法的「这条没声音」，
        //     见 `empty_se_entries_are_silent_not_missing`）
        //   = **95** 条有文件名，全部可解码。
        assert_eq!(
            ima.len(),
            95,
            "能打开的 SE 应有 95 个（97 条 - 2 条空值 4/5）；实际 {} 个，打不开的是 {:?}",
            ima.len(),
            ms
        );
        assert!(
            ms.is_empty(),
            "不该还有打不开的 SE（MS ADPCM 解码器已接入）：{ms:?}"
        );
        assert!(missing.is_empty(), "不该有容器里找不到的 SE：{missing:?}");
        println!("✅ 结论：95/95 个 SE 全部可解码（含 89 个 MS ADPCM）");
    }

    /// 语音格式盘点：真实语音全是 MS ADPCM，**解码器现在支持它**。
    ///
    /// # 这条测试曾经的样子
    ///
    /// 补 MS ADPCM 解码器之前，这里断言的是「全部 tag=2，且打不开」——
    /// 它当时正确地反映了「语音一句都放不出来」。
    /// 解码器接入后**它失败了**，这就是它存在的意义：提醒
    /// 「能力缺口变了，注释和报告要跟着改」。
    ///
    /// 现在断言的是：这 4 个真实语音**都能打开、都能解出样本**。
    /// 抽 4 个名字覆盖 `GA*` / `GA1*` / `3B*` 三族。
    #[test]
    fn voice_files_decode_with_ms_adpcm() {
        let Some(_set) = set_or_skip() else { return };
        let lib = match Library::open_default() {
            Ok(l) => l,
            Err(_) => return,
        };
        let names = [
            "gae01002.wav",
            "ga101003.wav",
            "ga198010_bl.wav",
            "3b309001.wav",
        ];
        let mut checked = 0;
        for n in names {
            let key = AssetKey::path(n);
            let Some((src, k)) = lib.locate(&key) else {
                eprintln!("跳过 {n}：容器里没有");
                continue;
            };
            // 走真正要用的那条路：能打开就说明 MS ADPCM 已被支持。
            match super::super::source::WavSource::open(src, k) {
                Ok(wav) => {
                    let rate = wav.sample_rate();
                    let fact = wav.fact_frames();
                    println!("{n}: 可解码 | {rate} Hz | fact {fact:?}");
                    assert!(rate > 0, "{n} 应报出采样率");
                    checked += 1;
                }
                Err(e) => panic!("{n} 应能解码（MS ADPCM 已支持），实际失败：{e}"),
            }
        }
        assert!(checked >= 3, "至少应验证 3 个语音文件，实际 {checked}");
        println!("✅ 结论：语音（MS ADPCM）现在可解码 ⇒ 能出声");
    }

    /// **流式解码 vs 整块解码必须一致**（MS ADPCM 专用回归）。
    ///
    /// # 这个测试是怎么来的
    ///
    /// 补了 MS ADPCM 解码器之后，`decode_all_mono` 与 ffmpeg **逐样本完全
    /// 相等**（实测 5 个文件、max diff = 0）。但**真播放**时语音报：
    ///
    /// ```text
    /// MS ADPCM 解码失败: 块 1 的声道 0 的 bPredictor=229 超出系数表范围（坏块）
    /// ```
    ///
    /// `bPredictor=229` 明显不是「系数表越界」，而是**读到了错误的位置**：
    /// 块头被解成了别的字节。播放走的是 `BlockReader`（流式，一块一块读），
    /// 而 `decode_all_mono` 走的是整块内存。两条路结果必须一致 ——
    /// 不一致就说明流式的**定位/分块**有问题。
    ///
    /// 这条测试把两者钉在一起，任何一条路坏掉都会红。
    #[test]
    fn streaming_matches_batch_for_ms_adpcm() {
        let lib = match Library::open_default() {
            Ok(l) => l,
            Err(_) => return,
        };
        // 挑一个**多块**的 MS ADPCM（块 1 就出错，说明不是首块问题）。
        for name in ["gae01002.wav", "sea_0103.wav"] {
            let key = AssetKey::path(name);
            let Some((src, k)) = lib.locate(&key) else {
                eprintln!("跳过 {name}");
                continue;
            };
            let mut rd = match src.open(&k) {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("跳过 {name}: {e}");
                    continue;
                }
            };
            let mut wav = Vec::new();
            if rd.read_to_end(&mut wav).is_err() {
                continue;
            }
            // ① 整块解（参照）
            let (_, batch) = match fmt_audio::decode_all_mono(&wav) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("跳过 {name}: 整块解码失败 {e}");
                    continue;
                }
            };
            // ② 流式解（真播放用的那条路）：`reopen()` 直接给 BlockReader
            let wav_src = match super::super::source::WavSource::open(src, k) {
                Ok(w) => w,
                Err(e) => panic!("{name} 应能打开: {e}"),
            };
            let mut reader = match wav_src.reopen() {
                Ok(r) => r,
                Err(e) => panic!("{name} 应能重开流: {e}"),
            };
            let mut streamed = Vec::new();
            loop {
                match reader.next_chunk() {
                    Ok(Some(c)) => streamed.extend_from_slice(&c),
                    Ok(None) => break,
                    Err(e) => panic!("{name} 流式解码失败：{e}（整块解出 {} 帧）", batch.len()),
                }
            }
            // ③ 逐样本比
            let n = streamed.len().min(batch.len());
            let mut worst = 0i32;
            let mut first_bad = None;
            for i in 0..n {
                let d = (i32::from(streamed[i]) - i32::from(batch[i])).abs();
                if d != 0 && first_bad.is_none() {
                    first_bad = Some(i);
                }
                worst = worst.max(d);
            }
            println!(
                "{name}: 整块 {} 帧 | 流式 {} 帧 | 比较 {n} | max diff {worst} | 首个不同 {:?}",
                batch.len(),
                streamed.len(),
                first_bad
            );
            assert_eq!(
                first_bad, None,
                "{name} 流式与整块解码在该样本处开始不一致"
            );
            assert!(
                streamed.len() >= batch.len(),
                "{name} 流式帧数 {} 少于整块 {}",
                streamed.len(),
                batch.len()
            );
        }
    }

    /// **一次性对拍工具**（不是回归测试）：把某个 wav 解出来的 PCM 写成
    /// 裸 `i16` 小端文件，供外部参考解码器（ffmpeg）逐样本比较。
    ///
    /// 用法：
    /// ```text
    /// GA_DUMP_WAV=gae01002.wav GA_DUMP_OUT=C:\tmp\a.pcm \
    ///   cargo test --offline -p desktop -- --ignored --nocapture dump_decoded
    /// ```
    ///
    /// 「能出声」不等于「解对了」—— MS ADPCM 的 nibble 顺序、声道交错、
    /// 预测系数、`idelta` 更新时机，任何一处错都仍然是「有声音」，
    /// 只是听起来像噪音或音调错。所以必须和独立实现逐样本比。
    ///
    /// 两个环境变量由 [`crate::debug_hooks`] 读（调试开关的唯一读取点）；
    /// 关掉 `debug-tools` 时都恒 `None` ⇒ 本测试永远走「跳过」分支。
    ///
    /// 开关的读取与名字都在 [`crate::debug_hooks`]（调试开关的唯一读取点）。
    ///
    /// 用法里的两个变量名写在上面那段文档里，**不**写进 `#[ignore]` 的属性串 ——
    /// 门禁 `check_third_direction.py` 按「开关名是否出现在非注释行」判定越界，
    /// 属性串会被当成一处真实读取（实测误报）。文档注释里提到是允许的，
    /// 也正好是排查线索该在的地方。
    #[test]
    #[ignore = "手工对拍工具，需要 debug_hooks::dump_wav / dump_out"]
    fn dump_decoded_for_reference() {
        use std::io::Write as _;
        // 没给环境变量就**正常跳过**，不 panic —— 否则
        // `cargo test -- --ignored` 会把它算成一次失败，
        // 掩盖真正的问题（第一版就是这么把验收搞成 3 passed / 1 failed 的）。
        let (Some(name), Some(out)) = (
            crate::debug_hooks::dump_wav(),
            crate::debug_hooks::dump_out(),
        ) else {
            eprintln!(
                "跳过：没设 {} / {}（这是手工对拍工具）",
                crate::debug_hooks::DUMP_WAV_ENV,
                crate::debug_hooks::DUMP_OUT_ENV
            );
            return;
        };
        let lib = Library::open_default().expect("容器应能打开");
        let key = AssetKey::path(&name);
        let (src, k) = lib.locate(&key).expect("容器里应有这个文件");
        let mut rd = src.open(&k).expect("应能开流");
        let mut wav = Vec::new();
        rd.read_to_end(&mut wav).expect("应能读完");
        let (info, pcm) = fmt_audio::decode_all_mono(&wav).expect("应能解码");
        let mut f = std::fs::File::create(&out).expect("应能写");
        for s in &pcm {
            f.write_all(&s.to_le_bytes()).expect("写样本");
        }
        println!(
            "{}: tag={} rate={} frames={} fact={:?} -> {}",
            name,
            info.format.format_tag,
            info.format.sample_rate,
            pcm.len(),
            info.fact_samples,
            out
        );
    }

    /// 从 `WavSource::open` 的错误里取出 `wFormatTag`。
    ///
    /// # 为什么按**类型**匹配而不是按错误串
    ///
    /// `e.to_string()` 的措辞会随文案改动漂移，用 `contains("0x0002")`
    /// 这种方式分类，等于把测试的稳定性绑在中文提示语上。
    /// `AudioError::Wav(WavError::UnsupportedFormat(tag))` 才是**结构化的**真相。
    fn err_tag(e: &fmt_audio::AudioError) -> Option<u16> {
        match e {
            fmt_audio::AudioError::Wav(fmt_audio::WavError::UnsupportedFormat(t)) => Some(*t),
            _ => None,
        }
    }

    /// **循环验证**：短曲子放久一点，`passes` 必须 > 1。
    ///
    /// # 为什么单独一条
    ///
    /// 上面那条只放 2 秒，`title.wav` 有 100 秒，永远进不了第二遍 ——
    /// 于是「循环」这个本任务最要紧的行为**完全没被验证**。
    /// 这条挑一首能在几秒内放完的曲子，放够两遍的时间。
    ///
    /// 循环语义照 `docs/38` §4.6：`loop { seek 回 data 起点 }`，
    /// 不看 `smpl`（wav 里根本没有那个块）。
    #[test]
    #[ignore = "要真开声卡并出声数秒；验收时用 --ignored 显式跑"]
    fn real_playback_bgm_loops() {
        let Some(mut set) = set_or_skip() else { return };

        // 在表里找一首**盒子最小**的 BGM —— 最短的曲子最快进第二遍。
        let lib = Library::open_default().expect("容器应能打开");
        let mut shortest: Option<(u32, String, u64)> = None;
        for id in 1..=44u32 {
            let AdvSound::Bgm { file } = set.table.resolve_bgm(id) else {
                continue;
            };
            let key = AssetKey::path(&file);
            let Some((src, k)) = lib.locate(&key) else {
                continue;
            };
            let Ok(size) = src.size(&k) else { continue };
            if shortest.as_ref().is_none_or(|(_, _, s)| size < *s) {
                shortest = Some((id, file, size));
            }
        }
        let Some((id, file, size)) = shortest else {
            eprintln!("跳过：表里一首 BGM 都找不到");
            return;
        };
        println!("挑最短的一首：编号 {id} = {file}（{size} 字节）");

        // 先只读头，拿到真实时长来决定等多久 —— 不猜。
        let (src, k) = lib.locate(&AssetKey::path(&file)).expect("刚找到过");
        let wav = super::super::source::WavSource::open(src, k).expect("wav 头应能解析");
        let secs = wav.sample_rate();
        let frames = wav.fact_frames().expect("BGM 应有 fact");
        let duration = f64::from(frames) / f64::from(secs);
        println!(
            "  采样率 {secs} Hz | fact {frames} 帧 | 时长 {duration:.3}s"
        );
        // 放 1.6 遍，确保确实跨过接缝进入第二遍。
        let wait = (duration * 1.6).min(40.0);
        println!("  放 {wait:.2} 秒（≈1.6 遍），期望 passes >= 2");

        set.play_bgm(id);
        std::thread::sleep(std::time::Duration::from_secs_f64(wait));
        set.shutdown();

        // shutdown 会走 100ms 淡出，报告里拿到的是「播到这里为止」的数字。
        let mut total_passes = 0u32;
        let mut total_frames = 0u64;
        for (label, r) in &set.reports {
            println!(
                "  {label}: 帧 {} | {:.3}s | 遍数 {} | 缓冲 {}",
                r.frames,
                r.audio_secs(),
                r.passes,
                r.buffers
            );
            total_passes = total_passes.max(r.passes);
            total_frames += r.frames;
        }
        println!(
            "  合计帧 {total_frames} / 最大遍数 {total_passes}（一次回放 {frames} 帧 = 1 遍）"
        );

        // **硬断言**：真的播了至少一整遍 + 进入下一遍。
        assert!(
            total_frames > u64::from(frames),
            "总帧数应超过一遍（{total_frames} vs {frames}）"
        );
        assert!(
            total_passes >= 2,
            "循环应进入第二遍，实际 passes = {total_passes}"
        );
    }

    impl VoiceChannel {
        fn dummy_for_test(label: &str, finish_immediately: bool) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let stop_for_thread = Arc::clone(&stop);
            let handle = std::thread::spawn(move || -> Result<PlayReport, String> {
                if !finish_immediately {
                    while !stop_for_thread.load(Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                    }
                }
                Ok(PlayReport {
                    sample_rate: 44100,
                    fact_frames: None,
                    block_count: 1,
                    buffers: 0,
                    bytes: 0,
                    frames: 0,
                    passes: 1,
                    wall_secs: 0.0,
                    pool_bytes: 0,
                    mem: super::super::meter::MemSample::default(),
                    call_report: None,
                })
            });
            Self {
                stop,
                handle: Some(handle),
                label: label.to_owned(),
            }
        }
    }

    impl ChannelSet {
        fn dummy_empty_for_test() -> Self {
            Self {
                table: SoundTable {
                    bgm: std::collections::HashMap::new(),
                    se: std::collections::HashMap::new(),
                },
                lib_dir: std::path::PathBuf::new(),
                bgm: None,
                current_bgm_id: None,
                voice: None,
                dying_voice: Vec::new(),
                dying_se: Vec::new(),
                dying_bgm: Vec::new(),
                se: std::array::from_fn(|_| None),
                pending_bgm_fade_in_ms: 0,
                pending_bgm_fade_out_ms: None,
                gains: Gains::DEFAULT,
                started: 0,
                finished: 0,
                reports: Vec::new(),
                failures: Vec::new(),
                bgm_stops: 0,
                se_slot_out_of_range: 0,
                se_state_chg_count: 0,
                missing: std::collections::BTreeMap::new(),
                frames_total: Arc::new(AtomicU64::new(0)),
                #[cfg(test)]
                test_only_fake_audio: false,
                #[cfg(test)]
                last_bgm_fade_out_ms: None,
            }
        }
    }

    #[test]
    fn reap_stopped_bgm_clears_finished_channel_and_records_report() {
        let mut set = ChannelSet::dummy_empty_for_test();
        let ch = VoiceChannel::dummy_for_test("BGM dead.wav", true);
        while !ch.is_finished() {
            std::thread::yield_now();
        }
        set.bgm = Some(ch);
        set.current_bgm_id = Some(35);

        set.reap_stopped_bgm();

        assert!(set.bgm.is_none(), "已结束的 BGM 句柄必须被清掉");
        assert_eq!(set.current_bgm_id, None, "current_bgm_id 必须被清掉");
        assert_eq!(set.reports.len(), 1, "已结束的 BGM 必须记一条收尾报告");
        assert_eq!(set.reports[0].0, "BGM(自然结束)");
        assert_eq!(set.counts().1, 1);
    }

    /// ★ 播放报告**必须有上界**：快进时每页都可能产生一条，长时间快进会累积很多。
    #[test]
    fn reports_stay_bounded() {
        let mut set = ChannelSet::dummy_empty_for_test();
        let report = || PlayReport {
            sample_rate: 44100,
            fact_frames: None,
            block_count: 1,
            buffers: 0,
            bytes: 0,
            frames: 1,
            passes: 1,
            wall_secs: 0.0,
            pool_bytes: 0,
            mem: super::super::meter::MemSample::default(),
            call_report: None,
        };
        for i in 0..5000 {
            set.push_report(format!("VOICE {i}"), report());
        }
        assert!(
            set.reports.len() <= 256,
            "报告数必须有上界，实际 {}",
            set.reports.len()
        );
        // 保留的是**最近**的：最后一条必须在
        assert_eq!(set.reports.last().unwrap().0, "VOICE 4999");
    }

    /// ★ `stop_voice` **不许阻塞**等线程收尾（Ctrl 快进卡顿的根因）。
    ///
    /// 原版语音槽只有一个（`sub_41FBE0`），换句直接换、不等旧的淡完。
    /// 早期实现调 `stop()` → `join()` 等一次 100ms 淡出，而 `\Voice` 在 Ctrl
    /// 快进时每推进一页触发一次 —— 实测占重帧 **96%**（`diag-perf` 报告）。
    #[test]
    fn stop_voice_does_not_block_on_the_dying_thread() {
        let mut set = ChannelSet::dummy_empty_for_test();
        // 这句语音不会自己结束，只有收到 stop 才退出 —— 阻塞实现会一直等它。
        set.voice = Some(VoiceChannel::dummy_for_test("VOICE slow.wav", false));

        let t0 = std::time::Instant::now();
        set.play_voice("next");
        let dt = t0.elapsed();

        // 旧实现要等 100ms 淡出；新实现在毫秒级返回。
        // 阈值取 50ms：远小于 100ms，又留足了解释器/CI 抖动余量。
        assert!(
            dt < std::time::Duration::from_millis(50),
            "打断语音必须非阻塞，实际耗时 {dt:?}"
        );
        // 旧通道被移进 dying 列表，等它自己收尾
        assert_eq!(set.dying_voice.len(), 1, "被打断的语音应进入待回收列表");
        // 不断言 `set.voice.is_some()`：`dummy_empty_for_test` 没有真实音频容器，
        // `spawn` 会失败（这是预期）。这条测的是「打断不阻塞」，不是「能起播」。
    }

    /// 已经结束的「淡出中」通道会被 `reap_dying_voice` 收掉，报告不丢。
    #[test]
    fn dying_voice_is_reaped_once_finished() {
        let mut set = ChannelSet::dummy_empty_for_test();
        // 一置 stop 就立刻结束的假线程
        let quick = VoiceChannel::dummy_for_test("VOICE quick.wav", true);
        quick.request_stop();
        set.dying_voice.push(quick);

        // 线程刚 spawn 完不一定已经退出（`is_finished` 有调度延迟），
        // 所以按真实调用节奏轮询几次 —— `reap_dying_voice` 本来就是每帧会调的。
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
        while !set.dying_voice.is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
            set.reap_dying_voice();
        }

        assert!(set.dying_voice.is_empty(), "已结束的通道必须被回收");
        assert_eq!(set.counts().1, 1, "回收时要保留播放报告");
    }

    #[test]
    fn shutdown_clears_bgm_and_stops_playing() {
        let mut set = ChannelSet::dummy_empty_for_test();
        set.bgm = Some(VoiceChannel::dummy_for_test("BGM alive.wav", false));
        set.current_bgm_id = Some(35);
        set.voice = Some(VoiceChannel::dummy_for_test("VOICE test.wav", false));
        set.se[0] = Some(VoiceChannel::dummy_for_test("SE[1] test.wav", false));
        assert!(set.is_playing());

        set.shutdown();

        assert!(set.bgm.is_none(), "shutdown 后 bgm 必须为 None");
        assert!(set.voice.is_none(), "shutdown 后 voice 必须为 None");
        assert_eq!(set.current_bgm_id, None);
        assert!(!set.is_playing(), "shutdown 后不应再有任何正在播放的通道");
        assert_eq!(set.reports.len(), 3);
    }

    #[test]
    fn repeated_identical_bgm_request_is_a_noop() {
        let mut set = ChannelSet::dummy_empty_for_test();
        set.table.bgm.insert(35, "BGM_A16.wav".to_owned());
        set.bgm = Some(VoiceChannel::dummy_for_test("BGM BGM_A16.wav", false));
        set.current_bgm_id = Some(35);

        set.play_bgm_with_fade(35, Some(15), Some(20));

        assert_eq!(set.reports.len(), 0, "同号重发不该触发换曲收尾报告");
        assert_eq!(set.bgm_label(), Some("BGM BGM_A16.wav"));
        assert_eq!(set.current_bgm_id, Some(35));
        assert_eq!(set.counts().0, 0, "同号重发不该重新 spawn 线程");
        set.shutdown();
    }

    #[test]
    fn bgm_arg4_zero_means_non_looping() {
        let mut set = ChannelSet::dummy_empty_for_test();
        let non_loop = set.build_bgm_request("BGM_A16.wav", 0, Some(0));
        assert!(!non_loop.looping, "fade_out_x10 == Some(0) 时必须不循环");

        let with_fade = set.build_bgm_request("BGM_A16.wav", 1500, Some(20));
        assert!(with_fade.looping, "fade_out_x10 > 0 时应循环");
        assert_eq!(with_fade.fade_in_ms, 1500);

        let default_loop = set.build_bgm_request("BGM_A16.wav", 0, None);
        assert!(default_loop.looping, "fade_out_x10 == None 时应循环");
    }

    #[test]
    fn clear_se_slot_stops_slot_and_skips_out_of_range() {
        let mut set = ChannelSet::dummy_empty_for_test();
        set.se[0] = Some(VoiceChannel::dummy_for_test("SE[1] ses_0003.wav", false));
        assert_eq!(set.se_slot_label(1), Some("SE[1] ses_0003.wav"));

        set.clear_se_slot(1);
        assert_eq!(set.se_slot_label(1), None);
        assert_eq!(set.se_slots_busy(), 0);
        // ★ docs/142：停旧非阻塞 ⇒ 槽立刻空出来，通道进 `dying_se`，报告要等
        // 线程退出后由 `reap_dying_se` 补记（这里轮询，不假设同步 join）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while set.reports.is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
            set.reap_dying_se();
        }
        assert_eq!(set.reports.len(), 1);
        assert_eq!(set.reports[0].0, "SE[1] ses_0003.wav", "标签沿用 SE[槽] 文件名");
        assert!(set.dying_se.is_empty(), "退出后的通道要从 dying 列表里收掉");
        assert_eq!(set.counts().0, 0);

        set.clear_se_slot(0);
        set.clear_se_slot(8);
        assert_eq!(set.se_slot_out_of_range, 2);
    }

    // -----------------------------------------------------------------------
    // docs/142：停 SE / 停 BGM / 换曲 都**不得阻塞调用线程**。
    //
    // 实测（真声卡，`_tmp/fix-effect-stall-perf/audio_before.txt`）：同槽覆盖
    // 一个正在播的 SE，`VoiceChannel::stop()` 让调用线程等 571 ms；清槽 489 ms；
    // `stop_bgm` 295 ms；换曲 326 ms。这些都是渲染线程在 `advance()` → 驱动
    // 音频分支里同步等出来的掉帧。下面的假通道在收到停止请求后故意再拖
    // `fade_ms` 才退出 —— 同步 `join` 的实现必红，非阻塞实现毫秒级返回。
    // -----------------------------------------------------------------------

    impl VoiceChannel {
        /// 请求停止后再睡 `fade_ms` 才退出的假通道（模拟真实淡出 + 设备排空）。
        fn dummy_slow_stop_for_test(label: &str, fade_ms: u64) -> Self {
            let stop = Arc::new(AtomicBool::new(false));
            let stop_for_thread = Arc::clone(&stop);
            let handle = std::thread::spawn(move || -> Result<PlayReport, String> {
                while !stop_for_thread.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                std::thread::sleep(std::time::Duration::from_millis(fade_ms));
                Ok(PlayReport {
                    sample_rate: 44100,
                    fact_frames: None,
                    block_count: 1,
                    buffers: 0,
                    bytes: 0,
                    frames: 0,
                    passes: 1,
                    wall_secs: 0.0,
                    pool_bytes: 0,
                    mem: super::super::meter::MemSample::default(),
                    call_report: None,
                })
            });
            Self {
                stop,
                handle: Some(handle),
                label: label.to_owned(),
            }
        }
    }

    #[test]
    fn stopping_a_busy_se_slot_does_not_block_the_calling_thread() {
        let mut set = ChannelSet::dummy_empty_for_test();
        set.se[0] = Some(VoiceChannel::dummy_slow_stop_for_test(
            "SE[1] sea_0213.wav",
            120,
        ));
        let t = std::time::Instant::now();
        set.clear_se_slot(1);
        let dt = t.elapsed();
        assert!(
            dt < std::time::Duration::from_millis(50),
            "清槽不许等旧 SE 的淡出（旧实现要等 120ms 的假淡出，真声卡实测 489ms），实际 {dt:?}"
        );
        assert_eq!(set.se_slot_label(1), None, "旧 SE 立刻让出槽位");
        assert_eq!(set.dying_se.len(), 1, "旧 SE 进 dying_se 等后台收尾");
        // 等线程真正退出后，报告与计数补记回来（不丢）。
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while set.reports.is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
            set.reap_dying_se();
        }
        assert!(set.dying_se.is_empty(), "退出后要从 dying_se 收掉");
        assert_eq!(set.reports.len(), 1);
        assert_eq!(set.reports[0].0, "SE[1] sea_0213.wav", "报告标签沿用 SE[槽] 文件名");
        assert_eq!(set.counts().1, 1, "finished 计数要在回收时补上");
    }

    #[test]
    fn overwriting_a_busy_se_slot_does_not_block_either() {
        let mut set = ChannelSet::dummy_empty_for_test();
        // 131 = sea_0502.wav；表里给了条目，spawn 会因 dummy lib_dir 失败 ——
        // 这条测的是「先停旧」那一步不阻塞，不是能否起播。
        set.table.se.insert(131, "sea_0502.wav".to_owned());
        set.se[0] = Some(VoiceChannel::dummy_slow_stop_for_test(
            "SE[1] ses_0003.wav",
            120,
        ));
        let t = std::time::Instant::now();
        set.play_se(1, 131);
        let dt = t.elapsed();
        assert!(
            dt < std::time::Duration::from_millis(50),
            "同槽覆盖不许等旧 SE 的淡出（旧实现要等 120ms 的假淡出，真声卡实测 571ms），实际 {dt:?}"
        );
        assert_eq!(set.se_slots_busy(), 0, "新 SE 起播失败，但旧槽必须已让出");
        assert_eq!(set.dying_se.len(), 1, "被覆盖的旧 SE 进 dying_se");
    }

    #[test]
    fn stopping_or_switching_a_busy_bgm_does_not_block_either() {
        // 停曲
        let mut set = ChannelSet::dummy_empty_for_test();
        set.bgm = Some(VoiceChannel::dummy_slow_stop_for_test(
            "BGM BGM_A16.wav",
            120,
        ));
        set.current_bgm_id = Some(35);
        let t = std::time::Instant::now();
        set.stop_bgm();
        let dt = t.elapsed();
        assert!(
            dt < std::time::Duration::from_millis(50),
            "停 BGM 不许等旧曲淡出（旧实现要等 120ms 的假淡出，真声卡实测 295ms），实际 {dt:?}"
        );
        assert!(set.bgm.is_none(), "停曲后 BGM 槽立刻为空");
        assert_eq!(set.current_bgm_id, None);
        assert_eq!(set.dying_bgm.len(), 1, "旧 BGM 进 dying_bgm");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while set.reports.is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
            set.reap_dying_bgm();
        }
        assert!(set.dying_bgm.is_empty(), "退出后要从 dying_bgm 收掉");
        assert_eq!(set.reports.len(), 1);
        assert_eq!(set.reports[0].0, "BGM(停止)", "停曲的报告标签不变");

        // 换曲（新号起播前 reap 掉旧号）
        set.bgm = Some(VoiceChannel::dummy_slow_stop_for_test(
            "BGM BGM_A16.wav",
            120,
        ));
        set.current_bgm_id = Some(35);
        set.table.bgm.insert(39, "BGM_x.wav".to_owned());
        let t = std::time::Instant::now();
        set.play_bgm_with_fade(39, None, None);
        let dt = t.elapsed();
        assert!(
            dt < std::time::Duration::from_millis(50),
            "换曲不许等旧曲淡出（旧实现要等 120ms 的假淡出，真声卡实测 326ms），实际 {dt:?}"
        );
        assert_eq!(
            set.dying_bgm.iter().filter(|(_, l)| *l == "BGM(换曲)").count(),
            1,
            "旧曲以「换曲」标签进 dying_bgm"
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !set.reports.iter().any(|(l, _)| l == "BGM(换曲)")
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
            set.reap_dying_bgm();
        }
        assert!(
            set.reports.iter().any(|(l, _)| l == "BGM(换曲)"),
            "换曲的报告要在旧曲退出后补记，实际 {:?}",
            set.reports.iter().map(|(l, _)| l).collect::<Vec<_>>()
        );
        // 退出时统一 join：所有 dying 列表都清空。
        set.shutdown();
        assert!(set.dying_bgm.is_empty() && set.dying_se.is_empty() && set.dying_voice.is_empty());
    }
}
