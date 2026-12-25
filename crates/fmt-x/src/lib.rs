//! SLG 3D 首里程碑（docs/180 §4）的**只读数据层**：
//!
//! * [`xof`]：DirectX `.x`（`xof 0303bin` 与 `xof 0303txt` 两种编码）的 token/节点解析 +
//!   渲染就绪的三角网格提取（四边面扇形三角化、逐角法线/UV、按材质拆分、Frame 变换）；
//! * [`frames`]：`Frame` 世界矩阵提取（`extract_frame_worlds`，单位出生帧 / 灯光帧 / 小行星…）；
//! * [`motion`]：真实 CEffect `*_motion_0.x` 的 `AnimationSet` 关键帧解析（rotation/scale/translation，
//!   时间换算为秒）与纯函数采样（首帧前夹首值、线性/nlerp 插值、末帧后夹末值＝不循环）；
//! * [`mox`]：`.mox` 的薄 schema（用既有的 `fmt_tbl::Iidx` 容器解析，不重造 IIDX）；
//! * [`bmp`]：24bpp `BI_RGB` BMP（底向上/顶向下）→ top-down RGBA8。
//! * [`dds`]：**只接受实测的单一 DDS 格式**（32bpp 无压缩 BGRA8 标准掩码，`ob20A_0.dds`）→
//!   top-down RGBA8 [`fmt_image::Surface`]；其它 DDS 一律返回错误。
//!
//! 边界：本 crate **只做解析/解码**，不依赖 GPU、不读容器、不写盘；容器读取由调用方
//! （`apps/desktop` 的 `Assets`）负责，测试里用 `fmt-hub` 只读真实容器。
//!
//! 状态（2026-12-20）：真实样本 `ou02A.mox`（幸运星，MU100→UN1001）的 `_0.._3.x`
//! 静态网格 + 8 张 BMP 已覆盖；`xof 0303txt`（`hk01_1_1.x` 及同库 39 个 hk 文本盒）
//! 的解析 + 文本 Mesh 提取已覆盖；`au/aa/ao01_1_1.x` 的 Frame 世界矩阵已覆盖。
//! 蒙皮（`SkinWeights`/`XSkinMeshHeader` 实例）、顶点色、非 24bpp BMP **仍未支持**
//! （不静默画错）。motion 动画只支持实测的 CEffect `AnimationSet` 子集（rotation/scale/translation，
//! 不循环、无缓动/动画混合；docs/223）。

use std::fmt;

pub mod arrival;
pub mod bmp;
pub mod dds;
pub mod frames;
pub mod motion;
pub mod mox;
pub mod xof;
mod xof_text;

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

pub use arrival::{parse_arrival_mesh, ArrivalMesh};
pub use bmp::{decode_bmp, Bitmap};
pub use dds::{decode_dds, DDS_HEADER_BYTES};
pub use frames::{extract_frame_worlds, XFrameWorld};
pub use motion::{
    extract_motion_keys, parse_motion_x, sample_quat, sample_vec3, MotionAnimation, MotionFile,
    MotionSample, MotionSet, QuatKey, Vec3Key,
};
pub use mox::{
    parse_mox, MoxDescription, MoxFile, MoxParticleAtlas, MoxParticleAtlasFrame,
    MoxParticleEmitterSpec, MoxParticleSpec,
};
pub use xof::{
    extract_animated_mesh, extract_static_mesh, load_static_x, load_static_x_animated,
    load_static_x_effect, load_static_x_with_skeleton, parse_xof, XAnimatedMesh, XFile, XMaterial,
    XMeshPart, XMeshSummary, XNode, XStaticMesh, XValue,
};
