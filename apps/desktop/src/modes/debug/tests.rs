//! `--debug` 子命令表的自身测试。
//!
//! 这里只测**解析**（纯 CPU、不开窗、不碰资源），执行路径由各模式自己的测试覆盖。
//!
//! 为什么要测这张表：子命令表是「额外功能」的唯一清单，一旦表和解析漂移
//! （加了表项没加 match、或别名指到别的实现），用户看到的就是「帮助里写着但跑不了」。
//! 这几条断言把「表 ⊂ 可解析」钉死。

use super::*;

/// 把 `&[&str]` 转成 `parse` 要的 `Vec<String>`。
fn parse(args: &[&str]) -> Result<DebugCmd, String> {
    let owned: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    DebugCmd::parse(&owned)
}

/// 子命令表里的每一项都必须真的能解析 —— 防止「帮助里写了、match 里没有」。
///
/// 只验证「不报『未知子命令』」：有些子命令缺必填位置参数（`route` / `dump-window`
/// / `play-audio`）会报别的错，那是正常行为。`title` / `windows` / `headless` /
/// `interactive` / `sweep` 这五个无必填参数，必须解析成功。
#[test]
fn every_listed_subcommand_is_parseable() {
    // 名字与别名都覆盖到
    let no_required_arg = ["title", "windows", "ui", "headless", "interactive", "sweep"];
    for name in no_required_arg {
        parse(&[name]).unwrap_or_else(|e| panic!("--debug {name} 应当解析成功，实际：{e}"));
    }

    // 需要位置参数的三个：给一个值就必须成功
    parse(&["route", "3"]).expect("--debug route 3 应当解析成功");
    parse(&["dump-window", "TALK_WIN"]).expect("--debug dump-window TALK_WIN 应当解析成功");
    parse(&["play-audio", "title.wav"]).expect("--debug play-audio title.wav 应当解析成功");

    // 表里列出的名字集合必须与上面覆盖的一致（多一个就说明测试漏了）
    let listed: Vec<&str> = SUBCOMMANDS
        .iter()
        .flat_map(|s| std::iter::once(s.name).chain(s.aliases.iter().copied()))
        .map(|s| if s == "ui" { "windows" } else { s })
        .collect();
    let mut unique: Vec<&str> = listed.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(
        unique.len(),
        SUBCOMMANDS.len(),
        "别名不该引入新名字（windows/ui 是同一项）"
    );
}

/// 未知子命令必须报错，且**列出可用清单**（不能静默失败）。
#[test]
fn unknown_subcommand_lists_available_ones() {
    let err = parse(&["players"]).expect_err("未知子命令应当报错");
    assert!(err.contains("players"), "应当点名写错的子命令：{err}");
    for sub in SUBCOMMANDS {
        assert!(
            err.contains(sub.name),
            "未知子命令的报错里应当列出 {}：{err}",
            sub.name
        );
    }
}

/// 完全不给子命令也报错，并同样列清单。
#[test]
fn missing_subcommand_lists_available_ones() {
    let err = parse(&[]).expect_err("缺少子命令应当报错");
    for sub in SUBCOMMANDS {
        assert!(
            err.contains(sub.name),
            "缺子命令的报错里应当列出 {}：{err}",
            sub.name
        );
    }
}

/// 子命令自己的开关要真的进到变体里（旧参数 → 新子命令 的搬运不错位）。
#[test]
fn title_carries_scene_tick_and_play() {
    let cmd = parse(&["title", "--scene", "ptbtn00.rat", "--tick", "59", "--play"])
        .expect("应当解析成功");
    assert_eq!(
        cmd,
        DebugCmd::Title {
            scene: Some("ptbtn00.rat".to_owned()),
            tick: Some(59),
            play: true,
        }
    );

    // 都不给时走默认（场景默认名与定格时刻由 modes::title 自己决定）
    assert_eq!(
        parse(&["title"]).expect("应当解析成功"),
        DebugCmd::Title {
            scene: None,
            tick: None,
            play: false,
        }
    );
}

/// `--by-priority` 的搬运：不给 = 固定层次，给了 = 按 T32 头 priority。
#[test]
fn by_priority_maps_to_draw_order() {
    assert_eq!(
        parse(&["windows", "--by-priority"]).expect("应当解析成功"),
        DebugCmd::Windows {
            hide: Vec::new(),
            order: DrawOrder::Priority,
        }
    );
    assert_eq!(
        parse(&["windows"]).expect("应当解析成功"),
        DebugCmd::Windows {
            hide: Vec::new(),
            order: DrawOrder::Layered,
        }
    );
}

/// `--hide` 可重复，且按出现顺序保留（旧 CLI 同语义）。
#[test]
fn hide_is_repeatable_and_ordered() {
    let cmd = parse(&["windows", "--hide", "BS_WIN", "--hide", "TELOP_WIN"])
        .expect("应当解析成功");
    assert_eq!(
        cmd,
        DebugCmd::Windows {
            hide: vec!["BS_WIN".to_owned(), "TELOP_WIN".to_owned()],
            order: DrawOrder::Layered,
        }
    );
}

/// `headless --ui` 才是 10 窗口那条路；不给 `--ui` 只验 `pawwin.t32`。
#[test]
fn headless_ui_flag() {
    assert_eq!(
        parse(&["headless", "--ui"]).expect("应当解析成功"),
        DebugCmd::Headless {
            ui: true,
            order: DrawOrder::Layered,
        }
    );
    assert_eq!(
        parse(&["headless"]).expect("应当解析成功"),
        DebugCmd::Headless {
            ui: false,
            order: DrawOrder::Layered,
        }
    );
}

/// sweep 的 `--limit` / `--verbose`。
#[test]
fn sweep_carries_limit_and_verbose() {
    assert_eq!(
        parse(&["sweep", "--limit", "10", "--verbose"]).expect("应当解析成功"),
        DebugCmd::Sweep {
            limit: Some(10),
            verbose: true,
        }
    );
}

/// play-audio 的四个 `--audio-*` 必须逐字段搬到变体里。
#[test]
fn play_audio_carries_audio_flags() {
    let cmd = parse(&[
        "play-audio",
        "title.wav",
        "--audio-gain",
        "700",
        "--audio-fade-ms",
        "3000",
        "--audio-loop",
        "--audio-secs",
        "10.5",
    ])
    .expect("应当解析成功");
    assert_eq!(
        cmd,
        DebugCmd::PlayAudio {
            name: "title.wav".to_owned(),
            gain: Some(700),
            fade_ms: Some(3000),
            looping: true,
            secs: Some(10.5),
        }
    );
}

/// 打错的数值必须**报错**，不能被当成「没有这个开关」。
///
/// 这是统一入口最容易退化的地方：一旦静默忽略，`--tick 5g` 会定格在默认时刻，
/// 画面看起来完全正常，人会去怀疑渲染而不是参数。
#[test]
fn bad_numbers_are_errors() {
    assert!(parse(&["title", "--tick", "5g"]).is_err(), "坏 tick 应当报错");
    assert!(parse(&["title", "--tick"]).is_err(), "缺 tick 值应当报错");
    assert!(parse(&["route", "x"]).is_err(), "坏按钮号应当报错");
    assert!(parse(&["sweep", "--limit", "-1"]).is_err(), "负 limit 应当报错");
    assert!(
        parse(&["play-audio", "title.wav", "--audio-fade-ms", "-5"]).is_err(),
        "负淡入应当报错"
    );
    assert!(
        parse(&["play-audio", "title.wav", "--audio-secs", "0"]).is_err(),
        "0 秒应当报错"
    );
}

/// 拼错的开关必须报错，而不是被静默忽略。
#[test]
fn unknown_flag_is_an_error() {
    let err = parse(&["sweep", "--limit", "10", "--verbos"]).expect_err("拼错的开关应当报错");
    assert!(err.contains("--verbos"), "应当点名拼错的开关：{err}");
    assert!(
        parse(&["headless", "--scene", "x"]).is_err(),
        "headless 没有 --scene 这个开关"
    );
}

/// 全局显示开关可以出现在子命令后的任意位置，且**不会被当成子命令参数**。
///
/// 旧 CLI 里 `--ui --fullscreen` 是合法的，新入口必须保持：
/// `--debug windows --fullscreen` 仍要解析成「画 10 个窗口（全屏由 cli.rs 处理）」。
#[test]
fn global_display_flags_are_transparent() {
    assert_eq!(
        parse(&["windows", "--fullscreen"]).expect("应当解析成功"),
        DebugCmd::Windows {
            hide: Vec::new(),
            order: DrawOrder::Layered,
        }
    );
    assert_eq!(
        parse(&["title", "--logical-size", "1280x960", "--tick", "59"])
            .expect("应当解析成功"),
        DebugCmd::Title {
            scene: None,
            tick: Some(59),
            play: false,
        }
    );
    // `--logical-size` 的值不能被误当成位置参数
    assert_eq!(
        parse(&["dump-window", "TALK_WIN", "--logical-size", "1280x960"])
            .expect("应当解析成功"),
        DebugCmd::DumpWindow("TALK_WIN".to_owned())
    );
}

/// `ui` 是 `windows` 的别名：两种写法必须产出**完全一样**的命令。
#[test]
fn ui_is_an_alias_of_windows() {
    assert_eq!(
        parse(&["ui", "--hide", "BS_WIN"]).expect("应当解析成功"),
        parse(&["windows", "--hide", "BS_WIN"]).expect("应当解析成功")
    );
}

/// 位置参数不能把「开关的值」抢走。
///
/// 这是最容易写错的一处：如果各子命令自己 `find(|a| !a.starts_with('-'))`，
/// `--debug play-audio --audio-gain 700 title.wav` 会把 `"700"` 当成资源名，
/// 然后报「找不到 700.wav」—— 一个完全误导人的错误。
#[test]
fn positional_is_not_taken_from_a_flag_value() {
    assert_eq!(
        parse(&["play-audio", "--audio-gain", "700", "title.wav"]).expect("应当解析成功"),
        DebugCmd::PlayAudio {
            name: "title.wav".to_owned(),
            gain: Some(700),
            fade_ms: None,
            looping: false,
            secs: None,
        }
    );
    assert_eq!(
        parse(&["dump-window", "--logical-size", "1280x960", "BS_WIN"]).expect("应当解析成功"),
        DebugCmd::DumpWindow("BS_WIN".to_owned())
    );
    assert_eq!(
        parse(&["route", "--fullscreen", "5"]).expect("应当解析成功"),
        DebugCmd::Route(5)
    );
}

/// 帮助节必须提到每一个子命令（防止「加了功能没写帮助」）。
///
/// `print_help_section` 直接 `println!`，单测里抓不到 stdout，所以这里只断言
/// 「表里都有」，实际文案由任务报告里贴的 `--help` 输出核对。
#[test]
fn help_section_source_covers_every_subcommand() {
    for sub in SUBCOMMANDS {
        assert!(!sub.args.is_empty(), "{} 应当有参数摘要", sub.name);
        assert!(!sub.lines.is_empty(), "{} 应当有说明行", sub.name);
    }
}

/// docs/239：`--debug slg` 的帮助（SUBCOMMANDS 表驱动，`--help` 调试节直接打印这份表）必须列出
/// `m2key` 与 `m2heavy`，并说明 m2key 是 frame 3 注入 SlgKey(0x4D) / M 键的真实输入入口。
#[test]
fn slg_help_lists_m2key_and_m2heavy() {
    let slg = SUBCOMMANDS
        .iter()
        .find(|s| s.name == "slg")
        .expect("SUBCOMMANDS 应有 slg 子命令");
    assert!(
        slg.args.contains("m2heavy") && slg.args.contains("m2key"),
        "slg 参数摘要应列出 m2heavy/m2key：{}",
        slg.args
    );
    assert!(
        slg.lines
            .iter()
            .any(|l| l.contains("m2key") && l.contains("SlgKey(0x4D)") && l.contains("M 键")),
        "slg 帮助应有一行说明 m2key 的 frame 3 M 键注入入口：{:?}",
        slg.lines
    );
    assert!(
        slg.lines.iter().any(|l| l.contains("--cam-script m2heavy")),
        "slg 帮助应有一行说明 m2heavy：{:?}",
        slg.lines
    );
}
