//! 资源加载编排：**只做拼装，不解析任何二进制字段**。
//!
//! 职责边界（`docs/14-模块职责边界.md` §2）：
//!
//! | 信息 | 谁解析 | 本模块怎么用 |
//! |---|---|---|
//! | 容器索引 / 分卷 / Z0 | `fmt-hub` | 只调 [`HubArchive`] |
//! | 文件名 → hash | `nametable` | 只调 [`nametable::filehash`] |
//! | T32 头（含 posX/posY/W/H） | `fmt-image` | 只读 [`fmt_image::Header`] |
//! | 像素解码 | `fmt-image` | 只调 [`fmt_image::Surface::decode`] |
//!
//! 所以本文件里**没有一处** `data[0x0C..]` 之类的偏移量，也没有 deflate 代码。

use std::path::{Path, PathBuf};

use fmt_hub::{data_dir, HubArchive};

/// 可能含贴图的容器（`docs/03` §1.3 实测）。
///
/// `pawwin.t32` 在 `gadat032.pak`（`docs/11` §6），但这里按列表搜索更稳：
/// 换语言版 / 换盘时容器号可能变，多开几个索引的代价只有几百 KiB。
pub const TEXTURE_PAKS: [u32; 5] = [30, 31, 32, 41, 42];

/// 一张已经解码好的贴图，连同它自己的绘制矩形。
///
/// `header` 是 `fmt-image` 给的**唯一真相**：UI 层不再重解 T32 头。
#[derive(Debug)]
pub struct LoadedTexture {
    /// 资源名（例如 `pawwin.t32`），仅用于日志
    pub name: String,
    /// 该贴图所在的容器号
    pub pak: u32,
    /// T32/TBM 头（含 `pos_x/pos_y/width/height`）
    pub header: fmt_image::Header,
    /// 解码后的 RGBA8 画布
    pub surface: fmt_image::Surface,
}

/// 资源加载过程中的错误（统一包装成字符串，桌面壳不需要细分）。
#[derive(Debug)]
pub enum LoadError {
    /// 资源目录里找不到这个文件名的哈希
    NotFound {
        /// 资源名
        name: String,
        /// 实际查找过的目录
        dir: PathBuf,
    },
    /// 容器/解码层面的错误
    Chain(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound { name, dir } => {
                write!(f, "在 {} 的任何容器里都找不到 {name}", dir.display())
            }
            Self::Chain(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// 按文件名（相对路径）加载一张贴图。
///
/// 链路：`nametable::filehash` → 扫 [`TEXTURE_PAKS`] → `fmt-hub` 读字节
/// → `fmt-image` 解码。**全程内存，不落任何散文件。**
pub fn load_texture(name: &str) -> Result<LoadedTexture, LoadError> {
    load_texture_from(&data_dir(), name)
}

/// 只在一个**指定容器**里找贴图。
///
/// UI 配置已经告诉了我们资源在哪个容器（`Adv.tbl` 的 `PATH` =
/// `dat\gadat032.pak+`），先精确找能省掉对其余 4 个索引的搜索；
/// 找不到时调用方通常会退回 [`load_texture_from`] 再扫一遍。
pub fn load_texture_from_pak(dir: &Path, pak: u32, name: &str) -> Result<LoadedTexture, LoadError> {
    // 容器可能不存在（精简安装）：这时按「没找到」处理，而不是报链错误
    if let Ok(archive) = HubArchive::open_lazy(dir, pak) {
        if let Some(t) = decode_from(&archive, pak, name)? {
            return Ok(t);
        }
    }
    Err(LoadError::NotFound {
        name: name.to_owned(),
        dir: dir.to_path_buf(),
    })
}

/// 同 [`load_texture`]，但指定资源目录（测试用）。
pub fn load_texture_from(dir: &Path, name: &str) -> Result<LoadedTexture, LoadError> {
    for pak in TEXTURE_PAKS {
        let Ok(archive) = HubArchive::open_lazy(dir, pak) else {
            continue;
        };
        if let Some(t) = decode_from(&archive, pak, name)? {
            return Ok(t);
        }
    }

    Err(LoadError::NotFound {
        name: name.to_owned(),
        dir: dir.to_path_buf(),
    })
}

/// 在一个已打开的容器里查名字并解码。
///
/// 返回 `Ok(None)` = 这个容器里没有这个名字（调用方继续找下一个）；
/// 返回 `Err` = 找到了但读不出/解不了（真错误，不该被当成「没找到」吞掉）。
fn decode_from(
    archive: &HubArchive,
    pak: u32,
    name: &str,
) -> Result<Option<LoadedTexture>, LoadError> {
    let hash = nametable::filehash(name);
    let Some(entry) = archive.find_by_hash(hash) else {
        return Ok(None);
    };

    let bytes = archive
        .read_all(entry)
        .map_err(|e| LoadError::Chain(format!("{name}（gadat{pak:03}）读取失败: {e}")))?;

    // 先判类型，再解码：错误信息能区分「不是贴图」与「贴图坏了」
    let kind = fmt_image::sniff(&bytes).ok_or_else(|| {
        LoadError::Chain(format!(
            "{name} 不是已知贴图（magic = {:02X?}）",
            &bytes[..4.min(bytes.len())]
        ))
    })?;

    // 头部与像素都由 fmt-image 负责；这里只读结果
    let header = fmt_image::Header::parse(&bytes)
        .map_err(|e| LoadError::Chain(format!("{name} 头部解析失败: {e}")))?;
    let surface = fmt_image::Surface::decode(&bytes)
        .map_err(|e| LoadError::Chain(format!("{name}（{kind:?}）解码失败: {e}")))?;

    Ok(Some(LoadedTexture {
        name: name.to_owned(),
        pak,
        header,
        surface,
    }))
}

/// 像素统计：透明/半透明/不透明各占多少。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlphaStats {
    /// 完全透明的像素数（alpha == 0）
    pub transparent: u64,
    /// 部分透明的像素数（0 < alpha < 255）
    pub partial: u64,
    /// 完全不透明的像素数（alpha == 255）
    pub opaque: u64,
    /// 总像素数
    pub total: u64,
}

impl AlphaStats {
    /// 统计一张 RGBA8 画布的 alpha 分布。
    pub fn of(surface: &fmt_image::Surface) -> Self {
        let mut stats = Self {
            transparent: 0,
            partial: 0,
            opaque: 0,
            total: 0,
        };
        for px in surface.pixels.chunks_exact(4) {
            stats.total += 1;
            match px[3] {
                0 => stats.transparent += 1,
                255 => stats.opaque += 1,
                _ => stats.partial += 1,
            }
        }
        stats
    }

    /// 非透明像素占比（`alpha > 0`），0.0–100.0。
    ///
    /// 这就是阶段 1 验收里那个「非透明像素 45.2%」的口径：
    /// 半透明也算「非透明」，因为它确实会被画出来。
    pub fn visible_percent(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        let visible = self.total - self.transparent;
        visible as f64 * 100.0 / self.total as f64
    }
}

/// 中文说明用的贴图类型名（`fmt_image::ImageKind` → `str`）。
pub fn kind_label(kind: fmt_image::ImageKind) -> &'static str {
    match kind {
        fmt_image::ImageKind::T32 => "T32 32bpp BGRA8888",
        fmt_image::ImageKind::T32_4444 => "4444 16bpp ARGB4444",
        fmt_image::ImageKind::T32_1555 => "1555 16bpp ARGB1555",
        fmt_image::ImageKind::Tbm => "TBM",
    }
}
