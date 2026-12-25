//! docs/269（Round112）：到达区域网格 `parse_arrival_mesh` / `ArrivalMesh::contains` 的单测。
//!
//! 1. 自造小网格（x–z 平面上的正方形「四面墙」，法线朝内）→ 内点 true / 外点 false / 边界 false；
//!    退化（零向量 / 退化面）不崩且判 false；空四边形表 true（原版 `ctx+760 == 0`）。
//! 2. 真数据：只读 `D:\ga\Dat` 的 IPF 容器里 5 个 `#82` 网格（与 `_tmp/code4/*.x` 同字节），
//!    区域中心 → 全部 dot > 0（内点）；MU100 出生点 → 有负（外点）。
//!    没有真实数据的机器整组跳过（与 `tests/real_data.rs` 同一约定）。

use fmt_hub::{data_dir, HubArchive};
use fmt_x::{parse_arrival_mesh, ArrivalMesh};

struct Dat {
    archives: Vec<HubArchive>,
}

impl Dat {
    fn open() -> Option<Self> {
        let dir = data_dir();
        if !dir.join("gadat000.pak").is_file() {
            return None;
        }
        let mut archives = Vec::new();
        for id in 0..=42u32 {
            if let Ok(a) = HubArchive::open_lazy(&dir, id) {
                archives.push(a);
            }
        }
        if archives.is_empty() {
            return None;
        }
        Some(Self { archives })
    }

    fn must(&self, name: &str) -> Vec<u8> {
        let hash = fmt_tbl::iidx_hash(&name.to_ascii_lowercase());
        for a in &self.archives {
            if let Some(e) = a.find_by_hash(hash) {
                if let Ok(bytes) = a.read_all(e) {
                    return bytes;
                }
            }
        }
        panic!("真实容器里读不到 {name}");
    }
}

/// 自造一份最小的 `xof 0303txt`：一个 Frame 里一个 Mesh（顶点 + 四边形表），写法照真文件。
fn synthetic_text(points: &[[f32; 3]], faces: &[Vec<u16>]) -> Vec<u8> {
    let mut s = String::from("xof 0303txt 0032\n\nFrame Frame_SCENE_ROOT {\n Mesh Mesh_test {\n");
    s.push_str(&format!("  {};\n", points.len()));
    for (i, p) in points.iter().enumerate() {
        let sep = if i + 1 == points.len() { ";;" } else { ";," };
        s.push_str(&format!("  {:.6};{:.6};{:.6}{}\n", p[0], p[1], p[2], sep));
    }
    s.push_str(&format!("  {};\n", faces.len()));
    for (i, f) in faces.iter().enumerate() {
        let idx: Vec<String> = f.iter().map(|x| x.to_string()).collect();
        let sep = if i + 1 == faces.len() { ";;" } else { ";," };
        s.push_str(&format!("  {};{}{}\n", f.len(), idx.join(","), sep));
    }
    s.push_str(" }\n}\n");
    s.into_bytes()
}

/// x–z 平面上的正方形「四面墙」`[-10,10]×[-10,10]`，4 个四边形，法线朝内（y=0）。
/// 每个四边形独占 4 个顶点：`[a,b,c,d]`。
fn square_walls() -> (Vec<[f32; 3]>, Vec<Vec<u16>>) {
    let pts = vec![
        // 墙 x=-10 → 法线 (-1,0,0)
        [-10.0, -5.0, -10.0],
        [-10.0, -5.0, 10.0],
        [-10.0, 5.0, 10.0],
        [-10.0, 5.0, -10.0],
        // 墙 z=+10 → 法线 (0,0,1)
        [-10.0, -5.0, 10.0],
        [10.0, -5.0, 10.0],
        [10.0, 5.0, 10.0],
        [-10.0, 5.0, 10.0],
        // 墙 x=+10 → 法线 (1,0,0)
        [10.0, -5.0, 10.0],
        [10.0, -5.0, -10.0],
        [10.0, 5.0, -10.0],
        [10.0, 5.0, 10.0],
        // 墙 z=-10 → 法线 (0,0,-1)
        [10.0, -5.0, -10.0],
        [-10.0, -5.0, -10.0],
        [-10.0, 5.0, -10.0],
        [10.0, 5.0, -10.0],
    ];
    let faces = vec![
        vec![0, 1, 2, 3],
        vec![4, 5, 6, 7],
        vec![8, 9, 10, 11],
        vec![12, 13, 14, 15],
    ];
    (pts, faces)
}

#[test]
fn synthetic_square_inside_outside_boundary() {
    let (pts, faces) = square_walls();
    let raw = synthetic_text(&pts, &faces);
    let mesh = parse_arrival_mesh(&raw).expect("自造文本 xof 应能解析");
    assert_eq!(mesh.points.len(), 16);
    assert_eq!(mesh.quads.len(), 4);
    assert_eq!(mesh.normals.len(), 4);
    // 面法线 = normalize(e2×e1)（不是文件里的，文件里也没有 MeshNormals）。
    assert_eq!(mesh.normals[0], [-1.0, 0.0, 0.0]);
    assert_eq!(mesh.normals[1], [0.0, 0.0, 1.0]);
    assert_eq!(mesh.normals[2], [1.0, 0.0, 0.0]);
    assert_eq!(mesh.normals[3], [0.0, 0.0, -1.0]);

    // 内点：4 条 dot 全 > 0。
    for p in [[0.0, 0.0, 0.0], [9.9, 0.0, 0.0], [-9.9, 0.0, -9.9], [0.0, 123.0, 0.0]] {
        let dots = mesh.edge_dots(p);
        assert_eq!(dots.len(), 4);
        assert!(dots.iter().all(|d| *d > 0.0), "{p:?} 应为内点：{dots:?}");
        assert!(mesh.contains(p), "{p:?} 应为内点");
    }
    // 外点：至少一条 dot ≤ 0。
    for p in [
        [10.1, 0.0, 0.0],
        [-10.1, 0.0, 0.0],
        [0.0, 0.0, 10.1],
        [0.0, 0.0, -10.1],
        [20.0, 0.0, 20.0],
        [-20.0, 0.0, 20.0],
    ] {
        let dots = mesh.edge_dots(p);
        assert!(dots.iter().any(|d| *d <= 0.0), "{p:?} 应为外点：{dots:?}");
        assert!(!mesh.contains(p), "{p:?} 应为外点");
    }
    // 边界：正好落在某条边的 mid 上 → normalize(零向量)=NaN → `!(dot>0)` → 外。
    for p in [
        [10.0, 0.0, 0.0],
        [-10.0, 0.0, 0.0],
        [0.0, 0.0, 10.0],
        [0.0, 0.0, -10.0],
    ] {
        let dots = mesh.edge_dots(p);
        assert!(dots.iter().any(|d| !(*d > 0.0)), "边界 {p:?} 不应判内：{dots:?}");
        assert!(!mesh.contains(p), "边界 {p:?} 应为外");
    }
    // 角点：两条边 dot == 0（既非 >0，也不是 NaN）→ 外。
    let corner = mesh.edge_dots([10.0, 0.0, 10.0]);
    assert!(corner.iter().any(|d| *d == 0.0), "角点应有 ==0 的边：{corner:?}");
    assert!(!mesh.contains([10.0, 0.0, 10.0]));
}

#[test]
fn degenerate_normals_and_empty_quads_do_not_panic() {
    // 退化面：四个角同一点 → e1=e2=0 → 叉积零 → normalize → NaN。
    let raw = synthetic_text(
        &[[0.0, 0.0, 0.0]; 4],
        &[vec![0, 1, 2, 3]],
    );
    let mesh = parse_arrival_mesh(&raw).expect("退化面仍能解析（法线为 NaN，不崩）");
    assert_eq!(mesh.quads.len(), 1);
    assert!(mesh.normals[0].iter().all(|v| v.is_nan()), "退化面法线应为 NaN：{:?}", mesh.normals[0]);
    assert!(!mesh.contains([0.0, 0.0, 0.0]), "退化面 → 不判内");
    assert!(!mesh.contains([5.0, 0.0, 5.0]), "退化面 → 不判内");

    // 手工构造：四边形引用越界 / 缺法线 → 不崩、判外。
    let broken = ArrivalMesh {
        points: vec![[0.0, 0.0, 0.0]],
        quads: vec![[0, 1, 2, 3]],
        normals: vec![[0.0, 1.0, 0.0]],
    };
    assert!(!broken.contains([0.0, 0.0, 0.0]));
    let no_normals = ArrivalMesh {
        points: vec![[0.0, 0.0, 0.0]; 4],
        quads: vec![[0, 1, 2, 3]],
        normals: vec![],
    };
    assert!(!no_normals.contains([0.0, 0.0, 0.0]));

    // 空四边形表：原版 ctx+760 == 0 不做几何检查 → contains 恒 true（由调用方保证「槽匹配 + 活着」）。
    let empty = ArrivalMesh {
        points: vec![],
        quads: vec![],
        normals: vec![],
    };
    assert!(empty.edge_dots([1.0, 2.0, 3.0]).is_empty());
    assert!(empty.contains([1.0, 2.0, 3.0]));
}

#[test]
fn parse_rejects_non_quad_and_out_of_range_index() {
    // 三角面：原版只接受 `4;a,b,c,d` → 必须报错，不静默三角化。
    let raw = synthetic_text(
        &[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        &[vec![0, 1, 2]],
    );
    let err = parse_arrival_mesh(&raw).expect_err("三角面应被拒绝");
    assert!(err.message.contains("四边形"), "错误信息应提到四边形：{}", err.message);

    // 索引越界。
    let raw = synthetic_text(
        &[[0.0; 3], [1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
        &[vec![0, 1, 2, 9]],
    );
    let err = parse_arrival_mesh(&raw).expect_err("越界索引应被拒绝");
    assert!(err.message.contains("越界"), "错误信息应提到越界：{}", err.message);

    // 没有 Mesh 节点。
    let err = parse_arrival_mesh(b"xof 0303txt 0032\n\nFrame Frame_SCENE_ROOT {\n}\n")
        .expect_err("没有 Mesh 应报错");
    assert!(err.message.contains("Mesh"), "{}", err.message);
}

/// 5 张到达图（docs/268 §3）：`#82` 文件、顶点/四边形数、区域中心（x,z）与 MU100 出生点。
const REAL: [(&str, usize, usize, [f32; 3], [f32; 3]); 5] = [
    ("hg04_1_1.x", 10, 5, [19500.0, 0.0, 19500.0], [-25100.0, 0.0, -26300.0]),
    ("hg05_2_1.x", 10, 5, [27250.0, 0.0, 27250.0], [-25100.0, 0.0, -26300.0]),
    ("hg07_1_1.x", 10, 5, [27000.0, 0.0, -27000.0], [-25100.0, 0.0, -26300.0]),
    ("hg09_2_1.x", 8, 4, [0.0, 0.0, 29500.0], [-25100.0, 0.0, -26300.0]),
    ("hg11_1_1.x", 10, 5, [27250.0, 0.0, 27250.0], [-25100.0, 0.0, -26300.0]),
];

#[test]
fn real_five_arrival_meshes_center_inside_and_spawn_outside() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    for (file, npts, nquads, center, spawn) in REAL {
        let raw = dat.must(file);
        assert!(
            raw.starts_with(b"xof 0303txt "),
            "{file} 应是文本 xof（真实长度 {}）",
            raw.len()
        );
        let mesh = parse_arrival_mesh(&raw).unwrap_or_else(|e| panic!("{file} 解析失败：{e}"));
        assert_eq!(mesh.points.len(), npts, "{file} 顶点数");
        assert_eq!(mesh.quads.len(), nquads, "{file} 四边形数");
        assert_eq!(mesh.normals.len(), nquads, "{file} 面法线数");
        // 真数据的面法线全在 x–z 平面（y=0）→ unit.pos.y 不参与判定。
        for (k, n) in mesh.normals.iter().enumerate() {
            assert_eq!(n[1], 0.0, "{file} quad{k} 法线 y 应为 0：{n:?}");
            assert!((n[0] * n[0] + n[2] * n[2] - 1.0).abs() < 1e-4, "{file} quad{k} 法线应为单位：{n:?}");
        }
        // 区域中心 → 全部 dot > 0（内点）。
        let dots = mesh.edge_dots(center);
        assert_eq!(dots.len(), nquads);
        assert!(
            dots.iter().all(|d| *d > 0.0),
            "{file} 中心 {center:?} 应全为内：{dots:?}"
        );
        assert!(mesh.contains(center), "{file} 中心应为内点");
        // MU100 出生点 → 有负（外点）。
        let dots = mesh.edge_dots(spawn);
        assert!(
            dots.iter().any(|d| *d < 0.0),
            "{file} 出生点 {spawn:?} 应有负 dot：{dots:?}"
        );
        assert!(!mesh.contains(spawn), "{file} 出生点应为外点");
    }
}
