//! T32 / 4444 / 1555 / TBM 贴图解码 —— 统一输出 RGBA8。
//!
//! 规格来源：`docs/03-图像格式规格.md`；分歧裁决见 `docs/06-规格仲裁与整合.md`。
//!
//! # 分层
//!
//! ```text
//! fmt-hub    ── IPF 索引 + Z0 inflate ──▶ Vec<u8>（干净载荷）
//! fmt-image  ── magic 判别 + T32/TBM 解码 ──▶ Surface（RGBA8）
//! ```
//!
//! 本 crate **不碰文件、不碰分卷、不碰 Z0**：入口只收 `&[u8]`。
//! 解压与 CRC 校验都在 `fmt-hub`，这样图像层可以单独测、单独替换。
//!
//! # 支持的四种变体
//!
//! | magic | 位深 | 像素格式 | 本作条数 |
//! |---|---|---|---|
//! | `T32 ` | 32 | BGRA8888（PC 是 `B,G,R,A`，不是 ARGB） | 1987 |
//! | `4444` | 16 | ARGB4444（4 位 alpha） | 1064 |
//! | `1555` | 16 | ARGB1555（1 位 alpha） | 898 |
//! | `TBM ` | 24 | BGR888，alpha 恒 255 | 331 |
//! | `TBM ` | 16 | `R5G6B5`（R=15..11, G=10..5, B=4..0，无 alpha），见 [`Tbm16Layout`] | 421 |
//!
//! > **TBM 16bpp 的位段**：原版加载器（docs/155）在 `colorBits == 16` 时请求并创建
//! > **D3DFMT_R5G6B5**（`D3DFORMAT` 23，不是 24 = `X1R5G5B5`、也不是 25 = `A1R5G5B5`），
//! > 再把 16 位像素字原样上传 —— 即 [`Tbm16Layout::Rgb565`]：
//! > R=`15..11`、G=`10..5`（6 位）、B=`4..0`，**没有 alpha**（bit15 是 R 的最高位）。
//! > 全量真实数据（421 张、71,587,836 字）里 **bit5 恒为 0**，所以 G 只取偶数值；
//! > 与按位统计拟合的 [`Tbm16Layout::Rgb555`] 相比只差 G 的位扩展（≤4/255）。
//! > 默认 feature 是 `tbm16-rgb565`；其余三种仅作为显式对照选项保留（见 `Cargo.toml`）。
//!
//! # 结构骨架（两种格式共用）
//!
//! ```text
//! 32 字节元数据前缀（0x00–0x1F，T32 与 TBM 逐字节同构）
//!   + T32: 0x20 起是 u32[parts] 块偏移表
//!   + TBM: 0x20 是 colorBits、0x24 是 reserved，0x28 起是表
//! 每块：16 字节 (x,y,w,h) + 紧随其后的像素
//! pitch = (w * bpp + 3) & ~3      ← 4 字节对齐，四格式共用
//! ```
//!
//! 图像数据自身**不压缩**（容器层的 `Z0` 才是压缩），也**没有调色板**
//! （docs/03 §7）。所以这里只有「按位段取颜色」这一件事。
//!
//! # 快速上手
//!
//! ```no_run
//! use std::io::Read;
//! use fmt_hub::{data_dir, HubArchive};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let archive = HubArchive::open(&data_dir(), 31)?;
//! let entry = archive.entries()[0];
//!
//! // fmt-hub 只负责把载荷取出来（流式），fmt-image 只负责解码
//! let mut payload = Vec::new();
//! archive.open_reader(&entry)?.read_to_end(&mut payload)?;
//!
//! match fmt_image::Surface::sniff(&payload) {
//!     Some(kind) => {
//!         let surface = fmt_image::Surface::decode(&payload)?;
//!         println!("{:?} {}×{}", kind, surface.width, surface.height);
//!     }
//!     None => println!("不是贴图（{:?}）", &payload[..4.min(payload.len())]),
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # 边界
//!
//! * 输入畸形一律返回 [`ImageError`]，**任何路径都不 panic**；
//! * 未知 magic 报错而不是猜（`RAT `/`PRM `/`TAN ` 等不是贴图）；
//! * Xbox / 大端变体显式拒绝（[`ImageError::XboxVariant`]），不按 PC 规则硬解；
//! * 只读：C# 参考实现里的 `Write` 都是 `NotImplementedException`，本 crate 也没有编码器。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
pub mod header;
pub mod pixels;
pub mod tiles;

pub use error::ImageError;
pub use header::{sniff, Header, ImageKind, BLOCK_HEADER_LEN, MAX_PIXELS, MAX_SIDE};
pub use pixels::{DecodeOptions, PixelFormat, Tbm16Layout};
pub use tiles::{Tile, Tiles};

/// 允许同时开的 feature 只有一个；两个以上会在这里断掉，而不是悄悄选一个。
#[cfg(any(
    all(feature = "tbm16-a1r5g5b5", feature = "tbm16-x1r5g5b5"),
    all(feature = "tbm16-a1r5g5b5", feature = "tbm16-rgb555"),
    all(feature = "tbm16-x1r5g5b5", feature = "tbm16-rgb555"),
    all(feature = "tbm16-a1r5g5b5", feature = "tbm16-rgb565"),
    all(feature = "tbm16-x1r5g5b5", feature = "tbm16-rgb565"),
    all(feature = "tbm16-rgb555", feature = "tbm16-rgb565"),
))]
compile_error!(
    "fmt-image: 特征 `tbm16-rgb565` / `tbm16-rgb555` / `tbm16-a1r5g5b5` / `tbm16-x1r5g5b5` 互斥，只能开一个"
);

/// 解码后的画布：**统一 RGBA8**，通道序与 wgpu/winit 直接对齐。
///
/// `pixels` 是行优先、紧密排列的 `width * height * 4` 字节：
/// `[R, G, B, A, R, G, B, A, ...]`，没有行尾填充。
#[derive(Clone, PartialEq, Eq)]
pub struct Surface {
    /// 画布宽（像素）
    pub width: u32,
    /// 画布高（像素）
    pub height: u32,
    /// RGBA8 像素，长度恒为 `width * height * 4`
    pub pixels: Vec<u8>,
}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Surface")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.pixels.len())
            .finish()
    }
}

impl Surface {
    /// 从容器条目字节解码（由上层用 `fmt-hub` 读出，本函数**不打开文件**）。
    ///
    /// TBM `colorBits == 16` 用编译期默认布局（默认 `Rgb565`，与原版 `D3DFMT_R5G6B5` 一致）。
    pub fn decode(data: &[u8]) -> Result<Self, ImageError> {
        Self::decode_with(data, DecodeOptions::default())
    }

    /// 同 [`Surface::decode`]，但可以指定解码选项（目前只有 TBM 16bpp 的位段布局）。
    pub fn decode_with(data: &[u8], opts: DecodeOptions) -> Result<Self, ImageError> {
        let header = Header::parse(data)?;
        let format = header.pixel_format(opts);
        let bpp = format.bytes_per_pixel();

        let width = header.width as usize;
        let height = header.height as usize;
        let stride = width * 4;
        // 上限已在 Header::parse 里卡过，这里不会溢出也不会超大
        let mut pixels = vec![0u8; stride * height];

        for tile in header.tiles(data) {
            let tile = tile?;

            let tx = tile.x as usize;
            let ty = tile.y as usize;
            // 完全落在画布外的块直接跳过（PC 实测没有这种数据，纯防御）
            if tx >= width || ty >= height {
                continue;
            }
            // 画布裁剪：块可以比画布大，按 docs/03 §11.4#5 逐块裁，不假设网格
            let copy_w = (tile.width as usize).min(width - tx);
            let copy_h = (tile.height as usize).min(height - ty);
            if copy_w == 0 || copy_h == 0 {
                continue;
            }

            for row in 0..copy_h {
                let src_at = row * tile.pitch;
                let src = &tile.pixels[src_at..src_at + copy_w * bpp];
                let dst_at = (ty + row) * stride + tx * 4;
                pixels::convert_row(format, src, &mut pixels[dst_at..dst_at + copy_w * 4]);
            }
        }

        Ok(Self {
            width: header.width,
            height: header.height,
            pixels,
        })
    }

    /// 判断 magic，**不做完整解码**。
    ///
    /// 只读前 4 字节；不足 4 字节或 magic 不认识都返回 `None`。
    pub fn sniff(data: &[u8]) -> Option<ImageKind> {
        sniff(data)
    }

    /// 每行字节数（`width * 4`）。
    pub const fn stride(&self) -> usize {
        self.width as usize * 4
    }

    /// 取一行 RGBA8。越界返回 `None`。
    pub fn row(&self, y: u32) -> Option<&[u8]> {
        if y >= self.height {
            return None;
        }
        let at = y as usize * self.stride();
        self.pixels.get(at..at + self.stride())
    }

    /// 取单个像素。越界返回 `None`。
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = y as usize * self.stride() + x as usize * 4;
        let s = self.pixels.get(at..at + 4)?;
        Some([s[0], s[1], s[2], s[3]])
    }

    /// 是否整张图都完全不透明（TBM 24bpp / X1R5G5B5 / Rgb555 / Rgb565 恒为真）。
    pub fn is_opaque(&self) -> bool {
        self.pixels.chunks_exact(4).all(|p| p[3] == 0xFF)
    }
}

#[cfg(test)]
mod tests;
