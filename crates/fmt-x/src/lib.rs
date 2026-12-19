//! SLG 3D 首里程碑（docs/180 §4）的**只读数据层**：
//!
//! * [`xof`]：DirectX `.x`（`xof 0303bin` 静态网格子集）的 token/节点解析 +
//!   渲染就绪的三角网格提取（四边面扇形三角化、逐角法线/UV、按材质拆分、Frame 变换）；
//! * [`mox`]：`.mox` 的薄 schema（用既有的 `fmt_tbl::Iidx` 容器解析，不重造 IIDX）；
//! * [`bmp`]：24bpp `BI_RGB` BMP（底向上/顶向下）→ top-down RGBA8。
//!
//! 边界：本 crate **只做解析/解码**，不依赖 GPU、不读容器、不写盘；容器读取由调用方
//! （`apps/desktop` 的 `Assets`）负责，测试里用 `fmt-hub` 只读真实容器。
//!
//! 状态（2026-12-20）：真实样本 `ou02A.mox`（幸运星，MU100→UN1001）的 `_0.._3.x`
//! 静态网格 + 8 张 BMP 已覆盖；`xof 0303txt`、蒙皮（`SkinWeights`/`XSkinMeshHeader`）、
//! 动画、顶点色、非 24bpp BMP **明确返回错误**（不静默画错）。后续里程碑再扩。

use std::fmt;

pub mod bmp;
pub mod mox;
pub mod xof;

/// 解析/解码错误（人可读信息；不做 enum 分层，首里程碑足够且便于日志定位）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XError {
    pub message: String,
}

impl XError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for XError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for XError {}

pub use bmp::{decode_bmp, Bitmap};
pub use mox::{MoxDescription, MoxFile, parse_mox};
pub use xof::{
    extract_static_mesh, load_static_x, parse_xof, XFile, XMaterial, XMeshPart, XMeshSummary,
    XNode, XStaticMesh, XValue,
};
