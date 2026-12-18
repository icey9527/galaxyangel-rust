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
//!
//! # 所有权：本缓存**不持有任何 GPU 句柄**（GPU 共享表在 `Renderer` 内，docs/160）
//!
//! * [`CachedImage`] 里没有 `TextureId`，本缓存与 `rt-gfx` 的纹理表没有字段耦合。
//! * `rat_layer::load_texture` / `title::load::load_one` / `load_t32_with_header`
//!   调 `renderer.upload_cached(name, &surface)`：`Renderer` 的表
//!   `key → (TextureId, refs)` 在命中时返回同一个 `TextureId` 并 refs +1；
//!   GPU 表的生命周期完全在 `Renderer` 内（`Renderer` 析构时随 `textures` 释放）。
//! * 每个 `RatScene`（以及 `title::load::LoadedScene` / `AlbumBar`）照旧**自己**
//!   记下自己那次 `upload_cached` 的句柄，并在 `drain_textures()` /
//!   `collect_texture_ids()` → `free_texture(id)` 时释放**自己那一份**；
//!   `free_texture` 只在 refs 减到 0 时才真删 GPU 槽位。
//! * [`clear`] 只清本缓存的 CPU 像素，**不**碰 `Renderer` 的 GPU 共享表：
//!   后者归各场景的 `free_texture` 引用计数管，不能由 CPU 缓存单方面释放。
//! * 本缓存淘汰（`Arc` 引用计数归零）只会丢掉 CPU 像素，不会碰任何仍在使用的
//!   GPU 贴图；GPU 共享表的条目归零也只删 GPU 句柄，不回写本缓存。
//! * 若调用方在缓存淘汰后仍持有 `Arc<CachedImage>`（例如正在 `upload`），
//!   `Arc` 会把它保活到最后一个持有者释放 —— 不存在悬空引用。
//!
//! 这是相对原版的**工程差异**（原版没有这层缓存）：原版每个 `CGOBJ` 自己持有
//! 解码后的贴图对象、`CloseGObj` 才释放；我们用「独立上传 + 共享 CPU 解码结果」
//! 达到同样的重复解码消除（docs/146）；docs/160 再把「仍在使用的同 key GPU 贴图」
//! 也共享起来（引用计数），原版无此共享（每个 `CGTexObj` 各自一份纹理）。
//!
//! # 边界
//!
//! * 条数上限 [`DEFAULT_MAX_ENTRIES`]=64、字节上限 [`DEFAULT_MAX_BYTES`]=64 MiB；
//!   按最近使用时间（LRU）淘汰。单张就超过字节上限的图不缓存（照常返回）。
//! * 只缓存**成功**解码的结果；读不到 / 解不开的错误不缓存（每次仍报错）。
//! * 键是贴图名的 ASCII 小写（`PVEFF00.T32` 与 `pveff00.t32` 同一项）。
//! * 进程级单例由 [`decode_image`] 使用；[`DecodedTextureCache`] 本身是普通
//!   结构体，可在测试里独立构造（不碰全局状态）。[`clear`] 在 `release_gpu`
//!   时清空进程级缓存（真正释放 CPU 像素）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::assets_source::Assets;

/// 默认最多缓存多少张贴图。
pub(crate) const DEFAULT_MAX_ENTRIES: usize = 64;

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

/// 真正走 `read_path + Header::parse + Surface::decode` 的那一半（**不经缓存**）。
fn decode_uncached_with(
    assets: &Assets,
    name: &str,
    options: fmt_image::DecodeOptions,
) -> Result<CachedImage, DecodeFailure> {
    let bytes = assets
        .read_path(name)
        .map_err(DecodeFailure::Read)?;
    let header =
        fmt_image::Header::parse(&bytes).map_err(|e| DecodeFailure::Header(format!("{e}")))?;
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

    /// docs/160 源码护栏（无 GPU）：`.rat` / title 静态贴图的上传点必须走
    /// `Renderer::upload_cached`，且不得残留旧的独立 `renderer.upload(...)`；
    /// `.tan` 多帧帧表保持旧的 `upload`（帧没有按名的唯一 key，原因见 docs/160 §4）。
    ///
    /// 真正的 GPU 行为由 `rt-gfx` 的 `UploadCache` 纯逻辑单测钉住；这里钉的是
    /// 「桌面端真的把这两个热点接到了那套 API 上」。
    #[test]
    fn gpu_upload_points_use_upload_cached_source_guard() {
        let rat_layer = include_str!("modes/adv/rat_layer.rs");
        let load_texture = free_fn_body(rat_layer, "fn load_texture(");
        assert!(
            load_texture.contains("renderer.upload_cached(name, &img.surface)"),
            "rat_layer::load_texture 必须走 upload_cached（RatLayer 16 槽与 scene_from_rat 共用）"
        );
        assert!(
            !load_texture.contains("renderer.upload(&img.surface)"),
            "rat_layer::load_texture 仍残留旧的独立 upload（会绕开引用计数）"
        );

        let title_load = include_str!("modes/title/load.rs");
        let load_one = free_fn_body(title_load, "fn load_one(");
        assert!(
            load_one.contains("renderer.upload_cached(name, &surface)"),
            "title::load::load_one 必须走 upload_cached"
        );
        assert!(
            !load_one.contains("renderer.upload(&surface)"),
            "title::load::load_one 仍残留旧的独立 upload"
        );
        let with_header = free_fn_body(title_load, "pub(super) fn load_t32_with_header(");
        assert!(
            with_header.contains("renderer.upload_cached(name, &img.surface)"),
            "title::load::load_t32_with_header（AlbumBar 数字/曲名/缩略图）必须走 upload_cached"
        );
        assert!(
            !with_header.contains("renderer.upload(&img.surface)"),
            "title::load::load_t32_with_header 仍残留旧的独立 upload"
        );

        // `.tan` 多帧帧表：每帧像素不同、名字不带帧号，不能按贴图名共享；保持独立 upload。
        let tan_anim = free_fn_body(title_load, "fn load_tan_anim(");
        assert!(
            tan_anim.contains("renderer.upload(&surf)"),
            ".tan 多帧帧表必须保持旧的独立 upload（未接点，docs/160 §4）"
        );
        assert!(
            !tan_anim.contains("upload_cached"),
            ".tan 帧表不得接按贴图名共享的 upload_cached"
        );
    }
}
