//! 真实数据 golden 测试（docs/180 §4.2）：只读 `D:\ga\Dat` 的 IPF 容器，不落盘。
//! 没有真实数据的机器上整组跳过（与 fmt-slg/tests/real_data.rs 同一约定）。

use fmt_hub::{data_dir, HubArchive};
use fmt_x::{
    decode_bmp, decode_dds, extract_frame_worlds, extract_static_mesh, load_static_x, parse_mox,
    load_static_x_with_skeleton, parse_xof, XFrameWorld, XValue,
};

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
    let raw = dat.must("ou02A_0.x");
    let m = load_static_x(&raw).expect("ou02A_0.x 应能解析");
    let s = &m.summary;
    assert_eq!(s.mesh_count, 1);
    assert_eq!(s.vertex_count, 1169);
    assert_eq!(s.face_count, 1710);
    // 真实拓扑（2026-12-20 订正）：ou02A_0.x 的 1710 个面**全是三角面**（每面 `3, i0, i1, i2`）。
    // 首版提取器把每面的顶点数 `3` 当成了第 0 个索引 → 误报四边面 1710 / 三角 3420；
    // 正确值是四边面 0 / 三角 1710。docs/181 的 quad/tri 数据随之作废。
    assert_eq!(s.quad_count, 0, "真实样本 1710 个面都是三角面（每面 c=3），不是四边面");
    assert_eq!(s.triangle_count, 1710);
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
    assert_eq!(total_tris, 1710);
    // 材质 diffuse/power/specular 来自真实 Material（头 11 float 里 [1,1,1,1,50,1,1,1,...]）。
    assert_eq!(m.parts[0].material.diffuse, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(m.parts[0].material.power, 50.0);
    // 顶点坐标是有限值且在合理范围（局部 ±24 附近）。
    let p0 = m.parts[0].positions[0];
    assert!(p0.iter().all(|v| v.is_finite() && v.abs() < 100.0), "{p0:?}");

    // ---- 面表结构断言：`IntList[nFaces, c0, i0..i(c0-1), c1, …]`（每面带顶点数）----
    // 解析树层面直接证明首面是 `[3, 250, 260, 281]`（三角面 (250,260,281)）；
    // 旧读法会把 [1710, 3, 250, 260, 281] 里第一个 3 当成索引 → 首角 = 顶点 3（错误）。
    let file = parse_xof(&raw).expect("ou02A_0.x 节点树");
    fn find_kind<'a>(n: &'a fmt_x::XNode, kind: &str) -> Option<&'a fmt_x::XNode> {
        if n.kind == kind {
            return Some(n);
        }
        n.children.iter().find_map(|c| find_kind(c, kind))
    }
    let mesh_node = file
        .nodes
        .iter()
        .find_map(|n| find_kind(n, "Mesh"))
        .expect("Mesh 节点");
    assert_eq!(mesh_node.name.as_deref(), Some("ou02U"));
    fn int_lists(n: &fmt_x::XNode) -> Vec<&Vec<u32>> {
        n.values
            .iter()
            .filter_map(|v| match v {
                XValue::IntList(xs) => Some(xs),
                _ => None,
            })
            .collect()
    }
    let il = int_lists(mesh_node);
    assert_eq!(il.len(), 2, "Mesh 的 IntList：nVerts 表 + 面表");
    assert_eq!(il[0], &vec![1169u32]);
    assert_eq!(il[1].len(), 1 + 1710 * 4, "nFaces + 1710 × (c=3 + 3 索引)");
    assert_eq!(
        &il[1][..9],
        &[1710, 3, 250, 260, 281, 3, 260, 282, 281],
        "首面 [3,250,260,281]、次面 [3,260,282,281]（每面先顶点数再索引）"
    );
    // MeshNormals 的逐面角法线表同形（也带每面顶点数）；本样本的 (nVerts=1169 个逐顶点法线)
    // 面表与主面表逐 int 相同 → 角点 k ↔ 法线下标同序。
    let mn_node = mesh_node.child("MeshNormals").expect("MeshNormals");
    let mn_il = int_lists(mn_node);
    assert_eq!(mn_il.len(), 2, "MeshNormals 的 IntList：nNormals 表 + 逐面角法线表");
    assert_eq!(mn_il[0], &vec![1169u32]);
    assert_eq!(
        &mn_il[1][..9],
        &[1710, 3, 250, 260, 281, 3, 260, 282, 281],
        "MeshNormals 面表同形（带计数）：首面 [3,250,260,281]"
    );
    assert_eq!(mn_il[1].len(), 1 + 1710 * 4);

    // 提取结果的首个三角 = 顶点 (250, 260, 281)（模型局部坐标，世界矩阵为单位矩阵）。
    // 首角是顶点 250 的坐标，绝不是顶点 3 的坐标。
    // 二进制的 node.values 里还有 Guid（values[0]），所以按类型过滤取 FloatList。
    let fl: Vec<&Vec<f32>> = mesh_node
        .values
        .iter()
        .filter_map(|v| match v {
            XValue::FloatList(fs) => Some(fs),
            _ => None,
        })
        .collect();
    let pos = fl[0];
    let vtx = |i: usize| [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]];
    let p0 = &m.parts[0];
    assert!(p0.positions.len() >= 3);
    for (k, vi) in [250usize, 260, 281].iter().enumerate() {
        let want = vtx(*vi);
        let got = p0.positions[k];
        for c in 0..3 {
            assert!(
                (got[c] - want[c]).abs() < 1e-6,
                "首三角第 {k} 角应为顶点 {vi} 的坐标 {want:?}，实际 {got:?}"
            );
        }
    }
    assert!(
        p0.positions[0] != vtx(3),
        "首角不应再是旧 bug 的顶点 3（{:?}）",
        vtx(3)
    );
    // 法线按同一面/角顺序对位：首个三角第 k 角的法线 = normalize(法线表[第 k 个法线下标])。
    let nfl: Vec<&Vec<f32>> = mn_node
        .values
        .iter()
        .filter_map(|v| match v {
            XValue::FloatList(fs) => Some(fs),
            _ => None,
        })
        .collect();
    let nf = nfl[0];
    for (k, ni) in [250usize, 260, 281].iter().enumerate() {
        let raw_n = [nf[ni * 3], nf[ni * 3 + 1], nf[ni * 3 + 2]];
        let l = (raw_n[0] * raw_n[0] + raw_n[1] * raw_n[1] + raw_n[2] * raw_n[2]).sqrt();
        let want = [raw_n[0] / l, raw_n[1] / l, raw_n[2] / l];
        let got = p0.normals[k];
        for c in 0..3 {
            assert!(
                (got[c] - want[c]).abs() < 1e-5,
                "首三角第 {k} 角的法线应对应法线 {ni}：want {want:?} got {got:?}"
            );
        }
    }
    // UV 仍按顶点索引取（首三角 3 角 ↔ uv[250]/uv[260]/uv[281]）。
    let tc = mesh_node.child("MeshTextureCoords").expect("MeshTextureCoords");
    let tfl: Vec<&Vec<f32>> = tc
        .values
        .iter()
        .filter_map(|v| match v {
            XValue::FloatList(fs) => Some(fs),
            _ => None,
        })
        .collect();
    let uv = tfl[0];
    for (k, vi) in [250usize, 260, 281].iter().enumerate() {
        assert_eq!(p0.uvs[k], [uv[vi * 2], uv[vi * 2 + 1]], "uv 对应顶点 {vi}");
    }
    eprintln!(
        "SUMMARY ou02A_0.x: vertices={} faces={} quads={} triangles={} materials={} textures={:?}",
        s.vertex_count, s.face_count, s.quad_count, s.triangle_count, s.material_count, s.textures
    );
}

#[test]
fn real_ou02a_other_meshes_and_empty() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    // (名字, 顶点, 面, 四边面, 三角)
    // 全部三角面（每面 `3, i0, i1, i2`）：面数 == 三角数；第一版误把计数 3 当索引 → quad=面数、tri=2×面数。
    for (name, verts, faces, quads, tris) in [
        ("ou02A_1.x", 464usize, 502usize, 0usize, 502usize),
        ("ou02A_2.x", 194, 192, 0, 192),
        ("ou02A_3.x", 68, 88, 0, 88),
    ] {
        let m = load_static_x(&dat.must(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let s = &m.summary;
        assert_eq!(s.vertex_count, verts, "{name}");
        assert_eq!(s.face_count, faces, "{name}");
        assert_eq!(s.quad_count, quads, "{name} 四边面数");
        assert_eq!(s.triangle_count, tris, "{name} 三角数");
        assert_eq!(s.material_count, 2, "{name}");
        assert_eq!(m.parts.len(), 2, "{name} 按 2 个材质拆 part");
        assert!(!m.parts.is_empty(), "{name} 应拆出材质 part");
        assert!(m.parts.iter().all(|p| p.indices.len() % 3 == 0), "{name}");
        let total_tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
        assert_eq!(total_tris, tris, "{name} 实际索引三角数");
        eprintln!(
            "SUMMARY {name}: vertices={} faces={} quads={} triangles={} materials={} textures={:?}",
            s.vertex_count, s.face_count, s.quad_count, s.triangle_count, s.material_count, s.textures
        );
    }
    // ou02A_4.x 只有 16B xof 头：合法空模型（不报错、不产生 part）。
    let raw = dat.must("ou02A_4.x");
    assert_eq!(raw.len(), 16, "ou02A_4.x 的真实长度");
    let m = load_static_x(&raw).expect("ou02A_4.x 应解析为空");
    assert!(m.parts.is_empty());
    assert_eq!(m.summary.mesh_count, 0);
}

/// 其余真实 bin 模型（三角面、带计数面表）的忠实拓扑（2026-12-20 新提取器实测）：
/// ou03A_0.x（功夫战机）、ob41_0.x、ob01_0.x。
#[test]
fn real_other_bin_meshes_faithful_topology() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    // (文件, 网格名, 顶点, 面, 四边面, 三角, 材质数, 贴图数)
    for (name, mesh, verts, faces, quads, tris, mats, ntex) in [
        ("ou03A_0.x", "ou03U", 862usize, 1120usize, 0usize, 1120usize, 2usize, 2usize),
        ("ob41_0.x", "ob41A", 24, 12, 0, 12, 1, 1),
        ("ob01_0.x", "ob01A", 2103, 2928, 0, 2928, 1, 0),
    ] {
        let raw = dat.must(name);
        let m = load_static_x(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        let s = &m.summary;
        assert_eq!(s.mesh_count, 1, "{name}");
        assert_eq!(s.vertex_count, verts, "{name}");
        assert_eq!(s.face_count, faces, "{name}");
        assert_eq!(s.quad_count, quads, "{name} 四边面数");
        assert_eq!(s.triangle_count, tris, "{name} 三角数");
        assert_eq!(s.material_count, mats, "{name}");
        assert_eq!(s.textures.len(), ntex, "{name} 贴图数 {:?}", s.textures);
        assert_eq!(m.parts.len(), mats, "{name} parts");
        assert!(
            m.parts.iter().any(|p| p.mesh_name.as_deref() == Some(mesh)),
            "{name} 网格名应保留 {mesh}"
        );
        let total_tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
        assert_eq!(total_tris, tris, "{name} 实际索引三角数");
        eprintln!(
            "SUMMARY {name}: vertices={} faces={} quads={} triangles={} materials={} textures={:?}",
            s.vertex_count, s.face_count, s.quad_count, s.triangle_count, s.material_count, s.textures
        );
        for p in &m.parts {
            assert_eq!(p.positions.len(), p.normals.len(), "{name}");
            assert_eq!(p.positions.len(), p.uvs.len(), "{name}");
            assert_eq!(p.indices, (0..p.indices.len() as u32).collect::<Vec<_>>(), "{name}");
            for &v in &p.positions {
                assert!(v.iter().all(|x| x.is_finite()), "{name} 顶点非有限 {v:?}");
            }
            for n in &p.normals {
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((len - 1.0).abs() < 1e-4, "{name} 法线未归一化：{n:?}");
            }
        }
        // 首面是三角面 (i0,i1,i2)，面表 IntList 形如 [nFaces, 3, i0, i1, i2, 3, …]。
        let file = parse_xof(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
        fn find_kind<'a>(n: &'a fmt_x::XNode, kind: &str) -> Option<&'a fmt_x::XNode> {
            if n.kind == kind {
                return Some(n);
            }
            n.children.iter().find_map(|c| find_kind(c, kind))
        }
        let mesh_node = file.nodes.iter().find_map(|n| find_kind(n, "Mesh")).expect("Mesh 节点");
        let il: Vec<&Vec<u32>> = mesh_node
            .values
            .iter()
            .filter_map(|v| match v {
                XValue::IntList(xs) => Some(xs),
                _ => None,
            })
            .collect();
        assert_eq!(il.len(), 2, "{name}");
        let fdata = il[1];
        assert_eq!(fdata[0] as usize, faces, "{name} nFaces");
        assert_eq!(fdata[1], 3, "{name} 首面顶点数应为 3（三角面）");
        assert_eq!(fdata.len(), 1 + faces * 4, "{name} 面表长度 = nFaces + 面数×(c+3)");
        // 首面索引（顶点 0,1,2 或等价存在）：全部 < nVerts，且不再混入计数值 3 当索引的证据是
        // 旧读法会把 fdata[1]（==3）当首角；新读法首角 = fdata[2]。
        let first_idx = fdata[2] as usize;
        assert!(first_idx < verts, "{name} 首角 {first_idx} 越界");
        let p_first = &m.parts[0];
        assert!(
            p_first.positions.len() >= 3,
            "{name} 首个 part 至少要有首面三角"
        );
        let wantv = |i: usize| -> [f32; 3] {
            let fl: Vec<&Vec<f32>> = mesh_node
                .values
                .iter()
                .filter_map(|v| match v {
                    XValue::FloatList(fs) => Some(fs),
                    _ => None,
                })
                .collect();
            let fs = fl[0];
            [fs[i * 3], fs[i * 3 + 1], fs[i * 3 + 2]]
        };
        // 仅当首面属于材质 0（parts[0] = 材质 0）时才能直接比；若非材质 0 则按该 part 首三角比对。
        let mi = {
            let ml = mesh_node.child("MeshMaterialList").expect("MeshMaterialList");
            let xs = match &ml.values[0] {
                XValue::IntList(xs) => xs,
                other => panic!("{name}: MeshMaterialList 不是 IntList：{other:?}"),
            };
            xs[2] as usize
        };
        let part = m.parts.iter().find(|p| p.material_index == mi).expect("首面材质 part");
        let want = wantv(first_idx);
        for c in 0..3 {
            assert!(
                (part.positions[0][c] - want[c]).abs() < 1e-3,
                "{name} 首三角首角应为顶点 {first_idx} {want:?}，实际 {:?}",
                part.positions[0]
            );
        }
    }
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

// ===========================================================================
// 2026-12-20 追加：文本 xof（hk01_1_1.x）+ Frame 世界矩阵（au/aa/ao01_1_1.x）
// 数值来自 docs/179 §1/§2/§4 与 `_tmp/3d-assets/xof_probe.py` 的独立只读探测；
// 期望值按 f32 精度写成十进制字面量（容差 1e-4 左右）。
// ===========================================================================

fn find_frame<'a>(frames: &'a [XFrameWorld], name: &str) -> &'a XFrameWorld {
    frames
        .iter()
        .find(|f| f.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("找不到 Frame {name:?}"))
}

fn approx_slice(actual: &[f32], expect: &[f32], tol: f32, what: &str) {
    assert_eq!(actual.len(), expect.len(), "{what}: 长度");
    for (i, (a, e)) in actual.iter().zip(expect).enumerate() {
        assert!(
            (a - e).abs() <= tol,
            "{what}[{i}] = {a} != {e}（容差 {tol}）"
        );
    }
}

fn assert_frame_matrix_sane(f: &XFrameWorld) {
    assert!(
        f.matrix.iter().all(|v| v.is_finite()),
        "{:?} 矩阵有非有限值：{:?}",
        f.name,
        f.matrix
    );
    // 行主序仿射：第 4 列（m[3], m[7], m[11], m[15]）= (0,0,0,1)，平移在 m[12..15]。
    assert_eq!(
        [f.matrix[3], f.matrix[7], f.matrix[11], f.matrix[15]],
        [0.0, 0.0, 0.0, 1.0],
        "{:?} 不是仿射矩阵：{:?}",
        f.name,
        f.matrix
    );
}

#[test]
fn real_au01_frames_are_unit_spawn_anchors() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let raw = dat.must("au01_1_1.x");
    assert!(raw.starts_with(b"xof 0303bin "), "au01_1_1.x 是二进制 xof");
    let file = parse_xof(&raw).expect("au01_1_1.x 应能解析");
    assert_eq!(file.header, b"xof 0303bin 0032");
    let frames = extract_frame_worlds(&file).expect("au01_1_1.x frames");
    // 实测 20 帧 = SCENE_ROOT + 6 个 AW 槽显示名（GA001/GA002/GA004/FRIENDLY01..03）
    //            + 13 个 EF 槽显示名（ENEMY01..13）；深度优先顺序与文件一致。
    let names: Vec<&str> = frames
        .iter()
        .map(|f| f.name.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(
        names,
        [
            "SCENE_ROOT",
            "FRIENDLY01",
            "FRIENDLY02",
            "FRIENDLY03",
            "GA001",
            "GA002",
            "GA004",
            "ENEMY01",
            "ENEMY02",
            "ENEMY03",
            "ENEMY04",
            "ENEMY05",
            "ENEMY06",
            "ENEMY07",
            "ENEMY08",
            "ENEMY09",
            "ENEMY10",
            "ENEMY11",
            "ENEMY12",
            "ENEMY13"
        ],
        "au01_1_1.x 的 20 个 Frame"
    );
    for f in &frames {
        assert_frame_matrix_sane(f);
    }
    assert_eq!(frames[0].translation(), [0.0, 0.0, 0.0]);

    // 出生锚点矩阵（世界 = local · SCENE_ROOT(identity)）。GA001 还带一个 yaw 小旋转。
    let ga001 = find_frame(&frames, "GA001");
    approx_slice(
        &ga001.matrix,
        &[
            -0.998341978,
            0.0,
            0.0575640015,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            -0.0575640015,
            0.0,
            -0.998341978,
            0.0,
            1400.0,
            0.0,
            -5600.0,
            1.0,
        ],
        1e-5,
        "GA001 world",
    );
    approx_slice(
        &find_frame(&frames, "FRIENDLY01").translation(),
        &[0.0, 0.0, -12600.0],
        1e-4,
        "FRIENDLY01 平移",
    );
    approx_slice(
        &find_frame(&frames, "ENEMY01").translation(),
        &[-11300.0, 600.0, 6000.0],
        1e-4,
        "ENEMY01 平移",
    );
    approx_slice(
        &find_frame(&frames, "ENEMY01").matrix,
        &[
            -0.873772025,
            0.0,
            -0.486335009,
            0.0,
            0.0,
            1.0,
            0.0,
            0.0,
            0.486335009,
            0.0,
            -0.873772025,
            0.0,
            -11300.0,
            600.0,
            6000.0,
            1.0,
        ],
        1e-5,
        "ENEMY01 world",
    );
    approx_slice(
        &find_frame(&frames, "ENEMY13").translation(),
        &[-4000.0, -4100.0, 14500.0],
        1e-4,
        "ENEMY13 平移",
    );

    // ---- 与 AW_UNIT #105 对比（mp01_1_1.tbl；AW 槽 0 = MU100 = UN1001 = GA001）----
    // docs/179 §2.6：单位记录的 +5（base 100 + 5 = #105）是 16 个 float 的“兜底”矩阵；
    // 伪 C sub_44BDD0（:52388-52416）优先取 +4 显示名 → au 帧世界矩阵，只有显示名缺失才读 +5。
    // 本关 19/19 个显示名都命中 au01_1_1.x，所以单位出生位置应取上面的 GA001 帧矩阵。
    let tbl = dat.must("mp01_1_1.tbl");
    let iidx = fmt_tbl::Iidx::parse(&tbl).expect("mp01_1_1.tbl 是 IIDX");
    let raw105 = iidx.get_by_id("AW_UNIT", 105).expect("AW_UNIT #105");
    let text105 = String::from_utf8_lossy(raw105);
    let text105 = text105.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let m105: Vec<f32> = text105
        .split(',')
        .map(|v| v.trim().parse::<f32>().expect("float"))
        .collect();
    assert_eq!(m105.len(), 16, "AW_UNIT #105 = {text105:?}");
    // #105 的值：平移 (-21800,-500,-26000)，旋转 0.618409 / -0.785857（与 au 帧不同）。
    approx_slice(&m105[12..16], &[-21800.0, -500.0, -26000.0, 1.0], 1e-3, "#105 平移");
    approx_slice(&m105[0..4], &[0.618409, 0.0, -0.785857, 0.0], 1e-4, "#105 row0");
    // 两者确实不同（平移差 ~2 万；旋转矩阵也不同）→ 不能拿 #105 当出生矩阵。
    assert!((m105[12] - ga001.translation()[0]).abs() > 1000.0, "#105 与 au GA001 平移应不同");
    assert!((m105[0] - ga001.matrix[0]).abs() > 0.1, "#105 与 au GA001 旋转应不同");

    eprintln!("au01_1_1.x frames = {names:?}");
    eprintln!("GA001 world (au01_1_1.x)   = {:?}", ga001.matrix);
    eprintln!("AW_UNIT #105 (mp01_1_1)     = {m105:?}");
}

#[test]
fn real_aa01_frames_lights_and_asteroids() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let raw = dat.must("aa01_1_1.x");
    assert!(raw.starts_with(b"xof 0303bin "), "aa01_1_1.x 是二进制 xof");
    let file = parse_xof(&raw).expect("aa01_1_1.x 应能解析");
    let frames = extract_frame_worlds(&file).expect("aa01_1_1.x frames");
    let names: Vec<&str> = frames
        .iter()
        .map(|f| f.name.as_deref().unwrap_or(""))
        .collect();
    // 实测 33 帧 = SCENE_ROOT + 30 个小行星 + Light1 + Light2（后两者在末尾）。
    assert_eq!(names.len(), 33);
    assert_eq!(names[0], "SCENE_ROOT");
    assert_eq!(names.len() - 3, 30, "小行星帧数");
    let n_ast01 = names.iter().filter(|n| n.starts_with("ast01_")).count();
    let n_ast02 = names.iter().filter(|n| n.starts_with("ast02_")).count();
    let n_ast03 = names.iter().filter(|n| n.starts_with("ast03_")).count();
    assert_eq!((n_ast01, n_ast02, n_ast03), (5, 10, 15), "SCENE #105/#115/#125 的 5/10/15 组");
    for want in [
        "ast01_01",
        "ast01_05",
        "ast02_01",
        "ast02_10",
        "ast03_01",
        "ast03_15",
        "Light1",
        "Light2",
    ] {
        assert!(names.contains(&want), "缺 {want}");
    }
    assert!(names.contains(&"Light1") && names.contains(&"Light2"));
    for f in &frames {
        assert_frame_matrix_sane(f);
    }

    // ---- 灯光帧：平移 (0,0,0)；世界矩阵是纯旋转（局部 = 世界；SCENE_ROOT 恒等）----
    // 伪 C sub_444A90 / sub_444E30（GA_chs_window.c:48715-48721 / 48783-48789）在
    // GetFrameWorldMatrix 之后把 v5[12..14] 写进灯光 +52..60（D3DLIGHT8.Position）、
    // v5[8..10] 写进 +64..72（D3DLIGHT8.Direction）→ **方向候选 = 世界矩阵第 3 行**。
    // （该调用在伪 C 里没显示 out 参数；Iks3DGrp 的符号是
    //  ?GetFrameWorldMatrix@CMObjMgr@@QAEK…KAAVMatrix@XMath@@@Z——第 4 参是 Matrix& 输出，
    //  所以 v5 实际被调用写满，不是 dword_4EC370 的静态默认。）
    let l1 = find_frame(&frames, "Light1");
    let l2 = find_frame(&frames, "Light2");
    assert_eq!(l1.translation(), [0.0, 0.0, 0.0]);
    assert_eq!(l2.translation(), [0.0, 0.0, 0.0]);
    approx_slice(
        &l1.matrix,
        &[
            -0.995884001,
            0.0,
            0.0906329975,
            0.0,
            -0.0133959996,
            0.989015996,
            -0.147201002,
            0.0,
            -0.0896369964,
            -0.147808999,
            -0.984944999,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
        1e-5,
        "Light1 world",
    );
    approx_slice(
        &l2.matrix,
        &[
            0.921185017,
            0.0,
            0.389124006,
            0.0,
            0.219842002,
            0.825112998,
            -0.520439982,
            0.0,
            -0.321070999,
            0.564966977,
            0.760082006,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ],
        1e-5,
        "Light2 world",
    );
    let d1 = [l1.matrix[8], l1.matrix[9], l1.matrix[10]];
    let d2 = [l2.matrix[8], l2.matrix[9], l2.matrix[10]];
    approx_slice(&d1, &[-0.0896369964, -0.147808999, -0.984944999], 1e-5, "Light1 row2");
    approx_slice(&d2, &[-0.321070999, 0.564966977, 0.760082006], 1e-5, "Light2 row2");
    for (what, d) in [("Light1", d1), ("Light2", d2)] {
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-4, "{what} row2 应单位长：{len}");
    }

    // ---- 小行星：非平凡旋转 + 平移（世界 = local；ast01_01 的矩阵用于渲染订正）----
    let a1 = find_frame(&frames, "ast01_01");
    approx_slice(
        &a1.matrix,
        &[
            0.792932987,
            -0.605961025,
            -0.0637810007,
            0.0,
            0.493335992,
            0.577049017,
            0.650870979,
            0.0,
            -0.357598007,
            -0.547563016,
            0.756503999,
            0.0,
            2830.42578,
            5736.99805,
            22213.3418,
            1.0,
        ],
        1e-4,
        "ast01_01 world",
    );
    approx_slice(
        &find_frame(&frames, "ast02_01").translation(),
        &[-13843.4121, -11250.0, 10419.0117],
        1e-2,
        "ast02_01 平移",
    );
    approx_slice(
        &find_frame(&frames, "ast03_15").translation(),
        &[-15374.1973, 9142.81348, -1005.74219],
        1e-2,
        "ast03_15 平移",
    );

    eprintln!("aa01_1_1.x frames({}) = {names:?}", names.len());
    eprintln!("Light1 world = {:?}", l1.matrix);
    eprintln!("Light1 dir(row2) = {d1:?}");
    eprintln!("Light2 world = {:?}", l2.matrix);
    eprintln!("Light2 dir(row2) = {d2:?}");
}

#[test]
fn real_ao01_frames_background_anchors() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let raw = dat.must("ao01_1_1.x");
    assert!(raw.starts_with(b"xof 0303bin "), "ao01_1_1.x 是二进制 xof");
    let file = parse_xof(&raw).expect("ao01_1_1.x 应能解析");
    let frames = extract_frame_worlds(&file).expect("ao01_1_1.x frames");
    let names: Vec<&str> = frames
        .iter()
        .map(|f| f.name.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(names, ["SCENE_ROOT", "frea_01", "planet_01"], "实测 3 帧");
    for f in &frames {
        assert_frame_matrix_sane(f);
    }
    // 两帧都是纯平移（旋转部分 = identity）。docs/179 里的取整值与实测 f32 一致（容差 1e-2）。
    let frea = find_frame(&frames, "frea_01");
    approx_slice(
        &frea.matrix,
        &[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 12770.8936, 17191.873,
            121568.922, 1.0,
        ],
        1e-2,
        "frea_01 world",
    );
    let planet = find_frame(&frames, "planet_01");
    approx_slice(
        &planet.matrix,
        &[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -41852.4062, 0.0,
            115131.852, 1.0,
        ],
        1e-2,
        "planet_01 world",
    );
    eprintln!("ao01_1_1.x frea_01 = {:?}", frea.translation());
    eprintln!("ao01_1_1.x planet_01 = {:?}", planet.translation());
}

/// 行星公告板贴图 `ob20A_0.dds`（gadat020 #1706，16,512 B）真实解码：
/// 64×64 / 32bpp / 无压缩 BGRA8 标准掩码（R=00FF0000 G=0000FF00 B=000000FF A=FF000000）→
/// `fmt_image::Surface`（top-down RGBA8）。含真实 alpha 采样点与“其它 DDS 返回错误”的否定断言。
#[test]
fn real_ob20a_0_dds_decodes_to_rgba_surface() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let raw = dat.must("ob20A_0.dds");
    assert_eq!(raw.len(), 16_512, "实测文件长度 128 + 64·64·4");
    assert_eq!(&raw[0..4], b"DDS ");
    assert_eq!(u32::from_le_bytes(raw[4..8].try_into().unwrap()), 124);
    assert_eq!(u32::from_le_bytes(raw[8..12].try_into().unwrap()), 0xA1007);
    assert_eq!(u32::from_le_bytes(raw[12..16].try_into().unwrap()), 64, "height");
    assert_eq!(u32::from_le_bytes(raw[16..20].try_into().unwrap()), 64, "width");
    assert_eq!(u32::from_le_bytes(raw[76..80].try_into().unwrap()), 32, "pf size");

    let surf = decode_dds(&raw).expect("真实 ob20A_0.dds 应解码");
    assert_eq!((surf.width, surf.height), (64, 64));
    assert_eq!(surf.pixels.len(), 64 * 64 * 4);
    // 真实样本点（文件里是 B,G,R,A；Surface 是 R,G,B,A，行序 top-down 不翻转）。
    assert_eq!(surf.pixel(0, 0), Some([30, 30, 30, 0]), "左上角 alpha=0");
    assert_eq!(surf.pixel(16, 8), Some([16, 16, 15, 255]), "行 8 / 列 16 不透明");
    assert_eq!(surf.pixel(32, 32), Some([14, 10, 0, 255]), "行星中心偏暗");
    // alpha 是真实软边（不是全 255，也不是全 0）。
    let alphas: Vec<u8> = surf.pixels.chunks_exact(4).map(|p| p[3]).collect();
    let n_zero = alphas.iter().filter(|&&a| a == 0).count();
    let n_opaque = alphas.iter().filter(|&&a| a == 255).count();
    let n_soft = alphas.iter().filter(|&&a| a > 0 && a < 255).count();
    assert_eq!(n_zero, 883, "实测 alpha==0 的像素数");
    assert_eq!(n_opaque, 2598, "实测 alpha==255 的像素数");
    assert_eq!(n_soft, 4096 - 883 - 2598, "其余为 1..=254 的软边");
    assert!(!surf.is_opaque());

    // 严格性：同尺寸同来源的其它格式变体必须返回 Err（不静默乱解）。
    let mut dxt = raw.clone();
    dxt[84..88].copy_from_slice(b"DXT1");
    dxt[80..84].copy_from_slice(&4u32.to_le_bytes()); // DDPF_FOURCC
    assert!(decode_dds(&dxt).is_err(), "DXT1 必须拒绝");
    let mut rgb24 = raw.clone();
    rgb24[88..92].copy_from_slice(&24u32.to_le_bytes());
    assert!(decode_dds(&rgb24).is_err(), "24bpp 必须拒绝");
    let mut no_alpha = raw.clone();
    no_alpha[80..84].copy_from_slice(&0x40u32.to_le_bytes()); // DDPF_RGB only
    assert!(decode_dds(&no_alpha).is_err(), "无 alpha 的 RGB 必须拒绝");
    let mut swapped = raw.clone();
    swapped[92..96].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
    assert!(decode_dds(&swapped).is_err(), "非标准通道掩码必须拒绝");
    assert!(decode_dds(&raw[..raw.len() - 1]).is_err(), "截断必须拒绝");
    assert!(decode_dds(&raw[..128]).is_err(), "只有头没有像素必须拒绝");
    eprintln!(
        "ob20A_0.dds → {}×{} RGBA8，alpha: zero={} opaque={} soft={}",
        surf.width, surf.height, n_zero, n_opaque, n_soft
    );
}

/// 公告板 / CFlare 的 `.mox` 薄 schema 实测（`ob20A.mox` / `ob60A.mox`）：
/// 没有 `#0` 网格，只有 `[Mesh] Tex`；无名 ordinal `#0..#5` = UV(0,0,1,1) + 世界宽高（语义未证）。
/// 普通单位网格 mox 不受影响（`mesh_names` 仍 5 个、`tex/quad` 为 None）。
#[test]
fn real_billboard_mox_exposes_tex_and_quad_size() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let planet = parse_mox(&dat.must("ob20A.mox")).expect("ob20A.mox 应能解析（billboard）");
    assert!(planet.mesh_names.is_empty(), "billboard 没有 #0 网格：{:?}", planet.mesh_names);
    assert_eq!(planet.tex.as_deref(), Some("ob20A_0.dds"));
    assert_eq!(planet.quad, Some([0.0, 0.0, 1.0, 1.0, 5000.0, 5000.0]));
    assert_eq!((planet.description.mode, planet.description.cull), (1, 1));
    assert_eq!((planet.description.gouraud, planet.description.light), (1, 0));

    let flare = parse_mox(&dat.must("ob60A.mox")).expect("ob60A.mox 应能解析（CFlare billboard）");
    assert!(flare.mesh_names.is_empty(), "CFlare 没有 #0 网格：{:?}", flare.mesh_names);
    assert_eq!(flare.tex.as_deref(), Some("ob60A.bmp"));
    assert_eq!(flare.quad, Some([0.0, 0.0, 1.0, 1.0, 60000.0, 30000.0]));
    assert_eq!(flare.description.mode, 2, "Description.Mode=2 = CFlare");
    assert_eq!(flare.description.overwrite, 1);

    // 普通网格 mox 的既有语义不变：ou02A 仍是 5 个 #0..#4、无 Tex、无公告板 ordinal。
    let unit = parse_mox(&dat.must("ou02A.mox")).expect("ou02A.mox");
    assert_eq!(unit.mesh_names.len(), 5);
    assert_eq!(unit.tex, None);
    assert_eq!(unit.quad, None);
    // CFlare 光斑贴图本身实测仍是 64×64 24bpp BMP，可被既有 decode_bmp 解出。
    let bmp = decode_bmp(&dat.must("ob60A.bmp")).expect("ob60A.bmp 24bpp 应解码");
    assert_eq!((bmp.width, bmp.height), (64, 64));
    assert_eq!(bmp.pixels.len(), 64 * 64 * 4);
    eprintln!(
        "billboard mox: planet Tex={:?} quad={:?} / flare Tex={:?} quad={:?}",
        planet.tex, planet.quad, flare.tex, flare.quad
    );
}

#[test]
fn real_hk01_1_1_text_parse_frames_and_mesh() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let raw = dat.must("hk01_1_1.x");
    assert!(
        raw.starts_with(b"xof 0303txt "),
        "hk01_1_1.x 是文本 xof（真实长度 {}）",
        raw.len()
    );
    let file = parse_xof(&raw).expect("hk01_1_1.x 的 xof 0303txt 应能解析");
    assert_eq!(file.header, b"xof 0303txt 0032");
    // 顶层 = 命名 Material + Frame 树；3 个 template 声明（XSkinMeshHeader / VertexDuplicationIndices /
    // SkinWeights）只是声明，必须被跳过、不能变成节点。
    assert_eq!(
        file.nodes.iter().map(|n| n.kind.as_str()).collect::<Vec<_>>(),
        ["Material", "Frame"],
        "hk01_1_1.x 的顶层节点（template 已跳过）"
    );
    assert_eq!(file.nodes[0].name.as_deref(), Some("hk01_1_1_Default"));
    let root = &file.nodes[1];
    assert_eq!(root.kind, "Frame");
    assert_eq!(root.name.as_deref(), Some("Frame_SCENE_ROOT"));

    // 树里不能出现蒙皮模板名（它们只出现在被跳过的 template 声明里）。
    fn walk_kinds<'a>(n: &'a fmt_x::XNode, out: &mut Vec<&'a str>) {
        out.push(n.kind.as_str());
        for c in &n.children {
            walk_kinds(c, out);
        }
    }
    let mut kinds = Vec::new();
    for n in &file.nodes {
        walk_kinds(n, &mut kinds);
    }
    for banned in ["XSkinMeshHeader", "VertexDuplicationIndices", "SkinWeights"] {
        assert!(
            !kinds.contains(&banned),
            "{banned} 只是 template 声明，不应成为实例节点：{kinds:?}"
        );
    }

    // Frame 树：2 层恒等矩阵（Frame_SCENE_ROOT → Frame1_hk01_1_1_Layer1）。
    let frames = extract_frame_worlds(&file).expect("hk01_1_1.x frames");
    let names: Vec<&str> = frames
        .iter()
        .map(|f| f.name.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(names, ["Frame_SCENE_ROOT", "Frame1_hk01_1_1_Layer1"]);
    let identity = [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    for f in &frames {
        assert_eq!(f.matrix, identity, "{:?} 应为恒等", f.name);
    }

    // 文本 Mesh：数值归组与二进制同形，且保留每面顶点数
    // `[IntList[n], FloatList[3n], IntList[nFaces, c0, i0..i(c0-1), c1, …]]`。
    let layer = root
        .children
        .iter()
        .find(|c| c.kind == "Frame")
        .expect("内层 Frame");
    let mesh = layer
        .children
        .iter()
        .find(|c| c.kind == "Mesh")
        .expect("Mesh Mesh_hk01_1_1");
    assert_eq!(mesh.name.as_deref(), Some("Mesh_hk01_1_1"));
    assert_eq!(mesh.values.len(), 3, "Text Mesh 的三个数据段：nVerts / verts / faces");
    assert_eq!(mesh.values[0], XValue::IntList(vec![8]));
    match &mesh.values[1] {
        XValue::FloatList(xs) => assert_eq!(xs.len(), 24, "8 顶点 × 3"),
        other => panic!("Mesh 顶点应为 FloatList，实际 {other:?}"),
    }
    match &mesh.values[2] {
        // 4 个四边面：nFaces=4，每面 `c=4` + 4 个索引（文本里 `4;1,2,6,5; 4;3,7,6,2; …` 原样保留）。
        XValue::IntList(xs) => {
            assert_eq!(xs[0], 4, "nFaces");
            assert_eq!(xs.len(), 1 + 4 * 5, "4 面 × (c=4 + 4 索引) + nFaces：{xs:?}");
            assert_eq!(
                &xs[1..],
                &[
                    4, 1, 2, 6, 5, //
                    4, 3, 7, 6, 2, //
                    4, 0, 4, 7, 3, //
                    4, 0, 1, 5, 4
                ]
            );
        }
        other => panic!("Mesh 面表应为 IntList，实际 {other:?}"),
    }
    // MeshNormals 的逐面角法线表同形（带每面顶点数）：4 面各 c=4。
    match &mesh.child("MeshNormals").expect("MeshNormals").values[2] {
        XValue::IntList(xs) => {
            assert_eq!(xs.len(), 1 + 4 * 5, "MeshNormals 面表：{xs:?}");
            assert_eq!(
                &xs[1..],
                &[
                    4, 1, 2, 6, 5, //
                    4, 3, 7, 6, 2, //
                    4, 0, 4, 7, 3, //
                    4, 0, 1, 5, 4
                ]
            );
        }
        other => panic!("MeshNormals 面表应为 IntList，实际 {other:?}"),
    }

    // 命名 Material 的引用块 `{ hk01_1_1_Default }` 已内联成 MeshMaterialList 的 Material 子节点。
    let mml = mesh.child("MeshMaterialList").expect("MeshMaterialList");
    assert_eq!(mml.values, vec![XValue::IntList(vec![1, 4, 0, 0, 0, 0])]);
    let mats: Vec<&fmt_x::XNode> = mml.children_of("Material").collect();
    assert_eq!(mats.len(), 1, "引用块应内联成 1 个 Material 子节点");
    assert_eq!(mats[0].name.as_deref(), Some("hk01_1_1_Default"));
    assert_eq!(
        mats[0].values,
        vec![XValue::FloatList(vec![0.784314, 0.784314, 0.784314, 1.0, 51.200001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])]
    );

    // Mesh 提取：8 顶点 / 4 个四边面 → 8 个三角（角顶点 24 个）。
    let m = extract_static_mesh(&file).expect("文本 Mesh 应能提取（8 顶点 / 4 四边面）");
    assert_eq!(m.summary.mesh_count, 1);
    assert_eq!(m.summary.vertex_count, 8);
    assert_eq!(m.summary.face_count, 4);
    assert_eq!(m.summary.quad_count, 4);
    assert_eq!(m.summary.triangle_count, 8);
    assert_eq!(m.summary.material_count, 1);
    assert!(m.summary.textures.is_empty(), "hk 文本盒无贴图");
    assert_eq!(m.parts.len(), 1);
    let p = &m.parts[0];
    assert_eq!(p.mesh_name.as_deref(), Some("Mesh_hk01_1_1"));
    assert_eq!(p.material_index, 0);
    assert_eq!(p.positions.len(), 24);
    assert_eq!(p.normals.len(), 24);
    assert_eq!(p.uvs.len(), 24);
    assert_eq!(p.indices, (0..24u32).collect::<Vec<_>>());
    // 顶点落在 ±16000 × ±5000 × ±16000 的盒子 8 个角上。
    let mut corners = std::collections::BTreeSet::new();
    for pos in &p.positions {
        assert!(
            (pos[0].abs() - 16000.0).abs() < 1e-3
                && (pos[1].abs() - 5000.0).abs() < 1e-3
                && (pos[2].abs() - 16000.0).abs() < 1e-3,
            "顶点不在盒子上：{pos:?}"
        );
        corners.insert([pos[0].to_bits(), pos[1].to_bits(), pos[2].to_bits()]);
    }
    assert_eq!(corners.len(), 8, "展开后仍是 8 个不同角点");
    // 法线：文本里的 ±0.707107，提取后应单位长。
    for n in &p.normals {
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-4, "法线未归一化：{n:?} len={len}");
    }
    // 材质：文本 `0.784314;0.784314;0.784314;1;; 51.200001; 0;0;0;; 0;0;0;;`
    approx_slice(&p.material.diffuse, &[0.784314, 0.784314, 0.784314, 1.0], 1e-5, "hk diffuse");
    assert!((p.material.power - 51.200001).abs() < 1e-3);
    assert_eq!(p.material.specular, [0.0, 0.0, 0.0]);
    assert_eq!(p.material.emissive, [0.0, 0.0, 0.0]);
    assert!(p.texture.is_none());
    // 一步式 load_static_x 与两步结果一致。
    let m2 = load_static_x(&raw).expect("load_static_x(hk01_1_1.x)");
    assert_eq!(m2.summary, m.summary);
    eprintln!(
        "SUMMARY hk01_1_1.x: vertices={} faces={} quads={} triangles={} materials={} textures={:?}",
        m.summary.vertex_count,
        m.summary.face_count,
        m.summary.quad_count,
        m.summary.triangle_count,
        m.summary.material_count,
        m.summary.textures
    );
}

/// 全库扫一遍：`gadat*.pak` 里所有 `xof 0303txt` 负载（docs/179 记为 39 个，全是 hk 天空盒）
/// 都必须能：解析（template 跳过）→ 取 Frame 世界矩阵（每个 2 帧）→ 提取静态网格
/// （1 个 Mesh、全等长面——25 个全四边面 + 14 个全三角面、1 个材质、无贴图）。
/// 既覆盖 hk01_1_1.x 的“顶层命名 Material + 引用块”，也覆盖另一些 hk 文件把 `Material { … }`
/// 内联在 `MeshMaterialList` 里的写法，以及三角面/四边面两种面表。
#[test]
fn real_all_text_xof_files_parse_and_extract() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let mut text_files = 0usize;
    let mut with_mesh = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for a in &dat.archives {
        for e in a.entries() {
            let Ok(sig) = a.sniff(e) else { continue };
            if &sig != b"xof " {
                continue;
            }
            let Ok(raw) = a.read_all(e) else { continue };
            if !(raw.len() >= 11 && raw[..11].eq_ignore_ascii_case(b"xof 0303txt")) {
                continue;
            }
            text_files += 1;
            let tag = format!("hash=0x{:08X} len={}", e.hash, raw.len());
            let file = match parse_xof(&raw) {
                Ok(f) => f,
                Err(err) => {
                    failures.push(format!("{tag}: parse: {err}"));
                    continue;
                }
            };
            if file.header != b"xof 0303txt 0032" {
                failures.push(format!(
                    "{tag}: header {:?}",
                    String::from_utf8_lossy(&file.header)
                ));
            }
            match extract_frame_worlds(&file) {
                Ok(frames) => {
                    if frames.len() != 2 {
                        failures.push(format!(
                            "{tag}: frames={}（期望 2：ROOT + Layer1）",
                            frames.len()
                        ));
                    }
                }
                Err(err) => failures.push(format!("{tag}: frames: {err}")),
            }
            match extract_static_mesh(&file) {
                Ok(m) => {
                    let s = &m.summary;
                    // 39 个文本盒里 25 个全四边面（quad_count==face_count, tris=2×faces）、
                    // 14 个全三角面（quad_count==0, tris=face_count）；不允许混合/空。
                    let all_quads = s.quad_count == s.face_count && s.face_count > 0;
                    let all_tris = s.quad_count == 0 && s.face_count > 0;
                    let tri_ok = if all_quads {
                        s.triangle_count == 2 * s.face_count
                    } else if all_tris {
                        s.triangle_count == s.face_count
                    } else {
                        false
                    };
                    let parts_ok = m.parts.len() == 1
                        && !m.parts[0].positions.is_empty()
                        && m.parts[0].positions.len() == m.parts[0].normals.len()
                        && m.parts[0].positions.len() == m.parts[0].uvs.len()
                        && m.parts[0].indices.len() == m.parts[0].positions.len()
                        && m.parts[0].positions.iter().all(|p| p.iter().all(|v| v.is_finite()));
                    if s.mesh_count != 1
                        || !tri_ok
                        || s.material_count != 1
                        || !s.textures.is_empty()
                        || !parts_ok
                    {
                        failures.push(format!(
                            "{tag}: summary {s:?} parts={} (all_quads={all_quads} all_tris={all_tris} parts_ok={parts_ok})",
                            m.parts.len()
                        ));
                    } else {
                        with_mesh += 1;
                    }
                }
                Err(err) => failures.push(format!("{tag}: mesh: {err}")),
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} 个文本 xof 有问题：\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!(text_files, 39, "gadat*.pak 里的 xof 0303txt 数（docs/179 侦察为 39）");
    assert_eq!(with_mesh, 39, "39 个文本 hk 盒都应能提取出网格");
}

#[test]
fn real_effect_meshes_and_texture_load_with_placeholder_frames_ignored() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    // 真实 CEffect 网格：oe130A01.mox → oe130A01_0.x（3 张交叉 quad，12 顶点 / 6 三角），
    // 占位全零 FrameTransformMatrix 必须被忽略，否则顶点全被压到原点。
    let x = dat.must("oe130A01_0.x");
    let fx = fmt_x::load_static_x_effect(&x).expect("oe130A01_0.x effect 加载");
    assert_eq!(fx.summary.mesh_count, 1);
    assert_eq!(fx.summary.vertex_count, 12);
    assert_eq!(fx.summary.face_count, 6);
    assert_eq!(fx.summary.triangle_count, 6);
    assert_eq!(fx.summary.textures, vec!["oe130U00.bmp".to_string()]);
    assert_eq!(fx.parts.len(), 1);
    let part = &fx.parts[0];
    assert_eq!(part.positions.len(), 18, "6 三角展开 18 角顶点");
    assert_eq!(part.indices, (0..18).collect::<Vec<u32>>());
    let mut mn = [f32::INFINITY; 3];
    let mut mx = [f32::NEG_INFINITY; 3];
    for p in &part.positions {
        for a in 0..3 {
            mn[a] = mn[a].min(p[a]);
            mx[a] = mx[a].max(p[a]);
        }
    }
    for a in 0..3 {
        assert!((mn[a] + 10.5).abs() < 1e-4, "min[{a}]={}", mn[a]);
        assert!((mx[a] - 10.5).abs() < 1e-4, "max[{a}]={}", mx[a]);
    }
    assert!(part.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
    // 普通 load_static_x 仍会被占位矩阵压成 0（证明 effect 加载器是必要的，而非改了普通语义）。
    let collapsed = load_static_x(&x).expect("普通提取仍可解析");
    assert!(
        collapsed.parts[0].positions.iter().all(|p| p.iter().all(|v| *v == 0.0)),
        "普通 load_static_x 应照旧应用占位矩阵"
    );
    // 真实贴图 24bpp BMP 128×128。
    let bmp = decode_bmp(&dat.must("oe130U00.bmp")).expect("oe130U00.bmp 解码");
    assert_eq!((bmp.width, bmp.height), (128, 128));
    // 真实命中特效 oe521A01_0.x：3 个 quad（每 quad 2 三角）、非零帧矩阵原样生效，320 半边。
    let hit = fmt_x::load_static_x_effect(&dat.must("oe521A01_0.x")).expect("oe521A01_0.x effect 加载");
    assert_eq!(hit.summary.mesh_count, 3);
    assert_eq!(hit.summary.triangle_count, 6);
    assert!(hit.parts.len() >= 1, "按材质/帧拆分后有 part");
    let hit_bmp = decode_bmp(&dat.must("oe521U00.bmp")).expect("oe521U00.bmp 解码");
    assert_eq!((hit_bmp.width, hit_bmp.height), (128, 128));
    assert_eq!(hit.parts.iter().map(|p| p.texture.as_deref()).collect::<Vec<_>>(), vec![Some("oe521U00.bmp"); hit.parts.len()]);
    // mox schema：oe130A01 / oe521A01 的 [Mesh] #0 分别是上面的 .x。
    let m = parse_mox(&dat.must("oe130A01.mox")).expect("oe130A01.mox");
    assert_eq!(m.mesh_names, vec!["oe130A01_0.x".to_string()]);
    assert_eq!(m.description.light, 0, "CEffect 关闭 D3D 光照（加法发光）");
    assert_eq!(m.motion_count, 1);
    let m521 = parse_mox(&dat.must("oe521A01.mox")).expect("oe521A01.mox");
    assert_eq!(m521.mesh_names, vec!["oe521A01_0.x".to_string()]);
    assert_eq!(m521.description.light, 0);
}

/// docs/221：命中连播 6 段 + 备选束身/头部资源的静态可加载性（只读真实资源）。
#[test]
fn real_hit_sequence_and_alt_beam_effect_meshes_load_statically() {
    let Some(dat) = Dat::open() else {
        return;
    };
    // 命中连播 `oe521A.tbl [Effect0..5]` → `oe521A01..06.mox`：
    //   A01..A03 = 3 张交叉 quad（6 三角，顶点最大坐标 ≈±211/~±219/~±208，贴图 oe521U00.bmp 128×128 橙红爆发星芒）；
    //   A04..A06 = 1 张斜置 quad（2 三角，最大坐标绝对值 ≈852/396/384，贴图 oe521U21.bmp 64×64 橙红冲击环）。
    let hits: [(&str, &str, usize, usize, &str, f32, u32); 6] = [
        ("oe521A01.mox", "oe521A01_0.x", 3, 6, "oe521U00.bmp", 211.0, 128),
        ("oe521A02.mox", "oe521A02_0.x", 3, 6, "oe521U00.bmp", 222.0, 128),
        ("oe521A03.mox", "oe521A03_0.x", 3, 6, "oe521U00.bmp", 208.0, 128),
        ("oe521A04.mox", "oe521A04_0.x", 1, 2, "oe521U21.bmp", 852.0, 64),
        ("oe521A05.mox", "oe521A05_0.x", 1, 2, "oe521U21.bmp", 396.0, 64),
        ("oe521A06.mox", "oe521A06_0.x", 1, 2, "oe521U21.bmp", 384.4, 64),
    ];
    for (mox, xname, parts, tris, tex, expect_max, tex_w) in hits {
        let m = parse_mox(&dat.must(mox)).expect(mox);
        assert_eq!(m.mesh_names, vec![xname.to_string()], "{mox} [Mesh] #0");
        assert_eq!(m.description.light, 0, "{mox} CEffect 关 D3D 光照");
        let xm = fmt_x::load_static_x_effect(&dat.must(xname)).expect(xname);
        assert_eq!(xm.parts.len(), parts, "{xname} parts");
        assert_eq!(xm.summary.triangle_count, tris, "{xname} triangles");
        assert!(xm.parts.iter().all(|p| p.texture.as_deref() == Some(tex)), "{xname} texture {tex}");
        assert!(xm.parts.iter().all(|p| p.positions.iter().all(|v| v.iter().all(|c| c.is_finite()))));
        let mut mx = 0.0f32;
        for p in &xm.parts {
            for v in &p.positions {
                for c in v {
                    mx = mx.max(c.abs());
                }
            }
        }
        assert!((mx - expect_max).abs() < 2.0, "{xname} 最大坐标 {mx} 应≈{expect_max}");
        let bmp = decode_bmp(&dat.must(tex)).expect(tex);
        assert_eq!((bmp.width, bmp.height), (tex_w, tex_w), "{tex} 尺寸");
    }
    // 备选束身/头部：`oe130A02` = 2 张 ±12 交叉 quad（4 三角）横向蓝色光束贴图 oe131U00.bmp 64×64 → 实际用作束身；
    // `oe130B01` = 3 张 ±10.5 交叉 quad（6 三角）星芒贴图 oe130M00.bmp 64×64 → 探测可静态加载，
    // 但比已用的 oe130A01（128×128 星芒）小，未纳入绘制；`oe130C01`（32×32）同样可加载未用。
    let alt: [(&str, &str, usize, usize, &str, f32, u32); 3] = [
        ("oe130A02.mox", "oe130A02_0.x", 1, 4, "oe131U00.bmp", 12.0, 64),
        ("oe130B01.mox", "oe130B01_0.x", 1, 6, "oe130M00.bmp", 10.5, 64),
        ("oe130C01.mox", "oe130C01_0.x", 1, 6, "oe130L00.bmp", 10.5, 32),
    ];
    for (mox, xname, parts, tris, tex, expect_max, tex_w) in alt {
        let m = parse_mox(&dat.must(mox)).expect(mox);
        assert_eq!(m.mesh_names, vec![xname.to_string()], "{mox} [Mesh] #0");
        assert_eq!(m.description.light, 0);
        let xm = fmt_x::load_static_x_effect(&dat.must(xname)).expect(xname);
        assert_eq!(xm.parts.len(), parts, "{xname} parts");
        assert_eq!(xm.summary.triangle_count, tris, "{xname} triangles");
        assert!(xm.parts.iter().all(|p| p.texture.as_deref() == Some(tex)), "{xname} texture {tex}");
        let mut mx = 0.0f32;
        for p in &xm.parts {
            for v in &p.positions {
                for c in v {
                    mx = mx.max(c.abs());
                }
            }
        }
        assert!((mx - expect_max).abs() < 1e-2, "{xname} 最大坐标 {mx} 应≈{expect_max}");
        let bmp = decode_bmp(&dat.must(tex)).expect(tex);
        assert_eq!((bmp.width, bmp.height), (tex_w, tex_w), "{tex} 尺寸");
    }
}

/// docs/224：真实击毁爆炸表 `oe050A.tbl` → A01/A02 为静态 `.x` 网格（各带真实 motion），
/// A03 是真实**粒子图集**（无静态 `.x`，`[Motion] Num=0`）：16 帧 4×4 UV + 每帧 0.064s +
/// `oe050U00.bmp` 256×256。该测试只做只读解析，不依赖桌面渲染模块。
#[test]
fn real_oe050_kill_explosion_meshes_and_particle_atlas_parse() {
    let Some(dat) = Dat::open() else {
        return;
    };
    for (mox, xname, motion, tex, half, bmp_wh, peak) in [
        ("oe050A01.mox", "oe050A01_0.x", "oe050A01_motion_0.x", "oe051U00.bmp", 35.0f32, 128u32, 4.0f32),
        ("oe050A02.mox", "oe050A02_0.x", "oe050A02_motion_0.x", "oe052U00.bmp", 70.0, 128, 2.0),
    ] {
        let m = parse_mox(&dat.must(mox)).expect(mox);
        assert_eq!(m.mesh_names, vec![xname.to_string()], "{mox} [Mesh] #0");
        assert_eq!(m.motion_count, 1, "{mox} [Motion] Num=1");
        assert!(m.particle_atlas.is_none(), "{mox} 不是粒子图集");
        assert_eq!(m.description.light, 0, "{mox} CEffect 关闭 D3D 光照");
        let xm = fmt_x::load_static_x_effect(&dat.must(xname)).expect(xname);
        assert!(!xm.parts.is_empty(), "{xname}: 至少 1 part");
        assert_eq!(xm.parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(), 6, "{xname}: 3 张交叉 quad=6 三角");
        assert!(xm.parts.iter().all(|p| p.texture.as_deref() == Some(tex)), "{xname} 贴图 {tex}");
        let mut mx = 0.0f32;
        for p in &xm.parts {
            for v in &p.positions {
                for c in v {
                    mx = mx.max(c.abs());
                }
            }
        }
        assert!((mx - half).abs() < 1e-2, "{xname} 静态局部半边 {mx} ≠ {half}");
        let bmp = decode_bmp(&dat.must(tex)).expect(tex);
        assert_eq!((bmp.width, bmp.height), (bmp_wh, bmp_wh));
        let mot = fmt_x::parse_motion_x(&dat.must(motion)).expect("真实 motion");
        assert_eq!(mot.sets.len(), 1);
        assert_eq!(mot.sets[0].animations.len(), 1);
        assert_eq!(mot.sets[0].peak_scale(), [peak; 3]);
    }
    // A03：IIDX 容器解析成功，但没有 `.x` 网格名，也不是公告板；particle_atlas 给出 16 帧。
    let a03 = parse_mox(&dat.must("oe050A03.mox")).expect("oe050A03.mox");
    assert!(a03.mesh_names.is_empty(), "A03 无静态网格名（不伪造 _0.x）: {:?}", a03.mesh_names);
    assert_eq!(a03.motion_count, 0, "A03 [Motion] Num=0，无 *_motion_0.x");
    assert!(a03.tex.as_deref() == Some("oe050U00.bmp"));
    let atlas = a03.particle_atlas.as_ref().expect("A03 粒子图集元数据");
    assert_eq!(atlas.texture, "oe050U00.bmp");
    assert!(!atlas.looped, "Anim_0 Loop=0 非循环");
    assert_eq!(atlas.frames.len(), 16);
    for (i, f) in atlas.frames.iter().enumerate() {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let want = [col * 0.25, row * 0.25, (col + 1.0) * 0.25, (row + 1.0) * 0.25];
        for k in 0..4 {
            assert!((f.uv[k] - want[k]).abs() < 1e-6, "帧 {i} UV[{k}] = {} ≠ {}", f.uv[k], want[k]);
        }
        assert_eq!(f.size, [150.0, 150.0], "帧 {i} 名义 150×150");
        assert!((f.duration - 0.064).abs() < 1e-6, "帧 {i} 0.064s");
    }
    // docs/226：真实 [Emitter] Num=1 type0 字段（iidx 只读复核）：
    // #0=0 类型 / #1=0 模板 / #2=0.125 间隔 / #3="" Frame / #4=75 半径随机 / #5=0 基准 /
    // #6/#7=360/360 随机欧拉角 / #8=(0,0,0) / #9=0 / #10=0 / #11/#12=360/360 / #13=0 世界空间。
    let em = atlas.emitter.as_ref().expect("A03 [Emitter] type0 严格解析");
    assert_eq!(em.kind, 0, "Emitter #0 type0");
    assert_eq!(em.particle_template, 0, "Emitter #1 → Particle 模板 0");
    assert!((em.interval - 0.125).abs() < 1e-7, "Emitter #2 发射间隔 0.125s");
    assert_eq!(em.frame, "", "Emitter #3 Frame 名（键存在，空串）");
    assert!((em.radius_random - 75.0).abs() < 1e-6, "Emitter #4 半径随机幅度 75");
    assert_eq!(em.radius_base, 0.0, "Emitter #5 半径基准 0");
    assert_eq!(em.euler_random_deg, [360.0, 360.0], "Emitter #6/#7 随机欧拉角 360/360");
    assert_eq!(em.translation_jitter, [0.0, 0.0, 0.0], "Emitter #8 第二向量平移 (0,0,0)");
    assert_eq!(em.secondary_length_random, 0.0, "Emitter #9 第二向量随机长度 0");
    assert_eq!(em.secondary_length_base, 0.0, "Emitter #10 第二向量基准长度 0");
    assert_eq!(em.secondary_random_deg, [360.0, 360.0], "Emitter #11/#12 第二随机角 360/360");
    assert!(!em.local_space, "Emitter #13 = 0 局部空间标志关（世界空间）");
    // 真实 [Particle] Num=1 type0 字段：#2=0.0 fade_in / #3=0.45 hold / #4=0 保持抖动 /
    // #5=0.55 fade_out / #6=0 淡出抖动 / #7=#8=(0,0,0) / #9..#12=0 / #13=#14=(0,0,0) → 出生后静止。
    let ps = atlas.particle.as_ref().expect("A03 [Particle] type0 严格解析");
    assert_eq!((ps.kind, ps.animation), (0, 0), "Particle #0 type0 / #1 Anim_0");
    assert_eq!(ps.fade_in, 0.0, "Particle #2 fade_in 0.0");
    assert!((ps.hold - 0.45).abs() < 1e-7, "Particle #3 hold 0.45s");
    assert_eq!(ps.hold_jitter, 0.0, "Particle #4 hold 抖动 0");
    assert!((ps.fade_out - 0.55).abs() < 1e-7, "Particle #5 fade_out 0.55s");
    assert_eq!(ps.fade_out_jitter, 0.0, "Particle #6 fade_out 抖动 0");
    assert_eq!(ps.scale_jitter, [0.0, 0.0, 0.0], "Particle #7 初缩放抖动全 0");
    assert_eq!(ps.scale_speed, [0.0, 0.0, 0.0], "Particle #8 缩放速度全 0");
    assert_eq!((ps.speed_base, ps.speed_random), (0.0, 0.0), "Particle #9/#10 速度基准/随机全 0");
    assert_eq!((ps.spin_base, ps.spin_random), (0.0, 0.0), "Particle #11/#12 全 0");
    assert_eq!(ps.angle_base_deg, [0.0, 0.0, 0.0], "Particle #13 基础角 (0,0,0)");
    assert_eq!(ps.angle_random_deg, [0.0, 0.0, 0.0], "Particle #14 角随机范围 (0,0,0)");
    let bmp = decode_bmp(&dat.must("oe050U00.bmp")).expect("oe050U00.bmp");
    assert_eq!((bmp.width, bmp.height), (256, 256), "4×4 图集贴图 256×256");
    // 图集第 16 格（cell 3,3，末帧 15）整格纯黑（隐藏缺陷来源；由渲染层数据驱动跳过）。
    let px = |x: u32, y: u32| {
        let o = ((y * 256 + x) as usize) * 4;
        [bmp.pixels[o], bmp.pixels[o + 1], bmp.pixels[o + 2]]
    };
    let mut cell15_max = 0u8;
    for y in 192..256u32 {
        for x in 192..256u32 {
            let p = px(x, y);
            cell15_max = cell15_max.max(p[0]).max(p[1]).max(p[2]);
        }
    }
    assert_eq!(cell15_max, 0, "图集 cell(3,3) 帧 15 整格纯黑（RGB 全 0，24bpp 无 alpha）");
    let mut any_lit_other = false;
    for y in 0..192u32 {
        for x in 0..256u32 {
            let p = px(x, y);
            if p[0] != 0 || p[1] != 0 || p[2] != 0 {
                any_lit_other = true;
            }
        }
    }
    assert!(any_lit_other, "帧 0..14 至少有亮像素（不是整张黑图）");
    // 公告板 mox 保持 atlas=None（不影响已有 ob20A/ob60A 语义）。
    assert!(parse_mox(&dat.must("ob20A.mox")).expect("ob20A").particle_atlas.is_none());
    assert!(parse_mox(&dat.must("ob60A.mox")).expect("ob60A").particle_atlas.is_none());
}

/// docs/228：mox `[Mesh] #Frame` 骨架（`*_frame.x`）合并。真实 ou05A_0.x 的 3 个子网格 Frame
/// 都是单位阵（只读它会把两门 laser 画在舰体原点）；ou05A_frame.x 把 ou05_laser_1/2 放在
/// ou05_Turret_05/06 下（局部平移 −15.525/−6.775/−4.075 与 +15.45/−6.775/−4.075）。
fn part_bounds(p: &fmt_x::XMeshPart) -> ([f32; 3], [f32; 3]) {
    let mut mn = [f32::INFINITY; 3];
    let mut mx = [f32::NEG_INFINITY; 3];
    for v in &p.positions {
        for k in 0..3 {
            mn[k] = mn[k].min(v[k]);
            mx[k] = mx[k].max(v[k]);
        }
    }
    (mn, mx)
}

fn bounds_center(p: &fmt_x::XMeshPart) -> [f32; 3] {
    let (mn, mx) = part_bounds(p);
    [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5]
}

/// 骨架世界矩阵 = identity 时，合并结果应与旧 `load_static_x` 一致：拓扑/材质/位置逐位相同；
/// 法线在合并路径里多了一次「逆转置方向 + 归一化」（identity 下只差末位 ULP），按 1e-5 比较。
fn assert_identity_skeleton_matches_plain(a: &fmt_x::XStaticMesh, b: &fmt_x::XStaticMesh, what: &str) {
    assert_eq!(a.summary, b.summary, "{what}: summary");
    assert_eq!(a.parts.len(), b.parts.len(), "{what}: parts");
    for (i, (pa, pb)) in a.parts.iter().zip(&b.parts).enumerate() {
        assert_eq!(pa.mesh_name, pb.mesh_name, "{what}[{i}]: mesh_name");
        assert_eq!(pa.material_index, pb.material_index, "{what}[{i}]: material_index");
        assert_eq!(pa.material, pb.material, "{what}[{i}]: material");
        assert_eq!(pa.texture, pb.texture, "{what}[{i}]: texture");
        assert_eq!(pa.indices, pb.indices, "{what}[{i}]: indices");
        assert_eq!(pa.positions, pb.positions, "{what}[{i}]: positions 应逐位相同（identity 骨架）");
        assert_eq!(pa.uvs, pb.uvs, "{what}[{i}]: uvs");
        for (k, (na, nb)) in pa.normals.iter().zip(&pb.normals).enumerate() {
            for c in 0..3 {
                assert!((na[c] - nb[c]).abs() < 1e-5, "{what}[{i}] normal[{k}][{c}]: {na:?} vs {nb:?}");
            }
        }
    }
}

#[test]
fn real_ou05a_laser_submeshes_follow_frame_skeleton_turret_05_06() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    let mesh = dat.must("ou05A_0.x");
    let skel = dat.must("ou05A_frame.x");
    // 旧路径（只烘焙 mesh x 自己的 Frame 矩阵）：3 个顶层 Frame 全是单位阵 → 两门 laser 中心都在原点。
    let plain = load_static_x(&mesh).expect("ou05A_0.x");
    let plain_lasers: Vec<_> = plain
        .parts
        .iter()
        .filter(|p| p.mesh_name.as_deref() == Some("ou05U_laser"))
        .collect();
    assert_eq!(plain_lasers.len(), 2, "ou05U_laser 两个 part（laser_1/2）");
    for p in &plain_lasers {
        let c = bounds_center(p);
        assert!(c[0].abs() < 0.05 && c[1].abs() < 0.05, "旧路径 laser 中心在原点附近：{c:?}");
        assert!((c[2] + 7.0).abs() < 0.2, "旧路径 laser 局部 z 中心 ≈ −7：{c:?}");
    }
    // 骨架合并：laser_1 → ou05_Turret_05 (−15.525,−6.775,−4.075)，laser_2 → ou05_Turret_06 (+15.45,…)。
    let merged = load_static_x_with_skeleton(&mesh, &skel).expect("ou05A_0.x + ou05A_frame.x");
    assert_eq!(merged.parts.len(), plain.parts.len(), "part 数不变");
    assert_eq!(merged.summary, plain.summary, "拓扑/材质摘要不变");
    let body = merged
        .parts
        .iter()
        .find(|p| p.mesh_name.as_deref() == Some("ou05U_body"))
        .expect("body part");
    let (bmn, bmx) = part_bounds(body);
    assert!((bmn[0] + 15.52).abs() < 0.05 && (bmx[0] - 15.52).abs() < 0.05, "body 在原点不受影响：{bmn:?}..{bmx:?}");
    let mut laser_centers: Vec<[f32; 3]> = merged
        .parts
        .iter()
        .filter(|p| p.mesh_name.as_deref() == Some("ou05U_laser"))
        .map(bounds_center)
        .collect();
    laser_centers.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());
    assert_eq!(laser_centers.len(), 2);
    let want = [[-15.525, -6.775, -4.075 - 7.0], [15.45, -6.775, -4.075 - 7.0]];
    for (i, c) in laser_centers.iter().enumerate() {
        for k in 0..3 {
            assert!(
                (c[k] - want[i][k]).abs() < 0.1,
                "laser[{i}] 中心 {c:?} 应在 Turret_05/06 世界位置 {want:?}"
            );
        }
    }
    // 法线随骨架（这里只有平移）保持归一、方向不变。
    for p in merged.parts.iter().filter(|p| p.mesh_name.as_deref() == Some("ou05U_laser")) {
        for n in &p.normals {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "法线未归一：{n:?} len={len}");
        }
    }
    // 骨架里找不到同名 Frame → 明确报错（调用方据此回退旧静态路径，不静默画到原点）。
    let err = load_static_x_with_skeleton(&mesh, &dat.must("ou02A_frame.x")).expect_err("错骨架应报错");
    assert!(err.to_string().contains("ou05_body"), "错误信息应指出缺失 Frame：{err}");
}

#[test]
fn real_units_place_cannon_submeshes_on_skeleton_turrets_and_identity_units_match_old() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    // ou17A：cannon_1/2 在 ou17_Turret_01 (0,12.3,126.22) / ou17_Turret_02 (0,−20.8,143.19) 下，
    // Turret_02 带 180° 绕 Z 旋转（cannon 局部 +y 变世界 −y）。
    let mesh = dat.must("ou17A_0.x");
    let plain = load_static_x(&mesh).expect("ou17A_0.x");
    let merged = load_static_x_with_skeleton(&mesh, &dat.must("ou17A_frame.x")).expect("ou17A 骨架");
    let old_cannons: Vec<_> = plain
        .parts
        .iter()
        .filter(|p| p.mesh_name.as_deref() == Some("ou17U_cannon"))
        .map(bounds_center)
        .collect();
    assert_eq!(old_cannons.len(), 2);
    for c in &old_cannons {
        assert!(c[2] < 12.0, "旧路径 cannon 中心应在原点附近（z≈7.8）：{c:?}");
    }
    let mut new_cannons: Vec<_> = merged
        .parts
        .iter()
        .filter(|p| p.mesh_name.as_deref() == Some("ou17U_cannon"))
        .map(bounds_center)
        .collect();
    new_cannons.sort_by(|a, b| a[1].partial_cmp(&b[1]).unwrap());
    // cannon_2（y≈−24.84）排前；cannon_1（y≈16.34）排后；两者 z 均在 126..152。
    assert!((new_cannons[0][0] + 0.114).abs() < 0.1, "cannon_2 x≈−0.114：{:?}", new_cannons[0]);
    assert!((new_cannons[0][1] + 24.843).abs() < 0.1, "cannon_2 世界 y≈−24.843（180° 旋转后）：{:?}", new_cannons[0]);
    assert!((new_cannons[0][2] - 150.964).abs() < 0.1, "cannon_2 z≈150.964：{:?}", new_cannons[0]);
    assert!((new_cannons[1][0] - 0.114).abs() < 0.1, "cannon_1 x≈0.114：{:?}", new_cannons[1]);
    assert!((new_cannons[1][1] - 16.343).abs() < 0.1, "cannon_1 世界 y≈16.343：{:?}", new_cannons[1]);
    assert!((new_cannons[1][2] - 133.994).abs() < 0.1, "cannon_1 z≈133.994：{:?}", new_cannons[1]);
    // 机炮法线经 180° 旋转后仍归一；body 仍按原状在原点。
    for p in merged.parts.iter().filter(|p| p.mesh_name.as_deref() == Some("ou17U_cannon")) {
        for n in &p.normals {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-4, "法线未归一：{n:?} len={len}");
        }
    }
    // ou22A：左右 cannon 带 ±90° 绕 Z 旋转（局部 y 中心 4 → 世界 x 中心 ±56），世界平移 ±52。
    let m22 = load_static_x_with_skeleton(&dat.must("ou22A_0.x"), &dat.must("ou22A_frame.x")).expect("ou22A 骨架");
    let mut c22: Vec<_> = m22
        .parts
        .iter()
        .filter(|p| p.mesh_name.as_deref() == Some("ou22U_cannon"))
        .map(bounds_center)
        .collect();
    c22.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());
    assert_eq!(c22.len(), 2);
    assert!((c22[0][0] + 56.0).abs() < 0.15, "ou22 cannon_2 世界 x≈−56：{:?}", c22[0]);
    assert!((c22[1][0] - 56.0).abs() < 0.15, "ou22 cannon_1 世界 x≈+56：{:?}", c22[1]);
    assert!((c22[0][2] - 10.0).abs() < 0.15 && (c22[1][2] - 10.0).abs() < 0.15, "cannon 世界 z≈10：{c22:?}");
    // 单网格单位 ou02A：骨架里唯一 mesh Frame（ou02）世界矩阵为单位阵 → 与旧 load_static_x 完全一致。
    let a2 = load_static_x(&dat.must("ou02A_0.x")).expect("ou02A_0.x");
    let b2 = load_static_x_with_skeleton(&dat.must("ou02A_0.x"), &dat.must("ou02A_frame.x")).expect("ou02A 骨架");
    assert_identity_skeleton_matches_plain(&a2, &b2, "ou02A");
    // 小行星（ob80A/81A/82A）骨架也是 identity → 合并后与旧结果一致，不影响默认小行星画面。
    let a80 = load_static_x(&dat.must("ob80A_0.x")).expect("ob80A_0.x");
    let b80 = load_static_x_with_skeleton(&dat.must("ob80A_0.x"), &dat.must("ob80A_frame.x")).expect("ob80A 骨架");
    assert_identity_skeleton_matches_plain(&a80, &b80, "ob80A");
    // 多子网格单位都能合并（不报缺 Frame）。
    for stem in ["ou34A", "ou36A", "ou39A"] {
        let m = load_static_x_with_skeleton(&dat.must(&format!("{stem}_0.x")), &dat.must(&format!("{stem}_frame.x")))
            .unwrap_or_else(|e| panic!("{stem} 骨架合并失败：{e}"));
        assert!(!m.parts.is_empty(), "{stem} 有 part");
    }
}
