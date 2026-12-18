//! 像素格式：把各变体的原始字节转成**统一 RGBA8**。
//!
//! 本作 PC 版一共五种直接色格式，全部由 `fmt-hub` 之外的这一层处理：
//!
//! | magic | 位深 | 格式 | 解码规则 |
//! |---|---|---|---|
//! | `T32 ` | 32 | BGRA8888 | 通道序 `B,G,R,A` |
//! | `4444` | 16 | ARGB4444 | `A=15..12, R=11..8, G=7..4, B=3..0` |
//! | `1555` | 16 | ARGB1555 | `A=bit15, R=14..10, G=9..5, B=4..0` |
//! | `TBM ` | 24 | BGR888 | `B,G,R`，alpha 恒 255 |
//! | `TBM ` | 16 | R5G6B5（原版 D3DFMT_R5G6B5，无 alpha） | 见 [`Tbm16Layout`] |
//!
//! 5 位 → 8 位扩展一律用 `(c << 3) | (c >> 2)`（复制高位），比 `c << 3` 平滑
//! （docs/03 §3.5）。
//!
//! 没有调色板、没有 mipmap、像素数据本身不压缩（docs/03 §7）。

use crate::error::ImageError;
use crate::header::ImageKind;

/// TBM `colorBits == 16` 的四种互斥解释。
///
/// 规格里原本是一个**未决分歧**（docs/06 §4.1）：
///
/// * 两份 C# 参考实现的注释写「无 alpha / X1R5G5B5」；
/// * `docs/03` 实测主张 A1R5G5B5，证据是 bit15 有 46.3% 为 1、水平邻域一致率
///   95.5%，且按 `15/11/6/1` 取位段时邻域色差 7.53，而按 `14/10/5/0` 是 19.80。
///
/// 本 crate **把四种都实现**。原版加载器的机器码（docs/155）给出了最终答案：
/// `colorBits == 16` 时原版请求并创建的是 **D3DFMT_R5G6B5**（`D3DFORMAT` 23，
/// 不是 24 = `X1R5G5B5`、也不是 25 = `A1R5G5B5`），并把 16 位像素字**原样**
/// 拷进纹理 —— 即 [`Tbm16Layout::Rgb565`]：R=`15..11`、G=`10..5`（6 位）、
/// B=`4..0`，**没有 alpha**，bit15 是 R 的最高位。
///
/// 全量真实数据（421 张 TBM16、71,587,836 个像素字）里 **bit5 恒为 0**：
/// 所以 G 的 6 位字段只取偶数 0..62（等价于 R5G5B5 的 G 左移一位），
/// 与 [`Tbm16Layout::Rgb555`] 相比 R/B/A 相同，只有 G 的位扩展相差 ≤4/255。
/// 「bit15 当 alpha」的 A1 解释会把 ~46% 的像素变透明并把 B 右移一位，是错的。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tbm16Layout {
    /// `A = bit15`（1 位），`R = bit15..11`、`G = bit10..6`、`B = bit5..1`。
    ///
    /// `docs/03` §4.3 的主张。实测**部分不成立**：bit5 在 421 张图、
    /// 7158 万像素里恒为 0，所以 `B = bit5..1` 相当于把真正的蓝通道右移一位
    /// （亮度减半）；bit15 也不是独立的 alpha，而是 R 的最高位。
    A1R5G5B5,
    /// `bit15` 未用（alpha 恒 255），`R = bit14..10`、`G = bit9..5`、`B = bit4..0`。
    ///
    /// 标准 D3D8 `X1R5G5B5` 的位段，也是 C# 注释字面上的说法。
    /// 实测**不成立**：这样取位段会让 R、G 各自跨进下一个通道。
    X1R5G5B5,
    /// `R = bit15..11`、`G = bit10..6`、`B = bit4..0`，**bit5 恒 0**，无 alpha。
    ///
    /// 【实测支持】细则见 `docs/03` 与本次验证的三条证据：
    ///
    /// 1. **bit5 在所有 TBM 16bpp 数据里恒为 0**（421 张图、71,587,836 像素，
    ///    一个 1 都没有），所以 B 不可能落在 `5..1`；
    /// 2. 16 个 bit 的**水平相邻一致率**呈三段整齐的「MSB 平滑 → LSB 噪声」斜坡：
    ///    `15..11` = 95.4/89.3/81.0/68.0/48.4，`10..6` = 95.0/87.9/79.4/65.9/43.6，
    ///    `4..0` = 95.4/88.7/80.2/66.4/46.7 —— 三个 5 位通道的分界一目了然，
    ///    而 bit5 是 100%（恒 0）；
    /// 3. 三段通道的均值与大图族 `TBM colorBits=24` 的 R/G/B 均值同序同量级
    ///    （0.4445/0.4646/0.4843 对 0.4497/0.4629/0.4778），即高位是 R、低位是 B。
    ///
    /// 位段上它就是「`(R5 << 11) | (G5 << 6) | B5`」，bit5 被空出来。
    /// 注意：这是**按位统计拟合**出来的布局，不是原版实际请求的 D3D 格式
    /// （原版是 [`Tbm16Layout::Rgb565`]）；因为真实数据 bit5 恒 0，两者只差
    /// G 通道的扩展舍入（≤4/255）。保留它用于对照与显式覆盖。
    Rgb555,
    /// `R = bit15..11`、`G = bit10..5`（6 位）、`B = bit4..0`，无 alpha。
    ///
    /// 【原版证据】`Iks2DGrp.dll`（docs/155 §1）：
    /// `sub_6209B010(device, colorBits)` 对 16 返回 `23 = D3DFMT_R5G6B5`；
    /// `sub_6209CD10/sub_6209BED0` 用该格式 `CreateTexture`；
    /// `sub_6209B240` 在 16bpp 源 + 目标格式 23 时走 `sub_6209BA10`（16 位字
    /// 原样 memcpy）。同一函数的 16bpp→A8R8G8B8 转换器 `sub_6209BA80` 也按
    /// `R=v&0xF800, G=v&0x7C0, B=v&0x1F` 取位并忽略 bit5、alpha 置 0xFF。
    ///
    /// 【数据】全量 421 张 TBM16 中 bit5 一个 1 都没有（71,587,836 字），
    /// 所以 G6 只取偶数值；扩展用标准的 6→8 位复制高位 `(c<<2)|(c>>4)`。
    /// 这是**默认**布局（feature `tbm16-rgb565`）。
    Rgb565,
}

impl Tbm16Layout {
    /// 编译期默认值：由 crate feature 决定。
    ///
    /// 默认 `tbm16-rgb565`：与原版加载器对 `colorBits == 16` 的
    /// `D3DFMT_R5G6B5` 纹理一致（docs/155）。`tbm16-rgb555` / `tbm16-a1r5g5b5` /
    /// `tbm16-x1r5g5b5` 是对照/研究用的显式开关
    /// （`--no-default-features --features tbm16-rgb555`）。
    /// 若一个 feature 都不开（`--no-default-features` 且不选）也回落到 `Rgb565`，
    /// 不会悄悄回到已被否定的 `A1R5G5B5`；多个 feature 同时开会在 `lib.rs` 里 `compile_error!`。
    pub const DEFAULT: Self = if cfg!(feature = "tbm16-x1r5g5b5") {
        Self::X1R5G5B5
    } else if cfg!(feature = "tbm16-rgb555") {
        Self::Rgb555
    } else if cfg!(feature = "tbm16-a1r5g5b5") {
        Self::A1R5G5B5
    } else {
        // `tbm16-rgb565`（默认）或一个 feature 都没开：安全默认 = 原版 R5G6B5。
        Self::Rgb565
    };
}

/// 解码选项。
///
/// 目前只有一项：TBM 16bpp 的位段布局。其余格式没有可选项。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DecodeOptions {
    /// TBM `colorBits == 16` 时的位段布局
    pub tbm16: Tbm16Layout,
}

impl Default for DecodeOptions {
    fn default() -> Self {
        Self {
            tbm16: Tbm16Layout::DEFAULT,
        }
    }
}

impl DecodeOptions {
    /// 显式指定 TBM 16bpp 布局。
    pub const fn with_tbm16(tbm16: Tbm16Layout) -> Self {
        Self { tbm16 }
    }
}

/// 解析表：每个分块的像素按哪种规则转成 RGBA8。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    /// `T32 ` / TBM `colorBits == 32`（兼容分支）：`B,G,R,A`
    Bgra8888,
    /// TBM `colorBits == 24`：`B,G,R`，alpha 恒 255
    Bgr888,
    /// `4444`：ARGB4444
    Argb4444,
    /// `1555`：ARGB1555
    Argb1555,
    /// TBM `colorBits == 16`：带布局分支的 5-5-5
    Tbm16Rgb555(Tbm16Layout),
}

impl PixelFormat {
    /// 每像素占用的**源**字节数。
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Bgra8888 => 4,
            Self::Bgr888 => 3,
            Self::Argb4444 | Self::Argb1555 | Self::Tbm16Rgb555(_) => 2,
        }
    }

    /// 按 magic 与 TBM 的 `colorBits` 选格式。
    pub fn from_parts(
        kind: ImageKind,
        color_bits: Option<u32>,
        opts: DecodeOptions,
    ) -> Result<Self, ImageError> {
        match kind {
            ImageKind::T32 => Ok(Self::Bgra8888),
            ImageKind::T32_4444 => Ok(Self::Argb4444),
            ImageKind::T32_1555 => Ok(Self::Argb1555),
            ImageKind::Tbm => match color_bits {
                Some(16) => Ok(Self::Tbm16Rgb555(opts.tbm16)),
                Some(24) => Ok(Self::Bgr888),
                // PC 版没有 32bpp TBM（docs/03 §8.2⑦）。这里按 BGRA 兼容处理并标注未验证。
                Some(32) => Ok(Self::Bgra8888),
                Some(other) => Err(ImageError::BadColorBits(other)),
                None => Err(ImageError::BadColorBits(0)),
            },
        }
    }
}

/// 5 位 → 8 位扩展：复制高位，`0b11111 → 255`。
#[inline]
const fn expand5(c: u16) -> u8 {
    (((c << 3) | (c >> 2)) & 0xFF) as u8
}

/// 6 位 → 8 位扩展：复制高位，`0b111111 → 255`。
#[inline]
const fn expand6(c: u16) -> u8 {
    (((c << 2) | (c >> 4)) & 0xFF) as u8
}

/// 把一行源像素（`src.len() == width * bpp`）转成一行 RGBA8（`dst.len() == width * 4`）。
///
/// 长度不匹配时按较短的那一方处理（`zip` 语义），不会 panic：
/// 长度在 `tiles` 层已经用 `pitch` 精确算过，这里只是多一道保险。
pub(crate) fn convert_row(fmt: PixelFormat, src: &[u8], dst: &mut [u8]) {
    debug_assert_eq!(src.len(), dst.len() / 4 * fmt.bytes_per_pixel());
    match fmt {
        PixelFormat::Bgra8888 => {
            for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = s[3];
            }
        }
        PixelFormat::Bgr888 => {
            for (s, d) in src.chunks_exact(3).zip(dst.chunks_exact_mut(4)) {
                d[0] = s[2];
                d[1] = s[1];
                d[2] = s[0];
                d[3] = 0xFF;
            }
        }
        PixelFormat::Argb4444 => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                // 4 位 → 8 位：c * 17（等价于复制高低 4 位）
                d[0] = ((v >> 8) & 0xF) as u8 * 17;
                d[1] = ((v >> 4) & 0xF) as u8 * 17;
                d[2] = (v & 0xF) as u8 * 17;
                d[3] = ((v >> 12) & 0xF) as u8 * 17;
            }
        }
        PixelFormat::Argb1555 => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                d[0] = expand5((v >> 10) & 0x1F);
                d[1] = expand5((v >> 5) & 0x1F);
                d[2] = expand5(v & 0x1F);
                d[3] = if v & 0x8000 != 0 { 0xFF } else { 0x00 };
            }
        }
        PixelFormat::Tbm16Rgb555(Tbm16Layout::A1R5G5B5) => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                d[0] = expand5((v >> 11) & 0x1F);
                d[1] = expand5((v >> 6) & 0x1F);
                d[2] = expand5((v >> 1) & 0x1F);
                d[3] = if v & 0x8000 != 0 { 0xFF } else { 0x00 };
            }
        }
        PixelFormat::Tbm16Rgb555(Tbm16Layout::X1R5G5B5) => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                d[0] = expand5((v >> 10) & 0x1F);
                d[1] = expand5((v >> 5) & 0x1F);
                d[2] = expand5(v & 0x1F);
                d[3] = 0xFF;
            }
        }
        PixelFormat::Tbm16Rgb555(Tbm16Layout::Rgb555) => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                // bit5 恒 0，直接丢弃；没有 alpha 通道
                d[0] = expand5((v >> 11) & 0x1F);
                d[1] = expand5((v >> 6) & 0x1F);
                d[2] = expand5(v & 0x1F);
                d[3] = 0xFF;
            }
        }
        PixelFormat::Tbm16Rgb555(Tbm16Layout::Rgb565) => {
            for (s, d) in src.chunks_exact(2).zip(dst.chunks_exact_mut(4)) {
                let v = u16::from_le_bytes([s[0], s[1]]);
                // 原版 D3DFMT_R5G6B5：R=15..11、G=10..5、B=4..0，没有 alpha。
                // 实测 bit5 恒 0 → G 取偶数，但 6 位扩展照常做（与原版硬件一致）。
                d[0] = expand5((v >> 11) & 0x1F);
                d[1] = expand6((v >> 5) & 0x3F);
                d[2] = expand5(v & 0x1F);
                d[3] = 0xFF;
            }
        }
    }
}
