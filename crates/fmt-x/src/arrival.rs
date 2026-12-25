//! docs/269（Round112）：STAGE `#82` 的到达区域网格（`hgXX_Y_Z.x`）→ 原版 code 4「到达点取胜」的四边形几何。
//!
//! 原版 `sub_450A30`（docs/268 §2.3）只取 Mesh 的**原始四边形**；面法线**不用**文件里
//! `MeshNormals` 的面法线，而是自己按 `normalize(e2 × e1)`（`e1 = P[d]−P[a]`，`e2 = P[b]−P[a]`）
//! 算。所以这里**不能**走 [`crate::extract_static_mesh`]（它扇形三角化 + 逐角展开，拿不到四边形
//! 索引表）；本模块只走 [`parse_xof`] 的 [`XNode`] 树。
//!
//! 边界（docs/268 §8 C4-1）：原版拿 `"Mesh_" + 带扩展名的 basename` 与文件里的
//! `Mesh Mesh_<stem>`（无扩展名）做 `lstrcmpA` —— 按静态 asm 可能永远不等（未定案）。
//! 本模块是「运行时其实能匹配」那一支的落地：**取树里第一个 `Mesh` 节点**（5 张真数据图各只有
//! 一个 Mesh），不按文件名比较。是否与原版最终一致仍需断点定案；默认开关关闭，不影响任何默认局。

use crate::xof::{parse_xof, XNode, XValue};
use crate::XError;

/// 到达区域网格（= 原版 `ctx+748..768` 四件套，docs/268 §2.1）。
#[derive(Debug, Clone, PartialEq)]
pub struct ArrivalMesh {
    /// 顶点表 `P[i]`（原版 `ctx+748`，12 B/点）。
    pub points: Vec<[f32; 3]>,
    /// 四边形索引表 `[a,b,c,d]`（原版 `ctx+756`，每面 8 B，按文件顺序）。
    pub quads: Vec<[u16; 4]>,
    /// 面法线（原版 `ctx+768`）：**自算** `normalize(e2 × e1)`，不是文件 `MeshNormals` 里的面法线。
    pub normals: Vec<[f32; 3]>,
}

/// 逐分量 `a − b`。
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `e2 × e1`（与 docs/268 §2.3 的 `sub_450A30` 同序：`N.x = e2.y*e1.z − e2.z*e1.y` …）。
fn cross_e2_e1(e2: [f32; 3], e1: [f32; 3]) -> [f32; 3] {
    [
        e2[1] * e1[2] - e2[2] * e1[1],
        e2[2] * e1[0] - e2[0] * e1[2],
        e2[0] * e1[1] - e2[1] * e1[0],
    ]
}

/// `v / |v|`。**零长度 / 非有限 → 各分量为 NaN**（`0.0/0.0`），与原版归一化在零向量上产生 NaN
/// 的语义一致：`dot > 0.0` 对 NaN 为假 → 该单位判「不在区域内」→ 整条 code 4 放弃（不崩）。
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

impl ArrivalMesh {
    /// 对每个四边形 k 返回 `dot(normalize(mid_k − pos), N[k])`（原版 code 4 几何谓词的原样值；
    /// `mid_k = (P[a] + P[c]) * 0.5`）。索引/法线缺失或零向量 → 该条为 NaN（`> 0.0` 为假）。
    ///
    /// 符号与不归一化的 `dot(mid_k − pos, N[k])` 相同（docs/268 §1.3：`sub_4A2A61` 的归一化
    /// 不改变符号）；归一化只为照抄原版 `fcomp` 对零向量/无序的「≤0 → 放弃」口径。
    pub fn edge_dots(&self, pos: [f32; 3]) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.quads.len());
        for (k, q) in self.quads.iter().enumerate() {
            let (Some(&pa), Some(&pc), Some(&n)) = (
                self.points.get(q[0] as usize),
                self.points.get(q[2] as usize),
                self.normals.get(k),
            ) else {
                out.push(f32::NAN);
                continue;
            };
            let mid = [
                (pa[0] + pc[0]) * 0.5,
                (pa[1] + pc[1]) * 0.5,
                (pa[2] + pc[2]) * 0.5,
            ];
            let d = normalize3(sub3(mid, pos));
            out.push(d[0] * n[0] + d[1] * n[1] + d[2] * n[2]);
        }
        out
    }

    /// 原版 code 4 的几何谓词（docs/268 §1.3）：**所有**四边形都满足
    /// `dot(normalize(mid_k − pos), N[k]) > 0` 才算在到达区域内。
    ///
    /// - 任一 `!(dot > 0.0)`（含 NaN / 零向量 / 索引越界）→ `false`；
    /// - `quads` 为空 → `true`（原版 `ctx+760 == 0` 不做几何检查：槽匹配 + 活着就胜）。
    pub fn contains(&self, pos: [f32; 3]) -> bool {
        self.edge_dots(pos).into_iter().all(|d| d > 0.0)
    }
}

/// 在 xof 节点树里深度优先找**第一个** `kind == "Mesh"` 的节点。
fn find_first_mesh(nodes: &[XNode]) -> Option<&XNode> {
    for n in nodes {
        if n.kind == "Mesh" {
            return Some(n);
        }
        if let Some(found) = find_first_mesh(&n.children) {
            return Some(found);
        }
    }
    None
}

/// 解析到达区域网格（docs/268 §2.3 / docs/269）。
///
/// 输入是 STAGE `#82` 指向的 `.x` 文件字节（DirectX 文本 `xof 0303txt`；二进制 `parse_xof`
/// 同样支持）。只认 `Mesh` 节点的**忠实结构**：
/// `[IntList[n], FloatList(3n), IntList[nFaces, c0, i…, c1, i…]]`（`fmt-x` 的文本/二进制
/// 解析器都产出这一形状）。
///
/// - 顶点 = `FloatList` 按 3 分（`n` 必须与 `IntList[0]` 一致）；
/// - 面 = **每面必须 `c == 4`**（`4;a,b,c,d`，按文件顺序保留 `[a,b,c,d]`）；非四边形 / 索引越界 /
///   面表尾多余 → `Err`（不静默丢面）；索引必须 < 顶点数且放得进 `u16`（原版存 `u16`）；
/// - 面法线 = 每个四边形 `normalize(e2 × e1)`，`e1 = P[d]−P[a]`，`e2 = P[b]−P[a]`（退化面 → NaN）。
pub fn parse_arrival_mesh(bytes: &[u8]) -> Result<ArrivalMesh, XError> {
    let file = parse_xof(bytes)?;
    let node = find_first_mesh(&file.nodes)
        .ok_or_else(|| XError::new("到达网格 .x 里找不到 Mesh 节点"))?;

    let mut it = node.values.iter();
    let n = match it.next() {
        Some(XValue::IntList(v)) if v.len() == 1 => v[0] as usize,
        _ => return Err(XError::new("到达网格 Mesh：缺顶点计数（首值应为 IntList[n]）")),
    };
    let verts = match it.next() {
        Some(XValue::FloatList(v)) => v,
        _ => return Err(XError::new("到达网格 Mesh：缺顶点表（次值应为 FloatList[3n]）")),
    };
    let faces = match it.next() {
        Some(XValue::IntList(v)) => v,
        _ => return Err(XError::new("到达网格 Mesh：缺面表（第三值应为 IntList[nFaces, c, i…]）")),
    };

    let need = n
        .checked_mul(3)
        .ok_or_else(|| XError::new("到达网格 Mesh：顶点计数溢出"))?;
    if verts.len() != need {
        return Err(XError::new(format!(
            "到达网格 Mesh：顶点数 {n} 应为 {need} 个 float，实际 {}",
            verts.len()
        )));
    }
    let points: Vec<[f32; 3]> = verts.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();

    let nf = *faces
        .first()
        .ok_or_else(|| XError::new("到达网格 Mesh：面表为空（缺面计数）"))?
        as usize;
    let mut k = 1usize;
    let mut quads: Vec<[u16; 4]> = Vec::with_capacity(nf);
    for f in 0..nf {
        let c = *faces
            .get(k)
            .ok_or_else(|| XError::new(format!("到达网格 Mesh：第 {f} 面缺顶点数")))?
            as usize;
        k += 1;
        if c != 4 {
            return Err(XError::new(format!(
                "到达网格 Mesh：第 {f} 面是 {c} 边形，只接受四边形 `4;a,b,c,d`"
            )));
        }
        if faces.len() < k + 4 {
            return Err(XError::new(format!(
                "到达网格 Mesh：第 {f} 面索引不足（需要 4 个，只剩 {}）",
                faces.len().saturating_sub(k)
            )));
        }
        let mut q = [0u16; 4];
        for (j, slot) in q.iter_mut().enumerate() {
            let idx = faces[k + j];
            if idx as usize >= n {
                return Err(XError::new(format!(
                    "到达网格 Mesh：第 {f} 面索引 {idx} 越界（顶点数 {n}）"
                )));
            }
            *slot = u16::try_from(idx).map_err(|_| {
                XError::new(format!("到达网格 Mesh：第 {f} 面索引 {idx} 超过 u16"))
            })?;
        }
        k += 4;
        quads.push(q);
    }
    if k != faces.len() {
        return Err(XError::new(format!(
            "到达网格 Mesh：面表末尾多出 {} 个整数",
            faces.len() - k
        )));
    }

    // 面法线自算（不读 MeshNormals 的面法线）：e1 = P[d]−P[a]，e2 = P[b]−P[a]，N = normalize(e2 × e1)。
    let normals: Vec<[f32; 3]> = quads
        .iter()
        .map(|q| {
            let pa = points[q[0] as usize];
            let pb = points[q[1] as usize];
            let pd = points[q[3] as usize];
            let e1 = sub3(pd, pa);
            let e2 = sub3(pb, pa);
            normalize3(cross_e2_e1(e2, e1))
        })
        .collect();

    Ok(ArrivalMesh {
        points,
        quads,
        normals,
    })
}
