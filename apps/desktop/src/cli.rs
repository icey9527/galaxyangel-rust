//! 命令行解析 —— **整个程序里唯一读 `std::env::args()` 的地方**。
//!
//! # 两类开关
//!
//! | 类别 | 开关 | 谁用 |
//! |---|---|---|
//! | 游戏开关 | `--adv` / `--slg-preview` / `--mode` / `--fullscreen` / `--logical-size` | 玩家 |
//! | 调试入口 | `--debug <子命令> [选项]` | 只 `debug-tools` feature 下存在 |
//!
//! 判定标准只有一条：**玩家玩的时候会不会用到**。会 → 顶层；不会 → `--debug`。
//!
//! # 为什么调试开关全部收进 `--debug`
//!
//! 统一之前这里平铺了 25 个开关，其中十来个纯调试用。发布版带着它们既多一块
//! 要维护的面积，也让 `--help` 里「哪些是玩家能用的」看不出来。收进一个入口之后：
//!
//! * 顶层只剩 4 个游戏开关 + `-h/--help`（+ 开发构建的 `--debug`）
//! * 调试参数随 [`DebugCmd`] 的变体走，不再摊成 `Cli` 的十几个字段 ——
//!   发布构建里 `Cli` 连这些字段都不存在
//! * 加调试功能只改 `modes/debug/`，本文件不用动
//!
//! # 平铺开关 → 子命令 对照
//!
//! | 旧 | 新 |
//! |---|---|
//! | `--title` / `--scene NAME`（±`--tick` / `--play`） | `--debug title` |
//! | `--route N` | `--debug route N` |
//! | `--ui`（±`--hide` / `--by-priority`） | `--debug windows`（别名 `ui`） |
//! | `--headless`（±`--ui`） | `--debug headless` |
//! | `--interactive` | `--debug interactive` |
//! | `--dump-window KEY` | `--debug dump-window KEY` |
//! | `--sweep`（±`--limit` / `--verbose`） | `--debug sweep` |
//! | `--play-audio NAME`（±`--audio-*`） | `--debug play-audio NAME` |
//!
//! # 本模块负责
//!
//! * 把 `Vec<String>` 解析成 [`Cli`]
//! * 帮助文本 [`print_help`] —— 与 [`Cli`] 同一文件，避免「实现加了开关、
//!   help 忘了写」这类漂移（`docs/AUDIT-可维护性.md` M14）
//!
//! # 本模块不负责
//!
//! * 任何模式的执行、资源加载、开窗 —— 它只产出「要做什么」
//! * 调试子命令各自参数的细节（在 `modes/debug/`，本文件只认 `--debug` 这个词）
//!
//! 与其它模式一样，这里**不加 clap 等外部依赖**（项目零外部依赖）。

use rt_gfx::{SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::adv_text::GameMode;

/// 命令行要求执行的**唯一**动作。
///
/// 各入口互斥，所以用枚举而不是「一堆 bool」。
///
/// # 为什么不再是 `Eq`
///
/// `Debug(_)` 里装着 `--audio-secs`（`f64`），而 `f64` 没有 `Eq`（`NaN != NaN`）。
/// 原先的 `Eq` 本来也没人用：测试只做 `assert_eq!`（走 `PartialEq`）。去掉它
/// 比给 `DebugCmd` 编一个假的 `Eq` 诚实。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    /// `-h` / `--help`：打印帮助后退出。
    Help,
    /// `--adv`（可带 `--script` / `--mode`）：真脚本 + 真台词。
    Adv,
    /// `--slg-preview`（docs/239）：真实战斗预览（MU101 对 MU201；按 Enter/左键开始，Esc/关窗退出）。
    ///
    /// 顶层**玩家**入口（不进 `--debug`）：复用 SLG 沙箱的 `m2key` 路线（frame 3 注入 M 键装载
    /// debug 注入任务，等待真实玩家 Confirm 才开打）。仅 `debug-tools` 构建有实现；无该 feature 时
    /// `main.rs` 打印「此构建不含预览」并返回非零。
    SlgPreview,
    /// 没有已知开关：开窗只画 `pawwin.t32`。
    Default,
    /// `--debug <子命令>`：所有调试功能的统一入口。
    ///
    /// 参数不在这里：`modes::debug::DebugCmd` 已经把它们按子命令分好组了。
    /// 这样发布构建里 `Cli` 不会因为这些字段存在而保留一块调试形状的数据结构。
    #[cfg(feature = "debug-tools")]
    Debug(crate::modes::debug::DebugCmd),
}

/// 解析后的命令行。字段语义见各字段注释。
///
/// 调试相关的参数**不在这里**：它们随 `modes::debug::DebugCmd` 的变体走。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cli {
    /// 要执行的动作（互斥，见 [`Action`]）。
    pub(crate) action: Action,
    /// `--adv --script HASH`：显式指定的脚本容器 hash（十六进制）。
    ///
    /// 发布版也保留：它是「进剧情」这条游戏路径的开关（`--adv --script`），
    /// 不是调试专用的。
    pub(crate) script: Option<String>,
    /// `--adv --mode story|shipwalk|battle|cutscene`：游戏模式（默认 story）。
    pub(crate) mode: GameMode,
    /// `--fullscreen`：开窗即全屏（无边框、当前显示器），画面等比铺满。
    ///
    /// 全屏**不改逻辑分辨率**：4:3 的 640×480 画面在高分辨率屏幕上居中显示，
    /// 左右留黑边（`rt_gfx::ViewTransform` 负责），而不是把游戏改成去画 1920×1080。
    pub(crate) fullscreen: bool,
    /// `--logical-size WxH`：把**逻辑分辨率**换成 `W×H`（给高清 / 超分 mod 用）。
    ///
    /// `None` = 用 `rt_gfx::SCREEN_WIDTH`×`SCREEN_HEIGHT`（640×480）。
    /// 换掉之后所有按逻辑坐标画的元素仍然铺满对应比例，只是每个逻辑像素
    /// 对应的物理像素变了（贴图与布局表的尺寸要由 mod 自己换成新分辨率）。
    pub(crate) logical_size: Option<(u32, u32)>,
    /// `--encoding 936|932`：覆盖文本解码代码页（默认读 `GA_config.ini`，缺省 936）。
    pub(crate) encoding: Option<codepage::CodePage>,
}

impl Cli {
    /// 解析一次命令行快照（已去掉程序名）。
    ///
    /// 返回 `Err` 的情况：`--debug` 之后缺子命令 / 子命令写错 / 子命令自己的
    /// 参数不合法（例如 `--tick` 不是数字）。错误文本由 `main()` 原样打到 stderr。
    pub(crate) fn parse(args: &[String]) -> Result<Self, String> {
        // `--mode story|shipwalk`：游戏有四个模式（docs/21），默认剧情
        let mode = args
            .iter()
            .position(|a| a == "--mode")
            .and_then(|i| args.get(i + 1))
            .and_then(|s| GameMode::parse(s))
            .unwrap_or_default();
        let script = args
            .iter()
            .position(|a| a == "--script")
            .and_then(|i| args.get(i + 1))
            .cloned();

        // `--fullscreen`：开窗即全屏。**不影响动作**（它是显示属性，不是模式）。
        let fullscreen = args.iter().any(|a| a == "--fullscreen");
        // `--logical-size WxH`：换逻辑分辨率（高清 mod 入口）。
        //
        // 解析失败时报错而不是静默忽略：一个写错的分辨率会让画面按 640×480
        // 的画布去铺满 1280×960 的屏幕，看起来"能跑"但比例不对，
        // 极难从现象反推是参数打错了。
        let logical_size = match args.iter().position(|a| a == "--logical-size") {
            Some(idx) => match args.get(idx + 1) {
                Some(raw) => match parse_size(raw) {
                    Some(size) => Some(size),
                    None => {
                        return Err(format!(
                            "--logical-size 需要 WxH 形式（例如 1280x960），拿到的是 {raw:?}"
                        ));
                    }
                },
                None => {
                    return Err("--logical-size 需要 WxH 形式（例如 1280x960）".to_owned());
                }
            },
            None => None,
        };

        let encoding = parse_encoding_arg(args)?;

        // docs/239：顶层玩家入口 `--slg-preview`（真实战斗预览；不进 `--debug`）。
        let preview = args.iter().any(|a| a == "--slg-preview");

        // 动作判定。`--help` 永远优先；之后 `--debug` 必须**最先**判断：它的子命令名
        // （`title` / `ui` …）与旧的平铺开关同名，先判断别的会把调试入口整个吃掉。
        let action = if args.iter().any(|a| a == "--help" || a == "-h") {
            Action::Help
        } else {
            if preview {
                // `--slg-preview` 是独立顶层玩家入口：不与 `--adv` / `--debug`（及其子命令）混用；
                // 与 `--fullscreen` / `--logical-size` / `--encoding` 等通用开关可共存。
                // 必须在 debug_action 之前判冲突，否则 `--slg-preview --debug ...` 会被 Debug 吃掉。
                if args.iter().any(|a| a == "--adv") {
                    return Err(
                        "--slg-preview 不能与 --adv 混用：真实战斗预览是独立玩家入口；\n\
                         请单独运行 desktop --slg-preview（或改用 desktop --adv）。"
                            .to_owned(),
                    );
                }
                if args.iter().any(|a| a == "--debug") {
                    return Err(
                        "--slg-preview 不能与 --debug 混用：它是顶层玩家入口，不是调试子命令；\n\
                         请单独运行 desktop --slg-preview（调试沙箱用 desktop --debug slg ...）。"
                            .to_owned(),
                    );
                }
                // 旧的平铺调试开关同样拒绝（不能让 `--slg-preview --ui` 静默开预览）。
                if let Some(message) = legacy_switch_error(args) {
                    return Err(message);
                }
                Action::SlgPreview
            } else if let Some(debug) = debug_action(args)? {
                debug
            } else if args.iter().any(|a| a == "--adv") {
                // `--adv`：跑真脚本，显示真台词（M3 整合模式）
                Action::Adv
            } else {
                // 退化到默认入口之前先拦一道：旧的调试开关（`--ui` / `--title` …）
                // 现在都挪进了 `--debug`。如果放任它们走到这里，`desktop --ui` 会
                // **不报错地**打开一个只画 `pawwin.t32` 的窗口 —— 看起来像「--ui 的
                // 效果变了」，其实参数根本没生效。这比报错难查得多，所以这里直接拒绝。
                if let Some(message) = legacy_switch_error(args) {
                    return Err(message);
                }
                Action::Default
            }
        };

        Ok(Self {
            action,
            script,
            mode,
            fullscreen,
            logical_size,
            encoding,
        })
    }
}

/// 找到 `--debug` 并把后面的 token 交给 [`crate::modes::debug::DebugCmd::parse`]。
///
/// 调试入口整块受 `debug-tools` feature 控制，所以这里有两份实现：
///
/// * 有 feature：正常解析
/// * 没有 feature（发布构建）：`--debug` 是**未知开关**。仍然明确报错并提示，
///   而不是静默退回默认模式 —— 后者会让人以为「调试命令跑了但没输出」。
#[cfg(feature = "debug-tools")]
fn debug_action(args: &[String]) -> Result<Option<Action>, String> {
    let Some(idx) = args.iter().position(|a| a == "--debug") else {
        return Ok(None);
    };
    // `--debug` 之后的所有 token 都归调试入口；全局显示开关由它自己摘掉。
    let cmd = crate::modes::debug::DebugCmd::parse(&args[idx + 1..])?;
    Ok(Some(Action::Debug(cmd)))
}

/// 发布构建里没有 `--debug`：报错并指向 `--help`，不要静默当成无参数启动。
#[cfg(not(feature = "debug-tools"))]
fn debug_action(args: &[String]) -> Result<Option<Action>, String> {
    if args.iter().any(|a| a == "--debug") {
        return Err(
            "本构建不包含调试功能（--debug）：它由 debug-tools feature 提供，\n\
             发布构建刻意不带。看可用开关：desktop --help"
                .to_owned(),
        );
    }
    Ok(None)
}

/// 旧（平铺）调试开关 → 新子命令。用于**给出迁移提示**，不用于执行。
///
/// 为什么需要这张表：改造之后 `desktop --ui` 这种旧写法如果被静默忽略，
/// 会打开一个默认窗口 —— 现象是「画面变成只有对话框」，人不会想到是参数废了。
/// 明确报错并告知新写法，是这次重构唯一新增的行为，且只影响**已经不再支持**的
/// 调用方式（合法用法一条都不受影响）。
const LEGACY_SWITCHES: &[(&str, &str)] = &[
    ("--title", "title"),
    ("--scene", "title --scene"),
    ("--tick", "title --tick"),
    ("--play", "title --play"),
    ("--route", "route"),
    ("--ui", "windows"),
    ("--hide", "windows --hide"),
    ("--by-priority", "windows --by-priority"),
    ("--headless", "headless"),
    ("--interactive", "interactive"),
    ("--dump-window", "dump-window"),
    ("--sweep", "sweep"),
    ("--limit", "sweep --limit"),
    ("--verbose", "sweep --verbose"),
    ("--play-audio", "play-audio"),
    ("--audio-gain", "play-audio --audio-gain"),
    ("--audio-fade-ms", "play-audio --audio-fade-ms"),
    ("--audio-loop", "play-audio --audio-loop"),
    ("--audio-secs", "play-audio --audio-secs"),
];

/// 旧调试开关出现时报错，并给出新写法。`None` = 没有旧开关，正常走默认入口。
fn legacy_switch_error(args: &[String]) -> Option<String> {
    let found: Vec<(&&str, &str)> = LEGACY_SWITCHES
        .iter()
        .filter(|(old, _)| args.iter().any(|a| a == old))
        .map(|(old, new)| (old, *new))
        .collect();
    if found.is_empty() {
        return None;
    }

    // 两个形态的文案分开写：开发构建要把人指到 `--debug`（那里真能用），
    // 发布构建里 `--debug` 根本不存在，指过去等于把人带进沟里。
    #[cfg(feature = "debug-tools")]
    {
        let mut msg = String::from("调试功能已统一到 `--debug <子命令>`，以下旧开关不再支持：\n");
        for (old, new) in &found {
            msg.push_str(&format!("  {old}  →  --debug {new}\n"));
        }
        msg.push_str("\n全部子命令：desktop --debug （不带子命令会列出可用清单）\n");
        msg.push_str("或看帮助：desktop --help");
        Some(msg)
    }
    #[cfg(not(feature = "debug-tools"))]
    {
        let mut msg = String::from("以下开关在本构建里不存在：\n");
        for (old, _) in &found {
            msg.push_str(&format!("  {old}\n"));
        }
        msg.push_str("\n本构建是**发布形态**，调试功能（场景预览、窗口导出、批量统计、");
        msg.push_str("单曲播放等）在编译期就已经剔除了，发布版刻意不带。\n");
        msg.push_str("可用开关见：desktop --help");
        Some(msg)
    }
}

fn parse_encoding_arg(args: &[String]) -> Result<Option<codepage::CodePage>, String> {
    for (idx, arg) in args.iter().enumerate() {
        if let Some(val) = arg.strip_prefix("--encoding=") {
            return codepage::CodePage::parse(val)
                .map(Some)
                .ok_or_else(|| format!("--encoding 需要 936 或 932，拿到的是 {val:?}"));
        }
        if arg == "--encoding" {
            let val = args
                .get(idx + 1)
                .ok_or_else(|| "--encoding 需要 936 或 932".to_owned())?;
            return codepage::CodePage::parse(val)
                .map(Some)
                .ok_or_else(|| format!("--encoding 需要 936 或 932，拿到的是 {val:?}"));
        }
    }
    Ok(None)
}

/// 解析 `WxH`（也接受 `W*H` 与 `W,H`）形式的尺寸。
///
/// 三种分隔符都收：命令行里 `1280x960` 最常见，但 `*` 与 `,` 也常被写成
/// 这个意思，而**拒绝它们**只会让用户去猜格式（错误信息里已经把正确形式
/// 写出来了，所以放宽没有代价）。
///
/// 宽或高为 0 时返回 `None`：0 会让缩放系数变成无穷大，画面会整个消失。
fn parse_size(raw: &str) -> Option<(u32, u32)> {
    let (w, h) = raw
        .split_once(['x', 'X', '*', ','])
        .or_else(|| raw.split_once(['×']))?;
    let w = w.trim().parse::<u32>().ok()?;
    let h = h.trim().parse::<u32>().ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    Some((w, h))
}

/// 帮助文本。与 [`Cli`] 同文件，开关一改这里就看得见（`docs/AUDIT-可维护性.md` M14）。
///
/// 调试节由 [`crate::modes::debug::print_help_section`] 生成（表驱动，
/// 不会出现「加了子命令没写帮助」）；发布构建里那段代码不参与编译，
/// 所以调试节整节消失。
pub(crate) fn print_help() {
    print!("{}", help_text());
    print_debug_help();
    println!();
    println!("窗口模式下按 Esc 退出；F11 切换全屏。");
    println!("资源目录默认 D:\\ga\\Dat，可用环境变量 GA_DAT_DIR 覆盖。");
}

/// 帮助文本主体（游戏 + 显示节；纯函数，供单测断言 `--help` 文案确实含各入口说明）。
///
/// 调试节由 [`print_debug_help`] 追加（表驱动，见 [`crate::modes::debug::print_help_section`]）。
pub(crate) fn help_text() -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(s, "GA 初代 桌面壳");
    let _ = writeln!(s);
    let _ = writeln!(s, "用法: desktop [选项]");
    let _ = writeln!(s);
    let _ = writeln!(s, "游戏:");
    let _ = writeln!(
        s,
        "  (无参数)       开 {SCREEN_WIDTH}x{SCREEN_HEIGHT} 窗口，绘制 {}",
        crate::modes::TALK_WIN
    );
    let _ = writeln!(s, "  --adv          开窗，跑真脚本并显示真台词（M3 整合模式）");
    let _ = writeln!(s, "  --adv --script HASH");
    let _ = writeln!(s, "                 指定脚本的容器 hash（十六进制）；默认取一份已知的");
    let _ = writeln!(s, "  --adv --mode story|shipwalk|battle|cutscene");
    let _ = writeln!(s, "                 游戏模式（默认 story）。不同模式显示不同的 UI 窗口集。");
    let _ = writeln!(s, "                 story   = 对话框 + 立绘框");
    let _ = writeln!(s, "                 shipwalk = 再加地点/时间 HUD（舰内游走）");
    let _ = writeln!(s, "                 battle / cutscene = 窗口集尚未逆向，目前不显示任何常驻窗口");
    let _ = writeln!(
        s,
        "  --slg-preview  真实战斗预览：MU101 对 MU201（WE200+WE202 单舰子集），按 Enter/左键开始，"
    );
    let _ = writeln!(
        s,
        "                 中按 Backspace 结束并返回等待；预览结束看 MU201 被击毁（不结算原版胜负），Esc/关窗退出；"
    );
    let _ = writeln!(
        s,
        "                 当前为真实子集预览（非原版完整战斗/非默认局），不结算原版胜负、不回写剧情"
    );
    #[cfg(not(feature = "debug-tools"))]
    {
        let _ = writeln!(s, "                 （此构建不含预览：需要 debug-tools feature）");
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "显示（与具体模式无关，可配合任一开窗入口）：");
    let _ = writeln!(s, "  --fullscreen   开窗即全屏（无边框、当前显示器）。");
    let _ = writeln!(s, "                 逻辑分辨率不变，4:3 画面等比铺满并居中，左右留黑边；");
    let _ = writeln!(s, "                 窗口模式下运行时也可按 F11 来回切换。");
    let _ = writeln!(s, "  --logical-size WxH");
    let _ = writeln!(
        s,
        "                 把**逻辑分辨率**换成 W×H（默认 {SCREEN_WIDTH}x{SCREEN_HEIGHT}）。"
    );
    let _ = writeln!(s, "                 给高清 / 超分 mod 用：换成 1280x960 后，所有按逻辑坐标");
    let _ = writeln!(s, "                 画的元素仍然铺满同一块屏幕，但可以容纳 4 倍细节。");
    let _ = writeln!(s, "                 ⚠ 贴图与布局表的尺寸要由 mod 自己换成新分辨率，");
    let _ = writeln!(s, "                 这个开关只负责告诉渲染器「现在的坐标系有多大」。");
    let _ = writeln!(s, "  --encoding <936|932>");
    let _ = writeln!(
        s,
        "                 指定原版资源文本代码页（936=中文 / 932=日文，覆盖 GA_config.ini）。"
    );
    let _ = writeln!(s);
    let _ = writeln!(s, "  -h, --help     显示本帮助");
    s
}

/// 开发构建里追加调试节；发布构建里这一节**整节不存在**。
#[cfg(feature = "debug-tools")]
fn print_debug_help() {
    crate::modes::debug::print_help_section();
}

#[cfg(not(feature = "debug-tools"))]
fn print_debug_help() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, String> {
        let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        Cli::parse(&owned)
    }

    /// 默认（不带显示开关）：不全屏、逻辑分辨率用默认值。
    #[test]
    fn display_flags_default_to_off() {
        let cli = parse(&[]).expect("应当解析成功");
        assert!(!cli.fullscreen, "默认不该全屏");
        assert_eq!(cli.logical_size, None, "默认逻辑分辨率交给 rt-gfx 常量");
    }

    /// `--fullscreen` 是**显示属性**，不该改变动作。
    ///
    /// 这是最容易写错的一处：如果在 action 的 if 链里顺手吃掉 `--fullscreen`，
    /// 那么 `--adv --fullscreen` 会退化成普通 `--adv`（等于没全屏），
    /// 或者更糟 —— 抢在别的入口前面把模式改掉。
    #[test]
    fn fullscreen_does_not_change_action() {
        let with = parse(&["--adv", "--fullscreen"]).expect("应当解析成功");
        let without = parse(&["--adv"]).expect("应当解析成功");
        assert!(with.fullscreen);
        assert_eq!(with.action, without.action, "--fullscreen 不该改变动作");
        assert_eq!(with.action, Action::Adv);
    }

    /// `--logical-size` 接受 `WxH` / `W*H` / `W,H` / `W×H` 四种写法。
    #[test]
    fn logical_size_accepts_common_separators() {
        for raw in ["1280x960", "1280X960", "1280*960", "1280,960", "1280×960"] {
            let cli = parse(&["--logical-size", raw])
                .unwrap_or_else(|e| panic!("{raw} 应当解析成功，实际报错：{e}"));
            assert_eq!(cli.logical_size, Some((1280, 960)), "{raw}");
        }
        // 前后空格也要吃掉（从别处复制粘贴时常见）
        let cli = parse(&["--logical-size", " 1024 x 768 "]).expect("应当解析成功");
        assert_eq!(cli.logical_size, Some((1024, 768)));
    }

    /// 写错的分辨率必须**报错**，不能静默忽略。
    ///
    /// 静默忽略的后果是：画面按 640×480 铺到 1280×960 的目标上，
    /// 「能跑但比例不对」，而且完全没有线索指向是参数打错了。
    #[test]
    fn bad_logical_size_is_an_error() {
        // 缺高度
        assert!(parse(&["--logical-size", "1280"]).is_err());
        // 非数字
        assert!(parse(&["--logical-size", "abc"]).is_err());
        // 0 会让缩放系数变成无穷大
        assert!(parse(&["--logical-size", "0x480"]).is_err());
        assert!(parse(&["--logical-size", "640x0"]).is_err());
        // 给了开关却没给值
        assert!(parse(&["--logical-size"]).is_err());
    }

    /// `parse_size` 本身：正常值与各种坏输入。
    #[test]
    fn parse_size_handles_edges() {
        assert_eq!(parse_size("640x480"), Some((640, 480)));
        assert_eq!(parse_size("1920x1080"), Some((1920, 1080)));
        // 有符号数不该被接受成「负数绕回大数」
        assert_eq!(parse_size("-640x480"), None);
        // 三个数字不是尺寸
        assert_eq!(parse_size("640x480x2"), None);
        // 空串
        assert_eq!(parse_size(""), None);
    }

    /// 无参数 = 默认入口；`--adv` = 剧情入口。两个**游戏**动作没被调试改造影响。
    #[test]
    fn game_actions_still_dispatch() {
        assert_eq!(parse(&[]).expect("应当解析成功").action, Action::Default);
        assert_eq!(
            parse(&["--adv"]).expect("应当解析成功").action,
            Action::Adv
        );
        // `--adv --mode` 与 `--adv --script` 仍然可用（发布版也要保留）
        let cli = parse(&["--adv", "--script", "0x1234", "--mode", "shipwalk"])
            .expect("应当解析成功");
        assert_eq!(cli.action, Action::Adv);
        assert_eq!(cli.script.as_deref(), Some("0x1234"));
        assert_eq!(cli.mode, GameMode::ShipWalk);
    }

    /// 旧的平铺调试开关必须**明确报错**并给出新写法，不能静默退化成默认窗口。
    ///
    /// 静默退化的现象是「画面变成只有对话框」—— 人只会去怀疑渲染，
    /// 不会想到是参数搬了家。
    /// 旧的平铺调试开关必须**明确报错**，不能静默退化成默认窗口。
    ///
    /// 静默退化的现象是「画面变成只有对话框」—— 人只会去怀疑渲染，
    /// 不会想到是参数搬了家。
    ///
    /// 两个构建的文案不同（开发构建给 `--debug` 写法，发布构建说明功能已剔除），
    /// 所以新写法的断言只在带 feature 时成立。
    #[test]
    fn legacy_debug_switches_are_rejected() {
        for old in [
            "--ui",
            "--title",
            "--headless",
            "--sweep",
            "--dump-window",
            "--interactive",
            "--play-audio",
        ] {
            let err = parse(&[old]).expect_err("旧调试开关应当报错");
            assert!(err.contains(old), "{old} 的报错应当点名它：{err}");
        }
        // 带值的旧开关同样拦下
        let err = parse(&["--scene", "ptscr00.rat"]).expect_err("旧 --scene 应当报错");
        assert!(err.contains("--scene"), "实际：{err}");
    }

    /// 开发构建里应当把旧开关**指到新写法**上（否则只知道错了不知道该怎么改）。
    #[cfg(feature = "debug-tools")]
    #[test]
    fn dev_build_hint_points_at_new_subcommand() {
        for (old, new) in [
            ("--ui", "--debug windows"),
            ("--title", "--debug title"),
            ("--headless", "--debug headless"),
            ("--sweep", "--debug sweep"),
            ("--dump-window", "--debug dump-window"),
        ] {
            let err = parse(&[old]).expect_err("旧调试开关应当报错");
            assert!(err.contains(new), "{old} 的报错应当给出新写法 {new}：{err}");
        }
        let err = parse(&["--scene", "ptscr00.rat"]).expect_err("旧 --scene 应当报错");
        assert!(err.contains("--debug title --scene"), "实际：{err}");
    }

    /// 发布形态里不许把人指到不存在的 `--debug` 入口。
    #[cfg(not(feature = "debug-tools"))]
    #[test]
    fn release_build_hint_does_not_point_at_debug() {
        let err = parse(&["--ui"]).expect_err("旧调试开关应当报错");
        assert!(
            err.contains("发布形态"),
            "发布构建应当说明这是发布形态：{err}"
        );
        assert!(
            !err.contains("--debug"),
            "发布构建不该把人指向不存在的 --debug：{err}"
        );
    }

    /// 只给显示开关（不带模式）仍然合法，走默认入口 —— 不能被上面的旧开关拦截误伤。
    #[test]
    fn display_only_invocation_still_works() {
        let cli = parse(&["--fullscreen"]).expect("应当解析成功");
        assert!(cli.fullscreen);
        assert_eq!(cli.action, Action::Default);

        let cli = parse(&["--logical-size", "1280x960"]).expect("应当解析成功");
        assert_eq!(cli.logical_size, Some((1280, 960)));
        assert_eq!(cli.action, Action::Default);
    }

    /// `-h` / `--help` 优先于一切（包括 `--debug`）：帮助永远要能打出来。
    #[test]
    fn help_wins_over_everything() {
        assert_eq!(parse(&["--help"]).expect("应当解析成功").action, Action::Help);
        assert_eq!(parse(&["-h"]).expect("应当解析成功").action, Action::Help);
        assert_eq!(parse(&["-h", "--adv"]).expect("应当解析成功").action, Action::Help);
    }

    /// 调试入口必须把 `--debug` 之后的 token **整体**交出去：
    /// 尤其是 `--debug title` 里的 `title` 不能被当成顶层旧开关。
    #[cfg(feature = "debug-tools")]
    #[test]
    fn debug_hands_all_following_tokens_to_the_subcommand() {
        let cli = parse(&["--debug", "title", "--tick", "59"]).expect("应当解析成功");
        match cli.action {
            Action::Debug(crate::modes::debug::DebugCmd::Title { tick, .. }) => {
                assert_eq!(tick, Some(59));
            }
            other => panic!("应当分派到 --debug title，实际：{other:?}"),
        }
    }

    /// 调试入口优先于 `--adv`：`--debug sweep --verbose` 不能被当成剧情模式。
    #[cfg(feature = "debug-tools")]
    #[test]
    fn debug_wins_over_adv() {
        let cli = parse(&["--debug", "sweep", "--verbose"]).expect("应当解析成功");
        assert!(
            matches!(cli.action, Action::Debug(_)),
            "应当分派到调试入口，实际：{:?}",
            cli.action
        );
    }

    /// 发布构建里 `--debug` 必须**明确报错**，不能静默当成无参数启动。
    #[cfg(not(feature = "debug-tools"))]
    #[test]
    fn debug_is_rejected_without_debug_tools() {
        let err = parse(&["--debug", "title"]).expect_err("发布构建不该接受 --debug");
        assert!(err.contains("--help"), "应当提示看 --help：{err}");
    }

    /// 帮助文本必须提到顶层开关：否则用户只能靠读源码发现它们。
    #[test]
    fn help_action_is_recognised() {
        // `print_help` 直接 println!，单测里抓不到 stdout，故这条只验证
        // `--help` 被识别成 Help；帮助文案由任务报告里贴的实际输出核对。
        assert_eq!(parse(&["--help"]).expect("应当解析成功").action, Action::Help);
    }

    // ---- docs/239：`--slg-preview` 顶层玩家入口（真实战斗预览） ----

    /// `--slg-preview` 是顶层玩家动作：单独可用，可与通用显示/编码开关共存；不改已有入口语义。
    #[test]
    fn slg_preview_parses_as_top_level_game_action() {
        assert_eq!(
            parse(&["--slg-preview"]).expect("应当解析成功").action,
            Action::SlgPreview
        );
        let cli = parse(&[
            "--slg-preview",
            "--fullscreen",
            "--logical-size",
            "1280x960",
            "--encoding",
            "936",
        ])
        .expect("--slg-preview 可与通用显示/编码开关共存");
        assert_eq!(cli.action, Action::SlgPreview);
        assert!(cli.fullscreen);
        assert_eq!(cli.logical_size, Some((1280, 960)));
        assert!(cli.encoding.is_some());
        // 已有入口语义不变。
        assert_eq!(parse(&["--adv"]).expect("应当解析成功").action, Action::Adv);
        assert_eq!(parse(&[]).expect("应当解析成功").action, Action::Default);
    }

    /// `--slg-preview` 不能与 `--adv` / `--debug`（及其子命令）混用：给清晰用法错误，不 panic。
    #[test]
    fn slg_preview_conflicts_are_clear_errors() {
        for args in [
            vec!["--slg-preview", "--adv"],
            vec!["--adv", "--slg-preview"],
            vec!["--slg-preview", "--debug"],
            vec!["--slg-preview", "--debug", "slg", "--payload", "0x0111"],
            vec!["--debug", "slg", "--cam-script", "m2key", "--slg-preview"],
        ] {
            let err = parse(&args).expect_err("冲突组合应当报错");
            assert!(
                err.contains("--slg-preview"),
                "冲突报错要点名 --slg-preview（{args:?}）：{err}"
            );
            let other = if args.contains(&"--adv") { "--adv" } else { "--debug" };
            assert!(
                err.contains(other),
                "冲突报错要点名 {other}（{args:?}）：{err}"
            );
            assert!(
                err.contains("--help") || err.contains("请单独运行"),
                "冲突报错要给用法指引（{args:?}）：{err}"
            );
        }
        // `--help` 仍优先于冲突（帮助永远要能打出来）。
        assert_eq!(
            parse(&["--slg-preview", "--adv", "--help"])
                .expect("--help 应当优先")
                .action,
            Action::Help
        );
    }

    /// `--help` 文案必须包含 `--slg-preview` 的玩家说明（docs/241：诚实标注真实子集预览/非原版
    /// 完整战斗/不结算原版胜负/Backspace 返回等待）。
    #[test]
    fn help_text_describes_slg_preview() {
        let text = help_text();
        assert!(text.contains("--slg-preview"), "{text}");
        assert!(
            text.contains("真实战斗预览：MU101 对 MU201（WE200+WE202 单舰子集），按 Enter/左键开始"),
            "{text}"
        );
        assert!(
            text.contains("当前为真实子集预览（非原版完整战斗/非默认局），不结算原版胜负、不回写剧情"),
            "{text}"
        );
        assert!(
            text.contains("--fullscreen") && text.contains("--logical-size"),
            "原有帮助节不能丢：{text}"
        );
        assert!(text.contains("--adv"), "{text}");
        #[cfg(not(feature = "debug-tools"))]
        assert!(text.contains("此构建不含预览"), "{text}");
        #[cfg(feature = "debug-tools")]
        assert!(!text.contains("此构建不含预览"), "{text}");
    }
}
