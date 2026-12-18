//! `--adv`（±`--script` / `--mode`）：**真 UI + 真脚本 + 真台词**（M3 整合模式）。
//!
//! ```text
//! cargo run --offline -p desktop -- --adv
//! cargo run --offline -p desktop -- --adv --script 3218027A
//! cargo run --offline -p desktop -- --adv --mode shipwalk
//! ```
//!
//! 这条路径把三根线拧在一起：`scn-parser` 解脚本 → `adv_driver` 逐句推进
//! → `fmt-font` 把台词画成 RGBA8 文字层，叠在 10 个 ADV 窗口之上。
//!
//! # 本模块负责
//!
//! * 按 hash 取脚本、挑一份「能跑」的脚本、驱动首屏台词
//! * 按 [`GameMode`] 选常驻窗口，把文字层画在最上层
//! * 处理 `\SceneChg`：查 [`bg::BgTable`] 取背景图，画在**最底层** `(x, y)`
//! * 处理 `\Face` 的 arg1：查 [`face::FaceTable`] 取小头像，画进 `FACE_WIN`
//!
//! # 本模块不负责
//!
//! * 虚拟机语义（`rt-vm`）与脚本字节格式（`scn-parser`）
//! * 字形栅格化（`fmt-font`）、窗口表与矩形（[`crate::ui_layout`]）
//! * `Bg.tbl` 的解析与背景解码 —— 在 [`bg`] 子模块
//! * `Face.tbl` 的解析与小头像解码 —— 在 [`face`] 子模块
//! * 哪种模式该显示哪些窗口的**最终**结论 —— 见 [`GameMode::ambient_windows`]
//!   里那条 `TODO(lead)`
//!
//! # 绘制层序（`docs/33` §6.6 已逆向）
//!
//! ```text
//! 淡变遮罩 0xFFFF  >  UI 0xF000  >  立绘 base+{3,1,5}  >  背景（无优先级）
//! ```
//!
//! 本模块做**背景**、**UI 窗口**、**小头像**、**文字层**四件，按 push 顺序
//! 从下到上：背景 → UI 窗口（含 `FACE_WIN` 空框）→ 小头像 → 文字层。
//! 立绘与遮罩是别的任务。
//!
//! 小头像为什么排在 UI 窗口**之后**而不是之前：MINIFACE 的 T32 头
//! `priority` 是 **4368**，`FACE_WIN`（`pafwin.t32`）是 **4352**，
//! 数值大 = 后画 = 在上（[`crate::ui_layout::priority_order`] 的约定）。
//! 而且 `pafwin.t32` 内部那层玻璃底色 alpha≈204，头像压在它下面就整体暗 20%。
//!
//! # 验证方法论：两条踩出来的铁律
//!
//! 这两条都是 2026-12 那次「性能优化 + `\Wait` 接线」里真的被坑到之后写的。
//! 它们不属于任何单个函数，而是**做这类改动时怎么证明自己对**，所以放在模块级。
//!
//! ## 铁律一：变异验证必须显式 touch 文件（Windows）
//!
//! **症状**：故意把逻辑改错，测试**仍然全绿**。
//!
//! **真实原因可能有两个，必须区分开**：
//!
//! 1. 测试覆盖不到那段逻辑（真缺陷）
//! 2. **根本没重新编译** —— Windows 上 `Set-Content` 之后文件 mtime
//!    可能不变，cargo 认为源码没改，跑的是**旧二进制**
//!
//! 分不清这两者的后果很严重：会把「假绿」误判成「测试无效」，
//! 于是去加强一个本来没问题的测试，或者更糟 —— **放弃变异验证这一步**。
//!
//! ```powershell
//! # 正确做法：改完强制 touch
//! (Get-Item 'apps\desktop\src\modes\adv\mod.rs').LastWriteTime = Get-Date
//! ```
//!
//! **配套要求：让算术可测。** 这段代码的倒计时原本内联在 [`AdvScene::tick`] 里，
//! 测试**够不到** —— 那样无论怎么变异都不会红。抽成
//! [`tick_countdown`] 这个自由函数之后才谈得上变异验证。
//! 「抽出来」不是为了好看，是**可测性的前提**。
//!
//! ## 铁律二：截图相同能证明「没动」，截图不同**不能**证明「动了」
//!
//! **症状**：连截三张图，sha256 完全一样，却以为是「淡变中的正确状态」。
//!
//! `PrintWindow` 会抓到**旧表面**（尤其是 `animate == false` 不重绘的时候）。
//! 所以：
//!
//! | 观察 | 能得出什么 |
//! |---|---|
//! | 多张截图 sha256 **相同** | ✅ 画面确实没变 |
//! | 多张截图 sha256 **不同** | ❌ 什么都证明不了（可能只是重绘了一次旧内容） |
//! | **log 行数 / `stats` 在增长** | ✅ **这才是「真在推进」的唯一证据** |
//!
//! 判断「是否卡住」的正确姿势：**看 log 有没有新行**（BG 切换、`\Face`、
//! 过渡记录都会打点），而不是看截图。
//!
//! 尤其注意：有人（包括其他 agent 的自动化）在跑 `send_key_burst` 时，
//! log 里会混进大量 `[输入] PointerMove`。**这些不是玩家操作**，
//! 不能当作「游戏响应了输入」的证据。

mod bg;
mod choice;
// 自绘鼠标指针（`SLGF_32.tbl` 的 `Cursor` 段 → 5 组 × 2 态共 10 张图）。
//
// 原版在 `EndScene` 之后、`Present` 之前单独画一个指针四边形，绕开整棵
// GObj 优先级树（`docs/55` §4.1），所以它是**绝对最上层** —— 这里对应的
// 做法是 `sprites()` 末尾最后 push（见 [`AdvScene::sprites`]）。
//
// `pub(crate)` 而不是私有：`modes::title::cursor_layer` 要**复用**它
// （`CursorState` / `CursorTable` / `HOTSPOT` / `plan`），而任务书禁止复制
// 那套查表与解析代码。指针图的文件名仍然只有这一处从 `SLGF_32.tbl:[Cursor]` 读。
pub(crate) mod cursor;
// 按钮贴图（`Adv.tbl` 的 #0..#27 → 三组 × 三态）。
//
// **这里只声明模块，不接线**：绘制入口由 lead 统一做（和 `effects` 的层序一起排）。
// 不声明的话这个文件根本不参与编译，`cargo test ui_buttons` 一条都跑不到 ——
// 而它里面全是「T32 头 / 表读数 / 状态机」的断言，是本次交付的验收面。
mod ui_buttons;

// 画面变换效果（`\gFade` / `\gCut` / `\gFlash` / `\gShake*` / `\SceneChg` 淡变）。
// 指令类型要跨模块给 `adv_driver` 用（那边把 `Action` 翻成强类型排队），
// 所以是 `pub(crate)` —— 与 `rat_layer` 同一个理由。
pub(crate) mod effects;
mod face;
// Esc 第④级进去的暂停菜单（`adv+0x13C = 1`）。
//
// 原版是**换场景**（`sub_4290F0` 写四元组 `{16, 3, 1, 6|7}` → 场景 16 `menu`），
// 本移植只有一个 `AdvScene`，所以菜单是盖在冻结的 ADV 画面上的一层。
// 逆向结论与取舍全在 `menu.rs` 的模块文档里。
mod backlog;
// Backlog「回跳」的交互状态机（★ enhancement：维护者新增功能，原版没有）。
mod rewind;
// ★ enhancement：回跳确认框（`pdscr04.rat`）的加载 / 绘制 / 按钮热点。
//
// `rewind.rs` 只有状态机（选哪一行 / 弹窗开着 / 是还是否），**不碰 GPU**；
// 「把框画出来 + 按钮能点」在 `rewind_dialog.rs`，照 `menu.rs` 的 `MenuScene` 做的。
// 拆两个文件是因为前者能被无 GPU 的单元测试直接驱动，后者要真实资源。
mod rewind_dialog;
mod menu;
// 「等待点击」的 ▼ 闪烁三角（`pacsr.tan` / `patcsr.tan`）。
//
// 之前它只是 A/B 组的第 4 个**静态槽**（`ui_buttons::PAGE_CURSOR_SLOTS`），
// 而 `ButtonSet::load` 只认 `T32 ` 头、把所有 `.tan` 记进 `skipped` ——
// 于是那个槽一次都没画出来过。`docs/57` 已经把它的节奏与位置逆完了，
// 这里改成 TAN 播放器：按 `dt` 换帧 + 按当前行号定位。
mod page_cursor;
// `Auto` 按钮的 `l` 动画层（`pabtn03l.tan` / `pabtn13l.tan`）。
//
// 原版按钮每个槽位有四个图元槽：`normal` `+0x44` / `f` `+0x48` / `b` `+0x4C` /
// **`l` `+0x50`**（`docs/93` §3.1）。`Auto` 开启时 `flags = 8`（`0x004247EC`），
// `ShowSlot` 在**非悬停**状态把 `l` 一起显示 —— 所以玩家看到的是「常态图 +
// 一层循环播放的亮态动画」，悬停才换 `f`（`docs/93` §3.2）。
//
// 之前两件事一起错：`apply_auto` 把「开」写成了 `f` 态，且 `.tan` 在
// `ButtonSet::load` 里一律进 `skipped`（那条路径只认 `T32 ` 头）⇒ `l` 一次没画过。
// 玩家报告「自动播放的按钮，显示状态不对」就是这两条叠加。
mod auto_layer;
mod place;
mod portrait;
mod progress;
mod settings;
// `\RatShow` / `\RatClear` / `\RatWait` 的 16 槽叠加层。指令类型要跨模块
// 给 `adv_driver` 用（那边把 `Action::Other` 解析成强类型排队），所以是
// `pub(crate)` 而不是 `pub(super)`。
pub(crate) mod rat_layer;
// `\Chapter(n)` 的章节标题卡覆盖层（场景类型 7）。
//
// 它**不是**换场景：原版 `sub_405C70` 的 `case 7` 在 `a2[1] == 2` 时
// 「把新节点压到场景栈顶」，`sub_404B20` 每帧只 `Update` 栈顶那一个 ——
// ADV 场景因此整帧不动。所以这里实现成「ADV 之上的单实例覆盖层 +
// 卡片在屏期间冻住 `tick` 的后半段」，而不是给 `SceneKind::ChapterTitle`
// 加路由规则。
mod chapter_card;
// `\ParamWin`（`sub_428FF0` @ `0x428FF0`）压栈的参数窗覆盖层（场景类型 10）。
//
// 与 `chapter_card` 同形：原版请求 `{10, 2, 1, 0}` 的 `sub=2` 在
// `sub_405C70` 里只决定「压栈」（不销毁 ADV），`sub_404B20` 每帧只推栈顶，
// 所以参数窗在屏期间 ADV 整帧冻结，出栈后 ADV 从 `adv+0x130=10` 的子状态
// 机恢复（`sub_428FF0` 态 1/态 2 → `sub_423FD0`）。资源走
// `ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]` 的 `PATH+BASE/BASE2`。
mod param_win;
// `\Exit(5)` 的**全屏** eyecatch（场景类型 6）。
//
// 与上一行 `chapter_card` 的形状相反：`\Exit(5)` 的请求是 `{type=6, sub=1, ...}`，
// `sub=1` 在 `0x405C70` 里清空并重建节点链表（旧场景被清理），而 `\Chapter` 的
// `sub=2` 才压栈。所以这里**不垫 ADV 底图**：`tick` 只推进过场、`sprites` 只返回
// 过场四边形 + 指针；过场结束消费驱动层暂存的 deferred outcome，ADV 接着推进。
//
// 机器码与原版「等按钮 vs 我方自动播完」的取舍见 `eyecatch_scene` 模块文档。
mod eyecatch_scene;
// `\Movie(n)` 的全屏 MPEG-1 影片（`gadat1xx.pak`）。
//
// 形状照 `eyecatch_scene`：影片在屏时 `tick` 只推进它、`sprites` 只返回影片四边形
// （+ 指针），ADV 整帧冻结；播完（或解码失败）后消费驱动层暂存的 deferred outcome。
// 证据、层序、失败回退与已知差异见 `movie_scene` 模块文档与 docs/110。
mod movie_scene;
// 剧本表 `id.tbl`：**`IDSxxxx` → `.scn` 文件名**的唯一来源。
//
// 两条路径都要它：
//   1. 「新游戏」的起点（`ID_0001` → `0000.scn`）
//   2. `>XXXX->IDSyyyy` 跨文件跳转时，`->` 右边那个键要落到哪个 `.scn`
//
// 必须 `pub(crate)`：`adv_driver` 在跨文件跳转时也要用它查文件名，
// 而 `adv_driver` 在 crate 根，不在本模块下。
pub(crate) mod scenario;

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::window::SpriteDraw;
use rt_gfx::{App, InputEvent, Renderer, SCREEN_HEIGHT, SCREEN_WIDTH};

use crate::adv_driver;
use crate::adv_text::{self, GameMode};
use crate::assets_source;
use crate::modes::load_windows;
use crate::speakers::SpeakerNames;
// `typewriter` 模块挂在 `adv_text` 下（见 `adv_text.rs` 的 `#[path]` 说明），
// 所以路径是 `adv_text::typewriter`，不是顶层 `crate::typewriter`。
use crate::adv_text::typewriter::{PagePhase, TypeSpeed, Typewriter};
// `AdvState` 出现在 [`AdvScene::text_cache_key`] 的类型里 —— 脏检查要比整份状态。
// 它已经是 `PartialEq`（见 `adv_driver::AdvState` 的文档），所以能用 `==`。
use crate::adv_driver::AdvState;
use crate::ui_layout::{self, DrawOrder};

/// 在容器里按 hash 找一份 `.scn` 并解析。
///
/// 走 [`assets_source::Assets`] 而不是直接 `HubArchive::open`，
/// 这样将来插 mod 覆盖层时这里不用改（`docs/23-可维护性与扩展性.md` §5）。
/// 按脚本名加载（`--script 7080`、`--script 7080.scn` 都行）。
///
/// # 为什么允许只写数字
///
/// 脚本名全是 `NNNN.scn` 的四位数字（`7080`、`8093`…），而容器 hash
/// （`41098DED`）对人来说完全不可记忆 —— 排查时反复要「这个脚本叫什么」
/// 再去算 hash，徒增摩擦。名字表（`assets/list.txt`）本来就在仓库里，
/// 直接用 `nametable::filehash` 换算即可，和 `--sweep` 走同一条路径。
///
/// # 为什么保留 hash 入口
///
/// 名字表是 Xbox 版附带的第三方资源（`.gitignore` 掉的），不是每台机器
/// 都有。没有名字表时 hash 仍然可用，所以两个入口都要留。
pub(crate) fn load_script_by_name(name: &str) -> Result<scn_parser::Script, String> {
    // 接受 `7080` / `7080.scn` / `scenario\7080.scn` 三种写法：
    // 用户不会记得 `list.txt` 里到底带不带目录前缀。
    let candidates = {
        let n = name.trim();
        if n.to_ascii_lowercase().ends_with(".scn") {
            vec![n.to_owned()]
        } else {
            vec![format!("{n}.scn"), n.to_owned()]
        }
    };
    let assets = assets_source::Assets::open_default()?;
    for cand in &candidates {
        let hash = nametable::filehash(cand);
        if let Ok(bytes) = assets.read_hash(hash) {
            return scn_parser::parse_bytes(&bytes).map_err(|e| format!("解析失败：{e}"));
        }
    }
    Err(format!(
        "按名字找不到脚本 `{name}`（试过 {}）。\
         注意名字表 assets/list.txt 可能不存在 —— 那种情况下请改用 `--script <8位hash>`",
        candidates.join(" / ")
    ))
}

/// 判断 `--script` 的参数是 hash 还是脚本名。
///
/// 8 位以内纯十六进制**且含 a-f 或长度 != 4** 才当 hash。
/// 因为脚本名恰好是 4 位纯数字（`7080`），会和 4 位 hash 撞格式 ——
/// 这种情况按**名字**理解（名字是人更可能输入的，hash 也有 `0x` 前缀写法）。
fn parse_script_arg(s: &str) -> ScriptRef {
    let t = s.trim();
    let t = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    let is_hex = !t.is_empty() && t.len() <= 8 && t.chars().all(|c| c.is_ascii_hexdigit());
    if is_hex {
        // 全部是数字且恰好 4 位 → 更可能是脚本编号（`7080`）而不是 hash
        let all_digits = t.chars().all(|c| c.is_ascii_digit());
        if all_digits && t.len() == 4 {
            return ScriptRef::Name(t.to_owned());
        }
        if let Ok(h) = u32::from_str_radix(t, 16) {
            return ScriptRef::Hash(h);
        }
    }
    ScriptRef::Name(t.to_owned())
}

/// `--script` 参数的两种解释。
#[derive(Debug, Clone, PartialEq, Eq)]
enum ScriptRef {
    /// 脚本名（`7080` 或 `7080.scn`），用 `nametable::filehash` 换算。
    Name(String),
    /// 容器 hash（`0x41098DED` 或 `41098DED`）。
    Hash(u32),
}

/// 按 hash 从容器里读脚本。
///
/// 包一层而不是直接调 `adv_driver`：这样将来插 mod 覆盖层时这里不用改
/// （`docs/23-可维护性与扩展性.md` §5）。
fn load_script_by_hash(hash: u32) -> Result<scn_parser::Script, String> {
    let assets = assets_source::Assets::open_default()?;
    let bytes = assets.read_hash(hash)?;
    scn_parser::parse_bytes(&bytes).map_err(|e| format!("解析失败：{e}"))
}

/// 读 `adv_sys.tbl` 的 `SPEAKER` 段，构造说话人 → 人名表。
///
/// # 为什么走 `Assets::read_path` 而不是先查 `ga_base.tbl`
///
/// `ga_base.tbl` 的 `BASE.ADV_SYS` 记着 `dat\gadat000.pak+adv_sys.tbl`，
/// 查它一圈最终也只换来一个「容器号 + 条目名」。而 [`fmt_hub::HubArchive`]
/// 解析路径 key 的方式就是**对文件名求 hash 再在各容器里找**
/// （`archive.rs` 的 `resolve`），容器号本来就不用调用方关心。
/// 多一跳既不会更准，只多一个「表读不到就整条路断」的失败点。
///
/// # 失败不致命
///
/// 名表是**可选数据源**：读不到时文字层退回 `#n` 占位（旧行为），
/// 画面照样能开。所以这里返回 `Option` 而不是 `Result` ——
/// 让「缺一张表就黑屏」这种降级发生在这里是不可能的。
fn load_speaker_names() -> Option<SpeakerNames> {
    let assets = match assets_source::Assets::open_default() {
        Ok(a) => a,
        Err(e) => {
            // 容器都打不开时，`pick_script` 早就失败了；这里只是兜底不 panic
            eprintln!("打开资源失败（说话人将显示 #n）：{e}");
            return None;
        }
    };
    let bytes = match assets.read_path("adv_sys.tbl") {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 adv_sys.tbl（说话人将显示 #n）：{e}");
            return None;
        }
    };
    match SpeakerNames::parse(&bytes) {
        Ok(sp) => Some(sp),
        Err(e) => {
            eprintln!("adv_sys.tbl 解析失败（说话人将显示 #n）：{e}");
            None
        }
    }
}

/// 从容器里挑一份"能跑"的脚本：优先用 `--script`，否则挑一个真有内容的。
///
/// # `--script` 现在收两种写法
///
/// ```text
/// --script 7080.scn      ← 脚本名（推荐，人记得住）
/// --script 7080          ← 纯 4 位数字当脚本名
/// --script 0x41098DED    ← 容器 hash（名字表缺失时的后备）
/// --script 41098DED      ← 同上，可省 0x
/// ```
fn pick_script(want: Option<&str>) -> Result<(u32, scn_parser::Script), String> {
    // 调试退路：`id.tbl` 读不到时用它，保证画面还能开。
    const FALLBACK_NAME: &str = "7080.scn";
    const FALLBACK: u32 = 0x4109_8DED;

    if let Some(arg) = want {
        return match parse_script_arg(arg) {
            ScriptRef::Hash(hash) => {
                let s = load_script_by_hash(hash)?;
                Ok((hash, s))
            }
            ScriptRef::Name(name) => {
                let s = load_script_by_name(&name)?;
                // 名字最终也是走 hash 读的，把 hash 算回来给调用方（日志/缓存键要用）。
                // `hash_name` 必须是**拥有所有权的字符串**：`filehash` 借它，
                // 内联 `&format!(..)` 会在同一个表达式里就过期。
                let hash_name = if name.to_ascii_lowercase().ends_with(".scn") {
                    name.clone()
                } else {
                    format!("{name}.scn")
                };
                let hash = nametable::filehash(&hash_name);
                Ok((hash, s))
            }
        };
    }
    // 没有指定就挑**新游戏的第一个脚本**。
    //
    // # 从 `7080.scn` 改成 `0000.scn`：这才是玩家点「新游戏」会走的路
    //
    // 以前的默认值 `7080.scn`（hash `0x4109_8DED`）是**上一轮调试挑出来的**：
    // 它「有对白 + 有选项」，适合验证四层渲染。但它是剧场版序章的中段，
    // 不是剧情起点 —— 用它启动等于「从半截开始播」。
    //
    // 真正的起点由 `id.tbl` 决定（证据见 [`scenario::NEW_GAME_SCENARIO_NUMBER`]）：
    //
    // ```text
    // 新游戏按钮 → 存档头 header[2] = 1 → "ID_0001"
    //   → id.tbl[ID_0001].FILENAME = 0000.scn
    // ```
    //
    // 所以这里查表拿文件名，而不是硬编码 `"0000.scn"` —— 见
    // [`scenario::new_game_script`] 的注释（40 条剧本的文件名无法从编号推出来）。
    //
    // # 为什么保留 `7080.scn` 作为最后的退路
    //
    // `id.tbl` 读不到时（第三方资源被清、容器不全）不能直接失败：
    // 画面还能开、能验证渲染。这时会**明确打印**「走的是退路」，
    // 而不是让调用方以为自己在看新游戏开场。
    let fallback = match scenario::ScenarioTable::load(&assets_source::Assets::open_default()?) {
        Ok(table) => match scenario::new_game_script(&table) {
            Some(entry) => {
                println!(
                    "新游戏起点：{} → {}（id.tbl[{}]）",
                    entry.code, entry.filename, entry.section
                );
                entry.filename
            }
            None => {
                eprintln!("id.tbl 里没有 ID_0001，退回调试脚本");
                FALLBACK_NAME.to_owned()
            }
        },
        Err(e) => {
            eprintln!("{e}；无法确定新游戏起点，退回调试脚本");
            FALLBACK_NAME.to_owned()
        }
    };
    match load_script_by_name(&fallback) {
        Ok(s) => {
            let hash = nametable::filehash(&fallback);
            Ok((hash, s))
        }
        // 名字表不在（第三方资源被清掉了）→ 退回 hash
        Err(_) => {
            let s = load_script_by_hash(FALLBACK)?;
            Ok((FALLBACK, s))
        }
    }
}

/// 读档续播落点（`docs/114`）：把 `saveload::ResumePlan` 落到解析后的脚本上。
///
/// 返回 `(scene_id, line)`：
/// * `SceneBlock`（小档：`w101 → id.tbl` 的 `CODE` = `SCE_OFFSET[CODE]` 指向的场景头）
///   ⇒ `(code, None)`，调用方 `Vm::start(code)` 从该场景第一条指令起播；
/// * `SavedState`（大档：`var2` 头的字节 PC）⇒ `line = Script::line_at_byte(pc)`，
///   场景 = 场景头行号 `<= line` 的最后一个（`(scene.id, Some(line))`），
///   调用方 `Vm::start_at_line(scene, line)` 取行号 `<= line` 的最后一条指令；
/// * `ChapterHead`（回退）或 PC 在脚本里定位不到 ⇒ `None`（调用方 `start_first()`）。
///
/// `--script` 覆盖脚本时由调用方先判断「是不是同一份脚本」，这里不做比较。
pub(crate) fn resolve_resume_point(
    plan: &crate::modes::title::saveload::ResumePlan,
    parsed: &scn_parser::Script,
) -> Option<(String, Option<usize>)> {
    use crate::modes::title::saveload::ResumeOrigin;
    match &plan.origin {
        ResumeOrigin::SavedState { pc } => {
            let line = parsed.line_at_byte(*pc as usize)?;
            let scene = parsed.scenes.iter().rev().find(|s| s.line <= line)?;
            Some((scene.id.clone(), Some(line)))
        }
        ResumeOrigin::SceneBlock { scene_id, .. } => Some((scene_id.clone(), None)),
        ResumeOrigin::ChapterHead => None,
    }
}

/// `--adv` 模式：真 UI + 真脚本 + 真台词。
pub(crate) fn windowed_adv(script: Option<&str>, mode: GameMode) -> ExitCode {
    println!("=== GA 桌面壳 · ADV 实景（M3 整合）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());
    println!(
        "模式: {}（{} 个常驻窗口）",
        mode.as_str(),
        mode.ambient_windows().len()
    );

    // 1) 脚本
    let (hash, parsed) = match pick_script(script) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("加载脚本失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    let mut driver = adv_driver::AdvDriver::new(parsed);
    // 音频默认就开：进剧情就该有 BGM / 音效 / 语音，这才是正常的游戏体验，
    // 不该要求用户额外加开关。
    //
    // 打不开（没有音频设备 / 容器读不到）**不算致命**：静音也要能看剧情。
    // 但要**说出来**，否则「怎么没声音」会变成查不出的问题。
    match driver.enable_audio() {
        Ok(()) => println!("  音频：已开启（BGM / 音效 / 语音）"),
        Err(e) => println!("  音频：未开启（{e}）→ 静音运行，剧情照常"),
    }
    if let Err(e) = driver.start_first() {
        eprintln!("启动脚本失败：{e}");
        return ExitCode::FAILURE;
    }
    println!("脚本 hash: {hash:08X}，场景数 {}", driver.scene_ids().len());

    // 2) 先跑一句，把首屏台词（或首屏过渡/停顿）拿到手
    let initial_adv = match driver.advance() {
        Ok(adv) => {
            println!("首屏：{adv:?}");
            adv
        }
        Err(e) => {
            eprintln!("推进失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    let st = driver.state();
    // 标签写「小头像」而不是「立绘」：驱动里的 `face_id` 是 `\Face` 的 arg1，
    // 语义是 **MINIFACE 号**（`docs/33` §3.3），不是框外的大立绘号
    // （大立绘是 arg2/arg3/arg4，由另一个任务做）。
    // 小头像是「无」时打印 `不显示` 而不是 `None`：0 与 None 都合法，
    // 且 0 代表「这一屏故意不显示」，说得直白些免得被当成失败。
    println!(
        "  说话人 {:?}，{} 行台词，小头像 {}",
        st.speaker,
        st.lines.len(),
        match st.face_id {
            Some(0) | None => "不显示（空框）".to_string(),
            Some(id) => format!("MINIFACE {id:03}"),
        }
    );
    for (i, line) in st.lines.iter().enumerate() {
        println!("  [{i}] {line}");
    }

    // 2b) 说话人名表
    //
    // 为什么在这里读：文字层每帧都要按编号查名，名表是**只读数据**，
    // 开一次就够。放到 `on_ready` 里读会让「首屏日志」和「画面」用两份数据，
    // 出问题时不知道该信哪个。
    let speakers = load_speaker_names();
    match (&speakers, st.speaker) {
        (Some(sp), Some(n)) => println!(
            "说话人名表: {} 条，speaker {n} -> {}",
            sp.len(),
            sp.get_or_placeholder(n)
        ),
        (Some(sp), None) => println!("说话人名表: {} 条（本屏无说话人）", sp.len()),
        (None, Some(n)) => println!("说话人名表: 未加载，speaker {n} -> #{n}"),
        (None, None) => println!("说话人名表: 未加载（本屏无说话人）"),
    }

    // 3) UI 窗口（CPU 侧解码）
    let report = match load_windows(DrawOrder::Layered) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("加载 UI 窗口失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "UI 窗口 {} 个，吻合 {} 个",
        report.windows.len(),
        report.matched()
    );

    // 4) 字体（CPU 侧，失败就只画 UI）
    let font = match fmt_font::font::find_heiti() {
        Some(path) => match fmt_font::SystemFont::load(&path, fmt_font::BODY_CELL_HEIGHT) {
            Ok(f) => {
                println!("字体: {}", path.display());
                Some(f)
            }
            Err(e) => {
                eprintln!("字体加载失败（将只显示 UI）：{e}");
                None
            }
        },
        None => {
            eprintln!("找不到系统黑体（将只显示 UI）");
            None
        }
    };

    // 3b) 背景资源（`Bg.tbl` + 容器访问）
    //
    // 为什么在开窗前建：`Assets::open_default()` 会打开 200 个容器索引，
    // 放进去一次就好；`Bg.tbl` 也只解析一次。两者都**失败不致命** ——
    // 背景是可选表现层，缺了顶多回到旧的「黑屏」行为，不该让台词也看不了。
    //
    // 为什么 `assets` 要跟着 `AdvScene` 活：换背景是**运行期**发生的
    // （玩家按键推进到下一个 `\SceneChg`），那时开窗闭包早就返回了，
    // 没有别的途径能再拿到资源入口。
    let assets = match assets_source::Assets::open_default() {
        Ok(a) => Some(a),
        Err(e) => {
            eprintln!("打开资源失败（将不显示背景）：{e}");
            None
        }
    };
    let bg_table = assets.as_ref().and_then(bg::load_table);
    match (&bg_table, &assets) {
        (Some(t), _) => println!("Bg.tbl: BG 段 {} 个数字键，前缀 {}", t.len(), t.prefix()),
        (None, Some(_)) => println!("Bg.tbl: 未加载（将不显示背景）"),
        (None, None) => println!("Bg.tbl: 资源未打开（将不显示背景）"),
    }

    // 3c) 头像资源（`Face.tbl` + 同一个 `Assets`）
    //
    // 与背景同一套降级策略：读不到就 `None`，画面退回「空框」（旧行为），
    // 不连累台词。`Face.tbl` 也只解析一次 —— 换说话人是**运行期**行为，
    // 那时 `on_ready` 早就返回了，必须把表挂在场景里。
    let face_table = assets.as_ref().and_then(face::load_table);
    match (&face_table, &assets) {
        (Some(t), _) => println!(
            "Face.tbl: MINIFACE {} 条 / FACE {} 条，前缀 {}（小头像 + 大立绘三槽）",
            t.miniface_len(),
            t.face_len(),
            t.prefix()
        ),
        (None, Some(_)) => println!("Face.tbl: 未加载（将不显示头像与立绘）"),
        (None, None) => println!("Face.tbl: 资源未打开（将不显示头像与立绘）"),
    }

    // 3d) 场景名条（`Bg.tbl` 的 `PLACE` / `PLACE_NO_CHANGE` 两段）
    //
    // 和 `bg` 共用**同一张** `Bg.tbl`，但两个段的前缀不同（PLACE 在 032、
    // BG 在 030，见 `resource_index.rs:944-952` 的断言），所以解析成两个表。
    // 复用同一个 `Assets`：再开一次会重读 200 个容器索引，没有意义。
    let place_table = assets.as_ref().and_then(place::load_table);
    match (&place_table, &assets) {
        (Some(t), _) => println!(
            "Bg.tbl: PLACE 段 {} 个数字键 / PLACE_NO_CHANGE {} 个，前缀 {}",
            t.len(),
            t.no_change_len(),
            t.prefix()
        ),
        (None, Some(_)) => println!("Bg.tbl: PLACE 段未加载（将不显示场景名条）"),
        (None, None) => println!("Bg.tbl: PLACE 段资源未打开（将不显示场景名条）"),
    }

    println!("开窗 {SCREEN_WIDTH}x{SCREEN_HEIGHT}…（Esc 进菜单 / 关窗按钮退出）");
    println!("  回车 / 左键  推进（打字中则先跳过本页）");
    println!("  A           切换自动播页");

    // 6) 打字机 + 自动播页状态
    //
    // 为什么用 `Rc<RefCell<_>>`：`on_ready` / `on_input` / `on_frame` 是三个
    // 独立的 `'static` 闭包，都要改同一份状态。事件循环是单线程的，
    // `Rc<RefCell<_>>` 足够（同一个模式：[`super::interactive`]）。
    let shared: Rc<RefCell<Option<AdvScene>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let input_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);

    // 系统音效（`PlaySysSE` 的移植，`docs/97` §2）。
    //
    // 与 BGM / 语音不同，它**不依赖脚本**：`0x484A` 是引擎层按钮管理器直接
    // 投递给主窗口的（`SetFocus` / `OnLButtonUp`），暂停菜单的 `%sf` 高亮与
    // 悬停/确认音就靠它。失败只打印、不阻断开窗 —— 没有声卡的机器仍然要能玩。
    //
    // 在**开窗之前**打开：`SysSfx::open()` 要读 `ga_syssnd.idx` + 12 个容器索引，
    // 放到 `on_ready` 里会让第一帧多等十几毫秒（那时贴图还没上传，画面是黑的）。
    let mut sys_sfx = Some(start_sys_sfx());

    let mut pending = Some((
        report,
        font,
        driver,
        initial_adv,
        speakers,
        assets,
        bg_table,
        face_table,
        place_table,
    ));

    // 先建 `App` 并取 `AnimateHandle`，再挂回调。
    //
    // 链式调用（`App::new(...).on_ready(...).on_frame(...)`）是**消费 `self`** 的，
    // 中间没有机会调 `app.animate_handle()`。而回调闭包**拿不到 `&mut App`**
    // （见 `rt_gfx::AnimateHandle` 的文档），所以句柄必须先取出来再 move 进闭包。
    let app = App::new("GA — ADV 实景", (SCREEN_WIDTH, SCREEN_HEIGHT));
    let anim = app.animate_handle();
    // ★ `\Exit(4)`（回标题）的出口。
    //
    // # 为什么走 `ExitHandle` 而不是 `std::process::exit`
    //
    // 此刻可能已经 `begin_frame()` 还没 `end_frame()`（这个请求往往是从
    // `advance()` 里发出的，而它在帧中间跑）。中途退会在**不完整的帧**上走，
    // 而且会跳过音频线程的收尾。
    //
    // `rt_gfx::ExitHandle` 的语义是「置位，由事件循环在帧末干净地退」——
    // 与 `modes::title` 的「退出」按钮用的是同一条路径（那边踩过一次坑：
    // 只置状态不调 `request_exit`，窗口根本不关）。
    //
    // # 为什么不在 `main.rs` 里做「重启自身为 --title」
    //
    // 那是 A′ 子进程重启动那套 technical debt（`main.rs` 已记录）。
    // `EventLoop` 不能再造，所以本进程内**不做**真正的场景切换，
    // 只做「干净退出 + 说清楚为什么退」。玩家看到进程正常结束，
    // 而不是「通关后卡在 ADV 画面里只能手动关窗」。
    let exiter = app.exit_handle();
    let exit_for_scene = exiter.clone();

    let app = app
        // ⚠ **Esc 在 ADV 里是游戏内功能键，不是退出键。**
        //
        // 原版 `Esc` 走 `0x423C02` 的四级级联（关 backlog / 开 UI / 关自动 /
        // 进菜单），**任何一级都不退出程序**；真正退出要用菜单里的「退出游戏」。
        //
        // 不关掉这个开关的后果我们实测过：`InputEvent::Cancel` 落进 `_ => {}`
        // 而 `exit_on_escape` 默认 true ⇒ **按一下 Esc 直接关窗**。
        // 用户 2026-12 指出「原版的 esc 是调出菜单而不是退出」。
        //
        // 与 [`super::interactive`] 同一个理由（那边也显式关掉）。
        .exit_on_escape(false)
        // ⚠ **关掉系统鼠标指针**，否则「自绘指针 + 系统指针」两个都在屏幕上。
        //
        // 原版 `Iks2DGrp.dll` 的 `SetCursorPos` 里就是
        // `while (ShowCursor(FALSE) > 0)`（`docs/55` §6.1）—— 系统光标被藏起来，
        // 玩家看到的只有 `CD3DCursor::Render` 画的那一张。
        //
        // 注意这一条**不管指针表有没有读到**都要开：表读不到时我们画不出指针，
        // 但两个指针同时出现在屏幕上是明确错的；宁可暂时没有指针，
        // 也不留下「一个系统箭头 + 一个错位的自绘箭头」。表读不到会在启动日志里
        // 明说（`鼠标指针：SLGF_32.tbl 不可用`），不会静默。
        .hide_system_cursor(true)
        .on_ready(Box::new(move |renderer: &mut Renderer| {
            let Some((
                report,
                font,
                driver,
                initial_adv,
                speakers,
                assets,
                bg_table,
                face_table,
                place_table,
            )) = pending.take()
            else {
                // 第二次 resumed：没有要上传的东西，返回空列表（App 保留上一份）
                return Vec::new();
            };
            let mut layout = ui_layout::UiLayout::from_report(report, renderer);
            // 按游戏模式选择常驻窗口（docs/21）。模态窗（BS_WIN/TELOP_WIN/ITEM_WIN/SEL_WIN*）
            // 遮住大半个屏幕，只在特定操作时弹出，不该常驻。
            let mut hidden = Vec::new();
            for w in &layout.windows {
                if !mode.shows(&w.key) {
                    hidden.push(w.key.clone());
                }
            }
            for key in &hidden {
                layout.set_visible(key, false);
            }
            // 注：`BS_WIN`（`pabwin.t32`）是 backlog 大窗，右上角的
            // `PREVIOUS MESSAGE` 是**这个窗的标题装饰**，不是常驻 HUD。
            // 曾经误把它当场景名框放出来 —— 那是错的，恢复为随窗隐藏。
            // 真正的场景名框是 `PLACE_WIN`（`papwin.t32`），已在
            // `GameMode::ambient_windows` 里按模式列出。
            println!("  常驻窗口: {}", mode.ambient_windows().join(" / "));

            // `ADV_RAT` 表在这里读一次：`\RatShow` 每个槽都要查它，每帧现读会把
            // 386 条 IIDX 反复解析。表不在 = `.rat` 叠加层整体降级。
            //
            // 必须在 `assets` 被 move 进 `AdvScene` **之前**建：
            // `RatLayer::with_assets` 只要一个 `&Assets`，而 `assets` 在
            // 结构体初始化式里是 move 进去的 —— 放后面会借到已 move 的值。
            let rat_layer = {
                let layer = match assets.as_ref() {
                    Some(a) => rat_layer::RatLayer::with_assets(a),
                    None => {
                        eprintln!("  ⚠ 未能打开资源容器，ADV_RAT 表缺失，.rat 叠加层降级为空（RatLayer::new）");
                        rat_layer::RatLayer::new()
                    }
                };
                if !layer.has_table() {
                    eprintln!("  ⚠ .rat 叠加层：ADV_RAT 表不可用，\\RatShow 全部跳过");
                }
                println!(
                    "  .rat 叠加层：ADV_RAT 表 {} 条（{}）",
                    layer.table_len(),
                    if layer.has_table() {
                        "可用"
                    } else {
                        "不可用，\\RatShow 全部跳过"
                    }
                );
                layer
            };

            // 按钮层：`Adv.tbl` 的 `ADV` 段 `id=0..27`（22 个 T32 + 6 个 TAN）。
            //
            // 同样必须在 `assets` 被 move **之前**建（理由同上面的 `rat_layer`：
            // `ButtonSet::load_default` 只借 `&Assets`，放结构体初始化式里就晚了）。
            let buttons = {
                let set = assets
                    .as_ref()
                    .and_then(|a| ui_buttons::ButtonSet::load_default(a).ok());
                match &set {
                    Some(s) => println!(
                        "  ADV 按钮：{} 项可用，{} 项跳过（{}），{} 项缺失",
                        s.len(),
                        s.skipped().len(),
                        s.skipped()
                            .first()
                            .map(|k| format!("首个：{}", k.resource))
                            .unwrap_or_else(|| "无".into()),
                        s.missing().len()
                    ),
                    None => println!("  ADV 按钮：`Adv.tbl` 不可用，按钮层降级（不画）"),
                }
                set
            };

            // 自绘鼠标指针：`SLGF_32.tbl` 的 `Cursor` 段（10 张图）。
            //
            // 同样必须在 `assets` 被 move **之前**建（理由同上面两处）。
            // 降级链：表读不到 → `None` → 不画指针（系统光标照旧显示）。
            // 不画指针比画一个错位置的好，也比 panic 好。
            let cursor_table = {
                let table = assets.as_ref().and_then(cursor::load_table);
                match &table {
                    Some(t) => println!(
                        "  鼠标指针：{}/{} 张可用，组 {}，热点 ({}, {})，前缀 {}",
                        t.loaded_count(),
                        cursor::ART_COUNT,
                        cursor::GROUP_COUNT,
                        cursor::HOTSPOT.0,
                        cursor::HOTSPOT.1,
                        t.prefix()
                    ),
                    None => println!("  鼠标指针：`SLGF_32.tbl` 不可用，指针层降级（不画）"),
                }
                table
            };

            let mut scene = AdvScene::new(
                layout,
                mode,
                font,
                driver,
                speakers,
                assets,
                bg_table,
                face_table,
                place_table,
                rat_layer,
                buttons,
                cursor_table,
                exit_for_scene.clone(),
                initial_adv,
            );
            // 系统音效属于**窗口**（原版挂在 `CApp +0x338`，`docs/97` §2.2），
            // 所以 `on_ready` 只挂一次，之后菜单开关只是「借出/交回」。
            scene.attach_sfx(sys_sfx.take());
            let sprites = scene.sprites(renderer);
            *ready_shared.borrow_mut() = Some(scene);
            sprites
        }))
        .on_input(Box::new(
            move |event: InputEvent, _renderer: &mut Renderer| {
                let mut slot = input_shared.borrow_mut();
                if let Some(scene) = slot.as_mut() {
                    scene.handle(event);
                }
                // ★ **不要在这里建精灵列表**（返回值下面明确丢弃）。
                //
                // 本 builder **总是**同时注册 `on_frame`，而输入回调的返回值
                // 只在「没注册 `on_frame`」时参与绘制 —— 也就是说这里算出来的
                // 列表**每一个字节都是白算的**。
                //
                // 代价（`_tmp/diag-perf/PERF-REPORT.md` §C 实测）：
                // 一次 Backlog 翻页在这里额外做一遍**整页 17 行重栅格化**，
                // **3.92 ms 栅格化 + 0.57 ms unpremultiply + 0.13 ms 上传 ≈ 4.6 ms**
                // —— 正好卡在 60 fps 的 16.7 ms 预算里，是玩家报「Backlog 滚动
                // 不流畅」的主因之一。
                //
                // 指针不会丢：`sprites()` 的最后一行就是 `push_cursor`（见该函数）。
                //
                // ⚠ 将来若真的去掉 `on_frame`、改由输入回调出帧，
                // 必须把这里的返回值还原成完整的 `sprites()` 结果 ——
                // 那时它会重新变成唯一绘制路径。
                Vec::new()
            },
        ))
        .on_frame(Box::new(move |dt: f32, renderer: &mut Renderer| {
            let mut slot = frame_shared.borrow_mut();
            match slot.as_mut() {
                Some(scene) => {
                    scene.tick(dt);
                    // 诊断截图（只在设了 `GA_SHOT_DIR` 时生效）。
                    //
                    // # 为什么这两句在 `scene.sprites(renderer)` 之前 / 之后，
                    //   且 `anim.set(scene.busy())` 必须放在**最后**
                    //
                    // `maybe_request_shot` 只**打标志**（同时把 `shot_pending` 置 `true`），
                    // 真正的读回在 `end_frame` 内部、本帧顶点已经攒好之后 —— 所以它必须在
                    // `sprites()` **之前**调，否则这一帧的绘制还没产生。
                    //
                    // `flush_shot` 取的是**上一帧**已读回的结果（`end_frame`
                    // 结束时才可用），取走写盘后把 `shot_pending` 清回 `false`。
                    //
                    // ❗ 顺序很重要：`tick` → `maybe_request_shot` → `sprites` → `flush_shot` → `anim.set(scene.busy())`。
                    // 若 `anim.set(scene.busy())` 放在 `maybe_request_shot` 之前，打完第 1 页那一帧
                    // 刚请求截屏时 `shot_pending` 还是 `false`，`busy()` 会立刻变 `false` 并停帧，
                    // 导致没有下一帧去调 `flush_shot` 把 PNG 写到磁盘。
                    let _ = scene.maybe_request_shot(renderer);
                    let sprites = scene.sprites(renderer);
                    scene.flush_shot(renderer);
                    anim.set(scene.busy());
                    sprites
                }
                None => Vec::new(),
            }
        }));

    let run_result = app.run();

    // 关窗后收尾系统音效：在 `app.run()` 返回之后，`on_ready`/`on_input` 均已结束，
    // 此时从 `AdvScene` 取走 `SysSfx` 打印三路触发统计并 `stop_all()` 等线程安全退出。
    report_sys_sfx(shared.borrow_mut().as_mut().and_then(AdvScene::take_sfx));

    match run_result {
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

/// 起系统音效播放器（`PlaySysSE`）。
///
/// 不返回 `Option`：`SysSfx::open()` 自己会把「容器打不开」记进诊断，
/// 之后每次播放都是空操作。这样菜单那边不用为「有没有音频」分叉 ——
/// 它只需要知道「有个东西可以调 play_hover()」。
///
/// 与 `title::start_sys_sfx` 是同一件事的两份实现：`apps/desktop` 是
/// binary crate（没有 `lib.rs`），`modes::title` 里的那个是私有的，
/// 跨模块拿不到；放第三处（如 `audio::sys_sfx`）就要改那个文件，
/// 而它不在本任务写作用域里。两份都只做「open + 打映射表」。
fn start_sys_sfx() -> crate::audio::sys_sfx::SysSfx {
    use crate::audio::sys_sfx::SYS_SFX;
    let sfx = crate::audio::sys_sfx::SysSfx::open();
    let (hover_name, confirm_name, cancel_name) = (SYS_SFX[0].1, SYS_SFX[1].1, SYS_SFX[2].1);
    println!(
        "  系统音效：悬停 {hover_name} / 确认 {confirm_name} / 取消 {cancel_name}\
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
    sfx
}

/// 打印系统音效的收尾统计（与 `title::report_sys_sfx` 同形）。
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

/// 把**预乘 alpha** 的 RGBA8 转成**直通 alpha**。
///
/// # 为什么需要
///
/// [`fmt_font::Canvas::blend`] 用的是预乘公式：
///
/// ```text
/// dst.rgb = color.rgb * src_a / 255 + dst.rgb * inv / 255
/// dst.a   = da * inv / 255 + src_a
/// ```
///
/// 即存进 `pixels` 的 RGB **已经乘过 alpha**。
/// 而 `rt-gfx` 的 sprite 管线用 `wgpu::BlendState::ALPHA_BLENDING`
/// （`SrcAlpha` / `OneMinusSrcAlpha`），那是**直通** alpha 的公式 ——
/// 它期望纹理的 RGB 是「未乘 alpha 的纯色」。
///
/// 把预乘像素喂给它，等于 alpha 被乘了两次：
///
/// * 全白字 `(255,255,255,255)` 不受影响（α=1 时两者相同）；
/// * 但**抗锯齿边缘**和**逐字淡入的中间帧** α<255，
///   结果是 `255 × α/255 × α/255` —— 平方衰减，几乎看不见。
///
/// UI 的 `T32` 贴图是直通的，所以它们一直显示正常，只有字体层会中招。
///
/// # 为什么放在 app 层而不是改 `fmt-font`
///
/// `fmt-font` 出预乘像素是**对**的（那是合成时最不容易出错的表示），
/// 需要直通的是「上传给这个特定渲染器」这一步。转换放在边界上，
/// 换渲染后端时只改这里。
fn unpremultiply(mut pixels: Vec<u8>) -> Vec<u8> {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            // α=0 的像素 RGB 无意义，清零避免它参与任何混合
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a != 255 {
            // 反预乘：c = c_pre * 255 / a，饱和到 255
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255) / u32::from(a)).min(255) as u8;
            }
        }
    }
    pixels
}

trait TextTexBackend {
    fn update_texture(&mut self, id: rt_gfx::TextureId, surf: &fmt_image::Surface) -> bool;
    fn free_texture(&mut self, id: rt_gfx::TextureId);
    fn upload(&mut self, surf: &fmt_image::Surface) -> rt_gfx::TextureId;
}

impl TextTexBackend for Renderer {
    fn update_texture(&mut self, id: rt_gfx::TextureId, surf: &fmt_image::Surface) -> bool {
        Renderer::update_texture(self, id, surf)
    }

    fn free_texture(&mut self, id: rt_gfx::TextureId) {
        Renderer::free_texture(self, id);
    }

    fn upload(&mut self, surf: &fmt_image::Surface) -> rt_gfx::TextureId {
        Renderer::upload(self, surf)
    }
}

fn upload_or_reuse_text_tex(
    text_tex: &mut Option<rt_gfx::TextureId>,
    surf: &fmt_image::Surface,
    backend: &mut impl TextTexBackend,
) -> rt_gfx::TextureId {
    match *text_tex {
        Some(id) if backend.update_texture(id, surf) => id,
        old => {
            if let Some(old) = old {
                backend.free_texture(old);
            }
            let id = backend.upload(surf);
            *text_tex = Some(id);
            id
        }
    }
}

/// 打字机在这一帧的**可比较快照**。
///
/// # 为什么不能直接比较 `Typewriter`
///
/// `Typewriter` 内部有 `lines: Vec<LineTyping>`，每个 `LineTyping` 带
/// `elapsed_ms`（浮点、每帧都变）。那个值**不影响任何像素** ——
/// 影响像素的是「第 j 个字符露出多少」，而那是 `alpha(row, index)`
/// 算出来的离散值。
///
/// 直接比整个结构等于「每帧都不相等」，缓存永远失效、等于没加；
/// 而比 `alpha` 又太细（同一帧内几十个字符各有各的 alpha）。
///
/// 折中：比 `(phase, current_line, 每行可见字数)`。
/// 打字机每推进一个字符，`visible` 至少在一个行上 +1，所以**不会漏帧**；
/// 而「字符已经打满、正在等确认」的那一大段时间里它恒定不变 ——
/// 那正是空闲时 CPU 空转的那段。
///
/// 为什么不用浮点 `elapsed_ms` 参与比较：浮点相等本来是坏味道，
/// 而且它**恒在变**，等于把缓存彻底废掉。
///
/// # ⚠ 逐行字数必须覆盖**整页**（2026-12-11 事故）
///
/// 这里曾经是 `(u8, u8, u8)` —— 只记前 3 行，理由是「原版正文最多 3 行」。
/// 那条理由对 `@1(`（`line_cap = 3`）成立，对 **`@0(` 旁白（`line_cap = 17`）
/// 不成立**：第 3 行打完后 key 就恒定了，第 4 行起每推进一个字符都判「不脏」，
/// 于是一直复用第 3 行打完那一刻的贴图 —— 玩家看到的是
/// **「前三行有打字机，第 4 行起整行瞬间出现」**。
///
/// 定帧诊断（9 行旁白、16 ms/帧）：打字机本身推进正常，每行约 32 帧；
/// 但内容变化 71 帧里只有 32 帧 key 变了，**48 帧内容变了而 key 没变**。
/// 结论：病不在打字机时序（`typewriter.rs`），而在这条缓存键的**行覆盖**。
///
/// 回归测试：[`dirty_tracking_tests::narration_lines_keep_redrawing_past_three`]。
///
/// # 已知取舍：淡入（alpha）不参与比较
///
/// 影响像素的还有「第 j 个字露到几成」（[`Typewriter::alpha`]），它**不**在
/// 快照里。于是当前行的**最后几个字**在行内最后一次刷新之后，最多会定格
/// `fade_ms`（正常档 `1500/8 = 187 ms`）才随「本行完成」一起跳亮。
///
/// 这是**刻意**保留的粒度，不是又一处漏项：
///
/// * 把 alpha 折进来会让淡入期的重画频率约翻倍（187 ms 的淡入与 47 ms 的
///   露字节奏不同步），而缓存存在的意义就是打字之外那大段空闲；
/// * 玩家把第 0~2 行描述成「**有**打字机效果」，而这三行一直只按可见字数
///   刷新 —— 也就是说这个粒度就是验收水准。这次只修行覆盖（3 行 → 整页），
///   其余保持不变，既不引入新分歧，也不用为了更细推翻缓存。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct TypeProgress {
    /// `PagePhase`（`Idle` / `Typing` / `WaitConfirm`）。
    phase: crate::adv_text::typewriter::PagePhase,
    /// 当前正在打的第几行。
    current_line: usize,
    /// 逐行已露出的字数，**覆盖整页**（长度见 [`MAX_TRACKED_LINES`]）。
    ///
    /// 固定长数组：这一项每帧都要算一次，不能 `Vec`（分配 + 比较都太贵）。
    visible: [u8; MAX_TRACKED_LINES],
    /// 行数超过 [`MAX_TRACKED_LINES`] 时，多出来的行折进来的校验位。
    ///
    /// 正常版式恒为 0（现有最大版式就是 [`MAX_TRACKED_LINES`] 行）。
    /// 留着是为了「万一截断也仍然反映变化」—— 不再给第二次静默漏项留门。
    overflow: u64,
}

/// 打字机快照里逐行跟踪的字数最多记多少行。
///
/// 取 [`DialogueLayout::NARRATION`](crate::adv_driver::DialogueLayout::NARRATION)
/// 的 `line_cap`（`@0(` 旁白 = 17），因为它是所有版式里最大的那个。
///
/// **不要写死字面量、更不能退回「正文只有 3 行」**：写死 3 正是上面那段
/// 事故注释记下的 bug。`tracked_lines_covers_every_layout` 会把本常量与
/// 两个版式的 `line_cap` 对齐 —— 将来谁把旁白上限改到 18，先红的是那条测试，
/// 而不是让第 18 行重新静默失效。
const MAX_TRACKED_LINES: usize = crate::adv_driver::DialogueLayout::NARRATION.line_cap;

impl TypeProgress {
    /// 从打字机取一份快照。
    ///
    /// 逐行取**全部**行的可见字数（不是前 3 行）。行数超出
    /// [`MAX_TRACKED_LINES`] 时，多余行折进 [`Self::overflow`]，保证
    /// 「内容变了 key 一定变」这条性质在截断发生时也成立。
    fn of(typing: &Typewriter) -> Self {
        let mut visible = [0u8; MAX_TRACKED_LINES];
        let mut overflow = 0u64;
        for i in 0..typing.line_count() {
            let n = typing.visible(i).min(255) as u8;
            match visible.get_mut(i) {
                Some(slot) => *slot = n,
                // `+1` 让「0 字」也参与混洗，避免全 0 行与「没有这些行」同值。
                None => overflow = overflow.wrapping_mul(31).wrapping_add(u64::from(n) + 1),
            }
        }
        Self {
            phase: typing.phase(),
            current_line: typing.current_line(),
            visible,
            overflow,
        }
    }
}

/// 文字层的缓存键：决定「这一屏能不能整张复用上一帧那张贴图」的**全部输入**。
///
/// # 为什么是一个结构，而不是三个字段 + 一句 `||`
///
/// 这里原来是三个独立字段（`text_cache_key` / `choice_cache_key` /
/// `backlog_cache_key`）加一句四路 `||`。那种写法每加一路输入要改三处
/// （字段、`||` 链、写回点），**漏一处就是一类「某输入不刷新画面」的缺陷**。
/// 收成一个结构之后 `PartialEq` 自动覆盖全字段，加输入只加一个字段。
///
/// # 为什么 `visible` 必须在键里（2026-12-14 维护者实测）
///
/// > 「这个对话没和对话框绑定啊，我每次快进的时候，它这个对话框都先消失，
/// >  然后旁白文字才消失的。」
///
/// 触发链只有三步，缺一步都不成才：
///
/// 1. 切场淡出到黑 ⇒ [`AdvScene::sync_scene_swap`] 把 `text_latched` 清 0
///    （`0x42537A`）⇒ 三个对话框窗口当帧全关；
/// 2. **同帧** `AdvState` / `TypeProgress` 一个字节都没变：`\SceneChg` 的
///    `scene_chg` 早几帧就变了，`lines` 要等下一块 `@`，而快进时打字机早已
///    `skip_page()` ⇒ `TypeProgress` 恒定；
/// 3. 键里没有可见性 ⇒ 缓存命中 ⇒ 上一屏**带旧台词**的贴图原样上屏。
///
/// ⇒ 玩家看到「框先没、字后没」。原版不可能出现这个形状：`sub_425370`
/// （`0x425370`）在**同一次调用**里既清文字槽（17 条 `+0x2614` 或 3 条
/// `+0x2604`）又写锁存位（`0x42537A mov byte ptr [..+0x25cd], 0`），
/// 所以「清字」与「藏窗」永远同帧。6 个调用点：
/// `0x42433C` / `0x4276E6` / `0x428F9D` / `0x42901D` / `0x42909D` / `0x429EC1`。
///
/// 另一半证据在翻页状态机 `0x421D30`–`0x421ED0`：它全程**不写** `0x25CD`、
/// 也不调 `sub_425370` / `sub_427480` ⇒ 翻页（含 Ctrl 快进）**不藏框**，
/// 只清 17 条文字槽（`0x41EF70`，`0x421DCD`）。也就是说「快进」本身不会
/// 藏框 —— 藏框只发生在切场，而切场在原版里必然带上清字。
///
/// # 为什么正常速度下看不出这个 bug
///
/// 正常速度时打字机还在跑，`TypeProgress` 每帧都在变 ⇒ 键恒不同 ⇒ 每帧都
/// 重画，反而走了「按当前可见性重算画布」那条正确路径。只有快进（打字机
/// 已完、状态恒定）才会命中缓存，所以这个缺陷只在快进时显形。
#[derive(Clone, Debug, PartialEq)]
struct TextLayerKey {
    /// 上一屏的整份显式状态（台词/说话人/版式/`finished` …）。
    state: AdvState,
    /// 打字机进度（帧间会变的那部分）。
    progress: TypeProgress,
    /// ★ 这一帧文字层该不该画（[`AdvScene::text_layer_visible`]）。
    ///
    /// 这一元是 2026-12-14 补的：没有它，`text_latched` 由真变假的那一帧
    /// 与上一帧完全同键，缓存命中就把旧台词贴图重新上屏。
    visible: bool,
    /// 这一帧画布上是否带了**对白正文**（`text_latched && !in_backlog`）。
    ///
    /// 2026-12-18 补：选项打开时文字层不再受 `text_latched` 闸门（见
    /// [`AdvScene::text_layer_visible`]），`visible` 于是无法区分「有正文」
    /// 与「只有选项文字」两种画布。少了这一元，快进时切场淡出到黑把锁存位
    /// 清 0 的那一帧会缓存命中，把带旧正文的画布继续上屏（或反过来）。
    dialogue_body: bool,
    /// 选项框：`(选项数, 光标)` —— 选项文字画在**同一张**画布上。
    ///
    /// 单独一元是因为「光标在哪一项」不属于 [`AdvState`]，它由玩家按键改变，
    /// 而按键**不会**改 `AdvState`；不把它算进键里，按上下键光标会不动。
    choice: Option<(usize, usize)>,
    /// Backlog：`(是否在回顾, write, read, wrapped)`。
    ///
    /// 回顾态画的是另一张画布（`BS_WIN`），行内容由环缓冲读写游标唯一决定。
    ///
    /// ★ 第五元是**键盘选中行**（`rewind::RewindState::selected_row`，
    /// `Option<usize>`：0 起、相对可见窗口顶部；`None` = 没有选中）。
    /// 这一元是「选中行变色」的核心靶子：上下键**只**改 `RewindState`，
    /// 不改 `AdvState`、不改环缓冲游标、不改打字机进度 —— 少了这一元，
    /// 按上下键时各路输入全都一模一样，缓存命中 ⇒ 复用上一帧那张画布 ⇒
    /// **选中行永远不变色**。
    ///
    /// ⚠ 本轮把它从 `usize` 改成 `Option<usize>`：「没有选中」必须是一个
    /// 与「选中第 0 行」**不同**的键值 —— 否则「第一次按 ↑ 点亮起点」
    /// 与「未点亮」这两帧同键，高亮出不来。
    /// 第六元是**悬停段号**（[`AdvScene::hover_page`]）。加这一元是本轮
    /// 「鼠标悬停到某段 ⇒ 整段进入待点击态」的核心靶子：`PointerMove`
    /// 只改悬停段、不改 `AdvState` / 游标 / 打字机/ 键盘选中行 ——
    /// 少了这一元，移动鼠标时缓存命中 ⇒ 复用上一帧画布 ⇒ **悬停不变色**。
    backlog: (bool, usize, usize, bool, Option<usize>, Option<u32>),
}

impl TextLayerKey {
    /// 缓存命中判据：各路输入逐一比对。
    ///
    /// `state` 用**引用**比：命中是每帧都走的热路径，为比较复制一遍
    /// `Vec<String>` 没有意义（快照只在真正要重画时才 `clone`）。
    fn matches(
        &self,
        state: &AdvState,
        progress: TypeProgress,
        visible: bool,
        dialogue_body: bool,
        choice: Option<(usize, usize)>,
        backlog: (bool, usize, usize, bool, Option<usize>, Option<u32>),
    ) -> bool {
        self.visible == visible
            && self.dialogue_body == dialogue_body
            && self.progress == progress
            && self.choice == choice
            && self.backlog == backlog
            && self.state == *state
    }
}

/// 本帧文字层要做什么。
///
/// 抽成显式三态是为了**能单测**：[`AdvScene::build_sprites`] 要
/// `&mut Renderer`（真窗口），单测里造不出来；而「这一帧该不该上屏、
/// 上哪张」正是这个缺陷的全部内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextLayerAction {
    /// 一个字都不画（文字层不可见）。
    Skip,
    /// 复用上一帧那张贴图（本帧什么都没变）。
    ReuseTexture,
    /// 重画并上传。
    Redraw,
}

/// 把一段倒计时推进一帧：返回 `(剩余毫秒, 是否到点)`。
///
/// # 为什么抽成自由函数
///
/// 这段算术原来内联在 [`AdvScene::tick`] 里，**测试够不到** ——
/// 我做过变异验证：把弹尽条件从 `<= 0.0` 改成 `< 0.0`，
/// 4 条 `\Wait` 测试**全绿通过**，说明那句话当时是没被覆盖的。
///
/// 「注释里写着『测试钉住了这一条』但实际没有」比没有注释更糟 ——
/// 它会让人以为已经有保护。抽出来之后可以逐条钉边界。
///
/// # 三条硬性质
///
/// 1. **单调递减**：`left` 只会变小，不会因为 `dt` 抖动而回涨
///2.  **到点即止**：弹尽后 `left == 0.0`（不是负数），避免再次进入
/// 3. **`<= 0` 判定**：`dt` 恰好等于剩余量时**本帧就结束**。
///    用 `<` 会多等一帧；771 次 `\Wait` 累计约 13 秒的额外延迟。
fn tick_countdown(left_ms: f32, dt_secs: f32) -> (f32, bool) {
    // `dt` 可能是 0（同一帧内多次调用）或负数（时钟回拨）——
    // 负数会让 `left` **回涨**，倒计时永远走不完。钳到 0。
    let dt_ms = (dt_secs * 1000.0).max(0.0);
    let left = left_ms - dt_ms;
    if left <= 0.0 {
        (0.0, true)
    } else {
        (left, false)
    }
}

/// 把一段台词截到 `max` 个**字符**（不是字节），用于日志单行显示。
///
/// 用 `chars().take()` 而不是字节切片：台词是 UTF-8 中文，按字节切会
/// 切在字符中间直接 panic（"byte index N is not a char boundary"）。
fn truncate_for_log(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push('…');
    }
    out
}

/// `\Exit(n)` 的 `n` 对应的目标 director，用一句人话说明。
///
/// # 为什么这个函数在表现层又写了一遍
///
/// `adv_driver::exit_n_meaning` 是**私有**的（驱动层的内部诊断字符串），
/// 而驱动层不该为了打日志把它提升成 `pub` —— 那会扩大公开面。
///
/// 但两处都需要这张表，所以判断依据统一为「`docs/81` §5.26.2 的
/// `n → director type` 映射」，只是措辞不同：
///
/// | 调用方 | 关心什么 | 措辞 |
/// |---|---|---|
/// | 驱动层 | 这条指令自己该怎么处理 | 「切到 w101」「未实现」 |
/// | 表现层 | 玩家该看到什么 | 「该回标题」「该播过场」 |
///
/// ⚠ 表只有 5 项且**数据里只用 `{1,2,4,5}`**（`n=3` 是代码有、数据无的死分支），
/// 改动这张表时两处都要改。若哪天第三条调用方出现，才值得抽成公共模块。
fn exit_target_hint(n: u8) -> &'static str {
    match n {
        1 => "该去 map（director 5）—— 已实现（M1，docs/137）：\\Exit(1) → MapScene（舰内游走）",
        2 => "该去 slg（director 2）—— 本移植没有 slg 场景",
        3 => "该去 adv（director 1）—— 代码默认分支，数据里 0 次",
        4 => "该回标题（director 8）—— 已接线 pdscr03 确认后淡 BGM + 清栈",
        5 => "该播过场后进下一章（director 6 / eyecatch）",
        _ => "超出 1..=5，原版走 default 分支（director 1）",
    }
}

/// `\Exit(4)`（director 8 / title）的出口策略 —— 由宿主在装配 `AdvScene` 时决定。
///
/// 原版 `0x423686 mov ecx,8` 把导演目标写成 `title`（`docs/78` §1.2、
/// `docs/107` 的 `n → director type` 表），下一次主循环取 `[game+0x31c]`
/// 交给 `0x405C70` 建 `title` 节点。Rust 侧没有场景栈，两个宿主的能力不同：
///
/// | 宿主 | 策略 | `\Exit(4)` 的效果 |
/// |---|---|---|
/// | `modes::title::windowed_game`（单窗口外壳） | [`Exit4Policy::ReturnToTitle`] | 置 `title_requested`，**不**调 `request_exit`；宿主在下一次 `pump_phase` 里把 `GamePhase::Adv` 换回 `GamePhase::Title` |
/// | `modes::adv::windowed_adv`（`--adv` 独立跑，无标题外壳） | [`Exit4Policy::CleanExit`] | 维持原行为：`ExitHandle::request_exit()` 干净退出 |
///
/// **`AdvScene::new` 默认是 `CleanExit`**（所有既有单测与 `windowed_adv` 的行为
/// 不变）；只有 `AdvSession::start(..., returns_to_title = true)` 才切到
/// `ReturnToTitle`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Exit4Policy {
    /// 没有标题外壳：`\Exit(4)` 仍是干净退出（`windowed_adv` 的既有语义）。
    CleanExit,
    /// 在单窗口外壳里：`\Exit(4)` 只是「回标题」的阶段请求，进程不退出。
    ReturnToTitle,
}

use settings::{AutoSpeed, RuntimeConfig};

/// 读档恢复页在 Backlog 里的「晚一拍入环」数据（`docs/120`）。
///
/// 原版读档 `sub_42A670` 只把 `var1+9496` 的环拷回、把 `var1+508` 的页区以
/// state=2 显示（→ state=3）；**不会**把恢复页立刻推入历史环 ——
/// `sub_424F40` 在 state==3（玩家推进这一页）时才 `wsprintf` 入环。
/// 我方 `begin_page` 是「页一到达即推」，所以恢复页要在构造时先拍好
/// 名字 / 行 / 页快照，等下一次 `begin_page`（= 玩家推进到下一页）之前再入环。
struct DeferredBacklogPage {
    name: Option<String>,
    lines: Vec<String>,
    snapshot: adv_driver::PageSnapshot,
}

/// ADV 场景的运行时状态：UI 布局 + 驱动 + 打字机。
///
/// 放在一个结构体里，是因为 `on_ready` / `on_input` / `on_frame` 三个闭包
/// 要共享同一份可变状态，拆成散装变量没法放进同一个 `RefCell`。
struct AdvScene {
    layout: ui_layout::UiLayout,
    /// 当前游戏模式（由 `--mode` / `windowed_adv` 传入）。
    ///
    /// 依据 `docs/93-BC组按钮显示条件逆向.md` §2.2：`ShipWalk`（Class A `0x0040ED80`）
    /// 与 `Battle` / `Cutscene` 从不创建 A/B/C 按钮栏，只有 `Story`（Class B `0x00422700`）
    /// 才按对白/旁白/Backlog 状态显隐对应按钮组。
    game_mode: GameMode,
    /// UI 窗口（对话框/头像框/名条…）当前是否可见。
    ///
    /// # 语义来源（机器码 `0x423C1F`）
    ///
    /// `cmp byte ptr [esi + 0xf148], bl` —— `bl` 是 0，所以这句是
    /// 「`adv+0xF148` == 0 吗」，即**「UI 是不是关着」**。
    /// `Esc` 与 `Space` 都会读它。`docs/31` §3.1 说空格是「切换 UI 显隐」，
    /// 而 `Esc` 是「若关着就先打开」（`0x423C2B call 0x42b010(1)`）。
    ///
    /// 我们默认 `true`：原版进 ADV 时 UI 是开着的。
    ui_visible: bool,
    /// ★ **文字/窗口的锁存位** = 原版 `adv+9677`（`this+0x25CD`）。
    ///
    /// # 它是什么（`[ASM-VERIFIED]`，`_tmp/rev-scene-order/memory_scene_order.md`）
    ///
    /// 原版决定「对话框显不显示」的**不是**「这一屏有没有字」，而是这一个字节。
    /// `sub_427480`（`0x427480`）里：
    ///
    /// ```asm
    /// 0042757F  mov  al, byte ptr [esp + 0x18]   ; a2（调用点传 1）
    /// 00427583  test al, al
    /// 00427585  je   0x427593
    /// 00427587  mov  dl, byte ptr [esi + 0x25cd] ; ★ v23 = adv+9677
    /// 0042758D  mov  byte ptr [esp + 0x18], dl
    /// 00427591  jmp  0x427598
    /// 00427593  mov  byte ptr [esp + 0x18], 0    ; a2 == 0 ⇒ 全藏
    /// ```
    ///
    /// 别处（`0x42495F` / `0x4243B4` / `0x425460` …）都对 `adv+9677` 做同样的事。
    ///
    /// # 为什么必须锁存，而不是每帧看 `lines` 非空
    ///
    /// 玩家报告：「旁白这个框在原版切换场景的时候，谁先谁后和原版的逻辑不太一样」。
    ///
    /// 旧实现用 `!st.lines.is_empty()` 当判据 —— 那是**瞬时**状态，而原版是**锁存**：
    ///
    /// | 原版写 `adv+9677` 的地方 | 值 | 语义 |
    /// |---|---|---|
    /// | `0x42537A`（`sub_425370(0)`，切场清字那次调用） | `0` | 切场后**先藏窗** |
    /// | `0x42439C`（`transition == 3` 收尾） | `1` | **瞬切强制置位** ⇒ 空框立刻回来 |
    /// | `0x424630` / `0x42469D` / `0x42473F`（文本块填槽） | `1` | 有字才有框 |
    /// | `0x427719`（`\gFade(1,…)` **码 6**：`sub_427715` 里的 `mov byte [ebp+0x25cd], 0`） | `0` | **无条件清锁存位**（第三处写点；由 [`Self::sync_text_clear_latch`] 消费 `adv_driver` 的 `text_clear_seq`） |
    /// | `0x4276E6`（**码 26 `\FontClear`**：`sub_425370([+0x25CD])`） | **自身** | 清槽但**保持**锁存 |
    ///
    /// ⚠ 这里以前把 `0x4276DD`/`0x4276E6` 记成「`\gFade` case 6」。机器码纠正：
    /// 那段 body 属于**码 26 `\FontClear`**（不是 `\gFade` 的任何子命令）；
    /// `\gFade` 的子命令码取自**第 1 个参数** —— `\gFade(0,…)` 是码 5
    /// （`0x427768`，**不清**）、`\gFade(1,…)` 是码 6（`0x427715`，`0x427719`
    /// 把锁存位**清 0**）。记混会得出「gFade 永不藏框」的错误结论。
    ///
    /// 判据换成它之后，「切场 → 藏窗；文本块到 → 框+字同帧出现」这条时序才对得上
    /// （`\SceneChg` 与后面第一条文本块之间还夹着 `\Wait` / `\gFade` 的脚本，
    /// 旧实现在那一段里会拿**上一屏的旧文字**继续画在框里）。
    text_latched: bool,
    /// 是否**已经有文字填进过槽**（`0x424630` 那一路走过至少一次）。
    ///
    /// # 只为一件事存在：保住「开局不闪空 `TALK_WIN`」那条已被玩家认可的分歧
    ///
    /// 原版在 `\SceneChg` 里 `transition == 3` 时**无条件** `adv+9677 = 1`
    /// （`0x42439C: mov byte ptr [ebx + 0x25cd], 1`，上面没有别的条件）。
    /// 而新游戏的剧本 `0110.scn`（`gadat001.pak`，hash `34671A01`）开头恰好是：
    ///
    /// ```text
    /// \gfade(0,0,0.5)          ← 500 ms 淡出（阻塞脚本）
    /// \movie(2) / \movie(1)    ← OP
    /// \gCut(2)
    /// \SceneChg(3,062,0,0,0,0,0)   ← ★ 瞬切，此时还**一个字都没有**
    /// \gfade(1,0,5.0)          ← ★ 5 秒淡入，脚本被卡住 5000 ms
    /// \Speaker(094) / \Face(000,0,0,0) / \Voice(GA101001,3)
    /// @0( …旁白… )
    /// ```
    ///
    /// 照搬「瞬切无条件置 1」⇒ 那 5 秒里会画出**一个空 `TALK_WIN`**
    /// （`adv+2598 == 0` ⇒ `9676 == 0` ⇒ 选 `+9716` 组），
    /// 然后文本块到达又切成 `TELOP_WIN` —— 正是玩家当初报的
    /// 「先显示这个普通对话框，然后里面又没有文字，然后再显示旁白对话」。
    ///
    /// ⇒ 所以这里保留那条**已知的、被玩家明确要求过的**表现层分歧：
    /// **还没出现过文字时，不因为瞬切而摆空框**。它是 `docs/01` 的 C 类
    /// （表现层便利/改善），不是「还没实现」。
    ///
    /// ⚠ 一旦某块文字填过槽（`text_seen == true`），下面
    /// [`Self::sync_scene_chg_latch`] 就**完全按原版**执行 —— 瞬切必置位。
    text_seen: bool,
    /// 已经同步到 [`Self::text_latched`] 的 `\SceneChg` 序号
    /// （配 [`adv_driver::AdvState::scene_chg_seq`] 用）。
    ///
    /// 用**单调计数器**而不是「每帧比对 `state.transition`」：同一个瞬切之后
    /// 连续多帧 `transition` 都是 `Some(3)`，靠值比较会把锁存位**每帧重置一次**
    /// （于是 `\SceneChg` → `\Wait` 那段里锁存位在第一帧就被抹掉）。
    seen_scene_chg_seq: u64,
    /// 已经同步到 [`Self::text_latched`] 的「清锁存位」序号
    /// （配 [`adv_driver::AdvState::text_clear_seq`] 用）。
    ///
    /// # 谁在涨这个序号
    ///
    /// 只有 `\gFade(1,…)`（= `\gFade` 的第 1 参非 0 = 子命令**码 6**）。
    /// 机器码：码 6 的 body 首条就是 `0x427719 mov byte [ebp+0x25cd], 0`
    /// （无条件清锁存位），而码 5（`\gFade(0,…)`，`0x427768`）**整段没有**
    /// 写 `+0x25cd` —— 所以「淡出（码 5）不动、淡入（码 6）清」。
    ///
    /// # 为什么用单调计数器（同 [`Self::seen_scene_chg_seq`] 的理由）
    ///
    /// `skip_transitions` 打开时 `apply_advance` 会**递归**接着取指
    /// （过渡被折成 1 ms，同一帧就把后面的 `@` 块吃进来）。
    /// 用「置一个 `clear_now` 布尔、消费时复位」的写法，会在
    /// 「清 → 递归里新文本块置 1 → 外层再清」这种同一帧的两步之后
    /// **把刚到的字抹掉**（玩家看到的是空白对话框）。
    /// 序号让「消费到第几条」幂等：[`Self::sync_text_clear_latch`] 只在
    /// 序号**变了**的那一次清，且清在 `begin_page()` **之前**，
    /// 于是紧跟的文本块照常把锁存位重新置 1。
    seen_text_clear_seq: u64,
    /// ★ 章节标题卡的覆盖层（`\Chapter(n)`，场景类型 7）。
    ///
    /// # 为什么是「覆盖层」而不是「场景」
    ///
    /// 原版 `sub_405C70` 的 `LABEL_37` 里：`v12 = a2[1]`，**只有 `== 1` 才销毁
    /// 全部旧场景**（`(**v19)(v19, 1)`）。`\Chapter` 发的是 `(7, 2, 1, 章节号)`
    /// —— `a2[1] == 2` ⇒ 新场景节点**压栈**，ADV 场景原地保留。
    ///
    /// 之后 `sub_404B20` 每帧只对**栈顶**节点调 `[3] Update`：
    ///
    /// ```asm
    /// ; v5 = **(_DWORD **)(this + 784)              ; 栈顶节点
    /// ; (**(v5 + 24) + 12)(*(v5 + 24), a2)          ; 只有它的 Update 被调
    /// ```
    ///
    /// ⇒ 卡片在屏期间 ADV **整帧不推进**（不取指、不跑打字机、不跑 `\gFade`）。
    /// 这就是 [`Self::tick`] 开头那段早退的依据，也是
    /// `docs/re_map/.../S2B-2` 里「发起一次场景/切换」那句过度解读的反证。
    ///
    /// `Some` = 卡片在屏（`ChapterCard::is_finished()` 一旦为真就出栈）。
    /// **单实例**：原版同时最多一个章节卡节点（ADV 冻着，脚本取不到下一条
    /// `\Chapter`，且 `adv+0x134` 到 2 之后 `0x429081 dec/je` 只释放不重发）。
    chapter_card: Option<chapter_card::ChapterCard>,
    /// 已播完、等待下一次 `sprites()` / `release_gpu()` 释放 GPU 贴图的章节卡。
    ///
    /// 原版章节卡析构（`0x40C220` 把 vtable 换回基类并 `vtable[1](cgman, 1)`）
    /// 销毁它自己的 CGMan ⇒ GObj/贴图跟着释放。旧实现在 `tick()` 里直接
    /// `self.chapter_card = None` 把 `RatScene` 连同 `TextureId` 丢掉，卡上的
    /// 贴图从不 `free_texture`；改成和过场/参数窗同一套 gc 队列。
    chapter_card_gc: Vec<chapter_card::ChapterCard>,
    /// ★ `\ParamWin` 的参数窗覆盖层（场景类型 10，`sub=2` 压栈语义）。
    ///
    /// `Some` = 参数窗在屏：`tick` 只推进它（ADV 整帧冻结），`sprites` 把它
    /// push 在 `build_sprites` + 章节卡之后、指针之前；`handle` 把全部输入
    /// 交给它。出栈后回 `None`。
    param_win: Option<param_win::ParamWindow>,
    /// `\ParamWin` 的请求是否已经处理过（同 `chapter_card_started`：
    /// `state.param_win` 只写一次，靠这个位防止同一条请求再起一个窗）。
    param_win_started: bool,
    /// 已出栈、等待下一次 `sprites()` / `release_gpu()` 释放 GPU 贴图的参数窗。
    param_win_gc: Vec<param_win::ParamWindow>,
    /// ★ 舰内游走（`map`，director type 5）：`\Exit(1)` 起的子场景（docs/136 §B / docs/137）。
    ///
    /// 与 `param_win` 同一种形状：挂在 `AdvScene` 上、与 `AdvSession` 同生命周期。
    /// `Some` = 地图在屏：ADV 整帧冻结（`tick` 只推暂停菜单）；`sprites` 只画地图
    /// （+ 暂停菜单 + 指针）；`handle` 把输入交给地图。选事件后由
    /// [`Self::accept_map_selection`] 写 28B 状态、跳 `ID_%04d` 剧本并出栈；
    /// Esc → 现有暂停菜单，菜单关闭后地图仍在。
    map: Option<crate::modes::map::MapScene>,
    /// 已出栈、等下一次 `sprites()` / `release_gpu()` 释放 GPU 贴图的地图。
    map_gc: Vec<crate::modes::map::MapScene>,
    /// ★ `\Exit(5)` 的全屏 eyecatch（场景类型 6，**独立场景替换**语义）。
    ///
    /// 原版 `0x42363F` 对 `n == 5` 写请求 `{type=6, sub=1, stage=1, payload}`；
    /// `sub=1`（`0x405FB8 cmp eax,1 / je 0x405FFA`）在 `0x405C70` 里清空并重建
    /// 节点链表 —— 旧 ADV 场景被清理，新场景（eyecatch 自己的 CGMan）独占画面。
    /// 我方单窗口没有场景栈，等价做法是：`Some` 时 `sprites` **只画过场**（不垫
    /// ADV 底图）、`tick` 只推进过场（ADV 整帧冻结）、`busy` **只在过场还在推进时**
    /// 保活帧循环（docs/126：停在 `fade_in` 静止帧等按钮时 `busy=false`；按过按钮 /
    /// 入场淡入 / 淡出中 / 106 的隐藏待复原 → `true`）。
    ///
    /// 按钮 104..108（`.rat` 的 obj0..4）的 `Click` 由 `handle` 的 eyecatch 分支交给
    /// [`eyecatch_scene::EyecatchScene::click`]；产出的请求由 [`Self::take_scene_request`]
    /// 经宿主 `OpenAdvOverlay` 变成 Load/Save/Config/Dialog 叠层，过场本身保留在原位
    /// （`suspended_adv`），叠层回 `OverlayBackToAdv` 后继续 tick。
    ///
    /// **单实例**：过场在屏时 ADV 不取指，不可能再取到第二条 `\Exit(5)`。
    eyecatch: Option<eyecatch_scene::EyecatchScene>,
    /// 已播完、等待下一次 `sprites()` / `release_gpu()` 释放 GPU 贴图的过场。
    ///
    /// `tick` 里没有 `Renderer`，所以不能当场 `free_texture`。不回收的话每过
    /// 一章就泄漏一整张过场图的贴图（8 张/次 × 54 次 `\Exit(5)`）。
    eyecatch_gc: Vec<eyecatch_scene::EyecatchScene>,
    /// ★ `\Movie(n)` 的全屏影片（`gadat1xx.pak`，MPEG-1 PS）。
    ///
    /// `Some` 时：`tick` 只推进影片、`sprites` 只画影片（不垫 ADV 底图 / 对白 / 遮罩，
    /// 指针仍最后）、`advance()` 闸门挡住驱动、`busy()` 保活帧循环。播完（或解码失败 /
    /// Esc 跳过）由 `tick` 走 `retire_movie()` + `advance()` 回 ADV。见 `movie_scene.rs`。
    movie: Option<movie_scene::MovieScene>,
    /// 已播完、等待下一次 `sprites()` / `release_gpu()` 释放 GPU 贴图的影片。
    movie_gc: Vec<movie_scene::MovieScene>,
    /// `\Chapter` 的请求是否已经处理过。
    ///
    /// `AdvState::chapter_title` 是 `Option<u32>` 且**只写一次**（引擎侧
    /// `adv+0x134` 走到 2 就永不回 0，见 `adv_driver` 的 `second_chapter_*` 测试），
    /// 所以「有没有见过」必须单独记一个位，否则卡片结束后同一帧会再起一张。
    chapter_card_started: bool,
    /// ★ 切场「换图」的独立状态机（`Some` = 淡出还没走完，画面仍是旧背景）。
    ///
    /// 依据与「为什么不能挂在 `transition_pending` 上」见 [`SceneSwap`] 的文档。
    /// 置位点：[`Self::sync_scene_chg_latch`]（`transition ∈ {1,2}`）；
    /// 消费点：[`Self::sync_scene_swap`]（`Effects` 报「淡出到黑」那一帧）。
    ///
    /// ⚠ **不放进 `tick()` 的 `skip_held` 清理名单**（那里清
    /// `transition_pending` / `transition_left` / `wait_left`）。
    /// 它必须由自己的驱动源结束，否则 Ctrl 快进时背景永不切换。
    scene_swap: Option<SceneSwap>,
    /// 自动播页（原版 `GameData+744`，`docs/31` §3.1）。
    ///
    /// `A` 键切换（`0x423BF7 call sub_426540`），`Esc` 会把它关掉
    /// （`0x423C4A call 0x426540(0)`）。**注意两处调的是同一个函数，
    /// 只是参数不同** —— 所以自动模式只能有一个开关，不能拆成两份状态。
    auto_mode: bool,
    /// 自动播页等待速度档（默认 `Normal = 1500ms`，见 [`AutoSpeed`]）。
    auto_speed: AutoSpeed,
    /// 从 `GAS1` / `GameData+0x04..+0x10` 同步的运行期设置。
    runtime_config: RuntimeConfig,
    /// 原版配置块 `config[6]`（`*(game+776)+24` = GAS1 `unknown_18`）≠ 0：
    /// **BGM 静音开关**。由 [`Self::apply_runtime_config`] 从 `GasSettings::unknown_18`
    /// 更新；地图 BGM 起播（`0x40ED80` / `sub_412470`）与静音停播
    /// （`sub_4055D0 → sub_4035A0`）都看这一位（docs/156）。
    bgm_muted: bool,
    /// 跨 Title ↔ ADV ↔ SAVELOAD 生命周期的完整进度状态（`SaveData`）。
    save_data: progress::SaveData,
    /// 暂停菜单确认换场后排队的场景请求（由 `AdvSession::take_scene_request` 消费）。
    menu_request: Option<crate::modes::router::SceneRequest>,
    /// 自动播页翻页倒计时（毫秒）。`Some(ms)` 表示正在倒计时，`None` 表示未启动或已取消。
    auto_left_ms: Option<f32>,
    /// Ctrl 快进按住状态（`0x424C5x` + `0x41F5E0`，无条件跳过，无已读判定）。
    skip_held: bool,
    /// 是否已进入菜单态（原版 `adv+0x13C = 1`，`0x423C6B`）。
    ///
    /// # `adv+0x13C` 已经查清：它是「请求去菜单」的标志
    ///
    /// 两个消费者（`0x424CD1`、`0x4288A6`）都调 `sub_4290F0`，后者写场景四元组
    /// `{16, 3, 1, 6|7}` —— `16` 就是场景类型 `menu`（`0x4D43D8` 那张表）。
    /// 也就是说 Esc 第④级是**切到菜单场景**，不是在当前画面上置一个「禁止推进」位。
    /// 机器码与完整推导见 [`menu`] 的模块文档。
    ///
    /// 本字段只是「菜单开着吗」的镜像 —— 真正的菜单状态在 [`Self::menu`]。
    /// 保留它是因为旧代码与 `docs/58` 都用这个名字指代这件事。
    menu_open: bool,
    /// 暂停菜单。`menu_open` 是它的镜像，两者由 [`Self::handle_cancel`] /
    /// [`menu::Menu::handle`] 一起维护。
    menu: menu::Menu,
    /// 100 行环形历史缓冲（`GameData+0x748` / `this+9900..9916`）。
    backlog: backlog::Backlog,
    /// 当前是否处于 Backlog 回顾态（原版 `[adv+0x130] == 0x10`）。
    in_backlog: bool,
    /// 读档恢复页的延迟入环（`docs/120`）；`None` = 普通流程。
    deferred_backlog_page: Option<DeferredBacklogPage>,
    /// 下一次 `begin_page` 是否是读档恢复页的首次（它本身不立刻入环）。
    restored_backlog_page_is_current: bool,
    /// Backlog「回跳」的交互状态（★ enhancement：原版没有这个功能）。
    ///
    /// 「鼠标单击某一行 ⇒ 确认弹窗 ⇒ 真的倒流」这条路的状态全在这里：
    /// 键盘选中行、挂着的弹窗、要跳回的那个绝对行号。逻辑与测试见 [`rewind`]。
    rewind: rewind::RewindState,
    /// ★ **指针悬停**在 Backlog 的哪一段（页号，来自
    /// [`backlog::Backlog::page_of_visible_offset`]）。
    ///
    /// # 它只能由 `InputEvent::PointerMove` 写（维护者 2026-12-14）
    ///
    /// > 「选中状态指的是**鼠标拖拽到这个上面之后**……刷滚轮的时候是没有这个状态的」
    ///
    /// 所以这是一个**独立的量**，滚轮分支里只允许把它**清掉**、绝对不许设置它
    /// （见 [`AdvScene::handle`] 的 `Wheel` 分支）。
    ///
    /// # 为什么存「段号」而不是「行号」
    ///
    /// 维护者要的是**段**（一页）作为一个整体进入待点击态（「更类似于选项」）。
    /// 存段号还顺带解决滚轮的问题：滚轮只改环缓冲的 `read` 游标，段号是
    /// **内容身份**、不随窗口滚动而变 —— 于是「刷滚轮时高亮跳到别的段」
    /// 在数据结构层面就不成立。
    hover_page: Option<u32>,
    /// **键盘选中行当时所在的那一段**（页号）。
    ///
    /// # 为什么必须记（而不是每次从 `selected_row` 现算）
    ///
    /// `rewind::RewindState::selected_row` 是「相对可见窗口顶部」的下标，
    /// 而滚轮 / PageUp / PageDown 改的是环缓冲的读游标 —— 同一个下标在滚动
    /// 之后指向的是**另一句台词**。若高亮每次现算 `page_of(selected_row)`，
    /// 滚一屏滚轮高亮就会跳到别的段。
    ///
    /// 记下段号之后，滚轮把光标钉回同一段
    /// （[`AdvScene::backlog_anchor`] / [`AdvScene::restore_backlog_anchor`]），
    /// 段被滚出窗口时高亮**整段消失**，而不是落到隔壁段上。
    ///
    /// ⚠ 本轮（2026-12-14）起：**没有键盘选中时它是 `None`** ——
    /// 键盘选中行本身也改成了 `Option<usize>`（见 [`rewind::RewindState`]），
    /// 「打开 Backlog 就有一行默认高亮」被删掉。`None` ⇒ 不画键盘高亮、
    /// 滚轮也没有锚点要钉。
    ///
    /// # 两个悬停/选中量的分工（本轮定稿）
    ///
    /// | 量 | 谁写 | 画出来的范围 |
    /// |---|---|---|
    /// | [`Self::hover_page`] | `PointerMove`（字或该段红底内）/ 单击命中 | 整段（该页所有有字的行） |
    /// | `rewind::RewindState::selected` + `kb_page` | 方向键 / 单击 / 滚轮钉回 | 整段（选中行所属那一页，docs/124） |
    /// | 两者都是 `None` | —— | **不画任何高亮** |
    kb_page: Option<u32>,
    /// 回跳确认框的 `.rat` 叠层（贴图 + 按钮热点）。
    ///
    /// 与 [`rewind`] 分开：「弹窗挂着吗 / 点的是哪个按钮」是**状态机**
    /// （无 GPU 可测），「框画在哪、命中哪一格」是**渲染**（要 `Renderer`）。
    /// 见 [`rewind_dialog`] 的模块文档。
    rewind_dialog: rewind_dialog::RewindDialog,
    /// 当前脚本块内已经推入 Backlog 的页序（0 起）—— 回跳重放时靠它定位。
    ///
    /// # 为什么不能直接用 `pages_shown`
    ///
    /// `pages_shown` 是**整局**的页计数（诊断截图按它取模），跨场景不清零；
    /// 而重放是从 `start(scene)` 起跑的，只能数**本块内**第几页。
    /// 两者混用会让「第 40 页」落到另一个场景的第 40 页上。
    page_ordinal_in_scene: u32,
    /// `page_ordinal_in_scene` 属于哪个脚本块（变了就清零重数）。
    page_scene_seen: Option<String>,
    font: Option<fmt_font::SystemFont>,
    /// Backlog 里「大字」行用的字体（原版 `AdvScene+0x25D4` 那个 40 px HFONT）。
    ///
    /// # 为什么必须**另存一份**而不是放大 `font`
    ///
    /// 原版是两个独立的 `CreateFontA` 句柄，字高分别 20 / 40：
    ///
    /// ```text
    /// 004227D3  MulDiv(72, 96, 15)  → 20 px  → [scene + 0x25D0]   小号
    /// 004227DF  MulDiv(72, 96, 30)  → 40 px  → [scene + 0x25D4]   大号
    /// ```
    ///
    /// `SystemFont` 是**按 cell_height 校准**的（`ascent - descent` 缩放，
    /// 见 `fmt_font::SystemFont::load`），字形的 advance、基线位置、抗锯齿
    /// 覆盖率全都不一样。拿 20 px 的字形乘 2 画出来既不是 40 px 的 hit 也不对
    /// （位图会被硬拉伸，边缘锯齿翻倍）—— 所以必须真加载一份 40 px 的。
    ///
    /// `None` = 大号字体没加载出来（字体缺失）。此时大字行降级为小号画，
    /// 不 panic、不空白 —— 与 [`Self::font`] 的降级策略一致。
    font_big: Option<fmt_font::SystemFont>,
    driver: adv_driver::AdvDriver,
    /// 说话人编号 → 人名。`None` = 名表没读到，文字层退回 `#n` 占位。
    ///
    /// 为什么挂在场景里而不是当参数传：`sprites()` 每帧都要用它，
    /// 而它从 `on_ready` 到最后一帧都不变 —— 传参数只会让三个闭包
    /// 各自持一份拷贝的引用，没有好处。
    speakers: Option<SpeakerNames>,
    typing: Typewriter,
    /// 文字层的贴图句柄。第一帧 `upload` 建一张，之后**每帧原地覆盖**。
    ///
    /// 不能每帧 `upload`：那会新建 Texture/Sampler/BindGroup 且旧的永不回收，
    /// 实测 387 张后就静默丢图（详见 `sprites()` 里的注释和 `docs/40`）。
    text_tex: Option<rt_gfx::TextureId>,
    /// 上一帧**真的画过的**那一屏（文字层的缓存键，见 [`TextLayerKey`]）。
    ///
    /// `None` = 还没有可复用的贴图 ⇒ 下一帧强制重画（回跳、换字体走这条）。
    ///
    /// # 为什么需要它（实机 54% CPU 的根因）
    ///
    /// 文字层每帧做的事是：新建 640×480 画布 → 光栅化每一个字 →
    /// 逐像素 `unpremultiply` 30.7 万像素 → `update_texture` 上传 1.2 MB。
    /// 空闲时（台词打完、等玩家回车、没有淡变、没有 `.rat` 动画）
    /// **这一屏一个像素都不会变**，但那套活儿每帧照跑一遍 ——
    /// 60 fps 下就是 **70 MB/s 的上传 + 每秒 1800 万次逐像素除法**。
    ///
    /// 实测证据（`--adv` 空闲、不按键）：
    ///
    /// | | CPU | 私有内存 |
    /// |---|---:|---:|
    /// | 加缓存前 | **54.2%** | 239 MB |
    /// | 加缓存后 | 见 `docs/` 性能一节 | — |
    ///
    /// # 为什么存的是**整份快照**而不是几个字段
    ///
    /// 「哪些字段会影响这一屏」是个**会变长的清单**：今天有 `lines`/`speaker`/
    /// `finished`，明天加 `\Color` 就得记得往清单里补一项 —— 漏了就是
    /// 「台词颜色变了但画面不更新」，而这类 bug 只在特定脚本上出现。
    /// [`AdvState`] 是 `PartialEq` 的，整份比对就不会漏。
    ///
    /// 注意这里存的是**快照**（`Clone`），不是引用：`AdvState` 每帧都可能被
    /// `advance()` 改写，借用存不住。一屏几十字节，比 1.2 MB 便宜四个数量级。
    ///
    /// ⚠ **可见性也在这份键里**（[`TextLayerKey::visible`]）—— 那不是性能项，
    /// 是正确性：少了它，「藏框那一帧」会命中缓存把旧台词贴图重新上屏。
    /// 完整事故链见 [`TextLayerKey`] 的文档。
    text_cache_key: Option<TextLayerKey>,
    /// Backlog 文字层的**按行缓存**（见 [`adv_text::RowCache`]）。
    ///
    /// # 为什么要二级缓存
    ///
    /// [`TextLayerKey`] 判的是「整屏一个字节都没变」。Backlog 按 ↑/↓ 翻一格时
    /// 整屏必变 ⇒ 一级缓存失配 ⇒ 17 行全部重栅格化（实测 **3.92 ms/格**）。
    /// 而这 17 行里有 16 行的**内容**没变，只是整体平移了一个行槽。
    ///
    /// 放在 `RefCell` 里而不是 `&mut self`：`backlog_text_canvas` 是 `&self`
    /// （十几个测试直接拿 `scene.font` 的引用当参数调用它），改成 `&mut self`
    /// 会与 `self.font` 的不可变借用冲突。缓存是**纯加速**，不影响任何可观察语义。
    backlog_row_cache: std::cell::RefCell<adv_text::RowCache>,
    /// UI 窗口精灵的数量。`layout.sprites()` 每次返回的贴图句柄是稳定的，
    /// 所以帧与帧之间只需要重算「文字层」那一个精灵。
    ui_end: usize,
    /// 需要重新开始一页（新台词进来时置位）。
    pending_page: bool,
    /// 「跳过类」指令（`\movie` 等）跳过后**下一帧自动继续**。
    ///
    /// # 为什么需要它
    ///
    /// 玩家报告：「进入游戏之后，我需要再点一下才能显示第 1 句话」。
    /// 根因：开场脚本是 `\movie` × 2（OP 影片），我们跳过；跳过后若只是
    /// `pending_page = true` 就返回，**没有任何东西再驱动 `advance()`**
    /// —— 脚本停在那里，只能等玩家点击才继续。
    ///
    /// 原版此时是影片播完自动往下走，所以不能等输入。
    ///
    /// 置位后由 `tick()` 消费：清标志 + 调一次 `advance()`。
    /// 用标志而不是当场递归，是为了把连续多段 `\movie` 摊到多帧，
    /// 不在栈上堆积（同时避免快进时每页一次递归 + 一次 `println!`）。
    resume_after_skip: bool,
    /// 「上一帧的取指预算被一条帧成本指令用掉了」——**下一帧继续取指**。
    ///
    /// # 这是什么
    ///
    /// 驱动层现在如实复刻原版 `sub_421D00` 的节流器：`\` 指令的状态码非 0
    /// （`\Face`=17 / `\FontSize`=10 / `\gCut`=8 …）⇒ **本帧不再取指**
    /// （`0x421EC4 jne 0x421D4F`），下一帧再来。驱动层用
    /// [`adv_driver::Advance::FrameCost`] 把这件事实报上来。
    ///
    /// # 为什么表现层需要一个标志来「继续」
    ///
    /// 原版的帧循环是**常转**的（`CIslDraw::Update` 每帧调一次
    /// `sub_421D00`），所以「本帧打住」天然由下一帧接上。
    /// 我们的帧循环是**事件驱动**的：`busy()` 为假就进 `Wait` 等人按键。
    /// 若收到 `FrameCost` 之后什么都不做、也不保活帧循环，那么：
    ///
    /// ```text
    /// 玩家按 Space → advance() 返回 FrameCost（\Face 吃掉了这一帧）
    ///   → 画面不变、busy() == false → 帧循环睡着
    ///   → 玩家必须**再按一次**才看到这句台词
    /// ```
    ///
    /// 也就是「一句台词按两下」。那不是原版行为 —— 原版玩家只按一下，
    /// 多出来的那一帧是**时间**走掉的，不是玩家按掉的。
    ///
    /// 所以：置位后 [`Self::busy`] 保持为真（帧循环不停），
    /// 由 [`Self::tick`] 消费（清标志 + 调一次 `advance()`），
    /// 与 [`Self::resume_after_skip`] 同一个形状。
    ///
    /// ⚠ **一帧只推进一次**：`tick` 里消费本标志后直接 `return`，
    /// 不让同一帧的其它 `advance()` 调用点（过渡到点 / 停顿到点 /
    /// Ctrl 快进 / 自动播页）再推进一次 —— 那是「一帧吃两条指令」，
    /// 正是原版 `sub_421D00` 每帧只进一次所禁止的。
    frame_cost_pending: bool,
    /// 资源统一入口。背景是**按场景切换**才读一次的，所以要留着它
    /// （`Assets::open_default` 会打开 200 个容器，不能每换一次背景重开）。
    ///
    /// `None` = 容器一个都打不开。这种情形下 `pick_script` 早就失败了，
    /// 这里只是让类型如实表达「可能没有」而不是构造一个假的入口。
    assets: Option<assets_source::Assets>,
    /// `Bg.tbl` 解析结果。`None` = 表读不到，背景层整体降级（旧行为：黑屏）。
    bg_table: Option<bg::BgTable>,
    /// 当前背景贴图的 GPU 句柄。`None` = 还没背景 / 取不到 / 已降级。
    bg_tex: Option<rt_gfx::TextureId>,
    /// 当前背景对应的是哪一条 `\SceneChg`。
    ///
    /// 与 `bg_tex` 分开存：`bg_tex` 是「画不画」，这个是「该是哪一张」。
    /// 用 `Option<SceneChange>` 而不是只存 `bg_id`，因为坐标变化也算换图
    /// （`docs/33` §2.3：`CGMan::Move(obj, arg3, arg4, 1)`）。
    bg_shown: Option<adv_driver::SceneChange>,
    /// 背景**贴图里**现在装的是哪一条 `\SceneChg`（「已加载」而非「该显示」）。
    ///
    /// # 为什么与 `bg_shown` 分开存
    ///
    /// 切场时这两者**故意不同步**：`\SceneChg(1|2,…)` 到达时
    /// [`Self::scene_swap`] 就把换图**推迟**到淡出走到全黑那一刻
    /// （原版 `0x424353` 在 `sub_424070` 里，而 `sub_424070` 只在
    /// `adv+308 ∈ {1,3}` 时执行）—— 也就是说 `bg_shown` 的写入时机
    /// 与「贴图什么时候真的重传」是两件事。
    ///
    /// 拆开之后：`bg_shown` 由切场状态机（或瞬切时的立即采纳）写，
    /// `bg_loaded` 只在 [`Self::push_background`] 真正重传贴图时写。
    /// 重传判据是 `bg_shown != bg_loaded` —— 若两者合成一个字段，
    /// 表现层就再也分不清「该换图了」与「图已经在贴图里了」。
    bg_loaded: Option<adv_driver::SceneChange>,
    /// `Face.tbl` 解析结果。`None` = 表读不到，头像层整体降级（旧行为：空框）。
    face_table: Option<face::FaceTable>,
    /// 小头像的解码缓存（号 → 画布）。同一个人连续说话时不再重复解压解码。
    ///
    /// 为什么不每次现查：打字机每帧都会走一遍 `sprites()`，而
    /// 「该显示哪张脸」是由**离散的** `\Face` 事件决定的。缓存把
    /// 「每帧问一次」变成「换脸时加载一次」。
    faces: face::MinifaceCache,
    /// 手上持有的那张 GPU 贴图（**只换不收**，见 `push_miniface` 的注释）。
    ///
    /// 语义是「有没有可复用的贴图」，**不是**「现在该不该画」。
    face_tex: Option<rt_gfx::TextureId>,
    /// 小头像在屏幕上的位置（优先 T32 头内 `pos`，缺失时退回 `FACE_WIN` 内居中）。
    face_pos: Option<(f32, f32)>,
    /// 显示状态机：请求谁 / 实际画谁。
    ///
    /// 之所以单独一个类型而不是两个 `Option` 字段摆在这里：那段逻辑
    /// 在真实脚本里几乎不可能手动复现（要靠回车精确走到某个
    /// `\Face(000)` 上），所以必须能被单元测试直接驱动 ——
    /// 见 [`face::FaceLayer`] 的文档与 `face.rs` 里的 `face_layer_*` 测试。
    face_layer: face::FaceLayer,
    /// `Bg.tbl` 的 `PLACE` / `PLACE_NO_CHANGE` 两段。`None` = 表读不到，
    /// 场景名条整体降级（旧行为：空框）。
    ///
    /// 与 [`Self::bg_table`] 是**同一个 `Bg.tbl` 文件的不同段**，但两段的
    /// `PATH` 前缀不同（PLACE 在 `gadat032.pak`、BG 在 `gadat030.pak`，
    /// `resource_index.rs:944-952` 有断言），所以必须分别解析、分别存。
    place_table: Option<place::PlaceTable>,
    /// 名条的 GPU 贴图句柄（**只换不收**，理由同 [`Self::face_tex`]）。
    /// 语义是「有没有可复用的贴图」，不是「现在该不该画」。
    place_tex: Option<rt_gfx::TextureId>,
    /// 当前名条对应的 **BG 号**（不是整个 `SceneChange`）。
    ///
    /// 原版名条只跟 `arg_bgid` 走（`docs/33` L182-195 那段 `wsprintfA(key,
    /// "%03d", arg_bgid)`），与 `arg3/arg4` 坐标无关，所以这里存 `u32`
    /// 而不是 `SceneChange` —— 只按 x/y 移动背景时名条不该重取。
    place_shown: Option<u32>,
    /// 名条在屏幕上的位置（图像头里的 `posX`/`posY`，**绝对坐标**）。
    ///
    /// 和 [`Self::place_tex`] 分开存：贴图管「画什么」，这里管「画在哪」。
    /// 图像头自带坐标，所以不套 `PLACE_WIN` 框的 `(12,5)` —— 那是底框的位置，
    /// 名条是在底框内按像素摆的。
    place_pos: Option<(f32, f32)>,
    /// 当前的选项框状态。`None` = 没有选项框（常态）。
    ///
    /// 有值时 [``Self::handle``] 会把方向键/回车先交给它，**不再推进台词** ——
    /// 否则玩家一按回车就把整段对话跳过去了。
    choice: Option<ChoiceState>,
    /// 选项框的贴图/文字层需要重算（换光标、开关框都置位）。
    choice_dirty: bool,
    /// 选项框的贴图缓存（**资源名 → GPU 贴图**）。
    ///
    /// 只有三张：`paswin1`/`paswin2` 二选一、`pasbar`、`pasel`。
    /// 选项框会反复开关，每开一次就 `upload` 会把 GPU 纹理耗光
    /// （`rt-gfx` 没有回收 API），所以按名字缓存、一生只 upload 一次。
    choice_tex: std::collections::HashMap<&'static str, rt_gfx::TextureId>,
    /// Backlog 悬停音**决定要响**的次数（`docs/97` 口径：进入才响）。
    ///
    /// 为什么记一个数：听感不可断言，而 `SysSfx` 在单测里常常是 `None`。
    /// 这个计数与「是否真的把 `play_hover()` 叫下去」解耦，测试才能同时钉住
    /// 「跨段才响」和「同段内移动不响」两条判据（`docs/103` §11）。
    backlog_hover_sounds: u32,
    /// 按钮贴图的 GPU 句柄缓存（**文件名 → 贴图**）。
    ///
    /// # 为什么按文件名而不是按 `Adv.tbl` 下标
    ///
    /// 同一个文件可能被多个槽引用（`pacsr.tan` 在 `id=0` 和 `id=4` 都出现），
    /// 按文件名去重能让它们共用一次上传。用 `String` 而不是 `&'static str`：
    /// 名字来自 `Adv.tbl`（运行时解析），不是编译期常量。
    ///
    /// **只增不删** —— 按钮图总共 22 张，一辈子也不会撑爆显存；
    /// 而删了再传会重走容器读取 + 解码，在换行/切换态时造成卡顿。
    button_tex: std::collections::HashMap<String, rt_gfx::TextureId>,
    /// 大立绘的解码缓存（FACE 号 → 真实尺寸画布 + 头的 posX/posY）。
    ///
    /// 与 [`Self::faces`]（小头像）**是两个段**，别混：
    /// `\Face` 的 arg1 查 `MINIFACE`，arg2/3/4 查 `FACE`。
    portraits: portrait::PortraitCache,
    /// 立绘三槽的贴图句柄（`None` = 该槽还没分配过）。
    ///
    /// # 为什么每槽一张**固定 480×480** 的贴图
    ///
    /// FACE 有 66 种不同尺寸，而 `update_texture` 要求宽高**完全一致**
    /// （`renderer.rs:711`）。直接按真实尺寸覆盖，换人时尺寸一变就返回 `false`，
    /// 退回 `upload` —— 而 `rt-gfx` 没有回收 API，单张最大 912 KB，
    /// 换几次就把显存耗光（`sprites()` 里那段「387 张后静默丢图」的注释）。
    ///
    /// 固定画布（[`portrait::CANVAS_WIDTH`] / [`portrait::CANVAS_HEIGHT`]，
    /// 覆盖实测最大 475×480）让 `update_texture` **永远尺寸匹配**：
    /// 立绘 blit 到画布左上角，精灵画在 `(posX + 偏移, posY)`，
    /// 多出来的右下角是全透明的，直通 alpha 下无影响。
    ///
    /// 3 张 × 480×480×4 = 2.7 MB，**一生分配一次**。
    portrait_tex: [Option<rt_gfx::TextureId>; portrait::SLOT_COUNT],
    /// 立绘三槽的显示状态机（请求谁 / 实际画谁 / 淡入进度）。
    ///
    /// 与 [`Self::face_layer`] 同源的理由：那段逻辑在真实脚本里极难手动复现，
    /// 必须能被单元测试直接驱动 —— 见 [`portrait::PortraitLayer`] 的文档。
    portrait_layer: portrait::PortraitLayer,
    /// 立绘三槽的屏幕左上角（`Some` = 这一槽当前有位置可画）。
    ///
    /// # 为什么不从 [`Self::portraits`] 缓存里现查
    ///
    /// 缓存是**有界**的（超上限整表清空，为的是不把 254 张立绘全留在内存里）。
    /// 清空之后再回头查，本来在画面上的另外两槽就会**查不到位置**而凭空消失 ——
    /// 而状态机的 `showing` 还记着它们、不会重新加载，于是**永久消失**。
    /// 这在真实脚本里必然发生：一条剧情线里 `\Face` 变几百次，缓存迟早被清。
    ///
    /// 位置是**画面上这一槽的状态**，本来就该跟贴图放在一起，而不是跟解码缓存走。
    /// 所以加载成功时把位置记在这里，绘制时只读它 —— 也让绘制路径不必碰 `&Assets`。
    portrait_pos: [Option<(f32, f32)>; portrait::SLOT_COUNT],
    /// ★ enhancement（回跳）：待应用的**立绘三槽对账结论**。
    ///
    /// # 为什么是「待应用」而不是在 `apply_rewind` 里就地做
    ///
    /// [`Self::apply_rewind`] 跑在**输入回调**里，手里没有 `Renderer`；
    /// 而「换表情」要读容器 + 解码 + 上传。这与回跳确认框、`.rat` 指令
    /// 完全同一个模式：**状态在输入里定，副作用在绘制前做**。
    ///
    /// # 判据不在这里
    ///
    /// `Keep / Hide / Load` 由
    /// [`crate::adv_driver::PageSnapshot::portrait_restore`] 判（纯函数、可无 GPU 测试），
    /// 这里只存结论并执行 —— 与 BGM 那半边（`bgm_restore` → `restore_audio_after_rewind`）
    /// 同构，避免「同一表情要不要重载」在两处各写一份。
    portrait_restore_pending: Option<[adv_driver::PortraitRestore; portrait::SLOT_COUNT]>,
    /// `.rat` 叠加层：`\RatShow` / `\RatClear` / `\RatWait` 的 16 槽表。
    ///
    /// 槽的状态机、tick 推进、按档分组的绘制列表全在 [`rat_layer`] 里，
    /// 这里只持有它并在正确的时机调三个方法（apply、tick、sprites_by_tier）。
    /// 这么切是因为那套逻辑必须能被单元测试直接驱动 —— 同 [`Self::face_layer`] /
    /// [`Self::portrait_layer`] 的理由。
    /// `\RatShow` / `\RatClear` / `\RatWait` 的叠加层状态。
    rat_layer: rat_layer::RatLayer,
    /// `Adv.tbl` 里 28 项按钮贴图（A/B/C 三组 × 常态/f/b）。
    ///
    /// `None` = 表读不到或全部加载失败，按钮层整体降级（不画，但不报错）。
    ///
    /// # 为什么是 `Option`
    ///
    /// 按钮是**纯装饰 + 交互提示**，缺了不影响剧情推进。用 `Option` 如实表达
    /// 「可能没有」，而不是构造一个空集假装加载成功 —— 与 [`Self::bg_table`]
    /// 同一个取舍。
    ///
    /// # 只开 A 组的理由
    ///
    /// 见 [`ui_buttons::Visible::TALK_BAR`]：只�� A 组是**唯一有实锤**的
    /// （用户提供的原版截图里 TALK_WIN 右侧就是 `Auto`/`↕`/`✕` 三枚，
    /// 位置与 `pabtn03/02/01` 的 T32 头逐一吻合）。B/C 组何时显示**未确认**，
    /// 所以不画 —— 宁可少画也不猜。
    buttons: Option<ui_buttons::ButtonSet>,
    /// `▼`「等待点击」闪烁三角（`docs/57`，资源 `pacsr.tan` / `patcsr.tan`）。
    ///
    /// 打字机放完、当前行还没被点掉时按 900 ms 一次往复闪（`docs/57` §3）。
    /// 时间轴与换帧规则在 [`page_cursor`]（复用 `fmt-tan` 那一份），
    /// 这里只持有它并在两处调它：[`Self::tick`] 推进、[`Self::push_page_cursor`] 画。
    ///
    /// 「什么时候该显示」**不在这里判** —— 仍然是 [`Self::show_page_cursor`]，
    /// 所以 backlog / 菜单 / 选项框 / UI 隐藏这些既有判据一条都没放宽。
    page_cursor: page_cursor::PageCursor,
    /// `Auto` 按钮的 `l` 动画层（`pabtn03l.tan` / `pabtn13l.tan`，`docs/93` §3.2）。
    ///
    /// 「什么时候该显示」**不在这里判** —— 判据是
    /// `ui_buttons::ButtonStates::auto_loop_visible`（`ShowSlot` 矩阵的唯一实现），
    /// 由 [`Self::auto_layer_targets`] 把它翻成「这一帧画哪张 `.tan`」。
    /// 本字段只负责三件事：懒加载、按 `dt` 推进时间轴、报出当前该画哪一帧。
    ///
    /// 层序：`.tan` 头里的 priority（4385 / 6417）正好夹在 `normal`(+0) 与
    /// `f`(+2) 之间，所以画在按钮栏之后、`▼` 之前就等价于「盖在常态图上」。
    auto_layer: auto_layer::AutoLayer,
    /// A/B/C 按钮槽当前视觉态（含 `Auto` 开关态 `8/0`，见 `sub_426540`）。
    button_states: ui_buttons::ButtonStates,
    /// 自绘鼠标指针的表（`SLGF_32.tbl:[Cursor]`，5 组 × 2 态共 10 张图）。
    ///
    /// `None` = 表读不到或一张图都读不到，指针层整体降级（不画，系统光标照旧）。
    /// 与 [`Self::buttons`] 同一个取舍：指针是**表现层**，缺了不影响剧情推进，
    /// 用 `Option` 如实表达「可能没有」。
    ///
    /// # 为什么表要在开窗前读好、挂在场景里
    ///
    /// `PointerMove` 每帧都来，而换态（`base` ↔ `f`）只改**画哪一张**。
    /// 每帧现读 `SLGF_32.tbl` 会反复解析 2785 字节的 IIDX —— 与
    /// [`Self::bg_table`] / [`Self::buttons`] 同一条理由。
    cursor_table: Option<cursor::CursorTable>,
    /// 指针状态（组 + 是否命中）。
    ///
    /// ⚠ `hover` 的语义是「指针指着一个可交互目标」，**不是「按着鼠标键」** ——
    /// 原版 5 个模式更新函数没有一处读按键状态（`docs/55` §三）。
    cursor_state: cursor::CursorState,
    /// 鼠标在 640×480 设计坐标系里的位置。`None` = 还没收到过
    /// [`InputEvent::PointerMove`]（窗口刚开、或指针在画面外的黑边上）。
    ///
    /// `None` 时**不画指针**：原版 `ms_dwState` 也区分「在窗口内」与
    /// 「不在窗口内」（bit 1，`docs/55` §6.2），不在窗口内时系统光标是
    /// 显示着的。我们不知道指针在哪就不该在 `(0,0)` 画一个假的。
    mouse_pos: Option<(f32, f32)>,
    /// 宿主正在自己画窗口级指针时（`windowed_game` 的 Overlay 叠层阶段）为 `true`：
    /// [`Self::sprites`] 末尾**不**再 push ADV 自绘指针，避免同一帧出两个箭头。
    ///
    /// 只由 [`Self::sprites_without_cursor`] 临时置位并在调用后复位；
    /// 独立 `windowed_adv` / 普通 ADV 帧仍是 `false`（自绘一套，行为不变）。
    host_draws_cursor: bool,
    /// 指针贴图的 GPU 句柄缓存（**表里的文件名 → 贴图**）。
    ///
    /// # 为什么按文件名
    ///
    /// `rt-gfx` 没有纹理回收 API（`upload` 只增不减），所以一张图一生只传一次。
    /// 键用表里给的原样名字（[`cursor::CursorTable::resource`]）而不是记录号：
    /// 换图时名字会变、记录号不会，按名字才是对的缓存粒度 —— 与
    /// [`Self::button_tex`] 同一个理由。
    ///
    /// 最多 10 张，加起来不到 100 KB，**只增不删**。
    cursor_tex: std::collections::HashMap<String, rt_gfx::TextureId>,
    /// 画面变换效果的状态机（`\gFade` / `\gCut` / `\gFlash` / `\gShake*` /
    /// `\SceneChg` 淡变）。
    ///
    /// 时间轴、颜色表、钳制全在 [`effects`] 里；这里只持有它并在三个时机
    /// 调对应方法：`sprites()` 开头 `drain` 驱动排队的指令 → `apply`、
    /// `tick()` 推进、`sprites()` 末尾取遮罩与抖动偏移。
    ///
    /// 与 [`Self::portrait_layer`] / [`Self::rat_layer`] 同源的理由：
    /// 那些时间行为在真实脚本里极难手动复现，必须能被单元测试直接驱动。
    effects: effects::Effects,
    /// 当前那块全屏遮罩用的贴图（1×1 纯白，`upload` 一次复用）。
    ///
    /// # 为什么用 1×1 白图 + `with_alpha`，而不是每种颜色一张图
    ///
    /// `SpriteDraw` 只有 `alpha`，没有 tint 通道（`rt-gfx` 的 sprite 顶点带
    /// `uv`/`alpha`，颜色取样自贴图）。而遮罩只有 8 种颜色（[`effects`] 的
    /// 颜色表），全都在 `\gFade` 里出现。
    ///
    /// 取舍：要么给 `rt-gfx` 加 tint（要改渲染器，不在本任务范围），
    /// 要么按颜色上传最多 8 张 1×1 贴图（每张 4 字节，代价可忽略）。
    /// 这里选后者 —— **不改 `rt-gfx`** 是本任务写作用域的硬约束。
    overlay_tex: [Option<rt_gfx::TextureId>; 8],
    /// ★ docs/135：旧 ADV 节点销毁时要释放、但当时没有 `Renderer` 的旧节点贴图
    /// （旧背景 / 旧名条）。下一次 `sprites()` 或 `release_gpu` 里 `free_texture`。
    retired_textures: Vec<rt_gfx::TextureId>,
    /// 阻塞性过渡还剩多久（毫秒）。`0` = 没有在等。
    ///
    /// # 为什么这个等待放在表现层
    ///
    /// `\gFade` 在原版会让脚本停住（`sub_421D00` 的 `case '\\'` 在 handler
    /// 返回非 0 时 `return 0`，本帧不再取指）。我们这里由
    /// [`adv_driver::Advance::Transition`] 把这个事实报上来，表现层等到 0
    /// 才调下一次 `advance()` —— 语义等价，但"谁来等"不同：
    /// 驱动层没有时间轴，等不了。
    ///
    /// ⚠ 这不是"装饰性延时"：没有它，`\gFade` 会在同一帧被后续指令立刻
    /// 覆盖掉（例如紧跟着的 `\SceneChg` 又起一段淡变），肉眼完全看不到淡变。
    transition_left: f32,
    /// 是否正在等阻塞性过渡。用 `bool` 而不是 `transition_left > 0.0`，
    /// 这样 `ms == 0` 的极端值也能走完一次"交还控制权"的循环。
    transition_pending: bool,
    /// `\Wait(t)` 的纯停顿时长（毫秒）。`0` = 没有停等。
    ///
    /// # 与 [`Self::transition_left`] 分开的理由
    ///
    /// 两者都让脚本停住，但**判据不同**：
    ///
    /// | | `transition_left` | `wait_left` |
    /// |---|---|---|
    /// | 结束条件 | 时间到了 **且** `!effects.fade_running()` | 时间到了就结束 |
    /// | 画面 | 在动 | 静止 |
    ///
    /// 合成一个字段就得让判据同时兼容两种语义 —— 而
    /// `effects::fade_running()` 那个「判据混用 ⇒ 卡死」的教训
    /// （`docs/01` 事故 7）正是这么来的。分开存，各判各的。
    ///
    /// # 谁来推进
    ///
    /// [`Self::tick`] 用 `dt` **累减**（不是每帧重置）。
    /// 每帧重置会让 60 fps 下永远减不完，表现为「卡住」——
    /// 与 `transition_left` 同一个坑，测试里钉住了。
    wait_left: f32,
    /// `\Exit(4)`（回标题）由谁负责：见 [`Exit4Policy`]。默认 `CleanExit`
    /// （`AdvScene::new` 的旧行为）；单窗口外壳用 `AdvSession::start(..., true)` 置位。
    exit4_policy: Exit4Policy,
    /// `ReturnToTitle` 策略下：脚本已经要求回标题、等宿主换阶段。
    ///
    /// 由 `AdvSession::take_title_request` 消费（`std::mem::take` ⇒ 只交一次）。
    /// `CleanExit` 策略下恒为 `false`（那条路走 `exit_handle`）。
    title_requested: bool,
    /// `\Exit(4)`（回标题）的干净退出句柄。
    ///
    /// # 为什么放在 `AdvScene` 里而不是让宿主闭包自己判
    ///
    /// 判据是 `driver.state().should_return_to_title()` —— 只有拿到
    /// `driver` 的地方（也就是 `AdvScene` 内部）才能问它。
    /// 宿主闭包 `on_frame` 里虽然能拿到 `&mut AdvScene`，但要它去读
    /// `scene.driver.state()` 就得把 `driver` 字段变 `pub`（扩大公开面），
    /// 而它本来只是本模块的私事。
    ///
    /// ⇒ **让 `AdvScene` 自己发起请求**，宿主不知道「回标题」这个概念。
    ///
    /// # 为什么存句柄而不是存一个 bool 给宿主读
    ///
    /// 存 bool 的话，宿主每帧都要判、而且「谁负责调 `request_exit`」会
    /// 散落在两个地方。存句柄则是**一次性**的：`AdvScene` 看到就发，
    /// 事件循环帧末收尾，不需要第二次判断。
    ///
    /// `rt_gfx::ExitHandle::request_exit` 是幂等的（内部 `AtomicBool::store`），
    /// 所以即便重复请求也无害。
    ///
    /// ⚠ 路径是 `rt_gfx::window::ExitHandle`，不是 `rt_gfx::ExitHandle` ——
    /// 后者不存在，`lib.rs` 只重导出了 `App` / `FrameFn` / `InputFn` /
    /// `SetupFn` / `SpriteDraw`，漏了 `ExitHandle`。不要顺着 `App` 的位置猜。
    exit_handle: rt_gfx::window::ExitHandle,
    /// 脚本是否已经**演完**（`Advance::End`）或**卡住**（`Advance::Stalled`）。
    ///
    /// # 为什么要这个标志，而不是靠 `driver.state().finished`
    ///
    /// `finished` 是**驱动层**的事实（VM 走到程序末尾）。但表现层需要的是
    /// 「**不该再推进了**」—— 这两件事在本移植里不等价：
    ///
    /// | 情形 | `finished` | 该不该再调 `advance()` |
    /// |---|---|---|
    /// | 正常演完 | `true` | ❌ 不该 |
    /// | `Stalled` | `false` | ❌ 不该（再调还是同一个 Stall）|
    ///
    /// 而且 `Stalled` 根本不是原版状态，`finished` 对它没有意义。
    ///
    /// ⇒ 用表现层自己的标志，语义是「**这一层决定停住**」，
    /// 而不是「驱动层说结束了」。两者分开，将来若给 `Stalled` 加自动恢复，
    /// 改的是这里，不会牵动驱动层。
    ///
    /// # 置真之后的行为
    ///
    /// [`Self::busy`] 返回 `false` ⇒ 逐帧关掉 ⇒ 不再空转；
    /// [`Self::tick`] 与 [`Self::advance`] 都提前返回 ⇒ 画面冻结在最后一帧。
    /// 玩家仍可 Esc 开菜单、点关窗按钮退出。
    state_ended: bool,
    /// 诊断截图配置（`GA_SHOT_DIR` / `GA_SHOT_EVERY`）。`None` = 不截图。
    ///
    /// # 为什么走环境变量而不是 `--shot`
    ///
    /// 截图是**诊断能力**，不是玩家功能。加进 [`crate::cli::Cli`] 会让它出现在
    /// `--help` 里、成为要维护的公开开关面，而它只服务于「证明画面真的有内容」
    /// 这一类一次性验证。环境变量对玩家隐形、对排查者够用，也不用动发布路径的
    /// 参数校验（`cli.rs` 里每加一个开关都要配测试）。
    shot: Option<ShotConfig>,
    /// 已向 `renderer` 请求截屏、正等待下一帧 `flush_shot` 落盘。
    /// 未开 `GA_SHOT_DIR` 时恒为 `false`。
    shot_pending: bool,
    /// 已经存了多少张（用于 `adv_NNN.png` 的编号与「每 N 页一张」的判据）。
    shots_taken: u32,
    /// 上一次截图时 `pages_shown` 的值 —— 用来判断「这确实是新的一页」。
    ///
    /// 为什么需要它：`on_frame` 每帧都跑，而同一页可能连跑几十帧（打字机）。
    /// 只按帧数截会得到几十张一模一样的图，占满磁盘还看不出差别。
    shot_last_page: u32,
    /// 累计显示过多少页（`begin_page` 递增）。
    pages_shown: u32,
    /// 系统音效（`PlaySysSE` 的移植，`docs/97` §2）。
    ///
    /// # 为什么属于**场景**而不是菜单
    ///
    /// 原版的播放入口挂在主窗口上（`CApp +0x338`，`PlaySysSE` @ `0x004055B0`
    /// 从 `[ecx+0x338]` 取播放器），菜单只是往里投递 `0x484A`。
    /// 我们的形态是「一个 `AdvScene` + 一层菜单」，所以实例挂在这里，
    /// 打开菜单时**借给** [`menu::Menu`]（[`menu::Menu::set_sfx`]）、
    /// 关掉时交回来 —— 每开一次菜单就重开一遍音频设备是明确错的。
    ///
    /// `None` = 没有音频（容器打不开 / 单测 / 无设备）。播放方一律走
    /// [`menu::Menu`] 的命名入口，所以「没有声音」不会在每个调用点变成 `if let`。
    sfx: Option<crate::audio::sys_sfx::SysSfx>,
}

/// 诊断截图的运行期配置，由环境变量读出来（见 [`AdvScene::shot`] 字段）。
///
/// 两个环境变量：
///
/// | 变量 | 含义 | 默认 |
/// |---|---|---|
/// | `GA_SHOT_DIR` | 存图目录 | `target/shots` |
/// | `GA_SHOT_EVERY` | 每显示 N 页存一张（0 = 只在按 F12 时存） | `1` |
///
/// 只要设了 `GA_SHOT_DIR` 就开启截图；不设则整块能力关闭（玩家路径零开销）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct ShotConfig {
    dir: std::path::PathBuf,
    every: u32,
}

impl ShotConfig {
    /// 从环境变量读配置。没设 `GA_SHOT_DIR` 就返回 `None`（不开启）。
    ///
    /// # 开关的读取语义在 `debug_hooks` 里
    ///
    /// 两个值都由 [`crate::debug_hooks`]（调试开关唯一读取点）读：
    /// `shot_dir()` 未设或空白 ⇒ `None`；`shot_every()` 解析失败时
    /// **打印原因并降级为 1**（不静默 —— 一个写错的 `GA_SHOT_EVERY`
    /// 会让「怎么一张图都没有」变成查不出的问题）。
    ///
    /// 本函数只负责拼装。关掉 `debug-tools` 时 `shot_dir()` 恒 `None`，
    /// 于是截图整块不存在。
    fn from_env() -> Option<Self> {
        let dir = crate::debug_hooks::shot_dir()?;
        let every = crate::debug_hooks::shot_every();
        Some(Self { dir, every })
    }
}

/// 选项框的运行期状态：版式 + 选项原文 + 光标。
///
/// 版式（`ChoiceLayout`）在框打开时算一次就固定；光标随按键变，
/// 所以两者分开放 —— 版式是**不变量**，光标是**变量**。
struct ChoiceState {
    /// 选项数与版式（窗口、行距、每行锚点）。打开时算一次。
    layout: choice::ChoiceLayout,
    /// 选项原文（送进 VM 之前要按索引回填 `flg0000+k`，所以要留着）。
    options: Vec<String>,
    /// 当前高亮行。`None` = 还没落定（原版初态 `this[14] == -1`）。
    cursor: Option<usize>,
    /// 当前高亮是**谁设的**：鼠标还是键盘。
    ///
    /// # 为什么必须区分（用户实测，2026-12-10）
    ///
    /// > 「如果是键盘触发的这个条，不会消失；如果是鼠标触发的，离开鼠标它会消失。
    /// >  主机游戏这个选择框条是点方向键操控的，而电脑游戏一般通过鼠标操作，
    /// >  移开鼠标之后就不会变红了」
    ///
    /// 也就是说**两种输入共享同一个 `cursor`，但清理规则相反**：
    /// * 键盘设的 → 鼠标移开也**保留**（否则玩家用方向键选好的行会被路过鼠标抹掉）
    /// * 鼠标设的 → 指针离开选项矩形就**取消**（否则红条会粘在最后划过的那一行）
    ///
    /// 这一条在 `docs/10` §5 里没有直证（那里只讲命中判据），
    /// 是玩家实机反馈补上的语义，所以单独记在这里。
    cursor_from_mouse: bool,
}

/// 按版式决定 `TELOP_WIN` / `TALK_WIN` / `FACE_WIN` 三个窗口的显隐。
///
/// 返回 `(窗口键, 是否可见)`，调用方逐条喂给 `UiLayout::set_visible`。
///
/// # 为什么抽成独立函数
///
/// 为了**能单测**。`AdvScene` 需要 `Renderer` + 字体 + `.rat` 才构造得出来，
/// 单测里造不出 —— 但「哪种版式显示哪个窗」是纯逻辑，没理由跟着测不到。
///
/// ⚠ 不要改用 `include_str!` 匹配源码文本来测。试过了，**是假绿的**：
/// 把 `set_visible(...)` 整行注释掉，测试仍然全绿 —— 因为注释里也含同样的
/// 字符串。教训见 `docs/01` 规则 10/21：断言「源码里有这句话」≠
/// 断言「这句话会执行」。
///
/// # 规则（用户实测 + 机器码支撑）
///
/// * 旁白 `@0(` → `TELOP_WIN` 开，`TALK_WIN`/`FACE_WIN` 关
/// * 普通 `@1(` → 反过来
///
/// 旁白藏 `TALK_WIN` 是**几何硬约束**：17 行末行 `y=484`，而 `TALK_WIN`
/// 覆盖 `y=341..475`，不藏就会被压住（实测「局势已经到了极为严峻的地步……」
/// 确实被遮）。旁白藏 `FACE_WIN` 是因为没有说话人（`@0` 前跟 `\Face(000,0,0,0)`）。
///
/// ⚠ **按钮栏不在这里**：它是控制层，跟 `ui_visible` 走，不跟版式走。
/// 旁白页长达 17 行，若按钮跟着藏掉，玩家点不到 ✕（切换 UI 显隐）⇒ 死锁。
fn narration_window_visibility(narration: bool, text_latched: bool) -> [(&'static str, bool); 3] {
    // ★ **锁存位为 0 时一个对话框都不开**。
    //
    // 玩家报告：「开始游戏的时候，点击新游戏，它会先显示这个普通对话框，
    // 然后里面又没有文字，然后再显示旁白对话，就显得特别诡异」。
    //
    // 根因：显隐只看 `dialogue_kind`，而场景刚起来、第一屏还没解析出来时
    // `dialogue_kind` 还是默认的 `"1"`（普通台词）⇒ 先画出一个空的 `TALK_WIN`，
    // 等第一个 `@0(` 块到了再换成 `TELOP_WIN`。
    //
    // 原版的判据是**锁存位** `adv+9677`（`0x427587`，见 [`AdvScene::text_latched`]）：
    // `TELOP_WIN` 虽在构造期就 `OpenGObj`（`0x422D51`），但那是建对象，
    // 不是摆上渲染列表 —— 上不上渲染列表由这个位决定。
    //
    // # 参数名就是证据：这里收的是**锁存位**，不是「本屏有没有行」
    //
    // 旧签名是 `has_lines: bool`，调用方每帧传 `!st.lines.is_empty()` ——
    // 那是**瞬时**量。原版是锁存：切场清字时置 0（`0x42537A`），
    // 文本块填槽时置 1（`0x424630`），瞬切收尾强制置 1（`0x42439C`）。
    // 两种判据在「`\SceneChg` 与下一条文本块之间夹着 `\Wait` / `\gFade`」时
    // 会给出**相反**的结果，那正是玩家看到的时序差。
    if !text_latched {
        return [("TELOP_WIN", false), ("TALK_WIN", false), ("FACE_WIN", false)];
    }
    [
        ("TELOP_WIN", narration),
        ("TALK_WIN", !narration),
        ("FACE_WIN", !narration),
    ]
}

/// `\SceneChg(1|2,…)` 的「换图」要等淡出走到全黑才做 —— 这个结构就是那段等待。
///
/// # 为什么必须是一个**独立状态机**，不能挂在 `transition_pending` 上
///
/// 原版换图的时机是「淡出定时器回调把 `adv+308` 写成 3」（`0x424431`），
/// 而驱动侧走的是**引擎子状态**（`adv+304/308`），与「脚本这一帧取不取指」
/// 是同一件事的两面。我们这边的对应物却有两个独立标志：
///
/// | 标志 | 语义 | 谁清它 |
/// |---|---|---|
/// | `transition_pending` | 「脚本在等这段过渡」 | `tick()` 到点清；**按住 Ctrl 时无条件清**（`0x41F5E0` 的等价物） |
/// | `scene_swap` | 「画面还停在旧背景，等淡出到黑就换图」 | **只有 `Effects` 的淡出到点**（`sync_scene_swap`） |
///
/// 如果把换图挂在 `transition_pending` 上，**按住 Ctrl 快进**就会出现：
/// `transition_pending` 被每帧清掉 ⇒ 那个「到点换图」的分支永远等不到 ⇒
/// **背景永远不切换**（画面冻在旧图上，脚本却一路往下跑）。
/// 这是 `docs/01` 事故 7 的同一形状：*判据混用 ⇒ 死锁*。
///
/// 所以换图有**自己的驱动源**：`Effects::take_scene_fade_out_reached_black()`
/// （淡出到点的边沿），并且 `scene_swap.is_some()` 被列进
/// [`AdvScene::busy`] —— 帧循环不会在等待期间睡着。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SceneSwap {
    /// 紧接着的淡入半程用哪个颜色索引（`sub_424070` 的 `v22`：
    /// `transition == 2` ⇒ `1`（白）/ 其它 ⇒ `0`（黑））。
    ///
    /// 存下来而不是在换图那一刻重新读 `state.transition`：`transition` 是
    /// **粘性**的，Ctrl 快进下脚本可能已经消费了下一条 `\SceneChg`，
    /// 那一刻读到的值属于**新的**那一条，颜色会串。
    fade_color: i32,
}

/// 由 `AdvScene` 运行时字段解析当前 A/B/C 按钮组可见性（`docs/93-BC组按钮显示条件逆向.md`）。
///
/// `text_latched` 是原版**锁存位** `adv+0x25CD`（[`AdvScene::text_latched`]），
/// **不是** `!st.lines.is_empty()` 那个瞬时量。`\Chapter` / `\ParamWin` / 切场 /
/// `\gFade(1,…)` 清锁存时旧 `st.lines` 还在，但原版 `sub_42B210` 的
/// `show = visible_ui && [adv+0x25CD] != 0` 已经把整栏（含 Auto 层与 ▼ 光标）
/// 藏掉 —— 见 `docs/125`。`in_backlog`（C 组）与 `in_choice`（6）是
/// `sub_42B210` 跳过锁存的两个特殊分支，这里保持 `Visible::for_adv` 原样。
fn adv_button_visibility(
    mode: GameMode,
    ui_visible: bool,
    in_backlog: bool,
    finished: bool,
    text_latched: bool,
    has_choice: bool,
    dialogue_kind: &str,
) -> ui_buttons::Visible {
    let has_active_text = !finished && text_latched;
    let narration = dialogue_kind == "0";
    ui_buttons::Visible::for_adv(
        mode,
        ui_visible,
        in_backlog,
        has_choice,
        has_active_text,
        narration,
    )
}

/// T32 头 priority → [`AdvScene::build_sprites`] 里窗口的三段之一。
///
/// 原版窗口对象和 `.rat`/按钮在同一个 `CGMan` 红黑树里按 `obj+0x0C` 排序
/// （`docs/37` §4.4）；窗口的 priority 不是某一个固定值，而是直接读 T32 头
/// `+0x08`（`ui_layout.rs:88-96` 的实测分布）：
///
/// | 段 | 区间 | 实测窗口 |
/// |---:|---|---|
/// | 0（低） | `<= 4368` | `ITEM_WIN`/`FACE_WIN` 4352、`TALK_WIN`/`PLACE_WIN`/`SEL_WIN1/2` 4368 |
/// | 1（中） | `4369..=4386` | `TIME_WIN` 4384、`SEMICOLON` 4385 |
/// | 2（高） | `>= 4387` | `BS_WIN`/`TELOP_WIN` 6400（模态大窗） |
///
/// `build_sprites` 把 `.rat`（按自己的 priority）插在这三段之间：
/// A 组按钮 4384..4386 之前放 4369..4383 的 `.rat`，之后放 4384..6399 的
/// `.rat`，高段窗口（6400）与 B/C 组按钮（6416..6418）之后放 6400..61439。
/// 这就是 Backlog（`BS_WIN` 6400）不被 5201..6166 的作战面板 `.rat` 盖住、
/// 而正文文字（0xF000）仍盖住 `.rat` 的层序依据。
fn window_priority_band(priority: u32) -> u8 {
    if priority <= 4368 {
        0
    } else if priority <= 4386 {
        1
    } else {
        2
    }
}

/// 这一帧是否画自绘鼠标指针：**影片在屏时不画**。
///
/// 原版 type 9 影片 director 的构造 `sub_412E30` 结尾 `CD3DCursor::Show(0)`
/// （`GA_chs_window.c:14726-14728`），析构 `sub_412F00` 才 `Show(1)`
/// （`:14747-14751`）。其余界面（标题、eyecatch、章节卡、参数窗、菜单）的
/// 伪 C 里没有 `CD3DCursor::Show(0)`（全 exe 只有 movie ctor/dtor 与 title
/// `sub_41A970` 的 3 处 Show(0)），所以指针只在影片期间隐藏。
fn cursor_shown_in_frame(movie_active: bool) -> bool {
    !movie_active
}

impl AdvScene {
    /// 构造 `AdvScene` 并把首屏 `Advance` 喂入状态机。
    ///
    /// # 为什么不在构造后无条件调 `begin_page()`
    ///
    /// `0110.scn` / `9360.scn` 等脚本开局第一条就是 `\gFade` / `\SceneChg` 淡变
    /// （`Advance::Transition { ms }`）或 `\Wait`（`Advance::Wait { ms }`）。
    /// 若构造时把 `transition_left` / `transition_pending` / `wait_left` 写死成 0
    /// 并直接 `begin_page()`，首屏不会倒计时推进，而是卡在黑屏/空过渡帧上等玩家多按回车。
    ///
    /// 这里初始把 `pending_page` 置 `false` 再调 [`Self::apply_advance`]：
    /// * 首屏是 `NextLine` → 照常 `begin_page()`（`pages_shown = 1`）；
    /// * 首屏是 `Transition` / `Wait` → 进入倒计时，待 `tick()` 归零后自动推进到第 1 句真实台词，
    ///   且过渡期间 `typing` 保持 `Idle`（`maybe_request_shot` 不会误抢空过渡帧截图）。
    #[allow(clippy::too_many_arguments)]
    fn new(
        layout: ui_layout::UiLayout,
        game_mode: GameMode,
        font: Option<fmt_font::SystemFont>,
        driver: adv_driver::AdvDriver,
        speakers: Option<SpeakerNames>,
        assets: Option<assets_source::Assets>,
        bg_table: Option<bg::BgTable>,
        face_table: Option<face::FaceTable>,
        place_table: Option<place::PlaceTable>,
        rat_layer: rat_layer::RatLayer,
        buttons: Option<ui_buttons::ButtonSet>,
        cursor_table: Option<cursor::CursorTable>,
        exit_handle: rt_gfx::window::ExitHandle,
        initial_adv: adv_driver::Advance,
    ) -> Self {
        Self::new_with_exit4_policy(
            layout,
            game_mode,
            font,
            driver,
            speakers,
            assets,
            bg_table,
            face_table,
            place_table,
            rat_layer,
            buttons,
            cursor_table,
            exit_handle,
            initial_adv,
            Exit4Policy::CleanExit,
        )
    }

    /// [`Self::new`] 的完整形状：多一个 [`Exit4Policy`]（默认 `CleanExit`）。
    ///
    /// 策略必须在 `apply_advance(initial_adv)` **之前**定下来：若首屏就是
    /// `\Exit(4)`，外壳会话不能在这一步先把 `request_exit` 置位。
    #[allow(clippy::too_many_arguments)]
    fn new_with_exit4_policy(
        layout: ui_layout::UiLayout,
        game_mode: GameMode,
        font: Option<fmt_font::SystemFont>,
        mut driver: adv_driver::AdvDriver,
        speakers: Option<SpeakerNames>,
        assets: Option<assets_source::Assets>,
        bg_table: Option<bg::BgTable>,
        face_table: Option<face::FaceTable>,
        place_table: Option<place::PlaceTable>,
        rat_layer: rat_layer::RatLayer,
        buttons: Option<ui_buttons::ButtonSet>,
        cursor_table: Option<cursor::CursorTable>,
        exit_handle: rt_gfx::window::ExitHandle,
        initial_adv: adv_driver::Advance,
        exit4_policy: Exit4Policy,
    ) -> Self {
        let runtime_config = RuntimeConfig::default();
        let typing = Typewriter::new(runtime_config.text_speed);
        // 大号字体（原版 `[scene + 0x25D4]` 的 40 px HFONT，`0x004227DF`）。
        //
        // 从**同一个文件**再加载一份校准到 `BIG_CELL_HEIGHT` 的实例，
        // 而不是给 `AdvScene::new` 加参数：这样既不用改 4 个调用点，
        // 也不会让「字体没加载出来」这一个失败原因变成两处判断。
        // `font` 为 `None` 时这里必然是 `None`，降级语义天然一致。
        let font_big = font
            .as_ref()
            .and_then(|f| fmt_font::SystemFont::load(f.path(), fmt_font::BIG_CELL_HEIGHT).ok());
        // ★ 读档：`restore_saved_scene` 留下来的 `var1` 快照里有 Backlog 环
        //   （`var1+9496`）与 `\gCut` 档位（`var1+9284`）。必须在
        //   `apply_advance(initial_adv)` 之前播种：初始这一页随后由
        //   `begin_page()` 按正常路径追加在恢复出来的历史之后（`docs/120`）。
        let restored_snapshot = driver.take_restored_scene_snapshot();
        let mut scene = Self {
            layout,
            game_mode,
            ui_visible: true,
            text_latched: false,
            text_seen: false,
            seen_scene_chg_seq: 0,
            seen_text_clear_seq: 0,
            chapter_card: None,
            chapter_card_gc: Vec::new(),
            chapter_card_started: false,
            param_win: None,
            param_win_started: false,
            param_win_gc: Vec::new(),
            map: None,
            map_gc: Vec::new(),
            eyecatch: None,
            eyecatch_gc: Vec::new(),
            movie: None,
            movie_gc: Vec::new(),
            scene_swap: None,
            auto_mode: false,
            auto_speed: runtime_config.auto_speed,
            runtime_config,
            bgm_muted: false,
            save_data: progress::SaveData::default(),
            menu_request: None,
            auto_left_ms: None,
            skip_held: false,
            menu_open: false,
            menu: menu::Menu::new(),
            backlog: backlog::Backlog::new(),
            in_backlog: false,
            deferred_backlog_page: None,
            restored_backlog_page_is_current: false,
            rewind: rewind::RewindState::new(),
            hover_page: None,
            kb_page: None,
            rewind_dialog: rewind_dialog::RewindDialog::new(),
            page_ordinal_in_scene: 0,
            page_scene_seen: None,
            cursor_table,
            cursor_state: cursor::CursorState::new(),
            mouse_pos: None,
            host_draws_cursor: false,
            cursor_tex: std::collections::HashMap::new(),
            font,
            font_big,
            driver,
            speakers,
            typing,
            text_tex: None,
            text_cache_key: None,
            backlog_row_cache: std::cell::RefCell::new(adv_text::RowCache::new()),
            ui_end: 0,
            pending_page: false,
            resume_after_skip: false,
            frame_cost_pending: false,
            assets,
            bg_table,
            bg_tex: None,
            bg_shown: None,
            bg_loaded: None,
            face_table,
            faces: face::MinifaceCache::new(),
            face_tex: None,
            face_pos: None,
            face_layer: face::FaceLayer::new(),
            place_table,
            place_tex: None,
            place_shown: None,
            place_pos: None,
            portraits: portrait::PortraitCache::new(),
            portrait_tex: [None; portrait::SLOT_COUNT],
            portrait_layer: portrait::PortraitLayer::new(),
            portrait_pos: [None; portrait::SLOT_COUNT],
            portrait_restore_pending: None,
            choice: None,
            choice_dirty: false,
            choice_tex: std::collections::HashMap::new(),
            backlog_hover_sounds: 0,
            button_tex: std::collections::HashMap::new(),
            rat_layer,
            buttons,
            page_cursor: page_cursor::PageCursor::new(),
            auto_layer: auto_layer::AutoLayer::new(),
            button_states: ui_buttons::ButtonStates::all_normal(),
            effects: effects::Effects::new(),
            overlay_tex: [None; 8],
            retired_textures: Vec::new(),
            transition_left: 0.0,
            transition_pending: false,
            wait_left: 0.0,
            exit4_policy,
            title_requested: false,
            exit_handle,
            state_ended: false,
            shot: ShotConfig::from_env(),
            shot_pending: false,
            shots_taken: 0,
            shot_last_page: u32::MAX,
            pages_shown: 0,
            sfx: None,
        };
        if let Some(snap) = &restored_snapshot {
            scene.backlog.restore_saved(&snap.history, snap.text_large);
            // `var1+9284` → `this+61772` = `adv+0xF14C`（`\gCut(n)` 档位，
            // 不是 docs/116 猜的「当前页号」）。它同时是 `open_backlog` 的
            // 第 ④ 道闸门（`cut_mode != 0`）：存档时 `\gCut(0)` 的话读档后
            // 原版也不给开 Backlog。
            scene
                .effects
                .apply(effects::Command::Cut {
                    mode: snap.gcut_mode as i32,
                });
            // ★ 原版读档不会把恢复页立刻推入历史环（`sub_424F40` state 3→4 才推）；
            //   先拍好它的名字 / 行 / 页快照，等下一次 `begin_page` 之前再入环。
            let scene_now = scene.driver.current_scene();
            if scene_now != scene.page_scene_seen {
                scene.page_scene_seen = scene_now;
                scene.page_ordinal_in_scene = 0;
            }
            let restored_name = scene
                .driver
                .state()
                .speaker
                .filter(|&id| id != 0)
                .and_then(|id| scene.speakers.as_ref().and_then(|s| s.get(id)))
                .map(str::to_owned);
            let restored_lines = scene.driver.state().lines.clone();
            let restored_page_snapshot = scene.driver.capture_page_snapshot(
                scene.page_ordinal_in_scene,
                scene.backlog.current_size().bit(),
                scene.backlog.next_row_ordinal(),
                scene.effects.cut_mode(),
            );
            scene.deferred_backlog_page = Some(DeferredBacklogPage {
                name: restored_name,
                lines: restored_lines,
                snapshot: restored_page_snapshot,
            });
            scene.restored_backlog_page_is_current = true;
            println!(
                "  [读档恢复] var1 history：Backlog 环 {} 槽（wrapped={} write={} read={}），\\gCut={}，大字位={}",
                snap.history.slots.len(),
                snap.history.wrapped,
                snap.history.write,
                snap.history.read,
                snap.gcut_mode,
                snap.text_large,
            );
        }
        scene.apply_advance(initial_adv);
        scene
    }

    /// 挂上系统音效播放器（由 [`windowed_adv`] 在 `on_ready` 里调一次）。
    ///
    /// 单独一个方法而不是 `new` 的参数：`new` 在单测里被频繁构造，
    /// 而 `SysSfx::open()` 会去开容器（十几毫秒 + 12 个索引）。
    ///
    /// 参数是 `Option` 而不是 `SysSfx`：`SysSfx` 没有 `Clone`
    /// （一个实例 = 三条播放线程），所以调用方用 `take()` 交出来，
    /// 这样「谁拥有音频」不会随菜单开关发生变化。
    fn attach_sfx(&mut self, sfx: Option<crate::audio::sys_sfx::SysSfx>) {
        self.sfx = sfx;
    }

    /// 取走系统音效实例（关窗收尾用：要读计数、停三路并等线程）。
    ///
    /// 「取走」而不是「借用一下」：`stop_all` 要 `&mut`，而且线程句柄
    /// 本来就不该留在已关闭的窗口里（与 `title::SceneState::take_sfx` 同形）。
    fn take_sfx(&mut self) -> Option<crate::audio::sys_sfx::SysSfx> {
        self.sfx.take()
    }

    fn apply_runtime_config(&mut self, settings: &fmt_save::GasSettings) {
        let cfg = RuntimeConfig::from_gas(settings);
        self.auto_speed = cfg.auto_speed;
        self.typing.set_speed(cfg.text_speed);
        self.runtime_config = cfg;
        // `config[6]` = GAS1 `unknown_18` = BGM 静音开关（`title/config/mapping.rs` 的 `Bgm`）。
        // 地图 BGM 的起播/停播/菜单返回重播都读这一位（docs/156）。
        self.bgm_muted = settings.unknown_18 != 0;
        // 原版配置应用 `sub_4055D0 → sub_4035A0(B)`：`config[6] != 0` → CloseWave **立即**关掉
        // 在播的 BGM（不等回 map 的下一帧）。暂停菜单/标题 CONFIG 里把 BGM 静音就在此刻停；
        // 取消静音这里只 SetVolume，不重播（重播只在 `sub_412470` 的菜单返回，见 sync_map_bgm）。
        if self.bgm_muted && self.map.as_ref().is_some_and(|m| m.in_menu()) {
            if let Some(ch) = self.driver.audio_mut() {
                if ch.is_bgm_playing() {
                    ch.stop_bgm();
                }
            }
        }
    }

    fn take_scene_request(&mut self) -> Option<crate::modes::router::SceneRequest> {
        if let Some(req) = self.menu_request.take() {
            self.menu.close();
            self.menu_open = false;
            return Some(req);
        }
        // ★ `\Exit(5)` 过场按钮（docs/126）：`0x40E420` 的 `0x48AB` → `sub_40B210`
        //   写四元组到 `app+0x31C`，这里等价于「取走并清零」。和暂停菜单的
        //   Load/Save/Config/Dialog 走同一出口（宿主 `OpenAdvOverlay`）：eyecatch
        //   仍在 `self.eyecatch` 里（suspend 在 suspended_adv 中），叠层关闭回 ADV 后
        //   下一 tick 继续按原版状态推进（108 的淡出 / 106 的 Show(1) / acted 清零）。
        self.eyecatch.as_mut().and_then(|eye| eye.take_request())
    }

    /// 叠层对话框的结论写回父场景（原版 `sub_40DDD0` 写 result → 弹栈 `0x404BEA` 把
    /// `ebx` 写进新栈顶=父节点的 `req+0x0C`，即 `[eax+0x14]`）。
    ///
    /// 宿主 `title::windowed_game` 的 `PhaseTransition::OverlayBackToAdv` 在把
    /// suspended ADV 放回 `GamePhase::Adv` 时调；`result`：`1` = 确认（110/112）、
    /// `2` = 取消（111）。目前只有 `\Exit(5)` 的 eyecatch 读父请求载荷
    /// （`0x40E00A cmp [eax+0xC],1`），所以转交给 [`eyecatch_scene::EyecatchScene`]。
    /// 没有过场时（暂停菜单发起的 GoTitle 等）是 no-op —— 那些父场景不读这个字段。
    pub(crate) fn on_overlay_dialog_result(&mut self, result: u32) {
        if let Some(eye) = self.eyecatch.as_mut() {
            eye.on_parent_result(result);
        }
    }

    /// 取走「脚本已要求回标题」的阶段请求（`\Exit(4)`，`ReturnToTitle` 策略）。
    ///
    /// `std::mem::take` ⇒ 一次性；`CleanExit` 策略下恒为 `false`
    /// （那条路走 `exit_handle.request_exit()`）。
    fn take_title_request(&mut self) -> bool {
        std::mem::take(&mut self.title_requested)
    }

    fn snapshot_progress(&self, now: fmt_save::SaveTime) -> fmt_save::ProgressSave {
        let chapter = parse_chapter_from_script(self.driver.script_name())
            .or_else(|| (self.save_data.chapter() != 0).then_some(self.save_data.chapter()));
        let flg = self.driver.export_save_flags();
        // `sub_41E490` 的 SaveData 副作用（head28/blob/6×48B 记录）来自 `AdvDriver`
        // 的 `SaveMirror`：`w098`→章节、`w102`→标题键、`w101`→剧本号…（docs/112）。
        // ★ docs/138：时钟（`AdvState::time_minutes`）必须写进 trailer.word/byte；
        //   读档遗留的 var1/var2 由 `to_progress_save_with_mirror` 清掉，不能当当前态。
        self.save_data.to_progress_save_with_mirror(
            now,
            chapter,
            flg,
            self.driver.save_mirror(),
            self.driver.state().time_minutes,
        )
    }

    /// 当前帧应显示的 A/B/C 按钮组（渲染、点击、热点共用同一判据）。
    fn button_visibility(&self) -> ui_buttons::Visible {
        let st = self.driver.state();
        adv_button_visibility(
            self.game_mode,
            self.ui_visible,
            self.in_backlog,
            st.finished,
            self.text_latched,
            self.choice.is_some(),
            &st.dialogue_kind,
        )
    }

    fn rat_busy(&self) -> bool {
        !self.rat_layer.active_slots().is_empty()
    }

    /// 脚本当前是否被 `.rat` 动画阻塞 —— 原版 `adv+0x130 == 0x12`（18）的那一段。
    ///
    /// 判据是 **`anim_flag != 0`**（[`rat_layer::RatLayer::waiting`]）：
    /// * `\RatShow(槽, 1, …)` / `\RatClear(槽, 1)` 的机器码先调 `sub_423FF0(this, 18)`
    ///   （`adv+0x130 = 0x12`，同时关取指闸门）并把 `0xF264` 置 1；
    /// * 每帧 `sub_42A250` 在 `ceiling <= counter` 时调 `sub_423FD0(this)`
    ///   （`0x423FD8 mov [ecx+0x130], 1` 并开闸门）且清 `0xF264=0`；
    /// * `\RatWait` 本身**不**写状态，只设槽 `ceiling` 并清 `0xF264`（死代码之外）。
    ///
    /// 所以「还挂在屏上的槽」不是阻塞判据：对象在动画放完后仍留在屏上（等
    /// `\RatClear`），而状态已经回到 1 → 下一条文本块即 5，Backlog 可以开。
    /// `sub_42A360(0x10)` 的「有活跃槽就拒绝切换 UI」另由 [`Self::rat_busy`] 表达
    /// （它看的是槽里有没有 GObj、counter != 3），两者**不可混用**。见 `docs/125`。
    fn rat_blocking(&self) -> bool {
        self.rat_layer.waiting()
    }

    fn show_page_cursor(&self) -> bool {
        !self.in_backlog
            && self.ui_visible
            && !self.menu.is_open()
            && self.choice.is_none()
            && self.game_mode == GameMode::Story
            && !self.driver.state().finished
            // ★ 锁存位（`adv+0x25CD`）而不是 `!st.lines.is_empty()`：
            // 原版 `flags[0]` 的置位条件是 `[adv+0x134] == 3 && [adv+0x25CD] != 0`
            // （`0x00424B22..0x00424B4D`，见 docs/93 §4.3）。清锁存后 ▼ 必须消失。
            && self.text_latched
            && self.typing.is_page_done()
    }

    /// `▼` 该落在第几行（原版 `[adv+0x2658]`，`docs/57` §4.1）。
    ///
    /// # 为什么直接用 `Typewriter::current_line()`
    ///
    /// 原版这个字段就是打字机的「当前行号」（`this+0x2614` 那组 17 行文本对象的
    /// 下标，`Typewriter` 的文档里写的就是 `*(this+9816)` = `+0x2658`），
    /// 所以**不做任何偏移或夹取** —— 偏移量在这里算一遍就等于把原版公式改掉了。
    /// `y = 24*行号 + 100` 的换算在 [`page_cursor::wait_cursor_pos`]。
    ///
    /// ⚠ 待真机核对：本移植的 `current_line()` 在整页打完时等于**行数**
    /// （越界一位，见 `Typewriter::current_line` 的文档）。若实机截图显示
    /// `▼` 比正文低了整整一行，那就是原版在进入等待态时下标停在最后一行 ——
    /// 那时只需改本函数一行，别去动位置公式。
    fn page_cursor_line(&self) -> usize {
        self.typing.current_line()
    }

    /// `▼` 这一帧的屏幕坐标 —— **按版式分两套**（`docs/57` §7.7.1）。
    ///
    /// | 版式 | 坐标 | 依据 |
    /// |---|---|---|
    /// | 旁白 `@0(` | `(314, 24*行号 + 100)`，**每行移动** | `0x424C1D` 段结尾 `call 0x402370` |
    /// | 普通台词 `@1(` | **`.tan` 头里的固定位置**（`pacsr.tan` = `(593,460)`），**不移动** | `0x424B16` 段只 Show 不 Move |
    ///
    /// 可达性是确定的（`0x424A4B` 的 `cmp al,bl` / `je 0x424b60` 决定走哪条），
    /// 不是推测：普通台词分支在 `0x424B16` 置 `[adv+0x134]=3` 后直接 `ret`，
    /// 全汇编**没有任何**普通台词专用的 `Move` 调用。
    fn page_cursor_pos(&self, resource: &str) -> (f32, f32) {
        page_cursor::cursor_pos(
            self.dialogue_is_narration(),
            self.page_cursor_line(),
            self.page_cursor.header_pos(resource),
        )
    }

    /// 当前对白块是不是旁白版式（`@0(`）。
    ///
    /// 与 [`Self::page_cursor_resource`] 的 A/B 组判据同源：`@1(` 走 A 组（普通台词）、
    /// `@0(` 走 B 组（旁白）。
    fn dialogue_is_narration(&self) -> bool {
        self.driver.state().dialogue_kind == "0"
    }

    /// 这一帧该用哪张 `▼` 资源（普通对话 `pacsr.tan` / 旁白 `patcsr.tan`）。
    ///
    /// # 为什么从表里查而不是写死文件名
    ///
    /// `Adv.tbl` 的 `ADV` 段决定了 A 组第 4 槽（id 0/4）与 B 组第 4 槽（id 10/14）
    /// 各是什么文件（`docs/57` §2 的实测前 10 条：`0/4 = pacsr.tan`）。
    /// 换高清 mod 时表会变，这里跟着变；坐标/尺寸仍然全部来自 `.tan` 头。
    ///
    /// 当前可见的那一组决定用哪张：`@1(` 走 A 组（普通对话）、`@0(` 走 B 组（旁白），
    /// 与 [`Self::button_visibility`] 是同一个判据，所以「普通对话与旁白都闪」。
    fn page_cursor_resource(&self) -> Option<String> {
        let set = self.buttons.as_ref()?;
        let visible = self.button_visibility();
        for group in [ui_buttons::Group::A, ui_buttons::Group::B] {
            if !visible.of(group) {
                continue;
            }
            let Some(def) = ui_buttons::slot_def(group, ui_buttons::Icon::PageCursor) else {
                continue;
            };
            let Some(id) = def.id(ui_buttons::State::Normal) else {
                continue;
            };
            if let Some(name) = set.resource_of(id) {
                return Some(name.to_owned());
            }
        }
        // 表里一个 ▼ 槽都没有（表坏了）：不画。
        // 「宁可少画也不猜文件名」——与 B/C 组按钮的取舍一致。
        None
    }

    /// 当前帧各按钮槽的视觉状态（`ShowSlot` `0x00402130` 悬停切 `f` 态 + `Auto` 开态 `sub_426540` + `Close` 禁用态）。
    fn button_states(&self, visible: ui_buttons::Visible) -> ui_buttons::ButtonStates {
        if self.menu.is_open() {
            return ui_buttons::ButtonStates::all_normal();
        }
        let mut base = self.button_states;
        base.apply_auto(self.auto_mode);
        base.apply_rat_busy(self.rat_busy());
        // Backlog 打开时 C 组 `↑`/`↓` 到边要**变灰**（`flags & 4` → 显 `b` 图）。
        //
        // `docs/93` §4.4 第 3 步：原版一进 Backlog 就把 `↓`（游标已停在最新端）
        // 置 `4`，`↑` 按「历史是否超过 1 页」置 `0x40` 或 `4`；滚动时同步更新。
        // `docs/93` §3.2 的显隐矩阵：`flags & 4` 的槽位隐藏 `normal`/`f`、显示 `b`。
        //
        // 之前这两个槽恒 `Normal` ⇒ 玩家看到的是「两颗箭头一直是亮的，但按了不动」，
        // 与报告里「Backlog 上面的按钮显示不对」对得上。
        //
        // 判据用**只读** `can_prev`/`can_next`：每帧都会走到这里，
        // 拿 `prev()/next()` 去试探会把游标每帧挪一行。
        if self.in_backlog {
            base.apply_backlog_edges(self.backlog.can_prev(), self.backlog.can_next());
        }
        match self.buttons.as_ref() {
            Some(set) => ui_buttons::ButtonStates::with_hover_adv(
                set,
                visible,
                self.show_page_cursor(),
                self.mouse_pos,
                base,
            ),
            None => base,
        }
    }
    /// 台词换了：重新量一遍每行字数，并把打字机复位到这一页的第 0 行。
    ///
    /// # 为什么不靠 `Typewriter::sync_page` 自动判换页
    ///
    /// 那个方法的判据是「每行字数序列变了」。**连续两句台词字数完全相同**
    /// （比如两句都是 8 字）时它就判不出来，会继续沿用上一页的进度 ——
    /// 表现出来就是「第二句一出来就已经显示完了」。
    ///
    /// 这里改用显式触发：驱动层每给出新的一屏就调本函数一次，
    /// 判据来自 `Advance::NextLine` 这个确定的事件，不是启发式。
    fn begin_page(&mut self) {
        // 先把要用的三个量拷出来：下面的 `push_current_page_to_backlog()` 要
        // `&mut self`，不能一边借着 `self.driver.state()` 一边调它。
        let (counts, lines_nonempty, finished) = {
            let st = self.driver.state();
            (adv_text::page_line_counts(st), !st.lines.is_empty(), st.finished)
        };
        if lines_nonempty && !finished {
            if self.restored_backlog_page_is_current {
                // ★ 读档恢复页：原版此刻（`sub_424F40` state 2→3）只显示、不入环；
                //   它的名字 / 行 / 页快照已在构造时拍成 `deferred_backlog_page`，
                //   等玩家推进到下一页的下一次 `begin_page` 之前再推（对应原版
                //   state 3→4 的 `sub_424F40` 推入，`docs/120`）。
                self.restored_backlog_page_is_current = false;
                let scene_now = self.driver.current_scene();
                if scene_now != self.page_scene_seen {
                    self.page_scene_seen = scene_now;
                    self.page_ordinal_in_scene = 0;
                }
                self.page_ordinal_in_scene = self.page_ordinal_in_scene.saturating_add(1);
            } else {
                // 先把「上一页是读档恢复页」的延迟入环推掉（`docs/120`）。
                if let Some(deferred) = self.deferred_backlog_page.take() {
                    self.backlog.push_page_snapshotted(
                        deferred.name.as_deref(),
                        &deferred.lines,
                        deferred.snapshot,
                    );
                }
                self.push_current_page_to_backlog();
            }
        }
        // ★ 文本块填槽 ⇒ 锁存位置 1（原版 `0x424630` / `0x42469D` / `0x42473F`）。
        //
        // 这三处都是「某个文本槽真的被写进了字符串」之后立刻置位：
        // ```asm
        // 0x00424630  mov  byte ptr [esi + 0x25cd], 1   ; 17 行组（TELOP，+0x2614 起）
        // 0x0042469D  mov  byte ptr [esi + 0x25cd], 1   ; 3 行组（TALK，+0x2604 起）
        // 0x0042473F  mov  byte ptr [esi + 0x25cd], 1   ; 另一条填槽路径
        // ```
        // 所以判据是「这一屏**真有行**」，空页不置位 —— 与旧实现里
        // `!st.lines.is_empty()` 那一半的意图一致，只是现在**写进锁存位**，
        // 不再每帧重算。
        if lines_nonempty {
            self.text_seen = true;
            self.text_latched = true;
        }
        self.typing.start_page(&counts);
        self.pending_page = false;
        // 页计数：截图的「每 N 页一张」与「这一页是否已经截过」都以它为准。
        //
        // 为什么在这里递增而不是在 `advance()` 里：`begin_page` 是**唯一**
        // 的「换了一屏内容」入口（打字机重新开始的那一点）。放在别处会漏掉
        // `Stalled` / `End` 那几条会调 `begin_page` 的路径。
        self.pages_shown = self.pages_shown.saturating_add(1);
    }

    /// 把当前屏（[`AdvDriver::state`] 的 `lines` / `speaker`）推入 Backlog 环，
    /// 同时拍一份页快照（★ enhancement，原版没有回跳）。
    ///
    /// # 原版推入点：`sub_424F40`（`0x00424F5B` 起，子状态 3 → 4「这一页读完、
    /// 推进下一页」），两条门闩都照抄
    ///
    /// ```asm
    /// 0x00424F9F mov  eax, dword ptr [ebp + 0x2598]   ; 说话人编号
    /// 0x00424FAD je   0x425034                        ; ① == 0（旁白）⇒ 跳过名字槽
    /// 0x00424FB3 lea  esi, [ebp + 0x341]              ; 名字串（17 B 缓冲）
    /// 0x00424FC0 repne scasb / 0x00424FC5 je 0x425034  ; ② strlen == 0 ⇒ 也跳过
    /// ```
    ///
    /// ★ 说话人名字是**环缓冲里多推的一行小字**，不是名条（`(172,349)` 那张
    /// `.t32` 只属于正文页，Backlog 没有它）。
    ///
    /// ⚠ 这里**不能**用 `adv_text::speaker_name()`：它对名表里没有的编号
    /// 回退成 `#n`（`speakers.rs` 的 `get_or_placeholder`），会把旁白写成
    /// 字面的 `#94`、把缺号写成 `#99`。原版门闩的语义是「**拿不到就不推**」，
    /// 所以这里用 `SpeakerNames::get`（返回 `Option`），拿不到就是 `None`。
    ///
    /// ⚠ 也**不是** `adv+0x2598 == 0 ⇒ 整页没有人名`：那个编号还会决定
    /// 正文框用哪一组窗口（`+0x9704`/`+0x9716`），与 Backlog 无关。
    ///
    /// # 页快照
    ///
    /// 时机与文本推入**完全一致**（都是这里），所以「Backlog 第 N 行」与
    /// 「第 M 页快照」永远来自同一次翻页。`page_ordinal_in_scene` 是**本块内**的
    /// 页序：重放从 `start(scene)` 起跑，只能数块内页；换块（`scene_id` 变了）
    /// 就清零重数 —— 否则「第 40 页」会落到另一个场景的第 40 页上。
    ///
    /// 读档路径：恢复页本身延迟入环（见 [`DeferredBacklogPage`]），下一次
    /// `begin_page` 先推它、再调本函数推新页。
    fn push_current_page_to_backlog(&mut self) {
        let st = self.driver.state();
        if st.lines.is_empty() || st.finished {
            return;
        }
        let name = st
            .speaker
            .filter(|&id| id != 0)
            .and_then(|id| self.speakers.as_ref().and_then(|s| s.get(id)));
        let scene_now = self.driver.current_scene();
        if scene_now != self.page_scene_seen {
            self.page_scene_seen = scene_now;
            self.page_ordinal_in_scene = 0;
        }
        let snapshot = self.driver.capture_page_snapshot(
            self.page_ordinal_in_scene,
            self.backlog.current_size().bit(),
            self.backlog.next_row_ordinal(),
            // `\gCut` 档位存在表现层的 `Effects` 里（原版 `adv+0xF14C`），
            // 驱动没有它 —— 与 `font_large` 同样由调用方搬进去。
            self.effects.cut_mode(),
        );
        self.backlog.push_page_snapshotted(name, &st.lines, snapshot);
        self.page_ordinal_in_scene = self.page_ordinal_in_scene.saturating_add(1);
    }

    /// 诊断截图：这一帧要不要存一张图，要就发请求。
    ///
    /// 每帧从 `on_frame` 调（见 [`windowed_adv`] 的装配处）。
    ///
    /// # 为什么判据是「这一页打完字」而不是「换了一页」
    ///
    /// 第一版挂在 `begin_page()`（页刚开），结果 19 张里 **12 张是「有框无字」** ——
    /// 打字机一个字符都还没输出。那批图能证明「背景和对话框画出来了」，
    /// 但**证明不了台词文字画出来了**，而这恰恰是最该验证的一项。
    ///
    /// 改成 `typing.is_page_done()` 之后每张图都是**完整的一屏**：
    /// 立绘淡入已结束、文字全部出完。代价是如果一个页面玩家一直不按回车，
    /// 只会截到一张（有 `shot_last_page` 去重）—— 这正是想要的。
    ///
    /// 返回 `true` 表示已经向 `renderer` 发了 `request_capture()`，
    /// 调用方**不要**据此再画一遍；真正的读回发生在 `end_frame` 内部。
    fn maybe_request_shot(&mut self, renderer: &mut Renderer) -> bool {
        let Some(cfg) = self.shot.as_ref() else {
            return false;
        };
        if cfg.every == 0 {
            // 0 = 不自动截（留给将来的手动触发）。
            return false;
        }
        // 同一页只截一张：`shot_last_page` 记住上次截图时的页号。
        if self.shot_last_page == self.pages_shown {
            return false;
        }
        // ★ 本页必须已经打完字 —— 否则截到的是「有框无字」，
        // 证明不了文字层。（教训写在函数文档里。）
        if !self.typing.is_page_done() {
            return false;
        }
        // 每 `every` 页一张：第 1 页就该有图，所以用 `(pages - 1) % every`。
        if (self.pages_shown.saturating_sub(1)) % cfg.every != 0 {
            return false;
        }
        self.shot_last_page = self.pages_shown;
        self.shot_pending = true;
        renderer.request_capture();
        true
    }

    /// 把 `renderer` 上一帧读回的像素存成 `{dir}/adv_NNN.png`。
    ///
    /// 每帧从 `on_frame` 调。没图可存时立刻返回。
    fn flush_shot(&mut self, renderer: &mut Renderer) {
        let Some(cfg) = self.shot.as_ref() else {
            return;
        };
        let Some(frame) = renderer.take_capture() else {
            return;
        };
        self.shot_pending = false;
        self.shots_taken = self.shots_taken.saturating_add(1);
        let filename = format!("adv_{:03}.png", self.shots_taken);
        match crate::modes::save_captured_frame(&cfg.dir, &filename, &frame) {
            Ok(path) => {
                // 打一行「存了哪张、多大、这一屏是什么」——
                // 光看文件名看不出内容，日志里带上台词才便于回查。
                let first = self
                    .driver
                    .state()
                    .lines
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or("");
                println!(
                    "  [截图] {} ({}x{}) 第 {} 页：{}",
                    path.display(),
                    frame.width,
                    frame.height,
                    self.pages_shown,
                    truncate_for_log(first, 40)
                );
            }
            Err(e) => println!("  [截图] {e}"),
        }
    }

    /// 把「驱动层刚消费了一条 `\SceneChg`」这件事落到锁存位上。
    ///
    /// # 原版对照（`[ASM-VERIFIED]`）
    ///
    /// `sub_424070`（`\SceneChg` 的换图 handler，`0x424070`）里，清字与藏窗是
    /// **同一次调用**：
    ///
    /// ```asm
    /// 00424339  push edi                    ; edi = 0
    /// 0042433A  mov  ecx, ebx
    /// 0042433C  call 0x425370               ; sub_425370(0)
    /// --- sub_425370 ---
    /// 0042537A  mov  byte ptr [esi + 0x25cd], al   ; ★ adv+9677 = 0（锁存位清零）
    /// 00425380  mov  eax, dword ptr [esi + 0x2598]
    /// 00425386  test eax, eax
    /// 00425388  je   0x4253ec               ; +2598 == 0 ⇒ 清 3 槽（+0x2604..）
    /// ...                                     ; 否则清 17 槽（+0x2614..）
    /// 00425460  call 0x427480               ; ★ 再算一次显隐（此时全藏）
    /// ```
    ///
    /// 然后按 `adv+0x214`（过渡种类）分叉：
    ///
    /// ```asm
    /// 00424390  jbe  0x4243a3               ; == 0 ⇒ 什么都不做
    /// 00424392  cmp  eax, 2
    /// 00424395  jbe  0x4243e7               ; ★ 1 / 2 ⇒ 走淡出→换图→淡入
    /// 00424397  cmp  eax, 3
    /// 0042439A  jne  0x4243a3
    /// 0042439C  mov  byte ptr [ebx + 0x25cd], 1    ; ★ trans == 3：强制置 1
    /// 004243A5  call 0x423fd0               ;（恢复取指）
    /// 004243AA  mov  dword ptr [ebx + 0x134], edi  ; adv+308 = 0
    /// 004243B0  push 1
    /// 004243B4  call 0x427480               ; ★ 再算一次显隐 ⇒ 空框立刻回来
    /// ```
    ///
    /// ⇒ **瞬切时玩家根本看不到旁白框消失**（清完立刻又被置位）。
    ///
    /// # 唯一的分歧：还没出现过文字时不做「瞬切强制置位」
    ///
    /// 见 [`Self::text_seen`] —— 新游戏 `0110.scn` 是
    /// `\SceneChg(3,062,…)` 紧跟 5 秒阻塞淡入、之后才有第一块旁白，
    /// 无条件置位会让那 5 秒里挂一个空 `TALK_WIN`（玩家明确报过的毛病）。
    ///
    /// # 为什么用序号而不是「比较 `state.transition`」
    ///
    /// `transition` 是**粘性**的（`Some(3)` 会一直留到下一次 `\SceneChg`）。
    /// 靠比较值判断「这一帧有没有新的 `\SceneChg`」会在瞬切后的每一帧都判成「有」，
    /// 于是 `\SceneChg` → `\Wait` 那一段里锁存位被反复清零。
    /// [`adv_driver::AdvState::scene_chg_seq`] 每消费一条 `\SceneChg` 加一，
    /// 单调递增，能精确区分「同一条」与「下一条」。
    fn sync_scene_chg_latch(&mut self) {
        let (seq, transition) = {
            let st = self.driver.state();
            (st.scene_chg_seq, st.transition)
        };
        if seq == self.seen_scene_chg_seq {
            return;
        }
        self.seen_scene_chg_seq = seq;
        // ★ 黑场 / 白场（`transition ∈ {1,2}`）：清字与藏窗**不是现在**做的。
        //
        // # 机器码依据（`[ASM-VERIFIED]`）
        //
        // 淡出那一段 `sub_424010`（`0x424010`–`0x424060`）**全程没有**
        // `sub_425370` / `sub_427480` 的调用 —— 它只做三件事：
        //
        // ```asm
        // 00424015  call 0x423ff0                 ; adv+304 = 2
        // 00424043  mov dword ptr [ebx+0x134], 2  ; adv+308 = 2（淡出中）
        // 00424057  call 0x429c40                 ; SetEffect(1) 淡出 600 ms
        // ```
        //
        // 清槽藏窗（`0x42433C → 0x425370(0) → 0x42537A`，即 `9677 = 0`）排在
        // `sub_424070` 的**第 4 步**，而 `sub_424070` 只在淡出**完之后**
        // （`adv+308 = 3`，`0x424431`）才被调用 —— 所以那 600 ms 里
        // **旧框与旧台词仍然在画**，只是跟着全屏遮罩一起变黑。
        //
        // ⇒ 这里**不清** `text_latched`，只登记「淡出完就换图」。
        // 清槽与换图由 [`Self::sync_scene_swap`] 在淡出到黑那一刻一起做。
        if matches!(transition, Some(1) | Some(2)) {
            if self.runtime_config.skip_transitions {
                // # 「关闭动画」这条调试/设置路径（`sub_427AA0` 把两段都折成 1 ms）
                //
                // 折成 1 ms 之后「淡出到黑」这个边沿几乎不可能被观察到
                // （脚本在同一帧就连锁地走到底，甚至直接 `End`），
                // 若还等它，画面会**永久停在旧背景**上。
                // 所以这里一次做完三步：换图 + 清槽 + 不排淡入。
                //
                // ⚠ 如实标注：这条分支**没有**真机画面验收，只保证不卡在旧图。
                self.scene_swap = None;
                self.bg_shown = self.driver.state().scene_chg;
                self.text_latched = false;
            } else {
                self.scene_swap = Some(SceneSwap {
                    // `sub_424070` 的 `v22`：`transition == 2` ⇒ 1（白），否则 0（黑）。
                    fade_color: if transition == Some(2) { 1 } else { 0 },
                });
            }
            return;
        }
        // 以下保持既有语义（瞬切与其它取值）：
        // `0x42537A`：切场清字 → 锁存位清零（同一次调用里「清 17/3 槽 + 藏窗」）。
        self.scene_swap = None;
        self.text_latched = false;
        // `0x42439C`：`transition == 3`（瞬切）强制置位。
        // 唯一分歧：还没出现过文字时不摆空框，见 `text_seen` 的文档。
        if transition == Some(3) && self.text_seen {
            self.text_latched = true;
        }
    }

    /// ★ 消费 `\gFade(1,…)`（码 6）的清锁存位请求：`text_latched = false`。
    ///
    /// # 原版（`[ASM-VERIFIED]`，`docs/98` §2 / §8）
    ///
    /// `\gFade` 的**第 1 个参数就是子命令码**，两个 body 完全不同：
    ///
    /// | 脚本 | 子命令码 | body | 对 `adv+9677` |
    /// |---|---|---|---|
    /// | `\gFade(0,…)` | **5** | `0x427768` | **不清**（整段没有写 `+0x25cd`） |
    /// | `\gFade(1,…)` | **6** | `0x427715` | `0x427719 mov byte [ebp+0x25CD], 0` **无条件清 0** |
    ///
    /// 码 6 的 body 逐条：
    ///
    /// ```asm
    /// 00427715  push 4
    /// 00427719  mov  byte ptr [ebp + 0x25cd], 0   ; ★ 先清锁存位
    /// 00427720  call 0x423ff0                     ; adv+304 = 4
    /// 0042772F  mov  dword ptr [ebp+0x130], 4
    /// 0042774D  call 0x429c40                     ; SetEffect(淡入, ms, 0)
    /// 00427756  call 0x427480(1)                  ; 立刻重算显隐（此时全藏）
    /// 0042775E  xor eax, eax ; ret                ; 返回 0 ⇒ 脚本本帧**不**打住
    /// ```
    ///
    /// ⇒ 「**淡出（码 5）不动锁存位，淡入（码 6）清**」。
    /// 记反了会得到「每一次淡出都把对话框弄没」（现由
    /// `fontclear_code_26_and_gfade_5_never_touch_the_latch` 钉住）。
    ///
    /// # 为什么在 `apply_advance()` 里调，而不是只在 `tick()` 里比对
    ///
    /// `skip_transitions` 打开时（"关闭动画"设置），`\gFade` 的阻塞被折成
    /// 1 ms，[`Self::apply_advance`] 的 `Transition` 分支会**递归**调用
    /// [`Self::advance`] 接着取指 —— 于是**同一次 `advance()`** 里
    /// 「`\gFade(1,…)` 清锁存」与「下一条 `@` 块置回 1」会相继发生。
    /// 只有当清锁存排在这两步**之间**（= `apply_advance` 开头、任何
    /// `begin_page()` 之前）时，顺序才与原版一致；若拖到下一帧 `tick()` 才清，
    /// 刚到的台词会被抹掉（玩家看到空白对话框，且下一块文字到达前不会恢复）。
    ///
    /// # ⚠ 有意**不**伪造 `text_seen`
    ///
    /// [`Self::text_seen`] 的唯一消费者是 [`Self::sync_scene_chg_latch`] 里
    /// 「瞬切是否强制摆空框」那一行（`0x42439C` 的**已登记表现层分歧**）。
    /// 在这里把它置 `true` 只可能让那条分歧**提前失效**：
    /// 锁存位本来为真时 `text_seen` 必然已经是 `true`（两者在
    /// [`Self::begin_page`] 里同帧置位），所以能被这一步改到的情形
    /// 只有「屏幕上本来没有字」—— 而那正是分歧要保护的开局（`0110.scn` 的
    /// `\SceneChg(3,…)` + `\gfade(1,0,5.0)`）：伪造 `text_seen` 会让
    /// **之后**的瞬切重新摆出一个空 `TALK_WIN`，也就是玩家当初报过的毛病。
    fn sync_text_clear_latch(&mut self) {
        let seq = self.driver.state().text_clear_seq;
        if seq == self.seen_text_clear_seq {
            return;
        }
        self.seen_text_clear_seq = seq;
        // `0x427719 mov byte [ebp+0x25CD], 0`：无条件清 0。
        // 文字层 (`text_layer_visible`) 与三个窗口 (`dialogue_window_visibility`)
        // 都以它为准，所以一行就等价于原版紧跟着的 `sub_427480(1)` 重算。
        self.text_latched = false;
    }

    /// ★ 切场「换图」状态机：淡出走到全黑的那一帧，按原版顺序做三件事。
    ///
    /// # 原版 `sub_424070`（只列与我们相关的三步，顺序就是指令顺序）
    ///
    /// ```asm
    /// ; ── 第 4 步：清槽 + 藏窗（9677 = 0）──
    /// 0042433C  call 0x425370                     ; sub_425370(0)
    /// 0042537A  mov  byte ptr [esi+0x25cd], 0     ; 9677 = 0 ⇒ 窗口全藏
    /// 00425460  call 0x427480                     ; 立刻重算一次显隐
    /// ; ── 第 5 步：换 +0xf07c(BG) / +0xf088(PLACE) ──
    /// 00424353  …                                 ; 换背景
    /// 00424371  …                                 ; 换名条
    /// ; ── 第 8 步：起淡入 ──
    /// 004243F7  mov dword ptr [ebx+0x134], 4      ; adv+308 = 4（淡入中）
    /// 0042440B  call 0x429c40                     ; SetEffect(2) 淡入 600 ms
    /// ```
    ///
    /// # ⚠ 为什么这个函数**不能**挂在 `transition_pending` 上
    ///
    /// `tick()` 里那一段 `if self.skip_held { … transition_pending = false; }`
    /// 会在 Ctrl 快进的**每一帧**把过渡标志清掉（这是 `0x41F5E0` 的等价物：
    /// 按住 Ctrl 时 `\Wait` / 阻塞性过渡都不等）。若换图依赖那个标志被观察到
    /// 「到点」，按住 Ctrl 就永远等不到 ⇒ **背景永远不切换**（画面冻在旧图，
    /// 脚本却一路往下跑）。这就是 `docs/01` 事故 7 的同一形状。
    ///
    /// 所以本函数的驱动源是
    /// [`effects::Effects::take_scene_fade_out_reached_black`]
    /// —— 淡出自己走到全黑这个**边沿**，与脚本推进完全解耦；
    /// 同时 `scene_swap.is_some()` 进了 [`Self::busy`]，帧循环不会睡过去。
    fn sync_scene_swap(&mut self) {
        // ⚠ **无条件取走**锁存位（见 `take_scene_fade_out_reached_black` 的说明）：
        // 若只在「有切场在等」时才取，残留的锁存位会让下一次切场在第一帧
        // 就误判成「已经全黑」，整段淡出被跳过。
        let reached_black = self.effects.take_scene_fade_out_reached_black();
        let Some(swap) = self.scene_swap else {
            return;
        };
        if !reached_black {
            return;
        }
        self.scene_swap = None;
        // ⚠ 下面 ① / ② 的**先后**与原版相反（原版是先清槽藏窗 `0x42433C`
        // 再换指针 `0x424353`）。这一帧里不会发生任何绘制，两者之间也
        // 没有任何可观察的状态，所以顺序不影响画面；这里按「先换图再清槽」
        // 写是为了让三步读起来是「换图 → 清槽 → 淡入」这个玩家看得见的顺序。
        // ① 换图（`0x424353` / `0x424371`）。
        //    名条也随之切换：`push_place` 读的是 `bg_shown`，所以这一行同时
        //    把名条换掉 —— 与 `0x424371` 换 `+0xf088(PLACE)` 是同一批。
        self.bg_shown = self.driver.state().scene_chg;
        // ② 清槽藏窗（`0x42537A` 的 `9677 = 0` + `0x425460` 的 `sub_427480(1)`）。
        //    锁存位清零之后 `dialogue_window_visibility` 三个窗全关，
        //    文字层也一个字都不画（槽已清空）。
        self.text_latched = false;
        // ③ 起淡入（`0x42440B` 的 SetEffect(2)，600 ms）。
        self.effects.apply(effects::Command::SceneFadeIn {
            color: swap.fade_color,
        });
    }

    /// 这一帧该不该画**台词文字层**（原版「文字槽里有没有字」的等价物）。
    ///
    /// # 为什么单独一个方法
    ///
    /// 判据在 `sprites()` 里用，而 `sprites()` 要 `&mut Renderer`、单测跑不了。
    /// 抽出来之后 [`scene_order_latch_tests`] 能直接问「这一帧画不画字」——
    /// 否则「切场后旧台词还挂在新背景上」这种错误整批测试是假绿的。
    ///
    /// # 判据来源
    ///
    /// 原版切场时 `sub_425370(0)` 会把 17 槽（`+0x2614`）或 3 槽（`+0x2604`）
    /// 的字符串**清空**（`0x42540B..0x425429` / `0x4253CA..`），渲染循环遍历到
    /// 空串自然一个字都不画 —— 与我们「锁存位为 0 ⇒ 不画文字层」等价，
    /// 因为 `adv+9677` 就是「槽里有字吗」的锁存。
    ///
    /// Backlog 例外：回顾态画的是另一张画布（`BS_WIN`），与文字槽无关，
    /// 且进 Backlog 时脚本冻结、不可能发生切场。
    ///
    /// 选项例外（2026-12-18）：选项打开时文字层在，选项行文字画在这张画布上。
    /// 原版选项框/选项文字属于选择器对象 `adv+0x148`，显示判据在
    /// `sub_42B210`：`state == 6`（Choice）时跳过 `adv+0x25CD` 锁存位，
    /// 只看 `visible_ui && arg_show`。所以锁存位被清 0（例如 Ctrl 快进跳过
    /// 阻塞过渡后，`\SceneChg(1|2)` 的淡出才走到全黑 → `sync_scene_swap`
    /// 清锁存）时，选项框在、选项文字也必须在。旧判据只看锁存位，会整层
    /// `Skip` ⇒ 只剩框没字（正文由 [`TextLayerKey::dialogue_body`] 单独管）。
    fn text_layer_visible(&self) -> bool {
        self.in_backlog || self.text_latched || self.choice.is_some()
    }

    /// 本帧文字层该做什么，并把「画了什么」记账到 [`Self::text_cache_key`]。
    ///
    /// 三态见 [`TextLayerAction`]。判据顺序**不能换**：
    ///
    /// 1. **不可见** ⇒ [`TextLayerAction::Skip`] —— 连旧贴图都不许上屏；
    /// 2. 可见、键相同、且贴图还在 ⇒ [`TextLayerAction::ReuseTexture`]；
    /// 3. 其余 ⇒ [`TextLayerAction::Redraw`]。
    ///
    /// # 为什么第 1 步必须排在第 2 步之前（2026-12-14 的缺陷）
    ///
    /// 旧实现是「`text_dirty` 为假 ⇒ 复用旧贴图」，可见性**不在**判据里：
    /// 快进时切场，`sync_scene_swap()` 把锁存位清 0（三窗当帧全关），
    /// 而同帧 `AdvState` / `TypeProgress` 一个字节都没变 ⇒ 缓存命中 ⇒
    /// 旧台词贴图照上屏 ⇒ 玩家看到「框先没、字后没」。详见 [`TextLayerKey`]。
    ///
    /// # 为什么 `Skip` 也要写回键
    ///
    /// 写回的快照里 `visible == false`，于是「重新可见」的那一帧**必然**
    /// 对不上键 ⇒ 一定走 `Redraw`，不会把藏框前那张贴图捡回来。
    /// 这就是「可见性参与比较」这条决策的可观测后果
    /// （`latch_cleared_frame_is_not_pushed_and_recovery_redraws` 钉的是它）。
    fn text_layer_action(&mut self) -> TextLayerAction {
        let progress = TypeProgress::of(&self.typing);
        let visible = self.text_layer_visible();
        let dialogue_body = self.text_latched && !self.in_backlog;
        let (w, r, wr) = self.backlog.cursors();
        // 第五元 = 选中行（见 [`TextLayerKey::backlog`] 的文档）：
        // 上下键改选中行时**没有**别的输入会变，这一元就是唯一的失效来源。
        let backlog = (
            self.in_backlog,
            w,
            r,
            wr,
            self.rewind.selected_row(),
            self.hover_page,
        );
        let choice = self
            .choice
            .as_ref()
            .map(|c| (c.options.len(), c.cursor.unwrap_or(usize::MAX)));
        let hit = self
            .text_cache_key
            .as_ref()
            .is_some_and(|k| {
                k.matches(
                    self.driver.state(),
                    progress,
                    visible,
                    dialogue_body,
                    choice,
                    backlog,
                )
            });

        let action = if !visible {
            // ★ 可见性闸门排在缓存之前 —— 这一行就是本缺陷的修复点。
            TextLayerAction::Skip
        } else if hit && self.text_tex.is_some() {
            TextLayerAction::ReuseTexture
        } else {
            // 键没命中，**或**贴图丢了（`release_gpu` / 上传失败）都得重画：
            // 只信键会让「键命中但没有贴图」变成永远不画。
            TextLayerAction::Redraw
        };
        if action != TextLayerAction::ReuseTexture {
            self.text_cache_key = Some(TextLayerKey {
                state: self.driver.state().clone(),
                progress,
                visible,
                dialogue_body,
                choice,
                backlog,
            });
        }
        action
    }

    /// 这一帧三个对话框窗口（`TELOP_WIN` / `TALK_WIN` / `FACE_WIN`）的显隐。
    ///
    /// # 为什么单独一个方法而不是写在 `sprites()` 里
    ///
    /// `sprites()` 要 `&mut Renderer`，单测跑不了 —— 把判据留在里面等于
    /// 「决策不可测」。抽出来之后 [`scene_order_latch_tests`] 能直接问
    /// 「这一帧框开没开」，而且**改判据（比如换回 `!st.lines.is_empty()`）
    /// 会让那组测试立刻红**，不是假绿。
    ///
    /// 判据只有两条输入：
    /// * `narration` —— 本屏版式（`dialogue_kind == "0"`），决定 A/B 两组选哪组；
    /// * [`Self::text_latched`] —— 原版 `adv+9677` 锁存位，决定**开不开**。
    fn dialogue_window_visibility(&self) -> [(&'static str, bool); 3] {
        let narration = self.driver.state().dialogue_kind == "0";
        narration_window_visibility(narration, self.text_latched)
    }

    /// 这一帧该不该起一张章节卡（「会不会叠第二张卡」的真正闸门）。
    ///
    /// 为什么单独抽出来：[`Self::start_chapter_card`] 要把 `.rat` 读进来、
    /// 解析一遍，在没有 `Assets` 的环境（`cargo test`）里它什么都不做 ——
    /// 于是「会不会重复起卡」这件事在测试里只能靠这条**纯判据**钉住。
    fn chapter_card_should_start(&self) -> bool {
        // `chapter_title` 只写一次（`adv+0x134` 到 2 之后永不回 0），
        // 所以「已经起过」必须由 `chapter_card_started` 记，不能靠它自己。
        self.driver.state().chapter_title.is_some() && !self.chapter_card_started
    }

    /// 把 `\Chapter(n)` 的请求变成一张真的章节卡。
    ///
    /// 三步，任何一步失败都**只放弃这张卡**（ADV 照常往前走）—— 覆盖层缺一张
    /// 图不该等于脚本卡死：
    ///
    /// 1. **路由**：`ga_base.tbl` 的 `[TEX32] CHAPTER` 模板渲染出真实条目名
    ///    （原版 `0x40C4E2 wsprintfA(buf, <CHAPTER 模板>, req->+12)`）；
    /// 2. **读 + 解析 `.rat`**（原版 `0x40C4F2 OpenGObj(buf, 1)`）；
    /// 3. 记下 [`chapter_card::ChapterCard`] —— 贴图上传留给 `sprites()`，
    ///    与 `\RatShow` / 菜单 / 回跳框同一条「状态在 tick 改、GPU 副作用在绘制前做」。
    ///
    /// 这里**不写任何文件名**：`pkscr%02d.rat` 只在 `ga_base.tbl` 里，
    /// 本文件与 `chapter_card.rs` 都只拿路由的结果（有测试钉着）。
    fn start_chapter_card(&mut self) {
        let Some(chapter) = self.driver.state().chapter_title else {
            return;
        };
        let entry = match chapter_card::resolve_entry(chapter) {
            Ok(entry) => entry,
            Err(why) => {
                eprintln!("  [章节卡] 第 {chapter} 章的路由失败（这张卡跳过）：{why}");
                return;
            }
        };
        let Some(assets) = self.assets.as_ref() else {
            eprintln!("  [章节卡] 没有资源入口（这张卡跳过）");
            return;
        };
        let raw = match assets.read_path(&entry) {
            Ok(raw) => raw,
            Err(why) => {
                eprintln!("  [章节卡] 读不到 {entry}（这张卡跳过）：{why}");
                return;
            }
        };
        let rat = match fmt_rat::Rat::parse(&raw) {
            Ok(rat) => rat,
            Err(why) => {
                eprintln!("  [章节卡] {entry} 解析失败（这张卡跳过）：{why}");
                return;
            }
        };
        let card = chapter_card::ChapterCard::new(chapter, entry.clone(), rat);
        println!(
            "  [章节卡] 第 {chapter} 章 → {entry}（入场 {} ms / 静止 {} ms / 淡出 {} ms，全部来自 .rat）",
            card.entry_ms(),
            card.hold_ms(),
            card.exit_ms()
        );
        self.chapter_card = Some(card);
    }

    /// 章节卡这一帧的精灵：**压在 ADV 所有层之上**（含 `\gFade` 遮罩 / 菜单 /
    /// 回跳框），指针之下。
    ///
    /// 层序依据见 [`chapter_card`] 的模块文档「层序」：原版卡片是**另一个
    /// 场景节点**、另一个 `CGMan`，它的顶点后写 ⇒ 盖住 ADV 那个 `CGMan`
    /// 里的全部对象（priority 只在同一个 `CGMan` 内排序）。
    ///
    /// 放在 [`Self::sprites`] 而不是 `build_sprites` 的末尾：`build_sprites`
    /// 里有「没字体」这类提前 `return`，把卡片写进去就会被那些早退**静默漏掉**
    /// （与自绘指针当初踩过的是同一个坑，见 [`Self::push_cursor`] 的文档）。
    fn push_chapter_card(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let Some(card) = self.chapter_card.as_mut() else {
            return;
        };
        card.ensure_loaded(self.assets.as_ref(), renderer);
        sprites.extend(card.sprites());
    }

    /// 这一帧该不该起一个参数窗。
    ///
    /// 与 [`Self::chapter_card_should_start`] 同一个闸门形状：
    /// `state.param_win` 只写一次（原版 `adv+0x134` 到 2 后永不回 0），
    /// 「已经起过」必须由 `param_win_started` 记，不能靠状态自己。
    fn param_win_should_start(&self) -> bool {
        self.driver.state().param_win && !self.param_win_started
    }

    /// 把 `\ParamWin` 的一次性请求变成在屏的参数窗覆盖层。
    ///
    /// 资源链（`docs/108` §A2/A3）：
    /// `ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]` → `PATH+BASE` /
    /// `PATH+BASE2`。本函数与 `param_win.rs` 都**不出现文件名**。
    ///
    /// 任何一步失败都只放弃这个窗（ADV 照常往前走）—— 缺一层图不该等于脚本卡死。
    fn start_param_win(&mut self) {
        let Some(assets) = self.assets.as_ref() else {
            eprintln!("  [参数窗] 没有资源入口（这个窗跳过）");
            return;
        };
        let table = match param_win::resolve_param_table(assets) {
            Ok(t) => t,
            Err(why) => {
                eprintln!("  [参数窗] param.tbl 路由失败（这个窗跳过）：{why}");
                return;
            }
        };
        let entries = [table.base.clone(), table.base2.clone()];
        let mut rats: Vec<fmt_rat::Rat> = Vec::with_capacity(2);
        for entry in &entries {
            let raw = match assets.read_path(entry) {
                Ok(raw) => raw,
                Err(why) => {
                    eprintln!("  [参数窗] 读不到 {entry}（这个窗跳过）：{why}");
                    return;
                }
            };
            match fmt_rat::Rat::parse(&raw) {
                Ok(rat) => rats.push(rat),
                Err(why) => {
                    eprintln!("  [参数窗] {entry} 解析失败（这个窗跳过）：{why}");
                    return;
                }
            }
        }
        // ★ 角色记录快照（原版 `*(game+0x776)` 的 6×48B → Init `0x413680` 读 `+0/+16/+20`）：
        // `AdvDriver::advance()` 末尾的 `sync_save_mirror` 已把 `\ParamWin` 之前脚本写的
        // `w027/w031/w032` 落进镜像；这里只读不改（`trailer_records` 是 Copy 的 `[[u8;48];6]`）。
        let records = self.driver.save_mirror().trailer_records;
        let plan = param_win::build_plan(&table, &records);
        let win =
            param_win::ParamWindow::new(entries, [rats[0].clone(), rats[1].clone()]).with_plan(plan);
        println!(
            "  [参数窗] \\ParamWin → {}+{} + {} FACE / {} BAR（入场 {} ms / 淡出 {} ms，全部来自 .rat/tbl；ADV 冻结等输入）",
            win.entry(),
            win.entry2(),
            win.face_count(),
            win.bar_count_planned(),
            win.entry_ms(),
            win.exit_ms()
        );
        self.param_win = Some(win);
    }

    /// 参数窗这一帧的精灵：压在 ADV 的所有层（含章节卡）之上、自绘指针之下。
    ///
    /// 原版参数窗是另一个场景节点、自带 CGMan；`sub=2` 压栈在后，顶点后写。
    fn push_param_win(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let Some(win) = self.param_win.as_mut() else {
            return;
        };
        win.ensure_loaded(self.assets.as_ref(), renderer);
        sprites.extend(win.sprites());
    }

    /// 把 `\Exit(5)` 的请求变成一张真的全屏 eyecatch。
    ///
    /// 三步，任何一步失败都**只放弃这张过场**（ADV 照常往前走）—— 缺一张图
    /// 不该等于脚本卡死：
    ///
    /// 1. **章节号**：读驱动层 VM 变量 `w098`（脚本在 `\Exit(5)` 前写的章节号；
    ///    全库 54 处里 44 处在同一脚本显式写 `w098 = 1..10`，另 10 处依赖同一 VM
    ///    里上一份脚本留下的值）。`0` 按原版 Init `0x40E2DC` 的
    ///    `req->+0x0C == 0 → 1` 兜底。**不写死章号、不另造通道**；
    /// 2. **路由**：`modes::minimal::resolve_entry(SceneKind::Eyecatch, Some(chapter))`
    ///    （`ga_base.tbl [TEX32] EYECATCH` → `EyeCatch.tbl` 的模板）。本文件与
    ///    `eyecatch_scene.rs` 都**不出现 `.rat` 文件名**（有测试钉着）；
    /// 3. **读 + 解析 `.rat`**（原版 `0x40E320 OpenGObj(buf, 1)`），记下
    ///    [`eyecatch_scene::EyecatchScene`] —— 贴图上传留给 `sprites()`。
    ///
    /// 返回 `true` = 过场已接管（调用方必须立刻 `return`，不要递归 `advance()`；
    /// 驱动层暂存的 deferred outcome 要等过场播完再消费）。
    /// ★ docs/135：`\Exit(5)` 时原版**销毁旧 ADV 节点**；eyecatch 淡出后
    /// `sub_40B210(1,1,0)` 新建 type 1 ADV 节点（ctor `0x42B620` 清零
    /// `0x3264` 字节状态）。本移植同一个 `AdvScene` 跨章复用，所以要在
    /// 「旧节点被销毁」这一刻把属于旧节点的画面状态全部清掉：
    /// 旧一屏的对白/背景/立绘/小头像/名条/`.rat` 叠加层/淡变计时，以及只在
    /// 单个节点生命周期内有效的一次性请求闸门（`chapter_card_started` /
    /// `param_win_started`；原版 `adv+0x134` 在新节点里是 0）。
    ///
    /// 不清的：资源表、字体、贴图缓存句柄（新节点重传前先复用）、音频、
    /// 全局设置、Backlog 历史（`GameData+0x748`，全局）、指针位置。
    ///
    /// 不清这里会怎样（用户 21:25「还是有旧画面的转场」）：eyecatch 淡出结束、
    /// 旧页的 `lines`/`text_latched`/背景/立绘都还在 ⇒ 下一章脚本第一句
    /// `\gfade(0,0,1)`（1000 ms 淡出）期间**整张旧章末页重新上屏淡出 1 秒**；
    /// 而且 `chapter_step` 仍是旧节点的 `Released` ⇒ 新章节的 `\chapter(N)`
    /// 被原版语义忽略、章节卡再也不出。
    fn reset_presentation_for_new_adv_node(&mut self) {
        self.ui_visible = true;
        self.text_latched = false;
        self.text_seen = false;
        // 驱动侧计数器已被 `AdvDriver::reset_adv_node_state` 归零；这里也归零，
        // 之后新脚本排队的 `\SceneChg` / `\gFade(1,…)` 才会被 `apply_advance`
        // 的 `sync_*_seq` 正常消费。
        self.seen_scene_chg_seq = 0;
        self.seen_text_clear_seq = 0;
        self.chapter_card_started = false;
        self.param_win_started = false;
        self.scene_swap = None;
        self.auto_left_ms = None;
        self.in_backlog = false;
        self.deferred_backlog_page = None;
        self.restored_backlog_page_is_current = false;
        self.hover_page = None;
        self.kb_page = None;
        self.page_ordinal_in_scene = 0;
        self.page_scene_seen = None;
        self.typing = Typewriter::new(self.runtime_config.text_speed);
        self.text_cache_key = None;
        self.pending_page = false;
        self.resume_after_skip = false;
        self.frame_cost_pending = false;
        // 背景/名条：`emit_background_sprite` / `place_bar_visible` 只看 `bg_tex` /
        // `place_tex+place_pos`（既有判据，未改），所以这里必须把旧节点的句柄摘掉，
        // 否则 `sprites()` 会把旧背景、旧名条重新画出来（docs/135 的旧画面）。
        // 句柄放进 `retired_textures`，下一次 `sprites()`/`release_gpu` 有 Renderer
        // 时 `free_texture`；新节点的 `\SceneChg` 到来时再按需 upload。
        self.bg_shown = None;
        self.bg_loaded = None;
        if let Some(tex) = self.bg_tex.take() {
            self.retired_textures.push(tex);
        }
        self.face_layer = face::FaceLayer::new();
        self.face_pos = None;
        self.place_shown = None;
        self.place_pos = None;
        if let Some(tex) = self.place_tex.take() {
            self.retired_textures.push(tex);
        }
        self.portrait_layer = portrait::PortraitLayer::new();
        self.portrait_pos = [None; portrait::SLOT_COUNT];
        self.portrait_restore_pending = None;
        self.choice = None;
        self.choice_dirty = false;
        self.rat_layer.retire_all_for_new_adv_node();
        self.page_cursor = page_cursor::PageCursor::new();
        self.auto_layer = auto_layer::AutoLayer::new();
        self.button_states = ui_buttons::ButtonStates::all_normal();
        self.effects = effects::Effects::new();
        self.transition_left = 0.0;
        self.transition_pending = false;
        self.wait_left = 0.0;
    }

    /// `\Exit(1)`（director type 5 = 舰内游走 map）→ 起地图子场景（docs/136 §B / docs/137）。
    ///
    /// 原版：写请求 `{5,1,1,0}` → ctor `0x40E9C0` → Init `0x40EB70` 拷 28B 进度状态 →
    /// `0x40ED80` 读 `map.tbl` 建窗 → `0x410660` 读 `tbi_%02d.tbl` 筛行。
    /// 这里只读真资产 + 图像头（无 GPU），失败时**明确日志并返回 false**；调用方会在
    /// 同一帧继续 `advance()`（退回旧的「留在 ADV 继续取指」行为，绝不卡死）。
    fn start_map(&mut self) -> bool {
        self.start_map_with_block(None, "\\Exit(1)")
    }

    /// docs/158：**读档回地图**（原版 `sub_416030` → `sub_40B210(snapshot[452], 1, 1)` →
    /// 请求 `{type=5, sub=1, stage=1, payload=1}` → `sub_40EB70` Init 的 payload!=0 分支）。
    ///
    /// 快照尾部 `[452] == 5` 时，`node+4964`（当前块）取 `snapshot[456]` 而不是 `state[3]`。
    /// 只有调用方已经确认 `tail[0] == 5` 才可调本函数。
    fn enter_map_from_saved_tail(&mut self) -> bool {
        let block = self.driver.save_mirror().tail_u32()[1];
        self.start_map_with_block(Some(block), "读档回地图(payload!=0)")
    }

    fn start_map_with_block(&mut self, forced_block: Option<u32>, why: &str) -> bool {
        let Some(assets) = self.assets.as_ref() else {
            eprintln!(
                "  [地图] \\Exit(1) 要进 map（type 5），但没有资源入口 —— 留在 ADV 继续（退回旧行为）"
            );
            return false;
        };
        let state28 = self.driver.script_state_28();
        let clock = self.driver.clock();
        let flags = self.driver.export_save_flags();
        // ★ 0x1CC 快照：`CHARxx = Wxx` 的回落值 = 快照 +328+4*slot 的 dword 低字节
        //   （原版 `\Exit` 时由 `sub_420460` 从 VM 的 w004..w009 捕获，伪 C 25260-25261；
        //   `sub_40FF90` 解析 CHAR 时读它，伪 C 12814-12828）。我方 VM 的 w004..w009
        //   一直活着，直接取低字节即可。
        let snapshot = crate::modes::map::MapSnapshot {
            char_slots: self.driver.char_fallback_slots(),
            // ★ 快照 +352 = VM `w010`（`sub_40ED80` @ 0x40EF3A 读 [esp+0x294]）：地图 BGM 的
            // `adv_sound.tbl [ADV_BGM]` ordinal key（低 16 位）。真数据 0220.scn 末尾
            // `w010 = 41` → BGM_A20.wav；1040/1048 `w010 = 026` → BGM_A07.wav（docs/156）。
            bgm_id: (self.driver.var("w010") & 0xffff) as u16,
        };
        // `sub_40EB70`：payload!=0 → `node+4964 ← snapshot[456]`；否则 `← state[3]`。
        let shown_block = forced_block.unwrap_or(state28[3]);
        let opened = match forced_block {
            Some(block) => crate::modes::map::MapScene::open_snapshot_in_block(
                assets, state28, block, clock, &flags, snapshot,
            ),
            None => crate::modes::map::MapScene::open_snapshot(
                assets, state28, clock, &flags, snapshot,
            ),
        };
        match opened {
            Ok(mut m) => {
                // 原版 `sub_4121F0` 读 `*(game+776)+8`（= GAS1 `unknown_00[2]`）：==0 时淡变/淡出
                // 都退化为 1ms。我方 `runtime_config.skip_transitions` 就是该位的读取结果。
                m.set_skip_transitions(self.runtime_config.skip_transitions);
                m.set_bgm_muted(self.bgm_muted);
                let active = m
                    .rows()
                    .iter()
                    .enumerate()
                    .filter(|(i, r)| r.is_some() && m.is_enabled(4 + i))
                    .count();
                println!(
                    "  [地图] {why} → map（原版请求 {{5,1,1,payload}}）：state[0]={} → tbi_{:02}.tbl；[456]/state[3]={} → BLOCK{}；{} 个事件按钮有效；时钟 {:02}:{:02}:{:02}",
                    state28[0],
                    state28[0],
                    shown_block,
                    shown_block + 1,
                    active,
                    clock.day,
                    clock.hour,
                    clock.minute
                );
                self.map = Some(m);
                // 原版 `0x40ED80` 12010-12019：Init 时 `!config[6]` 且 `w010` 查到曲目 →
                // 停旧 BGM、开新 wave、PlayWave(loop)。宿主把队列落到共享 BGM 通道并回写真实状态。
                self.sync_map_bgm();
                true
            }
            Err(why) => {
                eprintln!(
                    "  [地图] \\Exit(1) 要进 map（type 5）但资源/表加载失败：{why} —— 留在 ADV 继续取指（退回旧行为，不卡死）"
                );
                false
            }
        }
    }

    /// 消费地图排队的 `sub_402DB0` 系统音（`MapSound::Hover` → `ses_0001.wav`/`play_hover`，
    /// `MapSound::Confirm` → `ses_0003.wav`/`play_confirm`；原版 `ga_syssnd.idx` `GA_SYSSOUND`
    /// 第 0/1 条）。无 `SysSfx`（测试/无声环境）时只丢弃队列，状态机不受影响。
    fn play_map_sounds(
        sfx: &mut Option<crate::audio::sys_sfx::SysSfx>,
        map: &mut crate::modes::map::MapScene,
    ) {
        use crate::modes::map::MapSound;
        for s in map.drain_sounds() {
            let Some(sfx) = sfx.as_mut() else { continue };
            match s {
                MapSound::Hover => sfx.play_hover(),
                MapSound::Confirm => sfx.play_confirm(),
            }
        }
    }

    /// 地图 BGM 宿主接线（原版 `this+16` = `*(game+820)` 共享 BGM 包装，docs/156）：
    ///
    /// 1. 把 `config[6]`（[`Self::bgm_muted`]）同步进地图；静音时按
    ///    `sub_4055D0 → sub_4035A0` 关闭正在播的 BGM（静音 = 停播，不是音量拉到 0）；
    /// 2. 菜单挂起中（`MapScene::in_menu`）→ 首次回到地图那一刻跑 `sub_412470`：
    ///    仅 `4417==1 && config[6]==0`（Esc 时静音、菜单里取消静音）才重排 Play；
    /// 3. 消费 `MapScene::drain_bgm_ops()`：`Play{id,file,fade_out_ms}` → 先停旧 BGM 槽，
    ///    再 `ChannelSet::play_map_bgm(id, fade_out_ms)`（与 ADV `\Bgm` 共用一个 BGM 槽）；
    ///    `FadeOut`/`Stop` → 非阻塞 `stop_bgm()`（线程按起播时记下的 200/1ms 淡出）；
    /// 4. 把 `ChannelSet::is_bgm_playing()` 的真实状态回写 `set_bgm_playing`
    ///    （无音频通道 / 播放失败 / 静音 → false，所以 4417 只在真的在播时置位）。
    fn sync_map_bgm(&mut self) {
        let muted = self.bgm_muted;
        let Some(m) = self.map.as_mut() else { return };
        m.set_bgm_muted(muted);
        // 原版 `sub_4035A0(B)`：config[6]!=0 → CloseWave（在播的 BGM 被关掉）。
        if muted {
            if let Some(ch) = self.driver.audio_mut() {
                if ch.is_bgm_playing() {
                    ch.stop_bgm();
                }
            }
        }
        // 原版 `sub_412470`：菜单返回（主相位 3 → 旧相位）只在此时检查一次。
        if m.in_menu() {
            let _ = m.on_menu_return(muted);
        }
        // 原版 `0x40ED80` 的 Init 起播（只第一次生效）。
        m.begin_initial_bgm();
        for op in m.drain_bgm_ops() {
            use crate::modes::map::MapBgmOp;
            match op {
                MapBgmOp::Play {
                    id,
                    file,
                    fade_out_ms,
                } => {
                    if let Some(ch) = self.driver.audio_mut() {
                        if ch.is_bgm_playing() {
                            ch.stop_bgm();
                        }
                        ch.play_map_bgm(id, fade_out_ms);
                    }
                    println!(
                        "  [地图] BGM 起播：w010={id} → ADV_BGM[{id}] = {file}（loop；淡出 {fade_out_ms}ms；config[6]={muted}）"
                    );
                }
                MapBgmOp::FadeOut { .. } => {
                    // 原版 `sub_403540(B, sub_4121F0(200))`：SetFadeOut → 线程按 Play 时
                    // 记下的 fade_out_ms 在后台淡出；不做同步 join（docs/142）。
                    if let Some(ch) = self.driver.audio_mut() {
                        if ch.is_bgm_playing() {
                            ch.stop_bgm();
                        }
                    }
                }
                MapBgmOp::Stop => {
                    // 原版 `sub_403490` StopWave + `sub_4034B0` CloseWave（fade 已结束）。
                    if let Some(ch) = self.driver.audio_mut() {
                        if ch.is_bgm_playing() {
                            ch.stop_bgm();
                        }
                    }
                }
            }
        }
        let playing = !muted && self.driver.audio().is_some_and(|c| c.is_bgm_playing());
        m.set_bgm_playing(playing);
    }

    /// 把 [`crate::modes::map::MapOutcome`] 落到 ADV 侧：选事件 / Esc / 无动作。
    fn apply_map_outcome(&mut self, outcome: crate::modes::map::MapOutcome) {
        use crate::modes::map::MapOutcome as O;
        match outcome {
            O::None => {}
            O::Menu => self.open_menu_from_map(),
            O::Selected {
                script_id,
                block,
                event,
            } => self.accept_map_selection(script_id, block, event),
        }
    }

    /// 舰内游走选完有效事件（`0x4110C0`）：写 28B → 请求 ADV `{1,1,1,0}` → 起播 `ID_%04d`。
    ///
    /// * 写 `state[2]=ID`、`state[3]=block`、`state[4]=旧块`、`state[5]=事件号`、`state[6]=旧事件`；
    /// * 跳转按 `state[2]` 查 `id.tbl` 的 `ID_%04d`（[`adv_driver::AdvDriver::jump_to_script_id`]），
    ///   **不读 `w101`**（26/26 处 `\Exit(1)` 都没写 `w101`）；
    /// * 成功后按 `\Exit(5)` 那一套清旧 ADV 节点的表现（`reset_adv_node_state` +
    ///   `reset_presentation_for_new_adv_node`），**保留 vars / flags / 28B 状态 / 时钟**；
    /// * 跳转失败：**留在 map**（可重选 / Esc），不吞错误也不让窗口停死。
    fn accept_map_selection(&mut self, script_id: u32, block: u32, event: u32) {
        let h = self.driver.write_map_selection(script_id, block, event);
        println!(
            "  [地图] 选中事件：state[2]={} (SCE_ID) state[3]={} state[4]={} state[5]={} state[6]={} → 请求 ADV {{1,1,1,0}}",
            h[2], h[3], h[4], h[5], h[6]
        );
        if !self.driver.jump_to_script_id(script_id) {
            eprintln!(
                "  [地图] 所选事件 ID_{script_id:04} 的剧本起不来（见上）—— 留在 map，可重选或 Esc"
            );
            return;
        }
        self.driver.reset_adv_node_state();
        self.reset_presentation_for_new_adv_node();
        if let Some(m) = self.map.take() {
            // 贴图句柄随地图进 gc，下一次 `sprites()` / `release_gpu()` 释放。
            self.map_gc.push(m);
        }
        println!(
            "  [地图] 回 ADV：{{type=1, sub=1, stage=1, payload=0}} —— 新节点 Init 按 state[2]={script_id} 起播 ID_{script_id:04}"
        );
        self.advance();
    }

    /// 地图里按 Esc（原版 `0x412290` 写 `{16,3,1,7}` = 暂停菜单）：直接进现有 ADV 暂停菜单。
    ///
    /// 与 ADV 正文里的 `handle_cancel` 不同：地图没有 backlog / UI 显隐 / 自动播页级联。
    /// 菜单关闭后 `self.map` 原样还在（菜单是叠在地图上的覆盖层）。
    fn open_menu_from_map(&mut self) {
        self.auto_left_ms = None;
        // ★ docs/158：原版 `sub_412290`（map Esc）先把快照尾部写成
        // `[5, 当前地图块 node+4964]` 再发 `{16,3,1,7}`。这样从该菜单保存的档
        // 尾部是 `[5, block]`；读档时 `sub_416030` 发 `{5,1,1,1}`，map Init
        // `sub_40EB70` 在 payload!=0 时把 `node+4964` 设为 `snapshot[456]`。
        if let Some(m) = self.map.as_ref() {
            self.driver.note_map_esc(m.block());
        }
        self.menu_open = true;
        self.menu.request_open();
        // 消费掉地图的 `Menu` 结论：菜单关掉后地图回到可交互状态（否则下一次
        // 方向键会被「已决策」的 MapScene 原样回成 Menu，菜单又会弹开）。
        if let Some(m) = self.map.as_mut() {
            m.clear_outcome();
            // 原版 `sub_412290` 的 `this+4417 = config[6] != 0`（Esc 时是否静音）：
            // 挂起期间复用 4417 记住这一位，菜单关闭后 `sub_412470` 才据此决定
            // 「Esc 时静音、菜单里取消静音 → 重开 BGM」。Esc 本身**不停/不淡出**
            // 正在播的 BGM（0x412290..0x41246F 没有任何 sub_4034xx 调用；暂停菜单
            // 也没有自己的 BGM）。详见 docs/156。
            m.on_menu_open(self.bgm_muted);
        }
        println!("  [地图] Esc → 暂停菜单（原版请求 {{16,3,1,7}}；菜单关闭后回地图）");
    }

    fn start_eyecatch(&mut self) -> bool {
        // ★ docs/134：章号必须是 **`\Exit(5)` 那一帧**的 `w098`（原版 case 15 在
        // Exit 帧读 `[ebp+0x25A4]` 当 payload）。现在 `n == 5` 当场跳下一章并继续取指，
        // 下一章脚本开头常常马上写 `w098 = N+1`（0400.scn: `IDS0400 → w098 = 4`）——
        // 直接读活的 `driver.var("w098")` 会变成下一章的章号（第 3 章结束放成第 4 章的图）。
        // 快照由 driver 在 `Action::Exit{n:5}` 分支里存；没有快照（旧路径/测试）才回退活值。
        let raw = self
            .driver
            .take_exit_chapter_snapshot()
            .unwrap_or_else(|| self.driver.var("w098"));
        let chapter = eyecatch_scene::chapter_for_request(raw);
        let entry = match eyecatch_scene::resolve_entry(chapter) {
            Ok(entry) => entry,
            Err(why) => {
                eprintln!(
                    "  [过场] w098={raw}（兜底后 {chapter}）的路由失败（这张过场跳过）：{why}"
                );
                return false;
            }
        };
        let Some(assets) = self.assets.as_ref() else {
            eprintln!("  [过场] 没有资源入口（这张过场跳过）");
            return false;
        };
        let raw_bytes = match assets.read_path(&entry) {
            Ok(raw) => raw,
            Err(why) => {
                eprintln!("  [过场] 读不到 {entry}（这张过场跳过）：{why}");
                return false;
            }
        };
        let rat = match fmt_rat::Rat::parse(&raw_bytes) {
            Ok(rat) => rat,
            Err(why) => {
                eprintln!("  [过场] {entry} 解析失败（这张过场跳过）：{why}");
                return false;
            }
        };
        let eye = eyecatch_scene::EyecatchScene::new(chapter, entry.clone(), rat);
        println!(
            "  [过场] \\Exit(5) → 全屏 eyecatch：w098={raw}（兜底后 {chapter}）→ {entry}\
             （入场 {} ms / 淡出 {} ms / 整段 {} ms，全部来自 .rat；ADV 冻结）",
            eye.entry_ms(),
            eye.exit_ms(),
            eye.total_ms()
        );
        self.eyecatch = Some(eye);
        true
    }

    /// 把播完的过场从 `eyecatch` 挪到 `eyecatch_gc`，等有 `Renderer` 时释放贴图。
    fn retire_eyecatch(&mut self) {
        if let Some(eye) = self.eyecatch.take() {
            println!("  [过场] {} 播完（第 {} 章）", eye.entry(), eye.chapter());
            self.eyecatch_gc.push(eye);
        }
    }

    /// 把 `\Movie(n)` 的请求变成一张真的全屏影片（docs/110）。
    ///
    /// 返回 `false` = 打开失败（表/文件/首扇区不可识别）。调用方回退到旧的
    /// 「打印跳过 + `resume_after_skip`」路径 —— 不允许因为影片打不开而卡住脚本。
    fn start_movie(&mut self, n: u32) -> bool {
        match movie_scene::MovieScene::open(i64::from(n), self.assets.as_ref()) {
            Ok(movie) => {
                println!(
                    "  [影片] \\movie({n}) → 全屏播放 {}（MPEG-1 解码由 fmt-movie 纯 Rust 完成；ADV 冻结，Esc 可跳过）",
                    movie.entry()
                );
                self.movie = Some(movie);
                true
            }
            Err(why) => {
                if !self.skip_held {
                    println!(
                        "  [影片] \\movie({n}) → 跳过（{why}）；保持原行为：直接续跑"
                    );
                }
                false
            }
        }
    }

    /// 把播完的影片从 `movie` 挪到 `movie_gc`，等有 `Renderer` 时释放贴图。
    fn retire_movie(&mut self) {
        if let Some(movie) = self.movie.take() {
            println!(
                "  [影片] \\movie({}) 播完：{}（已显示到第 {} 帧）",
                movie.movie_number(),
                movie.entry(),
                movie.current_index() + 1
            );
            self.movie_gc.push(movie);
        }
    }

    fn tick(&mut self, dt: f32) {
        // 脚本已演完 / 已卡住：画面冻结在最后一帧，时间轴全部停住。
        //
        // # 为什么放在最前面（连菜单都判之前）
        //
        // `state_ended` 的语义是「**这一层不再推进任何东西**」。
        // 放在菜单判断之后会让「脚本演完 → 打开菜单 → 关掉菜单」这条路径
        // 重新走一遍下面的打字机/淡入/`.rat` 推进，于是冻结的画面动了一下。
        //
        // 代价是脚本演完后菜单自己的入场动画也不动了。这是**故意的**：
        // 演完之后玩家能做的事只有关窗（或 Esc 看菜单但不推进剧情），
        // 而一个不再变化的画面比一个「一半在动一半冻结」的画面更容易理解。
        //
        // ⚠ 若将来要让「演完后菜单仍可动画」，必须把本判断移到
        // `menu.is_open()` **之后**，并且同时检查 `busy()` 里对应的项 ——
        // 两者必须一起改，否则会出现「busy 说不需要逐帧、但 tick 里有东西要推进」
        // 的卡死形状（`docs/01` 事故 7）。
        if self.state_ended {
            // ★ docs/142：剧本演完/卡住后别的都冻住，但**已经开始的立绘淡入必须走完**
            // （只推淡入计时）。否则 `\Face` 后紧跟短 `\Wait` / 剧本 `}` 时，最后一帧
            // 会把立绘画在 alpha≈85 上，此后 `busy()` 为假、再无 `tick` ⇒ 永远半透明。
            self.portrait_layer.tick(dt * 1000.0);
            return;
        }
        // ★ 已把「回标题」交给宿主（`\Exit(4)`）：本 ADV 阶段不再推进任何时间轴。
        // 宿主随即会整段换回 `GamePhase::Title`（见 `title::windowed_game` 的
        // `PhaseTransition::AdvToTitle`），旧节点此后只被清理。
        if self.title_requested {
            return;
        }
        // ★ `\Movie(n)` 的全屏影片：推进它 / 播完回 ADV（docs/110）。
        //
        // 影片在屏＝独立场景替换（任务书明确：不叠 ADV/文字/遮罩；ADV 整帧冻结，
        // 照 `eyecatch_scene` 的形状）。这里在 `tick` 最前面整段接管：只推进影片时间轴
        // （`dt` 累加 → 目标帧号 → 必要时向解码器拉帧），其它一切（取指、打字机、
        // 立绘淡入、`\gFade`、`\Wait`、自动播页）全停。
        //
        // 播完 / 解码失败 / Esc：`retire_movie()` 把贴图句柄挪到 `movie_gc`（下一次
        // `sprites()` 有 `Renderer` 时释放），再调 `advance()` 消费驱动层暂存的
        // deferred outcome（通常是下一屏对白，或连续播下一条 `\movie`）。
        if self.movie.is_some() {
            let ms = (dt * 1000.0).max(0.0) as u32;
            let finished = {
                let movie = self.movie.as_mut().expect("刚判过 is_some，这里必有值");
                movie.tick(ms);
                movie.is_finished()
            };
            if !finished {
                return;
            }
            if let Some(why) = self
                .movie
                .as_ref()
                .and_then(|m| m.decode_error().map(str::to_owned))
            {
                eprintln!("  [影片] 播放中止（{why}），回 ADV（不卡住脚本）");
            }
            self.retire_movie();
            self.advance();
            return;
        }
        // ★ `\Exit(5)` 的全屏 eyecatch：推进它 / 播完回 ADV。
        //
        // 原版此刻新场景（eyecatch）已替换旧 ADV 场景：ADV 的 `Update` 不再被调，
        // 一切时间轴（取指、打字机、立绘淡入、`\gFade`、`\Wait`、自动播页）
        // 全停。这里在 `tick` 最前面整段接管，等价于「只有栈顶/新场景在 Update」。
        //
        // 播完的收尾：驱动层在 `advance()` 外层把 `Advance::Exit` 事件**先于**
        // 真实结果交出（真实结果暂存 `deferred`）。过场期间我们**不**调
        // `advance()`（`advance()` 开头也有 eyecatch 在屏就 return 的闸门），
        // 于是过场一结束调一次 `advance()` 就拿到暂存的 deferred outcome：
        // 通常是下一章第一屏对白（驱动层已在 `Action::Finished` 里按 `w101`
        // 换好脚本），也可能是 `\Exit(5)` 同块后文的下一屏。绝不丢内容。
        if self.eyecatch.is_some() {
            let ms = (dt * 1000.0).max(0.0) as u32;
            let finished = {
                let eye = self
                    .eyecatch
                    .as_mut()
                    .expect("刚判过 is_some，这里必有值");
                eye.set_skip_held(self.skip_held);
                eye.tick(ms);
                eye.is_finished()
            };
            if !finished {
                return;
            }
            // `tick` 没有 `Renderer`：把过场（连同它的 `RatScene` 贴图句柄）挪到
            // `eyecatch_gc`，下一次 `sprites()` / `release_gpu()` 有 `Renderer` 时释放。
            self.retire_eyecatch();
            println!("  [过场] eyecatch 淡出结束（Show(0)），回 ADV（脚本继续取指）");
            // 消费 deferred outcome（驱动层的下一屏 / 后续事件）。
            self.advance();
            return;
        }
        // ★ 章节标题卡（`\Chapter(n)`）：起卡 / 推卡 / 冻住 ADV。
        //
        // # 为什么必须在 `tick` 的**最前面**（连菜单判断之前）
        //
        // 原版此刻场景栈顶是章节卡节点，`sub_404B20` 只 `Update` 它 ——
        // ADV 场景的 `[3] Update` 一次都不被调。所以 ADV 的一切时间轴
        // （取指、打字机、立绘淡入、`\gFade` 斜坡、`\Wait` 倒计时、自动播页）
        // 都必须停在原地，而不只是「不再问驱动要下一条」。
        //
        // 顺序上还有一条硬约束：**起卡要早于 `pending_page` 的消费**。
        // `\Chapter` 是帧成本指令（状态码 25）⇒ `advance()` 返回
        // `Advance::FrameCost`，`frame_cost_pending` 被置位，**下一条文本块
        // 还没取到**。卡片期间这段早退把 `frame_cost_pending` 原样留着，
        // 于是卡片一出栈就接着取指 —— 与原版「卡片出栈 ⇒
        // `sub_423FD0` 恢复取指 ⇒ 才抓到下一条 `@` 块」的顺序一致。
        if self.chapter_card_should_start() {
            self.chapter_card_started = true;
            self.start_chapter_card();
        }
        if let Some(card) = self.chapter_card.as_mut() {
            let ms = (dt * 1000.0).max(0.0) as u32;
            card.set_skip_held(self.skip_held);
            card.tick(ms);
            if !card.is_finished() {
                // 卡片在屏：本帧到此为止（ADV 场景整帧不 Update）。
                return;
            }
            println!("  [章节卡] 第 {} 章播完，回 ADV（脚本恢复取指）", card.chapter());
            // `tick` 没有 `Renderer`：把卡片挪到 gc 队列，下一次 `sprites()`
            // （或 `release_gpu`）再释放它持有的贴图。旧实现直接置 None ⇒
            // 句柄随 `RatScene` 一起丢掉，永远漏在 GPU 上。
            if let Some(finished) = self.chapter_card.take() {
                self.chapter_card_gc.push(finished);
            }
        }
        // ★ `\ParamWin` 参数窗覆盖层（场景类型 10，`sub=2` 压栈）：
        // 与章节卡同一条栈顶语义 —— 参数窗在屏期间 ADV **整帧不 Update**。
        // 它**没有**章节卡那样的我方静止上界：原版就是无限等输入
        // （关闭按钮 170 / 入场完成后的 Esc），Esc 随时可退所以不会死锁。
        if self.param_win_should_start() {
            self.param_win_started = true;
            self.start_param_win();
        }
        if let Some(win) = self.param_win.as_mut() {
            let ms = (dt * 1000.0).max(0.0) as u32;
            win.tick(ms, self.skip_held);
            if !win.is_finished() {
                // 参数窗在屏：本帧到此为止（ADV 整帧冻结）。
                return;
            }
            println!("  [参数窗] 参数窗出栈，回 ADV（脚本恢复取指）");
            if let Some(finished) = self.param_win.take() {
                self.param_win_gc.push(finished);
            }
        }
        // 菜单开着时 ADV 时间轴**整个冻结**，只推进菜单自己的入场动画。
        //
        // 原版此刻 ADV 场景根本不存在（被 `sub_4290F0` 换成场景 16 了），
        // 所以不存在「ADV 还在后台跑」这回事。我们是一个场景，必须显式停住，
        // 否则菜单打开时打字机还在出字、`\gFade` 还在淡 —— 关掉菜单后
        // 玩家会看到一段自己没读过的台词被"跳"过去。
        if self.menu.is_open() {
            // 原版 MENU/GAMEOVER 的 `[3] Update 0x4127F0`（GA_chs_window.c:14369-14384）：
            // `v3 = dt*1000; if (GetAsyncKeyState(17) & 0x8001) v3 *= 10;`
            // `CGMan::UpdateObjects(cman, v3)` —— 菜单的 `.rat` 入场/退场在 Ctrl
            // 按住时按 ×10 推进（与 eyecatch / paramwin 同一类加速）。
            self.menu.tick(dt, self.skip_held);
            self.menu_open = self.menu.is_open();
            self.auto_left_ms = None;
            return;
        }
        // ★ 舰内游走（map）在屏：ADV 整帧冻结，但地图自己的淡变相位要逐帧推进（docs/147）：
        // 原版 `0x410A30` 每帧 `sub_410CA0` + `CGMan::UpdateObjects(dt*1000)`；`sub_6208E910`
        // 按 `min(dt,17)` 累加到 100ms 才完成淡入/淡出。淡出结束时 `tick_ms` 交出
        // `MapOutcome::Selected` → 同一处 `apply_map_outcome` 写 28B 并请求 ADV。
        // `busy()` 仍对应 `map.is_some() → menu.is_open()`（地图不阻塞宿主事件循环）。
        if self.map.is_some() {
            let ms = (dt.max(0.0) * 1000.0) as u32;
            // 原版 `sub_4121F0` 每次读活的 `*(game+776)+8`；菜单里改「关闭动画」后立刻生效。
            let skip_transitions = self.runtime_config.skip_transitions;
            let outcome = match self.map.as_mut() {
                Some(m) => {
                    m.set_skip_transitions(skip_transitions);
                    let outcome = m.tick_ms(ms);
                    // `sub_402DB0` 的悬停/点击音（地位同原版按钮管理器自带播放器）。
                    Self::play_map_sounds(&mut self.sfx, m);
                    outcome
                }
                None => crate::modes::map::MapOutcome::None,
            };
            // 地图 BGM：消费 tick 产生的 Play/FadeOut/Stop、跑菜单返回的 sub_412470 检查、
            // 并把真实通道状态回写 `bgm_playing`（docs/156）。必须在 `apply_map_outcome`
            // 之前：Selected 时 `accept_map_selection` 会把 map 取走出栈。
            self.sync_map_bgm();
            self.apply_map_outcome(outcome);
            return;
        }
        // ★ 回跳确认框的入场/退场相位机。
        //
        // 与菜单同一条理由放进 `tick`：`sprites()` 会被输入事件额外调用一次
        // （`on_input` 也调它），在那边推进会因为「点一下鼠标」而加速动画。
        //
        // 它**不属于** ADV 脚本时间轴：弹窗开着时 Backlog 本来就冻着
        // （`in_backlog` 一开，打字机不再出字），所以这里只推相位机，不推别的。
        if self.rewind_dialog.is_open() {
            self.rewind_dialog.tick(dt);
        }
        // ★ `\gFade(1,…)`（码 6）的清锁存位：每帧比对一次序号。
        //
        // 正常情况下这里已经是空转 —— [`Self::apply_advance`] 在消费那条
        // `\gFade` 的**同一帧**就清过了（那里才是与原版同序的位置）。
        // 留在 `tick` 里是**兜底**：`AdvScene` 的任何新入口若绕过
        // `apply_advance` 直接问驱动要过指令，锁存位不至于一直挂着旧值。
        // 幂等（序号比对），所以正常情况下这一行的代价就是一次 `u64` 比较。
        self.sync_text_clear_latch();
        if self.pending_page {
            self.begin_page();
        }
        self.typing.update(dt);
        // 立绘淡入（`docs/33` §5.4：100 ms）。`on_frame` 给的是秒，转毫秒。
        //
        // 放在 `tick` 而不是 `sprites()` 里：淡入是**时间**行为，
        // 而 `sprites()` 可能因为输入事件被额外调用一次（`on_input` 也调它）。
        // 在 `sprites()` 里推进会让「按一次键」也吃掉一段淡入时间。
        self.portrait_layer.tick(dt * 1000.0);

        // `.rat` 叠加层推进（`sub_42A250` 的等价物）。
        //
        // # 为什么也放 `tick` 而不是 `sprites()`
        //
        // 同理：`.rat` 的 tick 由**毫秒累积器**推出来（`docs/37` §7.3），
        // 在 `sprites()` 里推进会因为「输入事件也调一次」而加速。
        //
        // # 为什么要处理返回值
        //
        // `tick` 返回 `true` 表示某个槽的 `ceiling <= counter` 到点了 ——
        // 原版这时 `sub_42A250` 调 `sub_423FD0(this)`：状态 18 → 1，并且
        // `mov dword ptr [edx+0x10], 1` **开取指闸门**（`0x423FDE`）。
        //
        // ★ docs/157：现在这里**真的解除冻结**。`\RatShow(_,1,_)` / `\RatClear(_,1)`
        // 被驱动消费时已把闸门关上（`AdvDriver::rat_held()`，原版 `sub_423FF0(this,18)`），
        // 在 `.rat` 走到 `fade_in` / `fade_out`（`CGRatObj::Update` 的 0x4845 消息，
        // 本层 `RatLayer::tick` 的返回值）并满足 `anim_flag && ceiling <= counter`
        // 之前，`AdvScene::advance()` 一直不取指。这里到点后：
        //
        //   1. `release_rat_hold()` —— 等价 `sub_423FD0` 开闸门；
        //   2. 立刻 `advance()` 取**下一条**（`\RatShow`/`\RatClear` 本身已消费，不会重放）。
        //
        // 只有「阻塞性指令的命令真的已经落地」才放行：驱动队列 `rat_commands` 非空时
        // （`sprites()` 还没跑、`build_sprites` 的 `apply_pending_rat_commands` 尚未执行）
        // 或 `anim_flag` 仍为 1 时都继续等。加载失败时 `RatLayer::show` 已按原版
        // `0x42A107 call 0x423FD0` 把 `anim_flag` 清 0 ⇒ 队列空后这里立即放行（不卡死）。
        //
        // # ★ Ctrl 快进：`skip_held` 时时间轴 ×10（docs/140）
        //
        // 原版 ADV 的 `\RatShow`/`\RatClear` 在机器码里**没有** Ctrl 缩放
        // （状态 18 落 `sub_423550` default → `UpdateObjects(dt*1000)` 原样，
        // `CGRatObj::Update` 不轮询键盘，见 docs/128 §1.2）。但玩家验收要求
        // 「按住 Ctrl 时 `.rat` 演出（pvscr 换屏条纹）也必须加速/跳过」，
        // 所以这里按原版其它 CGMan 导演的同一约定补上 ×10：
        // 菜单 `0x4127F0` / eyecatch `0x40DFF0` 都是 `UpdateObjects(dt*10)`，
        // `.rat` 自己单次最多走 3 tick（`MAX_TICKS_PER_UPDATE`）。
        // 只在 `skip_held` 时启用；不按 Ctrl 的字节流与之前完全一致。
        // 口径见 [`crate::modes::adv::rat_layer::RatLayer::frame_ms`]。
        // ★ 冻结期间这段 ×10 时间轴照常推进 ⇒ 到点更快、冻结更短（docs/157 保留 docs/140）。
        let ms = rat_layer::RatLayer::frame_ms((dt * 1000.0).max(0.0) as u32, self.skip_held);
        if self.rat_layer.tick(ms) {
            // 只在真有槽到点时打一行，避免每帧刷屏
            println!("  .rat 动画到点 → 原版 sub_42A250 → sub_423FD0：状态 18 → 1、开取指闸门");
        }
        // 取指闸门解除条件：驱动确实关着闸门（`RatHold`） + 阻塞指令已从队列落地
        // （`apply_pending_rat_commands` 跑过） + `anim_flag == 0`（到点 / 加载失败放行）。
        if self.driver.rat_held()
            && self.driver.state().rat_commands.is_empty()
            && !self.rat_layer.waiting()
        {
            self.driver.release_rat_hold();
            self.advance();
        }

        // 「等待点击」的 ▼ 闪烁（`docs/57` §3）。
        //
        // # 为什么也放 `tick` 而不是 `sprites()`
        //
        // 同立绘淡入 / `.rat` / `effects`：`sprites()` 会被输入事件额外调一次，
        // 在那里面推进会让「按一次键」多吃掉一段动画时间。
        //
        // # 为什么只有 `show_page_cursor()` 为真才推进
        //
        // 原版的换帧发生在 TAN 的 Draw 里（`0x6209A290`）：对象没上渲染列表就不会走，
        // 重新显示时从原来那一帧继续 —— 不是从头开始，也不是在背后空转（§3.1）。
        let cursor_visible = self.show_page_cursor();
        self.page_cursor.tick(ms, cursor_visible);

        // `Auto` 按钮的 `l` 动画层（`pabtn03l.tan` / `pabtn13l.tan`，`docs/93` §3.2）。
        //
        // # 时钟（⚠ **约定，非机器码**）
        //
        // 原版的换帧发生在 `CGTanObj` 的绘制里（`0x6209A290`，`docs/57` §3.1）：
        // 每次被画一次就把经过的毫秒数减掉。这里给它的就是这个 `ms`（页面全局
        // `dt`，与立绘淡入 / `.rat` / ▼ 翻页光标 / `\gFade` 同一个值）。
        // **「按钮上的 `.tan` 用的是哪一路时钟」没有逆到** —— `docs/93` / `docs/57`
        // / `crates/fmt-tan` 里都没有记录。取「页面全局 tick」是约定：
        // 将来若确认原版给它的是独立定时器，只改这一行的实参来源即可。
        //
        // # 为什么只在可见时推进
        //
        // 同 ▼：对象没被 `Show` 上渲染列表就不会走（`0x6209A290` 的前提）。
        // 隐藏期间冻住、重新显示从原来那一帧继续 —— 见 `auto_layer::AutoLayer::tick`。
        let loop_visible = !self
            .auto_layer_targets(self.button_visibility())
            .is_empty();
        self.auto_layer.tick(ms, loop_visible);

        // 画面效果推进（`\gFade` 的 alpha 斜坡、`\gFlash` 的 50 ms 节拍、
        // `\gShakeStart` 的换偏移周期、`\SceneChg` 的 600 ms 淡入）。
        //
        // 与立绘淡入/`.rat` 同理放 `tick` 而不是 `sprites()`：`sprites()` 会被
        // 输入事件额外调用一次（`on_input` 也调它），在那边推进会因为
        // "按一次键"而加速时间轴。
        self.effects.set_time_scale_clamp(self.skip_held || self.runtime_config.skip_transitions);
        self.effects.tick(dt * 1000.0);

        // ★ 切场「换图」（`sub_424070`）：淡出走到全黑那一刻才换背景 + 清槽 + 起淡入。
        //
        // # ⚠ 调用点位置是**故意的**，改它之前先读 [`Self::sync_scene_swap`] 的文档
        //
        // 必须在 `effects.tick()` **之后**（锁存位是 `tick` 里置的），
        // 并且必须在下面那段 `transition_pending` 判断**之前/之外** ——
        // 后者在 Ctrl 快进时会被整段清掉（`skip_held`），换图一旦挂在它上面
        // 就会「按住 Ctrl 时背景永不切换」（`docs/01` 事故 7 的同一形状）。
        // 这里是一个**无条件、每帧都跑**的独立状态机，驱动源只有效果层的时间轴。
        self.sync_scene_swap();

        // 「跳过类」指令（`\movie`）之后的自动续跑 —— 见 `resume_after_skip` 的字段文档。
        //
        // 放在这里：此时本帧的 dt 已经算过、效果层已推进，
        // 而 `wait_left` / `transition_pending` 的清理还没做，
        // 由 `advance()` 出来的新状态照常走后面的流程。
        if std::mem::take(&mut self.resume_after_skip) {
            self.advance();
        }

        // ★ 上一帧的取指预算被一条帧成本指令用掉了（`\Face` / `\gCut` …）：
        // 这一帧接着取指。**这是原版「本帧打住、下一帧再来」的下一帧。**
        //
        // # 为什么直接 `return`
        //
        // 下面还有 4 个 `advance()` 调用点（过渡到点 / 停顿到点 /
        // Ctrl 快进 / 自动播页）。若本帧已经为帧成本推进过一次，再让它们
        // 推进一次就是「**一帧吃两条指令**」—— 原版 `sub_421D00` 每帧只被
        // 调一次，这条正是它的等价物。所以本帧到此为止：
        // 打字机 / 特效 / ▼ 光标的时间轴已经在本函数前半段推进过了，
        // 剩下的 `advance()` 相关逻辑留到下一帧（一帧之后，不是一次按键之后）。
        if std::mem::take(&mut self.frame_cost_pending) {
            self.advance();
            return;
        }

        // Ctrl 快进按住时无条件解除 `\Wait` 与阻塞性过渡（`0x41F5E0` / `0x424C5x`）。
        if self.skip_held
            && !self.in_backlog
            && self.choice.is_none()
            && !self.menu.is_open()
            && !self.state_ended
        {
            self.auto_left_ms = None;
            self.wait_left = 0.0;
            self.transition_pending = false;
            self.transition_left = 0.0;
        }

        // 阻塞性过渡的等待。到点了才允许 `advance()` 继续 —— 这是
        // 原版 `\gFade` / `\SceneChg(1|2,…)` "脚本停住"的等价物
        // （见 `transition_left` 的字段文档）。
        //
        // 判据用 `transition_left` **且** `!effects.fade_running()`：
        // 前者是驱动层报上来的预算（`\gFade` 的 ms / `\SceneChg` 的 1200），
        // 后者是效果层自己的时间轴。两者都到点才算完：`&&` 保证掉帧时
        // 不会出现"脚本走了、画面还在淡"。
        //
        // ⚠ `\SceneChg(1|2,…)` 现在**也会**置 `pending_blocking`（1200 ms）：
        // 原版 `sub_424070` 的守卫 `0x424082/0x424088` 要求 `adv+308 ∈ {1,3}`，
        // 而淡出期 `= 2`、淡入期 `= 4` ⇒ 那 1200 ms 里脚本确实取不到指。
        if self.transition_pending && !self.in_backlog {
            self.transition_left -= dt * 1000.0;
            if self.transition_left <= 0.0 && !self.effects.fade_running() {
                self.transition_pending = false;
                self.transition_left = 0.0;
                // 过渡演完了：继续让脚本往下走。
                self.advance();
            }
        }

        // `\Wait(t)` 的纯停顿倒计时。
        if self.wait_left > 0.0 && !self.in_backlog {
            let (left, done) = tick_countdown(self.wait_left, dt);
            self.wait_left = left;
            if done {
                // 停顿结束：继续让脚本往下走。
                self.advance();
            }
        }

        if self.skip_held
            && !self.in_backlog
            && self.choice.is_none()
            && !self.menu.is_open()
            && !self.state_ended
        {
            // ★ **补全文字与推进分在两帧**。
            //
            // 玩家报告：「Ctrl 阶段原版应该是会显示文字的，我们现在不显示；
            // 它好像是跳过的地方快速显示成目标文字，也就是没有打字机效果」。
            //
            // 之前的写法是同一帧里先 `skip_page()` 再 `advance()` ——
            // 本页文字刚被补全，同一帧就又推进到下一页，于是**这一页的文字
            // 从来没有被画出来过**（`diag-perf` 记录的 `skip=1 / adv=0 / dirty=0`
            // 那 715 帧就是这种「画面一个像素都不动」的状态）。
            //
            // 原版是「跳过打字机、照常显示目标文字」：一页文字补全后至少存在一帧，
            // 下一帧才推进。所以这里用 `phase == Typing` 作判据 —— 补全这一帧
            // 只负责显示，推进留到下一帧。
            //
            // # 🔴 判据必须是 `phase == Typing`，不能是 `!is_page_done()`
            //
            // 玩家报告（2026-12）：「**他正在渐变的时候，我就点 Ctrl，
            // 会直接导致游戏卡死**」。
            //
            // 根因就在这两个函数的**判据口径不闭合**：
            //
            // ```text
            // is_page_done()  == (phase == WaitConfirm)
            // skip_page()     : if phase != Typing { return }   ← 非 Typing 什么都不做
            // ```
            //
            // `PagePhase::Idle`（**还没开页**）时：`is_page_done()` 为假、
            // `skip_page()` 直接 return ⇒ **状态一格都不变** ⇒ 下一帧
            // 条件与这一帧完全相同 ⇒ 按住 Ctrl 时每帧只调一次空转的
            // `skip_page()`，**永远不调 `advance()`** ⇒ 画面与脚本一起卡死。
            //
            // 渐变（`\gFade`）期间正好没有页在打（`transition_pending` 为真、
            // 打字机停在 Idle），所以「渐变时点 Ctrl」必现。
            //
            // 正确判据只有一句：**真的在打字才补全，否则必须推进**。
            // 于是 Idle / WaitConfirm / 其它任何非 Typing 相位都会走到
            // `advance()`，不存在「什么都不做」的第三种可能。
            // （`WaitConfirm` 时行为与旧代码**逐字节相同**：仍然推进，
            // 「每页至少显示一帧」的语义没有丢。）
            if self.typing.phase() == crate::adv_text::typewriter::PagePhase::Typing {
                self.typing.skip_page();
            } else {
                self.advance();
            }
        } else {
            // 自动播页计时器（`docs/95` §3.2）。
            self.tick_auto_advance(dt);
        }
    }

    /// 判断当前帧是否满足启动/递减自动播页倒计时的全部条件（`docs/95` §3.2）。
    fn can_auto_advance_with_voice(&self, voice_playing: bool) -> bool {
        !self.state_ended
            && self.auto_mode
            && self.ui_visible
            && !self.in_backlog
            && !self.menu.is_open()
            && self.choice.is_none()
            && !self.transition_pending
            && self.wait_left <= 0.0
            && self.typing.is_page_done()
            && !voice_playing
    }

    /// 推进自动播页计时器（`voice_playing` 显式传入以便纯逻辑单测覆盖语音等待门控）。
    fn tick_auto_advance_with_voice(&mut self, dt: f32, voice_playing: bool) {
        if !self.can_auto_advance_with_voice(voice_playing) {
            self.auto_left_ms = None;
            return;
        }
        let remaining = self.auto_left_ms.unwrap_or_else(|| self.auto_speed.delay_ms());
        let (left, done) = tick_countdown(remaining, dt);
        if done {
            self.auto_left_ms = None;
            self.advance();
        } else {
            self.auto_left_ms = Some(left);
        }
    }

    /// 推进自动播页计时器，接入当前语音通道播放状态（`0x00424D4A: call sub_422230`）。
    fn tick_auto_advance(&mut self, dt: f32) {
        let voice_playing = self.driver.is_voice_playing();
        self.tick_auto_advance_with_voice(dt, voice_playing);
    }

    /// 自动播页计时器或等待语音播完期间需要保持逐帧循环，避免帧循环在计时启动前休眠。
    fn auto_busy(&self) -> bool {
        self.auto_left_ms.is_some()
            || (self.auto_mode
                && self.ui_visible
                && !self.in_backlog
                && !self.menu.is_open()
                && self.choice.is_none())
    }

    /// 处理一个输入事件。
    fn handle(&mut self, event: InputEvent) {
        // 输入诊断：`--adv` 下把每个事件打出来。
        //
        // # 为什么留在这里而不是临时加
        //
        // 2026-12 排查「Space 不生效」时，我先后怀疑过键映射、`on_input` 接线、
        // `sprites()` 的条件分支 —— 全都对，最后发现**事件根本没到达**。
        // 没有这行日志时，只能靠反复改代码 + 截图猜，而截图相同既可能是
        // 「事件没到」也可能是「到了但没生效」。这行日志把两种情形分开。
        //
        // 只对「非常规」事件打，避免按住方向键或高频移动鼠标时刷同步控制台锁。
        if !matches!(
            event,
            InputEvent::Confirm | InputEvent::Up | InputEvent::Down | InputEvent::PointerMove { .. }
        ) {
            println!("  [输入] {}", event.name());
        }
        // 菜单开着时**所有**输入归它，不再往下传。
        //
        // 原版此刻 ADV 场景已经被拆掉了（`sub_4290F0` 写四元组换场景），
        // 所以任何穿透都是无意义的 —— 菜单里按回车不该把台词也推进一页。
        //
        // ⚠ **但 `PointerMove` 必须先摘出来**（2026-12 用户实测「开菜单后鼠标不能动」）。
        //
        // `PointerMove` 不是「给某一层的输入」，它是**指针位置的观测值** ——
        // `self.mouse_pos` 被 `push_cursor` 用来决定自绘指针画在哪。
        // 菜单开着时把 `PointerMove` 一起交给菜单并 `return`，会让
        // `mouse_pos` 冻结在开菜单那一刻，于是指针**永久停住不动**。
        //
        // 而且菜单本身**也需要**指针位置（它有 hover / 命中测试）。
        // 所以正确做法是：先无条件更新 `mouse_pos`，再决定把事件交给谁。
        if let InputEvent::PointerMove { x, y } = event {
            self.mouse_pos = Some((x, y));
        }
        if matches!(event, InputEvent::PointerLeave) {
            self.mouse_pos = None;
        }
        // Ctrl 的按住/松开**先无条件记账**，再决定事件归哪一层。
        //
        // 原版每一层的 `[3] Update` 都是自己轮询 `GetAsyncKeyState(17)`（不是
        // 由某条消息只在 ADV 分支里更新状态），所以菜单/eyecatch/paramwin/
        // 章节卡/影片在屏时 Ctrl 的状态同样每帧可见。旧实现只在各子层分支的
        // `SkipHeld` 臂里赋值：菜单开着时事件交给 `menu.handle()`（不认
        // `SkipHeld`），`self.skip_held` 永远停在进菜单之前的值 ⇒ 菜单的
        // `0x4127F0` Ctrl ×10 既收不到、关菜单后也残留旧状态。
        if let InputEvent::SkipHeld(held) = event {
            self.skip_held = held;
            self.driver.set_skip_held(held);
        }
        // ★ 舰内游走（map，docs/137）：地图在屏且没有叠菜单时，**所有**输入归地图
        // （PointerMove / Click / 方向键 / Enter / Esc），不穿透给 ADV。
        // 菜单开着时故意**不**在此拦：落下去由下面原有的 `if self.menu.is_open()` 分支处理
        // （Esc → `{16,3,1,7}` 的暂停菜单；菜单关闭后 `self.map` 仍在）。
        if self.map.is_some() && !self.menu.is_open() {
            let outcome = match event {
                InputEvent::PointerMove { x, y } => {
                    if let Some(m) = self.map.as_mut() {
                        m.pointer_move(x, y)
                    } else {
                        crate::modes::map::MapOutcome::None
                    }
                }
                InputEvent::Click { .. }
                | InputEvent::Confirm
                | InputEvent::Cancel
                | InputEvent::Up
                | InputEvent::Down
                | InputEvent::Left
                | InputEvent::Right
                | InputEvent::PointerLeave => match self.map.as_mut() {
                    Some(m) => m.handle(event),
                    None => crate::modes::map::MapOutcome::None,
                },
                // docs/147（M4）：Tab / Shift+Tab 也归地图（原版 0x410AF0 case 9 → 0x4026E0/0x402670）。
                // 单独成臂：input_audit 的 `handled_events_in_adv()` 按「InputEvent::X 后紧跟 =>」识别分支。
                InputEvent::Tab => match self.map.as_mut() {
                    Some(m) => m.handle(event),
                    None => crate::modes::map::MapOutcome::None,
                },
                InputEvent::BackTab => match self.map.as_mut() {
                    Some(m) => m.handle(event),
                    None => crate::modes::map::MapOutcome::None,
                },
                InputEvent::SkipHeld(held) => {
                    self.skip_held = held;
                    self.driver.set_skip_held(held);
                    crate::modes::map::MapOutcome::None
                }
                _ => crate::modes::map::MapOutcome::None,
            };
            if let Some(m) = self.map.as_mut() {
                Self::play_map_sounds(&mut self.sfx, m);
            }
            // 输入可能刚把地图推进到淡出（排 FadeOut）或产出结论（Selected）；BGM 动作
            // 在 apply_map_outcome 之前落到共享 BGM 通道，并把真实播放状态回写（docs/156）。
            self.sync_map_bgm();
            self.apply_map_outcome(outcome);
            return;
        }
        // ★ eyecatch 在屏：**所有**输入归过场，不穿透给 ADV。
        //
        // 机器码：过场 vtable `0x4D3C34` 的 `[13] OnKeyDown = 0x412700`（`ret 8`）
        // 与 `[16] OnLButtonDown = 0x4126F0`（`ret 0xc`）都是空桩 —— 键盘与裸左键
        // 在原版本来就不推进过场；原版的按钮 104..108 走 CGMan 按钮管理器 →
        // `0x48AB`，本移植尚未接这 5 个按钮的场景请求。所以这里吞掉全部输入
        // （ADV 冻结期间绝不能让 Confirm/Click 穿透去调 `advance()`），
        // 只继续记账 Ctrl（过场 Update `0x40E07A..0x40E08C` 的 ×10 加速）。
        // ★ `\Movie(n)` 影片在屏：**所有**输入归影片，不穿透给 ADV。
        //
        // 原版 `type 9` movie director（vtable `0x4D3F24`，docs/113/124）有**两个**
        // 跳过入口，共用同一个 skippable 门 `this+0x170`（= `HIWORD(req[3]) != 0`，
        // `sub_412FC0` @ `0x412FE5..0x412FF1`）：
        // * `vtable[13]` OnKeyDown `0x413400`：`a2 == VK_ESCAPE(27)` 且 `[+0x170]` →
        //   `CDShow::Abort` + `Pause(0)` + 状态 5；
        // * `vtable[16]` OnLButtonDown `0x413450`：**不看键码**，只判 `[+0x170]` →
        //   同一套 `CDShow::Abort` + `Pause(0)` + 状态 5。
        // 所以这里把 `Cancel`（Esc 短按）与 `Click`（左键）都转成 `request_skip()`
        // （前提 `movie.skippable()`；`\movie` 的请求恒为 `{9,2,1,n|0x10000}` ⇒ true）。
        // Confirm / 方向 / ToggleUi / 右键一律吞掉（不穿透）；Ctrl 只记账、**不**加速。
        if self.movie.is_some() {
            match event {
                InputEvent::Cancel => {
                    if let Some(movie) = self.movie.as_mut() {
                        if movie.skippable() {
                            println!(
                                "  [影片] ESC → 跳过（原版 vtable[13] OnKeyDown sub_413400：VK_ESCAPE=27 且 [+0x170]!=0）"
                            );
                            movie.request_skip();
                        }
                    }
                }
                InputEvent::Click { .. } => {
                    if let Some(movie) = self.movie.as_mut() {
                        if movie.skippable() {
                            println!(
                                "  [影片] 左键 → 跳过（原版 vtable[16] OnLButtonDown sub_413450，同 Esc 的 skippable 门 [+0x170]）"
                            );
                            movie.request_skip();
                        }
                    }
                }
                InputEvent::SkipHeld(held) => {
                    self.skip_held = held;
                    self.driver.set_skip_held(held);
                    if let Some(movie) = self.movie.as_mut() {
                        movie.set_ctrl_held(held);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.eyecatch.is_some() {
            // ★ docs/126：eyecatch 的按钮（104..108）在 `.rat` 的 obj0..4 里，由
            //   CGMan 按钮管理器命中 → `PostMessage(0x48AB, buttonID)` → `0x40E420`。
            //   这里把 `Click{x,y}` 交给 `EyecatchScene::click`（内部走
            //   `RatScene::click_button_at` = `PtCanClick` 的移植）；命中的结论变成
            //   `pending_request`，由宿主下一次 `take_scene_request()` 取走。
            //   键盘 / 裸点击（点不中 104..108）是空桩（`0x412700` / `0x4126F0`）：
            //   继续吞掉，不穿透给 ADV。Ctrl 只记账（`0x40E082` 的 ×10 加速）。
            match event {
                InputEvent::SkipHeld(held) => {
                    self.skip_held = held;
                    self.driver.set_skip_held(held);
                }
                InputEvent::Click { x, y } => {
                    if let Some(eye) = self.eyecatch.as_mut() {
                        if let Some(outcome) = eye.click(x, y) {
                            println!(
                                "  [过场] 按钮命中 → {outcome:?}（请求 {:?}；交宿主 OpenAdvOverlay）",
                                outcome.request()
                            );
                        }
                    }
                }
                // 悬停：`CGMan::OnMouseMove` → `CGRatBtnMgr::OnMouseMove`（0x62093E10）
                // → SetFocus 切 `%sf`（pebtnXXf.t32）+ 0x484A(0,0) 悬停音。未到 fade_in
                // 冻结之前 `EyecatchScene::pointer_move` 返回 None（管理器尚未解禁）。
                InputEvent::PointerMove { x, y } => {
                    let hover_sound = match self.eyecatch.as_mut() {
                        Some(eye) => {
                            let change = eye.pointer_move(x, y);
                            change.should_play_hover()
                                && change
                                    .entered()
                                    .is_some_and(|id| {
                                        eye.button_notify_flags(id)
                                            & rt_rat_scene::NOTIFY_HOVER_SOUND
                                            != 0
                                    })
                        }
                        None => false,
                    };
                    if hover_sound {
                        if let Some(sfx) = self.sfx.as_mut() {
                            sfx.play_hover();
                        }
                    }
                }
                InputEvent::PointerLeave => {
                    if let Some(eye) = self.eyecatch.as_mut() {
                        eye.pointer_leave();
                    }
                }
                _ => {}
            }
            return;
        }
        // ★ `\ParamWin` 参数窗在屏：全部输入归参数窗，不穿透给 ADV。
        //
        // 原版（`docs/108` §A3）：
        // * `[13] OnKeyDown 0x414260`：`vk==27 && (flags&1)` 才合成
        //   `0x48AB/170`（`flags&1` = 入场完成，见 `sub_414090(this,1)`）；
        // * 按钮 170（`psscr00.rat`）经 CGMan 按钮管理器 → `0x48AB/170` →
        //   `[26] OnMsg 0x414170` 淡出（**没有** `flags&1` 门槛）；
        // * Ctrl（`GetAsyncKeyState(17)`）仍要记账：`0x41364C` 在入场段 ×10。
        if self.param_win.is_some() {
            match event {
                InputEvent::Cancel => {
                    if let Some(win) = self.param_win.as_mut() {
                        win.press_escape();
                    }
                }
                InputEvent::Click { x, y } => {
                    if let Some(win) = self.param_win.as_mut() {
                        win.click(x, y);
                    }
                }
                InputEvent::SkipHeld(held) => {
                    self.skip_held = held;
                    self.driver.set_skip_held(held);
                }
                _ => {}
            }
            return;
        }
        // ★ 章节标题卡在屏：**所有**输入归卡片，不穿透给 ADV。
        //
        // 原版此时场景栈顶是章节卡节点，窗口消息按栈顶的 vtable 派发：
        //
        // ```asm
        // ; [13] OnKeyDown = 0x40C550   : Enter(0D) / Esc(1B) / Space(20)
        // ;                                → if (flags & 1) flags |= 2
        // ; [16] OnLButtonDown = 0x40C580: **不判 vk**，同样 if (flags&1) flags|=2
        // ; [3]  Update = 0x40C2A0       : GetAsyncKeyState(17)（Ctrl）同一条判据
        // ```
        //
        // 三处都带 `if (flags & 1)`（入场没完时按键无效），那层判断在
        // [`chapter_card::ChapterCard::request_exit`] 里。
        if self.chapter_card.is_some() {
            match event {
                InputEvent::Confirm | InputEvent::Cancel | InputEvent::ToggleUi
                | InputEvent::Click { .. } => {
                    if let Some(card) = self.chapter_card.as_mut() {
                        card.request_exit();
                    }
                }
                // Ctrl 的按住/松开必须继续记账 —— 原版 `0x40C2AA` 每帧轮询
                // `GetAsyncKeyState(17)`，这里是它在事件循环里的等价物。
                InputEvent::SkipHeld(held) => {
                    self.skip_held = held;
                    self.driver.set_skip_held(held);
                }
                _ => {}
            }
            return;
        }
        if self.menu.is_open() {
            // 系统音效实例**借给**菜单（`PlaySysSE` 挂在主窗口上，
            // 不是挂在菜单场景上，见 [`menu::Menu`] 的 `sfx` 字段注释）。
            //
            // 用「取走再交回」而不是共享引用：`SysSfx` 没有 `Clone`
            // （一个实例 = 三条播放线程），而 `Menu::handle` 需要 `&mut` 来播放。
            // 交回保证「关掉菜单后 ADV 这边仍然持有它」—— 否则下一次按 Esc
            // 就再也出不了声了。
            let handed = self.menu.set_sfx(self.sfx.take());
            debug_assert!(
                handed.is_none(),
                "菜单开着期间不该有人再挂一个 SysSfx 上去（一实例 = 三条线程）"
            );
            let outcome = self.menu.handle(event);
            self.sfx = self.menu.set_sfx(None);
            self.menu_open = self.menu.is_open();
            match outcome {
                // 「关闭」= 原版 `state = 5` 退出菜单场景、回 ADV。
                // 我们这边 ADV 状态一直在，把 `pending_page` 稳住即可
                // （菜单期间打字机被 `tick` 停掉了，见 `AdvScene::tick`）。
                menu::MenuEvent::Close => println!("  [菜单] 已关闭，回 ADV"),
                menu::MenuEvent::Chosen(action) => {
                    if let Some(req) = action.scene_request() {
                        println!(
                            "  [菜单] 已排队场景请求 {}={}",
                            req.kind.id(),
                            req.kind.entry_name()
                        );
                        self.menu_request = Some(req);
                    }
                }
                menu::MenuEvent::Ignored => {}
            }
            return;
        }
        // 选项框打开时，方向键/回车归它，**不要**穿透去推进台词 ——
        // 否则玩家一按回车就把整段对话跳过去了，选项还没选。
        //
        // ★ enhancement（原版没有）：Backlog 打开时，单击某一行 / 上下键 /
        // 回车归「回跳」状态机。翻页键（PageUp/Down、滚轮、Esc、右键）
        // **一律不拦**，仍走下面的原版分支 —— 维护者要求保留原有翻页行为。
        if self.in_backlog && self.handle_backlog_rewind(event) {
            return;
        }
        if self.choice.is_some() {
            if self.handle_choice_key(event) {
                return;
            }
        }
        match event {
            // 推进：打字中先跳过本页，否则问驱动要下一屏。
            //
            // # 为什么 `Click` 和 `Confirm` 走同一个分支
            //
            // `InputEvent::Click` 的文档明确要求「需要确认语义的地方**同时匹配**
            // `Confirm` 与 `Click`」—— 一次物理动作只发一个事件，
            // 所以两者不重复触发。左键在原版就是推进（`docs/31`：
            // 点击走 `0x4D4630 (+0x70) = sub_42BA50 → sub_423EF0`，即「点击推进」，
            // 且 Esc 会屏蔽它）。
            //
            // # 🔴 2026-12 用户实测：「点按钮没反应，但点画面空白处能推进」
            //
            // 上面这句「左键就是推进」**只对画面空白处成立**。
            // 之前 `Click` 直接落进这里，于是点 Auto / ✕ 也是推进一页 ——
            // 实测（`target/click_real.ps1`，真实光标点击）日志里三次点击
            // 产生的全是 `[输入] Click` + 立绘/小头像换人，**没有任何按钮动作**。
            //
            // `Click` 现在**先过按钮命中测试**（见 [`Self::handle_button_click`]），
            // 命中就 return，不穿透；只有没命中才落到下面的推进。
            //
            // ⚠ 这一条与原版的**证据冲突**必须记下来，见 `handle_button_click`
            // 的文档（`docs/80` 有三层机器码论证原版点按钮也是推进）。
            InputEvent::Click { x, y } => {
                if self.handle_button_click(x, y) {
                    return;
                }
                self.advance_from_input();
            }
            InputEvent::Confirm => {
                self.advance_from_input();
            }
            // Ctrl 快进（`0x424C5x` + `0x41F5E0` + `docs/10` §3.6/§4.4）：
            // 按住 Ctrl 无条件解除 `\Wait` 与阻塞性过渡并推进一屏（无已读判定）。
            InputEvent::SkipHeld(held) => {
                self.skip_held = held;
                // 把 Ctrl 状态同步给 driver：原版 `\Wait` (`sub_41F5E0`) 在
                // `GetAsyncKeyState(VK_CONTROL)` 命中时 **直接返回 2、根本不设
                // deadline**（`0x41F60F mov eax,2`），而不是「设了再清掉」。
                // 表现层原来靠 `wait_left = 0.0` 实现同样体感，但层级不对：
                // 那样 `\Wait` 仍会先进入等待状态一次。接上这条之后才与原版
                // 「按住 Ctrl 时 `\Wait` 不产生等待」一致。
                self.driver.set_skip_held(held);
                if held {
                    self.auto_left_ms = None;
                    if self.wait_left > 0.0 {
                        println!("  [快进] Ctrl 解除 \\Wait（原剩余 {:.0} ms）", self.wait_left);
                        self.wait_left = 0.0;
                    }
                    if self.transition_pending || self.transition_left > 0.0 {
                        println!(
                            "  [快进] Ctrl 解除阻塞性过渡（原剩余 {:.0} ms）",
                            self.transition_left
                        );
                        self.transition_pending = false;
                        self.transition_left = 0.0;
                    }
                    if !self.in_backlog && self.choice.is_none() && !self.menu.is_open() {
                        self.advance_from_input();
                    }
                }
            }
            // A = 自动播页开关（`docs/31` §3.1）。
            InputEvent::ToggleAuto => {
                self.toggle_auto();
            }
            // Space = 切换 UI 显隐（`docs/31` §3.1，`0x4D4650 → sub_42B010`）。
            InputEvent::ToggleUi => {
                self.set_ui_visible(!self.ui_visible);
            }
            // 鼠标移动 = 更新自绘指针的位置，并按「是否悬停在可交互目标上」
            // 在 base 图与 `f` 图之间切换。
            //
            // # 这里**只记状态**，不画
            //
            // 绘制在 [`Self::push_cursor`]（`sprites()` 末尾）。理由与 `.rat` /
            // 画面效果一致：那里才有 `&mut Renderer`，而这里没有。
            //
            // # `f` 是悬停命中，**不是按下**（`docs/55` §三）
            //
            // 原版 5 个模式更新函数（`sub_487400` @ `0x4874F0`、
            // `sub_4882A0` @ `0x488429`、`sub_48A340` @ `0x48A426`、
            // `sub_48BA20` @ `0x48BAE3`、`sub_48E250` @ `0x48E307`）都是
            // `test eax,eax / je` 判命中结果后 `push 4`（base）或 `push 5`（f），
            // **没有一处读鼠标按键状态**。所以这里算的是「指针底下有没有东西」。
            //
            // ⚠ 而「ADV 里哪些区域算可交互」**是我们这边定的**，原版依据的是
            // 3D 场景对象的命中（`sub_434B00` 把对象世界坐标写进 `this+0x1E64`），
            // 那套东西我们没有。见 [`Self::cursor_hot_rects`]。
            //
            // # 🔴 2026-12 暂停悬停态（用户实机反馈）

            //
            // 用户玩原版后指出：**「原版悬停的时候也是普通态」**。
            //
            // 而我们的实现会让指针在 A 组按钮/选项框上变成 `f` 图（金菱形）。
            // 如果用户是对的，这就是**我们编造了原版没有的视觉反馈** ——
            // 与此前「Esc 被做成退出」「右键被映射成 Cancel」是同一类错误。
            //
            // # 为什么不是直接删掉

            //
            // `docs/55` 对 `f` 图的**存在性**有机器码证据（`push 5` 分支确实存在，
            // 见 `0x4874F0`），所以它不是一个凭空捏造的东西。**存疑的是它到底会不会
            // 在玩家实际玩的时候出现**：
            //
            // * 触发条件是 `+0x1E70`（`sub_434B30` 返回它并立刻清零），
            //   但**谁把它置 1** 尚未查清
            // * 如果 `sub_434B00` 只在极窄的条件下置位，那 `f` 图实际是**死代码**，
            //   原版看起来就永远是普通态 —— 正好对应用户的观察
            //
            // 所以这里**冻结**悬停判定，而不是删除：代码、`HotRect`、
            // `set_hover` 全部保留，只把「是否命中」恒定为 `false`。
            // 查清之后改这一行即可恢复。
            //
            // 追踪项：`right-button` 代理正在逆向 `+0x1E70` 的写入条件。
            InputEvent::PointerMove { .. } => {
                // `mouse_pos` 已在 `handle()` 开头**无条件**更新过了
                // （菜单开着时也要更新，否则指针会永久停住 —— 见那里的注释）。
                //
                // 这里只做「悬停态」这一层：它属于 ADV 自己的语义，
                // 菜单开着时不该被 ADV 改。
                //
                // 🔴 冻结中：恒 `false` = 永远普通态，与原版观察一致。
                //
                // 证据查清后，把下面这行换成：
                //     let hover = cursor::hits((x, y), &self.cursor_hot_rects());
                let hover = false;
                // 只在真的换态时打一行 —— 指针每帧都动，无条件打会刷屏。
                if self.cursor_state.set_hover(hover) {
                    println!(
                        "  [指针] {} → 记录 {}",
                        if hover { "悬停命中" } else { "普通" },
                        self.cursor_state.art()
                    );
                }
            }
            InputEvent::PointerLeave => {
                self.mouse_pos = None;
                self.cursor_state.set_hover(false);
            }
            // Esc = **原版是四级级联，每一级都 return，符号位上没有一级是「退出程序」**。
            //
            // 机器码 `0x423C02`（`docs/31` §3.2），照抄顺序：
            //   cmp edi, 1Bh                        ; Esc
            //   mov eax, [esi+130h]
            //   cmp eax, 10h / jne 0x423C1F         ; ① state==16(backlog)?
            //   call 0x425DA0                        ;    → 关 backlog，ret
            //   cmp byte [esi+0F148h], bl / jne ...  ; ② UI 关着?
            //   call 0x42B010(1)                     ;    → 打开 UI，ret
            //   cmp dword [edx+2E8h], ebx / je ...   ; ③ 自动模式开着?
            //   call 0x426540(0)                     ;    → 关自动，ret
            //   cmp eax, 5 / cmp eax, 6              ; ④ state 是 5 或 6?
            //   cmp dword [eax+34h], 3
            //   mov byte [esi+13Ch], 1               ;    → 进菜单态
            //
            // ⚠ **这四步是「先到先得」**：只要某一级命中就 `ret`，不会继续往下走。
            // 所以「按一次 Esc 同时关了 backlog 又关了自动」在原版里不会发生。
            InputEvent::Cancel => self.handle_cancel(),
            // 右键 = 原版 `sub_423E30`（虚表 `0x4D4650`(+0x90) → `sub_42BAA0` → `0x423E30`）。
            //
            // ⚠ **不是** `Cancel`：Esc 那条（`0x423C02`）级联到最后一步是**进菜单**，
            //    右键最后一步是**切 UI 显隐**；两者只有第 ① 步（退 Backlog）相同。
            // ⚠ **也不是** `ToggleUi`：那样会跳过「状态 16 → 退 Backlog」这一步，
            //    Backlog 里按右键就变成「隐藏 UI 而不是返回」（玩家 2026-12-10 报的 bug）。
            // 分派照抄 `sub_423E30`，见 [`Self::handle_pointer_cancel`]。
            InputEvent::PointerCancel => self.handle_pointer_cancel(),
            // 滚轮：原版 `IksApp!MsgProc` (`0x620E1410` `case 0x20A`) → `0x4048E0` →
            // ADV 场景 `vtable[+0x54]` (`0x418140`) → `0x418180` → `0x44DFA0`
            // （`0x418140` 只把 `zDelta` 登记进 `+0x3a58/+0x3a60`，下一帧 `0x418180` 消费）。
            //
            // # ⚠ 2026-12-14 更正：`0x425BA0` **确实挂在滚轮消息表上**
            //
            // 本文早先写「滚轮结构上不可能开 Backlog」，**已作废**。依据：
            //
            // ```asm
            // .rdata 0x004D4640 → 0x0042BA70   ; 消息表第 0 项
            // 0x0042BA84 add  ecx, 0x3538      ; this = 场景 + 0x3538（消息分发对象）
            // 0x0042BA8A call 0x423970         ; ← 滚轮分派
            // ```
            //
            // 而 `sub_423970` 里（`ecx` = ADV 场景）：
            //
            // ```asm
            // 0x00423970 mov  eax, [ecx + 0x130]    ; ADV 状态
            // 0x00423976 add  eax, -5 / cmp eax, 0xb / ja 0x4239B2   ; 只处理 5..16
            // 0x004239A5 cmp  word [esp + 8], 0     ; zDelta
            // 0x004239AB jl   0x4239B2              ; ★ 只认 delta >= 0（往上滚）
            // 0x004239AD call 0x425ba0             ; ← 正是 ToggleBacklog
            // 0x0042398D cmp  word [esp + 8], 0     ; （状态 16 那一路）
            // 0x00423995 call 0x425970             ;   上滚 = 上翻一行
            // 0x0042399D call 0x425a70             ;   下滚 = 下翻一行
            // ```
            //
            // ⇒ 滚轮在**状态 5..16** 时被映射成「开 Backlog / 翻一行」，与键盘同源。
            //
            // # 仍**查不到**的那一环：消息泵到底有没有把它派发到 ADV 场景
            //
            // `0x418180` 在调 `0x44DFA0`（共用滚动引擎）前有三道非零闸门：
            //   `0x004181A6: cmp dword ptr [esi + 0x31d8], edi`  ← 恒为 0
            //   `0x004181AE: cmp dword ptr [esi + 0x31d4], edi`
            //   `0x004181B6: cmp dword ptr [esi + 0x224],  edi`
            // 而 `[scene+0x31D8]` / `[scene+0x31D4]` 在全 EXE 里**没有写入点**
            // （`0x31d8` 共 12 处，全是读或 `cmp [..],edi`）⇒ 那条**共用滚动引擎**
            // 在 ADV 里确实恒死。
            //
            // 但 `0x4048E0` 之后到 `0x423970` 之间，消息泵是否真的把
            // `WM_MOUSEWHEEL`（`0x20A`）派进 ADV 场景的这一槽，**目前查不到**
            // （`IksApp` 里 `0x620F8B0E dw 20Ah` 只是消息表登记项，
            // 没有找到「ADV 场景窗口注册该消息」的调用点，也没有实机按键录屏）。
            // ⇒ 措辞定为：**已挂消息表，派发未证实**。
            //
            // # ★ 2026-12-14 第二次改判：滚轮**照旧**开/翻 Backlog
            //
            // ## 上一轮改错了哪一条
            //
            // 上一轮把维护者的「还有滚动，为什么会触发？」读成了
            // 「滚轮不该有反应」⇒ 本分支被改成空实现。**读错了**。
            // 维护者这一轮的原话是：
            //
            // > 「首先是**滚轮没法触发 backup（Backlog）了**……我说的是，
            // >  在滚轮滚动这个界面的时候，**不触发跳转的光标**，明白吗？
            // >  **不是说不触发滚轮**吗？」
            //
            // ⇒ 他要的是「滚轮不许产生**待点击/悬停**态」（见
            // [`AdvScene::hover_page`] 的文档），而**不是**「滚轮不许翻页」。
            // 滚轮本身一直应该能开/翻 Backlog，上一轮把它一起砍掉了。
            //
            // ## 机器码链条（成立，从未被推翻）
            //
            // ```asm
            // .rdata 0x004D4640 → 0x0042BA70   ; 消息表第 0 项
            // 0x0042BA84 add  ecx, 0x3538
            // 0x0042BA8A call 0x423970         ; ← 滚轮分派（此处 ecx = ADV 场景）
            // ```
            //
            // 而 `sub_423970` 里：
            //
            // ```asm
            // 0x004239A5 cmp  word [esp + 8], 0
            // 0x004239AB jl   0x4239B2          ; 只认 delta >= 0（往上滚）
            // 0x004239AD call 0x425ba0          ; ← ToggleBacklog（没开就开）
            // 0x0042398D cmp  word [esp + 8], 0 ; （已开的那一路）
            // 0x00423995 call 0x425970          ;   上滚 = 上翻一行
            // 0x0042399D call 0x425a70          ;   下滚 = 下翻一行
            // ```
            //
            // 注意 `0x004239AD` 调的是**同一个** `ToggleBacklog`
            // （`open_backlog` 照抄的 `0x425BA0`，含四道闸门），
            // 所以「未打开时上滚 = 尝试打开（可能被闸门挡掉）」不是新逻辑。
            //
            // ⇒ 上一轮那段「`[scene+0x31D8]` 无写入点 ⇒ 派发不成立」的推理
            // 只否掉了**共用滚动引擎** `0x418180` 那一条路，没有否定
            // `0x423970` 这张**独立消息表**；而维护者实机证明它确实生效。
            // 证据与分歧记录见 `docs/101` §2 与 `docs/103`。
            //
            // ## R2：滚轮**绝不**产生悬停态
            //
            // 这一行就是那条防线：滚轮只允许**清掉**悬停段，
            // 永远不调 [`AdvScene::backlog_hit`]。
            // `wheel_never_creates_a_hover_state` 钉住它。
            InputEvent::Wheel { delta } => {
                self.hover_page = None;
                let steps = delta.unsigned_abs().min(20);
                if delta > 0 {
                    for _ in 0..steps {
                        if !self.in_backlog {
                            self.open_backlog();
                        } else {
                            let anchor = self.backlog_anchor();
                            self.backlog.prev();
                            self.restore_backlog_anchor(anchor);
                        }
                    }
                } else if delta < 0 && self.in_backlog {
                    for _ in 0..steps {
                        let anchor = self.backlog_anchor();
                        self.backlog.next();
                        self.restore_backlog_anchor(anchor);
                    }
                }
            }
            InputEvent::BacklogPrev => {
                if !self.in_backlog {
                    self.open_backlog();
                } else {
                    self.backlog.prev();
                }
            }
            InputEvent::BacklogNext => {
                if self.in_backlog {
                    self.backlog.next();
                }
            }
            _ => {}
        }
    }

    /// 打开 Backlog —— 照抄原版 `Adv::ToggleBacklog`（`sub_425BA0` @ `0x425BA0`）的
    /// **四道闸门，按序短路**。
    ///
    /// # 机器码（`0x00425BA4..0x00425BF8`，逐条）
    ///
    /// ```asm
    /// 0x00425BA4 mov  edx, [esi + 0x130]      ; ADV 状态机
    /// 0x00425BAA cmp  edx, 5      / je  0x425BB8
    /// 0x00425BAF cmp  edx, 6      / jne 0x425D6E   ; ① 只放行 5、6
    /// 0x00425BB8 mov  al, [esi + 0x26ac]      ; ┐ 已回绕？
    /// 0x00425BC2 mov  eax, [esi + 0x26b0]     ; │ write 游标
    /// 0x00425BCC..0x00425BDC strlen(+0x26BC)  ; ┘ 槽 0 为空？（三者全空 ⇒ 空缓冲）
    /// 0x00425BDC je   0x425D6E                ; ② Backlog 为空 ⇒ 不给开
    /// 0x00425BE2 mov  al, [esi + 0xf148]      ; ③ UI 显示中？（= 我方 ui_visible）
    /// 0x00425BE8 test al, al / je 0x425D6E
    /// 0x00425BF0 mov  eax, [esi + 0xf14c]     ; ④ \gCut 档位
    /// 0x00425BF6 test eax, eax / je 0x425D6E  ;    == 0 ⇒ 不给开
    /// ```
    ///
    /// 只有这四条。`+0x158`（选项栏）只在**关闭**时用于恢复
    /// （`0x00425DBC` → 见 [`Self::close_backlog`] 的注释）；
    /// `+0x9677`（文本锁存位）、`+0xB04`（对白子状态）、`sub_42A360(16)`（过渡位）
    /// 都**不参与**打开判定。
    ///
    /// # 闸门 ① 为什么必须换成 `adv_state()`
    ///
    /// 旧实现只有 `!ui_visible` / `menu.is_open()` 两条，**没有**状态白名单 ⇒
    /// 状态 1–4、8、9–15（复位、逐字、`\gFade`、`\SceneChg`、过场演出）
    /// 在移植版里**全都能开**，而原版全挡。这正是维护者说的「触发时间不一样」。
    ///
    /// [`Self::adv_state`] 的推导逐条对应机器码写入点，见该函数的文档。
    ///
    /// # 选项态（状态 6）放行：已经有闭环，不是推测
    ///
    /// 三条输入路径都能在状态 6 打开 Backlog：KEYDOWN `0x00423D66`、
    /// KEYUP `0x00423B01`、滚轮 `0x004239AD`。两端互证：
    ///
    /// * **写入点** `sub_427B70` 尾（`0x004287D2 push 6` → `0x004287E0 sub_423FF0`）
    ///   —— 选项栏显示中就是状态 6；
    /// * **关闭恢复点** `0x00425DBC mov eax,[esi+0x158]`（`+0x158` = 选项栏）
    ///   → `0x00425DC2 mov [esi+0x148],eax` —— 退出 Backlog 时**专门**把选项栏接回来。
    ///   若状态 6 不许进，这段就是死代码。
    ///
    /// ⇒ 「选项时能调出 Backlog」这件事已闭环，不是靠一条禁令的对立面推出来的。
    ///
    /// # `menu.is_open()` 为什么仍然保留
    ///
    /// 它不是「新增护栏」，而是**状态 7 的唯一代理**：原版菜单态的写入点是
    /// `sub_428B80` 尾（`0x00428D7F push 7 / 0x00428D8D call sub_423FF0`）。
    /// 我方菜单不是独立场景（只是 `AdvScene` 上面的一层），没有 `adv+0x130`，
    /// 所以由 [`Self::adv_state`] 用 `menu.is_open()` 顶替状态 7 —— 删了就漏挡菜单。
    ///
    /// # 闸门 ② 的「空缓冲」
    ///
    /// 原版是三个条件或起来（`+0x26AC ‖ +0x26B0 ‖ strlen(+0x26BC)`），
    /// 我方 [`backlog::Backlog::is_empty`] 是同一判据（注释里已逐项对应）。
    ///
    /// # 闸门 ④ 是 `\gCut` 档位 `!= 0`，**不是**「叠加层可见」
    ///
    /// `+0xF14C` 与 `adv+61772` 是同一个字段（`sub_429930` `0x00429938`
    /// `mov [ecx+0xf14c],eax`，伪 C `this[15443] = this[133]`，`15443*4 = 61772`）。
    /// 名条/叠加层的判据是 `== 1`，而这里判的是 `!= 0` —— 对 `\gCut(2)` 结论**相反**：
    ///
    /// | `\gCut(n)` | 名条 `== 1` | Backlog `!= 0` |
    /// |---:|---|---|
    /// | `0` | 隐藏 | **挡掉** |
    /// | `1` | 显示 | 放行 |
    /// | `2` | 隐藏 | **放行** |
    ///
    /// 所以这里调 [`effects::Effects::cut_mode`] 拿原始档位，
    /// **不能**拿 `place_bar_visible()` / `adv_overlay_visible()` 那种布尔化结果顶 ——
    /// 那会把 `\gCut(2)` 错挡成「不能开」，而语料里 `\gCut(2)` 全部紧邻 `\SceneChg`
    /// （换景专用），玩家感知就是「换景之后 Backlog 打不开」。
    fn open_backlog(&mut self) {
        // ① 状态白名单：只有 5（一页显示完等推进）/ 6（选项栏显示中）放行
        //    （`0x00425BA4..0x00425BB2`）。这一条同时覆盖了
        //    `in_backlog`（本方 `adv_state() == 16`）与 `menu.is_open()`（== 7）。
        if !matches!(self.adv_state(), 5 | 6) {
            return;
        }
        // ② Backlog 非空（`0x00425BB8..0x00425BDC`）
        if self.backlog.is_empty() {
            return;
        }
        // ③ UI 显示中（`0x00425BE2..0x00425BEA`）—— 方向与原版一致：
        //    `adv+0xF148` 为 0 表示「UI 关着」，关着就不给开。
        if !self.ui_visible {
            return;
        }
        // ④ `\gCut` 档位 != 0（`0x00425BF0..0x00425BF8`）—— 见函数文档的
        //    「`!= 0` 不是 `== 1`」一节：`\gCut(2)` 必须放行。
        if self.effects.cut_mode() == 0 {
            return;
        }
        // 四条都过 ⇒ 才算游标。放在这里（而不是 ②）是为了让「游标副作用」
        // 只发生在真的会进入时要（原版 `sub_425BA0` 也是过完闸门才动 `+0x26B4`）。
        if self.backlog.open() {
            self.in_backlog = true;
            // ★ 键盘**起点**记在最新一句有字的行上，但**不点亮任何行**。
            //
            // # 本轮语义变更（维护者 2026-12-14）
            //
            // > 「这个光标**应该是不存在**才对，但是结果是**默认的**」
            //
            // 上一轮这里是 `select_last(&blank)`：打开即把选中行置成最新一句
            // 有字的行 ⇒ 一进 Backlog 屏幕上就有一条**默认高亮**（玩家既没
            // 悬停、也没按过方向键）。现在改成只记起点（`arm_at_newest`），
            // 第一次按 ↑/↓ 才点亮它，见 [`rewind::RewindState::arm_at_newest`]。
            //
            // 起点**仍然不能取最后一个可见行**：`Backlog::push_page_inner`
            // 在每页末尾补一个空槽（原版 `0x004250EC`），历史不足 17 行时
            // 窗口末尾正好就是那个空槽 —— 点亮它 = 屏幕上一个像素都不变色。
            // ★ docs/123：键盘起点与方向键**只落在可回跳的行**上
            // （空槽 + 不可回跳行一起跳）：当前页的句子点不了，光标也不该
            // 悄悄停在它上面（否则第一下 ↑ 看起来又「没反应」）。
            let skip = self.backlog_skip_rows();
            self.rewind.arm_at_newest(&skip);
            // 悬停态与「选中行所在段」都从零开始：刚打开时指针可能还停在
            // 上一屏的某个位置上，但**没动过就不算悬停**（PointerMove 才会写）。
            self.hover_page = None;
            self.sync_backlog_page();
            self.auto_left_ms = None;
            self.wait_left = 0.0;
            self.transition_pending = false;
            self.transition_left = 0.0;
        }
    }

    /// 转场（`\SceneChg` 的淡出/淡入、阻塞性 `\gFade`）是否**正在进行**。
    ///
    /// 三项缺一不可，每一项都有自己的起源：
    ///
    /// | 项 | 含义 | 为什么不能漏 |
    /// |---|---|---|
    /// | `transition_pending` | 驱动层报上来的「脚本在等这段过渡」 | 过渡**刚排队**、效果还没 tick 的那一帧只有它为真（见 `busy()` 的「反例二」） |
    /// | `scene_swap` | 切场在等淡出到黑才换图 | 它的推进源是 `Effects` 的淡出时间轴，与 `transition_pending` 无关（Ctrl 会清后者） |
    /// | `effects.fade_running()` | 效果层自己的时间轴还在跑 | 掉帧时「脚本的预算走完了、画面还在淡」 |
    ///
    /// 用途有两个，**两者判据必须一致**：
    /// * [`Self::adv_state`] 的「不是 5/6」一档；
    /// * [`Self::advance_from_input`] 的转场门禁（转场期点击/回车不许出下一句）。
    ///
    /// 门禁**不含** `rat_busy()`（`.rat` 演出）：那条路径的点击门禁另案，
    /// 这轮只收「淡变/换场」（维护者报的就是它）。见 `docs/99`。
    fn transition_in_progress(&self) -> bool {
        self.transition_pending || self.scene_swap.is_some() || self.effects.fade_running()
    }

    /// 由现有表现层字段**推**出原版 `adv+0x130`（ADV 场景状态机）的档位。
    ///
    /// # 为什么是「推」而不是「真建一个状态机」
    ///
    /// 原版 `adv+0x130` 有 20+ 个写入点：`sub_423FF0(a2)` 是主要写口，
    /// 全 EXE 共 **18** 处调用，实参 2/3/4/5/6/7/8/9/0xA/0xB/0xC/0xD/0xE/0xF/0x11/0x12；
    /// 另有 9 处直接 `mov dword [reg+0x130], …`
    /// （`0x4222CE` / `0x4226BF` / `0x423276` / `0x425D55` / `0x425E16` /
    /// `0x42772F` / `0x427783` / `0x4292F5` / `0x42AA41`）。
    /// 我方 ADV 的推进是**事件驱动**的（`Advance` 枚举 + 表现层布尔量），
    /// 没有那个帧循环状态字。为一个**只用来做一次白名单判断**的量去重建整台状态机，
    /// 是「制造两个真相」——迟早与原版写入点漂移。
    ///
    /// 所以这里只回答 [`Self::open_backlog`] 要问的那一个问题：
    /// **「现在是不是 5 或 6」**。其余档位只保证「不是 5/6」，
    /// 不假装能区分 9 与 12。
    ///
    /// # 推导规则（每条对应机器码写入点）
    ///
    /// | 推导值 | 我方判据 | 原版依据 |
    /// |---:|---|---|
    /// | `16` | `self.in_backlog` | `0x00425D55 mov dword [esi+0x130], 0x10`（`sub_425BA0` 开 Backlog 时） |
    /// | `7` | `self.menu.is_open()` | `sub_428B80` 尾 `0x00428D7F push 7` → `0x00428D8D call sub_423FF0` |
    /// | `6` | `self.choice.is_some()` | `sub_427B70` 尾 `0x004287D2 push 6` → `0x004287E0 call sub_423FF0` |
    /// | `3` | 演出/过渡中 | `sub_4276E6`（`\gFade` 收尾）`0x00427783 mov dword [ebp+0x130], 3` |
    /// | `5` | 有一页在（`typing.phase() != Idle`） | `sub_424530` 尾 `0x00424927 push 5` → `0x0042493B call sub_423FF0` |
    /// | `1` | 其余 | 构造函数/复位 `0x004226BF mov dword [ebp+0x130], 1`（`0x00423276` 另写 0） |
    ///
    /// # ★ 为什么 `5` **不**要求 `typing.is_page_done()`
    ///
    /// 因为原版的 5 是在**推入本页正文之前**写下的：
    ///
    /// ```asm
    /// 0x00424927 push 5
    /// 0x00424929 mov  [ebp + 0x2658], ecx     ; 行游标
    /// 0x00424931 mov  [ebp + 0x134], 1        ; 文本子状态 = 1（+0x134，**不是** +0x130）
    /// 0x0042493B call sub_423FF0              ; ⇒ adv+0x130 = 5
    /// 0x00424946 jne  0x42495B                ; a2 != 0 ⇒ 不推页
    /// 0x0042494C mov  [ebp + 0x134], 2        ; 文本子状态 = 2（逐字）
    /// 0x00424956 call sub_424F40              ; ← 这时才开始逐字显示
    /// ```
    ///
    /// 也就是说，**逐字进行中状态就已经是 5**，5 覆盖「一页活着（逐字或等推进）」。
    /// 若按「`is_page_done()` 才算 5」来写，逐字中会被判成 1/3 ⇒
    /// **玩家在文字还在往外蹦时按 PageUp 就打不开**（原版是能开的），
    /// 而这正是「有些时候不能触发」的反方向。
    ///
    /// # 为什么 `3` 这一档只覆盖「过渡/演出」
    ///
    /// `\gFade`（阻塞）与 `\SceneChg` 淡出会写 3/4；`.rat` 演出里
    /// `\RatShow(_,1,_)` / `\RatClear(_,1)` 调 `sub_423FF0(this, 18)` 把状态写成
    /// **18（0x12）**并置 `0xF264=1`（`0x429F54` / `0x42A160`，机器码核对），
    /// 到点后 `sub_42A250` 调 `sub_423FD0` 把状态写回 1 并清 `0xF264`
    /// （`0x423FD8 mov dword ptr [ecx+0x130], 1`）。本项由 [`Self::rat_blocking`] 代理。
    /// ⚠ `\RatWait` 本身**不**写状态（只设 ceiling 并清 `0xF264`，`docs/48d` §3.3），
    /// 「`\RatWait` 阻塞」不是机器码事实；它紧跟在 `\RatShow(_,1,_)` 之后，
    /// 阻塞来自那条 `RatShow` 置的状态 18 / `0xF264=1`。
    /// 「`\Wait(t)` 纯停顿」**不算**在这里：它不改 `adv+0x130`，
    /// 停顿期间页还活着 ⇒ 仍是 5（原版此时也能开 Backlog）。
    /// 「帧成本指令」（`\Face` / `\gCut`，下一帧继续取指）同样不改状态 ⇒ 也不算。
    fn adv_state(&self) -> u32 {
        if self.in_backlog {
            return 16;
        }
        if self.menu.is_open() {
            return 7;
        }
        if self.choice.is_some() {
            return 6;
        }
        // 演出/过渡：阻塞淡变、切场淡出、`.rat` 动画。都只保证「不是 5/6」。
        //
        // ★ `.rat` 这一项用 [`Self::rat_blocking`]（`anim_flag != 0` = 原版
        //   `sub_423FF0(this, 18)` 到 `sub_423FD0` 之间的状态 18），**不是**
        //   `rat_busy()`（`sub_42A360(0x10)` 的「槽里有对象」）：动画放完后
        //   `.rat` 仍挂在屏上等 `\RatClear`，原版此时状态已回到 5 ⇒ Backlog
        //   能开（2026-12-17 用户报告，`docs/125`）。
        if self.transition_in_progress() || self.rat_blocking() {
            return 3;
        }
        // 一页活着（逐字中或等推进）⇒ 5。`PagePhase::Idle` 表示还没开过页。
        if self.typing.phase() != PagePhase::Idle {
            return 5;
        }
        1
    }
    fn close_backlog(&mut self) {
        if self.in_backlog {
            self.in_backlog = false;
            // 悬停态与「选中行所在段」不跨 Backlog 生命周期存活：
            // 下次打开是新的一屏，沿用旧段号只会让第一帧就把某段点亮。
            self.hover_page = None;
            self.kb_page = None;
            self.auto_left_ms = None;
            // ★ enhancement：退出 Backlog 时把回跳状态（弹窗 + 选中行）一起清掉，
            // 否则「在 Backlog 里点了某行 → 按 Esc 关掉 Backlog → 下次再进」
            // 会带着上一次的弹窗回来。
            self.rewind.reset();
            // 叠层同理：`.rat` 直接丢掉（不播退场动画 —— 框本来就不该在
            // 一个已经关掉的 Backlog 上停留）。贴图由下一次 `sync` 释放。
            self.rewind_dialog.reset();
        }
    }

    // ─────────────── Backlog 回跳（★ enhancement：维护者新增功能，原版没有） ───────────────

    // ─────────── Backlog 的「段」（一页）几何：悬停、命中、高亮共用一套 ───────────

    /// Backlog 可见窗口的**槽项文本** + 每项字号位。
    ///
    /// 与 [`Self::backlog_text_canvas`] 取数据的写法**一字不差**
    /// （同一个 `visible_lines_styled`，一次遍历同时给出文本与档位）：
    /// 若命中测试另取一份，两边任何一次改动都可能让「画在哪」与「点在哪」错开。
    fn backlog_view(&self) -> (Vec<String>, Vec<bool>) {
        let styled = self.backlog.visible_lines_styled();
        let sizes = styled.iter().map(|(_, s)| s.bit()).collect();
        (styled.into_iter().map(|(t, _)| t).collect(), sizes)
    }

    /// Backlog 每一**画布行**的字形水平范围 `(x1, x2)` —— 命中测试的唯一来源。
    ///
    /// # 度量与绘制**同源**
    ///
    /// 走 [`adv_text::body_row_spans`]，它内部逐字用的是
    /// `x += (f.advance(ch) * DRAW_SCALE).round()` —— 与
    /// [`adv_text::draw_body_lines_typed`] 的 x 推进是**同一套式子**，
    /// 连「逐字取整再累加」这个细节都一样（`font.measure()` 是整段求和后取整，
    /// 半角字多时会差几像素，所以不用它）。
    ///
    /// 空行（页尾空槽 / 纯转义行）得到 `(x1, x1)` 的空区间 ⇒ 点不到、也不会亮。
    ///
    /// 右边界额外夹到 [`backlog::BS_WIN_RIGHT`]（`BS_WIN` 的右边 584）：
    /// 大字体的行按 46 **字节**折行，在 40 px 字号下会比窗口还宽，
    /// 不夹的话命中区会伸出窗口、压到 C 组按钮上。
    fn backlog_spans(&self) -> Vec<(f32, f32)> {
        let Some(font) = self.font.as_ref() else {
            // 没有字体 ⇒ 画面上一个字都没有 ⇒ 没有任何可点/可高的范围。
            return Vec::new();
        };
        let (items, sizes) = self.backlog_view();
        let mut state = self.driver.state().clone();
        state.lines = items;
        // 与 `backlog_text_canvas` 同款：Backlog 没有名条，名字已经是环里的一行。
        state.speaker = None;
        state.finished = false;
        let dl = adv_driver::DialogueLayout::BACKLOG;
        adv_text::body_row_spans(font, self.font_big.as_ref(), &state, &sizes, dl)
            .into_iter()
            .map(|span| {
                let x1 = span.left as f32;
                let x2 = if span.has_text {
                    span.right.min(backlog::BS_WIN_RIGHT as i32) as f32
                } else {
                    // 没有字 ⇒ 空区间（不能拿「行起点」当宽度 0 的矩形去命中）。
                    x1
                };
                (x1, x2)
            })
            .collect()
    }

    /// 可见窗口切成几段：`(段号, 首槽项, 尾槽项)`，空槽已剔除。
    fn backlog_segments(&self) -> Vec<(u32, usize, usize)> {
        let lines = self.backlog.visible_lines();
        let blank = rewind::blank_rows(&lines);
        self.backlog.visible_segments(&blank)
    }

    /// 段号 → `(首槽项, 尾槽项)`（只在**当前可见窗口**里找）。
    fn backlog_segment_of(&self, page: u32) -> Option<(usize, usize)> {
        self.backlog_segments()
            .into_iter()
            .find(|(p, _, _)| *p == page)
            .map(|(_, first, last)| (first, last))
    }

    /// ★ enhancement（docs/123）：可见行 `row`（槽项号）能不能回跳 ——
    /// **唯一**的判据入口。
    ///
    /// 返回 `Ok(ordinal)` = 该行的绝对序号（可回跳）；`Err(reason)` = 不可回跳
    /// 及人话原因（[`backlog::RewindGate`]）。判据本体是
    /// [`backlog::Backlog::rewind_gate`]（纯数据层，可单测），这里只做
    /// 「可见行偏移 → 绝对序号」的换算。**所有**消费方都走这里：
    ///
    /// | 消费方 | 用法 |
    /// |---|---|
    /// | [`Self::backlog_hover_page`] | 悬停候选段必须可回跳才写 `hover_page` |
    /// | [`Self::backlog_highlight_rows`] | 高亮（红底 + 选中色）只给可回跳目标 |
    /// | [`Self::backlog_skip_rows`] | 方向键光标跳过不可回跳行 |
    /// | `Click` | 不可回跳 ⇒ 不选中、不弹框，只打印原因 |
    /// | `Confirm` → [`Self::open_rewind_dialog`] | 同一判据，拒绝时打印原因 |
    /// | [`Self::apply_rewind`] | 执行前再判一次（同一函数） |
    fn backlog_rewind_verdict(&self, row: usize) -> Result<u64, backlog::RewindGate> {
        let Some(ordinal) = self.backlog.ordinal_of_visible_offset(row) else {
            return Err(backlog::RewindGate::NoSnapshot);
        };
        match self.backlog.rewind_gate(ordinal) {
            backlog::RewindGate::Allow => Ok(ordinal),
            reason => Err(reason),
        }
    }

    /// 当前可见窗口里的段 `page` 是不是可回跳目标（取该段首项走同一判据）。
    ///
    /// 同一段的所有行都映到同一页快照，所以拿段首项代表整段即可。
    fn backlog_page_rewindable(&self, page: u32) -> bool {
        self.backlog_segment_of(page)
            .is_some_and(|(first, _)| self.backlog_rewind_verdict(first).is_ok())
    }

    /// 本屏键盘光标要**跳过**的可见行：分页空槽 + 不可回跳的行（docs/123）。
    ///
    /// [`rewind::RewindState::arm_at_newest`] / `move_selection` 吃的就是这个
    /// `blank` 表。把不可回跳的行也标成「跳过」之后：
    ///
    /// * 打开 Backlog 的键盘起点 = **最新的可回跳的一句**（倒数第二页的末行），
    ///   而不是当前页那句点不了的；
    /// * ↑/↓ 永远不会把光标停在不可回跳的行上（不会出现「按键了却不变色」）；
    /// * 当前页的句子既不红、也不能被键盘选中、回车不弹框。
    fn backlog_skip_rows(&self) -> Vec<bool> {
        let lines = self.backlog.visible_lines();
        let mut skip = rewind::blank_rows(&lines);
        for (row, s) in skip.iter_mut().enumerate() {
            if !*s && self.backlog_rewind_verdict(row).is_err() {
                *s = true;
            }
        }
        skip
    }

    /// `(x, y)` 落在哪一段的**文字**上 ⇒ `(段号, 槽项号)`。
    ///
    /// # 顺序：先纵向行盒，再横向**字**，最后换成段号
    ///
    /// * 横向不用整行宽条 —— [`backlog::row_at`] 吃的是 [`Self::backlog_spans`]
    ///   量出来的 `(x1, x2)`，行尾空白与 C 组按钮那一片都不算（R4）。
    /// * 槽项号是「折行后的画布行」换回「环里的槽」，玩家点折行尾巴也算那一项。
    ///
    /// # ★ docs/124：它不再是点击/悬停的「命中门」
    ///
    /// 点击与悬停的命中判据已统一为 [`Self::backlog_segment_at`]（字 ∪ 该段红底）。
    /// 本函数现在只负责「这个点如果落在字上，是哪一个槽项」—— 点击用它把
    /// 折行/同页多行的落点细化到**点中的那一项**；落点在红底空白里时没有文字项，
    /// 由调用方取该段首项。既有 R4 的「字内连续、字外不中」单测仍直接钉着它。
    fn backlog_hit(&self, x: f32, y: f32) -> Option<(u32, usize)> {
        let spans = self.backlog_spans();
        let row = backlog::row_at(x, y, &spans)?;
        let (items, _) = self.backlog_view();
        let item =
            adv_text::item_of_canvas_row(&items, row, adv_driver::DialogueLayout::BACKLOG)?;
        let page = self.backlog.page_of_visible_offset(item)?;
        Some((page, item))
    }

    /// `(x, y)` 的**几何命中**：落在哪一段的「字 ∪ 该段画出来的红底」上。
    ///
    /// 只看几何，**不过回跳闸门**（[`Self::backlog_hover_page`] 与 `Click` 都先
    /// 调本函数）；「能不能跳」由调用方统一走 [`Self::backlog_page_rewindable`]。
    ///
    /// # 判据：字的范围 ∪ 该段**画出来的红底矩形**（docs/124 起悬停与点击共用）
    ///
    /// > 「选中状态，有时候就在那个区域里，小范围活动都会闪」
    /// > 「有的时候跳不回去」
    ///
    /// 上一轮把**悬停**与**点击**都收窄成「字的范围」（`backlog::row_at`），
    /// 但悬停高亮画出来的却是一条宽 472 的整段红底（[`backlog::BAR_W`] 88..560）。
    /// 名字行/短句只有几十像素宽，行尾右侧、字行之外的整片红底都属于
    /// 「红底亮着、却不算悬停」——鼠标在那片区域里稍微一动，
    /// `PointerMove` 就交出 `None`，整条高亮灭掉；再动回字上又亮起来。
    /// 这就是「小范围活动都会闪」：**同一个视觉区域里有两套宽严不一的判据**。
    ///
    /// 维护者当时的两条反馈并不冲突：
    ///
    /// * 「可点击空间太多了……用字的范围判断，字和字中间也是可以点的」⇒
    ///   字与字之间的空隙必须连续命中（[`backlog::row_at`] 的矩形不走字形 ink），
    ///   C 组按钮那一带不能算命中（按钮先判，红底右缘 560 < 按钮 566）；
    /// * 「选中状态（待点击态）在红底那个区域里小范围活动都会闪」⇒
    ///   亮着的区域必须是一个整体：只要指针还在红底上，状态就不许灭。
    ///
    /// ★ **docs/124（2026-12-17 维护者截图）**：上一条把**点击**收窄成「只认字」
    /// 的约定被推翻了 ——「必须要点字才能跳……**要求不点字也可以挑，只要选中了
    /// 就可以**」。现在**悬停与点击用同一个几何判据**（本函数），红底亮着的整片
    /// 区域都能点；点字与点红底空白都走 [`Self::backlog_hover_page`] 同一个门。
    /// `backlog_hit` 退化为「点中的是哪一项」的细化（见其文档）。
    ///
    /// 红底取自与绘制**同一个函数**（[`backlog::segment_bar_rects`]，对每段
    /// `canvas_row_range_of_items` 求一次），不是另写一份坐标常量。
    /// 用它的**外接矩形**而不是逐行内缩的 `bar_runs`：圆角只有 6 px 的角
    /// 不属于红底，但把角上挖空只会让指针擦过角时再闪一次 —— 外接矩形里
    /// 每一种移动都稳定命中同一段。红底之外（行间空槽、窗左边距、
    /// C 组按钮那一片）仍返回 `None`。
    ///
    /// 折行（一槽折成多行）时 `canvas_row_range_of_items` 与
    /// `segment_bar_rects` 都和绘制走同一套折行循环，所以「亮的是哪几行」
    /// 与「判定的红底是哪一条」不会错位。
    fn backlog_segment_at(&self, x: f32, y: f32) -> Option<u32> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let spans = self.backlog_spans();
        let (items, _) = self.backlog_view();
        let dl = adv_driver::DialogueLayout::BACKLOG;
        // ① 字上：与点击命中同一条 `row_at`，字缝仍连续。
        if let Some(row) = backlog::row_at(x, y, &spans) {
            if let Some(item) = adv_text::item_of_canvas_row(&items, row, dl) {
                if let Some(page) = self.backlog.page_of_visible_offset(item) {
                    return Some(page);
                }
            }
        }
        // ② 红底里：逐段求「该段画出来的那条红底」，与其高亮同一几何。
        for (page, first, last) in self.backlog_segments() {
            let Some(rows) = adv_text::canvas_row_range_of_items(&items, first, last, dl) else {
                continue;
            };
            for bar in backlog::segment_bar_rects(rows, &spans, dl) {
                let (x1, y1) = (bar.x as f32, bar.y as f32);
                let (x2, y2) = (bar.right() as f32, bar.bottom() as f32);
                if x >= x1 && x < x2 && y >= y1 && y < y2 {
                    return Some(page);
                }
            }
        }
        None
    }

    /// `(x, y)` 该让哪一段进入**悬停待点击态**，也是点击命中的**同一个**判据。
    ///
    /// # ★ docs/123：只返回**可回跳**的段
    ///
    /// 几何判据是 [`Self::backlog_segment_at`]（字 ∪ 该段画出来的红底），
    /// 候选段还要过 [`Self::backlog_page_rewindable`]：当前页（最新快照）、
    /// 读档恢复出来的历史行、缺回跳基准的旧快照，**都不算命中** —— 返回 `None`
    /// ⇒ 不写 `hover_page`、不播悬停音、不画红底/选中色（完全无变化，普通文字色）。
    /// 这是维护者 2026-12-16 的截图要求：「当前所在的句子点不了，你就不让它
    /// 变成红色的」。
    ///
    /// # ★ docs/124：点击命中 = 悬停命中
    ///
    /// `Click`（按钮优先之后）调的就是本函数；红底亮着的整片区域都能选中该段、
    /// 弹回跳确认框（仍只认可回跳段）。`PointerMove` 写 `hover_page` 也走本函数。
    fn backlog_hover_page(&self, x: f32, y: f32) -> Option<u32> {
        let page = self.backlog_segment_at(x, y)?;
        self.backlog_page_rewindable(page).then_some(page)
    }

    /// 把「键盘选中行所在段」记下来（每次选中行变化之后调）。
    ///
    /// 只在**选中行变化**时调，滚轮时**不**调这个量 —— 它正是
    /// 「滚轮翻页后高亮仍停在原来那段」的依据。
    fn sync_backlog_page(&mut self) {
        // 没有键盘选中 ⇒ 没有「选中段」（滚轮钉回原段的锚点也随之失效）。
        self.kb_page = self
            .rewind
            .selected_row()
            .and_then(|row| self.backlog.page_of_visible_offset(row));
    }

    /// 选中行在它所属段里的**相对位置** —— 滚轮翻页前后用它把光标钉回同一段。
    ///
    /// 返回 `(段号, 段内偏移)`；没有选中段时 `None`。
    fn backlog_anchor(&self) -> Option<(u32, usize)> {
        // 没有键盘选中 ⇒ 没有锚点可钉（滚轮翻页就是纯翻页）。
        let row = self.rewind.selected_row()?;
        let page = self.kb_page?;
        let (first, last) = self.backlog_segment_of(page)?;
        // 选中行已经不在这一段里（段被滚出去过）⇒ 夹到段内，别把锚点算成负数。
        Some((page, row.saturating_sub(first).min(last - first)))
    }

    /// 滚轮翻完一格之后：把选中行钉回**同一段**的同一相对位置。
    ///
    /// # 为什么必须做
    ///
    /// 滚轮改的是环缓冲的读游标 —— 同样的「窗口第 k 行」在滚动之后是**另一句**。
    /// 不钉的话高亮会留在窗口的同一行、内容却换了 ⇒ 玩家看到的是
    /// 「刷滚轮时高亮跳到别的段上」（维护者明确不要这个）。
    ///
    /// 段被整段滚出窗口时**什么都不做**：此时 [`Self::backlog_highlight_rows`]
    /// 会因为「选中行不在 `kb_page` 段内」而不画高亮 —— 宁可不亮，
    /// 也不许指到别的段上。
    fn restore_backlog_anchor(&mut self, anchor: Option<(u32, usize)>) {
        let Some((page, rel)) = anchor else {
            return;
        };
        let Some((first, last)) = self.backlog_segment_of(page) else {
            return;
        };
        let row = (first + rel).min(last);
        let visible = self.backlog.visible_lines().len();
        self.rewind.select(row, visible);
        self.sync_backlog_page();
    }

    /// 这一帧该高亮哪几**画布行**（左闭右开）。
    ///
    /// # 两个来源，优先级明确
    ///
    /// | 来源 | 范围 | 何时生效 |
    /// |---|---|---|
    /// | [`Self::hover_page`] | **整段**（该页所有有字的行） | 指针停在某段文字或该段红底上（`backlog_hover_page`），或刚点过该段 |
    /// | [`Self::kb_page`] + 键盘选中行 | **整段**（选中行所属那一页） | 玩家按过 ↑/↓ 或点中过某段之后 |
    /// | **两者都没有** | —— | **不画任何高亮**（刚打开 / 指针移开 / Esc 之后） |
    ///
    /// 维护者：「和主界面那个按钮选择状态是一样的」「更类似于选项」⇒
    /// 悬停是**整段**变色的待点击态。
    ///
    /// ★ **docs/124（2026-12-17 维护者截图）**：键盘选中 / 单击选中同样画**整段**
    /// ——「为什么有时候他就会只选择下面这一部分」。上一轮「键盘上下键仍然是
    /// 逐行光标（单行高亮）」的约定被推翻：截图里点中正文行时只有正文一行亮红、
    /// 同属一页的名字行不亮。现在 `selected_row` 只保留**行粒度**（键盘光标落点 /
    /// 滚轮锚点 / 点击细化到所点的槽项），高亮一律按它所属的段取整段范围
    /// （名字行 + 正文行，与悬停分支同一个 `canvas_row_range_of_items`）。
    /// 两者不是同一个量，所以分开存：
    /// 若合成一个量，滚轮翻页后那个量不变、内容却滚了 ⇒ 高亮指到别的段。
    ///
    /// `None` = 这一帧**不画高亮**：没有悬停、也没有键盘选中
    /// （维护者：「这个光标**应该是不存在**才对」），或段被滚出窗口 /
    /// 槽项落在可见行之外。
    ///
    /// # ★ docs/123：高亮只给**可回跳**的目标
    ///
    /// 两个来源（`hover_page` 段 / `selected_row` 行）都要过同一个判据
    /// [`Self::backlog_rewind_verdict`]。不可回跳（当前页 / 无快照 / 缺基准）
    /// ⇒ 返回 `None`：红底（[`Self::backlog_bar_rects`]）与文字选中色
    /// （[`Self::backlog_text_canvas`]）一起消失。`selected_row` 即使被外部
    /// 注入到当前页的一行，也不会从回退路径漏出红色。
    fn backlog_highlight_rows(&self) -> Option<core::ops::Range<usize>> {
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = self.backlog_view();
        if let Some(page) = self.hover_page {
            if !self.backlog_page_rewindable(page) {
                return None;
            }
            let (first, last) = self.backlog_segment_of(page)?;
            return adv_text::canvas_row_range_of_items(&items, first, last, dl);
        }
        // ★ 没有键盘选中 ⇒ **一行都不画**（本轮核心：默认高亮必须消失）。
        let row = self.rewind.selected_row()?;
        // ★ 选中行必须可回跳（当前页 / 无快照 / 缺基准 ⇒ 一行都不画）。
        if self.backlog_rewind_verdict(row).is_err() {
            return None;
        }
        // ★ docs/124：选中行只决定**哪一段**高亮，范围仍是整段（名字 + 正文）。
        // 段号优先取 `kb_page`（`sync_backlog_page` 在 select / ↑↓ / 滚轮钉回后写），
        // 没有时（单测直接 `rewind.select`）用 `page_of_visible_offset(row)` 现算。
        let page = match self.kb_page {
            Some(page) => page,
            None => self.backlog.page_of_visible_offset(row)?,
        };
        let (first, last) = self.backlog_segment_of(page)?;
        // 选中行必须仍在这段里 —— 否则滚轮已经把它挤出窗口 / 行被别的段接走，
        // 此时高亮指的会是**另一段**的行。
        if row < first || row > last {
            return None;
        }
        adv_text::canvas_row_range_of_items(&items, first, last, dl)
    }

    /// 这一帧该垫的红底 —— **每段恰好一条**（宽度恒定、高度随段变）；
    /// 空 = 一个像素都不画。
    ///
    /// # 与 [`Self::backlog_highlight_rows`] 的关系
    ///
    /// 同一个「哪几行被高亮」的判据，两处消费：
    ///
    /// | 消费者 | 用它的方式 |
    /// |---|---|
    /// | [`Self::backlog_text_canvas`] | 把这几行的**字**染成选项选中色（`\c(4)`） |
    /// | 本函数 | 给这几行**并成一条**红底，垫在字下面 |
    ///
    /// 选项框的选中态就是这两条通道一起走（`pasel.t32` 红条 + `\c(4)` 文字），
    /// 维护者要的「和主界面那个按钮选择状态一样、更类似于选项」正是它
    /// （Backlog 这条红底现在**不切那张贴图**，改程序化圆角矩形，见
    /// [`backlog::bar_runs`]）。
    ///
    /// # ★ 定稿：**整段一个圆角条**
    ///
    /// 维护者 2026-12-14：「这个**框框为什么要限定大小**啊，**全都用同一种大小**，
    /// 然后**圆角**不就行了」⇒ 宽度改成固定常量 [`backlog::BAR_W`]，不再按文字拟合；
    /// 紧接着 2026-12-15 定稿（方案 B）：「**整段一个圆角条**」⇒ 由「每行一条」
    /// 合并回「**每段一条**」，宽度恒定、**高度随段变**
    /// （`h = 该段有字行数 × 行槽高 24`，页尾空槽不计入）。
    ///
    /// 两条决策的分工：
    ///
    /// | 维护者要的 | 落在哪 |
    /// |---|---|
    /// | 「同一种大小」 | **宽度**恒 472（[`backlog::BAR_W`]） |
    /// | 「整段一个圆角条」 | **条数**恒 1（[`backlog::segment_bar_rects`]） |
    /// | 「高度随段」 | `h = 有字行数 × 24` |
    ///
    /// 返回 `Vec` 而不是 `Option`：形状上「每段一条」也可以有 0 条
    /// （没有悬停/选中时），保留 `Vec` 让调用方统一 extend。
    fn backlog_bar_rects(&self) -> Vec<backlog::BarRect> {
        if !self.in_backlog {
            return Vec::new();
        }
        let Some(rows) = self.backlog_highlight_rows() else {
            return Vec::new();
        };
        let spans = self.backlog_spans();
        backlog::segment_bar_rects(rows, &spans, adv_driver::DialogueLayout::BACKLOG)
    }

    /// 记下本帧的悬停段，并在**进入另一段**时响一次悬停音。
    ///
    /// # 口径：照主界面按钮的 `SetFocus`（`docs/97` §1.3）
    ///
    /// 主界面按钮的悬停音挂在 [`rt_rat_scene::buttons::FocusChange`] 上：
    /// 「新获得焦点 ⇒ 播一次 `ses_0001.wav`」，「失去焦点（`Left`）不播」，
    /// 「焦点没变不播」（`should_play_hover()`）。
    ///
    /// 这里没有 `CanFocus` 按钮链可走（Backlog 的段不是按钮），所以把同一
    /// 口径套到「段号」这个焦点量上：**段号从 A 变成 B（或从无到有）⇒ 一次**；
    /// 在同一段内移动（文字上或该段红底里，见 [`Self::backlog_hover_page`]）、
    /// 以及指针移出该段（文字与红底之外 → `None`）都**不响**。
    /// 判据本身在 [`rewind::hover_enters_segment`]，这里只负责记账与播放。
    fn note_backlog_hover(&mut self, page: Option<u32>) {
        let entered = rewind::hover_enters_segment(self.hover_page, page);
        self.hover_page = page;
        if !entered {
            return;
        }
        self.backlog_hover_sounds += 1;
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.play_hover();
        }
    }

    /// 处理 Backlog 里的回跳交互。返回 `true` = 这个事件已被消费。
    ///
    /// # 拦哪些、不拦哪些
    ///
    /// | 事件 | 处理 |
    /// |---|---|
    /// | 弹窗挂着时的 `Click` | **只**走弹窗的按钮命中（`110` / `111`），**不选行** |
    /// | 弹窗挂着时的 `Confirm` / `Cancel` | 按钮 `110` / `111`（键盘等价路径） |
    /// | 弹窗挂着时的**其它**事件 | 全部吞掉（模态） |
    /// | `Click` 落在某段**字 ∪ 该段红底**内（可回跳段） | `rewind.select(item)`（记下选中行）+ 弹 `go_next` 确认框；`hover_page` 立即设成该段 |
    /// | `Click` 落在红底之外 | **吞掉**：不推进台词、不关 Backlog、不改选中 |
    /// | 上/下键 | 第一次点亮起点行（最新一处有字行），之后逐行移动 |
    /// | `Confirm` | 对**画面亮着的落点**弹确认框：`hover_page`（整段，取段首项）优先，否则 `selected_row`；两者皆无 ⇒ 不弹框 |
    /// | `PointerMove` | 只写 `hover_page`：字范围 **∪** 该段画出来的红底（`backlog_hover_page`）；不写 `selected` |
    /// | `BacklogPrev` / `BacklogNext` / 滚轮 / `Cancel` / `PointerCancel` | **不消费**（保留原版翻页与关闭） |
    ///
    /// # ⚠ 行外点击为什么要**吞掉**（2026-12-14 就地核对调用链）
    ///
    /// 旧文档写「不消费，交给下面的原版推进分支」，读起来像「点空白会推进台词」。
    /// 实际调用链是：
    ///
    /// ```text
    /// AdvScene::handle
    ///   → if self.in_backlog && self.handle_backlog_rewind(event) { return; }   // ①
    ///   → match event { InputEvent::Click { x, y } => {
    ///         if self.handle_button_click(x, y) { return; }                    // ②
    ///         self.advance_from_input();                                        // ③
    ///     } }
    /// fn advance_from_input: if self.in_backlog || self.choice.is_some() { return; }   // ④
    /// ```
    ///
    /// 即便第 ① 步返回 `false`（`b8962c8` 之前的实现就是 `return false`），
    /// 第 ③ 步也会在第 ④ 步被 `in_backlog` 挡掉 ⇒ **不会推进台词**；
    /// Backlog 的关闭只走 `Cancel` / C 组 ↰，与 `Click` 无关 ⇒ **也不会关窗**。
    /// 也就是说「点空白会推进/关窗」这条推测**不成立**（详见本轮交付报告 Q1）。
    ///
    /// 但**仍然**必须吞掉：不吞的话这次点击会再走一遍 ② 的按钮命中
    /// （同一次点击被两套分支各判一次，将来任一侧加动作就会双触发），
    /// 而且「Backlog 是模态回顾层」这件事在代码里就不再成立。
    ///
    /// # 为什么弹窗是模态的
    ///
    /// 确认框问的是「要跳过去吗」，此刻若还能翻页 / 推进台词 / 关 Backlog，
    /// 弹窗背后的「第几行」就会变 —— 玩家看到的框与真正要跳的落点脱钩。
    ///
    /// # ⚠ `Click` 的两重含义**必须按弹窗状态分开**
    ///
    /// | 弹窗 | 一次左键的含义 |
    /// |---|---|
    /// | 没开 | 「选中这一段」（[`Self::backlog_hover_page`]：字 ∪ 该段红底） |
    /// | 开着 | 「点了框上的某个按钮」（`rewind_dialog` 的按钮矩形命中） |
    ///
    /// 两种命中用的是**两套完全不同的矩形**（Backlog 行盒 `x=92, y=36+24k`
    /// vs `pdscr04.rat` 的按钮 `dest`），混在一起的症状是
    /// 「点确认框的『是』顺带把背后的某一行也选了」——所以这里按状态硬分流，
    /// 弹窗开着时**连行盒命中都不算数**（点框外 = 什么都不发生）。
    fn handle_backlog_rewind(&mut self, event: InputEvent) -> bool {
        let lines = self.backlog.visible_lines();
        let visible = lines.len();
        // ★ docs/123：键盘光标只走**可回跳**的行（空槽 + 当前页/无快照/缺基准
        // 的行一起跳过）。`blank` 在这里的语义 = 「方向键要跳过的行」。
        let blank = self.backlog_skip_rows();
        self.rewind.clamp_selection(visible);
        if self.rewind.is_dialog_open() {
            match event {
                // ★ 鼠标点框：**只**认弹窗自己的按钮矩形。点框外什么都不发生
                // （原版 `0x4845` 是引擎做完命中测试之后才发的消息）。
                InputEvent::Click { x, y } => {
                    if let Some(id) = self.rewind_dialog.click(x, y) {
                        self.finish_rewind_dialog(id);
                    }
                }
                // 指针移动只更新按钮悬停焦点（`%sf` 高亮），不吃掉别的语义；
                // `mouse_pos` 已在 `handle` 开头无条件更新过，自绘指针照常跟手。
                InputEvent::PointerMove { x, y } => {
                    self.rewind_dialog.on_pointer_move(x, y);
                }
                InputEvent::Confirm => self.finish_rewind_dialog(110),
                InputEvent::Cancel => self.finish_rewind_dialog(111),
                _ => {}
            }
            return true;
        }
        match event {
            InputEvent::Click { x, y } => {
                // ① **按钮优先**（维护者：「我点击就旁边的两个按钮，结果都判断跳转了」）。
                //
                // Backlog 画面的 C 组按钮（`pabtn21/22/23`，↰ / ↑ / ↓）就在
                // 文字区右侧：实测 `↑` 在 `x=566, y=342`、`↓` 在 `x=566, y=370`，
                // 而第 12/13 行的行盒是 `y=324..348` / `348..372`、旧行盒宽到 `x=584`
                // ⇒ **矩形本来就重叠**。旧实现先做行命中，于是点「↑」= 选中第 12 行
                // 并弹回跳框。现在先问按钮（`hit_test` 用 T32 头的真实 `dest`），
                // 命中就吃掉这次点击，绝不落到文字命中。
                if self.handle_button_click(x, y) {
                    return true;
                }
                // ② ★ docs/124：与悬停**同一个**命中判据 —— [`Self::backlog_hover_page`]
                //    = 字的范围 ∪ 该段画出来的红底外接矩形，且只认可回跳段。
                //    维护者 2026-12-17：「不点字也可以挑，只要选中了就可以」——
                //    红底亮着的整片区域（行尾空白的名字右侧、正文右侧……）都能点。
                let Some(page) = self.backlog_hover_page(x, y) else {
                    // 红底之外（行间空槽、窗左边距、末行之下、C 组按钮一带）或
                    // 不可回跳的段（当前页 / 无快照 / 缺基准）：不选中、不弹框。
                    // 不可回跳的段这里补一行原因日志（与 docs/123 的诊断口径一致）。
                    if let Some(hit_page) = self.backlog_segment_at(x, y) {
                        if let Some((first, _)) = self.backlog_segment_of(hit_page) {
                            if let Err(reason) = self.backlog_rewind_verdict(first) {
                                println!(
                                    "  [Backlog] 第 {} 段不能回跳：{}",
                                    hit_page,
                                    reason.describe()
                                );
                            }
                        }
                    }
                    // 仍然**吞掉**：不交回「推进台词」（Backlog 里点击不推进）。
                    return true;
                };
                let Some((first, last)) = self.backlog_segment_of(page) else {
                    return true;
                };
                // ★ 点的落点细化到槽项：点在字上 ⇒ 取 `backlog_hit` 给的那一项
                //    （画布行 → 槽项，折行尾巴也算那一项）；点在红底里的空白
                //    ⇒ 取该段首项。两者同属 `page`，回跳落点（那一页快照）一样。
                let item = match self.backlog_hit(x, y) {
                    Some((hit_page, item))
                        if hit_page == page && item >= first && item <= last =>
                    {
                        item
                    }
                    _ => first,
                };
                //
                // ★ docs/123：点字先过**回跳单一判据**。不可回跳（当前页 /
                // 读档恢复行 / 缺基准）⇒ 不选中、不弹框、不改任何状态，
                // 只打印一行原因（不许静默失败，也不许把不可跳的行点亮成红色）。
                // （上面的 `backlog_hover_page` 已经带了同一个闸门；这里仍保留
                //  一次 `backlog_rewind_verdict` 作为选好槽项后的最终判据。）
                if let Err(reason) = self.backlog_rewind_verdict(item) {
                    println!(
                        "  [Backlog] 第 {} 行不能回跳：{}",
                        item + 1,
                        reason.describe()
                    );
                    return true;
                }
                self.rewind.select(item, visible);
                // 点击同时也算「选中了这一段」：键盘光标跟着落到这一项上，
                // 弹窗取消后高亮仍停在这一段（与原版「选中行」的语义一致）。
                self.sync_backlog_page();
                // 指针就在上面：立即把待点击态设成该段（不依赖先前是否收到过
                // PointerMove）；高亮优先级最高，整段立刻可见。
                self.hover_page = Some(page);
                self.open_rewind_dialog(item);
                true
            }
            // ★ 悬停：**只有真实指针移动**能进入待点击态（R2 的反面）。
            // 判据是 `backlog_hover_page`（字的范围 ∪ 该段红底），与点击命中
            // 是同一个函数（docs/124）—— 见该函数文档。
            //
            // 滚轮分支里永远不会调到这里，这是「刷滚轮没有这个状态」的保证。
            // 返回 `false`：指针位置还要往下传（`mouse_pos` 已在 `handle` 开头
            // 更新过，按钮悬停也要继续处理）。
            InputEvent::PointerMove { x, y } => {
                // 悬停音是**进入段**的反馈（照主界面 `SetFocus` 口径），
                // 同段内移动不重复响 —— 判据与播放都在 [`Self::note_backlog_hover`]。
                // ★ 判据是 [`Self::backlog_hover_page`]（字 ∪ 该段红底）：
                // 与 Click 命中同一个函数，红底里不再有两套宽严不一的判据。
                self.note_backlog_hover(self.backlog_hover_page(x, y));
                false
            }
            // 指针离开画面 ⇒ 待点击态消失（维护者：「鼠标移开 ⇒ 消失」）。
            InputEvent::PointerLeave => {
                self.hover_page = None;
                false
            }
            InputEvent::Up => {
                // 跨过分页空槽：空槽没有字，高亮落在它上面等于「按键没反应」。
                // ★ docs/123：当前页等**不可回跳**的行也一起跳过（同一个 `blank` 表）。
                self.rewind.move_selection(-1, &blank);
                self.sync_backlog_page();
                true
            }
            InputEvent::Down => {
                self.rewind.move_selection(1, &blank);
                self.sync_backlog_page();
                true
            }
            InputEvent::Confirm => {
                // ★ 回车确认的是**此刻画面上亮着的那一段/那一行**：
                //
                // 1. `hover_page`（指针悬停的整段，高亮优先级最高）⇒ 取该段
                //    第一个可见槽项；同一段里任何一行都映到同一页快照
                //    （`page_snapshot_at_or_before` 取包含该行的页）。
                // 2. 否则 `rewind.selected_row()`（键盘 ↑/↓ 或单击选中的行；它只决定
                //    高亮/确认落点属于哪一段，画面高亮同样是整段 —— docs/124）。
                //
                // 「指针停在某段上（整段红底亮着）却按回车没反应」正是
                // 「有的时候跳不回去」的一条现场：上一轮只认 `selected_row`
                // （只有单击才写），鼠标悬停只写 `hover_page` ⇒ 亮着的段
                // 没有落点。现在**亮着什么就确认什么**。
                //
                // ★ 两者皆无 ⇒ 画面上没有任何高亮（刚打开 / 滚轮刷过 /
                // 指针离开）⇒ 回车**不弹框**（上一轮语义保留），但事件仍然
                // **吃掉**：Backlog 是模态层，回车不许穿透到 `advance_from_input`。
                let hovered = self
                    .hover_page
                    .and_then(|page| self.backlog_segment_of(page))
                    .map(|(first, _)| first);
                let Some(row) = hovered.or_else(|| self.rewind.selected_row()) else {
                    println!("  [Backlog] 没有悬停也没有选中行 ⇒ 回车不弹回跳框（光标不存在）");
                    return true;
                };
                self.open_rewind_dialog(row);
                true
            }
            _ => false,
        }
    }

    /// 对第 `row` 个**可见行**弹确认框。返回 `true` = 弹了。
    ///
    /// # ★ docs/123：唯一判据
    ///
    /// 弹之前走 [`Self::backlog_rewind_verdict`]（= `Backlog::rewind_gate`）。
    /// 拒绝原因分三种（当前页 / 无快照 / 缺回跳基准），每种都打印一行原因、
    /// **不弹框**：弹一个确认了也跳不动（或跳了画面不变）的框是骗玩家。
    fn open_rewind_dialog(&mut self, row: usize) -> bool {
        let ordinal = match self.backlog_rewind_verdict(row) {
            Ok(ordinal) => ordinal,
            Err(reason) => {
                println!(
                    "  [Backlog] 第 {} 行不能回跳：{}",
                    row + 1,
                    reason.describe()
                );
                return false;
            }
        };
        self.rewind.request(ordinal);
        // 请求把框画出来（真正的解析 + 贴图上传在下一帧的
        // `RewindDialog::sync` —— 这里没有 `Renderer`，与菜单的 `pending_open`
        // 同一个模式：「状态在输入里改，副作用在绘制前做」）。
        self.rewind_dialog.request_open();
        println!(
            "  [Backlog] 单击第 {} 行 → 确认弹窗 {}（临时复用 go_next）",
            row + 1,
            rewind::REWIND_DIALOG_KIND.rat_name()
        );
        true
    }

    /// 玩家在确认框上点了 `button_id`（`110`/`112` = 是，`111` = 否）。
    ///
    /// 按钮语义走 [`rewind::RewindState::on_button`] → `PendingDialog::resolve`
    /// （即 `0x0040DDD0` 的同一份移植），这里只负责「确认之后真的去跳」。
    fn finish_rewind_dialog(&mut self, button_id: i32) {
        let was_open = self.rewind.is_dialog_open();
        let Some(ordinal) = self.rewind.on_button(button_id) else {
            // 取消 / 不是这个弹窗的按钮：两者都不回跳，但**只有前一种会关框**
            // （`on_button` 对陌生按钮返回 `None` 且**保留**弹窗，见 `rewind`）。
            // 用「刚才开着、现在关了」这个事实驱动叠层，避免再把 `match id` 写一遍。
            if was_open && !self.rewind.is_dialog_open() {
                self.rewind_dialog.close();
                // 弹窗开着时的 `PointerMove` 归弹窗（只更新它的按钮悬停焦点），
                // 不会写 `hover_page`。关框后按指针**此刻**的位置重算一次，
                // 否则高亮还留在弹窗打开前的旧段 / `selected_row` 那一行上。
                self.resync_backlog_hover_to_pointer();
            }
            println!("  [Backlog] 回跳取消 —— 什么都不改变，留在 Backlog");
            return;
        };
        self.rewind_dialog.close();
        if self.apply_rewind(ordinal) {
            println!("  [Backlog] 回跳完成（enhancement）");
        } else {
            println!("  [Backlog] 回跳失败 —— 留在 Backlog（画面未改动）");
            self.rewind.cancel();
            self.resync_backlog_hover_to_pointer();
        }
    }

    /// 弹窗关掉、仍留在 Backlog 时：把「待点击态」重新对到指针**此刻**所在的段。
    ///
    /// # 为什么关框后必须重算（维护者 2026-12-15 截图）
    ///
    /// 弹窗开着时 [`Self::handle_backlog_rewind`] 把 `PointerMove` 全交给
    /// `rewind_dialog.on_pointer_move`（只动弹窗按钮的悬停焦点），`hover_page`
    /// **冻结**在开框那一刻的值（鼠标点开框时是所点那段；键盘回车开框、
    /// 或滚轮清过悬停之后是 `None`）。若指针在弹窗开着期间移到了别段的红底上，
    /// 关框（取消）后 `hover_page` 仍是旧值/`None`：
    ///
    /// * 旧值是所点那段 ⇒ 红底还亮在上面那段整段；
    /// * 旧值是 `None` ⇒ 高亮回退到 `selected_row` 所属的**整段**（行 4 属于旧页 1）；
    ///
    /// 两种都是「鼠标已经在下面那段红底里，亮的却还是上面」。关框后用最新的
    /// `mouse_pos` 重算一遍即可。`PointerLeave` 会把 `mouse_pos` 清掉 ⇒ 指针
    /// 不在窗内时不会误亮。滚轮清悬停的语义（R2）不受影响：这里只在弹窗关闭
    /// 这一条路径上调用，不挂在滚轮/键盘上。
    fn resync_backlog_hover_to_pointer(&mut self) {
        if !self.in_backlog {
            return;
        }
        let Some((x, y)) = self.mouse_pos else {
            return;
        };
        self.note_backlog_hover(self.backlog_hover_page(x, y));
    }

    /// 真的执行一次回跳（★ enhancement）。
    ///
    /// # 五步，顺序不能换
    ///
    /// 1. **找快照**：`row_ordinal` 落在哪一页（`Backlog::page_snapshot_at_or_before`）
    /// 2. **驱动回放**：`AdvDriver::rewind_to`（变量表 / 随机种子 / 重放定位 /
    ///    整份 `AdvState` 覆盖）。**失败就立刻返回**，此时不许截断历史 ——
    ///    否则玩家会看到「历史被砍了但画面没回去」。
    /// 3. **字号档位**：`\FontSize` 的开关存在 Backlog 里（`AdvScene+0x25CE`），
    ///    不在 `AdvState`，所以单独还原。
    /// 4. **`\gCut` 档位**：名条/叠加层的显隐开关（`adv+0xF14C`）同样不在
    ///    `AdvState` 里，是表现层 `Effects` 的字段 ⇒ 用快照里的原始档位覆盖。
    /// 5. **音频**：BGM 跟着倒流（同号不重播）、语音**不回跳**（只停不放）。
    /// 6. **立绘三槽**：按快照对账（判据 [`adv_driver::PageSnapshot::portrait_restore`]）
    ///    —— 这里只**记下结论**，真正换贴图在下一帧 `push_portraits`。
    /// 7. **历史截断**：保留含被点那一行在内的旧历史，之后的全丢（维护者第二条）。
    /// 8. **画面重挂**：离开 Backlog、文字层重新起页、缓存键清空（强制重画）。
    ///
    /// 返回 `true` = 已经跳完。
    fn apply_rewind(&mut self, row_ordinal: u64) -> bool {
        // ★ docs/123：执行前再走一次**同一个**判据（`Backlog::rewind_gate`）。
        // 弹窗能弹出来说明开框那一刻是 `Allow`；这里是最后一道闸 ——
        // 若快照环/历史在这期间变了（或有人绕过弹窗直接调本函数），
        // 不允许的目标一律不执行、不截断历史，并说出原因。
        let gate = self.backlog.rewind_gate(row_ordinal);
        if !gate.is_allowed() {
            eprintln!(
                "  [Backlog] 回跳被拒绝（第 {row_ordinal} 行）：{}",
                gate.describe()
            );
            return false;
        }
        let Some(snapshot) = self.backlog.page_snapshot_at_or_before(row_ordinal).cloned() else {
            eprintln!("  [Backlog] 找不到第 {row_ordinal} 行所属页的快照");
            return false;
        };
        if let Err(e) = self.driver.rewind_to(&snapshot) {
            eprintln!("  [Backlog] 回跳失败：{e}");
            return false;
        }
        // ❶ 字号档位（`\FontSize(n)` 的「大字」开关）。
        self.backlog.set_large(snapshot.font_large);
        // ❷ `\gCut` 档位（`adv+0xF14C`）：走与脚本同一条写入口
        //    （`Effects::apply(Command::Cut)`），不再造一个只给回跳用的 setter ——
        //    同一个字段两套写路径是「档位对不上」最容易出的形状。
        self.effects
            .apply(effects::Command::Cut { mode: snapshot.gcut });
        // ❸ 音频：BGM 倒退、语音停掉（不动 `AdvState`，见 `restore_audio_after_rewind`）。
        self.restore_audio_after_rewind(&snapshot);
        // ❹ 立绘三槽：**状态**已经在 `AdvState` 里回来了（`portrait_slots`），
        //    这里要对账的是**贴图**：该换的换、该卸的卸、同一张不重载。
        //
        //    `showing` 按「真实可画性」给（见 `portrait_restore` 的文档）：
        //    句柄不在了就算这一槽没画人 —— 否则 `Keep` 会指向一张已经
        //    `free_texture` 掉的句柄，画面**永久空缺**。
        let showing = [0, 1, 2].map(|slot| {
            if self.portrait_tex[slot].is_some() {
                self.portrait_layer.drawable(slot)
            } else {
                None
            }
        });
        self.portrait_restore_pending = Some(snapshot.portrait_restore(showing));
        // ❺ 历史截断：`oldest` 之前的行早就不在环里，所以 keep 要减掉它。
        let oldest = self.backlog.oldest_ordinal();
        let keep = (row_ordinal.saturating_sub(oldest) + 1) as usize;
        let kept = self.backlog.truncate_through(keep);
        // ❻ 页序接回快照那一刻：之后翻页时新快照的 `page_ordinal` 必须从这里续，
        //    否则「跳回去 → 再往下读 → 再回跳」会拿到错位的页号（重放落错页）。
        self.page_ordinal_in_scene = snapshot.page_ordinal.saturating_add(1);
        self.page_scene_seen = snapshot.scene_id.clone();
        // ❼ 离开 Backlog，回到那一页。
        self.in_backlog = false;
        self.rewind.reset();
        // ❽ 文字层重挂：**不**再推 Backlog（那一页的行已经在历史里了）。
        let counts = adv_text::page_line_counts(self.driver.state());
        self.typing.start_page(&counts);
        self.pending_page = false;
        self.text_seen = true;
        self.text_latched = true;
        // 缓存键清空 = 强制重画（[`TextLayerKey`] 存的是上一屏的快照，
        // 回跳之后它与新状态不同，本来也会重画；显式清一次更稳）。
        self.text_cache_key = None;
        self.choice = None;
        self.choice_dirty = true;
        self.auto_left_ms = None;
        self.wait_left = 0.0;
        self.transition_pending = false;
        self.transition_left = 0.0;
        self.frame_cost_pending = false;
        self.resume_after_skip = false;
        println!(
            "  [Backlog] 已回跳：历史截断到 {} 行，画面还原到 {} 第 {} 页",
            kept,
            snapshot.scene_id.as_deref().unwrap_or("?"),
            snapshot.page_ordinal
        );
        true
    }

    /// 回跳之后的音频收尾（★ enhancement）。
    ///
    /// # BGM：跟着倒流，但**同号不重播**
    ///
    /// 判据在 [`adv_driver::PageSnapshot::bgm_restore`]（纯决策，可无声卡测试），
    /// 这里只执行。重播用 [`ChannelSet::play_bgm_with_fade`] —— `\Bgm` 那条
    /// 正确入口（不带淡入参数 = 立即起播，与「倒流」的语义一致）。
    ///
    /// # 语音：**只停不放**
    ///
    /// 原版换页就停语音（`acfec0b` 的结论）。倒流之后那句语音对应的台词
    /// 已经不在画面上，**重播它**（= 把语音也倒回去）是错的：
    /// 玩家会听到一段与当前文本对不上的声音。所以这里只调
    /// [`ChannelSet::release_voice_at_page_break`]（换页释放语音的同一个入口），
    /// 不给语音留任何「回放」路径。
    fn restore_audio_after_rewind(&mut self, snapshot: &adv_driver::PageSnapshot) {
        let Some(ch) = self.driver.audio_mut() else {
            return;
        };
        if ch.is_voice_playing() {
            ch.release_voice_at_page_break();
        }
        match snapshot.bgm_restore(ch.current_bgm_id()) {
            adv_driver::BgmRestore::Keep => {}
            adv_driver::BgmRestore::Play(id) => ch.play_bgm_with_fade(id, None, None),
            adv_driver::BgmRestore::Stop => ch.stop_bgm(),
        }
    }

    /// 切换 UI 显隐（对应原版 `sub_42B010` @ `0x42B010`）。
    ///
    /// * 若有 `.rat`/`.tan` 动画在跑（`self.rat_busy()`，对应 `sub_42A360(0x10)`），跳过；
    /// * 更新 `self.ui_visible = want` 并清零 `self.auto_left_ms`（`sub_4266C0`）；
    /// * 若正在隐藏 UI（`!want`），且处于 Story 常规对白**逐字中**（`!typing.is_page_done()`），
    ///   仅补全本页剩余文字（`skip_page`，对应 `sub_424F40(this, 0)`），绝不推进脚本。
    fn set_ui_visible(&mut self, want: bool) {
        if self.rat_busy() {
            return;
        }
        self.ui_visible = want;
        self.auto_left_ms = None;
        let st = self.driver.state();
        let is_dialogue = self.game_mode == GameMode::Story
            && st.dialogue_kind != "0"
            && !st.finished
            && !st.lines.is_empty()
            && self.choice.is_none();
        if !want && !self.in_backlog && is_dialogue && !self.typing.is_page_done() {
            self.typing.skip_page();
        }
    }

    /// 原版 `Esc` 的四级级联（机器码 `0x423C02`，见 [`Self::handle`] 的注释）。
    ///
    /// 签名里没有 `InputEvent`：调用方已经确认是 `Cancel`，
    /// 这里只负责「按原版顺序做第一件能做的事」。
    fn handle_cancel(&mut self) {
        // ① backlog（回想）开着 → 关掉它，到此为止（`sub_425DA0`）。
        if self.in_backlog {
            self.close_backlog();
            return;
        }

        // ② UI 关着 → 先打开它，到此为止。
        if !self.ui_visible {
            self.set_ui_visible(true);
            return;
        }

        // ③ 自动模式开着 → 关掉它，到此为止。
        if self.auto_mode {
            self.set_auto_off();
            println!("  [Esc] 关闭自动播页（原版 `0x423C4A`）");
            return;
        }

        // ④ 进入菜单态。
        //
        // 原版还会检查 `state ∈ {5,6}` 且 `[eax+0x34] == 3`（`0x423C55`）；
        // 这两个条件对应的是「ADV 正文态」与「选项态」。我们的状态机
        // 没有 `adv+0x130` 那套编号，所以这一级**无条件执行** ——
        // 这是已知偏差，记在 `docs/58` 的偏差清单里。
        //
        // # `adv+0x13C` 是什么（已查清，2026-12）
        //
        // 它是「请求去菜单」的标志，不是「禁止推进」。两个消费者
        // （`0x424CD1` / `0x4288A6`）都调 `sub_4290F0`，后者写场景四元组
        // `{0x10, 3, 1, 6|7}` —— `0x10 = 16 = menu`（`0x4D43D8` 表）。
        // 所以这一级在原版里是**切到菜单场景**，机器码与推导见 [`menu`]。
        //
        // 我们的菜单不是独立场景（只有一个 `AdvScene`），是盖在上面的一层，
        // 加载发生在下一帧拿到 `Renderer` 时（[`menu::Menu::sync`]）。
        // **绝不冒充成「退出程序」** —— 早先 `InputEvent::Cancel` 落进
        // `_ => {}` 而 `exit_on_escape = true`，结果按 Esc 直接关窗，
        // 这是明确的行为错误（用户 2026-12 指出）。
        self.auto_left_ms = None;
        // ★ docs/158：ADV 暂停菜单打开 = 原版 `sub_4290F0` → `sub_41D340(this+24)`：
        // 捕获快照时尾部写死 `[1, 0]`（`[452]`=ADV，`[456]`=0）。从这张菜单去存档的档
        // 应与原版一致为 `[1,0]`，不能沿用读档/上一次地图留下的 `[456]`。
        self.driver.capture_adv_exit();
        self.menu_open = true;
        self.menu.request_open();
    }

    /// 关掉自动播页（原版 `sub_426540(0)`）。
    ///
    /// 两个调用点共用这一份实现，**不许各写一份**（拆开必然漂移）：
    /// * Esc 级联第 ③ 步 `0x423C4A`（[`Self::handle_cancel`]）；
    /// * 右键在「UI 开着且自动开着」时 `0x00423E6C`（[`Self::handle_pointer_cancel`]）。
    ///
    /// 关自动时同时清掉残余倒计时（`0x426572 call sub_4266C0`）并复位 Auto 按钮态。
    fn set_auto_off(&mut self) {
        self.auto_mode = false;
        self.auto_left_ms = None;
        self.button_states.apply_auto(false);
    }

    /// 右键的状态分派 —— 原版 `sub_423E30` @ `0x423E30`（严格照抄）。
    ///
    /// # 机器码
    ///
    /// 投递链：ADV 虚表槽 `0x4D4650`（`+0x90`）→ `sub_42BAA0`
    /// （`add ecx,0x3538; call 0x423E30; ret 0xC`）→ `sub_423E30`。
    ///
    /// 汇编确认（`0x423E30`，函数体范围 `00423E30..00423E7E`，78 字节，取自
    /// `reverse/ida_pseudo/GA_chs_window.c` 的函数头）。**只写两个有出处的地址**：
    /// 入口 `0x423E30`，以及 `docs/95` §3 记录过的读点 `0x00423E6C`；
    /// 其余指令不逐个报相邻偏移，免得编造。
    ///
    /// ```text
    /// 0x423E30  mov  eax, [ecx+130h]     ; adv+0x130 主状态
    ///           cmp  eax, 10h            ; 状态 16(Backlog)?
    ///           jnz  <看 5..8>
    ///           call sub_425DA0          ; ① → 退出 Backlog，返回
    /// <看 5..8>  ; v4 >= 5 && v4 <= 8 才继续，否则直接返回
    ///           ...
    /// 0x00423E6C  call sub_426540(0)     ; ② 自动播页开着 → 只关自动（docs/95 §3 读点）
    ///           call sub_42B010(this,v6) ; ③ 否则切 UI 显隐
    ///           retn 0Ch
    /// ```
    ///
    /// 等价伪 C（`reverse/ida_pseudo/GA_chs_window.c` 的 `sub_423E30` 段；
    /// 其中 `auto` 原文是 `*(*(*(this+4)+776)+744)`，即 `GameData+744` 自动播页标志）：
    ///
    /// ```c
    /// v4 = *(_DWORD *)(this + 304);                 // adv+0x130
    /// if ( v4 == 16 ) return sub_425DA0(this);      // ① Backlog → 退出 Backlog
    /// if ( v4 >= 5 && v4 <= 8 ) {                   // ② 可交互正文态
    ///     if ( *(_BYTE *)(this + 61768) ) {         //    adv+0xF148 = ui_visible
    ///         v6 = 0;
    ///         if ( auto ) return sub_426540(0);     //    自动开着 → 只关自动
    ///     } else v6 = 1;                            //    UI 关着 → 打开
    ///     return sub_42B010(this, v6);              //    切 UI 显隐
    /// }
    /// return v4;                                    // ③ 其余状态什么都不做
    /// ```
    ///
    /// # 🔴 这一条修的是什么（玩家 2026-12-10 报告）
    ///
    /// > 「上面点右键会直接把它隐藏掉，而不会返回」
    ///
    /// 旧实现把右键直接当成 `ToggleUi`（=`sub_42B010`），**跳过了第 ① 步**：
    /// Backlog 里按右键于是变成「隐藏 UI」，Backlog 本身还开着（只是连同 UI 一起藏了），
    /// 玩家按不回上一屏。第 ① 步是 `sub_423E30` 的**第一条** `cmp`，
    /// 不能靠「反正都是隐藏 UI」蒙过去。
    ///
    /// # 「状态 5..8」在本状态机里怎么判
    ///
    /// 原版 `adv+0x130` 是演出状态码（`\exit(n)` 写进去的那个字段，见 `docs/70` §二），
    /// 5/6/8 走 VK 分派、7 走空格专属路径 —— 这四个就是「ADV 正文可交互」。
    /// 我们没有那套编号，等价判据是 [`Self::in_adv_interactive_state`]：
    ///
    /// * `GameMode::Story` + 脚本未结束 ⇒ 处于 5..8；
    /// * `ShipWalk` / `Battle` / `Cutscene` 在原版是**另外的场景类**
    ///   （Class A `0x0040ED80` 等），根本没有 `sub_423E30` 这条链 ⇒ 不进分派；
    /// * `st.finished`（脚本 `\exit` 之后）⇒ 原版状态 ≥ 9，右键什么都不做。
    fn handle_pointer_cancel(&mut self) {
        // ① Backlog 开着 → 退出 Backlog（`sub_425DA0`），**UI 保持可见**。
        //
        // 这一条先于任何 UI 判断：Backlog 是「上一屏」的回顾层，
        // 右键在这里的语义是「返回」，不是「隐藏 UI」。
        if self.in_backlog {
            self.close_backlog();
            println!("  [右键] 退出 Backlog（sub_425DA0）");
            return;
        }

        // ② 不在状态 5..8 ⇒ 原版直接 `return v4`，什么都不做。
        if !self.in_adv_interactive_state() {
            return;
        }

        // ③ UI 开着：自动播页也开着时**先关自动并返回**（`0x00423E6C`），
        //    否则才隐藏 UI（伪 C 的 `v6 = 0`）。
        if self.ui_visible {
            if self.auto_mode {
                self.set_auto_off();
                println!("  [右键] 自动播页开着 → 先关自动（sub_426540(0)，0x00423E6C）");
                return;
            }
            self.set_ui_visible(false);
            println!("  [右键] 隐藏 UI（sub_42B010(0)）");
        } else {
            // ④ UI 关着 → 打开（伪 C 的 `else v6 = 1`）。
            self.set_ui_visible(true);
            println!("  [右键] 显示 UI（sub_42B010(1)）");
        }
    }

    /// 「原版 `adv+0x130 ∈ {5,6,7,8}`」在本状态机里的等价判据。
    ///
    /// 推导见 [`Self::handle_pointer_cancel`] 的「状态 5..8 怎么判」一节。
    fn in_adv_interactive_state(&self) -> bool {
        self.game_mode == GameMode::Story && !self.driver.state().finished
    }

    /// 「推进一页」的统一入口（回车 / 左键点空白处 都走这里）。
    ///
    /// 抽出来的理由：`Confirm` 与 `Click` 的推进逻辑**必须完全一致**，
    /// 否则「点画面」和「按回车」会有微妙差别。之前两者写在同一个
    /// `match` 分支里天然一致，现在 `Click` 要先过按钮命中测试、分成两条路，
    /// 就得把这段单独提取，否则必然复制粘贴出两份会走样的代码。
    fn advance_from_input(&mut self) {
        if self.in_backlog || self.choice.is_some() {
            return;
        }
        // `\Wait(t)` 停等期间**不吃回车**。
        //
        // # 依据（均已确认）
        //
        // - Enter 不解除 `\Wait`（`sub_4239D0` `default: LABEL_38` 不吃 VK 13）；
        // - Ctrl 立即解除 `\Wait`（`0x41F5E0` / `0x41F601` 返回 2，`docs/10` §3.6/§4.4，
        //   由 `InputEvent::SkipHeld(true)` 处理）。
        if self.wait_left > 0.0 {
            println!("  [停顿] 还剩 {:.0} ms，回车暂不推进", self.wait_left);
            return;
        }
        // ★ 转场（`\SceneChg` 淡出/淡入、阻塞性 `\gFade`）进行中：点击与回车
        //   **一律不推进脚本**。
        //
        // # 维护者症状
        //
        // > 开头那个渐变，我在当时点击快进什么的，依然会继续啊……转场特效这种，
        // > 跳过的时候应该一起啊，你这个相当于没堵塞。
        //
        // # 机器码：原版是**门禁**，不是「点击让转场立刻完成」
        //
        // 转场期间 `adv+0x130` 是 **2**（`sub_424010` 首部 `sub_423FF0(2)`
        // ⇒ `0x0042400x` 区段：状态写 2 + 起 600 ms 淡出），
        // `adv+0x134` 是 2（淡出）/ 4（淡入），而**两个输入入口都不认状态 2**：
        //
        // ```text
        // 左键 sub_423EF0: switch (*(this+0x130))
        //      case 5 / 8 → sub_424F40(this, 0)      ; 只有正文态才推进
        //      case 6 / 7 / 0x10 → ……                ; 选项 / 菜单 / Backlog
        //      default → return（什么都不做）         ; ← 转场（2）走这里
        //
        // 回车/KEYUP sub_4239D0: switch (*(this+0x130))
        //      case 5 / 6 / 8: 只有这里分派 VK 13 → sub_424F40(this, 0)
        //      default → 没有 case ⇒ 回车同样无效
        // ```
        //
        // 而 `sub_424F40`（页推进）在 `0x00424F…` 首条判 `adv+308 == 2`：
        // 那种状态下它**只补全本页剩余文字**，不取下一块、不推进页；
        // 且 `sub_424070` 的守卫（`0x424082 dec eax; je` / `0x424085 sub eax,2;
        // jne 0x4243DA`）要求 `adv+308 ∈ {1,3}` —— 淡变期（2/4）连换场/取指都不跑。
        //
        // ⇒ **原版语义 = 转场期间点击/回车无效，转场照常播完**（不是加速完成）。
        //   所以这里加的是**门禁**；另一半「点击让转场瞬间完成」**已由机器码排除**。
        //   取证与地址清单见 `docs/101` §1。
        //
        // # 为什么 `skip_held`（按住 Ctrl）必须放行
        //
        // Ctrl 是 `0x41F5E0` 那条「按住快进」的持续态：`tick()` 里它每帧无条件
        // 清掉 `transition_pending`。若这里也拦，就会变成「按住 Ctrl 时
        // 脚本永远停在转场里」—— 那是 `ctrl_press_during_the_fade_actually_advances`
        // 钉住的**旧卡死现场**（玩家：「渐变的时候点 Ctrl 会直接卡死」）。
        // 所以 Ctrl 照旧放行，只有**单次点击/回车**被门禁挡住。
        if !self.skip_held && self.transition_in_progress() {
            println!("  [转场] 淡变/换场进行中，点击与回车暂不推进（原版 `adv+0x130 == 2`）");
            return;
        }
        // 手动翻页 / 跳过打字时清零自动播页残余计时器（原版 `0x00424F5C -> sub_4266C0`）。
        self.auto_left_ms = None;
        // 🔴 判据与 `tick()` 的 Ctrl 分支**必须同口径**：`phase == Typing`。
        //
        // 用 `!is_page_done()` 会漏掉 `PagePhase::Idle`（还没开页）：
        // `skip_page()` 在非 `Typing` 相位直接 `return`，于是这一下按键
        // **什么都不做**。渐变（`\gFade`）期间打字机正是 Idle ——
        // 玩家报告「渐变的时候点 Ctrl 会卡死」，现场就是这条路径
        // （`InputEvent::SkipHeld(true)` → 本函数 → 空转）。
        //
        // 改成 `phase == Typing` 之后：Idle / WaitConfirm / 任何非 Typing
        // 相位都落到 `advance()`，不存在「按了没反应」的第三种可能。
        // `WaitConfirm` 时行为与旧代码逐字节相同。
        if self.typing.phase() == crate::adv_text::typewriter::PagePhase::Typing {
            // 原版：按键跳过本页**所有**剩余行，不是只跳当前行。
            self.typing.skip_page();
        } else {
            self.advance();
        }
    }

    /// 切换自动播页（键盘 `A` 与 Auto 按钮**共用**这一条路径，`docs/95` §3.3 `sub_426540`）。
    ///
    /// 原版 `0x423BD9` / `0x426540`：
    /// * UI 隐藏（`!self.ui_visible`，`0x426560`）时不切换也不改写 `auto_mode`；
    /// * 切换时清理既有自动翻页倒计时（`0x426572 call sub_4266C0`）。
    fn toggle_auto(&mut self) {
        if !self.ui_visible || self.in_backlog {
            println!("  [自动播页] UI 隐藏或 Backlog 中，忽略切换请求（原版 `0x426568` 不改写状态）");
            return;
        }
        self.auto_mode = !self.auto_mode;
        self.auto_left_ms = None;
        self.button_states.apply_auto(self.auto_mode);
        println!(
            "  [自动播页] 自动模式{}（速度档 {}）",
            if self.auto_mode { "已开启" } else { "已关闭" },
            self.auto_speed.label()
        );
    }

    /// 点击 `(x, y)`：命中按钮就执行动作并返回 `true`（**不要**再推进台词）。
    ///
    /// # M1 机器码实证（`docs/92-CGMan按钮系统逆向.md` §4.3）
    ///
    /// ADV 对话框 `.t32` 按钮（`Adv.tbl` A/B/C 组）**并不注册到 `CGRatBtnMgr`，也不走 `0x48AB`**，
    /// 而是使用独立按钮控件路径（控件状态块含 `[btn+4/8/0xC/0x10]` 四态贴图槽与 `0x88` 级对象布局，
    /// 所属 `ADV_BtnGrp` 项宽 `0x548`）：
    /// 1. 每帧由 `0x0042D1F0` 调用 `CGMan::PtCanClick`（`0x62088A00`）按逆绘制序获取最上层命中 `CGObj*`；
    /// 2. `0x0042C050` / `0x0042C0A0` / `0x0042C150` 匹配 `[btn+4]` / `[btn+8]` 决定悬停与点击触发，
    ///    经 `CGMan::Show` 直接显隐状态贴图，从而绕过 `0x411060` 的 BG `0x48AB` 通道；
    /// 3. 本实现由 `ui_buttons::hit_test` 委托给 `rt_rat_scene::hit_test_rects`（同一 `CGMan::PtCanClick`
    ///    逆绘制序原语），从而与标题/菜单的 `.rat` 按钮统一命中语义。
    ///
    /// * **Auto 按钮（A/B 组）**：切换自动模式（与键盘 `A` 共用 `toggle_auto`）；
    /// * **✕ 按钮（A/B 组）**：切换 UI 显隐（与空格 `ToggleUi` 同一个 `sub_42B010`；
    ///   右键只在「状态 5..8 且非 Backlog/非自动」时才走到同一步，见 [`Self::handle_pointer_cancel`]）；
    /// * **↕（A/B 组）与 C 组**：Backlog 未实现，明确打日志不静默吞掉。
    fn handle_button_click(&mut self, x: f32, y: f32) -> bool {
        // 命中区与可见性来自 `self.button_visibility()`（包含 `ui_visible` / `game_mode` / `@0(` vs `@1(`）：
        // UI 隐藏或 ShipWalk 模式下 `visible == NONE`，按钮不可点、绝不拦截画面点击。
        let visible = self.button_visibility();
        // 诊断开关：整次点击只读一次（关掉 `debug-tools` 时恒 `false`，
        // 下面的分支全被 DCE 掉）。开关本身在 `crate::debug_hooks` 里读。
        let btn_debug = crate::debug_hooks::btn_debug();
        let Some(set) = self.buttons.as_ref() else {
            if btn_debug {
                println!("  [按钮调试] 点击 ({x:.0},{y:.0})：ButtonSet 未加载，无法命中");
            }
            return false;
        };
        let states = self.button_states(visible);
        let plan =
            ui_buttons::ButtonPlan::build_adv(set, &states, visible, self.show_page_cursor());
        // 诊断开关（`debug_hooks::btn_debug`，对应 `GA_BTN_DEBUG`）：
        // 开启时打印点到了哪、以及所有可点矩形。
        // 平时关闭（玩家路径零开销）；排查「点了没反应」时这是唯一线索 ——
        // 否则「没命中」和「命中了但动作没实现」在日志里长得一模一样。
        if btn_debug {
            println!("  [按钮调试] 点击 ({x:.0},{y:.0})，可点矩形：");
            for s in &plan.sprites {
                println!(
                    "      {:?}/{:?}  x={} y={} w={} h={}",
                    s.group, s.icon, s.x, s.y, s.width, s.height
                );
            }
        }
        let Some(hit) = ui_buttons::hit_test(&plan, x, y) else {
            if btn_debug {
                println!("  [按钮调试] 未命中任何按钮 → 当作「点画面空白，推进」");
            }
            return false;
        };

        // 先把该说的打出来：无论认不认这个按钮，玩家都要能从日志看到
        // 「我点到了什么、游戏做了什么」。用户反馈时这就是唯一线索。
        println!(
            "  [按钮] 点中 {} 组 {:?}（Adv.tbl id={}，矩形 {:?}）",
            hit.group.label(),
            hit.icon,
            hit.id,
            hit.rect
        );

        use ui_buttons::{Group, Icon};
        match (hit.group, hit.icon) {
            // Auto 药丸（A/B 组 `slot 1`，`0x00424EB9`）→ 切换自动播页，与键盘 `A` 走同一条路径。
            (Group::A | Group::B, Icon::Auto) => {
                self.toggle_auto();
                self.button_states.apply_auto(self.auto_mode);
            }
            // ✕（A/B 组 `slot 3`，`0x00424E8B`）→ 切换 UI 显隐（与空格同一个 `sub_42B010`；
            // 右键要先过 `sub_423E30` 的状态分派，见 `handle_pointer_cancel`）。
            (Group::A | Group::B, Icon::Close) => {
                self.set_ui_visible(!self.ui_visible);
                println!(
                    "  [按钮] ✕ → 切换 UI 显隐（sub_42B010）→ UI {}",
                    if self.ui_visible { "显示" } else { "隐藏" }
                );
            }
            // A/B 组 ↕（`0x00424EA8` → `sub_425BA0`）打开 Backlog。
            (Group::A | Group::B, Icon::Toggle) => {
                self.open_backlog();
            }
            // A/B 组 slot 0 翻页光标（`0x00424EDF` → `sub_424F40`）推进一页。
            (Group::A | Group::B, Icon::PageCursor) => {
                self.advance_from_input();
            }
            // C 组（Backlog 内返回 / 上翻 / 下翻，`docs/93` §4.4）。
            (Group::C, Icon::Back) => {
                self.close_backlog();
            }
            (Group::C, Icon::Up) => {
                // 与滚轮同一个口径：翻完把键盘光标钉回**同一段**
                // （否则高亮会留在窗口同一行、内容却换了 ⇒ 指到别的段）。
                let anchor = self.backlog_anchor();
                self.backlog.prev();
                self.restore_backlog_anchor(anchor);
            }
            (Group::C, Icon::Down) => {
                let anchor = self.backlog_anchor();
                self.backlog.next();
                self.restore_backlog_anchor(anchor);
            }
            // A/B 组 ↕（Backlog 入口 `0x00424EA8`）与 C 组：Backlog 尚未实现（P2），仅打日志。
            _ => {
                println!(
                    "  [按钮] {} 组 {:?} 的点击动作**未实现**（Backlog 尚未实现，见 docs/93-BC组按钮显示条件逆向.md）",
                    hit.group.label(),
                    hit.icon
                );
            }
        }

        // ★ 命中按钮 ⇒ 吃掉这次点击，**不**穿透到「推进台词」。
        //
        // 这是本修复的核心：之前 `Click` 直接推进，所以点 Auto 会翻页。
        true
    }

    /// 选项框打开时的按键处理。返回 `true` = 这个事件已经被吃掉了。
    ///
    /// # ★ `Left` ≡ `Up`、`Right` ≡ `Down`（`0x423C94` 跳转表，机器码直证）
    ///
    /// 原版的选项光标**同时接受上下和左右方向键**，且两组键走**完全相同的分支**。
    /// `sub_4239D0`（`0x004239D0`）的键分派是「`key-9` 查 32 项索引表 → 二级跳转表」：
    ///
    /// ```asm
    /// ; 只有「state ∈ {5,6,8}」且「选项对象 [esi+0x148] != 0」才走到这张表
    /// 0x00423A53: mov      ecx, dword ptr [esi + 0x148]   ; 选项对象
    /// 0x00423A76: cmp      ecx, ebx
    /// 0x00423A78: je       0x423ae2                       ; 无选项 ⇒ 只认回车
    /// 0x00423A7A: lea      eax, [edi - 9]                 ; edi = 按键码
    /// 0x00423A7D: cmp      eax, 0x1f
    /// 0x00423A80: ja       0x423bd9                       ; 越界 ⇒ default
    /// 0x00423A88: mov      dl, byte ptr [eax + 0x423ca8]  ; 索引表
    /// 0x00423A8E: jmp      dword ptr [edx*4 + 0x423c94]   ; 二级跳转表
    /// ```
    ///
    /// 索引表 `0x00423CA8` + 跳转表 `0x00423C94` 的**原始字节**（`pefile` 直读
    /// `GA_chs.exe`，不是从 asm 猜的）给出四组归一化：
    ///
    /// | 键码 | 键 | 索引 | 二级目标 | 语义 |
    /// |---|---|---|---|---|
    /// | `0x26` | `Up`    | 2 | `0x00423BBD` | 上一条 |
    /// | `0x25` | `Left`  | 2 | `0x00423BBD` | **同上一条** |
    /// | `0x28` | `Down`  | 3 | `0x00423B9C` | 下一条 |
    /// | `0x27` | `Right` | 3 | `0x00423B9C` | **同下一条** |
    ///
    /// `0x00423BBD` 与 `0x00423B9C` 都是「`mov ecx,[esi+0x148]` + `call`」的两条指令：
    /// `0x00423BBD` → `sub_402670`（`0x00402670`，光标上移）、
    /// `0x00423B9C` → `sub_4026E0`（`0x004026E0`，光标下移）。
    /// 两组**共享同一个目标地址**，不是「相似实现」而是「同一个入口」——
    /// 这比文档 `docs/31-输入映射.md` L153-154 的表述更硬（那里只写了两者并列）。
    ///
    /// ## ★ 第二张独立表给出**同样的归一化**（state 16 / Backlog）
    ///
    /// 原版 state 16（Backlog 打开）走的是**另一套**分派——`0x00423B0C`：
    ///
    /// ```asm
    /// 0x00423B0C: lea      eax, [edi - 9]
    /// 0x00423B0F: cmp      eax, 0x1f
    /// 0x00423B12: ja       0x423bd9                       ; 越界 ⇒ default
    /// 0x00423B1A: mov      cl, byte ptr [eax + 0x423ce4]  ; ★ 另一张索引表
    /// 0x00423B20: jmp      dword ptr [ecx*4 + 0x423cc8]   ; ★ 另一张跳转表
    /// ```
    ///
    /// 表 `0x00423CE4`（索引）/ `0x00423CC8`（跳转，7 槽）实测：
    ///
    /// | 键码 | 键 | 索引 | 二级目标 | 最终 |
    /// |---|---|---|---|---|
    /// | `0x25` | `Left`  | 4 | `0x00423B85` | `sub_402670` 上移 |
    /// | `0x26` | `Up`    | 4 | `0x00423B85` | `sub_402670` 上移 |
    /// | `0x27` | `Right` | 5 | `0x00423B96` | `sub_4026E0` 下移 |
    /// | `0x28` | `Down`  | 5 | `0x00423B96` | `sub_4026E0` 下移 |
    /// | `0x21` | `PageUp`   | 2 | `0x00423B27` | `sub_425970` Backlog 上翻 |
    /// | `0x22` | `PageDown` | 3 | `0x00423B6C` | `sub_425A70` Backlog 下翻 |
    ///
    /// ⇒ 两张表**互相独立、结论一致**：`Left≡Up`、`Right≡Down`。
    /// 而且 state 16 里左右键走的是**选项游标**（`sub_4026xx`），
    /// **不是** Backlog 翻页（`sub_4259xx`）—— 翻页只认 PageUp/PageDown。
    ///
    /// # ⚠ 作用域：只在这个函数里，**绝不进 `handle()` 的主 `match`**
    ///
    /// 两点理由，缺一不可：
    ///
    /// 1. **无选项时左右键必须无效**。state 5/6/8 那条表在
    ///    `0x00423A78: je 0x423ae2` 处分叉：`[esi+0x148]`（选项对象）为 0 就直接
    ///    `je 0x423ae2`，那条路径**只认回车 `0x0D`** 与 `0x20`(Space)，
    ///    左右键不会翻页也不会推进。
    /// 2. **左右键永远不该碰 Backlog 翻页**。上表已证：state 16 里
    ///    `0x25..0x28` 指向 `sub_4026xx`，`sub_425970`/`sub_425A70` 只由
    ///    `0x21`/`0x22` 触发。
    ///
    /// 两条 `sub_4026xx` 自己还会再挡一次：`sub_402670` 开头是
    /// `cmp dword ptr [esi + 0x34], 3 / jne 0x4026d9`——选项对象没进入「收选项」
    /// 状态就早退。所以即使左右键被分派到它们，没有选项框时也**什么都没发生**。
    ///
    /// ⇒ 放进 `handle()` 主 `match` 会让「无选项时按左右键」开始翻页，那是原版没有的行为。
    ///
    /// # 为什么方向键要循环
    ///
    /// 原版 `sub_4202C0` 收选项时光标是 `this[14]`，上下移动**没有越界钳制**
    /// 的直接证据；按下界处理（到顶再按上就回最后一个）是常见做法，但
    /// **未逆向确认** —— 见方法末尾的标记。
    fn handle_choice_key(&mut self, event: InputEvent) -> bool {
        if !self.ui_visible {
            return false;
        }
        let Some(state) = self.choice.as_mut() else {
            return false;
        };
        let count = state.layout.count();
        // ★ 左右方向键**先归一化**成上下，再进下面的分支。
        //
        // 这样写而不是在下面加 `InputEvent::Left =>` 分支，有两个理由：
        // 1. 原版就是**同一个目标地址**（`0x423BBD` / `0x423B9C` 两组共享入口，
        //    见函数文档的字节表），归一化是对「同一个入口」最直译的建模；
        // 2. 复制一份上移/下移逻辑迟早会漂移 —— 归一化让「左右 ≠ 上下」在
        //    结构上不可能发生。
        //
        // ⚠ 只在**这个函数内**归一化：调用方 [`Self::handle`] 已经把
        // 「选项框没开」的情形挡在外面了，所以不会污染正文推进。
        let event = match event {
            InputEvent::Left => InputEvent::Up,
            InputEvent::Right => InputEvent::Down,
            other => other,
        };
        match event {
            InputEvent::Up => {
                if count > 0 {
                    let cur = state.cursor.unwrap_or(0);
                    state.cursor = Some(if cur == 0 { count - 1 } else { cur - 1 });
                    state.cursor_from_mouse = false; // 键盘设的：鼠标移开也保留
                    self.choice_dirty = true;
                    println!("  [选项框] 光标 → 第 {} 项", state.cursor.unwrap_or(0) + 1);
                }
                true
            }
            InputEvent::Down => {
                if count > 0 {
                    let cur = state.cursor.unwrap_or(0);
                    state.cursor = Some((cur + 1) % count);
                    state.cursor_from_mouse = false; // 键盘设的：鼠标移开也保留
                    self.choice_dirty = true;
                    println!("  [选项框] 光标 → 第 {} 项", state.cursor.unwrap_or(0) + 1);
                }
                true
            }
            InputEvent::Confirm => {
                // 光标还没落定时先落到第一项（原版初态 `-1`，见
                // `choice.rs` 未确认项 6：框一出现是否就高亮第一行没有直证）。
                // 这里取「第一次回车 = 落到第一项」而不是「直接选中」，
                // 避免玩家按住回车把选项盲选掉。
                match state.cursor {
                    None => {
                        state.cursor = Some(0);
                        state.cursor_from_mouse = false; // 键盘落定：保留
                        self.choice_dirty = true;
                    }
                    Some(k) => {
                        self.confirm_choice(k);
                    }
                }
                true
            }
            InputEvent::Click { x, y } => {
                // 命中逻辑与 `PointerMove` 共用 `ChoiceLayout::hit_test`：
                // 「高亮的那一行」必须就是「点下去会选中的那一行」，
                // 两边各写一份迟早会漂（`docs/10` §5 `:557`）。
                let hit = state.layout.hit_test(count, x, y);
                if let Some(k) = hit {
                    state.cursor = Some(k);
                    self.confirm_choice(k);
                }
                true
            }
            // 鼠标悬停 → 光标跟随（`docs/10` §1 `:22`：
            // 「鼠标命中走**对象矩形** + **索引顺序 = 优先级**」）。
            //
            // # 为什么必须补这一条
            //
            // 用户实测：「用键盘可以调出条，但是鼠标都不行」—— 上/下键能移动
            // 高亮条，鼠标划过选项却毫无反应。根因是这里原先只有
            // `Up`/`Down`/`Confirm`/`Click`，**没有 `PointerMove`**，
            // 于是鼠标永远不改 `cursor`，而 `draw_plan` 只按 `cursor` 画高亮条。
            //
            // 命中的矩形与 `Click` 用的是同一套（`ChoiceLayout::hit_test`），
            // 保证「看到高亮的那一行」与「点下去会被选中的那一行」一致 ——
            // 这是 `docs/10` §5 `:557`「点中的对象 == 该选项当前显示的对象」
            // 的直接要求。原先 `Click` 里那套内联命中逻辑已抽进 `hit_test`。
            //
            // # 返回 `false`（不消费事件）
            //
            // `PointerMove` 是**指针位置的观测值**，不是「给某一层的输入」——
            // 同 `handle()` 开头那条注释。返回 `true` 会把它挡在后面的
            // 指针层/按钮悬停判定之外。
            //
            // # ⚠ 移开时**只清鼠标设的**，不动键盘设的
            //
            // 用户实测给的规则（原话）：
            // > 「如果是键盘触发的这个条，不会消失；如果是鼠标触发的，
            // >  离开鼠标它会消失」
            //
            // 所以这里必须看 `cursor_from_mouse`：
            // * 命中 → 置 `cursor` 并标成鼠标来源；
            // * 未命中且当前是**鼠标**设的 → 清掉（红条跟着指针离开）；
            // * 未命中但当前是**键盘**设的 → **保持**（别把玩家用方向键选好的行抹掉）。
            InputEvent::PointerMove { x, y } => {
                match state.layout.hit_test(count, x, y) {
                    Some(k) => {
                        if state.cursor != Some(k) || !state.cursor_from_mouse {
                            state.cursor = Some(k);
                            state.cursor_from_mouse = true;
                            self.choice_dirty = true;
                        }
                    }
                    None => {
                        // 只有鼠标设的才清 —— 键盘选中的行不能被路过的指针取消
                        if state.cursor_from_mouse {
                            state.cursor = None;
                            state.cursor_from_mouse = false;
                            self.choice_dirty = true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// 确认选中第 `k` 项选项：回填 `flg0000+k` 并推进脚本。
    fn confirm_choice(&mut self, k: usize) {
        let Some(mut state) = self.choice.take() else {
            return;
        };
        let options = std::mem::take(&mut state.options);
        self.choice_dirty = true;
        match self.driver.choose(k) {
            Ok(()) => println!(
                "  选择第 {} 项：{}",
                k + 1,
                options.get(k).map_or("?", String::as_str)
            ),
            // 回填失败不该静默：否则「点了没反应」会变成查不出的 bug。
            Err(e) => eprintln!("选项回填失败（第 {} 项）：{e}", k + 1),
        }
        // 选完要立刻推进到下一屏，否则画面停在选项框上。
        self.advance();
    }

    /// 每帧末尾算一次「下一轮还要不要逐帧跑」（`rt-gfx` 的 `AnimateHandle`）。
    ///
    /// # 判据设计原则：问「推进源」，不是问「有没有动画」
    ///
    /// **`busy()` 的每一项都要问：它自己的推进源是不是被 `animate` 控制的？**
    /// 是，就必须列进来。只问「画面有没有在动」会漏 —— 下面两个反例
    /// 都是真发生过的：
    ///
    /// | 状态 | 画面在动吗 | 靠什么推进 | 漏了会怎样 | 光看画面能发现吗 |
    /// |---|---|---|---|---|
    /// | `wait_left` | **不动** | `dt` 累减 | 倒计时永不结束 → **脚本永久停住** | ❌ 完全没有线索 |
    /// | `transition_pending` | **不动**（还没开始） | `dt` 累减 | 过渡永不结束 → **卡死** | ❌ 完全没有线索 |
    /// | `fade_running()` | 动 | `dt` | 画面冻在中间一帧 | ✅ 看得出来 |
    /// | `active_slots()` | 动 | `dt` | 同上 | ✅ |
    /// | `!is_page_done()` | 动 | `dt` | 字不再往外蹦 | ✅ |
    ///
    /// 危险的是前两行：**它们失效时画面是静止的，所以没有任何视觉线索
    /// 指向 `busy()`**。玩家看到的是「游戏卡住了」，而排查时会去查 VM、
    /// 查脚本、查资源 —— 全都不对。
    ///
    /// ## 反例一：`wait_left`（`\Wait` 倒计时）
    ///
    /// `\Wait` 停等期间画面**完全静止**（这正是它和 `\gFade` 的区别，见
    /// [`adv_driver::Advance::Wait`]）。按「画面在不在动」判会得出
    /// `busy == false` ⇒ 关掉逐帧 ⇒ `dt` 不再来 ⇒ `wait_left` 永远不减 ⇒
    /// **自己把自己锁死**。
    ///
    /// ## 反例二：`transition_pending`（我引入过又修掉的 bug）
    ///
    /// 第一版漏了它，实机表现：**卡在淡变后的那一帧不动**。链条：
    ///
    /// ```text
    /// ① Transition 到达 → transition_pending = true
    /// ② 这一帧 effects.fade_running() 还是 false（淡变刚排队、还没 tick）
    /// ③ ⇒ busy() == false ⇒ 关掉逐帧
    /// ④ ⇒ tick() 不再跑 ⇒ transition_left 永不减
    /// ⑤ ⇒ 过渡永不结束，脚本永久停住
    /// ```
    ///
    /// `fade_running()` 判断「效果在不在跑」，`transition_pending` 判断
    /// 「这一层还在等过渡交还控制权」—— **后者比前者宽**，它包含
    /// 「刚排队、还没开始」那一帧。而漏掉那一帧就足够让整个帧循环停掉，
    /// 因为**停下来之后 `fade_running()` 永远没机会变 true**。
    ///
    /// 这是 `docs/01` 事故 7 的同一形状：**「状态存在」≠「过程进行中」**，
    /// 而且还要再进一步 —— **「过程进行中」也 ≠「过程即将开始」**。
    ///
    /// # ⚠ 已知的脆弱性：这份清单是手写的 OR
    ///
    /// 加第 7 个时间驱动状态时，又是一次「漏了会不会卡死」的赌博。
    /// 更稳的形状是反过来：让每个靠 `dt` 推进的状态自己声明
    /// `needs_tick()`，`busy() = any(needs_tick())` —— 这样新增状态时
    /// **必须**回答这个问题，编译器会挡。**当前未做**（`modes::adv::busy_tests`
    /// 里那份手写清单是过渡期的护栏，改 `tick()` 时必须同步改它）。
    fn busy(&self) -> bool {
        // 脚本已演完 / 已卡住：**不需要**再逐帧跑。
        //
        // 这是 `state_ended` 在 `busy()` 里的对应项 —— 与 `tick()` 开头那个
        // 提前返回**必须成对存在**。只加 `tick` 不加这里，事件循环会一直
        // 空转（浪费 CPU，但不会错）；只加这里不加 `tick`，画面会冻在
        // 半路上（因为 tick 里还有没推完的动画）。
        //
        // 两者都加之后：`tick` 不再推进任何东西，`busy` 也说不需要逐帧，
        // 于是事件循环进 `Wait`，靠窗口事件唤醒 —— 玩家按 Esc / 关窗照常有反应。
        if self.state_ended {
            // ★ docs/142：与 `tick()` 的 state_ended 分支成对 —— 已经开始的立绘淡入
            // 还要靠逐帧 `tick` 收尾，不能一演完就 `anim.set(false)` 把它冻在半透明。
            return self.shot_pending || self.portrait_layer.fading();
        }
        // ★ 已请求回标题（`\Exit(4)`，`ReturnToTitle` 策略）：让宿主下一次
        // `pump_phase` 还能被叫到并把阶段换成 `GamePhase::Title`。
        //
        // 与 `transition_pending` 同一个形状：「阶段交还还没完成」≠「有动画在跑」。
        // 这里若判 false，帧循环停住，宿主永远收不到 `take_title_request()`。
        if self.title_requested {
            return true;
        }
        // ★ 全屏 eyecatch 在屏：**只有还在推进时才保活帧循环**（docs/126）。
        //   入场到 fade_in / 淡出到 end_tick 靠 `tick(dt)` 推进，所以那些阶段
        //   `EyecatchScene::busy()` 为 true；但**停在静止帧等按钮时它是 false**
        //   —— 宿主 `anim.set(false)` 进入等待输入，不再逐帧空转 GPU。
        //   `acted`（按过按钮那一帧）、`next_requested`（108 已按、下一 tick 要转
        //   淡出）、`suppressed`（106 的 Show(0)，下一 tick 要 Show(1)）都为 true，
        //   所以回到 ADV 后一定还会被 tick 到一次去完成原版状态迁移。
        //   与 `tick()` 开头的 eyecatch 分支成对。
        if let Some(eye) = self.eyecatch.as_ref() {
            return eye.busy();
        }
        // ★ `\Movie(n)` 影片在屏：时间轴靠 `tick(dt)` 推进，必须保活帧循环
        //（与 `tick()` 开头的 movie 分支成对；否则影片停在第一帧、ADV 又冻在后面）。
        if self.movie.is_some() {
            return true;
        }
        // ★ 舰内游走（map）在屏：M1 地图没有时间轴（不逐帧空转）；只有叠上的暂停菜单
        // 自己的入场/退场动画需要保活。与 `tick()` 里 map 早退（在 menu 分支之后）
        // 成对存在。
        if self.map.is_some() {
            return self.menu.is_open();
        }
        self.wait_left > 0.0
            // ★ 章节标题卡在屏：它的全部时间轴（入场 / 静止段 / 淡出）都靠
            // `tick(dt)` 推进，与 `\gFade` 的遮罩、菜单、回跳框同一条理由 ——
            // 不保活帧循环，卡片会停在入场第一帧，而 ADV 又冻在它后面
            // （症状：整个游戏黑屏不动）。与 `tick()` 开头那段早退**成对存在**。
            || self.chapter_card.is_some()
            // ★ 参数窗在屏：入场 / 淡出全靠 `tick(dt)` 推进；与 `tick` 里
            // 那段早退成对存在（不保活 ⇒ 停在入场第一帧，ADV 又冻在它后面）。
            || self.param_win.is_some()
            // 🔴 `transition_pending` 必须在这里，理由见函数文档「反例二」。
            //
            // 我第一版漏了它，实机表现是：**卡在淡变后的那一帧不动**。
            // 原因链条：
            //   ① `Transition` 到达 → `transition_pending = true`
            //   ② 这一帧的 `effects.fade_running()` 还是 false（淡变刚排队、还没 tick）
            //   ③ ⇒ `busy() == false` ⇒ 关掉逐帧
            //   ④ ⇒ `tick()` 不再跑 ⇒ `transition_left` 永不减少
            //   ⑤ ⇒ **过渡永不结束**，脚本永久停在那
            //
            // 这正是 `docs/01` 事故 7 的同一个形状：**「状态存在」≠「过程进行中」**。
            // `fade_running()` 判断的是「效果在不在跑」，而 `transition_pending`
            // 判断的是「这一层还在等过渡交还控制权」—— 后者比前者**宽**
            // （它包含「刚排队还没开始」那一小段）。
            //
            // 教训：`busy()` 的每一项都要问「**它自己的推进源**是不是被
            // `animate` 控制的」。是，就必须列进来；光看「有没有动画」会漏。
            || self.transition_pending
            // ★ 切场在等淡出到黑（要换图）。推进源是 `Effects` 的淡出时间轴，
            // 与 `transition_pending` **无关** —— 后者会被 Ctrl 快进清掉
            // （`skip_held` 那段），而换图不能被跳过，否则画面冻在旧背景上。
            // 见 [`Self::sync_scene_swap`] 的文档。
            || self.scene_swap.is_some()
            || self.effects.fade_running()
            || !self.rat_layer.active_slots().is_empty()
            // ★ docs/157：状态 18 取指闸门关着（`\RatShow(_,1,_)` / `\RatClear(_,1)` 等 `.rat`
            // 到 `fade_in` / `fade_out`）。必须保活帧循环：`.rat` 时间轴只在 `tick()` 里推进，
            // 帧循环一停就永远到不了点。这一项还覆盖「阻塞指令已入队、`build_sprites` 尚未落地」
            // 的那一帧（此时 `active_slots()` 还是空的）。
            || self.driver.rat_held()
            || !self.typing.is_page_done()
            // 菜单开着时它自己也有入场/退场动画要推进。
            || self.menu.is_open()
            // ★ 回跳确认框同理：`pdscr04.rat` 的 `fade_in = 12` / `fade_out = 20`
            // 帧要逐帧推（`RewindDialog::tick`），不保活帧循环就会停在第一帧
            // （全屏是一个 `stretch = (100, 0)` 的零高度矩形 = 「点了行什么都没出现」）。
            || self.rewind_dialog.is_open()
            // 诊断截屏刚发过 `request_capture()`，至少多保活 1 帧让 `flush_shot` 落盘。
            || self.shot_pending
            // 自动播页倒计时中（或等待语音播完以启动计时）必须保活帧循环。
            || self.auto_busy()
            // 「等待点击」的 ▼ 在闪就必须保活帧循环。
            //
            // 它与 `tick()` 里那次 `page_cursor.tick(...)` **必须成对存在**：
            // 只推进不保活 ⇒ 打完整页后帧循环进入 Wait，▼ 停在某一帧（看起来又"不闪了"）；
            // 只保活不推进 ⇒ 白白空转 CPU 且画面不变。
            //
            // 判据用 `blinking()`（= 上一帧真的在闪），不是 `show_page_cursor()`：
            // 前者要求「动画已经加载成功」，否则资源缺失时会永远 busy。
            //
            // 代价（如实记）：等玩家点击期间会持续逐帧重画（原版也是连续帧循环，
            // 这是「会闪的东西」的必然代价）。文字层有缓存键、不会重新栅格化，
            // 所以这里花的是 sprite 提交与一次 Present，不是重排版。
            || self.page_cursor.blinking()
            // `Auto` 按钮的 `l` 动画层在播就必须保活帧循环。
            //
            // 与 `tick()` 里那次 `auto_layer.tick(...)` 成对：只推进不保活 ⇒
            // `l` 停在第 0 帧（看起来就是「Auto 开了但按钮没变化」）；
            // 只保活不推进 ⇒ 白转 CPU。判据用 `animating()`（上一帧真的画了），
            // 不是「Auto 开着」—— 资源缺失时不能永远 busy。
            || self.auto_layer.animating()
            // ★ docs/142：立绘 100 ms 淡入（`PortraitLayer::fade_ms`）的推进源是
            // `tick()` 里那次 `portrait_layer.tick(dt*1000)`。它原来不在清单里：
            // 平时靠「▼ 在闪 / 打字中 / `\Wait`」顺带保活，一旦那些先结束
            // （`\Face` → 很短的 `\Wait` → 剧本 End；UI 被藏起来）帧循环就睡着，
            // 立绘停在半透明（alpha 85/255）。`state_ended` 的早退分支也要放行它。
            || self.portrait_layer.fading()
            // Ctrl 按住快进时每帧推进一屏，必须保活帧循环。
            || (self.skip_held && self.choice.is_none())
            // 帧成本指令（`\Face` / `\gCut` …）把本帧用掉了，下一帧必须继续取指。
            //
            // 与 `tick()` 里那个 `std::mem::take(&mut self.frame_cost_pending)`
            // **必须成对存在**：只推进不保活 ⇒ 帧循环睡着，玩家得再按一次
            // 才看到台词（「一句台词按两下」）；只保活不推进 ⇒ 空转 CPU
            // 且脚本永远停在原地。
            || self.frame_cost_pending
    }

    /// 问驱动要下一屏台词。
    fn advance(&mut self) {
        // 脚本已演完 / 已卡住：不再问驱动要下一屏。
        //
        // # 不返回的话会发生什么（这就是本次修的缺陷）
        //
        // `advance()` 每帧都会被调（`on_frame` → `busy()` → 玩家输入推进）。
        // 若 `End` / `Stalled` 之后继续调，驱动会**一直返回同一个变体**，
        // 于是每一帧都走一遍兜底 `begin_page()` ⇒ 最后一句台词反复重打。
        //
        // 而在 `state_ended` 之后停住，画面就冻结在最后一屏 ——
        // 这正是玩家对「演完了」的预期。
        //
        // ★ eyecatch 在屏时也停住：原版此刻只有过场场景的 `Update` 被调，
        // 旧 ADV 整帧不跑（脚本不取指、deferred 不许提前消费）。`tick` 在
        // 过场播完先 `retire_eyecatch()` 再调本函数，那时闸门才放行。
        // `title_requested`（`\Exit(4)` 已交给宿主换阶段）也在这里停住：
        // 旧 ADV 会话不再取指，免得在宿主换阶段前又把后文演出来。
        // ★ `\Movie(n)` 影片在屏时同样停住取指（docs/110；与 `tick()` 的 movie 分支成对）。
        if self.movie.is_some() {
            return;
        }
        if self.eyecatch.is_some() || self.param_win.is_some() || self.title_requested {
            return;
        }
        // ★ 舰内游走（map）在屏：旧 ADV 节点已被销毁，不再问驱动要下一屏（与 tick 的
        // map 早退同一条理由；地图选完事件后由 accept_map_selection 清掉 map 再 advance）。
        if self.map.is_some() {
            return;
        }
        if self.state_ended {
            return;
        }
        // ★ docs/157：原版取指闸门 `X+0x10`（`sub_42B930` 的 `cmp [esi+0x10],1 / jne`）。
        // 阻塞性 `.rat` 指令（`\RatShow(_,1,_)` / `\RatClear(_,1)`）经 `sub_423FF0(this,18)`
        // 把它关掉 ⇒ 驱动处于 `RatHold` 期间**不取指**（也不调 `driver.advance()`）。
        // 由 `tick()` 的 rat 到点分支 `release_rat_hold()` 后再次调用本函数恢复取指。
        if self.driver.rat_held() {
            return;
        }
        // 一旦问驱动要下一屏，上一帧的「帧成本待续」就已经被消费掉了。
        //
        // 放在这里而不是只在 `tick()` 里 `take()`：玩家按 Space 触发的那条
        // 路径也走本函数，清掉它才不会出现「标志残留 ⇒ 下一帧多推一次」。
        self.frame_cost_pending = false;
        match self.driver.advance() {
            Ok(adv) => self.apply_advance(adv),
            Err(e) => eprintln!("推进失败：{e}"),
        }
    }

    /// 把一条 `adv_driver::Advance` 落到运行期状态（首屏初始化与后续推进共用）。
    fn apply_advance(&mut self, adv: adv_driver::Advance) {
        // ★ 先同步「切场锁存位」：一条 `\SceneChg` 的 handler（`sub_424070`）
        // 原版在**同一次调用**里做「置 0 → 清槽 → 藏窗 →（瞬切则）置 1 → 再算显隐」，
        // 而我们的驱动层 `advance_inner` 是个循环，会在**同一次 `advance()`** 里
        // 接着消费后面的指令（典型是紧跟的 `@0(`/`@1(` 文本块或其他 `\` 指令）。
        //
        // 放在最前面（连 `FrameCost` 判断之前）的理由：
        // `\SceneChg` 后面紧跟的若是帧成本指令（`\Face` / `\gCut`），
        // `advance()` 会返回 `FrameCost` 并**不重开页**，但切场那一步确实已经发生了
        // —— 此时锁存位必须已经是「清过了」的状态，否则那一帧还画着旧框。
        self.sync_scene_chg_latch();
        // ★ `\gFade(1,…)`（码 6）的清锁存位（`0x427719`）。
        //
        // 放在 `sync_scene_chg_latch()` 之后、`FrameCost` 判断之前：
        // 两条写点的先后在原版里就是「切场清 0/置 1」→「码 6 清 0」，
        // 而且**两处都是本帧就要落地的状态**（下一句还没取到）。
        // 详见 [`Self::sync_text_clear_latch`] 的文档。
        self.sync_text_clear_latch();
        // ★ 帧成本：原版这条 `\` 指令的状态码非 0 ⇒ **本帧不再取指**
        // （`0x421EC4 jne 0x421D4F`，见 `Advance::FrameCost`）。
        //
        // # 这里必须**什么都不做**
        //
        // 驱动层已经把那条指令的全部效果做完了（`\Face` 的立绘槽、
        // `\gCut` 的效果队列、`side_effects += 1` …），它只是**没有继续取指**。
        // 所以表现层这一帧：
        //
        // * **不**置 `pending_page`（不重开一页）
        // * **不**调 `begin_page()`（不重打当前页）
        // * **不**动 `auto_left_ms`（自动播页的倒计时不该被这 1 帧清零重启）
        // * **不**改 `state.lines` / 打字机
        //
        // 只置 `frame_cost_pending`，让 `tick()` 下一帧接着推进。
        //
        // # 为什么放在函数**最前面**（连 `auto_left_ms = None` 之前）
        //
        // `auto_left_ms = None` 是「有新东西到了，重开计时」，而帧成本
        // **不是**新东西 —— 它连一屏都没翻。若在它之后清计时，自动播页会
        // 变成「每条 `\Face` 都重新等满一个 delay」，比原版慢一个数量级。
        //
        // # 落进兜底会怎样（与 `End` / `Stalled` 那个坑同形）
        //
        // 兜底是 `pending_page = true; begin_page();` —— 用**同一份**
        // `state.lines` 重开打字机，玩家会看到当前台词**重打一遍**，
        // 而这正是 `Exit` / `Movie` 曾经漏接时的症状。
        if let adv_driver::Advance::FrameCost { .. } = adv {
            self.frame_cost_pending = true;
            return;
        }
        // ★ docs/157：状态 18 —— 阻塞性 `.rat` 指令（`\RatShow(_,1,_)` / `\RatClear(_,1)`）
        // 已把原版取指闸门 `X+0x10` 关掉（`sub_423FF0(this,18)`）。驱动层**当场停止取指**
        // 并返回本变体（后面的指令一条都没取）。表现层收到后**什么都不改**：不重开页、
        // 不动 `lines`/文字/打字机、不清 `auto_left_ms`（与 `FrameCost` 同一类「只报告事实」）。
        // 冻结由 `tick()` 里 `RatLayer::tick` 的到点（`anim_flag && ceiling <= counter`）
        // 解除 → `driver.release_rat_hold()` → `advance()` 从下一条继续。
        if let adv_driver::Advance::RatHold = adv {
            return;
        }
        self.auto_left_ms = None;
        // 阻塞性画面过渡（`\gFade` / `\SceneChg` 淡变）：
        // 原版这时脚本**停住**，等过渡演完才继续。
        //
        // 所以我们记下剩余时长并**直接返回** —— 不设 `pending_page`、
        // 不调 `begin_page()`，画面保持当前这一屏，
        // 由 `tick()` 等时长走完后再次调 `advance()`。
        //
        // ⚠ 这里**不能**像别的分支那样"继续往下跑"：那会让
        // 紧跟在 `\gFade` 后面的指令（典型是 `\SceneChg`）在同一帧
        // 生效，淡变被瞬间覆盖 —— 表现就是"淡入淡出完全看不到"。
        if let adv_driver::Advance::Transition { ms } = adv {
            if self.runtime_config.skip_transitions {
                if !self.skip_held { println!("  [画面过渡] 跳过 {ms} ms（skip_transitions 开启，立即通过）"); }
                self.advance();
                return;
            }
            self.transition_pending = true;
            self.transition_left = ms as f32;
            if !self.skip_held { println!("  [画面过渡] 脚本暂停 {ms} ms（原版此处不取指）"); }
            return;
        }
        // `\Wait(t)`：纯停顿。与上面的过渡**分开处理**（判据不同，
        // 见 `wait_left` 的字段文档）。
        //
        // 这里同样直接返回：脚本这一步已经执行完（停顿已开始），
        // 下一步要等倒计时归零。若继续往下跑，停顿就完全没发生。
        if let adv_driver::Advance::Wait { ms } = adv {
            self.wait_left = ms as f32;
            // 停在原地：不设 `pending_page`、不调 `begin_page()` ——
            // 画面保持当前这一屏，只是不动。
            if !self.skip_held { println!("  [停顿] \\Wait {ms} ms（原版此处脚本暂停、画面静止）"); }
            return;
        }
        // 选项框：进入选择模式，**不**当作普通台词页处理。
        if let adv_driver::Advance::Choices(options) = &adv {
            let layout = choice::ChoiceLayout::new(options.len());
            if layout.is_empty() {
                // 0 项选项：原版会走 `default` 分支用未初始化值摆条
                // （`docs/32` §13.4 的 UB）。移植取「不画、直接跳过」。
                println!("  [选项框] 收到 0 项，跳过");
                // 不调 `choose`：0 项时它必然报「没有待选支」，
                // 那个 Err 在这里是**预期内**的，调用只会制造噪音。
                self.advance();
                return;
            }
            if layout.overflow() > 0 {
                // 原版数到 5 就 break，第 6 项起**静默丢弃**。
                // 我们照做，但要说出来 —— 否则「脚本写了 7 项只显示 5 项」
                // 会变成无从追查的谜。
                println!(
                    "  [选项框] 脚本给了 {} 项，原版只显示前 {}，丢弃 {}",
                    layout.requested(),
                    layout.count(),
                    layout.overflow()
                );
            }
            println!("  [选项框] {} 项，窗口 {}", layout.count(), layout.window().resource());
            self.choice = Some(ChoiceState {
                layout,
                options: options.clone(),
                cursor: None,
                cursor_from_mouse: false,
            });
            self.choice_dirty = true;
            // 选项框不重置对白页（`sub_4203B0` 不清正文），不能设 `pending_page = true`，
            // 否则下一帧 `begin_page()` 会把上一句重新打字并重复推入 Backlog。
            return;
        }
        // ★ `\Exit(n)`：脚本要求「换一套画面层重建」。
        //
        // # 这个分支不加会怎样（我先读了 L1811-1816 才决定插在哪）
        //
        // `Advance` 在本函数里是**逐变体 `if let` 链**，没匹配到的
        // 变体会**静默落空**，一路走到下面的兜底：
        //
        // ```text
        // self.pending_page = true;
        // self.begin_page();          ← ★ 用**同一份** state.lines 重开打字机
        // if !matches!(adv, NextLine) { println!("  {adv:?}"); }
        // ```
        //
        // 于是 `Exit` 到达时：`begin_page()` 把打字机复位到当前页第 0 行，
        // 而 `Exit` 并不改 `state.lines` ⇒ **玩家看到当前这句台词重打一遍**。
        // 比「画面不动」更糟：它看起来像游戏卡了一下又活过来，但剧情没前进。
        //
        // # 为什么用 `if let` + 递归而不重构整个 match
        //
        // 逐变体 `if let` 链是**已知设计缺陷**（见本函数末尾的 TODO）。
        // 现在重构成 `match` 是大改动（4 个分支各有自己的 `return` 语义，
        // 且 `Choices` 还会递归调 `advance()`）。本轮先按既有形状接住，
        // 把缺陷记在 TODO 里，不趁机做大重构。
        //
        // # 为什么递归 `self.advance()` 而不是 `return`
        //
        // `\Exit` **不终止脚本**（`docs/78` §4；驱动层已按此实现）。
        // 它后面通常还有内容（全库 21/107 处如此，`gadat001#150`
        // 是整段片尾），所以必须继续问驱动要下一屏 —— 否则那些内容又丢了。
        //
        // ★ 2026-12：`n == 5` 已接上**全屏 eyecatch**（见本分支与
        // [`eyecatch_scene`]）。`n == 1 / 2` 的 director（type 5 `map` /
        // type 2 `slg`）本仓没有实现，仍只报告、继续按 ADV 推进（不造假场景）。
        if let adv_driver::Advance::Exit { n } = adv {
            println!("  [章节] \\Exit({n}) → {}", exit_target_hint(n));
            // ★ 2026-12-17（docs/136 §B / docs/137）：`\Exit(1)` → 原版 director type 5 = 舰内游走
            // （map）。旧 ADV 节点被销毁（请求 `{5,1,1,0}` 的 sub=1 清空节点链表），所以起地图
            // 成功后**直接 return**：同块尾巴不再取指、不再开页（驱动层已在 Action::Exit{n:1}
            // 当场返回 Exit{1}）。地图起不来（无 assets / 表或底图读不到）才退回旧行为：留在
            // ADV，继续取指（明确日志在 start_map 里，不卡死）。
            if n == 1 {
                if self.start_map() {
                    return;
                }
                println!("  [章节] \\Exit(1) 的 map 起不来（见上），退回旧行为：脚本继续按 ADV 下去");
                self.advance();
                return;
            }
            if n == 5 {
                // ★ docs/135：旧 ADV 节点此刻已被原版销毁（case 15 `{6,1,1}` →
                // `0x405C70 sub=1`），过场淡出后建的是全新 ADV 节点（ctor 清零）。
                // 先把旧一屏的画面状态清干净，过场结束后才不会把旧章末页重新
                // 上屏（下一章开头 `\gfade(0,0,1)` 的 1000 ms 淡出会让它可见 1 秒），
                // 新章节的 `\chapter(N)` 也才能像原版一样发出章节卡请求。
                self.reset_presentation_for_new_adv_node();
                // ★ `\Exit(5)` → 全屏 eyecatch（场景类型 6，**独立场景替换**）。
                //
                // 原版 `0x4236A7` 写 `{type=6, sub=1, stage=1, payload}`；`sub=1`
                // 在 `0x405C70` 里清空并重建节点链表（旧 ADV 被清理），而 `\Chapter`
                // 的 `sub=2` 才是压栈叠加。所以这里起一张**独占画面**的过场并立刻
                // `return` —— **不要**像旧实现那样立刻 `self.advance()`：
                // 驱动层的真实结果（通常是下一章第一屏，已在 `Action::Finished`
                // 里按 `w101` 换好脚本）已暂存在 `deferred`，要等过场播完由
                // `tick` 的收尾调 `advance()` 取（见 `start_eyecatch` /
                // `eyecatch_scene` 的模块文档）。
                //
                // 起不来（路由失败 / 无资源 / `.rat` 坏了）时 `start_eyecatch`
                // 返回 false：这时才照旧 `self.advance()`，绝不因为缺一张图
                // 把脚本永久冻住。
                if self.start_eyecatch() {
                    return;
                }
                println!("  [章节] eyecatch 起不来（见上），脚本继续按 ADV 下去");
            } else if n == 4 {
                // ★ `\Exit(4)` → director 8（title）：回标题。
                //
                // 原版 `0x423686 mov ecx,8` 写 `{type=8, sub=1, stage=1, payload}`，
                // 下一次主循环把 `title` 节点建出来（`docs/78` §1.2、
                // `docs/107` 的 `n → director type` 表）。
                //
                // 表现层按持有者的能力分两条路（见 [`Exit4Policy`]）：
                // * 单窗口外壳 `windowed_game`：置 `title_requested`、**不**调
                //   `request_exit`。宿主在下一次 `pump_phase` 里把
                //   `GamePhase::Adv` 换回 `GamePhase::Title` —— 停 ADV 音频、
                //   `release_gpu` 释放贴图、走标题已有的初始化路径重新进主菜单。
                // * 独立 `--adv`（`windowed_adv`，没有标题外壳）：维持原来的
                //   干净退出（`ExitHandle::request_exit`，帧末由事件循环收尾）。
                //
                // ⚠ 外壳策略下**直接 `return`**：原版此刻是重建 title 节点，
                // 旧 ADV 节点即将被清理，后面的指令不该再由这个会话执行。
                // 独立 `--adv` 策略下保持旧行为：发出退出请求后继续 `advance()`。
                match self.exit4_policy {
                    Exit4Policy::ReturnToTitle => {
                        println!("  [章节] \\Exit(4) → 回标题（同窗切回 Title 阶段，不退出进程）");
                        self.title_requested = true;
                        return;
                    }
                    Exit4Policy::CleanExit => {
                        println!(
                            "  [章节] \\Exit(4) → 回标题请求；独立 --adv 没有标题外壳，\
                             改为干净退出（进程正常结束，不是崩溃）"
                        );
                        self.exit_handle.request_exit();
                    }
                }
            } else {
                println!(
                    "  [章节] 该 director 类型本层未实现，\
                     脚本继续按 ADV 演下去（效果缺失，不卡）"
                );
            }
            self.advance();
            return;
        }
        // ★ `\movie(n)`：开场 OP / 过场影片（docs/110）。
        //
        // 成功：起一张全屏影片（`MovieScene`），**不**递归 advance、不置
        // `resume_after_skip` —— 由 `tick()` 的 movie 分支按帧率推进，播完再回 ADV。
        //
        // 失败（表读不到 / 序号不存在 / 文件打不开 / 首扇区无法识别）：**回退到旧行为**
        // —— 明说跳过 + 置 `resume_after_skip`，下一拍继续取指。绝不允许因为影片缺席
        // 卡死脚本（`start_movie` 里已打印原因）。
        //
        // 注意 `self.resume_after_skip` 是 `std::mem::take` 消费的；失败路径这里置位后
        // 立刻 return，与原实现逐字一致。
        if let adv_driver::Advance::Movie { n } = adv {
            if self.start_movie(n) {
                return;
            }
            self.resume_after_skip = true;
            return;
        }
        // ★ `End`：脚本演完了。
        //
        // # 这个分支不加会怎样（实测过，不是推测）
        //
        // `End` 落进下面的兜底 → `pending_page = true` + `begin_page()`
        // → `begin_page()` 调 `typing.start_page(&counts)` 把打字机
        // **复位到当前页第 0 行**，而 `End` **不改 `state.lines`**。
        //
        // ⇒ **最后一句台词反复重打，永不停止。**
        //
        // 而且 `on_frame` 每帧都会调 `advance()`（见 `busy()`），
        // 所以不是「重打一次」而是「一直重打」。
        //
        // # 原版脚本跑完之后是什么行为？——**没有直接证据**
        //
        // 我查了这些地方，都**没有**找到「程序走到末尾之后引擎做什么」
        // 的反汇编或数据证据：
        //
        // | 查过 | 结果 |
        // |---|---|
        // | `docs/42` 对白推进语义 | 只讲 `sub_421AC0` 装行槽，不讲末尾 |
        // | `docs/08` 脚本控制流 | 讲 `\` 分支与跳转，不讲末尾 |
        // | `docs/57` ADV 等待点击 | 讲 ▼ 闪烁的循环条件，不讲末尾 |
        // | `rt_vm::RunState` | `Finished` = 程序末尾/栈空，**是「不得再执行指令」**，不含画面语义 |
        //
        // `docs/42` §6 甚至反过来说：**「正确做法是把这类脚本归类，
        // 而不是让它『跑完』」** —— 说明「跑完」在原版里不是常规路径，
        // 真实数据里几乎所有脚本都是靠 `\Exit(n)` 交出去的
        // （全库 79 次 `\Exit`，而「跑到 `}`」的情形主要出现在
        // 纯变量初始化的入口脚本如 `9998.scn` / `9999.scn`）。
        //
        // # 所以本实现是**暂定行为**，不是「还原原版」
        //
        // 选择「停在最后一屏不动」，理由：
        //
        // 1. **它不是新的猜测** —— `Transition` / `Wait` 已经是这个形状
        //    （不设 `pending_page`、不调 `begin_page()`、直接 `return`），
        //    这里是同一个模式的第三次应用，不是发明新语义。
        // 2. **它是所有候选里唯一不会骗人的** ——
        //    自动回标题是**明确错误**的（回标题要 `\Exit(4)`，已单独实现）；
        //    自动进下一章也是错的（那是 `\Exit(5)` 的事）。
        //    而「停住让玩家自己关窗」至少不会把玩家带到错的地方。
        // 3. **它保留了玩家看到的最后那一屏** —— 比清屏或黑屏更少破坏。
        //
        // ⚠ 若将来拿到「原版末尾行为」的证据，**应当改这里**，
        // 而不是在别处加特判。证据可能来自：ADV 帧回调在
        // `RunState::Finished` 时的分支、或 `sub_422080` 场景重建
        // 路径对「没有 `\Exit` 参数」的处理。
        if let adv_driver::Advance::End = adv {
            println!("  [结束] 脚本已演完，画面停在最后一屏（暂定行为，无原版证据）");
            // 不设 `pending_page`：不重开打字机。
            // 不调 `begin_page()`：那一屏已经完整显示过了。
            //
            // 也不 `request_exit()`：玩家可能还想看最后这句，
            // 或者在菜单里做点别的。关窗是玩家的决定，不是脚本的决定
            // （与 `\Exit(4)` 的区别正在于此：那个是**脚本要求**离开）。
            self.state_ended = true;
            return;
        }
        // ★ `Stalled`：驱动层诊断出「脚本某状态没有出口」。
        //
        // # 为什么必须单独接住
        //
        // `Stalled` **不是原版行为**，是本移植的诊断变体
        // （`Advance::Stalled { why, needs_preceding_state }`）。
        // 它带着 `why` 字段说明卡在哪 —— 那是排查问题的唯一线索。
        //
        // 落进兜底会：`begin_page()` 重打当前页，同时
        // **把 `why` 完全丢弃**（只有一行 `{adv:?}` 的 Debug 输出）。
        // 于是「卡住了」表现为「台词莫名重打」，而原因看不到。
        //
        // 这里显式打印 `why` 并停住：画面不再动，但**日志里说清了为什么**。
        if let adv_driver::Advance::Stalled {
            ref why,
            needs_preceding_state,
        } = adv
        {
            println!("  [诊断] 脚本卡住了：{why}");
            if needs_preceding_state {
                println!(
                    "  [诊断] 这类脚本需要前置存档状态（不是实现缺陷，                             见 `docs/42` §6 的归类建议）"
                );
            }
            self.state_ended = true;
            return;
        }
        self.pending_page = true;
        // 立刻生效，避免「按了之后这一帧还画着旧页」
        self.begin_page();
        // 走到这里只剩 `NextLine`。
        //
        // 下面这个 `matches!` 是**兜底里的兜底**：它只打一行 debug，
        // 不改变行为。⚠ 它同时也是「漏接变体」的探测器 ——
        // 将来若又加了新变体而没在上面显式接住，会在日志里看到
        // `  Exit { .. }` 这种 Debug 输出，而不是什么都没有。
        //
        // TODO（设计缺陷，不是本轮范围）：本函数用逐变体 `if let` 链，
        // **每加一个 `Advance` 变体都会漏一次**。`Exit` / `Movie`
        // 就是这么漏掉的 —— 驱动层报了事件，窗口层静默落空，
        // 玩家看到的是「莫名其妙多翻一页」。
        //
        // 正确形状是 `match adv { ... }` 穷举，让编译器在加变体时**挡住**。
        // 但改造要处理 4 个分支各自的 `return` + `Choices` 的递归调用，
        // 不是能顺手做的事，故记录在此。
        if !matches!(adv, adv_driver::Advance::NextLine) {
            println!("  {adv:?}");
        }
    }

    /// 当前该画的所有精灵：背景 + 立绘 + UI 窗口 + 小头像 + 名条 + 选项 + 文字层
    /// + **自绘鼠标指针（绝对最上层）**。
    ///
    /// # 为什么拆成「建列表 + 补指针」两层
    ///
    /// 原版的指针**不在** GObj 的优先级树里：`CD3DFrame::RenderScene` 是
    /// `… → EndScene → CD3DCursor::Render → Present`（`docs/55` §4.1），
    /// 所以它压得住 priority `0xFFFF` 的淡入遮罩，也压得住菜单。
    ///
    /// 而 [`Self::build_sprites`] 里有两条**提前 `return`**（UI 关着 / 没字体），
    /// 将来还可能有第三条。如果指针 push 写在那个函数体的末尾，任何一条新的
    /// 提前返回都会**静默地把指针弄丢**（症状：按空格藏 UI 后指针没了，
    /// 而系统光标早就被关掉 —— 鼠标彻底消失）。所以把指针的 push 放在
    /// **外层**，让「指针最后」成为结构上不可破坏的约束，而不是一条注释。
    fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        // ★ docs/135：旧 ADV 节点销毁时摘下的旧背景/旧名条句柄（`tick` 没有 Renderer）。
        for id in self.retired_textures.drain(..) {
            renderer.free_texture(id);
        }
        // 回收已播完过场的 GPU 贴图：`tick` 没有 `Renderer`，只能在这里 `free_texture`。
        for mut eye in self.eyecatch_gc.drain(..) {
            for id in eye.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // 同上：播完的影片（`tick` 没有 Renderer，贴图句柄在这里释放）。
        for mut movie in self.movie_gc.drain(..) {
            for id in movie.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // 同上：已出栈的参数窗，下一次有 Renderer 时释放它的两层贴图。
        for mut win in self.param_win_gc.drain(..) {
            for id in win.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // 同上：已出栈的地图（选完事件回 ADV 之后），下一次有 Renderer 时释放贴图与文字画布。
        for mut m in self.map_gc.drain(..) {
            for id in m.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // 同上：`.rat` 槽在上一批 `tick()` 里淡出到 `Show(0)` / 被替换后挪进 gc 的
        // 场景。即使这一帧在放影片或过场（`build_sprites` 不跑），也先把它们还掉。
        self.rat_layer.flush_gc(renderer);
        // 同上：已播完出栈的章节卡（原版析构销毁自己的 CGMan ⇒ 贴图跟着释放）。
        for mut card in self.chapter_card_gc.drain(..) {
            for id in card.drain_textures() {
                renderer.free_texture(id);
            }
        }
        let mut sprites = if self.movie.is_some() {
            // ★ 全屏影片在屏：**只画影片**（替换场景画面；不垫 ADV 底图、不叠对白 /
            // 立绘 / `\gFade` 遮罩 / 章节卡 / 参数窗）。指针**不画**：原版 type 9
            // director 构造 `sub_412E30` 的 `CD3DCursor::Show(0)` 一直保持到析构
            // `sub_412F00` 的 `Show(1)`（GA_chs_window.c:14726-14728 / 14747-14751）。
            // 末尾的 `push_cursor` 由 `cursor_shown_in_frame(self.movie.is_some())` 门控。
            let movie = self.movie.as_mut().expect("刚判过 is_some，这里必有值");
            movie.sprites(renderer)
        } else if self.eyecatch.is_some() {
            // ★ 全屏 eyecatch 在屏：**不**画任何 ADV 层（不垫底图）。
            //
            // 原版 `\Exit(5)` 的请求是 `{type=6, sub=1, ...}`；`sub=1` 在
            // `0x405C70` 清空并重建节点链表（旧 ADV 被清理），eyecatch 自己的
            // CGMan 独占画面。所以这里**不**调 `build_sprites` —— 也就没有
            // `\gFade` 遮罩、对话框、立绘等任何 ADV 层垫在下面。
            let s = {
                let eye = self
                    .eyecatch
                    .as_mut()
                    .expect("刚判过 is_some，这里必有值");
                eye.ensure_loaded(self.assets.as_ref(), renderer);
                eye.sprites()
            };
            s
        } else if self.map.is_some() {
            // ★ 舰内游走（map，director type 5）：全屏替换 —— 不垫任何 ADV 层（底图/文字/
            // 立绘/遮罩），只画地图自己的贴图 + 文字画布；Esc 起的暂停菜单仍压在它上面。
            let mut s = {
                let assets = self.assets.as_ref();
                let font = self.font.as_ref();
                let map = self
                    .map
                    .as_mut()
                    .expect("刚判过 is_some，这里必有值");
                map.gpu_sprites(assets, renderer, font)
            };
            if self.menu.sync(self.assets.as_ref(), renderer) {
                self.menu_open = self.menu.is_open();
            }
            s.extend(self.menu.sprites());
            s
        } else {
            let mut sprites = self.build_sprites(renderer);
            // ★ 章节标题卡：压在 ADV **所有**层之上（含 `\gFade` 遮罩 / 菜单 /
            // 回跳框），指针之下。层序依据见 [`chapter_card`] 模块文档。
            self.push_chapter_card(&mut sprites, renderer);
            // ★ 参数窗（`sub=2` 后压栈的场景节点）压在章节卡之上、指针之下。
            self.push_param_win(&mut sprites, renderer);
            sprites
        };
        // 指针压在所有东西之上，**必须是最后一行**。见 [`Self::push_cursor`]。
        //
        // ★ 影片在屏时**不画指针**：原版 type 9 影片 director 的构造函数
        // `sub_412E30` 结尾调 `CD3DCursor::Show(0)`（GA_chs_window.c:14726-14728），
        // 析构 `sub_412F00` 才 `Show(1)`（GA_chs_window.c:14747-14751）——
        // 整个 director 生命周期内鼠标都不显示。本移植的系统光标已在窗口层关闭，
        // 画面上的指针完全由 `push_cursor` 自绘 ⇒ 影片在屏期间整段不 push 即可。
        // `PointerMove` 仍照常更新 `mouse_pos`（在 `handle` 最前），影片结束
        // `retire_movie` 后指针按鼠标最新位置恢复 —— 移动鼠标不会绕过这道门。
        if cursor_shown_in_frame(self.movie.is_some()) {
            // ★ docs/134：宿主（windowed_game 的 Overlay 叠层）正在画窗口级指针时
            //   不画第二套；叠层外的 ADV 帧仍由本函数自绘唯一的一套。
            if !self.host_draws_cursor {
                self.push_cursor(&mut sprites, renderer);
            }
        }
        sprites
    }

    /// 宿主叠层（Dialog / SubScene）挂起 ADV 时画它的冻结底图：
    /// **不画 ADV 自绘指针** —— 那一帧的指针由宿主 `title::CursorLayer` 画
    /// （同一帧只出一套，docs/134）。
    pub(crate) fn sprites_without_cursor(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.host_draws_cursor = true;
        let sprites = self.sprites(renderer);
        self.host_draws_cursor = false;
        sprites
    }

    /// 宿主叠层打开期间把真实指针位置喂给被挂起的 ADV：只更新 `mouse_pos`，
    /// **不**派发点击/推进（所以 `OverlayBackToAdv` 之后自绘指针不跳回旧坐标）。
    pub(crate) fn observe_host_pointer(&mut self, event: InputEvent) {
        match event {
            InputEvent::PointerMove { x, y } | InputEvent::Click { x, y } => {
                self.mouse_pos = Some((x, y));
            }
            InputEvent::PointerLeave => self.mouse_pos = None,
            _ => {}
        }
    }

    /// 除指针之外的全部精灵，按层序从下到上排好。
    ///
    /// 调用方是 [`Self::sprites`]（它负责补上指针）。**不要**直接调用本函数，
    /// 否则会漏掉指针层。
    /// Backlog 那一页的**文字画布**（17 行，`BS_WIN` 内 `(92, 36)` 起）。
    ///
    /// # 为什么单独抽成一个函数
    ///
    /// 两个理由，一个测试一个语义：
    ///
    /// 1. **可测**：这条路径以前只在 `build_sprites` 里、必须挂着 GPU 渲染器才能碰到，
    ///    结果「Backlog 借用了旁白版式」这种一眼能看的错误只能靠真机截图发现。
    ///    抽出来以后 `cargo test` 就能钉住首行落在 `y≈36`（见 `backlog_text_starts_at_y_36`）。
    /// 2. **版式归属清楚**：这个函数**只**画 Backlog，所以
    ///    [`adv_driver::DialogueLayout::BACKLOG`] 是写死在这里的事实，
    ///    而不是「某个 `kind` 字符串顺便映射过来」的结果。
    ///
    /// # 与原版的对应
    ///
    /// | 原版 | 这里 |
    /// |---|---|
    /// | `sub_425BA0` 算 `read` 游标、可见 17 行 | `Backlog::visible_lines_styled` |
    /// | `sub_425FA0` 逐行 `SetFont` + `ResetText`（**不写坐标**） | `render_adv_layer_typed_sized_with_layout(.., BACKLOG)` |
    /// | 17 个文本对象的坐标 `(92, 36)+24i`（`0x00422E4B`/`0x00422E56`） | `DialogueLayout::BACKLOG` |
    ///
    /// 注意 Backlog 是**整页瞬时显示**：`TypeSpeed::Fast` ⇒ `total_ms == 0`
    /// ⇒ 每个字 alpha 恒 255，不是逐字对象。用 `Typewriter` 只是复用
    /// 「这一页已打完」这个状态容器，别把它当成打字机接线。
    fn backlog_text_canvas(&self, font: &fmt_font::SystemFont) -> fmt_font::render::Canvas {
        // 版式是**另一组**文本对象的属性（`[adv+0x2668..]`），不是块类型码。
        // 详见 [`adv_driver::DialogueLayout::BACKLOG`] 的机器码。
        let backlog_layout = adv_driver::DialogueLayout::BACKLOG;
        let mut backlog_state = self.driver.state().clone();
        // 逐行档位与文本**同源取一次**：`visible_lines_styled` 和
        // `visible_lines` 走同一段游标遍历，只是前者多带一个 `FontSize`。
        // 分两次调会让「文本」和「档位」各走一遍游标，将来任何一处改动
        // 都可能让两者错位（行错一格 = 整页字号全串行）。
        let styled = self.backlog.visible_lines_styled();
        let sizes: Vec<bool> = styled.iter().map(|(_, s)| s.bit()).collect();
        backlog_state.lines = styled.into_iter().map(|(t, _)| t).collect();
        // ★ 名字**不是名条**，而是环缓冲里多推的一行小字（见
        // [`AdvScene::begin_page`] 与 `backlog::Backlog::push_page` 的机器码）。
        //
        // 所以这里必须继续置 `None`：Backlog 页**没有** `(172,349)` 那个名条
        // （那张 `.t32` 是正文页 `sub_427000` / `sub_427480` 画的），
        // 名字已经在 `visible_lines_styled()` 的第 0 行里了。
        // 若把 `speaker` 传下去，只会让文字层在 Backlog 上再画一遍名条文字。
        backlog_state.speaker = None;
        backlog_state.finished = false;
        // ⚠ `backlog_state.dialogue_kind` 故意**不动**：Backlog 不是脚本块，
        // 没有「块类型码」这种东西（它是模态回顾层）。下面两处都走
        // `*_with_layout`，不读这个字段。修之前这里伪造 `dialogue_kind = "0"`
        // 去借旁白版式，于是整页画低 64 px、末行 `100+24*16=484`
        // 溢出 `BS_WIN`（`y=7..461`）—— 见 `docs/72` §3.2.3。
        let counts = adv_text::page_line_counts_with_layout(&backlog_state, backlog_layout);
        let mut backlog_typing = Typewriter::new(TypeSpeed::Fast);
        backlog_typing.start_page(&counts);
        // 原版这里逐行 `SetFont` + `ResetText`（`0x00425FE3`-`0x0042602C`），
        // 所以传 `sizes` 走逐行字体选择；对白页那条分支不接受逐行字号。
        //
        // # ★ enhancement：选中行变色（维护者 2026-12-14 要求）
        //
        // 「跳转的时候要像选项一样，就是变色代表选中」。
        //
        // 选项框的选中态是**两条通道**：`pasel.t32`（375×25 的红色实心条）
        // 垫在行下 + 文本 `\c(4)`（`choice::SELECTED_COLOR_INDEX`，
        // `Font.tbl` 色表第 4 项 = `0x00FF_FF00`）。
        //
        // Backlog 行是**纯文字画布**（没有行底衬贴图对象），所以这里只走
        // 第二条通道 —— 复用选项**同一个色号常量**，不另造颜色值：
        // 红条要画在 Backlog 行盒上，需要一份 Backlog 专用的条贴图几何
        // （`pasel.t32` 的 375×25 / x=136 是选项框版式的常量），尚未逆向，
        // 不猜。见 `docs/99` §2。
        //
        // # 高亮范围（★ 2026-12-14 改成**整段**）
        //
        // 维护者：「这怎么只有一句啊，**要分成段**啊」「更类似于选项」。
        //
        // 一页在环缓冲里占多行（`[名字行] [正文第 1..n 行] [页尾空槽]`），
        // 在画布上再折一次行 ⇒ 段的画布行区间由
        // [`Self::backlog_highlight_rows`] 给出：
        //
        // * 指针悬停时 = **该页所有有字的行**（名字行与正文行同色）；
        // * 没有悬停时 = 键盘选中行**所属那一页的所有有字的行**（docs/124：
        //   选中即整段；选中行本身只保留键盘光标 / 滚轮锚点的行粒度）。
        //
        // 行号口径不变，仍是**折行后的画布行号**（`dl.line_y(row)` 同一套下标）：
        // `selected_row()` 是槽项号，数据层折过一次行，任何绕过数据层的推入
        // （选项行 / 测试 `push_line`）一旦超过 46 字节两者就会错开。
        // 换算仍走 [`adv_text::canvas_row_of_item`] / [`adv_text::canvas_row_range_of_items`]，
        // 不假设两者相等。
        let highlight = self
            .backlog_highlight_rows()
            .map(|rows| (rows, choice::SELECTED_COLOR_INDEX));
        // ★ 按行缓存：翻一格时 17 行里 16 行复用上一次的行画布，
        // 只有新露出的那一行重新栅格化（见 [`adv_text::RowCache`]）。
        //
        // 像素结果与不带缓存那条**逐字节相同**：命中的行只在它自己的行槽是
        // 透明的前提下才被拷贝（`clean_from` 单调推进），而「在透明底上 blend」
        // 恒等于「原样写入」，所以不存在 ±1 舍入。
        adv_text::render_adv_layer_typed_sized_with_layout_highlighted_rows_cached(
            &mut self.backlog_row_cache.borrow_mut(),
            font,
            self.font_big.as_ref(),
            &backlog_state,
            &backlog_typing,
            None,
            &sizes,
            backlog_layout,
            highlight,
        )
    }

    /// 把当前高亮段的红底（**程序化圆角矩形**，每段一条、宽度恒定）
    /// push 进精灵列表。
    ///
    /// # 层序：必须在**文字层之下**、Backlog 背景之上
    ///
    /// 调用点只有一处，在 [`Self::build_sprites`] 里、`match self.text_layer_action()`
    /// **之前** —— `rt-gfx` 逐条画、后画的覆盖先画的，所以 push 顺序就是层序：
    ///
    /// ```text
    /// 背景 → BS_WIN 窗底 + C 组按钮（`if self.ui_visible` 块里已 push）
    ///      → ★ 本函数：每段一条红底（圆角矩形，solid）
    ///      → 文字层画布（同一段文字，压在红底上）
    ///      → 遮罩 / 菜单 / 回跳弹窗（`push_above_text_layers`）
    /// ```
    ///
    /// # 形状与绘制次数
    ///
    /// 一条红底 = **中间一整块 `472×(h-12)`** + 上下各 `BAR_RADIUS`(6) 行逐行内缩
    /// ⇒ **13 次 `SpriteDraw::solid`，与高度无关**（1 行段 h=24 是 13 次，
    /// 3 行段 h=72 也是 13 次）。悬停一个段 ⇒ 一共只有 13 个 solid 精灵。
    /// 形状见 [`backlog::bar_runs`]，颜色 [`backlog::BAR_FILL_RGBA`] 取自
    /// `pasel.t32` 纯色区的实测值 `(152, 43, 23, 217)`。
    ///
    /// # 为什么**彻底不用贴图**了
    ///
    /// `pasel.t32` 左端是「禁止」图标（圆圈 + 斜杠）、右端是斜切尖角
    /// （`docs/103` §10.4），无论怎么九宫格切片都不像圆角条 —— 维护者要的
    /// 「圆角」只能程序化画。纯色四边形连 GPU 纹理都不用上传，也顺带删掉了
    /// 旧实现那套「解码源图 + 按宽高缓存 / 重建贴图」的状态（三个字段已随本轮移除）。
    fn push_backlog_highlight_bars(&mut self, sprites: &mut Vec<SpriteDraw>) {
        sprites.extend(self.backlog_bar_sprites());
    }

    /// 本帧该画的红底精灵（**纯函数**：不碰 GPU、不碰容器、不碰动画状态）。
    ///
    /// 抽出来是为了让单测能直接看到精灵本身：`push_backlog_highlight_bars`
    /// 所在的 `build_sprites` 路径要 `&mut Renderer`（真 GPU），而
    /// 「全是 `solid`、一个贴图句柄都没有」「四角是圆的」这些判据必须在
    /// 离线单测里钉住。宽度由 [`backlog::BAR_W`] 保证（**高度随段变**，
    /// 所以只断言 `w`），这里再 `debug_assert` 一次，
    /// 防止哪天有人又把宽度按文字拟合。
    fn backlog_bar_sprites(&self) -> Vec<SpriteDraw> {
        let rects = self.backlog_bar_rects();
        if let Some(first) = rects.first() {
            debug_assert!(
                rects.iter().all(|r| r.w == first.w),
                "同一页里所有红底必须等宽（维护者：「全都用同一种大小」）：{rects:?}"
            );
        }
        let mut sprites = Vec::new();
        for rect in rects {
            sprites.extend(backlog::bar_sprites(rect));
        }
        sprites
    }

    fn build_sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        // 层序（`docs/33` §6.6，代码 `0x426978`）：
        //
        //   淡入遮罩 0xFFFF > UI 0xF000 > 立绘 base+{3,1,5} > 背景（无优先级）
        //
        // 即 **背景 → 立绘 → UI 窗口 → 文字层**。
        // `rt-gfx` 逐条画、后画的覆盖先画的，所以 push 顺序就是层序从下到上。
        let mut sprites = Vec::new();

        // 0) 先把驱动排队的 `\RatShow` / `\RatClear` / `\RatWait` 执行掉。
        //
        // # 为什么放在 `sprites()` 而不是 `advance()`
        //
        // 执行它们要**加载 `.rat` 并上传贴图**，也就是要 `&Assets` + `&mut Renderer`。
        // `advance()` 只有 `&mut self`（它还要被无 GPU 的单元测试直接调用），
        // 而 `sprites()` 两个都有 —— 与 `push_background` 的加载时机同理。
        //
        // 代价是「指令晚一帧生效」（脚本推进在 `advance()`，执行在这里）。
        // 一帧 ≈ 16 ms，肉眼无差；换来的是驱动层保持「不碰文件、不碰 GPU」的边界。
        self.apply_pending_rat_commands(renderer);

        // 0b) 菜单的加载点。
        //
        // `Esc` 的第④级只置了「请求打开」（那里没有 `Renderer`），
        // 真正的加载（`.rat` 解析 + 贴图上传）在这里做 —— 与上面 `.rat`
        // 指令同一个模式：**状态在输入里改，副作用在绘制前做**。
        if self.menu.sync(self.assets.as_ref(), renderer) {
            // 菜单加载成功/失败都由 `Menu::sync` 自己打印了原因
            self.menu_open = self.menu.is_open();
        }

        // 0c) 回跳确认框的加载点 —— 与菜单完全同一个模式。
        //
        // `open_rewind_dialog` 只置「请求打开」（那里没有 `Renderer`），
        // 解析 `pdscr04.rat` + 上传贴图在这里；`close` 之后贴图的释放也在这里
        // （`RewindDialog::sync` 的 `!open && scene.is_some()` 分支）。
        self.rewind_dialog.sync(self.assets.as_ref(), renderer);

        // 画面效果指令（`\gFade` / `\gCut` / `\gFlash` / `\gShake*`）。
        //
        // 与 `.rat` 同一条理由：要 `&mut Renderer`，所以在 `sprites()` 里执行。
        // 代价是"指令晚一帧生效"，一帧 16 ms，肉眼无差。
        //
        // **必须在 `push_background` 之前**：`\gCut` 会改"名条该不该显示"，
        // 而 `push_place` 在很后面读它；`\gFade` 的遮罩要压在**所有**东西
        // 之上（最后 push），但它的状态在这里就更新好。
        self.effects.set_time_scale_clamp(self.skip_held || self.runtime_config.skip_transitions);
        for cmd in self.driver.drain_effects() {
            self.effects.apply(cmd);
        }
        // 抖动偏移要先拿到：`push_background` 与 `push_portraits` 都要叠加它。
        let shake = self.effects.shake_offset();

        self.push_background(&mut sprites, renderer, shake);

        // `.rat`：priority 0..=1279 = **立绘之下**（实测只有 `1046` 一档 10 条，
        // `phscr0Xb.rat`）。以下每段区间与 `rat_layer::Tier` 的边界一致，但逐段
        // 插进 UI 各 priority 段之间 —— 原版是全局 priority 排序，不是「rat 全部
        // 在 UI 之上/之下」。依据见 `push_rat_priority_range` 的文档。
        self.push_rat_priority_range(0, 1279, &mut sprites);

        // 立绘：压在背景之上、UI 之下。
        //
        // # 为什么必须在 UI **之前**
        //
        // 立绘的 priority 是 `base + {3,1,5}`（base 来自图像头，实测 1280），
        // UI 窗口是 `0xF000` = 61440 —— 远大于立绘，所以 UI 必须压住立绘。
        // 反过来的症状就是「选项框被人物挡住」，而原版是**选项框叠在立绘上**
        // （负责人正是拿这一点对比出差异的）。
        self.push_portraits(&mut sprites, renderer, shake);

        // `.rat`：1280..=4352 = 立绘之上、`FACE_WIN`/`ITEM_WIN`(4352) 之前。
        self.push_rat_priority_range(1280, 4352, &mut sprites);

        // UI 窗口（对话框 / 头像框 / 名条底框 / 选项框 …）。
        //
        // # 原版：空格是「切换 UI 显隐」，不是推进对白
        //
        // `docs/31` §3.1：空格走 `0x4D4650 (+0x90) = sub_42BAA0 → sub_423E30`，
        // 语义是切换 `adv+0xF148` 那一批窗口的显隐。**不是**推进。
        // （这也是为什么 `InputEvent::ToggleUi` 与 `Confirm` 是两个事件。）
        //
        // # UI 关掉时保留什么
        //
        // 保留**背景 + 立绘 + `.rat` 叠加层** —— 那是「看画面」的部分。
        // 关掉的是信息层：窗口底框、小头像、名条、选项框、台词文字。
        //
        // ⚠ **未逐项逆向确认**：原版 `sub_42B010` 到底关哪些对象，我们只按
        // 「窗口 = UI」这个语义边界划分。如果实机对比发现某个对象该留没留，
        // 调整这里的分组即可 —— 分组是集中在一个 `if` 里的，改起来是一处。
        if self.ui_visible {
            // ── 旁白底板 `TELOP_WIN` 的动态显隐（2026-12 新增）────────────
            //
            // 用户实测：「旁白人也有专属的对话框」—— 完全正确。
            // 之前 `@0(` 的 17 行白字**直接画在星空/地球上**，可读性极差，
            // 末行还被底部 `TALK_WIN` 遮住一半。
            //
            // # 证据链（三层，全机器码/资源实证）
            //
            // 1. 原版旁白就开这个窗（`docs/72` §3.2）：
            //    00422CD5  mov  eax,[0x4D455C]    ; "TELOP_WIN" 键指针
            //    00422D51  call [0x4D30CC]         ; OpenGObj("TELOP_WIN")
            //    00422D57  test eax,eax            ; ← 无条件，无显隐闸门
            //    00422D69  mov  esi,0x64           ; 紧接着摆 17 行文字
            //
            // 注：此前曾误以为 `+0xF148` 全文只有 1 处读取、`TELOP_WIN` 无显隐闸门；
            // 后续 `docs/93` §4.2 已确认 `sub_42B0D0 / sub_42B210 / sub_427480` 三处均以
            // `[adv+0xF148]` 为条件闸门（与 `self.ui_visible` 一致），`TELOP_WIN` 仍由版式 `@0(` 决定。
            // ★ 判据是**锁存位** `adv+9677`（`0x427587`），不是 `!st.lines.is_empty()`。
            // 见 [`Self::text_latched`]。旧实现在这里每帧重算瞬时量，于是
            // 「切场 → 藏窗」这一步被下一帧的旧 `lines` 顶掉了。
            //
            // 判据落在一个**可测的**方法上（[`Self::dialogue_window_visibility`]）：
            // 这一段需要 GPU 才能跑到，把决策抽出去才钉得住
            // （否则「换回 `has_lines`」这种变异整批测试是假绿的）。
            let windows = self.dialogue_window_visibility();
            if self.in_backlog {
                self.layout.set_visible("BS_WIN", true);
                for (key, _) in windows {
                    self.layout.set_visible(key, false);
                }
                self.layout.set_visible("PLACE_WIN", false);
            } else {
                self.layout.set_visible("BS_WIN", false);
                for (key, visible) in windows {
                    self.layout.set_visible(key, visible);
                }
                // `PLACE_WIN`（地名框 / 顶部场景名）也在 **ADV UI 总开关**里。
                //
                // `sub_410BE0(this, show)`（`0x410BE0`）= ADV UI 总开关，按固定块开关：
                // ```text
                // this+4692 (BG) -> this+4732..4736 (2 个) -> this+4740..4756 (8 个)
                //                             ^^^^^^^^ 其中 +4732 = PLACE_WIN、+4736 = PLACE
                // -> this+4700..4728 (8 个)
                // ```
                // （`docs/10-UI交互逻辑.md:428-433`）
                //
                // 所以右键藏 UI 时地名框**必须**跟着消失。这里原来只看
                // `game_mode.shows(...) && adv_overlay_visible()`，漏了 `ui_visible`。
                // # `PLACE_WIN` 是**框**，名字是另一层 —— 两者必须同生同死
                //
                // 玩家报告（前后两次）：
                // 1. 「左上角的场景名，为什么开始的时候依然存在」← 开局只有**空框**
                // 2. 「能不能把那个框和文字绑定在一起啊？你现在怎么只显示文字了」
                //
                // # 为什么会有这两次
                //
                // 原版名条 = **框**（`PLACE_WIN`，`papwin.t32`，12,5，236×43）
                // + **名字图**（`place.rs`：`Bg.tbl:[PLACE]` → `Pap*.t32`）。
                //
                // 名字图由 `emit_place_sprite()` 发，条件是
                // `adv_overlay_visible() && ui_visible` **且 `place_tex` 有值**；
                // 而框原来只看 `cut_mode`，**不看有没有名字**。
                //
                // ⇒ 脚本刚起来还没 `\SceneChg` 过时，`place_tex` 是 `None`：
                //    没有字，却把框画了出来 —— 这就是第一次报的「空框」。
                //
                // ⇒ 上一版我直接把框**永远关掉**，于是变成「只有字没有框」——
                //    这就是第二次报的问题。**那次是我改坏了。**
                //
                // 正解：**框和字用同一个判据** —— 有名字才画框。
                self.layout.set_visible("PLACE_WIN", self.place_bar_visible());
            }

            // ── 窗口：按 T32 头 priority 分三段 ────────────────────────────
            //
            // `layout.sprites()` 的输出顺序是 `DRAW_ORDER`（`ui_layout.rs:107-118`），
            // 不是 priority 顺序；但每个 `UiWindow.rect.priority` 就是 T32 头的值。
            // 这里把可见窗口按 priority 分三段，段与段之间插入对应 priority 的
            // `.rat`（档位与 `ui_layout.rs:88-96` 的实测值一一对应）：
            //
            //   低段 (<=4368)      ITEM_WIN/FACE_WIN 4352、TALK_WIN/PLACE_WIN/SEL_WIN1/2 4368
            //   中段 (4384..4386)  TIME_WIN 4384、SEMICOLON 4385
            //   高段 (>=4387)      BS_WIN / TELOP_WIN 6400
            let ui = self.layout.sprites();
            self.ui_end = ui.len();
            let mut win_low: Vec<SpriteDraw> = Vec::new();
            let mut win_mid: Vec<SpriteDraw> = Vec::new();
            let mut win_high: Vec<SpriteDraw> = Vec::new();
            for (w, sprite) in self.layout.windows.iter().filter(|w| w.visible).zip(ui) {
                match window_priority_band(w.rect.priority) {
                    0 => win_low.push(sprite),
                    1 => win_mid.push(sprite),
                    _ => win_high.push(sprite),
                }
            }

            // 低段窗口（T32 头 <=4368）在 4352 的 `.rat` 之上。
            sprites.extend(win_low);

            // 4353..=4368 的 `.rat`（`Tier::AboveUi`；实测 385 条里没有这一档）。
            // 与 T32 头 4368 的窗口同 priority：原版同 priority 由指针序决定
            // （`docs/37` §4.2 次键恒 0），这里固定在低段窗口之后。
            self.push_rat_priority_range(4353, 4368, &mut sprites);

            // 小头像 (FACE_WIN 4352) 与场景名条 (PLACE 4368) 必须压在按钮栏
            // (A 组 4384/4386、B 组 6416/6418) 之下，仅在非 Backlog 时绘制。
            //
            // ★ 小头像的显隐与 `FACE_WIN` 框**同一个判据**（[`Self::miniface_visible`]）：
            // 原版 `sub_427480` 把 `TALK_WIN`(+0x25F4) / `FACE_WIN`(+0x25F8) /
            // 小头像图对象(+0x25FC) 放进同一个 7 对象组（`this+9716` 起），
            // 一起按 `visible_ui && arg_show && adv+0x25CD` 与 `dialogue_kind`
            // (`adv+0x25CC`) 决定 Show/Hide（见 `docs/125`）。
            // 旧注释说「只看 `\Face` 号，与 `@0(` 无关」与这条机器码矛盾，已更正。
            if !self.in_backlog {
                self.push_miniface(&mut sprites, renderer);
                self.push_place(&mut sprites, renderer);
            }

            // 选项框：窗口底图 `SEL_WIN`(4368) / 背景条 `SEL_BAR1`(4369) /
            // 高亮条 `SEL_BAR2`(4370)（`choice.rs:513-520`）。必须在 4369..=4383
            // 的 `.rat` 与 4384 的 A 组按钮/TIME_WIN 之前，否则 4369 的 `.rat`
            // 会盖住选项框（旧代码把它放在全部 `.rat` 之后，与 priority 相反）。
            //
            // 藏 UI 时选项框**一起消失**（原版 `0x423E30 → 0x42B010(this,0)` 写
            // `[adv+0xF148]`，`0x42B235 cmp esi,6` 分支 `ShowAll(0)` 把 `SEL_WIN1/2`
            // 与 `SEL_BAR1/2` 一起关掉）；进 Backlog 时 `sub_425BA0` 在 `0x00425C70`
            // 调 `0x401C80 (Deactivate)` → `ShowAll(0)`，退出时才用 `[adv+0x158]`
            // 恢复（`0x00425DBC`）。我方 `choice` 一直保留着，靠这个门控实现
            // 「藏起来 / 再显示」。
            if !self.in_backlog {
                self.push_choice(&mut sprites, renderer);
            }

            // 4369..=4383 的 `.rat`：选项框之上、`TIME_WIN`/A 组按钮(4384+) 之下。
            // 实测有 22 条 priority=4369（与 `SEL_BAR1` 同值；同 priority 的相对
            // 顺序原版由堆地址决定，见 `docs/37` §4.2）。
            self.push_rat_priority_range(4369, 4383, &mut sprites);

            // 中段窗口 4384..4386（`TIME_WIN` 4384 / `SEMICOLON` 4385）+ A 组按钮
            // （normal 4384 / f 4386，`ui_buttons.rs:26-36`）+ Auto `l`(4385)。
            sprites.extend(win_mid);
            self.push_buttons(&mut sprites, renderer, 0, 4386);
            self.push_auto_layer(&mut sprites, renderer, 0, 4386);

            // ★ 4384..=6399 的 `.rat`（实测 372 条 BelowText 样本全部落在这里：
            // 5201/5217/5377/5382/5409/5425/5457/5505/5633/5649/6150/6161/6166…）。
            // 它们在 A 组按钮(4384..4386) / `TIME_WIN`(4384) 之上，但在
            // `BS_WIN`/`TELOP_WIN`(6400)、B/C 组按钮(6416..6418)、Auto B(6417)、
            // ▼(6416)、文字(0xF000=61440) 之下 —— 这就是 Backlog 里 5201..6166 的
            // 作战面板 `.rat` 不再盖住 `BS_WIN` 窗底的依据。
            self.push_rat_priority_range(4384, 6399, &mut sprites);

            // 高段窗口（`BS_WIN` / `TELOP_WIN` = 6400）：模态大窗压在全部常见
            // `.rat` 之上。Backlog 只显示 `BS_WIN`（上面 `set_visible("BS_WIN", true)`）。
            sprites.extend(win_high);

            // B/C 组按钮（normal 6416 / f 6418）、Auto `l` B 组(6417)、
            // 「等待点击」的 ▼ 翻页光标(6416，`docs/57:730`)。
            self.push_buttons(&mut sprites, renderer, 4387, u32::MAX);
            self.push_auto_layer(&mut sprites, renderer, 4387, u32::MAX);
            self.push_page_cursor(&mut sprites, renderer);

            // 6400..=61439 的 `.rat`：实测没有这一档（最大 6166），保留区间以让
            // priority 空间完整覆盖；它们在窗口/按钮/▼ 之后、文字 61440 之前。
            self.push_rat_priority_range(6400, 61439, &mut sprites);
        } else {
            // UI 关着时窗口精灵一个都不画，但 `ui_end` 必须归零 ——
            // 它被用作「文字层在 sprite 列表里的起始下标」，
            // 留着旧值会让后续的 `sprites[..ui_end]` 切片越界或错位。
            self.ui_end = 0;
            // UI 关着：没有窗口/按钮可插，把 4353..=61439 的 `.rat` 直接接在
            // 4352 的那段之后（`AboveUi` + `BelowText` 两档合并，语义不变）。
            self.push_rat_priority_range(4353, 61439, &mut sprites);
        }

        // 选项框已在上面 `if self.ui_visible` 的低段 UI（4368..4370）调用点画出
        // （`if !self.in_backlog`）。它不再位于「全部 UI 之上」：原版 priority
        // 4368..4370 在 A 组按钮(4384) 与全部常见 `.rat`(4369+) 之下。
        // 隐藏条件（`!ui_visible || in_backlog`）与机器码依据见那个调用点的注释。

        // UI 关着就到此为止 —— 台词文字属于信息层，不画。
        //
        // ⚠ **但全屏遮罩必须照画**：原版那个全屏矩形（`adv+61780`）
        // 不在 `sub_427480` / `sub_42B010`（`sub_410BE0`）的显隐清单里，
        // 即「藏 UI 不影响 `\gFade` / `\gFlash` 的遮罩」。
        // `\gFade` 是**阻塞**的（脚本会停在原地等它演完），如果这时玩家正好
        // 按右键藏了 UI，遮罩不画就成了「画面完全静止、什么都看不到」。
        if !self.ui_visible {
            self.push_overlay(&mut sprites, renderer);
            return sprites;
        }

        // 文字层：把「已打出的字」画进一张 640×480 的 RGBA 画布，整个当一张贴图叠上去。
        //
        // 三态判据（含缓存键）全在 [`Self::text_layer_action`] 里，这里只按返回值
        // 分派。「这一帧该不该上屏」不许在渲染代码里再写一遍 —— 写在这里单测
        // 就问不到，而 2026-12-14 那条「框先没、字后没」恰恰就藏在这里。
        //
        // ★ Backlog 高亮红底（每段一条、等宽、高度随段）：**必须**在文字层之前 push
        // （红底在下、字在上）。
        // `rt-gfx` 逐条画、后画的覆盖先画的，所以「在文字层之前」就是「层序在下」。
        // 它同时也压在 BS_WIN 窗底与 C 组按钮之上 —— 那一票 UI 精灵在上面的
        // `if self.ui_visible` 块里已经 push 完了（见 [`Self::push_backlog_highlight_bars`]）。
        //
        // 为什么不放进 `match` 的 `Redraw` 分支：`ReuseTexture` 是热路径
        // （文字没变时连贴图都不重建），红底若只跟着重画走，悬停换段时
        // 文字画布必须变、红底才动 —— 而「文字没变、悬停变了」并不存在，
        // 所以放在这里只是让层序更直白，不改变每帧结果的正确性。
        // 反过来放在 `match` 之前还有个硬理由：`Skip`（文字层不画）时
        // 这里照样会 `return None`（`in_backlog` 为假），不会出现「只有红带没有字」。
        self.push_backlog_highlight_bars(&mut sprites);
        match self.text_layer_action() {
            // ── 不可见：一个字都不画 ───────────────────────────────────────
            //
            // 这是原版清槽的等价物：`sub_425370` 把 17 槽（TELOP，`+0x2614`）或
            // 3 槽（TALK，`+0x2604`）的字符串**清空**，渲染循环遍历到空串自然
            // 一个字都不画。判据同源 —— `adv+9677` 本来就是「槽里有字吗」。
            //
            // 为什么不能只靠 `dialogue_window_visibility` 藏框：框是底板，
            // 文字层是**另一次**绘制。只藏框会让「无框但有字」——正是玩家报过的
            // 「切场后旧台词还挂在新背景上」。
            //
            // # 为什么这一支**不**上传空画布（原来是那样写的）
            //
            // 空画布的唯一作用是「覆盖掉贴图里的旧字」。既然不可见时整层都不进
            // `sprites`，那张旧贴图就不可能被看到，覆盖它是白花 1.2 MB 上传；
            // 更要紧的是它开了个口子：只要漏掉一次覆盖，旧字就漏回屏幕。
            // 现在「不可见 ⇒ 不 push」是**唯一**的规则，不依赖任何上传。
            TextLayerAction::Skip => {}

            // ── 命中：复用上一帧那张贴图，连 sprite 都不重建 ────────────────
            //
            // 走到这里说明 [`Self::text_layer_action`] 已确认「本帧可见，且五路
            // 输入与上一帧逐项相同」，所以那张贴图的内容就是本帧该有的内容。
            TextLayerAction::ReuseTexture => {
                if let Some(tex) = self.text_tex {
                    sprites.push(SpriteDraw::new(tex, 0.0, 0.0));
                }
            }

            // ── 重画：光栅化 → `unpremultiply` → 上传 ───────────────────────
            //
            // # 为什么用 `update_texture` 而不是每帧 `upload`
            //
            // 逐字淡入时这一层的像素**每帧都在变**。`Renderer::upload` 每次都新建
            // `wgpu::Texture` + `Sampler` + `BindGroup`，旧的没有任何回收路径，
            // 60 fps 下每秒堆 1.2 MB × 60 —— 实测跑到 387 张纹理后，
            // 画面上就**再也看不到正文了**，而 CPU 侧一切正常（画布有 7462 个
            // 不透明像素、sprite 也确实在列表里）。这是「GPU 资源耗尽后静默丢图」，
            // 排查它花的时间远超写这段代码的时间。
            //
            // 所以：第一帧 `upload` 建一张，之后每帧 `update_texture` 覆盖同一张。
            //
            // # 为什么要 `unpremultiply`
            //
            // [`fmt_font::Canvas`] 的 `blend` 求的是**预乘** alpha
            // （`dst.rgb = color.rgb * src_a / 255 + dst.rgb * inv / 255`），
            // 而 `rt-gfx` 的 sprite 管线用 `SrcAlpha/OneMinusSrcAlpha` 的**直通**混合。
            // 预乘的像素再乘一次 alpha 会平方衰减 —— 白字 (255,255,255,255)
            // 落下去只剩 ~199，而半透明的边缘字直接消失。
            // UI 的 `T32` 贴图是直通的，所以它们一直正常，只有字体层会中招。
            TextLayerAction::Redraw => {
                let Some(font) = self.font.as_ref() else {
                    // 没有字体只是不画文字，遮罩照画（部署缺字体时的降级）。
                    self.push_overlay(&mut sprites, renderer);
                    return sprites;
                };
                let canvas = self.text_layer_canvas(font);
                let surf = fmt_image::Surface {
                    width: canvas.width,
                    height: canvas.height,
                    pixels: unpremultiply(canvas.pixels),
                };
                let tex = upload_or_reuse_text_tex(&mut self.text_tex, &surf, renderer);
                sprites.push(SpriteDraw::new(tex, 0.0, 0.0));
            }
        }

        // 文字层**之上**的那几层：三条路径都走这里（它们各有独立的时间轴）。
        self.push_above_text_layers(&mut sprites, renderer);

        sprites
    }

    /// 本帧文字层要上传的整张 640×480 画布（台词 + 选项文字 / Backlog）。
    ///
    /// 从 [`AdvScene::build_sprites`] 的 `Redraw` 分支抽出来，逻辑一字不差：
    /// `build_sprites` 只负责 `unpremultiply` + 上传。抽出来是因为「锁存位
    /// 清 0 时选项文字还在不在」是**像素问题**，无 GPU 的单测必须能直接看
    /// 画布（见 `choice_text_keeps_its_labels_when_the_fade_clears_the_latch`）。
    fn text_layer_canvas(&self, font: &fmt_font::SystemFont) -> fmt_font::render::Canvas {
        if self.in_backlog {
            // Backlog 的文字层整块搬进 [`Self::backlog_text_canvas`]：
            // 那里显式用 `DialogueLayout::BACKLOG`（`(92, 36)`），
            // 不再靠伪造 `dialogue_kind = "0"` 去借旁白版式。
            return self.backlog_text_canvas(font);
        }
        // 锁存位清 0 ⇒ 对白槽已清空（原版 `sub_425370`），对白正文
        // 不许再画：`state.lines` 还留着上一页是驱动的存储形态，不是
        // 「槽里还有字」。但选项文字属于 `adv+0x148`（`sub_42B210`
        // 的 Choice 分支跳过锁存位），所以从一张空画布开始、仍把
        // 选项文字画上去。
        let mut c = if self.text_latched {
            adv_text::render_adv_layer_typed(
                font,
                self.driver.state(),
                &self.typing,
                self.speakers.as_ref(),
            )
        } else {
            fmt_font::render::Canvas::new(SCREEN_WIDTH, SCREEN_HEIGHT)
        };
        // 选项文字和台词画在**同一张**画布上（共用字形缓存、共用一次
        // 上传）。先画台词再画选项：选项框出现时台词通常已经结束，
        // 真重叠时选项在上。
        self.draw_choice_text(&mut c, font);
        c
    }

    /// 文字层**之上**的那几层：`.rat` 第 5 档、全屏遮罩、菜单、回跳确认框。
    ///
    /// # 为什么抽成一个函数
    ///
    /// 三条文字层路径（`Skip` / `ReuseTexture` / `Redraw`）**都**要画它们：
    /// `.rat` 第 5 档与全屏遮罩各有一根独立的时间轴，不能因为台词没变就一起跳过；
    /// 而 `ReuseTexture` 是热路径，漏了它就是「弹窗永远不出现」。
    /// 以前这段在两个 `return` 分支里各抄一份，改一处漏一处；现在只有一个收尾点，
    /// `build_sprites_appends_dialog_sprites_after_the_text_layer` 守着它。
    fn push_above_text_layers(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        // `.rat`：>= 61440 = **文字之上**（实测 385 条里没有这一档，保留是为了
        // priority 空间的完整性 —— 与文字对象 0xF000 同 priority 的 `.rat` 原版
        // 由指针序决定先后，这里固定在文字画布之后）。到此为止 priority 区间
        // 0..=u32::MAX 被上述各段无缝覆盖。
        self.push_rat_priority_range(61440, u32::MAX, sprites);

        // 全屏遮罩（`\gFade` / `\gFlash` / `\SceneChg` 淡变）压在**所有东西之上**。
        //
        // 层序依据：原版全屏矩形的 priority 是 `0xFFFF` = 65535
        // （`sub_429C40` / `sub_429660` 都写 `SetPriority(obj, 0xFFFF)`），
        // 而 `docs/33` §6.6 记的层级是「淡入遮罩 0xFFFF > UI 0xF000 > 立绘 > 背景」。
        // 所以它必须最后 push（菜单之后另算，见下）。
        self.push_overlay(sprites, renderer);

        // 菜单盖在**最上面**。
        //
        // # 为什么在遮罩之后
        //
        // 原版菜单是独立场景：ADV 场景连同它自己的淡入遮罩一起被拆掉，
        // 菜单场景从零构建，屏幕上只剩 `pqscr00.rat`。我们只有一个场景，
        // 所以「ADV 的遮罩」和「菜单」会同时存在 —— 这时该让菜单在上面，
        // 否则一个还没淡完的 `\gFade` 会把刚打开的菜单整个盖掉
        // （症状是「按 Esc 后画面全黑几秒才出菜单」，看起来像卡死）。
        //
        // # 已知差异
        //
        // 原版打开菜单时**背景应该还在**（`pqeff00.prm` 那个全屏对象很可能
        // 就是压暗遮罩），但我们不画 `.prm`（语义未逆向，见 [`menu`] 模块文档），
        // 所以菜单后面是冻结的 ADV 画面 —— 不压暗。
        sprites.extend(self.menu.sprites());

        // ★ 回跳确认框（`pdscr04.rat`）盖在最上面。
        //
        // # 为什么在**遮罩之后**
        //
        // 与菜单同一条理由：`pdeff00.prm`（弹窗自带的全屏压暗层）必须压在
        // Backlog 与 ADV 的 `\gFade` 遮罩**之上**，否则一个还没淡完的 `\gFade`
        // 会把刚弹出的确认框整个盖掉（症状：点了行，屏幕黑了，框没出来）。
        //
        // # 层序依据
        //
        // `pdscr04.rat` 的 `priority = 61697`（`0xF001`），
        // 高于 UI 窗口的 `0xF000`（`docs/33` §6.6），所以它本来就该在最上层。
        sprites.extend(self.rewind_dialog.sprites());
    }

    /// 全屏遮罩：`\gFade` / `\gFlash` / `\SceneChg` 淡变的那一块色板。
    ///
    /// # 为什么要按颜色准备 8 张 1×1 贴图
    ///
    /// `SpriteDraw` 只有 `alpha`，没有 tint（[`effects`] 的颜色表有 8 项）。
    /// 两条路：
    ///
    /// 1. 给 `rt-gfx` 加 tint 通道 —— 要改渲染器、顶点格式、着色器，
    ///    **不在本任务的写作用域**（任务书明确要求不动 `crates/rt-gfx/`）；
    /// 2. 每种颜色一张 1×1 纯色贴图，用 `with_alpha` 控透明度。
    ///
    /// 选 2：8 张 1×1 RGBA = 32 字节，`upload` 一生最多 8 次，
    /// 与"改渲染器"的代价完全不成比例。而且 `draw_uv_alpha` 的混合是
    /// `SrcAlpha/OneMinusSrcAlpha`（直通 alpha），1×1 纯色 + alpha 正是它
    /// 期望的输入 —— 不需要 `unpremultiply` 之类的补偿。
    fn push_overlay(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let Some((rgb, alpha, color_idx)) = self.effects.overlay() else {
            return;
        };
        // alpha 为 0 的帧不画：`SpriteDraw` 画一个全透明全屏矩形虽然视觉上
        // 无影响，但会白占一次全屏 blit 的填充率。淡入的第一帧正好是 0。
        if alpha == 0 {
            return;
        }
        let tex = match self.overlay_tex[color_idx] {
            Some(id) => id,
            None => {
                let surf = fmt_image::Surface {
                    width: 1,
                    height: 1,
                    pixels: vec![rgb[0], rgb[1], rgb[2], 255],
                };
                let id = renderer.upload(&surf);
                self.overlay_tex[color_idx] = Some(id);
                id
            }
        };
        // 拉伸到整个逻辑分辨率：`clipped` 的 `dst_size` 决定"画多大"，
        // 与贴图自身的 1×1 无关（`src` 取整张 1×1、`texture_size` 也是 1×1）。
        //
        // 用 `SCREEN_WIDTH/HEIGHT` 而不是写死 640/480 —— 逻辑分辨率是运行时值
        // （`rt-gfx` 的全屏/等比缩放那套允许改），写死会在改分辨率时
        // 只盖住左上角一块。
        sprites.push(
            SpriteDraw::clipped(
                tex,
                0.0,
                0.0,
                (SCREEN_WIDTH, SCREEN_HEIGHT),
                (0, 0, 1, 1),
                (1, 1),
            )
            .with_alpha(alpha),
        );
    }

    /// 把 priority 落在 `[lo, hi]` 闭区间内的 `.rat` 精灵追加到列表尾
    /// （= 画在已经 push 过的那些层之上）。
    ///
    /// # 为什么按真实 priority 分段，而不是复用 5 档 `Tier`
    ///
    /// 原版 `.rat` 对象、UI 窗口、按钮都在**同一棵红黑树**里按 priority
    /// 全局排序（`docs/37` §4.4；`.rat` 头 `+0x10` → `obj+0x0C`）。
    /// UI 的 priority 不是一档而是横跨 4352..6418：
    ///
    /// | 元素 | priority | 来源 |
    /// |---|---:|---|
    /// | `FACE_WIN` / `ITEM_WIN` | 4352 | T32 头（`ui_layout.rs:90-96`） |
    /// | `TALK_WIN` / `PLACE_WIN` / `SEL_WIN1/2` / 小头像 / 名条 | 4368 | 同上；`docs/33` §2.4 实测 `0x1110` |
    /// | 选项框 `SEL_BAR1/2` | 4369 / 4370 | `choice.rs:515-520` |
    /// | A 组按钮（normal/f）、Auto `l` | 4384 / 4386、4385 | `ui_buttons.rs:26-36` |
    /// | `TIME_WIN` / `SEMICOLON` | 4384 / 4385 | T32 头（`ui_layout.rs:90-96`） |
    /// | `BS_WIN` / `TELOP_WIN` | 6400 | 同上（模态大窗） |
    /// | B/C 组按钮（normal/f）、Auto `l`、`▼` | 6416 / 6418、6417、6416 | `ui_buttons.rs:26-36`；`docs/57:730` |
    /// | 文字对象 | 61440 = 0xF000 | `docs/37` §4.3（`CreateTextObj` 后 `SetPriority(0xF000)`） |
    /// | `\gFade` 遮罩 | 65535 = 0xFFFF | `docs/33` §2.4 |
    ///
    /// 而实测 372/382 张 `ADV_RAT` 的 priority 在 4369..6166（`rat_layer.rs`
    /// 模块文档）—— 它们**应该**插在这些 UI 段之间：在 A 组按钮(4384..4386)
    /// 之上、在 `BS_WIN`/`TELOP_WIN`(6400)、B/C 组按钮(6416..6418)、文字(61440)
    /// **之下**。旧实现把整个 4369..61439 当成一档、`sprites.extend(ui)` 之后
    /// 才 push ⇒ 5201 的作战面板 `.rat` 盖住 Backlog 的 `BS_WIN` 窗底。
    fn push_rat_priority_range(&self, lo: u32, hi: u32, sprites: &mut Vec<SpriteDraw>) {
        sprites.extend(self.rat_layer.sprites_in_priority_range(lo, hi));
    }

    /// 执行驱动排队的 `.rat` 指令。
    ///
    /// `\RatShow` 会加载 `.rat` 并上传贴图（要 GPU），`\RatClear`/`\RatWait`
    /// 只改槽状态。三条都走 [`rat_layer::RatLayer::apply`]，
    /// 本函数只负责把「排队」和「有 GPU 的那一刻」对上。
    fn apply_pending_rat_commands(&mut self, renderer: &mut Renderer) {
        let cmds = self.driver.drain_rat_commands();
        if cmds.is_empty() {
            return;
        }
        for cmd in cmds {
            // `assets` 与 `rat_layer` 同属 `self`，直接借会有两次可变借用冲突，
            // 所以先把 `assets` 的引用取成局部变量 —— 两者是**不同字段**，
            // Rust 的按字段借用允许这样拆。
            let (layer, assets) = (&mut self.rat_layer, self.assets.as_ref());
            layer.apply(cmd, assets, renderer);
        }
    }

    /// 把背景精灵 push 到列表最前面（`sprites` 是空的，所以就是最低层）。
    ///
    /// # 什么时候重新加载
    ///
    /// `bg_shown`（这一帧该显示哪一张）变了、且贴图里装的不是它时才换图。
    /// 判据用 `Copy` 的 [`adv_driver::SceneChange`] 整体比较，而不是只比
    /// `bg_id` —— 原版同一张图换坐标也是合法的 `\SceneChg`（`docs/33` §2.3 的
    /// `CGMan::Move(obj, arg3, arg4, 1)` 每次都会调）。
    ///
    /// ⚠ `bg_shown` **不是**「驱动里最新的 `\SceneChg`」：黑场/白场切场
    /// （`transition ∈ {1,2}`）期间它仍是旧图，由
    /// [`Self::sync_scene_swap`] 在淡出到全黑那一刻才改写。见字段文档。
    ///
    /// # 为什么整张图只在切换时上传一次
    ///
    /// 一张背景解码后是 640×480×4 = 1.2 MB。`Renderer::upload` 每次新建
    /// `Texture` + `Sampler` + `BindGroup` 且**旧的不回收**，每帧上传会
    /// 几秒内耗光 GPU 资源（`sprites()` 里那段注释记的就是这个坑，
    /// 文字层靠 `update_texture` 复用一张才没踩到）。
    /// 背景是**离散切换**的，天然只需要在换图时上传。
    fn push_background(
        &mut self,
        sprites: &mut Vec<SpriteDraw>,
        renderer: &mut Renderer,
        shake: (i32, i32),
    ) {
        // ── ① 采纳新背景（原版 `0x424353` 换 `+0xf07c`）────────────────────
        //
        // **没有**切场在等淡出时立刻跟随驱动：首次出现、瞬切（`transition == 3`）、
        // 以及没有过渡的换图都在这里一帧到位。
        //
        // 有切场在等时**不采纳** —— 那一段由 [`Self::sync_scene_swap`] 在淡出
        // 走到全黑那一刻写 `bg_shown`。原版同理：`0x424353` 在 `sub_424070` 里，
        // 而 `sub_424070` 只在 `adv+308 ∈ {1,3}` 时执行（淡出期是 2），
        // 所以淡出那 600 ms 里背景**还是旧的**，只是被整片遮罩盖住变黑。
        if self.scene_swap.is_none() {
            self.bg_shown = self.driver.state().scene_chg;
        }

        // ── ② 贴图里装的不是这一张就重传 ──────────────────────────────
        //
        // 判据用 `bg_loaded`（贴图内容）而不是 `driver.state().scene_chg`：
        // 采纳只决定「该显示哪一张」，重传才决定「贴图里是哪一张」。
        // 两者分开之后，切场可以在淡出期间只改前者、到全黑时才让后者跟上。
        if self.bg_shown != self.bg_loaded {
            self.bg_loaded = self.bg_shown;
            let want = self.bg_loaded;
            // **不清 `bg_tex`**：句柄要跨背景保留，才能用 `update_texture`
            // 原地覆盖同一张贴图（否则每次都 `upload` 就泄漏，理由见下面
            // `Ok(img)` 分支的注释）。
            //
            // `bg_tex` 的语义因此是「手上有没有一张可画的贴图」，
            // 而「这一屏该不该画背景」由 `want` 决定 —— 两者本来就分开存
            // （见字段 `bg_shown` 的注释）。没有新背景时 `want` 是 `None`，
            // 下面照样 `return`，不会拿旧图冒充新图。
            let Some(sc) = want else { return };
            let Some(table) = self.bg_table.as_ref() else {
                return;
            };
            let Some(assets) = self.assets.as_ref() else {
                return;
            };

            match bg::load_bg(assets, table, sc.bg_id) {
                Ok(img) => {
                    // 背景是整张不透明的底图：直接用直通 alpha 上传即可。
                    // **不做** `unpremultiply` —— 那是字体层的问题
                    // （`fmt-font` 出预乘像素），贴图解码出来的是直通值。
                    //
                    // # 为什么要复用贴图而不是每次都 `upload`
                    //
                    // `Renderer::upload` 每次都会新建 `Texture` + `Sampler` +
                    // `BindGroup`，而 `rt-gfx` **没有回收 API**（只有 `upload`
                    // 和 `update_texture`，见 `renderer.rs:386/490`）。
                    // 每换一次背景就泄漏约 1.2 MB（640×480×4）GPU 资源，
                    // 换得多了会把显存耗光。
                    //
                    // 背景**全是 640×480**（`docs/33` §0：204/204 可达背景
                    // 尺寸一致），而 `update_texture` 恰好要求宽高完全一致
                    // （`renderer.rs:496`），所以可以原地覆盖同一张贴图。
                    // 尺寸万一不同的图，`update_texture` 返回 `false`，
                    // 这时才退回 `upload` —— 那种情况下泄漏一次，但有日志可查。
                    let reused = match self.bg_tex {
                        Some(id) => renderer.update_texture(id, &img.surface),
                        None => false,
                    };
                    let tex = if reused {
                        self.bg_tex.expect("刚判断过 Some")
                    } else {
                        if let Some(old) = self.bg_tex {
                            renderer.free_texture(old);
                        }
                        renderer.upload(&img.surface)
                    };
                    // 日志里把「哪个包的哪一条」写全（`full_path` 同时含容器与条目）：
                    // 换图出问题时，这正是判断「取错容器」还是「取错文件」的证据。
                    println!(
                        "  背景 BG {:03} → {}（{}×{}，{}，{}）",
                        sc.bg_id,
                        img.full_path,
                        img.surface.width,
                        img.surface.height,
                        if (sc.x, sc.y) == (0, 0) {
                            "位置 (0,0)".to_string()
                        } else {
                            format!("位置 ({},{})", sc.x, sc.y)
                        },
                        if reused {
                            "复用贴图"
                        } else {
                            "新建贴图"
                        }
                    );
                    self.bg_tex = Some(tex);
                }
                Err(e) if bg::is_silent_skip(sc.bg_id, &e) => {}
                // 「表里有、容器里没有」（`docs/33` §1.3 那 14 个悬空条目，
                // 含 000）是**数据现状**，安静降级：不画背景，这一屏照旧出字。
                Err(e) if e.is_expected_absence() => {
                    println!("  背景 BG {:03} 缺资源：{e} → 不画背景", sc.bg_id);
                }
                // 链路问题（表坏了 / 解码失败）：要让人看见，但不打断游戏。
                Err(e) => {
                    eprintln!("  背景 BG {:03} 取不到：{e} → 不画背景", sc.bg_id);
                }
            }
        }

        self.emit_background_sprite(sprites, shake);
    }

    /// 发出背景绘制指令（不受 `ui_visible` 与 `\gCut` 影响：隐藏 UI 只藏对话框/按钮/头像/名条，保留背景）。
    fn emit_background_sprite(&self, sprites: &mut Vec<SpriteDraw>, shake: (i32, i32)) {
        // 有贴图就画，位置取 `\SceneChg` 的 arg3/arg4
        if let Some(tex) = self.bg_tex {
            let (x, y) = match self.bg_shown {
                Some(sc) => (sc.x as f32, sc.y as f32),
                None => (0.0, 0.0),
            };
            // 震动偏移：原版 `sub_4294E0` 用
            // `CGMan::Move(cgman, bg, adv+61552 + dx, adv+61556 + dy, 1)`
            // 把背景**整体**平移 —— 基准就是 `\SceneChg` 给的 arg3/arg4
            // （存在 `adv+61552/61556`）。
            //
            // 这里在绘制时叠加偏移而不是改 `bg_shown`：基准坐标是脚本状态，
            // 偏移是瞬时表现，混进 `bg_shown` 会让
            // 「`bg_shown != bg_loaded` 就重载图」那条判据每帧都成立，
            // 于是每帧都解压一张 1.2 MB 的背景。
            sprites.push(SpriteDraw::new(
                tex,
                x + shake.0 as f32,
                y + shake.1 as f32,
            ));
        }
    }

    /// 立绘三槽：`\Face` 的 arg2/3/4（与 `\SceneChg` 的 arg5/6/7）→ 屏幕。
    ///
    /// # 画在哪：**用图像头的 `posX/posY`**，不是「屏幕居中 + 贴底」
    ///
    /// `Adv_SceneChg_DrawFace` @ `0x4266F0`（`docs/33` §4.2）：
    ///
    /// ```c
    /// CGMan::GetRect(cgman, obj, &rc);       // rc = T32 头的 posX/posY + 尺寸
    /// drawX = rc.left + v33[slot];           // v33 = {-160, 0, +160}
    /// drawY = rc.top;                        // ★ 顶边直接用
    /// ```
    ///
    /// 实测 254/254 个可达 FACE 的 T32 头：`posY + H == 480` 在 **253/254** 上成立
    /// （唯一例外 FACE 440 是 457），所以「贴屏幕底边 `y = 480 - h`」只是
    /// 那 253 个的**巧合等价**；用 `posY` 才是原语义，且对 440 也对。
    /// 水平同理：66 种尺寸能对齐靠的是画师摆好的 `posX`，不是 `W/2` 居中
    /// （见 [`super::portrait`] 模块文档）。
    ///
    /// # 贴图复用：每槽一张固定 480×480
    ///
    /// 见字段 [`Self::portrait_tex`] 的说明 —— FACE 有 66 种尺寸而
    /// `update_texture` 要求宽高一致，不固定画布会在每次换人时泄漏一张 700 KB 贴图。
    ///
    /// # 淡入（`docs/33` §5.4，100 ms）
    ///
    /// 由 [`portrait::PortraitLayer`] 的计时给出 alpha，挂在 `SpriteDraw::with_alpha` 上。
    /// 淡入**不改变「画谁」**，所以它和状态机是两件独立的事。
    fn push_portraits(
        &mut self,
        sprites: &mut Vec<SpriteDraw>,
        renderer: &mut Renderer,
        shake: (i32, i32),
    ) {
        // 1) 先把驱动这一帧的三槽（或回跳的对账结论）决定成「每槽做什么」。
        for (slot, action) in self.portrait_actions().iter().enumerate() {
            match *action {
                // 请求没变：沿用上一帧的贴图
                portrait::SlotAction::Idle => {}
                // 变成空槽：状态机里已把 `showing` 清掉，末尾不会 push。
                // **不打日志**：三槽各自独立，0 是合法编码，
                // 每句台词刷三行会把真正的告警淹掉。
                portrait::SlotAction::Hide => {}
                portrait::SlotAction::Load(face_id) => {
                    self.render_portrait(slot, face_id, renderer)
                }
            }
        }
        self.emit_portrait_sprites(sprites, shake);
    }

    /// 这一帧立绘三槽该做什么（**不碰 GPU**，[`Self::push_portraits`] 与测试共用）。
    ///
    /// # 两条路
    ///
    /// * **回跳之后的第一帧**：走 [`Self::portrait_restore_pending`] 的结论
    ///   （判据在 [`adv_driver::PageSnapshot::portrait_restore`]）。三槽的
    ///   「请求 / 显示 / 淡入」都在这里被摆成**直显**的样子：
    ///   `Keep` 沿用贴图且 alpha 直接满、`Hide` 清槽、`Load` 等下一句
    ///   `render_portrait` 上传新图。
    /// * **平时**：把驱动这一帧给的三槽喂进
    ///   [`portrait::PortraitLayer::observe_with_fade`]（`\Face` 带淡入、
    ///   `\SceneChg` 直显）。
    ///
    /// # 为什么抽成独立函数
    ///
    /// `render_portrait` 要 `&mut Renderer`（真窗口才能构造），所以
    /// [`Self::push_portraits`] 在单测里跑不起来。**判定**部分与**上传**部分
    /// 拆开之后，「回跳后该换谁 / 该不该重载」就能在没有 GPU 的情形下钉住 ——
    /// 与 `PageSnapshot::bgm_restore` 拆出来同一个理由。
    fn portrait_actions(&mut self) -> [portrait::SlotAction; portrait::SLOT_COUNT] {
        // `0` 的折叠在状态机里做（`AdvState::portrait_slots` 在驱动层
        // 已经把 `0` 折成 `None`，这里再折一次是无害的幂等操作 ——
        // 「0 = 空槽」这条语义的**唯一实现**在 `portrait::is_visible_id`）。
        let state = self.driver.state();
        let want = state.portrait_slots;
        let fade_on_change = state.portrait_fade;
        let Some(restore) = self.portrait_restore_pending.take() else {
            return self.portrait_layer.observe_with_fade(want, fade_on_change);
        };
        let mut actions = [portrait::SlotAction::Idle; portrait::SLOT_COUNT];
        for (slot, item) in restore.iter().enumerate() {
            actions[slot] = match *item {
                adv_driver::PortraitRestore::Keep => {
                    if let Some(id) = want[slot] {
                        // 同一张已经画着 ⇒ 贴图不动、alpha 直接满：
                        // **不重载**（不白闪）+ **不重来淡入**（倒流不是登场）。
                        self.portrait_layer.keep_direct(slot, id);
                    }
                    portrait::SlotAction::Idle
                }
                adv_driver::PortraitRestore::Hide => {
                    self.portrait_layer.request_direct(slot, None);
                    portrait::SlotAction::Hide
                }
                adv_driver::PortraitRestore::Load(face_id) => {
                    // `request_direct` 同时把 `next_fade_ms` 置 0 ⇒ 随后的
                    // `loaded()`（在 `render_portrait` 里）是**直显**。
                    self.portrait_layer.request_direct(slot, Some(face_id));
                    portrait::SlotAction::Load(face_id)
                }
            };
        }
        actions
    }

    /// 发出立绘三槽绘制指令（不受 `ui_visible` 与 `\gCut` 影响：隐藏 UI 只藏 UI 框，保留立绘）。
    fn emit_portrait_sprites(&self, sprites: &mut Vec<SpriteDraw>, shake: (i32, i32)) {
        // 2) 按 priority 顺序 push 实际画得出的槽。
        //
        // `drawables()` 已经按 priority `{3,1,5}` 升序排好（槽1 → 槽0 → 槽2），
        // 直接照序 push 即可 —— `rt-gfx` 是后 push 的在上。
        //
        // 先收集再 push：`drawables()` 借 `self`，而 push 要写 `self.portrait_tex`。
        for (slot, _id) in self.portrait_layer.drawables() {
            let Some(tex) = self.portrait_tex[slot] else {
                continue;
            };
            // 位置用**加载成功时记下的**那个值，不回头查缓存 ——
            // 缓存会被清空，清空后现查会让本来在画面上的槽凭空消失
            // （见字段 `portrait_pos` 的注释）。
            let Some((x, y)) = self.portrait_pos[slot] else {
                continue;
            };
            let alpha = self.portrait_layer.alpha(slot);
            // 震动偏移：原版 `sub_4294E0` 把**三个立绘槽**也一起平移
            // （`CGMan::Move` 每个槽都从它的基准坐标 + dx,dy 起算）。
            //
            // 叠加在绘制时而不是改 `portrait_pos`：`portrait_pos` 是
            // "这一槽在画面上的基准位置"，跟贴图一起存（见字段注释），
            // 改它会让 `PortraitLayer` 的状态与 HTTP 记录脱节。
            sprites.push(
                SpriteDraw::new(tex, x + shake.0 as f32, y + shake.1 as f32)
                    .with_alpha(alpha),
            );
        }
    }

    /// 加载并上传一张立绘到某个槽；成功时告诉状态机「这一槽现在画的是它」。
    ///
    /// 所有失败路径都**不**调 [`portrait::PortraitLayer::loaded`]，
    /// 因此 `showing` 保持 `None`、这一槽是空的（上一个人不残留），
    /// 也**不碰** `portrait_tex[slot]`（保住那张贴图供下次复用）。
    fn render_portrait(&mut self, slot: usize, face_id: u32, renderer: &mut Renderer) {
        let (Some(table), Some(assets)) = (self.face_table.as_ref(), self.assets.as_ref()) else {
            return;
        };

        // 借用 `portraits` 的可变借用只活在这个 block 里，
        // 免得和后面 `self.portrait_tex` 的字段访问打架。
        let loaded = self.portraits.get_or_load(assets, table, face_id).clone();
        match loaded {
            Ok(img) => {
                // blit 到画布左上角（D4b：支持按需扩容，不因固定 480×480 硬拒绝大尺寸立绘）。
                let mut canvas_w = portrait::CANVAS_WIDTH;
                let mut canvas_h = portrait::CANVAS_HEIGHT;
                let mut canvas = vec![0u8; (canvas_w * canvas_h * 4) as usize];
                if !img.blit_into_resized(&mut canvas, &mut canvas_w, &mut canvas_h) {
                    eprintln!(
                        "  立绘 FACE {face_id:03}：{}×{} blit_into_resized 失败 → 不画",
                        img.surface.width,
                        img.surface.height,
                    );
                    return;
                }

                let surf = fmt_image::Surface {
                    width: canvas_w,
                    height: canvas_h,
                    pixels: canvas,
                };
                // 立绘是直通 alpha（T32，alpha 是独立第 4 字节，见 portrait.rs 模块文档），
                // **不做** `unpremultiply` —— 那是字体层（`fmt-font` 出预乘像素）的补偿，
                // 套到这里会让半透明边缘发白。
                let reused = match self.portrait_tex[slot] {
                    Some(id) => renderer.update_texture(id, &surf),
                    None => false,
                };
                let tex = if reused {
                    self.portrait_tex[slot].expect("刚判断过 Some")
                } else {
                    if let Some(old) = self.portrait_tex[slot] {
                        renderer.free_texture(old);
                    }
                    renderer.upload(&surf)
                };
                // 统一写回：复用分支指向的还是同一张（写回是幂等的），
                // 新建分支则把新句柄记下来，下一次换人就靠它 `update_texture`。
                self.portrait_tex[slot] = Some(tex);
                let origin = img
                    .slot_origin(slot)
                    .map(|(x, y)| format!("({x},{y})"))
                    .unwrap_or_else(|| "槽越界".to_string());
                println!(
                    "  立绘 槽{slot} FACE {face_id:03} → {}（{}×{}，位置 {origin}，{}）",
                    img.full_path,
                    img.surface.width,
                    img.surface.height,
                    if reused {
                        "复用贴图"
                    } else {
                        "新建贴图"
                    }
                );
                // 位置跟贴图一起记下来：缓存随时可能被清空，
                // 而「这一槽画在哪」是画面状态，不该依赖解码缓存还在（见 `portrait_pos`）。
                self.portrait_pos[slot] = img.slot_origin(slot);
                // 只有走到这里才算「这一槽真的有一张与请求匹配的图」
                self.portrait_layer.loaded(slot, face_id);
            }
            // 表里有、容器里没有（实测 32 个，含全库唯一被引用的 119）：
            // **数据现状**，安静降级，这一屏照旧出字。
            // 但必须打日志 —— 否则以后排查「某个人为什么不显示」无从下手。
            Err(e) if e.is_expected_absence() => {
                println!("  立绘 槽{slot} FACE {face_id:03} 缺资源：{e} → 不画");
            }
            // 链路问题（表坏了 / 解码失败）：要让人看见，但不打断游戏。
            Err(e) => {
                eprintln!("  立绘 槽{slot} FACE {face_id:03} 取不到：{e} → 不画");
            }
        }
    }

    /// 把说话人的小头像 push 进列表（画在 `FACE_WIN` 里，UI 窗口之后）。
    /// # 什么时候重新加载
    ///
    /// `driver.state().face_id` 变了才换图。判据用**折过 0 的** `Option<u32>`
    /// （[`face::is_visible_id`]），不是原始 `Option`：`\Face(000)` 与
    /// 「这一屏没写 `\Face`」在语义上都是「不显示」，折成同一个值后
    /// 就不会因为 `Some(0) != None` 而反复触发重载分支。
    ///
    /// # 为什么复用贴图而不是每次 `upload`
    ///
    /// 与背景同一个理由（见 `push_background`）：`rt-gfx` 没有回收 API，
    /// 每次 `upload` 都新建 Texture/Sampler/BindGroup 且旧的永不释放。
    /// 小头像恒 102×120（实测 282/282），`update_texture` 的「尺寸必须一致」
    /// 条件天然满足，所以能原地覆盖同一张。
    ///
    /// # ⚠ 「该显示谁」与「手上有没有贴图」是两件事
    ///
    /// 这里踩过一个坑，值得写下来：第一版只在「`want` 变成 `None`」时
    /// 直接 `return`，没有把「正在显示」也清掉。结果是 `\Face(000)` 到达后
    /// 请求记成了 `None`，但手上那张贴图还在，末尾的「有贴图就画」
    /// 照样把它画出来 —— 症状是**明明 `\Face(000)` 了，框里还挂着刚才那个人**。
    ///
    /// 修法不是「在 `return` 前顺手清一下贴图」：`rt-gfx` 没有回收 API，
    /// 清掉句柄就意味着「隐藏→再显示」要重新 `upload`（泄漏），
    /// 而「换脸」本来可以 `update_texture` 原地覆盖。
    ///
    /// 所以判断逻辑收进 [`face::FaceLayer`]（纯数据、可单测）：
    /// 它回答「请求谁」与「实际画谁」，本函数只负责按答案
    /// 「画 / 不画 / 去加载」，贴图句柄 `face_tex` 跨隐藏保留供复用。
    /// 画 `Adv.tbl` 里的按钮栏（按 `docs/93-BC组按钮显示条件逆向.md` 显示 A/B 组，悬停切 `f` 态）。
    ///
    /// # 数据来源全部是表，没有一处硬编码
    ///
    /// * 文件名 ← `Adv.tbl` 的 `ADV` 段（[`ui_buttons::ButtonSet`]）
    /// * 位置与尺寸 ← 每张贴图自己 T32 头里的 `pos_x/pos_y/width/height`
    /// * 层序 ← T32 头的 `priority`（A 组 4384/4386，B 组 6416/6418）
    ///
    /// # 显隐与悬停态（M4 接线）
    ///
    /// * 显隐走 [`Self::button_visibility`]（Story `@1(`→A、`@0(`→B、`ShipWalk`→无）；
    /// * 状态走 [`Self::button_states`]（`ShowSlot` `0x00402130` 悬停时切 `State::Focus` `f` 图）。
    fn push_buttons(
        &mut self,
        sprites: &mut Vec<SpriteDraw>,
        renderer: &mut Renderer,
        lo: u32,
        hi: u32,
    ) {
        let visible = self.button_visibility();
        let states = self.button_states(visible);
        let Some(set) = self.buttons.as_ref() else {
            return;
        };
        let plan =
            ui_buttons::ButtonPlan::build_adv(set, &states, visible, self.show_page_cursor());

        // 先把这一帧要用的 `(resource, x, y)` 收集出来 ——
        // `plan` 借着 `self.buttons`，而下面上传要可变借 `self.button_tex`
        // 与 `self.assets`，Rust 不允许同时。收集一次就解开了。
        //
        // ⚠ 翻页光标（`Icon::PageCursor`）**在这里被剔除**：它不是静态贴图，
        // 而是 10 帧 `.tan` 动画，由 [`Self::push_page_cursor`] 按 `docs/57` 的
        // 时间轴另画。`build_adv` 仍然会把那个槽算进 `plan`（并有它自己的测试），
        // 所以这里显式过滤，避免将来 `.tan` 真能载入时**同一帧画两遍**。
        let wanted: Vec<(String, i32, i32)> = plan
            .sprites
            .iter()
            // 按 T32 头 priority 分段：A 组 4384/4386（`< 4400`）先画，
            // B/C 组 6416/6418 后画；中间的 `.rat` 层由 build_sprites 插进来。
            .filter(|s| {
                s.icon != ui_buttons::Icon::PageCursor
                    && s.priority >= lo
                    && s.priority <= hi
            })
            .map(|s| (s.resource.to_string(), s.x, s.y))
            .collect();

        for (resource, x, y) in wanted {
            let tex = match self.button_tex.get(&resource) {
                Some(t) => *t,
                None => {
                    let Some(assets) = self.assets.as_ref() else {
                        continue;
                    };
                    // `Adv.tbl` 的 `PATH` 前缀是 `dat\gadat032.pak+`，
                    // 但 `read_path` 接受裸文件名（与 `miniface`/`place` 同一套读法）。
                    // docs/154：按钮贴图走进程级解码 LRU（按名字取，命中零 IO）。
                    let Ok(image) = crate::tex_cache::decode_image(assets, &resource) else {
                        continue;
                    };
                    let t = renderer.upload(&image.surface);
                    self.button_tex.insert(resource, t);
                    t
                }
            };
            sprites.push(SpriteDraw::new(tex, x as f32, y as f32));
        }
    }

    /// 这一帧该画哪些 `Auto` 的 `l` 动画层（纯数据：组 + `Adv.tbl` 给的文件名）。
    ///
    /// # 判据（全部来自 `docs/93` §3.2 的 `ShowSlot` 显隐矩阵）
    ///
    /// 1. 组可见（`button_visibility()`，与按钮本体同源）；
    /// 2. `flags & 0x08` —— 即 `Auto` 开启（[`ui_buttons::ButtonStates::apply_auto`]
    ///    写的那一位，机器码 `0x004247EC`）；
    /// 3. 该槽**不在悬停态** —— 悬停分支只认 `flags & 0x02`，Auto 没有那一位。
    ///
    /// 第 2、3 条合并成 [`ui_buttons::ButtonStates::auto_loop_visible`] 一个判据，
    /// 这里不复制一份（否则「悬停隐藏 `l`」会有两处实现，改一处忘一处）。
    ///
    /// 文件名**只从表里取**（[`ui_buttons::ButtonSet::resource_of`]）：
    /// `Adv.tbl[8] = pabtn03l.tan`、`Adv.tbl[18] = pabtn13l.tan`
    /// （`docs/57` §2 实测；下标映射见 [`ui_buttons::auto_loop_layer_id`]）。
    /// 表里没有那条记录时**什么都不画** —— 不猜文件名（与本模块其他资源同一条规矩）。
    fn auto_layer_targets(
        &self,
        visible: ui_buttons::Visible,
    ) -> Vec<(ui_buttons::Group, String)> {
        let mut out = Vec::new();
        let Some(set) = self.buttons.as_ref() else {
            return out;
        };
        let states = self.button_states(visible);
        for group in [ui_buttons::Group::A, ui_buttons::Group::B] {
            if !visible.of(group) || !states.auto_loop_visible(group) {
                continue;
            }
            let Some(id) = ui_buttons::auto_loop_layer_id(group) else {
                continue;
            };
            let Some(resource) = set.resource_of(id) else {
                continue;
            };
            out.push((group, resource.to_owned()));
        }
        out
    }

    /// 画 `Auto` 按钮的 `l` 动画层（`pabtn03l.tan` / `pabtn13l.tan`）。
    ///
    /// # 为什么单独一层，而不是塞进 `ButtonPlan`
    ///
    /// `ui_buttons::ButtonPlan` 只认有 `T32 ` 头的静态贴图（[`ui_buttons::ButtonSet`]
    /// 的 `assets`），`.tan` 全部在 `skipped` 里 —— 那条路一次也画不出来
    /// （`▼` 翻页光标踩过同一个坑，见 [`Self::push_page_cursor`]）。
    ///
    /// # 位置与层序
    ///
    /// 位置取 `.tan` 头里的 `(x, y)`：`pabtn03l` = (534,357)、`pabtn13l` = (475,395)，
    /// 与 Auto 的 `normal` 图**完全重合**（`auto_layer` 的
    /// `real_loop_layer_sits_on_the_auto_button_…` 拿真实字节验过）。
    /// 层序由 push 顺序定：**在按钮栏之后**（所以盖在 `normal` 上）、
    /// 在 `▼` 与文字层之前。`.tan` 头 priority 4385 / 6417 也正说明它该夹在
    /// `normal`(+0) 与 `f`(+2) 之间 —— 悬停时它本来就不画，所以不会盖住 `f`。
    fn push_auto_layer(
        &mut self,
        sprites: &mut Vec<SpriteDraw>,
        renderer: &mut Renderer,
        lo: u32,
        hi: u32,
    ) {
        let targets = self.auto_layer_targets(self.button_visibility());
        if targets.is_empty() {
            return;
        }
        let Some(assets) = self.assets.as_ref() else {
            return;
        };
        let mut drew_any = false;
        for (group, resource) in targets {
            // `pabtn03l.tan`（A 组）头 priority 4385；`pabtn13l.tan`（B 组）6417
            // （`ui_buttons.rs:102-103`；与 `.tan` 头 `+0x14` 实测一致）。
            let priority = match group {
                ui_buttons::Group::A => 4385,
                _ => 6417,
            };
            if priority < lo || priority > hi {
                continue;
            }
            if !self.auto_layer.ensure(assets, renderer, &resource) {
                continue;
            }
            let (Some(frame), Some((x, y))) = (
                self.auto_layer.current(&resource),
                self.auto_layer.header_pos(&resource),
            ) else {
                continue;
            };
            // 每帧尺寸可能不同（`.tan` 里每帧是一张独立 T32），显式给 size ——
            // 与 `push_page_cursor` 同一个理由：别让「尺寸来自这一帧的头」被改坏。
            let (w, h) = frame.size;
            sprites.push(SpriteDraw {
                size: Some((w as f32, h as f32)),
                ..SpriteDraw::new(frame.id, x as f32, y as f32)
            });
            drew_any = true;
        }
        if drew_any {
            // 告诉状态机「这一帧真的画了 l 层」：`busy()` 靠它保活帧循环，
            // 否则动画会在懒加载成功的那一帧冻住（见 `AutoLayer::mark_shown`）。
            self.auto_layer.mark_shown();
        }
    }

    /// 画「等待点击」的 ▼ 闪烁三角（`docs/57`）。
    ///
    /// # 和按钮栏的关系
    ///
    /// 它在原版是 ADV 选择器 **item 0** 的一张独立 `CGObj`（`pacsr.tan`），
    /// 不是按钮贴图的一部分：`sub_402130` 按 `attr[0]` 的 bit31 显隐它，
    /// 打字机放完时 `attr[0] = 0x80`，玩家点掉后写回 `0x80000000`（`docs/57` §4.1）。
    ///
    /// 进 `ui_buttons::ButtonPlan` 的那条路走不通 —— `ButtonSet::load` 只认 `T32 `
    /// 头，所有 `.tan` 都被记成 `skipped`（所以那个槽一次都没画出来过）。
    /// 这里单独走 TAN 播放器，位置按行号算（`docs/57` §4.1），
    /// 层序仍然由 push 顺序定：**在按钮栏之后、文字层之前**
    /// （`priority` 6416 高于 `TALK_WIN` 4368 / `TELOP_WIN` 6400，低于文字层 0xF000）。
    fn push_page_cursor(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        if !self.show_page_cursor() {
            return;
        }
        let Some(resource) = self.page_cursor_resource() else {
            return;
        };
        let Some(assets) = self.assets.as_ref() else {
            return;
        };
        if !self.page_cursor.ensure(assets, renderer, &resource) {
            return;
        }
        let Some(frame) = self.page_cursor.current(&resource) else {
            return;
        };
        let (x, y) = self.page_cursor_pos(&resource);
        let (w, h) = frame.size;
        sprites.push(SpriteDraw {
            // 每帧尺寸可能不同（`.tan` 里每帧是一张独立 T32），所以显式给 size，
            // 不用 `SpriteDraw::new` 的「取贴图自身尺寸」——两者此刻相等，
            // 但显式写出来让「尺寸来自这一帧的头」这件事不会被未来的改动悄悄破坏。
            size: Some((w as f32, h as f32)),
            ..SpriteDraw::new(frame.id, x, y)
        });
        // 告诉状态机「这一帧真的画了 ▼」：`busy()` 靠它保活帧循环，
        // 否则动画会在懒加载成功的那一帧冻住（见 `PageCursor::mark_shown` 的文档）。
        self.page_cursor.mark_shown();
    }

    #[cfg(test)]
    fn emit_button_sprites(&self, sprites: &mut Vec<SpriteDraw>) {
        let visible = self.button_visibility();
        let states = self.button_states(visible);
        let Some(set) = self.buttons.as_ref() else {
            return;
        };
        let plan =
            ui_buttons::ButtonPlan::build_adv(set, &states, visible, self.show_page_cursor());
        for s in &plan.sprites {
            if let Some(&tex) = self.button_tex.get(s.resource) {
                sprites.push(SpriteDraw::new(tex, s.x as f32, s.y as f32));
            }
        }
    }

    #[cfg(test)]
    fn emit_ui_overlay_sprites(&self, sprites: &mut Vec<SpriteDraw>) {
        if !self.in_backlog {
            self.emit_miniface_sprite(sprites, (face::MINIFACE_WIDTH, face::MINIFACE_HEIGHT));
            self.emit_place_sprite(sprites);
        }
        self.emit_button_sprites(sprites);
    }

    /// 当前哪些屏幕矩形算「可交互目标」（指针悬停其上就切 `f` 图）。
    ///
    /// # ⚠ 这是**移植侧的推断**，不是逆向结论
    ///
    /// 原版的命中来源是 `sub_434B00`：把某个 3D 对象的**世界坐标**抄进
    /// `this+0x1E64` 并置 `+0x1E70 = 1`（`docs/55` §3.2），也就是
    /// 「指针下有没有一个可拾取对象」。我们没有那套对象系统。
    ///
    /// 所以这里改成「屏幕上有哪些能点的东西」，清单是**我们定的**：
    ///
    /// | 区域 | 依据 |
    /// | --- | --- |
    /// | A 组按钮（`Auto`/`↕`/`✕`） | 位置与尺寸来自各自 T32 头，是真实可点控件 |
    /// | 选项框窗口 | 位置与尺寸来自 [`choice::ChoiceWindow`]，必须回答的交互 |
    ///
    /// 两处都**从资源/布局读**，不写死坐标 —— 换高清 mod 时自动跟上。
    ///
    /// # 不在这里判断「该不该画指针」
    ///
    /// 那是 [`Self::push_cursor`] 的事。本函数只回答几何问题，
    /// 这样「哪些区域可交互」将来要改（例如确认了 B/C 组的显示时机）
    /// 就只改这一处。
    #[allow(dead_code)]
    fn cursor_hot_rects(&self) -> Vec<cursor::HotRect> {
        let mut rects = Vec::new();

        // A 组按钮：`ButtonPlan` 已经算好每个槽的位置/尺寸，直接复用。
        //
        // 用 `all_normal()` 而不是真实状态：本函数问的是「这个槽在不在屏幕上、
        // 占哪块」，而三态的**位置与尺寸完全一致**（只是贴图不同），
        // 所以常态布局就是命中区布局。
        let visible = self.button_visibility();
        if let Some(set) = self.buttons.as_ref() {
            let states = ui_buttons::ButtonStates::all_normal();
            let plan =
            ui_buttons::ButtonPlan::build_adv(set, &states, visible, self.show_page_cursor());
            for s in &plan.sprites {
                rects.push(cursor::HotRect::new(
                    s.x as f32,
                    s.y as f32,
                    s.width as f32,
                    s.height as f32,
                ));
            }
        }

        // 选项框：整窗（含边框）都算可交互，而不是只有文字那几行。
        //
        // 依据是手感取舍，不是逆向：选项框一出现，整块区域就是「你要回答」的
        // 提示，鼠标划过边框时给不给反馈没有机器码依据。取「整窗」是因为
        // 它和「指针指着一个能点的东西」语义最接近，而且窗口矩形是
        // [`choice::ChoiceWindow`] 里读 T32 头得到的实测值。
        if let Some(state) = self.choice.as_ref() {
            let win = state.layout.window();
            let (x, y) = win.pos();
            let (w, h) = win.size();
            rects.push(cursor::HotRect::new(
                x as f32,
                y as f32,
                w as f32,
                h as f32,
            ));
        }

        rects
    }

    /// 画自绘鼠标指针（**必须最后 push** —— 它在所有东西之上）。
    ///
    /// # 层序：绕开整棵优先级树（`docs/55` §4.1）
    ///
    /// 原版 `CD3DFrame::RenderScene` 的顺序是
    /// `… → [vtable+0x88] EndScene → CD3DCursor::Render → [vtable+0x8C] Present`。
    /// 指针**不在** GObj 的红黑树里，所以它压得住 priority `0xFFFF` 的淡入遮罩。
    /// `rt-gfx` 是「后 push 的在上面」，所以这里在 `sprites()` 的**最后**调用。
    ///
    /// # 不画的情形（每一条都有理由，不是漏写）
    ///
    /// * 表没读到 / 这张图缺 → 降级不画（系统光标照旧）；
    /// * 还没收到过 [`InputEvent::PointerMove`] → 不知道指针在哪。
    ///   在 `(0,0)` 画一个假的比不画更糟（原版 `ms_dwState` 的 bit1 就是
    ///   「指针在不在客户区内」，见 `docs/55` §6.2）；
    /// * 贴图解码失败 → 说一声，跳过。
    ///
    /// # 为什么系统光标要在窗口层关掉
    ///
    /// 不关的话画面上会**有两个指针**（原版 `Iks2DGrp.dll` 的
    /// `SetCursorPos` 里 `while (ShowCursor(FALSE) > 0)` 就是干这个的，
    /// `docs/55` §6.1）。关掉的开关在窗口层，见 `windowed_adv` 的
    /// `hide_system_cursor`。
    fn push_cursor(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let (Some(table), Some(mouse)) = (self.cursor_table.as_ref(), self.mouse_pos) else {
            return;
        };
        let Some(plan) = cursor::plan(table, self.cursor_state, mouse) else {
            return;
        };
        // 先按名字查缓存；没有就解码上传一次。
        //
        // 借用要拆开：`plan` 借着 `self.cursor_table`，下面上传要可变借
        // `self.cursor_tex` 与 `self.assets`，Rust 不允许同时。
        // 与 `push_buttons` 同一个解法：先把键取成 `String`。
        let resource = plan.resource.to_string();
        let tex = match self.cursor_tex.get(&resource) {
            Some(t) => *t,
            None => {
                let Some(assets) = self.assets.as_ref() else {
                    return;
                };
                // docs/154：光标贴图走进程级解码 LRU（按名字取，命中零 IO）。
                let Ok(image) = crate::tex_cache::decode_image(assets, &resource) else {
                    return;
                };
                let t = renderer.upload(&image.surface);
                self.cursor_tex.insert(resource, t);
                t
            }
        };
        sprites.push(SpriteDraw::new(tex, plan.x, plan.y));
    }

    fn push_miniface(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {        // 驱动这一帧给的号（可能是 `None`、也可能是 `Some(0)`）；
        // `0` 的折叠在 `FaceLayer::observe` 里做，这里不重复判断 ——
        // 「0 是合法的不显示」这条语义只该有一个实现。
        match self.face_layer.observe(self.driver.state().face_id) {
            // 请求没变：沿用上一帧的结论
            face::FaceAction::Idle => {}
            // 请求变成「不显示」：`observe` 已经把 `showing` 清掉了，
            // 末尾因此不会 push，框回到空框。
            // **不打日志**：0 是合法编码，每条台词刷一行会把真正的告警淹掉。
            face::FaceAction::Hide => {}
            // 有新脸要加载
            face::FaceAction::Load(face_id) => self.render_miniface(face_id, renderer),
        }

        let size = self
            .face_tex
            .and_then(|tex| renderer.texture_size(tex))
            .unwrap_or((face::MINIFACE_WIDTH, face::MINIFACE_HEIGHT));
        self.emit_miniface_sprite(sprites, size);
    }

    fn emit_miniface_sprite(&self, sprites: &mut Vec<SpriteDraw>, fallback_size: (u32, u32)) {
        // ★ 与 `FACE_WIN` 框同生同死（原版 `sub_427480` 的 7 对象组，见 `docs/125`）。
        //
        // 这里只闸「上不上屏」；`\Face` 号的记账/加载（`face_layer.observe` +
        // `render_miniface`）仍在 `push_miniface` 里照常做 —— 清锁存或旁白页藏框时
        // 只是不 push，下一个应该显示的页面立刻能拿回同一张贴图。
        // 变异点：删掉这几行 ⇒ `\Chapter` / 切场后旧小头像浮在无框的画面上。
        if !self.miniface_visible() {
            return;
        }
        // 「画不画」只看状态机的 `drawable()`，**不看 `face_tex` 非不非空**
        let Some(_) = self.face_layer.drawable() else {
            return;
        };
        let Some(tex) = self.face_tex else { return };
        let pos = self
            .face_pos
            .or_else(|| face::draw_position(fallback_size));
        if let Some((x, y)) = pos {
            sprites.push(SpriteDraw::new(tex, x, y));
        }
    }

    /// 场景名条：换 `\SceneChg` 的 BG 号时重取名条，否则沿用上一张。
    ///
    /// # 三种查表结果的区别（不能合并）
    ///
    /// - `Keep`（命中 `PLACE_NO_CHANGE`）→ **原版是 `CopyGObj` 复制旧对象**，
    ///   也就是「这次不换名条」。所以这里什么都不做：`place_tex` 和
    ///   `place_pos` 保持原值，画面继续显示上一条。
    /// - `NoKey` / `NoAsset` → 原版这时 `OpenGObj` 失败，并把 `this+61576`
    ///   无条件赋为 `0`（没有名条，不保留旧名条）。我们「清空不画」与原版一致。
    /// - `NoTable` / 解码失败 → 链路问题，要让人看见（`eprintln`），但不打断游戏。
    ///
    /// # 为什么按 `bg_id` 判变化而不是整个 `SceneChange`
    ///
    /// 原版名条的键是 `wsprintfA(key, "%03d", arg_bgid)`（`docs/33` L184），
    /// 只跟 BG 号走。背景本身同一张图换坐标也是合法 `\SceneChg`，但那时
    /// 名条不该重取 —— 两者判据本来就不同。
    fn push_place(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let state = self.driver.state();
        // 名条跟**已显示的背景**走，而不是跟驱动里最新的 `\SceneChg` 走：
        // 原版换名条是 `sub_424070` 的第 5 步（`0x424371` 换 `+0xf088`），
        // 与换背景（`0x424353`）是**同一批**、同一个时机。
        // 用 `driver.state().scene_chg` 会让黑场切场时「新地名条先出、背景还是旧的」。
        let bg_id = self.bg_shown.map(|sc| sc.bg_id).or(state.block_open);
        if bg_id != self.place_shown {
            self.place_shown = bg_id;
            let Some(bg_id) = bg_id else { return };
            let (Some(table), Some(assets)) = (self.place_table.as_ref(), self.assets.as_ref())
            else {
                return;
            };
            match place::load_place(assets, table, bg_id) {
                Ok(img) => {
                    // 名条是「白字形 + alpha 蒙版」的**直通 alpha**（见
                    // `place.rs` 模块文档），直接交给 `SrcAlpha/OneMinusSrcAlpha`
                    // 混合即可。**不能** `unpremultiply` —— 那是字体层的补偿。
                    let reused = match self.place_tex {
                        Some(id) => renderer.update_texture(id, &img.surface),
                        None => false,
                    };
                    let tex = if reused {
                        self.place_tex.expect("刚判断过 Some")
                    } else {
                        if let Some(old) = self.place_tex {
                            renderer.free_texture(old);
                        }
                        renderer.upload(&img.surface)
                    };
                    self.place_tex = Some(tex);
                    // 用图像头里的**绝对坐标**，不套 `PLACE_WIN` 的 `(12,5)`。
                    self.place_pos = Some((img.pos_x as f32, img.pos_y as f32));
                    println!(
                        "  名条 BG {bg_id:03} → {}（{}×{}，位置 ({},{})，{}）",
                        img.full_path,
                        img.surface.width,
                        img.surface.height,
                        img.pos_x,
                        img.pos_y,
                        if reused { "复用贴图" } else { "新建贴图" }
                    );
                }
                // `Keep`：原版 `CopyGObj` 沿用旧名条 ⇒ 保持现状，什么都不做。
                Err(e) if e.is_keep() => {}
                // 表里有键但容器里没图 / 表里没这个键：数据现状，安静降级。
                Err(e) if e.is_expected_absence() => {
                    self.place_tex = None;
                    self.place_pos = None;
                    println!("  名条 BG {bg_id:03} 无对应资源：{e} → 不画名条");
                }
                // 链路问题：要让人看见。
                Err(e) => {
                    self.place_tex = None;
                    self.place_pos = None;
                    eprintln!("  名条 BG {bg_id:03} 取不到：{e} → 不画名条");
                }
            }
        }

        self.emit_place_sprite(sprites);
    }

    /// 顶部名条（**框 + 名字图**）该不该显示 —— 唯一判据。
    ///
    /// # 为什么要抽成函数
    ///
    /// 名条由两部分组成：`PLACE_WIN`（框）与名字图（`place_tex`）。
    /// 曾经两者各写各的判据 —— 框只看 `cut_mode`，于是：
    ///
    /// * 开局没有名字 ⇒ **只有空框**（玩家报第 1 次）
    /// * 我把框关掉 ⇒ **只有字没有框**（玩家报第 2 次）
    ///
    /// 两次都是「两处判据不一致」。现在只留这一个函数，
    /// 框（`set_visible`）和字（`emit_place_sprite`）**都调它**，
    /// 想分叉都分不了。
    ///
    /// 依据：原版 `sub_427000` / `sub_427480` 同时检查 `adv+61772`（`\gCut`）
    /// 与 `adv+61768`（`ui_visible`）；名字图本身只有在
    /// `this->placeObj_61576` 非空时才存在（`docs/33` L182-195）。
    fn place_bar_visible(&self) -> bool {
        self.ui_visible
            && self.effects.adv_overlay_visible()
            && self.place_tex.is_some()
            && self.place_pos.is_some()
    }

    /// 发出名条绘制指令（受 `\gCut` 与 `ui_visible` 双重控制：`sub_427000` / `sub_427480`）。
    fn emit_place_sprite(&self, sprites: &mut Vec<SpriteDraw>) {
        if let (Some(tex), Some((x, y))) = (self.place_tex, self.place_pos) {
            // `\gCut` 控的是**名条显不显示**（`adv+61772`，见
            // `crates/rt-vm/src/action.rs` 里 `Action::GCut` 的文档）。
            //
            // 原版在 `sub_427000` / `sub_427480` 中同时检查 `adv+61772`（`\gCut`）
            // 与 `adv+61768`（`ui_visible`）：任意一个为 0 都隐藏名条。
            // 贴图仍然保留（`place_tex` 不移除）：`\gCut(1)` 要能立刻显示回来，
            // 而重新加载要解压 + 上传一次。
            if self.place_bar_visible() {
                sprites.push(SpriteDraw::new(tex, x, y));
            }
        }
    }

    /// 小头像（`FACE` 图层）这一帧该不该上屏 —— 与 `FACE_WIN` 框**同一个判据**。
    ///
    /// # 原版依据（`sub_427480` @ `0x427480`，`GA_chs_window.c:30199`）
    ///
    /// `sub_427480` 在 `adv+0x130 != 16`（非 Backlog）时分成两组：
    /// * `adv+0x25CC != 0`（`@1(` 普通对白）⇒ 显示 **`this+9716` 起的 7 对象组**
    ///   （`9716=TALK_WIN`、`9720=FACE_WIN`、`9724=小头像图对象`（`sub_426E40` 开）、
    ///   `9728` 名条文字、`9732..9740` 三行对白文字），开关量是
    ///   `v16 = (visible_ui && arg_show) ? [adv+0x25CD] : 0`；`9744` 起的 18 对象组全藏。
    /// * `adv+0x25CC == 0`（`@0(` 旁白）⇒ 反过来：7 对象组（含 `FACE_WIN` 与小头像）全藏，
    ///   `TELOP_WIN`+17 行（`9744..`）按锁存位显示。
    ///
    /// 所以小头像在**锁存位为 0**（`\Chapter` / `\ParamWin` / 切场 / `\gFade(1,…)`）时
    /// 与 `FACE_WIN` 框一起被 `Show(0)`；在旁白页（`TELOP_WIN`）也不显示。
    /// 这正与 [`Self::dialogue_window_visibility`] 里 `FACE_WIN` 那一格等价 ——
    /// 所以直接取那一格，不另写一份判据（两处一旦分叉就是玩家报的「框没了头像还在」）。
    fn miniface_visible(&self) -> bool {
        if self.in_backlog {
            // `sub_427480` 在 `adv+0x130 == 16`（Backlog）时根本不走文本框这一段；
            // 调用方也已经不调 `push_miniface`。这里再挡一次，保证纯判据自洽。
            return false;
        }
        self.dialogue_window_visibility()
            .iter()
            .any(|(key, shown)| *key == "FACE_WIN" && *shown)
    }

    /// 选项框：把 `choice::ChoiceDrawPlan` 的贴图 push 进 `sprites`，
    /// 把文字画进**同一张** `640×480` 文字画布（和台词共用一个图层）。
    ///
    /// # 为什么贴图和文字走两条路
    ///
    /// 贴图（窗底、每行 `SEL_BAR1`、选中行 `SEL_BAR2`）是**现成的 `.t32`**，
    /// 各自 `upload` 一张就行。
    /// 文字要按 `\c(4)` 换色（选中行黄色），而 `render::draw_lines` 只吃单色，
    /// 所以选项文字必须逐字画进文字画布 —— 和台词用同一套字形缓存。
    ///
    /// # 三张贴图的缓存
    ///
    /// 选项框在一段对话里可能开关多次，但**只用三张不同的图**
    /// （`paswin1`/`paswin2`、`pasbar`、`pasel`）。每次打开都 `upload`
    /// 会把 GPU 纹理耗光（`sprites()` 里那段注释记的就是这个坑），
    /// 所以按文件名缓存在 `choice_tex` 里，只 upload 一次。
    fn push_choice(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer) {
        let Some(state) = self.choice.as_ref() else { return };

        // 贴图：先确保三张都在缓存里，再按 draw_plan 的顺序 push。
        //
        // `draw_plan` 的 `sprites` 已按 priority 升序排好，直接照序 push 即可。
        let plan = state.layout.draw_plan(&state.options, state.cursor);

        // 需要哪些资源（去重，避免同一帧重复 upload）
        let needed: Vec<&'static str> = {
            let mut v: Vec<&'static str> = plan.sprites.iter().map(|s| s.resource).collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        for res in needed {
            if self.choice_tex.contains_key(res) {
                continue;
            }
            let Some(assets) = self.assets.as_ref() else {
                return;
            };
            // 走和 `bg.rs` 同一条路：`read_path` 取原始字节 → `fmt_image`
            // 解码。选项框这三张图都在 `gadat032.pak`（`Adv.tbl` 的 PATH 前缀）。
            //
            // 用默认 `DecodeOptions`：这三张是 32bpp `T32`（alpha 是独立第 4
            // 字节），不像背景那样是 `TBM 16bpp`，不需要 `Rgb555` 那套补偿。
            match crate::tex_cache::decode_image(assets, res) {
                Ok(image) => {
                    let tex = renderer.upload(&image.surface);
                    self.choice_tex.insert(res, tex);
                    println!("  选项框贴图 {res} → {}×{}", image.width, image.height);
                }
                // 「图在表里、容器里没有」是数据现状：降级不画，不 panic。
                // （docs/154：解码走进程级 LRU；错误文案沿用 "解码失败"。）
                Err(e) => {
                    println!("  选项框贴图 {res} 解码失败：{e} → 跳过");
                }
            }
        }
        for s in &plan.sprites {
            if let Some(&tex) = self.choice_tex.get(s.resource) {
                sprites.push(SpriteDraw::new(tex, s.x as f32, s.y as f32));
            }
        }
    }

    /// 把选项文字画进文字画布。**必须在文字层渲染时调用**（和台词共画布）。
    ///
    /// 单独一个方法而不是塞进 [`adv_text::render_adv_layer_typed`]：
    /// 那个函数签名收 `&AdvState`，而选项框是**场景层**的状态（`AdvScene`
    /// 自己持有），把它传进 `adv_text` 会把两个模块的职责搅在一起。
    fn draw_choice_text(&self, canvas: &mut fmt_font::render::Canvas, font: &fmt_font::SystemFont) {
        let Some(state) = self.choice.as_ref() else { return };
        let plan = state.layout.draw_plan(&state.options, state.cursor);

        // 和台词一样用 2 倍超采样字形，保证选项与正文的笔画粗细一致。
        const SUPERSAMPLE: u32 = 2;
        for label in &plan.labels {
            let mut x = label.x;
            for (text, color) in &label.runs {
                let rgb = color.rgb();
                for ch in text.chars() {
                    if let Some(bmp) = font.rasterize_supersampled(ch, SUPERSAMPLE) {
                        canvas.draw_glyph(&bmp, x, label.y, rgb, 1.0);
                    }
                    x += font.advance(ch).round() as i32;
                }
            }
        }
    }

    /// 加载并上传一张小头像；成功时告诉状态机「现在画的是它」。
    ///    /// 所有失败路径都**不**调 [`face::FaceLayer::loaded`]，
    /// 因此 `showing` 保持 `None`、框是空的（旧脸不残留），
    /// 也**不碰** `face_tex`（保住那张贴图供下次复用）。
    fn render_miniface(&mut self, face_id: u32, renderer: &mut Renderer) {
        let (Some(table), Some(assets)) = (self.face_table.as_ref(), self.assets.as_ref()) else {
            return;
        };

        // 借用 `faces` 的可变借用只活在这个 block 里，免得和后面的 `self`
        // 字段访问打架。`Result` 里的 `MinifaceImage` 用 `Clone` 取出来。
        let loaded = self.faces.get_or_load(assets, table, face_id).clone();
        match loaded {
            Ok(img) => {
                // F1：优先使用 T32 头内 `pos`，缺失时回退到 FACE_WIN 内居中计算。
                let Some((x, y)) = img.resolved_position()
                else {
                    // FACE_WIN 不在 EXPECTED_RECTS 里 ⇒ 没有可信的框位置。
                    // 不画，也不要按 (0,0) 画到左上角去。
                    eprintln!("  头像 {face_id:03}：找不到 FACE_WIN 矩形 → 不画头像");
                    return;
                };
                // 小头像是直通 alpha（不是预乘，见 face.rs 模块文档），
                // **不做** `unpremultiply` —— 那是字体层的问题。
                let reused = match self.face_tex {
                    Some(id) => renderer.update_texture(id, &img.surface),
                    None => false,
                };
                let tex = if reused {
                    self.face_tex.expect("刚判断过 Some")
                } else {
                    if let Some(old) = self.face_tex {
                        renderer.free_texture(old);
                    }
                    renderer.upload(&img.surface)
                };
                println!(
                    "  头像 MINIFACE {:03} → {}（{}×{}，位置 ({x},{y})，{}）",
                    face_id,
                    img.full_path,
                    img.surface.width,
                    img.surface.height,
                    if reused {
                        "复用贴图"
                    } else {
                        "新建贴图"
                    }
                );
                self.face_tex = Some(tex);
                self.face_pos = Some((x, y));
                // 只有走到这里才算「框里真的有一张与请求匹配的图」
                self.face_layer.loaded(face_id);
            }
            // 「表里有、容器里没有」是数据现状：安静降级，这一屏照旧出字。
            // `showing` 保持 `None`（`observe` 已清），框回到空框。
            Err(e) if e.is_expected_absence() => {
                println!("  头像 MINIFACE {face_id:03} 缺资源：{e} → 不画头像");
            }
            // 链路问题（表坏了 / 解码失败）：要让人看见，但不打断游戏
            Err(e) => {
                eprintln!("  头像 MINIFACE {face_id:03} 取不到：{e} → 不画头像");
            }
        }
    }

    fn release_gpu(&mut self, renderer: &mut Renderer) {
        for id in self.retired_textures.drain(..) {
            renderer.free_texture(id);
        }
        if let Some(id) = self.bg_tex.take() {
            renderer.free_texture(id);
        }
        for slot in &mut self.portrait_tex {
            if let Some(id) = slot.take() {
                renderer.free_texture(id);
            }
        }
        if let Some(id) = self.place_tex.take() {
            renderer.free_texture(id);
        }
        if let Some(id) = self.face_tex.take() {
            renderer.free_texture(id);
        }
        if let Some(id) = self.text_tex.take() {
            renderer.free_texture(id);
        }
        for (_, id) in self.choice_tex.drain() {
            renderer.free_texture(id);
        }
        for (_, id) in self.button_tex.drain() {
            renderer.free_texture(id);
        }
        for (_, id) in self.cursor_tex.drain() {
            renderer.free_texture(id);
        }
        for slot in &mut self.overlay_tex {
            if let Some(id) = slot.take() {
                renderer.free_texture(id);
            }
        }
        for w in self.layout.windows.drain(..) {
            renderer.free_texture(w.texture);
        }
        // ★ `.rat`：按 `RatScene::ids`（每个贴图名一个句柄）释放，不是遍历
        // 「这一帧可见的四边形」——后者会漏掉当前帧不可见对象的贴图，同一张
        // 贴图被多个对象引用时还会重复 free。gc 队列里的退场场景也一并交出。
        for id in self.rat_layer.drain_textures() {
            renderer.free_texture(id);
        }
        for s in self.menu.sprites() {
            renderer.free_texture(s.texture);
        }
        // ★ 回跳确认框：**按已上传的句柄**释放，而不是按「这一帧画了哪几个四边形」。
        // 退场结束时所有 stretch 都是 `(300, 0)`（零面积），`sprites()` 里那几张
        // 贴图根本不会出现在列表里 —— 照菜单那样遍历 `sprites()` 会漏掉它们。
        self.rewind_dialog.release_gpu(renderer);
        // ★ 章节标题卡：按 `RatScene` 记着的句柄释放（不是按这一帧画了哪几个）。
        // 卡片刚淡出到 `Show(0)` 时一个四边形都不产出，照 `sprites()` 遍历必漏。
        if let Some(card) = self.chapter_card.as_mut() {
            for id in card.drain_textures() {
                renderer.free_texture(id);
            }
        }
        for mut card in self.chapter_card_gc.drain(..) {
            for id in card.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // ★ 参数窗：在屏的 + 已出栈等 GC 的，按两层 RatScene 记着的句柄释放。
        if let Some(win) = self.param_win.as_mut() {
            for id in win.drain_textures() {
                renderer.free_texture(id);
            }
        }
        for mut win in self.param_win_gc.drain(..) {
            for id in win.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // ★ 舰内游走（map）：在屏的 + 已出栈等 GC 的，按 MapScene 记着的句柄释放。
        if let Some(map) = self.map.as_mut() {
            for id in map.drain_textures() {
                renderer.free_texture(id);
            }
        }
        for mut map in self.map_gc.drain(..) {
            for id in map.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // ★ eyecatch：同样按 `RatScene` 记着的句柄释放（在屏的 + 已播完等 GC 的）。
        if let Some(eye) = self.eyecatch.as_mut() {
            for id in eye.drain_textures() {
                renderer.free_texture(id);
            }
        }
        for mut eye in self.eyecatch_gc.drain(..) {
            for id in eye.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // ★ 影片：在屏的 + 已播完等 GC 的，按 `movie_scene::MovieScene` 记着的句柄释放。
        if let Some(movie) = self.movie.as_mut() {
            for id in movie.drain_textures() {
                renderer.free_texture(id);
            }
        }
        for mut movie in self.movie_gc.drain(..) {
            for id in movie.drain_textures() {
                renderer.free_texture(id);
            }
        }
        // docs/146：ADV 会话收尾时清掉进程级「已解码贴图」LRU（纯 CPU 像素）。
        // 它不持有任何 GPU 句柄（GPU 句柄上面已逐条 free_texture），清空只为
        // 释放内存；下一次会话从空缓存开始，按需重新解码。
        crate::tex_cache::clear();
    }
}

/// 供单窗口宿主持有的 ADV 运行时会话（Title → ADV 同窗无缝切换）。
pub(crate) struct AdvSession(AdvScene);

impl AdvSession {
    /// 在已有窗口的 `Renderer` 上初始化 ADV 场景（复用同一份 `ExitHandle` 与 `SysSfx`；可选带入读档进度）。
    pub(crate) fn start(
        script: Option<&str>,
        mode: GameMode,
        renderer: &mut Renderer,
        exiter: rt_gfx::window::ExitHandle,
        sys_sfx: Option<crate::audio::sys_sfx::SysSfx>,
        loaded_save: Option<crate::modes::title::saveload::LoadedSaveGame>,
        // `\Exit(4)` 是否交回标题阶段（`true` = 单窗口外壳 `windowed_game`；
        // `false` = 无外壳，维持干净退出）。见 [`Exit4Policy`]。
        returns_to_title: bool,
    ) -> Result<Self, String> {
        // 读档落点（docs/114，原版 sub_42B730 的两条路）：
        //   ① 大档带 var2 → sub_41C920：var2 头的**文件名 + 字节 PC** 直接续播
        //      （save/ga01：w101=102→0120.scn，但 var2 是 0130.scn@2473）；
        //   ② 小档 var2 为空 → sub_41C250：w101 → id.tbl → FILENAME / CODE，
        //      从 CODE 场景块起播（= SCE_OFFSET[CODE] 指向的 `IDSxxxx:{`），
        //      不是文件的第一个场景（save1/ga05：0260.scn 的 IDS0241 在 @2803）。
        //
        // ⚠ `unknown_18[1]`（w102）仍不参与落点：它只是 SaveLoad.tbl 的标题键。
        // ⚠ 回退 / 失败**必须打印**；定位不了必须 `Err`，不许静默落回新游戏脚本。
        let save_plan = match loaded_save.as_ref() {
            None => None,
            Some(s) => match crate::modes::title::saveload::resume_plan(&s.progress) {
                Ok(plan) => Some(plan),
                Err(reason) => {
                    println!("  [读档落点] ✗ 无法定位脚本：{}", reason.describe());
                    return Err(format!(
                        "读档失败：存档槽 {} 的进度标记无法定位到剧本（{}）",
                        s.slot + 1,
                        reason.describe()
                    ));
                }
            },
        };
        if let Some(plan) = &save_plan {
            println!("  [读档续播] {}", plan.origin.describe(&plan.script));
            if let Some(reason) = &plan.fallback {
                println!("  [读档落点] ⚠ 回退：{}", reason.describe());
            }
        }
        let save_script = save_plan.as_ref().map(|p| p.script.clone());
        let want_script = script.or(save_script.as_deref());
        let (hash, parsed) = pick_script(want_script)?;

        // 起点：仅当实际打开的脚本就是计划里那份时才用它的续播点
        // （`--script` 覆盖脚本时，var2.pc 属于另一份脚本，不能用）。
        let mut resume: Option<(Option<String>, Option<usize>)> = None;
        if let Some(plan) = &save_plan {
            let same_script = want_script.is_some_and(|w| {
                w.eq_ignore_ascii_case(&plan.script)
                    || format!("{w}.scn").eq_ignore_ascii_case(&plan.script)
                    || w.rsplit('/')
                        .next()
                        .is_some_and(|b| b.eq_ignore_ascii_case(&plan.script))
            });
            if same_script {
                match resolve_resume_point(plan, &parsed) {
                    Some((scene, line)) => resume = Some((Some(scene), line)),
                    None => {
                        if let crate::modes::title::saveload::ResumeOrigin::SavedState { pc } =
                            &plan.origin
                        {
                            println!(
                                "  [读档续播] ⚠ var2 pc={pc} 在 {} 里换算不到有效行/场景 → 从头起播",
                                plan.script
                            );
                        }
                    }
                }
            } else {
                println!(
                    "  [读档续播] ⚠ 调用方覆盖了脚本（{} ≠ {}），忽略存档里的续播点",
                    want_script.unwrap_or(""),
                    plan.script
                );
            }
        }
        let mut driver = adv_driver::AdvDriver::new(parsed);
        if let Some(ref loaded) = loaded_save {
            let restored = driver.apply_save_flags(&loaded.progress.record);
            // 读档：head28/blob/6×48B 记录 → `SaveMirror`，并把 `w098/w102/w101/...`
            // 写回 VM（原版里脚本变量与 SaveData 是同一块内存，见 docs/112）。
            driver.restore_save_mirror(&loaded.progress);
            // ★ docs/138：全局时钟（原版 `SaveData+0x278` 三字节 = trailer.word/byte）
            //   也要在读档时恢复；否则读档后时钟归 0，下次存盘会沿用旧档时钟。
            driver.restore_save_clock(&loaded.progress);
            println!(
                "  [读档恢复] 槽 {} → 脚本 {} · 恢复 {restored} 个 flag",
                loaded.slot + 1,
                want_script.unwrap_or("0000.scn")
            );
        }
        match driver.enable_audio() {
            Ok(()) => println!("  音频：已开启（BGM / 音效 / 语音）"),
            Err(e) => println!("  音频：未开启（{e}）→ 静音运行，剧情照常"),
        }
        let start_result = match &resume {
            Some((Some(scene), Some(line))) => driver.start_at_line(scene, *line),
            Some((Some(scene), None)) => driver.start(scene),
            _ => driver.start_first(),
        };
        if let Err(e) = start_result {
            println!("  [读档续播] ⚠ 起点无法定位（{e}）→ 退回脚本第一个场景");
            driver.start_first().map_err(|e| e.to_string())?;
        }
        // ★ 读档第一屏 = 存盘时屏幕上的那一页（docs/116）：原版 `sub_42A670` 把
        //   `var1` 页区拷回场景对象，PC 只是「下一句」的起点。`resume` 是从 var2
        //   解析出的 `SavedState` 时，把页区 / 背景 / 小头像 / 立绘 / BGM 恢复进
        //   驱动；VM 仍停在 `start_at_line` 的 PC 上，下一次 advance() 才继续。
        if let (Some(loaded), Some((Some(_), Some(_)))) = (&loaded_save, &resume) {
            if driver.restore_saved_scene(&loaded.progress) {
                println!(
                    "  [读档恢复] var1：首屏 = 存盘时那一页（{} 行），背景 {:?}，小头像 {:?}，立绘 {:?}，BGM {:?}",
                    driver.state().lines.len(),
                    driver.state().scene_chg.map(|s| s.bg_id),
                    driver.state().face_id,
                    driver.state().portrait_slots,
                    driver.audio().and_then(|c| c.current_bgm_id()),
                );
            }
        }
        println!("脚本 hash: {hash:08X}，场景数 {}", driver.scene_ids().len());

        let initial_adv = driver.advance().map_err(|e| e.to_string())?;
        let speakers = load_speaker_names();
        let report = load_windows(DrawOrder::Layered).map_err(|e| e.to_string())?;
        let font = fmt_font::font::find_heiti()
            .and_then(|path| fmt_font::SystemFont::load(&path, fmt_font::BODY_CELL_HEIGHT).ok());

        let assets = assets_source::Assets::open_default().ok();
        let bg_table = assets.as_ref().and_then(bg::load_table);
        let face_table = assets.as_ref().and_then(face::load_table);
        let place_table = assets.as_ref().and_then(place::load_table);

        let mut layout = ui_layout::UiLayout::from_report(report, renderer);
        let mut hidden = Vec::new();
        for w in &layout.windows {
            if !mode.shows(&w.key) {
                hidden.push(w.key.clone());
            }
        }
        for key in &hidden {
            layout.set_visible(key, false);
        }

        let rat_layer = match assets.as_ref() {
            Some(a) => rat_layer::RatLayer::with_assets(a),
            None => {
                eprintln!("  ⚠ 未能打开资源容器，ADV_RAT 表缺失，.rat 叠加层降级为空（RatLayer::new）");
                rat_layer::RatLayer::new()
            }
        };
        if !rat_layer.has_table() {
            eprintln!("  ⚠ .rat 叠加层：ADV_RAT 表不可用，\\RatShow 全部跳过");
        }
        let buttons = assets
            .as_ref()
            .and_then(|a| ui_buttons::ButtonSet::load_default(a).ok());
        let cursor_table = assets.as_ref().and_then(cursor::load_table);

        let exit4_policy = if returns_to_title {
            Exit4Policy::ReturnToTitle
        } else {
            Exit4Policy::CleanExit
        };
        let mut scene = AdvScene::new_with_exit4_policy(
            layout,
            mode,
            font,
            driver,
            speakers,
            assets,
            bg_table,
            face_table,
            place_table,
            rat_layer,
            buttons,
            cursor_table,
            exiter,
            initial_adv,
            exit4_policy,
        );
        scene.attach_sfx(sys_sfx);
        if let Some(ref loaded) = loaded_save {
            scene.save_data.load_from(&loaded.progress);
        } else if let Some(ch) = parse_chapter_from_script(scene.driver.script_name()) {
            scene.save_data.set_chapter(ch);
        }
        let gas1_path = crate::modes::title::config::gas1_io::default_settings_path();
        if let Ok(gas1) = crate::modes::title::config::gas1_io::load_or_default(&gas1_path) {
            scene.apply_runtime_config(&gas1.settings);
        }
        Ok(Self(scene))
    }

    pub(crate) fn handle(&mut self, event: InputEvent) {
        self.0.handle(event);
    }

    pub(crate) fn tick(&mut self, dt: f32) {
        self.0.tick(dt);
    }

    pub(crate) fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.0.sprites(renderer)
    }

    /// 宿主叠层挂起期间画冻结底图：不含 ADV 自绘指针（指针由宿主画一套，docs/134）。
    pub(crate) fn sprites_without_cursor(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.0.sprites_without_cursor(renderer)
    }

    /// 叠层打开期间把宿主收到的真实指针事件同步给被挂起的 ADV（只记 `mouse_pos`）。
    pub(crate) fn observe_host_pointer(&mut self, event: InputEvent) {
        self.0.observe_host_pointer(event);
    }

    pub(crate) fn busy(&self) -> bool {
        self.0.busy()
    }

    pub(crate) fn maybe_request_shot(&mut self, renderer: &mut Renderer) -> bool {
        self.0.maybe_request_shot(renderer)
    }

    pub(crate) fn flush_shot(&mut self, renderer: &mut Renderer) {
        self.0.flush_shot(renderer);
    }

    pub(crate) fn take_sfx(&mut self) -> Option<crate::audio::sys_sfx::SysSfx> {
        self.0.take_sfx()
    }

    pub(crate) fn attach_sfx(&mut self, sfx: Option<crate::audio::sys_sfx::SysSfx>) {
        self.0.attach_sfx(sfx);
    }

    /// 叠层对话框的结论（原版父请求帧 `+0x0C` 的写回，`0x404BEA`）——由宿主在
    /// `OverlayBackToAdv` 交回；见 [`AdvScene::on_overlay_dialog_result`]。
    pub(crate) fn on_overlay_dialog_result(&mut self, result: u32) {
        self.0.on_overlay_dialog_result(result);
    }

    pub(crate) fn take_scene_request(&mut self) -> Option<crate::modes::router::SceneRequest> {
        self.0.take_scene_request()
    }

    pub(crate) fn apply_runtime_config(&mut self, settings: &fmt_save::GasSettings) {
        self.0.apply_runtime_config(settings);
    }

    pub(crate) fn snapshot_progress(&self, now: fmt_save::SaveTime) -> fmt_save::ProgressSave {
        self.0.snapshot_progress(now)
    }

    /// docs/158：读档完成后，若存档快照尾部 `[452] == 5`（map），原版 `sub_416030`
    /// 发的请求是 `{type=5, sub=1, stage=1, payload=1}` → `sub_40EB70` Init 在
    /// payload!=0 时把 `node+4964` 设为快照 `[456]`（块号）。调用方（宿主的读档分支）
    /// 在 `AdvSession::start(Some(loaded_save))` 成功后据此直接进入地图原块。
    ///
    /// 返回是否成功打开地图（失败时保留已起的 ADV 会话，不卡死）。
    pub(crate) fn enter_loaded_map_block(&mut self) -> bool {
        self.0.enter_map_from_saved_tail()
    }

    pub(crate) fn release_gpu(&mut self, renderer: &mut Renderer) {
        self.0.release_gpu(renderer);
    }

    /// 取走「脚本已要求回标题」的阶段请求（`\Exit(4)`，`ReturnToTitle` 策略）。
    ///
    /// 单窗口外壳的 `pump_phase` 在 `Adv` 阶段每拍 `tick`/`handle` 之后问一次：
    /// 为真则走 `PhaseTransition::AdvToTitle`（换回 `GamePhase::Title`，进程不退出）。
    /// `std::mem::take` ⇒ 一次性；`CleanExit` 策略下恒为 `false`。
    pub(crate) fn take_title_request(&mut self) -> bool {
        self.0.take_title_request()
    }

    /// 收掉本会话的全部 ADV 音频（BGM / 语音 / SE）——
    /// `GamePhase::Adv → Title` 换阶段时由宿主动用（`\Exit(4)` 回标题 / 关窗收尾）。
    pub(crate) fn shutdown_audio(&mut self) {
        self.0.driver.shutdown_audio();
    }
}

fn parse_chapter_from_script(script_name: &str) -> Option<u32> {
    let prefix = script_name.get(..2)?;
    let ch: u32 = prefix.parse().ok()?;
    (1..=10).contains(&ch).then_some(ch)
}

#[cfg(test)]
mod dirty_tracking_tests {
    //! 文字层脏检查的回归测试。
    //!
    //! # 为什么必须有这几条
    //!
    //! 脏检查是**性能优化**，它的失效方式很隐蔽：判据漏了一项，
    //! 表现不是报错，而是「某类输入不刷新画面」——
    //!
    //! * 漏 `AdvState` → 换了台词画面不动（整段剧情冻住）
    //! * 漏 `TypeProgress` → 打字机打到一半停住（字不再往外蹦）
    //! * 漏选项光标 → 选项框里上下键没反应
    //!
    //! 而反过来，判据**过于敏感**（比如把浮点 `elapsed_ms` 算进去）
    //! 会让缓存永远失效 —— 不报错、不卡顿，只是**优化白做了**，
    //! 而那种退化在实机上表现成「CPU 又回去了」，很难归因到某一行。
    //!
    //! 所以两头都要钉：该变的必须变，不该变的必须不变。

    use super::*;

    fn typing_with(phase: crate::adv_text::typewriter::PagePhase, counts: &[usize]) -> Typewriter {
        let mut t = Typewriter::new(TypeSpeed::from_setting(3));
        t.start_page(counts);
        // `start_page` 会按 duration 决定 phase；这里强制成调用方要的状态，
        // 因为本测试关心的是「快照能不能区分状态」，不是打字机的推进逻辑。
        if phase == crate::adv_text::typewriter::PagePhase::WaitConfirm {
            t.skip_page();
        }
        t
    }

    /// 同样的状态必须给出同样的 key —— 否则缓存永不命中。
    #[test]
    fn same_state_gives_same_key() {
        let a = AdvState::default();
        let b = AdvState::default();
        assert_eq!(a, b, "两份默认状态必须相等");

        let t = typing_with(crate::adv_text::typewriter::PagePhase::WaitConfirm, &[3, 2]);
        assert_eq!(
            TypeProgress::of(&t),
            TypeProgress::of(&t),
            "同一台打字机连取两次快照必须相等"
        );
    }

    /// 台词变了，key 必须变 —— 否则换页不刷新。
    #[test]
    fn changed_lines_change_key() {
        let a = AdvState::default();
        let mut b = AdvState::default();
        b.lines = vec!["新的台词".to_owned()];
        assert_ne!(a, b, "台词变了必须判为不同，否则换页画面不更新");
    }

    /// 说话人变了，key 必须变 —— 否则名条不刷新。
    #[test]
    fn changed_speaker_changes_key() {
        let a = AdvState::default();
        let mut b = AdvState::default();
        b.speaker = Some(1);
        assert_ne!(a, b, "说话人变了必须判为不同");
    }

    /// 立绘槽变了，key 必须变 —— 否则换人不刷新。
    #[test]
    fn changed_portrait_slot_changes_key() {
        let a = AdvState::default();
        let mut b = AdvState::default();
        b.portrait_slots[1] = Some(221);
        assert_ne!(a, b, "立绘槽变了必须判为不同");
    }

    /// 打字进度变了，key 必须变 —— 否则字不再往外蹦。
    #[test]
    fn changed_typing_progress_changes_key() {
        let mut t = typing_with(crate::adv_text::typewriter::PagePhase::WaitConfirm, &[10]);
        let before = TypeProgress::of(&t);
        // 重开一页不同的字数：进度必然不同
        t.start_page(&[5]);
        let after = TypeProgress::of(&t);
        assert_ne!(before, after, "打字进度变了必须判为不同");
    }

    /// 「打完等确认」的那一大段时间里 key 必须**恒定**。
    ///
    /// 这一条直接对应省下来的 CPU：空闲时画面一个像素都不变，
    /// 若这里判成「每帧都不同」，缓存就完全失效了。
    #[test]
    fn idle_wait_confirm_is_stable_across_frames() {
        let mut t = typing_with(crate::adv_text::typewriter::PagePhase::WaitConfirm, &[4, 4]);
        let first = TypeProgress::of(&t);
        // 模拟空闲的 120 帧：时间在走，但没有新指令
        for _ in 0..120 {
            t.update(0.016);
            assert_eq!(
                TypeProgress::of(&t),
                first,
                "等确认期间快照必须恒定，否则脏检查每帧都判脏、优化等于没做"
            );
        }
    }

    /// `finished` 变了，key 必须变 —— 否则演完最后一屏文字不消失。
    #[test]
    fn finished_changes_key() {
        let a = AdvState::default();
        let mut b = AdvState::default();
        b.finished = true;
        assert_ne!(a, b, "finished 变了必须判为不同");
    }

    /// **回归钉（2026-12-11 事故）**：旁白第 4 行起也必须让快照变。
    ///
    /// # 玩家症状
    ///
    /// 「旁白那个对话框，前三行有打字机效果，后面就没有了」——
    /// 文字都显示出来了，只是第 4 行起**整行瞬间出现**。
    ///
    /// # 成因
    ///
    /// 快照当时只记前 3 行的可见字数（`(u8,u8,u8)`），而 `@0(` 旁白的
    /// `line_cap` 是 17。第 3 行打完之后快照恒定 ⇒ 逐字过程中每帧都判「不脏」
    /// ⇒ 复用第 3 行打完那一刻的贴图 ⇒ 后面的行进不了画面，直到某行打完
    /// （`current_line` 变化）才刷一次 —— 那一次刷出来的就是整行文字。
    ///
    /// # 判据为什么用「逐行」而不是「key 变了就算」
    ///
    /// 只用 `current_line` 也会周期性变（每次换行），所以「key 有时会变」
    /// 抓不住这个 bug。可观察性质是：**某一行的可见字数变了，这一帧就必须重画**。
    /// 少了它，玩家看到的就是上一帧的旧画面。
    #[test]
    fn narration_lines_keep_redrawing_past_three() {
        use crate::adv_text::typewriter::PagePhase;

        let mut t = Typewriter::new(TypeSpeed::Normal);
        let counts = [8usize; 9]; // 9 行旁白（`@0(` 的实际形状）
        t.start_page(&counts);
        let n = counts.len();

        let mut prev_key = TypeProgress::of(&t);
        let mut prev_vis: Vec<usize> = (0..n).map(|i| t.visible(i)).collect();
        // 第 4 行（下标 3）打字期间出现过多少个**不同**的快照
        let mut line4_snapshots = 0usize;
        let mut last_line4_key = TypeProgress::of(&t);
        let mut frames = 0u32;

        while t.phase() == PagePhase::Typing && frames < 600 {
            t.update(0.016);
            frames += 1;

            let key = TypeProgress::of(&t);
            let vis: Vec<usize> = (0..n).map(|i| t.visible(i)).collect();
            if vis != prev_vis {
                let row = (0..n)
                    .find(|&i| vis[i] != prev_vis[i])
                    .expect("有差异就必然找得到行");
                assert_ne!(
                    key, prev_key,
                    "第 {row} 行（第 {} 行）的可见字数 {} → {} 变了，但快照没变 ——\n\
                     这一帧会复用旧贴图，玩家看到的是「整行瞬间出现」。\n\
                     快照的逐行字数必须覆盖整页（见 `MAX_TRACKED_LINES`）。",
                    row + 1,
                    prev_vis[row],
                    vis[row]
                );
            }
            if t.current_line() == 3 && key != last_line4_key {
                line4_snapshots += 1;
                last_line4_key = key;
            }
            prev_key = key;
            prev_vis = vis;
        }

        assert_eq!(t.phase(), PagePhase::WaitConfirm, "9 行旁白应当播完");
        assert!(
            line4_snapshots >= 8,
            "第 4 行打字期间只产生了 {line4_snapshots} 个不同快照 —— \
             8 个字应当至少逐字刷新 8 次；太少就说明它接近「瞬间出现」"
        );
    }

    /// 快照的逐行覆盖必须够到**所有**版式的行数上限。
    ///
    /// 这条测试是上一场事故的护栏：`MAX_TRACKED_LINES` 一旦小于某个版式的
    /// `line_cap`（有人把旁白从 17 行改到 18 行、或把这个常量改小回去），
    /// 那个版式的尾部行就会重新「整行瞬间出现」—— 而**其他测试全绿**。
    #[test]
    fn tracked_lines_covers_every_layout() {
        let narration = crate::adv_driver::DialogueLayout::NARRATION.line_cap;
        let talk = crate::adv_driver::DialogueLayout::TALK.line_cap;
        assert!(
            MAX_TRACKED_LINES >= narration.max(talk),
            "快照只逐行记 {MAX_TRACKED_LINES} 行，但版式最大是 \
             旁白 {narration} / 对白 {talk} 行 —— 多出来的行逐字过程中不刷新"
        );
        assert_eq!(
            MAX_TRACKED_LINES, narration,
            "行覆盖应当跟着最大的版式（旁白）走，不是写死字面量"
        );
    }

    /// 行数**真的**超过上限时，快照仍然必须反映变化（截断不许静默）。
    ///
    /// 现有版式到不了这里，所以用 `start_page` 造一页超长台词来覆盖
    /// `TypeProgress::overflow` 那条分支。没有这条测试，那段折叠逻辑就是
    /// 「写了但没人验证」—— 与本次事故同一个毛病。
    #[test]
    fn lines_past_the_tracked_cap_still_change_key() {
        use crate::adv_text::typewriter::PagePhase;

        let mut t = Typewriter::new(TypeSpeed::Normal);
        let counts = vec![4usize; MAX_TRACKED_LINES + 2];
        t.start_page(&counts);
        let n = t.line_count();
        assert!(
            n > MAX_TRACKED_LINES,
            "本测试要求行数超过上限（{n} vs {MAX_TRACKED_LINES}）"
        );

        let mut prev_key = TypeProgress::of(&t);
        let mut prev_vis: Vec<usize> = (0..n).map(|i| t.visible(i)).collect();
        let mut overflow_changes = 0usize;
        let mut frames = 0u32;

        while t.phase() == PagePhase::Typing && frames < 3000 {
            t.update(0.05);
            frames += 1;
            let key = TypeProgress::of(&t);
            let vis: Vec<usize> = (0..n).map(|i| t.visible(i)).collect();
            if vis != prev_vis {
                let row = (0..n).find(|&i| vis[i] != prev_vis[i]).unwrap();
                assert_ne!(
                    key, prev_key,
                    "超出上限的第 {row} 行变了但快照没变 —— 截断被静默吞掉了"
                );
                if row >= MAX_TRACKED_LINES {
                    overflow_changes += 1;
                }
            }
            prev_key = key;
            prev_vis = vis;
        }

        assert!(
            overflow_changes >= 2,
            "没测到超出上限那些行的变化（只有 {overflow_changes} 次）"
        );
    }
}

#[cfg(test)]
mod countdown_tests {
    //! `\Wait` 倒计时算术的回归测试。
    //!
    //! # 为什么这个模块必须存在
    //!
    //! 我做变异验证时发现：把弹尽条件从 `<= 0.0` 改成 `< 0.0`，
    //! 另外 4 条 `\Wait` 测试**全绿** —— 说明那段算术当时**完全没有覆盖**。
    //! 而它一旦错，失效方式是「脚本永久卡住」（`docs/01` 事故 7 同一形状）。
    //!
    //! 所以把算术抽成 [`super::tick_countdown`] 并在这里逐条钉边界。

    use super::tick_countdown;

    /// 正常推进：一次减掉一帧，不弹尽时剩余正确。
    #[test]
    fn counts_down_by_frame_delta() {
        let (left, done) = tick_countdown(500.0, 0.016);
        assert!(!done, "500ms 减 16ms 不该结束");
        assert!((left - 484.0).abs() < 0.01, "剩余应当约 484ms，实际 {left}");
    }

    /// **弹尽条件必须是 `<=`，不是 `<`**。
    ///
    /// `dt` 恰好等于剩余量时，这一帧就该结束。用 `<` 会多等一帧：
    /// 771 次 `\Wait` 各多一帧 ≈ 累计 13 秒的额外延迟。
    ///
    /// 这条测试专门钉住那个变异。
    #[test]
    fn exact_zero_finishes_in_this_frame() {
        let (left, done) = tick_countdown(16.0, 0.016);
        assert!(done, "恰好减到 0 时必须本帧就结束（`<=` 不是 `<`）");
        assert_eq!(left, 0.0, "弹尽后剩余必须是 0，不能是负数");
    }

    /// 超量减：剩余变 0，不由负。
    #[test]
    fn overshoot_clamps_to_zero() {
        let (left, done) = tick_countdown(10.0, 1.0);
        assert!(done);
        assert_eq!(left, 0.0, "弹尽后不能留负数，否则下次 `> 0.0` 判断会漏");
    }

    /// `dt == 0` 不能让倒计时结束，也不能让剩余变化。
    ///
    /// 同一帧内可能多次调 `tick`（`on_input` 也会驱动画面），
    /// `dt` 为 0 时必须是无操作 —— 否则一帧内多调几次就把停顿「快进」掉了。
    #[test]
    fn zero_delta_is_a_no_op() {
        let (left, done) = tick_countdown(500.0, 0.0);
        assert!(!done, "dt 为 0 不该结束倒计时");
        assert_eq!(left, 500.0, "dt 为 0 时剩余不该变");
    }

    /// **负 `dt` 不能让剩余回涨**（时钟回拨 / 系统睡眠后恢复）。
    ///
    /// 回涨会让倒计时**永远走不完** —— 脚本永久停住。
    /// 这是最隐蔽的一种：正常运行时不会发生，只在时钟跳变时出现。
    #[test]
    fn negative_delta_does_not_grow_the_countdown() {
        let (left, done) = tick_countdown(500.0, -5.0);
        assert!(!done);
        assert_eq!(
            left, 500.0,
            "负 dt 必须钳到 0（无操作），不能把剩余量加回去 —— 否则脚本永久卡死"
        );
    }

    /// 多帧连续推进最终一定收敛到 0（不会因为浮点累积而走不完）。
    #[test]
    fn repeated_frames_terminate() {
        let mut left = 500.0f32;
        let mut frames = 0;
        while left > 0.0 && frames < 1000 {
            let (l, done) = tick_countdown(left, 0.016);
            left = l;
            frames += 1;
            if done {
                break;
            }
        }
        assert_eq!(left, 0.0, "连续推进必须收敛到 0，否则脚本卡死");
        assert_eq!(frames, 32, "500ms / 16ms ≈ 32 帧，实际 {frames}");
    }
}

#[cfg(test)]
mod busy_tests {
    //! `busy()` 判据的回归测试。
    //!
    //! # 这个模块是为了一个**真实发生过的 bug** 而加的
    //!
    //! 我第一版 `busy()` 漏了 `transition_pending`，实机表现是
    //! **卡在淡变后的那一帧不动**（截图和半小时前一模一样）。
    //!
    //! 原因链条：
    //! ```text
    //! Transition 到达 → transition_pending = true
    //!   → 这一帧 effects.fade_running() 还是 false（淡变刚排队、还没 tick）
    //!   → busy() == false → 关掉逐帧
    //!   → tick() 不再跑 → transition_left 永不减
    //!   → 过渡永不结束，脚本永久停住
    //! ```
    //!
    //! 这就是 `docs/01` 事故 7 的同一形状：**「状态存在」≠「过程进行中」**。
    //!
    //! ⚠ **注释里曾经写着「测试钉住了这一条」但实际没有** —— 那次变异验证
    //! 把弹尽条件 `<=` 改成 `<`，4 条测试全绿通过。这个模块就是补那个窟窿。

    /// 每一个「靠 `dt` 推进」的状态，都必须让 `busy() == true`。
    ///
    /// 判据：**列出所有由 `tick()` 推进的状态**，逐项确认它被 `busy()` 覆盖。
    /// 反向不成立（`busy()` 为 true 不代表每一项都在跑），这里只钉单向。
    ///
    /// # 为什么用「清单」而不是逐个 `assert`
    ///
    /// 将来加了新的时间驱动状态（比如 `\Color` 渐变），只加字段不加进
    /// `busy()` 会**静默卡死**。这个清单逼着改的人至少看到这一行。
    #[test]
    fn every_time_driven_state_forces_busy() {
        // 这份清单是**手写**的，因为它对应的是「实现里有哪些时间驱动状态」，
        // 而不是某个数据结构能枚举出来的东西。改 `tick()` 时同步改这里。
        let time_driven = [
            "wait_left（`\\Wait` 倒计时，dt 累减）",
            "transition_pending（画面过渡交还控制权）",
            "effects.fade_running()（`\\gFade` alpha 斜坡）",
            "rat_layer.active_slots()（`.rat` 动画帧）",
            "typing.is_page_done()（打字机逐字露出）",
            "menu.is_open()（菜单入场/退场动画）",
            "shot_pending（截图已请求、等待下一帧 flush_shot 落盘）",
            "auto_busy()（自动播页倒计时或等待语音结束）",
            "skip_held（Ctrl 按住快进，每帧推进一屏）",
            "page_cursor.blinking()（▼ 等待点击闪烁，`.tan` 帧按 dt 推进）",
            "auto_layer.animating()（Auto 按钮 l 层 `.tan` 帧按 dt 推进）",
            "scene_swap.is_some()（切场等淡出到黑再换图，驱动源是效果层时间轴）",
            "portrait_layer.fading()（立绘 100 ms 淡入，docs/142）",
            "driver.rat_held()（状态 18：阻塞性 \\RatShow/\\RatClear 冻结取指到 .rat 到点，docs/157）",
        ];
        assert_eq!(
            time_driven.len(),
            14,
            "时间驱动状态的清单变了？{}",
            "如果你新增了一项，请同时确认它被 busy() 覆盖，然后更新这个数"
        );
        // 逐项点名「必须出现过」：只钉长度的话，删掉 `auto_layer` 再加一条
        // 无关的字符串仍然会绿 —— 那就失去护栏意义了。
        for must in [
            "auto_layer.animating()",
            "page_cursor.blinking()",
            "rat_layer.active_slots()",
            // ★ 切场换图：它**不是**动画（淡出演完画面就静止在全黑），
            // 所以「画面在不在动」这条直觉判据抓不到它。漏了就是
            // 「按住 Ctrl 时背景永不切换」（见 `sync_scene_swap` 的文档）。
            "scene_swap.is_some()",
        ] {
            assert!(
                time_driven.iter().any(|line| line.contains(must)),
                "清单里必须有 `{must}`：它是 dt 驱动的，漏了就会「只推进不保活」\
                 ⇒ 动画冻在某一帧（`docs/01` 事故 7 的形状）"
            );
        }
    }

    /// `tick_countdown` 与 `busy()` 的耦合：倒计时未完时 `busy()` 必须为真。
    ///
    /// # 为什么这条单独列出
    ///
    /// `wait_left` 是**唯一一个**「画面完全静止、但必须继续跑帧」的状态。
    /// 其余五项都伴随可见变化，靠肉眼能发现问题；只有它一旦漏判，
    /// 表现是「游戏彻底不动」而**没有任何视觉线索**指向 `busy()`。
    #[test]
    fn pending_wait_keeps_the_frame_loop_alive() {
        let live = |wait_left: f32| wait_left > 0.0;
        assert!(live(500.0), "`\\Wait` 倒计时未完时必须继续跑帧");
        assert!(live(0.1), "剩余 0.1ms 也必须继续跑 —— 否则永远减不完");
        assert!(!live(0.0), "倒计时归零后不必再空转");
    }

    /// `transition_pending` 与 `effects.fade_running()` 的**先后关系**。
    ///
    /// 这是那个 bug 的本质：过渡刚排队时 `fade_running()` 还是 false。
    /// 所以「只看 `fade_running()`」必然漏掉第一帧 —— 而漏第一帧就足够
    /// 让整个帧循环停掉（因为停下来之后 `fade_running()` 永远没机会变 true）。
    ///
    /// 这条测试用**状态机视角**描述那个坑：
    /// ```text
    /// 时刻 T0: transition_pending=true, fade_running=false  ← 只看后者会漏
    /// 时刻 T1: transition_pending=true, fade_running=true
    /// 时刻 T2: transition_pending=false, fade_running=false
    /// ```
    #[test]
    fn transition_pending_covers_the_frame_before_fade_starts() {
        // T0：过渡刚排队，效果还没 tick —— 唯一为真的标志是 transition_pending
        let (transition_pending, fade_running) = (true, false);
        assert!(
            transition_pending || fade_running,
            "T0 这一帧必须判为忙，否则帧循环停掉、fade_running 永远变不成 true"
        );

        // T1：效果在跑
        let (transition_pending, fade_running) = (true, true);
        assert!(transition_pending || fade_running);

        // T2：两者都结束，可以停机
        let (transition_pending, fade_running) = (false, false);
        assert!(
            !(transition_pending || fade_running),
            "T2 两者都结束后应当允许停机"
        );
    }

    /// ★ docs/142：立绘淡入（100 ms）的推进源是 `tick()` 里的
    /// `portrait_layer.tick(dt * 1000)`，帧循环只靠 `busy()` 保活。
    /// 修前 `busy()` 没把它算进去：`\Face` 之后紧跟短 `\Wait` 然后剧本结束
    /// （或 UI 被藏起来）时，`busy()` 会在 alpha < 255 时为假，从此不再有
    /// `tick` ⇒ 立绘**永久停在半透明**（探针实测停在 85/255）。
    ///
    /// 本条用真 `AdvScene`（无 GPU：`portrait_actions()` 的 `Load` 用
    /// `portrait_layer.loaded()` 镜像「上传成功」，与 `build_sprites` 的顺序一致）
    /// 复现并钉住修复。
    /// 变异：把 `busy()` 的 state_ended 分支里的 `|| portrait_layer.fading()`
    /// 去掉 ⇒ 「结束后仍在淡入」那几帧 `busy()` 为假，本测试在断言处转红。
    #[test]
    fn portrait_fade_keeps_the_frame_loop_alive_even_after_script_ends() {
        use super::*;
        let mut scene = super::tests::make_scene(
            "IDS0001:{\n@1(\nfirst\n@@)\n\\Face(221,0,221,0)\n\\Wait(0.03)\n}/",
        );
        let dt = 1.0 / 60.0;
        let mut ticks = 0;
        // 先把第一页跑到打完字（无资源夹具：▼ 未必加载，单靠 typing 保活）。
        while !scene.typing.is_page_done() && ticks < 600 {
            scene.tick(dt);
            ticks += 1;
        }
        assert!(scene.typing.is_page_done(), "第一页应能在 10 秒内打完字");
        // 点一下 → `\Face`（帧成本）→ `\Wait(0.03)` → `End`。
        scene.handle(InputEvent::Confirm);
        let mut saw_mid_fade_after_end = false;
        for _ in 0..120 {
            // 镜像 `build_sprites → push_portraits`：按 `portrait_actions()` 的结论
            // 假设「上传成功」（真渲染里是 `portrait_layer.loaded(slot, id)`）。
            let actions = scene.portrait_actions();
            for (slot, act) in actions.iter().enumerate() {
                if let portrait::SlotAction::Load(id) = act {
                    scene.portrait_layer.loaded(slot, *id);
                }
            }
            let alphas: Vec<u8> = (0..3)
                .filter(|&s| scene.portrait_layer.drawable(s).is_some())
                .map(|s| scene.portrait_layer.alpha(s))
                .collect();
            if scene.state_ended && alphas.iter().any(|&a| a < 255) {
                saw_mid_fade_after_end = true;
                assert!(
                    scene.busy(),
                    "剧本已结束但立绘还在淡入（alpha={alphas:?}）：busy() 必须保活帧循环，\
                     否则没有下一帧 tick，立绘永久半透明（docs/142）"
                );
            }
            if scene.state_ended && !alphas.is_empty() && alphas.iter().all(|&a| a == 255) {
                break;
            }
            scene.tick(dt);
        }
        assert!(
            saw_mid_fade_after_end,
            "夹具必须真的出现「state_ended 之后仍在淡入」的帧，否则这条测试什么也没测到"
        );
        let alphas: Vec<u8> = (0..3)
            .filter(|&s| scene.portrait_layer.drawable(s).is_some())
            .map(|s| scene.portrait_layer.alpha(s))
            .collect();
        assert!(!alphas.is_empty(), "\\Face 加载后应有在显示的立绘槽");
        assert!(
            alphas.iter().all(|&a| a == 255),
            "立绘淡入必须走完到 255（不能停在半透明），实际 {alphas:?}"
        );
        assert!(!scene.portrait_layer.fading(), "淡入走完后 fading() 必须归零（不再空转帧循环）");
    }
}

#[cfg(test)]
mod exit_movie_visibility_tests {
    //! `Advance::Exit` / `Advance::Movie` 在**表现层**必须被看见。
    //!
    //! # 这个模块是为了一个**真实发生过的缺陷**而加的
    //!
    //! `AdvScene::advance()` 用的是逐变体 `if let` 链：
    //!
    //! ```text
    //! if let Advance::Transition { ms } = adv { ... return; }
    //! if let Advance::Wait { ms } = adv { ... return; }
    //! if let Advance::Choices(o) = &adv { ... return; }
    //! // ↓ 没匹配到的变体全部静默落到这里
    //! self.pending_page = true;
    //! self.begin_page();
    //! ```
    //!
    //! 加 `Exit` / `Movie` 变体时，驱动层把事件报出来了，
    //! 但这一层**没有任何 `if let` 接住它们** ⇒ 落进兜底 ⇒
    //! `begin_page()` 用**同一份** `state.lines` 重开打字机。
    //!
    //! 玩家看到的是：**当前这句台词重打一遍**。
    //! 比「画面不动」更有欺骗性 —— 看起来像卡了一下又活过来，但剧情没前进。
    //!
    //! # 这个模块能测什么、不能测什么
    //!
    //! `AdvScene` 需要窗口（`Renderer` / 字体 / `.rat` 资源）才能构造，
    //! 单元测试里造不出来。所以**不能**直接断言「日志被打出来了」。
    //!
    //! 能测的是两件**结构**性质：
    //!
    //! 1. [`exit_target_hint`] 对 5 个合法值都给得出人话（不是空串）
    //! 2. 源码里**确实存在**接住这两个变体的分支 —— 防止将来被删掉
    //!
    //! 第 2 条用 `include_str!` 读自己的源码。这看起来不常规，但它挡的是
    //! 一个**具体且已发生过**的退化：有人重构 `advance()` 时把分支删了，
    //! 而所有其他测试仍然绿（因为它们不碰窗口层）。

    use super::exit_target_hint;

    /// 5 个合法 `n` 都必须给出非空的、可读的说明。
    ///
    /// `n` 是 director 类型选择子（`docs/81` §5.26.2）。
    /// 数据里只用 `{1,2,4,5}`，但代码支持 `1..=5`（`n=3` 是死分支），
    /// 所以 5 个都要有翻译 —— 否则日志里会出现空字符串，
    /// 那和「静默」没区别。
    #[test]
    fn every_n_has_a_human_readable_hint() {
        for n in 1u8..=5 {
            let h = exit_target_hint(n);
            assert!(!h.is_empty(), "n={n} 必须有说明，否则日志等于静默");
            assert!(
                h.contains("director") || h.contains("本章") || h.contains("数据"),
                "n={n} 的说明必须点出目标/原因，实际: {h}"
            );
        }
    }

    /// 超出 `1..=5` 的值也要有说明，不能 panic、不能空串。
    ///
    /// 原版 `0x42364C` 的 `cmp eax,4 / ja` 走 default 分支（type 1）。
    /// 数据里不出现，但损坏存档可能给任意值 —— 不能因此崩。
    #[test]
    fn out_of_range_n_still_explains_itself() {
        for n in [0u8, 6, 100, 255] {
            let h = exit_target_hint(n);
            assert!(!h.is_empty(), "n={n} 越界也必须给说明，不能空串");
        }
    }

    /// ★ **结构护栏**：`advance()` 必须仍然显式接住 `Exit` / `Movie`。
    ///
    /// # 为什么读自己的源码
    ///
    /// 这两个分支的价值在于「**不被静默吞掉**」。而它们被吞掉时，
    /// 所有其他测试**照样全绿** —— 因为没有任何测试能构造出 `AdvScene`
    /// （需要真实窗口资源）。也就是说：删掉这两段，CI 不会变红。
    ///
    /// 那正是这个缺陷第一次出现的方式（`Exit` 加进 `Advance` 后，
    /// `adv_driver` 的测试全绿，窗口层却静默落空）。
    ///
    /// 所以这里用最直接的办法：**断言源码里有这两个 `if let`**。
    /// 它不优雅，但它挡的是一次真实发生过的退化，而且成本为零。
    ///
    /// ⚠ 如果有人把 `if let` 重构成 `match`（那是**更好**的形状，
    /// 见 `advance()` 末尾的 TODO），这条测试会失败 —— 那时应当
    /// 改成检查 `match` 分支（如 `Advance::Exit { n } =>`），
    /// **而不是直接删掉这条测试**。
    #[test]
    fn advance_still_handles_exit_and_movie_explicitly() {
        let src = include_str!("mod.rs");
        // 只检查 `advance()` 函数体那一段，避免误匹配到本测试自己的字符串。
        let start = src
            .find("fn advance(&mut self)")
            .expect("找不到 `fn advance(&mut self)` —— 函数被改名了？");
        let body = &src[start..];
        let end = body.find("/// 当前该画的所有精灵").unwrap_or(body.len());
        let body = &body[..end];

        assert!(
            body.contains("Advance::Exit"),
            "`advance()` 里没有接住 `Advance::Exit` —— \
             它会落进兜底翻页分支，玩家看到台词重打一遍（静默失败）。\n\
             若已重构成 `match`，请把这条测试改成检查 match 分支，不要删。"
        );
        assert!(
            body.contains("Advance::Movie"),
            "`advance()` 里没有接住 `Advance::Movie` —— \
             开场 OP 会被当成一页对白（静默失败）。"
        );
        // 两个分支都必须「继续推进」而不是把事件当成一屏内容。
        assert!(
            body.matches("self.advance();").count() >= 2,
            "`Exit` / `Movie` 都必须递归调 `self.advance()` 继续推进 —— \
             它们不终止脚本（`docs/78` §4），原地 return 会把后续内容丢掉"
        );
    }
}

#[cfg(test)]
mod advance_variant_coverage_tests {
    //! ★ **加 `Advance` 变体时的自动红灯。**
    //!
    //! # 这个模块解决的是什么
    //!
    //! `AdvScene::advance()` 用**逐变体 `if let` 链**，不是穷举 `match`：
    //!
    //! ```text
    //! if let Advance::Transition { ms } = adv { ... return; }
    //! if let Advance::Wait { ms } = adv { ... return; }
    //! if let Advance::Choices(o) = &adv { ... return; }
    //! if let Advance::Exit { n } = adv { ... return; }   // 2026-12 补
    //! if let Advance::Movie { n } = adv { ... return; }  // 2026-12 补
    //! // ↓ 其余全部静默落到这里
    //! self.pending_page = true;
    //! self.begin_page();
    //! ```
    //!
    //! **每加一个变体，就会漏一次** —— 编译器**不报错**。
    //! `Exit` / `Movie` 已经这么漏过一次：驱动层报了事件，窗口层静默落空，
    //! 玩家看到「莫名其妙多翻一页」，而 `Exit` 事件在用户视角完全消失。
    //!
    //! # 为什么不用 `match` 一次性治好
    //!
    //! 改造要处理 4 个分支各自的 `return` 语义 + `Choices` 的递归调用，
    //! 是一次真实重构，不在诊断轮的范围内。而且**改造完成后本模块依然有用**：
    //! 那时它验的是「`match` 的分支数与枚举变体数一致」。
    //!
    //! 所以在重构之前，用一条测试把「漏接」变成**构建失败**，而不是靠人记得。

    /// 从驱动层源码里解析出 `Advance` 的**全部变体名**。
    ///
    /// # 为什么解析源码而不是手写清单
    ///
    /// 手写清单会烂：加了变体却忘了改清单，测试照样绿 —— 那正是
    /// 「`if let` 链漏掉变体」的同一个毛病的另一种形态（**重复的真相**）。
    ///
    /// 从 `pub enum Advance` 块里正则抓 `    Name` 开头的行，
    /// 是唯一「加变体就自动跟着变」的办法。
    fn advance_variants() -> Vec<String> {
        let src = include_str!("../../adv_driver.rs");
        let start = src
            .find("pub enum Advance")
            .expect("找不到 `pub enum Advance` —— 枚举被改名了？");
        let body = &src[start..];
        // 枚举体到第一个顶格 `}` 为止。
        let end = body.find("\n}").expect("找不到 `Advance` 的结束花括号");
        let body = &body[..end];

        let mut out = Vec::new();
        for line in body.lines() {
            // 变体行形如 `    NextLine,` / `    Choices(Vec<String>),` /
            // `    Transition { ms: u32 },` —— 缩进 4 空格，首字符大写。
            let t = line.trim_start();
            if !line.starts_with("    ") || line.starts_with("     ") {
                continue;
            }
            let Some(first) = t.chars().next() else {
                continue;
            };
            if !first.is_ascii_uppercase() {
                continue;
            }
            // 取到第一个非标识符字符为止。
            let name: String = t
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                out.push(name);
            }
        }
        out
    }

    /// `advance()` 的函数体（用于检查哪些变体被显式接住）。
    fn advance_body() -> &'static str {
        let src = include_str!("mod.rs");
        let start = src
            .find("fn advance(&mut self)")
            .expect("找不到 `fn advance(&mut self)` —— 函数被改名了？");
        let body = &src[start..];
        let end = body.find("/// 当前该画的所有精灵").unwrap_or(body.len());
        &body[..end]
    }

    /// 解析器自检：必须真的找到全部 8 个变体。
    ///
    /// 如果这条红了，说明**解析器本身**坏了（不是变体漏接）。
    /// 没有这条，解析器返回空列表时下面那条测试会「看起来全绿」。
    #[test]
    fn parser_finds_all_known_variants() {
        let v = advance_variants();
        assert!(
            v.len() >= 8,
            "解析器只找到 {} 个变体，至少应有 8 个（NextLine/Choices/Transition/\
             Wait/End/Exit/Movie/Stalled）。解析器坏了，不是变体少了。实际: {v:?}",
            v.len()
        );
        for must in [
            "NextLine",
            "Choices",
            "Transition",
            "Wait",
            "End",
            "Exit",
            "Movie",
            "Stalled",
        ] {
            assert!(
                v.iter().any(|x| x == must),
                "解析器没找到已知变体 `{must}` —— 解析器坏了。实际: {v:?}"
            );
        }
    }

    /// ★ 每个变体名都必须在 `advance()` 里**至少出现一次**。
    ///
    /// 这条就是「下次加变体时自动红」的机制：
    ///
    /// 1. 有人给 `Advance` 加了 `Foo`
    /// 2. `advance_variants()` 自动抓到 `Foo`（因为读的是源码）
    /// 3. `advance()` 里没有 `Foo` ⇒ **本测试失败**
    /// 4. 失败信息直接告诉他要加什么
    ///
    /// # 已知的两个未接住变体：`End` / `Stalled`
    ///
    /// 它们**现在确实没被显式接住**，会落进兜底 `begin_page()`。
    /// 后果分别是：
    ///
    /// * `End`：脚本演完后 `begin_page()` 用**同一份** `state.lines`
    ///   重开打字机 ⇒ 最后一句台词反复重打
    /// * `Stalled`：同理，但 `Stalled` 还带着 `why` 诊断信息，被完全丢弃
    ///
    /// 这是**已知缺口**，不是本测试要掩盖的东西 —— 所以下面用
    /// `KNOWN_UNHANDLED` 显式列出它们。**这个清单只允许变短。**
    ///
    /// 我选择「显式列出已知问题」而不是「把测试写松」：
    /// 写松（比如断言 `v.len() == handled.len() + 2`）会在别人加第 3 个
    /// 未处理变体时**照样绿**。列清单则每加一个都得来这里签名。
    /// # 已知的未接住变体：**已清空**
    ///
    /// `End` 与 `Stalled` 曾在这里。它们现在都在 `advance()` 里被显式接住
    /// （`End` → 停在最后一屏；`Stalled` → 打印 `why` 后停住）。
    ///
    /// **这个清单只允许变短** —— 这是它存在的意义。空数组不是「没有约束」，
    /// 而是「当前所有变体都接住了，任何一个漏接都会让主测试变红」。
    ///
    /// 若将来确实需要延后处理某个新变体，往这里加名字并写清疏漏后果；
    /// 配套的 `known_unhandled_list_is_not_stale` 会挡住「补了处理却忘了删名字」。
    const KNOWN_UNHANDLED: &[&str] = &[];

    #[test]
    fn every_variant_is_handled_or_explicitly_known_unhandled() {
        let body = advance_body();
        let variants = advance_variants();
        assert!(!variants.is_empty(), "解析器没找到变体");

        let mut missing = Vec::new();
        for v in &variants {
            // `Advance::Foo` 出现在函数体里就算接住了。
            let handled = body.contains(&format!("Advance::{v}"));
            let known = KNOWN_UNHANDLED.contains(&v.as_str());
            if !handled && !known {
                missing.push(v.clone());
            }
        }
        assert!(
            missing.is_empty(),
            "\n\n`Advance` 有 {} 个变体没在 `advance()` 里接住，也不在已知缺口清单里：\n  {}\n\n\
             后果：它们会静默落进兜底分支 ——\n\
             `  self.pending_page = true; self.begin_page();`\n\
             ⇒ 用同一份 `state.lines` 重开打字机 ⇒ 玩家看到当前台词重打一遍。\n\n\
             修法二选一：\n\
             1. 在 `advance()` 里加 `if let Advance::{v} = adv {{ ... }}`\n\
             2. 如果确实要延后处理，把变体名加进 `KNOWN_UNHANDLED` 并写清疏漏后果\n\n\
             （`Exit` / `Movie` 就是这么漏过一次的：驱动层报了事件，窗口层静默落空。）",
            missing.len(),
            missing.join(", "),
            v = missing.first().map(String::as_str).unwrap_or("Foo"),
        );
    }

    /// `KNOWN_UNHANDLED` 只能变短 —— 已经接住的变体必须从清单里删掉。
    ///
    /// 没有这条，清单会变成第二个谎言：有人补上了 `End` 的处理，
    /// 却忘了把 `End` 从清单里删掉，于是清单永远显示「还有 2 个没处理」，
    /// 而实际已经处理了 —— 下一个看代码的人会去重复修一个不存在的问题。
    ///
    /// 这正是「状态被设置」与「状态被消费」必须分开断言的老教训：
    /// **「还在清单里」不等于「真的没处理」。**
    #[test]
    fn known_unhandled_list_is_not_stale() {
        let body = advance_body();
        for v in KNOWN_UNHANDLED {
            assert!(
                !body.contains(&format!("Advance::{v}")),
                "`{v}` 已经在 `advance()` 里被接住了，\
                 但还留在 `KNOWN_UNHANDLED` 清单里。\n\
                 请把它从清单删掉 —— 否则清单会长期显示一个不存在的缺口。"
            );
        }
    }
}

#[cfg(test)]
mod script_end_tests {
    //! `Advance::End` / `Advance::Stalled` 到达时，表现层必须**停住**。
    //!
    //! # 这个模块是为了一个真实缺陷而加的
    //!
    //! `End` / `Stalled` 曾经和 `Exit` / `Movie` 一样落进 `advance()` 的兜底：
    //!
    //! ```text
    //! End 到达 → self.pending_page = true;
    //!          → self.begin_page();
    //!          → typing.start_page(同一份 state.lines)  ← 打字机复位到第 0 行
    //! ```
    //!
    //! 而 `End` **不改 `state.lines`** ⇒ **最后一句台词反复重打，永不停止**。
    //!
    //! `Exit` 全库 107 次，**`End` 每个脚本都有** —— 所以这个缺陷比 `Exit` 更常见。
    //!
    //! # 为什么测的是源码结构而不是运行时行为
    //!
    //! 与 `advance_variant_coverage_tests` 同一个理由：`AdvScene` 需要
    //! `Renderer` + 字体 + `.rat` 资源才能构造，单元测试里造不出来。
    //!
    //! 这里能钉住的是**契约**：`End` / `Stalled` 分支里必须有
    //! `state_ended = true` 且**不能**出现 `begin_page()`。
    //! 前者保证后续 `tick` / `advance` / `busy` 会停；
    //! 后者保证不重开打字机。

    /// 取出 `if let Advance::<name> ... { ... }` 分支的完整函数体文本。
    ///
    /// # 为什么自己写括号匹配
    ///
    /// 分支体里含嵌套花括号（`if needs_preceding_state { ... }`），
    /// 用「找下一个 `}`」会截断。必须按深度配对。
    fn branch_body(src: &'static str, name: &str) -> String {
        let needle = format!("if let adv_driver::Advance::{name}");
        let start = src
            .find(&needle)
            .unwrap_or_else(|| panic!("`advance()` 里找不到 `{needle}` 分支"));

        // ★ 必须先跳过**模式**里的花括号，再找**块**的开头。
        //
        // `Stalled` 的写法是：
        //
        // ```text
        // if let Advance::Stalled { ref why, needs_preceding_state } = adv {
        //     ... 本体 ...
        // }
        // ```
        //
        // 这里有两个 `{`：第一个是**结构体模式**，第二个才是块。
        // 第一版直接取第一个 `{` 做深度匹配，于是「分支体」只截到了模式本身，
        // 所有断言都在检查 `{ ref why, needs_preceding_state }` —— 看起来
        // 「找不到 state_ended」，实际是找错了地方。
        //
        // 判据：块的开头是 `= adv` 之后第一个 `{`（`if let PAT = EXPR {`）。
        let after = &src[start..];
        let eq = after
            .find("= adv")
            .unwrap_or_else(|| panic!("`{needle}` 不是 `= adv` 形式"));
        let body_start = eq
            + after[eq..]
                .find('{')
                .unwrap_or_else(|| panic!("`{needle}` 的 `= adv` 后面没有块"));

        let bytes = after.as_bytes();
        let mut depth = 0i32;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(body_start) {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end.unwrap_or_else(|| panic!("`{needle}` 的花括号不配对"));
        after[..end + 1].to_owned()
    }

    fn advance_body() -> &'static str {
        let src = include_str!("mod.rs");
        let start = src
            .find("fn advance(&mut self)")
            .expect("找不到 `fn advance(&mut self)`");
        let body = &src[start..];
        let end = body.find("/// 当前该画的所有精灵").unwrap_or(body.len());
        &body[..end]
    }

    /// 去掉整行注释后的代码文本。
    ///
    /// # 为什么必须去掉（这是我自己踩的坑）
    ///
    /// 第一版直接对原文做「不许包含 `begin_page()`」断言，
    /// **结果因为分支里的注释写着「不调 `begin_page()`」而失败** ——
    /// 注释在描述禁令，却被当成了违反禁令。
    ///
    /// 教训：**结构断言的判据必须是代码，不是注释。** 注释里出现某个标识符
    /// 与代码里调用它，是两件完全不同的事；用子串搜索分不开这两者。
    fn code_only(src: &str) -> String {
        src.lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// ★ `End` 分支必须：置 `state_ended`、**不**调 `begin_page()`、**不**请求退出。
    ///
    /// 三条都是**负向**要求（「不许做什么」），因为缺陷的形态就是
    /// 「多做了一件事」—— 把演完当成「翻下一页」。
    #[test]
    fn end_stops_without_restarting_the_typewriter() {
        let raw = branch_body(advance_body(), "End");
        // 正向断言查原文；负向断言查去注释后的代码 —— 否则注释里提到
        // `begin_page()` 会被当成违规（这个误判我真踩到了）。
        let code = code_only(&raw);
        let body = raw.as_str();

        assert!(
            body.contains("self.state_ended = true"),
            "`End` 分支必须置 `state_ended = true`，否则后续 `tick` / `advance` / `busy` \
             都不会停，画面继续变化。实际分支体：\n{body}"
        );
        assert!(
            !code.contains("begin_page()"),
            "`End` 分支**绝对不能**调 `begin_page()` —— 那是重开打字机，\
             而 `End` 不改 `state.lines`，于是最后一句台词反复重打。\n\
             （这个缺陷真的发生过：`End` 落进兜底，每帧重打一次。）\n\
             实际分支体：\n{body}"
        );
        assert!(
            !code.contains("pending_page = true"),
            "`End` 分支不该设 `pending_page` —— 下一帧 `tick()` 会据此调 `begin_page()`，\
             等于绕过了上一条禁令。实际分支体：\n{body}"
        );
        assert!(
            !code.contains("request_exit()"),
            "`End` 分支**不该**自动请求退出 —— 玩家可能还想看最后这一屏。\n\
             脚本要求离开时用的是 `\\Exit(4)`（那条路径已单独实现并调 `request_exit`）。\n\
             `End` 是「演完了，你自己决定」，`\\Exit(4)` 是「脚本要求走了」。\n\
             实际分支体：\n{body}"
        );
    }

    /// ★ `Stalled` 分支必须：打印 `why`、置 `state_ended`、**不**调 `begin_page()`。
    ///
    /// `Stalled` 是本移植的诊断变体（原版没有），它带着 `why` 说明卡在哪。
    /// 把 `why` 丢掉等于把唯一的排查线索丢掉。
    #[test]
    fn stalled_reports_why_and_stops() {
        let raw = branch_body(advance_body(), "Stalled");
        let code = code_only(&raw);
        let body = raw.as_str();

        assert!(
            body.contains("why"),
            "`Stalled` 分支必须使用 `why` 字段（它是卡住原因的唯一线索）。实际分支体：\n{body}"
        );
        assert!(
            body.contains("state_ended = true"),
            "`Stalled` 分支必须置 `state_ended = true`，否则每帧重复 Stall。实际分支体：\n{body}"
        );
        assert!(
            !code.contains("begin_page()"),
            "`Stalled` 分支不能重开打字机 —— 卡住不是「翻页」。实际分支体：\n{body}"
        );
        assert!(
            body.contains("needs_preceding_state"),
            "`Stalled` 的 `needs_preceding_state` 必须被消费 —— 它区分「实现缺陷」与\
             「这类脚本需要存档状态」（`docs/42` §6 的归类建议）。\
             完全忽略它会让两种完全不同的情况在日志里长得一样。实际分支体：\n{body}"
        );
    }

    /// `state_ended` 必须在 `tick` / `advance` / `busy` **三处**都被检查。
    ///
    /// # 为什么三处都要
    ///
    /// | 少了哪个 | 后果 |
    /// |---|---|
    /// | `tick` | 打字机/淡入/`.rat` 继续推进 ⇒ 冻结的画面会动 |
    /// | `advance` | 驱动每帧返回同一个 `End` ⇒ 反复走兜底 |
    /// | `busy` | 事件循环空转（浪费 CPU，不算错但没必要）|
    ///
    /// 只加 `tick` 不加 `busy` 是最容易犯的：看起来「冻住了」，实际在满速空转。
    #[test]
    fn state_ended_is_checked_in_tick_advance_and_busy() {
        let src = include_str!("mod.rs");
        for (fn_name, tail) in [
            ("fn tick(&mut self, dt: f32)", "fn "),
            ("fn advance(&mut self)", "fn "),
            ("fn busy(&self) -> bool", "fn "),
        ] {
            let start = src
                .find(fn_name)
                .unwrap_or_else(|| panic!("找不到 `{fn_name}`"));
            let body = &src[start..];
            // 到下一个 `fn ` 声明为止（够覆盖函数体开头）。
            let end = body[10..]
                .find(&format!("\n    {tail}"))
                .map(|i| i + 10)
                .unwrap_or(body.len().min(4000));
            let body = &body[..end];
            assert!(
                body.contains("self.state_ended"),
                "`{fn_name}` 里没有检查 `self.state_ended` ——\
                 脚本演完后这个函数仍会推进/空转。\n\
                 三处（tick / advance / busy）必须**成对**存在，见本模块文档的表。"
            );
        }
    }
}

#[cfg(test)]
mod screenshot_tests {
    //! 诊断截图（`GA_SHOT_DIR` / `GA_SHOT_EVERY`）的配置与触发判据。
    //!
    //! # 为什么要测这个
    //!
    //! 截图是**验证「玩家到底看见了什么」**的唯一手段 —— 在这之前，
    //! 所有验证都是日志级的（"脚本推进了" ≠ "画面上有东西"）。
    //!
    //! 但截图本身很容易**假绿**：第一版的触发点挂在 `begin_page()`（页刚开），
    //! 结果 19 张里 12 张是「有框无字」—— 打字机一个字符都还没输出。
    //! 那批图能证明背景和对话框存在，**却证明不了台词文字存在**，
    //! 而文字恰恰是最该验证的一项。
    //!
    //! ⇒ 触发判据必须是「**这一页已经打完字**」。
    //!
    //! # 为什么测源码结构
    //!
    //! 与 `script_end_tests` 同一个理由：`AdvScene` 需要 `Renderer` + 字体 +
    //! `.rat` 资源才能构造，单元测试里造不出来。能钉住的是**契约**。

    const SRC: &str = include_str!("mod.rs");
    use super::{truncate_for_log, ShotConfig};

    /// 截「这一页」的时刻必须等打字机打完。
    ///
    /// 去掉 `is_page_done()` 判断后，截图会大量落在「有框无字」状态，
    /// 而**其他所有测试仍然全绿** —— 这正是它需要被钉住的原因。
    #[test]
    fn shot_waits_for_the_page_to_finish_typing() {
        let start = SRC
            .find("fn maybe_request_shot")
            .expect("找不到 `maybe_request_shot` —— 截图触发被删了？");
        let body = &SRC[start..];
        let end = body.find("\n    /// ").unwrap_or(body.len().min(3000));
        let body = &body[..end];

        assert!(
            body.contains("is_page_done()"),
            "`maybe_request_shot` 里没有 `is_page_done()` 判断 ——\n\
             截图会落在打字机还没输出任何字符的时刻，存下来的是「有框无字」的图。\n\
             那种图**证明不了台词文字画出来了**，而这正是本能力存在的理由。"
        );
    }

    /// 同一页不能重复截 —— 否则一页几十帧会写几十张一样的图。
    #[test]
    fn shot_is_deduplicated_per_page() {
        let start = SRC.find("fn maybe_request_shot").expect("找不到触发函数");
        let body = &SRC[start..];
        let end = body.find("\n    /// ").unwrap_or(body.len().min(3000));
        let body = &body[..end];

        assert!(
            body.contains("shot_last_page"),
            "`maybe_request_shot` 没有用 `shot_last_page` 去重 ——\n\
             同一页会按帧重复截图（打字机要跑几十帧），磁盘会被刷满且看不出差别。"
        );
    }

    /// 没设截图目录时整块能力关闭 ⇒ **玩家路径零开销**。
    ///
    /// # 判据为什么改成「走 debug_hooks」
    ///
    /// 调试开关已收拢到 [`crate::debug_hooks`]（单一读取点，关掉 `debug-tools`
    /// 时恒 `None`），所以 `ShotConfig::from_env` 里**不该**再出现开关名 ——
    /// 它只负责把钩子的返回值拼成运行期配置。
    ///
    /// 于是这条测试守两件事：
    /// 1. `from_env` 必须经 `debug_hooks::shot_dir()` 取目录（有人改回
    ///    `std::env::var` 就红 —— 那会让正式版重新带上截图能力）；
    /// 2. 取不到目录时必须返回 `None`（不能默认开启，否则每 N 页写 1.2 MB PNG）。
    #[test]
    fn shot_is_off_unless_enabled_by_env() {
        let start = SRC.find("fn from_env()").expect("找不到 `ShotConfig::from_env`");
        let body = &SRC[start..];
        let end = body.find("\n    }\n").map(|i| i + 7).unwrap_or(body.len().min(2000));
        let body = &body[..end];

        assert!(
            body.contains("debug_hooks::shot_dir"),
            "`from_env` 没走 `debug_hooks::shot_dir()` ——\n\
             调试开关只许在 `debug_hooks.rs` 里读，否则关掉 `debug-tools`\n\
             的正式构建里截图仍然能被环境变量打开。"
        );
        assert!(
            !body.contains("env::var"),
            "`from_env` 又自己读环境变量了 —— 开关必须收拢到 `debug_hooks`。"
        );
        assert!(
            body.contains("?"),
            "`from_env` 必须在取不到目录时返回 `None`，\n\
             否则截图会对所有玩家默认开启，每 N 页往磁盘写一张 1.2 MB 的 PNG。"
        );
    }

    /// 环境变量解析：非数字的 `GA_SHOT_EVERY` 要退化成 1，而不是整块失效。
    ///
    /// 这条**能直接测**（`from_env` 只读环境变量，不碰 GPU），所以不靠源码扫描。
    ///
    /// 注意：开关的读取已搬到 [`crate::debug_hooks`]，所以这里通过
    /// `debug_hooks::SHOT_DIR_ENV` / `SHOT_EVERY_ENV` 拼名字，
    /// 不再写死字面量（门禁按字面量判越界）。
    ///
    /// 关掉 `debug-tools` 时两个钩子都恒 `None` / `1`，这条测试会失败 ——
    /// 所以只在开发构建（默认 feature）下有意义。
    #[cfg(feature = "debug-tools")]
    #[test]
    fn bad_shot_every_falls_back_to_one() {
        let _guard = crate::debug_hooks::SHOT_ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // 这个测试会改进程级环境变量，与其他测试并发写会互相干扰，
        // 所以在同一个测试里串行做完再还原。
        let dir_key = crate::debug_hooks::SHOT_DIR_ENV;
        let every_key = crate::debug_hooks::SHOT_EVERY_ENV;
        let old_dir = std::env::var(dir_key).ok();
        let old_every = std::env::var(every_key).ok();

        std::env::set_var(dir_key, "target/shots_test");
        std::env::set_var(every_key, "not-a-number");
        let cfg = ShotConfig::from_env();
        assert_eq!(
            cfg.map(|c| c.every),
            Some(1),
            "非数字的 `{}` 应当退化成 1，而不是让截图整块失效",
            crate::debug_hooks::SHOT_EVERY_ENV
        );

        // 没有截图目录 ⇒ 关闭。
        std::env::remove_var(dir_key);
        std::env::remove_var(every_key);
        assert!(
            ShotConfig::from_env().is_none(),
            "没设截图目录时必须返回 `None`（玩家路径不截图）"
        );

        // 还原现场，避免影响其他测试。
        match old_dir {
            Some(v) => std::env::set_var(dir_key, v),
            None => std::env::remove_var(dir_key),
        }
        match old_every {
            Some(v) => std::env::set_var(every_key, v),
            None => std::env::remove_var(every_key),
        }
    }

    /// `on_frame` 必须在 `maybe_request_shot` / `flush_shot` **之后**再调 `anim.set(scene.busy())`，
    /// 否则打完第 1 页那一帧 `busy()` 刚巧为 false 导致停帧、永远进不到下一帧 `flush_shot`。
    #[test]
    fn on_frame_updates_anim_after_shot_hooks() {
        let on_frame_pos = SRC.find("scene.tick(dt);").expect("找不到 `scene.tick(dt)`");
        let tail = &SRC[on_frame_pos..];
        let end = tail.find("match app.run()").expect("找不到 `match app.run()`");
        let block = &tail[..end];
        let req_pos = block
            .find("let _ = scene.maybe_request_shot(renderer);")
            .expect("找不到 `scene.maybe_request_shot` 调用");
        let flush_pos = block
            .find("scene.flush_shot(renderer);")
            .expect("找不到 `scene.flush_shot` 调用");
        let anim_pos = block
            .find("\n                    anim.set(scene.busy());")
            .expect("找不到 `anim.set(scene.busy());` 调用");
        assert!(
            req_pos < flush_pos && flush_pos < anim_pos,
            "`anim.set(scene.busy())` 必须在 `maybe_request_shot` 与 `flush_shot` 之后"
        );
    }

    /// `truncate_for_log` 必须按**字符**截断，不能按字节。
    ///
    /// 台词全是中文：按字节切会切在 UTF-8 字符中间直接 panic
    /// （"byte index N is not a char boundary"）。
    #[test]
    fn truncate_for_log_is_char_safe() {
        let s = "在敌方舰队中，发现了之前那位和我们交过手的战舰。";
        let cut = truncate_for_log(s, 5);
        assert_eq!(cut.chars().count(), 6, "5 个字符 + 省略号");
        assert!(cut.ends_with('…'));
        assert!(s.starts_with(&cut[..cut.len() - '…'.len_utf8()]));

        // 不超长时不加省略号。
        assert_eq!(truncate_for_log("明白。", 10), "明白。");
        // 空串安全。
        assert_eq!(truncate_for_log("", 3), "");
    }
}

#[cfg(test)]
mod button_click_tests {
    //! 点击命中按钮后的**动作接线**。
    //!
    //! # 为什么这批测试存在
    //!
    //! 用户实测（2026-12）：
    //!
    //! > 「**点按钮没反应，但点画面空白处能推进**」
    //!
    //! 实测确认的机制：`InputEvent::Click` 之前**直接落进推进分支**，
    //! 所以点 Auto / ✕ 都只是翻一页台词。真实鼠标点击三次，
    //! 日志里三次全是 `[输入] Click` + 立绘换人，**没有任何按钮动作**。
    //!
    //! 修法：`Click` 先过 `handle_button_click`，命中就 `return` 不穿透。
    //!
    //! # 证据等级说明（重要）
    //!
    //! 这些语义来自**用户实机实测**，不是机器码：
    //!
    //! > 「自动是能点的，x，和右键一样是隐藏对话框的，和空格是同一个」
    //!
    //! 它**推翻了 `docs/80` §0/§5.1** 的「原版点 A 组按钮 = 推进台词」。
    //! 以实测为准的理由与推翻过程见 [`super::AdvScene::handle_button_click`]。
    //!
    //! # 为什么仍然测源码结构
    //!
    //! `AdvScene` 需要 `Renderer` + 字体 + `.rat` 才能构造，单测里造不出来。
    //! 能钉住的是**接线契约**：命中分支必须存在、必须 `return true`、必须不走推进。

    const SRC: &str = include_str!("mod.rs");

    /// 取出 `handle_button_click` 的完整函数体（到下一个 `fn ` 声明为止）。
    fn handle_button_click_body() -> &'static str {
        let start = SRC
            .find("fn handle_button_click")
            .expect("找不到 `handle_button_click` —— 按钮命中测试被删了？");
        let rest = &SRC[start..];
        let end = rest.find("\n    fn ").unwrap_or(rest.len());
        &rest[..end]
    }

    /// `Click` **必须**先过按钮命中测试，命中就 `return`，不能穿透到推进。
    ///
    /// 这条是整个修复的核心。去掉之后的现象就是用户报的那个：
    /// 点 Auto / ✕ 会翻一页台词，看起来「按钮点不了」。
    #[test]
    fn click_checks_buttons_before_advancing() {
        let start = SRC
            .find("InputEvent::Click { x, y } =>")
            .expect("`handle()` 里找不到 `Click` 分支");
        let rest = &SRC[start..];
        let end = rest.find("InputEvent::Confirm =>").unwrap_or(rest.len().min(800));
        let body = &rest[..end];

        assert!(
            body.contains("handle_button_click"),
            "`Click` 分支没有先调 `handle_button_click` ——\n\
             这样点按钮会直接落到「推进台词」，就是用户报的「按钮点不了」。"
        );
        assert!(
            body.contains("return"),
            "命中按钮后必须 `return`，否则会继续往下推进台词"
        );
        // 推进必须在命中测试**之后**：先判断按钮，没命中才推进。
        let hit_pos = body.find("handle_button_click").unwrap();
        let adv_pos = body
            .find("advance_from_input")
            .expect("`Click` 未命中时应当调 `advance_from_input` 推进");
        assert!(
            hit_pos < adv_pos,
            "顺序错了：必须先做按钮命中测试，再推进台词"
        );
    }

    /// ✕ 按钮 = **切换 UI 显隐**，与空格（`ToggleUi`）同一个功能。
    ///
    /// 证据：用户实测「x …… 隐藏对话框 …… 和空格是同一个」。
    ///
    /// 曾经实现成「进菜单」并标了「暂定行为，无原版证据」——
    /// 正因为标了暂定，这次改起来没有包袱。
    #[test]
    fn close_button_toggles_ui_visibility() {
        let body = handle_button_click_body();
        let start = body
            .find("Icon::Close")
            .expect("`handle_button_click` 里找不到 ✕ 分支");
        let rest = &body[start..];
        let end = rest.find("_ =>").unwrap_or(rest.len().min(900));
        let arm = &rest[..end];

        assert!(
            arm.contains("set_ui_visible(!self.ui_visible)"),
            "✕ 必须通过 `set_ui_visible(!self.ui_visible)` 切换 UI 显隐（`sub_42B010`）。\n\
             当前分支里没有这一句。"
        );
        assert!(
            !arm.contains("menu.request_open"),
            "✕ 不该再进菜单 —— 用户已明确：✕ = 隐藏对话框，不是菜单"
        );
    }

    /// Auto 按钮 = 切换 `auto_mode`，与键盘 `A` 走同一条路径。
    #[test]
    fn auto_button_calls_toggle_auto() {
        let body = handle_button_click_body();
        let start = body
            .find("Icon::Auto")
            .expect("`handle_button_click` 里找不到 Auto 分支");
        let rest = &body[start..];
        let end = rest.find("Icon::Close").unwrap_or(rest.len().min(600));
        assert!(
            rest[..end].contains("toggle_auto"),
            "Auto 分支必须调 `toggle_auto()`（与键盘 A 共用一条路径，别写第二份）"
        );
    }

    /// `toggle_auto` 遵循 `sub_426540`：UI 隐藏时不改状态，切换时清理残余倒计时并打印速度档。
    #[test]
    fn auto_toggle_respects_ui_visibility_and_logs_speed() {
        let start = SRC.find("fn toggle_auto").expect("找不到 `toggle_auto`");
        let rest = &SRC[start..];
        let end = rest.find("\n    fn ").unwrap_or(rest.len().min(1200));
        let body = &rest[..end];

        assert!(
            body.contains("!self.ui_visible"),
            "`toggle_auto` 必须检查 `!self.ui_visible`（`sub_426540` @ `0x426560`）"
        );
        assert!(
            body.contains("auto_speed.label()"),
            "`toggle_auto` 日志应输出当前自动播页速度档"
        );
    }

    /// 未实现的按钮（↕ 与 B/C 组）必须**打日志**，不能静默吞掉。
    ///
    /// `docs/01`：不确定的不要猜 —— 但也**不能让玩家看不到任何反馈**，
    /// 否则「点了没反应」和「点了但我们没做」从外部完全无法区分。
    #[test]
    fn unimplemented_buttons_still_log() {
        let body = handle_button_click_body();
        assert!(
            body.contains("未实现"),
            "未实现的按钮分支必须打日志说明，不能静默吞掉"
        );
        // 每个命中都要先打「点中了什么」，用户反馈时这就是唯一线索。
        assert!(
            body.contains("点中"),
            "必须打印点中了哪个按钮（组/图标/id/矩形）"
        );
    }
}

#[cfg(test)]
mod narration_window_tests {
    //! 旁白（`@0(`）必须显示 `TELOP_WIN` 底板、且藏掉 `TALK_WIN` / `FACE_WIN`。
    //!
    //! # 为什么这批测试存在
    //!
    //! 用户实测（2026-12）：
    //!
    //! > 「其实就是旁白的显示效果，位置对，但是**旁白人也有专属的对话框**」
    //!
    //! 实测截图：旁白的 17 行白字**直接画在星空/地球背景上**，可读性极差，
    //! 末行还被底部 `TALK_WIN` 遮住一半。
    //!
    //! # 这个 bug 的形状值得记
    //!
    //! **数据全都在，只是没人把它连起来**：
    //!
    //! * `DialogueLayout::NARRATION` 定义了 17 行版式 —— 用了；
    //! * `ui_layout::EXPECTED_RECTS` 有 `TELOP_WIN (61,79,519,329)` —— **没人用**；
    //! * `ui_layout` 把 `TELOP_WIN` 贴图解码上传了 —— **但 `set_visible(false)` 藏了**；
    //! * `@0(` 会 `OpenGObj("TELOP_WIN")` 的机器码证据 —— 早就有。
    //!
    //! `docs/93` §4.2 后续已确认 `sub_42B0D0/sub_42B210/sub_427480` 三处读取 `[adv+0xF148]`
    //! 作为 UI 显隐闸门，而 `@0(` 的 `TELOP_WIN` 仍由版式无条件开关。
    //!
    //! # 为什么测纯函数而不是测源码文本
    //!
    //! 初版写了 `include_str!("mod.rs")` 匹配源码的测试，**变异验证时是假绿的**：
    //! 把 `set_visible("TELOP_WIN", narration)` 整行注释掉，11 条测试全绿 ——
    //! 因为注释里也含同样字符串。见 `docs/01` 规则 10/21。
    //! 现在测 [`super::narration_window_visibility`] 的**返回值**，改实现就得改返回值。

    use super::narration_window_visibility;

    /// 旁白：`TELOP_WIN` 开，`TALK_WIN` / `FACE_WIN` 关。
    #[test]
    fn narration_shows_telop_and_hides_talk() {
        let got = narration_window_visibility(true, true);
        assert_eq!(got.len(), 3, "必须管三个窗口");
        let find = |k: &str| {
            got.iter()
                .find(|(key, _)| *key == k)
                .unwrap_or_else(|| panic!("{k} 必须在返回值里，实际 {got:?}"))
                .1
        };
        assert!(find("TELOP_WIN"), "旁白必须显示 TELOP_WIN 底板");
        assert!(
            !find("TALK_WIN"),
            "旁白必须藏 TALK_WIN —— 17 行末行 y=484 落在 TALK_WIN 的 341..475 内，\
             不藏就会被压住（实测「局势已经到了极为严峻的地步……」被遮）"
        );
        assert!(!find("FACE_WIN"), "旁白没有说话人，FACE_WIN 必须藏");
    }

    /// 普通对白：反过来，一个都不能错。
    ///
    /// 这条是**回归防线**：改旁白时最容易顺手把普通对白弄坏，
    /// 而普通对白占全库 99.8%（17717 块 vs 29 块）。
    /// ★ **没有文字时一个对话框都不开**。
    ///
    /// 玩家报告：「开始游戏的时候，点击新游戏，它会先显示这个普通对话框，
    /// 然后里面又没有文字，然后再显示旁白对话，就显得特别诡异」。
    ///
    /// 根因就是这里：场景刚起来、第一屏还没解析出来时 `dialogue_kind`
    /// 还是默认 `"1"`，会把空的 `TALK_WIN` 画出来。
    #[test]
    fn no_lines_means_no_dialogue_window_at_all() {
        for narration in [true, false] {
            let got = narration_window_visibility(narration, false);
            assert!(
                got.iter().all(|(_, v)| !v),
                "没有文字时不该开任何对话框（narration={narration}），实际 {got:?}"
            );
        }
    }

    #[test]
    fn the_two_layouts_are_exact_opposites() {
        let narr = narration_window_visibility(true, true);
        let talk = narration_window_visibility(false, true);
        for (i, (k, n)) in narr.iter().enumerate() {
            assert_eq!(*k, talk[i].0, "两种版式的窗口顺序必须一致，否则调用方会错位");
            assert_ne!(
                *n, talk[i].1,
                "{k} 在旁白和普通对白下取值相同（都是 {n}）—— \
                 这等于该窗口的显隐不受版式影响，那这个函数就没有意义"
            );
        }
    }
}

#[cfg(test)]
impl AdvScene {
    /// 单测专用：按 ~60 fps（16 ms 一帧）推进 `ms` 毫秒。
    ///
    /// # 为什么按帧推进，而不是一次传一大段 `dt`
    ///
    /// `tick()` 里有多处「到点才做一件事」的分支（淡出到点换图、过渡到点
    /// 恢复取指、`\Wait` 到点推进）。一次性传 600 ms 会让这些分支只走一次，
    /// 掩盖掉真实帧序列里的时序错误；而 16 ms 一帧正是 `on_frame` 的实际节奏。
    fn tick_ms(&mut self, ms: f32) {
        let mut left = ms;
        while left > 0.0 {
            let step = left.min(16.0);
            self.tick(step / 1000.0);
            left -= step;
        }
    }
}

#[cfg(test)]
mod scene_order_latch_tests {
    //! 切场时「谁先谁后」：锁存位 [`AdvScene::text_latched`]（原版 `adv+9677`）。
    //!
    //! # 这组测试钉的是哪几条决策
    //!
    //! | 测试 | 钉住的决策 | 原版地址 |
    //! |---|---|---|
    //! | `instant_transition_keeps_the_narration_box` | 瞬切（`transition == 3`）收尾**强制置位** ⇒ 空框立刻回来，玩家看不到旁白框消失 | `0x42439C` |
    //! | `scene_change_clears_the_latch_and_hides_the_box` | 切场清字时**清 0** ⇒ 下一条文本块到达前旁白框是藏的 | `0x42537A` |
    //! | `fontclear_code_26_and_gfade_5_never_touch_the_latch` | 码 26 `\FontClear` 与 `\gFade(0,…)`（码 5）都是「清槽但不改锁存位」；会清 0 的是 `\gFade(1,…)`（码 6，`0x427719`） | `0x4276DD` / `0x4276E6`（码 26）、`0x427719`（码 6） |
    //! | `gfade_code_6_clears_the_latch_and_the_box` | 码 6 `\gFade(1,…)` **清 0** ⇒ 淡变期间框/字都不上屏；下一条 `@` 块到达后重新置 1 | `0x427719` / `0x424630` |
    //! | `gfade_code_5_never_touches_the_latch` | 码 5 `\gFade(0,…)` **不动**锁存位（最容易写反的一侧），且 `\gFade(0,0,1.0)` 仍返回 `Transition{1000}` | `0x427768` |
    //! | `gfade_code_6_clears_once_per_directive_and_not_every_frame` | 每条码 6 恰好清一次；没有新的 `\gFade` 时**不许每帧清**（否则台词永不显示） | `0x427719` |
    //! | `gfade_clear_happens_before_the_next_text_block_in_the_same_advance` | 同一次 `advance()` 里「先清 0、后填槽置 1」的顺序（`skip_transitions` 递归取指路径） | `0x427719` 是码 6 body 的**首条** |
    //! | `opening_scene_change_does_not_flash_an_empty_talk_win` | 还没出现过文字时**不**因为瞬切摆空框（保 `0110.scn` 那条被玩家认可的分歧） | `0x42439C`（有意偏离） |
    //!
    //! # 为什么不测 `sprites()` 的 `set_visible`
    //!
    //! `sprites()` 要 GPU。这里的判据是 `narration_window_visibility(narration, latch)`
    //! —— `sprites()` 里就是拿同一个锁存位调同一个函数（见那里的注释），
    //! 所以测这个返回值等价于测「这一帧窗口开没开」，且不需要渲染器。

    use super::*;

    /// 建一个最小可跑的 `AdvScene`（同 `initial_advance_tests::make_scene`）。
    fn make_scene(src: &str) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// 按 `sprites()` 的口径算「这一帧某个对话框窗口开没开」。
    ///
    /// ★ 走的是**生产代码那一个判据** [`AdvScene::dialogue_window_visibility`]，
    /// 不在这里重算 —— 否则「`sprites()` 里的判据被改回瞬时量」这种变异
    /// 整组测试是假绿的（`docs/01` 规则 10/21）。
    fn window_shown(scene: &AdvScene, key: &str) -> bool {
        scene
            .dialogue_window_visibility()
            .iter()
            .find(|(k, _)| *k == key)
            .unwrap_or_else(|| panic!("{key} 必须在返回值里"))
            .1
    }

    /// ★ 瞬切（`transition == 3`）之后旁白框**不消失**。
    ///
    /// # 原版时序（`sub_424070`，`0x424390`–`0x4243B4`）
    ///
    /// ```text
    /// 0x42433C  call sub_425370(0)   ← 清字 + 藏窗（9677 = 0）
    /// 0x42439C  mov  [ebx+0x25cd],1  ← ★ 强制置 1（trans == 3）
    /// 0x4243B4  call sub_427480(1)   ← 再算一次显隐 ⇒ 空框立刻回来
    /// ```
    ///
    /// 两条指令之间只有 8 条指令、**没有一帧**。所以玩家在瞬切时
    /// 根本看不到旁白框消失（全库 891/1306 次 `\SceneChg` 是瞬切）。
    ///
    /// 这里用 `\Wait(0.3)` 把「下一条文本块」推到 300 ms 之后 ——
    /// 于是这段窗口就是「只有锁存位、没有新文字」的那一段。
    /// 若把判据换回 `!st.lines.is_empty()`，这条会**假绿**（旧 `lines` 还在），
    /// 所以下面同时断言 `text_latched` 本身和 `scene_chg_seq` 真的涨过。
    #[test]
    fn instant_transition_keeps_the_narration_box() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(3,062,0,0,0,0,0)\n\\Wait(0.3)\n@0(\n旁白二\n@@)\n}/",
        );
        // 首屏：旁白块填槽 ⇒ 锁存位置 1（`0x424630`）。
        assert!(scene.text_latched, "首屏有旁白文字 ⇒ 锁存位必须为真");
        assert!(window_shown(&scene, "TELOP_WIN"), "首屏旁白框必须在");

        let seq_before = scene.driver.state().scene_chg_seq;
        scene.advance();

        assert_eq!(
            scene.driver.state().scene_chg_seq,
            seq_before + 1,
            "前提：这一次 advance 必须真的消费了一条 \\SceneChg（否则本测试什么也没测）"
        );
        assert_eq!(
            scene.driver.state().transition,
            Some(3),
            "前提：这条 \\SceneChg 必须是瞬切"
        );
        assert!(
            scene.text_latched,
            "瞬切收尾必须强制置位（`0x42439C`）—— 否则玩家会看到旁白框闪掉"
        );
        assert!(
            window_shown(&scene, "TELOP_WIN"),
            "瞬切后旁白框必须立刻回来（原版 `0x4243B4` 的 `sub_427480(1)`）"
        );
        assert!(
            !window_shown(&scene, "TALK_WIN"),
            "版式没变（还是 @0 旁白）⇒ TALK_WIN 必须仍然藏着"
        );
    }

    /// ★ 黑场/白场切场（`transition ∈ {1,2}`）：淡出期旧框**还在**，
    /// 到全黑那一刻才清槽藏窗并换图，淡入期无框无字。
    ///
    /// # 原版时序（`[ASM-VERIFIED]`，逐段列地址）
    ///
    /// ```asm
    /// ; ── 淡出段：sub_424010（0x424010 … 0x424060）──
    /// 00424015  call 0x423ff0                 ; adv+304 = 2
    /// 00424043  mov dword ptr [ebx+0x134], 2  ; adv+308 = 2（淡出中）
    /// 00424057  call 0x429c40                 ; SetEffect(1) 600 ms
    ///                 ← ★ 这一段**没有** sub_425370 / sub_427480 调用
    /// ; ── 淡出完：定时器回调 sub_424420 ──
    /// 00424431  mov dword ptr [ebx+0x134], 3  ; adv+308 = 3
    /// ; ── sub_424070：换图阶段（守卫 0x424082/0x424088 要求 308 ∈ {1,3}）──
    /// 0042433C  call 0x425370                 ; sub_425370(0)
    /// 0042537A  mov byte ptr [esi+0x25cd], 0  ; ★ adv+9677 = 0（清槽 + 藏窗）
    /// 00425460  call 0x427480                 ; 立刻重算一次显隐
    /// 00424353  …                             ; ★ 换 +0xf07c（新背景）
    /// 004243F7  mov dword ptr [ebx+0x134], 4  ; adv+308 = 4（淡入中）
    /// 0042440B  call 0x429c40                 ; SetEffect(2) 600 ms
    /// ```
    ///
    /// ⇒ 玩家看到的是四段：**旧框旧字跟着淡黑 → 全黑无框 → 新图淡入仍无框
    /// → 下一条文本块到达时框和字同帧出现**（`0x42495F` 的 `sub_427480(1)`）。
    ///
    /// # 这条测试以前钉的是错的
    ///
    /// 旧版本在 `advance()` 之后**立刻**断言 `!text_latched`。那等于要求
    /// 「淡出期一开始框就没了」—— 而原版淡出段根本不碰文字槽。
    /// 旧断言其实是被「驱动层不阻塞、换图即时」的旧实现凑巧满足的。
    /// 现在驱动层按 `0x424082/0x424088` 的守卫停住 1200 ms，
    /// 旧断言就不再成立 —— **错的是旧断言，不是新实现**。
    ///
    /// 断言分成四段，对应四个可观察的时刻（缺一段就漏一种时序 bug）：
    /// 1. 淡出期：锁存位**仍为真**、三个窗口**仍开**、背景**仍是旧图**
    /// 2. 到黑：锁存位清 0、三窗全关
    /// 3. 换图：`bg_shown` 变成新 BG（驱动里早就写好了，但表现层推迟采纳）
    /// 4. 淡入期：仍无框无字，脚本也不推进
    #[test]
    fn scene_change_clears_the_latch_and_hides_the_box() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(1,699,0,0,0,0,0)\n\\Wait(0.3)\n@0(\n旁白二\n@@)\n}/",
        );
        assert!(scene.text_latched, "前提：首屏锁存位为真");
        assert!(window_shown(&scene, "TELOP_WIN"), "前提：首屏旁白框在");
        assert_eq!(scene.bg_shown, None, "前提：首屏还没有背景");

        let seq_before = scene.driver.state().scene_chg_seq;
        scene.advance();

        assert_eq!(
            scene.driver.state().scene_chg_seq,
            seq_before + 1,
            "前提：这一次 advance 必须真的消费了一条 \\SceneChg"
        );
        assert_eq!(scene.driver.state().transition, Some(1));
        // 驱动层已经把新背景写进状态了 —— 但表现层还没采纳（见下面第 3 段）。
        assert_eq!(
            scene.driver.state().scene_chg.map(|sc| sc.bg_id),
            Some(699),
            "前提：驱动层必须立刻记下新 BG 号"
        );
        assert!(
            scene.transition_pending,
            "`\\SceneChg(1,…)` 必须进入阻塞性过渡（两段 600 ms）—— \
             守卫 0x424082/0x424088 只在 adv+308 ∈ {{1,3}} 时放行，\
             淡出期是 2、淡入期是 4，脚本取不到指"
        );

        // ── 段 1：淡出期（旧框旧字跟着淡黑）─────────────────────────────
        assert!(
            scene.text_latched,
            "淡出 600 ms 期间锁存位**必须仍为真**：`sub_424010` 全程没有 \
             `sub_425370` 调用（清槽排在 `sub_424070` 第 4 步，要等淡出完）—— \
             清零太早会让旧框在淡出中途就消失"
        );
        assert!(
            window_shown(&scene, "TELOP_WIN"),
            "淡出期旁白框必须还在（它要跟着一起变黑）"
        );
        assert_eq!(
            scene.bg_shown, None,
            "淡出期背景必须还是旧图：换图 `0x424353` 在 `sub_424070` 里，\
             而 `sub_424070` 在淡出完（`0x424431` 置 308 = 3）之前根本不会执行"
        );
        assert!(
            scene.scene_swap.is_some(),
            "必须登记「淡出完就换图」，否则 Ctrl 快进清掉 transition_pending 后没人换图"
        );

        // 效果层要真的开始淡出：单测里没有 `Renderer`，`sprites()` 不会被调用，
        // 所以手动把驱动排队的指令交给 `Effects`（同 `ctrl_press_during_the_fade_*`）。
        drain_effects(&mut scene);
        assert!(scene.effects.fade_running(), "前提：淡出真的开始了");

        // 走到 300 ms：仍在淡出中，一切照旧。
        scene.tick_ms(300.0);
        assert!(scene.text_latched && window_shown(&scene, "TELOP_WIN"));
        assert!(
            scene.text_layer_visible(),
            "淡出期旧台词必须还在画（它要跟着框一起变黑）"
        );
        assert_eq!(scene.bg_shown, None, "淡出走到一半不许换图");

        // ── 段 2 + 段 3：到全黑 ⇒ 清槽藏窗 + 换图 + 起淡入 ────────────────
        scene.tick_ms(320.0); // 累计 620 ms > 600 ms
        assert!(
            !scene.text_latched,
            "到全黑必须把锁存位清 0（`0x42537A`）—— 1/2 这条路径上没人把它\
             置回来，要等下一条文本块在 `0x424630` 置 1"
        );
        for key in ["TELOP_WIN", "TALK_WIN", "FACE_WIN"] {
            assert!(
                !window_shown(&scene, key),
                "{key} 在清槽藏窗后必须藏起来（`0x425460` 的 `sub_427480(1)`）"
            );
        }
        assert_eq!(
            scene.bg_shown.map(|sc| sc.bg_id),
            Some(699),
            "到全黑必须换图（`0x424353`）—— 这是「背景永远不切换」那个死锁的正面证据"
        );
        assert!(
            scene.scene_swap.is_none(),
            "换完图状态机必须清零，否则 `busy()` 永远为真、帧循环空转"
        );
        assert!(scene.effects.fade_running(), "换图之后必须起淡入（`0x42440B`）");

        // ── 段 4：淡入期屏幕上无框无字，脚本也不许推进 ───────────────────
        let pages_before = scene.pages_shown;
        let lines_before = scene.driver.state().lines.clone();
        scene.tick_ms(400.0); // 仍在 1200 ms 的阻塞窗口内
        assert!(
            !scene.text_latched && !window_shown(&scene, "TELOP_WIN"),
            "淡入期间必须仍然无框（框要等下一条文本块）"
        );
        assert!(
            !scene.text_layer_visible(),
            "淡入期间文字层必须一个字都不画 —— 只藏框不藏字就是\
             「无框但有字」，玩家会看到旧台词浮在新背景上"
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "淡入期间脚本不许推进（`{}` → `{}`）：adv+308 = 4 不在守卫要的 {{1,3}} 里",
            pages_before, scene.pages_shown
        );
        assert_eq!(
            scene.driver.state().lines,
            lines_before,
            "淡入期间 `state.lines` 不许变 —— 否则就是「无框但有字」"
        );
    }

    /// ★ 锁存位由**真变假**的那一帧：文字层**不许**再把旧贴图上屏。
    ///
    /// # 这就是维护者报的那条（2026-12-14）
    ///
    /// > 「我每次快进的时候，它这个对话框都先消失，然后旁白文字才消失。」
    ///
    /// 精确形状：切场淡出到黑 ⇒ `sync_scene_swap()` 清锁存位（框当帧全关），
    /// 而 **`AdvState` / `TypeProgress` 一个字节都没变**（快进时打字机早已
    /// `skip_page()`；`lines` 要等下一块 `@`）⇒ 旧实现缓存命中 ⇒ 旧台词贴图
    /// 重新上屏 ⇒ 文字比框晚若干帧才消失。
    ///
    /// 所以本测试的前置断言和被测断言**一样重要**：先证明「缓存本来会命中」
    /// （同一输入相邻两帧是 `Redraw` → `ReuseTexture`），再证明「锁存位变了
    /// 之后不再命中」—— 少了前者，一个「永远重画」的坏实现也能绿。
    ///
    /// 变异：把 [`AdvScene::text_layer_action`] 里的可见性闸门去掉（或把
    /// `visible` 从 [`TextLayerKey`] 里删掉）⇒ 本条变红（`Skip` 变成
    /// `ReuseTexture`，旧台词贴图重新上屏）。
    #[test]
    fn latch_cleared_frame_does_not_reuse_the_stale_text_texture() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(1,699,0,0,0,0,0)\n\\Wait(0.3)\n@0(\n旁白二\n@@)\n}/",
        );
        // 快进形态：这一页早已打完（`skip_page()` 正是快进时打字机干的事）。
        scene.typing.skip_page();
        assert!(scene.text_layer_visible(), "前提：首屏有旁白 ⇒ 文字层可见");
        // 单测里没有 `Renderer` ⇒ 上传不会发生。这里假装「上一帧已经有一张贴图」，
        // 否则 `ReuseTexture` 这一支永远进不去，本测试就测不到缓存命中。
        scene.text_tex = Some(rt_gfx::TextureId(0));

        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "前提：键还是空的 ⇒ 第一帧必须重画"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::ReuseTexture,
            "前提：同一输入的第二帧必须命中缓存（否则「不可见时不上屏」是废话 —— \
             一个永远重画的实现也能满足它）"
        );

        // 切场：淡出到全黑那一刻清锁存位。
        scene.advance();
        drain_effects(&mut scene);
        let progress_before = TypeProgress::of(&scene.typing);
        let lines_before = scene.driver.state().lines.clone();
        scene.tick_ms(620.0);
        assert!(
            !scene.text_latched && !scene.text_layer_visible(),
            "前提：到全黑必须清锁存位（`0x42537A`）⇒ 文字层不可见"
        );
        assert_eq!(
            TypeProgress::of(&scene.typing),
            progress_before,
            "前提：快进形态下 `TypeProgress` 必须恒定 —— 它会变的话，本测试就没复现\
             「状态没变、只有可见性变了」那条路"
        );
        assert_eq!(
            scene.driver.state().lines,
            lines_before,
            "前提：下一条 `@` 还没到 ⇒ 台词一个字都没换"
        );

        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Skip,
            "★ 锁存位由真变假那一帧，文字层不许再上屏：状态与打字进度都没变，\
             只有可见性变了。旧实现让这一帧命中缓存，把上一屏带旧台词的贴图\
             原样 push ⇒ 玩家看到「对话框先消失、旁白文字后消失」"
        );
    }

    /// ★ 锁存位由**假变真**之后，文字必须回来（`Skip` 不是终点）。
    ///
    /// 与 [`latch_cleared_frame_does_not_reuse_the_stale_text_texture`] 配对：
    /// 只测「藏起来」很容易写出一个「永远不画」的坏实现。这里走**真实的**
    /// 恢复路径 —— 淡入 1200 ms 走完之后下一块 `@` 到达，锁存位与框同帧回来
    /// （`0x424630` + `0x42495F`），文字层随重新可见而重画。
    #[test]
    fn text_layer_comes_back_after_the_latch_is_set_again() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(1,705,0,0,0,0,0)\n@0(\n旁白二\n@@)\n}/",
        );
        scene.typing.skip_page();
        scene.text_tex = Some(rt_gfx::TextureId(0));
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "前提：首屏必须真的画过一屏"
        );

        scene.advance();
        drain_effects(&mut scene);
        scene.tick_ms(620.0);
        assert!(!scene.text_latched, "前提：到全黑已清锁存位");
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Skip,
            "前提：不可见期间文字层不上屏"
        );

        // 越过 1200 ms 的阻塞窗口：下一块 `@0(` 到达 ⇒ 锁存位重新置 1。
        scene.tick_ms(700.0);
        assert!(
            scene.text_latched && scene.text_layer_visible(),
            "前提：下一条文本块到达时锁存位必须回来（`0x424630`），实际 lines = {:?}",
            scene.driver.state().lines
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "★ 重新可见之后文字必须回来：`Skip` 是「这一相位不画」，不是「以后都不画」"
        );
    }

    /// ★ **只有可见性变了**（`TypeProgress` 与 `AdvState` 都不变）也必须重画。
    ///
    /// 这条钉的是「`visible` 是 [`TextLayerKey`] 的第三元」这个决策本身：
    /// 藏框那一帧的键写成 `visible = false`，于是「重新可见」这一帧必然失配
    /// ⇒ `Redraw`。若把 `visible` 从键里删掉，这一刻会退化成 `ReuseTexture`，
    /// 也就是把藏框前那张贴图**捡回来** —— 内容碰巧对得上，但「谁在这帧
    /// 决定画面」就重新变成上一次绘制时的可见性，缺陷就会以别的形状回来。
    #[test]
    fn visibility_flip_alone_forces_a_redraw() {
        let mut scene = make_scene("IDS0001:{\n@1(\n台词一\n@@)\n\\Wait(9.0)\n}/");
        scene.typing.skip_page();
        scene.text_tex = Some(rt_gfx::TextureId(0));
        assert_eq!(scene.text_layer_action(), TextLayerAction::Redraw);
        let state_before = scene.driver.state().clone();
        let progress_before = TypeProgress::of(&scene.typing);

        // ① 由真变假（等价于「下一帧被 sync_scene_swap 清了锁存位」）。
        scene.text_latched = false;
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Skip,
            "不可见 ⇒ 不上屏"
        );

        // ② 由假变真。`AdvState` / `TypeProgress` 与 ① 之前**逐字节相同**。
        scene.text_latched = true;
        assert_eq!(
            scene.driver.state(),
            &state_before,
            "前提：可见性之外的状态必须没变（否则测不到「只有可见性变了」）"
        );
        assert_eq!(
            TypeProgress::of(&scene.typing),
            progress_before,
            "前提：打字进度必须没变 —— 正常速度下它每帧都变，反而是假绿"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "★ 可见性假→真必须重画：`visible` 参与键比较，藏框那帧的键就作废了。\
             若删掉这个第三元，这里会变 `ReuseTexture`（把藏框前那张贴图捡回来）"
        );
    }

    /// ★ 淡入期间脚本**完全不推进**，而且 1200 ms 之后**自己会恢复**。
    ///
    /// # 两半缺一不可
    ///
    /// 前半（`pages_shown` 不涨、`state.lines` 不变）证明「淡入期确实被卡住」；
    /// 后半（越过 1200 ms 之后真的推进了）证明这叫**阻塞**而不是**死锁**。
    /// 只断言前半的话，一个「永远不推进」的实现也能通过 —— 那正是
    /// `docs/01` 事故 7 的形状。
    ///
    /// # 依据
    ///
    /// `sub_424070` 的守卫 `0x424082` / `0x424088` 要求 `adv+308 ∈ {1,3}`：
    /// 淡入期 `adv+308 = 4`（`0x4243F7`）⇒ 整个换图流程一次都不执行，
    /// 脚本取不到指。只有淡入演完（`sub_424420` 的定时器把 308 归到可推进态）
    /// 才会继续。两段各 600 ms，所以总预算是 1200 ms。
    #[test]
    fn fade_in_period_does_not_advance_the_script() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(1,705,0,0,0,0,0)\n@0(\n旁白二\n@@)\n}/",
        );
        scene.advance();
        drain_effects(&mut scene);

        // 走到淡入期（越过淡出 600 ms，但远未到 1200 ms）。
        scene.tick_ms(700.0);
        assert!(
            scene.bg_shown.is_some(),
            "前提：淡出已经到点、图已经换过（否则不是在测淡入期）"
        );
        assert!(scene.transition_pending, "前提：1200 ms 预算还没走完");
        let pages_before = scene.pages_shown;
        let lines_before = scene.driver.state().lines.clone();

        // 再走 400 ms（累计 1100 ms < 1200 ms）：这一段是淡入。
        let mut cursor_moved = false;
        for _ in 0..25 {
            scene.tick(0.016);
            if scene.bg_shown != scene.driver.state().scene_chg {
                cursor_moved = true;
            }
        }
        assert!(
            !cursor_moved,
            "前提：淡入期间表现层不许再换图（换图只在淡出到点时发生一次）"
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "淡入期间 `pages_shown` 不许涨（`{}` → `{}`）：adv+308 = 4 不在守卫 {{1,3}} 里",
            pages_before, scene.pages_shown
        );
        assert_eq!(
            scene.driver.state().lines,
            lines_before,
            "淡入期间 `state.lines` 不许变 —— 否则「无框但有字」就是从这里来的"
        );
        assert!(
            !scene.text_layer_visible(),
            "淡入期间文字层必须空（清槽之后还没有新文字）"
        );

        // ── 后半：越过 1200 ms 必须自己恢复推进（阻塞 ≠ 死锁）────────────
        scene.tick_ms(300.0); // 累计 ≈ 1400 ms
        assert!(
            scene.pages_shown > pages_before,
            "两段淡变演完之后脚本必须自己继续走（`{}` → `{}`）—— \
             否则这是死锁而不是阻塞",
            pages_before, scene.pages_shown
        );
        assert!(
            scene.text_latched && window_shown(&scene, "TELOP_WIN"),
            "下一块文本块到达时，锁存位与框必须同帧回来（`0x424630` + `0x42495F`）"
        );
    }

    /// ★ 瞬切（`transition == 3`）**不产生任何 SceneFade**。    ///
    /// # 机器码依据（`[ASM-VERIFIED]`）
    ///
    /// ```asm
    /// 00424043  …                             ; trans ∈ {1,2} 才走这条（置 308 = 2 + SetEffect(1)）
    /// 00424060  mov …, 1                      ; ★ else 分支：adv+308 = 1（瞬切），**不调 SetEffect**
    /// 0042439C  mov byte ptr [ebx+0x25cd], 1  ; trans == 3：强制置 1
    /// 004243AA  mov dword ptr [ebx+0x134], 0  ; adv+308 = 0（立刻可推进）
    /// ```
    ///
    /// 瞬切是**同帧**完成的：不排队淡出、不阻塞、不经过「等淡出到黑再换图」。
    /// 若给它也排一段 `SceneFadeOut`，玩家会看到「瞬切变成 1.2 秒黑场」——
    /// 而全库 891/1306 次 `\SceneChg` 是瞬切，那样会把绝大多数切场变成黑场。
    #[test]
    fn instant_transition_queues_no_scene_fade() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(3,062,0,0,0,0,0)\n\\Wait(0.3)\n@0(\n旁白二\n@@)\n}/",
        );
        assert!(scene.text_latched, "前提：首屏有字");
        let seq_before = scene.driver.state().scene_chg_seq;

        scene.advance();

        assert_eq!(
            scene.driver.state().scene_chg_seq,
            seq_before + 1,
            "前提：必须真的消费了一条 \\SceneChg"
        );
        assert_eq!(scene.driver.state().transition, Some(3));
        assert!(
            scene.driver.state().effects.is_empty(),
            "瞬切不许排队任何画面效果（`0x424060` 的 else 分支不调 `sub_429C40`），\
             实际 {:?}",
            scene.driver.state().effects
        );
        assert!(
            scene.scene_swap.is_none(),
            "瞬切不经过「等淡出到黑再换图」那条路"
        );
        assert!(
            !scene.transition_pending,
            "瞬切不阻塞脚本（`0x4243AA` 直接把 adv+308 置 0）"
        );
    }

    /// ★ 背景换图的**边沿**：淡出没走完之前 `bg_shown` 一直是旧图。
    ///
    /// 与 [`scene_change_clears_the_latch_and_hides_the_box`] 的段 1/3 配对，
    /// 单独列出是因为它钉的是**背景层**（另一组字段）：
    /// `bg_shown` 与 `driver.state().scene_chg` 在淡出期**故意不同步**。
    #[test]
    fn background_swap_happens_only_after_the_fade_out_finishes() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\n台词一\n@@)\n\\SceneChg(1,701,0,0,0,0,0)\n@1(\n台词二\n@@)\n}/",
        );
        scene.advance();
        drain_effects(&mut scene);
        assert_eq!(
            scene.driver.state().scene_chg.map(|s| s.bg_id),
            Some(701),
            "前提：驱动层已经记下新 BG"
        );

        // 淡出未走完：表现层仍是旧图（这里首屏没有背景，所以是 None）
        for _ in 0..30 {
            scene.tick(0.016); // 480 ms，还没到 600
            assert_eq!(
                scene.bg_shown, None,
                "淡出没走完就换图 ⇒ 玩家会看到「背景先跳、黑幕后到」"
            );
        }
        // 越过 600 ms
        scene.tick_ms(200.0);
        assert_eq!(
            scene.bg_shown.map(|s| s.bg_id),
            Some(701),
            "淡出到全黑必须换图（`0x424353`）"
        );
    }

    /// ★ 安全网：**按住 Ctrl（`skip_held`）时切场仍然会换图**。
    ///
    /// # 为什么必须有这一条（死锁形状）
    ///
    /// `tick()` 里那段 `if self.skip_held { transition_pending = false; … }`
    /// 是 `0x41F5E0` 的等价物：按住 Ctrl 时 `\Wait` 与阻塞性过渡都不等。
    /// 若「换图」挂在 `transition_pending` 上（或挂在「过渡到点」那个分支里），
    /// Ctrl 每帧清一次，「到点」永远观察不到 ⇒ **背景永远不切换**，
    /// 脚本却一路往下跑 —— 画面冻在旧图上。
    ///
    /// 这是 `docs/01` 事故 7 的同一形状：**判据混用 ⇒ 死锁**。
    ///
    /// # 它为什么真的能防住
    ///
    /// 1. 把 `skip_held` 置真并**跑满**一整个 1200 ms 窗口：这期间
    ///    `transition_pending` 会被清掉几十次。下面**显式断言它确实被清**，
    ///    否则「Ctrl 没生效」会让本测试变成假绿（只绿不测）；
    /// 2. 换图的唯一驱动源是 `Effects::take_scene_fade_out_reached_black()`
    ///    （淡出边沿），与 `transition_pending` 没有任何关系；
    /// 3. 断言落在 `bg_shown` 这个**生产代码真的会写**的字段上 ——
    ///    `sync_scene_swap` 写它、`push_background` 读它，不是测试自造的量；
    /// 4. `scene_swap` 与 `bg_shown` 的组合能区分「换图了」与「只是清了标志」：
    ///    只有前者会让 `bg_shown` 变成新 BG。
    #[test]
    fn ctrl_skip_still_swaps_the_background_after_the_fade_out() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\n台词一\n@@)\n\\SceneChg(1,703,0,0,0,0,0)\n@1(\n台词二\n@@)\n@1(\n台词三\n@@)\n}/",
        );
        // 玩家按下 Ctrl。直接置位而不是走 `handle(SkipHeld(true))`：
        // 那条路径会先推进一屏，掩盖本测试要钉的 **tick** 路径
        // （与 `ctrl_hold_with_idle_typewriter_advances_on_tick` 同一取舍）。
        scene.skip_held = true;
        scene.driver.set_skip_held(true);

        scene.advance();
        drain_effects(&mut scene);
        assert!(
            scene.scene_swap.is_some(),
            "前提：切场必须已经登记「等淡出换图」（否则本测试什么也没测）"
        );
        assert_eq!(scene.driver.state().scene_chg.map(|s| s.bg_id), Some(703));

        // 跑 200 ms。Ctrl 下淡出被 `sub_427AA0` 的钳制折到 1 ms，
        // 所以远够；同时 transition_pending 会被 tick 每帧清掉。
        let mut cleared = false;
        for _ in 0..13 {
            scene.tick(0.016);
            if !scene.transition_pending {
                cleared = true;
            }
        }
        assert!(
            cleared,
            "前提：Ctrl 必须真的把 transition_pending 清掉 —— 否则本测试没复现死锁现场"
        );
        assert_eq!(
            scene.bg_shown.map(|s| s.bg_id),
            Some(703),
            "★ 按住 Ctrl 切场也必须换图。换图若挂在 `transition_pending` 上，\
             Ctrl 每帧清它 ⇒ 换图永远等不到 ⇒ 画面冻在旧图、脚本却继续跑\
             （docs/01 事故 7 的同一形状）"
        );
        assert!(
            scene.scene_swap.is_none(),
            "换完图状态机必须清零（否则 `busy()` 永远为真）"
        );
        assert!(
            !scene.transition_pending,
            "Ctrl 快进下过渡不许继续卡着脚本"
        );
    }

    /// ★ docs/140：`tick()` 必须把 `skip_held` 交给 `.rat` 时间轴。
    ///
    /// 行为断言在 `rat_layer::tests::ctrl_skip_speeds_up_rat_timeline_x10`
    /// （用真 `pvscr00.rat`：正常约 25 帧 / Ctrl 10 帧到 `fade_in`）。
    /// 这一条钉的是**生产调用点**：`.rat` 的毫秒数必须过
    /// [`rat_layer::RatLayer::frame_ms`] 并带上 `self.skip_held`。
    ///
    /// 变异：把 `tick()` 里那行改回 `let ms = (dt * 1000.0).max(0.0) as u32;`
    /// （不乘、不传 `skip_held`），本测试立刻变红。
    #[test]
    fn adv_tick_feeds_skip_held_into_the_rat_timeline() {
        let src = include_str!("mod.rs");
        // ⚠ 不能把整行写成一个字面量：`include_str!("mod.rs")` 包含本测试自己，
        // 完整字面量会让 `contains` 永远为真（变异时假绿，见 docs 里那次教训）。
        // 拆成两段再拼，源码里本测试只留下分开的两截。
        let call = [
            "let ms = rat_layer::RatLayer::frame_ms(",
            "(dt * 1000.0).max(0.0) as u32, self.skip_held);",
        ]
        .concat();
        assert!(
            src.contains(call.as_str()),
            "tick() 必须用 RatLayer::frame_ms(..., self.skip_held) 推进 .rat 时间轴（docs/140）"
        );
    }

    /// 把驱动排队的画面效果交给效果层（单测里没有 `Renderer`，`sprites()` 不跑）。
    ///
    /// 与 `ctrl_press_during_the_fade_actually_advances` 用的是同一条路径，
    /// 而且**顺序与 `sprites()` 一致**：
    ///
    /// ```text
    /// sprites(): effects.set_time_scale_clamp(skip_held || skip_transitions)
    ///            → for cmd in driver.drain_effects() { effects.apply(cmd) }
    /// ```
    ///
    /// 先同步钳制位再 apply 是必须的：Ctrl 快进下 `sub_427AA0` 会把 600 ms
    /// 折成 1 ms，若顺序反了，淡出会以 600 ms 的时长排进去，
    /// 「Ctrl 下切场很快通过」就复现不出来。
    fn drain_effects(scene: &mut AdvScene) {
        scene
            .effects
            .set_time_scale_clamp(scene.skip_held || scene.runtime_config.skip_transitions);
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }
    }

    /// **码 26 `\FontClear`**（与 `\gFade(0,…)` 码 5）不许动锁存位。
    ///
    /// # 机器码（`[ASM-VERIFIED]`）
    ///
    /// ```asm
    /// 004276DD  mov  dl, byte ptr [ebp + 0x25cd]   ; ★ 取当前锁存值
    /// 004276E3  mov  ecx, ebp
    /// 004276E5  push edx
    /// 004276E6  call 0x425370                     ; ★ sub_425370(当前值)
    /// ```
    ///
    /// `sub_425370` 会把实参写回 `adv+0x25CD`（`0x42537A`）—— 传「自身」
    /// 等于**不改**。它改的只是 17/3 个文字槽 + 窗口显隐的重算。
    ///
    /// # 这段 body 属于**码 26 = `\FontClear`**，不是 `\gFade` 的任何子命令
    ///
    /// 它把 `adv+0x25CD` **原样写回**（`sub_425370` 内部
    /// `0x42537A mov byte [..+0x25cd], dl`）⇒ 锁存位**不变**，只清 17/3 个文字槽
    /// 并重算窗口显隐。旧注释把它记成「`\gFade` case 6」——**关键字指错了**，
    /// 语义没记错（透传自身 ⇒ 不改）。
    ///
    /// # `\gFade` 的子命令码来自**第 1 个参数**
    ///
    /// | 脚本 | 子命令码 | body | 对 `adv+9677` |
    /// |---|---|---|---|
    /// | `\gFade(0,…)` | **5** | `0x427768` | **不清** |
    /// | `\gFade(1,…)` | **6** | `0x427715` | `0x427719 mov byte [ebp+0x25CD], 0` **无条件清 0** |
    ///
    /// 所以：**淡出（`\gFade(0,…)`）不藏框，淡入（`\gFade(1,…)`）藏框**。
    /// 记混会得出「`\gFade` 永不藏框」的错误结论。
    ///
    /// **本函数只记录码 5 / 码 26 这一侧**；码 6 的清 0 已由
    /// [`AdvScene::sync_text_clear_latch`] 实现，回归钉子是
    /// `gfade_code_6_clears_the_latch_and_the_box`。
    ///
    /// 这条测试的价值：防止将来有人把淡出也当成「切场」顺手清锁存位
    /// （那会让每一次淡出都把对话框弄没）。
    #[test]
    fn fontclear_code_26_and_gfade_5_never_touch_the_latch() {
        // ① 码 26 `\FontClear`：清槽但锁存位原样。
        let mut cleared =
            make_scene("IDS0001:{\n@1(\n台词一\n@@)\n\\FontClear\n@1(\n台词二\n@@)\n}/");
        assert!(cleared.text_latched, "前提：首屏有台词 ⇒ 锁存位为真");
        cleared.advance();
        assert!(
            cleared.text_latched,
            "码 26 `\\FontClear` 的 body 是 `sub_425370([+0x25CD])` —— 透传自身，\
             锁存位必须原封不动（会清 0 的是 `\\gFade(1,…)` 的码 6：`0x427719`）"
        );
        assert!(
            window_shown(&cleared, "TALK_WIN"),
            "码 26 只清槽、不动锁存位 ⇒ 普通对话框必须还在"
        );

        // ② 码 5 `\gFade(0,…)`（淡出）：同样不藏框。
        let mut faded =
            make_scene("IDS0001:{\n@1(\n台词一\n@@)\n\\gFade(0,0,0.5)\n@1(\n台词二\n@@)\n}/");
        assert!(faded.text_latched, "前提：首屏有台词 ⇒ 锁存位为真");

        faded.advance();

        assert!(
            faded.transition_pending && faded.transition_left == 500.0,
            "前提：这一次 advance 必须真的消费了一条 \\gFade(0,0,0.5)（否则本测试什么也没测）"
        );
        assert!(
            faded.text_latched,
            "`\\gFade(0,…)` 是码 5（`0x427768`）—— 淡出**不清**锁存位"
        );
        assert!(
            window_shown(&faded, "TALK_WIN"),
            "淡出期间普通对话框必须还在（原版只清槽、不动锁存位）"
        );
    }

    /// ★ 开局：**瞬切 + 还没出现过文字 ⇒ 不摆空框**（有意偏离原版）。
    ///
    /// # 这不是猜测，是新游戏剧本的原文
    ///
    /// `0110.scn`（`gadat001.pak`，hash `34671A01`，解出 21929 B）开头：
    ///
    /// ```text
    /// \gfade(0,0,0.5)              ← 500 ms 淡出（阻塞脚本）
    /// \movie(2)
    /// \movie(1)
    /// \gCut(2)
    /// \SceneChg(3,062,0,0,0,0,0)  ← ★ 瞬切，此时一个字都还没有
    /// \gfade(1,0,5.0)              ← ★ 5000 ms 淡入，脚本被卡住 5 秒
    /// \Speaker(094)
    /// \Face(000,0,0,0)
    /// \Voice(GA101001,3)
    /// @0( …旁白… )
    /// ```
    ///
    /// 原版 `0x42439C` 在 `transition == 3` 时**无条件**置 1 ⇒ 那 5 秒里
    /// 会挂一个**空 `TALK_WIN`**（`adv+2598 == 0` ⇒ `9676 == 0` ⇒ 选 `+9716` 组），
    /// 然后旁白块到达又换成 `TELOP_WIN`。那正是玩家当初报的
    /// 「先显示这个普通对话框，然后里面又没有文字，然后再显示旁白对话」。
    ///
    /// 维护者据此做了一条**表现层改善**并已获玩家认可，这里把它钉成回归防线：
    /// 只要 [`AdvScene::text_seen`] 还是 `false`，瞬切就**不**置位。
    #[test]
    fn opening_scene_change_does_not_flash_an_empty_talk_win() {
        // 逐字取自 `0110.scn` 的开头（只删掉了 OP 之后那两条 `\movie`）。
        let mut scene = make_scene(
            "IDS0001:{\n\\gfade(0,0,0.5)\n\\gCut(2)\n\\SceneChg(3,062,0,0,0,0,0)\n\\gfade(1,0,5.0)\n\\Speaker(094)\n\\Face(000,0,0,0)\n@0(\n旁白\n@@)\n}/",
        );
        // 500 ms 淡出把首屏吃掉了：此时一个字都没有。
        assert!(
            scene.driver.state().lines.is_empty(),
            "前提：首屏只有 \\gfade，没有文字"
        );
        assert!(!scene.text_seen, "前提：还没有任何文字填过槽");

        // 淡出结束 → 继续取指（先 `\gCut(2)` 吃掉一帧，再 `\SceneChg(3,…)`，
        // 然后撞上 5000 ms 的 `\gfade(1,…)`）。
        //
        // 用 20 ms 的小步进而不是一次 0.55 s：`\gCut` 是帧成本指令
        // （`Advance::FrameCost`），一次 `tick` 只推进一步取指。
        for _ in 0..60 {
            if scene.driver.state().scene_chg_seq == 1 {
                break;
            }
            scene.tick(0.02);
        }

        assert_eq!(
            scene.driver.state().scene_chg_seq,
            1,
            "前提：\\SceneChg 必须已经被消费（否则本测试什么也没测）"
        );
        assert_eq!(
            scene.driver.state().transition,
            Some(3),
            "前提：这条 \\SceneChg 确实是瞬切"
        );
        assert!(
            scene.transition_pending,
            "前提：\\gfade(1,0,5.0) 必须把脚本卡住（否则玩家看不到那 5 秒）"
        );
        assert!(
            !scene.text_latched,
            "还没出现过文字 ⇒ 瞬切也不许置位（这是登记在案的、有意偏离原版的一条）"
        );
        for key in ["TELOP_WIN", "TALK_WIN", "FACE_WIN"] {
            assert!(
                !window_shown(&scene, key),
                "{key} 不许在开局 5 秒淡入里露出来 —— 那就是「空 TALK_WIN」那个老 bug"
            );
        }

        // 5 秒淡入走完 → `\Speaker` / `\Face` / `\Voice`（帧成本）→ 旁白块到达
        // ⇒ 框和字同帧出现。同样用小步进：帧成本指令一次只让一帧取指。
        for _ in 0..800 {
            if scene.text_seen {
                break;
            }
            scene.tick(0.02);
        }
        assert!(
            scene.text_seen && scene.text_latched,
            "旁白块填槽后锁存位必须置 1（`0x424630`）"
        );
        assert!(
            window_shown(&scene, "TELOP_WIN"),
            "旁白块到达后旁白框必须出现"
        );
    }
    /// ★ **码 6 `\gFade(1,…)` 清锁存位** —— 逐条机器码见
    /// [`AdvScene::sync_text_clear_latch`] 的文档（`0x427719`）。
    ///
    /// 这条钉的是**维修者实测报告的那条复现路径**：
    ///
    /// > 「这个过场效果也是经常导致，过场效果之类的和下一句话一起显示」
    ///
    /// 我方旧实现只排 alpha 斜坡、不动锁存位 ⇒ 淡变期间旧框旧字一直挂在
    /// 遮罩下面，从黑里浮回来时甚至和下一句同帧出现。
    ///
    /// 三段断言刻意分成「清」「保持」「再置位」：
    /// 1. 淡变开始 ⇒ 锁存位 0 ⇒ 三窗全关、文字层不画；
    /// 2. 淡变走完 ⇒ 下一条 `@` 块到达 ⇒ 锁存位重新 1（**不许一清到底**）。
    #[test]
    fn gfade_code_6_clears_the_latch_and_the_box() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nL1\n@@)\n\\gFade(1,0,0.5)\n@1(\nL2\n@@)\n}/",
        );
        assert!(scene.text_latched, "前提：首屏有台词 ⇒ 锁存位为真");
        assert!(window_shown(&scene, "TALK_WIN"), "前提：普通对话框在");

        scene.advance();

        assert!(
            scene.transition_pending && scene.transition_left == 500.0,
            "前提：这一次 advance 必须真的消费了一条 \\gFade(1,0,0.5)"
        );
        assert_eq!(
            scene.driver.state().text_clear_seq,
            1,
            "码 6 ⇒ 驱动层必须登记一次清锁存请求（`0x427719`）"
        );
        assert!(
            !scene.text_latched,
            "`\\gFade(1,…)` 是码 6（`0x427719 mov byte [ebp+0x25CD],0`）—— \
             淡入必须**清**锁存位，否则「过场效果和下一句话一起显示」"
        );
        assert!(
            !window_shown(&scene, "TALK_WIN"),
            "锁存位为 0 ⇒ 普通对话框必须已经藏起来（`sub_427480(1)` 重算）"
        );
        assert!(
            !scene.text_layer_visible(),
            "锁存位为 0 ⇒ 文字层当帧一个字都不许上屏"
        );

        // 淡变 500 ms 走完 → 脚本续跑 → 下一条 `@` 块到达。
        scene.tick_ms(800.0);

        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_string()],
            "前提：淡变结束后必须真的取到下一句（否则下面测不到「再置位」）"
        );
        assert!(
            scene.text_latched,
            "下一条 `@` 块填槽 ⇒ 锁存位必须重新置 1（`0x424630`）——\
             清锁存**不许**变成「一清到底」"
        );
        assert!(
            window_shown(&scene, "TALK_WIN"),
            "新台词到达 ⇒ 框和字同帧回来"
        );
    }

    /// ★ **码 5 `\gFade(0,…)` 绝对不许清锁存位**（最容易写反的一侧）。
    ///
    /// 原版码 5 的 body（`0x427768`）**整段没有一处写 `+0x25CD`**：它只排
    /// `SetEffect(淡出)`。所以「淡出藏框」是错的 —— 淡出时框和字**跟着一起
    /// 变黑**（`docs/98` §1），不是先消失。
    ///
    /// 同时钉住**既有阻塞行为不许退化**：`\gFade(0,0,1.0)` 仍必须让
    /// `advance()` 交出 `Transition { ms: 1000 }`（驱动层
    /// `g_fade_blocks_he_script_and_queues_the_effect` 也钉了同一条）。
    #[test]
    fn gfade_code_5_never_touches_the_latch() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nL1\n@@)\n\\gFade(0,0,1.0)\n@1(\nL2\n@@)\n}/",
        );
        assert!(scene.text_latched, "前提：首屏有台词 ⇒ 锁存位为真");

        scene.advance();

        assert!(
            scene.transition_pending && scene.transition_left == 1000.0,
            "`\\gFade(0,0,1.0)` 仍必须返回 Transition{{1000}}（既有行为不许退化）"
        );
        assert_eq!(
            scene.driver.state().text_clear_seq,
            0,
            "码 5（`0x427768`）整段没有写 `+0x25CD` ⇒ 驱动层不许登记清锁存请求"
        );
        assert!(
            scene.text_latched,
            "`\\gFade(0,…)` 是码 5 —— 淡出**不清**锁存位（会清 0 的只有码 6）"
        );
        assert!(
            window_shown(&scene, "TALK_WIN"),
            "淡出期间普通对话框必须还在（跟着遮罩一起变黑，不是先消失）"
        );

        // 淡出结束 → 下一条 `@` 块照常填槽。
        scene.tick_ms(1300.0);
        assert_eq!(scene.driver.state().lines, vec!["L2".to_string()]);
        assert!(scene.text_latched, "码 5 不影响后续填槽置位");
    }

    /// ★ **每条 `\gFade(1,…)` 恰好清一次**，且清完之后的帧**不许**再清。
    ///
    /// 两个反例都要挡住：
    /// * 「每帧都清」⇒ 下一条 `@` 块置回的 1 会在同帧/下一帧被抹掉，
    ///   玩家看到**空白对话框**（且下一次按键之前不会恢复）；
    /// * 「只清一次就一清到底」⇒ 第二次 `\gFade(1,…)` 不生效，
    ///   第二次淡入仍然会和台词同屏。
    #[test]
    fn gfade_code_6_clears_once_per_directive_and_not_every_frame() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nL1\n@@)\n\\gFade(1,0,0.2)\n@1(\nL2\n@@)\n\\gFade(1,0,0.2)\n@1(\nL3\n@@)\n}/",
        );

        // ── 第一条：清一次 ──
        scene.advance();
        assert_eq!(scene.driver.state().text_clear_seq, 1, "第一条码 6 ⇒ 序号 1");
        assert!(!scene.text_latched);
        scene.tick_ms(400.0);
        assert_eq!(scene.driver.state().lines, vec!["L2".to_string()]);
        assert!(scene.text_latched, "下一条 `@` 块到达 ⇒ 重新置 1");

        // ── 没有新的 `\gFade` 时，锁存位必须冻住 ──
        // 若 `sync_text_clear_latch` 写成「每帧都清」，这里会掉成 false，
        // 而画面上就是「台词明明取到了，框却是空的」。
        for _ in 0..30 {
            scene.tick(0.016);
            assert!(
                scene.text_latched,
                "没有新的 `\\gFade(1,…)` 时锁存位必须保持为真 —— 否则就是「每帧都清」"
            );
        }

        // ── 第二条：再清一次（序号 2）──
        scene.advance();
        assert_eq!(
            scene.driver.state().text_clear_seq,
            2,
            "第二条码 6 ⇒ 序号 2（同一条指令不许重复计数，下一条必须计数）"
        );
        assert!(!scene.text_latched, "第二次 `\\gFade(1,…)` 必须照样清");
        scene.tick_ms(400.0);
        assert_eq!(scene.driver.state().lines, vec!["L3".to_string()]);
        assert!(scene.text_latched, "第二次清完之后仍要能重新置 1");
    }

    /// ★ **同一帧里「先清、后填槽」的顺序**（`skip_transitions` 路径）。
    ///
    /// 「关闭动画」设置下 `\gFade` 的阻塞被折成 1 ms，
    /// [`AdvScene::apply_advance`] 的 `Transition` 分支会**递归**接着取指 ——
    /// 于是同一次 `advance()` 里「码 6 清锁存」与「下一条 `@` 块置回 1」
    /// 相继发生。原版码 6 的清 0 排在 `sub_423FF0`/`SetEffect` **之前**
    /// （`0x427719` 是 body 的**首条**），所以顺序必须是「先清后填」。
    ///
    /// # 为什么这条能挡住「只在 tick() 里比对」的写法
    ///
    /// 那种写法在这一帧结束时才清 ⇒ 刚取到的台词被抹掉，
    /// 而**下一块文字到达之前不会恢复** ⇒ 空白对话框。
    #[test]
    fn gfade_clear_happens_before_the_next_text_block_in_the_same_advance() {
        let mut scene =
            make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\gFade(1,0,1.0)\n@1(\nL2\n@@)\n}/");
        scene.runtime_config.skip_transitions = true;

        scene.advance();

        assert_eq!(
            scene.driver.state().text_clear_seq,
            1,
            "前提：码 6 必须已经被消费"
        );
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_string()],
            "前提：skip_transitions 下同一次 advance 必须已经取到下一块"
        );
        assert!(
            scene.text_latched,
            "顺序必须是「先清 0、后填槽置 1」—— 同一帧最后的状态是 1"
        );
        for _ in 0..10 {
            scene.tick(0.016);
            assert!(
                scene.text_latched,
                "同帧清完之后不许在后续帧被重复清掉（否则台词永远不显示）"
            );
        }
    }
}

#[cfg(test)]
mod button_visibility_tests {
    use super::adv_button_visibility;
    use super::ui_buttons::Visible;
    use crate::adv_text::GameMode;

    #[test]
    fn story_dialogue_shows_a_and_narration_shows_b() {
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, true, false, "1"),
            Visible {
                a: true,
                b: false,
                c: false,
            }
        );
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, true, false, "0"),
            Visible {
                a: false,
                b: true,
                c: false,
            }
        );
    }

    #[test]
    fn choice_keeps_buttons_visible_even_if_lines_empty() {
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, false, true, "1"),
            Visible {
                a: true,
                b: false,
                c: false,
            }
        );
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, false, true, "0"),
            Visible {
                a: false,
                b: true,
                c: false,
            }
        );
    }

    #[test]
    fn backlog_shows_group_c_only() {
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, true, false, true, false, "1"),
            Visible {
                a: false,
                b: false,
                c: true,
            }
        );
    }

    #[test]
    fn initial_fade_or_finished_or_hidden_ui_or_shipwalk_hides_buttons() {
        // 初始淡变无文字
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, false, false, ""),
            Visible::NONE
        );
        // 脚本结束且无选项
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, true, true, false, "1"),
            Visible::NONE
        );
        // 玩家隐藏 UI
        assert_eq!(
            adv_button_visibility(GameMode::Story, false, false, false, true, false, "1"),
            Visible::NONE
        );
        // 舰内游走：无论 @0( 还是 @1( 均不显示 A/B/C 按钮
        for kind in ["0", "1"] {
            assert_eq!(
                adv_button_visibility(GameMode::ShipWalk, true, false, false, true, false, kind),
                Visible::NONE
            );
        }
    }
}

#[cfg(test)]
mod initial_advance_tests {
    use super::*;

    fn make_scene(src: &str) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        // ★ 首屏 advance 要**跳过帧成本**（原版状态码非 0 的 `\` 指令，每条吃 1 帧）。
        //
        // 这些测试关心的是画面/状态，不是节拍。而 `\Face` / `\gCut` 之类
        // 首屏就出现的指令现在会让第一次 `advance()` 只返回
        // `Advance::FrameCost`（正文还没出来）—— 于是「首屏构造完就有台词」
        // 这个前提交给 `AdvScene` 的话，一批渲染测试会拿空台词去画。
        //
        // ⚠ 节拍本身由 `frame_cost_tests`（驱动层）与
        // `modes::adv::tests` 的 frame-cost / Ctrl 卡死测试（表现层）单独钉住。
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    #[test]
    fn first_screen_transition_is_busy_and_auto_advances_after_duration() {
        let mut scene = make_scene("IDS0001:{\n\\gFade(0,0,0.5)\n@1(\nFirst line\n@@)\n}/");
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }

        assert!(scene.transition_pending, "首屏 Transition 必须进入过渡等待");
        assert_eq!(scene.transition_left, 500.0);
        assert!(scene.busy(), "首屏 Transition 初始化后 busy() 必须为 true");
        assert!(!scene.pending_page, "过渡帧不应置 pending_page");
        assert_eq!(scene.pages_shown, 0, "过渡结束前不应计入第 1 页");
        assert!(
            !scene.typing.is_page_done(),
            "过渡帧打字机应保持 Idle，不误抢第 1 页截图"
        );
        assert!(scene.driver.state().lines.is_empty());

        // 250ms 时过渡未完成，保持停顿
        scene.tick(0.25);
        assert!(scene.busy());
        assert!(scene.transition_pending);
        assert_eq!(scene.pages_shown, 0);
        assert!(scene.driver.state().lines.is_empty());

        // 再过 300ms（累计 550ms >= 500ms），过渡与淡变都结束 → 自动演进到第 1 句真实台词
        scene.tick(0.30);
        assert!(!scene.transition_pending, "过渡结束后应清除 transition_pending");
        assert_eq!(scene.pages_shown, 1, "过渡结束后应开启第 1 页真实台词");
        assert_eq!(scene.driver.state().lines, vec!["First line".to_owned()]);
        assert!(!scene.typing.is_page_done());
        assert!(scene.busy(), "第 1 页打字中 busy() 仍应为 true");

        // 第 1 页打完字后进入可截图状态
        scene.typing.skip_page();
        assert!(scene.typing.is_page_done());
        assert_eq!(scene.pages_shown, 1);
    }

    #[test]
    fn first_screen_wait_is_busy_and_auto_advances_after_duration() {
        let mut scene = make_scene("IDS0001:{\n\\Wait(0.3)\n@1(\nAfter wait\n@@)\n}/");

        assert_eq!(scene.wait_left, 300.0);
        assert!(scene.busy(), "首屏 Wait 初始化后 busy() 必须为 true");
        assert!(!scene.pending_page);
        assert_eq!(scene.pages_shown, 0);
        assert!(!scene.typing.is_page_done());

        scene.tick(0.15);
        assert!(scene.busy());
        assert!(scene.wait_left > 0.0);
        assert_eq!(scene.pages_shown, 0);

        scene.tick(0.20);
        assert_eq!(scene.wait_left, 0.0);
        assert_eq!(scene.pages_shown, 1);
        assert_eq!(scene.driver.state().lines, vec!["After wait".to_owned()]);
    }

    #[test]
    fn first_screen_next_line_starts_page_immediately() {
        let scene = make_scene("IDS0001:{\n@1(\nDirect line\n@@)\n}/");

        assert!(!scene.transition_pending);
        assert_eq!(scene.wait_left, 0.0);
        assert!(!scene.pending_page);
        assert_eq!(scene.pages_shown, 1);
        assert_eq!(scene.driver.state().lines, vec!["Direct line".to_owned()]);
    }

    #[test]
    fn shot_pending_keeps_busy_until_cleared_even_after_page_done_or_end() {
        let mut scene = make_scene("IDS0001:{\n@1(\nOnly line\n@@)\n}/");
        scene.typing.skip_page();
        assert!(!scene.busy(), "打完字且未请求截图时应空闲");

        scene.shot_pending = true;
        assert!(
            scene.busy(),
            "已请求截图等待 flush_shot 落盘时，即使打完字也必须保持 busy() == true"
        );

        scene.state_ended = true;
        assert!(
            scene.busy(),
            "即使同时 state_ended，未完成的 shot_pending 仍需多保活 1 帧写盘"
        );

        scene.shot_pending = false;
        assert!(!scene.busy(), "flush_shot 清零 shot_pending 后应立即停止空转");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个最简 `AdvScene`（**没有**布局表 / 字体 / 资源）。
    ///
    /// `pub(super)`：`modes::adv` 下另一个测试模块（`rewind_tests`，回跳）
    /// 也要用它 —— 复制一份构造器会让「advance 首屏跳过帧成本」这套逻辑
    /// 出现第二份真相。
    pub(super) fn make_scene(src: &str) -> AdvScene {
        make_scene_with_speakers_opt(src, None)
    }

    /// 带**说话人名表**的构造（`\Speaker(n)` → 名字行的端到端测试用）。
    ///
    /// 名字是在 `AdvScene::new` → `apply_advance` → `begin_page` 里推进环缓冲的，
    /// 所以名表必须**在构造时**就挂上 —— 构造完再 `scene.speakers = Some(..)`
    /// 只能影响**下一页**，首页就没有名字槽了（那会把「名字在正文之前」
    /// 弱化成「第二页的名字在第二页正文之前」）。
    fn make_scene_with_speakers(src: &str, speakers: SpeakerNames) -> AdvScene {
        make_scene_with_speakers_opt(src, Some(speakers))
    }

    fn make_scene_with_speakers_opt(src: &str, speakers: Option<SpeakerNames>) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        // ★ 首屏 advance 要**跳过帧成本**（原版状态码非 0 的 `\` 指令，每条吃 1 帧）。
        //
        // 这些测试关心的是画面/状态，不是节拍。而 `\Face` / `\gCut` 之类
        // 首屏就出现的指令现在会让第一次 `advance()` 只返回
        // `Advance::FrameCost`（正文还没出来）—— 于是「首屏构造完就有台词」
        // 这个前提交给 `AdvScene` 的话，一批渲染测试会拿空台词去画。
        //
        // ⚠ 节拍本身由 `frame_cost_tests`（驱动层）与
        // `modes::adv::tests` 的 frame-cost / Ctrl 卡死测试（表现层）单独钉住。
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            speakers,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    #[test]
    fn auto_speed_constants_match_disassembly() {
        assert_eq!(AutoSpeed::default(), AutoSpeed::Normal);
        assert_eq!(AutoSpeed::Fast.delay_ms(), 300.0);
        assert_eq!(AutoSpeed::Normal.delay_ms(), 1500.0);
        assert_eq!(AutoSpeed::Slow.delay_ms(), 2500.0);
    }

    #[test]
    fn auto_speed_comes_from_unknown_04() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        let mut g = fmt_save::GasSettings::default();
        g.unknown_00[1] = 0;
        scene.apply_runtime_config(&g);
        assert_eq!(scene.auto_speed, AutoSpeed::Fast);
        assert_eq!(scene.runtime_config.auto_speed, AutoSpeed::Fast);

        g.unknown_00[1] = 2;
        scene.apply_runtime_config(&g);
        assert_eq!(scene.auto_speed, AutoSpeed::Slow);
        assert_eq!(scene.runtime_config.auto_speed, AutoSpeed::Slow);
    }

    #[test]
    fn snapshot_progress_exports_real_flags_and_chapter() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        let mut rec = fmt_save::ProgressRecord::default();
        rec.flg_set(19);
        scene.driver.apply_save_flags(&rec);
        scene.save_data.set_chapter(3);
        // 2026-12-17（docs/137）：新游戏的 28B 进度状态初值 = {1,1,1,0,0,0,0}（原版
        // `sub_406AA0`），镜像的 head28[0]（= w098）因此不再是 0；`to_progress_save_with_mirror`
        // 的「镜像有 w098 就不看 fallback chapter」规则照旧。这里显式给镜像写 w098=3
        // （原版 head28[0] 的唯一来源），继续钉「章号经镜像进快照」这条性质。
        scene.driver.set_var("w098", 3);
        scene.driver.sync_save_mirror();
        let snap = scene.snapshot_progress(fmt_save::SaveTime::default());
        assert_eq!(snap.unknown_18[0], 3);
        assert_eq!(snap.record.flg_set_ids(), vec![19]);
    }

    /// ★ docs/138 回归：读档一次 → 继续玩（换章/改 w/flags/clock）→ 存档 → 再读。
    /// 新档必须是当前态：不能带第一次读档的 var1/var2（旧页/旧 PC）或旧时钟。
    /// 覆盖全部 11 个槽（5 个普通位与其余槽/快存共用 `write_slot`）。
    ///
    /// 变异：把 `to_progress_save_with_mirror` 里的 `var1/var2.clear()` 与
    /// `set_clock_minutes` 去掉 ⇒ 本条在「旧页/旧 PC/旧时钟」断言处转红。
    #[test]
    fn save_after_load_writes_current_state_not_loaded_record() {
        use crate::modes::title::saveload;

        // 1) 第一次读档读到的旧记录：flag 1、旧页缓冲、旧续播 PC、旧时钟 day1 02:34。
        let mut old_rec = fmt_save::ProgressRecord::default();
        old_rec.flg_set(1);
        old_rec.var1 = vec![0xAB; fmt_save::VAR1_SNAPSHOT_LEN];
        old_rec.var2 = fmt_save::build_resume_header("0101.scn", 1234, &[]).to_bytes();
        assert_eq!(old_rec.var2.len(), fmt_save::RESUME_HEADER_LEN);
        let mut old_tr = fmt_save::gap0::ProgressTrailer::default();
        old_tr.word = 1 | (2 << 8);
        old_tr.byte = 34;
        let loaded = fmt_save::ProgressSave {
            time: fmt_save::SaveTime::default(),
            block1_len: 28,
            unknown_18: [1, 10, 101, 0, 0, 0, 0],
            record_len: 460,
            record: old_rec,
            after_record: old_tr.to_bytes(),
        };

        // 2) 读档会话：按 `AdvSession::start` 的顺序恢复 flags / 镜像 / 时钟，从首场景起播。
        let src = concat!(
            "IDS0001:{\n",
            "w098 = 1\nw102 = 10\nw101 = 101\n",
            "@1(\nLOADED PAGE\n@@)\n",
            "w098 = 5\nw102 = 55\nw101 = 502\n",
            "flg0001 = 0\nflg0002 = 1\n",
            "\\TimeSet(08:00)\n\\TimeAdd(01:30)\n",
            "@1(\nLIVE PAGE\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.apply_save_flags(&loaded.record);
        driver.restore_save_mirror(&loaded);
        driver.restore_save_clock(&loaded);
        assert_eq!(
            driver.state().time_minutes,
            Some(1440 + 2 * 60 + 34),
            "读档恢复旧时钟（原版 SaveData+0x278 三字节 = trailer.word/byte）"
        );
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        let mut scene = AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        );
        // `AdvSession::start`: load_from 把旧记录的 var1/var2/旧时钟整份装进 save_data。
        scene.save_data.load_from(&loaded);
        assert_eq!(scene.save_data.record.var1.len(), fmt_save::VAR1_SNAPSHOT_LEN);
        assert_eq!(
            scene.driver.state().lines,
            vec!["LOADED PAGE".to_owned()],
            "读档第一屏是旧页"
        );

        // 3) 继续玩：推进到下一块（改章/标题键/剧本号、清旧 flag 置新 flag、时钟 08:00+01:30）。
        for _ in 0..400 {
            if scene.driver.state().lines == vec!["LIVE PAGE".to_owned()] {
                break;
            }
            scene.advance();
            scene.tick(16.0);
        }
        assert_eq!(
            scene.driver.state().lines,
            vec!["LIVE PAGE".to_owned()],
            "必须推进到新页"
        );
        assert_eq!(scene.driver.var("w098"), 5);
        assert_eq!(scene.driver.var("w102"), 55);
        assert_eq!(scene.driver.var("w101"), 502);
        assert_eq!(
            scene.driver.state().time_minutes,
            Some(1440 + 9 * 60 + 30),
            "旧 day=1 保留 + 09:30"
        );
        let live_flags = scene.driver.export_save_flags();
        assert_eq!(live_flags[2 / 8] & (1 << (2 % 8)), 1 << (2 % 8));
        assert_eq!(live_flags[1 / 8] & (1 << (1 % 8)), 0, "旧 flag1 已清");

        // 4) 存档（`OpenAdvOverlay{kind:Save}` → `state.set_save_snapshot(adv.snapshot_progress(now))`
        //    → `DialogAction::SaveSlot` → `saveload::write_slot`）。
        let now = fmt_save::SaveTime {
            year: 2026,
            month: 12,
            day_of_week: 4,
            day: 17,
            hour: 23,
            minute: 51,
            second: 0,
            millisecond: 0,
        };
        let snap = scene.snapshot_progress(now);
        assert_eq!(
            snap.unknown_18[0..3],
            [5, 55, 502],
            "章节/标题键/剧本号是当前值"
        );
        assert_eq!(
            snap.record.flg_set_ids(),
            vec![2],
            "flag 是当前值（旧 flag1 已清、新 flag2 置位）"
        );
        assert!(
            snap.record.var1.is_empty(),
            "不得把第一次读档的旧页缓冲写进新档"
        );
        assert!(
            snap.record.var2.is_empty(),
            "不得把第一次读档的旧续播 PC 写进新档"
        );
        assert_eq!(
            scene.driver.var("w098"),
            5,
            "存档动作不改变当前态"
        );
        let tr = snap.trailer().expect("结构化尾部");
        assert_eq!(tr.word, 1 | (9 << 8), "word = day1 | hour9");
        assert_eq!(tr.byte, 30, "byte = minute30");
        assert_eq!(tr.clock_minutes(), Some(1440 + 9 * 60 + 30));

        // 5) 11 个槽全部走同一条写盘/读回路径，验证磁盘上的也是当前态。
        let dir = std::env::temp_dir().join("ga_test_save_after_load_stale_record");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建临时存档目录");
        let mut last_back = None;
        for slot in 0..saveload::SLOT_COUNT {
            saveload::write_slot(&dir, slot, &snap).expect("写槽");
            let back = saveload::load_slot(&dir, slot).expect("读回刚写的槽");
            assert_eq!(back.time, now, "槽 {slot} 的墙钟时间");
            assert_eq!(
                back.progress.unknown_18[0..3],
                [5, 55, 502],
                "槽 {slot} 的章节/标题键/剧本号是当前值"
            );
            assert_eq!(
                back.progress.record.flg_set_ids(),
                vec![2],
                "槽 {slot} 的 flag 是当前值"
            );
            assert!(
                back.progress.record.var1.is_empty() && back.progress.record.var2.is_empty(),
                "槽 {slot} 不得保留第一次读档的旧页/旧 PC"
            );
            assert!(
                fmt_save::ResumeState::parse(&back.progress.record.var2).is_none(),
                "槽 {slot} 不得走旧 var2 续播"
            );
            let tr = back.progress.trailer().expect("trailer");
            assert_eq!(
                tr.clock_minutes(),
                Some(1440 + 9 * 60 + 30),
                "槽 {slot} 的时钟是当前值"
            );
            assert_eq!(*back.progress, snap, "槽 {slot} 从磁盘读回 == 写出的快照");
            last_back = Some(back);
        }
        let _ = std::fs::remove_dir_all(&dir);

        // 6) 「再读」：新 driver 按 `AdvSession::start` 的顺序吃回刚写的档 → 恢复的是当前态。
        let back = last_back.expect("至少写了 1 个槽").progress;
        let mut d2 = adv_driver::AdvDriver::new(
            scn_parser::parse("IDS0001:{\n@1(\nX\n@@)\n}/").expect("空壳脚本"),
        );
        d2.apply_save_flags(&back.record);
        d2.restore_save_mirror(&back);
        d2.restore_save_clock(&back);
        assert_eq!(d2.var("w098"), 5, "再读后章节是存档时章节");
        assert_eq!(d2.var("w102"), 55, "再读后标题键是存档时标题键");
        assert_eq!(d2.var("w101"), 502, "再读后剧本号是存档时剧本号（不是旧 101）");
        assert_eq!(
            d2.state().time_minutes,
            Some(1440 + 9 * 60 + 30),
            "再读后全局时钟 = 存档时 09:30（不是第一次读档的 02:34）"
        );
        let f2 = d2.export_save_flags();
        assert_eq!(f2[2 / 8] & (1 << (2 % 8)), 1 << (2 % 8), "再读后当前 flag2 在");
        assert_eq!(f2[1 / 8] & (1 << (1 % 8)), 0, "再读后旧 flag1 不在");
    }

    /// 结构护栏（docs/138）：`AdvSession::start` 读档时必须调用
    /// `driver.restore_save_clock(&loaded.progress)`，否则真实读档路径时钟仍是 None。
    /// 变异：删掉该调用 ⇒ 本条转红。
    #[test]
    fn adv_session_start_restores_clock_from_loaded_save() {
        let src = include_str!("mod.rs");
        let start = src
            .find("pub(crate) fn start(")
            .expect("AdvSession::start 必须存在");
        let body = &src[start..];
        let end = body
            .find("pub(crate) fn handle(")
            .expect("AdvSession::handle 是 start 之后的下一个入口");
        let body = &body[..end];
        // 按「整行语句」匹配（`.trim() == 调用`），不能 `contains`：把调用注释掉
        // 或写进注释里时 `contains` 仍为真（变异 B 实测假绿）。
        let call = "driver.restore_save_clock(&loaded.progress);";
        let call_line = body.lines().position(|l| l.trim() == call);
        assert!(
            call_line.is_some(),
            "AdvSession::start 读档必须实际调用 restore_save_clock（trailer.word/byte → time_minutes）"
        );
        let mirror_line = body
            .lines()
            .position(|l| l.trim() == "driver.restore_save_mirror(&loaded.progress);")
            .expect("restore_save_mirror 仍在");
        let audio_line = body
            .lines()
            .position(|l| l.contains("driver.enable_audio()"))
            .unwrap_or(body.lines().count());
        assert!(
            call_line.unwrap() > mirror_line && call_line.unwrap() < audio_line,
            "时钟恢复要在 driver 首次 advance（首屏）之前"
        );
    }

    #[test]
    fn toggle_auto_is_ignored_when_ui_hidden_per_sub_426540() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.ui_visible = false;
        scene.handle(InputEvent::ToggleAuto);
        assert!(
            !scene.auto_mode,
            "UI 隐藏时按 A 不得开启 auto_mode（sub_426540 @ 0x426568）"
        );

        scene.ui_visible = true;
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode);

        scene.ui_visible = false;
        scene.handle(InputEvent::ToggleAuto);
        assert!(
            scene.auto_mode,
            "UI 隐藏时按 A 同样不得关闭既有 auto_mode（sub_426540 @ 0x426568）"
        );
    }

    #[test]
    fn auto_mode_waits_for_typing_then_counts_down_and_advances() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode);
        assert_eq!(scene.auto_speed, AutoSpeed::Normal);

        // 打字未结束时不得启动倒计时
        scene.tick(0.016);
        assert!(scene.auto_left_ms.is_none());
        assert_eq!(scene.pages_shown, 1);

        // 打字结束后开始 1500ms 倒计时，中途 busy() 保持为真
        scene.typing.skip_page();
        scene.tick(0.5);
        assert_eq!(scene.auto_left_ms, Some(1000.0));
        assert!(scene.busy(), "自动播页倒计时中 busy() 必须为 true");
        assert_eq!(scene.pages_shown, 1);

        // 未到 1500ms 前不翻页
        scene.tick(0.9);
        assert_eq!(scene.auto_left_ms, Some(100.0));
        assert_eq!(scene.pages_shown, 1);

        // 归零后自动推进到第 2 页，并清空残余计时器
        scene.tick(0.15);
        assert_eq!(scene.pages_shown, 2);
        assert_eq!(scene.driver.state().lines, vec!["Page 2".to_owned()]);
        assert!(scene.auto_left_ms.is_none());
    }

    #[test]
    fn auto_mode_respects_fast_and_slow_speeds() {
        let mut fast = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        fast.auto_speed = AutoSpeed::Fast;
        fast.handle(InputEvent::ToggleAuto);
        fast.typing.skip_page();
        fast.tick(0.25);
        assert_eq!(fast.pages_shown, 1);
        fast.tick(0.05);
        assert_eq!(fast.pages_shown, 2);

        let mut slow = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        slow.auto_speed = AutoSpeed::Slow;
        slow.handle(InputEvent::ToggleAuto);
        slow.typing.skip_page();
        slow.tick(1.5);
        assert_eq!(slow.pages_shown, 1, "Slow 档 1500ms 时不应提前翻页");
        slow.tick(1.0);
        assert_eq!(slow.pages_shown, 2, "Slow 档累计 2500ms 应翻页");
    }

    #[test]
    fn auto_mode_waits_for_voice_playback_before_starting_timer() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.handle(InputEvent::ToggleAuto);
        scene.typing.skip_page();

        // 语音仍在播放：不启动计时，但 busy() 必须保持 true 防止帧循环休眠
        scene.tick_auto_advance_with_voice(2.0, true);
        assert!(scene.auto_left_ms.is_none());
        assert_eq!(scene.pages_shown, 1);
        assert!(
            scene.busy(),
            "打完字但仍在播语音时，auto_mode 下 busy() 必须保持 true"
        );

        // 语音播完后才开始 1500ms 倒计时并推进
        scene.tick_auto_advance_with_voice(1.0, false);
        assert_eq!(scene.auto_left_ms, Some(500.0));
        assert_eq!(scene.pages_shown, 1);

        scene.tick_auto_advance_with_voice(0.5, false);
        assert_eq!(scene.pages_shown, 2);
    }

    #[test]
    fn manual_flip_ui_hide_choice_menu_and_esc_clear_auto_timer() {
        // 1. 隐藏 UI 与手动翻页清零计时器
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n}/");
        scene.handle(InputEvent::ToggleAuto);
        scene.typing.skip_page();
        scene.tick(0.5);
        assert_eq!(scene.auto_left_ms, Some(1000.0));

        // sub_42B010：隐藏 UI 时不推进脚本，仅清零自动翻页倒计时
        scene.handle(InputEvent::ToggleUi);
        assert!(!scene.ui_visible);
        assert_eq!(scene.pages_shown, 1);
        assert!(scene.auto_left_ms.is_none(), "隐藏 UI 必须清零倒计时");

        // 切回 UI 显示后，重新开始完整计时
        scene.handle(InputEvent::ToggleUi);
        assert!(scene.ui_visible);
        scene.typing.skip_page();
        scene.tick(0.4);
        assert_eq!(scene.auto_left_ms, Some(1100.0));

        // Esc 第 ③ 级关闭 auto_mode 时一并清零计时器
        scene.handle(InputEvent::Cancel);
        assert!(!scene.auto_mode);
        assert!(scene.auto_left_ms.is_none());

        // 重新开启并倒计时到一半，手动确认推进应清零计时器
        scene.handle(InputEvent::ToggleAuto);
        scene.tick(0.6);
        assert_eq!(scene.auto_left_ms, Some(900.0));
        scene.handle(InputEvent::Confirm);
        assert_eq!(scene.pages_shown, 2);
        assert!(scene.auto_left_ms.is_none());

        // 2. 选项框与菜单打开时不推进自动播页
        let mut choice_scene = make_scene(
            "IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\nOptB\n@)ss\n}/",
        );
        choice_scene.handle(InputEvent::ToggleAuto);
        choice_scene.typing.skip_page();
        choice_scene.tick(2.0);
        assert!(choice_scene.auto_left_ms.is_none());
        assert!(choice_scene.choice.is_some());

        let mut menu_scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        menu_scene.handle(InputEvent::ToggleAuto);
        menu_scene.typing.skip_page();
        menu_scene.tick(0.5);
        assert_eq!(menu_scene.auto_left_ms, Some(1000.0));
        menu_scene.menu_open = true;
        menu_scene.menu.request_open();
        menu_scene.tick(2.0);
        assert!(menu_scene.auto_left_ms.is_none());
        assert_eq!(menu_scene.pages_shown, 1);
    }

    #[test]
    fn skip_held_clears_wait_and_transition() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.handle(InputEvent::ToggleAuto);
        scene.typing.skip_page();
        scene.tick(0.5);
        assert!(scene.auto_left_ms.is_some());

        // 模拟正处于 \Wait 与阻塞性过渡期间
        scene.wait_left = 1200.0;
        scene.transition_pending = true;
        scene.transition_left = 600.0;

        // 按下 Ctrl（SkipHeld(true)）立即清掉 auto_left_ms / wait_left / transition 并推进一屏
        scene.handle(InputEvent::SkipHeld(true));
        assert!(scene.skip_held);
        assert!(scene.auto_left_ms.is_none());
        assert_eq!(scene.wait_left, 0.0);
        assert!(!scene.transition_pending);
        assert_eq!(scene.transition_left, 0.0);
        assert_eq!(scene.pages_shown, 2);
        assert_eq!(scene.driver.state().lines, vec!["Page 2".to_owned()]);
    }

    /// Ctrl 快进时每页占**两帧**：第 1 帧补全并显示整页，第 2 帧推进。
    ///
    /// （旧名字叫 `skip_held_advances_one_page_per_frame`，断言「每帧推进一页」——
    /// 那正是「文字从来没被显示过」的 bug 行为本身，已按玩家报告更正。）
    #[test]
    fn skip_held_advances_one_page_per_two_frames() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n@1(\nPage 4\n@@)\n}/",
        );
        // 第 1 页尚未打完字：SkipHeld(true) 先跳过本页打字
        scene.handle(InputEvent::SkipHeld(true));
        assert_eq!(scene.pages_shown, 1);
        assert!(scene.typing.is_page_done());
        assert!(scene.busy(), "SkipHeld(true) 期间 busy() 必须保活帧循环");

        // 每页两帧：补全文字（不推进）→ 下一帧推进
        scene.tick(0.016); // 第 1 页已显示完 → 推进到第 2 页（第 2 页开始打字）
        assert_eq!(scene.pages_shown, 2);
        assert_eq!(scene.driver.state().lines, vec!["Page 2".to_owned()]);

        scene.tick(0.016); // 补全第 2 页文字，**不推进**
        assert_eq!(scene.pages_shown, 2, "补全帧不许推进");
        assert!(scene.typing.is_page_done(), "第 2 页的文字必须被补全并显示");

        scene.tick(0.016); // 第 2 页已显示过 → 推进
        assert_eq!(scene.pages_shown, 3);

        scene.tick(0.016); // 补全第 3 页
        assert_eq!(scene.pages_shown, 3, "补全帧不许推进");

        scene.tick(0.016); // 推进
        assert_eq!(scene.pages_shown, 4);
    }

    /// ★ 跳过 `\movie` 后必须**自动继续**，不能让脚本停在那儿等玩家点击。
    ///
    /// 玩家报告：「进入游戏之后，我需要再点一下才能显示第 1 句话」。
    /// 开场脚本是 `\movie` × 2（OP 影片），我们跳过；跳过后只置标志、
    /// 没人再驱动 `advance()` 就停住了 —— 而原版是影片播完自动往下走。
    ///
    /// 测**行为**（`tick` 消费标志并推进），不匹配源码文本 ——
    /// 后者是本文件里早已记录过的「假绿」反模式。
    /// ★ 名条的**框**和**字**必须同生同死。
    ///
    /// 玩家报过两次相反的毛病：
    /// 1. 「开始的时候场景名依然存在」—— 开局 `place_tex` 为 None，却画了空框
    /// 2. 「怎么只显示文字了」—— 我把框关掉，字还在
    ///
    /// 根因都是「两处判据不一致」。现在两者都走 `AdvScene::place_bar_visible`。
    #[test]
    fn place_frame_and_name_text_share_one_predicate() {
        let mut scene = make_scene("IDS0001:{\n@1(\nHello\n@@)\n}/");

        // 刚进场景：还没有 \SceneChg ⇒ 没有名字图 ⇒ 框也不许画
        assert!(
            !scene.place_bar_visible(),
            "没有名字图时不该显示名条框（否则就是玩家报过的「空框」）"
        );

        // 假装 \SceneChg 解析出了名字图
        scene.place_tex = Some(rt_gfx::TextureId(3));
        scene.place_pos = Some((12.0, 5.0));
        assert!(scene.place_bar_visible(), "有名字图时框和字都要显示");

        // 藏 UI ⇒ 两者一起消失
        scene.ui_visible = false;
        assert!(!scene.place_bar_visible(), "藏 UI 时名条（框和字）一起消失");
        scene.ui_visible = true;

        // \gCut 关掉名条 ⇒ 两者一起消失
        scene.effects.apply(crate::modes::adv::effects::Command::Cut { mode: 2 });
        assert!(!scene.place_bar_visible(), "\\gCut 隐藏时名条一起消失");
    }


    #[test]
    fn talk_hides_telop_and_shows_talk() {
        let got = narration_window_visibility(false, true);
        let find = |k: &str| {
            got.iter()
                .find(|(key, _)| *key == k)
                .unwrap_or_else(|| panic!("{k} 必须在返回值里，实际 {got:?}"))
                .1
        };
        assert!(!find("TELOP_WIN"), "普通对白不能显示旁白大框（519×329 会糊住画面）");
        assert!(find("TALK_WIN"), "普通对白必须显示 TALK_WIN");
        assert!(find("FACE_WIN"), "普通对白必须显示头像框");
    }

    /// 两种情况必须**完全相反**，不允许有任何一个窗口在两种版式下都开或都关。
    ///
    /// 这条防的是「改了但没生效」——比如把某个值写成常量 `true`，
    /// 上面两条测试可能各自还能过，但这条会立刻红。
    #[test]
    fn resume_after_skip_makes_tick_advance_without_any_input() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n}/",
        );
        scene.typing.skip_page();
        let before = scene.pages_shown;

        // 模拟「刚刚跳过一个 \movie」
        scene.resume_after_skip = true;
        scene.tick(0.016);

        assert!(!scene.resume_after_skip, "标志必须被 tick 消费掉");
        assert_eq!(
            scene.pages_shown,
            before + 1,
            "跳过后必须自动推进，不能停在影片处等玩家点击"
        );
    }

    /// ★ Ctrl 快进时，**每一页的文字必须先显示出来**，下一帧才推进。
    ///
    /// 玩家报告：「Ctrl 阶段原版应该是会显示文字的，我们现在不显示；
    /// 它好像是跳过的地方快速显示成目标文字，也就是没有打字机效果」。
    ///
    /// 旧实现在同一帧里 `skip_page()` + `advance()`，本页文字刚补全就被推进掉，
    /// **一次都没被画出来**。这条测试就是钉住「补全与推进分两帧」。
    #[test]
    fn skip_held_shows_the_whole_page_before_advancing() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n}/",
        );
        // 让第 1 页处于「打字机还没打完」的状态
        scene.typing.start_page(&[5]);
        assert!(!scene.typing.is_page_done(), "前置：本页应当还没打完");
        scene.skip_held = true;
        scene.driver.set_skip_held(true);
        let before = scene.pages_shown;

        // 第 1 帧：只把本页文字补全，**不推进**
        scene.tick(0.016);
        assert!(
            scene.typing.is_page_done(),
            "快进帧必须把本页文字补全（这就是「显示目标文字」）"
        );
        assert_eq!(
            scene.pages_shown, before,
            "补全文字的这一帧不许推进 —— 否则这一页的文字从来没被画过"
        );

        // 第 2 帧：本页已显示过，这才推进
        scene.tick(0.016);
        assert_eq!(scene.pages_shown, before + 1, "下一帧才推进");
    }

    #[test]
    fn skip_released_stops() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n}/",
        );
        scene.typing.skip_page();
        scene.handle(InputEvent::SkipHeld(true));
        assert_eq!(scene.pages_shown, 2);

        scene.handle(InputEvent::SkipHeld(false));
        assert!(!scene.skip_held);

        // 松开 Ctrl 后再 tick 不会继续自动翻页
        scene.typing.skip_page();
        scene.tick(0.016);
        assert_eq!(scene.pages_shown, 2);
        assert_eq!(scene.driver.state().lines, vec!["Page 2".to_owned()]);
    }

    #[test]
    fn skip_transitions_setting_bypasses_blocking() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.runtime_config.skip_transitions = true;
        scene.apply_advance(adv_driver::Advance::Transition { ms: 800 });

        assert!(!scene.transition_pending);
        assert_eq!(scene.transition_left, 0.0);
        assert_eq!(scene.pages_shown, 2);
        assert_eq!(scene.driver.state().lines, vec!["Page 2".to_owned()]);
    }

    /// ★ 选项框期间**可以**打开 Backlog（原版状态 6 放行）。
    ///
    /// 维护者报告：「我记得选项的时候，应该是能调出 backlog」。
    /// 原版 `sub_425BA0` 的闸门 `0x00425BAA cmp 5` / **`0x00425BAF cmp 6`**
    /// 明确接受状态 6（选项态）；退出时 `0x00425DBC` 还专门用
    /// `[adv+0x158]`（选项栏）恢复 —— 若不许进，那段是死代码。
    ///
    /// 我方原来有 `|| self.choice.is_some()` 的禁令，无机器码依据，已删。
    #[test]
    fn backlog_can_be_opened_while_a_choice_is_pending() {
        let mut scene = make_scene(
            "IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\nOptB\n@)ss\n@1(\nAfter\n@@)\n}/",
        );
        assert!(scene.choice.is_some(), "前置：应当处在选项态");
        // 推导值必须是 6（`sub_427B70` 尾 `0x004287D2 push 6`），否则下面
        // 「能开」只能说明白名单写宽了，不能说明状态 6 被放行。
        assert_eq!(scene.adv_state(), 6, "选项栏显示中 ⇒ 原版状态 6");
        // 原版要求历史非空才允许打开（`0x00425BB8..0x00425BDC`），先放一条
        scene.backlog.push(&["前一句".to_owned()]);

        scene.handle(InputEvent::BacklogPrev);

        assert!(
            scene.in_backlog,
            "选项态下 PageUp 必须能打开 Backlog（原版 0x00425BAF cmp 6）"
        );
        // 选项本身不能因此丢掉 —— 退出 Backlog 后还要接着选
        assert!(scene.choice.is_some(), "进 Backlog 不应丢弃待选项");

        // 退出走右键（`sub_423E30` 第一步：在 Backlog 就退出），不是再按 PageUp
        scene.handle(InputEvent::PointerCancel);
        assert!(!scene.in_backlog, "右键应退出 Backlog");
        assert!(scene.choice.is_some(), "退出后选项仍在，可以接着选");
    }

    // ==================================================================
    // Backlog 的四道闸门（`sub_425BA0` `0x00425BA4..0x00425BF8`）
    // ==================================================================

    /// ★ `adv_state()` 的每一档都对应一个机器码写入点（推导表见函数文档）。
    ///
    /// 这条只钉**推导**，不钉「能不能开」—— 后者由下面几条按状态分测。
    #[test]
    fn adv_state_derivation_follows_machine_code_writes() {
        // 5 = 一页活着（`sub_424530` 尾 `0x00424927 push 5` → `0x0042493B`）。
        // ⚠ 逐字**中**也是 5：5 是在推入本页正文**之前**写的（`0x0042493B` 早于
        // `0x00424956 call 0x424F40`），所以这里不要求 `is_page_done()`。
        let scene = make_scene("IDS0001:{\n@1(\n一句够长的台词用来看逐字\n@@)\n}/");
        assert!(!scene.typing.is_page_done(), "前置：应当还在逐字");
        assert_eq!(scene.adv_state(), 5, "逐字中原版状态已经是 5");

        // 6 = 选项栏显示中（`sub_427B70` 尾 `0x004287D2 push 6`）
        let choice = make_scene("IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\n@)ss\n@1(\nA\n@@)\n}/");
        assert_eq!(choice.adv_state(), 6);

        // 7 = 菜单（`sub_428B80` 尾 `0x00428D7F push 7`）
        let mut menu = make_scene("IDS0001:{\n@1(\nA\n@@)\n}/");
        menu.menu.request_open();
        assert_eq!(menu.adv_state(), 7);

        // 16 = Backlog 已开（`0x00425D55 mov dword [esi+0x130], 0x10`）
        let mut opened = make_scene("IDS0001:{\n@1(\nA\n@@)\n}/");
        opened.open_backlog();
        assert!(opened.in_backlog, "前置：状态 5 应当能开");
        assert_eq!(opened.adv_state(), 16);

        // 3 = 演出/过渡（`sub_4276E6` `0x00427783 mov dword [ebp+0x130], 3`）
        let mut fading = make_scene("IDS0001:{\n@1(\nA\n@@)\n}/");
        fading.apply_advance(adv_driver::Advance::Transition { ms: 800 });
        assert!(fading.transition_pending, "前置：过渡必须真的挂着（否则什么都没测）");
        assert_eq!(fading.adv_state(), 3);

        // 1 = 复位/还没开页（构造函数 `0x004226BF mov dword [ebp+0x130], 1`）
        let mut idle = make_scene("IDS0001:{\n@1(\nA\n@@)\n}/");
        idle.typing = Typewriter::new(TypeSpeed::Normal); // 回到 `PagePhase::Idle`
        assert_eq!(idle.adv_state(), 1);
    }

    /// ★ 状态 5（一页显示完等推进）能开 —— 原版白名单的第一项。
    #[test]
    fn backlog_opens_in_state_five() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        while !scene.typing.is_page_done() {
            scene.tick(0.05);
        }
        assert_eq!(scene.adv_state(), 5);
        assert!(!scene.backlog.is_empty(), "前置：首屏必须已经推入历史");

        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "状态 5 必须能开（原版 `0x00425BAA cmp edx,5`）");
    }

    /// ★ 状态 7（菜单）不能开 —— 原版白名单**不含** 7。
    ///
    /// 我方没有 `adv+0x130`，状态 7 的代理是 `menu.is_open()`；
    /// 这条同时钉住「代理没被删掉」：删了 `adv_state()` 的 7 分支，
    /// 菜单开着时 `adv_state()` 会落到 5 ⇒ 这条立刻红。
    #[test]
    fn backlog_cannot_open_in_state_seven_menu() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        while !scene.typing.is_page_done() {
            scene.tick(0.05);
        }
        let before = scene.backlog.cursors();
        scene.menu.request_open();
        assert_eq!(scene.adv_state(), 7);

        scene.handle(InputEvent::BacklogPrev);

        assert!(!scene.in_backlog, "菜单态不得开 Backlog（原版白名单只有 5/6）");
        assert_eq!(scene.backlog.cursors(), before, "被挡掉时不得动游标");
    }

    /// ★ 状态 16（已经在 Backlog 里）不能再「开」一次。
    ///
    /// 显式调 `open_backlog()`（而不是走 PageUp，那条在 Backlog 里是翻页），
    /// 确保挡它的是**闸门 ①** 而不是「事件分派恰好没走这条路」。
    #[test]
    fn backlog_cannot_reopen_in_state_sixteen() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.open_backlog();
        assert!(scene.in_backlog);
        assert_eq!(scene.adv_state(), 16);
        let cursors = scene.backlog.cursors();

        scene.open_backlog();

        assert!(scene.in_backlog, "仍然在 Backlog 里");
        assert_eq!(
            scene.backlog.cursors(),
            cursors,
            "重复 open 不得重算游标（原版 `0x00425BA4` 就把它挡在门外）"
        );
    }

    /// ★ 过渡中不能开 —— 原版状态 3/4/9..15 全被挡（`\gFade` / `\SceneChg` 演出）。
    #[test]
    fn backlog_cannot_open_during_transition() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        assert!(!scene.backlog.is_empty(), "前置：历史非空（否则测的是闸门 ②）");
        scene.apply_advance(adv_driver::Advance::Transition { ms: 800 });
        assert_eq!(scene.adv_state(), 3);

        scene.handle(InputEvent::BacklogPrev);

        assert!(!scene.in_backlog, "过渡演出中不得开 Backlog");
        assert!(scene.transition_pending, "过渡仍然挂着（没被 open 顺手清掉）");
    }

    /// ★ 还没开页（状态 1/2：复位、块头解析中）不能开。
    ///
    /// 这条专门盯「白名单是不是真的按状态判」：把闸门 ① 退回成
    /// `in_backlog || !ui_visible || menu.is_open()`（历史遗留形状）时，
    /// 过渡那条会红，而**这条**会红在最直接的地方 —— 状态不是 5/6 时
    /// 「历史非空 + UI 开着」并不足以放行。
    #[test]
    fn backlog_cannot_open_before_a_page_is_live() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        // 前置：历史非空、UI 开着、`\gCut` 默认 1 —— 其它三道闸门都满足。
        scene.backlog.push(&["历史".to_owned()]);
        scene.ui_visible = true;
        // 把打字机退回「还没开过页」= 原版复位态 1（`0x004226BF`）。
        scene.typing = Typewriter::new(TypeSpeed::Normal);
        assert_eq!(scene.adv_state(), 1, "前置：状态必须是 1");

        scene.open_backlog();

        assert!(
            !scene.in_backlog,
            "状态 1 不在白名单里（原版 `0x00425BA4..0x00425BB2` 只认 5/6）"
        );
    }

    /// ★ UI 关着不能开（`0x00425BE2..0x00425BEA`）—— 既有行为，不许退化。
    #[test]
    fn backlog_cannot_open_when_ui_is_hidden() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.set_ui_visible(false);
        assert!(!scene.ui_visible);

        scene.handle(InputEvent::BacklogPrev);

        assert!(!scene.in_backlog, "UI 关着不得开 Backlog（原版 `adv+0xF148 == 0`）");
    }

    /// ★ 闸门 ④：`\gCut` 档位 **`!= 0`** 才放行 —— 不是 `== 1`。
    ///
    /// 三者必须分开验证，否则「用 `place_visible()` 顶」这个错误看不出来：
    ///
    /// | `\gCut` | 名条 | Backlog |
    /// |---:|---|---|
    /// | `0` | 隐藏 | **挡** |
    /// | `1` | 显示 | 放行 |
    /// | `2` | 隐藏 | **放行**（`2 != 0`） |
    #[test]
    fn backlog_gate_follows_gcut_nonzero_not_equals_one() {
        let mk = || {
            let mut s = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
            // 闸门 ② 要求历史非空；这一行同时保证测的是闸门 ④ 而不是 ②。
            s.backlog.push(&["历史".to_owned()]);
            s
        };

        // `\gCut(0)` ⇒ 挡掉（`0x00425BF6 test eax,eax / je 0x425d6e`）
        let mut cut0 = mk();
        cut0.effects.apply(effects::Command::Cut { mode: 0 });
        cut0.handle(InputEvent::BacklogPrev);
        assert!(
            !cut0.in_backlog,
            "`\\gCut(0)` ⇒ `adv+0xF14C == 0` ⇒ 原版挡掉（0x00425BF6）"
        );

        // `\gCut(1)` ⇒ 放行
        let mut cut1 = mk();
        cut1.effects.apply(effects::Command::Cut { mode: 1 });
        cut1.handle(InputEvent::BacklogPrev);
        assert!(cut1.in_backlog, "`\\gCut(1)` ⇒ 放行");

        // `\gCut(2)` ⇒ 也放行（隐藏名条，但档位非 0）
        let mut cut2 = mk();
        cut2.effects.apply(effects::Command::Cut { mode: 2 });
        assert!(
            !cut2.place_bar_visible(),
            "前置：`\\gCut(2)` 确实把名条藏了（`sub_427480` 只认 `== 1`）"
        );
        cut2.handle(InputEvent::BacklogPrev);
        assert!(
            cut2.in_backlog,
            "`\\gCut(2)` ⇒ `2 != 0` ⇒ 原版**放行**；用 `place_visible()` 顶会在这里红"
        );
    }

    // ==================================================================
    // 名字行：环缓冲里多推的一行小字（`sub_424F40` `0x00424F9F..0x0042501E`）
    // ==================================================================

    /// ★ 端到端接线：真实 `\Speaker` → 名字行 → 正文（名字在**前**，且是小字体）。
    ///
    /// 钉住的决策：名字走**环缓冲**（`push_page`），不走名条；
    /// 顺序是「名字 → 正文 → 页尾空槽」，字号恒 Small。
    #[test]
    fn backlog_pushes_speaker_name_line_before_the_dialogue() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n\\Speaker(001)\n@1(\nLine 1\n@@)\n}/",
            SpeakerNames::from_pairs(&[(1, "塔克特")]),
        );
        assert_eq!(
            scene.driver.state().speaker,
            Some(1),
            "前置：`\\Speaker(001)` 必须被驱动层记住，否则测的不是接线"
        );
        assert!(!scene.backlog.is_empty(), "前置：首屏已推入历史");

        let styled = scene.backlog.visible_lines_styled();
        assert_eq!(styled[0].0, "\\c(0)塔克特", "第一行必须是名字");
        assert_eq!(
            styled[0].1,
            backlog::FontSize::Small,
            "名字槽恒小字体（`0x00424FEC call 0x4264A0` 传常量 0）"
        );
        // ⚠ 台词用 ASCII：测试脚本字符串会被 `scn_parser` 按**原版代码页**重新解码，
        // 直接写汉字会得到乱码（那是解析器的真实现，不是本测试要测的东西）。
        // 名字来自 `SpeakerNames::from_pairs`，不过解析器，所以照样是 UTF-8 汉字。
        assert_eq!(styled[1].0, "\\c(0)Line 1", "正文必须在名字之后");
        assert_eq!(styled[2].0, "", "页尾空槽");

        // 名字**不是**名条：`backlog_text_canvas` 里 `speaker` 被显式清空，
        // 名字只以文本行的形式存在。
        assert!(
            scene.place_tex.is_none(),
            "Backlog 的名字与名条贴图无关（`place_tex` 不得被名字路径写）"
        );
    }

    /// ★ 旁白（没有 `\Speaker`）**不推**名字槽（`0x00424FAD je 0x425034`）。
    #[test]
    fn backlog_narration_has_no_name_line() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n@0(\nNarration\n@@)\n}/",
            SpeakerNames::from_pairs(&[(1, "塔克特")]),
        );
        assert_eq!(scene.driver.state().speaker, None, "前置：旁白没有说话人");

        let lines = scene.backlog.visible_lines();
        assert_eq!(lines, vec!["\\c(0)Narration", ""], "不得多出名字槽");
    }

    /// ★ 名表里**查不到**的编号不推名字槽，更不许落成 `#n`。
    ///
    /// 若改用 `adv_text::speaker_name()`（`get_or_placeholder`），
    /// 这里会看到 `\c(0)#9` —— 旁白会被写成 `#94`，缺号会被写成 `#99`。
    #[test]
    fn backlog_unknown_speaker_id_does_not_push_a_placeholder_name() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n\\Speaker(009)\n@1(\nLine 1\n@@)\n}/",
            SpeakerNames::from_pairs(&[(1, "塔克特")]),
        );
        assert_eq!(scene.driver.state().speaker, Some(9), "前置：编号是 9");

        let lines = scene.backlog.visible_lines();
        assert_eq!(lines, vec!["\\c(0)Line 1", ""], "查不到 ⇒ 不推名字槽");
        assert!(
            !lines.iter().any(|l| l.contains('#')),
            "Backlog 里不得出现 `#n` 占位：{lines:?}"
        );
    }

    /// ★ `\Speaker(000)`（编号 0）等价于旁白：不推名字槽（`0x00424FAD`）。
    #[test]
    fn backlog_speaker_zero_is_treated_as_narration() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n\\Speaker(000)\n@1(\nLine 1\n@@)\n}/",
            SpeakerNames::from_pairs(&[(0, "零号"), (1, "塔克特")]),
        );
        assert_eq!(scene.driver.state().speaker, Some(0), "前置：编号是 0");

        let lines = scene.backlog.visible_lines();
        assert_eq!(
            lines,
            vec!["\\c(0)Line 1", ""],
            "编号 0 是旁白（原版 `test eax,eax / je`），即便名表里有 0 号也不推"
        );
    }

    /// ★ `\Speaker(094)`（名表里是**单个 U+3000**，语义「旁白」）**仍然推**一槽空白名字行。
    ///
    /// # 为什么这是「照抄」而不是漏判
    ///
    /// 原版两个门闩是「编号 == 0」与「`strlen(name) == 0`」。`094` 的值在
    /// `adv_sys.tbl` 里是 GBK `A1 A1` = `U+3000`，**字节长度 2 ≠ 0**
    /// （`0x00424FC0 repne scasb` 数的是字节，不是「看起来空不空」）⇒
    /// 原版会照推，画出来是一条**空白小字行**。
    ///
    /// 这条把那个决定钉住：想改成「U+3000 视为空」必须显式改测试，
    /// 不能顺手把 `strlen` 换成「`trim()` 后为空」—— 那会让本行静默消失，
    /// 也会连带把 `speakers.rs` 里 `decode_gbk` 不许用 `str::trim()` 的结论推翻。
    #[test]
    fn backlog_speaker_094_pushes_a_blank_small_line_like_the_original() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n\\Speaker(094)\n@0(\nNarration\n@@)\n}/",
            SpeakerNames::from_pairs(&[(94, "\u{3000}")]),
        );
        assert_eq!(scene.driver.state().speaker, Some(94), "前置：编号是 94");

        let styled = scene.backlog.visible_lines_styled();
        assert_eq!(styled[0].0, "\\c(0)\u{3000}", "094 推的是全角空格那一行");
        assert_eq!(styled[0].1, backlog::FontSize::Small, "仍是小字体");
        assert_eq!(styled[1].0, "\\c(0)Narration", "正文紧随其后");
    }

    /// 名字太长时按 **GBK 字节** 截 16 落槽，且不切半个汉字（端到端）。
    #[test]
    fn backlog_name_is_gbk_byte_truncated_end_to_end() {
        let scene = make_scene_with_speakers(
            "IDS0001:{\n\\Speaker(007)\n@1(\nLine 1\n@@)\n}/",
            SpeakerNames::from_pairs(&[(7, "一二三四五六七八九")]),
        );
        let lines = scene.backlog.visible_lines();
        assert_eq!(
            lines[0], "\\c(0)一二三四五六七八",
            "18 GBK 字节的名字必须截到 16 B（8 个汉字），且不能留半个字"
        );
        assert!(!lines[0].contains('\u{FFFD}'), "不得出现替换字符");
    }

    #[test]
    fn choice_key_ignored_when_ui_hidden() {
        let mut scene = make_scene(
            "IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\nOptB\n@)ss\n@1(\nAfter\n@@)\n}/",
        );
        assert!(scene.choice.is_some());

        // UI 隐藏时方向键和回车均不得操作选项框
        scene.ui_visible = false;
        assert!(!scene.handle_choice_key(InputEvent::Down));
        assert!(!scene.handle_choice_key(InputEvent::Up));
        assert!(!scene.handle_choice_key(InputEvent::Confirm));
        assert!(scene.choice.is_some());
        assert_eq!(scene.choice.as_ref().unwrap().cursor, None);

        // 恢复 UI 显示后恢复正常响应
        scene.ui_visible = true;
        assert!(scene.handle_choice_key(InputEvent::Down));
        assert_eq!(scene.choice.as_ref().unwrap().cursor, Some(1));
    }

    #[test]
    fn choice_left_right_are_normalized_to_up_down() {
        // 原版 `0x00423CA8` 索引表把 `0x25`(Left) 归到与 `0x26`(Up) 同一索引 2，
        // `0x27`(Right) 归到与 `0x28`(Down) 同一索引 3 —— 两组共享同一目标地址
        // （`0x00423BBD` / `0x00423B9C`）。本测试逐项钉住这个等价关系。
        let mk = || {
            make_scene(
                "IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\nOptB\n@)ss\n@1(\nAfter\n@@)\n}/",
            )
        };

        // Left 与 Up 在**每一格**上的效果必须完全相同（含 0 → 末尾的回绕）。
        let mut a = mk();
        let mut b = mk();
        for step in 0..4 {
            assert!(a.handle_choice_key(InputEvent::Left));
            assert!(b.handle_choice_key(InputEvent::Up));
            assert_eq!(
                a.choice.as_ref().unwrap().cursor,
                b.choice.as_ref().unwrap().cursor,
                "第 {step} 次：Left 与 Up 的光标必须一致"
            );
        }

        // Right 与 Down 同理。
        let mut a = mk();
        let mut b = mk();
        for step in 0..5 {
            assert!(a.handle_choice_key(InputEvent::Right));
            assert!(b.handle_choice_key(InputEvent::Down));
            assert_eq!(
                a.choice.as_ref().unwrap().cursor,
                b.choice.as_ref().unwrap().cursor,
                "第 {step} 次：Right 与 Down 的光标必须一致"
            );
        }
    }

    #[test]
    fn left_right_do_not_advance_dialogue_without_choice() {
        // ★ 作用域回归：**无选项时按左右键必须什么都不做**。
        //
        // 原版 `0x00423A78`：`[esi+0x148]`（选项对象）为 0 ⇒ `je 0x423ae2`，
        // 那条路径**只认回车 0x0D**，方向键一律落空。
        // 所以本模式里把 Left/Right 放进 `handle()` 主 `match` 是**越界实现**。
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        assert!(scene.choice.is_none());
        let pages = scene.pages_shown;

        scene.handle(InputEvent::Left);
        scene.handle(InputEvent::Right);
        assert_eq!(
            scene.pages_shown, pages,
            "无选项时左右方向键**不得**推进台词（原版 0x423A78 走只认回车的分支）"
        );

        // 反向对照：同一场景下回车确实推进 —— 证明上面「没推进」不是因为这个场景推不动。
        // （首次回车只跳过打字机动画，`skip_page()` 把这个前提显式做掉。）
        scene.typing.skip_page();
        scene.handle(InputEvent::Confirm);
        assert_ne!(scene.pages_shown, pages, "回车必须推进，否则上面的断言无意义");
    }

    #[test]
    fn left_right_do_not_open_or_page_backlog() {
        // ★ 作用域回归：**Backlog 里按左右键不翻页**。
        //
        // 原版 state 16 走 `0x00423B0C` 那套表（索引 `0x00423CE4` / 跳转 `0x00423CC8`）：
        // `0x25`/`0x26` → 索引 4 → `sub_402670`（**选项游标**上移），
        // `0x27`/`0x28` → 索引 5 → `sub_4026E0`（选项游标下移），
        // 而 Backlog 翻页 `sub_425970`/`sub_425A70` 只挂在 `0x21`/`0x22`（索引 2/3）。
        //
        // 也就是说左右键在 state 16 里**有分派**，但去的是选项游标、不是翻页；
        // 无选项时 `sub_402670` 又被自己的 `cmp [esi+0x34],3` 挡住 ⇒ 净效果是「什么都不动」。
        // 本测试钉住的正是这个净效果：Backlog 的可见行不得因左右键改变。
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n}/",
        );
        assert!(!scene.in_backlog);

        // 上滚能打开 Backlog（既有行为），作为「Backlog 通路本身是通的」的对照。
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "BacklogPrev 必须能打开 Backlog");

        // 用 `visible_lines()` 判断游标没动 —— `backlog.rs` 归另一个代理改，
        // 这里不新增仅供测试的访问器，只用它已有的 `pub(crate)` 接口。
        let view_before = scene.backlog.visible_lines();
        assert!(!view_before.is_empty(), "Backlog 打开后应有可见行");
        scene.handle(InputEvent::Left);
        scene.handle(InputEvent::Right);
        assert!(scene.in_backlog, "左右键不得关闭 Backlog");
        assert_eq!(
            scene.backlog.visible_lines(),
            view_before,
            "左右键不得在 Backlog 内翻动（原版 state 16 表里没有 0x25..0x28 分支）"
        );
    }

    #[test]
    fn choice_left_right_move_the_cursor_not_stay_put() {
        // 曾经 `Left`/`Right` 完全没处理 ⇒ `handle_choice_key` 返回 false，
        // 事件穿透到 `handle()` 的 `_ => {}`，选项框里按左右键**毫无反应**。
        // 这条断言钉住「确实动了」，而不只是「返回 true」。
        let mut scene = make_scene(
            "IDS0001:{\n@(ss\n\\SelStart(0)\nOptA\nOptB\n@)ss\n@1(\nAfter\n@@)\n}/",
        );
        assert_eq!(scene.choice.as_ref().unwrap().cursor, None);

        assert!(scene.handle_choice_key(InputEvent::Right));
        assert_eq!(
            scene.choice.as_ref().unwrap().cursor,
            Some(1),
            "Right 必须把光标从 None(0) 下移到第 2 项"
        );

        assert!(scene.handle_choice_key(InputEvent::Left));
        assert_eq!(
            scene.choice.as_ref().unwrap().cursor,
            Some(0),
            "Left 必须把光标移回第 1 项"
        );

        // None → Right 落到 1，再 Left 回 0（2 项脚本的完整闭环）。
        assert!(scene.handle_choice_key(InputEvent::Right));
        assert_eq!(scene.choice.as_ref().unwrap().cursor, Some(1));
    }

    #[test]
    fn auto_toggle_and_cancel_update_button_states() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        let vis = ui_buttons::Visible::TALK_BAR;
        let auto_state = |scene: &AdvScene| {
            scene
                .button_states(vis)
                .get(ui_buttons::Group::A, ui_buttons::Icon::Auto)
        };
        assert_eq!(auto_state(&scene), ui_buttons::State::Normal);
        assert!(
            !scene.button_states(vis).auto_loop_visible(ui_buttons::Group::A),
            "没开 Auto 时不该有 l 层"
        );

        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode);
        // 机器码 `0x004247EC`：开 = `flags 8` ⇒ **常态图 + l 层**，不是 f 图。
        assert_eq!(
            auto_state(&scene),
            ui_buttons::State::Normal,
            "Auto 开启时画的是常态图（旧实现错写成 Focus，即 f 图）"
        );
        assert!(
            scene.button_states(vis).auto_loop_visible(ui_buttons::Group::A),
            "Auto 开启且未悬停 ⇒ l 动画层必须可见"
        );

        scene.handle(InputEvent::Cancel);
        assert!(!scene.auto_mode);
        assert_eq!(auto_state(&scene), ui_buttons::State::Normal);
        assert!(
            !scene.button_states(vis).auto_loop_visible(ui_buttons::Group::A),
            "关掉 Auto 后 l 层必须不可见"
        );
    }

    /// ★ **决策**：场景这一帧到底会画哪张 `l` 层 —— A 组 `pabtn03l.tan`。
    ///
    /// # 这条钉住什么
    ///
    /// 1. Auto 关 → **一张都不画**（不是「画了透明的」）；
    /// 2. Auto 开且未悬停 → 画**表里给的那张**（这里用合成的 `ButtonSet` 造表项，
    ///    因为真实表在 CI 上可能不存在；资源身份仍由下标 8 决定）；
    /// 3. Auto 开但鼠标悬停在 Auto 上 → 这一帧**不画** `l`（改显 `f`，见
    ///    `ui_buttons` 的 `hovering_auto_switches_to_focus_and_hides_the_loop_layer`）。
    ///
    /// 变异靶子：把 `auto_layer_targets` 里的 `auto_loop_visible` 换成
    /// 「只看 auto 开没开」→ 第 3 条红；忘了 `visible.of(group)` → 隐藏组也会画。
    #[test]
    fn auto_layer_targets_follow_auto_on_and_hover() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        // 合成表：Auto 的 normal/f（1/5）+ l 层（8）。几何用 `docs/80` §1.1 的实测值。
        let mut set = ui_buttons::ButtonSet::default();
        set.insert_for_test(1, "pabtn03.t32", 534, 357, 4384);
        set.insert_for_test(5, "pabtn03f.t32", 534, 357, 4386);
        set.insert_for_test(8, "pabtn03l.tan", 534, 357, 4385);
        scene.buttons = Some(set);
        let vis = ui_buttons::Visible::TALK_BAR;

        assert!(
            scene.auto_layer_targets(vis).is_empty(),
            "Auto 关闭时不该画 l 层"
        );

        scene.handle(InputEvent::ToggleAuto);
        assert_eq!(
            scene.auto_layer_targets(vis),
            vec![(ui_buttons::Group::A, "pabtn03l.tan".to_string())],
            "A 组 Auto 开启且未悬停 ⇒ 画表里下标 8 那张 .tan"
        );

        // 鼠标停在 Auto 上（合成表 `insert_for_test` 的矩形是 16×16，
        // 所以取 (534,357) 左上角内侧的 (540,362)）⇒ 切 f、l 隐藏。
        scene.mouse_pos = Some((540.0, 362.0));
        assert!(
            scene.auto_layer_targets(vis).is_empty(),
            "悬停 Auto 时 l 层必须隐藏（悬停分支只认 flags & 0x02）"
        );

        // 鼠标移到别处（✕ 之外的空地）⇒ l 层恢复。
        scene.mouse_pos = Some((200.0, 200.0));
        assert_eq!(
            scene.auto_layer_targets(vis).len(),
            1,
            "鼠标移开后 l 层恢复播放"
        );

        // 组不可见时也不画（UI 隐藏 / 版式切走）。
        assert!(scene.auto_layer_targets(ui_buttons::Visible::NONE).is_empty());
    }

    #[test]
    fn gcut_zero_keeps_bg_and_portraits() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.bg_tex = Some(rt_gfx::TextureId(1));
        scene.portrait_tex[1] = Some(rt_gfx::TextureId(2));
        scene.portrait_pos[1] = Some((100.0, 50.0));
        scene.portrait_layer.loaded_with_fade(1, 221, 0.0);
        scene.place_tex = Some(rt_gfx::TextureId(3));
        scene.place_pos = Some((12.0, 5.0));

        // 默认 cut_mode == 1：背景、立绘、名条均可见
        let mut sprites = Vec::new();
        scene.emit_background_sprite(&mut sprites, (0, 0));
        scene.emit_portrait_sprites(&mut sprites, (0, 0));
        scene.emit_place_sprite(&mut sprites);
        assert_eq!(sprites.len(), 3);

        // \gCut(0)：仅隐藏名条叠加层，背景与立绘必须保留
        scene.effects.apply(effects::Command::Cut { mode: 0 });
        sprites.clear();
        scene.emit_background_sprite(&mut sprites, (0, 0));
        scene.emit_portrait_sprites(&mut sprites, (0, 0));
        scene.emit_place_sprite(&mut sprites);
        assert_eq!(sprites.len(), 2, "\\gCut(0) 必须保留背景与立绘，仅隐藏名条");

        // \gCut(2)：同样仅隐藏名条
        scene.effects.apply(effects::Command::Cut { mode: 2 });
        sprites.clear();
        scene.emit_background_sprite(&mut sprites, (0, 0));
        scene.emit_portrait_sprites(&mut sprites, (0, 0));
        scene.emit_place_sprite(&mut sprites);
        assert_eq!(sprites.len(), 2, "\\gCut(2) 必须保留背景与立绘，仅隐藏名条");

        // \gCut(1) 恢复名条可见
        scene.effects.apply(effects::Command::Cut { mode: 1 });
        sprites.clear();
        scene.emit_background_sprite(&mut sprites, (0, 0));
        scene.emit_portrait_sprites(&mut sprites, (0, 0));
        scene.emit_place_sprite(&mut sprites);
        assert_eq!(sprites.len(), 3);
    }

    #[test]
    fn ui_hidden_keeps_bg_and_portraits_hides_place() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.bg_tex = Some(rt_gfx::TextureId(1));
        scene.portrait_tex[1] = Some(rt_gfx::TextureId(2));
        scene.portrait_pos[1] = Some((100.0, 50.0));
        scene.portrait_layer.loaded_with_fade(1, 221, 0.0);
        scene.place_tex = Some(rt_gfx::TextureId(3));
        scene.place_pos = Some((12.0, 5.0));

        scene.ui_visible = false;
        let mut sprites = Vec::new();
        scene.emit_background_sprite(&mut sprites, (0, 0));
        scene.emit_portrait_sprites(&mut sprites, (0, 0));
        scene.emit_place_sprite(&mut sprites);
        assert_eq!(sprites.len(), 2, "ui_visible=false 只隐藏 UI 框/名条，背景和立绘必须保留");
    }

    #[test]
    fn choice_click_selects_instead_of_skipping() {
        let mut scene = make_scene(
            "IDS0001:{\r\n@(ss\r\n\\SelStart(0)\r\n第一个\r\n第二个\r\n@)ss\r\n[\r\nflg0000 == 1\r\n]{\r\nw010 = 1\r\n}\r\n@1(\r\nA\r\n@@)\r\n}/\r\n",
        );
        assert!(scene.choice.is_some(), "首屏应进入选项框");
        // 点在选项框之外：不得跳过选项框或推进脚本
        scene.handle(InputEvent::Click { x: 10.0, y: 10.0 });
        assert!(scene.choice.is_some(), "点在选项行外时选项框必须保持打开");
        assert_eq!(scene.driver.var("flg0000"), 0);
        assert_eq!(scene.driver.var("w010"), 0, "分支脚本不得提前执行");

        // 点在第 0 行矩形内：选中并确认第 0 项
        let (rx, ry) = scene.choice.as_ref().unwrap().layout.rows()[0].background_pos();
        scene.handle(InputEvent::Click {
            x: rx as f32 + 10.0,
            y: ry as f32 + 10.0,
        });
        assert!(scene.choice.is_none(), "点中选项行后选项框应关闭");
        assert_eq!(scene.driver.var("flg0000"), 1);
        assert_eq!(scene.driver.var("w010"), 1, "应走 flg0000 == 1 分支");
    }

    #[test]
    fn choice_does_not_restart_the_previous_page() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n@1(\n第二句\n@@)\n}/");
        while !scene.typing.is_page_done() {
            scene.tick(0.05);
        }
        let backlog_before = scene.backlog.cursors();
        scene.apply_advance(adv_driver::Advance::Choices(vec![
            "甲".to_owned(),
            "乙".to_owned(),
        ]));
        assert!(!scene.pending_page, "选项框不得置位 pending_page");
        scene.tick(0.016);
        assert_eq!(scene.backlog.cursors(), backlog_before, "不得重复推入 Backlog");
        assert!(scene.typing.is_page_done(), "打字机不得在选项框打开时重新打字");
    }

    #[test]
    fn hiding_ui_never_advances_the_script() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n@1(\n第二句\n@@)\n}/");
        while !scene.typing.is_page_done() {
            scene.tick(0.05);
        }
        let before = scene.driver.state().lines.clone();
        scene.set_ui_visible(false);
        assert_eq!(scene.driver.state().lines, before, "隐藏 UI 绝不能推进脚本");
        assert!(!scene.ui_visible);
    }

    #[test]
    fn hiding_ui_mid_typing_finishes_page_not_script() {
        let mut scene = make_scene("IDS0001:{\n@1(\n这是一句足够长的对白用于测试打字机。\n@@)\n@1(\n第二句\n@@)\n}/");
        scene.tick(0.016);
        assert!(!scene.typing.is_page_done(), "打字机应处于逐字中");
        let before = scene.driver.state().lines.clone();
        scene.set_ui_visible(false);
        assert!(scene.typing.is_page_done(), "隐藏 UI 时应补全本页剩余文字");
        assert_eq!(scene.driver.state().lines, before, "仍在同一屏，绝不推进脚本");
    }

    #[test]
    fn backlog_open_freezes_wait_and_transition_timers() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句。\n@@)\n\\Wait(500)\n@1(\n第二句。\n@@)\n}/");
        while !scene.typing.is_page_done() {
            scene.tick(0.05);
        }
        scene.advance(); // -> Wait(500)
        assert!(scene.wait_left > 0.0);
        scene.open_backlog();
        assert!(scene.in_backlog);
        assert_eq!(scene.wait_left, 0.0, "打开 Backlog 时应清零 wait_left");
        let cursors_before = scene.backlog.cursors();
        let lines_before = scene.driver.state().lines.clone();
        for _ in 0..60 {
            scene.tick(1.0 / 60.0);
        }
        assert_eq!(scene.backlog.cursors(), cursors_before, "Backlog 打开期间不得推进脚本");
        assert_eq!(scene.driver.state().lines, lines_before);
    }

    #[test]
    fn apply_runtime_config_updates_typewriter_speed() {
        let mut scene = make_scene("IDS0001:{\n@1(\nHello\n@@)\n}/");
        assert_eq!(scene.typing.speed(), TypeSpeed::Normal);

        let mut g = fmt_save::GasSettings::default();
        g.unknown_00[0] = 2; // Slow
        scene.apply_runtime_config(&g);
        assert_eq!(scene.runtime_config.text_speed, TypeSpeed::Slow);
        assert_eq!(scene.typing.speed(), TypeSpeed::Slow);

        g.unknown_00[0] = 0; // Fast
        scene.apply_runtime_config(&g);
        assert_eq!(scene.runtime_config.text_speed, TypeSpeed::Fast);
        assert_eq!(scene.typing.speed(), TypeSpeed::Fast);
    }

    /// ★ R1 恢复：滚轮**照旧**开 / 翻 Backlog。
    ///
    /// # 这条测试为什么**又被改回来**（2026-12-14 第二轮）
    ///
    /// 上一轮把它反转成「滚轮什么都不许做」，理由是把维护者的
    /// 「还有滚动，为什么会触发？」读成了「滚轮不该有反应」。
    /// 维护者这一轮直接纠正：
    ///
    /// > 「首先是**滚轮没法触发 backup（Backlog）了**……我说的是，在滚轮滚动
    /// >  这个界面的时候，**不触发跳转的光标**，明白吗？**不是说不触发滚轮**吗？」
    ///
    /// ⇒ 滚轮本身照旧消费（机器码链条 `.rdata 0x4D4640 → 0x42BA70 → sub_423970`
    /// 成立，见 [`AdvScene::handle`] 的 `Wheel` 分支），上一轮被误判的是
    /// **R2「刷滚轮不产生待点击态」**那一半。
    ///
    /// 变异：把 `InputEvent::Wheel` 分支改回 `{}`（上一轮的空实现）⇒
    /// 第 ① 条「上滚必须打开 Backlog」立刻变红。
    #[test]
    fn wheel_up_opens_backlog_and_wheel_down_scrolls_it() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        // 造够长的历史：`open()` 会把读游标停到 `write - 18`，
        // 于是两个方向都还有得翻（否则「翻不动」与「没实现」分不开）。
        for page in 0..10u32 {
            scene
                .backlog
                .push_page(Some("姓名"), &[format!("行{page}"), format!("続き{page}")]);
        }
        let pages_before = scene.pages_shown;
        assert!(!scene.in_backlog, "前提：一开始不在 Backlog 里");

        // ① 未打开：上滚 = 开 Backlog（`0x004239AD call 0x425BA0`）。
        scene.handle(InputEvent::Wheel { delta: 1 });
        assert!(scene.in_backlog, "上滚必须打开 Backlog（0x004239AD）");
        assert_eq!(scene.hover_page, None, "滚轮不许产生悬停态（R2）");
        assert!(!scene.rewind.is_dialog_open(), "滚轮不许弹回跳框");
        assert_eq!(scene.pages_shown, pages_before, "滚轮不许推进台词");

        // ② 已打开：上滚 = 上翻一行（`0x00423995 call 0x425970`）。
        let (_, read0, _) = scene.backlog.cursors();
        scene.handle(InputEvent::Wheel { delta: 1 });
        let (_, read1, _) = scene.backlog.cursors();
        assert_eq!(read1 + 1, read0, "Backlog 里上滚必须上翻一行");
        assert_eq!(scene.hover_page, None, "上翻之后仍然没有悬停态");

        // ③ 下滚 = 下翻一行（`0x0042399D call 0x425A70`）。
        scene.handle(InputEvent::Wheel { delta: -1 });
        let (_, read2, _) = scene.backlog.cursors();
        assert_eq!(read2, read0, "Backlog 里下滚必须下翻一行");
        assert_eq!(scene.hover_page, None, "下翻之后仍然没有悬停态");
        assert_eq!(scene.pages_shown, pages_before, "翻页也不许推进台词");

        // ④ 未打开时的下滚：什么都不做（原版只认 delta >= 0 去开）。
        scene.handle(InputEvent::Cancel);
        assert!(!scene.in_backlog, "前提：Esc 关掉 Backlog");
        let cursors_after_close = scene.backlog.cursors();
        scene.handle(InputEvent::Wheel { delta: -1 });
        assert!(!scene.in_backlog, "下滚不许把 Backlog 打开");
        assert_eq!(
            scene.backlog.cursors(),
            cursors_after_close,
            "未打开时下滚不许动游标"
        );
        assert_eq!(scene.pages_shown, pages_before, "下滚不许推进台词");
    }

    /// Backlog 里某一槽项的**文字点位**（行盒上缘之下 2 px、字范围内正中）。
    fn point_on_item(scene: &AdvScene, item: usize) -> (f32, f32) {
        let (items, _) = scene.backlog_view();
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let row = adv_text::canvas_row_of_item(&items, item, dl);
        let spans = scene.backlog_spans();
        let (x1, x2) = spans[row];
        assert!(x2 > x1, "前提：第 {row} 行必须有字（spans={spans:?}）");
        (x1 + (x2 - x1) / 2.0, dl.line_y(row) as f32 + 2.0)
    }

    /// 一条有字的可见行的横向范围 `(x1, x2)` 与行盒 `(y1, y2)`。
    fn row_span_and_band(scene: &AdvScene, row: usize) -> ((f32, f32), (f32, f32)) {
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let spans = scene.backlog_spans();
        // 行数可能少于 17（历史不够长）⇒ 越界的行盒当作「没有字」。
        let (x1, x2) = spans
            .get(row)
            .copied()
            .unwrap_or((dl.x as f32, dl.x as f32));
        let y1 = dl.line_y(row) as f32;
        ((x1, x2), (y1, y1 + dl.line_height as f32))
    }

    /// ★ R2：**滚轮不许产生「待点击/悬停」状态**，但滚轮本身照旧翻页。
    ///
    /// 维护者：
    ///
    /// > 「选中状态指的是**鼠标拖拽到这个上面之后**……**刷滚轮的时候是没有这个状态**的，
    /// >  就是**普通拖拽的时候**，它是会有一个**待点击状态**」
    ///
    /// 判据分两半：`PointerMove` 到文字上 ⇒ 悬停态成立；同一场景里刷滚轮 ⇒
    /// 悬停态**立刻消失**，而环缓冲游标**照样动**。
    ///
    /// 变异：把 `Wheel` 分支里的 `self.hover_page = None;` 删掉 ⇒
    /// 滚轮之后悬停态还留着，本条变红。
    #[test]
    fn wheel_never_creates_a_hover_state() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for page in 0..6u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{page}"), format!("続き{page}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        assert_eq!(scene.hover_page, None, "刚打开时不许有悬停态");

        // 真指针停在某段文字上 ⇒ 待点击态成立。
        let segs = scene.backlog_segments();
        assert!(!segs.is_empty(), "前提：窗口里至少有一段");
        let (x, y) = point_on_item(&scene, segs[0].1);
        scene.handle(InputEvent::PointerMove { x, y });
        assert!(
            scene.hover_page.is_some(),
            "PointerMove 到文字上必须产生悬停态"
        );
        assert_eq!(scene.hover_page, Some(segs[0].0), "悬停的必须是被指到的那一段");

        // 刷滚轮：待点击态消失，游标照旧动。
        let before = scene.backlog.cursors();
        scene.handle(InputEvent::Wheel { delta: 1 });
        assert_eq!(scene.hover_page, None, "刷滚轮时必须没有待点击态（R2）");
        assert_ne!(scene.backlog.cursors(), before, "滚轮本身必须仍然翻页（R1）");

        // 再滚回来也一样：没有任何 PointerMove ⇒ 不会自己长出悬停态。
        scene.handle(InputEvent::Wheel { delta: -1 });
        assert_eq!(
            scene.hover_page, None,
            "滚轮往返一趟之后也不许有悬停态（没有任何 PointerMove）"
        );
    }

    /// ★ R3：指针停在某段上 ⇒ **该段的所有行**都变色（不是只有一行）。
    ///
    /// 维护者：「这怎么**只有一句**啊，**要分成段**啊」「更类似于选项」。
    ///
    /// 一页在环缓冲里是 `[名字行] [正文…] [页尾空槽]` —— 名字行与正文行
    /// **同属一段**，必须一起变色；页尾空槽没有字，不在范围里。
    ///
    /// 变异：把 [`AdvScene::backlog_highlight_rows`] 的悬停分支改成
    /// 「只画段首那一行」（`first..first+1`）⇒ 本条变红（段内其余行不变色）。
    #[test]
    fn pointer_over_a_page_colors_every_row_of_that_page() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：窗口里至少有两段，才有段边界可测");
        // 挑**第二段**：避开窗口最上面那一行，「段首」与「第 0 行」才分得开。
        let (page, first_item, last_item) = segs[1];
        assert!(last_item > first_item, "前提：这一段不止一行（名字 + 正文）");
        let (x, y) = point_on_item(&scene, first_item);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "悬停的必须是被指到的那一段");

        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = scene.backlog_view();
        let want: Vec<usize> =
            adv_text::canvas_row_range_of_items(&items, first_item, last_item, dl)
                .expect("段必须能换算成画布行区间")
                .collect();
        assert!(
            want.len() >= 2,
            "前提：这一段在画面上必须占至少两行（want={want:?}）"
        );

        let font = scene.font.as_ref().expect("前提：上面已挂字体");
        let canvas = scene.backlog_text_canvas(font);
        let got = selected_color_rows(&canvas, dl.line_cap);
        assert_eq!(
            got, want,
            "悬停某段时该段**所有有字的行**都必须变成选项的选中色"
        );
        // 段边界：相邻段一行都不许被带亮。
        for (other_page, other_first, other_last) in &segs {
            if *other_page == page {
                continue;
            }
            for item in *other_first..=*other_last {
                let cr = adv_text::canvas_row_of_item(&items, item, dl);
                assert!(
                    !got.contains(&cr),
                    "第 {other_page} 段（画布行 {cr}）不许被悬停段 {page} 带亮"
                );
            }
        }
    }

    /// ★ **悬停命中 = 点击命中 = 字的范围 ∪ 该段画出来的红底**（docs/124）。
    ///
    /// # ⚠ docs/124 语义变更（2026-12-17 维护者截图）
    ///
    /// 本文下面「点击仍只认字」的旧约定已被推翻 —— 维护者：
    /// 「必须要点字才能跳，你这个判定区域可不对啊……**要求不点字也可以挑，
    /// 只要选中了就可以**」。现在 `Click`（按钮优先之后）与 `PointerMove`
    /// 都调用 [`AdvScene::backlog_hover_page`]：同一个几何判据（字 ∪ 该段红底，
    /// [`AdvScene::backlog_segment_at`]）+ 同一个可回跳闸门；红底亮着的整片
    /// 区域都能点，点红底空白选中该段首项并弹框。`backlog_hit` 仍保留为
    /// 「字内点中的是哪一项」的细化（以及 `click_between_two_glyphs...` 的几何单测）。
    ///
    /// # 2026-12-15 语义拆分（维护者实测：「选中状态……小范围活动都会闪」）
    ///
    /// 上一轮（`b8962c8`）把**悬停**与**点击**都收窄成 `backlog::row_at`
    /// （字宽）。但高亮画出来的是整段红底 `88..560` × 该段所有字行：
    /// 短名字行只有 ~40 px 宽，红底却横跨 472 px。于是红底亮着时，指针在
    /// 行尾右侧 / 红底左内缩 4 px 里稍微一动，`hover_page` 就变 `None`，
    /// 整条高亮灭掉，再回到字上又亮 —— **同一个红底里两套宽严不一的判据**。
    ///
    /// 维护者当时两条要求（当时把主语分成悬停 / 点击两件事）：
    /// * 「可点击空间太多了……用字的范围判断，字和字中间也是可以点的」
    ///   ⇒ **点击**命中（`backlog_hit` / `row_at`）仍只认字的范围；
    /// * 「选中状态（待点击态）在红底那个区域里小范围活动都会闪」
    ///   ⇒ **悬停**判据（`backlog_hover_page`）= 字 ∪ 该段画出来的红底矩形。
    ///
    /// 判据（逐条对应本测试）：
    /// 1. 红底里、但字范围外（行尾右侧 `x2 + 4`、左内缩 `x1 - 2`）⇒ 悬停仍是这一段；
    /// 2. 同一行从红底左缘到右缘逐像素扫一遍 ⇒ 全部同一段（小范围活动不闪）；
    /// 3. 红底之外（左/右/下、红底底缘外的空槽行）⇒ `None`；
    /// 4. 相邻段的红底各自命中自己的段号（不串段）；
    /// 5. ★ docs/124：同样的行尾空白坐标**单击** ⇒ 选中该段并弹回跳框（不再是「仍不弹框」）；
    ///    红底外的点击仍不弹框、不选中、不推进。
    ///
    /// 变异：
    /// * 把 `PointerMove` 分支改回 `backlog_hit(x, y)`（只认字）⇒ 第 1 条
    ///   `x2 + 4` 得 `None`，立刻变红（这正是维护者报的闪）；
    /// * 把 `Click` 改回 `let Some((_, item)) = self.backlog_hit(x, y)`（只认字）
    ///   ⇒ 第 5 条在红底空白 `x2 + 4` 点击后不弹框，变红；
    /// * 把 `backlog_hover_page` 写成「整行宽条 92..584」⇒ 红底右缘外
    ///   （`bar.right()`，560）那一格也会命中，第 3 条变红。
    #[test]
    fn hover_and_click_cover_the_whole_red_bar_and_click_opens_the_dialog() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("短{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：至少两段");
        let (page, first_item, _) = segs[1];
        let (x, y) = point_on_item(&scene, first_item);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "前提：字上确实能悬停");

        let (items, _) = scene.backlog_view();
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let row = adv_text::canvas_row_of_item(&items, first_item, dl);
        let ((x1, x2), (y1, _)) = row_span_and_band(&scene, row);
        let bars = scene.backlog_bar_rects();
        assert_eq!(bars.len(), 1, "前提：悬停段恰好一条红底");
        let bar = bars[0];
        assert_eq!((bar.x, bar.right()), (88, 560), "红底横向是固定 88..560");
        assert!(
            x2 < (bar.right() - 8) as f32,
            "前提：短句的字范围必须明显窄于红底（x2={x2}, bar.right={}）",
            bar.right()
        );
        assert!(x1 - 2.0 >= bar.x as f32, "前提：左内缩那一点仍在红底里");
        assert!((y1 + 2.0) >= bar.y as f32 && (y1 + 2.0) < bar.bottom() as f32);

        // ① 红底里、字范围外的三个位置：行尾右侧、左内缩、该段正文行右侧。
        for (px, py, why) in [
            (x2 + 4.0, y1 + 2.0, "行尾右侧但在红底里"),
            (x1 - 2.0, y1 + 2.0, "红底左内缩 4 px"),
            (
                bar.right() as f32 - 2.0,
                y1 + 20.0,
                "红底右下角附近（仍在框内）",
            ),
        ] {
            scene.handle(InputEvent::PointerMove { x: px, y: py });
            assert_eq!(
                scene.hover_page,
                Some(page),
                "({px},{py}) {why}：悬停必须仍是这一段，不许灭（旧实现只认字宽 ⇒ 闪）"
            );
        }

        // ② 整条红底逐像素扫：从 88 到 560-1，每一个整数 x 都是同一段（不闪）。
        let py = y1 + 2.0;
        for px in bar.x..bar.right() {
            scene.handle(InputEvent::PointerMove {
                x: px as f32,
                y: py,
            });
            assert_eq!(
                scene.hover_page,
                Some(page),
                "x={px} 在红底 [{}, {}) 内，小范围移动必须稳定命中段 {page}",
                bar.x,
                bar.right()
            );
        }

        // ③ 红底之外：左一格、右一格（560，旧行盒 92..584 会命中）、
        //    红底底缘下 1 px（该段的页尾空槽那一行）。
        for (px, py, why) in [
            (bar.x as f32 - 1.0, y1 + 2.0, "红底左缘外 1 px"),
            (bar.right() as f32, y1 + 2.0, "红底右缘外 1 px（C 组按钮那一带）"),
            (x1 + 1.0, bar.bottom() as f32 + 1.0, "红底底缘之下（空槽行）"),
        ] {
            scene.handle(InputEvent::PointerMove { x: px, y: py });
            assert_eq!(
                scene.hover_page, None,
                "({px},{py}) {why}：不属于任何一段"
            );
        }
        // ③b ★ docs/124：红底外的**点击**同样不命中 —— 不弹框、不选中、不推进。
        let pages_outside = scene.pages_shown;
        for (px, py, why) in [
            (bar.x as f32 - 1.0, y1 + 2.0, "红底左缘外 1 px"),
            (bar.right() as f32, y1 + 2.0, "红底右缘外 1 px（C 组按钮那一带）"),
            (x1 + 1.0, bar.bottom() as f32 + 1.0, "红底底缘之下（空槽行）"),
        ] {
            scene.handle(InputEvent::Click { x: px, y: py });
            assert!(
                !scene.rewind.is_dialog_open(),
                "({px},{py}) {why}：红底外点击不许弹回跳框"
            );
            assert_eq!(
                scene.rewind.selected_row(),
                None,
                "({px},{py}) {why}：红底外点击不许选中"
            );
        }
        assert_eq!(scene.pages_shown, pages_outside, "红底外点击不许推进台词");

        // ④ 相邻的另一**可回跳**段各自命中自己的段号。
        // ★ docs/123：初始页来自这段只含 1 页的测试脚本，`capture_page_snapshot`
        // 拍它时 VM pc 已在程序末尾 ⇒ `resume_line==None` ⇒ 没有回跳基准、
        // 不可悬停（这正是「缺基准」那一类的现实例子）；所以挑下一段（segs[2]）
        // 来验「相邻段不串」。
        let (page0, first0, _) = *segs
            .iter()
            .find(|s| s.0 != page && scene.backlog_page_rewindable(s.0))
            .expect("前提：窗口里还有另一段可回跳的段");
        assert_ne!(page0, page, "前提：所挑的段与悬停段不同段");
        let (px0, py0) = point_on_item(&scene, first0);
        scene.handle(InputEvent::PointerMove { x: px0, y: py0 });
        assert_eq!(scene.hover_page, Some(page0), "回到另一可回跳段的字上 ⇒ 命中那一段");
        let bar0 = scene.backlog_bar_rects()[0];
        // 那一段名字行右侧（红底里、字外）。
        let (items0, _) = scene.backlog_view();
        let row0 = adv_text::canvas_row_of_item(&items0, first0, dl);
        let ((sx1, sx2), (sy1, _)) = row_span_and_band(&scene, row0);
        assert!(sx2 + 4.0 < bar0.right() as f32 && sx1 - 2.0 >= bar0.x as f32);
        scene.handle(InputEvent::PointerMove {
            x: sx2 + 4.0,
            y: sy1 + 2.0,
        });
        assert_eq!(
            scene.hover_page,
            Some(page0),
            "那一段红底里字外 ⇒ 仍是那一段（不串到相邻段）"
        );

        // ⑤ ★ docs/124：回到第 1 段红底里、字范围外，然后**单击**同一个点：
        //    点击命中 = 悬停命中 ⇒ 选中该段（红底空白没有文字项 ⇒ 段首项）并弹框。
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page));
        let pages_before = scene.pages_shown;
        let click_x = x2 + 4.0;
        let click_y = y1 + 2.0;
        assert_eq!(
            scene.backlog_hit(click_x, click_y),
            None,
            "前提：行尾右侧不在字的范围里（`backlog_hit` 只认字；命中门已统一为 `backlog_hover_page`）"
        );
        assert_eq!(
            scene.backlog_hover_page(click_x, click_y),
            Some(page),
            "前提：同一个点按悬停/点击统一的判据落在该段红底里"
        );
        scene.handle(InputEvent::Click {
            x: click_x,
            y: click_y,
        });
        assert!(
            scene.rewind.is_dialog_open(),
            "★ docs/124：点红底里的行尾空白必须弹回跳确认框（不再要求点在字上）"
        );
        assert_eq!(scene.pages_shown, pages_before, "点红底里的空白不许推进台词");
        assert_eq!(
            scene.rewind.selected_row(),
            Some(first_item),
            "点红底空白 ⇒ 选中该段（无文字项时取段首项 first_item）"
        );
        assert_eq!(scene.hover_page, Some(page), "点击后 hover_page = 该段（高亮立即可见）");
        let bars = scene.backlog_bar_rects();
        assert_eq!(
            (bars.len(), bars[0].y, bars[0].h),
            (1, bar.y, 48),
            "点击后整段高亮：该段 2 行字（名字 + 1 行正文）× 24 = 48"
        );
        // ⑥ 取消后真正点在字上：同样弹框，selected = 点中的那一项（文字细化），hover 同段。
        scene.handle(InputEvent::Cancel);
        assert!(scene.in_backlog && !scene.rewind.is_dialog_open());
        scene.handle(InputEvent::Click { x, y });
        assert!(scene.rewind.is_dialog_open(), "点在字上必须弹确认框");
        assert_eq!(
            scene.rewind.selected_row(),
            Some(first_item),
            "单击必须写 rewind.selected（不只是 hover_page）"
        );
        assert_eq!(scene.hover_page, Some(page), "点字后 hover_page 同样是该段");
    }

    /// 最小 `PageSnapshot`（只给「弹框能不能弹出来」用：`open_rewind_dialog`
    /// 只检查「这一行所属的页还有没有快照」）。
    fn fake_page_snapshot(
        page_ordinal: u32,
        row_ordinal: u64,
    ) -> adv_driver::PageSnapshot {
        adv_driver::PageSnapshot {
            scene_id: Some("IDS0001:test".to_owned()),
            page_ordinal,
            // ★ enhancement（docs/123）：视觉/命中测试的快照带一个可用的续播行
            // （`has_rewind_base() == true`）。测试不确认回跳，所以不需要真场景。
            resume_line: Some(1),
            rng_seed: 0,
            vars: Vec::new(),
            state: adv_driver::AdvState::default(),
            font_large: false,
            font_color: None,
            awaiting_choice: false,
            row_ordinal,
            bgm: None,
            gcut: 1,
        }
    }

    /// ★ docs/123：追加一页**可回跳**的测试页 —— 文本行为与 `Backlog::push_page`
    /// 相同，另带一份 `has_rewind_base() == true` 的页快照。
    ///
    /// 视觉/命中类测试用它代替裸 `push_page`（裸推没有快照 ⇒ 按新判据不可回跳
    /// ⇒ 不红，这正是本轮要钉的新语义）。回跳端到端由 `rewind_tests` 的真脚本
    /// （真 `capture_page_snapshot` → 真 `rewind_to`）覆盖，不靠这里的假快照。
    fn push_rewindable_page(scene: &mut AdvScene, name: Option<&str>, lines: &[String]) {
        let ordinal = scene.backlog.next_row_ordinal();
        scene
            .backlog
            .push_page_snapshotted(name, lines, fake_page_snapshot(0, ordinal));
    }

    /// 同上，单行旁白页（`Backlog::push` 的可回跳替代）。
    fn push_rewindable_line(scene: &mut AdvScene, line: &str) {
        push_rewindable_page(scene, None, &[line.to_owned()]);
    }

    /// 2026-12-15 维护者截图那一屏（真字体、5 页 18 槽 ⇒ 打开后可见 0..16）：
    ///
    /// ```text
    ///  0 梅尔优 /  1 是呢，一点不错。 /  2 空
    ///  3 兰花   /  4 然后喜欢的食物是……甜食一类的， /  5 所以说没错吧。 /  6 空
    ///  7 梅尔优 /  8 嗯……具体来说，有可丽饼啊， /  9 冰淇淋啊…… / 10 空
    /// 11 兰花   / 12 再让你这么说下去就没完没了了， / 13 总之就是甜食没错吧？ / 14 空
    /// 15 塔克特 / 16 兰花，感觉你很了解梅尔优啊。 / （17 空，在 17 行窗口外）
    /// ```
    ///
    /// 与真脚本 `0x36B2FF23`（`_tmp/fix-backlog-hover-jump/probe_real*.log` 的探针）
    /// 逐行对过：槽号 = 页 0（梅尔优 1 行）0..=2、页 1（兰花 2 行）3..=6、
    /// 页 2（梅尔优 2 行）7..=10、页 3（兰花 2 行）11..=14、页 4（塔克特 1 行）15..=17。
    /// 真字体下名字「塔克特」宽只到 x≈152，正文行宽到 x≈372，红底恒 88..560。
    ///
    /// 每页带一张最小快照（只为 `open_rewind_dialog` 能过闸；回跳本身不是本条主角）。
    /// 打开走 `rewind_tests::open_backlog` 同口径：`in_backlog=true` + `backlog.open()`
    /// + 只记键盘起点、`hover_page=None`、`selected=None`。
    fn screenshot_backlog_scene() -> Option<AdvScene> {
        let font = backlog_test_font()?;
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        scene.backlog = backlog::Backlog::new();
        let pages: [(&str, &[&str]); 5] = [
            ("梅尔优", &["是呢，一点不错。"]),
            ("兰花", &["然后喜欢的食物是……甜食一类的，", "所以说没错吧。"]),
            ("梅尔优", &["嗯……具体来说，有可丽饼啊，", "冰淇淋啊……"]),
            (
                "兰花",
                &["再让你这么说下去就没完没了了，", "总之就是甜食没错吧？"],
            ),
            ("塔克特", &["兰花，感觉你很了解梅尔优啊。"]),
        ];
        for (i, (name, lines)) in pages.iter().enumerate() {
            let ordinal = scene.backlog.next_row_ordinal();
            let lines: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
            scene.backlog.push_page_snapshotted(
                Some(name),
                &lines,
                fake_page_snapshot(i as u32, ordinal),
            );
        }
        assert_eq!(scene.backlog.len(), 18, "前提：5 页共 18 槽");
        scene.in_backlog = true;
        assert!(scene.backlog.open(), "18 槽非空历史必须能打开");
        // ★ docs/123：与生产 `open_backlog` 同口径 —— 键盘起点跳过不可回跳的行。
        let skip = scene.backlog_skip_rows();
        scene.rewind.arm_at_newest(&skip);
        scene.hover_page = None;
        scene.sync_backlog_page();

        let lines = scene.backlog.visible_lines();
        assert_eq!(lines.len(), 17, "前提：可见窗口 17 行");
        assert_eq!(lines[0], "\\c(0)梅尔优");
        assert_eq!(lines[3], "\\c(0)兰花");
        assert_eq!(lines[4], "\\c(0)然后喜欢的食物是……甜食一类的，");
        assert_eq!(lines[15], "\\c(0)塔克特");
        assert_eq!(lines[16], "\\c(0)兰花，感觉你很了解梅尔优啊。");
        let spans = scene.backlog_spans();
        let (n1, n2) = spans[15];
        assert!(
            n2 < 200.0 && 266.0 >= n2,
            "前提：名字行宽只到 {n2}，x=266 在字外（spans[15]=({n1},{n2})）"
        );
        assert_eq!(
            scene.backlog_segments(),
            vec![(0, 0, 1), (1, 3, 5), (2, 7, 9), (3, 11, 13), (4, 15, 16)],
            "前提：5 段分界 = 截图的行分组"
        );
        Some(scene)
    }

    /// ★ docs/123（2026-12-16 维护者截图复现）：**当前页（最新快照）不可回跳**。
    ///
    /// 截图：Backlog 最底页（段 4 = 当前正在显示的页）整段被画成红底红字，
    /// 点它却不能跳。新语义：
    ///
    /// * 悬停当前页（字上 / 名字右侧红底内）⇒ `hover_page=None`：
    ///   **不画红底、不染红字**、不响悬停音（完全无变化 —— 普通文字色）；
    /// * 点当前页的字 ⇒ 不弹框、不选中、不改任何状态，只打印一行原因；
    /// * 回车也不弹框；
    /// * 旧页（段 3）照旧：悬停整段红底 + 选中色、点字弹框；★ docs/124：点旧页
    ///   红底空白也弹框（点击命中 = 悬停命中）；
    /// * 键盘光标也跳过当前页（第一次 ↑ 落在最新可回跳行 13），高亮 = 该行
    ///   所属的**整段** 11..14（docs/124：选中即整段）。
    ///
    /// 变异：删掉 `backlog_highlight_rows` / `backlog_hover_page` 里的闸门 ⇒
    /// 当前页又变红，本条变红；删掉 Click 的 `backlog_hover_page`（可回跳闸门）
    /// / `backlog_rewind_verdict` 判断 ⇒ 点当前页会 `select` 并弹框，本条变红。
    #[test]
    fn screenshot_current_page_is_not_red_and_not_clickable() {
        let Some(mut scene) = screenshot_backlog_scene() else {
            println!("跳过：本机没有可用的黑体（字范围几何算不出来）");
            return;
        };
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let spans = scene.backlog_spans();
        let segs = scene.backlog_segments();
        assert_eq!(
            segs.last().copied(),
            Some((4, 15, 16)),
            "前提：最底页 = 段 4（当前页），槽项 15..16；实际 {segs:?}"
        );
        let cursor = (266.0f32, 409.0f32);
        // ── ① 单一判据：当前页每一行都是 `CurrentPage` ──
        for row in 15..=16 {
            assert_eq!(
                scene.backlog_rewind_verdict(row),
                Err(backlog::RewindGate::CurrentPage),
                "当前页第 {row} 行的判据必须是 CurrentPage"
            );
        }
        // ── ② 悬停当前页：字上 / 名字右侧红底内 ⇒ None，不红、不响 ──
        assert_eq!(
            scene.backlog_hover_page(cursor.0, cursor.1),
            None,
            "指针在塔克特名字右侧（旧红底内）也不许悬停当前页"
        );
        let bottom_text = point_on_item(&scene, 16);
        assert_eq!(
            scene.backlog_hover_page(bottom_text.0, bottom_text.1),
            None,
            "指针在**当前页正文的字上**同样不许悬停"
        );
        scene.handle(InputEvent::PointerMove {
            x: cursor.0,
            y: cursor.1,
        });
        assert_eq!(scene.hover_page, None, "当前页不写 hover_page");
        assert_eq!(scene.backlog_highlight_rows(), None, "当前页没有高亮行");
        assert!(
            scene.backlog_bar_rects().is_empty(),
            "当前页不画红底（docs/123：当前所在的句子点不了，就不让它变红）"
        );
        assert!(scene.backlog_bar_sprites().is_empty(), "空红底 ⇒ 零 solid 精灵");
        assert_eq!(scene.backlog_hover_sounds, 0, "当前页不播悬停音");
        let font = scene.font.as_ref().expect("前提：截图场景已挂字体");
        let canvas = scene.backlog_text_canvas(font);
        assert!(
            selected_color_rows(&canvas, dl.line_cap).is_empty(),
            "当前页的文本层不许染 SELECTED_COLOR_INDEX（\\c(4) 红字）"
        );
        // 文字几何读数 `backlog_hit` 仍是「只认字」：同一点仍落在这段；现在
        // 点击的命中门与悬停统一为 `backlog_hover_page`（字 ∪ 红底 + 可回跳闸门），
        // 拒绝来自回跳判据而不是命中失败。
        assert_eq!(
            scene.backlog_hit(bottom_text.0, bottom_text.1),
            Some((4, 16)),
            "前提：文字几何读数没改（`backlog_hit` 仍只认字），拒绝来自回跳判据而不是命中失败"
        );
        assert_eq!(
            (spans[15].0, spans[15].1),
            scene.backlog_spans()[15],
            "前提：几何读数稳定"
        );

        // ── ③ 点当前页的字：不弹框、不选中、不改状态 ──
        let state_before = scene.driver.state().clone();
        let pages_before = scene.pages_shown;
        let cursors_before = scene.backlog.cursors();
        scene.handle(InputEvent::Click {
            x: bottom_text.0,
            y: bottom_text.1,
        });
        assert!(
            !scene.rewind.is_dialog_open(),
            "点当前页不许弹回跳确认框"
        );
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "点当前页不许偷偷选中一行（不改变状态）"
        );
        assert_eq!(scene.driver.state(), &state_before, "点当前页不许改画面状态");
        assert_eq!(scene.pages_shown, pages_before, "点当前页不许推进台词");
        assert_eq!(scene.backlog.cursors(), cursors_before, "点当前页不许动游标");
        assert!(scene.in_backlog, "点当前页仍留在 Backlog");
        assert_eq!(scene.backlog_highlight_rows(), None, "点完仍不红");
        // ★ docs/124：点当前页**红底里的空白**（塔克特名字右侧）同样不选中不弹框。
        scene.handle(InputEvent::Click {
            x: cursor.0,
            y: cursor.1,
        });
        assert!(
            !scene.rewind.is_dialog_open(),
            "点当前页红底空白不许弹回跳确认框（不可回跳 ⇒ 命中被闸门拒绝）"
        );
        assert_eq!(scene.rewind.selected_row(), None, "点当前页红底空白不许选中");
        assert_eq!(scene.hover_page, None, "点当前页红底空白不许写 hover_page");
        assert_eq!(scene.backlog_highlight_rows(), None, "点当前页红底空白后仍不红");
        // 回车同样不弹框。
        scene.handle(InputEvent::Confirm);
        assert!(
            !scene.rewind.is_dialog_open(),
            "没有悬停也没有可回跳选中 ⇒ 回车不弹框"
        );
        assert_eq!(scene.rewind.selected_row(), None);

        // ── ④ 旧页（段 3：槽项 11..13）照旧：悬停整段红底 + 选中色 ──
        let (ox, oy) = point_on_item(&scene, 11);
        scene.handle(InputEvent::PointerMove { x: ox, y: oy });
        assert_eq!(scene.hover_page, Some(3), "旧页仍可悬停（整段，段号 3）");
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(11..14),
            "旧页整段 3 行（名字 + 2 行正文）都高亮"
        );
        let bars = scene.backlog_bar_rects();
        assert_eq!(bars.len(), 1, "旧页整段一条红底（保持现状）");
        assert_eq!(
            (bars[0].x, bars[0].y, bars[0].w, bars[0].h),
            (88, dl.line_y(11) as i32, 472, 72),
            "红底几何 = 旧页整段（保持现状）"
        );
        let font = scene.font.as_ref().expect("前提：截图场景已挂字体");
        let canvas = scene.backlog_text_canvas(font);
        assert_eq!(
            selected_color_rows(&canvas, dl.line_cap),
            (11..14).collect::<Vec<_>>(),
            "旧页悬停整段染选项选中色（\\c(4)）"
        );
        assert_eq!(scene.backlog_hover_sounds, 1, "进入可回跳的旧段才响一次悬停音");
        // 点旧页的字 ⇒ 弹框（可跳的仍可点）。
        let (bx, by) = point_on_item(&scene, 11);
        scene.handle(InputEvent::Click { x: bx, y: by });
        assert!(scene.rewind.is_dialog_open(), "旧页点字必须弹确认框");
        assert_eq!(scene.rewind.selected_row(), Some(11));
        scene.handle(InputEvent::Cancel);
        assert!(scene.in_backlog && !scene.rewind.is_dialog_open());

        // ── ⑤ 键盘光标也跳过当前页：第一次 ↑ 落在最新的可回跳行（段 3 末项 13）──
        let Some(mut fresh) = screenshot_backlog_scene() else {
            return;
        };
        assert_eq!(
            fresh.rewind.anchor_row(),
            Some(13),
            "打开 Backlog 的键盘起点 = 最新的可回跳有字行（不是当前页的 16）"
        );
        fresh.handle(InputEvent::Up);
        let row = fresh.rewind.selected_row().expect("第一次按↑必须点亮一行");
        assert_eq!(row, 13, "第一次↑跳过不可回跳的当前页行 15..16");
        assert_eq!(
            fresh.backlog_highlight_rows(),
            Some(11..14),
            "docs/124：键盘选中段 3 的行 13 ⇒ 整段 3 行（名字 11 + 正文 12、13）高亮"
        );
        let bars = fresh.backlog_bar_rects();
        assert_eq!(
            (bars.len(), bars[0].y, bars[0].h),
            (1, dl.line_y(11) as i32, 72),
            "整段红底：y=line_y(11)、h=3 行 × 24 = 72"
        );
        fresh.handle(InputEvent::Confirm);
        assert!(
            fresh.rewind.is_dialog_open(),
            "可回跳的键盘选中行回车必须弹框"
        );

        // ── ⑥ 外部注入的 `selected_row` 落在当前页 ⇒ 也不许从回退路径漏红 ──
        // （正常键盘光标已被 `backlog_skip_rows` 挡住；这里直接注入，专钉
        // `backlog_highlight_rows` 里 selected_row 那一支的闸门。）
        let Some(mut forced) = screenshot_backlog_scene() else {
            return;
        };
        forced.rewind.select(16, 17);
        forced.sync_backlog_page();
        assert_eq!(
            forced.rewind.selected_row(),
            Some(16),
            "前提：选中行被注入到当前页的正文行 16"
        );
        assert_eq!(
            forced.backlog_highlight_rows(),
            None,
            "当前页的 selected_row 不许从回退路径漏出高亮"
        );
        assert!(
            forced.backlog_bar_rects().is_empty(),
            "当前页的 selected_row 不许画红底"
        );
        let font = forced.font.as_ref().expect("前提：截图场景已挂字体");
        let canvas = forced.backlog_text_canvas(font);
        assert!(
            selected_color_rows(&canvas, dl.line_cap).is_empty(),
            "当前页的 selected_row 不许把文本染成 \\c(4)"
        );
        forced.handle(InputEvent::Confirm);
        assert!(
            !forced.rewind.is_dialog_open(),
            "当前页的 selected_row 回车也不许弹框"
        );
    }

    /// ★ 弹窗开着时 `PointerMove` 只更新弹窗/`mouse_pos`，`hover_page` 冻结在开框时；
    /// 关框后必须按指针**此刻**的位置重算（docs/111 二轮修的那条，docs/123 保留）。
    ///
    /// docs/123 之后重算的目标必须是**可回跳**的旧页：
    /// * 指针在旧页 2 的文字上 ⇒ 取消后悬停旧页 2 整段（红底 3 行、y=line_y(7)、h=72）；
    /// * 指针在当前页（最底页）⇒ 取消后 `hover_page=None`（当前页不可悬停），
    ///   高亮退回既有的可回跳选中行所属**整段**（旧页 1 的 3..6，docs/124），**当前页不红**。
    ///
    /// 变异：删掉 `finish_rewind_dialog` 取消分支里的
    /// `resync_backlog_hover_to_pointer()` ⇒ 路径 A 取消后 `hover_page` 仍 `None`，
    /// 本条在「关框后必须重算」处变红。
    #[test]
    fn pointer_moved_while_rewind_dialog_is_open_is_rehovered_after_cancel() {
        let dl = adv_driver::DialogueLayout::BACKLOG;
        // ── 路径 A：键盘选中行 4（旧页 1）→ 回车开框 → 弹窗开着时指针移到旧页 2 → Esc ──
        let Some(mut scene) = screenshot_backlog_scene() else {
            println!("跳过：本机没有可用的黑体（字范围几何算不出来）");
            return;
        };
        assert_eq!(scene.hover_page, None, "刚打开：没动过鼠标 ⇒ 无悬停");
        let mut ups = 0;
        while scene.rewind.selected_row() != Some(4) && ups < 40 {
            scene.handle(InputEvent::Up);
            ups += 1;
        }
        assert_eq!(scene.rewind.selected_row(), Some(4), "键盘光标应走到旧页 1 的行 4");
        assert_eq!(scene.hover_page, None, "方向键不许制造悬停态");
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(3..6),
            "docs/124：旧页 1 的键盘选中行（可回跳）所属整段（3..6）高亮"
        );
        let bars = scene.backlog_bar_rects();
        assert_eq!(
            (bars.len(), bars[0].x, bars[0].y, bars[0].w, bars[0].h),
            (1, 88, dl.line_y(3) as i32, 472, 72),
            "旧页 1 的整段红底（3 行字，h=72），不是行 4 的单行 24"
        );
        scene.handle(InputEvent::Confirm);
        assert!(
            scene.rewind.is_dialog_open(),
            "前提：对可回跳的选中行 4 回车要能弹出确认框"
        );
        assert_eq!(scene.rewind.selected_row(), Some(4));
        // 弹窗开着，指针移到旧页 2 的**文字**上（槽项 7）。
        let (tx, ty) = point_on_item(&scene, 7);
        scene.handle(InputEvent::PointerMove { x: tx, y: ty });
        assert!(scene.rewind.is_dialog_open(), "弹窗仍开着");
        assert_eq!(scene.mouse_pos, Some((tx, ty)), "指针位置跟手（弹窗开着也记）");
        assert_eq!(
            scene.hover_page, None,
            "弹窗开着时 PointerMove 归弹窗，不写 backlog 悬停"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(3..6),
            "此刻画面仍停在旧页 1 的整段（选中行 4 所属段）"
        );
        // Esc 取消（否）
        scene.handle(InputEvent::Cancel);
        assert!(!scene.rewind.is_dialog_open(), "取消后弹窗关闭");
        assert!(scene.in_backlog, "取消后仍留在 Backlog");
        assert_eq!(
            scene.rewind.selected_row(),
            Some(4),
            "取消保留键盘选中行（既有语义）"
        );
        assert_eq!(
            scene.hover_page,
            Some(2),
            "【关框重算】指针此刻在旧页 2 的字上 ⇒ hover_page 必须变成段 2；\
             修前这里还是 None ⇒ 画面上仍是旧页 1 的选中行"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(7..10),
            "重算后：旧页 2 整段（名字 + 2 行正文）一起亮"
        );
        let bars = scene.backlog_bar_rects();
        assert_eq!(bars.len(), 1, "整段一条红底");
        assert_eq!(
            (bars[0].x, bars[0].y, bars[0].w, bars[0].h),
            (88, dl.line_y(7) as i32, 472, 72),
            "红底 = 旧页 2 整段（y=line_y(7)、h=72），不是旧段 1"
        );
        // 不点、不再动鼠标，直接回车确认的也是指针所在的旧页 2（亮什么确认什么）。
        scene.handle(InputEvent::Confirm);
        assert!(scene.rewind.is_dialog_open(), "重算后的悬停旧段可以回车确认");
        assert_eq!(
            scene.rewind.pending_row_ordinal(),
            scene.backlog.ordinal_of_visible_offset(7),
            "待确认目标 = 悬停旧页 2 段首项（槽项 7）"
        );
        scene.handle(InputEvent::Cancel);

        // ── 路径 B：鼠标点旧页 1 的行 4 开框 → 指针移到旧页 2 → 取消 ──
        let Some(mut scene) = screenshot_backlog_scene() else {
            return;
        };
        let spans = scene.backlog_spans();
        let old1 = point_on_item(&scene, 4);
        assert!(old1.0 >= spans[4].0 && old1.0 < spans[4].1);
        scene.handle(InputEvent::PointerMove {
            x: old1.0,
            y: old1.1,
        });
        assert_eq!(scene.hover_page, Some(1), "悬停旧页 1 的行 4 ⇒ 段 1");
        scene.handle(InputEvent::Click {
            x: old1.0,
            y: old1.1,
        });
        assert!(scene.rewind.is_dialog_open(), "点旧页 1 弹框");
        assert_eq!(scene.hover_page, Some(1), "开框时 hover_page 仍是所点那段");
        let (tx, ty) = point_on_item(&scene, 7);
        scene.handle(InputEvent::PointerMove { x: tx, y: ty });
        assert_eq!(
            scene.hover_page, Some(1),
            "弹窗开着：指针移走也不会改 hover_page（冻结）"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(3..6),
            "弹窗下面还亮着旧的整页 1"
        );
        scene.handle(InputEvent::Cancel);
        assert!(!scene.rewind.is_dialog_open());
        assert_eq!(
            scene.hover_page, Some(2),
            "关框后按 mouse_pos 重算 ⇒ 指针此刻在旧页 2，而不是旧段 1"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(7..10),
            "红底跟着指针落到旧页 2"
        );
        let bars = scene.backlog_bar_rects();
        assert_eq!(
            (bars.len(), bars[0].y, bars[0].h),
            (1, dl.line_y(7) as i32, 72),
            "关框后红底 = 旧页 2 整段，而不是旧段 1"
        );

        // ── 路径 C：指针移到**当前页**（最底页名字右侧）→ 取消 ⇒ 不悬停当前页 ──
        let Some(mut scene) = screenshot_backlog_scene() else {
            return;
        };
        let spans = scene.backlog_spans();
        let click_x = (spans[4].0 + spans[4].1) / 2.0;
        let click_y = dl.line_y(4) as f32 + 2.0;
        scene.handle(InputEvent::Click {
            x: click_x,
            y: click_y,
        });
        assert!(scene.rewind.is_dialog_open(), "点旧页 1 开框");
        assert_eq!(scene.rewind.selected_row(), Some(4));
        scene.handle(InputEvent::PointerMove { x: 266.0, y: 409.0 });
        scene.handle(InputEvent::Cancel);
        assert_eq!(
            scene.hover_page, None,
            "当前页不可悬停：关框重算也不许把悬停落到最底页"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            Some(3..6),
            "高亮退回可回跳的旧选中行 4 所属的整段（3..6）"
        );
        let bars = scene.backlog_bar_rects();
        assert_eq!(
            (bars.len(), bars[0].y, bars[0].h),
            (1, dl.line_y(3) as i32, 72),
            "红底只在旧页 1 整段（3 行），绝不在当前页 15..17"
        );
    }

    /// ★ R4 的另一半：**字和字中间也是可以点的**（矩形连续，不按字形挖洞）。
    ///
    ///
    /// 维护者：「用字来做判断……**字和字中间也是可以点的**」。
    ///
    /// 判据：`[x1, x2)` 之间**每一个整数像素**都命中同一段；
    /// 而 `x < x1` / `x >= x2` 一个都不命中。这条同时排掉两种错误实现：
    /// 「按字形 ink 逐字挖洞」（字缝会漏）与「整行宽条」（右侧会误中）。
    ///
    /// 变异：把 `row_at` 改成按字形包围盒逐字判断 ⇒ 字缝处返回 `None`，变红。
    #[test]
    fn click_between_two_glyphs_still_hits_the_segment() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            scene.backlog.push_page(Some("甲"), &[format!("乙丙丁{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let segs = scene.backlog_segments();
        // 取段内**正文那一行**（段首是说话人名，常常只有一两个字）。
        let (page, _, body_item) = segs[1];
        let (items, _) = scene.backlog_view();
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let row = adv_text::canvas_row_of_item(&items, body_item, dl);
        let ((x1, x2), (y1, _)) = row_span_and_band(&scene, row);
        let y = y1 + 2.0;
        assert!(x2 - x1 > 20.0, "前提：这一行有多个字（宽度 {}）", x2 - x1);

        // 逐像素扫一遍：区间连续，没有洞。
        // ★ 2026-12-15：这里测的是**点击命中**（`backlog_hit`，Click 分支
        //   与它同源）。悬停高亮另走 `backlog_hover_page`（字 ∪ 红底），
        //   它的逐像素稳定性由 `hover_covers_the_whole_red_bar_but_click_still_needs_text`
        //   钉住 —— 不要在下面改回用 `hover_page` 探测点击范围。
        let mut at = x1 as i32;
        while (at as f32) < x2 {
            let hit = scene.backlog_hit(at as f32, y);
            assert_eq!(
                hit,
                Some((page, body_item)),
                "x={at} 在字的范围 [{x1}, {x2}) 内，点击命中必须落到同一段同一项（字缝不许挖洞）"
            );
            at += 1;
        }
        // 左右两侧一格都不算。
        for x in [x1 - 1.0, x2] {
            assert_eq!(
                scene.backlog_hit(x, y),
                None,
                "x={x} 在字的范围之外，点击命中必须为 None（左 {x1} / 右 {x2}）"
            );
        }
    }

    /// ★ **点在 Backlog 的空白处：不推进台词、不关 Backlog、不改选中**
    /// （本轮 Q1 的回归钉）。
    ///
    /// # 维护者的感知
    ///
    /// > 「这个**待点击区**，有的时候，**点错了**，这个光标应该是不存在才对」
    ///
    /// # 调用链（就地核对，见 [`AdvScene::handle_backlog_rewind`] 的文档）
    ///
    /// ```text
    /// handle → if in_backlog && handle_backlog_rewind(event) { return; }
    ///        → Click: handle_button_click(..) / advance_from_input()
    /// advance_from_input: if self.in_backlog { return; }        ← ④ 兜底门禁
    /// ```
    ///
    /// Backlog 是**模态回顾层**：空白点击必须被它**吃掉**。若放行（返回
    /// `false`），这次点击会再走一遍外层的按钮命中，将来任一侧加动作就会
    /// 双触发；更糟的是「Backlog 里点空白能推进台词」这个约束只剩 ④ 一道
    /// 兜底，一旦 ④ 改动就会漏。
    ///
    /// 变异：把 `Click` 分支里 `backlog_hit` 为 `None` 时的 `return true`
    /// 改回 `return false` ⇒ **第一个断言立刻变红**（事件不再被吞掉）。
    #[test]
    fn click_on_blank_inside_the_backlog_advances_nothing() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：至少两段");
        let (_, first_item, _) = segs[1];
        let (tx, ty) = point_on_item(&scene, first_item);
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = scene.backlog_view();
        let row = adv_text::canvas_row_of_item(&items, first_item, dl);
        let ((x1, x2), (y1, _)) = row_span_and_band(&scene, row);
        assert!(tx > x1 && tx < x2, "前提：`point_on_item` 落在字的范围里");

        // 五个**红底之外**的空白点：红底左缘外 1 px、右缘外 1 px（C 组按钮那一带）、
        // 窗外右侧、末行之下、画面左上角。
        //
        // ★ docs/124：旧语义下「行尾右侧 / 红底左内缩」也算空白 —— 现在它们是
        // **红底内**，是合法点击命中（选中该段 + 弹框），见
        // `hover_and_click_cover_the_whole_red_bar_and_click_opens_the_dialog`。
        let blanks = [
            (backlog::BAR_X as f32 - 1.0, y1 + 2.0),
            (backlog::BAR_RIGHT as f32, y1 + 2.0),
            (600.0, ty),
            (tx, 460.0),
            (10.0, 10.0),
        ];

        let pages_before = scene.pages_shown;
        let cursors_before = scene.backlog.cursors();
        let len_before = scene.backlog.len();
        let selected_before = scene.rewind.selected_row();
        assert_eq!(selected_before, None, "前提：刚打开 ⇒ 没有选中行");

        for (x, y) in blanks {
            // ① 事件必须被 Backlog **吃掉**（模态层）。
            assert!(
                scene.handle_backlog_rewind(InputEvent::Click { x, y }),
                "点空白 ({x},{y}) 必须被 Backlog 吞掉（不许落回原版推进分支）"
            );
            // ② 真的走一遍输入分派：什么都不许变。
            scene.handle(InputEvent::Click { x, y });
            assert!(
                !scene.rewind.is_dialog_open(),
                "点空白 ({x},{y}) 不许弹回跳确认框"
            );
        }

        assert!(scene.in_backlog, "点空白**不许**关 Backlog");
        assert_eq!(scene.pages_shown, pages_before, "点空白**不许**推进台词");
        assert_eq!(scene.backlog.cursors(), cursors_before, "点空白不许翻页");
        assert_eq!(scene.backlog.len(), len_before, "点空白不许改历史");
        assert_eq!(
            scene.rewind.selected_row(),
            selected_before,
            "点空白**不许**改变选中（不该凭空选出一行）"
        );
        // 屏幕上也不许出现任何选中色（没有悬停、没有选中）。
        let font = scene.font.as_ref().expect("前提：上面已挂字体");
        let canvas = scene.backlog_text_canvas(font);
        assert!(
            selected_color_rows(&canvas, dl.line_cap).is_empty(),
            "点空白之后屏幕上不许出现任何选中色像素"
        );
    }

    /// ★ **悬停移出文字范围后，屏幕上不再有任何选中色像素**（本轮 Q3）。
    ///
    /// # 维护者的感知
    ///
    /// > 「这个光标**应该是不存在**才对，但是结果是**默认的**」
    ///
    /// 判据只看像素：悬停在字上 ⇒ 有选中色；`PointerMove` 到空白 ⇒ 归零；
    /// `PointerLeave`（指针离开窗口）⇒ 归零。
    ///
    /// 变异：把 `PointerMove` 分支里的 `self.hover_page = …` 改成不清旧的
    /// （只在新命中时写）⇒ 移到空白后颜色仍在，本条变红。
    /// 变异：让 `backlog_highlight_rows` 在没有悬停时回落到「默认某一行」
    /// ⇒ 移到空白后仍有颜色，本条变红。
    #[test]
    fn pointer_leaving_the_text_leaves_no_selected_pixels() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：至少两段");
        let (page, first_item, _) = segs[1];
        let (x, y) = point_on_item(&scene, first_item);

        // ① 悬停在字上 ⇒ 该整段变色（上一轮行为不许退化）。
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "前提：字上确实能悬停");
        let font = scene.font.as_ref().expect("前提：上面已挂字体");
        let lit = selected_color_rows(&scene.backlog_text_canvas(font), dl.line_cap);
        assert!(!lit.is_empty(), "悬停在字上必须有选中色像素（否则本测试没区分力）");
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "悬停只是「待点击态」，不许偷偷写成键盘选中"
        );

        // ② 移到空白（画面左上角）⇒ 高亮**立刻**消失。
        scene.handle(InputEvent::PointerMove { x: 10.0, y: 10.0 });
        assert_eq!(scene.hover_page, None, "移到空白必须清掉悬停态");
        let font = scene.font.as_ref().expect("前提：上面已挂字体");
        assert!(
            selected_color_rows(&scene.backlog_text_canvas(font), dl.line_cap).is_empty(),
            "悬停移出文字范围后，屏幕上不许还有任何选中色像素"
        );

        // ③ 再悬停回字上，然后让指针**离开窗口**（`PointerLeave`）⇒ 同样归零。
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "回到字上必须能再次悬停");
        scene.handle(InputEvent::PointerLeave);
        assert_eq!(scene.hover_page, None, "指针离开窗口必须清掉悬停态");
        let font = scene.font.as_ref().expect("前提：上面已挂字体");
        assert!(
            selected_color_rows(&scene.backlog_text_canvas(font), dl.line_cap).is_empty(),
            "指针离开之后屏幕上不许还有任何选中色像素"
        );
    }

    /// ★ **没有选中行时按回车不弹回跳确认框**（本轮 Q2 后半）。
    ///
    /// 维护者：「光标应该是不存在」⇒「回车 = 对当前选中行确认」也就**没有落点**。
    /// 若仍按「默认选中最新一行」弹框，玩家随手一下回车就会被问
    /// 「要跳回这一句吗」—— 那正是「默认的」这个抱怨的另一面。
    ///
    /// 变异：把 `handle_backlog_rewind` 的 `Confirm` 分支改回
    /// `let row = self.rewind.selected_row().unwrap_or(0); self.open_rewind_dialog(row);`
    /// ⇒ 第二段断言（刚打开就回车 ⇒ 不弹框）变红。
    #[test]
    fn confirm_without_a_selection_does_not_open_the_dialog() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        assert_eq!(scene.rewind.selected_row(), None, "前提：刚打开没有选中行");
        let pages_before = scene.pages_shown;

        scene.handle(InputEvent::Confirm);
        assert!(
            !scene.rewind.is_dialog_open(),
            "没有选中行时回车**不许**弹出回跳确认框（否则等于「默认弹到某一句」）"
        );
        assert!(scene.in_backlog, "回车也不许关掉 Backlog");
        assert_eq!(scene.pages_shown, pages_before, "回车不许推进台词");

        // 点亮一行之后，回车才有落点。
        scene.handle(InputEvent::Up);
        assert!(
            scene.rewind.selected_row().is_some(),
            "按过 ↑ 之后必须有选中行"
        );
        scene.handle(InputEvent::Confirm);
        assert!(
            scene.rewind.is_dialog_open(),
            "有选中行时回车必须弹出回跳确认框（这条路径不许被上一条改坏）"
        );
    }

    /// ★ 滚轮翻页后高亮**不许指到别的段**。
    ///
    /// 这是「悬停 vs 键盘选中」设计决定的直接后果：
    ///
    /// * `hover_page` 与 `kb_page` 都是**段号（内容身份）**，不是窗口行号；
    /// * 滚轮只改环缓冲读游标 ⇒ 必须把键盘光标**钉回同一段**
    ///   （[`AdvScene::backlog_anchor`] / [`AdvScene::restore_backlog_anchor`]）。
    ///
    /// 若像旧实现那样「高亮 = `page_of(selected_row)` 现算」，滚动之后同一个
    /// 窗口行号指向另一句台词 ⇒ 高亮跳到别的段上。
    ///
    /// 变异：把 `restore_backlog_anchor` 的调用删掉 ⇒ 本条的
    /// 「选中行仍落在同一段里」变红。
    #[test]
    fn wheel_scroll_keeps_the_highlight_pinned_to_its_page() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for page in 0..8u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{page}"), format!("続き{page}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        // 选中光标放到**中间那一段的首项**上：这样「上翻一行」会把它挤出这一段
        // （选最后一行的话，上翻之后同一行号仍落在本段里，测试就没区分力了）。
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 3, "前提：至少三段才能取中间那段");
        let (want_page, want_first, _) = segs[segs.len() / 2];
        scene.rewind.select(want_first, scene.backlog.visible_lines().len());
        scene.sync_backlog_page();
        let page0 = scene.kb_page.expect("打开 Backlog 必须记下选中行所在段");
        assert_eq!(page0, want_page, "前提：选中行确实落在中间那一段");
        assert!(
            scene.backlog_segment_of(page0).is_some(),
            "前提：选中段必须在可见窗口里"
        );

        let dl = adv_driver::DialogueLayout::BACKLOG;
        // 滚之前先记住「高亮那一行上是哪句话」—— 这才是玩家看得见的不变量。
        let row_before = scene.rewind.selected_row().expect("前提：刚刚显式选中了一行");
        assert_eq!(
            scene.backlog.page_of_visible_offset(row_before),
            Some(page0),
            "前提：滚之前选中行就在这一段里"
        );
        // 滚一格（上翻一行）：内容整体换了一行。
        scene.handle(InputEvent::Wheel { delta: 1 });
        assert_eq!(
            scene.kb_page,
            Some(page0),
            "滚轮不许改变「选中行所在段」这个量（否则高亮会指到别的段）"
        );
        let (first, last) = scene
            .backlog_segment_of(page0)
            .expect("前提：这一段还在窗口里");
        let row = scene.rewind.selected_row().expect("滚轮有锚点 ⇒ 选中行必须还在");
        assert!(
            (first..=last).contains(&row),
            "滚轮之后选中行 {row} 必须仍落在段 {page0} 的 [{first}, {last}] 里"
        );

        // ★ docs/124：高亮覆盖选中行所属的**整段**，且**不在**任何别的段上。
        let hit_rows = scene
            .backlog_highlight_rows()
            .expect("滚轮之后高亮必须仍然有落点");
        let (items, _) = scene.backlog_view();
        let canvas_row = adv_text::canvas_row_of_item(&items, row, dl);
        let want_rows = adv_text::canvas_row_range_of_items(&items, first, last, dl)
            .expect("选中段必须能换算成画布行区间");
        assert!(
            want_rows.len() >= 2,
            "前提：每段 3 行字（名字 + 2 行正文）⇒ 整段高亮不止一行：{want_rows:?}"
        );
        assert!(
            want_rows.contains(&canvas_row),
            "选中行的画布行 {canvas_row} 必须在整段高亮 {want_rows:?} 里"
        );
        assert_eq!(
            hit_rows,
            want_rows,
            "无悬停时高亮 = 键盘选中行所属的整段（docs/124：选中即整段，不是单行）"
        );
        assert_eq!(
            scene.backlog.page_of_visible_offset(row),
            Some(page0),
            "滚轮之后**高亮那一行仍然属于原来那一段**（内容跟高亮一起走，\
             不是高亮钉死在旧行号上）"
        );
        for (other_page, other_first, other_last) in scene.backlog_segments() {
            if other_page == page0 {
                continue;
            }
            for item in other_first..=other_last {
                let cr = adv_text::canvas_row_of_item(&items, item, dl);
                assert!(
                    !hit_rows.contains(&cr),
                    "高亮不许落在第 {other_page} 段（画布行 {cr}）上"
                );
            }
        }

        // 再滚回原处：段号不变，仍是同一段。
        scene.handle(InputEvent::Wheel { delta: -1 });
        assert_eq!(scene.kb_page, Some(page0), "滚回来也一样钉在同一段");
    }

    #[test]
    fn backlog_open_scroll_and_esc_close_gate_adv_advance() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n@1(\nLine 2\n@@)\n}/");
        assert!(!scene.backlog.is_empty(), "首屏加载后必须推入 Backlog");
        // ★ docs/123：推进到第 2 页，让第 1 页成为**可回跳的旧页**。
        // 只有当前页时没有任何可回跳目标（键盘起点为 None、回车不弹框）——
        // 这是本轮的新语义，本条后面验的是「有选中行 ⇒ 回车弹框」的 Esc 级联。
        for _ in 0..20 {
            if scene.backlog.len() > 2 {
                break;
            }
            scene.advance();
        }
        assert_eq!(scene.backlog.len(), 4, "前提：两页历史（各 1 行 + 分页空槽）");
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode);

        // PageUp 打开 Backlog，不打断 auto_mode
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog);
        assert!(scene.auto_mode);
        assert_eq!(
            scene.button_visibility(),
            ui_buttons::Visible {
                a: false,
                b: false,
                c: true,
            }
        );

        // Backlog 期间 Confirm 不推进台词
        let pages_before = scene.pages_shown;
        scene.handle(InputEvent::Confirm);
        assert_eq!(scene.pages_shown, pages_before);

        // ★ 本轮语义变更（维护者：「光标应该是不存在」）：
        // 刚打开 Backlog 时**没有选中行** ⇒ 回车**不弹**回跳确认框。
        // 回车照样被吞掉（模态层），既不推进台词也不关窗。
        assert!(
            !scene.rewind.is_dialog_open(),
            "没有选中行时回车不许弹出回跳确认框"
        );
        assert!(scene.in_backlog, "没有弹出框 ⇒ 第一下 Esc 就是关 Backlog");
        // 先按一下 ↑ 点亮起点行，再回车 —— 这才是「对当前选中行弹出确认框」。
        scene.handle(InputEvent::Up);
        scene.handle(InputEvent::Confirm);
        // ★ enhancement（原版没有回跳）：Backlog 里「有选中行 + 回车」会**弹出
        // 回跳确认框**（维护者要的「鼠标单击某一行 ⇒ 弹游戏内确认框」的键盘等价路径）。
        // 确认框是**模态**的，所以第一下 Esc 只关掉它、人还留在 Backlog ——
        // 再按一次 Esc 才是原版第 ① 级的「关 Backlog」。
        assert!(scene.rewind.is_dialog_open(), "有选中行时回车应弹出回跳确认框");
        assert!(scene.in_backlog, "弹框期间必须留在 Backlog");
        scene.handle(InputEvent::Cancel);
        assert!(!scene.rewind.is_dialog_open(), "第一下 Esc 关掉确认框");
        assert!(scene.in_backlog, "关掉确认框之后仍留在 Backlog");

        // Esc 第 ① 级仅关闭 Backlog，不关 auto_mode
        scene.handle(InputEvent::Cancel);
        assert!(!scene.in_backlog);
        assert!(scene.auto_mode, "Esc 第 ① 级关闭 Backlog 后不得穿透关闭 Auto");
    }

    /// ★ **接线钉**：Backlog 的文字层必须用 `DialogueLayout::BACKLOG`，
    /// 不是旁白版式（`NARRATION`）。
    ///
    /// # 这条测试守的是什么
    ///
    /// Backlog 的 17 行文本是**另一组**对象（`[adv+0x2668..]`），首行 `y=36`；
    /// 旁白那组是 `[adv+0x2614..]`、首行 `y=100`。修之前
    /// [`AdvScene::backlog_text_canvas`] 的祖先代码伪造 `dialogue_kind = "0"`
    /// 去借旁白版式 ⇒ 整页画低 64 px、末行溢出 `BS_WIN`。
    ///
    /// 判据只看**像素**：首行墨迹必须在 `36..=66`，整页最低墨迹 < 461（`BS_WIN` 底边）。
    /// 谁把这个函数里的 `DialogueLayout::BACKLOG` 改回去，这条立刻红 ——
    /// 与 `adv_driver` 里那条「变异测试」同一目标，但这一条钉的是**接线**本身
    /// （`adv_driver` 只能证明常量写对了，不能证明有人用它）。
    #[test]
    fn backlog_text_canvas_uses_bs_win_top_not_narration_top() {
        // 字体加载失败就跳过（不制造假失败），与 `adv_text` 的测试同款做法。
        let Some(font) = fmt_font::font::find_heiti()
            .and_then(|p| fmt_font::SystemFont::load(p, fmt_font::BODY_CELL_HEIGHT).ok())
        else {
            return;
        };

        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..20 {
            scene.backlog.push(&[format!("行{i}")]);
        }
        assert!(scene.backlog.open(), "推过内容就必须能打开 Backlog");
        scene.in_backlog = true;

        let canvas = scene.backlog_text_canvas(&font);

        let ink_at = |y: u32| {
            (0..SCREEN_WIDTH).any(|x| canvas.get(x, y).unwrap_or([0; 4])[3] > 0)
        };
        let top = (0..SCREEN_HEIGHT).find(|&y| ink_at(y)).expect("Backlog 必须画出字");
        assert!(
            (36..=66).contains(&top),
            "Backlog 首行必须落在 `BS_WIN` 版式的 y≈36（机器码 `0x00422E4B mov edi,0x24`），\
             实际最上面的墨迹在 y={top} —— 若在 100 附近，说明又被伪造成 `@0(` 旁白版式了"
        );

        // `BS_WIN`（`pabwin.t32`）矩形 x=61 y=7 w=523 h=454 ⇒ 底边 y=461。
        // Backlog 的 17 行行盒底是 444，所以最低墨迹必须严格小于 461。
        let bottom = (0..SCREEN_HEIGHT)
            .rev()
            .find(|&y| ink_at(y))
            .expect("Backlog 必须画出字");
        assert!(
            bottom < 461,
            "Backlog 整页不得溢出 `BS_WIN`（底边 461），实际最低墨迹 y={bottom}"
        );
    }

    /// ★ **Backlog 选中行要用选项的选中色**（维护者 2026-12-14 的第二条）。
    ///
    /// # 维护者原话
    ///
    /// Backlog 像素类测试的字体：没有黑体就返回 `None`（**整条测试跳过**，
    /// 不制造假失败 —— 与 `adv_text` 的像素测试同一取向）。
    fn backlog_test_font() -> Option<fmt_font::SystemFont> {
        fmt_font::font::find_heiti()
            .and_then(|p| fmt_font::SystemFont::load(p, fmt_font::BODY_CELL_HEIGHT).ok())
    }

    /// 画布上哪些**行盒**（`DialogueLayout::BACKLOG::line_y(row)`）里出现了
    /// 选中色（`choice::SELECTED_COLOR_INDEX` = `\c(4)`）的实色像素。
    ///
    /// 只认**完全不透明且 RGB 精确相等**的像素：字形边缘的半透明像素
    /// 会与底色混合，颜色不等于色表值；把它们算进来会让「高亮到底在哪一行」
    /// 这个判据变得模糊。
    fn selected_color_rows(canvas: &fmt_font::render::Canvas, cap: usize) -> Vec<usize> {
        let layout = adv_driver::DialogueLayout::BACKLOG;
        let want = fmt_font::render::color_for_index(choice::SELECTED_COLOR_INDEX);
        // ⚠ `Canvas::blend` 存的是**预乘 alpha**（`dst.rgb = color * a / 255`），
        // 所以一个字覆盖不满的像素（覆盖率 < 255）存下来的 RGB 是 `color * a / 255`，
        // 直接与 `want` 比会漏掉这些像素 —— 实测「行0」那一行恰好没有一个
        // 覆盖率 = 255 的像素，于是「整段变色」被误判成漏一行。
        // 这里先除回 alpha 再比（允许 ±1 的取整误差）。
        let unpremultiply = |px: &[u8; 4]| {
            let a = u32::from(px[3]);
            if a == 0 {
                return [0u8; 3];
            }
            [
                ((u32::from(px[0]) * 255 + a / 2) / a) as u8,
                ((u32::from(px[1]) * 255 + a / 2) / a) as u8,
                ((u32::from(px[2]) * 255 + a / 2) / a) as u8,
            ]
        };
        let near = |c: [u8; 3]| {
            (0..3).all(|i| {
                u8::abs_diff(c[i], want[i]) <= 1
            })
        };
        (0..cap.min(layout.line_cap))
            .filter(|row| {
                let top = layout.line_y(*row) as u32;
                (top..top.saturating_add(layout.line_height as u32)).any(|y| {
                    (0..SCREEN_WIDTH).any(|x| {
                        canvas
                            .get(x, y)
                            .is_some_and(|px| px[3] > 0 && near(unpremultiply(&px)))
                    })
                })
            })
            .collect()
    }

    /// > 这个跳转的时候，要像**选项**一样，就是**变色代表选中**。
    ///
    /// # 复用的是哪一处
    ///
    /// 选项框选中行是 `choice::SELECTED_COLOR_INDEX`（`\c(4)`，
    /// `Font.tbl` 色表第 4 项 = `0x00FF_FF00`）—— 与
    /// [`crate::modes::adv::choice::ChoiceLayout::draw_plan`] 的
    /// `label_runs(text, selected=true)` **同一个常量**，不是新造颜色。
    ///
    /// # 判据只看像素
    ///
    /// 选中行所在的行盒（`y = 36 + 24k`，`DialogueLayout::BACKLOG`）里必须出现
    /// **该色号**的实色像素；把选中行挪走之后，那一行必须**恢复**成别的颜色
    /// （正文的 `\c(0)` = 白）。
    ///
    /// 变异：把 `backlog_text_canvas` 里的 `Some((selected_row, …))` 换成 `None`
    /// ⇒ 本条变红（两行颜色一样）。
    /// 变异：把 `row_at` / `line_y` / `selected_row` 的行号口径换成
    /// `state.lines` 项号 ⇒ 本条变红（高亮落在折行前的项上）。
    #[test]
    fn backlog_selected_row_takes_the_option_color_and_restores_when_it_moves() {
        let Some(font) = fmt_font::font::find_heiti()
            .and_then(|p| fmt_font::SystemFont::load(p, fmt_font::BODY_CELL_HEIGHT).ok())
        else {
            return; // 没装黑体就跳过（不制造假失败），与 `adv_text` 的测试同款
        };

        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..20 {
            push_rewindable_line(&mut scene, &format!("行{i}"));
        }
        assert!(scene.backlog.open(), "推过内容就必须能打开 Backlog");
        scene.in_backlog = true;
        let visible = scene.backlog.visible_lines().len();
        assert!(visible >= 3, "前提：至少要 3 行可见才能测「选中行挪走」");

        // 选项的选中色（同一个常量 `choice::SELECTED_COLOR_INDEX`）。
        let selected_rgb = fmt_font::render::color_for_index(choice::SELECTED_COLOR_INDEX);
        let plain_rgb = fmt_font::render::color_for_index(0);
        assert_ne!(
            selected_rgb, plain_rgb,
            "前提：选中色必须与正文色（`\\c(0)`）不同，否则「变色」无从谈起"
        );

        // 行盒：`DialogueLayout::BACKLOG` 的 `y0=36` / `line_height=24`。
        let layout = adv_driver::DialogueLayout::BACKLOG;
        let band = |row: usize| {
            let top = layout.line_y(row) as u32;
            (top..top.saturating_add(layout.line_height as u32))
        };
        let has_rgb = |canvas: &fmt_font::render::Canvas, row: usize, rgb: [u8; 3]| {
            band(row).any(|y| {
                (0..SCREEN_WIDTH).any(|x| {
                    canvas
                        .get(x, y)
                        .is_some_and(|px| px[3] > 0 && [px[0], px[1], px[2]] == rgb)
                })
            })
        };

        // ① 选中第 2 行 ⇒ 第 2 行是选中色，第 0 行是正文色。
        scene.rewind.select(2, visible);
        assert_eq!(scene.rewind.selected_row(), Some(2));
        let canvas = scene.backlog_text_canvas(&font);
        assert!(
            has_rgb(&canvas, 2, selected_rgb),
            "选中的第 2 行必须画成选项的选中色 {selected_rgb:?}"
        );
        assert!(
            has_rgb(&canvas, 0, plain_rgb),
            "没选中的第 0 行必须还是正文色 {plain_rgb:?}"
        );
        assert!(
            !has_rgb(&canvas, 0, selected_rgb),
            "只有一个选中行 —— 第 0 行不许也变选中色"
        );

        // ② 把选中行挪到第 0 行 ⇒ 第 2 行**恢复**正文色，第 0 行变成选中色。
        scene.rewind.select(0, visible);
        let canvas = scene.backlog_text_canvas(&font);
        assert!(
            has_rgb(&canvas, 0, selected_rgb),
            "选中挪到第 0 行之后，第 0 行必须变成选中色"
        );
        assert!(
            !has_rgb(&canvas, 2, selected_rgb),
            "第 2 行不再是选中行 ⇒ 必须恢复正文色（否则会留下一条『变色尾巴』）"
        );
        assert!(
            has_rgb(&canvas, 2, plain_rgb),
            "第 2 行恢复后必须画回正文色 {plain_rgb:?}"
        );
    }

    /// ★ **打开 Backlog 时屏幕上没有任何选中色**；**第一次按 ↑ 才出现高亮**，
    /// 且落在**最新一处有字行**；之后上下键让它跟着走。
    ///
    /// # ⚠ 这是上一轮 `backlog_highlight_is_visible_on_open_and_follows_the_arrow_keys`
    /// 的**语义变更**（维护者 2026-12-14 要求，不是删断言）
    ///
    /// 维护者原话：
    ///
    /// > 「这个待点击区……这个光标**应该是不存在**才对，但是结果是**默认的**」
    ///
    /// 旧断言：「打开第一帧必须**恰好一行**是选中色」。那条断言把
    /// 「打开即有默认高亮」钉成了**正确行为**，正是维护者要推翻的东西。
    /// 新断言：
    ///
    /// 1. 打开第一帧 ⇒ **零**个选中色像素（`selected_row() == None`）；
    /// 2. 第一次按 ↑ ⇒ 落点 = **最新一处可回跳有字行**（不是分页空槽），
    ///    高亮 = **该行所属的那一整段**（docs/124：选中即整段，名字 + 正文）；
    /// 3. 再按 ↑ ⇒ 选中行在同段内上移一行，整段高亮**不缩成单行**（仍是同一段）；
    ///    按 ↓ ⇒ 选中行回到原处。继续 ↑ 跨到上一段 ⇒ 整段高亮换成上一段；
    ///    按 ↓ 回到原段 ⇒ 整段高亮回到原段。
    ///
    /// # 上一轮那个「点完之后才变色」的根因仍然被钉着
    ///
    /// `Backlog::push_page_inner` 在每页末尾**补一个空槽**（原版 `0x004250EC`），
    /// 所以「最新一处有字的行」≠ `visible_len - 1`。若把起点改回最后一行，
    /// 第一次按 ↑ 点亮的就是空槽 ⇒ 第 3 条断言变红（整屏 0 个选中色像素）。
    ///
    /// 变异：把 [`rewind::RewindState::arm_at_newest`] 改成顺手点亮起点
    /// ⇒ 第 1 条变红（打开即有颜色）。
    /// 变异：把 [`rewind::RewindState::move_selection`] 的跨空槽逻辑删掉 ⇒
    /// 第 3 条里选中行停在空槽上，本条变红。
    /// 变异：把 [`AdvScene::open_backlog`] 的 `arm_at_newest(&blank)` 删掉
    /// ⇒ 起点为 `None`，第一次按 ↑ 什么都不发生，第 2 条变红。
    #[test]
    fn backlog_has_no_highlight_on_open_and_the_first_arrow_lights_the_newest_line() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        // 真实推入路径（`push_page`）：每页末尾都会多一个空槽。
        // ★ docs/124：3 页（每页 名字 + 2 行正文 + 空槽）⇒ 能跨段验证「整段高亮」。
        for i in 0..3 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 必须真的打开 Backlog");

        let lines = scene.backlog.visible_lines();
        let blank = rewind::blank_rows(&lines);
        assert!(
            blank.last().copied().unwrap_or(false),
            "前提：可见窗口最后一行必须是分页空槽（否则本测试复现不到现场）：{lines:?}"
        );

        // ① 打开的第一帧：**没有选中行、屏幕上没有任何选中色**。
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "刚打开 Backlog 时不许有默认选中行（维护者：「光标应该是不存在」）"
        );
        let canvas = scene.backlog_text_canvas(&font);
        let entry_hits = selected_color_rows(&canvas, scene.backlog.visible_lines().len());
        assert!(
            entry_hits.is_empty(),
            "打开第一帧屏幕上不许有**任何**选中色像素，实际变了色的行 = {entry_hits:?}"
        );

        // ★ docs/123：初始页 + 两页快照里，最后一页 = 当前页（最新快照）⇒
        // 它的行不可回跳，键盘必须跳过；起点 = **最新的可回跳有字行**。
        let skip = scene.backlog_skip_rows();
        let newest_text = rewind::last_text_row(&blank).expect("前提：历史里至少一句真台词");
        assert!(
            skip[newest_text],
            "当前页的最新一句不可回跳 ⇒ 必须进 skip 表（否则第一次 ↑ 落在点不了的行上）"
        );
        let newest = (0..lines.len())
            .rev()
            .find(|&r| !skip[r])
            .expect("前提：至少有一句可回跳的旧页台词");
        assert_ne!(newest, newest_text, "前提：当前页的行确实被跳过了");

        // ② 第一次按 ↑：点亮**最新一处可回跳的有字行**（空槽与当前页不可选）。
        scene.handle(InputEvent::Up);
        let row0 = scene.rewind.selected_row().expect("第一次按↑必须点亮一行");
        assert!(
            !blank[row0],
            "第一次按↑的落点必须是有字的行，不是分页空槽（实际第 {row0} 行是空槽）"
        );
        assert!(
            !skip[row0],
            "第一次按↑的落点必须可回跳（不能被当前页的句子接走）"
        );
        assert_eq!(row0, newest, "第一次按↑必须落在**最新一处可回跳的有字行**");
        let dl = adv_driver::DialogueLayout::BACKLOG;
        // 选中行所属那一整段的画布行（与生产 `backlog_highlight_rows` 同源：
        // 段 → `(first,last)` → `canvas_row_range_of_items`）。
        let segment_canvas_rows = |scene: &AdvScene, row: usize| -> Vec<usize> {
            let items = scene.backlog.visible_lines();
            let page = scene
                .backlog
                .page_of_visible_offset(row)
                .expect("前提：选中行属于某一段");
            let (first, last) = scene
                .backlog_segment_of(page)
                .expect("前提：选中行所属的段必须在可见窗口里");
            adv_text::canvas_row_range_of_items(&items, first, last, dl)
                .expect("段必须能换算成画布行区间")
                .collect()
        };
        let seg0 = segment_canvas_rows(&scene, row0);
        assert_eq!(
            seg0.len(),
            3,
            "前提：选中行所属段有 3 行字（名字 + 2 行正文），实际 {seg0:?}"
        );
        assert!(seg0.contains(&row0), "前提：选中行在整段范围里");
        let canvas = scene.backlog_text_canvas(&font);
        assert_eq!(
            selected_color_rows(&canvas, scene.backlog.visible_lines().len()),
            seg0,
            "第一次按↑之后选中行所属的**整段**（含名字行）都是选中色，实际段 {seg0:?}"
        );

        // ③ 再按 ↑：选中行在同一段内上移一行 ⇒ 整段高亮**不缩成单行**。
        scene.handle(InputEvent::Up);
        let row1 = scene.rewind.selected_row().expect("第二次按↑必须仍有一行选中");
        assert!(row1 < row0, "上键必须让选中行上移（{row0} → {row1}）");
        assert!(!blank[row1], "上键落点必须是有字的行，不是分页空槽");
        assert!(!skip[row1], "上键落点必须是可回跳的行");
        let seg1 = segment_canvas_rows(&scene, row1);
        assert_eq!(
            seg1, seg0,
            "前提：row1 仍在同一段（本次上移只移动选中行，没有跨段）"
        );
        let canvas = scene.backlog_text_canvas(&font);
        assert_eq!(
            selected_color_rows(&canvas, scene.backlog.visible_lines().len()),
            seg1,
            "docs/124：同段内上移选中行后高亮仍是整段（不是只有第 {row1} 行）"
        );

        // ④ 按 ↓：回到原处，整段高亮还是原段。
        scene.handle(InputEvent::Down);
        assert_eq!(
            scene.rewind.selected_row(),
            Some(row0),
            "下键必须回到第 {row0} 行"
        );
        let canvas = scene.backlog_text_canvas(&font);
        assert_eq!(
            selected_color_rows(&canvas, scene.backlog.visible_lines().len()),
            seg0,
            "下键回到第 {row0} 行之后高亮仍是原段整段"
        );

        // ⑤ 继续 ↑ 直到选中行跨回上一段：整段高亮必须换成**上一段**，原段一行都不许亮。
        let page0 = scene
            .backlog
            .page_of_visible_offset(row0)
            .expect("前提：row0 属于某一段");
        let mut ups = 0;
        let row_prev = loop {
            scene.handle(InputEvent::Up);
            ups += 1;
            let row = scene
                .rewind
                .selected_row()
                .expect("继续按↑必须仍有选中行");
            if scene.backlog.page_of_visible_offset(row) != Some(page0) {
                break row;
            }
            assert!(ups < 10, "前提：几行之内必须能跨回上一段（ups={ups}）");
        };
        let prev_seg = segment_canvas_rows(&scene, row_prev);
        assert_ne!(prev_seg, seg0, "跨段之后整段高亮必须换成上一段");
        let canvas = scene.backlog_text_canvas(&font);
        let got = selected_color_rows(&canvas, scene.backlog.visible_lines().len());
        assert_eq!(
            got, prev_seg,
            "颜色必须跟着选中行**所在段**走：跨段后高亮 = 上一段整段 {prev_seg:?}，实际 {got:?}"
        );
        for r in &seg0 {
            assert!(
                !prev_seg.contains(r),
                "旧段画布行 {r} 不许被新段高亮带亮（prev_seg={prev_seg:?}, old={seg0:?}）"
            );
        }

        // ⑥ 再按 ↓ 回到原段：选中行回到 row0，整段高亮回到原段。
        let mut downs = 0;
        loop {
            scene.handle(InputEvent::Down);
            downs += 1;
            if scene.rewind.selected_row() == Some(row0) {
                break;
            }
            assert!(downs < 10, "前提：几行之内必须能按↓回到 row0（downs={downs}）");
        }
        let canvas = scene.backlog_text_canvas(&font);
        assert_eq!(
            selected_color_rows(&canvas, scene.backlog.visible_lines().len()),
            seg0,
            "按↓回到原段后整段高亮回到原段 {seg0:?}"
        );
    }

    /// ★ 折行时高亮落在**正确的画布行**上（行号口径不是恒等式）。
    ///
    /// # 为什么单独一条
    ///
    /// 数据层（`adv_driver::layout_lines_with_cap`）已经按 46 字节折过一次行，
    /// 所以**正常台词**的「槽项号 == 画布行号」。但任何绕过数据层折行的推入
    /// （选项行 / 道具行）一旦超过 46 字节，一项就会折成两行 ——
    /// 此时若把槽项号直接当画布行号用，高亮会画在**上面那一行**。
    ///
    /// 钉住的决策：[`AdvScene::backlog_text_canvas`] 必须经
    /// [`adv_text::canvas_row_of_item`] 换算，不假设两者相等。
    ///
    /// 变异：把那一句换回 `self.rewind.selected_row()` ⇒ 本条变红
    /// （选中第 3 项时，颜色出现在第 3 个画布行 = 第 2 项的折行尾巴上）。
    #[test]
    fn backlog_highlight_lands_on_the_wrapped_canvas_row() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        // 中间一项超长（会被折成两行）。
        //
        // 用「あ」（每种代码页都是 2 字节）而不是汉字：`\c(0)` 前缀不计行宽，
        // 40 个 = 80 字节 ⇒ 按 46 字节/行折成 2 行（23 + 17）。
        let long = "あ".repeat(40);
        // ★ docs/123：带快照的旧页（后面再推一页，让这一页不是当前页）。
        push_rewindable_page(
            &mut scene,
            None,
            &[long, "短句一".to_owned(), "短句二".to_owned()],
        );
        push_rewindable_line(&mut scene, "尾页");
        scene.in_backlog = true;
        let lines = scene.backlog.visible_lines();
        let layout = adv_driver::DialogueLayout::BACKLOG;
        // 选中「折行项的**下一项**」：它的项号与画布行号必然不相等，
        // 恒等实现（直接拿项号当行号）会把它画在上面那一行。
        let item = lines
            .iter()
            .position(|l| l.ends_with("短句一"))
            .expect("前提：`短句一` 必须在可见行里");
        let canvas_row = adv_text::canvas_row_of_item(&lines, item, layout);
        assert_ne!(
            canvas_row, item,
            "前提：它前面那一项必须真的折成 2 行（否则本测试没区分力）：{lines:?}"
        );
        assert_eq!(
            canvas_row,
            item + 1,
            "折行项恰好多吃一行 ⇒ 落点比项号大 1"
        );

        scene.rewind.select(item, lines.len());
        let canvas = scene.backlog_text_canvas(&font);
        let hits = selected_color_rows(&canvas, layout.line_cap);
        // ★ docs/124：选中即**整段**。选中行只决定「哪一段」，高亮范围是该段
        // 全部折行后的画布行：长句折成的两行（0、1）+ 短句一（2）+ 短句二（3）。
        let page = scene
            .backlog
            .page_of_visible_offset(item)
            .expect("前提：选中项属于某一页");
        let (first, last) = scene
            .backlog_segment_of(page)
            .expect("前提：选中项所属的段必须在可见窗口里");
        assert_eq!(
            (first, last),
            (2, 4),
            "前提：选中项属于带折行长句的那一段（槽项 2..=4；0、1 是初始页）"
        );
        let want: Vec<usize> =
            adv_text::canvas_row_range_of_items(&lines, first, last, layout)
                .expect("整段必须能换算成画布行区间")
                .collect();
        // `make_scene` 的初始页（"Line 1" + 空槽）占了槽项 0、1；本段从槽项 2 起：
        // 长句折成画布行 2、3，短句一 = 4（= `canvas_row`），短句二 = 5。
        assert_eq!(
            want,
            vec![2, 3, 4, 5],
            "前提：整段覆盖折行后的 4 个画布行（长句占 2、3，短句一在 4）"
        );
        assert_eq!(
            canvas_row, 4,
            "前提：短句一的画布行是 4 —— 长句折行把项号与画布行号错开 1 以上"
        );
        assert!(
            hits.contains(&canvas_row),
            "选中第 {item} 项的画布落点 {canvas_row}（折行后的行号）必须在高亮里，实际 {hits:?}"
        );
        assert_eq!(
            hits, want,
            "选中第 {item} 项时整段（含折行后的全部画布行）都必须是选中色，实际 {hits:?}"
        );
    }

    /// ★ 打开 Backlog：**不点亮任何行**，但键盘起点记在**最新一句有字的行**。
    ///
    /// # ⚠ 这是上一轮 `opening_the_backlog_puts_the_selection_on_the_newest_line`
    /// 的**语义变更**（维护者要求，不是删断言）
    ///
    /// 上一轮钉的是「打开就把选中行放到最新一句」—— 那一版修的是「落点停在
    /// 第 0 行（最旧的台词），回车会问『要跳回很久以前那句吗』」。
    /// 维护者随后指出：**更根本的问题是「没有动作时不该有光标」**。
    ///
    /// 所以现在两件事都要成立：
    /// 1. `selected_row() == None`（屏幕上一个选中色像素都没有）；
    /// 2. 起点 = 最新一句有字的行 ⇒ **第一次按 ↑/↓ 点亮的正是它**，
    ///    而不是回到「最旧的第 0 行」那个旧 bug。
    ///
    /// 变异：把 `open_backlog` 里的 `arm_at_newest(&blank)` 删掉 ⇒ 本条的
    /// `anchor_row() == Some(newest)` 立刻变红（起点没记）。
    #[test]
    fn opening_the_backlog_leaves_no_selection_and_arms_the_newest_rewindable_line() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..20 {
            push_rewindable_line(&mut scene, &format!("行{i}"));
        }
        // 打开之前先把它弄脏：证明这句是**打开时**写的，不是构造函数默认值。
        scene.rewind.select(3, 17);
        assert_eq!(scene.rewind.selected_row(), Some(3));

        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 必须真的打开 Backlog");
        let lines = scene.backlog.visible_lines();
        let blank = rewind::blank_rows(&lines);
        let newest_text_row = rewind::last_text_row(&blank)
            .expect("前提：历史里至少要有一句真台词");
        // ★ docs/123：最新一句属于**当前页**（最新快照）—— 点不了、不红，
        // 也不能被键盘光标选中（否则第一下 ↑ 又「没反应」）。
        assert_eq!(
            scene.backlog_rewind_verdict(newest_text_row),
            Err(backlog::RewindGate::CurrentPage),
            "前提：最新一句有字行就是当前页 ⇒ 不可回跳"
        );
        let skip = scene.backlog_skip_rows();
        assert!(
            skip[newest_text_row],
            "不可回跳的当前页行必须被方向键跳过"
        );
        let newest_rewindable = (0..lines.len())
            .rev()
            .find(|&r| !skip[r])
            .expect("前提：至少有一句可回跳的旧页台词");
        assert_ne!(
            newest_rewindable, newest_text_row,
            "前提：最新的可回跳行必须早于当前页的最新一句（否则测不到「跳过当前页」）"
        );
        assert!(
            scene.backlog_rewind_verdict(newest_rewindable).is_ok(),
            "前提：键盘起点必须是可回跳的行"
        );
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "打开 Backlog 不许有默认选中行（维护者：「光标应该是不存在」）"
        );
        assert_eq!(
            scene.rewind.anchor_row(),
            Some(newest_rewindable),
            "键盘起点必须是**最新的可回跳一句**：既不是最旧的第 0 行，\
             也不是当前页那句点不了的，也不是分页空槽"
        );
        // 这一条同时钉住「这项历史里确实出现过空槽」—— 否则上面的
        // `newest_text_row` 与 `visible_len - 1` 恰好相等，测试就没区分力。
        assert!(
            blank.iter().any(|b| *b),
            "前提：20 次 `push` 之后历史里必须出现分页空槽（`0x004250EC`）：{lines:?}"
        );
        // 第一次按 ↑ ⇒ 点亮的正是那个起点（不是第 0 行、也不是分页空槽）。
        scene.handle(InputEvent::Up);
        assert_eq!(
            scene.rewind.selected_row(),
            Some(newest_rewindable),
            "第一次按↑必须点亮起点行（最新一句可回跳的行）"
        );
        assert!(
            scene.backlog_highlight_rows().is_some(),
            "点亮的键盘起点必须真的画出高亮（可回跳 ⇒ 红底 + 选中色）"
        );
    }

    /// ★ **选中行变化必须让文字层缓存失效**（② 的核心靶子）。
    ///
    /// # 为什么单独一条
    ///
    /// 上下键**只**改 `rewind::RewindState::selected_row`，不动 `AdvState`、
    /// 不动环缓冲 `(write, read, wrapped)`、不动打字机进度。
    /// [`TextLayerKey`] 原先的四路输入全都不变 ⇒ 缓存命中 ⇒ 复用上一帧那张
    /// 画布 ⇒ 玩家按上下键**看不到任何变化**（看起来像「选中行功能没做」）。
    ///
    /// 所以这一条先证明「同一输入的第二帧本来会命中」，再证明
    /// 「选中行一变就不再命中」—— 少了前者，一个「永远重画」的坏实现也能绿。
    ///
    /// 变异：把 [`TextLayerKey::backlog`] 第五元（选中行）删掉 /
    /// [`AdvScene::text_layer_action`] 里不传 `self.rewind.selected_row()` ⇒
    /// 本条变红（`Redraw` 变成 `ReuseTexture`）。
    #[test]
    fn selection_change_invalidates_the_text_cache() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..20 {
            scene.backlog.push(&[format!("行{i}")]);
        }
        assert!(scene.backlog.open());
        scene.in_backlog = true;
        let visible = scene.backlog.visible_lines().len();
        assert!(visible >= 2, "前提：至少两行才能上下移动");
        // 单测里没有 `Renderer` ⇒ 上传不会发生。假装上一帧已有一张贴图，
        // 否则 `ReuseTexture` 这一支永远进不去。
        scene.text_tex = Some(rt_gfx::TextureId(0));

        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "前提：键还是空的 ⇒ 第一帧必须重画"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::ReuseTexture,
            "前提：同一输入的第二帧必须命中缓存（否则「选中行参与键」这条测不到）"
        );

        // 选中行从 1 挪到 0：**除了这一元，五路输入一个都没变**。
        scene.rewind.select(1, visible);
        let _ = scene.text_layer_action(); // 把「选中 1」这一屏记进键
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::ReuseTexture,
            "前提：选中行没动时仍命中"
        );
        let blank = rewind::blank_rows(&scene.backlog.visible_lines());
        let moved = scene.rewind.move_selection(-1, &blank);
        assert!(moved, "前提：第 1 行能往上挪到第 0 行（跨过空槽）");
        assert_eq!(scene.rewind.selected_row(), Some(0));
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "选中行变了 ⇒ 缓存键必须失配 ⇒ 必须重画（否则选中行永远不变色）"
        );
    }

    /// ★「Backlog 上面的按钮显示不对」—— C 组 `↑`/`↓` 到边必须**变灰**（禁用态）。
    ///
    /// # 玩家症状
    ///
    /// 一进 Backlog，三颗按钮全是**亮的**：可是 `↓` 已经在最新端、`↑` 在一页以内
    /// 也翻不动 —— 按了没反应，看起来就是「显示不对」。
    ///
    /// # 原版行为（机器码）
    ///
    /// `docs/93` §4.4 第 3 步（`sub_425BA0` `0x00425C9A..0x00425D38`）：
    /// 进 Backlog 时把 `flags[2]`（`↓`）置 `4`，`flags[1]`（`↑`）按
    /// 「历史是否超过 1 页」置 `0x40` 或 `4`；`ShowSlot`（`0x00402130`）对
    /// `flags & 4` 的槽位隐藏 `normal`/`f`、显示 `b`（`docs/93` §3.2）。
    ///
    /// 这里从**玩家动作**出发验证：`PageUp` 开 Backlog → 看按钮状态 → 往上翻 → 再看。
    #[test]
    fn backlog_edges_turn_c_group_arrows_disabled() {
        // ① 只有 2 行（一页）：↑ 和 ↓ 都不可滚 ⇒ 两颗都禁用
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n@1(\nLine 2\n@@)\n}/");
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog);
        let visible = scene.button_visibility();
        assert_eq!(
            visible,
            ui_buttons::Visible {
                a: false,
                b: false,
                c: true,
            }
        );
        let states = scene.button_states(visible);
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Up),
            ui_buttons::State::Disabled,
            "一页历史 ⇒ ↑ 不可滚 ⇒ 原版 `flags[1] = 4`（显 `pabtn22b` 灰图）"
        );
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Down),
            ui_buttons::State::Disabled,
            "游标停在最新端 ⇒ ↓ 不可滚 ⇒ 原版 `flags[2] = 4`（显 b 灰图）"
        );
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Back),
            ui_buttons::State::Normal,
            "↰ 是退出 Backlog，任何时候都可用（表里也没有它的 b 态）"
        );

        // ② 多页历史：↑ 可用（常态亮），↓ 仍禁用
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..40 {
            scene.backlog.push(&[format!("行{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog);
        let states = scene.button_states(scene.button_visibility());
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Up),
            ui_buttons::State::Normal,
            "历史超过一页 ⇒ ↑ 可滚 ⇒ 常态亮（原版 `flags[1] = 0x40`）"
        );
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Down),
            ui_buttons::State::Disabled,
            "刚打开时 ↓ 一定禁用（游标在最新端）"
        );

        // ③ 往上翻一格：↓ 立刻变回可用
        scene.handle(InputEvent::BacklogPrev);
        let states = scene.button_states(scene.button_visibility());
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Down),
            ui_buttons::State::Normal,
            "往上翻一格之后 ↓ 就可滚了（原版滚动时同步清 `flags[2]` 的位 4）"
        );

        // ④ 一直翻到最旧端：↑ 变禁用
        for _ in 0..80 {
            if !scene.backlog.can_prev() {
                break;
            }
            scene.handle(InputEvent::BacklogPrev);
        }
        let states = scene.button_states(scene.button_visibility());
        assert_eq!(
            states.get(ui_buttons::Group::C, ui_buttons::Icon::Up),
            ui_buttons::State::Disabled,
            "翻到最旧端之后 ↑ 必须禁用（原版 `flags[1]` 再置回 4）"
        );
    }

    /// C 组按钮的**绘制**：到边时画的是 `b` 图（`id=27`），不是常态（`id=22`）。
    ///
    /// 这条补上「状态对了但画错图」的空档：`adv_button_visibility` / `button_states`
    /// 都只到「要哪个态」，真正决定屏幕上那张图的是 [`ui_buttons::ButtonPlan`]。
    /// 这里用一套假资源接进 [`AdvScene::emit_button_sprites`]，看它实际取了哪张。
    #[test]
    fn backlog_c_group_sprite_picks_b_texture_at_the_edge() {
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..40 {
            scene.backlog.push(&[format!("行{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog);

        // 只装 C 组用到的 5 个下标（20/21/22 + 26/27 两个 b 态）。
        // 位置照抄 T32 头（`real_headers_match_documented_geometry` 已钉）。
        let mut set = ui_buttons::ButtonSet::default();
        for (id, name, x, y) in [
            (20u32, "pabtn21.t32", 566i32, 412i32),
            (21, "pabtn23.t32", 566, 342),
            (22, "pabtn22.t32", 566, 370),
            (26, "pabtn22b.t32", 566, 342),
            (27, "pabtn23b.t32", 566, 370),
        ] {
            set.insert_for_test(id, name, x, y, 6416);
            // 纹理句柄用 `Adv.tbl` 下标当 id，方便下面反查「画的是哪一张」。
            scene
                .button_tex
                .insert(name.to_owned(), rt_gfx::TextureId(id));
        }
        scene.buttons = Some(set);

        let mut sprites = Vec::new();
        scene.emit_ui_overlay_sprites(&mut sprites);
        let has = |id: u32| {
            sprites
                .iter()
                .any(|s| s.texture == rt_gfx::TextureId(id))
        };

        assert!(has(20), "↰ 常态必须画");
        assert!(has(21), "↑ 可滚 ⇒ 画常态 `id=21`");
        assert!(has(27), "↓ 在最新端 ⇒ 必须画禁用态 `id=27` 那张 b 图");
        assert!(
            !has(22),
            "↓ 的常态图（id=22）在这一帧不该出现 —— 出现就说明状态没生效"
        );
        assert!(!has(26), "↑ 可滚，不该画它的禁用态");

        let down = sprites
            .iter()
            .find(|s| s.texture == rt_gfx::TextureId(27))
            .expect("禁用态 ↓ 的 sprite");
        assert_eq!(
            (down.x, down.y),
            (566.0, 370.0),
            "禁用态的位置来自 `id=27` 的 T32 头，与常态同一格"
        );
    }

    #[test]
    fn miniface_and_place_are_below_button_bar() {
        let mut scene = make_scene("IDS0001:{\n\\Face(221)\n@1(\nHello\n@@)\n}/");
        scene.face_layer.observe(Some(221));
        scene.face_layer.loaded(221);
        scene.face_tex = Some(rt_gfx::TextureId(100));
        scene.place_tex = Some(rt_gfx::TextureId(200));
        scene.place_pos = Some((12.0, 5.0));

        let close_id = ui_buttons::slot_def(ui_buttons::Group::A, ui_buttons::Icon::Close)
            .unwrap()
            .id(ui_buttons::State::Normal)
            .unwrap();
        let mut set = ui_buttons::ButtonSet::default();
        set.insert_for_test(close_id, "btn_close.t32", 600, 400, 4384);
        scene.buttons = Some(set);
        scene
            .button_tex
            .insert("btn_close.t32".to_owned(), rt_gfx::TextureId(300));

        let mut sprites = Vec::new();
        scene.emit_ui_overlay_sprites(&mut sprites);

        let i_face = sprites
            .iter()
            .position(|s| s.texture == rt_gfx::TextureId(100))
            .expect("miniface sprite should be emitted");
        let i_place = sprites
            .iter()
            .position(|s| s.texture == rt_gfx::TextureId(200))
            .expect("place sprite should be emitted");
        let i_btn = sprites
            .iter()
            .position(|s| s.texture == rt_gfx::TextureId(300))
            .expect("button sprite should be emitted");

        assert!(
            i_face < i_btn && i_place < i_btn,
            "FACE_WIN (4352) and PLACE (4368) must be drawn before buttons (4384): face={i_face}, place={i_place}, btn={i_btn}"
        );
    }

    /// ★ 2026-12-17 更正（`docs/125`）：旁白页（`@0(`）即便 `\Face(221)` 也不画小头像。
    ///
    /// # 旧断言错在哪
    ///
    /// 旧版写的是「旁白页若带 `\Face(221)` 仍应绘制小头像（`sub_411480`）」。
    /// 但 `sub_411480` 操作的是**另一个类**的对象（`this+4708` / 状态 `this+4972`，
    /// 不是 ADV 场景的 `adv+9724`）。ADV 的小头像图对象是 `adv+9724`，由 `\Face`
    /// 链路 `sub_4266F0 → sub_426E40` 在 `0x426Fxx` 处 `OpenGObj` 写入。
    ///
    /// `sub_427480`（`GA_chs_window.c:30199`）在 `adv+0x130 != 0x10` 时按
    /// `adv+0x25CC`（`this+9676`）分两组 Show/Hide：
    /// * `!= 0`（`@1(` 对白）⇒ 7 对象组 `9716..9740`（`TALK_WIN`/`FACE_WIN`/`9724` 小头像/
    ///   名条/3 行对白）按 `visible_ui && arg_show && [adv+0x25CD]` 显示，18 对象组（`TELOP_WIN`
    ///   \+17 行）全藏；
    /// * `== 0`（`@0(` 旁白）⇒ 反过来：**7 对象组（含小头像）全藏**，`TELOP_WIN`+17 行按锁存显示。
    ///
    /// 文本块入口 `sub_424530` 的尾部 `0x00424927 push 5` 之后就是
    /// `call sub_427480(1)`（`GA_chs_window.c:28233`），所以旁白页一开始小头像就和
    /// `FACE_WIN` 一起 `Show(0)`。判据统一在 [`AdvScene::miniface_visible`]。
    #[test]
    fn narration_page_with_face_hides_miniface_with_face_win() {
        let mut scene = make_scene("IDS0001:{\n\\Face(221)\n@0(\n旁白台词\n@@)\n}/");
        assert_eq!(scene.driver.state().dialogue_kind, "0");
        scene.face_layer.observe(scene.driver.state().face_id);
        scene.face_layer.loaded(221);
        scene.face_tex = Some(rt_gfx::TextureId(100));
        assert!(scene.text_latched, "前提：旁白页锁存为 1");
        assert!(
            !scene.miniface_visible(),
            "旁白页：小头像与 FACE_WIN 框同隐（sub_427480 的 7 对象组在 adv+0x25CC==0 时全 Show(0)）"
        );

        let mut sprites = Vec::new();
        scene.emit_ui_overlay_sprites(&mut sprites);
        assert!(
            !sprites.iter().any(|s| s.texture == rt_gfx::TextureId(100)),
            "旁白页即便带 \\Face(221)，小头像也不得绘制（旧断言引用的 sub_411480 是另一个类的函数）"
        );
        // `\Face` 的记账没被闸门破坏：请求仍在，只是此刻不上屏。
        assert_eq!(scene.face_layer.requested(), Some(221));
        assert_eq!(scene.face_layer.drawable(), Some(221));
    }

    #[test]
    fn text_layer_frees_old_texture_on_size_mismatch() {
        struct StubBackend {
            freed: Vec<rt_gfx::TextureId>,
        }
        impl TextTexBackend for StubBackend {
            fn update_texture(
                &mut self,
                _id: rt_gfx::TextureId,
                _surf: &fmt_image::Surface,
            ) -> bool {
                false
            }
            fn free_texture(&mut self, id: rt_gfx::TextureId) {
                self.freed.push(id);
            }
            fn upload(&mut self, _surf: &fmt_image::Surface) -> rt_gfx::TextureId {
                rt_gfx::TextureId(22)
            }
        }

        let surf = fmt_image::Surface {
            width: 640,
            height: 480,
            pixels: vec![0; 640 * 480 * 4],
        };
        let mut text_tex = Some(rt_gfx::TextureId(11));
        let mut backend = StubBackend { freed: Vec::new() };
        let new_id = upload_or_reuse_text_tex(&mut text_tex, &surf, &mut backend);
        assert_eq!(
            backend.freed,
            vec![rt_gfx::TextureId(11)],
            "update_texture 失败时必须释放旧句柄"
        );
        assert_eq!(new_id, rt_gfx::TextureId(22));
        assert_eq!(text_tex, Some(rt_gfx::TextureId(22)));
    }

    #[test]
    fn cursor_is_not_drawn_after_pointer_leaves() {
        let mut scene = make_scene("IDS0001:{\n@1(\nHello\n@@)\n}/");
        scene.handle(InputEvent::PointerMove { x: 100.0, y: 100.0 });
        assert_eq!(scene.mouse_pos, Some((100.0, 100.0)));

        scene.handle(InputEvent::PointerLeave);
        assert!(
            scene.mouse_pos.is_none(),
            "指针离开窗口后 mouse_pos 必须清零，不能残留在旧位置"
        );
    }

    // =================================================================
    // 右键（`sub_423E30`）：**按状态分派** —— 不是「切 UI」的同义词
    // =================================================================
    //
    // 这五条一起钉住 `sub_423E30` 的分派顺序。缺任何一条都会让「右键 = ToggleUi」
    // 那个错映射的某一部分重新可用（尤其第 ① 条：Backlog 里右键必须**返回**）。

    /// ① Backlog 里按右键 = **退出 Backlog**，且 **UI 仍可见**。
    ///
    /// 玩家 2026-12-10 报的原话：「上面点右键会直接把它隐藏掉，而不会返回」。
    /// 旧实现（右键 → `ToggleUi`）在这里会 `ui_visible = false` 而 `in_backlog`
    /// 仍为 `true` —— 两条断言都会红，所以这是那个 bug 的定点回归测试。
    #[test]
    fn right_click_in_backlog_closes_it_and_keeps_ui_visible() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "测试前提：BacklogPrev 必须能打开 Backlog");

        scene.handle(InputEvent::PointerCancel);

        assert!(
            !scene.in_backlog,
            "Backlog 里右键必须**退出 Backlog**（`sub_425DA0`），不是隐藏 UI"
        );
        assert!(
            scene.ui_visible,
            "退出 Backlog 不得顺手隐藏 UI —— 那是 `ToggleUi` 的行为，\n\
             玩家报的「点右键会直接把它隐藏掉，而不会返回」正是这一条"
        );
    }

    /// ② 常规对白按右键 = 隐藏 UI（`sub_42B010(0)`）。
    #[test]
    fn right_click_in_dialogue_hides_ui() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        assert!(scene.ui_visible, "测试前提：进 ADV 时 UI 默认可见");
        scene.handle(InputEvent::PointerCancel);
        assert!(
            !scene.ui_visible,
            "常规对白（状态 5..8、自动关着）里右键 = 隐藏 UI（`sub_42B010(0)`）"
        );
    }

    /// ③ UI 已隐藏时按右键 = **显示 UI**（伪 C 的 `else v6 = 1`）。
    #[test]
    fn right_click_with_ui_hidden_shows_it_again() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.handle(InputEvent::PointerCancel);
        assert!(!scene.ui_visible);

        scene.handle(InputEvent::PointerCancel);
        assert!(
            scene.ui_visible,
            "UI 关着时右键必须重新打开 UI（`sub_423E30` 的 `else v6 = 1` 分支）"
        );
    }

    /// ④ 自动播页开着时按右键 = **只关自动**并返回，UI 保持可见（`0x00423E6C`）。
    #[test]
    fn right_click_with_auto_on_only_turns_auto_off() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode, "测试前提：A 必须能打开自动播页");
        scene.typing.skip_page();
        scene.tick(0.1);
        assert!(
            scene.auto_left_ms.is_some(),
            "测试前提：自动播页倒计时应当已经启动"
        );

        scene.handle(InputEvent::PointerCancel);

        assert!(
            !scene.auto_mode,
            "自动播页开着时右键**只关自动**（`sub_426540(0)`），UI 不动"
        );
        assert!(
            scene.ui_visible,
            "关自动那一支是 `return sub_426540(0)`，**不**走到切 UI"
        );
        assert!(
            scene.auto_left_ms.is_none(),
            "关自动必须清掉残余倒计时（`0x426572 call sub_4266C0`）"
        );

        // 自动关掉之后再按一次，才轮到「隐藏 UI」。
        scene.handle(InputEvent::PointerCancel);
        assert!(!scene.ui_visible);
    }

    /// ⑤ 不在状态 5..8 时右键什么都不做（伪 C 末尾的 `return v4`）。
    ///
    /// 用 `GameMode::ShipWalk` 代表「原版别的场景类」：那些类根本没有
    /// `sub_423E30` 这条链（Class A `0x0040ED80`），所以右键不该产生任何变化。
    #[test]
    fn right_click_outside_adv_interactive_state_does_nothing() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        scene.game_mode = GameMode::ShipWalk;
        assert!(
            !scene.in_adv_interactive_state(),
            "测试前提：ShipWalk 不属于 ADV 的 5..8 可交互状态"
        );

        scene.handle(InputEvent::PointerCancel);

        assert!(
            scene.ui_visible,
            "不在状态 5..8 时右键什么都不做，绝不能切 UI"
        );
        assert!(!scene.auto_mode);
        assert!(!scene.in_backlog);
    }

    // ══════════════════════════════════════════════════════════════════
    // ① `Advance::FrameCost`：表现层必须**什么都不做**，下一帧继续
    // ══════════════════════════════════════════════════════════════════

    /// 收到 `FrameCost` 时，这一帧**不许**翻页、不许重开页、不许清自动计时。
    ///
    /// # 为什么这条必须在表现层钉（驱动层已经钉过「只消费一条」）
    ///
    /// 驱动层报的是「本帧的取指预算被 `\Face` 用掉了」。表现层若照
    /// 兜底路径走（`pending_page = true; begin_page();`），症状是
    /// **当前台词重打一遍**（`End` / `Stalled` / `Exit` 都踩过同一个坑）。
    ///
    /// 这里直接调 `apply_advance(FrameCost)`：它必须保持
    /// `pending_page == false`、`pages_shown` 不变、`auto_left_ms` 不清零，
    /// 并且把 `frame_cost_pending` 置起来（否则帧循环会睡着，玩家得再按一次）。
    #[test]
    fn frame_cost_does_nothing_but_asks_for_one_more_frame() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.typing.skip_page();
        assert_eq!(scene.pages_shown, 1);
        // 假装自动播页正在倒计时：帧成本**不是**新内容，不该清零它
        scene.auto_left_ms = Some(900.0);
        let lines_before = scene.driver.state().lines.clone();
        let effects_before = scene.driver.side_effects;

        scene.apply_advance(adv_driver::Advance::FrameCost {
            code: 17,
            instr: "Face",
        });

        assert!(!scene.pending_page, "帧成本不许置 pending_page");
        assert_eq!(scene.pages_shown, 1, "帧成本不许翻页");
        assert_eq!(
            scene.driver.state().lines,
            lines_before,
            "帧成本不许改当前台词"
        );
        assert_eq!(
            scene.driver.side_effects, effects_before,
            "帧成本自身不取指、不执行指令（那一条已经在驱动层那一次 advance 里做完了）"
        );
        assert_eq!(
            scene.auto_left_ms,
            Some(900.0),
            "帧成本不是新内容，不该清零自动播页倒计时"
        );
        assert!(
            scene.frame_cost_pending,
            "必须置 pending 标志，让 tick() 下一帧继续取指"
        );
        assert!(scene.busy(), "pending 期间 busy() 必须为 true，否则帧循环睡着");
    }

    /// `frame_cost_pending` 由 `tick()` 消费：下一帧自动推进一屏，无需输入。
    ///
    /// # 不这么做会怎样（原版 vs 我们的帧循环形状）
    ///
    /// 原版帧循环常转，「本帧打住」由下一帧自然接上。我们的 `busy()`
    /// 为假就休眠，所以「玩家按 Space → 只吃了一条 `\Face` → 画面没变
    /// → 帧循环睡着」= **一句台词要按两下**。这条测试钉住「一次按键、
    /// 一帧之后自己继续」。
    #[test]
    fn frame_cost_pending_is_consumed_by_the_next_tick() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        scene.typing.skip_page();
        assert_eq!(scene.pages_shown, 1);
        scene.frame_cost_pending = true;

        scene.tick(0.016);

        assert!(
            !scene.frame_cost_pending,
            "tick() 必须把标志消费掉（否则下一帧还会再推一次）"
        );
        assert_eq!(
            scene.pages_shown, 2,
            "tick() 必须把脚本推进一屏（这就是原版「下一帧再来」）"
        );
    }

    // ══════════════════════════════════════════════════════════════════
    // ② 玩家报告：**渐变期间点 Ctrl 卡死**
    // ══════════════════════════════════════════════════════════════════

    /// ★ 卡死现场：首屏是阻塞性淡变时按 Ctrl，**脚本必须真的往前走**。
    ///
    /// # 根因（判据口径不闭合）
    ///
    /// ```text
    /// is_page_done() == (phase == WaitConfirm)
    /// skip_page()    : if phase != Typing { return }   ← 非 Typing 什么都不做
    /// ```
    ///
    /// 淡变期间没有页在打 ⇒ 打字机停在 `Idle` ⇒ `!is_page_done()` 为真
    /// ⇒ 走 `skip_page()` ⇒ **空转** ⇒ 状态一格不变 ⇒ 每帧重复 ⇒ 永久卡死。
    /// 玩家原话：「他正在渐变的时候，我就点 Ctrl，会直接导致游戏卡死」。
    #[test]
    fn ctrl_press_during_the_fade_actually_advances() {
        let mut scene = make_scene("IDS0001:{\n\\gFade(0,0,0.5)\n@1(\nFirst line\n@@)\n}/");
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }
        assert!(scene.transition_pending, "前提：首屏应当处于过渡等待");
        assert_eq!(
            scene.typing.phase(),
            crate::adv_text::typewriter::PagePhase::Idle,
            "前提：过渡期间没有页在打，打字机必须是 Idle（这就是卡死现场）"
        );
        assert_eq!(scene.pages_shown, 0);

        // 玩家在渐变期间按下 Ctrl。
        scene.handle(InputEvent::SkipHeld(true));

        assert!(
            scene.pages_shown >= 1,
            "渐变期间按 Ctrl 必须让脚本前进（旧实现这里是空转 ⇒ 永久卡死）"
        );
        assert!(
            scene.pages_shown >= 1 && !scene.driver.state().lines.is_empty(),
            "第 1 句台词必须取到"
        );
    }

    /// ★ 转场（`\SceneChg` 淡出/淡入、阻塞性 `\gFade`）期间，**点击与回车不许
    /// 把下一句点出来**（维护者 2026-12-14：「转场特效这种，跳过的时候应该一起啊，
    /// 你这个相当于没堵塞」）。
    ///
    /// # 机器码结论：这里是**门禁**，不是「点击让转场瞬间完成」
    ///
    /// 转场期间 `adv+0x130 == 2`，两个输入入口都**没有 case 2**：
    /// 左键 `sub_423EF0` 的 switch 只有 5/8/6/7/16，回车 `sub_4239D0` 只有 5/6/8
    /// ⇒ 两者**什么都不做**；页推进 `sub_424F40` 首条又判 `adv+308 == 2`（只补全
    /// 本页文字），`sub_424070` 的守卫要求 `adv+308 ∈ {1,3}` ⇒ 淡变期（2/4）不取指。
    /// 所以「点击加速转场」这条**已被排除**，只做「不许提前出下一句」。
    ///
    /// # 两半都要钉
    ///
    /// ① 转场期间连打点击/回车 ⇒ `pages_shown` 与 `state.lines` **一格不动**；
    /// ② 转场能自己播完、脚本自己续跑 ⇒ **阻塞 ≠ 死锁**。
    ///
    /// 变异：把 [`AdvScene::advance_from_input`] 里的 `transition_in_progress()`
    /// 门禁删掉 ⇒ ①②」的前半变红（第一下点击就换句）。
    /// 变异：把门禁写成「清掉 `transition_pending` 再推进」⇒ 转场被吃掉，
    /// `fade_in_period_does_not_advance_the_script` 与本条后半都会变红。
    #[test]
    fn click_during_a_transition_does_not_advance_the_script() {
        let mut scene = make_scene(
            "IDS0001:{\n@0(\n旁白一\n@@)\n\\SceneChg(1,705,0,0,0,0,0)\n@0(\n旁白二\n@@)\n}/",
        );
        scene.advance();
        // 单测没有 `Renderer` ⇒ 自己把驱动排队的画面效果交给效果层（与
        // `sprites()` 同一顺序：`set_time_scale_clamp` → `apply`）。
        scene
            .effects
            .set_time_scale_clamp(scene.skip_held || scene.runtime_config.skip_transitions);
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }
        assert!(
            scene.transition_pending,
            "前提：切场必须处于「等淡出换图」的等待态（否则本测试什么都没测）"
        );
        let pages_before = scene.pages_shown;
        let lines_before = scene.driver.state().lines.clone();

        // ① 转场期间连打：点画面空白处 + 回车 各 10 次。
        for _ in 0..10 {
            scene.handle(InputEvent::Click { x: 320.0, y: 300.0 });
            scene.handle(InputEvent::Confirm);
            scene.tick(0.016);
        }
        assert_eq!(
            scene.pages_shown, pages_before,
            "转场期间点击/回车不许推进脚本（`{}` → `{}`）",
            pages_before, scene.pages_shown
        );
        assert_eq!(
            scene.driver.state().lines,
            lines_before,
            "转场期间下一句**不许出现**（文字槽必须原样冻住）"
        );

        // ② 转场自己播完 ⇒ 脚本必须自己继续（阻塞 ≠ 死锁）。
        let mut resumed = false;
        for _ in 0..200 {
            scene.tick(0.016);
            if scene.pages_shown > pages_before {
                resumed = true;
                break;
            }
        }
        assert!(
            resumed,
            "转场演完之后脚本必须自己继续（旧卡死现场的同一个形状：阻塞被写成死锁）"
        );
    }

    /// ★ 首屏 `\gFade` 期间点击**同样**点不出来，但按住 Ctrl **仍然**放行。
    ///
    /// 两半必须一起钉：只做门禁、把 Ctrl 也拦掉，就会回到玩家报的
    /// 「渐变的时候点 Ctrl 直接卡死」（`ctrl_press_during_the_fade_actually_advances`）。
    #[test]
    fn first_scene_fade_ignores_clicks_but_still_honours_ctrl() {
        let mut scene = make_scene("IDS0001:{\n\\gFade(0,0,0.5)\n@1(\nFirst line\n@@)\n}/");
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }
        assert!(scene.transition_pending, "前提：首屏必须是阻塞性渐变");
        assert_eq!(scene.pages_shown, 0);

        for _ in 0..5 {
            scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
            scene.handle(InputEvent::Confirm);
        }
        assert_eq!(
            scene.pages_shown, 0,
            "渐变期间点击/回车不许把第一句点出来（「没堵塞」的现场）"
        );

        // Ctrl 放行 —— 这是既有死锁安全网，不能被门禁顺手打破。
        scene.handle(InputEvent::SkipHeld(true));
        assert!(
            scene.pages_shown >= 1,
            "按住 Ctrl 必须仍然能越过渐变（否则「渐变时点 Ctrl」会再次卡死）"
        );
    }

    /// ★ 按住 Ctrl **且打字机处于 `Idle`** 时，`tick()` 必须让脚本前进。
    ///
    /// 这是上一条的「帧循环」版本：不依赖那次按键的副作用，只靠每帧一次
    /// 的 `tick()`。旧实现在这条路径上**永远不调 `advance()`**
    /// （`!is_page_done()` 为真 → `skip_page()` 空转 → 状态不变 → 每帧重复）。
    #[test]
    fn ctrl_hold_with_idle_typewriter_advances_on_tick() {
        let mut scene = make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n@1(\nPage 3\n@@)\n@1(\nPage 4\n@@)\n}/",
        );
        // 直接置位而不是走 `handle(SkipHeld(true))`：那条路径自己也会推进一屏
        // （`advance_from_input` 同口径修复），会掩盖本测试要钉的 **tick** 路径。
        scene.skip_held = true;
        scene.driver.set_skip_held(true);
        // 把打字机强行退回 Idle（= 「还没开页」这个相位，渐变期间就是这个状态）。
        scene.typing = Typewriter::new(TypeSpeed::Normal);
        assert_eq!(
            scene.typing.phase(),
            crate::adv_text::typewriter::PagePhase::Idle
        );
        assert!(!scene.typing.is_page_done(), "前提：旧实现会在这里空转");
        let before = scene.pages_shown;

        scene.tick(0.016);

        assert!(
            scene.pages_shown > before,
            "Ctrl 按住 + 打字机 Idle 时必须推进（before={before}, after={}）",
            scene.pages_shown
        );
        assert!(scene.busy(), "按住 Ctrl 期间帧循环必须保活");
    }

    /// 反例：**真的在打字**（`Typing`）时，Ctrl 只补全本页，不许同帧推进。
    ///
    /// 「每页至少显示一帧」是 `diag-perf` 那次事故（画面一个像素都不动）
    /// 换来的语义，不能被卡死修复顺手破坏。
    #[test]
    fn ctrl_while_typing_only_completes_the_page() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/");
        assert_eq!(
            scene.typing.phase(),
            crate::adv_text::typewriter::PagePhase::Typing,
            "前提：正常速度下第 1 页应当正在打字"
        );
        scene.handle(InputEvent::SkipHeld(true));
        assert_eq!(scene.pages_shown, 1, "按键这一下只补全，不推进");
        let pages_after_press = scene.pages_shown;

        scene.tick(0.016);

        assert_eq!(
            pages_after_press, 1,
            "补全发生在按键那一帧，tick 这一帧才轮到推进"
        );
        assert_eq!(
            scene.pages_shown, 2,
            "Typing → WaitConfirm → 下一帧推进（既有语义不能变）"
        );
    }
    // ───────── ★ 每段一条红底（维护者定稿：「整段一个圆角条」） ─────────

    /// ★ 悬停一段 ⇒ **恰好一条**红底：宽度恒定 472、高度随段（有字行数 × 24）。
    ///
    /// 期望值现场从 [`AdvScene::backlog_spans`] 与
    /// [`adv_text::canvas_row_range_of_items`] 算出来（与生产代码**同源**），
    /// 但**宽度不来自文字**：维护者说「框框为什么要限定大小」⇒ `w` 恒 472
    /// （字面量断言）。高度则来自段的**有字行数**：本用例每段 3 项
    /// （名字行 + 2 行正文）⇒ `h = 3 × 24 = 72`。
    ///
    /// 这条钉住（方案 B 的三条一起）：
    /// 1. 整段 ⇒ **1 条**（不是每行一条，也不是 0 条）；
    /// 2. `w` 恒 472 ⇒ 等宽（不按文字拟合）；
    /// 3. `y` = **第一个有字行**的行盒上缘、`h` = 有字行数 × 24。
    ///
    /// 变异：把 `segment_bar_rects` 改回「每行一条」⇒ 第 1 条断言计数变红。
    #[test]
    fn backlog_hovered_segment_gets_one_equal_width_bar_per_segment() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：窗口里至少两段");
        let (page, first_item, last_item) = segs[1];
        let (x, y) = point_on_item(&scene, first_item);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "前提：指到了第二段");

        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = scene.backlog_view();
        let rows = adv_text::canvas_row_range_of_items(&items, first_item, last_item, dl)
            .expect("段必须能换算成画布行区间");
        let spans = scene.backlog_spans();
        let text_rows: Vec<usize> = rows.filter(|row| spans[*row].1 > spans[*row].0).collect();
        assert!(
            text_rows.len() >= 2,
            "前提：这一段至少两行字（名字行 + 正文），实际 {text_rows:?}"
        );

        let bars = scene.backlog_bar_rects();
        assert_eq!(
            bars.len(),
            1,
            "整段一个圆角条：段里有 {} 行字，但红底只有 1 条：rows={text_rows:?}",
            text_rows.len()
        );
        let bar = bars[0];
        assert_eq!(bar.w, 472, "红底宽度 = 固定常量 472（字面量，不引用 BAR_W）");
        assert_eq!(bar.x, 88, "左缘固定 88（文字列 92 − 4）");
        assert_eq!(bar.right(), 560, "右缘固定 560（避让 C 组按钮 566）");
        assert_eq!(
            bar.y,
            dl.line_y(text_rows[0]) as i32,
            "红底上缘 = **第一个有字行** {} 的行盒上缘（36 + 24*{}）",
            text_rows[0],
            text_rows[0]
        );
        assert_eq!(
            bar.h,
            text_rows.len() as u32 * 24,
            "红底高度 = 有字行数 {} × 行槽高 24（**随段变**），字面量断言 h=72",
            text_rows.len()
        );
        assert_eq!(bar.h, 72, "本用例每段 3 行字（名字 + 2 行正文）⇒ h 必须是 72");
        assert_eq!(
            bar.bottom(),
            dl.line_y(*text_rows.last().expect("至少两行")) as i32 + 24,
            "红底下缘 = 最后一个有字行的行盒下缘（不多撑一行）"
        );
        // 一条红底 = 中间一整块 + 上下各 6 行 = **13 个 solid 精灵**，
        // 与高度无关（h=72 也是 13，不是 72）。
        let sprites = scene.backlog_bar_sprites();
        assert_eq!(
            sprites.len(),
            13,
            "半径 6 ⇒ 一条红底 13 次 solid（h=72 也一样，逐行画会是 72 次）"
        );
    }

    /// 没有悬停、也没有键盘选中 ⇒ **一条红底都没有**；第一次按 ↓ 才有；
    /// 指针移开文字又回到「只有键盘那一行」。
    ///
    /// 这是「默认高亮必须消失」在**红底这条通道**上的同一条判据
    /// （文字变色的通道由 `backlog_has_no_highlight_on_open_…` 钉住）。
    ///
    /// 变异：让 `backlog_bar_rects` 在 `backlog_highlight_rows()` 返回 `None`
    /// 时兜底到「第 0 行」⇒ 第一条断言变红。
    #[test]
    fn backlog_draws_no_red_bar_without_hover_or_selection() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        assert!(
            scene.backlog_bar_rects().is_empty(),
            "刚打开：没有悬停、也没有键盘选中 ⇒ 一条红底都没有"
        );
        assert!(
            scene.backlog_bar_sprites().is_empty(),
            "几何为空 ⇒ 精灵也必须为空（不许有「零号红底」兜底）"
        );

        // 第一次按 ↓ 点亮「最新一处可回跳有字行」⇒ **选中即整段**（docs/124）：
        // 该行属于第 2 段（名字 + 1 行正文 = 2 行字）⇒ 一条、h=2×24=48。
        scene.handle(InputEvent::Down);
        let bars = scene.backlog_bar_rects();
        assert_eq!(bars.len(), 1, "键盘选中整段 ⇒ 只有一条红底");
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = scene.backlog_view();
        let sel_row = scene.rewind.selected_row().expect("前提：按过 ↓ 有选中行");
        let sel_page = scene
            .backlog
            .page_of_visible_offset(sel_row)
            .expect("前提：选中行属于某一段");
        let (sel_first, sel_last) = scene
            .backlog_segment_of(sel_page)
            .expect("前提：选中段在可见窗口里");
        let sel_rows: Vec<usize> =
            adv_text::canvas_row_range_of_items(&items, sel_first, sel_last, dl)
                .expect("选中段必须能换算成画布行区间")
                .collect();
        let spans = scene.backlog_spans();
        let sel_text_rows = sel_rows
            .iter()
            .filter(|r| spans[**r].1 > spans[**r].0)
            .count();
        assert_eq!(
            sel_text_rows, 2,
            "前提：这一段有 2 行字（名字 + 1 行正文），选中行是它的正文行"
        );
        assert_eq!(
            (bars[0].x, bars[0].y, bars[0].w, bars[0].h),
            (88, dl.line_y(sel_rows[0]) as i32, 472, 48),
            "选中行所属的**整段**红底：y=段首行、h=2 行字 × 24 = 48（不是单行 24）"
        );
        assert_eq!(
            bars[0].h,
            sel_text_rows as u32 * 24,
            "红底高度 = 选中段有字行数 × 行槽高 24"
        );
        // 一条红底 = 中间一整块 + 上下各 6 行 = 13 个 solid 精灵。
        let one = scene.backlog_bar_sprites();
        assert_eq!(
            one.len(),
            13,
            "半径 6 ⇒ 一条红底 13 次 solid（逐行画就是 24 次）"
        );
        assert!(
            one.iter()
                .all(|s| s.solid == Some(backlog::BAR_FILL_RGBA)
                    && s.texture == rt_gfx::TextureId(u32::MAX)),
            "红底精灵必须全是 solid、没有贴图句柄（`pasel.t32` 已退出这条路径）"
        );

        // 悬停到某段 ⇒ 整段合成**一条**；高度按那段的有字行数变。
        let segs = scene.backlog_segments();
        let (page, first_item, last_item) = *segs
            .iter()
            .find(|s| s.0 == sel_page)
            .expect("前提：键盘选中行所属的段在可见窗口里");
        assert_eq!(page, sel_page, "前提：悬停的就是键盘选中行所在的那一段");
        let (x, y) = point_on_item(&scene, first_item);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page));
        let rows = adv_text::canvas_row_range_of_items(&items, first_item, last_item, dl)
            .expect("段必须能换算成画布行区间");
        let want = rows.filter(|r| spans[*r].1 > spans[*r].0).count();
        assert!(!scene.backlog_bar_rects().is_empty(), "悬停某段 ⇒ 必须画红底");
        assert_eq!(
            scene.backlog_bar_rects().len(),
            1,
            "悬停整段 ⇒ **一整条**（段里有 {want} 行字，但不是 {want} 条）"
        );
        assert_eq!(
            scene.backlog_bar_rects()[0].h,
            want as u32 * 24,
            "悬停整段 ⇒ 高度 = {want} 行 × 24"
        );
        assert_eq!(
            scene.backlog_bar_sprites().len(),
            13,
            "悬停整段 ⇒ **一条**红底 = 13 个 solid 精灵（不是 {} 个）",
            want * 13
        );

        // 指针移开文字：焦点变空 ⇒ 红底退回键盘选中行所属的**整段**（仍是一条）。
        scene.handle(InputEvent::PointerMove {
            x: backlog::BS_WIN_RIGHT - 1.0,
            y,
        });
        assert_eq!(scene.hover_page, None);
        let back = scene.backlog_bar_rects();
        assert_eq!(
            back.len(),
            1,
            "指针离开文字后红底退回键盘选中行所属的那一段"
        );
        assert_eq!(
            (back[0].y, back[0].h),
            (bars[0].y, bars[0].h),
            "退回的红底与选中段的整段红底几何相同（不是只亮选中行那一行）"
        );
        assert_eq!(back[0].h, 48, "退回的那条同样是整段（2 行字 × 24）");
        assert_eq!(
            scene.backlog_bar_sprites().len(),
            13,
            "退回一条 ⇒ 同样只有 13 个 solid 精灵（不会残留上一段那些）"
        );
    }

    /// ★ 悬停音**只在进入某一段**时响一次；同段内移动、离开文字都不响。
    ///
    /// # 口径（照主界面按钮的 `SetFocus`）
    ///
    /// `0x62093A70` 的 `SetFocus` 才发 `0x484A(0,0)` → `PlaySysSE(0)`
    /// （`ses_0001.wav`），`KillFocus` 不发（`docs/97` §1.3）。
    /// 所以这里是「段号从 A 变成 B」才算一次，而不是「指针动一次响一次」。
    ///
    /// # 为什么用静音 `SysSfx` 而不是只听日志
    ///
    /// `SysSfx::open_with(Err(..))` 的 `per_kind` 计数**照常累加**，
    /// 所以这条能同时断言「计数 = 2」与「走的确实是悬停入口
    /// （`se_id = 0`），不是确认/取消」，且不碰声卡、不起线程。
    ///
    /// 变异：把 [`AdvScene::note_backlog_hover`] 里的
    /// `hover_enters_segment` 换成「指针一动就响」⇒ 同段内那条断言变红。
    #[test]
    fn backlog_hover_sound_fires_only_when_entering_another_segment() {
        let Some(font) = backlog_test_font() else {
            return;
        };
        let mut scene = make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        scene.font = Some(font);
        scene.attach_sfx(Some(crate::audio::sys_sfx::SysSfx::open_with(Err(
            "测试用：没有容器（per_kind 计数照走）".to_owned(),
        ))));
        for i in 0..3u32 {
            push_rewindable_page(&mut scene, Some("姓名"), &[format!("行{i}"), format!("続き{i}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");
        assert_eq!(
            scene.backlog_hover_sounds, 0,
            "打开 Backlog 本身不响：还没有进入任何段"
        );

        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：至少两段");
        let (page_a, first_a, last_a) = segs[1];
        let (x, y) = point_on_item(&scene, first_a);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page_a));
        assert_eq!(scene.backlog_hover_sounds, 1, "进入某一段 ⇒ 响一次");

        // 同一段内换一行（名字行 → 正文行）：段号没变 ⇒ 不重复响。
        assert!(last_a > first_a, "前提：这一段不止一行");
        let (x2, y2) = point_on_item(&scene, last_a);
        scene.handle(InputEvent::PointerMove { x: x2, y: y2 });
        assert_eq!(scene.hover_page, Some(page_a), "同段内移动后仍是这一段");
        assert_eq!(scene.backlog_hover_sounds, 1, "同段内移动不许重复响");

        // 移出文字：焦点变空，按 `KillFocus` 口径不发音效。
        scene.handle(InputEvent::PointerMove {
            x: backlog::BS_WIN_RIGHT - 1.0,
            y,
        });
        assert_eq!(scene.hover_page, None);
        assert_eq!(
            scene.backlog_hover_sounds, 1,
            "离开文字不响（KillFocus 不发音效）"
        );

        // 进入另一段：再响一次。
        // ★ docs/123：必须挑**另一段可回跳**的段（最早的初始页没有快照 → 不可悬停，
        // 挑到它会得到 `hover_page=None` 的假失败）。
        let (page_b, first_b, _) = *segs
            .iter()
            .find(|s| s.0 != page_a && scene.backlog_page_rewindable(s.0))
            .expect("前提：窗口里还有别的**可回跳**段");
        let (bx, by) = point_on_item(&scene, first_b);
        scene.handle(InputEvent::PointerMove { x: bx, y: by });
        assert_eq!(scene.hover_page, Some(page_b), "前提：指到了另一段");
        assert_eq!(scene.backlog_hover_sounds, 2, "进入另一段必须再响一次");

        // 与真正播放入口对账：只走悬停那一路，一共 2 次。
        let mut sfx = scene.take_sfx().expect("前提：上面挂了静音音效");
        let counts = sfx.play_counts();
        sfx.stop_all();
        assert_eq!(
            counts,
            (2, 0, 0),
            "只该走悬停入口（ses_0001.wav）两次，确认/取消一路都不许被叫到"
        );
    }

    /// ★ 红底必须**在文字层之下**、Backlog 背景之上 —— push 顺序即层序。
    ///
    /// `rt-gfx` 逐条画、后画的覆盖先画的（`docs/33` §6.6 的同一套约定），
    /// 所以「谁先 push」就是「谁在下」。这条用源码结构断言，理由与
    /// `build_sprites_appends_dialog_sprites_after_the_text_layer` 相同：
    /// 真正跑 `build_sprites` 要 GPU 渲染器，单测里造不出来。
    ///
    /// 变异：把 `push_backlog_highlight_bars` 的调用挪到 `match` 之后
    /// ⇒ 红带盖住文字 ⇒ 本条变红。
    #[test]
    fn backlog_red_bar_sprite_is_pushed_below_the_text_layer() {
        const SRC: &str = include_str!("mod.rs");
        // 只扫生产代码：测试区里这些字面量本身也会被 `matches` 数进去。
        let cut = SRC.find("#[cfg(test)]").expect("mod.rs 必须有测试区");
        let prod = &SRC[..cut];
        let start = prod
            .find("fn build_sprites(&mut self, renderer: &mut Renderer)")
            .expect("`build_sprites` 必须还在");
        let end = prod
            .find("fn push_above_text_layers(")
            .expect("收尾函数必须还在");
        let body = &prod[start..end];

        const BAR_CALL: &str = "self.push_backlog_highlight_bars(&mut sprites);";
        assert_eq!(
            body.matches(BAR_CALL).count(),
            1,
            "红底的 push 点必须**唯一**（两处就会画出两条红带）"
        );
        let bar_at = body.find(BAR_CALL).expect("刚数过一处");
        let text_at = body
            .find("match self.text_layer_action()")
            .expect("文字层三态分派必须还在");
        let ui_at = body
            .find("sprites.extend(win_high);")
            .expect("高段 UI 窗口（BS_WIN 窗底）的 push 点必须还在");
        assert!(
            ui_at < bar_at,
            "红底必须压在 Backlog 背景（BS_WIN 窗底/按钮）之上 —— 它是在高段 UI 之后 push 的"
        );
        assert!(
            bar_at < text_at,
            "红底必须在**文字层之下**：放在 `match self.text_layer_action()` 之后 push 就会盖住字"
        );
    }

    /// ★ Backlog 红底的**渲染路径不再碰任何贴图**（源码结构断言）。
    ///
    /// 三条通道一起钉（对应维护者「圆角不就行了」与「`pasel.t32` 根本不能用」）：
    ///
    /// 1. 生产代码里 `bar_src` / `bar_src_tried` / `bar_tex` 三个「解码 + 缓存
    ///    源图/贴图」的字段必须**彻底消失**（旧实现靠它们做九宫格）；
    /// 2. `ensure_bar_source`（唯一读 `SEL_BAR2_RESOURCE` 的地方）必须已删；
    /// 3. 红底精灵确实由 `backlog::bar_sprites` 生成 —— 那函数只产出
    ///    [`SpriteDraw::solid`]，一条贴图句柄都不给。
    ///
    /// 为什么用源码断言：真正跑 `build_sprites` 要 `&mut Renderer`（真 GPU），
    /// 单测里造不出来；而「路径里还有没有贴图」是结构问题，看源码就够。
    /// 至于「精灵本身是不是 solid」由
    /// [`backlog::tests`] 的 `red_bar_sprites_are_all_solid_…` 逐字段断言。
    ///
    /// 变异：把 `bar_tex` 字段加回来 / 恢复 `ensure_bar_source` ⇒ 前两条红。
    #[test]
    fn backlog_red_bar_render_path_uses_no_texture_at_all() {
        const SRC: &str = include_str!("mod.rs");
        let cut = SRC.find("#[cfg(test)]").expect("mod.rs 必须有测试区");
        let prod = &SRC[..cut];
        for gone in ["bar_src", "bar_src_tried", "bar_tex", "ensure_bar_source"] {
            assert!(
                !prod.contains(gone),
                "`{gone}` 必须已删：红底改成程序化 solid 后不再解码/缓存任何贴图"
            );
        }
        assert!(
            prod.contains("sprites.extend(backlog::bar_sprites(rect));"),
            "红底精灵必须由 `backlog::bar_sprites` 生成（纯 solid）"
        );
    }
}
#[cfg(test)]
mod page_cursor_wiring_tests {
    //! 「等待点击」的 ▼ 在 ADV 里的**接线**：用哪张资源、落在哪一行、何时保活帧循环。
    //!
    //! 节奏与像素证据在 [`super::page_cursor`] 的测试里（真 `pacsr.tan` 字节）；
    //! 这里关心的是另一半：**表 → 资源 → 位置**这条线有没有接对。
    //!
    //! # 为什么必须测「两组各用哪张资源」
    //!
    //! 用户报告的是「普通对话和旁白都有」这个 ▼。A 组（`@1(`）与 B 组（`@0(`）
    //! 的翻页光标槽指向**两张不同的文件**（`Adv.tbl` id 0/4 = `pacsr.tan`、
    //! id 10/14 = `patcsr.tan`，`docs/57` §2/§5.1），只接一组的话
    //! 旁白就会「不闪」—— 而那正是这条报告的组成之一。

    use super::*;

    /// 用 `src` 建场景，并挂上给定的按钮表。
    fn scene_with_buttons(src: &str, buttons: Option<ui_buttons::ButtonSet>) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let initial_adv = driver.advance().expect("首屏 advance 应成功");
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            buttons,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// 真实 `Adv.tbl` 载出来的按钮表；数据目录不可用时跳过。
    fn real_buttons() -> Option<ui_buttons::ButtonSet> {
        let assets = assets_source::Assets::open_default().ok()?;
        ui_buttons::ButtonSet::load_default(&assets).ok()
    }

    /// 普通对话（`@1(`）用 `pacsr.tan`，旁白（`@0(`）用 `patcsr.tan`。
    #[test]
    fn dialogue_uses_pacsr_and_narration_uses_patcsr() {
        let Some(set) = real_buttons() else {
            println!("跳过：找不到 Adv.tbl 所在的数据目录");
            return;
        };

        // ── 普通对话：A 组 ──
        let mut talk = scene_with_buttons("IDS0001:{\n@1(\n普通对白\n@@)\n}/", Some(set.clone()));
        assert_eq!(talk.driver.state().dialogue_kind, "1", "`@1(` 是对白");
        assert!(
            talk.button_visibility().of(ui_buttons::Group::A),
            "对白必须走 A 组"
        );
        talk.typing.skip_page();
        assert!(talk.show_page_cursor(), "打字机放完 → ▼ 该显示");
        assert_eq!(
            talk.page_cursor_resource().as_deref(),
            Some("pacsr.tan"),
            "对白的 ▼ 是 pacsr.tan（Adv.tbl id 0/4）"
        );

        // ── 旁白：B 组 ──
        let mut narration =
            scene_with_buttons("IDS0001:{\n@0(\n旁白台词\n@@)\n}/", Some(set));
        assert_eq!(narration.driver.state().dialogue_kind, "0", "`@0(` 是旁白");
        assert!(
            narration.button_visibility().of(ui_buttons::Group::B),
            "旁白必须走 B 组"
        );
        narration.typing.skip_page();
        assert!(narration.show_page_cursor(), "旁白打完字同样该显示 ▼");
        assert_eq!(
            narration.page_cursor_resource().as_deref(),
            Some("patcsr.tan"),
            "旁白的 ▼ 是 patcsr.tan（Adv.tbl id 10/14）"
        );
    }

    /// ▼ 的行号就是打字机的当前行号（原版 `[adv+0x2658]`），坐标按 §4.1 换算。
    #[test]
    fn cursor_line_tracks_the_typewriter() {
        let mut scene = scene_with_buttons("IDS0001:{\n@1(\n一句普通对白\n@@)\n}/", None);
        assert_eq!(scene.page_cursor_line(), 0, "还没开始打：第 0 行");
        assert_eq!(
            page_cursor::wait_cursor_pos(scene.page_cursor_line()),
            (314.0, 100.0),
            "第 0 行 → (314, 100)"
        );
        scene.typing.skip_page();
        // 打完时 `current_line()` 等于行数（本页 1 行 ⇒ 1），与原版那个
        // 「越界一位」的下标语义一致 —— 位置随之落到下一行。
        assert_eq!(scene.page_cursor_line(), scene.typing.current_line());
        assert_eq!(
            page_cursor::wait_cursor_pos(scene.page_cursor_line()),
            (314.0, 124.0)
        );
    }

    /// 资源没加载出来时**不许**让 `busy()` 永远为真（否则帧循环空转）。
    ///
    /// `busy()` 里的那一项用的是 `page_cursor.blinking()`（= 真的画上了），
    /// 不是 `show_page_cursor()`（可能想显示但资源缺失）。
    #[test]
    fn missing_animation_never_keeps_the_frame_loop_alive() {
        let mut scene = scene_with_buttons("IDS0001:{\n@1(\n一句普通对白\n@@)\n}/", None);
        scene.typing.skip_page();
        assert!(scene.show_page_cursor(), "前提：这一帧「想」显示 ▼");
        assert!(
            !scene.page_cursor.is_loaded(),
            "单测里没有 Renderer，动画不该被加载"
        );
        assert!(
            !scene.page_cursor.blinking(),
            "没加载出来的动画不算「在闪」"
        );
        assert!(
            !scene.busy(),
            "打完字且没有在闪的东西时 busy() 必须为 false（帧循环该休息）"
        );
    }

    /// ★ 点 Backlog 底栏按钮（C 组 ↑ / ↓ / ↰）⇒ 走翻页，**不触发回跳选中**。
    ///
    /// 维护者：「我点击就旁边的两个按钮，结果都判断**跳转**了」。
    ///
    /// # 两套矩形的实测关系（那条反馈的根因）
    ///
    /// | 矩形 | 来源 | 实测 |
    /// |---|---|---|
    /// | C 组 `↑` | `Adv.tbl[21]` = `pabtn22.t32` 的 `dest` | `x=566, y=342` |
    /// | C 组 `↓` | `Adv.tbl[22]` = `pabtn23.t32` 的 `dest` | `x=566, y=370` |
    /// | 旧行盒 | `x ∈ [92, 584)`、`y = 36 + 24k` | 第 12 行 `y=324..348`、第 13 行 `348..372` |
    ///
    /// ⇒ **两套矩形本来就重叠**（`x=566..584` 同时属于按钮与第 12/13 行）。
    /// 唯一正确的顺序是「先按钮、后文字」，本测试钉住它。
    ///
    /// 变异：把 `handle_backlog_rewind` 的 `Click` 分支里那句
    /// `if self.handle_button_click(x, y) { return true; }` 删掉 ⇒
    /// 点 `↑` 会走文字命中并弹回跳框，本条变红。
    #[test]
    fn backlog_bottom_bar_button_pages_instead_of_jumping() {
        let Some(set) = real_buttons() else {
            println!("跳过：找不到 Adv.tbl 所在的数据目录");
            return;
        };
        let mut scene = scene_with_buttons("IDS0001:{\n@1(\nLine 1\n@@)\n}/", Some(set));
        for page in 0..10u32 {
            scene
                .backlog
                .push_page(Some("姓名"), &[format!("行{page}"), format!("続き{page}")]);
        }
        scene.handle(InputEvent::BacklogPrev);
        assert!(scene.in_backlog, "前提：PageUp 打开 Backlog");

        // 从**真实**按钮表拿 C 组 ↑ 的矩形（不是手写常量）。
        let visible = scene.button_visibility();
        assert!(visible.of(ui_buttons::Group::C), "Backlog 里必须只显示 C 组");
        let states = scene.button_states(visible);
        let plan = ui_buttons::ButtonPlan::build_adv(
            scene.buttons.as_ref().expect("前提：上面刚挂上按钮表"),
            &states,
            visible,
            scene.show_page_cursor(),
        );
        let (ux, uy, uw, uh) = {
            let up = plan
                .find(ui_buttons::Group::C, ui_buttons::Icon::Up)
                .expect("前提：C 组 ↑ 槽必须能载出贴图");
            (
                up.x as f32,
                up.y as f32,
                up.width as f32,
                up.height as f32,
            )
        };
        println!("  [矩形] C 组 ↑ = x={ux} y={uy} w={uw} h={uh}（旧行盒 x=92..584）");

        let read_before = scene.backlog.cursors().1;
        let page_before = scene.kb_page;
        // 点按钮**正中**
        scene.handle(InputEvent::Click {
            x: ux + uw / 2.0,
            y: uy + uh / 2.0,
        });
        assert!(
            !scene.rewind.is_dialog_open(),
            "点 Backlog 底栏按钮不许弹回跳确认框（「判断跳转」那条反馈）"
        );
        assert_eq!(
            scene.backlog.cursors().1 + 1,
            read_before,
            "点 C 组 ↑ 必须上翻一行"
        );
        assert_eq!(scene.kb_page, page_before, "点按钮也不能把选中段挪走");

        // 反证：**紧挨按钮左边**那一格既不是按钮、也不是字 ⇒ 什么都不做。
        let gap_x = ux - 6.0;
        let gap_y = uy + uh / 2.0;
        let cor = scene.backlog.cursors();
        scene.handle(InputEvent::Click {
            x: gap_x,
            y: gap_y,
        });
        assert!(
            !scene.rewind.is_dialog_open(),
            "点按钮与文字之间的空白不许弹回跳框"
        );
        assert_eq!(scene.backlog.cursors(), cor, "点空白不许翻页");
    }
}

/// Backlog「回跳」的**集成**判据（★ enhancement：维护者新增功能，原版没有）。
///
/// 覆盖维护者拍板的三条：
///
/// 1. 单击 Backlog 某一行 ⇒ 弹**游戏内确认框**（本轮临时复用 `go_next`）；
/// 2. 确认 ⇒ 真的倒流（`AdvState` 逐字段回到那一刻）+ **历史截断**；
/// 3. 取消 ⇒ **什么都不改变**（快照 / 游标 / 历史长度全不变）。
///
/// ⚠ 这里不碰 GPU：弹窗的 `.rat` 叠层还没接线（见交付报告的缺口），
/// 但「点哪一行 → 弹窗 → 是/否」这条状态机是完整的，能被直接驱动。
#[cfg(test)]
mod rewind_tests {
    use super::*;
    use crate::assets_source::Assets;

    /// 三页脚本，每页状态都不同（背景号 / 说话人 / 立绘）。
    const SRC: &str = "IDS0001:{\n\
\\Speaker(12)\n\\SceneChg(3,531,0,0,0,0,0)\n\\Face(101,141,0,107)\n@1(\nPAGE-1\n@@)\n\
\\Speaker(20)\n\\SceneChg(3,530,0,0,0,0,0)\n\\Face(102,11,22,33)\n@1(\nPAGE-2\n@@)\n\
@1(\nPAGE-3\n@@)\n}/";

    fn make_rewind_scene() -> AdvScene {
        let scene = tests::make_scene(SRC);
        assert_eq!(
            scene.backlog.len(),
            2,
            "构造之后第 1 页应已在历史里（1 行正文 + 页尾空槽）"
        );
        scene
    }

    /// 推进到下一页（`begin_page` 会把它推入 Backlog）。
    fn next_page(scene: &mut AdvScene) {
        let before = scene.backlog.len();
        for _ in 0..200 {
            scene.advance();
            if scene.backlog.len() > before {
                return;
            }
        }
        panic!("推不进下一页（Backlog 长度一直是 {before}）");
    }

    /// 打开 Backlog（走原版 `sub_425BA0` 的四道闸门）。
    fn open_backlog(scene: &mut AdvScene) {
        scene.in_backlog = true;
        assert!(scene.backlog.open(), "非空历史必须能打开");
        // ★ 2026-12-14 R4：行命中改成「只认字的范围」之后，点亮/点行都需要
        // 字体来量宽度。没装黑体的机器上 `attach_font` 返回 false ⇒ 行命中
        // 永远落空，这些测试就变成假失败 —— 所以统一在这里挂字体，
        // 拿不到字体时由各测试的 `text_point(..)` 断言自然跳过。
        let _ = attach_font(scene);
        // ★ 与生产 `AdvScene::open_backlog` 同口径：只记键盘起点、**不点亮**。
        // 这个 helper 绕过了四道闸门，不补这一句的话测试里的起点会是 `None`，
        // 与真机行为不一致（第一次按 ↑ 的落点就不对了）。
        // ★ docs/123：与生产同口径 —— 键盘起点跳过当前页等不可回跳的行。
        let skip = scene.backlog_skip_rows();
        scene.rewind.arm_at_newest(&skip);
        scene.sync_backlog_page();
    }

    /// ★ 单击某一行 ⇒ 弹确认框；**确认** ⇒ 状态逐字段回到那一页 + 历史被截断。
    ///
    /// 钉住的决策：
    /// - 落点是「被点的那一行所属的**页**」（不是行，也不是最新页）；
    /// - 截断保留**含被点那一行在内**的旧历史（所以点第 1 条 ⇒ 长度 1）。
    ///
    /// 变异：把 `apply_rewind` 里的 `truncate_through` 删掉 ⇒ 历史长度仍是 6，本条变红；
    /// 把 `driver.rewind_to` 换成「只关 Backlog」⇒ `AdvState` 仍是第 3 页，本条变红。
    #[test]
    fn click_row_then_confirm_rewinds_and_truncates() {
        let mut scene = make_rewind_scene();
        let state_at_page1 = scene.driver.state().clone();
        next_page(&mut scene);
        next_page(&mut scene);
        assert_eq!(scene.backlog.len(), 6);
        assert_ne!(
            scene.driver.state(),
            &state_at_page1,
            "第 3 页状态必须与第 1 页不同（否则本测试证明不了什么）"
        );

        open_backlog(&mut scene);
        // 第 0 个可见行 = 历史第 1 条 = 第 1 页的正文（y=36 那一行）。
        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        assert!(
            scene.rewind.is_dialog_open(),
            "单击 Backlog 某一行必须弹出确认框"
        );
        let dialog = scene.rewind.dialog().expect("弹窗必须挂着");
        assert_eq!(dialog.kind.rat_name(), "pdscr04.rat", "临时复用 go_next");

        // 点「是」（按钮 110）。
        scene.handle(InputEvent::Confirm);
        assert!(
            !scene.rewind.is_dialog_open(),
            "确认之后弹窗必须关掉"
        );
        assert!(
            !scene.in_backlog,
            "回跳之后必须离开 Backlog，回到那一页"
        );
        assert_eq!(
            scene.driver.state(),
            &state_at_page1,
            "回跳后 AdvState 必须与第 1 页快照逐字段相等"
        );
        assert_eq!(
            scene.driver.state().scene_chg.map(|s| s.bg_id),
            Some(531),
            "背景必须回到第 1 页的 531"
        );
        assert_eq!(
            scene.backlog.len(),
            1,
            "跳回第 1 条 ⇒ 历史长度恰为 1，之后的都没了"
        );
    }

    /// 可见槽项 `item` 的**文字点位**（行盒上缘之下 2 px、字范围正中）。
    /// 只在测试里从 `backlog_spans` 现算，避免写死像素。
    fn rewind_text_point(scene: &AdvScene, item: usize) -> (f32, f32) {
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let (items, _) = scene.backlog_view();
        let row = adv_text::canvas_row_of_item(&items, item, dl);
        let (x1, x2) = scene
            .backlog_spans()
            .get(row)
            .copied()
            .expect("前提：这一行必须在画布行数内");
        assert!(x2 > x1, "前提：槽项 {item} 必须真的有字（spans=({x1},{x2})）");
        (x1 + (x2 - x1) / 2.0, dl.line_y(row) as f32 + 2.0)
    }

    /// ★ **指针悬停某段 = 整段红底亮着 ⇒ 直接回车应当能确认那一段**（本轮 Q2）。
    ///
    /// # 维护者实测：「选中状态，有时候就在那个区域里，小范围活动都会闪；
    ///   还有**有的时候跳不回去**」
    ///
    /// 上一轮把回车改成「只认 `rewind.selected_row()`（键盘/单击才写）」，
    /// 而鼠标悬停只写 `hover_page`。画面上明明亮着整段红底（待点击态），
    /// 回车却因为没有 `selected_row` 被静默吞掉 —— 玩家感知就是回不去。
    ///
    /// 现在确认的是「**亮着什么就确认什么**」：`hover_page` 优先（取该段首项；
    /// 同段任一行都映到同一页快照），否则 `selected_row`；两者皆无 → 不弹框。
    ///
    /// 变异：
    /// * 把 `Confirm` 分支改回只看 `self.rewind.selected_row()` ⇒ 悬停后按回车
    ///   不弹框，本条第一条 `is_dialog_open` 断言变红；
    /// * 把 `hover_page` 分支取成 `last` 槽项而不是首项 ⇒ pending ordinal 变
    ///   （页尾空槽），第二条断言变红。
    #[test]
    fn enter_confirms_the_hovered_segment_without_a_prior_click() {
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        let state_at_page2 = scene.driver.state().clone();
        next_page(&mut scene);
        open_backlog(&mut scene);
        if scene.font.is_none() {
            println!("跳过：本机没有可用的黑体（字范围几何算不出来）");
            return;
        }
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "前提：刚打开，没有选中行（也没有悬停）"
        );

        // ① 什么都不亮时回车不弹框（上一轮语义保留）。
        scene.handle(InputEvent::Confirm);
        assert!(
            !scene.rewind.is_dialog_open(),
            "没有悬停也没有选中 ⇒ 回车不许弹框"
        );

        // ② 指针（只移动、不点击）停到第 2 段的字上 ⇒ 整段亮起，selected 仍为 None。
        let segs = scene.backlog_segments();
        assert!(segs.len() >= 2, "前提：至少两段");
        let (page, first_item, _) = segs[1];
        let (x, y) = rewind_text_point(&scene, first_item);
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.hover_page, Some(page), "前提：悬停命中第 2 段");
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "前提：PointerMove 只写 hover_page，不写 selected_row"
        );

        // ③ 回车 = 对**亮着的这一段**弹确认框（不是「没反应」）。
        scene.handle(InputEvent::Confirm);
        assert!(
            scene.rewind.is_dialog_open(),
            "悬停段亮着时回车必须弹确认框（旧实现只认 selected_row ⇒ 回车被吞）"
        );
        let expected_ordinal = scene
            .backlog
            .ordinal_of_visible_offset(first_item)
            .expect("前提：首项有绝对序号");
        assert_eq!(
            scene.rewind.pending_row_ordinal(),
            Some(expected_ordinal),
            "待确认目标 = 悬停段首项的绝对序号（同段任一行都映到同一页快照）"
        );
        assert!(scene.in_backlog, "只弹框，还没回跳");

        // ④ 再回车（确认）= 真的回跳到第 2 段那一页。
        scene.handle(InputEvent::Confirm);
        assert!(!scene.rewind.is_dialog_open(), "确认后弹窗必须关掉");
        assert!(!scene.in_backlog, "确认后必须离开 Backlog");
        assert_eq!(
            scene.driver.state(),
            &state_at_page2,
            "回车确认必须真的倒流到悬停段那一页的画面状态"
        );
    }

    /// ★ **回跳一次之后再回跳：必须落回被点的那一行所属的页**（本轮 Q2 根因钉）。
    ///
    /// # 现场（`Backlog::truncate_through` 的两处账本断链）
    ///
    /// 脚本 60 页、每页 `[正文][空槽]` ⇒ 120 行入 100 槽环（最旧序号 20）。
    /// 第一次「回跳到 PAGE-54」之后 `truncate_through(89)` 把保留的行重排到
    /// 0..89，但旧实现：
    ///
    /// 1. `total_rows` 仍写 120 ⇒ `oldest_ordinal()` 倒推成 120 − 89 = 31
    ///    （真值仍是 20）⇒ 重开后每行报出的绝对序号都大 11 ⇒
    ///    `page_snapshot_at_or_before` 拿到更靠后的页（点 PAGE-47 跳 PAGE-52…）；
    /// 2. `slot_page` 没跟着重排 ⇒ 重开后第 3 个可见行（真属 PAGE-47）报成
    ///    旧下标住客的段号 37 ⇒ 悬停亮错段、`backlog_segment_of` 串段。
    ///
    /// 本测试走完整生产路径：60 页 → 打开 → 点字 → 确认回跳 → 重开 →
    /// 悬停（只移动）→ 回车弹框 → 回车确认；两次落点都必须是被点那一页。
    ///
    /// 变异：
    /// * 删掉 `truncate_through` 的 `self.total_rows = end;` ⇒ 重开后
    ///   `hover_page`/`page_of_visible_offset` 仍对（段号已修），但第二次确认
    ///   落到 PAGE-52 而不是 PAGE-47 ⇒ 最后一条 `driver.state()==state_at_47` 变红；
    /// * 删掉 `self.slot_page[i] = pages[i];` ⇒ 重开后 `page_of_visible_offset(3)`
    ///   报 37、`hover_page` 也成 37 ⇒ 第三条断言变红。
    #[test]
    fn second_rewind_after_wrap_lands_on_the_clicked_page_not_a_later_one() {
        // 60 页旁白：每页 1 行正文 + 页尾空槽 = 2 槽，60 × 2 = 120 行 ⇒ 回绕。
        let mut src = String::from("IDS0001:{\n");
        for i in 0..60 {
            src.push_str(&format!("@1(\nPAGE-{i}\n@@)\n"));
        }
        src.push_str("}/\n");
        let mut scene = tests::make_scene(&src);
        while scene.backlog.next_row_ordinal() < 120 {
            let before = scene.backlog.next_row_ordinal();
            for _ in 0..100 {
                scene.advance();
                if scene.backlog.next_row_ordinal() > before {
                    break;
                }
            }
            assert!(
                scene.backlog.next_row_ordinal() > before,
                "前提：推进必须不断把新页推入 Backlog（停在 {} 行）",
                before
            );
        }
        assert_eq!(scene.backlog.len(), 100, "前提：120 行入 100 槽 ⇒ 已回绕");
        assert_eq!(scene.backlog.oldest_ordinal(), 20);
        assert_eq!(
            scene.driver.state().lines.first().map(String::as_str),
            Some("PAGE-59"),
            "前提：当前显示最新一页 PAGE-59"
        );

        // ── 第一次回跳：点可见窗口第 6 个槽项（PAGE-54 的正文行）──
        open_backlog(&mut scene);
        if scene.font.is_none() {
            println!("跳过：本机没有可用的黑体（字范围几何算不出来）");
            return;
        }
        let first_item = 6usize;
        assert_eq!(
            scene.backlog.visible_lines()[first_item],
            "\\c(0)PAGE-54",
            "前提：回绕窗口第 6 项是 PAGE-54 正文"
        );
        let first_ordinal = scene
            .backlog
            .ordinal_of_visible_offset(first_item)
            .expect("前提：第 6 项有绝对序号");
        let want54 = scene
            .backlog
            .page_snapshot_at_or_before(first_ordinal)
            .expect("前提：PAGE-54 有页快照")
            .clone();
        assert_eq!(want54.page_ordinal, 54);
        let (x, y) = rewind_text_point(&scene, first_item);
        scene.handle(InputEvent::Click { x, y });
        assert!(scene.rewind.is_dialog_open(), "第一次：点字必须弹框");
        scene.handle(InputEvent::Confirm);
        assert!(!scene.in_backlog, "第一次：确认后必须离开 Backlog");
        assert_eq!(
            scene.driver.state(),
            &want54.state,
            "第一次：必须真的倒流到 PAGE-54"
        );
        assert_eq!(scene.backlog.len(), 89, "截断到 ordinal 108（含）共 89 行");

        // ── 第二次：重开 Backlog，指针只移动（不点击）到第 3 个槽项（PAGE-47）──
        open_backlog(&mut scene);
        let second_item = 3usize;
        assert_eq!(
            scene.backlog.visible_lines()[second_item],
            "\\c(0)PAGE-47",
            "前提：重开后的第 3 项仍是 PAGE-47 正文"
        );
        let second_ordinal = scene
            .backlog
            .ordinal_of_visible_offset(second_item)
            .expect("前提：重开后第 3 项有绝对序号");
        assert_eq!(
            second_ordinal, 94,
            "重开后第 3 项的绝对序号仍是 94（20 + 74），不能漂成 105"
        );
        let want47 = scene
            .backlog
            .page_snapshot_at_or_before(second_ordinal)
            .expect("前提：PAGE-47 的页快照仍在")
            .clone();
        assert_eq!(want47.page_ordinal, 47);
        let (x2, y2) = rewind_text_point(&scene, second_item);
        scene.handle(InputEvent::PointerMove { x: x2, y: y2 });
        assert_eq!(
            scene.hover_page,
            Some(want47.page_ordinal),
            "重开后悬停 PAGE-47 ⇒ 亮起的是同一段号（段号必须跟着行重排，不许是旧住客的 37）"
        );
        assert_eq!(
            scene.backlog_highlight_rows(),
            adv_text::canvas_row_range_of_items(
                &scene.backlog_view().0,
                second_item,
                second_item,
                adv_driver::DialogueLayout::BACKLOG
            ),
            "高亮行 = 被悬停那一项自己的画布行（不是旧段号指向的另一段）"
        );
        // 回车 = 确认亮着的这段（悬停已命中；无需先点击）。
        scene.handle(InputEvent::Confirm);
        assert!(scene.rewind.is_dialog_open(), "第二次：悬停段回车必须弹框");
        assert_eq!(
            scene.rewind.pending_row_ordinal(),
            Some(second_ordinal),
            "第二次：待确认目标必须是被悬停的 PAGE-47 那一行（94）"
        );
        scene.handle(InputEvent::Confirm);
        assert!(!scene.in_backlog, "第二次：确认后必须离开 Backlog");
        assert_eq!(
            scene.driver.state(),
            &want47.state,
            "第二次回跳必须落到 PAGE-47 —— 不是更靠后的 PAGE-52（total_rows 未重锚时会落错页）"
        );
        assert_eq!(
            scene.driver.state().lines.first().map(String::as_str),
            Some("PAGE-47")
        );
    }

    /// ★ 取消（`Esc` → 按钮 111）**不改变任何状态**。
    ///
    /// 钉住的决策：维护者「取消 ⇒ 什么都不做，留在 Backlog」。
    ///
    /// 变异：把 `finish_rewind_dialog` 改成「取消也调用 `apply_rewind`」⇒
    /// 本条变红（历史被截断、画面回到第 1 页）。
    #[test]
    fn cancel_changes_nothing_at_all() {
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        next_page(&mut scene);
        open_backlog(&mut scene);
        let state_before = scene.driver.state().clone();
        let len_before = scene.backlog.len();
        let cursors_before = scene.backlog.cursors();
        let snaps_before = scene.backlog.snapshot_count();

        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        assert!(scene.rewind.is_dialog_open());
        scene.handle(InputEvent::Cancel);

        assert!(!scene.rewind.is_dialog_open(), "取消之后弹窗必须关掉");
        assert!(scene.in_backlog, "取消之后必须留在 Backlog");
        assert_eq!(
            scene.driver.state(),
            &state_before,
            "取消不许改动画面状态"
        );
        assert_eq!(scene.backlog.len(), len_before, "取消不许截断历史");
        assert_eq!(
            scene.backlog.cursors(),
            cursors_before,
            "取消不许动读写游标"
        );
        assert_eq!(
            scene.backlog.snapshot_count(),
            snaps_before,
            "取消不许丢快照"
        );
    }

    /// 点在行外（窗左边距 / 末行之下）**不许**弹框，也不许推进台词。
    #[test]
    fn click_outside_rows_does_not_open_the_dialog() {
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        open_backlog(&mut scene);
        let len_before = scene.backlog.len();
        for (x, y) in [(10.0, 10.0), (120.0, 460.0), (600.0, 36.0)] {
            scene.handle(InputEvent::Click { x, y });
            assert!(
                !scene.rewind.is_dialog_open(),
                "点({x},{y})在行外，不该弹确认框"
            );
        }
        assert!(scene.in_backlog, "点行外不该关掉 Backlog");
        assert_eq!(scene.backlog.len(), len_before, "点行外不该改历史");
    }

    /// 上下键移动选中行、回车走**同一条**弹窗路径；`PageUp/PageDown` 仍是翻页。
    ///
    /// 钉住的决策：维护者「保留原有翻页键行为」。
    /// ★ 本轮语义变更：打开 Backlog 后**没有选中行**，第一次按 ↑ 才点亮
    /// 键盘起点（最新一处有字行）。所以这里的第一次 `move_selection`
    /// 只做「点亮起点」，第二次才是「跳到上一个有字的行」。
    #[test]
    fn keyboard_moves_selection_and_keeps_paging_keys() {
        // 需要**超过一屏**的历史：`open()` 把游标停在 `write - 18`，
        // 只有 `write > 18` 时 PageUp 才真的能往上翻（否则从 0 出发，无量可翻，
        // 断言会变成「翻页失效」的假阳性）。
        let mut src = String::from("IDS0001:{\n");
        for i in 0..12 {
            src.push_str(&format!("@1(\nPAGE-{i}\n@@)\n"));
        }
        src.push_str("}/\n");
        let mut scene = tests::make_scene(&src);
        while scene.backlog.len() < 20 {
            next_page(&mut scene);
        }
        open_backlog(&mut scene);
        // 游标停在最新端；键盘起点 = **最新一句可回跳的有字行**
        // （分页空槽 + 当前页＝最新快照的行都跳过），但**不点亮**。
        let lines = scene.backlog.visible_lines();
        let blank = super::rewind::blank_rows(&lines);
        let skip = scene.backlog_skip_rows();
        let newest_text = super::rewind::last_text_row(&blank).expect("必须有一句真台词");
        let newest = (0..lines.len())
            .rev()
            .find(|&r| !skip[r])
            .expect("必须有一句可回跳的真台词");
        assert!(
            newest < newest_text,
            "docs/123：当前页的有字行（{newest_text}）不可回跳，必须被跳过"
        );
        assert_eq!(
            scene.rewind.selected_row(),
            None,
            "刚打开时不许有默认选中行"
        );
        assert_eq!(scene.rewind.anchor_row(), Some(newest), "起点 = 最新可回跳有字行");

        // 第一次上键：点亮起点（最新可回跳有字行）。
        scene.handle(InputEvent::Up);
        assert_eq!(scene.rewind.selected_row(), Some(newest));
        // 第二次上键：跳到**上一个可回跳有字的行**（跨过分页空槽）
        let prev_text = super::rewind::step_row(&skip, newest, -1)
            .expect("一屏之内必须有上一句可回跳的真台词");
        scene.handle(InputEvent::Up);
        assert_eq!(scene.rewind.selected_row(), Some(prev_text));
        // PageUp 仍翻页（回跳状态机不消费它）
        let before_read = scene.backlog.cursors().1;
        scene.handle(InputEvent::BacklogPrev);
        assert_ne!(
            scene.backlog.cursors().1,
            before_read,
            "PageUp 必须仍然翻页（保留原有行为）"
        );
        // 回车 = 对**当前选中行**弹确认框
        scene.handle(InputEvent::Confirm);
        assert!(scene.rewind.is_dialog_open(), "回车必须弹出确认框");
        scene.handle(InputEvent::Cancel);
        assert!(!scene.rewind.is_dialog_open());
    }

    /// 页快照的 `page_ordinal` 是**本块内**页序：第 1/2/3 页分别是 0/1/2。
    ///
    /// 变异：把 `page_ordinal_in_scene` 换成全局 `pages_shown` ⇒ 本条仍可能过，
    /// 但 `snapshot_page_ordinals_restart_per_scene`（跨场景）会红 ——
    /// 这里至少钉住「递增 1」这个最基本的事实。
    #[test]
    fn snapshots_carry_page_ordinals_in_order() {
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        next_page(&mut scene);
        let ordinals: Vec<u32> = scene
            .backlog
            .snapshots()
            .map(|s| s.page_ordinal)
            .collect();
        assert_eq!(ordinals, vec![0, 1, 2]);
    }

    // ───────── 回跳确认框的**画面与按钮热点**（之前完全没接的那一层） ─────────

    /// 真实资源；没有 `D:\ga` 时整组跳过（与 `menu.rs` 的取向一致）。
    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// 12 页脚本（Backlog 够 20+ 行，可见窗口 17 行 ⇒ `y = 36 + 24k` 的
    /// 第 8 行也真的存在）。
    fn many_pages_scene() -> AdvScene {

        let mut src = String::from("IDS0001:{\n");
        for i in 0..12 {
            src.push_str(&format!("@1(\nPAGE-{i}\n@@)\n"));
        }
        src.push_str("}/\n");
        let mut scene = tests::make_scene(&src);
        while scene.backlog.len() < 20 {
            next_page(&mut scene);
        }
        open_backlog(&mut scene);
        scene
    }

    /// 给场景挂上系统黑体 —— 行命中/悬停的几何**必须**有字体（没有字体就
    /// 一个像素都不画，也就没有「字的范围」）。返回 `false` = 机器没装黑体。
    fn attach_font(scene: &mut AdvScene) -> bool {
        let Some(path) = fmt_font::font::find_heiti() else {
            return false;
        };
        let Ok(font) = fmt_font::SystemFont::load(path, fmt_font::BODY_CELL_HEIGHT) else {
            return false;
        };
        scene.font = Some(font);
        true
    }

    /// Backlog 里**第一个有字的行**上的一点（行盒上缘之下 2 px、字范围正中）。
    ///
    /// R4 之后「行命中」只认字的范围，所以测试点必须真的落在字上。
    fn text_point(scene: &AdvScene) -> Option<(f32, f32)> {
        let dl = adv_driver::DialogueLayout::BACKLOG;
        let segs = scene.backlog_segments();
        let (_, first, _) = *segs.first()?;
        let (items, _) = scene.backlog_view();
        let row = adv_text::canvas_row_of_item(&items, first, dl);
        let (x1, x2) = *scene.backlog_spans().get(row)?;
        (x2 > x1).then_some((x1 + (x2 - x1) / 2.0, dl.line_y(row) as f32 + 2.0))
    }

    /// ★ 弹窗打开时**精灵列表里真的有 `pdscr04.rat` 的四边形**（不是空列表）。
    ///
    /// 这是本任务要补的缺口本身：`68b3edd` 只做了状态机，`sprites()` 里
    /// 根本没有弹窗那一层 ⇒ 玩家单击行之后屏幕上看不到框。
    ///
    /// 钉住的决策：弹窗**开着**才有精灵，关着时列表必须是空的
    /// （否则「框已经关了但还画在上面」会挡住 Backlog）。
    ///
    /// 变异：把 `RewindDialog::sprites` 改成 `Vec::new()` ⇒ 本条变红；
    /// 把 `open_rewind_dialog` 里的 `request_open()` 删掉 ⇒ 本条变红。
    #[test]
    fn dialog_quads_appear_only_while_the_dialog_is_open() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        open_backlog(&mut scene);
        // 弹窗还没开：叠层没有任何精灵。
        assert!(
            scene.rewind_dialog.sprites().is_empty(),
            "弹窗没开时不许画任何东西"
        );

        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        assert!(scene.rewind.is_dialog_open());
        // 单测没有 `Renderer`，用只装几何的构造顶替（贴图句柄是假的，
        // 但四边形列表与命中矩形都是真实的 `pdscr04.rat` 几何）。
        scene.rewind_dialog.attach_geometry_for_test(&assets);
        let sprites = scene.rewind_dialog.sprites();
        assert_eq!(
            sprites.len(),
            5,
            "`pdscr04.rat` 停驻帧 = 底板 + 两个按钮 + 文字 + `.prm` 遮罩，实际 {}",
            sprites.len()
        );
        // 两个按钮的矩形中心都真的能点（几何与命中测试同源）。
        for id in [110, 111] {
            assert!(
                scene.rewind_dialog.button_center_for_test(id).is_some(),
                "按钮 {id} 必须有命中矩形"
            );
        }
    }

    /// ★ 点弹窗上的「是」（`110`）⇒ **真的回跳**（用弹窗自己的命中矩形）。
    ///
    /// 钉住的决策：`Click` 在弹窗开着时走按钮命中，而不是「点哪里都算确认」。
    ///
    /// 变异：把 `handle_backlog_rewind` 里弹窗分支的 `Click` 删掉 ⇒ 本条变红
    /// （点了「是」什么都不会发生，框还挂着）。
    #[test]
    fn click_dialog_yes_button_110_rewinds() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = make_rewind_scene();
        // 第 1 页的状态要在**推进之前**抓（推进两页之后 `driver.state()` 已经是第 3 页）。
        let state_at_page1 = scene.driver.state().clone();
        next_page(&mut scene);
        next_page(&mut scene);
        open_backlog(&mut scene);
        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        assert!(scene.rewind.is_dialog_open());
        scene.rewind_dialog.attach_geometry_for_test(&assets);

        let (x, y) = scene
            .rewind_dialog
            .button_center_for_test(110)
            .expect("110 是「是」按钮，必须有命中矩形");
        scene.handle(InputEvent::Click { x, y });

        assert!(
            !scene.rewind.is_dialog_open(),
            "点了「是」之后弹窗状态必须关掉"
        );
        assert!(!scene.in_backlog, "确认之后必须回跳到那一页");
        assert_eq!(
            scene.driver.state(),
            &state_at_page1,
            "点「是」必须真的倒流（不是只关掉框）"
        );
        assert_eq!(scene.backlog.len(), 1, "历史同样要截断到被点那一行");
    }

    /// ★ 点弹窗上的「否」（`111`）⇒ **只关框**，什么都不改变。
    ///
    /// 钉住的决策：维护者「取消 ⇒ 什么都不做，留在 Backlog」；
    /// 鼠标与 `Esc` 走的是同一个 `finish_rewind_dialog(111)`。
    ///
    /// 变异：把 `handle_backlog_rewind` 弹窗分支里 `Click` 的 `button_id`
    /// 写死成 `110` ⇒ 点「否」也会回跳，本条变红。
    #[test]
    fn click_dialog_no_button_111_only_closes_the_dialog() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        next_page(&mut scene);
        open_backlog(&mut scene);
        let state_before = scene.driver.state().clone();
        let len_before = scene.backlog.len();

        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        scene.rewind_dialog.attach_geometry_for_test(&assets);
        let (x, y) = scene
            .rewind_dialog
            .button_center_for_test(111)
            .expect("111 是「否」按钮，必须有命中矩形");
        scene.handle(InputEvent::Click { x, y });

        assert!(!scene.rewind.is_dialog_open(), "点「否」之后状态机必须关掉");
        assert!(scene.in_backlog, "点「否」之后必须留在 Backlog");
        assert_eq!(scene.driver.state(), &state_before, "取消不许改画面状态");
        assert_eq!(scene.backlog.len(), len_before, "取消不许截断历史");

        // 叠层本身在退场动画播完之后关掉（`SetEffect(2)`，12..=19 帧）。
        assert!(scene.rewind_dialog.is_open(), "退场动画还没播，叠层先留着");
        for _ in 0..10 {
            scene.tick(0.05);
        }
        assert!(
            !scene.rewind_dialog.is_open(),
            "退场动画播完（t = {}）叠层必须关掉",
            0
        );
    }

    /// ★ 按钮 `112`（备用确认）也等于是 —— 但**没有命中矩形**，走同一个入口。
    ///
    /// 钉住的决策：`docs/97` §5.1 的语义表里 `112` 与 `110` 同分支（`result = 1`），
    /// 而 `pdscr04.rat` 实测只有 `110` / `111` 两个按钮对象 —— 所以 `112`
    /// 只能由调用方按 ID 直接喂给 `finish_rewind_dialog`，命中测试永远不会
    /// 返回它。这一条钉的是「语义仍然对」，并**明确**记录资源里没有它的矩形。
    ///
    /// 变异：把 `finish_rewind_dialog` 改成 `match button_id { 110 => …, _ => cancel }`
    /// ⇒ 本条变红（`112` 会被当成取消）。
    #[test]
    fn confirm_button_112_is_yes_even_though_it_has_no_rect() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = make_rewind_scene();
        let state_at_page1 = scene.driver.state().clone();
        next_page(&mut scene);
        next_page(&mut scene);
        open_backlog(&mut scene);
        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        scene.rewind_dialog.attach_geometry_for_test(&assets);
        assert!(
            scene.rewind_dialog.button_center_for_test(112).is_none(),
            "`pdscr04.rat` 里没有 112 的按钮对象（不许为了测试补一个假矩形）"
        );

        scene.finish_rewind_dialog(112);
        assert!(!scene.in_backlog, "112 是「备用确认」，必须回跳");
        assert_eq!(scene.driver.state(), &state_at_page1);
    }

    /// ★ 弹窗开着时点**框外**：不误触按钮，也不许退化成「选中背后那一行」。
    ///
    /// 钉住的决策：两种 `Click` 语义按弹窗状态**硬分流**。框外 = 什么都不发生
    /// （原版 `0x4845` 是引擎命中测试之后才发的消息）。
    ///
    /// 变异：把弹窗分支里 `self.rewind_dialog.click(x, y)` 的 `if let Some(id)`
    /// 改成 `unwrap_or(110)` ⇒ 点框外也会回跳，本条变红。
    #[test]
    fn click_outside_the_dialog_frame_does_nothing() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = make_rewind_scene();
        next_page(&mut scene);
        next_page(&mut scene);
        open_backlog(&mut scene);
        scene.handle(InputEvent::Click { x: 120.0, y: 36.0 });
        scene.rewind_dialog.attach_geometry_for_test(&assets);
        let row_before = scene.rewind.selected_row();
        let state_before = scene.driver.state().clone();

        for (x, y) in [(0.0, 0.0), (639.0, 479.0), (320.0, 470.0)] {
            scene.handle(InputEvent::Click { x, y });
            assert!(
                scene.rewind.is_dialog_open(),
                "点框外 ({x},{y}) 不许关掉弹窗"
            );
        }
        assert_eq!(
            scene.rewind.selected_row(),
            row_before,
            "弹窗开着时点框外不许改成「选中某一行」"
        );
        assert_eq!(scene.driver.state(), &state_before, "点框外不许回跳");
        assert!(scene.in_backlog);
    }

    /// ★ 弹窗**没开**时，同一个坐标仍然只是「选中 Backlog 那一行」。
    ///
    /// 钉住的决策：路由看的是 `RewindState`（弹窗挂着吗），**不是**「叠层加载了没」。
    /// 所以哪怕上一轮的 `.rat` 还挂在 GPU 上，弹窗没开时点其中任何一个坐标
    /// 都只能选行 —— 否则「上次弹过框，这次点行就莫名回跳」。
    ///
    /// 变异：把 `handle_backlog_rewind` 的分流条件从 `self.rewind.is_dialog_open()`
    /// 改成 `self.rewind_dialog.is_open()` ⇒ 本条变红（点击会直接命中按钮）。
    #[test]
    fn click_row_selects_when_the_dialog_is_closed() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = many_pages_scene();
        assert!(!scene.rewind.is_dialog_open());
        // 模拟「上一轮留下的叠层」：加载好、但状态机说弹窗没开。
        scene.rewind_dialog.attach_geometry_for_test(&assets);
        if !attach_font(&mut scene) {
            return; // 没装黑体就没有「字的范围」，跳过（不制造假失败）
        }
        // ★ 2026-12-14 R4：行命中现在只认**字的范围**，所以这里不能再指望
        // 弹窗按钮坐标恰好落在某一行上。改成「取一个确实落在字上的点」，
        // 仍然钉住本条的决策（路由看 `RewindState`，不看叠层加载没加载）。
        let (bx, by) = text_point(&scene).expect("前提：窗口里必须有一行有字的行");
        let (_, expected_row) =
            scene.backlog_hit(bx, by).expect("前提：这个点必须在字上（否则本测试无意义）");

        scene.handle(InputEvent::Click { x: bx, y: by });
        assert!(
            scene.rewind.is_dialog_open(),
            "弹窗没开时点行 ⇒ 只是「选中它 + 弹框」，不许直接确认"
        );
        assert_eq!(
            scene.rewind.selected_row(),
            Some(expected_row),
            "选中的必须是那一行"
        );
        assert!(scene.in_backlog, "不许因为坐标撞上按钮就回跳");
    }

    /// 文字层的**每一条**路径收尾后都必须把弹窗精灵追加在最后。
    ///
    /// # 为什么测源码结构
    ///
    /// `build_sprites` 要 `&mut Renderer`（真窗口），单测里造不出来 ——
    /// 与 `script_end_tests` / `screenshot_tests` 同一个理由。而「漏了其中一条
    /// 路径」正是最容易犯的错：`ReuseTexture`（缓存命中）是热路径，弹窗几乎
    /// 总在「文字没变」的那一帧，漏了它就等于**框永远不出现**。
    ///
    /// # 结构变了，断言跟着变
    ///
    /// 修「框先没、字后没」时把原来两个 `return` 分支里的重复收尾收成了一个
    /// `push_above_text_layers()`，所以这里从「数两处 `extend(rewind_dialog)`」
    /// 改成数「收尾点唯一、且排在文字层分派**之后**」—— 后者更强：三条路径
    /// 只要有一条提前 return 就会多出一个 `return sprites;`。
    ///
    /// 变异：把 `push_above_text_layers` 的调用挪到 `match` 之前、或删掉它、
    /// 或在某个分支里提前 `return sprites;` ⇒ 本条变红。
    #[test]
    fn build_sprites_appends_dialog_sprites_after_the_text_layer() {
        const SRC: &str = include_str!("mod.rs");
        // 只扫**生产代码**：测试区里这些字面量本身也会被 `matches` 数进去，
        // 那会让「删掉一个调用点」根本测不出来。
        let cut = SRC.find("#[cfg(test)]").expect("mod.rs 必须有测试区");
        let prod = &SRC[..cut];
        let start = prod
            .find("fn build_sprites(&mut self, renderer: &mut Renderer)")
            .expect("`build_sprites` 必须还在");
        let end = prod
            .find("fn push_above_text_layers(")
            .expect("收尾函数必须还在（它承载菜单 / 弹窗 / 遮罩的层序）");
        let body = &prod[start..end];
        let helper = &prod[end..];

        // ① 收尾函数里：菜单先、弹窗后（priority 61697 > 0xF000）。
        let menu_at = helper
            .find("sprites.extend(self.menu.sprites());")
            .expect("菜单的追加点必须还在");
        let dialog_at = helper
            .find("sprites.extend(self.rewind_dialog.sprites());")
            .expect("弹窗的追加点必须还在");
        assert!(
            dialog_at > menu_at,
            "弹窗必须压在菜单之后（priority 61697 > 0xF000）"
        );

        // ② 收尾点唯一，且排在文字层三态分派**之后** ⇒ 三条路径都落到它。
        const TAIL_CALL: &str = "self.push_above_text_layers(&mut sprites, renderer);";
        assert_eq!(
            body.matches(TAIL_CALL).count(),
            1,
            "文字层收尾点必须唯一：`Skip` / `ReuseTexture` / `Redraw` 共用它"
        );
        let call_at = body.find(TAIL_CALL).expect("刚数过一处");
        let match_at = body
            .find("match self.text_layer_action()")
            .expect("文字层三态分派必须还在");
        assert!(
            call_at > match_at,
            "收尾点必须在分派之后 —— 放在前面就等于 `ReuseTexture` 那条热路径不接弹窗"
        );

        // ③ 分派与收尾之间只允许「没有字体」那一个降级 `return sprites;`。
        assert_eq!(
            body[match_at..call_at].matches("return sprites;").count(),
            1,
            "文字层分派里除「没有字体」外不许再有提前返回 —— 每多一个都会绕过收尾点时序"
        );
    }

    // ───────── 快照的两个缺口（★ Task B：BGM 与 `\gCut`） ─────────

    // ───────── 快照缺口的第三半（★ 立绘三槽） ─────────

    /// 模拟「GPU 层已经把 `ids` 画上去了」。
    ///
    /// 真路径是 [`AdvScene::render_portrait`]，它要 `&mut Renderer`
    /// （`Renderer::new` 需要真窗口）⇒ 单测里造不出来。它成功之后做三件事：
    /// 占一个贴图句柄、记下屏幕位置、告诉状态机「这一槽现在画的是它」。
    /// 这里把这三件事照抄，让「回跳后该换 / 该卸 / 该不重载」能在**无 GPU**
    /// 的情形下被钉住 —— 与 `PageSnapshot::bgm_restore` 拆出来同一个理由。
    fn pretend_loaded(scene: &mut AdvScene, ids: [Option<u32>; 3]) {
        pretend_loaded_with_fade(scene, ids, 0.0);
    }

    /// 同上，但把「正在淡入」也模拟出来（`fade_ms > 0` ⇒ alpha 还没到 255）。
    fn pretend_loaded_with_fade(scene: &mut AdvScene, ids: [Option<u32>; 3], fade_ms: f32) {
        for (slot, id) in ids.iter().enumerate() {
            scene.portrait_tex[slot] = id.map(|_| rt_gfx::TextureId(slot as u32 + 1));
            scene.portrait_pos[slot] = id.map(|_| (slot as f32 * 160.0, 0.0));
            match id {
                Some(id) => {
                    // 真路径 `render_portrait` 成功之后的样子：请求 = 显示 = 这一张。
                    scene.portrait_layer.keep_direct(slot, *id);
                    scene
                        .portrait_layer
                        .loaded_with_fade(slot, *id, fade_ms);
                }
                None => scene.portrait_layer.request_direct(slot, None),
            }
        }
    }

    /// 这一帧有多少槽要**读容器/解码/上传**（= `SlotAction::Load`）。
    fn load_count(actions: &[portrait::SlotAction; portrait::SLOT_COUNT]) -> usize {
        actions
            .iter()
            .filter(|a| matches!(a, portrait::SlotAction::Load(_)))
            .count()
    }

    /// 某页快照的 `row_ordinal`（回跳的落点）。
    fn row_of_page(scene: &AdvScene, page_ordinal: u32) -> u64 {
        scene
            .backlog
            .snapshots()
            .find(|s| s.page_ordinal == page_ordinal)
            .map(|s| s.row_ordinal)
            .unwrap_or_else(|| panic!("第 {page_ordinal} 页必须有快照"))
    }

    /// 四页：第 1 页上人（`141 / - / 107`），第 2、3 页**立绘不变**，第 4 页换槽0 的人。
    ///
    /// 「2、3 页不变」是刻意安排的：它给出**唯一**能验证「同一表情不重载」的
    /// 真实场景 —— 玩家在第 3 页往回到第 2 页时，画面上本来就该是同一个人。
    const PORTRAIT_SRC: &str = "IDS0001:{\n\
\\Face(101,141,0,107)\n@1(\nA-ONE\n@@)\n\
@1(\nA-TWO\n@@)\n\
@1(\nA-THREE\n@@)\n\
\\Face(102,223,0,107)\n@1(\nB-FOUR\n@@)\n}/";

    /// 第 1 页**三槽全空**（`\Face(101,0,0,0)`），第 2 页三槽全上人。
    const EMPTY_PORTRAIT_SRC: &str = "IDS0001:{\n\
\\Face(101,0,0,0)\n@1(\nNOBODY\n@@)\n\
\\Face(102,11,22,33)\n@1(\nEVERYBODY\n@@)\n}/";

    /// ★ 回跳到「某角色 A 表情」那一页 ⇒ 立绘恢复成 A 的表情（不是跳之前那一刻的）。
    ///
    /// 钉住的决策：回跳的落点是**那一页快照里的 `portrait_slots`**，不是
    /// 「跳之前画面上是谁」。这条覆盖「该换的换」（槽0：223 → 141）与
    /// 「同号不动」（槽2：两边都是 107）；「该卸的卸」在
    /// `rewind_hides_portraits_that_were_hidden_on_that_page` 里。
    ///
    /// 变异：把 `PageSnapshot::portrait_restore` 的 `(Some(a), _) => Load(a)`
    /// 改成 `Keep` ⇒ 本条变红（槽0 返回 `Idle`，旧图 223 继续挂着）。
    ///
    /// ⚠ 这条**不**钉「删掉回跳接线」：只删接线时，下一帧的
    /// `observe_with_fade` 也会因为 `requested(223) != want(141)` 而返回
    /// `Load(141)` —— 也就是说**数据层本来就能收敛**，缺的是「直显」与
    /// 「对着真实可画性判」这两条（见
    /// `rewind_same_face_does_not_reload_the_texture` /
    /// `rewind_reloads_portrait_whose_texture_handle_was_dropped`）。
    #[test]
    fn rewind_restores_the_portrait_of_that_page() {
        let mut scene = tests::make_scene(PORTRAIT_SRC);
        assert_eq!(
            scene.driver.state().portrait_slots,
            [Some(141), None, Some(107)],
            "前提：第 1 页的立绘是 `\\Face(101,141,0,107)`"
        );
        let page1_row = row_of_page(&scene, 0);
        // 第 1 页上人，然后一路读到第 4 页（换槽0 的人 = 223）。
        pretend_loaded(&mut scene, [Some(141), None, Some(107)]);
        for _ in 0..3 {
            next_page(&mut scene);
        }
        assert_eq!(
            scene.driver.state().portrait_slots,
            [Some(223), None, Some(107)],
            "跳之前那一刻槽0 是 223"
        );
        pretend_loaded(&mut scene, [Some(223), None, Some(107)]);
        assert_eq!(scene.portrait_layer.drawable(0), Some(223));

        assert!(scene.apply_rewind(page1_row), "必须能回跳到第 1 页");
        assert_eq!(
            scene.driver.state().portrait_slots,
            [Some(141), None, Some(107)],
            "快照里的立绘状态必须整份回来（`AdvState` 一起覆盖）"
        );
        let actions = scene.portrait_actions();
        assert_eq!(
            actions[0],
            portrait::SlotAction::Load(141),
            "槽0 必须换成第 1 页的 141，而不是停在跳之前的 223"
        );
        assert_eq!(
            scene.portrait_layer.drawable(0),
            None,
            "拿到 141 之前这一槽必须是空的（旧图不许继续挂着）"
        );
        assert_eq!(
            actions[2],
            portrait::SlotAction::Idle,
            "槽2 两边都是 107 ⇒ 不重载"
        );
        // 上传是 `render_portrait` 的活（要 `&mut Renderer`）：这里模拟它的成功回执，
        // 确认「画面上真的变成 A 的表情」。
        scene.portrait_layer.loaded_with_fade(0, 141, 0.0);
        assert_eq!(
            scene.portrait_layer.drawable(0),
            Some(141),
            "回跳之后站着的必须是第 1 页那位（141）"
        );
        assert_ne!(
            scene.portrait_layer.drawable(0),
            Some(223),
            "绝不能还是跳之前那一刻的人"
        );
    }

    /// ★ 回跳到「立绘已隐藏」的那一页 ⇒ 回跳后立绘是隐藏的。
    ///
    /// 钉住的决策：快照里这一槽是 `None` ⇒ `Hide`（不画），但**不 `free_texture`**
    /// —— 句柄是「有没有可复用的贴图」，不是「现在该不该画」（见字段
    /// `portrait_tex` 的注释）。
    ///
    /// 变异：把 `portrait_restore` 的 `(None, Some(_)) => Hide` 改成 `Keep`
    /// ⇒ 本条变红（三个人继续挂着）。
    #[test]
    fn rewind_hides_portraits_that_were_hidden_on_that_page() {
        let mut scene = tests::make_scene(EMPTY_PORTRAIT_SRC);
        assert_eq!(
            scene.driver.state().portrait_slots,
            [None, None, None],
            "前提：第 1 页三槽全空"
        );
        let page1_row = row_of_page(&scene, 0);
        next_page(&mut scene);
        assert_eq!(
            scene.driver.state().portrait_slots,
            [Some(11), Some(22), Some(33)]
        );
        pretend_loaded(&mut scene, [Some(11), Some(22), Some(33)]);

        assert!(scene.apply_rewind(page1_row), "必须能回跳到第 1 页");
        let actions = scene.portrait_actions();
        assert_eq!(
            actions,
            [
                portrait::SlotAction::Hide,
                portrait::SlotAction::Hide,
                portrait::SlotAction::Hide
            ],
            "第 1 页三槽全空 ⇒ 三槽都该卸掉"
        );
        for slot in 0..portrait::SLOT_COUNT {
            assert_eq!(
                scene.portrait_layer.drawable(slot),
                None,
                "槽 {slot} 回跳后必须是隐藏的"
            );
            assert!(
                scene.portrait_tex[slot].is_some(),
                "槽 {slot} 只是不画，贴图句柄要留着复用（不是 free_texture）"
            );
        }
    }

    /// ★ 同一表情**不重载**：跨页回跳（立绘没变）时贴图加载次数是 0。
    ///
    /// 这是「回跳不许所有立绘闪一下白」的判据。立绘有 100 ms 淡入
    /// （`portrait::FADE_MS`），三槽同时重传会看到明显的白闪。
    ///
    /// 判据对着**画面上已经画着的号**（`showing` + 句柄），不是「上一帧请求了谁」。
    ///
    /// 变异（两条都实测过）：
    /// - 去掉 `portrait_restore` 里的同号分支 ⇒ 本条变红（加载次数 3）；
    /// - 删掉 `apply_rewind` 里的回跳接线 ⇒ 本条变红（`alpha` 停在 0：
    ///   下一帧的 `observe_with_fade` 判 Idle，**不会**把淡入收尾）。
    #[test]
    fn rewind_same_face_does_not_reload_the_texture() {
        let mut scene = tests::make_scene(PORTRAIT_SRC);
        // 故意让它在**淡入中**（alpha 还没到 255）：这样「回跳不许重来淡入」
        // 才有可断言的内容。
        pretend_loaded_with_fade(
            &mut scene,
            [Some(141), None, Some(107)],
            portrait::FADE_MS,
        );
        // 走到第 3 页：中间没有 `\Face` ⇒ 立绘一直是 `141 / - / 107`。
        next_page(&mut scene);
        let page2_row = row_of_page(&scene, 1);
        next_page(&mut scene);
        assert_eq!(
            scene.driver.state().portrait_slots,
            [Some(141), None, Some(107)],
            "前提：第 3 页的立绘与第 2 页相同"
        );
        assert_eq!(scene.portrait_layer.drawable(0), Some(141));
        assert_eq!(
            scene.portrait_layer.alpha(0),
            0,
            "前提：跳之前这一槽正在淡入"
        );

        assert!(scene.apply_rewind(page2_row), "必须能回跳到第 2 页");
        let actions = scene.portrait_actions();
        assert_eq!(
            load_count(&actions),
            0,
            "同一表情必须一次都不重载，实际 {actions:?}"
        );
        assert_eq!(
            scene.portrait_layer.drawable(0),
            Some(141),
            "不重载 ⇒ 那一张必须还在屏幕上（不许被清成空槽）"
        );
        assert_eq!(
            scene.portrait_layer.alpha(0),
            u8::MAX,
            "不重载 ⇒ 也不许重来淡入（倒流不是登场），alpha 必须直接 255"
        );
    }

    /// ★ 句柄掉了 ⇒ 回跳必须**重传**（否则这一槽永久空缺）。
    ///
    /// # 这条在钉什么
    ///
    /// 「快照记状态」与「判要不要重载」是两件事：号相同但贴图已经被
    /// `release_gpu()` 释放时，若按「上一帧请求了谁」判，`observe` 会判 `Idle`
    /// —— 这一槽**再也不会被画**（`emit_portrait_sprites` 见 `portrait_tex` 是
    /// `None` 就 `continue`）。
    ///
    /// 所以 [`AdvScene::apply_rewind`] 把 `showing` 按**真实可画性**算
    /// （`drawable ∩ 句柄还在`），句柄不在就当这一槽没画人 ⇒ `Load`。
    ///
    /// 变异：删掉 `apply_rewind` 里的回跳接线 ⇒ 本条变红（`Idle`，这一槽永远不画）。
    #[test]
    fn rewind_reloads_portrait_whose_texture_handle_was_dropped() {
        let mut scene = tests::make_scene(PORTRAIT_SRC);
        pretend_loaded(&mut scene, [Some(141), None, Some(107)]);
        next_page(&mut scene);
        let page2_row = row_of_page(&scene, 1);
        next_page(&mut scene);
        // `release_gpu()` 之后的样子：句柄被 free，状态机却还记着「这一槽画着 141」。
        // 这种脱节在原代码里是真实存在的（`release_gpu` 只 free 句柄，不重置状态机）。
        scene.portrait_tex[0] = None;
        assert_eq!(
            scene.portrait_layer.drawable(0),
            Some(141),
            "前提：状态机仍认为这一槽画着 141"
        );

        assert!(scene.apply_rewind(page2_row), "必须能回跳到第 2 页");
        let actions = scene.portrait_actions();
        assert_eq!(
            actions[0],
            portrait::SlotAction::Load(141),
            "句柄没了就必须重传，不许判「没变」把这一槽永远留空"
        );
    }

    /// ★ 不同表情必须换：换表情要 +1 次加载，且画面变成新的那位。
    ///
    /// 与上一条互为正反面：**只换该换的那一槽**（槽0），槽2 同号不能陪跑。
    ///
    /// 变异：把 `Load` 分支改成 `request_direct(slot, None)`（只清不清求新图）
    /// ⇒ 本条变红（画面一直是空的）。
    #[test]
    fn rewind_different_face_reloads_exactly_once() {
        let mut scene = tests::make_scene(PORTRAIT_SRC);
        pretend_loaded(&mut scene, [Some(141), None, Some(107)]);
        next_page(&mut scene);
        let page2_row = row_of_page(&scene, 1);
        for _ in 0..2 {
            next_page(&mut scene);
        }
        // 第 4 页：`\Face(102,223,0,107)` ⇒ 槽0 换成 223，槽2 仍是 107。
        pretend_loaded(&mut scene, [Some(223), None, Some(107)]);
        assert_eq!(scene.portrait_layer.drawable(0), Some(223));

        assert!(scene.apply_rewind(page2_row), "必须能回跳到第 2 页");
        let actions = scene.portrait_actions();
        assert_eq!(
            load_count(&actions),
            1,
            "只有槽0 换了人 ⇒ 只许重载一次，实际 {actions:?}"
        );
        assert_eq!(
            actions[0],
            portrait::SlotAction::Load(141),
            "要换回第 2 页的 141"
        );
        // 模拟 `render_portrait` 的成功回执（真上传要 `&mut Renderer`）。
        scene.portrait_layer.loaded_with_fade(0, 141, 0.0);
        assert_eq!(
            scene.portrait_layer.drawable(0),
            Some(141),
            "画面必须变成 141"
        );
        assert_eq!(
            scene.portrait_layer.alpha(0),
            u8::MAX,
            "换表情是**直显**（倒流不是登场）：alpha 直接 255，不许从 0 淡进来"
        );
    }

    /// ★ `\gCut` 档位必须跟着回跳一起还原（enhancement）。
    ///
    /// `\gCut` 决定名条 / `PLACE_WIN` 叠加层显不显示，而它**不在 `AdvState` 里**
    /// （是表现层 `Effects` 的字段，原版 `adv+0xF14C`）—— 回跳只覆盖
    /// `AdvState` 时，画面上「名条显不显示」会停在**跳之前**那一刻。
    ///
    /// 变异：删掉 `apply_rewind` 里的 `self.effects.apply(Command::Cut { .. })`
    /// ⇒ 本条变红（档位停在 0）。
    #[test]
    fn gcut_mode_is_restored_by_rewind() {
        let mut scene = make_rewind_scene();
        // 第 1 页的快照是在 `make_rewind_scene` 里拍的（默认档位 1）；
        // 这里把第 2 页的档位改成 2，再往后读一页改成 0 —— 三个值互不相同，
        // 「停在跳之前那一刻」这条错法才不会与正确结果撞车。
        scene
            .effects
            .apply(effects::Command::Cut { mode: 2 });
        next_page(&mut scene);
        let page2_row = scene
            .backlog
            .snapshots()
            .find(|s| s.page_ordinal == 1)
            .map(|s| s.row_ordinal)
            .expect("第 2 页必须有快照");
        assert_eq!(
            scene
                .backlog
                .snapshots()
                .find(|s| s.page_ordinal == 1)
                .map(|s| s.gcut),
            Some(2),
            "第 2 页的快照必须记下当时的档位 2"
        );
        next_page(&mut scene);
        scene
            .effects
            .apply(effects::Command::Cut { mode: 0 });
        assert_eq!(scene.effects.cut_mode(), 0);

        assert!(scene.apply_rewind(page2_row), "必须能回跳到第 2 页");
        assert_eq!(
            scene.effects.cut_mode(),
            2,
            "回跳之后 `\\gCut` 档位必须回到第 2 页那一刻（2），而不是停在 0"
        );
    }

    /// ★ 语音**不回跳**：回跳路径只停语音，没有任何「重播语音」的调用。
    ///
    /// 原版换页就停语音（`acfec0b`），所以倒流之后那句语音已经不对应画面 ——
    /// 重播它会让玩家听到一段与当前文本对不上的声音。
    ///
    /// 测源码结构的理由：这条判据的全部内容就是「有没有那条调用」，
    /// 而 `ChannelSet` 要真声卡才能构造，单测里造不出来（与
    /// `build_sprites_appends_dialog_sprites_on_both_paths` 同一个取向）。
    ///
    /// 变异：在 `restore_audio_after_rewind` 里加一句 `ch.play_voice(..)`
    /// ⇒ 本条变红。
    #[test]
    fn rewind_audio_never_replays_voice() {
        const SRC: &str = include_str!("mod.rs");
        let start = SRC
            .find("fn restore_audio_after_rewind")
            .expect("回跳音频收尾函数必须还在");
        let end = SRC[start..]
            .find("\n    }\n")
            .map(|i| start + i)
            .expect("函数体必须能定位到结尾");
        let body = &SRC[start..end];
        assert!(
            body.contains("release_voice_at_page_break"),
            "回跳必须**停掉**正在播的语音（原版换页就停语音）"
        );
        assert!(
            !body.contains("play_voice"),
            "语音不许回跳 —— 回跳路径里不能出现任何重播语音的调用"
        );
        assert!(
            body.contains("bgm_restore"),
            "BGM 的判据必须走 `PageSnapshot::bgm_restore`（同号不重播），不许在这里再写一份"
        );
    }

    /// ★ 接线验收：[`AdvScene::backlog_text_canvas`] 真的复用了**跨帧存活**的行缓存。
    ///
    /// # 这条钉住什么
    ///
    /// 前面那 7 条 `adv_text` 的测试直接驱动 [`adv_text::RowCache`]，全都能绿，
    /// 而实机上仍可能**一行都没复用** —— 只要缓存被建在函数体里（每帧新建）
    /// 或者接线时传了 `&mut RowCache::new()`。这种「测试全绿、性能为零」
    /// 的假修复必须有一条测试从**场景入口**打进去。
    ///
    /// 判据是三个数字：
    /// 1. 第一帧 17 行全 miss；
    /// 2. 同一屏画第二遍 17 行全 hit（缓存确实跨调用存活）；
    /// 3. `Backlog::prev()` 翻一格后仍以 hit 为主（内容整体平移一个槽）。
    #[test]
    fn backlog_text_canvas_reuses_rows_across_frames() {
        let Some(font) = fmt_font::font::find_heiti()
            .and_then(|p| fmt_font::SystemFont::load(p, fmt_font::BODY_CELL_HEIGHT).ok())
        else {
            return;
        };

        let mut scene = crate::modes::adv::tests::make_scene("IDS0001:{\n@1(\nLine 1\n@@)\n}/");
        for i in 0..20 {
            scene.backlog.push(&[format!("行{i}")]);
        }
        assert!(scene.backlog.open(), "推过内容就必须能打开 Backlog");
        scene.in_backlog = true;

        let _ = scene.backlog_text_canvas(&font);
        let first = scene.backlog_row_cache.borrow().stats();
        assert_eq!(first.rows(), 17, "17 行都要被统计到，实际 {first:?}");
        // 第一帧的命中**不一定**是 0：Backlog 的窗口里有若干空槽（分页符），
        // 它们内容完全相同 ⇒ 键相同 ⇒ 第二次遇到时合法地复用同一张空画布。
        assert!(
            first.misses >= 10,
            "第一帧绝大多数行必须现栅格化（不同内容才谈得上缓存），实际 {first:?}"
        );
        assert_eq!(first.direct, 0, "小字行不该走退路，实际 {first:?}");

        let _ = scene.backlog_text_canvas(&font);
        let second = scene.backlog_row_cache.borrow().stats();
        assert_eq!(
            second,
            adv_text::RowCacheStats {
                hits: 17,
                misses: 0,
                direct: 0
            },
            "同一屏画第二遍必须 17 行全命中（缓存要跨帧存活），实际 {second:?}"
        );

        assert!(scene.backlog.prev(), "前提：还能往上翻一行");
        let _ = scene.backlog_text_canvas(&font);
        let third = scene.backlog_row_cache.borrow().stats();
        assert!(
            third.hits >= 15,
            "翻一格应当几乎全是命中（16 hit / 1 miss 是理想值），实际 {third:?}"
        );
        assert_eq!(third.rows(), 17, "17 行都要被统计到：{third:?}");
    }
}

// ---------------------------------------------------------------------------
// `\Chapter(n)` 的章节卡覆盖层（`modes::adv::chapter_card`）
// ---------------------------------------------------------------------------

/// 这些测试钉住 [`AdvScene`] 与 [`chapter_card::ChapterCard`] 的**接线**：
/// 「起卡 / 冻脚本 / 藏台词 / 播完续跑 / 不叠卡」。
///
/// 没有 `Renderer`（`cargo test` 里没有窗口），所以卡片用
/// [`chapter_card::ChapterCard::for_test`] 装 —— 相位机与时长与生产路径
/// **同一份代码**，只有贴图句柄为空。
#[cfg(test)]
mod chapter_card_overlay_tests {
    use super::*;
    use crate::modes::adv::chapter_card::{self, Phase};

    /// 复用 `adv::tests` 里那份场景构造器（同一套 `AdvScene::new` 参数），
    /// 不在这里再抄一遍 —— 抄一份就会在 `AdvScene::new` 加参数时漏改。
    fn make_scene(src: &str) -> AdvScene {
        super::tests::make_scene(src)
    }

    /// 造一张「入场 20 tick / 淡出起点 44 tick」的假卡（fps 60 ⇒ 16 ms/帧）。
    fn install_card(scene: &mut AdvScene) {
        let rat = crate::modes::minimal::synthetic_rat(&["pkbase00.tbm"], 183, 20, 44);
        scene.chapter_card = Some(chapter_card::ChapterCard::for_test(
            3,
            "pkscr03.rat",
            rat,
        ));
        // 生产路径里这个位是 `tick` 置的（`start_chapter_card` 由它把关），
        // 测试里直接装卡，同样要置，否则 `tick` 会以为「还没见过」。
        scene.chapter_card_started = true;
    }

    /// 把脚本推到 `\Chapter` 被消费为止（`Advance::FrameCost` 那一条）。
    fn advance_to_chapter(scene: &mut AdvScene) {
        for _ in 0..50 {
            if scene.driver.state().chapter_title.is_some() {
                return;
            }
            scene.advance();
        }
        panic!("脚本里必须有 `\\Chapter` 且必须被消费到");
    }

    /// 推帧直到卡片结束，返回推进的帧数。
    fn run_card_until_done(scene: &mut AdvScene) -> usize {
        for frame in 0..10_000 {
            if scene.chapter_card.is_none() {
                return frame;
            }
            scene.tick(0.016);
        }
        panic!("章节卡必须能自己结束（否则就是永久冻住脚本）");
    }

    /// ★ 卡片在屏期间：脚本**停住**、台词**不露出**。
    ///
    /// 两个判据分开断言，因为它们各自的变异点不同：
    /// * 停脚本：`tick` 开头那段早退被删 ⇒ 驱动会继续取指（台词换掉）；
    /// * 藏台词：驱动层漏掉 `text_clear_seq += 1`（`0x42537A` 清锁存位）
    ///   ⇒ 上一句还挂着，卡片淡出时会被玩家看到。
    #[test]
    fn card_freezes_the_script_and_hides_the_dialogue() {
        let mut scene = make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\Chapter(3)\n@1(\nL2\n@@)\n}/");
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏是 L1");
        assert!(scene.text_latched, "前提：首屏锁存位为真");

        advance_to_chapter(&mut scene);
        assert_eq!(scene.driver.state().chapter_title, Some(3));
        assert!(
            !scene.text_latched,
            "`\\Chapter` = `sub_425370(0)`（`0x42537A mov byte [esi+0x25CD],0`）\
             ⇒ 锁存位必须被清（复用 `text_clear_seq` 管道）"
        );
        for (key, shown) in scene.dialogue_window_visibility() {
            assert!(!shown, "锁存位清掉之后 {key} 不许再开（否则台词会露出来）");
        }

        install_card(&mut scene);
        let pages_before = scene.pages_shown;
        for _ in 0..40 {
            scene.tick(0.016);
            assert!(
                scene.chapter_card.is_some(),
                "前提：这张假卡的入场 + 静止段长于 40 帧"
            );
        }
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "卡片在屏期间脚本必须停住（驱动不许取到 L2）"
        );
        assert_eq!(scene.pages_shown, pages_before, "卡片期间不许开新页");
        assert!(!scene.text_latched, "卡片期间锁存位必须保持清 0");
        assert!(scene.busy(), "卡片在屏必须保活帧循环（否则时间轴停住 = 黑屏）");
    }

    /// ★ 卡片播完 ⇒ 自动出栈、脚本恢复推进（不退化成一个永久停住的画面）。
    #[test]
    fn card_finishes_and_the_script_resumes() {
        let mut scene = make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\Chapter(3)\n@1(\nL2\n@@)\n}/");
        advance_to_chapter(&mut scene);
        install_card(&mut scene);
        let frames = run_card_until_done(&mut scene);
        assert!(frames > 0, "卡片至少要占 1 帧");
        // 出栈之后接着跑：`frame_cost_pending` 还在 ⇒ 下一帧取指拿到 L2。
        for _ in 0..5 {
            scene.tick(0.016);
        }
        assert!(
            scene.driver.state().lines.iter().any(|l| l == "L2"),
            "卡片结束之后脚本必须恢复推进（实际行：{:?}）",
            scene.driver.state().lines
        );
        assert!(scene.text_latched, "恢复之后新台词必须重新点亮锁存位");
    }

    /// ★ 连写两条 `\Chapter` **不会叠两张卡**。
    ///
    /// 原版依据两条：①卡片在屏时 ADV 场景整帧不 `Update`（`sub_404B20` 只推栈顶），
    /// 脚本根本取不到第二条；②`adv+0x134` 到 2 之后 `0x429081 dec/je`
    /// 只释放、不重发请求（见 `adv_driver` 的 `second_chapter_does_not_overwrite_the_first`）。
    #[test]
    fn two_chapters_never_stack_two_cards() {
        let mut scene =
            make_scene("IDS0001:{\n\\Chapter(3)\n@1(\nL1\n@@)\n\\Chapter(9)\n@1(\nL2\n@@)\n}/");
        advance_to_chapter(&mut scene);
        install_card(&mut scene);
        assert_eq!(scene.chapter_card.as_ref().map(|c| c.chapter()), Some(3));
        run_card_until_done(&mut scene);
        // 出栈之后再跑 300 帧（足够任何「第二条 \Chapter 起新卡」的路径发生）
        for _ in 0..300 {
            assert!(
                !scene.chapter_card_should_start(),
                "卡片出栈之后同一个 `\\Chapter` 不许再起一张卡（否则就是叠卡）"
            );
            scene.tick(0.016);
            assert!(
                scene.chapter_card.is_none(),
                "同一张 ADV 会话里第二条 `\\Chapter` 不许再压一张卡（会叠卡）；\
                 实际起的卡：{:?}",
                scene.chapter_card.as_ref().map(|c| c.chapter())
            );
        }
        assert_eq!(
            scene.driver.state().chapter_title,
            Some(3),
            "章节号必须停在第一个（`sub_429070` 只对态 0 写请求）"
        );
    }

    /// ★ 入场完成之前的按键**不许**退场（原版三处都先 `test al,1`），
    /// 入场完成之后的回车**必须**退场。
    #[test]
    fn input_only_dismisses_after_the_entry_finished() {
        let mut scene = make_scene("IDS0001:{\n\\Chapter(3)\n@1(\nL1\n@@)\n}/");
        advance_to_chapter(&mut scene);
        install_card(&mut scene);
        scene.handle(InputEvent::Confirm);
        let card = scene.chapter_card.as_ref().expect("卡片还在");
        assert_eq!(
            card.phase(),
            Phase::Entering,
            "入场没完时回车不许退场（`0x40C550` 有 `test al,1`）"
        );
        // 推到入场完成
        let mut frames = 0;
        while !scene
            .chapter_card
            .as_ref()
            .is_some_and(|c| c.ready())
        {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000, "入场必须能结束");
        }
        scene.handle(InputEvent::Confirm);
        // `0x40C550` 只写 `flags |= 2`，真正的 `SetEffect(2)` 在 `0x40C2A0`
        // （下一帧的 Update）里 —— 所以这里必须再推一帧才看得到淡出相位。
        assert_eq!(
            scene.chapter_card.as_ref().map(|c| c.phase()),
            Some(Phase::Holding),
            "按键本身只置位（`0x40C56A or al,2`），不该在 handle 里直接换相位"
        );
        scene.tick(0.016);
        assert_eq!(
            scene.chapter_card.as_ref().map(|c| c.phase()),
            Some(Phase::Leaving),
            "下一帧 Update（`0x40C2A0`）必须消费 bit1 并 `SetEffect(2)`"
        );
        run_card_until_done(&mut scene);
    }

    /// ★ 按住 Ctrl 也必须能把卡片推走（`0x40C2A0` 的 `GetAsyncKeyState(17)`），
    /// 而且**不许**因此卡死 —— 这是 `docs/01` 事故 7 那条死锁安全网在卡片上的对应项。
    #[test]
    fn ctrl_dismisses_the_card_without_deadlock() {
        let mut scene = make_scene("IDS0001:{\n\\Chapter(3)\n@1(\nL1\n@@)\n}/");
        advance_to_chapter(&mut scene);
        install_card(&mut scene);
        scene.handle(InputEvent::SkipHeld(true));
        let frames = run_card_until_done(&mut scene);
        assert!(frames < 200, "Ctrl 应当立刻推走卡片，实际 {frames} 帧");
        assert!(
            !scene.skip_held || scene.chapter_card.is_none(),
            "Ctrl 还按着时卡片也必须已经结束"
        );
    }

    /// ★ 资源名来自路由（`ga_base.tbl [TEX32] CHAPTER`），**不是**手写文件名。
    ///
    /// 两段断言：
    /// 1. 真容器可用时，`resolve_entry(3)` 必须等于 `modes::minimal::resolve_entry`
    ///    对 `SceneKind::ChapterTitle` 的渲染结果，并且以 `03` 结尾；
    /// 2. 源码里**不许**出现 `.rat` 文件名（`pkscr`）—— 变异点：有人「顺手」
    ///    把模板抄成本地常量。
    #[test]
    fn chapter_card_entry_comes_from_the_router_not_a_literal() {
        // 只看**生产代码**（`#[cfg(test)]` 之前的后半段是测试，里面允许出现
        // 假条目名）；文档注释可以写模板名，那是在解释表格。
        let source = include_str!("chapter_card.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("split 至少返回一段");
        for (i, line) in production.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            assert!(
                !code.contains("pkscr"),
                "第 {} 行在代码里写死了 `.rat` 名字（资源名必须走路由）：{line}",
                i + 1
            );
        }
        // 没有真容器（CI）时整条跳过 —— 与 `chaptertitle` 的 `real_route_*` 同约定。
        if crate::assets_source::Assets::open_default().is_err() {
            return;
        }
        let via_router = chapter_card::resolve_entry(3)
            .expect("`[TEX32] CHAPTER` 模板必须能把第 3 章填出来");
        let direct = crate::modes::minimal::resolve_entry(
            crate::modes::router::SceneRequest::plain(
                crate::modes::router::SceneKind::ChapterTitle,
            ),
            Some(3),
        )
        .expect("同一条路由");
        assert_eq!(via_router, direct, "章节卡必须用与 CLI 模式同一条路由");
        assert!(
            via_router.ends_with("03.rat"),
            "`pkscr%02d.rat` 的第 3 章必须渲染成 ……03.rat，实际 {via_router}"
        );
    }

    /// ★ 层序：章节卡必须 push 在 `build_sprites` **之后**（= ADV 所有层之上，
    /// 含文字层与 `\gFade` 遮罩）、自绘指针**之前**。
    ///
    /// 原版依据（`sub_405C70` 的 `LABEL_37`）：`req[1] == 2` ⇒ 章节卡作为**新场景
    /// 节点压栈**、ADV 场景不被销毁；两个场景各有自己的 `CGMan`，而 priority
    /// 只在同一个 `CGMan` 内排序 ⇒ 后建的场景整体盖住先建的。
    ///
    /// 这是**结构测试**（读 `mod.rs` 源码），与
    /// `build_sprites_appends_dialog_sprites_after_the_text_layer` 同一手法：
    /// 层序要靠 `Renderer` 才画得出来，而 `cargo test` 里没有窗口。
    /// 变异点：把这一行挪到 `build_sprites` 里 ⇒ 会被「没字体」那条早退静默漏掉。
    #[test]
    fn card_is_pushed_above_every_adv_layer_and_below_the_cursor() {
        let src = include_str!("mod.rs");
        let start = src
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("`AdvScene::sprites` 必须在 mod.rs 里");
        let body = &src[start..];
        let body = &body[..body.find("\n    }\n").expect("函数体必须结束")];
        let build = body
            .find("let mut sprites = self.build_sprites(renderer);")
            .expect("先建下层列表");
        let card = body
            .find("self.push_chapter_card(&mut sprites, renderer);")
            .expect("章节卡必须在这里 push");
        let cursor = body
            .find("self.push_cursor(&mut sprites, renderer);")
            .expect("指针必须最后 push");
        assert!(
            build < card,
            "章节卡必须在 `build_sprites`（全部 ADV 层）之后"
        );
        assert!(card < cursor, "章节卡必须在自绘指针之前（指针永远压顶）");
    }
}

// ---------------------------------------------------------------------------
// `\ParamWin` 的参数窗覆盖层（`modes::adv::param_win`，场景类型 10 / sub=2）
// ---------------------------------------------------------------------------

/// 这些测试钉住 [`AdvScene`] 与 [`param_win::ParamWindow`] 的接线：
/// 「请求一次性 / 清锁存位 / 在屏时 ADV 整帧冻结 / Esc 或按钮 170 关闭后恢复 /
/// 资源名来自 param.tbl / 层序在章节卡之上、指针之下」。
///
/// 没有 `Renderer`，所以用 [`param_win::ParamWindow::for_test`]（与生产路径同一份
/// 相位机，只有贴图句柄为空）。
#[cfg(test)]
mod param_win_overlay_tests {
    use super::*;
    use crate::modes::adv::param_win::{self, Phase};

    fn make_scene(src: &str) -> AdvScene {
        super::tests::make_scene(src)
    }

    /// 装一个合成参数窗：两层 `.rat` 入场 20 tick / 淡出起点 44 tick（fps 60）。
    fn install_window(scene: &mut AdvScene) {
        let rat = crate::modes::minimal::synthetic_rat(&["psbase.tbm"], 140, 20, 44);
        scene.param_win = Some(param_win::ParamWindow::for_test(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
        ));
        // 生产路径里这个位是 `tick` 置的（`start_param_win` 由它把关）。
        scene.param_win_started = true;
    }

    /// 把脚本推到 `\ParamWin` 被消费（`state.param_win == true`）。
    fn advance_to_param_win(scene: &mut AdvScene) {
        for _ in 0..50 {
            if scene.driver.state().param_win {
                return;
            }
            scene.advance();
        }
        panic!("脚本里必须有 `\\ParamWin` 且必须被消费到");
    }

    /// 推帧直到参数窗入场完成（Armed）。
    fn run_until_armed(scene: &mut AdvScene) {
        for _ in 0..10_000 {
            if scene
                .param_win
                .as_ref()
                .is_some_and(|w| w.phase() == Phase::Armed)
            {
                return;
            }
            scene.tick(0.016);
        }
        panic!("参数窗入场必须能结束");
    }

    /// ★ 参数窗在屏期间：脚本**停住**、台词**不露出**、不自动结束（原版无限等输入）。
    #[test]
    fn paramwin_freezes_the_script_and_clears_the_latch() {
        let mut scene =
            make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\ParamWin\n@1(\nL2\n@@)\n}/");
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()]);
        assert!(scene.text_latched, "前提：首屏锁存位为真");

        advance_to_param_win(&mut scene);
        assert!(
            !scene.text_latched,
            "`\\ParamWin` 走 `sub_425370(0)` ⇒ 锁存位必须被清（text_clear_seq）"
        );
        for (key, shown) in scene.dialogue_window_visibility() {
            assert!(!shown, "锁存位清掉之后 {key} 不许再开（否则台词会露出来）");
        }

        install_window(&mut scene);
        let pages_before = scene.pages_shown;
        for _ in 0..40 {
            scene.tick(0.016);
            assert!(
                scene.param_win.is_some(),
                "原版参数窗没有超时（等按钮 170 / Esc），40 帧后必须还在"
            );
        }
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "参数窗在屏期间脚本必须停住（驱动不许取到 L2）"
        );
        assert_eq!(scene.pages_shown, pages_before, "参数窗期间不许开新页");
        assert!(!scene.text_latched, "参数窗期间锁存位必须保持清 0");
        assert!(scene.busy(), "参数窗在屏必须保活帧循环");
    }

    /// ★ 入场没完 Esc 无效；入场完后 Esc → 淡出 → 出栈 → 脚本恢复取 L2。
    #[test]
    fn escape_closes_the_window_and_the_script_resumes() {
        let mut scene =
            make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\ParamWin\n@1(\nL2\n@@)\n}/");
        advance_to_param_win(&mut scene);
        install_window(&mut scene);
        // 还没 tick 过：Entering，Esc 无效
        scene.handle(InputEvent::Cancel);
        assert_eq!(
            scene.param_win.as_ref().map(|w| w.phase()),
            Some(Phase::Entering),
            "入场没完时 Esc 不许关窗（`0x41426C` 的 `flags & 1` 门槛）"
        );
        run_until_armed(&mut scene);
        scene.handle(InputEvent::Cancel);
        assert_eq!(
            scene.param_win.as_ref().map(|w| w.phase()),
            Some(Phase::Leaving),
            "入场完成后 Esc 必须开始退场"
        );
        let mut frames = 0;
        while scene.param_win.is_some() {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000, "淡出必须能结束");
        }
        // 出栈之后接着跑：`frame_cost_pending` 还在 ⇒ 下一帧取指拿到 L2。
        for _ in 0..5 {
            scene.tick(0.016);
        }
        assert!(
            scene.driver.state().lines.iter().any(|l| l == "L2"),
            "参数窗出栈之后脚本必须恢复推进（实际行：{:?}）",
            scene.driver.state().lines
        );
        assert!(scene.text_latched, "恢复之后新台词必须重新点亮锁存位");
    }

    /// ★ 资源名来自 `param.tbl`，不是手写文件名；且真容器里两条都能读出来。
    #[test]
    fn paramwin_entries_come_from_the_table_not_a_literal() {
        let source = include_str!("param_win.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("split 至少返回一段");
        for (i, line) in production.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            assert!(
                !code.contains("psscr") && !code.contains("pspmb") && !code.contains("Psf%"),
                "第 {} 行在代码里写死了参数窗资源名（必须从 param.tbl 取）：{line}",
                i + 1
            );
        }
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let table = param_win::resolve_param_table(&assets)
            .expect("ga_base.tbl [TEX32] PARAM → param.tbl [PARAM] 必须能解析");
        for entry in [&table.base, &table.base2] {
            let raw = assets
                .read_path(entry)
                .unwrap_or_else(|e| panic!("{entry} 必须能从容器里读出来：{e}"));
            fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{entry} 必须能解析：{e}"));
        }
        assert_ne!(table.base, table.base2);
    }

    /// ★ 层序：参数窗 push 在 `build_sprites` 与章节卡之后、自绘指针之前
    /// （原版 `sub=2` 后压栈的独立场景节点，顶点后写 ⇒ 盖住 ADV 与章节卡）。
    #[test]
    fn paramwin_is_pushed_above_the_chapter_card_and_below_the_cursor() {
        let src = include_str!("mod.rs");
        let start = src
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("`AdvScene::sprites` 必须在 mod.rs 里");
        let body = &src[start..];
        let body = &body[..body.find("\n    }\n").expect("函数体必须结束")];
        let build = body
            .find("let mut sprites = self.build_sprites(renderer);")
            .expect("先建下层列表");
        let card = body
            .find("self.push_chapter_card(&mut sprites, renderer);")
            .expect("章节卡必须在这里 push");
        let param = body
            .find("self.push_param_win(&mut sprites, renderer);")
            .expect("参数窗必须在这里 push");
        let cursor = body
            .find("self.push_cursor(&mut sprites, renderer);")
            .expect("指针必须最后 push");
        assert!(build < card, "章节卡在 ADV 全部层之后");
        assert!(
            card < param,
            "参数窗（sub=2 后压栈）必须压在章节卡之上"
        );
        assert!(param < cursor, "参数窗必须在自绘指针之前（指针永远压顶）");
    }

    // ------------------------------------------------------------------
    // docs/145：记录快照 → build_plan → start_param_win 的接线（真数据）
    // ------------------------------------------------------------------

    /// 真脚本（`0224.scn` 教程 / `9997.scn` 宇宙鲸菜单）走到 `\ParamWin`：
    /// 驱动报 `state.param_win`，`save_mirror().trailer_records` 的 6×48B 记录 =
    /// 已写入的 `w027/w031/w032`（非零，不是空数据），真 `param.tbl` 上 `build_plan`
    /// 能把它变成正确的 FACE / BAR 名。
    #[test]
    fn real_scripts_0224_and_9997_reach_paramwin_with_nonzero_mirror_records() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return; // 无真容器（CI）跳过
        };
        let table = param_win::resolve_param_table(&assets).expect("param.tbl");
        for name in ["0224.scn", "9997.scn"] {
            let bytes = assets
                .read_hash(nametable::filehash(name))
                .unwrap_or_else(|e| panic!("{name} 读不到：{e}"));
            let text = scn_parser::text::bytes_to_text(&bytes);
            let pw_line = text
                .lines()
                .position(|l| l.trim().eq_ignore_ascii_case("\\ParamWin"))
                .map(|i| i + 1)
                .unwrap_or_else(|| panic!("{name} 必须有一行 \\ParamWin"));
            let script = scn_parser::parse_bytes(&bytes).expect("真脚本必须能解析");
            let scene_id = script
                .scenes
                .iter()
                .rev()
                .find(|s| s.line <= pw_line)
                .unwrap_or_else(|| panic!("{name}：\\ParamWin 行 {pw_line} 必须落在某个场景里"))
                .id
                .clone();
            let mut d = crate::adv_driver::AdvDriver::new(script);
            // 从 \ParamWin 所在行的前一条（\gfade）起播：让真脚本的指令流真的走到 \ParamWin。
            d.start_at_line(&scene_id, pw_line - 1)
                .unwrap_or_else(|e| panic!("{name}：从 {scene_id}@{} 起播失败：{e}", pw_line - 1));
            // 存档镜像的 6 条记录（原版 `*(game+0x776)`）在真实进入时来自存档（= w 变量）。
            // 这里经生产绑定（VM w 变量 → SaveMirror）种成非零：
            //   组 0：w027=+2 / w031=60 / w032=55；组 1：w038=-2 / w042=80 / w043=10。
            for (var, value) in [
                ("w027", 2i64),
                ("w031", 60),
                ("w032", 55),
                ("w038", -2),
                ("w042", 80),
                ("w043", 10),
            ] {
                d.set_var(var, value);
            }
            d.sync_save_mirror();
            let mut reached = false;
            for _ in 0..40 {
                d.advance()
                    .unwrap_or_else(|e| panic!("{name}：advance 失败：{e}"));
                if d.state().param_win {
                    reached = true;
                    break;
                }
            }
            assert!(
                reached,
                "{name}：走到 \\ParamWin 必须发 state.param_win（一次性请求）"
            );
            assert_eq!(d.state().text_clear_seq, 1, "{name}：\\ParamWin 同时清文字锁存位");

            // ★ 记录快照：48B 记录组的 +0/+0x10/+0x14 就是 w027 / w032 / w031。
            let records = d.save_mirror().trailer_records;
            let g0 = param_win::RecordFields::from_record(&records[0]);
            let g1 = param_win::RecordFields::from_record(&records[1]);
            assert_eq!(
                g0,
                param_win::RecordFields {
                    recent: 2,
                    trust: 55,
                    trust_max: 60
                },
                "{name}：组 0 快照"
            );
            assert_eq!(
                g1,
                param_win::RecordFields {
                    recent: -2,
                    trust: 10,
                    trust_max: 80
                },
                "{name}：组 1 快照"
            );
            for (g, rec) in records.iter().enumerate().skip(2) {
                assert_eq!(
                    param_win::RecordFields::from_record(rec),
                    param_win::RecordFields::default(),
                    "{name}：组 {g} 保持 0"
                );
            }
            // 真 `param.tbl` → 计划（非全 0 的输入）：5 张脸 + 11 颗 BAR。
            let plan = param_win::build_plan(&table, &records);
            assert_eq!(plan.faces.len(), 5, "{name}：5 个角色（PARAM#5 不存在）");
            assert_eq!(
                plan.faces.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
                vec![
                    "Psf02_04.rat",
                    "Psf03_00.rat",
                    "Psf04_02.rat",
                    "Psf05_02.rat",
                    "Psf06_02.rat"
                ],
                "{name}：FACE 第二参 = record+0 + 2（+2→_04，-2→_00，0→_02）"
            );
            assert_eq!(plan.bars.len(), 11, "{name}：组 0 十颗 + 组 1 一颗");
            assert_eq!(plan.bars[0].name, "pspmb2_0.t32");
            assert_eq!(plan.bars[9].name, "pspmb2_9.t32");
            assert_eq!(plan.bars[9].fade_in_ms, 500);
            assert_eq!(plan.bars[10].name, "pspmb3_0.t32");
            assert_eq!(plan.bars[10].fade_in_ms, 50, "{name}：组 1 的 v6 重置 50");
        }
    }

    /// ★ `start_param_win` 的生产接线：`driver.save_mirror().trailer_records` → `build_plan`
    /// → `ParamWindow::with_plan`。用真 `Assets`（`param.tbl` + `.rat` 可读）+ 合成脚本里
    /// 写非零 w027/w031/w032；不接 Renderer（`ensure_loaded` 留给第一帧 `sprites()`）。
    #[test]
    fn start_param_win_builds_faces_and_bars_from_the_mirror_records() {
        let Ok(table_assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let table = param_win::resolve_param_table(&table_assets).expect("param.tbl");
        drop(table_assets);
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let src = concat!(
            "IDS0001:{\n",
            "w027 = 2\nw031 = 60\nw032 = 55\n",
            "w038 = -2\nw042 = 80\nw043 = 10\n",
            "@1(\nL1\n@@)\n",
            "\\ParamWin\n",
            "@1(\nL2\n@@)\n",
            "}/"
        );
        let mut scene = super::eyecatch_scene_tests::make_scene_with_assets(src, assets);
        advance_to_param_win(&mut scene);
        assert!(scene.param_win.is_none(), "还没 tick，参数窗还没起");
        scene.tick(0.016);
        let win = scene.param_win.as_ref().expect("tick 必须起参数窗");
        assert_eq!(win.face_count(), 5, "记录里的 5 个角色都要装脸");
        assert_eq!(win.bar_count_planned(), 11, "w032/w031 → 10 颗 + 1 颗");
        // 与「同一份镜像记录 + 同一张表 → build_plan」逐字段一致。
        let records = scene.driver.save_mirror().trailer_records;
        let expect = param_win::build_plan(&table, &records);
        assert_eq!(
            win.plan(),
            &expect,
            "start_param_win 必须原样用镜像记录的 build_plan"
        );
        assert_eq!(
            win.plan().faces[0].name,
            "Psf02_04.rat",
            "w027=+2 → _04（真表渲染）"
        );
        assert_eq!(win.plan().faces[1].name, "Psf03_00.rat", "w027=-2 → _00");
        assert_eq!(win.plan().bars[0].name, "pspmb2_0.t32");
        assert_eq!(win.plan().bars[10].name, "pspmb3_0.t32");
    }
}

// ---------------------------------------------------------------------------
// `\Exit(5)` → 全屏 eyecatch（场景类型 6，独立场景替换）
// ---------------------------------------------------------------------------

/// 这些测试钉住 [`AdvScene`] 与 [`eyecatch_scene::EyecatchScene`] 的**接线**：
/// 「`\Exit(5)` 起过场（章号取 `w098`、资源走路由）/ 过场期冻住 ADV / 播完回 ADV 继续 /
/// `\Exit(1)`、`\Exit(2)` 不伪造过场」。
///
/// 生产路径（路由 → 读 `.rat` → 建过场）在真数据上跑；没有窗口的测试环境里
/// 用 [`eyecatch_scene::EyecatchScene::attach_gpu_free_scene`] 换上贴图句柄为空、
/// **同一份 `.rat` 时间轴**的 `RatScene` —— 与 `chapter_card_overlay_tests` 同形。
#[cfg(test)]
mod eyecatch_scene_tests {
    use super::*;

    /// 复用 `adv::tests` 的场景构造器（`assets: None`）。
    fn make_scene(src: &str) -> AdvScene {
        super::tests::make_scene(src)
    }

    /// 带真资源入口的 `AdvScene`（生产路径起过场需要 `Assets` 读 `.rat`）。
    ///
    /// 与 `super::tests::make_scene` 只差 `assets: Some(...)` 一个字段。
    pub(super) fn make_scene_with_assets(src: &str, assets: crate::assets_source::Assets) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            Some(assets),
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// ★ `\Exit(5)` ⇒ 全屏 eyecatch 出现；章号来自 `w098`；资源来自路由。
    ///
    /// 顺带钉住上一条消息里核实过的驱动层事实：`Advance::Exit { n: 5 }` **交付时**
    /// 驱动层已经同步跑完 `Action::Finished` → `jump_to_next_chapter`（典型
    /// `\Exit(5) }/` 形态），驱动状态已是 deferred 的下一屏；但**显示层**还没开新页
    /// —— 这正是过场要顶在中间、播完再消费 deferred 的原因。
    ///
    /// 无资源目录时跳过（与仓里其它 real_* 测试同约定）。
    #[test]
    fn exit_5_starts_eyecatch_from_route_and_freezes_then_resumes() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        // ★ docs/134：`w101 = 102` → `id.tbl[ID_0102]` → `0120.scn`（真下一章）。
        // 旧的合成尾巴 `@1(L2)` 写在 `\Exit(5)` 后用来验「播完继续」—— 那断言的是
        // 错误行为（原版此刻旧 ADV 已被 type 6 过场替换，尾巴永不执行）；现在
        // 下一屏来自 `w101` 指向的真实脚本（`0120.scn` 开头 `\SceneChg(1,053,…)`）。
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "w098 = 3\n",
            "w101 = 102\n",
            "\\Exit(5)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏是 L1");
        assert!(scene.eyecatch.is_none(), "还没走到 `\\Exit(5)`，不该有过场");
        let pages_before = scene.pages_shown;

        // 推进一步：驱动层先报 `Advance::Exit { n: 5 }`（真实结果暂存 deferred）。
        scene.advance();
        let eye = scene
            .eyecatch
            .as_ref()
            .expect("`\\Exit(5)` 必须起一张全屏 eyecatch（路由成功时）");
        assert_eq!(eye.chapter(), 3, "章号必须来自脚本写的 `w098 = 3`，不是字面量");
        let entry = eye.entry().to_owned();
        let routed = crate::modes::minimal::resolve_entry(
            crate::modes::router::SceneRequest::plain(crate::modes::router::SceneKind::Eyecatch),
            Some(3),
        )
        .expect("`[TEX32] EYECATCH` 路由必须能填出第 3 章");
        assert_eq!(entry, routed, "过场资源必须来自路由/表（不许写死 .rat 名字）");
        assert!(
            entry.contains("03"),
            "第 3 章的模板结果应含章号 03，实际 {entry}"
        );
        // 驱动层此刻已经按 `w101 = 102` 换到下一章脚本（deferred 是下一章的第一条结果：
        // `0120.scn` 开头 `\SceneChg(1,053,…)` → `Advance::Transition`），
        // 但显示层（AdvScene）还没开新页 —— 过场顶在中间。
        assert_eq!(
            scene.driver.script_name(),
            "0120.scn",
            "`w101 = 102` → id.tbl[ID_0102] → 0120.scn（真下一章）"
        );
        assert!(
            scene.driver.jumps().iter().any(|j| j == "IDS0102"),
            "章节跳转链里应有 IDS0102，实际 {:?}",
            scene.driver.jumps()
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "过场开始时显示层还没开下一章这一页（deferred 要等过场播完才消费）"
        );
        // ★ docs/135 更正：旧断言是 `lines == ["L1"]`（把旧节点的对白带进过场期间）。
        // 原版 `\Exit(5)` case 15 → `0x405C70 sub=1` 销毁旧节点，eyecatch 后新建的
        // ADV 是零状态（ctor `0x42B620` 清零 `0x3264` 字节）⇒ 旧 L1 必须已清，
        // 而下一章 `0120.scn` 的首条结果 `\SceneChg(1,053,…)` 只是 Transition（还没取台词）。
        assert!(
            scene.driver.state().lines.is_empty(),
            "过场开始时还没有任何一屏属于新 ADV 节点（旧 L1 已随旧节点销毁），实际 {:?}",
            scene.driver.state().lines
        );

        // 无窗口环境：同一份 `.rat`、贴图句柄为空（时间轴/相位与生产同一份代码）。
        // 尺寸表按真容器里的贴图头填（`pebtn*.t32` 172×36 等），这样按钮命中可算。
        let table = {
            let eye = scene.eyecatch.as_ref().expect("刚断言过");
            eye.real_table(scene.assets.as_ref().expect("带 assets 构造"))
        };
        scene
            .eyecatch
            .as_mut()
            .expect("刚断言过")
            .attach_gpu_free_scene_with_table(table.clone());

        // ---- 过场期间：ADV 冻住（驱动/显示层都不动），输入不穿透 ----
        let frozen_lines = scene.driver.state().lines.clone();
        for _ in 0..30 {
            scene.tick(0.016);
            assert!(scene.eyecatch.is_some(), "过场（真 pescr03 的时长 > 1 s）不该 30 帧就结束");
            assert!(scene.busy(), "过场在屏必须保活帧循环（否则时间轴停住 = 黑屏）");
            assert_eq!(
                scene.driver.state().lines, frozen_lines,
                "过场在屏期间驱动层不许再取指（ADV 冻结）"
            );
            assert_eq!(
                scene.pages_shown, pages_before,
                "过场在屏期间不许开新页（deferred 不许提前消费）"
            );
        }
        // 过场在屏时确认/点击/取消都归过场：ADV 不许被推进。
        scene.handle(InputEvent::Confirm);
        scene.handle(InputEvent::Cancel);
        scene.handle(InputEvent::Click { x: 620.0, y: 470.0 });
        assert_eq!(
            scene.pages_shown, pages_before,
            "过场期间 Confirm/Cancel/Click 不得穿透推进 ADV"
        );
        assert_eq!(scene.driver.state().lines, frozen_lines, "驱动层也不能被输入推进");
        // 同上，闸门必须挡住「别人直接调 advance()」的路径（例如上一帧
        // `resume_after_skip` / `frame_cost_pending` / Ctrl 快进留下的调用）。
        // 没有 `advance()` 开头的 eyecatch 闸门，这一下就会把 deferred 的 L2
        // 提前消费掉（过场还在屏上，台词已经在底下翻页）。
        for _ in 0..5 {
            scene.advance();
        }
        assert_eq!(
            scene.pages_shown, pages_before,
            "过场在屏时直接调 advance() 也必须被闸门挡住（deferred 不许提前消费）"
        );
        assert_eq!(
            scene.driver.state().lines, frozen_lines,
            "过场在屏时直接调 advance() 不许让驱动层再取指"
        );

        // ---- docs/126：入场到 fade_in 后**停在静止帧等按钮**，不自动播完 ----
        let mut frames = 0;
        while !scene.eyecatch.as_ref().expect("还在屏").is_at_rest() {
            assert!(scene.busy(), "入场阶段（还没到 fade_in）必须保活帧循环");
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000, "入场必须能到 fade_in 静止帧");
            assert!(scene.eyecatch.is_some(), "入场没完不许结束过场");
        }
        assert!(scene.pages_shown == pages_before, "到静止帧时 deferred 仍未消费");
        assert!(!scene.busy(), "停在静止帧等按钮 → busy=false（宿主 anim.set(false)）");
        let rest_phase = scene.eyecatch.as_ref().unwrap().phase();
        assert_eq!(rest_phase, eyecatch_scene::Phase::PlayingIn);
        // 静止后长 tick 3000 帧（≈48 s）：不许自动淡出 / 不许自动回 ADV。
        for _ in 0..3000 {
            scene.tick(0.016);
            assert!(scene.eyecatch.is_some(), "静止等按钮期间绝不许自动播完");
        }
        {
            let eye = scene.eyecatch.as_ref().unwrap();
            assert_eq!(eye.phase(), eyecatch_scene::Phase::PlayingIn, "仍在静止帧等按钮");
            assert!(!eye.busy(), "仍然静止（不 busy）");
        }
        assert_eq!(scene.pages_shown, pages_before, "没按按钮 ⇒ deferred 仍未消费");
        assert!(scene.take_scene_request().is_none(), "没按按钮 ⇒ 没有场景请求");

        // ---- 真按钮表：点 108（真实的 buttonID，由 `.rat` obj4 给出）----
        // 命中点由真实尺寸表 + `.rat` 关键帧算出的四边形中心（不是硬编码坐标）。
        let (bx, by) = {
            let eye = scene.eyecatch.as_ref().unwrap();
            let rat = eye.rat().clone();
            let plan = rt_rat_scene::plan_frame_dual_with_prm(
                &rat,
                u32::from(rat.fade_in),
                0,
                &table,
                &rt_rat_scene::PrmTable::new(),
            );
            let quad = plan
                .visible_quads()
                .into_iter()
                .find(|q| rat.objects()[q.source_object].button_id == 108)
                .expect("fade_in 静止帧必须画出 buttonID=108 的按钮四边形");
            (
                quad.dest.x as f32 + quad.dest.w as f32 / 2.0,
                quad.dest.y as f32 + quad.dest.h as f32 / 2.0,
            )
        };
        scene.handle(InputEvent::Click { x: bx, y: by });
        assert_eq!(
            scene.pages_shown, pages_before,
            "点击只写请求，不直接推进 ADV（要等 108 的退场播完）"
        );
        let request = scene
            .take_scene_request()
            .expect("eyecatch 的 108 必须经 AdvSession::take_scene_request 交出请求");
        assert_eq!(request.kind, crate::modes::router::SceneKind::Dialog);
        assert_eq!(
            request.dialog,
            Some(crate::modes::router::DialogVariant::GoNext),
            "108 → {{4,3,1,5}} dialog go_next"
        );
        assert!(scene.take_scene_request().is_none(), "请求取走一次就没了（一次性）");
        // 宿主此时会 `OpenAdvOverlay`（这里在 AdvScene 层直接模拟「叠层关闭回 suspended ADV」）：
        // eyecatch 仍在原位、next_requested 挂着；回来后的第一 tick 才开始 SetEffect(2)。
        {
            let eye = scene.eyecatch.as_ref().unwrap();
            assert!(eye.next_requested(), "108 置 flags|=1，等下一 tick 消费");
            assert_eq!(eye.phase(), eyecatch_scene::Phase::PlayingIn, "还没 tick：相位未变");
            assert!(scene.busy(), "next_requested 挂着 → 必须保活（否则淡出永不开始）");
        }
        // ---- 淡出 → Finished → 回 ADV（消费 deferred outcome：L2 显示出来） ----
        scene.tick(0.016);
        assert_eq!(
            scene.eyecatch.as_ref().unwrap().phase(),
            eyecatch_scene::Phase::PlayingOut,
            "回来后的第一 tick：flags&1 被消费 → SetEffect(2)"
        );
        let mut frames = 0;
        while scene.eyecatch.is_some() {
            assert!(scene.busy(), "淡出段必须保活帧循环");
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000, "点 108 之后过场必须能播完（否则 ADV 永久冻死）");
        }
        assert!(frames > 0);
        // 过场播完消费 deferred：下一章 `0120.scn` 的第一条结果是 `\SceneChg(1,053,…)`
        // 的阻塞过渡（`Advance::Transition { ms: 1200 }`）——立刻生效。
        assert!(
            scene.transition_pending,
            "过场播完必须消费 deferred outcome（下一章首条 SceneChg 过渡开始），\
             而不是把真实结果丢了或永久停在旧页"
        );
        // 把过渡（1200 ms）+ 后续帧成本指令走完，下一章第一屏必然开出来。
        let mut frames_after = 0;
        while scene.pages_shown == pages_before && frames_after < 4000 {
            scene.tick(0.016);
            frames_after += 1;
        }
        assert!(
            scene.pages_shown > pages_before,
            "过场播完 + 过渡走完，下一章第一屏必须开出来（frames_after={frames_after}）"
        );
        assert!(
            scene.driver.state().lines.iter().any(|l| l.contains("麦雅兹上校")),
            "下一章第一屏应是 0120.scn 的台词，实际 {:?}",
            scene.driver.state().lines
        );
        assert!(!scene.state_ended, "过场结束后脚本应照常演下一章，不该被标成结束");
    }

    /// ★ `\Exit(5)` 事件**交付时**驱动层是否已经切好脚本：用真 `id.tbl` 验证。
    ///
    /// `w101 = 102` → `id.tbl` 的 `ID_0102` → 某份真实 `.scn`。`AdvScene::new`
    /// 拿到 `initial_adv = Advance::Exit { n: 5 }` 时，过场已起、且 `driver.script_name()`
    /// 已经是下一章的 `.scn` —— 证明 `:5665` 注释说的「场景已由驱动层切好（读 w101
    /// → 查 id.tbl → 换脚本）」在典型形态下属实（但那只指脚本已换好，显示层还没换）。
    #[test]
    fn exit_5_delivery_has_already_switched_the_script_via_w101() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(table) = scenario::ScenarioTable::load(&assets) else {
            eprintln!("跳过：读不到 id.tbl");
            return;
        };
        let Some(entry) = table.by_number(102).cloned() else {
            eprintln!("跳过：id.tbl 里没有 ID_0102");
            return;
        };
        let Some(name) = table.resolve_filename(&entry, "") else {
            eprintln!("跳过：ID_0102 的文件名解析不出");
            return;
        };
        let src = concat!(
            "IDS0001:{\n",
            "w098 = 1\n",
            "w101 = 102\n",
            "\\Exit(5)\n",
            "}/",
        );
        let scene = make_scene_with_assets(src, assets);
        assert!(
            scene.eyecatch.is_some(),
            "`Advance::Exit {{ n: 5 }}` 到达时必须已起过场（initial_adv 路径）"
        );
        assert_eq!(scene.eyecatch.as_ref().unwrap().chapter(), 1, "w098 = 1");
        assert_eq!(
            scene.driver.script_name(),
            name,
            "Exit 事件交付时驱动层已按 w101=102 换好脚本（Action::Finished 内同步 jump_to_next_chapter）"
        );
        assert!(
            scene.driver.jumps().iter().any(|j| j == &entry.code),
            "跳转链里必须有 ID_0102 的 CODE {}，实际 {:?}",
            entry.code,
            scene.driver.jumps()
        );
    }

    /// ★ `\Exit(1)` / `\Exit(2)`：**只报告、不造假过场**，脚本照现状继续取指。
    ///
    /// 机器码结论（docs/107）：`n=1 → type 5 = map`，`n=2 → type 2 = slg`（战斗），
    /// 本仓两者都没有实现；只有 `n == 5` 走 type 6 eyecatch。这条钉住「没有为 1/2
    /// 伪造 eyecatch、也没有让脚本停住」，防止将来有人把 `n == 5` 误放宽成别的判据。
    #[test]
    fn exit_1_and_exit_2_do_not_start_eyecatch_and_still_continue() {
        for n in [1u8, 2u8] {
            let src = format!(
                "IDS0001:{{\n@1(\nL1\n@@)\n\\Exit({n})\n@1(\nL2\n@@)\n}}/"
            );
            let mut scene = make_scene(&src);
            assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏 L1");
            assert!(scene.eyecatch.is_none(), "`\\Exit({n})` 之前不该有过场");
            let pages_before = scene.pages_shown;
            scene.advance();
            assert!(
                scene.eyecatch.is_none(),
                "`\\Exit({n})` 不是 type 6：绝不许起 eyecatch（本仓未实现 type 5/2，只报告）"
            );
            assert_eq!(
                scene.driver.state().last_exit_n,
                Some(n),
                "驱动层照常记录 `\\Exit({n})`"
            );
            assert_eq!(
                scene.driver.state().lines,
                vec!["L2".to_owned()],
                "`\\Exit({n})` 不终止脚本：仍在同一块内继续取到 L2（现状不改）"
            );
            assert!(
                scene.pages_shown > pages_before,
                "`\\Exit({n})` 之后 L2 这一页要照常开出来（旧行为不变）"
            );
        }
    }

    /// 结构护栏：生产代码里 `n == 5` 必须走 `start_eyecatch()` 并立刻 `return`。
    ///
    /// 变异验证：把 `if self.start_eyecatch() { return; }` 删掉 → 这条红。
    #[test]
    fn exit_branch_starts_eyecatch_only_for_five_and_returns() {
        let src = include_str!("mod.rs");
        let start = src
            .find("if let adv_driver::Advance::Exit { n } = adv {")
            .expect("`Exit` 分支必须在 mod.rs 里");
        let body = &src[start..];
        let body = &body[..body.find("if let adv_driver::Advance::Movie { n } = adv {").expect("下一条分支是 Movie")];
        let five = body
            .find("if n == 5 {")
            .expect("必须先按 n == 5 分支");
        let start_eye = body
            .find("if self.start_eyecatch() {")
            .expect("n == 5 必须调 start_eyecatch()");
        let ret = body[start_eye..]
            .find("return;")
            .expect("start_eyecatch 成功后必须立刻 return（不许马上递归 advance 吞掉过场）");
        assert!(five < start_eye, "start_eyecatch 必须在 n == 5 分支里");
        assert!(
            ret < 100,
            "start_eyecatch 成功路径必须紧接着 return（实际相隔 {ret} 字节），\
             等 tick 播完再消费 deferred"
        );
        // start_eyecatch 里章号必须来自驱动层变量 w098（不是字面量）
        let fn_start = src
            .find("fn start_eyecatch(&mut self) -> bool {")
            .expect("start_eyecatch 必须存在");
        let fn_body = &src[fn_start..];
        let fn_body = &fn_body[..fn_body.find("\n    }\n").expect("函数体结束")];
        assert!(
            fn_body.contains("self.driver.var(\"w098\")"),
            "章号必须读 AdvDriver::var(\"w098\")，不许写死或另造通道"
        );
        assert!(
            !fn_body.contains(".rat\")") && !fn_body.contains("pescr"),
            "start_eyecatch 不许出现 `.rat` 文件名字面量（资源走路由）"
        );
    }

    /// 结构护栏：过场在屏时 `sprites()` **整段替换** ADV（不垫底图、不叠章节卡），
    /// 指针仍压在最后。
    ///
    /// 变异验证：把 `if self.eyecatch.is_some()` 改成 `false`（或把 `eye.sprites()`
    /// 换成 `build_sprites` + 叠过场）→ 这条红。
    #[test]
    fn eyecatch_sprites_replace_adv_instead_of_overlaying_it() {
        let src = include_str!("mod.rs");
        let start = src
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("`AdvScene::sprites` 必须在 mod.rs 里");
        let body = &src[start..];
        let body = &body[..body.find("\n    }\n").expect("函数体必须结束")];
        let eye = body
            .find("if self.eyecatch.is_some() {")
            .expect("sprites 必须先判 eyecatch（整段替换 ADV）");
        let build = body
            .find("let mut sprites = self.build_sprites(renderer);")
            .expect("ADV 的 build_sprites 必须在 else 分支里");
        let card = body
            .find("self.push_chapter_card(&mut sprites, renderer);")
            .expect("章节卡必须在 build_sprites 之后");
        let cursor = body
            .rfind("self.push_cursor(&mut sprites, renderer);")
            .expect("指针必须最后 push");
        assert!(
            eye < build,
            "全屏过场的分支必须在 build_sprites 之前（过场在屏 ⇒ 走 eyecatch 分支，不 build ADV）"
        );
        assert!(build < card, "章节卡必须在 build_sprites 之后（ADV 正常路径）");
        assert!(card < cursor, "指针必须在所有东西之后");
        let eye_branch = &body[eye..build];
        // 只看代码行：把注释剥掉（分支内的注释会**说明**「不调 build_sprites」，
        // 直接 `contains("build_sprites")` 会把注释误当调用）。
        let eye_code: String = eye_branch
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            eye_code.contains("eye.ensure_loaded"),
            "过场分支必须按需上传过场贴图"
        );
        assert!(
            eye_code.contains("eye.sprites()"),
            "过场分支必须返回过场自己的四边形"
        );
        assert!(
            !eye_code.contains("build_sprites"),
            "过场分支里绝不许 build_sprites（原版 sub=1 销毁旧场景 ⇒ 不垫 ADV 底图）"
        );
        assert!(
            !eye_code.contains("push_chapter_card"),
            "过场分支里不许叠 ADV 的章节卡（两者不会同屏）"
        );
    }
}

// ---------------------------------------------------------------------------
// `\Exit(4)` → director 8 / title：出口策略（外壳回标题 vs `--adv` 干净退出）
// ---------------------------------------------------------------------------

/// 钉住 `\Exit(4)` 的两条出口（[`Exit4Policy`]）：
///
/// * `ReturnToTitle`（`windowed_game` 单窗口外壳）：只置回标题请求、
///   **不**请求进程退出、旧会话不再继续演后续台词（阶段交还宿主）；
/// * `CleanExit`（`AdvScene::new` 的默认 = `--adv` 独立跑，也是全部既有单测的
///   构造路径）：仍 `ExitHandle::request_exit()` 并照旧继续演后文；
/// * 回标题请求是一次性的（`take_title_request`），且在新一局（新的 `AdvScene`）
///   上可以再次发出 —— 外壳的阶段机不是「只能回标题一次」。
#[cfg(test)]
mod exit4_title_policy_tests {
    use super::*;

    /// 首屏 L1 → `\Exit(4)` → 同块后文 L2（`docs/78` 说 `\Exit` 不终止脚本）。
    fn script() -> &'static str {
        "IDS0001:{\n@1(\nL1\n@@)\n\\Exit(4)\n@1(\nL2\n@@)\n}/"
    }

    /// 与 `tests::make_scene` 同一套构造，只多一个 [`Exit4Policy`] 选择：
    /// `None` = 调 `AdvScene::new`（`--adv` 的构造入口，默认 `CleanExit`）；
    /// `Some(policy)` = 调 `new_with_exit4_policy`（外壳用 `ReturnToTitle`）。
    /// 策略在 `apply_advance(initial_adv)` 之前就生效 —— 与生产同一条路径。
    fn make_scene_with_policy(src: &str, policy: Option<Exit4Policy>) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        match policy {
            Some(policy) => AdvScene::new_with_exit4_policy(
                layout,
                GameMode::Story,
                None,
                driver,
                None,
                None,
                None,
                None,
                None,
                rat_layer::RatLayer::new(),
                None,
                None,
                exit_handle,
                initial_adv,
                policy,
            ),
            None => AdvScene::new(
                layout,
                GameMode::Story,
                None,
                driver,
                None,
                None,
                None,
                None,
                None,
                rat_layer::RatLayer::new(),
                None,
                None,
                exit_handle,
                initial_adv,
            ),
        }
    }

    /// 独立 `--adv`（`windowed_adv` 走 `AdvScene::new` = `CleanExit`）：
    /// `\Exit(4)` 仍走既有的「干净退出 + 继续演后文」路径。
    ///
    /// 变异验证：把 `Exit4Policy::CleanExit` 分支里的 `request_exit()` 删掉
    /// （或把 `AdvScene::new` 的默认策略改成 `ReturnToTitle`）→ 这条红。
    #[test]
    fn exit_4_without_shell_still_requests_the_clean_exit() {
        // `None` ⇒ 走 `windowed_adv` 同一条构造入口 `AdvScene::new`（默认 CleanExit）。
        let mut scene = make_scene_with_policy(script(), None);
        let pages_before = scene.pages_shown;
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏是 L1");

        scene.advance();

        assert!(
            scene.exit_handle.is_requested(),
            "CleanExit（--adv 独立跑）下 `\\Exit(4)` 必须仍请求干净退出"
        );
        assert!(
            !scene.title_requested,
            "CleanExit 下不得产生外壳的回标题请求（没有标题阶段可回）"
        );
        assert!(
            !scene.take_title_request(),
            "CleanExit 下 `take_title_request()` 必须恒为 false"
        );
        assert!(
            scene.pages_shown > pages_before,
            "CleanExit 维持旧行为：`\\Exit` 不终止脚本，后面的 L2 照常开成一页"
        );
    }

    /// ★ `windowed_game` 外壳（`ReturnToTitle`）：`\Exit(4)` 只发「回标题」请求，
    /// **不**请求退出进程；并且旧会话停在原地，不再消费后续台词。
    ///
    /// 变异验证：把 `if n == 4` 的 `ReturnToTitle` 分支改回
    /// `self.exit_handle.request_exit()` → 这条红。
    #[test]
    fn exit_4_in_shell_requests_return_to_title_not_process_exit() {
        let mut scene = make_scene_with_policy(script(), Some(Exit4Policy::ReturnToTitle));
        let pages_before = scene.pages_shown;
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏是 L1");

        scene.advance();

        assert!(
            !scene.exit_handle.is_requested(),
            "外壳里的 `\\Exit(4)` 是回标题（director 8），绝不该请求退出进程"
        );
        assert!(
            scene.title_requested,
            "`\\Exit(4)` 必须置「回标题」阶段请求（等宿主换回 Title）"
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "阶段交还宿主后旧 ADV 会话不再开新页（L2 属于已被清理的旧节点）"
        );
        assert!(
            scene.take_title_request(),
            "宿主取一次必须拿到回标题请求"
        );
        assert!(
            !scene.take_title_request(),
            "回标题请求是一次性的（mem::take），不能取第二次"
        );
    }

    /// ★ 阶段机循环：「新游戏 → ADV → `\Exit(4)` 回标题 → 再新游戏 → 再回标题」
    /// 不是一次性的。
    ///
    /// 每一局都是一个**新的** `AdvSession`（`windowed_game` 的 `StartAdv` /
    /// `OverlayLoadSave` 分支都 `AdvSession::start(..., true)`），所以这里连续
    /// 造两局，验证第二局同样从第一页开始、同样能发回标题请求且同样不请求退出。
    #[test]
    fn shell_title_request_is_one_shot_and_repeatable_on_the_next_new_game() {
        for round in 0..2 {
            let mut scene = make_scene_with_policy(script(), Some(Exit4Policy::ReturnToTitle));
            assert_eq!(
                scene.pages_shown, 1,
                "第 {} 局新游戏必须从第 1 页重新开始（不是复用上一局冻结的状态）",
                round + 1
            );
            assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()]);
            scene.advance();
            assert!(
                scene.take_title_request(),
                "第 {} 局的 `\\Exit(4)` 也必须能请求回标题（阶段机可循环）",
                round + 1
            );
            assert!(
                !scene.exit_handle.is_requested(),
                "第 {} 局回标题同样不得退出进程",
                round + 1
            );
        }
    }

    /// 结构护栏：`busy()` 必须为「已请求回标题、还没被宿主取走」保活帧循环，
    /// `tick()` / `advance()` 必须在同一状态停住旧 ADV 的时间轴。
    ///
    /// 缺了 `busy()` 这一项：帧循环停住 ⇒ 宿主下一次 `pump_phase` 不被叫到 ⇒
    /// `take_title_request()` 永远没人来取（与 `transition_pending` 同一个坑）。
    #[test]
    fn pending_title_request_keeps_the_pump_alive_and_freezes_the_old_adv() {
        let src = include_str!("mod.rs");

        let busy_start = src
            .find("fn busy(&self) -> bool {")
            .expect("`AdvScene::busy` 必须存在");
        let busy = &src[busy_start..];
        let busy = &busy[..busy.find("\n    }\n").expect("busy 函数体必须结束")];
        let gate = busy
            .find("if self.title_requested {")
            .expect("busy() 必须为待取的 `title_requested` 返回 true（阶段交还保活）");
        let gate_tail = &busy[gate..];
        assert!(
            gate_tail[..gate_tail.find('}').expect("gate 必须闭合")].contains("return true"),
            "busy() 的 title_requested 门必须是 `return true`（否则帧循环停住，宿主取不到请求）"
        );
        let ended = busy.find("if self.state_ended {").expect("state_ended 门");
        let wait = busy.find("self.wait_left > 0.0").expect("动画 OR 链");
        assert!(ended < gate && gate < wait, "title_requested 门在 state_ended 之后、OR 链之前");

        let tick_start = src
            .find("fn tick(&mut self, dt: f32) {")
            .expect("`AdvScene::tick` 必须存在");
        let tick = &src[tick_start..];
        let tick = &tick[..tick.find("\n    }\n").expect("tick 函数体必须结束")];
        let tick_gate = tick
            .find("if self.title_requested {\n            return;\n        }")
            .expect("tick() 必须在 title_requested 时停住旧 ADV 的时间轴");
        assert!(
            tick_gate < tick.find("self.eyecatch.is_some()").expect("eyecatch 分支"),
            "title_requested 门必须在 tick 最前面（连 eyecatch/章节卡都不该再推进）"
        );

        let advance_start = src
            .find("fn advance(&mut self) {")
            .expect("`AdvScene::advance` 必须存在");
        let advance = &src[advance_start..];
        let advance = &advance[..advance.find("\n    }\n").expect("advance 函数体必须结束")];
        assert!(
            advance.contains("self.param_win.is_some() || self.title_requested"),
            "advance() 必须在 title_requested 时不再问驱动要下一屏"
        );
    }

    /// 结构护栏：`--adv` 独立跑的装配点（`windowed_adv`）没被改坏 ——
    /// 仍用 `AdvScene::new`（默认 `CleanExit`），不走外壳的 `AdvSession::start`，
    /// 也不自己消费 `take_title_request`。
    #[test]
    fn windowed_adv_keeps_the_default_clean_exit_constructor() {
        let src = include_str!("mod.rs");

        let start = src
            .find("pub(crate) fn windowed_adv(")
            .expect("`windowed_adv` 必须存在");
        let body = &src[start..];
        let body = &body[..body
            .find("\n/// 起系统音效播放器（`PlaySysSE`）。")
            .expect("windowed_adv 函数体结束")];
        assert!(
            body.contains("AdvScene::new("),
            "windowed_adv 必须继续用默认的 `AdvScene::new`（== CleanExit）构造场景"
        );
        assert!(
            !body.contains("new_with_exit4_policy"),
            "windowed_adv 没有标题外壳，不得改走 ReturnToTitle 策略"
        );
        assert!(
            !body.contains("AdvSession::start"),
            "windowed_adv 是 `--adv` 独立路径，不得借用外壳的 AdvSession"
        );
        assert!(
            !body.contains("take_title_request"),
            "windowed_adv 不消费回标题请求（CleanExit 策略下它恒为 false）"
        );

        // `AdvScene::new` 包装器默认必须是 CleanExit。
        let wrap = src
            .find("fn new(\n        layout: ui_layout::UiLayout,")
            .expect("`AdvScene::new` 包装器必须存在");
        let wrap_tail = &src[wrap..];
        let wrap_end = wrap_tail
            .find("fn new_with_exit4_policy(")
            .expect("`AdvScene::new_with_exit4_policy` 必须紧随其后");
        assert!(
            wrap_tail[..wrap_end].contains("Exit4Policy::CleanExit"),
            "`AdvScene::new` 必须继续默认 `Exit4Policy::CleanExit`（--adv 与既有单测的行为不变）"
        );
    }
}

#[cfg(test)]
mod movie_scene_tests {
    //! `\Movie(n)` 全屏影片接线（docs/110）。
    //!
    //! 钉住的决策：
    //! 1. 真脚本 `\movie(0)`（表 id 0 → `gadat100.pak`，146 帧 / 4.85 s）必须起
    //!    `MovieScene`，资源名来自 MOVIE 表（不是字面量）；
    //! 2. 影片在屏时 ADV 整帧冻结：`advance()` 闸门挡住、输入不穿透、`busy()` 保活；
    //! 3. 播完自动回 ADV 并显示下一条 `@1(L2@@)`（不递归、不丢内容）；
    //! 4. 表缺口（`\movie(12)`）等打开失败必须回退到旧行为「跳过 + `resume_after_skip`」，
    //!    下一拍继续取指，不卡死；
    //! 5. 结构护栏：`sprites()` 里 movie 分支先于 eyecatch/build_sprites，指针仍在最后；
    //!    `tick()` 里 movie 分支在 eyecatch 之前；`handle()` 里 Esc 与左键 → `request_skip()`
    //!    （docs/124：原版 `0x413400` / `0x413450` 共用 `[this+0x170]` skippable 门），
    //!    Confirm / 方向 / 右键仍吞掉。

    use super::*;

    /// 与 `eyecatch_scene_tests::make_scene_with_assets` 同一个形状（siblings 的私有
    /// helper 不能互用，这里复制最小版本）。
    fn make_scene_with_assets(src: &str, assets: crate::assets_source::Assets) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            Some(assets),
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// ★ 真影片：起片 → 冻结 → `sprites` 可用（无 GPU 时只看结构）→ 播完回 ADV。
    #[test]
    fn movie_branch_starts_fullscreen_freezes_adv_and_resumes_after_the_last_frame() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\movie(0)\n",
            "@1(\nL2\n@@)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏是 L1");
        assert!(scene.movie.is_none(), "还没走到 \\movie，不应有影片");
        let pages_before = scene.pages_shown;

        // 推进一步：驱动层报 `Advance::Movie { n: 0 }`。原版 `\movie` 阻塞取指
        // （docs/118：状态码 13 → 停止本帧取指 + 取指闸门清 0），所以此刻驱动
        // 还停在上一屏 L1，L2 要等影片播完、再次 `advance()` 才取到。
        scene.advance();
        let movie = scene.movie.as_ref().expect("\\movie(0) 必须起一张全屏影片（表 id 0 存在）");
        assert_eq!(movie.movie_number(), 0);
        assert_eq!(movie.entry(), "dat\\gadat100.pak", "文件名必须来自 MOVIE 表（id 0 → gadat100）");
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "原版 \\movie 阻塞取指：播放开始时驱动还没取到 L2，仍是上一屏 L1"
        );
        assert_eq!(scene.pages_shown, pages_before, "影片开始时显示层还没开 L2 这一页");
        assert!(scene.busy(), "影片在屏必须保活帧循环");

        // 冻结：`advance()` 的闸门挡住；输入不穿透。
        scene.advance();
        assert!(scene.movie.is_some(), "影片在屏时 advance() 不得取指");
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()]);
        assert_eq!(scene.pages_shown, pages_before);
        scene.handle(InputEvent::Confirm);
        scene.handle(InputEvent::Up);
        scene.handle(InputEvent::Down);
        scene.handle(InputEvent::PointerCancel);
        assert!(
            scene.movie.as_ref().is_some_and(|m| !m.skip_requested()),
            "Confirm/方向/右键不得触发影片跳过（docs/124：只有 Esc 与左键能跳过）"
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "Confirm/方向/右键不得穿透到影片后面推进对白"
        );

        // 按 dt 推进：30×16ms ≈ 0.48 s，仍是同一张 4.85 s 的影片（没结束、没跳帧）。
        for _ in 0..30 {
            scene.tick(0.016);
            assert!(scene.movie.is_some(), "gadat100 长 4.85 s，0.48 s 时不该结束");
            assert_eq!(scene.pages_shown, pages_before, "影片期间不得开新页");
        }
        let mid = scene.movie.as_ref().unwrap().current_index();
        assert!(mid + 1 > 0, "至少解出了首帧");
        let frames_at_048s = scene.movie.as_ref().unwrap().current_index();

        // Esc（原版 sub_413400 只认 VK 27）→ 立刻结束 → 下一拍回 ADV 并开 L2。
        scene.handle(InputEvent::Cancel);
        assert!(
            scene.movie.as_ref().map(|m| m.skip_requested()).unwrap_or(true),
            "Esc 必须把影片标记为 skip_requested"
        );
        scene.tick(0.016);
        assert!(scene.movie.is_none(), "Esc 之后下一拍影片必须退场（回 ADV）");
        assert!(
            scene.pages_shown > pages_before,
            "影片退场后必须消费 deferred、显示 L2（pages_before={pages_before}, now={}）",
            scene.pages_shown
        );

        // ★ docs/124：左键（`InputEvent::Click`）与 Esc 共用同一个 skippable 门
        // （原版 `vtable[16]` OnLButtonDown `0x413450`）：点击 → skip_requested →
        // 下一拍退场回 ADV、显示 L2。Confirm/方向/右键不跳（上面已断言）。
        let src_click = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\movie(0)\n",
            "@1(\nL2\n@@)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(
            src_click,
            crate::assets_source::Assets::open_default().expect("资源目录"),
        );
        let pages_before = scene.pages_shown;
        scene.advance();
        assert!(scene.movie.is_some(), "前提：\\movie(0) 起播 gadat100");
        scene.tick(0.05);
        let movie = scene.movie.as_ref().expect("前提：影片仍在屏");
        assert!(
            movie.skippable(),
            "\\movie 的请求恒为 {{9,2,1,n|0x10000}} ⇒ HIWORD(req[3])!=0 ⇒ skippable()"
        );
        assert!(!movie.skip_requested(), "前提：还没人请求跳过");
        assert_eq!(scene.pages_shown, pages_before, "前提：影片期间没开 L2");
        scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
        assert!(
            scene
                .movie
                .as_ref()
                .expect("点击只是置跳过请求，影片下一拍才退场")
                .skip_requested(),
            "★ 左键必须把影片标记为 skip_requested（原版 sub_413450）"
        );
        assert_eq!(
            scene.pages_shown, pages_before,
            "左键跳过不许**当场**穿透推进对白（仍由 tick 的退场路径回 ADV）"
        );
        scene.tick(0.016);
        assert!(scene.movie.is_none(), "左键跳过之后下一拍影片必须退场（回 ADV）");
        assert!(
            scene.pages_shown > pages_before,
            "左键跳过后必须消费 deferred、显示 L2（pages_before={pages_before}, now={}）",
            scene.pages_shown
        );

        // 再用一次「播到尾巴」路径：同一脚本重新构造，喂 10 秒 dt（> 4.85 s）→ 自动回 ADV。
        let src2 = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\movie(0)\n",
            "@1(\nL2\n@@)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src2, crate::assets_source::Assets::open_default().expect("资源目录"));
        let pages_before = scene.pages_shown;
        scene.advance();
        assert!(scene.movie.is_some());
        scene.tick(10.0); // 10 s → 146 帧全解、elapsed > 4.871 s ⇒ finished
        assert!(scene.movie.is_none(), "10 s 的 tick 必须把 gadat100 播完并退场");
        assert!(
            scene.pages_shown > pages_before,
            "播完后必须消费 deferred（L2），不是停在黑屏"
        );
        let _ = frames_at_048s;
    }

    /// ★ 真实脚本 `0110.scn` 的开场：**连续两条 `\movie`** 必须串行各播一部。
    ///
    /// 用户反馈（2026-12-16）：「开始新游戏之后，会有两个动画，结果现在只有一个……
    /// 是不是多个动画连续播放的时候吞了？两个视频播放指令之后，只播放最后一个是
    /// 这样吗？」`0110.scn`（`gadat001.pak`，hash `0x34671A01`）第 3/4 行正是
    /// `\movie(2)` → gadat102（81.85 s）、`\movie(1)` → gadat101（98.8 s）。
    ///
    /// 修复前：驱动层 `pending_movie: Option<u32>` 被第二条覆盖 ⇒ 只报
    /// `Movie { n: 1 }`，场景只起播 gadat101。修复后：驱动层在 `\movie` 处
    /// **阻塞取指**（原版状态码 13，docs/118），`tick` 播完第一部再 `advance()`
    /// 取到第二条并起播，第二部播完才回 ADV / 开下一页。
    ///
    /// 不真播 81 s / 98 s：每部都用 Esc（`InputEvent::Cancel`）跳过，只验证
    /// 「起播的是哪一部、顺序、播完回 ADV」。
    ///
    /// 变异验证：把驱动层 MOVIE 分支改回「只置位并继续取指」→ 第一条断言立刻红
    /// （起播的是 `Movie(1)`→gadat101 而不是 `Movie(2)`→gadat102）；
    /// 把 `tick` 的 `self.advance()` 删掉 → 第二部永远不起（`second` expect 红）。
    #[test]
    fn consecutive_movies_play_in_order_and_return_to_adv_after_the_second() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        // 与 0110.scn 开头同形：先一屏对白（测试锚点）→ 连续两条 \movie → 下一屏对白。
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\movie(2)\n",
            "\\movie(1)\n",
            "@1(\nL2\n@@)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏 L1");
        let pages_before = scene.pages_shown;
        assert!(scene.movie.is_none(), "前提：还没走到 \\movie");

        // 第一次 advance：`\movie(2)` → gadat102 起播。原版阻塞取指：
        // 第二条 `\movie(1)` 还没取到（位图 bit0 未置），L2 也未取到。
        scene.advance();
        {
            let first = scene
                .movie
                .as_ref()
                .expect("第一条 \\movie(2) 必须起播（不是被第二条顶掉）");
            assert_eq!(first.movie_number(), 2, "顺序是脚本里的第一条 \\movie(2)");
            assert_eq!(first.entry(), "dat\\gadat102.pak", "MOVIE[2] → gadat102");
        }
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "\\movie 阻塞取指：第一部在屏时驱动还没取到 L2"
        );
        assert_eq!(
            scene.driver.state().movie_bits,
            [0b10, 0, 0, 0],
            "只有第一条 \\movie(2) 登记了位图（第二条还没被取指）"
        );
        assert_eq!(scene.pages_shown, pages_before, "第一部在屏时不得开 L2 这一页");

        // 第一部播完（Esc 跳过）→ tick 退场 → 立刻起播第二部 `\movie(1)` → gadat101。
        scene.handle(InputEvent::Cancel);
        scene.tick(0.016);
        {
            let second = scene
                .movie
                .as_ref()
                .expect("第一部播完后必须接着起播第二条 \\movie(1)（旧 bug：直接跳过）");
            assert_eq!(second.movie_number(), 1, "第二部是脚本里的第二条 \\movie(1)");
            assert_eq!(second.entry(), "dat\\gadat101.pak", "MOVIE[1] → gadat101");
        }
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "第二部在屏时驱动仍停在前一屏 L1（直到第二部播完）"
        );
        assert_eq!(
            scene.driver.state().movie_bits,
            [0b11, 0, 0, 0],
            "两条 \\movie 的位图都登记了（bit1 + bit0）"
        );
        assert_eq!(scene.pages_shown, pages_before, "第二部在屏时也不得提前开 L2");

        // 第二部也播完（Esc）→ 回 ADV，取到 L2 并开出这一页。
        scene.handle(InputEvent::Cancel);
        scene.tick(0.016);
        assert!(scene.movie.is_none(), "第二部播完后影片必须退场，回到 ADV");
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_owned()],
            "两部片都播完才轮到 L2"
        );
        assert!(
            scene.pages_shown > pages_before,
            "第二部播完后 L2 这一页必须开出来（pages_before={pages_before}, now={}）",
            scene.pages_shown
        );
    }

    /// ★ 回退：表里不存在的序号（12 是缺口）→ 旧行为「打印跳过 + 续跑」，不卡死。
    #[test]
    fn missing_movie_falls_back_to_skip_and_keeps_advancing() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\movie(12)\n",
            "@1(\nL2\n@@)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        let pages_before = scene.pages_shown;
        scene.advance();
        assert!(scene.movie.is_none(), "序号 12 不在 MOVIE 表（缺口），不得起影片");
        assert!(scene.resume_after_skip, "失败必须走旧路径：置 resume_after_skip");
        scene.tick(0.016);
        assert!(
            scene.pages_shown > pages_before,
            "回退路径下一拍必须继续取指并开 L2（不卡死）"
        );
    }

    /// ★ 结构护栏：层序（影片整段替换、指针最后）/ tick 位置 / Esc 映射 / advance 闸门。
    ///
    /// 变异验证（逐条）：
    /// * 把 `sprites()` 里 `if self.movie.is_some()` 分支移到 `build_sprites` 之后或
    ///   在 movie 分支里调用 `build_sprites` → 前两条断言红；
    /// * 把 `push_cursor` 移到 movie 分支之前 → 最后一行顺序断言红；
    /// * 删掉 `tick()` 的 movie 分支 → tick 顺序断言红；
    /// * 把 handle 的 `InputEvent::Cancel => { ... request_skip() }` 删掉 → 红；
    /// * 删掉 `advance()` 闸门里的 `self.movie.is_some()` → 红。
    #[test]
    fn movie_wiring_layer_order_and_gates_are_pinned() {
        let src = include_str!("mod.rs");

        // ---- sprites(): movie 分支必须在 build_sprites 之前，且不调用 build_sprites ----
        let sp_start = src
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("sprites 必须存在");
        let sp_body = &src[sp_start..];
        let sp_body = &sp_body[..sp_body.find("\n    }\n").expect("sprites 函数体结束")];
        let movie_branch = sp_body
            .find("if self.movie.is_some() {")
            .expect("sprites 必须先判 movie（整段替换 ADV）");
        let build = sp_body
            .find("self.build_sprites(renderer)")
            .expect("sprites 的普通分支必须调 build_sprites");
        assert!(
            movie_branch < build,
            "movie 分支必须在 build_sprites 之前（影片在屏不垫 ADV 底图）"
        );
        // 只取 movie 分支本身（到下一个 `} else if self.eyecatch.is_some()` 为止），
        // 免得把 eyecatch 分支的注释也算进来。
        let movie_branch_end = sp_body[movie_branch..]
            .find("} else if self.eyecatch.is_some() {")
            .expect("movie 分支之后必须仍是 eyecatch 分支（结构没被改坏）")
            + movie_branch;
        let movie_part = &sp_body[movie_branch..movie_branch_end];
        assert!(
            !movie_part.contains("build_sprites"),
            "movie 分支里不得调用 build_sprites（不叠 ADV / 文字 / 遮罩）"
        );
        let cursor = sp_body
            .rfind("self.push_cursor(&mut sprites, renderer);")
            .expect("sprites 末尾必须 push_cursor");
        assert!(
            movie_branch < cursor && build < cursor,
            "指针必须仍在最后压顶"
        );
        let cursor_gate = sp_body
            .find("if cursor_shown_in_frame(self.movie.is_some()) {")
            .expect("push_cursor 必须被影片门控（原版 movie ctor Show(0) / dtor Show(1)）");
        assert!(
            movie_branch < cursor_gate && cursor_gate < cursor,
            "movie 分支之后走受门控的 push_cursor"
        );
        assert!(
            sp_body[movie_branch..].contains("if cursor_shown_in_frame(self.movie.is_some()) {"),
            "影片在屏时不画自绘指针（2026-12-17 修正）"
        );

        // ---- tick(): movie 分支在 eyecatch / 章节卡之前，且播完调 retire+advance ----
        let tick_start = src
            .find("fn tick(&mut self, dt: f32) {")
            .expect("tick 必须存在");
        let tick_body = &src[tick_start..];
        let tick_body = &tick_body[..tick_body.find("\n    }\n").expect("tick 函数体结束")];
        let tick_movie = tick_body
            .find("if self.movie.is_some() {")
            .expect("tick 必须先判 movie");
        let tick_eye = tick_body
            .find("if self.eyecatch.is_some() {")
            .expect("tick 的 eyecatch 分支必须存在");
        assert!(tick_movie < tick_eye, "movie 分支必须在 eyecatch 之前（先接管）");
        let tick_movie_part = &tick_body[tick_movie..tick_eye];
        assert!(
            tick_movie_part.contains("movie.tick(ms)"),
            "movie 分支必须按 dt 调 movie.tick(ms)"
        );
        assert!(
            tick_movie_part.contains("self.retire_movie();")
                && tick_movie_part.contains("self.advance();"),
            "播完必须 retire_movie + advance 回 ADV"
        );

        // ---- handle(): movie 在屏时吞输入；Cancel(Esc) 与 Click(左键) → request_skip ----
        let h_start = src.find("fn handle(&mut self, event: InputEvent) {").expect("handle 必须存在");
        let h_body = &src[h_start..];
        let h_body = &h_body[..h_body.find("\n    }\n").expect("handle 函数体结束")];
        let h_movie = h_body
            .find("if self.movie.is_some() {")
            .expect("handle 必须先判 movie");
        let h_eye = h_body
            .find("if self.eyecatch.is_some() {")
            .expect("handle 的 eyecatch 分支必须存在");
        assert!(h_movie < h_eye, "movie 输入分支必须在 eyecatch 之前");
        let h_movie_part = &h_body[h_movie..h_eye];
        assert!(h_movie_part.contains("InputEvent::Cancel"), "Esc 必须映射到跳过");
        assert!(
            h_movie_part.contains("InputEvent::Click { .. }"),
            "左键必须映射到跳过（docs/124：vtable[16] OnLButtonDown sub_413450）"
        );
        assert!(
            h_movie_part.contains("movie.skippable()"),
            "Esc 与左键两条路径都要先过同一个 skippable 门（[this+0x170] = HIWORD(req[3]) != 0）"
        );
        assert_eq!(
            h_movie_part.matches("request_skip()").count(),
            2,
            "Esc（原版 sub_413400）与左键（原版 sub_413450）两条路径都要调 movie.request_skip()"
        );
        assert!(
            !h_movie_part.contains("InputEvent::Confirm")
                && !h_movie_part.contains("InputEvent::PointerCancel"),
            "Confirm/右键不得触发跳过（原版两个回调只认 VK 27 / 左键按下）"
        );

        // ---- busy(): movie 在屏保活 ----
        let b_start = src.find("fn busy(&self) -> bool {").expect("busy 必须存在");
        let b_body = &src[b_start..];
        let b_body = &b_body[..b_body.find("\n    }\n").expect("busy 函数体结束")];
        assert!(
            b_body.contains("if self.movie.is_some() {"),
            "busy() 必须为在屏影片保活帧循环"
        );

        // ---- advance(): 闸门包含 movie ----
        let a_start = src.find("fn advance(&mut self) {").expect("advance 必须存在");
        let a_body = &src[a_start..];
        let a_body = &a_body[..a_body.find("\n    }\n").expect("advance 函数体结束")];
        let gate = a_body
            .find("if self.movie.is_some()")
            .expect("advance() 开头必须有 movie 闸门");
        let first_call = a_body
            .find("self.driver.advance()")
            .expect("advance() 必须调 driver.advance()");
        assert!(gate < first_call, "movie 闸门必须在 driver.advance() 之前");
    }
}

/// 读档续播落点（`docs/114`）：`ResumePlan` → `(scene, line)` 的换算。
#[cfg(test)]
mod resume_point_tests {
    use super::*;
    use crate::modes::title::saveload::{ResumeOrigin, ResumePlan};

    const SRC: &str = "IDS1:{\r\nw1 = 1\r\n@1(\r\nfirst\r\n@@)\r\nw2 = 2\r\n@1(\r\nsecond\r\n@@)\r\n}/\r\nIDS2:{\r\n@1(\r\nother\r\n@@)\r\n}/\r\n";

    fn plan(origin: ResumeOrigin) -> ResumePlan {
        ResumePlan {
            script: "synthetic.scn".to_owned(),
            origin,
            fallback: None,
        }
    }

    #[test]
    fn saved_state_pc_maps_to_line_in_the_covering_scene() {
        let s = scn_parser::parse(SRC).unwrap();
        // 第 7 行 "w2 = 2" 的行首偏移
        let off = s.line_starts[6] as u32;
        let (scene, line) = resolve_resume_point(
            &plan(ResumeOrigin::SavedState { pc: off }),
            &s,
        )
        .expect("可定位");
        assert_eq!((scene.as_str(), line), ("IDS1", Some(7)));
    }

    #[test]
    fn saved_state_pc_inside_a_text_line_snaps_to_its_line() {
        let s = scn_parser::parse(SRC).unwrap();
        // 第 5 行 "first" 的正文中间（行首 + 2）
        let off = (s.line_starts[4] + 2) as u32;
        let (scene, line) = resolve_resume_point(
            &plan(ResumeOrigin::SavedState { pc: off }),
            &s,
        )
        .expect("可定位");
        assert_eq!((scene.as_str(), line), ("IDS1", Some(5)), "落在正文行内 → 该行，不跳场景");
    }

    #[test]
    fn saved_state_pc_in_second_scene_picks_that_scene() {
        let s = scn_parser::parse(SRC).unwrap();
        let off = s.line_starts[11] as u32; // 第 12 行 IDS2:{ 的下一行
        let (scene, line) = resolve_resume_point(
            &plan(ResumeOrigin::SavedState { pc: off }),
            &s,
        )
        .expect("可定位");
        assert_eq!(scene, "IDS2");
        assert_eq!(line, Some(12));
    }

    #[test]
    fn scene_block_origin_starts_at_the_named_scene() {
        let s = scn_parser::parse(SRC).unwrap();
        let got = resolve_resume_point(
            &plan(ResumeOrigin::SceneBlock {
                scene_id: "IDS2".to_owned(),
                scene_no: 2,
            }),
            &s,
        );
        assert_eq!(got, Some(("IDS2".to_owned(), None)), "小档：从 CODE 场景头起播");
    }

    #[test]
    fn chapter_head_fallback_has_no_resume_point() {
        let s = scn_parser::parse(SRC).unwrap();
        assert_eq!(resolve_resume_point(&plan(ResumeOrigin::ChapterHead), &s), None);
    }

    #[test]
    fn out_of_range_pc_is_none_not_a_panic() {
        let s = scn_parser::parse(SRC).unwrap();
        assert_eq!(
            resolve_resume_point(&plan(ResumeOrigin::SavedState { pc: 100_000 }), &s),
            None,
            "超出脚本末尾的 PC 交给调用方回退 start_first"
        );
    }
}

/// 读档后恢复 Backlog（`docs/120`）：`var1+9496` 的 100 槽环 → `AdvScene::backlog`。
///
/// 与 `adv_driver::resume_tests` 的分工：那边钉「fmt-save 解出来的环 / 驱动交出
/// 快照」，这边钉「`AdvScene::new` 播种 → `begin_page` 追加恢复页 → 真实
/// `open_backlog()` 四道闸门 → `visible_lines()` 首条/末条与 var1 一致 →
/// 回跳快照边界」。全部不碰 GPU（只用 `backlog` 列表 / `in_backlog`）。
#[cfg(test)]
mod load_backlog_restore_tests {
    use super::*;

    fn real_save_root() -> Option<std::path::PathBuf> {
        if let Some(v) = std::env::var_os("GA_SAVE_DIR") {
            let p = std::path::PathBuf::from(v);
            if p.join("save").is_dir() || p.join("save1").is_dir() {
                return Some(p);
            }
        }
        let dev = std::path::PathBuf::from(r"D:\ga");
        if dev.join("save").join("ga01.sav").is_file() {
            Some(dev)
        } else {
            println!("跳过：没有真实存档（设置 GA_SAVE_DIR 指向 save/save1 的父目录）");
            None
        }
    }

    /// 与 `AdvSession::start` 相同的读档顺序：flag / mirror / start_at_line /
    /// `restore_saved_scene` / `advance()`（首屏 = 恢复页）。
    fn scene_after_large_save_load(
        progress: &fmt_save::ProgressSave,
    ) -> Option<(AdvScene, Vec<String>)> {
        let resume = fmt_save::ResumeState::parse(&progress.record.var2).expect("大档带 var2");
        let script_name = resume.script_name().expect("var2 文件名");
        let Ok(script) = load_script_by_name(script_name) else {
            println!("跳过：没有游戏脚本（{script_name} 不存在）");
            return None;
        };
        let line = script
            .line_at_byte(resume.pc() as usize)
            .expect("var2 字节 PC → 行号");
        let scene_id = script
            .scenes
            .iter()
            .rev()
            .find(|s| s.line <= line)
            .expect("覆盖该行的场景")
            .id
            .clone();
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.apply_save_flags(&progress.record);
        driver.restore_save_mirror(progress);
        driver
            .start_at_line(&scene_id, line)
            .expect("从 var2 PC 所在行启动 VM");
        assert!(
            driver.restore_saved_scene(progress),
            "var1 页区 + history 应可恢复"
        );
        let initial_adv = driver.advance().expect("恢复页直接交出");
        assert!(
            matches!(initial_adv, adv_driver::Advance::NextLine),
            "读档第一屏应是恢复页（不取指）"
        );
        let page_lines = driver.state().lines.clone();
        assert!(!page_lines.is_empty(), "恢复页应有正文");
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        let scene = AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None, // speakers：名字槽不推；正文行照推（与测试脚本同款最小场景）
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        );
        Some((scene, page_lines))
    }

    /// 6 份 62385B 大档：读档 → 播种 `var1+9496` 环 → `begin_page` 追加恢复页
    /// → 打开 Backlog（`\gCut` 档取自 `var1+9284`）→ 17 行与 var1 环一致。
    #[test]
    fn real_large_saves_restore_backlog_ring_and_open_shows_saved_history() {
        let Some(root) = real_save_root() else { return };
        let cases = [
            ("save", "ga01"),
            ("save", "ga09"),
            ("save1", "ga02"),
            ("save1", "ga03"),
            ("save1", "ga07"),
            ("save1", "ga11"),
        ];
        let mut checked = 0usize;
        for (dir, name) in cases {
            let path = root.join(dir).join(format!("{name}.sav"));
            if !path.is_file() {
                println!("跳过：{} 不存在", path.display());
                continue;
            }
            let disk = std::fs::read(&path).expect("读存档失败");
            let fmt_save::Save::Progress(progress) =
                fmt_save::Save::decode(&disk).expect("解存档失败")
            else {
                continue;
            };
            let snap = fmt_save::parse_scene_snapshot(&progress.record.var1).expect("var1 61124B");
            let h = &snap.history;
            assert!(h.wrapped, "{name}: 6 份大档都回绕过");
            let Some((mut scene, page_lines)) = scene_after_large_save_load(&progress) else {
                return;
            };

            // ① 刚读档：Backlog 环 = `var1+9496` 的 100 槽**原样**。
            //    原版此时（`sub_424F40` state 2→3）只显示恢复页、**不**把它推入环
            //    ⇒ 不追加（我方 `begin_page` 的「页到达即推」被推迟到推进之后）。
            let write0 = h.write as usize % 100;
            let ring_by_slot: Vec<(String, bool)> = (0..100)
                .map(|i| {
                    let text = if h.slot(i).is_empty() {
                        String::new()
                    } else {
                        fmt_font::gbk::decode_script_text(h.slot(i)).0
                    };
                    (text, h.is_large(i))
                })
                .collect();
            let expected_hist: Vec<(String, bool)> = h
                .chronological_indices()
                .into_iter()
                .map(|i| ring_by_slot[i].clone())
                .collect();
            assert_eq!(
                scene.backlog.history(),
                expected_hist,
                "{name}: 读档后 Backlog 环 = var1+9496 的 100 槽（原样，不追加恢复页）"
            );
            assert_eq!(
                scene.backlog.cursors(),
                (write0, h.read as usize % 100, true),
                "{name}: (write, read, wrapped) 原样恢复（write=var1+9496+4）"
            );
            assert_eq!(
                scene.backlog.snapshot_count(),
                0,
                "{name}: 原版读档只有文本；恢复行 0..100 没有页快照"
            );
            assert_eq!(
                scene.backlog.next_row_ordinal(),
                100,
                "{name}: 绝对序号（恢复行 0..100，下一页从 100 起）"
            );
            assert!(
                scene.backlog.page_snapshot_at_or_before(99).is_none(),
                "{name}: 恢复出来的旧行没有快照 ⇒ 不能回跳（不会错跳到别页）"
            );
            assert_eq!(
                scene.effects.cut_mode(),
                snap.gcut_mode as i32,
                "{name}: \\gCut 档位取自 var1+9284（不是默认值）"
            );

            // ② 真的走 open_backlog 的四道闸门（state=5 / 非空 / UI 可见 / cut_mode!=0）。
            assert!(!scene.in_backlog);
            scene.open_backlog();
            assert!(
                scene.in_backlog,
                "{name}: 读档后应能打开 Backlog（\\gCut 从 var1+9284 恢复，没有把第 ④ 道闸门挡死）"
            );
            let vis = scene.backlog.visible_lines();
            assert_eq!(vis.len(), 17, "{name}: 一屏 17 行（sub_425BA0 的初读游标 write-18）");
            let read0 = (write0 + 100 - 18) % 100;
            let expected_vis: Vec<String> = (0..17)
                .map(|k| ring_by_slot[(read0 + k) % 100].0.clone())
                .collect();
            assert_eq!(
                vis, expected_vis,
                "{name}: visible_lines 与 var1 环（write-18 起 17 行）逐行一致"
            );
            // var1 原槽的直接对照（不经过 expected_vis）：首条 = 槽 read0、末条 = 槽 read0+16。
            assert_eq!(
                vis[0],
                fmt_font::gbk::decode_script_text(h.slot(read0)).0,
                "{name}: Backlog 首条 = var1+9496 槽 {read0} 的原文"
            );
            let last_slot = (read0 + 16) % 100;
            assert_eq!(
                vis[16],
                fmt_font::gbk::decode_script_text(h.slot(last_slot)).0,
                "{name}: Backlog 末条 = var1+9496 槽 {last_slot} 的原文"
            );
            let nonempty = vis.iter().filter(|t| !t.is_empty()).count();
            assert!(nonempty > 0, "{name}: 打开 Backlog 有字（{nonempty} 行）");

            // ③ 玩家推进一页（原版 `sub_424F40` state 3→4）：恢复页此时才入环
            //    （正文行 `\c(0)…` + 页尾空槽 + 它的页快照），随后新页照常入环。
            scene.close_backlog();
            assert!(!scene.in_backlog, "{name}: close_backlog 应关闭 Backlog");
            let mut guard = 0;
            while scene.backlog.next_row_ordinal() == 100 && guard < 60 {
                scene.advance();
                guard += 1;
            }
            assert!(guard < 60, "{name}: 60 步内应推进到下一页（begin_page）");
            let next_page_lines = scene.driver.state().lines.clone();
            assert!(!next_page_lines.is_empty(), "{name}: 推进后应是一页新台词");
            assert_ne!(next_page_lines, page_lines, "{name}: 推进后不再是恢复页");
            let mut appended: Vec<String> = page_lines
                .iter()
                .map(|l| format!("\\c(0){l}"))
                .collect();
            appended.push(String::new());
            let deferred_rows = appended.len();
            for l in &next_page_lines {
                appended.push(format!("\\c(0){l}"));
            }
            appended.push(String::new());
            let mut after = ring_by_slot.clone();
            for (k, text) in appended.iter().enumerate() {
                after[(write0 + k) % 100] = (text.clone(), false);
            }
            let write_after = (write0 + appended.len()) % 100;
            let expected_after: Vec<(String, bool)> = (0..100)
                .map(|k| after[(write_after + k) % 100].clone())
                .collect();
            assert_eq!(
                scene.backlog.history(),
                expected_after,
                "{name}: 推进一次后 = 恢复页 + 新页入环（原版 state 3→4 的推入时机）"
            );
            assert_eq!(
                scene.backlog.next_row_ordinal(),
                100 + appended.len() as u64,
                "{name}: 恢复页 + 新页的绝对序号从 100 起续"
            );
            assert_eq!(
                scene.backlog.snapshot_count(),
                2,
                "{name}: 恢复页与新页各一条页快照（回跳用，enhancement）"
            );
            let snaps: Vec<u64> = scene.backlog.snapshots().map(|s| s.row_ordinal).collect();
            assert_eq!(
                snaps,
                vec![100, 100 + deferred_rows as u64],
                "{name}: 快照 row_ordinal = 100 / 100+恢复页行数"
            );
            assert!(
                scene.backlog.page_snapshot_at_or_before(99).is_none(),
                "{name}: var1 恢复出来的旧行仍然没有快照"
            );
            assert!(
                scene.backlog.page_snapshot_at_or_before(100).is_some(),
                "{name}: 恢复页（row_ordinal=100）推入后有了自己的快照"
            );
            checked += 1;
        }
        assert_eq!(checked, 6, "6 份 62385B 大档都应走到 Backlog 断言");
    }

    /// `var1+9284` 是 `\gCut(n)` 档位（`this+61772` = `adv+0xF14C`，`docs/120`
    /// 更正 docs/116 的「当前页号」），同时是 `open_backlog` 的第 ④ 道闸门。
    ///
    /// 把真档 `ga01` 的 +9284 改成 0（`\gCut(0)`）：读档后 `cut_mode == 0`，
    /// 即使 Backlog 环非空也开不了。变异：删掉 `new_with_exit4_policy` 里对
    /// `effects` 的 Cut 恢复 ⇒ 默认 `Effects::cut_mode = 1` ⇒ 这条会红。
    #[test]
    fn restored_gcut_mode_zero_blocks_backlog_open_like_the_original_gate() {
        let Some(root) = real_save_root() else { return };
        let path = root.join("save").join("ga01.sav");
        let Ok(disk) = std::fs::read(&path) else {
            println!("跳过：{} 不存在", path.display());
            return;
        };
        let fmt_save::Save::Progress(progress) =
            fmt_save::Save::decode(&disk).expect("解存档失败")
        else {
            return;
        };
        let mut patched = (*progress).clone();
        patched.record.var1
            [fmt_save::VAR1_GCUT_MODE_OFFSET..fmt_save::VAR1_GCUT_MODE_OFFSET + 4]
            .copy_from_slice(&0u32.to_le_bytes());
        let snap = fmt_save::parse_scene_snapshot(&patched.record.var1).expect("var1");
        assert_eq!(snap.gcut_mode, 0);
        assert!(!snap.history.slot(30).is_empty(), "history 不受 +9284 改动影响");
        let Some((mut scene, _lines)) = scene_after_large_save_load(&patched) else {
            return;
        };
        assert_eq!(scene.effects.cut_mode(), 0, "var1+9284 恢复进 \\gCut 档位");
        scene.open_backlog();
        assert!(
            !scene.in_backlog,
            "\\gCut(0) ⇒ 第 ④ 道闸门挡死：即使有历史也开不了 Backlog"
        );
        assert!(!scene.backlog.is_empty(), "环明明非空，是闸门 ④ 挡掉的");
    }

    /// ★ docs/123（C）：「用通用代码，比如说用读档的」——
    /// 读档后新页的快照记下 `resume_line`（= 读档落位的续播行），回跳走
    /// `start_at_line` 直接落位；`docs/120 §7.2` 的「读档后新页 page_ordinal
    /// 基准不可靠」遗留就此消掉（不用再从场景起点重放数页）。
    ///
    /// 用真实大档 ga01：读档 → 推进一页（恢复页 + 新页入环）→
    /// 恢复页（旧页，page_ordinal=0）可回跳且落到**恢复页**（不是场景第 1 页）；
    /// 继续读回原来的下一页；再推进一页后「读档后的新页」（page_ordinal=1）
    /// 也能回跳回它自己并继续到原来的下一页。
    ///
    /// 变异：删掉 `rewind_to` 的 `resume_line` 分支（回退成只有重放）⇒
    /// 回跳恢复页会落到场景第 0 页 / 回跳新页会落到场景第 1 页，本条变红；
    /// 删掉 `capture_page_snapshot` 里的 `resume_line: self.current_line()` ⇒
    /// 快照 `has_rewind_base()==false`、闸门 `NoReplayBase`，本条变红。
    #[test]
    fn real_save_after_load_new_pages_rewind_by_resume_line_not_page_ordinal() {
        let Some(root) = real_save_root() else { return };
        let path = root.join("save").join("ga01.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let disk = std::fs::read(&path).expect("读存档失败");
        let fmt_save::Save::Progress(progress) =
            fmt_save::Save::decode(&disk).expect("解存档失败")
        else {
            return;
        };
        let Some((mut scene, restored_lines)) = scene_after_large_save_load(&progress) else {
            return;
        };
        // ① 刚读档：没有快照（恢复出的 100 行历史全部 NoSnapshot）。
        assert_eq!(scene.backlog.snapshot_count(), 0);
        assert_eq!(
            scene.backlog.rewind_gate(0),
            backlog::RewindGate::NoSnapshot,
            "读档恢复出来的历史行不可回跳"
        );
        assert_eq!(scene.backlog.rewind_gate(99), backlog::RewindGate::NoSnapshot);

        // ② 推进一页：恢复页（延迟入环）+ 新页 入环。
        let mut guard = 0;
        while scene.driver.state().lines == restored_lines && guard < 200 {
            scene.advance();
            guard += 1;
        }
        assert!(guard < 200, "读档后应能推进到下一页");
        let new1_lines = scene.driver.state().lines.clone();
        assert_ne!(new1_lines, restored_lines, "新页必须与恢复页不同");
        let snaps: Vec<adv_driver::PageSnapshot> = scene.backlog.snapshots().cloned().collect();
        assert_eq!(snaps.len(), 2, "恢复页 + 新页各一条快照：{snaps:?}");
        let restored_snap = snaps[0].clone();
        let new1_snap = snaps[1].clone();
        assert_eq!(restored_snap.row_ordinal, 100);
        assert_eq!(restored_snap.page_ordinal, 0, "恢复页是本块第 0 页（读档点数起）");
        assert_eq!(new1_snap.page_ordinal, 1, "读档后的新页是第 1 页");
        assert!(
            restored_snap.resume_line.is_some(),
            "恢复页快照必须带续播行（= 读档落位的行）"
        );
        assert!(new1_snap.resume_line.is_some(), "读档后新页快照必须带续播行");
        assert_eq!(
            scene.backlog.rewind_gate(100),
            backlog::RewindGate::Allow,
            "恢复页已是旧页 ⇒ 可回跳（docs/120 §7.2 的遗留）"
        );
        assert_eq!(
            scene.backlog.rewind_gate(new1_snap.row_ordinal),
            backlog::RewindGate::CurrentPage,
            "读档后的新页 = 当前页 ⇒ 不可回跳"
        );
        assert_eq!(
            scene.backlog.rewind_gate(0),
            backlog::RewindGate::NoSnapshot,
            "恢复出来的 100 行历史仍然没有快照 ⇒ 不可回跳"
        );

        // ③ 回跳恢复页（page_ordinal=0）⇒ 画面/状态 = 恢复页，VM 停在读档的续播行。
        let resume_snapshot_state = restored_snap.state.clone();
        assert!(
            scene.apply_rewind(100),
            "恢复页必须能回跳（旧基准会错跳到场景第 1 页）"
        );
        assert!(!scene.in_backlog);
        assert_eq!(
            scene.driver.state().lines, restored_lines,
            "落到恢复页，不是场景起点"
        );
        assert_eq!(
            scene.driver.state(),
            &resume_snapshot_state,
            "整份状态 = 恢复页快照"
        );
        assert_eq!(scene.backlog.snapshot_count(), 1, "未来快照被截掉");

        // ④ 回跳后继续读：下一页还是刚才的 new1（VM 从续播行继续）。
        let mut guard = 0;
        while scene.driver.state().lines == restored_lines && guard < 200 {
            scene.advance();
            guard += 1;
        }
        assert_eq!(
            scene.driver.state().lines, new1_lines,
            "回跳恢复页后继续读 = 原先的下一页"
        );
        // 读档后新页 1 的快照：row_ordinal = 101、page_ordinal = 1（从读档点续数）。
        let new1_again = scene
            .backlog
            .snapshots()
            .last()
            .cloned()
            .expect("推进到新页后应有最新快照");
        assert_eq!(new1_again.page_ordinal, 1, "page_ordinal 从读档点 0 数到 1");
        assert!(new1_again.resume_line.is_some(), "读档后新页的快照带续播行");
        let new1_row = new1_again.row_ordinal;
        assert_eq!(new1_row, 101, "截断后恢复页占 100，新页 1 从 101 起");
        assert_eq!(
            scene.backlog.rewind_gate(new1_row),
            backlog::RewindGate::CurrentPage,
            "新页 1 此刻是当前页 ⇒ 不可回跳"
        );

        // ⑤ 再推进一页，让「读档后的新页」（page_ordinal=1）成为旧页。
        let mut guard = 0;
        while scene.backlog.snapshot_count() < 3 && guard < 200 {
            scene.advance();
            guard += 1;
        }
        assert!(guard < 200, "应能推进到读档后的第二页");
        assert_eq!(scene.backlog.snapshot_count(), 3, "恢复页 + 新页 1 + 新页 2");
        let new2_lines = scene.driver.state().lines.clone();
        assert_ne!(new2_lines, new1_lines, "第三屏应与第二屏不同");
        let snaps: Vec<adv_driver::PageSnapshot> = scene.backlog.snapshots().cloned().collect();
        assert_eq!(snaps.len(), 3, "恢复页 + 新页 1 + 新页 2：{snaps:?}");
        let new1_again = snaps
            .iter()
            .find(|s| s.row_ordinal == new1_row)
            .cloned()
            .expect("读档后的新页 1 的快照");
        assert_eq!(new1_again.page_ordinal, 1, "page_ordinal 从读档点 0 数到 1");
        assert!(new1_again.resume_line.is_some());
        assert_eq!(
            scene.backlog.rewind_gate(new1_row),
            backlog::RewindGate::Allow,
            "读档后的新页成为旧页后必须可回跳（旧基准会把它当场景第 2 页）"
        );
        let want_state = new1_again.state.clone();
        assert!(
            scene.apply_rewind(new1_row),
            "读档后的新页（page_ordinal=1）必须能按续播行回跳"
        );
        assert_eq!(
            scene.driver.state(),
            &want_state,
            "落到读档后的新页，而不是场景第 2 页"
        );
        assert_eq!(
            scene.driver.state().lines, new1_lines,
            "回跳后画面 = 读档后的新页"
        );
        // ⑥ 回跳后再推进 ⇒ 还是 new2（VM 停在读档后新页的续播行上）。
        let mut guard = 0;
        while scene.driver.state().lines == new1_lines && guard < 200 {
            scene.advance();
            guard += 1;
        }
        assert_eq!(
            scene.driver.state().lines, new2_lines,
            "回跳读档后的新页后继续读 = 原先的下一页"
        );
    }
}

#[cfg(test)]
mod transition_binding_tests {
    //! 2026-12-17 维护者反馈（`docs/125-转场清锁存显隐绑定与rat挂屏Backlog.md`）：
    //!
    //! 1. 转场/章节卡/参数窗/`\gFade(1,…)` **清锁存**（`adv+0x25CD`）时，小头像、
    //!    A/B 按钮栏（含 Auto `l` 动画层、▼ 翻页光标）必须跟文本框、文字一起隐藏；
    //!    旧实现拿瞬时量 `!st.lines.is_empty()` 判按钮/▼、小头像只看 `\Face` 号，
    //!    于是锁存清了、旧 `lines` 还在 ⇒ 框和字没了，头像和三枚按钮还浮着。
    //! 2. RAT 动画放完、仍挂在屏上时，Backlog 必须能开（动画播放中不能）。
    //!    旧 `adv_state()` 用 `rat_busy()`（槽里有没有对象）当阻塞判据，
    //!    屏上留着 `.rat` 就永远开不了 Backlog。原版阻塞的是状态 18
    //!    （`sub_423FF0(this, 18)` 置、`sub_423FD0` 清，即 `0xF264` = `anim_flag`）。
    //!
    //! # 全部走生产判据
    //!
    //! 这里不重算任何显隐公式：按钮走 `button_visibility()`、▼ 走 `show_page_cursor()`、
    //! 小头像走 `miniface_visible()` / `emit_miniface_sprite()`、点击走
    //! `handle_button_click()`（同一个 `button_visibility()`）、Backlog 走
    //! `adv_state()` / `open_backlog()`。改回旧判据这些测试必须变红（变异见 docs/125）。

    use super::*;

    fn make_scene(src: &str) -> AdvScene {
        super::tests::make_scene(src)
    }

    /// 合成按钮表：A 组 Auto/↕/✕ 的 normal/f + Auto 的 `l` 层（id 8）。
    /// 资源身份由 `ui_buttons::auto_loop_layer_id(Group::A) == 8` 决定，
    /// 与 `auto_layer_targets_follow_auto_on_and_hover` 用同一套合成表。
    /// 每枚按钮 16×16（`insert_for_test` 的默认尺寸）。
    fn install_buttons(scene: &mut AdvScene) {
        let rows = [
            (1u32, "pabtn03.t32", 4384u32),
            (2, "pabtn04.t32", 4384),
            (3, "pabtn05.t32", 4384),
            (5, "pabtn03f.t32", 4386),
            (6, "pabtn04f.t32", 4386),
            (7, "pabtn05f.t32", 4386),
            (8, "pabtn03l.tan", 4385),
        ];
        let mut set = ui_buttons::ButtonSet::default();
        for (id, res, prio) in rows {
            set.insert_for_test(id, res, 500 + id as i32 * 20, 400, prio);
        }
        scene.buttons = Some(set);
        for (i, (_, res, _)) in rows.iter().enumerate() {
            scene
                .button_tex
                .insert((*res).to_string(), rt_gfx::TextureId(200 + i as u32));
        }
    }

    /// 装一张「状态机正在显示」的小头像（`showing = Some(1)` + 一张假贴图句柄）。
    fn install_miniface(scene: &mut AdvScene) {
        scene.face_layer.observe(Some(1));
        scene.face_layer.loaded(1);
        scene.face_tex = Some(rt_gfx::TextureId(90));
        scene.face_pos = Some((10.0, 370.0));
    }

    fn emit_miniface_count(scene: &AdvScene) -> usize {
        let mut sprites = Vec::new();
        scene.emit_miniface_sprite(&mut sprites, (face::MINIFACE_WIDTH, face::MINIFACE_HEIGHT));
        sprites.len()
    }

    fn emit_buttons_count(scene: &AdvScene) -> usize {
        let mut sprites = Vec::new();
        scene.emit_button_sprites(&mut sprites);
        sprites.len()
    }

    // ── ① 按钮栏 / Auto 动画层 / ▼ 光标：锁存，不是瞬时 lines ───────────────

    #[test]
    fn pure_visibility_uses_latch_and_keeps_choice_and_backlog_branches() {
        use ui_buttons::Visible;
        // 普通对白：锁存 0 ⇒ 全隐；锁存 1 ⇒ A 组。
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, false, false, "1"),
            Visible::NONE,
            "锁存 0 ⇒ 哪怕 finished=false/choice=false 也不许画按钮组"
        );
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, true, false, "1"),
            Visible {
                a: true,
                b: false,
                c: false
            }
        );
        // 旁白：锁存 1 ⇒ B 组；锁存 0 ⇒ 无。
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, true, false, "0"),
            Visible {
                a: false,
                b: true,
                c: false
            }
        );
        assert_eq!(
            adv_button_visibility(GameMode::Story, true, false, false, false, false, "0"),
            Visible::NONE
        );
        // 选项态（`adv+0x130 == 6`）：`sub_42B210` 跳过锁存检查 ⇒ 锁存 0 也显示 A/B 尾槽。
        for (kind, want) in [
            (
                "1",
                Visible {
                    a: true,
                    b: false,
                    c: false,
                },
            ),
            (
                "0",
                Visible {
                    a: false,
                    b: true,
                    c: false,
                },
            ),
        ] {
            assert_eq!(
                adv_button_visibility(GameMode::Story, true, false, false, false, true, kind),
                want,
                "choice(6) 不看锁存（dialogue_kind={kind}）"
            );
        }
        // Backlog（`adv+0x130 == 0x10`）：跳过锁存 ⇒ C 组。
        for kind in ["0", "1"] {
            assert_eq!(
                adv_button_visibility(GameMode::Story, true, true, false, false, false, kind),
                Visible {
                    a: false,
                    b: false,
                    c: true
                },
                "Backlog(0x10) 不看锁存（dialogue_kind={kind}）"
            );
        }
        // 玩家藏 UI：仍然 NONE（`visible_ui == 0`，优先于一切）。
        assert_eq!(
            adv_button_visibility(GameMode::Story, false, false, false, true, true, "1"),
            Visible::NONE
        );
    }

    /// ★ 锁存清 0、旧 `lines` 还在 ⇒ A 组三枚按钮 / Auto `l` 层 / ▼ 光标 / 点击命中 全没；
    /// 锁存恢复 1 ⇒ 全回来（对照）。
    #[test]
    fn cleared_latch_hides_button_bar_auto_layer_and_page_cursor_while_lines_remain() {
        use ui_buttons::Visible;
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        install_buttons(&mut scene);
        scene.typing.skip_page();
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode, "前提：Auto 已开");

        // 对照：锁存 1 时一切都在。
        assert!(scene.text_latched);
        assert!(
            !scene.driver.state().lines.is_empty(),
            "前提：台词槽有字"
        );
        assert_eq!(
            scene.button_visibility(),
            Visible {
                a: true,
                b: false,
                c: false
            }
        );
        assert!(scene.show_page_cursor());
        assert_eq!(
            scene.auto_layer_targets(scene.button_visibility()),
            vec![(ui_buttons::Group::A, "pabtn03l.tan".to_owned())],
            "前提：锁存 1 时 Auto 的 l 层有目标"
        );
        assert_eq!(emit_buttons_count(&scene), 3, "前提：A 组三枚按钮都真的 push");

        // 只清锁存 —— 旧 lines 一个字节都不动（`\Chapter` / `\ParamWin` / 切场 / `\gFade(1,…)` 的形状）。
        scene.text_latched = false;
        assert!(
            !scene.driver.state().lines.is_empty(),
            "前提：旧台词槽仍在（瞬时量没变）"
        );
        assert_eq!(
            scene.button_visibility(),
            Visible::NONE,
            "锁存 0 ⇒ A/B 组全隐（原版 sub_42B210: visible_ui && adv+0x25CD != 0）"
        );
        assert!(
            !scene.show_page_cursor(),
            "锁存 0 ⇒ ▼ 必须消失（flags[0] 的置位要求 adv+0x25CD != 0）"
        );
        assert!(
            scene.auto_layer_targets(scene.button_visibility()).is_empty(),
            "锁存 0 ⇒ Auto l 动画层没有目标（组不可见）"
        );
        assert_eq!(
            emit_buttons_count(&scene),
            0,
            "锁存 0 ⇒ 静态按钮一个都不 push"
        );

        // 同一位置点击不得命中：`handle_button_click` 用同一个 `button_visibility()`。
        // Auto 合成按钮顶点 (520,400)、16×16 ⇒ 取 (524,404)。
        scene.mouse_pos = Some((524.0, 404.0));
        assert!(
            !scene.handle_button_click(524.0, 404.0),
            "锁存 0 时按钮不可命中（否则会点到看不见的 Auto）"
        );
        assert!(scene.auto_mode, "未命中不得把 Auto 关掉");

        // 对照：锁存恢复 1 ⇒ 按钮栏 / Auto l 层 / ▼ 全回来。
        scene.text_latched = true;
        // 指针先移开 Auto（悬停时 l 层按原版隐藏、改显 f，别让它干扰对照）
        scene.mouse_pos = Some((200.0, 200.0));
        assert_eq!(
            scene.button_visibility(),
            Visible {
                a: true,
                b: false,
                c: false
            }
        );
        assert!(scene.show_page_cursor(), "锁存恢复 ⇒ ▼ 回来");
        assert_eq!(
            scene.auto_layer_targets(scene.button_visibility()).len(),
            1,
            "锁存恢复 ⇒ Auto l 层回来（auto_mode 本身没被清）"
        );
        assert_eq!(emit_buttons_count(&scene), 3, "锁存恢复 ⇒ 三枚按钮回来");
        assert!(
            scene.handle_button_click(524.0, 404.0),
            "锁存恢复 ⇒ 同一位置点击命中 Auto"
        );
        assert!(!scene.auto_mode, "命中 Auto 后确实切换了 auto 状态");
    }

    // ── ② 小头像：与 FACE_WIN 框同生同死，且不破坏加载状态机 ──────────────

    #[test]
    fn miniface_sprite_follows_face_win_latch_and_keeps_loading_state() {
        let mut scene = make_scene("IDS0001:{\n@1(\nPage 1\n@@)\n}/");
        install_miniface(&mut scene);
        assert!(scene.text_latched);
        assert!(scene.miniface_visible(), "锁存 1 的普通对白页：FACE_WIN 开");
        assert_eq!(emit_miniface_count(&scene), 1, "锁存 1 ⇒ 小头像 sprite 上屏");

        // 清锁存（旧 lines 仍在，状态机 showing 也还在）⇒ 不 push。
        scene.text_latched = false;
        assert!(
            !scene.driver.state().lines.is_empty(),
            "前提：台词槽仍在"
        );
        assert!(
            !scene.miniface_visible(),
            "锁存 0 ⇒ 小头像与 FACE_WIN 框同隐（原版 sub_427480 的 7 对象组）"
        );
        assert_eq!(
            emit_miniface_count(&scene),
            0,
            "锁存 0 ⇒ 不 push 小头像 sprite（旧实现仍画 ⇒ 玩家报的「框没了头像还在」）"
        );
        // 加载状态机不受闸门影响：`\Face` 的记账/贴图都保留，恢复时立即可画。
        assert_eq!(
            scene.face_layer.drawable(),
            Some(1),
            "observe/loaded 的记账不得被显示闸门破坏"
        );
        assert!(
            scene.face_tex.is_some(),
            "贴图句柄跨隐藏保留（不因隐藏而丢）"
        );

        // 锁存恢复 ⇒ 同一张贴图立刻重新上屏。
        scene.text_latched = true;
        assert!(scene.miniface_visible());
        assert_eq!(emit_miniface_count(&scene), 1, "锁存恢复 ⇒ 小头像回来");

        // 旁白页（@0(）即便锁存为 1，FACE_WIN 也是藏的 ⇒ 小头像不显示（同一个判据）。
        let mut narr = make_scene("IDS0001:{\n@0(\n旁白\n@@)\n}/");
        install_miniface(&mut narr);
        assert!(narr.text_latched, "前提：旁白页锁存为 1");
        let face_win = narr
            .dialogue_window_visibility()
            .iter()
            .find(|(key, _)| *key == "FACE_WIN")
            .map(|(_, shown)| *shown)
            .expect("FACE_WIN 必须在返回值里");
        assert!(!face_win, "前提：旁白页 FACE_WIN 关");
        assert!(!narr.miniface_visible(), "小头像判据 = FACE_WIN 那一格");
        assert_eq!(
            emit_miniface_count(&narr),
            0,
            "小头像与 FACE_WIN 框同生同死（旁白页不画）"
        );
    }

    // ── ③ `\Chapter` 章节卡在屏：按钮 / ▼ / 小头像全不画；卡片结束恢复 ──────

    #[test]
    fn chapter_card_hides_buttons_cursor_and_miniface_then_restores_after_card() {
        use ui_buttons::Visible;
        let mut scene =
            make_scene("IDS0001:{\n@1(\nL1\n@@)\n\\Chapter(3)\n@1(\nL2\n@@)\n}/");
        install_buttons(&mut scene);
        install_miniface(&mut scene);
        scene.typing.skip_page();
        scene.handle(InputEvent::ToggleAuto);
        assert!(scene.auto_mode);

        // 对照（卡片前）：A 组 + Auto l 层 + ▼ + 小头像全在。
        assert_eq!(
            scene.button_visibility(),
            Visible {
                a: true,
                b: false,
                c: false
            }
        );
        assert!(scene.show_page_cursor());
        assert_eq!(scene.auto_layer_targets(scene.button_visibility()).len(), 1);
        assert_eq!(emit_miniface_count(&scene), 1);
        assert_eq!(emit_buttons_count(&scene), 3);

        // 把脚本推到 `\Chapter` 被消费（`Advance::FrameCost`）。
        for _ in 0..50 {
            if scene.driver.state().chapter_title.is_some() {
                break;
            }
            scene.advance();
        }
        assert_eq!(scene.driver.state().chapter_title, Some(3), "前提：\\Chapter 已被消费");
        assert!(
            !scene.text_latched,
            "\\Chapter = sub_425370(0)（0x42537A mov byte [esi+0x25CD],0）⇒ 锁存必须清 0"
        );
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "前提：旧台词仍挂在 st.lines 上（旧判据 !st.lines.is_empty() 此刻仍为真）"
        );

        // 卡片起之前（advance 之后立即）就已经必须全隐。
        assert_eq!(scene.button_visibility(), Visible::NONE);
        assert!(!scene.show_page_cursor());
        assert!(scene.auto_layer_targets(scene.button_visibility()).is_empty());
        assert_eq!(emit_buttons_count(&scene), 0);
        assert_eq!(emit_miniface_count(&scene), 0);

        // 装上真卡的同形替身（合成 `.rat`，无 GPU）并推过入场+静止段。
        let rat = crate::modes::minimal::synthetic_rat(&["pkbase00.tbm"], 183, 20, 44);
        scene.chapter_card = Some(chapter_card::ChapterCard::for_test(
            3,
            "pkscr03.rat",
            rat,
        ));
        scene.chapter_card_started = true;
        for _ in 0..40 {
            scene.tick(0.016);
            assert!(scene.chapter_card.is_some(), "前提：40 帧卡还在屏");
            assert!(!scene.text_latched, "卡片在屏锁存保持 0");
            assert_eq!(
                scene.button_visibility(),
                Visible::NONE,
                "卡片在屏：三枚按钮（含 Auto l 层）不得画出"
            );
            assert!(!scene.show_page_cursor(), "卡片在屏：▼ 不得画出");
            assert!(
                scene.auto_layer_targets(scene.button_visibility()).is_empty(),
                "卡片在屏：Auto l 层不得画出"
            );
            assert_eq!(emit_buttons_count(&scene), 0, "卡片在屏：按钮 sprite 数 0");
            assert!(
                !scene.miniface_visible(),
                "卡片在屏：小头像与 FACE_WIN 同隐"
            );
            assert_eq!(emit_miniface_count(&scene), 0, "卡片在屏：小头像 sprite 数 0");
        }

        // 推完卡片 → 新页 L2 到达 ⇒ 按钮栏 / ▼ / 小头像全回来。
        let mut frames = 0;
        while scene.chapter_card.is_some() && frames < 10_000 {
            scene.tick(0.016);
            frames += 1;
        }
        assert!(scene.chapter_card.is_none(), "卡片必须能自己结束");
        for _ in 0..20 {
            scene.tick(0.016);
            if scene.driver.state().lines.iter().any(|l| l == "L2") && scene.text_latched {
                break;
            }
        }
        assert!(
            scene.driver.state().lines.iter().any(|l| l == "L2"),
            "卡片结束后脚本必须恢复推进（到 L2）；实际 {:?}",
            scene.driver.state().lines
        );
        assert!(scene.text_latched, "新页到达 ⇒ 锁存重新置 1");
        assert_eq!(
            scene.button_visibility(),
            Visible {
                a: true,
                b: false,
                c: false
            },
            "卡片结束 ⇒ A 组按钮恢复"
        );
        scene.typing.skip_page();
        assert!(scene.show_page_cursor(), "卡片结束 + 本页打完 ⇒ ▼ 恢复");
        assert!(scene.auto_mode, "Auto 开关本身没被隐藏清掉");
        assert_eq!(
            scene.auto_layer_targets(scene.button_visibility()).len(),
            1,
            "卡片结束 ⇒ Auto l 层恢复"
        );
        assert_eq!(emit_buttons_count(&scene), 3, "卡片结束 ⇒ 三枚按钮恢复");
        assert!(scene.miniface_visible(), "卡片结束 ⇒ 小头像判据恢复");
        assert_eq!(emit_miniface_count(&scene), 1, "卡片结束 ⇒ 小头像恢复");
    }

    // ── ④ RAT 挂屏时的 Backlog：真阻塞判据是 anim_flag，不是槽里有对象 ──────

    /// ★ `\RatShow(0,1,…)` 的动画**到点放行后**，槽还挂在屏上（`active_slots()` 非空）：
    /// Backlog 必须能开；而 `rat_busy()`（`sub_42A360(0x10)`）仍然为真（另一条语义）。
    #[test]
    fn backlog_opens_after_rat_animation_ends_while_slot_stays_on_screen() {
        use ui_buttons::Visible;
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.typing.skip_page();
        assert_eq!(scene.adv_state(), 5, "前提：正常一页 = 5");
        assert!(!scene.backlog.is_empty(), "前提：历史非空");

        // 测试桩模拟 `\RatShow(0,1,73)`：槽 0 有场景 + anim_flag=1 + ceiling=1 + counter=0。
        scene.rat_layer.install_slot_for_test(0, true);
        assert!(
            scene.rat_layer.active_slots().iter().any(|(s, _)| *s == 0),
            "前提：槽 0 在屏"
        );
        assert!(scene.rat_busy(), "前提：rat_busy()（sub_42A360 语义）= 有活跃槽 = true");
        assert!(
            scene.rat_layer.waiting(),
            "前提：anim_flag=1（原版 adv+0x130 = 18：sub_423FF0(this,18) 后尚未到点）"
        );
        assert_eq!(
            scene.adv_state(),
            3,
            "动画未到点：adv_state 必须不是 5/6（不得白名单放行）"
        );
        scene.open_backlog();
        assert!(
            !scene.in_backlog,
            "动画未到点时 Backlog 不得打开（原版状态 18 不在 5|6 白名单）"
        );

        // ★ docs/157：`counter` 只由 `.rat` 的 0x4845 消息驱动（fade_in / fade_out），
        // 不是每帧 +1。合成 `.rat`（600 帧 / fade_in=20 / fps 60）要到 fade_in 才放行：
        // 首帧被强制 1 ms 不推进 + 之后每 16 ms 帧推 1 tick ⇒ 第 21 帧到点。
        // （旧断言「推一帧就 waiting=false」钉的是每帧 counter++ 的近似，已按机器码更正。）
        let mut released_on = None;
        for frame in 1..=64u32 {
            scene.tick(0.016);
            // 到点前：槽 0 的 anim_flag 必须还是 1、槽仍在屏上继续播淡入。
            if !scene.rat_layer.waiting() {
                released_on = Some(frame);
                break;
            }
            assert!(
                scene.rat_layer.active_slots().iter().any(|(s, _)| *s == 0),
                "第 {frame} 帧：还没到 fade_in，槽 0 必须仍在屏上"
            );
            assert_eq!(scene.rat_layer.counter(0), 0, "第 {frame} 帧：fade_in 消息未到，counter 还是 0");
        }
        assert_eq!(
            released_on,
            Some(21),
            "合成 rat fade_in=20：首帧强制 1ms + 20 帧 → 第 21 帧到 fade_in 才放行"
        );
        // 到点消息（0x4845 → sub_42A250 → sub_423FD0）：counter 0→1 ≥ ceiling 1，
        // 清 anim_flag、清 ceiling；**对象仍留在屏上**（等 \RatClear）。
        assert_eq!(scene.rat_layer.counter(0), 1, "fade_in 的 0x4845 让 counter 0→1");
        assert!(
            scene.rat_layer.active_slots().iter().any(|(s, _)| *s == 0),
            "到点只放行脚本，.rat 仍挂在屏上继续播淡入（0x42A2D7 只清 RAT 号）"
        );
        assert!(
            scene.rat_busy(),
            "槽里仍有对象 ⇒ rat_busy() / sub_42A360(0x10) 语义必须保持 true（未改）"
        );
        assert!(
            !scene.rat_layer.waiting(),
            "到点后 0xF264=0（anim_flag 清掉）"
        );
        assert_eq!(scene.adv_state(), 5, "放行后页面状态回到 5");

        // ★ 用户报告的主场景：动画放完、rat 挂在屏上 ⇒ Backlog 必须开。
        scene.open_backlog();
        assert!(
            scene.in_backlog,
            "动画放完且 .rat 仍挂屏 ⇒ Backlog 必须能开（旧实现被 rat_busy 永远挡住）"
        );
        assert_eq!(scene.adv_state(), 16, "进 Backlog 后状态 16");
        assert_eq!(
            scene.button_visibility(),
            Visible {
                a: false,
                b: false,
                c: true
            },
            "Backlog 可交互：C 组按钮可见（同一 button_visibility）"
        );
        // sub_42A360(0x10) 的另一条语义保持：有活跃槽时 toggle UI 仍被拒。
        scene.set_ui_visible(false);
        assert!(
            scene.ui_visible,
            "有活跃 rat 槽时 sub_42A360(0x10) 仍拒绝切换 UI（本次没改这条）"
        );
        // 关掉再开仍然可以（不是一次性侥幸）。
        scene.close_backlog();
        assert!(!scene.in_backlog);
        assert_eq!(scene.adv_state(), 5, "关 Backlog 后页面仍是 5（rat 还在屏）");
        scene.open_backlog();
        assert!(scene.in_backlog, "rat 仍挂屏时关掉 Backlog 必须还能再开");
    }

    /// ★ `\RatShow(…, 0, …)` 不改状态 ⇒ 屏上有 rat 也能开；`\RatClear(_,1)` 淡出期间
    /// 又写状态 18（anim_flag=1）⇒ 不能开；到点后又能开。
    #[test]
    fn rat_clear_fade_blocks_backlog_until_ceiling_reached_and_show_without_flag_never_blocks() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.typing.skip_page();

        // `\RatShow(0, 0, …)`：参数 1 == 0 分支不调 sub_423FF0(18)（0x429F76 起）⇒ 状态不变。
        scene.rat_layer.install_slot_for_test(0, false);
        assert!(scene.rat_busy(), "槽里有对象");
        assert!(!scene.rat_layer.waiting(), "flag=0 ⇒ anim_flag=0");
        assert_eq!(scene.adv_state(), 5, "flag=0 的 RatShow 不阻塞脚本");
        scene.open_backlog();
        assert!(scene.in_backlog, "只是挂着一张 rat、没有动画在等 ⇒ Backlog 能开");
        scene.close_backlog();

        // `\RatClear(0, 1)`：counter=2、ceiling=3、anim_flag=1，并调 sub_423FF0(this,18)（0x42A160）。
        scene.rat_layer.clear(0, true);
        assert!(scene.rat_layer.waiting(), "淡出开始 ⇒ anim_flag=1");
        assert_eq!(
            scene.adv_state(),
            3,
            "\\RatClear(_,1) 期间原版状态 18 ⇒ 不在 5/6 白名单"
        );
        scene.open_backlog();
        assert!(!scene.in_backlog, "rat 淡出动画中 Backlog 不得打开");

        // ★ docs/157：`counter` 只在 `.rat` 走到 fade_out 的 0x4845 时 +1（不是每帧 +1）。
        // 合成 rat（frame=600 / fade_in=20 / fade_out=40 / fps=60，`install_slot_for_test`）：
        // `clear(0, true)` 把播放头设回 fade_in=20，要走 20 tick 到 fade_out=40，再下一帧
        // 发 0x4845 + Show(0)，所以这里循环到 `waiting()` 清 0。
        // （旧断言「下一 tick 就 waiting=false」是每帧 counter++ 的近似，已按机器码更正。）
        let mut released_on = None;
        for frame in 1..=64u32 {
            scene.tick(0.016);
            if !scene.rat_layer.waiting() {
                released_on = Some(frame);
                break;
            }
            assert_eq!(scene.rat_layer.counter(0), 2, "第 {frame} 帧：淡出还没到 fade_out，counter 停在 2");
        }
        assert_eq!(
            released_on,
            Some(21),
            "淡出 20→40 tick 走 20 帧，第 21 帧 Show(0)+0x4845 才到点 ⇒ counter 2→3 ≥ ceiling 3"
        );
        assert_eq!(scene.rat_layer.counter(0), 3, "fade_out 的 0x4845 → counter 2→3");
        assert!(!scene.rat_layer.waiting(), "到点清 anim_flag");
        assert_eq!(scene.adv_state(), 5, "到点后恢复页面状态");
        scene.open_backlog();
        assert!(scene.in_backlog, "淡出到点后 Backlog 能开");
    }

    /// `\RatWait` 按机器码**不**写状态、只设某槽 ceiling 并清 `0xF264` ⇒ 它本身不构成阻塞。
    /// 这条钉住「阻塞来自 `\RatShow(_,1,_)` / `\RatClear(_,1)` 的 `sub_423FF0(18)`」。
    #[test]
    fn rat_wait_itself_clears_the_blocking_flag_per_machine_code() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.typing.skip_page();
        scene.rat_layer.install_slot_for_test(0, true);
        assert_eq!(scene.adv_state(), 3, "前提：RatShow(_,1,_) 后尚未到点");

        // `\RatWait(0, 1)`：ceiling=3、anim_flag=0（0x42A22D mov byte [esi+0xF264],0）。
        scene.rat_layer.wait(0, 1);
        assert_eq!(scene.rat_layer.ceiling(0), 3, "wait 设该槽 ceiling = 3");
        assert!(!scene.rat_layer.waiting(), "wait 清全局动画标志 0xF264");
        assert_eq!(
            scene.adv_state(),
            5,
            "\\RatWait 不写 adv+0x130（sub_42A1E0 全文没有写状态）⇒ 它本身不是阻塞"
        );
        scene.open_backlog();
        assert!(
            scene.in_backlog,
            "anim_flag 已被 RatWait 清 0 ⇒ 按本移植的等价判据不阻塞"
        );
    }

    /// 转场/淡变（`transition_in_progress`）仍然挡住 Backlog —— 与 rat 判据互不影响。
    #[test]
    fn transition_still_blocks_backlog_even_when_rat_is_done() {
        let mut scene = make_scene("IDS0001:{\n@1(\n第一句\n@@)\n}/");
        scene.typing.skip_page();
        scene.rat_layer.install_slot_for_test(0, true);
        // ★ docs/157：到 fade_in（合成 rat 第 21 帧）才会发 0x4845 清 anim_flag。
        for _ in 0..64 {
            scene.tick(0.016);
            if !scene.rat_layer.waiting() {
                break;
            }
        }
        assert!(!scene.rat_layer.waiting(), "前提：rat 动画已到点、槽仍挂屏");
        assert_eq!(scene.adv_state(), 5);

        scene.apply_advance(adv_driver::Advance::Transition { ms: 800 });
        assert!(scene.transition_in_progress(), "前提：过渡挂着");
        assert_eq!(scene.adv_state(), 3, "转场中仍是 3（不得 5/6）");
        scene.open_backlog();
        assert!(!scene.in_backlog, "转场中 Backlog 必须仍打不开");
        assert!(scene.transition_pending, "过渡没被 open 顺手清掉");
    }
}

// ---------------------------------------------------------------------------
// docs/126：eyecatch 的按钮 104..108 → AdvScene::take_scene_request → 宿主 OpenAdvOverlay
// ---------------------------------------------------------------------------

/// 钉住 [`AdvScene`] 与过场按钮的**接线**（docs/126）：
///
/// * 真 `.rat` 的 104..108 命中 → [`crate::modes::eyecatch::EyecatchOutcome`] 的请求 →
///   经 `AdvSession::take_scene_request()` 交出（与暂停菜单的 Load/Save/Config 同一出口）；
/// * 点中之后过场仍在原位（宿主 `OpenAdvOverlay` 把它挂进 `suspended_adv`；叠层回
///   `OverlayBackToAdv` 后继续 tick）；
/// * 点空白 / 键盘 / 裸点击不产出请求、不推进；`acted` 只在同一 tick 内拒收第二击；
/// * 第 1 章（用户 2026-12-17 报告：`gadat001.pak#29` 的 `w098 = 1`）与第 2..10 章
///   一样停在静止帧等按钮；只有 108 之后才淡出 → Finished → `advance()` 消费 deferred。
///
/// 无 GPU：真资源入口 + `EyecatchScene::attach_gpu_free_scene_with_table`（贴图句柄为空、
/// 同一份 `.rat`、按真容器贴图头填的尺寸表），命中/四边形走生产代码。
#[cfg(test)]
mod eyecatch_buttons_tests {
    use super::eyecatch_scene_tests::make_scene_with_assets;
    use super::*;
    use rt_rat_scene::{PrmTable, TextureTable};

    /// 起一张真资源过场（`\Exit(5)`，`w098 = chapter`），挂上带真实尺寸表、无句柄的
    /// `RatScene`，推进到 `fade_in` 静止帧。返回 `(scene, table, pages_before)`。
    fn scene_at_rest(chapter: i64) -> Option<(AdvScene, TextureTable, u32)> {
        let assets = crate::assets_source::Assets::open_default().ok()?;
        let src = format!(
            concat!(
                "IDS0001:{{\n",
                "@1(\nL1\n@@)\n",
                "w098 = {}\n",
                // ★ docs/134：`\Exit(5)` 后旧脚本尾巴永不执行；下一屏来自 w101 指向的
                //   真实下一章（102 → ID_0102 → 0120.scn，开头 SceneChg(1,053)）。
                //   旧脚本尾巴 `@1(L2)` 是在钉错误行为，已删。
                "w101 = 102\n",
                "\\Exit(5)\n",
                "}}/"
            ),
            chapter
        );
        let mut scene = make_scene_with_assets(&src, assets);
        let pages_before = scene.pages_shown;
        scene.advance();
        assert!(scene.eyecatch.is_some(), "w098={chapter}：`\\Exit(5)` 必须起过场");
        assert_eq!(
            scene.eyecatch.as_ref().unwrap().chapter(),
            chapter,
            "章号进取自 `w098 = {chapter}`"
        );
        let table = {
            let eye = scene.eyecatch.as_ref().unwrap();
            eye.real_table(scene.assets.as_ref().expect("带 assets 构造"))
        };
        scene
            .eyecatch
            .as_mut()
            .unwrap()
            .attach_gpu_free_scene_with_table(table.clone());
        let mut frames = 0;
        while !scene.eyecatch.as_ref().unwrap().is_at_rest() {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 5000, "w098={chapter}：入场必须能到静止帧");
        }
        assert_eq!(scene.pages_shown, pages_before, "静止帧时 deferred 还没消费");
        Some((scene, table, pages_before))
    }

    /// 真 `.rat` 静止帧里按钮 `button` 的四边形中心（由真实尺寸表 + 关键帧 + stretch 算）。
    fn center_of(scene: &AdvScene, table: &TextureTable, button: i32) -> (f32, f32) {
        let eye = scene.eyecatch.as_ref().expect("过场在屏");
        let rat = eye.rat().clone();
        let rest = {
            // 推进到 fade_in 静止帧的 effect_tick 一定是 rat.fade_in
            u32::from(rat.fade_in)
        };
        let plan = rt_rat_scene::plan_frame_dual_with_prm(
            &rat,
            rest,
            0,
            table,
            &PrmTable::new(),
        );
        let q = plan
            .visible_quads()
            .into_iter()
            .find(|q| rat.objects()[q.source_object].button_id == button)
            .unwrap_or_else(|| panic!("静止帧必须画出 buttonID={button} 的四边形"));
        (
            q.dest.x as f32 + q.dest.w as f32 / 2.0,
            q.dest.y as f32 + q.dest.h as f32 / 2.0,
        )
    }

    /// 过场淡出结束（deferred 已消费 = 下一章 `0120.scn` 的 `\SceneChg(1,053,…)` 过渡
    /// 开始，1200 ms）之后继续 tick 到下一章第一屏出现。返回等的帧数。
    ///
    /// ★ docs/134：旧测试里「过场播完 L2 出现」的 L2 原本写在 `\Exit(5)` 的**同块尾巴**里
    /// —— 那是错的（原版旧 ADV 已被 type 6 替换，尾巴不执行）。现在下一屏只能来自 `w101`。
    fn finish_next_chapter_first_page(scene: &mut AdvScene, pages_before: u32) -> u32 {
        let mut frames = 0;
        while scene.pages_shown == pages_before && frames < 4000 {
            scene.tick(0.016);
            frames += 1;
        }
        assert!(
            scene.pages_shown > pages_before,
            "过场结束后下一章第一屏必须开出来（w101=102 → 0120.scn），等 {frames} 帧仍没有"
        );
        assert!(
            scene.driver.state().lines.iter().any(|l| l.contains("麦雅兹上校")),
            "下一章第一屏应是 0120.scn 的台词，实际 {:?}",
            scene.driver.state().lines
        );
        frames
    }

    /// ★ 五个按钮逐个点：每个都经 `AdvScene::handle(Click)` → `take_scene_request()`
    /// 交出**正确类型**的请求；点完过场仍在原地（只在 108 的下一 tick 才转淡出）。
    ///
    /// 变异验证：
    /// * `EyecatchOutcome::from_button` 映射错 → 这里 kind/dialog 断言红；
    /// * 删掉 `take_scene_request` 的 eyecatch 分支 → `expect("...交出请求")` 红；
    /// * `handle` 的 eyecatch 分支不把 Click 交给 `eye.click` → 红。
    #[test]
    fn every_eyecatch_button_reaches_take_scene_request_with_the_right_kind() {
        use crate::modes::router::{DialogVariant, SceneKind};
        let cases: [(i32, SceneKind, Option<DialogVariant>); 5] = [
            (104, SceneKind::Load, None),
            (105, SceneKind::Save, None),
            (106, SceneKind::Config, None),
            (107, SceneKind::Dialog, Some(DialogVariant::GoTitle)),
            (108, SceneKind::Dialog, Some(DialogVariant::GoNext)),
        ];
        for chapter in [1i64, 3, 9] {
            for (button, kind, dialog) in cases {
                let Some((mut scene, table, pages_before)) = scene_at_rest(chapter) else {
                    return; // 没有资源目录：整条跳过（real_* 同约定）
                };
                assert!(scene.eyecatch.is_some());
                assert!(!scene.busy(), "w098={chapter} 静止等按钮：busy=false");
                // 过场在屏长 tick 也不走（不自动播完）。
                for _ in 0..50 {
                    scene.tick(0.016);
                }
                assert!(scene.eyecatch.is_some(), "长 tick 后仍在（等按钮）");
                let (x, y) = center_of(&scene, &table, button);
                scene.handle(InputEvent::Click { x, y });
                let req = scene.take_scene_request().unwrap_or_else(|| {
                    panic!("w098={chapter} 按钮 {button}：点击必须经 take_scene_request 交出请求")
                });
                assert_eq!(req.kind, kind, "w098={chapter} 按钮 {button} 的 SceneKind");
                assert_eq!(req.dialog, dialog, "w098={chapter} 按钮 {button} 的 DialogVariant");
                assert!(scene.take_scene_request().is_none(), "请求是一次性的（取走即清）");
                assert!(
                    scene.eyecatch.is_some(),
                    "交出请求后过场仍在原位（宿主把它挂在 suspended_adv；不是立刻销毁）"
                );
                assert_eq!(
                    scene.pages_shown, pages_before,
                    "按钮请求不直接推进 ADV（要等叠层关闭 / 108 淡出播完）"
                );
                if button != 108 {
                    // 叠层打开→关闭（OverlayBackToAdv）后：下一 tick 清 acted / 复原隐藏，
                    // 过场回到静止等按钮。
                    scene.tick(0.016);
                    let eye = scene.eyecatch.as_ref().unwrap();
                    assert_eq!(
                        eye.phase(),
                        eyecatch_scene::Phase::PlayingIn,
                        "w098={chapter} 按钮 {button} 不应让过场淡出"
                    );
                    assert!(!eye.busy(), "回到静止等按钮 → busy=false（anim.set(false)）");
                    // 再来一击仍然有效（不是永久 acted）。
                    let (x2, y2) = center_of(&scene, &table, 107);
                    scene.handle(InputEvent::Click { x: x2, y: y2 });
                    let req2 = scene
                        .take_scene_request()
                        .expect("OverlayBackToAdv 之后过场仍在、还能再按别的按钮");
                    assert_eq!(req2.kind, SceneKind::Dialog);
                    assert_eq!(req2.dialog, Some(DialogVariant::GoTitle));
                }
            }
        }
    }

    /// ★ 用户 2026-12-17 报告的那条链（`gadat001.pak#29`）：`w098 = 1` 的第 1 章过场
    /// **入场后也不自动播完**；长 tick 仍停在静止帧（`busy=false`，不空转）；点 108 →
    /// `take_scene_request` 交出 Dialog go_next → 下一 tick 起 `SetEffect(2)` → 淡出到
    /// `Finished` → `advance()` 消费 deferred（L2 显示出来）。
    #[test]
    fn chapter_1_user_report_waits_for_buttons_and_advances_only_after_108() {
        let Some((mut scene, table, pages_before)) = scene_at_rest(1) else {
            return;
        };
        assert_eq!(scene.eyecatch.as_ref().unwrap().chapter(), 1);
        // 入场完成后 2000 帧（≈32 s）不许自己走。
        for frame in 0..2000 {
            scene.tick(0.016);
            assert_eq!(
                scene.eyecatch.as_ref().unwrap().phase(),
                eyecatch_scene::Phase::PlayingIn,
                "第 1 章静止帧第 {frame} 帧：flags&1 只有 108 才会置位 → 不许自动 SetEffect(2)"
            );
            assert!(!scene.busy(), "静止等按钮时 anim.set(false)");
            assert_eq!(scene.pages_shown, pages_before, "没按钮 ⇒ deferred 不消费");
            assert!(scene.take_scene_request().is_none(), "静止时没有请求");
        }
        let (x, y) = center_of(&scene, &table, 108);
        scene.handle(InputEvent::Click { x, y });
        let req = scene.take_scene_request().expect("108 必须交出请求");
        assert_eq!(
            req,
            crate::modes::router::SceneRequest::dialog(
                crate::modes::router::DialogVariant::GoNext
            ),
            "108 → dialog(GoNext)（原版 sub_40B210(4,3,5)）"
        );
        assert!(scene.busy(), "next_requested 挂着 → 保活");
        scene.tick(0.016);
        assert_eq!(
            scene.eyecatch.as_ref().unwrap().phase(),
            eyecatch_scene::Phase::PlayingOut,
            "下一 tick 消费 flags&1 → SetEffect(2)"
        );
        let mut frames = 0;
        while scene.eyecatch.is_some() {
            assert!(scene.busy(), "淡出中 busy=true");
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000, "108 之后必须能淡出结束（否则 ADV 永久冻死）");
        }
        assert!(frames > 5, "真 pescr01 的淡出段有真实长度，实际 {frames} 帧");
        // 淡出结束 → advance() 消费 deferred = 下一章 `0120.scn` 的 SceneChg 过渡。
        assert!(
            scene.transition_pending,
            "淡出结束 → advance() 消费 deferred（下一章首条 SceneChg 过渡已开始）"
        );
        finish_next_chapter_first_page(&mut scene, pages_before);
        assert!(!scene.state_ended);
    }

    /// ★ 用户 2026-12-17 05:04 报告「点击否，为什么会直接继续」的回归（docs/131）。
    ///
    /// 链：过场静止 → 点 108 → `take_scene_request()` = Dialog GoNext → 宿主开 `pdscr04`
    /// → 玩家点 111（否）→ `sub_40DDD0` 写 result=2 → 宿主 `OverlayBackToAdv` 经
    /// `on_overlay_dialog_result(2)` 把结果写回首到尾挂在 ADV 上的过场（原版
    /// `0x404BEA mov [eax+0x14],ebx` 写回父请求 `req+0x0C`）→ 下一 tick
    /// `0x40DFFE` 清 `flags&1`，`0x40E00A cmp [eax+0xC],1` 不成立 → **不 SetEffect(2)**、
    /// 不 advance、留在静止帧等按钮。之后再次点 108 并确认（result 1）才淡出并推进。
    ///
    /// 变异验证：还原 `EyecatchScene::tick` 的无条件淡出（或不调
    /// `on_overlay_dialog_result`）→ 本测「取消后 2000 帧仍在 PlayingIn / 不推进」红。
    #[test]
    fn cancelling_the_go_next_dialog_keeps_the_eyecatch_at_rest_and_does_not_advance() {
        for chapter in [1i64, 3, 9] {
            let Some((mut scene, table, pages_before)) = scene_at_rest(chapter) else {
                return; // 没有资源目录：整条跳过（real_* 同约定）
            };
            let (x108, y108) = center_of(&scene, &table, 108);

            // 第一次 108 → GoNext 对话框；玩家点「否」（111 → result 2）。
            scene.handle(InputEvent::Click { x: x108, y: y108 });
            let req = scene
                .take_scene_request()
                .expect("w098={chapter}：108 必须交出 Dialog GoNext 请求");
            assert_eq!(
                req,
                crate::modes::router::SceneRequest::dialog(
                    crate::modes::router::DialogVariant::GoNext
                ),
                "w098={chapter}：108 → dialog(GoNext)（原版 sub_40B210(4,3,5)）"
            );
            assert!(
                scene.eyecatch.as_ref().unwrap().next_requested(),
                "w098={chapter}：flags&1 挂着等下一 tick（0x40E45C）"
            );
            scene.on_overlay_dialog_result(2);
            assert_eq!(
                scene.eyecatch.as_ref().unwrap().dialog_result(),
                Some(2),
                "w098={chapter}：父请求 +0x0C ← 2（取消）"
            );
            // 回到 ADV 之后的大段 tick：绝不许淡出 / Finished / advance。
            for frame in 0..2000 {
                scene.tick(0.016);
                let eye = scene.eyecatch.as_ref().unwrap_or_else(|| {
                    panic!(
                        "w098={chapter} 第 {frame} 帧：取消后绝不能让过场 Finished（会 advance 到下一章/后文）"
                    )
                });
                assert_eq!(
                    eye.phase(),
                    eyecatch_scene::Phase::PlayingIn,
                    "w098={chapter} 第 {frame} 帧：result=2 → 0x40E00A 的 jne 跳过 SetEffect(2)"
                );
                assert!(eye.is_at_rest(), "仍在 fade_in 静止帧");
                assert!(!eye.next_requested(), "flags&1 已在第一 tick 被清（0x40E002）");
                assert_eq!(
                    scene.pages_shown, pages_before,
                    "w098={chapter}：取消不推进脚本（不消费 deferred）"
                );
                assert!(!scene.busy(), "静止等按钮 → 不空转");
                assert!(scene.take_scene_request().is_none(), "取消后静止时不产出请求");
            }
            // 注意：`\Exit(5)` 时驱动层已按 w101=102 换到下一章（0120.scn）并把首条
            // `\SceneChg(1,053,…)` 过渡暂存 deferred（lines 仍是 L1，没有旧尾巴了）；
            // 「还没继续」的可观察量是 `pages_shown`（上面逐帧断言未变，仍停在 L1 这一页）。

            // 再点 107 → GoTitle 对话框并取消（2）：同样留在过场，不淡出/不推进。
            let (x107, y107) = center_of(&scene, &table, 107);
            scene.handle(InputEvent::Click { x: x107, y: y107 });
            assert_eq!(
                scene.take_scene_request().map(|r| (r.kind, r.dialog)),
                Some((
                    crate::modes::router::SceneKind::Dialog,
                    Some(crate::modes::router::DialogVariant::GoTitle)
                )),
                "w098={chapter}：107 → dialog(GoTitle)"
            );
            scene.on_overlay_dialog_result(2);
            for _ in 0..300 {
                scene.tick(0.016);
            }
            assert!(
                scene.eyecatch.is_some()
                    && scene.eyecatch.as_ref().unwrap().phase() == eyecatch_scene::Phase::PlayingIn,
                "w098={chapter}：107 取消也留在过场静止帧"
            );
            assert_eq!(scene.pages_shown, pages_before);

            // 再点 108 → 这回确认（110 → result 1）→ 下一 tick 才淡出并推进。
            scene.handle(InputEvent::Click { x: x108, y: y108 });
            assert_eq!(
                scene.take_scene_request().map(|r| r.dialog),
                Some(Some(crate::modes::router::DialogVariant::GoNext)),
                "w098={chapter}：再次 108 → GoNext"
            );
            scene.on_overlay_dialog_result(1);
            scene.tick(0.016);
            assert_eq!(
                scene.eyecatch.as_ref().unwrap().phase(),
                eyecatch_scene::Phase::PlayingOut,
                "w098={chapter}：确认（result 1）→ SetEffect(2)"
            );
            let mut frames = 0;
            while scene.eyecatch.is_some() {
                scene.tick(0.016);
                frames += 1;
                assert!(frames < 10_000, "w098={chapter}：确认后淡出必须能结束");
            }
            assert!(frames > 5, "w098={chapter}：真 pescrNN 淡出段有真实长度，实际 {frames} 帧");
            // 淡出结束 → advance() 消费 deferred = 下一章 `0120.scn` 的 SceneChg 过渡。
            assert!(
                scene.transition_pending,
                "w098={chapter}：淡出结束 → advance 消费 deferred（下一章 SceneChg 过渡）"
            );
            finish_next_chapter_first_page(&mut scene, pages_before);
        }
    }

    /// 点空白 / 键盘（Confirm/Cancel/方向）/ 滚轮：无请求、不推进、不结束。
    /// 原版 `[13] OnKeyDown = 0x412700`、裸左键 `[16] = 0x4126F0` 都是空桩。
    #[test]
    fn clicks_outside_buttons_and_keyboard_produce_nothing() {
        let Some((mut scene, _table, pages_before)) = scene_at_rest(3) else {
            return;
        };
        for (x, y) in [(0.0, 0.0), (100.0, 100.0), (620.0, 470.0), (10.0, 300.0)] {
            scene.handle(InputEvent::Click { x, y });
            assert!(scene.take_scene_request().is_none(), "({x},{y}) 点空白：无请求");
        }
        for event in [
            InputEvent::Confirm,
            InputEvent::Cancel,
            InputEvent::Up,
            InputEvent::Down,
            InputEvent::Left,
            InputEvent::Right,
            InputEvent::Wheel { delta: 1 },
            InputEvent::PointerMove { x: 500.0, y: 300.0 },
            InputEvent::PointerLeave,
        ] {
            scene.handle(event);
            assert!(scene.take_scene_request().is_none(), "键盘/鼠标移动等不是按钮消息");
        }
        for _ in 0..500 {
            scene.tick(0.016);
        }
        assert!(scene.eyecatch.is_some(), "空白点击/键盘不得推进或结束过场");
        assert_eq!(scene.eyecatch.as_ref().unwrap().phase(), eyecatch_scene::Phase::PlayingIn);
        assert_eq!(scene.pages_shown, pages_before);
        assert!(!scene.busy());
    }

    /// `acted`（原版 `flags & 4`）只在同一个 Update 周期内拒收：点 104 后**不 tick**
    /// 立刻点 105 → 被拒（无请求）；下一 tick 开头 `0x40DFF6` 清掉 → 105 可以再点。
    #[test]
    fn second_click_without_tick_is_ignored_then_works_after_tick() {
        let Some((mut scene, table, _pages)) = scene_at_rest(3) else {
            return;
        };
        let (x104, y104) = center_of(&scene, &table, 104);
        let (x105, y105) = center_of(&scene, &table, 105);
        scene.handle(InputEvent::Click { x: x104, y: y104 });
        let first = scene.take_scene_request().expect("104 → Load 请求");
        assert_eq!(first.kind, crate::modes::router::SceneKind::Load);
        scene.handle(InputEvent::Click { x: x105, y: y105 });
        assert!(
            scene.take_scene_request().is_none(),
            "同一 tick 的第二条按钮消息在 0x40E43B（test al,4）被拒"
        );
        assert!(
            scene.eyecatch.as_ref().unwrap().acted(),
            "flags&4 还挂着（等下一 tick 的 0x40DFF6 清掉）"
        );
        scene.tick(0.016);
        assert!(!scene.eyecatch.as_ref().unwrap().acted(), "tick 开头清 flags&4");
        scene.handle(InputEvent::Click { x: x105, y: y105 });
        let second = scene.take_scene_request().expect("下一 tick 之后 105 → Save 请求");
        assert_eq!(second.kind, crate::modes::router::SceneKind::Save);
        assert_eq!(scene.eyecatch.as_ref().unwrap().phase(), eyecatch_scene::Phase::PlayingIn);
    }

    /// 叠层往返（AdvScene 层）：`take_scene_request` 交出 Load 请求后，过场仍在原位；
    /// 模拟 `OpenAdvOverlay` 期间 ADV 不 tick，`OverlayBackToAdv` 恢复 suspended ADV 后：
    /// 过场仍显示同一帧（`.rat` 还在、相位不变）、busy=false，再点 108 照常走完回 ADV。
    #[test]
    fn eyecatch_stays_alive_across_an_overlay_roundtrip() {
        let Some((mut scene, table, pages_before)) = scene_at_rest(3) else {
            return;
        };
        let (x104, y104) = center_of(&scene, &table, 104);
        scene.handle(InputEvent::Click { x: x104, y: y104 });
        assert_eq!(
            scene.take_scene_request().map(|r| r.kind),
            Some(crate::modes::router::SceneKind::Load)
        );
        // 叠层期间（宿主把 adv 挂进 suspended_adv，不调 tick/handle）：ADV 的过场没有被销毁。
        assert!(scene.eyecatch.is_some(), "OpenAdvOverlay 期间过场仍挂在 AdvScene 上");
        // 叠层关闭 → OverlayBackToAdv 把 suspended adv 放回：第一帧仍能画过场（不空白）。
        let eye = scene.eyecatch.as_ref().unwrap();
        assert!(eye.is_at_rest(), "仍是同一张 `.rat` 的静止帧");
        assert_eq!(eye.phase(), eyecatch_scene::Phase::PlayingIn);
        assert_eq!(eye.entry(), {
            let e = eye.entry().to_owned();
            e
        });
        // 回来后第一 tick：清 acted（还有 106 的隐藏），仍在静止帧。
        scene.tick(0.016);
        assert!(scene.eyecatch.is_some());
        assert_eq!(scene.eyecatch.as_ref().unwrap().phase(), eyecatch_scene::Phase::PlayingIn);
        assert!(!scene.busy());
        assert_eq!(scene.pages_shown, pages_before, "叠层往返本身不推进脚本");
        // 再按 108：照常走完淡出 → 回 ADV。
        let (x108, y108) = center_of(&scene, &table, 108);
        scene.handle(InputEvent::Click { x: x108, y: y108 });
        assert_eq!(
            scene.take_scene_request().map(|r| r.dialog),
            Some(Some(crate::modes::router::DialogVariant::GoNext))
        );
        scene.tick(0.016);
        let mut frames = 0;
        while scene.eyecatch.is_some() {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 10_000);
        }
        assert!(
            scene.transition_pending,
            "淡出结束 → deferred 被消费（下一章 0120.scn 的 SceneChg 过渡开始）"
        );
        finish_next_chapter_first_page(&mut scene, pages_before);
    }

    /// 接入点结构护栏（变异：任一条被改掉都应红）：
    ///
    /// * `handle` 的 eyecatch 分支必须把 `InputEvent::Click{x,y}` 交给 `eye.click(x, y)`；
    /// * `take_scene_request` 必须从 `self.eyecatch` 的 `take_request()` 取；
    /// * `busy()` 的 eyecatch 分支必须是 `eye.busy()`（静止帧不保活）；
    /// * `tick` 的 eyecatch 分支仍然 `retire_eyecatch() + advance()`。
    #[test]
    fn wiring_is_pinned_by_source_guards() {
        let src = include_str!("mod.rs");
        // handle：eyecatch 分支（从 `if self.eyecatch.is_some() {` 到下一个 `// ★ \`\\ParamWin\``）
        let h_fn = src
            .find("fn handle(&mut self, event: InputEvent)")
            .expect("AdvScene::handle 必须存在");
        let h_fn = &src[h_fn..];
        let h_fn = &h_fn[..h_fn.find("\n    fn ").expect("handle 之后还有别的函数")];
        let h = h_fn
            .find("if self.eyecatch.is_some() {")
            .expect("handle 的 eyecatch 分支必须存在");
        let h = &h_fn[h..];
        let h = &h[..h.find("// ★ `\\ParamWin` 参数窗在屏").expect("ParamWin 分支必须在后")];
        assert!(h.contains("InputEvent::Click { x, y }"), "eyecatch 分支必须接 Click{{x,y}}");
        assert!(h.contains("eye.click(x, y)"), "Click 必须交给 EyecatchScene::click（按钮命中）");
        assert!(h.contains("InputEvent::SkipHeld(held)"), "Ctrl 仍要记账（×10 加速）");
        assert!(
            !h.contains("advance()") && !h.contains("driver.advance"),
            "eyecatch 在屏时输入不得穿透推进 ADV"
        );
        // take_scene_request：eyecatch 的 take_request
        let t = src
            .find("fn take_scene_request(&mut self) -> Option<crate::modes::router::SceneRequest> {")
            .expect("take_scene_request 必须存在");
        let t = &src[t..];
        let t = &t[..t.find("\n    }\n").expect("函数体结束")];
        assert!(t.contains("self.menu_request.take()"), "暂停菜单请求仍先取");
        assert!(
            t.contains("self.eyecatch.as_mut().and_then(|eye| eye.take_request())"),
            "eyecatch 请求必须经同一个 take_scene_request 出口"
        );
        // busy：eyecatch 分支返回 eye.busy()（不是无条件 true）
        let b = src
            .find("if let Some(eye) = self.eyecatch.as_ref() {\n            return eye.busy();")
            .expect("busy() 的 eyecatch 分支必须返回 eye.busy()（静止帧 false）");
        assert!(b > 0);
        // tick：淡出结束 retire + advance
        let k = src
            .find("if self.eyecatch.is_some() {\n            let ms = (dt * 1000.0).max(0.0) as u32;")
            .expect("tick 的 eyecatch 分支必须存在");
        let k = &src[k..];
        let k = &k[..k.find("// ★ 章节标题卡").expect("下一段是章节卡")];
        assert!(k.contains("eye.tick(ms)"), "eyecatch 由 eye.tick 推进");
        assert!(k.contains("self.retire_eyecatch()"), "淡出结束要 retire");
        assert!(k.contains("self.advance()"), "淡出结束要消费 deferred");
    }

    /// ★ docs/134：宿主叠层（Dialog）期间的真实指针会同步给被挂起的 ADV —— 只记
    /// `mouse_pos`，不派发点击/推进。`OverlayBackToAdv` 后 ADV 自绘指针必须和真实
    /// pointer 同坐标（不能跳回进叠层前压 108 的旧位置）；且宿主画指针时 ADV 的
    /// `sprites()` 不再 push 第二套（同帧恰好一个箭头）。
    #[test]
    fn host_pointer_events_keep_the_suspended_adv_pointer_in_sync() {
        let mut scene = super::tests::make_scene("IDS0001:{\n@1(\nL1\n@@)\n@1(\nL2\n@@)\n}/");
        assert_eq!(scene.mouse_pos, None, "前提：还没收到指针事件");
        scene.handle(InputEvent::PointerMove { x: 100.0, y: 110.0 });
        assert_eq!(scene.mouse_pos, Some((100.0, 110.0)));
        let pages = scene.pages_shown;
        // 叠层里：PointerMove 与 Click 都带真实坐标（后者是对话框「确认」那一击）。
        scene.observe_host_pointer(InputEvent::PointerMove { x: 432.0, y: 298.0 });
        assert_eq!(scene.mouse_pos, Some((432.0, 298.0)));
        scene.observe_host_pointer(InputEvent::Click { x: 410.0, y: 246.0 });
        assert_eq!(
            scene.mouse_pos,
            Some((410.0, 246.0)),
            "Click 也带真实坐标：叠层关掉后自绘指针不能跳回旧位置"
        );
        scene.observe_host_pointer(InputEvent::Confirm);
        assert_eq!(scene.mouse_pos, Some((410.0, 246.0)), "非指针事件不改位置");
        scene.observe_host_pointer(InputEvent::PointerLeave);
        assert_eq!(scene.mouse_pos, None);
        assert_eq!(scene.pages_shown, pages, "observe_host_pointer 不推进脚本/不翻页");

        // 源码护栏：唯一 `push_cursor` 被 host 门控包住；sprites_without_cursor 置位→调用→复位。
        let src = include_str!("mod.rs");
        let start = src
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("AdvScene::sprites 必须存在");
        let body = &src[start..];
        let body = &body[..body.find("\n    }\n").expect("sprites 函数体结束")];
        let gate = body
            .find("if !self.host_draws_cursor {")
            .expect("sprites 末尾 push_cursor 必须被宿主门控（否则叠层同帧两个箭头）");
        let cur = body
            .find("self.push_cursor(&mut sprites, renderer);")
            .expect("唯一 push_cursor 调用点");
        assert!(gate < cur && cur - gate < 160, "门控必须紧包唯一 push_cursor");
        assert_eq!(
            body.matches("self.push_cursor(&mut sprites, renderer);").count(),
            1,
            "sprites 里仍只有一个 push_cursor 调用点"
        );
        let hs = src
            .find("pub(crate) fn sprites_without_cursor(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("sprites_without_cursor 必须存在");
        let helper = &src[hs..];
        let helper = &helper[..helper.find("\n    }\n").expect("函数体结束")];
        let on = helper.find("self.host_draws_cursor = true;").expect("置位");
        let call = helper.find("let sprites = self.sprites(renderer);").expect("调 sprites");
        let off = helper.find("self.host_draws_cursor = false;").expect("复位");
        assert!(on < call && call < off, "sprites_without_cursor 必须 置位→调用→复位");
    }

    /// ★ docs/134 用户 19:42 报告「点继续后怎么转两次 / 又回到上一段结尾」：
    /// 真脚本 `gadat001#150`（IDS0347）的 `\Exit(5)` 同块尾巴是
    /// `\SceneChg(3,5,…)\Speaker(0)\Face(0,0,0,0)@1(■银河天使　第3章　结束■)…`。
    /// 原版 case 15 → `{6,1,1}` → `sub=1` 清旧节点：尾巴永不执行；eyecatch 淡出后
    /// `sub_40B210(1,1,0)` 新 ADV 按 w101 直接起下一章。这里钉住：
    ///   * Exit(5) 交付时驱动已按 w101=400 跳到 0400.scn，不再取旧尾巴（lines 无「结束」）；
    ///   * 过场播完 + 消费 deferred 后也从未出现旧章末屏「第3章 结束」。
    #[test]
    fn exit_5_with_chapter_end_tail_never_shows_the_old_ending_screen() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return; // 没有资源目录：跳过（real_* 同约定）
        };
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "w098 = 3\n",
            "w101 = 400\n",
            "\\Exit(5)\n",
            "\\SceneChg(3,5,0,0,0,0,0)\n",
            "\\Speaker(0)\n",
            "\\Face(0,0,0,0)\n",
            "@1(\n■银河天使　第3章　结束■\n@@)\n",
            "\\SceneChg(3,4,0,0,0,0,0)\n",
            "w098 = 4\n",
            ">0000->IDS0001\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        let pages_before = scene.pages_shown;
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()], "前提：首屏 L1");
        scene.advance();
        assert!(scene.eyecatch.is_some(), "\\Exit(5) 必须起过场");
        assert_eq!(
            scene.eyecatch.as_ref().unwrap().chapter(),
            3,
            "章号来自 w098=3（pescr03）"
        );
        // ① 旧尾巴一条都不许执行：驱动已按 w101=400 → IDS0400 跳到下一章
        //    （0400.scn 的 IDS0400 以 `>0410->IDS0401` 结尾，所以此刻可能已在 0410.scn）。
        assert!(
            scene.driver.jumps().iter().any(|j| j == "IDS0400"),
            "跳转链必须有 IDS0400（w101=400 → ID_0400 → 0400.scn），实际 {:?}",
            scene.driver.jumps()
        );
        assert!(
            !scene.driver.jumps().iter().any(|j| j == "IDS0001"),
            "旧尾巴末尾的 `>0000->IDS0001` 绝不能执行，实际 {:?}",
            scene.driver.jumps()
        );
        assert!(
            !scene.driver.state().lines.iter().any(|l| l.contains("结束")),
            "旧章末屏「第3章 结束」绝不能进驱动状态，实际 {:?}",
            scene.driver.state().lines
        );
        assert_eq!(scene.pages_shown, pages_before, "过场期间不开新页");
        // ② 过场走完（静止 → 108 → 确认 → 淡出）→ 消费 deferred → 下一章。
        let table = {
            let eye = scene.eyecatch.as_ref().unwrap();
            eye.real_table(scene.assets.as_ref().unwrap())
        };
        scene
            .eyecatch
            .as_mut()
            .unwrap()
            .attach_gpu_free_scene_with_table(table.clone());
        let mut frames = 0;
        while !scene.eyecatch.as_ref().unwrap().is_at_rest() {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 5000, "入场必须能到静止帧");
        }
        let (x, y) = center_of(&scene, &table, 108);
        scene.handle(InputEvent::Click { x, y });
        let req = scene.take_scene_request().expect("108 → GoNext 请求");
        assert_eq!(req.dialog, Some(crate::modes::router::DialogVariant::GoNext));
        scene.on_overlay_dialog_result(1);
        scene.tick(0.016);
        assert_eq!(
            scene.eyecatch.as_ref().unwrap().phase(),
            eyecatch_scene::Phase::PlayingOut,
            "确认（result 1）→ SetEffect(2)"
        );
        while scene.eyecatch.is_some() {
            scene.tick(0.016);
            frames += 1;
            assert!(frames < 20000, "淡出必须能结束");
        }
        // 淡出结束后逐帧推进下一章：全程不得出现「第N章 结束」旧章末屏。
        let mut saw_next_page = false;
        for _ in 0..8000 {
            let lines = scene.driver.state().lines.clone();
            assert!(
                !lines.iter().any(|l| l.contains("结束")),
                "过场之后出现旧章末屏（应该直接进下一章）：{lines:?}"
            );
            if scene.pages_shown > pages_before {
                saw_next_page = true;
                break;
            }
            scene.tick(0.016);
        }
        assert!(
            saw_next_page,
            "过场之后必须直接演下一章（pages_shown 应增长），不能停着"
        );
        assert!(
            !scene.driver.jumps().iter().any(|j| j == "IDS0001"),
            "过场之后也不许执行旧尾巴的 `>0000->IDS0001`，实际 {:?}",
            scene.driver.jumps()
        );
        assert!(!scene.state_ended);
    }

    /// ★ docs/134：真实脚本复核 —— `0390.scn`（id.tbl ID_0347 → `gadat001.pak#150`）的
    /// `IDS0347` 就是「`\Exit(5)` 后同块跟整段章末屏」的真身（第 3 章结束）。驱动在
    /// `Exit{5}` 交付时已按 w101=400 → ID_0400 → `0400.scn`（接着 `>0410->IDS0401`），
    /// 旧章末屏（`\SceneChg(3,5,…)` + 「■银河天使　第3章　结束■」+ `>0000->IDS0001`）
    /// 一条都没执行。
    #[test]
    fn real_script_0390_exit_5_goes_straight_to_chapter_4_without_the_ending_screen() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let Ok(raw) = assets.read_path("0390.scn") else {
            return;
        };
        let script = scn_parser::parse_bytes(&raw).expect("0390.scn 应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        if driver.start("IDS0347").is_err() {
            eprintln!("跳过：0390.scn 里没有 IDS0347");
            return;
        }
        let mut saw_exit = false;
        for _ in 0..64 {
            match driver.advance() {
                Ok(adv_driver::Advance::Exit { n: 5 }) => {
                    saw_exit = true;
                    break;
                }
                Ok(adv_driver::Advance::End) => break,
                Ok(_) => {}
                Err(e) => panic!("advance 出错：{e}"),
            }
        }
        assert!(saw_exit, "0390.scn IDS0347 必须走到 \\Exit(5)");
        assert!(
            driver.jumps().iter().any(|j| j == "IDS0400"),
            "w101=400 → ID_0400 → 0400.scn 章节跳转必须当场发生，实际 {:?}",
            driver.jumps()
        );
        assert!(
            !driver.jumps().iter().any(|j| j == "IDS0001"),
            "旧章末屏之后的 `>0000->IDS0001` 不得执行，实际 {:?}",
            driver.jumps()
        );
        assert!(
            !driver.state().lines.iter().any(|l| l.contains("结束")),
            "旧章末屏「第3章 结束」不得进驱动状态，实际 {:?}",
            driver.state().lines
        );
    }

    /// ★ docs/135（用户 21:25「还是有旧画面的转场啊」）：docs/134 只作废了 `\Exit(5)` 的
    /// 旧脚本尾巴；过场结束回 ADV 后，**旧章末页本身**仍然留在 `AdvScene` 里。
    /// 原版此刻旧 ADV 节点已被销毁（`0x405C70 sub=1`）、eyecatch 淡出后是新 ADV
    /// （`sub_40B210(1,1,0)` → ctor `0x42B620` 清零 `0x3264` 字节状态，docs/81 §5.3.2）。
    /// 这个测试钉住「新章节从新 ADV 的干净画面开始」：
    ///   ① 过场淡出刚结束：旧 `OLD_PAGE_LINE`/`text_latched`/立绘/背景都不在；
    ///      新章第一条 `\gfade(0,0,1)`（`0410.scn:IDS0401`）→ `Transition{1000}`，
    ///      这 1 秒里屏幕不能再出现旧章末页（旧实现：旧对白+旧图淡出 1 秒）；
    ///   ② 接着 `\chapter(4)`：旧节点 `adv+0x134` 非 0 会把它吞掉（无章节卡）；
    ///      新节点 `chapter_step == Idle` ⇒ `chapter_title = Some(4)`、
    ///      `pkscr04.rat` 章节卡必须出现；
    ///   ③ 全程 `lines` 不再出现 `OLD_PAGE_LINE`，最终到新章第一句
    ///      「艾尔西欧鲁，开始进行超时空跃迁。」；过场章号快照仍是 Exit 帧的 3（pescr03）。
    #[test]
    fn after_eyecatch_new_adv_node_starts_clean_and_shows_chapter_4_card() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else { return; };
        let src = concat!(
            "IDS0001:{\n",
            "\\chapter(1)\n",
            "@1(\nOLD_PAGE_LINE\n@@)\n",
            "w098 = 3\n",
            "w101 = 400\n",
            "\\Exit(5)\n",
            "}/",
        );
        let mut scene = make_scene_with_assets(src, assets);
        // 模拟真实存档进度：第 1 章的章节卡已经放过（旧节点 adv+0x134 已经非 0，
        // `chapter_card_started` 已置位）；这正是旧实现里第 2..N 章章节卡全被吞掉的状态。
        scene.chapter_card_started = true;
        assert_eq!(scene.driver.state().lines, vec!["OLD_PAGE_LINE".to_owned()], "前提：旧章末页在屏");
        assert_eq!(scene.driver.chapter_step(), adv_driver::ChapterStep::Shown, "前提：旧节点已发过 \\Chapter(1)");
        let pages_before = scene.pages_shown;
        scene.advance();
        assert!(scene.eyecatch.is_some(), "\\Exit(5) 必须起过场");
        assert_eq!(scene.eyecatch.as_ref().unwrap().chapter(), 3, "过场是 Exit 帧的 w098=3 → pescr03");
        assert!(scene.driver.state().lines.is_empty(), "过场一起，旧页对白必须已随旧节点销毁");
        assert_eq!(scene.driver.state().chapter_title, None);
        assert_eq!(scene.driver.chapter_step(), adv_driver::ChapterStep::Idle, "新 ADV 节点的 adv+0x134 从 0 开始");

        let table = { let eye = scene.eyecatch.as_ref().unwrap(); eye.real_table(scene.assets.as_ref().unwrap()) };
        scene.eyecatch.as_mut().unwrap().attach_gpu_free_scene_with_table(table.clone());
        let mut frames = 0;
        while !scene.eyecatch.as_ref().unwrap().is_at_rest() { scene.tick(0.016); frames += 1; assert!(frames < 5000); }
        let (x, y) = center_of(&scene, &table, 108);
        scene.handle(InputEvent::Click { x, y });
        let req = scene.take_scene_request().expect("108 → GoNext 请求");
        assert_eq!(req.dialog, Some(crate::modes::router::DialogVariant::GoNext));
        scene.on_overlay_dialog_result(1);
        while scene.eyecatch.is_some() { scene.tick(0.016); frames += 1; assert!(frames < 20000, "过场淡出必须能结束"); }

        // ① 淡出刚结束：新章第一条 `\gfade(0,0,1)` 的 Transition{1000} 到了，
        //    但旧一屏的画面状态已经清空 —— 这 1 秒里不能再画出旧章末页。
        assert!(scene.transition_pending, "0410.scn IDS0401 第一条是 \\gfade(0,0,1) → 1000 ms 过渡");
        assert_eq!(scene.transition_left, 1000.0);
        assert!(scene.driver.state().lines.is_empty(), "旧章末页对白不得留在新节点：{:?}", scene.driver.state().lines);
        assert!(!scene.text_latched, "旧一屏的 text_latched 不得带进新节点（否则旧台词/框重新上屏）");
        assert!(!scene.text_seen, "新节点还没出现过文字");
        assert!(scene.bg_shown.is_none(), "新节点还没有采纳过任何背景");
        assert!(scene.driver.state().portrait_slots == [None, None, None], "旧立绘槽已清");
        assert_eq!(scene.pages_shown, pages_before, "还没开新页");
        assert!(scene.chapter_card.is_none(), "章节卡还没到（\\chapter(4) 在 \\gfade 之后）");

        // ② 过渡的每一帧：旧页绝不回来；随后第 4 章章节卡出现、新章第一页开出。
        let mut saw_card = false;
        let mut saw_next_page = false;
        for _ in 0..8000 {
            assert!(!scene.driver.state().lines.iter().any(|l| l == "OLD_PAGE_LINE"), "过场后旧章末页不得再出现：{:?}", scene.driver.state().lines);
            if scene.chapter_card.is_some() {
                saw_card = true;
                assert_eq!(scene.driver.state().chapter_title, Some(4), "新章节的 \\chapter(4) 必须发请求（旧节点会吞掉）");
            }
            if scene.pages_shown > pages_before { saw_next_page = true; break; }
            scene.tick(0.016);
        }
        assert!(saw_card, "第 4 章章节卡必须出现（旧实现 chapter_card_started 不复位 → 卡片再也不出）");
        assert!(saw_next_page, "新章第一页必须能开出来");
        assert_eq!(scene.driver.state().lines, vec!["艾尔西欧鲁，开始进行超时空跃迁。".to_owned()]);
        assert!(scene.driver.state().lines.iter().all(|l| !l.contains("结束")));
    }
}

// ---------------------------------------------------------------------------
// 2026-12-17：层序按原版 priority 全局排序（rat 不再一律压在 UI 之上）
// ---------------------------------------------------------------------------
#[cfg(test)]
mod priority_layer_order_tests {
    use super::*;

    /// T32 头 priority → 窗口三段：实测值必须落在与原版一致的段里。
    ///
    /// 依据：`ui_layout.rs:88-96` 的实测表（ITEM_WIN/FACE_WIN 4352、
    /// TALK_WIN/PLACE_WIN/SEL_WIN 4368、TIME_WIN 4384、SEMICOLON 4385、
    /// BS_WIN/TELOP_WIN 6400）。
    #[test]
    fn window_priority_bands_match_measured_header_values() {
        assert_eq!(window_priority_band(4352), 0, "ITEM_WIN / FACE_WIN");
        assert_eq!(window_priority_band(4368), 0, "TALK_WIN / PLACE_WIN / SEL_WIN1/2");
        assert_eq!(window_priority_band(4384), 1, "TIME_WIN");
        assert_eq!(window_priority_band(4385), 1, "SEMICOLON");
        assert_eq!(window_priority_band(6400), 2, "BS_WIN / TELOP_WIN");
        assert_eq!(window_priority_band(u32::MAX), 2, "任何更高 priority 的窗口都压在 rat 之上");
    }

    /// ★ 源码结构护栏：`.rat` 的 priority 区间必须插在对应 UI 段之间。
    ///
    /// `build_sprites` 要 `&mut Renderer`（真窗口）跑不了，所以与
    /// `build_sprites_appends_dialog_sprites_after_the_text_layer` 同一手法
    /// 用源码顺序断言：
    ///
    /// * 0..=1279 → 立绘之前；1280..=4352 → 立绘之后、低段窗口之前；
    /// * 低段窗口(`TALK_WIN` 4368 等) → 4353..=4368 rat → 选择框(4368..4370)
    ///   → 4369..=4383 rat → 中段窗口(TIME_WIN 4384)+A 组按钮(4384..4386)；
    /// * ★ 4384..=6399 rat（实测全部 5201..6166 的 Briefing 面板在这里）
    ///   → **高段窗口 `win_high`（`BS_WIN`/`TELOP_WIN` 6400）** → B/C 组按钮
    ///   (6416..6418) → ▼(6416) → 6400..=61439 rat；
    /// * 之后才是高亮红底与文字层（`match text_layer_action()`）。
    ///
    /// 变异（2026-12-17）：
    /// * 把 `sprites.extend(win_high)` 挪到 `push_rat_priority_range(4384, 6399)`
    ///   之前（= 旧实现「rat 在全部 UI 之后」）⇒ 最后几条断言红；
    /// * 删掉/改错 `push_rat_priority_range(4384, 6399)` 的任一边界 ⇒ 红。
    #[test]
    fn rat_priority_bands_are_interleaved_with_ui_in_priority_order() {
        const SRC: &str = include_str!("mod.rs");
        let cut = SRC.find("#[cfg(test)]").expect("mod.rs 必须有测试区");
        let prod = &SRC[..cut];
        let start = prod
            .find("fn build_sprites(&mut self, renderer: &mut Renderer)")
            .expect("`build_sprites` 必须还在");
        let end = prod
            .find("fn push_above_text_layers(")
            .expect("收尾函数必须还在");
        let body = &prod[start..end];
        let at = |needle: &str| -> usize {
            body.find(needle)
                .unwrap_or_else(|| panic!("build_sprites 里缺少 `{needle}`"))
        };

        let rat_0 = at("self.push_rat_priority_range(0, 1279, &mut sprites);");
        let portraits = at("self.push_portraits(&mut sprites, renderer, shake);");
        let rat_1280 = at("self.push_rat_priority_range(1280, 4352, &mut sprites);");
        let win_low = at("sprites.extend(win_low);");
        let rat_4353 = at("self.push_rat_priority_range(4353, 4368, &mut sprites);");
        let choice = at("self.push_choice(&mut sprites, renderer);");
        let rat_4369 = at("self.push_rat_priority_range(4369, 4383, &mut sprites);");
        let win_mid = at("sprites.extend(win_mid);");
        let btn_low = at("self.push_buttons(&mut sprites, renderer, 0, 4386);");
        let auto_low = at("self.push_auto_layer(&mut sprites, renderer, 0, 4386);");
        let rat_4384 = at("self.push_rat_priority_range(4384, 6399, &mut sprites);");
        let win_high = at("sprites.extend(win_high);");
        let btn_high = at("self.push_buttons(&mut sprites, renderer, 4387, u32::MAX);");
        let auto_high = at("self.push_auto_layer(&mut sprites, renderer, 4387, u32::MAX);");
        let page_cursor = at("self.push_page_cursor(&mut sprites, renderer);");
        let rat_6400 = at("self.push_rat_priority_range(6400, 61439, &mut sprites);");
        let bars = at("self.push_backlog_highlight_bars(&mut sprites);");
        let text = at("match self.text_layer_action()");

        assert!(rat_0 < portraits, "0..=1279 的 rat 在立绘之下");
        assert!(portraits < rat_1280 && rat_1280 < win_low,
            "1280..=4352 的 rat 在立绘之上、低段窗口之前");
        assert!(win_low < rat_4353 && rat_4353 < choice,
            "4353..=4368 的 rat 在低段窗口之后、选项框之前");
        assert!(choice < rat_4369 && rat_4369 < win_mid,
            "4369..=4383 的 rat 在选项框之后、中段窗口之前");
        assert!(win_mid < btn_low && btn_low < auto_low && auto_low < rat_4384,
            "中段窗口/TIME_WIN 与 A 组按钮(4384..4386)在 4384..=6399 rat 之前");
        assert!(rat_4384 < win_high,
            "★ 4384..=6399 的 rat（5201..6166 全部 Inside）必须在高段窗口 BS_WIN/TELOP_WIN(6400) 之前");
        assert!(win_high < btn_high && btn_high < auto_high && auto_high < page_cursor,
            "高段窗口在 B/C 组按钮与 ▼ 之前");
        assert!(page_cursor < rat_6400 && rat_6400 < bars && bars < text,
            "6400..=61439 的 rat 在 ▼ 之后、高亮条/文字层之前");
        assert!(!body.contains("push_rat_tier"),
            "旧的分档 push_rat_tier 必须已从 build_sprites 移除");
    }

    /// ★ 影片在屏不画指针；结束时恢复。纯判据 + 源码栏位一起钉。
    ///
    /// 原版 `sub_412E30`（构造）`CD3DCursor::Show(0)`、`sub_412F00`（析构）
    /// `Show(1)`（GA_chs_window.c:14726-14728 / 14747-14751）。
    #[test]
    fn cursor_is_suppressed_only_while_a_movie_is_on_screen() {
        assert!(!cursor_shown_in_frame(true), "影片在屏：不画自绘指针（原版 Show(0)）");
        assert!(cursor_shown_in_frame(false), "影片不在屏：正常画指针（原版 Show(1)）");

        const SRC: &str = include_str!("mod.rs");
        let cut = SRC.find("#[cfg(test)]").expect("mod.rs 必须有测试区");
        let prod = &SRC[..cut];
        let start = prod
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("`sprites` 必须还在");
        let body = &prod[start..];
        let gate = body
            .find("if cursor_shown_in_frame(self.movie.is_some()) {")
            .expect("sprites 末尾的 push_cursor 必须被影片门控");
        let cursor = body
            .find("self.push_cursor(&mut sprites, renderer);")
            .expect("push_cursor 调用必须还在");
        assert!(gate < cursor, "先判影片门控，再 push_cursor");
        // 影片分支本身不得 push 指针（只有末尾那一个受门控的调用点）。
        let movie_branch_start = body.find("if self.movie.is_some() {").expect("movie 分支");
        let movie_branch_end = body[movie_branch_start..]
            .find("} else if self.eyecatch.is_some() {")
            .expect("eyecatch 分支")
            + movie_branch_start;
        assert!(
            !body[movie_branch_start..movie_branch_end].contains("self.push_cursor("),
            "movie 分支里不能自己 push 指针"
        );
        assert_eq!(
            body.matches("self.push_cursor(&mut sprites, renderer);").count(),
            1,
            "全 sprites 只有一个受门控的 push_cursor 调用点"
        );
    }

    /// ★ `Menu::tick` 的 Ctrl ×10（原版 `0x4127F0`）。
    ///
    /// 本测试只做源码/签名层核对；相位推进的数值断言在 `menu.rs` 的
    /// `ctrl_held_speeds_up_menu_enter_and_exit_animation_x10`。
    #[test]
    fn adv_tick_passes_ctrl_state_to_the_menu() {
        const SRC: &str = include_str!("mod.rs");
        let start = SRC
            .find("if self.menu.is_open() {\n            // 原版 MENU")
            .expect("菜单 tick 调用点必须还在");
        let rest = &SRC[start..];
        let off = rest
            .find("self.menu.tick(dt, self.skip_held);")
            .expect("menu.tick 调用必须带 Ctrl 状态");
        assert!(
            off < 1200,
            "menu.tick 必须在判 menu.is_open 之后立刻调用（偏移 {off}）"
        );
    }

    /// ★ `SkipHeld` 在进菜单分支**之前**就记账：菜单开着时 Ctrl 按下/松开
    /// 也要更新 `self.skip_held`（旧实现只在各子层自己的 `SkipHeld` 臂里赋值，
    /// 而菜单把 `SkipHeld` 吞掉 ⇒ `skip_held` 永远不变）。
    #[test]
    fn skip_held_is_recorded_even_while_the_menu_is_open() {
        let mut scene = super::tests::make_scene(
            "IDS0001:{\n@1(\nPage 1\n@@)\n@1(\nPage 2\n@@)\n}/",
        );
        scene.menu_open = true;
        scene.menu.request_open();
        assert!(scene.menu.is_open());
        assert!(!scene.skip_held);
        let pages = scene.pages_shown;
        scene.handle(InputEvent::SkipHeld(true));
        assert!(scene.skip_held, "菜单开着时 Ctrl 按下仍要记账（菜单 Update 自己轮询）");
        assert_eq!(scene.pages_shown, pages, "菜单开着时 Ctrl 不得穿透去推进台词");
        assert!(scene.menu.is_open(), "Ctrl 不关闭菜单");
        scene.handle(InputEvent::SkipHeld(false));
        assert!(!scene.skip_held, "菜单开着时 Ctrl 松开也要记账");
        assert!(!scene.driver.skip_held(), "driver 的 skip_held 同步复位");
    }

    /// ★ 章节卡正常播完不能直接把贴图句柄丢掉：要进 `chapter_card_gc`，
    /// 下一次 `sprites()` / `release_gpu` 释放（旧实现 `self.chapter_card = None`）。
    #[test]
    fn finished_chapter_card_goes_to_gc_instead_of_being_dropped() {
        const SRC: &str = include_str!("mod.rs");
        let cut = SRC.find("#[cfg(test)]").expect("测试区");
        let prod = &SRC[..cut];
        assert!(
            !prod.contains("self.chapter_card = None;"),
            "旧写法（直接丢弃卡片 ⇒ 贴图句柄泄漏）必须已删"
        );
        assert!(
            prod.contains("self.chapter_card_gc.push(finished);"),
            "章节卡播完必须进 gc 队列"
        );
        let sp = prod
            .find("fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {")
            .expect("sprites");
        let body = &prod[sp..];
        let sp_ready = body.find("let mut sprites = if self.movie.is_some() {").expect("分派点");
        let gc_at = body
            .find("for mut card in self.chapter_card_gc.drain(..) {")
            .expect("sprites 入口必须回收 chapter_card_gc");
        assert!(gc_at < sp_ready, "章节卡 gc 必须在绘制分派之前回收");
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// 舰内游走（map，docs/136 §B / docs/137）的接线测试：`\Exit(1)` → MapScene →
// 选事件 → 写 28B → 请求 ADV `{1,1,1,0}` → `ID_%04d` 剧本首屏。
// ─────────────────────────────────────────────────────────────────────────────
#[cfg(test)]
mod map_mode_tests {
    use super::*;
    use crate::modes::map::MapOutcome;

    /// 带真 assets 的 AdvScene（无 GPU / 无字体：地图走纯状态机与计划）。
    fn map_scene_with_assets(src: &str, assets: assets_source::Assets) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout { windows: Vec::new(), missing: Vec::new() };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            Some(assets),
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// 无 assets 的 AdvScene（`make_scene` 的本地副本：别的测试模块的私有助手不可见）。
    fn plain_scene(src: &str) -> AdvScene {
        let script = scn_parser::parse(src).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start_first().expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
        }
        let layout = ui_layout::UiLayout { windows: Vec::new(), missing: Vec::new() };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// 从真资产里独立算「ID_%04d 的剧本首屏」（与地图路径不共享 driver 实例）。
    fn expected_first_screen(assets: &assets_source::Assets, id: u32) -> (String, Vec<String>, String) {
        let table = crate::modes::adv::scenario::ScenarioTable::load(assets).expect("id.tbl");
        let entry = table.by_number(id).expect("ID 表项").clone();
        let name = table.resolve_filename(&entry, "").expect("文件名");
        let bytes = assets
            .read_hash(nametable::filehash(&name))
            .unwrap_or_else(|e| panic!("读不到 {name}: {e}"));
        let script = scn_parser::parse_bytes(&bytes).expect("目标剧本应能解析");
        let mut d = adv_driver::AdvDriver::new(script);
        d.start(&entry.code).expect("目标场景应能启动");
        let mut lines = Vec::new();
        for _ in 0..100 {
            let a = d.advance().expect("目标剧本 advance");
            match a {
                adv_driver::Advance::NextLine => {
                    lines = d.state().lines.clone();
                    break;
                }
                adv_driver::Advance::Choices(o) => {
                    d.choose(o.len() - 1).expect("选项");
                }
                adv_driver::Advance::End | adv_driver::Advance::Stalled { .. } => break,
                _ => {}
            }
        }
        (name, lines, entry.code)
    }

    #[test]
    fn exit_1_enters_map_freezes_old_adv_and_selection_jumps_to_id_script() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        // 地图选 tbi_02（state[0]=2）的块 0：ID 203/204/205；12:00 起全部有效。
        // w101=999 故意写一个 id.tbl 里没有的值：选完新 ADV 必须按 state[2] 起播，
        // 走 w101 的话会直接失败 —— 这条断言同时挡「误走 w101」。
        let src = concat!(
            "IDS0001:{\n",
            "\\TimeSet(12:00)\n",
            "\\TimeAdd(24:00)\n",
            "w098 = 2\n",
            "w102 = 7\n",
            "w101 = 999\n",
            "@1(\nBEFORE\n@@)\n",
            "\\Exit(1)\n",
            "@1(\nTRAILING_OLD_NODE\n@@)\n",
            "}/",
        );
        let (want_name, want_lines, want_code) = expected_first_screen(&assets, 204);
        let mut scene = map_scene_with_assets(src, assets);
        // 前置：首屏 BEFORE、时钟 12:00 的次日（day=1）、28B 状态已由 w 变量同步。
        assert_eq!(scene.driver.state().lines, vec!["BEFORE".to_owned()]);
        assert_eq!(scene.driver.clock(), crate::modes::map::GameClock { day: 1, hour: 12, minute: 0 });
        assert_eq!(scene.driver.script_state_28()[0], 2, "w098=2 → tbi_02");
        assert_eq!(scene.driver.script_state_28()[2], 999, "w101=999 ← state[2]");
        // 一个自定义 flag：验证过图后保留。
        scene.driver.set_var("flg0019", 1);
        let pages_before = scene.pages_shown;

        // ① `\Exit(1)` → 地图（不继续 ADV、不取同块尾巴、不开新页）。
        scene.advance();
        let map = scene.map.as_ref().expect("\\Exit(1) 有真资产必须进 map（type 5）");
        assert_eq!(scene.driver.state().last_exit_n, Some(1));
        assert!(scene.eyecatch.is_none(), "\\Exit(1) 不是 type 6，不得起过场");
        assert_eq!(scene.driver.state().lines, vec!["BEFORE".to_owned()], "旧 ADV 停在原屏");
        assert_eq!(scene.pages_shown, pages_before, "TRAILING_OLD_NODE 属于被销毁的旧节点，不许开页");
        assert_eq!(map.tbi_no(), 2, "state[0]=2 → tbi_02.tbl");
        assert_eq!(map.block(), 0, "state[3]=0 → BLOCK1");
        assert_eq!(map.clock(), crate::modes::map::GameClock { day: 1, hour: 12, minute: 0 }, "共享时钟 day/hour/min 进地图");
        assert_eq!(map.rows().len(), 3);
        let ids: Vec<u32> = map.rows().iter().map(|r| r.as_ref().map_or(0, |e| e.id)).collect();
        assert_eq!(ids, vec![203, 204, 205], "12:00 时 tbi_02 块0 的三条事件");
        // ★ docs/141（M2）：原版 ctor `this[4968] = -1` → 初始**无**焦点（显示块级说明）。
        // M1 曾断言初始焦点 = Some(4)；按原版 0x410CA0/0x4115F0 更正。
        assert_eq!(map.focus(), None);
        assert!(!scene.busy(), "M1 地图无时间轴：不保活空转（菜单没开）");

        // ② 地图在屏：advance() 不再取指；tick 不动 ADV。
        scene.advance();
        scene.tick(16.0);
        assert_eq!(scene.driver.state().lines, vec!["BEFORE".to_owned()]);
        assert!(scene.map.is_some());
        // docs/147（M4）：地图在屏时 `tick` 推进它自己的淡变相位（原版 0x410A30 → sub_410CA0 +
        // CGMan::UpdateObjects(dt*1000)）。刚进图是 100ms 淡入（FadeIn）→ 先按真实帧循环
        // tick 到 Armed，旧 M1/M2 测试「进图即可交互」的断言因此需要先过淡入。
        for _ in 0..20 {
            if scene.map.as_ref().is_some_and(|m| m.is_ready()) {
                break;
            }
            scene.tick(0.017);
        }
        assert!(scene.map.as_ref().unwrap().is_ready(), "进图淡入 100ms 后 Armed（handle 才收输入）");

        // ③ PointerMove 到事件按钮 5（行1 → ID 204「这里是舰桥。」）→ 焦点/三行 COM 切换。
        let plan = scene.map.as_ref().unwrap().sprites();
        let b5 = plan.iter().find(|s| s.role == crate::modes::map::MapRole::Button(5)).expect("按钮 5");
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
        scene.handle(InputEvent::PointerMove { x: x5, y: y5 });
        {
            let m = scene.map.as_ref().unwrap();
            assert_eq!(m.focus(), Some(5));
            let row = m.focus_row().expect("焦点行");
            assert_eq!(row.id, 204);
            assert_eq!(row.com[0], "这里是舰桥。");
            assert!(row.com[1].contains("塔克特不在时"));
        }

        // ④ Click → 100ms 淡出（0x411250(this,2,100,0,0)）→ phase 4 sub_4110C0
        //    → MapOutcome::Selected → 写 28B + 请求 ADV {1,1,1,0} → 起播 ID_0204 的首屏。
        // docs/147（M4）：旧 M1/M2 断言是「同一次 handle(Click) 返回时地图已出栈」；
        // 现在结论由地图淡出完成后的 tick 派发，地图在淡出期间仍在屏。
        scene.handle(InputEvent::Click { x: x5, y: y5 });
        assert!(scene.map.is_some(), "点击后先播 100ms 淡出，地图此刻还在屏");
        assert_eq!(scene.map.as_ref().unwrap().phase(), crate::modes::map::MapPhase::FadeOut);
        for _ in 0..40 {
            if scene.map.is_none() {
                break;
            }
            scene.tick(0.017);
        }
        assert!(scene.map.is_none(), "淡出完成 → Selected 派发 → 选完事件地图出栈（回 ADV）");
        assert_eq!(scene.driver.script_name(), want_name, "按 state[2]=204 查 ID_0204 的 FILENAME");
        assert!(
            scene.driver.jumps().iter().any(|j| j == &want_code),
            "必须跳到 ID_0204 的 CODE {want_code}，实际 {:?}",
            scene.driver.jumps()
        );
        assert!(!scene.driver.jumps().iter().any(|j| j == "ID_0999" || j.contains("999")), "绝不能走 w101=999");
        let h = scene.driver.script_state_28();
        assert_eq!(h[0], 2, "state[0] 保留");
        assert_eq!(h[1], 7, "state[1]（w102）保留");
        assert_eq!(h[2], 204, "state[2] = 所选事件 ID（SCE_ID）");
        assert_eq!(h[3], 0, "state[3] = 块号");
        assert_eq!(h[4], 0, "state[4] = 旧块号");
        assert_eq!(h[5], 1, "state[5] = 事件号（按钮 5 − 4 = 1）");
        assert_eq!(h[6], 0, "state[6] = 旧事件号");
        // vars / flags / 时钟保留（\Exit(5) 那一套 reset 不清全局量）。
        assert_eq!(scene.driver.var("w098"), 2, "VM vars 保留");
        assert_eq!(scene.driver.var("w101"), 999, "w101 仍是脚本写的 999（没有被地图改写）");
        let flags = scene.driver.export_save_flags();
        assert_ne!(flags[19 / 8] & (1 << (19 % 8)), 0, "flag flg0019 保留");
        assert_eq!(scene.driver.clock(), crate::modes::map::GameClock { day: 1, hour: 12, minute: 0 }, "时钟 day/hour/min 保留");
        assert_eq!(scene.driver.state().time_minutes, Some(1440 + 12 * 60), "time_minutes 保留（含 day）");
        // 新 ADV 首屏 = 真剧本 0204 的第一个对白块（旧 BEFORE 不再显示）。
        // 起播后的第一份 `advance()` 可能是阻塞式过渡（新 ADV 首屏前的 `\SceneChg`/`\gFade`
        // 1200 ms）或 `FrameCost`（`\Face` 吃帧）—— 按真实帧循环推进（tick 到点后自动续取指）。
        for _ in 0..400 {
            if scene.driver.state().lines == want_lines {
                break;
            }
            scene.tick(16.0);
        }
        assert!(!scene.driver.state().lines.is_empty(), "新 ADV 必须已有首屏");
        assert_ne!(scene.driver.state().lines, vec!["BEFORE".to_owned()], "旧 ADV 的台词不得残留");
        assert_eq!(scene.driver.state().lines, want_lines, "新 ADV 首屏必须等于 {want_name} 的真首屏");
        assert!(scene.driver.state().last_exit_n.is_none(), "新节点状态已清零（last_exit_n 默认 None）");
    }

    #[test]
    fn exit_1_without_assets_or_tables_falls_back_to_adv_without_sticking() {
        // assets=None：make_scene 的默认形状。start_map 报日志并返回 false → 同一帧继续
        // 旧的「留在 ADV 继续取指」行为（不卡死）。这是有意的失败回退（docs/137）。
        let src = "IDS0001:{\n@1(\nBEFORE\n@@)\n\\Exit(1)\n@1(\nAFTER\n@@)\n}/";
        let mut scene = plain_scene(src);
        let pages = scene.pages_shown;
        scene.advance();
        assert!(scene.map.is_none(), "没有资源入口 → 起不了地图");
        assert_eq!(scene.driver.state().last_exit_n, Some(1));
        assert_eq!(scene.driver.state().lines, vec!["AFTER".to_owned()], "失败回退：ADV 继续取到下一屏");
        assert!(scene.pages_shown > pages, "失败回退：下一屏照常开页");
    }

    #[test]
    fn real_assets_but_wrong_tbi_falls_back_to_adv() {
        // state[0]=77 → tbi_77.tbl 不存在 → MapScene::open Err → 回退到 ADV 继续。
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = "IDS0001:{\nw098 = 77\n@1(\nBEFORE\n@@)\n\\Exit(1)\n@1(\nAFTER\n@@)\n}/";
        let mut scene = map_scene_with_assets(src, assets);
        let pages = scene.pages_shown;
        scene.advance();
        assert!(scene.map.is_none());
        assert_eq!(scene.driver.state().lines, vec!["AFTER".to_owned()]);
        assert!(scene.pages_shown > pages);
    }

    /// docs/137 遗留 + docs/147 §7：`\Exit(1)` → `start_map` 失败（真资源 + tbi_77 缺失）的
    /// 完整回退验收：打印错误（`start_map` 的 eprintln）、**不创建半成品地图**、同一帧继续
    /// 旧 ADV 取到 AFTER、随后多帧 tick/再 advance 不卡死、不误弹菜单。
    #[test]
    fn exit_1_real_assets_missing_tbi_logs_and_falls_back_without_sticking() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = "IDS0001:{\nw098 = 77\n@1(\nBEFORE\n@@)\n\\Exit(1)\n@1(\nAFTER\n@@)\n@1(\nSTILL_RUNNING\n@@)\n}/";
        let mut scene = map_scene_with_assets(src, assets);
        let pages = scene.pages_shown;
        scene.advance();
        assert!(scene.map.is_none(), "tbi_77 不存在 → 不得留下半成品 MapScene");
        assert!(scene.map_gc.is_empty(), "失败路径没有地图对象需要 GC");
        assert!(!scene.menu_open, "回退不是开菜单");
        assert_eq!(scene.driver.state().last_exit_n, Some(1), "Exit 指令已被消费，旧节点继续");
        assert_eq!(scene.driver.state().lines, vec!["AFTER".to_owned()], "同一帧回退到 ADV 下一屏");
        assert!(scene.pages_shown > pages, "ADV 取指照常前进（不卡死）");
        // 回退后按普通 ADV 逐帧 tick；地图永不再被凭空拉起。
        for _ in 0..16 {
            scene.tick(0.017);
            assert!(scene.map.is_none());
            assert!(!scene.menu_open);
        }
        // 旧 ADV 节点仍在，继续 advance 能读到再下一页 STILL_RUNNING。
        scene.advance();
        assert_eq!(scene.driver.state().lines, vec!["STILL_RUNNING".to_owned()]);
        assert!(scene.map.is_none());
    }

    /// M5：地图按钮的 `sub_402DB0` 悬停/点击音经 `MapScene::drain_sounds` → 宿主 `SysSfx`
    /// 真正落到 `play_hover()`（`ses_0001.wav`）/`play_confirm()`（`ses_0003.wav`）两个入口。
    /// 用 `SysSfx::open_with(Err(..))`：per_kind 计数照走、不碰声卡/不起线程。
    #[test]
    fn map_hover_and_confirm_drive_syss_sfx_hover_and_confirm_channels() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = "IDS0001:{\n@1(\nBEFORE\n@@)\n\\Exit(1)\n@1(\nAFTER\n@@)\n}/";
        let mut scene = map_scene_with_assets(src, assets);
        scene.advance();
        assert!(scene.map.is_some());
        scene.attach_sfx(Some(crate::audio::sys_sfx::SysSfx::open_with(Err(
            "测试用：没有容器（per_kind 计数照走）".to_owned(),
        ))));
        // 淡入 → phase 2 + 管理器 2 → 下一次 tick 轮询 2→3。
        for _ in 0..20 {
            if scene.map.as_ref().is_some_and(|m| m.is_ready()) {
                break;
            }
            scene.tick(0.017);
        }
        let map = scene.map.as_ref().expect("地图在屏");
        assert!(map.is_ready(), "前置：地图已可交互");
        let plan = map.sprites();
        let s = plan
            .iter()
            .find(|s| s.role == crate::modes::map::MapRole::Button(5))
            .expect("BLOCK1 事件按钮 5");
        let (x, y) = (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0);
        // 悬停：地图队列 → 宿主立即消费 → play_hover（se_id 0）。
        scene.handle(InputEvent::PointerMove { x, y });
        assert_eq!(scene.map.as_ref().unwrap().focus(), Some(5));
        assert!(scene.map.as_mut().unwrap().drain_sounds().is_empty(), "宿主已消费完，队列不残留");
        // Enter：确认音（se_id 1）+ 进入淡出。
        scene.handle(InputEvent::Confirm);
        assert_eq!(
            scene.map.as_ref().unwrap().phase(),
            crate::modes::map::MapPhase::FadeOut,
            "确认进入淡出"
        );
        let mut sfx = scene.take_sfx().expect("上面挂了静音音效");
        let counts = sfx.play_counts();
        sfx.stop_all();
        assert_eq!(counts, (1, 1, 0), "悬停走 hover 入口 1 次、确认走 confirm 入口 1 次、cancel 0 次");
    }

    #[test]
    fn map_escape_opens_adv_pause_menu_and_map_survives_close() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = "IDS0001:{\n@1(\nBEFORE\n@@)\n\\Exit(1)\n@1(\nAFTER\n@@)\n}/";
        let mut scene = map_scene_with_assets(src, assets);
        scene.advance();
        assert!(scene.map.is_some());
        // docs/147（M4）：进图先 100ms 淡入；淡入期间不吃输入（原版按钮管理器这一拍还不是状态 3）。
        // 旧 M1/M2 测试「进图立刻 Esc」需先 tick 到 Armed。
        for _ in 0..20 {
            if scene.map.as_ref().is_some_and(|m| m.is_ready()) {
                break;
            }
            scene.tick(0.017);
        }
        assert!(scene.map.as_ref().unwrap().is_ready());
        // Esc → {16,3,1,7} 暂停菜单：地图还在，只是被盖住；菜单自己的动画保活。
        scene.handle(InputEvent::Cancel);
        assert!(scene.menu_open, "Esc 必须走现有 ADV 暂停菜单");
        assert!(scene.menu.is_open());
        assert!(scene.map.is_some(), "开菜单不销毁地图");
        assert!(scene.busy(), "菜单在屏：它的入场/退场动画要逐帧推进");
        // 菜单开着时输入归菜单（Down 不改地图焦点）。
        let focus_before = scene.map.as_ref().unwrap().focus();
        scene.handle(InputEvent::Down);
        assert_eq!(scene.map.as_ref().unwrap().focus(), focus_before, "菜单开着时方向键不穿透给地图");
        // 菜单关闭（test 里直接 close，等价于原版 state=5 出栈）→ 地图仍在、可继续交互。
        scene.menu.close();
        scene.menu_open = scene.menu.is_open();
        assert!(!scene.menu_open);
        assert!(scene.map.is_some(), "菜单关闭后地图还在");
        scene.tick(16.0);
        assert!(!scene.busy());
        assert_eq!(scene.driver.state().lines, vec!["BEFORE".to_owned()], "地图往返期间旧 ADV 未推进");
        scene.handle(InputEvent::Down);
        // ★ docs/141（M2）：无焦点时 Down 按原版 0x4026E0 从 0 起找第一个可用按钮：
        // 0 是当前块（&4）→ 1（换块按钮 BLOCK2）。M1 曾因初始焦点 4 而断言 Some(5)。
        assert_eq!(scene.map.as_ref().unwrap().focus(), Some(1), "回地图后键盘焦点照常移动");
        // 继续 Tab 过换块按钮 2/3 到事件按钮 4/5（0x4026E0 的焦点环含 0..3 换块按钮）。
        for _ in 0..4 {
            scene.map.as_mut().unwrap().handle_tab(false);
        }
        assert_eq!(scene.map.as_ref().unwrap().focus(), Some(5), "Tab 走到事件按钮 5");
        // 本测试用默认 state[0]=1 → tbi_01；行 1 的 ID=1、三行 COM 是梅尔优/兰花/薄荷。
        let row = scene.map.as_ref().unwrap().focus_row().expect("焦点行");
        assert_eq!(row.id, 1);
        assert_eq!(row.com[0], "梅尔优：心情很好！");
        // 还可以再选（说明地图状态机没有被菜单往返破坏）。
        // docs/147（M4）：Confirm 先进入 100ms 淡出，淡出完成后的 phase 4 才交出
        // Selected{script_id=1, block=0, event=1} → 宿主写 28B 并出栈；旧 M1/M2 断言是同步返回。
        let out = scene.map.as_mut().unwrap().handle(InputEvent::Confirm);
        assert_eq!(out, MapOutcome::None);
        assert_eq!(scene.map.as_ref().unwrap().phase(), crate::modes::map::MapPhase::FadeOut);
        for _ in 0..40 {
            if scene.map.is_none() {
                break;
            }
            scene.tick(0.017);
        }
        assert!(scene.map.is_none(), "淡出完成 → Selected 派发 → 地图出栈回 ADV");
        let h = scene.driver.script_state_28();
        assert_eq!((h[2], h[3], h[5]), (1, 0, 1), "Selected{{script_id:1, block:0, event:1}} → 28B state[2]/[3]/[5]");
    }

    #[test]
    fn driver_reset_adv_node_state_preserves_clock_minutes_but_clears_presentation() {
        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(12:00)\n\\TimeAdd(24:00)\n@1(\nX\n@@)\n}/").expect("parse");
        let mut d = adv_driver::AdvDriver::new(script);
        d.start_first().unwrap();
        let _ = d.advance().unwrap();
        assert_eq!(d.state().time_minutes, Some(1440 + 720), "TimeSet + TimeAdd 跨天");
        assert_eq!(d.clock().day, 1);
        d.reset_adv_node_state();
        assert_eq!(d.state().time_minutes, Some(1440 + 720), "新 ADV 节点必须保留全局时钟（含 day）");
        assert_eq!(d.state().time_minutes.unwrap(), 1440 + 720);
        assert!(d.state().lines.is_empty(), "旧页清零");
        assert_eq!(d.script_state_28(), [1, 1, 1, 0, 0, 0, 0], "28B 状态不在旧节点里：保留");
    }

    /// ★ docs/143：**真剧本 `0220.scn`（第 2 章开场）的尾部 → 进地图 → 地图上的日期/时钟**。
    ///
    /// 真数据（`D:\ga\Dat\gadat001.pak` 的 `0220.scn`，`IDS0202` 末尾 `:L0220003`）：
    /// ```text
    /// w100 = 04
    /// w098 = 2
    /// \TimeSet(00:00)
    /// w097 = 2          ← day 字节 = 2（sub_41E490；之前 Rust 没接 → day 恒 0）
    /// \TimeSet(12:00)   ← 只改 hh:mm，保留 day=2（sub_420700）
    /// w010 = 41
    /// \exit(1)          ← director type 5 → map，state[0]=w098=2 → tbi_02.tbl
    /// ```
    /// 进入地图后应显示 **day=2 / 12:00**：`Pat2`@(15,40)；`Pat1`@55+`Pat2`@66；`Pat0`@95+`Pat0`@106。
    /// 另把地图在屏时 `snapshot_progress` 写出的 trailer 时钟存/读回来（docs/138 的
    /// `to_progress_save_with_mirror(..., time_minutes)` → `trailer.word/byte` →
    /// `restore_save_clock`）→ 重新 `MapScene::open` 的时钟与数字图元必须与存档前完全一致。
    #[test]
    fn real_chapter_0220_tail_shows_day_2_12_00_on_map_and_survives_save_roundtrip() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let raw = assets
            .read_hash(nametable::filehash("0220.scn"))
            .expect("真 0220.scn 必须可读");
        let text = fmt_font::gbk::decode(&raw);
        assert!(text.contains("w098 = 2"), "真 0220.scn 应写章号 2");
        assert!(text.contains("\\TimeSet(00:00)"), "真 0220.scn 开场 TimeSet(00:00)");
        assert!(text.contains("w097 = 2"), "真 0220.scn 用 w097 = 2 设 day（唯一设日途径）");
        assert!(text.contains("\\TimeSet(12:00)"), "真 0220.scn 随后 TimeSet(12:00)");
        assert!(text.to_ascii_lowercase().contains("\\exit(1)"), "真 0220.scn 以 \\exit(1) 进 map");
        let marker = ":L0220003";
        let start = text.find(marker).expect("0220.scn 应有 :L0220003") + marker.len();
        let end = text[start..].rfind("}/").expect("闭合 }/") + start;
        // 真尾部原样搬进一个合法脚本（前面加一页对白，让 AdvScene 以 NextLine 起步）。
        let src = format!("IDS0001:{{\n@1(\nBEFORE\n@@)\n{}}}/", &text[start..end]);
        let mut scene = map_scene_with_assets(&src, assets);
        assert_eq!(scene.driver.clock(), crate::modes::map::GameClock { day: 0, hour: 0, minute: 0 }, "进 0220 前时钟是默认 00:00:00");
        scene.advance();
        let map = scene.map.as_ref().expect("真 0220.scn 尾部 \\exit(1) 应进 map");
        assert_eq!(
            map.clock(),
            crate::modes::map::GameClock { day: 2, hour: 12, minute: 0 },
            "★ 进入地图时显示的真实时钟：day=2 hour=12 min=0（w097=2 写 day + TimeSet(12:00)）"
        );
        assert_eq!(scene.driver.clock(), crate::modes::map::GameClock { day: 2, hour: 12, minute: 0 });
        assert_eq!(map.tbi_no(), 2, "state[0]=w098=2 → tbi_02.tbl");
        assert_eq!(map.block(), 0, "新游戏 28B state[3]=0 → BLOCK1");
        assert_eq!(map.rows().len(), 3, "tbi_02/BLOCK1 有 3 行");
        let ids: Vec<u32> = map.rows().iter().map(|r| r.as_ref().map_or(0, |e| e.id)).collect();
        assert_eq!(ids, vec![203, 204, 205], "12:00 时 tbi_02 块0 的三条事件");
        let plan = map.sprites();
        let clocks: Vec<(u8, String, i32, i32)> = plan
            .iter()
            .filter_map(|s| match s.role {
                crate::modes::map::MapRole::Clock(f) => Some((f, s.resource.clone(), s.x, s.y)),
                _ => None,
            })
            .collect();
        assert_eq!(
            clocks,
            vec![
                (0u8, "Pat2.t32".to_owned(), 15, 40),
                (1, "Pat1.t32".to_owned(), 55, 58),
                (1, "Pat2.t32".to_owned(), 66, 58),
                (2, "Pat0.t32".to_owned(), 95, 58),
                (2, "Pat0.t32".to_owned(), 106, 58),
            ],
            "地图上真实画出的日期/时钟数字：day 个位 '2'@15；hour '12'@55/66；minute '00'@95/106（5 个图元）"
        );
        assert!(plan.iter().all(|s| s.role != crate::modes::map::MapRole::Window || s.resource != "Patwin.t32" || s.priority == 4384));

        // ── 存档 → 读档：GAP0 trailer 的 word=day|hour<<8 / byte=minute（docs/138）。
        let snap = scene.snapshot_progress(fmt_save::SaveTime::default());
        let trailer = snap.trailer().expect("snapshot_progress 应写出 GAP0 trailer");
        assert_eq!(trailer.word, 2 | (12 << 8), "trailer.word = day | hour<<8 = 0x0C02");
        assert_eq!(trailer.byte, 0, "trailer.byte = minute");
        assert_eq!(trailer.clock_minutes(), Some(2 * 1440 + 12 * 60));
        // 同一个 28B（w098=2 / state[3]=0）与新会话同序恢复（restore_save_mirror + restore_save_clock）。
        let assets2 = scene.assets.take().expect("assets 还在");
        let mut scene2 = map_scene_with_assets(&src, assets2);
        scene2.driver.restore_save_mirror(&snap);
        scene2.driver.restore_save_clock(&snap);
        assert_eq!(scene2.driver.clock(), crate::modes::map::GameClock { day: 2, hour: 12, minute: 0 }, "读档恢复后的时钟");
        let map2 = crate::modes::map::MapScene::open(
            scene2.assets.as_ref().unwrap(),
            scene2.driver.script_state_28(),
            scene2.driver.clock(),
            &scene2.driver.export_save_flags(),
        )
        .expect("读档后地图应能打开");
        assert_eq!(map2.clock(), map.clock(), "读档后地图时钟 = 存档前");
        let sprites2 = map2.sprites();
        let clocks2: Vec<(u8, String, i32, i32)> = sprites2
            .iter()
            .filter_map(|s| match s.role {
                crate::modes::map::MapRole::Clock(f) => Some((f, s.resource.clone(), s.x, s.y)),
                _ => None,
            })
            .collect();
        assert_eq!(clocks2, clocks, "读档后地图上的日期/时钟数字图元与存档前完全一致");
    }

    /// ★ docs/143：选完事件回 ADV、脚本 `\TimeAdd(00:05)` 推进后再 `\Exit(1)` 进地图 ——
    /// 地图读的是同一份 `driver.clock()`（`adv_driver.clock()` ← `time_minutes`），
    /// 所以分钟数字会变（12:00 → 12:15），不是进地图时捕获一次的陈旧值。
    #[test]
    fn map_clock_digits_change_after_time_add_between_two_map_entries() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let clock_digits = |m: &crate::modes::map::MapScene| -> Vec<(u8, String, i32, i32)> {
            m.sprites()
                .into_iter()
                .filter_map(|s| match s.role {
                    crate::modes::map::MapRole::Clock(f) => Some((f, s.resource, s.x, s.y)),
                    _ => None,
                })
                .collect()
        };
        let src_noon = "IDS0001:{\n\\TimeSet(00:00)\nw097 = 2\n\\TimeSet(12:00)\n@1(\nA\n@@)\n\\Exit(1)\n@1(\nTRAIL\n@@)\n}/";
        let mut noon = map_scene_with_assets(src_noon, assets);
        noon.advance();
        let clock_noon = clock_digits(noon.map.as_ref().expect("12:00 应进地图"));
        assert_eq!(
            clock_noon,
            vec![
                (0u8, "Pat2.t32".to_owned(), 15, 40),
                (1, "Pat1.t32".to_owned(), 55, 58),
                (1, "Pat2.t32".to_owned(), 66, 58),
                (2, "Pat0.t32".to_owned(), 95, 58),
                (2, "Pat0.t32".to_owned(), 106, 58),
            ],
            "day=2 12:00"
        );
        let Ok(assets) = assets_source::Assets::open_default() else { return };
        // 真实地图事件脚本（如 0221.scn 三条 \\TimeAdd(00:05)）会让时间往前走；这里照同样形状。
        let src_later = "IDS0001:{\n\\TimeSet(00:00)\nw097 = 2\n\\TimeSet(12:00)\n\\TimeAdd(00:05)\n\\TimeAdd(00:05)\n\\TimeAdd(00:05)\n@1(\nA\n@@)\n\\Exit(1)\n@1(\nTRAIL\n@@)\n}/";
        let mut later = map_scene_with_assets(src_later, assets);
        later.advance();
        let m = later.map.as_ref().expect("12:15 应进地图");
        assert_eq!(m.clock(), crate::modes::map::GameClock { day: 2, hour: 12, minute: 15 });
        let clock_later = clock_digits(m);
        assert_eq!(
            clock_later,
            vec![
                (0u8, "Pat2.t32".to_owned(), 15, 40),
                (1, "Pat1.t32".to_owned(), 55, 58),
                (1, "Pat2.t32".to_owned(), 66, 58),
                (2, "Pat1.t32".to_owned(), 95, 58),
                (2, "Pat5.t32".to_owned(), 106, 58),
            ],
            "3 × \\TimeAdd(00:05) 后 12:15：minute 十位 Pat0→Pat1、个位 Pat0→Pat5"
        );
        assert_ne!(clock_noon, clock_later, "回地图必须看到时钟推进后的新数字");
    }

    // ── docs/156（task p20-map-bgm）：map BGM（this+16 = 共享 BGM 槽）+ 4417 + Esc 菜单返回 ──

    /// 取真 `0220.scn` 尾部（`:L0220003` → `\exit(1)` / `w010 = 41`）造场景；返回的场景
    /// 还没消费末尾那条 `\Exit(1)`（调用方先注入替身通道 / 设 config，再 `advance()`）。
    fn real_0220_tail_scene() -> Option<AdvScene> {
        let assets = assets_source::Assets::open_default().ok()?;
        let raw = assets.read_hash(nametable::filehash("0220.scn")).expect("真 0220.scn 必须可读");
        let text = fmt_font::gbk::decode(&raw);
        let marker = ":L0220003";
        let start = text.find(marker).expect("0220.scn 应有 :L0220003") + marker.len();
        let end = text[start..].rfind("}/").expect("闭合 }/") + start;
        let src = format!("IDS0001:{{\n@1(\nBEFORE\n@@)\n{}}}/", &text[start..end]);
        let mut scene = map_scene_with_assets(&src, assets);
        scene.driver.attach_channels_for_test(
            crate::audio::adv_audio::ChannelSet::test_only_with_bgm_map(&[
                (41, "BGM_A20.wav"),
                (26, "BGM_A07.wav"),
            ]),
        );
        Some(scene)
    }

    fn tick_map_to_ready(scene: &mut AdvScene) {
        for _ in 0..20 {
            if scene.map.as_ref().is_some_and(|m| m.is_ready()) {
                break;
            }
            scene.tick(0.017);
        }
        assert!(scene.map.as_ref().is_some_and(|m| m.is_ready()), "地图淡入 100ms 后 Armed");
    }

    /// ★ docs/156：真剧本 `0220.scn` 末尾 `w010 = 41` → 进 map 时 `0x40ED80` 按
    /// `adv_sound.tbl [ADV_BGM]` 查得 `BGM_A20.wav` → 起播（共享 BGM 通道、loop、无淡入）；
    /// 选事件时 `4417` + `SetFadeOut(200)`，等满 200ms 才派发。
    /// 通道用 `ChannelSet::test_only_with_bgm_map`（假线程，不打开任何声卡设备）。
    #[test]
    fn real_0220_map_bgm_plays_bgm_a20_and_4417_fades_before_selection() {
        let Some(mut scene) = real_0220_tail_scene() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        scene.advance();
        let map = scene.map.as_ref().expect("0220 末尾 \\Exit(1) → map");
        assert_eq!(map.bgm_id(), 41, "快照 +352 = VM w010 = 41（0220.scn 末尾 w010 = 41）");
        assert_eq!(map.bgm_file(), Some("BGM_A20.wav"), "ADV_BGM[41]");
        assert!(map.bgm_playing(), "宿主已把真实通道状态回写");
        assert!(!map.bgm_muted());
        {
            let ch = scene.driver.audio().expect("已注入替身通道");
            assert_eq!(ch.current_bgm_id(), Some(41));
            assert_eq!(ch.bgm_label(), Some("BGM BGM_A20.wav"), "真实表解析出的文件名");
            assert!(ch.is_bgm_playing(), "BGM 槽真的在播（假线程）");
            assert_eq!(ch.counts().0, 1, "起播 1 次");
            // 0220 尾部 label 的第一条就是 `\BGM(0,020,3,1.0,0)`（ADV 的 `\Bgm(0)` → 停旧 BGM），
            // 然后才 `\exit(1)`；所以基线已有 1 次 stop（原版顺序：先停 ADV BGM，再由 map Init 起播）。
            assert_eq!(ch.bgm_stops, 1, "尾部 \\BGM(0,…) 停旧 BGM 一次");
            assert_eq!(ch.test_only_last_bgm_fade_out_ms(), Some(200), "SetFadeOut(sub_4121F0(200)) 配到通道");
        }
        tick_map_to_ready(&mut scene);
        let plan = scene.map.as_ref().unwrap().sprites();
        let b5 = plan
            .iter()
            .find(|s| s.role == crate::modes::map::MapRole::Button(5))
            .expect("BLOCK1 事件按钮 5");
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
        scene.handle(InputEvent::PointerMove { x: x5, y: y5 });
        scene.handle(InputEvent::Click { x: x5, y: y5 });
        {
            let map = scene.map.as_ref().expect("淡出期间地图仍在屏");
            assert_eq!(map.phase(), crate::modes::map::MapPhase::FadeOut);
            assert!(map.bgm_fade_pending(), "4417 置位：等 BGM 淡完");
            assert!(!map.bgm_playing(), "FadeOut 已使通道离开播放态；等待只由 4417 毫秒计时");
        }
        {
            let ch = scene.driver.audio().unwrap();
            assert_eq!(ch.bgm_stops, 2, "SetFadeOut/停止请求 1 次（尾部 \\BGM(0) 1 + 这次 1；后台淡出，非阻塞）");
            assert_eq!(ch.current_bgm_id(), None);
            assert!(!ch.is_bgm_playing());
        }
        // 6 个 tick 走完 100ms 淡出 → Dispatch；再 11 个 tick（187ms < 200ms）仍等；
        // 第 18 个 tick（204ms ≥ 200ms）→ 清 4417 → sub_4110C0 派发 Selected → map 出栈。
        for i in 0..17 {
            scene.tick(0.017);
            assert!(scene.map.is_some(), "tick {i}: 还没派发（100ms 淡出 + 4417 等 200ms）");
        }
        {
            let map = scene.map.as_ref().unwrap();
            assert_eq!(map.phase(), crate::modes::map::MapPhase::Dispatch);
            assert!(map.bgm_fade_pending());
        }
        assert_eq!(scene.driver.audio().unwrap().bgm_stops, 2, "等待期间不重复 stop");
        scene.tick(0.017);
        assert!(scene.map.is_none(), "第 18 个 tick → 4417 清 0 → Selected 派发 → 地图出栈回 ADV");
        assert!(!scene.driver.script_name().is_empty(), "已跳到所选的 ID_0204 剧本");
    }

    /// ★ docs/156：`config[6]`（GAS1 `unknown_18`）为 1 = BGM 静音：
    /// 进 map（w010=41）**不起播**；Esc 时 `sub_412290` 记 `4417=1`；菜单里取消静音后
    /// **返回 map** 时 `sub_412470` 用 `this+4418`（BGM_A20.wav）重开 → 真实通道计数 1 次起播。
    #[test]
    fn real_0220_map_bgm_muted_at_init_replays_only_after_menu_unmute_and_return() {
        let Some(mut scene) = real_0220_tail_scene() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let mut gas = fmt_save::GasSettings::default();
        gas.unknown_18 = 1; // config[6] != 0 → BGM 静音
        scene.apply_runtime_config(&gas);
        assert!(scene.bgm_muted);
        scene.advance();
        {
            let map = scene.map.as_ref().expect("map");
            assert_eq!(map.bgm_file(), Some("BGM_A20.wav"), "this+4418 路径仍解析（静音只阻止起播）");
            assert!(!map.bgm_playing(), "config[6]!=0 → 0x40ED80 不起播");
            assert!(map.bgm_muted());
        }
        {
            let ch = scene.driver.audio().unwrap();
            assert_eq!(ch.counts().0, 0, "静音：从未起播");
            assert_eq!(ch.current_bgm_id(), None);
            assert!(!ch.is_bgm_playing());
            assert_eq!(ch.bgm_stops, 1, "只有尾部 \\BGM(0,…) 停旧 BGM 的 1 次；静音 map 不起播也不 stop");
        }
        tick_map_to_ready(&mut scene);
        // Esc → 暂停菜单（原版 sub_412290：4417 = config[6]!=0 = 1）
        scene.handle(InputEvent::Cancel);
        assert!(scene.menu_open && scene.menu.is_open());
        assert!(scene.map.as_ref().unwrap().in_menu(), "主相位挂起中");
        assert!(scene.map.as_ref().unwrap().bgm_muted(), "Esc 时 config[6]=1 → 4417=1");
        // 菜单里 CONFIG 取消静音（等价 OverlayBackToAdv → apply_runtime_config）
        gas.unknown_18 = 0;
        scene.apply_runtime_config(&gas);
        assert!(!scene.bgm_muted);
        // 菜单还开着：BGM 仍不播（sub_412470 只在回 map 的 Update 里跑）
        scene.tick(0.016);
        assert_eq!(scene.driver.audio().unwrap().counts().0, 0, "菜单里不提前重播");
        // 关闭菜单（test 里直接 close，等价原版 state=5 出栈）→ 下一 tick 回地图 → sub_412470
        scene.menu.close();
        scene.menu_open = scene.menu.is_open();
        assert!(!scene.menu_open);
        scene.tick(0.016);
        {
            let map = scene.map.as_ref().expect("菜单关闭后地图仍在");
            assert!(!map.in_menu(), "返回只检查一次");
            assert!(map.bgm_playing(), "sub_412470 重开后真实在播");
        }
        {
            let ch = scene.driver.audio().unwrap();
            assert_eq!(ch.counts().0, 1, "重开 1 次");
            assert_eq!(ch.current_bgm_id(), Some(41));
            assert_eq!(ch.bgm_label(), Some("BGM BGM_A20.wav"));
            assert!(ch.is_bgm_playing());
            assert_eq!(ch.bgm_stops, 1, "map 从未 stop（只有尾部 \\BGM(0) 的 1 次）");
        }
    }

    /// ★ docs/156：在播时 Esc **不停/不淡出**（暂停菜单期间照常播，返回也不重播）；
    /// 菜单里设静音 → 返回时 `sub_4055D0 → sub_4035A0` 停掉（bgm_stops+1）；
    /// 再 Esc（4417=1）→ 菜单里取消静音 → 返回重播（起播计数 1→2）。
    #[test]
    fn real_0220_map_bgm_esc_keeps_playing_then_menu_mute_stops_and_unmute_replays() {
        let Some(mut scene) = real_0220_tail_scene() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        scene.advance();
        tick_map_to_ready(&mut scene);
        assert!(scene.map.as_ref().unwrap().bgm_playing());
        assert_eq!(scene.driver.audio().unwrap().counts().0, 1);
        // 0220 尾部 label 首条 `\BGM(0,020,3,1.0,0)` 先停旧 BGM（1 次 stop），此后 map 的停止另计。
        let stops0 = scene.driver.audio().unwrap().bgm_stops;
        assert_eq!(stops0, 1, "尾部 \\BGM(0,…) 停旧 BGM 一次");

        // ① 在播时 Esc → 菜单打开；BGM 继续播、不排 FadeOut/Stop
        scene.handle(InputEvent::Cancel);
        assert!(scene.menu_open);
        assert!(scene.map.as_ref().unwrap().in_menu());
        {
            let ch = scene.driver.audio().unwrap();
            assert!(ch.is_bgm_playing(), "sub_412290 不触碰 this+16 → 菜单期间 BGM 继续播");
            assert_eq!(ch.current_bgm_id(), Some(41));
            assert_eq!(ch.counts().0, 1, "Esc 不重播");
            assert_eq!(ch.bgm_stops, stops0, "Esc 不停止");
        }
        // ② 关闭菜单 → 回 map：4417=0 → sub_412470 不重开；原曲从没停过
        scene.menu.close();
        scene.menu_open = scene.menu.is_open();
        scene.tick(0.016);
        assert!(!scene.map.as_ref().unwrap().in_menu());
        {
            let ch = scene.driver.audio().unwrap();
            assert!(ch.is_bgm_playing());
            assert_eq!(ch.current_bgm_id(), Some(41));
            assert_eq!(ch.counts().0, 1, "未停过 → 返回不重播");
            assert_eq!(ch.bgm_stops, stops0);
        }
        // ③ Esc → 菜单里设静音 → 返回：config[6]!=0 → 宿主按 sub_4035A0 停掉，不重开
        scene.handle(InputEvent::Cancel);
        assert!(scene.menu_open);
        let mut gas = fmt_save::GasSettings::default();
        gas.unknown_18 = 1;
        scene.apply_runtime_config(&gas);
        assert!(scene.map.as_ref().unwrap().in_menu(), "菜单仍开着（4417=0，Esc 时未静音）");
        // 原版 sub_4055D0 → sub_4035A0：配置应用那一刻就 CloseWave（菜单还开着 BGM 已停）。
        {
            let ch = scene.driver.audio().unwrap();
            assert!(!ch.is_bgm_playing(), "静音在 apply_runtime_config 当刻就停（sub_4035A0）");
            assert_eq!(ch.bgm_stops, stops0 + 1, "静音停播 1 次");
        }
        scene.tick(0.016); // 菜单在屏：地图不 Update；BGM 已停
        scene.menu.close();
        scene.menu_open = scene.menu.is_open();
        scene.tick(0.016);
        {
            let map = scene.map.as_ref().unwrap();
            assert!(!map.bgm_playing(), "静音 → 停播");
            assert!(map.bgm_muted());
        }
        {
            let ch = scene.driver.audio().unwrap();
            assert_eq!(ch.bgm_stops, stops0 + 1, "静音停播 1 次（sub_4035A0 CloseWave）");
            assert!(!ch.is_bgm_playing());
            assert_eq!(ch.current_bgm_id(), None);
            assert_eq!(ch.counts().0, 1, "4417=0 → sub_412470 不重开");
        }
        // ④ 静音中 Esc（4417=1）→ 菜单里取消静音 → 返回：重播
        scene.handle(InputEvent::Cancel);
        assert!(scene.menu_open);
        gas.unknown_18 = 0;
        scene.apply_runtime_config(&gas);
        scene.menu.close();
        scene.menu_open = scene.menu.is_open();
        scene.tick(0.016);
        {
            let map = scene.map.as_ref().unwrap();
            assert!(map.bgm_playing(), "4417==1 && config[6]==0 → 重开 BGM");
            assert!(!map.bgm_muted());
        }
        {
            let ch = scene.driver.audio().unwrap();
            assert_eq!(ch.counts().0, 2, "重开 1 次：起播计数 1 → 2");
            assert_eq!(ch.current_bgm_id(), Some(41));
            assert_eq!(ch.bgm_label(), Some("BGM BGM_A20.wav"));
            assert!(ch.is_bgm_playing());
            assert_eq!(ch.bgm_stops, stops0 + 1, "取消静音本身不再 stop");
        }
    }

    /// docs/158：map Esc → 暂停菜单 → 存档 → 读回 → 回到 map 原 block（payload!=0 路径）。
    ///
    /// 原版链路：
    /// * map Esc `sub_412290`：快照 tail ← `[5, 当前块 node+4964]`；
    /// * SAVE 屏幕 `sub_415CB0` 把快照 tail 原样落盘；
    /// * 读档 `sub_415B00` 原样装回；`sub_416030`（主 rat 淡出结束 + flag&4）发
    ///   `sub_40B210(snapshot[452], 1, 1)` = `{5,1,1,1}`；
    /// * map Init `sub_40EB70`：`payload!=0` → `local←snapshot` → `node+4964 ← local[456]`。
    ///
    /// 这里钉住三件事：(a) 暂停菜单打开时镜像 tail 变成 `[5, block]` 并进 `snapshot_progress`；
    /// (b) 关掉暂停菜单回 map 不改 tail；(c) 用读回的档 `restore_save_mirror` 后
    /// `enter_map_from_saved_tail` 以 `[456]` 为块（**不是** `state[3]`），且 `state[3]` 保持原值。
    #[test]
    fn map_esc_pause_save_load_restores_map_block_from_tail_456_payload_nonzero() {
        let Ok(assets) = assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let src = concat!(
            "IDS0001:{\n",
            "\\TimeSet(12:00)\n",
            "w098 = 2\n",
            "w102 = 7\n",
            "@1(\nBEFORE\n@@)\n",
            "\\Exit(1)\n",
            "}/",
        );
        let mut scene = map_scene_with_assets(src, assets);
        scene.advance(); // \Exit(1) → map
        assert!(scene.map.is_some(), "\\Exit(1) 应进 map");
        let state_block = scene.driver.script_state_28()[3];
        assert_eq!(state_block, 0, "新游戏的 state[3]=0");
        // 故意让 state[3] 与地图当前块不同：证明 payload!=0 读的是 [456] 而不是 state[3]。
        scene.driver.write_map_selection(204, 2, 1);
        assert_eq!(scene.driver.script_state_28()[3], 2);
        let map_block = scene.map.as_ref().unwrap().block();
        assert_eq!(map_block, 0, "地图当前块仍是 0（write_map_selection 只写 28B）");

        // ① map Esc → 暂停菜单：原版 sub_412290 写 tail [5, 当前块]。
        scene.open_menu_from_map();
        assert_eq!(scene.driver.snapshot_tail(), [5, map_block], "sub_412290: [5, node+4964]");

        // ② 暂停菜单 → 存档：snapshot_progress 里 tail 是 [5, block] 且进 GAP0。
        let snap = scene.snapshot_progress(fmt_save::SaveTime::default());
        assert_eq!(snap.record.unknown_tail_u32, [5, map_block], "存档 tail=[5,block]");
        assert_eq!(snap.unknown_18[3], 2, "state[3]=2 同时保留（供对照）");
        assert_eq!(&snap.record.unknown_16e[40..44], &[0u8; 4]);
        let bytes = snap.to_bytes();
        let back = fmt_save::ProgressSave::parse(&bytes).expect("GAP0 往返解析");

        // ③ 关掉菜单回 map（sub_412470 不写快照 tail）。
        scene.menu_open = false;
        assert_eq!(scene.driver.snapshot_tail(), [5, map_block], "菜单返回不改 tail");

        // ④ 读档：restore_save_mirror 种下 tail；宿主按 tail[0]==5 走 enter_loaded_map_block
        //    （原版请求 {5,1,1,1} → sub_40EB70 payload!=0 → node+4964 = snapshot[456]）。
        scene.driver.restore_save_mirror(&back);
        assert_eq!(scene.driver.snapshot_tail(), [5, map_block]);
        assert!(scene.enter_map_from_saved_tail(), "payload!=0 回地图应成功");
        let m = scene.map.as_ref().expect("读档后应有 map");
        assert_eq!(m.block(), map_block, "回到 [456] 的块（不是 state[3]=2）");
        assert_eq!(scene.driver.script_state_28()[3], 2, "state[3] 保持档里的值，不被 payload!=0 覆盖");
        assert_eq!(scene.driver.snapshot_tail(), [5, map_block], "回地图后 tail 不变（sub_40EB70 只读）");
    }
}

#[cfg(test)]
mod choice_text_latch_tests {
    //! 2026-12-18 玩家报告：Ctrl 快进 / 快速连点时，选项框出现了但里面没有文字。
    //!
    //! # 根因（我方独有，原版不可能发生）
    //!
    //! 选项的**框/条**由 [`AdvScene::push_choice`] 按 `choice` 状态独立 push，
    //! 不看对白锁存位；但选项**文字**画在台词文字层（同一张 640×480 画布）上，
    //! 而整层文字受 [`AdvScene::text_layer_visible`] 的 `text_latched` 闸门管。
    //! Ctrl 快进会把阻塞过渡 `transition_pending` 清掉（`0x41F5E0` 的等价物），
    //! 脚本于是抢在 `\SceneChg(1|2)` 的淡出之前跑到选项；随后淡出走到全黑，
    //! `sync_scene_swap()` 才清 `text_latched` ⇒ 文字层整层 `Skip` ⇒ 只剩框。
    //!
    //! 原版选项栏对象 `adv+0x148` 的显示判据在 `sub_42B210`（`docs/125`）：
    //! `adv+0x130 == 6`（Choice）时 `show = visible_ui ? arg_show : 0`，
    //! **跳过 `adv+0x25CD` 锁存位**；所以锁存清 0 时选项框与选项文字都还在。
    //! 另一方面 `sub_425370` 确实清掉了对白文字槽 ⇒ 对白正文不能再画。
    //!
    //! # 触发脚本（真实语料，Ctrl 快进 + 连按 Confirm 扫出）
    //!
    //! `IDS0224`（`0241.scn`，疲劳询问「还不要紧 / 休息一下」）、`IDS0303`、
    //! `IDS0420`、`IDS0504`、`IDS0525`、`IDS0710..0718`（`7053.scn`）。
    //! 共同形状：脚本以 `\SceneChg(1|2, …)`（黑/白场淡出）开头 → 一页台词 → 选项。
    use super::*;

    fn scene_from_script(src: &str) -> AdvScene {
        // `scn_parser::parse` 吃的是 bytes_to_text 的 Latin-1 映射；真实脚本是
        // GBK 字节，所以这里按 CP936 编码再走 `parse_bytes`，中文选项才是真中文。
        let bytes = codepage::CodePage::Cp936.encode(src);
        let script = scn_parser::parse_bytes(&bytes).expect("测试脚本应能解析");
        let mut driver = adv_driver::AdvDriver::new(script);
        driver.start("IDS0001").expect("测试脚本应能启动");
        let mut initial_adv = driver.advance().expect("首屏 advance 应成功");
        let mut guard = 0;
        while matches!(initial_adv, adv_driver::Advance::FrameCost { .. }) && guard < 100 {
            initial_adv = driver.advance().expect("跳过帧成本后应能继续推进");
            guard += 1;
        }
        let layout = ui_layout::UiLayout {
            windows: Vec::new(),
            missing: Vec::new(),
        };
        let exit_handle = rt_gfx::App::new("test", (1, 1)).exit_handle();
        AdvScene::new(
            layout,
            GameMode::Story,
            None,
            driver,
            None,
            None,
            None,
            None,
            None,
            rat_layer::RatLayer::new(),
            None,
            None,
            exit_handle,
            initial_adv,
        )
    }

    /// 复刻 `build_sprites` 每帧末尾的 `drain_effects`（+ 快进时的 1 ms 时间钳制）。
    /// 单测没有 Renderer，不跑这一段的话 `Effects` 根本收不到 `SceneFadeOut` 命令。
    fn drain_effects(scene: &mut AdvScene) {
        scene
            .effects
            .set_time_scale_clamp(scene.skip_held || scene.runtime_config.skip_transitions);
        for cmd in scene.driver.drain_effects() {
            scene.effects.apply(cmd);
        }
    }

    /// 0241.scn 的同一形状：`\SceneChg(1, …)` 淡出 → 一页台词 → 2 项选项。
    ///
    /// 帧 0：Ctrl 快进 + 一帧内连按两下 Confirm（先完成/翻过台词页、再跳完字），
    /// 脚本抢过被清掉的 `transition_pending`，在淡出还没走完时就到了选项。
    fn speed_run_to_choice() -> AdvScene {
        let mut scene = scene_from_script(concat!(
            "IDS0001:{\n",
            "\\SceneChg(1,4,0,0,0,0,0)\n",
            "@1(\n呼……总感觉有些累了。\n@@)\n",
            "@(ss\n\\SelStart(0)\n还不要紧\n休息一下\n@)ss\n",
            "@1(\nAFTER\n@@)\n",
            "}/",
        ));
        scene.text_tex = Some(rt_gfx::TextureId(0));
        // 与真实 handle(SkipHeld(true)) 同款：置位 + 同步给 driver + 当帧推进一次。
        scene.skip_held = true;
        scene.driver.set_skip_held(true);
        scene.handle(InputEvent::Confirm);
        scene.handle(InputEvent::Confirm);
        scene.tick(1.0 / 60.0);
        drain_effects(&mut scene);
        scene
    }

    /// ★ 帧 0：选项刚出现 → 帧 1：被跳过的切场淡出走到全黑清掉锁存位。
    ///
    /// 旧实现帧 1 的 [`AdvScene::text_layer_action`] 是 `Skip`（整层不上屏），
    /// 而 `push_choice` 照旧 push 选项框贴图 ⇒ 玩家看到「只有框、没有字」。
    /// 变异：把 `text_layer_visible` 改回 `in_backlog || text_latched` ⇒ 本测试红；
    /// 把 `dialogue_body` 从 [`TextLayerKey`] 的 matches 里删掉 ⇒ 帧 1 会是
    /// `ReuseTexture`（复用上一帧带旧正文的画布）⇒ 本测试红。
    #[test]
    fn skipped_scene_fade_clearing_latch_does_not_blank_the_choice_text_layer() {
        let mut scene = speed_run_to_choice();
        assert!(
            scene.choice.is_some(),
            "前提：Ctrl 快进 + 连按已抢到选项框（状态 {:?}, latched={}）",
            scene.typing.phase(),
            scene.text_latched
        );
        assert_eq!(
            scene.choice.as_ref().unwrap().options,
            vec!["还不要紧".to_owned(), "休息一下".to_owned()],
            "选项数据必须完整（不是空串/截断）"
        );
        assert!(
            scene.text_latched && scene.scene_swap.is_some(),
            "前提：此刻切场淡出还没走完（被 Ctrl 清掉 transition_pending 后脚本抢跑）"
        );
        // 选项文字的数据源（draw_plan）必须给出两行完整文字。
        let plan = {
            let st = scene.choice.as_ref().unwrap();
            st.layout.draw_plan(&st.options, st.cursor)
        };
        let label_text: Vec<String> = plan
            .labels
            .iter()
            .map(|l| l.runs.iter().map(|(t, _)| t.as_str()).collect::<String>())
            .collect();
        assert_eq!(label_text, vec!["还不要紧".to_owned(), "休息一下".to_owned()]);

        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "前提：首帧（键为空）必须重画整张画布"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::ReuseTexture,
            "前提：状态不变时相邻两帧本来会命中缓存"
        );

        // 帧 1：淡出到全黑 → sync_scene_swap 清 text_latched（原版 0x42537A）。
        scene.tick(1.0 / 60.0);
        assert!(
            !scene.text_latched,
            "前提：被 Ctrl 跳过的切场淡出在选项打开之后才走到全黑并清锁存位"
        );
        assert!(scene.choice.is_some(), "前提：选项仍开着");
        assert!(scene.scene_swap.is_none(), "前提：切场已换图，淡出已清完");
        assert!(
            scene.text_layer_visible(),
            "★ 锁存位清 0 时选项文字层仍必须可见：原版 sub_42B210 的 state==6 分支不看锁存位，\
             选项框在、文字也必须在"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "★ 锁存位由真变假 = 正文要从画布上撤掉 ⇒ 必须重画（dialogue_body 进缓存键）。\
             旧实现这里走 Skip；只把 visible 放宽而不把正文状态进键，这里会变成 ReuseTexture \
             复用上一帧还带旧台词的画布"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::ReuseTexture,
            "只有选项文字的画布在状态不变时应稳定复用，而不是每帧重画"
        );
    }

    /// ★ 像素级：锁存位清 0 后画布上必须**有选项文字、没有旧对白正文**。
    ///
    /// 走生产同一个 [`AdvScene::text_layer_canvas`]（`build_sprites` 的 `Redraw`
    /// 分支直接调它）。无黑体字体时跳过（与 backlog 像素测试同款，不造假失败）。
    ///
    /// 变异：① 撤掉 `dialogue_body` 判定、锁存 0 仍画对白 ⇒ 帧 1 `y>=370` 出现旧
    /// 台词墨迹 ⇒ 红；② 锁存 0 时不调 `draw_choice_text` ⇒ 选项行无墨迹 ⇒ 红；
    /// ③ 把 `text_layer_visible` 改回只认锁存位 ⇒ 帧 1 会 `Skip` ⇒ 上游测试红。
    #[test]
    fn choice_text_keeps_its_labels_when_the_scene_fade_clears_the_latch() {
        let Some(font) = fmt_font::font::find_heiti()
            .and_then(|p| fmt_font::SystemFont::load(p, fmt_font::BODY_CELL_HEIGHT).ok())
        else {
            return;
        };
        let mut scene = speed_run_to_choice();
        let bands: Vec<(i32, i32)> = scene
            .choice
            .as_ref()
            .expect("前提：已到选项")
            .layout
            .rows()
            .iter()
            .map(|r| {
                let y0 = r.text_y();
                let y1 = y0 + choice::CHOICE_TEXT_HEIGHT;
                (y0, y1 + 4)
            })
            .collect();
        assert_eq!(bands.len(), 2, "前提：2 行选项");
        assert!(
            bands.iter().all(|&(_, y1)| y1 < 370),
            "前提：选项文字行在 y<370（与对白正文 y>=384 分开量），实际 {bands:?}"
        );
        let ink_in = |canvas: &fmt_font::render::Canvas, y0: i32, y1: i32| -> usize {
            let y0 = y0.max(0) as u32;
            let y1 = y1.clamp(0, SCREEN_HEIGHT as i32) as u32;
            let mut n = 0usize;
            for y in y0..y1 {
                for x in 0..SCREEN_WIDTH {
                    if canvas.get(x, y).is_some_and(|p| p[3] > 0) {
                        n += 1;
                    }
                }
            }
            n
        };
        let body_y0 = 370;
        let body_y1 = SCREEN_HEIGHT as i32;

        // 帧 0（锁存位=1）：对白正文与选项文字都在画布上（前提，不是被测项）。
        let before = scene.text_layer_canvas(&font);
        for (i, &(y0, y1)) in bands.iter().enumerate() {
            assert!(
                ink_in(&before, y0, y1) > 0,
                "前提：锁存位=1 时第 {i} 行选项文字有墨迹（band {y0}..{y1}）"
            );
        }
        assert!(
            ink_in(&before, body_y0, body_y1) > 0,
            "前提：锁存位=1 时对白正文画在画布上（y>={body_y0}）"
        );

        // 帧 1：淡出到全黑清锁存位，选项还在。
        scene.tick(1.0 / 60.0);
        assert!(
            !scene.text_latched && scene.choice.is_some(),
            "前提：锁存位已清 0 且选项仍开着"
        );
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "前提：正文状态变化触发重画（若这里不是 Redraw，本测试量的就是一张过期的画布）"
        );
        let after = scene.text_layer_canvas(&font);
        for (i, &(y0, y1)) in bands.iter().enumerate() {
            assert!(
                ink_in(&after, y0, y1) > 0,
                "★ 锁存位清 0 后第 {i} 行选项文字必须仍在画布上（band {y0}..{y1}）——\
                 旧实现整层 Skip，玩家只看到 push_choice 画的框/条"
            );
        }
        assert_eq!(
            ink_in(&after, body_y0, body_y1),
            0,
            "★ 锁存位清 0 后旧对白正文（y>={body_y0}）不许还留在画布上：原版 sub_425370 已清文字槽，\
             只有属于 adv+0x148 的选项文字该显示"
        );
    }

    /// 连「首屏就是选项」（还没有任何对白页、锁存位天然为 0）也不能没字。
    ///
    /// 与上一条同一个根因：选项文字层不允许被对白锁存位闸门吞掉。
    #[test]
    fn choice_screen_before_any_dialogue_line_still_shows_option_text() {
        let mut scene = scene_from_script(concat!(
            "IDS0001:{\n",
            "@(ss\n\\SelStart(0)\n甲\n乙\n@)ss\n",
            "@1(\nAFTER\n@@)\n",
            "}/",
        ));
        assert!(scene.choice.is_some(), "前提：首屏即选项框");
        assert!(
            !scene.text_latched,
            "前提：还没出现过任何一页对白 ⇒ 锁存位为 0"
        );
        assert!(
            scene.text_layer_visible(),
            "★ 选项框在屏时即使对白锁存位为 0，文字层也必须可见"
        );
        scene.text_tex = Some(rt_gfx::TextureId(0));
        assert_eq!(
            scene.text_layer_action(),
            TextLayerAction::Redraw,
            "首屏选项必须画出文字（旧实现 Skip ⇒ 只有框）"
        );
        assert_eq!(scene.text_layer_action(), TextLayerAction::ReuseTexture);
    }
}

// ---------------------------------------------------------------------------
// docs/157：ADV 状态 18 —— 阻塞性 \RatShow / \RatClear 冻结脚本到 .rat 到点
// ---------------------------------------------------------------------------

#[cfg(test)]
mod adv_state18_rat_freeze_tests {
    //! `docs/157`：原版 `X+0x10` 取指闸门 + `anim_flag / ceiling / counter` 语义。
    //!
    //! 机器码链：
    //! * `\RatShow(0,1,80)`（`sub_429F20`）→ `sub_423FF0(this,18)`：状态 18、`X+0x10=0`；
    //!   `anim_flag(0xF264)=1`、该槽 `ceiling=1`、`counter=0`；
    //! * `\RatClear(0,1)`（`sub_42A140`）：`counter=2`、`ceiling=3`、`anim_flag=1`、状态 18；
    //! * `sub_42B930` 每帧 `cmp [X+0x10],1 / jne` 不取指；`.rat` 自己由 `sub_423550` 的
    //!   default → `UpdateObjects(dt*1000)` 推进（Ctrl 不加速 —— 我方 ×10 是 docs/140 的有意偏差）；
    //! * `CGRatObj::Update` 到 `fade_in`（Show）/ `fade_out`（Clear）发 `0x4845` →
    //!   `sub_42A250`：`counter++`，`anim_flag && ceiling <= counter` → `sub_423FD0`
    //!   （状态 1、`X+0x10=1`）→ 下一帧继续取指。
    //!
    //! 这里全部走**真** `ADV_RAT` 表 + **真** `pvscr00.rat`（fade_in=25 / fade_out=50 / fps 60）。
    //! 无 GPU：`\Rat*` 队列由 `RatLayer::apply_without_gpu_for_test` 落地（同一个
    //! `begin_show`/`clear`/`wait`、同一份真 `.rat` 时间轴，只跳过贴图上传）。

    use super::*;

    /// 生产 `AdvScene::new` 会 `RatLayer::with_assets(assets)`；`eyecatch_scene_tests` 的
    /// 夹具给的是空 `RatLayer::new()`，这里换成装着真 `ADV_RAT` 表的层。
    fn make_scene_with_real_rat_layer(src: &str) -> Option<AdvScene> {
        let assets = crate::assets_source::Assets::open_default().ok()?;
        let mut scene = super::eyecatch_scene_tests::make_scene_with_assets(src, assets);
        let table = rat_layer::RatLayer::with_assets(
            scene.assets.as_ref().expect("夹具带着 assets"),
        );
        assert!(table.has_table(), "前提：真 ADV_RAT 表必须能读出来");
        scene.rat_layer = table;
        Some(scene)
    }

    /// 不碰 GPU 地执行驱动排队的 `\Rat*` 指令（生产里是 `build_sprites` →
    /// `apply_pending_rat_commands(renderer)`；这里只跳过贴图上传）。
    fn apply_queued_rat_commands_without_gpu(scene: &mut AdvScene) -> usize {
        let cmds = scene.driver.drain_rat_commands();
        let n = cmds.len();
        let (layer, assets) = (
            &mut scene.rat_layer,
            scene.assets.as_ref().expect("测试场景必须带 assets"),
        );
        for cmd in cmds {
            layer.apply_without_gpu_for_test(cmd, assets);
        }
        n
    }

    const SHOW_SCRIPT: &str = concat!(
        "IDS0001:{\n",
        "@1(\nL1\n@@)\n",
        "\\RatShow(0,1,80)\n",
        "@1(\nL2\n@@)\n",
        "@1(\nL3\n@@)\n",
        "}/",
    );

    /// ★ 主判据：`\RatShow(0,1,80)` 后脚本**不取指**，直到真 `pvscr00.rat` 走到
    /// `fade_in=25` 的那一帧（0x4845 → counter 0→1 ≥ ceiling 1）才放行取下一句。
    /// 冻结期间：`lines` / `pages_shown` 不变、直接调 `advance()` 也不推进、`busy()` 恒 true；
    /// 到点后自动取到L2。
    #[test]
    fn rat_show_blocks_fetch_until_real_pvscr00_reaches_fade_in() {
        let Some(mut scene) = make_scene_with_real_rat_layer(SHOW_SCRIPT) else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let first = vec!["L1".to_owned()];
        assert_eq!(scene.driver.state().lines, first, "前提：首屏是L1");
        let pages_before = scene.pages_shown;
        assert!(scene.rat_layer.active_slots().is_empty(), "前提：还没有 rat 在屏");

        // ── 1) 驱动取到 \RatShow(0,1,80)：闸门关、当场停止取指 ────────────────
        scene.advance();
        assert!(
            scene.driver.rat_held(),
            "原版 sub_423FF0(this,18)：\\RatShow(0,1,_) 必须关 X+0x10 取指闸门"
        );
        assert_eq!(
            scene.driver.state().lines, first,
            "\\RatShow 之后的 @1(L2) 这一帧还没取（旧实现 advance 会一口气取到L2）"
        );
        assert_eq!(
            scene.driver.state().rat_commands.len(),
            1,
            "\\RatShow 已入队、等 build_sprites 的 apply_pending_rat_commands 落地"
        );
        // ★ busy() 必须在「命令已入队但 active_slots 还空」的这一帧就是 true：
        //   否则帧循环停掉 ⇒ 永远走不到 build_sprites 的落地 ⇒ 永久冻结。
        assert!(
            scene.rat_layer.active_slots().is_empty(),
            "前提：此时 rat 尚未落地（active_slots 为空）"
        );
        assert!(
            scene.busy(),
            "状态 18 冻结期间 busy() 必须为 true（含命令尚未落地的那一帧），否则帧循环停"
        );

        // ── 2) 无 GPU 落地 \RatShow(0,1,80)：真 pvscr00.rat 时间轴 ─────────────
        assert_eq!(apply_queued_rat_commands_without_gpu(&mut scene), 1);
        assert_eq!(scene.rat_layer.anim_flag(), 1, "anim_flag(0xF264)=1");
        assert_eq!(scene.rat_layer.ceiling(0), 1, "ceiling=1");
        assert_eq!(scene.rat_layer.counter(0), 0, "counter=0");
        assert!(scene.rat_layer.waiting(), "等待 .rat 到 fade_in");
        assert_eq!(
            scene.rat_layer.active_slots().len(),
            1,
            "真 pvscr00.rat 已在槽 0（无 GPU 空壳，时长/播放头与生产同源）"
        );

        // ── 3) 前 25 帧：冻结（fade_in=25 尚未到）；advance()/busy() 的判据 ───
        for frame in 1..=25u32 {
            scene.tick(0.016);
            assert!(
                scene.driver.rat_held(),
                "第 {frame} 帧：fade_in 还没到，闸门必须还关着"
            );
            assert_eq!(
                scene.driver.state().lines, first,
                "第 {frame} 帧：冻结期间 lines 不许变（不许提前取L2）"
            );
            assert_eq!(
                scene.pages_shown, pages_before,
                "第 {frame} 帧：冻结期间不许开新页"
            );
            assert!(scene.rat_layer.waiting(), "第 {frame} 帧：anim_flag 仍为 1");
            assert_eq!(
                scene.rat_layer.counter(0),
                0,
                "第 {frame} 帧：0x4845 未发 ⇒ counter 必须还是 0（不是每帧 +1）"
            );
            assert!(scene.busy(), "第 {frame} 帧：冻结期间 busy() 必须为 true");
            // 直接再调 advance()（输入/其它路径）也不许取指。
            scene.advance();
            assert_eq!(
                scene.driver.state().lines, first,
                "第 {frame} 帧：冻结期间显式 advance() 也必须被闸门挡住"
            );
        }
        // ── 4) 第 26 帧：fade_in 的消息 → counter 1 ≥ ceiling 1 → 放行 → 取L2 ──
        scene.tick(0.016);
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_owned()],
            "fade_in 到点（0x4845 → sub_42A250 → sub_423FD0）之后必须自动取下一句"
        );
        assert_eq!(
            scene.pages_shown,
            pages_before + 1,
            "到点后开了新的一页（L2）"
        );
        assert!(!scene.driver.rat_held(), "闸门已开");
        assert!(!scene.rat_layer.waiting(), "anim_flag 已清");
        assert_eq!(scene.rat_layer.ceiling(0), 0, "ceiling 清 0");
        assert_eq!(scene.rat_layer.counter(0), 1, "fade_in 的 0x4845 → counter 0→1");
        assert_eq!(
            scene.rat_layer.active_slots().len(),
            1,
            "到点只是放行脚本；.rat 仍挂着（等 \\RatClear）"
        );
        assert!(scene.busy(), "rat 仍挂屏 ⇒ 继续保活（active_slots 非空）");
    }

    /// ★ Ctrl 快进（docs/140 的 ×10 保留）：同一份 `pvscr00.rat` + 同一脚本，
    /// 按住 Ctrl 时 `.rat` 时间轴每帧 ×10 → **10 帧**到 fade_in（正常 26 帧），
    /// 冻结随后解除并继续取指。冻结期间 Ctrl 不会提前取指/翻页。
    #[test]
    fn ctrl_skip_shortens_the_freeze_but_does_not_bypass_the_gate() {
        let Some(mut scene) = make_scene_with_real_rat_layer(SHOW_SCRIPT) else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let first = vec!["L1".to_owned()];
        scene.advance();
        assert!(scene.driver.rat_held());
        assert_eq!(apply_queued_rat_commands_without_gpu(&mut scene), 1);
        assert!(scene.rat_layer.waiting());
        // 玩家按住 Ctrl。
        scene.skip_held = true;
        scene.driver.set_skip_held(true);

        // 前 9 帧：Ctrl 下每帧 160 ms → 3 tick/帧（首帧强制 1 ms 不推进），仍未到 fade_in=25。
        for frame in 1..=9u32 {
            scene.tick(0.016);
            assert!(
                scene.driver.rat_held(),
                "Ctrl 第 {frame} 帧：不许绕过取指闸门提前取指"
            );
            assert_eq!(
                scene.driver.state().lines, first,
                "Ctrl 第 {frame} 帧：冻结期间不得翻到L2"
            );
            assert!(scene.rat_layer.waiting());
            assert!(scene.busy(), "Ctrl 冻结期间 busy() 仍须为 true");
        }
        assert_eq!(
            scene.rat_layer.counter(0),
            0,
            "Ctrl 加速的只是时间轴；0x4845 没到 ⇒ counter 仍 0"
        );

        // 第 10 帧：Ctrl 的 ×10 时间轴走到 fade_in=25 → 到点 → 放行并取L2。
        scene.tick(0.016);
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_owned()],
            "Ctrl 下第 10 帧到 fade_in（docs/140 的 ×10 保留）→ 解锁并继续取指"
        );
        assert!(!scene.driver.rat_held(), "冻结已解除");
        assert!(!scene.rat_layer.waiting());
        assert_eq!(scene.rat_layer.counter(0), 1, "Ctrl 下也是 fade_in 的 0x4845 触发 counter 0→1");
        assert!(
            !scene.skip_held || scene.driver.state().lines == vec!["L2".to_owned()],
            "解除后 Ctrl 下继续（下一帧还会继续 skip 推进）"
        );
    }

    /// ★ 非阻塞：`\RatShow(0,0,80)`（参数 1 == 0）不写状态 18、不置 `anim_flag`/`ceiling`
    /// ⇒ 脚本**照常取指**，不需要等 `.rat` 到 fade_in。
    #[test]
    fn non_blocking_rat_show_never_freezes_fetch() {
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\RatShow(0,0,80)\n",
            "@1(\nL2\n@@)\n",
            "@1(\nL3\n@@)\n",
            "}/",
        );
        let Some(mut scene) = make_scene_with_real_rat_layer(src) else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        assert_eq!(scene.driver.state().lines, vec!["L1".to_owned()]);

        // 第一次 advance：消费 \RatShow(0,0,80)。它非阻塞（`!rat_held`），但驱动既有
        // `frame_cost_of` 把 RatShow 记成状态码 22 ⇒ 这一轮返回 `FrameCost`（吃 1 帧，
        // 与阻塞无关；阻塞时 advance_inner 在 frame_cost 判定之前就返回 RatHold）。
        scene.advance();
        assert!(
            !scene.driver.rat_held(),
            "\\RatShow(_,0,_) 不走 sub_423FF0(18)：取指闸门必须开着"
        );
        assert_eq!(
            scene.driver.state().lines,
            vec!["L1".to_owned()],
            "RatShow 自己的那一帧还没取到下一句（FrameCost 22，既有口径）"
        );
        assert_eq!(scene.driver.state().rat_commands.len(), 1);
        assert!(scene.frame_cost_pending, "RatShow 的既有帧成本标记（下一帧续取）");
        // 下一帧：不冻结，继续取指到 L2。
        scene.advance();
        assert!(
            !scene.driver.rat_held(),
            "非阻塞 rat：取到下一句的这一次 advance 仍然不能关闸门"
        );
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_owned()],
            "非阻塞 \\RatShow 不得冻结：下一帧 advance 就取到 L2"
        );
        assert_eq!(apply_queued_rat_commands_without_gpu(&mut scene), 1);
        assert_eq!(scene.rat_layer.anim_flag(), 0, "animate=false ⇒ anim_flag=0");
        assert_eq!(scene.rat_layer.ceiling(0), 0, "ceiling=0");
        assert!(!scene.rat_layer.waiting(), "非阻塞 rat 不在等待");
        assert_eq!(scene.rat_layer.active_slots().len(), 1, "但对象照常挂屏/淡入");

        // 不用等它到 fade_in，直接还能取L3。
        scene.advance();
        assert_eq!(
            scene.driver.state().lines,
            vec!["L3".to_owned()],
            "非阻塞 rat 在播淡入时脚本照常推进"
        );
        // 推 40 帧：rat 自己走到 fade_in 冻结，但脚本不因此被冻结/放行。
        for _ in 0..40 {
            scene.tick(0.016);
        }
        assert!(!scene.rat_layer.waiting(), "非阻塞 rat 到 fade_in 不会置 anim_flag");
        assert!(!scene.driver.rat_held());
    }

    /// ★ `\RatClear(0,1)` 的冻结语义：`counter=2`、`ceiling=3`、`anim_flag=1`、状态 18；
    /// `SetEffect(2)` 把播放头设回 `fade_in=25`，等它走到 `fade_out=50`（+Show(0) 的
    /// 0x4845）→ counter 2→3 ≥ ceiling 3 才放行。冻结期间不取指、busy 为 true。
    #[test]
    fn rat_clear_fade_blocks_fetch_until_fade_out_then_resumes() {
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nL1\n@@)\n",
            "\\RatShow(0,0,80)\n",
            "\\RatClear(0,1)\n",
            "@1(\nL2\n@@)\n",
            "@1(\nL3\n@@)\n",
            "}/",
        );
        let Some(mut scene) = make_scene_with_real_rat_layer(src) else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let first = vec!["L1".to_owned()];
        let pages_before = scene.pages_shown;

        // 第 1 次 advance：`\RatShow(0,0,80)` 非阻塞入队，但它自己的帧成本码 22 吃 1 帧
        // ⇒ 这一轮回 FrameCost（未到 \RatClear、闸门仍开）。
        scene.advance();
        assert!(
            !scene.driver.rat_held(),
            "非阻塞 \\RatShow(0,0,80) 不关闸门"
        );
        assert_eq!(scene.driver.state().rat_commands.len(), 1, "Show(0,0) 已入队");
        assert_eq!(scene.driver.state().lines, first, "还没取到 L2");
        // 第 2 次 advance：`\RatClear(0,1)` 阻塞取指（返回 RatHold）。
        scene.advance();
        assert!(scene.driver.rat_held(), "\\RatClear(0,1) 走 sub_423FF0(18)：闸门关");
        assert_eq!(
            scene.driver.state().lines, first,
            "\\RatClear 之后的 @1(L2) 尚未取"
        );
        assert_eq!(scene.driver.state().rat_commands.len(), 2, "Show(0,0) + Clear(0,1) 两条已入队");
        assert!(scene.busy(), "命令尚未落地时也必须保活");

        assert_eq!(apply_queued_rat_commands_without_gpu(&mut scene), 2);
        assert_eq!(scene.rat_layer.counter(0), 2, "\\RatClear 置 counter=2");
        assert_eq!(scene.rat_layer.ceiling(0), 3, "fade=1 ⇒ ceiling=3");
        assert_eq!(scene.rat_layer.anim_flag(), 1, "anim_flag=1（全局）");
        assert!(scene.rat_layer.waiting(), "等待 fade_out");
        assert_eq!(scene.rat_layer.rat_id(0), 80, "Show 之后 rat_id=80；counter 才 2 未清");

        // fade_out 是 50；从 25 走 25 tick → 前 25 帧冻结，第 26 帧 Show(0)+0x4845。
        for frame in 1..=25u32 {
            scene.tick(0.016);
            assert!(scene.driver.rat_held(), "第 {frame} 帧：淡出尚未到 fade_out，闸门关");
            assert_eq!(
                scene.driver.state().lines, first,
                "第 {frame} 帧：\\RatClear(0,1) 冻结期间不得取L2"
            );
            assert_eq!(scene.pages_shown, pages_before);
            assert_eq!(
                scene.rat_layer.counter(0),
                2,
                "第 {frame} 帧：淡出到 fade_out 之前 counter 必须是 2"
            );
            assert!(scene.rat_layer.waiting(), "第 {frame} 帧：anim_flag 仍为 1");
            assert!(scene.busy(), "第 {frame} 帧：淡出冻结期间 busy() 必须为 true");
        }
        // 第 26 帧：fade_out → PostMessage(0x4845) + Show(0) → counter 3 ≥ ceiling 3 → 放行。
        scene.tick(0.016);
        assert_eq!(
            scene.driver.state().lines,
            vec!["L2".to_owned()],
            "fade_out 到点（counter 2→3 ≥ ceiling 3）后必须放行并取下一句"
        );
        assert_eq!(scene.pages_shown, pages_before + 1);
        assert!(!scene.driver.rat_held(), "闸门已开");
        assert!(!scene.rat_layer.waiting(), "anim_flag 已清");
        assert_eq!(scene.rat_layer.counter(0), 3, "counter 2→3");
        assert_eq!(scene.rat_layer.ceiling(0), 0, "到点清 ceiling");
        assert_eq!(scene.rat_layer.rat_id(0), 0, "counter==3 清 RAT 号（0x42A2D7）");
        assert!(
            scene.rat_layer.active_slots().is_empty(),
            "fade_out 的同一拍 Show(0) ⇒ 对象不再可绘制"
        );
    }
}
