//! BMP 解码（首里程碑只支持真实 SLG 模型贴图用到的 **24bpp `BI_RGB`**）。
//!
//! 真实样本（docs/180 §4.2）：`ou02U_0/1.bmp` 256×256、`ou02S_*` 128×128、
//! `ou02M_*` 64×64、`ou02L_*` 32×32，全部 `BM`、DIB 40、`BI_RGB=0`、24 bpp、
//! 正 height（底向上）、`bfOffBits=54`；像素区后可能有多余尾随字节（允许）。
//!
//! 输出 top-down、行优先 RGBA8（BMP 的 BGR → RGBA，alpha=255）。UV 不做额外
//! 翻转：行翻转已经在这里完成（原版 D3D8 纹理左上原点与 top-down 一致）。

use crate::XError;

/// 解码后的位图（top-down RGBA8，`pixels.len() == width*height*4`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Bitmap {
    /// 取 `(x, y)`（左上原点）的 RGBA；越界返回 `None`。
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let o = ((y * self.width + x) as usize) * 4;
        Some([
            self.pixels[o],
            self.pixels[o + 1],
            self.pixels[o + 2],
            self.pixels[o + 3],
        ])
    }
}

fn le_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn le_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn le_i32(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// 解码 24bpp `BI_RGB` BMP（底向上正 height，或顶向下负 height）。
///
/// 其它 bpp（1/4/8/16/32）、压缩（RLE/BI_BITFIELDS…）、OS/2 头（DIB<40）、
/// 越界/截断文件一律返回 [`XError`]，不做猜测。
pub fn decode_bmp(bytes: &[u8]) -> Result<Bitmap, XError> {
    if bytes.len() < 54 {
        return Err(XError::new(format!(
            "BMP 太短（{} 字节 < 54）",
            bytes.len()
        )));
    }
    if &bytes[0..2] != b"BM" {
        return Err(XError::new(format!(
            "不是 BMP：魔数 {:02X?}",
            &bytes[0..2]
        )));
    }
    let data_off = le_u32(bytes, 10);
    let dib_size = le_u32(bytes, 14);
    if dib_size < 40 {
        return Err(XError::new(format!(
            "BMP 仅支持 BITMAPINFOHEADER(40+)；此文件 DIB={dib_size}"
        )));
    }
    let width_i = le_i32(bytes, 18);
    let height_i = le_i32(bytes, 22);
    let planes = le_u16(bytes, 26);
    let bpp = le_u16(bytes, 28);
    let compression = le_u32(bytes, 30);
    if planes != 1 {
        return Err(XError::new(format!("BMP planes={planes}（应为 1）")));
    }
    if bpp != 24 {
        return Err(XError::new(format!(
            "BMP 仅支持 24bpp BI_RGB；此文件 bpp={bpp}（未支持，不按猜测解码）"
        )));
    }
    if compression != 0 {
        return Err(XError::new(format!(
            "BMP 仅支持 BI_RGB(0)；此文件 compression={compression}"
        )));
    }
    if width_i <= 0 || height_i == 0 {
        return Err(XError::new(format!(
            "BMP 尺寸非法：{width_i}x{height_i}"
        )));
    }
    let width = width_i as u32;
    let top_down = height_i < 0;
    let height = if top_down {
        (-height_i) as u32
    } else {
        height_i as u32
    };
    // 24bpp：每行 3*width 字节，4 字节对齐。
    let stride = ((width as usize) * 3 + 3) & !3;
    let data_off = data_off as usize;
    let need = stride
        .checked_mul(height as usize)
        .ok_or_else(|| XError::new("BMP 行尺寸溢出"))?;
    let end = data_off
        .checked_add(need)
        .ok_or_else(|| XError::new("BMP 数据偏移溢出"))?;
    if end > bytes.len() {
        return Err(XError::new(format!(
            "BMP 像素数据截断：需要到 {end} 字节，文件只有 {} 字节（{width}x{height}, stride={stride}, off={data_off}）",
            bytes.len()
        )));
    }
    let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);
    for y in 0..height as usize {
        // 底向上：文件第一行是图像最后一行。
        let src_y = if top_down { y } else { height as usize - 1 - y };
        let row = data_off + src_y * stride;
        for x in 0..width as usize {
            let o = row + x * 3;
            let (b, g, r) = (bytes[o], bytes[o + 1], bytes[o + 2]);
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Ok(Bitmap {
        width,
        height,
        pixels,
    })
}
