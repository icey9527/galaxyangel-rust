//! 场景加载：把一张 `.rat` 读进来、解析贴图清单、上传到 GPU。
//!
//! 职责：`LoadedScene` / `TextureInfo` / `SceneError` 三个数据类型，
//! 以及 `load_one`（单张贴图）与 `load_scene`（整张场景）两个加载入口。
//! 不含任何动画、绘制或路由逻辑。
//!
//! # 按钮四态变体贴图（第 1 层 A）
//!
//! 原版加载 `.rat` 时，只要对象的 `button_id != -1` 且 `%sf%s` / `%sl%s` / `%sb%s`
//! 三张派生贴图**在容器里存在**，就会把它们一起打开（`0x62092710` 的
//! 三次 `sprintf` + `0x62088B30` 查找；`docs/97` §1.2）。之后悬停/锁定/禁用
//! 只是切显示哪一张（`0x62092C60`）。
//!
//! 所以这里也必须**在加载期就把变体传上去**：它不只是「多加载几张图」，
//! 它决定了运行期「这张按钮按下去有没有高亮」。容器里没有的就静默跳过
//! （原版 `OpenGObj` 返回 `NULL` 时不报错，只是把该态降级）。
//!
//! 变体名一律走 [`variant_name`]（`rt-rat-scene`）：名字的拼法只有一处真相，
//! 上层不必（也不许）自己拼 `format!("{stem}f{ext}")`。

use std::collections::{BTreeMap, BTreeSet};

use rt_gfx::{Renderer, TextureId};
use rt_rat_scene::{collect_textures, variant_name, PrmTable, TextureTable};

use crate::assets_source::Assets;
use crate::modes::collect_prms;

/// 不是贴图的扩展名（`.prm` 不是贴图但由 [`collect_prms`] 单独解析；
/// `.tan` 不在这里：单帧 `.tan` 由 [`decode_one_in`] 按帧表切出帧 0 当静态贴图，
/// 多帧由 [`load_tan_anim`] 解码全部帧）。
pub(super) const NON_TEXTURE_EXTENSIONS: [&str; 0] = [];

/// 按钮四态变体要额外尝试的后缀（顺序 = `docs/97` §1.1 的 `Focus` / `Locked` / `Blocked`）。
///
/// 只穷举**后缀字符**而不写三个具名常量：名字的拼法只有一处真相
/// （[`variant_name`]），多一层映射只会多一处能写错的地方。
pub(super) const BUTTON_VARIANT_SUFFIXES: [char; 3] = ['f', 'l', 'b'];

/// `.tan` 多帧动画的一帧（对应 `CGTanObj` 帧表里的一个 `CGT32Obj`）。
///
/// 类型本体在 [`fmt_tan`]（`docs/57` §6 的格式解析 + §3.1 的换帧规则），
/// 标题与 ADV **共用同一份**；这里只把帧内容固定成「已上传的贴图句柄 + 尺寸」。
pub(super) type TanFrame = fmt_tan::TanFrame<TextureId>;

/// `.tan` 多帧动画状态（对应 `CGTanObj`，`0x62099DE0` + `0x6209A290`）。
///
/// 时间轴（`steps`）、当前项（`step_idx`）、剩余毫秒（`remaining_ms`）与换帧规则
/// 全在 [`fmt_tan::TanAnim`] 里 —— 那是 `docs/57` §3.1 的唯一实现，
/// 标题画面与 ADV 的等待点击光标都用它，**不许**在这里另写一份。
pub(super) type TanAnim = fmt_tan::TanAnim<TanFrame>;

/// 一个已装好的 `.rat` 场景：描述表 + 名称→尺寸表 + 名称→GPU 句柄。
pub(super) struct LoadedScene {
    /// 场景名（用于日志）
    pub(super) name: String,
    /// 解析后的描述表
    pub(super) rat: fmt_rat::Rat,
    /// 贴图名 → (宽, 高)。解不出的（`.prm` / `.tan`）填 `(0, 0)`
    pub(super) table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄。没上传的是 `None`
    pub(super) ids: Vec<Option<TextureId>>,
    /// 每张贴图的诊断状态（给终端输出用）
    pub(super) textures: Vec<TextureInfo>,
    /// 已上传的按钮变体贴图。
    ///
    /// 键：`(base 贴图名小写, 变体后缀)`；值：该变体的 GPU 句柄与尺寸。
    ///
    /// # 为什么键是「贴图名 + 后缀」而不是 `button_id`
    ///
    /// 变体名是从**贴图名**派生的（`"%sf%s"` 只吃主干 + 扩展名，根本不知道
    /// `button_id`，`docs/97` §1.2），所以「这个按钮有没有高亮图」本来就是
    /// 贴图名层面的问题。用 `button_id` 当键既会漏掉 `lMaster` 副本，
    /// 又会在两张 `.rat` 用同一个编号指向不同贴图时给出错答案。
    pub(super) variant_ids: BTreeMap<(String, char), (TextureId, u32, u32)>,
    /// 各贴图头部的绘制优先级（`0x08` u32 LE，小写名为键；`CGMan` 按升序绘制）。
    pub(super) priorities: BTreeMap<String, u32>,
    /// `.prm` 全屏实色图元表（名字 → 顶点包围盒 + 混合位）。
    ///
    /// # 它为什么不是 `ids` 里的一个句柄
    ///
    /// `.prm` **没有像素数据**（原版 `CPRMObj`：一组顶点 + 每个 tick 由 `.rat`
    /// 关键帧灌进来的顶点色，见 `docs/98` §3）。所以它不能上传成贴图。
    ///
    /// 接线前这里用「1×1 纯色 Surface」冒充，**能画**，但有四处不对：
    ///
    /// 1. RGB 在加载期被固定成该对象**首帧**的 `diffuse`。发行数据的 38393 对相邻
    ///    关键帧 RGB 从未变化（`SceneQuad::tint` 的注释），所以这一条碰巧看不出来 ——
    ///    但它是「颜色不跟 tick 走」的结构性错误，一旦有 RGB 变化的数据就会错；
    /// 2. 每张 `.prm` 多上传一张 1×1 贴图（106 个 `.prm` 就是 106 张废贴图）；
    /// 3. 混合位靠 `is_additive_texture` 读「贴图头 `+0x04`」得来，而 `.prm` 的
    ///    `+0x04` 是 `state` —— 数值上与 `state & 0x2` 同源，属于**巧合**能对上，
    ///    不是同一条判据；
    /// 4. `adv/menu.rs` 另外写了一条「按名字特判 + 硬编码 640×480」的路径。
    ///
    /// 现在颜色只有一处真相：该 tick 关键帧的 `AARRGGBB`。
    ///
    /// 本表只存**不随 tick 变**的东西（局部几何 + 混合位）；颜色每帧从
    /// `.rat` 关键帧拿（[`rt_rat_scene::SceneQuad::argb`]）。
    ///
    /// 加载期由 [`collect_prms`] 填，绘制期交给
    /// [`rt_rat_scene::plan_frame_dual_with_prm`]。
    pub(super) prm: PrmTable,
    /// 各贴图头部的位置偏移（`0x0C, 0x10` i32 LE，小写名为键；用于 `%sf`/`%sl`/`%sb` 变体相对常态图的像素偏移）。
    pub(super) origins: BTreeMap<String, (i32, i32)>,
    /// 多帧 `.tan` 动画表（key = 小写资源名，如 `pxbtn01b.tan`）。
    pub(super) tan_anims: BTreeMap<String, TanAnim>,
    /// 头部 `flags & 0x02 != 0` 的贴图名（小写），绘制时走 `BlendMode::Additive`（`Iks2DGrp.c:11829`）。
    pub(super) additive_textures: BTreeSet<String>,
}

impl LoadedScene {
    /// 取某张贴图头部的绘制优先级（`0x08`）。
    pub(super) fn priority_of(&self, name: &str) -> Option<u32> {
        self.priorities.get(&name.to_ascii_lowercase()).copied()
    }

    /// 取某张贴图头部的位置偏移（`0x0C, 0x10`）。
    pub(super) fn origin_of(&self, name: &str) -> Option<(i32, i32)> {
        self.origins.get(&name.to_ascii_lowercase()).copied()
    }
    /// 取某张贴图某个变体的 `(GPU 句柄, 宽, 高)`。
    ///
    /// 返回 `None` = 容器里没有这张变体（或解码失败），调用方应回退到常态贴图。
    /// **不做名字拼接**：拼法在 [`variant_name`] 里，这里只查已经在加载期算好的表。
    pub(super) fn variant(&self, base_name: &str, suffix: char) -> Option<(TextureId, u32, u32)> {
        if let Some(vname) = variant_name(base_name, suffix) {
            if let Some(frame) = self
                .tan_anims
                .get(&vname.to_ascii_lowercase())
                .and_then(|anim| anim.current_frame())
            {
                return Some((frame.id, frame.size.0, frame.size.1));
            }
        }
        self.variant_ids
            .get(&(base_name.to_ascii_lowercase(), suffix))
            .copied()
    }

    pub(super) fn advance_tan_anims(&mut self, dt_ms: u32) {
        for anim in self.tan_anims.values_mut() {
            anim.advance(dt_ms);
        }
    }

    pub(super) fn current_tan_frame(&self, name: &str) -> Option<&TanFrame> {
        self.tan_anims
            .get(&name.to_ascii_lowercase())
            .and_then(|anim| anim.current_frame())
    }

    pub(super) fn is_additive(&self, name: &str) -> bool {
        self.additive_textures.contains(&name.to_ascii_lowercase())
    }

    /// 收集本场景持有的全部 GPU 贴图句柄（主贴图 + 按钮变体 + `.tan` 多帧），
    /// 供换场/退出时交给 `Renderer::free_texture` 回收。
    ///
    /// docs/160：`ids` 的条目与 `upload_cached` 的调用一一对应，**必须原样保留**
    /// （每次调用换 1 份引用）；而 `variant_ids` 记的是 [`load_button_variants`]
    /// 已经推进 `ids` 的**同一个句柄**，不是第二次 `upload_cached`。引用计数下
    /// 这里再列一遍会让一次 `free_texture` 释放两份引用，把其它场景仍在用的共享
    /// 贴图一起删掉 —— 所以只补 `ids` 里没出现过的变体 / `.tan` 帧句柄。
    /// docs/163：`.tan` 多帧改为 `upload_cached("名字#tan{帧号}")`（见 [`load_tan_anim`]），
    /// 帧句柄与 `ids` / `variant_ids` 的按名句柄天然不同；这里仍按 `seen` 去重，
    /// 保证「每个不同 id 恰好交出一次」，与每次 acquire 配一次 release 一致。
    pub(super) fn collect_texture_ids(&self, out: &mut Vec<TextureId>) {
        let start = out.len();
        out.extend(self.ids.iter().flatten().copied());
        let mut seen: std::collections::HashSet<TextureId> =
            out[start..].iter().copied().collect();
        for &(id, _, _) in self.variant_ids.values() {
            if seen.insert(id) {
                out.push(id);
            }
        }
        for anim in self.tan_anims.values() {
            for f in anim.frames() {
                if seen.insert(f.id) {
                    out.push(f.id);
                }
            }
        }
    }

    /// 对象下标 `obj` 的像素来源贴图名（沿 `lMaster` 解析）。
    ///
    /// `sprites()` 用它把「这个 quad 是哪个按钮」翻成「该显示哪张变体」。
    pub(super) fn object_texture_name(&self, obj: usize) -> Option<&str> {
        let src = rt_rat_scene::pixel_source(&self.rat, obj);
        let name = &self.rat.objects().get(src)?.name;
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

/// 一张贴图的加载结果，纯粹为了打印得清楚。
pub(super) struct TextureInfo {
    /// 贴图名（原始拼写）
    pub(super) name: String,
    /// 头里的宽高；`(0, 0)` = 不是贴图或解码失败
    pub(super) size: (u32, u32),
    /// 是否真的上传到了 GPU
    pub(super) uploaded: bool,
    /// 失败原因（成功时为 `None`）
    pub(super) problem: Option<String>,
}

/// 场景加载失败的原因。照 `assets::LoadError` 的写法：手写 enum + Display，不引依赖。
#[derive(Debug)]
pub(super) enum SceneError {
    /// 资源层报错（`Assets` 统一入口给的字符串）
    Assets(String),
    /// `.rat` 解析失败
    Rat(fmt_rat::RatError),
    /// 一个对象都没有 —— 没有意义的场景
    Empty,
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Assets(m) => write!(f, "{m}"),
            Self::Rat(e) => write!(f, ".rat 解析失败：{e}"),
            Self::Empty => write!(f, "场景里一个对象都没有"),
        }
    }
}

impl std::error::Error for SceneError {}

/// 按名字取一张贴图的尺寸与像素，填进表并上传。
///
/// 返回 `Ok(None)` = **本来就不是贴图**（`.prm` / 多帧 `.tan` 等），不是错误；
/// 返回 `Err` = 名字在容器里找不到，或是贴图却解不开（真错误，要说出来）。
fn is_additive_texture(assets: &Assets, name: &str) -> bool {
    let Ok(bytes) = assets.read_path(name) else {
        return false;
    };
    let Some(flags) = bytes
        .get(4..8)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
    else {
        return false;
    };
    (flags & 0x02) != 0
}

fn load_tan_anim(assets: &Assets, renderer: &mut Renderer, name: &str) -> Option<TanAnim> {
    if !name.to_ascii_lowercase().ends_with(".tan") {
        return None;
    }
    let bytes = assets.read_path(name).ok()?;
    // 格式解析（头部 + 两张偏移表 + 序列块）在 `fmt-tan` 里，
    // 这里只做「把每一帧的字节解成 Surface 再上传」这一件需要 GPU 的事。
    let tan = fmt_tan::Tan::parse(&bytes).ok()?;
    // docs/163：没有帧或没有时间轴时 `TanAnim::new` 会返回 `None` —— 若先上传了帧再被
    // 它丢掉，那几份已 acquire 的缓存引用就没人还了。先判空，避免空转 acquire。
    if tan.frames.is_empty() || tan.steps.is_empty() {
        return None;
    }
    let mut frames: Vec<TanFrame> = Vec::with_capacity(tan.frames.len());
    for (index, slice) in tan.frames.iter().enumerate() {
        let Some(surf) = fmt_image::Surface::decode(slice).ok() else {
            // docs/163：半途解码失败 —— 已 acquire 的帧引用要还回去，不能把半张帧表丢掉。
            for frame in &frames {
                renderer.free_texture(frame.id);
            }
            return None;
        };
        // docs/163：每帧一个稳定 key（`name#tan{i}`，与嵌入首帧的按名 key 不冲突），
        // 走常驻缓存 —— 换场后重新加载同一 `.tan` 直接命中同一批 TextureId、零重传。
        // 每个成功上传的帧 id 记进 TanFrame，由 `collect_texture_ids` 逐帧交出一次。
        let key = crate::tex_cache::tan_frame_gpu_key(name, index);
        let id = renderer.upload_cached(&key, &surf);
        frames.push(TanFrame {
            id,
            size: (surf.width, surf.height),
            additive: tan.flags & 0x2 != 0
                || fmt_image::Header::parse(slice)
                    .map(|h| h.is_additive())
                    .unwrap_or(false),
        });
    }
    // flags 一并交给播放器：bit19 停末帧（docs/290）。
    TanAnim::with_flags(frames, tan.steps, tan.flags)
}

/// 读一张贴图并解码成 `(宽, 高, 优先级, 像素)`；`Ok(None)` = **本来就不是贴图**。
///
/// `.prm` 在这里一律返回 `None`：它不是贴图，几何与混合位由 [`collect_prms`]
/// 建表、颜色每帧从 `.rat` 关键帧取。
///
/// 以前这里解成「1×1 纯色 + 640×480 尺寸」：那个颜色在**加载期**就定死了
/// （该对象首帧 `diffuse` 的 RGB），tick 只影响 alpha。发行数据的 RGB 恰好从不变化，
/// 所以肉眼看不出来 —— 但那是巧合，不是「颜色跟着关键帧走」。
/// 见 `docs/98` §3 与 [`LoadedScene::prm`] 列的四点。
fn decode_one(
    assets: &Assets,
    name: &str,
) -> Result<Option<(u32, u32, u32, std::sync::Arc<fmt_image::Surface>)>, String> {
    // docs/146：生产路径统一走进程级解码 LRU（见 `decode_one_in`）。
    crate::tex_cache::with_cache(|cache| decode_one_in(cache, assets, name))
}

/// [`decode_one`] 的缓存参数化版本（测试可注入独立 `DecodedTextureCache`）。
fn decode_one_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    name: &str,
) -> Result<Option<(u32, u32, u32, std::sync::Arc<fmt_image::Surface>)>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }
    // `.prm` 在读字节**之前**就分流：它不是贴图，任何 T32/TBM 解码路径都不该碰它
    if ext == "prm" {
        return Ok(None);
    }

    // docs/146：静态贴图（`.t32` / `.tbm` / T32 家族）走有界 LRU ——
    // `read_path + Header::parse + Surface::decode` 只在首次做，之后拿同一个
    // `Arc<Surface>`；`renderer.upload` 仍由每个 `LoadedScene` 自己做、自己回收。
    // `.tan` 是容器（TAN 头 + 时间轴 + 帧偏移表 + 内嵌帧贴图），**不进这张缓存**，照旧解码。
    if ext != "tan" {
        let img = crate::tex_cache::decode_image_into(cache, assets, name)?;
        return Ok(Some((
            img.width,
            img.height,
            img.priority,
            std::sync::Arc::clone(&img.surface),
        )));
    }

    let bytes = assets
        .read_path(name)
        .map_err(|e| format!("容器里找不到它（{e}）"))?;

    // 原版 `CGTanObj::Load`（`sub_62099DE0`）按帧偏移表切出每一帧（每帧是一张完整
    // `T32 `/`4444`/`1555`/`TBM `），单帧 `.tan` 的 `frames[0]` 就是它一直显示的那张图。
    // 解析走 `fmt_tan::Tan::parse_any`（docs/169：此前这里写死 `&bytes[0x40..]`，只对
    // 「seqCount=1 且 frameCount=1」的头部形状碰巧成立）。多帧 `.tan` 不是静态贴图：
    // 返回 `Ok(None)`，由 [`load_tan_anim`] 走 `TanAnim` 播全部帧。
    let tan = fmt_tan::Tan::parse_any(&bytes).map_err(|e| format!("TAN 解析失败：{e}"))?;
    if tan.frames.len() != 1 {
        return Ok(None);
    }
    let img_slice = tan.frames[0];

    let header = fmt_image::Header::parse(img_slice).map_err(|e| format!("头解析失败：{e}"))?;
    let surface = fmt_image::Surface::decode(img_slice).map_err(|e| format!("像素解码失败：{e}"))?;
    // TAN 头的 `+0x14` 才是 `CGObj+0x0C` 的绘制优先级来源（不是内嵌帧头自己的 `+0x08`）。
    let priority = tan.priority;
    Ok(Some((
        header.width,
        header.height,
        priority,
        std::sync::Arc::new(surface),
    )))
}

fn decode_origin_for_rat(assets: &Assets, name: &str) -> Option<(i32, i32)> {
    // docs/146：刚 `decode_one` 过的 `.t32`/`.tbm` 已在解码缓存里，
    // 原点就是头 `+0x0C/+0x10`（`Header::pos_x/pos_y`）⇒ 不再为两个整数重读整条容器。
    // `.tan` 不是缓存项（它的原点从帧表切出的帧 0 头里取，见下）。
    if !name.to_ascii_lowercase().ends_with(".tan") {
        if let Some(img) = crate::tex_cache::peek(name) {
            return Some(img.origin);
        }
    }
    let bytes = assets.read_path(name).ok()?;
    let slice = if name.to_ascii_lowercase().ends_with(".tan") {
        // 帧 0 从帧偏移表来（不再假设固定在 0x40）；origin 取内嵌帧头的 +0x0C/+0x10。
        let tan = fmt_tan::Tan::parse_any(&bytes).ok()?;
        *tan.frames.first()?
    } else {
        bytes.as_slice()
    };
    if slice.len() < 0x14 {
        return None;
    }
    let ox = i32::from_le_bytes([slice[0x0C], slice[0x0D], slice[0x0E], slice[0x0F]]);
    let oy = i32::from_le_bytes([slice[0x10], slice[0x11], slice[0x12], slice[0x13]]);
    Some((ox, oy))
}

/// 「容器里读出来 + 解码」→「上传到 GPU」两半。
///
/// # 为什么拆成两半
///
/// 上传要真 GPU，所以整条链路没法单测；可「容器里有没有这张图、解不解得开」
/// 是**能**单测的（[`decode_one`]），而它正是按钮高亮最容易坏的一环
/// （变体名拼错 / 容器里没有 / `.tan` 不是贴图）。
/// 合并成一个函数的话，这些分支就只剩「开窗看一眼」这一种验证手段。
fn load_one(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Result<Option<(u32, u32, u32, TextureId)>, String> {
    let Some((width, height, priority, surface)) = decode_one(assets, name)? else {
        return Ok(None);
    };
    // 尺寸以**贴图自己的头**为准：`plan_frame` 的 dest.w/h 是
    // 「贴图宽高 × stretch%」，填错了位置就全错（而且错得很像「图片没对齐」）
    //
    // docs/160：按贴图名共享 GPU 上传（同 `tex_cache` 的 CPU 解码键）。
    // 换场时 `apply_pending` 先加载新场景、再把旧场景的句柄交回 `free_texture`：
    // 新旧共用的贴图在加载时命中同一个 `TextureId`（refs=2），旧场景释放只减到 1，
    // 新场景的画面不会因为旧句柄被回收而缺图。
    let id = renderer.upload_cached(name, &surface);
    Ok(Some((width, height, priority, id)))
}

/// 从容器读一张 `.t32`/`.tbm` 贴图并上传到 GPU，返回 `(tex, w, h, priority, origin_x, origin_y)`。
pub(super) fn load_t32_with_header(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Option<(TextureId, u32, u32, u32, i32, i32)> {
    // docs/146：与 `decode_one` 共用同一张解码缓存（按钮变体 / 数字贴图跨场景复用）。
    let img = crate::tex_cache::decode_image(assets, name).ok()?;
    // docs/160：这次 `upload_cached` 换来的 1 份引用由调用方（`AlbumBar`）记进
    // `bgm_digits` / `page_digits` / `bgm_thumbs` / `page_thumbs`，并在
    // `AlbumBar::collect_texture_ids` 里随其它句柄一起交回 `free_texture` 一次。
    let id = renderer.upload_cached(name, &img.surface);
    Some((
        id,
        img.width,
        img.height,
        img.priority,
        img.origin.0,
        img.origin.1,
    ))
}

/// 把一批按钮变体贴图也上传进场景。
///
/// 输入：`names`（`collect_textures` 的结果，即所有会被引用的贴图名）。
/// 对**每一个** base 名字试 `f` / `l` / `b` 三张派生名；容器里没有的静默跳过
/// （原版 `OpenGObj` 返回 `NULL` 就是这个效果，见 `docs/97` §1.2 的三次
/// `test eax, eax / je` 跳过分支）。
///
/// # 为什么对「所有贴图名」都试，而不是只对 `button_id != -1` 的对象
///
/// 原版的判断挂在按钮对象上（`0x620944CF` 检查 `button_id != -1`）。但那一步
/// 只影响**要不要派生名字**，派生出来的名字照样只是一个名字 —— 而容器
/// 里有没有这张图完全由数据说话。对全部名字试一遍的结果：
///
/// * 按钮对象：与只对按钮试**完全一致**（非按钮的基础名没有 `f`/`l`/`b` 变体，
///   实测 `ptbase.tbm` / `pteff03.t32` 都没有）；
/// * 代价：每个名字多 3 次 `Assets::read_path` 的**索引二分**（不是解压）。
///   40 个对象的场景 ≈ 120 次二分，微秒级。
///
/// 好处是**不会漏**：将来若某个装饰对象也有了 `%sf` 变体，这里不需要改。
/// 这个取舍写在类型上（`variant_ids` 以贴图名为键）而不是藏在判断里。
fn load_button_variants(
    assets: &Assets,
    renderer: &mut Renderer,
    names: &[String],
    table: &mut TextureTable,
    ids: &mut Vec<Option<TextureId>>,
    textures: &mut Vec<TextureInfo>,
    variant_ids: &mut BTreeMap<(String, char), (TextureId, u32, u32)>,
    origins: &mut BTreeMap<String, (i32, i32)>,
) {
    for base in names {
        // `.prm` / `.tan` 不是贴图，`fmt-image` 解不开；变体也不用试
        // （实测 `pxbtn01.tan` 确实有 `f`/`l`/`b`，但 `fmt-image` 目前
        // 只认 T32/TBM，所以这里如实跳过而不是假装上传成功）
        let ext = base
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "prm" || NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
            continue;
        }
        for suffix in BUTTON_VARIANT_SUFFIXES {
            let Some(variant) = variant_name(base, suffix) else {
                // 没有 `.` → 原版也派生不出名字（`docs/97` §1.2 扫不到分隔符）
                continue;
            };
            match load_one(assets, renderer, &variant) {
                Ok(Some((w, h, _prio, id))) => {
                    // 变体贴图可能已经被 `collect_textures` 收过（装备成常态），
                    // 但更常见的是不在里面 —— `insert` 对同名是幂等的（更新尺寸）。
                    table.insert(&variant, w, h);
                    ids.push(Some(id));
                    if let Some(o) = decode_origin_for_rat(assets, &variant) {
                        origins.insert(variant.to_ascii_lowercase(), o);
                    }
                    variant_ids.insert((base.to_ascii_lowercase(), suffix), (id, w, h));
                    textures.push(TextureInfo {
                        name: variant,
                        size: (w, h),
                        uploaded: true,
                        problem: None,
                    });
                }
                Ok(None) => {
                    // 变体是 `.prm` / `.tan`：不是贴图，正常
                    table.insert(&variant, 0, 0);
                    ids.push(None);
                    textures.push(TextureInfo {
                        name: variant,
                        size: (0, 0),
                        uploaded: false,
                        problem: None,
                    });
                }
                // 容器里没有这张变体：**静默跳过**。
                //
                // 不往 `textures` 里塞一条「失败」，因为这不是失败 ——
                // 实测 `ptbtn00l.t32` / `ptbtn00b.t32` 本来就不存在（标题菜单
                // 既不加锁也不禁用）。把它记成错误会让每次开标题都刷 2 行红字。
                Err(_) => {}
            }
        }
    }
}

/// 加载一张 `.rat` 场景并把它的全部贴图上传。
///
/// 走 [`Assets`] 而不是直接开容器：`assets_source` 的模块文档解释了原因
/// （将来 mod 覆盖层必须插在这一层；硬编码 `HubArchive::open` 会把那扇门关死）。
pub(super) fn load_scene(name: &str, renderer: &mut Renderer) -> Result<LoadedScene, SceneError> {
    let assets = Assets::open_default().map_err(SceneError::Assets)?;
    load_scene_with_assets(name, &assets, renderer)
}

pub(super) fn load_scene_with_assets(
    name: &str,
    assets: &Assets,
    renderer: &mut Renderer,
) -> Result<LoadedScene, SceneError> {

    let raw = assets
        .read_path(name)
        .map_err(|e| SceneError::Assets(format!("读不到 {name}：{e}")))?;
    let rat = fmt_rat::Rat::parse(&raw).map_err(SceneError::Rat)?;
    if rat.num_objects() == 0 {
        return Err(SceneError::Empty);
    }

    let names = collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    let mut textures = Vec::with_capacity(names.len());
    let mut priorities = BTreeMap::new();
    let mut origins = BTreeMap::new();
    let mut additive_textures = BTreeSet::new();
    // `.prm` 不是贴图：几何/混合位进 `PrmTable`，优先级进 `priorities`（见 [`collect_prms`]）
    let (prm, prm_priorities) = collect_prms(&assets, &names);

    for tex_name in &names {
        if is_additive_texture(&assets, tex_name) {
            additive_textures.insert(tex_name.to_ascii_lowercase());
        }
        match load_one(&assets, renderer, tex_name) {
            Ok(Some((w, h, prio, id))) => {
                table.insert(tex_name, w, h);
                ids.push(Some(id));
                priorities.insert(tex_name.to_ascii_lowercase(), prio);
                if let Some(o) = decode_origin_for_rat(&assets, tex_name) {
                    origins.insert(tex_name.to_ascii_lowercase(), o);
                }
                textures.push(TextureInfo {
                    name: tex_name.clone(),
                    size: (w, h),
                    uploaded: true,
                    problem: None,
                });
            }
            // 本来就不是贴图：占位成 0 面积，让 plan_frame 标成不可见
            Ok(None) => {
                table.insert(tex_name, 0, 0);
                ids.push(None);
                textures.push(TextureInfo {
                    name: tex_name.clone(),
                    size: (0, 0),
                    uploaded: false,
                    problem: None,
                });
            }
            // 名字查不到 / 贴图坏了：同样占位，但把原因记下来打印
            Err(why) => {
                table.insert(tex_name, 0, 0);
                ids.push(None);
                textures.push(TextureInfo {
                    name: tex_name.clone(),
                    size: (0, 0),
                    uploaded: false,
                    problem: Some(why),
                });
            }
        }
    }

    // 按钮四态变体：必须在常态贴图之后（`table` 已经建好，诊断输出也接在后面）
    let mut variant_ids = BTreeMap::new();
    load_button_variants(
        &assets,
        renderer,
        &names,
        &mut table,
        &mut ids,
        &mut textures,
        &mut variant_ids,
        &mut origins,
    );

    let mut tan_anims = BTreeMap::new();
    for base in &names {
        // docs/163：同一张 `.tan` 可能同时作为 base（`collect_textures` 的条目）与另一
        // 个 base 的变体（如 `pabtn03.tan` → `pabtn03l.tan`）被走到两次；第二次若再
        // `load_tan_anim` 会用同一批 key 再 acquire 一份、随后 `insert` 覆盖旧播放器，
        // 旧那一份引用就永远没人释放。已有条目时直接跳过（已加载的帧句柄只记一次）。
        let base_lower = base.to_ascii_lowercase();
        if !tan_anims.contains_key(&base_lower) {
            if let Some(anim) = load_tan_anim(&assets, renderer, base) {
                tan_anims.insert(base_lower, anim);
            }
        }
        for suffix in BUTTON_VARIANT_SUFFIXES {
            if let Some(vname) = variant_name(base, suffix) {
                let vlower = vname.to_ascii_lowercase();
                if !tan_anims.contains_key(&vlower) {
                    if let Some(anim) = load_tan_anim(&assets, renderer, &vname) {
                        tan_anims.insert(vlower, anim);
                    }
                }
            }
        }
    }

    priorities.extend(prm_priorities);

    Ok(LoadedScene {
        name: name.to_owned(),
        rat,
        table,
        ids,
        textures,
        variant_ids,
        priorities,
        prm,
        origins,
        tan_anims,
        additive_textures,
    })
}

/// 只读、只解码：把一张按钮变体贴图从容器里读出来。
///
/// 给单测用（真实数据路径的证据），也给 `load_one` 复用。
/// `Ok(None)` = 本来就不是贴图；`Err` = 容器里没有 / 解不开。
#[cfg(test)]
pub(super) fn read_variant_texture(
    assets: &Assets,
    base: &str,
    suffix: char,
) -> Result<Option<(String, u32, u32)>, String> {
    let name = variant_name(base, suffix).ok_or_else(|| format!("{base} 没有扩展名"))?;
    match decode_one(assets, &name)? {
        Some((w, h, _prio, _surface)) => Ok(Some((name, w, h))),
        None => Ok(None),
    }
}

/// 纯函数：一张 base 贴图**应当**尝试哪三个变体名（不给 `Renderer`、不碰容器）。
///
/// 抽出来是为了让「派生哪几个名字」可单测 —— 真实加载要 GPU，而这条规则
/// 是 `docs/97` §1.1 的直接实现，它不该只能靠「开窗看一眼」来验证。
#[cfg(test)]
pub(super) fn variant_names_for(base: &str) -> Vec<(char, String)> {
    BUTTON_VARIANT_SUFFIXES
        .iter()
        .filter_map(|&s| variant_name(base, s).map(|n| (s, n)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 三个后缀必须恰好是 `f` / `l` / `b`，顺序与 `docs/97` §1.1 一致。
    #[test]
    fn variant_suffixes_are_f_l_b() {
        assert_eq!(BUTTON_VARIANT_SUFFIXES, ['f', 'l', 'b']);
    }

    /// `variant_names_for` 对真实贴图名给出三个派生名。
    #[test]
    fn variant_names_for_real_button_textures() {
        assert_eq!(
            variant_names_for("ptbtn00.t32"),
            vec![
                ('f', "ptbtn00f.t32".to_owned()),
                ('l', "ptbtn00l.t32".to_owned()),
                ('b', "ptbtn00b.t32".to_owned()),
            ]
        );
        assert_eq!(
            variant_names_for("pobtn01.t32"),
            vec![
                ('f', "pobtn01f.t32".to_owned()),
                ('l', "pobtn01l.t32".to_owned()),
                ('b', "pobtn01b.t32".to_owned()),
            ]
        );
        // 没有扩展名 → 派生不出来，返回空列表（不许编一个名字去查容器）
        assert!(variant_names_for("ptbtn00").is_empty());
    }

    /// 有没有真实资源（没有就跳过整组，与 `title/tests.rs` 的 `assets_available` 同一判据）。
    fn assets() -> Option<Assets> {
        if !fmt_hub::data_dir().is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// `.prm` **不是贴图**：`decode_one` 必须在读字节之前就返回 `None`。
    ///
    /// # 这条钉住什么
    ///
    /// 接线前 `.prm` 被解成「1×1 纯色 Surface + 640×480 尺寸」，颜色取自
    /// `.rat` **首帧** —— 那张贴图一旦上传，颜色就永远是常量，黑场不会随关键帧
    /// 渐变。这条断言要求 `.prm` 连「可解码的贴图」都不算（**在 `read_path`
    /// 之前就分流**，所以随便一个不存在的 `.prm` 名字也必须 `Ok(None)` 而不是 `Err`）。
    #[test]
    fn prm_is_never_decoded_as_a_texture() {
        let Some(assets) = assets() else { return };
        for name in ["pteff01.prm", "PTEFF01.PRM", "does_not_exist.prm"] {
            let got = decode_one(&assets, name).expect("`.prm` 不该进任何贴图解码路径");
            assert!(
                got.is_none(),
                "{name} 必须被当成「不是贴图」，而不是 1×1 常量色"
            );
        }
        // 反证：真实贴图仍然照常解出来（这条防止「把整条贴图路径也砍了」）
        let (w, h, _prio, surf) = decode_one(&assets, "ptbase.tbm")
            .expect("ptbase.tbm 必须能读")
            .expect("ptbase.tbm 是贴图");
        assert_eq!((w, h), (640, 480));
        assert_eq!((surf.width, surf.height), (640, 480));
    }

    /// `collect_prms` 用真实 `.prm` 建表：几何 640×480、混合位、**文件头 `+0x08` 的优先级**。
    ///
    /// 三个样本的 `state`/`+0x08` 各不相同（`fmt-prm` 的 `real_data.rs` 已逐字段钉过），
    /// 这里钉的是**接线层怎么用它们**：
    ///
    /// | 文件 | `+0x08`（= 绘制优先级） | `state & 2` |
    /// |---|---|---|
    /// | `pqeff00.prm`（MENU 遮罩） | `0xE000` = 57344 | 否 |
    /// | `pteff01.prm`（TITLE 加法白光） | `0x8200` = 33280 | **是** |
    /// | `poeff09.prm`（CONFIG 黑底板） | `0xA000` = 40960 | 否 |
    #[test]
    fn collect_prms_builds_the_table_and_the_priority_map() {
        let Some(assets) = assets() else { return };
        let names: Vec<String> = ["pqeff00.prm", "pteff01.prm", "poeff09.prm", "ptbase.tbm"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let (table, priorities) = collect_prms(&assets, &names);

        assert_eq!(table.len(), 3, "非 `.prm` 名字不该进表：{:?}", table.names().collect::<Vec<_>>());
        assert_eq!(priorities.len(), 3, "每个画得出来的 `.prm` 都要有优先级");
        for (name, prio) in [
            ("pqeff00.prm", 0xE000u32),
            ("pteff01.prm", 0x8200),
            ("poeff09.prm", 0xA000),
        ] {
            let q = table.get(name).unwrap_or_else(|| panic!("{name} 必须在表里"));
            assert_eq!(
                (q.local.x, q.local.y, q.local.w, q.local.h),
                (0, 0, 640, 480),
                "{name} 的几何来自文件里的顶点"
            );
            assert_eq!(
                priorities.get(&name.to_ascii_lowercase()).copied(),
                Some(prio),
                "{name} 的绘制优先级 = 文件头 +0x08（CPRMObj::Open 把它写进 CGObj+0x0C）"
            );
        }
        // 混合位只跟着 `state & 2` 走，与优先级无关（正交的两个字段）
        assert!(table.get("pteff01.prm").expect("在表里").additive);
        assert!(!table.get("pqeff00.prm").expect("在表里").additive);
        assert!(!table.get("poeff09.prm").expect("在表里").additive);
    }

    /// 容器里没有 / 不是三角带的 `.prm` 只是「不进表」，不是错误、更不猜几何。
    #[test]
    fn collect_prms_skips_undrawable_names_without_guessing() {
        let Some(assets) = assets() else { return };
        let names: Vec<String> = ["missing.prm", "not_a_prm.t32", "ptbase.tbm"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let (table, priorities) = collect_prms(&assets, &names);
        assert!(table.is_empty(), "这三条都不该进表");
        assert!(priorities.is_empty(), "没进表就没有优先级");
    }

    /// docs/160：`collect_texture_ids` 不能把 `variant_ids` 里与 `ids` 重复的同一个
    /// 句柄再列一遍 —— 引用计数下那等于多 `free_texture` 一次，会把其它场景仍在用的
    /// 共享 GPU 贴图一起删掉（换场时旧场景的 `stale_textures` 就踩这个）。
    ///
    /// 反过来，`ids` 自己的条目必须原样保留：本场景对同一个 key 调了两次
    /// `upload_cached`（两次 acquire）时，就该交出两次、释放两份引用。
    #[test]
    fn collect_texture_ids_lists_each_handle_once_per_acquire() {
        let rat = crate::modes::minimal::synthetic_rat(&["ptbtn00.t32"], 10, 0, 0);
        let mut variant_ids = BTreeMap::new();
        variant_ids.insert(("ptbtn00.t32".to_owned(), 'f'), (TextureId(6), 10u32, 10u32));
        variant_ids.insert(("ptbtn00.t32".to_owned(), 'l'), (TextureId(7), 10u32, 10u32));
        let scene = LoadedScene {
            name: "synthetic.rat".to_owned(),
            rat,
            table: TextureTable::new(),
            // 5 出现两次 = 本场景为同一 key 调了两次 `upload_cached`（两份引用）；
            // 6 = `load_button_variants` 推进 `ids` 的那一份（`variant_ids` 也记着它）；
            // None 不是句柄；7 只在 `variant_ids` 里（测试夹具的兜底形态）。
            ids: vec![
                Some(TextureId(5)),
                Some(TextureId(6)),
                None,
                Some(TextureId(5)),
            ],
            textures: Vec::new(),
            variant_ids,
            priorities: BTreeMap::new(),
            prm: PrmTable::new(),
            origins: BTreeMap::new(),
            tan_anims: BTreeMap::new(),
            additive_textures: BTreeSet::new(),
        };
        let mut out = Vec::new();
        scene.collect_texture_ids(&mut out);
        assert_eq!(
            out,
            vec![TextureId(5), TextureId(6), TextureId(5), TextureId(7)],
            "ids 原样保留；variant 6 已在 ids 里不得重复；只在 variant_ids 里的 7 补一次"
        );
        // 追加到已有 Vec 也不能把前面已有的句柄当成本场景的。
        let mut with_prefix = vec![TextureId(6)];
        scene.collect_texture_ids(&mut with_prefix);
        assert_eq!(
            with_prefix,
            vec![
                TextureId(6),
                TextureId(5),
                TextureId(6),
                TextureId(5),
                TextureId(7)
            ],
            "去重只看本场景刚追加的那段（start..），不能吞掉调用方已有的句柄"
        );
    }
}

/// 真实资源的贴图护栏（无 GPU）：标题底图与五枚按钮的**常态**贴图必须能从容器
/// 解码出来、尺寸正确、像素非空。
///
/// 为什么要有它：`load_scene_with_assets` 对解不开的贴图是「记一条诊断、ids 里塞
/// `None`、继续加载」—— 于是贴图坏了会让 `push_scene_sprites` 静默 `continue`
/// （按钮消失但命中表还在 → 「能点但没按钮」）。这条测试把「解码这一步对真实
/// `ptscr00.rat` 的六张图都必须成功且像素非空」钉死。
#[cfg(test)]
mod real_title_texture_tests {
    use super::*;

    fn real_assets() -> Option<Assets> {
        if !fmt_hub::data_dir().is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    #[test]
    fn real_title_button_textures_decode_to_nonempty_pixels() {
        let Some(assets) = real_assets() else { return };
        for (name, w, h) in [
            ("ptbase.tbm", 640u32, 480u32),
            ("ptbtn00.t32", 182, 30),
            ("ptbtn01.t32", 182, 30),
            ("ptbtn02.t32", 182, 30),
            ("ptbtn03.t32", 182, 30),
            ("ptbtn04.t32", 182, 30),
        ] {
            let (dw, dh, prio, surf) = decode_one(&assets, name)
                .unwrap_or_else(|e| panic!("{name} 解码失败：{e}"))
                .unwrap_or_else(|| panic!("{name} 应当是贴图（不是 .prm/.tan）"));
            assert_eq!((dw, dh), (w, h), "{name} 尺寸");
            assert_eq!((surf.width, surf.height), (w, h), "{name} Surface 尺寸");
            assert_eq!(surf.pixels.len(), (w * h * 4) as usize, "{name} 像素字节数");
            let nonzero = surf.pixels.chunks_exact(4).filter(|p| p[3] != 0).count();
            assert!(
                nonzero > (w * h / 2) as usize,
                "{name}: alpha 非零像素只有 {nonzero}/{}（贴图没解出来？）",
                w * h
            );
            // 按钮 priority 0x8110、底图 0x8000（原版头里的值）；`prio` 只打印不硬断言。
            let _ = prio;
        }
    }

    /// docs/146：菜单 `.rat` 换屏（`load_scene_with_assets` → `decode_one`）用的
    /// 静态贴图走已解码缓存 —— 同一张 `ptbase.tbm` 第二次不再 read+decode，
    /// 返回缓存里同一个 `Arc<Surface>`；另一张贴图各自正确、不串。
    ///
    /// 用独立的 `DecodedTextureCache`（`decode_one_in`，与生产 `decode_one` 同一段
    /// 代码，只是不碰进程级单例）避免并行测试互相淘汰造成假阴性。
    #[test]
    fn title_decode_one_reuses_cached_surface_across_scene_loads() {
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = decode_one_in(&mut cache, &assets, "ptbase.tbm")
            .expect("ptbase.tbm 可解码")
            .expect("ptbase.tbm 是静态贴图");
        assert_eq!((a.0, a.1), (640, 480));
        assert_eq!(a.3.pixels.len(), 640 * 480 * 4);
        let b = decode_one_in(&mut cache, &assets, "ptbase.tbm")
            .expect("第二次解码")
            .expect("静态贴图");
        assert!(
            std::sync::Arc::ptr_eq(&a.3, &b.3),
            "第二次取 ptbase.tbm 必须命中缓存（同一 Arc）"
        );
        let s = cache.stats();
        assert_eq!((s.misses, s.hits, s.entries), (1, 1, 1));
        // 另一个 `.t32` 贴图（按钮常态）各自正确、不是同一张。
        let c = decode_one_in(&mut cache, &assets, "ptbtn00.t32")
            .expect("ptbtn00.t32 可解码")
            .expect("静态贴图");
        assert_eq!((c.0, c.1), (182, 30));
        assert!(!std::sync::Arc::ptr_eq(&a.3, &c.3));
        assert_eq!(cache.len(), 2);
        // 原点（头 +0x0C/+0x10）在缓存项里，与 `decode_origin_for_rat` 单读字节一致。
        let img = cache.peek("ptbtn00.t32").expect("在缓存里");
        assert_eq!(Some(img.origin), decode_origin_for_rat(&assets, "ptbtn00.t32"));
        // `.prm` / `.tan` 仍不是静态贴图：不进缓存。
        assert!(decode_one_in(&mut cache, &assets, "pteff01.prm").unwrap().is_none());
        let before = cache.len();
        let before_misses = cache.stats().misses;
        let _ = decode_one_in(&mut cache, &assets, "pxbtn01.tan");
        assert_eq!(cache.len(), before, ".tan 不得进静态贴图缓存");
        assert_eq!(cache.stats().misses, before_misses, ".tan 不走静态贴图缓存");
    }

    /// docs/169：**ALBUM 底栏 `pxscr00.rat` / `cxscr00.rat` 的单帧 `.tan` 按钮**
    /// （buttonID 196，TAN 头 priority 0xA130，49×33 @ (253,426)）走 `decode_one`
    /// 必须真解出帧 0 的像素：帧从 `fmt_tan::Tan::parse_any` 的帧偏移表切出来
    /// （不再写死 `&bytes[0x40..]`），像素与独立 `Surface::decode(frames[0])` 一致。
    ///
    /// `%sf` / `%sl` 变体（`pxbtn01f.tan` / `pxbtn01l.tan`）同样各是**一帧** `.tan`，
    /// `load_button_variants` 经 `decode_one` 把它们当静态贴图收进 `variant_ids`；
    /// `%sb` 变体（`pxbtn01b.tan`）是 7 帧动画：`decode_one` 返回 `Ok(None)`，
    /// 由 `load_tan_anim` / `TanAnim` 播帧（此处只钉住「不是静态贴图」）。
    #[test]
    fn real_single_frame_tan_button_frames_decode_from_the_frame_table() {
        let Some(assets) = real_assets() else { return };
        // (名字, 内嵌帧 magic, TAN 头 +0x14 priority, 已知像素 (24,16), 不透明像素数)
        for (name, magic, want_prio, mid, opaque) in [
            ("pxbtn01.tan", b"T32 ", 0xA130u32, [150u8, 249, 255, 255], 1519usize),
            ("pxbtn01f.tan", b"T32 ", 0xA132, [255, 177, 255, 255], 1519),
            ("pxbtn01l.tan", b"T32 ", 0xA131, [255, 255, 175, 255], 1519),
            ("cxbtn01.tan", b"4444", 0xA130, [170, 255, 255, 255], 1531),
            ("cxbtn01f.tan", b"4444", 0xA132, [255, 204, 255, 255], 1531),
            ("cxbtn01l.tan", b"4444", 0xA131, [255, 255, 204, 255], 1531),
        ] {
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 必须可读：{e}"));
            let tan = fmt_tan::Tan::parse_any(&bytes)
                .unwrap_or_else(|e| panic!("{name}: 单帧 .tan 必须能被 parse_any 解析：{e}"));
            assert!(tan.is_single_frame(), "{name}: frameCount == 1");
            assert_eq!(tan.priority, want_prio, "{name}: 优先级来自 TAN 头 +0x14");
            assert_eq!(tan.pos, (253, 426), "{name}: TAN 头 +0x18/+0x1C");
            assert_eq!(tan.size, (49, 33), "{name}: TAN 头 +0x20/+0x24");
            assert_eq!(tan.steps, vec![(0usize, 1000u32)], "{name}: 单帧也有时间轴");
            assert_eq!(&tan.frames[0][..4], magic, "{name}: 帧 magic");
            assert!(
                matches!(fmt_tan::Tan::parse(&bytes), Err(fmt_tan::TanError::NotAnAnimation { frames: 1 })),
                "{name}: 动画解析器 Tan::parse 仍拒绝单帧（旧调用方语义不变）"
            );

            let (w, h, prio, surface) = decode_one(&assets, name)
                .unwrap_or_else(|e| panic!("{name}: decode_one 失败：{e}"))
                .unwrap_or_else(|| panic!("{name}: 单帧 .tan 应解成静态贴图"));
            assert_eq!((w, h, prio), (49, 33, want_prio), "{name}: decode_one 尺寸/优先级");
            let direct = fmt_image::Surface::decode(tan.frames[0]).expect("帧 0 是可解码贴图");
            assert_eq!(surface.width, 49);
            assert_eq!(surface.height, 33);
            assert_eq!(surface.pixels, direct.pixels, "{name}: 像素必须等于帧 0 的解码结果");
            assert_eq!(surface.pixel(0, 0), Some([0, 0, 0, 0]), "{name}: 左上角透明");
            assert_eq!(surface.pixel(24, 16), Some(mid), "{name}: 中心像素（离线 dump 对照）");
            let opaque_seen = surface.pixels.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert_eq!(opaque_seen, opaque, "{name}: 完全不透明像素数（离线 dump 对照）");
        }

        // `%sb`（Blocked）：7 帧 .tan 不是静态贴图，不归 decode_one / load_button_variants。
        for name in ["pxbtn01b.tan", "cxbtn01b.tan"] {
            let bytes = assets.read_path(name).expect("可读");
            let tan = fmt_tan::Tan::parse_any(&bytes).expect("parse_any 接受多帧");
            assert_eq!(tan.frames.len(), 7, "{name}: 7 帧呼吸模糊");
            assert_eq!(tan.priority, 0xA131, "{name}: TAN 头 priority");
            assert_eq!(tan.steps.first(), Some(&(0usize, 200u32)));
            assert_eq!(tan.cycle_ms(), 200 + 5 * 80 + 280 + 5 * 80, "{name}: 12 项时间轴");
            assert!(
                fmt_tan::Tan::parse(&bytes).is_ok(),
                "多帧 .tan 仍归 Tan::parse（动画解析器）"
            );
            assert!(
                decode_one(&assets, name).expect("decode_one 不报错").is_none(),
                "{name}: 多帧 .tan 不是静态贴图，decode_one 必须返回 Ok(None)（由 load_tan_anim 播）"
            );
        }
    }
}
