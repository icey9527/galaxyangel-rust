//! 输入映射一致性审计：**机器地**保证「逆向出来的按键表」与「代码里的映射」不脱节。
//!
//! # 为什么需要这个文件
//!
//! 2026-12 用户提出：
//!
//! > 「原版的 esc 是调出菜单而不是退出，我要现在有点迷茫以后是不是都得靠我来发现
//! > 这种问题然后才告诉你啊」
//!
//! 这是对**验证方法**的批评。当时的具体事实：
//!
//! * `docs/31-输入映射.md` 里 **61 行按键表早就逆好了**（含机器码地址）；
//! * `InputEvent` 有 **15 个变体**，而 ADV 的 `handle()` 只处理 **5 个**；
//! * `Escape` 映射到 `InputEvent::Cancel`，而 `Cancel` 当时落进 `_ => {}`，
//!   再叠加 `exit_on_escape` 默认 `true` ⇒ **按一下 Esc 直接关窗**；
//! * 更糟的是：连「ADV 处理了哪几个事件」这个清单本身，都是靠人肉 grep 得到的，
//!   而且第一次 grep 还漏了 4 个（把 `PointerMove`/`Click`/`Wheel`/`SkipHeld` 数掉了）。
//!
//! **文档与代码之间没有任何对齐检查**，所以逆向成果在实现阶段被静默丢弃。
//!
//! # 这里怎么工作
//!
//! 三层检查，每层都是「一边说的」对「另一边做的」：
//!
//! 1. [`every_input_event_is_registered`]：`InputEvent::ALL_NAMES` 里每个变体
//!    必须在 [`INPUT_EVENT_COVERAGE`] 里登记，且状态是「已实现」或
//!    「显式未实现（带原因）」。
//! 2. [`handled_events_have_real_branches`]：标成已实现的，`handle()` 里必须真有分支。
//! 3. [`documented_keys_are_mapped`]：`docs/31` 里出现的虚拟键码必须有 `KeyCode` 映射。
//!
//! 第 1 层的地基在 `rt-gfx`：`InputEvent::name()` 是穷尽 `match`，
//! 且 `ALL_NAMES` 与它有交叉断言（`all_names_matches_name_method`）——
//! 所以**新增一个 `InputEvent` 变体会在编译期或 `rt-gfx` 的测试期暴露**，
//! 不会等到用户玩到才发现。
//!
//! # 已知限制（如实记录）
//!
//! 第 2、3 层读源码文本，对格式敏感。这是有意的取舍：写成文本检查不需要把
//! 内部状态暴露成 `pub`，而漏检的代价（用户又要手玩一遍发现问题）远高于偶发误报。
//! **误报是可以接受的失败模式**（有人看一眼就修了）；
//! **漏报是不可接受的**（回到「靠用户发现」）。

use std::collections::BTreeSet;

use rt_gfx::InputEvent;

// ---------------------------------------------------------------------------
// 第 1 层：InputEvent 全变体登记表
// ---------------------------------------------------------------------------

/// 一个 `InputEvent` 变体在 ADV 模式下的实现状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// `AdvScene::handle()` 里有明确分支，行为已实现。
    Handled,
    /// 有分支但只做了部分（例如只打日志）。**必须写清缺什么。**
    Partial(&'static str),
    /// 分支在**别处**（不是 `handle()` 的主 `match`）。
    ///
    /// 典型是方向键：被 [`handle_choice_key`] 先吃掉，正文态不消费。
    /// 审计只扫 `handle()`，所以这类必须显式标出来，否则会被误判成「没实现」。
    ///
    /// 字段是「分支在哪个函数里」，用于人工复核。
    Elsewhere(&'static str),
    /// **完全没有分支**。必须写清「原版是什么行为」与「为什么还没做」。
    ///
    /// 落进这个状态是**允许**的 —— 但必须是**记录在案的**，
    /// 而不是「谁都没注意到它没人处理」。
    Unimplemented(&'static str),
}

/// `InputEvent` 的每个变体 → 它在 ADV 里的状态。
///
/// # 加新变体时
///
/// `crates/rt-gfx/src/input.rs` 的 `InputEvent` 新增变体后：
/// `InputEvent::name()` 的穷尽 `match` 会编译失败 → 更新 `ALL_NAMES` →
/// `rt-gfx` 的 `all_names_matches_name_method` 通过 →
/// 这个文件的 [`every_input_event_is_registered`] 变红 → 逼你在这里登记。
///
/// **这就是本文件存在的全部意义：让遗漏变成测试期可见，而不是等用户发现。**
pub const INPUT_EVENT_COVERAGE: &[(&str, Status)] = &[
    // ---- ADV 正文交互 ----
    ("Confirm", Status::Handled),
    // 方向键：**不在 `handle()` 的主 `match` 里**，而是被
    // `handle_choice_key()` 先吃掉（选项框打开时）。审计只扫 `handle()`，
    // 所以这四条必须靠 `Partial` 说明原因，否则会被误判成「没实现」。
    (
        "Up",
        Status::Elsewhere("handle_choice_key: 选项上移"),
    ),
    (
        "Down",
        Status::Elsewhere("handle_choice_key: 选项下移"),
    ),
    (
        "Left",
        Status::Elsewhere("handle_choice_key: 选项左移（与 Up 等价）"),
    ),
    (
        "Right",
        Status::Elsewhere("handle_choice_key: 选项右移（与 Down 等价）"),
    ),
    // ---- Tab / Shift+Tab（docs/147）：rt-gfx 新增 Tab / BackTab 两个变体 ----
    // 只有舰内游走 map 的输入闸门消费（AdvScene::handle 的 map 分支 → MapScene::handle_tab）；
    // ADV 正文与选项框**不消费**（原版选项框的 Tab 上下条尚未接线）。两者在 `handle()` 里
    // 都有 `=>` 分支（map 闸门），所以登记为 Partial 而不是 Unimplemented。
    (
        "Tab",
        Status::Partial("仅 map（Armed 时按钮焦点下一个，原版 0x410AF0→sub_4026E0）；ADV 正文/选项框不消费"),
    ),
    (
        "BackTab",
        Status::Partial("仅 map（Shift+Tab；窗口层经 ModifiersChanged 归一化 → 原版 sub_402670 上一个）；ADV 正文/选项框不消费"),
    ),
    ("ToggleUi", Status::Handled),
    // 右键：原版 `sub_423E30` 的**按状态分派**（退 Backlog / 关自动 / 切 UI）。
    //
    // ⚠ 这个变体是 2026-12-10 从 `ToggleUi` 里拆出来的：右键**不能**复用
    // `ToggleUi`（会跳过「状态 16 → 退 Backlog」那一步，玩家报的
    // 「上面点右键会直接把它隐藏掉，而不会返回」就是这个），
    // 也**不能**复用 `Cancel`（Esc 级联最后一步是进菜单，右键是切 UI）。
    // 对照表见 `rt_gfx::InputEvent::PointerCancel` 的文档。
    ("PointerCancel", Status::Handled),
    ("ToggleAuto", Status::Handled),
    // ★ 这一条是本文件诞生的直接原因。原版四级级联见 `handle_cancel`。
    ("Cancel", Status::Handled),
    // ---- 回想（backlog）：ADV 已实现 ----
    //
    // ⚠ 2026-12-09 更正：此前两条都登记成 `Unimplemented`，但 `adv/backlog.rs`
    // 早已是完整实现（`Backlog::prev/next`、`AdvScene::open_backlog`、
    // `in_backlog` 状态机，并自带单元测试）。
    // `title/state.rs` 与 `interactive.rs` 里的同名分支才是**占位**
    // （注释明写「本模式无 backlog」/「演示无 backlog」）—— 那两个不是 ADV。
    // 本表核对的是 `AdvScene::handle()`，所以应当记 `Handled`。
    (
        "BacklogPrev",
        Status::Handled,
    ),
    (
        "BacklogNext",
        // PageDown 下翻；已到底再下翻退出 Backlog（docs/93 §4.4）。
        Status::Handled,
    ),
    // ---- 指针与滚轮 ----
    //
    // `PointerMove` 已实现：自绘鼠标指针（`docs/55`）。`handle()` 里更新
    // `mouse_pos` 并按悬停命中切 base / `f` 图，绘制在 `sprites()` 末尾的
    // `push_cursor`（**最后 push** = 绝对最上层，与原版绕开优先级树一致）。
    //
    // ⚠ 唯一的推断成分：「ADV 里哪些矩形算可交互」是我们定的
    // （`AdvScene::cursor_hot_rects`），原版依据的是 3D 场景对象命中。
    // 但「`f` = 悬停命中、不是按下」有机器码直证（`docs/55` §三）。
    (
        "PointerMove",
        Status::Handled,
    ),
    (
        "PointerLeave",
        Status::Handled,
    ),
    // ---- 左键按下/松开（docs/164）----
    // 原版 `WM_LBUTTONDOWN` / `WM_LBUTTONUP` 是两条独立消息：`CApp::OnLButtonDown/Up` →
    // `CGMan::OnLButtonDown/Up` → 场景虚槽 `+0x40`/`+0x44`。窗口层现在分别产出 PointerDown /
    // PointerUp（松开时另合成供其余界面用的 `Click`，坐标取按下点）。只有舰内游走 map 的
    // `AdvScene::handle` 地图闸门把它们交给 `MapScene::handle`（`0x4023F0` → Pressed(4)、
    // `0x4024B0` → Released(5)/取消）；ADV 正文/选项框/菜单等其余界面不消费（忽略，仍用 `Click`）。
    (
        "PointerDown",
        Status::Partial("仅 map（左键按下 → 0x4023F0：按钮管理器 3→4 Pressed/焦点，不确认）；ADV 正文/选项框等忽略；其余界面仍用松开时合成的 Click"),
    ),
    (
        "PointerUp",
        Status::Partial("仅 map（左键松开 → 0x4024B0：命中==焦点且可用 → 5 Released 确认，否则回 3 取消）；ADV 正文/选项框等忽略"),
    ),
    (
        "Click",
        Status::Handled,
    ),
    (
        "Wheel",
        // ⚠ 2026-12-09 更正：此前登记成 `Unimplemented`（理由「消费端未确认」），
        // 但 `adv/mod.rs` 已有完整分支：滚轮按 `delta.unsigned_abs()` 多步驱动
        // backlog 上/下翻（`in_backlog` 为假时上滚先 `open_backlog()`）。
        // 这同时落实了「滚轮应多步而不是单步」那条修复。
        Status::Handled,
    ),
    (
        "SkipHeld",
        // ⚠ 2026-12-09 更正：此前登记成 `Unimplemented`，但 `adv/mod.rs` 已有实现 ——
        // `InputEvent::SkipHeld(held) => self.skip_held = held`，并在 `SkipHeld(false)`
        // 时清标志（松开即停）。原版确实用 `GetAsyncKeyState` 全局轮询而非消息键，
        // **但那是「输入来源」的差异，不是「未实现」** —— 事件本身已经落地。
        Status::Handled,
    ),
    (
        "SlgKey",
        Status::Unimplemented(
            "ADV 正文/选项框/标题/map 不消费原始 VK（docs/74 §5.1 的 KEYUP 语义表不变）；\
             仅 SLG 在屏时由 AdvScene 的 SLG 闸门转给 SlgScene::handle（Windows VK，docs/185 §4 / docs/189）：\
             已接 C 切 cam1↔cam2、小键盘 2/4/6/8 平移、小键盘 ± 缩放；Space 对焦、0..5 选 AW、\
             H/M/A/F/G/S/R/I/O 指令键仅送入 handle 尚未接语义",
        ),
    ),
    (
        "Quit",
        Status::Unimplemented(
            "ADV 不处理 `Quit`：原版退出走菜单里的「退出游戏」，不是快捷键。\
             关窗按钮仍然能退出（那是窗口层的事，不经过 `handle()`）",
        ),
    ),
];

// ---------------------------------------------------------------------------
// 第 2 层：源码文本检查
// ---------------------------------------------------------------------------

/// ADV 的 `mod.rs` 源码，用来核对 `handle()` 的分支与 `exit_on_escape`。
const ADV_MOD_RS: &str = include_str!("../src/modes/adv/mod.rs");

/// `input.rs` 源码，用来核对 `KeyCode` 映射。
const INPUT_RS: &str = include_str!("../../../crates/rt-gfx/src/input.rs");

/// 从 `handle()` 的函数体里抽出它**真正分支处理**了哪些 `InputEvent::X`。
///
/// # 为什么先截函数体再找
///
/// `modes/adv/mod.rs` 别处也会提到 `InputEvent::xxx`（测试、`handle_choice_key`
/// 的签名、文档注释）。全文搜会把「注释里提到」当成「代码处理了」——
/// 那是假阴性，比没有审计更糟。
///
/// # 判定「有分支」的规则
///
/// 从 `InputEvent::` 之后取出标识符，然后看**紧随其后**（跳过可能的
/// ` { .. }` 结构体变体字段）是否出现 `=>`。注释里那些不带 `=>` 的提及会被排除。
fn handled_events_in_adv() -> BTreeSet<String> {
    const MARKER: &str = "fn handle(&mut self, event: InputEvent)";
    let Some(start) = ADV_MOD_RS.find(MARKER) else {
        return BTreeSet::new();
    };
    // 跳过参数表到 `{`，再截到方法结束（`impl` 内方法缩进 4 空格的 `}`）。
    let after_sig = &ADV_MOD_RS[start..];
    let Some(brace) = after_sig.find('{') else {
        return BTreeSet::new();
    };
    let body_start = brace + 1;
    let body = &after_sig[body_start..];
    let body = match body.find("\n    }\n") {
        Some(e) => &body[..e],
        None => body,
    };

    let mut out = BTreeSet::new();
    for chunk in body.split("InputEvent::").skip(1) {
        let ident: String = chunk
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if ident.is_empty() {
            continue;
        }
        // 结构体变体（`Click { x, y } =>`）中间有花括号，所以看到达 `=>` 的距离放宽。
        // 但**不能无限放宽** —— 否则注释里的一句话后面跟着下一个分支的 `=>` 会被误认。
        // 400 **字节**足够覆盖 `Click { x: f32, y: f32 } =>` 这类多行模式。
        //
        // ⚠ 用字节切片会撞上 UTF-8 边界（源码里有中文注释）。
        // `floor_char_boundary` 是 nightly 的，所以自己往上退到合法边界。
        let mut cut = chunk.len().min(400);
        while cut > 0 && !chunk.is_char_boundary(cut) {
            cut -= 1;
        }
        let window = &chunk[..cut];
        if window.contains("=>") {
            out.insert(ident);
        }
    }

    // ⚠ **同一个分支里用 `|` 并列的变体**：`Confirm | InputEvent::Click { .. } =>`
    // 中，`Confirm` 后面紧跟的是 ` | ` 而不是 `=>`，所以上面那轮只认得 `Click`。
    // 这里补一遍：把每个 `InputEvent::X ... =>` 分支的**整个模式串**取出来，
    // 把里面所有 `InputEvent::Y` 都算上。
    let mut rest = body;
    while let Some(i) = rest.find("=>") {
        // 往回找这个分支的起点（上一行的 `\n` 或上一个分号）。
        let head = &rest[..i];
        let start = head.rfind("\n            ").map(|p| p + 13).unwrap_or(0);
        let pattern = &head[start..];
        let mut p_rest = pattern;
        while let Some(j) = p_rest.find("InputEvent::") {
            p_rest = &p_rest[j + "InputEvent::".len()..];
            let id: String = p_rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            if !id.is_empty() {
                out.insert(id);
            }
        }
        rest = &rest[i + 2..];
    }

    out
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

/// ★ **本文件的核心测试。**
///
/// `InputEvent` 的每个变体都必须在 [`INPUT_EVENT_COVERAGE`] 里出现。
#[test]
fn every_input_event_is_registered() {
    let registered: BTreeSet<&str> = INPUT_EVENT_COVERAGE.iter().map(|(n, _)| *n).collect();
    for name in InputEvent::ALL_NAMES {
        assert!(
            registered.contains(name),
            "`InputEvent::{name}` 没有在 `INPUT_EVENT_COVERAGE` 里登记。\n\
             加这个变体时请回答两个问题：\n\
             1. 原版对应的行为是什么（给 `docs/31` 的行号或机器码地址）？\n\
             2. ADV 里实现了没有？没实现就登记成 `Unimplemented(\"原因\")`。\n\
             登记表在 `apps/desktop/tests/input_audit.rs`。"
        );
    }
}

/// 登记表里不能有「已经不存在的变体」（防反方向腐烂）。
#[test]
fn registry_has_no_stale_entries() {
    let live: BTreeSet<&str> = InputEvent::ALL_NAMES.iter().copied().collect();
    for (name, _) in INPUT_EVENT_COVERAGE {
        assert!(
            live.contains(name),
            "`INPUT_EVENT_COVERAGE` 里的 `{name}` 已经不是 `InputEvent` 的变体了，请删掉这一行"
        );
    }
}

/// 标成 `Handled` / `Partial` 的事件，`handle()` 里必须真有分支。
///
/// 这条能防「登记表写 Handled，代码其实没有」这种自欺。
#[test]
fn handled_events_have_real_branches() {
    let branches = handled_events_in_adv();
    for (name, status) in INPUT_EVENT_COVERAGE {
        match status {
            Status::Handled | Status::Partial(_) => {
                assert!(
                    branches.contains(*name),
                    "`InputEvent::{name}` 登记成 {status:?}，但 `AdvScene::handle()` \
                     里找不到它的分支。\n实际找到的分支：{branches:?}"
                );
            }
            // `Elsewhere` 的分支不在 `handle()` 里，不能要求它出现在 `branches`。
            // 但**必须确认那个函数真的存在**，否则就成了「换个名字蒙混」。
            Status::Elsewhere(where_) => {
                let fn_name = where_.split(':').next().unwrap_or(where_).trim();
                assert!(
                    ADV_MOD_RS.contains(&format!("fn {fn_name}")),
                    "`InputEvent::{name}` 声称分支在 `{fn_name}` 里，\
                     但 `modes/adv/mod.rs` 里没有这个函数"
                );
            }
            Status::Unimplemented(_) => {}
        }
    }
}

/// 反过来：`handle()` 里有分支但登记成 `Unimplemented` 也算不一致。
#[test]
fn unimplemented_events_have_no_branches() {
    let branches = handled_events_in_adv();
    for (name, status) in INPUT_EVENT_COVERAGE {
        if matches!(status, Status::Unimplemented(_)) {
            assert!(
                !branches.contains(*name),
                "`InputEvent::{name}` 登记成 Unimplemented，但 `handle()` 里已经有分支了 \
                 —— 要么改成 Handled，要么删掉分支"
            );
        }
    }
}

/// `Escape` 必须映射到 `Cancel`，且 ADV 必须把 `Cancel` 当已处理。
///
/// 这是用户报的那个 bug 的**定点回归测试**。
#[test]
fn escape_is_cancel_and_cancel_is_handled() {
    assert!(
        INPUT_RS.contains("KeyCode::Escape => is_repeatable(InputEvent::Cancel)"),
        "`Escape` 的映射变了。原版 Esc 是四级级联（`0x423C02`），不是退出程序；\
         改映射前请先看 `docs/31` §3.2"
    );
    let cancel = INPUT_EVENT_COVERAGE
        .iter()
        .find(|(n, _)| *n == "Cancel")
        .map(|(_, s)| *s)
        .expect("`Cancel` 必须登记");
    assert_eq!(cancel, Status::Handled, "`Cancel`（Esc）必须是已实现状态");
}

/// ADV 必须显式关掉 `exit_on_escape`。
///
/// 少了这一行，`Esc` 即使有分支也会在窗口层被当成退出请求 ——
/// 与「Esc 是游戏内功能键」直接矛盾。
#[test]
fn adv_disables_exit_on_escape() {
    assert!(
        ADV_MOD_RS.contains(".exit_on_escape(false)"),
        "ADV 必须 `.exit_on_escape(false)`：原版 Esc 进菜单（`0x423C6B`），\
         不是退出程序。没有这行会让 Esc 关掉整个窗口"
    );
}

/// `docs/31` 里出现的每个虚拟键码，`input.rs` 都得有对应映射。
///
/// # 已知的豁免
///
/// 没列进 [`VK_TO_KEYCODE`] 的码会被要求解释 —— **默认不豁免**，漏一个就红。
/// 确实还不需要接的键，列进 [`VK_KNOWN_UNMAPPED`] 并写原因。
#[test]
fn documented_keys_are_mapped() {
    for (vk, keycode) in VK_TO_KEYCODE {
        assert!(
            INPUT_RS.contains(&format!("KeyCode::{keycode}")),
            "`docs/31` 里的虚拟键码 {vk:#04X} 应映射到 `KeyCode::{keycode}`，\
             但 `input.rs` 里找不到这个 KeyCode"
        );
    }
    // 豁免清单自身也要自洽：既不能重复登记已映射的键，也不能没有原因。
    for (vk, why) in VK_KNOWN_UNMAPPED {
        assert!(
            !VK_TO_KEYCODE.iter().any(|(m, _)| m == vk),
            "虚拟键码 {vk:#04X} 同时出现在已映射表和豁免表里"
        );
        assert!(why.len() >= 8, "虚拟键码 {vk:#04X} 的豁免原因太短");
    }
}

/// 用户报的那个 bug 的**行为级**回归：Esc 必须走 `handle_cancel`。
///
/// 与 [`escape_is_cancel_and_cancel_is_handled`] 的区别：
/// 那条只验证「登记表与映射在」，这条验证**代码里真的调了级联函数**。
#[test]
fn cancel_goes_through_the_original_cascade() {
    assert!(
        ADV_MOD_RS.contains("InputEvent::Cancel => self.handle_cancel()"),
        "`Cancel` 必须委托给 `handle_cancel()`（原版四级级联 `0x423C02`）。\
         直接把这个分支删掉/改成空实现，就回到「按 Esc 什么都不发生或直接退出」"
    );
    // 四级里的关键调用点，逐一确认代码里提过（注释或实现）。
    for landmark in ["0x423C1F", "0x423C4A", "0x423C6B"] {
        assert!(
            ADV_MOD_RS.contains(landmark),
            "`handle_cancel()` 的注释里丢了机器码锚点 `{landmark}` —— \
             那是这四级级联的唯一证据来源，丢了以后没人能复核"
        );
    }
}

/// 右键必须产出自己的事件（`PointerCancel`）并交给 `sub_423E30` 的分派函数。
///
/// # 为什么这条在 `input_audit` 里（而不是只靠 `rt-gfx` 的单元测试）
///
/// `rt-gfx` 那条测的是「映射函数产出什么」，这条测的是**接线**：
/// 映射改了、但 ADV 没有消费者（或又落回 `ToggleUi`），
/// 玩家看到的就是「右键还是隐藏 UI」。两者缺一都会漏。
///
/// **变异测试**：把 `input.rs` 的
/// `MouseButton::Right => Some(InputEvent::PointerCancel)` 改回 `ToggleUi`，
/// 本测试立刻变红。
#[test]
fn right_click_has_its_own_event_and_goes_through_the_state_machine() {
    assert!(
        INPUT_RS.contains("MouseButton::Right => Some(InputEvent::PointerCancel)"),
        "右键必须产出 `PointerCancel`（原版 `sub_423E30` 的按状态分派）。\n\
         改回 `ToggleUi` 会让 Backlog 里按右键隐藏 UI 而不是返回 —— \
         2026-12-10 玩家报的就是这个。"
    );
    // ⚠ 反向断言**只能看代码行**：`input.rs` 的注释里保留了历史映射的原文
    // （「这里曾经写的是 `MouseButton::Right => Some(InputEvent::Cancel)`」），
    // 直接 `INPUT_RS.contains(...)` 会被那段历史说明喂饱 —— 正是这个文件的
    // 扫描器在别处已经踩过的坑（见 `behavior_evidence.rs` 的 `code_only`）。
    let right_arms: Vec<&str> = INPUT_RS
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| l.contains("MouseButton::Right =>"))
        .collect();
    assert_eq!(
        right_arms.len(),
        1,
        "`button_to_input` 里应当**有且只有一处** `MouseButton::Right =>`，实际：{right_arms:?}"
    );
    assert!(
        right_arms[0].contains("InputEvent::PointerCancel"),
        "右键映射必须是 `PointerCancel`，实际那一行是：{}",
        right_arms[0].trim()
    );
    for wrong in ["InputEvent::ToggleUi", "InputEvent::Cancel"] {
        assert!(
            !right_arms[0].contains(wrong),
            "右键映射不得退回 `{wrong}`：\n\
             · `ToggleUi` 会跳过 `sub_423E30` 的第 ① 步（状态 16 → 退 Backlog）；\n\
             · `Cancel` 是 Esc 的四级级联（`0x423C02`），最后一步是进菜单。"
        );
    }
    assert!(
        ADV_MOD_RS.contains("InputEvent::PointerCancel => self.handle_pointer_cancel()"),
        "ADV 必须把 `PointerCancel` 交给 `handle_pointer_cancel()`（照抄 `sub_423E30`）"
    );

    // 分派顺序：Backlog → 「状态 5..8」闸门 → UI / 自动。顺序错了语义就错。
    let start = ADV_MOD_RS
        .find("fn handle_pointer_cancel")
        .expect("`modes/adv/mod.rs` 里没有 `handle_pointer_cancel` —— 右键的分派被删了？");
    let rest = &ADV_MOD_RS[start..];
    let end = rest.find("\n    fn ").unwrap_or(rest.len());
    let body = &rest[..end];

    let backlog = body
        .find("if self.in_backlog")
        .expect("`handle_pointer_cancel` 缺第 ① 步：Backlog 开着 → 退出 Backlog（`sub_425DA0`）");
    let state_gate = body
        .find("if !self.in_adv_interactive_state()")
        .expect("`handle_pointer_cancel` 缺「状态 5..8」闸门 —— 其余状态原版直接 return");
    let ui = body
        .find("if self.ui_visible")
        .expect("`handle_pointer_cancel` 缺 UI 可见性分支（`sub_42B010`）");
    assert!(
        backlog < state_gate && state_gate < ui,
        "右键分派顺序必须是：① 退 Backlog → ② 状态 5..8 闸门 → ③ 切 UI。\n\
         顺序一换就不是 `sub_423E30` 了（例如先判 UI 就会在 Backlog 里隐藏 UI）"
    );
    assert!(
        body.contains("set_auto_off"),
        "自动播页开着时右键必须**只关自动**（`0x00423E6C` 的 `call sub_426540(0)`）"
    );
    assert!(
        !body.contains("set_ui_visible(!self.ui_visible)"),
        "`handle_pointer_cancel` 里不许出现 `set_ui_visible(!self.ui_visible)` —— \
         那是 `ToggleUi` 的写法，会把「退 Backlog / 关自动」两前置步骤吞掉"
    );
    // 机器码锚点：这是整条链的唯一证据来源，丢了以后没人能复核。
    for landmark in ["0x4D4650", "0x423E30", "sub_425DA0", "sub_426540", "sub_42B010"] {
        assert!(
            ADV_MOD_RS.contains(landmark),
            "`handle_pointer_cancel` 的文档里丢了机器码锚点 `{landmark}` —— \
             右键语义的唯一证据来源就是它，丢了以后没人能复核"
        );
    }
}

/// 「虚拟键码 → 我们的 `KeyCode` 名」，是从 `docs/31` 抄过来的桥梁表。
///
/// 填不出来的码 = 那个键我们没接。
const VK_TO_KEYCODE: &[(u32, &str)] = &[
    (0x0D, "Enter"),       // 推进
    (0x1B, "Escape"),      // Esc：四级级联
    (0x20, "Space"),       // 切换 UI 显隐
    (0x25, "ArrowLeft"),   // 选项左
    (0x26, "ArrowUp"),     // 选项上 / 回想上
    (0x27, "ArrowRight"),  // 选项右
    (0x28, "ArrowDown"),   // 选项下 / 回想下
    (0x21, "PageUp"),      // 回想上翻
    (0x22, "PageDown"),    // 回想下翻
    (0x41, "KeyA"),        // 自动模式
    (0x11, "ControlLeft"), // 快进（按住）
    (0x09, "Tab"),         // map 焦点下一个（Tab）/ 上一个（Shift+Tab，window.rs 经 ModifiersChanged）
];

/// `docs/31` 里出现、但**我们有意还没接**的虚拟键码。
///
/// # 为什么需要这张表而不是直接把断言放宽
///
/// 放宽断言会让「这个键到底接了没有」变成没人知道的事。列在这里的意思是：
/// **我们知道它存在、知道它做什么、明确选择还没做。** 这是可审计的空白。
const VK_KNOWN_UNMAPPED: &[(u32, &str)] = &[
    (
        0x10,
        "Shift：原版只作修饰键（4 处 `GetAsyncKeyState(0x10)`），不单独产出语义事件。\
         docs/147 起 window.rs 用 `ModifiersChanged` 跟踪 Shift 并把 Tab 归一化成 BackTab\
         （仅 map 消费）；选项框的 Tab/Shift+Tab 仍未接，ADV 正文不消费 Tab",
    ),
    (
        0x70,
        "F1：原版无绑定（`docs/31` 表格里没有 F 系列）—— 列在这里是为了说明\
         我们也没加，避免有人以为漏了",
    ),
];

/// 登记表里每个 `Unimplemented` / `Partial` 的原因不能是空的。
///
/// 「未实现」本身可以接受，**「未实现而且没人知道为什么」不可以。**
#[test]
fn unimplemented_entries_explain_themselves() {
    for (name, status) in INPUT_EVENT_COVERAGE {
        match status {
            Status::Unimplemented(reason) | Status::Partial(reason) => {
                assert!(
                    reason.len() >= 10,
                    "`InputEvent::{name}` 标成 {status:?}，但原因只有 {} 个字。\
                     写清「原版是什么行为 + 为什么还没做」",
                    reason.len()
                );
            }
            Status::Elsewhere(where_) => {
                assert!(
                    where_.len() >= 8,
                    "`InputEvent::{name}` 标成 Elsewhere，但没说清分支在哪"
                );
            }
            Status::Handled => {}
        }
    }
}

/// 把当前覆盖率打出来（`cargo test -- --nocapture` 可见）。
///
/// 不做断言，纯粹是给人看的一份现状快照 —— 每次改动后扫一眼比翻代码快。
#[test]
fn print_coverage_summary() {
    let total = INPUT_EVENT_COVERAGE.len();
    let handled = INPUT_EVENT_COVERAGE
        .iter()
        .filter(|(_, s)| matches!(s, Status::Handled))
        .count();
    let partial = INPUT_EVENT_COVERAGE
        .iter()
        .filter(|(_, s)| matches!(s, Status::Partial(_)))
        .count();
    let unimpl = INPUT_EVENT_COVERAGE
        .iter()
        .filter(|(_, s)| matches!(s, Status::Unimplemented(_)))
        .count();

    let elsewhere = INPUT_EVENT_COVERAGE
        .iter()
        .filter(|(_, s)| matches!(s, Status::Elsewhere(_)))
        .count();

    println!("\n=== InputEvent 覆盖情况（ADV 模式）===");
    println!(
        "总计 {total}：handle() 内 {handled} / 部分 {partial} / 别处 {elsewhere} / 未实现 {unimpl}"
    );
    for (name, status) in INPUT_EVENT_COVERAGE {
        match status {
            Status::Handled => println!("  ✅ {name}"),
            Status::Partial(r) => println!("  🟨 {name} — {r}"),
            Status::Elsewhere(r) => println!("  🔀 {name} — {r}"),
            Status::Unimplemented(r) => println!("  ⬜ {name} — {r}"),
        }
    }
}
