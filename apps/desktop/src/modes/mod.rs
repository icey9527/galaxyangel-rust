//! 八个互斥入口的实现，一个子模块一个。
//!
//! ```text
//! cli::Action           动作                本目录里的入口
//! ─────────────────────────────────────────────────────────────
//! Help                  打印帮助            cli::print_help（在 cli.rs）
//! Headless              --headless [--ui]   headless::headless
//! DumpWindow            --dump-window KEY   dump::dump_window
//! Adv                   --adv               adv::windowed_adv
//! Interactive           --interactive       interactive::windowed_interactive
//! Title                 --title / --scene   title::windowed_title
//! PlayAudio             --play-audio NAME   play::play_audio
//! Ui                    --ui                ui::windowed_ui
//! Default               (无参数)            plain::windowed
//! ```
//!
//! `route` 不是入口，是 [`title`] 与 `--route` 共用的**场景路由表**
//! （按钮 → 场景类型 → `.rat`），放在这里是因为它不属于任何一个模式。
//!
//! # 为什么分文件
//!
//! main.rs 曾经 933 行、7 个模式挤在一起，加第 8 个模式（`docs/21` 规划的
//! Battle / Cutscene）就要破 1200 行。现在每个模式的实现与它自己的注释、
//! 失败提示、验收串都待在自己文件里，加模式不再动别人的代码。
//!
//! `interactive` 就是按这个约定加的第 8 个入口：新文件 + 在 `cli.rs` 里注册，
//! 没有改动其它任何模式。
//!
//! # 本模块负责
//!
//! * 声明各模式子模块
//! * 放**跨两个以上模式**共用的东西（[`TALK_WIN`]、[`load_windows`]、
//!   [`report_load_error`]）—— 只被一个模式用的辅助函数留在那个模式自己的文件里，
//!   这里绝不重复实现一份
//!
//! # 本模块不负责
//!
//! * 命令行解析（在 `cli.rs`）
//! * 顶层分派（在 `main.rs` 的 `main()`）
//! * 容器/表/贴图/字体/GPU 的任何实际解析（各 `crates/*` 负责，见 `docs/14` §2）

pub(crate) mod adv;
pub(crate) mod plain;
// SLG（战斗，director type 2）与它的结算画面（type 3）：M1 最小闭环开发占位（docs/177）。
pub(crate) mod slg;
pub(crate) mod slg_result;

// 调试专用入口。整块受 `debug-tools` feature 控制：
//
// 发布构建（`--no-default-features`）里这些模块**一行都不编译**，所以
// 「发布版是不是还带着调试代码」不是靠自觉，而是编译器保证的
// （残留的引用会直接变成 unresolved 错误，见 main.rs 的分派处）。
#[cfg(feature = "debug-tools")]
pub(crate) mod debug;
#[cfg(feature = "debug-tools")]
pub(crate) mod dump;
#[cfg(feature = "debug-tools")]
pub(crate) mod headless;
#[cfg(feature = "debug-tools")]
pub(crate) mod interactive;
#[cfg(feature = "debug-tools")]
pub(crate) mod play;
#[cfg(feature = "debug-tools")]
pub(crate) mod sweep;
#[cfg(feature = "debug-tools")]
pub(crate) mod ui;

// 标题画面与它的路由表**不进 cfg**：玩家一启动就该看到标题菜单，
// 那是游戏本体的入口，不是调试功能。调试旋钮（`--scene` / `--tick` /
// `--play`）留在 `debug` 里，这里只保留「画标题 + 按按钮能跳」这条主路径。
//
// 曾经把它和 `router` 一起放进 debug-tools，结果是发布版无参数启动只画
// 一张 `pawwin.t32`，看起来像「游戏坏了」。
pub(crate) mod router;
pub(crate) mod title;

// 原版最小的 5 个场景类（对象 24~32 字节，`sub_405C70` 的 case
// 5/6/9/15/16）。它们的构造函数只做「装 vtable + 清指针」，行为全在
// vtable 槽里，所以共用一份舞台 [`minimal`]：
//
// | 模块 | 类型号 | 对象大小 | 构造函数 | vtable |
// |---|---:|---:|---|---|
// | [`gameover`] | 17 | 24 B | `0x40E550` | `0x4D3CD4` |
// | [`chaptertitle`] | 7 | 28 B | `0x40C1D0` | `0x4D391C` |
// | [`menu`] | 16 | 28 B | `0x412740` | `0x4D3E84` |
// | [`eyecatch`] | 6 | 32 B | `0x40DF40` | `0x4D3C34` |
// | [`param`] | 10 | 32 B | `0x413510` | `0x4D3FD8` |
//
// 与 `title` / `router` 一样**不进 `cfg(feature = "debug-tools")`**：
// 它们是游戏流程的一部分（游戏结束、章节过场、暂停菜单），不是调试旋钮。
pub(crate) mod chaptertitle;
pub(crate) mod eyecatch;
// 舰内游走（`map`，director type 5）：docs/136 §B / docs/137。M1 先做与 `AdvScene`
// 同生命周期的子场景（`AdvScene::map`），不走独立 `GamePhase`。
pub(crate) mod map;
pub(crate) mod gameover;
pub(crate) mod menu;
pub(crate) mod minimal;
pub(crate) mod param;

use crate::assets::LoadError;
use crate::ui_layout::{self, DrawOrder, UiError, UiLoadReport};

/// 阶段 1/3 的验收贴图：ADV 正文框（`docs/11` §6.2，实测 504×134 @ (122,341)）。
///
/// 被三个模式共用（`headless` 单贴图验收 / `plain` 默认窗口 / `cli` 的帮助文本），
/// 所以放在这里而不是某个具体模式里。
pub(crate) const TALK_WIN: &str = "pawwin.t32";

/// 按绘制策略取窗口清单。
///
/// `Layered` 走 [`ui_layout::decode_windows`]（最常用那条入口），
/// `Priority` 才走带参数的版本，这样默认路径不会因为多一个参数而绕开公开 API。
///
/// 四个模式共用（`headless` 的 `--ui` / `ui` / `dump` / `adv`），所以留在本文件。
pub(crate) fn load_windows(order: DrawOrder) -> Result<UiLoadReport, UiError> {
    let dir = fmt_hub::data_dir();
    match order {
        DrawOrder::Layered => ui_layout::decode_windows(&dir),
        DrawOrder::Priority => ui_layout::decode_windows_ordered(&dir, order),
    }
}

/// 加载失败时给出可操作的提示，而不是一句 Debug。
///
/// `headless` 与 `plain` 共用（两者都要读同一张 `pawwin.t32`）。
pub(crate) fn report_load_error(e: &LoadError, name: &str) {
    match e {
        LoadError::NotFound { dir, .. } => {
            eprintln!("找不到 {name}：{e}");
            eprintln!("  检查目录是否存在，且里面有 gadat030/031/032/041/042.pak");
            eprintln!("  当前目录: {}", dir.display());
        }
        LoadError::Chain(_) => eprintln!("加载失败：{e}"),
    }
}

/// 从一批名字里认出 `.prm`，建出「图元表 + 名字 → 绘制优先级」。
///
/// # 为什么放在这里
///
/// 标题（[`title::load`]）、最小模式底座（[`minimal`]）、ADV 菜单（`adv::menu`）
/// 三处都要建同一张表。按本模块的约定，「跨两个以上模式共用的东西」放这里，
/// **不重复实现三份**；`.prm` 这个后缀因此全仓只写一次。
///
/// # 为什么优先级也要一起返回
///
/// 原版 `CPRMObj::Open`（`Iks2DGrp.dll 0x62091970`）把 `.prm` 文件头 `+0x08`
/// **赋给** CGObj 的 `+0x0C`（`this->bottom = *(v5 + 8)`，`this` 是 `tagRECT*`），
/// 而 `CGMan` 的对象容器是红黑树、比较器 `sub_6208BC20` 先比 `+0x0C`
/// 再比 `+0x2C` 最后比对象指针，渲染循环 `sub_6208DA00` 按树中序遍历。
///
/// ⇒ **绘制顺序是优先级升序**，`.prm` 的优先级就在文件头里。所以它必须被
/// 录进「名字 → 优先级」这张表，与 T32/TBM 头部 `+0x08` 走同一条路；
/// 漏掉它就退回 `.rat` 自己的 `priority`（数值接近但不是同一个数，
/// 顺序在边界情况下会错）。
///
/// 返回的条目顺序与 `names` 无关（`BTreeMap`）；**名字查不到 / 解不开的 `.prm`
/// 不进表**，那种图元画不出来，`plan` 里会退化成不可见占位 —— 不猜几何。
pub(crate) fn collect_prms(
    assets: &crate::assets_source::Assets,
    names: &[String],
) -> (
    rt_rat_scene::PrmTable,
    std::collections::BTreeMap<String, u32>,
) {
    let mut table = rt_rat_scene::PrmTable::new();
    let mut priorities = std::collections::BTreeMap::new();
    for name in names {
        if !name.to_ascii_lowercase().ends_with(".prm") {
            continue;
        }
        let Ok(bytes) = assets.read_path(name) else {
            continue;
        };
        let Ok(prm) = fmt_prm::parse(&bytes) else {
            continue;
        };
        // `insert` 返回 `false` = 画不出来（非三角带 / 退化几何），那就不进表
        if table.insert(name, &prm) {
            priorities.insert(name.to_ascii_lowercase(), prm.aux);
        }
    }
    (table, priorities)
}

/// 读取诊断截图目录 `GA_SHOT_DIR`。未设或空白则返回 `None`（玩家路径零开销）。
///
/// # 开关的读取点在别处
///
/// 真正读环境变量的是 [`crate::debug_hooks::shot_dir`] —— 调试开关**只许**
/// 在那一个文件里读（关掉 `debug-tools` 时它会变成恒 `None` 的桩）。
///
/// 本函数是「**在哪存图**」这一层的门面：`adv` 与 `title` 都走它，
/// 保证两个模式的开关语义完全一致，也让「换实现」只有一处要改。
pub(crate) fn shot_dir_from_env() -> Option<std::path::PathBuf> {
    crate::debug_hooks::shot_dir()
}

// 调试开关的读取点在 `crate::debug_hooks`（唯一），本模块不直接读环境变量。
// 测试要串行化进程级环境变量时用 `crate::debug_hooks::SHOT_ENV_LOCK`。

/// 把 `rt-gfx` 读回的逻辑分辨率帧存成 `{dir}/{filename}`。
///
/// 被 `adv` 与 `title` 共用；`fmt_font::png::write_rgba` 会自动建齐父目录。
pub(crate) fn save_captured_frame(
    dir: &std::path::Path,
    filename: &str,
    frame: &rt_gfx::CapturedFrame,
) -> Result<std::path::PathBuf, String> {
    let path = dir.join(filename);
    fmt_font::png::write_rgba(&path, &frame.rgba, frame.width, frame.height)
        .map(|()| path.clone())
        .map_err(|e| format!("写盘失败 {}：{e}", path.display()))
}
