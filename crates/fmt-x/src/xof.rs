//! DirectX `.x`（xof）解析：`xof 0303bin` 与 `xof 0303txt` 的静态网格子集。
//!
//! 二进制依据真实样本 `ou02A_0..3.x`（docs/180 §4.2；`_tmp/3d-assets/xof_probe.py` 只读探测）；
//! 文本依据 `hk01_1_1.x`（docs/179 §1，实现在私有模块 `xof_text`，两者产出同一个
//! [`XFile`] / [`XNode`] / [`XValue`] 树）：
//!
//! ```text
//! xof 0303bin 0032
//! Frame "ou02" {
//!   FrameTransformMatrix { 16 floats }           // 行主序 4x4（平移在 m12..m14）
//!   Mesh "ou02U" {
//!     GUID, INTEGER_LIST [nVertices], FLOAT_LIST positions(n*3),
//!     INTEGER_LIST [nFaces, c0, i0..i(c0-1), c1, i0..i(c1-1), ...]   // 每面：顶点数 c + c 个索引
//!     MeshNormals { INTEGER_LIST [nNormals], FLOAT_LIST normals, INTEGER_LIST [nFaces, c0, ni.., ...] }
//!     MeshTextureCoords { INTEGER_LIST [nUV], FLOAT_LIST uv(n*2) }
//!     MeshMaterialList { INTEGER_LIST [nMaterials, nFaceIndexes, faceMat...] Material { ... TextureFilename { "..." } } }
//!   }
//! }
//! ```
//!
//! 真实二进制样本 `ou02A_0.x` 的面表以 `[1710, 3, 250, 260, 281, 3, 260, 282, 281, …]` 开头：
//! 1710 个**三角面**，每面先给顶点数 `3` 再给 3 个索引（`MeshNormals` 的逐面角法线表同形）。
//! 文本 `hk01_1_1.x` 的 `Mesh` 写作 `4; 1,2,6,5;, 4; …`——同一个形状（`c=4` 四边面）。
//! 两种编码的 `Mesh`/`MeshNormals` 都按这个**带每面顶点数的忠实结构**进 `IntList`。
//!
//! 提取时：任意 `c≥3` 的面按扇形 `(0,k,k+1)`（k=1..c-1）三角化；逐角顶点（position/normal/uv）
//! 展开成 `Vec<XMeshPart>`（按材质拆分；每部分自带顺序索引）；法线优先取
//! `MeshNormals` 的逐面角法线索引（与面角点同序对位：第 f 面第 kk 角 ↔ 该面第 kk 个法线下标），
//! 缺失时用三角形几何法线；`FrameTransformMatrix`
//! 沿 Frame 层级累乘并烘进顶点（world = local · parent，行向量约定）。
//!
//! **明确不支持**（返回 `XError`，不静默）：带模板实例化数据的二进制文件（`0x001F` 模板定义）、
//! 蒙皮/动画节点的语义求值、其它数据 token。`ou02A_frame.x`（只有 Frame 树、无 Mesh）可合法
//! 解析为 0 个 Mesh。文本路径的边界见 `xof_text.rs` 模块注释（`template`/`header` 声明被跳过、
//! 引用块内联、GUID 不入 `values`）。

use crate::XError;

// dxfile.h token ids（DirectX 8）。
const TOK_NAME: u16 = 0x0001;
const TOK_STRING: u16 = 0x0002;
const TOK_INTEGER: u16 = 0x0003;
const TOK_GUID: u16 = 0x0005;
const TOK_INTEGER_LIST: u16 = 0x0006;
const TOK_FLOAT_LIST: u16 = 0x0007;
const TOK_OBRACE: u16 = 0x000A;
const TOK_CBRACE: u16 = 0x000B;
const TOK_DOT: u16 = 0x0012;
const TOK_COMMA: u16 = 0x0013;
const TOK_SEMICOLON: u16 = 0x0014;
const TOK_TEMPLATE: u16 = 0x001F;
const TOK_WORD: u16 = 0x0028;
const TOK_DWORD: u16 = 0x0029;
const TOK_FLOAT: u16 = 0x002A;
const TOK_DOUBLE: u16 = 0x002B;
const TOK_CHAR: u16 = 0x002C;
const TOK_UCHAR: u16 = 0x002D;
const TOK_SWORD: u16 = 0x002E;
const TOK_SDWORD: u16 = 0x002F;
const TOK_LPSTR: u16 = 0x0030;
const TOK_LPBYTE: u16 = 0x0033;

/// 一个数据值（仅保留首里程碑需要的；其它可跳过但不丢）。
#[derive(Debug, Clone, PartialEq)]
pub enum XValue {
    IntList(Vec<u32>),
    FloatList(Vec<f32>),
    Int(u32),
    Float(f32),
    Str(String),
    Guid([u8; 16]),
    Bytes(Vec<u8>),
}

/// xof 节点（`kind`=模板/对象类型如 `Frame`/`Mesh`；`name`=对象名；`values`=数据；`children`=嵌套对象）。
#[derive(Debug, Clone, PartialEq)]
pub struct XNode {
    pub kind: String,
    pub name: Option<String>,
    pub values: Vec<XValue>,
    pub children: Vec<XNode>,
}

impl XNode {
    fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            name: None,
            values: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn child(&self, kind: &str) -> Option<&XNode> {
        self.children.iter().find(|c| c.kind == kind)
    }

    pub fn children_of<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a XNode> + 'a {
        self.children.iter().filter(move |c| c.kind == kind)
    }

    pub(crate) fn int_lists(&self) -> Vec<&[u32]> {
        self.values
            .iter()
            .filter_map(|v| match v {
                XValue::IntList(xs) => Some(xs.as_slice()),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn float_lists(&self) -> Vec<&[f32]> {
        self.values
            .iter()
            .filter_map(|v| match v {
                XValue::FloatList(xs) => Some(xs.as_slice()),
                _ => None,
            })
            .collect()
    }

    fn first_str(&self) -> Option<&str> {
        self.values.iter().find_map(|v| match v {
            XValue::Str(s) => Some(s.trim_end_matches('\0')),
            _ => None,
        })
    }
}

/// 解析后的 `.x` 文件（节点树）。
#[derive(Debug, Clone, PartialEq)]
pub struct XFile {
    /// 原始头行，16 字节：`xof 0303bin 0032` 或 `xof 0303txt 0032`。
    pub header: Vec<u8>,
    pub nodes: Vec<XNode>,
}

// ---------------------------------------------------------------------------
// 二进制 token 解析
// ---------------------------------------------------------------------------

struct Reader<'a> {
    b: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, pos: 0 }
    }

    fn rem(&self) -> usize {
        self.b.len().saturating_sub(self.pos)
    }

    fn need(&self, n: usize, what: &str) -> Result<(), XError> {
        if self.rem() < n {
            Err(XError::new(format!(
                "xof 截断：{} 需要 {} 字节，剩余 {}（pos=0x{:X}）",
                what,
                n,
                self.rem(),
                self.pos
            )))
        } else {
            Ok(())
        }
    }

    fn u16(&mut self, what: &str) -> Result<u16, XError> {
        self.need(2, what)?;
        let v = u16::from_le_bytes([self.b[self.pos], self.b[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn u32(&mut self, what: &str) -> Result<u32, XError> {
        self.need(4, what)?;
        let o = self.pos;
        let v = u32::from_le_bytes([self.b[o], self.b[o + 1], self.b[o + 2], self.b[o + 3]]);
        self.pos += 4;
        Ok(v)
    }

    fn i32(&mut self, what: &str) -> Result<i32, XError> {
        Ok(self.u32(what)? as i32)
    }

    fn f32(&mut self, what: &str) -> Result<f32, XError> {
        Ok(f32::from_bits(self.u32(what)?))
    }

    fn f64(&mut self, what: &str) -> Result<f64, XError> {
        self.need(8, what)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.b[self.pos..self.pos + 8]);
        self.pos += 8;
        Ok(f64::from_le_bytes(a))
    }

    fn bytes(&mut self, n: usize, what: &str) -> Result<&'a [u8], XError> {
        self.need(n, what)?;
        let s = &self.b[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn latin1(bytes: &[u8]) -> String {
        bytes.iter().map(|&b| b as char).collect()
    }

    fn name(&mut self, what: &str) -> Result<String, XError> {
        let n = self.u32(what)? as usize;
        if n > 4096 {
            return Err(XError::new(format!(
                "xof {what} 长度异常：{n} 字节（pos=0x{:X}）",
                self.pos
            )));
        }
        let s = self.bytes(n, what)?;
        Ok(Self::latin1(s))
    }

    /// 读一个原始数据 token 的 payload 追加到 `node.values`。
    fn read_data(&mut self, tok: u16, node: &mut XNode) -> Result<(), XError> {
        let at = self.pos.saturating_sub(2);
        match tok {
            TOK_INTEGER_LIST => {
                let n = self.u32("INTEGER_LIST 计数")? as usize;
                self.need(n.saturating_mul(4), "INTEGER_LIST 数据")?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.u32("INTEGER_LIST 元素")?);
                }
                node.values.push(XValue::IntList(v));
            }
            TOK_FLOAT_LIST => {
                let n = self.u32("FLOAT_LIST 计数")? as usize;
                self.need(n.saturating_mul(4), "FLOAT_LIST 数据")?;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    v.push(self.f32("FLOAT_LIST 元素")?);
                }
                node.values.push(XValue::FloatList(v));
            }
            TOK_INTEGER | TOK_DWORD | TOK_WORD => {
                let v = self.u32("INTEGER")?;
                node.values.push(XValue::Int(v));
            }
            TOK_STRING => {
                let s = self.name("STRING")?;
                node.values.push(XValue::Str(s));
            }
            TOK_GUID => {
                let b = self.bytes(16, "GUID")?;
                let mut g = [0u8; 16];
                g.copy_from_slice(b);
                node.values.push(XValue::Guid(g));
            }
            TOK_FLOAT => {
                let v = self.f32("FLOAT")?;
                node.values.push(XValue::Float(v));
            }
            TOK_DOUBLE => {
                let v = self.f64("DOUBLE")?;
                node.values.push(XValue::Float(v as f32));
            }
            TOK_SDWORD => {
                let v = self.i32("SDWORD")?;
                node.values.push(XValue::Int(v as u32));
            }
            TOK_SWORD => {
                self.need(2, "SWORD")?;
                let v = i16::from_le_bytes([self.b[self.pos], self.b[self.pos + 1]]);
                self.pos += 2;
                node.values.push(XValue::Int(v as i32 as u32));
            }
            TOK_CHAR | TOK_UCHAR => {
                let v = self.bytes(1, "CHAR")?[0];
                node.values.push(XValue::Int(v as u32));
            }
            TOK_LPSTR | TOK_LPBYTE => {
                let n = self.u32("LPSTR 长度")? as usize;
                let b = self.bytes(n, "LPSTR 数据")?.to_vec();
                node.values.push(XValue::Bytes(b));
            }
            other => {
                return Err(XError::new(format!(
                    "xof 不支持的数据 token 0x{other:04X}（pos=0x{at:X}）"
                )));
            }
        }
        Ok(())
    }

    /// 跳过匿名 `{ ... }`（例如动画引用块）：按 token 读，depth 到 0 返回。
    /// 返回该匿名块**顶层第一个 NAME**（若有）：二进制 xof 的 `Animation` 引用 `Ref` 就是
    /// `{ <Frame 名> }`（docs/223）；别的匿名块（`{ Material }` 等）返回值由调用方忽略。
    fn skip_anonymous_block(&mut self, depth: usize) -> Result<Option<String>, XError> {
        if depth > 64 {
            return Err(XError::new("xof 花括号嵌套过深（>64）"));
        }
        let mut level = 1usize;
        let mut first_name: Option<String> = None;
        while level > 0 {
            let tok = self.u16("匿名块 token")?;
            match tok {
                TOK_OBRACE => level += 1,
                TOK_CBRACE => level -= 1,
                TOK_NAME => {
                    let nm = self.name("匿名块 NAME")?;
                    if level == 1 && first_name.is_none() {
                        first_name = Some(nm);
                    }
                }
                TOK_INTEGER_LIST | TOK_FLOAT_LIST => {
                    let n = self.u32("匿名块列表计数")? as usize;
                    self.need(n.saturating_mul(4), "匿名块列表数据")?;
                    self.pos += n * 4;
                }
                TOK_DOT | TOK_COMMA | TOK_SEMICOLON => {}
                other => {
                    let mut tmp = XNode::new("skip");
                    self.read_data(other, &mut tmp)?;
                }
            }
        }
        Ok(first_name)
    }

    /// 解析对象的 `{ ... }` 内容（OBRACE 已消费），到匹配的 CBRACE 返回。
    fn parse_contents(&mut self, node: &mut XNode, depth: usize) -> Result<(), XError> {
        if depth > 64 {
            return Err(XError::new("xof 对象嵌套过深（>64）"));
        }
        loop {
            let tok = self.u16("对象内容 token")?;
            match tok {
                TOK_CBRACE => return Ok(()),
                TOK_OBRACE => {
                    // 匿名块：不参与静态网格。唯 `Animation` 的 `{ Frame名 }` 引用块保留为
                    // `Ref` 子节点（motion 的 Animation→Frame 绑定；docs/223）。
                    let ref_name = self.skip_anonymous_block(depth + 1)?;
                    if node.kind == "Animation" {
                        if let Some(nm) = ref_name {
                            node.children.push(XNode {
                                kind: "Ref".into(),
                                name: Some(nm),
                                values: Vec::new(),
                                children: Vec::new(),
                            });
                        }
                    }
                }
                TOK_DOT | TOK_COMMA | TOK_SEMICOLON => {}
                TOK_NAME => {
                    // 嵌套对象：NAME <type> [NAME <name>] [GUID] OBRACE ... CBRACE
                    let kind = self.name("嵌套对象类型")?;
                    let mut child = XNode::new(kind);
                    let mut t = self.u16("嵌套对象 token")?;
                    if t == TOK_NAME {
                        child.name = Some(self.name("嵌套对象名")?);
                        t = self.u16("嵌套对象 token")?;
                    }
                    if t == TOK_GUID {
                        let _ = self.bytes(16, "嵌套对象 GUID")?;
                        t = self.u16("嵌套对象 token")?;
                    }
                    if t != TOK_OBRACE {
                        return Err(XError::new(format!(
                            "xof 嵌套对象 {} 后应为 '{{'，实际 token 0x{t:04X}（pos=0x{:X}）",
                            child.kind,
                            self.pos.saturating_sub(2)
                        )));
                    }
                    self.parse_contents(&mut child, depth + 1)?;
                    node.children.push(child);
                }
                TOK_TEMPLATE => {
                    return Err(XError::new(format!(
                        "xof 对象 {} 内含 TEMPLATE 定义（首里程碑未支持，pos=0x{:X}）",
                        node.kind,
                        self.pos.saturating_sub(2)
                    )));
                }
                other => self.read_data(other, node)?,
            }
        }
    }

    fn parse_top(&mut self) -> Result<XNode, XError> {
        let tok = self.u16("顶层 token")?;
        if tok == TOK_TEMPLATE {
            return Err(XError::new(
                "xof 含 TEMPLATE 定义（首里程碑只支持静态网格实例，未支持模板化文件）",
            ));
        }
        if tok != TOK_NAME {
            return Err(XError::new(format!(
                "xof 顶层应为 NAME，实际 token 0x{tok:04X}（pos=0x{:X}）",
                self.pos.saturating_sub(2)
            )));
        }
        let kind = self.name("顶层类型")?;
        let mut node = XNode::new(kind);
        let mut t = self.u16("顶层对象 token")?;
        if t == TOK_NAME {
            node.name = Some(self.name("顶层对象名")?);
            t = self.u16("顶层对象 token")?;
        }
        if t == TOK_GUID {
            let _ = self.bytes(16, "顶层 GUID")?;
            t = self.u16("顶层对象 token")?;
        }
        if t != TOK_OBRACE {
            return Err(XError::new(format!(
                "xof 顶层对象 {} 后应为 '{{'，实际 token 0x{t:04X}（pos=0x{:X}）",
                node.kind,
                self.pos.saturating_sub(2)
            )));
        }
        self.parse_contents(&mut node, 0)?;
        Ok(node)
    }
}

/// 解析 `.x`（`xof 0303txt` 或 `xof 0303bin`）为统一的节点树。
///
/// 文本路径先把 `template` / `header` 声明、注释与 GUID 剥掉，再把 `Material` 等
/// 引用块内联成顶层对象的副本（见 `xof_text.rs`）；二进制路径与首里程碑完全相同。
pub fn parse_xof(bytes: &[u8]) -> Result<XFile, XError> {
    // `xof 0303txt` 正好 11 字节（`xof 0303bin ` 12 字节带尾空格）。
    if bytes.len() >= 11 && bytes[..11].eq_ignore_ascii_case(b"xof 0303txt") {
        return crate::xof_text::parse_text(bytes);
    }
    if !bytes.starts_with(b"xof 0303bin ") {
        let head = &bytes[..bytes.len().min(16)];
        return Err(XError::new(format!(
            "不是 xof 0303txt/bin 文件：头 {:?}",
            String::from_utf8_lossy(head)
        )));
    }
    if bytes.len() < 16 {
        return Err(XError::new("xof 头不足 16 字节"));
    }
    let header = bytes[..16].to_vec();
    let mut r = Reader::new(bytes);
    r.pos = 16;
    let mut nodes = Vec::new();
    while r.pos < bytes.len() {
        // 尾部允许 0 填充（有些导出器会补 NUL）。
        if bytes[r.pos..].iter().all(|&b| b == 0) {
            break;
        }
        let n = r.parse_top()?;
        nodes.push(n);
    }
    Ok(XFile { header, nodes })
}

// ---------------------------------------------------------------------------
// 静态网格提取
// ---------------------------------------------------------------------------

/// 一个材质（DirectX `Material` 子集）。
#[derive(Debug, Clone, PartialEq)]
pub struct XMaterial {
    /// faceColor RGBA（Material float[0..4]）
    pub diffuse: [f32; 4],
    /// material power（float[4]）
    pub power: f32,
    /// specular RGB（float[5..8]）
    pub specular: [f32; 3],
    /// emissive RGB（float[8..11]）
    pub emissive: [f32; 3],
    /// `TextureFilename` 的文件名（无则 None）
    pub texture: Option<String>,
}

impl Default for XMaterial {
    fn default() -> Self {
        Self {
            diffuse: [1.0, 1.0, 1.0, 1.0],
            power: 0.0,
            specular: [0.0; 3],
            emissive: [0.0; 3],
            texture: None,
        }
    }
}

/// 按材质拆好的渲染就绪网格（逐角顶点，三角形索引顺序 0..n；可直接喂 `rt-gfx` 3D）。
#[derive(Debug, Clone, PartialEq)]
pub struct XMeshPart {
    /// 所属 `Mesh` 节点名（如 `Some("ou02U")`）
    pub mesh_name: Option<String>,
    /// 原 `MeshMaterialList` 里的材质下标
    pub material_index: usize,
    pub material: XMaterial,
    /// `material.texture` 的副本（方便直接按名字取 BMP）
    pub texture: Option<String>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// 解析摘要（日志/验收用；与真实文件对照）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct XMeshSummary {
    pub mesh_count: usize,
    /// 原始顶点数（Mesh 的 nVertices 之和，不是展开后的角顶点数）
    pub vertex_count: usize,
    /// 原始面数（如四边面计 1）
    pub face_count: usize,
    /// 其中四边面数
    pub quad_count: usize,
    /// 输出三角形数
    pub triangle_count: usize,
    pub material_count: usize,
    /// 纹理名（按首次出现顺序去重）
    pub textures: Vec<String>,
}

/// `.x` 静态网格提取结果。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct XStaticMesh {
    pub parts: Vec<XMeshPart>,
    pub summary: XMeshSummary,
}

/// motion（关键帧动画）用静态网格提取结果（docs/223）：几何是 **Frame 局部空间**（所有
/// `FrameTransformMatrix` 被重置为单位阵，由调用方用 `*_motion_0.x` 的关键帧矩阵重建每帧变换）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct XAnimatedMesh {
    pub mesh: XStaticMesh,
    /// 与 `mesh.parts` 一一对应：该 part 所属 `Frame` 的节点名（如 `oe521U_00_1`），用于绑定
    /// `AnimationSet` 里同 `Ref` 名的 `Animation`。
    pub part_frames: Vec<String>,
}

/// 行主序 4×4 仿射矩阵（`out = v_row * M`；平移在 m[12..15]）。
#[derive(Clone, Copy)]
pub(crate) struct Mat(pub(crate) [f32; 16]);

impl Mat {
    pub(crate) const IDENTITY: Mat = Mat([
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]);

    pub(crate) fn mul(&self, rhs: &Mat) -> Mat {
        let mut o = [0.0f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                let mut s = 0.0f32;
                for k in 0..4 {
                    s += self.0[r * 4 + k] * rhs.0[k * 4 + c];
                }
                o[r * 4 + c] = s;
            }
        }
        Mat(o)
    }

    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        [
            p[0] * m[0] + p[1] * m[4] + p[2] * m[8] + m[12],
            p[0] * m[1] + p[1] * m[5] + p[2] * m[9] + m[13],
            p[0] * m[2] + p[1] * m[6] + p[2] * m[10] + m[14],
        ]
    }

    /// 法线方向：`n' = n * (A^{-1})^T = n * cofactor(A) / det`（不除 det，后面归一化）。
    fn normal_dir(&self, n: [f32; 3]) -> [f32; 3] {
        let m = &self.0;
        let a = [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]];
        // cofactor 矩阵 C[i][j] = (-1)^(i+j) * minor(i,j)
        let cof = |i: usize, j: usize| -> f32 {
            let (r0, r1) = match i {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            let (c0, c1) = match j {
                0 => (1, 2),
                1 => (0, 2),
                _ => (0, 1),
            };
            let minor = a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0];
            if (i + j) % 2 == 0 {
                minor
            } else {
                -minor
            }
        };
        let c = [
            [cof(0, 0), cof(0, 1), cof(0, 2)],
            [cof(1, 0), cof(1, 1), cof(1, 2)],
            [cof(2, 0), cof(2, 1), cof(2, 2)],
        ];
        [
            n[0] * c[0][0] + n[1] * c[1][0] + n[2] * c[2][0],
            n[0] * c[0][1] + n[1] * c[1][1] + n[2] * c[2][1],
            n[0] * c[0][2] + n[1] * c[1][2] + n[2] * c[2][2],
        ]
    }
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if len2 > 1e-20 {
        let inv = 1.0 / len2.sqrt();
        [v[0] * inv, v[1] * inv, v[2] * inv]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn face_geometric_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    normalize([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ])
}

/// 解析带“每面顶点数”的面表：`data = [nFaces, c0, i0..i(c0-1), c1, i0..i(c1-1), …]`。
///
/// `Mesh` 的顶点面表与 `MeshNormals` 的逐面角法线表都是这个形状（DirectX xof 二进制/文本
/// 一致；真实 `ou02A_0.x` 以 `[1710, 3, 250, 260, 281, 3, 260, 282, 281, …]` 开头 = 1710 个
/// 三角面，每面“顶点数 3 + 3 个索引”；文本 hk 的 `4; 1,2,6,5;` 是同构的 `c=4` 四边面）。
///
/// 返回 `(nFaces, faces)`，其中 `faces[f] = (start, c)`：第 f 面的 c 个角索引是
/// `data[start..start + c]`。所有索引必须 `< n_referenced`（顶点数或法线数）；
/// `c < 3`、缺计数、截断、读完 nFaces 面后末尾还有多余整数 → `XError`（不静默）。
fn parse_face_counts(
    data: &[u32],
    n_referenced: usize,
    what: &str,
) -> Result<(usize, Vec<(usize, usize)>), XError> {
    let n_faces = *data
        .first()
        .ok_or_else(|| XError::new(format!("{what} 的面计数列表为空")))? as usize;
    let mut faces: Vec<(usize, usize)> = Vec::with_capacity(n_faces);
    let mut p = 1usize;
    for f in 0..n_faces {
        let c = *data.get(p).ok_or_else(|| {
            XError::new(format!(
                "{what} 第 {f} 面缺顶点数（面表共 {} 个整数，已读到 {p}）",
                data.len()
            ))
        })? as usize;
        p += 1;
        if c < 3 {
            return Err(XError::new(format!(
                "{what} 第 {f} 面的顶点数 {c} < 3（损坏）"
            )));
        }
        if data.len() - p < c {
            return Err(XError::new(format!(
                "{what} 第 {f} 面需要 {c} 个索引，但面表只剩 {} 个整数",
                data.len() - p
            )));
        }
        for &i in &data[p..p + c] {
            if i as usize >= n_referenced {
                return Err(XError::new(format!(
                    "{what} 第 {f} 面的索引 {i} 越界（可用 {n_referenced} 个）"
                )));
            }
        }
        faces.push((p, c));
        p += c;
    }
    if p != data.len() {
        return Err(XError::new(format!(
            "{what} 面表读完 {n_faces} 个面后还剩 {} 个整数（末尾多余/损坏）",
            data.len() - p
        )));
    }
    Ok((n_faces, faces))
}

struct Extractor {
    parts: Vec<XMeshPart>,
    summary: XMeshSummary,
    /// 是否记录每个 part 的所属 Frame 名（仅 animated 提取启用）。
    track_frames: bool,
    /// 当前正在遍历的 Frame 名（最近一层 `Frame`）。
    current_frame: String,
    part_frames: Vec<String>,
}

impl Extractor {
    fn add_texture(&mut self, name: &str) {
        if !self.summary.textures.iter().any(|t| t == name) {
            self.summary.textures.push(name.to_owned());
        }
    }

    fn walk(&mut self, node: &XNode, parent: Mat, depth: usize) -> Result<(), XError> {
        if depth > 64 {
            return Err(XError::new("xof Frame 层级过深（>64）"));
        }
        match node.kind.as_str() {
            "Frame" => {
                let mut world = parent;
                if let Some(ftm) = node.child("FrameTransformMatrix") {
                    if let Some(xs) = ftm.float_lists().first() {
                        if xs.len() >= 16 {
                            let mut m = [0.0f32; 16];
                            m.copy_from_slice(&xs[..16]);
                            // X 文件矩阵行主序；先应用子 Frame 的局部矩阵，再应用父世界矩阵。
                            world = Mat(m).mul(&parent);
                        }
                    }
                }
                let prev_frame = self.current_frame.clone();
                if let Some(name) = &node.name {
                    self.current_frame = name.clone();
                }
                let mut res = Ok(());
                for c in &node.children {
                    if c.kind == "Frame" || c.kind == "Mesh" {
                        res = self.walk(c, world, depth + 1);
                        if res.is_err() {
                            break;
                        }
                    }
                }
                self.current_frame = prev_frame;
                res
            }
            "Mesh" => self.extract_mesh(node, parent),
            _ => Ok(()),
        }
    }

    fn extract_mesh(&mut self, node: &XNode, world: Mat) -> Result<(), XError> {
        let il = node.int_lists();
        let fl = node.float_lists();
        let mesh_name = node.name.clone();
        if il.is_empty() || fl.is_empty() {
            return Err(XError::new(format!(
                "Mesh {:?} 缺 INTEGER_LIST/FLOAT_LIST（非静态网格格式？）",
                mesh_name
            )));
        }
        if il.len() < 2 {
            return Err(XError::new(format!(
                "Mesh {:?} 缺面索引 INTEGER_LIST（只有 {} 个整数列表）",
                mesh_name,
                il.len()
            )));
        }
        let n_vertices = *il[0]
            .first()
            .ok_or_else(|| XError::new(format!("Mesh {:?} 的顶点计数列表为空", mesh_name)))?
            as usize;
        let pos_raw = fl[0];
        if pos_raw.len() != n_vertices * 3 {
            return Err(XError::new(format!(
                "Mesh {:?} 顶点数不符：nVertices={n_vertices} 但 FLOAT_LIST 长 {}（应为 {}）",
                mesh_name,
                pos_raw.len(),
                n_vertices * 3
            )));
        }
        let positions: Vec<[f32; 3]> = pos_raw
            .chunks_exact(3)
            .map(|c| world.point([c[0], c[1], c[2]]))
            .collect();

        let fdata = il[1];
        // 真实 xof 面表：`IntList[nFaces, c0, i0..i(c0-1), c1, …]`——每面先给顶点数 c，再给 c 个索引。
        // ou02A_0.x 首面 `[3, 250, 260, 281]`（三角面）；文本 hk 的 `4;1,2,6,5;`（四边面）。
        // `faces[f] = (第一个索引在 fdata 里的下标, c)`。
        let (n_faces, faces) =
            parse_face_counts(fdata, n_vertices, &format!("Mesh {mesh_name:?}"))?;
        if n_faces == 0 {
            // 合法空网格（正常不会出现在 ou02A_0..3，但容忍）。
            self.summary.mesh_count += 1;
            self.summary.vertex_count += n_vertices;
            return Ok(());
        }

        // MeshNormals：normals 列表 + 逐面角法线索引（与主面表同形，同样带每面顶点数）。
        let mut normals: Vec<[f32; 3]> = Vec::new();
        let mut normal_idx: Vec<u32> = Vec::new(); // 与面角点一一对应、同序展平的法线下标表
        let mut has_face_normals = false;
        if let Some(nn) = node.child("MeshNormals") {
            let nil = nn.int_lists();
            let nfl = nn.float_lists();
            if let Some(nf) = nfl.first() {
                if nf.len() % 3 != 0 {
                    return Err(XError::new(format!(
                        "Mesh {:?} MeshNormals 长度 {} 不是 3 的倍数",
                        mesh_name,
                        nf.len()
                    )));
                }
                normals = nf
                    .chunks_exact(3)
                    .map(|c| normalize([c[0], c[1], c[2]]))
                    .collect();
            }
            if nil.len() >= 2 {
                let (nf_normals, nfaces) = parse_face_counts(
                    nil[1],
                    normals.len(),
                    &format!("Mesh {mesh_name:?} MeshNormals"),
                )?;
                if nf_normals != n_faces {
                    return Err(XError::new(format!(
                        "Mesh {:?} MeshNormals 面数 {nf_normals} != Mesh 面数 {n_faces}",
                        mesh_name
                    )));
                }
                if nfaces.len() != faces.len() || nfaces.iter().zip(&faces).any(|(a, b)| a.1 != b.1)
                {
                    return Err(XError::new(format!(
                        "Mesh {:?} MeshNormals 的逐面顶点数与 Mesh 面表不一致",
                        mesh_name
                    )));
                }
                // 法线面表与面表同构，按同一面/角顺序展平：face f 的角点 kk ↔ normal_idx[flat + kk]。
                for &(start, c) in &nfaces {
                    normal_idx.extend_from_slice(&nil[1][start..start + c]);
                }
                has_face_normals = !normals.is_empty()
                    && normal_idx.len() == faces.iter().map(|f| f.1).sum::<usize>();
            }
        }

        // MeshTextureCoords：逐顶点 uv（按顶点索引取）。
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        if let Some(tc) = node.child("MeshTextureCoords") {
            if let Some(tfl) = tc.float_lists().first() {
                if tfl.len() % 2 != 0 {
                    return Err(XError::new(format!(
                        "Mesh {:?} MeshTextureCoords 长度 {} 不是 2 的倍数",
                        mesh_name,
                        tfl.len()
                    )));
                }
                uvs = tfl.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
            }
        }

        // MeshMaterialList：nMaterials, nFaceIndexes, faceMat...；Material 子节点。
        let mut materials: Vec<XMaterial> = Vec::new();
        let mut face_mats: Vec<u32> = Vec::new();
        if let Some(ml) = node.child("MeshMaterialList") {
            if let Some(list) = ml.int_lists().first() {
                if list.len() >= 2 {
                    let n_mats = list[0] as usize;
                    let n_face_indexes = list[1] as usize;
                    if n_face_indexes != n_faces {
                        return Err(XError::new(format!(
                            "Mesh {:?} MeshMaterialList 面数 {} != {n_faces}",
                            mesh_name, n_face_indexes
                        )));
                    }
                    if list.len() < 2 + n_face_indexes {
                        return Err(XError::new(format!(
                            "Mesh {:?} MeshMaterialList 数据截断：{} < {}",
                            mesh_name,
                            list.len(),
                            2 + n_face_indexes
                        )));
                    }
                    face_mats = list[2..2 + n_face_indexes].to_vec();
                    let mats: Vec<&XNode> = ml.children_of("Material").collect();
                    if mats.len() < n_mats {
                        return Err(XError::new(format!(
                            "Mesh {:?} MeshMaterialList 声称 {n_mats} 个材质，实际只有 {} 个 Material 节点",
                            mesh_name,
                            mats.len()
                        )));
                    }
                    for (mi, m) in mats.iter().take(n_mats).enumerate() {
                        let f = m
                            .float_lists()
                            .into_iter()
                            .find(|f| f.len() >= 11)
                            .ok_or_else(|| {
                                XError::new(format!(
                                    "Mesh {:?} Material[{mi}] 缺 11 个 float（diffuse4/power/spec3/emissive3）",
                                    mesh_name
                                ))
                            })?;
                        let texture = m
                            .child("TextureFilename")
                            .and_then(|t| t.first_str())
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned);
                        if let Some(t) = &texture {
                            self.add_texture(t);
                        }
                        materials.push(XMaterial {
                            diffuse: [f[0], f[1], f[2], f[3]],
                            power: f[4],
                            specular: [f[5], f[6], f[7]],
                            emissive: [f[8], f[9], f[10]],
                            texture,
                        });
                    }
                    for &mi in &face_mats {
                        if mi as usize >= n_mats {
                            return Err(XError::new(format!(
                                "Mesh {:?} 面的材质下标 {mi} 越界（nMaterials={n_mats}）",
                                mesh_name
                            )));
                        }
                    }
                }
            }
        }
        if materials.is_empty() {
            materials.push(XMaterial::default());
        }
        if face_mats.is_empty() {
            face_mats = vec![0; n_faces];
        }
        let n_mats = materials.len();

        // 按材质拆 part（保留首次出现的材质顺序）。
        let mut order: Vec<usize> = Vec::new();
        let mut part_of_mat: Vec<Option<usize>> = vec![None; n_mats];
        for &mi in &face_mats {
            let mi = mi as usize;
            if part_of_mat[mi].is_none() {
                part_of_mat[mi] = Some(order.len());
                order.push(mi);
            }
        }
        let mut parts: Vec<XMeshPart> = order
            .iter()
            .map(|&mi| XMeshPart {
                mesh_name: mesh_name.clone(),
                material_index: mi,
                material: materials[mi].clone(),
                texture: materials[mi].texture.clone(),
                positions: Vec::new(),
                normals: Vec::new(),
                uvs: Vec::new(),
                indices: Vec::new(),
            })
            .collect();

        let mut triangles = 0usize;
        let mut quads = 0usize;
        let mut flat = 0usize; // 当前面第 0 个角点在展平角点表里的下标（已累计的角点数）
        for (f, &(start, c)) in faces.iter().enumerate() {
            let mi = face_mats[f] as usize;
            let part = &mut parts[part_of_mat[mi].expect("order built from face_mats")];
            let corner = |k: usize| -> u32 { fdata[start + k] };
            if c == 4 {
                quads += 1;
            }
            // 扇形三角化：(0,k,k+1)，k=1..c-1（三角面 c=3 → 1 个三角；四边面 c=4 → 2 个）。
            for k in 1..c - 1 {
                for &kk in &[0usize, k, k + 1] {
                    let vi = corner(kk) as usize;
                    let p = positions[vi];
                    let n = if has_face_normals {
                        let ni = normal_idx[flat + kk] as usize;
                        let nw = world.normal_dir(normals[ni]);
                        normalize(nw)
                    } else {
                        let p0 = positions[corner(0) as usize];
                        let p1 = positions[corner(k) as usize];
                        let p2 = positions[corner(k + 1) as usize];
                        face_geometric_normal(p0, p1, p2)
                    };
                    let uv = uvs.get(vi).copied().unwrap_or([0.0, 0.0]);
                    let out_idx = part.positions.len() as u32;
                    part.positions.push(p);
                    part.normals.push(n);
                    part.uvs.push(uv);
                    part.indices.push(out_idx);
                }
                triangles += 1;
            }
            flat += c;
        }
        if self.track_frames {
            for _ in 0..parts.len() {
                self.part_frames.push(self.current_frame.clone());
            }
        }
        self.parts.extend(parts);
        self.summary.mesh_count += 1;
        self.summary.vertex_count += n_vertices;
        self.summary.face_count += n_faces;
        self.summary.quad_count += quads;
        self.summary.triangle_count += triangles;
        self.summary.material_count += n_mats;
        Ok(())
    }
}

/// 从已解析的 `.x` 节点树提取静态网格（按材质拆好的三角网格）。
pub fn extract_static_mesh(file: &XFile) -> Result<XStaticMesh, XError> {
    let mut ex = Extractor {
        parts: Vec::new(),
        summary: XMeshSummary::default(),
        track_frames: false,
        current_frame: String::new(),
        part_frames: Vec::new(),
    };
    for n in &file.nodes {
        if n.kind == "Frame" || n.kind == "Mesh" {
            ex.walk(n, Mat::IDENTITY, 0)?;
        }
    }
    Ok(XStaticMesh {
        parts: ex.parts,
        summary: ex.summary,
    })
}

/// 从已解析的 `.x` 节点树提取**未烘焙 Frame 矩阵**的局部网格，并记录每个 part 的所属 Frame 名
/// （motion 绑定用；见 [`load_static_x_animated`]）。
pub fn extract_animated_mesh(file: &XFile) -> Result<XAnimatedMesh, XError> {
    let mut ex = Extractor {
        parts: Vec::new(),
        summary: XMeshSummary::default(),
        track_frames: true,
        current_frame: String::new(),
        part_frames: Vec::new(),
    };
    for n in &file.nodes {
        if n.kind == "Frame" || n.kind == "Mesh" {
            ex.walk(n, Mat::IDENTITY, 0)?;
        }
    }
    debug_assert_eq!(ex.part_frames.len(), ex.parts.len());
    Ok(XAnimatedMesh {
        mesh: XStaticMesh {
            parts: ex.parts,
            summary: ex.summary,
        },
        part_frames: ex.part_frames,
    })
}

/// 一步：解析 + 提取静态网格。
pub fn load_static_x(bytes: &[u8]) -> Result<XStaticMesh, XError> {
    let file = parse_xof(bytes)?;
    extract_static_mesh(&file)
}

/// 读取 CEffect 资源用的静态 `.x` 网格（`oe130A01_0.x` / `oe521A01_0.x` 等）。
///
/// 实测真实特效 `oe130A01_0.x` / `oe130A02_0.x` / `oe130B01_0.x` / `oe050A01_0.x` 的
/// `Frame` 里 `FrameTransformMatrix` 是「3×3 块全零」的**占位矩阵**（运行时矩阵由
/// `*_motion_0.x` 的 AnimationKey 重建）。若照普通 [`load_static_x`] 应用该矩阵，
/// 所有顶点都会被压到原点、网格消失。本函数在提取前把这种全零 3×3 块的帧矩阵
/// 替换为单位阵；其它帧矩阵（如 `oe521A01_0.x` 的非零旋转+平移）原样保留。
/// 仅用于 effect 资源，`load_static_x` 对普通模型的行为不变。
pub fn load_static_x_effect(bytes: &[u8]) -> Result<XStaticMesh, XError> {
    let mut file = parse_xof(bytes)?;
    for n in &mut file.nodes {
        neutralize_placeholder_frame_matrices(n);
    }
    extract_static_mesh(&file)
}

fn neutralize_placeholder_frame_matrices(node: &mut XNode) {
    if node.kind == "FrameTransformMatrix" {
        if let Some(XValue::FloatList(v)) = node.values.first_mut() {
            if v.len() >= 12 && v[..12].iter().all(|x| x.abs() <= 1e-12) {
                // 只有 3×3 旋转/缩放块全零才视为占位；第 4 行平移照旧（实测也是 0,0,0）。
                let identity = [
                    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0,
                    1.0,
                ];
                v.clear();
                v.extend_from_slice(&identity);
            }
        }
    }
    for c in &mut node.children {
        neutralize_placeholder_frame_matrices(c);
    }
}

/// 读取 CEffect 的 `.x` 网格为 **Frame 局部几何 + part→Frame 名**（motion 播放用，docs/223）。
///
/// 与 [`load_static_x_effect`] 的区别：所有 `FrameTransformMatrix`（含真实旋转/平移，如
/// `oe521A01_0.x` 的 t=0 姿势，以及 `oe130A01/02_0.x` 的零占位）都重置为单位阵。实测
/// `*_motion_0.x` 的关键帧是 Frame 的**绝对局部变换**（t=0 值与静态矩阵完全一致），因此
/// 网格必须以局部坐标提取、逐 part 乘关键帧矩阵；不能叠在已烘焙矩阵之后。绑不上的 part
/// 由调用方检查 `part_frames` 后回退 [`load_static_x_effect`]。
pub fn load_static_x_animated(bytes: &[u8]) -> Result<XAnimatedMesh, XError> {
    let mut file = parse_xof(bytes)?;
    reset_all_frame_matrices(&mut file.nodes);
    extract_animated_mesh(&file)
}

/// 用 `.mox [Mesh] #Frame` 指向的**骨架** `.x`（`*_frame.x`）摆放 mesh `.x` 的局部几何（docs/228）。
///
/// 原版 Iks3DGrp mox 加载（`sub_1000FFF0`）先加载 `[Mesh] #Frame` 建 Frame 层级，再把每个 mesh `.x`
/// 挂到同名 `Frame` 上。真实舰船 `ouXXA_0.x` 的子网格 Frame 往往只是单位阵：如 `ou05_laser_1/2`
/// 本身平移为 0，真实位置在 `ou05A_frame.x` 的 `ou05_Turret_05/06` 父 Frame 下；
/// `ou17_cannon_1/2`、`ou22_cannon_1/2`、`ou34_*` 等同理（还有旋转）。只读 mesh `.x` 会把炮塔/
/// 激光器画在舰体原点，本函数按骨架世界矩阵把它们放回真实位置：
///
/// 1. [`extract_frame_worlds`](crate::extract_frame_worlds) 取骨架里每个 `Frame` 的世界矩阵；
/// 2. 把 mesh `.x` 的 `FrameTransformMatrix` 全部重置为单位阵后取局部几何 + 每 part 的所属 Frame 名
///    （同 [`load_static_x_animated`]）；
/// 3. 每个 part 乘所属 Frame 的骨架世界矩阵（顶点 `p' = p·M`；法线按逆转置方向归一化）。
///
/// 任一 part 的 Frame 为匿名或在骨架里找不到 → `XError`（由调用方回退 [`load_static_x`]，不静默
/// 画错位置）。骨架文件解析失败同样返回 `XError`。Frame 名按去首尾空白后的原名精确匹配，精确
/// 找不到时再按 ASCII 大小写不敏感匹配一次。
pub fn load_static_x_with_skeleton(
    mesh_bytes: &[u8],
    skeleton_bytes: &[u8],
) -> Result<XStaticMesh, XError> {
    let skeleton = parse_xof(skeleton_bytes)?;
    let worlds = crate::frames::extract_frame_worlds(&skeleton)?;
    let mut by_name: std::collections::HashMap<String, Mat> = std::collections::HashMap::new();
    for w in worlds {
        let Some(name) = w.name else { continue };
        let key = name.trim().to_owned();
        if !key.is_empty() {
            by_name.entry(key).or_insert(Mat(w.matrix));
        }
    }
    let mut mesh_file = parse_xof(mesh_bytes)?;
    reset_all_frame_matrices(&mut mesh_file.nodes);
    let animated = extract_animated_mesh(&mesh_file)?;
    let mut mesh = animated.mesh;
    for (i, part) in mesh.parts.iter_mut().enumerate() {
        let frame = animated
            .part_frames
            .get(i)
            .map(|s| s.trim())
            .unwrap_or("");
        if frame.is_empty() {
            return Err(XError::new(format!(
                "mesh part[{i}] 不属于任何有名字的 Frame，无法用骨架摆放"
            )));
        }
        let world = by_name.get(frame).copied().or_else(|| {
            by_name
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(frame))
                .map(|(_, m)| *m)
        });
        let Some(world) = world else {
            return Err(XError::new(format!(
                "mesh part[{i}] 的 Frame {frame:?} 不在骨架里（无法用骨架摆放）"
            )));
        };
        for p in &mut part.positions {
            *p = world.point(*p);
        }
        for n in &mut part.normals {
            *n = normalize(world.normal_dir(*n));
        }
    }
    Ok(mesh)
}

/// 把树里所有 `FrameTransformMatrix` 的 16 个 float 重置为单位阵（motion 播放的局部空间）。
fn reset_all_frame_matrices(nodes: &mut [XNode]) {
    fn walk(node: &mut XNode) {
        if node.kind == "FrameTransformMatrix" {
            let identity = [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ];
            for v in &mut node.values {
                if let XValue::FloatList(xs) = v {
                    if xs.len() >= 16 {
                        xs[..16].copy_from_slice(&identity);
                    }
                }
            }
        }
        for c in &mut node.children {
            walk(c);
        }
    }
    for n in nodes {
        walk(n);
    }
}
