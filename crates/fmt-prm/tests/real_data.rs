//! 真实数据回归：直接从 `D:\ga\Dat` 取 `.prm` 载荷（**只读**，不落任何解包文件）。
//!
//! 目录不存在时整组测试跳过（无数据机器上 `cargo test --offline` 仍然全绿），
//! 风格与 `fmt-rat` / `fmt-image` / `rt-rat-scene` 的 `tests/real_data.rs` 一致。
//!
//! 这三个文件的选择理由（`_tmp/rev-prm-overlay/SPEC-prm.md` §1 实测表）：
//!
//! | 文件 | 用途 |
//! |---|---|
//! | `pqeff00.prm` | MENU 全屏黑遮罩，`state` 不带加法位 —— 标准样本 |
//! | `pteff01.prm` | 唯一带 `state & 0x2` 的样本 —— 加法混合的**真实**证据 |
//! | `poeff09.prm` | CONFIG 黑底板，`.rat` 里是 obj0 —— 「最底层」的真实证据 |
//!
//! 三条都**逐字段**钉住，而不是「能解析就算过」：`.prm` 的全部价值就在那几个
//! 字段的取值上（几何 640×480 写死在文件里、加法位、静态回退色）。

use std::path::PathBuf;

use fmt_hub::{data_dir, HubArchive};
use fmt_prm::{PrmFile, PrmRect, PrmVertex, PRIM_TRIANGLESTRIP};

/// `.prm` 只出现在 `gadat032`（PC 版）/ `gadat042`（另一套）；本测试只读 32 位版。
const PRM_PAK: u32 = 32;

/// 真实资源目录；不存在就跳过。
fn dat_dir() -> Option<PathBuf> {
    let dir = data_dir();
    if dir.join(format!("gadat{PRM_PAK:03}.pak")).is_file() {
        Some(dir)
    } else {
        None
    }
}

/// 按文件名从容器里取一条载荷（容器 hash 是小写文件名的 `filehash`）。
fn load(arch: &HubArchive, name: &str) -> Option<Vec<u8>> {
    let h = nametable::filehash(&name.to_ascii_lowercase());
    let e = arch.find_by_hash(h)?;
    arch.read_all(e).ok()
}

/// 取一个 `.prm` 的原始字节 + 解析结果。
fn prm(arch: &HubArchive, name: &str) -> Option<(Vec<u8>, PrmFile)> {
    let bytes = load(arch, name)?;
    let parsed = fmt_prm::parse(&bytes).ok()?;
    Some((bytes, parsed))
}

/// 发行数据里 4 个样本共用的几何：`(0,0)(640,0)(0,480)(640,480)`、rect 640×480。
///
/// 单独抽出来是为了让「三个文件几何完全一致」这件事在测试里**可见**，
/// 而不是每个用例各自抄一遍。
fn assert_is_the_standard_fullscreen_quad(prm: &PrmFile) {
    assert_eq!(
        prm.rect,
        PrmRect {
            left: 0,
            top: 0,
            right: 640,
            bottom: 480
        },
        "rect 是文件里写死的 640×480，不是取屏幕尺寸"
    );
    assert_eq!(
        prm.verts,
        [
            PrmVertex { x: 0, y: 0 },
            PrmVertex { x: 640, y: 0 },
            PrmVertex { x: 0, y: 480 },
            PrmVertex { x: 640, y: 480 },
        ],
        "三角带的四个角，顺序决定两个三角形"
    );
    assert_eq!(prm.prim_type, PRIM_TRIANGLESTRIP, "prim_type 恒 5");
    assert!(prm.is_triangle_strip());
    assert_eq!(prm.vertex_count(), 4);
    // 顶点算出来的包围盒必须与 rect 字段一致（不一致会是一个该被看见的异常）
    let b = prm.bounds().expect("非空几何");
    assert_eq!((b.left, b.top, b.right, b.bottom), (0, 0, 640, 480));
    assert_eq!((b.width(), b.height()), (640, 480));
}

#[test]
fn pqeff00_menu_mask_parses_to_the_standard_fullscreen_quad() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, PRM_PAK).unwrap();
    let (bytes, prm) = prm(&arch, "pqeff00.prm").expect("pqeff00.prm 必须在 gadat032 里");

    assert_eq!(bytes.len(), 72, "发行数据 72 字节定长");
    assert_eq!(prm.file_len(), bytes.len(), "0x28 + 8*4");
    assert_is_the_standard_fullscreen_quad(&prm);

    // MENU 遮罩**不是**加法混合（它要把背景压暗，不是叠亮）
    assert_eq!(prm.state, 0x0100_0100);
    assert!(!prm.is_additive(), "pqeff00 不带 state & 0x2");
    // **文件里的 state 不含 0x10 / 0x1**：生效的 0x10（动画 diffuse）是 `.rat`
    // 对象的 `state = 0x3010` 在 OR 进 flags 时带来的（`0x0100_0100 | 0x3010
    // = 0x0100_3110`）。把这条写进测试，是为了挡住「以为 .prm 文件里带 0x10」的误读 ——
    // 它正是 SPEC §5 花一整节否掉的那个假设。
    assert!(!prm.is_diffuse_animated(), ".prm 文件 +0x04 不含 0x10");
    assert!(!prm.is_hidden(), ".prm 文件 +0x04 不含 0x1");
    assert_eq!(
        prm.state | 0x3010,
        0x0100_3110,
        "与 .rat 对象的 0x3010 合并后才是 CGObj->flags"
    );

    // 静态回退色：白 50%。它在这份数据里永远不生效（state 含 0x10），但必须解对，
    // 否则「什么时候该用它」这件事就无从判断。
    assert_eq!(prm.static_diffuse, 0x7FFF_FFFF);
    assert_eq!(prm.aux, 0x0000_E000);
}

#[test]
fn pteff01_is_the_additive_one() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, PRM_PAK).unwrap();
    let (bytes, prm) = prm(&arch, "pteff01.prm").expect("pteff01.prm 必须在 gadat032 里");

    assert_eq!(bytes.len(), 72);
    assert_eq!(prm.state, 0x0100_0002);
    assert!(
        prm.is_additive(),
        "state & 0x2 → DESTBLEND = D3DBLEND_ONE（加法混合），渲染层必须照做"
    );
    assert_eq!(prm.state & fmt_prm::STATE_ADDITIVE, fmt_prm::STATE_ADDITIVE);
    assert!(
        !prm.is_diffuse_animated(),
        "0x10 由 .rat 对象带来，文件里没有"
    );

    // 几何与 pqeff00 **逐字段相同**：证明「加法位是唯一区别」，
    // 也证明 state 不会影响几何解析（两者是正交的两件事）。
    assert_is_the_standard_fullscreen_quad(&prm);
    assert_eq!(prm.static_diffuse, 0x7FFF_FFFF);
    assert_eq!(prm.aux, 0x0000_8200);
}

#[test]
fn poeff09_config_backplate_exists_and_parses() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, PRM_PAK).unwrap();
    let (bytes, prm) = prm(&arch, "poeff09.prm").expect("poeff09.prm 必须在 gadat032 里");

    assert_eq!(bytes.len(), 72);
    assert_is_the_standard_fullscreen_quad(&prm);
    assert_eq!(prm.state, 0x0100_0100, "CONFIG 黑底板是普通 alpha 混合");
    assert!(!prm.is_additive());
    assert_eq!(prm.static_diffuse, 0x7FFF_FFFF);
    assert_eq!(prm.aux, 0x0000_A000);
}

/// 四个样本只有 `state` / `aux` 不同 —— 把「几何写死在文件里」这条钉住。
///
/// 若哪天有人在解析里改成「用屏幕尺寸兜底」，这条不会炸（屏幕也是 640×480）；
/// 但若有人改成「顶点为空时用 rect 兜底」之类，`bounds` 与 `verts` 的逐字段断言会炸。
#[test]
fn all_three_samples_share_identical_geometry() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, PRM_PAK).unwrap();
    let mut geoms = Vec::new();
    for name in ["pqeff00.prm", "pteff01.prm", "poeff09.prm"] {
        let (_, prm) = prm(&arch, name).unwrap_or_else(|| panic!("{name} 必须能解析"));
        geoms.push((name, prm.rect, prm.verts.clone(), prm.prim_type));
    }
    for w in geoms.windows(2) {
        assert_eq!(w[0].1, w[1].1, "{} 与 {} 的 rect 必须相同", w[0].0, w[1].0);
        assert_eq!(w[0].2, w[1].2, "{} 与 {} 的顶点必须相同", w[0].0, w[1].0);
        assert_eq!(
            w[0].3, w[1].3,
            "{} 与 {} 的图元类型必须相同",
            w[0].0, w[1].0
        );
    }
}
