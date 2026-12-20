//! `xof 0303txt` 文本解析的合成测试（不依赖真实数据容器）：
//! 模板/注释/GUID 跳过、数值归类、嵌套 Frame 世界矩阵（父平移+子平移、子缩放）、
//! 文本 Mesh 的数组归组、命名 Material 的引用块内联 + Mesh 提取。

use fmt_x::{extract_frame_worlds, extract_static_mesh, parse_xof, XValue};

fn approx(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn approx16(a: &[f32; 16], b: &[f32; 16], tol: f32) {
    for i in 0..16 {
        assert!(
            approx(a[i], b[i], tol),
            "m[{i}] = {} != {}（整块 {a:?}）",
            a[i],
            b[i]
        );
    }
}

#[test]
fn text_frames_nested_translation_and_scale() {
    // 注释（//、#、/* */）、template 声明（含 GUID 与 array[...]）、header 块都要跳过。
    let text = "\
xof 0303txt 0032
// line comment
# hash comment
template Foo {
 <01234567-89ab-cdef-0123-456789abcdef>
 DWORD n;
 array FLOAT xs[n];
 array DWORD ids[n];
}
/* block
   comment */
header {
 1;
 2, 3;
}
Frame ROOT {
  // identity
  FrameTransformMatrix {
    1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1;;
  }
  Frame P {
    FrameTransformMatrix { 1,0,0,0, 0,1,0,0, 0,0,1,0, 10,0,0,1;; }
    Frame C {
      FrameTransformMatrix {
        1,0,0,0, // row0
        0,1,0,0, // row1
        0,0,1,0, // row2
        0,5,0,1;; // translation (0,5,0)
      }
    }
    Frame SCALED {
      FrameTransformMatrix { 2,0,0,0, 0,3,0,0, 0,0,4,0, 0,0,0,1;; }
    }
  }
}
";
    let file = parse_xof(text.as_bytes()).expect("synthetic txt 应能解析");
    assert_eq!(file.header, b"xof 0303txt 0032");
    assert_eq!(
        file.nodes.len(),
        1,
        "template/header 声明不入 nodes：{:?}",
        file.nodes.iter().map(|n| &n.kind).collect::<Vec<_>>()
    );
    assert_eq!(file.nodes[0].kind, "Frame");
    assert_eq!(file.nodes[0].name.as_deref(), Some("ROOT"));

    let ws = extract_frame_worlds(&file).expect("frames");
    let names: Vec<&str> = ws.iter().map(|w| w.name.as_deref().unwrap_or("")).collect();
    assert_eq!(names, ["ROOT", "P", "C", "SCALED"], "深度优先顺序");

    // ROOT：FTM 是 identity → 世界 = identity。
    assert_eq!(
        ws[0].matrix,
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
    );

    // P：父 ROOT 为 identity → 世界平移 (10,0,0)。
    assert_eq!(ws[1].translation(), [10.0, 0.0, 0.0]);
    assert_eq!(
        ws[1].matrix,
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 0.0, 0.0, 1.0]
    );

    // C：local 平移 (0,5,0)；世界 = local · parent → 平移 (10,5,0)（先加子，再加父）。
    approx16(
        &ws[2].matrix,
        &[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 5.0, 0.0, 1.0,
        ],
        1e-6,
    );
    assert_eq!(ws[2].translation(), [10.0, 5.0, 0.0]);

    // SCALED：local = diag(2,3,4)（含子缩放）；父平移 (10,0,0) 不缩放 → 世界平移仍是 (10,0,0)。
    assert_eq!(ws[3].translation(), [10.0, 0.0, 0.0]);
    assert_eq!(
        ws[3].matrix,
        [2.0, 0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 10.0, 0.0, 0.0, 1.0]
    );
    // 缩放后的点：局部 (1,1,1) → 世界 (2+10, 3, 4) = (12,3,4)。
    let m = &ws[3].matrix;
    let x = 1.0 * m[0] + 1.0 * m[4] + 1.0 * m[8] + m[12];
    let y = 1.0 * m[1] + 1.0 * m[5] + 1.0 * m[9] + m[13];
    let z = 1.0 * m[2] + 1.0 * m[6] + 1.0 * m[10] + m[14];
    assert_eq!([x, y, z], [12.0, 3.0, 4.0]);
}

#[test]
fn text_skips_template_guid_and_types_scalars() {
    let text = "\
xof 0303txt 0032
template SkinWeights {
 <6f0d123b-bad2-4167-a0d0-80224f25fabb>
 STRING transformNodeName;
 DWORD nWeights;
 array DWORD vertexIndices[nWeights];
 array FLOAT weights[nWeights];
 Matrix4x4 matrixOffset;
}
Material Mat0 {
  0.5;0.25;0.125;1.0;;
  10.0;
  0.0;0.0;0.0;;
  0.0;0.0;0.0;;
  TextureFilename { \"tex0.bmp\"; }
}
Frame F <deadbeef-0000-0000-0000-000000000000> {
  FrameTransformMatrix { 1,0,0,0, 0,1,0,0, 0,0,1,0, 7,8,9,1;; }
}
Scalars { 5; }
Scalars2 { 2.5; }
";
    let file = parse_xof(text.as_bytes()).expect("synthetic txt 应能解析");
    assert_eq!(
        file.nodes.len(),
        4,
        "template 被跳过（Material + Frame + Scalars + Scalars2）：{:?}",
        file.nodes.iter().map(|n| &n.kind).collect::<Vec<_>>()
    );
    // Material：11 个 float → 一个 FloatList；TextureFilename 是子节点、字符串归 Str。
    let mat = &file.nodes[0];
    assert_eq!(mat.kind, "Material");
    assert_eq!(mat.name.as_deref(), Some("Mat0"));
    let floats: Vec<&Vec<f32>> = mat
        .values
        .iter()
        .filter_map(|v| match v {
            XValue::FloatList(xs) => Some(xs),
            _ => None,
        })
        .collect();
    assert_eq!(floats.len(), 1, "Material 的数值应合成一个 FloatList");
    assert_eq!(floats[0].len(), 11);
    assert_eq!(floats[0][0], 0.5);
    assert_eq!(floats[0][4], 10.0);
    let tex = mat
        .child("TextureFilename")
        .expect("TextureFilename 子节点");
    assert_eq!(tex.values, vec![XValue::Str("tex0.bmp".into())]);

    // Frame 名后的 <GUID> 要跳过，FTM 仍是 FloatList(16)。
    let frame = &file.nodes[1];
    assert_eq!(frame.kind, "Frame");
    assert_eq!(frame.name.as_deref(), Some("F"));
    let ws = extract_frame_worlds(&file).expect("frames");
    assert_eq!(ws.len(), 1);
    assert_eq!(ws[0].name.as_deref(), Some("F"));
    assert_eq!(ws[0].translation(), [7.0, 8.0, 9.0]);

    // 未知节点：单个数值按 Int / Float 归；数组按内容归 IntList / FloatList。
    let sc = &file.nodes[2];
    assert_eq!(sc.kind, "Scalars");
    assert_eq!(sc.values, vec![XValue::Int(5)]);
    let sc2 = &file.nodes[3];
    assert_eq!(sc2.kind, "Scalars2");
    assert_eq!(sc2.values, vec![XValue::Float(2.5)]);

    // 模板声明里的 SkinWeights 不应变成实例节点。
    fn walk<'a>(n: &'a fmt_x::XNode, out: &mut Vec<&'a str>) {
        out.push(&n.kind);
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut kinds = Vec::new();
    for n in &file.nodes {
        walk(n, &mut kinds);
    }
    assert!(
        !kinds.contains(&"SkinWeights"),
        "模板声明不能成为节点：{kinds:?}"
    );
}

#[test]
fn text_mesh_arrays_grouping_and_material_reference_inline() {
    // 顶层命名 Material + MeshMaterialList 里的引用块 `{ M1 }` → 内联为 Material 子节点，
    // 让 `extract_static_mesh` 不改一行也能吃文本网格。
    let text = "\
xof 0303txt 0032
Material M1 {
  1.0;0.5;0.25;1.0;;
  20.0;
  1.0;1.0;1.0;;
  0.0;0.0;0.0;;
}
Frame ROOT {
  FrameTransformMatrix { 1,0,0,0, 0,1,0,0, 0,0,1,0, 100,0,0,1;; }
  Mesh quad {
    4;
    0;0;0;, 1;0;0;, 1;1;0;, 0;1;0;;
    1;
    4;0,1,2,3;;
    MeshNormals {
      1;
      0;0;1;;
      1;
      4;0,0,0,0;;
    }
    MeshTextureCoords {
      4;
      0.0;0.0;, 1.0;0.0;, 1.0;1.0;, 0.0;1.0;;
    }
    MeshMaterialList {
      1;
      1;
      0;
      { M1 }
    }
  }
}
";
    let file = parse_xof(text.as_bytes()).expect("synthetic txt 应能解析");
    let root = &file.nodes[1];
    assert_eq!(root.kind, "Frame");
    let mesh = root.child("Mesh").expect("Mesh 子节点");
    assert_eq!(mesh.name.as_deref(), Some("quad"));

    // 文本 Mesh 的数值归组要与二进制同形：每面保留顶点数 c + c 个索引。
    // 这里一个四边面 `1; 4; 0,1,2,3;` → [nFaces=1, c=4, 0,1,2,3]。
    assert_eq!(mesh.values.len(), 3, "mesh.values = {:?}", mesh.values);
    assert_eq!(mesh.values[0], XValue::IntList(vec![4]));
    match &mesh.values[1] {
        XValue::FloatList(xs) => assert_eq!(xs.len(), 12),
        other => panic!("values[1] 应为 FloatList，实际 {other:?}"),
    }
    assert_eq!(mesh.values[2], XValue::IntList(vec![1, 4, 0, 1, 2, 3]));

    let normals = mesh.child("MeshNormals").expect("MeshNormals");
    assert_eq!(normals.values.len(), 3);
    assert_eq!(normals.values[0], XValue::IntList(vec![1]));
    // 法线面表与面表同形：nFaces=1, c=4, 4 个法线索引。
    assert_eq!(normals.values[2], XValue::IntList(vec![1, 4, 0, 0, 0, 0]));
    let tc = mesh.child("MeshTextureCoords").expect("MeshTextureCoords");
    assert_eq!(tc.values[0], XValue::IntList(vec![4]));
    assert_eq!(
        tc.values[1],
        XValue::FloatList(vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0])
    );

    // MeshMaterialList：IntList + 引用块已内联成 Material 子节点（名字保留）。
    let ml = mesh.child("MeshMaterialList").expect("MeshMaterialList");
    assert_eq!(ml.values, vec![XValue::IntList(vec![1, 1, 0])]);
    let mats: Vec<&fmt_x::XNode> = ml.children_of("Material").collect();
    assert_eq!(
        mats.len(),
        1,
        "引用 {{ M1 }} 应内联成 Material 子节点（children={:?}）",
        ml.children
            .iter()
            .map(|c| (&c.kind, &c.name))
            .collect::<Vec<_>>()
    );
    assert_eq!(mats[0].name.as_deref(), Some("M1"));
    assert_eq!(
        mats[0].values,
        vec![XValue::FloatList(vec![
            1.0, 0.5, 0.25, 1.0, 20.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0
        ])]
    );

    // 提取：四边面 → 2 个三角（6 个角顶点），世界矩阵（ROOT 平移 100）烘进位置。
    let m = extract_static_mesh(&file).expect("text mesh 应能提取");
    assert_eq!(m.summary.mesh_count, 1);
    assert_eq!(m.summary.vertex_count, 4);
    assert_eq!(m.summary.face_count, 1);
    assert_eq!(m.summary.quad_count, 1);
    assert_eq!(m.summary.triangle_count, 2);
    assert_eq!(m.summary.material_count, 1);
    assert!(m.summary.textures.is_empty());
    assert_eq!(m.parts.len(), 1);
    let p = &m.parts[0];
    assert_eq!(p.mesh_name.as_deref(), Some("quad"));
    assert_eq!(p.material_index, 0);
    assert_eq!(p.material.diffuse, [1.0, 0.5, 0.25, 1.0]);
    assert_eq!(p.material.power, 20.0);
    assert_eq!(p.positions.len(), 6);
    assert_eq!(p.normals.len(), 6);
    assert_eq!(p.uvs.len(), 6);
    assert_eq!(p.indices, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(p.positions[0], [100.0, 0.0, 0.0]);
    for pos in &p.positions {
        assert!(
            approx(pos[0], 100.0, 1e-6) || approx(pos[0], 101.0, 1e-6),
            "{pos:?}"
        );
        assert!(pos[1] == 0.0 || pos[1] == 1.0);
        assert_eq!(pos[2], 0.0);
    }
    for n in &p.normals {
        assert_eq!(*n, [0.0, 0.0, 1.0]);
    }
    assert_eq!(p.uvs[0], [0.0, 0.0]);
    assert_eq!(p.uvs[1], [1.0, 0.0]);
}

#[test]
fn text_malformed_is_an_error_not_a_panic() {
    // 未闭合的对象 → 语法层直接报错。
    assert!(parse_xof(b"xof 0303txt 0032\nFrame F {\n").is_err());
    // 语法可建树，但 FrameTransformMatrix 不足 16 个浮点 → extract_frame_worlds 报错（不静默当 identity）。
    let short_ftm = parse_xof(b"xof 0303txt 0032\nFrame F { FrameTransformMatrix { 1,2,3 } }")
        .expect("语法层仍可建树");
    assert!(
        extract_frame_worlds(&short_ftm).is_err(),
        "FTM 不足 16 个浮点应报错"
    );
    // 截断的 Mesh 数据 → 文本归组 / 提取报错。
    let bad_mesh = b"xof 0303txt 0032\nFrame F { Mesh m { 4; 0;0;0; } }";
    assert!(parse_xof(bad_mesh).is_err(), "Mesh 数据不足在归组时即报错");
}

/// 混合面（三角 + 四边）逐面顶点数 c 的解析、扇形三角化、以及 **MeshNormals 按面/角对位**
/// （法线下标与顶点索引故意不同 → 只改 faces 不改 normals 会在本测试里立刻暴露）。
#[test]
fn text_mixed_face_counts_and_per_corner_normal_alignment() {
    let text = "\
xof 0303txt 0032
Frame F {
  Mesh mixed {
    5;
    0;0;0;, 1;0;0;, 0;1;0;, 1;1;0;, 2;0;0;;
    2;
    3;0,1,2;,
    4;1,3,2,0;;
    MeshNormals {
      3;
      0;0;1;, 0;1;0;, 1;0;0;;
      2;
      3;2,0,1;,
      4;1,2,0,2;;
    }
    MeshTextureCoords {
      5;
      0.1;0.2;, 0.3;0.4;, 0.5;0.6;, 0.7;0.8;, 0.9;0.1;;
    }
    MeshMaterialList {
      1;
      2;
      0,0;
      Material {
        1;1;1;1;;
        10;
        0;0;0;;
        0;0;0;;
      }
    }
  }
}
";
    let file = parse_xof(text.as_bytes()).expect("mixed 文本应能解析");
    // 面表保留每面顶点数：nFaces=2, [c=3,0,1,2], [c=4,1,3,2,0]。
    let mesh = file.nodes[0].child("Mesh").expect("Mesh");
    assert_eq!(
        mesh.values[2],
        XValue::IntList(vec![2, 3, 0, 1, 2, 4, 1, 3, 2, 0])
    );
    let normals = mesh.child("MeshNormals").expect("MeshNormals");
    assert_eq!(
        normals.values[2],
        XValue::IntList(vec![2, 3, 2, 0, 1, 4, 1, 2, 0, 2])
    );

    let m = extract_static_mesh(&file).expect("mixed mesh 应能提取");
    let s = &m.summary;
    assert_eq!((s.mesh_count, s.vertex_count, s.face_count), (1, 5, 2));
    assert_eq!(s.quad_count, 1, "只有第 2 面 c=4 计为四边面");
    assert_eq!(s.triangle_count, 3, "三角面 1 个 + 四边面扇形 2 个 = 3");
    assert_eq!(s.material_count, 1);
    let p = &m.parts[0];
    assert_eq!(p.indices, (0..9u32).collect::<Vec<_>>(), "3+6=9 个角点");
    // 顶点顺序：face0 三角 (0,1,2)；face1 四边 (1,3,2,0) → 扇形 (1,3,2) + (1,2,0)。
    let verts = [
        [0.0f32, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [2.0, 0.0, 0.0],
    ];
    let want_vi = [0usize, 1, 2, 1, 3, 2, 1, 2, 0];
    for (k, vi) in want_vi.iter().enumerate() {
        assert_eq!(p.positions[k], verts[*vi], "角点 {k} 应为顶点 {vi}");
    }
    // 法线逐角对位（normals 列表：n0=(0,0,1), n1=(0,1,0), n2=(1,0,0)）。
    // face0 角法线下标 [2,0,1]；face1 [1,2,0,2] → 扇形后 [1,2,0] + [1,0,2]。
    let nlist = [[0.0f32, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let want_ni = [2usize, 0, 1, 1, 2, 0, 1, 0, 2];
    for (k, ni) in want_ni.iter().enumerate() {
        assert_eq!(p.normals[k], nlist[*ni], "角点 {k} 的法线应为 n{ni}");
    }
    // UV 按顶点索引取（不是按法线下标）：uv[k] 对应顶点 want_vi[k]。
    let uvs = [
        [0.1f32, 0.2],
        [0.3, 0.4],
        [0.5, 0.6],
        [0.7, 0.8],
        [0.9, 0.1],
    ];
    for (k, vi) in want_vi.iter().enumerate() {
        assert_eq!(p.uvs[k], uvs[*vi], "角点 {k} 的 uv 应为顶点 {vi} 的 uv");
    }
}

/// 面表/法线面表的坏数据必须报错（不静默、不 panic）。
#[test]
fn text_face_count_errors_are_explicit() {
    let head = "xof 0303txt 0032\nFrame F {\n  Mesh m {\n    3;\n    0;0;0;, 1;0;0;, 0;1;0;;\n";
    let mat = "    MeshMaterialList { 1; 1; 0; Material { 1;1;1;1;; 1; 0;0;0;; 0;0;0;; } }\n";
    // c=2 < 3 → 文本归组阶段即报错。
    let c2 = format!("{head}    1;\n    2;0,1;;\n{mat}  }}\n}}\n");
    let e = parse_xof(c2.as_bytes()).expect_err("c=2 应报错");
    assert!(format!("{e}").contains("< 3"), "错误信息应指出 c<3：{e}");
    // 面索引不足（c=3 只给 2 个索引）→ 文本归组报错。
    let short = format!("{head}    1;\n    3;0,1;;\n{mat}  }}\n}}\n");
    assert!(parse_xof(short.as_bytes()).is_err(), "面索引不足应报错");
    // 末尾多余整数 → 文本归组报错。
    let extra = format!("{head}    1;\n    3;0,1,2,7;\n{mat}  }}\n}}\n");
    assert!(parse_xof(extra.as_bytes()).is_err(), "面表末尾多余应报错");
    // 语法可建树，但 MeshNormals 面表的 c 与 Mesh 面表不一致 → 提取报错。
    let mismatch = format!(
        "{head}    1;\n    3;0,1,2;;\n    MeshNormals {{ 1; 0;0;1;; 1; 4;0,0,0,0;; }}\n{mat}  }}\n}}\n"
    );
    let f = parse_xof(mismatch.as_bytes()).expect("语法层可建树");
    let e = extract_static_mesh(&f).expect_err("法线面表 c 不一致应报错");
    assert!(format!("{e}").contains("不一致"), "错误信息：{e}");
    // 法线索引越界（nNormals=1 却引用下标 2）→ 提取报错。
    let oob = format!(
        "{head}    1;\n    3;0,1,2;;\n    MeshNormals {{ 1; 0;0;1;; 1; 3;0,1,2;; }}\n{mat}  }}\n}}\n"
    );
    let f = parse_xof(oob.as_bytes()).expect("语法层可建树");
    let e = extract_static_mesh(&f).expect_err("法线索引越界应报错");
    assert!(format!("{e}").contains("越界"), "错误信息：{e}");
    // 反过来：Mesh 面索引越界（nVerts=3 却引用 3）→ 报错（且不会把 c 当索引）。
    let oob_mesh = format!("{head}    1;\n    3;0,1,3;;\n{mat}  }}\n}}\n");
    let f = parse_xof(oob_mesh.as_bytes()).expect("语法层可建树");
    let e = extract_static_mesh(&f).expect_err("顶点索引越界应报错");
    assert!(format!("{e}").contains("越界"), "错误信息：{e}");
}

#[test]
fn effect_loader_ignores_zero_placeholder_frame_matrix() {
    use fmt_x::{load_static_x, load_static_x_effect};
    let head = "xof 0303txt 0032\nFrame F {\n  FrameTransformMatrix {\n    0;0;0;0;, 0;0;0;0;, 0;0;0;0;, 0;0;0;1;;\n  }\n  Mesh m {\n    3;\n    0;0;0;, 1;0;0;, 0;1;0;;\n";
    let mat = "    MeshMaterialList { 1; 1; 0; Material { 1;1;1;1;; 1; 0;0;0;; 0;0;0;; } }\n";
    let text = format!("{head}    1;\n    3;0,1,2;;\n{mat}  }}\n}}\n");
    // 普通 load_static_x 照旧应用该矩阵：0×12+1 会把顶点压到原点（真实 effect .x 的占位行为）。
    let collapsed = load_static_x(text.as_bytes()).expect("普通加载可解析");
    assert!(
        collapsed.parts[0]
            .positions
            .iter()
            .all(|p| p.iter().all(|x| *x == 0.0)),
        "占位全零矩阵应把普通提取的顶点压到原点：{:?}",
        collapsed.parts[0].positions
    );
    // effect 加载器只把全零 3×3 块换单位阵：顶点保留真实几何。
    let fx = load_static_x_effect(text.as_bytes()).expect("effect 加载可解析");
    assert_eq!(fx.parts.len(), 1);
    let mut pts: Vec<[f32; 3]> = fx.parts[0].positions.clone();
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    assert_eq!(pts, vec![[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
    // 非零帧矩阵（例如真实 oe521A01_0.x 的旋转+平移）仍按普通规则应用：平移 (10,0,0)。
    let with_translation = "xof 0303txt 0032\nFrame F {\n  FrameTransformMatrix { 1;0;0;0;, 0;1;0;0;, 0;0;1;0;, 10;0;0;1;; }\n  Mesh m {\n    3;\n    0;0;0;, 1;0;0;, 0;1;0;;\n";
    let moved_text = format!("{with_translation}    1;\n    3;0,1,2;;\n{mat}  }}\n}}\n");
    let moved = load_static_x_effect(moved_text.as_bytes()).expect("非零帧矩阵照常应用");
    let moved_x: Vec<f32> = moved.parts[0].positions.iter().map(|p| p[0]).collect();
    assert!(
        moved_x.iter().all(|x| (x - 10.0).abs() < 1e-6 || (x - 11.0).abs() < 1e-6),
        "非零帧矩阵的平移仍应生效：{:?}",
        moved.parts[0].positions
    );
    assert!(moved_x.iter().any(|x| (x - 11.0).abs() < 1e-6), "局部 x=1 的顶点应平移到 11");
}
