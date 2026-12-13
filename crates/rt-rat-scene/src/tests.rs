//! 单元测试：`Rect` / `SceneQuad` / `ScenePlan` 上的纯函数。
//!
//! 几何与顺序的测试留在各自模块里（`plan.rs` / `table.rs` / `text.rs`），
//! 这里只覆盖「不依赖 RAT 解析」的那部分。

use crate::{Rect, ScenePlan, SceneQuad, SolidFill, SCREEN_HEIGHT, SCREEN_WIDTH};

#[test]
fn screen_constants_are_the_game_resolution() {
    assert_eq!((SCREEN_WIDTH, SCREEN_HEIGHT), (640, 480));
}

#[test]
fn rect_edges_are_left_top_plus_size() {
    let r = Rect::new(229, 255, 182, 30);
    assert_eq!(r.right(), 411);
    assert_eq!(r.bottom(), 285);
    // 和 docs/28 §5.2 的几何证据对上：229 + 182/2 = 320（水平居中）
    assert_eq!(r.x + r.w as i32 / 2, 320);
}

#[test]
fn rect_edges_saturate_instead_of_overflowing() {
    let r = Rect::new(i32::MAX - 5, i32::MAX - 5, 100, 100);
    assert_eq!(r.right(), i32::MAX);
    assert_eq!(r.bottom(), i32::MAX);
}

#[test]
fn zero_rect_is_empty_and_has_no_screen_overlap() {
    let z = Rect::zero();
    assert!(z.is_empty());
    assert_eq!((z.x, z.y, z.w, z.h), (0, 0, 0, 0));
    assert!(!z.intersects_screen(SCREEN_WIDTH, SCREEN_HEIGHT));
}

#[test]
fn one_side_zero_is_enough_to_be_empty() {
    assert!(Rect::new(0, 0, 10, 0).is_empty());
    assert!(Rect::new(0, 0, 0, 10).is_empty());
    assert!(!Rect::new(0, 0, 1, 1).is_empty());
}

#[test]
fn a_rect_half_off_the_left_edge_still_intersects() {
    // 真实数据里有大量部分出屏的对象，它们必须照样被画出来
    let r = Rect::new(-100, 10, 200, 100);
    assert!(r.intersects_screen(SCREEN_WIDTH, SCREEN_HEIGHT));
}

#[test]
fn a_rect_fully_outside_does_not_intersect() {
    assert!(!Rect::new(-200, 0, 200, 100).intersects_screen(640, 480));
    assert!(!Rect::new(640, 0, 10, 10).intersects_screen(640, 480));
    assert!(!Rect::new(0, 480, 10, 10).intersects_screen(640, 480));
    // 紧贴右边界（x=639, w=1）仍然算重叠
    assert!(Rect::new(639, 0, 1, 1).intersects_screen(640, 480));
}

#[test]
fn scene_quad_area_multiplies_in_u64() {
    let q = SceneQuad {
        texture: 0,
        dest: Rect::new(0, 0, 640, 480),
        alpha: 255,
        tint: 0,
        solid: None,
        visible: true,
        source_object: 0,
    };
    assert_eq!(q.area(), 307_200);
    // 相乘不会因为宽高接近 u32::MAX 而回绕
    let huge = SceneQuad {
        dest: Rect::new(0, 0, u32::MAX, u32::MAX),
        ..q
    };
    assert_eq!(huge.area(), u64::from(u32::MAX) * u64::from(u32::MAX));
}

#[test]
fn visible_quads_filters_but_keeps_order() {
    let mk = |obj: usize, visible: bool| SceneQuad {
        texture: obj,
        dest: Rect::new(obj as i32, 0, 10, 10),
        alpha: if visible { 255 } else { 0 },
        tint: 0,
        solid: None,
        visible,
        source_object: obj,
    };
    let plan = ScenePlan {
        textures: vec!["a".into(), "b".into(), "c".into()],
        quads: vec![mk(0, true), mk(1, false), mk(2, true)],
    };
    let vis: Vec<usize> = plan.visible_quads().map(|q| q.source_object).collect();
    assert_eq!(vis, [0, 2]);
}

#[test]
fn empty_plan_has_nothing() {
    let p = ScenePlan::default();
    assert!(p.textures.is_empty());
    assert_eq!(p.visible_quads().count(), 0);
    assert_eq!(p.references_to("x"), 0);
}

/// `argb()` 必须是「`alpha` 与 `tint` 拼回去」—— 它是实色四边形提交给渲染层的颜色。
///
/// 这条同时钉住「同一个量只存一处」：若哪天有人往 `SceneQuad` 再加一个
/// `color` 字段，这里会强迫他说清楚两者谁说了算。
#[test]
fn argb_joins_alpha_and_tint_without_a_second_source_of_truth() {
    let q = SceneQuad {
        texture: 0,
        dest: Rect::new(0, 0, 640, 480),
        alpha: 0x7F,
        tint: 0x00AB_CDEF,
        solid: Some(SolidFill { additive: false }),
        visible: true,
        source_object: 0,
    };
    assert_eq!(q.argb(), 0x7FAB_CDEF);

    // tint 里若混进了 alpha 位也不该被双算（本层恒只存低 24 位，这里是防御性断言）
    let dirty = SceneQuad {
        tint: 0xFFAB_CDEF,
        ..q
    };
    assert_eq!(dirty.argb(), 0x7FAB_CDEF);
}

/// 贴图四边形的 `solid` 恒为 `None` —— 「实色」是特例，不是默认。
#[test]
fn solid_fill_defaults_to_none() {
    assert!(!SolidFill::default().additive);
    let q = SceneQuad {
        texture: 0,
        dest: Rect::zero(),
        alpha: 255,
        tint: 0,
        solid: None,
        visible: false,
        source_object: 0,
    };
    assert!(q.solid.is_none());
}
