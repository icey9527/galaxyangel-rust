//! 运行时状态：`--title` 模式下那份被输入回调与逐帧回调共享的可变状态。
//!
//! 职责：`SceneState` 的字段与全部方法（时间轴推进、绘制列表、选中移动、
//! 回车查路由、换场排队与执行）。不负责入口装配（在 `mod.rs`），
//! 也不负责诊断输出（在 `report.rs`）。

use std::path::PathBuf;
use std::time::Instant;

use rt_gfx::{InputEvent, Renderer, SpriteDraw, TextureId, SCREEN_HEIGHT, SCREEN_WIDTH};
use rt_rat_scene::{
    click_sound_index, plan_frame, plan_frame_dual, plan_frame_dual_with_prm, ButtonVisual,
    FocusChange, RatButtonManager, SceneQuad, VisualAvailability, NOTIFY_HOVER_SOUND,
};

use crate::audio::sys_sfx::SysSfx;
use crate::modes::router;

use super::{
    album::{AlbumAction, AlbumBgmEvent, AlbumBgmPlayer, AlbumState, AlbumView},
    dialog::{DialogAction, DialogKind, DialogResolution, PendingDialog},
    DEFAULT_TITLE_SCENE,
};
use super::anim::{initial_tick, layer_fade_out_tick, rest_tick_for};
use super::config::gas1_io;
use super::config::preview::ConfigPreviewAudio;
use super::config::state::{ConfigOutcome, ConfigSession};
use super::config::Restrictions;

/// 进入 `CONFIG` 的来源：标题菜单 vs 游戏内（`ADV`）。
///
/// 游戏内打开 `CONFIG` 时启用 `DISABLE_A`（禁用 `20..=22` 受限项）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ConfigOrigin {
    #[default]
    Title,
    InGame,
}

/// 游戏内叠层（`SaveLoad` / `Config` / `Dialog(GoTitle)`）退出后的目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OverlayExit {
    /// 返回挂起中的父场景（`ADV`）。
    BackToParent,
    /// `GoTitle` 确认：丢弃 `ADV` 会话并回到标题画面（`ptscr00.rat`）。
    ToTitle,
    /// 退出窗口。
    Quit,
}

/// [`SceneState::apply_pending`] 的执行结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PendingResult {
    /// 无换场，也未释放当前场景贴图（继续正常推进与绘制）。
    Nothing,
    /// 已切换到新场景或新弹窗（贴图已就绪，应按 `sprites_after_jump()` 绘制）。
    Switched,
    /// 退场完成并已释放当前场景贴图（调用方不得再执行 `prepare_gpu` / `sprites()`）。
    Freed,
}

/// `pending_exit`（`SetEffect(2)` 淡出）播完后的收尾结果。
///
/// 见 [`SceneState::finish_exit_fade`]：淡出到黑帧后要做的事只有三种 ——
/// 交出读档结果（`docs/139`）、宣告新游戏、或退出窗口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExitFadeOutcome {
    /// 读档：`loaded_save` 已置位，等宿主 `take_loaded_save()` 切 ADV。
    LoadDelivered,
    /// 新游戏：`new_game_requested` 已置位。
    NewGame,
    /// 退出窗口：`exit_requested` 已置位（调用方还要释放贴图）。
    Quit,
}
use super::label::label_for;
use super::load::{load_scene, LoadedScene};
use super::report::JumpReport;
use super::saveload::{self, SaveLoadDecision, SaveLoadMode, SlotTable};

/// 写存档时记进 `GAP0+0x30`（`unknown_18[6]`）的场景号：ADV = `2`。
///
/// 依据 `docs/97` §5.2：`LoadSlot` 把槽数据回填 `GameData` 之后，
/// `SAVELOAD::OnMsg` 读 `[GameData+0x270]` 并 `RequestSceneChange(scene_id, 1, 1)`，
/// 而真实存档里那个值就是 **2 = ADV**（`docs/97` 附表）。
const SAVE_SCENE_ID_ADV: u32 = 2;

/// 标题菜单「新游戏」的 `buttonID`。
///
/// # 为什么是 1 而不是 0
///
/// `ptbtn00..04.rat` 里的 `buttonID` 实测是 **1..5**（`docs/85` §6，
/// 与 `sub_41AD20` 的跳转表项数一致）。`pnscr00` 这类没有按钮的图里
/// 也有 `button_id >= 1` 的对象，所以「1」是数据里真实存在的编号，
/// 不是「下标 +1」凑出来的。
const TITLE_BUTTON_NEW: i32 = 1;

/// `--title` 模式的可变状态。
pub(super) struct SceneState {
    /// 已加载的场景
    scene: LoadedScene,
    /// 当前 tick（`effect_tick`，对应 `CGRatObj +0xA0`）
    tick: u32,
    /// 常驻循环对象时间轴（`loop_tick`，对应 `CGRatObj +0xA4`，`state & 0x08` 对象使用）
    loop_tick: u32,
    /// `loop_tick` 毫秒累加器
    loop_secs: f32,
    /// 停在哪个 tick（冻结/推进的上限）
    rest_tick: u32,
    /// 是否随时间推进（`--play`）。默认 `false` = 定格在 `rest_tick`。
    ///
    /// 见 [`SceneState::advance_by`]：推进由 `rt-gfx` 的 `on_frame` 每帧驱动；
    /// [`SceneState::resample_tick`] 是输入事件路径上的兜底，两者取 `max`。
    playing: bool,
    /// 是否启用原版 `.rat` 进退场动画（`0..fade_in` 与 `rest_tick..fade_out`）。
    play_anims: bool,
    /// 当前是否正在播退场动画（`rest_tick..=fade_out_target`）。
    fading_out: bool,
    /// **主场景**自己的退场终点 tick（`.rat` 头 `fade_out`，为 0 时退到
    /// `frame-1`，见 [`fmt_rat::Rat::end_tick`]）。
    ///
    /// ⚠ 它不是「界面的切换点」：多图层界面（`ALBUM` 的底栏 + 遮罩）必须等
    /// **最慢的那一层**播完，判据在 [`SceneState::exit_fade_tick`]。
    fade_out_target: u32,
    /// 开窗时刻，用来按墙钟重采 tick
    pub(super) started: Option<Instant>,
    /// 累加的秒数，由 `on_frame` 的 `dt` 累加而来（`--play` 用）。
    ///
    /// 与 `started` 并存：那是墙钟基准，这是帧间隔累加。
    /// 用累加而非「已过墙钟 / 每帧毫秒」是为了让 tick 平滑，
    /// 理由见 [`SceneState::advance_by`]。
    elapsed_secs: f32,
    /// 按钮列表：`(button_id, 对象下标, 贴图名)`，按 `button_id` 升序
    buttons: Vec<(i32, usize, String)>,
    /// 统一 `.rat` 按钮状态机与命中控制器（`Iks2DGrp.dll` `CGRatBtnMgr` 语义）
    button_mgr: RatButtonManager,
    /// 系统音效（悬停 / 确认 / 取消）。
    ///
    /// `None` = 没有音频（容器打不开 / 单元测试 / 无设备）。
    /// 所有播放入口都过 [`Self::play_hover_sfx`] 一类的小函数，所以「没有声音」
    /// 不会让每个调用点都变成一个 `if let` 分支。
    ///
    /// 为什么是 `Option` 而不是「一个什么也不做的 `SysSfx`」：
    /// `SysSfx::open()` 会去开容器（十几毫秒 + 12 个索引），而单测与
    /// `--scene` 预览根本不需要它。`Option` 能直接看出「这次运行有没有音频」。
    sfx: Option<SysSfx>,
    /// 当前选中的按钮在 `buttons` 里的下标
    selected: usize,
    /// 待换的场景条目名与跳转方向。`Some` 表示「这一帧之后要换」。
    ///
    /// # 为什么要排队而不是在 `handle` 里直接换
    ///
    /// 换场景要**上传新贴图**，而上传要 `&mut Renderer` ——
    /// `handle` 只有 `&mut self`。把 `Renderer` 传进 `handle` 也行，
    /// 但那样「输入处理」就依赖 GPU，单元测试再也测不了路由
    /// （[`crate::modes::router`] 的测试就是纯逻辑的）。
    ///
    /// 所以这里只记下目标，真正的加载发生在拿到 `Renderer` 的地方
    /// （[`Self::apply_pending`]，由 `on_input` / `on_frame` 调用）。
    /// 两个回调都会调，所以无论这一帧有没有输入事件，换场都会发生。
    pending: Option<PendingJump>,
    /// 场景返回栈：进入子场景（如 `ptscr00.rat → pfscr00.rat`）时压入来源场景名，
    /// 点击 `222`/`242` 或按 `Esc` 时弹出并返回上级，根场景为空时 `Esc` 才退出窗口。
    history: Vec<String>,
    /// 玩家按了「退出」按钮：请宿主把窗口关了。
    ///
    /// # 为什么是标志位而不是直接退进程
    ///
    /// 此刻可能已经 `begin_frame()` 但还没 `end_frame()`（`confirm()` 由
    /// `on_input` 调用，正好在一帧中段）。在这时 `process::exit` 会在
    /// **不完整的帧**上走，部分驱动黑屏或丢设备 —— 与 `rt_gfx::ExitHandle`
    /// 文档里那句「只置位，等这一帧画完」是同一条理由。
    ///
    /// `on_input` 闭包拿不到 `&mut App`（见 `rt_gfx::App::on_frame` 的签名），
    /// 所以这个标志由闭包外的 `windowed_title` 在**输入回调返回之后**读，
    /// 再通过 `ExitHandle::request_exit()` 交给事件循环。
    ///
    /// # 为什么不做成 `Rc<Cell<bool>>` 直接给闭包
    ///
    /// `SceneState` 本身就活在 `Rc<RefCell<Option<SceneState>>>` 里，
    /// 闭包已经能拿到它。多架一个 `Rc<Cell<bool>>` 只会让「谁负责清位」
    /// 变成两个 owner 的问题。就先放在状态里，读的人从状态里读。
    exit_requested: bool,
    /// `sub_41ACE0`: 正在播 `SetEffect(2)` 退场动画，播完后置 `exit_requested`。
    pending_exit: bool,
    /// 「新游戏」的淡出已在进行中。
    ///
    /// # 为什么需要这个字段（玩家报的 bug）
    ///
    /// 玩家：「点新游戏会突然变黑；点读档/设置/鉴赏都是逐渐变黑的」。
    ///
    /// 原因是**只有新游戏绕过了淡出**：
    ///
    /// * 退出 —— `request_exit_with_fade()`：先 `pending_exit = true`，
    ///   把标题 `.rat` 播到 `fade_out_target`（那是**全黑帧**，见 `mod.rs` 顶部注释）
    /// * 读档/设置/鉴赏 —— `PendingJump`：同样先播到 `fade_out_target`（本函数下方）
    /// * **新游戏 —— 只置了个 `new_game_requested`，当场结束，一帧淡出都没有**
    ///
    /// 这里把它并进同一条淡出通道：先播黑，播完再置 `new_game_requested`。
    pending_new_game: bool,

    /// 读档已成功读到盘，等当前 SAVELOAD 界面把 `SetEffect(2)` 淡出到黑帧再交出。
    ///
    /// 原版 `sub_415B00`（`LoadSlot`）末尾 `sub_415EC0` 对主 `.rat` 发
    /// `SetEffect(2, 0)`（= 从 `fade_in` 播到 `fade_out`，`pfscr00/pfscr10` = 17→50），
    /// 期间全屏遮罩 `pfeff00.PRM` 从透明渐变到不透明黑；直到 `.rat` 发 `18501`
    /// 且 `IsShow==0`，`sub_416030` 才发请求建 ADV 节点。之前 Rust 在确认弹窗
    /// 一结束就把 `loaded_save` 置位（宿主下一帧直接 `StartAdv`/`OverlayLoadSave`），
    /// 读档界面被一帧切走 → 玩家看到「读完档直接变成画面」。
    pending_load_save: Option<saveload::LoadedSaveGame>,

    /// 玩家按了「新游戏」按钮没有。
    ///
    /// # 为什么它和 `exit_requested` 是同一形状
    ///
    /// 两者都是「玩家说了一句话，宿主读一次就该照办」的请求：读一次就清位
    /// （见 [`Self::take_new_game_request`]）。
    ///
    /// # 为什么它不是一个「换场景」的 `pending`
    ///
    /// `pending` 的语义是「下一帧把当前场景换成另一张 `.rat`」——
    /// 换完还在**标题模式**里。而「新游戏」要做的是**结束标题模式**，
    /// 让宿主去跑 ADV。两个语义混进一个字段，`pending` 就会既表示
    /// 「换图」又表示「退出本模式」，读的人无法从类型上分辨。
    ///
    /// 所以它是独立字段，而且**必须**在 `pending` 那段逻辑**之前**处理 —
    /// 见 [`Self::confirm`] 里那句注释。
    new_game_requested: bool,

    // -----------------------------------------------------------------
    // Layer 2：四个子界面的运行期状态（`dialog` / `config` / `album` / `saveload`）
    // -----------------------------------------------------------------
    ///
    /// 已弹出、正等玩家点「是/否」的确认框（`pdscr00..05.rat`）。
    ///
    /// `None` = 当前没有弹窗。它的三件事（弹哪种 / 确认后做什么 / 取消回哪）
    /// 都在 [`PendingDialog`] 里，**本结构体不再另存一份**（`docs/01` 事故 7）。
    pending_dialog: Option<PendingDialog>,

    /// `CONFIG` 界面（`poscr01..04.rat`）的编辑会话。
    ///
    /// 进入设置界面时建，离开时丢掉。`Option` 而不是「一个空会话」：
    /// 「当前不在设置界面」与「会话里恰好是默认值」必须能分辨，
    /// 否则任何一个误触按钮都可能在标题菜单上改 `GAS1`。
    config: Option<ConfigSession>,
    /// 进入 `CONFIG` 的来源（标题菜单 vs 游戏内），决定是否启用 `DISABLE_A`。
    config_origin: ConfigOrigin,
    /// `GAS1` 设置档的读写路径（默认 [`gas1_io::default_settings_path`]；测试注入临时目录）。
    settings_path: Option<PathBuf>,
    /// 三路试听（BGM / VOICE / SE）。`CONFIG` 界面 Drop 时自动停播。
    config_preview: Option<ConfigPreviewAudio>,
    /// `CONFIG` 点 42（确定）后待写盘的设置（等退场动画播完再落盘，对应原版 `18501` + `IsShow==0`）。
    pending_config_save: Option<(PathBuf, fmt_save::Gas1)>,
    /// `CONFIG` 点 43 / Esc（取消）后待还原的设置（等退场动画播完再 `apply_gas_settings`）。
    pending_config_revert: Option<fmt_save::Gas1>,
    /// 是否已经把启动时的 `GAS1` 音量/静音配置灌入 `crate::audio`。
    runtime_audio_initialized: bool,

    /// `ALBUM` 鉴赏界面（`pxscr00..09.rat`）的状态机。
    ///
    /// **跨场景保留**：`180..185` 换的是「主场景 `pxscr02..08`」，
    /// 同一个 `AlbumState` 里还记着页码、BGM 曲目、播放标志 —— 每次换页重建一个
    /// 会把「正在播的那首歌」和「第几页」一起丢掉。
    album: Option<AlbumState>,
    /// 鉴赏底部栏（`pxscr00.rat`）的缓存：场景 + 自己的按钮管理器 + 遮罩层。
    album_bar: Option<AlbumBar>,
    /// 鉴赏 BGM 播放器（非阻塞流式；离开鉴赏时停播）。
    album_bgm: Option<AlbumBgmPlayer>,
    /// 放大看图的贴图缓存（按贴图名只上传一次；`rt-gfx` 没有回收 API）。
    album_zoom: Option<AlbumZoom>,

    /// `SAVELOAD` 界面（`pfscr00.rat` / `pfscr10.rat`）的 11 槽扫描结果。
    slots: Option<SlotTable>,
    /// 存档目录（默认 [`saveload::default_save_dir`]；测试注入临时目录）。
    save_dir: Option<PathBuf>,
    /// 槽位文字叠加层（`fmt-font` 画的 640×480 透明画布 → GPU 纹理）。
    slot_text: Option<SlotTextLayer>,
    /// GPU 侧的叠加层是否已经按**当前**视图准备好（底部栏 / 放大图 / 槽位文字）。
    ///
    /// `frame_sprites` 每帧都会调 [`Self::prepare_gpu`]（那是「懒加载」的唯一
    /// 时机 —— `on_ready` 只有一次，而换页 / 进放大态都可能发生在之后）。
    /// 用这个布尔把「每帧做几次字符串比较」降成「每帧读一个 bool」：
    /// 只有**视图或场景真的变了**的地方会把它置 `false`。
    gpu_prepared: bool,
    /// 上一次画槽位文字时画上去的字形数（诊断 / 测试）。
    ///
    /// 0 有两种含义：「没有系统字体」与「表里一个字都没有」—— 两者都是
    /// 静默降级的合法状态，所以不区分。
    slot_glyphs: usize,
    /// 读档成功、待宿主消费的数据包（`main.rs` 看到它就切 ADV）。
    loaded_save: Option<saveload::LoadedSaveGame>,
    /// 从游戏内 `ADV` 打开 `SAVELOAD` 时暂存的实时进度快照（写入存档槽时使用）。
    pending_save_snapshot: Option<Box<fmt_save::ProgressSave>>,
    /// 从游戏内 `ADV` 注入的**进度标记**（`unknown_18[0..=2]`：章节 / 标题键 / 剧本号）。
    ///
    /// # 为什么要在快照之外单独存一份
    ///
    /// 走 [`Self::set_save_snapshot`] 的路径（`ADV` 打开存档界面）已经有完整
    /// `ProgressSave`，标记就在里面；但**标题模式**（`--title` 直接进存档界面）
    /// 没有 ADV 在跑，只能拿到时间。这时用 `None`，写档时标记填 0 并打警告。
    ///
    /// 两者分开是为了不把「有一份完整快照」和「只知道标记」混成一个 `Option`，
    /// 否则标题模式下想补标记就必须伪造一整份 `ProgressSave`。
    pending_save_mark: Option<fmt_save::SaveProgressMark>,
    /// 当前 `SceneState` 是否作为游戏内 `ADV` 的叠层运行（影响退出/取消/回标题语义）。
    overlay_mode: bool,
    /// 游戏内叠层退出时的明确去向（`ToTitle` / `Quit`；`None` 时按 `BackToParent`）。
    overlay_exit_kind: Option<OverlayExit>,
    /// 叠层对话框的结论（原版 `sub_40DDD0` 写进 dialog 请求 `+0x0C` 的 result：
    /// `1` = 确认（110/112）、`2` = 取消（111））。`OverlayBackToAdv` 时由宿主取走，
    /// 交回 suspended ADV（`0x404BEA` 把 result 写回父请求 `+0x0C` 的等价物，docs/131）。
    overlay_dialog_result: Option<u32>,
    /// 模态确认弹窗（`pdscrNN.rat`）待加载名（叠在当前父场景之上，不替换 `self.scene`）。
    pending_modal: Option<String>,
    /// 叠在当前父场景之上的实时模态确认弹窗（独立 `CGRatObj` 时间轴与按钮）。
    modal: Option<Box<SceneState>>,
    /// 弹窗点完「是/否」后待执行的结论（播完 `fade_out` 再执行并关闭弹窗）。
    modal_resolution: Option<DialogResolution>,
    /// 测试开关：`true` = 不真的开音频容器（不建播放线程、不出声）。
    ///
    /// 生产路径恒为 `false`。测试里必须关掉它，否则「点一下音量格」真的会响。
    audio_silent: bool,
    /// CPU 侧替换/关闭贴图后暂存的待回收 GPU 句柄（由 `prepare_gpu` / `apply_pending` 统一释放）。
    stale_textures: Vec<TextureId>,
    /// 窗口期复用的 `Assets` 句柄，避免每次切屏重扫 200 个 `.pak`。
    cached_assets: Option<std::sync::Arc<crate::assets_source::Assets>>,
    /// 窗口期复用的系统字库，避免每次刷新存档槽重读 `simhei.ttf`。
    cached_font: Option<fmt_font::SystemFont>,
    /// 在屏的全屏影片（标题 `LOGO_MOVIE` / 鉴赏 `PlayMovie`）。
    ///
    /// 原版是 `type 9` director 压在标题 / 鉴赏 director 栈顶（`req[1]=2` =
    /// 压栈，`0x405C70`）；在屏时只推进 / 只画 / 只响应 Esc 与左键，结束（播完 / 解码
    /// 失败 / 跳过）后弹栈回到原界面。见 `super::movie` 模块文档与 docs/113。
    movie: Option<super::movie::TitleMovie>,
}

/// 鉴赏底部栏（`pxscr00.rat`）的缓存。
///
/// # 为什么要单独一个类型
///
/// 底部栏是**另一张 `.rat`**（`pxscr00.rat`，6 个按钮 `195..200`），
/// 而主场景是选人页 / 角色页。两张 `.rat` 各有自己的对象表、贴图表、
/// 按钮管理器与时间轴，所以「主场景」那个 `LoadedScene` + `button_mgr`
/// 装不下它。这里把它自己的三件东西打包，与主场景**并列**。
struct AlbumBar {
    /// 场景数据（`pxscr00.rat` 的对象 / 贴图 / 句柄）
    scene: LoadedScene,
    /// 它自己的按钮管理器（`195..=200`，**与主场景分开**）
    buttons: RatButtonManager,
    /// 需要叠画在底部栏之上的遮罩层（`pxscr01.rat`；读不到时为 `None`）
    mask: Option<LoadedScene>,
    /// BGM 曲号数字贴图（`pxnum20.t32..pxnum29.t32`：`(tex, w, h, prio)`）
    bgm_digits: Vec<(TextureId, u32, u32, u32)>,
    /// BGM 曲名贴图缓存（`THUMB` 贴图名 → `(tex, x, y, w, h, prio)`）
    bgm_thumbs: std::collections::BTreeMap<String, (TextureId, i32, i32, u32, u32, u32)>,
    /// 底部栏独立时间轴（与上层 `pxscr02`/`pxscr03` 解耦，切页时常驻不退场）
    tick: u32,
    rest_tick: u32,
    elapsed_secs: f32,
    playing: bool,
    /// 分类页 `Now / Total / Page` 数字贴图（`pxnum00.t32..pxnum09.t32`）
    page_digits: Vec<(TextureId, u32, u32, u32)>,
    /// 分类页 6 格缩略图缓存（`THUMB` 贴图名 → `(tex, w, h, prio)`）
    page_thumbs: std::collections::BTreeMap<String, (TextureId, u32, u32, u32)>,
    /// BGM 切歌 200ms 交叉淡入淡出计时（`sub_409A50` + `sub_409D30` `SetEffect(..., 1/2, 200)`）。
    bgm_fade_secs: f32,
    /// 正在淡出的上一首 BGM 曲目下标（`0..track_count`）。
    prev_bgm_index: Option<usize>,
    /// 底栏 `pxscr00.rat` 入场完毕后才显示曲名与曲号（`18501` `IsShow` → `sub_409A50(0)`）。
    bgm_revealed: bool,
    /// BGM 曲名/曲号进退场 200ms 渐变计时。
    bgm_reveal_secs: f32,
    /// 分类页翻页 200ms 交叉淡入淡出计时（`sub_4087B0` `SetEffect(..., 1/2, 200)`）。
    page_fade_secs: f32,
    /// 正在淡出的上一页 6 格 `(slot_idx, thumb_name)`。
    prev_page_thumbs: Vec<(usize, String)>,
    /// 分类页 `.rat` 入场完毕后才显示缩略图与页码数字（`sub_407D10` `IsShow` → `sub_4087B0`）。
    page_revealed: bool,
    /// 分类页缩略图/页码进退场 200ms 渐变计时。
    page_reveal_secs: f32,
}

impl AlbumBar {
    fn collect_texture_ids(&self, out: &mut Vec<TextureId>) {
        self.scene.collect_texture_ids(out);
        if let Some(m) = &self.mask {
            m.collect_texture_ids(out);
        }
        out.extend(self.bgm_digits.iter().map(|&(t, _, _, _)| t));
        out.extend(self.bgm_thumbs.values().map(|&(t, _, _, _, _, _)| t));
        out.extend(self.page_digits.iter().map(|&(t, _, _, _)| t));
        out.extend(self.page_thumbs.values().map(|&(t, _, _, _)| t));
    }
}

/// 放大看图用的贴图（按资源名缓存，一次只保留当前图和淡出中的前图）。
struct AlbumZoom {
    /// 上传时用的资源名（换图时才重新上传）
    asset: String,
    /// GPU 句柄
    texture: TextureId,
    /// 原图尺寸（用于居中 / 等比缩放）
    size: (u32, u32),
    /// 200ms 淡入/淡出计时（`sub_408A20` / `sub_409040` / `sub_409120` `SetEffect(..., 1/2, 200)`）
    fade_secs: f32,
    /// `true` = 正在播关闭淡出（到 200ms 后清掉 `album_zoom`）
    fading_out: bool,
    /// 步进切图时保留在底层的上一张大图（`sub_409040` `0x30000000`）
    prev: Option<(TextureId, (u32, u32))>,
}

impl AlbumZoom {
    fn collect_texture_ids(&self, out: &mut Vec<TextureId>) {
        if self.texture != TextureId(u32::MAX) {
            out.push(self.texture);
        }
        if let Some((prev_id, _)) = self.prev {
            if prev_id != TextureId(u32::MAX) {
                out.push(prev_id);
            }
        }
    }
}

/// `SAVELOAD` 的槽位文字叠加层。
///
/// # 为什么不是每帧重画
///
/// 11 行文字的像素只在「扫描结果变了」之后才变（写盘 / 换目录），
/// 而 `Renderer::upload` 每次都会新建 Texture + Sampler + BindGroup 且**没有回收 API**。
/// 所以只有 [`SceneState::refresh_slot_text`] 会重建它，`sprites()` 只读。
struct SlotTextLayer {
    /// 上传后的 GPU 句柄
    texture: TextureId,
    /// `sub_416030` (`18501` `IsShow`): `pfscr00/10.rat` 入场完毕后才显现
    revealed: bool,
    /// `sub_416030` 300ms 淡入 / `sub_415EC0` 100ms 淡出计时（范围 `0.0..=0.3`）
    fade_secs: f32,
}

/// 槽位文字层**首次建层**时的 `(revealed, fade_secs)`（docs/117 / docs/159）。
///
/// 两个调用点必须同一份公式：`refresh_slot_text` 的 `None` 分支（真正上传）与
/// `attach_slot_text_layer_for_test`（无 GPU 测试替身）。
///
/// * 入场期（`play_anims && tick < rest_tick`）→ `(false, 0.0)`：文字层不上传可见，
///   到 `rest_tick` 后由 `advance_by` 置 `revealed` 并走 300ms 淡入
///   （原版 `sub_416030` 的 `SetEffect(1, 300)`，docs/117）。
/// * `ready`（`!play_anims` 定格预览 / **`tick >= rest_tick` 时首次建层**）→
///   `(true, 0.3)` = alpha 255 立即满不透明。后一种就是**写盘确认后的原地重画**：
///   原版 `sub_415CB0` 只 `sub_415940` 重建文字对象并 `Show(...,1)`，没有
///   `SetEffect`（docs/159 §1）—— 不能重新淡入 300ms。
pub(super) fn initial_slot_text_state(
    play_anims: bool,
    tick: u32,
    rest_tick: u32,
) -> (bool, f32) {
    let ready = !play_anims || tick >= rest_tick;
    (ready, if ready { 0.3 } else { 0.0 })
}

/// 槽位文字的颜色：正常 / 禁用（空槽）。
///
/// 取自 `Font.tbl` 色表（[`fmt_font::FONT_COLORS`]）：`0` = 白、`7` = 黑（暗）。
/// 用 `color_for_index` 而不是写死 RGB，是为了让「原版色表」仍然只有一份真相。
const SLOT_TEXT_COLOR: [u8; 3] = [
    (fmt_font::FONT_COLORS[0] >> 16) as u8,
    (fmt_font::FONT_COLORS[0] >> 8) as u8,
    fmt_font::FONT_COLORS[0] as u8,
];
const SLOT_TEXT_DIM_COLOR: [u8; 3] = [
    (fmt_font::FONT_COLORS[7] >> 16) as u8,
    (fmt_font::FONT_COLORS[7] >> 8) as u8,
    fmt_font::FONT_COLORS[7] as u8,
];

/// 排队换场的方向（区分「压栈前进」与「弹栈返回上级」）。
#[derive(Debug, Clone, PartialEq, Eq)]
enum PendingJump {
    /// 压栈前进（`history.push(当前场景)`）。
    Push(String),
    /// 弹栈返回上级（`history.pop()`）。
    Pop(String),
    /// 替换当前场景、**不动栈**。
    ///
    /// 用于两类换场：
    /// * 鉴赏内部翻页（`180..185` → `pxscr03..08.rat`）：它是同一个界面的
    ///   另一个子页 —— 若压栈，按 `Esc` 会先回到上一分类而不是选人页；
    /// * 写盘后回存档界面：`SAVELOAD` 的上下级不变，只是重载。
    Replace(String),
}

impl PendingJump {
    /// 目标场景名（三个方向都有，判「这一跳是离开还是页内换图」用）。
    ///
    /// 见 [`SceneState::album_exit_in_progress`]：`Push` / `Pop` / `Replace`
    /// 的**方向**决定历史栈怎么动，而「联动层要不要一起退场」只取决于
    /// 目标还是不是同一个界面 —— 两件事分开问，才不用在每个调用点重复判。
    fn target(&self) -> &str {
        match self {
            Self::Push(name) | Self::Pop(name) | Self::Replace(name) => name,
        }
    }
}

/// [`PendingJump`] 的三个方向（搬出字符串之后剩下的那半个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum JumpKind {
    Push,
    Pop,
    Replace,
}

/// [`AlbumAction`] 对**主场景**的影响（`Esc` 路径用它决定要不要换 `.rat`）。
///
/// # 为什么不在调用点直接 `match action`
///
/// `apply_album_action` 已经把 `action` **消耗**掉了（里面要拆出 `name` / `wav`）。
/// 在那之前先记一个「它会换场景吗」的小标签，比把 action `clone` 一份
/// 或让 `apply_album_action` 返回 `Option<String>` 都干净：
/// 前者多一个 `String` 的拷贝，后者把「返回上级」与「换子页」混进同一个 `Some`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AlbumActionKind {
    /// 不换主场景（放大/退出放大/翻页/改 BGM/被忽略/播影片）。
    InPlace,
    /// 换到某个 `pxscrNN.rat`（分类页 / 回选人页）。
    LoadRat,
    /// 返回标题。
    ExitToTitle,
}

/// 看一眼 `action` 会不会换主场景（不消耗它）。
fn album_action_kind(action: &AlbumAction) -> AlbumActionKind {
    match action {
        AlbumAction::LoadRat { .. } => AlbumActionKind::LoadRat,
        AlbumAction::ExitToTitle => AlbumActionKind::ExitToTitle,
        AlbumAction::Ignored
        | AlbumAction::ShowCg { .. }
        | AlbumAction::HideCg
        | AlbumAction::PlayMovie { .. }
        | AlbumAction::Bgm(_) => AlbumActionKind::InPlace,
    }
}

/// 按了「确认」之后**该做什么**。
///
/// # 为什么把它抽成一个纯函数的返回值
///
/// 「按钮 → 动作」的判断原本嵌在 [`SceneState::confirm`] 里，而 `SceneState`
/// 必须持有 `LoadedScene`（含 GPU 句柄），**造不出来就没法测**。
///
/// 抽成纯函数之后，`confirm_action(1, …) == NewGame` 这类断言不需要 GPU、
/// 不需要资源、不需要窗口 —— 见 `tests.rs` 里那组 `confirm_action_*`。
///
/// 这也顺带把四种语义显式化了：以前它们藏在 `if/return` 的顺序里，
/// 「先判退出、再判新游戏、最后换场」这个**顺序本身**是正确性的一部分
/// （新游戏必须先于换场被拦下），而顺序在类型上是看不见的。
/// 2026 Layer 2 更新：标题菜单的「退出」**不再**产出 `Exit`。
/// 原版事实是「先弹确认框」（`docs/97` §5.1：按钮 `5` → `dialog(1)` → `pdscr00.rat`），
/// 所以 [`SceneState::confirm`] 现在把 `Exit` 翻译成「弹窗 + 挂 `PendingDialog`」。
/// 这个变体保留是因为它是那条语义的名字（且仍有测试钉着 `confirm_action` 的判据），
/// 删掉会让「按钮 5 → 该弹窗」的判断重新散落回 `confirm()` 里。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ConfirmAction {
    /// 弹「退出确认框」（**不是**直接退出进程）。
    Exit,
    /// 新游戏：**结束标题模式**，交给宿主去跑 ADV（不是换一张 `.rat`）。
    NewGame,
    /// 目标就是当前场景，不重载（避免闪一下）。
    SameScene,
    /// 下一帧压栈换成这张 `.rat`，仍在标题模式里。
    Jump(String),
    /// 下一帧弹栈返回上级 `.rat`（例如 `pfscr00.rat` 的 `222` 返回 `ptscr00.rat`）。
    ///
    /// Layer 2 之后 `SAVELOAD` 的「返回」改走 [`SceneState::on_saveload_button`]
    /// （它要同时做「无上级就退出」与「弹窗取消回原场景」两件事）；这个变体
    /// 留给 [`saveload_confirm_action`] 这个纯函数与它的单测。
    #[allow(
        dead_code,
        reason = "纯函数 saveload_confirm_action 的返回值；行为路径走 on_saveload_button"
    )]
    Return(String),
    /// 什么都不做（路由未确定 / 没有目标）—— 但要**明确说出来**，不能静默。
    Keep,
}

/// 「按了 buttonID 之后做什么」的**纯判断**，不碰 `self`、不碰 GPU。
///
/// # 判断顺序是语义的一部分，不能调换
///
/// 1. **退出**优先：`dialog` 变体是 `exit` 时，无论资源解析成没成，都是退出。
/// 2. **新游戏**第二：按钮 1（`new`）的路由是 `None`（原版不查 `.rat`，
///    见 `docs/85` §1/§6）。若先走「换场」，它会落到 `Keep`，
///    看起来像「按了没反应」—— 而它的真语义是切模式。
/// 3. 之后才是「换场 / 同场景 / 不动」。
///
/// 把 2 放在 1 之后是对的：按钮 5 才有 `exit` 变体，按钮 1 没有，
/// 两者不会互相遮蔽；而**反过来**（先判 1）会让将来的 `new` 对话框
/// 失去退出语义。
pub(super) fn confirm_action(
    button_id: i32,
    report: &JumpReport,
    current_scene: &str,
) -> ConfirmAction {
    // ---- 1. 退出确认框 ----
    if report.variant == Some(router::DialogVariant::Exit.key()) {
        return ConfirmAction::Exit;
    }

    // ---- 2. 新游戏（type 11）----
    //
    // 判据是 `button_id == 1` **而不是**「路由为 None」：后者会把
    // `appendix`(4) 等还没查清的场景也一起吞进来。见 `docs/85` §6.3。
    if button_id == TITLE_BUTTON_NEW {
        return ConfirmAction::NewGame;
    }

    // ---- 3. 换场 / 不动 ----
    match &report.entry {
        Some(entry) if entry.eq_ignore_ascii_case(current_scene) => ConfirmAction::SameScene,
        Some(entry) => ConfirmAction::Jump(entry.clone()),
        None => ConfirmAction::Keep,
    }
}

/// `SAVELOAD` 界面（`pfscr00.rat` / `pfscr10.rat`）按确认后的纯动作决策。
///
/// * `222` (`0xDE`) / `242` (`0xF2`)：有上级场景则 `Return(parent)`，独立预览无上级时 `Exit`；
/// * `210..=220` / `230..=240`：有效存取档槽位（**弹窗与读写由
///   [`SceneState::on_saveload_button`] 负责**，它们在这里是 `Keep`）。
#[cfg(test)]
pub(super) fn saveload_confirm_action(button_id: i32, parent: Option<&str>) -> ConfirmAction {
    match router::saveload_button_target(button_id) {
        Some(router::SaveLoadAction::Return) => match parent {
            Some(p) => ConfirmAction::Return(p.to_owned()),
            None => ConfirmAction::Exit,
        },
        Some(
            router::SaveLoadAction::LoadSlot { .. } | router::SaveLoadAction::SaveSlot { .. },
        )
        | None => ConfirmAction::Keep,
    }
}

impl SceneState {
    /// 用加载好的场景起一个状态。
    /// 三种起始模式（优先级从高到低）：
    /// * `tick = Some(n)`：**钉死**在第 n tick，永不推进（`--tick N`）；
    /// * `play = true`：从 0 开始按墙钟推进到 `rest_tick`（`--play`）；
    /// * 都不是（默认）：**定格在 `rest_tick`**，开窗即完整菜单。
    pub(super) fn new(scene: LoadedScene, tick: Option<u32>, play: bool) -> Self {
        let rest_tick = rest_tick_for(&scene.name, &scene.rat, &scene.table);
        let raw_fade_out = u32::from(scene.rat.fade_out);
        let fade_out_target = if raw_fade_out == 0 {
            scene.rat.end_tick()
        } else {
            raw_fade_out
        };
        let (start_tick, playing) = initial_tick(tick, play, rest_tick);
        let scene_name = scene.name.clone();

        let mut buttons: Vec<(i32, usize, String)> = scene
            .rat
            .objects()
            .iter()
            .enumerate()
            .filter(|(_, o)| o.button_id >= 1)
            .map(|(i, o)| (o.button_id, i, label_for(&scene_name, o.button_id, &o.name)))
            .collect();
        buttons.sort_by_key(|(id, _, _)| *id);

        let mut button_mgr = RatButtonManager::from_rat_filtered(&scene.rat, |o| o.button_id >= 1);
        // 告诉按钮管理器「这个按钮在容器里到底有哪几张变体贴图」。
        //
        // 这**不是**可选的优化：`visual_for` 的回退链（`Blocked` → `Locked` →
        // `Normal`，见 `docs/97` §1.3(3) 的 `%sb` 缺失分支）就靠这三个布尔。
        // 全都当 `true` 会让「容器里没有 `%sb`」退化成「画一张不存在的图」，
        // 之后在 `sprites()` 里再兜一次底 —— 那是同一个事实写两遍。
        //
        // 实测：`ptscr00.rat` 的按钮只有 `%sf`（`ptbtn00l.t32` / `ptbtn00b.t32`
        // 根本不存在），`poscr01.rat` 的按钮有 `%sf` 与 `%sl` 但没有 `%sb`。
        for (idx, obj) in scene.rat.objects().iter().enumerate() {
            if obj.button_id < 1 {
                continue;
            }
            let Some(base) = scene.object_texture_name(idx) else {
                continue;
            };
            button_mgr.set_available_visuals(
                obj.button_id,
                VisualAvailability {
                    focus: scene.variant(base, 'f').is_some(),
                    lock: scene.variant(base, 'l').is_some(),
                    block: scene.variant(base, 'b').is_some(),
                },
            );
        }

        Self {
            scene,
            tick: start_tick,
            loop_tick: start_tick,
            loop_secs: 0.0,
            rest_tick,
            playing,
            play_anims: play && tick.is_none(),
            fading_out: false,
            fade_out_target,
            started: None,
            elapsed_secs: 0.0,
            buttons,
            button_mgr,
            sfx: None,
            selected: 0,
            pending: None,
            history: Vec::new(),
            exit_requested: false,
            pending_exit: false,
            pending_new_game: false,
            pending_load_save: None,
            new_game_requested: false,
            pending_dialog: None,
            config: None,
            config_origin: ConfigOrigin::Title,
            settings_path: None,
            config_preview: None,
            pending_config_save: None,
            pending_config_revert: None,
            runtime_audio_initialized: false,
            album: None,
            album_bar: None,
            album_bgm: None,
            album_zoom: None,
            slots: None,
            save_dir: None,
            slot_text: None,
            slot_glyphs: 0,
            gpu_prepared: false,
            loaded_save: None,
            pending_save_snapshot: None,
            pending_save_mark: None,
            overlay_mode: false,
            overlay_exit_kind: None,
            overlay_dialog_result: None,
            pending_modal: None,
            modal: None,
            modal_resolution: None,
            audio_silent: false,
            stale_textures: Vec::new(),
            cached_assets: None,
            cached_font: None,
            movie: None,
        }
    }

    /// 挂上系统音效播放器（由 `windowed_title` 在 `on_ready` 里调用）。
    ///
    /// 单独一个方法而不是 `new` 的参数：`new` 被 `apply_pending` 在**换场**时
    /// 重调（那时要重建整个状态），而 `SysSfx` 属于**窗口**（一个事件循环一个），
    /// 跨场景不重建。把两者拆开，「谁拥有音频」就不会随换场发生变化。
    pub(super) fn attach_sfx(&mut self, sfx: SysSfx) {
        self.sfx = Some(sfx);
    }

    // -----------------------------------------------------------------
    // Layer 2：四个子界面的接线（`dialog` / `config` / `album` / `saveload`）
    // -----------------------------------------------------------------

    /// 注入 `GAS1` 设置档路径（测试用；生产路径走 [`gas1_io::default_settings_path`]）。
    #[cfg(test)]
    pub(super) fn with_settings_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.settings_path = Some(path.into());
        self
    }

    /// 注入存档目录（测试用；生产路径走 [`saveload::default_save_dir`]）。
    #[cfg(test)]
    pub(super) fn with_save_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.save_dir = Some(dir.into());
        self
    }

    /// 测试开关：不真的开音频容器（不建播放线程，CI 上不出声）。
    #[cfg(test)]
    pub(super) fn with_silent_audio(mut self) -> Self {
        self.audio_silent = true;
        self
    }

    /// 设置档路径。
    pub(super) fn settings_file(&self) -> PathBuf {
        match &self.settings_path {
            Some(p) => p.clone(),
            None => gas1_io::default_settings_path(),
        }
    }

    /// 存档目录。
    pub(super) fn save_directory(&self) -> PathBuf {
        match &self.save_dir {
            Some(p) => p.clone(),
            None => saveload::default_save_dir(),
        }
    }

    /// **纯状态**的进场景初始化：不碰 GPU，也不建音频。
    ///
    /// 调用点有两个：`windowed_title::on_ready`（首张场景）与
    /// [`Self::apply_pending`]（每一次换场）。放在这两处而不是 `new` 里，
    /// 是因为单测直接 `SceneState::new(...)` 造状态（不加载资源），
    /// 它不该被强行拉进「读 `GAS1` / 扫存档目录」的副作用。
    ///
    /// GPU 相关的那一半在 [`Self::prepare_gpu`]。
    pub(super) fn enter_submode(&mut self) {
        // ---- DIALOG：`pdscrNN.rat` 的兜底 pending ----
        if let Some(kind) = DialogKind::from_rat_name(&self.scene.name) {
            if self.pending_dialog.is_none() {
                // `--scene pdscr00.rat` 直接启动：没有发起方，就按类型造一个。
                // `Exit` 的真语义是「结束进程」，其余五种没有发起方就没有业务动作 ——
                // 确认就回标题（而不是静默做成别的事）。
                let action = match kind {
                    DialogKind::Exit => DialogAction::ExitGame,
                    _ => DialogAction::ReturnToTitle,
                };
                println!(
                    "  [DIALOG] 无 pending（直接以 {} 启动），按 {} 兜底：{:?}",
                    self.scene.name, kind.table_key(), action
                );
                self.pending_dialog = Some(PendingDialog::new(kind, action, DEFAULT_TITLE_SCENE));
            }
        }

        // ---- 启动时把硬盘里的 `GAS1` 音量/静音同步到运行期音频 ----
        if !self.audio_silent && !self.runtime_audio_initialized {
            let path = self.settings_file();
            let gas1 = gas1_io::load_or_default(&path).unwrap_or_else(|_| fmt_save::Gas1::with_defaults());
            crate::audio::apply_gas_settings(&gas1.settings);
            self.runtime_audio_initialized = true;
        }

        // ---- CONFIG：加载 `GAS1` 建编辑会话 ----
        if super::config::is_config_scene(&self.scene.name) && self.config.is_none() {
            use super::config::mapping;
            let path = self.settings_file();
            let gas1 = match gas1_io::load_or_default(&path) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("  [CONFIG] 读设置失败（用出厂默认）：{e}");
                    fmt_save::Gas1::with_defaults()
                }
            };
            if !self.audio_silent {
                crate::audio::apply_gas_settings(&gas1.settings);
                self.runtime_audio_initialized = true;
            }
            let mut preview = self.open_preview_audio();
            let voice_unavailable = !self.audio_silent && !preview.is_available();
            let restrictions = Restrictions {
                voice: super::config::scene_disables_voice(&self.scene.name) || voice_unavailable,
                restricted_items: super::config::scene_disables_restricted(&self.scene.name)
                    || self.config_origin == ConfigOrigin::InGame,
            };
            let session =
                ConfigSession::new_with(gas1.clone(), restrictions).with_path(path.clone());
            // 立刻把当前选中档位的按钮刷成 `%sl`（`docs/97` §3.3）。
            //
            // 不做这一步的后果：玩家一进设置界面看到所有档位都是常态贴图，
            // 不知道当前值是哪一档 —— 而那正是 `LockRatButton` 存在的唯一理由。
            let session = {
                // `sync_button_locks` 要 `&mut RatButtonManager`，会话本身只读。
                let s = session;
                s.sync_button_locks(&mut self.button_mgr);
                s
            };
            let known = super::config::variant_rat_names()
                .iter()
                .any(|r| r.eq_ignore_ascii_case(&self.scene.name));
            println!(
                "  [CONFIG] 设置档 {}（{} 个按钮锁定在 %sl；场景{}是 config.tbl 登记的四张变体之一；限制={restrictions:?}）",
                path.display(),
                session.locked_button_ids().len(),
                if known { "" } else { "不" }
            );
            // 互斥组（`docs/97` §3.3 的 8 组）：每组恰好一个档位被选中。
            //
            // 打出来有两个用处：一眼能核「进界面时高亮的到底是哪一档」，
            // 以及数据换了之后能立刻看出「某组一个都没选 / 选了两个」。
            println!(
                "  [CONFIG] 存档目录 {}；{} 个按钮映射 / {} 个互斥组",
                super::config::gas1_io::save_dir().display(),
                mapping::all().len(),
                mapping::GROUP_KEYS.len()
            );
            for (key, id) in session.selected_per_group() {
                let group = mapping::buttons_in_group(key);
                println!(
                    "  [CONFIG]   组 {key:?} → 选中 {id}（该组共 {} 个档位）",
                    group.len()
                );
            }
            println!(
                "  [CONFIG] 试听容器可用 = {}（不可用时所有试听都是空操作）",
                preview.is_available()
            );
            if !restrictions.voice
                && !mapping::VolumeRow::Bgm.is_muted(&session.editing().settings)
            {
                preview.play(super::config::preview::PreviewKind::Bgm {
                    gain: mapping::VolumeRow::Bgm.volume(&session.editing().settings),
                });
            } else if restrictions.voice
                && !mapping::VolumeRow::Bgm.is_muted(&session.editing().settings)
            {
                preview.play(super::config::preview::PreviewKind::Bgm {
                    gain: mapping::VolumeRow::Bgm.volume(&session.editing().settings),
                });
            }
            self.config = Some(session);
            self.config_preview = Some(preview);
        }

        // ---- ALBUM：`Album.tbl` + 状态机（跨场景保留）----
        if super::album::is_album_scene(&self.scene.name) {
            if self.album.is_none() {
                // 读 `Album.tbl` 要走 `Assets`（只读、流式），与 `saveload` /
                // `config` 的「不碰容器」不同 —— 这张表只在容器里。
                let loaded = match crate::assets_source::Assets::open_default() {
                    Ok(assets) => super::album::AlbumTable::load(&assets),
                    Err(e) => {
                        Err(super::album::AlbumTableError::Iidx(format!(
                            "资源入口不可用：{e}"
                        )))
                    }
                };
                match loaded {
                    Ok(table) => {
                        println!(
                            "  [ALBUM] Album.tbl：{} 个分类 / {} 个条目 / {} 首 BGM",
                            table.category_count(),
                            table.entry_count(),
                            table.track_count()
                        );
                        self.album = Some(AlbumState::new(table));
                    }
                    Err(e) => {
                        eprintln!("  [ALBUM] Album.tbl 读不到，鉴赏按钮降级为无响应：{e}");
                    }
                }
            }
            if self.album_bgm.is_none() {
                self.album_bgm = Some(self.open_album_bgm());
            }
        }

        // ---- SAVELOAD：扫描 11 槽 + 同步空槽禁用 / 最新槽锁定 ----
        if let Some(mode) = SaveLoadMode::from_scene_name(&self.scene.name) {
            let dir = self.save_directory();
            let table = SlotTable::scan_dir_with_summaries(&dir);
            println!(
                "  [SAVELOAD] {:?} 模式扫描 {}：{} 个非空槽",
                mode,
                dir.display(),
                table.occupied_count()
            );
            for problem in table.problems() {
                eprintln!("  [SAVELOAD] {problem}");
            }
            let (disabled, locked) = table.sync_button_states(mode, &mut self.button_mgr);
            println!(
                "  [SAVELOAD] 禁用空槽 {} 个 {:?}；最新槽锁定 {:?}",
                disabled.len(),
                disabled,
                locked
            );
            // 原版 `SAVELOAD::Init` 把 `[this+9]`（当前/默认槽）设成本次选出的槽：
            // SAVE = 第一个空槽（`sub_4152D0`）、LOAD = 最新槽（`sub_415320`），再对它
            // 调 `LockRatButton`。键盘游标必须从这个「当前槽」出发（不是永远从第 0 个按钮）。
            self.select_saveload_current_slot(locked);
            self.slots = Some(table);
            self.slot_text = None;
        }

        self.drop_foreign_submode_state();
        // 新场景的三层叠加要重新准备（`prepare_gpu` 的准入门）。
        self.gpu_prepared = false;
    }

    /// 丢掉**不属于当前界面类型**的子界面状态。
    ///
    /// # 为什么必须有这一步
    ///
    /// [`Self::adopt_scene`] 会把四个子界面的状态整体搬到新场景上（为了
    /// `ALBUM` 翻页保留 `AlbumState` / BGM、`SAVELOAD` 写盘后保留扫好的表）。
    /// 但换到**别的界面类型**时，那些状态就不再适用了：
    ///
    /// * `album_bar` / `album_zoom` 是**叠加层**，`sprites()` 会把它们画在
    ///   主场景之上 —— 留到标题画面上就是「标题菜单底下多出一条 BGM 栏」；
    /// * `config` 会话留着的话，标题菜单上某个恰好同号的按钮会改到 `GAS1`；
    /// * `slots` / `slot_text` 同理（一行存档文字飘在设置界面上）。
    ///
    /// 每一条都是「状态跨界面泄漏」，症状离原因很远（画面上多一层），
    /// 所以判据收在这**一处**，按场景名分派（与 `enter_submode` 的入口判据同源）。
    fn flush_stale_textures(&mut self, renderer: &mut Renderer) {
        for id in self.stale_textures.drain(..) {
            renderer.free_texture(id);
        }
    }

    fn collect_all_texture_ids(&self, out: &mut Vec<TextureId>) {
        self.scene.collect_texture_ids(out);
        if let Some(id) = self.movie.as_ref().and_then(|m| m.texture_id()) {
            out.push(id);
        }
        if let Some(bar) = &self.album_bar {
            bar.collect_texture_ids(out);
        }
        if let Some(zoom) = &self.album_zoom {
            zoom.collect_texture_ids(out);
        }
        if let Some(slot) = &self.slot_text {
            out.push(slot.texture);
        }
        if let Some(modal) = &self.modal {
            modal.collect_all_texture_ids(out);
        }
    }

    fn ensure_assets(&mut self) -> Option<std::sync::Arc<crate::assets_source::Assets>> {
        if let Some(a) = &self.cached_assets {
            return Some(std::sync::Arc::clone(a));
        }
        let opened = std::sync::Arc::new(crate::assets_source::Assets::open_default().ok()?);
        self.cached_assets = Some(std::sync::Arc::clone(&opened));
        Some(opened)
    }

    fn load_scene_cached(
        &mut self,
        name: &str,
        renderer: &mut Renderer,
    ) -> Result<LoadedScene, super::load::SceneError> {
        if let Some(assets) = self.ensure_assets() {
            super::load::load_scene_with_assets(name, &assets, renderer)
        } else {
            load_scene(name, renderer)
        }
    }

    fn drop_foreign_submode_state(&mut self) {
        if !super::album::is_album_scene(&self.scene.name) {
            if let Some(mut bgm) = self.album_bgm.take() {
                bgm.stop();
                println!("  [ALBUM] 离开鉴赏，BGM 已停");
            }
            self.album = None;
            if let Some(bar) = self.album_bar.take() {
                bar.collect_texture_ids(&mut self.stale_textures);
            }
            if let Some(zoom) = self.album_zoom.take() {
                zoom.collect_texture_ids(&mut self.stale_textures);
            }
        }
        if !super::config::is_config_scene(&self.scene.name) {
            if let Some(audio) = self.config_preview.take() {
                let counts = audio.counts();
                audio.request_stop_all();
                println!(
                    "  [CONFIG] 离开设置界面，停试听（请求 {} 次 / 起播 {} 次）",
                    counts.0, counts.1
                );
            }
            self.config = None;
        }
        if SaveLoadMode::from_scene_name(&self.scene.name).is_none() {
            self.slots = None;
            if let Some(slot) = self.slot_text.take() {
                self.stale_textures.push(slot.texture);
            }
        }
        if DialogKind::from_rat_name(&self.scene.name).is_none() {
            self.pending_dialog = None;
        }
    }

    /// 开一路设置试听（无容器 / 测试时静默降级）。
    fn open_preview_audio(&self) -> ConfigPreviewAudio {
        if self.audio_silent {
            return ConfigPreviewAudio::open_with(Err("设置试听：调用方要求静默".to_owned()));
        }
        ConfigPreviewAudio::open()
    }

    /// 开鉴赏 BGM 播放器（测试时静默降级）。
    fn open_album_bgm(&self) -> AlbumBgmPlayer {
        if self.audio_silent {
            return AlbumBgmPlayer::open_with(Err("鉴赏 BGM：调用方要求静默".to_owned()));
        }
        AlbumBgmPlayer::open()
    }

    /// **GPU 部分**的进场景准备：底部栏 `pxscr00.rat`、槽位文字层、放大图。
    ///
    /// 幂等：已经建好的不会重建（`rt-gfx` 的 `upload` 只增不减）。
    /// 由 `frame_sprites` 每帧调一次（场景名未变时是一次几句判断）。
    pub(super) fn prepare_gpu(&mut self, renderer: &mut Renderer) {
        self.flush_stale_textures(renderer);
        // 影片在屏：只有影片贴图需要上传/更新（标题 / 鉴赏的叠加层全部让位）。
        if let Some(movie) = self.movie.as_mut() {
            let _ = movie.sprites(renderer);
            return;
        }
        if self.gpu_prepared {
            return;
        }
        self.gpu_prepared = true;
        if super::album::is_album_scene(&self.scene.name) {
            self.prepare_album_bar(renderer);
            self.prepare_album_bgm_thumb(renderer);
            self.prepare_album_page_thumbs(renderer);
            self.prepare_album_zoom(renderer);
        }
        if SaveLoadMode::from_scene_name(&self.scene.name).is_some() && self.slot_text.is_none() {
            self.refresh_slot_text(renderer);
        }
    }

    /// 加载鉴赏底部栏 `pxscr00.rat`（+ 遮罩 `pxscr01.rat`）。
    ///
    /// 只在「选人页 / 角色页」需要：`pxscr00.rat` 就是那 6 个按钮（`195..=200`）
    /// 所在的图，`Album.tbl` 的 `BASE` 段把它与 `pxscr01.rat` 一起登记。
    fn prepare_album_bar(&mut self, renderer: &mut Renderer) {
        if self.album_bar.is_some() || !self.album_bar_needed() {
            return;
        }
        let base = match self.album.as_ref() {
            Some(a) => a.table().base_rat.clone(),
            None => return,
        };
        if base.is_empty() {
            return;
        }
        let scene = match load_scene(&base, renderer) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("  [ALBUM] 底部栏 {base} 加载失败（鉴赏仍可翻页，只是没有 BGM 栏）：{e}");
                return;
            }
        };
        // 遮罩 `pxscr01.rat`（`Album.tbl:BASE #1`）可选：没有它照样画底部栏。
        let mask_name = self
            .album
            .as_ref()
            .map(|a| a.table().mask_rat.clone())
            .unwrap_or_default();
        let mask = if mask_name.is_empty() {
            None
        } else {
            match load_scene(&mask_name, renderer) {
                Ok(s) => Some(s),
                Err(e) => {
                    println!("  [ALBUM] 遮罩 {mask_name} 跳过：{e}");
                    None
                }
            }
        };
        let (bgm_digits, page_digits) = match crate::assets_source::Assets::open_default() {
            Ok(assets) => {
                let d2 = (0..10)
                    .filter_map(|d| {
                        let name = format!("pxnum2{d}.t32");
                        super::load::load_t32_with_header(&assets, renderer, &name)
                            .map(|(tex, w, h, prio, _ox, _oy)| (tex, w, h, prio))
                    })
                    .collect();
                let d0 = (0..10)
                    .filter_map(|d| {
                        let name = format!("pxnum0{d}.t32");
                        super::load::load_t32_with_header(&assets, renderer, &name)
                            .map(|(tex, w, h, prio, _ox, _oy)| (tex, w, h, prio))
                    })
                    .collect();
                (d2, d0)
            }
            Err(_) => (Vec::new(), Vec::new()),
        };
        let bar = self.new_album_bar(scene, mask, bgm_digits, page_digits);
        println!(
            "  [ALBUM] 底部栏 {base}（{} 个按钮{}）",
            bar.buttons.num_buttons(),
            if bar.mask.is_some() {
                "，遮罩已叠"
            } else {
                ""
            }
        );
        self.album_bar = Some(bar);
    }

    /// 把「已加载的底部栏 + 可选遮罩」装成 [`AlbumBar`]（含它自己的时间轴与按钮态）。
    ///
    /// # 为什么抽成一处
    ///
    /// 真实加载路径（[`Self::prepare_album_bar`]）与 `#[cfg(test)]` 的
    /// [`Self::attach_album_bar_for_test`] 必须装出**同一份**时间轴与按钮状态 ——
    /// 各写一遍的话，测试钉住的就不是真实路径（`docs/01` 事故 7）。
    /// 曲号/页码/缩略图缓存由调用方填（真实路径要读容器，测试给空表）。
    fn new_album_bar(
        &self,
        scene: LoadedScene,
        mask: Option<LoadedScene>,
        bgm_digits: Vec<(TextureId, u32, u32, u32)>,
        page_digits: Vec<(TextureId, u32, u32, u32)>,
    ) -> AlbumBar {
        let mut buttons = RatButtonManager::from_rat_filtered(&scene.rat, |o| o.button_id >= 1);
        apply_visual_availability(&scene, &mut buttons);
        // `sub_40A6C0` + `sub_62093050`: 初始停止态 197(Stop) 禁用（`%sb`），
        // 196(Play/Pause) 在暂停态 `%sb`（`pxbtn01b.tan`）下仍可点击恢复播放。
        buttons.set_clickable_when_disabled(196, true);
        buttons.enable_button(197, false);
        // 底栏有自己的静止 tick 与退场终点（`pxscr00.rat`: 55 / 105）。
        // 它**不跟**主场景的 `rest_tick`：原版两层各是一个 `CGRatObj`。
        let rest_tick = rest_tick_for(&scene.name, &scene.rat, &scene.table);
        let (tick, playing) = if self.play_anims {
            (0, true)
        } else {
            (rest_tick, false)
        };
        AlbumBar {
            scene,
            buttons,
            mask,
            bgm_digits,
            bgm_thumbs: std::collections::BTreeMap::new(),
            tick,
            rest_tick,
            elapsed_secs: 0.0,
            playing,
            page_digits,
            page_thumbs: std::collections::BTreeMap::new(),
            bgm_fade_secs: 0.2,
            prev_bgm_index: None,
            bgm_revealed: !self.play_anims,
            bgm_reveal_secs: if self.play_anims { 0.0 } else { 0.2 },
            page_fade_secs: 0.2,
            prev_page_thumbs: Vec::new(),
            page_revealed: !self.play_anims,
            page_reveal_secs: if self.play_anims { 0.0 } else { 0.2 },
        }
    }

    /// 懒加载当前相册分类页的 6 格缩略图（`THUMB` 如 `pxt2_01.tbm`），按贴图名缓存。
    fn prepare_album_page_thumbs(&mut self, renderer: &mut Renderer) {
        let thumb_names: Vec<String> = match self.album.as_ref() {
            Some(album) => album
                .current_page_slots()
                .into_iter()
                .flatten()
                .map(|e| e.thumb.clone())
                .filter(|n| !n.is_empty())
                .collect(),
            None => return,
        };
        if thumb_names.is_empty() {
            return;
        }
        let Some(bar) = self.album_bar.as_mut() else {
            return;
        };
        let missing: Vec<String> = thumb_names
            .into_iter()
            .filter(|n| !bar.page_thumbs.contains_key(n))
            .collect();
        if missing.is_empty() {
            return;
        }
        if let Ok(assets) = crate::assets_source::Assets::open_default() {
            for name in missing {
                if let Some((tex, w, h, prio, _ox, _oy)) =
                    super::load::load_t32_with_header(&assets, renderer, &name)
                {
                    bar.page_thumbs.insert(name, (tex, w, h, prio));
                }
            }
        }
    }

    /// 懒加载当前 BGM 曲目的 `THUMB` 曲名贴图（如 `pxmn01.t32`），按贴图名缓存。
    fn prepare_album_bgm_thumb(&mut self, renderer: &mut Renderer) {
        let Some(thumb_name) = self
            .album
            .as_ref()
            .and_then(|a| a.current_track())
            .map(|t| t.thumb.clone())
        else {
            return;
        };
        if thumb_name.is_empty() {
            return;
        }
        let Some(bar) = self.album_bar.as_mut() else {
            return;
        };
        if bar.bgm_thumbs.contains_key(&thumb_name) {
            return;
        }
        if let Ok(assets) = crate::assets_source::Assets::open_default() {
            if let Some((tex, w, h, prio, ox, oy)) =
                super::load::load_t32_with_header(&assets, renderer, &thumb_name)
            {
                bar.bgm_thumbs.insert(thumb_name, (tex, ox, oy, w, h, prio));
            }
        }
    }

    /// 当前视图是否需要底部栏（放大看图时隐藏，`0x7400(4)`）。
    fn album_bar_needed(&self) -> bool {
        match self.album.as_ref() {
            Some(album) => album.bottom_bar_visible(),
            None => false,
        }
    }

    /// 放大看图的贴图：只在乎当前 `zoom_asset()` 对应的那一张，换图才重新 `upload`。
    fn prepare_album_zoom(&mut self, renderer: &mut Renderer) {
        let Some(album) = self.album.as_ref() else {
            return;
        };
        if !matches!(album.view(), AlbumView::CgZoom { .. }) {
            return;
        }
        let Some(entry) = album.zoom_entry() else {
            return;
        };
        let asset = entry.zoom_asset().to_owned();
        if asset.is_empty() {
            return;
        }
        if self.album_zoom.as_ref().is_some_and(|z| z.asset == asset) {
            return;
        }
        let prev = match self.album_zoom.take() {
            Some(z) if !z.fading_out && z.size.0 > 0 && z.size.1 > 0 => {
                if let Some((old_prev, _)) = z.prev {
                    renderer.free_texture(old_prev);
                }
                Some((z.texture, z.size))
            }
            Some(z) => {
                z.collect_texture_ids(&mut self.stale_textures);
                self.flush_stale_textures(renderer);
                None
            }
            None => None,
        };
        let fade_secs = if self.play_anims { 0.0 } else { 0.2 };
        let texture = load_texture(&asset, renderer);
        match texture {
            Some((texture, size)) => {
                println!("  [ALBUM] 放大看图 {asset}（{}x{}）", size.0, size.1);
                self.album_zoom = Some(AlbumZoom {
                    asset,
                    texture,
                    size,
                    fade_secs,
                    fading_out: false,
                    prev,
                });
            }
            None => {
                // 读不到不 panic：画面只是没有放大图，返回/点击仍能退出。
                eprintln!("  [ALBUM] 放大图 {asset} 读不到，保持缩略图页背景");
                self.album_zoom = Some(AlbumZoom {
                    asset,
                    texture: TextureId(u32::MAX),
                    size: (0, 0),
                    fade_secs: 0.2,
                    fading_out: false,
                    prev: None,
                });
            }
        }
    }

    /// 重画并上传槽位文字叠加层（`FillSlotText` 的移植）。
    ///
    /// 字库打不开时静默降级：`SlotTextLayer` **照样建**（`glyphs == 0`），
    /// 这样 `sprites()` 不需要为「有没有字体」分支 —— 与 `fmt-font` 的约定一致。
    /// **不碰 GPU** 的那一半：画 11 行字 + 把「空槽禁用 / 最新槽锁定」同步给按钮管理器。
    ///
    /// 抽出来的理由与 [`Self::adopt_scene`] 一样：`render_slots` 是纯软件光栅，
    /// 它整条路（字体 → 画布 → 字形数 → 按钮状态）都能在无 GPU 的环境里断言，
    /// 只有最后那次 `renderer.upload` 不能。
    pub(super) fn build_slot_overlay(&mut self) -> fmt_font::Canvas {
        let mut canvas = fmt_font::Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT);
        let Some(mode) = SaveLoadMode::from_scene_name(&self.scene.name) else {
            return canvas;
        };
        // 表还没扫过就现扫一遍（独立预览 `--scene pfscr00.rat` 的直接进场景路径
        // 会在 `enter_submode` 里扫好；这里兜的是测试手工造状态的路径）。
        if self.slots.is_none() {
            self.slots = Some(SlotTable::scan_dir_with_summaries(&self.save_directory()));
        }
        let table = self.slots.clone().unwrap_or_else(SlotTable::empty);
        if self.cached_font.is_none() {
            self.cached_font = open_system_font();
        }
        match self.cached_font.as_ref() {
            Some(font) => {
                let (drawn, disabled, locked) = saveload::render_slots(
                    &mut canvas,
                    font,
                    &table,
                    mode,
                    &mut self.button_mgr,
                    SLOT_TEXT_DIM_COLOR,
                    SLOT_TEXT_COLOR,
                );
                println!(
                    "  [SAVELOAD] 槽位文字：{drawn} 个字形；禁用空槽 {} / 锁定 {:?}",
                    disabled.len(),
                    locked
                );
                self.slot_glyphs = drawn;
            }
            None => {
                // 没有系统字体：画布留空，但**按钮状态照样要同步** ——
                // 否则读档模式的空槽还是能点（那是功能错误，不只是显示问题）。
                let (disabled, locked) = table.sync_button_states(mode, &mut self.button_mgr);
                println!(
                    "  [SAVELOAD] 系统字库不可用，槽位文字降级为空（禁用 {} / 锁定 {:?}）",
                    disabled.len(),
                    locked
                );
                self.slot_glyphs = 0;
            }
        }
        canvas
    }

    /// 画 + 上传槽位文字层（GPU 路径；`prepare_gpu` 每帧调一次，幂等）。
    fn refresh_slot_text(&mut self, renderer: &mut Renderer) {
        let canvas = self.build_slot_overlay();
        let surface = fmt_image::Surface {
            width: canvas.width,
            height: canvas.height,
            pixels: unpremultiply_alpha(canvas.pixels),
        };
        let texture = match self.slot_text.as_ref() {
            Some(layer) if renderer.update_texture(layer.texture, &surface) => layer.texture,
            _ => renderer.upload(&surface),
        };
        let (revealed, fade_secs) = match self.slot_text.as_ref() {
            Some(prev) => (prev.revealed, prev.fade_secs),
            // ★ docs/159：首次建层的 `(revealed, fade_secs)` 见
            //   [`initial_slot_text_state`]（`tick >= rest_tick` 之后才首次建层 =
            //   写盘后的原地重画，直接满不透明；入场期建层仍是 `(false, 0.0)`）。
            None => initial_slot_text_state(self.play_anims, self.tick, self.rest_tick),
        };
        println!(
            "  [SAVELOAD] 槽位文字层已上传（{} 个字形）",
            self.slot_glyphs
        );
        self.slot_text = Some(SlotTextLayer {
            texture,
            revealed,
            fade_secs,
        });
        self.slot_glyphs = 0;
    }

    /// 重扫 11 个存档槽（写盘之后调），并把空槽禁用 / 最新槽锁定重新同步。
    pub(super) fn rescan_slots(&mut self) {
        let Some(mode) = SaveLoadMode::from_scene_name(&self.scene.name) else {
            return;
        };
        let dir = self.save_directory();
        // ★ docs/151：这里必须和 `enter_submode` 一样用 `scan_dir_with_summaries`
        // （原来用 `scan_dir` 把 `SaveLoad.tbl:[SAVELOAD]` 的章节副标题丢了 → 存完档
        // 回到列表时 11 行全变成只剩「第 N 章」，摘要被抹掉，直到重新进界面）。
        let table = SlotTable::scan_dir_with_summaries(&dir);
        let (disabled, locked) = table.sync_button_states(mode, &mut self.button_mgr);
        println!(
            "  [SAVELOAD] 重扫 {}：{} 个非空槽；禁用 {:?}；锁定 {:?}",
            dir.display(),
            table.occupied_count(),
            disabled,
            locked
        );
        self.slots = Some(table);
        // 文字层下一帧重建（这里拿不到 `Renderer`）。
        self.slot_text = None;
        self.gpu_prepared = false;
    }

    pub(super) fn release_gpu(&mut self, renderer: &mut Renderer) {
        self.flush_stale_textures(renderer);
        let mut ids = Vec::new();
        self.collect_all_texture_ids(&mut ids);
        for id in ids {
            renderer.free_texture(id);
        }
    }

    pub(super) fn is_fading_out(&self) -> bool {
        self.fading_out
    }

    /// 入场动画是否还没播完 —— 原版此时按钮管理器被**禁用**（`SetEffect(1)`）。
    ///
    /// 判据与出处全在 [`super::anim::entrance_in_progress`]（含机器码：
    /// 禁用 `0x62094847 push 0` → `0x62094848 call 0x62092F60`；
    /// 解禁 `0x62094D11 push 1` → `0x62094D16 call 0x62092F60`，触发条件是
    /// `tick` 追平 `.rat` 头的 `fade_in`，即本移植的 `rest_tick`）。
    ///
    /// **不要**把它和 [`Self::is_fading_out`] 合并成一个模糊的 `busy`：
    /// 原版是两处不同的调用点 —— 入场在 `SetEffect(1)` 里禁、到 `fade_in` 才启
    /// （`0x62094D00..0x62094D44`），退场另走 `SetEffect(2)`（`0x620947B0` 分支）
    /// 再禁一次。合并之后「入场还没起来就放行退场门禁」这类错会被掩盖。
    pub(super) fn entrance_in_progress(&self) -> bool {
        super::anim::entrance_in_progress(self.play_anims, self.tick, self.rest_tick)
    }

    pub(super) fn in_modal(&self) -> bool {
        self.modal.is_some()
    }

    // -----------------------------------------------------------------
    /// 当前是否有全屏影片在屏（标题 LOGO / 鉴赏 Movie）。
    pub(super) fn movie_active(&self) -> bool {
        self.movie.is_some()
    }

    /// 测试 / 诊断：在屏影片的 `(movie.tbl id, PATH+文件名)`。
    pub(super) fn active_movie(&self) -> Option<(i64, &str)> {
        self.movie
            .as_ref()
            .map(|m| (m.movie_id(), m.entry()))
    }

    /// 开一部全屏影片（`movie.tbl` id）。失败只打印并回退到「没有影片」，不卡死。
    ///
    /// 原版三个调用方都传 `{type=9, sub=2, stage=1, 0x10000 | movie_id}`：
    /// * 标题 `LOGO_MOVIE`：`0x41A9F3`（`sub_41A970`）；
    /// * 鉴赏 Movie 条目：`0x407E6B`（`RequestScene(9, 2, 0x10000 | movie_id)`）；
    /// 高 16 位为 1 ⇒ `sub_412FC0` 把 `this+368` 置 1 ⇒ 允许 Esc（`sub_413400`）。
    pub(super) fn start_movie(&mut self, movie_id: i64, reason: &str) -> bool {
        let assets = self.ensure_assets();
        match super::movie::TitleMovie::open(movie_id, assets.as_deref(), true) {
            Ok(movie) => {
                println!(
                    "  [影片] {reason}：movie_id = {movie_id} → {}（全屏播放，Esc / 左键可跳过；原版 type 9 director）",
                    movie.entry()
                );
                self.movie = Some(movie);
                true
            }
            Err(e) => {
                println!(
                    "  [影片] {reason}：movie_id = {movie_id} 播不了（{e}）→ 按「没有影片」继续（不卡死）"
                );
                false
            }
        }
    }

    /// 测试钩子：按指定的 `skippable` 开影片（生产入口恒传 `true`：请求高 16 位 = 1）。
    ///
    /// 只用于钉住「`[this+0x170] == 0` 的影片：左键与 Esc 都不许跳过」——
    /// 与 `sub_413400` / `sub_413450` 的门一致。
    #[cfg(test)]
    pub(super) fn start_movie_with_skippable_for_test(
        &mut self,
        movie_id: i64,
        skippable: bool,
    ) -> bool {
        let assets = self.ensure_assets();
        match super::movie::TitleMovie::open(movie_id, assets.as_deref(), skippable) {
            Ok(movie) => {
                self.movie = Some(movie);
                true
            }
            Err(_) => false,
        }
    }

    /// 进入标题 director（首次启动 / `\Exit(4)`）时的 `LOGO_MOVIE`。
    ///
    /// 原版 `sub_41A470`：`req[3] == 0`（首进标题 / `\Exit(4)` 的 payload=0）⇒
    /// `this+28 |= 1` ⇒ 第一次 update `0x41A970` 写
    /// `{type=9, arg1=2, arg2=1, arg3=0x10000 | *(u16*)(this+40)}`。
    /// `*(u16*)(this+40)` = `title.tbl [TITLE] LOGO_MOVIE`（实测 0 → `gadat100.pak`）。
    ///
    /// `OP_MOVIE`（`this+0x2A`）只写不读（全二进制唯一引用 `0x41A66F` 是写），
    /// 所以本版原版**不播 OP_MOVIE**；这里读出只为记录/测试，不启动影片。
    ///
    /// 调用点只在「首进标题 / `\Exit(4)`」；从鉴赏 / 设置 / 读档返回标题
    /// （原版 `RequestScene(8,1,1)` / `sub_41AD20`，payload≠0）不调用它。
    pub(super) fn start_logo_movie(&mut self) -> bool {
        let Some(assets) = self.ensure_assets() else {
            println!("  [影片] LOGO_MOVIE：没有资源入口（Assets），按「没有影片」继续");
            return false;
        };
        let ids = match super::movie::read_title_movie_ids(&assets) {
            Ok(ids) => ids,
            Err(e) => {
                println!("  [影片] LOGO_MOVIE：读 title.tbl 失败（{e}），按「没有影片」继续");
                return false;
            }
        };
        println!(
            "  [影片] 标题 director：LOGO_MOVIE = {}（0x41A9F3 使用），OP_MOVIE = {}（this+0x2A，无读者，不播）",
            ids.logo_movie, ids.op_movie
        );
        if ids.logo_movie < 0 {
            println!("  [影片] LOGO_MOVIE = {}（非法序号）→ 不播，直接显示标题", ids.logo_movie);
            return false;
        }
        self.start_movie(ids.logo_movie, "标题 LOGO_MOVIE")
    }

    /// 影片结束（播完 / 解码失败 / Esc 或左键跳过）→ 丢掉影片，贴图句柄挪进 `stale_textures`。
    /// 返回是否刚刚收掉一部影片。
    fn retire_movie_if_finished(&mut self) -> bool {
        let finished = self
            .movie
            .as_ref()
            .is_some_and(|m| m.is_finished());
        if !finished {
            return false;
        }
        if let Some(mut movie) = self.movie.take() {
            if let Some(err) = movie.decode_error() {
                println!(
                    "  [影片] 播放中止（{err}），movie_id = {} → 回到原界面（不卡死）",
                    movie.movie_id()
                );
            } else if movie.skip_requested() {
                println!(
                    "  [影片] 跳过（原版 sub_413400 / sub_413450）：movie_id = {}",
                    movie.movie_id()
                );
            } else {
                println!(
                    "  [影片] 播完：movie_id = {}（{} 帧）→ 回到原界面",
                    movie.movie_id(),
                    movie.current_index() + 1
                );
            }
            self.stale_textures.extend(movie.drain_textures());
        }
        true
    }

    /// 影片在屏时的输入路由（原版 `type 9` director 独占）。
    ///
    /// | 输入 | 原版（vtable `0x4D3F24`，docs/113/124） | 这里 |
    /// |---|---|---|
    /// | `Cancel`（Esc = VK 27） | `vtable[13]` OnKeyDown `0x413400`：`a2 == 27` 且 `[this+0x170] != 0` → `CDShow::Abort` + `Pause(0)` + 状态 5 | `skippable()` → `request_skip()` |
    /// | `Click`（左键） | `vtable[16]` OnLButtonDown `0x413450`：**同一个** `[this+0x170] != 0` 门 → 同一套 `Abort` + `Pause(0)` + 状态 5（docs/124 更正 docs/113 的「不看 [+0x170]」） | `skippable()` → `request_skip()` |
    /// | `SkipHeld`（Ctrl） | 两个回调都不认 Ctrl，不加速 | 只记账打印，不跳过 |
    /// | 其余输入 | 空桩 / 不认 | 全部吞掉（不穿透到底下的标题 / 鉴赏按钮） |
    ///
    /// `this+0x170` = `HIWORD(req[3]) != 0`（`sub_412FC0` @ `0x412FE5..0x412FF1`）；
    /// 标题 LOGO / 鉴赏 Movie 都传 `0x10000 | id` ⇒ `skippable() == true`。
    ///
    /// 返回 `true` = 这一下把影片收掉了（调用方负责 `prepare_gpu(renderer)` 同步贴图）。
    pub(super) fn handle_movie_input(&mut self, event: InputEvent) -> bool {
        if self.movie.is_none() {
            return false;
        }
        match event {
            InputEvent::Cancel => {
                let skippable = self.movie.as_ref().is_some_and(|m| m.skippable());
                if skippable {
                    if let Some(movie) = self.movie.as_mut() {
                        println!(
                            "  [影片] Esc → 跳过（原版 vtable[13] OnKeyDown sub_413400：VK_ESCAPE=27 且 [+0x170]!=0）"
                        );
                        movie.request_skip();
                    }
                }
            }
            InputEvent::Click { .. } => {
                let skippable = self.movie.as_ref().is_some_and(|m| m.skippable());
                if skippable {
                    if let Some(movie) = self.movie.as_mut() {
                        println!(
                            "  [影片] 左键 → 跳过（原版 vtable[16] OnLButtonDown sub_413450，同 Esc 的 skippable 门 [+0x170]）"
                        );
                        movie.request_skip();
                    }
                }
            }
            InputEvent::SkipHeld(held) => {
                println!(
                    "  [影片] Ctrl {}：原版影片不认 Ctrl，不加速",
                    if held { "按住" } else { "松开" }
                );
            }
            _ => {}
        }
        self.retire_movie_if_finished()
    }

    /// 测试钩子：走 `apply_album_action(AlbumAction::PlayMovie { .. })`（原版 Album 的
    /// `0x407E6B` `RequestScene(9, 2, 0x10000 | movie_id)` 分支）。
    /// 真实点击路径 `on_album_button → album.on_button → apply_album_action` 落到同一方法。
    #[cfg(test)]
    pub(super) fn play_album_movie_for_test(&mut self, movie_id: u32, label: &str) -> bool {
        let Some(mut album) = self.album.take() else {
            return false;
        };
        let keep = self.apply_album_action(
            &mut album,
            AlbumAction::PlayMovie {
                movie_id,
                label: label.to_owned(),
            },
        );
        if keep {
            self.album = Some(album);
        }
        keep
    }

    /// 读档成功的数据包（宿主读一次就清位，与 [`Self::take_exit_request`] 同形）。
    pub(super) fn take_loaded_save(&mut self) -> Option<saveload::LoadedSaveGame> {
        self.loaded_save.take()
    }

    /// 当前挂着的确认弹窗（诊断 / 测试用：它们是**语义**，不是实现细节）。
    #[cfg(test)]
    pub(super) fn pending_dialog(&self) -> Option<&PendingDialog> {
        self.pending_dialog.as_ref()
    }

    /// 当前 `CONFIG` 会话（测试用）。
    #[cfg(test)]
    pub(super) fn config_session(&self) -> Option<&ConfigSession> {
        self.config.as_ref()
    }

    /// 当前鉴赏状态机（测试用）。
    #[cfg(test)]
    pub(super) fn album_state(&self) -> Option<&AlbumState> {
        self.album.as_ref()
    }

    /// 11 个存档槽（测试用）。
    #[cfg(test)]
    pub(super) fn slot_table(&self) -> Option<&SlotTable> {
        self.slots.as_ref()
    }

    /// 鉴赏 BGM 播放器的（起播数, 停止数），诊断用。
    #[cfg(test)]
    pub(super) fn album_bgm_counts(&self) -> Option<(u64, u64)> {
        self.album_bgm.as_ref().map(|p| p.counts())
    }

    /// 设置试听的（请求数, 起播数），诊断用。
    #[cfg(test)]
    pub(super) fn config_preview_counts(&self) -> Option<(u64, u64)> {
        self.config_preview.as_ref().map(|a| a.counts())
    }

    /// 某个按钮当前是否处于 `%sl`（锁定）态（测试 / 诊断用）。
    #[cfg(test)]
    pub(super) fn button_locked(&self, button_id: i32) -> bool {
        self.button_mgr.button(button_id).is_some_and(|e| e.locked)
    }

    /// 某个按钮当前是否可用（`false` = `%sb` 禁用）（测试 / 诊断用）。
    #[cfg(test)]
    pub(super) fn button_enabled(&self, button_id: i32) -> bool {
        self.button_mgr.button(button_id).is_some_and(|e| e.enabled)
    }

    /// 上一次 `build_slot_overlay` 画上去的字形数（0 = 没有字体，静默降级）。
    #[cfg(test)]
    pub(super) fn slot_glyphs(&self) -> usize {
        self.slot_glyphs
    }

    /// 播悬停音效（`se_id = 0` → `ses_0001.wav`）。
    ///
    /// 依据 `docs/97` §2.2：`SetFocus`（`0x62093A70`）在 `flags & 0x1000` 时
    /// `PostMessageA(hwnd, 0x484A, 0, 0)` → `PlaySysSE(0)`。
    fn play_hover_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.play_hover();
        }
    }

    /// 播确认音效（`se_id = 1` → `ses_0003.wav`）。
    fn play_confirm_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.play_confirm();
        }
    }

    /// 播取消音效（`se_id = 2` → `ses_0002.wav`）。
    fn play_cancel_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.play_cancel();
        }
    }

    /// 按按钮提交时的 `notify_flags` 决定该播哪个音效。
    ///
    /// 判据只有一处（[`ButtonCommit::click_sound_index`]，对应 `0x62093D15` /
    /// `0x404AC6`），这里只是把 `Option<u8>` 翻成哪个播放方法：
    /// `Some(1)` → 确认（`ses_0003.wav`），`Some(2)` → 取消（`ses_0002.wav`）。
    fn play_commit_sfx(&mut self, notify_flags: u32) {
        match click_sound_index(notify_flags) {
            Some(1) => self.play_confirm_sfx(),
            Some(2) => self.play_cancel_sfx(),
            _ => {}
        }
    }

    /// 悬停焦点变化 → 按需播悬停音效。
    ///
    /// 两道判据，缺一不可：
    /// 1. **焦点真的新落到某个按钮上**（[`FocusChange::entered`]）——
    ///    `KillFocus` 不发 `0x484A`（`docs/97` §1.3(1)）；
    /// 2. 那个按钮的 `notify_flags & 0x1000`（`test ah, 0x10` @ `0x62093AAF`）。
    ///
    /// 第 2 条不能省：「悬停就响」会让不带 `0x1000` 的按钮也出声，而那正是
    /// `bit4/5/6`（`0x1000`/`0x2000`/`0x4000`）这套通知位存在的理由。
    fn handle_focus_change(&mut self, change: FocusChange) {
        let Some(button_id) = change.entered() else {
            return;
        };
        let notify_flags = self
            .button_mgr
            .button(button_id)
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        if notify_flags & NOTIFY_HOVER_SOUND != 0 {
            self.play_hover_sfx();
        }
    }

    fn handle_focus_change_for_mgr(&mut self, mgr: &RatButtonManager, change: FocusChange) {
        let Some(button_id) = change.entered() else {
            return;
        };
        let notify_flags = mgr
            .button(button_id)
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        if notify_flags & NOTIFY_HOVER_SOUND != 0 {
            self.play_hover_sfx();
        }
    }

    /// 按墙钟重采一次 tick：**单调不减**、到 `rest_tick` 封顶。
    ///
    /// # 为什么必须单调不减（这条是实测踩出来的）
    ///
    /// 最早的写法是 `tick = 已过毫秒 / 每帧毫秒`。后果是：窗口刚开 5ms 时来一个
    /// 输入事件（鼠标移动、聚焦产生的按键都算），算出来 `tick = 0`，
    /// 于是**画面从「五按钮全不透明」倒退回「只有底图」** —— 五个按钮凭空消失，
    /// 看起来和「解析少对象」一模一样。这不是假想：验收时就撞上了，
    /// 两次截同一进程，一张有按钮一张没有。
    ///
    /// 所以现在用 `max(当前 tick, 墙钟算出的 tick)`：时间只会往前走。
    /// 即便输入事件在开窗瞬间密集到达，画面也不会退回淡入前。
    ///
    /// # 这条路径现在只用于「没有 on_frame」的兜底
    ///
    /// 逐帧推进已经交给 [`Self::advance_by`]（由 `rt-gfx` 的 `on_frame` 驱动，
    /// 见模块文档）。这里保留是因为输入事件仍会调它 —— 两者取 `max`，
    /// 谁算出来更靠后就用谁，永不倒退。
    #[allow(dead_code)]
    pub(super) fn resample_tick(&mut self) {
        if !self.playing || self.fading_out {
            return;
        }
        let Some(start) = self.started else {
            return;
        };
        // fps 为 0 的畸形数据：按 60fps 兜底，不除零
        let ms_per_frame = self.scene.rat.millis_per_frame().unwrap_or(16).max(1);
        let ticks = start.elapsed().as_millis() / u128::from(ms_per_frame);
        let ticks = u32::try_from(ticks).unwrap_or(u32::MAX);
        // 单调：只增不减，绝不因为「此刻算出来更小」而把画面倒退回淡入前
        self.tick = self.tick.max(ticks.min(self.rest_tick));
    }

    /// 按**帧间隔**推进时间轴，由 `rt-gfx` 的 `on_frame` 每帧调用一次。
    ///
    /// `dt` 是距上一帧的秒数，已由 `rt-gfx` 处理过首帧初值与 stall 截断
    /// （见 `rt_gfx::FIRST_FRAME_DT` / `rt_gfx::MAX_FRAME_DT`），这里直接用。
    ///
    /// # 为什么要用浮点累加而不是「已过墙钟 / 每帧毫秒」
    ///
    /// `.rat` 的 `fps` 字段实测恒为 60，但 `dt` 不是精确的 1/60 ——
    /// 它来自墙钟差值，会有抖动。若拿 `已过毫秒` 直接整除，会在帧边界上
    /// 偶尔多算或少算一 tick，淡入看起来会「顿」一下。
    /// 累加浮点、只在取整时落到 tick 上，时间轴就平滑。
    ///
    /// 单调不减同样保留：`dt` 恒为正，但浮点误差理论上可能让
    /// `ticks` 算出比当前更小的值，`max` 挡住。
    pub(super) fn advance_by(&mut self, dt: f32) {
        // 影片在屏（原版 `type 9` director 在栈顶）：标题 / 鉴赏的时间轴整帧冻结，
        // 只推进影片自己的时间轴（`MoviePlayer::tick` 按 dt 累加、按 fps 取整）。
        if self.movie.is_some() {
            let dt_ms = (dt.max(0.0) * 1000.0).round() as u32;
            if let Some(movie) = self.movie.as_mut() {
                movie.tick(dt_ms);
            }
            // 播完 / 解码失败 / 跳过 ⇒ 下一拍（或本拍）回到原界面。
            self.retire_movie_if_finished();
            return;
        }
        if let Some(modal) = self.modal.as_mut() {
            modal.advance_by(dt);
        }
        // `CGRatObj::Update` (`0x62094A10`): `this[41]` (`loop_tick`) 永远按 `1000/fps`
        // 在 `0..frame` 取模循环，供 `state & 0x08` 对象使用（如 `pfbase.tbm`）。
        let frame_count = self.scene.rat.frame.max(1);
        let ms_per_frame = self.scene.rat.millis_per_frame().unwrap_or(16).max(1);
        self.loop_secs += dt.max(0.0);
        let loop_steps = (self.loop_secs * 1000.0) / ms_per_frame as f32;
        if loop_steps.is_finite() && loop_steps >= 0.0 {
            self.loop_tick = (loop_steps as u32) % frame_count;
        }
        let dt_ms = (dt.max(0.0) * 1000.0).round() as u32;
        self.scene.advance_tan_anims(dt_ms);
        if let Some(layer) = self.slot_text.as_mut() {
            if self.fading_out {
                layer.fade_secs = (layer.fade_secs - dt.max(0.0) * 3.0).max(0.0);
            } else {
                if !layer.revealed && self.tick >= self.rest_tick {
                    layer.revealed = true;
                    layer.fade_secs = 0.0;
                }
                if layer.revealed {
                    layer.fade_secs = (layer.fade_secs + dt.max(0.0)).min(0.3);
                }
            }
        }
        if let Some(mut zoom) = self.album_zoom.take() {
            zoom.fade_secs = (zoom.fade_secs + dt.max(0.0)).min(0.2);
            if zoom.fading_out && zoom.fade_secs >= 0.2 {
                zoom.collect_texture_ids(&mut self.stale_textures);
            } else {
                if zoom.fade_secs >= 0.2 {
                    if let Some((prev_id, _)) = zoom.prev.take() {
                        if prev_id != TextureId(u32::MAX) {
                            self.stale_textures.push(prev_id);
                        }
                    }
                }
                self.album_zoom = Some(zoom);
            }
        }
        // 「这一跳是离开鉴赏」要在借 `album_bar` 之前算好：`album_exit_in_progress`
        // 借的是整个 `self`，和 `self.album_bar.as_mut()` 的借用不能共存。
        let album_exit = self.fading_out && self.album_exit_in_progress();
        if let Some(bar) = self.album_bar.as_mut() {
            bar.bgm_fade_secs = (bar.bgm_fade_secs + dt.max(0.0)).min(0.2);
            if bar.bgm_fade_secs >= 0.2 {
                bar.prev_bgm_index = None;
            }
            bar.page_fade_secs = (bar.page_fade_secs + dt.max(0.0)).min(0.2);
            if bar.page_fade_secs >= 0.2 {
                bar.prev_page_thumbs.clear();
            }
            if self.fading_out {
                // BGM 曲名/曲号也是界面外壳：只有「离开鉴赏」才跟着退场，
                // 页内换图／换分类时它必须留在底栏上（`sub_409A50` 的 200ms
                // 淡出只在整层退场时发生）。判据与底栏、遮罩**同一条**。
                if album_exit {
                    bar.bgm_reveal_secs = (bar.bgm_reveal_secs - dt.max(0.0)).max(0.0);
                }
                bar.page_reveal_secs = (bar.page_reveal_secs - dt.max(0.0)).max(0.0);
            } else {
                if !bar.bgm_revealed && bar.tick >= bar.rest_tick {
                    bar.bgm_revealed = true;
                    bar.bgm_reveal_secs = 0.0;
                }
                if bar.bgm_revealed {
                    bar.bgm_reveal_secs = (bar.bgm_reveal_secs + dt.max(0.0)).min(0.2);
                }
                if !bar.page_revealed && self.tick >= self.rest_tick {
                    bar.page_revealed = true;
                    bar.page_reveal_secs = 0.0;
                }
                if bar.page_revealed {
                    bar.page_reveal_secs = (bar.page_reveal_secs + dt.max(0.0)).min(0.2);
                }
            }
            bar.scene.advance_tan_anims(dt_ms);
            if album_exit {
                // 底栏自己也有一份 `fade_out`（`pxscr00.rat` = 105），按
                // `SetEffect(2)` 的语义播到它为止 —— 与 [`Self::exit_fade_tick`]
                // 是同一份数据的两个读者，不是两个判据。
                let bar_fade_out = layer_fade_out_tick(&bar.scene.rat, bar.rest_tick);
                let ms_per_frame = bar.scene.rat.millis_per_frame().unwrap_or(16).max(1);
                bar.elapsed_secs += dt.max(0.0);
                let ticks = (bar.elapsed_secs * 1000.0) / ms_per_frame as f32;
                let ticks = if ticks.is_finite() && ticks > 0.0 {
                    u32::try_from(ticks as u64).unwrap_or(u32::MAX)
                } else {
                    0
                };
                bar.tick = bar.tick.max(ticks.min(bar_fade_out));
                bar.playing = bar.tick < bar_fade_out;
            } else if bar.playing {
                let ms_per_frame = bar.scene.rat.millis_per_frame().unwrap_or(16).max(1);
                bar.elapsed_secs += dt.max(0.0);
                let ticks = (bar.elapsed_secs * 1000.0) / ms_per_frame as f32;
                let ticks = if ticks.is_finite() && ticks > 0.0 {
                    u32::try_from(ticks as u64).unwrap_or(u32::MAX)
                } else {
                    0
                };
                bar.tick = bar.tick.max(ticks.min(bar.rest_tick));
                if bar.tick >= bar.rest_tick {
                    bar.playing = false;
                }
            }
        }
        if !self.playing {
            return;
        }
        self.elapsed_secs += dt.max(0.0);
        let ticks = (self.elapsed_secs * 1000.0) / ms_per_frame as f32;
        // 负值（理论上不会）与超大值都挡住
        let ticks = if ticks.is_finite() && ticks > 0.0 {
            u32::try_from(ticks as u64).unwrap_or(u32::MAX)
        } else {
            0
        };
        // 退场时的时间轴上限 = 界面切换点（所有联动层里最大的 `fade_out`）：
        // 遮罩 `pxscr01` 与主场景共用这条时间轴（见 [`Self::sprites`]），
        // 只放到主场景自己的 70 会让它停在 27% 的黑度上。
        let cap = if self.fading_out {
            self.exit_fade_tick()
        } else {
            self.rest_tick
        };
        self.tick = self.tick.max(ticks.min(cap));
        if !self.fading_out && self.tick >= self.rest_tick {
            self.playing = false;
        }
    }

    /// 这一帧要画的精灵列表（`on_frame` 与 `on_ready` 共用同一条路径）。
    ///
    /// 先处理排队的换场，**再**推进时间轴：换场那一帧不该同时吃掉一个 `dt`，
    /// 否则新场景一出现就已经走了 1/60 秒（淡入会「跳」一下）。
    pub(super) fn frame_sprites(&mut self, dt: f32, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        // 影片在屏：不处理下面的 pending（原版影片 director 在栈顶，底下不取指），
        // 只推影片、上传影片贴图、只画影片。
        if self.movie.is_some() {
            self.advance_by(dt);
            self.prepare_gpu(renderer);
            return self.sprites();
        }
        match self.apply_pending(renderer) {
            PendingResult::Switched => return self.sprites_after_jump(),
            PendingResult::Freed => return Vec::new(),
            PendingResult::Nothing => {}
        }
        self.advance_by(dt);
        // GPU 侧的懒加载（底部栏 / 槽位文字层 / 放大图）。
        // 幂等，而且场景没变时只是几次判断 —— 它必须在这里而不是在
        // `handle` 里，因为后者是“有输入才跑”。
        self.prepare_gpu(renderer);
        self.sprites()
    }

    /// 把当前这一帧算成 `SpriteDraw` 列表。
    ///
    /// 顺序即 [`plan_frame`] 给的顺序（= 对象数组顺序），后者盖前者。
    /// `alpha == 0` 与面积为 0 的四边形由 `visible_quads()` 过滤掉 ——
    /// 它们仍留在 `plan.quads` 里，调试打印时能看到「有这个对象但这一帧不画」。
    ///
    /// # 按钮四态贴图（第 1 层 A）
    ///
    /// 按钮对象的贴图**不再固定是 `.rat` 里那个名字**：先问
    /// [`RatButtonManager::visual_for`]（`Blocked > Locked > Focus > Normal`），
    /// 再取对应的 `%sf` / `%sl` / `%sb` 变体。变体在容器里不存在时**回退常态** ——
    /// 这不是「兜底代码」，而是原版行为：`OpenGObj` 找不到就把该态降级
    /// （`docs/97` §1.2 的三次 `test eax, eax / je` 跳过分支）。
    pub(super) fn sprites(&self) -> Vec<SpriteDraw> {
        // 影片在屏：全屏只有影片（原版 `type 9` 用 `CDShow` 的独立覆盖层；标题/鉴赏
        // 的 rat 全部让位；贴图由 `prepare_gpu` 上传）。指针由宿主最后压上。
        if let Some(movie) = self.movie.as_ref() {
            return movie.quads();
        }
        // Iks2DGrp `CGMan` 绘制规则（`sub_6208BC20` + `sub_6208DA00`）：
        // 每个可视对象按其头部 `0x08` 处的 `priority` **升序**绘制（无头部时回退 `rat.priority`），
        // 同 priority 按对象/场景加入顺序绘制。
        // 实测 `pfscr00.rat`：`pfbase`(0xD000) → `pfwin`(0xD080) → `pffbt`(0xD100) → `pfttl0` 读档(0xD110) → `pfbtn01` 关闭(0xD120)。
        let mut items: Vec<(u32, usize, SpriteDraw)> = Vec::with_capacity(64);
        let saveload_selected = self.saveload_selected_slot_button();
        push_scene_sprites(
            &mut items,
            &self.scene,
            &self.button_mgr,
            self.tick,
            self.loop_tick,
            saveload_selected,
        );

        if self.album_bar_visible() {
            if let Some(bar) = self.album_bar.as_ref() {
                push_scene_sprites(&mut items, &bar.scene, &bar.buttons, bar.tick, bar.tick, None);
                if let Some(album) = self.album.as_ref() {
                    if matches!(album.view(), AlbumView::Category { .. }) {
                        let main_plan = plan_frame_dual(
                            &self.scene.rat,
                            self.tick,
                            self.loop_tick,
                            &self.scene.table,
                        );
                        let page_reveal_alpha = if bar.page_revealed {
                            ((bar.page_reveal_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8
                        } else {
                            0
                        };
                        let page_in = if bar.prev_page_thumbs.is_empty() {
                            page_reveal_alpha
                        } else {
                            let cross =
                                ((bar.page_fade_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                            ((u16::from(cross) * u16::from(page_reveal_alpha)) / 255) as u8
                        };
                        let page_out = ((u16::from(255u8.saturating_sub(
                            ((bar.page_fade_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8,
                        )) * u16::from(page_reveal_alpha))
                            / 255) as u8;
                        let mut push_thumb_slot = |slot_idx: usize, thumb_name: &str, mul_alpha: u8| {
                            if mul_alpha == 0 {
                                return;
                            }
                            let Some(&(tex, tw, th, prio)) = bar.page_thumbs.get(thumb_name) else {
                                return;
                            };
                            let target_bid = 186 + slot_idx as i32;
                            if let Some(q) = main_plan.visible_quads().find(|q| {
                                self.scene
                                    .rat
                                    .objects()
                                    .get(q.source_object)
                                    .is_some_and(|o| o.button_id == target_bid)
                            }) {
                                let sx = q.dest.w as f32 / 166.0;
                                let sy = q.dest.h as f32 / 122.0;
                                let dw = tw as f32 * sx;
                                let dh = th as f32 * sy;
                                let dx = q.dest.x as f32 + (q.dest.w as f32 - dw) * 0.5;
                                let dy = q.dest.y as f32 + (q.dest.h as f32 - dh) * 0.5;
                                let a = ((u16::from(q.alpha) * u16::from(mul_alpha)) / 255) as u8;
                                let seq = items.len();
                                items.push((
                                    prio,
                                    seq,
                                    SpriteDraw {
                                        size: Some((dw, dh)),
                                        ..SpriteDraw::new(tex, dx, dy).with_alpha(a)
                                    },
                                ));
                            }
                        };
                        for &(slot_idx, ref thumb) in &bar.prev_page_thumbs {
                            push_thumb_slot(slot_idx, thumb, page_out);
                        }
                        let slots = album.current_page_slots();
                        for (slot_idx, maybe_entry) in slots.iter().enumerate() {
                            if let Some(entry) = maybe_entry {
                                push_thumb_slot(slot_idx, &entry.thumb, page_in);
                            }
                        }
                        if bar.page_digits.len() == 10 && page_reveal_alpha > 0 {
                            let total = album
                                .current_category()
                                .map(|c| c.entries.len())
                                .unwrap_or(0);
                            let page_num = album.page() + 1;
                            let mut push_num = |val: usize, right_x: f32, y: f32| {
                                let s = val.to_string();
                                let mut x = right_x - (s.len() as f32) * 16.0;
                                for ch in s.bytes() {
                                    if let Some(d) = (ch as usize).checked_sub(b'0' as usize) {
                                        if let Some(&(tex, w, h, prio)) = bar.page_digits.get(d) {
                                            let seq = items.len();
                                            items.push((
                                                prio,
                                                seq,
                                                SpriteDraw {
                                                    size: Some((w as f32, h as f32)),
                                                    ..SpriteDraw::new(tex, x, y)
                                                        .with_alpha(page_reveal_alpha)
                                                },
                                            ));
                                        }
                                    }
                                    x += 16.0;
                                }
                            };
                            push_num(total, 134.0, 336.0);
                            push_num(page_num, 386.0, 336.0);
                        }
                    }
                    let bgm_reveal_alpha = if bar.bgm_revealed {
                        ((bar.bgm_reveal_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8
                    } else {
                        0
                    };
                    let bgm_in = if bar.prev_bgm_index.is_some() {
                        let cross =
                            ((bar.bgm_fade_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8;
                        ((u16::from(cross) * u16::from(bgm_reveal_alpha)) / 255) as u8
                    } else {
                        bgm_reveal_alpha
                    };
                    let bgm_out = ((u16::from(255u8.saturating_sub(
                        ((bar.bgm_fade_secs / 0.2).clamp(0.0, 1.0) * 255.0).round() as u8,
                    )) * u16::from(bgm_reveal_alpha))
                        / 255) as u8;
                    let mut push_bgm_visual = |idx: usize, alpha: u8, draw_digits: bool| {
                        if alpha == 0 {
                            return;
                        }
                        // `sub_409A50` (`0x409A50`): 曲名与曲号统一设优先级 `0xFFFF`，保证盖在底栏与遮罩之上。
                        const BGM_TEXT_PRIO: u32 = 0xFFFF;
                        if let Some(track) = album.track(idx) {
                            if let Some(&(tex, x, y, w, h, _prio)) = bar.bgm_thumbs.get(&track.thumb) {
                                let seq = items.len();
                                items.push((
                                    BGM_TEXT_PRIO,
                                    seq,
                                    SpriteDraw {
                                        size: Some((w as f32, h as f32)),
                                        ..SpriteDraw::new(tex, x as f32, y as f32).with_alpha(alpha)
                                    },
                                ));
                            }
                        }
                        if draw_digits && bar.bgm_digits.len() == 10 {
                            let num = idx + 1;
                            if num >= 10 {
                                let (t_tex, tw, th, _tprio) = bar.bgm_digits[(num / 10) % 10];
                                let (o_tex, ow, oh, _oprio) = bar.bgm_digits[num % 10];
                                let seq1 = items.len();
                                items.push((
                                    BGM_TEXT_PRIO,
                                    seq1,
                                    SpriteDraw {
                                        size: Some((tw as f32, th as f32)),
                                        ..SpriteDraw::new(t_tex, 36.0, 392.0).with_alpha(alpha)
                                    },
                                ));
                                let seq2 = items.len();
                                items.push((
                                    BGM_TEXT_PRIO,
                                    seq2,
                                    SpriteDraw {
                                        size: Some((ow as f32, oh as f32)),
                                        ..SpriteDraw::new(o_tex, 50.0, 392.0).with_alpha(alpha)
                                    },
                                ));
                            } else {
                                let (tex, w, h, _prio) = bar.bgm_digits[num];
                                let seq = items.len();
                                items.push((
                                    BGM_TEXT_PRIO,
                                    seq,
                                    SpriteDraw {
                                        size: Some((w as f32, h as f32)),
                                        ..SpriteDraw::new(tex, 43.0, 392.0).with_alpha(alpha)
                                    },
                                ));
                            }
                        }
                    };
                    if let Some(prev_idx) = bar.prev_bgm_index {
                        let same_digits = ((prev_idx + 1) >= 10) == ((album.bgm_index() + 1) >= 10);
                        push_bgm_visual(prev_idx, bgm_out, same_digits);
                    }
                    push_bgm_visual(album.bgm_index(), bgm_in, true);
                }
                if let Some(mask) = bar.mask.as_ref() {
                    let idle_mask_mgr = RatButtonManager::from_rat_filtered(&mask.rat, |_| false);
                    // 遮罩**没有自己的时间轴**：它与主场景共用 `self.tick`
                    // （原版由同一个 `CGRatObj::Update` 推进两层，见 `docs/98` §3）。
                    // 它的退场终点 `fade_out` = 105 由 [`Self::exit_fade_tick`]
                    // 算进界面切换点 —— 所以这里拿到的 tick 会一直走到 105，
                    // `pxeff00.prm` 的 α 才会在切场那帧到 255（全黑）。
                    push_scene_sprites(&mut items, mask, &idle_mask_mgr, self.tick, self.loop_tick, None);
                }
            }
        }

        items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut out: Vec<SpriteDraw> = items.into_iter().map(|(_, _, s)| s).collect();
        self.push_overlays(&mut out);
        if let Some(modal) = self.modal.as_ref() {
            out.extend(modal.sprites());
        }
        out
    }

    // -----------------------------------------------------------------
    // Layer 2 的叠加层（都在 .rat 场景之上）
    // -----------------------------------------------------------------

    /// 把子界面的非 `.rat` 叠加层压在 `.rat` 图层之上（放大看图 / 存档槽文字）。
    fn push_overlays(&self, out: &mut Vec<SpriteDraw>) {

        // ---- 放大看图（全屏居中、等比缩放，带 200ms 淡入/交叉/淡出）----
        if let Some(zoom) = self.album_zoom.as_ref() {
            if let Some((ptex, psize)) = zoom.prev {
                if psize.0 > 0 && psize.1 > 0 {
                    let (dx, dy, dw, dh) = fit_centered(psize);
                    out.push(SpriteDraw {
                        size: Some((dw, dh)),
                        ..SpriteDraw::new(ptex, dx, dy)
                    });
                }
            }
            if zoom.size.0 > 0 && zoom.size.1 > 0 {
                let t = (zoom.fade_secs / 0.2).clamp(0.0, 1.0);
                let alpha = if zoom.fading_out {
                    ((1.0 - t) * 255.0).round() as u8
                } else {
                    (t * 255.0).round() as u8
                };
                if alpha > 0 {
                    let (dx, dy, dw, dh) = fit_centered(zoom.size);
                    out.push(SpriteDraw {
                        size: Some((dw, dh)),
                        ..SpriteDraw::new(zoom.texture, dx, dy).with_alpha(alpha)
                    });
                }
            }
        }

        // ---- 槽位文字层（`sub_416030` 300ms 淡入 / `sub_415EC0` 100ms 淡出）----
        if let Some(layer) = self.slot_text.as_ref() {
            if layer.revealed {
                let alpha = ((layer.fade_secs / 0.3).clamp(0.0, 1.0) * 255.0).round() as u8;
                if alpha > 0 {
                    out.push(SpriteDraw::new(layer.texture, 0.0, 0.0).with_alpha(alpha));
                }
            }
        }
    }

    /// 当前是否停在放大看图（`AlbumView::CgZoom`）。
    ///
    /// 判据取**视图**而不是 `album_zoom.is_some()`：后者要等 `prepare_gpu`
    /// 真的把贴图传上去才有值，而那发生在下一帧 —— 用它会漏掉「刚进放大态
    /// 就点了一下」这一帧。
    fn album_zoom_visible(&self) -> bool {
        matches!(
            self.album.as_ref().map(|a| a.view()),
            Some(AlbumView::CgZoom { .. })
        )
    }

    /// 底部栏此刻是否应当显示（放大看图时隐藏，`0x7400(4)`）。
    fn album_bar_visible(&self) -> bool {
        match self.album.as_ref() {
            Some(album) => album.bottom_bar_visible(),
            None => false,
        }
    }

    /// 当前选中按钮的显示文字（没有按钮时给占位）。
    pub(super) fn selected_label(&self) -> String {
        match self.buttons.get(self.selected) {
            Some((id, _, label)) => format!("buttonID {id} · {label}"),
            None => "(场景里没有按钮)".to_owned(),
        }
    }

    /// 选中项移动 `delta` 格，绕回两端，并**同步按钮焦点**（键盘导航）。
    ///
    /// # 选中态视觉（第 1 层 A 已接上）
    ///
    /// 以前这里只打印、画面不变。现在有依据了：原版键盘导航（`0x620934C0`）
    /// 找到下一个 `CanFocus` 按钮后调 `SetFocus`（`0x62093A70`），
    /// 后者切 `%sf` 贴图并向主窗口投递 `0x484A(0, 0)`（`docs/97` §1.3(1)(4)）。
    /// 所以「选中哪一项」= 「哪个按钮持有焦点」，画面变化由
    /// [`Self::sprites`] 通过 [`RatButtonManager::visual_for`] 自动体现。
    ///
    /// 例外（docs/132）：`SAVELOAD` 的「当前选中槽」在按钮焦点为空（刚入场 / 鼠标移出后）
    /// 时仍由 `overlay_button_draw` 用 `%sf` 常驻绘制 —— 发行数据缺 `%sl`，原版
    /// `LockRatButton` 的锁定标记在这份数据上没有任何可见表现。方向键在 `SAVELOAD`
    /// 只停在 `CanFocus` 的按钮上（跳过被禁用的空槽）。
    ///
    /// # 为什么焦点变化由 `button_mgr` 自己报，而不是这里记一个旧值
    ///
    /// 上层存一份「上一次的焦点」再对比，就是同一个判据写两遍
    /// （`docs/01` 事故 7 的形状）。[`RatButtonManager::focus_button`] 返回
    /// [`FocusChange`]，`should_play_hover()` 就是「该不该播 `ses_0001.wav`」。
    pub(super) fn select(&mut self, delta: isize) {
        // 退场期（`SetEffect(2)`，`0x620947D7..0x620947F4` 起）：
        // 按钮管理器被 `sub_62092F60(btnmgr, 0)` 摘链（KillFocus），且
        // `g_mouse_flags |= 8`（`0x62094805`）让 `OnKeyDown` / `MoveFocus`（`0x620934D9`
        // 检查 bit3）直接早退 —— 淡出期方向键 / 滚轮 / BacklogPrev 都不能再移动焦点、
        // 不能切出新的 `%sf`，也不能响悬停音。以前的 `select` 只挡了入场没挡退场。
        if self.fading_out {
            return;
        }
        // 入场期连焦点都拿不到：原版的方向键导航是
        // `0x620934C0(dir)` → 在管理器的**焦点链**上找下一个 `CanFocus` 按钮，
        // 而入场期管理器被 `sub_62092F60(btnmgr, 0)` 摘掉了
        // （`sub_62093AE0` / `sub_62092E20`），链是空的 ⇒ 移动无效。
        // 这里用同一道门挡住键盘游标，避免「画面还没亮、选中项已经在跳」。
        if self.entrance_in_progress() {
            return;
        }
        // 鉴赏界面：键盘游标在**两张 `.rat` 的按钮**之间走 ——
        // 底部栏 `pxscr00.rat`（`195..200`）与主场景（`180..194`）两个管理器。
        // 两者各自管自己的焦点（`docs/97` §4.2 的 `0x7400` 才把它们连起来），
        // 所以这里也得分别对齐。
        if super::album::is_album_scene(&self.scene.name) {
            if self.select_album(delta) {
                return;
            }
        }
        // `SAVELOAD`：原版方向键导航（`0x620934C0`）在按钮环上只停在 `CanFocus` 的按钮，
        // 而 LOAD 模式的空槽已被 `EnableRatButton(0)` 禁掉（`%sb`，不能获焦点）。
        // 通用游标是一格一格走 `self.buttons`，会停在禁用槽上 —— 表现就是「按方向键
        // 没有反应、没有高亮」。这里按原版跳过不能聚焦的按钮。
        if SaveLoadMode::from_scene_name(&self.scene.name).is_some()
            && self.select_saveload_focusable(delta)
        {
            return;
        }
        let n = self.buttons.len();
        if n == 0 {
            println!("  这个场景没有按钮（buttonID >= 1 的对象一个都没有）");
            return;
        }
        let cur = self.selected as isize;
        self.selected = (((cur + delta) % n as isize + n as isize) % n as isize) as usize;
        println!(
            "选中 [{}/{}] → {}",
            self.selected + 1,
            n,
            self.selected_label()
        );
        self.sync_focus_to_selected();
    }

    /// `SAVELOAD`：把键盘游标 `selected` 放到原版 `[this+9]`「当前槽」（Init 选出的默认槽）
    /// 对应的按钮上。若该按钮不在 `self.buttons` 里则保持原样。
    fn select_saveload_current_slot(&mut self, slot_button: Option<i32>) {
        let Some(id) = slot_button else {
            return;
        };
        if let Some(idx) = self.buttons.iter().position(|(bid, _, _)| *bid == id) {
            self.selected = idx;
        }
    }

    /// `SAVELOAD` 的「当前选中槽」按钮（`[this+9]`）—— 仅当 `self.selected` 指向本模式的
    /// 一个**槽位**按钮（不是返回键）、该按钮当前可聚焦（启用 + 可点击）、**且界面此刻
    /// 处在按钮管理器 Armed 的稳态**（不在入场淡入、也不在退场淡出）时返回。
    ///
    /// 供绘制层给当前槽常驻 `%sf` 高亮（发行数据 `pffbtNN` 没有 `%sl`，见 `overlay_button_draw`）。
    ///
    /// # 为什么必须绑定动画（docs/167）
    ///
    /// `%sf` 在原版只属于**焦点**（`SetFocus 0x62093A70` 置 bit1 → 摘图），而焦点在
    /// `SetEffect(1)`（入场，`0x62094847`）与 `SetEffect(2)`（退场，`0x620947EF`）里都被
    /// `push 0; call 0x62092F60(btnmgr, 0)` 清掉（`sub_62093AE0` KillFocus），直到
    /// `CGRatObj::Update` 走到 `fade_in` 才 `push 1; call 0x62092F60(btnmgr,1)` 重新激活
    /// （`0x62094D11..0x62094D16`）；期间 `g_mouse_flags` bit3（`0x08`）屏蔽全部输入
    /// （`0x62094805` / `0x6209485D` 置位，稳态才由 `0x62094D2B` 清）。`LockRatButton`
    /// （`0x620930A0`）不看激活位，但发行数据没有 `%sl` 它什么也设不上 —— 所以在原版里
    /// 入场未完成、退场已开始这两段时间画面上**不可能**出现 `%sf`。
    ///
    /// docs/132 为「当前槽」补的 `%sf` 回退只是把原版 Init 想标的槽画出来（默认槽本身
    /// 仍由 `select_saveload_current_slot` 选中，`[this+9]` 逻辑不变）；这笔可见高亮必须
    /// 绑定到界面动画：`tick >= rest_tick`（按钮管理器 Armed）之后才出现，一开始退场
    /// （`fading_out`，`SetEffect(2)` 已 KillFocus）就立刻消失。
    fn saveload_selected_slot_button(&self) -> Option<i32> {
        if self.entrance_in_progress() || self.fading_out {
            return None;
        }
        let mode = SaveLoadMode::from_scene_name(&self.scene.name)?;
        let (id, _, _) = self.buttons.get(self.selected)?;
        mode.button_id_to_slot(*id)?;
        self.button_mgr
            .button(*id)
            .filter(|e| e.can_focus())
            .map(|e| e.button_id)
    }

    /// `SAVELOAD` 的方向键：从 `selected` 出发按 `delta` 的符号绕环，停在下一个可聚焦
    /// 按钮上，并把焦点同步过去（`%sf` + 悬停音经 `handle_focus_change`）。
    ///
    /// 返回 `false` = 没移动（环上没有任何可聚焦按钮，或 `delta == 0`）。
    fn select_saveload_focusable(&mut self, delta: isize) -> bool {
        let n = self.buttons.len();
        if n == 0 || delta == 0 {
            return false;
        }
        let step: isize = if delta > 0 { 1 } else { -1 };
        let start = self.selected as isize;
        for k in 1..=n as isize {
            let idx = (((start + step * k) % n as isize + n as isize) % n as isize) as usize;
            let id = self.buttons[idx].0;
            if self.button_mgr.button(id).is_some_and(|e| e.can_focus()) {
                self.selected = idx;
                println!("选中 [{}/{}] → {}", idx + 1, n, self.selected_label());
                self.sync_focus_to_selected();
                return true;
            }
        }
        false
    }

    /// 鉴赏界面的键盘导航：先走主场景按钮，然后接底部栏。返回 `true` = 已处理。
    fn select_album(&mut self, delta: isize) -> bool {
        if self.album.is_none() {
            return false;
        }
        // ★ docs/167：底栏 `pxscr00.rat` 是**独立的** `CGRatObj`，自己的入场 `SetEffect(1)`
        // 要到它的 `fade_in = 55` 才 `push 1; call 0x62092F60(btnmgr, 1)` 解禁（分类页主场景
        // 只有 52，先解禁）。在那之前底栏管理器不在活动焦点链里，方向键不可能落到它的按钮上
        // （`pointer_move_album_bar` / `click_album_bar` 早已各按 `bar.tick` 判同一道门；
        // 键盘导航这里以前只看了主场景的 `entrance_in_progress`，会在底栏还在淡入时把
        // `%sf` 焦点给底栏按钮并响悬停音）。
        let bar_armed = self.album_bar.as_ref().is_some_and(|bar| {
            !super::anim::entrance_in_progress(self.play_anims, bar.tick, bar.rest_tick)
        });
        let show_bar = self.album_bar_visible() && bar_armed;
        let button_ids = self.album_nav_ids(show_bar);
        if button_ids.is_empty() {
            return false;
        }
        let cur = button_ids
            .iter()
            .position(|id| Some(*id) == self.album_cursor_id())
            .unwrap_or(0) as isize;
        let n = button_ids.len() as isize;
        let next = (((cur + delta) % n + n) % n) as usize;
        let target = button_ids[next];
        // 焦点只能落到那一个管理器：先清两边，再给命中的那个。
        self.button_mgr.clear_focus();
        if let Some(bar) = self.album_bar.as_mut() {
            bar.buttons.clear_focus();
        }
        if let Some(idx) = self.buttons.iter().position(|(id, _, _)| *id == target) {
            self.selected = idx;
            let change = self.button_mgr.focus_button(target);
            self.handle_focus_change(change);
            println!("选中 [{}/{}] → {}", idx + 1, self.buttons.len(), self.selected_label());
        } else {
            let change = match self.album_bar.as_mut() {
                Some(bar) => bar.buttons.focus_button(target),
                None => FocusChange::None,
            };
            self.handle_focus_change(change);
            println!("[ALBUM] 选中底部栏 buttonID {target}");
        }
        true
    }

    /// 鉴赏导航的完整按钮序列：主场景（升序）+ 底部栏（升序）。
    fn album_nav_ids(&self, show_bar: bool) -> Vec<i32> {
        let mut ids: Vec<i32> = self.buttons.iter().map(|(id, _, _)| *id).collect();
        if show_bar {
            if let Some(bar) = self.album_bar.as_ref() {
                let mut bar_ids: Vec<i32> = bar.buttons.enum_button_ids();
                bar_ids.sort_unstable();
                ids.extend(bar_ids);
            }
        }
        ids
    }

    /// 鉴赏当前焦点在哪一个按钮上（两边都没有则 `None`）。
    fn album_cursor_id(&self) -> Option<i32> {
        self.button_mgr
            .focused_id()
            .or_else(|| self.album_bar.as_ref().and_then(|b| b.buttons.focused_id()))
    }

    /// 把 `button_mgr` 的焦点对齐到 `selected`，并在真的换了按钮时播悬停音效。
    ///
    /// `selected`（本模块的下标）与 `button_mgr.focused_id()`（原版的
    /// `g_focus_btn_id`）是同一件事的两种表示，但它们的**所有权**不同：
    /// 后者是按钮状态机的一部分（决定贴图与点击提交），前者是本模式的
    /// 键盘导航游标。两者必须在每个改动点同步 —— 所以只有这一个同步函数。
    fn sync_focus_to_selected(&mut self) {
        let Some((button_id, _, _)) = self.buttons.get(self.selected) else {
            return;
        };
        let change = self.button_mgr.focus_button(*button_id);
        self.handle_focus_change(change);
    }

    /// 把 `selected` 对齐到 `button_mgr` 当前焦点（返回是否真的换了按钮）。
    ///
    /// 鼠标路径专用：焦点由 [`RatButtonManager::on_mouse_move_reported`] 决定，
    /// 本模块只让键盘游标跟上。焦点为空时**不**动 `selected` ——
    /// 原版鼠标移出按钮不会把键盘游标重置到第一项，移回来还是原来那项。
    fn sync_selected_to_focus_if_any(&mut self) -> bool {
        match self.button_mgr.focused_id() {
            Some(id) => self.sync_selected_to_focus(id),
            None => false,
        }
    }

    /// 鼠标落在某个按钮上时，把键盘游标也移过去（返回是否真的换了按钮）。
    ///
    /// 不清空 `button_mgr` 的焦点：那是 [`RatButtonManager::on_mouse_move_reported`]
    /// 已经做好的事，这里只负责让 `selected` 跟着走 —— 否则「鼠标悬停 A、
    /// 然后按回车」会确认 B。
    fn sync_selected_to_focus(&mut self, button_id: i32) -> bool {
        let Some(idx) = self.buttons.iter().position(|(id, _, _)| *id == button_id) else {
            return false;
        };
        let changed = idx != self.selected;
        self.selected = idx;
        changed
    }

    /// 鼠标移动（`WM_MOUSEMOVE` → `CApp::OnMouseMove` `0x00404920` → `CGMan::OnMouseMove`
    /// `0x6208AD50`）。
    ///
    /// 三件事，顺序不能换：
    /// 1. `on_mouse_move_reported` 更新焦点，并返回「从谁变到谁」；
    /// 2. `selected` 跟上焦点（否则「悬停 A 然后按回车」会确认 B）；
    /// 3. 焦点**新落到某个按钮上**时播悬停音效（`0x484A(0,0)` → `PlaySysSE(0)`）。
    ///
    /// 抽成独立方法（而不是写在 `handle` 里）是为了它能被单测直接调 ——
    /// `handle` 要 `&mut Renderer`，而这条路径其实一点 GPU 都不需要。
    pub(super) fn pointer_move(&mut self, x: f32, y: f32) {
        // 退场期：`SetEffect(2)`（`0x620947B0` 第二分支）在跳 tick 之后
        // 也调了一次 `sub_62092F60(btnmgr, 0)`（`push 0`），所以淡出期间
        // 悬停同样不该切 `%sf` / 不该发 `0x484A(0,0)`。
        if self.fading_out {
            return;
        }
        // 入场期：按钮管理器在全局焦点链上被摘掉（`sub_62093AE0` +
        // `sub_62092E20`，入口 `0x62094848` 的 `sub_62092F60(btnmgr, 0)`），
        // 所以悬停既不切 `%sf` 也不发 `0x484A(0,0)`。解禁点见
        // [`super::anim::entrance_in_progress`]。
        if self.entrance_in_progress() {
            return;
        }
        let plan = plan_frame(&self.scene.rat, self.tick, &self.scene.table);
        let change = self
            .button_mgr
            .on_mouse_move_reported(&plan, &self.scene.rat, x, y, false);
        let changed_button = self.sync_selected_to_focus_if_any();
        self.handle_focus_change(change);
        if changed_button {
            println!("  选中项跟随鼠标 → {}", self.selected_label());
        }
        // 底部栏（`pxscr00.rat`）有它自己的按钮与管理器：
        // 悬停到那里也要变 `%sf`、也要响悬停音。
        self.pointer_move_album_bar(x, y);
    }

    /// 把指针位置也交给鉴赏底部栏的按钮管理器（`195..=200`）。
    ///
    /// # 为什么主场景与底部栏**不合并**成一个管理器
    ///
    /// 它们是两张 `.rat`，各有自己的 `ScenePlan`（时间轴、关键帧）。
    /// 合并成一个管理器会让「悬停 `195`」去查 `pxscr03.rat` 的对象表，
    /// 查不到就清掉焦点 —— 结果是底部栏永远悬停不上。
    /// 原版用 `route_click_exclusive` / `0x7400` 把两张图串起来，这里做同一件事：
    /// **先主后副**，双方各自维护焦点，点击/悬停时看命中在哪张上。
    fn pointer_move_album_bar(&mut self, x: f32, y: f32) {
        if !self.album_bar_visible() {
            // 放大看图：底部栏被隐藏（`0x7400(4)`），画面上没有它，
            // 所以也不该响应（否则会出现「看不见的按钮突然高亮」）。
            if let Some(bar) = self.album_bar.as_mut() {
                bar.buttons.clear_focus();
            }
            return;
        }
        let Some(bar) = self.album_bar.as_mut() else {
            return;
        };
        // 底部栏是**自己的** `CGRatObj`（`pxscr00.rat`），所以入场门禁按它自己的
        // `fade_in`（实测 55）算，不跟主场景走：分类页 `pxscr03..08` 的 `fade_in`
        // 是 52，主场景先解禁而底栏还在入场 —— 这时底栏不该响应悬停。
        // 判据与原版同一个（`SetEffect(1)` 禁 / `fade_in` 启），只是各自算。
        if super::anim::entrance_in_progress(self.play_anims, bar.tick, bar.rest_tick) {
            bar.buttons.clear_focus();
            return;
        }
        let tick = bar.tick;
        // 底部栏使用自己的独立时间轴 `bar.tick`（与绘制同步，换页时不退场）。
        let plan = plan_frame(&bar.scene.rat, tick, &bar.scene.table);
        let change = bar
            .buttons
            .on_mouse_move_reported(&plan, &bar.scene.rat, x, y, false);
        let hover_nf = change
            .entered()
            .and_then(|id| bar.buttons.button(id).map(|e| e.notify_flags))
            .unwrap_or(0);
        if hover_nf & NOTIFY_HOVER_SOUND != 0 {
            self.play_hover_sfx();
        }
    }

    /// `Esc` / 返回：**先播取消音效**（`se_id = 2` → `ses_0002.wav`），
    /// 再决定「排队返回上级」还是「请求退出窗口」。
    ///
    /// 返回值：`Some(上级场景名)` = 排了一个 `Pop`（调用方负责真的换场，
    /// 因为换场要 `&mut Renderer`）；`None` = 根场景，已置 `exit_requested`。
    ///
    /// # 依据（`docs/97` §2.3）
    ///
    /// * `SAVELOAD` 的虚表 `[13]`（`0x00416120`）捕获 `VK_ESCAPE` 后**直呼**
    ///   `PlaySysSE(2)`（`0x00416137`），再模拟点击返回按钮；
    /// * `TITLE` 在 `0x00419F20` 区域于 `0x00419F3D` 同样直呼 `PlaySysSE(2)`。
    ///
    /// 所以「Esc 返回」与「Esc 退出」都响同一个音 —— 判据只有「按了 Esc」这一条。
    pub(super) fn request_cancel(&mut self) -> Option<String> {
        if self.fading_out {
            return None;
        }
        // `sub_416120`: SAVELOAD 入场动画未播完（`this[7] & 8 == 0`）时，Esc 静默忽略。
        if SaveLoadMode::from_scene_name(&self.scene.name).is_some()
            && self.play_anims
            && self.tick < self.rest_tick
        {
            return None;
        }
        self.play_cancel_sfx();

        // ---- 子界面自己的取消语义（顺序 = 层级从高到低）----
        //
        // DIALOG：`Esc` = 点「否」（`0x0040DDD0` 的 result = 2）。
        if self.in_dialog() {
            if let Some(dialog) = self.pending_dialog.clone() {
                println!("Esc → 取消确认弹窗，返回 {}", dialog.return_scene);
                let back = dialog.return_scene.clone();
                self.apply_dialog_resolution(DialogResolution::Cancelled {
                    return_scene: back.clone(),
                });
                return Some(back);
            }
            println!("Esc → 弹窗没有 pending，按根场景处理");
        }

        // ALBUM：`Esc` 逐级退回 `CgZoom → Category → Select → 返回标题`
        // （`0x409120` 先退回缩略图页，再由 `ALBUM::OnMsg` 切回 TITLE）。
        if super::album::is_album_scene(&self.scene.name) && self.album.is_some() {
            // 鉴赏表解析失败降级时 album=None：不能吞掉 Esc，
            // 落到下面普通历史栈返回逻辑（回标题）。
            let mut album = self.album.take().expect("上面已判 is_some");
            let action = album.on_cancel();
            println!(
                "Esc → [ALBUM] {action:?}（视图 → {:?}）",
                album.view()
            );
            let kind = album_action_kind(&action);
            self.apply_album_action(&mut album, action);
            self.album = Some(album);
            return match kind {
                // 放大 → 缩略图页 / 翻页刷新：不换场景
                AlbumActionKind::InPlace => None,
                // 子页 → 选人页：主场景换 `pxscr02.rat`（栈不动）
                AlbumActionKind::LoadRat => self.pending.clone().and_then(|j| match j {
                    PendingJump::Replace(name) | PendingJump::Push(name) => Some(name),
                    PendingJump::Pop(_) => None,
                }),
                // 选人页 → 返回标题
                AlbumActionKind::ExitToTitle => self.history.last().cloned(),
            };
        }

        // CONFIG：`Esc` = 取消（不写盘，还原进界面时的设置）。
        // 原版没把 `Esc` 列在 `CONFIG` 的虚表里（`docs/97` §3.2 只有 42/43），
        // 但「Esc = 取消」是本移植的一致约定（标题 / 存取档 / 鉴赏都一样），
        // 而且它走的就是与按钮 `43` **同一段** `close_config`。
        if super::config::is_config_scene(&self.scene.name) {
            println!("Esc → [CONFIG] 取消（不写盘）");
            if let Some(mut session) = self.config.take() {
                if let super::config::state::ConfigOutcome::CancelAndRevert(gas1) =
                    session.on_button(43)
                {
                    self.pending_config_revert = Some(gas1);
                }
            }
            self.pending_config_save = None;
            let parent = self.history.last().cloned();
            self.close_config();
            if !(self.play_anims && self.fade_out_target > self.rest_tick) || self.exit_requested {
                self.flush_pending_config_revert();
            }
            return parent;
        }

        // 在子界面（如从标题进来的 pfscr00.rat / poscr01.rat）按 Esc 返回上级场景；
        // 在根场景（history 为空）时请求关闭窗口（与原版标题根层一致）。
        match self.history.last().cloned() {
            Some(parent) => {
                println!("Esc → 返回上级场景 {parent}");
                self.pending = Some(PendingJump::Pop(parent.clone()));
                Some(parent)
            }
            None => {
                println!("Esc → 根场景退出");
                self.request_exit_with_fade();
                None
            }
        }
    }

    /// 回车：把当前选中的按钮翻成场景请求，查路由，排队换场。
    ///
    /// # 这是「按 3 真的进设置画面」这条验收的入口
    ///
    /// 链条（每一步都有独立的日志行，出问题时能一眼看到卡在哪）：
    ///
    /// ```text
    /// 选中项的 buttonID (3)
    ///   → router::title_button_target(3)   → SceneRequest { Config, None }
    ///     → router::title_button_rat(3)    → dat\gadat032.pak+poscr01.rat
    ///       → self.pending = "poscr01.rat" → 下一个 on_frame 真的换成它
    /// ```
    ///
    /// # 换不成就**不换**
    ///
    /// 路由未确定（按钮 1/2/4 目前都是）时，画面**保持原样**，
    /// 只打印「资源未确定」。绝不为了「看起来有反应」而随便挑一张 `.rat`：
    /// 那会把「还没查清」伪装成「已经做完」。
    pub(super) fn confirm(&mut self) {
        if self.fading_out {
            return;
        }
        // 入场期不响应回车/快捷键：原版此时按钮管理器被 `sub_62092F60(btnmgr, 0)`
        // 摘掉（`0x62094848`），键盘导航（`0x620934C0` → `SetFocus`）连焦点都拿不到，
        // 自然也没有「确认当前选中项」这一步。禁用期结束于该 `.rat` 的 `fade_in`
        // （`0x62094D11..0x62094D16` 解禁），本移植取 `rest_tick`。
        if self.entrance_in_progress() {
            println!(
                "回车 —— 入场动画还没播完（t={}/{}），按钮管理器仍禁用，忽略",
                self.tick, self.rest_tick
            );
            return;
        }
        // 鉴赏界面：底部栏的按钮不在 `self.buttons` 里（它属于另一张 `.rat`），
        // 所以先看键盘焦点落在哪一边，别把「选了底部栏第 3 个键」误当成主场景。
        if super::album::is_album_scene(&self.scene.name) {
            if let Some(bar_id) = self.album_bar.as_ref().and_then(|b| b.buttons.focused_id()) {
                let notify_flags = self
                    .album_bar
                    .as_ref()
                    .and_then(|b| b.buttons.button(bar_id))
                    .map(|e| e.notify_flags)
                    .unwrap_or(0);
                self.play_commit_sfx(notify_flags);
                println!("回车 → [ALBUM] 底部栏 buttonID {bar_id}");
                self.on_album_button(bar_id);
                return;
            }
        }
        if self.buttons.is_empty() {
            println!("回车：这个场景没有按钮可确认");
            return;
        }
        let Some((button_id, _, label)) = self.buttons.get(self.selected).cloned() else {
            return;
        };
        println!("回车 → 选中 buttonID {button_id} · {label}");

        // 确认音效（`0x484A(1,1)` → `PlaySysSE(1)` → `ses_0003.wav`）。
        //
        // 判据取自**按钮自己的** `notify_flags`（`.rat` 的 `state & 0x7000`），
        // 而不是「按了回车就响一声」：标题按钮实测 `state = 0x3002`
        // （`0x1000|0x2000`），带确认位；而 `0x4000` 的按钮（如
        // `pfscr00.rat` 的返回键在别的场景）发的是 `0x484A(1,0)` → `SE 2`。
        // 写死成「确认就播 1」会让这两类按钮听起来一样，那是编出来的行为。
        let notify_flags = self
            .button_mgr
            .button(button_id)
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        self.play_commit_sfx(notify_flags);

        // ---- 子界面分发（顺序即 Layer 2 的优先级）----
        //
        // DIALOG 必须排第一：它是**模态**（`pdscrNN.rat` 叠在发起方之上），
        // 而此时 `self.scene.name` 就是 `pdscrNN.rat`，下面三个都不会命中它。
        if DialogKind::from_rat_name(&self.scene.name).is_some() {
            self.on_dialog_button(button_id);
            return;
        }
        if super::config::is_config_scene(&self.scene.name) {
            self.on_config_button(button_id);
            return;
        }
        if super::album::is_album_scene(&self.scene.name) {
            self.on_album_button(button_id);
            return;
        }

        // 存取档界面（pfscr00.rat / pfscr10.rat）走独立分发表 `sub_415F70`（docs/95 §2.2），
        // 绝不能送进 `title_button_target` 而误报「标题菜单没有 buttonID 222」。
        if router::is_saveload_scene(&self.scene.name) {
            self.on_saveload_button(button_id);
            return;
        }

        let report = self.route_for_button(button_id);
        report.print();

        // 决策本身在纯函数里（可单测），这里只负责「照做」。
        match confirm_action(button_id, &report, &self.scene.name) {
            ConfirmAction::Exit => {
                // 原版事实：标题菜单的「退出」**先弹 `pdscr00.rat` 确认框**
                // （`sub_41AD20` 写 `type = 1` → `dialog.tbl:'exit'`），
                // 而不是直接退进程。所以这里真的切过去并挂上 pending。
                println!("             → 弹退出确认框 {}（原版先问「是/否」）", DialogKind::Exit.rat_name());
                self.open_dialog(
                    DialogKind::Exit,
                    DialogAction::ExitGame,
                    self.scene.name.clone(),
                );
            }
            ConfirmAction::NewGame => {
                println!(
                    "             → 新游戏（先播标题淡出，播到黑帧再进 ADV 第一句 0000.scn）"
                );
                self.request_new_game_with_fade();
            }
            ConfirmAction::SameScene => {
                println!("             （已经是这张场景，不重复加载）");
            }
            ConfirmAction::Jump(entry) => {
                println!("             → 下一帧换成 {entry}（原版的淡出->换场时序未确定）");
                self.pending = Some(PendingJump::Push(entry));
            }
            ConfirmAction::Return(parent) => {
                println!("             → 下一帧返回上级 {parent}");
                self.pending = Some(PendingJump::Pop(parent));
            }
            ConfirmAction::Keep => {
                // 明确地说「没换」，而不是静默
                println!("             （画面不变）");
            }
        }
    }

    // -----------------------------------------------------------------
    // DIALOG 模态确认闭环（`pdscr00..05.rat`，按钮 110/111/112）
    // -----------------------------------------------------------------

    /// 当前是否处于确认弹窗（模态叠层或独立启动 `pdscrNN.rat`）。
    pub(super) fn in_dialog(&self) -> bool {
        self.modal.is_some() || DialogKind::from_rat_name(&self.scene.name).is_some()
    }

    /// 弹出确认框：挂上 [`PendingDialog`] 并排队加载对应的 `pdscrNN.rat` 模态叠层。
    ///
    /// `return_scene` 是玩家点「否」后回的地方（原版是发起方的场景）。
    pub(super) fn open_dialog(
        &mut self,
        kind: DialogKind,
        action: DialogAction,
        return_scene: impl Into<String>,
    ) {
        let dialog = PendingDialog::new(kind, action, return_scene);
        println!(
            "  [DIALOG] {}（dialog.tbl type = {}，键 {}）· {:?} · 取消回 {}",
            dialog.kind.rat_name(),
            dialog.kind.type_id(),
            dialog.kind.table_key(),
            dialog.action,
            dialog.return_scene
        );
        self.pending_dialog = Some(dialog);
        self.pending_modal = Some(kind.rat_name().to_owned());
    }

    /// 弹窗上的一个按钮（`110`/`112` = 是，`111` = 否）。
    ///
    /// 走 [`PendingDialog::resolve`]（= `0x0040DDD0` 的移植），
    /// 确认之后才执行 [`DialogAction`] —— 弹窗本身不知道业务。
    fn on_dialog_button(&mut self, button_id: i32) {
        let dialog = match self.pending_dialog.clone() {
            Some(d) => d,
            None => {
                // 兜底已经在 `enter_submode` 里过：到这里仍然没有 pending，
                // 说明有人在测试里手工造了状态。不猜业务，只报错。
                eprintln!("  [DIALOG] pending 为 None，按钮 {button_id} 没有业务动作可执行");
                return;
            }
        };
        let Some(resolution) = dialog.resolve(button_id) else {
            println!("  [DIALOG] 按钮 {button_id} 不是确认弹窗的按钮（110/111/112），忽略");
            return;
        };
        println!("  [DIALOG] 按钮 {button_id} → {:?}", resolution.decision());
        self.apply_dialog_resolution(resolution);
    }

    /// 执行一个弹窗结论（确认 / 取消）。
    ///
    /// 抽成独立方法是为了它能被单测直接调：`Esc` 路径也会造一个
    /// [`DialogResolution::Cancelled`] 扔进来，两条路必须是**同一段**代码。
    pub(super) fn apply_dialog_resolution(&mut self, resolution: DialogResolution) {
        match resolution {
            DialogResolution::Cancelled { return_scene } => {
                println!("             → 取消，返回 {return_scene}");
                self.pending_dialog = None;
                // 原版 `sub_40DDD0`（111）：对话框请求 `+0x0C` = 2（结果），弹栈时
                // `0x404BEA` 把它写回父请求 `+0x0C`。叠层模式记下结果，宿主
                // `OverlayBackToAdv` 经 `take_overlay_dialog_result` 交回 suspended ADV
                // （docs/131：过场收到 2 就不再 SetEffect(2)）。
                if self.overlay_mode {
                    self.overlay_dialog_result = Some(2);
                }
                if self.overlay_mode && self.history.is_empty() {
                    if self.overlay_exit_kind.is_none() {
                        self.overlay_exit_kind = Some(OverlayExit::BackToParent);
                    }
                    self.request_exit_with_fade();
                } else {
                    self.leave_via_history_or(return_scene);
                }
            }
            DialogResolution::Confirmed(action) => {
                self.pending_dialog = None;
                // 原版 `sub_40DDD0`（110 / 112）：请求 `+0x0C` = 1（确认）。
                if self.overlay_mode {
                    self.overlay_dialog_result = Some(1);
                }
                self.perform_dialog_action(action);
            }
        }
    }

    /// 执行「玩家点了是」之后的业务动作。
    fn perform_dialog_action(&mut self, action: DialogAction) {
        match action {
            DialogAction::ExitGame => {
                println!("             → 播退场后结束进程（SetEffect(2)）");
                if self.overlay_mode {
                    self.overlay_exit_kind = Some(OverlayExit::Quit);
                }
                self.request_exit_with_fade();
            }
            DialogAction::ReturnToTitle => {
                println!("             → 淡出音频 (100ms) 并清栈回标题画面 {DEFAULT_TITLE_SCENE}");
                if !self.audio_silent {
                    crate::audio::fade_out_all_ms(crate::audio::STOP_FADE_OUT_MS);
                }
                self.clear_scene_stack();
                if self.overlay_mode {
                    self.overlay_exit_kind = Some(OverlayExit::ToTitle);
                    self.request_exit_with_fade();
                } else {
                    self.pending = Some(PendingJump::Replace(DEFAULT_TITLE_SCENE.to_owned()));
                }
            }
            DialogAction::LoadSlot { slot } => {
                let dir = self.save_directory();
                match saveload::load_slot(&dir, slot) {
                    Ok(loaded) => {
                        println!(
                            "             → 已读档槽 {}（{}）：{} 个 flag，时间 {}/{}/{} {}:{}；交给宿主切 ADV",
                            slot + 1,
                            loaded.path.display(),
                            loaded.flg_popcount,
                            loaded.time.year,
                            loaded.time.month,
                            loaded.time.day,
                            loaded.time.hour,
                            loaded.time.minute
                        );
                        // ★ docs/139：原版 `sub_415B00`（LoadSlot）→ `sub_415EC0` 对主 `.rat`
                        //   发 `SetEffect(2, 0)`：SAVELOAD 界面先按自己的 `fade_out`（17→50，
                        //   遮罩 `pfeff00.PRM` 在 t=49 到不透明黑）淡出，播完 `18501` 才由
                        //   `sub_416030` 发请求建 ADV。以前这里直接 `loaded_save = Some`，
                        //   宿主下一帧就越过淡出切到 ADV → 「读完档直接变成画面」。
                        //   所以先走同一条 `pending_exit` 淡出通道（与「新游戏」`pending_new_game`
                        //   同形），淡出播完由 `apply_pending` 才把 `loaded_save` 交出去。
                        //   不置 `exit_requested`：宿主读到 `loaded_save` 就切 ADV，不能关窗。
                        if self.should_fade_to_black() {
                            self.pending_load_save = Some(loaded);
                            self.pending_exit = true;
                            self.begin_fade_out();
                        } else {
                            // 数据里没有可播的淡出帧（`play_anims=false` 的定格预览/测试）：
                            // 直接交出去，与原来行为一致，不会卡死。
                            self.loaded_save = Some(loaded);
                        }
                    }
                    Err(e) => {
                        eprintln!("             → 读档槽 {} 失败：{e}", slot + 1);
                        eprintln!("               画面退回发起读档的界面");
                        let back = match self.history.last().cloned() {
                            Some(p) => p,
                            None => DEFAULT_TITLE_SCENE.to_owned(),
                        };
                        self.leave_via_history_or(back);
                    }
                }
            }
            DialogAction::SaveSlot { slot, overwrite } => {
                let dir = self.save_directory();
                let now = saveload::now_as_save_time();
                let mark = self.save_mark();
                let snapshot = if let Some(saved) = self.pending_save_snapshot.as_deref() {
                    let mut snap = saved.clone();
                    snap.time = now;
                    // 标记以 `pending_save_mark` 为准（`set_save_mark` 可能比
                    // `set_save_snapshot` 更新，例如宿主后来又补了一次 w101）。
                    snap.set_mark(mark);
                    snap
                } else {
                    // 标题模式里没有 `GameData`，所以快照只有「时间 + 场景号(ADV=2)
                    // + 进度标记」这几项能确定；`flg` / `var1` / `var2` 取最小占位。
                    if let Some(w) = saveload::mark_warning(mark) {
                        eprintln!("             ⚠ {w}");
                    }
                    saveload::make_minimal_progress_snapshot(now, SAVE_SCENE_ID_ADV, mark, &[])
                };
                match saveload::write_slot(&dir, slot, &snapshot) {
                    Ok(path) => {
                        println!(
                            "             → 已写盘槽 {}（{}，{} 字节，overwrite = {overwrite}）",
                            slot + 1,
                            path.display(),
                            std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                        );
                    }
                    Err(e) => {
                        eprintln!("             → 写盘槽 {} 失败：{e}", slot + 1);
                    }
                }
                // 原版 `sub_415CB0` 写完留在存档界面：只 `sub_415940` 重建该槽文字并
                // `Show(...,1)`，主 `.rat` 不重播入场（docs/159 §1）。`back_to_saveload_scene`
                // 在「已在 pfscr10.rat」时原地 `rescan_slots()`；`refresh_slot_text`
                // 对入场后重建的层直接给满不透明（Show(1)，非 SetEffect 300ms）。
                self.back_to_saveload_scene(SaveLoadMode::Save);
            }
            DialogAction::GoNext => {
                if self.overlay_mode {
                    // ★ docs/126：游戏内叠层（`\Exit(5)` eyecatch 的 108 → dialog go_next）
                    //   确认后回 suspended ADV —— 由 eyecatch 的 `next_requested`（原版
                    //   `flags |= 1`）在下一 tick 转 `SetEffect(2)` → Finished → 消费
                    //   deferred 继续 ADV。之前这条在 overlay 下走 `leave_via_history_or`
                    //   设置 `pending` 而从不产生 `OverlayExit`（宿主永远等不到返回）。
                    println!("             → 确认继续（叠层模式：淡出后回 ADV）");
                    self.overlay_exit_kind = Some(OverlayExit::BackToParent);
                    self.request_exit_with_fade();
                } else {
                    println!("             → 下一章（标题模式里没有章节推进，回标题）");
                    self.leave_via_history_or(DEFAULT_TITLE_SCENE.to_owned());
                }
            }
            DialogAction::RewindTo { .. } => {
                // ★ enhancement（原版没有）：Backlog「回跳」只属于 ADV 场景。
                //
                // 标题模式拿到它说明**接线错了**（标题没有 Backlog），
                // 所以这里明确说一句而不是静默忽略 —— 静默会让「点了是没反应」
                // 变成查不出来的问题。
                eprintln!("             → [DIALOG] RewindTo 只属于 ADV 的 Backlog，标题模式忽略");
            }
        }
    }

    /// 回到存档界面并重扫 11 槽（写盘之后）。
    ///
    /// # docs/159：原版写盘后**原地刷新**，不换场/不重播入场
    ///
    /// 玩家是在 `pfscr10.rat` 上点槽位 → 弹窗（模态属于同一个 `SceneState`，不压
    /// `history`）→ 确认写盘，所以 `self.scene` 本来就是 SAVELOAD 场景：走第一分支
    /// `rescan_slots()` 原地换表、下一帧重建文字层。原版 `sub_414A70`（Update）在
    /// 弹窗结果=1 时调 `sub_415CB0`，后者只 `sub_415940` 重建文字对象并 `Show(...,1)`，
    /// 主 `.rat` 不重置/不淡出、不发换场请求 —— 所以不能 `Pop`/`Replace`（那会加载
    /// 新 `.rat` 从 tick 0 重播淡入，见 docs/159 §1）。
    ///
    /// 下面的 `Pop`/`Replace` 只是异常状态的兜底（当前场景不是 `pfscr10.rat` 却执行了
    /// `SaveSlot` 动作 —— 正常按钮流程走不到）：`history` 栈顶是 `pfscr10.rat` 就弹栈，
    /// 否则 `Replace`，避免把这一层永远留在栈里。
    fn back_to_saveload_scene(&mut self, mode: SaveLoadMode) {
        let target = mode.scene_name().to_owned();
        if self.scene.name.eq_ignore_ascii_case(&target) {
            // 已经在存档界面：原地重扫（换场会重建状态，反而丢掉刚扫的表）。
            self.rescan_slots();
            return;
        }
        if self
            .history
            .last()
            .is_some_and(|p| p.eq_ignore_ascii_case(&target))
        {
            self.pending = Some(PendingJump::Pop(target));
        } else {
            self.pending = Some(PendingJump::Replace(target));
        }
    }

    /// 返回 `target`：历史栈里有它就弹栈，否则压栈换成它。
    ///
    /// # 为什么不是无条件 `Pop`
    ///
    /// 弹窗的 `return_scene` 可能**不是**上一级（例如直接 `--scene pfscr10.rat`
    /// 启动、`history` 为空，而取消要回标题）。无条件 `Pop` 在空栈上会
    /// 把标题从历史里删掉（`Vec::pop` 在空表上只是返回 `None`），
    /// 结果就是「点了否，还停在弹窗上」。
    fn leave_via_history_or(&mut self, target: String) {
        if target.eq_ignore_ascii_case(&self.scene.name) {
            println!("             （已经在这张场景，不重复加载）");
            return;
        }
        if self.history.last().is_some_and(|p| p.eq_ignore_ascii_case(&target)) {
            self.pending = Some(PendingJump::Pop(target));
        } else if self.history.iter().any(|p| p.eq_ignore_ascii_case(&target)) {
            self.pending = Some(PendingJump::Replace(target));
        } else {
            self.pending = Some(PendingJump::Push(target));
        }
    }

    // -----------------------------------------------------------------
    // CONFIG（`poscr01..04.rat`，33 按钮 + `%sl` 锁定态 + `GAS1` 读写）
    // -----------------------------------------------------------------

    /// 设置界面上的一个按钮（`10..=43`）。
    fn on_config_button(&mut self, button_id: i32) {
        let Some(mut session) = self.config.take() else {
            eprintln!("  [CONFIG] 会话不存在（不是从 `enter_submode` 进来的？），按钮 {button_id} 忽略");
            return;
        };
        let outcome = session.on_button(button_id);
        match outcome {
            ConfigOutcome::Updated {
                preview,
                locked_buttons,
            } => {
                // 先刷画面上那批 `%sl`，再试听 —— 顺序反了的话
                // 玩家会先听到声音、后看到高亮（体感上像卡了一帧）。
                session.sync_button_locks(&mut self.button_mgr);
                if !self.audio_silent {
                    crate::audio::apply_gas_settings(&session.editing().settings);
                }
                let editing = session.editing();
                println!(
                    "  [CONFIG] 按钮 {button_id} → 已改；{} 个按钮处于 %sl；音量 A/B/C = {}/{}/{}（{}）",
                    locked_buttons.len(),
                    editing.settings.volume_a,
                    editing.settings.volume_b,
                    editing.settings.volume_c,
                    if session.is_dirty() { "有改动" } else { "与进入时相同" }
                );
                if let Some(kind) = preview {
                    match self.config_preview.as_mut() {
                        Some(audio) => {
                            let started = audio.play(kind);
                            println!(
                                "  [CONFIG] 试听 {}{}",
                                kind.file_name(),
                                if started { "" } else { "（无容器，静默）" }
                            );
                        }
                        None => println!("  [CONFIG] 试听不可用（没有播放器）"),
                    }
                }
                self.config = Some(session);
            }
            ConfigOutcome::ConfirmAndSave(gas1) => {
                println!(
                    "  [CONFIG] 确定：进入前 A/B/C = {}/{}/{} → 现在 A/B/C = {}/{}/{}",
                    session.original().settings.volume_a,
                    session.original().settings.volume_b,
                    session.original().settings.volume_c,
                    gas1.settings.volume_a,
                    gas1.settings.volume_b,
                    gas1.settings.volume_c
                );
                if !self.audio_silent {
                    crate::audio::apply_gas_settings(&gas1.settings);
                }
                let path = session.path().cloned().unwrap_or_else(|| self.settings_file());
                self.pending_config_revert = None;
                self.pending_config_save = Some((path, gas1));
                self.close_config();
                if !(self.play_anims && self.fade_out_target > self.rest_tick) || self.exit_requested
                {
                    self.flush_pending_config_save();
                }
            }
            ConfigOutcome::CancelAndRevert(gas1) => {
                println!(
                    "  [CONFIG] 取消：不写盘，退场后恢复进入前的设置（音量 A/B/C = {}/{}/{}）",
                    gas1.settings.volume_a, gas1.settings.volume_b, gas1.settings.volume_c
                );
                self.pending_config_save = None;
                self.pending_config_revert = Some(gas1);
                // 与原版一致：不写盘直接退场，保留当前画面按钮态播完 fade_out，不在退出前视觉回跳。
                self.close_config();
                if !(self.play_anims && self.fade_out_target > self.rest_tick) || self.exit_requested
                {
                    self.flush_pending_config_revert();
                }
            }
            ConfigOutcome::Blocked { button_id, why } => {
                println!("  [CONFIG] 按钮 {button_id} 已禁用（{why}），忽略");
                self.config = Some(session);
            }
            ConfigOutcome::Ignored => {
                println!("  [CONFIG] 按钮 {button_id} 不归设置界面管（原版是空返回），忽略");
                self.config = Some(session);
            }
        }
    }

    /// 退场动画播完后把取消前备份的 `GAS1` 还原到运行期音频。
    fn flush_pending_config_revert(&mut self) {
        let Some(gas1) = self.pending_config_revert.take() else {
            return;
        };
        if !self.audio_silent {
            crate::audio::apply_gas_settings(&gas1.settings);
        }
    }

    /// 清空返回栈与挂起模态弹窗（`GoTitle` 回标题时的 `[app+0x31C] = (8,1,1,1)` 清栈语义）。
    fn clear_scene_stack(&mut self) {
        self.history.clear();
        self.pending_modal = None;
        self.modal_resolution = None;
        if let Some(closed) = self.modal.take() {
            closed.collect_all_texture_ids(&mut self.stale_textures);
        }
    }

    /// 退场动画播完后把点 42 提交的 `GAS1` 真正落盘。
    fn flush_pending_config_save(&mut self) {
        let Some((path, gas1)) = self.pending_config_save.take() else {
            return;
        };
        match gas1_io::save_gas1(&path, &gas1) {
            Ok(()) => println!(
                "  [CONFIG] 确定：已写入 {}（{} 字节）",
                path.display(),
                std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
            ),
            Err(e) => eprintln!("  [CONFIG] 确定：写盘失败（设置未保存）：{e}"),
        }
    }

    /// 离开设置界面：停试听，回上级（无上级则退出窗口）。
    fn close_config(&mut self) {
        if let Some(audio) = self.config_preview.take() {
            let counts = audio.counts();
            audio.request_stop_all();
            println!(
                "  [CONFIG] 停试听（请求 {} 次 / 实际起播 {} 次）",
                counts.0, counts.1
            );
            for why in audio.diagnostics() {
                eprintln!("  [CONFIG] {why}");
            }
        }
        self.config = None;
        match self.history.last().cloned() {
            Some(parent) => {
                println!("  [CONFIG] → 返回上级 {parent}");
                self.pending = Some(PendingJump::Pop(parent));
            }
            None => {
                // ★ docs/139 §3：游戏内 CONFIG（`OpenAdvOverlay`）的 `history` 是空的。
                // 之前这里直接 `exit_requested = true` → 宿主立刻 `OverlayBackToAdv`
                // → 设置界面（`poscr01..04.rat`，`fade_out=55`）没有播 `SetEffect(2)`
                // 就被硬切回 ADV。原版是同一个 `CGRatObj` 退出必然先淡出到黑；
                // 所以根叠层也走 `request_exit_with_fade`（与 SAVELOAD 根叠层 Esc 同一条
                // 通道，`overlay_exit_kind` 缺省即 `BackToParent`）；`play_anims=false`
                // 的定格预览仍退到直接退出（`request_exit_with_fade` 的 else 支）。
                println!("  [CONFIG] → 无上级场景，播退场后退出（SetEffect(2)）");
                if self.overlay_mode {
                    self.overlay_exit_kind = Some(OverlayExit::BackToParent);
                }
                self.request_exit_with_fade();
            }
        }
    }

    // -----------------------------------------------------------------
    // ALBUM（`pxscr00..09.rat` + `Album.tbl` + 底部栏 + 放大看图 + BGM）
    // -----------------------------------------------------------------

    /// 鉴赏界面的一个按钮（主场景 `180..194` + 底部栏 `195..200`）。
    fn on_album_button(&mut self, button_id: i32) {
        let Some(mut album) = self.album.take() else {
            eprintln!("  [ALBUM] 状态机不存在（`Album.tbl` 读不到），按钮 {button_id} 忽略");
            return;
        };
        let old_page = album.page();
        let old_bgm = album.bgm_index();
        let old_page_thumbs: Vec<(usize, String)> = album
            .current_page_slots()
            .into_iter()
            .enumerate()
            .filter_map(|(i, e)| e.map(|entry| (i, entry.thumb.clone())))
            .collect();
        let action = album.on_button(button_id);
        if self.play_anims {
            if let Some(bar) = self.album_bar.as_mut() {
                if album.page() != old_page && matches!(action, AlbumAction::Ignored) {
                    bar.prev_page_thumbs = old_page_thumbs;
                    bar.page_fade_secs = 0.0;
                }
                if album.bgm_index() != old_bgm {
                    bar.prev_bgm_index = Some(old_bgm);
                    bar.bgm_fade_secs = 0.0;
                }
            }
        }
        let keep = self.apply_album_action(&mut album, action);
        if keep {
            self.album = Some(album);
        }
        // 视图可能变了（进/出放大、翻页、换分类）→ 叠加层要重新准备。
        self.gpu_prepared = false;
    }

    /// 执行一个 [`AlbumAction`]。返回 `true` = 保留状态机（几乎总是）。
    fn apply_album_action(&mut self, album: &mut AlbumState, action: AlbumAction) -> bool {
        match action {
            AlbumAction::Ignored => {
                println!("  [ALBUM] （当前视图对这个按钮无动作）");
            }
            AlbumAction::LoadRat { name } => {
                let (page, pages) = (album.page(), album.page_count());
                println!(
                    "  [ALBUM] → 换主场景 {name}（视图 {:?} / 第 {} 页，共 {} 页；                     状态机上的当前页是 {}；保留 AlbumState / BGM / history）",
                    album.view(),
                    page + 1,
                    pages.max(1),
                    album.current_rat()
                );
                if let Some(bar) = self.album_bar.as_mut() {
                    bar.page_revealed = !self.play_anims;
                    bar.page_reveal_secs = if self.play_anims { 0.0 } else { 0.2 };
                    bar.prev_page_thumbs.clear();
                }
                self.pending = Some(PendingJump::Replace(name));
            }
            AlbumAction::ShowCg { asset_name } => {
                println!("  [ALBUM] → 放大看图 {asset_name}（隐藏底部栏）");
            }
            AlbumAction::HideCg => {
                println!("  [ALBUM] → 退出放大看图（恢复底部栏）");
                if self.play_anims {
                    if let Some(z) = self.album_zoom.as_mut() {
                        z.fading_out = true;
                        z.fade_secs = 0.0;
                        if let Some((prev_id, _)) = z.prev.take() {
                            if prev_id != TextureId(u32::MAX) {
                                self.stale_textures.push(prev_id);
                            }
                        }
                    }
                } else if let Some(z) = self.album_zoom.take() {
                    z.collect_texture_ids(&mut self.stale_textures);
                }
            }
            AlbumAction::PlayMovie { movie_id, label } => {
                // 原版 `Album` 的 `0x407E6B`：`call RequestScene(9, 2, 0x10000 | movie_id)`
                // （docs/97 §4.2 / docs/113 A3）。type 9 = movie director；sub=2 = 压栈
                // （保留鉴赏 director），arg3 低 16 位 = `movie.tbl` id（**直接相等**）。
                // `album` 状态机在 `on_album_button` 里 `self.album = Some(album)` 保留，
                // 影片结束（播完 / Esc）后只需丢掉 `self.movie` 就回到原鉴赏页。
                println!(
                    "  [ALBUM] → Movie 条目 {label}（movie_id = {movie_id}）：RequestScene(9, 2, 0x10000 | {movie_id}) → 全屏播放"
                );
                self.start_movie(i64::from(movie_id), "ALBUM Movie");
            }
            AlbumAction::Bgm(event) => self.apply_album_bgm(event),
            AlbumAction::ExitToTitle => {
                println!("  [ALBUM] → 返回标题（停 BGM）");
                if let Some(mut bgm) = self.album_bgm.take() {
                    bgm.stop();
                    let (started, stops) = bgm.counts();
                    println!(
                        "  [ALBUM] BGM 已停（起播 {started} 次 / 停止 {stops} 次；                         容器可用 = {}，循环 = {}）",
                        bgm.has_container(),
                        bgm.looping()
                    );
                    for why in bgm.diagnostics() {
                        eprintln!("  [ALBUM] {why}");
                    }
                }
                if let Some(z) = self.album_zoom.take() {
                    z.collect_texture_ids(&mut self.stale_textures);
                }
                self.leave_via_history_or(DEFAULT_TITLE_SCENE.to_owned());
            }
        }
        true
    }

    /// 底部 BGM 栏动作 → 真实播放（`0x0040A250` 的五条分支）。
    fn apply_album_bgm(&mut self, event: AlbumBgmEvent) {
        let Some(player) = self.album_bgm.as_mut() else {
            println!("  [ALBUM] BGM 播放器不可用，忽略 {:?}", event);
            return;
        };
        match event {
            AlbumBgmEvent::Play { index, ref wav }
            | AlbumBgmEvent::Prev { index, ref wav }
            | AlbumBgmEvent::Next { index, ref wav } => {
                // `Prev` / `Next` 与 `Play` 对播放器是同一件事：
                // 先收旧的、再起新的（`play_track` 内部已处理换曲）。
                let started = if matches!(event, AlbumBgmEvent::Play { .. })
                    && player.is_paused()
                    && player.current_track() == Some(index)
                {
                    player.resume();
                    true
                } else {
                    player.play_track(index, wav)
                };
                println!(
                    "  [ALBUM] BGM 曲目 {index}（{}）→ {wav}（{}；当前曲目 {:?}，在播 = {}）",
                    player
                        .current_track()
                        .map(|i| format!("第 {} 首", i + 1))
                        .unwrap_or_else(|| "未选".to_owned()),
                    if started { "起播" } else { "无容器，静默降级" },
                    player.current_track(),
                    player.is_playing()
                );
                for why in player.diagnostics() {
                    eprintln!("  [ALBUM] {why}");
                }
                self.gpu_prepared = false;
                if let Some(bar) = self.album_bar.as_mut() {
                    bar.buttons.enable_button(196, true);
                    bar.buttons.lock_button(196, true);
                    bar.buttons.enable_button(197, true);
                }
            }
            AlbumBgmEvent::Pause => {
                // `sub_40A0A0` (`0x40A0A0`): 暂停时 `EnableRatButton(196, 0)` 切到 `%sb`
                // （`pxbtn01b.tan` 7 帧呼吸模糊动画），同时保持可点击以在下次点击时恢复播放。
                player.pause();
                if let Some(bar) = self.album_bar.as_mut() {
                    bar.buttons.enable_button(196, false);
                }
                println!("  [ALBUM] BGM 暂停（挂起播放，保留位置）");
            }
            AlbumBgmEvent::Stop => {
                // `sub_40A6C0` (`0x40A6C0`): 停止时 `LockRatButton(196, 0)` + `EnableRatButton(196, 1)` + `EnableRatButton(197, 0)`。
                player.stop();
                if let Some(bar) = self.album_bar.as_mut() {
                    bar.buttons.lock_button(196, false);
                    bar.buttons.enable_button(196, true);
                    bar.buttons.enable_button(197, false);
                }
                println!("  [ALBUM] BGM 停止");
            }
            AlbumBgmEvent::Loop { looping } => {
                player.set_looping(looping);
                if let Some(bar) = self.album_bar.as_mut() {
                    bar.buttons.lock_button(199, looping);
                }
                println!(
                    "  [ALBUM] BGM 循环 → {looping}（只影响下一次起播，与原版 PlayWave flags 一致）"
                );
            }
        }
    }

    // -----------------------------------------------------------------
    // SAVELOAD（`pfscr00.rat` / `pfscr10.rat` + 11 槽 + 弹窗闭环）
    // -----------------------------------------------------------------

    /// 存取档界面的一个按钮（`210..220` / `230..240` / `222` / `242`）。
    fn on_saveload_button(&mut self, button_id: i32) {
        let Some(mode) = SaveLoadMode::from_scene_name(&self.scene.name) else {
            return;
        };
        let table = self.slots.clone().unwrap_or_else(SlotTable::empty);
        let Some(decision) = saveload::decide(mode, &table, button_id) else {
            println!(
                "按钮 {button_id} → SAVELOAD 未映射槽位（空返回，原版跳表里也是空）"
            );
            return;
        };
        let return_scene = self
            .history
            .last()
            .cloned()
            .unwrap_or_else(|| DEFAULT_TITLE_SCENE.to_owned());
        match decision {
            SaveLoadDecision::AskLoad { slot } => {
                println!(
                    "按钮 {button_id} → 读档槽 {}（{}）：弹 {}",
                    slot + 1,
                    saveload::slot_file_name(slot),
                    DialogKind::Load.rat_name()
                );
                self.open_dialog(DialogKind::Load, DialogAction::LoadSlot { slot }, return_scene);
            }
            SaveLoadDecision::AskOverwrite { slot } => {
                println!(
                    "按钮 {button_id} → 覆盖槽 {}（{}）：弹 {}",
                    slot + 1,
                    saveload::slot_file_name(slot),
                    DialogKind::Overwrite.rat_name()
                );
                self.open_dialog(
                    DialogKind::Overwrite,
                    DialogAction::SaveSlot {
                        slot,
                        overwrite: true,
                    },
                    return_scene,
                );
            }
            SaveLoadDecision::AskSaveNew { slot } => {
                println!(
                    "按钮 {button_id} → 存档到空槽 {}（{}）：弹 {}",
                    slot + 1,
                    saveload::slot_file_name(slot),
                    DialogKind::Save.rat_name()
                );
                self.open_dialog(
                    DialogKind::Save,
                    DialogAction::SaveSlot {
                        slot,
                        overwrite: false,
                    },
                    return_scene,
                );
            }
            SaveLoadDecision::ReturnToParent => {
                println!("按钮 {button_id} → SAVELOAD 返回上级（docs/95 §2.2 sub_415EC0）");
                match self.history.last().cloned() {
                    Some(parent) => self.pending = Some(PendingJump::Pop(parent)),
                    None => {
                        println!("             → 无上级场景，播退场关闭当前存取档窗口");
                        self.request_exit_with_fade();
                    }
                }
            }
            SaveLoadDecision::DisabledEmptySlot { slot } => {
                println!(
                    "按钮 {button_id} → 读档模式空槽 {} 是禁用的（%sb），忽略",
                    slot + 1
                );
            }
        }
    }

    /// 按 `buttonID` 查目标资源。**纯查表，不碰 GPU**，所以能单元测试。
    pub(super) fn route_for_button(&self, button_id: i32) -> JumpReport {
        let Some(request) = router::title_button_target(button_id) else {
            return JumpReport {
                button_id,
                kind: "(无此按钮)",
                kind_id: 0,
                variant: None,
                error: Some(format!("标题菜单没有 buttonID {button_id}")),
                entry: None,
            };
        };
        let variant = request.dialog.map(router::DialogVariant::key);
        // 走 `title_button_rat`（而不是自己再拼一遍 resolve）：
        // 画面上按回车与 `--route` 必须是**同一条**代码路径，
        // 否则「命令行说会去 A、真按下去去了 B」这类问题会躲过验收。
        match router::title_button_rat(button_id) {
            Ok(path) => JumpReport {
                button_id,
                kind: request.kind.entry_name(),
                kind_id: request.kind.id(),
                variant,
                error: None,
                entry: path.entry().map(str::to_owned),
            },
            Err(e) => JumpReport {
                button_id,
                kind: request.kind.entry_name(),
                kind_id: request.kind.id(),
                variant,
                error: Some(e.to_string()),
                entry: None,
            },
        }
    }

    /// 玩家按了「退出」按钮没有。宿主读它决定要不要关窗。
    ///
    /// 读一次就清位：`windowed_title` 每帧都会问，不清的话会反复请求退出
    /// （虽然 `ExitHandle` 是幂等的，但语义上「我处理掉了」应该体现出来）。
    pub(super) fn take_exit_request(&mut self) -> bool {
        std::mem::take(&mut self.exit_requested)
    }

    /// 游戏内叠层（`SAVELOAD` / `CONFIG` / `DIALOG`）是否已请求退出，并返回目标去向。
    pub(super) fn take_overlay_exit(&mut self) -> Option<OverlayExit> {
        if self.take_exit_request() {
            Some(self.overlay_exit_kind.take().unwrap_or(OverlayExit::BackToParent))
        } else {
            None
        }
    }

    /// 标记当前 `SceneState` 是否作为游戏内叠层运行。
    pub(super) fn set_overlay_mode(&mut self, overlay: bool) {
        self.overlay_mode = overlay;
    }

    /// 预设游戏内叠层退出时的目标去向（例如 `Dialog` 预设 `BackToParent`）。
    pub(super) fn set_overlay_exit_kind(&mut self, kind: Option<OverlayExit>) {
        self.overlay_exit_kind = kind;
    }

    /// 取走叠层对话框的结论（`1` = 确认 / `2` = 取消），一次性。
    ///
    /// 宿主 `title::windowed_game` 的 `OverlayBackToAdv` 在把 suspended ADV 放回时取走，
    /// 并经 `AdvSession::on_overlay_dialog_result` 写回过场（`0x404BEA` 的等价物）。
    /// 非对话框叠层（Load/Save/Config）没有结论 ⇒ `None`。
    pub(super) fn take_overlay_dialog_result(&mut self) -> Option<u32> {
        self.overlay_dialog_result.take()
    }

    /// 注入来自 `ADV` 的实时进度快照，供游戏内 `SAVELOAD` 写盘。
    ///
    /// 顺带把快照里的进度标记（`unknown_18[0..=2]`）抽出来存进
    /// [`Self::pending_save_mark`] —— 这样「有完整快照」和「只有标题模式的时间」
    /// 两条路径在写档时读的是同一处，不必各自判断。
    pub(super) fn set_save_snapshot(&mut self, snapshot: fmt_save::ProgressSave) {
        self.pending_save_mark = Some(snapshot.mark());
        self.pending_save_snapshot = Some(Box::new(snapshot));
    }

    /// 只注入进度标记（没有完整快照时用）。
    ///
    /// 典型的调用方是宿主：进 `SAVELOAD` 前从 `ADV` 读出 `w098/w102/w101`
    /// 换算成 [`fmt_save::SaveProgressMark`] 交进来。标题模式下没人调它，
    /// 于是写档时标记为 0 并打警告（见 `make_minimal_progress_snapshot` 的文档）。
    pub(super) fn set_save_mark(&mut self, mark: fmt_save::SaveProgressMark) {
        self.pending_save_mark = Some(mark);
    }

    /// 当前写档会用到的进度标记（还没有任何来源时是 [`fmt_save::SaveProgressMark::ZERO`]）。
    pub(super) fn save_mark(&self) -> fmt_save::SaveProgressMark {
        self.pending_save_mark.unwrap_or(fmt_save::SaveProgressMark::ZERO)
    }

    /// 直接设置当前独立弹窗场景（如 `pdscr03.rat`）的 `PendingDialog`，不额外叠模态。
    pub(super) fn set_pending_dialog(
        &mut self,
        kind: DialogKind,
        action: DialogAction,
        return_scene: impl Into<String>,
    ) {
        self.pending_dialog = Some(PendingDialog::new(kind, action, return_scene));
    }

    /// 标记 `CONFIG` 的打开来源（标题菜单 vs 游戏内）。
    pub(super) fn set_config_origin(&mut self, origin: ConfigOrigin) {
        self.config_origin = origin;
    }

    pub(super) fn is_fading_out_to_exit(&self) -> bool {
        self.pending_exit
    }

    /// 本界面此刻是不是正在「离开鉴赏」的退场里（主场景 → **非** `pxscrNN` 目标）。
    ///
    /// # 为什么判据是「目标的 `.rat`」而不是「底栏在不在」
    ///
    /// 页内换图（`pxscr02 → pxscr03`，按钮 `180..185` / 翻页）在主场景上也是
    /// 同一套淡出，但底部栏与全屏遮罩是**界面外壳**：原版换页时它们常驻
    /// （`docs/97` §4.2 的 `0x7400` 只切显隐，没有 `SetEffect(2)`），
    /// 只有真正退出鉴赏才会被 `0x40B1C0` 一起发退场。
    ///
    /// 所以这条判据只回答「这一跳是离开还是页内换图」，数值本身在
    /// [`Self::exit_fade_tick`] 里从**已加载的层**算。
    fn album_exit_in_progress(&self) -> bool {
        super::album::is_album_scene(&self.scene.name)
            && self
                .pending
                .as_ref()
                .is_some_and(|jump| !super::album::is_album_scene(jump.target()))
    }

    /// 退场的**切换点**：本界面所有联动层里最大的 `fade_out` tick。
    ///
    /// # 原版依据（机器码，不是猜测）
    ///
    /// 鉴赏退出（按钮 `200` = `0xC8`）在 `0x40B44C` 处 `cmp edi,0xc8`，命中后
    /// `0x40B47F call 0x40B1C0`；`0x40B1C0` 的循环体 `0x40B1E8`..`0x40B1FD`
    /// 对 `this+0x14` 向量里**每个对象句柄**逐个 `push 0 / push 0 / push 0 /
    /// push 2 / push 句柄`，再 `call [0x4D30B8]`（= `SetEffect(句柄, 2, 0, 0, 0)`）。
    /// ⇒ 每一层按**自己的** `.rat` `fade_out` 退场，切场必须等最慢的那层播完。
    ///
    /// 实测 ALBUM 三层（`tools/probe_rat.py`）：
    /// `pxscr02` 70 / `pxscr00` 105 / `pxscr01` 105 ⇒ 切换点 **105**。
    /// 之前取主场景自己的 70，于是切场那帧遮罩 `pxeff00.prm` 的 α 只到
    /// **70/255 ≈ 27%**，接着标题从 tick 0 起（`pteff01` α=FF）——
    /// 玩家看到的就是「还没淡完就硬切到全黑」。
    ///
    /// # 为什么不是硬编码
    ///
    /// 数值全部来自**已加载的层**：底部栏 `bar.scene.rat` 与遮罩 `bar.mask.rat`
    /// 各自的 `end_tick()`（= `fade_out`，为 0 时退到 `frame-1`）。
    /// 少了任何一层（遮罩读不到 / 底栏没加载 / 不是鉴赏界面）就自动退回主场景，
    /// 单层界面因此**行为完全不变**。
    fn exit_fade_tick(&self) -> u32 {
        let own = self.fade_out_target;
        // 只有**真的在画**的层才参与：放大看图时底栏与遮罩被 `0x7400(4)` 隐藏，
        // 它们不画，也就不该把界面切换点拖到 105。
        if !self.album_exit_in_progress() || !self.album_bar_visible() {
            return own;
        }
        let Some(bar) = self.album_bar.as_ref() else {
            return own;
        };
        let mut tick = own.max(layer_fade_out_tick(&bar.scene.rat, bar.rest_tick));
        if let Some(mask) = bar.mask.as_ref() {
            // 遮罩没有自己的时间轴（它与主场景共用 `self.tick`，见 [`Self::sprites`]），
            // 所以这里只需要它的 `fade_out`：`end_tick()` 已经是那个值。
            tick = tick.max(mask.rat.end_tick());
        }
        tick
    }

    /// 退场还没播完 —— `apply_pending` 那两道门禁的**唯一**判据。
    ///
    /// 「退出窗口 / 新游戏」与「换场」两条路本来各写了一遍
    /// `play_anims && fade_out_target > rest_tick && tick < fade_out_target`；
    /// 现在终点换成 [`Self::exit_fade_tick`]，判据收在一处，
    /// 免得两边对「等谁播完」给出不同答案。
    fn waiting_for_exit_fade(&self) -> bool {
        let exit_tick = self.exit_fade_tick();
        self.play_anims && exit_tick > self.rest_tick && self.tick < exit_tick
    }

    /// 起播退场：把时间轴从静止帧往后放，并把毫秒累加器**锚到当前 tick**。
    ///
    /// 三个入口（退出 / 新游戏 / 换场）原本各抄了一份这四行；抽出来之后
    /// 「退场从哪一帧起播」只有一处定义（`docs/01` 事故 7 的
    /// 「同一判据写两遍」）。幂等：已经在退场里就什么都不做。
    fn begin_fade_out(&mut self) {
        if self.fading_out {
            return;
        }
        self.fading_out = true;
        self.playing = true;
        self.tick = self.tick.max(self.rest_tick);
        let ms_per_frame = self.scene.rat.millis_per_frame().unwrap_or(16).max(1);
        self.elapsed_secs = (self.tick as f32) * (ms_per_frame as f32) / 1000.0;
        // ★ docs/167：`SetEffect(2)` 的退场分支（`Iks2DGrp.dll` `0x620947D7..0x620947F4`）
        // 先 `push 0; call 0x62092F60(btnmgr, 0)` → `sub_62093AE0`(KillFocus) 清掉焦点位，
        // 并把 `g_mouse_flags |= 8`（`0x62094805`）屏蔽全部鼠标/键盘。所以淡出开始的第一帧起
        // 画面上就不该再有任何焦点 `%sf`（回退到 Blocked > Locked > Normal）。
        // 以前这里只置 `fading_out` 拦输入、不清焦点，鼠标点完/键盘选完的 `%sf`
        // 会跟着整段退场淡出一路画到切场。
        self.button_mgr.clear_focus();
        // ALBUM 的底栏是**独立的** `CGRatObj`：只有真正离开鉴赏（`0x40B1C0` 对逐层
        // `SetEffect(2)`）时它的按钮管理器才被禁、焦点才清；页内换图（主场景单独
        // `SetEffect(2)`）时底栏常驻不退场（docs/98 §6），它的焦点不能跟着清。
        if self.album_exit_in_progress() {
            if let Some(bar) = self.album_bar.as_mut() {
                bar.buttons.clear_focus();
            }
        }
    }

    /// 模态弹窗（`self.modal` 里的独立 `SceneState`）开始播自己的 `SetEffect(2)` 淡出。
    ///
    /// `sub_40DE20`（`DIALOG::OnMsg`）在 `0x40DE5F` 对弹窗 `.rat` 调
    /// `CGMan::SetEffect(handle, 2, 0, 0, 0)`；引擎侧 `CGRatObj::SetEffect(2)`
    /// （`Iks2DGrp.dll` `0x620947D7..0x62094805`）先
    /// `push 0; call 0x62092F60(btnmgr, 0)` → `sub_62093AE0` KillFocus，并置
    /// `g_mouse_flags |= 8`。所以弹窗退场淡出的第一帧起就不该再画它的 `%sf`
    /// （Blocked/Locked 仍保留，`sub_620932A0` 只在解禁时重算）。
    ///
    /// 与父场景的 [`Self::begin_fade_out`] 分开：弹窗的 `.rat`、`rest_tick`、`fade_out_target`
    /// 是它自己的，而且弹窗不进 `pending`/`fading_out` 的换场通道，只有自己的
    /// `modal.fading_out` 门。两个入口的「清焦点」是同一原版调用点的两次落地。
    fn begin_modal_fade_out(&mut self) {
        self.fading_out = true;
        self.button_mgr.clear_focus();
        self.playing = true;
        self.tick = self.tick.max(self.rest_tick);
        let ms_per_frame = self.scene.rat.millis_per_frame().unwrap_or(16).max(1);
        self.elapsed_secs = (self.tick as f32) * (ms_per_frame as f32) / 1000.0;
    }

    /// 该不该先播「标题收场淡出」到黑帧，再执行动作。
    ///
    /// 三个入口共用同一个判据：退出（[`Self::request_exit_with_fade`]）、
    /// 新游戏（[`Self::request_new_game_with_fade`]）、换场（`PendingJump`）。
    ///
    /// 判据取 [`Self::exit_fade_tick`]（= 所有联动层里最大的 `fade_out`）：
    /// 只要**还有任何一层**没播完，就必须先播完再切。
    /// `rest_tick` 是「正常静止画面」的 tick，退场终点必须排在它之后才有得播。
    fn should_fade_to_black(&self) -> bool {
        self.play_anims && self.exit_fade_tick() > self.rest_tick
    }

    /// 「新游戏」也要先播淡出再走 —— 与 [`Self::request_exit_with_fade`] 同一条通道。
    ///
    /// 玩家报告：「点新游戏会突然变黑；读档/设置/鉴赏都是逐渐变黑的」。
    /// 那三个按钮走 `PendingJump`（会先播到 `fade_out_target` 黑帧），
    /// 退出走 `request_exit_with_fade`（同样先播黑），
    /// **只有新游戏当场结束**——所以只有它看起来是「突然变黑」。
    fn request_new_game_with_fade(&mut self) {
        if self.should_fade_to_black() {
            self.pending_exit = true;
            self.pending_new_game = true;
            self.begin_fade_out();
        } else {
            // 数据里没有可播的淡出帧：直接生效（与原来行为一致，不会卡死）
            self.exit_requested = true;
            self.new_game_requested = true;
        }
    }

    fn request_exit_with_fade(&mut self) {
        if self.should_fade_to_black() {
            self.pending_exit = true;
            self.begin_fade_out();
        } else {
            self.exit_requested = true;
        }
    }

    /// 玩家按了「新游戏」按钮没有。宿主读它决定关窗后要不要接着跑 ADV。
    ///
    /// 形状与 [`Self::take_exit_request`] 完全相同（读一次就清位），理由也相同：
    /// `windowed_title` 每帧都会问，不清的话会反复请求。
    ///
    /// # 为什么用「读一次就清位」而不是一个纯读的 getter
    ///
    /// 「我处理掉了」这件事必须体现在状态里。纯 getter 的话，
    /// 「谁负责消费这个请求」就没有答案 —— 这正是 `docs/01` 第 13 条
    /// 「同一判据写两遍」的事故形状。
    pub(super) fn take_new_game_request(&mut self) -> bool {
        std::mem::take(&mut self.new_game_requested)
    }

    /// `pending_exit` 淡出播完（`tick >= exit_fade_tick`，画面已到黑帧）之后的收尾。
    ///
    /// 调用点只有 [`Self::apply_pending`]（无 GPU 的单测直接调它，见 `tests.rs`
    /// 的 `saveload_load_*` 两条），所以三种收尾只在这里定义一次：
    ///
    /// * **读档**（`docs/139`）：`sub_415EC0` 的 `SetEffect(2)` 刚播完、`.rat` 发
    ///   `18501` 且 `IsShow==0` 的这一刻，原版 `sub_416030` 才发请求建 ADV 节点。
    ///   这里把淡出期间寄存在 `pending_load_save` 的读档结果交给 `loaded_save`
    ///   （宿主 `take_loaded_save()` 下一拍 `StartAdv` / `OverlayLoadSave`，两条
    ///   分支各自 `release_gpu`）。**不置 `exit_requested`** —— 否则宿主先走关窗分支。
    /// * **新游戏**：置 `new_game_requested`（见下方事故注释：不许置 `exit_requested`）。
    /// * **退出窗口**：置 `exit_requested`（调用方随后释放贴图并返回 `Freed`）。
    pub(super) fn finish_exit_fade(&mut self) -> ExitFadeOutcome {
        self.pending_exit = false;
        let was_new_game = std::mem::take(&mut self.pending_new_game);
        self.pending = None;
        self.flush_pending_config_save();
        self.flush_pending_config_revert();
        if let Some(loaded) = self.pending_load_save.take() {
            self.loaded_save = Some(loaded);
            return ExitFadeOutcome::LoadDelivered;
        }
        if was_new_game {
            // 淡出播完了，这才是「新游戏」真正生效的时刻。
            //
            // ⚠ **不许**置 `exit_requested`，也**不许**在这里释放贴图。
            //
            // 帧回调的判据是 `if take_exit_request() { exiter.request_exit(); }
            // else if take_new_game_request() { PhaseTransition::StartAdv { .. } }`
            // —— 两者是 `else if`。第一版这里把两个标志都置了，于是命中的是
            // 关窗分支：`StartAdv` 永远走不到，窗口关了而 `saw_new_game`
            // 还是 false ⇒ 结局判成 `Quit` ⇒ **玩家看到的是「点新游戏直接闪退」**。
            //
            // 新游戏的正确收尾是「同窗无缝切到 ADV」：
            // `StartAdv` 分支自己会调 `state.release_gpu(renderer)` 释放贴图。
            self.new_game_requested = true;
            return ExitFadeOutcome::NewGame;
        }
        self.exit_requested = true;
        ExitFadeOutcome::Quit
    }

    /// 若排着换场请求，就现在换掉。返回 `true` = 场景已变。
    ///
    /// 由 `on_input` 与 `on_frame` 各自在拿到 `Renderer` 之后调用一次。
    /// 两个都调是**故意的**：`on_frame` 每帧都会跑，`on_input` 只在有事件时跑；
    /// 只在 `on_input` 里调的话，若这次按键恰好是这一帧最后一个事件，
    /// 换场就要等下一帧 —— 用户看到的是「按了没反应，过一会儿才切」。
    ///
    /// 失败时**保持当前场景不动**，并打印原因。半截换场（新场景没加载完
    /// 就把旧的丢掉）会留下一个空画面，比不换更糟。
    pub(super) fn apply_pending(&mut self, renderer: &mut Renderer) -> PendingResult {
        self.flush_stale_textures(renderer);
        if let Some(modal) = self.modal.as_ref() {
            if modal.fading_out && modal.tick >= modal.fade_out_target {
                if let Some(closed) = self.modal.take() {
                    let mut ids = Vec::new();
                    closed.collect_all_texture_ids(&mut ids);
                    for id in ids {
                        renderer.free_texture(id);
                    }
                }
                if let Some(res) = self.modal_resolution.take() {
                    self.apply_dialog_resolution_modal(res);
                }
                return PendingResult::Switched;
            }
        }
        if let Some(rat_name) = self.pending_modal.take() {
            match self.load_scene_cached(&rat_name, renderer) {
                Ok(loaded) => {
                    let mut m = SceneState::new(loaded, None, self.play_anims);
                    m.play_anims = self.play_anims;
                    m.started = Some(Instant::now());
                    m.cached_assets = self.cached_assets.clone();
                    self.modal = Some(Box::new(m));
                    return PendingResult::Switched;
                }
                Err(e) => {
                    eprintln!("加载弹窗 {rat_name} 失败：{e}");
                    self.pending_dialog = None;
                }
            }
        }
        if self.pending_exit {
            if self.waiting_for_exit_fade() {
                return PendingResult::Nothing;
            }
            match self.finish_exit_fade() {
                ExitFadeOutcome::LoadDelivered | ExitFadeOutcome::NewGame => {
                    return PendingResult::Nothing;
                }
                ExitFadeOutcome::Quit => {
                    let mut ids = Vec::new();
                    self.collect_all_texture_ids(&mut ids);
                    for id in ids {
                        renderer.free_texture(id);
                    }
                    return PendingResult::Freed;
                }
            }
        }
        let Some(ref _jump_ref) = self.pending else {
            return PendingResult::Nothing;
        };
        // `CGRatObj::SetEffect(2)` (`0x620947B0`): 退场从 `fade_in` 跳起，播至 `fade_out`
        //
        // 终点取 [`Self::exit_fade_tick`]（所有联动层里最大的 `fade_out`），
        // 不是主场景自己的：`ALBUM` 退出时遮罩 `pxscr01` 要播到 105 才全黑。
        if self.play_anims && self.exit_fade_tick() > self.rest_tick {
            self.begin_fade_out();
        }
        if self.waiting_for_exit_fade() {
            return PendingResult::Nothing;
        }
        let Some(jump) = self.pending.take() else {
            return PendingResult::Nothing;
        };
        self.flush_pending_config_save();
        self.flush_pending_config_revert();
        self.fading_out = false;
        let (entry, kind) = match jump {
            PendingJump::Push(e) => (e, JumpKind::Push),
            PendingJump::Pop(e) => (e, JumpKind::Pop),
            PendingJump::Replace(e) => (e, JumpKind::Replace),
        };
        match self.load_scene_cached(&entry, renderer) {
            Ok(loaded) => {
                self.scene.collect_texture_ids(&mut self.stale_textures);
                self.adopt_scene(loaded, kind);
                // 新场景可能要加载底部栏 / 槽位文字层（GPU 部分在这里做，
                // 因为 `enter_submode` 拿不到 `Renderer`）。
                self.prepare_gpu(renderer);
                PendingResult::Switched
            }
            Err(e) => {
                eprintln!("换到 {entry} 失败：{e}");
                eprintln!("  画面保持原场景不变（不半途丢弃已加载的场景）");
                PendingResult::Nothing
            }
        }
    }

    /// 模态弹窗播完 `SetEffect(2)` 后执行业务动作（取消则直接留在本父场景，不重播父场景淡入）。
    ///
    /// `pub(super)` 以便无 GPU 的 `tests.rs` 直接打这条「弹窗 → 业务动作」的入口
    /// （`apply_pending` 里 `modal.fading_out && modal.tick >= modal.fade_out_target` 的
    /// 后续就是这一句；`Renderer` 只有模态贴图回收那一步需要）。
    pub(super) fn apply_dialog_resolution_modal(&mut self, resolution: DialogResolution) {
        match resolution {
            DialogResolution::Cancelled { .. } => {
                self.pending_dialog = None;
            }
            DialogResolution::Confirmed(action) => {
                self.pending_dialog = None;
                self.perform_dialog_action(action);
            }
        }
    }

    /// 把一张**已经加载好**的场景接替当前场景（换场里不碰 GPU 的那一半）。
    ///
    /// # 为什么从 `apply_pending` 里抽出来
    ///
    /// `load_scene` 要 `&mut Renderer`，而 `Renderer` 只能在 winit/wgpu 环境里建。
    /// 抽出来之后，「换场会保留哪些东西」这条**语义**就能在没有 GPU 的测试里
    /// 被钉住（磁盘上已经加载好的 `LoadedScene` 是可以在测试里造的）：
    /// 历史栈、`SysSfx`、`AlbumState`、BGM 播放器、存档表、测试注入的路径。
    /// 留在 `apply_pending` 里的话，这一整块只能靠「开窗点一遍」验证。
    pub(super) fn adopt_scene(&mut self, loaded: LoadedScene, kind: JumpKind) {
        println!("=== 场景切换 → {} ===", loaded.name);
        let mut next_history = std::mem::take(&mut self.history);
        match kind {
            JumpKind::Push => next_history.push(self.scene.name.clone()),
            JumpKind::Pop => {
                next_history.pop();
            }
            JumpKind::Replace => {}
        }
        let mut next = SceneState::new(loaded, None, self.play_anims);
        next.play_anims = self.play_anims;
        next.history = next_history;
        next.started = Some(Instant::now());
        // 音频属于**窗口**而不是场景：换场不该重开设备（`SysSfx::open`
        // 要开 12 个容器的索引，而换场已经要上传一整套新贴图了）。
        // 所以把同一份实例搬过去，而不是 `SceneState::new` 里重建一个。
        next.sfx = self.sfx.take();
        // Layer 2 的四个子界面状态也属于**窗口**：`ALBUM` 翻页不能把
        // 正在播的 BGM 与页码丢掉，`SAVELOAD` 写盘后要回到扫好的表，
        // 而测试注入的路径 / 静默开关必须跨换场保留。
        next.pending_dialog = self.pending_dialog.take();
        next.config = self.config.take();
        next.config_origin = self.config_origin;
        next.config_preview = self.config_preview.take();
        next.pending_config_save = self.pending_config_save.take();
        next.pending_config_revert = self.pending_config_revert.take();
        next.runtime_audio_initialized = self.runtime_audio_initialized;
        next.settings_path = self.settings_path.take();
        next.album = self.album.take();
        next.album_bar = self.album_bar.take();
        next.album_bgm = self.album_bgm.take();
        next.album_zoom = self.album_zoom.take();
        next.slots = self.slots.take();
        next.save_dir = self.save_dir.take();
        next.slot_text = self.slot_text.take();
        next.loaded_save = self.loaded_save.take();
        next.pending_save_snapshot = self.pending_save_snapshot.take();
        next.overlay_mode = self.overlay_mode;
        next.overlay_exit_kind = self.overlay_exit_kind;
        next.overlay_dialog_result = self.overlay_dialog_result.take();
        next.audio_silent = self.audio_silent;
        next.stale_textures = std::mem::take(&mut self.stale_textures);
        next.cached_assets = self.cached_assets.take();
        next.cached_font = self.cached_font.take();
        // 选中项**回到第 0 项**：新场景的按钮列表与旧场景无关，
        // 沿用旧下标会指到一张完全不同的按钮上（甚至越界）。
        *self = next;
        // 新场景可能要读 `GAS1` / 扫存档（这两步都不碰 GPU）。
        self.enter_submode();
    }

    /// 换场之后重算这一帧要画的东西。
    ///
    /// 与 [`Self::frame_sprites`] 的区别：那个会推进时间轴（`--play`），
    /// 这个不推进 —— 换场那一帧不该同时吃掉一个 `dt`。
    pub(super) fn sprites_after_jump(&self) -> Vec<SpriteDraw> {
        self.sprites()
    }

    /// 处理一个语义输入，返回新的绘制列表。
    ///
    /// `renderer` 用于**换场**（新场景的贴图要上传）。除 `Confirm` 之外
    /// 的事件都不碰它 —— 换场是唯一需要 GPU 的输入后果。
    /// 点击 → 经 [`RatButtonManager::click_at`]（`CGMan::PtCanClick` 逆绘制序命中）
    /// 选中并执行那个按钮。
    ///
    /// 「点一下就执行」而不是「点一下只选中、再点一下才执行」：
    /// 原版菜单是单条消息 `0x4845` 直接带 `buttonID`（`sub_412D60`），
    /// **点到即选**，没有「先选中再确认」这一步。鼠标点按钮的直觉也是这个。
    fn click_button(&mut self, x: f32, y: f32) {
        if self.fading_out {
            return;
        }
        // 入场期（`SetEffect(1)` → `0x62094848 call 0x62092F60(btnmgr, 0)`）：
        // 按钮管理器被禁用，点哪儿都不该有反应 —— 不换焦点、不响悬停/确认音、
        // 不动键盘游标。解禁点是同一个 `.rat` 的 `fade_in`
        // （`0x62094D16 call 0x62092F60(btnmgr, 1)`），本移植取 `rest_tick`。
        //
        // ⚠ 这与上面那道 `fading_out` 是**两个**门：原版分别在 `SetEffect(1)` 与
        // `SetEffect(2)` 里各禁一次（两个地址），不能合并成一个 `busy`。
        if self.entrance_in_progress() {
            println!(
                "点击 ({x:.0}, {y:.0}) —— 入场动画还没播完（t={}/{}），按钮管理器仍禁用，忽略",
                self.tick, self.rest_tick
            );
            return;
        }
        // 放大看图：画面上只剩 CG 与（隐藏的）底部栏，点哪儿都是「退出这一层」。
        //
        // 原版在放大态由 CG 子页面对象自己收消息（`ALBUM::OnMsg` 先转给
        // `0x4096F0`），它对外层按钮不响应；本模块的做法等价：
        // 任何点击都退到缩略图页（`0x409120` 的那一步），不误触发别的按钮。
        if self.album_zoom_visible() {
            println!("点击 ({x:.0}, {y:.0}) → [ALBUM] 退出放大看图");
            self.on_album_button(super::album::state::BUTTON_BACK);
            return;
        }
        // 鉴赏底部栏（`pxscr00.rat`）是**另一张 `.rat`**：先问它有没有命中。
        //
        // 顺序（先副后主）与绘制顺序一致：底部栏画在主场景之上，
        // 所以它盖住的地方就该归它。命中不了再交给主场景。
        if self.click_album_bar(x, y) {
            return;
        }
        // 先只按下 + 移动（不松开）：原版 `OnLButtonDown` 只置捕获位，
        // 焦点仍由 `OnMouseMove` 决定，而「焦点是否变化」正好是悬停音效的判据。
        let plan = plan_frame(&self.scene.rat, self.tick, &self.scene.table);
        if !self.button_mgr.on_lbutton_down(false) {
            // 没有按钮时 `OnLButtonDown` 直接返回 0，原版不会发任何消息
            println!("点击 ({x:.0}, {y:.0}) —— 这个场景没有可点的按钮，忽略");
            return;
        }
        let focus_change =
            self.button_mgr
                .on_mouse_move_reported(&plan, &self.scene.rat, x, y, false);
        // 鼠标移到按钮上 → 该按钮的 `%sf`（`SetFocus`）+ 悬停音效（`0x484A(0,0)`）
        self.handle_focus_change(focus_change);
        if let Some(focused) = self.button_mgr.focused_id() {
            if self.sync_selected_to_focus(focused) {
                println!("  选中项跟随鼠标 → {}", self.selected_label());
            }
        }
        let Some(commit) = self.button_mgr.on_lbutton_up(false) else {
            // 点空白处什么都不做 —— 原版点空白不会执行当前选中项。
            // （`adv/menu.rs` 里记过：早先无条件当确认，连点三下读了三次档。）
            println!("点击 ({x:.0}, {y:.0}) —— 没有命中任何按钮，忽略");
            return;
        };
        let Some(idx) = self
            .buttons
            .iter()
            .position(|(id, _, _)| *id == commit.button_id)
        else {
            return;
        };
        let Some((button_id, _, label)) = self.buttons.get(idx).cloned() else {
            return;
        };
        // 点击也要把选中项移过去：否则点完「设置」之后按方向键，
        // 会从**原来**的选中位置开始动，而不是从刚点的那个开始。
        self.selected = idx;
        println!("点击 ({x:.0}, {y:.0}) → 命中 buttonID {button_id} · {label}");
        // 点击的确认音效**不在这里播**：`confirm()` 会按同一个按钮的
        // `notify_flags` 播一次（`0x62093D15` / `0x404AC6` 只发一条 `0x484A`）。
        // 两处都播就会「点一下响两声」—— 这正是「同一判据写两遍」的典型症状。
        debug_assert_eq!(
            commit.notify_flags,
            self.button_mgr
                .button(button_id)
                .map(|e| e.notify_flags)
                .unwrap_or(0)
        );
        self.confirm();
    }

    /// 点击先交给鉴赏底部栏。返回 `true` = 已在底部栏处理（主场景不再受理）。
    ///
    /// 两侧的命中都靠 `RatButtonManager` 自己的 `build_click_targets`
    /// （= `CGMan::PtCanClick` 的逆绘制序），所以「点得到」与「画在哪」
    /// 用的是同一份 `ScenePlan`。
    fn click_album_bar(&mut self, x: f32, y: f32) -> bool {
        if !self.album_bar_visible() {
            return false;
        }
        let Some(bar) = self.album_bar.as_mut() else {
            return false;
        };
        // 与悬停同一个门：底部栏还在播自己的 `SetEffect(1)`（`fade_in` = 55，
        // 分类页主场景只有 52）时，它的按钮管理器仍被禁用，点了也不生效。
        if super::anim::entrance_in_progress(self.play_anims, bar.tick, bar.rest_tick) {
            return false;
        }
        let tick = bar.tick;
        // 时间轴与绘制、悬停三处必须用**同一个** `bar.tick`（理由见 `pointer_move_album_bar`）。
        let plan = plan_frame(&bar.scene.rat, tick, &bar.scene.table);
        let hit = bar
            .buttons
            .hit_test(&plan, &bar.scene.rat, x, y)
            .filter(|id| bar.buttons.button(*id).is_some_and(|e| e.can_focus()));
        let Some(button_id) = hit else {
            return false;
        };
        let change = bar
            .buttons
            .on_mouse_move_reported(&plan, &bar.scene.rat, x, y, false);
        let hover_nf = change
            .entered()
            .and_then(|id| bar.buttons.button(id).map(|e| e.notify_flags))
            .unwrap_or(0);
        let click_nf = bar
            .buttons
            .button(button_id)
            .map(|e| e.notify_flags)
            .unwrap_or(0);
        if hover_nf & NOTIFY_HOVER_SOUND != 0 {
            self.play_hover_sfx();
        }
        self.play_commit_sfx(click_nf);
        println!("点击 ({x:.0}, {y:.0}) → [ALBUM] 底部栏 buttonID {button_id}");
        // 主场景那边把焦点清掉，免得画面同时高亮两个按钮
        self.button_mgr.clear_focus();
        self.on_album_button(button_id);
        true
    }

    /// 模态确认弹窗的独占输入路由（对应 `CGMan::SetRatExclusiveMode`）。
    fn handle_modal_input(&mut self, event: InputEvent, renderer: &mut Renderer) -> PendingResult {
        let Some(mut modal) = self.modal.take() else {
            return PendingResult::Nothing;
        };
        if modal.fading_out {
            self.modal = Some(modal);
            return self.apply_pending(renderer);
        }
        // 弹窗自己的入场（`pdscr00..05.rat`，`fade_in` = 12 ≈ 200ms）：
        // 模态是一个**独立的** `CGRatObj`，`SetEffect(1)` 期间同样
        // `sub_62092F60(btnmgr, 0)`，所以它有自己的门禁，结束于自己的 `fade_in`。
        // 只挡输入、不推进别的状态；`apply_pending` 仍要跑（换场可能排在队列里）。
        if modal.entrance_in_progress() {
            self.modal = Some(modal);
            return self.apply_pending(renderer);
        }
        let mut resolved_button: Option<i32> = None;
        match event {
            InputEvent::Up | InputEvent::Left => modal.select(-1),
            InputEvent::Down | InputEvent::Right => modal.select(1),
            InputEvent::Wheel { delta } => modal.select(if delta > 0 { 1 } else { -1 }),
            InputEvent::PointerMove { x, y } => {
                let plan = plan_frame_dual(&modal.scene.rat, modal.tick, modal.loop_tick, &modal.scene.table);
                let change = modal
                    .button_mgr
                    .on_mouse_move_reported(&plan, &modal.scene.rat, x, y, false);
                modal.sync_selected_to_focus_if_any();
                self.handle_focus_change_for_mgr(&modal.button_mgr, change);
            }
            InputEvent::PointerLeave => {}
            InputEvent::Click { x, y } => {
                let plan = plan_frame_dual(&modal.scene.rat, modal.tick, modal.loop_tick, &modal.scene.table);
                if modal.button_mgr.on_lbutton_down(false) {
                    let change = modal
                        .button_mgr
                        .on_mouse_move_reported(&plan, &modal.scene.rat, x, y, false);
                    self.handle_focus_change_for_mgr(&modal.button_mgr, change);
                    if let Some(commit) = modal.button_mgr.on_lbutton_up(false) {
                        self.play_commit_sfx(commit.notify_flags);
                        resolved_button = Some(commit.button_id);
                    }
                }
            }
            InputEvent::Confirm => {
                if let Some((button_id, _, _)) = modal.buttons.get(modal.selected).cloned() {
                    let nf = modal.button_mgr.button(button_id).map(|e| e.notify_flags).unwrap_or(0);
                    self.play_commit_sfx(nf);
                    resolved_button = Some(button_id);
                }
            }
            InputEvent::Cancel => {
                self.play_cancel_sfx();
                if let Some(dialog) = self.pending_dialog.clone() {
                    self.modal_resolution = Some(DialogResolution::Cancelled {
                        return_scene: dialog.return_scene,
                    });
                }
            }
            _ => {}
        }
        if let Some(bid) = resolved_button {
            if let Some(dialog) = self.pending_dialog.clone() {
                if let Some(res) = dialog.resolve(bid) {
                    self.modal_resolution = Some(res);
                }
            }
        }
        if let Some(res) = self.modal_resolution.as_ref() {
            // 原版 `sub_40DE20` 的 GoTitle 确认特例（直接写 `{8,1,1,1}`、不先
            // `SetEffect(2)`）—— 判据集中在 `skips_modal_fade_out`，见其文档与 docs/159。
            let skip_modal_fade = skips_modal_fade_out(
                res,
                self.pending_dialog.as_ref().map(|d| d.kind),
            );
            if !skip_modal_fade && self.play_anims && modal.fade_out_target > modal.rest_tick {
                // `sub_40DE20` 的 `0x40DE5F` 对弹窗自己的 `.rat` 发 `SetEffect(2)`：
                // 起播 + KillFocus 都在 [`Self::begin_modal_fade_out`]（docs/167）。
                modal.begin_modal_fade_out();
                self.modal = Some(modal);
            } else if let Some(res) = self.modal_resolution.take() {
                let mut ids = Vec::new();
                modal.collect_all_texture_ids(&mut ids);
                self.stale_textures.extend(ids);
                self.apply_dialog_resolution_modal(res);
            }
        } else {
            self.modal = Some(modal);
        }
        self.apply_pending(renderer)
    }

    pub(super) fn handle(&mut self, event: InputEvent, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        if self.modal.is_some() {
            if self.handle_modal_input(event, renderer) == PendingResult::Freed {
                return Vec::new();
            }
            return self.sprites();
        }

        // 影片在屏（原版 `type 9` director 在栈顶，独占输入）：
        // * Esc（VK 27）→ `vtable[13]` OnKeyDown `sub_413400`、左键 → `vtable[16]`
        //   OnLButtonDown `sub_413450`（docs/124）：同一个 `[this+0x170]` skippable
        //   门 → `CDShow::Abort` + `Pause(0)` + 状态 5 → 弹栈回原界面；
        // * Ctrl（`SkipHeld`）原版 `\Movie` 不认，只打印、不加速；
        // * 其余按键 / 指针 / 滚轮全部吞掉（不穿透到底下的标题 / 鉴赏）。
        if self.movie.is_some() {
            if self.handle_movie_input(event) {
                self.prepare_gpu(renderer);
            }
            return self.sprites();
        }

        match event {
            InputEvent::Up | InputEvent::Left => self.select(-1),
            InputEvent::Down | InputEvent::Right => self.select(1),
            InputEvent::Wheel { delta } => {
                // 滚轮符号与方向键一致：正值 = 向下 = 下一项
                self.select(if delta > 0 { 1 } else { -1 });
            }
            InputEvent::Confirm => {
                self.confirm();
                // 排队换场：这一帧就换掉，不等到下次输入
                match self.apply_pending(renderer) {
                    PendingResult::Switched => return self.sprites_after_jump(),
                    PendingResult::Freed => return Vec::new(),
                    PendingResult::Nothing => {}
                }
            }
            InputEvent::Cancel => {
                // 决定「返回上级 / 请求退出」并**先播取消音效**。
                // 抽成 [`Self::request_cancel`] 是为了让这条路径能在没有
                // `Renderer` 的环境里被测到（`on_input` 拿不到 GPU 就没法断言）。
                if self.request_cancel().is_some() {
                    match self.apply_pending(renderer) {
                        PendingResult::Switched => return self.sprites_after_jump(),
                        PendingResult::Freed => return Vec::new(),
                        PendingResult::Nothing => {}
                    }
                }
            }
            InputEvent::ToggleUi => {
                println!("空格 = 切换 UI 显隐（原版语义，见 docs/31 §3.1）；本模式无 UI 层可切");
            }
            InputEvent::PointerCancel => {
                // 右键在 ADV 是 `sub_423E30` 的状态分派（退 Backlog / 关自动 / 切 UI）。
                // 标题是**另一个场景类**，没有那套 `adv+0x130` 状态机，也没有对话框 UI 可切，
                // 所以这里只记一笔、不改任何状态 —— 不冒充成空格或 Esc。
                println!("右键：标题模式没有 ADV 的 Backlog / 自动播页 / 对话框状态机，忽略");
            }
            InputEvent::ToggleAuto => println!("自动模式：本模式无对白，忽略"),
            InputEvent::SkipHeld(held) => {
                println!("快进 {}", if held { "按住" } else { "松开" });
            }
            InputEvent::BacklogPrev | InputEvent::BacklogNext => {
                println!("backlog：本模式无 backlog，改成移动选择");
                let d = if event == InputEvent::BacklogPrev {
                    -1
                } else {
                    1
                };
                self.select(d);
            }
            InputEvent::PointerMove { x, y } => self.pointer_move(x, y),
            InputEvent::PointerLeave => {}
            InputEvent::Click { x, y } => {
                // 用户实测（2026-12）：「主菜单那些按钮也没有反应」——
                // 之前这里只打一行「待实现」，等于主菜单不可用。
                //
                // 现在真的做命中测试并执行。选中态**视觉**仍未做
                // （`docs/56` 开放项），但「点了有没有反应」与「高亮哪个」
                // 是两件事，后者没做完不应该让前者也不可用。
                self.click_button(x, y);
                // 与 `Confirm` 同样排队换场：这一帧就换掉，不等到下次输入
                match self.apply_pending(renderer) {
                    PendingResult::Switched => return self.sprites_after_jump(),
                    PendingResult::Freed => return Vec::new(),
                    PendingResult::Nothing => {}
                }
            }
            InputEvent::Quit => println!("收到 Quit。"),
            // docs/147：Tab/BackTab 只给舰内游走 map 用；标题/鉴赏各界面没有 Tab 语义 → 忽略。
            InputEvent::Tab | InputEvent::BackTab => {}
            // docs/164：PointerDown/PointerUp 只给舰内游走 map 的按住/松开状态机；标题/鉴赏无此语义 → 忽略
            // （它们仍消费松开时合成的 `Click`）。
            InputEvent::PointerDown { .. } | InputEvent::PointerUp { .. } => {}
            // SLG 战斗原始键（docs/189）：标题/鉴赏模式不消费，忽略。
            InputEvent::SlgKey(_) => {}
        }
        self.sprites()
    }
}

/// GoTitle 确认时是否**跳过模态自身的 `SetEffect(2)` 淡出**（docs/159 §2）。
///
/// # 原版机器码（`GA_chs.exe` `sub_40DE20` = DIALOG 的 OnMsg，`0x40DE20..0x40DEE1`）
///
/// 按钮消息 `18603`（`0x48AB`）分支（反汇编 `0x40DE32..0x40DE78`）：
/// * `eax = [esi+0x1C]`（对话框 `.rat` 句柄），和 `a4`（消息的对象句柄）比对；
/// * `ecx = parent_req->[+0x0C]`（父请求 payload），`dec ecx`：
///   * `== 0`（payload = 1，普通对话框）：按钮 110 置 `[esi+0x14] |= 1` 后落到
///     `0x40DE5F` 的 `CGMan::SetEffect(..., 2, 0, 0, 0)`；
///   * `- 3 == 0`（payload = 4，`{4,3,1,4}` = **GoTitle**，docs/134）：若按钮 `110`
///     （`0x6E`）→ `0x40DE7A..0x40DEAF` 直接往 `[parent+0x31C]` 写
///     `{8, 1, 1, 1}`（`RequestScene(8,1,1)`，title director、不播 LOGO）并 `ret`，
///     **不回落到 `SetEffect(2)`**；按钮 111 / 其它仍走 `0x40DE5F` 的 `SetEffect(2)`；
///   * 其余（payload 5/6 → GoNext）同样走 `SetEffect(2)`。
/// * 淡出播完（`18501` + `IsShow == 0`）才由 `0x40DEBD..0x40DED8` → `sub_40DDD0`
///   把结果写回父请求 `+0x0C` 并把节点 state 置 5。
///
/// ⇒ 我方 `handle_modal_input` 里对「GoTitle + 确认(ReturnToTitle)」**不置
/// `modal.fading_out`**、当帧直接 `apply_dialog_resolution_modal` 是正确的原版行为
/// （docs/117/139 曾列为「留待」，本轮证实并钉住）。取消/GoNext 等仍必须播完淡出。
pub(super) fn skips_modal_fade_out(
    resolution: &DialogResolution,
    kind: Option<DialogKind>,
) -> bool {
    matches!(
        resolution,
        DialogResolution::Confirmed(DialogAction::ReturnToTitle)
    ) && kind == Some(DialogKind::GoTitle)
}

/// 变体贴图的目标尺寸：按 base 贴图同样的 `stretch%` 重算，而不是套用 base 的 `dest`。
///
/// # 为什么需要它（而不是直接用 `quad.dest.w/h`）
///
/// `%sf` / `%sl` / `%sb` 是**独立贴图**，尺寸可以和常态不同：实测
/// `pobtn01.t32` 68×25、`pobtn01f.t32` 78×35（高亮版带一圈金框）。
/// 把变体硬塞进常态的 `dest` 会被压扁成错的形状 —— 而且那种错看起来
/// 很像「图没对齐」，极难从画面上反推到「尺寸算错」。
///
/// # 算法：从 base 的 `dest` 反解出 stretch 百分比，再乘到变体尺寸上
///
/// ```text
/// percent_x = dest.w / base_w        （plan_frame 里就是 stretch_x / 100）
/// 变体 dest.w = variant_w * percent_x
/// ```
///
/// 这样 base 与变体在同一个关键帧下**共享同一个 stretch**，与 `plan_frame`
/// 对常态贴图做的事完全一致（那一层用的是 `scaled_side(tex_w, stretch_x)`）。
/// 没有用「整数百分比」中转是因为反解出的百分比会丢精度：
/// `scaled_side` 是 `base * percent / 100` 向下取整，反解再乘回去会差 1 像素。
///
/// # 边界
///
/// * `base` 任一维为 0（尺寸未知）：无法反解比例，退回变体原尺寸；
/// * `dest` 任一维为 0：说明这一帧被压扁（真实数据里 `stretch = 0` 有 1364 帧），
///   变体也必须是 0 —— **不许**「至少给 1 像素」，那会让「淡出到不可见」
///   变成「一个 1 像素的亮点」；
/// * 结果钳到 `u32`（正常数据远达不到，但不许溢出）。
pub(super) fn scaled_variant_size(
    base: (u32, u32),
    variant: (u32, u32),
    dest: (u32, u32),
) -> (u32, u32) {
    // 与 `adv::rat_layer::RatScene` 的 `%sf` 换图共用 `rt-rat-scene` 的那一份纯函数
    // （标题的 SAVELOAD/DIALOG/CONFIG/ALBUM 与过场/ADV 的按钮四态只该有一套尺寸规则）。
    rt_rat_scene::scaled_variant_size(base, variant, dest)
}

/// 纯函数：当前是否已到达可截图的稳定帧。
///
/// * 默认 / `--tick N`（`playing == false`）：首帧即处于目标 tick，直接稳定；
/// * `--play`（`playing == true`）：需推进到 `tick >= rest_tick`（完整画面到位）。
pub(super) fn is_stable_frame(playing: bool, tick: u32, rest_tick: u32) -> bool {
    !playing || tick >= rest_tick
}

impl SceneState {
    /// 当前加载的场景文件名（例如 `"ptscr00.rat"`）。
    pub(super) fn scene_name(&self) -> &str {
        &self.scene.name
    }

    /// 当前是否已到达可截图的稳定帧（见 [`is_stable_frame`]）。
    pub(super) fn is_shot_ready(&self) -> bool {
        !self.movie_active() && is_stable_frame(self.playing, self.tick, self.rest_tick)
    }
}

/// 单测用的最小只读/可变访问器。
///
/// # 为什么需要它们
///
/// `sprites()` 是「按 `visual_for(id)` 换贴图」这件事的**唯一**落地点，
/// 而它需要一个 `LoadedScene`（含 GPU 句柄）。`LoadedScene` 的字段都是纯数据
/// （`TextureId` 只是 `u32`），所以完全可以手工造一个来断言「提交了哪张贴图」。
///
/// 没有这些访问器，唯一的做法就是把 `SceneState` 的私有字段改成 `pub(super)`，
/// 那会把「谁能改按钮管理器」这件事从类型上抹掉。测试用的小门比永久开放的字段好。
#[cfg(test)]
impl SceneState {
    /// 当前 tick（测试用）。
    pub(super) fn tick_for_test(&self) -> u32 {
        self.tick
    }

    /// 停驻 tick（测试用）。
    pub(super) fn rest_tick_for_test(&self) -> u32 {
        self.rest_tick
    }

    /// 是否启用原版 `.rat` 进退场动画（测试用：`SceneState::new(..., None, true)`
    /// 才是「会播入场」的形态，`--debug title` 默认的 `play=false` 定格预览不是）。
    pub(super) fn play_anims_for_test(&self) -> bool {
        self.play_anims
    }

    /// 时间轴是否还在推进（测试用：入场/退场期间为 `true`，停驻后为 `false`）。
    pub(super) fn playing_for_test(&self) -> bool {
        self.playing
    }

    /// 入场动画期间是否屏蔽点击（`entrance_in_progress`，测试用）。
    pub(super) fn entrance_in_progress_for_test(&self) -> bool {
        self.entrance_in_progress()
    }

    /// 测试用：挂上槽位文字层，初始状态与 `refresh_slot_text` 在**当前** tick 首次
    /// 上传时算出的完全相同（`ready = !play_anims || tick >= rest_tick`；真实游戏
    /// `play_anims=true` 的入场起点是 `(revealed=false, fade_secs=0.0)`）。
    ///
    /// 无 GPU 的测试造不出 `Renderer`，这里只替换 `renderer.upload` 那一步；
    /// 之后 `advance_by` 的显现（tick>=rest_tick）/300ms 淡入状态机照常运行。
    #[cfg(test)]
    pub(super) fn attach_slot_text_layer_for_test(&mut self, texture: rt_gfx::TextureId) {
        // 与 `refresh_slot_text` 同一个 `initial_slot_text_state`（docs/159）：
        // tick>=rest 之后首次建层 = 写盘后的原地重画，直接满不透明；入场期才是 (false, 0.0)。
        let (revealed, fade_secs) =
            initial_slot_text_state(self.play_anims, self.tick, self.rest_tick);
        self.slot_text = Some(SlotTextLayer {
            texture,
            revealed,
            fade_secs,
        });
    }

    /// 场景描述表（造 `ScenePlan` 用）。
    pub(super) fn rat_test(&self) -> fmt_rat::Rat {
        self.scene.rat.clone()
    }

    /// 贴图尺寸表（造 `ScenePlan` 用）。
    pub(super) fn table_test(&self) -> rt_rat_scene::TextureTable {
        self.scene.table.clone()
    }

    /// 按钮状态机（`fx` 用）。
    pub(super) fn button_mgr_test(&mut self) -> &mut RatButtonManager {
        &mut self.button_mgr
    }

    /// 当前某个 `button_id` 的显示态。
    pub(super) fn visual_for_test(&self, button_id: i32) -> rt_rat_scene::ButtonVisual {
        self.button_mgr.visual_for(button_id)
    }

    /// 某个 base 贴图的某个变体的 GPU 句柄（测试用）。
    pub(super) fn variant_handle_for_test(
        &self,
        base: &str,
        suffix: char,
    ) -> Option<rt_gfx::TextureId> {
        self.scene.variant(base, suffix).map(|(id, _, _)| id)
    }

    /// 给状态挂上一个「没有容器」的 `SysSfx`（测试用）。
    ///
    /// 没有容器意味着**不会真的起播放线程**，但 `counts()` 里的 `requested`
    /// 会如实累加 —— 于是「哪个事件应该播哪个音效」可以被精确断言，
    /// 而不需要声卡、也不会在 CI 上真的发出声音。
    pub(super) fn pending_config_revert_for_test(&self) -> Option<&fmt_save::Gas1> {
        self.pending_config_revert.as_ref()
    }

    pub(super) fn flush_pending_config_revert_for_test(&mut self) {
        self.flush_pending_config_revert();
    }

    pub(super) fn history_len_for_test(&self) -> usize {
        self.history.len()
    }

    pub(super) fn has_pending_modal_for_test(&self) -> bool {
        self.pending_modal.is_some()
    }

    pub(super) fn attach_silent_sfx_for_test(&mut self) {
        self.sfx = Some(SysSfx::open_with(Err("测试用：没有容器".to_owned())));
    }

    /// 至今请求过的 (悬停, 确认, 取消) 次数（测试用；没挂音效时全是 0）。
    pub(super) fn sfx_play_counts_for_test(&self) -> (u64, u64, u64) {
        match self.sfx.as_ref() {
            Some(sfx) => sfx.play_counts(),
            None => (0, 0, 0),
        }
    }

    /// 当前是否有按钮焦点（测试用）。
    pub(super) fn focused_button_for_test(&self) -> Option<i32> {
        self.button_mgr.focused_id()
    }

    /// `SAVELOAD` 当前选中槽（`[this+9]`）在绘制层被常驻高亮的 buttonID（测试用）。
    ///
    /// 与 [`Self::focused_button_for_test`] 不同：鼠标移出所有按钮后焦点清空，
    /// 但这个选中槽仍然要被 `%sf` 画出来（发行数据没有 `%sl`，见 `overlay_button_draw`）。
    pub(super) fn saveload_selected_for_test(&self) -> Option<i32> {
        self.saveload_selected_slot_button()
    }

    /// 当前键盘游标指向的 `button_id`（测试用）。
    pub(super) fn selected_button_for_test(&self) -> Option<i32> {
        self.buttons.get(self.selected).map(|(id, _, _)| *id)
    }

    /// 把键盘游标移到指定 `button_id` 上（测试用：模拟「方向键选到第 N 项」）。
    ///
    /// 返回 `false` = 这个场景没有这个按钮。直接写 `selected` 而不是调 `select()`
    /// 是因为 `select()` 会绕一圈并播悬停音，掩盖「选中项 → 确认」这条路径本身。
    pub(super) fn select_button_for_test(&mut self, button_id: i32) -> bool {
        match self.buttons.iter().position(|(id, _, _)| *id == button_id) {
            Some(idx) => {
                self.selected = idx;
                true
            }
            None => false,
        }
    }

    /// 排队中的换场目标场景名（测试用：`apply_pending` 要 GPU，这一步不要）。
    pub(super) fn pending_jump_for_test(&self) -> Option<&str> {
        if let Some(m) = self.pending_modal.as_deref() {
            return Some(m);
        }
        match self.pending.as_ref()? {
            PendingJump::Push(e) | PendingJump::Pop(e) | PendingJump::Replace(e) => Some(e),
        }
    }

    /// 场景返回栈（测试用）。
    pub(super) fn history_for_test(&self) -> &[String] {
        &self.history
    }

    /// 直接把一个按钮送进鉴赏分发（测试用：底部栏的按钮不在
    /// `self.buttons` 里，没法用 `select_button_for_test` + `confirm` 走到）。
    pub(super) fn on_album_button_for_test(&mut self, button_id: i32) {
        self.on_album_button(button_id);
    }

    /// 直接把一个坐标送进 `click_button`（测试用：真实入口要 `&mut Renderer`）。
    pub(super) fn click_button_for_test(&mut self, x: f32, y: f32) {
        self.click_button(x, y);
    }

    /// 清掉待换场与弹窗（测试用：把状态摆回「一次干净的操作之前」）。
    pub(super) fn clear_pending_for_test(&mut self) {
        self.pending = None;
        self.pending_dialog = None;
        self.pending_modal = None;
        self.modal = None;
        self.modal_resolution = None;
    }

    /// 往场景返回栈里压一项（测试用：真实压栈发生在 `apply_pending` 里）。
    pub(super) fn push_history_for_test(&mut self, scene: &str) {
        self.history.push(scene.to_owned());
    }

    /// 手工挂上鉴赏状态机（测试用：`Album.tbl` 在容器里，单测不读它）。
    pub(super) fn attach_album_for_test(&mut self, album: AlbumState) {
        self.album = Some(album);
        self.audio_silent = true;
        self.album_bgm = Some(AlbumBgmPlayer::open_with(Err(
            "测试用：没有容器".to_owned(),
        )));
    }

    /// 手工挂上鉴赏底部栏 + 遮罩（测试用：真实路径要读容器 + 上传贴图）。
    ///
    /// 走的是真实构造函数 [`Self::new_album_bar`]，所以时间轴初始化
    /// （`tick` / `rest_tick` / `playing`）与开窗时**完全一致**。
    pub(super) fn attach_album_bar_for_test(
        &mut self,
        scene: LoadedScene,
        mask: Option<LoadedScene>,
    ) {
        self.album_bar = Some(self.new_album_bar(scene, mask, Vec::new(), Vec::new()));
        self.audio_silent = true;
    }

    /// 鉴赏底部栏按钮管理器的焦点（测试用：底栏按钮不在 `self.buttons` 里，
    /// 没有 [`Self::focused_button_for_test`] 那种统一读法）。
    pub(super) fn album_bar_focus_for_test(&self) -> Option<i32> {
        self.album_bar.as_ref().and_then(|b| b.buttons.focused_id())
    }

    /// 鉴赏底部栏自己的入场门禁（测试用：`pxscr00.rat` 的 `fade_in` = 55，
    /// 与主场景分类页的 52 / 48 不是一个数）。
    pub(super) fn album_bar_entrance_in_progress_for_test(&self) -> bool {
        match self.album_bar.as_ref() {
            Some(bar) => super::anim::entrance_in_progress(
                self.play_anims,
                bar.tick,
                bar.rest_tick,
            ),
            None => false,
        }
    }

    /// 界面退场的切换点（测试用：`apply_pending` 要 GPU，而这条判据是纯数据）。
    pub(super) fn exit_fade_tick_for_test(&self) -> u32 {
        self.exit_fade_tick()
    }

    /// 起播退场（测试用：与 `apply_pending` 的换场分支调的是**同一个**方法）。
    pub(super) fn begin_fade_out_for_test(&mut self) {
        self.begin_fade_out();
    }

    /// 起播模态弹窗自己的退场淡出（测试用：与 `handle_modal_input` 调的是**同一个**方法）。
    pub(super) fn begin_modal_fade_out_for_test(&mut self) {
        self.begin_modal_fade_out();
    }

    /// 当前是否还在等退场播完（测试用：`apply_pending` 里那道门禁的判据）。
    pub(super) fn waiting_for_exit_fade_for_test(&self) -> bool {
        self.waiting_for_exit_fade()
    }

    /// 走 `close_config()`（测试用：`on_config_button` 的 `ConfirmAndSave` /
    /// `CancelAndRevert` 两个分支都只做「记下待写/待还原 → 调它」，其余是纯数据）。
    pub(super) fn close_config_for_test(&mut self) {
        self.close_config();
    }
}

impl SceneState {
    /// 取走音效实例（用于收尾统计 / 复现 `apply_pending` 换场时的那一步搬移）。
    ///
    /// 「取走」而不是「借用一下」：收尾要停三路并等线程，那需要所有权
    /// （`stop_all` 要 `&mut`，而线程句柄本来就不该留在已关闭的窗口里）。
    pub(super) fn take_sfx(&mut self) -> Option<SysSfx> {
        self.sfx.take()
    }
}

// ---------------------------------------------------------------------------
// Layer 2 的模块级助手（不属于 `SceneState` 的状态，只做「数据 → 绘制/资源」）
// ---------------------------------------------------------------------------

/// 把一张 `LoadedScene` 的一帧算成 `SpriteDraw`（叠加层用）。
///
/// # 与 `SceneState::sprites` 的差别
///
/// 那个是「当前场景」的方法，带一堆子界面的叠加逻辑；这里是**任意一张**
/// `.rat` 的纯转换（底部栏 `pxscr00.rat` 与遮罩 `pxscr01.rat` 用它）。
/// 两处都必须走同一条「按 `visual_for` 换 `%sf/%sl/%sb`」的判据 ——
/// 所以按钮映射那几步抄的是同一个顺序，但状态来源不同（各自的 `button_mgr`）。
///
/// `tick` 由调用方给（底部栏用**主场景**的 `tick`：两张 `.rat` 是同一个
/// 界面的两层，原版由同一个 `Update` 推进；用各自的 `rest_tick` 会让
/// 悬停命中矩形与画出来的位置错开）。
///
/// # `.prm` 分支为什么必须在查 `ids` **之前**
///
/// `.prm` 没有贴图句柄（`ids[quad.texture] == None`），走的是
/// [`SpriteDraw::solid`]。若先查 `ids` 再分流，`.prm` 会被 `else { continue }`
/// 整条跳过 —— 表现是「全屏黑场/加法白光彻底消失」而不是「颜色不对」。
///
/// 颜色取 [`SceneQuad::argb`]（`AARRGGBB`）：A 来自该 tick 的 `.rat` 关键帧，
/// RGB 来自同一个 `diffuse`（`docs/98` §3）。**不要再 `.with_alpha()`** ——
/// `SpriteDraw::solid` 的 A 与 `alpha` 是相乘关系，叠一次就变成双重淡出。
/// 混合位取 `SolidFill.additive`（`.prm` 文件头 `state & 0x2`），
/// **不**看贴图表里的 `additive_textures`（那是 T32/TBM 判据，与 `.prm` 无关）。
fn push_scene_sprites(
    out: &mut Vec<(u32, usize, SpriteDraw)>,
    scene: &LoadedScene,
    buttons: &RatButtonManager,
    effect_tick: u32,
    loop_tick: u32,
    selected_button: Option<i32>,
) {
    let plan = plan_frame_dual_with_prm(
        &scene.rat,
        effect_tick,
        loop_tick,
        &scene.table,
        &scene.prm,
    );
    for quad in plan.visible_quads() {
        let tex_name = scene.object_texture_name(quad.source_object);
        let prio = tex_name
            .and_then(|n| scene.priority_of(n))
            .unwrap_or(scene.rat.priority);
        let seq = out.len();
        // ---- `.prm`：无贴图的实色四边形（颜色跟 `.rat` 关键帧走）----
        if let Some(fill) = quad.solid {
            let [_, r, g, b] = quad.argb().to_be_bytes();
            out.push((
                prio,
                seq,
                SpriteDraw::solid(
                    quad.dest.x as f32,
                    quad.dest.y as f32,
                    (quad.dest.w as f32, quad.dest.h as f32),
                    [r, g, b, quad.alpha],
                )
                .with_additive(fill.additive),
            ));
            continue;
        }
        let Some(Some(base_id)) = scene.ids.get(quad.texture) else {
            continue;
        };
        let additive = tex_name.is_some_and(|n| scene.is_additive(n));
        let (id, w, h, dx, dy) = overlay_button_draw(scene, buttons, quad, selected_button).unwrap_or_else(|| {
            if let Some(frame) = tex_name.and_then(|n| scene.current_tan_frame(n)) {
                (frame.id, quad.dest.w, quad.dest.h, 0.0, 0.0)
            } else {
                (*base_id, quad.dest.w, quad.dest.h, 0.0, 0.0)
            }
        });
        out.push((
            prio,
            seq,
            SpriteDraw {
                size: Some((w as f32, h as f32)),
                ..SpriteDraw::new(id, quad.dest.x as f32 + dx, quad.dest.y as f32 + dy)
                    .with_alpha(quad.alpha)
                    .with_additive(additive)
            },
        ));
    }
}

/// 叠加层的按钮四态换图（与 `SceneState::button_draw` 同一判据链，并按变体 `.t32` 头部的 `(x,y)` 对齐偏移）。
fn overlay_button_draw(
    scene: &LoadedScene,
    buttons: &RatButtonManager,
    quad: &SceneQuad,
    selected_button: Option<i32>,
) -> Option<(TextureId, u32, u32, f32, f32)> {
    let obj = scene.rat.objects().get(quad.source_object)?;
    if obj.button_id < 0 {
        return None;
    }
    let mut visual = buttons.visual_for(obj.button_id);
    // `SAVELOAD` 当前选中槽的常驻高亮：发行数据 `pfscr00/pfscr10.rat` 的 11 枚槽位按钮
    // `pffbt00..10.t32` 在容器里只有 常态 / `%sf`（`pffbtNNf.t32`，1818B 的粉色条）/
    // `%sb`（与常态一样近乎全透明，alpha=2/255），**没有任何 `%sl`**。原版 Init 用
    // `LockRatButton(当前槽, 1)` 给它做选中标记，而 `0x620930C4..C9` 在 `%sl == NULL`
    // 时直接返回 0（pefile + capstone 反汇编核对）⇒ 本移植的 `lock_button` 同样什么都设不上。
    // 于是「当前槽」没有任何可见状态（常态贴图肉眼空白）。这里在原生的
    // Blocked/Locked/Focus 判据给出 Normal 时，用同一资源族里唯一存在的高亮变体
    // `%sf` 画当前槽；`scene.variant('f')` 不存在时照旧回退常态（不新造贴图）。
    if visual == ButtonVisual::Normal && selected_button == Some(obj.button_id) {
        visual = ButtonVisual::Focus;
    }
    let suffix = visual.suffix()?;
    let base_name = scene.object_texture_name(quad.source_object)?;
    let (id, vw, vh) = scene.variant(base_name, suffix)?;
    let base_size = scene.table.size_of(base_name)?;
    let (w, h) = scaled_variant_size(base_size, (vw, vh), (quad.dest.w, quad.dest.h));
    let (dx, dy) = rt_rat_scene::variant_origin_offset(
        base_size,
        (quad.dest.w, quad.dest.h),
        scene.origin_of(base_name),
        rt_rat_scene::variant_name(base_name, suffix)
            .as_deref()
            .and_then(|v| scene.origin_of(v)),
    );
    Some((id, w, h, dx, dy))
}

/// 给按钮管理器设置「容器里到底有哪几张变体」（`%sf/%sl/%sb`）。
///
/// 与 `SceneState::new` 里那段是**同一条规则**（那一步决定 `visual_for`
/// 会不会退化成常态），但底部栏是单独加载的场景，它自己的管理器也要设一次。
fn apply_visual_availability(scene: &LoadedScene, mgr: &mut RatButtonManager) {
    for (idx, obj) in scene.rat.objects().iter().enumerate() {
        if obj.button_id < 1 {
            continue;
        }
        let Some(base) = scene.object_texture_name(idx) else {
            continue;
        };
        mgr.set_available_visuals(
            obj.button_id,
            VisualAvailability {
                focus: scene.variant(base, 'f').is_some(),
                lock: scene.variant(base, 'l').is_some(),
                block: scene.variant(base, 'b').is_some(),
            },
        );
    }
}

/// 读一张贴图并上传，返回 `(句柄, 原始尺寸)`；读不到 / 解不开返回 `None`。
///
/// 「读不到」是**正常路径**（mod 少表 / 容器不全），调用方必须降级而不是 panic。
fn load_texture(name: &str, renderer: &mut Renderer) -> Option<(TextureId, (u32, u32))> {
    let assets = match crate::assets_source::Assets::open_default() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("  资源入口不可用，读不到 {name}：{e}");
            return None;
        }
    };
    // docs/154：走进程级解码 LRU（ALBUM 放大图来回切不再重解大图）；失败文案不变。
    let image = match crate::tex_cache::with_cache(|cache| {
        decode_title_texture_in(cache, &assets, name)
    }) {
        Ok(image) => image,
        Err(crate::tex_cache::DecodeFailure::Read(e)) => {
            eprintln!("  容器里读不到 {name}：{e}");
            return None;
        }
        Err(crate::tex_cache::DecodeFailure::Header(e)) => {
            eprintln!("  {name} 头解析失败：{e}");
            return None;
        }
        Err(crate::tex_cache::DecodeFailure::Pixels(e)) => {
            eprintln!("  {name} 像素解码失败：{e}");
            return None;
        }
    };
    // docs/163：ALBUM 放大图（静态大图、默认解码选项）走常驻 GPU 缓存。每次成功调用 =
    // 调用方（`AlbumZoom::texture` / `prev`）拿到 1 份引用，由 `AlbumZoom::collect_texture_ids`
    // 随换图 / 淡出结束 / 退出鉴赏交回 `free_texture` 恰好一次；`clear_cached_textures`
    // 在 title 换阶段时统一清（先于任何仍被持有的条目只会 retired，不删）。
    Some((
        renderer.upload_cached(name, &image.surface),
        (image.width, image.height),
    ))
}

/// [`load_texture`] 的纯解码一半（不碰 GPU；测试可注入独立缓存数 miss/hit）。
fn decode_title_texture_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &crate::assets_source::Assets,
    name: &str,
) -> Result<std::sync::Arc<crate::tex_cache::CachedImage>, crate::tex_cache::DecodeFailure> {
    crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    )
}

/// 系统字库（`Font.tbl` 记录的「黑体」）。没有就返回 `None`（静默降级）。
///
/// 单独成一个函数是为了让「打不开」这件事在一处打印 —— 而不是每个调用点
/// 各写一遍 `find_heiti().and_then(...)`。
fn open_system_font() -> Option<fmt_font::SystemFont> {
    let path = fmt_font::font::find_heiti()?;
    match fmt_font::SystemFont::load(&path, fmt_font::BODY_CELL_HEIGHT) {
        Ok(f) => Some(f),
        Err(e) => {
            eprintln!("  系统字库 {} 打不开（槽位文字降级为空）：{e}", path.display());
            None
        }
    }
}

/// `fmt-font` 的 `Canvas` 是**预乘 alpha**，`rt-gfx` 的合成是直通 alpha。
///
/// 与 `adv/mod.rs` 的 `unpremultiply` 是同一条换算。抄一份而不是跨模式引用：
/// 那是 `adv` 的私有函数，而本文件属于 `title`（`docs/14` §2 的职责边界）。
fn unpremultiply_alpha(mut pixels: Vec<u8>) -> Vec<u8> {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255) / u32::from(a)).min(255) as u8;
            }
        }
    }
    pixels
}

/// 把一张图**等比居中**放进 640×480，返回 `(x, y, w, h)`。
///
/// 放大看图的原版矩形在 `docs/97` §4.1 的 `[3]`/`[17]` 里没有实测值，
/// 所以这里采用最保守的规则：等比缩放 + 居中。**不拉伸**：
/// 拉伸会让 CG 变形，而那看起来像「资源解错了」。
fn fit_centered(size: (u32, u32)) -> (f32, f32, f32, f32) {
    let (sw, sh) = (size.0 as f32, size.1 as f32);
    let (dw, dh) = (SCREEN_WIDTH as f32, SCREEN_HEIGHT as f32);
    if sw <= 0.0 || sh <= 0.0 {
        return (0.0, 0.0, dw, dh);
    }
    let scale = (dw / sw).min(dh / sh);
    let w = (sw * scale).round().max(1.0);
    let h = (sh * scale).round().max(1.0);
    ((dw - w) / 2.0, (dh - h) / 2.0, w, h)
}

#[cfg(test)]
mod tex_cache_extension_tests {
    use super::*;

    /// docs/154：ALBUM 放大看图所走的 `load_texture` 纯解码一半（`decode_title_texture_in`）
    /// 走解码 LRU：同一张大图第二次取只命中、不再 read+parse+decode。
    #[test]
    fn title_album_zoom_decode_second_call_hits_cache() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = decode_title_texture_in(&mut cache, &assets, "ptbase.tbm")
            .expect("ptbase.tbm 应能解码");
        let s1 = cache.stats();
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        let b = decode_title_texture_in(&mut cache, &assets, "ptbase.tbm").expect("again");
        let s2 = cache.stats();
        assert!(
            std::sync::Arc::ptr_eq(&a, &b),
            "第二次取同一张 title 贴图必须命中缓存（同一个 Arc）"
        );
        assert_eq!(s2.misses, s1.misses, "第二次不得再 read/parse/decode");
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!((a.width, a.height), (640, 480));
        assert_eq!(a.surface.pixels.len(), 640 * 480 * 4);
    }
}

#[cfg(test)]
mod album_tan_tests {
    //! docs/169：ALBUM 底栏 `pxscr00.rat` / `cxscr00.rat` 的单帧 `.tan` 按钮
    //! （`pxbtn01.tan` / `cxbtn01.tan`，buttonID 196，49×33 @ (253,426)，
    //! TAN 头 priority 0xA130）在**真实的 title 加载/绘制路径**上必须画出来。
    //!
    //! 生产 `load_scene_with_assets` 要 `&mut Renderer`（无头测试拿不到），这里按
    //! 它的形状造 `LoadedScene`：唯一差别是 `ids` 用假句柄 `1000+下标`；`.tan`
    //! 的尺寸/优先级/像素走与生产 `decode_one_in` 同一条规则
    //! （`fmt_tan::Tan::parse_any` 切帧 + 帧 0 的 `Header::parse`/`Surface::decode`）。
    //! 然后调生产同一个 `push_scene_sprites`（ALBUM 底栏的实际绘制换算）。
    use super::*;
    use crate::assets_source::Assets;
    use crate::modes::title::load::LoadedScene;
    use rt_rat_scene::{collect_textures, TextureTable};
    use std::collections::{BTreeMap, BTreeSet};

    fn real_assets() -> Option<Assets> {
        if !fmt_hub::data_dir().is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    fn production_shaped_loaded_scene(assets: &Assets, rat_name: &str) -> LoadedScene {
        let raw = assets
            .read_path(rat_name)
            .unwrap_or_else(|e| panic!("{rat_name} 可读：{e}"));
        let rat = fmt_rat::Rat::parse(&raw).expect(".rat 可解析");
        let names = collect_textures(&rat);
        let (prm, prm_priorities) = crate::modes::collect_prms(assets, &names);
        let mut table = TextureTable::with_capacity(names.len());
        let mut ids = Vec::with_capacity(names.len());
        let mut priorities = BTreeMap::new();
        let mut origins = BTreeMap::new();
        let mut additive_textures = BTreeSet::new();
        for (i, name) in names.iter().enumerate() {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "prm" {
                // `.prm`：几何由 PrmTable 给，`ids` = None（与生产一致）。
                table.insert(name, 0, 0);
                ids.push(None);
                continue;
            }
            if ext == "tan" {
                let bytes = assets
                    .read_path(name)
                    .unwrap_or_else(|e| panic!("{name} 可读：{e}"));
                let tan = fmt_tan::Tan::parse_any(&bytes)
                    .unwrap_or_else(|e| panic!("{name}: 单帧 .tan 可解析：{e}"));
                assert_eq!(tan.frames.len(), 1, "{name}: 这个 rat 的 .tan 对象是单帧");
                let h = fmt_image::Header::parse(tan.frames[0]).expect("帧 0 头");
                // 生产 `decode_one_in`：尺寸=帧头 49×33，priority = TAN 头 +0x14。
                table.insert(name, h.width, h.height);
                priorities.insert(name.to_ascii_lowercase(), tan.priority);
                ids.push(Some(TextureId(1000 + i as u32)));
                continue;
            }
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 可读：{e}"));
            let h = fmt_image::Header::parse(&bytes).expect("贴图头可解析");
            table.insert(name, h.width, h.height);
            priorities.insert(name.to_ascii_lowercase(), h.priority);
            origins.insert(name.to_ascii_lowercase(), (h.pos_x, h.pos_y));
            if h.is_additive() {
                additive_textures.insert(name.to_ascii_lowercase());
            }
            ids.push(Some(TextureId(1000 + i as u32)));
        }
        priorities.extend(prm_priorities);
        LoadedScene {
            name: rat_name.to_owned(),
            rat,
            table,
            ids,
            textures: Vec::new(),
            variant_ids: BTreeMap::new(),
            priorities,
            prm,
            origins,
            tan_anims: BTreeMap::new(),
            additive_textures,
        }
    }

    /// ALBUM 底栏静止帧（tick 55 = `pxscr00.rat` 的 fade_in / rest_tick）必须包含
    /// 单帧 `.tan` 按钮 196 的 sprite：49×33 @ (253,426)、alpha 255、非加法；
    /// 绘制序夹在 `pxbtn00.t32`(对象 2) 与 `pxbtn02.t32`(对象 4) 之间（同 priority
    /// 0xA130，按对象数组序 tie-break），且 pixels 是离线 dump 的那张图。
    #[test]
    fn album_bar_stationary_frame_draws_the_single_frame_tan_bgm_button() {
        let Some(assets) = real_assets() else { return };
        for (rat_name, tan_name, want_mid) in [
            ("pxscr00.rat", "pxbtn01.tan", [150u8, 249, 255, 255]),
            ("cxscr00.rat", "cxbtn01.tan", [170u8, 255, 255, 255]),
        ] {
            let scene = production_shaped_loaded_scene(&assets, rat_name);
            let names = collect_textures(&scene.rat);
            let tan_idx = names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(tan_name))
                .expect("tan 在 collect_textures 里");
            assert_eq!(tan_idx, 3, "{rat_name}: {tan_name} 是对象/贴图数组 index 3");
            assert_eq!(
                scene.rat.objects()[3].button_id, 196,
                "{rat_name}: tan 对象是 ALBUM BGM 播放/暂停按钮 196"
            );
            assert_eq!(scene.priority_of(tan_name), Some(0xA130), "{rat_name}: TAN 头 priority");
            assert_eq!(scene.table.size_of(tan_name), Some((49, 33)), "{rat_name}: 帧 0 尺寸");

            // 像素/颜色证据：tan 的帧 0 就是离线 dump 的那张 49×33 图（左上透明，中心色）。
            let tan_bytes = assets.read_path(tan_name).expect("tan 可读");
            let tan = fmt_tan::Tan::parse_any(&tan_bytes).expect("单帧 .tan 可解析");
            let surface = fmt_image::Surface::decode(tan.frames[0]).expect("帧 0 像素");
            assert_eq!((surface.width, surface.height), (49, 33));
            assert_eq!(surface.pixel(0, 0), Some([0, 0, 0, 0]));
            assert_eq!(surface.pixel(24, 16), Some(want_mid), "{tan_name}: 中心像素");

            // 底栏的按钮管理器与生产 `new_album_bar` 同一构造（不过滤 buttonID 1..）。
            let buttons = RatButtonManager::from_rat_filtered(&scene.rat, |o| o.button_id >= 1);
            let mut items: Vec<(u32, usize, SpriteDraw)> = Vec::new();
            let rest_tick = rest_tick_for(&scene.name, &scene.rat, &scene.table);
            assert_eq!(rest_tick, 55, "{rat_name}: 底栏 fade_in/rest_tick");
            push_scene_sprites(&mut items, &scene, &buttons, rest_tick, 0, None);

            let tan_id = TextureId(1000 + tan_idx as u32);
            let tan_pos = items
                .iter()
                .position(|(_, _, s)| s.texture == tan_id)
                .unwrap_or_else(|| panic!("{rat_name}: ALBUM 底栏静止帧必须含 tan 按钮 sprite"));
            let (prio, seq, s) = &items[tan_pos];
            assert_eq!(*prio, 0xA130, "{rat_name}: sprite 排序键 = TAN 头 +0x14");
            assert_eq!(*seq, tan_pos, "{rat_name}: seq = 提交次序（push_scene_sprites 的 seq）");
            assert_eq!(
                (s.x, s.y, s.size, s.alpha, s.additive),
                (253.0, 426.0, Some((49.0, 33.0)), 255, false),
                "{rat_name}: tan sprite 几何/alpha/混合位"
            );
            assert!(s.solid.is_none(), "{rat_name}: tan 是贴图 sprite");
            // 邻居 = 对象 2 `pxbtn00.t32` 与对象 4 `pxbtn02.t32`（同 0xA130，数组序）。
            assert_eq!(
                items[tan_pos - 1].2.texture,
                TextureId(1000 + 2),
                "{rat_name}: tan 的前一个可见 sprite = pxbtn00.t32（对象 2）"
            );
            assert_eq!(
                items[tan_pos + 1].2.texture,
                TextureId(1000 + 4),
                "{rat_name}: tan 的后一个可见 sprite = pxbtn02.t32（对象 4）"
            );
            // 底栏 23 个对象里 `.tan` 恰好 1 个，且静止帧这一次提交里 tan 只出现一次。
            assert_eq!(
                items.iter().filter(|(_, _, s)| s.texture == tan_id).count(),
                1,
                "{rat_name}: tan sprite 只提交一次"
            );
            assert_eq!(
                names.iter().filter(|n| n.to_ascii_lowercase().ends_with(".tan")).count(),
                1,
                "{rat_name}: 底栏只有一张 .tan"
            );
        }
    }
}
