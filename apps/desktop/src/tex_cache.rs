//! 已解码贴图（[`fmt_image::Surface`]）的**有界 LRU 缓存**（docs/146）。
//!
//! # 为什么要有它
//!
//! `\RatShow` 换图、菜单 `.rat` 换屏时，每张被引用的贴图都会走一遍
//! `Assets::read_path` → `Header::parse` → `Surface::decode`。实测 debug 构建下
//! `pveff00.t32`（0.49 MB 源、960×128 RGBA）单张解码 ≈ 29 ms；而它被
//! `pvscr00..03.rat` 四张 `.rat` **共用**，`paiwin.t32` 被 `paiscrNN.rat` 共用。
//! 每次换 `rat_id` 都重新解码同一张图，就是效果刚开始那一下的同步尖峰。
//!
//! 这里缓存的是**纯 CPU 的解码结果**（`Arc<CachedImage>`，包含 `Arc<Surface>`
//! 与头里的 width/height/priority/additive/origin）。命中时完全不再
//! `read_path`、不再 `Header::parse`、不再 `Surface::decode`。
//!
//! docs/160 起，`.rat` / title 的 GPU 上传点改走 `Renderer::upload_cached`：
//! GPU 纹理按同一贴图名共享并带引用计数，命中时只剩一次 map 查找 + refs + 1。
//! docs/163 起 GPU 侧升级为**常驻 LRU**（缓存自持 1 份引用：场景释放后贴图仍常驻可命中，
//! 只在 LRU 淘汰 / `clear_cached_textures` / `Renderer` 析构时才真删；默认 256 条 / 64 MiB）。
//! 其余上传点（`adv/menu`、`rewind_dialog`、`param_win::load_bar`、`auto_layer` / `page_cursor`
//! 的 `.tan` 帧、`.tan` 帧表、title 光标本体 / ALBUM 放大图、ADV 背景 / 立绘 / 名条 /
//! 小头像 / 按钮 / 选项框 / 字幕遮罩）也一并接入（见 docs/163 §2）。
//!
//! # 所有权：本缓存**不持有任何 GPU 句柄**（GPU 常驻缓存在 `Renderer` 内，docs/160 / docs/163）
//!
//! * [`CachedImage`] 里没有 `TextureId`，本缓存与 `rt-gfx` 的纹理表没有字段耦合。
//! * `rat_layer::load_texture` / `title::load::load_one` / `load_t32_with_header`
//!   调 `renderer.upload_cached(name, &surface)`：`Renderer` 的表
//!   `key → (TextureId, refs)` 在命中时返回同一个 `TextureId` 并 refs +1；
//!   GPU 表的生命周期完全在 `Renderer` 内（`Renderer` 析构时随 `textures` 释放）。
//! * 每个 `RatScene`（以及 `title::load::LoadedScene` / `AlbumBar`）照旧**自己**
//!   记下自己那次 `upload_cached` 的句柄，并在 `drain_textures()` /
//!   `collect_texture_ids()` → `free_texture(id)` 时释放**自己那一份**；
//!   `free_texture` 只减场景自持的那一份：减到 1（只剩缓存自持）时 GPU 贴图与
//!   `TextureId` 都保留，条目继续常驻可命中；只有 LRU 淘汰 / 清空 / `Renderer` 析构才真删。
//! * [`clear`] 只清本缓存的 CPU 像素，**不**碰 `Renderer` 的 GPU 常驻缓存：
//!   后者归各场景的 `free_texture` 引用计数与 `Renderer::clear_cached_textures`
//!   （在场景都已 drain 的 teardown 时机由持有 `Renderer` 的调用方触发）管，不能由 CPU 缓存
//!   单方面释放。本模块拿不到 `Renderer`，所以 `clear()` 不会也不能清 GPU 侧。
//! * 本缓存淘汰（`Arc` 引用计数归零）只会丢掉 CPU 像素，不会碰任何仍在使用的
//!   GPU 贴图；GPU 常驻缓存的淘汰 / 清空也只删 GPU 句柄，不回写本缓存。
//! * 若调用方在缓存淘汰后仍持有 `Arc<CachedImage>`（例如正在 `upload`），
//!   `Arc` 会把它保活到最后一个持有者释放 —— 不存在悬空引用。
//!
//! 这是相对原版的**工程差异**（原版没有这层缓存）：原版每个 `CGOBJ` 自己持有
//! 解码后的贴图对象、`CloseGObj` 才释放；我们用「独立上传 + 共享 CPU 解码结果」
//! 达到同样的重复解码消除（docs/146）；docs/160 再把「仍在使用的同 key GPU 贴图」
//! 也共享起来（引用计数），docs/163 再把「无人使用的同 key GPU 贴图」常驻到有界 LRU 里；
//! 原版无此共享（每个 `CGTexObj` 各自一份纹理）。像素内容不变、绘制结果不变。
//!
//! # 边界
//!
//! * 条数上限 [`DEFAULT_MAX_ENTRIES`]=256、字节上限 [`DEFAULT_MAX_BYTES`]=64 MiB；
//!   按最近使用时间（LRU）淘汰。单张就超过字节上限的图不缓存（照常返回）。
//!   （docs/170：旧默认 64 条 < 一张地图 4 块的 76 个贴图名（`open` 实际登记 150 个图头），
//!   bench 到 BLOCK4 就 `evictions=11`、把本图块挤掉重解；条数上限提到 256 后整图 76 张 + 常见
//!   共享（title/ADV 用过的贴图）都常驻，**字节上限不变**所以最坏内存不增。）
//! * 只缓存**成功**解码的结果；读不到 / 解不开的错误不缓存（每次仍报错）。
//! * 键是贴图名的 ASCII 小写（`PVEFF00.T32` 与 `pveff00.t32` 同一项）。
//! * 进程级单例由 [`decode_image`] 使用；[`DecodedTextureCache`] 本身是普通
//!   结构体，可在测试里独立构造（不碰全局状态）。[`clear`] 在 `release_gpu`
//!   时清空进程级缓存（真正释放 CPU 像素）。
//! * GPU key（[`gpu_cache_key`]）与 CPU key 同一规则（小写贴图名 + 非默认解码选项后缀）；
//!   `.tan` 多帧的 GPU key 是 `小写名字#tan{帧号}`（[`tan_frame_gpu_key`]），与嵌入首帧的
//!   按名 key 不冲突，也保证同场景里每一帧句柄互不相同、每次 acquire 恰好配一次 release。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::assets_source::Assets;

/// 默认最多缓存多少张贴图。
pub(crate) const DEFAULT_MAX_ENTRIES: usize = 256;

/// 默认最多缓存多少字节的 RGBA 像素（64 MiB）。
pub(crate) const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;

/// 一张已解码贴图 + 它头里的元数据（全部来自 `fmt_image::Header` / `Surface`）。
#[derive(Debug)]
pub(crate) struct CachedImage {
    /// 统一 RGBA8 像素（与 `renderer.upload` 的入参同型）。
    pub surface: Arc<fmt_image::Surface>,
    /// 画布宽（= `surface.width`，= 头 `+0x14`）。
    pub width: u32,
    /// 画布高（= `surface.height`，= 头 `+0x18`）。
    pub height: u32,
    /// 头 `+0x08` 的优先级（title 的 `TextureInfo` 诊断/排序用）。
    pub priority: u32,
    /// 头 `+0x04` 的 `status & 2`：是否加法混合。
    pub additive: bool,
    /// 头 `+0x0C/+0x10` 的 `(pos_x, pos_y)`。rat 只对 `.t32` 取它作 origin；
    /// title 的 `decode_origin_for_rat` 原本对每张贴图都读这两个字节。
    pub origin: (i32, i32),
    /// 头里的 magic 种类（`place.rs` 的 `PlaceImage::kind` / `portrait.rs` 的自校验用）。
    pub kind: fmt_image::ImageKind,
    /// 头里的分块数（`place.rs` 的「实测 47/47 全是 1 块」自校验用）。
    pub parts: u32,
}

/// 解码失败的三类原因（docs/154）。
///
/// [`decode_image`] / [`decode_image_into`] 仍把它们压成与 docs/146 逐字一致的
/// `String`；需要区分「容器里没有（`NoAsset`）」与「解不开（`Decode`）」的调用方
/// （`bg` / `place` / `face` / `portrait`）用 `*_detailed` 变体直接匹配。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DecodeFailure {
    /// `Assets::read_path` 失败：容器里取不到这条。
    Read(String),
    /// `fmt_image::Header::parse` 失败。
    Header(String),
    /// `fmt_image::Surface::decode(_with)` 失败。
    Pixels(String),
}

impl DecodeFailure {
    /// docs/146 的两处旧错误文案（逐字）。
    pub(crate) fn message(&self) -> String {
        match self {
            Self::Read(e) => format!("容器里找不到它（{e}）"),
            Self::Header(e) => format!("头解析失败：{e}"),
            Self::Pixels(e) => format!("像素解码失败：{e}"),
        }
    }
}

/// 缓存命中统计（诊断 / 测试 / 基准用）。
#[allow(dead_code, reason = "诊断/测试接口：无 GPU 的命中/未命中/淘汰计数")]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CacheStats {
    /// 当前缓存条数。
    pub entries: usize,
    /// 当前缓存像素字节数。
    pub bytes: usize,
    /// 命中次数（含全局单例的全部调用）。
    pub hits: u64,
    /// 未命中次数（真正走了 `read_path + decode`）。
    pub misses: u64,
    /// 被淘汰（条数 / 字节上限 / clear 之外）的条数。
    pub evictions: u64,
}

#[derive(Debug)]
struct Entry {
    image: Arc<CachedImage>,
    bytes: usize,
    /// 逻辑时钟：越大越近被用过。
    last_used: u64,
}

/// 有界 LRU 的已解码贴图缓存（不碰 GPU）。
#[derive(Debug)]
pub(crate) struct DecodedTextureCache {
    entries: HashMap<String, Entry>,
    max_entries: usize,
    max_bytes: usize,
    bytes: usize,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl DecodedTextureCache {
    /// 默认上限（64 条 / 64 MiB）。
    pub(crate) fn with_defaults() -> Self {
        Self::new(DEFAULT_MAX_ENTRIES, DEFAULT_MAX_BYTES)
    }

    /// 自定上限（测试用；`max_entries == 0` 或 `max_bytes == 0` 等价于关闭缓存）。
    pub(crate) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            max_entries,
            max_bytes,
            bytes: 0,
            clock: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// 只看一眼（**不算命中、不更新 LRU**）——给「刚解码完，顺手取 origin」用。
    pub(crate) fn peek(&self, key: &str) -> Option<Arc<CachedImage>> {
        self.entries.get(key).map(|e| Arc::clone(&e.image))
    }

    /// 查缓存（命中会更新 LRU 并累加 `hits`）。
    fn get(&mut self, key: &str) -> Option<Arc<CachedImage>> {
        let clock = self.clock;
        let entry = self.entries.get_mut(key)?;
        entry.last_used = clock;
        let image = Arc::clone(&entry.image);
        self.clock = clock.wrapping_add(1);
        self.hits += 1;
        Some(image)
    }

    /// 放入一项。超过条数 / 字节上限时按 LRU 淘汰直到回到界内。
    ///
    /// 返回缓存里的那份 `Arc`（若单张就超过字节上限或上限为 0，则**不缓存**，
    /// 直接返回传入的 `image`）。
    pub(crate) fn insert(&mut self, key: &str, image: Arc<CachedImage>) -> Arc<CachedImage> {
        let key = key.to_ascii_lowercase();
        let bytes = image.surface.pixels.len();
        // 先移除同键旧项（避免重复计字节 / 旧项继续占位）
        if let Some(old) = self.entries.remove(&key) {
            self.bytes -= old.bytes;
        }
        if self.max_entries == 0 || self.max_bytes == 0 || bytes > self.max_bytes {
            return image;
        }
        let clock = self.clock;
        self.clock = clock.wrapping_add(1);
        self.entries.insert(
            key,
            Entry {
                image: Arc::clone(&image),
                bytes,
                last_used: clock,
            },
        );
        self.bytes += bytes;
        // LRU 淘汰（条数或字节超限）。刚插入项的 last_used 是最大的，
        // 不会被自己淘汰（除非上限为 0，上面已提前返回）。
        while self.entries.len() > self.max_entries || self.bytes > self.max_bytes {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            let Some(victim) = victim else { break };
            if let Some(removed) = self.entries.remove(&victim) {
                self.bytes -= removed.bytes;
                self.evictions += 1;
            }
        }
        image
    }

    /// 取或解码：命中原样返回 `Arc`（`Arc::ptr_eq` 为真）；未命中才调 `decode`。
    ///
    /// `decode` 只在未命中时调用一次；它返回 `Err` 时既不缓存也不改 `bytes`。
    pub(crate) fn get_or_insert_with<E>(
        &mut self,
        key: &str,
        decode: impl FnOnce() -> Result<Arc<CachedImage>, E>,
    ) -> Result<Arc<CachedImage>, E> {
        let key = key.to_ascii_lowercase();
        if let Some(hit) = self.get(&key) {
            return Ok(hit);
        }
        self.misses += 1;
        let image = decode()?;
        Ok(self.insert(&key, image))
    }

    /// 清空条目（释放 CPU 像素）。统计计数保留（诊断用），下次查询从 0 条开始。
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    /// docs/170：调整条数 / 字节上限，并立即按 LRU 淘汰到界内（返回本次淘汰条数）。
    ///
    /// 与 [`rt_gfx::UploadCache::set_limits`] 同一语义（供 bench / 需要的调用方把窗口
    /// 调大或恢复；默认值已经能容纳整张地图）。`max_entries == 0` 或 `max_bytes == 0`
    /// 等价于关闭缓存（全部淘汰）。
    pub(crate) fn set_limits(&mut self, max_entries: usize, max_bytes: usize) -> usize {
        self.max_entries = max_entries;
        self.max_bytes = max_bytes;
        let mut evicted = 0usize;
        while self.entries.len() > self.max_entries || self.bytes > self.max_bytes {
            let victim = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            let Some(victim) = victim else { break };
            if let Some(removed) = self.entries.remove(&victim) {
                self.bytes -= removed.bytes;
                self.evictions += 1;
                evicted += 1;
            }
        }
        evicted
    }

    /// 当前条数。
    #[allow(dead_code, reason = "诊断/测试接口")]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// 当前像素字节数。
    #[allow(dead_code, reason = "诊断/测试接口")]
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    /// 快照统计。
    #[allow(dead_code, reason = "诊断/测试接口")]
    pub(crate) fn stats(&self) -> CacheStats {
        CacheStats {
            entries: self.entries.len(),
            bytes: self.bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }
}

/// 缓存键：默认选项沿用 docs/146 的「贴图名 ASCII 小写」；
/// 显式非默认选项（如 `bg`/`place` 的 `Rgb555`）加后缀，避免与默认解码结果串像素。
fn cache_key(name: &str, options: fmt_image::DecodeOptions) -> String {
    let lower = name.to_ascii_lowercase();
    if options == fmt_image::DecodeOptions::default() {
        lower
    } else {
        format!("{lower}#tbm16={:?}", options.tbm16)
    }
}

/// GPU 常驻缓存（`Renderer::upload_cached`）的 key：与 [`cache_key`] **同一规则** ——
/// 贴图名 ASCII 小写；默认 `DecodeOptions` 就是小写名；显式非默认选项加
/// `#tbm16=…` 后缀。GPU 与 CPU 两层共用这套 key，`name#tbm16=Rgb555` 不会与默认解码
/// 共用同一张 GPU 贴图（docs/160 §7.4 / docs/163）。
pub(crate) fn gpu_cache_key(name: &str, options: fmt_image::DecodeOptions) -> String {
    cache_key(name, options)
}

/// `.tan` 多帧动画第 `frame` 帧的 GPU 缓存 key：`小写名字#tan{帧号}`（docs/163）。
///
/// 同一个 `.tan` 的每帧像素不同，不能只用贴图名；嵌入首帧走的是按名 key（`name`），
/// 所以帧 key 必须与它、以及同名字的其他资源都不碰撞。`#tan{i}` 后缀对真实文件名不可能
/// 出现，因此「场景的 `ids` / 变体 id」与「`tan_anims` 帧 id」永远是不同句柄，
/// `collect_texture_ids` 的去重不会吞掉任何一次 acquire。
pub(crate) fn tan_frame_gpu_key(name: &str, frame: usize) -> String {
    format!("{}#tan{}", name.to_ascii_lowercase(), frame)
}

/// 从 `*Image::full_path`（`dat\\gadatNNN.pak+<entry>`）里取容器内条目名，作为 GPU key 的
/// 贴图名部分（docs/163）。没有 `+` 时原样返回。`bg` / `place` / `face` / `portrait`
/// 的解码结果结构只存 `full_path`，用条目名（而不是整条带容器号的路径）才能与
/// `tex_cache` 的 CPU key / 其它按名字上传的调用方共用同一张 GPU 贴图。
pub(crate) fn entry_name_from_full_path(full_path: &str) -> &str {
    full_path
        .rsplit_once('+')
        .map(|(_, entry)| entry)
        .unwrap_or(full_path)
}

/// 只解码「已经在内存里的字节」：`Header::parse + Surface::decode(_with)`（**不经缓存**）。
fn decode_bytes_uncached_with(
    bytes: &[u8],
    options: fmt_image::DecodeOptions,
) -> Result<CachedImage, DecodeFailure> {
    let header =
        fmt_image::Header::parse(bytes).map_err(|e| DecodeFailure::Header(format!("{e}")))?;
    let surface = if options == fmt_image::DecodeOptions::default() {
        fmt_image::Surface::decode(&bytes)
    } else {
        fmt_image::Surface::decode_with(&bytes, options)
    }
    .map_err(|e| DecodeFailure::Pixels(format!("{e}")))?;
    Ok(CachedImage {
        width: header.width,
        height: header.height,
        priority: header.priority,
        additive: header.is_additive(),
        origin: (header.pos_x, header.pos_y),
        kind: header.kind,
        parts: header.parts,
        surface: Arc::new(surface),
    })
}

/// 真正走 `read_path + Header::parse + Surface::decode` 的那一半（**不经缓存**）。
fn decode_uncached_with(
    assets: &Assets,
    name: &str,
    options: fmt_image::DecodeOptions,
) -> Result<CachedImage, DecodeFailure> {
    let bytes = assets.read_path(name).map_err(DecodeFailure::Read)?;
    decode_bytes_uncached_with(&bytes, options)
}

/// 在**指定缓存**上做「解码结果缓存」（不碰全局单例；测试 / 基准可独立构造）。
///
/// 失败仍是 `String`，与 docs/146 的旧文案逐字一致。
pub(crate) fn decode_image_into(
    cache: &mut DecodedTextureCache,
    assets: &Assets,
    name: &str,
) -> Result<Arc<CachedImage>, String> {
    decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    )
    .map_err(|e| e.message())
}

/// 同 [`decode_image_into`]，但保留失败的三类原因，并可指定解码选项（docs/154）。
pub(crate) fn decode_image_into_detailed(
    cache: &mut DecodedTextureCache,
    assets: &Assets,
    name: &str,
    options: fmt_image::DecodeOptions,
) -> Result<Arc<CachedImage>, DecodeFailure> {
    let key = cache_key(name, options);
    cache.get_or_insert_with(&key, || {
        decode_uncached_with(assets, name, options).map(Arc::new)
    })
}

fn global() -> &'static Mutex<DecodedTextureCache> {
    static GLOBAL: OnceLock<Mutex<DecodedTextureCache>> = OnceLock::new();
    GLOBAL.get_or_init(|| Mutex::new(DecodedTextureCache::with_defaults()))
}

fn lock_global() -> MutexGuard<'static, DecodedTextureCache> {
    // 缓存内容永远自洽（只读 map 操作），poison 不应传染给渲染线程。
    global().lock().unwrap_or_else(|e| e.into_inner())
}

/// 进程级缓存上的「读一张贴图并解码（命中则零 IO）」。生产路径用这一条。
pub(crate) fn decode_image(assets: &Assets, name: &str) -> Result<Arc<CachedImage>, String> {
    decode_image_detailed(assets, name, fmt_image::DecodeOptions::default())
        .map_err(|e| e.message())
}

/// 同 [`decode_image`]，但保留失败原因并可指定解码选项（docs/154）。
///
/// `bg` / `place` 用 `DecodeOptions::with_tbm16(Tbm16Layout::Rgb555)`；
/// `face` / `portrait` 需要把 `Read` 报成 `*Missing::NoAsset`、其余报 `Decode`。
pub(crate) fn decode_image_detailed(
    assets: &Assets,
    name: &str,
    options: fmt_image::DecodeOptions,
) -> Result<Arc<CachedImage>, DecodeFailure> {
    let mut cache = lock_global();
    decode_image_into_detailed(&mut cache, assets, name, options)
}

/// 只查进程级缓存（不算命中、不触发解码）。给 title 取 origin 用。
pub(crate) fn peek(name: &str) -> Option<Arc<CachedImage>> {
    lock_global().peek(&name.to_ascii_lowercase())
}

/// 进程级缓存快照（诊断 / 测试）。
#[allow(dead_code, reason = "诊断/测试接口")]
pub(crate) fn stats() -> CacheStats {
    lock_global().stats()
}

/// 在进程级缓存的锁内执行 `f`（调用方需要把「取图」与后续步骤放进同一次加锁时用）。
pub(crate) fn with_cache<R>(f: impl FnOnce(&mut DecodedTextureCache) -> R) -> R {
    let mut cache = lock_global();
    f(&mut cache)
}

/// 清空进程级缓存（`release_gpu` / 退出时调）。
pub(crate) fn clear() {
    lock_global().clear();
}

/// docs/170：调整进程级 CPU 解码缓存的上限（立即按 LRU 淘汰到界内；返回本次淘汰条数）。
/// `release_gpu` 仍照旧 [`clear`]；默认值 [`DEFAULT_MAX_ENTRIES`] / [`DEFAULT_MAX_BYTES`]。
#[allow(dead_code, reason = "docs/170：可按需调整上限的 API（bench/测试用；生产用默认值）")]
pub(crate) fn set_limits(max_entries: usize, max_bytes: usize) -> usize {
    lock_global().set_limits(max_entries, max_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(width: u32, height: u32) -> Arc<CachedImage> {
        Arc::new(CachedImage {
            surface: Arc::new(fmt_image::Surface {
                width,
                height,
                pixels: vec![0u8; (width * height * 4) as usize],
            }),
            width,
            height,
            priority: 0,
            additive: false,
            origin: (0, 0),
            kind: fmt_image::ImageKind::T32,
            parts: 1,
        })
    }

    /// 纯逻辑：同键二次解码只调一次 decoder，且拿到同一个 `Arc`。
    #[test]
    fn same_key_decodes_once_and_returns_same_arc() {
        let mut cache = DecodedTextureCache::with_defaults();
        let mut calls = 0u32;
        let a = cache
            .get_or_insert_with("pveff00.t32", || -> Result<Arc<CachedImage>, String> {
                calls += 1;
                Ok(fake(4, 4))
            })
            .unwrap();
        let b = cache
            .get_or_insert_with("pveff00.t32", || -> Result<Arc<CachedImage>, String> {
                calls += 1;
                Ok(fake(4, 4))
            })
            .unwrap();
        assert!(Arc::ptr_eq(&a, &b), "二次解码必须返回缓存里同一个 Arc");
        assert_eq!(calls, 1, "decoder 只能被调用一次");
        let s = cache.stats();
        assert_eq!((s.misses, s.hits, s.entries), (1, 1, 1));
        assert_eq!(s.bytes, 4 * 4 * 4);
    }

    /// 键按 ASCII 小写归一：大小写不同的名字命中同一项。
    #[test]
    fn key_is_case_insensitive() {
        let mut cache = DecodedTextureCache::with_defaults();
        let a = cache
            .get_or_insert_with("PVEFF00.T32", || Ok::<_, String>(fake(2, 2)))
            .unwrap();
        let b = cache
            .get_or_insert_with("pveff00.t32", || Ok::<_, String>(fake(2, 2)))
            .unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(cache.stats().misses, 1);
    }

    /// 不同键各自解码，不互串。
    #[test]
    fn different_keys_decode_separately() {
        let mut cache = DecodedTextureCache::with_defaults();
        let a = cache
            .get_or_insert_with("pveff00.t32", || Ok::<_, String>(fake(4, 4)))
            .unwrap();
        let b = cache
            .get_or_insert_with("paiwin.t32", || Ok::<_, String>(fake(8, 2)))
            .unwrap();
        assert!(!Arc::ptr_eq(&a, &b));
        assert_eq!((a.width, a.height), (4, 4));
        assert_eq!((b.width, b.height), (8, 2));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.bytes(), 4 * 4 * 4 + 8 * 2 * 4);
    }

    /// LRU：条数上限满后淘汰**最久未用**的；被淘汰的 `Arc` 仍被持有者保活。
    #[test]
    fn lru_evicts_least_recently_used_and_holder_keeps_surface_alive() {
        let mut cache = DecodedTextureCache::new(2, usize::MAX);
        let a = cache.insert("a.t32", fake(2, 2));
        let b = cache.insert("b.t32", fake(2, 2));
        assert!(Arc::ptr_eq(&cache.peek("a.t32").unwrap(), &a));
        // 访问 a ⇒ a 变成最近使用；再插 c 应淘汰 b。
        let a_again = cache
            .get_or_insert_with("a.t32", || Ok::<_, String>(fake(2, 2)))
            .unwrap();
        assert!(Arc::ptr_eq(&a, &a_again));
        let c = cache.insert("c.t32", fake(2, 2));
        assert!(cache.peek("b.t32").is_none(), "b 最久未用，必须被淘汰");
        assert!(cache.peek("a.t32").is_some() && cache.peek("c.t32").is_some());
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.stats().evictions, 1);
        // 淘汰只丢缓存持有的那份 Arc：调用方手里的 b 仍然完整可用。
        assert_eq!((b.width, b.height), (2, 2));
        assert_eq!(b.surface.pixels.len(), 16);
        assert!(Arc::ptr_eq(&cache.peek("c.t32").unwrap(), &c));
    }

    /// 字节上限：按 LRU 淘汰，`bytes` 计数始终等于缓存内实际像素字节和。
    #[test]
    fn byte_budget_evicts_and_accounting_stays_exact() {
        let one = 4 * 4 * 4; // 64 字节
        let mut cache = DecodedTextureCache::new(64, one * 2);
        let a = cache.insert("a", fake(4, 4));
        let _b = cache.insert("b", fake(4, 4));
        assert_eq!(cache.bytes(), one * 2);
        let _c = cache.insert("c", fake(4, 4));
        assert!(cache.peek("a").is_none(), "最旧的 a 被字节预算淘汰");
        assert!(cache.peek("b").is_some() && cache.peek("c").is_some());
        assert_eq!(cache.bytes(), one * 2);
        assert_eq!(cache.stats().evictions, 1);
        assert_eq!(a.surface.pixels.len(), one, "被淘汰的 Arc 依然有效");
    }

    /// 单张就超过字节上限的图不缓存（不淘汰别人、不把预算撑破），照常返回。
    #[test]
    fn oversized_image_is_not_cached() {
        let mut cache = DecodedTextureCache::new(64, 100);
        let big = cache.insert("big", fake(16, 16)); // 1024 字节 > 100
        assert_eq!(big.surface.pixels.len(), 1024);
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.bytes(), 0);
        let mut calls = 0u32;
        let _ = cache
            .get_or_insert_with("big", || -> Result<Arc<CachedImage>, String> {
                calls += 1;
                Ok(fake(16, 16))
            })
            .unwrap();
        let _ = cache
            .get_or_insert_with("big", || -> Result<Arc<CachedImage>, String> {
                calls += 1;
                Ok(fake(16, 16))
            })
            .unwrap();
        assert_eq!(calls, 2, "超限图每次都得重解，不能被缓存");
        assert_eq!(cache.stats().hits, 0);
        assert_eq!(cache.stats().misses, 2);
    }

    /// 上限 0 = 关闭缓存（变异用）：每次都调 decoder，不保留条目。
    #[test]
    fn zero_capacity_is_a_passthrough() {
        let mut cache = DecodedTextureCache::new(0, 0);
        let mut calls = 0u32;
        for _ in 0..2 {
            let _ = cache
                .get_or_insert_with("pveff00.t32", || -> Result<Arc<CachedImage>, String> {
                    calls += 1;
                    Ok(fake(2, 2))
                })
                .unwrap();
        }
        assert_eq!(calls, 2);
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.stats().hits, 0);
        assert_eq!(cache.stats().misses, 2);
    }

    /// 错误不缓存：同一坏名字连调两次，decoder 两次都跑。
    #[test]
    fn errors_are_not_cached() {
        let mut cache = DecodedTextureCache::with_defaults();
        let mut calls = 0u32;
        for _ in 0..2 {
            let r: Result<Arc<CachedImage>, &'static str> =
                cache.get_or_insert_with("missing.t32", || {
                    calls += 1;
                    Err("容器里找不到它")
                });
            assert!(r.is_err());
        }
        assert_eq!(calls, 2);
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.stats().hits, 0);
        assert_eq!(cache.stats().misses, 2);
    }

    /// 同键重复 insert 覆盖旧项，字节不重复计。
    #[test]
    fn reinserting_same_key_replaces_and_accounts_bytes_once() {
        let mut cache = DecodedTextureCache::with_defaults();
        let a = cache.insert("x", fake(2, 2));
        let b = cache.insert("x", fake(4, 4));
        assert!(!Arc::ptr_eq(&a, &b));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.bytes(), 4 * 4 * 4);
        assert!(Arc::ptr_eq(&cache.peek("x").unwrap(), &b));
    }

    /// clear 丢条目、保留统计；下次重新解码。
    #[test]
    fn clear_drops_entries_and_next_lookup_decodes_again() {
        let mut cache = DecodedTextureCache::with_defaults();
        let a = cache.insert("a", fake(2, 2));
        cache.clear();
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.bytes(), 0);
        let mut calls = 0u32;
        let b = cache
            .get_or_insert_with("a", || -> Result<Arc<CachedImage>, String> {
                calls += 1;
                Ok(fake(2, 2))
            })
            .unwrap();
        assert_eq!(calls, 1);
        assert!(!Arc::ptr_eq(&a, &b));
        assert_eq!(a.surface.pixels.len(), 16, "clear 前拿到的 Arc 依然有效");
    }

    fn real_assets() -> Option<Assets> {
        if !fmt_hub::data_dir().is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// 真资产：`pveff00.t32`（pvscr00..03 共用）用独立缓存解两次，第二次命中同一 Arc。
    #[test]
    fn real_pveff00_second_decode_hits_cache_and_keeps_pixels() {
        let Some(assets) = real_assets() else { return };
        let mut cache = DecodedTextureCache::with_defaults();
        let a = decode_image_into(&mut cache, &assets, "pveff00.t32").expect("pveff00 应能解码");
        assert_eq!((a.width, a.height), (960, 128));
        assert_eq!(a.surface.width, 960);
        assert_eq!(a.surface.pixels.len(), 960 * 128 * 4);
        let s1 = cache.stats();
        // 大小写不同也命中同一项（原版资源名大小写不敏感）。
        let b = decode_image_into(&mut cache, &assets, "PVEFF00.T32").expect("大小写变体同样命中");
        assert!(Arc::ptr_eq(&a, &b), "第二张共用 pveff00 的 .rat 必须命中缓存");
        assert!(Arc::ptr_eq(&a.surface, &b.surface));
        let s2 = cache.stats();
        assert_eq!(s2.hits, s1.hits + 1, "命中计数 +1");
        assert_eq!(s2.misses, s1.misses, "不得再走 read+decode");
        assert_eq!(s2.entries, 1);
    }

    /// 真资产：不同贴图各自正确（尺寸/像素/加色位来自各自的头）。
    #[test]
    fn real_different_textures_are_distinct_and_correct() {
        let Some(assets) = real_assets() else { return };
        let mut cache = DecodedTextureCache::with_defaults();
        let eff = decode_image_into(&mut cache, &assets, "pveff00.t32").expect("pveff00");
        let base = decode_image_into(&mut cache, &assets, "ptbase.tbm").expect("ptbase.tbm");
        assert!(!Arc::ptr_eq(&eff, &base));
        assert_eq!((eff.width, eff.height), (960, 128));
        assert_eq!((base.width, base.height), (640, 480));
        assert_eq!(base.surface.pixels.len(), 640 * 480 * 4);
        assert_eq!(cache.len(), 2);
        // 再查一次 pveff00 仍是原来那份
        let eff2 = decode_image_into(&mut cache, &assets, "pveff00.t32").expect("pveff00 again");
        assert!(Arc::ptr_eq(&eff, &eff2));
        // 元数据与直接读头一致（Header::parse 与 Surface::decode 各自的宽高相同）
        let raw = assets.read_path("pveff00.t32").expect("raw");
        let header = fmt_image::Header::parse(&raw).expect("header");
        assert_eq!(eff.priority, header.priority);
        assert_eq!(eff.additive, header.is_additive());
        assert_eq!(eff.origin, (header.pos_x, header.pos_y));
    }

    /// 真资产：坏名字返回 Err（且不进缓存），不会 panic。
    #[test]
    fn real_missing_texture_is_an_error_not_cached() {
        let Some(assets) = real_assets() else { return };
        let mut cache = DecodedTextureCache::with_defaults();
        let r = decode_image_into(&mut cache, &assets, "__no_such_texture__.t32");
        assert!(r.is_err());
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.stats().misses, 1);
    }

    /// docs/154：`DecodeFailure` 的旧文案逐字保留；三类原因可区分。
    #[test]
    fn decode_failure_variants_keep_the_old_wording() {
        let read = DecodeFailure::Read("gone".into());
        let header = DecodeFailure::Header("bad header".into());
        let pixels = DecodeFailure::Pixels("bad pixels".into());
        assert_eq!(read.message(), "容器里找不到它（gone）");
        assert_eq!(header.message(), "头解析失败：bad header");
        assert_eq!(pixels.message(), "像素解码失败：bad pixels");
    }

    /// docs/154：`*_detailed` 把「容器里没有」保留成 `Read`（调用方据此报 `NoAsset`），
    /// 而不是压成字符串；失败不进缓存。
    #[test]
    fn real_detailed_missing_texture_is_read_failure_and_not_cached() {
        let Some(assets) = real_assets() else { return };
        let mut cache = DecodedTextureCache::with_defaults();
        let r = decode_image_into_detailed(
            &mut cache,
            &assets,
            "__no_such_texture__.t32",
            fmt_image::DecodeOptions::default(),
        );
        assert!(
            matches!(r, Err(DecodeFailure::Read(_))),
            "容器里没有必须报 Read（bg/place/face/portrait 靠它区分 NoAsset），实际 {r:?}"
        );
        assert_eq!(cache.len(), 0);
        assert_eq!(cache.stats().misses, 1);
        // 旧的字符串入口文案不变（docs/146）
        let old = decode_image_into(&mut cache, &assets, "__no_such_texture__.t32").unwrap_err();
        assert!(old.starts_with("容器里找不到它（"), "旧文案被改了：{old}");
    }

    /// docs/154：显式 `Rgb555` 选项进缓存键 —— 命中同一项、按该选项解码、
    /// 与默认选项解出的同名贴图不串像素。
    #[test]
    fn real_explicit_rgb555_option_is_a_separate_cache_entry_and_honored() {
        let Some(assets) = real_assets() else { return };
        let mut cache = DecodedTextureCache::with_defaults();
        let rgb = fmt_image::DecodeOptions::with_tbm16(fmt_image::Tbm16Layout::Rgb555);
        let a = decode_image_into_detailed(&mut cache, &assets, "pjbk005i.tbm", rgb)
            .expect("pjbk005i.tbm 应能解码");
        let s1 = cache.stats();
        let b = decode_image_into_detailed(&mut cache, &assets, "PJBK005I.TBM", rgb)
            .expect("大小写变体同样命中");
        let s2 = cache.stats();
        assert!(Arc::ptr_eq(&a, &b), "同一选项下第二次必须命中同一个 Arc");
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1));
        assert_eq!(s2.misses, s1.misses);
        assert_eq!(s2.hits, s1.hits + 1);
        // 像素必须就是显式 Rgb555 的解码结果（背景 100% 不透明）。
        let raw = assets.read_path("pjbk005i.tbm").expect("raw");
        let want = fmt_image::Surface::decode_with(&raw, rgb).expect("explicit decode");
        assert_eq!(a.surface.pixels, want.pixels, "缓存命中返回的像素必须按 Rgb555 解");
        let opaque = a.surface.pixels.chunks_exact(4).filter(|p| p[3] == 255).count();
        assert_eq!(opaque, (a.width * a.height) as usize, "Rgb555 背景应全部不透明");
        // 默认选项是另一个键：不命中、也不覆盖 Rgb555 那一项。
        let d = decode_image_into_detailed(
            &mut cache,
            &assets,
            "pjbk005i.tbm",
            fmt_image::DecodeOptions::default(),
        )
        .expect("默认选项解码");
        let s3 = cache.stats();
        assert!(!Arc::ptr_eq(&a, &d), "显式选项与默认选项必须分开缓存");
        assert_eq!(s3.entries, 2, "两个选项各一项");
        assert_eq!(s3.misses, s2.misses + 1);
        assert!(Arc::ptr_eq(&a, &decode_image_into_detailed(&mut cache, &assets, "pjbk005i.tbm", rgb).unwrap()));
    }

    /// 进程级单例的冒烟：拿到正确尺寸，第二次不重解（不依赖指针相等以免与并行测试的淘汰竞争）。
    #[test]
    fn global_decode_smoke() {
        let Some(assets) = real_assets() else { return };
        clear();
        let a = decode_image(&assets, "pveff00.t32").expect("pveff00");
        assert_eq!((a.width, a.height), (960, 128));
        let s1 = stats();
        let b = decode_image(&assets, "pveff00.t32").expect("pveff00 again");
        let s2 = stats();
        assert_eq!((b.width, b.height), (960, 128));
        assert_eq!(s2.misses, s1.misses, "第二次全局调用不得再 miss");
        assert!(s2.hits >= s1.hits + 1);
    }

    /// 取一个自由函数的方法体（顶层 `fn`，以行首 `}` 结束）。
    fn free_fn_body<'a>(src: &'a str, header: &str) -> &'a str {
        let start = src
            .find(header)
            .unwrap_or_else(|| panic!("源码里缺少 {header}"));
        let rest = &src[start..];
        let end = rest.find("\n}\n").unwrap_or(rest.len());
        &rest[..end]
    }

    /// 取一个 `impl` 内方法的方法体（以 4 空格缩进的 `}` 结束）。docs/163 源码护栏用。
    fn method_body<'a>(src: &'a str, header: &str) -> &'a str {
        let start = src
            .find(header)
            .unwrap_or_else(|| panic!("源码里缺少 {header}"));
        let rest = &src[start..];
        let end = rest
            .find("\n    }\n")
            .unwrap_or_else(|| panic!("找不到 {header} 的方法体结尾"));
        &rest[..end]
    }

    /// 取 `src` 中 `start` 之后、`end` 之前的片段（源码护栏用）。
    fn between<'a>(src: &'a str, start: &str, end: &str) -> &'a str {
        let s = src
            .find(start)
            .unwrap_or_else(|| panic!("源码里缺少起始标记 {start}"));
        let rest = &src[s..];
        let e = rest
            .find(end)
            .unwrap_or_else(|| panic!("源码里缺少结束标记 {end}"));
        &rest[..e]
    }

    // -----------------------------------------------------------------------
    // docs/163：常驻 GPU 上传缓存（无 GPU 测试）
    // -----------------------------------------------------------------------

    /// 纯 CPU 模拟：场景持有 → 释放 → 再次 `upload_cached` 必须命中同一 `TextureId`、
    /// 不触发新上传（`misses` 不增、fake sink 的 upload 计数不增）。这正是 docs/163 的
    /// 验收口径；`Renderer` 需要真 GPU，这里驱动它内部同一张纯逻辑表 `rt_gfx::UploadCache`。
    #[test]
    fn resident_upload_cache_hits_after_scene_release_without_new_upload() {
        use rt_gfx::{ReleaseOutcome, TextureId, UploadCache};
        // fake sink：每真正上传一次就给新 id 并 +1（等价于 Renderer::upload_raw 被调用）。
        let mut next_upload = 0u32;
        let upload = |cache: &mut UploadCache,
                      key: &str,
                      bytes: usize,
                      next: &mut u32|
         -> TextureId {
            if let Some(id) = cache.acquire(key) {
                return id;
            }
            assert!(cache.admits(bytes), "测试夹具只收能进缓存的图");
            let id = TextureId(*next);
            *next += 1;
            let _ = cache.insert_new(key, id, bytes);
            id
        };

        let mut cache = UploadCache::with_limits(8, 1024 * 1024);
        // 场景 A 第一次加载：上传 1 次，refs = 缓存 1 + 场景 1。
        let first = upload(&mut cache, "pveff00.t32", 64 * 64 * 4, &mut next_upload);
        assert_eq!(next_upload, 1);
        assert_eq!(cache.refs("pveff00.t32"), Some(2));
        // 场景 A 退场 drain → free_texture 一次：只减到缓存自持 1 份，不真删。
        assert_eq!(cache.release(first), ReleaseOutcome::StillReferenced(1));
        assert!(cache.is_resident(first), "场景释放后条目仍常驻可命中");
        assert_eq!(cache.counters(), (0, 1, 0));
        // 场景 B（顺序加载同一张图 / 另一张 .rat）再次加载：同一 id、零新上传。
        let second = upload(&mut cache, "PVEFF00.T32", 64 * 64 * 4, &mut next_upload);
        assert_eq!(second, first, "释放后再 upload_cached 必须命中同一 TextureId");
        assert_eq!(next_upload, 1, "不得再真正上传一次");
        assert_eq!(cache.refs("pveff00.t32"), Some(2));
        assert_eq!(cache.counters(), (1, 1, 0), "1 次命中 / 1 次 miss / 0 淘汰");

        // 两个场景同时持有也共享（refs 3 → 逐个释放）；多释放一次不会把缓存自持那份减掉。
        let third = upload(&mut cache, "pveff00.t32", 64 * 64 * 4, &mut next_upload);
        assert_eq!(third, first);
        assert_eq!(cache.refs("pveff00.t32"), Some(3));
        assert_eq!(cache.release(second), ReleaseOutcome::StillReferenced(2));
        assert_eq!(cache.release(third), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.release(first), ReleaseOutcome::NotHeld);
        assert!(cache.is_resident(first));
        assert_eq!(next_upload, 1);

        // 只有显式清空（teardown）才真删；之后同 key 重新上传得到新 id。
        assert_eq!(cache.clear(), vec![first]);
        assert!(!cache.is_cached(first));
        let fourth = upload(&mut cache, "pveff00.t32", 64 * 64 * 4, &mut next_upload);
        assert_ne!(fourth, first, "clear 后旧 TextureId 不得复用");
        assert_eq!(next_upload, 2);
    }

    /// `upload_cached` / `.tan` 帧 / 图形的 GPU key 规则（纯逻辑）：
    /// key 必须纳入解码选项（默认 → 小写名；非默认 → `#tbm16=…`），与 CPU 解码缓存 key 逐字一致；
    /// `.tan` 帧 key 带帧号、与按名 key 不碰撞。
    #[test]
    fn gpu_cache_keys_match_cpu_keys_and_tan_frames_are_distinct() {
        use fmt_image::{DecodeOptions, Tbm16Layout};
        // 默认选项：小写贴图名（与 tex_cache 的 CPU key 相同）。
        assert_eq!(
            gpu_cache_key("PVEFF00.T32", DecodeOptions::default()),
            "pveff00.t32"
        );
        assert_eq!(
            gpu_cache_key("PVEFF00.T32", DecodeOptions::default()),
            cache_key("PVEFF00.T32", DecodeOptions::default())
        );
        // 非默认选项：带 `#tbm16=Rgb555` 后缀，不会与默认解码串同一张 GPU 贴图。
        let rgb555 = DecodeOptions::with_tbm16(Tbm16Layout::Rgb555);
        assert_ne!(rgb555, DecodeOptions::default());
        assert_eq!(
            gpu_cache_key("Pjbk005i.TBM", rgb555),
            "pjbk005i.tbm#tbm16=Rgb555"
        );
        assert_eq!(
            gpu_cache_key("Pjbk005i.TBM", rgb555),
            cache_key("Pjbk005i.TBM", rgb555)
        );
        assert_ne!(
            gpu_cache_key("Pjbk005i.TBM", rgb555),
            gpu_cache_key("Pjbk005i.TBM", DecodeOptions::default()),
            "Rgb555 与默认解码必须用不同 GPU key"
        );
        // `.tan` 多帧：每帧独立 key，且不等于按名 key（嵌入首帧）。
        let base = gpu_cache_key("PABTN03L.TAN", DecodeOptions::default());
        let f0 = tan_frame_gpu_key("PABTN03L.TAN", 0);
        let f1 = tan_frame_gpu_key("PABTN03L.TAN", 1);
        assert_eq!(f0, "pabtn03l.tan#tan0");
        assert_ne!(f0, f1);
        assert_ne!(f0, base);
        assert_ne!(f1, base);
        // full_path → 容器条目名（bg/place/face 的 key 只取 `+` 后的条目名）。
        assert_eq!(
            entry_name_from_full_path("dat\\gadat030.pak+pjbk005i.tbm"),
            "pjbk005i.tbm"
        );
        assert_eq!(entry_name_from_full_path("Paf01_01.t32"), "Paf01_01.t32");
    }

    /// 源码护栏（无 GPU）：docs/163 起，所有「静态 / 离散切换」的正式游戏上传点都必须走
    /// `renderer.upload_cached(...)`，不得残留旧的独立 `renderer.upload(...)`。
    /// 逐帧变的画布 / 影片仍 `upload` + `update_texture`；`.tan` 帧用带帧号的 key。
    #[test]
    fn gpu_upload_points_use_upload_cached_source_guard() {
        fn assert_no_plain_upload(body: &str, who: &str) {
            assert!(
                !body.contains("renderer.upload("),
                "{who} 仍残留旧的独立 renderer.upload(（会绕开常驻缓存 / 引用计数）"
            );
        }

        let rat_layer = include_str!("modes/adv/rat_layer.rs");
        let load_texture = free_fn_body(rat_layer, "fn load_texture(");
        // docs/169：load_texture 拆成 `load_texture_with(assets, name, upload 闭包)`（便于无 GPU
        // 测试驱动真实分发代码）；生产闭包仍必须是 `renderer.upload_cached(key, surface)`。
        assert!(
            load_texture.contains("renderer.upload_cached(key, surface)"),
            "rat_layer::load_texture 的生产 upload 闭包必须走 upload_cached（RatLayer 16 槽与 scene_from_rat 共用）"
        );
        assert_no_plain_upload(load_texture, "rat_layer::load_texture");
        let load_tan = free_fn_body(rat_layer, "fn load_tan_texture<U>(");
        assert!(
            load_tan.contains("tan_frame_gpu_key(name, 0)") && load_tan.contains("upload(&key, &surface)"),
            "单帧 .tan 帧 0 必须以 名字#tan0 走同一个 upload 闭包（docs/169）"
        );
        assert_no_plain_upload(load_tan, "rat_layer::load_tan_texture");

        let title_load = include_str!("modes/title/load.rs");
        let load_one = free_fn_body(title_load, "fn load_one(");
        assert!(
            load_one.contains("renderer.upload_cached(name, &surface)"),
            "title::load::load_one 必须走 upload_cached"
        );
        assert_no_plain_upload(load_one, "title::load::load_one");
        let with_header = free_fn_body(title_load, "pub(super) fn load_t32_with_header(");
        assert!(
            with_header.contains("renderer.upload_cached(name, &img.surface)"),
            "title::load::load_t32_with_header（AlbumBar 数字/曲名/缩略图）必须走 upload_cached"
        );
        assert_no_plain_upload(with_header, "title::load::load_t32_with_header");

        // `.tan` 多帧帧表（docs/163）：逐帧 `upload_cached(tan_frame_gpu_key(name, index), &surf)`。
        let tan_anim = free_fn_body(title_load, "fn load_tan_anim(");
        assert!(
            tan_anim.contains("tan_frame_gpu_key(name, index)"),
            ".tan 多帧帧表的 key 必须带帧号（tan_frame_gpu_key）"
        );
        assert!(
            tan_anim.contains("renderer.upload_cached(&key, &surf)"),
            ".tan 多帧帧表必须走 upload_cached"
        );
        assert_no_plain_upload(tan_anim, "title::load::load_tan_anim");
        assert!(
            tan_anim.contains("frames.iter().enumerate()"),
            ".tan 帧表必须带帧号枚举"
        );

        let param_win = include_str!("modes/adv/param_win.rs");
        let load_bar = free_fn_body(param_win, "fn load_bar(");
        assert!(
            load_bar.contains("renderer.upload_cached(&key, &image.surface)"),
            "param_win::load_bar 必须走 upload_cached"
        );
        assert_no_plain_upload(load_bar, "param_win::load_bar");

        for (file, label) in [
            (include_str!("modes/adv/auto_layer.rs"), "adv/auto_layer.rs"),
            (include_str!("modes/adv/page_cursor.rs"), "adv/page_cursor.rs"),
        ] {
            let load_one = free_fn_body(file, "fn load_one(");
            assert!(
                load_one.contains("tan_frame_gpu_key(name, index)"),
                "{label}::load_one 的 .tan 帧 key 必须带帧号"
            );
            assert!(
                load_one.contains("renderer.upload_cached(&key, &surf)"),
                "{label}::load_one 必须走 upload_cached"
            );
            assert_no_plain_upload(load_one, label);
            assert!(
                file.contains("pub(crate) fn drain_textures(&mut self) -> Vec<TextureId>"),
                "{label} 必须提供 drain_textures 交出 `.tan` 帧句柄"
            );
        }

        let menu = include_str!("modes/adv/menu.rs");
        let menu_load = free_fn_body(menu, "fn load_texture(");
        assert!(
            menu_load.contains("renderer.upload_cached(name, &img.surface)"),
            "adv/menu::load_texture 必须走 upload_cached"
        );
        assert_no_plain_upload(menu_load, "adv/menu::load_texture");
        // 释放配对：MenuScene::release_gpu 只遍历 owned（每个 acquire 恰好一次 free）。
        let menu_release = method_body(menu, "    fn release_gpu(&self, renderer: &mut Renderer) {");
        assert!(
            menu_release.contains("for &id in &self.owned"),
            "MenuScene::release_gpu 必须按 owned 释放"
        );
        assert!(
            !menu_release.contains("variant_ids"),
            "MenuScene::release_gpu 不得再遍历 variant_ids（会重复 free）"
        );
        // 两个成功 load 点都必须登记 owned（names 循环 + 变体循环各一处）。
        assert_eq!(
            menu.matches("owned.push(id);").count(),
            2,
            "menu::load_menu 两次成功 load 都必须 owned.push(id)（一次 acquire 一条）"
        );

        let rewind = include_str!("modes/adv/rewind_dialog.rs");
        let dialog_load = free_fn_body(rewind, "fn load_texture(");
        assert!(
            dialog_load.contains("renderer.upload_cached(name, &img.surface)"),
            "adv/rewind_dialog::load_texture 必须走 upload_cached"
        );
        assert_no_plain_upload(dialog_load, "adv/rewind_dialog::load_texture");
        let dialog_release =
            method_body(rewind, "    fn release_gpu(&self, renderer: &mut Renderer) {");
        assert!(
            dialog_release.contains("for &id in &self.owned"),
            "DialogScene::release_gpu 必须按 owned 释放"
        );
        assert!(
            !dialog_release.contains("variant_ids"),
            "DialogScene::release_gpu 不得再遍历 variant_ids（会重复 free）"
        );
        assert_eq!(
            rewind.matches("owned.push(id);").count(),
            2,
            "rewind_dialog::load_dialog 两次成功 load 都必须 owned.push(id)"
        );

        let title_state = include_str!("modes/title/state.rs");
        let album_zoom_load =
            free_fn_body(title_state, "fn load_texture(name: &str, renderer: &mut Renderer)");
        assert!(
            album_zoom_load.contains("renderer.upload_cached(name, &image.surface)"),
            "title/state::load_texture（ALBUM 放大图）必须走 upload_cached"
        );
        assert_no_plain_upload(album_zoom_load, "title/state::load_texture");

        let cursor_layer = include_str!("modes/title/cursor_layer.rs");
        assert!(
            cursor_layer.contains("renderer.upload_cached(resource, &surface)"),
            "title/cursor_layer 的窗口级光标静态贴图必须走 upload_cached"
        );

        // ADV 主体（impl AdvScene 内的方法）：逐个取方法体断言。
        let adv = include_str!("modes/adv/mod.rs");
        for (header, needle, label) in [
            (
                "fn push_overlay(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer)",
                "renderer.upload_cached(&key, &surf)",
                "push_overlay",
            ),
            (
                "fn push_background(",
                "renderer.upload_cached(&key, &img.surface)",
                "push_background",
            ),
            (
                "fn render_portrait(&mut self, slot: usize, face_id: u32, renderer: &mut Renderer)",
                "renderer.upload_cached(&key, &surf)",
                "render_portrait",
            ),
            (
                "fn push_buttons(",
                "renderer.upload_cached(&resource, &image.surface)",
                "push_buttons",
            ),
            (
                "fn push_cursor(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer)",
                "renderer.upload_cached(&resource, &image.surface)",
                "push_cursor",
            ),
            (
                "fn push_place(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer)",
                "renderer.upload_cached(&key, &img.surface)",
                "push_place",
            ),
            (
                "fn push_choice(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer)",
                "renderer.upload_cached(res, &image.surface)",
                "push_choice",
            ),
            (
                "fn render_miniface(&mut self, face_id: u32, renderer: &mut Renderer)",
                "renderer.upload_cached(&key, &img.surface)",
                "render_miniface",
            ),
        ] {
            let body = method_body(adv, header);
            assert!(
                body.contains(needle),
                "AdvScene::{label} 必须走 upload_cached（期望 {needle}）"
            );
            assert_no_plain_upload(body, label);
        }
        // 背景 / 立绘 / 名条 / 小头像已不再原地 `update_texture`（缓存句柄不可覆盖）：
        // 它们在 `upload_cached` 之前 free 旧槽句柄，旧图退回常驻缓存。
        for (header, label) in [
            ("fn push_background(", "push_background"),
            (
                "fn render_portrait(&mut self, slot: usize, face_id: u32, renderer: &mut Renderer)",
                "render_portrait",
            ),
            (
                "fn push_place(&mut self, sprites: &mut Vec<SpriteDraw>, renderer: &mut Renderer)",
                "push_place",
            ),
            (
                "fn render_miniface(&mut self, face_id: u32, renderer: &mut Renderer)",
                "render_miniface",
            ),
        ] {
            let body = method_body(adv, header);
            assert!(
                !body.contains("renderer.update_texture("),
                "AdvScene::{label} 已改走 upload_cached，不得再对缓存句柄调 update_texture"
            );
        }

        // 释放配对 + teardown 清缓存时机（docs/163）。
        let release_gpu = method_body(adv, "fn release_gpu(&mut self, renderer: &mut Renderer) {");
        assert!(
            release_gpu.contains("self.menu.release_gpu(renderer)"),
            "AdvScene::release_gpu 必须按 Menu::release_gpu（owned）释放菜单贴图，而不是遍历 sprites()"
        );
        assert!(
            !release_gpu.contains("for s in self.menu.sprites()"),
            "旧 `menu.sprites()` 释放循环会漏 / 重复 free，不得残留"
        );
        let page_drain = release_gpu
            .find("self.page_cursor.drain_textures()")
            .expect("AdvScene::release_gpu 必须交出 page_cursor 的 .tan 帧句柄");
        let auto_drain = release_gpu
            .find("self.auto_layer.drain_textures()")
            .expect("AdvScene::release_gpu 必须交出 auto_layer 的 .tan 帧句柄");
        let clear_gpu = release_gpu
            .find("renderer.clear_cached_textures()")
            .expect("AdvScene::release_gpu 必须清空常驻 GPU 上传缓存");
        let clear_cpu = release_gpu
            .find("crate::tex_cache::clear()")
            .expect("AdvScene::release_gpu 必须清 CPU 解码缓存");
        assert!(
            page_drain < clear_gpu && auto_drain < clear_gpu && clear_gpu < clear_cpu,
            "顺序必须是 逐条 free（含 page_cursor/auto_layer）→ clear_cached_textures → tex_cache::clear"
        );
        assert!(
            release_gpu.contains("renderer.free_texture(id);"),
            "release_gpu 必须逐条 free_texture 归还场景那份引用"
        );

        let reset = method_body(adv, "fn reset_presentation_for_new_adv_node(&mut self) {");
        let pc_drain = reset
            .find("self.page_cursor.drain_textures()")
            .expect("旧 ADV 节点重置必须用 drain_textures 收回 PageCursor 帧句柄");
        let al_drain = reset
            .find("self.auto_layer.drain_textures()")
            .expect("旧 ADV 节点重置必须用 drain_textures 收回 AutoLayer 帧句柄");
        let pc_new = reset
            .find("self.page_cursor = page_cursor::PageCursor::new();")
            .expect("重置后重建 PageCursor");
        assert!(
            pc_drain < pc_new && al_drain < pc_new,
            "必须先 drain 旧帧句柄（进 retired_textures）再替换播放器，否则引用泄漏"
        );
        assert!(
            reset.contains("self.retired_textures"),
            "drain 出来的帧句柄必须进 retired_textures，等下一次 sprites()/release_gpu free"
        );

        // title 换阶段 / 回标题（title/mod.rs）：所有已 drain 的退出路径都要清 GPU 常驻缓存；
        // `OverlayBackToAdv`（挂起的 ADV 还要回来）不得清。
        let title_mod = include_str!("modes/title/mod.rs");
        assert_eq!(
            title_mod.matches("renderer.clear_cached_textures();").count(),
            4,
            "title/mod.rs 恰有 4 处 clear_cached_textures：StartAdv×2、OverlayLoadSave、OverlayToTitle"
        );
        let back = between(
            title_mod,
            "PhaseTransition::OverlayBackToAdv => {",
            "PhaseTransition::OverlayLoadSave {",
        );
        assert!(
            !back.contains("clear_cached_textures"),
            "OverlayBackToAdv 后挂起的 ADV 还要用同一批贴图，不得清 GPU 常驻缓存"
        );
        let to_title = between(
            title_mod,
            "PhaseTransition::OverlayToTitle { sfx } => {",
            "PhaseTransition::AdvToTitle => {",
        );
        assert!(
            to_title.contains("renderer.clear_cached_textures();"),
            "OverlayToTitle（ADV 与叠层都已 release）必须清 GPU 常驻缓存"
        );
        let start_adv_region = between(
            title_mod,
            "if let Some(loaded) = state.take_loaded_save() {",
            "PhaseTransition::OpenAdvOverlay { request } => {",
        );
        assert!(
            start_adv_region.matches("renderer.clear_cached_textures();").count() >= 2,
            "title → ADV 的两条 StartAdv 退出路径（读档 / 新游戏）都必须清 GPU 常驻缓存"
        );
        assert!(
            start_adv_region.contains("state.release_gpu(renderer);"),
            "StartAdv 必须先 state.release_gpu 再 clear_cached_textures"
        );
    }

    /// docs/170：默认条数上限 256（容纳整张地图 76 张贴图 + 掩码图 + 常见共享），字节上限
    /// 仍 64 MiB；`set_limits` 立即按 LRU 淘汰到界内（0 条 / 0 字节 = 关闭缓存）。
    #[test]
    fn default_limits_fit_whole_map_and_set_limits_trims_lru() {
        assert_eq!(DEFAULT_MAX_ENTRIES, 256, "docs/170：64 → 256（旧默认 < 整图 76 名，会挤掉本图块）");
        assert_eq!(DEFAULT_MAX_BYTES, 64 * 1024 * 1024, "字节上限不变（最坏 CPU 内存不增）");
        let mut cache = DecodedTextureCache::with_defaults();
        // 128 个不同键的小图（模拟整张地图 147 个图头里会解码的贴图 + 共享）→ 默认上限 0 淘汰。
        let mut held = Vec::new();
        for i in 0..128 {
            held.push(cache.insert(&format!("map_tex_{i}.t32"), fake(4, 4)));
        }
        let s = cache.stats();
        assert_eq!((s.entries, s.evictions), (128, 0), "旧默认 64 条会在这里淘汰 64 条（docs/166 bench evictions=11）");
        // 降条数上限到 100 → 立即按 LRU 淘汰最久未用的 28 条。
        let evicted = cache.set_limits(100, usize::MAX);
        assert_eq!(evicted, 28);
        let s = cache.stats();
        assert_eq!((s.entries, s.evictions), (100, 28));
        assert!(cache.peek("map_tex_0.t32").is_none(), "最久未用的先淘汰");
        assert!(cache.peek("map_tex_27.t32").is_none());
        assert!(cache.peek("map_tex_28.t32").is_some());
        assert!(cache.peek("map_tex_127.t32").is_some(), "最近插入的保留");
        // 字节上限收紧到 0 → 全部淘汰（关闭缓存语义）。
        assert_eq!(cache.set_limits(100, 0), 100);
        assert_eq!(cache.stats().entries, 0);
        assert_eq!(cache.stats().bytes, 0);
        assert_eq!(held.len(), 128, "已交出的 Arc 不受淘汰影响（调用方仍可用）");
    }
}
