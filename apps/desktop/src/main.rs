//! GA 初代 桌面壳 —— 只做**分派**：解析命令行（`cli.rs`），再交给 `modes/` 里对应的模式。
//!
//! ```text
//! cargo run --offline -p desktop                 # 默认：开窗画初始画面
//! cargo run --offline -p desktop -- --help        # 全部开关
//! cargo run --offline -p desktop -- --adv         # 剧情模式（M3 整合）
//! cargo run --offline -p desktop -- --debug title --tick 59   # 调试（需 debug-tools）
//! ```
//!
//! # 开关 → 入口
//!
//! | 开关 | 入口 |
//! |---|---|
//! | `-h` / `--help` | [`cli::print_help`] |
//! | `--adv`（±`--script` / `--mode`） | [`modes::adv::windowed_adv`] |
//! | `--slg-preview` | [`modes::debug::slg::run_preview`]（真实战斗预览；**仅 debug-tools**，无 feature 构建打印「此构建不含预览」并失败） |
//! | `--debug <子命令>` | [`modes::debug::run`]（**仅 debug-tools**） |
//! | （无参数） | [`modes::plain::windowed`] |
//!
//! 调试功能整块在 `debug-tools` feature 后面，所以本文件的 `Debug` 分派处只有
//! **一处** `#[cfg]`。新增调试子命令不需要动这里 —— 分派在
//! `modes/debug/mod.rs` 的 `run()` 里，那里是调试功能唯一的一处分派表。
//!
//! # 分工（`docs/14-模块职责边界.md` §2）
//!
//! * 容器、分卷、Z0 → `fmt-hub`
//! * 文件名哈希 → `nametable`
//! * T32 头（含 `pos_x/pos_y/W/H`）与像素 → `fmt-image`，**本 crate 不重解**
//! * 窗口与 GPU → `rt-gfx`
//!
//! 本文件**只做分派**：不解析命令行（`cli.rs`），不实现任何模式（`modes/`）。

// 发布构建（`--no-default-features`）里 `modes/{debug,title,sweep,dump,play,
// headless,ui,interactive,router}` 整块不编译，于是 `assets::AlphaStats`、
// `audio::play`、`ui_layout::priority_order` 这类只服务调试入口的辅助项就没有
// 调用者了 —— 那 27 条 `never used` 是**预期状态**，不是代码腐烂。
//
// 只对发布形态放行，开发构建（默认带 debug-tools）仍然逐条检查死代码，
// 所以真正的腐烂还是会报出来。放行写在这里而不是各模块：改动点只有一处。
#![cfg_attr(not(feature = "debug-tools"), allow(dead_code))]

mod adv_driver;
mod adv_text;
mod assets;
mod assets_source;
// 音频接线层（`docs/38` 的逆向结论 → 真出声）。
// 在这之前 desktop 一行都没引用 `fmt_audio`，游戏全程静音。
mod audio;
mod cli;
// 调试开关的**唯一读取点**（`GA_SHOT_*` / `GA_DUMP_*` / `GA_BTN_DEBUG` / `GA_LIST`）。
//
// 模块本身**不进** `cfg(feature = "debug-tools")`：里面的查询函数分两套实现，
// 关掉 feature 时变成恒 `None` 的桩。这样调用点（业务代码）一行都不用 `cfg`，
// 「撤掉调试」就是删这个文件 —— 见它的模块文档。
mod debug_hooks;
mod modes;
mod resource_index;
mod speakers;
// 已解码贴图的有界 LRU（docs/146：\RatShow 换图 / 菜单 .rat 换屏不再重复解码）。
mod tex_cache;
mod ui_layout;

use std::process::ExitCode;

use cli::{Action, Cli};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let cli = match Cli::parse(&args) {
        Ok(cli) => cli,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };

    // 全局代码页必须在任何脚本/配置/存档读取前确定且只设一次：
    // 1) --encoding=gbk|cp932  2) GA_config.ini [CONFIG] encoding=  3) 字节探测 / 默认 GBK
    let cp = cli
        .encoding
        .unwrap_or_else(|| fmt_hub::config::detect_codepage_in_dir(&fmt_hub::data_dir()));
    codepage::set(cp);

    // 显示设置必须在**任何开窗入口**之前生效：它们改的是窗口层/渲染器的
    // 进程级初值（`--fullscreen` → 建窗属性，`--logical-size` → 逻辑分辨率），
    // 一旦某个模式已经 `App::run()`，这两个值就不再被读取了。
    //
    // 放在动作分派之前而不是各模式里：这样 `--debug <任一子命令>` 也能带这两个
    // 开关（与统一入口之前的 `--ui --fullscreen` 等组合行为一致）。
    if cli.fullscreen {
        rt_gfx::window::set_start_fullscreen(true);
    }
    if let Some((w, h)) = cli.logical_size {
        if !rt_gfx::set_logical_size(w, h) {
            eprintln!("--logical-size {w}x{h} 无效（宽高都必须大于 0）");
            return ExitCode::FAILURE;
        }
        println!("逻辑分辨率: {w}x{h}（默认 640x480）");
    }

    // 原版启动会读 `ga_base.tbl:BASE/ENTRY` 决定初始 director（`docs/83` §2.6）。
    //
    // # 这一行只是「观察」，不决定任何行为
    //
    // 我们的启动画面仍由命令行参数决定（见下面 `match cli.action`）。
    // 之所以先只打印而不接进分派，是因为：
    //
    // * 当前行为**已经正确** —— 实测数据里 `ENTRY="title"` → type 8 → 标题画面，
    //   而无参启动正是 `Action::Default` → 标题画面。**两边一致。**
    // * 把它接进分派只会**多一条可能失败的启动路径**（表读不到、值不认识），
    //   而收益（支持 mod 改 `ENTRY`）目前不是真实需求。
    //
    // 详细取舍见 `docs/83` §6（方案 A 未采纳 / 方案 C 采纳）。
    //
    // 价值在于：`ENTRY` 从此**被真的读过一次并出现在日志里**。
    // 在此之前它是纯死值 —— 如果哪天换了一份数据、`ENTRY` 不是 `title`，
    // 我们能立刻从日志看出来「数据和我们的行为已经不一致了」，
    // 而不是等玩家报告「进错画面」。
    report_entry_scene();

    match cli.action {
        Action::Help => {
            cli::print_help();
            ExitCode::SUCCESS
        }
        Action::Adv => modes::adv::windowed_adv(cli.script.as_deref(), cli.mode),
        // docs/239：顶层玩家入口 `--slg-preview`（真实战斗预览；不是 `--debug` 子命令）。
        // 仅 debug-tools 有实现；无该 feature 的构建在 run_slg_preview() 里明确报「此构建不含预览」并失败。
        Action::SlgPreview => run_slg_preview(),
        // 整个文件**唯一**的调试分派处：具体子命令怎么跑由 `modes::debug::run`
        // 决定，所以新增调试功能不需要在这一层加 cfg。
        #[cfg(feature = "debug-tools")]
        Action::Debug(cmd) => modes::debug::run(cmd),
        // 无参数启动 = 单窗口完整游戏（标题/子界面 → 新游戏或读档同窗无缝切入 ADV）。
        Action::Default => modes::title::windowed_game(cli.mode),
    }
}

/// docs/239：`--slg-preview` 的编译期分派。
///
/// * 默认 release（含 `debug-tools`）→ [`modes::debug::slg::run_preview`]（复用 SLG 沙箱：640×480 真窗口，
///   payload=0x0111、cam_script=`m2key`、auto=none 等待真实 Enter/左键、max_frames=200000、camera=cam1；
///   docs/241：M 键装载 preview=true 的真实战斗预览 → 干净预览皮肤/不压 MU103/不进入 M1 judge-finalize；
///   MU201 真实击毁 + 3.0s 爆炸演出后 preview_finished=true 冻结结束帧，打印 PREVIEW ENDED/outcome=None 并成功退出 0）；
/// * 无 `debug-tools` 的构建 → 明确打印「此构建不含预览」并返回非零（不静默退回默认窗口）。
fn run_slg_preview() -> ExitCode {
    #[cfg(feature = "debug-tools")]
    {
        modes::debug::slg::run_preview()
    }
    #[cfg(not(feature = "debug-tools"))]
    {
        eprintln!(
            "此构建不含预览（--slg-preview 需要 debug-tools feature；当前是不含调试功能的发布构建）。\n\
             看可用开关：desktop --help"
        );
        ExitCode::FAILURE
    }
}

/// 打印 `ga_base.tbl:BASE/ENTRY` 及其解释出的 director 类型（`docs/83`）。
///
/// # 铁律：这个函数**绝不能失败**
///
/// 它只写一行诊断日志。任何 I/O 错误、解析错误、缺键都必须被**吞掉并附上原因**，
/// 绝不能让启动因此中断 —— 玩家不该因为一行日志看不到标题画面。
///
/// 因此这里**不用** `?`、不 `panic`、不 `unwrap`，并且调用方也不检查返回值。
///
/// # 三种输出形态
///
/// ```text
/// [启动] BASE/ENTRY = "title" → director type 8（标题画面）
/// [启动] BASE/ENTRY = "???" → 不认识的值（原版此处同样退回标题画面）
/// [启动] BASE/ENTRY 读取失败（<原因>），按原版兜底进标题画面
/// ```
///
/// 第三种覆盖：资源目录不存在、`ga_base.tbl` 打不开、表解析失败、缺 `ENTRY` 键。
/// 全部**不是**致命错误 —— 原版在缺 `ENTRY` 时也是静默退回 type 8。
fn report_entry_scene() {
    // 资源打不开是「没装游戏数据」的正常情况（CI、单元测试），
    // 不是错误，所以措辞用「读取失败」而不是「错误」。
    let index = match crate::assets_source::Assets::open_default()
        .and_then(|a| a.read_hash(nametable::filehash("ga_base.tbl")))
        .map_err(|e| e.to_string())
        .and_then(|bytes| resource_index::ResourceIndex::parse(&bytes))
    {
        Ok(idx) => idx,
        Err(why) => {
            println!("[启动] BASE/ENTRY 读取失败（{why}），按原版兜底进标题画面");
            return;
        }
    };

    // 分开处理「键不存在」与「值不认识」：这两者对排查的意义完全不同
    // （前者是数据缺键，后者是数据写错），压成一句话会让人误判。
    let Some(raw) = index.entry_raw() else {
        println!("[启动] BASE/ENTRY 键不存在，按原版兜底进标题画面");
        return;
    };

    match index.entry_type() {
        Some(ty) => println!(
            "[启动] BASE/ENTRY = {raw:?} → director type {ty}（{}）",
            entry_scene_label(ty)
        ),
        None => println!(
            "[启动] BASE/ENTRY = {raw:?} → 不认识的值（原版此处同样退回标题画面）"
        ),
    }
}

/// director 类型号 → 中文短标签（只用于日志，不参与任何逻辑）。
///
/// 与 [`resource_index::entry_type_of`] 是**反向**的同一张表。
/// 不合并成一个函数是因为用途不同：那个负责「字符串→号」（决定行为），
/// 这个负责「号→给人看的字」（纯诊断）。混在一起会让「日志措辞」
/// 和「行为依据」耦合 —— 改个标签就可能改错行为。
fn entry_scene_label(ty: u8) -> &'static str {
    match ty {
        1 => "ADV 剧情",
        2 => "SLG",
        3 => "SLG 结果",
        4 => "对话",
        5 => "地图 / 舰内游走",
        6 => "过场插画（EYECATCH）",
        7 => "章节标题",
        8 => "标题画面",
        9 => "影片",
        10 => "参数设置",
        11 => "新游戏",
        12 => "读档",
        13 => "存档",
        14 => "设置",
        15 => "鉴赏",
        16 => "菜单",
        17 => "游戏结束",
        18 => "结局",
        19 => "测试",
        _ => "未知类型",
    }
}
