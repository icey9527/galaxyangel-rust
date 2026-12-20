//! wgpu 2D sprite / 3D 渲染器：顶点缓冲动态批处理，3D 为可选子模块。
//!
//! 没有 3D 提交时一帧只有一个 2D `RenderPass`（与改造前完全相同）；有 3D 提交时
//! 先录 3D pass（color Clear + Depth32Float Clear），再录 2D HUD pass（color Load、
//! 无 depth）。两条路径共用同一个 surface、编码器和一次 submit/present。
//!
//! # 坐标系
//!
//! **屏幕像素坐标**，原点在左上角、Y 向下：
//!
//! ```text
//! (0,0) ──────────▶ x = screen_width
//!   │
//!   ▼
//!  y = screen_height
//! ```
//!
//! 顶点着色器里一次性转成 NDC，CPU 侧只处理像素，不碰 -1..1。
//!
//! # 为什么不是「每个 sprite 一个 draw call」
//!
//! [`Renderer::draw`] 只往 CPU 的 `Vec<Vertex>` 追加 6 个顶点并记一条批次区间；
//! [`Renderer::end_frame`] 才统一 `write_buffer` + 按纹理合并批次。
//! 同一张纹理连续绘制时只产生一个 draw call。
//!
//! # sRGB
//!
//! 交换链格式若是 sRGB，贴图也必须是 sRGB 格式：
//! 字节 → sRGB 解码 → 着色器 → sRGB 编码 → 屏幕，往返后与原字节一致。
//! 若交换链是普通 Unorm，贴图也用 Unorm，字节原样透传。

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use winit::window::Window;

use crate::renderer3d::{
    Camera3d, DepthTarget, Gfx3d, Light3d, MeshDraw, MeshHandle, MeshVertex, Stage3d,
    StagedMeshDraw,
};

/// 渲染初始化中的错误。
#[derive(Debug)]
pub enum RenderError {
    /// 创建 surface 失败（窗口句柄无效 / 平台不支持）
    Surface(String),
    /// 找不到可用的 GPU 适配器
    NoAdapter,
    /// 请求设备失败
    Device(String),
}

impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Surface(m) => write!(f, "创建渲染表面失败: {m}"),
            Self::NoAdapter => write!(f, "没有可用的 GPU 适配器（试试更新显卡驱动）"),
            Self::Device(m) => write!(f, "请求 GPU 设备失败: {m}"),
        }
    }
}

impl std::error::Error for RenderError {}

/// 贴图句柄。由 [`Renderer::upload`] / [`Renderer::upload_cached`] 返回，只在本渲染器内有效。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureId(pub u32);

/// [`Renderer::free_texture`] 查询 [`UploadCache`] 的引用计数之后该做什么（docs/160 / docs/163）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseOutcome {
    /// 这个句柄不归 `UploadCache` 管（旧 `upload` 的句柄，或已经释放过的非缓存句柄）：
    /// 按旧的「单持有者」语义直接回收 GPU 槽位。
    NotCached,
    /// 句柄归常驻缓存管，但调用方并没有持有它（引用数已经只剩缓存自持的 1 份）：
    /// 额外的 `free_texture` 是幂等空操作，**不能**回收 GPU 槽位，也不能动缓存自持的那一份。
    NotHeld,
    /// 场景释放后缓存仍自持 1 份（或还有别的持有者）：只减了引用数，**不能**回收 GPU 槽位。
    /// 附带剩余引用数（含缓存自持的 1 份，恒 `>= 1`）。
    StillReferenced(usize),
    /// 缓存自持的那一份被释放了（LRU 淘汰 / 清空 / 降上限）：表项已经移除，调用方必须回收 GPU 槽位。
    LastReference,
}

/// `upload_cached` 常驻缓存默认最多保留多少条（与 `tex_cache::DEFAULT_MAX_ENTRIES` 同值）。
///
/// docs/170：64 → 256。一张地图 4 块共 76 个贴图名（`MapScene::open` 登记 150 个图头），
/// 旧默认 64 条在预取/访问到 BLOCK4 前就会把本图块挤掉重传；256 条可容纳整张地图 +
/// 常见共享（title/ADV 用过的贴图）。**字节上限仍是 64 MiB**，最坏内存不因此增加。
pub const DEFAULT_UPLOAD_CACHE_MAX_ENTRIES: usize = 256;
/// `upload_cached` 常驻缓存默认最多保留多少估算字节（RGBA8 像素 = `w * h * 4`，64 MiB）。
pub const DEFAULT_UPLOAD_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

/// 估算一张已上传贴图的 GPU 字节数：RGBA8 像素 `width * height * 4`（饱和乘，不小于 4）。
///
/// 只是**估算**：不含 wgpu 的 `Texture` / `TextureView` / `BindGroup` / 驱动对齐等元数据。
/// 与 `tex_cache::DecodedTextureCache` 的字节口径一致，便于两个上限对照。
pub fn upload_cache_bytes(surf: &fmt_image::Surface) -> usize {
    let w = surf.width.max(1) as usize;
    let h = surf.height.max(1) as usize;
    w.saturating_mul(h).saturating_mul(4)
}

/// [`Renderer::upload_cached`] 的**常驻 LRU 缓存 + 引用计数**（纯逻辑，不碰 GPU，docs/163）。
///
/// # 语义
///
/// * `key → TextureId`：同一个 key 的多次 `upload_cached` 共用同一张 GPU 贴图；
///   命中时不再 `create_texture` / `write_texture`。
/// * **缓存自持 1 份引用**：`insert_new` 把 `refs` 置为 2（缓存 1 + 首个调用方 1）；
///   每次 `upload_cached` 命中 `refs += 1`；每次场景 `free_texture(id)` 只在
///   `refs > 1` 时减 1。场景全部释放后 `refs == 1`（只剩缓存自持），GPU 贴图与
///   `TextureId` **继续保留**，下次同 key 直接命中同一 `TextureId`（0 次上传）。
/// * 只有以下三种情况才真正放过缓存自持的那 1 份：
///   1. **LRU 淘汰**（条数 / 估算字节超过上限，`set_limits` 触发）：按 `last_used`
///      最旧优先。`refs == 1` 的条目立即摘除并交回句柄（`Renderer` 删 GPU 槽位）；
///      `refs > 1`（场景还持有）的条目**不删**，只摘 `by_key` 并标记 `retired`
///      （延迟删除）：不可再被命中，等最后一个外部持有者 `release` 时再交出
///      [`ReleaseOutcome::LastReference`]。
///   2. [`Self::clear`]（`Renderer::clear_cached_textures`）：同淘汰；`refs > 1` 的条目
///      同样只 `retired`，绝不删仍被场景画着的槽位。
///   3. `Renderer` 析构：`textures` 与表一起丢弃。
/// * `retired` 条目不计入常驻条数 / 字节上限（它们已经不在可命中集合里，只是等最后一次
///   外部 `release`）；`is_cached(id)` 对它们仍为 `true`（`update_texture` 必须继续拒绝）。
/// * key 按 ASCII 小写归一（贴图名大小写不敏感）；**空 key 不缓存**，
///   退化成普通 `upload` 的单持有者语义。
/// * 与 `textures: Vec<Option<GpuTexture>>` 的关系：本表只记计数与映射，
///   `TextureId` 仍指向 `textures` 的槽位；被淘汰 / 清空 / 释放的缓存句柄**不**归还
///   `free_slots`（`TextureId` 永不复用）；`Renderer` 析构时两者一起丢掉。
/// * 上限：默认 [`DEFAULT_UPLOAD_CACHE_MAX_ENTRIES`] 条 / [`DEFAULT_UPLOAD_CACHE_MAX_BYTES`]
///   估算字节，可经 [`Self::with_limits`] / [`Self::set_limits`] 配置。`max_entries == 0`
///   或 `max_bytes == 0` 等价于关闭缓存；单张就超过字节上限的图不进缓存（`admits` 为假）。
///
/// # 为什么单拎出来
///
/// 真正的 `Renderer` 要窗口 + GPU 才能建，CI 里造不出来；把映射、引用计数与
/// LRU 淘汰抽成不依赖 wgpu 的结构体，就能用纯 CPU 单测把「同 key 共享 /
/// 释放后仍常驻命中 / LRU 淘汰 / 被持有者延迟删除 / 清空 / 上限」逐条钉住
/// （见 `mod tests` 的 `cached_upload_*`，以及 desktop 侧 `tex_cache` 的
/// `resident_upload_cache_hits_after_scene_release`）。
#[derive(Debug)]
pub struct UploadCache {
    /// 小写 key → 当前**可命中**的那一个共享句柄（不含 `retired` 条目）。
    by_key: HashMap<String, TextureId>,
    /// 共享句柄 → 条目（含 `retired` 的延迟删除条目）。
    by_id: HashMap<TextureId, UploadEntry>,
    /// 当前可命中条目的估算字节数之和。
    bytes: usize,
    /// 单调递增的访问时钟（LRU 依据）。
    next_tick: u64,
    /// 条数上限（0 = 关闭缓存）。
    max_entries: usize,
    /// 估算字节上限（0 = 关闭缓存）。
    max_bytes: usize,
    /// 命中次数（第二次起不再上传）。
    hits: u64,
    /// 未命中次数（真正上传并登记的新条目）。
    misses: u64,
    /// 因超限 / 降上限而离开可命中集合的条目数（立即删除或 `retired` 都算一次）。
    evictions: u64,
}

/// `UploadCache::by_id` 的值。
#[derive(Debug)]
struct UploadEntry {
    /// 小写 key。
    key: String,
    /// 引用数 = 缓存自持的 1 份 + 场景当前持有的份数；恒 `>= 1`。
    refs: usize,
    /// 估算的 GPU 字节数（RGBA8 像素）。
    bytes: usize,
    /// 最近一次 `acquire` / `insert_new` 的时钟值（LRU 依据）。
    last_used: u64,
    /// 已被淘汰 / 清空但还被场景持有：已从 `by_key` 摘除（不可再命中），
    /// 等最后一个外部持有者 `release` 时再交 [`ReleaseOutcome::LastReference`]。
    retired: bool,
}

impl Default for UploadCache {
    fn default() -> Self {
        Self::with_limits(DEFAULT_UPLOAD_CACHE_MAX_ENTRIES, DEFAULT_UPLOAD_CACHE_MAX_BYTES)
    }
}

impl UploadCache {
    /// 空表，使用默认上限（64 条 / 64 MiB）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 空表 + 自定义上限（`max_entries == 0` 或 `max_bytes == 0` 等价于关闭缓存）。
    pub fn with_limits(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            by_key: HashMap::new(),
            by_id: HashMap::new(),
            bytes: 0,
            next_tick: 0,
            max_entries,
            max_bytes,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// 这张图（`bytes` 估算字节数）是否允许进入常驻缓存：
    /// 上限为 0（关闭缓存）或单张超过字节上限 → `false`（调用方退化成普通 `upload`）。
    pub fn admits(&self, bytes: usize) -> bool {
        self.max_entries > 0 && self.max_bytes > 0 && bytes <= self.max_bytes
    }

    /// 查 key：命中就引用数 +1 并返回已有句柄；未命中（含空 key）返回 `None`。
    ///
    /// 命中同时刷新 LRU 时钟。调用方拿到 `None` 后才去真正上传，
    /// 再用 [`Self::insert_new`] 登记（缓存 1 份 + 调用方 1 份）。
    pub fn acquire(&mut self, key: &str) -> Option<TextureId> {
        if key.is_empty() {
            return None;
        }
        let lower = key.to_ascii_lowercase();
        let id = *self.by_key.get(&lower)?;
        self.next_tick += 1;
        let tick = self.next_tick;
        let entry = self
            .by_id
            .get_mut(&id)
            .expect("UploadCache: by_key 与 by_id 必须同步");
        entry.refs += 1;
        entry.last_used = tick;
        self.hits += 1;
        Some(id)
    }

    /// 把一次刚上传得到的句柄登记为常驻条目：**refs = 2（缓存自持 1 + 调用方 1）**。
    /// 空 key 不登记。登记后按上限做 LRU 淘汰，返回**必须立即回收**的 GPU 句柄
    /// （仍被场景持有的条目只会被标记 `retired`，不在返回值里）。
    ///
    /// 只能在 [`Self::acquire`] 返回 `None` 之后调用（同一个 key 不重复登记）。
    pub fn insert_new(&mut self, key: &str, id: TextureId, bytes: usize) -> Vec<TextureId> {
        if key.is_empty() {
            return Vec::new();
        }
        let lower = key.to_ascii_lowercase();
        debug_assert!(
            !self.by_key.contains_key(&lower),
            "insert_new 只能登记未命中的 key：{lower}"
        );
        debug_assert!(
            !self.by_id.contains_key(&id),
            "insert_new 的句柄不应已在引用计数表里：{id:?}"
        );
        self.next_tick += 1;
        let tick = self.next_tick;
        self.by_key.insert(lower.clone(), id);
        self.by_id.insert(
            id,
            UploadEntry {
                key: lower,
                refs: 2,
                bytes,
                last_used: tick,
                retired: false,
            },
        );
        self.bytes = self.bytes.saturating_add(bytes);
        self.misses += 1;
        self.trim()
    }

    /// 场景释放自己的那一份（`free_texture(id)`）。见 [`ReleaseOutcome`]。
    ///
    /// * 不在表里 → `NotCached`（旧 `upload` 的句柄，走旧的立即回收）；
    /// * 表里但 `refs <= 1` → `NotHeld`（调用方没持有：幂等空操作，**不**动缓存自持的那一份）；
    /// * 减完仍 `> 1` → `StillReferenced(refs)`（场景还持有）；
    /// * 减到 1：条目未 `retired` → `StillReferenced(1)`（常驻，GPU 槽位保留）；
    ///   条目已 `retired` → 表项移除并返回 `LastReference`（调用方回收 GPU 槽位）。
    pub fn release(&mut self, id: TextureId) -> ReleaseOutcome {
        let Some(entry) = self.by_id.get_mut(&id) else {
            return ReleaseOutcome::NotCached;
        };
        if entry.refs <= 1 {
            // 调用方并没有持有它（多释放一次）：不能把缓存自持的那 1 份减掉。
            return ReleaseOutcome::NotHeld;
        }
        entry.refs -= 1;
        if entry.refs > 1 {
            return ReleaseOutcome::StillReferenced(entry.refs);
        }
        if entry.retired {
            let entry = self.by_id.remove(&id).expect("上一步刚确认存在");
            debug_assert_eq!(entry.refs, 1);
            return ReleaseOutcome::LastReference;
        }
        ReleaseOutcome::StillReferenced(1)
    }

    /// 重新设定上限并立刻按 LRU 淘汰；返回必须立即回收的 GPU 句柄。
    pub fn set_limits(&mut self, max_entries: usize, max_bytes: usize) -> Vec<TextureId> {
        self.max_entries = max_entries;
        self.max_bytes = max_bytes;
        self.trim()
    }

    /// 清空常驻表：返回必须**立即**回收的 GPU 句柄。
    ///
    /// 仍被场景持有的条目（`refs > 1`）不会被删，只从 `by_key` 摘除并标记 `retired`
    /// （之后不可命中；等最后一次 `release` 才交回 `LastReference`）。调用方应在场景
    /// 都已 drain 的 teardown 时机调用；即便有漏网的持有者也不会误删仍在画的贴图。
    pub fn clear(&mut self) -> Vec<TextureId> {
        let mut trash = Vec::new();
        let ids: Vec<TextureId> = self.by_id.keys().copied().collect();
        for id in ids {
            let Some(entry) = self.by_id.get_mut(&id) else {
                continue;
            };
            if entry.retired {
                continue;
            }
            let removed = self.by_key.remove(&entry.key);
            debug_assert_eq!(removed, Some(id), "UploadCache: by_key 与 by_id 必须同步");
            entry.retired = true;
            if entry.refs <= 1 {
                self.by_id.remove(&id);
                trash.push(id);
            }
        }
        self.bytes = 0;
        trash
    }

    /// 按 LRU 淘汰直到满足上限；返回必须立即回收的 GPU 句柄。
    /// 仍被场景持有的最旧条目只标记 `retired`（延迟到最后一次 `release`），不删。
    fn trim(&mut self) -> Vec<TextureId> {
        let mut trash = Vec::new();
        while self.by_key.len() > self.max_entries || self.bytes > self.max_bytes {
            let victim = self
                .by_id
                .iter()
                .filter(|(_, e)| !e.retired)
                .min_by_key(|(_, e)| e.last_used)
                .map(|(&id, _)| id);
            let Some(id) = victim else {
                break;
            };
            let entry = self.by_id.get_mut(&id).expect("min_by_key 刚给出 id");
            let removed = self.by_key.remove(&entry.key);
            debug_assert_eq!(removed, Some(id), "UploadCache: by_key 与 by_id 必须同步");
            entry.retired = true;
            self.bytes = self.bytes.saturating_sub(entry.bytes);
            self.evictions += 1;
            if entry.refs <= 1 {
                self.by_id.remove(&id);
                trash.push(id);
            }
        }
        trash
    }

    /// 这个句柄当前是否归共享表管（`update_texture` 的守卫用）。
    /// 对已 `retired`（延迟删除）的条目仍为 `true`：它的 GPU 槽位还在被场景画着。
    pub fn is_cached(&self, id: TextureId) -> bool {
        self.by_id.contains_key(&id)
    }

    /// 这个句柄是否仍在可命中集合里（未 `retired`）。
    pub fn is_resident(&self, id: TextureId) -> bool {
        self.by_id.get(&id).is_some_and(|e| !e.retired)
    }

    /// 诊断/测试：key（大小写不敏感）当前有多少个引用（含缓存自持的 1 份）；
    /// 不存在或已 `retired`（不可命中）返回 `None`。
    pub fn refs(&self, key: &str) -> Option<usize> {
        let id = self.by_key.get(&key.to_ascii_lowercase())?;
        self.by_id.get(id).map(|e| e.refs)
    }

    /// 诊断/测试：某个句柄当前的引用数（含缓存自持的 1 份；含 `retired` 条目）。
    pub fn entry_refs(&self, id: TextureId) -> Option<usize> {
        self.by_id.get(&id).map(|e| e.refs)
    }

    /// 诊断/测试：当前可命中（常驻）的 key 数量。
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// 诊断/测试：表里还剩多少个句柄（含 `retired` 等最后一次释放的）。
    pub fn live_len(&self) -> usize {
        self.by_id.len()
    }

    /// 诊断/测试：当前可命中条目的估算字节数之和。
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// 诊断/测试：`(hits, misses, evictions)`。
    pub fn counters(&self) -> (u64, u64, u64) {
        (self.hits, self.misses, self.evictions)
    }
}

/// 一张已上传到 GPU 的贴图。
struct GpuTexture {
    /// 采样用的绑定组（贴图 + 采样器）
    bind_group: wgpu::BindGroup,
    /// 宽（像素）
    width: u32,
    /// 高（像素）
    height: u32,
    // 持有底层资源，保证绑定组不会悬空
    _texture: wgpu::Texture,
    _view: wgpu::TextureView,
}

/// 一个 sprite 顶点：屏幕像素位置 + 归一化 UV + 乘算颜色。
///
/// # 为什么必须有颜色通道
///
/// `.rat` 场景动画**几乎全部是 alpha 在跑**：38393 对相邻关键帧里 RGB 从未
/// 变化，其中 21794 对**只有 A 在变**（见 `docs/28-rat格式.md` §5.4）。
/// 顶点只有 `pos + uv` 时，透明度只能来自贴图自身的 alpha，
/// 于是「同一张贴图在不同时刻半透明」根本无法表达 —— 标题菜单的五个按钮
/// 只能同时出现，错峰淡入做不出来。
///
/// 颜色是**乘算**的（片元着色器里 `texture * vertex_color`），所以
/// `[1, 1, 1, 1]`（[`NO_TINT`]）就是「原样显示」，与改造前逐位相同。
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct Vertex {
    /// 位置（屏幕像素）
    pub pos: [f32; 2],
    /// 纹理坐标（0..1）
    pub uv: [f32; 2],
    /// 乘算颜色 `[r, g, b, a]`，0..=1。默认 `[1, 1, 1, 1]`（原样显示）。
    ///
    /// alpha 走 `0..=1` 而不是 `0..=255`：它要和贴图采样值直接相乘，
    /// 定点转浮点只在 [`alpha_to_factor`] 里做一次。
    pub color: [f32; 4],
}

/// 「不着色、不透明」：乘算颜色白，等于改造前的行为。
///
/// 单独立一个常量而不是各处写 `[1.0; 4]`，是为了让「原样显示」这个意图
/// 在调用点一眼可见，也免得将来改约定时漏掉某处。
pub const NO_TINT: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// 0..=255 的 alpha 字节 → 0.0..=1.0 的乘算系数。
///
/// 除以 [`u8::MAX`] 而不是 256：这样 `255` 精确得到 `1.0`，
/// 乘上去是 IEEE 精确恒等 —— 「不透明」这条路径才不会引入哪怕 1 LSB 的偏差
/// （这是「不破坏现有行为」的硬要求）。
pub fn alpha_to_factor(alpha: u8) -> f32 {
    f32::from(alpha) / f32::from(u8::MAX)
}

/// 屏幕上要画的目标矩形，单位是屏幕像素（左上角原点、Y 向下）。
///
/// 单独成结构体而不是散成 4 个 `f32` 参数：`x/y/w/h` 挨在一起时
/// 调用点写错顺序（`w, h` 写成 `h, w`）编译器完全看不出来，
/// 而这是 sprite 绘制里最常见的低级错误。
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rect {
    /// 左上角 X
    pub x: f32,
    /// 左上角 Y
    pub y: f32,
    /// 宽
    pub w: f32,
    /// 高
    pub h: f32,
}

impl Rect {
    /// 按左上角 + 尺寸构造。
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// 右下角坐标（不含）。
    pub fn max(&self) -> (f32, f32) {
        (self.x + self.w, self.y + self.h)
    }
}

/// 「逻辑分辨率 → 实际表面像素」的**等比缩放 + 居中**变换（letterbox / pillarbox）。
///
/// # 为什么需要它（全屏与高清 mod 的地基）
///
/// 游戏里所有 sprite 坐标都是**逻辑坐标**：`ui_layout` 的矩形、`bg` 的 640×480、
/// `adv_text` 的画布，全是按 640×480 这套写的，而且**不该改** ——
/// 它们表达的是「在游戏画面的哪个位置」，不是「屏幕上的第几个像素」。
///
/// 而窗口/全屏的表面是**任意像素尺寸**（本机 125% DPI：窗口 640×480、
/// 全屏 2560×1440）。两者之间只差一个固定的线性变换：
///
/// ```text
/// scale  = min(surface_w / logical_w, surface_h / logical_h)   ← 等比，取更紧的一边
/// offset = ((surface_w - logical_w * scale) / 2,
///           (surface_h - logical_h * scale) / 2)              ← 居中，多出来的是黑边
///
/// 表面像素 = 逻辑坐标 * scale + offset
/// ```
///
/// * 用 `min` 而不是 `max`、且 **x/y 共用一个 `scale`**，画面才不会被拉伸变形；
/// * 取 `min` 的代价是多出来的一边变成黑边：
///   表面比 4:3 **宽** → 左右黑边（pillarbox），例如 2048×1152：`scale` 2.4、
///   画面 1536×1152、左右各 256；
///   表面比 4:3 **高** → 上下黑边（letterbox），例如 1920×1080：`scale` 2.25、
///   画面 1440×1080、左右各 240。
///
/// # 与改造前的关系（回归保证）
///
/// 表面恰好等于逻辑分辨率时 `scale = 1`、`offset = 0`，公式退化成**恒等**：
/// 640×480 窗口下着色器算出的 NDC 与改造前逐位相同。
///
/// # 为什么 CPU 侧不做这个乘法
///
/// 变换只在顶点着色器里做一次（见 [`Globals`] 与 [`SHADER`]），所以
/// ① 所有绘制路径不可能漏掉缩放；② 鼠标换算（[`ViewTransform::surface_to_logical`]）
/// 与画面用同一组 `scale/offset`，画到哪就能点到哪。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewTransform {
    /// 等比缩放系数（逻辑像素 → 表面像素）。x/y 共用、永远相同 —— 这是「不变形」的保证。
    pub scale: f32,
    /// 画面左上角在表面上的 X 偏移（像素）= 左边黑边宽度
    pub offset_x: f32,
    /// 画面左上角在表面上的 Y 偏移（像素）= 上边黑边高度
    pub offset_y: f32,
    /// 逻辑分辨率（宽，游戏坐标）
    pub logical_w: f32,
    /// 逻辑分辨率（高，游戏坐标）
    pub logical_h: f32,
    /// 实际表面宽（像素）
    pub surface_w: f32,
    /// 实际表面高（像素）
    pub surface_h: f32,
}

impl ViewTransform {
    /// 把逻辑画面**等比缩放并居中**装进表面（多出来的部分是黑边）。
    ///
    /// 尺寸为 0 时按 1 处理：最小化的窗口会送来 0×0，这里绝不能除 0 得到 NaN
    /// （NaN 会让整帧顶点消失，表现是「最小化再恢复就黑屏」）。
    pub fn letterbox(logical_w: u32, logical_h: u32, surface_w: u32, surface_h: u32) -> Self {
        let lw = logical_w.max(1) as f32;
        let lh = logical_h.max(1) as f32;
        let sw = surface_w.max(1) as f32;
        let sh = surface_h.max(1) as f32;
        let scale = (sw / lw).min(sh / lh);
        let (w, h) = (lw * scale, lh * scale);
        Self {
            scale,
            offset_x: (sw - w) * 0.5,
            offset_y: (sh - h) * 0.5,
            logical_w: lw,
            logical_h: lh,
            surface_w: sw,
            surface_h: sh,
        }
    }

    /// 不缩放：逻辑坐标 1:1 贴在表面左上角（改造前的行为）。
    ///
    /// 只给 `App::scale_to_window(false)`（逐像素对照旧行为）与单测当参照用。
    pub fn identity(logical_w: u32, logical_h: u32, surface_w: u32, surface_h: u32) -> Self {
        Self {
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            logical_w: logical_w.max(1) as f32,
            logical_h: logical_h.max(1) as f32,
            surface_w: surface_w.max(1) as f32,
            surface_h: surface_h.max(1) as f32,
        }
    }

    /// 画面在表面里占据的矩形（表面像素，左上角原点、Y 向下）。
    ///
    /// 黑边 = 表面矩形减去它。`w/h` 恰好等于 `logical * scale`，
    /// 所以宽高比与逻辑分辨率相同 —— 可以直接拿来做「有没有变形」的断言。
    pub fn image_rect(&self) -> Rect {
        Rect::new(
            self.offset_x,
            self.offset_y,
            self.logical_w * self.scale,
            self.logical_h * self.scale,
        )
    }

    /// 逻辑坐标 → 表面像素（与着色器里的 `pos * scale + offset` 同一公式）。
    ///
    /// 不做边界裁剪：越界的 sprite 本来就该被画出去然后被光栅化裁掉，
    /// 而不是在这里被悄悄挪位置。
    pub fn to_surface(&self, gx: f32, gy: f32) -> (f32, f32) {
        (
            gx * self.scale + self.offset_x,
            gy * self.scale + self.offset_y,
        )
    }

    /// 逻辑坐标 → NDC（-1..1，左上原点、Y 向下）。
    ///
    /// 这是**着色器公式的 CPU 副本**，存在的唯一理由是让它能被单测钉住：
    /// 没有 GPU 的 CI 里，这是「画面到底铺在哪」唯一可自动验证的形式。
    /// 运算顺序必须与 WGSL 逐字一致，否则「640×480 时逐位相同」的回归保证不成立。
    pub fn to_ndc(&self, x: f32, y: f32) -> (f32, f32) {
        let (sx, sy) = self.to_surface(x, y);
        (
            sx / self.surface_w * 2.0 - 1.0,
            1.0 - sy / self.surface_h * 2.0,
        )
    }

    /// 表面像素 → 逻辑坐标；落在黑边上返回 `None`。
    ///
    /// 用**半开区间** `[offset, offset+w)`：右/下边界那一列已经属于黑边，
    /// 这样换算出的逻辑坐标严格小于 `logical_w/h`，正好是 640×480 缓冲区
    /// 与 `Vec` 下标能接受的范围。与黑边语义一致：黑边不是「画面边缘的延伸」，
    /// 在那里点一下**不该**变成贴着边缘的一次假点击（`Viewport::to_game` 同理，
    /// 两者数值上也必须一致 —— 否则「画在哪」与「点到哪」会错位）。
    pub fn surface_to_logical(&self, px: f32, py: f32) -> Option<(f32, f32)> {
        let (right, bottom) = (
            self.offset_x + self.logical_w * self.scale,
            self.offset_y + self.logical_h * self.scale,
        );
        // 正向写法（而不是 `if !(…) { … }` 的取反）：NaN 坐标会落到 `None`，
        // 不会变成一串 NaN 逻辑坐标传给游戏逻辑。
        if px >= self.offset_x && px < right && py >= self.offset_y && py < bottom {
            // scale 恒为正（尺寸都做了 max(1)），不必防 0 除
            Some(((px - self.offset_x) / self.scale, (py - self.offset_y) / self.scale))
        } else {
            None
        }
    }
}

impl Vertex {
    const ATTRS: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];

    /// 把一个屏幕矩形拆成两个三角形（6 个顶点），6 个顶点同色。
    ///
    /// 单拎出来是为了能单测：`draw_quad` 需要真的 GPU 设备才能跑，
    /// 而「顶点颜色对不对」是纯算术，不该被设备挡住。
    pub(crate) fn quad(dest: Rect, uv: [f32; 4], color: [f32; 4]) -> [Vertex; 6] {
        let [u0, v0, u1, v1] = uv;
        let (x, y) = (dest.x, dest.y);
        let (x1, y1) = dest.max();
        // 两个三角形成一个矩形
        [
            Vertex {
                pos: [x, y],
                uv: [u0, v0],
                color,
            },
            Vertex {
                pos: [x1, y],
                uv: [u1, v0],
                color,
            },
            Vertex {
                pos: [x1, y1],
                uv: [u1, v1],
                color,
            },
            Vertex {
                pos: [x, y],
                uv: [u0, v0],
                color,
            },
            Vertex {
                pos: [x1, y1],
                uv: [u1, v1],
                color,
            },
            Vertex {
                pos: [x, y1],
                uv: [u0, v1],
                color,
            },
        ]
    }
}

/// 每帧共享的全局 uniform：表面尺寸 + 逻辑→表面的等比缩放/居中。
///
/// # 为什么缩放参数放在 uniform 里、而不是 CPU 侧预算顶点位置
///
/// 顶点位置是**逻辑坐标**（640×480 那套，由 `ui_layout` / `.rat` / 打字机画布产出），
/// 它们在 CPU 侧不该关心窗口多大。把「逻辑 → 表面」这一步放到顶点着色器里，
/// 得到两个性质：
///
/// 1. **不可能漏**：所有绘制 API 都走同一条管线，新增绘制路径自动获得缩放；
/// 2. **鼠标不会错位**：`window.rs` 用同一个 [`ViewTransform`] 把光标换回逻辑坐标，
///    画面与点击共用一组 `scale/offset`。
///
/// # 布局（与 [`SHADER`] 里的 `struct Globals` 必须逐字段一致）
///
/// | 偏移 | 字段 | 含义 |
/// |---|---|---|
/// | 0 | `screen` | 实际表面尺寸（像素） |
/// | 8 | `scale` | 等比缩放系数（逻辑像素 → 表面像素） |
/// | 12 | `_pad0` | 对齐填充（后面是 vec2<f32>，必须 8 字节对齐） |
/// | 16 | `offset` | 画面左上角在表面上的偏移（像素） |
/// | 24 | `_pad1` | 补到 uniform 的 16 字节整数倍 |
///
/// 32 字节：`size_of` 由单测 `globals_is_32_bytes` 钉死 —— WGSL 的
/// `struct` 对齐规则与 Rust 的 `repr(C)` 在这个布局下一致，但两者靠人眼同步
/// 太容易错位（写错就是画面整体偏移/消失，而不是 panic）。
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
struct Globals {
    /// 实际表面宽高（像素）—— **不是**逻辑分辨率
    screen: [f32; 2],
    /// 等比缩放系数：`min(screen_w / logical_w, screen_h / logical_h)`
    scale: f32,
    /// 对齐填充（`offset` 是 vec2，起点必须 8 字节对齐）
    _pad0: f32,
    /// 画面左上角在表面上的偏移（像素）：黑边宽度就是它
    offset: [f32; 2],
    /// 对齐填充（uniform 缓冲按 16 字节对齐）
    _pad1: [f32; 2],
}

impl Globals {
    /// 由视口变换与表面尺寸拼出 uniform。
    fn from_view(view: &ViewTransform) -> Self {
        Self {
            screen: [view.surface_w, view.surface_h],
            scale: view.scale,
            _pad0: 0.0,
            offset: [view.offset_x, view.offset_y],
            _pad1: [0.0; 2],
        }
    }
}

/// 顶点缓冲的初始容量（顶点数），不够会自动扩容。
const INITIAL_VERTEX_CAP: usize = 4096;

/// 混合模式（对应 `Iks2DGrp.c:11829` `D3DRS_DESTBLEND`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendMode {
    /// 标准非预乘 alpha 混合（`SrcAlpha, InvSrcAlpha`，对应 `flags & 2 == 0`）。
    #[default]
    Alpha,
    /// 加法混合（`SrcAlpha, One`，对应 `flags & 2 != 0` 如 `pfeff01..06.tbm` / `pteff01.prm`）。
    Additive,
}

/// 一次 draw call 的内容：用哪张纹理、混合模式、顶点区间。
struct Batch {
    texture: TextureId,
    blend: BlendMode,
    range: Range<u32>,
}

/// 一帧里必须先拿到的资源，`end_frame` 里一次性用掉。
struct FrameTarget {
    encoder: wgpu::CommandEncoder,
    view: wgpu::TextureView,
    /// 必须在 `present()` 时还活着
    surface: wgpu::SurfaceTexture,
}

/// 2D 与 3D 共用的清屏色（与改造前逐位相同）。
const BACKGROUND_CLEAR: wgpu::Color = wgpu::Color {
    r: 0.05,
    g: 0.05,
    b: 0.07,
    a: 1.0,
};

/// 本帧要画的 3D 绘制在 `stage3d.draws` 中的下标（已过滤失效网格/贴图）。
struct Prepared3d {
    active: Vec<usize>,
}

/// 已裁剪到渲染目标的 3D viewport；scissor 取整数且覆盖同一区域。
#[derive(Copy, Clone, Debug, PartialEq)]
struct ViewportRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scissor_x: u32,
    scissor_y: u32,
    scissor_w: u32,
    scissor_h: u32,
}

/// 把 `ViewTransform::image_rect()`（表面像素、可能带小数）变成 wgpu 可接受的
/// viewport/scissor。正常等比 letterbox 下 rect 完全在目标内；这里仍做一次交集，
/// 以免 `fit_to_surface(false)`（2D 历史兼容模式）或浮点边界让 wgpu 校验报错。
fn viewport_for_rect(rect: Rect, surface_w: u32, surface_h: u32) -> Option<ViewportRect> {
    let sw = surface_w as f32;
    let sh = surface_h as f32;
    if !(sw.is_finite() && sh.is_finite() && sw > 0.0 && sh > 0.0) {
        return None;
    }
    let x0 = rect.x.max(0.0).min(sw);
    let y0 = rect.y.max(0.0).min(sh);
    let x1 = (rect.x + rect.w).max(0.0).min(sw);
    let y1 = (rect.y + rect.h).max(0.0).min(sh);
    let (w, h) = (x1 - x0, y1 - y0);
    if !(x0.is_finite() && y0.is_finite() && w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0)
    {
        return None;
    }
    let scissor_x = x0.floor().clamp(0.0, sw) as u32;
    let scissor_y = y0.floor().clamp(0.0, sh) as u32;
    let scissor_x1 = x1.ceil().clamp(0.0, sw) as u32;
    let scissor_y1 = y1.ceil().clamp(0.0, sh) as u32;
    if scissor_x1 <= scissor_x || scissor_y1 <= scissor_y {
        return None;
    }
    Some(ViewportRect {
        x: x0,
        y: y0,
        w,
        h,
        scissor_x,
        scissor_y,
        scissor_w: scissor_x1 - scissor_x,
        scissor_h: scissor_y1 - scissor_y,
    })
}

/// 按现有 2D 批次顺序录制。只在 CPU 侧读 `Renderer` 的管线/批次/贴图，
/// `globals_bind_group` 由屏幕路径或 capture 临时绑定组提供。
///
/// 屏幕与 capture 共用这一个函数，保证无 3D 时旧路径的绘制顺序、跳失效贴图、
/// Alpha/Additive 管线切换语义完全一致。
fn record_2d_batches<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    renderer: &'a Renderer,
    globals_bind_group: &'a wgpu::BindGroup,
) {
    if renderer.batches.is_empty() {
        return;
    }
    let mut cur_blend = BlendMode::Alpha;
    pass.set_pipeline(&renderer.pipeline);
    pass.set_bind_group(0, globals_bind_group, &[]);
    pass.set_vertex_buffer(0, renderer.vertex_buffer.slice(..));
    for batch in &renderer.batches {
        if batch.blend != cur_blend {
            cur_blend = batch.blend;
            let p = match cur_blend {
                BlendMode::Alpha => &renderer.pipeline,
                BlendMode::Additive => &renderer.additive_pipeline,
            };
            pass.set_pipeline(p);
        }
        if let Some(tex) = renderer
            .textures
            .get(batch.texture.0 as usize)
            .and_then(|o| o.as_ref())
        {
            pass.set_bind_group(1, &tex.bind_group, &[]);
            pass.draw(batch.range.clone(), 0..1);
        }
    }
}

/// 按 `active` 的顺序录制不透明 3D draw。`active` 内每个槽位先用
/// `draw_mesh3d` 时的顺序写入 `Object3dUniform`；动态 offset 取同一槽位序号。
fn record_3d_batches<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    gfx: &'a Gfx3d,
    textures: &'a [Option<GpuTexture>],
    stage: &'a Stage3d,
    active: &[usize],
) {
    if active.is_empty() {
        return;
    }
    // 每条 draw 按 `material.additive` 选管线：不透明（默认）或 3D 加法 FX。
    // 两条管线共用同一管线布局，切管线后 frame/object 绑定组保持有效；只在首次需要时绑 frame。
    let mut pipeline_additive: Option<bool> = None;
    for (slot, &draw_index) in active.iter().enumerate() {
        let Some(draw) = stage.draws.get(draw_index) else {
            continue;
        };
        let Some(mesh) = gfx.mesh(draw.mesh) else {
            continue;
        };
        let Some(tex) = textures
            .get(draw.texture.0 as usize)
            .and_then(|tex| tex.as_ref())
        else {
            continue;
        };
        let additive = draw.material.additive;
        if pipeline_additive != Some(additive) {
            pass.set_pipeline(if additive {
                &gfx.pipeline_additive
            } else {
                &gfx.pipeline
            });
            if pipeline_additive.is_none() {
                pass.set_bind_group(0, &gfx.frame_bind_group, &[]);
            }
            pipeline_additive = Some(additive);
        }
        let offset = slot.saturating_mul(gfx.object_stride) as u32;
        pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(1, &tex.bind_group, &[]);
        pass.set_bind_group(2, &gfx.object_bind_group, &[offset]);
        pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }
}

/// wgpu sprite 渲染器。
///
/// 生命周期：`new` →（可选 `resize`）→ 每帧 `begin_frame` / `draw`* / `end_frame`。
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,

    pipeline: wgpu::RenderPipeline,
    additive_pipeline: wgpu::RenderPipeline,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    /// 截图那条离屏重画路径要自己造一份 globals bind group，
    /// 所以布局必须留着（`globals_bind_group` 里的布局拿不出来）。
    globals_bind_group_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    /// 所有 sprite 贴图共享同一个采样器，避免每张贴图新建一份（DX12 上限 2048 个采样器）。
    sprite_sampler: wgpu::Sampler,

    /// 3D 持久 GPU 资源（管线、网格表、uniform 缓冲、screen depth）。
    gfx3d: Gfx3d,
    /// 本帧登记、`end_frame` 消费的 3D 提交；`begin_frame` 清空，capture 之后才清。
    stage3d: Stage3d,

    /// 逻辑分辨率（游戏坐标的宽高）。
    ///
    /// 默认取 [`crate::SCREEN_WIDTH`] / [`crate::SCREEN_HEIGHT`]（640×480），
    /// 可用 [`Renderer::set_logical_size`] 换成高清 mod 的分辨率。
    /// CPU 侧所有绘制坐标都以它为准，**与表面像素无关**。
    logical: (u32, u32),
    /// 当前「逻辑 → 表面」变换，`resize` / `set_logical_size` 时重算
    view: ViewTransform,
    /// 是否把逻辑画面等比装进表面（`false` = 改造前的左上角 1:1，仅供对照）
    fit_to_surface: bool,

    vertex_buffer: wgpu::Buffer,
    /// 顶点缓冲当前容量（顶点数，不是字节）
    vertex_capacity: usize,
    /// 本帧累积的顶点
    vertices: Vec<Vertex>,
    /// 本帧的批次
    batches: Vec<Batch>,

    textures: Vec<Option<GpuTexture>>,
    /// 已释放可复用的 `textures` 下标池，防止长会话或频繁切屏时槽位无限增长。
    free_slots: Vec<u32>,
    /// `upload_cached` 的**常驻 LRU 缓存**（key → 同一张 GPU 贴图，含引用计数与估算字节）。
    /// 缓存自持 1 份引用：场景全部释放后条目仍常驻可命中，直到 LRU 淘汰 /
    /// [`Self::clear_cached_textures`] / `Renderer` 析构（docs/163）。
    /// `tex_cache::clear()` 只清 CPU 解码缓存，**不**直接动它（见 docs/160 / docs/163）。
    upload_cache: UploadCache,
    /// 纯色四边形共用的 1×1 白贴图句柄（延迟创建，见 [`Self::solid_texture`]）。
    white_texture: Option<TextureId>,

    /// `begin_frame` 里拿到的帧资源，`end_frame` 消费掉
    frame: Option<FrameTarget>,

    /// 下一次 `end_frame` 要不要顺手把这一帧读回 CPU（见 [`Self::request_capture`]）。
    ///
    /// 用「标志位 + 帧末执行」而不是「调用时立刻读」的理由写在
    /// [`Self::request_capture`] 的文档里 —— 核心是**只能在 `end_frame`
    /// 内部拿到本帧的顶点**，调用方随时读会读到上一帧甚至空帧。
    capture_pending: bool,
    /// 上一帧读回的像素，等 [`Self::take_capture`] 取走。
    last_capture: Option<CapturedFrame>,
}

/// 一帧读回 CPU 的像素。
///
/// 尺寸是**逻辑分辨率**（默认 640×480），不是窗口像素 —— 理由见
/// [`Renderer::request_capture`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedFrame {
    /// 宽（逻辑像素）
    pub width: u32,
    /// 高（逻辑像素）
    pub height: u32,
    /// RGBA8，行优先、无行尾填充（可直接交给 PNG 编码器）。
    ///
    /// 长度恒为 `width * height * 4`。
    pub rgba: Vec<u8>,
}

/// 把 GPU 读回时「行尾按 256 字节对齐」的填充剪掉，得到紧凑的 RGBA8。
///
/// # 为什么单独抽成一个函数
///
/// `copy_texture_to_buffer` 要求 `bytes_per_row` 是
/// [`wgpu::COPY_BYTES_PER_ROW_ALIGNMENT`]（256）的整数倍。640 像素宽时
/// 每行 2560 字节**恰好**对齐；但只要逻辑宽度不是 64 的倍数（例如
/// [`crate::set_logical_size`] 换成别的分辨率），每行就会多出填充字节。
///
/// 这段逻辑**在 GPU 之外完全可以测**，而 `capture_frame_offscreen` 本身
/// 需要一个真 `Renderer`（要窗口 + GPU），在 CI 里跑不了。抽出来之后
/// 边界（无填充 / 有填充 / 单行 / 空）都能用纯 CPU 钉住。
///
/// # 参数
///
/// * `data` —— GPU 映射出来的原始字节（含每行填充）
/// * `padded` —— 每行实际字节数（含填充）
/// * `unpadded` —— 每行有效字节数（`width * 4`）
/// * `rows` —— 行数（`height`）
fn strip_row_padding(data: &[u8], padded: u32, unpadded: u32, rows: u32) -> Vec<u8> {
    let (padded, unpadded, rows) = (padded as usize, unpadded as usize, rows as usize);
    let mut out = Vec::with_capacity(unpadded * rows);
    for row in 0..rows {
        let start = row * padded;
        let end = start + unpadded;
        // 越界说明调用方给的尺寸与实际数据不符：宁可截断也不要 panic ——
        // 截图是诊断能力，不该因为一次算错就把游戏弄崩。
        if end <= data.len() {
            out.extend_from_slice(&data[start..end]);
        } else if start < data.len() {
            out.extend_from_slice(&data[start..]);
        }
    }
    out
}

/// 把交换链读回的 BGRA8 像素就地重排为 PNG 编码器期望的 RGBA8。
///
/// Windows DXGI 表面通常使用 `Bgra8Unorm` / `Bgra8UnormSrgb`；若直接把字节交给
/// PNG 编码器会导致 R/B 通道反转（蓝色偏红/洋红）。非 BGRA8 格式原样保留。
fn swizzle_bgra_to_rgba_if_needed(format: wgpu::TextureFormat, pixels: &mut [u8]) {
    if matches!(
        format,
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
    ) {
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
    }
}

impl Renderer {
    /// 建立渲染器：surface + adapter + device + 管线。
    ///
    /// 与任务书里的 `-> Self` 不同，这里返回 `Result`：没有 GPU、没有
    /// 显示器、驱动不支持时应当能优雅报错，而不是 panic 掉整个程序。
    pub fn new(window: Arc<Window>) -> Result<Self, RenderError> {
        // 注意：本仓库 vendor 的 wgpu 24.0.5 里 `Instance::new` 收的是**引用**
        // （`&InstanceDescriptor`），传值会报 E0308。按 vendor 源码为准。
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());

        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| RenderError::Surface(e.to_string()))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            force_fallback_adapter: false,
            compatible_surface: Some(&surface),
        }))
        .ok_or(RenderError::NoAdapter)?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("rt-gfx device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .map_err(|e| RenderError::Device(e.to_string()))?;

        let size = window.inner_size();
        let (width, height) = (size.width.max(1), size.height.max(1));

        let caps = surface.get_capabilities(&adapter);
        // 优先取非 sRGB 格式：贴图字节可以原样透传，颜色最接近原始资源
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        // ---- 全局 uniform（屏幕尺寸）----
        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt-gfx globals layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt-gfx globals bind group"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buffer.as_entire_binding(),
            }],
        });
        // ---- 贴图绑定组布局（group 1）----
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt-gfx texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx vertices"),
            size: (INITIAL_VERTEX_CAP * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let pipeline = build_pipeline(&device, &globals_layout, &texture_layout, format);
        let additive_pipeline = build_pipeline_with_blend(
            &device,
            &globals_layout,
            &texture_layout,
            format,
            wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            },
        );

        // 逻辑分辨率默认 640×480（原版的画面尺寸），起始视口按当前表面算。
        // 表面尺寸此刻已确定（窗口刚建好），所以第一帧就是正确的铺法 ——
        // 不必等第一次 `Resized`，否则会先闪一帧左上角 1:1 的画面。
        let logical = (crate::SCREEN_WIDTH, crate::SCREEN_HEIGHT);
        let view = ViewTransform::letterbox(logical.0, logical.1, width, height);

        let sprite_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rt-gfx sprite sampler"),
            // 像素画：放大用最近邻，避免糊边
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        // 3D 子模块共享同一个 device / texture_layout / surface 格式；纹理布局来自
        // 上面的 2D 贴图布局，故不会改变 2D 采样器或 2D 管线。
        let gfx3d = Gfx3d::new(&device, &texture_layout, format);

        let renderer = Self {
            device,
            queue,
            surface,
            config,
            pipeline,
            additive_pipeline,
            globals_buffer,
            globals_bind_group,
            globals_bind_group_layout: globals_layout,
            texture_layout,
            sprite_sampler,
            gfx3d,
            stage3d: Stage3d::new(),
            logical,
            view,
            fit_to_surface: true,
            vertex_buffer,
            vertex_capacity: INITIAL_VERTEX_CAP,
            vertices: Vec::new(),
            batches: Vec::new(),
            textures: Vec::new(),
            free_slots: Vec::new(),
            upload_cache: UploadCache::new(),
            white_texture: None,
            frame: None,
            capture_pending: false,
            last_capture: None,
        };
        renderer.write_globals();
        Ok(renderer)
    }

    /// 上传一张 RGBA8 贴图，返回句柄（**独立**一张，不参与 [`Self::upload_cached`] 的常驻缓存）。
    pub fn upload(&mut self, surf: &fmt_image::Surface) -> TextureId {
        self.upload_raw(surf)
    }

    /// 按 `key` 共享上传，并让 GPU 贴图**常驻**在有界 LRU 里（docs/160 / docs/163）：
    ///
    /// * 命中（同一 key 已在常驻表里，哪怕所有场景都已释放、只剩缓存自持的 1 份）：
    ///   不做任何 `create_texture` / `write_texture`，直接返回同一个 [`TextureId`] 并把引用数 +1。
    /// * 未命中：走一次**独立新槽位**的上传并登记（`refs = 2`：缓存自持 1 + 调用方 1）。
    /// * 场景用完后 [`Self::free_texture`] **恰好一次**：`refs` 减 1；减到 1（只剩缓存自持）
    ///   时 GPU 贴图与 `TextureId` 都保留，下次同 key 仍可命中。真正删除只发生在 LRU 淘汰 /
    ///   [`Self::clear_cached_textures`] / `Renderer` 析构。
    ///
    /// # 引用计数约定
    ///
    /// 每次调用（无论命中还是新建）都算调用方拿到 **1 份**引用；调用方不再使用时必须
    /// [`Self::free_texture`] **恰好一次**。额外的 `free_texture` 返回 `NotHeld` 且不做任何事
    /// （不会把缓存自持的那一份减掉）。调用方每少释放一次，条目就一直被它“持有”，
    /// 淘汰时只能 `retired` 延迟删除，直到 `Renderer` 析构才回收。
    ///
    /// # 上限
    ///
    /// 默认 [`DEFAULT_UPLOAD_CACHE_MAX_ENTRIES`] 条 / [`DEFAULT_UPLOAD_CACHE_MAX_BYTES`] 估算字节，
    /// 可用 [`Self::set_upload_cache_limits`] 配置。上限为 0 或单张超过字节上限时退化成普通
    /// [`Self::upload`] 的单持有者语义（不登记、`free_texture` 立即回收）。超限时按
    /// `last_used` 最旧优先淘汰；仍被场景持有的条目不删，只标记延迟删除（见 [`UploadCache`]）。
    ///
    /// # key 的约定
    ///
    /// `key` 必须唯一标识像素内容：贴图名 + 解码选项（默认选项就是小写贴图名；
    /// 非默认 `DecodeOptions` 必须带 `#tbm16=…` 这类后缀，见 `tex_cache::gpu_cache_key`）。
    /// 命中时**不**比较 `surf` 的像素或尺寸 —— 以 key 为准，对同一 key 传入另一张图是调用方的 bug。
    /// key 为空时退化成普通 [`Self::upload`]（每次新句柄、不计引用）。
    /// key 按 ASCII 小写归一（`PVEFF00.T32` == `pveff00.t32`）。
    ///
    /// # 为什么缓存句柄不能 `update_texture`
    ///
    /// 共享 / 常驻句柄可能同时被多个场景（或缓存本身）持有；原地覆盖会改到别人的画面，
    /// 所以 [`Self::update_texture`] 对缓存句柄（含已 `retired` 的）返回 `false`。
    /// 需要逐帧改内容的图层（文字画布、影片、地图文字）继续用普通 [`Self::upload`] + `update_texture`；
    /// 内容随状态变化但离散切换的图层（背景 / 立绘 / 名条 / 小头像）改为按内容 key 走 `upload_cached`。
    pub fn upload_cached(&mut self, key: &str, surf: &fmt_image::Surface) -> TextureId {
        if key.is_empty() {
            // 空 key 退化：普通 upload 的单持有者语义（每次新句柄、free_texture 立即回收）。
            return self.upload(surf);
        }
        if let Some(id) = self.upload_cache.acquire(key) {
            return id;
        }
        let bytes = upload_cache_bytes(surf);
        if !self.upload_cache.admits(bytes) {
            // 缓存关闭（上限 0）或单张超过字节上限：不登记，按普通 upload 处理。
            return self.upload(surf);
        }
        // 缓存句柄用**全新**槽位（不复用 free_slots）：淘汰 / 清空后的 TextureId 永不复用。
        let id = self.upload_raw_fresh(surf);
        let trash = self.upload_cache.insert_new(key, id, bytes);
        self.delete_cached_slots(trash);
        id
    }

    /// 普通 `upload` 的物理上传：允许复用旧 `upload` 释放出来的 `free_slots` 槽位。
    fn upload_raw(&mut self, surf: &fmt_image::Surface) -> TextureId {
        self.upload_raw_inner(surf, true)
    }

    /// 缓存条目的物理上传：**不**复用 `free_slots`（`TextureId` 永不复用，避免旧句柄 ABA）。
    fn upload_raw_fresh(&mut self, surf: &fmt_image::Surface) -> TextureId {
        self.upload_raw_inner(surf, false)
    }

    /// 真正创建 GPU 纹理并写像素的那一半（不做任何缓存 / 引用计数）。
    ///
    /// `reuse_freed_slots` 只对旧 `upload` 为真：旧 `free_texture` 把槽位推回 `free_slots`
    /// 供下一次旧 `upload` 复用（与改动前逐字相同）。缓存上传永远 `false` → 新槽位只增；
    /// 缓存句柄被淘汰 / 清空后**不**进 `free_slots`，所以它的 `TextureId` 永不复用。
    fn upload_raw_inner(
        &mut self,
        surf: &fmt_image::Surface,
        reuse_freed_slots: bool,
    ) -> TextureId {
        // 与交换链保持一致的 sRGB 性（见模块文档）
        let format = if self.config.format.is_srgb() {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };

        let width = surf.width.max(1);
        let height = surf.height.max(1);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt-gfx sprite"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        if !surf.pixels.is_empty() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &surf.pixels,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(surf.width * 4),
                    rows_per_image: Some(surf.height),
                },
                size,
            );
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt-gfx sprite bind group"),
            layout: &self.texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sprite_sampler),
                },
            ],
        });

        let gpu_tex = GpuTexture {
            bind_group,
            width: surf.width,
            height: surf.height,
            _texture: texture,
            _view: view,
        };
        let reused_slot = if reuse_freed_slots {
            self.free_slots.pop()
        } else {
            None
        };
        if let Some(slot_idx) = reused_slot {
            self.textures[slot_idx as usize] = Some(gpu_tex);
            TextureId(slot_idx)
        } else {
            let id = TextureId(self.textures.len() as u32);
            self.textures.push(Some(gpu_tex));
            id
        }
    }

    /// 物理回收 `UploadCache` 交回的槽位：**不**归还 `free_slots`（`TextureId` 永不复用）。
    fn delete_cached_slots(&mut self, ids: impl IntoIterator<Item = TextureId>) {
        for id in ids {
            let idx = id.0 as usize;
            if let Some(slot) = self.textures.get_mut(idx) {
                // 不 push 进 free_slots：被淘汰 / 清空的缓存 id 不能被之后的新上传复用。
                let _ = slot.take();
            }
        }
    }

    /// 释放一张已上传的贴图（幂等：无效或已释放的句柄安全忽略）。
    ///
    /// 先查 [`UploadCache`]（docs/160 / docs/163）：
    /// * 旧 [`Self::upload`] 的句柄不归表管（`NotCached`）→ 立即回收槽位并归还 `free_slots`
    ///   （与改动前逐字相同）；
    /// * [`Self::upload_cached`] 的句柄：只减**场景自己那份**引用（`StillReferenced`）→ 直接返回，
    ///   **不**回收槽位；场景全部释放后缓存仍自持 1 份，GPU 贴图与 `TextureId` 常驻可命中；
    /// * 缓存自持的那一份已被淘汰 / 清空（`LastReference`）→ 回收槽位，但**不**归还 `free_slots`
    ///   （`TextureId` 永不复用）；
    /// * 归缓存管但调用方并未持有（`NotHeld`，多释放一次）→ 幂等空操作，不删也不减缓存自持的那份。
    ///
    /// 所以每次 `upload_cached` 必须配且只配一次 `free_texture`。
    pub fn free_texture(&mut self, id: TextureId) {
        // 纯色四边形共用的 1×1 白图是渲染器自己持有的，**不回收**：
        // 它被误释放之后 [`Self::draw_solid`] 会静默什么都不画（贴图槽位查不到就跳过），
        // 那种失败没有报错、只有「某个黑遮罩凭空消失」。宁可漏释放 1 个像素。
        if Some(id) == self.white_texture {
            return;
        }
        match self.upload_cache.release(id) {
            ReleaseOutcome::StillReferenced(_) | ReleaseOutcome::NotHeld => return,
            ReleaseOutcome::LastReference => {
                // 缓存淘汰 / 清空 / 降上限后的物理删除：不归还 free_slots（TextureId 永不复用）。
                self.delete_cached_slots([id]);
                return;
            }
            ReleaseOutcome::NotCached => {}
        }
        let idx = id.0 as usize;
        if let Some(slot) = self.textures.get_mut(idx) {
            if slot.take().is_some() {
                self.free_slots.push(id.0);
            }
        }
    }

    /// 用新的像素内容覆盖一张**已存在**的贴图，尺寸必须完全相同。
    ///
    /// # 为什么需要这个（而不是「再 `upload` 一次」）
    ///
    /// [`upload`](Self::upload) 每次都新建 `wgpu::Texture` + `Sampler` + `BindGroup`，
    /// 旧的**没有任何回收路径**（`textures` 只增不减）。对「一次上传、长期使用」的
    /// UI 贴图这没问题；但对**每帧内容都在变**的图层（打字机正文、滚动列表）
    /// 就是灾难：640×480 RGBA 是 1.2 MB，60 fps 下每秒 72 MB，
    /// 几秒内就堆到几百张纹理。
    ///
    /// 而且它的失败方式是**静默**的：GPU 资源耗尽后 `create_bind_group` 返回的
    /// 绑定组会让绘制直接不出现，没有任何错误码 —— 表现是「文字层消失」，
    /// 但 CPU 侧一切正常（画布有像素、sprite 在列表里）。
    /// 这个坑真的踩到了：见 `apps/desktop/src/modes/adv.rs` 的注释。
    ///
    /// # 返回
    ///
    /// `true` 表示更新成功；`false` 表示句柄无效或**尺寸变了**
    /// （调用方应当改用 `upload` 新建一张）。尺寸不一致时**不做任何写入**，
    /// 避免越界或局部更新的半张图。
    ///
    /// [`Self::upload_cached`] 的共享 / 常驻句柄（含已 `retired` 的）**不可**原地覆盖
    /// （会同时改到其它持有者或缓存里的画面），一律返回 `false`；调用方若仍走
    /// 「upload 新图 + free 旧图」回退，旧的缓存引用被正常释放（refs 减 1，槽位由缓存保留）。
    pub fn update_texture(&mut self, id: TextureId, surf: &fmt_image::Surface) -> bool {
        if self.upload_cache.is_cached(id) {
            return false;
        }
        let Some(t) = self.textures.get(id.0 as usize).and_then(|o| o.as_ref()) else {
            return false;
        };
        if t.width != surf.width || t.height != surf.height {
            return false;
        }
        if surf.pixels.is_empty() {
            return false;
        }
        let size = wgpu::Extent3d {
            width: surf.width.max(1),
            height: surf.height.max(1),
            depth_or_array_layers: 1,
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t._texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &surf.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(surf.width * 4),
                rows_per_image: Some(surf.height),
            },
            size,
        );
        true
    }

    /// 该贴图的像素尺寸；句柄无效或已释放返回 `None`。
    pub fn texture_size(&self, id: TextureId) -> Option<(u32, u32)> {
        self.textures
            .get(id.0 as usize)
            .and_then(|o| o.as_ref())
            .map(|t| (t.width, t.height))
    }

    /// 当前活跃（未释放）的贴图数量。
    pub fn texture_count(&self) -> usize {
        self.textures.iter().filter(|t| t.is_some()).count()
    }

    /// 诊断/测试：`key` 对应的共享 GPU 贴图当前有多少个持有者（无条目 = `None`）。
    /// 大小写不敏感，与 [`Self::upload_cached`] 同一套 key 归一。
    /// **含缓存自持的 1 份**：`Some(1)` = 场景都已释放、仅常驻；`Some(2)` = 缓存 + 1 个场景。
    pub fn cached_texture_refs(&self, key: &str) -> Option<usize> {
        self.upload_cache.refs(key)
    }

    /// 诊断/测试：当前可命中的常驻 GPU 贴图 key 数量（场景释放不会让它归零；
    /// 只有 LRU 淘汰 / [`Self::clear_cached_textures`] 才减少）。
    pub fn cached_texture_key_count(&self) -> usize {
        self.upload_cache.len()
    }

    /// 诊断/测试：常驻缓存当前占用的估算字节数（RGBA8 像素，不含已 `retired` 的延迟删除条目）。
    pub fn cached_texture_bytes(&self) -> usize {
        self.upload_cache.bytes()
    }

    /// 诊断/测试：缓存表里还剩多少个句柄（含已 `retired`、等最后一次 `free_texture` 的条目）。
    pub fn cached_texture_live_count(&self) -> usize {
        self.upload_cache.live_len()
    }

    /// 诊断/测试：`(hits, misses, evictions)`。`misses` = 真正上传并登记的条数，
    /// `hits` = 命中复用（未上传）的次数，`evictions` = 因超限 / 降上限离开常驻集合的条目数。
    pub fn cached_texture_counters(&self) -> (u64, u64, u64) {
        self.upload_cache.counters()
    }

    /// 诊断/测试：这个句柄是否归常驻缓存管（含已 `retired` 的）。
    pub fn is_cached_texture(&self, id: TextureId) -> bool {
        self.upload_cache.is_cached(id)
    }

    /// 设定常驻 GPU 上传缓存的上限：条目数与估算字节数（见 [`UploadCache`]）。
    ///
    /// 立即按 LRU 淘汰多余条目：`refs == 1` 的立即删 GPU 槽位；仍被场景持有的只标记
    /// `retired`（延迟删除），不会删掉正在画的贴图。`max_entries == 0` 或 `max_bytes == 0`
    /// 等价于关闭缓存：之后的 `upload_cached` 退化为普通 `upload`（已登记的条目会被清空）。
    pub fn set_upload_cache_limits(&mut self, max_entries: usize, max_bytes: usize) {
        let trash = self.upload_cache.set_limits(max_entries, max_bytes);
        self.delete_cached_slots(trash);
    }

    /// 清空常驻 GPU 上传缓存，返回**立即**删除的句柄数。
    ///
    /// 条目立即从可命中集合摘除：`refs == 1`（场景都已 drain）的句柄立即删除 wgpu 纹理；
    /// 仍被场景持有的（`refs > 1`）只标记 `retired` 延迟删除 —— 等最后一次
    /// [`Self::free_texture`] 才真正删，绝不删仍被画着的贴图。被删 / `retired` 的
    /// `TextureId` 永不复用。
    ///
    /// **调用时机**：只在场景已 drain 的 teardown 时机调用 —— `AdvScene::release_gpu`（在逐条
    /// `free_texture` 之后）、title 换阶段 / 回标题且所有阶段都已释放之后；`Renderer` 自身析构
    /// 时全部随 `textures` 释放，无需调用。`tex_cache::clear()`（纯 CPU）不能也无需直接调它。
    pub fn clear_cached_textures(&mut self) -> usize {
        let trash = self.upload_cache.clear();
        let n = trash.len();
        self.delete_cached_slots(trash);
        n
    }

    /// 上传一个静态 3D 网格（`TriangleList`、u32 索引），返回带代次的句柄。
    ///
    /// 顶点格式是 [`MeshVertex`]（位置/法线/UV，32 字节）；同一份顶点缓冲供本帧
    /// 所有 3D 绘制复用，**不要每帧重建**。成功返回的句柄必须与 [`Self::free_mesh3d`]
    /// 配对（或随 Renderer 析构回收）；`free_mesh3d` 只释放网格，不触碰贴图句柄。
    ///
    /// # 错误
    ///
    /// 空顶点、空索引、索引数不是 3 的倍数、索引越界或尺寸溢出时返回可读错误；
    /// 失败不会留下半成品 GPU 资源，也没有副作用。
    pub fn create_mesh3d(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
    ) -> Result<MeshHandle, String> {
        self.gfx3d
            .create_mesh(&self.device, &self.queue, vertices, indices)
    }

    /// 释放一个 3D 网格。无效/过期/重复释放的句柄是幂等空操作；释放后旧句柄立即失效。
    pub fn free_mesh3d(&mut self, handle: MeshHandle) {
        self.gfx3d.free_mesh(handle);
    }

    /// 设置本帧 3D 相机（`begin_frame` 之后调用；下一帧 `begin_frame` 会清空）。
    ///
    /// 投影由 `view` / `fov_y_rad` / `near` / `far` 与当前**逻辑分辨率**的宽高比在
    /// 渲染器内构造（见 [`Camera3d`]），因此屏幕与 capture 的投影始终一致，不随窗口比例变形。
    pub fn set_camera3d(&mut self, camera: Camera3d) {
        self.stage3d.camera = Some(camera);
    }

    /// 设置本帧 3D 平行光，最多使用前两条（[`crate::renderer3d::MAX_LIGHTS3D`]）。
    ///
    /// 超出两条的部分被静默截断（不 panic、不每帧打印日志）；少于两条时其余槽位按
    /// 零光贡献处理。灯光在下一帧 `begin_frame` 清空，需要每帧重新设置。
    pub fn set_lights3d(&mut self, lights: &[Light3d]) {
        self.stage3d.set_lights(lights);
    }

    /// 登记一次本帧 3D 网格绘制：在 `begin_frame` 之后、`end_frame` 之前调用。
    ///
    /// 只是 CPU 入队，不立即开 pass；真正的 3D pass 在 `end_frame` 里先于 2D HUD 录制。
    /// 本帧之外的调用、或失效的网格句柄会被忽略。`texture = None` 时自动取内部
    /// 1×1 白纹理（[`Self::solid_texture`] 的同一份句柄，勿释放）。贴图在 `end_frame`
    /// 时已失效的绘制会被跳过。
    pub fn draw_mesh3d(&mut self, draw: MeshDraw) {
        if self.frame.is_none() || !self.gfx3d.is_mesh_valid(draw.mesh) {
            return;
        }
        let MeshDraw {
            mesh,
            texture,
            model,
            material,
        } = draw;
        let texture = match texture {
            Some(id) => id,
            None => self.solid_texture(),
        };
        self.stage3d.draws.push(StagedMeshDraw {
            mesh,
            texture,
            model,
            material,
        });
    }

    /// 当前帧真正可画的 3D 绘制下标：有相机、网格句柄有效、贴图槽位仍有 GPU 资源。
    fn active_3d_draws(&self) -> Vec<usize> {
        if self.stage3d.camera.is_none() || self.stage3d.draws.is_empty() {
            return Vec::new();
        }
        self.stage3d
            .draws
            .iter()
            .enumerate()
            .filter_map(|(index, draw)| {
                if !self.gfx3d.is_mesh_valid(draw.mesh) {
                    return None;
                }
                self.textures
                    .get(draw.texture.0 as usize)
                    .and_then(|tex| tex.as_ref())
                    .is_some()
                    .then_some(index)
            })
            .collect()
    }

    /// 写本帧 3D uniform 缓冲（frame + active object）。无有效 3D 时不碰 GPU 缓冲。
    fn prepare_3d(&mut self) -> Option<Prepared3d> {
        let active = self.active_3d_draws();
        if active.is_empty() {
            return None;
        }
        let wrote = self.gfx3d.prepare_frame(
            &self.device,
            &self.queue,
            self.logical,
            &self.stage3d,
            &active,
        );
        wrote.then_some(Prepared3d { active })
    }

    /// 开始一帧：拿交换链图像、建编码器、清空上帧的顶点。
    ///
    /// 返回 `false` 表示本帧没拿到图像（窗口最小化 / 交换链过期），
    /// 调用方直接跳过绘制即可。
    pub fn begin_frame(&mut self) -> bool {
        // 上一帧没有 end_frame 就直接丢弃，避免状态泄漏
        self.vertices.clear();
        self.batches.clear();
        self.stage3d.clear();
        self.frame = None;

        let surface_texture = match self.surface.get_current_texture() {
            Ok(tex) => tex,
            Err(wgpu::SurfaceError::Outdated | wgpu::SurfaceError::Lost) => {
                // 窗口尺寸变了 / 交换链失效：重配一次，下一帧再来
                self.surface.configure(&self.device, &self.config);
                // depth 与表面目标绑定；重配后让它失效，下一次真正画 3D 时再懒建。
                self.gfx3d.invalidate_depth();
                return false;
            }
            Err(_) => return false,
        };

        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rt-gfx frame"),
            });

        self.frame = Some(FrameTarget {
            encoder,
            view,
            surface: surface_texture,
        });
        true
    }

    /// 画一个 sprite：把贴图整张贴到屏幕 `(x, y)`，尺寸取贴图自身大小。
    pub fn draw(&mut self, id: TextureId, x: f32, y: f32) {
        let Some((w, h)) = self.texture_size(id) else {
            return;
        };
        self.draw_sized(id, x, y, w as f32, h as f32);
    }

    /// 画一个 sprite，并显式指定绘制尺寸（像素）。
    pub fn draw_sized(&mut self, id: TextureId, x: f32, y: f32, w: f32, h: f32) {
        self.draw_uv(id, x, y, w, h, [0.0, 0.0, 1.0, 1.0]);
    }

    /// 画贴图的一部分：`uv` 是 `(u0, v0, u1, v1)`，归一化 0..1。
    ///
    /// 用 [`SpriteDraw::clipped`](crate::SpriteDraw::clipped) 生成 UV。
    /// 这让"一张 T32 里有多个逻辑部件"时能只显示其中一块
    /// （见 `docs/22-UI分层细化.md`）。
    ///
    /// 这是**原样显示**：不透明、不着色。要透明度用 [`Self::draw_uv_alpha`]，
    /// 要乘算颜色用 [`Self::draw_uv_tinted`]。
    pub fn draw_uv(&mut self, id: TextureId, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4]) {
        self.draw_uv_tinted(id, Rect::new(x, y, w, h), uv, NO_TINT);
    }

    /// 画贴图的一部分，并乘一个 0..=255 的透明度。
    ///
    /// `alpha == 255` 与 [`Self::draw_uv`] 逐位等价（[`alpha_to_factor`] 精确保 1.0），
    /// `alpha == 0` 完全不可见。这是 `.rat` 的 `diffuse` A 通道落到屏幕上的入口。
    pub fn draw_uv_alpha(&mut self, id: TextureId, dest: Rect, uv: [f32; 4], alpha: u8) {
        self.draw_uv_tinted(id, dest, uv, [1.0, 1.0, 1.0, alpha_to_factor(alpha)]);
    }

    /// 指定混合模式画贴图的一部分并乘透明度（`BlendMode::Additive` 对应 `flags & 2 != 0`）。
    pub fn draw_uv_alpha_blend(
        &mut self,
        id: TextureId,
        dest: Rect,
        uv: [f32; 4],
        alpha: u8,
        blend: BlendMode,
    ) {
        self.draw_uv_tinted_blend(
            id,
            dest,
            uv,
            [1.0, 1.0, 1.0, alpha_to_factor(alpha)],
            blend,
        );
    }

    /// 画贴图的一部分，并乘一个 RGBA 颜色（各项 0..=1）。
    ///
    /// 颜色是**乘算**而非覆盖：`255` 白的贴图乘 `[1,0,0,1]` 得到红，
    /// 贴图自身的 alpha 仍然保留。未来的选中态高亮、整体淡出都走这里。
    pub fn draw_uv_tinted(&mut self, id: TextureId, dest: Rect, uv: [f32; 4], tint: [f32; 4]) {
        self.draw_uv_tinted_blend(id, dest, uv, tint, BlendMode::Alpha);
    }

    /// 取「纯色四边形共用的 1×1 白贴图」句柄，**第一次调用时**才创建。
    ///
    /// # 为什么用 1×1 白图，而不是新加一条管线
    ///
    /// 原版 `.prm` 画出来是纯色，原因正是「它没有纹理名 → 材质 stage 采到空闲纹理
    /// （D3D 语义 = 纯白）→ `MODULATE(白, 顶点色) = 顶点色`」。
    /// 用同一套「白图 × 顶点色」在 GPU 上复现它，**不需要**新管线、新 bind group
    /// 或新 shader：已有的 tint 通道（顶点色，[`Vertex::color`]）一直在干这件事。
    ///
    /// 与 [`Self::upload`] 造出来的贴图一样，它占一个真实槽位；调用方**不要**去
    /// 释放它（也没有办法拿到它的所有权），换场时它会一直留着 —— 1×1 的代价可以忽略。
    pub fn solid_texture(&mut self) -> TextureId {
        if let Some(id) = self.white_texture {
            return id;
        }
        let surf = fmt_image::Surface {
            width: 1,
            height: 1,
            pixels: vec![255, 255, 255, 255],
        };
        let id = self.upload(&surf);
        self.white_texture = Some(id);
        id
    }

    /// 画一个**无贴图**的实色四边形（`.prm` 的等价物）。
    ///
    /// * `dest` —— 目标矩形（游戏坐标，由 `rt-rat-scene` 的 `SceneQuad::dest` 直接搬来）
    /// * `rgba` —— 各项 `0..=255` 的颜色。**这里接受的已经是最终 alpha**；
    ///   「颜色 A × `SpriteDraw::alpha`」的相乘发生在 `window.rs` 的绘制循环里。
    /// * `blend` —— [`BlendMode::Alpha`]（`INVSRCALPHA`）或 [`BlendMode::Additive`]
    ///   （`DESTBLEND = ONE`，`.prm` 的 `state & 0x2`）。
    ///
    /// 顶点色是「纯白贴图 × rgba」，与贴图路线的 tint 走同一条通道，
    /// 所以**顺序与批次合并规则完全不变**：连续两个同色/不同色的纯色四边形
    /// 会共用同一个批次（它们用的是同一张白贴图）。
    pub fn draw_solid(&mut self, dest: Rect, rgba: [u8; 4], blend: BlendMode) {
        let id = self.solid_texture();
        let tint = [
            f32::from(rgba[0]) / 255.0,
            f32::from(rgba[1]) / 255.0,
            f32::from(rgba[2]) / 255.0,
            alpha_to_factor(rgba[3]),
        ];
        self.draw_uv_tinted_blend(id, dest, [0.0, 0.0, 1.0, 1.0], tint, blend);
    }

    fn draw_uv_tinted_blend(
        &mut self,
        id: TextureId,
        dest: Rect,
        uv: [f32; 4],
        tint: [f32; 4],
        blend: BlendMode,
    ) {
        if self.frame.is_none()
            || self
                .textures
                .get(id.0 as usize)
                .and_then(|o| o.as_ref())
                .is_none()
        {
            return;
        }

        let base = self.vertices.len() as u32;
        let quad = Vertex::quad(dest, uv, tint);
        self.vertices.extend_from_slice(&quad);

        // 与上一个批次同纹理且同混合模式就合并，减少 draw call。
        // 注意**不能**因为 tint 不同就断批次：tint 在顶点里，不是批次状态。
        match self.batches.last_mut() {
            Some(last) if last.texture == id && last.blend == blend => last.range.end = base + 6,
            _ => self.batches.push(Batch {
                texture: id,
                blend,
                range: base..base + 6,
            }),
        }
    }

    /// 结束一帧：写顶点/3D uniform、按需录 3D pass 与 2D pass、提交并 present。
    pub fn end_frame(&mut self) {
        let Some(FrameTarget {
            mut encoder,
            view,
            surface,
        }) = self.frame.take()
        else {
            return;
        };

        if !self.vertices.is_empty() {
            self.ensure_vertex_capacity(self.vertices.len());
            self.queue
                .write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&self.vertices));
        }

        // 3D uniform 必须先写完；screen depth 在真正有 3D 提交时才分配/重建。
        let prepared3d = self.prepare_3d();
        if prepared3d.is_some() {
            let (width, height) = (self.config.width, self.config.height);
            self.gfx3d.ensure_depth(&self.device, width, height);
        }

        // 可选的第一段：3D（color Clear + depth Clear）。viewport 与 2D 共用
        // image_rect()，黑边与等比缩放同 2D 完全一致。
        let mut drew_3d = false;
        if let Some(prepared) = prepared3d.as_ref() {
            let viewport = viewport_for_rect(
                self.view.image_rect(),
                self.config.width,
                self.config.height,
            );
            if let (Some(viewport), Some(depth)) = (viewport, self.gfx3d.depth.as_ref()) {
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("rt-gfx 3d pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                // 背景：深灰蓝，方便看出透明区域的边缘
                                load: wgpu::LoadOp::Clear(BACKGROUND_CLEAR),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(
                            wgpu::RenderPassDepthStencilAttachment {
                                view: &depth.view,
                                depth_ops: Some(wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(1.0),
                                    store: wgpu::StoreOp::Store,
                                }),
                                stencil_ops: None,
                            },
                        ),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    pass.set_viewport(
                        viewport.x,
                        viewport.y,
                        viewport.w,
                        viewport.h,
                        0.0,
                        1.0,
                    );
                    pass.set_scissor_rect(
                        viewport.scissor_x,
                        viewport.scissor_y,
                        viewport.scissor_w,
                        viewport.scissor_h,
                    );
                    record_3d_batches(
                        &mut pass,
                        &self.gfx3d,
                        &self.textures,
                        &self.stage3d,
                        &prepared.active,
                    );
                }
                drew_3d = true;
            }
        }

        // 第二段（或唯一一段）：2D HUD / sprite。有 3D 时 Load 承接刚画的颜色；
        // 无 3D 时 Clear，和旧版单 pass 路径逐字节相同。
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if drew_3d {
                    "rt-gfx 2d pass (after 3d)"
                } else {
                    "rt-gfx pass"
                }),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: if drew_3d {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(BACKGROUND_CLEAR)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            record_2d_batches(&mut pass, self, &self.globals_bind_group);
        }

        self.queue.submit(Some(encoder.finish()));
        surface.present();

        // ---- 诊断截图：在 present 之后读回 ----
        //
        // 为什么在这里、而不是在 `begin_frame` 或调用方手里：
        //
        // 1. surface texture 只带 `RENDER_ATTACHMENT`（见 `new` 里的
        //    `SurfaceConfiguration.usage`），**不能** `copy_texture_to_buffer`。
        //    要读回只能自己再渲染一张带 `COPY_SRC` 的离屏纹理。
        // 2. 离屏那一遍用的是**同一份** `self.vertices` / `self.batches` / `self.stage3d` ——
        //    也就是刚画到屏幕上、玩家这一帧真正看到的内容。放在
        //    `begin_frame` 之前或者让调用方自己重画，都会与屏幕上的那一帧
        //    存在时间差，截出来的图就**不能**当作「玩家看到了什么」的证据。
        // 3. 放在 `present()` 之后不影响任何现有行为：提交顺序是
        //    「屏幕那一帧 → present → 截图那一遍」，两者互不依赖。
        if self.capture_pending {
            self.capture_pending = false;
            self.last_capture = self.capture_frame_offscreen();
        }

        self.vertices.clear();
        self.batches.clear();
        // 3D 登记也必须在 capture 之后才清：capture 要靠它重放本帧的 3D pass。
        self.stage3d.clear();
    }

    /// 请求「下一次 `end_frame` 顺手截一张图」。
    ///
    /// # 为什么是「请求」而不是「立刻返回像素」
    ///
    /// [`Renderer`] 的画面是**每帧重建**的：`begin_frame` 清空顶点，
    /// 调用方 draw，`end_frame` 才提交。所以任意时刻在外部调用一个
    /// `capture()` 只能拿到「上一帧已经提交完的意图」或者干脆是空缓冲。
    /// 唯一能保证「抓到的是玩家看到的那一帧」的位置，就在 `end_frame` 内部。
    ///
    /// 于是拆成两步：
    ///
    /// ```text
    /// renderer.request_capture();   // 打标志，不阻塞
    /// ... 下一帧 end_frame 内部执行读回 ...
    /// renderer.take_capture()       // 取走 Some(像素) / None(还没到)
    /// ```
    ///
    /// # 尺寸是逻辑分辨率，不是窗口像素
    ///
    /// 640×480 是**游戏坐标系**，也是各模式产出 sprite 坐标的那套；
    /// 窗口可能被拉成 1280×960 或被压扁带黑边。截逻辑分辨率有两个好处：
    ///
    /// * 图与「sprite 该在哪」可以直接对坐标核对（`ui_layout` 的矩形）；
    /// * 与窗口大小无关，换个窗口尺寸截出来的图**逐像素可比**。
    ///
    /// 代价是看不到黑边 —— 那是窗口层的事，不是「游戏画面」的一部分。
    pub fn request_capture(&mut self) {
        self.capture_pending = true;
    }

    /// 取走最近一次截图。没有新图时返回 `None`。
    pub fn take_capture(&mut self) -> Option<CapturedFrame> {
        self.last_capture.take()
    }

    /// 把当前这一帧的 `vertices` / `batches` / `stage3d` 再渲染到一张离屏纹理并读回 CPU。
    ///
    /// 屏幕与 capture 共用 [`record_3d_batches`] / [`record_2d_batches`]；有 3D 时在
    /// 与逻辑分辨率同尺寸的离屏 color 上再建一张 `Depth32Float`，先重放 3D pass
    /// （viewport 铺满整个离屏画布），再以 color Load 重放 2D。无 3D 时保持旧的
    /// 单 pass 2D 路径。`stage3d` 由调用方（`end_frame`）在 capture 返回之后才清空。
    ///
    /// 失败（建纹理/映射超时）返回 `None` 而不是 panic —— 诊断能力不该
    /// 因为显卡怪癖把整个游戏弄挂。
    fn capture_frame_offscreen(&mut self) -> Option<CapturedFrame> {
        let (w, h) = self.logical;
        if w == 0 || h == 0 {
            return None;
        }

        // 离屏纹理格式**必须**与交换链一致：管线是按 `config.format` 建的，
        // 换成别的格式会触发 wgpu 校验错误（pipeline 与 attachment 不匹配）。
        let format = self.config.format;
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt-gfx capture target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());

        // 每行字节数要按 256 对齐（`COPY_BYTES_PER_ROW_ALIGNMENT`），
        // 读回来之后再逐行把填充剪掉 —— 交给 PNG 编码器的必须是紧凑布局。
        let unpadded = w * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx capture readback"),
            size: u64::from(padded) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rt-gfx capture"),
            });

        // 这一遍用的 globals 是**表面的**视口变换（含 letterbox 缩放）。
        // 目标纹理恰好是逻辑尺寸，所以必须换成「铺满自己」的那组参数，
        // 否则截出来会是一张缩在角落里的小图。
        //
        // 做法：临时写一份 `Globals` 到一个小 buffer，仅本遍使用，
        // 不去动 `globals_buffer`（那是下一帧还要用的，改脏了会闪一帧）。
        let capture_globals = Globals {
            screen: [w as f32, h as f32],
            scale: 1.0,
            _pad0: 0.0,
            offset: [0.0, 0.0],
            _pad1: [0.0; 2],
        };
        let capture_globals_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx capture globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(
            &capture_globals_buffer,
            0,
            bytemuck::bytes_of(&capture_globals),
        );
        let capture_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt-gfx capture globals bind group"),
            layout: &self.globals_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: capture_globals_buffer.as_entire_binding(),
            }],
        });

        // 3D uniform 按同一份 stage3d 再写一遍：屏幕帧已经 submit，所以这次写只会
        // 影响下面的离屏 submit。depth 按 capture 的 logical 尺寸单独建，不碰 screen depth。
        let prepared3d = self.prepare_3d();
        let capture_depth = prepared3d
            .as_ref()
            .map(|_| DepthTarget::new(&self.device, w, h));
        let mut drew_3d = false;
        if let Some(prepared) = prepared3d.as_ref() {
            let viewport = viewport_for_rect(Rect::new(0.0, 0.0, w as f32, h as f32), w, h);
            if let (Some(depth), Some(viewport)) = (capture_depth.as_ref(), viewport) {
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("rt-gfx capture 3d pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                // 与 `end_frame` 的清屏色**必须**一致。
                                load: wgpu::LoadOp::Clear(BACKGROUND_CLEAR),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(
                            wgpu::RenderPassDepthStencilAttachment {
                                view: &depth.view,
                                depth_ops: Some(wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(1.0),
                                    store: wgpu::StoreOp::Store,
                                }),
                                stencil_ops: None,
                            },
                        ),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    pass.set_viewport(
                        viewport.x,
                        viewport.y,
                        viewport.w,
                        viewport.h,
                        0.0,
                        1.0,
                    );
                    pass.set_scissor_rect(
                        viewport.scissor_x,
                        viewport.scissor_y,
                        viewport.scissor_w,
                        viewport.scissor_h,
                    );
                    record_3d_batches(
                        &mut pass,
                        &self.gfx3d,
                        &self.textures,
                        &self.stage3d,
                        &prepared.active,
                    );
                }
                drew_3d = true;
            }
        }

        // 2D：无 3D 时 Clear（旧行为）；有 3D 时 Load 承接 3D 颜色，绝不二次清屏。
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rt-gfx capture pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // 与 `end_frame` 的清屏色**必须**一致，否则「这一屏
                        // 什么都没画」时截图会与屏幕颜色不同，误判成渲染缺失。
                        load: if drew_3d {
                            wgpu::LoadOp::Load
                        } else {
                            wgpu::LoadOp::Clear(BACKGROUND_CLEAR)
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            record_2d_batches(&mut pass, self, &capture_bind_group);
        }

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(Some(encoder.finish()));

        // `map_async` 的回调在这里是空实现：下面用 `poll(Wait)` 同步等它完成。
        // 回调里拿不到 `self`（借用冲突），也没有必要 —— 用 poll 等待最简单。
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::Maintain::Wait);

        let data = slice.get_mapped_range();
        let mut rgba = strip_row_padding(&data, padded, unpadded, h);
        drop(data);
        readback.unmap();
        swizzle_bgra_to_rgba_if_needed(format, &mut rgba);

        Some(CapturedFrame {
            width: w,
            height: h,
            rgba,
        })
    }

    /// 窗口尺寸变化后调用：重配交换链并刷新 uniform。
    ///
    /// 逻辑分辨率**保持不变**：缩放/居中参数按新表面重算，所以窗口拉大 =
    /// 画面等比放大，窗口压扁 = 上下留黑边，绝不会拉伸变形。
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        // surface 尺寸变了：screen depth 不能沿用旧尺寸，下一次 3D 帧懒重建。
        self.gfx3d.invalidate_depth();
        self.refresh_view();
        self.write_globals();
    }

    /// 当前交换链尺寸（实际表面像素）。
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// 当前逻辑分辨率（游戏坐标的宽高）。
    pub fn logical_size(&self) -> (u32, u32) {
        self.logical
    }

    /// 替换**逻辑分辨率** —— 给将来的高清 / 超分 mod 留的入口。
    ///
    /// # 它改变了什么、没改变什么
    ///
    /// * **改变**：`logical → 表面` 的缩放系数（画面元素按新分辨率重新铺满），
    ///   以及鼠标换算用的分母（[`Renderer::view`]）。
    /// * **不改变**：任何调用方画的数字。`ui_layout` 的矩形、`bg` 的 640×480、
    ///   `adv_text` 的画布全是逻辑坐标 —— 高清 mod 要换的是**那些资源的尺寸**
    ///   （贴图与布局表本身），而不是让它们去关心窗口像素。
    ///
    /// 也就是说：换成 1280×960 后，原本 `(320, 240)` 的 sprite 仍然落在
    /// **画面正中**（逻辑坐标），而屏幕上它是 2 倍大。
    ///
    /// # 尺寸为 0
    ///
    /// 按 1 处理（与 [`ViewTransform::letterbox`] 一致）：0 会让缩放系数变成
    /// 无穷大，一帧之内整个画面消失，且没有任何显式报错 —— 静默坏掉最难查，
    /// 所以这里直接不给它这个机会。
    pub fn set_logical_size(&mut self, width: u32, height: u32) {
        let next = (width.max(1), height.max(1));
        if next == self.logical {
            return;
        }
        self.logical = next;
        self.refresh_view();
        self.write_globals();
    }

    /// 当前「逻辑 → 表面」变换（含 `scale` / `offset` / 逻辑与表面尺寸）。
    ///
    /// 上层（[`crate::App`]）拿它把光标换回逻辑坐标，保证「画到哪就点到哪」。
    pub fn view(&self) -> ViewTransform {
        self.view
    }

    /// 关掉等比适配，退回改造前的「逻辑坐标 1:1 贴在左上角」。
    ///
    /// 只用于逐像素对照旧行为；正常路径永远开着（全屏靠它铺满）。
    pub fn fit_to_surface(&mut self, yes: bool) {
        if self.fit_to_surface == yes {
            return;
        }
        self.fit_to_surface = yes;
        self.refresh_view();
        self.write_globals();
    }

    /// 按当前逻辑分辨率与表面尺寸重算视口变换。
    fn refresh_view(&mut self) {
        self.view = if self.fit_to_surface {
            ViewTransform::letterbox(
                self.logical.0,
                self.logical.1,
                self.config.width,
                self.config.height,
            )
        } else {
            ViewTransform::identity(
                self.logical.0,
                self.logical.1,
                self.config.width,
                self.config.height,
            )
        };
    }

    /// 把表面尺寸与缩放/偏移写进 uniform。
    fn write_globals(&self) {
        let globals = Globals::from_view(&self.view);
        self.queue
            .write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
    }

    /// 顶点缓冲不够大时按 2 倍扩容。
    fn ensure_vertex_capacity(&mut self, needed: usize) {
        if needed <= self.vertex_capacity {
            return;
        }
        let mut cap = self.vertex_capacity;
        while cap < needed {
            cap *= 2;
        }
        self.vertex_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx vertices"),
            size: (cap * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.vertex_capacity = cap;
    }
}

/// 建 sprite 管线：顶点三属性、alpha 混合、无 depth。
fn build_pipeline(
    device: &wgpu::Device,
    globals_layout: &wgpu::BindGroupLayout,
    texture_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    build_pipeline_with_blend(
        device,
        globals_layout,
        texture_layout,
        format,
        wgpu::BlendState::ALPHA_BLENDING,
    )
}

fn build_pipeline_with_blend(
    device: &wgpu::Device,
    globals_layout: &wgpu::BindGroupLayout,
    texture_layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("rt-gfx sprite shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });

    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("rt-gfx pipeline layout"),
        bind_group_layouts: &[globals_layout, texture_layout],
        push_constant_ranges: &[],
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("rt-gfx sprite pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &Vertex::ATTRS,
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            // 屏幕 Y 向下会让三角形绕序翻转，直接关掉剔除最省事
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // 标准非预乘 alpha 混合：src_alpha / one_minus_src_alpha。
                //
                // 改造前这里手写的就是这两个 `BlendComponent`，逐字段等于
                // `wgpu::BlendState::ALPHA_BLENDING`（见 vendor/wgpu-types
                // `lib.rs:2157`）：color 是 SrcAlpha/OneMinusSrcAlpha/Add，
                // alpha 是 `BlendComponent::OVER` = One/OneMinusSrcAlpha/Add。
                // 换成具名常量纯粹是让「我们本来就在混合」这件事显式化，
                // **没有改变任何混合行为** —— 老画面不会因为这次改动变样。
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

/// sprite 着色器：**逻辑坐标** → 等比缩放 + 居中 → NDC，纹理直接采样，再乘顶点颜色。
///
/// 顶点位置永远是逻辑坐标（640×480 体系）；「逻辑 → 表面像素」的缩放与黑边偏移
/// 来自 [`Globals`]，由 [`ViewTransform`] 算好。表面恰好等于逻辑分辨率时
/// `scale == 1`、`offset == 0`，`pos * scale + offset` 与直接取 `pos` 逐位相同
/// （IEEE 乘 1 加 0 是精确运算），所以 640×480 窗口下的画面与改造前完全一致。
///
/// 顶点颜色是 `.rat` 的 `diffuse` 落到屏幕上的唯一通道（见 [`Vertex::color`]）。
/// 输出用**非预乘** alpha，与管线上的 `BlendState::ALPHA_BLENDING` 配对：
/// 那边按 `SrcAlpha / OneMinusSrcAlpha` 混，这里就不能预乘，否则会暗一圈。
const SHADER: &str = r#"
struct Globals {
    screen: vec2<f32>,
    scale: f32,
    _pad0: f32,
    offset: vec2<f32>,
    _pad1: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var sprite: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
) -> VsOut {
    var out: VsOut;
    // 顶点位置是**逻辑坐标**（640×480 那套），先等比缩放 + 居中换到表面像素，
    // 再由表面像素换到 NDC（左上原点、Y 向下）。
    //
    // 这两步的顺序不能反过来：缩放的是「画面」，居中偏移也是表面像素，
    // 两者必须先合成一个仿射变换，才能保证 x/y 共用同一个 scale（不变形）。
    // 运算顺序与 `ViewTransform::to_ndc`（CPU 侧单测副本）逐字一致 ——
    // 否则「640×480 时逐位相同」的回归保证不成立。
    let surface = pos * globals.scale + globals.offset;
    let ndc = vec2<f32>(
        surface.x / globals.screen.x * 2.0 - 1.0,
        1.0 - surface.y / globals.screen.y * 2.0,
    );
    out.clip = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = uv;
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // 乘算：白 (=1,1,1,1) 时结果与改造前逐位相同
    return textureSample(sprite, samp, in.uv) * in.color;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    /// 顶点布局必须是紧凑的 32 字节（2+2+4 个 f32 = 8 个 f32），与 WGSL 对齐。
    ///
    /// 这个数字**同时**是 `array_stride` 的来源（`build_pipeline` 用
    /// `size_of::<Vertex>()`）。改布局忘了改这里，GPU 会按错的步长取顶点，
    /// 表现为画面撕裂/错位而不是 panic —— 所以必须由测试钉死。
    #[test]
    fn vertex_is_packed_32_bytes() {
        assert_eq!(std::mem::size_of::<Vertex>(), 32);
        assert_eq!(std::mem::align_of::<Vertex>(), 4);
        // 8 个 f32，不多不少
        assert_eq!(
            std::mem::size_of::<Vertex>(),
            8 * std::mem::size_of::<f32>()
        );
    }

    /// uniform 必须是 16 字节的整数倍，满足 uniform 缓冲对齐；
    /// 且 `scale` / `offset` 的**字节偏移**必须与 WGSL 的 `struct Globals` 一致。
    ///
    /// 加缩放参数后从 16 变成 32 字节。这个数字**同时**是
    /// `create_buffer(size: size_of::<Globals>())` 的来源；写错会让
    /// `write_buffer` 越界或 GPU 读到垃圾 —— 表现是画面整体偏移/消失而不是 panic，
    /// 所以必须由测试钉死。
    #[test]
    fn globals_is_32_bytes() {
        assert_eq!(std::mem::size_of::<Globals>(), 32);
        assert_eq!(
            std::mem::size_of::<Globals>() % 16,
            0,
            "uniform 要求 16 字节对齐"
        );

        // 字段偏移与 WGSL 布局（vec2 / f32 / f32 / vec2 / vec2）逐一对应。
        // 用字节视图而不是 `offset_of!`：后者要到 1.77 才稳定，而本 workspace
        // 声明的 `rust-version` 是 1.75，测试不该比产品代码要求更高的编译器。
        let g = Globals {
            screen: [640.0, 480.0],
            scale: 2.5,
            _pad0: 0.0,
            offset: [7.0, 9.0],
            _pad1: [0.0; 2],
        };
        let bytes = bytemuck::bytes_of(&g);
        let f32_at = |o: usize| f32::from_ne_bytes(bytes[o..o + 4].try_into().unwrap());
        assert_eq!(f32_at(0), 640.0, "screen.x 必须在偏移 0");
        assert_eq!(f32_at(4), 480.0, "screen.y 必须在偏移 4");
        assert_eq!(f32_at(8), 2.5, "scale 必须在偏移 8");
        assert_eq!(f32_at(16), 7.0, "offset.x 必须在偏移 16（vec2 要求 8 字节对齐）");
        assert_eq!(f32_at(20), 9.0, "offset.y 必须在偏移 20");
    }

    // -----------------------------------------------------------------------
    // 逻辑分辨率 ↔ 表面像素（全屏铺满的核心）
    //
    // 这些测试是「全屏到底铺得对不对」唯一能在 `cargo test` 里验证的形式：
    // 真窗口 + 真 GPU 只能靠肉眼截图（`target\fullscreen_evidence.png`），
    // 但**缩放系数、偏移、有没有拉伸**都是纯算术，可以逐位断言。
    // -----------------------------------------------------------------------

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// 逻辑 640×480 → 表面 640×480：**恒等**（scale 1.0、offset 0）。
    ///
    /// 这是最重要的回归项：默认窗口尺寸下，着色器算出的 NDC 必须与改造前
    /// 逐位相同。`pos * 1.0 + 0.0` 在 IEEE 下是精确运算，所以这里连
    /// NDC 的浮点值都要一模一样——不是「差不多」。
    #[test]
    fn view_640x480_is_identity() {
        let v = ViewTransform::letterbox(640, 480, 640, 480);
        assert_eq!(v.scale, 1.0, "窗口等于逻辑分辨率时缩放必须是精确的 1.0");
        assert_eq!((v.offset_x, v.offset_y), (0.0, 0.0), "不该有任何偏移");
        assert_eq!(v.image_rect(), Rect::new(0.0, 0.0, 640.0, 480.0));

        // 与改造前的公式 `pos / screen * 2 - 1` 逐点比对（含四角与中心）
        for (x, y) in [(0.0, 0.0), (320.0, 240.0), (640.0, 480.0), (12.5, 7.25)] {
            let want = (x / 640.0 * 2.0 - 1.0, 1.0 - y / 480.0 * 2.0);
            let got = v.to_ndc(x, y);
            assert_eq!(got, want, "({x},{y}) 的 NDC 必须与改造前逐位相同");
        }
    }

    /// 逻辑 640×480 → 表面 1280×960：scale **2.0**，offset 0。
    #[test]
    fn view_1280x960_doubles() {
        let v = ViewTransform::letterbox(640, 480, 1280, 960);
        assert_eq!(v.scale, 2.0);
        assert_eq!((v.offset_x, v.offset_y), (0.0, 0.0));
        assert_eq!(v.image_rect(), Rect::new(0.0, 0.0, 1280.0, 960.0));
        // 逻辑右下角正好落到表面右下角 → NDC (1, -1)
        let (nx, ny) = v.to_ndc(640.0, 480.0);
        assert!(close(nx, 1.0) && close(ny, -1.0), "实际 ({nx},{ny})");
    }

    /// 逻辑 640×480 → 表面 1920×1080（16:9）：等比 **2.25**，**上下或左右留黑边**。
    ///
    /// 1920/640 = 3.0，1080/480 = 2.25 → 取更紧的 2.25，画面 1440×1080：
    /// 高度铺满、**左右各 240 px 黑边**（这是 pillarbox，因为表面比 4:3 更宽）。
    /// 关键是**不能**用 3.0（那会把画面拉宽 3/2.25 = 1.33 倍，明显变形）。
    #[test]
    fn view_1920x1080_letterboxes_with_scale_2_25() {
        let v = ViewTransform::letterbox(640, 480, 1920, 1080);
        assert_eq!(v.scale, 2.25, "必须取 min(3.0, 2.25)，用 max 就会拉伸变形");
        let r = v.image_rect();
        assert_eq!(r, Rect::new(240.0, 0.0, 1440.0, 1080.0), "居中、上下无黑边");
        // 左右黑边合计正好等于表面宽度减去画面宽度
        assert_eq!(1920.0 - r.w, 480.0, "左右黑边合计 480（每边 240）");
        assert_eq!(r.x, 1920.0 - (r.x + r.w), "左右黑边必须对称");
        // 画面**没有**超出表面
        assert!(r.x >= 0.0 && r.y >= 0.0);
        assert!(r.x + r.w <= 1920.0 + 0.5 && r.y + r.h <= 1080.0 + 0.5);
        // 宽高比仍是 4:3 —— 变形的直接判据
        assert!(close(r.w / r.h, 640.0 / 480.0), "画面比例被改变了 —— 说明拉伸了");
        // 左黑边上：没有画面（换算是 None）
        assert_eq!(v.surface_to_logical(0.0, 540.0), None, "左黑边不属于画面");
        assert_eq!(v.surface_to_logical(239.9, 540.0), None, "贴着画面左沿仍是黑边");
        // 画面左上角就是逻辑原点
        let (lx, ly) = v.surface_to_logical(240.0, 0.0).expect("画面内应当能换算");
        assert!(close(lx, 0.0) && close(ly, 0.0));
    }

    /// 逻辑 640×480 → 表面 1920×1080 的**另一个方向**：本机真实全屏尺寸 2048×1152。
    ///
    /// lead 给的实测数据：屏幕 2048×1152（125% DPI 下的物理像素），
    /// `min(2048/640, 1152/480) = min(3.2, 2.4) = 2.4`，
    /// 画面 1536×1152、**左右各 256 px 黑边**、垂直铺满。
    /// 这条比 1920×1080 更重要：它是**这台机器真跑全屏时**会走的路径。
    #[test]
    fn view_2048x1152_pillarboxes_256px_each_side() {
        let v = ViewTransform::letterbox(640, 480, 2048, 1152);
        assert_eq!(v.scale, 2.4, "min(3.2, 2.4) = 2.4");
        assert_eq!(
            v.image_rect(),
            Rect::new(256.0, 0.0, 1536.0, 1152.0),
            "居中 1536×1152，左右各 256 黑边，上下无黑边"
        );
        // 垂直方向一个像素都不留：全屏时高度必须顶满
        assert_eq!(v.offset_y, 0.0);
        assert_eq!(v.image_rect().h, 1152.0);
        // 左右黑边宽度对称
        assert_eq!(v.offset_x, (2048.0 - 1536.0) / 2.0);
        // 逻辑右下角 → NDC：x 没到 1（黑边），y 到底（-1）。这是「铺满高度」的证据。
        let (nx, ny) = v.to_ndc(640.0, 480.0);
        assert!(nx < 1.0, "右侧有黑边，x 不该到 1，实际 {nx}");
        assert!(ny < 0.0 && close(ny, -1.0), "高度应当铺满到 -1，实际 {ny}");
    }

    /// 逻辑 640×480 → 表面 640×1200（很窄）：scale **1.0**，**上下留黑边**。
    ///
    /// `min(1.0, 2.5) = 1.0`，画面 640×480，上下各 (1200-480)/2 = 360 黑边。
    /// 这是 letterbox 方向（表面比 4:3 更高）。
    #[test]
    fn view_640x1200_letterboxes_top_and_bottom() {
        let v = ViewTransform::letterbox(640, 480, 640, 1200);
        assert_eq!(v.scale, 1.0, "宽度是限制边，缩放只能 1 倍");
        assert_eq!(
            v.image_rect(),
            Rect::new(0.0, 360.0, 640.0, 480.0),
            "上下各 360 黑边，左右铺满"
        );
        assert_eq!(v.offset_x, 0.0);
        // 上黑边 / 下黑边都是「画面之外」
        assert_eq!(v.surface_to_logical(320.0, 0.0), None, "上黑边不属于画面");
        assert_eq!(v.surface_to_logical(320.0, 359.9), None, "贴着画面上沿仍是黑边");
        assert_eq!(v.surface_to_logical(320.0, 1080.0), None, "下黑边不属于画面");
        // 画面第一行是逻辑 y=0
        let (_, ly) = v.surface_to_logical(320.0, 360.0).expect("画面内");
        assert!(close(ly, 0.0));
    }

    /// 逻辑 1280×960（模拟高清 mod）→ 表面 1280×960：**恒等**。
    ///
    /// 换成高清逻辑分辨率后，表面与之相等时仍然不缩放、不留黑边 ——
    /// 也就是说「逻辑分辨率」这个自由度是正交的，「铺满」逻辑不受它影响。
    #[test]
    fn view_hd_mod_1280x960_is_identity() {
        let v = ViewTransform::letterbox(1280, 960, 1280, 960);
        assert_eq!(v.scale, 1.0);
        assert_eq!((v.offset_x, v.offset_y), (0.0, 0.0));
        assert_eq!(v.image_rect(), Rect::new(0.0, 0.0, 1280.0, 960.0));
        for (x, y) in [(0.0, 0.0), (640.0, 480.0), (1280.0, 960.0)] {
            let want = (x / 1280.0 * 2.0 - 1.0, 1.0 - y / 960.0 * 2.0);
            assert_eq!(v.to_ndc(x, y), want, "高清逻辑分辨率下也必须是恒等");
        }
    }

    /// 高清 mod 的**另一面**：1280×960 逻辑装进 640×480 表面时缩到一半。
    ///
    /// 这条钉住「逻辑分辨率真的参与了换算」，而不是只被存着没人用
    /// （那是这类改动最容易出现的假实现：接口有、行为没有）。
    #[test]
    fn hd_logical_shrinks_into_small_surface() {
        let v = ViewTransform::letterbox(1280, 960, 640, 480);
        assert_eq!(v.scale, 0.5);
        assert_eq!(v.image_rect(), Rect::new(0.0, 0.0, 640.0, 480.0));
        // 逻辑 (640,480) 是画面中心 → 表面 (320,240) → NDC (0,0)
        let (nx, ny) = v.to_ndc(640.0, 480.0);
        assert!(close(nx, 0.0) && close(ny, 0.0), "实际 ({nx},{ny})");
    }

    /// 任意表面尺寸下：画面比例恒等于逻辑比例（**永不拉伸**），且不出界。
    ///
    /// 这是「用 min 而不是 max、x/y 共用一个 scale」的总判据，
    /// 扫一整个尺寸矩阵比逐个手写更能拦下回归。
    #[test]
    fn image_never_stretches_at_any_surface_size() {
        for (sw, sh) in [
            (640, 480),
            (1280, 960),
            (1920, 1080),
            (2048, 1152),
            (2560, 1440),
            (640, 1200),
            (800, 480),
            (480, 480),
            (1000, 1000),
            (1366, 768),
            (3840, 2160),
            (1, 1),
            (0, 0),
        ] {
            let v = ViewTransform::letterbox(640, 480, sw, sh);
            let r = v.image_rect();
            assert!(r.w.is_finite() && r.h.is_finite(), "{sw}×{sh}: 出现 NaN");
            assert!(v.scale > 0.0, "{sw}×{sh}: 缩放必须为正，实际 {}", v.scale);
            assert!(
                close(r.w / r.h, 640.0 / 480.0),
                "{sw}×{sh}: 画面比例 {} != 4:3，画面被拉伸了",
                r.w / r.h
            );
            // 不超出表面（1 px 容差吸收浮点尾差）
            assert!(r.x >= -0.5 && r.y >= -0.5, "{sw}×{sh}: 画面跑到表面外");
            assert!(
                r.x + r.w <= sw.max(1) as f32 + 0.5 && r.y + r.h <= sh.max(1) as f32 + 0.5,
                "{sw}×{sh}: 画面 {}×{} 超出表面",
                r.w,
                r.h
            );
            // 至少有一个方向铺满（等比 + 居中 的定义）
            let fills_w = close(r.w, sw.max(1) as f32);
            let fills_h = close(r.h, sh.max(1) as f32);
            assert!(
                fills_w || fills_h,
                "{sw}×{sh}: 画面 {}×{} 两个方向都没铺满 —— 不是等比适配",
                r.w,
                r.h
            );
        }
    }

    /// `to_surface` 与 `surface_to_logical` 必须互逆，否则「画到哪」与「点到哪」错位。
    #[test]
    fn surface_and_logical_mapping_round_trip() {
        for (sw, sh) in [(640, 480), (1280, 960), (2048, 1152), (1920, 1080)] {
            let v = ViewTransform::letterbox(640, 480, sw, sh);
            for (gx, gy) in [(0.0, 0.0), (123.5, 45.25), (639.0, 479.0), (320.0, 240.0)] {
                let (px, py) = v.to_surface(gx, gy);
                let (bx, by) = v
                    .surface_to_logical(px, py)
                    .unwrap_or_else(|| panic!("{sw}×{sh}: 回算 ({gx},{gy}) 落到黑边"));
                assert!(
                    close(bx, gx) && close(by, gy),
                    "{sw}×{sh}: ({gx},{gy}) → ({px},{py}) → ({bx},{by})"
                );
            }
        }
    }

    /// 表面为 0×0（最小化）不能产出 NaN / 0 缩放 —— 否则恢复时整帧顶点消失。
    #[test]
    fn degenerate_surface_does_not_produce_nan() {
        let v = ViewTransform::letterbox(640, 480, 0, 0);
        assert!(v.scale.is_finite() && v.scale > 0.0, "实际 scale={}", v.scale);
        assert!(v.surface_w >= 1.0 && v.surface_h >= 1.0);
        let (nx, ny) = v.to_ndc(0.0, 0.0);
        assert!(nx.is_finite() && ny.is_finite(), "NDC 不能是 NaN");
        // 逻辑尺寸为 0 也一样（高清 mod 传错参数时不能静默消失）
        let v = ViewTransform::letterbox(0, 0, 640, 480);
        assert!(v.scale.is_finite() && v.scale > 0.0);
    }

    /// `identity`（`App::scale_to_window(false)` 用的旧行为）不缩放、不偏移。
    #[test]
    fn identity_transform_keeps_pre_change_behaviour() {
        let v = ViewTransform::identity(640, 480, 1920, 1080);
        assert_eq!(v.scale, 1.0);
        assert_eq!((v.offset_x, v.offset_y), (0.0, 0.0));
        // 画面只占左上角 640×480，右边下边空着 —— 正是改造前的样子
        assert_eq!(v.image_rect(), Rect::new(0.0, 0.0, 640.0, 480.0));
        let (nx, _) = v.to_ndc(640.0, 0.0);
        assert!(close(nx, 1280.0 / 1920.0 - 1.0), "实际 {nx}");
    }

    /// `TextureId` 只是 newtype，不应当有额外开销。
    #[test]
    fn texture_id_is_transparent() {
        assert_eq!(std::mem::size_of::<TextureId>(), 4);
        assert_eq!(TextureId(7), TextureId(7));
    }

    /// 顶点属性偏移必须连续，否则会读到错位的数据。
    #[test]
    fn vertex_attr_offsets() {
        let attrs = Vertex::ATTRS;
        assert_eq!(attrs.len(), 3, "颜色通道加上了，属性必须是 3 个");
        assert_eq!(attrs[0].offset, 0); // pos
        assert_eq!(attrs[1].offset, 8); // uv
        assert_eq!(attrs[2].offset, 16); // color
        assert_eq!(attrs[0].shader_location, 0);
        assert_eq!(attrs[1].shader_location, 1);
        assert_eq!(attrs[2].shader_location, 2);
    }

    /// 属性格式必须与本地字段宽度一致：`Float32x2`(8) + `Float32x2`(8) + `Float32x4`(16)。
    #[test]
    fn vertex_attr_formats_match_fields() {
        let attrs = Vertex::ATTRS;
        assert_eq!(attrs[0].format, wgpu::VertexFormat::Float32x2);
        assert_eq!(attrs[1].format, wgpu::VertexFormat::Float32x2);
        assert_eq!(attrs[2].format, wgpu::VertexFormat::Float32x4);
        // 最后一个属性的末尾正好是 struct 的末尾，没有空洞
        assert_eq!(attrs[2].offset + 16, std::mem::size_of::<Vertex>() as u64);
    }

    /// `alpha_to_factor(255)` 必须精确是 `1.0`，否则「不透明」会掉 1 LSB。
    #[test]
    fn alpha_full_is_exactly_one() {
        assert_eq!(alpha_to_factor(255), 1.0);
        assert_eq!(alpha_to_factor(0), 0.0);
    }

    /// 逐顶点 alpha → 顶点颜色的 a 分量（纯算术，不需要 GPU）。
    #[test]
    fn quad_alpha_zero_is_fully_transparent() {
        let color = [1.0, 1.0, 1.0, alpha_to_factor(0)];
        let q = Vertex::quad(
            Rect::new(10.0, 20.0, 30.0, 40.0),
            [0.0, 0.0, 1.0, 1.0],
            color,
        );
        assert_eq!(q.len(), 6, "一个矩形 = 两个三角 = 6 个顶点");
        for v in q {
            assert_eq!(v.color[3], 0.0, "alpha=0 时每个顶点的 a 都必须是 0");
            // RGB 不动，只有 A 参与淡出 —— 这正是 .rat 的形态
            assert_eq!(&v.color[..3], &[1.0, 1.0, 1.0]);
        }
    }

    /// `with_alpha(128)` 的 a 约等于 0.502（128/255）。
    #[test]
    fn quad_alpha_128_is_about_half() {
        let a = alpha_to_factor(128);
        assert!((a - 0.502).abs() < 0.001, "实际是 {a}");
        let q = Vertex::quad(
            Rect::new(0.0, 0.0, 1.0, 1.0),
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, a],
        );
        for v in q {
            assert!((v.color[3] - a).abs() < f32::EPSILON);
        }
    }

    /// 不透明度 255 产出的顶点颜色必须是纯白 —— 老 API 的回归保护。
    #[test]
    fn quad_tint_is_white_by_default() {
        assert_eq!(NO_TINT, [1.0, 1.0, 1.0, 1.0]);
        let q = Vertex::quad(Rect::new(0.0, 0.0, 4.0, 5.0), [0.0, 0.0, 1.0, 1.0], NO_TINT);
        for v in q {
            assert_eq!(v.color, NO_TINT);
        }
    }

    /// 顶点几何必须还是两个三角形、且位置/UV 与改造前一致。
    ///
    /// 颜色通道是**新增**的，不该挪动任何一个 pos/uv。
    #[test]
    fn quad_geometry_unchanged() {
        let q = Vertex::quad(
            Rect::new(10.0, 20.0, 30.0, 40.0),
            [0.25, 0.5, 1.0, 0.75],
            NO_TINT,
        );
        assert_eq!(q[0].pos, [10.0, 20.0]);
        assert_eq!(q[0].uv, [0.25, 0.5]);
        assert_eq!(q[1].pos, [40.0, 20.0]);
        assert_eq!(q[1].uv, [1.0, 0.5]);
        assert_eq!(q[2].pos, [40.0, 60.0]);
        assert_eq!(q[2].uv, [1.0, 0.75]);
        // 第二个三角与第一个共享对角
        assert_eq!(q[3].pos, [10.0, 20.0]);
        assert_eq!(q[4].pos, [40.0, 60.0]);
        assert_eq!(q[5].pos, [10.0, 60.0]);
        assert_eq!(q[5].uv, [0.25, 0.75]);
    }

    /// 释放 `Vertex` 时它必须是 `Pod` —— 直接 `bytemuck::cast_slice` 上去，
    /// 中间夹了 padding 就会被 bytemuck 拒编或读错。
    #[test]
    fn vertex_casts_to_bytes_without_padding() {
        let q = Vertex::quad(Rect::new(1.0, 2.0, 3.0, 4.0), [0.0, 0.0, 1.0, 1.0], NO_TINT);
        let bytes: &[u8] = bytemuck::cast_slice(&q);
        assert_eq!(bytes.len(), 6 * 32);
    }

    /// `Rect` 的右下角必须是左上角 + 尺寸（`quad` 全靠它算第二个角）。
    #[test]
    fn rect_max_is_origin_plus_size() {
        let r = Rect::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(r.max(), (40.0, 60.0));
        // 负尺寸（镜像/翻转）也要算对，不做 clamp
        let r = Rect::new(40.0, 60.0, -30.0, -40.0);
        assert_eq!(r.max(), (10.0, 20.0));
    }

    /// WGSL 必须能过 naga 的解析 + 校验。
    ///
    /// 没有 GPU 时 `Renderer::new` 根本跑不起来，着色器写错了要到开窗口
    /// 那一刻才炸（而且 naga 的报错在 wgpu 里被包一层，很难读）。
    /// naga 是纯 CPU 的，这里直接把真源码过一遍，把错误挡在单元测试里。
    #[test]
    fn shader_compiles_and_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER)
            .unwrap_or_else(|e| panic!("WGSL 解析失败:\n{}", e.emit_to_string(SHADER)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("WGSL 校验失败: {e:?}"));
    }

    /// 着色器的顶点输入必须与 `Vertex::ATTRS` 一一对应。
    ///
    /// 这是「三处同步」里最容易漏的一处：`ATTRS` 改了、WGSL 的
    /// `@location` 没改，就会变成管线校验报错（或者更糟：读错通道）。
    #[test]
    fn shader_vertex_inputs_match_attrs() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("WGSL 解析失败");
        let vs = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs_main")
            .expect("缺少 vs_main");

        let mut found: Vec<(u32, wgpu::naga::VectorSize, wgpu::naga::Scalar)> = Vec::new();
        for arg in &vs.function.arguments {
            let Some(wgpu::naga::Binding::Location { location, .. }) = arg.binding else {
                panic!("顶点入参必须有 @location");
            };
            let wgpu::naga::TypeInner::Vector { size, scalar } = module.types[arg.ty].inner else {
                panic!("顶点入参必须是向量");
            };
            found.push((location, size, scalar));
        }
        found.sort_by_key(|(l, _, _)| *l);

        assert_eq!(
            found.len(),
            Vertex::ATTRS.len(),
            "着色器入参个数必须等于属性个数"
        );
        for (i, (loc, size, scalar)) in found.iter().enumerate() {
            assert_eq!(*loc, Vertex::ATTRS[i].shader_location, "第 {i} 个 location");
            let want = Vertex::ATTRS[i].format;
            let ok = match want {
                wgpu::VertexFormat::Float32x2 => {
                    *size == wgpu::naga::VectorSize::Bi && *scalar == wgpu::naga::Scalar::F32
                }
                wgpu::VertexFormat::Float32x4 => {
                    *size == wgpu::naga::VectorSize::Quad && *scalar == wgpu::naga::Scalar::F32
                }
                other => panic!("没见过的顶点格式 {other:?}"),
            };
            assert!(ok, "location {loc} 的 WGSL 类型与 {want:?} 不符");
        }
    }

    /// 片元输出必须是 4 分量：透明度要靠第 4 个分量参与混合。
    #[test]
    fn shader_fragment_outputs_rgba() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER).expect("WGSL 解析失败");
        let fs = module
            .entry_points
            .iter()
            .find(|e| e.name == "fs_main")
            .expect("缺少 fs_main");
        let result = fs.function.result.as_ref().expect("片元必须有返回值");
        let wgpu::naga::TypeInner::Vector { size, .. } = module.types[result.ty].inner else {
            panic!("片元返回值必须是向量");
        };
        assert_eq!(size, wgpu::naga::VectorSize::Quad, "必须是 vec4<f32>");
    }

    /// 管线上的混合状态必须**逐字段等于**改造前手写的那一份。
    ///
    /// 任务书担心「原来不是 alpha blending，改成 ALPHA_BLENDING 会让老画面变样」。
    /// 实测：改造前手写的 `color`/`alpha` 两个 `BlendComponent` 与
    /// `BlendState::ALPHA_BLENDING` **完全一致**（`alpha` 用的 `BlendComponent::OVER`
    /// 就是 One/OneMinusSrcAlpha/Add）。这里把「改造前的写法」原样抄下来做对照，
    /// 将来谁再动 blend 都会在这里被拦下 —— 这比再看一遍 vendor 源码可靠。
    #[test]
    fn blend_state_is_bit_identical_to_pre_change() {
        // 改造前的手写定义，逐字段照抄（不要"整理"它，它就是要保持原样）
        let before = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        // 现在的定义
        let after = wgpu::BlendState::ALPHA_BLENDING;

        assert_eq!(before, after, "混合状态变了 —— 老画面的颜色会跟着变");
        // 再钉一次关键因子，免得将来 wgpu 改了 ALPHA_BLENDING 的默认值
        assert_eq!(after.color.src_factor, wgpu::BlendFactor::SrcAlpha);
        assert_eq!(after.color.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
        assert_eq!(after.alpha.src_factor, wgpu::BlendFactor::One);
        assert_eq!(after.alpha.dst_factor, wgpu::BlendFactor::OneMinusSrcAlpha);
    }

    /// 着色器最后一步必须真的是「纹理 × 顶点颜色」。
    ///
    /// 顶点色传进去了却没乘上去，是这次改动最容易犯又最难察觉的错
    /// （画面看起来"正常"，只是 alpha 永远不生效）。这里直接在 WGSL 源码上断言，
    /// 因为 naga 的 IR 里做这个判断要写很多样板，而表达式只有一行。
    #[test]
    fn shader_multiplies_texture_by_vertex_color() {
        // 去掉所有空白，避开换行缩进带来的匹配麻烦
        let compact: String = SHADER.split_whitespace().collect();
        assert!(
            compact.contains("textureSample(sprite,samp,in.uv)*in.color"),
            "片元着色器必须把顶点颜色乘进纹理采样结果里，实际源码：\n{SHADER}"
        );
        // 且顶点着色器要把 color 透传出去
        assert!(compact.contains("out.color=color;"));
    }

    /// 端到端 GPU 验证：真的建管线、真的画、真的把像素读回来。
    ///
    /// 上面那些测试都是「离线正确性」（布局、着色器源码、混合参数），
    /// 但没有任何一条能证明 **alpha 真的作用到了屏幕上**：
    /// 顶点色可能被着色器忽略、混合可能没生效、stride 可能算错 ——
    /// 这些全都只在真 GPU 上才暴露。而这里跑完 `--ui` 只能看「有没有画面」，
    /// 看不出半透明对不对。
    ///
    /// 所以这个测试用离屏纹理（不需要窗口）走完整条管线：
    /// 画一个白色方块，alpha 分别取 255 / 128 / 0，把结果读回来比数值。
    /// 判据用「混合公式的解析解」，不是拍脑袋的容差。
    ///
    /// 没有 GPU 的环境（CI 容器）会优雅跳过，不让测试红。
    #[test]
    fn gpu_blend_actually_applies_vertex_alpha() {
        // ---- 设备（离屏，不要窗口）----
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: None,
            }))
        else {
            eprintln!("跳过：这台机器没有可用 GPU 适配器");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("rt-gfx alpha test"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .expect("请求设备失败");

        const W: u32 = 16;
        const H: u32 = 16;
        // 用非 sRGB 保证读出的是线性值，省掉反解 sRGB 的麻烦
        let format = wgpu::TextureFormat::Rgba8Unorm;

        // ---- 1x1 纯白贴图 ----
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("1x1 white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let tex_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("test texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let tex_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("test texture bind"),
            layout: &tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        // ---- globals（640×480 逻辑 → 640×480 表面：恒等变换）----
        //
        // 用恒等而不是随便编一组数：这个测试同时兼作「默认窗口下变换确实是恒等」
        // 的端到端证据 —— 全屏铺满的方块正好铺满目标纹理，一个像素都不差。
        let view = ViewTransform::letterbox(640, 480, 640, 480);
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &globals_buf,
            0,
            bytemuck::bytes_of(&Globals::from_view(&view)),
        );
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("test globals layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("test globals bind"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buf.as_entire_binding(),
            }],
        });

        // 复用**生产管线**：如果它写错了，这个测试一样会红
        let pipeline = build_pipeline(&device, &globals_layout, &tex_layout, format);

        // ---- 一次性测三个 alpha ----
        // 每一档都渲染到一个独立纹理，然后读回中心像素
        let mut results = Vec::new();
        for alpha in [255u8, 128u8, 0u8] {
            let target = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("test target"),
                size: wgpu::Extent3d {
                    width: W,
                    height: H,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = target.create_view(&wgpu::TextureViewDescriptor::default());

            // 顶点：整屏大小的白方块（贴图也是白的），alpha 由参数决定。
            // 用 640x480 里的 (0,0)-(640,480)，正好铺满整个目标纹理。
            let quad = Vertex::quad(
                Rect::new(0.0, 0.0, 640.0, 480.0),
                [0.0, 0.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, alpha_to_factor(alpha)],
            );
            let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("test vertices"),
                size: std::mem::size_of_val(&quad) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(&vbuf, 0, bytemuck::cast_slice(&quad));

            let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("test encoder"),
            });
            {
                let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("test pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            // 底色纯黑：这样「混合结果 = src * a + dst * (1-a)」
                            // 直接退化成 src*a，一眼能算出期望值
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &globals_bind, &[]);
                pass.set_bind_group(1, &tex_bind, &[]);
                pass.set_vertex_buffer(0, vbuf.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 读出：每行必须按 256 字节对齐（COPY_BYTES_PER_ROW_ALIGNMENT）
            let unpadded = W * 4;
            let padded = unpadded.div_ceil(256) * 256;
            let readback = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("test readback"),
                size: (padded * H) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &target,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(H),
                    },
                },
                wgpu::Extent3d {
                    width: W,
                    height: H,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(Some(enc.finish()));

            let slice = readback.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::Maintain::Wait);

            let data = slice.get_mapped_range();
            // 取中心像素的 R 通道（RGB 都一样，白底黑背景）
            let idx = ((H / 2) * padded + (W / 2) * 4) as usize;
            let r = data[idx];
            drop(data);
            readback.unmap();
            results.push((alpha, r));
        }

        // ---- 断言：混合公式的解析解 ----
        // 白(src=255) 盖黑底，标准 non-premultiplied alpha：
        //   out = round(src * a + dst * (1 - a))，dst = 0
        // 不透明：255；半透明 128/255 → 约 128；全透明：0
        let (a255, r255) = results[0];
        let (a128, r128) = results[1];
        let (a0, r0) = results[2];
        assert_eq!(a255, 255);
        assert_eq!(a128, 128);
        assert_eq!(a0, 0);

        assert!(r255 >= 250, "alpha=255 应当几乎全白，实际 R={r255}");
        // 128/255 ≈ 0.502 → 期望 128，允许字形/采样带来的 ±3 误差
        assert!(
            (i32::from(r128) - 128).abs() <= 3,
            "alpha=128 应当约为中灰 (128)，实际 R={r128} —— 说明顶点 alpha 没生效"
        );
        assert!(r0 <= 2, "alpha=0 应当完全看不见底色，实际 R={r0}");
        // 单调性：数字证明「alpha 越大越不透明」
        assert!(
            r255 > r128 && r128 > r0,
            "alpha 与亮度必须单调：{r255} > {r128} > {r0}"
        );
    }

    // -----------------------------------------------------------------------
    // GPU 离屏验证：等比缩放 + 居中**真的**作用到了像素上
    //
    // # 为什么这条测试不可替代
    //
    // 上面那些 `view_*` 测试算的是 CPU 侧的 `ViewTransform`，它们证明不了
    // 「这组数真的进了着色器」。中间的接缝有三处，每一处写错都表现为
    // **画面整体偏移或大小不对，但没有任何报错**：
    //
    //   1. `Globals` 的字段偏移与 WGSL 的 `struct Globals` 不一致
    //      （`globals_is_32_bytes` 只验证了 Rust 侧，没验证 WGSL 侧）；
    //   2. `write_globals` 没把新值写进去（例如忘了在 `resize` 后调用）；
    //   3. 着色器里 `pos * scale + offset` 的运算顺序/符号写错。
    //
    // 这条测试用**生产管线**（`build_pipeline` + 真 `SHADER` + 真 `Globals`）
    // 把整块逻辑画面画进离屏纹理，再把像素读回来，按 `ViewTransform` 算出的
    // 期望边界逐像素比对。没有 GPU 的环境优雅跳过。
    // -----------------------------------------------------------------------

    /// 离屏渲染一次「铺满整个逻辑画面的白色方块」，返回 (像素, 行跨度, 宽, 高)。
    ///
    /// 抽出这个辅助函数是因为下面要对好几种表面尺寸重复同一条链路：
    /// 建纹理 → 建 uniform → 画 → 读回。其中「每行 256 字节对齐」这类
    /// wgpu 细节很容易在复制粘贴时漏掉一处，然后测试就静默读错行。
    #[allow(clippy::too_many_arguments)]
    fn render_full_quad_offscreen(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        pipeline: &wgpu::RenderPipeline,
        globals_bind: &wgpu::BindGroup,
        tex_bind: &wgpu::BindGroup,
        view: &ViewTransform,
        w: u32,
        h: u32,
    ) -> (Vec<u8>, u32) {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("letterbox target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target_view = target.create_view(&wgpu::TextureViewDescriptor::default());

        // 顶点用**整个逻辑画面**（0,0)-(logical_w,logical_h)：这样画出来的
        // 白色区域就是「画面矩形」，它在表面上的边界正是要验证的东西。
        let quad = Vertex::quad(
            Rect::new(0.0, 0.0, view.logical_w, view.logical_h),
            [0.0, 0.0, 1.0, 1.0],
            NO_TINT,
        );
        let vbuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("letterbox vertices"),
            size: std::mem::size_of_val(&quad) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vbuf, 0, bytemuck::cast_slice(&quad));

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("letterbox encoder"),
        });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("letterbox pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // 纯黑清屏 = 「黑边」。与真实 `end_frame` 的清屏色不同，
                        // 但这里只关心「有没有被画到」，纯黑最没有歧义。
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, globals_bind, &[]);
            pass.set_bind_group(1, tex_bind, &[]);
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.draw(0..6, 0..1);
        }

        let unpadded = w * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("letterbox readback"),
            size: (padded * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));

        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range().to_vec();
        readback.unmap();
        (data, padded)
    }

    /// 等比缩放 + 居中在**真实渲染**里生效：黑边宽度与 `ViewTransform` 算出的一致。
    ///
    /// 五个 case 与任务书要求的表一一对应（外加本机全屏的 2048×1152）。
    /// 每个 case 检查三件事：
    ///
    /// 1. 画面矩形**内部**是白的（确实画到了）；
    /// 2. 画面矩形**外面**（黑边）是黑的（确实没拉伸出去）；
    /// 3. 边界正好落在 `offset` 那一像素上（不是「差不多」）。
    #[test]
    fn gpu_letterbox_matches_computed_transform() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: None,
            }))
        else {
            eprintln!("跳过：这台机器没有可用 GPU 适配器");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("rt-gfx letterbox test"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .expect("请求设备失败");

        // 1x1 纯白贴图：白色全部来自「画到了哪里」，不掺任何采样杂音
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("1x1 white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let tex_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("letterbox texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let tex_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("letterbox texture bind"),
            layout: &tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("letterbox globals layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline = build_pipeline(
            &device,
            &globals_layout,
            &tex_layout,
            wgpu::TextureFormat::Rgba8Unorm,
        );

        // 表面尺寸 → 期望的缩放/偏移由**产品代码**算，测试只验证「渲染结果与它一致」。
        // 也就是说：这里不重复实现一遍数学（那只是自证），而是验证
        // 「uniform → WGSL → 光栅化」这条链没有把算好的数弄丢。
        let cases: [(u32, u32); 6] = [
            (640, 480),   // 恒等（回归主 case）
            (1280, 960),  // 2 倍
            (1920, 1080), // 2.25 + 左右黑边
            (2048, 1152), // 2.4 + 左右 256 黑边（本机全屏）
            (640, 1200),  // 1.0 + 上下黑边
            (1280, 960),  // 高清逻辑 1280×960 → 恒等（下面单独换 logical 再跑一次）
        ];
        let logical_override = [None, None, None, None, None, Some((1280u32, 960u32))];

        for (idx, (sw, sh)) in cases.iter().copied().enumerate() {
            let logical = logical_override[idx].unwrap_or((640, 480));
            let view = ViewTransform::letterbox(logical.0, logical.1, sw, sh);

            let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("letterbox globals"),
                size: std::mem::size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            queue.write_buffer(
                &globals_buf,
                0,
                bytemuck::bytes_of(&Globals::from_view(&view)),
            );
            let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("letterbox globals bind"),
                layout: &globals_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals_buf.as_entire_binding(),
                }],
            });

            let (data, padded) = render_full_quad_offscreen(
                &device,
                &queue,
                &pipeline,
                &globals_bind,
                &tex_bind,
                &view,
                sw,
                sh,
            );
            let px = |x: u32, y: u32| -> u8 {
                data[(y * padded + x * 4) as usize]
            };

            let r = view.image_rect();
            let (left, top) = (r.x as u32, r.y as u32);
            let (right, bottom) = ((r.x + r.w) as u32, (r.y + r.h) as u32);
            let mid_x = sw / 2;
            let mid_y = sh / 2;

            // 1) 画面中心必须是白的 —— 证明「画上了」，也证明 uniform 没写歪
            assert!(
                px(mid_x, mid_y) > 250,
                "{sw}×{sh}(逻辑 {}×{}): 画面中心应当是白的，实际 {}",
                logical.0,
                logical.1,
                px(mid_x, mid_y)
            );

            // 2) 黑边必须是黑的 —— 证明「没拉伸出去」
            if left > 0 {
                assert!(
                    px(left - 1, mid_y) <= 2,
                    "{sw}×{sh}: 左黑边最后一列 x={} 应当黑，实际 {}（画面左边跑了 {}）",
                    left - 1,
                    px(left - 1, mid_y),
                    left - 1
                );
                assert!(
                    px(0, mid_y) <= 2,
                    "{sw}×{sh}: 最左列必须黑，实际 {}",
                    px(0, mid_y)
                );
                assert!(
                    px(left, mid_y) > 250,
                    "{sw}×{sh}: 画面第一列 x={left} 应当白，实际 {}",
                    px(left, mid_y)
                );
            }
            if right < sw {
                assert!(
                    px(right - 1, mid_y) > 250,
                    "{sw}×{sh}: 画面最后一列 x={} 应当白，实际 {}",
                    right - 1,
                    px(right - 1, mid_y)
                );
                assert!(
                    px(right, mid_y) <= 2,
                    "{sw}×{sh}: 右黑边第一列 x={right} 应当黑，实际 {}",
                    px(right, mid_y)
                );
                assert!(
                    px(sw - 1, mid_y) <= 2,
                    "{sw}×{sh}: 最右列必须黑，实际 {}",
                    px(sw - 1, mid_y)
                );
            }
            if top > 0 {
                assert!(
                    px(mid_x, top - 1) <= 2,
                    "{sw}×{sh}: 上黑边最后一行 y={} 应当黑，实际 {}",
                    top - 1,
                    px(mid_x, top - 1)
                );
                assert!(
                    px(mid_x, top) > 250,
                    "{sw}×{sh}: 画面第一行 y={top} 应当白，实际 {}",
                    px(mid_x, top)
                );
            }
            if bottom < sh {
                assert!(
                    px(mid_x, bottom - 1) > 250,
                    "{sw}×{sh}: 画面最后一行应当白，实际 {}",
                    px(mid_x, bottom - 1)
                );
                assert!(
                    px(mid_x, bottom) <= 2,
                    "{sw}×{sh}: 下黑边第一行应当黑，实际 {}",
                    px(mid_x, bottom)
                );
            }

            // 3) 画面必须顶满至少一个方向：否则就是「等倍数缩小」而不是「铺满」
            let fills = right == sw || (bottom == sh && top == 0);
            assert!(
                fills,
                "{sw}×{sh}(逻辑 {}×{}): 画面 {}×{} 没有铺满任何一个方向 —— 全屏会留黑边圈",
                logical.0,
                logical.1,
                r.w,
                r.h
            );
        }
    }

    // -----------------------------------------------------------------------
    // 诊断截图：行填充剥离
    //
    // # 为什么专门测这一小段
    //
    // `capture_frame_offscreen` 要真 `Renderer`（窗口 + GPU），CI 跑不了，
    // 所以它整体没有单测。但它内部**唯一有计算逻辑的一步**就是
    // `strip_row_padding`：把 GPU 按 256 字节对齐的每行数据剪成紧凑布局。
    //
    // 这一步写错的后果很隐蔽：**行偏移**（`row * padded` 写成 `row * unpadded`）
    // 会让画面看起来像「斜切」或者「每隔几行错一段」，而不是 panic；
    // 而 640 宽时 2560 恰好是 256 的整数倍，**填充量为 0**，于是最常见的那条
    // 路径根本暴露不出问题 —— 只有换过 `--logical-size` 才会中招。
    // 所以这里必须显式覆盖 padded != unpadded 的情形。
    // -----------------------------------------------------------------------

    /// 640 宽时每行 2560 字节，恰好是 256 的整数倍 ⇒ **没有**填充可剪。
    #[test]
    fn strip_padding_is_noop_when_already_aligned() {
        // 2 行 × 640 像素 × 4 通道 = 2560 字节/行（256 的整数倍）
        let data: Vec<u8> = (0..5120).map(|i| (i % 251) as u8).collect();
        let out = strip_row_padding(&data, 2560, 2560, 2);
        assert_eq!(out.len(), 5120, "无填充时长度不该变");
        assert_eq!(out, data, "无填充时内容必须逐字节相同");
    }

    /// 有填充时必须**按 padded 步进、只取 unpadded 字节**。
    ///
    /// 构造：每行 16 字节有效 + 16 字节填充（共 32），填充字节填成 0xFF。
    /// 剪完之后 0xFF 一个都不该出现 —— 出现了就说明行内边界算错了。
    #[test]
    fn strip_padding_drops_the_tail_of_every_row() {
        let mut data = Vec::new();
        for row in 0..3u8 {
            for i in 0..16u8 {
                data.push(row * 16 + i); // 有效数据：0..47
            }
            data.extend_from_slice(&[0xFF; 16]); // 填充：必须被丢掉
        }
        let out = strip_row_padding(&data, 32, 16, 3);
        assert_eq!(out.len(), 48, "3 行 × 16 字节有效数据");
        assert!(
            !out.contains(&0xFF),
            "填充字节 0xFF 不该出现在结果里 —— 说明每行只剪了尾部"
        );
        let expected: Vec<u8> = (0..48).collect();
        assert_eq!(out, expected, "有效数据必须按原顺序拼接");
    }

    /// 单行也要正确（行循环写成 `while row < rows - 1` 之类会漏掉最后一行）。
    #[test]
    fn strip_padding_handles_single_row() {
        let data = vec![1u8, 2, 3, 4, 9, 9, 9, 9];
        let out = strip_row_padding(&data, 8, 4, 1);
        assert_eq!(out, vec![1, 2, 3, 4]);
    }

    /// 零行 / 空数据不该 panic。
    #[test]
    fn strip_padding_handles_empty() {
        assert!(strip_row_padding(&[], 0, 0, 0).is_empty());
        assert!(strip_row_padding(&[], 256, 2560, 0).is_empty());
    }

    /// 数据比声明的短时**截断而不 panic** —— 截图是诊断能力，
    /// 不该因为一次尺寸算错把整个游戏弄崩。
    #[test]
    fn strip_padding_truncates_instead_of_panicking() {
        // 声明 3 行（每行 padded=32），实际只给 48 字节。
        //
        // 逐行算：
        //   row 0: [0,16)   完整 → 取 16
        //   row 1: [32,48)  恰好到末尾 → 取 16
        //   row 2: [64,80)  起点已越界 → 跳过
        // ⇒ 输出 32 字节，且不能 panic。
        let data = vec![7u8; 48];
        let out = strip_row_padding(&data, 32, 16, 3);
        assert_eq!(out.len(), 32, "前两行完整、第三行越界跳过");
        assert!(out.iter().all(|&b| b == 7));
    }

    /// 抓下来的帧尺寸与字节数必须自洽 —— PNG 编码器的前置条件。
    ///
    /// `fmt_font::png::write_rgba` 里有一句 `assert_eq!(data.len(), w*h*4)`，
    /// 长度不符会**直接 panic**。所以这里钉住「`capture` 产出的结构永远自洽」。
    #[test]
    fn captured_frame_length_matches_dimensions() {
        let frame = CapturedFrame {
            width: 640,
            height: 480,
            rgba: vec![0u8; 640 * 480 * 4],
        };
        assert_eq!(frame.rgba.len(), frame.width as usize * frame.height as usize * 4);
    }

    #[test]
    fn swizzle_bgra_to_rgba_converts_bgra_formats_and_keeps_rgba() {
        for fmt in [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Bgra8UnormSrgb,
        ] {
            // 两像素：[B=10, G=20, R=30, A=255], [B=0, G=128, R=255, A=180]
            let mut buf = vec![10, 20, 30, 255, 0, 128, 255, 180];
            swizzle_bgra_to_rgba_if_needed(fmt, &mut buf);
            assert_eq!(
                buf,
                vec![30, 20, 10, 255, 255, 128, 0, 180],
                "{fmt:?} 必须把 BGRA 交换为 RGBA"
            );
        }

        // RGBA8 格式不能二次反转
        let orig = vec![30, 20, 10, 255, 255, 128, 0, 180];
        let mut rgba_buf = orig.clone();
        swizzle_bgra_to_rgba_if_needed(wgpu::TextureFormat::Rgba8UnormSrgb, &mut rgba_buf);
        assert_eq!(rgba_buf, orig, "Rgba8UnormSrgb 必须原样保留");

        // 空切片不 panic
        let mut empty = Vec::new();
        swizzle_bgra_to_rgba_if_needed(wgpu::TextureFormat::Bgra8UnormSrgb, &mut empty);
        assert!(empty.is_empty());
    }

    // -----------------------------------------------------------------------
    // -----------------------------------------------------------------------
    // upload_cached / UploadCache：常驻 LRU GPU 上传缓存 + 引用计数
    // （docs/160 的「活跃共享表」→ docs/163 的常驻 LRU）
    //
    // 真 `Renderer` 要窗口 + GPU 才能建，CI 里造不出来；所以把「key→句柄 +
    // 引用计数 + LRU 上限」抽成不依赖 wgpu 的 `UploadCache`，这里用纯逻辑夹具
    // 模拟 Renderer 的「命中直接返回；未命中才 upload 再登记」流程，把行为钉死。
    // Renderer 是否真的接了这张表，由文末的源码护栏钉住。
    // -----------------------------------------------------------------------

    /// 纯逻辑夹具：完全照 `Renderer::upload_cached` 的流程走一遍。
    /// `next` 是下一个假 `TextureId`，同时充当「真的 upload 了几次」的计数。
    fn cached_upload_with(
        cache: &mut UploadCache,
        key: &str,
        bytes: usize,
        next: &mut u32,
    ) -> TextureId {
        if let Some(id) = cache.acquire(key) {
            return id;
        }
        let id = TextureId(*next);
        *next += 1;
        let _trash = cache.insert_new(key, id, bytes);
        id
    }

    fn cached_upload(cache: &mut UploadCache, key: &str, next: &mut u32) -> TextureId {
        cached_upload_with(cache, key, 16, next)
    }

    /// docs/163 核心：场景全部释放后缓存仍自持 1 份 → 同一 `TextureId` 常驻、
    /// 再次 `upload_cached` 命中同一 id 且零新上传；多余的 `free_texture` 不得动缓存自持那份；
    /// 只有 `clear` 才真删。
    #[test]
    fn cached_upload_resident_hit_after_all_holders_freed_returns_same_id() {
        let mut cache = UploadCache::new();
        let mut next = 1u32;
        let a = cached_upload(&mut cache, "pveff00.t32", &mut next);
        assert_eq!(a, TextureId(1));
        assert_eq!(next, 2, "首次上传一次");
        assert_eq!(cache.refs("pveff00.t32"), Some(2), "缓存自持 1 + 调用方 1");
        assert!(cache.is_cached(a) && cache.is_resident(a));
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (1, 1, 16));

        // 第二个持有者命中同一 key（大小写变体）：同一 id、refs 3、不重传。
        let b = cached_upload(&mut cache, "PVEFF00.T32", &mut next);
        assert_eq!(b, a, "大小写变体必须命中同一项");
        assert_eq!(next, 2, "命中不得触发上传");
        assert_eq!(cache.refs("pveff00.t32"), Some(3));

        // 两个场景都释放：refs 3→2→1（只剩缓存自持），GPU 贴图与 TextureId 保留。
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(2));
        assert_eq!(cache.release(b), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.refs("pveff00.t32"), Some(1), "场景全部释放后只剩缓存自持 1 份");
        assert!(cache.is_cached(a), "常驻：释放后仍归缓存管");
        assert!(cache.is_resident(a), "常驻：仍在可命中集合里");
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (1, 1, 16));

        // 释放后再要来：命中同一 id、零新上传。
        let c = cached_upload(&mut cache, "pveff00.t32", &mut next);
        assert_eq!(c, a, "场景释放后再次 upload_cached 必须命中同一 TextureId");
        assert_eq!(next, 2, "常驻命中不得再上传");
        assert_eq!(cache.refs("pveff00.t32"), Some(2));
        assert_eq!(cache.counters(), (2, 1, 0), "(hits, misses, evictions)");

        // 多释放一次（调用方并不持有）：NotHeld 幂等空操作，不能把缓存自持那份减掉。
        assert_eq!(cache.release(c), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.release(c), ReleaseOutcome::NotHeld);
        assert_eq!(cache.refs("pveff00.t32"), Some(1), "多释放一次不得减到 0");
        assert!(cache.is_cached(a) && cache.is_resident(a));

        // clear：refs==1 的条目立即交出句柄（Renderer 真删 GPU 槽位）。
        assert_eq!(cache.clear(), vec![a]);
        assert_eq!(cache.refs("pveff00.t32"), None);
        assert!(!cache.is_cached(a), "clear 后句柄不再归缓存管");
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (0, 0, 0));
        assert_eq!(cache.release(a), ReleaseOutcome::NotCached);

        // 删掉之后同 key 再要：必须重新上传、新 id。
        let d = cached_upload(&mut cache, "pveff00.t32", &mut next);
        assert_ne!(d, a, "clear 后同 key 必须重新上传");
        assert_eq!(next, 3);
        assert_eq!(cache.refs("pveff00.t32"), Some(2));
    }

    /// 条数上限：超过上限时淘汰 `last_used` 最旧的常驻条目；刚被命中过的会被刷新保活。
    #[test]
    fn cached_upload_evicts_lru_resident_entry_when_over_entry_limit() {
        let mut cache = UploadCache::with_limits(2, 1024 * 1024);
        let mut next = 1u32;
        let a = cached_upload(&mut cache, "a.t32", &mut next);
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(1));
        let b = cached_upload(&mut cache, "b.t32", &mut next);
        assert_eq!(cache.release(b), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.len(), 2);

        // 命中 a 刷新它的 LRU 时钟（b 变成最旧）。
        assert_eq!(cache.acquire("a.t32"), Some(a));
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(1));

        // 插入 c：3 > 2 → 淘汰最旧的 b（refs==1，立即交出句柄）。
        assert_eq!(cache.acquire("c.t32"), None);
        let c = TextureId(next);
        next += 1;
        let trash = cache.insert_new("c.t32", c, 16);
        assert_eq!(trash, vec![b], "必须淘汰最久未使用的常驻条目 b");
        assert!(!cache.is_cached(b), "被淘汰的句柄必须从表里移除");
        assert_eq!(cache.refs("b.t32"), None);
        assert_eq!(cache.bytes(), 32, "淘汰后字节只算 a+c");
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.acquire("b.t32"), None, "淘汰后 b 不可再命中");
        assert_eq!(cache.acquire("a.t32"), Some(a), "被刷新过的 a 仍常驻");
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.refs("c.t32"), Some(2), "c 刚插入：缓存自持 1 + 调用方 1");
        assert_eq!(cache.release(c), ReleaseOutcome::StillReferenced(1));
        let (hits, misses, evictions) = cache.counters();
        assert_eq!((hits, misses, evictions), (2, 3, 1));
    }

    /// 上限之内仍被场景持有的最旧条目：不删 GPU 槽位，只 `retired` 延迟到
    /// 最后一次外部 `release`（`LastReference`）再交给 Renderer 物理回收。
    #[test]
    fn cached_upload_defers_eviction_of_entries_still_held_by_a_scene() {
        let mut cache = UploadCache::with_limits(2, 1024 * 1024);
        let mut next = 1u32;
        // a 的引用一直留着（场景还画着它）；b 已由场景释放（只剩缓存自持）。
        let a = cached_upload(&mut cache, "a.t32", &mut next);
        let b = cached_upload(&mut cache, "b.t32", &mut next);
        assert_eq!(cache.release(b), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.entry_refs(a), Some(2));

        // 插入 c：3 > 2，最旧的是仍被持有的 a → 只 retired，不删、不进 trash。
        let c = cached_upload(&mut cache, "c.t32", &mut next);
        assert_eq!(cache.len(), 2, "常驻集合只剩 b+c");
        assert_eq!(cache.live_len(), 3, "a 仍占着 GPU 槽位，等最后一次 release");
        assert!(cache.is_cached(a), "延迟删除期间 a 仍归缓存管（update_texture 必须拒绝）");
        assert!(!cache.is_resident(a), "a 已不可命中");
        assert_eq!(cache.refs("a.t32"), None, "retired 的 key 从 by_key 摘除");
        assert_eq!(cache.entry_refs(a), Some(2), "场景还持有 → 引用数不变");
        assert_eq!(cache.bytes(), 32, "retired 条目不计入常驻字节");
        assert_eq!(cache.acquire("a.t32"), None, "retired 条目不可再被命中");

        // 场景放下 a：refs 2→1，条目已 retired → 表项移除并交出句柄（此时才真删）。
        assert_eq!(cache.release(a), ReleaseOutcome::LastReference);
        assert!(!cache.is_cached(a), "延迟删除的条目在最后一次 release 后移除");
        assert_eq!(cache.entry_refs(a), None);
        assert_eq!(cache.live_len(), 2);
        assert_eq!(cache.len(), 2, "b 与 c 仍常驻（没有为了给 a 腾位而误删 b）");

        // c 的场景释放后仍常驻。
        assert_eq!(cache.release(c), ReleaseOutcome::StillReferenced(1));
        assert!(cache.is_resident(c));
        assert_eq!(cache.refs("c.t32"), Some(1));
        assert_eq!(cache.counters(), (0, 3, 1), "retired 记一次 eviction，删除时不重复计");
    }

    /// 字节上限 + 运行时下调上限（`set_limits` 返回必须立即回收的句柄）；
    /// `admits`：上限 0 或单张超过字节上限 → 不进缓存。
    #[test]
    fn cached_upload_evicts_by_estimated_bytes_and_lowered_limits() {
        let mut cache = UploadCache::with_limits(64, 32);
        let mut next = 1u32;
        let a = cached_upload_with(&mut cache, "a.t32", 16, &mut next);
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(1));
        let b = cached_upload_with(&mut cache, "b.t32", 16, &mut next);
        assert_eq!(cache.release(b), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.bytes(), 32, "正好到字节上限，不淘汰");

        // 第三张 16 字节：48 > 32 → 淘汰最旧的 a。
        let c = cached_upload_with(&mut cache, "c.t32", 16, &mut next);
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.bytes(), 32);
        assert!(!cache.is_cached(a), "超过字节上限时淘汰最旧的 a");
        assert!(cache.is_cached(b) && cache.is_cached(c));
        assert_eq!(cache.release(c), ReleaseOutcome::StillReferenced(1));

        // 运行时把字节上限降到 16：只剩最旧的 b 需要淘汰，返回 [b]。
        assert_eq!(cache.set_limits(64, 16), vec![b]);
        assert_eq!(cache.bytes(), 16);
        assert_eq!(cache.len(), 1);
        assert!(cache.is_resident(c));

        // 关闭缓存（上限 0）：常驻条目全部交出句柄，之后不再接纳新条目。
        assert_eq!(cache.set_limits(0, 0), vec![c]);
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (0, 0, 0));
        assert!(!cache.admits(1), "上限 0 等价于关闭缓存");

        // admits：单张超过字节上限 / 上限 0 → 不进缓存；恰好等于上限可以。
        let probe = UploadCache::with_limits(2, 8);
        assert!(probe.admits(8));
        assert!(!probe.admits(9), "单张就超过字节上限的图不缓存（退化成普通 upload）");
        assert!(!UploadCache::with_limits(0, 1024).admits(1));
        assert!(!UploadCache::with_limits(1024, 0).admits(1));

        assert_eq!(cache.counters(), (0, 3, 3), "a/b/c 各因字节上限被淘汰一次");
    }

    /// `clear`：场景都已 drain（refs==1）的立即删；仍被持有的只 `retired`，等最后一次
    /// `release` 才 `LastReference`；再次 `clear` 幂等。
    #[test]
    fn cached_upload_clear_deletes_resident_and_retires_still_held_entries() {
        let mut cache = UploadCache::new();
        let mut next = 1u32;
        let a = cached_upload(&mut cache, "a.t32", &mut next);
        assert_eq!(cache.release(a), ReleaseOutcome::StillReferenced(1));
        let b = cached_upload(&mut cache, "b.t32", &mut next); // 场景仍持有 b（refs=2）
        let c = cached_upload(&mut cache, "c.t32", &mut next);
        assert_eq!(cache.release(c), ReleaseOutcome::StillReferenced(1));

        let mut trash = cache.clear();
        trash.sort_by_key(|id| id.0);
        let mut want = vec![a, c];
        want.sort_by_key(|id| id.0);
        assert_eq!(trash, want, "只立即交出已无场景持有的 a、c");
        assert!(!cache.is_cached(a) && !cache.is_cached(c));
        assert!(cache.is_cached(b), "b 仍被场景持有：不能删，只 retired");
        assert!(!cache.is_resident(b), "b 已不可命中");
        assert_eq!(cache.entry_refs(b), Some(2));
        assert_eq!(cache.acquire("b.t32"), None);
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (0, 1, 0));
        assert!(cache.clear().is_empty(), "再次 clear 幂等（retired 条目继续等 release）");

        // 最后一次外部 release → 此时才真删。
        assert_eq!(cache.release(b), ReleaseOutcome::LastReference);
        assert!(!cache.is_cached(b));
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (0, 0, 0));

        // 全空的 clear 返回空；全释放后的 clear 立即交出全部句柄。
        assert!(cache.clear().is_empty());
        let d = cached_upload(&mut cache, "d.t32", &mut next);
        assert_eq!(cache.release(d), ReleaseOutcome::StillReferenced(1));
        assert_eq!(cache.clear(), vec![d]);

        // clear 之后同 key 重新上传 → 新 id（纯逻辑夹具自增；Renderer 侧保证旧 id 不复用）。
        let e = cached_upload(&mut cache, "d.t32", &mut next);
        assert_ne!(e, d, "clear 后同 key 必须重新上传");
        assert_ne!(e, a);
        assert_eq!(cache.entry_refs(e), Some(2));
    }

    /// 旧 `upload` 的句柄走 `NotCached`（旧的物理回收路径）；缓存句柄多释放一次是
    /// `NotHeld`（不是 `NotCached` —— Renderer 不会回收它，也不会减缓存自持那份）。
    #[test]
    fn cached_upload_legacy_ids_and_extra_releases_are_not_cached() {
        let mut cache = UploadCache::new();
        let legacy = TextureId(7);
        assert!(!cache.is_cached(legacy));
        assert_eq!(
            cache.release(legacy),
            ReleaseOutcome::NotCached,
            "普通 upload 的句柄不归缓存管 → free_texture 照旧立即回收"
        );
        let mut next = 7u32;
        let cached = cached_upload(&mut cache, "x.t32", &mut next);
        assert_eq!(cached, legacy);
        assert_eq!(cache.release(cached), ReleaseOutcome::StillReferenced(1));
        assert_eq!(
            cache.release(cached),
            ReleaseOutcome::NotHeld,
            "重复 free 不得再减引用 / 不得删缓存自持的常驻贴图"
        );
        assert_eq!(cache.refs("x.t32"), Some(1));
        assert!(cache.is_resident(cached));
        assert_eq!(cache.entry_refs(cached), Some(1));
    }

    /// 空 key 不缓存、不共享（退化成普通 upload 的单持有者语义）。
    #[test]
    fn cached_upload_empty_key_falls_back_to_untracked_upload() {
        let mut cache = UploadCache::new();
        let mut next = 1u32;
        let a = cached_upload(&mut cache, "", &mut next);
        let b = cached_upload(&mut cache, "", &mut next);
        assert_ne!(a, b, "空 key 不共享：每次都要新上传");
        assert_eq!((cache.len(), cache.live_len(), cache.bytes()), (0, 0, 0));
        assert_eq!(cache.release(a), ReleaseOutcome::NotCached);
        assert_eq!(cache.release(b), ReleaseOutcome::NotCached);
    }

    /// 命中/未命中/淘汰计数：只新上传记 misses，命中记 hits，超限离开常驻集合记 evictions。
    #[test]
    fn cached_upload_counts_hits_misses_and_evictions() {
        let mut cache = UploadCache::with_limits(2, 1024 * 1024);
        let mut next = 1u32;
        let _a = cached_upload(&mut cache, "a.t32", &mut next);
        let _b = cached_upload(&mut cache, "b.t32", &mut next);
        let _a2 = cached_upload(&mut cache, "A.T32", &mut next);
        assert_eq!(cache.counters(), (1, 2, 0), "(hits, misses, evictions)");
        assert_eq!(next, 3);
        // 第三次新上传：3 > 2 → 淘汰最旧的 b（a 刚被大小写变体命中刷新过）。
        let _c = cached_upload(&mut cache, "c.t32", &mut next);
        assert_eq!(cache.counters(), (1, 3, 1));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.bytes(), 32);
    }

    /// docs/170：默认条数上限 256（容纳整张地图 4 块 76 个贴图名 + 掩码图 + 常见共享），
    /// 字节上限仍 64 MiB（最坏 GPU 估算内存不增）。旧默认 64 条在预取到 97+ 张时就会
    /// 把本图块贴图挤出常驻表 → 再访问时重传。
    #[test]
    fn default_upload_cache_limits_fit_whole_map_and_keep_byte_cap() {
        assert_eq!(DEFAULT_UPLOAD_CACHE_MAX_ENTRIES, 256, "docs/170：64 → 256");
        assert_eq!(DEFAULT_UPLOAD_CACHE_MAX_BYTES, 64 * 1024 * 1024, "字节上限不变");
        let mut cache = UploadCache::default();
        let mut next = 1u32;
        // 200 张 4×4 的小图（超过旧 64 条上限；字节 200*64=12.8KB 远低于 64MiB）。
        for i in 0..200 {
            let _ = cached_upload(&mut cache, &format!("map_tex_{i}.t32"), &mut next);
        }
        assert_eq!(
            cache.counters(),
            (0, 200, 0),
            "默认 256 条下 200 张不同贴图 0 淘汰（旧默认 64 会淘汰 136）"
        );
        assert_eq!(cache.len(), 200);
        // 第 257..260 条才触发 LRU：260 - 256 = 4 淘汰。
        for i in 200..260 {
            let _ = cached_upload(&mut cache, &format!("map_tex_{i}.t32"), &mut next);
        }
        assert_eq!(cache.counters().2, 4, "260 条 - 256 上限 = 4 条 LRU 淘汰");
        assert_eq!(cache.len(), 256);
    }

    /// 源码护栏：真 `Renderer` 的入口必须接到 `UploadCache`（没有 GPU 也能钉住接线）。
    ///
    /// 取文件里**第一处** `... fn xxx(`（真正的方法定义；测试源码在文件末尾），
    /// 截到该方法自己的 4 空格缩进右花括号。断言用到的关键语句必须出现在方法体内。
    #[test]
    fn renderer_upload_cache_wiring_source_guard() {
        fn body<'a>(src: &'a str, header: &str) -> &'a str {
            let start = src
                .find(header)
                .unwrap_or_else(|| panic!("renderer.rs 缺少 {header}"));
            let rest = &src[start..];
            let end = rest
                .find("\n    }\n")
                .unwrap_or_else(|| panic!("找不到 {header} 的方法体结尾"));
            &rest[..end]
        }
        let src = include_str!("renderer.rs");

        // 普通 upload 不碰常驻表（不能把旧单持有者语义搞混）。
        let plain = body(src, "pub fn upload(&mut self, surf: &fmt_image::Surface) -> TextureId");
        assert!(plain.contains("self.upload_raw(surf)"), "旧 upload 必须仍走独立上传");
        assert!(!plain.contains("upload_cache"), "旧 upload 不得登记进常驻表");
        // 旧 upload 走允许复用 free_slots 的 upload_raw；缓存走 fresh（永不复用）。
        assert!(
            src.contains("fn upload_raw(&mut self, surf: &fmt_image::Surface) -> TextureId {\n        self.upload_raw_inner(surf, true)\n    }"),
            "旧 upload 的 upload_raw 必须复用 free_slots（原语义不变）"
        );
        assert!(
            src.contains("fn upload_raw_fresh(&mut self, surf: &fmt_image::Surface) -> TextureId {\n        self.upload_raw_inner(surf, false)\n    }"),
            "缓存上传必须走 upload_raw_fresh（不复用旧 free_slots，TextureId 永不复用）"
        );

        // upload_cached：空 key 退化 → acquire（命中直接返回）→ admits → upload_raw_fresh
        // → insert_new → delete_cached_slots。
        let cached = body(src, "pub fn upload_cached(&mut self, key: &str");
        let empty_at = cached
            .find("if key.is_empty()")
            .expect("upload_cached 必须先处理空 key");
        let acquire_at = cached
            .find("self.upload_cache.acquire(key)")
            .expect("upload_cached 必须先查 acquire(key)");
        let admits_at = cached
            .find("self.upload_cache.admits(bytes)")
            .expect("upload_cached 必须检查上限 / admits");
        let raw_at = cached
            .find("self.upload_raw_fresh(surf)")
            .expect("upload_cached 未命中必须走 upload_raw_fresh");
        let insert_at = cached
            .find("self.upload_cache.insert_new(key, id, bytes)")
            .expect("upload_cached 上传后必须登记 insert_new");
        let trash_at = cached
            .find("self.delete_cached_slots(trash)")
            .expect("upload_cached 必须回收 insert_new 返回的淘汰句柄");
        assert!(
            empty_at < acquire_at && acquire_at < admits_at && admits_at < raw_at && raw_at < insert_at && insert_at < trash_at,
            "顺序必须是 空key退化 → acquire → admits → upload_raw_fresh → insert_new → delete_cached_slots"
        );

        // free_texture：先保护白图 → release；StillReferenced / NotHeld 直接 return；
        // LastReference 只摘槽、不还 free_slots；NotCached 才走旧的 slot.take + free_slots.push。
        let free = body(src, "pub fn free_texture(&mut self, id: TextureId)");
        let white_at = free
            .find("if Some(id) == self.white_texture")
            .expect("free_texture 必须先保护白图句柄");
        let release_at = free
            .find("self.upload_cache.release(id)")
            .expect("free_texture 必须查引用计数表");
        assert!(white_at < release_at, "白图保护必须在 release 之前");
        assert!(
            free.contains("ReleaseOutcome::StillReferenced(_) | ReleaseOutcome::NotHeld => return"),
            "还有引用（常驻）或多释放时必须直接 return、不得回收槽位"
        );
        let last_at = free
            .find("ReleaseOutcome::LastReference => {")
            .expect("free_texture 必须处理 LastReference（缓存淘汰后的物理回收）");
        let last_branch = &free[last_at..];
        let last_delete = last_branch
            .find("self.delete_cached_slots([id])")
            .expect("LastReference 必须走 delete_cached_slots（不还 free_slots）");
        let last_return = last_branch[last_delete..]
            .find("return;")
            .expect("LastReference 删完必须 return（不得落到旧 upload 的回收分支）");
        assert!(last_return > 0, "LastReference 分支不得落入旧回收路径");
        let legacy_branch = &free[last_at..];
        assert!(legacy_branch.contains("slot.take()"), "非缓存句柄仍走原来的物理回收（slot.take）");
        assert!(
            legacy_branch.contains("self.free_slots.push(id.0)"),
            "非缓存句柄释放后仍归还 free_slots（原语义不变）"
        );

        // delete_cached_slots：只 take、不 push free_slots（TextureId 永不复用）。
        let del = body(src, "fn delete_cached_slots(&mut self, ids: impl IntoIterator<Item = TextureId>)");
        assert!(del.contains("slot.take()"), "delete_cached_slots 必须物理摘掉槽位");
        assert!(
            !del.contains("free_slots.push"),
            "缓存淘汰 / 清空后的 TextureId 不得归还 free_slots（永不复用）"
        );
        // upload_raw_inner 的槽位分配：只有 reuse_freed_slots 才 pop free_slots，fresh 永远新 push。
        let raw_inner = body(src, "fn upload_raw_inner(\n        &mut self,");
        let reuse_at = raw_inner
            .find("let reused_slot = if reuse_freed_slots {")
            .expect("upload_raw_inner 必须按 reuse_freed_slots 决定是否 pop free_slots");
        let pop_at = raw_inner[reuse_at..]
            .find("self.free_slots.pop()")
            .expect("只有旧 upload 才 pop free_slots");
        let push_at = raw_inner
            .find("self.textures.push(Some(gpu_tex))")
            .expect("fresh 槽位必须 push 新下标（旧 id 不复用）");
        assert!(pop_at > 0 && reuse_at < push_at, "free_slots 复用与新槽位分配的顺序");

        // clear / set_limits：都必须经过 UploadCache 并把交回的句柄物理回收（不还 free_slots）。
        let clear = body(src, "pub fn clear_cached_textures(&mut self) -> usize");
        let clear_at = clear
            .find("self.upload_cache.clear()")
            .expect("clear_cached_textures 必须清空常驻表");
        let clear_del = clear
            .find("self.delete_cached_slots(trash)")
            .expect("clear_cached_textures 必须回收 clear 交回的句柄");
        assert!(clear_at < clear_del);
        assert!(!clear.contains("free_slots.push"), "clear 交回的句柄不得复用到 free_slots");
        let limits = body(src, "pub fn set_upload_cache_limits(&mut self, max_entries: usize, max_bytes: usize)");
        let limits_set = limits
            .find("self.upload_cache.set_limits(max_entries, max_bytes)")
            .expect("set_upload_cache_limits 必须调 set_limits");
        let limits_del = limits
            .find("self.delete_cached_slots(trash)")
            .expect("set_upload_cache_limits 必须回收降上限交回的句柄");
        assert!(limits_set < limits_del);

        // update_texture：缓存句柄（含 retired）不可原地覆盖 → 返回 false。
        let update = body(src, "pub fn update_texture(&mut self, id: TextureId");
        let guard_at = update
            .find("if self.upload_cache.is_cached(id)")
            .expect("update_texture 必须拒绝缓存句柄");
        let write_at = update
            .find("self.queue.write_texture(")
            .expect("update_texture 的写入路径");
        assert!(
            guard_at < write_at && update.contains("if self.upload_cache.is_cached(id) {\n            return false;\n        }"),
            "缓存句柄的 update_texture 必须在写入之前返回 false"
        );
    }

    #[test]
    fn viewport_for_rect_matches_letterbox_and_capture_rects() {
        // 1920×1080：4:3 画面居中 1440×1080，左右各 240。
        let vp = viewport_for_rect(
            ViewTransform::letterbox(640, 480, 1920, 1080).image_rect(),
            1920,
            1080,
        )
        .expect("1080p 的 image_rect 应有效");
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (240.0, 0.0, 1440.0, 1080.0));
        assert_eq!((vp.scissor_x, vp.scissor_y, vp.scissor_w, vp.scissor_h), (240, 0, 1440, 1080));
        // 640×480 窗口：铺满，无偏移。
        let vp = viewport_for_rect(
            ViewTransform::letterbox(640, 480, 640, 480).image_rect(),
            640,
            480,
        )
        .unwrap();
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (0.0, 0.0, 640.0, 480.0));
        // capture：离屏纹理就是逻辑分辨率，viewport 必须铺满整个目标。
        let vp = viewport_for_rect(Rect::new(0.0, 0.0, 640.0, 480.0), 640, 480).unwrap();
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (0.0, 0.0, 640.0, 480.0));
        assert_eq!((vp.scissor_x, vp.scissor_y, vp.scissor_w, vp.scissor_h), (0, 0, 640, 480));
        // 高度为奇数留下 0.5 黑边：带小数的 viewport 仍合法，scissor 覆盖它且不越界。
        let vp = viewport_for_rect(
            ViewTransform::letterbox(640, 480, 1280, 961).image_rect(),
            1280,
            961,
        )
        .unwrap();
        assert!((vp.y - 0.5).abs() < 1e-6);
        assert_eq!(vp.scissor_y, 0);
        assert_eq!(vp.scissor_y + vp.scissor_h, 961);
        assert!(vp.scissor_x + vp.scissor_w <= 1280);
        // 零面积 / 越界 rect 不产生非法 viewport。
        assert!(viewport_for_rect(Rect::new(0.0, 0.0, 0.0, 10.0), 640, 480).is_none());
        assert!(viewport_for_rect(Rect::new(-100.0, 0.0, 50.0, 10.0), 640, 480).is_none());
        // identity（历史兼容）模式把 rect 裁到表面内，至少不会向 wgpu 提交越界参数。
        let vp = viewport_for_rect(Rect::new(0.0, 0.0, 640.0, 480.0), 320, 240).unwrap();
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (0.0, 0.0, 320.0, 240.0));
    }

    #[test]
    fn renderer_3d_pass_and_capture_wiring_source_guard() {
        fn body<'a>(src: &'a str, header: &str) -> &'a str {
            let start = src
                .find(header)
                .unwrap_or_else(|| panic!("renderer.rs 缺少 {header}"));
            let rest = &src[start..];
            let end = rest
                .find("\n    }\n")
                .unwrap_or_else(|| panic!("找不到 {header} 的方法体结尾"));
            &rest[..end]
        }
        let src = include_str!("renderer.rs");

        // begin_frame：清 3D staging；交换链重配后使 depth 失效。
        let begin = body(src, "pub fn begin_frame(&mut self) -> bool");
        assert!(begin.contains("self.stage3d.clear()"), "begin_frame 必须清本帧 3D 提交");
        assert!(
            begin.contains("self.gfx3d.invalidate_depth()"),
            "Outdated/Lost 后必须让 depth 失效"
        );
        let resize = body(src, "pub fn resize(&mut self, width: u32, height: u32)");
        assert!(
            resize.contains("self.gfx3d.invalidate_depth()"),
            "resize 后必须让 depth 失效"
        );

        // end_frame：可选 3D pass 先录；2D 用 Load 承接；无 3D 时仍 Clear。
        let end = body(src, "pub fn end_frame(&mut self)");
        let prepare = end.find("let prepared3d = self.prepare_3d();").expect("必须先准备 3D");
        let color_clear_3d = end
            .find("load: wgpu::LoadOp::Clear(BACKGROUND_CLEAR)")
            .expect("3D pass 的 color 必须 Clear");
        let depth_clear = end
            .find("load: wgpu::LoadOp::Clear(1.0)")
            .expect("depth 必须 Clear(1.0)");
        let d3 = end.find("record_3d_batches(").expect("必须录制 3D draw");
        let d2 = end
            .find("record_2d_batches(&mut pass, self, &self.globals_bind_group)")
            .expect("必须录制 2D draw");
        assert!(prepare < color_clear_3d && color_clear_3d < depth_clear && depth_clear < d3);
        assert!(d3 < d2, "3D 必须先于 2D HUD");
        assert!(
            end.contains("load: if drew_3d {\n                            wgpu::LoadOp::Load\n                        } else {\n                            wgpu::LoadOp::Clear(BACKGROUND_CLEAR)\n                        }"),
            "有 3D 时 2D 必须 Load；无 3D 时必须保留旧 Clear 路径"
        );
        let submit = end.find("self.queue.submit(Some(encoder.finish()))").expect("提交");
        let present = end.find("surface.present()").expect("present");
        let capture = end.find("self.capture_frame_offscreen()").expect("capture");
        let stage_clear = end.find("self.stage3d.clear()").expect("capture 后清 stage3d");
        assert!(submit < present && present < capture && capture < stage_clear);
        assert!(
            end.find("self.vertices.clear()").unwrap() < stage_clear,
            "顶点与 3D staging 都应在 capture 后清"
        );

        // capture：也先 prepare 3D、用 logical 尺寸 depth、重放 3D，再 Load 录 2D。
        let cap = body(src, "fn capture_frame_offscreen(&mut self) -> Option<CapturedFrame>");
        assert!(cap.contains("let prepared3d = self.prepare_3d();"));
        assert!(cap.contains("DepthTarget::new(&self.device, w, h)"));
        let cap_d3 = cap.find("record_3d_batches(").expect("capture 也必须重放 3D");
        let cap_d2 = cap
            .find("record_2d_batches(&mut pass, self, &capture_bind_group)")
            .expect("capture 也必须重放 2D");
        assert!(cap_d3 < cap_d2, "capture 的 3D 必须在 2D 之前");
        assert!(
            cap.contains("load: if drew_3d {\n                            wgpu::LoadOp::Load\n                        } else {\n                            wgpu::LoadOp::Clear(BACKGROUND_CLEAR)\n                        }"),
            "capture 有 3D 时 Load，无 3D 时保留旧 Clear"
        );
        // 旧的 capture 内联 2D 循环必须已被共享函数取代（避免两条路径漂移）。
        assert!(!cap.contains("pass.set_vertex_buffer(0, self.vertex_buffer.slice(..))"));

        // 3D 方法存在且只登记、不直接开 pass（on_frame 拿不到 encoder）。
        let draw = body(src, "pub fn draw_mesh3d(&mut self, draw: MeshDraw)");
        assert!(draw.contains("self.stage3d.draws.push("));
        assert!(!draw.contains("begin_render_pass"));
        assert!(src.contains("pub fn create_mesh3d("));
        assert!(src.contains("pub fn free_mesh3d("));
        assert!(src.contains("pub fn set_camera3d("));
        assert!(src.contains("pub fn set_lights3d("));
    }

    #[test]
    fn gpu_3d_pipeline_renders_lit_textured_triangle() {
        use crate::math3d::Mat4;
        use crate::renderer3d::{Camera3d, Light3d, Material3d, MeshVertex};

        // 离屏无窗口设备（与本文件既有 GPU 测试同一模式；无适配器时跳过）。
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                force_fallback_adapter: false,
                compatible_surface: None,
            }))
        else {
            eprintln!("跳过：这台机器没有可用 GPU 适配器");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("rt-gfx 3d test"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .expect("请求设备失败");

        const W: u32 = 32;
        const H: u32 = 32;
        let format = wgpu::TextureFormat::Rgba8Unorm;

        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d test color"),
            size: wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());

        // 1×1 白贴图（真实路径里由 solid_texture / upload 提供，这里直接建等价资源）。
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("3d test white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let tex_view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("3d test texture layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let tex_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("3d test texture bind"),
            layout: &tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&tex_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let textures = vec![Some(GpuTexture {
            bind_group: tex_bind,
            width: 1,
            height: 1,
            _texture: tex,
            _view: tex_view,
        })];

        // 真正的 Gfx3d：同一套管线/布局/深度逻辑，直接做无窗口 GPU 出图验证。
        let mut gfx = Gfx3d::new(&device, &tex_layout, format);
        let vertex = |x: f32, y: f32, z: f32| MeshVertex {
            position: [x, y, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.5, 0.5],
        };
        let vertices = [vertex(-2.0, -2.0, 2.0), vertex(2.0, -2.0, 2.0), vertex(0.0, 2.0, 2.0)];
        let mesh = gfx
            .create_mesh(&device, &queue, &vertices, &[0, 1, 2])
            .expect("创建测试网格失败");
        assert!(gfx.is_mesh_valid(mesh));

        let camera = Camera3d::new(Mat4::IDENTITY, 60.0_f32.to_radians(), 1.0, 100.0);
        // direction 是光传播方向：-Z 表示从相机一侧照向 +Z，法线 +Z 的 N·L=1。
        // diffuse 用绿色验证 Lambert，ambient 用 (0.2,0,0.2) 验证环境项。
        let light = Light3d {
            direction: [0.0, 0.0, -1.0],
            diffuse: [0.0, 1.0, 0.0],
            specular: [0.0; 3],
            ambient: [0.2, 0.0, 0.2],
        };
        let material = Material3d {
            diffuse: [1.0, 1.0, 1.0, 1.0],
            ambient: [1.0, 1.0, 1.0],
            lighting: true,
            ..Material3d::default()
        };
        let mut stage = Stage3d::new();
        stage.camera = Some(camera);
        stage.set_lights(&[light]);
        stage.draws.push(StagedMeshDraw {
            mesh,
            texture: TextureId(0),
            model: Mat4::IDENTITY,
            material,
        });
        // 第二条：`additive=true` 走 3D 加法 FX 管线（真实 CEffect 走的就是它）。白贴图 × 纯蓝、无光照，
        // 放在已有不透明三角形之上（同 z；FX 管线不写深度、LessEqual）→ 蓝通道 +255 且绿色仍保留。
        // 若错走不透明管线，这里会变成 [0,0,255]（绿色被覆盖）；若没画（管线选择错），蓝通道不变。
        let fx_vertices = [
            vertex(-0.8, -0.8, 2.0),
            vertex(-0.2, -0.8, 2.0),
            vertex(-0.2, -0.2, 2.0),
        ];
        let fx_mesh = gfx
            .create_mesh(&device, &queue, &fx_vertices, &[0, 1, 2])
            .expect("创建加法 FX 测试网格失败");
        stage.draws.push(StagedMeshDraw {
            mesh: fx_mesh,
            texture: TextureId(0),
            model: Mat4::IDENTITY,
            material: Material3d {
                diffuse: [0.0, 0.0, 1.0, 1.0],
                ambient: [1.0, 1.0, 1.0],
                lighting: false,
                additive: true,
                ..Material3d::default()
            },
        });
        let active = [0_usize, 1_usize];
        assert!(gfx.prepare_frame(&device, &queue, (W, H), &stage, &active));
        let depth = DepthTarget::new(&device, W, H);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rt-gfx 3d gpu test"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rt-gfx 3d test pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_viewport(0.0, 0.0, W as f32, H as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, W, H);
            record_3d_batches(&mut pass, &gfx, &textures, &stage, &active);
        }
        let unpadded = W * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("3d test readback"),
            size: u64::from(padded) * u64::from(H),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(H),
                },
            },
            wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);
        let data = slice.get_mapped_range();
        let rgba = strip_row_padding(&data, padded, unpadded, H);
        drop(data);
        readback.unmap();
        let pixel = |x: u32, y: u32| {
            let i = ((y * W + x) * 4) as usize;
            [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
        };
        let center = pixel(W / 2, H / 2);
        assert!(
            center[1] > 200,
            "中心像素应有绿色 Lambert 贡献，实际 {center:?}"
        );
        assert!(
            (30..=80).contains(&center[0]),
            "ambient 红分量应约为 0.2*255，实际 {center:?}"
        );
        assert!(
            (30..=80).contains(&center[2]),
            "ambient 蓝分量应约为 0.2*255，实际 {center:?}"
        );
        assert!(center[3] >= 250, "不透明三角形 alpha 应接近 255: {center:?}");
        let corner = pixel(0, 0);
        assert!(
            corner[0] < 5 && corner[1] < 5 && corner[2] < 5,
            "三角形外应保留清屏黑色，实际 {corner:?}"
        );
        let fx_px = pixel((W as f32 * 0.28) as u32, (H as f32 * 0.78) as u32);
        assert!(
            fx_px[2] > 240 && fx_px[1] > 180 && fx_px[0] < 100,
            "3D 加法 FX 应叠加蓝通道并保留底层绿色（不透明管线会覆盖绿色成 [0,0,255]）：{fx_px:?}"
        );
    }
}
