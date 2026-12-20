//! DDS 解码：**只接受实测到的单一种格式**（docs/179 §6 / 2026-12-20 太空元素批次）。
//!
//! 实测 `ob20A_0.dds`（gadat020 #1706，16,512 B）：
//! * 头 `dwSize=124`，`dwFlags=0xA1007`，`dwHeight=64`，`dwWidth=64`，
//!   `dwPitchOrLinearSize=16384`（= 64·64·4），`dwDepth=0`，`dwMipMapCount=0`；
//! * `DDS_PIXELFORMAT`：`dwSize=32`，`dwFlags=0x41`（RGB | ALPHAPIXELS），`dwFourCC=0`，
//!   `dwRGBBitCount=32`，masks `R=0x00FF0000` / `G=0x0000FF00` / `B=0x000000FF` / `A=0xFF000000`；
//! * `dwCaps=0x401008`（COMPLEX | TEXTURE | MIPMAP），`dwCaps2=0`；
//! * 像素从 128 字节头后开始，共 `w·h·4` 字节，**内存字节序 B,G,R,A**（小端 BGRA8，已是 top-down）。
//!
//! 这套格式以外的任何 DDS（DXT/BCn 压缩、RGB565、没有 alpha、非标准掩码、带 mip 链 / 立方体贴图 /
//! 体纹理、多余或不足的像素字节）都**明确返回错误**，不猜测、不静默画错。以后若要支持更多格式，
//! 在这里按实测样本逐档放宽，并补对应测试。

use fmt_image::Surface;

use crate::XError;

/// 文件头长度（4 字节 magic + 124 字节 DDS_HEADER）。
pub const DDS_HEADER_BYTES: usize = 128;

const DDSD_CAPS: u32 = 0x1;
const DDSD_HEIGHT: u32 = 0x2;
const DDSD_WIDTH: u32 = 0x4;
const DDSD_PIXELFORMAT: u32 = 0x1000;
const DDSD_MIPMAPCOUNT: u32 = 0x20000;
const DDSD_LINEARSIZE: u32 = 0x80000;

const REQUIRED_FLAGS: u32 = DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH | DDSD_PIXELFORMAT | DDSD_LINEARSIZE;
const SUPPORTED_FLAGS: u32 = REQUIRED_FLAGS | DDSD_MIPMAPCOUNT;

const DDPF_RGB: u32 = 0x40;
const DDPF_ALPHAPIXELS: u32 = 0x1;
const EXPECTED_PF_FLAGS: u32 = DDPF_RGB | DDPF_ALPHAPIXELS;

const DDSCAPS_COMPLEX: u32 = 0x8;
const DDSCAPS_TEXTURE: u32 = 0x1000;
const DDSCAPS_MIPMAP: u32 = 0x400000;
const SUPPORTED_CAPS: u32 = DDSCAPS_COMPLEX | DDSCAPS_TEXTURE | DDSCAPS_MIPMAP;

const MASK_R: u32 = 0x00FF_0000;
const MASK_G: u32 = 0x0000_FF00;
const MASK_B: u32 = 0x0000_00FF;
const MASK_A: u32 = 0xFF00_0000;

fn u32_at(bytes: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]])
}

fn err(msg: impl Into<String>) -> XError {
    XError::new(format!("DDS：{}", msg.into()))
}

/// 解码一帧 DDS 为 top-down RGBA8 [`Surface`]。
///
/// 只接受本模块文档里列明的实测格式；其他输入返回 [`XError`]。
pub fn decode_dds(bytes: &[u8]) -> Result<Surface, XError> {
    if bytes.len() < DDS_HEADER_BYTES {
        return Err(err(format!(
            "数据太短：需要至少 {DDS_HEADER_BYTES} 字节头，实际 {}",
            bytes.len()
        )));
    }
    if &bytes[0..4] != b"DDS " {
        return Err(err("magic 不是 \"DDS \""));
    }
    let dw_size = u32_at(bytes, 4);
    if dw_size != 124 {
        return Err(err(format!("dwSize={dw_size}，只支持 124")));
    }
    let flags = u32_at(bytes, 8);
    if flags & REQUIRED_FLAGS != REQUIRED_FLAGS {
        return Err(err(format!(
            "dwFlags=0x{flags:08X} 缺少必需位（需要 0x{REQUIRED_FLAGS:08X}）"
        )));
    }
    if flags & !SUPPORTED_FLAGS != 0 {
        return Err(err(format!(
            "dwFlags=0x{flags:08X} 含未支持位（支持 0x{SUPPORTED_FLAGS:08X} 的子集，且必需位齐全）"
        )));
    }
    let height = u32_at(bytes, 12);
    let width = u32_at(bytes, 16);
    if width == 0 || height == 0 {
        return Err(err(format!("尺寸非法：{width}×{height}")));
    }
    let pitch_or_linear = u32_at(bytes, 20);
    let depth = u32_at(bytes, 24);
    if depth > 1 {
        return Err(err(format!("dwDepth={depth}：不支持体纹理")));
    }
    let mip_count = u32_at(bytes, 28);
    if mip_count > 1 {
        return Err(err(format!("dwMipMapCount={mip_count}：不支持 mip 链，只解顶层")));
    }

    // DDS_PIXELFORMAT @ 76
    let pf_size = u32_at(bytes, 76);
    if pf_size != 32 {
        return Err(err(format!("DDS_PIXELFORMAT.dwSize={pf_size}，只支持 32")));
    }
    let pf_flags = u32_at(bytes, 80);
    if pf_flags != EXPECTED_PF_FLAGS {
        return Err(err(format!(
            "像素格式 flags=0x{pf_flags:08X}，只支持 0x{EXPECTED_PF_FLAGS:08X}（未压缩 RGB + alpha）"
        )));
    }
    let fourcc = u32_at(bytes, 84);
    if fourcc != 0 {
        return Err(err(format!("dwFourCC=0x{fourcc:08X}：不支持压缩/块格式，只支持无 FourCC")));
    }
    let bits = u32_at(bytes, 88);
    if bits != 32 {
        return Err(err(format!("dwRGBBitCount={bits}，只支持 32")));
    }
    let r_mask = u32_at(bytes, 92);
    let g_mask = u32_at(bytes, 96);
    let b_mask = u32_at(bytes, 100);
    let a_mask = u32_at(bytes, 104);
    if [r_mask, g_mask, b_mask, a_mask] != [MASK_R, MASK_G, MASK_B, MASK_A] {
        return Err(err(format!(
            "掩码 R=0x{r_mask:08X} G=0x{g_mask:08X} B=0x{b_mask:08X} A=0x{a_mask:08X}，只支持标准 \
             R=0x{MASK_R:08X} G=0x{MASK_G:08X} B=0x{MASK_B:08X} A=0x{MASK_A:08X}（BGRA8 字节序）"
        )));
    }
    let caps = u32_at(bytes, 108);
    if caps & DDSCAPS_TEXTURE == 0 || caps & !SUPPORTED_CAPS != 0 {
        return Err(err(format!(
            "dwCaps=0x{caps:08X} 不支持（需含 TEXTURE，且只允许 COMPLEX|TEXTURE|MIPMAP）"
        )));
    }
    let caps2 = u32_at(bytes, 112);
    if caps2 != 0 {
        return Err(err(format!(
            "dwCaps2=0x{caps2:08X}：不支持立方体贴图 / 体纹理"
        )));
    }

    let pixel_bytes = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| err(format!("尺寸溢出：{width}×{height}×4")))?;
    if u64::from(pitch_or_linear) != pixel_bytes {
        return Err(err(format!(
            "dwPitchOrLinearSize={pitch_or_linear}，与 {width}×{height}×4={pixel_bytes} 不一致"
        )));
    }
    let expected_len = u64::try_from(DDS_HEADER_BYTES)
        .ok()
        .and_then(|h| h.checked_add(pixel_bytes))
        .ok_or_else(|| err("总长度溢出"))?;
    if expected_len != bytes.len() as u64 {
        return Err(err(format!(
            "数据长度不符：期望 {DDS_HEADER_BYTES}+{pixel_bytes}={expected_len}，实际 {}（截断或多出 mip/尾随字节都不接受）",
            bytes.len()
        )));
    }

    // 文件内为 B,G,R,A（小端 0xAARRGGBB），Surface 要 R,G,B,A；DDS 行本来就是 top-down。
    let src = &bytes[DDS_HEADER_BYTES..];
    let mut pixels = Vec::with_capacity(src.len());
    for px in src.chunks_exact(4) {
        pixels.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    Ok(Surface {
        width,
        height,
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造实测格式的合成 DDS（头字段照抄真实 ob20A_0.dds 的 64×64 样本）。
    fn synth(width: u32, height: u32) -> Vec<u8> {
        let mut b = vec![0u8; DDS_HEADER_BYTES];
        b[0..4].copy_from_slice(b"DDS ");
        b[4..8].copy_from_slice(&124u32.to_le_bytes());
        b[8..12].copy_from_slice(&0xA1007u32.to_le_bytes());
        b[12..16].copy_from_slice(&height.to_le_bytes());
        b[16..20].copy_from_slice(&width.to_le_bytes());
        b[20..24].copy_from_slice(&(width * height * 4).to_le_bytes());
        b[24..28].copy_from_slice(&0u32.to_le_bytes());
        b[28..32].copy_from_slice(&0u32.to_le_bytes());
        b[76..80].copy_from_slice(&32u32.to_le_bytes());
        b[80..84].copy_from_slice(&0x41u32.to_le_bytes());
        b[84..88].copy_from_slice(&0u32.to_le_bytes());
        b[88..92].copy_from_slice(&32u32.to_le_bytes());
        b[92..96].copy_from_slice(&MASK_R.to_le_bytes());
        b[96..100].copy_from_slice(&MASK_G.to_le_bytes());
        b[100..104].copy_from_slice(&MASK_B.to_le_bytes());
        b[104..108].copy_from_slice(&MASK_A.to_le_bytes());
        b[108..112].copy_from_slice(&0x401008u32.to_le_bytes());
        b
    }

    #[test]
    fn decodes_bgra8_to_rgba8_top_down() {
        let mut bytes = synth(2, 2);
        // 行 0：像素 0 = (B=1,G=2,R=3,A=4)，像素 1 = (B=5,G=6,R=7,A=8)
        // 行 1：像素 0 = (B=9,G=10,R=11,A=12)，像素 1 = (B=13,G=14,R=15,A=16)
        let raw: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        bytes.extend_from_slice(&raw);
        let s = decode_dds(&bytes).expect("合法合成 DDS 应解码");
        assert_eq!((s.width, s.height), (2, 2));
        assert_eq!(s.pixels.len(), 16);
        assert_eq!(s.pixel(0, 0), Some([3, 2, 1, 4]), "行 0 像素 0 = RGBA");
        assert_eq!(s.pixel(1, 0), Some([7, 6, 5, 8]), "行 0 像素 1");
        assert_eq!(s.pixel(0, 1), Some([11, 10, 9, 12]), "行 1 像素 0（top-down 不翻转）");
        assert_eq!(s.pixel(1, 1), Some([15, 14, 13, 16]), "行 1 像素 1");
    }

    #[test]
    fn rejects_short_and_bad_magic() {
        assert!(decode_dds(&[]).is_err());
        assert!(decode_dds(&vec![0u8; 127]).is_err());
        let mut b = synth(2, 2);
        b.extend_from_slice(&[0u8; 16]);
        assert!(decode_dds(&b).is_ok());
        b[0] = b'X';
        let e = decode_dds(&b).unwrap_err().to_string();
        assert!(e.contains("magic"), "{e}");
    }

    #[test]
    fn rejects_every_unsupported_header_variant() {
        let base = {
            let mut b = synth(2, 2);
            b.extend_from_slice(&[0u8; 16]);
            b
        };
        let check = |name: &str, off: usize, value: u32| {
            let mut b = base.clone();
            b[off..off + 4].copy_from_slice(&value.to_le_bytes());
            assert!(
                decode_dds(&b).is_err(),
                "{name}（offset {off} = 0x{value:08X}）必须拒绝"
            );
        };
        // 头部
        check("dwSize=123", 4, 123);
        check("dwFlags 缺 LINEARSIZE", 8, 0x21007);
        check("dwFlags 含 PITCH", 8, 0xA100F);
        check("height=0", 12, 0);
        check("width=0", 16, 0);
        check("linear size 偏小", 20, 15);
        check("dwDepth=2", 24, 2);
        check("mips=2", 28, 2);
        // 像素格式
        check("pf size=31", 76, 31);
        check("pf flags=RGB only（无 alpha）", 80, 0x40);
        check("pf flags 含 FOURCC", 80, 0x45);
        check("fourCC=DXT1", 84, u32::from_le_bytes(*b"DXT1"));
        check("fourCC=DXT5", 84, u32::from_le_bytes(*b"DXT5"));
        check("bits=24", 88, 24);
        check("bits=16", 88, 16);
        check("R mask 不同", 92, 0xF800);
        check("G mask 不同", 96, 0x07E0);
        check("B mask 不同", 100, 0x001F);
        check("A mask 缺", 104, 0);
        check("A mask 在低位", 104, 0x000000FF);
        // caps
        check("caps 无 TEXTURE", 108, 0x8);
        check("caps 含未支持位", 108, 0x401008 | 0x20);
        check("caps2 立方体", 112, 0x200);
        check("caps2 体积", 112, 0x200000);
    }

    #[test]
    fn rejects_truncated_and_overlong_pixel_data() {
        let mut b = synth(2, 2);
        b.extend_from_slice(&[0u8; 16]);
        let mut short = b.clone();
        short.pop();
        let e = decode_dds(&short).unwrap_err().to_string();
        assert!(e.contains("数据长度不符"), "{e}");
        let mut long = b.clone();
        long.push(0);
        assert!(decode_dds(&long).is_err(), "多 1 字节（尾随/mip）必须拒绝");
        // 头齐全但像素区只有 15 字节（len 143 < 128 + 16）
        assert!(decode_dds(&b[..DDS_HEADER_BYTES + 15]).is_err());
    }
}
