//! `--sweep`：批量跑**全部 `.scn` 脚本**，统计 ADV 剧情模式的实际完成度。
//!
//! # 为什么要这个子命令
//!
//! 「进度多少了 / 什么时候能玩」这类问题不能靠感觉答。这个模式把游戏里的
//! **每一份 `.scn` 脚本**逐个喂给 [`AdvDriver`]，统计：
//!
//! | 统计项 | 含义 |
//! |---|---|
//! | 解析失败 | `scn_parser` 吃不下（格式没覆盖到） |
//! | 启动失败 | `start_first()` 失败（场景表建不起来） |
//! | 跑完 | 推进到 `Advance::End` —— 剧情能从头走到尾 |
//! | 卡住 | `Advance::Stalled`（状态门控死点 / VM 错误） |
//! | 死循环 | 推进超过 [`MAX_ADVANCE`] 次 |
//!
//! # 脚本是怎么枚举的（**不是扫字节**）
//!
//! 原版没有「列出容器里所有条目」的接口 —— 容器索引里只有**名字哈希**，
//! 没有文件名。所以枚举脚本的正确做法是「**哈希命中反查文件名**」：
//!
//! 1. 读名字表（`assets/list.txt` 或 `assets/list.hash`，38977 条）
//! 2. 筛出 `.scn` 结尾的（638 条）
//! 3. 对每个名字算 `nametable::filehash`，去容器里找
//! 4. 找到的才是真脚本
//!
//! 早先版本是「扫所有条目、看有没有 `@1(` 三个字节」，那是**错的**：
//!
//! * 会命中二进制资源里的巧合 —— 实测 `pak 32`（贴图容器）有 5 个假脚本，
//!   它们能被 `scn_parser` 勉强解析，但场景名和跳转目标全是乱码；
//! * 会漏掉**没有对白块**的脚本（纯控制流、纯跳转的脚本也是 `.scn`）；
//! * 还得再加一个 `looks_like_text` 之类的启发式去补救，越补越不可靠。
//!
//! 名字表是 Xbox 版附带的 `list.txt` / `list.hash`
//! （见 `docs/04` §1.2 与 §8.2），属于**移植的关键资产**，不是猜出来的。
//!
//! # 为什么不开窗
//!
//! 这个模式量化的是「逻辑层」覆盖率。渲染层已由 `--adv` 实景验证；
//! 跑 638 个脚本时开 GPU 只会把机器拖慢几十倍、并引入「窗口尺寸 / 截图」
//! 这类和逻辑无关的变量。**逻辑问题就只测逻辑。**
//!
//! # 分支覆盖的边界
//!
//! 选择支按「第 n 次遇到选第 `n % 选项数` 项」轮换，因此跑通的是
//! **单条可达路径**。能证明「脚本可达 `End`」，不能证明「每个分支都正确」。

use std::path::PathBuf;

use fmt_hub::HubArchive;
use nametable::NameTable;

use crate::adv_driver::{AdvDriver, Advance};

/// 一份脚本最多推进多少次。
///
/// 正常脚本几千屏台词远达不到；达到就是真死循环（`>Lxxxx` 无条件跳回自己）。
/// 用固定上限而不是超时，是为了让结果**可复现** —— 超时会随机器负载变。
const MAX_ADVANCE: usize = 200_000;

/// 遇到多少次选择支后判定「轮换选项也走不出去」。
const MAX_CHOICE_PASSES: usize = 400;

/// 连续多少次「阻塞性画面过渡」后判定有问题。
///
/// 正常脚本里 `\gFade` 是成对出现的（淡出 → 换景 → 淡入），
/// 一次线性跑最多也就几十次。上界给 5000 是为了只抓真正的死循环
/// （`\gFade` 在无出口的条件块里被打转），而不是误伤长脚本。
const MAX_TRANSITIONS: usize = 5000;

/// 名字表的候选位置（按优先级）。
///
/// `assets/` 是 `.gitignore` 掉的第三方资源目录；[`debug_hooks::list_path`]
/// 的覆盖项（对应 `GA_LIST`）可以指到别的机器上的 Xbox 版 `list.hash`。
///
/// [`debug_hooks::list_path`]: crate::debug_hooks::list_path
fn name_table_paths() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(p) = crate::debug_hooks::list_path() {
        v.push(p);
    }
    v.push(PathBuf::from("assets/list.hash"));
    v.push(PathBuf::from("assets/list.txt"));
    v
}

fn load_name_table() -> Option<NameTable> {
    for p in name_table_paths() {
        if !p.exists() {
            continue;
        }
        let r = if p.extension().is_some_and(|e| e == "hash") {
            NameTable::load_binary(&p)
        } else {
            NameTable::load_text(&p)
        };
        if let Ok(t) = r {
            println!("名字表：{}（{} 条）", p.display(), t.len());
            return Some(t);
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Done,
    Stalled,
    Looped,
    Failed,
    /// 脚本本身没问题，只是**当前状态**下没有出口。
    ///
    /// 这类脚本依赖前置剧情写入的全局 flag（例如 `7090.scn` 的 `IDS0740`：
    /// 选项中枢 `:L7090001` 由 `flg0791..flg0795` 门控，而这 5 个 flag
    /// 全项目只有 5 处赋值、都在**更早的**主线场景里）。
    ///
    /// 原版玩家走到那里时 flag 必然已置好 —— 是**我们逐文件冷启动**造出了
    /// 「全 0」这个原版静态不可达的状态。见 `docs/46`。
    NeedsPrecedingState,
}

impl Outcome {
    fn label(self) -> &'static str {
        match self {
            Self::Done => "跑完",
            Self::Stalled => "卡住",
            Self::Looped => "死循环",
            Self::Failed => "失败",
            Self::NeedsPrecedingState => "缺前置",
        }
    }

    /// 算不算「这个脚本本身有毛病」。
    ///
    /// `NeedsPrecedingState` 不算 —— 它证明的是**扫描方式**的局限，
    /// 不是脚本或 VM 的缺陷，不该让 `--sweep` 以失败退出。
    fn is_defect(self) -> bool {
        matches!(self, Self::Stalled | Self::Looped | Self::Failed)
    }
}

struct Report {
    name: String,
    pak: u32,
    outcome: Outcome,
    scenes: usize,
    lines: usize,
    choices: usize,
    side_effects: usize,
    /// 阻塞性画面过渡（`\gFade` / `\SceneChg` 淡变）的次数。
    ///
    /// 单独计数而不是并进 `lines`：过渡是「脚本暂停」不是「一屏台词」，
    /// 混进去会让 `lines` 虚高，掩盖真正的对白数量。
    transitions: usize,
    /// `\Wait(t)` 纯停顿的次数。
    ///
    /// 与 [`Self::transitions`] 分开计数：过渡是「画面在动」，停顿是
    /// 「画面静止」，两者判据不同（见 `Advance::Wait` 的文档）。
    /// 合成一个数会让「抓 `\gFade` 死循环」的那个阈值同时受停顿影响。
    waits: usize,
    /// 所有 `\Wait` 的毫秒数总和。
    ///
    /// sweep 不等这些时间，但要如实记下来 —— 「这个脚本要求玩家等 12 秒」
    /// 是脚本节奏的客观属性，和 sweep 有没有真等无关。
    wait_ms_total: u64,
    /// 这个脚本里落进 `Action::Other` 且**我们没实现**的指令及次数。
    ///
    /// # 为什么一个字都不许丢
    ///
    /// 「跑完」不等于「有效果」。`\gcut`(1026) / `\gfade`(608) /
    /// `\sestatechg`(1467) 这些指令走的是 `NotOurs` 静默路径，
    /// 脚本照样能推进到 `End`，但玩家看不到任何画面变化。
    ///
    /// 保留**逐脚本**的明细（而不是只留全局汇总），是为了能回答
    /// 「哪些脚本最缺效果」—— 汇总只能告诉你「总共少了多少」。
    unimplemented: std::collections::BTreeMap<String, usize>,
    /// `\Exit(n)` 次数。
    ///
    /// 与 `unimplemented` 分开：`\Exit` **不是**「没实现」——
    /// 它的语义（记 `last_exit_n` + 不终止脚本）已经实现了，
    /// 没实现的只是「真的去切 director」。把它混进未实现清单
    /// 会让人误以为连指令都没接。
    exits: usize,
    /// 第一次 `\Exit` 的 `n`（决定这条链的结局类型）。
    ///
    /// 单独留一个，是因为「有几个 Exit」和「是哪种结局」是两件事：
    /// 4=影片收尾回标题 / 5=章节推进，汇成一个计数就问不出来了。
    first_exit_n: Option<u8>,
    /// `\movie(n)` 次数。
    ///
    /// 与 `unimplemented` 分开的理由同 [`Self::exits`]。
    movies: usize,
    /// 帧成本指令的次数（原版状态码非 0 ⇒ 每条吃 1 帧，见 `Advance::FrameCost`）。
    ///
    /// 它不是「未实现」也不是「停顿」：指令的**效果已经全部做完了**，
    /// 只是原版会让脚本**下一帧**才继续取指。单独计数是为了让一次
    /// `--sweep` 就能回答「这条改动让全库多了多少帧」。
    frame_costs: usize,
    detail: String,
}

fn run_script(name: &str, pak: u32, script: scn_parser::Script) -> Report {
    let scenes = script.scenes.len();
    let mut driver = AdvDriver::new(script);
    let mut report = Report {
        name: name.to_owned(),
        pak,
        outcome: Outcome::Done,
        scenes,
        lines: 0,
        choices: 0,
        side_effects: 0,
        transitions: 0,
        waits: 0,
        wait_ms_total: 0,
        unimplemented: std::collections::BTreeMap::new(),
        exits: 0,
        first_exit_n: None,
        movies: 0,
        frame_costs: 0,
        detail: String::new(),
    };

    if driver.start_first().is_err() {
        report.outcome = Outcome::Failed;
        report.detail = "start_first() 返回 Err".to_owned();
        return report;
    }

    let mut finished = false;
    let mut choice_n = 0usize;
    for _ in 0..MAX_ADVANCE {
        match driver.advance() {
            Ok(Advance::NextLine) => report.lines += 1,
            Ok(Advance::Choices(items)) => {
                report.choices += 1;
                if items.is_empty() {
                    report.outcome = Outcome::Stalled;
                    report.detail = "选择支为空，无法继续".to_owned();
                    finished = true;
                    break;
                }
                if choice_n >= MAX_CHOICE_PASSES {
                    report.outcome = Outcome::Stalled;
                    report.detail =
                        format!("选择支已触发 {choice_n} 次仍无法前进（轮换选项也走不出去）");
                    finished = true;
                    break;
                }
                // 第 n 次遇到选择支就选第 `n % 选项数` 项。
                //
                // 对**循环教学脚本**（原版真有，例如 `IDS0202` 的
                // `flg0000 == 1 ]{ ... >L0220002 }`）：第 1 轮选 0
                // （「再讲一次」）会跳回开头，第 2 轮选 1（「不用了」）
                // 才能跳出。固定选 0 会永远出不来。
                let pick = choice_n % items.len();
                choice_n += 1;
                // `choose` 现在返回 `Result`（见 `adv_driver::AdvDriver::choose`
                // 的注释）。sweep 里下标必然合法（`pick < items.len()`），
                // 所以这里只记录不处理 —— 真要出错会体现在下一轮 advance 上。
                if let Err(e) = driver.choose(pick) {
                    eprintln!("sweep: 选项回填失败（第 {pick} 项）：{e}");
                }
            }
            Ok(Advance::End) => {
                finished = true;
                break;
            }
            // 阻塞性画面过渡（目前只有 `\gFade`）。
            //
            // # 为什么 sweep 里直接跳过而不等
            //
            // sweep 没有时间轴（它不开窗、不跑 `on_frame`），等不了 600 ms。
            // 但**必须继续推进**：过渡只是「脚本暂停一会儿」，不是终止。
            // 统计上把它记成一次「画面过渡」而不是一行台词，
            // 这样 `lines` 计数不会因为淡入淡出而虚高。
            Ok(Advance::Transition { .. }) => {
                report.transitions += 1;
                if report.transitions > MAX_TRANSITIONS {
                    report.outcome = Outcome::Stalled;
                    report.detail =
                        format!("画面过渡连续 {} 次仍未结束（疑似 `\\gFade` 死循环）", report.transitions);
                    finished = true;
                    break;
                }
            }
            // `\Wait(t)` 纯停顿：sweep 里**直接跳过**。
            //
            // 与上面 `Transition` 同一条理由（sweep 不开窗、没有 `dt`，
            // 等不了），但**必须单独统计**：把停顿算进 `transitions` 会让
            // 「画面过渡」这个指标失真，而它目前的用途是抓 `\gFade` 死循环。
            //
            // `\Wait` 实测 771 次、绝大多数 0.3–2 秒，扫一个含几十条
            // `\Wait` 的脚本会白等十几秒 —— 那是 sweep 不该有的开销。
            Ok(Advance::Wait { ms }) => {
                report.waits += 1;
                report.wait_ms_total = report.wait_ms_total.saturating_add(u64::from(ms));
            }
            // `\Exit(n)`：脚本要求「换一套画面层重建」，**但脚本还没停**。
            //
            // # 为什么 sweep 里必须继续推进而不是 break
            //
            // `\Exit` 不终止脚本（`docs/78` §4）。全库 107 处 `\exit(N)` 里
            // 21 处后面还有指令，其中 6 处 `\exit(5)` 后面紧跟**整段片尾场景**。
            // 在这里 break 就等于让那 21 处内容永远不播 —— sweep 会把
            // 「剧情跑完了」误报成「跑到 exit 就结束」。
            //
            // 所以只计数，继续下一轮。
            Ok(Advance::Exit { n }) => {
                report.exits += 1;
                // 记下第一个 n，方便判断这条链的结局类型。
                if report.first_exit_n.is_none() {
                    report.first_exit_n = Some(n);
                }
            }
            // `\movie(n)`：开场 OP / 过场影片。
            //
            // 与 `Exit` 同理：**不 break**。影片缺失不影响脚本推进，
            // 只是有一段动画没播。计数让「哪些脚本本该有 OP」可查。
            Ok(Advance::Movie { .. }) => {
                report.movies += 1;
            }
            // `RatHold`（docs/157）：阻塞性 `\RatShow(_,1,_)` / `\RatClear(_,1)` 把原版取指闸门
            // 关掉，等 `.rat` 走到 `fade_in` / `fade_out` 才放行（`Advance::RatHold`）。
            // sweep 不开窗、没有 `.rat` 时间轴，等价于「到点即放行」：立刻开闸门继续取指。
            // 不放行的话，任何含 `\RatShow(_,1,_)` 的脚本都会永久停在第一条上，sweep 报成 Looped。
            Ok(Advance::RatHold) => {
                driver.release_rat_hold();
            }
            // 帧成本指令（原版状态码非 0 的 `\`，见 `Advance::FrameCost`）。
            //
            // sweep 没有帧、也不用等：它只关心「脚本能不能走到头、内容丢没丢」。
            // 但**必须计数**，而且必须单独计数 —— 这条数是这次对齐
            // 「原版每条非 0 状态码指令吃 1 帧」的直接证据：
            // 全库脚本的帧成本总数 = 原版比旧实现多花的总帧数。
            Ok(Advance::FrameCost { .. }) => {
                report.frame_costs += 1;
            }
            Ok(Advance::Stalled {
                why,
                needs_preceding_state,
            }) => {
                // 分类源自 `adv_driver` 对 VM 错误的判断，见 `docs/46`。
                if needs_preceding_state {
                    report.outcome = Outcome::NeedsPrecedingState;
                    report.detail =
                        format!("当前状态无出口，疑似缺少前置剧情写入的全局 flag：{why}");
                } else if why.contains("单步配额") {
                    report.outcome = Outcome::Looped;
                    report.detail = why;
                } else {
                    report.outcome = Outcome::Stalled;
                    report.detail = why;
                }
                finished = true;
                break;
            }
            Err(e) => {
                // # 这个分支目前**不可达**（保留为防御，别删）
                //
                // `AdvDriver::advance()` 的契约是「VM 错误一律包装成
                // `Advance::Stalled` 交出来」，`advance_inner()` 里唯一的
                // `Err` 出口（`vm.step()` 失败）当场就转成了 `Stalled`。
                // 所以真正会走到的是上面那个 `Ok(Advance::Stalled { .. })`
                // 分支，分类逻辑也已经在那里做完了（含 `conds_false` 判据）。
                //
                // # 为什么这里**不能**判 `NeedsPrecedingState`
                //
                // 这里曾经写的是「只要是 `StepLimitExceeded` 就算缺前置状态」。
                // 那个判据少了最关键的一半：`adv_driver` 区分「数据门控」与
                // 「无条件自旋」靠的是**这期间有没有条件判假**
                // （`vm.stats().conds_false` 有没有涨）—— 一个 `:L1 >L1`
                // 的死循环同样会用尽配额，但它跟前置 flag 毫无关系。
                //
                // sweep 拿不到 `VmStats`（`AdvDriver` 没有暴露），所以这里
                // **没有证据**做那个判断。没有证据就不下结论：如实报成
                // `Stalled`（真缺陷），让人来查，而不是悄悄归进「不算缺陷」
                // 那一栏把它藏起来。
                report.outcome = Outcome::Stalled;
                report.detail = format!("VM 错误（未经 conds_false 判据分类）: {e}");
                finished = true;
                break;
            }
        }
    }
    if !finished {
        report.outcome = Outcome::Looped;
        report.detail = format!("推进 {MAX_ADVANCE} 次仍未结束");
    }
    report.side_effects = driver.side_effects;
    // 把「没实现的指令」搬进报告。
    //
    // 用 `std::mem::take` 而不是 clone：`driver` 到这里就没用了，
    // 而且这份 map 可能几百条 —— 扫 317 个脚本时白拷一遍没必要。
    report.unimplemented = std::mem::take(&mut driver.unimplemented);
    report
}

/// 扫名字表里所有 `.scn`，按哈希去容器里找，返回 `(名字, pak, 字节)`。
fn collect_scripts(limit: Option<usize>) -> Vec<(String, u32, Vec<u8>)> {
    let Some(names) = load_name_table() else {
        println!();
        println!("找不到名字表。容器索引里只有哈希，没有文件名，");
        println!("所以**无法**列出脚本 —— 请把 Xbox 版的 list.txt / list.hash");
        println!(
            "放到 assets/ 下，或用环境变量 {} 指向它。",
            crate::debug_hooks::LIST_ENV
        );
        println!();
        println!("（这条路是原版的做法：哈希命中反查文件名。");
        println!("  不要退化成「扫容器里有没有 @1( 字节」，那会命中二进制巧合、");
        println!("  也会漏掉没有对白块的脚本。）");
        return Vec::new();
    };

    // 容器：0..=200 全开。脚本在 BASE:SCENARIO 指向的 gadat001.pak，
    // 但这里不写死编号 —— 直接全找，靠哈希定位。
    let dir = fmt_hub::data_dir();
    let mut archives: Vec<(u32, HubArchive)> = Vec::new();
    for id in 0..=200u32 {
        if let Ok(a) = HubArchive::open(&dir, id) {
            archives.push((id, a));
        }
    }

    let mut out = Vec::new();
    let mut scn_seen = 0usize;
    let mut scn_missing = 0usize;
    for name in names.iter_names() {
        if !name.to_ascii_lowercase().ends_with(".scn") {
            continue;
        }
        scn_seen += 1;
        let hash = nametable::filehash(name);
        let Some((pak, arch)) = archives
            .iter()
            .find_map(|(id, a)| a.find_by_hash(hash).map(|e| (*id, (a, e))))
        else {
            scn_missing += 1;
            continue;
        };
        let (a, e) = arch;
        let Ok(bytes) = a.read_all(e) else {
            scn_missing += 1;
            continue;
        };
        out.push((name.to_owned(), pak, bytes));
    }
    // 按文件名排序后再截断、再返回。
    //
    // # 为什么必须排（否则 `--limit` 都不可复现）
    //
    // `NameTable::iter_names()` 是 `HashMap::values()`（见 `nametable/src/lib.rs`
    // 的 `by_hash`），**迭代顺序每次进程启动都不同**。不排的话：
    //
    // * `--verbose` 那 317 行每次顺序都不一样 —— 两次 `--sweep` 无法逐行 diff，
    //   而这正是 `adv_driver.rs` 里 `unimplemented` 用 `BTreeMap` 的理由，
    //   同一个要求在这里被漏掉了；
    // * `--limit N` 取到的是**随机 N 个**脚本，不是「前 N 个」。
    //   调试时想「先跑一小批」根本没法复现 —— 实测 `--limit 12` 连跑两次
    //   拿到的是两组完全不同的脚本。
    //
    // **排序必须在截断之前**：先 `break` 再排，留下来的仍是随机那 N 个，
    // 只是把它们的内部顺序排了一下，`--limit` 依旧不可复现。
    //
    // 排序键只用文件名：名字在名字表里已统一 `to_ascii_lowercase()`
    // （`NameTable::insert`），所以排序结果与平台大小写规则无关。
    // 同名不同 pak 的情况不存在（哈希唯一），不需要第二关键字。
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(n) = limit {
        out.truncate(n);
    }
    println!(
        "名字表里 .scn：{scn_seen} 条，容器里找到 {} 条，缺失 {scn_missing} 条",
        out.len()
    );
    out
}

/// 入口。`limit` 限制最多跑几个（调试用），`verbose` 打印每个脚本一行。
///
/// 返回 `ExitCode`：**只要有脚本没跑完就失败**，这样能直接进 CI。
pub fn sweep(limit: Option<usize>, verbose: bool) -> std::process::ExitCode {
    println!("=== ADV 剧情批量检查 ===");
    println!("说明：选择支按「第 n 次遇到选第 n%选项数 项」轮换，是**单条可达路径**，");
    println!("      不是全分支覆盖。能证明「可达 End」，不能证明「每个分支都对」。");
    println!();

    let scripts = collect_scripts(limit);
    if scripts.is_empty() {
        return std::process::ExitCode::FAILURE;
    }
    println!();

    let total_scripts = scripts.len();
    let mut reports: Vec<Report> = Vec::with_capacity(total_scripts);
    for (i, (name, pak, bytes)) in scripts.iter().enumerate() {
        if i > 0 && i % 100 == 0 {
            println!("  … 已跑 {i}/{total_scripts}");
        }
        let script = match scn_parser::parse_bytes(bytes) {
            Ok(s) => s,
            Err(e) => {
                reports.push(Report {
                    name: name.clone(),
                    pak: *pak,
                    outcome: Outcome::Failed,
                    scenes: 0,
                    lines: 0,
                    choices: 0,
                    side_effects: 0,
                    transitions: 0,
                    waits: 0,
                    wait_ms_total: 0,
                    unimplemented: std::collections::BTreeMap::new(),
                    exits: 0,
                    first_exit_n: None,
                    movies: 0,
                    frame_costs: 0,
                    detail: format!("解析失败: {e}"),
                });
                continue;
            }
        };
        let r = run_script(name, *pak, script);
        if verbose {
            // 「未实现」这一列单独放在最后：它的值域是「0 或一个正整数」，
            // 把它塞进已有的 `{:5}` 列里会改动老输出行的对齐，
            // 让历史日志的 diff 全部失效。追加一列只影响新日志。
            let gap: usize = r.unimplemented.values().sum();
            println!(
                "  {:24} pak{:3}  {:6}  场景{:3}  对白{:6}  选项{:3}  副作用{:5}  未实现{:5}  帧成本{:5}  {}",
                r.name,
                r.pak,
                r.outcome.label(),
                r.scenes,
                r.lines,
                r.choices,
                r.side_effects,
                gap,
                r.frame_costs,
                r.detail
            );
        }
        reports.push(r);
    }

    let total = reports.len();
    let done = reports
        .iter()
        .filter(|r| r.outcome == Outcome::Done)
        .count();
    let stalled = reports
        .iter()
        .filter(|r| r.outcome == Outcome::Stalled)
        .count();
    let looped = reports
        .iter()
        .filter(|r| r.outcome == Outcome::Looped)
        .count();
    let failed = reports
        .iter()
        .filter(|r| r.outcome == Outcome::Failed)
        .count();
    let needs_state = reports
        .iter()
        .filter(|r| r.outcome == Outcome::NeedsPrecedingState)
        .count();
    let total_lines: usize = reports.iter().map(|r| r.lines).sum();
    let total_scenes: usize = reports.iter().map(|r| r.scenes).sum();
    let with_dialog = reports.iter().filter(|r| r.lines > 0).count();

    println!();
    println!("=== 汇总 ===");
    println!("  脚本总数        {total}");
    println!(
        "  跑完            {done:5}  ({:.1}%)",
        100.0 * done as f64 / total.max(1) as f64
    );
    println!(
        "  卡住            {stalled:5}  ({:.1}%)",
        100.0 * stalled as f64 / total.max(1) as f64
    );
    println!("  死循环          {looped:5}");
    println!("  解析/启动失败   {failed:5}");
    println!("  缺前置状态      {needs_state:5}  (脚本无问题，冷启动缺全局 flag)");
    println!("  ---");
    println!("  场景总数        {total_scenes}");
    println!("  有对白的脚本    {with_dialog}");
    println!("  累计对白屏数    {total_lines}");

    // ------------------------------------------------------------------
    // 未实现指令
    //
    // # 为什么这一节是「判断还差什么」的唯一可靠指标
    //
    // 上面那张汇总表（跑完 97.8%）**证明不了指令有效果**。`\gcut` 这类
    // 指令走 `Action::Other` 的 `NotOurs` 静默路径：脚本照常推进到 `End`，
    // 但画面上什么都没发生。所以「跑完」这个数字对这 12 条指令是**瞎的**。
    //
    // 与其读文档猜「还差哪些」，不如直接数：扫一遍全库，哪条指令被丢弃
    // 了多少次，一跑就知道。这是本节的**全部目的**。
    //
    // # 为什么不判失败
    //
    // 有 12 条指令全库 0 次使用 —— 它们永远不可能有实现，也不该有。
    // 把 `Other` 当缺陷会让 CI 永远红，从而让人开始无视它。
    // **只报告，不判失败。**
    // ------------------------------------------------------------------
    let mut unimplemented_total: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for r in &reports {
        for (cmd, n) in &r.unimplemented {
            *unimplemented_total.entry(cmd.clone()).or_default() += n;
        }
    }
    let unimplemented_all: usize = unimplemented_total.values().sum();
    let scripts_with_gap = reports
        .iter()
        .filter(|r| !r.unimplemented.is_empty())
        .count();
    let total_side_effects: usize = reports.iter().map(|r| r.side_effects).sum();
    let total_frame_costs: usize = reports.iter().map(|r| r.frame_costs).sum();

    // 帧成本指令总数：原版 `sub_420A00` 里状态码非 0 的 `\` 指令
    // **每条让脚本多吃 1 帧**（`0x421EC4 jne 0x421D4F`，见 `Advance::FrameCost`）。
    //
    // 所以这个数就是「这次对齐让全库多了多少帧」—— 它是与 `side_effects`
    // **不相干**的第二个口径：后者数「执行了几条指令」，前者数
    // 「其中几条要等下一帧」。两条都印，任何一次 `--sweep` 都能直接对比。
    println!();
    println!("=== 取指预算（原版状态码让帧）===");
    println!(
        "  帧成本指令       {total_frame_costs:6} 次（每条让脚本多吃 1 帧，故全库多 {total_frame_costs} 帧）"
    );

    if !unimplemented_total.is_empty() {
        // 按次数降序，次数相同按名字升序（保证输出可复现，
        // 不然同次数的两条每次运行顺序都可能不同）。
        let mut rows: Vec<(&String, &usize)> = unimplemented_total.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));

        println!();
        println!("=== 未实现指令（落进 Other 且无实现）===");
        println!("  指令名            次数");
        for (cmd, n) in &rows {
            println!("  {cmd:<16} {n:6}");
        }
        println!("  ---");
        println!(
            "  合计             {unimplemented_all:6} 次（占全部副作用 {:.1}%）",
            100.0 * unimplemented_all as f64 / total_side_effects.max(1) as f64
        );
        // 把分母直接打出来，而不只是给个百分比。
        //
        // 理由：`side_effects` 是这次改动**唯一不许碰**的老指标
        // （改动前 27857，改动后必须还是 27857）。只印百分比的话，
        // 分母一变百分比就会跟着漂，而读者无从判断是分子还是分母动了。
        // 印出绝对值，任何一次 `--sweep` 都能直接和旧日志逐字对比。
        println!("  全部副作用       {total_side_effects:6} 次（口径未变，可与旧输出直接对比）");
        println!(
            "  涉及脚本         {scripts_with_gap:6} 个（占 {:.1}%）—— 这些脚本「跑完」但效果有缺失",
            100.0 * scripts_with_gap as f64 / total.max(1) as f64
        );
        println!(
            "  注：只报告不判失败。有指令全库 0 次使用，永远不可能有实现，",
        );
        println!("      把 Other 当缺陷会让 CI 永远红，从而失去意义。");
    }

    // 只有**真缺陷**才让 `--sweep` 失败。
    //
    // 「缺前置状态」不算缺陷：它证明的是「逐文件冷启动」这种扫描方式的局限，
    // 而不是脚本或 VM 有毛病。原版玩家走不到那个状态（入边图证明前置 flag
    // 必然已置好，见 `docs/46`）。把它算成失败会让 CI 永远红，从而失去意义。
    let defects = stalled + looped + failed;
    if defects > 0 {
        println!();
        println!("=== 有问题的脚本 ===");
        for r in &reports {
            if r.outcome.is_defect() {
                println!(
                    "  {:24} pak{:3}  {:6}  对白{:6}  {}",
                    r.name,
                    r.pak,
                    r.outcome.label(),
                    r.lines,
                    r.detail
                );
            }
        }
    }
    if needs_state > 0 {
        println!();
        println!("=== 缺前置状态（不算缺陷，仅记录）===");
        for r in &reports {
            if r.outcome == Outcome::NeedsPrecedingState {
                println!(
                    "  {:24} pak{:3}  对白{:6}  {}",
                    r.name, r.pak, r.lines, r.detail
                );
            }
        }
    }

    if defects > 0 {
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
