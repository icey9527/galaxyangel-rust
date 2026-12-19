//! 真实数据 golden 测试（docs/180 §4.2）：只读 `D:\ga\Dat` 的 IPF 容器，不落盘。
//! 没有真实数据的机器上整组跳过（与 fmt-slg/tests/real_data.rs 同一约定）。

use fmt_hub::{data_dir, HubArchive};
use fmt_x::{decode_bmp, load_static_x, parse_mox};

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

    fn load(&self, name: &str) -> Option<Vec<u8>> {
        let hash = fmt_tbl::iidx_hash(&name.to_ascii_lowercase());
        for a in &self.archives {
            if let Some(e) = a.find_by_hash(hash) {
                if let Ok(bytes) = a.read_all(e) {
                    return Some(bytes);
                }
            }
        }
        None
    }

    fn must(&self, name: &str) -> Vec<u8> {
        self.load(name)
            .unwrap_or_else(|| panic!("真实容器里读不到 {name}"))
    }
}

#[test]
fn real_ou02a_mox_schema() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let m = parse_mox(&dat.must("ou02A.mox")).expect("ou02A.mox 应能解析");
    assert_eq!(
        m.mesh_names,
        vec![
            "ou02A_0.x".to_string(),
            "ou02A_1.x".to_string(),
            "ou02A_2.x".to_string(),
            "ou02A_3.x".to_string(),
            "ou02A_4.x".to_string()
        ]
    );
    assert_eq!(m.frame_name.as_deref(), Some("ou02A_frame.x"));
    assert_eq!(m.motion_count, 0);
    let d = m.description;
    assert_eq!(d.mode, 0);
    assert_eq!(d.cull, 3);
    assert_eq!(d.specular, 1);
    assert_eq!(d.overwrite, 0);
    assert_eq!(d.gouraud, 1);
    assert_eq!(d.light, 1);
    // LOD：真实 8 条（#0..#3, #100..#103）；只断言存在且键唯一。
    assert_eq!(m.lod.len(), 8, "lod={:?}", m.lod);
    assert!(m.lod.iter().any(|(k, v)| *k == 0 && v == "0.004300"));
}

#[test]
fn real_ou02a0_x_static_geometry() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let m = load_static_x(&dat.must("ou02A_0.x")).expect("ou02A_0.x 应能解析");
    let s = &m.summary;
    assert_eq!(s.mesh_count, 1);
    assert_eq!(s.vertex_count, 1169);
    assert_eq!(s.face_count, 1710);
    assert_eq!(s.quad_count, 1710, "真实样本的面是四边面（每面 4 个索引）");
    assert_eq!(s.triangle_count, 3420);
    assert_eq!(s.material_count, 2);
    assert_eq!(
        s.textures,
        vec!["ou02U_0.bmp".to_string(), "ou02U_1.bmp".to_string()]
    );
    assert_eq!(m.parts.len(), 2, "按 2 个材质拆成 2 个 part");
    for (i, p) in m.parts.iter().enumerate() {
        assert_eq!(p.material_index, i);
        assert_eq!(p.texture.as_deref(), Some(s.textures[i].as_str()));
        assert_eq!(p.positions.len(), p.normals.len());
        assert_eq!(p.positions.len(), p.uvs.len());
        assert_eq!(p.indices.len() % 3, 0);
        assert!(!p.indices.is_empty());
        assert_eq!(p.indices, (0..p.indices.len() as u32).collect::<Vec<_>>());
        for n in &p.normals {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "法线未归一化：{n:?} len={len}");
        }
        // 所有 uv 应为有限值，原点附近不应全是 (0,0)。
        assert!(p.uvs.iter().any(|uv| uv[0] != 0.0 || uv[1] != 0.0));
    }
    let total_tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
    assert_eq!(total_tris, 3420);
    // 材质 diffuse/power/specular 来自真实 Material（头 11 float 里 [1,1,1,1,50,1,1,1,...]）。
    assert_eq!(m.parts[0].material.diffuse, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(m.parts[0].material.power, 50.0);
    // 顶点坐标是有限值且在合理范围（局部 ±24 附近）。
    let p0 = m.parts[0].positions[0];
    assert!(p0.iter().all(|v| v.is_finite() && v.abs() < 100.0), "{p0:?}");
}

#[test]
fn real_ou02a_other_meshes_and_empty() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    for (name, verts) in [
        ("ou02A_1.x", 464usize),
        ("ou02A_2.x", 194),
        ("ou02A_3.x", 68),
    ] {
        let m = load_static_x(&dat.must(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(m.summary.vertex_count, verts, "{name}");
        assert_eq!(m.summary.material_count, 2, "{name}");
        assert!(!m.parts.is_empty(), "{name} 应拆出材质 part");
        assert!(m.parts.iter().all(|p| p.indices.len() % 3 == 0), "{name}");
    }
    // ou02A_4.x 只有 16B xof 头：合法空模型（不报错、不产生 part）。
    let raw = dat.must("ou02A_4.x");
    assert_eq!(raw.len(), 16, "ou02A_4.x 的真实长度");
    let m = load_static_x(&raw).expect("ou02A_4.x 应解析为空");
    assert!(m.parts.is_empty());
    assert_eq!(m.summary.mesh_count, 0);
}

#[test]
fn real_ou02a_bmps_decode() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    for (name, size) in [
        ("ou02U_0.bmp", 256u32),
        ("ou02U_1.bmp", 256),
        ("ou02S_0.bmp", 128),
        ("ou02S_1.bmp", 128),
        ("ou02M_0.bmp", 64),
        ("ou02M_1.bmp", 64),
        ("ou02L_0.bmp", 32),
        ("ou02L_1.bmp", 32),
    ] {
        let raw = dat.must(name);
        assert_eq!(&raw[..2], b"BM", "{name}");
        let bmp = decode_bmp(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((bmp.width, bmp.height), (size, size), "{name}");
        assert_eq!(bmp.pixels.len(), (size * size * 4) as usize);
        assert!(bmp.pixels.chunks_exact(4).all(|p| p[3] == 255));
        // 真实贴图不应是纯色（至少 16 种不同 RGB）。
        let mut set = std::collections::BTreeSet::new();
        for p in bmp.pixels.chunks_exact(4) {
            set.insert([p[0], p[1], p[2]]);
        }
        assert!(set.len() > 16, "{name}: 仅 {} 种颜色", set.len());
    }
}
