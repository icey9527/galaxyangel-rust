//! `--title` / `--scene NAME`：开窗，把一张 `.rat` 场景**真正画出来**。
//!
//! ```text
//! cargo run --offline -p desktop -- --title
//! cargo run --offline -p desktop -- --scene pqscr00.rat          # 暂停菜单
//! cargo run --offline -p desktop -- --title --tick 25            # 看淡入中途
//! ```
//!
//! 这是三块能力**第一次被串起来**：
//!
//! ```text
//! fmt-rat       解析 .rat          → 「9 个对象 + 各自的关键帧轨道」
//! rt-rat-scene  + 贴图尺寸 + tick  → 「这一帧按什么顺序画哪几个四边形」
//! rt-gfx        上传 + 绘制        → 屏幕上的像素
//! ```
//!
//! 在此之前它们各自有测试（47 + 54 + 40 个），但没有任何一条路径真的把三者接上。
//!
//! # 为什么默认停在 t = 59
//!
//! `.rat` 的「动画」几乎全是 alpha 在跑（`diffuse` 的高字节），标题菜单是**错峰淡入**：
//!
//! ```text
//! ptbtn00 → 51 全不透明   ptbtn01 → 53   ptbtn02 → 55   ptbtn03 → 57   ptbtn04 → 59
//! ```
//!
//! 所以 `t = 0` 只有底图（五个按钮 alpha 全是 0），**`t = 59` 才是五按钮全不透明的时刻**，
//! 而 `t = 65` 时 btn1 已经开始淡出（alpha = 162）、到 88 又归零。
//! 直接画 `end_tick()`（= `fade_out` = 120）会得到一张**全黑**的图。
//!
//! 这些数字来自 `tools/probe_rat.py` 的实测输出，不是猜的。
//!
//! # 逐帧动画（已支持）
//!
//! 早先 `rt-gfx` 没有逐帧回调，只能靠输入事件驱动重采样，
//! 于是「没人操作就停住」。现在 `rt-gfx` 有了
//! [`App::on_frame`](rt_gfx::App::on_frame)，动画由它每帧驱动
//! （[`SceneState::advance_by`]），与输入事件解耦。
//!
//! 三种模式（优先级从高到低）：
//!
//! 1. `--tick N`：**钉死**在第 N tick，永不推进，用于逐帧核对；
//! 2. `--play`：从 0 开始逐帧推进到 `rest_tick`，能看到五个按钮**错峰淡入**；
//! 3. 默认：**定格在 `rest_tick`**，开窗即完整菜单（不需要等，也不会少按钮）。
//!
//! `on_frame` 返回的列表整体接管这一帧的绘制（见 `rt_gfx::App::on_frame` 文档），
//! `on_input` 仍被调用、`selected` 变更照常生效，且因共享同一份
//! `Rc<RefCell<_>>`，选中变化在**同一帧**就画出去，没有延迟。
//!
//! 时间轴用 `dt` **累加**而非「已过墙钟 / 每帧毫秒」：`dt` 来自墙钟差值会有抖动，
//! 直接整除会在帧边界偶尔多算/少算一 tick，淡入看起来会「顿」一下。
//! `rt-gfx` 已处理首帧初值（`FIRST_FRAME_DT`）与 stall 截断（`MAX_FRAME_DT`），
//! 本模块直接用。单调不减同样保留（[`SceneState::resample_tick`] 有实测教训）。
//!
//! # 选中态
//!
//! `.rat` 里**没有**高亮层：标题菜单的五个按钮就是五张静态贴图，
//! 原版靠什么表现「当前选中哪一项」（换图 / 变色 / 额外光标 sprite）尚未逆向出来。
//! 所以本模块**只打印**选中项、**不改画面** —— 编一个高亮效果会让画面「看起来对」
//! 但与原版不符，那比不做更糟。见 [`SceneState::select`] 上的标注。
//!
//! # 本模块负责
//!
//! * `--title` / `--scene` 的资源加载、贴图尺寸填充、逐帧绘制计划转 `SpriteDraw`
//! * 上下键在 `button_id` 之间移动、回车打印选中项、Esc 退出
//!
//! # 本模块不负责
//!
//! * `.rat` / 贴图的二进制解析（[`fmt_rat`] / [`fmt_image`]）
//! * 「这一帧画哪几个四边形」的几何（[`rt_rat_scene`]）
//! * 贴图上传与 GPU 绘制（[`rt_gfx`]）

// 子模块：一个文件/目录一个职责，见各自文件头的说明。
pub(crate) mod album;
mod anim;
pub(crate) mod config;
pub(crate) mod cursor_layer;
pub(crate) mod dialog;
mod label;
mod load;
/// 标题 LOGO / 鉴赏 Movie 的全屏影片层（`fmt_movie::MoviePlayer` 的 GPU 包装 +
/// `movie.tbl` 查表）。`pub(crate)`：ADV 的 `movie_scene::MovieScene` 也复用它。
pub(crate) mod movie;
mod report;
pub(crate) mod saveload;
mod state;

#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw, SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::assets_source::Assets;
use crate::modes::router;
use crate::modes::title::cursor_layer::CursorLayer;

use self::load::load_scene;
use self::report::report_scene;
use self::state::SceneState;

// ---------------------------------------------------------------------------
// 常量
// ---------------------------------------------------------------------------

/// 默认场景：标题主菜单（`ga_base.tbl` 的 `TEX32.TITLE` 指向 `title.tbl`，
/// 后者指向 `ptscr00.rat` —— 见 `apps/desktop/src/assets_source.rs` 的测试）。
const DEFAULT_SCENE: &str = "ptscr00.rat";

/// 标题主菜单的场景名，供**子界面**（`state.rs` 的弹窗 / 鉴赏 / 设置）引用。
///
/// 与 [`DEFAULT_SCENE`] 是同一个值，但不能直接把它 `pub(super)` 掉：
/// 那个常量属于本模块的入口层（`windowed_title` 的默认值），
/// 而这里这份是「子界面退回去的那个场景」—— 两者为什么相同是一个**事实**，
/// 不是同一个常量。写成一个别名搭桥，将来「默认启动场景」与
/// 「回标题的目标」如果分家，改这里就行。
pub(super) const DEFAULT_TITLE_SCENE: &str = DEFAULT_SCENE;

/// 标题画面 BGM 的资源名（`dat\gadat010.pak+title.wav`，实测 44100 Hz /
/// 2ch IMA ADPCM / 100.100 秒）。
const TITLE_BGM: &str = "title.wav";

// ---------------------------------------------------------------------------
// 入口
// ---------------------------------------------------------------------------

/// 标题画面的**结局**：玩家离开时想去哪。
///
/// # 为什么不是 `ExitCode`
///
/// `ExitCode` 只能表达「成功 / 失败」，表达不了「成功，但请接着跑 ADV」。
/// 而「新游戏」正是这种情况 —— 它不是错误，也不是「没事发生」。
///
/// # 为什么不用全局静态量 / `Rc<Cell<bool>>`
///
/// 那会让「谁置的 / 谁读的 / 什么时候清」分开在三个地方，测试也测不了。
/// 用返回值的话，单测可以直接断言「点按钮 1 → 得到 `NewGame`」，
/// 不需要开窗、不需要 GPU。这与 [`SceneState::take_exit_request`] 的取向一致：
/// **请求是状态的一部分，由宿主读一次消化掉。**
/// 注：**不是** `Copy` 了 —— `LoadSave` 携带一份 `LoadedSaveGame`（里面有
/// `Box<ProgressSave>`），复制它会默默多一份存档在内存里。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TitleOutcome {
    /// 正常关窗 / 在「退出确认框」`pdscr00.rat` 上点了「是」—— 进程该结束了。
    ///
    /// 注意「点标题菜单的退出按钮」**不**直接得到这个结局：它先弹确认框
    /// （[`TitleOutcome::LoadSave`] 的邻居 `PendingDialog` 那条链），
    /// 点了「是」才走到这里。
    Quit,
    /// 玩家点了「新游戏」：关掉标题画面，接着跑 ADV 第一句。
    ///
    /// 宿主（`main.rs`）看到它就调 `adv::windowed_adv(None, mode)`，
    /// 后者会从 `id.tbl[ID_0001]` → `0000.scn` 开始（`docs/85` §6.2）。
    NewGame,
    /// 失败（开窗失败 / 场景加载失败 / `--route` 查的是不存在的按钮）。
    ///
    /// 单独立一个变体，是因为「失败」既不是「退出」也不是「新游戏」——
    /// 把它压进 `Quit` 会让 `--debug route 9` 从失败码变成成功码，
    /// 而那正是「假绿」的一种。
    Failed,
    /// 玩家在读档界面确认了某个槽：关窗，然后**带着这份存档**去 ADV。
    ///
    /// 与新游戏的区别只有一个：ADV 得从存档的场景号继续，而不是从
    /// `id.tbl[ID_0001]` 重新开始（`docs/97` §5.2 的 `[GameData+0x270]`）。
    ///
    /// 这个变体不能塞进 `NewGame`：那样 `main.rs` 会把「继续游戏」
    /// 当成「新游戏」跑（丢进度），而症状是「读档后从头开始」——
    /// 玩家会以为存档坏了。
    LoadSave(saveload::LoadedSaveGame),
}

impl TitleOutcome {
    /// 转成进程退出码。
    pub(crate) fn exit_code(self) -> ExitCode {
        match self {
            Self::Quit | Self::NewGame | Self::LoadSave(_) => ExitCode::SUCCESS,
            Self::Failed => ExitCode::FAILURE,
        }
    }
}

/// `--title` / `--scene NAME`：开窗画一张 `.rat` 场景。
///
/// `scene` 为 `None` 时画标题菜单（[`DEFAULT_SCENE`]）；
/// `tick` 为 `Some` 时冻结在该 tick（`--tick N`）。
///
/// 返回值是 [`TitleOutcome`] 而非 `ExitCode`：见该枚举的文档。
/// 两个调用者（`main.rs` 与 `debug/title.rs`）都必须处理它 ——
/// 后者只关心退出码，用 [`TitleOutcome::exit_code`] 即可。
pub(crate) fn windowed_title(
    scene: Option<&str>,
    tick: Option<u32>,
    play: bool,
    route: Option<i32>,
) -> TitleOutcome {
    // `--route N`：**不开窗**，只把「按 N 会去哪」算出来打印。
    //
    // 为什么不走开窗那条路：验收时想快速核对 5 条映射，每次开窗关窗要几秒，
    // 而且没有 GPU 的环境根本跑不了。查路由本身是纯查表，不需要窗口。
    if let Some(button_id) = route {
        return if print_route(button_id) == ExitCode::SUCCESS {
            TitleOutcome::Quit
        } else {
            TitleOutcome::Failed
        };
    }

    // `SetupFn` / `InputFn` 都要求 `'static`（见 `rt_gfx::App`），所以场景名必须
    // 拷贝一份拥有所有权的 `String` 进闭包，不能借用调用方的 `&str`。
    let scene = scene.unwrap_or(DEFAULT_SCENE).to_owned();

    println!("=== GA 桌面壳 · .rat 场景（{}）===", scene);
    println!("资源目录: {}", fmt_hub::data_dir().display());

    // 资源加载必须在开窗之前做完的策略在这里**做不到**：上传贴图要 GPU，
    // 而 GPU 只在 `on_ready` 里才有。所以失败一律在 `on_ready` 里报出来，
    // 只是那时窗口已经建好了 —— 会先闪一个空窗再关闭。这与 `--ui` 的取舍不同，
    // 原因就是 `.rat` 的贴图清单要等 `.rat` 解析完才知道，而 `--ui` 的清单是静态表。
    //
    // `on_ready`（上传贴图 + 建状态）与 `on_input`（消费状态）是两个闭包，
    // 需要共享同一份可变状态。事件循环是单线程的，`Rc<RefCell<_>>` 足够，
    // 也不必给 `SceneState` 加 `Send` —— 与 `--interactive` 同一套做法。
    let shared: Rc<RefCell<Option<SceneState>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let input_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);

    // 「这次运行期间玩家点过新游戏没有」。
    //
    // 与 `SceneState::new_game_requested` 的区别是**语义**，不是重复：
    // 状态里那个是「待消费的请求」（`take_*` 读一次就清），
    // 这个是「事件循环期间是否发生过」的**累积结论**，只置不清。
    //
    // 为什么需要它：请求在输入回调里就被消费掉了（那里要决定是否 `request_exit`），
    // 等 `app.run()` 返回时状态里已经读不到了。见下面 `let new_game = ...` 的注释。
    //
    // # 为什么必须是 `Rc<Cell<bool>>` 而不是 `Cell<bool>`
    //
    // `Cell<bool>` 的 `Clone` 是**复制值**，不是共享存储 ——
    // 用 `saw_new_game.clone()` 给闭包一份，闭包置的是它自己那一份，
    // 外部读到的永远是初始的 `false`。
    //
    // 这是**实测踩到的**：`input_saw_new_game.set(true)` 明明执行了，
    // 外部 `saw_new_game.get()` 却是 `false`。`Rc` 才让两份指向同一个格子。
    let saw_new_game = Rc::new(std::cell::Cell::new(false));
    let input_saw_new_game = Rc::clone(&saw_new_game);

    // 背景音乐：**只有标题菜单（默认场景）才开**。
    //
    // 为什么不给每个 `--scene` 都配 BGM：`title.wav` 是标题画面的曲子
    // （`docs/38` §5.3 的 `sub_41AB70`），暂停菜单 / 设置菜单在原版里
    // 各有自己的曲子，而我们还没接线那些表。乱播一首「听起来像 BGM」的
    // 比不播更糟 —— 这里只做已经有证据的那一个。
    //
    // 失败只打印、不阻断开窗：没有声卡的环境（CI、远程桌面）里
    // 标题画面本身仍然要能画出来。
    // 标题 BGM 何时起播由 `sync_title_bgm` 决定（原版 `0x41AB70` 只在标题 `.rat`
    // 真正 Show 之后 / LOGO_MOVIE 播完回到标题后调用）：
    // * `--tick N` 冻结预览不播 LOGO_MOVIE → BGM 照常；
    // * 默认 `--title` 首进标题会先播 `LOGO_MOVIE`（`0x41A9F3`），**影片期间无 BGM**，
    //   影片结束回到标题的那一帧才起标题 BGM。
    // 所以这里不提前起播，全部交给 `on_frame` 里的 `sync_title_bgm`。
    let play_logo_movie = scene == DEFAULT_SCENE && tick.is_none();
    let bgm_shared: Rc<RefCell<Option<crate::audio::BackgroundBgm>>> =
        Rc::new(RefCell::new(None));
    let ready_bgm = Rc::clone(&bgm_shared);
    let frame_bgm = Rc::clone(&bgm_shared);

    // 系统音效（悬停 / 确认 / 取消）：`PlaySysSE` 的移植（`docs/97` §2）。
    //
    // 与 BGM 不同，系统音效**所有** `.rat` 界面都要（CONFIG / ALBUM / DIALOG /
    // SAVELOAD 全都共用同一套 `0x484A` → `PlaySysSE`，见 `docs/97` §2.3），
    // 所以它不挂在 `scene == DEFAULT_SCENE` 这个条件里。
    //
    // 失败只打印、不阻断开窗：没有声卡的机器仍然要能按按钮（CI / 远程桌面）。
    let mut sys_sfx = Some(start_sys_sfx());

    // 诊断截图（只在设了 `GA_SHOT_DIR` 时启用，未设时为 `None`，零开销）。
    let mut title_shot = TitleShot::from_env();

    // 自绘鼠标指针（`SLGF_32.tbl` 的 `[Cursor]` 段，`docs/55`）。
    //
    // # 为什么要跨三个回调共享
    //
    // `on_ready` 建它（要 `Renderer` 上传贴图），`on_input` 改它的位置与悬停态，
    // `on_frame` 把它画到绘制列表**最后**。三个闭包各自 `'static`，
    // 所以只能靠 `Rc<RefCell<Option<_>>>` —— 与 `SceneState` 同一套做法。
    //
    // # 为什么不用 `CursorLayer` 直接包 `Option`
    //
    // 「表读不到」是 `on_ready` 里才知道的（要开容器），而三个闭包都得共享
    // 那个结论。`Option` 在外层，外面那两个助手函数因此不必每处都判一次。
    let cursor: SharedCursor = Rc::new(RefCell::new(None));
    let ready_cursor = Rc::clone(&cursor);
    let input_cursor = Rc::clone(&cursor);
    let frame_cursor = Rc::clone(&cursor);

    // 指针表在开窗**之前**读好。三个理由：
    //
    // 1. `App::hide_system_cursor` 是**建窗前**的 builder 开关 —— 表读到时才该
    //    藏系统光标（原版 `SetCursorPos` 里就是 `while (ShowCursor(FALSE) > 0)`，
    //    `docs/55` §6.1）；
    // 2. `cursor::load_table` 只需要 `Assets`，不碰 GPU（它只读表和 T32 头）；
    // 3. 表读不到时**不能**藏系统光标 —— 否则玩家会完全没有指针
    //    （这与 ADV 那边的取舍不同：ADV 宁可没有指针也不要两个，
    //    而 .rat 界面的按钮不依赖指针形态，没指针比没按钮更难玩）。
    let mut cursor_source = Assets::open_default()
        .map_err(|e| println!("  菜单指针：资源入口不可用（{e}）"))
        .ok()
        .and_then(|assets| {
            crate::modes::adv::cursor::load_table(&assets).map(|table| (assets, table))
        });
    let hide_cursor = cursor_source.is_some();
    if !hide_cursor {
        println!("  菜单指针：`SLGF_32.tbl` 不可用，指针层降级（系统光标保留）");
    }

    // 先建 `App`、先取句柄，再挂回调 —— 因为回调闭包**拿不到 `&mut App`**
    // （见 `rt_gfx::ExitHandle` 的文档：回调执行时 `App` 已被可变借用），
    // 而 `App::new(...).on_ready(...)` 这样的链式调用是**消费 `self`** 的，
    // 中间没有机会调 `app.exit_handle()`。
    let app = App::new(format!("GA — {scene}"), (SCREEN_WIDTH, SCREEN_HEIGHT));

    // 「退出」按钮的出口。为什么不在 `confirm()` 里直接退进程：
    // 此刻可能已经 `begin_frame()` 还没 `end_frame()`，中途退会在不完整的帧上走。
    // 所以只置位，由事件循环在这一帧画完之后干净地退。
    let exiter = app.exit_handle();
    let input_exiter = exiter.clone();

    // 确认读档过没有。与 `saw_new_game` 同形（**只置不清**）：
    //
    // `take_loaded_save()` 是「读一次就清位」，而输入回调里已经读过一次
    // （它要在那里决定是否 `request_exit`），所以真正的结论必须由闭包外的
    // `Rc<RefCell<...>>` 带出来。
    let loaded_save: Rc<RefCell<Option<saveload::LoadedSaveGame>>> = Rc::new(RefCell::new(None));
    let input_loaded_save = Rc::clone(&loaded_save);

    let app = app
        // Esc 在标题根菜单退出，但在跳转进的子界面（如 pfscr00.rat 读档画面）要返回上级场景
        // （`docs/95` §2.2 `sub_416120`），所以交由 `SceneState::handle(InputEvent::Cancel)` 统一处理。
        .exit_on_escape(false)
        // 自绘指针的模式必须关掉系统光标，否则屏幕上有两个指针。
        // 只有指针表真的读到时才关（见上面 `cursor_source` 的注释）。
        .hide_system_cursor(hide_cursor)
        .on_ready(Box::new(move |renderer: &mut Renderer| {
            let loaded = match load_scene(&scene, renderer) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("加载场景 {scene} 失败：{e}");
                    eprintln!("  可以先确认资源目录里有 gadat032.pak：");
                    eprintln!("  cargo run --offline -p desktop -- --headless");
                    return Vec::new();
                }
            };

            report_scene(&loaded, tick, play);
            let mut state = SceneState::new(loaded, tick, play);
            // Layer 2：进场景的纯状态初始化（弹窗 pending / `GAS1` 会话 /
            // `Album.tbl` / 11 槽扫描）。**必须在第一次 `sprites()` 之前**：
            // 否则第一帧的按钮锁定态 / 空槽禁用还没同步上去。
            state.enter_submode();
            // 首次进入标题 director：原版 `sub_41A470`（req[3]==0 ⇒ flags|=1）→
            // 第一次 update 请求 `{9,2,1,0x10000 | LOGO_MOVIE}` = `gadat100.pak`。
            if play_logo_movie {
                state.start_logo_movie();
            }

            // 自绘光标层：`SLGF_32.tbl:[Cursor]` → 10 张图（`docs/55`）。
            //
            // # 降级链（一层都不能省）
            //
            // 容器打不开 / 表读不到 / 一张图都没有 → `cursor::load_table` 返回 `None`
            // （已在开窗前判过，`cursor_source` 为 `None`）→ 不建 `CursorLayer`，
            // 且系统光标**一直显示着**（见 `hide_system_cursor` 的参数）。
            //
            // # 悬停几何
            //
            // 由 `CursorLayer::sync_scene` 按场景名算（它走的就是 `plan_frame`
            // 的 `dest`，与 `RatButtonManager` 的命中测试同一份矩形），
            // 所以这里只负责把表和场景名交给它。换场时 `on_frame` 会再同步一次。
            if let Some((assets, table)) = cursor_source.take() {
                let mut layer = cursor_layer::CursorLayer::load(assets, table);
                layer.sync_scene(state.scene_name());
                *ready_cursor.borrow_mut() = Some(layer);
            }
            // 系统音效实例属于**窗口**：`on_ready` 只跑一次，之后换场由
            // `SceneState::apply_pending` 把同一个实例搬到新的状态上
            // （见那里的 `next.sfx = self.sfx.take()`），所以这里挂一次就够。
            state.attach_sfx(sys_sfx.take().expect("on_ready 只跑一次"));
            state.started = Some(Instant::now());
            // GPU 侧的进场景准备（鉴赏底部栏 / 槽位文字层 / 放大图）。
            // 与 `enter_submode` 拆成两步：这一步要 `&mut Renderer`，
            // 而那一步被单测直接调（没有 GPU）。
            state.prepare_gpu(renderer);
            sync_title_bgm(&state, &mut ready_bgm.borrow_mut());
            let mut sprites = state.sprites();
            // 指针压在最上层（`docs/55` §4.1）。只在光标层建好时才 push ——
            // 没建好时系统光标是显示着的，画面不会没有指针。
            if !state.movie_active() {
                push_cursor(&ready_cursor, &mut sprites, renderer);
            }
            // 状态要留给 on_input，所以先算一次绘制列表再存进去
            *ready_shared.borrow_mut() = Some(state);
            sprites
        }))
        .on_input(Box::new(
            move |event: InputEvent, renderer: &mut Renderer| {
                // 指针位置先交给光标层：`PointerMove` 与 `Click` 都带坐标，
                // 两者都要更新「悬停态」—— 点下去的那一刻指针就在那个按钮上。
                //
                // 放在 `state.handle` 之前：`handle` 里的命中测试用的是**同一个**
                // 坐标，光标层先用它算悬停，两者看的是同一帧的同一位置。
                track_cursor_coords(&input_cursor, event);
                let mut slot = input_shared.borrow_mut();
                let sprites = match slot.as_mut() {
                    Some(state) => {
                        let s = state.handle(event, renderer);
                        // 「退出」按钮：`confirm()` 只置位，退出在这里发起。
                        //
                        // # 为什么读状态而不是让闭包自己管一个标志
                        //
                        // `handle()` 已经知道「选中项是退出对话框」这件事
                        // （它查的 `route_for_button` 就是 `--route` 用的同一条路径），
                        // 让宿主再判一次等于把同一个判据写两遍 —— 一处改了另一处不知道，
                        // 正是 `docs/01` 事故 7 的形状。
                        if state.take_exit_request() {
                            println!("  [退出] 已请求关闭窗口（帧末执行，不会截断当前帧）");
                            input_exiter.request_exit();
                        }

                        // 「确认读档」：把数据包搬到闭包外，再关窗。
                        //
                        // 关窗是必须的：`winit` 的 `EventLoop` 全进程只能建一次
                        // （`crates/rt-gfx/src/window.rs` 的 `EventLoop::new()`），
                        // 所以本进程开不出 ADV 窗口 —— 由 `main.rs` 重启自身。
                        if let Some(loaded) = state.take_loaded_save() {
                            println!(
                                "  [读档] 槽 {}（{}）：{} 个 flag，交给宿主进入 ADV",
                                loaded.slot + 1,
                                loaded.path.display(),
                                loaded.flg_popcount
                            );
                            *input_loaded_save.borrow_mut() = Some(loaded);
                            input_exiter.request_exit();
                        }

                        // 「新游戏」：**同样要关窗**，只是关窗之后宿主会接着跑 ADV。
                        //
                        // # 为什么这里必须也调 `request_exit`
                        //
                        // 第一版漏了这一句，结果是：`confirm()` 置了标志、
                        // 打印了「→ 新游戏」，但事件循环还在跑，窗口不关，
                        // 玩家看到的是「按了回车，画面没反应」，进程要等用户
                        // 手动关窗才结束 —— 而那时 `main` 才会去跑 ADV。
                        //
                        // 这是**实测发现的**（不是推断）：点按钮 1 之后日志停在
                        // 「→ 新游戏」，没有「窗口已关闭」，进程也没退出。
                        //
                        // 所以「发请求」与「关窗」是两件事，必须都做：
                        // 前者让 `main` 知道关窗后该去哪，后者让关窗真的发生。
                        if state.take_new_game_request() {
                            println!("  [新游戏] 已请求关闭标题窗口（帧末执行），随后进入 ADV");
                            input_exiter.request_exit();
                            // ★ 记到闭包外：`take_*` 读一次就清位，
                            // `app.run()` 之后再去状态里读已经读不到了。
                            // 这是**实测踩到的**：第一版在这里只调了 `request_exit`，
                            // 而 `app.run()` 之后那句 `take_new_game_request()`
                            // 永远是 false —— 窗口关了，但 ADV 没起来。
                            input_saw_new_game.set(true);
                        }
                        s
                    }
                    // 理论上走不到（输入只可能在窗口建好之后来）；给空列表即可
                    None => Vec::new(),
                };
                // 输入回调返回的列表只在**没注册 `on_frame`** 时参与绘制，
                // 但指针仍然要跟上 —— 两条路径给出的列表必须一致，
                // 否则将来去掉 `on_frame` 时指针会少一层（这类差异极难查）。
                let mut sprites = sprites;
                let movie_active = slot
                    .as_ref()
                    .is_some_and(|state| state.movie_active());
                if !movie_active {
                    push_cursor(&input_cursor, &mut sprites, renderer);
                }
                sprites
            },
        ))
        // `on_frame` 是**动画的唯一驱动**。
        //
        // 注册它之后，它返回的列表整体接管这一帧的绘制（见 `rt_gfx::App::on_frame`
        // 的文档）：`on_input` 仍然照常被调用、状态变更照常生效，只是不再决定画什么。
        // 这正是我们要的 —— `.rat` 的动画就是 alpha 随时间推进，
        // 若让「这一帧画谁的列表」取决于「这一帧有没有输入事件」，
        // 一动鼠标动画就停一帧，键盘连发时画面还会随按键节奏抽搐。
        //
        // 共享同一份 `Rc<RefCell<_>>`，所以输入造成的 `selected` 变化
        // 在同一帧内就由这里画出去，没有延迟。
        .on_frame(Box::new(move |dt: f32, renderer: &mut Renderer| {
            let mut slot = frame_shared.borrow_mut();
            match slot.as_mut() {
                Some(state) => {
                    // `flush` 先于 `maybe_request`：若上一帧发起了读回（即使本帧刚发生切场），
                    // 先把上一帧画面按当时锁定的文件名落盘，再判断当前帧是否需要新截图。
                    if let Some(shot) = title_shot.as_mut() {
                        shot.flush(renderer);
                    }
                    // 换场后让光标层的悬停矩形跟上新场景。
                    // 场景名没变就是一次字符串比较，不会每帧重读 `.rat`。
                    sync_cursor_scene(&frame_cursor, state.scene_name());
                    let mut sprites = state.frame_sprites(dt, renderer);
                    sync_title_bgm(state, &mut frame_bgm.borrow_mut());
                    if let Some(shot) = title_shot.as_mut() {
                        shot.maybe_request(state.scene_name(), state.is_shot_ready(), renderer);
                    }
                    // 指针压在所有 sprite 之上（`docs/55` §4.1）。
                    // **必须是最后一行** —— 它是「绝对最上层」的唯一落地点。
                    if !state.movie_active() {
                        push_cursor(&frame_cursor, &mut sprites, renderer);
                    }
                    sprites
                }
                // 场景没加载成功：空列表 = 清屏，等价于「这一帧什么都不画」
                None => Vec::new(),
            }
        }));

    let result = app.run();

    // 关窗就停 BGM。`stop()` 会等后台线程在下一个缓冲边界退出（≤46 ms）
    // 并打印它播了多少 —— 不打印的话「有没有真的响」只能靠听，
    // 而验收的人未必在听得见的环境里。
    if let Some(bgm) = bgm_shared.borrow_mut().take() {
        report_bgm(bgm.stop());
    }

    // 系统音效的收尾：`SysSfx` 在 `Drop` 里也会停三路，但只有读到它才能
    // 把「这次运行一共触发了多少次悬停/确认/取消」打出来 ——
    // 那是「按钮音效真的接线了」在终端里唯一可核对的数字（听感不可断言）。
    //
    // 不这样做的话，`--debug title` 跑完后只能看到「每按一次就一行 se_id=N」，
    // 数不出总数，也没法确认三个入口**各自**都被走到过。
    match shared.borrow_mut().as_mut() {
        Some(state) => report_sys_sfx(state.take_sfx()),
        None => println!("系统音效：本次运行没有加载成功的场景，未触发"),
    }

    // 玩家点过「新游戏」没有。
    //
    // # 为什么不能在这里读状态
    //
    // `take_new_game_request()` 是「读一次就清位」，而**输入回调里已经读过一次**
    // （它要在那里决定是否 `request_exit`）。等 `app.run()` 返回时再去状态里读，
    // 读到的一定是 `false`。
    //
    // 所以真正的结论由 `saw_new_game`（闭包外的 `Cell<bool>`）带出来 ——
    // 它**只置不清**，语义是「这次运行期间发生过新游戏请求」。
    // 这与 `take_*` 的语义不同，两者各管一件事：
    // * `take_*`：管「事件循环这一帧要不要关窗」
    // * `saw_*`：管「`windowed_title` 的最终结局是什么」
    let new_game = saw_new_game.get();
    // 读档结局（同样由闭包外的格子带出来）。
    let loaded_save = loaded_save.borrow_mut().take();

    match result {
        Ok(()) => {
            println!("窗口已关闭。");
            if let Some(loaded) = loaded_save {
                // 「新游戏」与「读档」都可能同时被置过（玩家先点了新游戏又去读档 ——
                // 实际上不会，但读档优先更安全：它携带数据，丢了就没了）。
                println!(
                    "  [读档] 标题画面已结束，交给宿主从槽 {} 的存档进入 ADV（场景号 {:?}）",
                    loaded.slot + 1,
                    loaded.target_scene_id
                );
                TitleOutcome::LoadSave(loaded)
            } else if new_game {
                // 不在这里直接调 ADV：`windowed_title` 的职责是**报告结局**，
                // 由宿主（`main.rs`）决定下一步。这样单测能只测「按了按钮 1
                // → 结局是 NewGame」，不必真的开一个 ADV。
                println!("  [新游戏] 标题画面已结束，交给宿主进入 ADV");
                TitleOutcome::NewGame
            } else {
                TitleOutcome::Quit
            }
        }
        Err(e) => {
            eprintln!("窗口模式失败：{e}");
            eprintln!("  无 GPU / 无桌面会话时用 --headless 验证资源链路：");
            eprintln!("  cargo run --offline -p desktop -- --headless");
            TitleOutcome::Failed
        }
    }
}

/// 游戏内叠层类型：整屏子模式（Load/Save/Config）vs 模态弹窗叠加（Dialog）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum OverlayKind {
    SubScene,
    Dialog,
}

/// 合成游戏内叠层的最终精灵列表：
/// - `Dialog` 垫上冻结的 ADV 帧作为底图，再叠上弹窗精灵；
/// - `SubScene`（Load / Save / Config）保持整屏替换，不垫底图。
fn compose_overlay_sprites(
    kind: OverlayKind,
    mut adv_sprites: Vec<SpriteDraw>,
    mut overlay_sprites: Vec<SpriteDraw>,
) -> Vec<SpriteDraw> {
    if kind == OverlayKind::Dialog {
        adv_sprites.append(&mut overlay_sprites);
        adv_sprites
    } else {
        overlay_sprites
    }
}

/// 单窗口完整游戏入口：在同一 `EventLoop` / `Window` 内运行标题与子界面，
/// 点「新游戏」或「读档确认」后直接在原窗口内无缝切入 ADV（不再关闭重启新窗口）。
pub(crate) fn windowed_game(adv_mode: crate::adv_text::GameMode) -> ExitCode {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum OverlayParent {
        Adv,
    }

    enum GamePhase {
        Title {
            state: SceneState,
            bgm: Option<crate::audio::BackgroundBgm>,
        },
        Adv(crate::modes::adv::AdvSession),
        Overlay {
            parent: OverlayParent,
            kind: OverlayKind,
            suspended_adv: Option<crate::modes::adv::AdvSession>,
            state: SceneState,
            bgm: Option<crate::audio::BackgroundBgm>,
            from_config: bool,
        },
        Empty,
    }

    enum PhaseDrive {
        Input(InputEvent),
        Frame(f32),
    }

    enum PhaseTransition {
        None,
        StartAdv {
            loaded_save: Option<saveload::LoadedSaveGame>,
            sfx: Option<crate::audio::sys_sfx::SysSfx>,
        },
        OpenAdvOverlay {
            request: router::SceneRequest,
        },
        OverlayBackToAdv,
        OverlayLoadSave {
            loaded_save: saveload::LoadedSaveGame,
            sfx: Option<crate::audio::sys_sfx::SysSfx>,
        },
        OverlayToTitle {
            sfx: Option<crate::audio::sys_sfx::SysSfx>,
        },
        /// ★ `\Exit(4)`（director 8 / title，`docs/78` §1.2、`docs/107`）：
        /// ADV 阶段要求回标题 —— 同一窗口内换回 `GamePhase::Title`，**不退出进程**。
        AdvToTitle,
    }

    fn pump_phase(
        slot: &mut GamePhase,
        drive: PhaseDrive,
        renderer: &mut Renderer,
        adv_mode: crate::adv_text::GameMode,
        exiter: &rt_gfx::window::ExitHandle,
        anim: &rt_gfx::window::AnimateHandle,
        cursor: &SharedCursor,
        title_shot: &mut Option<TitleShot>,
    ) -> Vec<SpriteDraw> {
        let mut sprites_out = Vec::new();
        let transition = match slot {
            GamePhase::Title { state, bgm } => {
                let mut sprites = match drive {
                    PhaseDrive::Input(event) => {
                        track_cursor_coords(cursor, event);
                        state.handle(event, renderer)
                    }
                    PhaseDrive::Frame(dt) => {
                        if let Some(shot) = title_shot.as_mut() {
                            shot.flush(renderer);
                        }
                        sync_cursor_scene(cursor, state.scene_name());
                        let s = state.frame_sprites(dt.min(0.05), renderer);
                        if state.is_fading_out_to_exit() {
                            if let Some(b) = bgm.take() {
                                report_bgm(b.stop());
                            }
                        }
                        s
                    }
                };
                sync_title_bgm(state, bgm);
                if state.take_exit_request() {
                    if let Some(b) = bgm.take() {
                        report_bgm(b.stop());
                    }
                    exiter.request_exit();
                }
                if let Some(loaded) = state.take_loaded_save() {
                    println!(
                        "  [读档] 槽 {} · {} · 时间 {:04}/{:02}/{:02} {:02}:{:02} · {} 个 flag · 场景号 {:?}（同窗切入 ADV）",
                        loaded.slot + 1,
                        loaded.path.display(),
                        loaded.time.year,
                        loaded.time.month,
                        loaded.time.day,
                        loaded.time.hour,
                        loaded.time.minute,
                        loaded.flg_popcount,
                        loaded.target_scene_id
                    );
                    if let Some(b) = bgm.take() {
                        report_bgm(b.stop());
                    }
                    let sfx = state.take_sfx();
                    state.release_gpu(renderer);
                    // docs/163：title 阶段退出（→ ADV）且旧场景已全部 drain → 清掉常驻 GPU
                    // 上传缓存（此刻所有 title 条目只剩缓存自持 1 份，真删；窗口级光标等仍
                    // 被持有的条目只 retired，不删仍可画）。不在这里清 CPU `tex_cache`：
                    // 同一窗口的 ADV 阶段还要接着用（与 `OverlayBackToAdv` 同一个理由）。
                    renderer.clear_cached_textures();
                    PhaseTransition::StartAdv {
                        loaded_save: Some(loaded),
                        sfx,
                    }
                } else if state.take_new_game_request() {
                    println!("  [新游戏] 同窗无缝切入 ADV（0000.scn）");
                    if let Some(b) = bgm.take() {
                        report_bgm(b.stop());
                    }
                    let sfx = state.take_sfx();
                    state.release_gpu(renderer);
                    // docs/163：同上（新游戏 → ADV 的 title 退出时机）。
                    renderer.clear_cached_textures();
                    PhaseTransition::StartAdv {
                        loaded_save: None,
                        sfx,
                    }
                } else {
                    if matches!(drive, PhaseDrive::Frame(_)) {
                        if let Some(shot) = title_shot.as_mut() {
                            shot.maybe_request(
                                state.scene_name(),
                                state.is_shot_ready(),
                                renderer,
                            );
                        }
                        anim.set(true);
                    }
                    // 影片在屏：原版 `type 9` 的 `CD3DCursor::Show(0)`（`sub_41A970` 写
                    // movie 请求前 / `sub_412E30` ctor）—— 指针隐藏；回到标题再显示。
                    if !state.movie_active() {
                        push_cursor(cursor, &mut sprites, renderer);
                    }
                    sprites_out = sprites;
                    PhaseTransition::None
                }
            }
            GamePhase::Adv(session) => {
                match drive {
                    PhaseDrive::Input(event) => {
                        // docs/134：窗口级 CursorLayer 也全程跟着真实指针走 ——
                        // 否则进叠层/回标题的第一帧，它会画在标题阶段留下的旧坐标上；
                        // 叠层打开的第一帧（还没收到叠层内 PointerMove）就会跳一下。
                        track_cursor_coords(cursor, event);
                        session.handle(event);
                    }
                    PhaseDrive::Frame(dt) => {
                        session.tick(dt);
                        let _ = session.maybe_request_shot(renderer);
                    }
                }
                if let Some(request) = session.take_scene_request() {
                    PhaseTransition::OpenAdvOverlay { request }
                } else if session.take_title_request() {
                    // ★ `\Exit(4)` → director 8 (title)：脚本要求回标题。
                    // 由下面的 `AdvToTitle` 分支换回 `GamePhase::Title`
                    // （停 ADV 音频 + 释放贴图 + 标题已有初始化路径），
                    // 而不是 `exit_handle.request_exit()`。
                    PhaseTransition::AdvToTitle
                } else {
                    let sprites = session.sprites(renderer);
                    if matches!(drive, PhaseDrive::Frame(_)) {
                        session.flush_shot(renderer);
                    }
                    anim.set(session.busy());
                    sprites_out = sprites;
                    PhaseTransition::None
                }
            }
            GamePhase::Overlay {
                parent: OverlayParent::Adv,
                kind,
                suspended_adv,
                state,
                ..
            } => {
                let over = match drive {
                    PhaseDrive::Input(event) => {
                        track_cursor_coords(cursor, event);
                        // docs/134：被挂起的 ADV 也要知道真实指针在哪 ——
                        // 只记 mouse_pos（不派发点击/推进），这样 `OverlayBackToAdv`
                        // 之后 ADV 的自绘指针与真实指针在同一位置，不会跳回旧坐标。
                        if let Some(adv) = suspended_adv.as_mut() {
                            adv.observe_host_pointer(event);
                        }
                        state.handle(event, renderer)
                    }
                    PhaseDrive::Frame(dt) => {
                        sync_cursor_scene(cursor, state.scene_name());
                        state.frame_sprites(dt.min(0.05), renderer)
                    }
                };
                // Dialog 叠层必须垫上冻结的 ADV 底图（不 tick / 不 handle），SubScene 整屏替换。
                let adv_sprites = match (*kind, suspended_adv.as_mut()) {
                    // docs/134：底图**不含** ADV 自绘指针（下面 `push_cursor` 会画
                    // 窗口级 CursorLayer 的唯一一套）；之前直接用 `adv.sprites()`
                    // 会把 ADV 的指针和这一套同时画出来 → 两个箭头。
                    (OverlayKind::Dialog, Some(adv)) => adv.sprites_without_cursor(renderer),
                    _ => Vec::new(),
                };
                let mut sprites = compose_overlay_sprites(*kind, adv_sprites, over);
                push_cursor(cursor, &mut sprites, renderer);
                sprites_out = sprites;
                if let Some(loaded) = state.take_loaded_save() {
                    println!(
                        "  [读档] 游戏内读档槽 {} · {}（替换当前 ADV 会话）",
                        loaded.slot + 1,
                        loaded.path.display()
                    );
                    let sfx = state.take_sfx();
                    PhaseTransition::OverlayLoadSave {
                        loaded_save: loaded,
                        sfx,
                    }
                } else if let Some(exit) = state.take_overlay_exit() {
                    match exit {
                        state::OverlayExit::BackToParent => PhaseTransition::OverlayBackToAdv,
                        state::OverlayExit::ToTitle => {
                            let sfx = state.take_sfx();
                            PhaseTransition::OverlayToTitle { sfx }
                        }
                        state::OverlayExit::Quit => {
                            exiter.request_exit();
                            PhaseTransition::None
                        }
                    }
                } else {
                    if matches!(drive, PhaseDrive::Frame(_)) {
                        anim.set(true);
                    }
                    PhaseTransition::None
                }
            }
            GamePhase::Empty => PhaseTransition::None,
        };

        match transition {
            PhaseTransition::None => sprites_out,
            PhaseTransition::StartAdv { loaded_save, sfx } => {
                // ★ docs/158：读档后去哪由快照尾部 `[452]`（= `ProgressRecord::unknown_tail_u32[0]`）
                // 决定：1=ADV（原版请求 `{1,1,1,1}` → `sub_42B730`），5=map（`sub_416030` 原版发
                // `{5,1,1,1}` → `sub_40EB70` Init payload!=0 → `node+4964 ← snapshot[456]`）。
                // 真档 ga01..ga11 全是 1，只有玩家在地图暂停菜单里存的档才会是 5。
                let load_map_block = loaded_save
                    .as_ref()
                    .and_then(|s| loaded_save_returns_to_map(&s.progress));
                // ★ docs/162：`[452]==5` → `restore_only_for_map = true`：原版 `sub_416030`
                //   发 `{5,1,1,1}` → `sub_40EB70` map Init，**不建 ADV 节点**（不取指 / 不 advance /
                //   不写 tail[452]）；`[452]!=5` 的 ADV 读档路径原样不动。
                match crate::modes::adv::AdvSession::start(
                    None,
                    adv_mode,
                    renderer,
                    exiter.clone(),
                    sfx,
                    loaded_save,
                    true,
                    load_map_block.is_some(),
                ) {
                    Ok(mut session) => {
                        session.seed_pointer(cursor_coords(cursor));
                        if let Some(block) = load_map_block {
                            // 地图已在 restore-only `start` 里按 `[456]` 打开（不看 state[3]）；
                            // 这里只打一行日志。
                            println!(
                                "  [读档] 快照尾部 [452]=5 → 按 [456]={block} 回地图（原版请求 {{5,1,1,1}}；type=5 不建 ADV 节点）"
                            );
                        }
                        let sprites = session.sprites(renderer);
                        anim.set(session.busy());
                        *slot = GamePhase::Adv(session);
                        sprites
                    }
                    Err(e) => {
                        eprintln!("切入 ADV 失败：{e}");
                        exiter.request_exit();
                        Vec::new()
                    }
                }
            }
            PhaseTransition::OpenAdvOverlay { request } => {
                let GamePhase::Adv(mut adv) = std::mem::replace(slot, GamePhase::Empty) else {
                    exiter.request_exit();
                    return Vec::new();
                };
                let resolved = match router::resolve(request, None) {
                    Ok(path) => path,
                    Err(e) => {
                        eprintln!("  [叠层] 路由解析失败：{e}");
                        let sprites = adv.sprites(renderer);
                        *slot = GamePhase::Adv(adv);
                        return sprites;
                    }
                };
                let Some(rat_name) = resolved.entry().map(str::to_owned) else {
                    eprintln!("  [叠层] 路由未返回 .rat 入口：{request:?}");
                    let sprites = adv.sprites(renderer);
                    *slot = GamePhase::Adv(adv);
                    return sprites;
                };
                let loaded = match load_scene(&rat_name, renderer) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("  [叠层] 加载场景 {rat_name} 失败：{e}");
                        let sprites = adv.sprites(renderer);
                        *slot = GamePhase::Adv(adv);
                        return sprites;
                    }
                };
                report_scene(&loaded, None, false);
                let kind = if request.kind == router::SceneKind::Dialog {
                    OverlayKind::Dialog
                } else {
                    OverlayKind::SubScene
                };
                if kind == OverlayKind::SubScene {
                    crate::audio::fade_out_all_ms(crate::audio::STOP_FADE_OUT_MS);
                }
                let mut state = SceneState::new(loaded, None, true);
                state.set_overlay_mode(true);
                if let Some(sfx) = adv.take_sfx() {
                    state.attach_sfx(sfx);
                }
                let from_config = request.kind == router::SceneKind::Config;
                match request.kind {
                    router::SceneKind::Config => {
                        state.set_config_origin(state::ConfigOrigin::InGame);
                    }
                    router::SceneKind::Save => {
                        let snap = adv.snapshot_progress(saveload::now_as_save_time());
                        state.set_save_snapshot(snap);
                    }
                    router::SceneKind::Dialog => {
                        match request.dialog {
                            Some(router::DialogVariant::GoTitle) => {
                                state.set_pending_dialog(
                                    dialog::DialogKind::GoTitle,
                                    dialog::DialogAction::ReturnToTitle,
                                    DEFAULT_TITLE_SCENE,
                                );
                            }
                            // ★ docs/126：`\Exit(5)` eyecatch 的按钮 108 → `{4,3,1,5}`
                            //   （`0x40E45C`）。之前这里只认 GoTitle，GoNext 会落进
                            //   `enter_submode` 的兜底 `ReturnToTitle`。确认/取消都由
                            //   `apply_dialog_resolution` → `perform_dialog_action` 在
                            //   overlay_mode 下置 `BackToParent`（回 suspended ADV，再由
                            //   eyecatch 的 `next_requested` 转 SetEffect(2)→Finished→ADV）。
                            Some(router::DialogVariant::GoNext) => {
                                state.set_pending_dialog(
                                    dialog::DialogKind::GoNext,
                                    dialog::DialogAction::GoNext,
                                    DEFAULT_TITLE_SCENE,
                                );
                            }
                            _ => {}
                        }
                        state.set_overlay_exit_kind(Some(state::OverlayExit::BackToParent));
                    }
                    _ => {}
                }
                state.enter_submode();
                state.started = Some(Instant::now());
                state.prepare_gpu(renderer);
                sync_cursor_scene(cursor, state.scene_name());
                let adv_sprites = if kind == OverlayKind::Dialog {
                    // 同 `GamePhase::Overlay`：底图不带 ADV 自绘指针，下面统一 push 宿主的那一套。
                    adv.sprites_without_cursor(renderer)
                } else {
                    Vec::new()
                };
                let mut sprites = compose_overlay_sprites(kind, adv_sprites, state.sprites());
                push_cursor(cursor, &mut sprites, renderer);
                anim.set(true);
                *slot = GamePhase::Overlay {
                    parent: OverlayParent::Adv,
                    kind,
                    suspended_adv: Some(adv),
                    state,
                    bgm: None,
                    from_config,
                };
                sprites
            }
            PhaseTransition::OverlayBackToAdv => {
                let GamePhase::Overlay {
                    mut suspended_adv,
                    mut state,
                    mut bgm,
                    from_config,
                    ..
                } = std::mem::replace(slot, GamePhase::Empty)
                else {
                    exiter.request_exit();
                    return Vec::new();
                };
                if let Some(b) = bgm.take() {
                    report_bgm(b.stop());
                }
                let sfx = state.take_sfx();
                // ★ docs/131：对话框的结论（110/112→1、111→2，原版 `sub_40DDD0`）必须随
                //   弹栈写回父场景请求 `+0x0C`（`sub_404B20` `0x404BEA`）。之前这里不转交，
                //   suspended ADV 里的 eyecatch 只凭 108 时置的 `next_requested` 就淡出，
                //   于是「点否也继续」。取消 → 2 → 过场 `0x40E00A cmp [eax+0xC],1` 不成立
                //   → 留在静止帧。非 Dialog 叠层为 None（不写回）。
                let dialog_result = state.take_overlay_dialog_result();
                state.release_gpu(renderer);
                if let Some(mut adv) = suspended_adv.take() {
                    adv.attach_sfx(sfx);
                    if let Some(result) = dialog_result {
                        adv.on_overlay_dialog_result(result);
                    }
                    // 父级恢复：从暂停菜单进的叠层，Esc/返回要回到菜单
                    // （HANDOFF #4；docs/95 §2.2）；eyecatch 等非菜单叠层内部判据自动跳过。
                    adv.restore_menu_parent();
                    if from_config {
                        let path = config::gas1_io::default_settings_path();
                        if let Ok(gas1) = config::gas1_io::load_or_default(&path) {
                            adv.apply_runtime_config(&gas1.settings);
                        }
                    }
                    let sprites = adv.sprites(renderer);
                    anim.set(adv.busy());
                    *slot = GamePhase::Adv(adv);
                    sprites
                } else {
                    report_sys_sfx(sfx);
                    exiter.request_exit();
                    Vec::new()
                }
            }
            PhaseTransition::OverlayLoadSave { loaded_save, sfx } => {
                let GamePhase::Overlay {
                    suspended_adv,
                    mut state,
                    mut bgm,
                    ..
                } = std::mem::replace(slot, GamePhase::Empty)
                else {
                    report_sys_sfx(sfx);
                    exiter.request_exit();
                    return Vec::new();
                };
                if let Some(b) = bgm.take() {
                    report_bgm(b.stop());
                }
                if let Some(mut adv) = suspended_adv {
                    adv.release_gpu(renderer);
                }
                state.release_gpu(renderer);
                // docs/163：挂起的 ADV 与叠层都已 release → 清常驻 GPU 上传缓存（真删）。
                renderer.clear_cached_textures();
                // ★ docs/158：同 `StartAdv` 的 `[452]==5 → 回地图 [456] 块`（payload!=0）。
                // ★ docs/162：`[452]==5` 走 restore-only（不建 ADV 节点 / 不 advance / tail 不变）。
                let load_map_block = loaded_save_returns_to_map(&loaded_save.progress);
                match crate::modes::adv::AdvSession::start(
                    None,
                    adv_mode,
                    renderer,
                    exiter.clone(),
                    sfx,
                    Some(loaded_save),
                    true,
                    load_map_block.is_some(),
                ) {
                    Ok(mut session) => {
                        session.seed_pointer(cursor_coords(cursor));
                        if let Some(block) = load_map_block {
                            println!(
                                "  [读档] 快照尾部 [452]=5 → 按 [456]={block} 回地图（原版请求 {{5,1,1,1}}；type=5 不建 ADV 节点）"
                            );
                        }
                        let sprites = session.sprites(renderer);
                        anim.set(session.busy());
                        *slot = GamePhase::Adv(session);
                        sprites
                    }
                    Err(e) => {
                        eprintln!("读档切入 ADV 失败：{e}");
                        exiter.request_exit();
                        Vec::new()
                    }
                }
            }
            PhaseTransition::OverlayToTitle { sfx } => {
                let GamePhase::Overlay {
                    suspended_adv,
                    mut state,
                    mut bgm,
                    ..
                } = std::mem::replace(slot, GamePhase::Empty)
                else {
                    report_sys_sfx(sfx);
                    exiter.request_exit();
                    return Vec::new();
                };
                if let Some(b) = bgm.take() {
                    report_bgm(b.stop());
                }
                if let Some(mut adv) = suspended_adv {
                    adv.release_gpu(renderer);
                }
                state.release_gpu(renderer);
                // docs/163：叠层与挂起的 ADV 都已 release → 清常驻 GPU 上传缓存（真删）。
                renderer.clear_cached_textures();
                // 旧阶段已清理完：走标题已有的初始化路径（两处回标题共用
                // `enter_title`，不复制第二份）。
                // GoTitle 对话框：原版 `0x40B3C0 RequestScene(8, 1, 1)` ⇒ req[3]=1
                // ⇒ `sub_41A470` 不置 flags&1 ⇒ **不播** LOGO_MOVIE（直接进标题 + BGM）。
                enter_title(slot, renderer, cursor, anim, exiter, sfx, false)
            }
            PhaseTransition::AdvToTitle => {
                // ★ `\Exit(4)` → director 8 (title)：`GamePhase::Adv` → `GamePhase::Title`。
                //
                // 原版 `0x423686 mov ecx,8` 写 `{type=8, sub=1, stage=1, payload}`，
                // 由主循环重建 `title` 节点（`0x41A2D0`，`docs/78` §1.2、`docs/107`）。
                // 这里**不**调 `exiter.request_exit()`：进程继续，同一窗口回到标题。
                //
                // 旧 ADV 的收尾顺序（对称于 `OverlayToTitle` 的清理）：
                // 1. 停 ADV 音频（`driver.shutdown_audio` → 语音/SE/BGM 全部停掉）；
                // 2. 释放 ADV 占用的 GPU 贴图（`release_gpu`，含立绘/.rat/参窗过场 GC）；
                // 3. 取走窗口级系统音效实例，原样交给新标题（不重开、不丢）。
                // `adv` 在函数返回前离开作用域，最后一并 drop。
                let GamePhase::Adv(mut adv) = std::mem::replace(slot, GamePhase::Empty) else {
                    exiter.request_exit();
                    return Vec::new();
                };
                adv.shutdown_audio();
                adv.release_gpu(renderer);
                let sfx = adv.take_sfx();
                // `\Exit(4)`：`0x4236A7` 写 `{type=8, sub=1, stage=1, payload=0}`
                // ⇒ req[3]==0 ⇒ `sub_41A470` 置 flags&1 ⇒ 播 `LOGO_MOVIE`（gadat100）再回标题。
                enter_title(slot, renderer, cursor, anim, exiter, sfx, true)
            }
        }
    }

    /// 从已清理完的 `GamePhase::Empty` 槽重新进入标题阶段。
    ///
    /// 两个入口共用：`OverlayToTitle`（GoTitle 确认后）与 `AdvToTitle`
    /// （`\Exit(4)` 回标题）。走的是标题**已有**的初始化路径
    /// （`load_scene(DEFAULT_TITLE_SCENE)` → `SceneState::new` → `enter_submode`
    /// → `prepare_gpu` → `start_title_bgm`），与 `on_ready` 里的首次进入一致；
    /// 不复制第二份初始化。
    ///
    /// 调用方负责先释放旧阶段的音频/贴图并把 `*slot` 置为 `GamePhase::Empty`；
    /// `sfx` 是窗口级系统音效实例（`SysSfx` 没有 `Clone`，所以由调用方 `take()` 交来）。
    fn enter_title(
        slot: &mut GamePhase,
        renderer: &mut Renderer,
        cursor: &SharedCursor,
        anim: &rt_gfx::window::AnimateHandle,
        exiter: &rt_gfx::window::ExitHandle,
        sfx: Option<crate::audio::sys_sfx::SysSfx>,
        play_logo_movie: bool,
    ) -> Vec<SpriteDraw> {
        match load_scene(DEFAULT_TITLE_SCENE, renderer) {
            Ok(loaded) => {
                report_scene(&loaded, None, true);
                let mut next_state = SceneState::new(loaded, None, true);
                next_state.enter_submode();
                if play_logo_movie {
                    next_state.start_logo_movie();
                }
                if let Some(sfx) = sfx {
                    next_state.attach_sfx(sfx);
                }
                next_state.started = Some(Instant::now());
                next_state.prepare_gpu(renderer);
                sync_cursor_scene(cursor, next_state.scene_name());
                // 影片在屏时 `sync_title_bgm` 不会起 BGM（原版 LOGO_MOVIE 播完才
                // `sub_41AB70(this,1)` 起标题 BGM）；无影片 / 跳过 / 失败回退时立刻起。
                let mut next_bgm = None;
                sync_title_bgm(&next_state, &mut next_bgm);
                let mut sprites = next_state.sprites();
                if !next_state.movie_active() {
                    push_cursor(cursor, &mut sprites, renderer);
                }
                anim.set(true);
                *slot = GamePhase::Title {
                    state: next_state,
                    bgm: next_bgm,
                };
                sprites
            }
            Err(e) => {
                eprintln!("回标题加载 {DEFAULT_TITLE_SCENE} 失败：{e}");
                report_sys_sfx(sfx);
                exiter.request_exit();
                Vec::new()
            }
        }
    }

    let scene = DEFAULT_SCENE.to_owned();
    println!("=== Galaxy Angel · 单窗口完整流程（{} → ADV）===", scene);
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let phase: Rc<RefCell<GamePhase>> = Rc::new(RefCell::new(GamePhase::Empty));
    let ready_phase = Rc::clone(&phase);
    let input_phase = Rc::clone(&phase);
    let frame_phase = Rc::clone(&phase);

    // 首进标题会先播 LOGO_MOVIE（原版 req[3]==0）：BGM 推迟到影片播完由
    // `sync_title_bgm` 起播（见 `enter_title` 里同样的说明）。
    let mut initial_bgm: Option<crate::audio::BackgroundBgm> = None;
    let mut sys_sfx = Some(start_sys_sfx());
    let title_shot: Rc<RefCell<Option<TitleShot>>> = Rc::new(RefCell::new(TitleShot::from_env()));
    let input_shot = Rc::clone(&title_shot);
    let frame_shot = Rc::clone(&title_shot);

    let cursor: SharedCursor = Rc::new(RefCell::new(None));
    let ready_cursor = Rc::clone(&cursor);
    let input_cursor = Rc::clone(&cursor);
    let frame_cursor = Rc::clone(&cursor);

    let mut cursor_source = Assets::open_default()
        .map_err(|e| println!("  菜单指针：资源入口不可用（{e}）"))
        .ok()
        .and_then(|assets| {
            crate::modes::adv::cursor::load_table(&assets).map(|table| (assets, table))
        });
    let hide_cursor = cursor_source.is_some();

    let app = App::new("Galaxy Angel", (SCREEN_WIDTH, SCREEN_HEIGHT));
    let exiter = app.exit_handle();
    let anim = app.animate_handle();
    let input_exiter = exiter.clone();
    let frame_exiter = exiter.clone();
    let input_anim = anim.clone();

    let app = app
        .exit_on_escape(false)
        .hide_system_cursor(hide_cursor)
        .on_ready(Box::new(move |renderer: &mut Renderer| {
            let loaded = match load_scene(&scene, renderer) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("加载场景 {scene} 失败：{e}");
                    return Vec::new();
                }
            };
            report_scene(&loaded, None, true);
            let mut state = SceneState::new(loaded, None, true);
            state.enter_submode();
            // 首次进入标题 director：req[3]==0 ⇒ 播 LOGO_MOVIE（`0x41A9F3`）。
            state.start_logo_movie();
            if let Some((assets, table)) = cursor_source.take() {
                let mut layer = cursor_layer::CursorLayer::load(assets, table);
                layer.sync_scene(state.scene_name());
                *ready_cursor.borrow_mut() = Some(layer);
            }
            state.attach_sfx(sys_sfx.take().expect("on_ready 只跑一次"));
            state.started = Some(Instant::now());
            state.prepare_gpu(renderer);
            let mut sprites = state.sprites();
            if !state.movie_active() {
                push_cursor(&ready_cursor, &mut sprites, renderer);
            }
            *ready_phase.borrow_mut() = GamePhase::Title {
                state,
                bgm: initial_bgm.take(),
            };
            sprites
        }))
        .on_input(Box::new(move |event: InputEvent, renderer: &mut Renderer| {
            let mut slot = input_phase.borrow_mut();
            let mut shot = input_shot.borrow_mut();
            pump_phase(
                &mut slot,
                PhaseDrive::Input(event),
                renderer,
                adv_mode,
                &input_exiter,
                &input_anim,
                &input_cursor,
                &mut shot,
            )
        }))
        .on_frame(Box::new(move |dt: f32, renderer: &mut Renderer| {
            let mut slot = frame_phase.borrow_mut();
            let mut shot = frame_shot.borrow_mut();
            pump_phase(
                &mut slot,
                PhaseDrive::Frame(dt),
                renderer,
                adv_mode,
                &frame_exiter,
                &anim,
                &frame_cursor,
                &mut shot,
            )
        }));

    let result = app.run();
    // docs/146：窗口关闭 = 进程级「已解码贴图」LRU 的终点，清掉 CPU 像素。
    // （`SceneState::release_gpu` 不在这里清：`OverlayBackToAdv` 也会调它，
    // 那时挂起的 ADV 会话还要接着用同一张缓存。）
    crate::tex_cache::clear();
    match &mut *phase.borrow_mut() {
        GamePhase::Title { state, bgm } => {
            if let Some(b) = bgm.take() {
                report_bgm(b.stop());
            }
            report_sys_sfx(state.take_sfx());
        }
        GamePhase::Adv(session) => {
            // 关窗时若还停在 ADV 阶段（玩家直接关窗）：同样收掉 ADV 音频再交还
            // 系统音效 —— 与 `AdvToTitle` 的清理对称（BGM 不该随线程被硬砍）。
            session.shutdown_audio();
            report_sys_sfx(session.take_sfx());
        }
        GamePhase::Overlay {
            suspended_adv,
            state,
            bgm,
            ..
        } => {
            if let Some(b) = bgm.take() {
                report_bgm(b.stop());
            }
            report_sys_sfx(state.take_sfx());
            drop(suspended_adv.take());
        }
        GamePhase::Empty => {}
    }

    match result {
        Ok(()) => {
            println!("窗口已关闭。");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("窗口模式失败：{e}");
            ExitCode::FAILURE
        }
    }
}

/// 若事件携带逻辑坐标（移动或点击），同步给光标层（不重复引入新的输入匹配分支）。
fn track_cursor_coords(shared: &SharedCursor, event: InputEvent) {
    match event {
        InputEvent::PointerMove { x, y } | InputEvent::Click { x, y } => {
            track_cursor(shared, x, y);
        }
        InputEvent::PointerLeave => {
            if let Some(layer) = shared.borrow_mut().as_mut() {
                layer.leave();
            }
        }
        _ => {}
    }
}

/// 窗口级光标当前坐标（切入 ADV 时给新会话播种 `mouse_pos`）。
fn cursor_coords(shared: &SharedCursor) -> Option<(f32, f32)> {
    shared.borrow().as_ref().and_then(|layer| layer.mouse())
}

/// 把光标层挂到这几条回调上（在 `SceneState` 之后调用，见各处的调用点）。
///
/// # 为什么单独一个类型
///
/// 光标层要跨三个回调共享（`on_ready` 建、`on_input` 改位置、`on_frame` 画），
/// 而每个回调已经是各自独立的 `'static` 闭包。把它放进 `Rc<RefCell<_>>`
/// 与 `SceneState` **并列**（而不是塞进 `SceneState`）：后者是 `state.rs` 的
/// 类型，本任务不动那个文件；而且光标是**窗口级**表现层（换场不重建），
/// 与「场景状态」的寿命本来就不同。
type SharedCursor = Rc<RefCell<Option<CursorLayer>>>;

/// 给绘制列表补上自绘光标（**必须是最后一步**，`docs/55` §4.1）。
///
/// 光标层没建立（表读不到）时什么都不做 —— 那时系统光标是显示着的，
/// 画面里有一个箭头，不会出现「没有指针」。
fn push_cursor(shared: &SharedCursor, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
    let mut slot = shared.borrow_mut();
    if let Some(layer) = slot.as_mut() {
        layer.append(sprites, renderer);
    }
}

/// 把指针位置交给光标层（`PointerMove` / `Click`）。
fn track_cursor(shared: &SharedCursor, x: f32, y: f32) {
    let mut slot = shared.borrow_mut();
    if let Some(layer) = slot.as_mut() {
        layer.update_pointer(x, y);
    }
}

/// 换场后让光标层的悬停矩形跟上新场景（场景名没变就是一次字符串比较）。
fn sync_cursor_scene(shared: &SharedCursor, scene_name: &str) {
    let mut slot = shared.borrow_mut();
    if let Some(layer) = slot.as_mut() {
        layer.sync_scene(scene_name);
    }
}

/// 打印系统音效的收尾统计（与 [`report_bgm`] 同形）。
///
/// 停三路会等线程收尾（最多「一个缓冲 + 100 ms 淡出」），换来「关窗不咔」。
fn report_sys_sfx(sfx: Option<crate::audio::sys_sfx::SysSfx>) {
    let Some(mut sfx) = sfx else {
        return;
    };
    // 先读数再停（`stop_all` 不改变计数，但读的顺序更直观）
    let (hover, confirm, cancel) = sfx.play_counts();
    let (requested, started) = sfx.counts();
    sfx.stop_all();
    println!(
        "系统音效收尾：悬停 {hover} 次 / 确认 {confirm} 次 / 取消 {cancel} 次\
         （共请求 {requested}，实际起播线程 {started}）"
    );
    for why in sfx.diagnostics() {
        eprintln!("  [系统音效] {why}");
    }
}

/// 起系统音效播放器（`PlaySysSE`）。
///
/// 不返回 `Option`：`SysSfx::open()` 自己会把「容器打不开」记进诊断，
/// 之后每次播放都是空操作。这样 `SceneState` 那边不用为「有没有音频」
/// 分叉 —— 它只需要知道「有个东西可以调 play_hover()」。
///
/// 打印一行说明**映射表**，因为「按了按钮没声音」最可能的两种原因是
/// 「容器里没有 `ses_0001.wav`」和「机器没声卡」，而这两条在终端上
/// 长得完全一样 —— 先把映射打出来，至少能排除第一种。
fn start_sys_sfx() -> crate::audio::sys_sfx::SysSfx {
    use crate::audio::sys_sfx::SYS_SFX;
    let sfx = crate::audio::sys_sfx::SysSfx::open();
    let (hover_name, confirm_name, cancel_name) = (SYS_SFX[0].1, SYS_SFX[1].1, SYS_SFX[2].1);
    println!(
        "系统音效: 悬停 {hover_name} / 确认 {confirm_name} / 取消 {cancel_name}\
         （ga_syssnd.idx {}, 增益 {}）",
        if sfx.index_loaded() {
            "已读到"
        } else {
            "读不到，用内置映射"
        },
        crate::audio::gain::DEFAULT_SE_GAIN
    );
    for over in sfx.index_overrides() {
        println!("  [索引覆盖] se_id {} → {}", over.0, over.1);
    }
    for why in sfx.diagnostics() {
        eprintln!("  [系统音效] {why}");
    }
    debug_assert_eq!(sfx.counts(), (0, 0), "开窗时不该已经放过声音");
    sfx
}

/// 起标题 BGM（原版参数：增益 700、3000 ms sin 淡入、循环）。
///
/// 返回 `None` = 起不来（没有音频设备、容器里没 `title.wav`）。
/// **失败不阻断开窗**：标题画面本身与声音无关，一个没有声卡的机器
/// 仍然要能看画面（CI 与远程桌面就是这样）。
fn sync_title_bgm(state: &SceneState, bgm: &mut Option<crate::audio::BackgroundBgm>) {
    let on_title = state.scene_name().eq_ignore_ascii_case(DEFAULT_SCENE);
    // 影片在屏（LOGO_MOVIE / 鉴赏 Movie）：原版标题 BGM 要等影片播完回到标题才由
    // `sub_41AB70(this,1)` 起播 —— 影片期间停掉标题 BGM。
    let leaving = !on_title
        || state.is_fading_out()
        || state.is_fading_out_to_exit()
        || state.movie_active();
    if leaving {
        if let Some(b) = bgm.take() {
            report_bgm(b.stop());
        }
    } else if bgm.is_none() && !state.in_modal() {
        *bgm = start_title_bgm();
    }
}

fn start_title_bgm() -> Option<crate::audio::BackgroundBgm> {
    // 容器打不开时直接返回 —— 画面那条路会自己再报一次更详细的错，
    // 这里重复报会把真正的失败原因淹掉。
    let lib = match crate::audio::library::Library::open_default() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("标题 BGM 跳过（容器打不开：{e}）");
            return None;
        }
    };
    println!(
        "标题 BGM: {TITLE_BGM}（增益 {}、淡入 {} ms、循环）",
        crate::audio::gain::DEFAULT_BGM_GAIN,
        crate::audio::gain::DEFAULT_FADE_IN_MS
    );
    Some(crate::audio::BackgroundBgm::start(
        lib,
        crate::audio::PlayRequest::title_bgm(TITLE_BGM),
    ))
}

/// 打印 BGM 的收尾统计（验证「真的出声了」的终端证据）。
///
/// # 为什么不打印「峰值额外内存」
///
/// `--title` 是**窗口**模式，进程里同时有 GPU 渲染（贴图上传、交换链）。
/// `K32GetProcessMemoryInfo` 是进程粒度的，实测在这里会报出 300+ MiB 的
/// 峰值 —— 那全是渲染的，与音频无关。把它打出来会让人以为
/// 「播一首 4.4 MB 的歌要 300 MB」。
///
/// 音频的流式证据由 `--play-audio`（不开窗、不碰 GPU）给出，
/// 那里的 `peak_extra_bytes` 才是干净的测量。这里只报
/// **与音频强相关**的实测数字：设备返回码、写入量、时长、遍数、缓冲池大小。
fn report_bgm(result: Result<crate::audio::PlayReport, String>) {
    match result {
        Ok(r) => {
            let open_ok = r.call_report.map(|c| c.open == 0).unwrap_or(false);
            println!(
                "标题 BGM 收尾：waveOut {} | 写入 {} 个缓冲 / {} 字节 / {:.1} 秒 / {} 遍",
                if open_ok {
                    "MMSYSERR_NOERROR"
                } else {
                    "失败"
                },
                r.buffers,
                r.bytes,
                r.audio_secs(),
                r.passes
            );
            println!(
                "  缓冲池 {} 字节（常数，与播放时长无关）；\
                 流式内存测量见 --play-audio（本模式有 GPU 渲染，进程内存不可比）",
                r.pool_bytes
            );
        }
        Err(e) => eprintln!("标题 BGM 结束时报错：{e}"),
    }
}

/// `--route N`：打印「标题菜单按第 N 个按钮会去哪」，**不开窗**。
///
/// # 为什么不复用 [`SceneState::route_for_button`]
///
/// 那个要一个已经加载好的场景（只为了拿 `buttonID` 与标签）。`--route`
/// 在**没有任何场景**的情况下也要能跑（资源目录里连 `ptscr00.rat` 都没有时，
/// 至少能看出是路由表的问题还是资源的问题），所以走独立的一条路。
///
/// 先报启动入口（`BASE:ENTRY`），再按「用户按了什么 → 代码查哪张表 →
/// 资源是什么」的顺序打印，验收时一眼能对。实测输出：
///
/// ```text
/// === 标题菜单按钮 3 的路由 ===
/// （参考）启动入口 BASE:ENTRY → 场景 title（8）
/// 按钮 3 → 场景 config（14）
///   路由 BASE 的 [CONFIG] 段 → TEX32 的 [TEX32]:CONFIG
///   资源 dat\gadat032.pak+poscr01.rat
/// ```
pub(crate) fn print_route(button_id: i32) -> ExitCode {
    println!("=== 标题菜单按钮 {button_id} 的路由 ===");
    // 先报启动入口：它和「按按钮」是两条互不相干的路（ENTRY 决定开局进哪，
    // 按钮决定进了标题之后去哪），混在一起看容易误以为按钮 1..5 之一就是入口。
    match router::resolve_startup() {
        Ok(kind) => println!(
            "（参考）启动入口 BASE:ENTRY → 场景 {}（{}）",
            kind.entry_name(),
            kind.id()
        ),
        Err(e) => println!("（参考）启动入口读不到：{e}"),
    }

    let Some(request) = router::title_button_target(button_id) else {
        eprintln!(
            "标题菜单没有 buttonID {button_id}（实测 ptbtn00..04 的 buttonID 是 1..5，见 sub_41AD20）"
        );
        return ExitCode::FAILURE;
    };

    let variant = match request.dialog {
        Some(v) => format!("，dialog 变体 {}（{}）", v.key(), v.id()),
        None => String::new(),
    };
    println!(
        "按钮 {button_id} → 场景 {}（{}）{variant}",
        request.kind.entry_name(),
        request.kind.id()
    );

    match router::rule_for(request) {
        Some(rule) => match rule.table {
            Some(t) => println!(
                "  路由 {} 的 [{}] 段 → {} 的 [{}]:{}",
                t.base_section, t.base_key, rule.section, rule.section, rule.key
            ),
            None => println!("  路由 ga_base.tbl 的 [{}]:{}", rule.section, rule.key),
        },
        None => println!("  路由：未确定（这张表还没查清）"),
    }

    match router::resolve(request, None) {
        Ok(path) => {
            println!("  资源 {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("  资源：未确定 —— {e}");
            // 「路由未确定」不是错误：它是一条已知的、刻意的空缺。
            // 但「表里查不到」是错误（数据/代码不一致），要用失败码区分开。
            match e {
                router::RouteError::NoRule(_) | router::RouteError::MissingDialogVariant => {
                    ExitCode::SUCCESS
                }
                _ => ExitCode::FAILURE,
            }
        }
    }
}

/// 标题 / `.rat` 场景的诊断截图状态（只在设了 `GA_SHOT_DIR` 时启用）。
///
/// 未设 `GA_SHOT_DIR` 时为 `None`（玩家路径零开销）；开启后在首帧/稳定帧
/// 自动通过 `rt-gfx` 读回保存一张 `<scene_stem>.png`（如 `ptscr00.png` / `pqscr00.png`），
/// 每个场景只存一次，不每帧刷盘。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TitleShot {
    dir: PathBuf,
    /// 已请求读回、正等下一帧 `take_capture()` 落盘的 `(scene_key, filename)`。
    pending: Option<(String, String)>,
    /// 本次运行中已处理过的场景（小写名），防同场景重复写盘。
    saved_scenes: BTreeSet<String>,
}

impl TitleShot {
    fn from_env() -> Option<Self> {
        let dir = crate::modes::shot_dir_from_env()?;
        Some(Self {
            dir,
            pending: None,
            saved_scenes: BTreeSet::new(),
        })
    }

    /// 由场景文件名推导截图文件名：`<scene_stem>.png`。
    fn filename_for(scene_name: &str) -> String {
        let stem = std::path::Path::new(scene_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("scene");
        format!("{}.png", stem.to_ascii_lowercase())
    }

    /// 判断本帧是否应发起 GPU 读回；返回 `Some(filename)` 时需要调用 `request_capture`。
    fn plan_request(&mut self, scene_name: &str, ready: bool) -> Option<String> {
        if !ready || self.pending.is_some() {
            return None;
        }
        let key = scene_name.to_ascii_lowercase();
        if self.saved_scenes.contains(&key) {
            return None;
        }
        let filename = Self::filename_for(scene_name);
        self.pending = Some((key, filename.clone()));
        Some(filename)
    }

    fn maybe_request(&mut self, scene_name: &str, ready: bool, renderer: &mut Renderer) -> bool {
        if self.plan_request(scene_name, ready).is_some() {
            renderer.request_capture();
            true
        } else {
            false
        }
    }

    /// 把读回帧写盘并登记场景已完成截图（无论写盘成功与否都只试一次，避免每帧刷错误日志）。
    fn save_pending(&mut self, frame: &rt_gfx::CapturedFrame) {
        let Some((key, filename)) = self.pending.take() else {
            return;
        };
        self.saved_scenes.insert(key);
        match crate::modes::save_captured_frame(&self.dir, &filename, frame) {
            Ok(path) => println!(
                "  [截图] {} ({}x{})",
                path.display(),
                frame.width,
                frame.height
            ),
            Err(e) => println!("  [截图] {e}"),
        }
    }

    fn flush(&mut self, renderer: &mut Renderer) {
        let Some(frame) = renderer.take_capture() else {
            return;
        };
        self.save_pending(&frame);
    }
}

/// docs/158：读档后是否直接回地图 —— 原版 `sub_416030` 读档完成（主 rat 淡出 18501 + `flag&4`）
/// 时发的请求类型取自快照尾部 `[452]`（`ProgressRecord::unknown_tail_u32[0]`）：
/// `5` = map（请求 `{5,1,1,1}` → `sub_40EB70` Init `payload!=0` → `node+4964 ← snapshot[456]`）；
/// `1` = ADV。真实 ga01..ga11 全是 `1`，只有「map Esc → 暂停菜单 → Save」产生的档才是 `[5,block]`。
///
/// 返回 `Some(块号 = [456])` 时，`StartAdv` / `OverlayLoadSave` 两条读档路都把
/// `restore_only_for_map = true` 传给 `AdvSession::start`（docs/162）：type=5 不建 ADV 节点，
/// 只恢复存档状态（不取指 / 不 advance / `sub_422700` 不跑 ⇒ tail 保持 `[5,block]`），
/// 然后按 `[456]` 直接进 map Init（`node+4964 ← [456]`）。
///
/// 时序：原版要等 SAVELOAD 主 `.rat` `SetEffect(2)` 播完（`18501` + `IsShow==false` + `flag&4`）
/// 才发请求；我方的等价物是 `title/state.rs` 的 `finish_exit_fade`（docs/139）：
/// tick 到 `exit_fade_tick == fade_out == 50` 的那一帧之后、下一帧 `apply_pending` 才交出
/// `loaded_save` → 本函数才被调用（与原版「本帧写请求、下一帧 `sub_404B20` 消费」同拍）。
pub(crate) fn loaded_save_returns_to_map(progress: &fmt_save::ProgressSave) -> Option<u32> {
    let tail = progress.record.unknown_tail_u32;
    (tail[0] == 5).then_some(tail[1])
}

#[cfg(test)]
mod load_tail_tests {
    use super::loaded_save_returns_to_map;

    fn progress(tail: [u32; 2]) -> fmt_save::ProgressSave {
        let mut record = fmt_save::ProgressRecord::default();
        record.unknown_tail_u32 = tail;
        fmt_save::ProgressSave {
            time: fmt_save::SaveTime::default(),
            block1_len: 28,
            unknown_18: [0; 7],
            record_len: 460,
            record,
            after_record: Vec::new(),
        }
    }

    /// docs/158：`[452]==5` → 回地图 `[456]` 块；真实档的 `[1, block]` / 新档 `[1,0]` → 仍走 ADV。
    #[test]
    fn loaded_save_returns_to_map_only_for_tail_452_equal_5() {
        assert_eq!(progress([1, 0]).record.unknown_tail_u32, [1, 0], "default = sub_412570 [1,0]");
        assert_eq!(loaded_save_returns_to_map(&progress([1, 0])), None, "[1,0] → ADV（新档默认）");
        assert_eq!(loaded_save_returns_to_map(&progress([1, 1])), None, "真实 ga05/06 [1,1] → ADV");
        assert_eq!(
            loaded_save_returns_to_map(&progress([1, 3])),
            None,
            "真实 ga07..11 [1,3] → ADV，不是回地图"
        );
        assert_eq!(
            loaded_save_returns_to_map(&progress([5, 3])),
            Some(3),
            "map Esc 存的 [5,3] → 回 BLOCK3（payload!=0）"
        );
        assert_eq!(
            loaded_save_returns_to_map(&progress([5, 0])),
            Some(0),
            "[5,0] → 回 BLOCK0（0 也是有效块号）"
        );
    }
}
