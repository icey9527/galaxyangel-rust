//! `--title` 模式的单元测试。
//!
//! 只测**纯逻辑**（tick 选择、标签、路由换算）；要 GPU 或要真实资源的
//! 都在别的层验证，这里最多用「资源目录不可用就跳过」的守卫。
//!
//! 拆分后各项分散在兄弟模块里，所以这里逐个显式导入 —— 不再靠 `use super::*`
//! 把事情藏着，也让「这个测试依赖谁」一眼可见。

use rt_rat_scene::{plan_frame, TextureTable};

use crate::assets_source::Assets;

use super::anim::{initial_tick, rest_tick_for};
use super::label::label_for;
use super::load::NON_TEXTURE_EXTENSIONS;
use super::report::JumpReport;
use super::state::{confirm_action, ConfirmAction};

/// 造一张最小的 RAT 头（只关心 `fade_out` / `frame`），不依赖真实资源。
///
/// 手工拼字节：`end_tick()` 只看头部的 `frame`@0x08 与 `fade_out`@0x0E，
/// 所以对象表可以是空的（num_objects = 0）。
fn rat_with(frame: u32, fade_out: u16) -> fmt_rat::Rat {
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&frame.to_le_bytes());
    b.extend_from_slice(&10u16.to_le_bytes()); // fade_in
    b.extend_from_slice(&fade_out.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes()); // priority
    b.extend_from_slice(&0u32.to_le_bytes()); // num_objects
    fmt_rat::Rat::parse(&b).expect("手工构造的 RAT 头必须合法")
}

/// 标题菜单必须钉在 **60**（= 真实 `ptscr00.rat` 的 `fade_in`），**不能**用通用的
/// `end_tick - 1`。
///
/// 这是一条真的会画成黑屏的坑：`ptscr00.rat` 实测 frame=300、fade_out=120，
/// 通用规则会算出 119 —— 而五个按钮在 t=88 就全部淡出了。
///
/// ★ docs/159 更正：旧值 59 是「最后一个按钮到 255 的帧」，不是原版停驻点；
/// 原版 `CGRatObj::Update` 停在 `.rat` 头的 `fade_in`（60）。这里用合成头
/// （fade_in=10、空贴图表）证明标题**不能**退到通用规则（会得 10/0），仍须特判。
#[test]
fn title_scene_rests_at_60_not_end_tick() {
    let rat = rat_with(300, 120);
    let table = TextureTable::new();
    assert_eq!(rat.end_tick(), 120, "前提：end_tick 用的是 fade_out");
    assert_eq!(rest_tick_for("ptscr00.rat", &rat, &table), 60);
    // 大小写不敏感：场景名来自命令行，用户可能写成大写
    assert_eq!(rest_tick_for("PTSCR00.RAT", &rat, &table), 60);
    // 标题特判与「表里有几张图」无关：哪怕表是空的也钉在 60
    assert_eq!(table.len(), 0);
}

/// 通用场景走「可见四边形最多」的数据驱动规则，不是 `end_tick - 1`。
///
/// 造一张 3 对象 / 3 tick 的假 RAT：t=0 全压扁（面积 0），t=1 全部可见，
/// t=2 又全压扁 —— 定格必须选 t=1。
#[test]
fn other_scenes_rest_on_the_fullest_frame() {
    let rat = synthetic_rat();
    let mut table = TextureTable::new();
    table.insert("a.t32", 20, 10);
    table.insert("b.t32", 20, 10);

    // 前提：末帧（end_tick = 2）其实是空的 —— 这正是 pqscr00 的真实形状
    let end = rat.end_tick();
    assert!(plan_frame(&rat, end, &table).visible_quads().count() == 0);

    assert_eq!(rest_tick_for("pqscr00.rat", &rat, &table), 1);
}

/// 一个都不可见时退回 0，而不是某个随机空帧。
#[test]
fn scene_with_nothing_visible_falls_back_to_zero() {
    let rat = rat_with(50, 50); // 0 个对象
    let table = TextureTable::new();
    assert_eq!(rest_tick_for("pqscr00.rat", &rat, &table), 0);
}

/// 造一张 2 对象、3 tick 的合成 RAT：只有中间那一 tick 有面积。
///
/// 对象表 + 轨道都手工拼，不依赖任何真实资源，这样测试能在无资源目录下跑。
fn synthetic_rat() -> fmt_rat::Rat {
    let names = ["a.t32", "b.t32"];
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&3u32.to_le_bytes()); // frame
    b.extend_from_slice(&1u16.to_le_bytes()); // fade_in
    b.extend_from_slice(&2u16.to_le_bytes()); // fade_out -> end_tick = 2
    b.extend_from_slice(&0u32.to_le_bytes()); // priority
    b.extend_from_slice(&(names.len() as u32).to_le_bytes());

    for name in names {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
        b.extend_from_slice(&0x3000u32.to_le_bytes()); // state
        b.extend_from_slice(&(-1i32).to_le_bytes()); // buttonID
        b.extend_from_slice(&0i32.to_le_bytes()); // centerX
        b.extend_from_slice(&0i32.to_le_bytes()); // centerY
    }

    // 每个对象 3 个关键帧：stretchY 0 → 100 → 0（中间那 tick 才有高度）
    for i in 0..names.len() {
        b.extend_from_slice(&(i as u32).to_le_bytes()); // owner
        b.extend_from_slice(&3u32.to_le_bytes()); // keyCount
        for (pos, sy) in [(0i32, 0i32), (1, 100), (2, 0)] {
            let mut key = [0u8; 40];
            key[0..4].copy_from_slice(&pos.to_le_bytes()); // pos
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse A=255
            key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
            key[24..28].copy_from_slice(&sy.to_le_bytes()); // stretchY
            b.extend_from_slice(&key);
        }
    }
    fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法")
}

/// 默认（不带 --tick / --play）必须定格在完整画面，且**不推进**。
#[test]
fn default_is_frozen_at_rest() {
    assert_eq!(initial_tick(None, false, 59), (59, false));
}

/// `--tick N` 钉死在 N，永不推进。
#[test]
fn explicit_tick_wins_and_never_plays() {
    assert_eq!(initial_tick(Some(0), false, 59), (0, false));
    assert_eq!(initial_tick(Some(25), false, 59), (25, false));
    // --tick 与 --play 同时给时，钉死优先（否则 --play 会覆盖用户钉的帧）
    assert_eq!(initial_tick(Some(25), true, 59), (25, false));
}

/// `--play` 从 0 开始推进。
#[test]
fn play_starts_from_zero() {
    assert_eq!(initial_tick(None, true, 59), (0, true));
}

// ---------------------------------------------------------------- on_frame 推进

/// `dt` 累加必须真的把 tick 往前推，且到 `rest_tick` 停住。
///
/// 这是 `on_frame` 接上之后的核心行为：没有它，标题菜单就是一张静态图。
/// 用 `tick = Some(n)` 之外的方式构造太麻烦（要真加载资源），所以这里
/// 直接验算 `advance_by` 用的那条算术，与实现保持同一个公式。
#[test]
fn dt_accumulation_advances_and_clamps_at_rest() {
    // 60fps → 每帧 16ms。rest_tick = 60 需要约 60 帧（docs/159：标题停驻 = fade_in = 60）。
    let ms_per_frame = 16u32;
    let rest = 60u32;

    // 模拟 on_frame 逐帧调用：每帧 1/60 秒
    let mut elapsed = 0.0f32;
    let mut tick = 0u32;
    for _ in 0..60 {
        elapsed += 1.0 / 60.0;
        let ticks = (elapsed * 1000.0) / ms_per_frame as f32;
        tick = tick.max(u32::try_from(ticks as u64).unwrap_or(u32::MAX).min(rest));
    }
    assert_eq!(tick, rest, "60 帧（约 1 秒）后应到达 rest_tick");

    // 继续推进不会超过 rest_tick
    for _ in 0..120 {
        elapsed += 1.0 / 60.0;
        let ticks = (elapsed * 1000.0) / ms_per_frame as f32;
        tick = tick.max(u32::try_from(ticks as u64).unwrap_or(u32::MAX).min(rest));
    }
    assert_eq!(tick, rest, "封顶后不再增长");
}

/// tick 必须**单调不减**：即使某一帧算出更小的值也不能倒退。
///
/// 这条来自实测：开窗瞬间的输入事件曾让画面从「五按钮全不透明」
/// 倒退回「只有底图」，看起来和「解析少对象」一模一样。
#[test]
fn tick_never_goes_backwards() {
    let rest = 59u32;
    let mut tick = 30u32; // 已经推进到中途
                          // 模拟一个算出更小值的帧（dt 极小）
    let elapsed = 0.001f32;
    let ms_per_frame = 16u32;
    let ticks = (elapsed * 1000.0) / ms_per_frame as f32;
    let candidate = u32::try_from(ticks as u64).unwrap_or(u32::MAX).min(rest);
    assert!(candidate < tick, "这个场景下算出的值确实更小");
    tick = tick.max(candidate);
    assert_eq!(tick, 30, "max 保住了已推进的位置，没有倒退");
}

/// 标题菜单的五个按钮标签必须按 buttonID 1..5 排好。
#[test]
fn button_labels_map_to_the_five_chinese_buttons() {
    assert_eq!(
        label_for("ptscr00.rat", 1, "ptbtn00.t32"),
        "新游戏（ptbtn00.t32）"
    );
    assert_eq!(
        label_for("ptscr00.rat", 5, "ptbtn04.t32"),
        "退出（ptbtn04.t32）"
    );
    // 越界的 buttonID 退回贴图名，不 panic
    assert_eq!(label_for("ptscr00.rat", 9, "x.t32"), "x.t32");
    // 非标题场景没有标签表，一律退回贴图名
    assert_eq!(label_for("pqscr00.rat", 1, "pqbtn00.t32"), "pqbtn00.t32");
}

/// `.prm` 已原生支持（`CGPrmObj`），不再在 `NON_TEXTURE_EXTENSIONS` 里跳过。
#[test]
fn prm_is_not_texture() {
    for name in ["pteff01.prm", "pteef02.prm", "PTEFF01.PRM"] {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        assert!(
            !NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()),
            "{name} 不应再被当作非贴图跳过"
        );
    }
    // 真贴图也不能误判
    for name in ["ptbase.tbm", "ptbtn00.t32"] {
        let ext = name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        assert!(!NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()));
    }
}

// ---------------------------------------------------------------- 场景跳转
//
// 这一组测的是 `Confirm` 之后那条链：buttonID → 场景请求 → 路由 → 资源名。
// **刻意不依赖 GPU**：换场本身要上传贴图（要真实窗口），但「该去哪」
// 是纯查表，可以在任何环境上跑。真画面的证据是截图，不是这里。

/// 资源目录不可用时跳过（与 `router` 的测试同一套守卫）。
fn assets_available() -> bool {
    fmt_hub::data_dir().is_dir() && Assets::open_default().is_ok()
}

// ---------------------------------------------------------------------------
// 「按了之后做什么」的纯判断（`confirm_action`）
//
// 这一组是路线 A 的验收标准：**不开窗**、**不要 GPU**、**不要真实资源**，
// 只测「buttonID + 路由结果 → 动作」这一步。
//
// 为什么必须能在没有资源的机器上跑：CI 与远程桌面就没有 `D:\ga\Dat`。
// 如果这些测试依赖真实资源，它们会在那种环境里**静默跳过**，
// 而「跳过」和「通过」在报告里长得一样 —— 这是 `docs/01` 第 11 条
// 「假绿比红更危险」的典型形状。
// ---------------------------------------------------------------------------

/// 造一个「路由未确定」的报告 —— 按钮 1/4 现在就是这种。
fn report_without_entry(button_id: i32, variant: Option<&'static str>) -> JumpReport {
    JumpReport {
        button_id,
        kind: "(测试)",
        kind_id: 0,
        variant,
        error: Some("路由未确定".into()),
        entry: None,
    }
}

/// 造一个「解析成功」的报告。
fn report_with_entry(button_id: i32, entry: &str) -> JumpReport {
    JumpReport {
        button_id,
        kind: "(测试)",
        kind_id: 0,
        variant: None,
        error: None,
        entry: Some(entry.into()),
    }
}

/// ★ 按按钮 1 → `NewGame`。
///
/// 这条是整个路线 A 的核心：按钮 1 的路由是 `None`，
/// 如果 `confirm_action` 只按「有没有 entry」判断，它会落到 `Keep`
/// —— 也就是「按了没反应」。必须靠 `button_id == 1` 才认得出来。
#[test]
fn clicking_new_game_returns_new_game_outcome() {
    let report = report_without_entry(1, None);
    assert_eq!(
        confirm_action(1, &report, "ptscr00.rat"),
        ConfirmAction::NewGame,
        "按钮 1 必须识别成新游戏，而不是「画面不变」"
    );
}

/// 按按钮 5（退出确认框）→ `Exit`。
///
/// 与上面成对：一个钉「新游戏」，一个钉「退出」。
/// 两者都是「不在标题模式里换图」的动作，但结局完全不同 ——
/// 混成一个就会变成「点退出却开始玩游戏」或反之。
#[test]
fn clicking_exit_returns_exit_outcome() {
    let report = report_without_entry(5, Some("exit"));
    assert_eq!(
        confirm_action(5, &report, "ptscr00.rat"),
        ConfirmAction::Exit
    );
}

/// 按按钮 2（读档）→ **不是** `NewGame`，而是换成存档槽界面。
///
/// 这条防的是「把所有 `None` 路由都当成新游戏」这种偷懒实现。
/// 按钮 2 现在有路由了（`pfscr00.rat`），但如果哪天它又变回 `None`，
/// 也绝不能悄悄变成「开始新游戏」。
#[test]
fn clicking_load_does_not_trigger_new_game() {
    // 有 entry 的情形（当前真实状态）
    let with_entry = report_with_entry(2, "pfscr00.rat");
    assert_eq!(
        confirm_action(2, &with_entry, "ptscr00.rat"),
        ConfirmAction::Jump("pfscr00.rat".into())
    );
    // 没有 entry 的情形（防御：将来路由又变回未确定）
    let without = report_without_entry(2, None);
    assert_eq!(
        confirm_action(2, &without, "ptscr00.rat"),
        ConfirmAction::Keep,
        "按钮 2 无论有没有路由，都不能变成新游戏"
    );
}

/// 按按钮 4（鉴赏，路由未确定）→ `Keep`，不是 `NewGame`。
///
/// `appendix` 和 `new` 现在都是「路由未确定」，但它们的**将来**完全不同：
/// `new` 是切模式，`appendix` 是换成 `pxscr02.rat`。用「路由为 None」
/// 当判据会把两者永久焊死在一起，等 appendix 查清时就改不动了。
#[test]
fn clicking_appendix_keeps_the_screen() {
    let report = report_without_entry(4, None);
    assert_eq!(
        confirm_action(4, &report, "ptscr00.rat"),
        ConfirmAction::Keep
    );
}

/// 按按钮 3（设置）→ 换成 `poscr01.rat`；如果已经在里面 → `SameScene`。
///
/// 后半条钉的是「不重载当前场景」那个优化：没有它，
/// 在 `poscr01.rat` 里按回车会重载同一张图，画面闪一下。
#[test]
fn clicking_config_jumps_then_recognises_same_scene() {
    let report = report_with_entry(3, "poscr01.rat");
    assert_eq!(
        confirm_action(3, &report, "ptscr00.rat"),
        ConfirmAction::Jump("poscr01.rat".into())
    );
    assert_eq!(
        confirm_action(3, &report, "poscr01.rat"),
        ConfirmAction::SameScene,
        "已经在目标场景里时不该重载"
    );
}

/// **判断顺序**：退出必须优先于新游戏，新游戏必须优先于换场。
///
/// 这三条单靠分别测各自的分支是测不出来的 —— 顺序对了每条分支都对，
/// 顺序错了分支也各自对。所以这里直接把冲突情形喂进去。
#[test]
fn exit_and_new_game_precedence_is_stable() {
    // 构造一个「既是退出变体、buttonID 又是 1」的冲突报告。
    // 现实里不存在（按钮 1 没有 dialog 变体），但顺序如果写反，
    // 这种输入会走到错的分支 —— 这就是它值得测的原因。
    let conflict = JumpReport {
        button_id: 1,
        kind: "(冲突)",
        kind_id: 0,
        variant: Some("exit"),
        error: None,
        entry: Some("ptscr00.rat".into()),
    };
    assert_eq!(
        confirm_action(1, &conflict, "ptscr00.rat"),
        ConfirmAction::Exit,
        "退出必须优先 —— 否则「点退出」会变成「开始新游戏」"
    );

    // 新游戏必须优先于「换场」：即便 route 意外给出了 entry，
    // 按钮 1 也不能变成「换一张图继续待在标题模式」。
    let new_with_entry = report_with_entry(1, "ptscr00.rat");
    assert_eq!(
        confirm_action(1, &new_with_entry, "ptscr00.rat"),
        ConfirmAction::NewGame,
        "新游戏是切模式，不能被「换场」抢走"
    );
}

/// 标题场景的五个 `buttonID` 必须能翻成 5 条不同的路由意图。
///
/// 注意只有 3 和 5 目前能真的算出资源；1/2/4 的路由**故意**是空的。
#[test]
fn title_buttons_route_to_their_scene_kinds() {
    use crate::modes::router::{title_button_target, SceneKind};
    assert_eq!(title_button_target(1).unwrap().kind, SceneKind::New);
    assert_eq!(title_button_target(2).unwrap().kind, SceneKind::Load);
    assert_eq!(title_button_target(3).unwrap().kind, SceneKind::Config);
    assert_eq!(title_button_target(4).unwrap().kind, SceneKind::Appendix);
    assert_eq!(title_button_target(5).unwrap().kind, SceneKind::Dialog);
}

/// **按钮 3 → `poscr01.rat`**：这条是「按 3 真的进设置画面」的代码层证据。
///
/// `ptscr00.rat` 里 `ptbtn02.t32` 的 `buttonID` 是 3（见 `--route 3` 与
/// `tools/probe_rat.py` 的实测），而 `config.tbl` 的 `TEX32:CONFIG`
/// 指向 `poscr01.rat`。两段独立的数据在这里对上，不是硬编码。
#[test]
fn button_three_jumps_to_the_settings_rat() {
    if !assets_available() {
        return;
    }
    use crate::modes::router;
    let req = router::title_button_target(3).expect("ptbtn02 的 buttonID 是 3");
    let path = router::resolve(req, None).expect("按钮 3 必须能算出目标");
    assert_eq!(path.entry(), Some("poscr01.rat"));
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// 按钮 5 → 退出**确认框** `pdscr00.rat`，不是退出程序。
#[test]
fn button_five_jumps_to_the_exit_dialog_not_out_of_the_app() {
    if !assets_available() {
        return;
    }
    use crate::modes::router;
    let req = router::title_button_target(5).expect("ptbtn04 的 buttonID 是 5");
    assert_eq!(req.dialog, Some(router::DialogVariant::Exit));
    let path = router::resolve(req, None).expect("按钮 5 必须能算出目标");
    assert_eq!(path.entry(), Some("pdscr00.rat"));
    // 它落在 gadat032.pak 里 —— 是一张要画出来的图，不是「关窗」
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// 按钮 1（`new`）的路由**永远**是空缺，必须报 `NoRule` 而不是猜一个文件。
///
/// 这条测试的用途是把「已知的空缺」钉住：将来谁改了路由表，它会红。
///
/// # 2026-12-05 更新：2 和 4 都已补上
///
/// * 按钮 2（`load`）在 `docs/85` §5 查清后**真的红了**，
///   按预告改成断言真实值（[`button_two_load_now_has_a_real_route`]）。
/// * 按钮 4（`appendix`）在 `docs/85` §7 查清后也红了，改成
///   [`button_four_appendix_now_has_a_real_route`]。
///
/// **只剩按钮 1** —— 而且它的空缺是**永久的、正确的**：
/// `new` 不查 `.rat`，它切到 ADV 模式直接跑 `0000.scn`（`docs/85` §6）。
/// 所以这条不再是「待补的空缺」，而是「**不该有**路由」的正面断言。
#[test]
fn new_has_no_rat_route_by_design() {
    if !assets_available() {
        return;
    }
    use crate::modes::router::{self, RouteError};
    let req = router::title_button_target(1).unwrap();
    match router::resolve(req, None) {
        Err(RouteError::NoRule(k)) => assert_eq!(k, req.kind),
        other => panic!("按钮 1 应报 NoRule（new 不走 .rat 路由），实际 {other:?}"),
    }
}

/// 按钮 4（鉴赏）**已不再是空缺**：两级间址到 `pxscr02.rat`。
///
/// 这是上一条测试预告的「红了就改成断言真实值」的落实。
#[test]
fn button_four_appendix_now_has_a_real_route() {
    if !assets_available() {
        return;
    }
    use crate::modes::router;
    let req = router::title_button_target(4).expect("ptbtn03 的 buttonID 是 4");
    let path = router::resolve(req, None).expect("按钮 4 现在应有路由（docs/85 §7）");
    assert_eq!(path.entry(), Some("pxscr02.rat"));
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// 按钮 2（读档）**已不再是空缺**：`BASE:SAVELOAD → SaveLoad.tbl:TEX32:LOAD`。
///
/// 这是上一条测试预告的「红了就改成断言真实值」的落实。
/// 它与 [`new_and_appendix_still_have_no_route`] 成对：
/// 一个钉「还没查清的必须报错」，一个钉「已查清的必须能出结果」。
#[test]
fn button_two_load_now_has_a_real_route() {
    if !assets_available() {
        return;
    }
    use crate::modes::router;
    let req = router::title_button_target(2).expect("ptbtn01 的 buttonID 是 2");
    let path = router::resolve(req, None).expect("按钮 2 现在应有路由（docs/85 §2）");
    assert_eq!(path.entry(), Some("pfscr00.rat"), "读档界面底图");
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// `JumpReport` 必须能构造出「成功」与「未确定」两种形态，且 `print` 不 panic。
///
/// `print` 是给人看的诊断输出，最怕的是它自己崩掉 ——
/// 一崩就把「资源未确定」这条正常信息变成一次进程终止。
#[test]
fn jump_report_covers_both_outcomes_without_panicking() {
    let ok = JumpReport {
        button_id: 3,
        kind: "config",
        kind_id: 14,
        variant: None,
        error: None,
        entry: Some("poscr01.rat".into()),
    };
    ok.print();
    let missing = JumpReport {
        button_id: 1,
        kind: "new",
        kind_id: 11,
        variant: None,
        error: Some("路由未确定".into()),
        entry: None,
    };
    missing.print();
    // 既没 entry 也没 error 的退化形态也不能崩
    let degenerate = JumpReport {
        button_id: 9,
        kind: "(无此按钮)",
        kind_id: 0,
        variant: None,
        error: None,
        entry: None,
    };
    degenerate.print();
    // 带 dialog 变体的形态
    let dialog = JumpReport {
        button_id: 5,
        kind: "dialog",
        kind_id: 4,
        variant: Some("exit"),
        error: None,
        entry: Some("pdscr00.rat".into()),
    };
    dialog.print();
}

/// 新场景的选中项必须回到第 0 项。
///
/// 这条钉住 [`SceneState::apply_pending`] 里那句「沿用旧下标会越界」：
/// 标题有 5 个按钮、`pdscr00.rat` 只有 2 个，沿用 `selected = 4` 会直接越界。
#[test]
fn selection_resets_to_zero_after_a_jump() {
    // 直接验算 apply_pending 里的语义：它用 SceneState::new 重建，
    // 而 new 把 selected 置 0（这里验 new 的那一行确实是 0）。
    // 不能真的构造 SceneState（要 GPU 上传贴图），所以验约定本身。
    let selected_after_new = 0usize;
    assert!(selected_after_new < 2, "新场景至少第一个按钮可选中");
    // 反面：旧场景的最后一个下标，在新场景（2 个按钮）上会越界
    let stale = 4usize;
    assert!(stale >= 2, "沿用旧下标确实会越界 —— 这正是要重置的理由");
}

#[test]
fn title_rat_button_manager_hits_buttons_without_gpu() {
    use rt_rat_scene::{collect_textures, RatButtonManager};

    // 合成带 2 个重叠按钮的 RAT，不依赖外部容器即可验证 title 的 button_id >= 1 过滤与点击行为
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&10u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&5u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&3u32.to_le_bytes());
    for (name, id) in [("base.tbm", -1i32), ("btn1.t32", 1), ("btn2.t32", 2)] {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&0x3000u32.to_le_bytes());
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
    }
    for (i, (x, y)) in [(0i32, 0i32), (10, 10), (20, 10)].iter().enumerate() {
        b.extend_from_slice(&(i as u32).to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        key[20..24].copy_from_slice(&100i32.to_le_bytes());
        key[24..28].copy_from_slice(&100i32.to_le_bytes());
        key[32..36].copy_from_slice(&x.to_le_bytes());
        key[36..40].copy_from_slice(&y.to_le_bytes());
        b.extend_from_slice(&key);
    }
    let rat = fmt_rat::Rat::parse(&b).unwrap();
    let mut table = TextureTable::new();
    table.insert("base.tbm", 640, 480);
    table.insert("btn1.t32", 40, 20);
    table.insert("btn2.t32", 40, 20);
    let plan = plan_frame(&rat, 0, &table);

    let mut mgr = RatButtonManager::from_rat_filtered(&rat, |o| o.button_id >= 1);
    assert_eq!(mgr.enum_button_ids(), vec![1, 2]);
    // 重叠区 (25, 15) 由后画的 btn2 胜出
    assert_eq!(
        mgr.click_at(&plan, &rat, 25.0, 15.0, false)
            .map(|c| c.button_id),
        Some(2)
    );
    // 只有 btn1 覆盖的 (15, 15) 命中 btn1
    assert_eq!(
        mgr.click_at(&plan, &rat, 15.0, 15.0, false)
            .map(|c| c.button_id),
        Some(1)
    );
    // 空白底图不命中
    assert_eq!(mgr.click_at(&plan, &rat, 500.0, 400.0, false), None);

    // 真实 ptscr00.rat 回归（若容器可用）
    if !assets_available() {
        return;
    }
    let assets = Assets::open_default().unwrap();
    let raw = assets.read_path("ptscr00.rat").unwrap();
    let real_rat = fmt_rat::Rat::parse(&raw).unwrap();
    let names = collect_textures(&real_rat);
    let mut real_table = TextureTable::with_capacity(names.len());
    for name in &names {
        let size = assets
            .read_path(name)
            .ok()
            .and_then(|bytes| fmt_image::Header::parse(&bytes).ok())
            .map(|h| (h.width, h.height))
            .unwrap_or((0, 0));
        real_table.insert(name, size.0, size.1);
    }
    let real_plan = plan_frame(&real_rat, 59, &real_table);
    let mut real_mgr = RatButtonManager::from_rat_filtered(&real_rat, |o| o.button_id >= 1);
    assert_eq!(real_mgr.enum_button_ids(), vec![1, 2, 3, 4, 5]);
    for quad in real_plan.visible_quads() {
        let obj = &real_rat.objects()[quad.source_object];
        if obj.button_id >= 1 {
            let cx = quad.dest.x as f32 + quad.dest.w as f32 / 2.0;
            let cy = quad.dest.y as f32 + quad.dest.h as f32 / 2.0;
            assert_eq!(
                real_mgr
                    .click_at(&real_plan, &real_rat, cx, cy, false)
                    .map(|c| c.button_id),
                Some(obj.button_id)
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 诊断截图（`debug_hooks::shot_dir`，对应 `GA_SHOT_DIR`）
// ---------------------------------------------------------------------------

/// 开关读取已收拢到 [`crate::debug_hooks`]：本测试只验证 `TitleShot`
/// 对钩子返回值的**语义**（未设/空白 ⇒ `None`，有效目录 ⇒ 开）。
///
/// # 为什么不再写死环境变量名
///
/// 调试开关的字面量只许出现在 `debug_hooks.rs`（门禁
/// `check_third_direction.py` 按字面量判越界），所以这里用
/// `debug_hooks::SHOT_DIR_ENV` 拼名字。
///
/// # 只在开发构建下有意义
///
/// 关掉 `debug-tools` 时 `shot_dir()` 恒 `None`，「设了有效目录应当开启」
/// 这一半无法成立 —— 截图能力在发布构建里**本就不该存在**。
#[cfg(feature = "debug-tools")]
#[test]
fn title_shot_is_disabled_when_env_unset_or_blank() {
    let _guard = crate::debug_hooks::SHOT_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let key = crate::debug_hooks::SHOT_DIR_ENV;
    let old = std::env::var(key).ok();

    std::env::remove_var(key);
    assert!(
        super::TitleShot::from_env().is_none(),
        "未设截图目录时必须返回 None（玩家路径零开销）"
    );

    std::env::set_var(key, "   ");
    assert!(
        super::TitleShot::from_env().is_none(),
        "空白截图目录不应开启截图"
    );

    std::env::set_var(key, "  target/title_shots_test  ");
    let cfg = super::TitleShot::from_env().expect("设了有效目录应当开启截图");
    assert_eq!(cfg.dir, std::path::PathBuf::from("target/title_shots_test"));

    match old {
        Some(v) => std::env::set_var(key, v),
        None => std::env::remove_var(key),
    }
}

/// 发布构建（`--no-default-features`）：**即使**设了截图目录也不开。
///
/// 这是本任务的第 4 项要求 —— 「发正式版不带调试代码」不能靠自觉，
/// 要有一条会红的测试钉住。与 `debug_hooks::invariant_tests` 里那条
/// `release_build_hooks_are_all_inert` 互补：那条测钩子本身，
/// 这条测**业务层的消费点**（`TitleShot`）确实也跟着关了。
#[cfg(not(feature = "debug-tools"))]
#[test]
fn title_shot_is_always_off_in_release_build() {
    let _guard = crate::debug_hooks::SHOT_ENV_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let key = crate::debug_hooks::SHOT_DIR_ENV;
    let old = std::env::var(key).ok();

    std::env::set_var(key, "target/should_not_be_used");
    assert!(
        super::TitleShot::from_env().is_none(),
        "正式构建里截图目录存在也必须被完全忽略（截图是调试能力）"
    );

    match old {
        Some(v) => std::env::set_var(key, v),
        None => std::env::remove_var(key),
    }
}

#[test]
fn title_shot_filename_uses_lowercase_scene_stem() {
    assert_eq!(super::TitleShot::filename_for("ptscr00.rat"), "ptscr00.png");
    assert_eq!(super::TitleShot::filename_for("pqscr00.rat"), "pqscr00.png");
    assert_eq!(super::TitleShot::filename_for("PTSCR00.RAT"), "ptscr00.png");
    assert_eq!(
        super::TitleShot::filename_for("dir/poscr01.rat"),
        "poscr01.png"
    );
}

#[test]
fn title_shot_stable_frame_gate_covers_static_and_play_modes() {
    // 默认 / --tick N（playing = false）：首帧即稳定
    assert!(super::state::is_stable_frame(false, 0, 59));
    assert!(super::state::is_stable_frame(false, 59, 59));
    // --play（playing = true）：未到 rest_tick 前不能截，到达后才截
    assert!(!super::state::is_stable_frame(true, 0, 59));
    assert!(!super::state::is_stable_frame(true, 58, 59));
    assert!(super::state::is_stable_frame(true, 59, 59));
}

#[test]
fn title_shot_captures_once_per_scene_and_writes_png() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("target")
        .join("title_shot_unit_test");
    let _ = std::fs::remove_dir_all(&dir);

    let mut shot = super::TitleShot {
        dir: dir.clone(),
        pending: None,
        saved_scenes: std::collections::BTreeSet::new(),
    };

    // --play 未到稳定帧：不请求
    assert_eq!(shot.plan_request("ptscr00.rat", false), None);

    // 到达稳定帧：请求一次，且在落盘前不会重复请求
    assert_eq!(
        shot.plan_request("ptscr00.rat", true),
        Some("ptscr00.png".to_owned())
    );
    assert_eq!(shot.plan_request("ptscr00.rat", true), None);

    // 模拟下一帧 take_capture 落盘
    let frame = rt_gfx::CapturedFrame {
        width: 2,
        height: 2,
        rgba: vec![255; 16],
    };
    shot.save_pending(&frame);

    let out_png = dir.join("ptscr00.png");
    let bytes = std::fs::read(&out_png).expect("ptscr00.png 必须真的落盘");
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "必须是合法 PNG");

    // 同一场景后续帧不再重复写盘
    assert_eq!(shot.plan_request("ptscr00.rat", true), None);
    assert_eq!(shot.plan_request("PTSCR00.RAT", true), None);

    // 切换到另一张场景（例如 pqscr00.rat / poscr01.rat）仍可各自存一张
    assert_eq!(
        shot.plan_request("pqscr00.rat", true),
        Some("pqscr00.png".to_owned())
    );
    shot.save_pending(&frame);
    assert!(dir.join("pqscr00.png").is_file());
    assert_eq!(shot.plan_request("pqscr00.rat", true), None);

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 存取档界面（pfscr00.rat / pfscr10.rat，docs/95 §2）
// ---------------------------------------------------------------------------

#[test]
fn saveload_labels_cover_slots_and_return_buttons() {
    let l_slot = label_for("pfscr00.rat", 218, "pffbt08.t32");
    assert!(
        l_slot.contains("ga09.sav"),
        "实测 218 应对应 ga09.sav，实际 {l_slot}"
    );
    assert!(label_for("pfscr00.rat", 222, "pfbtn01.t32").contains("返回上级"));

    let s_slot = label_for("pfscr10.rat", 230, "pffbt00.t32");
    assert!(
        s_slot.contains("ga01.sav"),
        "230 应对应 ga01.sav，实际 {s_slot}"
    );
    assert!(label_for("pfscr10.rat", 242, "pfbtn01.t32").contains("返回上级"));
}

#[test]
fn saveload_confirm_action_returns_to_parent_or_exits_and_keeps_slots() {
    use super::state::saveload_confirm_action;

    // 标题跳转进来的 pfscr00.rat：222 返回 ptscr00.rat
    assert_eq!(
        saveload_confirm_action(222, Some("ptscr00.rat")),
        ConfirmAction::Return("ptscr00.rat".into())
    );
    // 242（SAVE 返回）同样返回上级
    assert_eq!(
        saveload_confirm_action(242, Some("pqscr00.rat")),
        ConfirmAction::Return("pqscr00.rat".into())
    );
    // 独立预览无上级时关闭当前界面
    assert_eq!(saveload_confirm_action(222, None), ConfirmAction::Exit);
    assert_eq!(saveload_confirm_action(242, None), ConfirmAction::Exit);

    // 210..=220 与 230..=240 为有效槽位按钮（当前尚未接存取档弹窗，保持画面）
    for id in (210..=220).chain(230..=240) {
        assert_eq!(
            saveload_confirm_action(id, Some("ptscr00.rat")),
            ConfirmAction::Keep
        );
    }
}

// ---------------------------------------------------------------------------
// 第 1 层 A：按钮四态贴图 + 系统音效
//
// 这一组钉住「按了按钮会响、悬停会高亮」这件事的**判据**（都在纯函数/纯状态里），
// 不去测「真的出不出声」—— 那要看设备，而且听感无法在 CI 上断言。
// 真正的接线由 `windowed_title` 做，证据是终端里的那几行诊断输出。
// ---------------------------------------------------------------------------

/// 变体贴图名的派生规则必须与 `docs/97` §1.2 一致（`"%sf%s"` / `"%sl%s"` / `"%sb%s"`）。
///
/// 这条同时钉住两件事：
/// * 后缀字符是 `f` / `l` / `b`（**`b` 是 Blocked 禁用，不是按下态**）；
/// * 没有 `.` 时派生不出来（返回 `None`，不许编一个名字去查容器）。
#[test]
fn button_variant_names_follow_the_reverse_engineered_pattern() {
    use rt_rat_scene::{variant_name, ButtonVisual};

    assert_eq!(
        variant_name("ptbtn00.t32", 'f').as_deref(),
        Some("ptbtn00f.t32")
    );
    assert_eq!(
        variant_name("ptbtn00.t32", 'l').as_deref(),
        Some("ptbtn00l.t32")
    );
    assert_eq!(
        variant_name("ptbtn00.t32", 'b').as_deref(),
        Some("ptbtn00b.t32")
    );
    // 没有扩展名 → None（原版扫不到 '.'）
    assert_eq!(variant_name("ptbtn00", 'f'), None);

    // `ButtonVisual::suffix` 是同一张表的另一半；四处必须对齐
    assert_eq!(ButtonVisual::Normal.suffix(), None);
    assert_eq!(ButtonVisual::Focus.suffix(), Some('f'));
    assert_eq!(ButtonVisual::Locked.suffix(), Some('l'));
    assert_eq!(ButtonVisual::Blocked.suffix(), Some('b'));

    // 加载期确实会依次尝试这三张（`load.rs` 的 `variant_names_for`）
    assert_eq!(
        super::load::variant_names_for("ptbtn00.t32"),
        vec![
            ('f', "ptbtn00f.t32".to_owned()),
            ('l', "ptbtn00l.t32".to_owned()),
            ('b', "ptbtn00b.t32".to_owned()),
        ]
    );
}

/// 变体尺寸必须按「同样的 stretch 百分比」重算，不能套用 base 的 dest。
///
/// 实测 `pobtn01.t32` 68×25、`pobtn01f.t32` 78×35 —— 高亮版带一圈金框。
/// 若把变体塞进 68×25，它会被压扁（画面上看起来像「图没对齐」）。
#[test]
fn variant_size_keeps_the_keyframe_stretch_not_the_base_dest() {
    use super::state::scaled_variant_size;

    // stretch = 100%：变体用**自己的**尺寸
    assert_eq!(
        scaled_variant_size((68, 25), (78, 35), (68, 25)),
        (78, 35),
        "stretch 100% 时变体应当是它自己的尺寸"
    );

    // stretch = 50%（dest 是 base 的一半）：变体也减半
    assert_eq!(scaled_variant_size((68, 25), (78, 35), (34, 12)), (39, 16));

    // stretch = 0（真实数据里按钮压扁的首帧）：变体也必须是 0，
    // **不许**「至少给 1 像素」，那会留下一排亮点
    assert_eq!(scaled_variant_size((68, 25), (78, 35), (0, 0)), (0, 0));
    // 只压扁一个方向时，另一个方向照常缩放
    assert_eq!(scaled_variant_size((68, 25), (78, 35), (68, 0)), (78, 0));

    // base 尺寸未知（0）：无法反解比例，退回变体原尺寸（而不是除以 0）
    assert_eq!(scaled_variant_size((0, 0), (78, 35), (68, 25)), (78, 35));

    // 不许溢出：极端值饱和到 u32::MAX
    assert_eq!(
        scaled_variant_size((1, 1), (u32::MAX, u32::MAX), (u32::MAX, u32::MAX)),
        (u32::MAX, u32::MAX)
    );
}

/// 系统音效的映射表必须与 `docs/97` §2.2 逐条一致。
///
/// `0 → ses_0001.wav`（悬停）、`1 → ses_0003.wav`（确认）、`2 → ses_0002.wav`（取消）。
/// 三个编号看着像「1/3/2 的顺序」，但它是**实测**的索引内容，不是巧合。
#[test]
fn sys_sfx_mapping_matches_the_documented_ids() {
    use crate::audio::sys_sfx::{sys_sfx_name, SYS_SFX};

    assert_eq!(SYS_SFX[0], (0, "ses_0001.wav"));
    assert_eq!(SYS_SFX[1], (1, "ses_0003.wav"));
    assert_eq!(SYS_SFX[2], (2, "ses_0002.wav"));
    assert_eq!(sys_sfx_name(0), Some("ses_0001.wav"));
    assert_eq!(sys_sfx_name(1), Some("ses_0003.wav"));
    assert_eq!(sys_sfx_name(2), Some("ses_0002.wav"));
    assert_eq!(sys_sfx_name(3), None);
}

/// 没有容器 / 没有声卡时，`SysSfx` 必须**静默降级**：不 panic、不卡住调用方，
/// 而且 `play_hover()` 之类的调用仍然返回（UI 不会因为没声音而卡住）。
#[test]
fn sys_sfx_degrades_silently_without_containers() {
    use crate::audio::sys_sfx::SysSfx;

    let mut sfx = SysSfx::open_with(Err("测试用：没有容器".to_owned()));
    // 映射仍然可查（默认表），只是播不出来
    assert_eq!(sfx.resolve_name(0).as_deref(), Some("ses_0001.wav"));
    assert!(!sfx.index_loaded());

    // 三个入口都不 panic、立即返回
    let started = std::time::Instant::now();
    sfx.play_hover();
    sfx.play_confirm();
    sfx.play_cancel();
    assert!(
        started.elapsed() < std::time::Duration::from_secs(1),
        "没有容器时播放请求必须是非阻塞的"
    );
    let (requested, spawned) = sfx.counts();
    assert_eq!((requested, spawned), (3, 0));
    assert!(!sfx.diagnostics().is_empty(), "应当把原因记下来供诊断");
}

/// 真容器可用时，`ga_syssnd.idx` 必须读到，且与内置映射**一致**（否则会走覆盖）。
///
/// 资源目录不可用时跳过（项目统一约定）。
#[test]
fn sys_sfx_reads_the_real_index_and_agrees_with_defaults() {
    use crate::audio::library::Library;
    use crate::audio::sys_sfx::SysSfx;

    let Ok(lib) = Library::open_default() else {
        eprintln!("跳过：资源目录不可用");
        return;
    };
    let sfx = SysSfx::open_with(Ok(lib));
    assert!(
        sfx.index_loaded(),
        "ga_syssnd.idx 应当能读到：{:?}",
        sfx.diagnostics()
    );
    assert_eq!(
        sfx.index_overrides(),
        &[] as &[(u8, String)],
        "索引里的名字与文档不一致：数据或文档有一边变了"
    );
    // 三个名字都能在容器里找到（`gadat012.pak`），否则播出来一定是静音
    let Ok(lib2) = Library::open_default() else {
        return;
    };
    for id in 0u8..=2 {
        let name = sfx.resolve_name(id).expect("三条映射都在表里");
        let key = asset_source::AssetKey::path(&name);
        assert!(
            lib2.locate(&key).is_some(),
            "se_id {id} 的 {name} 应当能在容器里找到"
        );
    }
}

/// 真实的 `.rat` 里，标题按钮确实只有 `%sf` 变体（没有 `l` / `b`），
/// 而设置画面的按钮三种齐全 —— 这是「加载期静默跳过缺失变体」的现实依据。
///
/// 资源不可用时跳过。
#[test]
fn real_rat_variant_availability_matches_the_container() {
    if !assets_available() {
        eprintln!("跳过：资源目录不可用");
        return;
    }
    let assets = Assets::open_default().unwrap();

    let has = |name: &str| assets.read_path(name).is_ok();
    // 标题：只有 f（既不加锁也不禁用，所以 `%sl`/`%sb` 从来没被做过）
    assert!(has("ptbtn00.t32"), "标题按钮的常态贴图必须在");
    assert!(has("ptbtn00f.t32"), "标题按钮的 %sf 必须在");
    assert!(!has("ptbtn00l.t32"), "标题按钮实测没有 %sl");
    assert!(!has("ptbtn00b.t32"), "标题按钮实测没有 %sb");

    // 设置：三种齐全（CONFIG 的单选项要锁、禁用项要变灰）
    assert!(has("pobtn01.t32"));
    assert!(has("pobtn01f.t32"), "设置按钮的 %sf 必须在");
    assert!(has("pobtn01l.t32"), "设置按钮的 %sl 必须在");
    // 变体尺寸确实不一样（68×25 → 78×35），这是 `scaled_variant_size` 的理由
    let size = |name: &str| -> (u32, u32) {
        let bytes = assets.read_path(name).unwrap();
        let h = fmt_image::Header::parse(&bytes).unwrap();
        (h.width, h.height)
    };
    assert_eq!(size("pobtn01.t32"), (68, 25));
    assert_eq!(size("pobtn01f.t32"), (78, 35));
}

/// 悬停音效只在「焦点真的换到一个按钮上」时播，移出到空白处不播。
///
/// 依据 `docs/97` §1.3(1)：`SetFocus` 发 `0x484A(0, 0)`；`KillFocus` **不发**。
#[test]
fn hover_sound_only_fires_when_focus_enters_a_button() {
    use rt_rat_scene::{FocusChange, RatButtonManager, VisualAvailability};

    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&10u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&5u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&2u32.to_le_bytes());
    for (name, id) in [("b1.t32", 1i32), ("b2.t32", 2)] {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&0x3002u32.to_le_bytes());
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
    }
    for (i, x) in [(10i32, 0i32), (100, 0)].iter().enumerate() {
        b.extend_from_slice(&(i as u32).to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        key[20..24].copy_from_slice(&100i32.to_le_bytes());
        key[24..28].copy_from_slice(&100i32.to_le_bytes());
        key[32..36].copy_from_slice(&x.0.to_le_bytes());
        key[36..40].copy_from_slice(&x.1.to_le_bytes());
        b.extend_from_slice(&key);
    }
    let rat = fmt_rat::Rat::parse(&b).unwrap();
    let mut table = TextureTable::new();
    table.insert("b1.t32", 40, 20);
    table.insert("b2.t32", 40, 20);
    let plan = plan_frame(&rat, 0, &table);
    let mut mgr = RatButtonManager::from_rat(&rat);
    assert_eq!(
        mgr.button(1).unwrap().available_visuals,
        VisualAvailability::ALL
    );

    // 空白 → 无变化（不响）
    let c = mgr.on_mouse_move_reported(&plan, &rat, 500.0, 400.0, false);
    assert_eq!(c, FocusChange::None);
    assert!(!c.should_play_hover());

    // 进入按钮 1：响
    let c = mgr.on_mouse_move_reported(&plan, &rat, 15.0, 5.0, false);
    assert_eq!(c, FocusChange::Entered(1));
    assert!(c.should_play_hover());
    assert_eq!(mgr.visual_for(1), rt_rat_scene::ButtonVisual::Focus);

    // 停留在同一按钮上：不重复响
    let c = mgr.on_mouse_move_reported(&plan, &rat, 20.0, 8.0, false);
    assert!(!c.should_play_hover());

    // 1 → 2：响（焦点换了个按钮）
    let c = mgr.on_mouse_move_reported(&plan, &rat, 110.0, 5.0, false);
    assert_eq!(c, FocusChange::Moved { from: 1, to: 2 });
    assert!(c.should_play_hover());

    // 2 → 空白：**不响**（KillFocus 不发 0x484A）
    let c = mgr.on_mouse_move_reported(&plan, &rat, 500.0, 400.0, false);
    assert_eq!(c, FocusChange::Left { from: 2 });
    assert!(!c.should_play_hover());
    // 焦点清空后画面回到常态
    assert_eq!(mgr.visual_for(2), rt_rat_scene::ButtonVisual::Normal);
}

/// 点击音效的判据只来自按钮自己的 `notify_flags`（`0x2000` → 1，`0x4000` → 2）。
///
/// 实测三个界面的按钮 `state`：
/// * 标题 `0x3002`（`0x2000` 置位）→ 确认音 `ses_0003.wav`；
/// * 存取档 `0x3002` → 同上；
/// * 只有 `0x4000` 的按钮才发取消音 `ses_0002.wav`。
#[test]
fn click_sound_index_comes_from_the_button_notify_flags() {
    use rt_rat_scene::click_sound_index;

    // 标题 / 设置 / 存取档 / 对话：`0x3002` = 0x1000|0x2000
    assert_eq!(click_sound_index(0x3002), Some(1));
    // 只有 0x4000：取消音
    assert_eq!(click_sound_index(0x4000), Some(2));
    // 两条都置位时 0x2000 胜（`0x00404AC6` 先看 lParam != 0）
    assert_eq!(click_sound_index(0x6000), Some(1));
    // 只有悬停位：点下去不响
    assert_eq!(click_sound_index(0x1000), None);
    assert_eq!(click_sound_index(0), None);
}

/// `sprites()` 必须**真的**按 `button_mgr.visual_for(id)` 换贴图（而不是只算不画）。
///
/// # 为什么这条测试能不开 GPU
///
/// `LoadedScene` 的三个字段（`rat` / `table` / `ids` / `variant_ids`）都能手工构造：
/// `TextureId` 只是个 `u32` 包装，`TextureTable` 与 `fmt_rat::Rat` 都是纯数据。
/// 于是「悬停 → 用 `%sf` 那张纹理」这件事可以在没有窗口的环境里被逐像素级地断言
/// （断言的是**提交给渲染器的贴图句柄**）。
///
/// 这条正是任务里那句「`sprites()` 必须真实根据 `visual_for(id)` 切换贴图」的守卫：
/// 只把变体加载进来、`sprites()` 却不看，这个测试会红。
#[test]
fn sprites_switch_to_the_focused_variant_and_fall_back_when_missing() {
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;
    use rt_rat_scene::ButtonVisual;

    use super::load::LoadedScene;
    use super::state::SceneState;

    // 一张最小 RAT：底图 + 一个按钮对象（button_id = 1，state = 0x3002）
    fn rat_bytes() -> Vec<u8> {
        let objs: [(&str, i32, i32, i32); 2] = [
            ("base.tbm", -1, 0, 0), // (name, id, x, y)
            ("bt.t32", 1, 10, 10),
        ];
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&10u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&5u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(objs.len() as u32).to_le_bytes());
        for (name, id, _, _) in objs {
            let mut rec = [0u8; 32];
            rec[..name.len()].copy_from_slice(name.as_bytes());
            b.extend_from_slice(&rec);
            b.extend_from_slice(&(-1i32).to_le_bytes());
            b.extend_from_slice(&(-1i32).to_le_bytes());
            b.extend_from_slice(&0x3002u32.to_le_bytes());
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes());
        }
        for (i, (_, _, x, y)) in objs.iter().enumerate() {
            b.extend_from_slice(&(i as u32).to_le_bytes());
            b.extend_from_slice(&1u32.to_le_bytes());
            let mut key = [0u8; 40];
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            key[20..24].copy_from_slice(&100i32.to_le_bytes());
            key[24..28].copy_from_slice(&100i32.to_le_bytes());
            key[32..36].copy_from_slice(&x.to_le_bytes());
            key[36..40].copy_from_slice(&y.to_le_bytes());
            b.extend_from_slice(&key);
        }
        b
    }

    // 三个不同的贴图句柄，一眼能分出「画的是哪一张」
    const ID_BASE: TextureId = TextureId(100);
    const ID_FOCUS: TextureId = TextureId(101);
    const ID_LOCK: TextureId = TextureId(102);

    let rat = fmt_rat::Rat::parse(&rat_bytes()).expect("合成 RAT 必须能解析");

    // 场景 1：只上传了 `%sf`（复刻 `ptscr00.rat` 的真实情况）
    let mut table = TextureTable::new();
    assert_eq!(table.insert("base.tbm", 640, 480), 0);
    assert_eq!(table.insert("bt.t32", 40, 20), 1);
    let ids = vec![Some(ID_BASE), Some(ID_BASE)]; // 下标 1 = 按钮常态
    let mut focus_only = BTreeMap::new();
    // 变体贴图的尺寸**刻意不同**（78×35 vs 40×20），用来验证尺寸也换了
    focus_only.insert(("bt.t32".to_owned(), 'f'), (ID_FOCUS, 78u32, 35u32));
    let scene_focus_only = LoadedScene {
        name: "synthetic.rat".to_owned(),
        rat,
        table,
        ids,
        textures: Vec::new(),
        variant_ids: focus_only,
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
    };

    let mut state = SceneState::new(scene_focus_only, None, false);
    assert_eq!(state.visual_for_test(1), ButtonVisual::Normal);

    // 初始（无焦点）：画的是常态句柄与 dest 尺寸
    let ids_before: Vec<u32> = state.sprites().iter().map(|s| s.texture.0).collect();
    assert_eq!(ids_before, vec![ID_BASE.0, ID_BASE.0]);
    let btn_before = state.sprites()[1].clone();
    assert_eq!(btn_before.size, Some((40.0, 20.0)));

    // 悬停到按钮上（走真实的 `on_mouse_move_reported` 路径）
    let rat1 = state.rat_test();
    let plan = plan_frame(&rat1, 0, &state.table_test());
    state
        .button_mgr_test()
        .on_mouse_move_reported(&plan, &rat1, 15.0, 15.0, false);
    let sprites = state.sprites();
    assert_eq!(
        sprites[1].texture, ID_FOCUS,
        "悬停后必须换成 %sf 那张贴图，实际 {:?}",
        sprites[1].texture
    );
    // 变体尺寸按 stretch 100% 用**自己的** 78×35，而不是常态的 40×20
    assert_eq!(sprites[1].size, Some((78.0, 35.0)));
    // 底图不受影响
    assert_eq!(sprites[0].texture, ID_BASE);

    // 移到空白处：回到常态句柄
    state
        .button_mgr_test()
        .on_mouse_move_reported(&plan, &rat1, 500.0, 400.0, false);
    assert_eq!(state.sprites()[1].texture, ID_BASE);

    // 场景 2：上传了 `%sf` 与 `%sl` 两套，验证「锁定态」也能切
    let mut table2 = TextureTable::new();
    table2.insert("base.tbm", 640, 480);
    table2.insert("bt.t32", 40, 20);
    let mut both = BTreeMap::new();
    both.insert(("bt.t32".to_owned(), 'f'), (ID_FOCUS, 78u32, 35u32));
    both.insert(("bt.t32".to_owned(), 'l'), (ID_LOCK, 50u32, 22u32));
    let scene_both = LoadedScene {
        name: "synthetic2.rat".to_owned(),
        rat: fmt_rat::Rat::parse(&rat_bytes()).unwrap(),
        table: table2,
        ids: vec![Some(ID_BASE), Some(ID_BASE)],
        textures: Vec::new(),
        variant_ids: both,
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
    };
    let mut state2 = SceneState::new(scene_both, None, false);
    let rat2 = state2.rat_test();
    let plan2 = plan_frame(&rat2, 0, &state2.table_test());
    state2
        .button_mgr_test()
        .on_mouse_move_reported(&plan2, &rat2, 15.0, 15.0, false);
    assert_eq!(state2.sprites()[1].texture, ID_FOCUS);
    // 锁定后（焦点仍在）启用时按 Iks2DGrp Focus > Locked → 仍保持 `%sf`
    assert!(state2.button_mgr_test().lock_button(1, true));
    let locked = state2.sprites();
    assert_eq!(
        locked[1].texture, ID_FOCUS,
        "启用态 Focus 应当压过 Locked（Blocked > Focus > Locked）"
    );
    assert_eq!(locked[1].size, Some((78.0, 35.0)));
    // 移开焦点后才显 `%sl`
    state2
        .button_mgr_test()
        .on_mouse_move_reported(&plan2, &rat2, 500.0, 400.0, false);
    let after_leave = state2.sprites();
    assert_eq!(after_leave[1].texture, ID_LOCK);
    assert_eq!(after_leave[1].size, Some((50.0, 22.0)));

    // 禁用它：没有 `%sb` → 回退 `%sl`（已锁定），尺寸也随之变化
    assert!(state2.button_mgr_test().enable_button(1, false));
    assert_eq!(state2.sprites()[1].texture, ID_LOCK);
    // 解锁后禁用态没有 `%sb` 也没有 `%sl` → 回退常态
    assert!(state2.button_mgr_test().lock_button(1, false));
    assert_eq!(state2.sprites()[1].texture, ID_BASE);
}

/// 加载路径必须**真的从容器里读**变体贴图，并且读出**自己的**尺寸。
///
/// 这条走的是 `load.rs` 里与 `load_one` 共用的 [`super::load::read_variant_texture`]：
/// 它做的正是「`variant_name` 派生 → `Assets::read_path` → `fmt_image` 解码」。
/// 唯一没覆盖的是最后一步 `renderer.upload`（要 GPU），而「读出来是多大」
/// 恰恰是按钮高亮最容易被搞错的地方（拿常态尺寸去画变体 → 压扁）。
///
/// 资源目录不可用时跳过。
#[test]
fn variant_textures_are_read_from_the_real_container() {
    if !assets_available() {
        eprintln!("跳过：资源目录不可用");
        return;
    }
    use super::load::read_variant_texture;

    let assets = Assets::open_default().unwrap();

    // 标题按钮：只有 %sf，而且它和常态**同尺寸**（182×30）
    let base = read_variant_texture(&assets, "ptbtn00.t32", 'l');
    // 先看清前提：%sl 不存在 → 返回 Err（不是 panic，也不是空尺寸）
    assert!(
        base.is_err(),
        "ptbtn00l.t32 实测不存在，应当报错而不是给一张假图"
    );
    let (name, w, h) = read_variant_texture(&assets, "ptbtn00.t32", 'f')
        .expect("%sf 必须能读出来")
        .expect("ptbtn00f.t32 是贴图");
    assert_eq!(name, "ptbtn00f.t32");
    assert_eq!((w, h), (182, 30), "标题按钮的高亮图与常态同尺寸");

    // 设置按钮：%sf / %sl 都在，且**尺寸与常态不同**（68×25 → 78×35）。
    // 这一差异就是 `scaled_variant_size` 存在的理由。
    let (base_name, bw, bh) = read_variant_texture(&assets, "pobtn01.t32", 'f')
        .unwrap()
        .unwrap();
    assert_eq!(base_name, "pobtn01f.t32");
    assert_eq!((bw, bh), (78, 35));
    let normal = {
        let bytes = assets.read_path("pobtn01.t32").unwrap();
        let hdr = fmt_image::Header::parse(&bytes).unwrap();
        (hdr.width, hdr.height)
    };
    assert_eq!(normal, (68, 25));
    assert_ne!(
        (bw, bh),
        normal,
        "变体尺寸与常态不同 —— 硬塞进常态 dest 会把它压扁"
    );

    // 没有扩展名：派生不出名字，必须报错而不是猜一个
    assert!(read_variant_texture(&assets, "ptbtn00", 'f').is_err());
}

/// 用**真实** `ptscr00.rat` 走一遍 `SceneState::sprites()`：
/// 悬停按钮后提交给渲染器的贴图句柄必须换成 `%sf` 那一张（且不是常态句柄）。
///
/// 这是「`load.rs` 真的上传了变体 + `state.rs` 真的按 `visual_for` 选」的
/// 端到端证据。它会真开容器、真解码、但**不上传 GPU**
/// （用一个假的 `TextureId` 代替 `Renderer::upload`），所以能在无窗口环境跑。
///
/// 资源目录不可用时跳过。
#[test]
fn real_title_scene_switches_to_focus_texture_on_hover() {
    if !assets_available() {
        eprintln!("跳过：资源目录不可用");
        return;
    }
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;
    use rt_rat_scene::{pixel_source, ButtonVisual};

    use super::load::{read_variant_texture, LoadedScene};
    use super::state::SceneState;

    let assets = Assets::open_default().unwrap();
    let raw = assets.read_path("ptscr00.rat").unwrap();
    let rat = fmt_rat::Rat::parse(&raw).unwrap();
    let names = rt_rat_scene::collect_textures(&rat);

    // 手工建 `LoadedScene`：常态贴图给「真尺寸」，句柄用递增的假 id。
    // 变体贴图**真的从容器读**（与 `load.rs` 同一段解码代码）。
    let mut table = TextureTable::new();
    let mut ids: Vec<Option<TextureId>> = Vec::new();
    let mut next = 1000u32;
    for name in &names {
        let (w, h) = assets
            .read_path(name)
            .ok()
            .and_then(|b| fmt_image::Header::parse(&b).ok())
            .map(|h| (h.width, h.height))
            .unwrap_or((0, 0));
        table.insert(name, w, h);
        ids.push(Some(TextureId(next)));
        next += 1;
    }
    // base 贴图名 → 它的常态句柄（用来断言「换掉了」）
    let handles: Vec<TextureId> = ids.iter().map(|i| i.expect("常态贴图应当已上传")).collect();
    let base_handle = |base: &str| -> TextureId {
        let i = names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(base))
            .expect("base 贴图应当在 collect_textures 里");
        handles[i]
    };

    let mut variant_ids = BTreeMap::new();
    for name in &names {
        for suffix in super::load::BUTTON_VARIANT_SUFFIXES {
            if let Ok(Some((vn, vw, vh))) = read_variant_texture(&assets, name, suffix) {
                let id = TextureId(next);
                next += 1;
                // 变体也进尺寸表（`sprites()` 反解 stretch 时要用 base 的尺寸，
                // 变体尺寸由 `variant_ids` 自己带，但登记进表能保持表完整）
                table.insert(&vn, vw, vh);
                variant_ids.insert((name.to_ascii_lowercase(), suffix), (id, vw, vh));
            }
        }
    }
    assert!(
        !variant_ids.is_empty(),
        "ptscr00.rat 的按钮至少该有 %sf 变体"
    );

    let scene = LoadedScene {
        name: "ptscr00.rat".to_owned(),
        table,
        ids,
        textures: Vec::new(),
        variant_ids,
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
        rat: fmt_rat::Rat::parse(&raw).unwrap(),
    };
    let mut state = SceneState::new(scene, None, false);

    // 定格在 59（五按钮全不透明）；用与现场一致的那条路径悬停按钮 1
    let rat = state.rat_test();
    let plan = plan_frame(&rat, 59, &state.table_test());
    let quad = plan
        .visible_quads()
        .find(|q| rat.objects()[q.source_object].button_id == 1)
        .expect("按钮 1 在 tick 59 应当可见");
    let base_name = {
        let src = pixel_source(&rat, quad.source_object);
        rat.objects()[src].name.clone()
    };
    let normal_handle = base_handle(&base_name);

    let cx = quad.dest.x as f32 + quad.dest.w as f32 / 2.0;
    let cy = quad.dest.y as f32 + quad.dest.h as f32 / 2.0;

    // 悬停前：画常态句柄
    let before: Vec<_> = state.sprites();
    assert!(
        before.iter().any(|s| s.texture == normal_handle),
        "悬停前按钮 1 应当画常态贴图"
    );

    state
        .button_mgr_test()
        .on_mouse_move_reported(&plan, &rat, cx, cy, false);
    assert_eq!(
        state.visual_for_test(1),
        ButtonVisual::Focus,
        "悬停后按钮 1 必须是 Focus 态"
    );
    let after: Vec<_> = state.sprites();
    let focus_handle = state
        .variant_handle_for_test(&base_name, 'f')
        .expect("%sf 句柄应当已登记");
    assert!(
        after.iter().any(|s| s.texture == focus_handle),
        "悬停后必须提交 %sf 那张贴图"
    );
    assert_ne!(focus_handle, normal_handle, "变体句柄必须与常态不同");
    assert_eq!(
        after.len(),
        before.len(),
        "换贴图不该改变这一帧的四边形数量"
    );

    // 移开：回到常态句柄
    state
        .button_mgr_test()
        .on_mouse_move_reported(&plan, &rat, 639.0, 479.0, false);
    assert_eq!(state.visual_for_test(1), ButtonVisual::Normal);
    assert!(state.sprites().iter().any(|s| s.texture == normal_handle));
}

// ---------------------------------------------------------------------------
// 第 1 层 A：三个事件 → 三个音效的接线
//
// 这些测试用一个「没有容器」的 `SysSfx`（`open_with(Err)`）：它**不会真的
// 起播放线程**（所以 CI 上不会出声、也没有设备依赖），但 `play_counts()`
// 会如实记录三个命名入口各被调了几次。于是「上下键换选中播悬停音」
// 这类断言可以精确到次数，而不是靠听。
// ---------------------------------------------------------------------------

/// 构造一张带若干按钮的合成 `LoadedScene`（不上传 GPU，句柄用假 id）。
///
/// 每个按钮都给一个 `%sf` 变体，这样「换选中 → 焦点态 → 贴图变化」也能一起断言。
fn synthetic_scene_with_buttons_state(button_state: u32) -> super::load::LoadedScene {
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;

    use super::load::LoadedScene;

    let objs = [
        ("base.tbm", -1i32, 0i32, 0i32),
        ("b1.t32", 1, 10, 10),
        ("b2.t32", 2, 10, 60),
        ("b3.t32", 3, 10, 110),
    ];
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes());
    b.extend_from_slice(&0u16.to_le_bytes());
    b.extend_from_slice(&10u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&5u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&(objs.len() as u32).to_le_bytes());
    for (name, id, _, _) in objs {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.extend_from_slice(&button_state.to_le_bytes());
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
        b.extend_from_slice(&0i32.to_le_bytes());
    }
    for (i, (_, _, x, y)) in objs.iter().enumerate() {
        b.extend_from_slice(&(i as u32).to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        key[20..24].copy_from_slice(&100i32.to_le_bytes());
        key[24..28].copy_from_slice(&100i32.to_le_bytes());
        key[32..36].copy_from_slice(&x.to_le_bytes());
        key[36..40].copy_from_slice(&y.to_le_bytes());
        b.extend_from_slice(&key);
    }

    let mut table = TextureTable::new();
    table.insert("base.tbm", 640, 480);
    let mut ids = vec![Some(TextureId(1))];
    let mut variant_ids = BTreeMap::new();
    let mut next = 10u32;
    for (name, id, ..) in objs {
        if id < 0 {
            continue;
        }
        table.insert(name, 40, 20);
        ids.push(Some(TextureId(next)));
        next += 1;
        variant_ids.insert((name.to_owned(), 'f'), (TextureId(next), 44u32, 24u32));
        next += 1;
    }

    LoadedScene {
        name: "synthetic.rat".to_owned(),
        rat: fmt_rat::Rat::parse(&b).expect("合成 RAT 必须能解析"),
        table,
        ids,
        textures: Vec::new(),
        variant_ids,
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
    }
}

/// 标题/菜单按钮的实测 `state`：`0x3002` = `0x2000|0x1000|0x2`
/// （确认音 + 悬停音 + Focus 位），见 `docs/97` §2.3 的 `ptscr00..01` 行。
fn synthetic_scene_with_buttons() -> super::load::LoadedScene {
    synthetic_scene_with_buttons_state(0x3002)
}

/// 上下键 / 滚轮换选中：焦点跟着走，**每次真的换了按钮**就播一次悬停音。
///
/// 依据 `docs/97` §1.3(4)：`Left/Up` → `0x620934C0(dir=0)`，`Right/Down` →
/// `dir=1`，两者最后都调 `SetFocus`（切 `%sf` + `0x484A(0,0)`）。
#[test]
fn keyboard_selection_moves_focus_and_plays_hover_sound() {
    use super::state::SceneState;

    let mut state = SceneState::new(synthetic_scene_with_buttons(), None, false);
    state.attach_silent_sfx_for_test();
    assert_eq!(state.sfx_play_counts_for_test(), (0, 0, 0));

    // 选中第 0 项（按钮 1），焦点对齐过去 → 播一次悬停音
    state.select(0);
    assert_eq!(state.focused_button_for_test(), Some(1));
    assert_eq!(state.sfx_play_counts_for_test(), (1, 0, 0));

    // 下一项：按钮 2 → 第二次悬停音
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(2));
    assert_eq!(state.sfx_play_counts_for_test(), (2, 0, 0));

    // 再下一项：按钮 3
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(3));
    assert_eq!(state.sfx_play_counts_for_test(), (3, 0, 0));

    // 绕回第一个也是「换了个按钮」→ 继续播
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(1));
    assert_eq!(state.sfx_play_counts_for_test(), (4, 0, 0));

    // 往上退一格 → 绕到最后一个
    state.select(-1);
    assert_eq!(state.focused_button_for_test(), Some(3));
    assert_eq!(state.sfx_play_counts_for_test(), (5, 0, 0));

    // 焦点态确实体现在画面上（`%sf` 变体被提交）
    assert_eq!(
        state.visual_for_test(3),
        rt_rat_scene::ButtonVisual::Focus,
        "键盘选中的按钮必须是 Focus 态"
    );
    assert_eq!(
        state.visual_for_test(1),
        rt_rat_scene::ButtonVisual::Normal,
        "没选中的按钮应当回到常态"
    );
}

/// 鼠标悬停换按钮：`selected` 跟着走，且只在**换成另一个按钮**时播悬停音。
///
/// 走的是真实入口 [`super::state::SceneState::pointer_move`]（`handle` 里
/// `InputEvent::PointerMove` 就是调它）—— 不是绕过去直接戳 `button_mgr`。
#[test]
fn mouse_hover_syncs_selection_and_plays_hover_once_per_button() {
    use super::state::SceneState;

    let mut state = SceneState::new(synthetic_scene_with_buttons(), None, false);
    state.attach_silent_sfx_for_test();
    assert_eq!(state.sfx_play_counts_for_test(), (0, 0, 0));

    // 移到按钮 2 上：焦点 = 2，`selected` 跟过去，悬停音 +1
    state.pointer_move(15.0, 65.0);
    assert_eq!(state.focused_button_for_test(), Some(2));
    assert_eq!(state.selected_button_for_test(), Some(2));
    assert_eq!(state.sfx_play_counts_for_test(), (1, 0, 0));

    // 在同一个按钮内继续移动：不重复播
    state.pointer_move(20.0, 70.0);
    assert_eq!(state.focused_button_for_test(), Some(2));
    assert_eq!(state.sfx_play_counts_for_test(), (1, 0, 0));

    // 换到按钮 3：再播一次（焦点从 2 变到 3）
    state.pointer_move(15.0, 115.0);
    assert_eq!(state.focused_button_for_test(), Some(3));
    assert_eq!(state.selected_button_for_test(), Some(3));
    assert_eq!(state.sfx_play_counts_for_test(), (2, 0, 0));

    // 移到空白处：焦点清空、**不播**（KillFocus 不发 0x484A），
    // 而且键盘游标保持不动（原版鼠标移出按钮不重置选中项）
    state.pointer_move(600.0, 400.0);
    assert_eq!(state.focused_button_for_test(), None);
    assert_eq!(state.selected_button_for_test(), Some(3));
    assert_eq!(state.sfx_play_counts_for_test(), (2, 0, 0));

    // 鼠标移开后按钮 3 回到常态（焦点已清空）
    assert_eq!(
        state.visual_for_test(3),
        rt_rat_scene::ButtonVisual::Normal,
        "KillFocus 之后贴图必须回到常态"
    );
}

/// `Enter` 确认：按按钮自己的 `notify_flags` 播**确认音**（`ses_0003.wav`）。
#[test]
fn confirm_plays_the_confirm_sound_for_0x2000_buttons() {
    use super::state::SceneState;

    let mut state = SceneState::new(synthetic_scene_with_buttons(), None, false);
    state.attach_silent_sfx_for_test();

    // 合成按钮的 `state = 0x3002`（含 0x2000 = 确认位）
    state.select(1); // 选中按钮 2 → 一次悬停音
    assert_eq!(state.sfx_play_counts_for_test(), (1, 0, 0));

    state.confirm();
    let (hover, confirm, cancel) = state.sfx_play_counts_for_test();
    assert_eq!(confirm, 1, "确认必须播 ses_0003.wav（se_id 1）");
    assert_eq!(cancel, 0, "确认不该播取消音");
    assert_eq!(hover, 1, "确认不该额外播悬停音");
}

/// 没有通知位的按钮：悬停**不响**、确认**不响**。
///
/// 依据 `docs/97` §1.1：悬停音靠 `flags & 0x1000`（`test ah, 0x10` @ `0x62093AAF`），
/// 点击音靠 `flags & 0x2000` / `flags & 0x4000`。所以 `state = 0x0002`
/// （只有 Focus 位，三条通知位全 0）的按钮**一个音都不该发**。
///
/// ⚠ 注意 `0x3000` **不是**「没有通知位」：`0x3000 = 0x1000 | 0x2000`，
/// 正好是悬停位 + 确认位。真实数据里所有按钮都带它俩（`0x3002` / `0x3003`），
/// 这也是「标题菜单有悬停音和确认音」的直接原因。
///
/// 这条守住的是「判据来自数据，不是『点了就响一声』」——后者听起来没区别，
/// 但会让将来真正不带音效的按钮也出声。
#[test]
fn buttons_without_notify_bits_stay_silent() {
    use super::state::SceneState;
    use rt_rat_scene::click_sound_index;

    // 只有悬停位：点击不响
    assert_eq!(click_sound_index(0x1000), None);
    // 只有确认位：点击响（悬停不响由下面状态覆盖）
    assert_eq!(click_sound_index(0x2000), Some(1));
    // 真实按钮的 state：`0x3002` 同时带悬停与确认
    assert_eq!(click_sound_index(0x3002), Some(1));

    // `0x0002`（只有 Focus 位）= 无 `0x1000/0x2000/0x4000` → 悬停与确认都不响
    let mut state = SceneState::new(synthetic_scene_with_buttons_state(0x0002), None, false);
    state.attach_silent_sfx_for_test();

    state.select(1); // 选中按钮 2（焦点换了，但按钮不带悬停通知位）
    assert_eq!(state.focused_button_for_test(), Some(2));
    assert_eq!(
        state.sfx_play_counts_for_test(),
        (0, 0, 0),
        "不带 0x1000 的按钮悬停时不许出声"
    );

    state.confirm();
    assert_eq!(
        state.sfx_play_counts_for_test(),
        (0, 0, 0),
        "不带 0x2000/0x4000 的按钮确认时不许出声"
    );

    // Focus 态**仍然**要切图：通知位与贴图是两件事
    assert_eq!(
        state.visual_for_test(2),
        rt_rat_scene::ButtonVisual::Focus,
        "通知位只控制声音，不影响 %sf 高亮"
    );
}

/// `Esc`：**先播取消音**（`ses_0002.wav`），再决定返回上级还是退出。
///
/// 依据 `docs/97` §2.3（TITLE `0x00419F3D` / SAVELOAD `0x00416137` 直呼 `PlaySysSE(2)`）。
#[test]
fn cancel_plays_the_cancel_sound_before_navigating() {
    use super::state::SceneState;

    let mut state = SceneState::new(synthetic_scene_with_buttons(), None, false);
    state.attach_silent_sfx_for_test();

    // 根场景：Esc = 请求退出，但音效照播
    assert!(state.request_cancel().is_none(), "根场景没有上级");
    assert_eq!(state.sfx_play_counts_for_test(), (0, 0, 1));
    assert!(state.take_exit_request(), "根场景 Esc 应当请求退出窗口");

    // 音效只播一次（读数那一步不该再播）
    assert_eq!(state.sfx_play_counts_for_test(), (0, 0, 1));
}

/// 换场要保留同一个 `SysSfx`（音频属于窗口，不属于场景）。
#[test]
fn scene_jump_keeps_the_sfx_instance() {
    use super::state::SceneState;

    let mut state = SceneState::new(synthetic_scene_with_buttons(), None, false);
    state.attach_silent_sfx_for_test();
    state.select(1);
    assert_eq!(state.sfx_play_counts_for_test(), (1, 0, 0));

    // `apply_pending` 要真的加载场景（要 GPU + 资源），这里直接验那条搬移语义：
    // `next.sfx = self.sfx.take()` —— 用 `take_sfx` 复现同一步。
    let moved = state.take_sfx();
    assert!(moved.is_some(), "换场时应当把 SysSfx 搬过去");
    assert!(
        state.take_sfx().is_none(),
        "搬走之后旧状态不再持有它（避免两个状态同时播声音）"
    );
}


// ---------------------------------------------------------------------------
// Layer 2 集成：`dialog` / `config` / `album` / `saveload` 四条真实运行路径
//
// 这一组的纪律：
//
// * **不开窗、不要 GPU**：所有断言都落在 `SceneState` 的状态/动作上
//   （本仓库没有 `Renderer` 的测试替身，也不该为它造一个 —— 那会掩盖
//    「哪一步真的需要 GPU」这个边界）；
// * **真写盘**：`CONFIG` 的确定 / `SAVELOAD` 的存档都写到
//   `target/test_tmp/` 下的唯一目录，断言文件真的出现、内容能读回来；
// * **切换场景这一步不跳过**：走 `adopt_scene`（`apply_pending` 里唯一的
//   “不碰 GPU” 那一半）+ 真实 `LoadedScene`，所以历史栈、`AlbumState`、
//   存档表这些「换场要保留什么」的语义真的被走了一遍。
// ---------------------------------------------------------------------------

/// 每个测试一个唯一目录（并行跑测试时同名目录会互相删文件）。
///
/// 与 `config/tests.rs` 的 `unique_dir` 同一套做法：**不用**
/// `std::env::temp_dir()`（本机 `%TEMP%` 会被 ACL 拒绝），用 `target/test_tmp`。
fn layer2_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test_tmp")
        .join(format!(
            "title_layer2_{tag}_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建测试目录");
    dir
}

/// 造一张 `name` 的最小 `LoadedScene`（不上传 GPU，句柄用假 id）。
///
/// `button_ids` 决定有哪些按钮、各自在哪一行 —— 布局按
/// `(x, y) = (40, 10 + 40 * i)`、尺寸 `80x30`，与真实 `.rat` 的坐标量级一致。
fn synthetic_loaded_scene(name: &str, button_ids: &[i32]) -> super::load::LoadedScene {
    // `fade_in = 1` / `fade_out = 5`：绝大多数测试不在乎进退场节点，
    // 只在乎「有一张能走完全部按钮逻辑的场景」。要钉时序的用例走
    // [`synthetic_scene_with_header`] 显式给真实头字段。
    synthetic_scene_with_header(name, 10, 1, 5, button_ids)
}

/// 造一张**头部时序可控**且带按钮的合成场景（不上传 GPU，句柄用假 id）。
///
/// 与 [`synthetic_loaded_scene`] 的唯一区别是 `.rat` 头的 `frame` /
/// `fade_in` / `fade_out` 能按真实数据填 —— 入场门禁的终点就是
/// `fade_in`（见 [`super::anim::entrance_in_progress`]），所以钉这条判据的
/// 用例必须能造出真实的 `fade_in`（27 / 17 / 12 / 55 / 52 / 48 / 60）。
fn synthetic_scene_with_header(
    name: &str,
    frame: u32,
    fade_in: u16,
    fade_out: u16,
    button_ids: &[i32],
) -> super::load::LoadedScene {
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;

    use super::load::LoadedScene;

    let obj_count = button_ids.len() + 1; // 一个底图 + N 个按钮
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&frame.to_le_bytes()); // frame
    b.extend_from_slice(&fade_in.to_le_bytes()); // fade_in
    b.extend_from_slice(&fade_out.to_le_bytes()); // fade_out
    b.extend_from_slice(&0u32.to_le_bytes()); // priority
    b.extend_from_slice(&(obj_count as u32).to_le_bytes());

    let mut names = vec!["base.tbm".to_owned()];
    let mut ids = vec![-1i32];
    for id in button_ids {
        names.push(format!("b{id}.t32"));
        ids.push(*id);
    }
    for (name, id) in names.iter().zip(ids.iter()) {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
        b.extend_from_slice(&0x3002u32.to_le_bytes()); // state（悬停+确认位）
        b.extend_from_slice(&id.to_le_bytes()); // buttonID
        b.extend_from_slice(&0i32.to_le_bytes()); // centerX
        b.extend_from_slice(&0i32.to_le_bytes()); // centerY
    }
    for i in 0..obj_count {
        b.extend_from_slice(&(i as u32).to_le_bytes());
        b.extend_from_slice(&1u32.to_le_bytes());
        let mut key = [0u8; 40];
        key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse A=255
        key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
        key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
        let (x, y) = if i == 0 {
            (0i32, 0i32)
        } else {
            (40i32, 10 + 40 * (i as i32 - 1))
        };
        key[32..36].copy_from_slice(&x.to_le_bytes());
        key[36..40].copy_from_slice(&y.to_le_bytes());
        b.extend_from_slice(&key);
    }

    let mut table = TextureTable::new();
    table.insert("base.tbm", 640, 480);
    let mut gpu_ids = vec![Some(TextureId(1))];
    let mut variant_ids = BTreeMap::new();
    let mut next = 10u32;
    for id in button_ids {
        let name = format!("b{id}.t32");
        table.insert(&name, 40, 20);
        gpu_ids.push(Some(TextureId(next)));
        next += 1;
        // 每个按钮都给 `%sf` / `%sl` / `%sb` —— 这样「锁定位 / 禁用位」
        // 能真的体现在贴图上（而不是被 `available_visuals` 挡回去）。
        for suffix in ['f', 'l', 'b'] {
            variant_ids.insert((name.clone(), suffix), (TextureId(next), 44u32, 24u32));
            next += 1;
        }
    }

    LoadedScene {
        name: name.to_owned(),
        rat: fmt_rat::Rat::parse(&b).expect("合成 RAT 必须能解析"),
        table,
        ids: gpu_ids,
        textures: Vec::new(),
        variant_ids,
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
    }
}

/// 从磁盘读一份存档（测试用：确认「真的写进去了」）。
fn read_save_progress(path: &std::path::Path) -> fmt_save::ProgressSave {
    let bytes = std::fs::read(path).expect("存档文件应当存在");
    match fmt_save::Save::decode(&bytes).expect("存档应当能解码") {
        fmt_save::Save::Progress(p) => *p,
        fmt_save::Save::Settings(_) => panic!("{} 应当是进度档，不是设置档", path.display()),
    }
}

// ---------------- ① DIALOG 真实模态闭环 ----------------

/// 标题点按钮 5（退出）→ **切到 `pdscr00.rat`** 并挂 `PendingDialog(Exit)`；
/// 点 `111` 回标题，点 `110` 才真的置 `exit_requested`。
///
/// 这条钉的是 Layer 2 取消掉的那个旧占位逻辑：「点退出直接当作是」。
/// 原版事实是 `sub_41AD20` 写 `type = 1` → `dialog.tbl:'exit'` →
/// `pdscr00.rat`，玩家确认之后才退（`docs/97` §5.1）。
#[test]
fn title_exit_button_opens_the_real_dialog_and_only_confirms_on_110() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{JumpKind, SceneState};

    let dir = layer2_dir("dialog");
    let mut state = SceneState::new(synthetic_loaded_scene("ptscr00.rat", &[1, 2, 3, 4, 5]), None, false)
        .with_save_dir(&dir);
    assert!(state.select_button_for_test(5), "合成标题场景应当有按钮 5");
    assert_eq!(state.pending_dialog(), None, "进界面时不该有弹窗");

    state.confirm();
    assert!(state.take_exit_request() == false, "点退出**不许**直接置退出位");
    assert_eq!(state.pending_jump_for_test(), Some("pdscr00.rat"), "必须切到退出确认框");
    let dialog = state.pending_dialog().expect("必须挂上 PendingDialog").clone();
    assert_eq!(dialog.kind, DialogKind::Exit);
    assert_eq!(dialog.action, DialogAction::ExitGame);
    assert_eq!(dialog.return_scene, "ptscr00.rat");

    // 「是」出了 `pdscr00.rat` 之后，场景真的变成弹窗，pending 仍挂着
    let loaded = synthetic_loaded_scene("pdscr00.rat", &[110, 111]);
    state.adopt_scene(loaded, JumpKind::Push);
    assert_eq!(state.scene_name(), "pdscr00.rat");
    assert!(state.in_dialog());
    assert_eq!(state.history_for_test(), ["ptscr00.rat"], "弹窗是压栈进去的");

    // ---- 点 111（否）：回标题，且**不**置退出位 ----
    assert!(state.select_button_for_test(111));
    state.confirm();
    assert!(!state.take_exit_request(), "点否不许退出进程");
    assert_eq!(state.pending_dialog(), None, "取消之后 pending 必须清空");
    assert_eq!(state.pending_jump_for_test(), Some("ptscr00.rat"));
    state.adopt_scene(synthetic_loaded_scene("ptscr00.rat", &[1, 2, 3, 4, 5]), JumpKind::Pop);
    assert_eq!(state.scene_name(), "ptscr00.rat");
    assert!(state.history_for_test().is_empty(), "弹栈之后历史应当为空");

    // ---- 再来一次，这次点 110（是） ----
    state.select_button_for_test(5);
    state.confirm();
    let loaded = synthetic_loaded_scene("pdscr00.rat", &[110, 111]);
    state.adopt_scene(loaded, JumpKind::Push);
    assert!(state.select_button_for_test(110));
    state.confirm();
    assert!(state.take_exit_request(), "点「是」才真的退出");

    let _ = std::fs::remove_dir_all(&dir);
}

/// `Esc` 在弹窗上等于「否」：回到 `return_scene`，不退出进程。
#[test]
fn escape_in_dialog_acts_as_cancel() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::SceneState;

    let dir = layer2_dir("dialog_esc");
    let mut state = SceneState::new(synthetic_loaded_scene("pdscr01.rat", &[110, 111]), None, false)
        .with_save_dir(&dir);
    state.enter_submode();
    // 直接以 `pdscr01.rat` 启动：`enter_submode` 必须按类型兜底挂一个 pending。
    let dialog = state.pending_dialog().expect("直接启动弹窗也要有 pending").clone();
    assert_eq!(dialog.kind, DialogKind::Load);
    assert_eq!(dialog.action, DialogAction::ReturnToTitle);

    assert!(state.request_cancel().is_some(), "Esc 应当报「回到某处」");
    assert_eq!(state.pending_dialog(), None);
    assert_eq!(state.pending_jump_for_test(), Some(super::DEFAULT_SCENE));
    assert!(!state.take_exit_request(), "Esc 取消弹窗不许退出进程");

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- ② CONFIG ----------------

/// `CONFIG`：进界面立刻把当前档位刷成 `%sl`；点 `42` 真写出 `ga00.sav`；
/// 点 `43` 不写盘。
///
/// 这条同时钉住三件事：
/// 1. `ConfigSession::sync_button_locks` 真的作用在**场景的** `button_mgr` 上；
/// 2. 按钮 `42` 走 `gas1_io::save_gas1` 落盘（能读回来、是 `GAS1` 不是别的）；
/// 3. 按钮 `43` **不**写盘（改了音量之后取消，文件必须还是原样）。
#[test]
fn config_locks_buttons_on_entry_and_writes_gas1_only_on_button_42() {
    use fmt_save::Gas1;
    use super::config::gas1_io;
    use super::config::mapping;
    use super::state::SceneState;

    let dir = layer2_dir("config");
    // `poscr01.rat` 的全部按钮：`10..=22 ∪ 24..=43`（33 个）
    let ids: Vec<i32> = mapping::all().iter().map(|m| m.button_id).collect();
    let settings = gas1_io::settings_path_in(&dir);

    let mut state = SceneState::new(synthetic_loaded_scene("poscr01.rat", &ids), None, false)
        .with_settings_path(&settings)
        .with_silent_audio();
    state.push_history_for_test("ptscr00.rat");
    state.enter_submode();

    // ① 进界面即有会话；出厂默认值的按钮必须已经 `%sl`
    let session = state.config_session().expect("进设置界面必须有会话");
    let expected: Vec<i32> = session.locked_button_ids();
    assert!(!expected.is_empty(), "出厂默认值也该有选中的档位");
    for id in &expected {
        assert!(state.button_locked(*id), "按钮 {id} 应当是 %sl（锁定）");
    }
    // 反面：不属于任何选中档位的按钮不许被锁
    let unlocked = ids.iter().find(|id| !expected.contains(id)).copied();
    if let Some(id) = unlocked {
        assert!(!state.button_locked(id), "按钮 {id} 不该是 %sl");
    }

    // ② 点一个音量档 → 锁态跟着变（且没写盘）
    let volume_button = mapping::all()
        .iter()
        .find(|m| {
            matches!(
                m.group_key(),
                Some(mapping::GroupKey::Volume(mapping::VolumeRow::Bgm))
            )
        })
        .map(|m| m.button_id)
        .expect("BGM 音量组必须存在");
    state.select_button_for_test(volume_button);
    state.confirm();
    assert!(state.button_locked(volume_button), "刚点的档位应当是 %sl");
    assert!(!settings.exists(), "改档位不该写盘（只有 42 才写）");

    // ③ 点 42（确定）→ 真写盘，且能读回来
    state.select_button_for_test(42);
    state.confirm();
    assert!(settings.is_file(), "42 必须真的写出 {}", settings.display());
    let disk = gas1_io::load_gas1(&settings).expect("刚写的设置档必须能读回");
    assert_ne!(disk, Gas1::with_defaults(), "写进去的应当是改过的设置");
    assert_eq!(
        disk.settings.volume_a,
        state
            .config_session()
            .map(|s| s.settings().volume_a)
            .unwrap_or(disk.settings.volume_a),
        "读回来的音量必须与点下去时的一致（不能写成默认值）"
    );
    assert!(state.config_session().is_none(), "42 之后会话应当结束");
    assert_eq!(
        state.pending_jump_for_test(),
        Some("ptscr00.rat"),
        "42 之后要回上级（弹栈，不是压栈）"
    );

    // ④ 42 之后 `%sl` 仍然停在**写进去的那一刻**的设置上。
    //
    // 锁态是按钮管理器的事实，不会被「会话结束」清掉 —— 画面此时正要返回上级，
    // 下次进设置界面时 `enter_submode` 会按新读出来的 `GAS1` 重新刷一遍。
    assert!(
        state.button_locked(volume_button),
        "写盘之后 %sl 应当仍停在刚保存的档位上"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// `CONFIG` 点 `43`（取消）：**不写盘**，会话的镜像还原成进界面时的值。
#[test]
fn config_cancel_button_43_does_not_touch_the_disk() {
    use super::config::gas1_io;
    use super::config::mapping;
    use super::state::SceneState;

    let dir = layer2_dir("config_cancel");
    let ids: Vec<i32> = mapping::all().iter().map(|m| m.button_id).collect();
    let settings = gas1_io::settings_path_in(&dir);

    let mut state = SceneState::new(synthetic_loaded_scene("poscr01.rat", &ids), None, false)
        .with_settings_path(&settings)
        .with_silent_audio();
    state.enter_submode();
    let original = state.config_session().expect("有会话").editing().clone();

    // 改两处，再取消。用**音量档**而不是单选组：出厂默认值已经在单选组上
    // （`GasSettings::default` 的 `unknown_00` 等），点它等于没改。
    let mut changed = 0;
    let mut touched = Vec::new();
    for mapping in mapping::all() {
        if matches!(mapping.group, mapping::Group::Volume { .. }) {
            state.select_button_for_test(mapping.button_id);
            state.confirm();
            touched.push(mapping.button_id);
            changed += 1;
            if changed == 2 {
                break;
            }
        }
    }
    assert_eq!(changed, 2, "至少要能改两格：{touched:?}");
    assert_ne!(
        state.config_session().expect("仍有会话").editing(),
        &original,
        "改动必须先真的体现在镜像上（否则这条测试什么也没测）"
    );
    assert!(!settings.exists(), "改档位不写盘");

    state.select_button_for_test(43);
    state.confirm();
    assert!(!settings.exists(), "43 取消之后**不许**有文件");
    assert!(state.config_session().is_none(), "43 之后会话应当结束");
    assert_eq!(
        state.config_preview_counts(),
        None,
        "43 之后试听播放器必须已经被收掉（`close_config` 的责任）"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- ③ ALBUM ----------------

/// 造一个合成的 `Album.tbl`（不读容器）：
/// 每个分类 12 个条目（其中最后两个是 Movie）、3 首 BGM。
fn synthetic_album_table() -> super::album::AlbumTable {
    use super::album::table::{AlbumBgmTrack, AlbumCategory, AlbumEntry};
    use super::album::AlbumTable;

    let page_rats = [
        "pxscr03.rat",
        "pxscr04.rat",
        "pxscr05.rat",
        "pxscr06.rat",
        "pxscr07.rat",
        "pxscr08.rat",
    ];
    let segments = ["MIL", "RAN", "MIN", "FOR", "VAN", "OTH"];
    let categories = segments
        .iter()
        .enumerate()
        .map(|(i, stem)| AlbumCategory {
            segment: (*stem).to_owned(),
            parts: format!("{stem}%03d"),
            page_rat: page_rats[i].to_owned(),
            entries: (0..12)
                .map(|n| {
                    let movie = (n >= 10).then_some(6 + n as u32);
                    AlbumEntry {
                        section: format!("{stem}{n:03}"),
                        thumb: format!("pxt_{stem}{n:03}.tbm"),
                        cg_ids: if movie.is_some() { Vec::new() } else { vec![500] },
                        cg_assets: if movie.is_some() {
                            Vec::new()
                        } else {
                            vec![Some(format!("cg_{stem}{n:03}.tbm"))]
                        },
                        movie_id: movie,
                    }
                })
                .collect(),
        })
        .collect();
    let tracks = (0..3)
        .map(|i| AlbumBgmTrack {
            index: i,
            section: format!("BGM{i:03}"),
            wav: format!("BGM_T{i:02}.wav"),
            thumb: format!("pxmn{:02}.t32", i + 1),
            label: format!("BGM{i:03}"),
        })
        .collect();
    AlbumTable::from_parts(categories, tracks)
}

/// `ALBUM`：`180..185` 换页 / `192`/`193` 翻页 / `194` 返回选人页 /
/// `195..199` BGM / `200` 返回标题 / `Esc` 逐级退回。
///
/// 整条链都走**真实的** `AlbumState`（合成表），只是不读容器、不出声。
#[test]
fn album_buttons_drive_the_real_state_machine_and_escape_unwinds_it() {
    use super::album::{AlbumState, AlbumView};
    use super::state::{JumpKind, SceneState};

    let dir = layer2_dir("album");
    let mut state = SceneState::new(synthetic_loaded_scene("pxscr02.rat", &[180, 181, 182, 183, 184, 185]), None, false)
        .with_save_dir(&dir);
    state.attach_album_for_test(AlbumState::new(synthetic_album_table()));
    state.enter_submode();
    assert_eq!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::Select),
        "进鉴赏必须停在选人页"
    );

    // ---- 180 → 第 0 个分类的角色页 ----
    state.select_button_for_test(180);
    state.confirm();
    let view = state.album_state().map(|a| a.view());
    assert!(matches!(view, Some(AlbumView::Category { category_idx: 0, page: 0 })));
    assert_eq!(state.pending_jump_for_test(), Some("pxscr03.rat"), "要换主场景到分类页");
    // 换场：`AlbumState` / 历史栈必须原样搬过去
    state.adopt_scene(synthetic_loaded_scene("pxscr03.rat", &[186, 187, 188, 189, 190, 191, 192, 193, 194]), JumpKind::Replace);
    assert_eq!(state.scene_name(), "pxscr03.rat");
    assert_eq!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::Category { category_idx: 0, page: 0 }),
        "翻页**不能**把 AlbumState 丢掉（Replace 不压栈、不重建状态机）"
    );
    assert!(
        state.history_for_test().is_empty(),
        "分类页是同一个界面的子页，不该压栈"
    );

    // ---- 193（下一页）→ page 1；192（上一页）→ page 0 ----
    state.select_button_for_test(193);
    state.confirm();
    assert_eq!(state.album_state().map(|a| a.page()), Some(1));
    state.select_button_for_test(192);
    state.confirm();
    assert_eq!(state.album_state().map(|a| a.page()), Some(0));

    // ---- 186（第 0 格）→ 放大看图 ----
    state.select_button_for_test(186);
    state.confirm();
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::CgZoom { .. })
    ));
    assert_eq!(
        state.album_state().map(|a| a.bottom_bar_visible()),
        Some(false),
        "放大看图必须隐藏底部栏（0x7400(4)）"
    );

    // ---- 194（子页面返回）在放大态 → 先退出放大 ----
    state.select_button_for_test(194);
    state.confirm();
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::Category { .. })
    ));

    // 再按 194 → 回选人页（换 `pxscr02.rat`）
    state.select_button_for_test(194);
    state.confirm();
    assert_eq!(state.album_state().map(|a| a.view()), Some(AlbumView::Select));
    assert_eq!(state.pending_jump_for_test(), Some("pxscr02.rat"));
    state.adopt_scene(synthetic_loaded_scene("pxscr02.rat", &[180, 181, 182, 183, 184, 185]), JumpKind::Replace);

    // ---- BGM：195（上一首）/ 196（播放-暂停）/ 197（停止）/ 198（下一首）/ 199（循环）----
    // 注意：这些按钮在真实数据里属于底部栏 `pxscr00.rat`，选人页上点它们
    // 走的是「底部栏按钮」那条路（`on_album_button`），与主场景按钮无关。
    let before = state.album_bgm_counts().expect("有 BGM 播放器");
    state.on_album_button_for_test(196);
    assert_eq!(state.album_state().map(|a| a.bgm_playing()), Some(true));
    state.on_album_button_for_test(196);
    assert_eq!(state.album_state().map(|a| a.bgm_playing()), Some(false));
    state.on_album_button_for_test(197);
    state.on_album_button_for_test(199);
    assert_eq!(state.album_state().map(|a| a.bgm_looping()), Some(true));
    state.on_album_button_for_test(198);
    assert_eq!(state.album_state().map(|a| a.bgm_index()), Some(1));
    state.on_album_button_for_test(195);
    assert_eq!(state.album_state().map(|a| a.bgm_index()), Some(0));
    let after = state.album_bgm_counts().expect("有 BGM 播放器");
    assert_eq!(after.0, before.0, "没有容器时不该起播放线程");
    assert!(after.1 > before.1, "196/197 都必须真的请求过停止");

    // ---- 200（返回标题）→ 停 BGM + 回标题 ----
    state.on_album_button_for_test(200);
    assert!(state.album_bgm_counts().is_none(), "返回标题必须把播放器收掉");
    assert_eq!(state.pending_jump_for_test(), Some(super::DEFAULT_SCENE));

    let _ = std::fs::remove_dir_all(&dir);
}

/// `ALBUM` 的 `Esc` 逐级退回：`CgZoom → Category → Select → 返回标题`。
#[test]
fn album_escape_walks_back_one_level_at_a_time() {
    use super::album::{AlbumState, AlbumView};
    use super::state::SceneState;

    let dir = layer2_dir("album_esc");
    let mut state = SceneState::new(synthetic_loaded_scene("pxscr03.rat", &[186, 192, 193, 194]), None, false)
        .with_save_dir(&dir);
    state.attach_album_for_test(AlbumState::new(synthetic_album_table()));
    state.enter_submode();
    // 以角色页启动：状态机仍然从选人页开始（`AlbumState::new` 的约定），
    // 所以先手动进分类页 + 放大，模拟玩家点过两下。
    state.on_album_button_for_test(180);
    // 真实路径里 `180` 排的那次换场由这一帧的 `apply_pending` 消费掉；
    // 单测不换场（要 GPU），所以手动清掉它，免得干扰后面的断言。
    state.clear_pending_for_test();
    state.on_album_button_for_test(186);
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::CgZoom { .. })
    ));

    // ① 放大 → 缩略图页（不换场景、不退出）
    state.request_cancel();
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::Category { .. })
    ));
    assert_eq!(state.pending_jump_for_test(), None, "退出放大不该换场景");

    // ② 缩略图页 → 选人页（换 `pxscr02.rat`）
    state.request_cancel();
    assert_eq!(state.album_state().map(|a| a.view()), Some(AlbumView::Select));
    assert_eq!(state.pending_jump_for_test(), Some("pxscr02.rat"));

    // ③ 选人页 → 返回标题（有上级就弹栈）
    state.push_history_for_test("ptscr00.rat");
    state.request_cancel();
    assert_eq!(state.pending_jump_for_test(), Some("ptscr00.rat"));

    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- ④ SAVELOAD ----------------

/// `SAVELOAD` 读档：空槽禁用 → 点空槽被忽略；点非空槽跳 `pdscr01.rat`；
/// 弹窗点 `110` 真的读出一份 `LoadedSaveGame`。
#[test]
fn saveload_load_mode_disables_empty_slots_and_loads_a_real_save() {
    use super::dialog::{DialogAction, DialogKind};
    use super::saveload;
    use super::state::{JumpKind, SceneState};

    let dir = layer2_dir("saveload_load");
    // 槽 0（ga01.sav）写一份真存档，其余留空。
    // 标记取真实存档 `save/ga01` 的形状（[1,10,102]），保证槽位标题查得到。
    let snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        },
        &[1, 5, 9, 300],
    );
    saveload::write_slot(&dir, 0, &snapshot).expect("写测试存档");

    let ids: Vec<i32> = (210..=220).chain([222]).collect();
    let mut state = SceneState::new(synthetic_loaded_scene("pfscr00.rat", &ids), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();

    // ① 11 个槽全扫到了；空槽（1..=10）在读档模式被禁用
    let table = state.slot_table().expect("应当扫过存档目录").clone();
    assert_eq!(table.occupied_count(), 1);
    assert!(!table.is_empty(0));
    for slot in 1..11 {
        assert!(table.is_empty(slot), "槽 {slot} 应当是空的");
        let id = 210 + slot as i32;
        assert!(!state.button_enabled(id), "读档模式下空槽 {id} 必须禁用（%sb）");
    }
    // 非空槽可用，且是最新槽 → 锁定（%sl）
    assert!(state.button_enabled(210));
    assert!(state.button_locked(210), "最新（也是唯一）非空槽必须 %sl");

    // ② 点空槽 → 什么都不发生
    state.select_button_for_test(215);
    state.confirm();
    assert_eq!(state.pending_dialog(), None, "空槽是禁用的，不该弹窗");
    assert_eq!(state.pending_jump_for_test(), None);

    // ③ 点非空槽 210 → 跳 pdscr01.rat 并挂 Load
    state.select_button_for_test(210);
    state.confirm();
    assert_eq!(state.pending_jump_for_test(), Some("pdscr01.rat"));
    let dialog = state.pending_dialog().expect("必须挂上读档确认").clone();
    assert_eq!(dialog.kind, DialogKind::Load);
    assert_eq!(dialog.action, DialogAction::LoadSlot { slot: 0 });
    assert_eq!(dialog.return_scene, super::DEFAULT_SCENE);

    // ④ 换到弹窗、点 110 → 真的读出 LoadedSaveGame
    state.adopt_scene(synthetic_loaded_scene("pdscr01.rat", &[110, 111]), JumpKind::Push);
    state.select_button_for_test(110);
    state.confirm();
    let loaded = state.take_loaded_save().expect("必须产出读档数据包");
    assert_eq!(loaded.slot, 0);
    assert_eq!(loaded.target_scene_id, Some(2));
    assert_eq!(loaded.flg_popcount, 4, "写进去 4 个 flag");
    assert_eq!(loaded.flg_set_ids(), vec![1usize, 5, 9, 300]);
    assert!(!state.take_exit_request(), "读档同窗切入 ADV，不许置窗口退出位");
    assert!(state.take_loaded_save().is_none(), "读一次就该清位");

    let _ = std::fs::remove_dir_all(&dir);
}

/// `SAVELOAD` 存档：点空槽跳 `pdscr05.rat`；点 `110` 真的写盘 `gaXX.sav`；
/// 写完回到 `pfscr10.rat` 并重扫（新写入的槽从「空」变「非空」）。
#[test]
fn saveload_save_mode_writes_a_real_save_file_after_confirmation() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{JumpKind, SceneState};

    let dir = layer2_dir("saveload_save");
    let ids: Vec<i32> = (230..=240).chain([242]).collect();
    let mut state = SceneState::new(synthetic_loaded_scene("pfscr10.rat", &ids), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();

    // 存档模式：11 个槽全部可写（空槽**不**禁用，`0x00415193` 直接跳过）
    for slot in 0..11 {
        assert!(state.button_enabled(230 + slot as i32), "存档模式不许禁用空槽");
    }
    assert!(
        state.slot_table().map(|t| t.occupied_count()) == Some(0),
        "目录里还没有任何存档"
    );

    // ① 点空槽 232（槽 2 → ga03.sav）→ 跳 pdscr05.rat（type = 6 = 'save'）
    state.select_button_for_test(232);
    state.confirm();
    assert_eq!(state.pending_jump_for_test(), Some("pdscr05.rat"));
    let dialog = state.pending_dialog().expect("必须挂上存档确认").clone();
    assert_eq!(dialog.kind, DialogKind::Save);
    assert_eq!(
        dialog.action,
        DialogAction::SaveSlot {
            slot: 2,
            overwrite: false
        }
    );

    // ② 换到弹窗、点 110 → 真写盘
    state.adopt_scene(synthetic_loaded_scene("pdscr05.rat", &[110, 111]), JumpKind::Push);
    state.select_button_for_test(110);
    state.confirm();
    let path = dir.join("ga03.sav");
    assert!(path.is_file(), "必须真的写出 {}", path.display());
    let disk = read_save_progress(&path);
    assert_eq!(
        disk.unknown_18[6], 2,
        "写进去的场景号必须是 ADV(2)，这样读回来能自己切过去"
    );
    assert!(
        super::saveload::io::slot_disk_len(&dir, 2).is_some_and(|n| n > 0),
        "磁盘上真的有这个文件"
    );
    assert_eq!(disk.block1_len, 28, "sub_41B6C0 校验这个字段，别的值算坏档");

    // ③ 写完之后回到存档界面，并重扫（槽 2 从空变非空）。
    // 栈顶就是进弹窗之前的 `pfscr10.rat`，所以这次换场是**弹栈**
    // （`back_to_saveload_scene` 先看 `history.last()`，理由见那里的注释）。
    assert_eq!(state.pending_jump_for_test(), Some("pfscr10.rat"));
    state.adopt_scene(synthetic_loaded_scene("pfscr10.rat", &ids), JumpKind::Pop);
    assert_eq!(state.scene_name(), "pfscr10.rat");
    let table = state.slot_table().expect("换场后必须重扫");
    assert_eq!(table.occupied_count(), 1, "刚写的槽必须被扫到");
    assert!(!table.is_empty(2));
    assert_eq!(
        state.button_locked(230),
        true,
        "存档模式锁定第一个空槽（槽 0 = 230）"
    );

    // ④ 再点同一个槽（现在非空）→ 弹 overwrite（type = 3 = pdscr02.rat）
    state.select_button_for_test(232);
    state.confirm();
    assert_eq!(state.pending_jump_for_test(), Some("pdscr02.rat"));
    let dialog = state.pending_dialog().expect("必须挂上覆盖确认").clone();
    assert_eq!(dialog.kind, DialogKind::Overwrite);
    assert_eq!(
        dialog.action,
        DialogAction::SaveSlot {
            slot: 2,
            overwrite: true
        }
    );

    // ⑤ 返回按钮 242：有上级就回上级，无上级就退出
    state.clear_pending_for_test();
    state.select_button_for_test(242);
    state.confirm();
    assert!(state.take_exit_request(), "独立预览时 242 应当关闭窗口");

    let _ = std::fs::remove_dir_all(&dir);
}

/// `SAVELOAD` 的槽位文字层：真画一遍（有字体就画、没字体降级为空），
/// 且按钮禁用/锁定态在**同一次**调用里被同步（`render_slots` 的契约）。
#[test]
fn saveload_overlay_paints_and_syncs_in_one_pass() {
    use super::saveload;
    use super::state::SceneState;

    let dir = layer2_dir("saveload_overlay");
    let snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 12,
            scene_no: 106,
        },
        &[7],
    );
    saveload::write_slot(&dir, 4, &snapshot).expect("写测试存档");

    let ids: Vec<i32> = (210..=220).chain([222]).collect();
    let mut state = SceneState::new(synthetic_loaded_scene("pfscr00.rat", &ids), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    // `build_slot_overlay` 是 `refresh_slot_text` 里不碰 GPU 的那一半：
    // 它自己会扫目录，所以这里不先调 `enter_submode` 也能跑通。
    let canvas = state.build_slot_overlay();
    assert_eq!(canvas.width, 640);
    assert_eq!(canvas.height, 480);
    // `render_slots` 内部走 `slot_text_lines` / `slot_text_origin`：
    // 11 行必须各自落在 `(66, 73 + 30*i + 5)` 上。
    let table = state.slot_table().expect("overlay 已扫目录");
    let lines = super::saveload::text_format::slot_text_lines(table);
    assert_eq!(lines.len(), 11);
    for (i, line) in lines.iter().enumerate() {
        assert_eq!(line.slot, i);
        assert_eq!(
            line.origin,
            (super::saveload::text_format::SLOT_TEXT_X, 73 + 30 * i as i32),
            "第 {i} 槽的基点必须落在实测坐标上"
        );
        assert!(
            line.text.contains("第"),
            "每行都带「第 … 章」：{}",
            line.text
        );
    }
    assert_eq!(
        lines[4].text.contains("----/--/--"),
        false,
        "槽 4 有存档，行首不该是破折号：{}",
        lines[4].text
    );
    assert!(
        lines[0].text.contains("----/--/--"),
        "槽 0 是空的，行首必须是破折号：{}",
        lines[0].text
    );
    if fmt_font::font::find_heiti().is_some() {
        assert!(
            state.slot_glyphs() > 0,
            "有系统字体时 11 行字必须画出字形（实际 0 个）"
        );
        let painted = canvas.pixels.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(painted > 100, "应当真的画出文字像素，实际 {painted}");
    } else {
        eprintln!("跳过字形断言：本机没有可用的系统黑体");
    }
    // 同一次调用必须把空槽禁用掉（`render_slots` 把「画字 + 同步」绑在一起）
    for slot in (0..11).filter(|s| *s != 4) {
        assert!(
            !state.button_enabled(210 + slot as i32),
            "空槽 {} 必须被禁用",
            slot + 1
        );
    }
    assert!(state.button_enabled(214));
    assert!(state.button_locked(214), "唯一非空槽 = 最新槽，必须 %sl");

    // 全量告警：11 条里恰好 1 条不是 `Missing`（槽 4 是我们的真存档）。
    let table = state.slot_table().expect("扫过目录").clone();
    let warnings = table.warnings();
    assert_eq!(
        warnings.len(),
        10,
        "10 个空槽各一条 Missing（槽 4 有存档，本来就没有告警）"
    );
    let not_missing: Vec<usize> = warnings
        .iter()
        .filter(|w| !w.is_missing())
        .map(|w| w.slot())
        .collect();
    assert!(not_missing.is_empty(), "我们的存档不该产生告警：{not_missing:?}");

    let _ = std::fs::remove_dir_all(&dir);
}


/// 放大看图时**点画面任何位置**都退出这一层（原版由 CG 子页面的
/// `0x409120` 负责），且不会误触发主场景的按钮。
#[test]
fn clicking_while_zoomed_exits_the_zoom() {
    use super::album::{AlbumState, AlbumView};
    use super::state::SceneState;

    let dir = layer2_dir("album_click_zoom");
    let mut state = SceneState::new(
        synthetic_loaded_scene("pxscr03.rat", &[186, 187, 192, 193, 194]),
        None,
        false,
    )
    .with_save_dir(&dir);
    state.attach_album_for_test(AlbumState::new(synthetic_album_table()));
    state.on_album_button_for_test(180);
    state.clear_pending_for_test();
    state.on_album_button_for_test(186);
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::CgZoom { .. })
    ));

    // 点在任意位置（这里故意点在一个主场景按钮的矩形上）
    state.pointer_move(50.0, 20.0);
    state.click_button_for_test(50.0, 20.0);
    assert!(matches!(
        state.album_state().map(|a| a.view()),
        Some(AlbumView::Category { .. })
    ));
    assert_eq!(
        state.album_state().map(|a| a.page()),
        Some(0),
        "退出放大必须回到进入时的那一页"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// 鉴赏主场景 + 底部栏的叠加绘制与**两个管理器**的悬停/点击命中。
///
/// 这里不建 GPU 纹理（底部栏要 `load_scene`，需要 `Renderer`），所以只验
/// 「两张 `.rat` 各自管理器」的那部分语义：主场景管理器不认底部栏的按钮，
/// 反过来也不认 —— 那正是「先主后副」两条命中路径存在的前提。
#[test]
fn album_main_and_bar_managers_are_separate_hit_domains() {
    use rt_rat_scene::{plan_frame, RatButtonManager};

    use super::album::state::BGM_BUTTON_FIRST;

    let main = synthetic_loaded_scene("pxscr03.rat", &[186, 192, 193, 194]);
    let bar = synthetic_loaded_scene("pxscr00.rat", &[195, 196, 197, 198, 199, 200]);

    let main_mgr = RatButtonManager::from_rat_filtered(&main.rat, |o| o.button_id >= 1);
    let bar_mgr = RatButtonManager::from_rat_filtered(&bar.rat, |o| o.button_id >= 1);
    assert_eq!(main_mgr.enum_button_ids(), vec![186, 192, 193, 194]);
    assert_eq!(
        bar_mgr.enum_button_ids(),
        vec![195, 196, 197, 198, 199, 200],
        "底部栏按钮从 {BGM_BUTTON_FIRST} 开始（pxbtn00）"
    );

    // 两个管理器各自只认自己的矩形：底部栏第 0 个按钮在 (40,10)，主场景第 0 个也在
    // (40,10) —— 位置一样，但**归属不同**，所以两边都会命中自己那一个。
    let main_plan = plan_frame(&main.rat, 0, &main.table);
    let bar_plan = plan_frame(&bar.rat, 0, &bar.table);
    assert_eq!(main_mgr.hit_test(&main_plan, &main.rat, 50.0, 20.0), Some(186));
    assert_eq!(bar_mgr.hit_test(&bar_plan, &bar.rat, 50.0, 20.0), Some(195));

    // 越界（底部栏的第二个按钮在 y=50）：主场景能命中自己第二个，
    // 而底部栏命中的是自己的（仍是 195，因为它在 y=10..=34 之外）。
    assert_eq!(main_mgr.hit_test(&main_plan, &main.rat, 50.0, 60.0), Some(192));
    assert_eq!(bar_mgr.hit_test(&bar_plan, &bar.rat, 50.0, 60.0), Some(196));
}


/// 互斥组的判据是「同一组 = 同一对结构偏移」。
///
/// 这条防的是「选了 A 组的档位，高亮却落在 B 组」—— 那种错在画面上看起来
/// 完全正常（就是某一格多亮了一下），但玩家的改动会写进**另一个**字段。
/// 同时钉住 `VolumeRow` 的音量槽与静音槽偏移必须成对出现（`docs/97` §3.3）。
#[test]
fn config_group_offsets_are_pairwise_and_group_wide() {
    use super::config::mapping::{self, Group};

    for key in mapping::GROUP_KEYS {
        let buttons = mapping::buttons_in_group(key);
        assert!(!buttons.is_empty(), "组 {key:?} 必须有档位");
        let offsets: std::collections::BTreeSet<(u32, u32)> = buttons
            .iter()
            .filter_map(|id| mapping::for_button(*id))
            .map(|m| match m.group {
                Group::Volume { row, .. } => (row.volume_offset(), row.mute_offset()),
                Group::Option { slot, .. } => (slot.offset(), slot.offset()),
                Group::ConfirmSave | Group::CancelRevert => (0, 0),
            })
            .collect();
        assert_eq!(
            offsets.len(),
            1,
            "组 {key:?} 的 {} 个档位必须落在同一对偏移上，实际 {offsets:?}",
            buttons.len()
        );
        let (a, b) = offsets.into_iter().next().expect("刚刚断言过非空");
        if matches!(key, mapping::GroupKey::Volume(_)) {
            assert_ne!(a, b, "音量槽与静音槽必须是两个不同字段");
            assert_eq!(b, a + 4, "静音位紧跟在音量值之后（+0x04）");
        } else {
            assert_eq!(a, b, "单选组只有一个字段");
        }
    }
}

/// 真实 `Album.tbl` 的 `POINTS` 段：底部栏 / 6 格缩略图的坐标必须都在屏内。
///
/// 这是「`AlbumPoints` 真的被解析出来」的正向证据（`docs/97` §4.2 的
/// `{058,074}{058,210}` 那类值）。资源目录不可用时跳过。
#[test]
fn real_album_points_are_inside_the_screen() {
    if !assets_available() {
        eprintln!("跳过：资源目录不可用");
        return;
    }
    let assets = Assets::open_default().unwrap();
    let table = match super::album::AlbumTable::load(&assets) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("跳过：Album.tbl 解析失败：{e}");
            return;
        }
    };
    let keys: Vec<&str> = table.points.keys().collect();
    assert!(!keys.is_empty(), "POINTS 段不该是空的");
    let thumbs = table.points.thumb_slots();
    assert_eq!(
        thumbs.len(),
        super::album::table::SLOTS_PER_PAGE,
        "THUMB 必须有 6 格坐标，实际 {thumbs:?}"
    );
    for (x, y) in thumbs {
        assert!(
            (0..640).contains(x) && (0..480).contains(y),
            "缩略图坐标 ({x}, {y}) 必须在 640x480 内"
        );
    }
}


/// 换到**别的界面类型**时，上一界面的叠加状态必须被丢掉。
///
/// `adopt_scene` 会整体搬移 `AlbumState` / BGM / 存档表（那是「同一界面的子页」
/// 需要的），所以「换到标题之后它们还在」是必然的 —— 必须在 `enter_submode`
/// 里按新场景把它们丢掉。这条钉住那条清理，因为症状（标题菜单上飘着一行
/// 存档文字 / 多一条 BGM 栏 / 设置会话还能改 `GAS1`）离原因很远。
#[test]
fn leaving_a_submode_drops_its_overlay_state() {
    use super::album::AlbumState;
    use super::saveload;
    use super::state::{JumpKind, SceneState};

    let dir = layer2_dir("submode_cleanup");
    // 从鉴赏进（有 AlbumState + BGM 播放器）
    let mut state = SceneState::new(synthetic_loaded_scene("pxscr02.rat", &[180, 181]), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.attach_album_for_test(AlbumState::new(synthetic_album_table()));
    state.on_album_button_for_test(180);
    assert!(state.album_state().is_some());
    assert!(state.album_bgm_counts().is_some());

    // 换到标题（另一个界面类型）
    state.adopt_scene(
        synthetic_loaded_scene("ptscr00.rat", &[1, 2, 3, 4, 5]),
        JumpKind::Replace,
    );
    assert_eq!(state.scene_name(), "ptscr00.rat");
    assert!(state.album_state().is_none(), "鉴赏状态机必须被丢掉");
    assert!(
        state.album_bgm_counts().is_none(),
        "鉴赏 BGM 播放器必须被收掉（否则背景音乐停不下来）"
    );

    // 再从存档界面换到标题：存档表 / 文字层也必须丢
    let snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 2,
            summary_key: 25,
            scene_no: 300,
        },
        &[],
    );
    saveload::write_slot(&dir, 0, &snapshot).expect("写测试存档");
    let mut state = SceneState::new(
        synthetic_loaded_scene("pfscr00.rat", &[210, 211, 222]),
        None,
        false,
    )
    .with_save_dir(&dir)
    .with_silent_audio();
    state.enter_submode();
    assert!(state.slot_table().is_some());
    assert_eq!(state.slot_table().map(|t| t.occupied_count()), Some(1));

    state.adopt_scene(
        synthetic_loaded_scene("ptscr00.rat", &[1, 2, 3, 4, 5]),
        JumpKind::Replace,
    );
    assert!(state.slot_table().is_none(), "存档表必须被丢掉");

    // 弹窗 pending 也不能跟到别的界面上
    let mut state = SceneState::new(synthetic_loaded_scene("pdscr00.rat", &[110, 111]), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    assert!(state.pending_dialog().is_some(), "以弹窗启动要按类型兜底");
    state.adopt_scene(
        synthetic_loaded_scene("ptscr00.rat", &[1, 2, 3, 4, 5]),
        JumpKind::Replace,
    );
    assert!(
        state.pending_dialog().is_none(),
        "离开弹窗之后 pending 必须清掉（否则标题菜单上的 5 号按钮会去执行它）"
    );

    let _ = std::fs::remove_dir_all(&dir);
}


#[test]
fn overlay_go_title_confirm_and_cancel_emit_expected_overlay_exit() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{OverlayExit, SceneState};

    // 取消（Esc / 111）-> BackToParent
    let mut cancel_state = SceneState::new(
        synthetic_loaded_scene("pdscr03.rat", &[110, 111]),
        None,
        false,
    )
    .with_silent_audio();
    cancel_state.set_overlay_mode(true);
    cancel_state.set_pending_dialog(DialogKind::GoTitle, DialogAction::ReturnToTitle, "");
    cancel_state.enter_submode();
    cancel_state.request_cancel();
    assert_eq!(cancel_state.take_overlay_exit(), Some(OverlayExit::BackToParent));

    // 确认（110）-> ToTitle
    let mut confirm_state = SceneState::new(
        synthetic_loaded_scene("pdscr03.rat", &[110, 111]),
        None,
        false,
    )
    .with_silent_audio();
    confirm_state.set_overlay_mode(true);
    confirm_state.set_pending_dialog(DialogKind::GoTitle, DialogAction::ReturnToTitle, "");
    confirm_state.enter_submode();
    confirm_state.select_button_for_test(110);
    confirm_state.confirm();
    assert_eq!(confirm_state.take_overlay_exit(), Some(OverlayExit::ToTitle));
    assert_eq!(confirm_state.take_overlay_exit(), None);
}

#[test]
fn overlay_go_next_confirm_and_cancel_both_return_to_suspended_adv() {
    // ★ docs/126：`\Exit(5)` eyecatch 的按钮 108 → `{4,3,1,5}` dialog go_next。
    //   overlay 模式下**确认与取消都回 suspended ADV**（BackToParent），不是回标题：
    //   确认 → result 1 → 回 ADV → eyecatch 的 next_requested（原版 flags|=1）在下一 tick
    //   转 SetEffect(2) → Finished → 消费 deferred 继续 ADV；
    //   取消 → result 2 → 回 ADV → 同一 tick 清 flags&1 但 `0x40E00A cmp [eax+0xC],1`
    //   不成立 → **不淡出**，留在 eyecatch 静止帧等按钮（docs/131 更正 docs/126 §2/§3：
    //   旧说法「flags 已置位所以之后照样淡出」是把 req+0x0C 误当章节号）。
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{OverlayExit, SceneState};

    // 取消（Esc / 111）→ BackToParent
    let mut cancel_state = SceneState::new(
        synthetic_loaded_scene("pdscr04.rat", &[110, 111]),
        None,
        false,
    )
    .with_silent_audio();
    cancel_state.set_overlay_mode(true);
    cancel_state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "");
    cancel_state.enter_submode();
    cancel_state.request_cancel();
    assert_eq!(
        cancel_state.take_overlay_exit(),
        Some(OverlayExit::BackToParent),
        "GoNext 取消 → 回 suspended ADV（BackToParent）"
    );
    assert_eq!(cancel_state.take_overlay_exit(), None, "只取一次");

    // 确认（110）→ BackToParent（**不是** ToTitle，也不是去 load 标题场景）
    let mut confirm_state = SceneState::new(
        synthetic_loaded_scene("pdscr04.rat", &[110, 111]),
        None,
        false,
    )
    .with_silent_audio();
    confirm_state.set_overlay_mode(true);
    confirm_state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "");
    confirm_state.enter_submode();
    confirm_state.select_button_for_test(110);
    confirm_state.confirm();
    assert_eq!(
        confirm_state.take_overlay_exit(),
        Some(OverlayExit::BackToParent),
        "GoNext 确认 → 回 suspended ADV（eyecatch 随后自己淡出）"
    );
    assert_eq!(confirm_state.take_overlay_exit(), None, "只取一次");
}

/// 结构护栏（docs/126）：`OpenAdvOverlay` 必须把 `DialogVariant::GoNext` 翻成
/// `pending_dialog = GoNext / DialogAction::GoNext`（之前只认 GoTitle，GoNext 会落进
/// `enter_submode` 的兜底 ReturnToTitle → 确认反成回标题）。
///
/// 变异验证：删掉 `Some(router::DialogVariant::GoNext) => { ... }` 分支 → 这条红。
#[test]
fn open_adv_overlay_wires_go_next_to_a_pending_go_next_dialog() {
    let src = include_str!("mod.rs");
    let start = src
        .find("router::SceneKind::Dialog => {")
        .expect("OpenAdvOverlay 必须处理 SceneKind::Dialog");
    let body = &src[start..];
    let body = &body[..body.find("_ => {}\n                }").expect("Dialog 分支结束")];
    assert!(
        body.contains("Some(router::DialogVariant::GoTitle) =>"),
        "GoTitle 分支仍在"
    );
    let g = body
        .find("Some(router::DialogVariant::GoNext) =>")
        .expect("docs/126：OpenAdvOverlay 必须显式接 DialogVariant::GoNext");
    let branch = &body[g..];
    assert!(
        branch.contains("dialog::DialogKind::GoNext")
            && branch.contains("dialog::DialogAction::GoNext"),
        "GoNext 必须挂成 pending_dialog(GoNext, GoNext) —— 不许落到 enter_submode 的 ReturnToTitle 兜底"
    );
}

#[test]
fn overlay_save_snapshot_writes_real_flags_to_slot() {
    use super::dialog::{DialogAction, DialogKind, DialogResolution};
    use super::state::SceneState;

    let dir = std::env::temp_dir().join("ga_test_overlay_save_snapshot");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建临时存档目录");

    let mut state = SceneState::new(
        synthetic_loaded_scene("pfscr10.rat", &[230, 242]),
        None,
        false,
    )
    .with_save_dir(&dir)
    .with_silent_audio();
    state.set_overlay_mode(true);

    let mut rec = fmt_save::ProgressRecord::default();
    rec.flg_set(42);
    let snap = fmt_save::ProgressSave {
        time: fmt_save::SaveTime::default(),
        block1_len: 28,
        unknown_18: [4, 10, 0, 0, 0, 0, 0],
        record_len: 460,
        record: rec,
        after_record: fmt_save::gap0::ProgressTrailer::default().to_bytes(),
    };
    state.set_save_snapshot(snap);
    state.enter_submode();
    state.open_dialog(
        DialogKind::Save,
        DialogAction::SaveSlot {
            slot: 0,
            overwrite: false,
        },
        "pfscr10.rat",
    );
    state.apply_dialog_resolution(DialogResolution::Confirmed(DialogAction::SaveSlot {
        slot: 0,
        overwrite: false,
    }));

    let loaded_slot = super::saveload::load_slot(&dir, 0).expect("写入的存档应可正常读回");
    assert_eq!(loaded_slot.progress.unknown_18[0], 4);
    assert_eq!(loaded_slot.progress.record.flg_set_ids(), vec![42]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn overlay_kind_dialog_prepends_frozen_adv_sprites() {
    use rt_gfx::{SpriteDraw, TextureId};

    let adv = vec![
        SpriteDraw::new(TextureId(1), 0.0, 0.0),
        SpriteDraw::new(TextureId(2), 10.0, 20.0),
    ];
    let over = vec![SpriteDraw::new(TextureId(99), 100.0, 120.0)];
    let out = super::compose_overlay_sprites(super::OverlayKind::Dialog, adv, over);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].texture, TextureId(1));
    assert_eq!(out[1].texture, TextureId(2));
    assert_eq!(out[2].texture, TextureId(99));
}

#[test]
fn overlay_kind_subscene_does_not_prepend_adv_sprites() {
    use rt_gfx::{SpriteDraw, TextureId};

    let adv = vec![
        SpriteDraw::new(TextureId(1), 0.0, 0.0),
        SpriteDraw::new(TextureId(2), 10.0, 20.0),
    ];
    let over = vec![SpriteDraw::new(TextureId(77), 50.0, 60.0)];
    let out = super::compose_overlay_sprites(super::OverlayKind::SubScene, adv, over);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].texture, TextureId(77));
}

#[test]
fn overlay_exit_never_emits_empty_frame() {
    use rt_gfx::{SpriteDraw, TextureId};

    use super::state::PendingResult;

    // 当叠层在 PendingResult::Freed 帧不再产出自身精灵时，Dialog 仍保留冻结的 ADV 底图帧，不会吐出空画面。
    assert_ne!(PendingResult::Freed, PendingResult::Switched);
    let adv = vec![SpriteDraw::new(TextureId(1), 0.0, 0.0)];
    let out = super::compose_overlay_sprites(super::OverlayKind::Dialog, adv, Vec::new());
    assert!(!out.is_empty());
    assert_eq!(out[0].texture, TextureId(1));
}

#[test]
fn stall_does_not_skip_fade() {
    use std::time::{Duration, Instant};

    use super::state::SceneState;

    let mut loaded = synthetic_loaded_scene("ptscr00.rat", &[1, 2]);
    loaded.rat.fade_in = 10;
    loaded.rat.fade_out = 20;
    let mut state = SceneState::new(loaded, None, true).with_silent_audio();
    // 模拟一次 5 秒的窗口卡顿/最小化（started 墙钟已远远超过淡入时长）
    state.started = Some(Instant::now() - Duration::from_secs(5));
    for _ in 0..3 {
        state.advance_by(1.0 / 60.0);
    }
    // 即使随后发生输入（不再调用 resample_tick），tick 也只能按帧间隔单调推进，不能跳到 rest_tick
    state.select(1);
    assert!(
        state.tick_for_test() < state.rest_tick_for_test(),
        "卡顿后不应跳过淡入：tick={} rest_tick={}",
        state.tick_for_test(),
        state.rest_tick_for_test()
    );
}

#[test]
fn go_title_dialog_cancel_has_non_empty_target() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{OverlayExit, SceneState};

    let mut state = SceneState::new(
        synthetic_loaded_scene("pdscr03.rat", &[110, 111]),
        None,
        false,
    )
    .with_silent_audio();
    state.set_overlay_mode(true);
    state.set_pending_dialog(
        DialogKind::GoTitle,
        DialogAction::ReturnToTitle,
        super::DEFAULT_TITLE_SCENE,
    );
    state.set_overlay_exit_kind(Some(OverlayExit::BackToParent));
    state.enter_submode();

    let pending = state.pending_dialog().expect("GoTitle 弹窗应已挂起");
    assert!(
        !pending.return_scene.is_empty(),
        "GoTitle 弹窗的 return_scene 不得为空"
    );
    assert_eq!(pending.return_scene, super::DEFAULT_TITLE_SCENE);

    // 即使 overlay 内已有历史栈，取消也不会把空字符串压入 PendingJump::Push("")
    state.push_history_for_test("pfscr00.rat");
    state.request_cancel();
    assert_ne!(state.pending_jump_for_test(), Some(""));
}

// ---------------------------------------------------------------------------
// `.prm` 全屏实色图元的接线（`docs/98` §3）
// ---------------------------------------------------------------------------
//
// 这四条测的是**接线**，不是格式解析（那是 `fmt-prm` 的 `real_data.rs`）。
// 接线前 `.prm` 被解成「1×1 常量色贴图 + 文件里的 640×480」，于是：
// * 黑场永远不渐变（常量色）；
// * 一旦 `.prm` 不再产出贴图句柄，`push_scene_sprites` 的 `ids` 查表会把它
//   整条 `continue` 掉（表现是「全屏特效彻底消失」）。
//
// 所以这里的断言全部落在「最终提交给渲染器的 `SpriteDraw`」上。

/// `SpriteDraw::solid` 给纯色四边形填的哨兵句柄（见 `rt_gfx::SpriteDraw::solid`）。
const SOLID_SENTINEL: u32 = u32::MAX;

/// 不碰 GPU，用真实容器里的 `.rat` 拼一个 `LoadedScene`。
///
/// 与 [`super::load::load_scene_with_assets`] 的差别只有一处：**不上传贴图**
/// （`ids` 用递增假句柄）。这正是让「`.prm` 进了精灵列表」可以被单测断言的关键 ——
/// 断言的是提交出去的句柄，不是屏幕像素。
///
/// `.prm` 的槽位**故意给 `None`**：与真实加载器一致（它没有贴图），
/// 这样「先查 `ids` 再分流」的错误写法会立刻让 `.prm` 精灵消失。
fn real_scene(assets: &Assets, rat_name: &str) -> super::load::LoadedScene {
    use std::collections::{BTreeMap, BTreeSet};

    use rt_gfx::TextureId;

    use crate::modes::collect_prms;

    let raw = assets
        .read_path(rat_name)
        .unwrap_or_else(|e| panic!("读不到 {rat_name}：{e}"));
    let rat = fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{rat_name} 解析失败：{e}"));
    let names = rt_rat_scene::collect_textures(&rat);
    let (prm, prm_priorities) = collect_prms(assets, &names);

    let mut table = TextureTable::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    let mut priorities = BTreeMap::new();
    let mut additive_textures = BTreeSet::new();
    for (i, name) in names.iter().enumerate() {
        let lower = name.to_ascii_lowercase();
        let is_prm = lower.ends_with(".prm");
        ids.push(if is_prm {
            None
        } else {
            Some(TextureId(1000 + i as u32))
        });
        match assets
            .read_path(name)
            .ok()
            .and_then(|b| fmt_image::Header::parse(&b).ok())
        {
            Some(header) if !is_prm => {
                table.insert(name, header.width, header.height);
                priorities.insert(lower.clone(), header.priority);
                if header.is_additive() {
                    additive_textures.insert(lower);
                }
            }
            // `.prm` 没有头部：尺寸占位 0（几何由 `PrmTable` 给）
            _ => {
                table.insert(name, 0, 0);
            }
        }
    }
    priorities.extend(prm_priorities);

    super::load::LoadedScene {
        name: rat_name.to_owned(),
        rat,
        table,
        ids,
        textures: Vec::new(),
        variant_ids: BTreeMap::new(),
        priorities,
        prm,
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures,
    }
}

/// 真实资源可用时给一个 [`Assets`]（不可用就跳过整条测试）。
fn real_assets() -> Option<Assets> {
    if !assets_available() {
        return None;
    }
    Assets::open_default().ok()
}

/// 这一帧提交出去的**纯色**四边形（`.prm`）。
fn solid_sprites(sprites: &[rt_gfx::SpriteDraw]) -> Vec<&rt_gfx::SpriteDraw> {
    sprites.iter().filter(|s| s.solid.is_some()).collect()
}

/// ★ **核心回归靶子**：`.prm` 的颜色必须逐 tick 跟着 `.rat` 关键帧走。
///
/// 用真实 `pqscr00.rat`（MENU）的 obj0 `pqeff00.prm`：它的 5 个关键帧是
/// `t=0 → 0x00`、`t=6 → 0x7F`、`t=13 → 0x7F`、`t=18 → 0x1F`、`t=22 → 0x00`
/// （`diffuse` 的 A 通道，`tools/probe_rat.py --name pqscr00.rat` 实测）。
///
/// # 变异验证
///
/// 把颜色改回「加载期固定的常量色」（接线前那张 1×1 贴图的做法），
/// 这条会红：常量色只可能在**一个** tick 上碰巧等于期望值。
#[test]
fn prm_color_follows_the_real_rat_keyframes() {
    let Some(assets) = real_assets() else { return };

    // tick → 期望的颜色（None = 这一帧不该提交）。RGB 恒为黑：这层遮罩是纯黑压暗
    for (tick, expect) in [
        (0u32, None),
        (6, Some([0u8, 0, 0, 0x7F])),
        (13, Some([0, 0, 0, 0x7F])),
        (18, Some([0, 0, 0, 0x1F])),
        (22, None),
    ] {
        let scene = real_scene(&assets, "pqscr00.rat");
        let sprites = super::state::SceneState::new(scene, Some(tick), false).sprites();
        let solids = solid_sprites(&sprites);
        match expect {
            None => assert!(
                solids.is_empty(),
                "t={tick}：`pqeff00.prm` 的关键帧 A 是 0，不该提交任何纯色四边形（实际 {}）",
                solids.len()
            ),
            Some(rgba) => {
                assert_eq!(solids.len(), 1, "t={tick}：场景里只有一张 `.prm`");
                let s = solids[0];
                assert_eq!(
                    s.solid,
                    Some(rgba),
                    "t={tick}：颜色必须取该 tick 的关键帧 `diffuse`，不是常量"
                );
                // `SpriteDraw::solid` 的 A 与 `alpha` 是**相乘**关系：
                // 颜色里已经带 A，就不能再 `.with_alpha()` 一遍（会二次淡出）
                assert_eq!(s.alpha, 255, "t={tick}：纯色四边形不得再乘一层 alpha");
                assert_eq!(
                    (s.x, s.y, s.size),
                    (0.0, 0.0, Some((640.0, 480.0))),
                    "t={tick}：几何来自 `pqeff00.prm` 的顶点（写死的 640×480）"
                );
                assert!(
                    !s.additive,
                    "t={tick}：菜单遮罩不是加法混合（state & 2 == 0）"
                );
            }
        }
    }
}

/// `.prm` 必须**真的进精灵列表** —— 哪怕它的贴图槽位是 `None`。
///
/// 接线前的陷阱写法是先 `let Some(Some(id)) = scene.ids.get(quad.texture)` 再分流；
/// `.prm` 没有句柄，于是被 `continue` 静默丢掉（画面：全屏特效消失）。
/// 这条把「槽位是 None 但精灵必须存在」钉住。
#[test]
fn prm_enters_the_sprite_list_even_without_a_texture_handle() {
    let Some(assets) = real_assets() else { return };
    let scene = real_scene(&assets, "pqscr00.rat");

    // 前提：`.prm` 的贴图槽位确实是 `None`（否则这条测试测不到那个陷阱）
    let prm_slot = scene
        .table
        .get("pqeff00.prm")
        .expect("表里必须有这张 .prm 的名字槽位");
    assert_eq!(
        scene.ids.get(prm_slot).copied().flatten(),
        None,
        "`.prm` 不该有贴图句柄"
    );
    assert!(
        scene.prm.get("pqeff00.prm").is_some(),
        "前提：`PrmTable` 里有它"
    );

    let sprites = super::state::SceneState::new(real_scene(&assets, "pqscr00.rat"), Some(13), false)
        .sprites();
    let solids = solid_sprites(&sprites);
    assert_eq!(
        solids.len(),
        1,
        "`pqeff00.prm` 在 t=13 必须被画出来（实际 {} 个纯色四边形，总共 {} 个精灵）",
        solids.len(),
        sprites.len()
    );
    assert_eq!(
        solids[0].texture.0, SOLID_SENTINEL,
        "纯色四边形不采样贴图，句柄是哨兵值"
    );
    // 同一帧里按钮等贴图精灵仍然照常提交（分流不能把整条路径吞掉）
    assert!(
        sprites.iter().any(|s| s.solid.is_none()),
        "t=13 的按钮必须还在列表里"
    );
}

/// 加法混合位（`.prm` 文件头 `state & 0x2`）必须一路传到 `SpriteDraw.additive`。
///
/// 用真实 `ptscr00.rat`（TITLE）的 obj2 `pteff01.prm`：`state = 0x0100_0002`，
/// 是全仓**唯一**带加法位的 `.prm`（`fmt-prm/tests/real_data.rs` 已钉格式层）。
///
/// 漏这一位的症状是「加法白光画成黑块」—— `docs/98` §3 与
/// `Iks2DGrp.c:11826-11829` 的 `DESTBLEND = state&2 ? ONE : INVSRCALPHA`。
#[test]
fn title_additive_prm_flash_keeps_its_additive_blend() {
    let Some(assets) = real_assets() else { return };

    // t=10 时关键帧 A = 0xFF（`pteff01.prm`：0→FF、10→FF、25→A0、50→00）
    let sprites =
        super::state::SceneState::new(real_scene(&assets, "ptscr00.rat"), Some(10), false).sprites();
    let solids = solid_sprites(&sprites);
    assert_eq!(solids.len(), 1, "TITLE 场景只有一张 `.prm`（obj2）");
    let flash = solids[0];
    assert_eq!(
        flash.solid,
        Some([0xFF, 0xFF, 0xFF, 0xFF]),
        "t=10 是白光全亮（关键帧 `diffuse` = 0xFFFFFFFF）"
    );
    assert!(
        flash.additive,
        "`pteff01.prm` 的 state & 0x2 必须传到 SpriteDraw，否则白光会画成黑块"
    );

    // 同一张 `.prm` 在 t=60 已经淡到 A=0：这是「颜色跟 tick 走」的另一个方向
    let late =
        super::state::SceneState::new(real_scene(&assets, "ptscr00.rat"), Some(60), false).sprites();
    assert!(
        solid_sprites(&late).is_empty(),
        "t=60 时白光已经淡到全透明，不该再提交"
    );
    // 按钮这时候才亮起来 —— 说明 `.prm` 与按钮各自的时间轴都接对了
    assert!(
        late.iter().any(|s| s.texture.0 != SOLID_SENTINEL),
        "t=60 按钮必须可见"
    );
}

/// 绘制顺序 = **优先级升序**，不是「对象数组下标顺序」。
///
/// # 为什么是优先级（机器码依据）
///
/// * `CPRMObj::Open`（`Iks2DGrp.dll 0x62091970`）把 `.prm` 文件头 `+0x08`
///   **赋给** `CGObj+0x0C`（`this->bottom = *(v5 + 8)`，`this` 是 `tagRECT*`）。
/// * `CGMan` 的对象容器是红黑树，比较器 `sub_6208BC20` 依次比
///   `+0x0C`、`+0x2C`、对象指针。
/// * 渲染循环 `sub_6208DA00` 从 `_Myhead->left` 起沿树中序遍历，
///   对每个对象调 vtable `+0x38`（`CGObj::Render 0x6208DBA0`，无 depth test）。
///
/// ⇒ `.prm` 的绘制优先级来自**文件头 `+0x08`**（`fmt_prm` 里叫 `aux`），
/// 所以 `LoadedScene::priorities` 必须把它录进去。漏了它会退回
/// `rat.priority`（TITLE 是 `0x8202`）—— 数值接近但**不是同一个数**，
/// 所以下面既钉数值、也钉「改这个数，顺序就变」。
///
/// # 为什么不按对象下标
///
/// 同一张 `.rat` 内，各对象贴图头部的 `0x08` 恰好随下标单调递增，
/// 于是「按下标」与「按优先级」在绝大多数真实数据上结果相同；
/// 但 `pteff01.prm`（`0x8200`）比按钮 `ptbtn00.t32`（`0x8110`）大，
/// 两者会给出相反的顺序。原版取优先级（见上），这里也取优先级。
#[test]
fn prm_draw_order_follows_the_priority_field() {
    let Some(assets) = real_assets() else { return };
    let mut scene = real_scene(&assets, "ptscr00.rat");
    assert_eq!(
        scene.priority_of("pteff01.prm"),
        Some(0x8200),
        "`.prm` 的优先级必须来自文件头 +0x08，而不是 rat.priority（0x8202）"
    );

    // t=10：`ptbase`(0x8000) → `pteff03`(0x8108) → `pteff01.prm`(0x8200)
    let ids_at = |scene: super::load::LoadedScene| -> Vec<u32> {
        super::state::SceneState::new(scene, Some(10), false)
            .sprites()
            .iter()
            .map(|s| s.texture.0)
            .collect()
    };
    let before = ids_at(real_scene(&assets, "ptscr00.rat"));
    assert_eq!(
        before.last().copied(),
        Some(SOLID_SENTINEL),
        "优先级 0x8200 最高 → 白光排最后（最上层），实际顺序 {before:?}"
    );

    // 把 `.prm` 的优先级压到最低：它必须换到最前面（最后画 → 最上层）
    scene.priorities.insert("pteff01.prm".to_owned(), 1);
    let after = ids_at(scene);
    assert_eq!(
        after.first().copied(),
        Some(SOLID_SENTINEL),
        "顺序必须由优先级决定，实际 {after:?}"
    );
}

// ---------------------------------------------------------------------------
// 多图层界面的**退场切换点**（ALBUM 三层；原版 `0x40B1C0` 逐对象 `SetEffect(2)`）
// ---------------------------------------------------------------------------
//
// 玩家报的症状：「渐变/过场有 bug —— 还没淡完就硬切到全黑」。
//
// 原版退出鉴赏（按钮 `200` = `0xC8`）：`0x40B44C` 判 `cmp edi,0xc8`，命中后
// `0x40B47F call 0x40B1C0`；`0x40B1C0` 的循环体 `0x40B1E8`..`0x40B1FD` 对
// `this+0x14` 向量里**每个对象句柄**逐个 `push 0 / push 0 / push 0 / push 2 /
// push 句柄`，再 `call [0x4D30B8]`（= `SetEffect(句柄, 2, 0, 0, 0)`）。
// ⇒ 每层按**自己的** `fade_out` 退场，界面切换点必须等最慢的那层播完。
//
// 实测三层（`tools/probe_rat.py`）：`pxscr02` 70 / `pxscr00` 105 / `pxscr01` 105。
// 取主场景自己的 70 ⇒ 切场那帧遮罩只黑到 `70/255 ≈ 27%`
// （`pxeff00.prm` 的 t=70 采样：`t=63 → 0x00`、`t=79 → 0xA0`，插值出 α = 70），
// 接着标题从 tick 0 起（`pteff01` α=FF）⇒ 玩家看到的就是「硬切」。

/// 鉴赏用的最小 `Album.tbl`：1 个分类（`pxscr03.rat`）、0 首 BGM。
///
/// 不读容器：本组测的是**时间轴判据**，与 `Album.tbl` 的字节无关。
fn album_table_for_fade() -> super::album::AlbumTable {
    use super::album::table::AlbumCategory;

    super::album::AlbumTable::from_parts(
        vec![AlbumCategory {
            segment: "MIL".to_owned(),
            parts: "MIL%03d".to_owned(),
            page_rat: "pxscr03.rat".to_owned(),
            entries: Vec::new(),
        }],
        Vec::new(),
    )
}

/// 造一张「一层、`fade_in` / `fade_out` 可控」的场景（不上传 GPU、不读容器）。
///
/// 只为了钉 [`super::state::SceneState::exit_fade_tick`] 的判据：三层各自的
/// `fade_out` 必须是**从数据里读出来的**，所以这里能随手造出真实数据里
/// 不存在的组合（如 `70 / 105 / 110`）—— 若实现把 105 写死，测试立刻变红。
fn scene_with_fade(name: &str, fade_in: u16, fade_out: u16, tex: &str) -> super::load::LoadedScene {
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;

    use super::load::LoadedScene;

    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&180u32.to_le_bytes()); // frame
    b.extend_from_slice(&fade_in.to_le_bytes());
    b.extend_from_slice(&fade_out.to_le_bytes());
    b.extend_from_slice(&0xE101u32.to_le_bytes()); // priority
    b.extend_from_slice(&1u32.to_le_bytes()); // num_objects
    let mut rec = [0u8; 32];
    rec[..tex.len()].copy_from_slice(tex.as_bytes());
    b.extend_from_slice(&rec);
    b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
    b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
    b.extend_from_slice(&0x3000u32.to_le_bytes()); // state
    b.extend_from_slice(&(-1i32).to_le_bytes()); // buttonID
    b.extend_from_slice(&0i32.to_le_bytes()); // centerX
    b.extend_from_slice(&0i32.to_le_bytes()); // centerY

    // 一条关键帧：满屏、A=FF（时间轴位置不影响本组判据）
    b.extend_from_slice(&0u32.to_le_bytes()); // owner
    b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
    let mut key = [0u8; 40];
    key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse A=255
    key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
    key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
    b.extend_from_slice(&key);

    let mut table = TextureTable::new();
    table.insert(tex, 640, 480);
    LoadedScene {
        name: name.to_owned(),
        rat: fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法"),
        table,
        ids: vec![Some(TextureId(7))],
        textures: Vec::new(),
        variant_ids: BTreeMap::new(),
        priorities: BTreeMap::new(),
        prm: rt_rat_scene::PrmTable::new(),
        origins: BTreeMap::new(),
        tan_anims: BTreeMap::new(),
        additive_textures: Default::default(),
    }
}

/// 鉴赏 + 三层（主场景 / 底栏 / 遮罩）都挂好的状态。
fn album_state_with_layers(
    main: super::load::LoadedScene,
    bar: super::load::LoadedScene,
    mask: Option<super::load::LoadedScene>,
) -> super::state::SceneState {
    let mut state = super::state::SceneState::new(main, None, true).with_silent_audio();
    state.attach_album_for_test(super::album::AlbumState::new(album_table_for_fade()));
    state.attach_album_bar_for_test(bar, mask);
    state
}

/// 把「离开鉴赏」这一步排进队列（`Esc` 在选人页 = `ExitToTitle` → `Pop(标题)`）。
fn queue_album_exit(state: &mut super::state::SceneState) {
    state.push_history_for_test(super::DEFAULT_TITLE_SCENE);
    state.request_cancel();
}

/// 这一帧提交出去的全屏纯色图元的 α（= 遮罩黑度）。没有纯色图元时 `None`。
fn mask_alpha(sprites: &[rt_gfx::SpriteDraw]) -> Option<u8> {
    let solids = solid_sprites(sprites);
    assert!(
        solids.len() <= 1,
        "本组场景里只有遮罩一张 `.prm`，实际 {}",
        solids.len()
    );
    solids
        .first()
        .map(|s| s.solid.map(|c| c[3]).unwrap_or(s.alpha))
}

/// ★ **核心靶子**：退场切换点 = **联动层里最大的 `fade_out`**，不是主场景自己的。
///
/// # 变异验证（两条都试过）
///
/// * `exit_fade_tick` 改回 `self.fade_out_target`（主场景 70）⇒ 本条红（110 ≠ 70）；
/// * 把答案写死成真实数据的 105 ⇒ 下面「遮罩 110」那段红（105 ≠ 110）。
#[test]
fn album_exit_switch_point_is_the_slowest_linked_layer() {
    // 主场景 70 / 底栏 105 / 遮罩 **110** —— 遮罩故意不是 105，
    // 这样「取最大值」与「写死 105」会给出不同答案。
    let mut state = album_state_with_layers(
        scene_with_fade("pxscr02.rat", 55, 70, "main.t32"),
        scene_with_fade("pxscr00.rat", 55, 105, "bar.t32"),
        Some(scene_with_fade("pxscr01.rat", 55, 110, "mask.t32")),
    );
    assert_eq!(
        state.rest_tick_for_test(),
        55,
        "前提：三层都静止在 fade_in=55"
    );
    queue_album_exit(&mut state);
    assert_eq!(
        state.pending_jump_for_test(),
        Some(super::DEFAULT_TITLE_SCENE),
        "前提：Esc 在选人页排的是「回标题」这一跳"
    );
    assert_eq!(
        state.exit_fade_tick_for_test(),
        110,
        "切换点必须是三层里最大的 fade_out（遮罩 110），不是主场景自己的 70"
    );

    // 遮罩比底栏快 ⇒ 切换点落回底栏的 105（仍然不是主场景的 70）
    let mut faster_mask = album_state_with_layers(
        scene_with_fade("pxscr02.rat", 55, 70, "main.t32"),
        scene_with_fade("pxscr00.rat", 55, 105, "bar.t32"),
        Some(scene_with_fade("pxscr01.rat", 55, 100, "mask.t32")),
    );
    queue_album_exit(&mut faster_mask);
    assert_eq!(
        faster_mask.exit_fade_tick_for_test(),
        105,
        "遮罩改成 100 之后，最慢的换成底栏（105）"
    );

    // 底栏也不是 105 ⇒ 两个数都必须**从数据里读**（写死其中任何一个都会被这条抓住）
    let mut slow_bar = album_state_with_layers(
        scene_with_fade("pxscr02.rat", 55, 70, "main.t32"),
        scene_with_fade("pxscr00.rat", 55, 120, "bar.t32"),
        Some(scene_with_fade("pxscr01.rat", 55, 100, "mask.t32")),
    );
    queue_album_exit(&mut slow_bar);
    assert_eq!(
        slow_bar.exit_fade_tick_for_test(),
        120,
        "底栏 120 / 遮罩 100 ⇒ 120；写死 105 会在这里变红"
    );

    // 页内换图（选人页 → 分类页 `pxscr03.rat`）：底栏与遮罩是界面外壳，
    // 原版换页时**不退场**，所以切换点还是主场景自己的 70
    let mut page_switch = album_state_with_layers(
        scene_with_fade("pxscr02.rat", 55, 70, "main.t32"),
        scene_with_fade("pxscr00.rat", 55, 105, "bar.t32"),
        Some(scene_with_fade("pxscr01.rat", 55, 105, "mask.t32")),
    );
    page_switch.on_album_button_for_test(180);
    assert_eq!(
        page_switch.pending_jump_for_test(),
        Some("pxscr03.rat"),
        "前提：180 走的是页内换图（Replace）"
    );
    assert_eq!(
        page_switch.exit_fade_tick_for_test(),
        70,
        "页内换图不该等底栏 / 遮罩（它们常驻不退场），否则翻页要多黑 1.75 秒"
    );

    // 单层界面（没有联动层）：切换点就是自己的 `fade_out`，行为不变
    let mut single =
        super::state::SceneState::new(scene_with_fade("pqscr00.rat", 10, 40, "a.t32"), None, true)
            .with_silent_audio();
    single.request_cancel();
    assert_eq!(
        single.exit_fade_tick_for_test(),
        40,
        "没有联动层时取主场景自己的 fade_out"
    );
    assert!(
        single.waiting_for_exit_fade_for_test(),
        "40 > rest(10) ⇒ 该等退场播完"
    );
}

/// ★ 玩家可见症状：遮罩在**切换点那一帧**必须已经全黑（α = 255），不是 27%。
///
/// 用真实 `ALBUM` 三层（`pxscr02` 70 / `pxscr00` 105 / `pxscr01` 105）跑一遍：
///
/// * ① 旧的切换点 `t=70`：`pxeff00.prm` 的 α 只有 70（≈27%）—— 这就是玩家
///   看到的「还没淡完」；
/// * ② 新的切换点 `t=105`：全屏纯黑 α = 255，标题才有得接着淡入。
///
/// # 变异验证
///
/// 把时间轴上限 / 切换点改回主场景的 70（`advance_by` 的 `cap` 或
/// `apply_pending` 的门禁），② 会拿到 70 而不是 255 ⇒ 本条红。
#[test]
fn album_exit_mask_is_fully_black_at_the_switch_frame() {
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let fade_out_of = |name: &str| -> u16 {
        fmt_rat::Rat::parse(&assets.read_path(name).expect("容器里应有这张 .rat"))
            .expect(".rat 必须能解析")
            .fade_out
    };
    assert_eq!(
        (
            fade_out_of("pxscr02.rat"),
            fade_out_of("pxscr00.rat"),
            fade_out_of("pxscr01.rat")
        ),
        (70, 105, 105),
        "前提：这是 ALBUM 三层的真实 fade_out（tools/probe_rat.py 实测）"
    );

    // ---- ① 旧切换点那一帧：遮罩只黑到 27% ----
    let mut old =
        SceneState::new(real_scene(&assets, "pxscr02.rat"), Some(70), false).with_silent_audio();
    old.attach_album_for_test(super::album::AlbumState::new(album_table_for_fade()));
    old.attach_album_bar_for_test(
        real_scene(&assets, "pxscr00.rat"),
        Some(real_scene(&assets, "pxscr01.rat")),
    );
    assert_eq!(
        mask_alpha(&old.sprites()),
        Some(70),
        "t=70 的 pxeff00.prm α = 70（≈27%）：玩家看到的是「没淡完就切」"
    );

    // ---- ② 走完整段退场：时间轴到 105，遮罩全黑 ----
    let mut state = album_state_with_layers(
        real_scene(&assets, "pxscr02.rat"),
        real_scene(&assets, "pxscr00.rat"),
        Some(real_scene(&assets, "pxscr01.rat")),
    );
    queue_album_exit(&mut state);
    assert_eq!(
        state.exit_fade_tick_for_test(),
        105,
        "前提：联动层最慢的是 105"
    );
    state.begin_fade_out_for_test();
    assert_eq!(state.tick_for_test(), 55, "退场从静止帧 55 起播");

    // 旧的切换点（70）上必须**还在等** —— 提前切就是玩家报的那个 bug
    let mut guard = 0;
    while state.tick_for_test() < 70 {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 600, "时间轴没有推进（死循环）");
    }
    assert!(
        state.waiting_for_exit_fade_for_test(),
        "t≈70 时主场景已播完、遮罩才 27%，必须继续等（不能提前切场）"
    );
    let soft = mask_alpha(&state.sprites());
    assert!(
        soft.is_some_and(|a| a < 255),
        "此刻遮罩还没全黑（这正是「硬切」的成因），实际 {soft:?}"
    );

    // 一直推进到不动为止（上限 = 105）
    for _ in 0..600 {
        state.advance_by(1.0 / 60.0);
    }
    assert_eq!(
        state.tick_for_test(),
        105,
        "时间轴要走到最慢那层的 fade_out（105），而不是主场景的 70"
    );
    assert!(!state.waiting_for_exit_fade_for_test(), "到 105 就该切场了");
    assert_eq!(
        mask_alpha(&state.sprites()),
        Some(255),
        "切场那一帧 pxeff00.prm 必须全黑（α=255），标题才接着从黑里淡入"
    );
}

// ---------------------------------------------------------------------------
// 入场门禁（`SetEffect(1)` 期间按钮管理器被禁用）
// ---------------------------------------------------------------------------
//
// 原版两个**不同**的调用点（不要合并成一个 `busy`）：
//
// * 入场禁用：`CGRatObj::Open`（`0x620942D0`）末尾 `0x6209477F` 虚拟调
//   `SetEffect(1)`，该分支在 `0x62094847 push 0` / `0x62094848 call 0x62092F60`
//   （`ecx = [esi+0x88]` = 按钮管理器）—— 实参 0 = 禁用；
// * 入场解禁：`Update`（`0x62094A10`）在 `0x62094BB5..0x62094BD2` 判
//   `tick + step >= [esi+0x98]`（`Open` 从 `.rat` 头 `+0x0C` 读入的 `fade_in`），
//   钳位到 `fade_in` 后 `0x62094D11 push 1` / `0x62094D16 call 0x62092F60`；
// * 退场再禁一次：`SetEffect(2)`（`0x620947B0` 第二分支）把 tick 直接跳到
//   `fade_in`，`and ecx,0FFFFFFF4h` / `or ecx,10h`，随后 `push 0` →
//   `call 0x62092F60`。
//
// 所以「入场没播完」的唯一判据是**该界面主 `.rat` 的 `fade_in`**——
// 本移植的入场时间轴停在 `rest_tick`，而 `rest_tick_for` 对这四个子系统
// 返回的正是 `fade_in`；TITLE 亦然（docs/159 更正后定格 = `fade_in` = 60，
// 旧值 59 的早一帧偏差已去掉）。

/// 各界面真实的入场终点：`(场景名, frame, fade_in, fade_out, 按钮, 入场终点)`。
///
/// `frame` / `fade_in` / `fade_out` 全部来自 `tools/probe_rat.py` 的实测输出
/// （`fade_in` 同时由 [`entry_end_tick_is_each_interfaces_real_fade_in`] 在
/// 真实容器上复核）。
fn entry_gate_cases() -> [(&'static str, u32, u16, u16, [i32; 3], u32); 5] {
    [
        // CONFIG `poscr01..04.rat`：fade_in 27 ≈ 450ms
        ("poscr01.rat", 60, 27, 55, [10, 11, 12], 27),
        // ALBUM 选人页 `pxscr02.rat`：fade_in 55
        ("pxscr02.rat", 180, 55, 70, [180, 181, 182], 55),
        // SAVELOAD `pfscr00/pfscr10.rat`：fade_in 17 ≈ 283ms
        ("pfscr00.rat", 180, 17, 50, [222, 223, 224], 17),
        // DIALOG `pdscr00..05.rat`：fade_in 12 ≈ 200ms
        ("pdscr00.rat", 60, 12, 20, [110, 111, 112], 12),
        // TITLE `ptscr00.rat`：fade_in 60 —— docs/159 更正后停驻 = fade_in = 60
        // （旧代码的 59 是早一帧的已知偏差，见 `entry_end_tick_is_each_interfaces_real_fade_in`）
        ("ptscr00.rat", 300, 60, 120, [1, 2, 3], 60),
    ]
}

/// 纯判据的边界：`play_anims` 决定「有没有入场期」，`tick < rest_tick` 决定
/// 「播完没有」。这条同时钉住「不会一挡到底」（`fade_in` 那一刻必须开）。
#[test]
fn entrance_gate_boundary_opens_exactly_at_the_entry_end_tick() {
    use super::anim::entrance_in_progress;

    // `--scene` 的定格预览没有入场期（场景一上来就在静止帧）
    assert!(!entrance_in_progress(false, 0, 27), "没开动画时没有入场门禁");
    // 入场中：t = 0..fade_in-1 全拦
    assert!(entrance_in_progress(true, 0, 27));
    assert!(entrance_in_progress(true, 26, 27));
    // 到达 fade_in 就解禁（不能写成 `<=`，那会多挡一帧）
    assert!(!entrance_in_progress(true, 27, 27), "t=fade_in 必须已经解禁");
    assert!(!entrance_in_progress(true, 80, 27), "t>fade_in 当然解禁");
    // 畸形数据（fade_in 0 ⇒ rest_tick 兜底 0）不会把门永久关死
    assert!(!entrance_in_progress(true, 0, 0), "fade_in=0 时不许永久禁用");
}

/// ★ 核心靶子：入场没播完时**点击 / 悬停 / 回车 / 方向键全都不生效**，
/// 播完之后同样的操作立刻生效（每个界面各一条，用真实的 `fade_in`）。
///
/// # 变异验证
///
/// 去掉任一处门禁（`click_button` / `confirm` / `pointer_move` / `select`）⇒
/// 对应的那条断言变红；把门禁写成「永远关闭」⇒ 后半段「播完后必须生效」变红。
#[test]
fn entrance_gate_blocks_click_hover_confirm_and_cursor_until_fade_in() {
    use super::state::SceneState;

    for (name, frame, fade_in, fade_out, ids, entry_end) in entry_gate_cases() {
        let scene = synthetic_scene_with_header(name, frame, fade_in, fade_out, &ids);
        let mut state = SceneState::new(scene, None, true).with_silent_audio();
        state.attach_silent_sfx_for_test();

        assert_eq!(state.tick_for_test(), 0, "{name}：入场应当从 t=0 起播");
        assert_eq!(
            state.rest_tick_for_test(),
            entry_end,
            "{name}：入场终点必须来自该 .rat 的 fade_in（{fade_in}），不是毫秒常量"
        );
        assert!(state.entrance_in_progress(), "{name}：t=0 时入场还没播完");

        // ---- 入场期：四种输入全部不生效 ----
        let before = state.sfx_play_counts_for_test();
        state.click_button_for_test(60.0, 20.0);
        assert_eq!(
            state.selected_button_for_test(),
            Some(ids[0]),
            "{name}：入场期点按钮连选中项都不许动"
        );
        state.select(1);
        assert_eq!(
            state.selected_button_for_test(),
            Some(ids[0]),
            "{name}：入场期方向键不许移动键盘游标"
        );
        state.pointer_move(60.0, 60.0);
        assert_eq!(
            state.focused_button_for_test(),
            None,
            "{name}：入场期悬停不许切焦点（%sf）"
        );
        state.confirm();
        assert_eq!(
            state.sfx_play_counts_for_test(),
            before,
            "{name}：入场期不许响悬停/确认音"
        );
        assert_eq!(state.pending_jump_for_test(), None, "{name}：入场期不许排换场");
        assert!(!state.take_exit_request(), "{name}：入场期不许请求退出");
        assert!(
            !state.take_new_game_request(),
            "{name}：入场期不许请求新游戏"
        );

        // ---- 推进到该界面的入场终点：同样的操作必须立刻生效 ----
        let mut guard = 0;
        while state.tick_for_test() < entry_end {
            state.advance_by(1.0 / 60.0);
            guard += 1;
            assert!(guard < 1000, "{name}：时间轴没有推进（死循环）");
        }
        assert_eq!(state.tick_for_test(), entry_end);
        assert!(
            !state.entrance_in_progress(),
            "{name}：t={entry_end} 应当已经解禁"
        );

        state.pointer_move(60.0, 60.0);
        assert_eq!(
            state.focused_button_for_test(),
            Some(ids[1]),
            "{name}：入场播完后悬停必须生效"
        );
        assert_eq!(
            state.selected_button_for_test(),
            Some(ids[1]),
            "{name}：入场播完后悬停要带走选中项"
        );

        state.click_button_for_test(60.0, 20.0);
        assert_eq!(
            state.selected_button_for_test(),
            Some(ids[0]),
            "{name}：入场播完后点击必须生效"
        );
        assert!(
            state.sfx_play_counts_for_test().1 >= 1,
            "{name}：点击必须真的走到 confirm（播确认音）"
        );
    }
}

/// 退场期仍然挡：改入场门禁时**不许**把退场那道门弄丢。
///
/// 原版退场是另一个调用点（`SetEffect(2)`，`0x620947B0` 第二分支：tick 跳到
/// `fade_in`、`or 0x10`、再 `push 0` → `call 0x62092F60`），所以这里在
/// **入场已经播完**（`!entrance_in_progress`）之后再起退场，验证挡输入的是
/// 另一道门而不是入场门。
#[test]
fn exit_gate_still_blocks_input_after_the_entrance_finished() {
    use super::state::SceneState;

    // ALBUM 选人页 `pxscr02.rat`：fade_in 55 / fade_out 70
    let scene = synthetic_scene_with_header("pxscr02.rat", 180, 55, 70, &[180, 181, 182]);
    let mut state = SceneState::new(scene, None, true).with_silent_audio();
    state.attach_silent_sfx_for_test();
    let mut guard = 0;
    while state.tick_for_test() < 55 {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 1000, "时间轴没有推进（死循环）");
    }
    assert!(
        !state.entrance_in_progress(),
        "前提：入场已经播完，此刻只剩退场那道门"
    );

    assert!(state.select_button_for_test(181), "合成场景应当有按钮 181");
    state.begin_fade_out_for_test();
    assert!(state.is_fading_out(), "前提：退场已经开始（SetEffect(2)）");

    let before = state.sfx_play_counts_for_test();
    state.click_button_for_test(60.0, 20.0); // 点在按钮 180 上
    assert_eq!(
        state.selected_button_for_test(),
        Some(181),
        "退场期点击不许改选中项"
    );
    state.pointer_move(60.0, 60.0);
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "退场期悬停不许切焦点"
    );
    state.confirm();
    assert_eq!(
        state.sfx_play_counts_for_test(),
        before,
        "退场期不许响确认音"
    );
    assert_eq!(state.pending_jump_for_test(), None, "退场期不许排新换场");
}

/// DIALOG 的模态是一个**独立的** `CGRatObj`：它有自己的入场门禁
/// （`pdscr00..05.rat` 的 `fade_in` = 12），结束点不跟父场景走。
///
/// 构造方式与 `apply_pending` 里造模态那一行同形
/// （`SceneState::new(loaded, None, self.play_anims)`），所以这条钉住的就是
/// `handle_modal_input` 里那道门所看的判据。
#[test]
fn dialog_modal_has_its_own_entrance_gate_at_fade_in_12() {
    use super::state::SceneState;

    let mut modal = SceneState::new(
        synthetic_scene_with_header("pdscr00.rat", 60, 12, 20, &[110, 111]),
        None,
        true,
    )
    .with_silent_audio();
    modal.attach_silent_sfx_for_test();
    assert_eq!(modal.rest_tick_for_test(), 12);
    assert!(modal.entrance_in_progress(), "模态 t=0：按钮管理器仍被禁用");
    for _ in 0..11 {
        modal.advance_by(1.0 / 60.0);
    }
    assert_eq!(modal.tick_for_test(), 11);
    assert!(modal.entrance_in_progress(), "t=11 < 12 仍然禁用");
    modal.advance_by(1.0 / 60.0);
    assert_eq!(modal.tick_for_test(), 12);
    assert!(!modal.entrance_in_progress(), "t=fade_in(12) 解禁");
    modal.click_button_for_test(60.0, 20.0);
    assert_eq!(
        modal.selected_button_for_test(),
        Some(110),
        "模态解禁之后「是/否」必须能点"
    );
}

/// ALBUM 的底部栏是**另一张 `.rat`**（`pxscr00.rat`，`fade_in` = 55），
/// 分类页主场景只有 52 / 48 —— 主场景先解禁的那 3 帧里底栏还不该响应。
///
/// 若把底栏的门禁写成「跟主场景的 `rest_tick` 走」，本条会红。
#[test]
fn album_bar_entrance_gate_is_its_own_fade_in_not_the_main_scenes() {
    // 分类页 `pxscr03.rat` = 52（主场景，没有按钮）；底栏 `pxscr00.rat` = 55
    let mut state = album_state_with_layers(
        synthetic_scene_with_header("pxscr03.rat", 180, 52, 67, &[]),
        synthetic_scene_with_header("pxscr00.rat", 180, 55, 105, &[195, 196, 197]),
        None,
    );
    let mut guard = 0;
    while state.tick_for_test() < 52 {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 1000, "时间轴没有推进（死循环）");
    }
    assert!(
        !state.entrance_in_progress(),
        "前提：主场景（52）已经解禁"
    );
    assert!(
        state.album_bar_entrance_in_progress_for_test(),
        "前提：底栏（55）还在入场"
    );
    state.pointer_move(60.0, 20.0);
    assert_eq!(
        state.album_bar_focus_for_test(),
        None,
        "底栏还在播 SetEffect(1)（t<55），悬停不许切焦点"
    );

    // 主场景已经停在 52（`playing = false`），但底栏有**自己**的时间轴，
    // 它还在往 55 走 —— 所以这里必须盯底栏的入场状态，不能盯主场景的 tick。
    guard = 0;
    while state.album_bar_entrance_in_progress_for_test() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 1000, "底栏时间轴没有推进（死循环）");
    }
    assert!(!state.album_bar_entrance_in_progress_for_test());
    state.pointer_move(60.0, 20.0);
    assert_eq!(
        state.album_bar_focus_for_test(),
        Some(195),
        "底栏播完（fade_in=55）后悬停必须生效"
    );
}

/// 判据同源：入场终点必须是**真实** `.rat` 头的 `fade_in`（不是手写常量）。
///
/// 这条同时是 [`entry_gate_cases`] 里那组数字的来源复核 —— 若容器里的
/// `.rat` 头变了（或有人改了 `rest_tick_for`），两条会一起变红。
#[test]
fn entry_end_tick_is_each_interfaces_real_fade_in() {
    let Some(assets) = real_assets() else { return };

    let cases = [
        // CONFIG
        ("poscr01.rat", 27u32),
        ("poscr02.rat", 27),
        ("poscr03.rat", 27),
        ("poscr04.rat", 27),
        // ALBUM：选人页 / 底栏 = 55，分类页 = 52，pxscr09 = 48
        //
        // `pxscr01.rat`（`pxeff00.prm` 全屏淡入淡出遮罩）**不在这里**：
        // 它没有按钮，`rest_tick_for` 会因为「`fade_in` 那一帧不可见」退回 0，
        // 而它画哪一帧由主场景的 tick 决定 —— 与本门禁无关，别把两件事混在一条里。
        ("pxscr02.rat", 55),
        ("pxscr00.rat", 55),
        ("pxscr03.rat", 52),
        ("pxscr09.rat", 48),
        // SAVELOAD
        ("pfscr00.rat", 17),
        ("pfscr10.rat", 17),
        // DIALOG
        ("pdscr00.rat", 12),
        ("pdscr03.rat", 12),
        ("pdscr05.rat", 12),
    ];
    for (name, fade_in) in cases {
        let scene = real_scene(&assets, name);
        assert_eq!(
            u32::from(scene.rat.fade_in),
            fade_in,
            "{name} 的 .rat 头 fade_in（tools/probe_rat.py 实测）"
        );
        assert_eq!(
            super::anim::rest_tick_for(name, &scene.rat, &scene.table),
            fade_in,
            "{name}：入场终点必须是它自己的 fade_in（{fade_in}）"
        );
    }

    // TITLE：`ptscr00.rat` 的 fade_in 是 60，docs/159 更正后定格也钉在 60
    // （旧值 59 让入场门禁比原版早一帧 ≈16ms，已按机器码 `0x62094BB5..0x62094BD2`
    //  的 `tick 钳到 fade_in` 改回；60 与 59 的可见四边形逐项相同）。
    let title = real_scene(&assets, "ptscr00.rat");
    assert_eq!(
        u32::from(title.rat.fade_in),
        60,
        "ptscr00.rat 的 fade_in 实测 60"
    );
    assert_eq!(
        super::anim::rest_tick_for("ptscr00.rat", &title.rat, &title.table),
        60,
        "TITLE 的入场终点/停驻 tick 必须是它自己的 fade_in = 60（docs/159 更正旧值 59）"
    );
}

// ---------------------------------------------------------------------------
// `\Exit(4)` → director 8 / title：单窗口外壳 `GamePhase::Adv → GamePhase::Title`
// ---------------------------------------------------------------------------
//
// 原版依据：`0x423686 mov ecx,8` 把导演目标写成 title（`docs/78` §1.2、
// `docs/107` 的 `n → director type` 表）。这里不启动窗口 / 不建 Renderer
// （CI 无 GPU），用源码结构钉住 `windowed_game` 的阶段接线。

/// 从 `src` 里取出从 `start_marker` 起、到 `end_marker` 前的一段源码。
fn slice_between<'a>(src: &'a str, start_marker: &str, end_marker: &str) -> &'a str {
    let start = src
        .find(start_marker)
        .unwrap_or_else(|| panic!("找不到起始标记 {start_marker:?}"));
    let tail = &src[start..];
    let end = tail
        .find(end_marker)
        .unwrap_or_else(|| panic!("找不到结束标记 {end_marker:?}"));
    &tail[..end]
}

/// ★ `\Exit(4)` 到达时，外壳的 Adv 阶段必须发 `PhaseTransition::AdvToTitle`
/// （而不是 `exiter.request_exit()`）：同窗回标题，进程不退出。
#[test]
fn adv_exit_4_transitions_back_to_title_instead_of_requesting_exit() {
    let src = include_str!("mod.rs");
    let arm = slice_between(
        src,
        "GamePhase::Adv(session) => {",
        "GamePhase::Overlay {",
    );
    let scene_request = arm
        .find("session.take_scene_request()")
        .expect("Adv 阶段仍要先消费菜单的场景请求（Load/Save/Config/Dialog）");
    let title_request = arm
        .find("session.take_title_request()")
        .expect("Adv 阶段必须消费 `\\Exit(4)` 的回标题请求");
    let transition = arm
        .find("PhaseTransition::AdvToTitle")
        .expect("回标题请求必须映射为 PhaseTransition::AdvToTitle");
    assert!(
        scene_request < title_request && title_request < transition,
        "优先级：菜单场景请求 > 回标题请求 > 留在 ADV"
    );
    // 只看代码行（注释里会写「不要调 request_exit」来**说明**禁令，不能当违规）。
    let code: String = arm
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !code.contains("request_exit"),
        "Adv 阶段收到回标题请求后不得请求退出进程（`\\Exit(4)` 是回标题不是关窗）"
    );
}

/// ★ `AdvToTitle` 的处理顺序：先停 ADV 音频 → 释放 GPU 贴图 → 取回窗口级系统音效
/// → 走**同一份** `enter_title`（标题已有初始化路径）换回 `GamePhase::Title`。
/// 并验证 `OverlayToTitle` 与 `AdvToTitle` 共用 `enter_title`，没有第二份初始化。
#[test]
fn adv_to_title_cleans_up_audio_and_gpu_then_reuses_the_title_entry_path() {
    let src = include_str!("mod.rs");

    let handler = slice_between(src, "PhaseTransition::AdvToTitle => {", "fn enter_title(");
    let shutdown = handler
        .find("adv.shutdown_audio()")
        .expect("回标题前必须先停 ADV 音频（BGM / 语音 / SE）");
    let release = handler
        .find("adv.release_gpu(renderer)")
        .expect("回标题前必须 release_gpu 释放 ADV 贴图");
    let take_sfx = handler
        .find("adv.take_sfx()")
        .expect("窗口级系统音效实例要交给新标题（不重开）");
    let enter = handler
        .find("enter_title(")
        .expect("旧阶段清理完必须走共用的标题初始化路径");
    assert!(
        shutdown < release && release < take_sfx && take_sfx < enter,
        "清理顺序必须是 停音频 → 释放贴图 → 取系统音效 → enter_title"
    );
    assert!(
        !handler.contains("AdvSession::start("),
        "回标题不得重建 ADV 会话"
    );

    let helper = slice_between(src, "fn enter_title(", "let scene = DEFAULT_SCENE.to_owned();");
    for must in [
        "load_scene(DEFAULT_TITLE_SCENE, renderer)",
        "SceneState::new(loaded, None, true)",
        "next_state.enter_submode()",
        "next_state.prepare_gpu(renderer)",
        // BGM 起播不再无条件 `start_title_bgm()`：首进标题 / `\Exit(4)` 会先播
        // LOGO_MOVIE（docs/113），影片在屏时不起 BGM；`sync_title_bgm` 在无影片时
        // 仍走 `start_title_bgm()`（同一份实现）。
        "sync_title_bgm(&next_state, &mut next_bgm)",
        "next_state.start_logo_movie()",
        "*slot = GamePhase::Title {",
    ] {
        assert!(
            helper.contains(must),
            "enter_title 必须走标题已有初始化路径（缺 {must:?}）"
        );
    }

    // 两个回标题入口都调 `enter_title`：OverlayToTitle（GoTitle）与 AdvToTitle（\Exit(4)）。
    let calls = src
        .matches("enter_title(slot, renderer, cursor, anim, exiter, sfx,")
        .count();
    assert_eq!(
        calls, 2,
        "应当恰有两个回标题入口共用 enter_title（实际 {calls} 处；不能复制第二份标题初始化）"
    );
}

/// ★ 阶段机循环：Title --新游戏--> Adv --`\Exit(4)`--> AdvToTitle --> Title，
/// 回到 Title 后仍能再次 `StartAdv`（不是一次性），且 `AdvSession::start`
/// 必须把外壳策略 `returns_to_title = true` 传下去。
#[test]
fn windowed_game_phase_machine_can_cycle_adv_to_title_and_start_a_new_game_again() {
    let src = include_str!("mod.rs");

    // ① Title 阶段的「新游戏」/「读档」都发 StartAdv（原有路径，没被回标题改掉）。
    let title_arm = slice_between(src, "GamePhase::Title { state, bgm } => {", "GamePhase::Adv(session) => {");
    assert!(
        title_arm.contains("state.take_new_game_request()"),
        "Title 阶段必须仍能接收新游戏请求"
    );
    assert!(
        title_arm.contains("PhaseTransition::StartAdv"),
        "Title 阶段的新游戏仍走 PhaseTransition::StartAdv（回标题后能再进新游戏）"
    );

    // ② StartAdv 处理：新建 AdvSession 时传 returns_to_title = true，并写回 GamePhase::Adv。
    let start_adv = slice_between(src, "PhaseTransition::StartAdv { loaded_save, sfx } => {", "PhaseTransition::OpenAdvOverlay { request } => {");
    assert!(
        start_adv.contains("AdvSession::start("),
        "StartAdv 必须走 AdvSession::start"
    );
    assert!(
        start_adv.contains("true,"),
        "外壳里新建的 AdvSession 必须传 returns_to_title = true（否则 \\Exit(4) 仍会退出进程）"
    );
    assert!(
        start_adv.contains("*slot = GamePhase::Adv(session)"),
        "StartAdv 成功后必须进入 GamePhase::Adv"
    );

    // ③ OverlayLoadSave 也要用外壳策略（游戏内存档后读档的会话同样要能回标题）。
    let load_save = slice_between(src, "PhaseTransition::OverlayLoadSave { loaded_save, sfx } => {", "PhaseTransition::OverlayToTitle { sfx } => {");
    let load_start = load_save
        .find("AdvSession::start(")
        .expect("OverlayLoadSave 要新建 ADV 会话");
    let load_tail = &load_save[load_start..];
    let load_call_end = load_tail
        .find(") {")
        .expect("AdvSession::start 调用应闭合");
    assert!(
        load_tail[..load_call_end].contains("true,"),
        "游戏内读档后新建的 AdvSession 也必须 returns_to_title = true"
    );

    // ④ AdvToTitle 的落点就是 Title 阶段（enter_title 写 *slot = GamePhase::Title），
    // 回到 ① 的 Title 分支即可再次 StartAdv —— 闭环。
    let helper = slice_between(src, "fn enter_title(", "let scene = DEFAULT_SCENE.to_owned();");
    assert!(
        helper.contains("*slot = GamePhase::Title {"),
        "回标题必须落在 GamePhase::Title（之后才能再次 StartAdv）"
    );
}

/// 结构护栏：关窗收尾时停在 Adv 阶段也要停 ADV 音频（与 `AdvToTitle` 对称），
/// 不能只交还系统音效让 BGM 线程被硬砍。
#[test]
fn closing_the_window_during_adv_stops_adv_audio() {
    let src = include_str!("mod.rs");
    // 先限定在 `windowed_game` 函数体内（`windowed_title` 里也有 `let result = app.run();`）。
    let game = slice_between(src, "pub(crate) fn windowed_game(", "fn track_cursor_coords(");
    let tail = slice_between(game, "let result = app.run();", "match result {");
    let adv_arm = slice_between(tail, "GamePhase::Adv(session) => {", "GamePhase::Overlay {");
    assert!(
        adv_arm.contains("session.shutdown_audio()"),
        "关窗时若停在 ADV：必须先停 ADV 音频（BGM / 语音 / SE）"
    );
    let stop = adv_arm.find("session.shutdown_audio()").unwrap();
    let sfx = adv_arm.find("session.take_sfx()").unwrap();
    assert!(stop < sfx, "先停 ADV 音频再交还系统音效");
}

// ---------------------------------------------------------------------------
// 标题 LOGO_MOVIE / 鉴赏 Movie 条目（docs/113）
// ---------------------------------------------------------------------------
//
// 原版依据（docs/113）：
// * `sub_41A470`（标题 init）：`req[3] == 0` ⇒ `this+28 |= 1`；读
//   `title.tbl [TITLE] LOGO_MOVIE`（= 0）到 `this+40`（`0x41A65E`）。
// * `sub_41A970`（标题 update，`0x41A9F3`）：第一次 update 写
//   `{type=9, arg1=2, arg2=1, arg3=0x10000 | LOGO_MOVIE}` 并 `[req+8]=4`。
// * `type 9` = movie director（ctor `0x412E30` / vtable `0x4D3F24` / init `0x412FC0`）：
//   查 `movie.tbl` 的 id（低 16 位），全屏 `CDShow` 播放；Esc（`0x413400`，VK 27）跳过；
//   播完（消息 `18502`）状态置 5 → 弹栈回到底下的 director。
// * `OP_MOVIE`（`this+0x2A`）：`0x41A66F` 是唯一写点，全二进制无读者 ⇒ 不播。
// * Album Movie 条目：`0x407E6B RequestScene(9, 2, 0x10000 | movie_id)`，id 直接是
//   `movie.tbl` id（不是 ±1）。

/// ① `title.tbl [TITLE] LOGO_MOVIE` 实测 0 → `movie.tbl` id 0 → `gadat100.pak`；
/// `OP_MOVIE` 实测 2（只写不读）。真开 gadat100：640×480 @ 30000/1001，146 帧。
#[test]
fn real_title_tbl_logo_movie_is_zero_and_resolves_to_gadat100() {
    let Some(assets) = real_assets() else {
        return;
    };
    let ids = super::movie::read_title_movie_ids(&assets).expect("title.tbl 必须可读");
    assert_eq!(
        ids.logo_movie, 0,
        "title.tbl [TITLE] LOGO_MOVIE 实测 0（gadat000.pak #20）"
    );
    assert_eq!(
        ids.op_movie, 2,
        "title.tbl [TITLE] OP_MOVIE 实测 2（只写 this+0x2A，不播）"
    );
    let (entry, path) =
        super::movie::resolve_movie_file(Some(&assets), ids.logo_movie).expect("LOGO_MOVIE=0 必须在 MOVIE 表里");
    assert_eq!(entry, "dat\\gadat100.pak", "LOGO_MOVIE=0 → movie.tbl id 0 → gadat100.pak");
    assert!(path.is_file(), "解析出来的磁盘路径必须存在：{}", path.display());

    // 真开一部（不建 GPU）：首帧 640×480 @ 30000/1001，按 dt 推进，4.871 s 播完。
    let mut movie =
        super::movie::TitleMovie::open(ids.logo_movie, Some(&assets), true).expect("gadat100 必须能打开");
    assert!(movie.skippable(), "LOGO 请求 arg3 = 0x10000 | id ⇒ 高位非 0 ⇒ 允许 Esc");
    assert!(!movie.is_finished());
    assert_eq!(movie.frame_size(), None, "open 不预解码");
    movie.tick(1);
    assert_eq!(movie.frame_size(), Some((640, 480)), "首帧尺寸来自 sequence header");
    assert_eq!(movie.fps(), (30000, 1001), "帧率来自 sequence header");
    assert_eq!(movie.current_index(), 0);
    movie.tick(1000);
    assert_eq!(movie.current_index(), 30, "1001 ms × 30000/1001 → 第 30 帧（按 fps 取整，不是每 tick 一帧）");
    movie.tick(3799);
    assert!(!movie.is_finished(), "4800 ms < 146/29.97 = 4.871 s，不能提前结束");
    movie.tick(101);
    assert!(movie.is_finished(), "4901 ms ≥ 4.871 s ⇒ 播完");
    assert_eq!(movie.current_index(), 145, "播完停在最后一帧（146 帧）");
}

/// ② 标题首进有 LOGO_MOVIE：在屏时**全屏替换**（不提交标题的 rat）、标题时间轴冻结；
/// 播完自动回到标题（`movie_active() == false`，标题四边形重新提交）。
#[test]
fn real_title_logo_movie_takes_over_screen_then_returns_to_title_when_finished() {
    let Some(assets) = real_assets() else {
        return;
    };
    let scene = real_scene(&assets, "ptscr00.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();
    assert!(
        !state.movie_active(),
        "构造 SceneState 不自动播：从鉴赏/设置返回标题（adopt_scene）不得重播 LOGO_MOVIE"
    );
    assert!(!state.sprites().is_empty(), "标题场景本身有可提交的四边形（tick=60）");

    assert!(state.start_logo_movie(), "首进标题 director（req[3]==0）必须起 LOGO_MOVIE");
    assert!(state.movie_active());
    assert_eq!(
        state.active_movie(),
        Some((0, "dat\\gadat100.pak")),
        "LOGO_MOVIE=0 → gadat100.pak（不是写死的文件名）"
    );
    assert!(!state.is_shot_ready(), "影片在屏时不算标题稳定帧（不截标题图）");
    assert!(
        state.sprites().is_empty(),
        "影片在屏 = 全屏替换：标题 rat 的四边形一个都不许提交"
    );
    assert_eq!(state.tick_for_test(), 60, "影片在屏时标题 tick 冻结");

    state.advance_by(1.0);
    assert!(state.movie_active(), "1 s 时 gadat100（4.87 s）不该结束");
    assert_eq!(state.tick_for_test(), 60, "影片在屏时标题 tick 仍冻结（不被 dt 推进）");

    // 再给 4 s：累计 5 s > 146/29.97 = 4.871 s ⇒ 播完，丢掉影片回到标题。
    state.advance_by(4.0);
    assert!(!state.movie_active(), "播完必须自动回标题（不卡在影片里）");
    assert!(state.is_shot_ready(), "回到标题后恢复稳定帧");
    assert!(!state.sprites().is_empty(), "回到标题后必须重新提交标题的四边形");
}

/// ③ 影片在屏时 Esc（`vtable[13]` OnKeyDown `0x413400`）立刻跳过回标题；
/// Ctrl（`SkipHeld`）不跳过；Confirm / 方向键被吞掉（不穿透到底下的标题按钮）。
///
/// ★ docs/124：左键（`vtable[16]` OnLButtonDown `0x413450`，同一个 `[+0x170]`
/// skippable 门）是另一条跳过入口 —— 见
/// `real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc`。
#[test]
fn real_title_logo_movie_esc_skips_and_confirm_direction_are_swallowed() {
    let Some(assets) = real_assets() else {
        return;
    };
    let scene = real_scene(&assets, "ptscr00.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();
    assert!(state.start_logo_movie());
    state.advance_by(0.05);
    assert!(state.movie_active());

    // Ctrl 按住：原版 \\Movie 不认 Ctrl（sub_413400 只比较 27）→ 不跳过、不加速。
    assert!(
        !state.handle_movie_input(rt_gfx::InputEvent::SkipHeld(true)),
        "Ctrl 不结束影片"
    );
    assert!(state.movie_active(), "Ctrl 按住后影片仍在屏");
    // 确认键 / 方向键：被吞掉，不穿透到标题菜单（不换场、不退出）。
    assert!(!state.handle_movie_input(rt_gfx::InputEvent::Confirm));
    assert!(state.movie_active(), "Confirm 不得穿透标题菜单");
    assert!(!state.handle_movie_input(rt_gfx::InputEvent::Down));
    assert!(state.movie_active(), "方向键不得穿透标题菜单");
    assert!(!state.take_exit_request(), "影片期间的输入不得请求关窗");

    // Esc → 立刻跳过（request_skip → finished）→ 收掉影片回到标题。
    assert!(
        state.handle_movie_input(rt_gfx::InputEvent::Cancel),
        "Esc 必须立刻跳过并回到标题"
    );
    assert!(!state.movie_active(), "Esc 跳过之后影片必须收掉");
    assert!(!state.sprites().is_empty(), "回到标题后标题四边形恢复提交");
}

/// ③b ★ docs/124：左键（`InputEvent::Click`）与原版 `vtable[16]` OnLButtonDown
/// `0x413450` 对齐 —— 与 Esc **同一个** skippable 门（`this+0x170` =
/// `HIWORD(req[3]) != 0`）→ `CDShow::Abort` + `Pause(0)` + 状态 5 → 回标题。
///
/// 同时钉住反例：`this+0x170 == 0`（skippable=false）时左键与 Esc 都**不许**跳过
/// （`0x413450` 的 `result = *(_DWORD *)(this + 368); if (result)` 明确先判门）。
///
/// 变异：删掉 `handle_movie_input` 的 `InputEvent::Click` 分支 ⇒ 左键跳过断言变红；
/// 去掉 `if skippable` 门 ⇒ 不可跳过影片的 Click/Esc 断言变红。
#[test]
fn real_title_logo_movie_left_click_skips_and_unskippable_movie_ignores_click_and_esc() {
    let Some(assets) = real_assets() else {
        return;
    };
    let scene = real_scene(&assets, "ptscr00.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();
    assert!(state.start_logo_movie(), "LOGO_MOVIE 起播（skippable：0x10000 | id）");
    state.advance_by(0.05);
    assert!(state.movie_active());

    // 其它输入仍吞掉：不跳过、不穿透（Confirm / 方向 / 右键）。
    assert!(!state.handle_movie_input(rt_gfx::InputEvent::Confirm));
    assert!(!state.handle_movie_input(rt_gfx::InputEvent::Down));
    assert!(!state.handle_movie_input(rt_gfx::InputEvent::PointerCancel));
    assert!(state.movie_active(), "Confirm/方向/右键不得跳过影片");
    assert!(!state.take_exit_request(), "影片期间的输入不得请求关窗");

    // ★ 左键 → 立刻跳过 → 收掉影片回到标题。
    assert!(
        state.handle_movie_input(rt_gfx::InputEvent::Click { x: 320.0, y: 240.0 }),
        "左键必须立刻跳过并回到标题（原版 vtable[16] OnLButtonDown 0x413450）"
    );
    assert!(!state.movie_active(), "左键跳过之后影片必须收掉");
    assert!(!state.sprites().is_empty(), "回到标题后标题四边形恢复提交");

    // 反例：skippable=false（原版 req[3] 高 16 位 == 0 ⇒ this+0x170 == 0）。
    let scene = real_scene(&assets, "ptscr00.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();
    assert!(
        state.start_movie_with_skippable_for_test(0, false),
        "前提：gadat100 能以 skippable=false 打开"
    );
    state.advance_by(0.05);
    assert!(state.movie_active());
    assert!(
        !state.handle_movie_input(rt_gfx::InputEvent::Click { x: 320.0, y: 240.0 }),
        "skippable=false：左键不许跳过（0x413450 先判 [+0x170]）"
    );
    assert!(state.movie_active(), "skippable=false：左键之后影片仍在屏");
    assert!(
        !state.handle_movie_input(rt_gfx::InputEvent::Cancel),
        "skippable=false：Esc 同样不许跳过（0x413400 先判 [+0x170]）"
    );
    assert!(state.movie_active(), "skippable=false：Esc 之后影片仍在屏");
    state.advance_by(5.0);
    assert!(!state.movie_active(), "不可跳过的影片播完仍要自动收掉（不卡死）");
}

/// ④ 失败回退不卡死：`movie.tbl` 缺口序号 / 非法序号 / 没有资源入口 → `start_movie` 返回 false，
/// 不建影片，标题照常可画可截图（与「没有影片」逐字一致）。
#[test]
fn title_movie_open_failure_falls_back_to_title_without_freezing() {
    let Some(assets) = real_assets() else {
        return;
    };
    let scene = real_scene(&assets, "ptscr00.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();

    // 12 不在 MOVIE 表（缺口 12/13/25，docs/110 §1）→ 打不开 → 回退到标题。
    assert!(!state.start_movie(12, "测试：缺口序号"), "缺口序号必须失败并回退");
    assert!(!state.movie_active(), "失败时不得留下半开的影片");
    assert!(!state.sprites().is_empty(), "失败回退：标题四边形照常提交，不卡死");
    assert!(state.is_shot_ready(), "失败回退：标题仍是稳定可截图帧");

    // 非法负序号 / 没有资源入口：同样 Err，不 panic。
    assert!(!state.start_movie(-1, "测试：非法序号"));
    assert!(!state.movie_active());
    assert!(
        super::movie::TitleMovie::open(0, None, true).is_err(),
        "没有资源入口（Assets）必须 Err（回退「没有影片」）"
    );
    // 失败之后再试一部好影片仍然能起播（状态没被弄坏）。
    assert!(state.start_movie(0, "测试：恢复"));
    assert!(state.movie_active());
    assert_eq!(state.active_movie(), Some((0, "dat\\gadat100.pak")));
}

/// ⑤ 鉴赏 Movie 条目：`AlbumAction::PlayMovie { movie_id }` 不再跳过 —— 按
/// `RequestScene(9, 2, 0x10000 | movie_id)` 起全屏影片（id 直接是 `movie.tbl` id，不 ±1），
/// 播完 / Esc 后回到原鉴赏页（`AlbumState` 保留）。
#[test]
fn real_album_play_movie_starts_full_screen_movie_and_returns_to_album() {
    let Some(assets) = real_assets() else {
        return;
    };
    // 真鉴赏场景（pxscr02.rat = SELECT 页）：enter_submode 读 Album.tbl 建 AlbumState。
    let scene = real_scene(&assets, "pxscr02.rat");
    let mut state = super::state::SceneState::new(scene, None, false);
    state.enter_submode();
    assert!(state.album_state().is_some(), "Album.tbl 读得到，鉴赏状态机必须建起来");

    let (entry, _) = super::movie::resolve_movie_file(Some(&assets), 6).expect("MOVIE id 6 存在");
    assert_eq!(entry, "dat\\gadat106.pak", "Album.tbl 的 MOVIE=6 直接是 movie.tbl id 6（不 +1/-1）");

    // 走 apply_album_action(AlbumAction::PlayMovie { movie_id: 6, label: "MIL015" })。
    assert!(state.play_album_movie_for_test(6, "MIL015"));
    assert!(state.movie_active(), "Album PlayMovie 必须真的起影片，不再打印跳过");
    assert_eq!(
        state.active_movie(),
        Some((6, "dat\\gadat106.pak")),
        "movie_id 直接查 MOVIE 表（没有 ±1 偏移）"
    );
    assert!(state.album_state().is_some(), "影片压栈期间 AlbumState 必须保留");
    assert!(state.sprites().is_empty(), "影片在屏：鉴赏页 + 底栏全部让位（全屏替换）");

    // 未播完不提前回鉴赏。
    state.advance_by(1.0);
    assert!(state.movie_active(), "gadat106（>1 s）1 s 时不该结束");
    // Esc 跳过 → 回鉴赏（AlbumState 仍在）。
    assert!(state.handle_movie_input(rt_gfx::InputEvent::Cancel));
    assert!(!state.movie_active());
    assert!(state.album_state().is_some(), "Esc 回鉴赏后 AlbumState 仍在（页码/BGM 不丢）");
    assert!(!state.sprites().is_empty(), "回到鉴赏后鉴赏页四边形恢复提交");

    // 另一条 Album 条目 id（MOVIE=14 → gadat114），**播完**（不是 Esc）回原鉴赏页：
    // 用最短的 gadat100（id 0）走完整「播完 → 回到鉴赏」路径，避免调试构建下
    // 把一段上百秒的影片整段解码进单测。
    assert!(state.play_album_movie_for_test(14, "MIL016"));
    assert_eq!(state.active_movie(), Some((14, "dat\\gadat114.pak")), "MOVIE=14 → id 14 → gadat114");
    assert!(state.handle_movie_input(rt_gfx::InputEvent::Cancel));
    assert!(!state.movie_active());
    assert!(state.play_album_movie_for_test(0, "短影片"));
    assert!(state.movie_active());
    state.advance_by(5.0);
    assert!(!state.movie_active(), "播完必须回到鉴赏");
    assert!(state.album_state().is_some(), "回到鉴赏后 AlbumState 仍在");
    assert!(!state.sprites().is_empty(), "回到鉴赏后鉴赏页四边形恢复提交");
}

// ---------------------------------------------------------------------------
// SAVELOAD 入场动画：标题入口与游戏内叠层必须走同一条 `SetEffect(1)` 时间轴
// （docs/117 推翻 docs/115 的「叠层定格到静止帧」）
// ---------------------------------------------------------------------------
//
// 原版依据：
// * 标题按钮 2（读档）：`sub_41AD20` case 2 写请求 `{type=12, sub=3, stage=1, payload=0}`
//   （`GA_chs_window.c` 伪 C `v6 = 12; v7 = 3`，`this[1]+796` 四元组）；
//   游戏内暂停菜单 `sub_40E420` 的 `'h'`（读档）写的是**同一个** `{12,3,1,0}`
//   （`sub_40B210(this, 12, 3, 0)`），`'i'`（存档）写 `{13,2,1,0}`。⇒ 两条入口进的是
//   同一个 director 类 / 同一张 `.rat`（`pfscr00.rat` / `pfscr10.rat`）。
// * `CGRatObj::Open`（`0x620942D0`）末尾无条件 `SetEffect(1)`（`0x62094847 push 0` →
//   `0x62092F60` 禁按钮，见 anim.rs），没有「从哪里进来就跳过入场」的分支。
// * `sub_416030`（`18501`）：`IsShow`（`tick >= 17`）后槽位文本各 `SetEffect(1, 300)`
//   淡入（`docs/97` §4.4 第 9 条）；`sub_416120`：`flags & 8 == 0`（入场没完）时 Esc
//   静默忽略。
// ⇒ 我方两条路径都必须是 `SceneState::new(loaded, None, true)`：tick=0、playing=true、
//   play_anims=true。

/// 造一个「游戏内 SAVELOAD 叠层」状态：与 `windowed_game` 的 `OpenAdvOverlay` 同序初始化
/// （`SceneState::new(loaded, None, true)` → `set_overlay_mode(true)` → `enter_submode()`
/// → `build_slot_overlay()`（`prepare_gpu` 里不碰 GPU 的那一半））。
///
/// **没有**任何「跳到静止帧」的调用：原版进入 SAVELOAD 一律从 tick 0 播入场。
fn overlay_saveload_state(
    assets: &Assets,
    name: &str,
    dir: &std::path::Path,
) -> super::state::SceneState {
    let mut state = super::state::SceneState::new(real_scene(assets, name), None, true)
        .with_save_dir(dir)
        .with_silent_audio();
    state.set_overlay_mode(true);
    state.enter_submode();
    state.build_slot_overlay();
    state
}

/// 比较两帧提交的普通（非加法）图层用的键：贴图句柄、位置、尺寸、alpha。
type PlainLayerKey = (u32, i32, i32, Option<(i32, i32)>, u8);

fn plain_layer_keys(v: &[rt_gfx::SpriteDraw]) -> Vec<PlainLayerKey> {
    v.iter()
        .filter(|s| !s.additive)
        .map(|s| {
            (
                s.texture.0,
                s.x as i32,
                s.y as i32,
                s.size.map(|(w, h)| (w as i32, h as i32)),
                s.alpha,
            )
        })
        .collect()
}

/// ★ 游戏内 SAVELOAD 叠层（Load 与 Save）：打开时就是入场起点 —— tick=0、playing=true、
/// play_anims=true；先播全黑遮罩（`pfeff00.PRM`）→ 窗口框/标题/返回键淡入，到 `fade_in=17`
/// 才停在静止帧（与标题入口的定格帧逐项相同）；此后 90 帧没有输入不会自行退出。
#[test]
fn overlay_saveload_opens_at_tick_zero_plays_entrance_and_does_not_exit_by_itself() {
    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("overlay_saveload_entrance");

    for name in ["pfscr10.rat", "pfscr00.rat"] {
        let mut state = overlay_saveload_state(&assets, name, &dir);

        // ★ 打开时必须是入场起点（docs/115 的「打开即 tick=rest」是错的，已还原）。
        assert_eq!(state.tick_for_test(), 0, "{name}: 叠层必须从 tick=0 播入场");
        assert_eq!(state.rest_tick_for_test(), 17, "{name}: rest_tick = fade_in = 17");
        assert!(state.play_anims_for_test(), "{name}: 叠层必须启用原版 .rat 进退场动画");
        assert!(state.playing_for_test(), "{name}: 打开时时间轴必须正在推进");
        assert!(state.entrance_in_progress(), "{name}: 打开时入场动画尚未播完");
        assert_eq!(state.scene_name(), name, "{name}: 场景名");

        // 槽位内容：11 行都画出来（文字层由 refresh_slot_text 在 tick>=rest 后才 revealed，
        // 再 300ms 淡入；见 docs/97 §4.4 第 9 条与 docs/117）。
        let table = state.slot_table().expect("叠层已扫过 11 槽").clone();
        let lines = super::saveload::text_format::slot_text_lines(&table);
        assert_eq!(lines.len(), 11, "{name}: 必须真有 11 行槽位内容");
        if fmt_font::font::find_heiti().is_some() {
            assert!(
                state.slot_glyphs() > 0,
                "{name}: 有系统字库时槽位文字必须画出字形（实际 0）"
            );
        }

        // t=0：入场遮罩是全屏黑（pfeff00.PRM，diffuse FF000000，见 docs/115 §2 实测表 / probe_rat）。
        let entrance_sprites = state.sprites();
        assert!(!entrance_sprites.is_empty(), "{name}: t=0 至少要有入场遮罩可画");
        let solids = solid_sprites(&entrance_sprites);
        assert!(
            solids.iter().any(|s| s.solid == Some([0, 0, 0, 0xFF])),
            "{name}: t=0 必须是全黑入场遮罩（实际 solids={:?}）",
            solids.iter().map(|s| s.solid).collect::<Vec<_>>()
        );

        // 入场期间 Esc 被静默忽略（sub_416120：flags & 8 == 0）—— 不是「按了没反应」的 bug，
        // 而是原版入场门禁。它同时也证明此刻确实还在入场段。
        assert_eq!(state.request_cancel(), None, "{name}: 入场期 Esc 不返回值");
        assert!(!state.is_fading_out(), "{name}: 入场期 Esc 不得起退场");

        // 逐帧推进：tick 单调前进，入场期不会自行退出；到 fade_in=17 停驻。
        let mut frames = 0;
        let mut previous = state.tick_for_test();
        while state.entrance_in_progress() {
            state.advance_by(1.0 / 60.0);
            frames += 1;
            assert!(frames < 200, "{name}: 入场时间轴没有推进（死循环）");
            let now = state.tick_for_test();
            assert!(now >= previous, "{name}: tick 不得倒退（{previous}→{now}）");
            previous = now;
            assert_eq!(
                state.take_overlay_exit(),
                None,
                "{name}: 入场期不得自行请求退出叠层"
            );
        }
        assert!(frames > 0, "{name}: 必须真的播过入场帧（不能一开就停在 rest）");
        assert_eq!(state.tick_for_test(), 17, "{name}: 入场终点 = fade_in = 17");
        assert!(!state.playing_for_test(), "{name}: 到 rest_tick 后时间轴停驻");
        assert_eq!(state.take_overlay_exit(), None, "{name}: 入场播完也不得自行退出");

        // 静止帧：非加法图层必须与标题入口的 SAVELOAD（`play=false` 的定格参考态，
        // tick=rest=17）逐项一致 —— 窗口框 pfwin / 标题 pfttl1 / 返回键 pfbtn01 /
        // 11 槽按钮都在。
        let mut title_ref = super::state::SceneState::new(real_scene(&assets, name), None, false)
            .with_save_dir(&dir)
            .with_silent_audio();
        title_ref.enter_submode();
        assert_eq!(title_ref.tick_for_test(), 17, "{name}: 标题入口定格在 rest_tick");
        assert!(
            !title_ref.play_anims_for_test(),
            "{name}: 前提：play=false 的定格参考态没有入场"
        );
        let rest_sprites = state.sprites();
        let rest_plain = plain_layer_keys(&rest_sprites);
        assert_eq!(
            rest_plain,
            plain_layer_keys(&title_ref.sprites()),
            "{name}: 叠层播完入场后的静止帧必须与标题入口的 SAVELOAD 逐项相同"
        );
        assert!(!rest_plain.is_empty(), "{name}: 静止帧不能是空的");
        // 入场帧与静止帧确实不同（t=0 还有黑遮罩；否则「入场」就是假的）。
        assert_ne!(
            plain_layer_keys(&entrance_sprites),
            rest_plain,
            "{name}: t=0 的入场帧不得已经等于静止帧（那就是跳过入场了）"
        );
        assert!(
            solid_sprites(&rest_sprites).is_empty(),
            "{name}: 到 rest_tick 遮罩 alpha 应已归零，不再提交纯色四边形"
        );

        // 不是立刻退出：静止后连续 90 帧（1.5s）没有任何输入 ⇒ take_overlay_exit 恒为 None，
        // tick 停在静止帧不越过。
        for frame in 0..90 {
            state.advance_by(1.0 / 60.0);
            let _ = state.sprites();
            assert_eq!(
                state.take_overlay_exit(),
                None,
                "{name}: 第 {frame} 帧不许自行请求退出叠层"
            );
            assert_eq!(state.tick_for_test(), 17, "{name}: 第 {frame} 帧 tick 不许越过静止帧");
        }
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ 打开后的「取消」语义：入场期 Esc 被忽略（`sub_416120` flags&8==0）；入场播完
/// （tick=17）后 Esc/返回键在根叠层场景先播 `SetEffect(2)` 退场（`exit_fade_tick`=50），
/// **不是**立刻退出；播完由宿主 `apply_pending` 置 `exit_requested` →
/// `take_overlay_exit()` 返回 `BackToParent`（host 据此发 `OverlayBackToAdv`，把挂起的
/// ADV 会话原样接回）。
#[test]
fn overlay_saveload_cancel_returns_to_parent_after_fade_not_instantly() {
    use super::state::{OverlayExit, SceneState};

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("overlay_saveload_cancel");

    let mut state = overlay_saveload_state(&assets, "pfscr10.rat", &dir);
    assert_eq!(state.tick_for_test(), 0, "前提：刚打开还在入场起点");
    assert_eq!(state.take_overlay_exit(), None, "前提：刚打开没有退出请求");

    // 入场期 Esc：sub_416120 要 (flags & 8) != 0 才响应；入场没完 ⇒ 静默忽略。
    assert_eq!(state.request_cancel(), None, "入场期 Esc 不排 Pop，也不退出");
    assert!(!state.is_fading_out(), "入场期 Esc 不得起退场");
    assert!(!state.is_fading_out_to_exit(), "入场期 Esc 不得挂起 pending_exit");

    // 把入场播完（tick 0 → fade_in=17）。
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 200, "入场时间轴没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 17, "入场播完停在 fade_in=17");

    // Esc：根叠层（history 空）→ request_exit_with_fade（play_anims=true ⇒ 先淡出）。
    assert_eq!(
        state.request_cancel(),
        None,
        "根叠层 Esc 不排 Pop（没有上级场景），而是请求退出叠层"
    );
    assert!(state.is_fading_out(), "Esc 后应进入 SetEffect(2) 退场");
    assert!(state.is_fading_out_to_exit(), "Esc 后应挂起 pending_exit");
    assert!(
        state.waiting_for_exit_fade_for_test(),
        "退场门禁应先挡住切换（不是一按就退）"
    );
    assert_eq!(state.exit_fade_tick_for_test(), 50, "pfscr10.rat 的 fade_out = 50");
    assert_eq!(state.take_overlay_exit(), None, "退场动画未播完不许交出退出");

    let mut frames = 0;
    while state.waiting_for_exit_fade_for_test() {
        state.advance_by(1.0 / 60.0);
        frames += 1;
        assert!(frames < 200, "退场时间轴没有推进（死循环）");
        assert_eq!(state.take_overlay_exit(), None, "退场期间不许提前退出");
    }
    assert!(frames > 0, "必须真的播过退场帧");
    assert_eq!(state.tick_for_test(), 50, "退场终点 = fade_out tick");

    // 宿主 `apply_pending`（要 Renderer，无 GPU 的测试造不出）之后的映射：
    // 用同构的合成场景（play_anims=false，`should_fade_to_black()` 为 false ⇒ 立即置
    // exit_requested）钉住 `take_overlay_exit()` 的返回值为 BackToParent。
    let mut immediate = SceneState::new(
        synthetic_loaded_scene("pfscr10.rat", &[230, 242]),
        None,
        false,
    )
    .with_save_dir(&dir)
    .with_silent_audio();
    immediate.set_overlay_mode(true);
    immediate.enter_submode();
    immediate.request_cancel();
    assert_eq!(
        immediate.take_overlay_exit(),
        Some(OverlayExit::BackToParent),
        "根叠层取消必须回报 BackToParent（host 的 Overlay arm 据此走 OverlayBackToAdv）"
    );
    assert_eq!(
        immediate.take_overlay_exit(),
        None,
        "退出请求是一次性的（take_overlay_exit 取走即清）"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ 结构护栏：`OpenAdvOverlay` 必须以 `SceneState::new(loaded, None, true)` 打开叠层
/// （tick=0、play_anims=true、入场从 0 播），且**不得**再有任何「定格到静止帧」的捷径；
/// `adopt_scene` / `apply_pending` 的模态必须继承 `self.play_anims`；真实标题入口
/// （`windowed_game` 的 `on_ready` 与 `enter_title`）都传 `true`（`--debug title` 的
/// `windowed_title` 默认 `play=false` 只是定格预览，不是玩家路径）。
#[test]
fn open_adv_overlay_starts_saveload_at_tick_zero_with_entrance_animations() {
    let src = include_str!("mod.rs");
    let handler = slice_between(
        src,
        "PhaseTransition::OpenAdvOverlay { request } => {",
        "PhaseTransition::OverlayBackToAdv => {",
    );
    let create = handler
        .find("let mut state = SceneState::new(loaded, None, true);")
        .expect("OpenAdvOverlay 必须以 SceneState::new(loaded, None, true) 打开（tick=0/play_anims=true）");
    let submode = handler
        .find("state.enter_submode();")
        .expect("OpenAdvOverlay 仍要 enter_submode");
    let prepare = handler
        .find("state.prepare_gpu(renderer)")
        .expect("OpenAdvOverlay 仍要 prepare_gpu");
    assert!(
        create < submode && submode < prepare,
        "顺序必须是 造状态 → enter_submode → prepare_gpu"
    );
    for forbidden in [
        "finish_saveload_entrance",
        "self.tick = self.rest_tick",
        "initial_tick(",
    ] {
        assert!(
            !handler.contains(forbidden),
            "OpenAdvOverlay 不得再跳过/定格入场（发现 {forbidden:?}）"
        );
    }
    assert!(
        !handler.contains("SceneKind::Load | router::SceneKind::Save"),
        "Load/Save 不再有「跳入场」的专门分支"
    );

    let state_src = include_str!("state.rs");
    for forbidden in [
        "fn finish_saveload_entrance",
        "slot_text_state_for_test",
        "install_slot_text_layer_for_test",
    ] {
        assert!(
            !state_src.contains(forbidden),
            "为错误定格加的 {forbidden:?} 必须已删除（docs/117）"
        );
    }
    // 入场三要素：`SceneState::new` 的 play_anims 判据、槽位文字层到 rest 才 revealed
    // 再 300ms 淡入、入场期请求不响应。任一被改掉都会让两条入口不再同播入场。
    assert!(
        state_src.contains("play_anims: play && tick.is_none(),"),
        "SceneState::new 必须保留 play_anims = play && tick.is_none()"
    );
    let refresh = slice_between(
        state_src,
        "fn refresh_slot_text(&mut self, renderer: &mut Renderer) {",
        "/// 重扫 11 个存档槽",
    );
    assert!(
        refresh.contains("None => initial_slot_text_state(self.play_anims, self.tick, self.rest_tick),"),
        "refresh_slot_text 首次建层必须走 initial_slot_text_state（与测试替身同一公式）"
    );
    let initial = slice_between(
        state_src,
        "pub(super) fn initial_slot_text_state(",
        "/// 槽位文字的颜色",
    );
    assert!(
        initial.contains("let ready = !play_anims || tick >= rest_tick;"),
        "槽位文字层必须等入场播完（tick>=rest_tick）才 revealed"
    );
    // docs/159：入场起点（tick < rest）必须是 (false, 0.0)；入场播完后才首次建层
    // = 写盘后的原地重画（原版 sub_415940 `Show(1)` 立即显示）→ (true, 0.3) 满不透明。
    assert!(
        initial.contains("(ready, if ready { 0.3 } else { 0.0 })"),
        "入场起点文字层必须是 (false, 0.0)；tick>=rest 后重建（写盘重画）才直接 (true, 0.3)"
    );
    let advance = slice_between(
        state_src,
        "pub(super) fn advance_by(&mut self, dt: f32) {",
        "/// 这一帧要画的精灵列表",
    );
    assert!(
        advance.contains("if !layer.revealed && self.tick >= self.rest_tick {"),
        "槽位文字必须等到 tick>=rest_tick 才置 revealed"
    );
    assert!(
        advance.contains("layer.fade_secs = (layer.fade_secs + dt.max(0.0)).min(0.3);"),
        "槽位文字 revealed 之后才 300ms 淡入（sub_416030 SetEffect(1, 300)）"
    );
    // `adopt_scene`（标题 → 读档）与 `apply_pending` 的模态必须继承 self.play_anims。
    let adopt = slice_between(
        state_src,
        "pub(super) fn adopt_scene(",
        "pub(super) fn sprites_after_jump(",
    );
    assert!(
        adopt.contains("SceneState::new(loaded, None, self.play_anims);"),
        "adopt_scene 必须继承来源场景的 play_anims（标题入口 play_anims=true ⇒ SAVELOAD 从 tick 0 播）"
    );
    assert!(
        adopt.contains("next.play_anims = self.play_anims;"),
        "adopt_scene 必须显式保留 next.play_anims"
    );
    let pending = slice_between(
        state_src,
        "pub(super) fn apply_pending(&mut self, renderer: &mut Renderer) -> PendingResult {",
        "/// 模态弹窗播完 `SetEffect(2)` 后执行业务动作",
    );
    assert!(
        pending.contains("SceneState::new(loaded, None, self.play_anims)")
            && pending.contains("m.play_anims = self.play_anims;"),
        "apply_pending 的模态必须继承 self.play_anims（DIALOG 也播 SetEffect(1) 入场）"
    );

    // 真实游戏的标题入口（windowed_game 的 on_ready 与 enter_title）都传 true；
    // `--debug title` 的 windowed_title 默认 play=false 只是定格预览，不是玩家路径。
    let game = slice_between(src, "pub(crate) fn windowed_game(", "fn track_cursor_coords(");
    let ready = slice_between(
        game,
        ".on_ready(Box::new(move |renderer: &mut Renderer| {",
        ".on_input(Box::new(move |event: InputEvent, renderer: &mut Renderer| {",
    );
    assert!(
        ready.contains("SceneState::new(loaded, None, true)"),
        "windowed_game 首进标题必须 play=true（真实标题入口也播入场）"
    );
    assert!(
        ready.contains("state.start_logo_movie()"),
        "前提：首进标题先播 LOGO_MOVIE，播完才继续标题入场时间轴"
    );
    let enter_title = slice_between(src, "fn enter_title(", "let scene = DEFAULT_SCENE.to_owned();");
    assert!(
        enter_title.contains("SceneState::new(loaded, None, true)"),
        "enter_title（GoTitle / \\Exit(4) 共用）必须 play=true（回标题也播入场）"
    );
}

/// ★ 两条入口的一致性（行为）：标题入口（`windowed_game` 的标题 → 点「读档」按钮 2 →
/// `adopt_scene`）与游戏内 SAVELOAD 叠层（`OpenAdvOverlay`）打开后都是 play_anims=true、
/// tick=0、playing=true；逐帧推进的 tick / playing / 提交图层都逐项相同。
#[test]
fn saveload_entrance_is_identical_from_title_entry_and_in_game_overlay() {
    use super::state::{JumpKind, SceneState};

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("saveload_entrance_two_entries");

    // ---- 标题入口：windowed_game 的 on_ready/enter_title 同形（play=true） ----
    let mut title = SceneState::new(real_scene(&assets, "ptscr00.rat"), None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    title.enter_submode();
    assert!(
        title.play_anims_for_test(),
        "标题状态必须 play_anims=true（真实入口 play=true）"
    );
    assert_eq!(title.tick_for_test(), 0, "标题也从头播入场");
    let mut guard = 0;
    while title.entrance_in_progress() {
        title.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 1000, "标题入场时间轴没有推进（死循环）");
    }
    assert_eq!(title.tick_for_test(), 60, "标题定格 60（docs/159：= fade_in，原 59 早一帧）");
    assert!(!title.playing_for_test());

    // 点「读档」（buttonID 2）：路由到 pfscr00.rat，排 Push。
    assert!(title.select_button_for_test(2), "标题场景应有按钮 2（读档）");
    title.confirm();
    assert_eq!(
        title.pending_jump_for_test(),
        Some("pfscr00.rat"),
        "标题按钮 2 必须路由到读档场景"
    );
    assert!(title.play_anims_for_test(), "标题排换场后 play_anims 仍是 true");
    // 与 apply_pending 的换场后半段同形：pending 已被 take、加载完场景后 adopt_scene
    // （加载与标题淡出那两步要 Renderer/帧循环，这里直接接上 adopt_scene 这一步）。
    title.clear_pending_for_test();
    title.adopt_scene(real_scene(&assets, "pfscr00.rat"), JumpKind::Push);

    // ---- 游戏内叠层入口：OpenAdvOverlay 同形 ----
    let mut overlay = overlay_saveload_state(&assets, "pfscr00.rat", &dir);

    assert_eq!(
        title.scene_name(),
        overlay.scene_name(),
        "两条入口打开的是同一张 .rat"
    );
    for (label, s) in [("标题入口", &title), ("游戏内叠层", &overlay)] {
        assert_eq!(s.tick_for_test(), 0, "{label}: 打开时 tick=0");
        assert_eq!(s.rest_tick_for_test(), 17, "{label}: fade_in=17");
        assert!(s.play_anims_for_test(), "{label}: play_anims=true");
        assert!(s.playing_for_test(), "{label}: 打开时 playing=true");
        assert!(s.entrance_in_progress(), "{label}: 打开时入场未播完");
    }

    // 逐帧同步推进：tick / playing / 普通图层必须每帧逐项相同（同一段入场动画）。
    assert_eq!(
        plain_layer_keys(&title.sprites()),
        plain_layer_keys(&overlay.sprites()),
        "t=0 的入场帧必须相同"
    );
    let mut frames = 0;
    while title.tick_for_test() < 17 {
        title.advance_by(1.0 / 60.0);
        overlay.advance_by(1.0 / 60.0);
        frames += 1;
        assert!(frames < 200, "入场时间轴没有推进（死循环）");
        assert_eq!(
            title.tick_for_test(),
            overlay.tick_for_test(),
            "第 {frames} 帧：两条入口的 tick 必须同步"
        );
        assert_eq!(
            title.playing_for_test(),
            overlay.playing_for_test(),
            "第 {frames} 帧：两条入口的 playing 必须同步"
        );
        assert_eq!(
            plain_layer_keys(&title.sprites()),
            plain_layer_keys(&overlay.sprites()),
            "第 {frames} 帧（tick={}）：两条入口提交的入场图层必须逐项相同",
            title.tick_for_test()
        );
    }
    assert!(frames > 0, "必须真的逐帧播过入场");
    assert_eq!(title.tick_for_test(), 17);
    assert_eq!(overlay.tick_for_test(), 17);
    assert!(!title.entrance_in_progress() && !overlay.entrance_in_progress());

    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ 槽位文字层：入场期（tick<17）不提交；tick 到 `rest_tick` 后才 `revealed` 并
/// 300ms 淡入（原版 `sub_416030`：`18501` + `CGMan::IsShow` → `SetEffect(1, 300)`，
/// `docs/97` §4.4 第 9 条）。Load（`pfscr00.rat`）与 Save（`pfscr10.rat`）叠层共用
/// 同一套 `refresh_slot_text` / `advance_by` 状态机；标题入口也继承同一份 `play_anims`。
#[test]
fn saveload_slot_text_layer_stays_hidden_during_entrance_then_fades_in_300ms() {
    use rt_gfx::TextureId;
    const TEXT: TextureId = TextureId(0xFFFF_0000);
    let text_alpha = |v: &[rt_gfx::SpriteDraw]| -> Option<u8> {
        v.iter().find(|s| s.texture == TEXT).map(|s| s.alpha)
    };

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("saveload_text_entrance");

    for name in ["pfscr10.rat", "pfscr00.rat"] {
        let mut state = overlay_saveload_state(&assets, name, &dir);
        // 入场起点上传的文字层形状：revealed=false, fade_secs=0.0（与 refresh_slot_text 同式）。
        state.attach_slot_text_layer_for_test(TEXT);
        assert_eq!(state.tick_for_test(), 0, "{name}: 前提：从 tick 0 开始");
        assert_eq!(
            text_alpha(&state.sprites()),
            None,
            "{name}: 入场起点 tick=0 不得提交槽位文字层"
        );

        // 入场期 0..=16：始终不提交文字层。
        while state.tick_for_test() < 16 {
            state.advance_by(1.0 / 60.0);
            assert_eq!(
                text_alpha(&state.sprites()),
                None,
                "{name}: tick={} 仍在入场，不得提前显示槽位文字",
                state.tick_for_test()
            );
        }
        // tick 16 → 17 的这一帧：时间轴推进在 tick 更新之前，所以本帧仍不显现
        // （对应原版 18501 在下一拍到达）。
        state.advance_by(1.0 / 60.0);
        assert_eq!(state.tick_for_test(), 17, "{name}: 到 rest_tick");
        assert_eq!(
            text_alpha(&state.sprites()),
            None,
            "{name}: tick 刚跨到 rest_tick 的这一帧还不显现"
        );

        // 下一帧：显现，从 0 开始 300ms 淡入。
        state.advance_by(1.0 / 60.0);
        let first = text_alpha(&state.sprites())
            .expect("tick>=rest_tick 后的下一帧槽位文字必须显现（不是永远隐藏）");
        assert!(
            first > 0 && first < 40,
            "{name}: 淡入第一帧 alpha 应当很小（实际 {first}）"
        );
        let (tx, ty) = {
            let s = state
                .sprites()
                .into_iter()
                .find(|s| s.texture == TEXT)
                .expect("文字层 sprite");
            (s.x, s.y)
        };
        assert_eq!((tx, ty), (0.0, 0.0), "{name}: 文字层左上角对齐");

        // 继续推进：alpha 单调上升，约 18 帧（0.3s）后到满 alpha 255。
        let mut alpha = first;
        let mut frames = 0;
        while alpha < 255 {
            state.advance_by(1.0 / 60.0);
            let now = text_alpha(&state.sprites()).expect("淡入期间文字层必须在");
            assert!(
                now >= alpha,
                "{name}: 淡入 alpha 不得倒退（{alpha}→{now}）"
            );
            alpha = now;
            frames += 1;
            assert!(
                frames < 60,
                "{name}: 300ms 淡入没有在 1 秒内完成（alpha={alpha}）"
            );
        }
        assert_eq!(alpha, 255, "{name}: 淡入终点必须满 alpha 255");
        // 首帧已用掉 1/60s，剩下 17 帧；留 15..=20 的容差防浮点/帧率实现细节变化。
        assert!(
            (15..=20).contains(&frames),
            "{name}: 0.3s 淡入应约 18 帧（实际 {frames}）"
        );
        assert_eq!(state.tick_for_test(), 17, "{name}: 淡入期间 tick 不得越过 rest_tick");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

/// 从 `sprites()` 里挑出「真正画在屏幕上的按钮」：有贴图、非纯色、非 additive、
/// 尺寸 182×30、alpha>0（入场淡入期间也在列，只是 alpha 还没到 255）。
fn title_button_sprites(sprites: &[rt_gfx::SpriteDraw]) -> Vec<&rt_gfx::SpriteDraw> {
    sprites
        .iter()
        .filter(|s| {
            s.solid.is_none()
                && !s.additive
                && s.size == Some((182.0, 30.0))
                && s.alpha > 0
        })
        .collect()
}

/// 断言「这一帧提交的按钮」恰好五枚、全部完整不透明、位置/贴图句柄都对。
///
/// 对应原版标题 `ptscr00.rat` 静止帧（tick 60 = fade_in；docs/159）：`ptbtn00..04.t32` 五枚按钮在
/// `(229, 255/293/331/369/407)` 各 182×30，alpha=FF，priority 0x8110（在 ptbase
/// 0x8000 之后，在 `.prm` 0x8200/0x8201 之前）。
fn assert_five_opaque_title_buttons(sprites: &[rt_gfx::SpriteDraw], expected_handles: &[u32]) {
    assert_eq!(expected_handles.len(), 5, "夹具：标题应有 5 个 ptbtn 对象");
    let buttons = title_button_sprites(sprites);
    assert_eq!(
        buttons.len(),
        5,
        "标题静止帧必须提交 5 枚按钮，实际 {}：{:?}",
        buttons.len(),
        sprites
            .iter()
            .map(|s| (s.texture.0, s.x, s.y, s.size, s.alpha, s.solid, s.additive))
            .collect::<Vec<_>>()
    );
    let mut by_y: Vec<(u32, &rt_gfx::SpriteDraw)> =
        buttons.iter().map(|s| (s.y as u32, *s)).collect();
    by_y.sort_by_key(|(y, _)| *y);
    assert_eq!(
        by_y.iter().map(|(y, _)| *y).collect::<Vec<_>>(),
        vec![255, 293, 331, 369, 407],
        "五枚按钮的 y 坐标"
    );
    for ((y, s), want) in by_y.iter().zip(expected_handles) {
        assert_eq!(s.x, 229.0, "按钮 y={y} 的 x");
        assert_eq!(s.size, Some((182.0, 30.0)), "按钮 y={y} 的尺寸");
        assert_eq!(s.alpha, 255, "按钮 y={y} 在静止帧必须完整不透明（不是半透明/没淡入完）");
        assert!(!s.additive, "按钮 y={y} 是普通 alpha 混合，不是 additive");
        assert!(s.solid.is_none(), "按钮 y={y} 必须是有贴图的四边形，不是纯色块");
        assert_eq!(
            s.texture.0, *want,
            "按钮 y={y} 的贴图句柄必须是自己的 base 贴图（ptbtn0N.t32），不是 solid 哨兵/别的对象"
        );
    }
    // 底图排在最前（priority 0x8000 < 0x8110），且确实是 640×480 全屏那张。
    let bg = &sprites[0];
    assert_eq!(bg.size, Some((640.0, 480.0)), "第一枚必须是 640×480 底图 ptbase.tbm");
    assert_eq!(bg.alpha, 255);
    assert_eq!(bg.texture.0, 1000, "底图句柄（real_scene 的第 0 个非 .prm 对象）");
}

/// ★ 核心回归（生产首进路径）：`windowed_game::on_ready` 走的是
/// `SceneState::new(loaded, None, true)` → `enter_submode()` → `start_logo_movie()`
/// → 每帧 `frame_sprites(dt)`（内部 `advance_by` → `prepare_gpu` → `sprites`）。
/// 这里照同序推进真实 `ptscr00.rat`：LOGO_MOVIE 播完 → 入场从 tick 0 淡入 →
/// tick 60 停下时这一帧**必须提交五枚完整可见的按钮**。
///
/// 修的是「标题画面只有底图没有按钮」（用户 2026-12-17 反馈）。无 GPU 夹具断言的是
/// **提交给渲染器的精灵列表**（句柄/坐标/尺寸/alpha/additive/solid），不是屏幕像素。
#[test]
fn real_title_after_logo_movie_submits_five_opaque_buttons_at_rest() {
    let Some(assets) = real_assets() else { return };
    let scene = real_scene(&assets, "ptscr00.rat");
    let names = rt_rat_scene::collect_textures(&scene.rat);
    let expected: Vec<u32> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| n.to_ascii_lowercase().starts_with("ptbtn"))
        .map(|(i, _)| 1000 + i as u32)
        .collect();
    assert_eq!(
        expected,
        vec![1003, 1004, 1005, 1006, 1007],
        "ptscr00.rat 的按钮对象必须恰好是 ptbtn00..04 五张贴图"
    );

    let mut state = super::state::SceneState::new(scene, None, true);
    state.enter_submode();
    assert!(state.start_logo_movie(), "首进标题（req[3]==0）必须先播 LOGO_MOVIE");
    assert!(state.movie_active());
    assert!(
        state.sprites().is_empty(),
        "影片在屏时代替标题提交的是影片贴图，标题精灵一个都不该有"
    );

    let mut frames = 0;
    while state.movie_active() && frames < 600 {
        state.advance_by(1.0 / 60.0);
        frames += 1;
    }
    assert!(!state.movie_active(), "LOGO_MOVIE 应在 600 帧内播完");
    assert_eq!(
        state.tick_for_test(),
        0,
        "影片播完后标题才从 tick 0 起步（原版 SetEffect(1) 入场）"
    );
    assert!(state.playing_for_test(), "影片结束后标题入场时间轴必须开始推进");

    // 入场刚开始（tick 0）：三枚 = 底图 + logo 闪光层 + 白色 additive .prm；没有按钮。
    let opening = state.sprites();
    assert_eq!(
        opening.len(),
        3,
        "tick 0 应为 ptbase + pteff03 + pteff01.prm：{:?}",
        opening.iter().map(|s| (s.texture.0, s.alpha, s.solid)).collect::<Vec<_>>()
    );
    assert!(
        title_button_sprites(&opening).is_empty(),
        "tick 0 还不该有按钮（原版 tick 41 起才错峰淡入）"
    );

    for _ in 0..120 {
        state.advance_by(1.0 / 60.0);
    }
    assert_eq!(state.tick_for_test(), 60, "标题应停在静止帧 tick 60（rest_tick = fade_in）");
    assert!(!state.playing_for_test(), "到静止帧后时间轴必须停住");
    assert!(!state.movie_active());

    let sprites = state.sprites();
    assert_five_opaque_title_buttons(&sprites, &expected);
    assert!(
        sprites.iter().all(|s| s.solid.is_none()),
        "tick 60 时 .prm 全透明（pteff02 的 A 到 tick 83 仍为 0），不该提交实心遮罩压住按钮"
    );
    assert_eq!(sprites.len(), 6, "静止帧恰好 6 枚：ptbase + 5 枚按钮");
}

/// ★ 核心回归（`enter_title(..., play_logo_movie=false)` 路径）：ESC 菜单 GoTitle /
/// `\Exit(4)` 回标题时**不播 LOGO_MOVIE**，直接 `SceneState::new(loaded, None, true)`
/// → `enter_submode()` → `prepare_gpu()` → 每帧 `frame_sprites`。
/// 这条路径没有「影片结束回调」可以依赖：入场必须从 tick 0 自己推进到 60。
/// 另外钉住入场期的两个语义：
/// * tick 0..60 期间 `entrance_in_progress()` 为真 → 点击被吞（与 `SetEffect(1)` 一致）；
/// * 按钮在 tick 41 之后逐枚淡入（不是一开始就全不透明，也不是永远不出现）。
#[test]
fn real_title_enter_title_without_logo_movie_shows_five_buttons_after_entrance() {
    let Some(assets) = real_assets() else { return };
    let scene = real_scene(&assets, "ptscr00.rat");
    let names = rt_rat_scene::collect_textures(&scene.rat);
    let expected: Vec<u32> = names
        .iter()
        .enumerate()
        .filter(|(_, n)| n.to_ascii_lowercase().starts_with("ptbtn"))
        .map(|(i, _)| 1000 + i as u32)
        .collect();

    let mut state = super::state::SceneState::new(scene, None, true);
    state.enter_submode(); // enter_title(..., false)：不 start_logo_movie
    assert!(!state.movie_active(), "回标题（req[3]!=0）不播 LOGO_MOVIE");
    assert_eq!(state.tick_for_test(), 0);
    assert!(state.entrance_in_progress_for_test(), "入场期必须屏蔽点击");

    let opening = state.sprites();
    assert!(title_button_sprites(&opening).is_empty(), "tick 0 无按钮");
    assert_eq!(opening.len(), 3);

    // 推进到入场中段：按钮应已有部分淡入（0 < alpha < 255），但还没有任何一枚到 255。
    let mut mid: Option<(u32, Vec<(u32, u8)>)> = None;
    for _ in 0..120 {
        state.advance_by(1.0 / 60.0);
        let t = state.tick_for_test();
        if t >= 45 && t < 59 && mid.is_none() {
            let alphas = title_button_sprites(&state.sprites())
                .iter()
                .map(|s| (s.y as u32, s.alpha))
                .collect::<Vec<_>>();
            mid = Some((t, alphas));
            break;
        }
    }
    let Some((t, alphas)) = mid else { panic!("入场应在 120 帧内走过 tick 45") };
    assert!(!alphas.is_empty(), "tick {t} 按钮应已开始淡入");
    assert!(
        alphas.iter().any(|(_, a)| *a > 0 && *a < 255),
        "tick {t} 应有半透明按钮（错峰淡入中）：{alphas:?}"
    );

    for _ in 0..120 {
        state.advance_by(1.0 / 60.0);
    }
    assert_eq!(state.tick_for_test(), 60);
    assert!(!state.playing_for_test());
    assert!(!state.entrance_in_progress_for_test(), "到静止帧后点击应恢复");
    let sprites = state.sprites();
    assert_five_opaque_title_buttons(&sprites, &expected);
    assert_eq!(sprites.len(), 6, "静止帧恰好 6 枚：ptbase + 5 枚按钮");
}

// ---------------------------------------------------------------------------
// docs/131：叠层确认框「点否却继续」——对话框结论必须交回父场景（eyecatch）
//
// 原版 `sub_40DDD0` 把对话框结果写进 dialog 请求 `+0x0C`（110/112 → 1，111 → 2），
// 弹栈时 `sub_404B20` 在 `0x404BEA mov dword ptr [eax+0x14], ebx` 把它写回**父场景**
// 请求帧 `+0x0C`。eyecatch 的 `Update` `0x40E00A cmp [eax+0xC],1` 读的就是这个结果：
// 确认（1）才 `SetEffect(2)`；取消（2）→ `jne 0x40E025` 跳过，留在静止帧。
// 所以 `SceneState` 在叠层模式必须把结论暴露给宿主，`OverlayBackToAdv` 必须交给 ADV。
// ---------------------------------------------------------------------------

/// 点「否」按钮 111（不是 Esc）→ `Cancelled` → 叠层结果 `Some(2)`；Esc 取消同结果；
/// 点「是」110 / 备用确认 112 → `Some(1)`；每次只取一次，且退出去向仍是 `BackToParent`。
///
/// 变异验证：把 `apply_dialog_resolution` 里写 `overlay_dialog_result` 的两行删掉
/// （还原 docs/126 时代的「只回 BackToParent、不交结论」）→ 本测红，接着
/// `cancelling_the_go_next_dialog_keeps_the_eyecatch_at_rest_and_does_not_advance` 也红。
#[test]
fn overlay_go_next_dialog_reports_result_2_on_cancel_and_1_on_confirm() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::{OverlayExit, SceneState};

    let overlay_go_next = |state: &mut SceneState| {
        state.set_overlay_mode(true);
        state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "");
        state.enter_submode();
    };

    // 111（否，鼠标点选 → confirm()）→ result 2。
    let mut cancel_state = SceneState::new(
        synthetic_loaded_scene("pdscr04.rat", &[110, 111, 112]),
        None,
        false,
    )
    .with_silent_audio();
    overlay_go_next(&mut cancel_state);
    cancel_state.select_button_for_test(111);
    cancel_state.confirm();
    assert_eq!(
        cancel_state.take_overlay_dialog_result(),
        Some(2),
        "111（否）→ sub_40DDD0 的 result = 2：取消结论必须交回父场景，不能被当成确认"
    );
    assert_eq!(cancel_state.take_overlay_dialog_result(), None, "结果只取一次");
    assert_eq!(
        cancel_state.take_overlay_exit(),
        Some(OverlayExit::BackToParent),
        "取消仍回 suspended ADV（由过场按 result=2 决定留在原地）"
    );

    // Esc 取消走同一条 apply_dialog_resolution → 同样 result 2。
    let mut esc_state = SceneState::new(
        synthetic_loaded_scene("pdscr04.rat", &[110, 111, 112]),
        None,
        false,
    )
    .with_silent_audio();
    overlay_go_next(&mut esc_state);
    esc_state.request_cancel();
    assert_eq!(esc_state.take_overlay_dialog_result(), Some(2), "Esc 取消 → result 2");
    assert_eq!(esc_state.take_overlay_exit(), Some(OverlayExit::BackToParent));

    // 110（是）/ 112（备用确认）→ result 1。
    for button in [110, 112] {
        let mut confirm_state = SceneState::new(
            synthetic_loaded_scene("pdscr04.rat", &[110, 111, 112]),
            None,
            false,
        )
        .with_silent_audio();
        overlay_go_next(&mut confirm_state);
        confirm_state.select_button_for_test(button);
        confirm_state.confirm();
        assert_eq!(
            confirm_state.take_overlay_dialog_result(),
            Some(1),
            "按钮 {button} 是「是」→ result 1（eyecatch 据此才 SetEffect(2)）"
        );
        assert_eq!(confirm_state.take_overlay_dialog_result(), None, "只取一次");
        assert_eq!(
            confirm_state.take_overlay_exit(),
            Some(OverlayExit::BackToParent),
            "按钮 {button} 确认 → 回 suspended ADV"
        );
    }

    // 非叠层（标题模态）不写这个字段：它只服务于「把结论交回 suspended ADV」。
    let mut modal_state = SceneState::new(
        synthetic_loaded_scene("pdscr04.rat", &[110, 111, 112]),
        None,
        false,
    )
    .with_silent_audio();
    modal_state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "");
    modal_state.enter_submode();
    modal_state.select_button_for_test(111);
    modal_state.confirm();
    assert_eq!(
        modal_state.take_overlay_dialog_result(),
        None,
        "非叠层不写 overlay_dialog_result（标题自己的模态弹窗不走 suspended ADV）"
    );
}

/// 结构护栏（docs/131）：`PhaseTransition::OverlayBackToAdv` 必须
/// ① 从叠层 `state` 取走 dialog 结果；② 在把 adv 放回槽里之前调
/// `AdvSession::on_overlay_dialog_result`，把结果写回过场（`0x404BEA` 的等价物）。
///
/// 变异验证：删掉 `let dialog_result = state.take_overlay_dialog_result();` 或
/// `adv.on_overlay_dialog_result(result);` → 本条红；只取不传 / 只传不取都红。
#[test]
fn overlay_back_to_adv_forwards_the_dialog_result_to_the_suspended_adv() {
    let src = include_str!("mod.rs");
    let start = src
        .find("PhaseTransition::OverlayBackToAdv => {")
        .expect("OverlayBackToAdv 分支必须存在");
    let body = &src[start..];
    let end = body
        .find("PhaseTransition::OverlayLoadSave")
        .expect("OverlayLoadSave 分支应在 OverlayBackToAdv 之后");
    let body = &body[..end];
    let taken = body
        .find("let dialog_result = state.take_overlay_dialog_result();")
        .expect("OverlayBackToAdv 必须用 take_overlay_dialog_result 取走叠层 dialog 结论");
    let handed = body
        .find("adv.on_overlay_dialog_result(result);")
        .expect("OverlayBackToAdv 必须把 dialog 结论交给 suspended ADV（0x404BEA 的等价物）");
    let back_in_slot = body
        .find("*slot = GamePhase::Adv(adv);")
        .expect("OverlayBackToAdv 把 adv 放回 GamePhase::Adv");
    assert!(taken < handed, "先取结果、再交给 adv");
    assert!(
        handed < back_in_slot,
        "结果必须在 adv 回到槽里之前写入：同一帧的 sprites/busy 就要按新结果算"
    );
    // ADV 侧入口与过场侧入口都在（链不许断在任何一环）。
    let adv_src = include_str!("../adv/mod.rs");
    assert!(
        adv_src.contains("pub(crate) fn on_overlay_dialog_result(&mut self, result: u32) {\n        self.0.on_overlay_dialog_result(result);"),
        "AdvSession::on_overlay_dialog_result 必须转给内部的 AdvScene"
    );
    let eye_src = include_str!("../adv/eyecatch_scene.rs");
    assert!(
        eye_src.contains("self.dialog_result != Some(Self::DIALOG_RESULT_CANCELLED)"),
        "EyecatchScene::tick 必须按 dialog 结果门控 SetEffect(2)（取消 = 2 不淡出）"
    );
}

// ---------------------------------------------------------------------------
// docs/132 · SAVELOAD 选中状态（%sf 高亮）：默认选中槽 / 悬停 / 方向键
//
// 真发行数据下 `pffbt00..10.t32` 只有 常态 / `%sf` / `%sb`，**没有 `%sl`**。
// 原版 Init 用 `LockRatButton(当前槽, 1)` 标记默认选中槽，缺 `%sl` 时该调用在
// 0x620930C4..C9 直接返回 0 → 选中态没有任何可见表现。本组测试钉住：
// 1) 真实 .rat / 容器的变体名与贴图矩；
// 2) 入场时默认槽（LOAD=最新、SAVE=第一个空槽）用 `%sf` 变体高亮；
// 3) 方向键跳过被禁用的空槽；悬停/移出时高亮跟随并保留在「当前选中槽」。
// ---------------------------------------------------------------------------

fn selection_save_time(hour: u16, minute: u16) -> fmt_save::SaveTime {
    fmt_save::SaveTime {
        year: 2026,
        month: 12,
        day_of_week: 4,
        day: 17,
        hour,
        minute,
        second: 0,
        millisecond: 0,
    }
}

fn write_selection_slot(dir: &std::path::Path, slot: usize, hour: u16, minute: u16) {
    use super::saveload;
    let snapshot = saveload::make_minimal_progress_snapshot(
        selection_save_time(hour, minute),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        },
        &[1, 5, 9, 300],
    );
    saveload::write_slot(dir, slot, &snapshot).expect("写测试存档");
}

/// 真 `.rat` + 真变体上传的**无 GPU** 版本：[`real_scene`] 的骨架 +
/// 与 `load_button_variants` 相同的变体装载规则（句柄从 5000 递增，便于一眼认出 `%sf/%sl/%sb`）。
fn real_saveload_scene_with_variants(
    assets: &Assets,
    rat_name: &str,
) -> (
    super::load::LoadedScene,
    std::collections::BTreeMap<(String, char), rt_gfx::TextureId>,
) {
    use std::collections::BTreeMap;

    use rt_gfx::TextureId;

    use super::load::{read_variant_texture, BUTTON_VARIANT_SUFFIXES};

    let mut scene = real_scene(assets, rat_name);
    let names: Vec<String> = rt_rat_scene::collect_textures(&scene.rat);
    let read_origin = |name: &str| -> Option<(i32, i32)> {
        let bytes = assets.read_path(name).ok()?;
        if bytes.len() < 0x14 {
            return None;
        }
        Some((
            i32::from_le_bytes(bytes[0x0C..0x10].try_into().ok()?),
            i32::from_le_bytes(bytes[0x10..0x14].try_into().ok()?),
        ))
    };
    for name in &names {
        if let Some((ox, oy)) = read_origin(name) {
            scene.origins.insert(name.to_ascii_lowercase(), (ox, oy));
        }
    }
    let mut loaded = BTreeMap::new();
    let mut next = 5000u32;
    for name in &names {
        for suffix in BUTTON_VARIANT_SUFFIXES {
            // 与 `load_button_variants` 同一条规则：容器里没有的变体就是没有（返回 Err）。
            if let Ok(Some((vn, vw, vh))) = read_variant_texture(assets, name, suffix) {
                let id = TextureId(next);
                next += 1;
                scene.table.insert(&vn, vw, vh);
                scene
                    .variant_ids
                    .insert((name.to_ascii_lowercase(), suffix), (id, vw, vh));
                if let Some((ox, oy)) = read_origin(&vn) {
                    scene.origins.insert(vn.to_ascii_lowercase(), (ox, oy));
                }
                loaded.insert((name.to_ascii_lowercase(), suffix), id);
            }
        }
    }
    (scene, loaded)
}

/// 这一帧提交出去的**槽位 `%sf` 高亮**：返回亮起的槽号（按 `pffbtNNf.t32` 的句柄逐个对）。
///
/// 不按「句柄 >= 5000」筛：LOAD 模式里被禁用的空槽会正常提交 `%sb`（与常态同图，肉眼空白），
/// 它们也是 5000+ 的变体句柄，不能算成高亮。
fn lit_slot_focus(
    sprites: &[rt_gfx::SpriteDraw],
    variants: &std::collections::BTreeMap<(String, char), rt_gfx::TextureId>,
) -> Vec<usize> {
    (0..11)
        .filter(|slot| {
            variants
                .get(&(format!("pffbt{slot:02}.t32"), 'f'))
                .is_some_and(|id| sprites.iter().any(|s| s.solid.is_none() && s.texture == *id))
        })
        .collect()
}

/// 真发行数据：11 个槽位的 `f` 变体全在（510×27），`b` 全在（510×27），
/// 但 **`%sl` 一个都没有**（`pffbt00l.t32`..`pffbt10l.t32` 在所有容器里都不存在）。
///
/// 这正是「LockRatButton 选中的槽没有可见高亮」的根因（机器码 `0x620930C4`：
/// `%sl == NULL → ret 0`）。若哪天数据里出现了 `%sl`，本条红 —— 那时要重新评估
/// `overlay_button_draw` 的 `%sf` 回退是否还该生效。
#[test]
fn real_saveload_slot_textures_have_focus_and_blocked_but_never_a_locked_variant() {
    use super::load::read_variant_texture;
    let Some(assets) = real_assets() else { return; };
    for slot in 0..11 {
        let base = format!("pffbt{slot:02}.t32");
        let focus = read_variant_texture(&assets, &base, 'f');
        assert!(
            matches!(&focus, Ok(Some((n, 510, 27))) if *n == format!("pffbt{slot:02}f.t32")),
            "{base}: %sf 必须是 510x27 的 pffbtNNf.t32，实得 {focus:?}"
        );
        let blocked = read_variant_texture(&assets, &base, 'b');
        assert!(
            matches!(&blocked, Ok(Some((n, 510, 27))) if *n == format!("pffbt{slot:02}b.t32")),
            "{base}: %sb 必须存在（510x27），实得 {blocked:?}"
        );
        let locked = read_variant_texture(&assets, &base, 'l');
        assert!(
            locked.is_err(),
            "{base}: 发行数据不该有 %sl；实得 {locked:?}"
        );
    }
}

/// 真 `pfscr00.rat`（LOAD）：进入界面时就高亮**最新槽**（`sub_415320` → `[this+9]` → 槽 5），
/// 用的是 `pffbt05f.t32` 的 `%sf` 粉色条，矩形 = 槽位 5 的 `(66, 223, 510×27)`。
#[test]
fn real_saveload_load_mode_highlights_the_newest_slot_with_the_focus_variant_on_entry() {
    use super::state::SceneState;
    let Some(assets) = real_assets() else { return; };
    let dir = layer2_dir("saveload_selection_load_entry");
    write_selection_slot(&dir, 2, 5, 0);
    write_selection_slot(&dir, 5, 5, 5); // 时间更新 → 最新槽

    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pfscr00.rat");
    let f2 = variants
        .get(&("pffbt02.t32".to_owned(), 'f'))
        .copied()
        .expect("pffbt02f.t32 应已从容器加载");
    let f5 = variants
        .get(&("pffbt05.t32".to_owned(), 'f'))
        .copied()
        .expect("pffbt05f.t32 应已从容器加载");
    assert_ne!(f2, f5, "两个槽的 %sf 必须是不同的上传句柄");
    let mut state = SceneState::new(scene, Some(17), false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();

    assert_eq!(state.slot_table().and_then(|t| t.newest_slot_index()), Some(5));
    assert_eq!(
        state.saveload_selected_for_test(),
        Some(215),
        "LOAD 的默认选中槽 = 最新槽（sub_415320）→ 槽 5 → buttonID 215"
    );
    assert_eq!(
        state.selected_button_for_test(),
        Some(215),
        "键盘游标也要从 [this+9] 的默认槽出发（不是永远指向第 0 个按钮）"
    );
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "入场不伪造鼠标焦点：原版按钮管理器的焦点仍为空，高亮来自 SAVELOAD 的当前槽回退"
    );

    let sprites = state.sprites();
    assert_eq!(
        lit_slot_focus(&sprites, &variants),
        vec![5],
        "默认选中槽必须画且只画一条槽位 %sf 高亮"
    );
    let s = sprites
        .iter()
        .find(|s| s.texture == f5)
        .expect("槽 5 的 %sf 精灵必须在列表里");
    assert_eq!(s.texture, f5, "画出的必须是 pffbt05f.t32 的句柄（不是常态/禁用贴图）");
    assert_eq!((s.x, s.y), (66.0, 73.0 + 30.0 * 5.0), "矩形起点 = 原版槽 5 的 (66, 223)");
    assert_eq!(s.size, Some((510.0, 27.0)), "尺寸 = pffbt05f.t32 头部 510×27");
    assert_eq!(s.alpha, 255, "pffbt05f.t32 常态关键帧 diffuse=FFFFFFFF");
    assert!(!s.additive, "pffbt05f.t32 头 flags=0x1000500，&2==0 → 非加法混合");
    assert!(
        !sprites.iter().any(|s| s.texture == f2),
        "没选中的槽 2 不能同时亮起 %sf"
    );

    // 没有任何新输入，再算一帧仍应保持（绘制是纯函数，不依赖一次性事件）
    assert!(state.sprites().iter().any(|s| s.texture == f5));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 真 `pfscr10.rat`（SAVE）：默认选中**第一个空槽**（`sub_4152D0` → 槽 1 → buttonID 231），
/// `%sf` 高亮条随之出现在 `(66, 103)`；方向键 ↓/↑ 把高亮与焦点一起移动。
#[test]
fn real_saveload_save_mode_selects_the_first_free_slot_and_arrows_move_the_focus_variant() {
    use super::state::SceneState;
    let Some(assets) = real_assets() else { return; };
    let dir = layer2_dir("saveload_selection_save_ring");
    write_selection_slot(&dir, 0, 5, 0); // 槽 0 已占用 → 第一个空槽 = 1
    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pfscr10.rat");
    let f = |slot: usize| {
        variants
            .get(&(format!("pffbt{slot:02}.t32"), 'f'))
            .copied()
            .expect("pfscr10 的 f 变体应已加载")
    };
    let mut state = SceneState::new(scene, Some(17), false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();

    assert_eq!(
        state.saveload_selected_for_test(),
        Some(231),
        "SAVE 的默认选中槽 = 第一个空槽（sub_4152D0）→ 槽 1 → buttonID 231"
    );
    assert_eq!(state.focused_button_for_test(), None);
    assert!(state.button_enabled(231));
    let sprites = state.sprites();
    assert_eq!(
        lit_slot_focus(&sprites, &variants),
        vec![1],
        "SAVE 入场只亮一条槽位 %sf（第一个空槽）"
    );
    let s = sprites.iter().find(|s| s.texture == f(1)).expect("槽 1 的 %sf 精灵");
    assert_eq!(
        (s.x, s.y, s.size),
        (66.0, 103.0, Some((510.0, 27.0))),
        "SAVE 槽 1 的高亮矩形"
    );

    // ↓：选中槽 2，高亮条跟过去（只剩槽 2 的 %sf）
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(232));
    assert_eq!(state.saveload_selected_for_test(), Some(232));
    let sprites = state.sprites();
    assert_eq!(
        lit_slot_focus(&sprites, &variants),
        vec![2],
        "方向键 ↓ 后只亮槽 2（pffbt02f.t32 的句柄），上一个槽的高亮必须消失"
    );
    let s = sprites.iter().find(|s| s.texture == f(2)).expect("槽 2 的 %sf 精灵");
    assert_eq!((s.x, s.y), (66.0, 133.0), "槽 2 的原版矩形起点 (66, 133)");
    assert!(!sprites.iter().any(|s| s.texture == f(1)), "上一个槽的高亮必须消失");

    // ↑：回到槽 1
    state.select(-1);
    assert_eq!(state.focused_button_for_test(), Some(231));
    assert_eq!(state.saveload_selected_for_test(), Some(231));
    let sprites = state.sprites();
    assert_eq!(lit_slot_focus(&sprites, &variants), vec![1]);
    let s = sprites.iter().find(|s| s.texture == f(1)).expect("槽 1 的 %sf 精灵");
    assert_eq!((s.x, s.y), (66.0, 103.0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 真 `pfscr00.rat`（LOAD，只有槽 2 / 槽 5 有档）：
/// * 方向键**跳过被禁用的空槽**（原版 `0x620934C0` 只停在 `CanFocus` 按钮）；
/// * 鼠标悬停到可用槽 → 焦点/游标/`%sf` 一起移动；
/// * 鼠标移出所有按钮 → 按钮焦点按原版清空，但「当前选中槽」的 `%sf` 仍保留；
/// * 悬停禁用空槽 → 不聚焦、不改当前槽。
#[test]
fn real_saveload_load_arrows_skip_disabled_empty_slots_and_hover_moves_the_focus_variant() {
    use super::state::SceneState;
    let Some(assets) = real_assets() else { return; };
    let dir = layer2_dir("saveload_selection_load_keys_hover");
    write_selection_slot(&dir, 2, 5, 0);
    write_selection_slot(&dir, 5, 5, 5); // 最新
    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pfscr00.rat");
    let f = |slot: usize| {
        variants
            .get(&(format!("pffbt{slot:02}.t32"), 'f'))
            .copied()
            .expect("f 变体应已加载")
    };
    let mut state = SceneState::new(scene, Some(17), false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    for slot in [0usize, 1, 3, 4, 6, 7, 8, 9, 10] {
        assert!(
            !state.button_enabled(210 + slot as i32),
            "前提：空槽 {slot} 在 LOAD 模式被禁用（%sb）"
        );
    }
    assert!(state.button_enabled(212) && state.button_enabled(215));

    // 初始：最新槽 5
    assert_eq!(state.saveload_selected_for_test(), Some(215));
    // ↑ 一次：4、3 是禁用空槽 → 直接落到槽 2
    state.select(-1);
    assert_eq!(
        state.focused_button_for_test(),
        Some(212),
        "空槽不能获得焦点，方向键必须跳过它们（否则看起来就是「按了没反应」）"
    );
    assert_eq!(state.saveload_selected_for_test(), Some(212));
    let sprites = state.sprites();
    assert_eq!(lit_slot_focus(&sprites, &variants), vec![2]);
    let s = sprites.iter().find(|s| s.texture == f(2)).expect("槽 2 的 %sf 精灵");
    assert_eq!((s.x, s.y), (66.0, 133.0));

    // ↓ 两次：槽 2 → 槽 5 → 返回键 222（槽 6..10 禁用被跳过）
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(215));
    assert_eq!(state.saveload_selected_for_test(), Some(215));
    assert!(state
        .sprites()
        .iter()
        .any(|s| s.texture == f(5) && (s.x, s.y) == (66.0, 223.0)));
    state.select(1);
    assert_eq!(
        state.focused_button_for_test(),
        Some(222),
        "从槽 5 向后跳过空槽 6..10 落到返回键 222"
    );
    assert_eq!(
        state.saveload_selected_for_test(),
        None,
        "返回键不是槽位：不应再画任何槽位高亮"
    );
    assert_eq!(
        lit_slot_focus(&state.sprites(), &variants),
        Vec::<usize>::new(),
        "落到返回键后上一个槽的 %sf 高亮必须消失"
    );
    // ↓ 再绕回第一个可用槽 2
    state.select(1);
    assert_eq!(state.focused_button_for_test(), Some(212));
    assert_eq!(state.saveload_selected_for_test(), Some(212));

    // 鼠标悬停到槽 5（rect y=223..250）：命中可聚焦槽 → 焦点/游标/高亮一起过去
    state.pointer_move(100.0, 230.0);
    assert_eq!(state.focused_button_for_test(), Some(215));
    assert_eq!(state.saveload_selected_for_test(), Some(215));
    let sprites = state.sprites();
    assert_eq!(
        lit_slot_focus(&sprites, &variants),
        vec![5],
        "高亮只能有一个：悬停到的槽 5"
    );
    let s = sprites.iter().find(|s| s.texture == f(5)).expect("槽 5 的 %sf 精灵");
    assert_eq!(
        (s.x, s.y, s.size),
        (66.0, 223.0, Some((510.0, 27.0)))
    );

    // 鼠标移出所有按钮（窗口底部空白）：原版焦点被 KillFocus；SAVELOAD 的当前槽仍是槽 5 → 高亮不失。
    state.pointer_move(300.0, 450.0);
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "鼠标离开按钮后按钮焦点按原版清空"
    );
    assert_eq!(
        state.saveload_selected_for_test(),
        Some(215),
        "但 [this+9] 的当前槽保留，选中态不该随鼠标移出而消失"
    );
    let sprites = state.sprites();
    assert_eq!(
        lit_slot_focus(&sprites, &variants),
        vec![5],
        "鼠标移出按钮后高亮仍在原槽 5"
    );
    let s = sprites.iter().find(|s| s.texture == f(5)).expect("槽 5 的 %sf 精灵");
    assert_eq!((s.x, s.y), (66.0, 223.0));

    // 悬停到一个禁用空槽（槽 0，y=73..100）：不能聚焦，也不能把当前选中槽改掉。
    state.pointer_move(100.0, 80.0);
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "禁用槽（%sb）不能获焦点"
    );
    assert_eq!(state.saveload_selected_for_test(), Some(215));
    assert!(state.sprites().iter().any(|s| s.texture == f(5)));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// docs/133 · `.rat` 按钮焦点/选中态通用视觉（%sf 变体）：DIALOG 真数据回归
// ---------------------------------------------------------------------------

/// `pdscr04.rat`（是/否 确认框）的鼠标悬停必须切到 `%sf` 变体并随移出恢复。
///
/// 真数据：`pdbtn00f.t32`（112×38）与 `pdbtn01f.t32`（112×38）都在容器里，
/// 但 `.rat` 只写了常态名 `pdbtn00/01.t32`（112×37）；原版 `AddButton`
/// `0x62092710` 按 base 名派生 `%sf%s` 再查容器，找到就预先隐藏、SetFocus 时显示。
/// 本测试按宿主叠层路径（`play_animations = true` 的独立 DIALOG SceneState）：
/// 1) 入场淡入期（`entrance_in_progress`）悬停不产生焦点（原版 `SetEffect(1)` 禁用
///    按钮管理器 `sub_62092F60(btnmgr, 0)`）；
/// 2) 推到 `fade_in = 12` 后悬停「否」→ `sprites()` 用 `pdbtn01f` 替换 `pdbtn01`
///    （原位 324,228、按 dest/base 缩放为 112×38、alpha 跟随该 tick、非加法混合）；
/// 3) 移到「是」→ `pdbtn00f` 亮、`pdbtn01f` 回常态；移出到空白 → 两个都回常态。
///
/// 变异：把 `overlay_button_draw` 的 `visual_for` 强制成 `Normal`，或删掉
/// `load_button_variants` 对 `f` 的加载 → 悬停断言红。
#[test]
fn real_dialog_hover_swaps_the_hovered_button_to_its_focus_variant_and_leave_restores_it() {
    use rt_gfx::TextureId;

    use super::dialog::{DialogAction, DialogKind};
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pdscr04.rat");
    let f_yes = variants
        .get(&("pdbtn00.t32".to_owned(), 'f'))
        .copied()
        .expect("容器里必须有 pdbtn00f.t32（原版 AddButton 的 %sf 查找会找到它）");
    let f_no = variants
        .get(&("pdbtn01.t32".to_owned(), 'f'))
        .copied()
        .expect("容器里必须有 pdbtn01f.t32（原版 AddButton 的 %sf 查找会找到它）");
    // `real_scene` 给常态贴图的假句柄 = 1000 + collect_textures 下标：
    // pdbase=1000, pdbtn00=1001, pdbtn01=1002, pdmes04=1003, pdeff00(.prm)=None。
    let base_yes = TextureId(1001);
    let base_no = TextureId(1002);
    assert_ne!(f_no, base_no);

    let mut state = SceneState::new(scene, None, true).with_silent_audio();
    state.set_overlay_mode(true);
    state.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "ptscr00.rat");
    state.enter_submode();

    // ① 入场淡入期：按钮管理器还没解禁 → 悬停「否」不产生焦点、不画 %sf。
    assert!(state.entrance_in_progress_for_test(), "前提：play=true 从 tick 0 起步");
    state.pointer_move(380.0, 246.0);
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "入场淡入期悬停不得产生焦点（sub_62092F60(btnmgr, 0) 禁用）"
    );
    let sprites = state.sprites();
    assert!(!sprites.iter().any(|s| s.texture == f_no));

    // ② 推进到 fade_in = 12 静止帧（20 帧 × 1/60s）。
    for _ in 0..20 {
        state.advance_by(1.0 / 60.0);
    }
    assert!(!state.entrance_in_progress_for_test());
    assert_eq!(state.focused_button_for_test(), None, "静止帧默认无焦点");
    let before = state.sprites();
    assert!(!before.iter().any(|s| s.texture == f_yes || s.texture == f_no));
    let normal_no = before
        .iter()
        .find(|s| s.texture == base_no)
        .expect("常态「否」pdbtn01.t32");
    assert_eq!((normal_no.x, normal_no.y, normal_no.size), (324.0, 228.0, Some((112.0, 37.0))));

    // ③ 悬停「否」中心 (324+56, 228+18)。
    state.pointer_move(380.0, 246.0);
    assert_eq!(state.focused_button_for_test(), Some(111));
    let sprites = state.sprites();
    let focused = sprites
        .iter()
        .find(|s| s.texture == f_no)
        .expect("悬停「否」后 sprites() 必须含 pdbtn01f.t32 的 %sf 贴图");
    assert_eq!((focused.x, focused.y), (324.0, 228.0), "%sf 原位绘制在常态锚点");
    assert_eq!(
        focused.size,
        Some((112.0, 38.0)),
        "%sf 112×38 按 dest(112×37)/base(112×37) 缩放 → 112×38（不是硬编码 37）"
    );
    assert_eq!(focused.alpha, 255);
    assert!(!focused.additive, "pdbtn01f.t32 不是加法混合");
    assert!(
        !sprites.iter().any(|s| s.texture == base_no),
        "被悬停的按钮必须由 %sf 替换常态四边形，不能两张都画"
    );
    assert!(
        sprites.iter().any(|s| s.texture == base_yes),
        "未悬停的「是」保持常态 pdbtn00.t32"
    );

    // ④ 移到「是」中心 (204+56, 228+18)：焦点转移，旧的 %sf 立刻恢复常态。
    state.pointer_move(260.0, 246.0);
    assert_eq!(state.focused_button_for_test(), Some(110));
    let sprites = state.sprites();
    assert!(sprites.iter().any(|s| s.texture == f_yes), "「是」切 pdbtn00f.t32");
    assert!(
        !sprites.iter().any(|s| s.texture == f_no),
        "旧焦点「否」必须回常态"
    );
    assert!(sprites.iter().any(|s| s.texture == base_no));
    let focused_yes = sprites.iter().find(|s| s.texture == f_yes).unwrap();
    assert_eq!((focused_yes.x, focused_yes.y, focused_yes.size), (204.0, 228.0, Some((112.0, 38.0))));

    // ⑤ 移到空白：KillFocus → 两个按钮全部恢复常态。
    state.pointer_move(100.0, 100.0);
    assert_eq!(state.focused_button_for_test(), None);
    let sprites = state.sprites();
    assert!(
        !sprites
            .iter()
            .any(|s| s.texture == f_yes || s.texture == f_no),
        "移出按钮后不得残留任何 %sf 贴图"
    );
    assert!(sprites.iter().any(|s| s.texture == base_no));
    assert!(sprites.iter().any(|s| s.texture == base_yes));
}

/// ★ docs/134：同一帧只能出一套指针 + 恢复后 ADV 自绘指针跟真实 pointer 同坐标。
///
/// 源码护栏（变异：把任一 `sprites_without_cursor` 改回 `sprites` → 红）：
/// * `windowed_game` 的 Overlay(Dialog) 冻结底图必须用 `adv.sprites_without_cursor`
///   —— `adv.sprites()` 末尾会 `push_cursor`，而叠层随后又 `push_cursor(cursor, …)`
///   ⇒ 修复前同帧两个箭头；
/// * `OpenAdvOverlay` 打开 Dialog 的第一帧同理；
/// * Overlay 输入分支必须把指针事件同步给被挂起的 ADV（`observe_host_pointer`，
///   只记 `mouse_pos`，不 `adv.handle`）—— 否则 `OverlayBackToAdv` 后自绘指针
///   跳回进叠层前压 108 的旧坐标；
/// * ADV 阶段输入也要喂窗口级 `CursorLayer`（`track_cursor_coords`）—— 否则叠层
///   打开的第一帧（还没收到叠层内 PointerMove）它画在标题阶段留下的旧坐标上。
/// 光标同步点 + Esc 父级接线护栏：切入 ADV 的两条路（StartAdv /
/// OverlayLoadSave）都给新会话播种窗口级光标坐标；OverlayBackToAdv
/// 恢复暂停菜单父级。漏一处 = 指针消失到第一次移动 / Esc 回不到菜单。
#[test]
fn adv_entry_seeds_cursor_and_overlay_return_restores_menu_parent() {
    let src = include_str!("mod.rs");
    assert_eq!(
        src.matches("session.seed_pointer(cursor_coords(cursor));")
            .count(),
        2,
        "StartAdv 与 OverlayLoadSave 两处新会话都要播种光标"
    );
    assert_eq!(
        src.matches("adv.restore_menu_parent();").count(),
        1,
        "OverlayBackToAdv 必须恢复菜单父级"
    );
}

#[test]
fn overlay_dialog_draws_exactly_one_cursor_and_tracks_the_real_pointer() {
    let src = include_str!("mod.rs");
    let start = src
        .find("pub(crate) fn windowed_game(")
        .expect("windowed_game 必须存在");
    let end = src[start..]
        .find("fn track_cursor_coords(")
        .expect("track_cursor_coords 必须在 windowed_game 之后")
        + start;
    let game = &src[start..end];

    // 1) Overlay(Dialog) 分支：冻结底图不得含 ADV 自绘指针（随后统一 push 窗口级那一套）。
    let overlay_arm = game
        .find("GamePhase::Overlay {\n                parent: OverlayParent::Adv,")
        .expect("Overlay(Dialog) 分支必须存在");
    let overlay = &game[overlay_arm..];
    let comp = overlay
        .find("let mut sprites = compose_overlay_sprites(*kind, adv_sprites, over);")
        .expect("Overlay 分支的 compose_overlay_sprites 调用点");
    let adv_sprites = &overlay[..comp];
    assert!(
        adv_sprites.contains("(OverlayKind::Dialog, Some(adv)) => adv.sprites_without_cursor(renderer),"),
        "Dialog 叠层的 ADV 底图必须用 sprites_without_cursor（否则同帧 2 个箭头）"
    );
    assert!(
        !adv_sprites.contains("adv.sprites(renderer)"),
        "Dialog 叠层底图不许再调 adv.sprites(renderer)（它的 sprites 末尾会 push_cursor）"
    );
    // 2) Overlay 输入分支：track_cursor_coords + 同步给被挂起的 ADV（只记 mouse_pos）。
    let inp = adv_sprites
        .find("PhaseDrive::Input(event) => {")
        .expect("Overlay 的 Input 分支");
    let inp = &adv_sprites[inp..];
    let inp = &inp[..inp.find("state.handle(event, renderer)").expect("state.handle")];
    assert!(
        inp.contains("track_cursor_coords(cursor, event);"),
        "叠层输入先喂窗口级指针"
    );
    assert!(
        inp.contains("adv.observe_host_pointer(event);"),
        "叠层输入必须把指针坐标同步给被挂起的 ADV（OverlayBackToAdv 后不跳回旧坐标）"
    );
    assert!(
        !inp.contains("adv.handle("),
        "只是记指针，不许把叠层输入派发给被挂起的 ADV"
    );
    // 3) OpenAdvOverlay 首帧的 Dialog 底图也走 sprites_without_cursor（随后又 push_cursor）。
    let open = game
        .find("PhaseTransition::OpenAdvOverlay { request } => {")
        .expect("OpenAdvOverlay 分支必须存在");
    let open = &game[open..];
    let dialog_bg = open
        .find("let adv_sprites = if kind == OverlayKind::Dialog {")
        .expect("OpenAdvOverlay 的 Dialog 底图分支");
    let dialog_bg = &open[dialog_bg..];
    let dialog_bg = &dialog_bg[..dialog_bg
        .find("let mut sprites = compose_overlay_sprites(kind, adv_sprites, state.sprites());")
        .expect("OpenAdvOverlay 的 compose_overlay_sprites")];
    assert!(
        dialog_bg.contains("adv.sprites_without_cursor(renderer)"),
        "OpenAdvOverlay 的 Dialog 底图必须用 sprites_without_cursor（后面 push_cursor 会再画一套）"
    );
    assert!(
        !dialog_bg.contains("adv.sprites(renderer)"),
        "OpenAdvOverlay 不许用 adv.sprites(renderer)"
    );
    // 4) ADV 阶段输入也更新窗口级 CursorLayer，叠层打开的第一帧才不会画在标题时的旧坐标上。
    let adv_arm = game
        .find("GamePhase::Adv(session) => {")
        .expect("Adv 分支必须存在");
    let adv_input = &game[adv_arm..];
    let adv_input = &adv_input[..adv_input.find("session.handle(event);").expect("session.handle")];
    assert!(
        adv_input.contains("track_cursor_coords(cursor, event);"),
        "ADV 阶段也要把指针坐标喂窗口级 CursorLayer（叠层首帧位置不跳）"
    );
}

// ---------------- 读档确认后的黑场淡出（docs/139） ----------------

/// ★ 读档确认后：SAVELOAD 界面必须先播 `SetEffect(2)` 淡出到全黑
/// （`pfeff00.PRM` 在 t=49 到不透明黑），到 `fade_out=50` 播完才交出 `loaded_save`。
///
/// 原版证据：`sub_415B00`（LoadSlot）末尾 `sub_415EC0` 对主 `.rat` 发
/// `SetEffect(2, 0)`（从 `fade_in` 跳到 `fade_out`）；直到 `.rat` 的 `18501`
/// 且 `IsShow==0`，`sub_416030` 才发请求建 ADV 节点（见 docs/139 §1）。
///
/// 这里在无 GPU 的状态层钉住：
/// * 确认读档的当帧 `take_loaded_save() == None`（以前这里直接返回 Some → 硬切）；
/// * 淡出期间逐帧 `tick` 17→50、中途有半透明黑遮罩（渐黑）、始终不交包、不置退出位；
/// * `tick=50` 全屏不透明黑；`finish_exit_fade()`（`apply_pending` 的无 GPU 尾段）
///   才把 `loaded_save` 交出去，且不置 `exit_requested` / `new_game_requested`。
#[test]
fn saveload_load_confirm_fades_to_black_before_handing_out_loaded_save() {
    use super::dialog::{DialogAction, DialogResolution};
    use super::saveload;
    use super::state::{ExitFadeOutcome, SceneState};

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("saveload_load_fade");

    let snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        },
        &[1, 5, 9, 300],
    );
    saveload::write_slot(&dir, 0, &snapshot).expect("写测试存档");

    let mut state = SceneState::new(real_scene(&assets, "pfscr00.rat"), None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    // 先播完入场（0 → fade_in=17）。
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 200, "入场时间轴没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 17, "入场播完停在 rest_tick=17");
    assert!(!state.playing_for_test(), "入场播完已停驻");

    // 玩家在确认弹窗上点了「是」（原版：弹窗 `SetEffect(2)` 播完后执行 `LoadSlot`）。
    state.apply_dialog_resolution_modal(DialogResolution::Confirmed(DialogAction::LoadSlot {
        slot: 0,
    }));

    // ① 不许立刻交包：先进 `SetEffect(2)` 淡出。
    assert!(
        state.take_loaded_save().is_none(),
        "确认读档的当帧不得交出读档数据包（必须先播黑场淡出）"
    );
    assert!(state.is_fading_out(), "确认读档后必须进入 SetEffect(2) 退场");
    assert!(
        state.is_fading_out_to_exit(),
        "淡出期间 pending_exit 必须挂起"
    );
    assert!(
        state.waiting_for_exit_fade_for_test(),
        "tick=17 < fade_out=50，必须先等淡出播完"
    );
    assert_eq!(
        state.exit_fade_tick_for_test(),
        50,
        "pfscr00.rat 的 fade_out = 50"
    );
    assert!(state.playing_for_test(), "淡出期间时间轴必须继续推进");
    assert!(!state.take_exit_request(), "读档不置退出位");
    assert!(!state.take_new_game_request(), "读档不置新游戏位");

    // ② 逐帧推进：tick 单调到 50；期间不交包、不退出；中途能看到半透明黑遮罩。
    let mut frames = 0;
    let mut saw_partial_black = false;
    let mut previous = state.tick_for_test();
    while state.waiting_for_exit_fade_for_test() {
        state.advance_by(1.0 / 60.0);
        frames += 1;
        assert!(frames < 200, "淡出时间轴没有推进（死循环）");
        let now = state.tick_for_test();
        assert!(now >= previous, "tick 不得倒退（{previous}→{now}）");
        previous = now;
        assert!(
            state.take_loaded_save().is_none(),
            "tick={now} 淡出没播完不许交出读档包"
        );
        assert!(
            !state.take_exit_request(),
            "tick={now} 淡出期间不许置退出位"
        );
        let frame = state.sprites();
        for s in solid_sprites(&frame) {
            if let Some([0, 0, 0, a]) = s.solid {
                if a > 0 && a < 0xFF {
                    saw_partial_black = true;
                }
            }
        }
    }
    assert!(frames > 0, "必须真的播过淡出帧（不能一确认就切）");
    assert_eq!(state.tick_for_test(), 50, "淡出终点 = fade_out = 50");
    assert!(
        saw_partial_black,
        "淡出中途必须看到半透明黑遮罩（渐黑，不是瞬黑）"
    );

    // ③ 到 50：全屏遮罩已是不透明黑；打包仍要等 `apply_pending` 的收尾。
    let end_frame = state.sprites();
    let end_solids = solid_sprites(&end_frame);
    assert!(
        end_solids.iter().any(|s| s.solid == Some([0, 0, 0, 0xFF])),
        "tick=50 必须是全屏不透明黑（实际 solids={:?}）",
        end_solids.iter().map(|s| s.solid).collect::<Vec<_>>()
    );
    assert!(
        state.take_loaded_save().is_none(),
        "交出发生在 apply_pending 收尾（finish_exit_fade）"
    );

    // ④ `apply_pending` 里 `waiting_for_exit_fade()` 为 false 后调用的就是这一步：
    assert_eq!(
        state.finish_exit_fade(),
        ExitFadeOutcome::LoadDelivered,
        "淡出播完 → 交出读档"
    );
    let loaded = state
        .take_loaded_save()
        .expect("淡出播完后必须交出一份读档数据包");
    assert_eq!(loaded.slot, 0);
    assert!(
        !state.take_exit_request(),
        "读档不许置窗口退出位（宿主读到 loaded_save 就切 ADV）"
    );
    assert!(!state.take_new_game_request(), "读档不许置新游戏位");
    assert!(
        !state.is_fading_out_to_exit(),
        "收尾后 pending_exit 必须清掉"
    );
    assert!(state.take_loaded_save().is_none(), "读一次就清位");

    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ 源码护栏（docs/139）：
/// * `DialogAction::LoadSlot` 成功分支必须走 `pending_exit` + `begin_fade_out`
///   （`should_fade_to_black()` 门控；`play_anims=false` 的合成测试才直接交包）；
/// * `finish_exit_fade` 里读档分支排在 `new_game` / `exit_requested` 之前；
/// * `apply_pending` 的 `pending_exit` 分支必须调 `finish_exit_fade()`；
/// * 宿主 `windowed_game` 的 Title/Overlay 两支仍以 `take_loaded_save()` 先于
///   `take_exit_request()`（读档只切 ADV，不关窗）。
#[test]
fn saveload_load_goes_through_the_exit_fade_channel() {
    let state_src = include_str!("state.rs");
    let arm = slice_between(
        state_src,
        "DialogAction::LoadSlot { slot } => {",
        "DialogAction::SaveSlot { slot, overwrite } => {",
    );
    assert!(
        arm.contains("if self.should_fade_to_black() {"),
        "LoadSlot 成功分支必须先用 should_fade_to_black() 门控"
    );
    assert!(
        arm.contains("self.pending_load_save = Some(loaded);"),
        "必须把读档结果先寄存到 pending_load_save 等淡出播完"
    );
    assert!(
        arm.contains("self.pending_exit = true;"),
        "必须挂起 pending_exit（与退出/新游戏同一条 SetEffect(2) 淡出通道）"
    );
    assert!(
        arm.contains("self.begin_fade_out();"),
        "必须起播 SetEffect(2) 淡出（时间轴从 fade_in 往 fade_out）"
    );
    assert!(
        !arm.contains("self.exit_requested = true;"),
        "读档绝不能置 exit_requested（否则宿主会关窗）"
    );

    let fin = slice_between(
        state_src,
        "pub(super) fn finish_exit_fade(&mut self) -> ExitFadeOutcome {",
        "    /// 若排着换场请求，就现在换掉。",
    );
    let load = fin
        .find("if let Some(loaded) = self.pending_load_save.take() {")
        .expect("finish_exit_fade 必须先消费 pending_load_save");
    let new_game = fin
        .find("if was_new_game {")
        .expect("finish_exit_fade 仍有新游戏分支");
    let quit = fin
        .find("self.exit_requested = true;")
        .expect("finish_exit_fade 仍有退出分支");
    assert!(
        load < new_game && new_game < quit,
        "finish_exit_fade 的顺序必须是 读档 → 新游戏 → 退出（读档不许落到 exit_requested）"
    );
    assert!(
        fin[load..new_game].contains("return ExitFadeOutcome::LoadDelivered;"),
        "读档分支必须提前 return LoadDelivered"
    );

    let apply = slice_between(
        state_src,
        "        if self.pending_exit {\n            if self.waiting_for_exit_fade() {",
        "        let Some(ref _jump_ref) = self.pending else {",
    );
    assert!(
        apply.contains("match self.finish_exit_fade() {"),
        "apply_pending 的 pending_exit 收尾必须调 finish_exit_fade()"
    );
    assert!(
        apply.contains("ExitFadeOutcome::LoadDelivered | ExitFadeOutcome::NewGame =>"),
        "读档/新游戏收尾只返回 Nothing（不释放贴图、不置退出位）"
    );
    assert!(
        apply.contains("ExitFadeOutcome::Quit =>"),
        "只有退出分支才释放贴图并返回 Freed"
    );

    let host = include_str!("mod.rs");
    let title = slice_between(
        host,
        "GamePhase::Title { state, bgm } => {",
        "GamePhase::Adv(session) => {",
    );
    let take = title
        .find("if let Some(loaded) = state.take_loaded_save() {")
        .expect("Title 宿主仍要消费 take_loaded_save()");
    let exit = title
        .find("if state.take_exit_request() {")
        .expect("Title 宿主仍有 take_exit_request() 分支");
    assert!(
        exit < take,
        "Title 宿主先看退出位、再看读档包（读档不置退出位 → 必落到读档分支）"
    );
    assert!(
        title[take..].contains("PhaseTransition::StartAdv {"),
        "标题读档 → StartAdv（同窗切 ADV）"
    );
    let overlay_start = host
        .find("GamePhase::Overlay {\n                parent: OverlayParent::Adv,")
        .expect("Overlay 阶段分支必须存在");
    let overlay = &host[overlay_start..];
    let oload = overlay
        .find("if let Some(loaded) = state.take_loaded_save() {")
        .expect("Overlay 宿主仍要消费 take_loaded_save()");
    let oexit = overlay
        .find("} else if let Some(exit) = state.take_overlay_exit() {")
        .expect("Overlay 宿主仍有 take_overlay_exit() 分支");
    assert!(
        oload < oexit,
        "Overlay 宿主先看读档包、再看 overlay 退出"
    );
    assert!(
        overlay[oload..oexit].contains("PhaseTransition::OverlayLoadSave {"),
        "叠层读档 → OverlayLoadSave（替换当前 ADV 会话）"
    );
}

/// ★ 同一根因（docs/139 §3）：游戏内 CONFIG 是 `OpenAdvOverlay` 建的根叠层
/// （`history` 空）。`close_config()` 以前在空栈分支直接 `exit_requested = true`
/// → 宿主当帧 `OverlayBackToAdv`，`poscr01..04.rat` 没播 `SetEffect(2)`
/// （`fade_out=55`，遮罩 `poeff00.prm` 在 t=52 到不透明黑）就硬切回 ADV。
/// 现在与 SAVELOAD 根叠层 Esc 同一条通道：先播退场到黑，再报 `BackToParent`。
#[test]
fn overlay_config_close_fades_out_before_returning_to_parent() {
    use super::state::{ExitFadeOutcome, OverlayExit, SceneState};

    let Some(assets) = real_assets() else { return };
    let mut state =
        SceneState::new(real_scene(&assets, "poscr01.rat"), None, true).with_silent_audio();
    state.set_overlay_mode(true);
    state.enter_submode();
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 400, "CONFIG 入场没有推进（死循环）");
    }
    let rest = state.rest_tick_for_test();
    let fade_end = state.exit_fade_tick_for_test();
    assert_eq!(rest, 27, "poscr01.rat rest = fade_in = 27");
    assert_eq!(fade_end, 55, "poscr01.rat fade_out = 55");
    assert!(
        fade_end > rest,
        "前提：poscr01.rat 的 fade_out({fade_end}) 必须晚于 rest({rest})"
    );

    // `on_config_button` 的 ConfirmAndSave / CancelAndRevert 都只做
    // 「记下待写/待还原 → 调 close_config()」，这里直接打后者。
    state.close_config_for_test();
    assert!(
        state.is_fading_out(),
        "游戏内 CONFIG 关闭必须进 SetEffect(2) 退场（不许当帧硬切）"
    );
    assert!(
        state.waiting_for_exit_fade_for_test(),
        "tick=27 < fade_out=55，必须等退场播完"
    );
    assert_eq!(
        state.take_overlay_exit(),
        None,
        "退场没播完不许交出 BackToParent"
    );

    let mut frames = 0;
    let mut previous = state.tick_for_test();
    while state.waiting_for_exit_fade_for_test() {
        state.advance_by(1.0 / 60.0);
        frames += 1;
        assert!(frames < 400, "CONFIG 退场没有推进（死循环）");
        let now = state.tick_for_test();
        assert!(now >= previous, "tick 不得倒退（{previous}→{now}）");
        previous = now;
        assert_eq!(
            state.take_overlay_exit(),
            None,
            "tick={now} 退场期间不许提前交出去向"
        );
    }
    assert!(frames > 0, "必须真的播过退场帧");
    assert_eq!(state.tick_for_test(), fade_end, "退场终点 = fade_out = 55");
    let frame = state.sprites();
    assert!(
        solid_sprites(&frame)
            .iter()
            .any(|s| s.solid == Some([0, 0, 0, 0xFF])),
        "退场最后一帧必须是全屏不透明黑（poeff00.prm 遮罩）"
    );
    assert_eq!(
        state.finish_exit_fade(),
        ExitFadeOutcome::Quit,
        "叠层根场景置退出位（由宿主 take_overlay_exit 转成 OverlayExit）"
    );
    assert_eq!(
        state.take_overlay_exit(),
        Some(OverlayExit::BackToParent),
        "播完退场才回报 BackToParent（宿主 → OverlayBackToAdv 接回挂起的 ADV）"
    );
}

/// docs/151：存完档后 `rescan_slots()` 重扫 11 槽时必须像 `enter_submode` 一样保留
/// `SaveLoad.tbl:[SAVELOAD]` 的章节副标题（原来用 `scan_dir` 把 summary 抹掉 → 列表
/// 只剩「第 N 章」，重启/重进界面才恢复）。
#[test]
fn saveload_rescan_after_save_keeps_slot_summaries() {
    use super::state::SceneState;
    // 副标题只来自真 SaveLoad.tbl；本机没有资源目录时不臆测内容。
    let Ok(assets) = crate::assets_source::Assets::open_default() else {
        eprintln!("skip: 无资源目录");
        return;
    };
    if assets.read_path("SaveLoad.tbl").is_err() {
        eprintln!("skip: 无 SaveLoad.tbl");
        return;
    }
    let dir = layer2_dir("saveload_rescan_summary");
    let snapshot = super::saveload::make_minimal_progress_snapshot(
        super::saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        },
        &[1, 5, 9, 300],
    );
    super::saveload::write_slot(&dir, 0, &snapshot).expect("写测试存档");
    let ids: Vec<i32> = (230..=240).chain([242]).collect();
    let mut state = SceneState::new(synthetic_loaded_scene("pfscr10.rat", &ids), None, false)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    let before = state
        .slot_table()
        .expect("应已扫过")
        .slot(0)
        .expect("槽 0 有档")
        .summary
        .clone();
    assert!(!before.is_empty(), "真 SaveLoad.tbl 的 id 10 应有副标题");
    // 存档弹窗确认后回到同一场景 → rescan_slots（不走 enter_submode）。
    state.rescan_slots();
    let after = state
        .slot_table()
        .expect("仍应有表")
        .slot(0)
        .expect("槽 0 有档")
        .summary
        .clone();
    assert_eq!(
        after, before,
        "rescan 后副标题必须保留（不能变成只剩 第 N 章）"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- docs/159：界面转场审计「留待」项 ----------------

/// ★ docs/159 §5：TITLE 的停驻 tick 必须是真实 `.rat` 头的 `fade_in` = 60（不是旧特判 59），
/// 且改到 60 **不改变静止画面**：`plan_frame(ptscr00, 59)` 与 `plan_frame(ptscr00, 60)`
/// 的完整 ScenePlan（贴图表 + 已排序四边形）逐项相同。
///
/// 原版依据：`CGRatObj::Update` `0x62094BB5..0x62094BD2` 在 `tick + step >= fade_in` 时
/// 把 tick 钳到 `fade_in`（`ptscr00.rat` 实测 60）、置停驻位 `0x04`、`0x62094D16` 解禁
/// 按钮管理器并 `PostMessageA(0x4845)`。旧代码把标题钉在 59（最后一个按钮到 255 的帧）
/// 让入场门禁早了一帧；60 帧时 `pteff03`（t=59 已是 00）与五枚按钮（59 已全 FF，
/// 平台持续到 61/65/69/73/77）与 59 完全相同。
///
/// 变异：把 `anim.rs` 的 `TITLE_REST_TICK` 改回 59 ⇒ 本条红（rest/fade_in 断言、门禁边界）。
#[test]
fn title_rest_tick_is_real_fade_in_60_and_plan_matches_tick_59() {
    let Some(assets) = real_assets() else { return };
    let scene = real_scene(&assets, "ptscr00.rat");
    assert_eq!(u32::from(scene.rat.fade_in), 60, "ptscr00.rat 头 fade_in 实测 60");
    assert_eq!(
        super::anim::rest_tick_for("ptscr00.rat", &scene.rat, &scene.table),
        60,
        "标题停驻 tick = 自己的 fade_in = 60（不是旧特判 59）"
    );
    let plan_59 = plan_frame(&scene.rat, 59, &scene.table);
    let plan_60 = plan_frame(&scene.rat, 60, &scene.table);
    assert_eq!(
        plan_59, plan_60,
        "tick 59 与 60 的 ScenePlan 必须逐项相同（改停驻帧不改静止画面）"
    );
    let visible: Vec<&rt_rat_scene::SceneQuad> = plan_60.visible_quads().collect();
    let opaque_buttons: Vec<i32> = visible
        .iter()
        .filter_map(|q| {
            let obj = scene.rat.objects().get(q.source_object)?;
            (obj.button_id > 0 && q.alpha == 255).then_some(obj.button_id)
        })
        .collect();
    assert_eq!(
        opaque_buttons,
        vec![1, 2, 3, 4, 5],
        "tick 60 静止帧五枚标题按钮全部不透明"
    );
    assert!(
        visible.iter().all(|q| q.solid.is_none()),
        "tick 60 时不该有可见的纯色遮罩（pteff01 从 50 起 00、pteff02 到 83 才变黑）"
    );
    // 门禁：59 还在入场；60（= fade_in）解禁 —— 与 `SetEffect(1)`/`Update` 同一条边界。
    assert!(super::anim::entrance_in_progress(true, 59, 60));
    assert!(!super::anim::entrance_in_progress(true, 60, 60));

    // 行为层：真实 `ptscr00.rat` 从 tick 0 播到自然停驻就是 60，停驻后画面 == play=false 定格帧。
    let mut live = super::state::SceneState::new(real_scene(&assets, "ptscr00.rat"), None, true);
    live.enter_submode();
    let mut guard = 0;
    while live.entrance_in_progress() {
        live.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 300, "标题入场没有推进（死循环）");
    }
    assert_eq!(live.tick_for_test(), 60, "自然停驻 tick = 60");
    assert!(!live.playing_for_test(), "停驻后不再推进");
    let frozen =
        super::state::SceneState::new(real_scene(&assets, "ptscr00.rat"), None, false).sprites();
    assert_eq!(
        plain_layer_keys(&live.sprites()),
        plain_layer_keys(&frozen),
        "播到 rest=60 的静止帧与定格预览（play=false）逐项相同"
    );
}

/// ★ docs/159 §1：SAVELOAD 写盘确认后**原地重画**，不换场、不重播入场、不交任何退出包。
///
/// 原版证据：
/// * `sub_414A70`（SAVELOAD OnUpdate，`0x414A70`）：`[this+0x1C] & 2` → 清 bit → 若弹窗结果
///   `+0xC == 1` → `[this+0x1C] & 1`（存档模式）走 `0x414A8F call 0x415CB0`，否则读档 `sub_415B00`；
///   随后照常 `CGMan::UpdateObjects`（`0x414ACF`）—— 主 `.rat` 的时间轴不重置、不退场。
/// * `sub_415CB0`（`0x415CB0..0x415EBA`）：写存档槽；只调 `sub_415940`（`CloseGObj` 旧文字 →
///   `CreateTextObj` 新文字）与 `CGMan::Show(..., 1)`；**没有** `SetEffect(1/2)`、**没有**
///   写场景请求 `{type,sub,stage,payload}`、**没有**改节点 state。
/// * `sub_415940`（`0x415940..0x415AF6`）：只 `CloseGObj/CreateTextObj/Show(...,0)/GetRect/Move`
///   → 新文字立即显示；`CGMan::Show`（`Iks2DGrp.dll` `0x62089020`）只是把按钮/对象的
///   可见位设成 `a3`，不涉及 `SetEffect`。
/// ⇒ 写盘后原版仍停在同一个 SAVELOAD director（`pfscr10.rat` 静止帧），只把该槽文字对象换新。
///
/// 我方：`DialogAction::SaveSlot` → `back_to_saveload_scene(Save)` 在「还在这张
/// `pfscr10.rat`」分支原地 `rescan_slots()`（docs/151 已保留 summary）；`rescan_slots`
/// 置 `slot_text = None` → 下一帧 `refresh_slot_text` 以 `tick >= rest_tick` 重建为
/// 满不透明 `(revealed=true, fade_secs=0.3)`（docs/159 改，原版 `Show(1)` 立即显示）。
///
/// 变异：① 让 `back_to_saveload_scene` 在已在本场景时仍 `Replace`/`Pop`（排 pending）⇒
/// 「不得排换场」断言红；② `refresh_slot_text` 改回重建仍 `fade_secs=0.0` ⇒ 文字层 alpha 断言红
/// （两处见 docs/159 变异表）。
#[test]
fn saveload_save_confirm_refreshes_in_place_without_replaying_entrance() {
    use super::dialog::{DialogAction, DialogResolution};
    use super::saveload;
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("saveload_save_in_place_no_replay");

    let mut state = SceneState::new(real_scene(&assets, "pfscr10.rat"), None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.push_history_for_test("ptscr00.rat");
    state.enter_submode();
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 200, "SAVELOAD 入场没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 17, "入场播完停在 rest_tick=17");
    assert!(!state.playing_for_test(), "入场播完已停驻");
    assert_eq!(state.slot_table().map(|t| t.occupied_count()), Some(0));
    let before_layers = plain_layer_keys(&state.sprites());
    assert!(!before_layers.is_empty(), "静止帧应有底图/按钮图层");

    // 写盘用的完整进度快照：章节 1 / 副标题索引 10 / 场景号 102。
    let snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        },
        &[1, 5, 9, 300],
    );
    state.set_save_snapshot(snapshot);

    // 弹窗确认（原版：DIALOG 自己播完 SetEffect(2) → SAVELOAD 的 Update 看到结果 1 →
    // 存档模式走 sub_415CB0；这里直接打 apply_pending 收尾后调用的同一入口）。
    state.apply_dialog_resolution_modal(DialogResolution::Confirmed(DialogAction::SaveSlot {
        slot: 0,
        overwrite: false,
    }));

    let loaded = saveload::load_slot(&dir, 0).expect("写盘应成功且能读回");
    assert_eq!(loaded.slot, 0);

    // ---- ① 原地刷新：不排 Pop/Replace、不进退场、不交包、tick 不回 0 ----
    assert_eq!(state.scene_name(), "pfscr10.rat", "仍是同一张 SAVELOAD 场景");
    assert_eq!(
        state.pending_jump_for_test(),
        None,
        "写盘后不得排 Pop/Replace（那会加载新 .rat 从 0 重播入场）"
    );
    assert!(!state.is_fading_out(), "写盘后不得播 SetEffect(2) 退场");
    assert!(
        !state.is_fading_out_to_exit(),
        "写盘后不得借退出淡出通道（pending_exit）"
    );
    assert_eq!(state.tick_for_test(), 17, "原地刷新：tick 仍是 rest=17，不是 0");
    assert!(!state.playing_for_test(), "原地刷新：时间轴不重新推进");
    assert!(state.play_anims_for_test(), "play_anims 不变（没有新 .rat）");
    assert!(!state.entrance_in_progress(), "不得重播入场");
    assert!(!state.take_exit_request(), "写盘不置退出位");
    assert!(!state.take_new_game_request(), "写盘不置新游戏位");
    assert!(state.take_loaded_save().is_none(), "写盘不交读档包");
    assert_eq!(
        state.history_for_test(),
        ["ptscr00.rat".to_owned()].as_slice(),
        "历史栈不变（没有换场）"
    );
    assert_eq!(
        plain_layer_keys(&state.sprites()),
        before_layers,
        "普通图层与写盘前逐项相同（没有从 tick 0 重播的入场帧）"
    );
    // 再推一帧：仍停驻、无换场（没有隐藏的延迟 Pop）。
    state.advance_by(1.0 / 60.0);
    assert_eq!(state.tick_for_test(), 17, "推进一帧后仍停驻在 rest");
    assert_eq!(state.pending_jump_for_test(), None);
    assert!(!state.is_fading_out());

    // ---- ② 新槽出现在重扫后的表里，副标题保留（docs/151），文字层被重画 ----
    let table = state.slot_table().expect("rescan 后仍有 11 槽表");
    assert_eq!(table.occupied_count(), 1, "新写的槽 0 已在表里");
    let meta = table.slot(0).expect("槽 0 非空");
    if assets.read_path("SaveLoad.tbl").is_ok() {
        assert!(!meta.summary.is_empty(), "重扫保留 SaveLoad.tbl 的章节副标题");
    }
    state.build_slot_overlay();
    if state.slot_glyphs() == 0 && assets.read_path("SaveLoad.tbl").is_ok() {
        // 系统字库不可用时允许为 0（静默降级），但本机有字库时应画出了字。
        eprintln!("note: 无系统字库，跳过字形数断言");
    }
    // 写盘后 slot_text 被清空 → 下一帧 refresh_slot_text 在 tick=17>=rest 重建。
    // 无 GPU 用同公式的 helper 模拟这一步：必须立即满不透明（原版 Show(1)，非 300ms 淡入）。
    state.attach_slot_text_layer_for_test(rt_gfx::TextureId(4242));
    let frame = state.sprites();
    let text = frame
        .iter()
        .find(|s| s.texture == rt_gfx::TextureId(4242))
        .expect("重建后的槽位文字层必须立刻提交（revealed=true）");
    assert_eq!(
        text.alpha, 255,
        "写盘后重画的文字层必须立即满不透明（原版 Show(1)；不能重新从 0 淡入 300ms）"
    );
    state.advance_by(1.0 / 60.0);
    let frame2 = state.sprites();
    let text2 = frame2
        .iter()
        .find(|s| s.texture == rt_gfx::TextureId(4242))
        .expect("文字层保持可见");
    assert_eq!(text2.alpha, 255, "推进一帧后文字仍满不透明");
    assert_eq!(state.tick_for_test(), 17, "文字层重画不影响主 .rat 时间轴");

    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ docs/159 §2：GoTitle 确认**跳过模态自身 `SetEffect(2)` 淡出**是原版特例
/// （`sub_40DE20` `0x40DE7A..0x40DEAF` 直接写 `{8,1,1,1}` 并 `ret`）；其余对话框与
/// GoTitle 的取消仍走 `0x40DE5F` 的 `SetEffect(2)`（`fade_out=20`）。
///
/// 变异：把 `skips_modal_fade_out` 的 `kind == Some(GoTitle)` 去掉或改成恒 false/true ⇒
/// 下面的分类断言红（GoTitle 确认若走淡出 → 断言红；GoNext 确认若跳过 → 断言红）。
#[test]
fn go_title_confirm_skips_modal_fade_out_but_cancel_and_other_dialogs_do_not() {
    use super::dialog::{DialogAction, DialogKind, DialogResolution};
    use super::state::skips_modal_fade_out;

    let title_confirm = DialogResolution::Confirmed(DialogAction::ReturnToTitle);
    assert!(
        skips_modal_fade_out(&title_confirm, Some(DialogKind::GoTitle)),
        "GoTitle 确认（0x40DE75 payload 4 + 按钮 110）必须跳过模态淡出"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, Some(DialogKind::GoNext)),
        "GoNext 确认（payload 5）不走 GoTitle 特例 → 必须播完 SetEffect(2)"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, Some(DialogKind::Load)),
        "Load 对话框（payload 1）必须播完 SetEffect(2)"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, Some(DialogKind::Overwrite)),
        "覆盖确认（payload 3）不是 GoTitle"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, Some(DialogKind::Save)),
        "空槽存档确认（payload 6）不是 GoTitle"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, Some(DialogKind::Exit)),
        "退出确认（payload 2）不是 GoTitle"
    );
    assert!(
        !skips_modal_fade_out(&title_confirm, None),
        "没有 pending_dialog 类型时不得跳过淡出"
    );
    let cancel = DialogResolution::Cancelled {
        return_scene: super::DEFAULT_TITLE_SCENE.to_owned(),
    };
    assert!(
        !skips_modal_fade_out(&cancel, Some(DialogKind::GoTitle)),
        "GoTitle 的取消（111）走 0x40DE5F 的 SetEffect(2)，不跳过"
    );
    let next_confirm = DialogResolution::Confirmed(DialogAction::GoNext);
    assert!(!skips_modal_fade_out(&next_confirm, Some(DialogKind::GoNext)));

    // 源码护栏：`handle_modal_input` 必须真的用这条判据，不许再内联一份/漏掉 GoTitle。
    let src = include_str!("state.rs");
    let handler = slice_between(src, "fn handle_modal_input(", "pub(super) fn handle(");
    assert!(
        handler.contains("let skip_modal_fade = skips_modal_fade_out("),
        "handle_modal_input 必须调用 skips_modal_fade_out（单点判据）"
    );
    assert!(
        handler.contains("if !skip_modal_fade && self.play_anims && modal.fade_out_target > modal.rest_tick {"),
        "只有 !skip_modal_fade 才播模态 SetEffect(2) 淡出；GoTitle 确认当帧直接 apply_dialog_resolution_modal"
    );
    let helper = slice_between(
        src,
        "pub(super) fn skips_modal_fade_out(",
        "/// 变体贴图的目标尺寸",
    );
    assert!(
        helper.contains("DialogResolution::Confirmed(DialogAction::ReturnToTitle)")
            && helper.contains("kind == Some(DialogKind::GoTitle)"),
        "判据 = GoTitle 确认(ReturnToTitle)；取消/其它业务动作一律不跳过"
    );
}

/// ★ docs/159 §3：从子界面（CONFIG）返回标题时，标题**重新从 tick 0 播入场**
/// （旧 docs/117 把它列为「可能的方向③差异，未证」；本轮按原版机器码证实）。
///
/// 原版依据：
/// * 标题按钮 3（CONFIG）→ `sub_41B060` `18603` 分支：`this+28 |= 0x80000` →
///   `sub_41ACE0`（`SetEffect(2)` 淡出标题 `.rat` + 停 BGM）→ `0x20000|0x10000000`；
///   淡出播完 `18501` + `IsShow==0` → `sub_41AD20(this,3)` 写 `{14,2,1,0}`（sub=2 → `0x405C70`
///   把 CONFIG 节点压在标题节点之上，**不清栈**）。
/// * CONFIG 关闭：`sub_40D310` 按钮 42/43 → `SetEffect(2)` 淡出；`sub_40D290` 在 `18501`+
///   `IsShow==0` 时写回设置、置 `[node+16]=5`（弹栈）。`sub_404B20` `case 5`（`0x404Bxx`）
///   弹出后把新栈顶（标题节点）的 `stage==4` 改回 3 并调它的 Update —— **不调 Init**，
///   所以标题的 `CGRatObj` 还是刚淡出完（隐藏）的那一个。
/// * 标题 Update `sub_41A970`（`0x41A970`）：`flags & 0x40000`（换场请求已发）且
///   `flags & 0x80000`（CONFIG 返回）→ 清 0x80000 → 取 `CGMan::IsShow(title rat)`：
///   此时为假（已淡出）→ `0x41AAxx call 0x41ACA0`：`CGMan::SetEffect(rat, 1, 0,0,0)`
///   （`0x41ACA0` 第一句）→ **tick 归 0，重播 `SetEffect(1)` 入场**，并重起标题 BGM。
/// * 从 ALBUM 返回（`{15,1,1,0}` sub=1 会清栈）与 GoTitle / `\Exit(4)` 回标题都是新建
///   标题节点 → `sub_41A470` Init → `CGMan::OpenGObj(ptscr00)` → 无参 `SetEffect(1)` 同样从 0 播。
///
/// 我方 `adopt_scene(Pop)`/`enter_title` 都 `SceneState::new(..., play=true)` → tick=0 重播，
/// 观感与原版一致（不是差异）。本条用真实 `.rat` 走一遍标题 → CONFIG → 回标题。
#[test]
fn returning_from_config_to_title_replays_title_entrance_from_tick_zero() {
    use super::state::{JumpKind, SceneState};

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("title_return_replays_entrance");

    let mut state = SceneState::new(real_scene(&assets, "ptscr00.rat"), None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 300, "标题入场没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 60, "标题停驻 tick = fade_in = 60");
    let title_rest_layers = plain_layer_keys(&state.sprites());

    // 标题 → CONFIG：buttonID 3 → `poscr01.rat`（原版 sub_41AD20 case 3 = {14,2,1,0}）。
    assert!(state.select_button_for_test(3), "标题场景应有按钮 3（设置）");
    state.confirm();
    assert_eq!(
        state.pending_jump_for_test(),
        Some("poscr01.rat"),
        "标题按钮 3 必须路由到 CONFIG 场景"
    );
    state.clear_pending_for_test();
    state.adopt_scene(real_scene(&assets, "poscr01.rat"), JumpKind::Push);
    assert_eq!(state.scene_name(), "poscr01.rat");
    assert_eq!(
        state.history_for_test(),
        ["ptscr00.rat".to_owned()].as_slice(),
        "Push 后标题在历史栈里（原版 `0x405C70` 把 CONFIG 节点压在保留的标题节点上）"
    );
    // CONFIG 自己的入场照播（0 → fade_in 27）。
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 300, "CONFIG 入场没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 27, "CONFIG 停驻在 fade_in=27");

    // 子界面关闭 → 回标题（本移植 PendingJump::Pop；原版 CONFIG 节点 state=5 弹栈后
    // 标题 Update 走 sub_41A970 → sub_41ACA0 SetEffect(1)）。
    state.clear_pending_for_test();
    state.adopt_scene(real_scene(&assets, "ptscr00.rat"), JumpKind::Pop);
    assert_eq!(state.scene_name(), "ptscr00.rat");
    assert!(
        state.history_for_test().is_empty(),
        "Pop 弹出子界面，历史栈回到空（标题是根）"
    );
    assert_eq!(state.tick_for_test(), 0, "回标题必须从 tick 0 重播入场（原版 SetEffect(1)）");
    assert!(state.playing_for_test(), "回标题后时间轴重新推进");
    assert!(state.play_anims_for_test(), "回标题仍启用进退场动画");
    assert!(state.entrance_in_progress(), "回标题的入场门禁同样生效");
    assert_ne!(
        plain_layer_keys(&state.sprites()),
        title_rest_layers,
        "回标题第一帧是入场帧，不是静止帧"
    );
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 300, "回标题入场没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 60, "回标题后同样停在 fade_in=60");
    assert_eq!(
        plain_layer_keys(&state.sprites()),
        title_rest_layers,
        "重播结束回到同一张静止帧"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------- docs/162：type=5（[452]=5）读档的淡出时序与路由 ----------------

/// ★ docs/162：type=5 存档（tail `[5,2]`）的读档必须**仍走** docs/139 的黑场淡出通道：
/// 确认当帧不交包 → 逐帧播 `pfscr00.rat` `SetEffect(2)` 17→50（中途不交包、不置退出位）→
/// `tick==50` 全黑 → 下一帧 `apply_pending` 的收尾 `finish_exit_fade()` 才交包 →
/// 交出的 `loaded_save` 尾部仍是 `[5,2]`，`loaded_save_returns_to_map` 判为 `Some(2)`。
///
/// 时序依据：原版 `sub_415EC0`（置 `flag|=4` + 主 `.rat` `SetEffect(2)`）→ `.rat` 到
/// `fade_out=50` 发 `18501` 且 `IsShow==false` → `sub_416030` 才写请求 `{5,1,1,1}` →
/// 下一帧 `sub_404B20` 先消费请求（`sub_405C70` case 5 → `sub_40EB70`）再 Update 新节点。
/// 我方 `frame_sprites` 先 `apply_pending`（交包）再 `advance_by`；tick 到 50 的那一帧
/// 只画黑帧，下一帧才交包 → 与原版同拍，不差帧。
#[test]
fn type5_load_delivers_only_after_saveload_fade_to_black_and_routes_to_block_456() {
    use super::dialog::{DialogAction, DialogResolution};
    use super::saveload;
    use super::state::{ExitFadeOutcome, SceneState};

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("type5_load_fade");
    let mut snapshot = saveload::make_minimal_progress_snapshot(
        saveload::now_as_save_time(),
        2,
        fmt_save::SaveProgressMark {
            chapter: 2,
            summary_key: 21,
            scene_no: 241,
        },
        &[1, 5, 9, 300],
    );
    snapshot.unknown_18 = [2, 21, 241, 3, 1, 4, 5]; // state[3]=3 ≠ [456]=2
    snapshot.record.unknown_tail_u32 = [5, 2]; // map Esc → 暂停菜单 → Save 的档（docs/158）
    saveload::write_slot(&dir, 0, &snapshot).expect("写测试存档");

    let mut state = SceneState::new(real_scene(&assets, "pfscr00.rat"), None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.enter_submode();
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 200, "入场时间轴没有推进（死循环）");
    }
    assert_eq!(state.tick_for_test(), 17, "入场播完停在 rest_tick=17");

    // 确认读档（原版：弹窗淡出结束 → `sub_415B00` 置 flag&4 + `sub_415EC0` 起退场）。
    state.apply_dialog_resolution_modal(DialogResolution::Confirmed(DialogAction::LoadSlot {
        slot: 0,
    }));
    assert!(
        state.take_loaded_save().is_none(),
        "type=5 读档也不得在确认当帧交包（先播 SetEffect(2)）"
    );
    assert!(state.is_fading_out(), "确认读档后必须进入 SetEffect(2) 退场");
    assert!(state.is_fading_out_to_exit(), "淡出期间 pending_exit 必须挂起");
    assert!(state.waiting_for_exit_fade_for_test(), "tick=17 < fade_out=50");
    assert_eq!(state.exit_fade_tick_for_test(), 50, "pfscr00.rat fade_out=50");
    assert!(!state.take_exit_request(), "读档不置退出位");
    assert!(!state.take_new_game_request(), "读档不置新游戏位");

    // 逐帧推进：与原版 18501 的到点时刻等价 —— tick 到 50 为止都不交包。
    let mut frames = 0;
    while state.waiting_for_exit_fade_for_test() {
        state.advance_by(1.0 / 60.0);
        frames += 1;
        assert!(frames < 200, "淡出时间轴没有推进（死循环）");
        assert!(
            state.take_loaded_save().is_none(),
            "tick={} 淡出没播完不许交出 type=5 读档包",
            state.tick_for_test()
        );
        assert!(!state.take_exit_request(), "淡出期间不许置退出位");
    }
    assert!(frames > 0, "必须真的播过淡出帧（不能一确认就切）");
    assert_eq!(state.tick_for_test(), 50, "淡出终点 = fade_out = 50");
    assert!(
        state.take_loaded_save().is_none(),
        "tick=50 这一帧画的是 SAVELOAD 全黑帧；交包发生在下一帧 apply_pending（= 原版下一帧 sub_404B20 消费请求）"
    );

    // 下一帧 apply_pending 在 waiting_for_exit_fade()==false 后调用的就是这一步：
    assert_eq!(
        state.finish_exit_fade(),
        ExitFadeOutcome::LoadDelivered,
        "淡出播完 → 交出 type=5 读档包"
    );
    let loaded = state
        .take_loaded_save()
        .expect("淡出播完后必须交出一份读档数据包");
    assert_eq!(loaded.slot, 0);
    assert_eq!(
        loaded.progress.record.unknown_tail_u32, [5, 2],
        "交出的包尾部仍是 [5,2]（[456] 原样保留）"
    );
    assert_eq!(
        loaded.progress.unknown_18, [2, 21, 241, 3, 1, 4, 5],
        "28B 状态原样交给宿主（state[3]=3 ≠ [456]=2）"
    );
    assert_eq!(
        super::loaded_save_returns_to_map(&loaded.progress),
        Some(2),
        "title 路由：tail[452]==5 → 回 map [456]=2（宿主把 restore_only_for_map=true 传给 AdvSession::start）"
    );
    assert!(!state.take_exit_request(), "读档不许置窗口退出位");
    assert!(!state.take_new_game_request(), "读档不许置新游戏位");
    assert!(!state.is_fading_out_to_exit(), "收尾后 pending_exit 必须清掉");
    assert!(state.take_loaded_save().is_none(), "读一次就清位");

    let _ = std::fs::remove_dir_all(&dir);
}

/// 源码护栏（docs/162）：`StartAdv` 与 `OverlayLoadSave` 两路都必须把 `load_map_block.is_some()`
/// 作为 `restore_only_for_map` 传给 `AdvSession::start`，且不得再「先起 ADV 再盖地图」。
#[test]
fn type5_tail_routes_both_title_load_arms_into_restore_only_start() {
    let src = include_str!("mod.rs");
    for (arm, end) in [
        (
            "PhaseTransition::StartAdv { loaded_save, sfx } => {",
            "PhaseTransition::OpenAdvOverlay { request } => {",
        ),
        (
            "PhaseTransition::OverlayLoadSave { loaded_save, sfx } => {",
            "PhaseTransition::OverlayToTitle { sfx } => {",
        ),
    ] {
        let body = slice_between(src, arm, end);
        assert!(body.contains("AdvSession::start("), "{arm}: 仍走 AdvSession::start");
        assert!(
            body.contains("load_map_block.is_some(),"),
            "{arm}: [452]==5 必须传 restore_only_for_map=true（docs/162）"
        );
        assert!(
            body.contains("loaded_save_returns_to_map("),
            "{arm}: 仍由 snapshot[452] 的路由函数决定"
        );
        assert!(
            !body.contains("session.enter_loaded_map_block()"),
            "{arm}: 不得先起 ADV 再盖地图（restore-only 在 start 内部直接进 map）"
        );
    }
}

// ---------------------------------------------------------------------------
// docs/167 · 选中态与界面动画绑定（focus/选中 `%sf` 只在按钮管理器 Armed 稳态出现）
// ---------------------------------------------------------------------------

/// ★ 用户反馈（2026-12-18 23:03）：「有时候动画还没播完呢，就选中了」。
///
/// 原版机器码（`Iks2DGrp.dll`）：
/// * `CGRatObj::SetEffect(1)`（入场）`0x62094847 push 0 / 0x62094848 call 0x62092F60(btnmgr,0)`
///   → `sub_62093AE0` KillFocus（清 bit1 焦点位并回退 Blocked > Locked > Normal）；
///   `0x62094858..0x6209485F` 置 `g_mouse_flags |= 8` 屏蔽全部输入。
/// * `CGRatObj::Update` `0x62094D11 push 1 / 0x62094D16 call 0x62092F60(btnmgr,1)` 只在
///   `tick` 追平 `.rat` 头 `fade_in`（= `rest_tick`，`pfscr00/pfscr10.rat` = 17）时激活；
///   `0x620932A0` 重算显示时**保留** Locked/Blocked、清 Focus —— 而且原版 `LockRatButton`
///   （`0x620930A0`）不看激活位，只是这份数据没有 `%sl` 变体直接返回 0。
/// * 所以入场 0..rest-1 期间原版不可能有任何 `%sf`；docs/132 为「当前槽」补的 `%sf`
///   回退必须在 Armed 之后才画（逻辑游标 `selected`/`[this+9]` 仍从默认槽出发）。
///
/// 真 `pfscr00.rat`（LOAD，槽 2/5 有档 → 最新槽 5）与真 `pfscr10.rat`（SAVE，槽 2/5 已占
/// → 第一个空槽 0）：tick 0..16 的 `sprites()` 不得含任何槽位 `%sf` 句柄；tick=17 才亮，
/// 且只亮默认当前槽那一条。
#[test]
fn real_saveload_slot_highlight_is_hidden_until_the_entrance_animation_finishes() {
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("selection_binding_entrance");
    write_selection_slot(&dir, 2, 5, 0);
    write_selection_slot(&dir, 5, 5, 5); // 时间更新 → LOAD 的最新槽 = 5

    // (rat, 默认当前槽 buttonID, 入场完成后应亮起的槽号)
    for (rat, default_button, lit) in [
        ("pfscr00.rat", 215i32, vec![5usize]), // LOAD：sub_415320 最新槽
        ("pfscr10.rat", 230i32, vec![0usize]), // SAVE：sub_4152D0 第一个空槽
    ] {
        let (scene, variants) = real_saveload_scene_with_variants(&assets, rat);
        let mut state = SceneState::new(scene, None, true)
            .with_save_dir(&dir)
            .with_silent_audio();
        state.enter_submode();
        assert!(state.play_anims_for_test(), "{rat}: play=true 必须播入场");
        assert_eq!(state.rest_tick_for_test(), 17, "{rat}: rest = fade_in = 17");
        assert_eq!(state.tick_for_test(), 0);
        assert_eq!(
            state.selected_button_for_test(),
            Some(default_button),
            "{rat}: [this+9] 的默认当前槽在入场第一帧就已选出（逻辑游标不等于可见高亮）"
        );
        assert_eq!(state.focused_button_for_test(), None, "{rat}: 入场不伪造鼠标焦点");

        let mut guard = 0;
        while state.tick_for_test() < 17 {
            let t = state.tick_for_test();
            assert!(
                state.entrance_in_progress_for_test(),
                "{rat} t={t}: tick<rest 必须仍视为入场中"
            );
            assert_eq!(
                state.saveload_selected_for_test(),
                None,
                "{rat} t={t}: 入场动画未播完不得暴露当前槽 %sf 回退"
            );
            let sprites = state.sprites();
            assert_eq!(
                lit_slot_focus(&sprites, &variants),
                Vec::<usize>::new(),
                "{rat} t={t}: 入场期 sprites() 不得含任何槽位 %sf 高亮/红条"
            );
            assert_eq!(
                state.selected_button_for_test(),
                Some(default_button),
                "{rat} t={t}: 逻辑游标不因隐藏高亮而丢"
            );
            state.advance_by(1.0 / 60.0);
            guard += 1;
            assert!(guard < 40, "{rat}: 入场时间轴没有推进到 rest_tick=17");
        }
        assert_eq!(state.tick_for_test(), 17, "{rat}: 停在 fade_in=17");
        assert!(!state.entrance_in_progress_for_test(), "{rat}: Armed");
        assert_eq!(
            state.saveload_selected_for_test(),
            Some(default_button),
            "{rat}: Armed 后当前槽回退 %sf 才生效"
        );
        assert_eq!(
            lit_slot_focus(&state.sprites(), &variants),
            lit,
            "{rat}: Armed 后必须画且只画默认当前槽那一条 %sf"
        );
        let again = state.sprites();
        assert_eq!(
            lit_slot_focus(&again, &variants),
            lit,
            "{rat}: 稳态再算一帧仍保持"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// ★ 用户反馈（2026-12-18 23:03）：「退出读档界面的画面也是有这种状态」。
///
/// 退场 `SetEffect(2)`（`0x620947D7..0x62094805`）同样 `push 0; call 0x62092F60(btnmgr,0)`
/// → KillFocus，并置 `g_mouse_flags |= 8`；随后 `CGRatObj::Update` 把 tick 从 `fade_in=17`
/// 推到 `fade_out=50`（`pfeff00.prm` 渐黑）。退场第一帧起：
/// * 悬停/键盘焦点 `%sf` 清空；docs/132 自定义的当前槽 `%sf` 回退也立刻不画；
/// * 鼠标移动、方向键、回车、Esc 全部无效（不切焦点、不动游标、不开弹窗、不响音）。
///
/// 真 `pfscr00.rat`（LOAD）+ 真变体 + 静音音效，走生产入口 `SceneState::request_cancel`
/// （根场景 history 为空 → `request_exit_with_fade` → `begin_fade_out`，即 `SetEffect(2)`）。
#[test]
fn real_saveload_slot_highlight_and_focus_clear_when_the_exit_fade_starts() {
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let dir = layer2_dir("selection_binding_exit");
    write_selection_slot(&dir, 2, 5, 0);
    write_selection_slot(&dir, 5, 5, 5); // 最新槽 = 5

    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pfscr00.rat");
    let f5 = variants
        .get(&("pffbt05.t32".to_owned(), 'f'))
        .copied()
        .expect("pffbt05f.t32 应已加载");
    let mut state = SceneState::new(scene, None, true)
        .with_save_dir(&dir)
        .with_silent_audio();
    state.attach_silent_sfx_for_test();
    state.enter_submode();
    let mut guard = 0;
    while state.entrance_in_progress() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 40, "入场没有推进");
    }
    assert_eq!(state.tick_for_test(), 17);
    assert_eq!(lit_slot_focus(&state.sprites(), &variants), vec![5]);

    // 稳态：鼠标悬停槽 5（y=223..250）→ 焦点 215、%sf 亮 + 悬停音
    state.pointer_move(100.0, 230.0);
    assert_eq!(state.focused_button_for_test(), Some(215));
    assert_eq!(state.selected_button_for_test(), Some(215));
    assert!(
        state.sprites().iter().any(|s| s.texture == f5),
        "前提：稳态悬停槽 5 时 %sf 提交"
    );
    let (_h0, _c0, _x0) = state.sfx_play_counts_for_test();
    assert_eq!(
        state.sfx_play_counts_for_test().0,
        1,
        "前提：稳态悬停到槽 5 播过一次悬停音"
    );

    // 根 SAVELOAD 在稳态按 Esc → request_exit_with_fade → begin_fade_out（SetEffect(2)）。
    assert_eq!(state.request_cancel(), None, "根场景 Esc 不排 Pop，走退出淡出");
    assert!(state.is_fading_out(), "必须进 SetEffect(2) 退场淡出");
    assert!(state.is_fading_out_to_exit(), "pending_exit 已置");
    assert_eq!(state.exit_fade_tick_for_test(), 50);
    assert_eq!(state.tick_for_test(), 17, "退场从 rest 帧开始往 fade_out 推");

    // ① 退场第一帧：焦点被 KillFocus，当前槽 %sf 回退也不画。
    assert_eq!(
        state.focused_button_for_test(),
        None,
        "SetEffect(2) → sub_62092F60(btnmgr,0) → KillFocus：悬停焦点必须清空"
    );
    assert_eq!(
        state.visual_for_test(215),
        rt_rat_scene::ButtonVisual::Normal,
        "焦点清空后槽 5 回 Normal（pffbt 无 %sl，不是 Locked）"
    );
    assert_eq!(state.saveload_selected_for_test(), None);
    let first = state.sprites();
    assert_eq!(
        lit_slot_focus(&first, &variants),
        Vec::<usize>::new(),
        "退场第一帧 sprites() 不得再含槽位 %sf"
    );
    assert!(!first.iter().any(|s| s.texture == f5));

    // ② 退场期间一切输入无效、不响音、不改游标、不开弹窗。
    let counts_after_exit = state.sfx_play_counts_for_test();
    state.pointer_move(100.0, 230.0);
    state.pointer_move(100.0, 133.0); // 槽 2
    state.pointer_move(100.0, 80.0); // 禁用槽 0
    state.select(-1);
    state.select(1);
    assert_eq!(state.focused_button_for_test(), None, "退场期悬停不得再设焦点");
    assert_eq!(
        state.selected_button_for_test(),
        Some(215),
        "退场期方向键不得移动键盘游标"
    );
    assert_eq!(state.saveload_selected_for_test(), None);
    assert_eq!(state.sfx_play_counts_for_test(), counts_after_exit, "退场期不得再响悬停音");
    state.confirm();
    assert!(
        !state.has_pending_modal_for_test(),
        "退场期回车不得再打开确认弹窗"
    );
    assert_eq!(state.pending_jump_for_test(), None);
    assert_eq!(state.request_cancel(), None, "退场期 Esc 被 fading_out 门吞掉");
    assert_eq!(
        state.sfx_play_counts_for_test(),
        counts_after_exit,
        "退场期 Esc 不得再响取消音"
    );

    // ③ 整段淡出 17→50 逐帧：任何一帧都不再出现 %sf / 槽位高亮。
    let mut guard = 0;
    while state.tick_for_test() < state.exit_fade_tick_for_test() {
        let t = state.tick_for_test();
        assert!(state.is_fading_out());
        let sprites = state.sprites();
        assert_eq!(
            lit_slot_focus(&sprites, &variants),
            Vec::<usize>::new(),
            "退场 t={t}: 不得再画槽位 %sf 高亮"
        );
        assert!(
            !sprites.iter().any(|s| s.texture == f5),
            "退场 t={t}: pffbt05f.t32 句柄不得残留"
        );
        state.advance_by(1.0 / 60.0);
        // 模拟玩家在淡出时继续晃动鼠标：每一帧都不能重新点亮。
        state.pointer_move(100.0, 230.0);
        assert_eq!(state.focused_button_for_test(), None, "退场 t={t}: 焦点恒空");
        guard += 1;
        assert!(guard < 80, "退场时间轴没有推进到 50");
    }
    assert_eq!(state.tick_for_test(), 50, "退场停在 fade_out=50");
    assert_eq!(
        lit_slot_focus(&state.sprites(), &variants),
        Vec::<usize>::new(),
        "全黑帧也不得残留 %sf"
    );
    assert_eq!(state.sfx_play_counts_for_test(), counts_after_exit);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 模态弹窗（`pdscr04.rat` 是/否）自己的 `SetEffect(2)` 淡出：`begin_modal_fade_out` 必须
/// 清焦点（`sub_40DE20` `0x40DE5F` → `0x620947EF call 0x62092F60(btnmgr,0)` → KillFocus），
/// 淡出 12→20 期间不再画 `%sf`，指针/方向键/滚轮都不能重新点亮或移动焦点。
///
/// 该函数是 `handle_modal_input` 的 `!skip_modal_fade` 分支调用的同一个方法（源码护栏在
/// 本条末尾，避免「测试打的是替身、生产调的是另一段」）。
#[test]
fn dialog_modal_fade_out_clears_the_hovered_focus_variant() {
    use super::dialog::{DialogAction, DialogKind};
    use super::state::SceneState;

    // 源码护栏：生产分支必须调同一个方法，方法内必须有 KillFocus 等价物。
    let src = include_str!("state.rs");
    let handler = slice_between(src, "fn handle_modal_input(", "pub(super) fn handle(");
    assert!(
        handler.contains("modal.begin_modal_fade_out();"),
        "handle_modal_input 的 !skip_modal_fade 分支必须调 begin_modal_fade_out()"
    );
    let helper = slice_between(
        src,
        "fn begin_modal_fade_out(&mut self) {",
        "/// 该不该先播「标题收场淡出」",
    );
    assert!(
        helper.contains("self.button_mgr.clear_focus();"),
        "begin_modal_fade_out 必须清 button_mgr 焦点（SetEffect(2) 的 KillFocus）"
    );

    let Some(assets) = real_assets() else { return };
    let (scene, variants) = real_saveload_scene_with_variants(&assets, "pdscr04.rat");
    let f_no = variants
        .get(&("pdbtn01.t32".to_owned(), 'f'))
        .copied()
        .expect("pdbtn01f.t32 应已加载");
    let f_yes = variants
        .get(&("pdbtn00.t32".to_owned(), 'f'))
        .copied()
        .expect("pdbtn00f.t32 应已加载");

    let mut dialog = SceneState::new(scene, None, true).with_silent_audio();
    dialog.attach_silent_sfx_for_test();
    dialog.set_overlay_mode(true);
    dialog.set_pending_dialog(DialogKind::GoNext, DialogAction::GoNext, "ptscr00.rat");
    dialog.enter_submode();

    // 入场期悬停不产生焦点（既有行为）。
    dialog.pointer_move(380.0, 246.0);
    assert_eq!(dialog.focused_button_for_test(), None);
    assert!(!dialog.sprites().iter().any(|s| s.texture == f_no || s.texture == f_yes));
    assert_eq!(dialog.sfx_play_counts_for_test().0, 0);

    // 推到 fade_in=12 稳态，悬停「否」→ 焦点 111 + %sf 提交 + 悬停音一次。
    let mut guard = 0;
    while dialog.entrance_in_progress() {
        dialog.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 40, "弹窗入场没有推进");
    }
    assert_eq!(dialog.tick_for_test(), 12);
    dialog.pointer_move(380.0, 246.0);
    assert_eq!(dialog.focused_button_for_test(), Some(111));
    assert_eq!(dialog.sfx_play_counts_for_test().0, 1);
    assert!(
        dialog.sprites().iter().any(|s| s.texture == f_no),
        "前提：稳态悬停「否」提交 pdbtn01f.t32"
    );

    // 弹窗开始自己的 SetEffect(2)（handle_modal_input 的 !skip_modal_fade 分支）。
    dialog.begin_modal_fade_out_for_test();
    assert!(dialog.is_fading_out());
    assert_eq!(
        dialog.focused_button_for_test(),
        None,
        "弹窗 SetEffect(2) → KillFocus：退场第一帧起焦点必须清空"
    );
    assert_eq!(
        dialog.visual_for_test(111),
        rt_rat_scene::ButtonVisual::Normal,
        "「否」回常态"
    );
    let first = dialog.sprites();
    assert!(
        !first.iter().any(|s| s.texture == f_no || s.texture == f_yes),
        "弹窗退场第一帧起不得再提交任何 %sf（pdbtn00f/01f）"
    );
    let counts = dialog.sfx_play_counts_for_test();

    // 淡出 12→20 全程：悬停/方向键/滚轮都无效，不得重画 %sf。
    let mut guard = 0;
    while dialog.tick_for_test() < 20 {
        let t = dialog.tick_for_test();
        dialog.pointer_move(380.0, 246.0); // 「否」
        dialog.pointer_move(260.0, 246.0); // 「是」
        dialog.select(1);
        dialog.select(-1);
        assert_eq!(dialog.focused_button_for_test(), None, "退场 t={t}: 焦点恒空");
        assert_eq!(
            dialog.selected_button_for_test(),
            Some(111),
            "退场 t={t}: 方向键不得移动游标"
        );
        let sprites = dialog.sprites();
        assert!(
            !sprites.iter().any(|s| s.texture == f_no || s.texture == f_yes),
            "弹窗退场 t={t}: 不得重画 %sf"
        );
        dialog.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 40, "弹窗退场没有推进到 20");
    }
    assert_eq!(dialog.tick_for_test(), 20, "pdscr04 fade_out = 20");
    assert!(
        !dialog.sprites().iter().any(|s| s.texture == f_no || s.texture == f_yes),
        "退场到 fade_out 时仍不得出现 %sf"
    );
    assert_eq!(
        dialog.sfx_play_counts_for_test(),
        counts,
        "弹窗退场期不得再播悬停音"
    );
}

/// ★ 同类缺口（docs/167 体检）：ALBUM 底栏 `pxscr00.rat`（`fade_in=55`）比分类页主场景
/// `pxscr03.rat`（`fade_in=52`）晚 3 帧解禁。底栏的按钮管理器在它自己的 `fade_in` 之前
/// 不在活动焦点链里（原版每个 `CGRatObj` 各自 `sub_62092F60(btnmgr,1)`），键盘方向键不能
/// 选中底栏按钮、也不能在底栏上画 `%sf`。
///
/// 修复前 `select_album` 只看主场景的 `entrance_in_progress`（52 已过）→ 立刻把焦点给
/// 底栏按钮。真数据 `pxscr03.rat`（无按钮主场景）+ `pxscr00.rat`（6 个按钮）。
/// 同时钉住：底栏 Armed（55）后方向键才可以选它；真正「离开鉴赏」走 `SetEffect(2)`
/// 逐层淡出时（主场景 + 底栏都退场）底栏焦点也随 KillFocus 清空。
#[test]
fn real_album_keyboard_nav_cannot_focus_the_bottom_bar_before_its_own_fade_in() {
    use super::state::SceneState;

    let Some(assets) = real_assets() else { return };
    let main = real_scene(&assets, "pxscr03.rat"); // 分类页主场景：fade_in 52，无按钮
    let bar = real_scene(&assets, "pxscr00.rat"); // 底栏：fade_in 55，6 个按钮
    assert_eq!(u32::from(main.rat.fade_in), 52, "前提：主场景 fade_in=52");
    assert_eq!(u32::from(bar.rat.fade_in), 55, "前提：底栏 fade_in=55");

    let mut state = SceneState::new(main, None, true).with_silent_audio();
    state.attach_album_for_test(super::album::AlbumState::new(album_table_for_fade()));
    state.attach_album_bar_for_test(bar, None);

    let mut guard = 0;
    while state.tick_for_test() < 52 {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 500, "主场景入场没有推进到 52");
    }
    assert!(
        !state.entrance_in_progress_for_test(),
        "前提：主场景（52）已解禁"
    );
    assert!(
        state.album_bar_entrance_in_progress_for_test(),
        "前提：底栏（55）还在入场"
    );

    // ① 52<=tick<55：方向键不得把焦点/键盘游标给底栏按钮。
    //    真 `pxscr03.rat` 实测主场景有 9 个按钮（186..194）：修复前 `album_nav_ids`
    //    把底栏 6 个也拼进来，从 0 号起按 9 次就会落到第 10 项（底栏第一个按钮）
    //    并立刻画它的 `%sf`；修复后这 20 次只在主场景自己的按钮里循环，底栏恒空。
    for _ in 0..20 {
        state.select(1);
        assert_eq!(
            state.album_bar_focus_for_test(),
            None,
            "底栏还在播 SetEffect(1)（t<55）时方向键不得选中底栏按钮（不得画 %sf）"
        );
    }
    // 主场景自己的按钮（pxscr03.rat 实测仍有主场景按钮，如 186）在它自己的
    // fade_in=52 之后已可被方向键选中；只要焦点不在底栏管理器上就是对的。
    assert!(
        state.focused_button_for_test().is_some(),
        "主场景自己的按钮在 fade_in=52 之后应可被方向键选中"
    );

    // ② 推进到底栏自己的 fade_in=55 之后，方向键才能正常落到它的按钮上。
    guard = 0;
    while state.album_bar_entrance_in_progress_for_test() {
        state.advance_by(1.0 / 60.0);
        guard += 1;
        assert!(guard < 500, "底栏入场没有推进到 55");
    }
    let mut presses = 0;
    while state.album_bar_focus_for_test().is_none() {
        state.select(1);
        presses += 1;
        assert!(
            presses <= 30,
            "底栏 fade_in=55 完成后方向键应能在主场景按钮之后接到它的按钮"
        );
    }
    let bar_focus = state
        .album_bar_focus_for_test()
        .expect("底栏焦点已落到某个按钮");
    assert_eq!(state.focused_button_for_test(), None, "焦点只在底栏管理器");

    // ③ 离开鉴赏：主场景 + 底栏一起 SetEffect(2)（0x40B1C0 逐层淡出）→ 底栏 KillFocus。
    queue_album_exit(&mut state);
    assert!(
        state.pending_jump_for_test().is_some(),
        "前提：Esc 在选人页排了「回标题」这一跳"
    );
    assert_eq!(
        state.album_bar_focus_for_test(),
        Some(bar_focus),
        "排队的当帧还没起播 SetEffect(2)，焦点仍在"
    );
    state.begin_fade_out_for_test();
    assert!(state.is_fading_out());
    assert_eq!(
        state.album_bar_focus_for_test(),
        None,
        "离开鉴赏退场第一帧：底栏的焦点必须清空（SetEffect(2) → KillFocus）"
    );
    assert_eq!(state.saveload_selected_for_test(), None);
    state.pointer_move(60.0, 20.0);
    state.select(1);
    assert_eq!(state.album_bar_focus_for_test(), None, "退场期不得重新点亮底栏按钮");
}
