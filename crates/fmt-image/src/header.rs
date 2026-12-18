//! 四字 magic 判别 + 头部解析。
//!
//! T32 家族与 TBM **共享同一套 32 字节元数据前缀**（`0x00–0x1C` 逐字节同构），
//! 差异只有两处：
//!
//! 1. **色深来源**：T32 藏在 magic 四字里，TBM 放在 `0x20` 的 `colorBits` 字段；
//! 2. **偏移表位置**：T32 在 `0x20`，TBM 因为 `0x20/0x24` 被占了，表被推到 `0x28`。
//!
//! ```text
//! 0x00  char[4]  magic        "T32 " | "4444" | "1555" | "TBM "
//! 0x04  u32 LE   status       不透明（实测 30 种取值，含义未知）
//! 0x08  u32 LE   priority     不透明
//! 0x0C  i32 LE   posX
//! 0x10  i32 LE   posY
//! 0x14  u32 LE   width        ← 不是 0x18，这里最容易错
//! 0x18  u32 LE   height
//! 0x1C  u32 LE   parts        T32: 分块数 / TBM: num_textures
//! 0x20  --       T32: u32[parts] 块偏移表  |  TBM: u32 colorBits
//! 0x24  --       T32: （表内）            |  TBM: u32 reserved（实测恒 0）
//! 0x28  --       T32: （表内）            |  TBM: u32[parts] 块偏移表
//! ```
//!
//! 本模块只做 PC 版（`old` + 小端）分支。Xbox 的 `*aB/aC/aD`、`TBMB/D/C`
//! 以及大端变体**一条都不实现**，遇到显式报 [`ImageError::XboxVariant`]：
//! 它们的头长与字节序都不同，按 PC 规则硬解只会得到垃圾图（docs/03 §8.2）。

use crate::error::ImageError;
use crate::pixels::{DecodeOptions, PixelFormat};
use crate::tiles::Tiles;

/// T32 家族（`T32 ` / `4444` / `1555`）的头长，也就是分块偏移表的起点。
pub const T32_HEADER_LEN: usize = 0x20;
/// TBM（`TBM `）的头长，也就是分块偏移表的起点。
pub const TBM_HEADER_LEN: usize = 0x28;
/// 单块目录项长度：`i32 x, y, w, h`。
pub const BLOCK_HEADER_LEN: usize = 0x10;
/// 单边像素上限。本作实测最大 640×480，8192 留足余量。
pub const MAX_SIDE: u32 = 8192;
/// 画布像素总量上限（16M 像素 = 64 MiB RGBA8），防畸形头打爆内存。
pub const MAX_PIXELS: u32 = 16 * 1024 * 1024;

/// 贴图变体 —— **只列本作 PC 版实测出现过的四种**（docs/03 §6.2，4701/4701 命中）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImageKind {
    /// magic `T32 `：32bpp BGRA8888
    T32,
    /// magic `4444`：16bpp ARGB4444（4 位 alpha）
    T32_4444,
    /// magic `1555`：16bpp ARGB1555（1 位 alpha）
    T32_1555,
    /// magic `TBM `：24bpp BGR888 或 16bpp R5G6B5（原版 D3DFMT_R5G6B5），由 `colorBits` 区分
    Tbm,
}

impl ImageKind {
    /// 该变体在载荷开头的 4 字节 magic。
    pub const fn magic(self) -> &'static [u8; 4] {
        match self {
            Self::T32 => b"T32 ",
            Self::T32_4444 => b"4444",
            Self::T32_1555 => b"1555",
            Self::Tbm => b"TBM ",
        }
    }

    /// 按 4 字节 magic 判别；未知/未实现一律 `None`。
    pub fn from_magic(magic: &[u8; 4]) -> Option<Self> {
        match magic {
            b"T32 " => Some(Self::T32),
            b"4444" => Some(Self::T32_4444),
            b"1555" => Some(Self::T32_1555),
            b"TBM " => Some(Self::Tbm),
            _ => None,
        }
    }

    /// 是否 TBM 家族（决定 `0x20` 是 `colorBits` 还是偏移表）。
    pub const fn is_tbm(self) -> bool {
        matches!(self, Self::Tbm)
    }

    /// 头长 / 偏移表起点：T32 家族 `0x20`，TBM `0x28`。
    pub const fn table_offset(self) -> usize {
        if self.is_tbm() {
            TBM_HEADER_LEN
        } else {
            T32_HEADER_LEN
        }
    }

    /// 固定位深（字节/像素）；TBM 由头部字段决定，返回 `None`。
    pub const fn fixed_bytes_per_pixel(self) -> Option<usize> {
        match self {
            Self::T32 => Some(4),
            Self::T32_4444 | Self::T32_1555 => Some(2),
            Self::Tbm => None,
        }
    }

    /// 给日志用的名字，等同于 magic 去掉尾部空格。
    pub const fn label(self) -> &'static str {
        match self {
            Self::T32 => "T32",
            Self::T32_4444 => "4444",
            Self::T32_1555 => "1555",
            Self::Tbm => "TBM",
        }
    }
}

/// Xbox / 新版分支的 magic 全表（本作 **零出现**）。
///
/// 列出来的唯一目的是：遇到时报一条能看懂的错误，而不是「未知 magic」。
pub const NON_PC_MAGICS: [[u8; 4]; 12] = [
    *b"T8aB", *b"T4aB", *b"T1aB", *b"T8aC", *b"T4aC", *b"T1aC", *b"T8aD", *b"T4aD", *b"T1aD",
    *b"TBMB", *b"TBMC", *b"TBMD",
];

/// 解析后的头部（PC old + LE 分支）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// 变体
    pub kind: ImageKind,
    /// 画布宽（`0x14`）
    pub width: u32,
    /// 画布高（`0x18`）
    pub height: u32,
    /// 分块数（`0x1C`）
    pub parts: u32,
    /// 分块偏移表起点（T32 `0x20` / TBM `0x28`）
    pub table_offset: usize,
    /// 源字节/像素（T32 家族由 magic 定，TBM 由 `colorBits / 8` 定）
    pub bytes_per_pixel: usize,
    /// TBM `0x20` 的 `colorBits`（16 / 24，兼容 32）；T32 家族为 `None`
    pub color_bits: Option<u32>,
    /// TBM `0x24` 保留字段（实测 752/752 恒 0）；T32 家族恒 0
    pub reserved: u32,
    /// 状态位（含义未知，原样保留）
    pub status: u32,
    /// 绘制优先级（含义未知，原样保留）
    pub priority: u32,
    /// 相对基准点的 X（含义未知，原样保留）
    pub pos_x: i32,
    /// 相对基准点的 Y（含义未知，原样保留）
    pub pos_y: i32,
}

impl Header {
    /// 是否启用加法混合（`status & 0x02 != 0`）。
    ///
    /// 依据：`Iks2DGrp!0x6208DBA0` 按对象 `flags & 2` 设置
    /// `D3DRS_DESTBLEND = D3DBLEND_ONE`（`2`）。
    pub const fn is_additive(self) -> bool {
        (self.status & 0x02) != 0
    }

    /// 只读头部：**不分配像素内存**，可用来扫描容器做类型统计。
    ///
    /// 校验内容：magic、头长、宽高范围、`parts`、偏移表是否落在数据内。
    /// 单块的合法性在遍历 [`Header::tiles`] 时才检查（避免扫描时做重活）。
    pub fn parse(data: &[u8]) -> Result<Self, ImageError> {
        if data.len() < 4 {
            return Err(ImageError::TooShort {
                need: 4,
                got: data.len(),
            });
        }
        let mut magic = [0u8; 4];
        magic.copy_from_slice(&data[..4]);
        let kind = match ImageKind::from_magic(&magic) {
            Some(kind) => kind,
            None => {
                return Err(if NON_PC_MAGICS.contains(&magic) {
                    ImageError::XboxVariant(magic)
                } else {
                    ImageError::UnknownMagic(magic)
                });
            }
        };

        let table_offset = kind.table_offset();
        if data.len() < table_offset {
            return Err(ImageError::TooShort {
                need: table_offset,
                got: data.len(),
            });
        }

        let status = read_u32_le(data, 0x04)?;
        let priority = read_u32_le(data, 0x08)?;
        let pos_x = read_i32_le(data, 0x0C)?;
        let pos_y = read_i32_le(data, 0x10)?;
        let width = read_u32_le(data, 0x14)?;
        let height = read_u32_le(data, 0x18)?;
        let parts = read_u32_le(data, 0x1C)?;

        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(ImageError::BadDimensions { width, height });
        }
        // 先比「单边」再比总量，错误信息更有用
        let total = u64::from(width) * u64::from(height);
        if total > u64::from(MAX_PIXELS) {
            return Err(ImageError::TooLarge {
                width,
                height,
                limit: MAX_PIXELS,
            });
        }
        if parts == 0 {
            return Err(ImageError::NoParts);
        }

        let (bytes_per_pixel, color_bits, reserved) = if kind.is_tbm() {
            let bits = read_u32_le(data, 0x20)?;
            let bpp = match bits {
                16 => 2,
                24 => 3,
                // PC 版没有 32bpp TBM；保留兼容分支（docs/03 §8.2⑦）
                32 => 4,
                other => return Err(ImageError::BadColorBits(other)),
            };
            (bpp, Some(bits), read_u32_le(data, 0x24)?)
        } else {
            let bpp = kind.fixed_bytes_per_pixel().expect("T32 家族位深固定");
            (bpp, None, 0)
        };

        // 偏移表必须完整落在数据内
        let table_bytes = (parts as u64) * 4;
        let table_end = table_offset as u64 + table_bytes;
        if table_end > data.len() as u64 {
            return Err(ImageError::BlockTableOutOfRange {
                table_offset: table_offset as u64,
                need: table_bytes,
                len: data.len(),
            });
        }

        Ok(Self {
            kind,
            width,
            height,
            parts,
            table_offset,
            bytes_per_pixel,
            color_bits,
            reserved,
            status,
            priority,
            pos_x,
            pos_y,
        })
    }

    /// 画布像素总量（`width * height`）。
    pub const fn pixel_count(&self) -> u64 {
        self.width as u64 * self.height as u64
    }

    /// 按 magic + `colorBits` + 解码选项选像素格式。
    pub fn pixel_format(&self, opts: DecodeOptions) -> PixelFormat {
        // Header::parse 已经保证 kind 与 bytes_per_pixel 自洽，这里按字节数分支即可
        match self.kind {
            ImageKind::T32 => PixelFormat::Bgra8888,
            ImageKind::T32_4444 => PixelFormat::Argb4444,
            ImageKind::T32_1555 => PixelFormat::Argb1555,
            ImageKind::Tbm => match self.bytes_per_pixel {
                2 => PixelFormat::Tbm16Rgb555(opts.tbm16),
                3 => PixelFormat::Bgr888,
                // PC 实测没有 32bpp TBM（docs/03 §8.2⑦），保留兼容分支
                _ => PixelFormat::Bgra8888,
            },
        }
    }

    /// 遍历分块（零拷贝）。偏移表的位置与大小已在 [`Header::parse`] 校验过。
    pub fn tiles<'a>(&self, data: &'a [u8]) -> Tiles<'a> {
        Tiles::new(data, self.table_offset, self.parts, self.bytes_per_pixel)
    }
}

/// 判据：只看 magic，**不做完整解码**。
///
/// 载荷前 4 字节就是四字 magic，实测 4701/4701 全部命中且互不混淆，
/// 所以这是唯一的判别方式，不要用尺寸/熵之类的启发式（docs/03 §6.4）。
pub fn sniff(data: &[u8]) -> Option<ImageKind> {
    if data.len() < 4 {
        return None;
    }
    let mut magic = [0u8; 4];
    magic.copy_from_slice(&data[..4]);
    ImageKind::from_magic(&magic)
}

/// 读小端 `u32`，越界返回 [`ImageError::TooShort`]（**不 panic**）。
pub(crate) fn read_u32_le(data: &[u8], offset: usize) -> Result<u32, ImageError> {
    let end = offset
        .checked_add(4)
        .ok_or(ImageError::ArithmeticOverflow {
            what: "u32 读取位置",
        })?;
    let bytes = data.get(offset..end).ok_or(ImageError::TooShort {
        need: end,
        got: data.len(),
    })?;
    let mut b = [0u8; 4];
    b.copy_from_slice(bytes);
    Ok(u32::from_le_bytes(b))
}

/// 读小端 `i32`，越界返回 [`ImageError::TooShort`]（**不 panic**）。
pub(crate) fn read_i32_le(data: &[u8], offset: usize) -> Result<i32, ImageError> {
    Ok(read_u32_le(data, offset)? as i32)
}
