//! 时间轴：这一帧该停在哪、从哪一帧起步。
//!
//! 职责：`TITLE_REST_TICK`、`rest_tick_for`（定格 tick）、
//! `best_visible_tick`（通用场景的启发式）、`initial_tick`（起始模式）。
//! 全是纯函数，不碰 GPU，也不持有状态。

use rt_rat_scene::{plan_frame, TextureTable, PERCENT};

use super::DEFAULT_SCENE;

/// 标题菜单五按钮**全部不透明**的 tick。
///
/// 证据（`tools/probe_rat.py --name ptscr00.rat --frame 59` 的实测输出）：
/// `ptbtn00` 在 51 到 255、`ptbtn01` 53、`ptbtn02` 55、`ptbtn03` 57、`ptbtn04` 59。
/// 所以 59 是「最后一个按钮刚到位」的时刻。
const TITLE_REST_TICK: u32 = 59;

/// 一个场景的「定格 tick」—— 默认停在哪一帧。
///
/// # 为什么标题菜单要特判
///
/// 通用规则「停在 `end_tick - 1`」对标题菜单**是错的**：`ptscr00` 的
/// `fade_out = 120`，而五个按钮在 t=88 就已经全部淡出，
/// 停在 119 会得到一张**全黑**的图。所以标题菜单钉在 [`TITLE_REST_TICK`]。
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
/// 标题菜单另有硬编码的 [`TITLE_REST_TICK`]）。这套排序的唯一目的是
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
