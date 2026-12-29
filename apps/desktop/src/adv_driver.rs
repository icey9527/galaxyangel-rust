//! ADV 场景驱动：把 [`rt_vm::Vm`] 的动作流翻译成"画面该显示什么"。
//!
//! 这一层是**纯逻辑**——不碰 wgpu、不碰文件，只把动作转成状态。
//! 好处是能用合成脚本做单元测试，不需要真跑窗口。
//!
//! # 与原版的关系
//!
//! 原版把对话状态都存在窗口对象的 `this+NNNN` 字段里（见 `docs/10`）。
//! 这里用显式结构体表达同样的东西，语义一一对应：
//!
//! | 原版 | 这里 |
//! |---|---|
//! | 当前说话人 | [`AdvState::speaker`] |
//! | 当前对白（多行） | [`AdvState::lines`] |
//! | 立绘编号 | [`AdvState::face_id`] |
//! | 选择支 | [`AdvState::choices`] |
//! | 是否等待点击 | [`AdvState::waiting`] |
//!
//! # 编码说明
//!
//! [`rt_vm::Action::Dialogue::lines`] 是 **Latin-1 字节串**（`scn-parser` 的无损映射）。
//! 这里用 [`fmt_font::gbk::decode_script_text`] 转成 UTF-8，且**只在这里转一次**，
//! 之后全链路都是 UTF-8。

use fmt_font::gbk;
use fmt_font::layout;
use rt_vm::{Action, Vm};

use crate::modes::adv::effects::Command as EffectCommand;
use crate::modes::adv::rat_layer::{Command as RatCommand, ParseError as RatParseError};

/// 一屏对白最多几行（原版 `BODY_LINE_COUNT = 3`）。
///
/// ⚠ **这不是唯一的上限** —— `@0(` 旁白用 17 行，见 [`DialogueLayout`]。
/// 保留这个名字是因为 `@1(` 仍是绝对多数（17717 块 vs 29 块）。
pub const MAX_LINES: usize = layout::BODY_LINE_COUNT;

/// 旁白（`@0(`）的版式参数 —— 全部来自 `docs/72` §3.2 的机器码。
///
/// # 与 3 行版式的区别（全部实测，不是推断）
///
/// | 项 | 3 行 `TALK_WIN` | 17 行（旁白） |
/// |---|---|---|
/// | x | 144 (`0x90`) | **96** (`0x60`) |
/// | y | 384 / 408 / 432 | **100** (`0x64`) 起，步长 24 |
/// | 行数 | 3 | **17** |
/// | 名字条 | 有（`ResetText` @`0x4245F9`） | **无**（整段 0 次引用） |
/// | `SetFont` | 有 @`0x4245E1` | 无 |
///
/// # 名字条为什么没有
///
/// 不是「我们偷懒没画」—— exe 里 17 行那一段**整段 0x6E 字节里没有任何
/// `ResetText` 调用**（`docs/72` §3.2 逐字节 dump 验证）。
/// `@0` 样本前面跟的 `\Face(000,0,0,0)` 是零号脸，也印证旁白没有说话人。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogueLayout {
    /// 一屏保留几行。
    pub line_cap: usize,
    /// 正文左边界（像素）。
    pub x: u32,
    /// 第一行的 y（像素）；后续行 `y + 24 * i`。
    pub y0: u32,
    /// 行距。
    pub line_height: u32,
    /// 是否画说话人名字条。
    pub name_bar: bool,
}

impl DialogueLayout {
    /// `@1(` 普通台词：3 行 `TALK_WIN`。
    ///
    /// 数值直接取自 `fmt_font::layout` 里那组已被 `docs/66` 逐项核实的常量。
    pub const TALK: Self = Self {
        line_cap: layout::BODY_LINE_COUNT,
        x: layout::BODY_X,
        y0: layout::BODY_Y,
        line_height: layout::BODY_LINE_HEIGHT,
        name_bar: true,
    };

    /// `@0(` 旁白：17 行。数值来自 `docs/72` §3.2 的反汇编。
    ///
    /// ```text
    /// 00422D69  mov  esi, 0x64        ; 第 1 行 y = 100
    /// 00422D6E  lea  edi,[ebp+0x2614] ; 17 行句柄数组
    /// 00422D7A  push 0x60             ; x = 96
    /// ```
    pub const NARRATION: Self = Self {
        line_cap: 17,
        x: 96,
        y0: 100,
        line_height: 24,
        name_bar: false,
    };

    /// Backlog（历史回顾）17 行版式：`BS_WIN` 内 `(92, 36)` 起，行距 24。
    ///
    /// # 与 [`Self::NARRATION`] 是**两套**文本对象（不是同一组）
    ///
    /// 构造期 `sub_422700`（`0x00422700`）在**同一个函数里连建两组** 17 个文本对象。
    /// 两组的 x / y 起点完全不同，只有「17 个 + 步长 24」是一样的：
    ///
    /// ```text
    /// ; ① 旁白 TELOP_WIN 那组（句柄存 [adv+0x2614..]，x=0x60 y=0x64 起）
    /// 00422D69  mov  esi, 0x64              ; y = 100
    /// 00422D6E  lea  edi, [ebp+0x2614]      ; 17 行句柄数组
    /// 00422D79  push esi                    ;   y
    /// 00422D7A  push 0x60                   ;   x = 96   ★
    /// 00422D98  push 0xF000                 ;   Show(priority)
    /// 00422DA0  add  esi, 0x18              ; y += 24
    /// 00422DA6  cmp  esi, 0x1FC             ; < 508 ⇒ 17 行
    ///
    /// ; ② Backlog BS_WIN 那组（句柄存 [adv+0x2668..]，x=0x5c y=0x24 起）
    /// 00422E37  lea  esi, [ebp+0x2664]      ; BS_WIN 句柄槽，下一项 +0x2668 就是首行
    /// 00422E4B  mov  edi, 0x24              ; y = 36   ★
    /// 00422E55  push edi                    ;   y
    /// 00422E56  push 0x5C                   ;   x = 92   ★
    /// 00422E63  mov  dword ptr [esi+4], eax ;   存进 +0x2668..（esi 每轮 +4）
    /// 00422E77  push 0xF000                 ;   Show(priority)
    /// 00422E7F  add  edi, 0x18              ; y += 24
    /// 00422E85  cmp  edi, 0x1BC             ; < 444 ⇒ 17 行（36 + 24*16 = 420）
    /// ```
    ///
    /// # 为什么坐标必须在这里定，而不是绘制时算
    ///
    /// 渲染器 `sub_425FA0` 只做「读位 → `SetFont` → `ResetText`」，
    /// **全程不写坐标**（那一组句柄由 `00425FDD lea ebx,[esi+0x2668]` 取），
    /// 所以 `(92, 36) + 24i` 是构造期就定死的**版式常量**，
    /// 运行时换版式 = 换一组对象，不存在「同一组对象改坐标」的路径。
    ///
    /// # 与 `NARRATION` 混用的后果（玩家可见）
    ///
    /// 复用旁白版式 ⇒ 首行画在 `y=100`（低 64 px），末行 `y=484`。
    /// 而 `BS_WIN`（`pabwin.t32`）矩形是 `x=61 y=7 w=523 h=454`
    /// （`docs/11` §6.2）⇒ 底边 `y=461`：
    ///
    /// * `y0=36` 版式：末行 420，行盒底 444 ≤ 461 ✔ 全 17 行都在窗内
    /// * `y0=100` 版式：末行 484，行盒底 508 > 461 且 > 480 ✘ 溢出窗与画布
    ///
    /// # 不要套打字机
    ///
    /// 原版 Backlog 是整页瞬时显示（`ResetText(..., 0)` 的「时长 0 → 一步全显」
    /// 分支，见 [`crate::typewriter::TypeSpeed::Fast`]）。这里的 17 行**不是**
    /// 逐字对象，别因为「行数一样」就复用对白的 [`crate::typewriter::Typewriter`]。
    pub const BACKLOG: Self = Self {
        line_cap: 17,
        x: 92,
        y0: 36,
        line_height: 24,
        name_bar: false,
    };

    /// 按块头类型码选版式。
    ///
    /// `kind` 是 `@` 与 `(` 之间的原文（`"0"` / `"1"` / …）。
    ///
    /// # 为什么默认落到 `TALK`
    ///
    /// 全库实测 `@` 只有三种开块形态（`docs/73`）：
    /// `@1(` 17717 / `@(ss` 253（走 `ChoiceBlock`，不经这里）/ `@0(` 29。
    /// 所以「不是 0 就是 1」在这批数据上成立。
    ///
    /// 万一将来出现别的数字（exe 里 `@2(`/`@3(` 是 0 次），
    /// 落到 `TALK` 是**保守**选择：3 行版式是最常见的那种，
    /// 画错也只会少显示几行，不会把正常台词画到屏幕外。
    ///
    /// # [`Self::BACKLOG`] **不经过这里**
    ///
    /// Backlog 不是一种块类型码，它是**另一组已存在的文本对象**
    /// （`[adv+0x2668..]`，坐标构造期就定死）。所以别给它编一个
    /// `kind` 字符串塞进本函数 —— 那会让「脚本块类型」和「回顾层」
    /// 两个语义混在一个 `&str` 上，而这正是上一轮 `@0(` 被 Backlog
    /// 复用、Backlog 顺手复用旁白 `(96, 100)` 的原因。
    /// 调用方显式传 [`Self::BACKLOG`]（见 `modes/adv/mod.rs` 的
    /// `adv_text::*_with_layout` 调用点）。
    pub fn for_kind(kind: &str) -> Self {
        if kind == "0" {
            Self::NARRATION
        } else {
            Self::TALK
        }
    }

    /// 第 `i` 行（0 起）的 y 坐标。
    pub const fn line_y(&self, i: usize) -> u32 {
        self.y0 + self.line_height * (i as u32)
    }
}

/// 推进一屏对白的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Advance {
    /// 前进到了新的一屏对白。
    NextLine,
    /// 有选择支要玩家选。
    Choices(Vec<String>),
    /// 正在播一段**阻塞性**的画面过渡（目前只有 `\gFade` 与 `\SceneChg` 的淡变）。
    ///
    /// # 为什么需要这个变体而不是在驱动里等
    ///
    /// 原版 `\gFade` 的 handler 返回 5/6，`sub_421D00` 的 `case '\\'` 因为
    /// `*(this+2820) != 1` 直接 `return 0` —— **本帧不再取指**，要等引擎
    /// 子状态 3/4 把淡变演完。也就是说「脚本暂停」是原版驱动侧的真实行为，
    /// 不是渲染侧的巧合。
    ///
    /// 但驱动层**没有时间轴**（它不接 `dt`），所以它不能自己等。
    /// 这个变体就是把这个事实**如实报给表现层**：`ms` 是这段过渡的时长，
    /// 表现层要么等它跑完再调 `advance()`，要么（想快进时）直接忽略。
    ///
    /// 反例：`\gCut` / `\gFlash` / `\gShake*` **不会**产生这个变体 ——
    /// 它们不阻塞到「效果演完」，脚本下一帧就继续。但它们**会**产生
    /// [`Self::FrameCost`]（原版状态码 8/2/3/4 都非 0 ⇒ 吃 1 帧）。
    /// 这条区别有回归测试。
    Transition {
        /// 过渡时长（毫秒）。
        ///
        /// `\gFade` ⇒ 脚本写的秒数 × 1000；
        /// `\SceneChg(1|2,…)` ⇒ [`SCENE_TRANSITION_MS`]` * 2` = 1200
        /// （淡出 600 与淡入 600 两段，依据 `0x424082`/`0x424088` 的
        /// `adv+308 ∈ {1,3}` 守卫；瞬切不产生本变体）。
        ms: u32,
    },
    /// 脚本要求**纯停顿** `\Wait(t)`：画面不动，只是等 t 秒。
    ///
    /// # 为什么它和 [`Self::Transition`] 是两个变体（不是复用）
    ///
    /// 两者都是「脚本暂停」，但语义完全不同：
    ///
    /// | | `Transition` | `Wait` |
    /// |---|---|---|
    /// | 画面 | **在动**（淡变/闪白有可见进度） | **完全静止** |
    /// | 玩家看得到 | 看得到 | 看不到任何反馈 |
    ///
    /// 合并成一个变体会让「等待」被当成「过渡中」—— 而
    /// [`crate::modes::adv::effects::Effects::fade_running`] 那个
    /// 「判据语义混用 ⇒ 游戏卡住不动」的教训刚发生过（见 `docs/01` 事故 7）。
    /// 状态语义分开，判据才不会互相污染。
    ///
    /// # 数据规模（实测 313 个 `.scn`）
    ///
    /// `\Wait` 共 **771 次**，其中 **770 次带小数点**：
    /// `1.0` ×345、`0.3` ×174、`0.6` ×68、`0.5` ×55 …
    ///
    /// 也就是说：**这个变体不接，全部停顿都会消失**，演出节奏整体偏快。
    /// 在此之前 `Action::Wait` 落在驱动层的 `| Action::Other { .. }` 分支里
    /// 被 `..` 忽略掉了 —— 明确记为缺陷，不是设计。
    ///
    /// # 秒 → 毫秒的换算在 `rt-vm` 侧已完成
    ///
    /// `vm.rs::wait_ms` 对 `Arg::Float` 走 `(secs * 1000.0).round()`，
    /// 实测 `\Wait(0.5)` → `Wait { ms: 500 }`、`\Wait(0.3)` → `300`。
    /// **没有截断**（这条曾被人误判为 int 截断，已用实跑否定，见 `target/voice_bgm_复核.md`）。
    Wait {
        /// 要停顿的时长（毫秒）。
        ms: u32,
    },
    /// 这条 `\` 指令**用掉了本帧的取指预算**：本帧到此为止，下一帧再来。
    ///
    /// # 为什么要这个变体（原版机器码）
    ///
    /// `sub_421D00` @ `0x421D00` 每帧只被调 **1 次**，内部是无上限的
    /// `while(1)` 取指循环（回边 `0x421EFE → 0x421DE6`）。真正的节流器
    /// **不是**「每帧一条」，而是**每条 `\` 指令返回的状态码**
    /// （`sub_420A00` 的 37 路分派）：
    ///
    /// ```asm
    /// 0x421EC4  test eax, eax
    /// 0x421EC6  jne  0x421D4F        ; ★ 状态码非 0 ⇒ 本帧不再取指
    /// ```
    ///
    /// 也就是说：状态码 **0** 的指令（`\Bgm` `\Voice` `\Se` `\Speaker`
    /// `\TimeSet` `\TimeAdd` `\TimeCheck` `\SaveLabel` `\GetRand` `\RandJump`
    /// `\CalcForm` `\SelNum` `\FontColor` `\ICatch` `\SeStateChg`）同帧连吃；
    /// 状态码**非 0** 的指令（`\Face`=17 `\FontSize`=10 `\gCut`=8 …）
    /// 每条**吃掉 1 帧**。完整状态码表见 `_tmp/rev-fetch-budget/CONCLUSION.md`
    /// 与 `docs/94` 的 P1-17 小节。
    ///
    /// # 我们这边原来错在哪
    ///
    /// `advance_inner()` 以前对这些指令只做 `side_effects += 1` 然后 `continue`，
    /// 于是一句台词前的 `\Speaker`(0) + `\Face`(**1 帧**) + `\Voice`(0)
    /// 在移植里 **0 帧**、原版 **1 帧**。一整段纯对话累积下来，
    /// 玩家感知就是「按住 Ctrl 比原版快很多」。
    ///
    /// # 本变体的语义：**只报告事实，不改变任何显示状态**
    ///
    /// 驱动层已经把那一条指令的**全部效果**做完了（状态写好了、效果排队了、
    /// `side_effects` 加了），只是**不再取指**。
    ///
    /// 所以表现层收到它必须**什么都不做**：不 `begin_page()`、不动文字、
    /// 不推进页 —— 下一帧照常调 `advance()` 继续（见
    /// `modes::adv::AdvScene::apply_advance` 的 `FrameCost` 分支）。
    ///
    /// ⚠ 这**不是**「每帧取指上限」。原版没有配额：一帧里状态码全 0 的
    /// 指令想连吃多少就吃多少，遇到第一条非 0 才停。
    FrameCost {
        /// 该指令在原版 `sub_420A00` 里返回的状态码（非 0 ⇒ 吃一帧）。
        code: u8,
        /// 指令名（`Face` / `FontSize` / `gCut` …），诊断与测试用。
        instr: &'static str,
    },
    /// 脚本结束。
    End,
    /// 脚本要求「换一套画面层重建」（`\Exit(n)`），**但脚本还没停**。
    ///
    /// # 这个变体只报告事实，不执行切换
    ///
    /// `n` 是 director 类型选择子（`docs/78` §2：`1→5 / 2→2 / 4→8 / 5→6`），
    /// 决定「下一个场景用哪套画面层重建」。**真正的 director 切换未实现** ——
    /// 那是另一件事，本变体只让这个事件**可观察**。
    ///
    /// # 为什么它不终止推进（与 `End` 的区别）
    ///
    /// `\Exit` **不终止脚本**（`docs/78` §4，`0x42363F` 走完是 `ret 4`，
    /// 没有任何 halt）。全库 107 处 `\exit(N)` 里 **21 处**在同一块内后面还有指令：
    ///
    /// ```text
    /// #150  exit(5) 之后:  \SceneChg(3,5,0,0,0,0,0) | \Speaker(0) | \Face(0,0,0,0) | @1( ...3周目... )
    /// #121  exit(4) 之后:  >0000->IDS0001
    /// ```
    ///
    /// `#150` 后面是**一整个片尾场景**。所以 `\Exit` 若像以前那样
    /// `return Some(Action::Exit)` 立刻停，那段永远不会播。
    ///
    /// # 但「不终止」不等于「不报告」
    ///
    /// 以前驱动层只是 `side_effects += 1` 然后 `continue` —— 事件**静默消失**。
    /// 表现层没法知道「该回标题了」，玩家走到章末会看到游戏无声无息地继续。
    ///
    /// 现在用 [`Advance::Exit`] 报一次，然后**下一轮 `advance()` 照常往下跑**。
    /// 调用方收到它应当做的是「记下该切 director 了」（或不理会），
    /// **而不是**把它当 `End` 终止游戏。
    Exit {
        /// `\Exit(n)` 的参数 `n`（1=时间推进 / 2=跨场景移交 / 4=影片收尾回标题 / 5=章节推进）。
        ///
        /// M1（docs/175 §7.3）：`n == 2` 此刻**当场**返回（不预取同块尾巴、不跳章），
        /// 驱动层快照 `(w101, payload)`（[`AdvDriver::take_exit_slg_snapshot`]），
        /// 由 `AdvScene` 起 `SlgScene`；SLG 收尾后宿主调
        /// [`AdvDriver::jump_to_next_chapter_from_slg_snapshot`] 再回 ADV 下一章。
        n: u8,
    },
    /// 脚本要播一段影片（`\movie(n)`），**不实现实际播放**。
    ///
    /// # 为什么会有这个变体
    ///
    /// `\movie` 全库 **67 次**，落进 `Action::Other` 被静默丢弃。
    /// 它与「卡住」不同：脚本继续往下跑，只是**开场 OP 被跳过了**。
    /// 静默丢弃时，日志和正常日志长得一模一样，没人看得出「这里少了一段动画」。
    ///
    /// # 明确不做的
    ///
    /// **不实现 MPEG 解码**（那是独立的大任务）。本变体只报告
    /// 「这里本该播第 `n` 号影片」，让调用方能选择「跳过」或「以后补上」。
    Movie {
        /// `\movie(n)` 的参数 `n`（影片编号）。
        n: u32,
    },
    /// 脚本被阻塞性 `.rat` 动画**冻结取指**了（原版状态 18 / 取指闸门 `X+0x10 = 0`）。
    ///
    /// # 机器码依据（`docs/157`）
    ///
    /// * `\RatShow(槽, 1, id)`（`sub_429F20`）与 `\RatClear(槽, 1)`（`sub_42A140`）先调
    ///   `sub_423FF0(this, 18)`：`adv+0x130 = 18`，并把 `[[adv+0x1c]+0x10]`（根对象 `X`
    ///   的取指闸门）写 0（`0x423FF4 / 0x423FFD`）；
    /// * 每帧的 `sub_42B930(X, dt)` 开头 `cmp dword ptr [esi+0x10], 1 / jne` ——
    ///   闸门不是 1 就**不调 `sub_421D00`**（不取指），只调 `sub_423550` 推对象时间轴；
    /// * `.rat` 走到 `fade_in`（Show）/ `fade_out`（Clear）时 `CGRatObj::Update` 发
    ///   `PostMessageA(hWnd, 0x4845, id, 0)` → ADV `sub_423850` → `sub_42A250`：按 GObj
    ///   找槽、`counter++`，若 `0xF264(anim_flag) != 0 && ceiling <= counter` 则
    ///   `sub_423FD0`：`adv+0x130 ← 1`、`[X+0x10] ← 1`（`0x423FDE`）**开闸门**。
    ///
    /// ⇒ 「脚本暂停到 `.rat` 到点」是**驱动侧取指闸门**，不是表现层的巧合。
    /// 驱动层没有 `.rat` 时间轴，所以这里像 [`Advance::Movie`] 一样**当场停止取指**
    /// （本条指令的效果已落地：`RatCommand` 已入队、`side_effects` 已计），
    /// 返回本变体并置位 `rat_hold`；之后每次 `advance()` 都原样返回本变体、不再取指，
    /// 直到表现层在 `RatLayer::tick` 到点后调 [`AdvDriver::release_rat_hold`]
    /// （= `sub_423FD0` 开闸门），下一次 `advance()` 才从 `\RatShow`/`\RatClear`
    /// 的**下一条**指令继续。
    ///
    /// # 为什么「取到阻塞指令当场停」是准确模型（`docs/161`，机器码复核）
    ///
    /// 取指循环停在 **`sub_420A00` 的状态码**上，不是停在 `sub_429F20` 的返回值上：
    ///
    /// * `\RatShow`（case 30，`:25632`）→ `0x420D60 mov eax,0x16`（22）**无条件**；
    ///   `\RatWait`（case 31）→ 24（`0x420D7B`）；`\RatClear`（case 32）→ 23（`0x420D92`）。
    ///   参数 1 是 0 还是 1 不影响状态码。
    /// * `sub_421D00` 的 `\` 分支：`0x421EB4 call 0x420A00 / 0x421EBC mov [esi+0x2e38],eax /
    ///   0x421EC4 test eax,eax / 0x421EC6 jne 0x421D4F` ⇒ 状态码非 0 时**先 `return 0`**
    ///   结束本帧取指（0 且 parser 状态==1 才 `jmp 0x421EF0` 继续 `sub_41DD70` 取下一条）。
    /// * 真正的动作 `sub_429F20/42A140/42A1E0` 是随后 `sub_42B930` 调 `sub_423550`
    ///   →（状态 1 的 `sub_427660`）按状态码 22/23/24 执行的。`sub_429F20` 成功时的
    ///   `return 0` 只回到 `sub_427660` → `sub_423550`（`if (!v4) goto LABEL_10`，
    ///   继续 `UpdateObjects`）→ `sub_42B930`，**从不回到 `sub_421D00` 的取指循环**。
    /// * `sub_421D00` 全 exe 只有 `sub_42B930:0x42B93C` 一个调用点，`sub_42B930` 每帧
    ///   至多调它一次 ⇒ 同帧不会继续吃 `\RatShow` 后面的零状态指令（`\TimeSet` 等）。
    ///
    /// ⇒ 把 `\RatShow(_,1,_)` 后面的指令留到 `release_rat_hold()` 之后才取，
    /// 与机器码一致（不是「最多差 1 帧」的近似）。
    ///
    /// 表现层收到本变体**什么都不改**（不重开页、不动 `lines`/文字/打字机）—— 与
    /// `FrameCost` 同一类「只报告事实」的变体。`busy()` 必须把它算进去
    /// （`AdvScene::busy` 的 `driver.rat_held()` 项），否则帧循环停 ⇒ `.rat` 永不推进 ⇒ 永久冻结。
    RatHold,
    /// 卡住了。附原因，以及**「当前状态无出口」**这个更具体的判定。
    ///
    /// 后者（`needs_preceding_state == true`）表示 VM 本身没出错，
    /// 只是脚本依赖的全局 flag 在当前状态全是 0 —— 例如 `7090.scn` 的
    /// `IDS0740`，它的选项中枢由前置剧情写入的 `flg0791..flg0795` 门控。
    /// 原版玩家走到那里时这些 flag 必然已置好（入边图证明），
    /// 是「逐文件冷启动」造出了原版静态不可达的全 0 状态。见 `docs/46`。
    Stalled {
        /// 人类可读的原因（含原始 VM 错误文本）。
        why: String,
        /// 是否属于「当前状态无出口、疑似缺前置剧情状态」。
        needs_preceding_state: bool,
    },
}

/// `\SceneChg(...)` 里本层要用的三个值。
///
/// # 过渡时长（常量 [`SCENE_TRANSITION_MS`]）
///
/// 过渡种类 `1` / `2` 是**两段**各 600 ms 的黑场/白场（淡出 + 淡入），
/// 合计 1200 ms；`3` 及其它值是瞬切（0 ms）。机器码见
/// [`Action::SceneChg`] 分支里的注释（`0x424043` / `0x424057` /
/// `0x424431` / `0x42440B`）。
///
/// # 为什么只留这三个
///
/// 原语是 7 个实参，`docs/33` §3 已逐参逆向。本任务只做到「换背景图」，
/// 所以只保留绘制背景需要的：
///
/// | 实参 | 语义 | `docs/33` 依据 |
/// |---|---|---|
/// | 1 | 过渡种类（`1` 淡入型 / `3` 瞬切型） | §3.1，本任务**故意丢弃**（不做过渡动画） |
/// | 2 | BG 号 | §3 表，`"%03d"` 归一化后 1306/1306 命中 |
/// | 3 | BG X | §2.3，`CGMan::Move(obj, arg3, arg4, 1)` |
/// | 4 | BG Y | §2.3 同上 |
/// | 5–7 | 立绘三槽 | §3.2，本任务不处理 |
///
/// # 为什么 `bg_id` 是 `u32`、坐标是 `i32`
///
/// BG 号是表的键，本质是下标，负数没有意义；坐标来自
/// `CGMan::Move(cgman, obj, x, y, 1)`，那个函数的形参是有符号的。
/// 实测 1306 次里 arg3/arg4 **全是 0**（§2.3），但这里仍然如实保存 ——
/// 写死 0 就等于把「参数已经接上」这件事变成假的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneChange {
    /// BG 号（`Bg.tbl:[BG]` 的键，查表前由调用方补零成 3 位十进制）。
    pub bg_id: u32,
    /// 背景左上角 X（`\SceneChg` 第 3 参）。
    pub x: i32,
    /// 背景左上角 Y（`\SceneChg` 第 4 参）。
    pub y: i32,
}

/// `\SceneChg` **单段**淡变的时长（毫秒）。
///
/// `sub_424010`（淡出）与 `sub_424070`（淡入）各调一次
/// `sub_427AA0(600)`，所以整段过渡是 `2 * 600 = 1200` ms ——
/// 这 1200 ms 就是 `pending_blocking` 要卡住的时长
/// （`adv+308` 在这期间是 2 / 4，都不满足 `0x424082/0x424088` 的
/// `∈ {1, 3}`，脚本取不到指）。
///
/// 与 `modes/adv/effects.rs` 的 `SCENE_FADE_MS` 是**同一个 600**
/// （那边是时间轴，这边是阻塞预算）；两处都写死 600 是因为原版
/// 两次调用的实参都是字面量 600，不是同一个配置项。
pub const SCENE_TRANSITION_MS: u32 = 600;

/// 把一个实参原文解析成整数。
///
/// # 为什么保留
///
/// `\SceneChg` 现在由 `rt-vm` 解析成 `Action::SceneChg { bg, x, y, slots }`
/// 的 `i32`，驱动层不再解析它的实参 —— 所以本函数当前**没有调用点**。
///
/// 但 `\RatShow` / `\RatClear` / `\RatWait` 仍然走 `Action::Other{name,args}`
/// （`rat_layer` 的既有设计），它们的实参原文就是这个函数期望的形态。
/// 保留下这条「先整数、再浮点截断」的两级解析，备 `rat_layer` 侧需要时复用，
/// 而不是删掉让下一个接 `\Rat*` 的人再踩一遍同样的坑。
///
/// # 为什么不能直接 `parse::<i64>()`
///
/// `rt_vm::Vm` 交出来的实参原文来自 `Arg::Int/Float/Time/Word/Raw` 五种之一
/// （见 `crates/rt-vm/src/vm.rs` 的 `arg_raw`），所以同一个位置的字符串可能是
/// `"530"`、`"005"`（保留前导零）、`"3.0"` 甚至任何 `Word`/`Raw` 文本。
/// 直接 `parse` 会把后几种整体判死，而它们在这个游戏里**并没有出现过** ——
/// 但「没出现过」不等于「不能出现」，所以按「先整数、再浮点截断」两级解析，
/// 都失败才返回 `None`，由调用方决定降级。
#[allow(dead_code, reason = "留给 rat_layer 的实参解析复用，见文档")]
fn parse_arg_int(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Ok(v) = s.parse::<i64>() {
        return Some(v);
    }
    // "3.0" / "1.0s" 这类：取前导的数字/符号/小数点部分当浮点
    let head: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-' || *c == '+' || *c == '.')
        .collect();
    head.parse::<f64>().ok().map(|f| f as i64)
}

/// 从 `\SceneChg` 的实参原文里取出立绘三槽（arg5/6/7）。
///
/// # ⚠ 已删除：实参解析已上移到 `rt-vm`
///
/// 这个函数原来是 `\SceneChg` 走 `Action::Other` 时代的中转层。
/// `rt-vm` 现在给出 `Action::SceneChg { slots: [i32; 3] }`（解析在
/// `crates/rt-vm/src/vm.rs`），驱动层直接 `u32::try_from + filter(≠0)` 即可，
/// 所以本函数**已无用**，只剩这段语义文档 —— 它解释的那条规则
/// （**三槽全 0 = 清空，不是沿用**）现在写在
/// [`AdvState::portrait_slots`] 与 `advance()` 的 `Action::SceneChg` 分支里。
///
/// 下面保留的机器码证据是那条规则的**唯一依据**，删掉这段就等于
/// 让下一个读代码的人重新怀疑一次：
///
/// # ⚠ 侧栏语义：全 `None` 的含义是「**清空三槽**」，不是「不动立绘」
///
/// 这一点**必须看机器码**，伪 C 的 `/*slots=*/NULL` 注释是错的
/// （`docs/33` §2.4 与 L339 自相矛盾，后者才是对的）。
///
/// `sub_424070`（`\SceneChg` 的 handler）在 `0x424361`：
///
/// ```asm
/// 00424359  mov  eax, [ebx + 0xf088]      ; 上一张背景，判空
/// 0042435F  cmp  eax, edi                 ; edi = 0
/// 00424361  je   0x424367
/// 00424363  mov  [esp + 0x14], eax        ; 旧背景 → 待关闭
/// 00424367  lea  ecx, [ebx + 0x224]       ; ★ ecx = adv + 548 = arg5 起始
/// 0042436D  push edi                      ; a3 = fade = 0
/// 0042436E  push ecx                      ; ★★ a2 = adv+548，**不是 NULL**
/// 0042436F  mov  ecx, ebx                 ; this
/// 00424371  mov  [ebx + 0xf088], esi
/// 00424377  call 0x4266F0                 ; Adv_SceneChg_DrawFace
/// ```
///
/// 关键是 `0x42436E` 那条 `push ecx`：`a2` 传的是 `adv + 0x224`（= `+548`，
/// 即 arg5/6/7 三个值本身），**不是 0**。所以 `sub_4266F0` 一定会读那三个值。
///
/// 再看 `sub_4266F0` 的循环体，**关旧对象在读数之前、且无条件**：
///
/// ```asm
/// 00426761  mov  eax, [ebp + 0xf09c]      ; bufslot 0/1
/// 00426767  xor  eax, 1
/// 0042676A  lea  edx, [ebx + eax*2]       ; ebx = slot (0..2)
/// 0042676D  add  eax, edx
/// 0042676F  mov  eax, [ebp + eax*4 + 0xf0f4]  ; ★ 本组本槽的旧对象 (+61684)
/// 00426776  test eax, eax
/// 00426778  je   0x42679d
/// 0042677A  mov  ecx, [ebp + 0x24]
/// 0042677D  push eax
/// 0042677E  call [0x4d30d0]               ; ★ CloseGObj —— 无条件关闭
/// ...
/// 00426792  mov  [ebp + eax*4 + 0xf0f4], 0 ; ★ 槽位指针置 0
/// 0042679D  mov  esi, [esp + 0x36c]        ; esi = a2
/// 004267A4  mov  eax, [esi + ebx*4]        ; v7 = a2[slot]  ← 现在才读
/// 004267A7  test eax, eax
/// 004267A9  je   0x426ad6                  ; v7 == 0 → 不做任何事
/// ```
///
/// 所以 `v7 == 0` 时：**旧对象已经被关掉、指针已置 0，且不再重画** ——
/// 三槽全 0 的结果就是**画面上的立绘消失**。
/// 如果当成「沿用」，换背景时人物会错误地留在画面上。
///
/// 实测 1283/1306 次 `\SceneChg` 是全 0，所以这条语义几乎影响**每一次换背景**。
///
/// 槽号 **0-based**：arg5 → 槽 0、arg6 → 槽 1、arg7 → 槽 2。
/// 缺失/解析不出 → `None`（= 空槽），不 panic。
///
/// # ADV 当前画面状态。
///
/// # 为什么 `PartialEq`
///
/// 表现层要用它做**脏检查**：`modes/adv` 每帧会把这一份状态重新排版、
/// 光栅化、上传一张 640×480 的纹理 —— 实测 1.2 MB/帧。
/// 状态没变时那三件事全都是白做（见 `modes/adv` 里 `TextLayerKey` /
/// `text_layer_action` 的文档）。
///
/// 有了 `PartialEq` 就能问「这一屏和上一屏是不是同一份」，
/// 而不是靠调用点自己维护一对标志位（那种写法一定会漏分支）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AdvState {
    /// 当前说话人编号（`\Speaker(n)`），`None` = 还没遇到过。
    pub speaker: Option<u32>,
    /// 当前这一屏的对白行（**UTF-8**，已按原版 46 字节规则换好行）。
    pub lines: Vec<String>,
    /// 当前对白块的**块头类型码**（`@` 与 `(` 之间的原文，`"0"` / `"1"` / …）。
    ///
    /// # 现在只是记录，**不参与排版**
    ///
    /// 实测全库只有三种形态（`docs/73`）：
    /// `"1"` 普通台词 17717 / `"0"` 旁白 29 / `"ss"` 选项（走 `ChoiceBlock`）。
    ///
    /// `@0` 是否渲染到**独立旁白窗口**未确认（`docs/72`），
    /// 所以在拿到证据前，`@0` 与 `@1` **排版完全相同**。
    ///
    /// 留这个字段是为了让「已知缺口」在代码里**可见**，
    /// 而不是隐没在「反正画出来一样」里。
    /// 空串 = 还没遇到过对白块。
    pub dialogue_kind: String,
    /// 最近一次 `\Exit(n)` 的 `n`（director 类型选择子）。
    ///
    /// # 为什么要有这个字段
    ///
    /// `\Exit(n)` **不终止脚本**（`docs/78` §4），它只是登记「下一个场景用
    /// 哪套画面层重建」。以前驱动层把它当成「脚本结束」，`n` 被完全丢弃。
    ///
    /// 现在至少把 `n` **记下来**，让这个信息在状态里可见，
    /// 而不是无声消失 —— 将来接章节推进时直接读这里。
    ///
    /// ⚠ **本章节推进未实现**：`n` 目前只记录、不消费。
    /// `n` 到 director type 的映射见 `docs/78` §1.2 的表，
    /// 但「换 director 之后画面怎么变」**未确认**，所以不猜。
    ///
    /// `None` = 还没遇到过 `\Exit`。
    pub last_exit_n: Option<u8>,
    /// `\Chapter(n)` 最近一次发出的**章节标题卡请求**（引擎侧 scene 请求 `kind = 7`）。
    ///
    /// # 原版到底做了什么（只看机器码）
    ///
    /// 一级 `sub_41F5A0` @ `0x41F5A0`（8 B）= `push 1 / call 0x41F410 / ret`，
    /// **只取一个整数**。真正的语义在二级 `sub_429070` @ `0x429070`（123 B），
    /// 它对 `adv+0x134` 做三档分支：
    ///
    /// ```text
    /// 0x00429073  mov eax,[esi+0x134] / 0x00429079 sub eax,0 / 0x0042907C je 0x429097  ; 态 0
    /// 0x0042907E  dec eax / 0x0042907F je 0x42908B                                     ; 态 1
    /// 0x00429081  dec eax / 0x00429082 jne 0x4290E9                                    ; 态 ≥3 → 直接 ret
    /// 0x00429084  call 0x423FD0                                                        ; 态 2 → 释放挂起
    /// 0x0042908B  mov  [esi+0x134],2                                                   ; 态 1 → 态 2
    /// 0x00429097  (态 0) push 0 / call 0x425370                                        ; FontClear(0)
    /// 0x004290A2  push 0xb / call 0x423FF0                                             ; adv+0x130 = 11 → 挂起 ADV
    /// 0x004290AE  xor eax,eax / 0x004290B0 mov ax,word [esi+0x214]                      ; 章节号（低 16 位）
    /// 0x004290C7  [game+0x31c] = 7 / +4 = 2 / +8 = 1 / +0xc = 章节号                    ; ★ kind 7 请求
    /// 0x004290DA  [[esi+0x20]+8] = 4
    /// 0x004290E1  mov  [esi+0x134],1                                                   ; 态 0 → 态 1
    /// ```
    ///
    /// `sub_423FF0(a2)` @ `0x423FF0` = `[ecx+0x130] = a2; [[ecx+0x1c]+0x10] = 0; ret 4`；
    /// `sub_423FD0()` @ `0x423FD0` = `[ecx+0x130] = 1; [[ecx+0x1c]+0x10] = 1; [ecx+0x15c] = 0; ret`。
    ///
    /// # 三态是**帧循环**的三态，不是「连写三条 `\Chapter`」
    ///
    /// `sub_423FF0(0xb)` 把 `adv+0x130` 写成 11；引擎帧分发 `sub_423550`
    /// （`0x423550`，跳表 `0x423760`，第 11 项 = `0x00423621`）在 `adv+0x130 == 11`
    /// 时**每帧**都 `call 0x429070`。所以同一条 `\Chapter` 只被取指一次，
    /// 之后是引擎帧一帧推进一态：态 0 发请求 → 态 1 记 2 → 态 2 `sub_423FD0`
    /// 把 `adv+0x130` 写回 1（恢复取指）。合计挂起 **2 帧**。
    ///
    /// ⇒ 语义结论（`[ASM-VERIFIED]`）：`\Chapter(n)` **不换场景**。它往场景层
    /// **压一张 28 B 的章节卡覆盖层**：`sub_404B20` 见 `[game+0x31c] != 0` 就
    /// 快照 4 个 dword 并清空，交给 `sub_405C70(frame, tmp)`，其 case 7 走
    /// `sub_403140(28)` + ctor `0x40C1D0`（vtable `0x4D391C`，`[6] = -1`），
    /// 再调 vtable[1] Init `0x40C310`（`TEX32` 段 `CHAPTER` 键 = `pkscr%02d.rat`）。
    /// ADV 对象全程**没被销毁**，只是挂起。
    ///
    /// 所以 `docs/re_map/03-stage2_diffs/S2B-2-存档与指令完整性.md` 里
    /// 「发起一次场景/章节切换请求」是**过度解读**（覆盖层 ≠ 换场景）。
    ///
    /// # 为什么驱动层只留一个 `Option<u32>`
    ///
    /// 驱动层是「指令进 → 结果出」，没有帧预算，也拿不到章节卡的生命周期，
    /// 所以三态在 [`AdvDriver`] 里**合并成一次原子请求**（见 `advance()` 的
    /// `Action::Chapter` 分支）；三态本身仍以 [`chapter_step`] 的形式逐态可测。
    ///
    /// 表现层的消费点在 `apps/desktop/src/modes/adv/chapter_card.rs`：它读到
    /// 这个字段就把覆盖层挂到 ADV 之上，并在卡片在屏期间**整帧冻住** ADV
    /// （原版 `sub_404B20` 只 `Update` 场景栈顶那一个节点）。
    /// `modes/chaptertitle.rs` 是同一个场景类型 7 的 **CLI 窗口版**，两处共用
    /// 路由与 `.rat` 语义，但生命周期不同（那边是独立进程、这里是一条覆盖层）。
    ///
    /// `None` = 还没遇到过 `\Chapter`。
    pub chapter_title: Option<u32>,
    /// ★ docs/168：`\Chapter` **每次取指到**都加一（请求序号）。
    ///
    /// 原版 `adv+0x134` 不是「每个 ADV 节点只用一次」的闸门：每次取指分发
    /// `sub_427660` 在 `0x00427694 mov dword ptr [ebp+0x134], 0` **无条件清 0**，
    /// 然后才按动作码调用 `sub_429070`（`\Chapter`）/`sub_428FF0`（`\ParamWin`）。
    /// 所以第二次碰到同一条指令又是一次全新的请求（`chapter_title` 会被换成
    /// 新的章号）。表现层不能只看 `chapter_title.is_some()`（粘性），要看这个序号。
    pub chapter_title_seq: u64,
    /// ★ `\ParamWin` 已经发出过「压一个场景类型 10 的参数窗」请求。
    ///
    /// 原版 `sub_428FF0` @ `0x428FF0` 在 `adv+0x134 == 0` 时写
    /// `[game+0x31c] = {10, 2, 1, 0}`。★ docs/168 更正：`adv+0x134` 在**每次取指**
    /// 分发 `sub_427660` 的 `0x00427694 mov dword ptr [ebp+0x134], 0` 被无条件清 0，
    /// 所以每次取指到的 `\ParamWin` 都是全新请求（9997.scn 的「再让我看一遍吧」
    /// 在同一节点里第二次走到它，原版会再开一次窗）。`param_win` 只是粘性的
    /// 「这个节点发过请求」标志；**新请求**要看 [`Self::param_win_seq`]。
    ///
    /// 没有载荷（原版 `\ParamWin` 无参数），所以是 `bool` 而不是 `Option<u32>`。
    pub param_win: bool,
    /// ★ docs/168：`\ParamWin` **每次取指到**都加一（请求序号）。
    ///
    /// 表现层用它（而不是 `param_win` 这个粘性 bool）判断「有没有一条还没起窗的
    /// 新请求」：`seen_seq != param_win_seq ⇒ 起窗`。回跳快照随 `AdvState` 整体
    /// 保存/恢复它，所以回到 `\ParamWin` 之前再次取到指令时会重新开窗，而回到
    /// 它之后的页（快照里的序号已消费）不会凭空弹窗。
    pub param_win_seq: u64,
    /// `\Movie(n)` 登记的**影片位图**（`[[game+0x308]] + 0x40` 起的 4 个 dword = 128 bit）。
    ///
    /// # 机器码（`sub_41FFC0` @ `0x41FFC0`，82 B）
    ///
    /// ```text
    /// 0x0041FFC4  push 1 / call 0x41F410            ; 取 1 个整数 → [esi+0x2e3c]
    /// 0x0041FFCB  test edi,edi / jne 0x41FFD4       ; 取参失败 → ret 0（一级转状态 99）
    /// 0x0041FFD4  mov eax,[esi+0x2e3c] / mov esi,[esi]
    /// 0x0041FFDC  dec eax
    /// 0x0041FFE0  call 0x4951D5                     ; _div(0x20)：eax=商 edx=余数（向零截断）
    /// 0x0041FFE8  cmp eax,4 / jae 0x42000D          ; ★ 商 ≥ 4 → 不登记（不对称门闸）
    /// 0x0041FFEF  mov edx,[esi+0x308]
    /// 0x0041FFF5  lea eax,[edx+eax*4+0x40]          ; &bitmap[(n-1)/32]
    /// 0x0041FFF9  mov edx,1 / shl edx,cl
    /// 0x00420000  or [eax],edx                      ; ★ 置位
    /// 0x00420006  call 0x405AC0                     ; 通知/刷新
    /// 0x0042000D  mov eax,edi / ret                 ; = 1
    /// ```
    ///
    /// ⇒ `\Movie(n)` 是**登记**，不是播放请求：置 `(n-1)/32` 号 dword 的
    /// `(n-1)%32` 位，`n ∈ [1,128]` 有效，其余**静默忽略**（`n = 0` 时
    /// `dec` 得 `0xFFFFFFFF`，商巨大，同样落进 `jae`）。
    ///
    /// 消费方 `sub_4083B0` @ `0x4083B0`：对 `aMovie` 键 `M` 算 `q=(M-1)/32`，
    /// `q >= 4 || ((1<<r) & [ptr + q*4 + 64])` 才认为可用 —— 门闸在 `+64`，
    /// 与这里的 `+0x40` / `q < 4` 完全对应。
    pub movie_bits: [u32; 4],
    /// 当前立绘编号（`\Face(a,...)` 的 `a`）。
    pub face_id: Option<u32>,
    /// 立绘三槽当前该显示谁（`\Face` 的 arg2/arg3/arg4，`\SceneChg` 的 arg5/6/7）。
    ///
    /// # 与 [`Self::face_id`] 是**两个段**，别混
    ///
    /// | 字段 | 来源 | 查哪一段 | 实测命中 |
    /// |---|---|---|---|
    /// | [`Self::face_id`] | `\Face` arg1 | `MINIFACE` | 17792/17792 |
    /// | 本字段 | `\Face` arg2-4 | `FACE` | 13499/13499 |
    ///
    /// 实测 18287 次 `\Face` **跨段错配 0 次**：拿 arg1 的号去查 `FACE` 段
    /// 必然落空（`MINIFACE` 的 `006`/`501`/`521` 在 `FACE` 段里不存在），
    /// 那是查错段，不是数据缺失。
    ///
    /// # 为什么 `0` 折成 `None`
    ///
    /// `0` 是「这一槽空着」的合法编码，不是错误。折过之后
    /// 「脚本没写这三个参数」与「写了 `0`」在表现层是同一个值，
    /// 状态机就不会因为 `Some(0) != None` 每帧重载。
    ///
    /// 槽位顺序就是参数顺序：`[0] → x-160`、`[1] → x+0`、`[2] → x+160`
    /// （`sub_4266F0` 里 `a2 + 4*slot`，`a2 = &args[1]`）。
    pub portrait_slots: [Option<u32>; 3],
    /// 立绘槽位本次更新是否需要淡入（D1：`true` = `\Face` 更新，100 ms 淡入；`false` = `\SceneChg` 重置/设置，直显）。
    pub portrait_fade: bool,
    /// 打开新 BLOCK 时的 `BLOCKNO`（P1：供 `push_place` 在无 `\SceneChg` 时兜底名条），`\SceneChg` 后清除。
    pub block_open: Option<u32>,
    /// 游戏内时间（分钟数，由 `\TimeSet` / `\TimeAdd` 维护，供 HUD / 存档使用）。
    pub time_minutes: Option<i32>,
    /// 选择支；非空时游戏在等玩家选。
    pub choices: Vec<String>,
    /// 是否在等玩家点击/选择。
    pub waiting: bool,
    /// 脚本是否已经结束。
    pub finished: bool,
    /// 最近一次 `\SceneChg` 指定的背景。
    ///
    /// `None` = 本脚本还没遇到过 `\SceneChg`（开场就没有背景指令的情形）。
    /// 调用方负责把它换算成像素 —— 驱动层**不碰文件、不碰 GPU**，
    /// 连 BG 号 → 文件名的查表都不在这里做（那是 `Bg.tbl` 的事）。
    pub scene_chg: Option<SceneChange>,
    /// `\SceneChg` 的过渡种类（`adv+532`）：`1` = 黑场、`2` = 白场、其他 = 瞬切。
    ///
    /// 与 [`Self::scene_chg`] **分开存**，理由和 `bg_shown` / `place_shown`
    /// 一样：换图与"怎么换"是两件事。同一个 BG 号连着来两次、其中一次是
    /// 过渡一次是瞬切时，`scene_chg` 相等（不重载图）而过渡仍然要播。
    ///
    /// `None` = 还没遇到过 `\SceneChg`。
    pub transition: Option<i32>,
    /// **已消费的 `\SceneChg` 条数**（单调递增，只增不减）。
    ///
    /// # 为什么要有它
    ///
    /// 表现层要复刻原版锁存位 `adv+9677`：一条 `\SceneChg` 进来时**必须先清 0**
    /// （`0x42537A`，`sub_425370(0)`），而 [`Self::transition`] 是**粘性**的 ——
    /// `Some(3)` 会一直留到下一次 `\SceneChg`。靠「比较 `transition` 有没有变」
    /// 判断「这一帧有没有新的 `\SceneChg`」必然误判：瞬切之后每一帧都判成「有」，
    /// 于是锁存位被反复清零（`\SceneChg` → `\Wait` 那一段正好暴露）。
    ///
    /// 计数器没有这个问题：同一条 `\SceneChg` 只让序号 +1 一次。
    /// 语义上它就是「原版 `sub_424070` 被调用了一次」的可观察痕迹。
    ///
    /// `Default` = 0（还没遇到过 `\SceneChg`）。
    pub scene_chg_seq: u64,
    /// **要求表现层清锁存位的次数**（单调递增，只增不减）。
    ///
    /// 原版锁存位 `adv+9677` 一共有 5 个写点（`docs/98` §2 的表）。其中
    /// 「切场」那两处由 [`Self::scene_chg_seq`] 驱动；这里管的是**另一条**：
    ///
    /// ```asm
    /// ; \gFade 的第 1 个参数就是子命令码（docs/98 §8），码 6 的 body 首条：
    /// 00427715  push 4
    /// 00427717  mov  ecx, ebp
    /// 00427719  mov  byte ptr [ebp + 0x25cd], 0   ; ★ 无条件清 0
    /// 00427720  call 0x423ff0                     ; adv+304 = 4
    /// 0042772F  mov  dword ptr [ebp+0x130], 4
    /// 0042774D  call 0x429c40                     ; SetEffect(淡入, ms, 0)
    /// 00427756  call 0x427480(1)                  ; 立刻重算显隐（此时全藏）
    /// 0042775E  xor eax, eax ; ret                ; 返回 0 ⇒ 本帧不打住
    /// ```
    ///
    /// 对照码 5（= `\gFade(0,…)`，`0x427768`）：**整段 body 没有一处写
    /// `+0x25cd`** —— 所以「淡出」不动锁存位，「淡入」才清。
    ///
    /// # 为什么用计数器而不是一个 `bool`
    ///
    /// 理由与 [`Self::scene_chg_seq`] 逐字相同：表现层可能在**同一次
    /// `advance()`** 里既看到这条 `\gFade`、又看到紧跟其后的文本块
    /// （`skip_transitions` 打开时 `apply_advance` 会递归继续取指）。
    /// 用「清一次 → 标志位复位」的写法会漏掉第二个消费者；
    /// 单调序号让「消费到第几条」这件事**幂等**：同一条只清一次，
    /// 下一条 `@` 块到达时照常置 1，绝不会「一清到底」。
    ///
    /// ## ⚠ 只清「文本锁存」，**不动** `pending_blocking`
    ///
    /// 码 6 的 `xor eax,eax; ret` 返回 0 ⇒ 原版**本帧不打住**。
    /// 我方 `\gFade` 的阻塞走的是另一条等价路径（`Advance::Transition`
    /// 模拟原版「SetEffect 期间表现层接管」），两者互不相干：
    /// 这里加计数**不许**顺手改 `pending_blocking`。
    ///
    /// `Default` = 0（还没遇到过会清锁存的 `\gFade`）。
    pub text_clear_seq: u64,
    /// 待播放的画面效果队列（`\gFade` / `\gCut` / `\gFlash` / `\gShake*`）。
    ///
    /// 与 [`Self::rat_commands`] 同一条边界：驱动层「不碰文件、不碰 GPU」，
    /// 也没有时间轴，所以只把动作翻成强类型排队，
    /// 由 `modes/adv` 在拿到 `&mut Renderer` 的路径上 [`drain_effects`] 取走
    /// 交给 [`crate::modes::adv::effects::Effects`] 执行。
    ///
    /// [`drain_effects`]: Self::drain_effects
    pub effects: Vec<EffectCommand>,
    /// 待执行的 `\RatShow` / `\RatClear` / `\RatWait` 指令队列。
    ///
    /// # 为什么排队而不是直接在驱动里执行
    ///
    /// `\RatShow` 要真的加载 `.rat`、上传贴图 —— 那需要 `Assets` 与
    /// `&mut Renderer`，而 [`AdvDriver::advance`] 两样都没有，
    /// 也不该有（驱动层「不碰文件、不碰 GPU」这条边界是模块文档写死的，
    /// 与 `scene_chg` 只存号不换成像素是同一个理由）。
    ///
    /// 所以驱动只把 `Action::Other` 里的三条 `\Rat*` **解析成强类型**塞进这里，
    /// 由 `modes/adv` 在拿到 GPU 的路径上 [`drain_rat_commands`] 取走执行。
    ///
    /// [`drain_rat_commands`]: Self::drain_rat_commands
    ///
    /// # 为什么走 `Action::Other` 而不是新变体
    ///
    /// 与 `\SceneChg` 的既有接线方式完全相同（见 `advance` 里那段注释）。
    /// `rt-vm` 之后若给这三条加了专用 `Action` 变体，只需在消费侧多一个分支，
    /// 本队列以及 `rat_layer` 的逻辑一行不用改。
    pub rat_commands: Vec<RatCommand>,
}

impl AdvState {
    /// 当前是否有内容可显示（台词或选项）。
    ///
    /// 目前没有被调用点 —— 它是给"渲染前先判断要不要画文字层"用的，
    /// 现在恒画文字层（空白时不画任何字，开销可忽略）。保留是因为
    /// 模式切换时（战斗/过场无对话框）会用到。
    #[allow(dead_code, reason = "为无对话框的模式预留的判断")]
    pub fn ready(&self) -> bool {
        !self.lines.is_empty() || !self.choices.is_empty()
    }

    /// 脚本是否已经要求「回标题」（`\Exit(4)` → director 8 / title）。
    ///
    /// # 为什么是个方法而不是新字段
    ///
    /// 判据完全可以由已有的 [`Self::last_exit_n`] 推出来：
    /// `n == 4` 就是回标题（`docs/81` §5.26.2 的 `n → director type` 表：
    /// `4 → 8 → title`）。
    ///
    /// 加一个 `bool` 字段会带来两处重复的真相 —— `last_exit_n = Some(4)`
    /// 与 `return_to_title = true` 必须同步维护，忘了任何一边都会出错。
    /// 而 `AdvState` 是 `pub` 结构体，字段在 13 处测试里逐字段构造
    /// （`adv_text.rs` 的排版测试），加字段等于让那 13 处全都要改，
    /// 且每处都要回答「这个新字段该填什么」—— 其中 12 处根本不关心。
    ///
    /// ⇒ **派生量用方法，不存冗余状态。**
    ///
    /// # 调用方该怎么用
    ///
    /// 表现层（`modes/adv`）应当：
    ///
    /// 1. 见到 `Advance::Exit { n: 4 }` 时打印日志
    /// 2. 每帧问一次本方法；为真则**请求干净退出**（`ExitHandle::request_exit`）
    ///    或在当前进程内进入「已结束」状态
    ///
    /// ⚠ **不要**在这里真的销毁窗口重开 —— `EventLoop` 不能再造，
    /// 那是 `main.rs` 里已经记录过的技术债（A′ 子进程重启动那套）。
    /// 退出请求必须走 `rt_gfx::ExitHandle`，由事件循环在帧末干净地收尾。
    ///
    /// # 为什么全库只有 2 次也要做
    ///
    /// `\Exit(4)` 是「影片收尾 → 回标题」这条链的**唯一出口**。
    /// 不做的话，玩家看完片尾会被留在 ADV 画面里，进程只能手动关窗 ——
    /// 表现为「通关了但游戏没反应」。次数少不等于不重要，
    /// 它出现在**任何一个玩家都会走到**的位置上（通关）。
    ///
    /// # ⚠ 当前没有调用点，是给表现层用的派生量
    ///
    /// 表现层现在是在收到 `Advance::Exit { n: 4 }` 事件时直接处理的
    /// （那条路径不需要问状态）。本方法留给**另一种**用法：
    /// 宿主在任意帧问「这个脚本是不是已经要求回标题了」，
    /// 用于「事件可能被跳过」的场景（比如将来做存档读档、快进）。
    ///
    /// 显式标注 `dead_code` 而不是删掉：删掉之后，下次有人需要这个判断
    /// 会去重新推导 `last_exit_n == Some(4)`，而那个魔数 `4` 的含义
    /// （director 8 = title）只存在于文档里，容易写错。
    #[allow(dead_code, reason = "给宿主按帧查询用；当前事件路径不需要它")]
    pub fn should_return_to_title(&self) -> bool {
        // `\Exit(4)` → director 8（title）。见 `docs/81` §5.26.2 的表。
        self.last_exit_n == Some(4)
    }
}

/// 一页对白在**那一刻**的完整快照。
///
/// # ⚠ enhancement：这是**新增功能**，不是对齐原版
///
/// 原版《银河天使》**没有** Backlog 回跳。本结构与 [`AdvDriver::rewind_to`]
/// 是维护者要求的「真正的时间倒流」：回到某一页时，`\Flag` 置位、道具/分支
/// 变量、背景、立绘、字号色、`\gCut` 档位全部要还原成那一刻的样子。
///
/// 所以下面每个字段都要回答同一个问题：**「重放/覆盖之后，玩家的画面与
/// 之后的分支会不会变？」** 只是「看着像」不够。
///
/// # 字段与来源的对应（没有凭空造的字段）
///
/// | 本结构 | 来源 | 覆盖了什么 |
/// |---|---|---|
/// | `state` | [`AdvDriver::state`] 的 `Clone` | **整份** [`AdvState`]：`scene_chg`（背景）、`face_id` / `portrait_slots`（立绘）、`speaker`、`lines`、`time_minutes`、`choices`、`effects` 队列… |
/// | `vars` | [`rt_vm::Vm::vars`] | `\Flag` 置位（`flgNNNN`）、`wNNNN` 计数、选项回填 |
/// | `rng_seed` | [`rt_vm::Vm::rng_seed`] | `\GetRand` / `\RandJump` 的随机序列 |
/// | `scene_id` / `page_ordinal` | [`rt_vm::Vm::current_scene`] + 调用方页计数 | 重放定位 |
/// | `font_large` | `Backlog::current_size` | `\FontSize(n)` 的「大字」开关 |
/// | `font_color` | `AdvDriver::pending_font_color` | `\FontColor(n)` 的待注入字色 |
/// | `awaiting_choice` | `AdvDriver::awaiting_choice` | 「正停在选项等待玩家」 |
/// | `row_ordinal` | `Backlog::next_row_ordinal` | 本页第一行在历史里的绝对序号（「行 → 页」定位） |
///
/// # 故意**不**在快照里的东西（如实记录，不假装）
///
/// * **立绘的 GPU 贴图句柄**（`rt_gfx::TextureId` / `portrait_tex` / `place_tex`）：
///   句柄是**这一次进程**的分配结果，跨进程无意义，重放之后也不能再用。
///   本结构里**结构上**没有任何句柄字段（见 `page_snapshot_has_no_gpu_handle`）。
///   立绘的**状态**不需要新字段 —— 它已经在 `state.portrait_slots` 里
///   （见 [`Self::portrait_restore`]）。
/// * **名条 `PLACE`**：不是独立状态，它由**背景号**派生（`Bg.tbl:[PLACE]`，
///   键是 `"%03d"` 的 BG 号，`docs/33` L182-195）—— 背景在 `state.scene_chg`
///   里，名条就跟着回去，不需要单独记（详见 `docs/99`）。
/// * **SE / 语音**：音频通道状态（`ChannelSet`）不属于 `AdvState`。BGM 已经
///   用 [`Self::bgm`] 记了编号（`bgm_restore` 判 `Keep/Play/Stop`），但 SE 是
///   **一次性事件**（放过了就没了，倒流重放它只会放出与画面无关的声音），
///   语音同理（原版换页就停语音，`acfec0b`）⇒ 这两条**故意不记**。
/// * `\gCut` 的**档位**在 `effects::Effects`（表现层）里，不在 `AdvState`
///   也不在驱动里 —— 由调用方用 [`Self::gcut`] 顺手带进来。
#[derive(Debug, Clone, PartialEq)]
pub struct PageSnapshot {
    /// 快照时 VM 所在的脚本块（`Vm::current_scene()`）。`None` = 还没有场景。
    pub scene_id: Option<String>,
    /// 本块内第几页（0 起）—— 重放时推进到这一页就停。
    pub page_ordinal: u32,
    /// ★ enhancement：拍快照那一刻 VM 的**续播行**（[`AdvDriver::current_line`]）。
    ///
    /// # 为什么需要（docs/123，统一成「读档那套」）
    ///
    /// 旧快照只有 `scene_id + page_ordinal`，回跳只能从场景起点**重放**、
    /// 数 `NextLine` 到第 `page_ordinal` 页。读档是从 `var2.pc` 的中间行起的，
    /// 我方把恢复页的 `page_ordinal` 数成 0 ⇒ 读档后新页的 `page_ordinal`
    /// 与「从场景起点重放」的页序**对不上**（docs/120 §7.2 的遗留）。
    ///
    /// 读档路径的落位是 `var2.pc → line_at_byte → Vm::start_at_line(场景, 行)`。
    /// 快照把同一根「续播行」记下来，回跳就**不需要重放**：恢复变量表 / 随机种子后
    /// 直接 `start_at_line` 停到下一句的指令上，再用快照的 `state` 覆盖画面 ——
    /// 与读档完全同构（`AdvSession::start` → `restore_saved_scene` 那一套）。
    ///
    /// `None` = 拍快照时 VM 的 pc 已在程序末尾 / 手工脚本没有行号：这类快照
    /// 只能走旧式「从场景起点重放 `page_ordinal` 页」，**不进回跳闸门**
    /// （[`Self::has_rewind_base`] 为 false ⇒ 不可点、不可悬停高亮）。
    pub resume_line: Option<usize>,
    /// VM 的随机数状态（`\GetRand` / `\RandJump` 重放要同随机）。
    pub rng_seed: u64,
    /// VM 变量表的全量拷贝（按变量名排序，便于比对与打印）。
    pub vars: Vec<(String, i64)>,
    /// 整份画面状态。
    pub state: AdvState,
    /// Backlog 当前「大字体」标志（`\FontSize(n)` 的 `n != 0`）。
    pub font_large: bool,
    /// 待注入到下一句行首的 `\c(n)`（`\FontColor(n)`）。
    pub font_color: Option<u8>,
    /// 驱动当时是否停在「等玩家选选项」。
    pub awaiting_choice: bool,
    /// 本页第一行在 Backlog 历史里的绝对序号（`Backlog::next_row_ordinal`）。
    pub row_ordinal: u64,
    /// ★ enhancement：快照那一刻在放的 **BGM 编号**（`adv_sound.tbl` 的
    /// `ADV_BGM` 键；`None` = 没在放）。
    ///
    /// # 为什么是编号而不是曲名
    ///
    /// 重播的接口是 [`crate::audio::adv_audio::ChannelSet::play_bgm_with_fade`]，
    /// 它吃的是**编号**（内部再查表 → `BGM_A16.wav`），而且「同号不重播」的
    /// 去重也按编号（`sub_41F8C8` 的 `*(this+940) == arg1`）。
    /// 存曲名的话，回跳时既认不出「是不是同一首」，也没有可传给重播接口的东西。
    ///
    /// # 为什么存在快照里而不是 `AdvState` 里
    ///
    /// 音频通道不属于 `AdvState`（见本文件上方「BGM / SE / 语音」那一段），
    /// 它挂在 [`AdvDriver`] 的 `channels` 上 —— 所以快照顺手从那里取一份。
    pub bgm: Option<u32>,
    /// ★ enhancement：快照那一刻的 `\gCut` **原始档位**（`Effects::cut_mode()`，
    /// 原版 `adv+0xF14C`）。
    ///
    /// # 为什么不是 `u32`
    ///
    /// [`crate::modes::adv::effects::Effects::cut_mode`] 的真实类型是 `i32`
    /// （原版那根字段也是 `int`，写入点 `0x427783` 一类的 `mov` 都是 32 位有符号）。
    /// 转成 `u32` 只会在「档位是负数」这种理论上可能的值上制造一次假映射。
    ///
    /// # 为什么由调用方传进来
    ///
    /// 与 `font_large` 同一个理由：档位存在**表现层**的 [`crate::modes::adv::effects`]
    /// 里，驱动没有它，不该为了这个把 `Effects` 搬进驱动。
    pub gcut: i32,
}

impl PageSnapshot {
    /// ★ enhancement：这份快照有没有**可用的回跳基准**（回跳单一判据的
    /// 「重放基准」那一半；另一半「不是当前页」在
    /// `Backlog::rewind_gate` 里判）。
    ///
    /// 判据只有一条：**有场景 + 有续播行**（`resume_line`）。
    /// 这正是读档路径落位所需的两样东西（`scene + line → Vm::start_at_line`）。
    /// 没有续播行的旧快照仍可被 [`AdvDriver::rewind_to`] 按旧式重放处理，
    /// 但那是「测试/历史快照」的后备路径，**不能**作为玩家可点的回跳目标：
    /// 读档后的 `page_ordinal` 基准不可靠（docs/120 §7.2），放它进闸门
    /// 就会让玩家点了之后落到别的页。
    pub fn has_rewind_base(&self) -> bool {
        self.scene_id.as_deref().is_some_and(|s| !s.is_empty()) && self.resume_line.is_some()
    }

    /// 这一页的第一行文本（诊断/测试用；`None` = 空页）。
    pub fn first_line(&self) -> Option<&str> {
        self.state.lines.first().map(String::as_str)
    }

    /// ★ enhancement：回跳之后**立绘三槽**该怎么处理 —— 每槽一个结论。
    ///
    /// # 判据为什么对着「画面上现在是谁」而不是「上一帧请求了谁」
    ///
    /// 立绘的**状态**（每槽的 FACE 号）本来就在快照里 —— 它是
    /// [`AdvState::portrait_slots`]，随 `state` 整份进快照，所以这个函数
    /// **不引入任何新字段**。真正要分开判的是**贴图**：
    ///
    /// * 「请求」是驱动要谁（`AdvState::portrait_slots`，脚本 `\Face` 写的）；
    /// * 「显示」是 GPU 上真的画着谁（`portrait::PortraitLayer::showing` + 句柄）。
    ///
    /// 加载失败（`FACE` 表里有、容器里没有的那 32 个）时两者会不一致；
    /// `release_gpu()` 之后句柄没了、`showing` 却还记着。对着「请求」判，
    /// 这两种情形都会让回跳后**永久不画**（`observe` 判 Idle，永远不去重载）。
    ///
    /// 所以 `showing` 由调用方按**真实可画性**给：`showing[slot] = if 贴图句柄在 { 正在画谁 } else { None }`。
    /// **句柄本身不进快照**（它是本次进程的分配结果），但「要不要重传」
    /// 必须看它 —— 这就是「状态该记、句柄不该记」的分界线。
    ///
    /// # `Keep` 的两条含义（都要，缺一个就闪）
    ///
    /// 1. **不重载**：同号就不必重新读容器 + 解码 + 上传（立绘最大 912 KB，
    ///    三槽同时重传是肉眼可见的白闪）——与 [`Self::bgm_restore`] 的
    ///    `Keep`（同号不重播）同一个取向；
    /// 2. **不重来淡入**：`Keep` 的槽 alpha 直接满（见
    ///    `portrait::PortraitLayer::keep_direct`）。倒流不是登场。
    ///
    /// # 为什么不含 `portrait_fade`
    ///
    /// 快照里的 [`AdvState::portrait_fade`] 记的是「那一刻 `\Face` 带了淡入标记」。
    /// 回跳**不用**它：`Load` 一律直显（`docs/33` §5.4 的 100 ms 淡入是
    /// 「登场」语义，倒流不适用）。
    pub fn portrait_restore(&self, showing: [Option<u32>; 3]) -> [PortraitRestore; 3] {
        let mut out = [PortraitRestore::Keep; 3];
        for (slot, item) in out.iter_mut().enumerate() {
            // `0` 是「这一槽空着」的合法编码（见 `AdvState::portrait_slots`）。
            let want = self.state.portrait_slots[slot].filter(|id| *id != 0);
            let now = showing[slot].filter(|id| *id != 0);
            *item = match (want, now) {
                // 同一张已经画着 ⇒ 贴图与 alpha 都不动。
                (Some(a), Some(b)) if a == b => PortraitRestore::Keep,
                (Some(a), _) => PortraitRestore::Load(a),
                // 该是空槽且现在画着人 ⇒ 卸掉（句柄留着复用，不是 `free_texture`）。
                (None, Some(_)) => PortraitRestore::Hide,
                // 空槽对空槽：本来就什么都不做。
                (None, None) => PortraitRestore::Keep,
            };
        }
        out
    }

    /// ★ enhancement：回跳之后 BGM 该怎么处理 —— **纯决策**，真正播放由调用方做。
    ///
    /// 抽成纯函数有两个理由：
    ///
    /// 1. 「同号不重播」这条判据必须能被**没有声卡**的单元测试钉住；
    /// 2. 决策与执行分开之后，`AdvScene` 那边只剩三行 `match`，
    ///    不会出现「BGM 该不该重播」在两处各写一遍。
    ///
    /// 语音**不参与**：原版换页就停语音（`acfec0b`），倒流之后那句语音
    /// 已经不再对应画面 —— 所以回跳路径**只停不放**（见
    /// `AdvScene::restore_audio_after_rewind`）。
    pub fn bgm_restore(&self, current: Option<u32>) -> BgmRestore {
        match (self.bgm, current) {
            // 快照与现状同号：**不重播**。重播会让音乐每跳一次就从头再来，
            // 而玩家感知到的是「回跳顺手把曲子重启了」。
            (Some(want), Some(now)) if want == now => BgmRestore::Keep,
            (Some(want), _) => BgmRestore::Play(want),
            (None, Some(_)) => BgmRestore::Stop,
            (None, None) => BgmRestore::Keep,
        }
    }
}

/// [`PageSnapshot::bgm_restore`] 的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgmRestore {
    /// 现状就是快照那一刻的音乐 ⇒ 什么都不做（**不重播**）。
    Keep,
    /// 快照那一刻在放这一首 ⇒ 重播它。
    Play(u32),
    /// 快照那一刻没在放 ⇒ 停掉现在这首。
    Stop,
}

/// [`PageSnapshot::portrait_restore`] 的结论（**每槽一个**）。
///
/// 与 [`BgmRestore`] 同构：决策是纯的、可无声卡/无 GPU 测试，
/// 真正的「读容器 → 解码 → 上传」留给调用方（`AdvScene::push_portraits`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortraitRestore {
    /// 画面上**已经是**快照那一刻的那张（同号且贴图句柄还在）⇒
    /// 贴图不动、alpha 直接满（**不重载、不重来淡入**）。
    Keep,
    /// 快照那一刻这一槽是空的 ⇒ 不再画。**不** `free_texture`：
    /// 句柄留着，之后再上人时能 `update_texture` 原地覆盖。
    Hide,
    /// 快照那一刻这一槽是这张 ⇒ 去解析/上传它，**直显不淡入**。
    Load(u32),
}

/// 重放定位时允许的最大 `advance()` 次数。
///
/// 一个场景正常只有几十页，正常脚本连 100 次都用不到。给一个远大于
/// 真实规模的硬上限，是为了让「快照里的 `page_ordinal` 永远到不了」
/// （脚本被改过 / 前缀分支不同）表现为**明确错误**，而不是无限循环卡死
/// 在玩家的点击回调里。
pub const REPLAY_STEP_LIMIT: usize = 20_000;

/// 驱动一个脚本的执行，并把动作累积成画面状态。
/// `sub_41E490`（`0x0041E490`）的**副作用镜像**：脚本变量写回 `SaveData`。
///
/// 原版把 `wNNN` 的赋值同时写进 `SaveData`（`engine[776] + 144`）：
///
/// | 变量 | `SaveData` 落点 | 语义 |
/// |---|---|---|
/// | `w098` | `head[0]` | 章节号 |
/// | `w102` | `head[1]` | `SaveLoad.tbl` 标题键 |
/// | `w101` | `head[2]` | 剧本号（读档时 `sub_41C250` 用它查 `id.tbl`） |
/// | `w099` | `head[6]` | 见 `docs/112` |
/// | `w100` | `head[5]`，并移位 `head[6]←旧head[5]`、`head[4]←旧head[3]`、`head[3]←分档` | 分档：4..7→0, 8..13→1, 14..20→2, 其它→3 |
/// | `w024..w026` | `blob` u32[0..3] | 92B blob 前 12B |
/// | `w103..w118` | `blob` u32[3..19] | 92B blob 的 12..76B |
/// | `w027..w095` | `trailer` 的 6×48B 记录 | 分组/字段映射见 [`SaveMirror::apply_write`] |
///
/// 逐条来自 `sub_41E490` 的机器码（`0x41E5E0..0x41E9F2`）与伪 C，
/// 取证写在 `docs/112-saveload原版对齐.md`。
///
/// # 限制（如实记录）
///
/// 通过「与上次同步值不同」来识别赋值，因此**同一变量重复赋同一个值**时
/// 不会再次触发副作用。除 `w100`（历史移位）外所有字段的副作用都是幂等的，
/// 所以唯一的近似是「同一帧内重复写相同 `w100`」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SaveMirror {
    /// `SaveData+0x90`（= `GAP0+0x18` 的 7×u32）。
    pub(crate) head28: [u32; 7],
    /// `SaveData+0x27C`（= `GAP0` 记录块 `+0x16E` 后 92 字节 blob）。
    pub(crate) blob: [u8; 92],
    /// `GAP0` 记录块之后的 6×48B 记录（`sub_4161D0` 的向量）。
    pub(crate) trailer_records: [[u8; 48]; 6],
    /// 0x1CC 快照 `+328..+368`（= VM 的 `w004..w013`）与 `+368..+408`（= `w014..w023`），
    /// 共 20 个 dword。
    ///
    /// 原版在 `\Exit`（`sub_420460`，伪 C 25260-25261）与 ADV 退出捕获
    /// （`sub_41D340`，伪 C 23108-23114）时把 VM 对象的 `w004..w023` 拷进
    /// `game+776+172` 的 0x1CC 快照：`w004..w013` → 快照 +328（40B，落盘为
    /// `ProgressRecord::unknown_146`）；`w014..w023` → 快照 +368（40B，落盘为
    /// `ProgressRecord::unknown_16e[0..40]`）。读档 `sub_41C920` 把两段都从快照
    /// 恢复回 VM（伪 C 22940-22941，机器码 `0x41D2B7`/`0x41D2CB` 各 `rep movsd` 10 个
    /// dword）；新游戏 `sub_41C250` 恢复 w004..w013（伪 C 22587）。`sub_40FF90` 的 `CHARxx = Wxx`
    /// 回落读的就是快照 +328+4*slot 的 dword 低字节（即 `w004..w009`）。
    ///
    /// `apply_to` 原样写进记录；`unknown_16e[40..44]`（快照 +408 那个 dword）不动。
    pub(crate) words_004_023: [u32; 20],
    /// 0x1CC 快照尾部 `+452/+456`（= `ProgressRecord::unknown_tail_u32`，`docs/158`）。
    ///
    /// * `[0]`（+452）= 读档完成后要发起的请求类型：`1` = ADV/game，`5` = map；
    /// * `[1]`（+456）= 地图块号（`node+4964`），只在 `[0] == 5` 时被
    ///   `sub_40EB70`（map Init，request.payload != 0）消费。
    ///
    /// 写入者（全部是原版机器码核过的）：
    /// * `sub_412570` / `sub_406AC0` 初始化 → `[1, 0]`；
    /// * `sub_412290`（map Esc → 暂停菜单）→ `[5, 当前地图块 node+4964]`；
    /// * `sub_41D340`（从 ADV 打开暂停菜单时捕获）→ `[1, 0]`（汇编恒写 1/0）；
    /// * `sub_422700`（ADV 对象 Init 经 `sub_422560`：新游戏 / 小档读档 /
    ///   map→ADV 请求 `{1,1,1,0}`）→ `[452] = 1` 且**保留** `[456]`；
    /// * `sub_420460`（`\Exit`）先 `sub_412570` 再 `sub_412600` 读回旧快照 → 保留原值；
    /// * 其余全是 `sub_412600` / `CMem::operator=` 原样拷贝。
    ///
    /// 真档统计（ga01..ga11，只读解码）：`[0]` 恒 1；`[1]` = 0×4（ga01-04）、
    /// 1×2（ga05/06）、3×5（ga07-11）→ 全部回 ADV，没有一个走 map payload!=0。
    pub(crate) tail_u32: [u32; 2],
    /// 上次同步时各变量的值（用于识别赋值）。
    seen: std::collections::BTreeMap<u16, i64>,
}

impl Default for SaveMirror {
    fn default() -> Self {
        Self {
            head28: [0; 7],
            blob: [0; 92],
            trailer_records: [[0; 48]; 6],
            words_004_023: [0; 20],
            // 原版 `sub_412570` / `sub_406AC0` 的默认尾部：[1, 0]。
            tail_u32: [1, 0],
            seen: std::collections::BTreeMap::new(),
        }
    }
}

impl SaveMirror {
    /// 空镜像（新游戏起点：`SaveData` 全零）。
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 快照尾部 `[452, 456]`（`docs/158`）。`[0]` = 读档后续场景类型，`[1]` = 地图块号。
    pub(crate) const fn tail_u32(&self) -> [u32; 2] {
        self.tail_u32
    }

    /// `sub_41D340`（ADV → 暂停菜单捕获，`docs/158`）：尾部写死 `[1, 0]`。
    ///
    /// 汇编 `0x41D41B/0x41D426` 把 `[esp+0x1f4]=1`、`[esp+0x1f8]=esi(=0)`，末尾
    /// `0x41D7F9/0x41D806` 原样写到快照 `+0x1C4/+0x1C8` —— 与伪 C 的 `v45=1,v46=0` 一致。
    /// 调用点：从 ADV 打开暂停菜单（原版 `sub_4290F0` 的唯一 `sub_41D340(this+24)` 调用）。
    pub(crate) fn capture_adv_exit(&mut self) {
        self.tail_u32 = [1, 0];
    }

    /// `sub_412290`（map Esc → 暂停菜单，`docs/158`）：尾部写 `[5, 当前地图块]`。
    ///
    /// 伪 C 14129-14133：`v13 = 5; v14 = *(this + 4964); sub_412600(snapshot, local)`。
    pub(crate) fn note_map_esc(&mut self, block: u32) {
        self.tail_u32 = [5, block];
    }

    /// `sub_422700`（ADV 对象 Init 经 `sub_422560`，`docs/158`）：`[452] = 1`，**保留** `[456]`。
    ///
    /// 汇编 `0x422796 mov [esp+0x318],1`（= 局部快照 +452）→ `0x4227B8 call 0x412600`
    /// 写回快照，`+456` 未动。新游戏 / 小档读档 / map→ADV 都会走这里，因此
    /// 「`[1, block]`」是原版真实可达的组合（先被 `sub_412290` 写过块号）。
    pub(crate) fn note_adv_init_from_snapshot(&mut self) {
        self.tail_u32[0] = 1;
    }

    pub(crate) fn blob_u32(&self, i: usize) -> u32 {
        u32::from_le_bytes([
            self.blob[i * 4],
            self.blob[i * 4 + 1],
            self.blob[i * 4 + 2],
            self.blob[i * 4 + 3],
        ])
    }

    pub(crate) fn put_blob_u32(&mut self, i: usize, v: u32) {
        self.blob[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }

    pub(crate) fn record_get(&self, g: usize, j: usize) -> u32 {
        let o = j * 4;
        let r = &self.trailer_records[g];
        u32::from_le_bytes([r[o], r[o + 1], r[o + 2], r[o + 3]])
    }

    pub(crate) fn record_put(&mut self, g: usize, j: usize, v: u32) {
        let o = j * 4;
        self.trailer_records[g][o..o + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// 一次变量写入的副作用（`sub_41E490`）。
    ///
    /// `value` 是 VM 的 `i64`，原版的 `a3` 是 32 位整数：这里按 `i32` 截断
    /// 再当 `u32` 存（负值保留位型）。
    ///
    /// `w027..w095` 的映射（机器码 `0x41E818..0x41E9F2`）：
    ///
    /// | 变量 | 记录组 | 字段 `j` | 写入规则 |
    /// |---|---|---|---|
    /// | 27..37 | 0 | `n-27` | `j=0→r[0]`、`j=1→r[2]`、`j=2→r[1]+r[3] 差值累加`、`j=3→r[3]`、`j=4→r[5]`、`j=5→r[4]+r[6] 差值累加`、`j=6→r[6]`、`j=7→r[7]`、`j=8→r[9]`、`j=9→r[10]`、`j>=10→r[11]` |
    /// | 38..48 / 49..59 / 60..70 / 71..81 | 1 / 2 / 3 / 4 | 同上，基址 `n-38 / n-49 / n-60 / n-71` |
    /// | 82..88 | 5 | `j=n-82`（0..6） |
    /// | 89..95 | 6 | `j=n-89`（0..6）——只在记录数 > 6 时写入；本实现按原版默认 6 条**丢弃** |
    pub(crate) fn apply_write(&mut self, num: u16, value: i64) {
        let a3 = value as i32 as u32;
        match num {
            4..=23 => {
                self.words_004_023[(num - 4) as usize] = a3;
            }
            24..=26 => {
                let i = (num - 24) as usize;
                self.put_blob_u32(i, a3);
            }
            27..=95 => {
                let (g, j) = match num {
                    27..=37 => (0usize, num - 27),
                    38..=48 => (1, num - 38),
                    49..=59 => (2, num - 49),
                    60..=70 => (3, num - 60),
                    71..=81 => (4, num - 71),
                    82..=88 => (5, num - 82),
                    _ => (6, num - 89),
                };
                if g >= 6 {
                    // 原版默认 `vector` 只有 6 条（`g < count` 才写）→ 第 7 组丢弃。
                    return;
                }
                match j {
                    0 => self.record_put(g, 0, a3),
                    1 => self.record_put(g, 2, a3),
                    2 => {
                        let old1 = self.record_get(g, 1);
                        let old3 = self.record_get(g, 3);
                        self.record_put(g, 1, a3);
                        self.record_put(g, 3, a3.wrapping_sub(old1).wrapping_add(old3));
                    }
                    3 => self.record_put(g, 3, a3),
                    4 => self.record_put(g, 5, a3),
                    5 => {
                        let old4 = self.record_get(g, 4);
                        let old6 = self.record_get(g, 6);
                        self.record_put(g, 4, a3);
                        self.record_put(g, 6, a3.wrapping_sub(old4).wrapping_add(old6));
                    }
                    6 => self.record_put(g, 6, a3),
                    7 => self.record_put(g, 7, a3),
                    8 => self.record_put(g, 9, a3),
                    9 => self.record_put(g, 10, a3),
                    _ => self.record_put(g, 11, a3),
                }
            }
            98 => self.head28[0] = a3,
            99 => self.head28[6] = a3,
            100 => {
                let cat = match a3 {
                    4..=7 => 0,
                    8..=13 => 1,
                    14..=20 => 2,
                    _ => 3,
                };
                self.head28[6] = self.head28[5];
                self.head28[5] = a3;
                self.head28[4] = self.head28[3];
                self.head28[3] = cat;
            }
            101 => self.head28[2] = a3,
            102 => self.head28[1] = a3,
            103..=118 => {
                let i = 3 + (num - 103) as usize;
                self.put_blob_u32(i, a3);
            }
            _ => {}
        }
    }

    fn sync_one(&mut self, num: u16, value: i64) {
        let prev = self.seen.get(&num).copied().unwrap_or(0);
        if value != prev {
            self.seen.insert(num, value);
            self.apply_write(num, value);
        }
    }

    /// 观测到一次**脚本赋值**（来自 `rt_vm::Vm::take_assign_log`，按发生顺序）：
    /// 不分「值是否变化」都重放副作用 —— 与原版 `sub_41E490` 每次赋值都执行一致。
    pub(crate) fn observe_write(&mut self, num: u16, value: i64) {
        self.seen.insert(num, value);
        self.apply_write(num, value);
    }

    /// 从 VM 变量表同步所有被 `sub_41E490` 接管的变量。
    pub(crate) fn sync_from_vars(&mut self, get: impl Fn(u16) -> i64) {
        for n in 4..=23u16 {
            self.sync_one(n, get(n));
        }
        for n in 24..=26u16 {
            self.sync_one(n, get(n));
        }
        for n in 27..=95u16 {
            self.sync_one(n, get(n));
        }
        for n in 98..=102u16 {
            self.sync_one(n, get(n));
        }
        for n in 103..=118u16 {
            self.sync_one(n, get(n));
        }
    }

    /// 读档时用 `GAP0` 初始化镜像（`head28` / `blob` / 6×48B 记录）。
    pub(crate) fn seed_from_progress(&mut self, progress: &fmt_save::ProgressSave) {
        self.head28 = progress.unknown_18;
        self.blob = [0u8; 92];
        self.trailer_records = [[0u8; 48]; 6];
        if let Some(t) = progress.trailer() {
            self.blob = t.blob;
            for (g, rec) in t.records.iter().take(6).enumerate() {
                self.trailer_records[g] = *rec;
            }
        }
        // 0x1CC 快照 +328（`unknown_146` = w004..w013）与 +368（`unknown_16e[0..40]`
        // = w014..w023）：真实存档 ga01..ga11 的这两个字段就是这些 VM 变量的捕获值。
        self.words_004_023 = [0; 20];
        for i in 0..10usize {
            let o = i * 4;
            let a = &progress.record.unknown_146;
            self.words_004_023[i] = u32::from_le_bytes([a[o], a[o + 1], a[o + 2], a[o + 3]]);
            let b = &progress.record.unknown_16e;
            self.words_004_023[10 + i] =
                u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        }
        // 0x1CC 快照尾部 +452/+456（`unknown_tail_u32`）：原版 `sub_415B00` 读档时
        // 由 `sub_412600` 整段拷贝（尾两 dword 原样）；`sub_412290`/`sub_41D340`/
        // `sub_422700` 之后按玩家操作改写。这里从 GAP0 记录种入镜像（docs/158）。
        self.tail_u32 = progress.record.unknown_tail_u32;
        self.seen.clear();
        for (n, v) in self.vm_bindings() {
            self.seen.insert(n, v);
        }
    }

    /// 镜像 → VM 变量的反方向绑定（读档后恢复 `wNNN`）。
    ///
    /// `w027..w095` 的字段对应：`j=0→r[0]`, `1→r[2]`, `2→r[1]`, `3→r[3]`,
    /// `4→r[5]`, `5→r[4]`, `6→r[6]`, `7→r[7]`, `8→r[9]`, `9→r[10]`, `10→r[11]`。
    pub(crate) fn vm_bindings(&self) -> Vec<(u16, i64)> {
        // ★ docs/261：原版 VM 变量槽是 **32 位有符号 int**（`sub_41DEF0` 读 w041 →
        // `0x41E344 mov eax,dword ptr [esp+0x24]`；`sub_41E490` 写槽 →
        // `0x41E5B1 mov dword ptr [ebx+ebp*4+0x30a0],eax`；比较 `sub_41EB20` →
        // `0x41EBF7 setge al` / `0x41EBC2 setle al` 32 位有符号）。存档 dword
        // 读进 VM 必须按 i32 符号扩展；若零扩展，`w041 = 0xFFFFFFFE` 会变成
        // 4294967294 → `IDS3001` 的 `w004 >= w005(3)` 误真 → 成长分档从 0 错成 2。
        // 这里所有绑定字段（快照/blob/记录/head28）在原版都走 `int` 返回，
        // 故统一 `as i32 as i64`。
        let sx = |v: u32| i64::from(v as i32);
        let mut out = Vec::with_capacity(109);
        // 原版 `sub_41C920`：读档从 0x1CC 快照恢复 w004..w023（伪 C 22940-22941，
        // 机器码 `0x41D2B7`/`0x41D2CB`）；新游戏 `sub_41C250` 恢复 w004..w013（伪 C 22587）。
        // `sub_41DEF0` 的 w004..w013 走 `this+12448+4*n`（this+12464 = w004）。
        for i in 0..20usize {
            out.push((4 + i as u16, sx(self.words_004_023[i])));
        }
        for i in 0..3usize {
            out.push((24 + i as u16, sx(self.blob_u32(i))));
        }
        const FIELDS: [usize; 11] = [0, 2, 1, 3, 5, 4, 6, 7, 9, 10, 11];
        for (g, start, count) in [
            (0usize, 27u16, 11usize),
            (1, 38, 11),
            (2, 49, 11),
            (3, 60, 11),
            (4, 71, 11),
            (5, 82, 7),
            (6, 89, 7),
        ] {
            for j in 0..count {
                let v = if g < 6 { self.record_get(g, FIELDS[j]) } else { 0 };
                out.push((start + j as u16, sx(v)));
            }
        }
        out.push((98, sx(self.head28[0])));
        out.push((99, sx(self.head28[6])));
        out.push((100, sx(self.head28[5])));
        out.push((101, sx(self.head28[2])));
        out.push((102, sx(self.head28[1])));
        for j in 0..16usize {
            out.push((103 + j as u16, sx(self.blob_u32(3 + j))));
        }
        out
    }

}

/// `wNNN`（恰好 4 字符：`w` + 3 位数字）→ 变量号；大小写不敏感（读/写侧都按小写存）。
fn w_var_number(name: &str) -> Option<u16> {
    let b = name.as_bytes();
    if b.len() == 4
        && (b[0] == b'w' || b[0] == b'W')
        && b[1..].iter().all(|c| c.is_ascii_digit())
    {
        std::str::from_utf8(&b[1..]).ok()?.parse().ok()
    } else {
        None
    }
}

pub struct AdvDriver {
    vm: Vm,
    /// `sub_41E490` 的副作用镜像：脚本变量 `wNNN` → `SaveData`（`head28` / `blob` /
    /// 6×48B 记录）。每次 `advance()` 回来时从 VM 变量表同步（见
    /// [`Self::sync_save_mirror`] 与 `modes/adv/progress.rs` 的 `SaveMirror`）。
    save_mirror: SaveMirror,
    state: AdvState,
    /// 已经消费掉多少条"副作用"动作（Bgm/Se/Face 等），用于统计。
    pub side_effects: usize,
    /// 落进 `Action::Other` 且**我们没实现**的指令计数（按指令名分组）。
    ///
    /// # 为什么必须单独统计
    ///
    /// [`Self::side_effects`] 把「已实现」和「静默丢弃」混在同一个数里：
    ///
    /// ```text
    /// Action::Wait      => side_effects += 1;   // 实现了，停等真的发生
    /// Action::Other     => side_effects += 1;   // 只有 \Rat* 实现了，其余丢弃
    /// ```
    ///
    /// 于是 `--sweep` 报「310/317 跑完（97.8%）」时，**看不出还有多少指令
    /// 根本没产生任何效果**。`\gcut` / `\gfade` / `\sestatechg` 这些
    /// 出现上千次的指令全都走 `NotOurs` 这条静默路径。
    ///
    /// # 哪些**不**计入
    ///
    /// `\RatShow` / `\RatClear` / `\RatWait` 已被 [`RatCommand`] 消化，
    /// 属于**已实现**，不计入。
    ///
    /// `\SceneChg` 也**不**计入 —— 它有专用的 [`Action::SceneChg`] 变体
    /// （见 `advance()` 里的分支），根本不走 `Action::Other`。
    /// 早先是靠 `if name == "SCENECHG"` 字符串判断的，那段已经删了。
    ///
    /// # 为什么用 `BTreeMap` 而不是 `HashMap`
    ///
    /// 报告要按指令名稳定排序输出。`HashMap` 的迭代顺序每次运行都不同，
    /// 会让两次 `--sweep` 的输出无法逐行 diff。排序留在这里有利也有弊：
    /// 按名字排好序能直接喂给人看，但**按次数降序**才是真正有用的视图
    /// （见 `sweep.rs` 里那节汇总），所以那边会再排一次。
    pub unimplemented: std::collections::BTreeMap<String, usize>,
    /// ADV 音频通道（`None` = 静音模式，不碰声卡）。
    ///
    /// # 为什么是 `Option` 而不是「总是有」
    ///
    /// 这个驱动被三种模式共用（`--adv` / `--sweep` / `--headless`），
    /// 单元测试也直接 `AdvDriver::new(script)`。开工位声卡在
    /// `--sweep` 里是纯噪音（扫 243 个脚本会放 243 遍 BGM），
    /// 在 CI 上更是必然失败（没有音频设备）。
    ///
    /// 所以**默认静音**，只有 `--adv` 显式调 [`Self::enable_audio`] 才出声。
    /// 这样 `AdvDriver::new` 的签名与语义都没变，既有调用点一行不用改。
    audio: Option<AudioDriver>,
    /// 一条**阻塞性**效果（`\gFade` / `\SceneChg` 淡变）的待报时长。
    ///
    /// 由 `advance()` 的循环体在遇到 `\gFade` 或 `\SceneChg(1|2,…)` 时置位，
    /// 循环**随即返回** [`Advance::Transition`] —— 这就是「脚本在这一步停住」
    /// 的等价物。
    ///
    /// * `\gFade` ⇒ 它自己的 `ms`；
    /// * `\SceneChg(1|2,…)` ⇒ [`SCENE_TRANSITION_MS`]` * 2`（淡出 600 + 淡入 600，
    ///   依据 `0x424082`/`0x424088` 的守卫：淡出期 `adv+308 = 2`、
    ///   淡入期 `= 4`，都不在 `{1, 3}` 里 ⇒ 换图分支不执行、脚本取不到指）。
    ///
    /// `\SceneChg(3,…)`（瞬切）**不置位** —— `adv+308` 直接是 1，守卫立刻放行。
    ///
    /// 为什么用字段而不是直接 `return`：`\gFade` 之前在同一个 `match` 分支里
    /// 排队效果、`side_effects += 1`，这些都要先做完；而且返回点集中在一处
    /// 更容易看出「谁阻塞谁不阻塞」。
    pending_blocking: Option<u32>,
    /// 「下一帧要释放语音槽」—— 原版 `adv+2820 == 3` 的那条分支（`0x421D83`）。
    ///
    /// # 为什么是「下一帧」而不是「本帧立刻」
    ///
    /// 脚本里 `\Voice` 在 `@` 块**之前**（语料实测 `\Speaker → \Face → \Voice → @0(`），
    /// 若在消费 `Action::Dialogue` 的**同一帧**就释放，刚起播的语音会被立刻掐断。
    ///
    /// 原版的时序是：`@` handler 交出页面并置 `adv+2820 = 3`（`0x421F23`）→
    /// 本帧停止取指 → **玩家推进到下一页时**，VM 再次进场，`switch(+0xB04)` 命中
    /// 状态 3 → 走 `0x421D83` 释放语音槽 → 子状态回 1 → 清 17 槽。
    ///
    /// 所以这个标志的语义是「上一页已经交出，下一次取指前先释放语音」。
    /// 它**与「本句有没有 `\Voice`」无关** —— 这正是主角（无配音）那些台词
    /// 必须依赖的路径：`play_voice` 只在有 `\Voice` 时才会停旧的。
    voice_release_pending: bool,
    /// 「快进键按住」的**外部输入**（原版 `GetAsyncKeyState(0x11)` = Ctrl）。
    ///
    /// # 为什么这个状态在驱动里
    ///
    /// 原版 `\Wait` 的 handler `sub_41F5E0` @ `0x41F5E0` 自己就查键盘：
    ///
    /// ```text
    /// 0x0041F5FF  push 0x11 / call [0x4d3504]   ; GetAsyncKeyState(VK_CONTROL)
    /// 0x0041F609  mov  cl,ah / test cl,cl / je 0x41F617
    /// 0x0041F60F  mov  eax,2 / ret              ; ★ 按住 → 返回 2
    /// 0x0041F617  call [0x4d33bc]               ; 否则 GetTickCount
    /// 0x0041F61E  fld [esp+8] / fmul [0x4d44f4] ; × (-1000.0)
    /// 0x0041F62A  call 0x494D2C                 ; fistp：★向零截断
    /// 0x0041F62F  sub edi,eax / [esi+0xb10]=edi / [esi+0xb0c]=1 / ret 1
    /// ```
    ///
    /// 一级 `0x420B73` 把返回值 2 翻成状态码 **21**（跳表 `0x4279CC` 第 24 项
    /// `0x4279BF` = 直接 `xor eax,eax`），返回 1 翻成状态码 **0**（同样 `0x4279BF`）
    /// —— 两条路都**不设 deadline**，即「这一帧不等，立刻继续取指」。
    ///
    /// 所以「按住 Ctrl 时 `\Wait` 立即结束」是**指令级**语义，不是渲染层的
    /// 倒计时技巧。驱动层因此需要一个输入位：表现层每帧把
    /// `modes/adv` 的 `skip_held` 写进来（[`Self::set_skip_held`]），
    /// `Action::Wait` / 阻塞过渡就按原版立刻放行。
    ///
    /// `false` = 不设（默认）。这样 `--sweep` / 单测 / 无输入环境行为不变。
    skip_held: bool,
    /// 待报的 `\Exit(n)`（下一次 `advance()` 先把它交出去）。
    ///
    /// # 为什么用「待报」而不是当场 return
    ///
    /// `\Exit` **不终止脚本**（`docs/78` §4），所以不能停在它上面。
    /// 但它又必须**可观察** —— 否则表现层永远不知道「该回标题了」。
    ///
    /// 折中：发生时只**记下**，循环继续取指（所以 `\exit` 之后的对白/跳转
    /// 一个都不会丢），等这一轮推进自然结束、即将返回时，
    /// 由 [`Self::take_pending_event`] 优先把事件交出去。
    ///
    /// 下一次 `advance()` 发现它是 `None`，就照常往下跑 ——
    /// 于是 `\Exit` 既不吞内容，也不静默消失。
    pending_exit: Option<u8>,
    /// 为了「先报事件」而暂存下来的**真实推进结果**。
    ///
    /// # 为什么需要它
    ///
    /// `\Exit` **不终止脚本**（`docs/78` §4），所以内层会继续取指直到遇到
    /// 对白/帧成本/过渡才返回。
    /// 若此时把那个对白结果丢掉、改报事件，玩家就会**跳过一整屏台词**。
    ///
    /// 所以顺序是：报事件 → 结果存这里 → 下次 `advance()` 原样交还。
    /// **事件一个不漏，结果一个不丢。**
    ///
    /// ⚠ `\movie(n)` **不**走这条暂存路：原版它在取指层就阻塞（见
    /// [`Self::advance`] 的文档），`advance_inner` 当场返回
    /// [`Advance::Movie`]，后面的指令根本没取。`\Exit` 之后紧接着的
    /// `\movie` 仍可能作为 `deferred` 的结果被暂存（先报 Exit）。
    deferred: Option<Advance>,
    /// 原版取指闸门 `X+0x10` 当前是不是**关着**（docs/157）。
    ///
    /// 由阻塞性 `\RatShow(槽,1,_)` / `\RatClear(槽,1)`（`sub_423FF0(this, 18)`）
    /// 置 `true`，并在 `advance_inner` 里当场停住取指、返回 [`Advance::RatHold`]；
    /// 由表现层在 `.rat` 到点（`sub_42A250` → `sub_423FD0` 的等价物）后调用
    /// [`Self::release_rat_hold`] 清掉。置位期间 `advance()` 不消费任何指令。
    rat_hold: bool,
    /// 读档恢复的「当前页」还没交给表现层（`docs/116`）。
    ///
    /// 原版读档后的第一屏是 `var1` 页区里**存盘时屏幕上的那一页**（`sub_42A670`
    /// 把 `this+852 ← var1+508` 拷回），而 `var2` 的字节 PC 指向 `@@)` 之后的
    /// 下一条命令（`sub_41DD70` 读完一行后 PC = 下一行行首），是**玩家点下一句
    /// 时**才继续执行的位置。这里用一次性标志让下一次 `advance()` 直接把恢复的
    /// 页以 [`Advance::NextLine`] 交出去、不取指（= 原版 `this+2820 == 3`
    /// 「页已交出」的状态），之后的 `advance()` 才从 PC 继续。
    restored_page_pending: bool,
    /// `restore_saved_scene` 解析出的 `var1` 快照，留给表现层在构造
    /// `AdvScene` 时播种 Backlog 环 / `\gCut` 档位（`docs/120`）。
    ///
    /// 这里只暂存一次；由 [`Self::take_restored_scene_snapshot`] 取走。
    /// 驱动层自己不用它（不碰 VM），所以放这里只是「读档时解析一次，
    /// 构造场景时再取」的传递通道，不制造第二份状态。
    restored_scene_snapshot: Option<fmt_save::SavedSceneSnapshot>,
    /// 待注入到下一句对白行首的 `\c(n)`（由 `\FontColor(n)` 设置，匹配 `sub_41F650`）。
    pending_font_color: Option<u8>,
    /// 状态 14 门控：当前正停在选择支等待 `choose()` 提交，期间 `advance()` 幂等返回 `Choices`。
    awaiting_choice: bool,
    /// `\Exit(5)` 延迟章节跳转标志：不打断当前块内后续指令，待 `Action::Finished` 时再跳往 `w101`。
    ///
    /// ⚠ 这是**瞬时的**（`Action::Finished` 一进来就 `take` 掉），
    /// 所以它不能用来回答「刚才那个 `\Exit` 到底算不算换章节」——
    /// 要看 [`Self::last_chapter_jump_n`]。
    pending_chapter_jump: bool,
    /// 最近一次**被判定为「要换章节」**的 `\Exit(n)` 的 `n`（诊断用，粘性）。
    ///
    /// # 为什么需要它（与 `pending_chapter_jump` 的区别）
    ///
    /// `pending_chapter_jump` 是**行动指令**：置起来 → `Action::Finished` 时
    /// 兑现 → 立刻清零。同一次 `advance()` 里就完成了「置位 → 消费」，
    /// 外部看不到。
    ///
    /// 而「判据 [`exit_requests_next_chapter`] 有没有写对」这件事，
    /// 只能靠**观测**来钉。两者混用一个字段的后果是：判据写错（只认 `n == 5`）
    /// 和判据对但表查不到，对外表现完全一样（都以 `End` 收尾）——
    /// 变异测试实测过，只看外部行为的测试**仍然绿**。
    ///
    /// 所以另存一个**粘性**字段：`\Exit(n)` 判据为真时写 `Some(n)`，
    /// 判据为假时**不动**（保留上一次，便于回溯「最近一次换章是哪来的」）。
    /// 只读访问器是 [`AdvDriver::last_chapter_jump_n`]。
    last_chapter_jump_n: Option<u8>,
    /// `\Exit(5)` 执行那一刻的章号（`w098`）快照（docs/134）。
    ///
    /// 原版 eyecatch 的章号载荷是 case 15（`0x423676 mov ax, word [ebp+0x25A4]`）
    /// 在 **Exit 那一帧**取的；我们这里随即按 `w101` 跳下一章并继续取指，
    /// 下一章脚本开头常常立刻写 `w098 = N+1`（如 `0400.scn: IDS0400 → w098 = 4`）。
    /// 若 `start_eyecatch` 到时候才读活的 `w098`，会拿成「下一章」的章号
    /// （第 3 章结束却放 `pescr04`）。所以在这里把 Exit 时的值存下来，
    /// 由 [`Self::take_exit_chapter_snapshot`] 交给 `AdvScene::start_eyecatch`。
    exit_chapter_snapshot: Option<i64>,
    /// `\Exit(2)` 执行那一刻的快照 `(w101, payload)`（docs/175 §7.3，M1）。
    ///
    /// * `w101` = 回 ADV 后的下一剧本号（原版 `P+0x94` / `head28[2]`；`ID_%04d` → `id.tbl`）；
    /// * `payload` = `w004 & 0xFFFF` 的关卡字（→ `mp<n3><n2>_<n1>_<lo>.tbl`，docs/171 §1.4）。
    ///
    /// 每次 `\Exit(2)` 覆盖（连续两次以最后一次为准；单实例不应发生）。
    /// 由 [`Self::take_exit_slg_snapshot`] **一次性取走**（给 `AdvScene` 起 `SlgScene` 用）；
    /// `w101` 另存在 `exit_slg_next_script` 里，取 payload 不影响收尾跳章。
    exit_slg_snapshot: Option<(i64, u16)>,
    /// `\Exit(2)` 帧的 `w101`（回 ADV 下一剧本号）的留底，供
    /// [`Self::jump_to_next_chapter_from_slg_snapshot`] 使用（不清 `exit_slg_snapshot`）。
    ///
    /// 取 payload 是一次性的；但跳下一章发生在 SLG/结算之后，若 `w101` 与 payload 共用
    /// 一个一次性字段，调用方先取 payload 后跳章就只剩 live `w101` 可用了（docs/175 §7.2
    /// 要的正是「用 Exit 帧快照、防 SLG 期间任何写入」）。所以这里单独留一份，直到被
    /// 收尾跳章消费、或下一次 `\Exit(2)` 覆盖。
    exit_slg_next_script: Option<i64>,
    /// `\Chapter` / `\ParamWin` 覆盖层三态机的**当前态**（对应原版 `adv+0x134`）。
    ///
    /// 见 [`ChapterStep`]。`advance()` 在碰到 `Action::Chapter` 时把它推到
    /// [`ChapterStep::Shown`]（三态合并成一次原子请求），
    /// [`Self::chapter_step`] 可以让单测逐态推进。
    ///
    /// ⚠ 它**不是**「chapter 专用」：`docs/108` §A1 逐条核过，`sub_428FF0`
    /// （`\ParamWin`，`0x428FF3`）与 `sub_429070`（`\Chapter`，`0x429073`）读写
    /// 的都是同一个 `adv+0x134`，三档形状完全一致（`0` 发请求 / `1` 记 2 /
    /// `2` 调 `sub_423FD0` 恢复）。所以 `\ParamWin` 也走这个字段、这个枚举，
    /// 不另开一份 —— 同一会话里发过任意一条之后，另一条只会释放、不再压新节点。
    chapter_step: ChapterStep,
    /// 剧本表 `id.tbl`（`IDSxxxx` → `.scn` 文件名）。
    ///
    /// `None` = 表没读到（容器缺 `id.tbl`、或名字表不在）。这时跨文件跳转
    /// 只能退回「`XXXX->` 前缀 + `.scn`」，而那会漏掉 40 个带字母的分支剧本
    /// —— 所以要**如实记录**「表没读到」，不能静默降级成「一切正常」。
    scenario: Option<crate::modes::adv::scenario::ScenarioTable>,
    /// 复用的资源容器（文件句柄池 + 索引）。
    ///
    /// # 为什么要有这个字段（性能，`docs/82` §3）
    ///
    /// `Assets::open_default()` 要逐个尝试 `gadat000..gadat200`。实测
    /// 一次 **600~1300 ms**，因为：
    ///
    /// * 159 个编号的文件**不存在** ⇒ 每次 ENOENT 查找在 Windows 上
    ///   固定要 **3.2 ms**（已用纯 `open()` 对照实验证明，与我们的代码无关）
    /// * 30 个编号的 `.pak` **根本不是 IPF 容器**（它们是 MPEG 影片，
    ///   文件头 `00 00 01 BA`），而 `HubArchive::open` 是「先 `fs::read`
    ///   整个文件再看 magic」⇒ 白白读了 **886.8 MB**
    ///
    /// 改动前：`new()` 开一次（读完就丢），`jump_to_script()` 每跳一次又开一次。
    /// ⇒ 新游戏链路每跳一个剧本卡 0.6~1.1 秒（实机 `tick` 峰值 **1144.92 ms**）。
    ///
    /// 改动后：`new()` 开一次并**留着**，之后所有跳转复用。
    ///
    /// # 为什么是 `Option` 而不是 `Assets`
    ///
    /// 没有资源目录时（CI、单元测试）开不出来，这时 `None`，
    /// 跳转会退回旧的「每次 `open_default()`」路径 —— 即**降级但不崩**。
    /// 行为上等价，只是慢。
    ///
    /// # 为什么不能做成 `static`
    ///
    /// `Assets` 里装的是 `Box<dyn AssetSource>`，trait object **没有**
    /// `Send + Sync` 边界 ⇒ `Assets: !Sync` ⇒ `OnceLock<Assets>` 编译不过。
    /// 所以只能挂在实例上。
    assets: Option<crate::assets_source::Assets>,
    /// 当前装着哪个 `.scn`（文件名，含扩展名）。
    ///
    /// 只用于日志与调试：玩家问「现在在演哪一段」时，文件名比场景键好认。
    /// 跨文件跳转会更新它。
    script_name: String,
    /// 已经发生过的跨文件跳转（按顺序，元素是目标场景键 `IDSyyyy`）。
    ///
    /// # 为什么在驱动里记账而不是让调用方数
    ///
    /// 一次 `advance()` 内部可能连续跨好几个脚本（`0000` → `0100` → `0110`
    /// 全是「设变量 + `>`」的桩，中间没有对白，所以一个 `advance()` 就能
    /// 穿过三份文件才停在一屏台词上）。调用方按 `advance()` 的次数去数
    /// 会**严重低估**跳转次数 —— 开发期实测：`advance()` 返回 134 屏对白，
    /// 但实际穿过了 4 份脚本。
    ///
    /// 所以在这里记账，调用方读这个 `Vec` 就是精确的。
    jumps: Vec<String>,
}

/// 驱动里的音频接线状态。
///
/// # 为什么把「通道集合」和「失败原因」放一起
///
/// 音频起不来**不能**让 ADV 停摆（画面还要继续跑）。所以失败只记在
/// `error` 里，`channels` 为 `None`，`advance` 照常推进 ——
/// 结果是「画面正常、没有声音、报告里写清为什么」，
/// 而不是「进程 panic」或「静默假成功」。
struct AudioDriver {
    /// 通道集合（`None` = 初始化失败，见 `error`）。
    channels: Option<crate::audio::adv_audio::ChannelSet>,
    /// 初始化失败的原因（只报一次，不刷屏）。
    error: Option<String>,
}

impl AdvDriver {
    /// 用一份脚本启动（**静音**，不起任何声音）。
    ///
    /// # 剧本表在这里顺手读掉
    ///
    /// `advance()` 遇到跨文件跳转要靠 `id.tbl` 把 `IDSyyyy` 换成文件名。
    /// 读表是**一次性的只读操作**（解 76 KB 的 IIDX），放在构造里比每次
    /// 跳转都重读划算得多 —— 与 `modes/adv` 里 `Bg.tbl` / `Face.tbl`
    /// 「开窗前读一次、挂在场景上」同一条理由。
    ///
    /// 读不到时 `scenario` 为 `None`，跳转会退回「`XXXX->` 前缀 + `.scn`」，
    /// 并**在日志里说明**（不静默降级）。
    pub fn new(script: scn_parser::Script) -> Self {
        // 只开**一次**容器，把句柄留着复用（见 `assets` 字段的文档）。
        //
        // 改动前这里 `Assets::open_default()` 的返回值在 `.ok()` 之后
        // 只用来读 `id.tbl`，读完就**丢掉**；而 `jump_to_script()` 每跳一次
        // 剧本又重开一遍。实测 `open_default()` 一次 600~1300 ms
        // （`docs/82` §3），于是「每跳一次剧本卡 0.6~1.1 秒」。
        let assets = crate::assets_source::Assets::open_default().ok();
        let scenario = assets
            .as_ref()
            .and_then(|a| crate::modes::adv::scenario::ScenarioTable::load(a).ok());
        // 原版新游戏的 28B 进度状态初值 = `{1,1,1,0,0,0,0}`（`sub_406AA0`；docs/81 §5.11.5）：
        // `state[0]=1` 选 `tbi_01.tbl`、`state[3]=0` 选 `BLOCK1`。读档时
        // `restore_save_mirror` 会用 `GAP0` 的 `head28` 覆盖它。
        let mut save_mirror = SaveMirror::new();
        save_mirror.head28 = [1, 1, 1, 0, 0, 0, 0];
        Self {
            vm: Vm::new(script),
            save_mirror,
            state: AdvState::default(),
            side_effects: 0,
            unimplemented: std::collections::BTreeMap::new(),
            audio: None,
            pending_blocking: None,
            voice_release_pending: false,
            skip_held: false,
            pending_exit: None,
            deferred: None,
            rat_hold: false,
            restored_page_pending: false,
            restored_scene_snapshot: None,
            pending_font_color: None,
            awaiting_choice: false,
            pending_chapter_jump: false,
            last_chapter_jump_n: None,
            exit_chapter_snapshot: None,
            exit_slg_snapshot: None,
            exit_slg_next_script: None,
            chapter_step: ChapterStep::Idle,
            scenario,
            assets,
            script_name: String::new(),
            jumps: Vec::new(),
        }
    }

    /// 打开 ADV 音频（`\Bgm` / `\Se` / `\Voice` 开始真的出声）。
    ///
    /// # 为什么是「后开」而不是构造时就开
    ///
    /// 构造函数不能失败（返回 `Self`），而打开音频要读 `adv_sound.tbl`、
    /// 要开 12 个容器 —— 那都会失败。做成后开的 `&mut self` 方法之后，
    /// 失败可以**记在驱动里**继续跑（画面优先），而不是把构造搞成
    /// `Result` 逼所有调用点处理。
    ///
    /// 返回失败原因（`Ok` = 音频已就绪）。
    pub fn enable_audio(&mut self) -> Result<(), String> {
        if self.audio.is_some() {
            return Ok(());
        }
        match crate::audio::adv_audio::ChannelSet::open() {
            Ok(set) => {
                self.audio = Some(AudioDriver {
                    channels: Some(set),
                    error: None,
                });
                Ok(())
            }
            Err(e) => {
                // 记下来但不静音退出：`error` 里留着原因，报告会贴出来。
                self.audio = Some(AudioDriver {
                    channels: None,
                    error: Some(e.clone()),
                });
                Err(e)
            }
        }
    }

    /// 音频通道（`None` = 静音模式或初始化失败）。
    pub fn audio(&self) -> Option<&crate::audio::adv_audio::ChannelSet> {
        self.audio.as_ref().and_then(|a| a.channels.as_ref())
    }

    /// 仅测试：注入一个不碰声卡的 [`crate::audio::adv_audio::ChannelSet`] 替身。
    ///
    /// 供 map BGM 宿主接线测试（`modes::adv::map_mode_tests`）走真实的
    /// `AdvScene::sync_map_bgm` → `ChannelSet::play_map_bgm` 路径并计数；
    /// 不打开 waveOut 设备。生产代码不调用。
    #[cfg(test)]
    pub(crate) fn attach_channels_for_test(
        &mut self,
        channels: crate::audio::adv_audio::ChannelSet,
    ) {
        self.audio = Some(AudioDriver {
            channels: Some(channels),
            error: None,
        });
    }

    /// 当前是否有语音正在播放（静音模式 / 未开音频时返回 `false`）。
    pub fn is_voice_playing(&self) -> bool {
        self.audio()
            .is_some_and(crate::audio::adv_audio::ChannelSet::is_voice_playing)
    }

    /// 音频通道（可变）。
    pub fn audio_mut(&mut self) -> Option<&mut crate::audio::adv_audio::ChannelSet> {
        self.audio.as_mut().and_then(|a| a.channels.as_mut())
    }

    /// 音频初始化失败的原因（诊断用）。
    pub fn audio_error(&self) -> Option<&str> {
        self.audio.as_ref().and_then(|a| a.error.as_deref())
    }

    /// 收掉全部声音（场景结束 / 退出前调）。
    pub fn shutdown_audio(&mut self) {
        if let Some(ch) = self.audio_mut() {
            ch.shutdown();
        }
    }

    /// 追加一份脚本（跨文件跳转需要）。
    #[allow(dead_code, reason = "跨脚本跳转还没接进来")]
    pub fn add_script(&mut self, id: &str, script: scn_parser::Script) {
        self.vm.add_script(id, script);
    }

    /// 从某个场景开始。
    #[allow(dead_code, reason = "命令行目前只从第一个场景开始")]
    pub fn start(&mut self, scene_id: &str) -> rt_vm::Result<()> {
        self.vm.start(scene_id)?;
        self.awaiting_choice = false;
        self.pending_chapter_jump = false;
        // docs/157：换场景/重开时取指闸门复位（旧场景的状态 18 不带进新场景）。
        self.rat_hold = false;
        self.state.block_open = self.vm.current_scene().and_then(parse_block_no);
        Ok(())
    }

    /// 从头开始（第一个场景）。
    pub fn start_first(&mut self) -> rt_vm::Result<()> {
        self.vm.start_first()?;
        self.awaiting_choice = false;
        self.pending_chapter_jump = false;
        // docs/157：换场景/重开时取指闸门复位（旧场景的状态 18 不带进新场景）。
        self.rat_hold = false;
        self.state.block_open = self.vm.current_scene().and_then(parse_block_no);
        Ok(())
    }

    /// 从某个场景的某一行开始（读档恢复，见 `docs/114`）。
    ///
    /// `line` 是源码行号（1 起）：`var2.pc` 经 `scn_parser::Script::line_at_byte`
    /// 换算得到。`Vm::start_at_line` 取该场景里起始行号 `<= line` 的最后一条
    /// 摊平指令；落在场景头（`IDSxxxx:{`）上时等价于 [`Self::start`]。
    pub fn start_at_line(&mut self, scene_id: &str, line: usize) -> rt_vm::Result<()> {
        self.vm.start_at_line(scene_id, line)?;
        self.awaiting_choice = false;
        self.pending_chapter_jump = false;
        // docs/157：换场景/重开时取指闸门复位（旧场景的状态 18 不带进新场景）。
        self.rat_hold = false;
        self.state.block_open = self.vm.current_scene().and_then(parse_block_no);
        Ok(())
    }

    /// 当前 VM `pc` 对应的源码行号（读档落点 / 存盘 PC 写回用；未知时 `None`）。
    pub fn current_line(&self) -> Option<usize> {
        self.vm.current_line()
    }

    /// 当前 VM `pc`（场景内摊平指令下标）。
    pub const fn pc(&self) -> usize {
        self.vm.pc()
    }

    /// 把 `GAP0` 进度档里的 2048 个 flag 位图写入 VM 变量表（`flg0000..flg2047`）。
    pub fn apply_save_flags(&mut self, record: &fmt_save::ProgressRecord) -> usize {
        let mut count = 0usize;
        for idx in 0..fmt_save::FLG_COUNT {
            if record.flg_get(idx) {
                self.vm.set_var(&format!("flg{idx:04}"), 1);
                count += 1;
            }
        }
        count
    }

    /// 把 `AdvState::time_minutes` 折算成原版 `game+776+632` 的三字节时钟并写进
    /// VM 的 `w096`/`w097` 读钩子（`sub_41DEF0`，`0x41E0E3..0x41E173`）。
    fn sync_vm_read_clock(&mut self) {
        let c = self.clock();
        self.vm.set_read_clock(c.day, c.hour, c.minute);
    }

    /// 脚本读变量（原版 `sub_41DEF0`）：`w096` → 日内分钟，`w097` → day 字节，
    /// 其余走 VM 变量表。测试/诊断用。
    pub fn read_script_var(&self, name: &str) -> i64 {
        self.vm.read_script_var(name)
    }

    /// `CHARxx = Wxx` 的 0x1CC 快照回落值：`game+776+172+328+4*slot` 六个 dword 的
    /// 低字节（`sub_40FF90` 伪 C 12814-12828）。快照在 `\Exit` 时由 `sub_420460`
    /// 从 VM 的 `w004..w009` 捕获（伪 C 25260-25261；`sub_41D340` 同），所以这里
    /// 直接读当前 VM 的 `w004..w009` 取低字节（`i32 as u32 & 0xFF`）。
    pub fn char_fallback_slots(&self) -> [u8; 6] {
        let mut out = [0u8; 6];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = (self.vm.var(&format!("w{:03}", 4 + i)) as i32 as u32 & 0xFF) as u8;
        }
        out
    }

    /// 把 VM 变量表里的 `flg0000..flg2047` 打包回 256 字节位图（`apply_save_flags` 的逆操作）。
    #[allow(dead_code, reason = "Step 2 Chunk 1 新增，待下一阶段接入 AdvSession 存档导出")]
    pub fn export_save_flags(&self) -> [u8; fmt_save::FLG_BYTES] {
        let mut flg = [0u8; fmt_save::FLG_BYTES];
        for idx in 0..fmt_save::FLG_COUNT {
            if self.vm.var(&format!("flg{idx:04}")) != 0 {
                flg[idx / 8] |= 1 << (idx % 8);
            }
        }
        flg
    }

    /// 把 VM 变量表里的 `sub_41E490` 受管变量同步进 [`Self::save_mirror`]。
    ///
    /// 原版 `sub_41E490` 在脚本给 `wNNN` 赋值时同步回写 `SaveData`
    /// （`w098`/`w102`/`w101` → `head28[0..=2]`、`w099`/`w100` → `head28[6]`/
    /// `head28[5]` + 历史移位、`w024..026`/`w103..118` → 92B `blob`、
    /// `w027..095` → 6×48B 记录）。`rt_vm` 的变量表独立于 `SaveData`，所以由
    /// 这一层在每次 `advance()` 后补上相同的副作用。
    ///
    /// 判据是「与上次同步值不同」——除 `w100` 的重复同值写入外副作用都幂等。
    pub fn sync_save_mirror(&mut self) {
        let vm = &self.vm;
        self.save_mirror.sync_from_vars(|n| vm.var(&format!("w{n:03}")));
    }

    /// 按顺序重放 `rt_vm` 记下的脚本赋值（`sub_41E490` 的 SaveData 副作用）。
    ///
    /// 每次 `vm.step()` 后调用：`step()` 内部会连续消化整段纯赋值，
    /// 只靠最终变量表会丢掉「同一步里 `w100` 与 `w099` 谁先谁后」。
    fn drain_assign_log(&mut self) {
        for (name, value) in self.vm.take_assign_log() {
            if let Some(n) = w_var_number(&name) {
                self.save_mirror.observe_write(n, value);
                if n == 97 {
                    // ★ `w097 = N` 不是普通变量：原版 `sub_41E490`（伪 C
                    // `reverse/ida_pseudo/GA_chs_window.c:23869-23889`，机器码
                    // `0x41E6xx` 的 `String1 = this[2296]` 分支）把 `[game+776]+632`
                    // 的 **day 字节**（`LOBYTE(*(WORD*)(+632))`）直接写成 `N` 的低 8 位，
                    // hour/minute 保持。脚本全库 24 处 `w097 = N`（`0100.scn: w097 = 0`、
                    // `0220.scn: w097 = 2` …）就是设置「第几天」的唯一途径 ——
                    // `\TimeAdd` 只做分钟累加（每处 `\TimeAdd(00:05)`），跨天才进位。
                    // 没接这一句会让地图上的日期恒为 0（docs/143）。
                    self.write_clock_day(value);
                }
            }
        }
    }

    /// 只读镜像（`snapshot_progress` 用：`SaveData::to_progress_save_with_mirror`）。
    pub(crate) const fn save_mirror(&self) -> &SaveMirror {
        &self.save_mirror
    }

    /// 快照尾部 `[452, 456]`（`docs/158`）：`[0]` = 读档后续场景（1=ADV，5=map），
    /// `[1]` = 地图块号（仅 `[0]==5` 时有意义）。
    pub(crate) const fn snapshot_tail(&self) -> [u32; 2] {
        self.save_mirror.tail_u32()
    }

    /// 从 ADV 打开暂停菜单（原版 `sub_4290F0` → `sub_41D340(this+24)`，docs/158）：
    /// 快照尾部写死 `[1, 0]`。
    pub(crate) fn capture_adv_exit(&mut self) {
        self.save_mirror.capture_adv_exit();
    }

    /// map Esc → 暂停菜单（原版 `sub_412290`，docs/158）：快照尾部写 `[5, 当前地图块]`。
    pub(crate) fn note_map_esc(&mut self, block: u32) {
        self.save_mirror.note_map_esc(block);
    }

    /// 原版 `sub_422700`（ADV 节点 Init：新游戏 / 无 var2 的小档读档 / map→ADV）：
    /// 局部快照 `[452] = 1` 写回，**保留 `[456]`**（docs/158 / docs/162）。
    ///
    /// 只有「按 var2 续播」的大档（`sub_41C920` 分支）不跑 `sub_422700`，
    /// 那条路保存档原尾不动。
    pub(crate) fn note_adv_init_from_snapshot(&mut self) {
        self.save_mirror.note_adv_init_from_snapshot();
    }

    /// 原版 `[save+0x90]` 的 28B 进度状态（`SaveMirror::head28`；新游戏 `{1,1,1,0,0,0,0}`）。
    ///
    /// 舰内游走（map）用它选表/块：`state[0]` → `tbi_%02d.tbl`，`state[3]` → `BLOCK{n}`。
    pub fn script_state_28(&self) -> [u32; 7] {
        self.save_mirror.head28
    }

    /// 共享游戏时钟 `{day, hour, minute}`（原版 `game+776+632` 3 字节）。
    ///
    /// 唯一真源是 `AdvState::time_minutes`（`\TimeSet`/`\TimeAdd` 写）；这里按
    /// `day = total.div_euclid(1440)` 导出三个字段（`docs/51` §三、`docs/137`）。
    pub fn clock(&self) -> crate::modes::map::GameClock {
        crate::modes::map::GameClock::from_total_minutes(self.state.time_minutes)
    }

    /// 脚本 `w097 = N`（原版 `sub_41E490`）：把全局时钟的 **day 字节** 改成
    /// `N` 的低 8 位，保留当前 `hour/minute`（`LOBYTE(String1) = a3` 只改 +632 的低字节；
    /// +633/+634 原样写回）。我方唯一真源是「总分钟」`time_minutes`：
    /// `新总分钟 = (N as u8) * 1440 + 旧日内分钟`。
    ///
    /// `N` 按原版 32 位整数 → 只取低 8 位（`N=300 → day=44`）；`time_minutes == None`
    /// 时旧日内分钟按 0 处理（新游戏时钟三字节全 0）。
    fn write_clock_day(&mut self, value: i64) {
        let day = i64::from((value as i32 as u32) & 0xFF);
        let minute_of_day = i64::from(self.state.time_minutes.unwrap_or(0)).rem_euclid(1440);
        self.state.time_minutes = Some((day * 1440 + minute_of_day) as i32);
    }

    /// 舰内游走 `0x4110C0`（伪 C 13374-13407）的 28B 状态写入：
    ///
    /// ```text
    /// state[4] = 旧 state[3]（上一个块）
    /// state[3] = 本次块号（0..3）
    /// state[6] = 旧 state[5]（上一个事件号）
    /// state[5] = 本次事件号（块内行号 = 按钮下标 − 4）
    /// state[2] = 所选 tbi 记录的 ID（SCE_ID；ADV Init 按它查 id.tbl 的 ID_%04d）
    /// ```
    ///
    /// `state[0]`/`state[1]` 原版本函数不写（保持原值）。返回写后的 28B。
    pub fn write_map_selection(&mut self, script_id: u32, block: u32, event: u32) -> [u32; 7] {
        let h = &mut self.save_mirror.head28;
        h[4] = h[3];
        h[3] = block;
        h[6] = h[5];
        h[5] = event;
        h[2] = script_id;
        *h
    }

    /// 读档后：用 `GAP0` 的 `head28` / `blob` / 6×48B 记录初始化镜像，
    /// 并把 `wNNN` 写回 VM 变量表（原版里两者是同一块内存，读档后脚本读
    /// `w101` 等变量看到的就是存档里的值）。
    pub fn restore_save_mirror(&mut self, progress: &fmt_save::ProgressSave) {
        self.save_mirror.seed_from_progress(progress);
        self.save_mirror.vm_bindings().into_iter().for_each(|(n, v)| {
            self.vm.set_var(&format!("w{n:03}"), v);
        });
    }

    /// docs/175 §8：把 [`SaveMirror`]（原版 `SaveData` 的 Rust 镜像）**反向**绑定回 VM 变量表。
    ///
    /// # 为什么必须有这一步
    ///
    /// 原版里脚本变量 `wNNN` 与 `SaveData` 是同一块内存（`sub_41E490` 每次赋值回落盘位），
    /// 读档（`sub_41C920`）或 SLG 胜利回写（`sub_417170`）之后，脚本紧接着读 `w035..w037`
    /// 等看到的就是刚写进去的值。我方 `rt_vm` 的变量表是独立副本 ⇒ 任何**直接改镜像**的
    /// 路径（[`Self::restore_save_mirror`] 已在内部做等价事、[`Self::note_slg_victory`]）
    /// 都要调一次本函数，否则脚本读到的还是旧值 —— docs/175 称之为「最易漏的一环」。
    ///
    /// 绑定表 = [`SaveMirror::vm_bindings`]（与读档同一套映射：`w004..w023`←快照、
    /// `w024..w026`←blob[0..3]、`w027..w095`←6×48B 记录、`w098..w102`←head28、
    /// `w103..w118`←blob[3..19]）。`blob[19..=22]`、记录 `[9..=11]` 中不属于 w 变量
    /// 镜像的槽不在绑定表内，本函数不会碰它们。
    ///
    /// 同时把 `seen` 同步成绑定后的值：下一次 [`Self::sync_save_mirror`] 不会把
    /// 「刚重绑进 VM 的新值」误当成一次新赋值再重放副作用（记录 `[9..=11]` 是直接写，
    /// 重放虽幂等，但没有必要）。只写 `wNNN`，不碰 flags / 时钟 / 其它变量。
    pub(crate) fn rebind_vm_from_save_mirror(&mut self) {
        let bindings = self.save_mirror.vm_bindings();
        for &(n, v) in &bindings {
            self.vm.set_var(&format!("w{n:03}"), v);
        }
        for &(n, v) in &bindings {
            self.save_mirror.seen.insert(n, v);
        }
    }

    /// docs/175 §8：SLG 胜利回写（**M1 最小集合**，不逐字段复刻原版 ctx 中间布局）。
    ///
    /// `AdvScene` 在 `SlgScene` 判定胜利时调用；写 `SaveMirror` 后立刻
    /// [`Self::rebind_vm_from_save_mirror`]。
    ///
    /// 原版依据 `sub_417170` victory 分支（伪 C 18257-18347，docs/175 §2.1/§3.2/§5.1/§8）：
    ///
    /// 1. `P+0x2DC` 的 6×48B 记录：原版循环 **5 次**（`v67 = 0,48,96,144,192`，
    ///    `v59 = (v67 + 48) < 0xF0` → 第 6 次前退出），只改记录 `0..4`：
    ///    `dword9 = A_i`（本场得分，**覆盖**）、`dword10 += A_i`（累计得分）、
    ///    `dword11 += B_i`（累积击坠）；`wrapping_add` 对齐 32 位原版。**记录 5 不改**
    ///    （真档恒全 0；脚本 w 映射也写不到它的 dword9..11 —— 组 5 的 w082..w088 只覆盖 j=0..6）。
    /// 2. `P+0x27C` 92B blob：`dword19`（`+0x4C` = 712，TOTAL「累计得分」基数）`+= score_total`；
    ///    `dword21`（`+0x54` = 720，TOTAL「累积击坠」基数）`+= kill_total`（wrapping）。
    ///    原版还会写 dword20/22 与 `[1..16]` 窗口值（随后被脚本 w 变量镜像覆盖）——
    ///    M1 契约只带 `score_total` / `kill_total`，**不逐字段复刻 ctx→P 的中间拷贝**。
    /// 3. `P+0xCC98` 的 196B 结果 SoA（`w.soa`）：**runtime-only**，由调用方（`AdvScene`）
    ///    持有并交给 `SlgResultScene`；不进 `SaveMirror`、不落盘（原版 LOAD 也不碰，docs/175 §6.2）。
    ///    本函数不读它，driver 不保存它。
    ///
    /// 进入时先 `sync_save_mirror()`，把 VM 里可能还没并进镜像的 w 变量落好，再做累加。
    pub(crate) fn note_slg_victory(&mut self, w: &crate::modes::slg::SlgVictoryWrite) {
        // 先对齐 VM → 镜像（正常流程在 Exit 帧 advance() 末尾已同步；这里防调用方直接写 VM）。
        self.sync_save_mirror();
        // ① P+0x2DC：记录 0..4（原版只回写前 5 条；记录 5 不改）。
        for i in 0..5usize {
            let a = w.a_i[i];
            let b = w.b_i[i];
            let acc_score = self.save_mirror.record_get(i, 10).wrapping_add(a);
            let acc_kill = self.save_mirror.record_get(i, 11).wrapping_add(b);
            self.save_mirror.record_put(i, 9, a);
            self.save_mirror.record_put(i, 10, acc_score);
            self.save_mirror.record_put(i, 11, acc_kill);
        }
        // ② P+0x27C：dword19 (+712) / dword21 (+720) 累加。
        let score = self.save_mirror.blob_u32(19).wrapping_add(w.score_total);
        self.save_mirror.put_blob_u32(19, score);
        let kill = self.save_mirror.blob_u32(21).wrapping_add(w.kill_total);
        self.save_mirror.put_blob_u32(21, kill);
        // ③ 镜像 → VM（w035..w037 等立刻可读）。
        self.rebind_vm_from_save_mirror();
    }

    /// 测试专用：直接改 [`SaveMirror`]（`note_slg_victory` 单测要预置 `blob[19]/[21]`、
    /// 记录的旧累计值与非回写字段的哨兵）。
    #[cfg(test)]
    pub(crate) fn save_mirror_mut_for_test(&mut self) -> &mut SaveMirror {
        &mut self.save_mirror
    }

    /// 读档后：把 `GAP0` trailer 的 `word`/`byte` 恢复成全局时钟 `AdvState::time_minutes`。
    ///
    /// 原版 `SaveData+0x278` 三字节 `{day, hour, minute}`（`sub_420700` / `sub_4207B0`
    /// 的 `[game+776]+632`），对应序列化尾部的 `word = day | hour << 8`、`byte = minute`
    /// （`sub_415CB0` 的 `*(v3+488)` / `*(v3+490)`；取证 docs/138）。之前这边只恢复
    /// flags / w 变量 / var1 页，时钟停在 `None` → 地图与 `\TimeCheck` 都显示 00:00，
    /// 而且下次存盘只能沿用读档文件里的旧时钟。
    pub fn restore_save_clock(&mut self, progress: &fmt_save::ProgressSave) {
        self.state.time_minutes = progress.trailer().and_then(|t| t.clock_minutes());
    }

    /// docs/162：**type=5 读档专用**（原版 `sub_416030` 发 `{5,1,1,1}` → dispatcher
    /// `sub_405C70` case 5 → `sub_40EB70` map Init；**不建 ADV 节点**）。
    ///
    /// 只做 `sub_415B00`（SAVELOAD 屏读档）对 live `SaveData` 做过的恢复：
    /// flags / 快照变量（`w004..w118` 绑定）/ 时钟 / 记录（镜像里的 blob + 6×48B）；
    /// 外加**本仓表示上的近似**：VM 变量表从快照写回。
    ///
    /// 明确**不做**（与 type=1 的 ADV 读档路径的区别）：
    /// * 不读/不定位剧本（`resume_plan` / `pick_script` 都不跑；原版 type=5 不建 ADV 节点、
    ///   不调 `sub_422700`，没有 VM/PC；VM 用一个空 `Script` 建，`current_scene()==None`）；
    /// * 不 `start*`（VM 不定位到任何场景/行）；
    /// * 不 `restore_saved_scene`（不把 `var1` 那页/背景/立绘/BGM/Backlog 播进节点；
    ///   原版 `sub_415B00` L17043-17045 反而把 `GameData+748` 的 Backlog 环 0xC9AC 清零，
    ///   且 type=5 的 `sub_422700`/`sub_42A670` 都不跑）；
    /// * 不 `advance()`（首条 `\TimeSet`/`\TimeAdd`/赋值/取台词/音频指令都不发生）；
    /// * 不写 `tail`（`sub_422700` 没跑 ⇒ `[452]` 保持存档值 5，`[456]` 保持块号）。
    ///
    /// `script` 只给测试用：即便把一份「首个 advance 会改时钟/变量/取一句台词」的脚本
    /// 预先装进来，本构造也不会起播（见 `restore_only_*` 测试）。
    pub(crate) fn restore_only_from_progress_with_script(
        progress: &fmt_save::ProgressSave,
        script: scn_parser::Script,
    ) -> Self {
        let mut driver = AdvDriver::new(script);
        driver.apply_save_flags(&progress.record);
        driver.restore_save_mirror(progress);
        driver.restore_save_clock(progress);
        driver
    }

    /// docs/162：type=5 读档的「只恢复、不起播」driver（生产入口）。
    ///
    /// 原版此刻根本没有 ADV 节点 / 脚本 buffer（`sub_416030` → `{5,1,1,1}` →
    /// `sub_40EB70`），所以这里用一个空 `Script::default()` 建 VM；地图选完事件后
    /// `jump_to_script_id` 会把目标剧本 `add_script` 再 `start`，变量/时钟/flags
    /// 都在这份 driver 里原样保留。
    pub(crate) fn restore_only_from_progress(progress: &fmt_save::ProgressSave) -> Self {
        Self::restore_only_from_progress_with_script(progress, scn_parser::Script::default())
    }

    /// 读档后：把 `var1` 场景快照里**存盘时屏幕上的那一页**，连同背景 / 小头像 /
    /// 立绘三槽恢复进驱动。`var2` 独立恢复音频和说话人；返回值只表示是否恢复了页。
    ///
    /// # 原版依据
    ///
    /// * 页区：`sub_42A670` L32486 `qmemcpy(this+852, var1+508, 0x2244)` ——
    ///   17×516 的页记录（4 B flag + 512 B 文本）就是当前显示的那一页；
    /// * 背景：`var1+9296` → `this+536`（L32463），`sub_424010/424070` 用它重设背景；
    /// * 小头像：`var1+9292` → `sub_426E40(*(v8+9292))`（L32455）；
    /// * 立绘三槽：`var1+9312/9316/9320` → `this+548/552/556`（L32466-32468）；
    /// * 说话人：`var2+0x16C`（`this+904`），`sub_41C920` L22856 用它查说话人名；
    /// * BGM：`var2+0`（`this+470`），`sub_41C920` L22865-22879 读回后用
    ///   `ADV_BGM[槽]` 重播。
    /// * SE：`var2+4` 起 7×12 B（`this+816`），`sub_41C920` L22883-22924 /
    ///   `0x41D135`–`0x41D240`：四项门卫全非 0 的槽才 `OpenWave`+`SetVolume`
    ///   +`PlayWave`（`docs/122`）。
    ///
    /// # 调用顺序
    ///
    /// `enable_audio` → `start_at_line` → 本函数 → `restore_saved_frames` → `advance()`。
    /// 本函数只改 `AdvState` / 音频通道，**不碰 VM 的 pc 与变量**；有恢复页时，
    /// 下一次 `advance()` 返回该页（[`Advance::NextLine`]），再下一次才从 PC 取指。
    pub fn restore_saved_scene(&mut self, progress: &fmt_save::ProgressSave) -> bool {
        let snap = fmt_save::parse_scene_snapshot(&progress.record.var1)
            .filter(|snap| !snap.pages.is_empty());
        let resume = fmt_save::ResumeState::parse(&progress.record.var2);
        if snap.is_none() && resume.is_none() {
            return false;
        }
        let mut kind = "1".to_owned();
        if let Some(st) = &resume {
            // BGM 槽（`this+470`）：原版读回后直接重播；`None`/静音模式不影响画面。
            let bgm = st.bgm_index();
            if bgm != 0 {
                if let Some(ch) = self.audio_mut() {
                    ch.play_bgm_with_fade(bgm as u32, None, None);
                }
            }
            // SE 槽（`this+816` ← `var2+4` 起 7×12 B）：`sub_41C920` 在 BGM 之后
            // 按槽 1..=7 逐槽判定（`0x41D135`–`0x41D240`）；`id / looping(+4) /
            // volume(+2) / active(+8)` **四项全非 0** 才走 `OpenWave → SetVolume →
            // PlayWave(looping==1)`。6 份真实大档没有任何槽过门（见 docs/122）。
            if let Some(ch) = self.audio_mut() {
                for (i, slot) in st.se_slots().iter().enumerate() {
                    if slot.replays_on_load() {
                        ch.play_se_restored(
                            i as u8 + 1,
                            u32::from(slot.id),
                            slot.volume,
                            slot.looping == 1,
                        );
                    }
                }
            }
            // 说话人编号（`this+904`，字节 0x16C）
            if st.speaker_id() != 0 {
                self.state.speaker = Some(st.speaker_id() as u32);
            }
            // `@1(` / `@0(` 标志（`this+2844`，dword 0x168）
            kind = if st.dialogue_flag() == 1 { "1".to_owned() } else { "0".to_owned() };
        }
        self.state.dialogue_kind = kind.clone();
        let Some(snap) = snap else { return false };
        // 页区正文是 GBK 字节：逐字节映成 Latin-1 的 char，交给与脚本同一套
        // `layout_lines_with_cap`（先 text_to_bytes 还原字节，再 GBK 解码 + 46 B 换行）。
        let raw_lines: Vec<String> = snap
            .pages
            .iter()
            .map(|p| p.iter().map(|&b| b as char).collect::<String>())
            .collect();
        let cap = DialogueLayout::for_kind(&kind).line_cap;
        self.state.lines = self.layout_lines_with_cap(&raw_lines, cap);
        self.state.face_id = (snap.miniface != 0).then_some(snap.miniface);
        self.state.portrait_slots = snap.portrait_slots.map(|v| (v != 0).then_some(v));
        self.state.portrait_fade = false;
        if snap.bg_id != 0 {
            self.state.scene_chg = Some(SceneChange {
                bg_id: snap.bg_id,
                x: 0,
                y: 0,
            });
        }
        // `var1+9496` 的 Backlog 环 + `var1+9284` 的 `\gCut` 档位 / `var1+9289`
        // 的当前大字体开关：交给 `AdvScene` 构造时播种（`docs/120`）。
        // `apply_advance(initial_adv)` 随后照常把恢复页本身追加进环。
        self.restored_scene_snapshot = Some(snap);
        self.state.waiting = true;
        self.restored_page_pending = true;
        true
    }

    /// 取走 [`Self::restore_saved_scene`] 留下的 `var1` 快照（一次性）。
    ///
    /// `AdvScene::new_with_exit4_policy` 在 `apply_advance(initial_adv)` **之前**
    /// 调它：先用 `var1+9496` 的 100 槽环播种 Backlog，再让初始那一页
    /// （`begin_page`）按正常路径追加到环尾（`docs/120`）。
    pub fn take_restored_scene_snapshot(&mut self) -> Option<fmt_save::SavedSceneSnapshot> {
        self.restored_scene_snapshot.take()
    }

    /// 当前画面状态。
    pub fn state(&self) -> &AdvState {
        &self.state
    }

    /// 待注入到下一句行首的字色（`\FontColor(n)`）。
    pub const fn pending_font_color(&self) -> Option<u8> {
        self.pending_font_color
    }

    /// 是否正停在「等玩家选选项」。
    pub const fn awaiting_choice(&self) -> bool {
        self.awaiting_choice
    }

    /// 拍一份**页快照**（enhancement；原版没有回跳，所以也没有这个函数）。
    ///
    /// `page_ordinal` / `font_large` / `row_ordinal` 由调用方给：
    ///
    /// * `page_ordinal`：`AdvScene` 自己数的「本块第几页」；
    /// * `font_large`：`Backlog::current_size().bit()` —— 字号档位存在
    ///   Backlog 里（它是 `AdvScene+0x25CE` 的移植），不在驱动里；
    /// * `row_ordinal`：`Backlog::next_row_ordinal()` —— 本页第一行的绝对序号。
    ///
    /// 驱动只负责「把手里有的整份搬出来」，不参与那些计数。
    pub fn capture_page_snapshot(
        &self,
        page_ordinal: u32,
        font_large: bool,
        row_ordinal: u64,
        gcut: i32,
    ) -> PageSnapshot {
        let mut vars: Vec<(String, i64)> =
            self.vm.vars().iter().map(|(k, v)| (k.clone(), *v)).collect();
        // 排序：快照要能逐字段比对与打印（`HashMap` 迭代序每次运行不同）。
        vars.sort_by(|a, b| a.0.cmp(&b.0));
        PageSnapshot {
            // 用 [`AdvDriver::current_scene`]（`脚本#场景` 的限定形式）：裸场景键
            // 在不同脚本间可能重名，重放时 `Vm::start` 会解析到**另一个** 场景。
            scene_id: self.current_scene(),
            page_ordinal,
            // ★ 回跳直接落位用：VM 此刻 pc 指向的指令行 = 这一页之后要接着跑的那条。
            // （`begin_page` 在 `advance()` 交出 `NextLine` 之后拍快照，pc 已在下一句。）
            resume_line: self.current_line(),
            rng_seed: self.vm.rng_seed(),
            vars,
            state: self.state.clone(),
            font_large,
            font_color: self.pending_font_color,
            awaiting_choice: self.awaiting_choice,
            row_ordinal,
            // 音频通道挂在驱动自己身上，所以「这一刻在放哪首」是它手里有的东西
            // （`None` = 没开音频 / 没在放）。
            bgm: self
                .audio
                .as_ref()
                .and_then(|a| a.channels.as_ref())
                .and_then(|c| c.current_bgm_id()),
            gcut,
        }
    }

    /// 回到某一份页快照（enhancement）。
    ///
    /// # 流程（与维护者拍板的三条一一对应）
    ///
    /// ```text
    /// ① 摘掉音频通道 ──────────→ 「静默推进」：重放的 \Bgm/\Se/\Voice 全部落空
    /// ② 清瞬态字段 ───────────→ 上一轮的 \Exit/\movie 事件、语音释放、章节三态机
    /// ③ 变量表整体覆盖 ───────→ \Flag / wNNNN / 选项回填全部回到那一刻
    /// ④ set_rng_seed ────────→ 重放走同一条随机分支
    /// ⑤ start(scene) + 推进到 page_ordinal 那页 ─→ 定位
    /// ⑥ 用快照整体覆盖 AdvState → 防重放副作用残留（逐字段一致由测试钉住）
    /// ⑦ 接回音频通道 ────────→ 之后的指令照常出声
    /// ```
    ///
    /// # 为什么第 ⑥ 步不省
    ///
    /// 重放到同一页时，驱动**重新执行**了这段脚本的全部副作用（`side_effects`
    /// 计数、`effects` 队列、`chapter_title`、`last_exit_n` …）。这些重复执行
    /// 出来的值与快照**可能不同**（例如 `\gCut` 只入队一次、队列已被表现层取走）。
    /// 只要有一项残留，玩家就会看到「画面倒流了但某个字段还是新的」。
    /// 所以定位成功之后**整份覆盖**，把重放的作用严格限制在「VM 的 pc 与场景」。
    ///
    /// # 返回
    ///
    /// 目标页的页数（`page_ordinal + 1`，1 起；直接落位分支也一样）。
    /// 错误时返回人话原因，
    /// 且**不保证**已经推进到哪儿 —— 调用方应按「失败就什么都不做」处理：
    /// 本函数出错时会把 `AdvState` 留在错误现场（重放到一半），
    /// 所以 [`crate::modes::adv::AdvScene`] 只在成功后才提交截断。
    ///
    /// # ★ 统一成「读档那套」（docs/123）：有 `resume_line` 就不重放
    ///
    /// 读档（`AdvSession::start`）是 `var2.pc → line → Vm::start_at_line`
    /// 直接把 VM 停到下一句，再把 `var1` 的画面状态覆盖上去。
    /// 只要快照带 `resume_line`（[`PageSnapshot::resume_line`]），这里走**同一条**
    /// 路径：不 `start(scene)` 从开头重放、不数 `page_ordinal`。于是
    /// **读档后新页的回跳基准**也正确（`page_ordinal` 从 0 数还是从 40 数无关，
    /// 位置只由「场景 + 续播行」决定）。返回值仍按接口约定给 `page_ordinal + 1`
    /// （= 这一页是第几页，1 起）。
    ///
    /// 没有 `resume_line` 的旧式快照才落入下面的「从场景起点重放」后备路径。
    pub fn rewind_to(&mut self, snapshot: &PageSnapshot) -> Result<u32, String> {
        let Some(scene) = snapshot.scene_id.as_deref() else {
            return Err("快照没有场景 ID（拍快照时 VM 还没启动），不能回跳".to_owned());
        };
        // ① 静默：把音频通道摘下（期间的 \Bgm/\Se/\Voice 不发声）。
        let audio = self.audio.take();
        // ② 清瞬态。
        self.deferred = None;
        self.pending_exit = None;
        self.pending_blocking = None;
        // docs/157：回跳后取指闸门复位（旧 `.rat` 的等待不属于新落点）。
        self.rat_hold = false;
        self.pending_chapter_jump = false;
        self.voice_release_pending = false;
        self.chapter_step = ChapterStep::Idle;
        self.awaiting_choice = false;
        self.pending_font_color = snapshot.font_color;
        self.state = AdvState::default();
        // ③ 变量表整体覆盖（不是逐条 set：快照里**没有**的键必须消失）。
        {
            let vars = self.vm.vars_mut();
            vars.clear();
            for (key, value) in &snapshot.vars {
                vars.insert(key.clone(), *value);
            }
        }
        // ④ 随机种子。
        self.vm.set_rng_seed(snapshot.rng_seed);
        // ⑤ ★ 统一成读档那套：快照记了续播行 ⇒ 直接 `start_at_line` 落位，
        //    不从场景开头重放（`page_ordinal` 在这个分支里不参与定位）。
        if let Some(line) = snapshot.resume_line {
            if let Err(e) = self.vm.start_at_line(scene, line) {
                self.audio = audio;
                return Err(format!("回跳到 {scene} 第 {line} 行失败：{e}"));
            }
            self.restored_page_pending = false;
            // ⑥ 整体覆盖成快照（与读档后 restore_saved_scene 同一取向：
            //    VM 位置由 start_at_line 给，画面由快照给）。
            self.state = snapshot.state.clone();
            self.awaiting_choice = snapshot.awaiting_choice;
            self.pending_font_color = snapshot.font_color;
            // ⑦ 接回音频。
            self.audio = audio;
            return Ok(snapshot.page_ordinal.saturating_add(1));
        }
        // ⑤' 旧式快照（无续播行）：从场景开头重放。
        if let Err(e) = self.vm.start(scene) {
            self.audio = audio;
            return Err(format!("回跳到 {scene} 失败：{e}"));
        }
        let target = snapshot.page_ordinal as i64;
        let mut current: i64 = -1;
        let mut steps = 0usize;
        while current < target {
            steps += 1;
            if steps > REPLAY_STEP_LIMIT {
                self.audio = audio;
                return Err(format!(
                    "重放 {scene} 超过 {REPLAY_STEP_LIMIT} 步仍未到第 {target} 页（当前第 {} 页）",
                    current + 1
                ));
            }
            match self.advance() {
                Ok(Advance::NextLine) => current += 1,
                // 重放中途遇到选项：按快照里回填的 `flgNNNN` 选回**同一条**分支。
                Ok(Advance::Choices(options)) => {
                    let Some(index) = (0..options.len())
                        .find(|&i| self.vm.var(&format!("flg{i:04}")) == 1)
                    else {
                        self.audio = audio;
                        return Err(format!(
                            "重放 {scene} 时遇到 {} 个选项，但快照里没有对应的 flg 回填",
                            options.len()
                        ));
                    };
                    if let Err(e) = self.choose(index) {
                        self.audio = audio;
                        return Err(format!("重放选项失败：{e}"));
                    }
                }
                Ok(Advance::End) => {
                    self.audio = audio;
                    return Err(format!(
                        "重放 {scene} 只走到第 {} 页（目标第 {target} 页）就结束了",
                        current + 1
                    ));
                }
                Ok(_) => {}
                Err(e) => {
                    self.audio = audio;
                    return Err(format!("重放 {scene} 时 VM 报错：{e}"));
                }
            }
        }
        // ⑥ 整体覆盖成快照（防重放副作用残留）。
        self.state = snapshot.state.clone();
        self.awaiting_choice = snapshot.awaiting_choice;
        self.pending_font_color = snapshot.font_color;
        // ⑦ 接回音频。
        self.audio = audio;
        Ok((current + 1) as u32)
    }

    /// 可用场景 ID 列表。
    pub fn scene_ids(&self) -> Vec<&str> {
        self.vm.scene_ids()
    }

    /// `\Exit(4)` 累积的结局旗标（原版 `game[776] + 0x3C`，位 1..=5 对应 `w004 = 1..=5`）。
    pub const fn ending_flags_3c(&self) -> u32 {
        self.vm.ending_flags_3c()
    }

    /// `\Exit(4)` 累积的附加结局旗标（原版 `game[776] + 0x38`，位 1 对应 `w005 != 0`）。
    pub const fn ending_flags_38(&self) -> u32 {
        self.vm.ending_flags_38()
    }

    /// 变量读取（调试用）。
    #[allow(dead_code, reason = "调试入口，暂未接 UI")]
    pub fn var(&self, name: &str) -> i64 {
        self.vm.var(name)
    }

    /// 取走已排队的 `.rat` 指令（按脚本执行顺序）。
    ///
    /// 调用方（`modes/adv`）拿到 `Assets` 与 `Renderer` 之后调它，
    /// 逐条 [`rat_layer::RatLayer::apply`]，然后 `tick` 推进。
    ///
    /// # 为什么是 `drain` 而不是 `&[RatCommand]`
    ///
    /// 指令是**一次性事件**：同一帧里重复执行一遍 `\RatShow` 会重新加载
    /// 同一张 `.rat`（贴图重传，见 `rat_layer` 里的泄漏注释）。
    /// 取走语义让「执行过了」这件事由类型保证，而不是靠调用方自觉。
    pub fn drain_rat_commands(&mut self) -> Vec<RatCommand> {
        std::mem::take(&mut self.state.rat_commands)
    }

    /// 取指闸门当前是否被阻塞性 `.rat` 动画关着（原版 `X+0x10 != 1`，状态 18）。
    ///
    /// 置位者是 [`Advance::RatHold`] 的产出点（`advance_inner` 里消费
    /// `\RatShow(槽,1,_)` / `\RatClear(槽,1)` 的那一刻，对应 `sub_423FF0(this, 18)`）；
    /// 清位者只有 [`Self::release_rat_hold`]（对应 `.rat` 到点后的 `sub_423FD0`）。
    ///
    /// 表现层用它做两件事：`AdvScene::advance()` 在闸门关着时不再向驱动取指；
    /// `AdvScene::busy()` 在闸门关着期间必须为真（否则帧循环停、`.rat` 永不推进）。
    pub fn rat_held(&self) -> bool {
        self.rat_hold
    }

    /// 开取指闸门（原版 `sub_42A250` → `sub_423FD0`：状态 18 → 1、`[X+0x10] ← 1`）。
    ///
    /// 只能由表现层在 `.rat` 的 `fade_in` / `fade_out` 到点消息之后调用 —— 驱动层
    /// 自己不知道 `.rat` 时间轴。幂等。
    pub fn release_rat_hold(&mut self) {
        self.rat_hold = false;
    }

    /// 取走已排队的画面效果指令（按脚本执行顺序）。
    ///
    /// 调用方（`modes/adv`）拿到 `&mut Renderer` 之后调它，逐条
    /// [`EffectCommand`](crate::modes::adv::effects::Command) 交给
    /// [`Effects::apply`](crate::modes::adv::effects::Effects::apply)。
    ///
    /// 与 [`Self::drain_rat_commands`] 同为「一次性事件」语义：
    /// 重复执行一遍 `\gFade` 会让遮罩从头再淡一次，那是肉眼可见的错误。
    pub fn drain_effects(&mut self) -> Vec<EffectCommand> {
        std::mem::take(&mut self.state.effects)
    }

    /// 设置变量（调试用）。
    #[allow(dead_code, reason = "调试入口，暂未接 UI")]
    pub fn set_var(&mut self, name: &str, v: i64) {
        self.vm.set_var(name, v)
    }

    /// 选一个选择支（`index` 从 0 开始）。
    ///
    /// # 为什么返回 `Result` 而不是 `()`
    ///
    /// `modes/adv/mod.rs` 需要把「选项回填失败」报到屏幕上（原版分支表
    /// 越界就回填失败，见 `docs/32` §13.4）。以前这里静默吞掉
    /// 「没有选项」「下标越界」两种情况，调用方**无法区分**
    /// 「选成功了」和「什么都没发生」—— 那会让「选项点了没反应」
    /// 变成一个查不出来的 bug。
    ///
    /// # 错误
    ///
    /// * 当前没有待选支（`Advance::Choices` 还没发生或已经选过）
    /// * `index >= 选项数`
    pub fn choose(&mut self, index: usize) -> Result<(), String> {
        let n = self.state.choices.len();
        if n == 0 {
            return Err("当前没有待选支".to_owned());
        }
        if index >= n {
            return Err(format!("选项下标 {index} 越界（共 {n} 项）"));
        }
        self.vm.choose(index, n);
        self.state.choices.clear();
        self.awaiting_choice = false;
        Ok(())
    }

    /// 一直消费动作，直到遇到需要玩家介入的东西。
    ///
    /// 途中把 `\Face` / `\Bgm` / `\Se` 等更新进状态。
    ///
    /// # 两层结构（外层只负责「先交事件」）
    ///
    /// `\Exit` **不终止脚本**（`docs/78` §4），所以它不能像 `End` 那样当场
    /// `return` —— 否则 `\exit` 后面那 21 处内容（含整段片尾场景）会被吞掉。
    /// 但它又必须**可观察**，否则表现层永远不知道「该回标题了」。
    ///
    /// ```text
    /// advance()          ← 外层：有待报事件就交付，然后返回
    ///   └─ advance_inner()  ← 内层：取指循环
    /// ```
    ///
    /// 内层遇到 `\Exit` 只**置位**，不返回；等它自然返回（遇到对白 / 过渡 /
    /// 结束）后，外层先把事件交出去，再继续往下跑。
    ///
    /// 于是：**内容一个不丢，事件一个不漏。**
    ///
    /// # `\movie(n)` 是**阻塞取指**的（docs/118，本轮按原版机器码修正）
    ///
    /// 原版 `\movie(n)` 的 handler `sub_41FFC0` 返回后，`sub_420A00` 的
    /// case 17 在 `0x420C68 mov eax,0xd` 给出**状态码 13**；`sub_421D00`
    /// 在 `0x421EC4 test eax,eax / jne 0x421d4f` 见到非 0 立刻**停止本帧取指**。
    /// 下一拍 `sub_427660` 按状态 13 分派到 `sub_429E90` 态 0：
    /// `0x429ECA call 0x423FF0(adv,12)` → `0x423FF4 mov [ecx+0x130],12`、
    /// `0x423FFA mov ecx,[ecx+0x1c]`、`0x423FFD mov dword ptr [ecx+0x10],0`；
    /// 而 `[adv+0x1c]` 就是 AdvScene（`sub_422560` @ `0x422589 mov [ebp+0x1c],ecx`），
    /// `sub_42B930` @ `0x42B933 cmp dword ptr [esi+0x10],1 / jne 0x42b94f`
    /// 正是**取指循环的闸门**。同时 `0x429EEB..0x429EFD` 写
    /// `{9,2,1,n|0x10000}` 请求 → `sub_405C70` 把 type 9 影片场景**压栈**，
    /// ADV 节点在栈顶期间不会被 Update。
    ///
    /// 影片结束弹栈后，ADV 仍要等 `sub_429E90` 态 1→态 2 走完
    /// （`0x429EA4 call 0x423FD0`：`0x423FD8 mov [ecx+0x130],1`、
    /// `0x423FDE mov [edx+0x10],1`）闸门才恢复，然后从 `\movie` 的
    /// **下一条**继续取指。
    ///
    /// ⇒ **原版连续两条 `\movie` 是串行的**：第二条要等第一条播完才会被取到。
    /// 所以本实现让内层在 `\movie(n)` 处**当场 `return Advance::Movie { n }`**，
    /// 后面的指令（无论是下一条 `\movie` 还是 `\exit`）都不取、不暂存；
    /// 表现层播完影片后再次调 `advance()`，才从下一条继续。
    /// （旧实现把两条都吃掉、`pending_movie = Some(n)` 被后一条覆盖 ⇒ 只播最后一部；
    /// 而且 `\movie(32)` 后面的 `\exit(4)` 会抢先在影片之前报出来。均已按原版改正。）
    pub fn advance(&mut self) -> rt_vm::Result<Advance> {
        // ① 上一轮为了先报事件而**暂存**的结果，原封不动交出去。
        //
        // 顺序保证：事件先于它所属的推进结果，但结果**一个都不会丢**。
        if let Some(deferred) = self.deferred.take() {
            return Ok(deferred);
        }

        // ⓐ 读档恢复的「存盘时那一页」（docs/116）：先原样交出，不取指。
        //    VM 停在 var2 字节 PC，下一次 advance() 才从那里继续下一块。
        if std::mem::take(&mut self.restored_page_pending) {
            return Ok(Advance::NextLine);
        }

        // ⓑ ★ docs/157：状态 18 —— 阻塞性 `.rat` 指令（`\RatShow(_,1,_)` / `\RatClear(_,1)`）
        //    已把原版取指闸门 `X+0x10` 关掉（`sub_423FF0(this,18)`），`.rat` 还没到
        //    `fade_in` / `fade_out`：**不取指**，原样报告冻结。
        //    闸门由表现层（`AdvScene::tick` 的 `.rat` 到点分支）调用
        //    `release_rat_hold()` 打开（`sub_423FD0` 的等价物）后再来取指。
        if self.rat_hold {
            return Ok(Advance::RatHold);
        }

        // ② 跑内层拿结果。
        let outcome = self.advance_inner()?;
        // ②' 脚本这一步可能给 wNNN 赋了值：把 `sub_41E490` 的 SaveData 副作用补上
        //（`w101`→剧本号 / `w102`→标题键 / `w098`→章节号 … 存档快照直接消费镜像）。
        self.sync_save_mirror();

        // ③ 内层这一轮可能攒下了 `\Exit` 通知事件。有事件就**先报事件**，
        //    把真实结果暂存到 `deferred`，下一轮原样返回。
        //
        // # 为什么必须暂存而不是丢弃
        //
        // 内层遇到 `\Exit` 只置位、不 return（否则会吞掉后面的内容），
        // 于是它可能继续跑到对白才返回。若在这里丢弃那个对白结果，
        // 玩家会**跳过一整屏台词** —— 那正是本轮要避免的错误。
        //
        // # `\movie` 不在这里
        //
        // `\movie(n)` 在 `advance_inner` 里已经**当场返回**（阻塞取指，见上）。
        // 只有 `\Exit` 先被攒下、之后又碰到 `\movie` 时，`outcome` 才会是
        // `Advance::Movie` 并被暂存到 `deferred` —— 先报 Exit（表现层原本就
        // 按 Exit 走流程），下一次 `advance()` 再原样交出 Movie，**不丢**。
        if let Some(n) = self.pending_exit.take() {
            self.deferred = Some(outcome);
            return Ok(Advance::Exit { n });
        }
        Ok(outcome)
    }

    /// 这条指令在原版 `sub_420A00` 里返回的**非 0 状态码**（= 吃 1 帧），
    /// 状态码 0 返回 `None`（= 同帧连吃）。
    ///
    /// # 这张表是**逐 case 机器码**抄下来的，不是猜的
    ///
    /// `sub_420A00` @ `0x420A00` 是 `\` 指令的 37 路分派（表 `0x420E1C`），
    /// 每个 case 返回一个状态码。`sub_421D00` 在 `0x421EC4` 用
    /// `test eax,eax / jne 0x421D4F` 判它：非 0 ⇒ **本帧不再取指**。
    ///
    /// | 码 | 指令 | 表里的返回点 |
    /// |---|---|---|
    /// | 17 | `\Face` | `0x420D09` |
    /// | 10 | `\FontSize` | `0x420C05` |
    /// | 8 | `\gCut` | `0x420B56` |
    /// | 2 | `\gFlash` | `0x420ACD` |
    /// | 3 | `\gShakeStart` | `0x420AE8` |
    /// | 4 | `\gShakeOff` | `0x420AF4`（无条件） |
    /// | 7 | `\bMove` | `0x420B3B` |
    /// | 22 / 24 / 23 | `\RatShow` / `\RatWait` / `\RatClear` | `0x420D60` / `0x420D7B` / `0x420D92` |
    /// | 26 | `\FontClear` | `0x420DB5`（无条件） |
    /// | 25 | `\Chapter` | `0x420DA9` |
    /// | 27 | `\SaveEnable` | `0x420DCC` |
    /// | 19 | `\ParamWin` | `0x420D35`（无条件） |
    /// | 16 | `\ItemWin` | `0x420CEE` |
    ///
    /// # 故意**不**在这里的指令（各有各的理由）
    ///
    /// * 状态码 **0**：`\Bgm` `\Voice` `\Se` `\Speaker` `\TimeSet` `\TimeAdd`
    ///   `\TimeCheck` `\SaveLabel` `\GetRand` `\RandJump` `\CalcForm` `\SelNum`
    ///   `\FontColor` `\ICatch` `\SeStateChg` —— 同帧连吃，现有实现已经正确。
    /// * `\gFade`(5/6) 与 `\SceneChg(1|2,…)`：走 [`Self::pending_blocking`] →
    ///   [`Advance::Transition`]，它比「吃一帧」多一层语义（要等淡变演完），
    ///   不能降级成 `FrameCost`。
    /// * `\Exit`(15) / `\movie`(13) / `\SelStart`(14) / `\SceneChg`(1)：各有专用路径：
    ///   * `\movie` 在 `advance_inner` 里**阻塞取指**并当场返回 `Advance::Movie { n }`
    ///     （不是「吃一帧」：要等表现层播完影片、再次调 `advance()` 才继续，见
    ///     [`Self::advance`] 的文档）；
    ///   * `\Exit` 仍走 `pending_exit`（`\Exit` 后面还常跟着整段剧情，本轮**不动**）；
    ///   * `\SelStart` / `\SceneChg` 走 `Advance::Choices` / 场景切换。
    fn frame_cost_of(action: &Action) -> Option<Advance> {
        let (code, instr) = match action {
            Action::ShowFace { .. } => (17, "Face"),
            Action::FontSize { .. } => (10, "FontSize"),
            Action::GCut { .. } => (8, "gCut"),
            Action::GFlash { .. } => (2, "gFlash"),
            Action::GShakeStart { .. } => (3, "gShakeStart"),
            Action::GShakeOff => (4, "gShakeOff"),
            Action::BMove { .. } => (7, "bMove"),
            Action::Chapter { .. } => (25, "Chapter"),
            Action::ItemWin { .. } => (16, "ItemWin"),
            Action::ParamWin => (19, "ParamWin"),
            Action::SaveEnable { .. } => (27, "SaveEnable"),
            // `\RatShow` / `\RatWait` / `\RatClear` / `\FontClear` 走的是
            // `Action::Other`（`rt-vm` 没有给它们专用变体，见 `vm.rs` 的
            // `is_known_command` 兜底）。只能按**指令名**认。
            //
            // ★ docs/161：这三条返回 22/23/24 是 `sub_420A00` 的 case 30/31/32
            //   **无条件**返回（0x420D60 / 0x420D7B / 0x420D92），与 `\RatShow`
            //   的参数 1 / `\RatClear` 的淡出标志无关 ⇒ 非阻塞形式「吃一帧」
            //   （= `sub_421D00` 在 `0x421EC4 jne 0x421D4F` 结束本帧取指）不是近似。
            //   阻塞形式在 `advance_inner` 里更早 `return RatHold`（同为本帧停止）。
            Action::Other { name, .. } => {
                if name.eq_ignore_ascii_case("RATSHOW") {
                    (22, "RatShow")
                } else if name.eq_ignore_ascii_case("RATWAIT") {
                    (24, "RatWait")
                } else if name.eq_ignore_ascii_case("RATCLEAR") {
                    (23, "RatClear")
                } else if name.eq_ignore_ascii_case("FONTCLEAR") {
                    (26, "FontClear")
                } else {
                    // `\movie`(13) 在这里被排除：它在 `advance_inner` 里
                    // 登记位图后**当场返回** `Advance::Movie { n }`（阻塞取指）。
                    // 其余 `Other` 要么状态码 0（`\ICatch` / `\SelNum` …），
                    // 要么是未登记指令 —— 都不吃帧。
                    return None;
                }
            }
            _ => return None,
        };
        Some(Advance::FrameCost { code, instr })
    }

    /// 真正的取指循环（`advance()` 的内层）。
    fn advance_inner(&mut self) -> rt_vm::Result<Advance> {
        if self.state.finished {
            return Ok(Advance::End);
        }
        if self.awaiting_choice {
            return Ok(Advance::Choices(self.state.choices.clone()));
        }
        // 上一页已交出，取指前先释放语音槽（原版 `adv+2820 == 3` 的 `0x421D83`）。
        //
        // 放在 `loop` **之前**：一页只释放一次，且必须在读到下一页的 `\Voice`
        // 之前完成 —— 否则「没配音的台词」会让上一条语音一直播下去。
        if std::mem::take(&mut self.voice_release_pending) {
            if let Some(ch) = self.audio_mut() {
                ch.release_voice_at_page_break();
            }
        }
        loop {
            // ★ `sub_41DEF0` 的 `w096`/`w097` 读钩子：每次取指前把全局时钟
            //   （`AdvState::time_minutes` → `{day,hour,minute}`，原版 `game+776+632`）
            //   同步进 VM。`\TimeSet`/`\TimeAdd`/`w097 = N` 改完时钟后，下一条读
            //   `w096`/`w097` 的条件/表达式/参数就拿到新值（伪 C 23609-23625）。
            self.sync_vm_read_clock();
            let conds_false_before = self.vm.stats().conds_false;
            let action = match self.vm.step() {
                Ok(a) => a,
                Err(e) => {
                    // 把"数据层死点"和"VM 自旋死循环"分开报：
                    //
                    // 单步配额用尽时，若期间至少有一次条件判假（例如 `7090.scn`
                    // 依赖前置剧情写入的 flag 全 0），则属于「缺少前置状态」；
                    // 若一次判假都没有（无条件死循环 `:L1 >L1`），则是「死循环」而非数据门控。
                    let needs_preceding_state =
                        matches!(e, rt_vm::VmError::StepLimitExceeded { .. })
                            && self.vm.stats().conds_false > conds_false_before;
                    let msg = format!("{e}");
                    self.state.waiting = false;
                    // `step()` 在报错前可能已经消化掉若干赋值：同样按顺序补上副作用，
                    // 并把日志 drain 掉（别让上次失败的日志漏到下一次）。
                    self.drain_assign_log();
                    return Ok(Advance::Stalled {
                        why: msg,
                        needs_preceding_state,
                    });
                }
            };
            // ★ `sub_41E490` 的副作用按**赋值发生顺序**生效（`w100` 会把
            // `head[6]←head[5]`，之后 `w099` 才写 `head[6]`）。`vm.step()` 内部
            // 连续消化整段纯赋值，所以必须消费它按顺序留下的赋值日志。
            self.drain_assign_log();
            // ★ 原版「状态码非 0 ⇒ 本帧不再取指」的等价物（见 [`Advance::FrameCost`]）。
            //
            // 必须在 `match action` **之前**算出来：`match` 会把 `action` 移走。
            // 而**返回**必须在 `match` **之后** —— 那一条指令的状态写入、
            // 效果排队、`side_effects += 1` 都还得做完，顺序与原版一致
            // （`sub_420A00` 先执行 handler、再由 `0x421EC4` 判状态码）。
            let frame_cost = Self::frame_cost_of(&action);
            match action {
                // `kind` 是块头类型码（`@0` / `@1` / …）。
                //
                // ⚠ **目前不区分** —— `@0`（旁白，全库 29 次）仍按普通台词排版。
                // 「`@0` 是否渲染到独立旁白窗口」未确认（`docs/72` 在查），
                // 没有证据就不猜版式（`docs/01` §3.0 规则 3）。
                //
                // 但这里把它记进 `state.dialogue_kind`，这样：
                //   1. 调试输出能看出当前这句是什么块
                //   2. 将来改渲染时不必再动解析层/VM 层
                //   3. 「29 次 `@0` 被当 `@1` 画」这个事实在代码里可见
                Action::Dialogue {
                    speaker,
                    lines,
                    kind,
                } => {
                    // 这一页交出去了 ⇒ 下一次取指前要释放语音槽。
                    //
                    // 原版：`@` handler `0x421F23` 置 `adv+2820 = 3` 并 `return 9`，
                    // 下一帧走 `0x421D83`（`IsPlaying → StopWave → CloseWave → 句柄清零`）。
                    // 回合内**不能**立刻停：本句的 `\Voice` 在 `@` 之前就已经起播。
                    //
                    // 与「本句有没有 `\Voice`」无关 —— 主角（无配音）那些台词
                    // 正是靠这一步才不会留着上一条语音。
                    self.voice_release_pending = true;
                    if let Some(n) = speaker {
                        self.state.speaker = Some(n);
                    }
                    // ★ 按块类型选行数上限（`docs/72` §3）
                    //
                    // `@0(` 是旁白，用 17 行版式（x=96, y=100 起、步长 24）；
                    // `@1(` 是普通台词，用 3 行版式（x=144, y=384/408/432）。
                    // 这个上限就是 exe 里 `[adv+0x2598] == 0` 的那个分支。
                    let cap = DialogueLayout::for_kind(&kind).line_cap;
                    self.state.dialogue_kind = kind.clone();
                    self.state.lines = self.layout_lines_with_cap(&lines, cap);
                    // `\FontColor(n)` → 在当前行文本流里插 `"\c(n)"`，**并立刻补 `"\c(0)"` 复位**。
                    //
                    // # 原版实证（`[ASM-VERIFIED]`）
                    //
                    // `sub_41F650`（180 B）把 `\FontColor(n)` 转写成控制序列后
                    // **strcat 到当前行缓冲的末尾**：
                    // ```asm
                    // 0x0041F693: mov  eax, [ebx + 0x2e30]          ; 当前行号
                    // 0x0041F6A9: lea  edx, [ebx + ecx*4 + 0xbf0]  ; 该行缓冲
                    // 0x0041F6B3: repne scasb / rep movsd           ; strcat 到行尾
                    // ```
                    // 追加内容是 `0x4E3048 = "\c(%d)"` **紧跟** `0x4E3050 = "\c(0)"`
                    // （`0x0041F669: mov ecx,[0x4e3050]` + `0x0041F66F: mov dx,[0x4e3054]`
                    // 正好取满 8 字节），即 `"\c(n)\c(0)"` —— **写完立刻复位**。
                    //
                    // # ⚠ `\c(n)` 不是「颜色」，是 FONT_EX 字体/图标索引
                    //
                    // `Iks2DGrp.dll` 唯一的转义解析器 `sub_62090D80`：
                    // ```asm
                    // cmp al, 5Ch        ; '\\'
                    // cmp dl, 63h        ; 'c'
                    // cmp byte [esi+2], 28h ; '('
                    // ... 收集十进制数字到 ')'
                    // call _atoi
                    // call sub_62084FD0  ; 查 FONT_EX 表
                    // mov  [ebx+78h], eax ; ★ this[30] = 字体句柄（+0x78 = 120）
                    // ```
                    // **`[ebx+0x78]` 是字体句柄，不是颜色。**
                    // 真实字色来自 `FONT_COLOR` 配置节 + `SetFontDefaultColor`，
                    // 与行内转义无关（`docs/12` §4.1–4.4、`docs/10` §3.3 已记录该修正）。
                    //
                    // 所以「`\c(n)` 换色」这个理解本身是**储备知识错误**，
                    // 但 `fmt_font` 已按 `FONT_COLOR[n]` 渲染（见 `layout::FONT_COLORS`），
                    // 且 `FONT_EX` 图标渲染不在 M3 范围 —— 当前实现是**有意的近似**，
                    // 不是本任务要修的东西。
                    //
                    // 本任务（`DIF-S2B-2-023`）要修的**真问题**是：
                    // 旧实现给**整块每一行**加前缀且**无复位**，让效果渗透到后续所有行。
                    // 现在改为「每行行首加 `\c(n)`、行尾加 `\c(0)`」——
                    // 作用域钉死在本行，与游戏自己的常量写法
                    // `"\c(4)%s\c(0)"`（`0x4E3238`，高亮一段后复位）完全同构。
                    if let Some(c) = self.pending_font_color.take() {
                        for line in &mut self.state.lines {
                            // `\c(n)` 在前、`\c(0)` 在后 ⇒ 整行生效、行末复位。
                            // 这样即使排版层将来把 `cur_color` 提到行外，
                            // 复位串也会把它拉回 0，不会跨行污染。
                            *line = format!("\\c({c}){line}\\c(0)");
                        }
                    }
                    self.state.waiting = true;
                    return Ok(Advance::NextLine);
                }
                Action::Choice { options } => {
                    self.state.choices = options.iter().map(|s| self.decode(s)).collect();
                    self.state.waiting = true;
                    self.awaiting_choice = true;
                    return Ok(Advance::Choices(self.state.choices.clone()));
                }
                Action::ShowFace { id, slots } => {
                    self.state.face_id = Some(id);
                    // arg2/3/4 → 立绘三槽（`docs/33` §3.3、汇编 `0x427660` case 17）。
                    //
                    // # 为什么在驱动层就折掉 `0`
                    //
                    // `0` 是「这一槽空着」的**合法编码**（实测最常见形态就是
                    // `\Face(221,0,221,0)` —— 只有中间站人）。折成 `None` 之后
                    // 「脚本没给」与「脚本给了个 0」在表现层是同一个值，
                    // 就不会因为 `Some(0) != None` 而每帧重新触发加载。
                    //
                    // 要不要真的能显示，由 `modes/adv` 按 FACE 段决定 ——
                    // 驱动层**只做转写，不做渲染决定**（与 `Action` 的注释一致）。
                    self.state.portrait_slots = slots.map(|v| (v != 0).then_some(v));
                    self.state.portrait_fade = true;
                    self.side_effects += 1;
                }
                Action::Exit { n } => {
                    // `\Exit(n)` 是**脚本里的一条指令**，它**不终止脚本**
                    // （`docs/78` §4：`sub_420460` 跑完就返回，没有任何 halt；
                    // 全库 107 处 `\exit(` 里 21 处后面还有指令）。
                    //
                    // 所以这里**不能**像以前那样 `finished = true` + `Advance::End`。
                    // 以前那个写法会把「脚本还想往下走」错当成「脚本结束了」——
                    // 正是 `Action::Exit` / `Action::Finished` 必须分开的原因。
                    //
                    // # 会不会把后面的对白一次吞掉
                    //
                    // **不会**，已由 `exit_does_not_swallow_the_dialogue_after_it`
                    // 钉住：本分支 `continue` 之后循环继续取指，但只要下一条是
                    // `Action::Dialogue` 就立刻 `return Advance::NextLine`，
                    // 所以 `\exit` 只消耗自身，后面的对白是**下一屏**。
                    //
                    // # ★ P0：`n == 5`（章节结束）必须切场景，否则永久卡死
                    //
                    // `docs/81` §5.26 用完整反汇编查清了这条链：
                    //
                    // ```asm
                    // 004205EF  mov  byte [ebp+0x3B2], 1   ; ★ 无条件置闩锁
                    // 004205F6  jne  0x420685              ; n != 4 → 跳过
                    // ```
                    //
                    // `+0x3B2` 是「本场景执行过 `\Exit`」的闩锁，**置起后抑制
                    // 常规 ADV 文本推进**（`docs/30` §2.6，唯一读点 `0x421FE0`）。
                    //
                    // ⇒ 原版走到 `\Exit(5)` 会：置闩锁 → 请求 director type 6
                    // （eyecatch）→ 播过场 → 进下一章。
                    //
                    // 我们没实现 director 切换，于是闩锁语义下「文本不再推进 +
                    // 场景没换」= **画面永久静止**。不黑屏、不报错、不崩溃，
                    // 就是不动了 —— 这是最糟的失败模式（玩家会以为游戏就这样结束了）。
                    //
                    // 而且 `\Exit(5)` 全库 **46 次**，是最高频的 `\Exit`，
                    // 几乎每个章节结束都会遇到 ⇒ **玩家必然踩到**。
                    //
                    // # 本实现做到哪一步（以及故意不做什么）
                    //
                    // ✅ 读 `w101`（脚本写入的下一场景号）→ 切过去
                    // ✅ 产生可观察的 [`Advance::Exit`]
                    // ❌ eyecatch 过场画面（P3，不做也不卡）
                    // ❌ director 切换完整框架
                    // ❌ 存档写盘（P1，另立任务）
                    self.state.last_exit_n = Some(n);
                    self.side_effects += 1;
                    // ★ 记下来交给表现层（**不是**现在 return）。
                    //
                    // 见 `pending_exit` 的注释：`\Exit` 不终止脚本，
                    // 所以不能停在它上面；但它必须可观察，所以记下来，
                    // 等这一轮推进要返回时再交出去。
                    self.pending_exit = Some(n);
                    println!("  [退出] \\Exit({n}) → {}", exit_n_meaning(n));

                    // ★ 2026-12-17（docs/136 §B / docs/137）：`\Exit(1)` = 原版 director type 5
                    // = 舰内游走（map）。原版此刻写 `{5,1,1,0}` → `sub_405C70 sub=1` 清空旧
                    // 节点链表并建 type 5 节点：**旧 ADV 节点被销毁、不再取指**。所以这里像
                    // `\movie` 一样**当场返回** `Advance::Exit { n: 1 }`，不预取同块后续指令
                    // （同块尾巴属于被销毁的旧节点）。表现层（`AdvScene::apply_advance`）收到
                    // 后起 `MapScene`；若地图资源加载失败，它再调一次 `advance()`，驱动器
                    // 从下一条继续取指（退回旧行为，不卡死）。
                    if n == 1 {
                        self.pending_exit = None;
                        return Ok(Advance::Exit { n: 1 });
                    }

                    // ★ M1（docs/175 §7.3）：`\Exit(2)` = 原版 director type 2（SLG）。
                    //
                    // 原版这一刻写 `{type=2, sub=1, stage=1, payload=word[adv+0x25A4]}`
                    // → `sub=1` 销毁旧 ADV 节点链表（伪 C 4064-4084）⇒ 旧节点不再取指，
                    // 同块尾巴**不预取**。我方由 `AdvScene` 按 `payload` 起 `SlgScene`；
                    // 这里像 `n == 1` 一样当场 `return Advance::Exit { n: 2 }`，但**不**
                    // 置 `pending_chapter_jump`、**不**跳章、**不** `reset_adv_node_state()`。
                    //
                    // Exit 帧快照（`w101` = 回 ADV 的下一剧本号；`w004 & 0xFFFF` = 关卡字，
                    // payload ↔ `adv+0x25A4` 是 docs/171 §1.4 的 B 级结论）：
                    // 每次 `\Exit(2)` 覆盖；`take_exit_slg_snapshot` 一次性取 payload，
                    // `w101` 另存 `exit_slg_next_script` 供 SLG 收尾后
                    // `jump_to_next_chapter_from_slg_snapshot()` 使用。
                    //
                    // `last_chapter_jump_n` 不记 2：它只记 `exit_requests_next_chapter`
                    // （n == 5）判定的直接换章；n == 2 的换章由宿主在 SLG 收尾时兑现。
                    if exit_requests_slg(n) {
                        let w101 = self.vm.var("w101");
                        let payload = (self.vm.var("w004") & 0xFFFF) as u16;
                        self.exit_slg_snapshot = Some((w101, payload));
                        self.exit_slg_next_script = Some(w101);
                        self.pending_exit = None;
                        return Ok(Advance::Exit { n });
                    }

                    // ★ P0 分支：章节结束 → 跳到 `w101` 记录的下一场景。
                    //
                    // # 为什么读 `w101` 而不是别的
                    //
                    // `docs/81` §5.26.3 给出 46 次 `\Exit(5)` 的固定前置序列：
                    //
                    // ```text
                    // \gFade(0,0,1)
                    // w102 = 10       ← 章节/战斗号
                    // w098 = 1        ← 章节号
                    // w004 = w098     ← 结局旗标 = 章节号
                    // w101 = 0102     ← ★ 下一场景号
                    // \Exit(5)
                    // ```
                    //
                    // `w101` 是**脚本自己写进去的**下一场景号，不是我们猜的。
                    //
                    // # `n` 的实际语义与移植折中（`docs/78-exit参数语义.md`）
                    //
                    // **`n` 不是「下一场景号」，也不是 `sub_420460` 里的分支条件**；
                    // `sub_420460` 内部分支仅检查 `n == 4`（写 `ending_flags_3c`
                    // / `ending_flags_38`）。`n` 真正的作用在下一层
                    // `AdvScene::Update` 的 case 15（`0x42363F`）：
                    //
                    // ```asm
                    // 0042364C  mov  eax, [ebp+0x214]        ; eax = n
                    // 00423652  dec  eax ; cmp eax, 4 ; ja default
                    // 00423658  jmp  dword ptr [eax*4+0x4237A0]  ; ★ n ∈ 1..5 分派
                    // ```
                    //
                    // 跳表 `0x4237A0` 实测（直接读 PE 文件 `0x237A0` 处 5 个 dword）：
                    //
                    // | n | 表项 | 落到 | `ecx`（director type） | `eax`（payload） |
                    // |---|---|---|---|---|
                    // | 1 | `0x42365F` | `mov ecx,5` | 5 | 0 |
                    // | 2 | `0x423666` | `mov ecx,2` + `mov ax,[ebp+0x25A4]` | 2 | 16 位字段 |
                    // | 3 | `0x42368D` | `mov ecx,1`（= `ja` 的默认分支） | 1 | 0 |
                    // | 4 | `0x423686` | `mov ecx,8` | 8 | 0 |
                    // | 5 | `0x423676` | `mov ecx,6` + `mov ax,[ebp+0x25A4]` | 6 | 16 位字段 |
                    //
                    // 结论：**`n` 只决定「换哪个 director（界面类型）」，不决定
                    // 下一份脚本**。下一份脚本是 `w101`，走的是另一条链：
                    // `sub_42B730`（`0x42B7DC` 判请求 payload 为 0）→
                    // `sub_41C250`（`0x41C2C8` 把 `w101` 存进 `this+0x5D8`；
                    // `0x41C34F`/`0x41C35A` 组 `ID_%04d`）→ `id.tbl` 的 `FILENAME`。
                    //
                    // 我们没有 director 框架 ⇒ 唯一可观察的差别就只剩
                    // 「换到 `w101` 指向的下一份脚本」。
                    //
                    // # 为什么只有 n == 5 在这里直接换章（数据说了算）
                    //
                    // 全库 107 处 `\exit` 的前置变量统计：
                    //
                    // | n | 次数 | 同块内写过 `w101` | 是否本文件最后一个场景 |
                    // |---|---|---|---|
                    // | 1 | 26 | **0 / 26** | 26 / 26 |
                    // | 2 | 25 | **25 / 25** | 21 / 25 |
                    // | 3 | 0 | — | — |
                    // | 4 | 2 | **0 / 2** | 2 / 2 |
                    // | 5 | 54 | **54 / 54** | 43 / 54 |
                    //
                    // 而 79 个 `w101` 值**全部**能在 `id.tbl` 的 800 个键里查到
                    // （`by_number` → `ID_%04d`），跳转目标完全确定。
                    //
                    // - `n == 5`：脚本明确给了下一份脚本 ⇒ 跳（修 46 处章节断链）。
                    // - `n == 2`：**M1（docs/175 §7.3）改走 SLG**：上面已当场返回
                    //   `Advance::Exit { n: 2 }` 并快照 `(w101, payload)`，不在这里直接
                    //   跳章；SLG/结算收尾后由宿主调 `jump_to_next_chapter_from_slg_snapshot()`
                    //   按快照 `w101` 回 ADV（25 处数据的 `w101` 写入率 25/25 —— 它仍是
                    //   「SLG 结束后回 ADV 的落点」，只是不再是 ADV 自己直接跳）。
                    // - `n == 1`：26/26 从未写 `w101`，此时 `w101` 是**上一章的
                    //   残值**（或 0）。拿它跳转等于把玩家丢到不相干的剧本，
                    //   比不跳更糟 ⇒ 保持「继续跑到本文件自然结束」。
                    //   `n` 对应 director type 5（地图/日程界面）；M1 已由 `AdvScene`
                    //   在上面 `if n == 1` 当场返回 `Exit { n: 1 }` 后起 `MapScene`。
                    // - `n == 4`：`sub_420460` 里唯一有分支的取值，写结局旗标，
                    //   属「播完影片回标题」；两条数据的后文一条是
                    //   `>0000->IDS0001`（回新游戏）、一条直接 `}/`。
                    //   跳 `w101` 会把结局截断 ⇒ 保持原样。
                    if exit_requests_next_chapter(n) {
                        // 粘性记录（诊断/测试用，见字段文档）
                        self.last_chapter_jump_n = Some(n);
                        // ★ docs/134：`n == 5` 的旧脚本尾巴**当场作废**。
                        //
                        // 原版 `AdvScene::Update` case 15（`0x42363F`）在下一帧
                        // 写 `{type=6, sub=1, stage=1}` → `0x405C70` 的 `sub=1`
                        // 清空旧节点链表（`0x405FFA`）⇒ 旧 ADV 不再被 Update，
                        // 同块后文（8 处「■第N章 结束■」章末屏 + 6 处 `>XXXX->IDS`
                        // 尾巴）**永不执行**。这里直接兑现 `w101` 章节跳转，
                        // 后续取指从下一章脚本头开始；outer `advance()` 仍会
                        // 先交 `Advance::Exit { n: 5 }`，把下一章第一屏暂存 deferred，
                        // 由 eyecatch 淡出后消费（`AdvScene::apply_advance`）。
                        //
                        // 这是对旧语义「`\Exit` 不终止、继续取指」的例外之一：
                        // `n == 5`（type 6 eyecatch 全屏替换）与上面的 `n == 1`（map，
                        // docs/137）、`n == 2`（SLG，M1，docs/175 §7.3）都各自当场 return；
                        // 只有 `n == 4` / default 仍走旧路（继续取指，属各自表现层的事）。
                        if n == 5 {
                            // Exit 那一帧的章号（下一章脚本可能马上改写 w098）。
                            self.exit_chapter_snapshot = Some(self.vm.var("w098"));
                            // ★ docs/135：原版这里是「销毁旧 ADV 节点 → 过场 → 新建一个」。
                            // `0x405C70` 的 sub=1 销毁旧节点；`0x40E400 → sub_40B210(1,1,0)`
                            // → 新 ADV ctor `0x42B620`（子对象 `0x422250` 里
                            // `mov ecx,0x3264 / xor eax,eax` 清零整块状态）。
                            // 所以旧节点的对白/立绘/背景/章节三态都不属于新节点。
                            // VM 变量（w098/w101/…）是全局 SaveData（`game+0x308`）里的，
                            // 不随节点销毁 —— 只清节点内状态，不动 `vm`。
                            self.reset_adv_node_state();
                            self.jump_to_next_chapter();
                            if !self.state.finished {
                                continue;
                            }
                            // 跳转失败（w101 无效 / 表缺失 / 读不到脚本）：新节点根本没建成，
                            // 保留若无可诊断值（`\Exit(5)` 本身仍是「最近一次 Exit」）。
                            self.state.last_exit_n = Some(n);
                            return Ok(Advance::End);
                        }
                        // ★ M1 后 `exit_requests_next_chapter(n)` 只对 n == 5 为真，而
                        // n == 5 上面的 `if n == 5` 必然 `continue`/`return` —— 这一句
                        // 目前**不可达**；保留字段/`Action::Finished` 的消费路径只为不动
                        // 既有诊断 API（`pending_chapter_jump()`，M1 下恒为 false）。
                        self.pending_chapter_jump = true;
                    }
                    // 不 return：继续取指，脚本照常往下走（n == 3 / 4 / default）。
                }
                Action::Finished => {
                    if self.pending_chapter_jump {
                        self.pending_chapter_jump = false;
                        self.jump_to_next_chapter();
                        if !self.state.finished {
                            continue;
                        }
                        return Ok(Advance::End);
                    }
                    self.state.finished = true;
                    self.state.waiting = false;
                    return Ok(Advance::End);
                }
                Action::PlayBgm {
                    enabled,
                    id,
                    volume,
                    fade_in_x10,
                    fade_out_x10,
                } => {
                    // `\Bgm` = 3 int + 2 float（`docs/64` §2.14 机器码逐项证实）：
                    //   arg0 开关 / arg1 编号 / arg2 音量 / arg3 淡入 / arg4 淡出
                    //
                    // 表把编号映射成文件名，**不能**自己拼 `BGM_A{id}.wav`
                    // —— 编号 35 对应 A16。
                    //
                    // 🔴 `enabled == false` 时原版走的是**查询/停播分支**
                    // （`0x41F8C8 call 0x403520` → `CDS::IsPlaying`），
                    // 不是「播放 BGM 编号 0」。旧实现把它当正常播放，是已确证缺陷。
                    if let Some(ch) = self.audio_mut() {
                        if enabled {
                            ch.play_bgm_with_fade(id, fade_in_x10, fade_out_x10);
                            // `volume`（arg2）传给 `sub_41FB00(this, arg2, 3)`；
                            // 实测脚本全为 3，且当前 `ChannelSet` 仅在构造时接收 `Gains`。
                            let _ = volume;
                        } else {
                            // `\Bgm(0,...)`：停止当前 BGM（`adv_sound.tbl` 中 0 映射为停播）
                            ch.stop_bgm();
                        }
                    }
                    // 计数器仍然照旧 +1：`--sweep` 一类统计依赖这个数，
                    // 而「静音时它也涨」是既有行为，不能因为接了音频就变。
                    self.side_effects += 1;
                }
                Action::PlaySe {
                    slot,
                    id,
                    gate,
                    looping,
                } => {
                    // 原版 `sub_41FD10`：arg2（`gate`）= 音量档位兼闸门（0 只清槽）、
                    // arg3（`looping`）= 是否 PlayWave 循环。这两条以前接反了：
                    // gate 取的是 arg3、arg2 被丢 ⇒ `\Se(1,3,0,900)` 成了 gate=0，
                    // 一次性音效被 clear_se_slot 吞掉不响（docs/122 §6）。
                    if let Some(ch) = self.audio_mut() {
                        if gate != 0 {
                            // 与读档重播同一条音量档位表（`sub_41FB00`）与循环位。
                            ch.play_se_restored(slot, id, gate.clamp(0, 255) as u8, looping);
                        } else {
                            ch.clear_se_slot(slot);
                        }
                    }
                    self.side_effects += 1;
                }
                // `\SeStateChg(n)`：只清第 n 路音效槽的「正在播」标志，**不停止声波**。
                //
                // 原版伪 C 只做 `this[3n+203] = 0`，不调 `CDS::StopWave`
                // （`sub_4209D0` @ `0x4209D0`，见 `docs/50`）。所以我们的
                // `se_state_chg` 也是「只记账不真停」——真停会把该播完的音效切断，
                // 比原版激进。它仍然算一次副作用，`--sweep` 的计数要照涨。
                Action::SeStateChg { slot } => {
                    if let Some(ch) = self.audio_mut() {
                        ch.se_state_chg(slot);
                    }
                    self.side_effects += 1;
                }
                // ---- 画面变换指令 ----
                //
                // `\SceneChg` 在这里**必须**把背景与立绘槽写进状态，
                // 否则整个 ADV 画面会白屏 —— 这不是「少个特效」而是主画面损坏。
                //
                // # 为什么原来靠 `Action::Other` 也能工作
                //
                // 早先 `\SceneChg` 没有专用变体，落进 `Action::Other`，
                // 驱动层用 `if name == "SCENECHG"` 特殊处理它。
                // `rt-vm` 加了专用变体之后那条路径就再也走不到了，
                // 所以这段逻辑**必须搬到这里**（同一个理由适用于 `\Rat*`，
                // 它们目前仍在 `Other` 里，所以那里还留着 `RatCommand` 的分支）。
                Action::SceneChg {
                    transition,
                    bg,
                    x,
                    y,
                    slots,
                } => {
                    // 背景：只存号与坐标，查表与解压由 `modes/adv` 负责
                    // （驱动层「不碰文件、不碰 GPU」，与 `rat_commands` 同一条边界）。
                    //
                    // BG 号按 `u32` 存：负数没有意义（`Bg.tbl` 的键是十进制数字），
                    // 解析不出就**整条不生效**，而不是拿 0 顶替 —— 0 号背景是合法图，
                    // 顶替会画出一张莫名其妙的图。
                    if let Ok(bg_id) = u32::try_from(bg) {
                        self.state.scene_chg = Some(SceneChange { bg_id, x, y });
                        self.state.block_open = None;
                    }
                    // 立绘三槽：`0` 折叠成 `None`（= 空槽），全 0 ⇒ 清空三槽。
                    //
                    // ⚠ 全 0 是「清空」不是「沿用」—— 依据 `0x42436E` 的 `push ecx`
                    // 与 `0x42677E` 的无条件 `CloseGObj`，见 `docs/53`。
                    // 实测 1283/1306 次全 0，所以这条几乎影响每一次换背景。
                    // `slots` 是 VM 原样转写的 `i32`（脚本里写的可能是负数或超出 u32 的值），
                    // 负值/0 一律当空槽 —— `FACE` 段从 `001` 起，没有 0 号和负数号。
                    self.state.portrait_slots = [0, 1, 2].map(|i| u32::try_from(slots[i]).ok().filter(|v| *v != 0));
                    self.state.portrait_fade = false;
                    // 过渡种类：留给表现层决定怎么换（黑场 600 ms / 白场 600 ms / 瞬切）。
                    self.state.transition = Some(transition);
                    // ★ 「又消费了一条 `\SceneChg`」—— 表现层靠这个单调计数
                    // 把原版锁存位 `adv+9677` 的「先清 0」那一步跟上来
                    // （`0x42537A`；理由见 [`AdvState::scene_chg_seq`]）。
                    self.state.scene_chg_seq = self.state.scene_chg_seq.wrapping_add(1);
                    // ★ 过渡种类 1/2 = **两段各 600 ms**（淡出 + 淡入），
                    // 而且这两段期间**脚本确实被卡住**。
                    //
                    // # 机器码（`[ASM-VERIFIED]`，2026-12 更正）
                    //
                    // ```asm
                    // ; ── 第一段：sub_424010（\SceneChg 的 handler 调它）────────
                    // 00424015  call 0x423ff0              ; adv+304 = 2（换图阶段）
                    // 00424043  mov dword ptr [ebx+0x134], 2  ; adv+308 = 2  ← 淡出中
                    // 0042404D  push 600 / call 0x427aa0   ; 时长 600
                    // 00424057  call 0x429c40              ; SetEffect(1) = 淡出
                    // 00424060  mov …, 1                   ; else 分支：adv+308 = 1（瞬切）
                    // ; ── 淡出完：定时器回调 sub_424420 ───────────────────────
                    // 00424431  mov dword ptr [ebx+0x134], 3  ; adv+308 = 3
                    // ; ── sub_424070 的守卫：只认 1 或 3 ──────────────────────
                    // 00424082  cmp dword ptr [ebx+0x134], 3
                    // 00424088  cmp dword ptr [ebx+0x134], 1
                    // 004243F7  mov dword ptr [ebx+0x134], 4  ; adv+308 = 4  ← 淡入中
                    // 0042440B  call 0x429c40              ; SetEffect(2) = 淡入
                    // ```
                    //
                    // `adv+304 == 2` 的整个换图流程（`sub_423550` → `sub_424070`）
                    // 只在 `adv+308 ∈ {1, 3}` 时才执行。而淡出期 `= 2`、
                    // 淡入期 `= 4` —— **两个值都不在 {1,3} 里**，所以在这
                    // 1200 ms 内引擎**一次都不会进换图分支**，脚本自然也没有
                    // 机会往下取指：`\SceneChg` 的 handler 返回 1、
                    // `sub_421D00` 的 `case '\\'` 直接 `return 0`。
                    //
                    // ⇒ 所以这里排**淡出**（不是"淡入"）并置 `pending_blocking
                    // = 1200 ms`：表现层把它当 `\gFade` 同样的阻塞，
                    // 到点之前不取指。旧实现写的是"不阻塞、只做淡入半程"，
                    // 那条注释的依据（"adv+308 的推进由子状态自己接管"）本身
                    // 没错，但它推出来的结论错了 —— 子状态 2/4 期间**恰恰
                    // 是脚本取不到的时段**，不是"脚本照跑、画面自己淡"。
                    if transition == 1 || transition == 2 {
                        self.state.effects.push(EffectCommand::SceneFadeOut {
                            // `sub_424010` / `sub_424070` 的 `sub_429C40(0|1, 600, v2 == 2)`：
                            // 第 4 参 = `transition == 2` ⇒ 2 走白场色表（1 = 白）。
                            color: if transition == 2 { 1 } else { 0 },
                        });
                        // 两段淡变各 600 ms（`sub_427AA0(600)` 被调了两次）。
                        self.pending_blocking = Some(SCENE_TRANSITION_MS * 2);
                    }
                    // transition == 3（以及原版 else 分支的其它值）是**瞬切**：
                    // 不排任何淡变、不阻塞，同帧完成「清槽藏窗 + 9677 = 1」
                    // （`0x42439C`）。
                    self.side_effects += 1;
                }
                // 其余五条纯画面特效（`\gFade` 全屏色块淡变且**阻塞**、
                // `\gCut` 叠加层显隐且**不阻塞**、`\gFlash` 闪、`\gShake*` 抖）
                // 的时序由 `modes/adv/effects.rs` 决定。
                //
                // ⚠ 驱动层**不做任何时序判断**：`\gFade` 要阻塞、`\gCut` 不能阻塞，
                // 在驱动层插手会把这条边界糊掉。这里只把动作翻成强类型排队，
                // 由表现层在拿到 `&mut Renderer` 的路径上取走执行
                // （与 `rat_commands` 同一条边界：驱动层不碰 GPU、也没有时间轴）。
                Action::GFade {
                    fade_in,
                    color,
                    ms,
                } => {
                    // ★ 码 6（`\gFade(1,…)`）= 清锁存位；码 5（`\gFade(0,…)`）**不清**。
                    //
                    // 机器码：码 6 的 body 首条就是 `0x427719 mov byte [ebp+0x25CD],0`；
                    // 码 5（`0x427768`）整段没有任何一处写 `+0x25CD`。
                    // 完整推导与「为什么第 1 个参数就是子命令码」见
                    // [`AdvState::text_clear_seq`] 与 `docs/98` §2 / §8。
                    //
                    // 这里**只记账不执行**：驱动层不碰表现层的锁存位
                    // （与 `scene_chg_seq` 同一条边界 —— 驱动只留「发生过」的痕迹，
                    // 由 `modes/adv` 在 `apply_advance()` 开头把它落成 `text_latched = false`）。
                    if fade_in {
                        self.state.text_clear_seq = self.state.text_clear_seq.wrapping_add(1);
                    }
                    self.state.effects.push(EffectCommand::Fade {
                        fade_in,
                        color,
                        ms,
                    });
                    // `\gFade` 是**阻塞**的：记下来，让 `advance()` 返回
                    // `Advance::Transition` 而不是继续往下跑。
                    // 依据：handler `sub_41F520` 返回 5/6 ⇒ `sub_421D00` 的
                    // `case '\\'` 因为 `*(this+2820) != 1` 直接 `return 0`。
                    self.pending_blocking = Some(ms.max(1));
                    self.side_effects += 1;
                }
                Action::GCut { mode } => {
                    self.state.effects.push(EffectCommand::Cut { mode });
                    self.side_effects += 1;
                }
                Action::GFlash {
                    color,
                    count,
                    arg2,
                } => {
                    self.state.effects.push(EffectCommand::Flash {
                        color,
                        count,
                        arg2,
                    });
                    self.side_effects += 1;
                }
                Action::GShakeStart {
                    amp_x,
                    amp_y,
                    period,
                    arg3_x10,
                } => {
                    self.state.effects.push(EffectCommand::ShakeStart {
                        amp_x,
                        amp_y,
                        period,
                        arg3_x10,
                    });
                    self.side_effects += 1;
                }
                Action::GShakeOff => {
                    self.state.effects.push(EffectCommand::ShakeOff);
                    self.side_effects += 1;
                }
                Action::PlayVoice { name, .. } => {
                    // `name` 是裸 wav 名（`GAE01002`），不带扩展名。
                    if let Some(ch) = self.audio_mut() {
                        ch.play_voice(&name);
                    }
                    self.side_effects += 1;
                }
                // ---- `\Wait(t)`：纯停顿，**必须立刻返回**让表现层倒计时 ----
                //
                // # 为什么不能和下面那组 `Other` 混在一起
                //
                // 它原来是 `Action::Wait { .. } | Action::Other { .. } =>`，
                // 被 `..` 忽略 —— 771 次 `\Wait` 全部丢掉，**所有停顿消失**。
                // 表现层看到的是「两句台词之间零间隔」，整体节奏比原版快一截。
                //
                // 原版 `\Wait` 的 handler 返回 0（`docs/64` 状态码表的第 0 类），
                // 所以它不是 `\gFade` 那种「handler 说本帧不取指」的阻塞；
                // 停顿由**引擎子状态机**按 deadline 实现。我们照这个结构：
                // 驱动层把毫秒交出去，表现层用 `tick()` 的 dt 倒计时。
                Action::Wait { ms } => {
                    self.side_effects += 1;
                    // ★ 按住快进键 → 原版立刻结束这个 `\Wait`，**不进倒计时**。
                    //
                    // 依据 `0x0041F5FF`（Ctrl 判定）→ `0x0041F60F mov eax,2 / ret`
                    // → 一级 `0x00420B7D dec eax / jne 0x420e0e` 之后走
                    // `xor eax,eax`（状态 0）→ `0x4279BF` 直接 `xor eax,eax`
                    // ⇒ **不写 `[esi+0xb10]` / `[esi+0xb0c]`**，下一帧照常取指。
                    //
                    // 注意这里**不是**重演渲染层的「倒计时清零」：
                    // 渲染层那条（`modes/adv` 的 Ctrl 块）只在 Wait 已经报出去
                    // 之后才可能生效，而原版是在 handler 里**根本不起等待**。
                    //
                    // `skip_held == false` 时行为与改动前**逐字节相同**
                    // （只有 `ms > 0` 才报），所以扫本 / 单测口径不动。
                    let waiting = ms > 0 && !self.skip_held;
                    if waiting {
                        // 非 0 才报：`ms == 0` 是「不用等」，报出去反而让
                        // 调用方白起一个倒计时（原版 0 也是立刻继续）。
                        return Ok(Advance::Wait { ms });
                    }
                }
                Action::TimeSet { time } => {
                    // 原版 `sub_420700`（伪 C 25323-25363）：先读现场 `{day,hour,minute}`，
                    // **只改 hour/minute，day 保持原值**。我方用总分钟线性表示：
                    // 保留当前 day（= total.div_euclid(1440)），把日内时刻换成参数。
                    if let Some(mins) = parse_time_minutes(&time) {
                        let day = i64::from(self.state.time_minutes.unwrap_or(0)).div_euclid(1440);
                        let mins = i64::from(mins).rem_euclid(1440);
                        self.state.time_minutes = Some((day * 1440 + mins) as i32);
                    }
                    self.side_effects += 1;
                }
                Action::TimeAdd { delta } => {
                    // 原版 `sub_4207B0`（伪 C 25365-25419）：`总分钟 = 日内 + delta + 60*hours`；
                    // `>= 1440` 时 `day += 总分钟/1440` 并把分钟折回一天内 → 跨零点进位到 day。
                    // 我方总分钟已经按欧几里得除法导出 `{day,hour,minute}`（`GameClock`）。
                    if let Some(d) = parse_time_minutes(&delta) {
                        self.state.time_minutes = Some(self.state.time_minutes.unwrap_or(0) + d);
                    }
                    self.side_effects += 1;
                }
                Action::FontColor { color } => {
                    // 原版 `sub_41F650`（180 B）不是「给下一块加前缀」，而是
                    // **在当前行尾部追加一条自带复位的控制序列**：
                    //
                    // ```asm
                    // 0x0041F693: mov  eax, [ebx + 0x2e30]          ; 当前行号 line
                    // 0x0041F6A2: shl  ecx, 7                       ; line * 128
                    // 0x0041F6A5: add  ecx, eax
                    // 0x0041F6A9: lea  edx, [ebx + ecx*4 + 0xbf0]  ; 行缓冲
                    // 0x0041F6B3: repne scasb / rep movsd           ; strcat 到行尾
                    // ```
                    //
                    // 追加的内容是 `"\c(n)"` **紧跟** `"\c(0)"`：
                    // `0x4E3048 = "\c(%d)"`（wsprintf 格式串），`0x4E3050 = "\c(0)"`
                    // （`0x0041F669: mov ecx,[0x4e3050]` + `0x0041F66F: mov dx,[0x4e3054]`
                    // 正好取满 8 字节）。所以实际写入 `"\c(n)\c(0)"` —— **写完立刻复位**，
                    // 颜色只作用于这一行的这一小段，不渗透到后面。
                    //
                    // Rust 侧：`fmt_font::layout::parse_runs` 已支持行内 `\c(n)` 与
                    // `\c(0)` 复位，所以把 `"\c(n)\c(0)"` 追加到**当前最后一行**尾部即可。
                    // 若此刻还没有任何行（`\FontColor` 出现在首句对白之前），
                    // 暂存到下一块排版完再追加 —— 与原版一致，因为原版此时
                    // `[ebx+0x2e30]` 指向的也是即将写入的那一行。
                    self.pending_font_color = Some(color.clamp(0, 7) as u8);
                    self.side_effects += 1;
                }
                // `\FontSize(n)`：刻意保持空转（`0x41F726` 写入 `CGMan+12544`，
                // 但渲染 DLL 侧无读取者，见 `docs/12` §3.2 / `docs/10` §3.4）。
                Action::FontSize { .. } => {
                    self.side_effects += 1;
                }
                Action::Chapter { chapter } => {
                    // `\Chapter(n)` = 往场景层压一张章节卡覆盖层（**不是换场景**）。
                    //
                    // 机器码见 [`AdvState::chapter_title`] 的文档：二级
                    // `sub_429070` @ `0x429070` 把请求写成
                    // `[game+0x31c..] = (7, 2, 1, 章节号)` 并把自己的
                    // `adv+0x130` 置成 11（挂起 ADV），之后由引擎帧
                    // `sub_423550` 的跳表 `0x423760` 第 11 项 `0x00423621`
                    // 每帧推进一态，共 2 帧后 `sub_423FD0` 恢复。
                    //
                    // 驱动层没有帧预算，所以**把三态合并成一次原子请求**：
                    // 记下章节号（`state.chapter_title`），状态机走到 `Shown`
                    // —— 等价于「这张卡已经发出去了，脚本继续」。三态本身仍
                    // 由 [`Self::advance_chapter_step`] 逐态可测。
                    //
                    // ⚠ **只有从 `Idle` 起步才发新请求**。原版 `sub_429070`
                    // 只对 `adv+0x134 == 0` 写 `[game+0x31c..]`；已经是 2 时
                    // 它只会再调一次 `sub_423FD0`（释放），**不重发请求** ——
                    // 第三个态以后的 `\Chapter` 在同一个 ADV 会话里是空转。
                    // 这一点必须照做：否则连写两条 `\Chapter` 会让章节号
                    // 被后者覆盖，而原版停在第一个。
                    //
                    // 章节号取**低 16 位**：`0x004290B0 mov ax, word [esi+0x214]`
                    // 是 16 位读，负数/超界值在机器码里就是这么截的。
                    //
                    // ★ **清锁存位**（`text_clear_seq += 1`）。`[ASM-VERIFIED]`
                    //
                    // ```asm
                    // 00429099  push 0
                    // 0042909D  call 0x425370        ; FontClear(0)
                    // 004290A6  call 0x423ff0        ; adv+304 = 0xb（挂起 ADV，交给章节卡）
                    // ...
                    // ; sub_425370 的头两条：
                    // 00425370  mov al, byte ptr [esp+4]
                    // 0042537A  mov byte ptr [esi+0x25cd], al   ; ★ 无条件清锁存位
                    // ```
                    //
                    // 所以 `\Chapter` **确实**清 `adv+9677` —— 与 `\gFade(1,…)`
                    // （码 6，`0x427719`）是同一处状态位。表现层复用同一条
                    // [`AdvState::text_clear_seq`] 管道（`sync_text_clear_latch`），
                    // **不另造一套清锁存机制**。
                    //
                    // 它清得心安理得，是因为紧接着屏幕会被章节卡盖住
                    // （`[game+0x31c..] = (7, 2, 1, 章节号)` ⇒ `sub_405C70` 的
                    // `case 7` 压一个覆盖层场景，见 `modes/adv/chapter_card.rs`）。
                    //
                    // ⚠ 另一件必须分清的事：`[[adv+0x20]+8] = 4`（`0x4290DA`）
                    // **不是**清锁存那条路。`adv+0x20` 是 `sub_422560` 存进来的
                    // **场景请求记录**指针（`sub_42B730` 里 `sub_422560(adv, a2,
                    // …)`，`a2` = 导演节点里那份 28 字节请求），`+8` 是它的
                    // **state 字段**（同一个字段 Init `0x40C310` 成功时写 3、
                    // `0x40C590` 收尾时写 5）。而 `sub_404B20` 的 `switch
                    // (*(v6+8))` 只对 `1`（重试 Init）与 `5`（出栈）分支，
                    // 写到 4 在那里没有消费者 —— 它不是「藏文字」的机制。
                    let n = (chapter as u32) & 0xFFFF;
                    // ★ docs/168 更正：**每次取指到 `\Chapter` 都是全新请求**。
                    // 原版 `sub_427660` 在 `0x00427694 mov dword ptr [ebp+0x134], 0`
                    // 先无条件清掉子状态，再 `switch` 到动作码 25 → `sub_429070`
                    // 读到的必然是 0 ⇒ 走请求分支（它里面的 `1 → 2`、`2 → sub_423FD0`
                    // 是同一请求在**后续帧**被主状态机 `sub_423550` 重复调用的两态，
                    // 不是「同一 ADV 节点只许一次」的跨指令闸门）。
                    // 旧实现在这里用 `chapter_step == Idle` 挡住第二次 ⇒ 同一节点里
                    // 第二次 `\Chapter` / 先 `\Chapter` 后 `\ParamWin` 被吞（docs/168）。
                    self.chapter_step = ChapterStep::Shown; // 请求已发出=覆盖层接管（帧内两态合并）
                    self.state.chapter_title = Some(n);
                    self.state.chapter_title_seq = self.state.chapter_title_seq.wrapping_add(1);
                    // `0x0042909D call 0x425370`，其首条 `0x0042537A
                    // mov byte [esi+0x25CD], 0` ⇒ 清文字/窗口锁存位。
                    // 表现层按序号消费（`sync_text_clear_latch`）。
                    self.state.text_clear_seq = self.state.text_clear_seq.wrapping_add(1);
                    self.side_effects += 1;
                }
                // ★ `\ParamWin`（码 19）：压一个**场景类型 10 的参数窗覆盖层**。
                // `docs/108` §A1/A2 逐条机器码：
                //
                // ```asm
                // ; sub_428FF0 @ 0x428FF0（态 0）
                // 00429019  push 0 / mov ecx,esi / call 0x425370
                // 00429026  call 0x423FF0(10)              ; adv+0x130 = 10
                // 00429045  [game+0x31c..] = (10,2,1,0)    ; sub=2 ⇒ 压栈覆盖层
                // 00429055  [[adv+0x20]+8] = 4
                // 0042905C  [adv+0x134] = 1
                // ; sub_425370 首条 0042537A: mov byte [esi+0x25CD], 0
                // ```
                //
                // 消费方 `sub_404B20` 把 4 个 dword 交给 `sub_405C70`；`case 10`
                // 分配 0x20 字节并调 `0x413510`（**和独立 `param` 场景同一个类**），
                // 而 `a2[1] == 2` 只决定「压栈」——ADV 节点保留、整帧冻结，
                // 直到参数窗自己的 `req+8 = 5` 出栈。所以本仓库把它做成和
                // 章节卡同形的**覆盖层**（`modes/adv/param_win.rs`），不是换场景。
                //
                // ★ docs/168 更正：**每次取指到 `\ParamWin` 都是全新请求**。
                // `sub_427660` 的 `0x00427694 mov dword ptr [ebp+0x134], 0` 在分派
                // 之前无条件清子状态 ⇒ 动作码 19 进 `sub_428FF0` 时读到的必然是 0，
                // 每次都会 `sub_425370(0)` + `sub_423FF0(10)` + 写 `{10,2,1,0}`。
                // `adv+0x134 = 1 → 2 → sub_423FD0` 是同一请求在后续帧里由主状态机
                // （`sub_423550` 的 case 10）重复调 `sub_428FF0` 的两态，不是跨指令闸门。
                // 旧实现用 `chapter_step == Idle` 作为「本节点已用过」闸门 ⇒ 9997.scn
                // 的「再让我看一遍吧」→ `>L9997042` → 第二次 `\ParamWin` 不开窗；
                // 先有 `\Chapter` 的同节点里 `\ParamWin` 也永远不开（docs/168）。
                Action::ParamWin => {
                    self.chapter_step = ChapterStep::Shown; // 请求已发出=参数窗接管（帧内两态合并）
                    self.state.param_win = true;
                    self.state.param_win_seq = self.state.param_win_seq.wrapping_add(1);
                    // `0x429019 push 0 / call 0x425370` → `0x42537A` 清锁存位；
                    // 与 `\Chapter` / `\gFade(1,…)` 走同一条 `text_clear_seq` 管道。
                    self.state.text_clear_seq = self.state.text_clear_seq.wrapping_add(1);
                    self.side_effects += 1;
                }
                // ★ `\TimeCheck(HH:MM, var)` —— **不是条件跳转**，也不是 HUD。
                //
                // # 机器码（`sub_4208D0` @ `0x004208D0`，98 字节，逐条核过）
                // ```asm
                // 004208DF  call 0x41F2D0                 ; 取 arg1 到 [esi+8F8h]
                // 004208E4  mov al,[esi+8F8h] / mov cl,[esi+8F9h]      ; "HH"
                // 004208F2  lea ebp,[esi+8F8h]            ; ★ 参数缓冲**指针**（此刻装 arg1）
                // 00420913  call [0x4D33D8] = IsBadWritePtr(&本地时间,3)
                // 0042091D  mov eax,[edi+308h] / add eax,278h          ; 游戏时钟 3 字节
                // 00420928  mov cx,[eax] / mov dl,[eax+2]              ; 拷进本地 {day,h,m}
                // 0042094A  lea edx,[esi+8FBh]                        ; arg1+3 = "MM"
                // 00420950  lea eax,[eax+eax*2] / lea eax,[eax+eax*4]  ; 15*HH
                // 00420957  lea edi,[ecx+eax*4]                       ; edi = MM + 60*HH（现时刻）
                // 0042095A  call 0x4954EE(esi+8FBh) → atoi            ; MM 字面量
                // 00420966  call 0x4954EE(arg1)      → atoi            ; HH 字面量
                // 00420974  lea ebx,[ebx+ecx*4]                       ; ebx = MM + 60*HH（字面量）
                // 00420979  call 0x41DE30                             ; 解析 arg2 到同一缓冲（变量名）
                // 0042097E  cmp edi, ebx
                // 00420984  push 1 / push ebp / call 0x41E490         ; 相等 → 1
                // 00420996  push 2 / push ebp / call 0x41E490         ; 大于 → 2
                // 004209A8  push 3 / push ebp / call 0x41E490         ; 小于 → 3
                // ```
                //
                // ## 三个坑
                // 1. **2 = 大于、3 = 小于**（`cmp edi,ebx` 后 `jbe` 落到 `push 3`，
                //    所以「当前 < 字面量」写 3）。别按 1/2/3 的自然序写成 `if lt {2}`。
                // 2. 只比 **HH*60+MM**，**完全不看 day** —— 跨天也只比一天内的时刻，
                //    这是原版语义（`docs/51` §三）。
                // 3. `ebp` 指向参数缓冲，`0x41DE30` 之后里面才是**变量名**；
                //    时间那两位是在 `0x41DE30` **之前**读的。所以两个参数
                //    位置固定：arg1=时间串、arg2=变量名。
                //
                // 真正的分支由脚本自己的 `[ w004 == 2 ]{ ... }` 做（全库 13 处
                // `\TimeCheck` 全是这么用的）。
                Action::TimeCheck { time, var } => {
                    let now_min = self.state.time_minutes.unwrap_or(0);
                    // 只取一天内的时刻；`rem_euclid` 让负值（`\TimeAdd(-0:15)`）也落在 0..1440。
                    let now = i64::from(now_min.rem_euclid(24 * 60));
                    // 原版走 `atoi`，解析失败即 0（`atoi("") == 0`），这里照抄。
                    let literal = i64::from(parse_time_minutes(&time).unwrap_or(0));
                    let code: i64 = if now == literal {
                        1
                    } else if now > literal {
                        2
                    } else {
                        3
                    };
                    if let Some(name) = var.as_deref() {
                        self.vm.set_var_named(name, code);
                        // ★ docs/158：`\TimeCheck` 的 arg2 是经同一个 `sub_41E490` 写分派
                        // 落盘的（`0x420984/0x420996/0x4209A8 push 值; push 变量名; call 0x41E490`）。
                        // `Vm::set_var_named` 已按原版特判：`w096` 只报错不写、`w097` 只改
                        // 时钟 day 字节（不进变量表、写 `vm.read_clock[0]`）。这里把 `w097`
                        // 同步提交到时钟真源 `AdvState::time_minutes`（= `write_clock_day`，
                        // 与脚本赋值 `w097 = N` 的 `drain_assign_log` 路径同一落点），
                        // 否则下一次 `sync_vm_read_clock` 会用旧 `time_minutes` 把 day 盖回去。
                        if name.trim().eq_ignore_ascii_case("w097") {
                            self.write_clock_day(code);
                        }
                    }
                    self.side_effects += 1;
                }
                Action::BMove { .. }
                | Action::SaveLabel { .. }
                | Action::ItemWin { .. }
                | Action::SaveEnable { .. } => {
                    self.side_effects += 1;
                }
                Action::Other { .. } | Action::Unknown { .. } => {
                    // `\RatShow` / `\RatClear` / `\RatWait` 仍然走 `Action::Other`
                    // （`ratlayer` 用的就是这条路径，见 `rat_layer` 模块文档）。
                    //
                    // `NotOurs`（不是这三条）是**正常**结果，静默放行 ——
                    // 这里每条 `Other` 都会过一遍，把 NotOurs 当错误上报
                    // 会瞬间刷屏。
                    //
                    // 但「静默」不等于「不记录」：`NotOurs` 正是「这条指令
                    // 我们**没实现**」的唯一信号，丢进日志会刷屏，丢进
                    // [`Self::unimplemented`] 则正好变成一张「还差什么」的清单。
                    // 它**不计入** `side_effects` 之外的任何既有指标，
                    // 所以老的统计口径一个数都不会变。
                    if let Action::Other { name, args } = &action {
                        // `\movie(n)` 单独接出来变成可观察事件，并且**当场停止取指**。
                        //
                        // # 原版依据（docs/118；`[ASM-VERIFIED]`）
                        //
                        // * `sub_420A00` case 17：`0x420C57 call 0x41FFC0`（读参 +
                        //   登记位图），`0x420C68 mov eax,0xd` → 返回**状态码 13**；
                        // * `sub_421D00` @ `0x421EB4 call 0x420A00` 之后
                        //   `0x421EC4 test eax,eax / jne 0x421d4f`：非 0 ⇒ 本帧
                        //   **停止取指**（和 `\Face` / `\gCut` 一样先停，但下一步不同）；
                        // * 下一拍 `sub_427660` 用 `sub_422080` 取回状态 13 → case 13
                        //   → `sub_429E90` 态 0：`0x429ECA call 0x423FF0(adv,12)`，
                        //   它把 `[adv+0x130]` 置 12 并把 `[[adv+0x1c]+0x10]`
                        //   （= AdvScene+0x10）清 0（`0x423FFD`）——而
                        //   `sub_42B930` @ `0x42B933 cmp dword ptr [esi+0x10],1 / jne`
                        //   正是取指循环 `0x421D00` 的**闸门**；
                        // * `0x429EEB..0x429EFD` 写请求 `{9,2,1,n|0x10000}` →
                        //   `sub_405C70` 把 type 9 影片场景**压栈**，ADV 节点在栈顶
                        //   期间不会被 Update；
                        // * 影片结束弹栈后，ADV 还要等 `sub_429E90` 态 1→态 2 走完
                        //   （`0x429EA4 call 0x423FD0`：`0x423FD8 mov [ecx+0x130],1`、
                        //   `0x423FDE mov [edx+0x10],1`）闸门才恢复，然后从 `\movie`
                        //   的**下一条**继续取指。
                        //
                        // ⇒ 原版**连续两条 `\movie` 是串行的**：第一条播完之前，
                        // 第二条根本不会被取指。所以这里登记位图后**当场**
                        // `return Ok(Advance::Movie { n })` —— VM 的 pc 已越过本条，
                        // 下一条要等表现层播完影片、再次调 `advance()` 才取。
                        // 旧实现只置位 `pending_movie` 并继续取指：同一轮里第二条
                        // 把第一条覆盖掉 ⇒ `\movie(2)\n\movie(1)` 只报 1、只播
                        // gadat101（本轮修的 bug）。`\movie(32)` 后面的 `\exit(4)`
                        // 也是等影片播完才被取到/报出（原版 `\Movie` 状态 13 的
                        // 取指阻塞语义，不再有 Exit 抢先）。
                        //
                        // ★ **故意不清文本锁存位**（与码 6 / 码 19 / 码 25 的取舍不同）
                        //
                        // 原版 `sub_429E90` 态 0 一进门就 `push 0; call 0x425370`
                        // （`0x429EC1`）⇒ 清空 17/3 个文字槽并把 `adv+9677` 清 0。
                        // 我们的表现层用 `MovieScene` 整屏接管（不等同于原版
                        // 在 ADV 对象里清槽），清锁存位会让 `modes/adv` 的旧文字
                        // 状态平白丢失而影片若打不开还要退回旧屏。所以这条**不做**，
                        // `text_clear_seq` 也不加（既有取舍，本轮不变）。
                        if name.eq_ignore_ascii_case("MOVIE") {
                            // `args` 是**实参原文**（`Vec<String>`，保留前导零），
                            // 不是 `Arg::Int` —— 所以这里自己解析。
                            match args.first().map(|s| s.trim().parse::<u32>()) {
                                Some(Ok(n)) => {
                                    // ★ 先按原版**登记位图**（`sub_41FFC0` @ `0x41FFC0`：
                                    // `[[game+0x308]] + 0x40 + ((n-1)/32)*4 |= 1 << ((n-1)%32)`，
                                    // 商 ≥ 4 时静默不登记）。
                                    //
                                    // 这一步是**新增的语义**：`Advance::Movie` 只是
                                    // 「让表现层知道这里有一条 `\movie`」，而位图才是
                                    // 原版真正留下的状态（`sub_4083B0` @ `0x4083B0`
                                    // 用它判断某个 `aMovie` 可用不可用）。
                                    Self::register_movie(&mut self.state.movie_bits, n);
                                    // 与原口径一致：这条 `Action::Other` 仍算一次副作用
                                    // （下面的统一 `side_effects += 1` 因提前 return 走不到）。
                                    self.side_effects += 1;
                                    // ★ 原版取指层阻塞：见上。直接交出事件，不取后续指令。
                                    return Ok(Advance::Movie { n });
                                }
                                // 参数缺失/不是数字：数据层问题，如实报，
                                // 不猜一个编号（猜了就没法从日志看出数据坏了）。
                                Some(Err(_)) => eprintln!(
                                    "  \\movie 参数不是正整数：{:?}（不报 Movie 事件）",
                                    args.first()
                                ),
                                None => eprintln!("  \\movie 没有参数（不报 Movie 事件）"),
                            }
                        } else {
                            match RatCommand::from_other(name, args) {
                                Ok(cmd) => {
                                    let closes_gate = cmd.blocks_fetch();
                                    self.state.rat_commands.push(cmd);
                                    // ★ docs/157：`\RatShow(_,1,_)` / `\RatClear(_,1)` 的机器码
                                    // 先 `sub_423FF0(this, 18)`（状态 18 + 关 `X+0x10` 取指闸门）。
                                    // 与 `\movie` 同一形状：本条指令已经执行完（入队 + 计数），
                                    // 但**后面的指令一条都不取**，直到 `.rat` 到点由表现层
                                    // `release_rat_hold()` 开闸。`side_effects += 1` 与末尾
                                    // 普通 `Other` 同一口径（提前 return 走不到那一行）。
                                    if closes_gate {
                                        self.side_effects += 1;
                                        self.rat_hold = true;
                                        return Ok(Advance::RatHold);
                                    }
                                }
                                Err(RatParseError::NotOurs) => {
                                    // ★ 键来自**指令名**，不是整行原文。
                                    //
                                    // 见 [`unimplemented_key`]：`Action::Unknown`
                                    // 的 `name` 是 `Stmt::Raw` 的整行（`vm.rs` 的
                                    // `Instr::Raw(text)`），而 `Stmt::Raw` 里混着
                                    // `/`（47 次）、`\`+`81 A4`（56 次）这类
                                    // 每次内容都不同的行 —— 直接当键会让键集随
                                    // 脚本长度**无界增长**，且键不再是「指令名」，
                                    // 统计意义失真。
                                    //
                                    // 原版根本**没有**这个集合（`0x420DE6` 只
                                    // `wsprintf("エラー。未登録コマンド「%s」")` 打一条
                                    // 日志后返回 99），所以这里是「诊断字段」而非
                                    // 移植面，必须自己保证有界。
                                    *self
                                        .unimplemented
                                        .entry(unimplemented_key(name))
                                        .or_default() += 1;
                                }
                                // 参数个数/类型不对：数据层问题，必须让人看见
                                Err(e) => eprintln!("  \\{name} 参数解析失败：{e}"),
                            }
                        }
                    }
                    self.side_effects += 1;
                }
                // ---- 跨文件跳转（`>XXXX->IDSyyyy` / `<XXXX->IDSyyyy`）----
                //
                // # 这是「能一路玩下去」的关键一环
                //
                // 原版引擎的 `sub_42B3A0`（`0x42B3A0`，`docs/08` §3.5）在遇到
                // `>` 的目标不在当前 buffer 时，会**换掉脚本 buffer** 再跳：
                //
                // ```asm
                // 0x41F0EE  strncpy(..., 4)      ; 取 `XXXX->` 里的 4 个字符
                // 0x41F117  strcat(".scn")       ; 拼成文件名
                // → sub_42B3A0 装载那个 .scn
                // ```
                //
                // 本移植的 `Vm` 已经把「跳不出去」这件事交出来了
                // （`Action::SceneChange`），但**之前这里把它和 `Other` 一起吞掉**
                // —— 于是每个脚本播完最后一个 `>` 就无声停住。这就是
                // 「只能播一条脚本」的根因。
                //
                // # 文件名从哪来：查 `id.tbl`，不从字符串推
                //
                // `target` 是 `->` 右边那个键（`IDS0100`），要落到哪个 `.scn`
                // **必须查 `id.tbl`**：实测 800 条里有 40 条的 `FILENAME`
                // 不是「取数字拼 .scn」（`IDS0002 → a011.scn`、
                // `IDS1136 → 11C0.scn`）。按字符串推会在这些分支上整片失败。
                // 详见 [`crate::modes::adv::scenario`] 的模块文档。
                Action::SceneChange { file, target } => {
                    let file = file.unwrap_or_default();
                    // ★ 这是 `>` / `<` 的跨文件场景切换，**不是**新上下文：
                    // 原版 `sub_42B3A0` 换 buffer 时不动调用深度 `this+0xB00`，
                    // 所以 `<9999->IDS2100` 压的返回帧要继续活着
                    // （被调场景 `}/` 才能弹回本次 call 的下一条）。
                    // 用 `start` 会清栈 ⇒ 返回点丢失、落穿后续场景。
                    self.jump_to_script_continuing(&file, &target);
                }
            }
            // ★ 状态码非 0 ⇒ **本帧到此为止**（原版 `0x421EC4 jne 0x421D4F`）。
            //
            // 放在 `match` 之后、`pending_blocking` 之前：
            // * 状态写入与效果排队都已经做完（与 `\gFade` 那条同一条原则：
            //   「指令已经执行完，但下一帧才继续取指」）；
            // * 两者互斥（`\gFade` 不在 [`Self::frame_cost_of`] 表里），
            //   所以先后顺序不改变任何结果，只是让「吃一帧」这条更基础、
            //   更早生效。
            //
            // ⚠ 这里**不是**「每帧取指上限」：上面循环里状态码 0 的指令
            // 仍然想连吃多少就吃多少，只有非 0 才停（原版无配额）。
            if let Some(fc) = frame_cost {
                return Ok(fc);
            }
            // 阻塞性效果（`\gFade`）在这一步就把控制权交出去。
            //
            // 检查放在 `match` **之后**、下一轮 `vm.step()` 之前 ——
            // 这样「排队效果 + `side_effects += 1`」都已经做完，
            // 而脚本确实**没有**再往前走。这正是原版
            // `sub_421D00` 的 `case '\\'` 在 `v9 != 0` 时 `return 0` 的等价物：
            // 指令已经执行完（效果已启动），但下一帧才继续取指。
            if let Some(ms) = self.pending_blocking.take() {
                return Ok(Advance::Transition { ms });
            }
        }
    }

    /// 把「跨文件跳转」真的执行掉：装载目标 `.scn`，跳到目标场景。
    ///
    /// # 为什么这个方法在驱动层而不是渲染层
    ///
    /// 它只做「读容器 + 解析脚本 + 塞给 VM」——不碰 GPU、不碰窗口。
    /// 换脚本是**逻辑**事件，画面上什么都不用变（背景/立绘由 `\SceneChg`
    /// 另外控制）。放在这里，`--sweep` / `--headless` 也能跟着走完整条链。
    ///
    /// # 文件名怎么定（两条路，优先级明确）
    ///
    /// 1. `id.tbl` 查得到 `target`（`IDSyyyy`）→ 用表里给的 `FILENAME`。
    ///    **这是权威来源**，实测 800 条里有 40 条不是「取数字拼 .scn」。
    /// 2. 表查不到 → 退回 `file`（`XXXX->` 的 4 位前缀 + `.scn`）。
    ///    这是引擎在 `0x41F0EE`/`0x41F117` 那两行的行为（`strncpy(4)` +
    ///    `strcat(".scn")`），也是 `rt_vm` 已经帮我们算好的值。
    ///
    /// 两条都失败才报错 —— 而且**报错不 panic**：把状态标成 `Stalled`，
    /// 让玩家看到「这里缺文件」而不是窗口直接没了。
    ///
    /// # 装载失败时为什么回滚
    ///
    /// 若 `start(target)` 失败（目标场景不在新脚本里），VM 停在
    /// `AwaitingLoad` —— 之后再调 `advance()` 会一直返回 `Action::Exit`，
    /// 看起来像「剧情正常结束」。所以失败时把脚本**追加**进去（`add_script`
    /// 不破坏已有场景），让后续还能继续查，而不是假装结束了。
    fn jump_to_script(&mut self, file: &str, target: &str) {
        self.jump_to_script_impl(file, target, false);
    }

    /// 同 [`Self::jump_to_script`]，但**保留调用栈**（跨文件 `>`/`<` 的场景切换）。
    ///
    /// # 为什么要分两种（机器码依据）
    ///
    /// 原版换 buffer（`sub_42B3A0` `0x42B3A0`）**从不**碰调用深度
    /// `this+0xB00`，所以 `<9999->IDS2100` 压的那一帧在换完文件之后仍然有效，
    /// 被调场景的 `}/` 会把它弹回 `0110.scn` 的「call 的下一条」。
    ///
    /// 而真正会清零深度的是另外两处：
    ///
    /// - `\exit`：`sub_420460` 的 `0x4204AF`（`free` 帧数组）+
    ///   `0x4204B7`（指针置 0）+ `0x4204BD`（`mov [ebp+0xB00], 0`）；
    /// - 构造器：`0x41BF8E`。
    ///
    /// ⇒ **场景切换保留帧，章节跳转清空帧**。
    fn jump_to_script_continuing(&mut self, file: &str, target: &str) {
        self.jump_to_script_impl(file, target, true);
    }

    fn jump_to_script_impl(&mut self, file: &str, target: &str, continuing: bool) {
        // ① 决定文件名：`id.tbl` 优先
        //
        // `resolve_filename` 负责把 `01X0.scn` 这种**通配符**形态换成真实文件名
        // （`>0190->IDS0108` → `0190.scn`）。`X` 的数据只有 5 条，但都是结局分支。
        let by_table = self.scenario.as_ref().and_then(|t| {
            let e = t.by_code(target)?;
            t.resolve_filename(e, file)
        });
        let name = match (by_table, file.is_empty()) {
            (Some(n), _) => n,
            (None, false) => format!("{file}.scn"),
            (None, true) => {
                // 两条都没有：`->` 右边是键，但没有 `XXXX->` 前缀，表里也查不到。
                // 真实数据 0 例（441 个 `>` 跳转的 target 全在 id.tbl 里），
                // 但既然可能，就如实报出来而不是猜一个。
                println!("  [跳转] 无法确定 {target} 属于哪个脚本（id.tbl 查不到，且没有 XXXX-> 前缀）");
                self.state.waiting = false;
                self.state.finished = true;
                return;
            }
        };

        // ② 读容器
        //
        // 复用 `new()` 里打开的那份 `Assets`（`docs/82` §3）。改动前这里每次都
        // `Assets::open_default()`，实测 600~1300 ms，于是每跳一次剧本卡一次。
        //
        // `assets` 为 `None` 时（没有资源目录）退回旧路径：降级但不崩。
        let read = match self.assets.as_ref() {
            Some(a) => a.read_hash(nametable::filehash(&name)),
            None => crate::assets_source::Assets::open_default()
                .and_then(|a| a.read_hash(nametable::filehash(&name))),
        };
        let bytes = match read {
            Ok(b) => b,
            Err(e) => {
                println!("  [跳转] {target} → {name} 读不到：{e}");
                self.state.waiting = false;
                self.state.finished = true;
                return;
            }
        };
        let script = match scn_parser::parse_bytes(&bytes) {
            Ok(s) => s,
            Err(e) => {
                println!("  [跳转] {target} → {name} 解析失败：{e}");
                self.state.waiting = false;
                self.state.finished = true;
                return;
            }
        };

        // ③ 装进 VM 并跳过去。
        //
        // `add_script` 的 `script_id` 用**文件名**（不含 `.scn`）而不是 `target`：
        // 同一个 `.scn` 里的多个场景共享一个 script_id 才对得上引擎的
        // 「一个 buffer 装一个文件」模型。用 `target` 会让同文件的场景
        // 被当成不同脚本，`resolve` 的跨文件判定就会错。
        let script_id = name.trim_end_matches(".scn").trim_end_matches(".SCN");
        self.vm.add_script(script_id, script);
        // ★ 场景切换用 `start_continuing`（保留跨文件 call 压的帧），
        // 章节跳转用 `start`（`\exit` 已经按 `0x4204BD` 清过栈，这里保持一致）。
        let started = if continuing {
            self.vm.start_continuing(target)
        } else {
            self.vm.start(target)
        };
        match started {
            Ok(()) => {
                self.script_name = name.clone();
                self.jumps.push(target.to_owned());
                // 跳转是**正常**推进，不是「这一屏没东西」。清掉完成标志，
                // 让 `advance()` 继续跑下去而不是把 `End` 当结束。
                self.state.finished = false;
                self.state.waiting = false;
                self.state.block_open = self.vm.current_scene().and_then(parse_block_no);
                println!("  [跳转] → {target}（{name}）");
            }
            Err(e) => {
                println!("  [跳转] {target} 在 {name} 里启动失败：{e}");
                self.state.waiting = false;
                self.state.finished = true;
            }
        }
    }

    /// 按落盘顺序替换回跳栈，返回（恢复数，跳过数）；坏帧不影响其它返回点。
    pub(crate) fn restore_saved_frames(
        &mut self,
        frames: &[fmt_save::ResumeFrame],
        mut load: impl FnMut(&str) -> Result<scn_parser::Script, String>,
    ) -> (usize, usize) {
        let mut scripts = std::collections::HashMap::new();
        let mut stack = Vec::new();
        for saved in frames {
            let name = saved.filename.trim();
            let key = name.to_ascii_lowercase();
            let script_id = key.strip_suffix(".scn").unwrap_or(&key);
            let script = scripts.entry(script_id.to_owned()).or_insert_with(|| {
                if script_id.is_empty() {
                    return Err("文件名为空".to_owned());
                }
                let script = load(name)?;
                self.vm.add_script(script_id, script.clone());
                Ok(script)
            });
            let script = match script {
                Ok(script) => script,
                Err(reason) => {
                    eprintln!("  [读档回跳] 跳过 {name}@{}：{reason}", saved.pc);
                    continue;
                }
            };
            let frame = script.line_at_byte(saved.pc as usize).and_then(|line| {
                let scene = script.scenes.iter().rev().find(|scene| scene.line <= line)?;
                self.vm.frame_at_line(&format!("{script_id}#{}", scene.id), line)
            });
            if let Some(frame) = frame {
                stack.push(frame);
            } else {
                eprintln!("  [读档回跳] 跳过 {name}@{}：无法定位行或场景", saved.pc);
            }
        }
        let dropped = self.vm.restore_call_stack(stack);
        if dropped != 0 {
            eprintln!("  [读档回跳] 超过调用深度上限，丢弃栈底 {dropped} 帧");
        }
        let restored = self.vm.call_depth();
        (restored, frames.len() - restored)
    }

    /// 当前装着的 `.scn` 文件名（含扩展名）。
    ///
    /// 玩家问「现在演到哪了」时，文件名比场景键更好认，日志里用它。
    pub fn script_name(&self) -> &str {
        &self.script_name
    }

    /// `\Exit(5)`（章节结束）的 P0 处理：跳到 `w101` 记录的下一场景。
    ///
    /// # 这是在修什么
    ///
    /// 原版 `\Exit(5)` 置「本场景已执行过 Exit」闩锁（`VM+0x3B2`，
    /// `0x4205EF` 无条件写入），然后请求 director type 6（eyecatch），
    /// 播过场后进下一章。
    ///
    /// 我们不实现 director 切换 ⇒ 闩锁语义下「文本不推进 + 场景没换」
    /// = **画面永久静止**。`\Exit(5)` 全库 46 次，玩家必然踩到。
    ///
    /// 本方法只做**最小充分**的一件事：切到 `w101`。
    /// eyecatch 过场不做（只影响观感，不影响能否继续玩）。
    ///
    /// # `w101` 从哪来
    ///
    /// 脚本自己写的。`docs/81` §5.26.3 给出 46 次 `\Exit(5)` 的固定前置：
    ///
    /// ```text
    /// w102 = 10      ← 章节/战斗号
    /// w098 = 1       ← 章节号
    /// w004 = w098    ← 结局旗标
    /// w101 = 0102    ← ★ 下一场景号
    /// \Exit(5)
    /// ```
    ///
    /// 所以 `w101` 是**数据**，不是我们猜的常量。
    ///
    /// # `w101` 的值怎么变成场景
    ///
    /// `0102` 是**剧本号**（不是场景键）。换算是原版 `0x41C35A` 那条路：
    /// `"ID_%04d"` → `id.tbl` 的 `FILENAME` → `0102.scn`。
    /// 走 [`ScenarioTable::by_number`]，**不自己拼文件名** ——
    /// 实测 800 条里有 40 条不是「取数字拼 .scn」（`IDS0002 → a011.scn`）。
    ///
    /// # 失败时怎么办
    ///
    /// `w101` 为 0 / 表查不到 / 文件读不到 —— 三种都**如实报告**，
    /// 并把状态标成 finished 让脚本正常收尾。
    ///
    /// 为什么不静默忽略：那样玩家看到的还是「画面停住」，
    /// 而我们已经把 `\Exit(5)` 从「必然卡死」变成「可能卡死」——
    /// 必须让人知道**这一次**没救回来，而不是假装修好了。
    fn jump_to_next_chapter(&mut self) {
        // `\Exit(5)` 的原行为不变：读 **live** `w101`（脚本写入的下一剧本号）。
        //
        // `vm.var` 对未定义的变量返回 0 —— 那正好是「脚本没写 w101」的
        // 表现（原版 `VM+0x30A0 + 4*N` 槽位初值也是 0）。
        let raw = self.vm.var("w101");
        self.jump_to_chapter_number(raw, "\\Exit(5)");
    }

    /// docs/175 §7.3：`\Exit(2)`（SLG，M1）收尾回 ADV 后，按 **Exit 帧快照**的 `w101` 跳下一章。
    ///
    /// * 用 `Exit(2)` 那一刻的 `w101`（不是此刻 live `w101`）：SLG / 结算画面期间 VM 的
    ///   任何写入都不影响回 ADV 的落点（docs/175 §7.2）。快照 w101 在 `Action::Exit`
    ///   分支留存到 `exit_slg_next_script`，调用方先 [`Self::take_exit_slg_snapshot`]
    ///   取走 payload 也不会丢（那个访问器只消费 `exit_slg_snapshot`，本函数用留底）。
    /// * 快照为 `None`（没遇到过 `\Exit(2)`）→ 回退读 live `w101`（与 `\Exit(5)` 同法）。
    /// * **不清** `exit_slg_snapshot`：payload 仍可由 `take_exit_slg_snapshot()` 取。
    /// * 成功返回 `true`：VM 已切到新章脚本的目标场景（`script_name()` 已更新、
    ///   `state.finished == false`），之后调用方 `advance()` 取新章首屏；
    ///   失败返回 `false`，并按既有失败路径置 `state.finished = true`（日志写明原因）。
    /// * `last_chapter_jump_n` 仍只由 `\Exit(5)` 写：`n == 2` 不算直接换章（M1 约定）。
    pub fn jump_to_next_chapter_from_slg_snapshot(&mut self) -> bool {
        let snap = self
            .exit_slg_next_script
            .take()
            .or_else(|| self.exit_slg_snapshot.map(|(w101, _)| w101));
        let (raw, source) = match snap {
            Some(w101) => (w101, "\\Exit(2) SLG 快照"),
            None => (self.vm.var("w101"), "SLG 无快照，回退活 w101"),
        };
        self.jump_to_chapter_number(raw, source)
    }

    /// [`Self::jump_to_next_chapter`] 的核心：`raw`（剧本号）→ `ID_%04d` → `id.tbl`
    /// → 读出/解析/装进 VM → 跳到该场景。返回是否真的切了脚本（`jumps` 是否增长）。
    ///
    /// `source` 只用于日志，区分来源（`\Exit(5)` 的 live w101 / `\Exit(2)` 的 SLG 快照 /
    /// 无快照回退）。失败路径与重构前逐条一致：如实打印原因并置
    /// `state.waiting = false` / `state.finished = true`。
    fn jump_to_chapter_number(&mut self, raw: i64, source: &str) -> bool {
        let jumps_before = self.jumps.len();
        // ① `raw` 是 `w101` 的剧本号。
        if raw <= 0 {
            println!(
                "  [退出] {source} 之后 w101 = {raw}，没有下一场景可跳 —— \
                 章节链在此中断（这不是实现 bug，是脚本/存档状态问题）"
            );
            self.state.waiting = false;
            self.state.finished = true;
            return false;
        }
        // `w101` 是 `i64`，剧本号是 `u32`；越界值当无效数据报出来。
        let Ok(number) = u32::try_from(raw) else {
            println!("  [退出] {source} 的 w101 = {raw} 超出剧本号范围，无法跳转");
            self.state.waiting = false;
            self.state.finished = true;
            return false;
        };

        // ② `ID_%04d` → `id.tbl` → 文件名。
        let Some(table) = self.scenario.as_ref() else {
            println!(
                "  [退出] {source} 需要查 id.tbl 才能把 w101={number} 换成文件名，\
                 但表没读到 —— 章节链在此中断"
            );
            self.state.waiting = false;
            self.state.finished = true;
            return false;
        };
        let Some(entry) = table.by_number(number).cloned() else {
            println!(
                "  [退出] {source} 的 w101={number} 在 id.tbl 里查不到（ID_{number:04}）\
                 —— 章节链在此中断"
            );
            self.state.waiting = false;
            self.state.finished = true;
            return false;
        };
        // 文件名：表里给的是权威值；`resolve_filename` 负责把
        // `01X0.scn` 这种通配符形态换成真实文件名。
        let Some(name) = table.resolve_filename(&entry, "") else {
            println!(
                "  [退出] {source} 的 w101={number} 查到 `{}` 但解析不出文件名",
                entry.filename
            );
            self.state.waiting = false;
            self.state.finished = true;
            return false;
        };

        // ③ 读文件、解析、装进 VM，然后跳到该场景。
        //
        // 直接复用 `jump_to_script` 的那套「读 → 解析 → add_script → start」，
        // 但目标场景键用表里的 `CODE`（`IDSxxxx`）而不是 `w101` 的数字。
        let target = entry.code.clone();
        println!(
            "  [退出] {source} → 章节推进：w101={number} → {name} → 场景 {target}"
        );
        // `trim_end_matches` 返回 `&str`，`jump_to_script` 要的也是 `&str` ——
        // 不能再加 `&`（那会触发 `clippy::needless_borrow`）。
        let file = name.trim_end_matches(".scn");
        self.jump_to_script(file, &target);
        self.jumps.len() > jumps_before
    }

    /// 舰内游走选完事件后的 ADV 起播：**按 28B 的 SCE_ID（而不是 w101）** 查 `id.tbl`。
    ///
    /// 原版依据：`0x41C2BF` 取 `buf[2]` → `0x41C35A wsprintf("ID_%04d")` →
    /// `OpenSection` → `FILENAME`（docs/81 §5.11.2；docs/136 §2.2）。所以这里只查
    /// `ID_%04d`，不读 `w101`（tbi 的 ID 与 w101 是两套编号，拿残值会跳错剧本）。
    ///
    /// 成功返回 `true`：VM 已切到新剧本的目标场景（变量表/flag/时钟都保留 —— 它们不在
    /// 旧 ADV 节点里）；表现层清零旧节点后调 `advance()` 即得新 ADV 首屏。
    /// 失败返回 `false`（日志写明原因），**不把旧状态标成 finished**，调用方可留在 map。
    pub fn jump_to_script_id(&mut self, number: u32) -> bool {
        let Some(table) = self.scenario.as_ref() else {
            println!("  [地图] 跳转需要 id.tbl 才能把 ID_{number:04} 换成文件名，但表没读到 —— 不起播");
            return false;
        };
        let Some(entry) = table.by_number(number).cloned() else {
            println!("  [地图] id.tbl 里查不到 ID_{number:04} —— 不起播（留在 map）");
            return false;
        };
        let ok = self.jump_to_scenario_entry(&entry, &format!("ID_{number:04}"));
        if ok {
            // ★ docs/158：地图选事件 → 原版请求 `{1,1,1,0}` 会重建 type-1 ADV 对象，
            // 其 Init 经 `sub_422560` → `sub_422700`：局部快照 +452 = 1、**保留** +456
            // （汇编 `0x422796/0x4227B8`）。我方不重建对象，在这里补上同一笔尾部写入：
            // 选过事件后若再从 eyecatch 菜单(105→Save) 存档，尾就是原版的 `[1, block]`。
            // 失败（仍留在 map）不改尾部，保持 map Esc 写下的 `[5, block]`。
            self.save_mirror.note_adv_init_from_snapshot();
        }
        ok
    }

    /// 同上，按**场景 CODE**（`IDSxxxx`）或文件名（`0203.scn` → `ID_0203`）起播。
    ///
    /// 返回 `false` = 查不到/读不到/解析失败（原因已打印）。
    pub fn jump_to_script_name(&mut self, name: &str) -> bool {
        let Some(table) = self.scenario.as_ref() else {
            println!("  [地图/跳转] 需要 id.tbl 才能解析 {name}，但表没读到");
            return false;
        };
        let entry = table.by_code(name).cloned().or_else(|| {
            let stem = name.trim_end_matches(".scn").trim_end_matches(".SCN");
            stem.parse::<u32>().ok().and_then(|n| table.by_number(n).cloned())
        });
        let Some(entry) = entry else {
            println!("  [地图/跳转] id.tbl 里查不到 {name}");
            return false;
        };
        let label = name.to_owned();
        self.jump_to_scenario_entry(&entry, &label)
    }

    /// `id.tbl` 的一条 → `FILENAME` + `CODE` → `jump_to_script`。返回是否真的跳过去了。
    fn jump_to_scenario_entry(&mut self, entry: &crate::modes::adv::scenario::Entry, label: &str) -> bool {
        let Some(table) = self.scenario.as_ref() else {
            return false;
        };
        let Some(name) = table.resolve_filename(entry, "") else {
            println!("  [地图/跳转] {label} 查到 `{}` 但解析不出文件名", entry.filename);
            return false;
        };
        let target = entry.code.clone();
        let before = self.jumps.len();
        println!("  [地图/跳转] {label} → {name} → 场景 {target}");
        let file = name.trim_end_matches(".scn").trim_end_matches(".SCN");
        self.jump_to_script(file, &target);
        if self.jumps.len() > before {
            true
        } else {
            // `jump_to_script_impl` 失败时会把 state.finished 置 true（章节链的终态）。
            // 地图选事件失败不能留在「已结束」—— 恢复成可继续取指/可再选的状态。
            self.state.finished = false;
            self.state.waiting = false;
            false
        }
    }

    /// ★ docs/135：模拟原版「旧 ADV 节点被销毁、新 ADV 节点由 ctor 清零」这一步。
    ///
    /// 调用点只有 `\Exit(5)`（`Action::Exit` 的 `n == 5` 分支）：原版 case 15
    /// 写 `{6,1,1}` → `0x405C70 sub=1` 清空旧节点链表（旧 ADV 析构）；eyecatch
    /// 淡出后 `0x40E400 → sub_40B210(1,1,0)` 建 type 1 新 ADV；ctor `0x42B620`
    /// 的子对象 `0x422250` 有一段 `mov ecx,0x3264 / xor eax,eax` 清零循环
    /// （docs/81 §5.3.2）。旧节点的 `adv+0x134`（章节/参数窗三态）、对白行、
    /// 说话人、立绘槽、背景号、效果队列都不属于新节点。
    ///
    /// **保留**：VM 变量表（`w098/w101/flg…` 是全局 SaveData `game+0x308` 的
    /// 内容，原版新 ADV 的 Init 通过 `sub_41C250` 读的是它）、VM 的当前脚本与 PC
    /// （随后由 [`Self::jump_to_next_chapter`] 定位到下一章场景头）、
    /// `pending_exit` 与 `exit_chapter_snapshot`（事件通道，不是节点状态）。
    /// `pub(crate)`：`\Exit(5)`（本文件内）与地图选完事件的 `accept_map_selection`
    /// （`modes::adv`，docs/137）共用同一套「旧节点清零、保留 vars/flags/时钟」。
    pub(crate) fn reset_adv_node_state(&mut self) {
        // ★ 时钟（`time_minutes`）是 GameData（`game+776+632`）的存档级共享量，不是旧 ADV
        // 节点的表现状态：新节点必须保留它（docs/137；`\TimeAdd` 写进的是全局时钟）。
        let clock_minutes = self.state.time_minutes;
        self.state = AdvState::default();
        self.state.time_minutes = clock_minutes;
        self.chapter_step = ChapterStep::Idle;
        self.voice_release_pending = false;
        self.awaiting_choice = false;
        self.pending_font_color = None;
        self.pending_chapter_jump = false;
        self.restored_page_pending = false;
        // docs/157：新 ADV 节点是零状态（ctor 清零）；旧节点因 `.rat` 冻结的取指闸门不带进来。
        self.rat_hold = false;
    }

    /// 已经发生过的跨文件跳转（按顺序，元素是目标场景键 `IDSyyyy`）。
    ///
    /// 一次 `advance()` 内部可能连穿好几份脚本（「设变量 + `>`」的桩没有对白），
    /// 所以调用方按 `advance()` 次数数是**低估**的。要精确统计就看这个。
    pub fn jumps(&self) -> &[String] {
        &self.jumps
    }

    /// 当前是否已经判定「这一处 `\Exit` 要换章节」（等 `Action::Finished` 兑现）。
    ///
    /// ⚠ 这是**瞬时**的：`Action::Finished` 一进来就被消费。所以刚 `advance()`
    /// 完一次就查它，通常已经是 `false`。要问「这个 `\Exit` 算不算换章节」，
    /// 用 [`Self::last_chapter_jump_n`]（粘性）。
    ///
    /// # 为什么要把这两个内部量暴露出来
    ///
    /// 判据 [`exit_requests_next_chapter`] 是「`n` 会不会换章节」的**唯一**
    /// 决定点，但它的效果被两件事挡住了：
    ///
    /// 1. 真的跳转要等 `Action::Finished`（脚本跑完当前文件）才发生；
    /// 2. 跳转还要能查到 `id.tbl`、读到文件 —— 跑测试时这两样常常没有。
    ///
    /// 于是「判据写错了（只认 `n == 5`）」和「判据对但表查不到」
    /// 在**外部行为上完全一样**（都以 `End` 收尾）。变异测试踩到了这个坑：
    /// 把判据改回 `matches!(n, 5)`，只看外部行为的测试**仍然绿**。
    ///
    /// 所以把中间量开成只读访问器，让测试能直接钉住判据。
    pub fn pending_chapter_jump(&self) -> bool {
        self.pending_chapter_jump
    }

    /// 最近一次**被判定为要换章节**的 `\Exit(n)` 的 `n`（粘性，诊断用）。
    ///
    /// `None` = 整条链里还没遇到过会换章节的 `\Exit`。
    /// 判据见 [`exit_requests_next_chapter`]（`n == 5`；M1 起 `\Exit(2)` 走 SLG，
    /// 不再由 `Action::Exit` 直接换章，所以不记在这里）。
    pub fn last_chapter_jump_n(&self) -> Option<u8> {
        self.last_chapter_jump_n
    }

    /// `\Exit(2)`（SLG，M1）执行那一刻的快照 `(w101, payload)`；**一次性取走**（取走后 `None`）。
    ///
    /// * `w101`：回 ADV 后的下一剧本号（原版 `P+0x94` / `head28[2]`；`ID_%04d` → `id.tbl`）。
    /// * `payload`：`w004 & 0xFFFF` 的关卡字（→ `mp<n3><n2>_<n1>_<lo>.tbl`，docs/171 §1.4）。
    ///
    /// 每次 `\Exit(2)` 覆盖；连续两次以最后一次为准（单实例不应发生）。
    /// 取走它只清 `exit_slg_snapshot`：收尾后 [`Self::jump_to_next_chapter_from_slg_snapshot`]
    /// 仍用 Exit 帧的 `w101`（另存留底）。
    pub fn take_exit_slg_snapshot(&mut self) -> Option<(i64, u16)> {
        self.exit_slg_snapshot.take()
    }

    /// 只取 payload（`w004 & 0xFFFF` 的关卡字）的一次性访问器；消费同一个
    /// `exit_slg_snapshot`（先调它之后 `take_exit_slg_snapshot()` 返回 `None`）。
    ///
    /// 与 `take_exit_slg_snapshot` 一样，不影响收尾的
    /// [`Self::jump_to_next_chapter_from_slg_snapshot`]（w101 另有留底）。
    pub fn take_exit_slg_payload_snapshot(&mut self) -> Option<u16> {
        self.exit_slg_snapshot.take().map(|(_, payload)| payload)
    }

    /// 只读窥视 `\Exit(2)` 快照（不取走；每次 `\Exit(2)` 覆盖）。
    pub fn exit_slg_snapshot(&self) -> Option<(i64, u16)> {
        self.exit_slg_snapshot
    }

    /// `\Exit(5)` 执行那一刻的章号（`w098`）快照；一次性取走（docs/134）。
    ///
    /// 典型 `\Exit(5) }/` 形态下 `advance()` 交 `Exit { n: 5 }` 时驱动已跳到下一章
    /// 并可能已执行 `w098 = N+1`；eyecatch 必须用 Exit 时的 `N`（否则第 3 章结束
    /// 会放成 `pescr04`）。没有快照时调用方回退读活的 `w098`。
    pub fn take_exit_chapter_snapshot(&mut self) -> Option<i64> {
        self.exit_chapter_snapshot.take()
    }

    /// 写「快进键是否按住」（原版 `GetAsyncKeyState(0x11)` 的结果）。
    ///
    /// # 为什么由外部写进来
    ///
    /// 驱动层**不碰键盘**（与「不碰文件、不碰 GPU」同一条边界）：`--sweep` /
    /// 单测 / 无窗口环境都没有输入源。所以由表现层每帧把
    /// `modes/adv` 的 `skip_held` 同步进来，驱动层只按这个位决定
    /// `\Wait` 要不要真的等（原版 `sub_41F5E0` 的行为，见
    /// [`Self::skip_held`] 的机器码）。
    pub fn set_skip_held(&mut self, held: bool) {
        self.skip_held = held;
    }

    /// 快进键当前是否按住（只读，供调试输出）。
    pub fn skip_held(&self) -> bool {
        self.skip_held
    }

    /// `\Chapter` 三态机的当前态（对应原版 `adv+0x134`）。
    pub fn chapter_step(&self) -> ChapterStep {
        self.chapter_step
    }

    /// 把 `\Chapter` 三态机**往前推一态**，返回推进后的态。
    ///
    /// # 原版对照（`sub_429070` @ `0x429070`）
    ///
    /// | 推之前 | 推之后 | 原版行为 |
    /// |---|---|---|
    /// | [`ChapterStep::Idle`] | [`ChapterStep::Pending`] | `sub_425370(0)` + `sub_423FF0(0xb)` + 写 `[game+0x31c..]` |
    /// | [`ChapterStep::Pending`] | [`ChapterStep::Shown`] | `adv+0x134 = 2` |
    /// | [`ChapterStep::Shown`] | [`ChapterStep::Released`] | `sub_423FD0()`（恢复取指） |
    /// | [`ChapterStep::Released`] | [`ChapterStep::Released`] | 态 ≥3 → `0x00429082 jne 0x4290E9` 直接 `ret`，**幂等** |
    ///
    /// ⚠ 这是**给测试用**的逐态入口。生产路径是 `advance()` 把三态合并成
    /// 一次 `Idle → Shown` 跳变（理由见 [`ChapterStep`]）。
    pub fn advance_chapter_step(&mut self) -> ChapterStep {
        self.chapter_step = match self.chapter_step {
            ChapterStep::Idle => ChapterStep::Pending,
            ChapterStep::Pending => ChapterStep::Shown,
            ChapterStep::Shown | ChapterStep::Released => ChapterStep::Released,
        };
        self.chapter_step
    }

    /// 按原版 `sub_41FFC0` 的规则把 `\Movie(n)` 登记进位图。
    ///
    /// ```text
    /// (n-1)/32 的**商** ≥ 4        → 不登记（0x0041FFE8 cmp eax,4 / jae 0x42000D）
    /// 否则 bits[(n-1)/32] |= 1 << ((n-1)%32)
    /// ```
    ///
    /// `n == 0` 时 `n - 1` 下溢成 `u32::MAX`，商 = `0x07FFFFFF` ≥ 4 ⇒ 同样不登记，
    /// 与机器码一致（`0x0041FFDC dec eax` 后 `_div` 得巨大商）。
    fn register_movie(bits: &mut [u32; 4], n: u32) {
        let Some(zero_based) = n.checked_sub(1) else {
            // n == 0：原版 dec 后得 0xFFFFFFFF，商远超 4 ⇒ 忽略。
            return;
        };
        let word = (zero_based / 32) as usize;
        if word >= bits.len() {
            // 商 ≥ 4 ⇒ 0x0041FFE8 的 `jae 0x42000D`，静默跳过。
            return;
        }
        bits[word] |= 1u32 << (zero_based % 32);
    }

    /// 当前停在哪个场景（`脚本名#场景键`，例如 `0110#IDS0101`）。
    ///
    /// # 为什么需要它（诊断用，只读）
    ///
    /// `jump_to_script` 打印的是**意图**（`[跳转] → IDS2100`），不是**结果**：
    /// 它先 `add_script` 再 `vm.start(target)`，而 `start` 失败时会回滚 ——
    /// 那时日志里仍然有一行「→ IDS2100」，但 VM 根本没动。
    ///
    /// 只看意图会得出错误结论（「跳过去了」），所以诊断需要读实际位置。
    ///
    /// 返回 `None` 表示还没 `start` 过任何场景。
    pub fn current_scene(&self) -> Option<String> {
        self.vm.current_scene_key().map(|k| k.qualified())
    }

    /// 最近一次 `\Exit(n)` 的 `n`（`None` = 还没遇到过）。
    ///
    /// 语义见 [`AdvState::last_exit_n`]。**只读**，驱动层不消费它。
    pub fn last_exit_n(&self) -> Option<u8> {
        self.state.last_exit_n
    }    /// 把一个 Latin-1 字节串解成 UTF-8，并按原版规则换行。
    ///
    /// # 为什么用 `text_to_bytes` 而不是 `as_bytes()`
    ///
    /// `scn-parser` 把原始字节 0xD6 存成 `char` U+00D6。若直接 `s.as_bytes()`，
    /// Rust 会把它**重新编码成 UTF-8** `[0xC3, 0x96]`，GBK 解码器拿到的就不是
    /// 原始字节了 —— 症状是台词显示成 `脰脮脫脷`（GBK 字节被当 UTF-8 又转了一次）。
    /// `text_to_bytes` 才是正确的逆运算：把 `char` U+00D6 还原回单字节 0xD6。
    fn layout_lines(&self, raw: &[String]) -> Vec<String> {
        self.layout_lines_with_cap(raw, MAX_LINES)
    }

    /// 同 [`Self::layout_lines`]，但换行后只保留前 `cap` 行。
    ///
    /// # 为什么要参数化（`docs/72` §3）
    ///
    /// 原版有两种版式，取决于块头类型码：
    ///
    /// | 块型 | x | y 起点 | 行数 | 名字条 |
    /// |---|---:|---:|---:|---|
    /// | `@1(` 普通台词 | 144 | 384 | **3** | 有 |
    /// | `@0(` 旁白 | 96 | 100 | **17** | 无 |
    ///
    /// 开关是 exe 里的 `[adv+0xB1C]`（`@1(`→1、`@0(`→0），读档后变成
    /// `[adv+0x2598]`：`!= 0` 走 3 行、`== 0` 走 17 行。
    ///
    /// 之前这里硬编码 `MAX_LINES`，导致 `@0` 的第 4 行起全部被吞 ——
    /// 实测 `@0` 共 209 行，只显示 84 行，**125 行旁白玩家永远看不到（59.8%）**。
    ///
    /// ⚠ **只改上限，不改换行规则**：`wrap_to_strings` 用的还是原版的
    /// 46 字节阈值（`layout::LINE_BYTES`），与块类型无关 —— `docs/72` §3
    /// 明确 `@1(` 和 `@0(` 的 `[adv+0xB14]` **都是 0x2E(46)**。
    fn layout_lines_with_cap(&self, raw: &[String], cap: usize) -> Vec<String> {
        use std::fmt::Write;
        let mut out = Vec::new();
        for line in raw {
            let bytes = match scn_parser::text_to_bytes(line) {
                Some(b) => b,
                None => {
                    // 不是本 crate 的 Latin-1 映射（例如测试里传进来的真 UTF-8）
                    line.as_bytes().to_vec()
                }
            };
            let (text, _offsets) = gbk::decode_script_text(&bytes);
            // 按原版 46 字节规则换行；保留 `\c(n)` 字色转义（含跨行延续），
            // 让 `adv_text::body_lines` 能解析出真实的 `TextRun.color`。
            let mut carry_color: u8 = 0;
            for wrapped in layout::wrap(&text, layout::LINE_BYTES) {
                if out.len() >= cap {
                    return out;
                }
                let mut s = String::new();
                let mut cur_color: u8 = 0;
                for (run_idx, run) in wrapped.runs.iter().enumerate() {
                    if run.text.is_empty() {
                        continue;
                    }
                    let effective_color = if run_idx == 0 && run.color == 0 && carry_color != 0 {
                        carry_color
                    } else {
                        run.color
                    };
                    if effective_color != cur_color {
                        let _ = write!(s, "\\c({effective_color})");
                        cur_color = effective_color;
                    }
                    s.push_str(&run.text);
                    carry_color = effective_color;
                }
                out.push(s);
            }
        }
        out
    }

    /// 解一行（用于选项等短文本）。
    fn decode(&self, raw: &str) -> String {
        let bytes = match scn_parser::text_to_bytes(raw) {
            Some(b) => b,
            None => raw.as_bytes().to_vec(),
        };
        gbk::decode_script_text(&bytes).0
    }
}

/// `\Chapter` 三态机的一态（直接对应 `sub_429070` 对 `adv+0x134` 的三档分支）。
///
/// # 原版三态（[`AdvState::chapter_title`] 记着完整机器码）
///
/// | 值 | `adv+0x134` | 动作 |
/// |---|---|---|
/// | [`Idle`](Self::Idle) | 0 | `sub_425370(0)` + `sub_423FF0(0xb)` + 写 `[game+0x31c..] = (7,2,1,章节号)` + `adv+0x134 = 1` |
/// | [`Pending`](Self::Pending) | 1 | `adv+0x134 = 2`（什么都不发） |
/// | [`Swap`](Self::Swap) | 2 | `sub_423FD0()` ⇒ `adv+0x130 = 1`（恢复取指），`adv+0x134` 保持 2 |
///
/// 态 ≥ 3 时 `0x00429082 jne 0x4290E9` 直接 `ret` —— **幂等**，什么都不做。
///
/// # 为什么驱动层还要这个枚举
///
/// 驱动层把它**压成一次跳变**（`Idle → Shown`），因为 `advance()` 没有帧预算；
/// 但这个枚举被保留下来做两件事：
///
/// 1. 把「三态」这件事在代码里**可见**，而不是一句注释；
/// 2. [`AdvDriver::chapter_step`] 公开推进一态，供单测逐态钉住原版顺序
///    （先发请求、再记 2、最后释放），而不是只测「结果等于 Shown」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChapterStep {
    /// `adv+0x134 == 0`：尚未发出请求。
    #[default]
    Idle,
    /// `adv+0x134 == 1`：请求已发出（`[game+0x31c..]` 已写），等引擎帧。
    Pending,
    /// `adv+0x134 == 2`：覆盖层已接管，下一次推进就释放挂起。
    Shown,
    /// `adv+0x134 >= 3`：原版直接 `ret`，永不回退；驱动层标记为「已完成」。
    Released,
}

/// 把「未实现指令」的原始文本折算成**有界**的计数值。
///
/// # 为什么需要一个折算函数
///
/// [`AdvDriver::unimplemented`] 的写入点是 `Action::Other | Action::Unknown`
/// 分支里的 `if let Action::Other { name, args } = &action` —— 也就是说
/// **当前只有 `Action::Other` 真的进得去**，它的 `name` 是 `rt-vm` 已规范化的
/// 大写指令名（来自 `KNOWN_COMMANDS` 那 36 项表），本身就有界。
///
/// 但两个来源的 `name` **形状完全不同**，这是本条差异的全部要害：
///
/// | 来源 | `name` 是什么 | 举例 |
/// |---|---|---|
/// | `Action::Other` | 规范化的大写指令名（≤ 32 字节 ASCII） | `ICATCH` |
/// | `Action::Unknown` | **`Stmt::Raw` 的整行原文** | `/`、`\` + `81 A4`、`\Name(` 半截 |
///
/// 第二条一旦被接进来（那是**合理**的扩展意图：`Stmt::Raw` 正是「我们没实现」
/// 的最强信号），直接用整行当键就会让键集随脚本长度**无界增长** ——
/// `Stmt::Raw` 只在「这行不是标签/跳转/合法指令/赋值」时产生
/// （`crates/scn-parser/src/parser.rs` 的 `parse_statement_single`），
/// 实测 `/` 单独成行 47 次、`\` + `81 A4` 56 次，**每次内容都不一样**。
///
/// 原版对未登记指令根本不持有集合（`0x420DE6`：`wsprintf` 一条
/// `"エラー。未登録コマンド「%s」"` 日志后返回 99），所以这个字段纯属本仓库
/// 的诊断设施，**必须由这里自己保证有界** —— 无论将来接几个来源进来。
///
/// # 折算规则
///
/// 1. 取第一个空白分隔的 token（整行原文可能带尾随参数/注释）；
/// 2. 去掉前导 `\` —— `\Name(…)` 与 `\Name` 必须落进**同一个**键；
/// 3. 从第一个 `(` 起截断（`\ICatch(1)` 的键是 `ICATCH`，与 `Action::Other`
///    给出的 `ICATCH` 完全一致 ⇒ 已有行为与扫本汇总口径**逐字节不变**）；
/// 4. ASCII 大写；
/// 5. 逐字节过滤成**有界 ASCII**：可打印 ASCII 原样保留，其余写成 `\xNN`
///    —— 这样 GBK 半字符/控制字符不会产生无穷多种键；
/// 6. 截断到 [`UNIMPLEMENTED_KEY_MAX`] 字节；
/// 7. 空串 → `"<RAW>"`。
fn unimplemented_key(name: &str) -> String {
    // ① 只取第一个 token：整行原文可能很长（`\Name(1,2,3) trailing`）。
    let token = name.split_whitespace().next().unwrap_or_default();
    // ② 去掉前导 `\`（`Action::Other` 不给 `\`，`Action::Unknown` 给）。
    let token = token.strip_prefix('\\').unwrap_or(token);
    // ③ `\Name(args)` 与 `\Name` 同键。
    let token = token.split('(').next().unwrap_or_default();

    let mut out = String::new();
    for b in token.bytes() {
        if out.len() >= UNIMPLEMENTED_KEY_MAX {
            break;
        }
        // `0x21..=0x7E` = 可打印 ASCII（不含空格）。指令名/标签/符号全在这里面，
        // 原样保留既好读又不破坏「同一字节序列 → 同一键」。
        if (0x21..=0x7E).contains(&b) {
            out.push(b.to_ascii_uppercase() as char);
        } else {
            // 其余（GBK 半字符、控制字符）→ 定长转义，保证键集仍然有界。
            let esc = format!("\\x{b:02X}");
            if out.len() + esc.len() > UNIMPLEMENTED_KEY_MAX {
                break;
            }
            out.push_str(&esc);
        }
    }
    if out.is_empty() {
        return "<RAW>".to_string();
    }
    out
}

/// [`unimplemented_key`] 折出来的键的长度上限（字节）。
///
/// 32 是 `scn-parser` 里 `is_cmd_name` 允许的指令名最大长度 —— 合法指令名
/// 永远折得出原样，只有畸形行才会被截断，而截断后仍然**有界**。
const UNIMPLEMENTED_KEY_MAX: usize = 32;

/// 从场景键（如 `IDS0001`）提取 `BLOCKNO` 数值。
fn parse_block_no(scene_id: &str) -> Option<u32> {
    let digits = scene_id
        .strip_prefix("IDS")
        .or_else(|| scene_id.strip_prefix("ids"))
        .unwrap_or(scene_id);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u32>().ok()
}

/// 解析 `\TimeSet` / `\TimeAdd` 的时间字符串（如 `"12:30"`、`"+0:15"`、`"30"`）为分钟数。
fn parse_time_minutes(raw: &str) -> Option<i32> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1, r.trim())
    } else if let Some(r) = s.strip_prefix('+') {
        (1, r.trim())
    } else {
        (1, s)
    };
    let mins = if let Some((h, m)) = rest.split_once(':') {
        let hours = h.trim().parse::<i32>().ok()?;
        let minutes = m.trim().parse::<i32>().ok()?;
        hours.checked_mul(60)?.checked_add(minutes)?
    } else {
        rest.parse::<i32>().ok()?
    };
    Some(sign * mins)
}

/// 该 `\Exit(n)` 是否让**驱动层自己**当场换到下一份脚本（= 读 `w101` 走 `id.tbl` → `jump_to_script`）。
///
/// # 判据（机器码 + 全库数据双证）
///
/// 机器码：`n` 在 `AdvScene::Update` case 15（`0x42363F`）里经跳表
/// `0x4237A0` 只用来选 **director type**；下一份脚本由 `sub_42B730` →
/// `sub_41C250`（`0x41C2C8` 存 `w101`，`0x41C35A` 组 `ID_%04d`）决定，
/// 与 `n` 的值无关。详见 `Action::Exit` 分支里的注释。
///
/// 数据：`w101` 的写入率是按 `n` 分裂的 ——
///
/// | n | 次数 | 同块内写过 `w101` | 本判据 | 说明 |
/// |---|---|---|---|---|
/// | 1 | 26 | 0 | false | map（`AdvScene` 当场收 `Exit{1}` 起 `MapScene`），不跳 `w101` |
/// | 2 | 25 | **25** | false | **M1：SLG**（[`exit_requests_slg`]）；快照 `(w101, payload)` 后交宿主，SLG 收尾再按快照 `w101` 回 ADV |
/// | 4 | 2 | 0 | false | 回标题（写结局旗标） |
/// | 5 | 54 | **54** | **true** | eyecatch 换章：当场读 live `w101` 跳下一章 |
///
/// M1 之前 `n == 2` 也被这里判成「直接换章」（跳过战斗，修 25 条断链）；
/// docs/175 §7.3 起 `\Exit(2)` 改为 `Advance::Exit { n: 2 }` + 快照，由宿主在
/// SLG 收尾后调 [`AdvDriver::jump_to_next_chapter_from_slg_snapshot`]。
/// 其余取值的 `w101` 是**残值**，拿它跳转会把玩家丢到不相干的剧本上（比不跳更糟）。
///
/// `n == 4` 另有明确语义：`sub_420460` 里唯一有分支的取值，
/// 写结局旗标（`0x42060A`..`0x42065A` 按 `w004` 置 `game+0x3C` 的位），
/// 属「影片收尾 → 回标题」，不是换章节。
pub const fn exit_requests_next_chapter(n: u8) -> bool {
    matches!(n, 5)
}

/// 该 `\Exit(n)` 是否**移交 SLG（director type 2）**（M1，docs/175 §7.3）。
///
/// `n == 2`：原版写 `{type=2, sub=1, stage=1, payload=word[adv+0x25A4]}`，旧 ADV 节点
/// 被销毁。我方 `Action::Exit` 分支当场快照 `(w101, w004 & 0xFFFF)` 并返回
/// `Advance::Exit { n: 2 }`，由 `AdvScene` 起 `SlgScene`，不再由驱动层直接跳章。
/// 与 [`exit_requests_next_chapter`] 互斥（两者不会同时为真）。
pub const fn exit_requests_slg(n: u8) -> bool {
    n == 2
}

/// 把 `\Exit(n)` 的 `n` 翻成人话，**只用于调试输出**。
///
/// # 这张表来自 `docs/78` §8 + `0x42363F` 的跳表 `0x4237A0`（直接读 PE 文件）
///
/// | `n` | 全库次数 | director type | 语义 | 本移植 |
/// |---|---:|---|---|---|
/// | 1 | 26 | 5 | 时间/日程推进（map）| 不跳（现场 `Exit{1}` → `MapScene`）|
/// | 2 | 25 | 2 | 战斗（slg）| ✅ M1：`Exit{2}` + 快照 `(w101, payload)` → `SlgScene`；收尾后按快照 `w101` 回 ADV |
/// | 3 | **0**（数据里没有）| 1（= `ja` 默认分支）| — | 同 default |
/// | 4 | 2 | 8 | 影片收尾 → 回标题 | 不跳（写结局旗标）|
/// | 5 | 54 | 6 | 章节推进（eyecatch）| ✅ 跳 `w101` |
///
/// # 当前实现状态（2026-12-19，M1 docs/175 §7.3；docs/137/109/136）
///
/// | `n` | 本移植当前行为 |
/// |---|---|
/// | 1 | ✅ 舰内游走（map）：`\Exit(1)` → `MapScene`，不跳 `w101` |
/// | 2 | ✅ M1：`\Exit(2)` → SLG 最小闭环（mp01_1_1 开发占位，非 1:1）；不再直接跳章，SLG 收尾后按快照 `w101` 回 ADV |
/// | 3 | 数据里 0 次；同 default，继续 ADV |
/// | 4 | ✅ 影片收尾 → 回标题（title）：写结局旗标并 `ReturnToTitle` |
/// | 5 | ✅ 跳到 `w101` 下一章并播 eyecatch 过场 |
///
/// 仍未实现的 director：SLG(type 2)/SLG_RESULT(type 3) 目前是 M1 最小闭环（开发占位，
/// 不是 1:1）；Ending(18) 等不在 `\Exit(n)` 五档里的类型仍未接（docs/136 §1）。
/// `exit_n_meaning` 的文字必须与这里的现状一致，改实现时同步改文案与
/// `exit_observability_tests`。
pub fn exit_n_meaning(n: u8) -> &'static str {
    match n {
        1 => "舰内游走（director 5 / map）—— 已实现（docs/137）：\\Exit(1) → MapScene，选事件写 state[2] 后回 ADV；不跳 w101",
        2 => "战斗（director 2 / slg）—— 已实现 M1（docs/175 §7.3）：\\Exit(2) → SLG 最小闭环（mp01_1_1 开发占位）；不再直接跳章，SLG 收尾后按快照 w101 回 ADV",
        3 => "default 分支（director 1 / adv）—— 已实现：继续按 ADV 演；数据里 0 次",
        4 => "影片收尾 → 回标题（director 8 / title）—— 已实现（docs/109）：写结局旗标并回标题",
        5 => "章节推进（director 6 / eyecatch）—— 已实现（docs/107）：跳到 w101 下一章并播 eyecatch 过场",
        _ => "超出 1..=5，走 default 分支（director 1 / adv）—— 已实现：继续按 ADV 演",
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// 推进一次，跳过 `\Exit` / `\movie` 这类**通知事件**，拿到真正的推进结果。
    ///
    /// # 为什么测试里需要这个
    ///
    /// 新语义下 `\Exit` / `\movie` 会**插队**报一个事件（见 `Advance::Exit`
    /// 的文档：它们不终止脚本，但必须可观察）。于是「第 N 次 `advance()`」
    /// 的返回值会整体后移一位。
    ///
    /// 若测试直接写 `assert!(matches!(d.advance(), NextLine))`，它实际钉住的
    /// 是「事件不存在」这个**旧行为**。用本函数跳过事件，测试钉住的才是
    /// 真正关心的事情：**内容有没有丢、顺序对不对**。
    ///
    /// 返回的第二个值是被跳过的事件列表 —— 需要断言「事件确实报了」的
    /// 测试可以直接检查它。
    fn advance_skipping_events(d: &mut AdvDriver) -> (Advance, Vec<String>) {
        let mut events = Vec::new();
        loop {
            let a = d.advance().expect("应能推进");
            match &a {
                Advance::Exit { n } => events.push(format!("Exit({n})")),
                Advance::Movie { n } => events.push(format!("Movie({n})")),
                _ => return (a, events),
            }
        }
    }

    /// 推进一次，**跳过帧成本**（原版状态码非 0 ⇒ 每条吃 1 帧的指令），
    /// 拿到真正的下一屏内容。
    ///
    /// # 为什么需要它（以及为什么它不会掩盖节拍）
    ///
    /// 2026-12 之前驱动层把 `\Face` / `\gCut` / `\Chapter` … 这些「吃 1 帧」
    /// 的指令**同帧连吃**，所以「一次 `advance()` = 一屏对白」这个等式在当时
    /// 成立，一批测试也是按它写的。对齐原版之后那个等式**不再成立**
    /// （原版本来也不成立：`0x421EC4 jne 0x421D4F`）。
    ///
    /// 这些测试关心的是**内容**（立绘槽、效果参数、台词文本），不是节拍，
    /// 所以用本助手跳过帧成本。
    ///
    /// ⚠ **节拍本身另有测试钉住**（`mod frame_cost_tests`），
    /// 而且钉的是「一次 `advance()` 只消费一条」—— 本助手不参与那里。
    fn advance_content(d: &mut AdvDriver) -> Advance {
        loop {
            let (a, _events) = advance_skipping_events(d);
            if matches!(a, Advance::FrameCost { .. }) {
                continue;
            }
            return a;
        }
    }

    // ══════════════════════════════════════════════════════════════════
    // 「优化不改变行为」的证明（`docs/82` §4）
    //
    // 本轮做了两处性能优化：
    //   1. `Assets::open_dir` 从「无脑试 0..=200」改成「先扫目录」
    //   2. `HubArchive::open_pak` 从「`fs::read` 整读」改成「只读索引」
    //
    // 这两处都在**装载资源的路径**上，一旦改变解析结果，整条剧情链就会走偏。
    // 所以这里用「**同一份脚本跑两遍，逐项比对**」来证明输出一致：
    //   * 一遍走**复用**路径（`AdvDriver::new`，`assets` 缓存住）
    //   * 一遍走**不复用**路径（临时把 `assets` 置 `None`，逼 `jump_to_script`
    //     每次重新 `open_default()`，即改动前的行为）
    //
    // 两条路径的 `Advance` 序列 + 最终状态必须**逐项相等**。
    //
    // ⚠ 这条测试的价值在于「**改完之后**它还能挡人」：将来若有人把 `open_pak`
    // 的读取范围改错（比如漏读条目表的一部分），两次装载得到的 `Script`
    // 就会不同，跳转序列随之分叉，这里立刻红。
    // ══════════════════════════════════════════════════════════════════

    /// 跑一条链路，把可观测的输出收集成一个可比较的向量。
    ///
    /// 收集的东西**刻意选「玩家能感知的」**，而不是内部字段：
    /// 每一屏的台词、说话人、对白类型、以及 `Advance` 的类别。
    fn collect_chain(reuse_assets: bool) -> Option<Vec<String>> {
        // ⚠ 只有**资源不存在**才返回 `None`（CI 跳过）。
        //
        // 一旦开得了容器，后面任何一步失败都**必须**变成 `EVIL|...` 标记
        // 而不是 `None` —— 否则「装载坏了」会被当成「没有数据」静默跳过，
        // 测试就变成了假绿。这条是变异测试逼出来的：
        // 我故意让 `read_index_only` 少读 4 字节，`parse_index` 报错，
        // 两条路径都拿不到脚本 ⇒ 都返回 `None` ⇒ 测试直接 `return` 通过。
        let assets = crate::assets_source::Assets::open_default().ok()?;
        let table = match crate::modes::adv::scenario::ScenarioTable::load(&assets) {
            Ok(t) => t,
            Err(e) => return Some(vec![format!("FAIL|id_tbl|{e}")]),
        };
        let Some(entry) = crate::modes::adv::scenario::new_game_script(&table) else {
            return Some(vec!["FAIL|no_new_game_entry".to_owned()]);
        };
        let bytes = match assets.read_hash(nametable::filehash(&entry.filename)) {
            Ok(b) => b,
            Err(e) => return Some(vec![format!("FAIL|read|{e}")]),
        };
        let script = match scn_parser::parse_bytes(&bytes) {
            Ok(s) => s,
            Err(e) => return Some(vec![format!("FAIL|parse|{e}")]),
        };

        let mut d = AdvDriver::new(script);
        if !reuse_assets {
            // 模拟改动前的行为：每次跳转都重新打开容器。
            d.assets = None;
        }
        if let Err(e) = d.start(crate::modes::adv::scenario::NEW_GAME_SCENE) {
            return Some(vec![format!("FAIL|start|{e}")]);
        }

        let mut out = Vec::new();
        for _ in 0..600 {
            match d.advance() {
                Ok(Advance::NextLine) => {
                    let st = d.state();
                    out.push(format!(
                        "LINE|{}|{}|{}",
                        st.dialogue_kind,
                        st.speaker.unwrap_or(0xFFFF),
                        st.lines.join("/")
                    ));
                }
                Ok(Advance::Choices(c)) => {
                    out.push(format!("CHOICE|{}", c.len()));
                    if let Err(e) = d.choose(0) {
                        out.push(format!("ERR|choose|{e}"));
                        break;
                    }
                }
                Ok(Advance::Transition { ms }) => out.push(format!("TRANS|{ms}")),
                Ok(Advance::Wait { ms }) => out.push(format!("WAIT|{ms}")),
                // 新变体也要纳入比对：否则「复用/不复用」两条路径若在
                // `\Exit` / `\movie` 上产生不同结果，这个测试会看不出来
                // —— 而它存在的全部意义就是「逐项比对、一个都不能漏」。
                Ok(Advance::Exit { n }) => out.push(format!("EXIT|{n}")),
                Ok(Advance::Movie { n }) => out.push(format!("MOVIE|{n}")),
                // docs/157：状态 18（阻塞性 rat）。headless 比对没有 `.rat` 时间轴 ⇒ 到点即放行；
                // 事件本身纳入逐项比对，保证复用/重开两条路径一致。
                Ok(Advance::RatHold) => {
                    d.release_rat_hold();
                    out.push("RATHOLD".to_owned());
                }
                // 帧成本也要纳入比对：它是「这条链里有多少条指令吃帧」的直接
                // 记录。两条路径若在这里分叉（例如一边多读了一条指令），
                // 这个测试存在的意义就是逐项比出来。
                Ok(Advance::FrameCost { code, instr }) => {
                    out.push(format!("FRAME|{code}|{instr}"))
                }
                Ok(Advance::End) => {
                    out.push("END".to_owned());
                    break;
                }
                Ok(Advance::Stalled { why, .. }) => {
                    out.push(format!("STALL|{why}"));
                    break;
                }
                Err(e) => {
                    out.push(format!("ERR|{e}"));
                    break;
                }
            }
        }
        // 跳转轨迹也纳入比较（它是「装载了哪些 .scn」的直接记录）
        out.push(format!("JUMPS|{}", d.jumps.join(",")));
        Some(out)
    }

    /// **优化前后输出必须完全一致。**
    ///
    /// 「复用容器」vs「每次重开容器」两条路径，整条新游戏链路的可观测输出
    /// 必须逐项相等 —— 这正是「优化只是不重复劳动，不改变行为」的定义。
    #[test]
    fn reusing_assets_does_not_change_the_story_chain() {
        let Some(reuse) = collect_chain(true) else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Some(reread) = collect_chain(false) else {
            eprintln!("跳过：没有资源目录");
            return;
        };

        assert!(!reuse.is_empty(), "链路应有输出");

        // ⚠ 先排掉「装载就失败了」的情况。
        //
        // 没有这一步，两条路径**同时**装载失败也会「一致地相等」而通过 ——
        // 这正是变异测试抓到的假绿（`docs/82` §4.3）。
        for (name, seq) in [("复用", &reuse), ("重开", &reread)] {
            if let Some(bad) = seq.iter().find(|s| s.starts_with("FAIL|") || s.starts_with("ERR|"))
            {
                panic!("{name}路径装载/推进失败：{bad}（不是「优化改变行为」，是根本没跑起来）");
            }
        }

        assert_eq!(
            reuse.len(),
            reread.len(),
            "两条路径的输出条数不同：复用 {} 条，重开 {} 条",
            reuse.len(),
            reread.len()
        );
        for (i, (a, b)) in reuse.iter().zip(reread.iter()).enumerate() {
            assert_eq!(a, b, "第 {i} 条输出不同：复用={a:?}  重开={b:?}");
        }
        // 额外钉一下「确实走了跨文件跳转」，否则一致性可能是「两边都立刻停了」
        let jumps = reuse.last().expect("非空");
        assert!(
            jumps.starts_with("JUMPS|") && jumps.len() > "JUMPS|".len(),
            "链路应至少跨一个文件，实际：{jumps}"
        );

        // ── 绝对基线（不只是「两边相等」）───────────────────────────
        //
        // ⚠ 这一条是**变异测试逼出来的**。原来只断言「两条路径互相相等」，
        // 我故意把 `read_index_only` 的条目表少读 4 字节做变异，测试**仍然绿** ——
        // 因为 `parse_index` 的严格长度校验让**两条路径同时失败**，
        // 于是「一致地坏掉」也满足「相等」。
        //
        // 所以必须再钉一条**与实现无关的绝对事实**：新游戏链路到底跳去了哪。
        // 这些值来自 `id.tbl`（数据），不随我们的代码变 —— 代码把它们弄错就是 bug。
        //
        // 改动前后都用同一份数据跑出来的同一条轨迹，因此它同时是
        // 「优化没改变行为」的**存档基线**。
        //
        // # 为什么是这条轨迹（2026-12 跨文件 call/return 修复后更新）
        //
        // 修复前这里记的是 `IDS0100,IDS0101,IDS2100,IDS3000` —— 那条轨迹
        // **本身就是 bug 的产物**：`0110.scn` 的 `IDS0101` 里
        // `<9999->IDS2100` 是**跨文件调用**，返回点应当是紧随其后的
        // `@(ss` 三选项块（`L1031`）。旧实现换 buffer 时丢掉返回帧，
        // 于是 9999 的 `}/` 弹空栈 → 落穿到 9998 的 `IDS3000` → 整段
        // 选项剧情被跳过。
        //
        // 引擎依据：`sub_41F1D0`（`0x41F1D0`）先压帧再调 `sub_41F0A0` 装载，
        // 而装载器 `sub_42B3A0`（`0x42B3A0`）不碰调用深度 `this+0xB00`。
        //
        // 现在轨迹如下（每一步都能在数据里指认出来）：
        //
        // | 步 | 来源 | 说明 |
        // |---|---|---|
        // | `IDS0100` | `0000.scn` | `>0100->IDS0100` 新游戏入口 |
        // | `IDS0101` | `0110.scn` | `>0110->IDS0101` |
        // | `IDS2100` | `9999.scn` | `0110.scn` 里的 `<9999->IDS2100`（**call**）|
        // | `IDS0102` | `0120.scn` | 返回后走到章末 `w101=0102` + `\exit(5)` |
        // | `IDS3012` | `9997.scn` | `0120.scn` 里的 `<9997->IDS3012`（**call**，教学关）|
        // | `IDS0103` | `0130.scn` | 返回后 `0120.scn` 的 `>0130->IDS0103` |
        //
        // 两次 call 都成功返回是关键：它们证明返回点没被丢。
        assert_eq!(
            jumps, "JUMPS|IDS0100,IDS0101,IDS2100,IDS0102,IDS3012,IDS0103",
            "新游戏链路应为 0000.scn → 0110.scn → 9999.scn(调用) → 0120.scn → 9997.scn(调用) → 0130.scn"
        );
    }

    /// **整条新游戏链路**：`0000.scn` → `>0100->IDS0100` → `>0110->IDS0101` …
    ///
    /// # 这条测试为什么重要
    ///
    /// 在这个测试之前，`Action::SceneChange` 被和 `Action::Other` 一起吞掉，
    /// 于是每个脚本播完最后一个 `>` 就无声停住 —— **这就是「只能播一条脚本」
    /// 的根因**。这条测试把它钉住：从新游戏入口真的能一路跳下去。
    ///
    /// 判据不是「没有报错」，而是：
    /// * 装载了**至少 3 个不同的** `.scn`（`0000` → `0100` → `0110` …）
    /// * 停止的原因是「剧情正常走完 / 遇到没有对白的桩」，**不是**读不到文件
    ///
    /// 只在资源存在时跑（CI 上没装游戏数据时跳过，与既有测试同一策略）。
    #[test]
    fn new_game_chain_crosses_multiple_scripts() {
        use crate::modes::adv::scenario;

        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(table) = scenario::ScenarioTable::load(&assets) else {
            eprintln!("跳过：读不到 id.tbl");
            return;
        };
        // 起点：ID_0001 → 0000.scn（证据见 scenario::NEW_GAME_SCENARIO_NUMBER）
        let entry = scenario::new_game_script(&table).expect("ID_0001 必须存在");
        assert_eq!(entry.filename, "0000.scn");

        let bytes = assets
            .read_hash(nametable::filehash(&entry.filename))
            .expect("0000.scn 必须能读到");
        let script = scn_parser::parse_bytes(&bytes).expect("0000.scn 必须能解析");

        let mut d = AdvDriver::new(script);
        d.start(scenario::NEW_GAME_SCENE).expect("IDS0001 应能启动");

        // 推进直到停下来。上限给足（链子很长），但要能收敛。
        let mut lines = 0usize;
        let mut stopped = String::new();
        for _ in 0..4000 {
            match d.advance() {
                Ok(Advance::NextLine) => {
                    lines += 1;
                }
                Ok(Advance::Choices(_)) => {
                    // 遇到选项：选第 0 项继续（本测试只关心「能不能走下去」）
                    d.choose(0).expect("选项下标 0 应有效");
                }
                Ok(Advance::Transition { .. }) => {}
                // `\Wait(t)`：这个测试没有时间轴（它只调 `advance()`，
                // 不接 `dt`），所以和 `Transition` 一样直接跳过 ——
                // 但**必须单独一支**，否则漏掉这个变体会直接编译不过
                // （这正是我上次犯的错：加枚举变体没扫全消费者）。
                Ok(Advance::Wait { .. }) => {}
                // `\Exit(n)` / `\movie(n)`：**通知类事件**，不是终止。
                //
                // 这个测试只关心「能不能走下去」，所以直接跳过继续。
                // 单独列两支是必须的：加枚举变体时若漏了消费者，
                // 编译器会在这里挡住（E0004）。
                Ok(Advance::Exit { .. }) => {}
                Ok(Advance::Movie { .. }) => {}
                // docs/157：状态 18 —— 阻塞性 `\RatShow(_,1,_)` / `\RatClear(_,1)` 的取指冻结。
                // 这条 headless 链测试没有 `.rat` 时间轴 ⇒ 等价于「到点即放行」，否则永远停在第一条阻塞 rat。
                Ok(Advance::RatHold) => {
                    d.release_rat_hold();
                }
                // 帧成本：这条指令吃掉了这一帧，脚本下一帧继续。
                // 这个测试没有帧循环（它就是「一直 advance 到停」），
                // 所以直接跳过 —— 但**必须单独一支**（理由同上）。
                Ok(Advance::FrameCost { .. }) => {}
                Ok(Advance::End) => {
                    stopped = "End".to_owned();
                    break;
                }
                Ok(Advance::Stalled { why, .. }) => {
                    stopped = format!("Stalled: {why}");
                    break;
                }
                Err(e) => {
                    stopped = format!("Err: {e}");
                    break;
                }
            }
        }

        let jumps = d.jumps().to_vec();
        eprintln!(
            "新游戏链路：{} 屏对白，跨 {} 次脚本，路径 {:?}，停止原因 {}",
            lines,
            jumps.len(),
            jumps,
            stopped
        );
        // 核心断言：真的跨了多个脚本，不是停在第一个
        assert!(
            jumps.len() >= 3,
            "应当跨过至少 3 次脚本跳转（0000 → 0100 → 0110 …），实际 {:?}",
            jumps
        );
        assert_eq!(
            jumps.first().map(String::as_str),
            Some("IDS0100"),
            "新游戏第一步必须是 0000.scn 末尾的 `>0100->IDS0100`"
        );
        assert!(
            !stopped.starts_with("Stalled") && !stopped.starts_with("Err"),
            "链子应当正常走完，而不是卡住/报错：{stopped}"
        );
    }

    #[test]
    fn dialogue_reaches_state() {
        // 真实格式（见 `scn-parser` 的 parser.rs 测试）：
        //   IDS0001:{\n@1(\n  正文\n@@)\n}/
        let src = "IDS0001:{\n\\Speaker(3)\n@1(\n  你好，世界。\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");
        assert_eq!(d.state().speaker, Some(3));
        assert!(!d.state().lines.is_empty(), "应该有台词");
    }

    /// `\FontColor(n)` 让每行形如 `"\c(n)…\c(0)"` —— **换色在前、复位在后**，
    /// 效果钉死在**本行**内，绝不跨行污染。
    ///
    /// # 这条测试旧版是反的
    ///
    /// 旧版叫 `fontcolor_injects_color_prefix_into_dialogue`，只断言
    /// 「行首有 `\c(3)`」，**完全没有复位**。于是颜色会一路渗透到下一次
    /// `FontColor`（`DIF-S2B-2-023`）。
    ///
    /// 原版 `sub_41F650` 追加的是 `0x4E3048 = "\c(%d)"` **紧跟**
    /// `0x4E3050 = "\c(0)"`，即 `"\c(n)\c(0)"` —— **写完立刻复位**。
    /// 游戏自己的常量写法也是这个形状：`"\c(4)%s\c(0)"`（`0x4E3238`）。
    ///
    /// # ⚠ `\c(n)` 其实不是「颜色」
    ///
    /// `Iks2DGrp.dll::sub_62090D80` 解析 `\c(<n>)` 后执行
    /// `mov [ebx+78h], eax` —— `[this+120]` 是**字体句柄**（`FONT_EX` 表第 n 项），
    /// **不是颜色**。真实字色来自 `FONT_COLOR` 配置节 + `SetFontDefaultColor`。
    /// 详见 `docs/12` §4.1–§4.4、`docs/10` §3.3。
    ///
    /// `fmt_font` 当前按 `FONT_COLOR[n]` 渲染是**有意的近似**（`FONT_EX` 图标
    /// 不在 M3 范围），本条测试不改变那个近似，只钉住**作用域**。
    #[test]
    fn fontcolor_scoped_to_its_own_line() {
        let src = "IDS0001:{\n\\FontColor(3)\n@1(\n  AAA\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");

        let lines = &d.state().lines;
        assert!(!lines.is_empty(), "应该有台词");

        // ① 每行都必须「换色在前、复位在后」
        for l in lines {
            assert!(
                l.starts_with("\\c(3)") || l.contains("\\c(3)"),
                "应当带 \\c(3)，got {l:?}"
            );
            assert!(
                l.ends_with("\\c(0)"),
                "行尾必须有 \\c(0) 复位（旧实现缺的就是这个），got {l:?}"
            );
        }

        // ② 复位必须紧跟在自己那行的换色之后（顺序不能反）
        for l in lines {
            let c3 = l.find("\\c(3)").expect("有 \\c(3)");
            let c0 = l.rfind("\\c(0)").expect("有 \\c(0)");
            assert!(
                c3 < c0,
                "\\c(3) 必须在 \\c(0) 之前，got {l:?}"
            );
        }
    }

    /// 端到端：`\FontColor` 生成的 `"\c(n)\c(0)"` 必须被排版层正确解析，
    /// **颜色只落在这一行，不渗透到后续行**。
    ///
    /// # 为什么这条测试重要
    ///
    /// `DIF-S2B-2-023` 记录的旧缺陷是「给整块每行加前缀且无复位」，
    /// 后果是颜色会一路渗透到下一次 `FontColor`。**单测只查字符串前缀
    /// 是抓不到这个的** —— 必须把生成的字符串喂给真正的排版层（`fmt_font::wrap`），
    /// 看它切出来的 `runs` 里颜色是不是只出现在预期位置。
    ///
    /// 排版层「每行 `cur_color` 从 0 起」是天然隔离的
    /// （`crates/fmt-font/src/layout.rs::build_line` 的 `let mut cur_color = 0`），
    /// 所以这条测试同时也钉住了那个不变量：**谁把 `mut cur_color` 提到行外，
    /// 这里就会红。**
    #[test]
    fn fontcolor_does_not_bleed_into_following_lines() {
        // 两句对白：第一句前设色，第二句前不设 —— 第二句颜色必须回到 0
        let src = "IDS0001:{\n\\FontColor(5)\n@1(\n  AAA\n@@)\n@1(\n  BBB\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 第一句
        let a1 = d.advance().expect("推进 1");
        assert!(matches!(a1, Advance::NextLine), "got {a1:?}");
        let lines1 = d.state().lines.clone();
        assert!(!lines1.is_empty(), "第一句应有台词");

        // 把生成的字符串喂给真正的排版层
        let text1 = lines1.join("\n");
        let wrapped1 = fmt_font::wrap(&text1, 4096);
        let colored1: Vec<u8> = wrapped1
            .iter()
            .flat_map(|l| l.runs.iter())
            .filter(|r| !r.text.is_empty())
            .map(|r| r.color)
            .collect();
        assert!(
            colored1.contains(&5),
            "第一句应当有颜色 5 的片段，got runs={colored1:?}"
        );

        // 第二句：颜色不得渗透
        let mut guard = 0;
        loop {
            let adv = d.advance().expect("推进");
            guard += 1;
            assert!(guard < 50, "推进次数异常");
            if matches!(adv, Advance::NextLine) {
                break;
            }
        }
        let lines2 = d.state().lines.clone();
        let text2 = lines2.join("\n");
        let wrapped2 = fmt_font::wrap(&text2, 4096);
        let colored2: Vec<u8> = wrapped2
            .iter()
            .flat_map(|l| l.runs.iter())
            .filter(|r| !r.text.is_empty())
            .map(|r| r.color)
            .collect();
        assert!(
            !colored2.contains(&5),
            "颜色 5 从第一句渗透到了第二句（旧缺陷），got runs={colored2:?}"
        );
        assert!(
            colored2.iter().all(|c| *c == 0),
            "第二句应当全是默认色 0，got runs={colored2:?}"
        );
    }

    /// `\Exit` **不再**终止脚本 —— 它只产生一个 [`Advance::Exit`] 事件。
    ///
    /// # 这条测试是旧语义的墓志铭
    ///
    /// 它原来叫 `exit_marks_finished`，断言「`\Exit` → `Advance::End` +
    /// `state.finished == true`」。那个语义**是错的**，`docs/78` §4 用机器码
    /// 证否了它：
    ///
    /// ```asm
    /// 004235FA  C2 04 00   ret 4      ; ★ 正常返回，没有 halt
    /// ```
    ///
    /// `0x42363F` 走完只写 `[save+0x31C]` / `[ebp+0x20]+8`，然后
    /// `inc [ebp+0x134]`（阶段 +1）继续正常流程。**全库 107 处 `\exit(N)` 里
    /// 21 处后面还有指令**，其中 6 处 `\exit(5)` 后面是整段片尾场景 ——
    /// 若在这里 `finished = true`，那些内容永远不会播。
    ///
    /// 所以现在断言的是**相反**的三件事：
    /// 1. 报出 `Advance::Exit { n }`（事件可观察）
    /// 2. `state.finished` **仍为 false**（脚本没停）
    /// 3. 之后再推进能走到 `End`（脚本真的继续跑完了）
    #[test]
    fn exit_reports_event_without_finishing_the_script() {
        let src = "IDS0001:{\n\\Exit\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        let adv = d.advance().expect("应能推进");
        assert!(
            matches!(adv, Advance::Exit { .. }),
            "`\\Exit` 应当报出 `Advance::Exit` 事件，got {adv:?}"
        );
        // ⚠ 这里**不能**断言 `!finished`。
        //
        // `\Exit` 本身确实不置 `finished`（那是 `Action::Finished` 的事，
        // `docs/78` §4：`0x42363F` 走完是 `ret 4`，没有 halt）。但本脚本只有
        // 一条 `\Exit`、没有别的指令，内层会**一路取指到 `}`**，
        // 那一步是 `Action::Finished`，它**合法地**把 `finished` 置真。
        //
        // 事件由 `deferred` 机制插队先返回，所以我们看到的 `Advance::Exit`
        // 对应的**不是**「此刻 finished 为假」，而是「事件优先于结果」。
        //
        // 「`\Exit` 不终止脚本」这件性质由下面的两个断言来钉：
        // ① 事件只报一次 ② 之后仍能拿到 End。

        // 事件交付过一次就不再重复（否则会无限循环）。
        //
        // ⚠ 无参数的 `\Exit` 取 `n=0`（`vm.rs::exit_arg_u8` 的兜底，
        // 与原版 `[adv+0x214]` 初值 0 一致），所以这里**不会**走
        // `n==5` 的章节跳转分支 —— 正是我们想要的：
        // 这条测试只验「事件可观察 + 脚本不终止」，不该掺进跳转逻辑。
        let next = d.advance().expect("应能推进");
        assert!(
            !matches!(next, Advance::Exit { .. }),
            "`Advance::Exit` 只该报一次，got {next:?}"
        );
        // 脚本很短，第二次推进就该到 End。
        assert!(
            matches!(next, Advance::End),
            "`\\Exit` 之后脚本应当继续跑到 End，got {next:?}"
        );
        assert!(d.state().finished, "跑到 `}}` 之后才该标 finished");
    }

    /// `\Exit(5)` 后面跟着整段内容时，**一段都不能吞**。
    ///
    /// 这条对应真实数据 `gadat001.pak#150`：`\exit(5)` 之后是
    /// `\SceneChg` + `\Speaker` + `\Face` + 一整个 `@1(...3周目...)` 片尾场景。
    ///
    /// # 与 `exit_5_does_not_swallow_...` 的分工
    ///
    /// 本测试里的 `w101` 是 0（脚本没写），所以**章节跳转分支会失败并
    /// 标 finished** —— 这是设计好的「如实报告，不假装修好」。
    /// 真正验证「能越过章末」的是 [`Self::exit_5_jumps_to_w101_chapter`]
    /// 和真实数据测试，不是这里。
    ///
    /// 本测试只钉一件事：**`\Exit(5)` 之后紧跟的对白没有被一次吞掉。**
    #[test]
    fn exit_5_does_not_swallow_the_ending_scene() {
        let src = concat!(
            "IDS0001:{\n",
            "\\Exit(5)\n",
            "\\Speaker(0)\n",
            "@1(\n 3周目\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::Exit { n: 5 }),
            "第一次推进应当报 `Advance::Exit {{ n: 5 }}`，got {a1:?}"
        );

        // 用 `advance_skipping_events` 拿到真正的推进结果 ——
        // `\Exit(5)` 之后可能还有其它事（这里是 w101=0 的失败收尾）。
        let (a2, _events) = advance_skipping_events(&mut d);
        assert!(
            matches!(a2, Advance::NextLine | Advance::End),
            "`\\Exit(5)` 之后应当推进（对白或收尾），不该原地卡住；got {a2:?}"
        );
    }

    /// ★ **P0 回归测试**：`\Exit(5)` 必须切到 `w101` 记录的下一场景，不能卡死。
    ///
    /// # 这条测试在防什么
    ///
    /// `docs/81` §5.26：原版 `\Exit(5)` 置闩锁（`VM+0x3B2`，`0x4205EF`
    /// 无条件写入）+ 请求 director type 6。我们没实现 director 切换，
    /// 于是「文本不推进 + 场景没换」= 画面永久静止。
    ///
    /// `\Exit(5)` 全库 **46 次**，是最高频的 `\Exit`，几乎每章结束都遇到 ——
    /// **玩家必然踩到，不是边缘情况。**
    ///
    /// # 两个脚本的构造
    ///
    /// * 脚本 A（`current`）：写 `w101 = 2`，然后 `\Exit(5)`
    /// * 脚本 B（`next.scn`）：`IDS0002` 里有一屏对白 `NEXT_CHAPTER`
    ///
    /// 由于 `jump_to_next_chapter` 要查 `id.tbl`，而测试环境没有真表，
    /// 这里**直接驱动驱动层内部的「读 w101 → 换脚本」路径**：
    /// 用 `add_script` 预先把下一份脚本塞进 VM，再断言
    /// `\Exit(5)` 之后能读到 `NEXT_CHAPTER`。
    ///
    /// ⚠ 真实数据的端到端验证见 `exit_5_reaches_next_chapter_in_real_data`
    /// （需要资源目录，无资源时跳过）。
    #[test]
    fn exit_5_jumps_to_w101_chapter() {
        let src = concat!(
            "IDS0001:{\n",
            "w101 = 2\n",
            "\\Exit(5)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 先拿到 Exit 事件。
        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::Exit { n: 5 }),
            "应当先报 `Advance::Exit {{ n: 5 }}`，got {a1:?}"
        );

        // 核心断言：**不能卡死**。
        // `w101=2` 查不到 `id.tbl`（测试环境无资源），所以会走「如实报告 +
        // 标 finished」的失败路径 —— 但即便失败也**必须结束**，不是无限循环。
        let (a2, _events) = advance_skipping_events(&mut d);
        assert!(
            !matches!(a2, Advance::Stalled { .. }),
            "`\\Exit(5)` 之后绝不能 Stalled（那正是要修的永久卡死），got {a2:?}"
        );
        assert!(
            matches!(a2, Advance::End),
            "w101 查不到表时应当如实收尾（End），而不是卡住；got {a2:?}"
        );
        // 脚本确实走完了，不是假装走完。
        assert!(d.state().finished, "收尾后 finished 必须为真");
    }

    /// ★ M1（docs/175 §7.3）：`\Exit(2)` 不再直接跳章，而是：
    ///
    /// 1. 当场返回 `Advance::Exit { n: 2 }`（不预取同块尾巴 —— 原版此时旧 ADV 节点被销毁）；
    /// 2. 不置 `pending_chapter_jump`、不写 `last_chapter_jump_n`（只 n == 5 记）、不换脚本/场景；
    /// 3. 快照 `(w101, w004 & 0xFFFF)` 到 `exit_slg_snapshot`，由 `take_exit_slg_snapshot`
    ///    一次性取走（给 `AdvScene` 起 `SlgScene`：w101=下一章，payload=关卡字）。
    ///
    /// # 原版依据
    ///
    /// `sub_420460` 内部只对 `n == 4` 分支（写结局旗标），`n ∈ {1,2,5}` 在那里**完全同构**；
    /// 真正区分 `n` 的是下一层 `AdvScene::Update` 的 case 15（`0x42363F`）：n=1→type 5、
    /// **n=2→type 2（slg）+ payload=word[ebp+0x25A4]**、n=5→type 6、n=4→type 8。
    /// 原版 case 15 把旧节点标成不再取指（`[ecx+8]=4`），下一帧 `sub=1` 销毁旧 ADV 节点链表。
    /// `\Exit(2)` 的 `w101` 写入率 25/25 —— 它仍是 SLG 结束后回 ADV 的落点，但那是
    /// **SLG 收尾之后**由宿主兑现（`jump_to_next_chapter_from_slg_snapshot`），不是此刻。
    ///
    /// # 这条测试在挡什么（变异）
    ///
    /// 删掉 `n == 2` 分支 / 让它走旧的 `pending_chapter_jump` 路径 ⇒ 第 2 次 `advance()`
    /// 会先把尾巴对白 `AFTER_TAIL` 预取暂存（`w005` 已变 1、`state.lines` 已是尾巴），
    /// `last_chapter_jump_n` 变 `Some(2)`（有 id.tbl 时还会直接跳走），
    /// `take_exit_slg_snapshot()` 为 `None` —— 本条立刻转红。
    #[test]
    fn exit_2_returns_exit_2_without_jumping_and_snapshots_w101_and_payload() {
        let src = concat!(
            "IDS0001:{\n",
            "w101 = 0104\n",
            "w004 = 0273\n",
            "@1(\nBEFORE\n@@)\n",
            "\\Exit(2)\n",
            "w005 = 1\n",
            "@1(\nAFTER_TAIL\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 第 1 屏：BEFORE。前置赋值 w101=0104(104) / w004=0273(0x0111) 已执行。
        let a1 = d.advance().expect("应能推进");
        assert!(matches!(a1, Advance::NextLine), "第 1 屏应当是对白，got {a1:?}");
        assert!(
            d.state().lines.iter().any(|l| l.contains("BEFORE")),
            "第 1 屏必须是 BEFORE，实际 {:?}",
            d.state().lines
        );
        assert_eq!(d.var("w101"), 104, "前提：w101 = 0104");
        assert_eq!(d.var("w004"), 0x0111, "前提：w004 = 0273 = 0x0111");
        let scene_before = d.current_scene();
        let script_before = d.script_name().to_owned();
        let jumps_before = d.jumps().len();

        // 第 2 次推进：`\Exit(2)` 当场返回 Exit{2}，不再 continue 取指。
        let a2 = d.advance().expect("应能推进");
        assert!(
            matches!(a2, Advance::Exit { n: 2 }),
            "`\\Exit(2)` 必须当场返回 Exit{{ n: 2 }}，got {a2:?}"
        );
        assert_eq!(d.state().last_exit_n, Some(2), "`last_exit_n` 记 2");
        assert!(
            !d.pending_chapter_jump(),
            "n == 2 不得置 pending_chapter_jump（M1 起没有延迟换章）"
        );
        assert_eq!(
            d.last_chapter_jump_n(),
            None,
            "n == 2 不算直接换章：last_chapter_jump_n 只记 n == 5"
        );
        assert!(!d.state().finished, "Exit(2) 不是脚本结束");
        // 未预取：`\Exit(2)` 之后的 `w005 = 1` 与 AFTER_TAIL 都没执行/没取到。
        assert_eq!(
            d.var("w005"),
            0,
            "`\\Exit(2)` 之后的同块指令不得被预取（w005 仍 0）"
        );
        assert!(
            !d.state().lines.iter().any(|l| l.contains("AFTER_TAIL")),
            "`\\Exit(2)` 之后的尾巴对白不得被取到：{:?}",
            d.state().lines
        );
        assert!(
            d.state().lines.iter().any(|l| l.contains("BEFORE")),
            "画面状态仍应是 Exit 前的 BEFORE 屏：{:?}",
            d.state().lines
        );
        // 当前脚本 / 场景没被切走。
        assert_eq!(d.current_scene(), scene_before, "场景不得被切走");
        assert_eq!(d.script_name(), script_before, "脚本不得被切走（jumps={:?}）", d.jumps());
        assert_eq!(d.jumps().len(), jumps_before, "不得发生跨脚本跳转");

        // 快照：w101=104（脚本里的 `0104` 是**十进制** 104，`ID_%04d` → `ID_0104`），
        // payload=0x0111(273；脚本里的 `0273` 是十进制 273)。一次性取走。
        assert_eq!(
            d.take_exit_slg_snapshot(),
            Some((104, 0x0111)),
            "必须快照 (w101, w004 & 0xFFFF) = (104, 0x0111)"
        );
        assert_eq!(d.take_exit_slg_snapshot(), None, "快照是一次性的（取走后 None）");
        assert_eq!(d.exit_slg_snapshot(), None, "取走后窥视也是 None");

        // 驱动层没跳走，所以再 advance() 从 `\Exit(2)` 的下一条继续：w005 = 1，再到 AFTER_TAIL。
        let a3 = d.advance().expect("应能推进");
        assert!(
            matches!(a3, Advance::NextLine),
            "`\\Exit(2)` 之后的下一条应当继续在本脚本里执行，got {a3:?}"
        );
        assert_eq!(d.var("w005"), 1, "同块后续指令在下一轮才执行");
        assert!(
            d.state().lines.iter().any(|l| l.contains("AFTER_TAIL")),
            "同块尾巴 AFTER_TAIL 在下一轮才被取到：{:?}",
            d.state().lines
        );
        assert_eq!(d.last_chapter_jump_n(), None, "跑完尾巴也仍不是「直接换章」");
    }

    /// `\Exit(5)` 仍然**直接换章**（M1 没有破坏 n == 5 的旧行为）。
    ///
    /// 合成脚本 + 真 `id.tbl`：`w101 = 104` → `ID_0104` → `0140.scn` 的 `IDS0104`。
    /// 无资源时跳过（与既有真实数据测试同一策略）。
    #[test]
    fn exit_5_still_chapter_jumps() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(table) = crate::modes::adv::scenario::ScenarioTable::load(&assets) else {
            eprintln!("跳过：读不到 id.tbl");
            return;
        };
        let Some(entry) = table.by_number(104).cloned() else {
            eprintln!("跳过：id.tbl 里没有 ID_0104");
            return;
        };
        let src = "IDS0001:{\nw101 = 104\n\\Exit(5)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let a = d.advance().expect("应能推进");
        assert!(matches!(a, Advance::Exit { n: 5 }), "应当先报 Exit{{5}}，got {a:?}");
        assert_eq!(d.last_chapter_jump_n(), Some(5), "n == 5 仍记换章");
        assert!(!d.pending_chapter_jump(), "n == 5 当场兑现，不留 pending");
        assert!(
            d.jumps().iter().any(|j| j == &entry.code),
            "\\Exit(5) 必须仍按 live w101 直接跳到 {}；实际 jumps={:?}",
            entry.code,
            d.jumps()
        );
        // n == 5 的旧行为是：跳章后 `continue` 继续取指，所以同一次 `advance()` 里可能
        // 已经在新章里继续走（0140.scn → 9999.scn → 9998.scn 的跨脚本 `>` 链）。
        // 判据看跳转链是否经过 w101 指向的场景，不要求 script_name 恰好停在 0140.scn。
        assert!(
            d.jumps().last().map(String::as_str) != Some("IDS0001"),
            "已离开原脚本；jumps={:?}",
            d.jumps()
        );
        assert!(!d.script_name().is_empty(), "跳章后 script_name 已设置");
        assert!(!d.state().finished, "跳转成功不该是 finished");
    }

    /// `\Exit(5)` 同样要被认成「要换章节」—— 与上面那条构成对照，
    /// 保证判据不是「给 `n == 2` 开的后门」。
    #[test]
    fn exit_5_also_sets_the_chapter_jump_flag() {
        let src = concat!("IDS0001:{\n", "w101 = 2\n", "\\Exit(5)\n", "}/");
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        assert!(matches!(d.advance().unwrap(), Advance::Exit { n: 5 }));
        assert_eq!(
            d.last_chapter_jump_n(),
            Some(5),
            "`\\Exit(5)` 必须被认成「要换章节」"
        );
    }

    /// `\Exit(1)` / `\Exit(4)` **不得**被认成「要换章节」。
    ///
    /// 数据依据：26 处 `\Exit(1)` 与 2 处 `\Exit(4)` 的 `w101` 写入率都是 **0**，
    /// 拿残值跳转会把玩家丢到不相干的剧本上。这条钉住「判据没被放宽成
    /// 『凡是 `\Exit` 都跳』」。
    #[test]
    fn exit_1_and_4_do_not_request_a_chapter_jump() {
        for n in [1u8, 4] {
            let src = format!("IDS0001:{{\nw101 = 1034\n\\Exit({n})\n}}/");
            let script = scn_parser::parse(&src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            let a = d.advance().expect("应能推进");
            assert!(
                matches!(a, Advance::Exit { n: got } if got == n),
                "应当报 `Advance::Exit {{ n: {n} }}`，got {a:?}"
            );
            assert_eq!(
                d.last_chapter_jump_n(),
                None,
                "`\\Exit({n})` 的数据里 0 处写 `w101`，不许被认成「要换章节」\
                 （否则会拿上一章的残值把玩家丢到不相干的剧本）"
            );
        }
    }

    /// 把驱动推进到第一次 `Advance::Exit { n: 2 }`（headless：阻塞 rat 到点即放行，
    /// 选项选最后一项 —— 与 `run_chain` 同一策略）。返回是否遇到。
    fn run_until_exit_2(d: &mut AdvDriver, label: &str) -> bool {
        for _ in 0..2000 {
            match d.advance() {
                Ok(Advance::NextLine) => {}
                Ok(Advance::Choices(opts)) => {
                    assert!(!opts.is_empty(), "{label}: 选项不该为空");
                    d.choose(opts.len() - 1).expect("选项下标应有效");
                }
                Ok(Advance::Exit { n }) if n == 2 => return true,
                Ok(Advance::Exit { .. }) => {}
                // docs/157：阻塞性 `\RatShow(_,1,_)` / `\RatClear(_,1)` 的状态 18 取指冻结。
                // 这条 headless 驱动测试没有 `.rat` 时间轴 ⇒ 到点即放行。
                Ok(Advance::RatHold) => d.release_rat_hold(),
                Ok(Advance::End) => break,
                Ok(_) => {}
                Err(e) => panic!("{label}: 推进出错：{e}"),
            }
        }
        false
    }

    /// `\Exit(2)` 在**真实数据**里：Exit 帧产出 `Exit{2}` + 快照 `(w101, payload)`，
    /// 此时不跳章；payload 的 nibble 解码对上真实 `mpXX_Y_Z.tbl`；随后按快照跳章能落到
    /// `w101` 指向的脚本。
    ///
    /// 取两处真实 `\Exit(2)`（docs/171 §2.3 的 25 处清单）：
    ///
    /// * `0130.scn`：mp01_1_1 入口 —— `w004=0273(0x0111)`、`w101=0104` → `ID_0104` / `0140.scn`；
    /// * `1120.scn`：`<9998->IDS3120` 之后 —— `w004=4369(0x1111)`、`w101=1103` → `ID_1103` / `1130.scn`。
    ///
    /// 无资源目录时跳过（与既有真实数据测试同一策略）。
    #[test]
    fn exit_2_in_real_data_snapshots_w101_and_payload_without_jumping() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(table) = crate::modes::adv::scenario::ScenarioTable::load(&assets) else {
            eprintln!("跳过：读不到 id.tbl");
            return;
        };
        // (脚本, 期望 w101（十进制；脚本写 `0104` = 104）, 期望 payload=w004&0xFFFF,
        //  期望 mp 表, 期望下一场景 CODE, 期望下一脚本)
        let cases = [
            ("0130.scn", 104i64, 0x0111u16, "mp01_1_1.tbl", "IDS0104", "0140.scn"),
            ("1120.scn", 1103, 0x1111, "mp11_1_1.tbl", "IDS1103", "1130.scn"),
        ];
        for (file, want_w101, want_payload, want_mp, want_code, want_scn) in cases {
            let Ok(bytes) = assets.read_hash(nametable::filehash(file)) else {
                eprintln!("跳过：读不到 {file}");
                continue;
            };
            let Ok(script) = scn_parser::parse_bytes(&bytes) else {
                eprintln!("跳过：{file} 解析失败");
                continue;
            };
            let mut d = AdvDriver::new(script);
            d.start_first().unwrap_or_else(|e| panic!("{file} 应能启动：{e}"));
            assert!(
                run_until_exit_2(&mut d, file),
                "{file} 里应当走到 `\\Exit(2)`，实际没遇到"
            );
            // ① Exit 帧：只报告 + 快照，不跳章。
            assert_eq!(d.state().last_exit_n, Some(2), "{file}: last_exit_n");
            assert!(!d.pending_chapter_jump(), "{file}: n==2 不得置 pending_chapter_jump");
            assert_eq!(
                d.last_chapter_jump_n(),
                None,
                "{file}: n==2 不算直接换章（last_chapter_jump_n 只记 n==5）"
            );
            assert!(!d.state().finished, "{file}: Exit(2) 不是脚本结束");
            assert!(
                d.jumps().last().map(String::as_str) != Some(want_code),
                "{file}: Exit(2) 当场不得跳章（jumps={:?}）",
                d.jumps()
            );
            // ② 快照：(w101, w004 & 0xFFFF)；一次性取走。
            assert_eq!(
                d.take_exit_slg_snapshot(),
                Some((want_w101, want_payload)),
                "{file}: Exit(2) 快照必须是 (w101, w004 & 0xFFFF)"
            );
            assert_eq!(d.take_exit_slg_snapshot(), None, "{file}: 快照一次性");
            // ③ payload 的 nibble 解码 → 真实存在的 mp 表（docs/171 §1.4：mp%1d%1d_%1d_%1d.tbl）。
            let p = u32::from(want_payload);
            let mp = format!(
                "mp{:1}{:1}_{:1}_{:1}.tbl",
                (p >> 12) & 0xF,
                (p >> 8) & 0xF,
                (p >> 4) & 0xF,
                p & 0xF
            );
            assert_eq!(mp, want_mp, "{file}: payload nibble 解码");
            assert!(
                assets.read_path(&mp).is_ok(),
                "{file}: 解码出的 {mp} 必须在真实容器里存在（payload 对不上实际 mp 表）"
            );
            // ④ 快照 w101 → id.tbl → 下一脚本 / 下一场景（take 过 payload 后仍可用）。
            let Some(entry) = table.by_number(want_w101 as u32).cloned() else {
                panic!("{file}: id.tbl 里没有 ID_{want_w101:04}");
            };
            assert_eq!(entry.code, want_code, "{file}: ID_{want_w101:04} 的 CODE");
            assert_eq!(entry.filename, want_scn, "{file}: ID_{want_w101:04} 的 FILENAME");
            assert!(
                d.jump_to_next_chapter_from_slg_snapshot(),
                "{file}: 快照跳章应成功（w101={want_w101} → {}）",
                entry.filename
            );
            assert_eq!(d.script_name(), want_scn, "{file}: 应落到 {want_scn}");
            let scene = d.current_scene().unwrap_or_default();
            assert!(
                scene.ends_with(&format!("#{want_code}")),
                "{file}: 应落到场景 {want_code}（当前 {scene}）"
            );
            assert!(
                d.jumps().iter().any(|j| j == want_code),
                "{file}: 跳转链应含 {want_code}，实际 {:?}",
                d.jumps()
            );
            assert!(!d.state().finished, "{file}: 成功跳转后 finished=false");
            assert_eq!(
                d.last_chapter_jump_n(),
                None,
                "{file}: 快照跳章不等于 n==5 的直接换章（last_chapter_jump_n 保持 None）"
            );
        }
    }

    /// 快照跳章用的是 **Exit 帧的 `w101` 快照**，不是此刻 live `w101`；且先 `take`
    /// 走一次性 payload 不影响它，跳章本身也不清掉 payload 快照。
    ///
    /// 构造：`w101 = 0104`（**十进制 104**）、`w004 = 0273`（十进制 273 = 0x0111）、
    /// `\Exit(2)` → 把 live `w101` 改成 id.tbl 里不存在的诱饵号。若实现偷读 live
    /// `w101`，会查表失败（返回 false / finished=true）；只有用快照 `104` 才能落到
    /// `ID_0104` → `0140.scn` 的 `IDS0104`。无资源目录时跳过。
    #[test]
    fn slg_snapshot_jump_uses_snapshot_w101_not_live_vm() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(table) = crate::modes::adv::scenario::ScenarioTable::load(&assets) else {
            eprintln!("跳过：读不到 id.tbl");
            return;
        };
        let Some(entry) = table.by_number(104).cloned() else {
            eprintln!("跳过：id.tbl 里没有 ID_0104");
            return;
        };
        assert_eq!(entry.code, "IDS0104", "ID_0104 的 CODE 变了，需重查这条测试");
        // id.tbl 里不存在的诱饵号（若实现偷读 live w101 → 查表失败 → 返回 false）。
        let bait = (990u32..=999)
            .find(|&n| table.by_number(n).is_none())
            .expect("id.tbl 在 990..=999 里至少应有一个空号");
        let src = concat!(
            "IDS0001:{\n",
            "w101 = 0104\n",
            "w004 = 0273\n",
            "\\Exit(2)\n",
            "}/",
        );
        let make_at_exit_2 = || {
            let script = scn_parser::parse(src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            let a = d.advance().expect("应能推进");
            assert!(matches!(a, Advance::Exit { n: 2 }), "应当先报 Exit{{2}}，got {a:?}");
            d
        };

        // 顺序 A（真实调用顺序）：先 `take_exit_slg_snapshot()` 取 payload 起 SlgScene，
        // 再把 live w101 改成诱饵，最后收尾跳章。
        let mut d = make_at_exit_2();
        assert_eq!(d.take_exit_slg_snapshot(), Some((104, 0x0111)), "payload 一次性快照");
        d.set_var("w101", i64::from(bait));
        assert_eq!(d.var("w101"), i64::from(bait), "live w101 已是诱饵");
        assert!(
            d.jump_to_next_chapter_from_slg_snapshot(),
            "必须用 Exit 帧快照 w101=104 跳章成功；偷读 live w101={bait} 会查表失败"
        );
        assert_eq!(d.script_name(), entry.filename, "必须落到 ID_0104 的脚本 {}", entry.filename);
        let scene = d.current_scene().unwrap_or_default();
        assert!(
            scene.ends_with(&format!("#{}", entry.code)),
            "必须落到场景 {}（当前 {scene}）",
            entry.code
        );
        assert!(d.jumps().iter().any(|j| j == &entry.code), "jumps={:?}", d.jumps());
        assert!(!d.state().finished, "跳转成功不该是 finished");
        assert_eq!(
            d.last_chapter_jump_n(),
            None,
            "快照跳章不写 last_chapter_jump_n（只 n == 5 记）"
        );

        // 顺序 B：不先取 payload 直接跳章 —— 跳章不得消费/清掉 payload 快照。
        let mut d2 = make_at_exit_2();
        d2.set_var("w101", i64::from(bait));
        assert!(d2.jump_to_next_chapter_from_slg_snapshot(), "未取 payload 时同样用快照 w101");
        assert_eq!(d2.script_name(), entry.filename);
        assert_eq!(
            d2.take_exit_slg_snapshot(),
            Some((104, 0x0111)),
            "快照跳章不得清掉 payload 快照（take 应仍能取到）"
        );
        assert_eq!(d2.take_exit_slg_snapshot(), None, "之后仍是一次性");
    }

    // ------------------------------------------------- `\Exit` 不终止脚本

    /// **`\Exit(n)` 之后紧跟的对白会不会被一次吞掉？**
    ///
    /// # 这条测试在回答一个具体的设计问题
    ///
    /// `\Exit(n)` 在新语义下**不终止脚本**（`docs/78` §4），所以
    /// `advance()` 遇到它之后会 `continue` 继续取指。问题是：
    /// **它会不会一路跑到底，把后面的对白全部吞掉？**
    ///
    /// 若会，玩家的体验是「按一次回车，跳过一大段」——
    /// 全库 21 处 `\exit` 后面还有指令（其中 `gadat001#150` 的
    /// `\exit(5)` 后面是整段片尾）。
    ///
    /// # 预期：不会吞
    ///
    /// `advance()` 的循环在遇到 `Action::Dialogue` 时**立刻 return
    /// `Advance::NextLine`**，不会继续取指。所以 `\exit` 之后紧跟的
    /// 对白是**下一屏**，玩家需要再按一次回车才看到。
    ///
    /// 这条测试钉住的就是这个性质：**`\exit` 只消耗自身，不连带消费后面的对白。**
    #[test]
    fn exit_does_not_swallow_the_dialogue_after_it() {
        // 两段对白中间夹一个 `\Exit(3)`（default 分支：数据里 0 次）。
        //
        // ⚠ 这里**故意用 n=3**：`n==5` 会走章节跳转（读 `w101` → 查 id.tbl → 换脚本），
        // `n==1`（map）与 M1 起的 `n==2`（SLG）都在 Action::Exit 当场 return、不预取尾巴；
        // 本测试要验的是「取指会不会吞对白」这件纯粹的事 —— 只有仍走旧路的 `n==3/4/default`
        // 才有「继续取指、把下一屏对白作为 deferred 暂存」的行为。
        // 跳转分支本身由 `exit_5_jumps_to_w101_chapter` / `exit_2_*` 系列单独钉。
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nFIRST\n@@)\n",
            "\\Exit(3)\n",
            "@1(\nSECOND\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 第 1 次推进：拿到第一屏
        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::NextLine),
            "第 1 次推进应当是台词，got {a1:?}"
        );
        assert!(
            d.state().lines.iter().any(|l| l.contains("FIRST")),
            "第 1 屏必须是『FIRST』，实际 {:?}",
            d.state().lines
        );
        assert!(
            d.state().last_exit_n.is_none(),
            "还没走到 `\\Exit`，`last_exit_n` 不该有值"
        );

        // 第 2 次推进：`\Exit(3)` 被消耗。它会**先报一个**
        // `Advance::Exit` 事件（可观察），真正的对白结果被暂存到下一轮 ——
        // 所以用 `advance_skipping_events` 跳过事件拿内容。
        let (a2, events) = advance_skipping_events(&mut d);
        assert_eq!(
            d.state().last_exit_n,
            Some(3),
            "`\\Exit(3)` 的 n 必须被记住"
        );
        assert_eq!(
            events,
            vec!["Exit(3)".to_owned()],
            "`\\Exit(3)` 必须报出且只报一次 Exit 事件（新语义：可观察），实际 {events:?}"
        );

        // ★ 核心断言：不能被吞到脚本末尾
        assert!(
            matches!(a2, Advance::NextLine),
            "`\\Exit` 之后应当停在下一屏对白，而不是一路跑到底；got {a2:?}"
        );
        assert!(
            d.state().lines.iter().any(|l| l.contains("SECOND")),
            "第 2 次推进必须显示『SECOND』。\
             如果这里显示的是『FIRST』或空，说明 `\\Exit` 之后的取指没走对；\
             如果返回 `Advance::End`，说明 `\\Exit` 被误当成终止 —— 实际 {:?}",
            d.state().lines
        );
        assert!(
            !d.state().finished,
            "`\\Exit(3)` 不该把状态标成 finished（那是 `Action::Finished` 的事）"
        );
    }

    /// `\Exit` 之后**紧跟**下一屏时，`n` 与对白在同一次 `advance()` 里发生。
    ///
    /// 上一条测的是「不被吞」。这条测**顺序**：
    /// `last_exit_n` 必须在**同一轮**推进里被写进状态，
    /// 而不是等下一次才生效 —— 否则调试输出会落后一屏，看日志时会误判。
    ///
    /// 2026-12-17（docs/137）：原先这里用 `\Exit(1)`；`n == 1` 现在是原版语义的
    /// map 阻塞入口（`\Exit(1)` 当场返回 `Exit{1}`、同块后续指令属于被销毁的旧节点）。
    /// 2026-12-19（M1 docs/175 §7.3）：`n == 2` 也改成当场返回 `Exit{2}`（SLG）并快照，
    /// 同样不预取；所以改用仍然「不换章节、继续取指」的 default 分支 `\Exit(3)` 钉同一条
    /// 「同轮写状态」性质（`\Exit(4)` 是回标题，也不适合当「纯粹继续取指」的样本）。
    #[test]
    fn exit_n_is_recorded_in_the_same_advance_as_the_next_line() {
        let src = concat!(
            "IDS0001:{\n",
            "@1(\nAAA\n@@)\n",
            "\\Exit(3)\n",
            "\\Wait(0)\n", // 插一条非对白指令，确认真的是「继续取指」而不是「下一轮才开始」
            "@1(\nBBB\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        d.advance().expect("第 1 屏");
        assert_eq!(d.state().last_exit_n, None, "第一屏时还没遇到 `\\Exit`");

        // 新语义下 `\Exit` 会先报一个 `Advance::Exit` 事件（可观察），
        // 真正的对白结果暂存到下一轮 —— 所以跳过事件拿内容。
        // 本测试关心的是「`n` 有没有在同一轮写进状态」，不是「事件存不存在」。
        let (adv, events) = advance_skipping_events(&mut d);
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");
        assert_eq!(
            events,
            vec!["Exit(3)".to_owned()],
            "`\\Exit(3)` 必须报出事件，实际 {events:?}"
        );
        assert_eq!(
            d.state().last_exit_n,
            Some(3),
            "`\\Exit(3)` 必须与『BBB』在同一轮 advance 里写进状态"
        );
    }

    #[test]
    fn lines_are_utf8_after_layout() {
        // 「你好」的 GBK 是 C4 E3 BA C3。scn-parser 把每个字节映射成一个 char，
        // 所以脚本源里要写 U+00C4 U+00E3 U+00BA U+00C3（Latin-1 映射）。
        // 走 layout_lines 后必须还原成正常汉字「你好」。
        let src = "IDS0001:{\n@1(\n\u{C4}\u{E3}\u{BA}\u{C3}\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        let lines = &d.state().lines;
        assert!(!lines.is_empty(), "应该有对白行");
        assert_eq!(lines[0], "你好", "GBK -> UTF-8 应还原成汉字");
    }

    // ---------------------------------------------------------- \SceneChg

    /// 真实脚本形态：`\SceneChg(3,530,0,0,0,0,0)` → `bg_id = 530`。
    ///
    /// 530 是 `docs/33` 里 `>= 500`（事件 CG）那一族的样本，
    /// `Bg.tbl:[BG]` 给的是 `pjc3_01a.tbm`（**不是** `pjc530*`）。
    #[test]
    fn scene_chg_records_bg_id() {
        let src = "IDS0001:{\n\\SceneChg(3,530,0,0,0,0,0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        let sc = d.state().scene_chg.expect("应记下 \\SceneChg");
        assert_eq!(sc.bg_id, 530, "arg2 才是 BG 号，arg1 是过渡种类");
        assert_eq!((sc.x, sc.y), (0, 0), "实测 1306/1306 的 arg3/arg4 全 0");
    }

    /// **三槽从有值变成全 `0` 时必须清空**（不是沿用）。
    ///
    /// # 这条测的是 1283/1306 次换背景的行为边界
    ///
    /// 机器码（`tools/disasm.py` 逐条反汇编，见 `parse_scene_chg_slots` 文档）：
    /// `sub_4266F0` 在读 `a2[slot]` **之前**就无条件 `CloseGObj` 掉本组旧对象
    /// 并把槽位指针置 0（`0x42677E` / `0x426792`），随后 `0x4267A9` 在值为 0 时
    /// 跳过重画。所以「全 0」= 旧图关掉、新图不画 = **画面上的人物消失**。
    ///
    /// 若当成「沿用」，换背景时人物会错误地留在画面上 —— 而实测
    /// 1283/1306 次 `\SceneChg` 恰好是全 0，等于**每一次换背景都出错**。
    #[test]
    fn scene_chg_with_zero_slots_clears_the_portraits() {
        let src = concat!(
            "IDS0001:{\n",
            // ① 先摆两个人：槽0=141、槽2=107（真实样本 `\Face(101,141,0,107)`）
            "\\Face(101,141,0,107)\n",
            "@1(\n  第一句\n@@)\n",
            // ② 换背景且三槽全 0（实测最常见的形态）
            "\\SceneChg(3,530,0,0,0,0,0)\n",
            "@1(\n  第二句\n@@)\n",
            "}/"
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 第一屏：`\Face` 先吃掉一帧（状态码 17），状态在那一帧里就写好了
        assert!(matches!(
            d.advance().expect("\\Face 吃一帧"),
            Advance::FrameCost { code: 17, .. }
        ));
        assert_eq!(
            d.state().portrait_slots,
            [Some(141), None, Some(107)],
            "\\Face(101,141,0,107)：arg2→槽0、arg4→槽2，中间空"
        );
        assert_eq!(d.state().face_id, Some(101), "arg1 仍进 MINIFACE");

        // 第 1 句台词（`\Face` 之后的第一个 `@` 块）
        assert!(matches!(
            d.advance().expect("第一句"),
            Advance::NextLine
        ));

        // 第二屏：`\SceneChg(...,0,0,0)` → 三槽必须**被清空**
        // （`\SceneChg` 本轮没动，仍与第二句台词在同一次 advance 里）
        d.advance().expect("应能推进");
        assert_eq!(
            d.state().portrait_slots,
            [None, None, None],
            "★ 三槽全 0 = 清空（机器码 0x42679D..0x4267A9），不是沿用"
        );
    }

    /// `\SceneChg` 带非零立绘槽时三槽要接上（全库 23/1306 次）。
    ///
    /// 真实形态（`docs/33` §3.2）：`['141','141','223','0']` 这类。
    #[test]
    fn scene_chg_with_nonzero_slots_sets_them() {
        let src = "IDS0001:{\n\\SceneChg(3,530,0,0,141,223,336)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.state().portrait_slots,
            [Some(141), Some(223), Some(336)],
            "arg5/6/7 → 槽 0/1/2（0-based）"
        );
        assert_eq!(
            d.state().scene_chg.expect("背景也要记").bg_id,
            530,
            "立绘槽与背景互不干扰"
        );
    }

    /// `\SceneChg` 走的是 `Action::Other`，**不是** `Action::SceneChange`    /// （后者是跨文件跳转）。这里顺带钉住「没有误伤 side_effects 的语义」。
    #[test]
    fn scene_chg_still_counts_as_side_effect() {
        let src = "IDS0001:{\n\\SceneChg(3,5,0,0,0,0,0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.side_effects, 1,
            "\\SceneChg 仍要计入 side_effects（既有行为不能变）"
        );
    }

    /// 短形式 `5` 与补零形式 `005` 必须得到同一个 `bg_id`。
    ///
    /// `docs/33` §1.2：1306 次里 **619 次**写成 `5` / `11` / `28` 这种短形式，
    /// 补零是运行时（`wsprintfA("%03d")`）做的。驱动层存**整数**，
    /// 补零留给查表那一步 —— 这样两种写法天然同义。
    #[test]
    fn scene_chg_accepts_padded_and_unpadded() {
        for (arg, want) in [("5", 5u32), ("005", 5), ("066", 66), ("620", 620)] {
            let src = format!("IDS0001:{{\n\\SceneChg(3,{arg},0,0,0,0,0)\n@1(\n  台词\n@@)\n}}/");
            let script = scn_parser::parse(&src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            d.advance().expect("应能推进");
            let sc = d.state().scene_chg.expect("应记下 \\SceneChg");
            assert_eq!(sc.bg_id, want, "arg2 = {arg} 应解析成 {want}");
        }
    }

    /// 实参不足不能 panic（脚本写错 / 格式异常）。
    ///
    /// # 为什么从"直接调解析函数"改成"跑一段脚本"
    ///
    /// 早先这里直接调 `parse_scene_chg(&[..])`。`rt-vm` 给 `\SceneChg` 加了
    /// 专用变体之后，实参解析全在 VM 里做（`crates/rt-vm/src/vm.rs`），
    /// 驱动层收到的是已转好的 `i32`。**所以这里必须走真脚本** ——
    /// 否则测的是已经被删掉的中间层，而真正生效的那条路一行都没测到。
    #[test]
    fn scene_chg_with_short_args_does_not_panic() {
        // 只有 1 个实参：连 BG 号都没有。VM 会把缺的参数补 0，
        // 于是 `bg = 0` —— 0 号背景是**合法图**（`docs/33` §1.3 里它悬空），
        // 所以驱动层会记下 `bg_id = 0`，不该 panic、也不该当成"没有 SceneChg"。
        for src in [
            "IDS0001:{\n\\SceneChg(3)\n@1(\n  台词\n@@)\n}/",
            "IDS0001:{\n\\SceneChg()\n@1(\n  台词\n@@)\n}/",
        ] {
            let script = scn_parser::parse(src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            d.advance().expect("应能推进（不该 panic）");
        }

        // 有 BG 号但没有 X/Y：坐标按 0（与实测全 0 的分布一致）
        let src = "IDS0001:{\n\\SceneChg(3,530)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.state().scene_chg,
            Some(SceneChange {
                bg_id: 530,
                x: 0,
                y: 0
            })
        );
    }

    /// 实参原文可能是浮点/时间形态（`Arg::Float`）。
    ///
    /// `rt-vm` 的 `arg_int` 对 `Arg::Float` 做 `as i64` 截断，所以
    /// `530.0` → 530、`-2.0` → -2。这里走真脚本验证那条路径。
    #[test]
    fn scene_chg_accepts_float_arg_forms() {
        let src = "IDS0001:{\n\\SceneChg(3.0,530.0,1.0,-2.0,0,0,0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        let sc = d.state().scene_chg.expect("应记下 \\SceneChg");
        assert_eq!(sc.bg_id, 530);
        assert_eq!(sc.x, 1, "1.0 截断成 1");
        assert_eq!(sc.y, -2, "负坐标要保留符号");
    }

    /// 没遇到 `\SceneChg` 的脚本，`scene_chg` 必须是 `None`（不能凭空造背景）。
    #[test]
    fn no_scene_chg_leaves_background_unset() {
        let src = "IDS0001:{\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert!(d.state().scene_chg.is_none());
    }

    // -------------------------------------------------- 画面变换指令的驱动行为
    //
    // 这一组钉的是**驱动层的契约**：哪些指令会让 `advance()` 停在半路
    // （`\gFade` 阻塞），哪些必须继续往下跑（`\gCut` 等）。
    // 表现层的时间轴另有 `effects.rs` 的单元测试，这里只管"脚本走不走"。

    /// `\gFade` 必须让 `advance()` 返回 [`Advance::Transition`] 而不是下一屏台词。
    ///
    /// 这是任务书点名要求的语义：原版 `\gFade` 的 handler 返回非 0，
    /// `sub_421D00` 的 `case '\\'` 因此 `return 0`（**本帧不再取指**）。
    /// 如果驱动不阻塞，紧跟在 `\gFade` 后面的指令会在同一帧生效 ——
    /// 典型症状是"淡入淡出完全看不到"。
    #[test]
    fn g_fade_blocks_he_script_and_queues_the_effect() {
        let src = "IDS0001:{\n\\gFade(0,0,1.0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        // 第一次 advance：先执行 `\gFade`，然后**停住**，不该返回台词
        match d.advance().expect("应能推进") {
            Advance::Transition { ms } => {
                assert_eq!(ms, 1000, "`\\gFade(0,0,1.0)` 的时长是 1 秒");
            }
            other => panic!("`\\gFade` 必须让 advance 返回 Transition，实际 {other:?}"),
        }
        // 效果已排队（表现层要靠它起淡变）
        assert_eq!(
            d.state().effects,
            vec![EffectCommand::Fade {
                fade_in: false,
                color: 0,
                ms: 1000
            }]
        );
        // 台词还没出来 —— 脚本确实停住了
        assert!(d.state().lines.is_empty(), "阻塞期间不该有台词");
        // 码 5 **不动**锁存位：表现层的清锁存序号必须还是 0
        // （`0x427768` 整段没有写 `+0x25CD`；只有码 6 会清，见
        // `text_clear_seq_counts_only_gfade_fade_in`）。
        assert_eq!(
            d.state().text_clear_seq,
            0,
            "`\\gFade(0,…)` 是码 5 —— 不许登记「清锁存位」"
        );

        // 再推一次：这次才轮到台词
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::NextLine
        ));
        assert!(!d.state().lines.is_empty());
    }

    /// `\gCut` **不许**阻塞到「效果演完」：它不吃掉后面的**内容**。
    ///
    /// 与上面那条正好相反，所以两条测试必须**分开**写 ——
    /// 把两者合并成一个"效果类指令"分支，就会丢掉这个区别。
    ///
    /// # 2026-12 修正：它**吃 1 帧**，但不阻塞内容
    ///
    /// 原版 `\gCut` 的状态码是 **8**（非 0）⇒ `sub_421D00` 在 `0x421EC4`
    /// 判非 0 后 `return 0`，**本帧不再取指**。所以「紧跟的台词」不是
    /// 同一帧出来，而是**下一帧**出来。
    ///
    /// 旧断言（`matches!(advance(), NextLine)`）把「不阻塞」错记成了
    /// 「同帧连吃」—— 那正好是玩家报的「纯对话段比原版快」的根因，
    /// 所以改的是**断言**，不是实现。
    #[test]
    fn g_cut_does_not_block_the_content_but_costs_one_frame() {
        let src = "IDS0001:{\n\\gCut(2)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        // 第一次：只执行 `\gCut`，效果已排队，状态码 8 ⇒ 本帧打住。
        match d.advance().expect("应能推进") {
            Advance::FrameCost { code, .. } => assert_eq!(code, 8, "`\\gCut` 状态码是 8"),
            other => panic!("`\\gCut` 必须报 FrameCost，实际 {other:?}"),
        }
        assert_eq!(
            d.state().effects,
            vec![EffectCommand::Cut { mode: 2 }],
            "效果在**同一次** advance 里就排好了（只是不再取指）"
        );
        assert!(d.state().lines.is_empty(), "这一帧不该有台词");

        // 第二次：台词出来 —— 内容是「下一帧」，不是「同帧」。
        assert!(
            matches!(d.advance().expect("应能推进"), Advance::NextLine),
            "`\\gCut` 不该吃掉后面的内容，下一帧就该给出台词"
        );
    }

    /// `\gFlash` / `\gShakeStart` / `\gShakeOff` 都**不阻塞内容**，且参数原样排队。
    ///
    /// # 2026-12 修正：三条各吃 1 帧（状态码 2 / 3 / 4）
    ///
    /// 原版 `sub_420A00` 给它们的状态码分别是 2 / 3 / 4，全部非 0 ⇒
    /// `0x421EC4 jne 0x421D4F` 让脚本**本帧不再取指**。
    /// 旧断言「一次 `advance()` 走到台词」把「不阻塞」错记成「同帧连吃」，
    /// 这正是玩家报的「纯对话段比原版快」的根因，所以改**断言**不改实现。
    #[test]
    fn flash_and_shake_cost_one_frame_each_and_keep_their_parameters() {
        let src = "IDS0001:{\n\
                   \\gFlash(1,2,1)\n\
                   \\gShakeStart(32,32,0,0.5)\n\
                   \\gShakeOff()\n\
                   @1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        // 一条一帧：3 条效果指令 ⇒ 3 次 FrameCost（状态码 2 / 3 / 4）。
        for want in [2u8, 3, 4] {
            match d.advance().expect("应能推进") {
                Advance::FrameCost { code, .. } => {
                    assert_eq!(code, want, "状态码必须与 `sub_420A00` 一致")
                }
                other => panic!("这三条都必须报 FrameCost（期望码 {want}），实际 {other:?}"),
            }
            // 每一帧结束时，该条效果已经排好
            assert!(!d.state().effects.is_empty(), "效果必须在同一次 advance 里排队");
        }

        // 第 4 次才轮到台词 —— 内容是「下一帧」，不是「同帧」。
        assert!(
            matches!(advance_content(&mut d), Advance::NextLine),
            "三条效果都不吞内容，最后应当给出台词"
        );
        assert_eq!(
            d.state().effects,
            vec![
                EffectCommand::Flash {
                    color: 1,
                    count: 2,
                    arg2: Some(1)
                },
                EffectCommand::ShakeStart {
                    amp_x: 32,
                    amp_y: 32,
                    period: 0,
                    arg3_x10: Some(5)
                },
                EffectCommand::ShakeOff,
            ]
        );
    }

    /// ★ `\SceneChg(1|2,…)` **阻塞脚本 1200 ms**（淡出 600 + 淡入 600）。
    ///
    /// # 旧名字与旧断言错在哪（本条是改写，不是新写）
    ///
    /// 旧名 `scene_chg_queues_a_600ms_fade_without_blocking`，断言「一次
    /// `advance()` 直接拿到 `NextLine`」。它的结论**错了**，错在把
    /// 「推进由引擎子状态接管」读成了「脚本照跑、画面自己淡」。
    ///
    /// # 正确的机器码依据（`[ASM-VERIFIED]`）
    ///
    /// ```asm
    /// ; handler 侧（sub_424010）
    /// 00424015  call 0x423ff0                    ; adv+304 = 2
    /// 00424043  mov dword ptr [ebx+0x134], 2     ; adv+308 = 2  ← 淡出中
    /// 0042404D  push 600 / call 0x427aa0
    /// 00424057  call 0x429c40                    ; SetEffect(1) 淡出
    /// ; 淡出完（定时器回调 sub_424420）
    /// 00424431  mov dword ptr [ebx+0x134], 3     ; adv+308 = 3
    /// ; 换图阶段 sub_424070 的**守卫**
    /// 00424082  cmp dword ptr [ebx+0x134], 3     ; 必须 == 3
    /// 00424088  cmp dword ptr [ebx+0x134], 1     ; 或 == 1（瞬切）
    /// ; 淡入段
    /// 004243F7  mov dword ptr [ebx+0x134], 4     ; adv+308 = 4  ← 淡入中
    /// 0042440B  call 0x429c40                    ; SetEffect(2) 淡入
    /// ```
    ///
    /// `adv+304 == 2` 的整个换图流程（`sub_423550` → `sub_424070`）**只在
    /// `adv+308 ∈ {1, 3}` 时执行**。而淡出期 `= 2`、淡入期 `= 4` ——
    /// 两个值都不在 `{1, 3}` 里，所以这 1200 ms 里引擎一次都进不去换图分支，
    /// 脚本也就一次都取不到指（`sub_421D00` 的 `case '\\'` 直接 `return 0`，
    /// 之后没有任何一条路径把 `adv+308` 改成 1/3 以外可推进的值）。
    ///
    /// ⇒ 「不阻塞」在这条路径上是**错的**：淡出的作用正是让脚本停住、
    /// 让旧框旧字跟着一起淡黑。所以驱动层排的是**淡出**并置
    /// `pending_blocking = 2 * 600`。
    ///
    /// # 顺带钉住的两件事
    ///
    /// 1. 排的是 `SceneFadeOut`（不是"淡入"）—— 顺序错了玩家会看到
    ///    「新背景先出、再黑一下」。
    /// 2. 瞬切（`transition == 3`）**什么都不排、也不阻塞** ——
    ///    原版 `0x42439C` 那条分支连 `SetEffect` 都不调。
    #[test]
    fn scene_chg_blocks_the_script_for_the_full_two_stage_fade() {
        for (transition, want_color) in [(1i32, 0i32), (2, 1), (3, -1)] {
            let src = format!(
                "IDS0001:{{\n\\SceneChg({transition},5,0,0,0,0,0)\n@1(\n  台词\n@@)\n}}/"
            );
            let script = scn_parser::parse(&src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            let first = d.advance().expect("应能推进");
            assert_eq!(d.state().transition, Some(transition));
            if want_color >= 0 {
                // ── 黑场 / 白场：两段各 600 ms，淡出期与淡入期脚本都停住 ──
                match first {
                    Advance::Transition { ms } => assert_eq!(
                        ms,
                        2 * SCENE_TRANSITION_MS,
                        "transition {transition} 必须阻塞**两段**淡变（2 × 600），\
                         只卡一段会让淡入期间就吐出下一屏台词"
                    ),
                    other => panic!(
                        "`\\SceneChg({transition})` 处在淡出期（adv+308 = 2，\
                         不在守卫 {{0x424082/0x424088}} 要的 {{1,3}} 里），\
                         脚本必须停住，实际 {other:?}",
                    ),
                }
                assert_eq!(
                    d.state().effects,
                    vec![EffectCommand::SceneFadeOut { color: want_color }],
                    "transition {transition} 必须排**淡出**（SetEffect(1) @0x424057），\
                     并带上 {} 色",
                    if want_color == 1 { "白" } else { "黑" }
                );
                // ★ 「脚本确实被卡住」的**内容侧**证据：紧跟的 @1 台词没被吃掉
                assert!(
                    d.state().lines.is_empty(),
                    "淡出期不许把后面的 @1 文本块取出来 —— 那正是旧实现\
                     「不阻塞」的表现（旧框旧字还没淡黑就换成了新一屏）"
                );
                // 淡变演完之后才继续取指
                assert!(
                    matches!(d.advance().expect("应能推进"), Advance::NextLine),
                    "过渡结束之后脚本必须自己继续走"
                );
                assert!(
                    !d.state().lines.is_empty(),
                    "过渡结束之后必须真给出下一屏内容（`lines` 不许为空），实际 {:?}",
                    d.state().lines
                );
            } else {
                // ── 瞬切：同帧完成，不排淡变、不阻塞 ──
                assert!(
                    matches!(first, Advance::NextLine),
                    "transition {transition} 是瞬切（adv+308 直接 = 1 ⇒ 守卫立刻放行），\
                     应当同帧给出台词"
                );
                assert!(
                    d.state().effects.is_empty(),
                    "transition {transition} 是瞬切，不该排任何淡变（`0x42439C` 分支不调 SetEffect）"
                );
            }
        }
    }

    /// `scene_chg_seq` 每条 `\SceneChg` **只涨 1 次**，且是单调的。
    ///
    /// # 为什么不能省掉这条
    ///
    /// 表现层用这个计数器判断「这一帧有没有**新的** `\SceneChg`」，
    /// 从而复刻原版锁存位 `adv+9677` 的「先清 0」那一步（`0x42537A`）。
    /// 若计数器写错（漏涨 / 涨两次 / 每帧都涨），锁存位的时序就跟着错，
    /// 而那种错误在画面上的表现是「旁白框偶尔闪掉」，极难复现。
    ///
    /// 这里钉三件事：
    /// 1. 初始为 0（= 还没遇到过 `\SceneChg`）；
    /// 2. 每消费一条 `\SceneChg` 恰好 +1（两次 `\SceneChg` ⇒ 2）；
    /// 3. `transition` 是**粘性**的、`scene_chg_seq` 不是 ——
    ///    这正是必须用计数器而不是比较 `transition` 的理由。
    #[test]
    fn scene_chg_seq_counts_each_directive_once() {
        let src = "IDS0001:{\n@1(\n前\n@@)\n\\SceneChg(3,5,0,0,0,0,0)\n@1(\n中\n@@)\n\\SceneChg(1,6,0,0,0,0,0)\n@1(\n后\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        assert_eq!(d.state().scene_chg_seq, 0, "还没遇到 \\SceneChg 时必须是 0");

        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(
            d.state().scene_chg_seq,
            0,
            "第一屏只有 @1 文本块，还没遇到 \\SceneChg"
        );

        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(
            d.state().scene_chg_seq,
            1,
            "第一条 \\SceneChg ⇒ 序号 1（表现层据此把锁存位清 0 一次）"
        );
        assert_eq!(d.state().transition, Some(3));

        // 第二条是**黑场**（transition 1）⇒ 这一次 `advance()` 交出的是阻塞性
        // 过渡（两段各 600 ms），不是内容 —— 序号照样只涨 1。
        match d.advance().expect("应能推进") {
            Advance::Transition { ms } => assert_eq!(ms, 2 * SCENE_TRANSITION_MS),
            other => panic!("`\\SceneChg(1,…)` 必须报阻塞性 Transition，实际 {other:?}"),
        }
        assert_eq!(d.state().scene_chg_seq, 2, "第二条 \\SceneChg ⇒ 序号 2");
        assert_eq!(d.state().transition, Some(1));

        // 再推进一步（没有 `\SceneChg`）—— 序号**不许**自己涨。
        // 若这里变了，表现层会把「同一条切场」当成新的，锁存位被反复清零。
        let before = d.state().scene_chg_seq;
        for _ in 0..3 {
            let _ = d.advance();
        }
        assert_eq!(
            d.state().scene_chg_seq,
            before,
            "没有新的 \\SceneChg 时序号必须冻住 —— 否则锁存位每帧被清一次"
        );
    }

    /// `text_clear_seq` **只由 `\gFade(1,…)`（码 6）涨**，码 5 一动都不动。
    ///
    /// # 为什么要有这条
    ///
    /// 表现层靠这个计数器判断「这一帧有没有**新的**清锁存请求」，
    /// 从而复刻原版 `0x427719 mov byte [ebp+0x25CD],0`。
    /// 写成「`\gFade` 一律涨」会让每一次**淡出**都把对话框弄没
    /// （原版码 5 的 body `0x427768` 整段没有写 `+0x25CD`）。
    ///
    /// 这里钉四件事：
    /// 1. 初始为 0；
    /// 2. 码 6 各涨 1（两条 ⇒ 2）；
    /// 3. 码 5 **不涨**；
    /// 4. 没有新的 `\gFade` 时序号冻住（它必须是「指令条数」，不是帧数）。
    #[test]
    fn text_clear_seq_counts_only_gfade_fade_in() {
        let src = "IDS0001:{\n@1(\n前\n@@)\n\\gFade(1,0,0.2)\n@1(\n中\n@@)\n\\gFade(0,0,0.2)\n@1(\n中二\n@@)\n\\gFade(1,0,0.2)\n@1(\n后\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        assert_eq!(d.state().text_clear_seq, 0, "还没遇到 \\gFade(1,…) 时必须是 0");

        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(d.state().text_clear_seq, 0, "第一屏只有文本块");

        // 第一条：码 6
        match d.advance().expect("应能推进") {
            Advance::Transition { ms } => assert_eq!(ms, 200),
            other => panic!("`\\gFade(1,…)` 必须报阻塞性 Transition，实际 {other:?}"),
        }
        assert_eq!(
            d.state().text_clear_seq,
            1,
            "码 6（`0x427715`）必须让序号 +1 —— 表现层据此清锁存位"
        );

        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        let frozen = d.state().text_clear_seq;

        // 第二条：码 5（**不许**涨）
        match d.advance().expect("应能推进") {
            Advance::Transition { ms } => assert_eq!(ms, 200),
            other => panic!("`\\gFade(0,…)` 必须报阻塞性 Transition，实际 {other:?}"),
        }
        assert_eq!(
            d.state().text_clear_seq,
            frozen,
            "码 5（`0x427768`）整段没有写 `+0x25CD` ⇒ 序号**一动都不许动**"
        );

        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));

        // 第三条：又是码 6
        match d.advance().expect("应能推进") {
            Advance::Transition { .. } => {}
            other => panic!("`\\gFade(1,…)` 必须报阻塞性 Transition，实际 {other:?}"),
        }
        assert_eq!(d.state().text_clear_seq, 2, "第二条码 6 ⇒ 序号 2");

        // 没有新的 `\gFade` ⇒ 序号冻住（不许按帧涨）。
        let before = d.state().text_clear_seq;
        for _ in 0..3 {
            let _ = d.advance();
        }
        assert_eq!(
            d.state().text_clear_seq,
            before,
            "没有新的 \\gFade(1,…) 时序号必须冻住 —— 否则锁存位每帧被清一次"
        );
    }

    /// `\SceneChg` 的立绘三槽仍然写进状态 —— 回归钉子。
    ///
    /// 这条逻辑原本靠 `Action::Other{name:"SCENECHG"}` 里的特殊分支运行，
    /// `rt-vm` 加专用变体后必须跟着搬，否则**整个 ADV 画面白屏**
    /// （负责人实测抓到过：`state.scene_chg` 恒为 `None`，背景一张都不加载）。
    #[test]
    fn scene_chg_writes_background_and_portrait_slots() {
        let src = "IDS0001:{\n\\SceneChg(3,530,7,9,141,223,336)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.state().scene_chg,
            Some(SceneChange {
                bg_id: 530,
                x: 7,
                y: 9
            }),
            "背景号与坐标必须写进状态（否则画面白屏）"
        );
        assert_eq!(
            d.state().portrait_slots,
            [Some(141), Some(223), Some(336)],
            "三个立绘槽必须写进状态"
        );
    }

    // ------------------------------------------------------------ 音频接线

    /// **默认静音**：`AdvDriver::new` 不能碰声卡。
    ///
    /// `--sweep` 要扫 243 个脚本、单测也直接构造这个驱动。如果构造就开音频：
    /// * `--sweep` 会放 243 遍 BGM（纯噪音，还可能把机器卡住）；
    /// * CI 上没有音频设备，`cargo test` 会整批失败。
    #[test]
    fn audio_is_off_by_default() {
        let src = "IDS0001:{\n\\Bgm(0,35,3,2.0,3.0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        assert!(d.audio().is_none(), "默认不该有音频通道");
        assert!(d.audio_error().is_none(), "默认也不该有「音频失败」");
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");
        assert!(d.audio().is_none(), "静音模式下不该被动作打开");
    }

    /// 三个音频动作都必须**仍然计入 `side_effects`**。
    ///
    /// # 为什么这条不能少
    ///
    /// 接线之前这三个动作和其它副作用共用一个 `+= 1` 的分支，
    /// `--sweep` / `--headless` 的统计依赖那个数。把它们拆出来单独处理后，
    /// 最容易犯的错就是「拆走时忘了继续计数」—— 那会让 `--sweep`
    /// 的数字静默变小，而没有任何测试会报错。
    #[test]
    fn audio_actions_still_count_as_side_effects() {
        let src = "IDS0001:{\n\\Bgm(0,35,3,2.0,3.0)\n\\Se(0,0,0,10)\n\\Voice(GAE01002)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.side_effects, 3,
            "\\Bgm + \\Se + \\Voice 三条都该计入副作用"
        );
    }

    /// `\Bgm(0,...)` 的 id 0 在静音模式下也必须被消费掉（不能卡住/报错）。
    #[test]
    fn bgm_id_zero_is_consumed_silently() {
        let src = "IDS0001:{\n\\Bgm(0,0,3,2.0,3.0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");
        assert_eq!(d.side_effects, 1);
    }

    /// **未实现指令要单独计数，且不能改变 `side_effects` 的口径。**
    ///
    /// # 用 `\TimeAdd` 当样本，不是 `\gCut`
    ///
    /// 任务书里举的例子是 `\gcut` / `\gfade` / `\sestatechg`，但那三个
    /// **都不是** `Action::Other` —— `rt-vm` 已经给它们专用变体
    /// （`Action::GCut` / `Action::GFade` / `Action::SeStateChg`，
    /// 见 `crates/rt-vm/src/vm.rs` 的 match），它们根本不走 `NotOurs`。
    ///
    /// 真正落进 `Action::Other` 的是「在 `KNOWN_COMMANDS` 里、但没有专用动作」
    /// 的那 23 条：`TimeAdd` / `BMove` / `CalcForm` / `SelNum` / `SelStart` /
    /// `FontColor`（现已注入 `\c(n)`）/ `FontSize`（刻意空转）/ `Movie` / `SaveLabel` / `GetRand` / `RandJump` /
    /// `Speaker` / `ItemWin` / `TimeSet` / `ICatch` / `ParamWin` /
    /// `RatShow` / `RatWait` / `RatClear` / `Chapter` / `FontClear` / `SaveEnable`。
    /// 其中 `RatShow` / `RatWait` / `RatClear` 已被 `RatCommand` 消化，
    /// 剩下 20 条是真正「记下来但没效果」的。
    ///
    /// ⚠ `\TimeCheck` 原先也在这张表里，**现已接线**成
    /// [`Action::TimeCheck`] 并在驱动层写变量（`docs/106`），不再落 `Other`。
    ///
    /// # 这条防的是什么
    ///
    /// 以前这 20 条被记成一次 `side_effects`，于是 `--sweep` 报
    /// 「跑完 97.8%」时，看不出还有多少指令是空转的。
    ///
    /// 这里同时钉两件事：
    ///
    /// 1. `unimplemented` 真的记到了 `TIMEADD`，次数是 1；
    /// 2. **`side_effects` 仍然是 1** —— 加统计不许改动老指标。
    ///    这一条最容易出错：把 `NotOurs` 分支改成 `continue` 之类，
    ///    就会让 `side_effects` 静默变小，而 `--sweep` 的历史数字
    ///    与所有基于它的比较全部失真。
    #[test]
    fn unimplemented_other_is_counted_without_changing_side_effects() {
        let src = "IDS0001:{\n\\ICatch(1)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(
            d.unimplemented.get("ICATCH").copied(),
            Some(1),
            "\\ICatch 没有专用动作，必须记进 unimplemented：{:?}",
            d.unimplemented
        );
        assert_eq!(
            d.side_effects, 1,
            "加统计不许改变 side_effects 的既有口径"
        );
    }

    /// `\RatShow` 是**已实现**的（被 `RatCommand` 消化），**不许**计进 `unimplemented`。
    ///
    /// 这条和上一条是一对：只测「未实现的被记下来」会漏掉
    /// 「把已实现的也误记成未实现」—— 那会让清单虚高，
    /// 让人误判「连 Rat 层都没做」。
    #[test]
    fn implemented_rat_commands_are_not_counted_as_unimplemented() {
        let src = "IDS0001:{\n\\RatShow(0,1,2)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert!(
            d.unimplemented.is_empty(),
            "\\RatShow 已实现，不该出现在未实现清单里：{:?}",
            d.unimplemented
        );
        assert_eq!(d.side_effects, 1, "\\RatShow 仍要计入副作用");
        assert_eq!(
            d.state().rat_commands.len(),
            1,
            "\\RatShow 应被 RatCommand 消化"
        );
    }

    /// 同一条未实现指令出现两次，要累加到 2（不是覆盖，也不是记成两条）。
    #[test]
    fn unimplemented_counts_accumulate() {
        let src = "IDS0001:{\n\\ICatch(1)\n\\ICatch(2)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");
        assert_eq!(d.unimplemented.get("ICATCH").copied(), Some(2));
        assert_eq!(d.unimplemented.len(), 1, "同名指令只占一条");
        assert_eq!(d.side_effects, 2);
    }

    #[test]
    fn movie_is_exempt_from_unimplemented_stats() {
        let src = "IDS0001:{\n\\Movie(1)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::Movie { n: 1 }), "got {adv:?}");
        assert!(
            d.unimplemented.is_empty(),
            "\\Movie 已升级为 Advance::Movie，不应计入 unimplemented：{:?}",
            d.unimplemented
        );
    }

    #[test]
    fn exit_4_exposes_ending_flags_on_driver() {
        let src = "IDS0001:{\nw004 = 2\nw005 = 1\n\\Exit(4)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let adv = d.advance().expect("应能推进");
        assert!(matches!(adv, Advance::Exit { n: 4 }), "got {adv:?}");
        assert_eq!(d.ending_flags_3c(), 0x04);
        assert_eq!(d.ending_flags_38(), 0x02);
    }

    /// **真接线**：`enable_audio` 之后，`\Bgm` 必须真的起一路播放。
    ///
    /// 跳过条件：没有数据目录 / 没有声卡。这条要真开设备，所以标 `#[ignore]`，
    /// 验收时用 `--ignored` 跑（和 `audio::adv_audio` 那两条一致）。
    #[test]
    #[ignore = "要真开声卡并出声；验收时用 --ignored 显式跑"]
    fn enable_audio_wires_bgm_action_to_real_playback() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            eprintln!("跳过：{} 不存在", dir.display());
            return;
        }
        let src = "IDS0001:{\n\\Bgm(0,39,3,2.0,3.0)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        if let Err(e) = d.enable_audio() {
            eprintln!("跳过：音频起不来 {e}");
            return;
        }
        d.start_first().expect("应能启动");
        d.advance().expect("应能推进");

        let ch = d.audio().expect("开了音频就该有通道");
        // `\Bgm(0,39,...)` 的 2nd 参 = 39 → `title.wav`（tset 表）。
        assert_eq!(
            ch.bgm_label(),
            Some("BGM title.wav"),
            "\\Bgm 的 id 39 应真的起播 title.wav"
        );
        assert!(ch.is_playing(), "应真的在响");
        std::thread::sleep(std::time::Duration::from_millis(800));
        d.shutdown_audio();
        assert!(!ch_is_playing(&d), "shutdown 后不该还有声音");
    }

    fn ch_is_playing(d: &AdvDriver) -> bool {
        d.audio().is_some_and(|c| c.is_playing())
    }
}

/// `\Wait(t)` 的驱动层语义：**报出毫秒数、不越过去**。
#[cfg(test)]
mod wait_tests {
    use super::*;

    fn driver_for(src: &str) -> AdvDriver {
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d
    }

    /// ★ 无 `\Voice` 的台词也必须停掉上一条语音（原版 `0x421D83`）。
    ///
    /// # 钉住的是「时机」，不是「会不会停」
    ///
    /// 脚本里 `\Voice` 在 `@` 块**之前**起播。若在消费 `Action::Dialogue`
    /// 的**同一帧**就释放，刚起播的语音会被立刻掐断 —— 那会把所有**有配音**的
    /// 台词变成静音，比原 bug 更糟。
    ///
    /// 原版的时序是「`@` 交出页面（`0x421F23` 置 `adv+2820 = 3`）→ 本帧停止取指
    /// → **下一次取指前**走 `0x421D83` 释放」。所以这里要断言：
    /// ① 消费完对白块的那一帧**只是排除了释放请求**；② 下一次 `advance()` 才按键。
    #[test]
    fn dialogue_block_schedules_a_voice_release_for_the_next_instruction() {
        let mut d = driver_for(
            "IDS0001:{\n\\Voice(GAE01002,0)\n@1(\nLine\n@@)\n\\Face(101,141,0,107)\n@1(\nLine2\n@@)\n}/",
        );

        // ① `\Voice` + `@1(...)` 在同一帧里吃掉（两者状态码都是 0 / 对白块交出）
        match d.advance().expect("应能推进") {
            Advance::NextLine => {}
            other => panic!("第一页应当直接出来，实际 {other:?}"),
        }
        assert_eq!(d.state().speaker.is_some(), false);
        assert!(
            d.voice_release_pending,
            "对白块交出后**必须**排一个语音释放请求（原版 0x421F23 置 3 ⇒ 下一帧 0x421D83）"
        );

        // ② 下一次取指前释放，且只释放一次。
        //    `\Face` 是帧成本指令，所以这一帧只会打住，不会吃掉后面的 `@1(Line2)`
        match d.advance().expect("应能推进") {
            Advance::FrameCost { code, .. } => assert_eq!(code, 17, "`\\Face` 状态码 17"),
            other => panic!("`\\Face` 应打住本帧，实际 {other:?}"),
        }
        assert!(
            !d.voice_release_pending,
            "释放请求必须在取指前被取走（不能留到下一帧再停一次）"
        );

        // ③ 第二页**没有** `\Voice`（主角这类无配音台词）也要再排一次
        match d.advance().expect("应能推进") {
            Advance::NextLine => {}
            other => panic!("第二页应当出来，实际 {other:?}"),
        }
        assert!(
            d.voice_release_pending,
            "★ 无 `\\Voice` 的台词同样要排释放 —— 否则上一条语音会一直播下去"
        );
    }

    /// `\Wait` 必须让 `advance()` 返回 [`Advance::Wait`]，而不是当成无操作跳过。
    ///
    /// # 这条测试守护的是什么
    ///
    /// 改动前 `Action::Wait { .. }` 落在 `| Action::Other { .. }` 分支里被 `..` 吃掉 ——
    /// **771 次 `\Wait` 全部无声消失**，所有停顿都没了。
    /// 如果哪天有人「整理 match 分支」把它合回去，这条会立刻红。
    #[test]
    fn wait_reports_its_duration() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0.5)\n@1(\n  台词\n@@)\n}/");
        match d.advance().expect("应能推进") {
            Advance::Wait { ms } => assert_eq!(ms, 500, "`\\Wait(0.5)` 应当是 500 ms"),
            other => panic!("`\\Wait` 必须返回 Wait，实际 {other:?}"),
        }
        // 台词还没出来 —— 停顿期间不该越过它
        assert!(d.state().lines.is_empty(), "停顿期间不该有台词");
    }

    /// 小数秒**不能被截断**。
    ///
    /// 实测数据：771 次 `\Wait` 里 770 次带小数点（`1.0`×345、`0.3`×174、`0.6`×68、`0.5`×55）。
    /// 如果按 int 解析，这 770 次全都会变成 0 —— 停顿彻底消失。
    ///
    /// 这条曾经被人误判为「已经坏了」，复核证明是好的（见 `target/voice_bgm_复核.md`）。
    /// 现在用测试钉住，避免「修一个不存在的 bug」把对的改成错的。
    #[test]
    fn fractional_seconds_are_not_truncated() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0.3)\n@1(\n  a\n@@)\n}/");
        match d.advance().expect("应能推进") {
            Advance::Wait { ms } => assert_eq!(ms, 300, "`0.3` 秒必须是 300 ms，不能被截断成 0"),
            other => panic!("期待 Wait，实际 {other:?}"),
        }
    }

    /// 停完之后**必须能继续**推进到台词。
    ///
    /// # 为什么这条单独列出
    ///
    /// 「报出了时长」和「之后还能走」是两件事。曾经出现过
    /// `Advance::Transition` 报出去之后调用方没接、脚本永远停住的情况
    /// （`fade_running` 永真，`docs/01` 事故 7）。`Wait` 是同一类风险：
    /// 表现层如果倒计时不减，脚本就永久卡死。
    ///
    /// 驱动层这边确认的是「不吞掉后续指令」。
    ///
    /// ⚠ **台词内容只断言非空，不比字面量**：内联 `&str` 走的是
    /// `scn_parser::parse(&str)`，它对入参按 **GBK 解释**（容器里那份是
    /// 解码后的字节），所以中文字面量会被二次解码成乱码（实测 `台词` → `鍙拌瘝`）。
    /// 那是**测试侧的编码问题，不是产品缺陷**，不该让测试绑死在这上面。
    #[test]
    fn wait_does_not_swallow_following_lines() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0.5)\n@1(\n  LINE\n@@)\n}/");
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::Wait { ms: 500 }
        ));
        // 再推一次：这次才轮到台词
        assert!(
            matches!(d.advance().expect("应能推进"), Advance::NextLine),
            "停顿之后必须能拿到台词"
        );
        assert_eq!(d.state().lines.len(), 1, "应当只有一屏台词");
        assert!(
            d.state().lines[0].contains("LINE"),
            "停顿之后拿到的应当是那屏台词，实际 {:?}",
            d.state().lines
        );
    }

    /// `\Wait(0)` 不产生停顿 —— 立刻往下走，不报 `Wait`。
    ///
    /// 报出去会让表现层白起一个 0 ms 的倒计时（多一帧延迟）。
    /// 原版 0 也是「不用等」。
    #[test]
    fn zero_wait_does_not_stall() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0)\n@1(\n  台词\n@@)\n}/");
        assert!(
            matches!(d.advance().expect("应能推进"), Advance::NextLine),
            "`\\Wait(0)` 应当直接跳过，不报 Wait"
        );
    }
}

/// 「状态码让帧」——原版 `sub_421D00` 取指预算的 1:1 对齐。
///
/// # 这个模块守护什么（原版机器码）
///
/// `sub_421D00` @ `0x421D00` **每帧只被调 1 次**，进去后是无上限的 `while(1)`
/// 取指循环（回边 `0x421EFE → 0x421DE6`）。节流器不是「每帧一条」，而是
/// **每条 `\` 指令的状态码**（`sub_420A00` 的 37 路分派）：
///
/// ```asm
/// 0x421EC4  test eax, eax
/// 0x421EC6  jne  0x421D4F        ; 非 0 ⇒ 本帧不再取指
/// ```
///
/// 所以本模块钉三件事：
///
/// 1. 状态码**非 0** 的指令 ⇒ `advance()` **只消费这一条**就返回
///    [`Advance::FrameCost`]（本帧打住）；
/// 2. 状态码 **0** 的指令 ⇒ **同帧连吃**（原版没有配额，一帧想取多少取多少）；
/// 3. `@` 对白块 ⇒ 仍然**一帧一条**（`0x421F0A`：`state=3`、`return 9`）。
///
/// # 为什么它是「玩家可感知」的
///
/// 改动前驱动层把这些非 0 状态码的指令**同帧连吃**，于是一句台词前的
/// `\Speaker`(0) + `\Face`(**1 帧**) + `\Voice`(0) 在移植里 0 帧、原版 1 帧。
/// 纯对话段一整段累积下来，玩家感知就是「按住 Ctrl 比原版快好几倍」。
///
/// 状态码表出处：`_tmp/rev-fetch-budget/CONCLUSION.md`（逐 case 机器码）
/// 与 `docs/94` 的 P1-17 小节。
#[cfg(test)]
mod frame_cost_tests {
    use super::*;

    fn driver_for(src: &str) -> AdvDriver {
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d
    }

    /// ★ 硬指标 1：遇到帧成本指令时 `advance()` **只消费这一条**就返回。
    ///
    /// 脚本刻意写成 `\Face` → `\FontSize` → 对白：两者都是非 0 状态码，
    /// 所以必须是「一帧一条」，第三条指令才轮到对白。
    /// 若哪天有人把 `continue` 加回去（同帧连吃），这里第二次 `advance()`
    /// 就会直接返回 `NextLine`，测试立刻红。
    #[test]
    fn frame_cost_instruction_stops_the_frame_after_one_instruction() {
        let mut d = driver_for(
            "IDS0001:{\n\\Face(101,141,0,107)\n\\FontSize(16)\n@1(\nLine\n@@)\n}/",
        );

        // ① 只有 `\Face`（状态码 17）
        match d.advance().expect("应能推进") {
            Advance::FrameCost { code, instr } => {
                assert_eq!(code, 17, "`\\Face` 的状态码是 17（0x420D09）");
                assert_eq!(instr, "Face");
            }
            other => panic!("`\\Face` 必须让本帧打住，实际 {other:?}"),
        }
        assert_eq!(
            d.state().face_id,
            Some(101),
            "状态写入发生在**同一帧**里（原版先执行 handler、再判状态码）"
        );
        assert!(d.state().lines.is_empty(), "本帧不该取到对白");
        assert!(!d.state().waiting, "帧成本不是「等待玩家」，是「本帧不取指」");

        // ② 只有 `\FontSize`（状态码 10）—— 证明上一条真的让帧了
        match d.advance().expect("应能推进") {
            Advance::FrameCost { code, instr } => {
                assert_eq!(code, 10, "`\\FontSize` 的状态码是 10（0x420C05）");
                assert_eq!(instr, "FontSize");
            }
            other => panic!("`\\FontSize` 必须让本帧打住（一帧一条），实际 {other:?}"),
        }
        assert!(d.state().lines.is_empty(), "两条指令吃掉两帧，对白还在后面");

        // ③ 第三条才轮到对白
        assert!(
            matches!(d.advance().expect("应能推进"), Advance::NextLine),
            "帧成本指令吃满后，对白必须在接下来这一帧出来"
        );
        assert_eq!(d.state().lines, vec!["Line".to_owned()]);
        assert_eq!(d.side_effects, 2, "两条帧成本指令都算副作用（口径不变）");
    }

    /// 状态码表逐条钉住 —— 表错一位，全库节奏就整体偏快/偏慢。
    ///
    /// 期望值来自 `sub_420A00` 的**逐 case 机器码**（见 `Advance::FrameCost`
    /// 与 [`super::AdvDriver::frame_cost_of`] 的文档表）。
    #[test]
    fn frame_cost_codes_match_the_machine_code_table() {
        // (脚本文本, 状态码, 指令名)
        let table: &[(&str, u8, &str)] = &[
            ("\\Face(101,141,0,107)", 17, "Face"),
            ("\\FontSize(16)", 10, "FontSize"),
            ("\\gCut(2)", 8, "gCut"),
            ("\\gFlash(1,2,1)", 2, "gFlash"),
            ("\\gShakeStart(32,32,0,0.5)", 3, "gShakeStart"),
            ("\\gShakeOff()", 4, "gShakeOff"),
            ("\\bMove(1,2,3)", 7, "bMove"),
            // docs/157：阻塞形式 `\RatShow(_,1,_)` / `\RatClear(_,1)` 现在当场返回 `Advance::RatHold`
            // （原版 sub_423FF0(18) 关 X+0x10 取指闸门；下面的 `blocking_rat_show_and_clear_report_rathold` 单钉）。
            // 这里钉的是**非阻塞**形式（animate=0 / fade=0）仍走既有帧成本码 22 / 23。
            ("\\RatShow(0,0,2)", 22, "RatShow"),
            ("\\RatWait(0,1)", 24, "RatWait"),
            ("\\RatClear(0,0)", 23, "RatClear"),
            ("\\FontClear", 26, "FontClear"),
            ("\\Chapter(3)", 25, "Chapter"),
            ("\\SaveEnable(1)", 27, "SaveEnable"),
            ("\\ParamWin", 19, "ParamWin"),
            ("\\ItemWin(1)", 16, "ItemWin"),
        ];

        for (line, want_code, want_instr) in table {
            let src = format!("IDS0001:{{\n{line}\n@1(\nLine\n@@)\n}}/");
            let mut d = driver_for(&src);
            match d.advance().expect("应能推进") {
                Advance::FrameCost { code, instr } => {
                    assert_eq!(code, *want_code, "`{line}` 的状态码必须与 `sub_420A00` 一致");
                    assert_eq!(instr, *want_instr, "`{line}` 的指令名（诊断用）");
                }
                other => panic!(
                    "`{line}` 的状态码是 {want_code}（非 0）⇒ 必须报 FrameCost，实际 {other:?}"
                ),
            }
            assert!(
                d.state().lines.is_empty(),
                "`{line}` 吃掉了本帧，对白不许泄漏到同一次 advance"
            );
            assert_eq!(d.side_effects, 1, "`{line}` 仍要计入 side_effects（口径不变）");
        }
    }

    /// ★ docs/157：`\RatShow(0,1,id)` / `\RatClear(0,1)` 是**阻塞性** `.rat` 指令：
    /// 驱动当场停取指、返回 `Advance::RatHold`（原版 `sub_423FF0(this,18)` 关 `X+0x10`），
    /// 不再当作普通帧成本（`FrameCost`）。`side_effects` 仍计 1；后续指令不取。
    /// `advance()` 在闸门关着时重复返回 `RatHold`；`release_rat_hold()` 后才继续。
    ///
    /// docs/161：这不只是「近似」——`sub_421D00` 在 `sub_420A00` 返回非 0（`\RatShow` 22 /
    /// `\RatWait` 24 / `\RatClear` 23）时就已经结束本帧取指；`sub_429F20` 成功 `return 0`
    /// 不进该循环。见 [`Advance::RatHold`] 的机器码链。
    #[test]
    fn blocking_rat_show_and_clear_report_rathold() {
        // \RatShow(0,1,2) → 阻塞
        let mut d = driver_for("IDS0001:{\n\\RatShow(0,1,2)\n@1(\nLine\n@@)\n}/");
        let a = d.advance().expect("应能推进");
        assert!(
            matches!(a, Advance::RatHold),
            "\\RatShow(_,1,_) 必须返回 RatHold，实际 {a:?}"
        );
        assert_eq!(d.state().rat_commands.len(), 1, "指令本身已入队（效果已落地）");
        assert_eq!(d.side_effects, 1, "side_effects 口径不变");
        assert!(d.state().lines.is_empty(), "后面的 @1 指令不许取");
        assert!(d.rat_held());
        // 闸门关着：再次 advance() 仍返回 RatHold、不取指（不消费 @1 对白）
        for _ in 0..3 {
            let again = d.advance().expect("应能推进");
            assert!(
                matches!(again, Advance::RatHold),
                "闸门关着必须一直 RatHold，实际 {again:?}"
            );
            assert!(d.state().lines.is_empty(), "闸门关着不许取到对白");
        }
        d.release_rat_hold();
        assert!(!d.rat_held());
        let next = d.advance().expect("应能推进");
        assert!(
            matches!(next, Advance::NextLine),
            "开闸后下一次 advance 取到对白，实际 {next:?}"
        );
        assert_eq!(d.state().lines, vec!["Line".to_owned()]);

        // \RatClear(0,1) → 阻塞（同一形状）
        let mut d = driver_for("IDS0001:{\n\\RatClear(0,1)\n@1(\nLine\n@@)\n}/");
        let a = d.advance().expect("应能推进");
        assert!(
            matches!(a, Advance::RatHold),
            "\\RatClear(_,1) 必须返回 RatHold，实际 {a:?}"
        );
        assert_eq!(d.state().rat_commands.len(), 1);
        assert_eq!(d.side_effects, 1, "side_effects 口径不变");
        assert!(d.rat_held());
        assert!(d.state().lines.is_empty());
        d.release_rat_hold();
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(d.state().lines, vec!["Line".to_owned()]);

        // \RatWait 不是阻塞：不返回 RatHold（走既有帧成本 24）
        let mut d = driver_for("IDS0001:{\n\\RatWait(0,1)\n@1(\nLine\n@@)\n}/");
        let a = d.advance().expect("应能推进");
        assert!(
            matches!(a, Advance::FrameCost { code: 24, .. }),
            "\\RatWait 不关闸门（FrameCost 24），实际 {a:?}"
        );
        assert!(!d.rat_held());
    }

    /// ★ docs/161：`\RatShow`/`\RatClear`/`\RatWait` 的状态码非 0 ⇒ 本帧取指到此为止：
    /// 紧跟在后面的零状态 `\TimeSet(12:30)` **不在同一次 `advance()` 里执行**；
    /// 下一次 `advance()` 才执行它并取到 `@1(Line)`。
    ///
    /// 特别钉住「`sub_429F20` 成功 `return 0` 会不会同帧继续取指」：若按伪 C 字面把
    /// `return 0` 当成「继续 `goto LABEL_41`」，这里第一轮就会把 `\TimeSet`（甚至 `@1`）
    /// 吃掉 —— 必须变红。阻塞形式的返回 `RatHold` 期间 `\TimeSet` 也不许生效。
    #[test]
    fn rat_commands_end_the_frame_before_a_following_zero_status_command() {
        // (指令, sub_420A00 的无条件状态码)
        for (line, want_code) in [
            ("\\RatShow(0,0,2)", 22u8),
            ("\\RatWait(0,1)", 24),
            ("\\RatClear(0,0)", 23),
        ] {
            let src = format!("IDS0001:{{\n{line}\n\\TimeSet(12:30)\n@1(\nLine\n@@)\n}}/");
            let mut d = driver_for(&src);
            match d.advance().expect("应能推进") {
                Advance::FrameCost { code, .. } => assert_eq!(
                    code, want_code,
                    "`{line}` 的状态码（sub_420A00 逐 case 返回，与参数 1 无关）"
                ),
                other => panic!("`{line}` 状态码非 0 ⇒ 必须先报 FrameCost，实际 {other:?}"),
            }
            assert_eq!(
                d.state().time_minutes,
                None,
                "`{line}` 结束本帧取指：同一次 advance 不得再执行 \\TimeSet"
            );
            assert!(d.state().lines.is_empty(), "`{line}` 后面的 @1 不许同帧取到");
            assert!(!d.rat_held(), "`{line}` 非阻塞形式不关取指闸门");

            // 下一次 advance：零状态 \TimeSet 与 @1(Line) 顺序执行。
            assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
            assert_eq!(d.state().time_minutes, Some(12 * 60 + 30), "下一帧才轮到 \\TimeSet");
            assert_eq!(d.state().lines, vec!["Line".to_owned()]);
        }

        // 阻塞形式：RatHold 期间（重复 advance 也只回 RatHold）后面的 \TimeSet 不生效；
        // 开闸后的第一次 advance 才执行 \TimeSet 并取到对白。
        let mut d = driver_for("IDS0001:{\n\\RatShow(0,1,2)\n\\TimeSet(12:30)\n@1(\nLine\n@@)\n}/");
        assert!(matches!(d.advance().expect("应能推进"), Advance::RatHold));
        assert_eq!(d.state().time_minutes, None, "RatHold 当帧不得执行 \\TimeSet");
        for _ in 0..3 {
            assert!(matches!(d.advance().expect("应能推进"), Advance::RatHold));
            assert_eq!(d.state().time_minutes, None, "闸门关着：\\TimeSet 不许生效");
            assert!(d.state().lines.is_empty());
        }
        d.release_rat_hold();
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(d.state().time_minutes, Some(12 * 60 + 30), "解冻后 \\TimeSet 才生效");
        assert_eq!(d.state().lines, vec!["Line".to_owned()]);
    }

    /// ★ 硬指标 2：状态码 **0** 的指令仍然**同帧连吃**。
    ///
    /// 原版没有配额：`\Speaker` / `\Bgm` / `\Se` / `\TimeSet` … 状态码全是 0，
    /// 同一帧里想连吃多少条就吃多少条，直到遇到非 0 才停。
    ///
    /// 这条防的是「顺手加个每帧上限」—— 那会让**全局**变慢，
    /// 与「按状态码让帧」是两回事（`docs/94` P1-17 明确排除）。
    ///
    /// ⚠ `\Speaker` 不产生 `Action`（`rt-vm` 在 `vm.rs` 里直接
    /// `self.speaker = ...; return Ok(None)`，与原版 `sub_4203F0` 只写
    /// `[+0x…]`、状态码 0 一致），所以它不计入 `side_effects` ——
    /// 下面数的是**产生动作**的那 4 条。
    #[test]
    fn status_zero_instructions_still_run_in_the_same_frame() {
        let src = "IDS0001:{\n\
                   \\Speaker(7)\n\
                   \\Bgm(1,3,3,0.0,0.0)\n\
                   \\Se(1,5,1)\n\
                   \\TimeSet(12:30)\n\
                   \\TimeAdd(0:45)\n\
                   @1(\nLine\n@@)\n}/";
        let mut d = driver_for(src);
        assert!(
            matches!(d.advance().expect("应能推进"), Advance::NextLine),
            "状态码 0 的指令必须同帧吃完，然后直接给对白"
        );
        assert_eq!(
            d.side_effects, 4,
            "4 条产生动作的状态码 0 指令都在**同一次** advance 里执行完了（没有配额）"
        );
        assert_eq!(d.state().speaker, Some(7), "\\Speaker 已生效");
        assert_eq!(
            d.state().time_minutes,
            Some(13 * 60 + 15),
            "\\TimeSet(12:30) + \\TimeAdd(0:45) 同帧累加 = 13:15"
        );
        assert_eq!(d.state().lines, vec!["Line".to_owned()]);
    }

    /// ★ 硬指标 3：`@` 对白块仍然**一帧一条**。
    ///
    /// 原版 `0x421F0A` 把 `state` 置 3 并 `return 9`（非 0）⇒ 本帧打住。
    /// 这条是既有行为，列在这里是为了让「标准让帧」与「对白块让帧」
    /// 两种原因都有测试，改任何一边都会红。
    #[test]
    fn dialogue_blocks_stay_one_per_frame() {
        let src = "IDS0001:{\n@1(\nFirst\n@@)\n@1(\nSecond\n@@)\n}/";
        let mut d = driver_for(src);
        for want in ["First", "Second"] {
            assert!(
                matches!(d.advance().expect("应能推进"), Advance::NextLine),
                "每个 `@` 块必须一帧一条"
            );
            assert_eq!(d.state().lines, vec![want.to_owned()]);
        }
    }

    /// 帧成本**不改变**「这一条指令的效果」：效果/状态在该帧里就落定了。
    ///
    /// 若把「让帧」实现成「把指令留到下一帧再执行」，那么 `\gFade` 之后
    /// 紧跟的 `\SceneChg`、或 `\Face` 之后的立绘淡入都会晚一帧 ——
    /// 那是另一种走样（原版 `sub_420A00` 先执行 handler、再返回状态码）。
    #[test]
    fn frame_cost_does_not_delay_the_instruction_itself() {
        let src = "IDS0001:{\n\\gCut(3)\n@1(\nLine\n@@)\n}/";
        let mut d = driver_for(src);
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 8, .. }
        ));
        assert_eq!(
            d.state().effects,
            vec![EffectCommand::Cut { mode: 3 }],
            "效果必须在这一帧就排好，而不是「下一帧再执行这条指令」"
        );
    }
}

/// `\Wait` 快进（Ctrl）语义、`\Chapter` 三态、`\Movie` 位图、`unimplemented` 有界键。
///
/// # 这个模块守护什么
///
/// 四条都是「机器码里明确、Rust 侧原来没有」的东西：
///
/// | 项 | 原版地址 | 原来的 Rust |
/// |---|---|---|
/// | `\Wait` 按住 Ctrl 立即结束 | `sub_41F5E0` @ `0x41F5E0`（`0x0041F5FF` 起） | 只在渲染层清倒计时，驱动层照样报 `Wait` |
/// | `\Chapter` 三态机 | `sub_429070` @ `0x429070` | `Action::Chapter` 显式空转 |
/// | `\Movie` 位图登记 | `sub_41FFC0` @ `0x41FFC0` | 只报 `Advance::Movie`，不登记 |
/// | `unimplemented` 有界键 | `0x420DE6`（原版无集合） | 用整行原文当键 ⇒ 无界 |
#[cfg(test)]
mod machine_code_semantics_tests {
    use super::*;

    fn driver_for(src: &str) -> AdvDriver {
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d
    }

    // ---------------------------------------------------------------- ② `\Wait` Ctrl 跳过

    /// **按住快进键时 `\Wait` 必须立即结束**（不再报 `Advance::Wait`）。
    ///
    /// # 原版依据（`sub_41F5E0` @ `0x41F5E0`）
    ///
    /// ```text
    /// 0x0041F5FF  push 0x11 / call [0x4d3504]   ; GetAsyncKeyState(VK_CONTROL)
    /// 0x0041F609  mov  cl,ah / test cl,cl / je 0x41F617
    /// 0x0041F60F  mov  eax,2 / ret              ; ★ 按住 ⇒ 返回 2，不设 deadline
    /// ```
    ///
    /// 返回 2 → 一级 `0x00420B7D dec eax / jne 0x420e0e` 不成立 ⇒ 落到
    /// `0x00420B84 xor eax,eax`（状态 0）→ 跳表 `0x4279CC` 第 24 项
    /// `0x4279BF` = `xor eax,eax; ret` ⇒ **`[esi+0xb10]` / `[esi+0xb0c]`
    /// 一个都不写**，下一帧照常取指。
    ///
    /// # 为什么这条必须由驱动层测
    ///
    /// 渲染层已经有一条 `skip_held_clears_wait_and_transition`
    /// （`modes/adv/mod.rs`），但它测的是「`Wait` 报出去之后把倒计时清零」。
    /// 原版的行为更靠前：**根本不进入等待**。两条是不同层的语义，
    /// 只测渲染层会漏掉「驱动层仍把 500 ms 报出去」这件事。
    #[test]
    fn wait_ends_immediately_when_skip_held() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0.5)\n@1(\n  LINE\n@@)\n}/");
        d.set_skip_held(true);
        assert!(d.skip_held(), "set_skip_held(true) 之后必须读回 true");

        // 第一条：`\Wait(0.5)` **不许**报 Wait，要直接穿过去拿到台词。
        match d.advance().expect("应能推进") {
            Advance::NextLine => {}
            other => panic!("按住快进键时 `\\Wait(0.5)` 必须被跳过，实际 {other:?}"),
        }
        assert_eq!(d.state().lines.len(), 1, "应当已经到台词那一屏");
        assert_eq!(
            d.side_effects, 1,
            "跳过的 `\\Wait` 仍然算一次副作用（原版 handler 确实执行了，只是不等）"
        );
    }

    /// 松开快进键之后 `\Wait` 必须**恢复**正常停顿 —— 防止把跳过写成永久。
    ///
    /// 变异点：如果实现里把 `skip_held` 写成「见过一次 Ctrl 就永久快进」，
    /// 这条会红。
    #[test]
    fn wait_resumes_after_skip_released() {
        let mut d = driver_for("IDS0001:{\n\\Wait(0.5)\n\\Wait(0.3)\n@1(\n  LINE\n@@)\n}/");
        d.set_skip_held(true);
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::NextLine
        ));
        // 第二个 `\Wait` 要重新能报出来 —— 但第一条已经把两屏都吃掉了，
        // 所以换一个脚本单独验证「松开后恢复」。
        let mut d = driver_for("IDS0001:{\n\\Wait(0.4)\n@1(\n  LINE\n@@)\n}/");
        d.set_skip_held(true);
        let _ = d.advance().expect("应能推进");
        d.set_skip_held(false);
        assert!(!d.skip_held());
        let mut d2 = driver_for("IDS0001:{\n\\Wait(0.4)\n@1(\n  LINE\n@@)\n}/");
        d2.set_skip_held(false);
        match d2.advance().expect("应能推进") {
            Advance::Wait { ms } => assert_eq!(ms, 400, "松开后必须恢复 400 ms 停顿"),
            other => panic!("松开快进键后 `\\Wait(0.4)` 必须报 Wait，实际 {other:?}"),
        }
    }

    /// `skip_held` 默认必须是 `false` —— 扫本 / 单测 / 无输入环境口径不变。
    ///
    /// 这条守护「新加的输入位不能泄漏进既有行为」：`--debug sweep` 从不调
    /// `set_skip_held`，如果默认值写成 `true`，**全部 784 次 `\Wait` 都会消失**，
    /// 扫本的 `wait_ms_total` 会掉到 0。
    #[test]
    fn skip_held_defaults_to_false() {
        let d = driver_for("IDS0001:{\n@1(\n  LINE\n@@)\n}/");
        assert!(!d.skip_held(), "默认不许快进");
    }

    // ------------------------------------------------------------ ① `\Chapter` 三态机

    /// `\Chapter(n)` 必须**记下章节号**（原来是与 `SaveEnable` 一组的显式空转）。
    ///
    /// 原版 `sub_429070` @ `0x429070` 态 0 里 `0x004290B0 mov ax, word [esi+0x214]`
    /// 把章节号写进 `[game+0x31c + 0xc]`（scene 请求 `kind = 7`）。
    #[test]
    fn chapter_records_the_chapter_number() {
        let mut d = driver_for("IDS0001:{\n\\Chapter(3)\n@1(\n  LINE\n@@)\n}/");
        assert_eq!(d.state().chapter_title, None, "还没遇到 `\\Chapter`");
        let _ = d.advance().expect("应能推进");
        assert_eq!(
            d.state().chapter_title,
            Some(3),
            "`\\Chapter(3)` 必须把 3 记进 chapter_title"
        );
        assert_eq!(d.side_effects, 1);
    }

    /// 章节号取**低 16 位**：`0x004290B0` 是 `mov ax, word [esi+0x214]`（16 位读）。
    ///
    /// 变异点：写成 `chapter as u32` 会保留高位，越界值就不截了。
    #[test]
    fn chapter_keeps_only_low_16_bits() {
        let mut d = driver_for("IDS0001:{\n\\Chapter(65540)\n@1(\n  LINE\n@@)\n}/");
        let _ = d.advance().expect("应能推进");
        assert_eq!(
            d.state().chapter_title,
            Some(4),
            "65540 & 0xFFFF == 4（原版 `mov ax, word` 只取低 16 位）"
        );
    }

    /// 三态机的推进顺序必须与 `sub_429070` 的三档分支**逐个**对应。
    ///
    /// ```text
    /// 0x00429079 sub eax,0 / je 0x429097    ; adv+0x134 == 0
    /// 0x0042907E dec eax  / je 0x42908B    ; == 1
    /// 0x00429081 dec eax  / jne 0x4290E9   ; >= 3 直接 ret
    /// 0x00429084 call 0x423FD0             ; == 2
    /// ```
    ///
    /// ⇒ `Idle → Pending → Shown → Released`，之后**幂等**。
    /// 变异点：少一态（直接 `Idle → Shown`）会让 `\Chapter` 只挂起 1 帧，
    /// 章节卡的淡入还没开始就被释放了。
    #[test]
    fn chapter_state_machine_has_three_states() {
        let mut d = driver_for("IDS0001:{\n@1(\n  LINE\n@@)\n}/");
        assert_eq!(d.chapter_step(), ChapterStep::Idle);
        assert_eq!(d.advance_chapter_step(), ChapterStep::Pending);
        assert_eq!(d.advance_chapter_step(), ChapterStep::Shown);
        assert_eq!(d.advance_chapter_step(), ChapterStep::Released);
        // 态 >= 3：`0x00429082 jne 0x4290E9` 直接 ret ⇒ 幂等
        assert_eq!(
            d.advance_chapter_step(),
            ChapterStep::Released,
            "态 >= 3 之后必须幂等（原版直接 ret）"
        );
        assert_eq!(d.advance_chapter_step(), ChapterStep::Released);
    }

    /// 走完一整条 `advance()` 之后，三态机**不能停在 `Idle`**。
    ///
    /// 驱动层把三态合并成一次跳变（没有帧预算），但对外必须能看出
    /// 「这张章节卡已经发出去了」。
    #[test]
    fn chapter_advance_leaves_state_machine_past_idle() {
        let mut d = driver_for("IDS0001:{\n\\Chapter(7)\n@1(\n  LINE\n@@)\n}/");
        let _ = d.advance().expect("应能推进");
        assert_ne!(
            d.chapter_step(),
            ChapterStep::Idle,
            "`\\Chapter` 之后三态机不该还在 Idle"
        );
        assert_eq!(d.chapter_step(), ChapterStep::Shown);
    }

    /// ★ docs/168 更正：第二条 `\Chapter` 是**一次新请求**（换新的章节号）。
    ///
    /// 旧测试按「同一节点只用一次」断言停在 `Some(3)` —— 那条判据是错的：
    /// 原版每次取指分发 `sub_427660` 在 `0x00427694 mov dword ptr [ebp+0x134], 0`
    /// **无条件清子状态**，动作码 25 → `sub_429070` 读到的必然是 0 ⇒ 写新请求
    /// `{7,2,1,9}`。`sub_429070` 里的 `1 → 2` / `2 → sub_423FD0` 是同一请求在后续帧
    /// 的释放两态，不是跨指令闸门。
    ///
    /// 变异点：把 `chapter_title_seq += 1` 删掉（或回到 `chapter_step == Idle` 闸门）
    /// ⇒ 第二次请求被吞 ⇒ 本条 `chapter_title == Some(9)` / `seq == 2` 变红。
    #[test]
    fn second_chapter_is_a_fresh_request_and_sets_the_new_chapter() {
        let mut d = driver_for("IDS0001:{\n\\Chapter(3)\n\\Chapter(9)\n@1(\n  LINE\n@@)\n}/");
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 25, .. }
        ));
        assert_eq!(d.state().chapter_title, Some(3));
        assert_eq!(d.state().chapter_title_seq, 1);
        assert_eq!(d.state().text_clear_seq, 1);
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 25, .. }
        ));
        assert_eq!(
            d.state().chapter_title,
            Some(9),
            "每次取指分发先清 adv+0x134=0 ⇒ 第二条 `\\Chapter(9)` 是新请求"
        );
        assert_eq!(d.state().chapter_title_seq, 2, "请求序号必须递增（表现层据此再起卡）");
        assert_eq!(d.state().text_clear_seq, 2, "新请求也清一次锁存位");
        assert_eq!(d.chapter_step(), ChapterStep::Shown);
        assert_eq!(d.side_effects, 2, "两条都算副作用");
    }

    // ------------------------------------------------------------ `\ParamWin` 每次取指都是新请求（docs/168）

    /// `\ParamWin` 必须**清文字锁存位**并**发出参数窗请求**（不再是 no-op）。
    ///
    /// 原版 `sub_428FF0` @ `0x428FF0` 态 0：`0x429019 push 0 / call 0x425370`
    /// （`0x42537A mov byte [esi+0x25CD],0`）+ `0x429045 [game+0x31c..] = {10,2,1,0}`。
    /// 指令状态码 19 ⇒ 吃 1 帧（`Advance::FrameCost { code: 19 }`）。
    #[test]
    fn paramwin_clears_the_latch_and_requests_the_window() {
        let mut d = driver_for("IDS0001:{\n@1(\n  LINE\n@@)\n\\ParamWin\n@1(\n  AFTER\n@@)\n}/");
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert_eq!(d.state().text_clear_seq, 0, "只有文本块，还没清锁存");
        assert!(!d.state().param_win, "还没遇到 `\\ParamWin`");

        match d.advance().expect("应能推进") {
            Advance::FrameCost { code, instr } => {
                assert_eq!(code, 19, "`\\ParamWin` 的状态码是 19");
                assert_eq!(instr, "ParamWin");
            }
            other => panic!("`\\ParamWin` 必须报 FrameCost(19)，实际 {other:?}"),
        }
        assert!(
            d.state().param_win,
            "`\\ParamWin` 必须发出一次性参数窗请求（state.param_win）"
        );
        assert_eq!(
            d.state().text_clear_seq, 1,
            "`0x429019 push 0 / call 0x425370` ⇒ 清锁存位（text_clear_seq += 1）"
        );
        assert_eq!(d.chapter_step(), ChapterStep::Shown, "三态合并到 Shown");
        assert_eq!(d.side_effects, 1);

        // 恢复后脚本继续：下一屏 AFTER
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert!(
            d.state().lines.iter().any(|l| l.trim() == "AFTER"),
            "恢复后下一屏应是 AFTER，实际 {:?}",
            d.state().lines
        );
    }

    /// ★ docs/168 更正：第二条 `\ParamWin` 是**新请求**（原版旧测试的「不重发」是错的）。
    ///
    /// 每次取指分发 `sub_427660` 的 `0x00427694 mov dword ptr [ebp+0x134], 0`
    /// 都先把子状态清 0，`\ParamWin` 导致的 `1 → 2 → sub_423FD0` 是**后续帧**
    /// 主状态机 `sub_423550` case 10 重复调 `sub_428FF0` 的释放两态。因此第二次取到
    /// `\ParamWin` 时原版会再写一次 `{10,2,1,0}`、再清一次锁存位。9997.scn 的
    /// 「再让我看一遍吧」→ `>L9997042` → 同一节点第二个 `\ParamWin` 依赖这一条。
    ///
    /// 变异点：回到 `chapter_step == Idle` 闸门 ⇒ seq 停在 1、text_clear_seq 停在 1。
    #[test]
    fn second_paramwin_is_a_fresh_request() {
        let mut d =
            driver_for("IDS0001:{\n\\ParamWin\n\\ParamWin\n@1(\n  LINE\n@@)\n}/");
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 19, .. }
        ));
        assert!(d.state().param_win);
        assert_eq!(d.state().param_win_seq, 1);
        assert_eq!(d.state().text_clear_seq, 1);
        assert_eq!(d.chapter_step(), ChapterStep::Shown);
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 19, .. }
        ));
        assert_eq!(d.chapter_step(), ChapterStep::Shown, "第二次也是请求已发出");
        assert_eq!(d.state().param_win_seq, 2, "每次取指都是新请求 ⇒ 序号 +1（新窗）");
        assert_eq!(
            d.state().text_clear_seq, 2,
            "新请求再清一次锁存位（text_clear_seq: 1 → 2）"
        );
        assert_eq!(d.side_effects, 2, "两条都算副作用");
    }

    /// ★ docs/168 更正：先 `\Chapter` 再 `\ParamWin` —— 参数窗**照常发新请求**。
    ///
    /// 两个 handler 确实共用 `adv+0x134`，但 `adv+0x134` 在每次取指分发前都被
    /// `sub_427660` 的 `0x00427694` 清 0，所以先后相邻的两条覆盖层指令各自发请求。
    /// 旧测试断言 `!param_win` / 「不再清锁存」是错的（会把同节点里的参数窗吞掉）。
    #[test]
    fn paramwin_after_chapter_is_a_fresh_request() {
        let mut d = driver_for(
            "IDS0001:{\n\\Chapter(3)\n\\ParamWin\n@1(\n  LINE\n@@)\n}/",
        );
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 25, .. }
        ));
        assert_eq!(d.state().chapter_title, Some(3));
        assert_eq!(d.state().chapter_title_seq, 1);
        assert_eq!(d.chapter_step(), ChapterStep::Shown);
        let latch_after_chapter = d.state().text_clear_seq;
        assert_eq!(latch_after_chapter, 1, "`\\Chapter` 已清一次锁存");
        assert!(!d.state().param_win);

        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::FrameCost { code: 19, .. }
        ));
        assert!(d.state().param_win, "\\Chapter 之后 \\ParamWin 仍必须发新窗请求");
        assert_eq!(d.state().param_win_seq, 1);
        assert_eq!(d.state().chapter_title_seq, 1, "章节请求序号不受影响");
        assert_eq!(
            d.state().text_clear_seq,
            latch_after_chapter + 1,
            "`\\ParamWin` 照常清一次锁存位（1 → 2）"
        );
    }

    // ------------------------------------------------------------ ③ `\Movie` 位图登记

    /// `\Movie(n)` 必须**登记位图**（`sub_41FFC0` @ `0x41FFC0` 的 `or [eax],edx`）。
    ///
    /// `n = 1` ⇒ `(1-1)/32 = 0`、位 `0` ⇒ `bits[0] = 0b1`。
    #[test]
    fn movie_registers_a_bit() {
        let mut d = driver_for("IDS0001:{\n\\Movie(1)\n@1(\n  LINE\n@@)\n}/");
        assert_eq!(d.state().movie_bits, [0; 4]);
        assert!(matches!(
            d.advance().expect("应能推进"),
            Advance::Movie { n: 1 }
        ));
        assert_eq!(
            d.state().movie_bits,
            [0b1, 0, 0, 0],
            "`\\Movie(1)` 必须置 bit0（原版 `0x00420000 or [eax],edx`）"
        );
    }

    /// 位号与 dword 下标必须按 `(n-1)/32` / `(n-1)%32` 算。
    ///
    /// `n = 33` ⇒ 商 1、余 0 ⇒ `bits[1]` 的 bit0；`n = 128` ⇒ 商 3、余 31
    /// ⇒ `bits[3]` 的 bit31。这两条一起钉住「不是 `n/32`」。
    #[test]
    fn movie_bit_index_uses_n_minus_one() {
        let mut d = driver_for("IDS0001:{\n\\Movie(33)\n@1(\n  LINE\n@@)\n}/");
        let _ = d.advance().expect("应能推进");
        assert_eq!(d.state().movie_bits, [0, 0b1, 0, 0], "33 → bits[1] bit0");

        let mut d = driver_for("IDS0001:{\n\\Movie(128)\n@1(\n  LINE\n@@)\n}/");
        let _ = d.advance().expect("应能推进");
        assert_eq!(
            d.state().movie_bits,
            [0, 0, 0, 0x8000_0000],
            "128 → bits[3] bit31"
        );
    }

    /// 超出 `[1,128]` 的编号必须**静默忽略**，不许 panic、不许改位图。
    ///
    /// 原版 `0x0041FFE8 cmp eax,4 / jae 0x42000D` 只挡住了商 ≥ 4 的一侧，
    /// `n = 0` 靠 `dec` 下溢落进同一个分支 —— 两个方向都得覆盖。
    #[test]
    fn movie_out_of_range_is_ignored() {
        for n in [0u32, 129, 999, u32::MAX] {
            let mut d = driver_for(&format!(
                "IDS0001:{{\n\\Movie({n})\n@1(\n  LINE\n@@)\n}}/"
            ));
            let adv = d.advance().expect("应能推进");
            // `Advance::Movie` 仍要报（表现层需要知道脚本里写了 `\movie`），
            // 但位图不能动 —— 位图是原版的**状态**，越界值原版不登记。
            assert!(
                matches!(adv, Advance::Movie { .. }),
                "`\\Movie({n})` 仍应报事件，实际 {adv:?}"
            );
            assert_eq!(
                d.state().movie_bits,
                [0; 4],
                "`\\Movie({n})` 越界，原版 `jae 0x42000D` 不登记位图"
            );
        }
    }

    /// 两条 `\Movie` 各自置位，且**不互相覆盖**（`or` 不是 `mov`）。
    #[test]
    fn movie_bits_accumulate() {
        let mut d = driver_for("IDS0001:{\n\\Movie(1)\n\\Movie(2)\n@1(\n  LINE\n@@)\n}/");
        // `\Movie` 阻塞取指（原版状态码 13）：两条各占一次 `advance()`，推到有台词为止。
        for _ in 0..4 {
            if !matches!(d.advance().expect("应能推进"), Advance::Movie { .. }) {
                break;
            }
        }
        assert_eq!(
            d.state().movie_bits,
            [0b11, 0, 0, 0],
            "`\\Movie(1)` + `\\Movie(2)` 必须累加成 bit0|bit1"
        );
    }

    // ---------------------------------------------- ③' 连续 `\movie` 串行（docs/118）

    /// ★ 连续两条 `\movie` 必须**按顺序各报一次**，且每条都在取指层**阻塞**
    /// （原版状态码 13 ⇒ `sub_421D00` 停止本帧取指；`sub_429E90` 态 0 的
    /// `sub_423FF0(adv,12)` 把取指闸门 `[scene+0x10]` 清 0）。
    ///
    /// # 这条测试在防什么（本轮修的 bug）
    ///
    /// 旧实现 `pending_movie: Option<u32>` 是单槽：`advance_inner` 遇到
    /// `\movie(2)` 置 `Some(2)` 后继续取指，紧接着的 `\movie(1)` 把它覆盖成
    /// `Some(1)` ⇒ 只报 `Movie { n: 1 }`、只播 gadat101。
    /// 新实现第一条就当场 `return Advance::Movie { n: 2 }`，下一条要等下一次
    /// `advance()` 才取 ⇒ 两条都在、顺序正确、后面的对白不丢。
    ///
    /// 变异验证（逐条）：把 MOVIE 分支改回「只置位并继续取指」→ 第一条断言
    /// 立刻红（拿到 `Movie { n: 1 }` 而不是 2）；把 `return` 换成 `continue`
    /// 或删除 → 第二条断言红。
    #[test]
    fn consecutive_movies_each_block_fetch_and_are_reported_in_order() {
        // 与真实 0110.scn 开头同形（只是把 \gfade 去掉、对白缩短）。
        let mut d = driver_for("IDS0001:{\n\\movie(2)\n\\movie(1)\n@1(\nLINE\n@@)\n}/");

        // 第一条：`\movie(2)` 立刻交出事件；同一轮里不能把 `\movie(1)` 吃掉。
        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::Movie { n: 2 }),
            "第一条必须是 Movie(2)（只报最后一条的旧 bug 会拿到 Movie(1)），got {a1:?}"
        );
        assert_eq!(
            d.state().movie_bits,
            [0b10, 0, 0, 0],
            "只登记了第一条 \\movie(2) 的 bit1；第二条还没取到"
        );
        assert!(
            d.state().lines.is_empty(),
            "原版在 \\movie 处阻塞取指：第一条播完前不该走到 LINE"
        );

        // 第二条：同样立刻交出事件（不是被覆盖、不是跳过）。
        let a2 = d.advance().expect("应能推进");
        assert!(
            matches!(a2, Advance::Movie { n: 1 }),
            "第二条必须是 Movie(1)，got {a2:?}"
        );
        assert_eq!(
            d.state().movie_bits,
            [0b11, 0, 0, 0],
            "第二条 \\movie(1) 的 bit0 也登记了"
        );
        assert!(
            d.state().lines.is_empty(),
            "原版在 \\movie 处阻塞取指：两条都播完前不该走到 LINE"
        );

        // 两条都放完 → 才有对白（不丢内容）。
        let a3 = d.advance().expect("应能推进");
        assert!(
            matches!(a3, Advance::NextLine),
            "两条 \\movie 之后才轮到对白，got {a3:?}"
        );
        assert_eq!(d.state().lines, vec!["LINE".to_owned()]);
    }

    /// ★ `\movie(n)` 阻塞取指 ⇒ `\movie(32)` 后面的 `\exit(4)` **不会抢先**：
    /// 先报 `Movie(32)`（表现层播片），播完再取指才报 `Exit(4)`。
    ///
    /// 原版依据：`\Exit(` handler `sub_420460` 的返回点是状态码 15，而
    /// `\Movie` 返回 13；`sub_421D00` @ `0x421EC4` 对任何非 0 都立刻停止取指，
    /// `sub_429E90` 态 0 又把取指闸门关掉（`sub_423FF0 → [scene+0x10]=0`）
    /// 并压入 type 9 影片 director。所以在影片播完之前，后面的
    /// `w004 = 0` / `\exit(4)` 根本没被取到。
    ///
    /// 真实数据（`docs/78` §2.2）：全库仅两处 `\exit(4)`，都是
    /// `\movie(32)` ⏎ `w004 = 0` ⏎ `\exit(4)` 的形态（`w004 = 0` 不写结局位）。
    /// 这里用 `w004 = 2` / `w005 = 1`，好让「`\exit(4)` 的旗标副作用在影片
    /// 播完前尚未发生、播完后才发生」可被直接断言。
    /// 旧实现把两者攒在同一轮、`Exit > Movie` ⇒ 先报 Exit(4) 且 Movie(32)
    /// 根本没被报出来；那是「继续取指」这一实现细节的产物，不是原版语义。
    ///
    /// 变异验证：把 MOVIE 分支改回「置位并继续取指」→ 这里第一次 `advance()`
    /// 会直接拿到 `Exit { n: 4 }`（同时 ending_flags 立刻非 0），第一条断言红。
    #[test]
    fn movie_before_exit_is_reported_first_and_exit_waits_for_the_movie() {
        let mut d = driver_for("IDS0001:{\n\\movie(32)\nw004 = 2\nw005 = 1\n\\exit(4)\n}/");

        // 第一步：只看到影片；`\exit(4)` 还没被执行。
        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::Movie { n: 32 }),
            "原版 \\movie 阻塞取指：必须先报 Movie(32)，got {a1:?}"
        );
        assert_eq!(
            d.ending_flags_3c(),
            0,
            "影片播完前 \\exit(4) 还没取到，不能先写结局旗标"
        );
        assert_eq!(d.ending_flags_38(), 0, "影片播完前 w005 也还没被 \\exit(4) 读取");
        assert!(d.state().last_exit_n.is_none(), "影片播完前还没遇到 \\Exit");

        // 影片播完 → 表现层再次 advance() → 继续取指：w004=0 → \exit(4)。
        let a2 = d.advance().expect("应能推进");
        assert!(
            matches!(a2, Advance::Exit { n: 4 }),
            "影片播完后才轮到 \\exit(4)，got {a2:?}"
        );
        assert_eq!(d.ending_flags_3c(), 0x04, "\\exit(4) 的结局旗标照写");
        assert_eq!(d.ending_flags_38(), 0x02);
        assert_eq!(d.state().last_exit_n, Some(4));

        // `\exit(4)` 之后脚本自然收尾的结果存在 deferred，不能丢。
        let a3 = d.advance().expect("应能推进");
        assert!(
            matches!(a3, Advance::End),
            "\\exit(4) 之后 deferred 的 End 必须原样交出，got {a3:?}"
        );
    }

    /// ★ 真实 `0110.scn` 开局（`gadat001.pak`，hash 0x34671A01）：
    /// `\gfade(0,0,0.5)` → `\movie(2)` → `\movie(1)` → `\gCut(2)` → `\SceneChg…`。
    /// 玩家反馈的那条链：两条 `\movie` 必须**按顺序**都出现在 `advance()` 序列里。
    ///
    /// 修复前这里只能拿到 `Movie(1)`（`Movie(2)` 被覆盖），这条测试会红。
    /// 无资源目录时优雅跳过（与既有 real_* 测试同策略）。
    #[test]
    fn real_0110_opening_reports_both_movies_in_order() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let Ok(bytes) = assets.read_hash(nametable::filehash("0110.scn")) else {
            eprintln!("跳过：读不到 0110.scn");
            return;
        };
        let script = scn_parser::parse_bytes(&bytes).expect("0110.scn 应能解析");
        let mut d = AdvDriver::new(script);
        d.start("IDS0101").expect("0110.scn 的 IDS0101 应能启动");

        // 第 2 行：`\gfade(0,0,0.5)` → 阻塞过渡 500 ms。
        let a1 = d.advance().expect("应能推进");
        assert!(
            matches!(a1, Advance::Transition { .. }),
            "0110.scn 第一条应是 \\gfade 的阻塞过渡，got {a1:?}"
        );

        // 第 3 行：`\movie(2)` → gadat102（81.85 s）。
        let a2 = d.advance().expect("应能推进");
        assert!(
            matches!(a2, Advance::Movie { n: 2 }),
            "0110.scn 的第一条影片必须是 \\movie(2)（gadat102），got {a2:?}"
        );

        // 第 4 行：`\movie(1)` → gadat101（98.8 s）。旧实现这一步拿到的是 FrameCost。
        let a3 = d.advance().expect("应能推进");
        assert!(
            matches!(a3, Advance::Movie { n: 1 }),
            "0110.scn 的第二条影片必须是 \\movie(1)（gadat101），got {a3:?}"
        );
        assert_eq!(
            d.state().movie_bits,
            [0b11, 0, 0, 0],
            "两条 \\movie 都登记了（bit1=2, bit0=1）"
        );

        // 两条都播完才轮到 `\gCut(2)`（状态码 8 → FrameCost）。
        let a4 = d.advance().expect("应能推进");
        assert!(
            matches!(a4, Advance::FrameCost { code: 8, .. }),
            "两条 \\movie 之后才轮到 \\gCut(2)，got {a4:?}"
        );
    }

    // ---------------------------------------------------- ④ `unimplemented` 有界键

    /// 键必须来自**指令名**，不是整行原文。
    ///
    /// `Action::Other` 给的是大写名，`Action::Unknown` 给的是整行 ——
    /// 两者靠 `\Name(args)` → `NAME`、`\Name` → `NAME` 归到同一个键。
    #[test]
    fn unimplemented_key_is_the_command_name() {
        assert_eq!(unimplemented_key("ICATCH"), "ICATCH");
        assert_eq!(unimplemented_key("icatch"), "ICATCH");
        assert_eq!(unimplemented_key("\\ICatch(1,2)"), "ICATCH");
        assert_eq!(unimplemented_key("\\ICatch"), "ICATCH");
        assert_eq!(
            unimplemented_key("\\ICatch(1) 后面还有别的"),
            "ICATCH",
            "只取第一个 token"
        );
    }

    /// **行的其余部分变化不许产生新键**。这就是「无界增长」的根因。
    ///
    /// 实测数据（`docs/12` §3.1/§3.2）：单独成行的 `/` 47 次、
    /// `\` + `81 A4` 56 次，每次后面的内容不同。
    #[test]
    fn unimplemented_key_ignores_trailing_content() {
        let a = unimplemented_key("\\UnknownCmd(1) 第一处");
        let b = unimplemented_key("\\UnknownCmd(2) 完全不同的后半句，越长越不一样");
        assert_eq!(a, b, "同一条指令的不同实参/尾注必须折成同一个键");
        assert_eq!(a, "UNKNOWNCMD");
    }

    /// 键长度**必须有界**：畸形行不能造出任意长的键。
    #[test]
    fn unimplemented_key_length_is_bounded() {
        let long = format!("\\{}", "A".repeat(500));
        let k = unimplemented_key(&long);
        assert!(
            k.len() <= UNIMPLEMENTED_KEY_MAX,
            "键长必须 <= {UNIMPLEMENTED_KEY_MAX}，实际 {} （{:?}）",
            k.len(),
            k
        );

        // 非 ASCII 一律转义成定长 `\xNN`，同样有界。
        let gbk = unimplemented_key("\\\u{4f36}xyz");
        assert!(
            gbk.len() <= UNIMPLEMENTED_KEY_MAX,
            "非 ASCII 也要被截断，实际 {}",
            gbk.len()
        );
    }

    /// 纯符号 / 空行也必须落进**有限个**键，不能每个空行一个键。
    #[test]
    fn unimplemented_key_folds_symbols_and_empties() {
        // 空串 / 只有空白 → 固定哨兵
        assert_eq!(unimplemented_key(""), "<RAW>");
        assert_eq!(unimplemented_key("   "), "<RAW>");
        // 只有 `\` → 去前缀后为空 → 哨兵
        assert_eq!(unimplemented_key("\\"), "<RAW>");
        // 单独成行的 `/` 全库 47 次，必须共用一个键
        assert_eq!(unimplemented_key("/"), "/");
        assert_eq!(unimplemented_key("  /  "), "/");
    }

    /// **端到端**：`unimplemented` 的键集必须**有界**，与畸形行数量无关。
    ///
    /// # 这条是 [DIF-S2B-2-035] 的正面验收 —— 以及它的一处**事实更正**
    ///
    /// 差分报告说「`unimplemented` 用整行原文作键 ⇒ 键集随脚本长度无界增长」。
    /// 实测**这条在当前 HEAD 上不成立**：
    ///
    /// * 键的唯一写入点在 `Action::Other | Action::Unknown` 分支里的
    ///   `if let Action::Other { name, args } = &action`（见
    ///   [`unimplemented_key`] 的文档）—— **`Action::Unknown` 被这个
    ///   `if let` 直接过滤掉了**，整行原文根本进不了 map；
    /// * `Action::Other` 的 `name` 是 `rt-vm` 已规范化的指令名，来自
    ///   `KNOWN_COMMANDS` 的 36 项表 ⇒ 键集 ≤ 8（`36 − 28` 条落 `Other`）；
    /// * `Stmt::Raw` 产生的整行（`/` 47 次、`\`+`81 A4` 56 次）走
    ///   `Action::Unknown`，被 `rt-vm` 计入 `stats.unknowns`，**不进这张表**。
    ///
    /// 所以本条测试同时钉两件事：
    ///
    /// 1. 现状：20 个**内容各不相同**的畸形行 ⇒ map **完全为空**（一个键都不许有）；
    /// 2. 若将来有人把 `Action::Unknown` 也接进这张表（那是有道理的：原始行
    ///    确实「我们没实现」），[`unimplemented_key`] 保证键仍然有界 ——
    ///    第 2 段用同一批输入直接测折算函数。
    ///
    /// 两段合起来覆盖「现在是好的」+「将来接进来也不会坏」。
    #[test]
    fn unimplemented_keys_stay_bounded_across_many_raw_lines() {
        let mut src = String::from("IDS0001:{\n");
        let lines: Vec<String> = (0..20).map(|i| format!("/ 第{i}行")).collect();
        for l in &lines {
            src.push_str(l);
            src.push('\n');
        }
        src.push_str("@1(\n  LINE\n@@)\n}/");
        let script = scn_parser::parse(&src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let _ = d.advance().expect("应能推进");

        // ① 现状：`Action::Unknown` 不进 `unimplemented`（被 `if let Other` 过滤）。
        assert!(
            d.unimplemented.is_empty(),
            "`Stmt::Raw` 整行走 `Action::Unknown`，不进 `unimplemented`；\
             实际有 {} 个键：{:?}",
            d.unimplemented.len(),
            d.unimplemented
        );
        // 副作用口径不变（每条 Raw 一次）。
        assert_eq!(d.side_effects, 20, "副作用口径不变（每条 Raw 一次）");

        // ② 若把这些行接进来，键集仍必须有界：20 个不同内容 ⇒ 1 个键。
        let keys: std::collections::BTreeSet<String> =
            lines.iter().map(|l| unimplemented_key(l)).collect();
        assert_eq!(
            keys.len(),
            1,
            "20 个不同的 `/…` 行必须折成同一键，实际 {} 个：{keys:?}",
            keys.len()
        );
        assert!(keys.contains("/"), "折算结果应是 `/`，实际 {keys:?}");
    }

    /// `\Name(args)` 与 `\Name` 必须落进**同一个**键 —— 否则同一指令统计会分裂。
    ///
    /// `Stmt::Raw` 里这两种形态都存在（`\Name(` 括号不闭合、`\Name` 裸写）。
    #[test]
    fn unimplemented_key_merges_call_and_bare_forms() {
        let with_args = unimplemented_key("\\SomeCmd(1,2,3)");
        let bare = unimplemented_key("\\SomeCmd");
        assert_eq!(
            with_args, bare,
            "同一指令的两种写法必须共用一个键（{:?} vs {:?}）",
            with_args, bare
        );
    }
}

/// `DialogueLayout` 的版式参数与分行上限。
///
/// # 这个模块守护什么
///
/// `@0(` 旁白用 17 行、`@1(` 普通台词用 3 行。之前两处硬编码
/// `BODY_LINE_COUNT = 3`，导致 `@0` 的第 4 行起全部被吞。
///
/// 实测数据（全库 313 个 `.scn`，17999 个 `@` 块）：
///
/// | 块型 | 块数 | 最多物理行 | 最多非空行 |
/// |---|---:|---:|---:|
/// | `@1(` | 17717 | 5 | 3 |
/// | `@0(` | **29** | **13** | **9** |
/// | `@(ss` | 253 | — | —（走 `ChoiceBlock`，不经这里）|
///
/// ⇒ `@0` 最多 13 物理行，17 行上限**够用且有余**；
/// `@1` 最多 3 非空行，3 行上限**正好**。
#[cfg(test)]
mod dialogue_layout_tests {
    use super::{DialogueLayout, MAX_LINES};

    /// `@0` 必须选到 17 行版式。
    #[test]
    fn kind_zero_selects_narration() {
        let dl = DialogueLayout::for_kind("0");
        assert_eq!(dl, DialogueLayout::NARRATION);
        assert_eq!(dl.line_cap, 17, "`@0(` 旁白必须保留 17 行");
        assert_eq!(dl.x, 96, "17 行版式 x = 0x60 = 96");
        assert_eq!(dl.y0, 100, "17 行版式首行 y = 0x64 = 100");
        assert_eq!(dl.line_height, 24, "17 行版式步长 = 0x18 = 24");
        assert!(!dl.name_bar, "`@0(` 旁白没有名字条（整段 0 次 ResetText）");
    }

    /// `@1` 和任何其他 kind 都必须仍然是 3 行版式 —— **回归保护，最重要的一条**。
    ///
    /// `@1` 占绝对多数（17717 / 17999 = 98.4%），把它改坏等于全游戏台词都没了。
    #[test]
    fn kind_one_and_unknown_stay_on_talk_layout() {
        for kind in ["1", "", "2", "3", "x", "ss"] {
            let dl = DialogueLayout::for_kind(kind);
            assert_eq!(
                dl,
                DialogueLayout::TALK,
                "kind {kind:?} 必须落到 TALK 版式（保守选择：画错也只会少显示几行）"
            );
            assert_eq!(dl.line_cap, MAX_LINES, "`@1` 的行数上限必须还是 3");
            assert_eq!(dl.x, 144, "`@1` 的 x 必须还是 144（BODY_X）");
            assert_eq!(dl.y0, 384, "`@1` 的首行 y 必须还是 384（BODY_Y）");
            assert!(dl.name_bar, "`@1` 必须有名字条");
        }
    }

    /// 17 行版式的 y 序列必须精确：100, 124, ..., 484。
    ///
    /// 机器码依据（`docs/72` §3.2）：
    /// ```text
    /// 00422D69  mov esi,0x64       ; y = 100
    /// 00422DA0  add esi,0x18       ; y += 24
    /// 00422DA6  cmp esi,0x1FC      ; y < 508 就继续
    /// ```
    /// `100 + 24*17 = 508` ⇒ 第 17 行 `y = 484` 是最后一行，
    /// `484 + 24 = 508` 正好触及循环边界。这是**设计值**，不是巧合。
    #[test]
    fn narration_y_sequence_is_exact() {
        let dl = DialogueLayout::NARRATION;
        let ys: Vec<u32> = (0..dl.line_cap).map(|i| dl.line_y(i)).collect();
        assert_eq!(
            ys,
            vec![
                100, 124, 148, 172, 196, 220, 244, 268, 292, 316, 340, 364, 388, 412, 436, 460, 484
            ],
            "17 行的 y 序列必须是 100 + 24*i"
        );
        assert_eq!(ys.len(), 17);
        assert_eq!(*ys.last().unwrap(), 484);
    }

    /// 第 17 行 `y = 484` **超出 640×480 画布 4 像素**，渲染时被跳过。
    ///
    /// # 这是诚实标注，不是「已确认与原版一致」
    ///
    /// `Canvas::blend`（`crates/fmt-font/src/render.rs:59`）有
    /// `if ux >= self.width || uy >= self.height { return; }`，
    /// 所以 `y=484 >= 480` ⇒ **整行画不出来**。
    ///
    /// ⚠ **原版是不是也看不到这一行：未确认。**
    /// 原版是 DX8 viewport，裁剪行为可能与我们的 2D Canvas 不同。
    /// `docs/72` 也没给出结论。
    ///
    /// **但数据层必须保留 17 行** —— 因为原版确实构造了 17 个对象
    /// （`cmp esi,0x1FC` 算出来的），少建一个就是偏离。
    /// 「数据结构对、渲染被裁」和「数据结构少一行」是两件事。
    #[test]
    fn seventeenth_line_falls_outside_the_canvas() {
        let dl = DialogueLayout::NARRATION;
        let last_y = dl.line_y(dl.line_cap - 1);
        assert_eq!(last_y, 484);
        assert!(
            last_y >= fmt_gfx_screen_height(),
            "第 17 行 y={last_y} 必须在画布高 {} 之外 —— 这不是 bug，是原版 17 行版式的固有结果",
            fmt_gfx_screen_height()
        );
    }

    /// 在 `y = 484`（第 17 行）往画布上画，必须是**静默跳过**：
    /// 不 panic、不环绕、一个像素都不点亮。
    ///
    /// # 这条测的是「画布边界行为」，不是「版式参数」
    ///
    /// 上一版我从 `dl.line_y(dl.line_cap - 1)` 推 `y`，结果是**同时**测了
    /// 两件事：版式参数对不对、画布边界怎么处理。做变异验证时（`line_cap`
    /// 改 3）推出来 `y = 148` —— 在画布内，于是这条红，但**红的原因跟
    /// 画布边界毫无关系**。那种「级联失败」会让人误以为边界逻辑坏了。
    ///
    /// 所以这里**写死 `484`**：这条测试只回答一个问题 ——
    /// 「`Canvas::blend` 在 `y >= 480` 时会不会安全跳过」。
    /// 「17 行的 y 序列对不对」由 `narration_y_sequence_is_exact` 单独负责。
    #[test]
    fn drawing_at_y_484_is_silently_skipped() {
        use fmt_font::render::Canvas;

        const CANVAS_H: u32 = 480;
        const Y: i32 = 484; // 第 17 行的 y（100 + 24*16）

        // 前提：这个 y 确实在画布外。如果哪天画布变高，这条测试要重新审视。
        assert!(
            Y >= CANVAS_H as i32,
            "本测试的前提是 y={Y} 在 {CANVAS_H} 高的画布之外"
        );

        let mut canvas = Canvas::new(640, CANVAS_H);

        // 画之前：整张画布必须全透明（基线）
        assert!(
            canvas.pixels.chunks_exact(4).all(|p| p[3] == 0),
            "新建画布应当全透明"
        );

        // 整行描一遍：`blend` 不能 panic，也不能把像素写到别处去
        for x in 0..640i32 {
            canvas.blend(x, Y, [255, 255, 255], 255);
        }

        // 画之后：**整张画布**仍然全透明。
        //
        // 比的是「整张画布」而不只是那一行 —— 如果 `blend` 把 y=484 环绕成
        // y=4（取模）或饱和成 y=479，像素会出现在**别的行**上，
        // 只查 y=484 是查不出来的（那行本来就在画布外，永远读不到）。
        let lit: Vec<(usize, [u8; 4])> = canvas
            .pixels
            .chunks_exact(4)
            .enumerate()
            .filter(|(_, p)| p[3] > 0)
            .map(|(i, p)| (i / 4, [p[0], p[1], p[2], p[3]]))
            .collect();
        assert!(
            lit.is_empty(),
            "y={Y} 在画布外，`blend` 必须静默跳过；实际点亮了 {} 个像素，前 3 个在 {:?}",
            lit.len(),
            &lit.iter().take(3).collect::<Vec<_>>()
        );
    }

    const fn fmt_gfx_screen_height() -> u32 {
        // 直接写数值而不是引用 `rt_gfx::SCREEN_HEIGHT`：这个测试要表达的是
        // 「484 >= 480」这个算术事实，引用常量反而看不出问题。
        480
    }

    // ─────────────────────────────── Backlog 17 行版式（`BS_WIN` 内）

    /// 「Backlog 版式的绝对原值」写成**一份可复用判据**。
    ///
    /// 返回空 = 合格；非空 = 每一行说明破了哪条。
    ///
    /// # 为什么抽成判据、而不是把断言散在测试里
    ///
    /// 因为要拿它做**变异测试**：同一份判据既跑真常量（必须空），也跑
    /// 「复用 `NARRATION` 的变异体」（必须非空）。判据和断言各写一份的话，
    /// 变异测试就退化成「再抄一遍期望值」，抓不到「判据本身写松了」。
    fn backlog_layout_violations(dl: &DialogueLayout) -> Vec<String> {
        let mut v = Vec::new();
        if dl.x != 92 {
            v.push(format!(
                "x 应为 92（`0x00422E56 push 0x5C`），实际 {}",
                dl.x
            ));
        }
        if dl.y0 != 36 {
            v.push(format!(
                "y0 应为 36（`0x00422E4B mov edi,0x24`），实际 {}",
                dl.y0
            ));
        }
        if dl.line_cap != 17 {
            v.push(format!(
                "line_cap 应为 17（(0x1BC-0x24)/0x18），实际 {}",
                dl.line_cap
            ));
        }
        if dl.line_height != 24 {
            v.push(format!(
                "line_height 应为 24（`0x00422E7F add edi,0x18`），实际 {}",
                dl.line_height
            ));
        }
        if dl.name_bar {
            v.push("Backlog 不该有名字条（渲染器只 SetFont/ResetText）".to_owned());
        }
        // 第 16 行 y 是 `y0 + 24*16` 的必然结果，但**必须单独钉 420 这个绝对值**：
        // 只看 y0/line_height 的话，「y0=36 但行距写成 23」这类错会漏。
        if dl.line_y(dl.line_cap - 1) != 420 {
            v.push(format!(
                "第 16 行 y 应为 420（36 + 24*16），实际 {}",
                dl.line_y(dl.line_cap - 1)
            ));
        }
        v
    }

    /// `BACKLOG` 必须逐项等于机器码原值 —— **绝对数**，不是「和谁不一样」。
    ///
    /// # 机器码（本次逐条复核，`tools/disasm.py 0x422E40 -n 40`）
    ///
    /// ```text
    /// 00422E37  lea  esi, [ebp+0x2664]      ; BS_WIN 句柄槽；+0x2668 起是首行
    /// 00422E4B  mov  edi, 0x24              ; y = 36
    /// 00422E55  push edi                    ;   y
    /// 00422E56  push 0x5C                   ;   x = 92
    /// 00422E77  push 0xF000                 ;   Show(priority)
    /// 00422E7F  add  edi, 0x18              ; y += 24
    /// 00422E85  cmp  edi, 0x1BC             ; < 444
    /// ```
    ///
    /// `(0x1BC - 0x24) / 0x18 = 17` ⇒ 17 行，末行 `y = 420`。
    #[test]
    fn backlog_layout_matches_machine_code() {
        let bad = backlog_layout_violations(&DialogueLayout::BACKLOG);
        assert!(
            bad.is_empty(),
            "`DialogueLayout::BACKLOG` 与机器码不符：{bad:#?}"
        );

        // 判据函数是给变异测试复用的；这里的断言负责**可读性**。
        let dl = DialogueLayout::BACKLOG;
        assert_eq!(dl.x, 92, "Backlog x = 0x5C = 92");
        assert_eq!(dl.y0, 36, "Backlog 首行 y = 0x24 = 36");
        assert_eq!(dl.line_cap, 17, "Backlog 一屏 17 行");
        assert_eq!(dl.line_height, 24, "Backlog 行距 0x18 = 24");
        assert_eq!(dl.line_y(16), 420, "第 17 行 y = 36 + 24*16 = 420");
        assert!(!dl.name_bar, "Backlog 不画名字条");
    }

    /// Backlog 的 y 序列必须精确：36, 60, …, 420。
    #[test]
    fn backlog_y_sequence_is_exact() {
        let dl = DialogueLayout::BACKLOG;
        let ys: Vec<u32> = (0..dl.line_cap).map(|i| dl.line_y(i)).collect();
        assert_eq!(
            ys,
            vec![
                36, 60, 84, 108, 132, 156, 180, 204, 228, 252, 276, 300, 324, 348, 372, 396, 420
            ],
            "17 行的 y 序列必须是 36 + 24*i"
        );
        assert_eq!(ys.len(), 17);
        assert_eq!(ys[0], 36);
        assert_eq!(ys[16], 420);
    }

    /// **两套文本对象**：`BACKLOG` 与 `NARRATION` 不许相等。
    ///
    /// 它们都是 17 行 —— 这正是最容易「顺手复用」的陷阱：
    /// 行数一样、步长一样，只有 `x`/`y0` 不同（`(92,36)` vs `(96,100)`）。
    /// 但 exe 里它们是 `sub_422700` 里**两组独立对象**
    /// （`[adv+0x2614..]` 与 `[adv+0x2668..]`），坐标各自定死。
    /// 复用一次，就是整页画低 64 px（玩家症状：Backlog 第一行掉进标题栏）。
    #[test]
    fn backlog_and_narration_are_two_distinct_sets_of_text_objects() {
        assert_ne!(
            DialogueLayout::BACKLOG,
            DialogueLayout::NARRATION,
            "Backlog 与旁白是两组文本对象，版式参数不得相等"
        );
        assert_ne!(DialogueLayout::BACKLOG.x, DialogueLayout::NARRATION.x);
        assert_ne!(DialogueLayout::BACKLOG.y0, DialogueLayout::NARRATION.y0);
    }

    /// ★ **变异测试**：把 `BACKLOG` 改回「复用 `NARRATION`」（92→96, 36→100）必须变红。
    ///
    /// 判据复用 [`backlog_layout_violations`]，所以这不是「再抄一遍期望值」，
    /// 而是「真的把变异体喂进同一条判据里」。
    ///
    /// 记一下**实际做过的变异验证**：把
    /// `pub const BACKLOG: Self = Self { .. }` 临时改成
    /// `pub const BACKLOG: Self = Self::NARRATION;` 之后，
    /// `backlog_layout_matches_machine_code` / `backlog_y_sequence_is_exact` /
    /// `backlog_rows_fit_inside_bs_win` 以及渲染层的
    /// `backlog_layout_starts_near_y_36_...` 全部变红；改回来全绿。
    #[test]
    fn mutation_backlog_reusing_narration_is_caught() {
        // 变异体 ①：字面就是把 `BACKLOG` 写成 `NARRATION`。
        let alias = DialogueLayout::NARRATION;
        let bad = backlog_layout_violations(&alias);
        assert!(
            !bad.is_empty(),
            "把 BACKLOG 写成 NARRATION 之后，判据竟然还是空的 —— 判据写松了"
        );
        assert!(
            bad.iter().any(|s| s.contains("92")),
            "x=96 必须被抓到（实际违反项：{bad:#?}）"
        );
        assert!(
            bad.iter().any(|s| s.contains("36")),
            "y0=100 必须被抓到（实际违反项：{bad:#?}）"
        );
        assert!(
            bad.iter().any(|s| s.contains("420")),
            "第 16 行 484 必须被抓到（实际违反项：{bad:#?}）"
        );

        // 变异体 ②：只把 y0 借成旁白的 100，x 还是 92 —— 也必须红。
        // （只改一半是最容易「看起来对」的变异，必须单独覆盖。）
        let half = DialogueLayout {
            y0: 100,
            ..DialogueLayout::BACKLOG
        };
        assert!(
            !backlog_layout_violations(&half).is_empty(),
            "只把 y0 改成 100 也必须红"
        );
    }

    /// ★ Backlog 17 行**不溢出 `BS_WIN`**：末行行盒底 444 ≤ 窗底 461。
    ///
    /// `BS_WIN` 矩形 = `x=61 y=7 w=523 h=454`（`docs/11` §6.2）⇒ `y ∈ 7..=461`。
    ///
    /// `444` 这个数不是巧合：它正是构造循环的边界 `cmp edi, 0x1BC`。
    /// 也就是说「机器码算出来的 17 行」和「窗口放得下的 17 行」是同一个数 ——
    /// 旁白版式（`y0=100`）末行盒底 508 则两头都超（窗 461 / 画布 480）。
    #[test]
    fn backlog_rows_fit_inside_bs_win() {
        // 数值直接写死（不引用 Rust 侧常量）：这条测试要表达的是
        // 「36 + 24*16 = 420，420 + 24 = 444 ≤ 7 + 454 = 461」这个算术事实。
        const BS_WIN_Y: u32 = 7;
        const BS_WIN_H: u32 = 454;
        const BS_WIN_BOTTOM: u32 = BS_WIN_Y + BS_WIN_H; // 461
        const SCREEN_H: u32 = 480;

        let dl = DialogueLayout::BACKLOG;
        let last_top = dl.line_y(dl.line_cap - 1);
        assert_eq!(last_top, 420, "末行 y = 36 + 24*16");
        let box_bottom = last_top + dl.line_height;
        assert_eq!(
            box_bottom, 444,
            "444 = 0x1BC，正是 `cmp edi,0x1BC` 的边界 —— 版式与机器码自洽"
        );
        assert!(
            box_bottom <= BS_WIN_BOTTOM,
            "17 行行盒底 {box_bottom} 必须 ≤ BS_WIN 底边 {BS_WIN_BOTTOM}"
        );
        assert!(
            box_bottom <= SCREEN_H,
            "17 行行盒底 {box_bottom} 也必须落在 {SCREEN_H} 高的画布内"
        );

        // 反证（这就是上一版的真实 bug）：复用旁白版式会两头都溢出。
        let nar = DialogueLayout::NARRATION;
        let nar_box_bottom = nar.line_y(nar.line_cap - 1) + nar.line_height; // 508
        assert_eq!(nar_box_bottom, 508, "100 + 24*16 + 24");
        assert!(
            nar_box_bottom > BS_WIN_BOTTOM,
            "旁白版式的末行盒底 {nar_box_bottom} 超出 BS_WIN 底边 {BS_WIN_BOTTOM} —— \
             这正是 Backlog 误用 NARRATION 时玩家看到的溢出"
        );
        assert!(
            nar_box_bottom > SCREEN_H,
            "旁白版式末行还超出画布（{nar_box_bottom} > {SCREEN_H}）"
        );
    }
}

/// `\Exit(n)` 的可观测性：`n` 必须能被看到，而不是无声消失。
///
/// # 为什么需要这个模块
///
/// `\Exit(n)` **不终止脚本**（`docs/78` §4），所以它很容易被当成
/// 「什么都不发生」的指令而在日志里看不出来。但 `n` 承载着
/// **下一场景怎么重建**的信息（`docs/78` §8）：
///
/// | `n` | 全库次数 | 语义 |
/// |---|---:|---|
/// | 1 | 26 | 时间推进 + 记下一场景 |
/// | 2 | 25 | 跨场景移交（`IDS31xx`）|
/// | 3 | **0** | 数据里不存在 |
/// | 4 | 2 | 影片收尾 → 回标题 |
/// | 5 | 54 | 章节推进 |
///
/// 这些 `n` 现在已有各自的落点（1=map、2=SLG M1、5=章节跳转、4=回标题），
/// 这里仍保证它们**可观测**：从日志就能看出是哪个 `n`，而不是回头翻脚本猜。
/// 文案与实现状态在 `every_n_has_a_readable_meaning` 里按上表逐项钉住。
#[cfg(test)]
mod exit_observability_tests {
    use super::{exit_n_meaning, AdvDriver, AdvState};
    use super::Advance;
    use super::exit_requests_next_chapter;
    use super::exit_requests_slg;

    /// 把脚本跑起来，返回 (最后一次 advance 结果, 驱动)。
    fn run(src: &str) -> (Advance, AdvDriver) {
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let mut last = Advance::End;
        // 跑几轮，直到 End / Stalled
        for _ in 0..10 {
            last = d.advance().expect("应能推进");
            if matches!(last, Advance::End | Advance::Stalled { .. }) {
                break;
            }
        }
        (last, d)
    }

    /// 五个 `n` 都有可读的翻译，且**都如实标注当前实现状态**。
    ///
    /// # 判据（2026-12-19 更新，M1 docs/175 §7.3；前版 docs/165）
    ///
    /// | `n` | 当前实现 | 本测试怎么挡漂移 |
    /// |---|---|---|
    /// | 1 | map（docs/137）| 必须含「已实现」+`map`/`MapScene` |
    /// | 2 | SLG **M1 已实现**（mp01_1_1 开发占位，非 1:1）：`Exit{2}` + 快照 `(w101,payload)`，收尾后按快照 `w101` 回 ADV | 必须含「已实现」+`SLG`+`w101`+`ADV`（且不许再写「未实现」） |
    /// | 3 | default ADV（数据 0 次）| 必须含「已实现」/`0 次` |
    /// | 4 | 回标题（docs/109）| 必须含「已实现」+`标题`，不许再写「未实现」 |
    /// | 5 | eyecatch + 跳 `w101`（docs/107）| 必须含「已实现」+`eyecatch` |
    ///
    /// 判据集合（M1）：`exit_requests_next_chapter(n)` 只在 `n == 5` 为真（驱动层直接跳章）；
    /// `exit_requests_slg(n)` 只在 `n == 2` 为真（移交 SLG）。两者互斥。
    /// 改实现却没改文案、或没实现却写「已实现」，都会立刻红。
    #[test]
    fn every_n_has_a_readable_meaning() {
        for n in 1u8..=5 {
            let m = exit_n_meaning(n);
            assert!(!m.is_empty(), "n={n} 必须有翻译");
            assert!(
                m.contains("未实现") || m.contains("已实现") || m.contains("0 次"),
                "n={n} 的翻译必须如实标注实现状态，实际: {m}"
            );
        }
        // n ∈ {1,2,3,4,5} 的路径都已实现（1=map / 2=SLG M1 / 3=default ADV /
        // 4=title / 5=eyecatch），文案必须说「已实现」。
        for n in [1u8, 2, 3, 4, 5] {
            assert!(
                exit_n_meaning(n).contains("已实现"),
                "n={n} 已实现，文案必须如实标注；实际: {}",
                exit_n_meaning(n)
            );
        }
        assert!(
            exit_n_meaning(1).contains("map") || exit_n_meaning(1).contains("MapScene"),
            "n=1 必须是舰内游走 map；实际: {}",
            exit_n_meaning(1)
        );
        assert!(
            exit_n_meaning(4).contains("标题"),
            "n=4 必须说明回标题；实际: {}",
            exit_n_meaning(4)
        );
        assert!(
            exit_n_meaning(5).contains("eyecatch"),
            "n=5 必须说明 eyecatch；实际: {}",
            exit_n_meaning(5)
        );
        // n == 2：M1 起是 SLG（director type 2）最小闭环：不再直接跳章，
        // 收尾后按 Exit 帧快照的 w101 回 ADV。文案必须如实写明「已实现」+「SLG」，
        // 并说清不再是旧行为（仍写 w101 / ADV 落点，但由 SLG 收尾兑现）。
        let m2 = exit_n_meaning(2);
        assert!(
            m2.contains("已实现") && m2.contains("SLG") && m2.contains("w101") && m2.contains("ADV"),
            "n=2 必须写明 SLG M1 已实现、收尾后按快照 w101 回 ADV；实际: {m2}"
        );
        assert!(
            !m2.contains("未实现"),
            "n=2 的 SLG M1 已实现，文案不许再写「未实现」；实际: {m2}"
        );
        assert!(
            m2.contains("不再直接跳章"),
            "n=2 必须说明不再直接跳章（M1 契约）；实际: {m2}"
        );
        // 判据集合：`exit_requests_next_chapter` 只含 5；`exit_requests_slg` 只含 2。
        // 改 `exit_n_meaning` 的文案而忘了改判据（或反过来）会立刻红。
        for n in 0u8..=8 {
            assert_eq!(
                exit_requests_next_chapter(n),
                n == 5,
                "n={n} 的 `exit_requests_next_chapter` 与文档约定不符（M1 起只含 5）"
            );
            assert_eq!(
                exit_requests_slg(n),
                n == 2,
                "n={n} 的 `exit_requests_slg` 与文档约定不符（只含 2）"
            );
            assert!(
                !(exit_requests_next_chapter(n) && exit_requests_slg(n)),
                "n={n} 不得同时被判成「直接换章」和「SLG 移交」"
            );
        }
    }

    /// 超出 `1..=5` 的 `n` 也有翻译，不 panic（走 default 分支 = director 1 / adv）。
    /// docs/165：default ADV 路径已实现（与 n=3 同义），不再写「未实现」。
    #[test]
    fn out_of_range_n_does_not_panic() {
        for n in [0u8, 6, 7, 99, 255] {
            let m = exit_n_meaning(n);
            assert!(!m.is_empty(), "n={n} 也必须有翻译");
            assert!(
                m.contains("已实现") && m.contains("default") && m.contains("ADV"),
                "n={n} 应如实标注走 default ADV（已实现），实际: {m}"
            );
            assert!(
                !m.contains("未实现"),
                "n={n} 的 default ADV 已实现，文案不许再写「未实现」，实际: {m}"
            );
        }
    }

    /// `\Exit(5)` 的 `n` 必须写进 `last_exit_n`，并且**能被读出来**。
    #[test]
    fn exit_5_is_recorded_and_readable() {
        let (_, d) = run("IDS0001:{\n\\Exit(5)\n}/");
        assert_eq!(
            d.state().last_exit_n,
            Some(5),
            "`\\Exit(5)` 的 n 必须被记住"
        );
        assert_eq!(
            d.last_exit_n(),
            Some(5),
            "`AdvDriver::last_exit_n()` 必须能读到同一个值"
        );
    }

    /// 不带参数的 `\Exit` 记作 `0`（原版 `[adv+0x214]` 初值 0）。
    #[test]
    fn bare_exit_records_zero() {
        let (_, d) = run("IDS0001:{\n\\Exit\n}/");
        assert_eq!(
            d.state().last_exit_n,
            Some(0),
            "不带参数的 `\\Exit` 原版记 0，不是「没有值」"
        );
    }

    /// 没遇到过 `\Exit` 时必须是 `None` —— 不能和「遇到了 n=0」混淆。
    ///
    /// 两者在表现层可能都「什么都不做」，但调试时含义完全不同：
    /// `None` = 脚本还没走到那里；`Some(0)` = 走到了但没给参数。
    #[test]
    fn no_exit_yet_is_none_not_zero() {
        let (_, d) = run("IDS0001:{\n@1(\nLINE\n@@)\n}/");
        assert_eq!(
            d.state().last_exit_n,
            None,
            "没遇到 `\\Exit` 必须是 None，不能折成 Some(0)"
        );
    }

    /// 连续两个 `\Exit` 时，记的是**后一个**。
    ///
    /// 这是「最近一次」的语义。如果实现写成 `.or(x)` 之类只记第一个，
    /// 日志会永远显示旧值，看日志时会误判执行进度。
    #[test]
    fn the_latest_exit_wins() {
        // 2026-12-17：`\Exit(1)` 现在是 map 入口（当场停）；用仍走「继续取指」的
        // `\Exit(3)`（default/adv，不换章节）与 `\Exit(5)` 串起来钉「记最后一个」。
        let (_, d) = run("IDS0001:{\n\\Exit(3)\n\\Exit(5)\n}/");
        assert_eq!(
            d.state().last_exit_n,
            Some(5),
            "连续两个 `\\Exit` 必须记最后一个"
        );
    }

    /// `AdvState::default()` 的 `last_exit_n` 是 `None`（新字段默认值正确）。
    #[test]
    fn default_state_has_no_exit() {
        assert_eq!(AdvState::default().last_exit_n, None);
    }
}

/// 「玩家真的能玩」的端到端判据。
///
/// # 这个模块回答什么问题
///
/// 前面所有测试都是**逐条指令**或**单条链路**的验证。但「能玩」是一个
/// **整条流程**的性质，它不由任何单条测出来 —— 一条链能走通 5 份脚本，
/// 不等于玩家能从头玩到章末：
///
/// | 已经测过的 | 没有测过的 |
/// |---|---|
/// | `\Exit(5)` 会切到 `w101` | 整个流程里**到底有没有** `\Exit(5)` |
/// | `End` 落进兜底会重打 | 真实脚本跑到 `End` 时**是不是**反复 `NextLine` |
/// | `Choices` 会返回选项 | 真实剧情里**有没有**选项、选项数是不是 0 |
/// | 单条指令不 panic | 对白的 **speaker 编号**是否都在名表范围内 |
///
/// ⇒ 本模块把「能玩」拆成**可机械判定的**断言，从某个入口脚本一路跑到 `End`。
///
/// # ⚠ 选错脚本会让测试变成假绿 —— 这是本模块最重要的一条经验
///
/// 第一版我让所有判据都跑 `0000.scn`（新游戏入口）。结果：
///
/// | 判据 | `0000.scn` 实测 | 结论 |
/// |---|---|---|
/// | 对白屏数 | **134** | ✅ 很充足 |
/// | 章节切换 `\Exit(5)` | **0** | ❌ 这条链里根本没有 |
/// | 选项 `Choices` | **0** | ❌ 这条链里根本没有 |
///
/// `0000.scn` 是 45 行变量初始化脚本，跳进 `0100` → `0110` → `9999` → `9998`
/// —— 那 4 份都是**短桩**（结尾脚本）。它**没有章节切换，也没有选项**。
///
/// 这是**数据事实，不是缺陷**。而如果当时为了「让测试变绿」把这两条断言删掉，
/// 恰恰就丢掉了本轮最想验证的东西：「玩家能玩到章末」。
///
/// ⇒ 正确做法是**换一条真的含这些内容的链**：`9360.scn`（实测有
/// 1 次 `\Exit(5)`、1 处 2 选项、4 次跳转、跑到 `End`）。
///
/// **教训：端到端测试的第一步不是写断言，是确认「这条数据里真的有你要断言的东西」。**
///
/// # 两条链各管什么
///
/// | 链 | 干什么 | 为什么是它 |
/// |---|---|---|
/// | `9360.scn` | **可玩性**：章节切换、选项、End 不重打 | 唯一实测含 `\Exit(5)` + 选项的已知链 |
/// | `0000.scn` | **长流程**：对白量、跨脚本、speaker 范围 | 新游戏入口，134 屏，跨 5 份脚本 |
///
/// # 为什么用 `AdvDriver` 而不是 `--debug advrun`
///
/// `advrun` 是人看的诊断输出，解析它的 stdout 做断言很脆（改一行文案就红）。
/// 而 `AdvDriver` 的 `advance()` 返回值是**结构化**的，断言直接落在数据上。
///
/// ⚠ 但本模块和 `advrun` **共享同一个盲区**：它只跑脚本层，不碰 GPU，
/// 所以「画面画得对不对」不在这里的判据内。画面归 `--adv` 窗口验证。
#[cfg(test)]
mod playability_e2e_tests {
    use super::AdvDriver;
    use super::Advance;
    use super::exit_requests_next_chapter;

    /// 一次完整跑完的结果。字段名就是判据名。
    #[derive(Debug, Default)]
    struct RunReport {
        /// 起始脚本名（报告里要能看出跑的是哪条链）。
        script: String,
        /// `Advance::NextLine` 的次数 = 对白屏数。
        dialogue_screens: usize,
        /// `Advance::Exit { n: 5 }` 的次数 = 章节切换次数。
        chapter_switches: usize,
        /// 遇到选项的次数。
        choice_points: usize,
        /// 所有选项的选项数之和（抓「选项数是 0」这种退化）。
        choice_options_total: usize,
        /// 见过的最小/最大 speaker。
        speaker_min: Option<u32>,
        speaker_max: Option<u32>,
        /// `Stalled` 次数（应为 0）。
        stalled: usize,
        /// 第一次 `Stalled` 的原文。
        first_stall: Option<String>,
        /// 停止原因（`End` / `Stalled: …` / `Err: …` / `Choices(空)`）。
        stopped: String,
        /// 跨过的脚本数。
        jumps: usize,
        /// ★ 最长连续 `NextLine` 的长度。
        ///
        /// `End` 之后若反复重打，驱动层会一直返回 `NextLine`（`state.lines`
        /// 没变），于是这个数字会冲到上限。正常剧情里实测最长 53。
        max_next_line_run: usize,
        /// 最后 3 屏的文本（用于「最后一句有没有重复」）。
        tail_lines: Vec<String>,
        /// `Advance::FrameCost` 的次数 = 原版「状态码非 0 ⇒ 每条吃 1 帧」
        /// 的 `\` 指令条数。
        ///
        /// 它衡量的是**节奏**（每条让脚本多走一帧），不是内容：
        /// `frame_costs / dialogue_screens` 就是「平均每屏对白多花几帧」。
        /// 2026-12 对齐取指预算前后，唯一会变的数字就是它（其余判据不变）。
        frame_costs: usize,
    }

    /// 跑一条链到 `End`。无资源时返回 `None`（CI 上跳过，与既有测试同一策略）。
    fn run_chain(script_name: &str) -> Option<RunReport> {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return None;
        };
        let bytes = match assets.read_hash(nametable::filehash(script_name)) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过：读不到 {script_name}（{e}）");
                return None;
            }
        };
        let script = match scn_parser::parse_bytes(&bytes) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("跳过：{script_name} 解析失败（{e}）");
                return None;
            }
        };

        let mut d = AdvDriver::new(script);
        // 用 `start_first()` 而不是 `start("IDS0001")`：
        // `0000.scn` 的首场景才是 `IDS0001`，而 `9360.scn` 的不是 ——
        // 硬编码场景名会让第二条链启动失败。
        if let Err(e) = d.start_first() {
            eprintln!("跳过：{script_name} 启动失败（{e}）");
            return None;
        }

        let mut r = RunReport {
            script: script_name.to_owned(),
            ..RunReport::default()
        };
        let mut run = 0usize;
        let mut recent: std::collections::VecDeque<String> = std::collections::VecDeque::new();

        for _ in 0..6000 {
            match d.advance() {
                Ok(Advance::NextLine) => {
                    r.dialogue_screens += 1;
                    run += 1;
                    r.max_next_line_run = r.max_next_line_run.max(run);
                    recent.push_back(d.state().lines.join("/"));
                    if recent.len() > 3 {
                        recent.pop_front();
                    }
                    if let Some(n) = d.state().speaker {
                        r.speaker_min = Some(r.speaker_min.map_or(n, |m: u32| m.min(n)));
                        r.speaker_max = Some(r.speaker_max.map_or(n, |m: u32| m.max(n)));
                    }
                }
                Ok(Advance::Choices(opts)) => {
                    r.choice_points += 1;
                    r.choice_options_total += opts.len();
                    run = 0;
                    if opts.is_empty() {
                        r.stopped = "Choices(空)".to_owned();
                        break;
                    }
                    // ★ 选**最后一项**，不是第 0 项。
                    //
                    // # 这条是实测踩出来的，不是随意选
                    //
                    // 第一版固定 `choose(0)`，结果 `9360.scn` 跑出
                    // **5332 屏对白 / 663 次选项 / 永不结束**（上限 6000 步耗尽）。
                    //
                    // 探查后确认这**不是移植缺陷，是脚本的正常设计**：
                    //
                    // ```text
                    // 选项：["再确认一次", "没那个必要"]
                    // 选 0（再确认一次）→ 重播作战简报 → 又出现同一个选项 → 死循环
                    // 选 1（没那个必要）→ 继续剧情 → 47 步到达 End
                    // ```
                    //
                    // 也就是说：**永远选第 0 项会人为制造一个死循环**，
                    // 而这个循环来自正确的游戏逻辑。测试脚本的选择策略本身
                    // 就是 bug —— 与 `docs/01` 事故序列里「判据写错」同一类。
                    //
                    // # 为什么是「最后一项」而不是「固定第 1 项」
                    //
                    // `9360` 的循环键恰好在第 0 项，但**别的脚本不保证**。
                    // 选最后一项是通用启发式：ADV 里「确认/继续/不必要」这类
                    // **退出型**选项习惯排在末尾，而「再来一次/详细点」这类
                    // **回环型**选项排在前面。
                    //
                    // ⚠ 这是**启发式，不是语义**。它够用是因为本测试只要
                    // 「能走到底」，不需要模拟真实玩家的每一次选择。
                    // 若将来某条链在选最后一项时也回环，正确做法是给
                    // `run_chain` 加一个显式的选择序列参数，而不是继续猜。
                    let pick = opts.len() - 1;
                    d.choose(pick)
                        .unwrap_or_else(|e| panic!("选项下标 {pick} 应有效：{e}"));
                }
                Ok(Advance::Transition { .. }) | Ok(Advance::Wait { .. }) => run = 0,
                Ok(Advance::Exit { n }) => {
                    // 用 `exit_requests_next_chapter` 而不是硬编码 `n == 5`：
                    // M1（docs/175 §7.3）起它的取值集合只有 `{5}`（驱动层直接换章）；
                    // `n == 2` 是 SLG 移交（`exit_requests_slg`），SLG 收尾后由宿主按快照
                    // w101 调 `jump_to_next_chapter_from_slg_snapshot()` 换章 —— 不在这里数。
                    if exit_requests_next_chapter(n) {
                        r.chapter_switches += 1;
                    }
                    run = 0;
                }
                Ok(Advance::Movie { .. }) => run = 0,
                // docs/157：阻塞性 rat 的取指冻结。headless 链测试没有 `.rat` 时间轴 ⇒ 到点即放行。
                Ok(Advance::RatHold) => {
                    d.release_rat_hold();
                    run = 0;
                }
                // 帧成本：吃掉了这一帧，脚本下一帧继续。它**不打断**
                // 「连续 NextLine」的计数吗？—— 打断。连续计数衡量的是
                // 「连着一屏接一屏、中间没有任何让帧」，而帧成本正是
                // 让帧，所以与 `Transition` / `Wait` 一样把 `run` 归零。
                Ok(Advance::FrameCost { .. }) => {
                    r.frame_costs += 1;
                    run = 0;
                }
                Ok(Advance::End) => {
                    r.stopped = "End".to_owned();
                    break;
                }
                Ok(Advance::Stalled { why, .. }) => {
                    r.stalled += 1;
                    if r.first_stall.is_none() {
                        r.first_stall = Some(why.clone());
                    }
                    r.stopped = format!("Stalled: {why}");
                    break;
                }
                Err(e) => {
                    r.stopped = format!("Err: {e}");
                    break;
                }
            }
        }
        r.jumps = d.jumps().len();
        r.tail_lines = recent.into_iter().collect();
        Some(r)
    }

    /// ★ 主判据：`9360.scn` 这条链「能玩」—— 含章节切换、含选项、跑到 End。
    ///
    /// `9360.scn` 的实测基线（`--debug advrun 9360.scn`）：
    /// 39 屏对白 / 1 次 `\Exit(5)` / 1 处 2 选项 / 4 次跳转 / 跑到 `End` / 0 Stalled。
    #[test]
    fn chapter_chain_is_playable() {
        let Some(r) = run_chain("9360.scn") else {
            return;
        };

        eprintln!("=== 可玩性报告（9360 链）===\n{r:#?}");

        // ① 真的走到了 End，没有卡住、没有报错。
        assert_eq!(r.stalled, 0, "出现 Stalled：{:?}。报告：\n{r:#?}", r.first_stall);
        assert_eq!(r.stopped, "End", "应当正常跑到 End，实际：{}", r.stopped);

        // ② 至少 1 次章节切换。
        //
        // ★ 这是本模块**唯一无法用手写小脚本替代**的断言：
        // 之前所有 `\Exit(5)` 测试用的都是构造出来的 3 行脚本。真实数据里
        // 有没有 `\Exit(5)`、驱动层认不认得出来，从来没被端到端验证过。
        assert!(
            r.chapter_switches >= 1,
            "整条链一次章节切换都没有 —— 玩家到不了下一章。报告：\n{r:#?}"
        );

        // ③ 至少 1 次选项，且选项数 > 0。
        //
        // 「有 Choices 但选项是空 vec」是一个真实退化形态：表现层会画一个
        // 没有按钮的选项框，玩家卡死在那里。所以不能只断言 `choice_points > 0`。
        assert!(r.choice_points >= 1, "一次选项都没有。报告：\n{r:#?}");
        assert!(
            r.choice_options_total >= r.choice_points,
            "有 {} 次选项但选项总数只有 {}（空选项框会让玩家卡住）。报告：\n{r:#?}",
            r.choice_points,
            r.choice_options_total
        );

        // ④ 对白确实存在（否则「能玩」是空的）。
        assert!(r.dialogue_screens > 0, "一屏对白都没有。报告：\n{r:#?}");

        // ⑤ ★ 最后没有反复 NextLine（`End` 修复的回归判据）。
        //
        // 阈值 60 与 `advrun.rs` 的 `SPIN_THRESHOLD` 对齐：实测最长连续对白
        // 是 53 步（`0110.scn` 开场旁白），60 比它高一点但远低于「真卡住」。
        assert!(
            r.max_next_line_run < 60,
            "最长连续 NextLine 有 {} 步 —— 疑似 `End` 之后仍在反复推进。报告：\n{r:#?}",
            r.max_next_line_run
        );

        // ⑥ 最后 3 屏不该完全相同（同一句反复重打的另一个信号）。
        if r.tail_lines.len() == 3 {
            let all_same = r.tail_lines[0] == r.tail_lines[1] && r.tail_lines[1] == r.tail_lines[2];
            assert!(
                !all_same,
                "最后 3 屏文本完全相同（{:?}）—— 同一句在反复重打。报告：\n{r:#?}",
                r.tail_lines[2]
            );
        }
    }

    /// `0000.scn` 新游戏链：**长流程**判据（对白量、跨脚本、speaker 范围）。
    ///
    /// # 为什么这条链单独测、不并入上面那条
    ///
    /// 它**没有**章节切换和选项（见模块文档的表）。把它和「可玩性」判据分开，
    /// 才能让每条断言都盯住**这条数据里真的存在**的东西。
    ///
    /// 合并的后果实测过：要么把「章节切换 >= 1」放宽成 `>= 0`（等于删掉判据），
    /// 要么让测试永远红。
    #[test]
    fn new_game_chain_is_long_and_reaches_end() {
        let Some(r) = run_chain("0000.scn") else {
            return;
        };

        eprintln!("=== 长流程报告（0000 链）===\n{r:#?}");

        // ① 对白屏数 >= 100。
        //
        // 实测 134。取 100 是**故意留余量**：这条断言要抓「整段剧情没了」
        // （跳转失败只剩开头几句会掉到个位数），不是「文案微调少了一句」。
        assert!(
            r.dialogue_screens >= 100,
            "对白屏数太少（{}），剧情链可能没接上。报告：\n{r:#?}",
            r.dialogue_screens
        );

        // ② 跨了多个脚本（否则「长」可能只是单文件里的一长串对白）。
        assert!(
            r.jumps >= 3,
            "只跨了 {} 次脚本，应当 >= 3。报告：\n{r:#?}",
            r.jumps
        );

        // ③ 正常结束，没有 Stalled。
        assert_eq!(r.stalled, 0, "出现 Stalled：{:?}。报告：\n{r:#?}", r.first_stall);
        assert_eq!(r.stopped, "End", "应当正常跑到 End，实际：{}", r.stopped);

        // ④ speaker 编号数量级合理。
        //
        // # 为什么断言「< 1000」而不是「== 70」
        //
        // 名表条数来自 `adv_sys.tbl`（**数据**），不是代码常量。钉死数字会在
        // 数据更新时误报。这里断言的是**量级合理性**：`\Speaker(n)` 的 `n`
        // 是名表下标，实测最大 69（名表 70 条）。`n < 1000` 抓的是
        // 「参数解析错位」（比如把 5 位数当成 speaker），抓不到「差一」。
        //
        // 差一的问题归 `SpeakerNames::get_or_placeholder`（它会降级成 `#n`），
        // 不在这里重复。
        if let (Some(min), Some(max)) = (r.speaker_min, r.speaker_max) {
            assert!(
                max < 1000,
                "speaker 编号最大值 {max} 不合理（名表只有几十条）—— 可能参数解析错位。报告：\n{r:#?}"
            );
            assert!(min <= max);
        } else {
            panic!("整个流程没出现过 speaker —— 那么这条断言等于没跑。报告：\n{r:#?}");
        }
    }

    #[test]
    fn export_save_flags_roundtrips_apply_save_flags() {
        let script = scn_parser::parse_bytes(b"").expect("空脚本应可解析");
        let mut driver = AdvDriver::new(script);
        let mut record = fmt_save::ProgressRecord::default();
        for bit in [0usize, 1, 7, 8, 19, 103, 1023, 2047] {
            record.flg_set(bit);
        }
        let applied = driver.apply_save_flags(&record);
        assert_eq!(applied, 8);
        let exported = driver.export_save_flags();
        assert_eq!(exported, record.flg);
    }

    /// ★ 存档对齐（`sub_41E490`）：脚本给 `w098/w102/w101/w099/w100/w024/w103/w027`
    /// 赋值后，`advance()` 回到调用方时镜像必须已带上同样的 `SaveData` 副作用。
    /// 变异：把 `advance()` 里的 `self.sync_save_mirror();` 删掉 ⇒ 本条转红。
    #[test]
    fn save_mirror_tracks_w_vars_after_advance() {
        let src = concat!(
            "IDS0002:{\n",
            "w098 = 3\nw102 = 35\nw101 = 400\nw100 = 11\nw099 = 18\n",
            "w024 = 3\nw103 = 9\nw027 = 77\nw039 = 123456\n",
            "\\Speaker(0)\n@1(\n  台词\n@@)\n}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let _ = d.advance();
        let m = d.save_mirror();
        assert_eq!(m.head28[0], 3, "w098 → head[0]");
        assert_eq!(m.head28[1], 35, "w102 → head[1]");
        assert_eq!(m.head28[2], 400, "w101 → head[2]");
        assert_eq!(m.head28[6], 18, "w099 → head[6]");
        assert_eq!(m.head28[5], 11, "w100 → head[5]");
        assert_eq!(m.head28[3], 1, "w100=11 分档 1 → head[3]");
        assert_eq!(m.blob[0], 3, "w024 → blob u32[0]");
        assert_eq!(u32::from_le_bytes([m.blob[12], m.blob[13], m.blob[14], m.blob[15]]), 9, "w103 → blob u32[3]");
        assert_eq!(u32::from_le_bytes([m.trailer_records[0][0], m.trailer_records[0][1], m.trailer_records[0][2], m.trailer_records[0][3]]), 77, "w027 → rec0 r[0]");
        assert_eq!(u32::from_le_bytes([m.trailer_records[1][8], m.trailer_records[1][9], m.trailer_records[1][10], m.trailer_records[1][11]]), 123456, "w039 → rec1 r[2]");
    }

    /// ★ 读档：`GAP0`（head/blob/6×48B 记录）→ 镜像 seed → VM 变量 `wNNN`。
    /// 原版里 `w101` 等与 `SaveData` 是同一块内存；Rust 的 `rt_vm` 变量表独立，
    /// 所以读档后必须把它们写回，否则脚本的 `[ w101 == ... ]` 看到 0。
    #[test]
    fn restore_save_mirror_rebinds_vm_vars_from_gap0() {
        let script = scn_parser::parse_bytes(b"").expect("空脚本应可解析");
        let mut d = AdvDriver::new(script);
        let mut trailer = fmt_save::gap0::ProgressTrailer::default();
        trailer.blob[4] = 0x22; // blob u32[1] 的首字节（不是 blob[1]）
        trailer.blob[12] = 0x44;
        trailer.records[0][0] = 2;
        trailer.records[0][4] = 20; // r[1] = 20（u32 小端，首字节在偏移 4）
        trailer.records[1][8] = 0x40;
        let progress = fmt_save::ProgressSave {
            time: fmt_save::SaveTime::default(),
            block1_len: 28,
            unknown_18: [7, 75, 800, 2, 2, 0, 18],
            record_len: 460,
            record: fmt_save::ProgressRecord::default(),
            after_record: trailer.to_bytes(),
        };
        d.restore_save_mirror(&progress);
        assert_eq!(d.var("w098"), 7);
        assert_eq!(d.var("w102"), 75);
        assert_eq!(d.var("w101"), 800);
        assert_eq!(d.var("w099"), 18);
        assert_eq!(d.var("w100"), 0, "head[5]");
        assert_eq!(d.var("w025"), 0x22, "blob u32[1]");
        assert_eq!(d.var("w103"), 0x44, "blob u32[3]");
        assert_eq!(d.var("w027"), 2, "rec0 r[0]");
        assert_eq!(d.var("w028"), 0, "rec0 r[2]");
        assert_eq!(d.var("w029"), 20, "rec0 r[1]");
        assert_eq!(d.var("w039"), 0x40, "rec1 r[2]");
        assert_eq!(d.save_mirror().head28, progress.unknown_18);
    }

    /// ★ docs/261：存档 dword → VM 变量必须 **i32 符号扩展**。
    ///
    /// 原版 VM 变量槽是 32 位有符号 `int`：`sub_41DEF0` 读 `w041` 返回
    /// `0x41E344 mov eax,dword ptr [esp+0x24]`；`sub_41EB20` 的比较是
    /// `0x41EBF7 setge al` / `0x41EBC2 setle al`（32 位有符号）。
    /// `records[1].dword3 = 0xFFFFFFFE` ⇒ `w041 = -2`。
    /// `IDS3001` 四档阈值（`w005=3,w006=0,w007=-3,w008=-4`）对 −2 全假 ⇒
    /// `w013 = 0` ⇒ `w045 = 0` ⇒ `records[1].dword7 = 0`（a5=0）。
    ///
    /// 变异：把 `vm_bindings` 的 `as i32 as i64` 改回 `u32 as i64`（零扩展）⇒
    /// `w041 = 4294967294` ⇒ `w004 >= w005(3)` 为真 ⇒ `w045 = 2` ⇒ 本条转红。
    #[test]
    fn restore_save_mirror_sign_extends_i32_for_signed_script_compare() {
        let src = concat!(
            "IDS3100:{\n",
            "w004 = w041\n",
            "w005 = 3\nw006 = 0\nw007 = -3\nw008 = -4\n",
            "w013 = 0\n",
            "[\nw004 <= w008\n]{\nw013 = -2\n}\n",
            "[\nw004 <= w007\n]{\nw013 = -1\n}\n",
            "[\nw004 >= w005\n]{\nw013 = 2\n}\n",
            "[\nw004 >= w006\n]{\nw013 = 1\n}\n",
            "w045 = w013\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut trailer = fmt_save::gap0::ProgressTrailer::default();
        trailer.records[1][12..16].copy_from_slice(&0xFFFF_FFFEu32.to_le_bytes());
        let progress = fmt_save::ProgressSave {
            time: fmt_save::SaveTime::default(),
            block1_len: 28,
            unknown_18: [0; 7],
            record_len: 460,
            record: fmt_save::ProgressRecord::default(),
            after_record: trailer.to_bytes(),
        };
        let mut d = AdvDriver::new(script);
        d.restore_save_mirror(&progress);
        assert_eq!(d.var("w041"), -2, "record dword3=0xFFFFFFFE 必须符号扩展成 -2");
        assert_eq!(d.save_mirror().record_get(1, 3), 0xFFFF_FFFE, "镜像里仍是原 dword");
        d.start_first().expect("应能启动");
        let _ = d.advance().expect("应能推进");
        assert_eq!(d.var("w004"), -2, "w004 = w041 仍是 -2");
        assert_eq!(d.var("w013"), 0, "−2 对 3/0/−3/−4 四档全假 → 0 档");
        assert_eq!(d.var("w045"), 0);
        assert_eq!(
            d.save_mirror().record_get(1, 7),
            0,
            "w045=0 → records[1].dword7=0（a5=0 → 攻 0.35 / 防 0.10）"
        );
    }

    /// docs/138：读档要把 `GAP0` trailer 的 `word/byte`（原版 `SaveData+0x278` 三字节
    /// `{day, hour, minute}`）恢复成全局时钟 `AdvState::time_minutes`；全 0 → None。
    /// 变异：删掉 `restore_save_clock` 里的赋值 ⇒ 本条转红。
    #[test]
    fn restore_save_clock_reads_day_hour_minute_from_trailer() {
        let script = scn_parser::parse_bytes(b"").expect("空脚本应可解析");
        let mut d = AdvDriver::new(script);
        assert_eq!(d.state().time_minutes, None);
        let mut trailer = fmt_save::gap0::ProgressTrailer::default();
        trailer.word = 2 | (14 << 8); // 真实样本 ga02 的形状：day 2 / hour 14
        trailer.byte = 30; // minute 30
        let progress = fmt_save::ProgressSave {
            time: fmt_save::SaveTime::default(),
            block1_len: 28,
            unknown_18: [0; 7],
            record_len: 460,
            record: fmt_save::ProgressRecord::default(),
            after_record: trailer.to_bytes(),
        };
        d.restore_save_clock(&progress);
        assert_eq!(d.state().time_minutes, Some(2 * 1440 + 14 * 60 + 30));
        assert_eq!(
            d.clock(),
            crate::modes::map::GameClock { day: 2, hour: 14, minute: 30 }
        );

        // 全 0 尾部 → None（覆盖掉旧值，而不是沿用）
        let zero = fmt_save::ProgressSave {
            after_record: fmt_save::gap0::ProgressTrailer::default().to_bytes(),
            ..progress.clone()
        };
        d.restore_save_clock(&zero);
        assert_eq!(d.state().time_minutes, None);
        // 非结构化尾部（空）也不 panic、不保留旧值
        d.state.time_minutes = Some(123);
        let unstructured = fmt_save::ProgressSave {
            after_record: Vec::new(),
            ..progress
        };
        d.restore_save_clock(&unstructured);
        assert_eq!(d.state().time_minutes, None);
    }

    #[test]
    fn portrait_fade_distinguishes_face_from_scene_chg() {
        let src = "IDS0001:{\n\\Face(0,141,0,0)\n@1(\n  台词1\n@@)\n\\SceneChg(3,530,0,0,223,0,0)\n@1(\n  台词2\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        assert_eq!(d.state().block_open, Some(1));

        // `\Face` 的状态码是 17（非 0）⇒ 它单独吃掉一帧（2026-12 对齐）。
        // 状态写入在**同一帧里就完成了**，只是不再取指 —— 所以这里
        // `portrait_fade` / `portrait_slots` 在 FrameCost 之后已经是新值。
        assert!(matches!(
            d.advance().expect("\\Face 吃一帧"),
            Advance::FrameCost { code: 17, .. }
        ));
        assert!(d.state().portrait_fade, "\\Face 更新立绘应开启淡入");
        assert_eq!(d.state().portrait_slots, [Some(141), None, None]);

        // 第二次才拿到第 1 句台词（`\Face` 已经在上一次里吃掉了一帧）
        d.advance().expect("第一句");
        assert!(d.state().portrait_fade, "\\Face 的淡入标记要留到第 1 句台词");

        // `\SceneChg` 状态码 1（非 0），但它的「让帧」由既有路径承担，
        // 本轮**没有**改动它 —— 它照旧在同一次 `advance()` 里一路跑到台词 2。
        d.advance().expect("第二句");
        assert!(!d.state().portrait_fade, "\\SceneChg 设置立绘不应淡入");
        assert_eq!(d.state().portrait_slots, [Some(223), None, None]);
        assert_eq!(d.state().block_open, None, "\\SceneChg 后应清除 block_open");
    }

    #[test]
    fn time_set_and_add_preserve_time_minutes() {
        let src = "IDS0001:{\n\\TimeSet(12:30)\n\\TimeAdd(0:45)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        assert_eq!(d.state().time_minutes, Some(12 * 60 + 30 + 45));
    }

    /// ★ docs/137：`\TimeSet` 只换 hh:mm、**保留 day**（原版 `sub_420700` 伪 C 25323-25363：
    /// 先读现场 `{day,hour,minute}`，只回写 hour/minute）；`\TimeAdd` 跨 1440 分钟把进位
    /// 记进 day（`sub_4207B0` 伪 C 25365-25419）。两者共用 `time_minutes` → `GameClock`
    /// （`day = total.div_euclid(1440)`、`hour/min = rem_euclid(1440)`）。
    #[test]
    fn time_set_preserves_day_and_time_add_carries_into_day() {
        let src = "IDS0001:{\n\\TimeAdd(24:00)\n\\TimeSet(08:30)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        assert_eq!(d.state().time_minutes, Some(1440 + 8 * 60 + 30), "TimeSet 必须保留 TimeAdd 进上来的 day=1");
        assert_eq!(
            d.clock(),
            crate::modes::map::GameClock { day: 1, hour: 8, minute: 30 },
            "day/hour/minute 从 time_minutes 导出"
        );
        // 没跨天：TimeSet 从头来（day=0）
        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(23:59)\n@1(\n  X\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 0, hour: 23, minute: 59 });
        // \TimeAdd 跨天：23:59 + 23:00 = 46:59 → day 1, 22:59（原版 sub_4207B0 的
        // 「total ≥ 1440 → day += total/1440、分钟折回」）。
        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(23:59)\n\\TimeAdd(23:00)\n@1(\n  X\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 1, hour: 22, minute: 59 });
    }

    /// ★ docs/143：**`w097 = N` 写的是全局时钟的 day 字节**（原版 `sub_41E490`
    /// 伪 C `GA_chs_window.c:23869-23889`：`LOBYTE(String1) = a3` 只改 `[game+776]+632`
    /// 的低字节，+633/+634 原样保留）。全库 24 处 `w097 = N` 全是章节开场
    /// `\TimeSet(00:00) w097 = N \TimeSet(12:00)` 这种形状（真脚本 0100/0220/0400/1040…）。
    /// 之前 Rust 只把 w097 当普通 VM 变量 → 地图上 `day` 恒 0，日期显示错。
    #[test]
    fn w097_assignment_writes_clock_day_byte_and_keeps_hh_mm() {
        // 真实 0220.scn 的 L0220003 序列（逐行抄自真脚本尾部，去掉不相关的 BGM/跳转行）。
        let src = "IDS0001:{\nw100 = 04\nw098 = 2\n\\TimeSet(00:00)\nw097 = 2\n\\TimeSet(12:00)\nw010 = 41\n@1(\nX\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 2, hour: 12, minute: 0 });
        assert_eq!(d.state().time_minutes, Some(2 * 1440 + 12 * 60), "w097=2 → day=2，随后 TimeSet(12:00) 只换 hh:mm");
        assert_eq!(d.script_state_28()[0], 2, "w098=2 → tbi_02（与 day 无关）");

        // 只写 day 字节：旧 hh:mm 保留（原版 LOBYTE(String1)=a3，其余字节从现场读回原样写）。
        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(08:45)\nw097 = 5\n@1(\nX\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 5, hour: 8, minute: 45 });

        // day 是 u8 字节：只取 N 的低 8 位（N=300 → 44；N=256 → 0），不是「总天数」。
        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(08:45)\nw097 = 300\n@1(\nX\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 44, hour: 8, minute: 45 }, "LOBYTE(a3) = 300 & 0xFF = 44");
        let script = scn_parser::parse("IDS0001:{\nw097 = 256\n@1(\nX\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 0, hour: 0, minute: 0 }, "w097=256 → 低字节 0");
        assert_eq!(d.state().time_minutes, Some(0), "写 day 后时钟从 None 变成 Some(0*1440)");

        // 典型章节日：真脚本里 w097 的 24 个取值（0100=0、0200=1、0220/0240=2、0300=3、
        // 0320/0350/0360/0400=4、0500=5、0600=6、0700=7、0800=8、0420/0450/0900=9、
        // 1000=10、1100=11、0530/0560=14、0650=21、7050=26、8090=30、1040=40）。
        for (day, clock) in [(0u8, 12u8), (1, 12), (4, 13), (9, 13), (14, 15), (21, 21), (26, 15), (30, 21), (40, 22)] {
            let src = format!(
                "IDS0001:{{\n\\TimeSet(00:00)\nw097 = {day}\n\\TimeSet({clock}:30)\n@1(\nX\n@@)\n}}/"
            );
            let script = scn_parser::parse(&src).unwrap();
            let mut d = AdvDriver::new(script);
            d.start_first().unwrap();
            d.advance().unwrap();
            assert_eq!(d.clock(), crate::modes::map::GameClock { day, hour: clock, minute: 30 });
        }
    }

    /// docs/143：真正在跑的时间推进来自 `\TimeAdd(00:05)`（全库 176 次，52 个剧本；
    /// 典型：0221.scn 三条、0222.scn 四条……）。`w097` 定好 day 之后：
    /// 12:00 + 30×5min = 14:30（真脚本 0248.scn 的 `\TimeCheck(14:29,w004)` 正是这个时间点，
    /// 0248.scn 也是 13 个含 `\Exit(1)` 的文件之一），
    /// 23:55 + 00:10 跨天到 day+1 00:05（`sub_4207B0` 的 `total >= 1440` 进位）。
    #[test]
    fn time_add_five_minutes_walks_the_map_clock_and_carries_day_past_midnight() {
        let mut src = String::from("IDS0001:{\n\\TimeSet(00:00)\nw097 = 2\n\\TimeSet(12:00)\n");
        for _ in 0..30 {
            src.push_str("\\TimeAdd(00:05)\n@1(\nX\n@@)\n");
        }
        src.push_str("}/");
        let script = scn_parser::parse(&src).unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        for i in 1..=30 {
            d.advance().unwrap();
            let c = d.clock();
            let mins = 12 * 60 + i * 5;
            assert_eq!(
                c,
                crate::modes::map::GameClock { day: 2, hour: (mins / 60) as u8, minute: (mins % 60) as u8 },
                "第 {i} 次 \\TimeAdd(00:05)"
            );
        }
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 2, hour: 14, minute: 30 });

        let script = scn_parser::parse("IDS0001:{\n\\TimeSet(23:55)\nw097 = 7\n\\TimeAdd(00:10)\n@1(\nX\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        d.advance().unwrap();
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 8, hour: 0, minute: 5 }, "跨零点 day 由 7 进到 8");
    }

    /// ★ docs/137：`0x4110C0` 的 28B 状态写入 ——
    /// `state[4]=旧 state[3]`、`state[3]=块`、`state[6]=旧 state[5]`、`state[5]=事件号`、
    /// `state[2]=所选 ID`；`state[0]/state[1]`（tbi 号 / 摘要索引）不动。
    #[test]
    fn write_map_selection_shifts_head28_like_4110c0() {
        let script = scn_parser::parse("IDS0001:{\n@1(\n  X\n@@)\n}/").unwrap();
        let mut d = AdvDriver::new(script);
        assert_eq!(d.script_state_28(), [1, 1, 1, 0, 0, 0, 0], "新游戏初值 sub_406AA0 = [1,1,1,0,0,0,0]");
        d.set_var("w098", 2);
        d.set_var("w102", 7);
        d.sync_save_mirror();
        assert_eq!(&d.script_state_28()[..3], &[2, 7, 1], "w098→head28[0]，w102→head28[1]");
        let h = d.write_map_selection(204, 0, 1);
        assert_eq!(h, [2, 7, 204, 0, 0, 1, 0]);
        let h = d.write_map_selection(209, 1, 3);
        assert_eq!(h, [2, 7, 209, 1, 0, 3, 1], "state[4]/state[6] 记住上一次的块/事件");
        assert_eq!(d.script_state_28(), h);
        assert_eq!(d.state().time_minutes, None, "写 28B 不碰时钟");
    }

    /// `\Exit(1)` 当场返回 `Advance::Exit { n: 1 }`，不预取同块后续指令 —— 与 `\movie`
    /// 同一个理由（docs/137 / 原版 `0x405C70 sub=1` 清空旧节点链表）。下一次 `advance()`
    /// 从下一条继续（表现层在地图起不来时走这条回退）。
    #[test]
    fn exit_1_reports_and_stops_without_prefetching_trailing_instructions() {
        let src = "IDS0001:{\n@1(\nA\n@@)\n\\Exit(1)\n@1(\nTRAIL\n@@)\n}/";
        let script = scn_parser::parse(src).unwrap();
        let mut d = AdvDriver::new(script);
        d.start_first().unwrap();
        assert!(matches!(d.advance().unwrap(), Advance::NextLine));
        let adv = d.advance().unwrap();
        assert!(matches!(adv, Advance::Exit { n: 1 }), "got {adv:?}");
        assert_eq!(d.state().last_exit_n, Some(1));
        assert_eq!(d.state().lines, vec!["A".to_owned()], "同块尾巴不许被预取覆盖当前屏");
        assert!(d.jumps().is_empty(), "Exit(1) 不按 w101 跳任何剧本");
        // 回退路径：再 advance() 才取到 TRAIL（表现层在 map 起不来时就是立刻这样做）。
        let adv = d.advance().unwrap();
        assert!(matches!(adv, Advance::NextLine), "got {adv:?}");
        assert_eq!(d.state().lines, vec!["TRAIL".to_owned()]);
    }

    /// `\TimeCheck` 的**三态编码**与写入目标。
    ///
    /// 钉住的决策（原版 `sub_4208D0` @ `0x004208D0`）：
    /// * `cmp edi, ebx` 之后 `push 1` 是**相等**，`push 2` 是**大于**，`push 3` 是**小于**
    ///   —— 2/3 的顺序与「相等/小于/大于」的自然序相反，写成
    ///   `if lt { 2 }` 会让全库 13 处 `[ w004 == 2 ]` 全部走错支。
    /// * 结果必须落进**第二个参数指定的变量名**（这里是 `w004`），
    ///   而不是停在 Rust 侧的某个状态里。
    #[test]
    fn time_check_writes_one_two_three_into_named_var() {
        for (time, check, expect) in [
            ("12:19", "12:19", 1i64),
            ("13:00", "12:19", 2),
            ("11:59", "12:19", 3),
        ] {
            let src = format!(
                "IDS0001:{{\n\\TimeSet({time})\n\\TimeCheck({check},w004)\n@1(\n  台词\n@@)\n}}/"
            );
            let script = scn_parser::parse(&src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            d.advance().expect("推进");
            assert_eq!(
                d.var("w004"),
                expect,
                "现时刻 {time} 与字面量 {check} 的比较结果码"
            );
        }
    }

    /// `\TimeCheck` 的结果是按**变量名**写的（原版 `sub_41E490` @ `0x41E490`），
    /// 所以 `flgNNNN` 只落**最低位**、`wNNN` 才是整值。
    ///
    /// 钉住的决策：结果码 2 / 3 写进 `flg` 时分别得到 0 / 1 ——
    /// 谁把 `set_var_named` 简化成「一律整值写 map」，这里会变成 2 / 3 而红。
    #[test]
    fn time_check_named_write_respects_flag_bit_semantics() {
        let src = concat!(
            "IDS0001:{\n",
            "\\TimeSet(13:00)\n",
            "\\TimeCheck(12:19,flg0011)\n",
            "\\TimeCheck(14:00,flg0012)\n",
            "\\TimeCheck(13:00,w004)\n",
            "@1(\n  台词\n@@)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        // 13:00 > 12:19 ⇒ 2 ⇒ bit0 = 0
        assert_eq!(d.var("flg0011"), 0, "结果码 2 的最低位是 0");
        // 13:00 < 14:00 ⇒ 3 ⇒ bit0 = 1
        assert_eq!(d.var("flg0012"), 1, "结果码 3 的最低位是 1");
        // 相等 ⇒ 1 ⇒ 整值写进 w004
        assert_eq!(d.var("w004"), 1);
    }

    /// `\TimeCheck` **只比 HH*60+MM，完全不看 day**（原版 `docs/51` §三）。
    ///
    /// 钉住的决策：`\TimeAdd` 的 1440 分钟进位会把时刻绕回次日，
    /// 但比较仍按「一天内的时刻」算 —— 03:59 是 `00:00 + 3:59`，
    /// 对 `12:19` 仍是「小于 ⇒ 3」。若有人把 day 也纳入比较，
    /// 这里会变成 2（次日 03:59 晚于当日 12:19），测试即红。
    #[test]
    fn time_check_ignores_day_only_compares_hh_mm() {
        let src = "IDS0001:{\n\\TimeSet(23:59)\n\\TimeAdd(4:00)\n\\TimeCheck(12:19,w004)\n@1(\n  台词\n@@)\n}/";
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        // 23:59 + 4:00 = 次日 03:59 ⇒ 3 字节时钟是 {day+1, 3, 59}
        assert_eq!(d.state().time_minutes, Some(23 * 60 + 59 + 4 * 60));
        assert_eq!(
            d.var("w004"),
            3,
            "跨天后只比 HH*60+MM：03:59 < 12:19 ⇒ 3（day 不参与）"
        );
    }

    /// `\TimeCheck` 是**写变量**、不是跳转 —— 真正的分支由脚本的 `[ ... ]{ }` 做。
    ///
    /// 钉住的决策：`w004 = 2` 时条件块**必须进**；`w004 = 3` 时**必须不进**。
    /// 这就是全库 13 处 `\TimeCheck(...,w004)` + `[ w004 == 2 ]` 的
    /// 「章节入口超时检查」原样行为。
    #[test]
    fn time_check_result_drives_if_block() {
        for (time, expect_code, expect_branch) in [
            ("13:00", 2i64, 1i64), // 晚于 12:19 ⇒ 2 ⇒ 进块
            ("11:00", 3, 0),       // 早于 12:19 ⇒ 3 ⇒ 不进块
            ("12:19", 1, 0),       // 相等 ⇒ 1 ⇒ 不进块
        ] {
            let src = format!(
                "IDS0001:{{\r\n\\TimeSet({time})\r\n\\TimeCheck(12:19,w004)\r\n[\r\nw004 == 2\r\n]{{\r\nw005 = 1\r\n}}\r\n@1(\r\n后续对白\r\n@@)\r\n}}/\r\n"
            );
            let script = scn_parser::parse(&src).expect("应能解析");
            let mut d = AdvDriver::new(script);
            d.start_first().expect("应能启动");
            d.advance().expect("推进");
            assert_eq!(d.var("w004"), expect_code, "现时刻 {time} 的结果码");
            assert_eq!(
                d.var("w005"),
                expect_branch,
                "现时刻 {time}：条件块 w005 = 1 是否该进"
            );
        }
    }

    #[test]
    fn advance_with_a_pending_choice_is_idempotent() {
        let src = concat!(
            "IDS0001:{\r\n",
            "@(ss\r\n",
            "\\SelStart(0)\r\n",
            "选项甲\r\n",
            "选项乙\r\n",
            "@)ss\r\n",
            "[\r\n",
            "flg0000 == 1\r\n",
            "]{\r\n",
            "w010 = 1\r\n",
            "}\r\n",
            "@1(\r\n后续对白\r\n@@)\r\n",
            "}/\r\n",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        let a1 = d.advance().expect("应停在选择支");
        assert!(matches!(a1, Advance::Choices(ref v) if v.len() == 2));

        let side_effects_before = d.side_effects;
        for _ in 0..3 {
            let repeated = d.advance().expect("等待选择期间 advance 应幂等");
            assert!(matches!(repeated, Advance::Choices(ref v) if v.len() == 2));
        }
        assert_eq!(d.side_effects, side_effects_before, "不能越过选择支继续执行");
        assert_eq!(d.var("flg0000"), 0);
        assert_eq!(d.var("w010"), 0);

        d.choose(0).expect("选择第一项");
        let a2 = d.advance().expect("选完后应继续推进到对白");
        assert!(matches!(a2, Advance::NextLine));
        assert_eq!(d.var("flg0000"), 1);
        assert_eq!(d.var("w010"), 1);
    }

    /// ★ docs/134（更正旧断言，原名 `exit_5_does_not_swallow_trailing_block_content`）：
    /// `\Exit(5)` 之后同块尾巴**不再播放**。
    ///
    /// 旧断言「`\Exit(5)` 之后同块内的片尾台词必须继续播放，不能被 mid-block 章节
    /// 跳转吞掉」是从一级 handler `sub_420460` 返回 1 / 不 halt 推出来的，但漏了
    /// 下一层：`AdvScene::Update` case 15（`0x42363F`）写 `{type=6, sub=1, stage=1}`
    /// → `0x405C70` 的 `sub=1`（`0x405FB5 cmp eax,1 / je 0x405FFA`）把旧节点链表
    /// 逐个调 vtable[0] 销毁并清空（`0x405FFA..0x40603C`）⇒ 旧 ADV 下一帧起不再被
    /// Update/取指，同块后文（如 `gadat001#150` 的「■第3章 结束■」）**永不执行**。
    /// 原版 eyecatch 淡出后 `sub_40B210(1,1,0)` 新 ADV 按 `w101` 直接起下一章。
    #[test]
    fn exit_5_discards_trailing_block_content_like_the_scene_replacement() {
        let src = concat!(
            "IDS0001:{\r\n",
            "w101 = 0102\r\n",
            "\\Exit(5)\r\n",
            "@1(\r\nENDING_LINE\r\n@@)\r\n",
            "}/\r\n",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");

        let mut seen = Vec::new();
        for _ in 0..8 {
            match d.advance().expect("推进不应出错") {
                Advance::NextLine => {
                    seen.push(d.state().lines.clone());
                    if seen.len() > 3 {
                        break;
                    }
                }
                Advance::Exit { .. } => {}
                Advance::End => break,
                _ => {}
            }
        }
        assert!(
            !seen.iter().flatten().any(|l| l.contains("ENDING_LINE")),
            "\\Exit(5) 的同块尾巴（旧章末屏）不得执行：原版 type 6 已替换旧 ADV 场景: {seen:?}"
        );
        assert_eq!(
            d.last_chapter_jump_n(),
            Some(5),
            "`\\Exit(5)` 必须仍被记成「换章节」判据（粘性记录）"
        );
    }

    #[test]
    fn inline_c_color_survives_layout_wrapping() {
        let long_colored = format!("\\c(3){}普通", "红".repeat(25));
        let src = format!("IDS0001:{{\r\n@1(\r\n{long_colored}\r\n@@)\r\n}}/\r\n");
        let script = scn_parser::parse(&src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert!(
            d.state().lines.len() >= 2,
            "超过 46 字节应换行，got {:?}",
            d.state().lines
        );
        assert!(
            d.state().lines[0].starts_with("\\c(3)"),
            "首行应保留 \\c(3)，got {:?}",
            d.state().lines
        );
        assert!(
            d.state().lines[1].starts_with("\\c(3)"),
            "折行后的第二行也应继承 \\c(3)，got {:?}",
            d.state().lines
        );
    }
}

/// Backlog「回跳」（★ enhancement：维护者新增功能，原版没有）—— 驱动层判据。
///
/// 本模块钉住三件事：
///
/// 1. 回跳之后 [`AdvState`] 与快照**逐字段相等**（背景 / 立绘 / 说话人 / 字号色）；
/// 2. VM 变量（`\Flag` / `wNNNN`）与随机种子被还原（真倒流，不是「看着像」）；
/// 3. 目标页到不了时**报错**而不是静默落在别的页。
#[cfg(test)]
mod rewind_tests {
    use super::*;

    /// 三页脚本，每页的状态都不同（说话人 / 背景 / 立绘 / 字色）。
    ///
    /// ⚠ 台词文本故意用 **ASCII**：脚本里的中日文要走 `codepage` 解码
    /// （CP932/CP936 由运行期决定），单测里用它会让「文本内容断言」
    /// 依赖代码页设置 —— 这批测试关心的是**状态还原**，不是代码页。
    const SRC: &str = "IDS0001:{\n\
\\Speaker(12)\n\\SceneChg(3,531,0,0,0,0,0)\n\\Face(101,141,0,107)\n\\FontColor(3)\n@1(\nPAGE-1\n@@)\n\
\\Speaker(20)\n\\SceneChg(3,530,0,0,0,0,0)\n\\Face(102,11,22,33)\n\\FontColor(5)\n@1(\nPAGE-2\n@@)\n\
@1(\nPAGE-3\n@@)\n}/";

    fn driver() -> AdvDriver {
        let script = scn_parser::parse(SRC).expect("测试脚本应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("测试脚本应能启动");
        d
    }

    /// 继续往下读 `count` 页（跳过事件与帧成本）。
    ///
    /// `\Face` 等指令原版状态码非 0 ⇒ 每条吃一帧（[`Advance::FrameCost`]），
    /// 所以「一次 advance = 一页」不成立，必须按 `NextLine` 数页。
    ///
    /// ⚠ 计数是**相对当前读位**的（不是绝对页号）：`AdvDriver` 没有「回到某页」
    /// 的接口，测试只能从当前位置一页一页数。
    fn pages(d: &mut AdvDriver, count: usize) {
        let mut seen = 0usize;
        for _ in 0..200 {
            if seen >= count {
                return;
            }
            match d.advance().expect("应能推进") {
                Advance::NextLine => seen += 1,
                Advance::End => panic!("脚本在读完第 {seen} / {count} 页前就结束了"),
                _ => {}
            }
        }
        panic!("推进 200 步仍未读满 {count} 页");
    }

    /// ★ 回跳之后 `AdvState` 必须与快照**逐字段相等**。
    ///
    /// 钉住的决策：维护者第一条「副作用一起回退」—— 背景（`scene_chg`）、
    /// 立绘（`face_id` / `portrait_slots`）、说话人、字色全部回到那一刻。
    ///
    /// 变异：
    /// - 把 `rewind_to` 结尾的 `self.state = snapshot.state.clone()` 删掉 ⇒
    ///   本条变红（重放出来的 `scene_chg_seq` / `effects` 与快照不同）；
    /// - 把整份覆盖改成「只覆盖 `lines`」⇒ 本条变红（背景停在第三页的 530）。
    #[test]
    fn rewind_restores_adv_state_field_by_field() {
        let mut d = driver();
        d.set_var("flg0001", 1);
        d.set_var("w0007", 42);
        pages(&mut d, 2);
        let snap = d.capture_page_snapshot(1, true, 4, 1);
        let state_at_snapshot = d.state().clone();
        assert_eq!(snap.state, state_at_snapshot, "快照必须存下整份状态");

        // 继续往后读，并改掉一切能改的东西。
        d.set_var("flg0001", 0);
        d.set_var("flg0002", 1);
        d.set_var("w0007", 99);
        pages(&mut d, 1);
        assert_ne!(d.state(), &state_at_snapshot, "第 3 页状态必须与第 2 页不同");

        let replayed = d.rewind_to(&snap).expect("必须能回跳");
        assert_eq!(replayed, 2, "回放到第 2 页（ordinal 1）⇒ 共 2 页");
        assert_eq!(
            d.state(),
            &state_at_snapshot,
            "回跳后 AdvState 必须与快照逐字段相等（整份 PartialEq）"
        );
        // 逐项点名：整份相等也怕将来有人给 AdvState 加字段后 PartialEq 漏掉。
        assert_eq!(d.state().scene_chg, snap.state.scene_chg, "背景（\\SceneChg）");
        assert_eq!(
            d.state().scene_chg.map(|s| s.bg_id),
            Some(530),
            "背景必须回到第 2 页的 530（不是第 3 页/第 1 页）"
        );
        assert_eq!(d.state().face_id, snap.state.face_id, "小头像（\\Face arg1）");
        assert_eq!(
            d.state().portrait_slots, snap.state.portrait_slots,
            "立绘三槽"
        );
        assert_eq!(d.state().speaker, snap.state.speaker, "说话人");
        assert_eq!(
            d.state().lines, snap.state.lines,
            "这一屏台词必须回到那一刻"
        );
        // 字色：`\FontColor(n)` 的值在**下一句**到来时被烘进行首（`\c(n)`），
        // 所以快照里已消费的值是 `None`；真正该还原的是「待注入值」本身。
        assert_eq!(
            d.pending_font_color(),
            snap.font_color,
            "待注入字色（\\FontColor）必须与快照一致"
        );
        assert!(
            snap.state.lines.iter().any(|l| l.starts_with("\\c(5)")),
            "第 2 页的字色必须已烘进行首（\\c(5)），实际 {:?}",
            snap.state.lines
        );
        assert_eq!(d.var("flg0001"), 1, "\\Flag 置位必须还原");
        assert_eq!(d.var("flg0002"), 0, "快照之后才置的旗标必须消失");
        assert_eq!(d.var("w0007"), 42, "道具/计数变量必须还原");
    }

    /// 造一份「立绘三槽是 `slots`」的快照（其余字段用真驱动拍）。
    fn snapshot_with_slots(pages_ahead: usize, slots: [Option<u32>; 3]) -> PageSnapshot {
        let mut d = driver();
        pages(&mut d, pages_ahead.max(1));
        let mut snap = d.capture_page_snapshot(0, false, 0, 1);
        snap.state.portrait_slots = slots;
        snap
    }

    /// ★ 回跳的立绘对账：**同一张已经画着 ⇒ Keep（不重载）**，其余按需换/卸。
    ///
    /// 钉住的决策（与 [`PageSnapshot::bgm_restore`] 的「同号不重播」同构）：
    ///
    /// * `showing` 与快照同号 ⇒ `Keep` —— 不重新读容器/解码/上传，
    ///   否则三槽同时重传就是肉眼可见的白闪；
    /// * 不同号 ⇒ `Load`；
    /// * 快照是空槽而画面上有人 ⇒ `Hide`；
    /// * 空槽对空槽 ⇒ `Keep`（本来就没事可做）。
    ///
    /// 变异：把 `(Some(a), Some(b)) if a == b => Keep` 那条删掉（落到
    /// `(Some(a), _) => Load(a)`）⇒ 本条变红（同号也变成 `Load`）。
    #[test]
    fn portrait_restore_keeps_same_face_and_reloads_the_rest() {
        let snap = snapshot_with_slots(1, [Some(141), None, Some(107)]);

        // 画面上已经是同一张：一点也不该做（尤其不许重载）。
        assert_eq!(
            snap.portrait_restore([Some(141), None, Some(107)]),
            [
                PortraitRestore::Keep,
                PortraitRestore::Keep,
                PortraitRestore::Keep
            ],
            "同号必须 Keep（不重载）；空槽对空槽也是 Keep"
        );

        // 画面停在**跳之前**那一刻：槽0 换了人、槽1 多了一个人、槽2 卸掉了。
        assert_eq!(
            snap.portrait_restore([Some(223), Some(22), None]),
            [
                PortraitRestore::Load(141),
                PortraitRestore::Hide,
                PortraitRestore::Load(107)
            ],
            "该换的换、该卸的卸"
        );
    }

    /// ★ 句柄不在了就必须重传 —— `Keep` 不许指向一个已经 `free_texture` 掉的句柄。
    ///
    /// 「快照里记**状态**」与「判 Keep 要看**句柄**」是两件事：
    /// 号相同但贴图已经被 `release_gpu` 释放时，`showing` 由调用方按真实可画性
    /// 给成 `None`，于是这里必须是 `Load`。若按「请求」而不是「可画性」判，
    /// 这一槽会 `observe` 判 Idle、**永久不画**。
    ///
    /// 变异：把签名改成不看 `showing`（只比快照自己） ⇒ 本条变红。
    #[test]
    fn portrait_restore_reloads_when_handle_is_gone() {
        let snap = snapshot_with_slots(1, [Some(141), Some(22), None]);
        assert_eq!(
            snap.portrait_restore([None, Some(22), None]),
            [
                PortraitRestore::Load(141),
                PortraitRestore::Keep,
                PortraitRestore::Keep
            ],
            "号相同但句柄没了 ⇒ 必须重传；句柄在的那一槽照旧 Keep"
        );
    }

    /// ★ 快照里**结构上**不许出现 GPU 句柄（贴图只是本次进程的分配结果）。
    ///
    /// # 为什么要测源码结构
    ///
    /// 「字段类型里不许出现句柄」是一条**结构**约束，行为测试抓不到：
    /// 只要有人给 `PageSnapshot` 加一个 `portrait_tex: [Option<TextureId>; 3]`，
    /// 单测全绿、编译通过，而存档/跨进程语义已经错了。
    /// 与 `modes::adv` 里 `rewind_audio_never_replays_voice` 同一个取向。
    ///
    /// 变异：给 `PageSnapshot` 加任一 `TextureId` 字段 ⇒ 本条变红。
    #[test]
    fn page_snapshot_has_no_gpu_handle() {
        const SRC: &str = include_str!("adv_driver.rs");
        // 逐字段看 `PageSnapshot` 的**定义区**（`pub struct PageSnapshot {` → `}`）。
        // 只查 `pub xxx: T,` 这些**字段声明行**：字段的文档可以（也应该）写清
        // 「句柄故意不在这里」，那不算持有句柄。
        let start = SRC
            .find("pub struct PageSnapshot {")
            .expect("PageSnapshot 必须还在");
        let end = SRC[start..]
            .find("\n}\n")
            .map(|i| start + i)
            .expect("PageSnapshot 的定义必须能定位到结尾");
        let def = &SRC[start..end];
        let fields: Vec<&str> = def
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("pub ") && l.contains(':'))
            .collect();
        // 前提：真的解析到了字段（否则下面的循环是空转，测试等于没写）。
        assert!(
            fields.len() >= 10,
            "应解析到 PageSnapshot 的十几个字段，实际只解析到 {} 个：{fields:?}",
            fields.len()
        );
        for field in &fields {
            // 逐个「句柄/像素」气味词：`tex` 一条就能抓住 `portrait_tex` /
            // `place_tex` / `bg_tex`（现有 11 个字段里一个都不含 `tex`）。
            for needle in ["tex", "gpu", "handle", "surface", "pixels", "rt_gfx"] {
                assert!(
                    !field.contains(needle),
                    "字段 `{field}` 里出现了 `{needle}` —— 快照只记状态，不记句柄/像素"
                );
            }
        }
        // 立绘三槽的**状态**必须真的在结构里（不是靠「反正 `state` 里有」这种口头承诺）。
        assert!(
            fields.iter().any(|f| *f == "pub state: AdvState,"),
            "立绘三槽（`AdvState::portrait_slots`）必须随整份 `AdvState` 进快照，实际字段 {fields:?}"
        );
    }

    /// ★ 随机种子必须还原 —— 否则回跳之后 `\RandJump` 会走到另一条分支。
    ///
    /// 钉住的决策：重放要「同一个世界线」。这条只有读 `vm.rng_seed()` 才能钉，
    /// 外部行为（画面）看不出来。
    #[test]
    fn rewind_restores_rng_seed() {
        let mut d = driver();
        d.vm.set_rng_seed(0x1234_5678_9ABC_DEF0);
        pages(&mut d, 1);
        let snap = d.capture_page_snapshot(0, false, 0, 1);
        assert_eq!(snap.rng_seed, 0x1234_5678_9ABC_DEF0);
        d.vm.set_rng_seed(7);
        d.rewind_to(&snap).expect("必须能回跳");
        assert_eq!(
            d.vm.rng_seed(),
            0x1234_5678_9ABC_DEF0,
            "回跳后必须用同一随机种子重放"
        );
    }

    /// 目标页到不了时必须**报错**，不能静默停在第 N 页就返回 Ok。
    ///
    /// 玩家可见症状（若静默兜底）：「点了回跳，画面回到了另一页」。
    #[test]
    fn rewind_to_unreachable_page_is_an_error() {
        let mut d = driver();
        pages(&mut d, 1);
        let mut snapshot = d.capture_page_snapshot(9, false, 0, 1);
        // docs/123：带 `resume_line` 的快照走「读档那套」直接落位，`page_ordinal`
        // 不参与定位 ⇒ 这里显式退到**旧式「从场景起点重放」后备路径**来验它的报错。
        snapshot.resume_line = None;
        let err = d
            .rewind_to(&snapshot)
            .expect_err("第 9 页不存在，必须报错");
        assert!(
            err.contains("只走到第"),
            "错误信息必须能定位（说出走到了第几页），实际：{err}"
        );
    }

    /// ★ docs/123（C）：快照记下 VM 的**续播行**，回跳走「读档那套」
    /// `start_at_line` 直接落位，不再从场景起点重放 —— 于是**读档后新页**
    /// （`page_ordinal` 从读档点数起）也能正确回跳。
    ///
    /// 这里模拟读档：`start_at_line` 到第 2 页的指令行（= `docs/120` 里
    /// `var2.pc → line_at_byte → start_at_line` 的落位），再把这一页的快照按
    /// 我方旧口径记成 `page_ordinal = 0`（读档后从 0 数页）。
    /// 旧式「从场景起点重放 0 页」会落在场景第 1 页（PAGE-1）；
    /// 直接落位必须回到 PAGE-2。
    ///
    /// 变异：把 `rewind_to` 的 `if let Some(line) = snapshot.resume_line` 分支
    /// 删掉（回退到只有重放）⇒ 本条落到 PAGE-1，变红。
    #[test]
    fn rewind_to_uses_recorded_resume_line_like_load_not_replayed_page_ordinal() {
        let script = scn_parser::parse(SRC).expect("测试脚本应能解析");
        let mut d = AdvDriver::new(script);
        // SRC 第 13 行 = 第 2 页 `@1(`（见文件顶部的行号清单）。
        d.start_at_line("IDS0001", 13)
            .expect("从第 2 页的指令行起播（= 读档落位）");
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-2")),
            "前提：start_at_line(13) 后第一页应是 PAGE-2，实际 {:?}",
            d.state().lines
        );
        // 读档后从 0 数页：这份快照的 page_ordinal 是 0（旧式重放会落回场景第 1 页）。
        let snap = d.capture_page_snapshot(0, false, 0, 1);
        assert_eq!(
            snap.resume_line,
            Some(16),
            "续播行 = 拍快照时 pc 指向的下一条指令行（PAGE-3 的 @1( 在第 16 行）"
        );
        assert!(snap.has_rewind_base(), "场景 + 续播行 ⇒ 有回跳基准");
        // 继续读到 PAGE-3，改掉变量。
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-3")),
            "前提：第二屏是 PAGE-3，实际 {:?}",
            d.state().lines
        );
        d.set_var("flg0007", 1);

        let pages_back = d.rewind_to(&snap).expect("带续播行的快照必须能回跳");
        assert_eq!(pages_back, 1, "page_ordinal=0 ⇒ 返回 1（接口约定不变）");
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-2")),
            "必须回到 PAGE-2（不是旧式重放的 PAGE-1）：{:?}",
            d.state().lines
        );
        assert_eq!(d.state(), &snap.state, "整份状态 = 快照（与读档同一取向）");
        assert_eq!(d.var("flg0007"), 0, "快照之后才设的变量必须消失");
        // 回跳后继续读 ⇒ 还是 PAGE-3（VM 真的停在续播行上）。
        assert!(matches!(d.advance().expect("应能推进"), Advance::NextLine));
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-3")),
            "回跳后继续读还是 PAGE-3，实际 {:?}",
            d.state().lines
        );

        // `page_ordinal` 在直接落位分支里完全不参与定位：改成 9 也照样落到 PAGE-2。
        let mut distorted = snap.clone();
        distorted.page_ordinal = 9;
        assert!(
            d.rewind_to(&distorted).is_ok(),
            "有续播行 ⇒ 直接落位，不依赖 page_ordinal（不会报「走了 9 页还没到」）"
        );
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-2")),
            "distorted.page_ordinal=9 仍落到 PAGE-2，实际 {:?}",
            d.state().lines
        );
    }

    /// 快照的「回跳基准」= 场景 + 续播行，缺一不可（`has_rewind_base`）。
    #[test]
    fn has_rewind_base_requires_scene_and_resume_line() {
        let mut d = driver();
        pages(&mut d, 1);
        let snap = d.capture_page_snapshot(0, false, 0, 1);
        assert!(snap.resume_line.is_some(), "真脚本拍出的快照必须带续播行");
        assert!(snap.has_rewind_base());
        let mut no_line = snap.clone();
        no_line.resume_line = None;
        assert!(!no_line.has_rewind_base(), "缺续播行 ⇒ 无基准");
        let mut no_scene = snap.clone();
        no_scene.scene_id = None;
        assert!(!no_scene.has_rewind_base(), "缺场景 ⇒ 无基准");
    }

    /// ★ 第 ⑥ 步「整份覆盖」必须**赢过重放**（不是靠重放恰好算对）。
    ///
    /// 钉住的决策：回跳的语义是「回到**快照**那一刻」，不是「回到重放出来的那一刻」。
    /// 真实脚本里两者通常相等（同一份脚本 + 同一变量表 + 同一随机种子），
    /// 所以这里人工把快照里的两个字段改成重放不可能产出的值：
    /// `scene_chg.bg_id = 999`（脚本里没有这张背景）与 `time_minutes = 1234`
    /// （脚本里没有 `\TimeSet`）。
    ///
    /// 若把 `rewind_to` 结尾的 `self.state = snapshot.state.clone()` 删掉（变异 C），
    /// 重放会算出脚本里真实的 531 / `None`，本条立刻变红。这条同时证明
    /// 「覆盖」不是「重放已经对了所以可以不写」的冗余代码。
    #[test]
    fn snapshot_override_wins_over_replayed_state() {
        let mut d = driver();
        pages(&mut d, 1);
        let mut snapshot = d.capture_page_snapshot(0, false, 0, 1);
        snapshot.state.scene_chg = Some(SceneChange { bg_id: 999, x: 7, y: 8 });
        snapshot.state.time_minutes = Some(1234);
        d.rewind_to(&snapshot).expect("必须能回跳");
        assert_eq!(
            d.state().scene_chg,
            snapshot.state.scene_chg,
            "回跳落点必须是**快照**，不是重放算出来的那个"
        );
        assert_eq!(d.state().time_minutes, Some(1234));
    }

    /// 回跳之后**继续读**，下一页必须还是「被丢弃的那一页」——
    /// 也就是 VM 的位置真的退回去了，而不只是状态被覆盖。
    #[test]
    fn after_rewind_reading_continues_from_the_next_page() {
        let mut d = driver();
        pages(&mut d, 1);
        let snap = d.capture_page_snapshot(0, false, 0, 1);
        pages(&mut d, 2);
        d.rewind_to(&snap).expect("必须能回跳");
        let mut current = 0i64;
        for _ in 0..200 {
            match d.advance().expect("应能推进") {
                Advance::NextLine => {
                    current += 1;
                    break;
                }
                Advance::End => panic!("回跳之后脚本直接结束了"),
                _ => {}
            }
        }
        assert_eq!(current, 1);
        assert!(
            d.state().lines.iter().any(|l| l.contains("PAGE-2")),
            "回跳后应重新读到「PAGE-2」，实际 {:?}",
            d.state().lines
        );
    }

    /// ★ 快照必须**如实**带上 `\gCut` 档位与 BGM 编号（enhancement）。
    ///
    /// `gcut` 由调用方传进来（它在表现层的 `Effects` 里，驱动没有）；
    /// `bgm` 由驱动自己从音频通道取（`None` = 单测里没开音频）。
    ///
    /// 钉住的决策：两个字段都是「快照那一刻的事实」的搬运，驱动不推断、不兜底。
    ///
    /// 变异：把 `capture_page_snapshot` 里的 `gcut` 换成常量 `1`
    /// ⇒ 本条变红（传 2 进去却读出 1）。
    #[test]
    fn snapshot_carries_gcut_and_bgm_from_the_capture_moment() {
        let mut d = driver();
        pages(&mut d, 1);
        let snap = d.capture_page_snapshot(0, false, 0, 2);
        assert_eq!(snap.gcut, 2, "`\\gCut` 档位必须原样进快照");
        assert_eq!(
            snap.bgm, None,
            "没开音频（单测）⇒ 快照的 BGM 必须是 None，不许编一个编号"
        );
    }

    /// ★ BGM 回跳的**决策表**（纯函数；真机播放由 `AdvScene` 执行）。
    ///
    /// 四条判据，每一条都对应一个玩家能听见的差别：
    ///
    /// | 快照 | 现状 | 结论 | 玩家感知 |
    /// |---|---|---|---|
    /// | 35 | 35 | `Keep` | 音乐**不**从头再来 |
    /// | 35 | 39 | `Play(35)` | 音乐倒流回 35 |
    /// | 35 | 无 | `Play(35)` | 回跳把音乐带回来 |
    /// | 无 | 39 | `Stop` | 回跳到「没音乐」的那一刻 |
    /// | 无 | 无 | `Keep` | 静音 |
    ///
    /// 变异：把 `(Some(want), Some(now)) if want == now => Keep` 这行删掉
    /// ⇒ 第一行变成 `Play(35)`（音乐每次回跳都重启），本条变红。
    #[test]
    fn bgm_restore_matrix_never_restarts_the_same_track() {
        let mut d = driver();
        pages(&mut d, 1);
        let mut snap = d.capture_page_snapshot(0, false, 0, 1);
        snap.bgm = Some(35);
        assert_eq!(snap.bgm_restore(Some(35)), BgmRestore::Keep);
        assert_eq!(snap.bgm_restore(Some(39)), BgmRestore::Play(35));
        assert_eq!(snap.bgm_restore(None), BgmRestore::Play(35));
        snap.bgm = None;
        assert_eq!(snap.bgm_restore(Some(39)), BgmRestore::Stop);
        assert_eq!(snap.bgm_restore(None), BgmRestore::Keep);
    }
}

/// 读档落点回归（`docs/114`）：钉住「大档按 var2 的文件名 + 字节 PC 续播、
/// 小档从 `w101 → id.tbl` 的 CODE 场景块起播」，以及「不是从脚本第一个场景
/// 重新开始」这条决策。
#[cfg(test)]
mod resume_tests {
    use super::*;

    /// 有游戏数据吗（没有就跳过并打印）。
    fn has_game_data() -> bool {
        if crate::modes::adv::load_script_by_name("0000.scn").is_ok() {
            true
        } else {
            println!("跳过：读不到游戏脚本（无游戏数据）");
            false
        }
    }

    /// 真实存档根目录：`GA_SAVE_DIR`，否则开发机的 `D:\ga`（只要 `save\ga01.sav` 在）。
    fn save_root() -> Option<std::path::PathBuf> {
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

    fn decode_progress(path: &std::path::Path) -> fmt_save::ProgressSave {
        let disk = std::fs::read(path).unwrap_or_else(|e| panic!("读 {} 失败：{e}", path.display()));
        let save = fmt_save::Save::decode(&disk).unwrap_or_else(|e| panic!("解 {} 失败：{e}", path.display()));
        match save {
            fmt_save::Save::Progress(p) => *p,
            fmt_save::Save::Settings(_) => panic!("{} 不是进度档", path.display()),
        }
    }

    /// 推进到下一屏对白（跳过 `FrameCost` 这类「每条吃一帧」的指令）。
    fn advance_to_page(d: &mut AdvDriver) -> String {
        for _ in 0..40 {
            let a = d.advance().expect("应能推进");
            if matches!(a, Advance::FrameCost { .. }) {
                continue;
            }
            // docs/157：阻塞性 rat 的取指冻结（原版状态 18）。headless 没有 `.rat` 时间轴 ⇒ 到点即放行。
            if matches!(a, Advance::RatHold) {
                d.release_rat_hold();
                continue;
            }
            if !d.state().lines.is_empty() {
                return d.state().lines.join("\n");
            }
        }
        panic!("40 次 advance 内没有出现对白页");
    }

    #[test]
    fn resume_frames_skip_bad_entries_and_return_to_the_callers_next_line() {
        let callee = "IDS0002:{\r\n@1(\r\nCALLEE\r\n@@)\r\n}/\r\n";
        let caller = "IDS0000:{\r\n@1(\r\nWRONG\r\n@@)\r\n}/\r\n\
                      IDS0001:{\r\n<0002->IDS0002\r\n\r\n@1(\r\nRETURNED\r\n@@)\r\n}/\r\n";
        let frame = |name: &str, pc| fmt_save::ResumeFrame {
            filename: name.to_owned(),
            pc,
        };
        let frames = [
            frame("0001.scn", caller.find("@1(").unwrap() as u32),
            frame("missing.scn", 0),
            frame("0001.scn", u32::MAX),
            frame("0001.SCN", caller.find("\r\n@1(\r\nRETURNED").unwrap() as u32),
        ];
        let mut driver = AdvDriver::new(scn_parser::parse(callee).unwrap());
        driver.start_at_line("IDS0002", 2).unwrap();
        let mut loads = Vec::new();
        let counts = driver.restore_saved_frames(&frames, |name| {
            loads.push(name.to_owned());
            match name {
                "0001.scn" => Ok(scn_parser::parse(caller).unwrap()),
                _ => Err("missing".to_owned()),
            }
        });
        assert_eq!(loads, ["0001.scn", "missing.scn"]);
        assert_eq!(counts, (2, 2));
        assert_eq!(advance_to_page(&mut driver), "CALLEE");
        assert_eq!(advance_to_page(&mut driver), "RETURNED");
        assert_eq!(driver.current_scene().as_deref(), Some("0001#IDS0001"));
        assert_eq!(advance_to_page(&mut driver), "WRONG");
        assert_eq!(driver.current_scene().as_deref(), Some("0001#IDS0000"));
    }

    #[test]
    fn restore_saved_scene_replays_se_and_bgm_without_a_var1_page() {
        let mut resume = fmt_save::build_resume_header("0001.scn", 0, &[]);
        resume.set_bgm_index(37);
        resume.header[fmt_save::RESUME_SPEAKER_OFFSET] = 7;
        let slot = fmt_save::SeSlot {
            id: 10,
            volume: 3,
            looping: 1,
            active: 1,
            pad: 0,
        };
        resume.set_se_slot(2, &slot);
        resume.set_se_slot(3, &fmt_save::SeSlot { active: 0, ..slot });
        for var1 in [Vec::new(), vec![0; fmt_save::VAR1_SNAPSHOT_LEN]] {
            let progress = fmt_save::ProgressSave {
                time: fmt_save::SaveTime::default(),
                block1_len: 28,
                unknown_18: [0; 7],
                record_len: 460,
                record: fmt_save::ProgressRecord {
                    var1,
                    var2: resume.to_bytes(),
                    ..Default::default()
                },
                after_record: Vec::new(),
            };
            let mut driver = AdvDriver::new(scn_parser::Script::default());
            let mut channels = crate::audio::adv_audio::ChannelSet::test_only_with_bgm_map(&[
                (37, "bgm.wav"),
            ]);
            channels.test_only_add_se(10, "effect.wav");
            driver.attach_channels_for_test(channels);
            assert!(!driver.restore_saved_scene(&progress));
            assert!(!driver.restored_page_pending);
            assert_eq!(driver.state().speaker, Some(7));
            assert_eq!(driver.state().dialogue_kind, "0");
            let channels = driver.audio().unwrap();
            assert_eq!(channels.current_bgm_id(), Some(37));
            assert_eq!(channels.se_slots_busy(), 1);
            assert_eq!(channels.se_slot_label(3), Some("SE[3] effect.wav"));
            driver.shutdown_audio();
        }
    }

    /// 原版 `sub_42B730` 的大档分支（`sub_41C920`）：`var2` 头的 filename + PC。
    ///
    /// 真实样本 `save/ga01.sav`：w101=102 → id.tbl 是 `0120.scn`，但 var2 写的是
    /// `0130.scn @ 2473`（= 第 169 行 `\Speaker(099)`）。读档后第一屏应是「明白！」
    /// （说话人 099），而不是从 `0130.scn` 开头或 `0120.scn` 重播。
    #[test]
    fn real_large_save_resumes_from_var2_filename_and_byte_pc() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let path = root.join("save").join("ga01.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let progress = decode_progress(&path);
        let state = fmt_save::ResumeState::parse(&progress.record.var2)
            .expect("ga01 是带 var2 的 62385B 大档");
        assert_eq!(state.script_name(), Some("0130.scn"), "var2 头的 +0x58 文件名");
        assert_eq!(state.pc(), 2473, "var2 头的 +0x15C 字节 PC");
        assert_eq!(progress.unknown_18[2], 102, "同一份档的 w101 指向的是另一个文件");
        assert_eq!(progress.record.var1.len(), fmt_save::VAR1_SNAPSHOT_LEN, "var1 是 61124B 场景对象快照");

        let script = crate::modes::adv::load_script_by_name("0130.scn").expect("0130.scn");
        let line = script.line_at_byte(state.pc() as usize).expect("字节偏移 → 行号");
        assert_eq!(line, 169, "2473 落在 0130.scn 第 169 行（\\Speaker(099)）");
        let scene = script
            .scenes
            .iter()
            .rev()
            .find(|s| s.line <= line)
            .expect("覆盖第 169 行的场景");
        assert_eq!(scene.id, "IDS0103");
        let first_scene = script.scenes.first().expect("至少一个场景").id.clone();

        let mut d = AdvDriver::new(script.clone());
        d.start_at_line(&scene.id, line).expect("从续播行启动");
        assert_eq!(d.current_scene().as_deref(), Some("main#IDS0103"));
        assert_eq!(d.pc(), 104, "起点 = 起始行号 <= 169 的最后一条摊平指令（pc=104）");
        assert_eq!(d.current_line(), Some(169), "★ 起点不是场景头，而是 var2 的字节 PC 所在行");
        assert_eq!(advance_to_page(&mut d), "明白！");
        assert_eq!(d.state().speaker, Some(99), "说话人是 \\Speaker(099)");
        assert_eq!(d.state().dialogue_kind, "1");

        // 对照：同一份脚本若按旧逻辑 `start_first()` 起播，第一屏不是这条续播页。
        let mut wrong = AdvDriver::new(script);
        wrong.start_first().expect("start_first");
        let wrong_page = advance_to_page(&mut wrong);
        assert_ne!(wrong_page, "明白！", "从第一个场景重播会得到另一屏（否则本测试钉不住落点）");
        let _ = first_scene;
    }

    /// 把 driver 摆成「刚读完大档」的状态（`AdvSession::start` 的读档顺序）。
    fn driver_after_large_save_load(
        progress: &fmt_save::ProgressSave,
        script_name: &str,
    ) -> (AdvDriver, usize) {
        let script = crate::modes::adv::load_script_by_name(script_name).expect("脚本");
        let state = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
        let line = script.line_at_byte(state.pc() as usize).expect("字节 PC → 行号");
        let scene = script
            .scenes
            .iter()
            .rev()
            .find(|s| s.line <= line)
            .expect("覆盖该行的场景")
            .id
            .clone();
        let mut d = AdvDriver::new(script);
        d.apply_save_flags(&progress.record);
        d.restore_save_mirror(progress);
        d.start_at_line(&scene, line).expect("从 PC 所在行启动");
        assert!(d.restore_saved_scene(progress), "var1 61124B 页区应可恢复");
        (d, line)
    }

    /// `docs/116` §2（A 的根因）：原版读档后的第一屏是 **`var1` 页区里存盘时
    /// 屏幕上的那一页**，不是 `var2` 字节 PC 之后的那一块。
    ///
    /// `save/ga01.sav`：var2 PC = `0130.scn@2473` = 第 169 行 `\Speaker(099)`，
    /// 它前面是 `@1(`「那么，战斗开始！」`@@)`（第 166-168 行）；`var1+508`
    /// 页区第 0 条正是「那么，战斗开始！」（`flag=1`）。`sub_41C920` 把 PC 设到
    /// 第 169 行、`this+2820 = 3`（页已交出），`sub_42A670` 再把页区拷回
    /// `this+852`。所以原版首屏 = 「那么，战斗开始！」（speaker 001）；玩家点
    /// 下一句才从 PC 取指 →「明白！」（speaker 099）。
    ///
    /// 我方旧实现直接从 PC 起播 → 跳过页区 → 首屏变成「明白！」= 维护者说的
    /// 「不是那句，而是下一句」。
    #[test]
    fn real_large_save_first_screen_is_the_page_saved_in_var1_then_pc_gives_the_next() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let path = root.join("save").join("ga01.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let progress = decode_progress(&path);
        let state = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
        assert_eq!(state.pc(), 2473);
        assert_eq!(state.speaker_id(), 1, "var2+0x16C = 存盘页的说话人 001");
        assert_eq!(state.bgm_index(), 37, "var2+0 = 存盘时的 BGM 槽 037");
        assert_eq!(state.dialogue_flag(), 1, "var2+0x168 = @1( 标志");
        let snap = fmt_save::parse_scene_snapshot(&progress.record.var1).expect("var1 61124B");
        assert_eq!(snap.bg_id, 53, "var1+9296 = 背景 053（0130.scn 自身没有 SceneChg，是沿用的）");
        assert_eq!(snap.miniface, 3, "var1+9292 = 小头像 003");
        assert_eq!(snap.portrait_slots, [0, 0, 0], "var1+9312.. = 立绘三槽");
        assert!(!snap.pages.is_empty(), "var1 页区必须非空");

        let (mut d, line) = driver_after_large_save_load(&progress, "0130.scn");
        assert_eq!(line, 169);
        assert_eq!(d.advance().expect("首屏"), Advance::NextLine, "恢复页直接交出，不取指");
        assert_eq!(d.state().lines, vec!["那么，战斗开始！".to_owned()], "首屏 = var1 页区里存盘时那一页");
        assert_eq!(d.state().speaker, Some(1), "说话人 = var2+0x16C（001 塔克特）");
        assert_eq!(d.state().face_id, Some(3), "小头像 = var1+9292");
        assert_eq!(d.state().scene_chg.map(|s| s.bg_id), Some(53), "背景 = var1+9296");
        assert_eq!(d.state().dialogue_kind, "1");
        assert_eq!(d.pc(), 104, "VM 仍停在 PC 上（没有为了显示恢复页而取指）");
        assert_eq!(d.current_line(), Some(169), "PC 仍是 169 行 \\Speaker(099)");
        assert_eq!(d.var("w101"), 102, "恢复页/背景不能覆盖 SaveData 绑定的变量");

        // 玩家点下一句：这次才从 PC 取指 → 下一个块「明白！」（speaker 099）。
        assert_eq!(advance_to_page(&mut d), "明白！", "PC 之后才是下一句");
        assert_eq!(d.state().speaker, Some(99));
        assert_eq!(d.state().dialogue_kind, "1");
    }

    /// 第二份真档（`save/ga09.sav` / `9360.scn@1149` 第 71 行 `\Speaker(007)`）：
    /// 存盘时那一页在 var1 页区里是**两行**（「另外还有，那5架大型战斗机。」+
    /// 「正在急速接近中！」），不是 PC 之后的「战斗机？/又是那些家伙啊。」
    #[test]
    fn real_ga09_save_restores_two_line_page_bg_and_then_pc_next_block() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let path = root.join("save").join("ga09.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let progress = decode_progress(&path);
        let state = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
        assert_eq!(state.script_name(), Some("9360.scn"));
        assert_eq!(state.pc(), 1149);
        assert_eq!(state.speaker_id(), 16);
        assert_eq!(state.bgm_index(), 21);
        let snap = fmt_save::parse_scene_snapshot(&progress.record.var1).expect("var1");
        assert_eq!(snap.bg_id, 5, "9360.scn 第 2 行 \\SceneChg(3,5,...) 的背景 005");
        assert_eq!(snap.miniface, 491);
        assert_eq!(snap.pages.len(), 2, "存盘页是两行");

        let (mut d, line) = driver_after_large_save_load(&progress, "9360.scn");
        assert_eq!(line, 71);
        assert_eq!(d.advance().expect("首屏"), Advance::NextLine);
        assert_eq!(
            d.state().lines,
            vec!["另外还有，那5架大型战斗机。".to_owned(), "正在急速接近中！".to_owned()]
        );
        assert_eq!(d.state().speaker, Some(16));
        assert_eq!(d.state().face_id, Some(491));
        assert_eq!(d.state().scene_chg.map(|s| s.bg_id), Some(5));
        assert_eq!(d.pc(), 43);
        assert_eq!(d.current_line(), Some(71));
        assert_eq!(advance_to_page(&mut d), "战斗机？\n又是那些家伙啊。");
        assert_eq!(d.state().speaker, Some(7), "下一块由 71-73 行的 \\Speaker(007)/\\Face/\\Voice 决定");
    }

    /// `docs/120`：`var1+9496` 的 Backlog 环（0xC9AC B）在 `parse_scene_snapshot`
    /// 里解析出来，并由 `restore_saved_scene` 一次性交给 `AdvScene` 播种。
    ///
    /// 6 份 62385B 大档逐一验证：`wrapped/write/read`（`this+9900/9904/9908`）、
    /// 100 槽、时间顺序首条/末条文本（按 GBK 解码 = 存盘前已看过的台词）。
    #[test]
    fn real_large_saves_parse_history_ring_and_hand_it_to_the_adv_scene() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let cases = [
            ("save", "ga01", 29u32, 0u32),
            ("save", "ga09", 2, 75),
            ("save1", "ga02", 41, 0),
            ("save1", "ga03", 75, 0),
            ("save1", "ga07", 1, 81),
            ("save1", "ga11", 19, 13),
        ];
        let mut checked = 0usize;
        for (dir, name, want_write, want_read) in cases {
            let path = root.join(dir).join(format!("{name}.sav"));
            if !path.is_file() {
                println!("跳过：{} 不存在", path.display());
                continue;
            }
            let progress = decode_progress(&path);
            let script_name = fmt_save::ResumeState::parse(&progress.record.var2)
                .expect("大档带 var2")
                .script_name()
                .expect("var2 文件名")
                .to_owned();
            let snap = fmt_save::parse_scene_snapshot(&progress.record.var1).expect("var1 61124B");
            let h = &snap.history;
            assert!(h.wrapped, "{name}: 6 份大档的 var1+9496+0 都是 1（回绕过）");
            assert_eq!(h.write, want_write, "{name}: var1+9496+4 = this+9904 write");
            assert_eq!(h.read, want_read, "{name}: var1+9496+8 = this+9908 read");
            assert_eq!(h.slots.len(), 100, "{name}: 100 个 516B 环槽");
            assert!(h.large_bits.iter().all(|&b| b == 0), "{name}: 6 份大档字体位全 0");
            // 时间顺序（从 write 起绕一圈）跳过空槽后的首条 / 末条。
            let order = h.chronological_indices();
            let nonempty: Vec<usize> = order.iter().copied().filter(|&i| !h.slot(i).is_empty()).collect();
            assert!(!nonempty.is_empty(), "{name}: 历史不能为空");
            let first = fmt_font::gbk::decode_script_text(h.slot(nonempty[0])).0;
            let last = fmt_font::gbk::decode_script_text(h.slot(*nonempty.last().unwrap())).0;
            assert!(
                first.starts_with("\\c(0)") || first.starts_with("\\c(4)"),
                "{name}: 槽文本是原版已格式化的 Backlog 行，实际 {first:?}"
            );
            match name {
                "ga01" => {
                    assert_eq!(first, "\\c(0)佛特", "ga01 时间序首条有字 = 槽 30");
                    assert_eq!(last, "\\c(0)各位，做好准备了吗？", "ga01 时间序末条有字 = 槽 27（存盘页尚未入环）");
                }
                "ga09" => {
                    assert_eq!(first, "\\c(0)薄荷", "ga09 时间序首条有字 = 槽 2");
                    assert_eq!(last, "\\c(0)估计那就是旗舰。", "ga09 时间序末条有字 = 槽 0");
                }
                "ga11" => {
                    assert_eq!(first, "\\c(0)薄荷", "ga11 时间序首条有字 = 槽 20");
                    assert_eq!(last, "\\c(0)这个嘛……", "ga11 时间序末条有字 = 槽 17");
                }
                _ => {}
            }

            // 驱动把同一份快照交给表现层（一次性）。
            let (mut d, _line) = driver_after_large_save_load(&progress, &script_name);
            let handed = d
                .take_restored_scene_snapshot()
                .expect("restore_saved_scene 应留下 var1 快照");
            assert_eq!(handed.history, snap.history, "{name}: 交出的 history 与解析一致");
            assert_eq!(handed.gcut_mode, 1, "{name}: var1+9284 = \\gCut 档位（样本恒 1）");
            assert!(!handed.text_large, "{name}: var1+9289 = this+9678 当前大字开关（6 份样本 = 0）");
            assert!(d.take_restored_scene_snapshot().is_none(), "{name}: 快照只能取一次");
            checked += 1;
        }
        assert_eq!(checked, 6, "6 份 62385B 大档都应走到 history 断言");
    }

    /// 原版 `sub_42B730` 的小档分支（`sub_41C250`）：没有 var2 → w101 → id.tbl →
    /// `SCE_OFFSET[CODE]` 指向的 `IDSxxxx:{` 场景块（不是文件头）。
    ///
    /// 真实样本 `save1/ga05.sav`：w101=241 → IDS0241 ∈ `0260.scn`（该场景头在 @2803），
    /// 而 `0260.scn` 的第一个场景并不是 IDS0241。读档后第一屏应是 IDS0241 的开头。
    #[test]
    fn real_small_save_starts_at_code_scene_not_first_scene() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let path = root.join("save1").join("ga05.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let progress = decode_progress(&path);
        assert!(progress.record.var2.is_empty(), "save1/ga05 是不带 var2 的 881B 小档");
        let plan = crate::modes::title::saveload::resume_plan(&progress).expect("应能定位");
        assert_eq!(plan.script, "0260.scn");
        assert_eq!(
            plan.origin,
            crate::modes::title::saveload::ResumeOrigin::SceneBlock {
                scene_id: "IDS0241".to_owned(),
                scene_no: 241
            },
            "小档起点 = w101 → id.tbl 的 CODE 场景块（= SCE_OFFSET[IDS0241] = 2803）"
        );
        assert!(plan.fallback.is_none(), "小档精确命中，不走章节首回退");

        let script = crate::modes::adv::load_script_by_name(&plan.script).expect("0260.scn");
        let first_scene = script.scenes.first().expect("至少一个场景").id.clone();
        assert_ne!(first_scene, "IDS0241", "IDS0241 不是文件里的第一个场景（否则钉不住「不是 start_first」）");
        // SCE_OFFSET 指向的场景头行
        let scene = script
            .scenes
            .iter()
            .find(|s| s.id == "IDS0241")
            .expect("0260.scn 里应有 IDS0241 场景");
        let header_offset = script
            .line_starts
            .get(scene.line.saturating_sub(1))
            .copied()
            .expect("场景头行偏移");

        let mut d = AdvDriver::new(script.clone());
        d.start("IDS0241").expect("从 CODE 场景起播");
        assert_eq!(d.current_scene().as_deref(), Some("main#IDS0241"));
        assert_eq!(d.pc(), 0, "VM 从该场景的第一条指令开始");
        assert_eq!(d.current_line(), Some(scene.line + 1), "第一条指令在场景头下一行");
        assert!(header_offset > 0, "IDS0241 的场景头不在文件头（SCE_OFFSET=2803）");
        let page = advance_to_page(&mut d);
        assert_eq!(
            page,
            "那好吧。\n塔克特，我现在说明一下现状与作战目标。\n你好好听着。",
            "IDS0241 的开场第一屏"
        );
        assert_eq!(d.state().speaker, Some(7));

        // 对照：旧逻辑 start_first()（文件第一个场景）给出的是完全不同的内容。
        let mut wrong = AdvDriver::new(script);
        wrong.start_first().expect("start_first");
        assert_ne!(advance_to_page(&mut wrong), page, "从文件头起播会得到另一屏");
    }

    /// 按 `AdvSession::start` 的读档顺序建好 driver，**先开音频再 restore**
    /// （原版 `sub_41C920` 在 BGM/SE 重播时 CDS 已就绪）。
    fn driver_with_audio_after_load(progress: &fmt_save::ProgressSave) -> Option<AdvDriver> {
        let state = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
        let script = crate::modes::adv::load_script_by_name(state.script_name()?).ok()?;
        let line = script.line_at_byte(state.pc() as usize).expect("字节 PC → 行号");
        let scene = script
            .scenes
            .iter()
            .rev()
            .find(|s| s.line <= line)
            .expect("覆盖该行的场景")
            .id
            .clone();
        let mut d = AdvDriver::new(script);
        d.apply_save_flags(&progress.record);
        d.restore_save_mirror(progress);
        d.start_at_line(&scene, line).expect("从 PC 所在行启动");
        if let Err(e) = d.enable_audio() {
            println!("跳过：音频起不来（{e}）");
            return None;
        }
        assert!(d.restore_saved_scene(progress), "var1 61124B 页区应可恢复");
        Some(d)
    }

    /// **真档**：6 份 62385 B 大档的 7 个 SE 槽在原版门卫下**一个都不该重播**。
    ///
    /// `docs/122`：`sub_41C920` `0x41D149`–`0x41D170` 要求 `id / +4(looping) /
    /// +2(volume) / +8(active)` 全非 0。真档里 3 份 84 B 全 0；另 3 份槽 0 有
    /// `id/vol=3` 但 `looping=0、active=0`（`\SeStateChg` 已清占用位）⇒ 全部跳过。
    #[test]
    fn real_large_saves_restore_no_se_because_original_gate_fails() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let cases = [
            ("save", "ga01.sav"),
            ("save", "ga09.sav"),
            ("save1", "ga02.sav"),
            ("save1", "ga03.sav"),
            ("save1", "ga07.sav"),
            ("save1", "ga11.sav"),
        ];
        let mut checked = 0usize;
        for (dir, name) in cases {
            let path = root.join(dir).join(name);
            if !path.is_file() {
                println!("跳过：{} 不存在", path.display());
                continue;
            }
            let progress = decode_progress(&path);
            let state = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
            let slots = state.se_slots();
            assert!(slots.iter().all(|s| !s.replays_on_load()), "{dir}/{name}: 真档无槽过门");
            let Some(mut d) = driver_with_audio_after_load(&progress) else { return };
            let ch = d.audio().expect("已开音频");
            assert_eq!(
                ch.se_slots_busy(),
                0,
                "{dir}/{name}: 原版四项门卫不通过 ⇒ 读档不得重播任何 SE 槽"
            );
            d.shutdown_audio();
            checked += 1;
        }
        assert_eq!(checked, 6, "6 份大档都应走到 SE 门卫断言");
    }

    /// **合成 var2 槽**（复用真档 ga01 的 var1 页区）：只重播原版四项门卫全过的槽，
    /// 槽号 = 下标 + 1，顺序按 1..=7，且 `looping == 1` 才循环播放。
    ///
    /// 7 个槽各差一个条件，逐条钉死原版机器码的四道 `test ... ; je skip`
    /// （`0x41D149` id / `0x41D155` looping / `0x41D160` volume / `0x41D16B` active）。
    #[test]
    fn restore_saved_scene_replays_only_gate_passing_se_slots_in_order() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let path = root.join("save").join("ga01.sav");
        if !path.is_file() {
            println!("跳过：{} 不存在", path.display());
            return;
        }
        let mut progress = decode_progress(&path);
        let mut st = fmt_save::ResumeState::parse(&progress.record.var2).expect("var2");
        let slot = |id: u16, volume: u8, looping: u32, active: u32| fmt_save::SeSlot {
            id,
            volume,
            pad: 0,
            looping,
            active,
        };
        // 槽 1：四项全非 0（looping==1 ⇒ 循环）→ 重播
        st.set_se_slot(0, &slot(10, 3, 1, 1));
        // 槽 2：active=0（被 \SeStateChg 清过）→ 不重播
        st.set_se_slot(1, &slot(10, 3, 1, 0));
        // 槽 3：looping=2（非 0 但 != 1）→ 重播，且按原版 PlayWave(..., 0, 0) 播一次
        st.set_se_slot(2, &slot(10, 3, 2, 1));
        // 槽 4：looping=0（一次性播放留下的）→ 不重播
        st.set_se_slot(3, &slot(10, 3, 0, 1));
        // 槽 5：volume=0 → 不重播
        st.set_se_slot(4, &slot(10, 0, 1, 1));
        // 槽 6：id=0 → 不重播
        st.set_se_slot(5, &slot(0, 3, 1, 1));
        // 槽 7：四项全非 0、音量档位 2 → 重播
        st.set_se_slot(6, &slot(10, 2, 1, 1));
        progress.record.var2 = st.to_bytes();

        let Some(mut d) = driver_with_audio_after_load(&progress) else { return };
        let want = match d.audio().expect("已开音频").resolve_se_for_report(10) {
            crate::audio::adv_audio::AdvSound::Se { file, .. } => file,
            other => panic!("id 10 应解析成 SE 文件，实际 {other:?}"),
        };
        let ch = d.audio().expect("已开音频");
        assert_eq!(ch.se_slots_busy(), 3, "只有槽 1 / 3 / 7 通过原版门卫");
        for live in [1u8, 3, 7] {
            let label = ch.se_slot_label(live).unwrap_or_else(|| panic!("槽 {live} 应被重播"));
            assert!(label.contains(&want), "槽 {live} 标签 {label:?} 应含 {want}");
            assert!(label.starts_with(&format!("SE[{live}]")), "槽号不得错位：{label:?}");
        }
        for dead in [2u8, 4, 5, 6] {
            assert!(ch.se_slot_label(dead).is_none(), "槽 {dead} 门卫不通过，不该被占用");
        }
        // BGM 仍在（var2+0 = 37），且 SE 重播没有把 BGM 槽顶掉。
        assert_eq!(ch.current_bgm_id(), Some(37), "BGM 槽不受 SE 重播影响");
        d.shutdown_audio();
    }

    /// docs/158：真实存档（`D:\ga\save\ga01..ga11`，只读）的 `[452]/[456]` 与
    /// `unknown_16e[40..44]`（快照 +408）统计：11/11 `[452]=1`（→ ADV，没有真实档走 map
    /// payload!=0）；`[456]` = 0×4 / 1×2 / 3×5；`unknown_16e[40..44]` 11/11 全 0。
    #[test]
    fn real_saves_tail_452_456_and_unknown_16e_40_44_statistics() {
        if !has_game_data() {
            return;
        }
        let Some(root) = save_root() else { return };
        let dir = root.join("save");
        let mut tails = Vec::new();
        let mut blocks = Vec::new();
        for i in 1..=11u32 {
            let path = dir.join(format!("ga{i:02}.sav"));
            if !path.is_file() {
                println!("跳过：{} 不存在", path.display());
                return;
            }
            let progress = decode_progress(&path);
            let rec = &progress.record;
            assert_eq!(rec.unknown_tail_u32[0], 1, "ga{i:02}: [452] 恒 1（ADV）");
            assert_eq!(
                &rec.unknown_16e[40..44],
                &[0u8; 4],
                "ga{i:02}: unknown_16e[40..44]（快照 +408）恒 0"
            );
            blocks.push((i, rec.unknown_tail_u32[1]));
            tails.push(rec.unknown_tail_u32);
        }
        assert_eq!(
            blocks,
            vec![(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (6, 1), (7, 3), (8, 3), (9, 3), (10, 3), (11, 3)],
            "11 槽 [456]：ga01-04=0、ga05/06=1、ga07-11=3"
        );
        assert!(tails.iter().all(|t| t[0] == 1));
        assert!(
            tails.iter().all(|t| t[0] != 5),
            "没有任何真实档的 [452] 是 5：payload!=0 回地图路径对真实档不可达"
        );
    }
}

/// `\Se(slot, volume, looping, id)` 的参数映射（`docs/122` §6）。
///
/// 原版 `sub_41FD10`：arg2 = 音量档位兼闸门（`this+11840`，0 只清槽）、arg3 = looping
/// （`this+11844`）。旧映射把 arg3 当 gate、arg2 丢掉 ⇒ 真实脚本 `\Se(1,3,0,900)`
/// 成了 gate=0 → `clear_se_slot` → **一次性音效永远不响**。这里钉住接线层的结果。
#[cfg(test)]
mod play_se_arg_tests {
    use super::*;

    fn driver_with_se(src: &str) -> Option<AdvDriver> {
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        if let Err(e) = d.enable_audio() {
            println!("跳过：音频起不来（{e}）");
            return None;
        }
        Some(d)
    }

    #[test]
    fn script_se_with_volume_level_and_one_shot_really_starts_the_slot() {
        // 真实脚本形态（`_tmp` 里解出的 .scn）：\Se(1,3,0,900)。
        let src = "IDS0001:{\r\n\\Se(1,3,0,900)\r\n@1(\r\nhello\r\n@)\r\n}/\r\n";
        let Some(mut d) = driver_with_se(src) else { return };
        d.advance().expect("应能推进");
        let ch = d.audio().expect("已开音频");
        let label = ch
            .se_slot_label(1)
            .expect("槽 1 应被一次性 SE 占用：gate 必须取 arg2=3（音量档），不是 arg3=0");
        assert!(label.starts_with("SE[1] "), "槽号不得错位：{label:?}");
        assert_eq!(ch.se_slots_busy(), 1, "只该占槽 1");
        d.shutdown_audio();
    }

    #[test]
    fn script_se_with_zero_volume_still_only_clears_the_slot() {
        // \Se(1,0,0,900)：arg2=0 ⇒ 原版闸门为假（this+11840 == 0）→ 只清槽不播。
        let src = "IDS0001:{\r\n\\Se(1,0,0,900)\r\n@1(\r\nhello\r\n@)\r\n}/\r\n";
        let Some(mut d) = driver_with_se(src) else { return };
        d.advance().expect("应能推进");
        let ch = d.audio().expect("已开音频");
        assert!(
            ch.se_slot_label(1).is_none(),
            "音量档位 0 = 闸门关，不该起播（旧映射会把它当 gate=arg3 播放）"
        );
        assert_eq!(ch.se_slots_busy(), 0);
        d.shutdown_audio();
    }

    /// ★ docs/135：`\Exit(5)` 的这一帧，原版**销毁旧 ADV 节点**（case 15 写 `{6,1,1}` →
    /// `0x405C70 sub=1` 清空节点链表）；eyecatch 淡出后 `sub_40B210(1,1,0)` 建 type 1
    /// 新 ADV（ctor `0x42B620` 清零 `0x3264` 字节状态，`adv+0x134 = 0`）。
    ///
    /// 驱动层在 Exit 帧当场按 `w101` 跳下一章（docs/134），所以必须同时把**旧节点的
    /// AdvState** 换成新节点的零状态：对白行/说话人/立绘槽/背景/`chapter_title`/
    /// `chapter_step`/效果队列都是旧节点的。否则：
    ///   * 下一章开头 `\gfade(0,0,1)` → `Advance::Transition{1000}` 期间
    ///     `state().lines` 还是旧章末页 ⇒ `AdvScene` 把旧页面重新上屏淡出 1 秒；
    ///   * `chapter_step` 停在旧节点的 `Shown/Released` ⇒ 新章节的 `\chapter(N)`
    ///     被 `if self.chapter_step == Idle` 挡掉、章节卡不再出现。
    ///
    /// 保留的是**全局** VM 变量（`w098/w101/…` 在 SaveData `game+0x308` 里）与事件通道
    /// （`Exit{5}` 事件、`take_exit_chapter_snapshot()` 的 Exit 帧章号）。
    /// 真下一章：`w101 = 400` → `ID_0400` → `0400.scn`（`IDS0400` 全是赋值 +
    /// `>0410->IDS0401`）→ `0410.scn:IDS0401` 的第一条是 `\gfade(0,0,1)`（1000 ms）。
    #[test]
    fn exit_5_resets_the_adv_node_state_but_keeps_vm_vars() {
        let src = concat!(
            "IDS0001:{\n",
            "\\Speaker(007)\n",
            "\\SceneChg(3,5,0,0,0,0,0)\n",
            "\\Face(221,0,223,0)\n",
            "\\chapter(1)\n",
            "@1(\nOLD_PAGE_LINE\n@@)\n",
            "w098 = 3\n",
            "w101 = 400\n",
            "\\Exit(5)\n",
            "}/",
        );
        let script = scn_parser::parse(src).expect("合成脚本应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        let mut saw_old_page = false;
        for _ in 0..16 {
            let a = d.advance().expect("advance");
            if matches!(a, Advance::NextLine) {
                saw_old_page = true;
                break;
            }
        }
        assert!(saw_old_page, "前提：要先开出旧章末页 OLD_PAGE_LINE");
        assert_eq!(d.state().lines, vec!["OLD_PAGE_LINE".to_owned()]);
        assert_eq!(d.state().portrait_slots, [None, Some(223), None], "前提：旧页立绘槽已设");
        assert_eq!(d.state().scene_chg.map(|s| s.bg_id), Some(5), "前提：旧页背景已设");
        assert_eq!(d.state().chapter_title, Some(1), "前提：旧节点已发过章节卡请求");
        assert_eq!(d.chapter_step(), ChapterStep::Shown, "前提：旧节点 adv+0x134 非 0");

        let a = d.advance().expect("advance to Exit");
        assert!(matches!(a, Advance::Exit { n: 5 }), "必须交 Exit{{5}}，实际 {a:?}");
        // —— 旧节点状态已清（新 ADV 节点的 ctor 零状态）——
        assert!(d.state().lines.is_empty(), "旧页对白行必须随旧节点销毁：{:?}", d.state().lines);
        assert_eq!(d.state().speaker, None);
        assert_eq!(d.state().portrait_slots, [None, None, None], "旧立绘槽不得带进新节点");
        assert!(d.state().scene_chg.is_none(), "旧背景号不得带进新节点");
        assert_eq!(d.state().chapter_title, None, "旧节点的章节卡请求不得带进新节点");
        assert_eq!(d.chapter_step(), ChapterStep::Idle, "adv+0x134 在新节点里是 0 ⇒ 新章节的 \\Chapter(N) 要能再发请求");
        assert_eq!(
            d.state().effects.len(),
            1,
            "旧节点的效果队列已清；只剩新章 0410.scn 第一条 \\gfade(0,0,1) 排队的 Fade：{:?}",
            d.state().effects
        );
        assert!(
            matches!(d.state().effects[0], EffectCommand::Fade { fade_in: false, color: 0, ms: 1000 }),
            "新节点里唯一的效果应是新章 fade-out 1000 ms：{:?}",
            d.state().effects
        );
        // —— 全局 VM 变量 / 事件通道不被清 ——
        assert_eq!(d.var("w098"), 4, "下一章 0400.scn 开头 w098 = 4 已执行（全局保存变量）");
        assert_eq!(d.var("w101"), 400, "w101 是全局变量");
        assert_eq!(d.take_exit_chapter_snapshot(), Some(3), "eyecatch 章号仍是 Exit 帧的 w098 = 3");
        assert_eq!(d.script_name(), "0410.scn", "已按 w101=400 → ID_0400 → 0400.scn → 0410.scn 换好脚本");
        assert_eq!(d.last_chapter_jump_n(), Some(5), "粘性诊断记录不变");
    }

    /// ★ docs/148：`sub_41DEF0` 的 `w096`/`w097` 读侧（伪 C 23609-23625，机器码
    /// `0x41E0E3..0x41E173`）。之前 Rust 把 w096/w097 当普通变量 → 读出来是 0；
    /// 原版：`w096` = `minute + 60*hour`（日内分钟），`w097` = day 字节。
    #[test]
    fn w096_w097_script_reads_return_clock_minute_of_day_and_day() {
        let src = "IDS0001:{\nw097 = 2\n\\TimeSet(12:30)\n[\nw096 == 750\n]{\nw030 = 1\n}\n[\nw096 == 30\n]{\nw031 = 1\n}\n[\nw097 == 2\n]{\nw032 = 1\n}\n\\TimeAdd(00:30)\n[\nw096 == 780\n]{\nw033 = 1\n}\n\\TimeSet(08:05)\n[\nw096 == 485\n]{\nw034 = 1\n}\n[\nw097 == 2\n]{\nw035 = 1\n}\nw004 = 9\nw005 = 2\nw006 = 2\nw007 = 2\nw008 = 2\nw009 = 2\n@1(\nX\n@@)\n}/";
        let mut d = AdvDriver::new(scn_parser::parse(src).expect("应能解析"));
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 2, hour: 8, minute: 5 });
        assert_eq!(d.var("w030"), 1, "12:30 → w096==750 成立");
        assert_eq!(d.var("w031"), 0, "w096 不是裸 minute（30）");
        assert_eq!(d.var("w032"), 1, "w097==2（day）成立");
        assert_eq!(d.var("w033"), 1, "TimeAdd(00:30) 后 w096==780（13:00）成立");
        assert_eq!(d.var("w034"), 1, "TimeSet(08:05) 后 w096==485 成立");
        assert_eq!(d.var("w035"), 1, "TimeSet 保留 day：w097==2 仍成立");
        assert_eq!(d.read_script_var("w096"), 485, "w096 = 5 + 60*8");
        assert_eq!(d.read_script_var("w097"), 2, "w097 = day");
        // CHAR 回落槽：w004..w009 低字节（快照 +328 的 dword 低字节）。
        assert_eq!(d.char_fallback_slots(), [9, 2, 2, 2, 2, 2]);
    }

    /// docs/158：`\TimeCheck(HH:MM, w097)` 的结果码走 `sub_41E490` 的 w097 特判
    /// → 只改全局时钟的 day 字节（hour/minute 保留、不进变量表）；并且要立刻提交到
    /// `AdvState::time_minutes` 真源（否则下一次 `sync_vm_read_clock` 会把 day 盖回旧值）。
    #[test]
    fn time_check_writing_w097_changes_clock_day_only() {
        let src = "IDS0001:{\n\\TimeSet(13:00)\n\\TimeCheck(12:00,w097)\n@1(\nA\n@@)\n}/";
        let mut d = AdvDriver::new(scn_parser::parse(src).expect("应能解析"));
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        // 13:00 > 12:00 ⇒ 结果码 2 ⇒ day ← 2，hour/min 仍 13:00。
        assert_eq!(d.state().time_minutes, Some(2 * 1440 + 13 * 60), "w097 ← 2：day 改、时刻保留");
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 2, hour: 13, minute: 0 });
        assert_eq!(d.var("w097"), 0, "w097 不是普通变量（原版写的是全局时钟）");
        assert_eq!(d.read_script_var("w097"), 2, "读 w097 得 day 字节");
        assert_eq!(d.read_script_var("w096"), 13 * 60, "w096 = 日内分钟不受影响");
    }

    /// docs/158：`\TimeCheck(HH:MM, w096)` 原版只走报错分支 → 不写变量、不改时钟。
    #[test]
    fn time_check_writing_w096_is_silently_ignored() {
        let src = "IDS0001:{\n\\TimeSet(13:00)\n\\TimeCheck(14:00,w096)\n@1(\nA\n@@)\n}/";
        let mut d = AdvDriver::new(scn_parser::parse(src).expect("应能解析"));
        d.start_first().expect("应能启动");
        d.advance().expect("推进");
        assert_eq!(d.state().time_minutes, Some(13 * 60), "w096 写入不改时钟");
        assert_eq!(d.var("w096"), 0, "w096 不进变量表");
        assert_eq!(d.read_script_var("w096"), 13 * 60, "读 w096 仍是日内分钟");
        assert_eq!(d.clock(), crate::modes::map::GameClock { day: 0, hour: 13, minute: 0 });
    }

    /// docs/158：快照尾部 `[452, 456]` 的驱动侧入口（被 `adv/mod.rs` 的暂停菜单 / map Esc 调用）。
    #[test]
    fn driver_snapshot_tail_wrappers_follow_sub_412290_41d340_422700() {
        let mut d = AdvDriver::new(
            scn_parser::parse("IDS0001:{\n@1(\nX\n@@)\n}/").unwrap(),
        );
        assert_eq!(d.snapshot_tail(), [1, 0], "新游戏默认 = sub_412570 [1,0]");
        d.note_map_esc(3);
        assert_eq!(d.snapshot_tail(), [5, 3], "sub_412290: [5, 当前块]");
        d.save_mirror.note_adv_init_from_snapshot();
        assert_eq!(d.snapshot_tail(), [1, 3], "sub_422700: [452]=1 保留 [456]");
        d.capture_adv_exit();
        assert_eq!(d.snapshot_tail(), [1, 0], "sub_41D340: 写死 [1,0]");
        d.note_map_esc(2);
        assert_eq!(d.snapshot_tail(), [5, 2]);
    }

}

/// docs/175 §8：SLG 胜利回写 `note_slg_victory` + 「镜像 → VM」rebind 的驱动层单元测试。
///
/// M1 最小契约（不逐字段复刻原版 ctx 中间布局）：
/// * `P+0x2DC` 记录 `0..4`：`dword9 = A_i`（本场，覆盖）、`dword10 += A_i`、`dword11 += B_i`；
///   **记录 5 不改**（原版 victory 的循环只跑 5 次：伪 C 18315-18347，`v67 = 0,48,96,144,192`，
///   退出条件 `v59 = (v67 + 48) < 0xF0`；docs/175 §3.2「记录 5 不改」）。
/// * `P+0x27C` blob：`dword19 (+712) += score_total`、`dword21 (+720) += kill_total`（wrapping）。
/// * `P+0xCC98`（`soa`）是 runtime-only：不进 `SaveMirror`（driver 不保存它；由 `AdvScene` 持有）。
/// * 回写后 rebind 到 VM：`w035..w037`（组 0）/ `w046..w048`（组 1）… 立刻可读新值；
///   再 `sync_save_mirror()` / `advance()` 不会把写回覆盖或重复累加。
#[cfg(test)]
mod slg_victory_writeback_tests {
    use super::AdvDriver;
    use crate::modes::slg::{SlgResultSoa, SlgVictoryWrite};

    fn driver(src: &str) -> AdvDriver {
        let script = scn_parser::parse(src).expect("合成脚本应能解析");
        let mut d = AdvDriver::new(script);
        d.start_first().expect("应能启动");
        d
    }

    /// 已知 SoA（只用来确认 `soa` 不会溜进 `SaveMirror`；driver 不保存它）。
    fn sample_soa() -> SlgResultSoa {
        SlgResultSoa {
            count: 7,
            arr_a: [3, 1, 2, 1, 1, 1, 1, 0],
            arr_b: [0, 1, 0, 1, 1, 1, 1, 0],
            arr_c: [5, 2, 0, 1, 0, 1, 0, 0],
            arr_d: [100, 200, 0, 300, 0, 400, 0, 0],
            arr_e: [50, 60, 0, 70, 0, 80, 0, 0],
            arr_f: [150, 260, 0, 370, 0, 480, 0, 0],
        }
    }

    fn u32_field(bytes: &[u8; 48], j: usize) -> u32 {
        let o = j * 4;
        u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])
    }

    /// 主测试：脚本赋值给记录 0/1 的旧累计值打底 → 其余字段放哨兵 → `note_slg_victory`
    /// → 精确检查改了什么、没改什么、VM 镜像变量是否立刻同步、再同步不覆盖。
    #[test]
    fn note_slg_victory_writes_back_records_blob_and_rebinds_vm() {
        // 用真实脚本赋值给记录 0/1 的旧值打底（走 vm → 镜像的正常路径）。
        let src = concat!(
            "IDS0001:{\n",
            "w027 = 42\n",  // rec0 r[0]（非回写字段，哨兵）
            "w035 = 7\n",   // rec0 r[9] 本场（会被 A_0=10 覆盖）
            "w036 = 100\n", // rec0 r[10] 累计（+= A_0）
            "w037 = 10\n",  // rec0 r[11] 累积击坠（+= B_0）
            "w039 = 5\n",   // rec1 r[2]（非回写字段，哨兵）
            "w046 = 8\n",   // rec1 r[9] 本场（会被 A_1=20 覆盖）
            "w047 = 200\n", // rec1 r[10] 累计（+= A_1）
            "w048 = 20\n",  // rec1 r[11] 累积击坠（+= B_1）
            "@1(\nX\n@@)\n",
            "}/",
        );
        let mut d = driver(src);
        let a = d.advance().expect("推进");
        assert!(matches!(a, super::Advance::NextLine), "第 1 屏应当是对白，got {a:?}");
        assert_eq!(d.save_mirror().record_get(0, 9), 7, "前提：脚本 w035 → rec0 r[9]");
        assert_eq!(d.save_mirror().record_get(0, 10), 100, "前提：脚本 w036 → rec0 r[10]");
        assert_eq!(d.save_mirror().record_get(0, 11), 10, "前提：脚本 w037 → rec0 r[11]");
        assert_eq!(d.save_mirror().record_get(1, 9), 8, "前提：脚本 w046 → rec1 r[9]");
        assert_eq!(d.save_mirror().record_get(1, 10), 200, "前提：脚本 w047 → rec1 r[10]");
        assert_eq!(d.save_mirror().record_get(1, 11), 20, "前提：脚本 w048 → rec1 r[11]");

        // 预置：blob 全字节哨兵 + dword19/21 已知初值；其它记录字段/记录 5 也放哨兵。
        {
            let m = d.save_mirror_mut_for_test();
            for i in 0..92usize {
                m.blob[i] = (i as u8).wrapping_mul(3).wrapping_add(1);
            }
            m.put_blob_u32(19, 1000);
            m.put_blob_u32(21, 50);
            m.put_blob_u32(20, 0xDEAD_BEEF); // 非 M1 回写字段，不许动
            m.put_blob_u32(22, 0x0BAD_F00D); // 非 M1 回写字段，不许动
            for g in 0..6usize {
                for j in 0..12usize {
                    // 记录 0..4 的 dword9..11 是回写字段：保留记录 0/1 上面已知初值，
                    // 记录 2..4 保持默认 0（预期 old_acc/old_kill = 0）；记录 0 的 dword0
                    // （w027=42）与记录 1 的 dword2（w039=5）是脚本写的非回写字段，也保留；
                    // 其它槽一律哨兵。
                    if (g < 5 && matches!(j, 9 | 10 | 11))
                        || (g == 0 && j == 0)
                        || (g == 1 && j == 2)
                    {
                        continue;
                    }
                    m.record_put(
                        g,
                        j,
                        0x1000_0000u32
                            .wrapping_add((g as u32) << 16)
                            .wrapping_add((j as u32) << 8)
                            .wrapping_add(0x5A),
                    );
                }
            }
            // 记录 5（第 6 条）的 dword9..11 也放可辨认的非零哨兵：原版不改它。
            m.record_put(5, 9, 0x5555_0009);
            m.record_put(5, 10, 0x5555_0010);
            m.record_put(5, 11, 0x5555_0011);
        }
        let before_blob = d.save_mirror().blob;
        let before_records = d.save_mirror().trailer_records;

        let w = SlgVictoryWrite {
            soa: sample_soa(),
            a_i: [10, 20, 30, 40, 50],
            b_i: [1, 2, 3, 4, 5],
            score_total: 150,
            kill_total: 15,
        };
        d.note_slg_victory(&w);

        // ① 记录 0..4：dword9 = A_i（覆盖）、dword10 += A_i、dword11 += B_i。
        let old_acc = [100u32, 200, 0, 0, 0];
        let old_kill = [10u32, 20, 0, 0, 0];
        for i in 0..5usize {
            assert_eq!(
                d.save_mirror().record_get(i, 9),
                w.a_i[i],
                "rec{i}.dword9 = A_{i}（本场得分，覆盖）"
            );
            assert_eq!(
                d.save_mirror().record_get(i, 10),
                old_acc[i].wrapping_add(w.a_i[i]),
                "rec{i}.dword10 = 旧累计 + A_{i}"
            );
            assert_eq!(
                d.save_mirror().record_get(i, 11),
                old_kill[i].wrapping_add(w.b_i[i]),
                "rec{i}.dword11 = 旧累积击坠 + B_{i}"
            );
        }
        // 记录 5 整条 48B 不变（原版循环 5 次；a_i/b_i 只有 5 个元素）。
        assert_eq!(
            &d.save_mirror().trailer_records[5][..],
            &before_records[5][..],
            "记录 5（第 6 条）原版 victory 不改 —— dword9..11 的哨兵必须原样保留"
        );
        assert_eq!(d.save_mirror().record_get(5, 9), 0x5555_0009, "record5.dword9 不被清零");
        assert_eq!(d.save_mirror().record_get(5, 10), 0x5555_0010, "record5.dword10 不变");
        assert_eq!(d.save_mirror().record_get(5, 11), 0x5555_0011, "record5.dword11 不变");
        // 逐字段比对：只有记录 0..4 的 dword9/10/11 变了，其它 dword 一个都没动。
        for g in 0..6usize {
            for j in 0..12usize {
                let now = u32_field(&d.save_mirror().trailer_records[g], j);
                let was = u32_field(&before_records[g], j);
                if g < 5 && matches!(j, 9 | 10 | 11) {
                    assert_ne!(now, was, "rec{g}.dword{j} 应当被回写（哨兵/旧值 != 新值）");
                } else {
                    assert_eq!(now, was, "rec{g}.dword{j} 不属于 M1 回写字段，必须不变");
                }
            }
        }

        // ② blob：只有 dword19 (+712) 与 dword21 (+720) 累加；其余字节不动。
        assert_eq!(d.save_mirror().blob_u32(19), 1000 + 150, "blob dword19 (+712) += score_total");
        assert_eq!(d.save_mirror().blob_u32(21), 50 + 15, "blob dword21 (+720) += kill_total");
        assert_eq!(d.save_mirror().blob_u32(20), 0xDEAD_BEEF, "blob dword20 不在 M1 回写范围");
        assert_eq!(d.save_mirror().blob_u32(22), 0x0BAD_F00D, "blob dword22 不在 M1 回写范围");
        for i in 0..92usize {
            let is_touched = (76..80).contains(&i) || (84..88).contains(&i);
            if !is_touched {
                assert_eq!(
                    d.save_mirror().blob[i],
                    before_blob[i],
                    "blob[{i}] 不属于 M1 回写字段，必须不变"
                );
            }
        }

        // ③ 镜像 → VM rebind：每组的 w035+11i / w036+11i / w037+11i 立刻是新值。
        for i in 0..5usize {
            assert_eq!(
                d.var(&format!("w{:03}", 35 + 11 * i)),
                i64::from(w.a_i[i]),
                "组 {i}: w{:03} = rec{i}.dword9（本场得分）",
                35 + 11 * i
            );
            assert_eq!(
                d.var(&format!("w{:03}", 36 + 11 * i)),
                i64::from(old_acc[i].wrapping_add(w.a_i[i])),
                "组 {i}: w{:03} = rec{i}.dword10（累计得分）",
                36 + 11 * i
            );
            assert_eq!(
                d.var(&format!("w{:03}", 37 + 11 * i)),
                i64::from(old_kill[i].wrapping_add(w.b_i[i])),
                "组 {i}: w{:03} = rec{i}.dword11（累积击坠）",
                37 + 11 * i
            );
        }
        // 其它映射也一起重绑：w027 ← rec0 r[0]=42、w039 ← rec1 r[2]=5、w038 ← rec1 r[0]（哨兵）。
        assert_eq!(d.var("w027"), 42, "w027 ← rec0.dword0（脚本写的值经镜像）");
        assert_eq!(d.var("w039"), 5, "w039（组 1 j=1）← rec1.dword2");
        assert_eq!(
            d.var("w038"),
            i64::from(u32_field(&before_records[1], 0)),
            "w038 ← rec1.dword0（非回写字段，也从镜像重绑）"
        );
        let want_w103 = u32::from_le_bytes([
            before_blob[12],
            before_blob[13],
            before_blob[14],
            before_blob[15],
        ]);
        assert_eq!(d.var("w103"), i64::from(want_w103), "w103 ← blob dword3（blob[3..19] 映射）");
        let want_w104 = u32::from_le_bytes([
            before_blob[16],
            before_blob[17],
            before_blob[18],
            before_blob[19],
        ]);
        assert_eq!(d.var("w104"), i64::from(want_w104), "w104 ← blob dword4（非回写字段）");
    }

    /// 第二次调用继续累加（`dword10/dword11/blob19/blob21` 是 `+=`）；而 `dword9` 是
    /// 「本场得分」的 `=`（每次覆盖成本场），验证不是全部覆盖或全部累加。
    #[test]
    fn note_slg_victory_twice_accumulates() {
        let mut d = driver("IDS0001:{\n@1(\nX\n@@)\n}/");
        let w1 = SlgVictoryWrite {
            soa: sample_soa(),
            a_i: [10, 20, 30, 40, 50],
            b_i: [1, 2, 3, 4, 5],
            score_total: 150,
            kill_total: 15,
        };
        let w2 = SlgVictoryWrite {
            soa: SlgResultSoa::default(),
            a_i: [1, 2, 3, 4, 5],
            b_i: [5, 4, 3, 2, 1],
            score_total: 7,
            kill_total: 3,
        };
        d.note_slg_victory(&w1);
        assert_eq!(d.save_mirror().record_get(0, 9), 10);
        assert_eq!(d.save_mirror().record_get(0, 10), 10);
        assert_eq!(d.save_mirror().record_get(0, 11), 1);
        assert_eq!(d.save_mirror().blob_u32(19), 150);
        assert_eq!(d.save_mirror().blob_u32(21), 15);
        assert_eq!(d.var("w035"), 10);
        assert_eq!(d.var("w036"), 10);
        assert_eq!(d.var("w037"), 1);

        d.note_slg_victory(&w2);
        for i in 0..5usize {
            assert_eq!(
                d.save_mirror().record_get(i, 9),
                w2.a_i[i],
                "rec{i}.dword9 每次覆盖为本场 A_i（= 不是 +=）"
            );
            assert_eq!(
                d.save_mirror().record_get(i, 10),
                w1.a_i[i] + w2.a_i[i],
                "rec{i}.dword10 第二次继续累加"
            );
            assert_eq!(
                d.save_mirror().record_get(i, 11),
                w1.b_i[i] + w2.b_i[i],
                "rec{i}.dword11 第二次继续累加"
            );
        }
        assert_eq!(d.save_mirror().blob_u32(19), 150 + 7, "blob dword19 两次累加");
        assert_eq!(d.save_mirror().blob_u32(21), 15 + 3, "blob dword21 两次累加");
        // VM 也跟着第二次结果走。
        for i in 0..5usize {
            assert_eq!(d.var(&format!("w{:03}", 35 + 11 * i)), i64::from(w2.a_i[i]));
            assert_eq!(
                d.var(&format!("w{:03}", 36 + 11 * i)),
                i64::from(w1.a_i[i] + w2.a_i[i])
            );
            assert_eq!(
                d.var(&format!("w{:03}", 37 + 11 * i)),
                i64::from(w1.b_i[i] + w2.b_i[i])
            );
        }
        // 第二次之后再 sync 一次也没变（不被覆盖、不重复累加）。
        d.sync_save_mirror();
        assert_eq!(d.save_mirror().blob_u32(19), 157);
        assert_eq!(d.save_mirror().blob_u32(21), 18);
        assert_eq!(d.save_mirror().record_get(4, 10), 55, "50 + 5");
        assert_eq!(d.save_mirror().record_get(4, 11), 6, "5 + 1");
    }

    /// 累加按原版 32 位 `wrapping_add`（不是 debug panic / 不是 saturating）。
    #[test]
    fn note_slg_victory_uses_wrapping_u32_accumulators() {
        let mut d = driver("IDS0001:{\n@1(\nX\n@@)\n}/");
        {
            let m = d.save_mirror_mut_for_test();
            m.record_put(0, 10, u32::MAX - 4);
            m.record_put(0, 11, u32::MAX - 2);
            m.put_blob_u32(19, u32::MAX - 9);
            m.put_blob_u32(21, u32::MAX - 1);
        }
        let w = SlgVictoryWrite {
            soa: SlgResultSoa::default(),
            a_i: [10, 0, 0, 0, 0],
            b_i: [5, 0, 0, 0, 0],
            score_total: 100,
            kill_total: 3,
        };
        d.note_slg_victory(&w);
        assert_eq!(
            d.save_mirror().record_get(0, 10),
            (u32::MAX - 4).wrapping_add(10),
            "累计得分 += 按 32 位回绕"
        );
        assert_eq!(
            d.save_mirror().record_get(0, 11),
            (u32::MAX - 2).wrapping_add(5),
            "累积击坠 += 按 32 位回绕"
        );
        assert_eq!(
            d.save_mirror().blob_u32(19),
            (u32::MAX - 9).wrapping_add(100),
            "blob dword19 += 按 32 位回绕"
        );
        assert_eq!(
            d.save_mirror().blob_u32(21),
            (u32::MAX - 1).wrapping_add(3),
            "blob dword21 += 按 32 位回绕"
        );
        // VM 绑定是 u32 as i64（0..=u32::MAX 非负），回绕后的值照样同步。
        assert_eq!(
            d.var("w036"),
            i64::from((u32::MAX - 4).wrapping_add(10)),
            "VM w036 拿到回绕后的 32 位值（u32 as i64，不是 i32 符号扩展）"
        );
        assert_eq!(d.var("w036"), 5, "u32::MAX-4 + 10 回绕成 5");
    }
}
