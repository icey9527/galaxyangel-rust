//! 系统音效（`PlaySysSE`）：按钮悬停 / 确认 / 取消三种短音。
//!
//! # 证据（`docs/97` §2）
//!
//! 消息链是**两层**：按钮管理器（`Iks2DGrp.dll`）只负责发 `0x484A`，
//! 主窗口（`GA_chs.exe`）把它翻译成一个 `se_id` 再交给 `PlaySysSE`。
//!
//! ```text
//! SetFocus(0x62093A70)  ── flags & 0x1000 ──▶ PostMessageA(hwnd, 0x484A, 0, 0)
//! OnLButtonUp / Enter   ── flags & 0x2000 ──▶ PostMessageA(hwnd, 0x484A, 1, 1)
//!                       ── flags & 0x4000 ──▶ PostMessageA(hwnd, 0x484A, 1, 0)
//! ESC / 返回            ── 代码直呼 ────────▶ PlaySysSE(2)
//!                                     │
//!        CApp::OnUserMsg(0x00404A50) ─┘
//!          wParam == 0        → PlaySysSE(0)
//!          wParam != 0        → lParam != 0 ? PlaySysSE(1) : PlaySysSE(2)
//!                                     │
//!        PlaySysSE(0x004055B0) ──────┘  （先查 GameData+0x28 = SE 静音位）
//!          → SysSE player 0x00403840(se_id)
//!          → ga_syssnd.idx（`GA_SYSSOUND` 段，值就是 wav 文件名）
//! ```
//!
//! `gadat000.pak+ga_syssnd.idx` 的 `GA_SYSSOUND:PATH` = `dat\gadat012.pak+`，
//! 索引本身给出的三个文件名就是本模块 [`SYS_SFX`] 里那三条（`docs/97` §2.2 的表）。
//!
//! # 为什么不是「写死三个文件名就算完」
//!
//! 索引是**数据**，文件名是它映射出来的结果。本模块的做法是：
//!
//! 1. [`SYS_SFX`] 里的 `(se_id, 名字)` 是**文档核实过的默认值**（单测钉住）；
//! 2. 真的播之前，[`SysSfx::open`] 会去 `ga_syssnd.idx` **核对**一遍；
//!    索引里这一条指向别的名字（改过的数据 / 别的语言版）就**以索引为准**，
//!    并在诊断里打一行「索引覆盖」；
//! 3. 索引读不到（缺容器、缺表、表坏了）不报错 —— 退回默认名，
//!    与「资源缺失时静默降级」的铁律一致。
//!
//! # 非阻塞
//!
//! 与 ADV 的 `VoiceChannel` 同一个形状：**一路声音一个线程 + 一个停止标志**。
//! 上层调用 [`SysSfx::play_hover`] 只是 `spawn` 一个线程就返回，
//! 渲染线程不会等设备（`waveOutOpen` 在没有声卡时可能阻塞几百毫秒）。
//!
//! 上一路还没放完时：**先停旧的再起新的**（原版 `0x00403840` 是单槽，
//! 同一个 SE 槽被覆盖前必然先停）。悬停音效只有 ~0.28 秒（`ses_0001.wav`
//! 实测 0.284 s），连点两下按钮不会叠成一片噪音。
//!
//! # 失败的表现
//!
//! 无声。**不 panic、不 return Err 给渲染路径**：一台没有声卡的机器
//! 仍然要能正常按按钮（CI 与远程桌面就是这样）。失败原因进 [`SysSfx::diagnostics`]，
//! 由需要的人去打 —— 而不是每次悬停都往 stderr 喷一行。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use super::library::Library;
use super::PlayRequest;

/// `ga_syssnd.idx` 在容器里的名字（`gadat000.pak`，`docs/11` §SYS_SND）。
const SYS_SND_INDEX: &str = "ga_syssnd.idx";

/// `ga_syssnd.idx` 里的段名（`docs/04` §5.2 实测）。
const SYS_SND_SECTION: &str = "GA_SYSSOUND";

/// 悬停 / 键盘焦点切换的系统音效编号（`0x484A(0, 0)`）。
pub const SYS_SE_HOVER: u8 = 0;

/// 确认 / 按钮点击的系统音效编号（`0x484A(1, 1)`）。
pub const SYS_SE_CONFIRM: u8 = 1;

/// 取消 / 返回 / ESC 的系统音效编号（`0x484A(1, 0)` 或代码直呼 `PlaySysSE(2)`）。
pub const SYS_SE_CANCEL: u8 = 2;

/// 系统音效编号 → wav 文件名（`docs/97` §2.2 的表，`gadat012.pak`）。
///
/// | `se_id` | 文件 | 触发 |
/// |---|---|---|
/// | `0` | `ses_0001.wav` | 悬停 / 键盘焦点切换 |
/// | `1` | `ses_0003.wav` | 确认 / 按钮点击 |
/// | `2` | `ses_0002.wav` | 取消 / 返回 / ESC |
///
/// **顺序即 `se_id`**（下标 0/1/2），所以 `SYS_SFX[i].0 == i as u8`。
/// 这张表是 `const`，单测会逐条核对；改成 `HashMap` 不会更清楚，
/// 而且 `const` 让「这张表在编译期就固定」这件事本身成为断言。
pub const SYS_SFX: [(u8, &str); 3] = [
    (SYS_SE_HOVER, "ses_0001.wav"),
    (SYS_SE_CONFIRM, "ses_0003.wav"),
    (SYS_SE_CANCEL, "ses_0002.wav"),
];

/// 按编号查 wav 文件名（表里没有的编号返回 `None`）。
///
/// 纯函数、零依赖，所以「映射表对不对」能被单测钉住，不需要声卡也不需要资源。
pub fn sys_sfx_name(se_id: u8) -> Option<&'static str> {
    SYS_SFX
        .iter()
        .find(|(id, _)| *id == se_id)
        .map(|(_, name)| *name)
}

/// 三路系统音效各自的播放状态（一路一个线程，对应原版的三个系统 SE 槽）。
///
/// # 为什么三路各自一个槽，而不是一个「最近一个」槽
///
/// 原版 `0x00403840` 的系统音效播放器按 `se_id` 索引一组句柄，
/// 所以「悬停音还在响时按确认」是**两个声音叠加**，而不是「确认盖掉悬停」。
/// 一个槽会让 `ses_0001` 被 `ses_0003` 打断 —— 听感上少一次「哒」。
struct SysSfxChannel {
    /// 停止标志（`true` = 请收尾）。
    stop: Arc<AtomicBool>,
    /// 播放线程句柄。
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SysSfxChannel {
    /// 停掉上一路并起新的一路。`req` 已经带好要播哪个 wav。
    ///
    /// # 为什么这里**不能**无条件 join（这是验收会感知到的差别）
    ///
    /// 置上停止标志之后，旧线程还要走完「下一个缓冲边界（≤46 ms）+ 100 ms
    /// 淡出 + 设备排空」。若在这里无条件 `join`，那么快速划过几个按钮时，
    /// 每换一个按钮都要同步等上几百毫秒 —— 鼠标会明显卡住。
    ///
    /// 所以分两种收尾：
    /// * 旧线程已经结束（最常见：`ses_0001.wav` 只有 0.284 s）→ `join`，
    ///   顺手回收句柄，不留僵尸；
    /// * 旧线程还在跑 → 丢掉句柄（detach）。停止标志已经置上，
    ///   它会在 150 ms 内自己退出，而 UI 线程立刻返回。
    ///
    /// 「一定会有界」靠的是 [`super::play_with_stop`] 的停止语义：
    /// 标志一置，播放循环在下一个缓冲边界就退出，不存在「无限等」。
    fn restart(&mut self, lib: Arc<Library>, req: PlayRequest) {
        self.request_stop();
        if let Some(h) = self.handle.take() {
            if h.is_finished() {
                let _ = h.join();
            }
            // 否则直接丢弃句柄 = detach；线程自己会在停止标志生效后退出。
        }
        self.stop = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&self.stop);
        self.handle = Some(std::thread::spawn(move || {
            // 播完就好；失败静默（没有声卡的机器不该因为按了个按钮而报错）。
            // 停止标志在手，走 `play_with_stop` 才能真的被打断。
            let _ = super::play_with_stop_channel(
                &lib,
                &req,
                Some(stop),
                Some(super::AudioChannel::Se),
            );
        }));
    }

    /// 请求停止（非阻塞）。
    fn request_stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// 停止并等线程收尾（**关窗**路径：这里等是值得的，换来「关窗不咔」）。
    ///
    /// 最多等「一个缓冲 + 100 ms 淡出」，因为停止标志一置播放循环就会退出。
    fn stop(&mut self) {
        self.request_stop();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Default for SysSfxChannel {
    fn default() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            handle: None,
        }
    }
}

impl Drop for SysSfxChannel {
    fn drop(&mut self) {
        // 兜底：不 join 会泄漏线程，不置标志会一直循环（SE 不循环，但一致）。
        self.stop();
    }
}

/// 标题 / 子界面的系统音效播放器（`PlaySysSE` 的移植）。
///
/// 生命周期跟着一个窗口走：`windowed_title` 创建它、交给 `SceneState`，
/// 关窗时 `Drop` 把还在响的三路收掉（于是「关窗瞬间的咔哒声」不会发生）。
///
/// # 线程模型
///
/// `SysSfx` 本身**不是** `Send`（线程句柄），但它只在
/// 事件循环线程里被调用 —— 与 `SceneState` 同一个线程。
/// 真正跨线程的是每个 [`SysSfxChannel`] 内部那条播放线程。
///
/// 容器句柄（[`Library`]）放在一个 `Arc` 里给播放线程共享：
/// `HubArchive` 的分卷句柄池本身是 `Mutex`，结构上就是 `Send + Sync`，
/// 所以不必像 ADV 那样「每路各开一份」（那样每按一次按钮就要重读
/// 12 个容器的索引，而悬停音效是会频繁触发的）。
pub struct SysSfx {
    /// 打开时拿到的容器（没有就「什么都播不出来」，但接口不变）。
    lib: Option<Arc<Library>>,
    /// 三个槽（下标 = `se_id`，见 [`SYS_SFX`]）。
    channels: [SysSfxChannel; 3],
    /// 索引覆盖过的条目（`se_id` + 索引里的名字），诊断用。
    index_overrides: Vec<(u8, String)>,
    /// 索引整体是否读到（`false` = 全用默认名）。
    index_loaded: bool,
    /// 开始过多少次播放 / 实际起过多少线程（诊断用）。
    requested: u64,
    started: u64,
    /// 三个入口各被调用过多少次：(悬停, 确认, 取消)。
    ///
    /// 光有 `requested` 总数看不出「悬停有没有在响」—— 而验收时要问的
    /// 恰恰是「上下键换选中时是不是播了 `ses_0001.wav`」。
    per_kind: [u64; 3],
    /// 失败原因（容器打不开 / 设备失败），只在诊断时读。
    failures: Vec<String>,
}

impl SysSfx {
    /// 用默认数据目录打开（正常路径）。
    ///
    /// **不在这里播任何声音**，也**不因为失败而返回 Err**：
    /// 返回一个「什么都播不出来」的 `SysSfx`，让渲染路径完全不用分支。
    pub fn open() -> Self {
        Self::open_with(SysSfx::default_library())
    }

    /// 用现成的容器打开（测试 / 复用调用方的 `Library`）。
    pub fn open_with(lib: Result<Library, String>) -> Self {
        let (lib, failures) = match lib {
            Ok(l) => (Some(Arc::new(l)), Vec::new()),
            Err(e) => (None, vec![format!("系统音效不可用（容器打不开）：{e}")]),
        };
        let mut me = Self {
            lib,
            channels: std::array::from_fn(|_| SysSfxChannel::default()),
            index_overrides: Vec::new(),
            index_loaded: false,
            requested: 0,
            started: 0,
            per_kind: [0; 3],
            failures,
        };
        me.load_index();
        me
    }

    /// 默认容器（`Library::open_default()`）。抽成函数是为了让 `open_with` 能测。
    fn default_library() -> Result<Library, String> {
        Library::open_default()
    }

    /// 把 `ga_syssnd.idx` 读进来核对文件名。
    ///
    /// 表只有几百字节，整块读是对的（`docs/01` 的流式铁律针对大资源）。
    /// 读不到不算错误：默认表就是核实过的结果。
    fn load_index(&mut self) {
        let Some(lib) = self.lib.as_ref() else {
            return;
        };
        let key = asset_source::AssetKey::path(SYS_SND_INDEX);
        let Some((src, key)) = lib.locate(&key) else {
            self.failures
                .push(format!("{SYS_SND_INDEX} 不在任何容器里，用默认映射"));
            return;
        };
        let bytes = match src.read_small(&key, 64 * 1024) {
            Ok(b) => b,
            Err(e) => {
                self.failures
                    .push(format!("{SYS_SND_INDEX} 读不出来：{e}，用默认映射"));
                return;
            }
        };
        let table = match fmt_tbl::Iidx::parse(&bytes) {
            Ok(t) => t,
            Err(e) => {
                self.failures
                    .push(format!("{SYS_SND_INDEX} 解析失败：{e}，用默认映射"));
                return;
            }
        };
        self.index_loaded = true;
        for (id, default_name) in SYS_SFX {
            let Some(from_index) = table.get_by_id_str(SYS_SND_SECTION, u32::from(id)) else {
                continue;
            };
            if !from_index.is_empty() && !from_index.eq_ignore_ascii_case(default_name) {
                self.index_overrides.push((id, from_index));
            }
        }
    }

    /// 这个 `se_id` 到底该播哪个文件：**索引优先，默认表兜底**。
    pub fn resolve_name(&self, se_id: u8) -> Option<String> {
        if let Some((_, name)) = self.index_overrides.iter().find(|(id, _)| *id == se_id) {
            return Some(name.clone());
        }
        sys_sfx_name(se_id).map(str::to_owned)
    }

    /// 索引里覆盖过的条目（诊断用）。
    pub fn index_overrides(&self) -> &[(u8, String)] {
        &self.index_overrides
    }

    /// `ga_syssnd.idx` 是否真的读到了。
    pub const fn index_loaded(&self) -> bool {
        self.index_loaded
    }

    /// 失败原因（容器打不开 / 表读不出 / 设备失败）。
    pub fn diagnostics(&self) -> &[String] {
        &self.failures
    }

    /// 请求过多少次 / 实际起了多少条播放线程（诊断用）。
    pub const fn counts(&self) -> (u64, u64) {
        (self.requested, self.started)
    }

    /// 三个入口各被调用过多少次：(悬停, 确认, 取消)。
    ///
    /// 只统计**用命名入口**（[`Self::play_hover`] / [`Self::play_confirm`] /
    /// [`Self::play_cancel`]）的调用；直接 `play(se_id)` 不计入（那条路
    /// 连表外编号都会走，统计它没有意义）。
    pub const fn play_counts(&self) -> (u64, u64, u64) {
        (self.per_kind[0], self.per_kind[1], self.per_kind[2])
    }

    /// 播一个系统音效。**非阻塞**：起线程后立刻返回。
    ///
    /// 表里没有的编号静默忽略（原版 `0x00403840` 对越界 `se_id` 也是直接返回）。
    pub fn play(&mut self, se_id: u8) {
        self.requested += 1;
        if super::is_channel_muted(super::AudioChannel::Se) {
            return;
        }
        let Some(name) = self.resolve_name(se_id) else {
            return;
        };
        let Some(lib) = self.lib.as_ref().map(Arc::clone) else {
            return;
        };
        let req = PlayRequest {
            key: asset_source::AssetKey::path(&name),
            // 通道增益与静音由下面的 `play_with_stop_channel(..., Some(AudioChannel::Se))` 实时读取，
            // 这里填 0 避免与 `effective_amplitude` 双重衰减。
            gain: 0,
            fade_in_ms: 0,
            // 系统音效是单次短音（`ses_0001.wav` 0.284 s）
            looping: false,
            max_secs: None,
            // 被打断时走 100 ms 淡出（`StopWave` 内置，`docs/38` §4.7(B)）
            fade_out_ms: super::STOP_FADE_OUT_MS,
        };
        let Some(slot) = self.channels.get_mut(usize::from(se_id)) else {
            return;
        };
        // 一行诊断输出：验收要能**看到**「这个事件触发了哪个文件」。
        // 一次按钮事件一行（不是每帧），频度与玩家的手速相同，不会淹掉日志。
        println!("  系统音效 se_id={se_id} → {name}");
        slot.restart(lib, req);
        self.started += 1;
    }

    /// 悬停 / 键盘焦点切换：`se_id = 0`（`ses_0001.wav`）。
    pub fn play_hover(&mut self) {
        self.per_kind[usize::from(SYS_SE_HOVER)] += 1;
        self.play(SYS_SE_HOVER);
    }

    /// 确认 / 点击：`se_id = 1`（`ses_0003.wav`）。
    pub fn play_confirm(&mut self) {
        self.per_kind[usize::from(SYS_SE_CONFIRM)] += 1;
        self.play(SYS_SE_CONFIRM);
    }

    /// 取消 / 返回 / ESC：`se_id = 2`（`ses_0002.wav`）。
    pub fn play_cancel(&mut self) {
        self.per_kind[usize::from(SYS_SE_CANCEL)] += 1;
        self.play(SYS_SE_CANCEL);
    }

    /// 停掉三路（关窗 / 换场景时用）。
    ///
    /// 每一步都会等线程收尾（含 100 ms 淡出），所以关窗时最多多花
    /// ~350 ms —— 但换来的是「关窗不会咔一下」。
    pub fn stop_all(&mut self) {
        for ch in &mut self.channels {
            ch.stop();
        }
    }
}

impl Drop for SysSfx {
    fn drop(&mut self) {
        // 兜底：`SysSfx` 被丢掉（关窗 / 换模式）时，三路都不该还在响。
        // 每个 `SysSfxChannel` 的 `Drop` 也做同样的事 —— 两处都做是故意的，
        // 因为本结构体多了「可能已经停过」这一种状态，重复调用必须幂等。
        self.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 映射表必须与 `docs/97` §2.2 逐条一致，且**下标即 `se_id`**。
    ///
    /// 这条错一个就会「悬停响成了确认音」，而那种错在听感上很难指出来。
    #[test]
    fn sys_sfx_table_matches_the_documented_ids() {
        assert_eq!(SYS_SFX.len(), 3);
        for (i, (id, name)) in SYS_SFX.iter().enumerate() {
            assert_eq!(*id as usize, i, "下标必须就是 se_id");
            assert!(
                name.ends_with(".wav"),
                "se_id {id} 的文件名应当是 wav：{name}"
            );
        }
        // 三个具体值（`docs/97` §2.2）
        assert_eq!(SYS_SFX[0], (0, "ses_0001.wav"));
        assert_eq!(SYS_SFX[1], (1, "ses_0003.wav"));
        assert_eq!(SYS_SFX[2], (2, "ses_0002.wav"));

        // 查表函数与常量一致
        assert_eq!(sys_sfx_name(SYS_SE_HOVER), Some("ses_0001.wav"));
        assert_eq!(sys_sfx_name(SYS_SE_CONFIRM), Some("ses_0003.wav"));
        assert_eq!(sys_sfx_name(SYS_SE_CANCEL), Some("ses_0002.wav"));
        // 表外编号不许「就近给一个」
        assert_eq!(sys_sfx_name(3), None);
        assert_eq!(sys_sfx_name(255), None);
    }

    /// 三个常量必须正好是 0/1/2 —— 它们直接当数组下标用。
    #[test]
    fn se_constants_are_the_array_indices() {
        assert_eq!(
            [
                usize::from(SYS_SE_HOVER),
                usize::from(SYS_SE_CONFIRM),
                usize::from(SYS_SE_CANCEL)
            ],
            [0, 1, 2]
        );
    }

    /// 容器打不开时：`open_with(Err)` 不 panic，`resolve_name` 仍给出默认文件名，
    /// 但 `play` 不会起线程（因为没有 `Library`）。
    ///
    /// 这条钉住「资源缺失/设备失败时静默降级，不 panic」。
    #[test]
    fn missing_container_degrades_silently_but_keeps_the_mapping() {
        let mut sfx = SysSfx::open_with(Err("测试用：没有容器".to_owned()));
        assert!(sfx.diagnostics().len() == 1);
        assert!(!sfx.index_loaded());

        // 名字仍然可查（默认表），只是播不出来
        assert_eq!(sfx.resolve_name(0).as_deref(), Some("ses_0001.wav"));
        assert_eq!(sfx.resolve_name(1).as_deref(), Some("ses_0003.wav"));
        assert_eq!(sfx.resolve_name(2).as_deref(), Some("ses_0002.wav"));
        assert_eq!(sfx.resolve_name(9), None);

        sfx.play_hover();
        sfx.play_confirm();
        sfx.play_cancel();
        let (requested, started) = sfx.counts();
        assert_eq!(requested, 3);
        assert_eq!(started, 0, "没有容器时不该起播放线程");

        // 表外编号连「请求」都不该计（原版越界直接返回）
        sfx.play(99);
        assert_eq!(sfx.counts().0, 4);
        assert_eq!(sfx.counts().1, 0);
    }

    /// 真有容器时：`play_*` 必须**立刻返回**（播放跑在后台线程上）。
    ///
    /// 这是「不能卡住渲染线程」这条硬要求的可测形式：`waveOutOpen` 在没有
    /// 声卡/被独占时可能阻塞几百毫秒，而它发生在**线程里**，不是调用点。
    /// 断言 200 ms 上界时留了足够余量（真正会卡住的实现是几百毫秒级）。
    #[test]
    fn play_returns_immediately_even_when_the_device_is_busy() {
        let _guard = crate::audio::TEST_AUDIO_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let mut sfx = SysSfx::open_with(Ok(lib));
        let started = std::time::Instant::now();
        sfx.play_hover();
        sfx.play_confirm();
        sfx.play_cancel();
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(200),
            "三次播放请求应当立即返回，实际花了 {elapsed:?}"
        );
        // 三个槽都真的起了线程（容器里有那三个 wav）
        assert_eq!(sfx.counts(), (3, 3));
        assert_eq!(sfx.play_counts(), (1, 1, 1));
        // 关掉（等线程收尾，避免测试之间互相干扰）
        sfx.stop_all();
    }

    /// 真有容器时：索引必须能读到，且三个默认名与索引一致（否则会进 overrides）。
    ///
    /// 资源目录不存在就跳过（项目统一约定：CI 上没有游戏数据）。
    #[test]
    fn real_index_agrees_with_the_documented_defaults() {
        let Ok(lib) = Library::open_default() else {
            eprintln!("跳过：资源目录不可用");
            return;
        };
        let sfx = SysSfx::open_with(Ok(lib));
        assert!(
            sfx.index_loaded(),
            "ga_syssnd.idx 应当能读到：{:?}",
            sfx.diagnostics()
        );
        // 实测索引的三个值就是文档那三个，所以不该有覆盖
        assert_eq!(
            sfx.index_overrides(),
            &[] as &[(u8, String)],
            "索引与文档不一致，说明数据或文档有一边变了"
        );
        assert_eq!(sfx.resolve_name(0).as_deref(), Some("ses_0001.wav"));
    }
}
