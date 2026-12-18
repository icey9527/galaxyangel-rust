//! 时间轴：这一帧该停在哪、从哪一帧起步。
//!
//! 职责：`TITLE_REST_TICK`、`rest_tick_for`（定格 tick）、
//! `best_visible_tick`（通用场景的启发式）、`initial_tick`（起始模式）。
//! 全是纯函数，不碰 GPU，也不持有状态。

use rt_rat_scene::{plan_frame, TextureTable, PERCENT};

use super::DEFAULT_SCENE;

/// 标题菜单的停驻 tick —— **就是 `ptscr00.rat` 头里的 `fade_in` = 60**。
///
/// # 为什么不是 59（docs/159 更正，原 docs/115/117 的既有特判）
///
/// 旧实现把标题钉在 59，理由是「最后一个按钮 `ptbtn04` 在 59 刚到 255」。
/// 但原版停驻点不是「最后一个按钮到位的那一帧」，而是 `CGRatObj::Update`
/// （`Iks2DGrp.dll` `0x62094A10`，`0x62094BB5..0x62094BD2`）的
/// `tick + step >= fade_in`：到了就把 tick 钳到 `.rat` 头的 `fade_in`、置停驻位
/// `0x04`、解禁按钮管理器（`0x62094D16`）并 `PostMessageA(0x4845)`。
/// `ptscr00.rat` 的 `fade_in` 实测 60（`tools/probe_rat.py --name ptscr00.rat`），
/// 所以原版标题的停驻 tick 是 **60**，不是 59。
///
/// 改到 60 不改变静止画面（`plan_frame` 在 59 / 60 的可见四边形逐项相同）：
/// `pteff03.t32` 的 t=59 关键帧已是 `00`、`pteff01.prm` 从 t=50 起透明、
/// 五枚按钮在 59 已全部 `FF` 且之后到 61/65/69/73/77 都是 `FF` 平台（`pteff02.prm`
/// 到 t=83 才开始变黑）。它只让「入场门禁 / 停驻帧」各晚一帧，与原版 `fade_in` 对齐。
const TITLE_REST_TICK: u32 = 60;

/// 一个场景的「定格 tick」—— 默认停在哪一帧。
///
/// # 为什么标题菜单要特判
///
/// 通用规则「停在 `end_tick - 1`」对标题菜单**是错的**：`ptscr00` 的
/// `fade_out = 120`，而五个按钮在 t=88 就已经全部淡出，
/// 停在 119 会得到一张**全黑**的图。所以标题菜单钉在 [`TITLE_REST_TICK`]
/// （= `fade_in = 60`，与原版停驻点一致；见该常量的文档）。
///
/// 这条特判正是本任务最容易踩的坑，所以抽成纯函数并单测钉住。
///
/// # 其它场景为什么不是 `end_tick - 1`
///
/// 实测 `pqscr00.rat`：所有按钮在 t=17 时 `stretchY` 归 0（被「压扁」收场），
/// 而 `end_tick - 1 = 22` —— 停在那一帧是**一屏空白**。
/// 真正的「完整画面」在 t≈10（`stretch=(100,100)`）。
///
/// 所以通用场景改成**数据驱动**：扫遍 0..=`end_tick`，取
/// 「可见四边形最多」的那一帧（并列时取总面积大的，再并列取最早的）。
/// 这条规则不依赖任何手写常量，对暂停菜单/设置页/章节图都适用。
pub(super) fn rest_tick_for(scene_name: &str, rat: &fmt_rat::Rat, table: &TextureTable) -> u32 {
    if scene_name.eq_ignore_ascii_case(DEFAULT_SCENE) {
        return TITLE_REST_TICK;
    }
    let fade_in = u32::from(rat.fade_in);
    if fade_in > 0
        && fade_in <= rat.end_tick()
        && plan_frame(rat, fade_in, table).visible_quads().next().is_some()
    {
        return fade_in;
    }
    best_visible_tick(rat, table)
}

/// **入场动画是否还没播完** —— 原版在这段时间里把按钮管理器整个禁掉。
///
/// # 机器码依据（`Iks2DGrp.dll`，两个**不同**的调用点，不要合并成一个 `busy`）
///
/// 入场禁用（`SetEffect(1)`）：
/// * `CGRatObj::Open`（`0x620942D0`）在末尾 `0x62094767..0x6209477F` 把本对象
///   的虚表槽 `[eax+0x14]` 当 `SetEffect(this, 1, 0, 0, 0, 0)` 调一次
///   （`push 0 ×4 / push 1 / mov ecx, ebp / call [eax+0x14]`，`retn 14h` = 5 个实参）；
/// * `SetEffect(1)` 分支（`0x62094812..0x62094848`）把 `[esi+0x7C]` 清 `0x18` 再置 `0x03`、
///   把 `tick`（`+0xA0`）归 0，然后 `0x62094847 push 0` → `0x62094848 call 0x62092F60`，
///   `ecx = [esi+0x88]` 是按钮管理器 —— 实参 `0` = **禁用**；
/// * `sub_62092F60(1)` 走 `or al,1` + `sub_62092D50` + `sub_620932A0`（把管理器挂回
///   全局焦点链、逐按钮重算焦点），实参 `0` 走 `sub_62093AE0` + `sub_62092E20` +
///   `and al,0FEh`（摘掉 + 清焦点）。所以禁用期**鼠标悬停/点击/键盘导航都不产生焦点**。
///
/// 入场解禁（`Update`，同一段逻辑的另一端）：
/// * `CGRatObj::Update`（`0x62094A10`）在 `0x62094BB5..0x62094BD2` 判
///   `tick + step >= [esi+0x98]`；`[esi+0x98]` 由 `Open` 从 `.rat` 头 `+0x0C` 读入
///   （`0x62094349..0x620943C3`）—— **就是 `fade_in`**。到了就把 tick 钳到 `fade_in`、
///   置停驻位 `0x04`；
/// * 紧接着 `0x62094D03 test al,4` → `0x62094D11 push 1` → `0x62094D16 call 0x62092F60`
///   = **解禁**，再 `0x62094D44 PostMessageA(hWnd, 0x4845, objHandle, 0)`。
///
/// 退场是**另一个**调用点（`SetEffect(2)`，`0x620947B0` 分支：`[esi+0xA0] = [esi+0x98]`
/// 直接跳到 `fade_in`、`and ecx,0FFFFFFF4h` / `or ecx,10h`，再 `push 0` →
/// `call 0x62092F60` 又禁一次），所以本函数只回答「入场」，退场另有
/// `fading_out` 那道门（见 `SceneState::click_button` 顶部）。
///
/// # 为什么终点是 `rest_tick` 而不是某个毫秒常量
///
/// 原版的终点是 `.rat` 头的 `fade_in`，而 [`rest_tick_for`] 对一般场景返回的
/// 正是 `fade_in`（`fade_in` 为 0 或畸形数据时才回退到「最完整的一帧」）。
/// 本移植的入场时间轴在 `rest_tick` 封顶（`SceneState::advance_by`），所以
/// 「tick 到了 `rest_tick`」= 「原版跑到 `fade_in`」。各界面实测
/// （`tools/probe_rat.py`）：CONFIG `poscr01..04` = 27（≈450ms）、
/// SAVELOAD `pfscr00/pfscr10` = 17（≈283ms）、DIALOG `pdscr00..05` = 12（≈200ms）、
/// ALBUM `pxscr02` = 55 / 分类页 `pxscr03..08` = 52 / `pxscr09` = 48。
///
/// TITLE 的 [`TITLE_REST_TICK`] 也是 `fade_in` = 60（docs/159 更正：旧值 59
/// 比原版早一帧，现在与其它界面同一条规则；60 与 59 的画面逐项相同）。
///
/// 返回 `true` = 此刻按钮管理器应当处于「禁用」状态（`sub_62092F60(0)` 的效果）。
pub(super) fn entrance_in_progress(play_anims: bool, tick: u32, rest_tick: u32) -> bool {
    // 没开动画（`--scene` 的定格预览、单测默认构造）时没有「入场期」可言，
    // 场景一上来就处在静止帧 —— 与 `rest_tick_for` 的构造保持一致。
    play_anims && tick < rest_tick
}

/// 一层 `.rat` 的**退场终点** tick。
///
/// `Rat::end_tick()` 已经是「`fade_out` 非 0 就用它，为 0 才退到 `frame-1`」；
/// 这里再抬到该层的静止 tick `rest_tick` —— 否则「退场」会出现终点在起点之前
/// 的情况（`fade_out < fade_in` 的畸形数据），tick 永远追不上终点。
///
/// # 为什么是「每层各算一遍」
///
/// 原版退场（按钮 `200` → `0x40B44C` 判 `cmp edi,0xc8` → `0x40B47F`
/// `call 0x40B1C0`）对 `CGMan` 里的**每个对象句柄**各发一次
/// `SetEffect(句柄, 2, 0, 0, 0)`（机器码 `0x40B1E8`..`0x40B1FD`：
/// `push 0 / 0 / 0 / 2 / 句柄` 后 `call [0x4D30B8]`），
/// 所以**每层按自己的 `fade_out` 播**，界面级切换点要等最慢的那层。
pub(super) fn layer_fade_out_tick(rat: &fmt_rat::Rat, rest_tick: u32) -> u32 {
    rat.end_tick().max(rest_tick)
}

/// 扫遍 `0..=end_tick`，返回「最像完整画面」的 tick。
///
/// 三级比较（越靠前越优先）：
/// 1. **可见四边形最多** —— 少画一个对象是最不该选的一帧；
/// 2. **总缩放偏离 100% 最小** —— `.rat` 的按钮有「展开/压扁」动画
///    （`pqscr00` 是 `(150,0)→(250,20)→(100,100)`），中间那些帧虽然可见、
///    却是被拉宽压扁的过渡态，不是菜单该停的样子；
/// 3. 取**最早**的一帧 —— 淡入比淡出更接近「正常状态」。
///
/// # 这是启发式，不是原版规则
///
/// 原版什么时候停在哪一帧**没有逆向证据**（`scene` 只影响本模式的调试视图，
/// 标题菜单另有 [`TITLE_REST_TICK`]）。这套排序的唯一目的是
/// 「让 `--scene X` 开窗就能看到一张有意义的图」，所以选了最保守的三条。
/// 真要做原版的菜单生命周期，得先知道引擎的停帧逻辑，那时再回来改这里。
///
/// 一个都不可见时返回 0 —— 停在场景起始，而不是某个随机空帧。
///
/// 复杂度：`end_tick` 实测最大 300 左右，每帧一次 `plan_frame`
/// （对象 × 贴图个位数的字符串比较），只在开窗时算一次，可忽略。
fn best_visible_tick(rat: &fmt_rat::Rat, table: &TextureTable) -> u32 {
    let end = rat.end_tick();
    let mut best = (0u32, 0usize, i64::MAX);
    for t in 0..=end {
        let plan = plan_frame(rat, t, table);
        let visible: Vec<&rt_rat_scene::SceneQuad> = plan.visible_quads().collect();
        let count = visible.len();
        if count == 0 {
            continue;
        }
        // 「总缩放偏离」：所有可见对象离 100% 差多远（越小越接近原尺寸）
        let deviation: i64 = visible
            .iter()
            .map(|q| match rat.sample(q.source_object, t) {
                Some(k) => i64::from((k.stretch_x - PERCENT).abs() + (k.stretch_y - PERCENT).abs()),
                None => 0,
            })
            .sum();
        let better = count > best.1 || (count == best.1 && deviation < best.2);
        if better {
            best = (t, count, deviation);
        }
    }
    best.0
}

/// 决定起始 tick 与「是否推进」。
///
/// 三种模式（优先级从高到低）：
/// * `tick = Some(n)`：**钉死**在第 n tick，永不推进（`--tick N`）；
/// * `play = true`：从 0 开始按墙钟推进到 `rest`（`--play`）；
/// * 都不是（默认）：**定格在 `rest`**，开窗即完整菜单。
pub(super) fn initial_tick(tick: Option<u32>, play: bool, rest: u32) -> (u32, bool) {
    match tick {
        Some(t) => (t, false),
        None if play => (0, true),
        None => (rest, false),
    }
}
