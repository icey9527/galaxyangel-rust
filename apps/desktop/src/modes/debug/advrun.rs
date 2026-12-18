//! `--debug advrun <脚本名> [--max-steps N] [--verbose]`：**不开窗、不渲染、不碰 GPU**，
//! 只跑 ADV 的 VM，看它能不能连续推进。
//!
//! # 这个命令回答什么问题
//!
//! 「游戏能玩」如果只验证到**第一句**，玩家真正会遇到的是「走两句就停住」——
//! 脚本在等一个永远不来的东西。常见成因有三类：
//!
//! | 成因 | 现象 |
//! |---|---|
//! | VM 在某个指令上死循环 | `advance()` 一直返回同一个值，步数涨、时间不涨 |
//! | 脚本要求前置 flag，而冷启动时全 0 | `StepLimitExceeded` → `Advance::Stalled` |
//! | 跨文件跳转之后没有下一段 | 走到 `End` 但语义上不该结束 |
//!
//! # ⚠ 两个容易误读的地方（都是实测踩出来的）
//!
//! ## 1. 日志里的脚本名**不是**「只跑了这一个文件」
//!
//! 一个脚本可以 `>XXXX->IDSyyyy` 跳到别的 `.scn`，而且一跳再跳。
//! `0000.scn` 实际会串起 **5 份脚本**：
//!
//! ```text
//! 0000.scn → 0100.scn → 0110.scn → 9999.scn → 9998.scn
//! ```
//!
//! 所以输出头里同时给「起始脚本」和「跳转链」——
//! 早期版本只写「脚本：0000.scn」，看日志的人会以为那 146 步都在 `0000.scn` 里，
//! 而 `0000.scn` 其实是 45 行变量初始化、**一句对白都没有**。
//!
//! ## 2. `Advance::NextLine` **不带文本**
//!
//! 它是无载荷变体（只有「前进到新的一屏」这个事实）。所以默认输出里
//! `NextLine | ` 后面的 detail 是空的 —— **看不出跑出来的是不是对的那句剧情**。
//!
//! `--verbose` 会从 `AdvDriver::state()` 读当前屏的 `lines` / `speaker` 打出来。
//! 不加 `--verbose` 时本命令只能证明「VM 不卡」，**不能**证明「内容对」。
//!
//! # 为什么不需要 GPU
//!
//! [`AdvDriver::new`] 只吃 [`scn_parser::Script`]，不需要 `Renderer`；
//! `audio` 字段默认 `None`（静音）—— 这是它原本就有的设计，不是为本命令加的。
//!
//! ⇒ **`\RatShow` 之类需要 GPU 的动作在这里只入队、不执行**。
//! 这正是我们要的：本命令测的是**脚本层能不能走下去**，不是画面对不对。
//! 画面归 `--debug title` / `--adv` 负责。
//!
//! # ⚠ 本命令**不修**任何东西
//!
//! 它不碰 `is_blocking()`、不改 `AdvDriver` 的语义、不补未实现的指令。
//! 如果某条指令导致死等，本命令只**如实报告**，怎么修是人的决定 ——
//! 把 `is_blocking` 改成 `false` 能让日志「看起来通了」，那是在掩盖问题。

use std::process::ExitCode;

use super::{scan, value, DebugCmd};
use crate::adv_driver::{AdvDriver, Advance};

/// 默认最大步数。
///
/// 200 是经验值：一段剧情大约几十步，200 步足够跨过好几个场景。
/// 太小会误判「正常的长场景」为卡住，太大会让日志难以通读。
const DEFAULT_MAX_STEPS: usize = 200;

/// 「疑似原地打转」的阈值：同一种 `Advance` 变体连续出现这么多次就报警。
///
/// # 为什么是 30 而不是 200
///
/// 正常剧情里同一个变体连续出现的合理解释是**连续对白**（`NextLine` × N）。
/// 实测最长的一串连续对白是 53 步（`0110.scn` 的开场旁白），
/// 所以阈值不能低于它 —— 否则每条正常剧情都报警，告警就没意义了。
///
/// ⇒ 取 **60**：比实测最长对白串（53）高一点，又远小于「真的卡住」的量级。
///
/// 真正的卡死信号其实不是 `NextLine` 重复，而是 `Wait` / `Transition`
/// 连续重复 —— 那两个变体意味着「停住等时间过去」，而 VM 里的时间是假的
/// （没人真的等），所以它连续返回说明脚本在原地。
const SPIN_THRESHOLD: usize = 60;

/// 解析 `--debug advrun <脚本名> [--max-steps N] [--verbose]`。
pub(super) fn parse(args: &[String]) -> Result<DebugCmd, String> {
    let positional = scan("advrun", args, &["--max-steps"], &["--verbose", "--list-scenes"], 1)?;
    let Some(script) = positional.first() else {
        return Err(
            "--debug advrun 需要一个脚本名（例：0000.scn / 0000；\
             或 8 位 hash 目前不支持，本命令按名字查）"
                .to_owned(),
        );
    };

    let max_steps = match value(args, "--max-steps")? {
        Some(raw) => Some(
            raw.parse::<usize>()
                .map_err(|_| format!("--max-steps 需要一个正整数，收到 {raw:?}"))?,
        ),
        None => None,
    };

    Ok(DebugCmd::AdvRun {
        script: script.clone(),
        max_steps,
        verbose: args.iter().any(|a| a == "--verbose"),
        list_scenes: args.iter().any(|a| a == "--list-scenes"),
    })
}

/// 执行诊断。
pub(super) fn run(
    script: &str,
    max_steps: Option<usize>,
    verbose: bool,
    list_scenes: bool,
) -> ExitCode {
    let max_steps = max_steps.unwrap_or(DEFAULT_MAX_STEPS);

    println!("=== ADV 连续推进诊断（无窗、无渲染、无 GPU）===");
    println!("起始脚本：{script}");
    println!("上限：{max_steps} 步");
    if !verbose {
        println!("提示：加 --verbose 可打印每屏对白文本（默认只报「有对白」，看不出内容）");
    }
    println!();

    // 加载脚本。这一步需要资源目录（要从容器里读字节），
    // 但**不**需要 GPU —— `parse_bytes` 是纯解析。
    let parsed = match crate::modes::adv::load_script_by_name(script) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("加载脚本失败：{e}");
            return ExitCode::FAILURE;
        }
    };

    // `AdvDriver::new` 只吃 Script，audio 默认 None（静音）。
    let mut driver = AdvDriver::new(parsed);

    // ★ 必须先 `start_first()`。
    //
    // 不调的话 `state.finished` 初值是 `true`，`advance()` 第一步就返回
    // `Advance::End` —— 实测踩到的（第一次跑 advrun 输出
    // 「step 1 | End | 走完了：脚本跑到 End」，看起来像脚本只有一帧）。
    //
    // 这与 `windowed_adv` 里的顺序一致：它也先 `start_first()` 再进事件循环。
    if let Err(e) = driver.start_first() {
        eprintln!("启动脚本失败：{e}");
        return ExitCode::FAILURE;
    }

    println!("场景数：{}", driver.scene_ids().len());
    // `--list-scenes`：把文件里所有场景键打出来。
    //
    // # 为什么需要它
    //
    // 跨文件跳转的日志只显示**意图**（`[跳转] → IDS2100`）。要判断那个
    // 目标场景到底存不存在，必须看文件里真正有哪些键 ——
    // 否则「跳转成功」和「跳转失败但没报错」在日志里长得一样。
    if list_scenes {
        let ids = driver.scene_ids();
        println!("全部场景（{} 个）：", ids.len());
        for (i, id) in ids.iter().enumerate() {
            println!("  {:>3}. {id}", i + 1);
        }
    }
    // ★ 首个场景的键要打出来。
    //
    // `start_first()` 取的是**文件里第一个场景**，而不是「调用方想进的那个」。
    // 跨文件跳转时这就有区别了：`>2100->IDS2100` 应该进 `IDS2100`，
    // 但如果 `vm.start("IDS2100")` 失败并被回滚，实际跑的会是文件第一个场景。
    // 不打这一行，日志里就只剩「[跳转] → IDS2100」这个**意图**，
    // 看不出**实际**停在哪个场景。
    println!(
        "首个场景：{}",
        driver.current_scene().unwrap_or_else(|| "(未知)".to_owned())
    );
    println!();

    let mut prev_kind: Option<&'static str> = None;
    let mut repeat = 0usize;
    let mut spin_reported = false;
    let mut stalled = false;
    let mut finished = false;
    let mut dialogue_screens = 0usize;
    let mut last_scene = driver.current_scene().map(|s| s.to_owned());

    for step in 1..=max_steps {
        let scene_before = driver.current_scene().map(|s| s.to_owned());

        let adv = match driver.advance() {
            Ok(a) => a,
            // `advance` 把 VM 错误折成了 `Stalled`，所以走到这里的 Err
            // 属于「驱动层自己出错」，与脚本无关。如实报出来。
            Err(e) => {
                println!("step {step:>3} | ✗ advance() 返回错误：{e}");
                eprintln!("advance() 在第 {step} 步返回错误：{e}");
                return ExitCode::FAILURE;
            }
        };

        let kind = kind_of(&adv);
        let detail = detail_of(&adv);
        // docs/157：headless 的 `--advrun` 不开窗、没有 `.rat` 时间轴 ⇒ 阻塞性 rat 视为
        // 「到点即放行」：立刻开闸门，否则 `RatHold` 会一直重复到 max_steps（看起来像卡死）。
        if matches!(adv, Advance::RatHold) {
            driver.release_rat_hold();
        }

        // 场景变了就单独打一行。跨文件跳转时这是唯一能看出
        // 「现在在哪个文件的哪个场景」的地方（`jump_to_script` 只打意图）。
        let scene_after = driver.current_scene().map(|s| s.to_owned());
        if scene_after != last_scene {
            if let Some(s) = &scene_after {
                println!("        ↳ 现在在场景 {s}");
            }
            last_scene = scene_after;
        }

        // 「原地打转」检测：同一种变体连续出现。
        if Some(kind) == prev_kind {
            repeat += 1;
        } else {
            repeat = 1;
            prev_kind = Some(kind);
        }

        // `--verbose` 时把这一屏的对白内容打出来。
        // `Advance::NextLine` 不带文本，所以只能从驱动状态里读。
        let text = if verbose {
            render_screen(&driver)
        } else {
            String::new()
        };

        if matches!(adv, Advance::NextLine) {
            dialogue_screens += 1;
        }

        if text.is_empty() {
            println!("step {step:>3} | {kind:<12} | {detail}");
        } else {
            println!("step {step:>3} | {kind:<12} | {detail}");
            for line in text.lines() {
                println!("              │ {line}");
            }
        }

        // 打转告警只报一次，避免刷屏。
        if repeat == SPIN_THRESHOLD && !spin_reported {
            spin_reported = true;
            println!("         ↑ ⚠ 疑似原地打转：`{kind}` 已连续出现 {SPIN_THRESHOLD} 次");
        }

        match &adv {
            Advance::End => {
                finished = true;
                println!();
                println!("脚本正常结束（Advance::End）于第 {step} 步。");
                break;
            }
            Advance::Stalled {
                why,
                needs_preceding_state,
            } => {
                stalled = true;
                println!();
                println!("✗ 卡住了（Advance::Stalled）于第 {step} 步。");
                println!("  原因：{why}");
                println!(
                    "  分类：{}",
                    if *needs_preceding_state {
                        "「当前状态无出口」—— 脚本依赖的前置 flag 在冷启动时全为 0。\
                         这不是实现 bug，是逐文件冷启动造出的原版静态不可达状态（docs/46）"
                    } else {
                        "不是步数配额问题 —— 需要单独查这条指令的实现"
                    }
                );
                break;
            }
            _ => {}
        }

        let _ = scene_before;
    }

    // ---- 跳转链汇总（任务 B）----
    println!();
    println!("--- 跳转链 ---");
    let jumps = driver.jumps();
    if jumps.is_empty() {
        println!("（无跨文件跳转，全程在一个脚本里）");
    } else {
        let mut chain = vec![script.to_owned()];
        chain.extend(jumps.iter().cloned());
        println!("{}", chain.join(" → "));
        println!("共 {} 次跳转，实际跨 {} 份脚本。", jumps.len(), jumps.len() + 1);
        println!(
            "⚠ 上面的 step 行是**整条链**的步数，不是起始脚本自己的 —— \
             起始脚本可能一句对白都没有。"
        );
    }

    println!();
    println!("--- 结论 ---");
    println!("对白屏数：{dialogue_screens}");

    // ---- 任务 D：未实现指令要看得见 ----
    //
    // `\movie` / `\chapter` 这类指令走 `Action::Other` 被**静默丢弃**：
    // 脚本继续往下跑，但效果从没发生。这比「卡住」更隐蔽 ——
    // 卡住至少看得出来，静默丢弃的日志和正常日志长得一样。
    //
    // 驱动层已经在 `unimplemented` 里计数（那是 `--sweep` 用的），
    // 这里把它打出来，让**单脚本诊断**也能看见「这段剧情跳过了什么」。
    if !driver.unimplemented.is_empty() {
        println!("⚠ 未实现指令（效果被跳过，但脚本继续跑）：");
        let mut total = 0usize;
        for (name, count) in &driver.unimplemented {
            println!("    \\{:<14} × {count}", name.to_lowercase());
            total += count;
        }
        println!("    合计 {total} 次");
        if driver.unimplemented.keys().any(|k| k.eq_ignore_ascii_case("MOVIE")) {
            println!("    注：`\\movie` 是**开场 OP**。它未实现 ⇒ 动画被跳过，但不阻塞剧情。");
        }
        if driver.unimplemented.keys().any(|k| k.eq_ignore_ascii_case("CHAPTER")) {
            println!(
                "    注：`\\chapter` 是**章节切换**。它未实现 ⇒ 章节标题画面不出现，\
                 剧情直接往下走（不会断，但章节感缺失）。"
            );
        }
    }
    if finished {
        println!("走完了：脚本跑到 End。");
    } else if stalled {
        println!("停在 Stalled（见上面的原因）。");
    } else if spin_reported {
        println!(
            "⚠ 疑似卡住：`{}` 连续出现 {SPIN_THRESHOLD}+ 次，用尽 {max_steps} 步上限。",
            prev_kind.unwrap_or("?")
        );
    } else {
        println!("用尽 {max_steps} 步上限但**没有**卡住迹象（未见到 Stalled、也未见连续同种动作）。");
        println!("  这不是失败 —— 说明脚本比 {max_steps} 步更长，加大 --max-steps 再看。");
    }

    if !verbose && dialogue_screens > 0 {
        println!();
        println!(
            "⚠ 对白内容**未验证**：本命令只统计「有 {} 屏对白」，\
             没打印文本。要确认内容对不对，加 --verbose。",
            dialogue_screens
        );
    }

    // `Stalled` 是「脚本在当前状态走不下去」，不是本命令执行失败。
    // 用 SUCCESS 返回，让调用方（人 / CI）从**日志**判断，而不是靠退出码
    // 混淆「命令跑成功」和「脚本跑通」两件事。
    ExitCode::SUCCESS
}

/// 把当前这一屏的对白渲染成可读文本（`--verbose` 用）。
///
/// # 数据从哪来
///
/// `Advance::NextLine` 不载荷，所以从 [`AdvDriver::state`] 读：
/// * `speaker` —— 当前说话人编号（`None` = 进入本场景后还没遇到 `\Speaker`）
/// * `lines` —— 当前屏的各行（**已是 UTF-8**，换行已按原版 46 字节规则切好）
/// * `dialogue_kind` —— 块头类型码，`"0"` 是旁白（全库 29 次），`"1"` 是普通台词
///
/// # 为什么把 `@0` / `@1` 也打出来
///
/// 实测全库只有三种：`@1` 普通台词 17717 / `@0` 旁白 29 / `@ss` 选项。
/// `@0` 是否该渲染到**独立旁白窗口**仍未确认（`docs/72`），
/// 所以本命令**不猜版式**，只把类型码如实标出来，让人自己判断。
fn render_screen(driver: &AdvDriver) -> String {
    let state = driver.state();
    if state.lines.is_empty() {
        return String::new();
    }
    let speaker = match state.speaker {
        Some(n) => format!("说话人 #{n}"),
        None => "说话人 (无)".to_owned(),
    };
    let block = if state.dialogue_kind.is_empty() {
        String::new()
    } else {
        format!(" @{}", state.dialogue_kind)
    };
    let mut out = format!("{speaker}{block}");
    for line in &state.lines {
        // 空行也保留 —— 旁白块里有大量空行，删掉就读不出节奏了。
        out.push('\n');
        out.push_str(line);
    }
    out
}

/// `Advance` 变体名（日志用）。
fn kind_of(adv: &Advance) -> &'static str {
    match adv {
        Advance::NextLine => "NextLine",
        Advance::Choices(_) => "Choices",
        Advance::Transition { .. } => "Transition",
        Advance::Wait { .. } => "Wait",
        Advance::End => "End",
        Advance::Exit { .. } => "Exit",
        Advance::Movie { .. } => "Movie",
        Advance::Stalled { .. } => "Stalled",
        // docs/157：状态 18 —— 阻塞性 `\RatShow(_,1,_)` / `\RatClear(_,1)` 等 `.rat` 到点。
        Advance::RatHold => "RatHold",
        // 原版状态码非 0 的指令把本帧用掉了：日志里必须如实显示，
        // 否则「这一轮什么都没演」看起来像驱动卡住了。
        Advance::FrameCost { .. } => "FrameCost",
    }
}

/// 变体携带的信息（时长 / 选项数 / 原因）。
fn detail_of(adv: &Advance) -> String {
    match adv {
        Advance::NextLine => String::new(),
        Advance::Choices(items) => format!("{} 个选项", items.len()),
        Advance::Transition { ms } => format!("{ms} ms"),
        Advance::Wait { ms } => format!("{ms} ms"),
        Advance::End => String::new(),
        Advance::Exit { n } => format!("n={n}（{}）", exit_meaning(*n)),
        Advance::Movie { n } => format!("影片 {n}（跳过：不实现 MPEG 解码）"),
        Advance::Stalled { why, .. } => why.chars().take(70).collect(),
        // docs/157：取指闸门 `X+0x10 = 0`（原版状态 18），等 `.rat` 的 fade_in / fade_out 消息。
        Advance::RatHold => "等 .rat 到点（原版状态 18，取指闸门 X+0x10=0）".to_owned(),
        // `\Face` / `\FontSize` … 原版每条吃 1 帧；把状态码打出来，
        // 这样「一帧一条」的节奏可以直接从 `--advrun` 日志里数。
        Advance::FrameCost { code, instr } => {
            format!("{instr}（原版状态码 {code} ⇒ 本帧不再取指）")
        }
    }
}

/// `\Exit(n)` 的中文含义（与 `adv_driver::exit_n_meaning` 保持一致）。
///
/// # 为什么这里重复一份
///
/// `adv_driver::exit_n_meaning` 是私有函数，只为驱动层自己打日志用。
/// 为了一行提示去把它改成 `pub` 会扩大公开面，而这张表本身来自
/// `docs/78` §2（`1→5 / 2→2 / 4→8 / 5→6`），是**数据事实**不是逻辑。
///
/// ⚠ 两处必须同步：若 `docs/78` 的结论更新，两边一起改。
fn exit_meaning(n: u8) -> &'static str {
    match n {
        1 => "时间推进，director 5",
        2 => "跨场景移交，director 2",
        4 => "影片收尾 → 回标题，director 8",
        5 => "章节推进，director 6",
        _ => "default 分支，director 1",
    }
}
