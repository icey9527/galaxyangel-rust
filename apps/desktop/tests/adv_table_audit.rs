//! `Adv.tbl` 全表审计：**40 条记录，一条都不许「没被提到」**。
//!
//! # 这个文件为什么存在
//!
//! 用户 2026-12 问：
//!
//! > 「怎么感觉ui界面弄的不完整呢，咱们能认真检查吗」
//!
//! 查出来的根因是：`Adv.tbl` 有 **40 条**记录，而 `ui_layout.rs` 只硬编码了
//! **10 个**窗口名（[`crate::ui_layout::WINDOW_KEYS`]），剩下 **28 项按钮**
//! 从来没有代码读过。**没有「全表覆盖」检查，漏掉的东西不会自己冒出来。**
//!
//! # 这里的做法
//!
//! 和 `input_audit.rs` 同一套路，只是审计对象从「事件枚举」换成「配置表记录」：
//!
//! 1. [`ADV_TABLE_COVERAGE`] 把 40 条记录全部登记一遍，每条给一个状态
//! 2. [`every_adv_record_is_classified`] —— 表里有、清单里没有 ⇒ 红
//! 3. [`coverage_has_no_stale_entries`] —— 清单里有、表里没有 ⇒ 红
//! 4. [`implemented_records_have_real_readers`] —— 标「已实现」的，
//!    代码里必须真有读它名字的地方
//!
//! # 为什么第 4 条要查「读它的名字」
//!
//! 因为「实现了」这句话太空。真正的证据是：**代码里出现了这个资源名的来源**。
//! 而资源名只能来自 `Adv.tbl` —— 硬编码文件名是用户明令禁止的
//! （「资源必须还用原来那些只是更换启动器」）。
//!
//! 所以标 `Implemented` 的记录，要么它的名字出现在 `ui_layout.rs` 的
//! `WINDOW_KEYS` / `SEL_BAR` 里，要么它的**数字下标**出现在 `ui_buttons.rs` 的
//! 槽位表里。两者都是「从表读」，不是硬编码。
//!
//! # 已知限制
//!
//! 第 4 条检查的是**间接证据**（下标或键名出现在正确的位置），不是运行期实测。
//! 真正的验收还是要跑起来看画面 —— 但它能把「完全没人管」变成「测试变红」。

use std::collections::BTreeSet;

// ---------------------------------------------------------------------------
// 登记表
// ---------------------------------------------------------------------------

/// 一条 `Adv.tbl` 记录在代码里的状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 有代码从表里读它，并且已经画/用在画面上了。
    Implemented,
    /// 有代码读它，但**还没确认用在哪里**（例如 B/C 组按钮）。
    Loaded,
    /// 完全没有代码读它。**必须写清原版依据与为什么没做。**
    Unimplemented(&'static str),
}

/// 一条记录的登记项。
#[derive(Debug, Clone, Copy)]
pub struct Record {
    /// `Adv.tbl` 里的 `id`。命名条目是 `0xFFFF_FFFF`。
    pub id: u32,
    /// 记录名（命名条目的 key；数字下标的 name 全是 `ADV`）。
    ///
    /// 数字下标条目这里填**值**（资源文件名），因为那才是能对上的东西。
    pub name: &'static str,
    pub status: Status,
}

/// `ui_layout.rs` 里 10 个窗口键，**但只有 8 个在 `Adv.tbl`**。
///
/// # 这是一个真实踩过的坑
///
/// 第一版我按 `ui_layout::WINDOW_KEYS` 的 10 个键去登记 `Adv.tbl` 的命名条目，
/// 数量对不上（以为 12 条，实际也是 12 条但内容不同）。实测 + `docs/09:188` 才搞清：
///
/// > `TIME_WIN` / `SEMICOLON` 只来自 `map.tbl` 的 `ADV` 段，其余 8 个来自 `Adv.tbl`
///
/// 所以 `Adv.tbl` 的命名条目是这 **12** 条：
/// `PATH` + `001` + 8 个窗口 + 2 个选择条。
///
/// **`TIME_WIN` / `SEMICOLON` 不在本表** —— 把它们写进这个审计会永久失败，
/// 而且会掩盖真正的问题（它们在 `map.tbl` 里有没有被正确读）。
const ADV_TABLE_NAMED_KEYS: [&str; 12] = [
    "PATH",
    "001",
    "TALK_WIN",
    "FACE_WIN",
    "PLACE_WIN",
    "ITEM_WIN",
    "BS_WIN",
    "TELOP_WIN",
    "SEL_WIN1",
    "SEL_WIN2",
    "SEL_BAR1",
    "SEL_BAR2",
];

/// **`Adv.tbl` 全部 40 条记录。**
///
/// 分组依据是 `docs/11-IIDX格式与UI配置.md` §3.3、`docs/56-ADV按钮系统.md`，
/// 以及 `tools/iidx_dump.py dump Adv.tbl` 的实测输出：
///
/// * 命名条目 **12 条**（见 [`ADV_TABLE_NAMED_KEYS`]）
/// * 数字下标条目（`name = "ADV"`）**28 条**：22 个 T32 按钮 + 6 个 TAN
///
/// 12 + 28 = 40。
pub const ADV_TABLE_COVERAGE: &[Record] = &[
    // ===== 命名条目：资源根路径 =====
    Record {
        id: u32::MAX,
        name: "PATH",
        status: Status::Implemented,
    },
    // ===== 命名条目：10 个窗口与选择条（ui_layout.rs 的 WINDOW_KEYS + SEL_BAR）=====
    Record {
        id: u32::MAX,
        name: "TALK_WIN",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "FACE_WIN",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "PLACE_WIN",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "ITEM_WIN",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "BS_WIN",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "SEL_WIN1",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "SEL_WIN2",
        status: Status::Implemented,
    },
    Record {
        id: u32::MAX,
        name: "TELOP_WIN",
        status: Status::Implemented,
    },
    // ⚠ `SEMICOLON` 也**不在这张表**（同 `TIME_WIN`，来自 `map.tbl`）。
    // 选择条不是 WINDOW_KEYS 里的（它们是「条」不是「窗」），由 choice.rs 画。
//
// ⚠ **它们是 `Loaded` 不是 `Implemented`**：最近一次核对发现 `choice.rs` 里
// `SEL_BAR1_RESOURCE = "pasbar.t32"` 是**硬编码字面量**，没有从 `Adv.tbl` 读。
// 违反了用户「资源必须还用原来那些」的要求 —— 表里那条改了名，代码会静默用错图。
//
// 审计的职责就是把这种「看起来实现了、其实绕过了表」的情况标出来。
// 等 `mod.rs` 改成读表 + 传资源名进来，才能改成 `Implemented`。
Record {
    id: u32::MAX,
    name: "SEL_BAR1",
    status: Status::Loaded,
},
Record {
    id: u32::MAX,
    name: "SEL_BAR2",
    status: Status::Loaded,
},
    // ===== 命名条目：道具图标（容器里不存在）=====
    Record {
        id: u32::MAX,
        name: "001",
        status: Status::Unimplemented(
            "`paitm00.t32`：`docs/11` §3.3 记录的值是 `paitm00.t32`，\
             但**在容器里找不到**（实测 hash 未命中）。看名字是道具图标的第 0 张，\
             而 `ITEM_WIN`（`paiwin.t32`）已实现为空框 —— 没有图标所以框是空的。\
             需要先查清道具图标表在哪（可能不在 `Adv.tbl` 里）",
        ),
    },
    // ===== 数字下标 0..=27：22 个 T32 按钮 + 6 个 TAN =====
    //
    // 22 个 T32 全部由 `ui_buttons.rs` 的槽位表按**数字下标**读取：
    // - A 组（`id 1..3` 常态、`5..7` 悬停 f 态）：`@1(` 对话框模式已接线出画面；
    // - B 组（`id 11..13` 常态、`15..17` 悬停 f 态）：`@0(` `TELOP_WIN` 旁白模式已接线出画面；
    // - `id 9 / 19`（`b` 灰暗禁用态）与 C 组（`id 20..27` Backlog 按钮）保持 `Loaded`（尚未接动画禁用/Backlog）。
    //
    // A 组（4384/4386）= 对话框 `@1(` 按钮栏，常态与悬停 f 态**已接线出画面**。
    Record {
        id: 1,
        name: "pabtn03.t32",
        status: Status::Implemented,
    },
    Record {
        id: 2,
        name: "pabtn02.t32",
        status: Status::Implemented,
    },
    Record {
        id: 3,
        name: "pabtn01.t32",
        status: Status::Implemented,
    },
    Record {
        id: 5,
        name: "pabtn03f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 6,
        name: "pabtn02f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 7,
        name: "pabtn01f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 9,
        name: "pabtn01b.t32",
        status: Status::Loaded,
    },
    // B 组（6416/6418）= `@0(` `TELOP_WIN` 旁白模式按钮栏，常态与悬停 f 态**已接线出画面**。
    Record {
        id: 11,
        name: "pabtn13.t32",
        status: Status::Implemented,
    },
    Record {
        id: 12,
        name: "pabtn12.t32",
        status: Status::Implemented,
    },
    Record {
        id: 13,
        name: "pabtn11.t32",
        status: Status::Implemented,
    },
    Record {
        id: 15,
        name: "pabtn13f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 16,
        name: "pabtn12f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 17,
        name: "pabtn11f.t32",
        status: Status::Implemented,
    },
    Record {
        id: 19,
        name: "pabtn11b.t32",
        status: Status::Loaded,
    },
    // C 组（6416/6418）= 右下方翻页/返回按钮。**何时显示未确认**。
    Record {
        id: 20,
        name: "pabtn21.t32",
        status: Status::Loaded,
    },
    Record {
        id: 21,
        name: "pabtn23.t32",
        status: Status::Loaded,
    },
    Record {
        id: 22,
        name: "pabtn22.t32",
        status: Status::Loaded,
    },
    Record {
        id: 23,
        name: "pabtn21f.t32",
        status: Status::Loaded,
    },
    Record {
        id: 24,
        name: "pabtn23f.t32",
        status: Status::Loaded,
    },
    Record {
        id: 25,
        name: "pabtn22f.t32",
        status: Status::Loaded,
    },
    // ⚠ C 组的 `b` 态按位置交叉：`22b` 在 342（= ↑ 槽）、`23b` 在 370（= ↓ 槽）。
    // 见 `ui_buttons.rs` 的 `c_group_pressed_states_are_crossed_by_position_not_name`。
    Record {
        id: 26,
        name: "pabtn22b.t32",
        status: Status::Loaded,
    },
    Record {
        id: 27,
        name: "pabtn23b.t32",
        status: Status::Loaded,
    },
    // ===== 6 个 TAN：走 TAN 播放器（`crates/fmt-tan` 解格式，不画静态帧）=====
    //
    // # 这段为什么改过（旧文字写的是「格式未逆，明确不做」）
    //
    // `TAN ` 格式早已逆开（`docs/57` §6 逐字节 + 机器码双验，实现是
    // `crates/fmt-tan` 的 `Tan::parse` / `TanAnim`），而且有两处调用方真的把它画出来：
    //
    // * `adv::page_cursor`（`▼` 等待点击闪烁）—— id 0/4（`pacsr.tan`）、
    //   id 10/14（`patcsr.tan`）；
    // * `adv::auto_layer`（`Auto` 按钮的 `l` 动画层）—— id 8（`pabtn03l.tan`）、
    //   id 18（`pabtn13l.tan`），对应 `docs/93` §3.2 显隐矩阵里的 `+0x50` 槽。
    //
    // 所以这 6 条**不再是 `Unimplemented`**。为什么也不标 `Implemented`：
    // 本文件对 `Implemented` 的判据是「下标出现在 `ui_buttons.rs` 槽位表的
    // `ids: [...]` 里」，而 `.tan` 根本不进那张表（`ButtonSet::load` 只收 `T32 `
    // 头，`.tan` 记进 `skipped`）—— 它们的驱动在 TAN 播放器里。
    // 标 `Loaded` 是如实的：**有代码按表读到它、并且画出来了**，只是不经过槽位表。
    Record {
        id: 0,
        name: "pacsr.tan",
        status: Status::Loaded,
    },
    Record {
        id: 4,
        name: "pacsr.tan",
        status: Status::Loaded,
    },
    Record {
        id: 8,
        name: "pabtn03l.tan",
        status: Status::Loaded,
    },
    Record {
        id: 10,
        name: "patcsr.tan",
        status: Status::Loaded,
    },
    Record {
        id: 14,
        name: "patcsr.tan",
        status: Status::Loaded,
    },
    Record {
        id: 18,
        name: "pabtn13l.tan",
        status: Status::Loaded,
    },
];

// ---------------------------------------------------------------------------
// 源码文本（审计用）
// ---------------------------------------------------------------------------

const UI_LAYOUT_RS: &str = include_str!("../src/ui_layout.rs");
const UI_BUTTONS_RS: &str = include_str!("../src/modes/adv/ui_buttons.rs");
const CHOICE_RS: &str = include_str!("../src/modes/adv/choice.rs");

/// `ui_buttons.rs` 里按数字下标读的槽位表。
///
/// # 槽位定义的实际写法
///
/// ```ignore
/// SlotDef {
///     group: Group::A,
///     icon: Icon::Close,
///     ids: [Some(3), Some(7), Some(9)],   // ← 常态 / f / b
/// }
/// ```
///
/// 所以解析目标是 `ids: [ ... ]` 里的**所有** `Some(N)`。
///
/// # 为什么不看 `id_normal:`
///
/// 第一版我按 `id_normal:` 找 —— 那是**凭想象写的**，实际字段叫 `ids`。
/// 审计报「槽位表实际有 {}」，空集合立刻暴露了这个错。
fn button_ids_in_source() -> BTreeSet<u32> {
    let mut out = BTreeSet::new();
    let mut rest = UI_BUTTONS_RS;
    while let Some(pos) = rest.find("ids: [") {
        let start = pos + "ids: [".len();
        rest = &rest[start..];
        let Some(end) = rest.find(']') else { break };
        let array = &rest[..end];
        // 逐个 `Some(N)` 取数字。
        let mut a = array;
        while let Some(s) = a.find("Some(") {
            a = &a[s + "Some(".len()..];
            let num: String = a
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(n) = num.parse::<u32>() {
                out.insert(n);
            }
        }
        rest = &rest[end..];
    }
    out
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

/// ★ **核心测试**：`Adv.tbl` 的 40 条记录必须全部登记。
#[test]
fn every_adv_record_is_classified() {
    let named = ADV_TABLE_COVERAGE.iter().filter(|r| r.id == u32::MAX).count();
    let numbered = ADV_TABLE_COVERAGE.iter().filter(|r| r.id != u32::MAX).count();
    assert_eq!(
        named,
        ADV_TABLE_NAMED_KEYS.len(),
        "命名条目数 != `ADV_TABLE_NAMED_KEYS` 的长度（{}）",
        ADV_TABLE_NAMED_KEYS.len()
    );
    assert_eq!(
        numbered, 28,
        "数字下标条目应为 28 条（22 个 T32 + 6 个 TAN），实际 {numbered}"
    );
    assert_eq!(
        ADV_TABLE_COVERAGE.len(),
        40,
        "`Adv.tbl` 实测 40 条记录（12 命名 + 28 数字），登记表 {} 条",
        ADV_TABLE_COVERAGE.len()
    );
}

/// 登记表的命名条目**恰好**是 [`ADV_TABLE_NAMED_KEYS`]，不重不漏。
///
/// 这条防的是我第一版犯的错：把 `TIME_WIN` / `SEMICOLON`（属于 `map.tbl`）
/// 也写进 `Adv.tbl` 的审计。**审计的输入本身错了，审计再好也没用。**
#[test]
fn named_records_match_the_real_table() {
    let registered: BTreeSet<&str> = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.id == u32::MAX)
        .map(|r| r.name)
        .collect();
    let expected: BTreeSet<&str> = ADV_TABLE_NAMED_KEYS.iter().copied().collect();
    assert_eq!(
        registered, expected,
        "命名条目与实测表不符。\n多写：{:?}\n漏写：{:?}",
        registered.difference(&expected).collect::<Vec<_>>(),
        expected.difference(&registered).collect::<Vec<_>>()
    );
}

/// 数字下标的 `id` 必须恰好覆盖 `0..=27`，不重不漏。
#[test]
fn numbered_ids_are_exactly_zero_to_twenty_seven() {
    let ids: BTreeSet<u32> = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.id != u32::MAX)
        .map(|r| r.id)
        .collect();
    let expected: BTreeSet<u32> = (0..28).collect();
    assert_eq!(
        ids, expected,
        "数字下标必须是 0..=27 不重不漏。\n缺失：{:?}\n多余：{:?}",
        expected.difference(&ids).collect::<Vec<_>>(),
        ids.difference(&expected).collect::<Vec<_>>()
    );
}

/// 命名条目不能重复。
#[test]
fn named_records_are_unique() {
    let names: Vec<&str> = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.id == u32::MAX)
        .map(|r| r.name)
        .collect();
    let unique: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(
        names.len(),
        unique.len(),
        "命名条目有重复：{names:?}"
    );
}

/// 标 `Implemented` 的命名条目，`ui_layout.rs` / `choice.rs` 里必须真读到它。
///
/// 「读」的判据是**键名作为字符串字面量出现**（`"TALK_WIN"`）。
/// 这能防止「清单说实现了，代码里其实没这个键」。
#[test]
fn implemented_named_records_have_real_readers() {
    for r in ADV_TABLE_COVERAGE.iter().filter(|r| r.id == u32::MAX) {
        if r.status != Status::Implemented {
            continue;
        }
        // `PATH` 不是窗口键，是资源根路径，由 assets 层读，豁免。
        if r.name == "PATH" {
            continue;
        }
        let quoted = format!("\"{}\"", r.name);
        let found = UI_LAYOUT_RS.contains(&quoted) || CHOICE_RS.contains(&quoted);
        assert!(
            found,
            "`Adv.tbl` 的 `{}` 标成 Implemented，但 `ui_layout.rs` 和 `choice.rs` 里\
             都找不到字符串字面量 `{}`。\n\
             要么它其实没实现（改成 Loaded/Unimplemented），要么它在别的文件里读\
             （那就在这里补上那个文件）。",
            r.name, quoted
        );
    }
}

/// 标 `Implemented` 的数字下标，必须在 `ui_buttons.rs` 的槽位表里。
#[test]
fn implemented_button_records_are_in_slot_table() {
    let ids = button_ids_in_source();
    for r in ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.id != u32::MAX && r.status == Status::Implemented)
    {
        assert!(
            ids.contains(&r.id),
            "`Adv.tbl` 下标 {} 的 `{}` 标成 Implemented，但 `ui_buttons.rs` 的\
             槽位表里没有这个下标。\n槽位表实际有：{ids:?}",
            r.id,
            r.name
        );
    }
}

/// `Unimplemented` 必须写明原因，且不能太短（防止敷衍）。
#[test]
fn unimplemented_records_explain_themselves() {
    for r in ADV_TABLE_COVERAGE {
        if let Status::Unimplemented(reason) = r.status {
            assert!(
                reason.len() >= 30,
                "`Adv.tbl` 的 `{}`（id {}）标成 Unimplemented，但原因只有 {} 个字。\n\
                 写清「原版是什么 + 为什么没做 + 卡在哪」，\
                 否则以后没人知道该从哪下手。",
                r.name,
                r.id,
                reason.len()
            );
        }
    }
}

/// 6 条 `.tan` 必须**走 TAN 播放器**（`Loaded`），且下标集合不许偷偷变。
///
/// # 这条为什么从「必须 Unimplemented」翻过来
///
/// 旧版本写的是「`.tan` 格式没逆，标成 Loaded 就是自欺」。那句话在当时是对的：
/// 没有任何代码能画 `.tan`。现在两件事都成立了 ——
///
/// 1. 格式逆开了（`docs/57` §6，实现 `crates/fmt-tan`，自带真数据单测）；
/// 2. 有两个调用方在画：`adv::page_cursor`（▼，id 0/4/10/14）与
///    `adv::auto_layer`（Auto 的 `l` 层，id 8/18）。
///
/// 所以判据反过来：**这 6 条不许再是 `Unimplemented`**（那才是过期记录）。
/// 同时钉住「哪 6 个下标」—— 将来若有人多标/少标一条 `.tan`，
/// 或者把某个下标指到别的文件，这条会红，逼他回来看这里的两条调用链。
#[test]
fn tan_records_are_loaded_by_a_tan_player() {
    let tans: Vec<&Record> = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.name.ends_with(".tan"))
        .collect();
    assert_eq!(tans.len(), 6, "应有 6 个 `.tan` 记录，实际 {}", tans.len());

    let ids: BTreeSet<u32> = tans.iter().map(|r| r.id).collect();
    assert_eq!(
        ids,
        BTreeSet::from([0u32, 4, 8, 10, 14, 18]),
        "`.tan` 下标集合变了？这几个正是 `Adv.tbl` 的 6 条 TAN 记录"
    );

    for r in &tans {
        assert!(
            !matches!(r.status, Status::Unimplemented(_)),
            "`{}`（id {}）已经有 TAN 播放器在画了（`page_cursor` / `auto_layer`），\
             不该再标 Unimplemented",
            r.name,
            r.id
        );
    }

    // 两个 `l` 层（Auto）与四个 ▼（翻页光标）各自指向不同的资源族 ——
    // 混了指错文件就是「Auto 按钮上闪出 ▼」这种玩家一眼能看出来的错。
    let auto_l: Vec<&&Record> = tans.iter().filter(|r| r.id == 8 || r.id == 18).collect();
    assert_eq!(auto_l.len(), 2);
    for r in auto_l {
        assert!(
            r.name.starts_with("pabtn") && r.name.ends_with("l.tan"),
            "`Auto` 的 `l` 层应当是 `pabtnNNl.tan`，实际 {}",
            r.name
        );
    }
}

/// 打印覆盖摘要（`cargo test -- --nocapture` 可见）。
#[test]
fn print_coverage_summary() {
    let impl_n = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.status == Status::Implemented)
        .count();
    let load = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| r.status == Status::Loaded)
        .count();
    let unim = ADV_TABLE_COVERAGE
        .iter()
        .filter(|r| matches!(r.status, Status::Unimplemented(_)))
        .count();

    println!("\n=== Adv.tbl 覆盖情况（40 条）===");
    println!("已实现 {impl_n} / 已加载 {load} / 未实现 {unim}");
    for r in ADV_TABLE_COVERAGE {
        let tag = match r.status {
            Status::Implemented => "✅",
            Status::Loaded => "🟦",
            Status::Unimplemented(_) => "⬜",
        };
        let id = if r.id == u32::MAX {
            "name".to_string()
        } else {
            format!("id={}", r.id)
        };
        println!("  {tag} [{id:>7}] {}", r.name);
    }
}
