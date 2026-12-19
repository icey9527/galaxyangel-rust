//! Frame 世界矩阵提取：沿 `Frame` 层级把 `FrameTransformMatrix` 累乘，给出每个
//! `Frame`（场景锚点：单位出生帧、灯光帧、小行星帧…）的世界矩阵。
//!
//! 约定与 [`crate::extract_static_mesh`] 的 `Extractor::walk` 完全一致：
//! 矩阵行主序、行向量（`out = v_row · M`，平移在 `m[12..15]`），
//! **世界 = local · parent**；没有 `FrameTransformMatrix` 的 `Frame` 是 identity；
//! `Frame` 之外的节点（`Mesh`/`Material`…）忽略；多个顶层 `Frame` 全部按文档顺序返回。

use crate::xof::Mat;
use crate::{XError, XFile, XNode, XValue};

/// 一个 `Frame` 的世界矩阵（深度优先顺序）。
#[derive(Debug, Clone, PartialEq)]
pub struct XFrameWorld {
    /// `Frame` 名（如 `"GA001"`、`"Light1"`、`"Frame_SCENE_ROOT"`；匿名 Frame 为 `None`）。
    pub name: Option<String>,
    /// 行主序 16 个 f32；`matrix[12..15]` 是平移（`matrix[12..14]` = x,y,z，`[15]` = 1）。
    pub matrix: [f32; 16],
}

impl XFrameWorld {
    /// 世界矩阵的平移分量 `(m[12], m[13], m[14])`。
    pub fn translation(&self) -> [f32; 3] {
        [self.matrix[12], self.matrix[13], self.matrix[14]]
    }
}

/// 取一个 `Frame` 自己的局部矩阵：无 `FrameTransformMatrix` → identity；
/// 有但拿不出 16 个浮点 → 报错（不静默当 identity）。
fn local_matrix(frame: &XNode) -> Result<Mat, XError> {
    let Some(ftm) = frame.child("FrameTransformMatrix") else {
        return Ok(Mat::IDENTITY);
    };
    let mut found: Option<[f32; 16]> = None;
    for v in &ftm.values {
        if let XValue::FloatList(xs) = v {
            if xs.len() >= 16 {
                let mut m = [0.0f32; 16];
                m.copy_from_slice(&xs[..16]);
                found = Some(m);
                break;
            }
        }
    }
    match found {
        Some(m) => Ok(Mat(m)),
        None => Err(XError::new(format!(
            "Frame {:?} 的 FrameTransformMatrix 不是 16 个浮点（无法取局部矩阵）",
            frame.name
        ))),
    }
}

fn visit(
    frame: &XNode,
    parent: Mat,
    depth: usize,
    out: &mut Vec<XFrameWorld>,
) -> Result<(), XError> {
    if depth > 64 {
        return Err(XError::new("xof Frame 层级过深（>64）"));
    }
    let world = local_matrix(frame)?.mul(&parent);
    out.push(XFrameWorld {
        name: frame.name.clone(),
        matrix: world.0,
    });
    for c in &frame.children {
        if c.kind == "Frame" {
            visit(c, world, depth + 1, out)?;
        }
    }
    Ok(())
}

/// 深度优先返回 `file` 里所有 `Frame` 的世界矩阵（含嵌套子 Frame；只认 `Frame` 节点）。
///
/// 顶层 `Frame` 无父（identity 父矩阵）；读取 `Frame` 的子节点时只看 `Frame`，
/// 其余（`Mesh`、`MeshNormals`、`Material`…）忽略。
pub fn extract_frame_worlds(file: &XFile) -> Result<Vec<XFrameWorld>, XError> {
    let mut out = Vec::new();
    for n in &file.nodes {
        if n.kind == "Frame" {
            visit(n, Mat::IDENTITY, 0, &mut out)?;
        }
    }
    Ok(out)
}
