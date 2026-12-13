//! `fmt-prm` 的自测：**手工拼的字节**，覆盖字段解析与全部错误分支。
//!
//! 真实 `pqeff00.prm` / `pteff01.prm` / `poeff09.prm` 的字节回归在
//! `tests/real_data.rs`（需要游戏资源目录，不存在就跳过）。
//!
//! 这里刻意用「自己拼字节」而不是读真实文件：错误分支（截断/坏 magic/0 顶点）
//! 在发行数据里**不会出现**，只能造出来。

use super::*;

/// 拼一个 `.prm`。`verts` 为空时把顶点数写成 `count`（可以故意和实际顶点数不一致）。
fn build(
    state: u32,
    aux: u32,
    static_diffuse: u32,
    prim_type: u32,
    rect: (i32, i32, i32, i32),
    verts: &[(i32, i32)],
    count: Option<u32>,
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&PRM_MAGIC);
    out.extend_from_slice(&state.to_le_bytes());
    out.extend_from_slice(&aux.to_le_bytes());
    out.extend_from_slice(&static_diffuse.to_le_bytes());
    out.extend_from_slice(&prim_type.to_le_bytes());
    out.extend_from_slice(&count.unwrap_or(verts.len() as u32).to_le_bytes());
    out.extend_from_slice(&rect.0.to_le_bytes());
    out.extend_from_slice(&rect.1.to_le_bytes());
    out.extend_from_slice(&rect.2.to_le_bytes());
    out.extend_from_slice(&rect.3.to_le_bytes());
    for (x, y) in verts {
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&y.to_le_bytes());
    }
    assert_eq!(
        out.len(),
        HEADER_LEN + VERTEX_LEN * verts.len(),
        "拼出来的长度必须符合 size = 0x28 + 8*N"
    );
    out
}

/// 发行数据里 `.prm` 的真实形状：`state=0x01000100`、恒等变换的 640×480 全屏四边形。
fn fullscreen(state: u32) -> Vec<u8> {
    build(
        state,
        0x0000_E000,
        0x7FFF_FFFF,
        PRIM_TRIANGLESTRIP,
        (0, 0, 640, 480),
        &[(0, 0), (640, 0), (0, 480), (640, 480)],
        None,
    )
}

// ---------------------------------------------------------------- 正常解析

#[test]
fn parse_reads_every_header_field_and_all_vertices() {
    let bytes = fullscreen(0x0100_0100);
    let prm = parse(&bytes).expect("合法 .prm");

    assert_eq!(prm.state, 0x0100_0100);
    assert_eq!(prm.aux, 0x0000_E000);
    assert_eq!(prm.static_diffuse, 0x7FFF_FFFF);
    assert_eq!(prm.prim_type, 5);
    assert_eq!(
        prm.rect,
        PrmRect {
            left: 0,
            top: 0,
            right: 640,
            bottom: 480
        }
    );
    assert_eq!(
        prm.verts,
        [
            PrmVertex { x: 0, y: 0 },
            PrmVertex { x: 640, y: 0 },
            PrmVertex { x: 0, y: 480 },
            PrmVertex { x: 640, y: 480 },
        ],
        "顶点顺序必须原样保留（三角带靠顺序决定两个三角形）"
    );
    assert_eq!(prm.vertex_count(), 4);
    assert_eq!(prm.file_len(), 72);
    assert_eq!(bytes.len(), prm.file_len(), "真实载荷正好是 0x28 + 8*4");
}

#[test]
fn triangle_strip_is_the_supported_primitive() {
    let prm = parse(&fullscreen(0x0100_0100)).expect("合法 .prm");
    assert!(prm.is_triangle_strip(), "prim_type=5 是 TRIANGLESTRIP");
    assert_eq!(prm.prim_type, PRIM_TRIANGLESTRIP);

    // 换成别的图元类型：照样解析（不报错），但明确「不是本 crate 支持的形状」
    let other = build(
        0,
        0,
        0,
        4,
        (0, 0, 640, 480),
        &[(0, 0), (640, 0), (0, 480)],
        None,
    );
    let prm = parse(&other).expect("未知图元类型也要能读出来");
    assert!(!prm.is_triangle_strip());
}

#[test]
fn additive_bit_is_state_bit_1() {
    // pqeff00 / poeff09 / pxeff00：state = 0x01000100 → 普通 alpha 混合
    assert!(!parse(&fullscreen(0x0100_0100)).unwrap().is_additive());
    // pteff01：state = 0x01000002 → DESTBLEND = ONE（加法混合）
    let additive = parse(&fullscreen(0x0100_0002)).unwrap();
    assert!(additive.is_additive(), "state & 0x2 必须是加法混合");
    assert_eq!(additive.state & STATE_ADDITIVE, STATE_ADDITIVE);
    // 位 1 之外的东西不能把这一位带出来
    assert!(!parse(&fullscreen(0x0100_0100 | 0x4)).unwrap().is_additive());
}

#[test]
fn visibility_and_animation_bits_are_separate() {
    // 0x10 是「动画 diffuse」，**不是**可见性；0x1 才是隐藏
    let normal = parse(&fullscreen(0x3010)).unwrap();
    assert!(normal.is_diffuse_animated());
    assert!(!normal.is_hidden());

    let hidden = parse(&fullscreen(0x3011)).unwrap();
    assert!(hidden.is_hidden(), "bit0 = 隐藏");
    assert!(hidden.is_diffuse_animated(), "bit4 与 bit0 互不影响");

    // 0x1000「已打开」是 .rat 对象那边给的，文件里这一位是 0
    let from_file = parse(&fullscreen(0x0100_0100)).unwrap();
    assert_eq!(from_file.state & STATE_OPENED, 0, ".prm 文件里 0x1000 是 0");
}

#[test]
fn bounds_come_from_the_vertices_not_from_the_rect_field() {
    // 顶点故意不按 (0,0),(640,0)... 的顺序给，且 rect 写成一个**和顶点不一致**的值：
    // 这样「bounds 是不是真的从顶点算的」才被钉住。
    let bytes = build(
        0x0100_0100,
        0,
        0,
        PRIM_TRIANGLESTRIP,
        (-5, -6, 999, 999), // 故意错的 rect
        &[(640, 480), (0, 0), (640, 0), (0, 480)],
        None,
    );
    let prm = parse(&bytes).unwrap();
    let b = prm.bounds().expect("四个顶点围出的矩形非空");
    assert_eq!((b.left, b.top, b.right, b.bottom), (0, 0, 640, 480));
    assert_eq!((b.width(), b.height()), (640, 480));
    // rect 字段仍按文件原样给出，不被 bounds 覆盖
    assert_eq!((prm.rect.left, prm.rect.right), (-5, 999));
}

#[test]
fn degenerate_vertices_have_no_bounds() {
    // 4 个点全在同一条竖线上：宽 0 → 没有面积
    let bytes = build(
        0,
        0,
        0,
        PRIM_TRIANGLESTRIP,
        (0, 0, 0, 480),
        &[(100, 0), (100, 100), (100, 200), (100, 480)],
        None,
    );
    let prm = parse(&bytes).unwrap();
    assert_eq!(prm.bounds(), None);
    assert!(prm.rect.is_empty());
}

#[test]
fn rect_width_and_height_saturate_instead_of_wrapping() {
    let rect = PrmRect {
        left: i32::MIN,
        top: 10,
        right: i32::MAX,
        bottom: 5,
    };
    assert_eq!(rect.width(), i32::MAX);
    assert!(rect.is_empty(), "高为负 → 空");
}

#[test]
fn trailing_padding_is_not_an_error() {
    let mut bytes = fullscreen(0x0100_0100);
    bytes.extend_from_slice(&[0xAA; 16]); // 容器对齐填充
    let prm = parse(&bytes).expect("多出来的尾巴不算错");
    assert_eq!(prm.file_len(), 72);
    assert_eq!(prm.vertex_count(), 4);
}

#[test]
fn is_prm_only_looks_at_the_magic() {
    assert!(is_prm(b"PRM "));
    assert!(is_prm(&fullscreen(0)));
    assert!(!is_prm(b"RAT "));
    assert!(!is_prm(b"PRM")); // 只有 3 字节
    assert!(!is_prm(b""));
    assert_eq!(PRM_MAGIC, *b"PRM ");
}

// ---------------------------------------------------------------- 错误分支

#[test]
fn a_wrong_magic_is_reported_as_bad_magic_not_as_too_short() {
    // "PRM\0" / "prm " / "T32 " —— 长度够 72，所以错误必须是 BadMagic 而不是 TooShort
    for magic in [b"PRM\0", b"prm ", b"T32 "] {
        let mut bytes = fullscreen(0x0100_0100);
        bytes[..4].copy_from_slice(magic);
        match parse(&bytes) {
            Err(PrmError::BadMagic { got }) => assert_eq!(&got, magic),
            other => panic!("magic {magic:?} 必须报 BadMagic，实际 {other:?}"),
        }
    }
    // 大小写敏感：原版比较的是常量 0x204D5250
    assert!(parse(b"prm ").is_err());
}

#[test]
fn every_truncation_of_a_valid_file_errors_without_panic() {
    let full = fullscreen(0x0100_0100);
    for cut in 0..full.len() {
        let r = parse(&full[..cut]);
        assert!(r.is_err(), "截断到 {cut} 字节必须报错");
        // 0..4 连 magic 都读不全 → TooShort；4..0x28 头不全 → TooShort；
        // 0x28..72 是顶点区不全 → VerticesOutOfRange。两类都要能被区分出来。
        match r.unwrap_err() {
            PrmError::TooShort { need, got } => {
                assert_eq!(got, cut);
                assert!(need > got);
            }
            PrmError::VerticesOutOfRange { need, got } => {
                assert_eq!(got, cut);
                assert!(need > got as u64);
            }
            other => panic!("截断到 {cut} 字节报了个意外错误：{other:?}"),
        }
    }
}

#[test]
fn empty_input_is_too_short_not_a_panic() {
    match parse(&[]) {
        Err(PrmError::TooShort { need, got }) => {
            assert_eq!((need, got), (4, 0));
        }
        other => panic!("空载荷必须报 TooShort，实际 {other:?}"),
    }
}

#[test]
fn header_only_without_vertices_is_rejected() {
    // 正好 0x28 字节：头完整、但声明的 4 个顶点一个都不在
    let mut bytes = fullscreen(0x0100_0100);
    bytes.truncate(HEADER_LEN);
    match parse(&bytes) {
        Err(PrmError::VerticesOutOfRange { need, got }) => {
            assert_eq!(need, 0x28 + 8 * 4);
            assert_eq!(got, HEADER_LEN);
        }
        other => panic!("只有头的载荷必须报 VerticesOutOfRange，实际 {other:?}"),
    }
}

#[test]
fn zero_vertex_count_is_rejected() {
    // 文件里声明 N=0：size 就是 0x28，一个图元都没有
    let bytes = build(0, 0, 0, PRIM_TRIANGLESTRIP, (0, 0, 640, 480), &[], Some(0));
    assert_eq!(bytes.len(), HEADER_LEN);
    match parse(&bytes) {
        Err(PrmError::BadVertexCount { count }) => assert_eq!(count, 0),
        other => panic!("N=0 必须报 BadVertexCount，实际 {other:?}"),
    }
}

#[test]
fn an_absurd_vertex_count_is_rejected_before_allocating() {
    // count = u32::MAX：8 * count 在 usize(32 位) 上会溢出，必须按 u64 算长度后拒绝。
    // 这条同时钉住「先校验再 with_capacity」—— 若反过来，这个用例会把内存吃光。
    let bytes = build(
        0,
        0,
        0,
        PRIM_TRIANGLESTRIP,
        (0, 0, 640, 480),
        &[],
        Some(u32::MAX),
    );
    match parse(&bytes) {
        Err(PrmError::VerticesOutOfRange { need, got }) => {
            assert_eq!(need, HEADER_LEN as u64 + 8 * u64::from(u32::MAX));
            assert_eq!(got, HEADER_LEN);
        }
        other => panic!("巨大顶点数必须报 VerticesOutOfRange，实际 {other:?}"),
    }
}

#[test]
fn errors_render_readable_messages() {
    // 诊断文本本身不参与逻辑，但「差多少字节」「magic 是什么」必须写在里面
    let e = parse(&[]).unwrap_err();
    assert!(e.to_string().contains("需要 4"), "{e}");
    let mut bytes = fullscreen(0x0100_0100);
    bytes[..4].copy_from_slice(b"RAT ");
    let e = parse(&bytes).unwrap_err();
    assert!(e.to_string().contains("PRM"), "{e}");
    assert!(e.to_string().contains("RAT"), "{e}");
    let e = parse(&fullscreen(0)[..HEADER_LEN]).unwrap_err();
    assert!(e.to_string().contains("72"), "{e}");
}
