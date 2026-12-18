//! 合成核心的单元测试。
//!
//! 全部用手工拼出来的 RAT 字节（`build()`），**不依赖真实数据** ——
//! 真实数据回归在 `tests/real_data.rs`。这样几何分支可以精确构造，
//! 也不会因为没有游戏资源而跳过。

use fmt_rat::Rat;

use super::{
    plan_frame, plan_frame_dual, plan_frame_with_prm, plan_quads, plan_quads_dual, scaled_side,
    PrmTable,
};
use crate::{Rect, SolidFill, TextureTable};

/// 一个手工构造对象记录的全部可变字段。
///
/// 用具名结构体而不是 8 元组：调用点全是 `Obj { pt: (229, 255), .. }` 这种，
/// 读起来不用数逗号，也不会把 `pt` 和 `stretch` 传反。
#[derive(Clone, Copy)]
struct Obj<'a> {
    name: &'a str,
    parent: i32,
    master: i32,
    /// 关键帧上的屏幕左上角
    pt: (i32, i32),
    /// 关键帧上的缩放百分比
    stretch: (i32, i32),
    diffuse: u32,
    /// 对象记录里的 `(center_x, center_y)`（缩放锚点/旋转中心）
    center: (i32, i32),
}

impl<'a> Obj<'a> {
    /// 最常见的情况：无父无 master、100% 缩放、满 alpha、位置 (0,0)。
    fn plain(name: &'a str) -> Self {
        Self {
            name,
            parent: -1,
            master: -1,
            pt: (0, 0),
            stretch: (100, 100),
            diffuse: 0xFFFF_FFFF,
            // 故意填一个「绝不可能等于 w/2」的值，用来证明它不参与矩形放置
            center: (7, 9),
        }
    }

    /// 指定位置。
    fn at(mut self, x: i32, y: i32) -> Self {
        self.pt = (x, y);
        self
    }

    /// 指定缩放百分比。
    fn scale(mut self, sx: i32, sy: i32) -> Self {
        self.stretch = (sx, sy);
        self
    }

    /// 指定 diffuse。
    fn diffuse(mut self, d: u32) -> Self {
        self.diffuse = d;
        self
    }

    /// 指定缩放锚点 `(center_x, center_y)`。
    fn center(mut self, x: i32, y: i32) -> Self {
        self.center = (x, y);
        self
    }

    /// 指定复制源。
    fn master(mut self, m: i32) -> Self {
        self.master = m;
        self
    }

    /// 指定分组父对象。
    fn parent(mut self, p: i32) -> Self {
        self.parent = p;
        self
    }
}

/// 拼一张最小的 RAT：每个对象**只有 1 个关键帧**（pos=0），
/// 所以采样结果就是原值，几何一目了然。
fn build(objs: &[Obj<'_>]) -> Rat {
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&100u32.to_le_bytes()); // frame
    b.extend_from_slice(&10u16.to_le_bytes()); // fade_in
    b.extend_from_slice(&20u16.to_le_bytes()); // fade_out
    b.extend_from_slice(&0x8202u32.to_le_bytes()); // priority
    b.extend_from_slice(&(objs.len() as u32).to_le_bytes());

    // 对象记录表
    for o in objs {
        let mut rec = [0u8; 32];
        let bytes = o.name.as_bytes();
        let n = bytes.len().min(31);
        rec[..n].copy_from_slice(&bytes[..n]);
        b.extend_from_slice(&rec);
        b.extend_from_slice(&o.parent.to_le_bytes());
        b.extend_from_slice(&o.master.to_le_bytes());
        b.extend_from_slice(&0x3000u32.to_le_bytes()); // state
        b.extend_from_slice(&(-1i32).to_le_bytes()); // buttonID
        // 默认的 center 故意填一个「绝不可能等于 w/2」的值，用来证明它不参与几何
        b.extend_from_slice(&o.center.0.to_le_bytes());
        b.extend_from_slice(&o.center.1.to_le_bytes());
    }
    // 关键帧轨道（每对象 1 帧）
    for (i, o) in objs.iter().enumerate() {
        b.extend_from_slice(&(i as u32).to_le_bytes()); // owner
        b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
        let mut key = [0u8; 40];
        key[0..4].copy_from_slice(&0i32.to_le_bytes()); // pos = 0
        key[4..8].copy_from_slice(&o.diffuse.to_le_bytes());
        // yaw/pitch/roll 留 0（本层忽略它们）
        key[20..24].copy_from_slice(&o.stretch.0.to_le_bytes());
        key[24..28].copy_from_slice(&o.stretch.1.to_le_bytes());
        key[28..32].copy_from_slice(&(-1i32).to_le_bytes()); // soundID
        key[32..36].copy_from_slice(&o.pt.0.to_le_bytes());
        key[36..40].copy_from_slice(&o.pt.1.to_le_bytes());
        b.extend_from_slice(&key);
    }
    Rat::parse(&b).expect("手工构造的 RAT 必须合法")
}

fn table(pairs: &[(&str, u32, u32)]) -> TextureTable {
    let mut t = TextureTable::new();
    for (n, w, h) in pairs {
        t.insert(n, *w, *h);
    }
    t
}

// ---------------------------------------------------------------- 缩放

#[test]
fn scaled_side_is_integer_percent_and_floors_like_the_reference() {
    assert_eq!(scaled_side(640, 100), 640);
    assert_eq!(scaled_side(600, 108), 648);
    assert_eq!(scaled_side(182, 150), 273);
    // 132 * 20 / 100 = 26.4 → 26（与 probe_rat.py 的整除一致，不四舍五入）
    assert_eq!(scaled_side(132, 20), 26);
    assert_eq!(scaled_side(640, 1), 6); // 6.4 → 6
}

#[test]
fn zero_or_negative_percent_means_zero_size_not_one() {
    // stretchY=0 是真实的 0 倍缩放（docs/28 §5.3），不是「未设置」
    assert_eq!(scaled_side(480, 0), 0);
    // 畸形负数不当成「反向」，直接 0
    assert_eq!(scaled_side(480, -50), 0);
    // 底边长为 0 时不需要再乘
    assert_eq!(scaled_side(0, 300), 0);
}

#[test]
fn scaled_side_does_not_overflow_on_absurd_inputs() {
    // 被改坏的数据不能让这里 panic 或回绕
    assert_eq!(scaled_side(u32::MAX, i32::MAX), u32::MAX);
}

// ---------------------------------------------------------------- 几何

#[test]
fn dest_is_pt_xy_with_percentage_scaled_texture_size() {
    let rat = build(&[Obj::plain("a.t32").at(229, 255).scale(108, 100)]);
    let q = plan_quads(&rat, 0, |_| Some((600, 132)));
    assert_eq!(q.len(), 1);
    assert_eq!(
        q[0].dest,
        Rect::new(229, 255, 648, 132),
        "600×108% = 648，132×100% = 132"
    );
    assert_eq!(q[0].alpha, 255);
    assert!(q[0].visible);
}

#[test]
fn center_xy_never_affects_the_target_rect() {
    // build() 把所有对象的 center 都写成 (7, 9) —— 绝不可能等于 w/2。
    // 若实现里偷偷用 center 算位置，这条会立刻炸。
    let rat = build(&[Obj::plain("a.t32").at(100, 200)]);
    assert_eq!(
        (rat.objects()[0].center_x, rat.objects()[0].center_y),
        (7, 9)
    );
    let q = plan_quads(&rat, 0, |_| Some((640, 480)));
    assert_eq!(q[0].dest, Rect::new(100, 200, 640, 480));
}

#[test]
fn negative_positions_are_kept_i32_not_clamped() {
    // 对象被推到屏幕外是真实情况（宽 600 的对象放在 x=17 时右侧早已出屏）
    let rat = build(&[Obj::plain("a.t32").at(-40, -30)]);
    let q = plan_quads(&rat, 0, |_| Some((64, 64)));
    assert_eq!((q[0].dest.x, q[0].dest.y), (-40, -30));
    assert_eq!(q[0].dest.right(), 24);
    assert!(q[0].visible, "出屏一半仍要画，裁剪是渲染层的事");
    assert!(q[0].dest.intersects_screen(640, 480), "但仍和屏幕有重叠");
}

// ---------------------------------------------------------------- 可见性

#[test]
fn alpha_zero_is_invisible_but_still_listed() {
    let rat = build(&[
        Obj::plain("a.t32").diffuse(0x00FF_FFFF),
        Obj::plain("b.t32"),
    ]);
    let q = plan_quads(&rat, 0, |_| Some((10, 10)));
    assert_eq!(q.len(), 2, "不可见对象必须留在列表里，便于调试");
    assert!(!q[0].visible);
    assert_eq!(q[0].alpha, 0);
    assert!(q[1].visible);
    assert_eq!(q[1].alpha, 255);
}

#[test]
fn a_flattened_object_has_zero_area_and_is_invisible() {
    // stretchY=0：面积 0 所以不画，但 alpha 仍是 255 —— 两种「不画」要分得开
    let rat = build(&[Obj::plain("a.t32").at(229, 134).scale(150, 0)]);
    let q = plan_quads(&rat, 0, |_| Some((182, 181)));
    assert_eq!(q[0].alpha, 255, "alpha 是 255");
    assert_eq!(q[0].dest.h, 0, "但高是 0");
    assert!(!q[0].visible, "面积 0 时 visible 必须是 false");
    assert!(q[0].dest.is_empty());
}

#[test]
fn missing_texture_size_yields_an_invisible_zero_rect_not_a_panic() {
    let rat = build(&[Obj::plain("pteff01.prm").at(10, 10)]);
    // .prm 不是贴图：调用方拿不到尺寸，这里传 None
    let q = plan_quads(&rat, 0, |_| None);
    assert_eq!(q.len(), 1, "仍要留一条，否则『少对象』和『淡出』分不清");
    // 位置是已知的（来自关键帧），只有**尺寸**未知 —— 所以是「在 (10,10) 画一个 0×0」，
    // 不是「在 (0,0)」。保留位置让调试器能指出「这张图本该出现在哪儿」。
    assert_eq!(q[0].dest, Rect::new(10, 10, 0, 0));
    assert!(q[0].dest.is_empty());
    assert!(!q[0].visible);
}

// ---------------------------------------------------------------- tint

#[test]
fn tint_keeps_rgb_and_drops_alpha() {
    let rat = build(&[Obj::plain("a.t32").diffuse(0x80FF_0000)]);
    let q = plan_quads(&rat, 0, |_| Some((8, 8)));
    assert_eq!(q[0].alpha, 0x80);
    assert_eq!(q[0].tint, 0x00FF_0000, "alpha 不重复存进 tint");
}

// ---------------------------------------------------------------- 顺序

#[test]
fn quads_follow_object_array_order_never_sorted() {
    // 三个对象，名字故意按「和 z 序相反」的顺序给：
    // 若实现偷偷按名字/priority/buttonID 排过序，这条会炸。
    let rat = build(&[
        Obj::plain("z_top.t32"),
        Obj::plain("m_mid.t32"),
        Obj::plain("a_bottom.t32"),
    ]);
    let q = plan_quads(&rat, 0, |_| Some((10, 10)));
    let order: Vec<usize> = q.iter().map(|x| x.source_object).collect();
    assert_eq!(order, [0, 1, 2], "必须原样按数组顺序");
    let names: Vec<&str> = q
        .iter()
        .map(|x| rat.objects()[x.source_object].name.as_str())
        .collect();
    assert_eq!(names, ["z_top.t32", "m_mid.t32", "a_bottom.t32"]);
}

#[test]
fn parent_grouping_does_not_reorder_or_inherit_anything() {
    // 子对象 lParent=0，但它排在父对象**后面**、且几何完全独立。
    // 「分组 = 把子对象挪到父对象紧后面」或「子对象继承父的变换」都会让这条炸。
    let rat = build(&[
        Obj::plain("parent.tbm"),
        Obj::plain("other.t32").at(50, 50),
        Obj::plain("child.t32").parent(0).at(300, 400),
    ]);
    let q = plan_quads(&rat, 0, |_| Some((20, 20)));
    assert_eq!(q[2].source_object, 2, "子对象仍在第 3 个位置");
    assert_eq!(
        q[2].dest,
        Rect::new(300, 400, 20, 20),
        "子对象用**自己的** pt，不叠加父对象的 (0,0)"
    );
}

// ---------------------------------------------------------------- lMaster

#[test]
fn master_copies_share_one_texture_slot() {
    // obj1/2 是 obj0 的副本：三个 quad 都指向同一个贴图下标
    let rat = build(&[
        Obj::plain("pkchap01.tbm"),
        Obj::plain("pkchap01.tbm").master(0).at(10, 0),
        Obj::plain("pkchap01.tbm").master(0).at(20, 0),
    ]);
    let q = plan_quads(&rat, 0, |_| Some((640, 90)));
    assert_eq!(q.len(), 3);
    assert!(q.iter().all(|x| x.texture == 0), "副本必须复用真身的贴图槽");
    // 但位置各用各的关键帧
    assert_eq!(q[1].dest.x, 10);
    assert_eq!(q[2].dest.x, 20);
}

// ---------------------------------------------------------------- plan_frame

#[test]
fn plan_frame_texture_list_is_frame_independent_and_stable() {
    let rat = build(&[
        Obj::plain("a.t32"),
        Obj::plain("b.t32").diffuse(0x00FF_FFFF), // 这一帧不可见
    ]);
    let tb = table(&[("a.t32", 10, 10), ("b.t32", 20, 20)]);
    let p0 = plan_frame(&rat, 0, &tb);
    let p99 = plan_frame(&rat, 99, &tb);
    assert_eq!(p0.textures, ["a.t32", "b.t32"]);
    assert_eq!(
        p0.textures, p99.textures,
        "贴图表不能随时刻变化，否则下标会指错图"
    );
    // 不可见的 b.t32 仍然在表里（它只是这一帧不画）
    assert_eq!(p0.quads.len(), 2);
    assert_eq!(p0.visible_quads().count(), 1);
}

#[test]
fn plan_frame_uses_the_caller_table_for_sizes() {
    let rat = build(&[Obj::plain("pteff03.t32").at(17, 88).scale(108, 100)]);
    let tb = table(&[("pteff03.t32", 600, 132)]);
    let p = plan_frame(&rat, 0, &tb);
    assert_eq!(p.quads[0].dest, Rect::new(17, 88, 648, 132));
    assert_eq!(p.quads[0].texture, 0);
    assert_eq!(p.textures[p.quads[0].texture], "pteff03.t32");
}

#[test]
fn plan_frame_is_case_insensitive_about_the_table() {
    let rat = build(&[Obj::plain("Pkchap01.tbm")]);
    let tb = table(&[("pkchap01.tbm", 640, 90)]);
    let p = plan_frame(&rat, 0, &tb);
    assert_eq!(p.quads[0].dest, Rect::new(0, 0, 640, 90));
}

#[test]
fn plan_frame_with_an_empty_table_still_lists_every_texture() {
    let rat = build(&[Obj::plain("a.t32")]);
    let p = plan_frame(&rat, 0, &TextureTable::new());
    assert_eq!(p.textures, ["a.t32"]);
    assert_eq!(p.quads.len(), 1);
    assert!(!p.quads[0].visible, "没有尺寸就画不出来");
    assert_eq!(p.quads[0].dest, Rect::zero());
}

#[test]
fn plan_frame_on_an_empty_rat_is_an_empty_plan() {
    let rat = build(&[]);
    let p = plan_frame(&rat, 0, &TextureTable::new());
    assert!(p.textures.is_empty());
    assert!(p.quads.is_empty());
    assert_eq!(p.references_to("anything"), 0);
}

#[test]
fn references_to_counts_quads_per_texture() {
    let rat = build(&[
        Obj::plain("a.t32"),
        Obj::plain("a.t32").master(0).at(1, 0),
        Obj::plain("b.t32").at(2, 0),
    ]);
    let tb = table(&[("a.t32", 4, 4), ("b.t32", 4, 4)]);
    let p = plan_frame(&rat, 0, &tb);
    assert_eq!(p.references_to("a.t32"), 2);
    assert_eq!(p.references_to("b.t32"), 1);
    assert_eq!(p.references_to("c.t32"), 0);
}

#[test]
fn quad_area_is_the_pixel_count_of_the_target_rect() {
    let rat = build(&[Obj::plain("a.t32")]);
    let q = plan_quads(&rat, 0, |_| Some((640, 480)));
    assert_eq!(q[0].area(), 640 * 480);
}

// ---------------------------------------------------------------- 双时间轴采样

fn build_with_keys(objs: &[(&str, u32, &[(i32, i32, i32)])]) -> Rat {
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&100u32.to_le_bytes()); // frame
    b.extend_from_slice(&10u16.to_le_bytes()); // fade_in
    b.extend_from_slice(&20u16.to_le_bytes()); // fade_out
    b.extend_from_slice(&0x8202u32.to_le_bytes()); // priority
    b.extend_from_slice(&(objs.len() as u32).to_le_bytes());

    for (name, state, _) in objs {
        let mut rec = [0u8; 32];
        let bytes = name.as_bytes();
        let n = bytes.len().min(31);
        rec[..n].copy_from_slice(&bytes[..n]);
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes()); // parent
        b.extend_from_slice(&(-1i32).to_le_bytes()); // master
        b.extend_from_slice(&state.to_le_bytes()); // state
        b.extend_from_slice(&(-1i32).to_le_bytes()); // buttonID
        b.extend_from_slice(&0i32.to_le_bytes()); // center_x
        b.extend_from_slice(&0i32.to_le_bytes()); // center_y
    }

    for (i, (_, _, keys)) in objs.iter().enumerate() {
        b.extend_from_slice(&(i as u32).to_le_bytes()); // owner
        b.extend_from_slice(&(keys.len() as u32).to_le_bytes()); // keyCount
        for &(pos, pt_x, pt_y) in *keys {
            let mut key = [0u8; 40];
            key[0..4].copy_from_slice(&pos.to_le_bytes());
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            key[20..24].copy_from_slice(&100i32.to_le_bytes());
            key[24..28].copy_from_slice(&100i32.to_le_bytes());
            key[28..32].copy_from_slice(&(-1i32).to_le_bytes());
            key[32..36].copy_from_slice(&pt_x.to_le_bytes());
            key[36..40].copy_from_slice(&pt_y.to_le_bytes());
            b.extend_from_slice(&key);
        }
    }
    Rat::parse(&b).expect("手工构造的双时间轴 RAT 必须合法")
}

#[test]
fn plan_quads_dual_routes_state_bit_3_to_loop_tick_and_others_to_effect_tick() {
    let rat = build_with_keys(&[
        ("effect.t32", 0x3000, &[(0, 0, 0), (100, 100, 200)]),
        ("looped.t32", 0x3008, &[(0, 0, 0), (100, 300, 400)]),
    ]);

    // effect_tick = 20 → effect.t32 在 (20, 40)
    // loop_tick   = 50 → looped.t32 在 (150, 200)
    let quads = plan_quads_dual(&rat, 20, 50, |_| Some((10, 10)));
    assert_eq!(quads.len(), 2);
    assert_eq!(quads[0].dest, Rect::new(20, 40, 10, 10));
    assert_eq!(quads[1].dest, Rect::new(150, 200, 10, 10));
}

#[test]
fn plan_frame_dual_routes_state_bit_3_to_loop_tick_and_others_to_effect_tick() {
    let rat = build_with_keys(&[
        ("effect.t32", 0x3000, &[(0, 0, 0), (100, 100, 200)]),
        ("looped.t32", 0x3008, &[(0, 0, 0), (100, 300, 400)]),
    ]);
    let tb = table(&[("effect.t32", 16, 16), ("looped.t32", 32, 32)]);

    let plan = plan_frame_dual(&rat, 25, 75, &tb);
    assert_eq!(plan.textures, ["effect.t32", "looped.t32"]);
    assert_eq!(plan.quads.len(), 2);
    assert_eq!(plan.quads[0].dest, Rect::new(25, 50, 16, 16));
    assert_eq!(plan.quads[1].dest, Rect::new(225, 300, 32, 32));
}

// ---------------------------------------------------------------- .prm（无贴图实色图元）

/// 拼一个 `.prm`：magic + 5 个 u32 头字段 + rect + 顶点表（`size = 0x28 + 8*N`）。
///
/// # 为什么这里**再写一遍**构造代码，而不复用 `fmt-prm` 测试里的 builder
///
/// 这条测试要证明的是「合成层吃的是**真正被 parse 过**的文件字节」，
/// 不是「两个模块共用一份可能一起写错的字节布局」。两边各写一遍，
/// 只要有一边把字段顺序记错了，测试立刻红 —— 这正是我们要的。
fn prm_bytes(state: u32, rect: (i32, i32, i32, i32), verts: &[(i32, i32)], prim_type: u32) -> Vec<u8> {
    prm_bytes_with_aux(state, 0x0000_E000, rect, verts, prim_type)
}

/// 同 [`prm_bytes`]，但显式给文件头 `+0x08`（`aux` = 原版 `CGObj+0x0C` priority）。
fn prm_bytes_with_aux(
    state: u32,
    aux: u32,
    rect: (i32, i32, i32, i32),
    verts: &[(i32, i32)],
    prim_type: u32,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"PRM ");
    out.extend_from_slice(&state.to_le_bytes());
    out.extend_from_slice(&aux.to_le_bytes()); // aux = CGObj+0x0C priority
    out.extend_from_slice(&0x7FFF_FFFFu32.to_le_bytes()); // static diffuse
    out.extend_from_slice(&prim_type.to_le_bytes());
    out.extend_from_slice(&(verts.len() as u32).to_le_bytes());
    out.extend_from_slice(&rect.0.to_le_bytes());
    out.extend_from_slice(&rect.1.to_le_bytes());
    out.extend_from_slice(&rect.2.to_le_bytes());
    out.extend_from_slice(&rect.3.to_le_bytes());
    for (x, y) in verts {
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&y.to_le_bytes());
    }
    assert_eq!(out.len(), 0x28 + 8 * verts.len());
    out
}

/// 发行数据里 `.prm` 的真实几何：`(0,0)(640,0)(0,480)(640,480)`、rect 640×480、类型 5。
fn fullscreen_prm(state: u32) -> Vec<u8> {
    prm_bytes(
        state,
        (0, 0, 640, 480),
        &[(0, 0), (640, 0), (0, 480), (640, 480)],
        5,
    )
}

/// 把字节**真解析一遍**再装表（`PrmTable::insert` 会拒绝画不出来的文件）。
fn prm_table(name: &str, bytes: &[u8]) -> PrmTable {
    let mut t = PrmTable::new();
    let prm = fmt_prm::parse(bytes).expect("测试用的 .prm 必须合法");
    assert!(t.insert(name, &prm), "{name} 应该能进表");
    t
}

/// **本次任务的核心回归靶子**：`.prm` 对象必须产出 1 个全屏实色四边形。
///
/// # 变异检验
///
/// 把 `plan_quads_dual_with_prm` 里的 `.prm` 分支删掉（退回「`.prm` 不是贴图，
/// 所以不产出四边形」那个旧行为），这条测试**立刻变红**：
/// `solid` 会变成 `None`、`dest` 会退化成面积 0、`visible` 会变成 `false`。
/// 这就是「不再整个丢掉 `.prm`」这件事的可执行判据。
#[test]
fn prm_object_produces_one_fullscreen_solid_quad() {
    let rat = build(&[Obj::plain("mask.prm").diffuse(0x7F00_0000)]);
    let prms = prm_table("mask.prm", &fullscreen_prm(0x0100_0100));

    // 贴图表里没有 mask.prm（它不是贴图），几何必须完全来自 .prm 文件
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &prms);
    assert_eq!(plan.quads.len(), 1, "一个 .prm 对象产出一条 quad");
    let q = &plan.quads[0];
    assert_eq!(q.source_object, 0);
    assert_eq!(
        q.dest,
        Rect::new(0, 0, 640, 480),
        "几何来自文件顶点（640×480 写死在 .prm 里），不是贴图尺寸"
    );
    assert_eq!(q.alpha, 0x7F, "alpha 来自该 tick 的关键帧 diffuse 高字节");
    assert_eq!(q.tint, 0x000000, "RGB 也来自关键帧（这里全黑）");
    assert_eq!(q.argb(), 0x7F00_0000, "AARRGGBB 拼回来是 50% 黑");
    assert_eq!(
        q.solid,
        Some(SolidFill { additive: false }),
        "实色填充：不带加法位"
    );
    assert!(q.visible, "alpha != 0 且面积 != 0 → 必须画");
    // 名字槽位仍然指得回 .prm，诊断链不断
    assert_eq!(plan.textures[q.texture], "mask.prm");
}

/// **变异靶子（反向）**：不传 `PrmTable` 时，`.prm` 必须退回旧行为。
///
/// 这条钉住的是「既有调用点一行都不用改」：`apps/desktop` 现在就是靠贴图表里
/// 塞一个 640×480 的兜底尺寸来画 `.prm` 的，若本层改成「不传表也硬算 640×480」，
/// 那些地方会突然多画一张实色黑图。
#[test]
fn prm_without_a_table_keeps_the_old_invisible_placeholder() {
    let rat = build(&[Obj::plain("mask.prm").at(10, 10)]);
    let plan = plan_frame(&rat, 0, &TextureTable::new());
    assert_eq!(plan.quads.len(), 1, "仍要留一条（不能静默丢对象）");
    let q = &plan.quads[0];
    assert_eq!(q.solid, None, "没有 .prm 表 → 不是实色图元");
    assert_eq!(q.dest, Rect::new(10, 10, 0, 0), "尺寸未知 → 面积 0，位置保留");
    assert!(!q.visible);
}

/// `.prm` 的加法混合位（`state & 0x2`）必须一路传到四边形上。
///
/// 原版 `0x6208DCxx`：`DESTBLEND = flags & 2 ? ONE : INVSRCALPHA`。
/// 漏掉这一位，`pteff01.prm`（标题的加法白光）会被画成黑块。
#[test]
fn prm_additive_bit_reaches_the_quad() {
    let rat = build(&[
        Obj::plain("normal.prm"),
        Obj::plain("additive.prm"),
        Obj::plain("plain.t32"),
    ]);
    let mut prms = PrmTable::new();
    prms.insert(
        "normal.prm",
        &fmt_prm::parse(&fullscreen_prm(0x0100_0100)).unwrap(),
    );
    prms.insert(
        "additive.prm",
        &fmt_prm::parse(&fullscreen_prm(0x0100_0002)).unwrap(),
    );
    // 顺序现在由资源头 priority 决定（docs/152）：`.prm` 的 aux 在 `prm_bytes`
    // 里是 0xE000，给贴图一个更高的头 priority（0xE001）→ 仍排在两个 .prm 之后。
    let mut tb = table(&[("plain.t32", 8, 8)]);
    tb.insert_with_priority("plain.t32", 8, 8, 0x0000_E001);

    let plan = plan_frame_with_prm(&rat, 0, &tb, &prms);
    assert_eq!(
        plan.quads[0].solid,
        Some(SolidFill { additive: false }),
        "state & 0x2 == 0 → INVSRCALPHA"
    );
    assert_eq!(
        plan.quads[1].solid,
        Some(SolidFill { additive: true }),
        "state & 0x2 != 0 → DESTBLEND = ONE（加法混合）"
    );
    assert_eq!(plan.quads[2].solid, None, "普通贴图不带实色填充");
}

/// `.prm` 的次序同样是**文件头 priority**（`aux` → `CPRMObj::Open` 写 `CGObj+0x0C`），
/// 不是「是特效所以永远在最上/最下」。
///
/// 实测 `poscr01.rat`：`poeff09.prm` 的 aux = 0xA000、`pobase.tbm` 头 = 0xA001
/// ⇒ 黑底板最先画、面板盖在它上面（`docs/152` 的全库扫描）。这条合成测试用同样的
/// 形状：`back.prm` aux=0xE000 < 面板贴图头 0xE001 < `front.prm` aux=0xE002。
///
/// 旧版本叫 `prm_quad_keeps_its_object_list_position`，断言「数组序 obj0 → obj1 → obj2」；
/// 那是 `docs/149`/`docs/102` 之前的错误前提（数组下标不是原版排序键），现按资源头
/// priority 改写（不删断言）。
#[test]
fn prm_draws_below_a_panel_with_higher_header_priority() {
    let rat = build(&[
        Obj::plain("back.prm"),
        Obj::plain("panel.tbm"),
        Obj::plain("front.prm"),
    ]);
    let mut prms = PrmTable::new();
    prms.insert(
        "back.prm",
        &fmt_prm::parse(&prm_bytes_with_aux(
            0x0100_0100,
            0x0000_E000,
            (0, 0, 640, 480),
            &[(0, 0), (640, 0), (0, 480), (640, 480)],
            5,
        ))
        .unwrap(),
    );
    prms.insert(
        "front.prm",
        &fmt_prm::parse(&prm_bytes_with_aux(
            0x0100_0100,
            0x0000_E002,
            (0, 0, 640, 480),
            &[(0, 0), (640, 0), (0, 480), (640, 480)],
            5,
        ))
        .unwrap(),
    );
    let mut tb = table(&[("panel.tbm", 100, 50)]);
    tb.insert_with_priority("panel.tbm", 100, 50, 0x0000_E001);

    let plan = plan_frame_with_prm(&rat, 0, &tb, &prms);
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    assert_eq!(
        order,
        [0, 1, 2],
        "back.prm(0xE000) → panel.tbm(0xE001) → front.prm(0xE002)：按资源头 priority 升序"
    );
    assert!(
        plan.quads[0].solid.is_some(),
        "aux=0xE000 的黑底板必须排在最前（最底层），它盖不到后面 priority 0xE001 的面板"
    );
    assert_eq!(
        plan.quads[1].solid, None,
        "面板贴在 .prm 之后 → 画在它上面"
    );
    assert_eq!(
        plan.quads[2].source_object, 2,
        "front.prm 的 aux=0xE002 最高 → 画在面板之上（.prm 不是「永远在底」）"
    );
    assert!(
        plan.quads[2].solid.is_some(),
        "front.prm 仍然是实色图元（aux 只进入排序键，不改变几何/混合）"
    );
}

/// 几何来自**文件**：换一组顶点就换一组矩形，不是「.prm 一律 640×480」。
#[test]
fn prm_geometry_comes_from_the_file_bytes() {
    let rat = build(&[Obj::plain("small.prm")]);
    let bytes = prm_bytes(
        0x0100_0100,
        (10, 20, 110, 220),
        &[(10, 20), (110, 20), (10, 220), (110, 220)],
        5,
    );
    let prms = prm_table("small.prm", &bytes);
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &prms);
    assert_eq!(plan.quads[0].dest, Rect::new(10, 20, 100, 200));
}

/// `.prm` 与贴图共用**同一套**对象变换（`pt` / `center` / `stretch`）。
#[test]
fn prm_follows_the_same_object_transform_as_textures() {
    let rat = build(&[Obj::plain("mask.prm").at(10, 20).scale(50, 50).center(320, 240)]);
    let prms = prm_table("mask.prm", &fullscreen_prm(0x0100_0100));
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &prms);
    // x = pt_x + center_x*(100-50)/100 + 0*50/100 = 10 + 160 = 170
    // y = 20 + 240*0.5 + 0 = 140；w = 640*50% = 320；h = 480*50% = 240
    assert_eq!(plan.quads[0].dest, Rect::new(170, 140, 320, 240));
}

/// 淡到 `alpha == 0` 的 `.prm` 仍然留在列表里、但不可见（与贴图同一判据）。
#[test]
fn prm_with_zero_alpha_is_listed_but_invisible() {
    let rat = build(&[Obj::plain("mask.prm").diffuse(0x00FF_FFFF)]);
    let prms = prm_table("mask.prm", &fullscreen_prm(0x0100_0100));
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &prms);
    assert_eq!(plan.quads.len(), 1);
    assert_eq!(plan.quads[0].alpha, 0);
    assert!(plan.quads[0].solid.is_some(), "仍然是实色图元，只是这一帧全透明");
    assert!(!plan.quads[0].visible, "alpha == 0 不提交顶点");
}

/// 画不出来的 `.prm`（非三角带 / 退化几何）**不进表**，也不会假装成 640×480。
#[test]
fn unsupported_prm_files_are_rejected_instead_of_guessed() {
    // 1) 图元类型不是 TRIANGLESTRIP
    let quad_not_strip = prm_bytes(
        0x0100_0100,
        (0, 0, 640, 480),
        &[(0, 0), (640, 0), (0, 480), (640, 480)],
        4,
    );
    let mut t = PrmTable::new();
    assert!(
        !t.insert("x.prm", &fmt_prm::parse(&quad_not_strip).unwrap()),
        "非三角带不画"
    );
    assert!(t.is_empty());

    // 2) 退化几何（四个点都在同一条竖线上）
    let degenerate = prm_bytes(
        0x0100_0100,
        (0, 0, 0, 480),
        &[(5, 0), (5, 100), (5, 200), (5, 480)],
        5,
    );
    assert!(!t.insert("y.prm", &fmt_prm::parse(&degenerate).unwrap()));
    assert!(t.is_empty());

    // 退化成「普通对象 + 无尺寸」而不是被硬塞一个全屏矩形
    let rat = build(&[Obj::plain("x.prm")]);
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &t);
    assert_eq!(plan.quads[0].solid, None);
    assert!(!plan.quads[0].visible);
}

/// `PrmTable` 按小写名查，且重复登记只留一条（与 `TextureTable` 同一约定）。
#[test]
fn prm_table_lookup_is_case_insensitive() {
    let rat = build(&[Obj::plain("PTEFF01.PRM")]);
    let prms = prm_table("PTEFF01.PRM", &fullscreen_prm(0x0100_0002));
    assert_eq!(prms.get("pteff01.prm").map(|q| q.additive), Some(true));
    assert_eq!(prms.get("PTEFF01.PRM").map(|q| q.additive), Some(true));
    assert_eq!(prms.len(), 1);
    // 对象名大小写与表不同也能命中（容器侧同样大小写不敏感）
    let plan = plan_frame_with_prm(&rat, 0, &TextureTable::new(), &prms);
    assert!(plan.quads[0].solid.is_some());
}

// ---------------------------------------------------------------- 绘制顺序（docs/152）

/// 贴图子对象：按 `TextureTable` 里登记的**贴图头 priority** 升序，不是 `.rat` 数组序。
///
/// 变异：把 `plan_frame_dual_with_prm` 里的 `sort_by_key` 删掉（或改降序）→ 本测试红。
#[test]
fn quads_sort_by_registered_texture_header_priority_ascending() {
    let rat = build(&[
        Obj::plain("z_high.t32"),
        Obj::plain("m_mid.t32"),
        Obj::plain("a_low.t32"),
    ]);
    let mut tb = TextureTable::new();
    // 下标 = collect_textures 的首次出现顺序，与数组序相同：z=0, m=1, a=2。
    assert_eq!(tb.insert_with_priority("z_high.t32", 10, 10, 0x300), 0);
    assert_eq!(tb.insert_with_priority("m_mid.t32", 10, 10, 0x200), 1);
    assert_eq!(tb.insert_with_priority("a_low.t32", 10, 10, 0x100), 2);

    let plan = plan_frame(&rat, 0, &tb);
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    assert_eq!(order, [2, 1, 0], "priority 0x100 → 0x200 → 0x300（数组序的反序）");
    // 只是重排 quad：textures 名字表仍是 collect_textures 的数组序，quad.texture 指向它。
    assert_eq!(plan.textures, ["z_high.t32", "m_mid.t32", "a_low.t32"]);
    assert_eq!(plan.quads[0].texture, 2);
    assert_eq!(plan.quads[1].texture, 1);
    assert_eq!(plan.quads[2].texture, 0);
    // 重排不增不减、几何/可见性不动。
    assert_eq!(plan.quads.len(), 3);
    assert!(plan.quads.iter().all(|q| q.visible && q.dest == Rect::new(0, 0, 10, 10)));
}

/// 同 priority 的 tie：原版是 `(+0x2C=0, 堆指针)` —— 指针序不可复现，本层**稳定保持
/// `.rat` 对象数组序**（`source_object` 升序）。全 0 / 全未登记也一样退回数组序。
#[test]
fn equal_priority_uses_object_array_order_as_the_documented_tie_fallback() {
    let rat = build(&[
        Obj::plain("a.t32"),
        Obj::plain("b.t32"),
        Obj::plain("c.t32"),
        Obj::plain("d.t32"),
    ]);
    // 混合：0x200 / 0x100 / 0x200 / 0x100 → 0x100 组保持数组序（1 在 3 前），
    // 0x200 组保持数组序（0 在 2 前）。
    let mut mixed = TextureTable::new();
    mixed.insert_with_priority("a.t32", 8, 8, 0x200);
    mixed.insert_with_priority("b.t32", 8, 8, 0x100);
    mixed.insert_with_priority("c.t32", 8, 8, 0x200);
    mixed.insert_with_priority("d.t32", 8, 8, 0x100);
    let order: Vec<usize> = plan_frame(&rat, 0, &mixed)
        .quads
        .iter()
        .map(|q| q.source_object)
        .collect();
    assert_eq!(order, [1, 3, 0, 2], "同值组内 = 数组序；组间 = priority 升序");

    // 全部显式登记为 0：与数组序逐项相同。
    let mut all_zero = TextureTable::new();
    for n in ["a.t32", "b.t32", "c.t32", "d.t32"] {
        all_zero.insert_with_priority(n, 8, 8, 0);
    }
    let order: Vec<usize> = plan_frame(&rat, 0, &all_zero)
        .quads
        .iter()
        .map(|q| q.source_object)
        .collect();
    assert_eq!(order, [0, 1, 2, 3], "头 priority 全 0 ⇒ 同值 tie ⇒ 数组序");

    // 全都没登记（旧 `insert`）：按 0 处理 ⇒ 同样是数组序（旧调用方行为不变）。
    let unknown = table(&[("a.t32", 8, 8), ("b.t32", 8, 8), ("c.t32", 8, 8), ("d.t32", 8, 8)]);
    let order: Vec<usize> = plan_frame(&rat, 0, &unknown)
        .quads
        .iter()
        .map(|q| q.source_object)
        .collect();
    assert_eq!(order, [0, 1, 2, 3], "未登记 priority ⇒ 按 0 ⇒ 数组序");
}

/// `.prm` 与贴图在**同一个 priority 序列**里：`.prm` 的 aux（文件头 +0x08）就是
/// `CPRMObj::Open` 写进 `CGObj+0x0C` 的排序主键（`docs/98` / `docs/102` / `docs/152`）。
#[test]
fn prm_file_header_priority_joins_the_same_sort_as_textures() {
    let rat = build(&[
        Obj::plain("panel.tbm"),
        Obj::plain("mask.prm"),
        Obj::plain("other.tbm"),
    ]);
    let mut tb = TextureTable::new();
    tb.insert_with_priority("panel.tbm", 100, 50, 0x500);
    tb.insert_with_priority("other.tbm", 100, 50, 0x300);
    let mut prms = PrmTable::new();
    // aux 0x400：位于 0x300 与 0x500 之间。
    assert!(prms.insert(
        "mask.prm",
        &fmt_prm::parse(&prm_bytes_with_aux(
            0x0100_0100,
            0x400,
            (0, 0, 640, 480),
            &[(0, 0), (640, 0), (0, 480), (640, 480)],
            5
        ))
        .unwrap()
    ));
    assert_eq!(prms.priority_of("mask.prm"), Some(0x400));
    assert_eq!(prms.priority_of("MASK.PRM"), Some(0x400));

    let plan = plan_frame_with_prm(&rat, 0, &tb, &prms);
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    assert_eq!(order, [2, 1, 0], "other.tbm(0x300) → mask.prm(0x400) → panel.tbm(0x500)");
    assert_eq!(
        plan.quads[1].solid,
        Some(SolidFill { additive: false }),
        "mask.prm 还是实色图元，只是排序键来自 aux"
    );
    // 同一个 .prm 用另一个 aux 再登记一次：位置跟着 aux 动（不是按名字/下标排）。
    let mut prms_hi = PrmTable::new();
    assert!(prms_hi.insert(
        "mask.prm",
        &fmt_prm::parse(&prm_bytes_with_aux(
            0x0100_0100,
            0x900,
            (0, 0, 640, 480),
            &[(0, 0), (640, 0), (0, 480), (640, 480)],
            5
        ))
        .unwrap()
    ));
    let order: Vec<usize> = plan_frame_with_prm(&rat, 0, &tb, &prms_hi)
        .quads
        .iter()
        .map(|q| q.source_object)
        .collect();
    assert_eq!(order, [2, 0, 1], "aux=0x900 比两张贴图都高 → mask.prm 最后画（最上）");

    // 没有 priority 的手工 `insert_quad`：按 0 → 排在已登记 priority 的贴图之前。
    let mut manual = PrmTable::new();
    manual.insert_quad(
        "mask.prm",
        fmt_rat_scene_prm_quad_for_test(),
    );
    assert_eq!(manual.priority_of("mask.prm"), None);
    let order: Vec<usize> = plan_frame_with_prm(&rat, 0, &tb, &manual)
        .quads
        .iter()
        .map(|q| q.source_object)
        .collect();
    assert_eq!(order, [1, 2, 0], "未登记 priority 的 .prm 按 0 → 最先画");
}

/// 手工 `PrmQuad`（`insert_quad` 路径用）：全屏 640×480、非加法。
fn fmt_rat_scene_prm_quad_for_test() -> crate::PrmQuad {
    let prm = fmt_prm::parse(&fullscreen_prm(0x0100_0100)).unwrap();
    crate::PrmQuad::from_prm(&prm).expect("模板 .prm 必须可转成 PrmQuad")
}

/// `plan_quads_*`（闭包形态）没有 priority 信息：仍严格按对象数组序。
#[test]
fn closure_based_plan_quads_stays_in_object_array_order() {
    let rat = build(&[Obj::plain("z.t32"), Obj::plain("m.t32"), Obj::plain("a.t32")]);
    let q = plan_quads(&rat, 0, |_| Some((10, 10)));
    let order: Vec<usize> = q.iter().map(|x| x.source_object).collect();
    assert_eq!(order, [0, 1, 2], "闭包形态不支持 priority，保持数组序");
}
