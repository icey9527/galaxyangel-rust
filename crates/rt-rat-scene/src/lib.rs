//! `.rat` 场景合成层：把「描述表 + 贴图尺寸 + 时刻」算成「这一帧画哪几个四边形」。
//!
//! # 为什么需要这一层
//!
//! 工作区里已经有两块能力，但它们之间**接不上**：
//!
//! ```text
//! fmt-rat  知道「哪个贴图、什么位置、什么透明度」   —— 但不懂矩形、不懂 alpha
//! fmt-image 知道「像素」                            —— 但不懂场景里谁在谁上面
//!                       ▲
//!                       │  缺的就是这里
//! rt-rat-scene 知道「这一帧按什么顺序、在哪儿、多不透明地画哪几个四边形」
//! ```
//!
//! 这层**故意不放在** `fmt-rat` 里：格式 crate 一旦知道「四边形」「目标矩形」，
//! 它就不再是纯格式描述了，以后想拿它做数据校验/工具时会很难摆脱渲染概念。
//! 也**故意不放在** `rt-gfx` 里：那里只认 `TextureId` 和归一化 UV，
//! 不该知道 `.rat`、`lMaster`、关键帧这些游戏资源概念。
//!
//! 所以本 crate 的定位是**纯函数式的中介**：
//!
//! ```text
//! &fmt_rat::Rat + t + TextureTable ──plan_frame()──▶ ScenePlan { textures, quads }
//!                                                        │
//!                                      调用方逐 quad 转成 rt_gfx::SpriteDraw
//! ```
//!
//! # 它明确**不**做的事
//!
//! * 不打开文件、不碰容器、不解压（那是 `fmt-hub`）；
//! * 不解码像素、不取宽高（宽高由调用方查 `fmt-image` 后以 `(u32, u32)` 传进来）；
//! * 不持有每个对象自己的 priority —— 那由调用方从资源头读出来、登记进
//!   [`TextureTable`] / [`PrmTable`]，本层只按**已登记的 priority** 稳定排序
//!   （见下「绘制顺序」；`docs/152`）；
//! * 不持有 GPU 资源，也不 import `rt-gfx`（本 crate 零外部依赖，只有 `fmt-rat`）。
//!
//! # 已知未实现 / 未验证（照 `fmt-rat` 的约定如实标注，不编）
//!
//! | 项 | 状态 | 说明 |
//! |---|---|---|
//! | 绘制顺序 | **[A]** `plan_frame*`（带表）按资源头 priority 稳定升序，见 [`plan_frame_dual_with_prm`] / `docs/152` | 原版 `CGRatObj::Render` = 子 CGMan 中序 `(obj+0x0C priority, obj+0x2C, 指针)`；`.t32/.tbm` 的 priority 来自贴图头 `+0x08`（`CGTexObj::Load` 写 `obj+0x0C`）、`.prm` 来自文件头 `+0x08`（`CPRMObj::Open` 写 `obj+0x0C`）。tie：原版 `+0x2C` 恒 0 → 堆指针序，不可复现 → 本层用 `source_object` 稳定升序代替。**没登记 priority 的对象按 0**（旧 [`TextureTable::insert`] 路径 = 对象数组序）。[`plan_quads_dual_with_prm`]（闭包形态）不排序 |
//! | `lMaster` 的像素来源 | **[A]** 已处理 | 复制源复用另一个对象的贴图名，见 [`collect_textures`] |
//! | `lParent` 的继承 | **[C]** **不继承变换** | 每个对象的关键帧独立，见 [`plan_frame`] |
//! | 旋转 `yaw/pitch/roll` | **[A] 已知未实现** | 44821/44833 为 0，语义未验证；本层**忽略旋转**，四边形轴对齐 |
//! | 关键帧之间的插值 | **[A]** 已用 `fmt_rat::Rat::sample` | 插值规则的理由写在 `fmt-rat/src/sample.rs` |
//! | 场景结束时刻 | **[A]** 用 [`fmt_rat::Rat::end_tick`] | `fade_out == 0` 时兜底 `frame - 1` |
//! | `center_x/y` 的用途 | **[A]** 本层**不用**它 | 它是**旋转中心**（纹理局部坐标）；忽略旋转后它不参与几何。**绝不**把它当 `w/2` 用 |
//! | 颜色（RGB） | **[A]** 本层不传 | `diffuse` 的 RGB 实测 38393 对相邻帧里**从未变化**，且 `rt-gfx::Vertex` 没有颜色属性；`SceneQuad` 只带 alpha，见 [`SceneQuad::tint`] |
//! | `.prm`（无贴图实色图元） | **[A]** 已处理 | `state & 0x2` 决定加法混合、顶点包围盒决定矩形；**几何与混合位来自 `fmt-prm`**，本层不猜。见 [`PrmTable`] / [`SceneQuad::solid`] |
//!
//! # 坐标约定
//!
//! 所有数值都是**游戏坐标 640×480**，`Rect` 用**左上角 + 宽高**（不是右下角）。
//! 这与 `rt-gfx::SpriteDraw` 的 `x/y/size` 语义逐字段对齐，转换是纯搬运：
//!
//! ```text
//! SpriteDraw { texture: ids[q.texture], x: q.dest.x as f32, y: q.dest.y as f32,
//!              size: Some((q.dest.w as f32, q.dest.h as f32)),
//!              uv: [0.0, 0.0, 1.0, 1.0] }
//! ```
//!
//! 唯一的例外是 [`SceneQuad::solid`] 为 `Some` 的**实色四边形**（`.prm`）：
//! 那时没有可采样的贴图，渲染层应当用 [`SceneQuad::argb`] 直接填充 `dest`，
//! 并按 [`SolidFill::additive`] 选加法混合。语义与理由见 [`plan_frame_with_prm`]。
//!
//! # 快速上手
//!
//! ```no_run
//! # use std::collections::BTreeMap;
//! # fn load(_: &str) -> Vec<u8> { Vec::new() }
//! use rt_rat_scene::{collect_textures, plan_frame, TextureTable};
//!
//! let rat = fmt_rat::Rat::parse(&load("ptscr00.rat")).expect("合法 RAT");
//!
//! // 1. 调用方先把贴图宽高查好（fmt-hub 取载荷 → fmt-image::Header::parse）
//! let mut table = TextureTable::new();
//! for name in collect_textures(&rat) {
//!     let hdr = fmt_image::Header::parse(&load(&name)).expect("合法贴图");
//!     table.insert(&name, hdr.width, hdr.height);
//! }
//!
//! // 2. 任意时刻算一帧
//! let plan = plan_frame(&rat, 65, &table);
//! println!("{} 张贴图，{} 个四边形", plan.textures.len(), plan.quads.len());
//! ```
//!
//! # 边界
//!
//! * 任何输入都不 panic、不会越界（所有 `usize` 换算都走 `checked_*`）；
//! * 贴图缺失 / 尺寸拿到 `(0, 0)` 时**保留一个面积为 0 的 quad** 且 `visible == false`，
//!   而不是静默丢掉 —— 少画一个对象是最难查的一类 bug；
//! * 只读：本 crate 没有任何写出/编码/缓存副作用。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod buttons;
mod plan;
mod table;
mod text;

#[cfg(test)]
mod plan_tests;
#[cfg(test)]
mod tests;

pub use buttons::{
    button_variant_name, click_sound_index, exclusive_winner_index, hit_test_rects,
    priority_visual, route_click_exclusive, select_button_visual, variant_name, ButtonCommit,
    ButtonVisual, ClickTarget, FocusChange, HitKind, RatButtonEntry, RatButtonManager,
    VisualAvailability, NOTIFY_CLICK_SOUND_1, NOTIFY_CLICK_SOUND_2, NOTIFY_HOVER_SOUND,
    NOTIFY_MASK,
};
pub use plan::{
    plan_frame, plan_frame_dual, plan_frame_dual_with_prm, plan_frame_with_prm, plan_quads,
    plan_quads_dual, plan_quads_dual_with_prm, plan_quads_with_prm, scaled_side, PrmQuad, PrmTable,
};
pub use table::TextureTable;
pub use text::{collect_textures, pixel_source};

/// 游戏画面的逻辑分辨率（宽）。`Rect` 不做边界裁剪，越界由渲染层处理。
pub const SCREEN_WIDTH: u32 = 640;

/// 游戏画面的逻辑分辨率（高）。
pub const SCREEN_HEIGHT: u32 = 480;

/// 缩放百分比的基准值（`stretchX/stretchY` 是百分比，100 = 原尺寸）。
pub const PERCENT: i32 = 100;

/// 屏幕上的一个轴对齐矩形，单位是**游戏坐标（640×480）**。
///
/// 用「左上角 + 宽高」而不是「左上/右下两个点」：`rt-gfx` 的
/// [`SpriteDraw`](https://docs.rs/rt-gfx) 用的就是 `(x, y, w, h)`，
/// 这样转换是纯搬运，不需要在中间层做一次加减（少一次算错的余地）。
///
/// 宽高用 `u32` 而位置用 `i32`：
/// * 位置**可以为负**（真实数据里对象被推到屏幕外是正常的，
///   例如 `pteff03.t32` 在 `pt_x = 17` 时宽 600，右侧早已出屏）；
/// * 宽高不为负，且 `stretch` 算出来可能是 0（`stretchY = 0` 是真实数据），
///   所以宽高是「可以是 0」的无符号量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    /// 左上角 X（游戏坐标，可为负）。
    pub x: i32,
    /// 左上角 Y（游戏坐标，可为负）。
    pub y: i32,
    /// 宽（像素）。`stretch` 为 0 时这里是 0，不是被吞掉的 1。
    pub w: u32,
    /// 高（像素）。
    pub h: u32,
}

impl Rect {
    /// 直接用四个数构造。
    pub const fn new(x: i32, y: i32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    /// 面积为 0 的矩形（贴图尺寸未知时的占位）。
    pub const fn zero() -> Self {
        Self {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }

    /// 面积是否为 0（宽或高为 0 都算）。
    ///
    /// 注意这**不等于**「不可见」：`alpha == 0` 的四边形面积可能是满屏的。
    /// 两者是独立的两件事，[`SceneQuad::visible`] 把两条都收进去了。
    pub const fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    /// 右边界（`x + w`，可能溢出时饱和到 `i32::MAX`）。
    pub const fn right(&self) -> i32 {
        self.x.saturating_add(self.w as i32)
    }

    /// 下边界（`y + h`，饱和）。
    pub const fn bottom(&self) -> i32 {
        self.y.saturating_add(self.h as i32)
    }

    /// 是否和屏幕（`0,0 ..= width×height`）有任何重叠。
    ///
    /// 只用来给调试/统计提供线索（例如「这一帧其实一个对象都不在屏幕上」），
    /// **不参与** [`plan_frame`] 的取舍：出屏的对象仍然留在 `quads` 里，
    /// 因为位置是插值出来的连续量，这一帧出屏下一帧就回来了。
    pub fn intersects_screen(&self, width: u32, height: u32) -> bool {
        !self.is_empty()
            && self.x < width as i32
            && self.y < height as i32
            && self.right() > 0
            && self.bottom() > 0
    }
}

/// 一帧里要画的一个四边形。
///
/// 「四边形」而不是「sprite」，是因为这一层不该知道渲染器怎么实现
/// （现在是两个三角形拼的 sprite，将来可能是别的）；
/// 而「轴对齐」是**当前实现的局限**，不是格式的限制 —— 见模块文档的旋转一项。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneQuad {
    /// 贴图在 [`ScenePlan::textures`] 里的下标（`0..textures.len()`）。
    ///
    /// 不直接存名字：一张 `.rat` 里同一个贴图名会被多个对象引用
    /// （`pkscr01.rat` 的 `pkchap01.tbm` 有真身 + 3 个副本），
    /// 存下标才能让调用方只上传一次、复用同一张纹理。
    pub texture: usize,
    /// 目标矩形（**不是**源矩形：源矩形永远是整张贴图）。
    pub dest: Rect,
    /// 不透明度 `0..=255`，取自关键帧 `diffuse` 的高字节。
    ///
    /// 这是**乘在贴图自身 alpha 之上**的系数（`texture.a * alpha / 255`），
    /// 不是「贴图已经是这个 alpha」。`TBM` 贴图没有 alpha 通道，
    /// 它们的 `alpha` 全靠这个字段表达 —— 所以两者绝不能混为一谈。
    pub alpha: u8,
    /// `diffuse` 的 RGB 部分（`0x00RRGGBB`）。
    ///
    /// **[A]** 实测 38393 对相邻关键帧里 RGB **从未变化**，只有 A 在变，
    /// 所以本层不把它拆进 [`SceneQuad`] 的几何计算。
    /// 但也不丢掉：`rt-gfx` 现在的 `Vertex` 没有颜色属性，**染色无力实现**，
    /// 将来渲染器支持染色时这里就是数据源，不用再回来改本层。
    ///
    /// 恒为 `0x00FFFFFF` 时表示「不染色」，这是绝大多数情况。
    pub tint: u32,
    /// **实色填充**参数：`Some` 表示这个四边形不采样任何贴图，而是用
    /// [`SceneQuad::argb`] 的颜色直接填满 `dest`。
    ///
    /// 目前唯一的来源是 `.prm`（原版 `CPRMObj`：一组顶点 + 每个 tick 由 `.rat`
    /// 关键帧灌进来的顶点色）。**其余所有对象都是 `None`** —— 它们按贴图画。
    ///
    /// 为什么用一个显式字段而不是「`texture` 指到一张 1×1 白图」：
    /// 后者要靠调用方自觉去上传/复用那张白图，而且「这张图是白的」这件事
    /// 一旦在某个界面配错，画面会**静默**变色；显式字段错了则是编译/测试期就露。
    ///
    /// 注意 `texture` 字段在实色四边形上**仍然指向该 `.prm` 的名字槽位**
    /// （[`ScenePlan::textures`] 里那条），这样 `references_to` / 诊断信息不会因为
    /// 「它不是贴图」而断链；渲染层看到 `solid.is_some()` 就该忽略它。
    pub solid: Option<SolidFill>,
    /// 这一帧到底该不该画。
    ///
    /// `alpha == 0` 或面积为 0 时为 `false`。**仍然保留在 `quads` 里**：
    /// 把不可见的对象从列表里删掉，会让「少了一个对象」和「对象被正确淡出」
    /// 在调试时长得一模一样 —— 前者是 bug，后者是正常，必须能分开看。
    pub visible: bool,
    /// 来源对象在 `Rat::objects()` 里的下标。
    ///
    /// 渲染不需要它，但排查时价值极高：能一眼看出「第 3 个对象没画出来」
    /// 对应的是哪个贴图名（`rat.objects()[source_object].name`）。
    pub source_object: usize,
}

impl SceneQuad {
    /// 这个四边形屏幕上覆盖的面积（像素²，`u64` 防溢出）。
    ///
    /// 纯诊断量：用来排序「哪个对象占地最大」，或统计一帧的画面填充率。
    pub const fn area(&self) -> u64 {
        self.dest.w as u64 * self.dest.h as u64
    }

    /// 这个四边形要填充的颜色 `AARRGGBB`。
    ///
    /// 恒等于「`alpha << 24 | tint`」——因为 A 与 RGB 在本结构里**分开存**
    /// （见 [`SceneQuad::tint`] 的说明），这里只是把两半拼回去给渲染层/测试用，
    /// 不新增第二个真相。
    ///
    /// 对贴图四边形它没有「直接填充」的用途（那时要采样贴图），
    /// 但对 `.prm` 实色四边形它**就是**要提交的顶点色。
    pub const fn argb(&self) -> u32 {
        (self.alpha as u32) << 24 | (self.tint & 0x00FF_FFFF)
    }
}

/// 实色填充（无贴图）的参数。
///
/// 颜色本身不在这里：RGB 在 [`SceneQuad::tint`]、A 在 [`SceneQuad::alpha`]，
/// 用 [`SceneQuad::argb`] 拼回来 —— 「同一个量只存一处」是本 crate 的既有约定
/// （见 [`SceneQuad::tint`] 的文档）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SolidFill {
    /// 是否加法混合（`DESTBLEND = D3DBLEND_ONE`），来自 `.prm` 头 `state & 0x2`。
    ///
    /// 非加法时是标准的 `INVSRCALPHA`（`flags & 2 == 0`）。
    pub additive: bool,
}

/// 一个 `.rat` 场景在某一时刻的完整绘制计划。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScenePlan {
    /// 本帧**需要加载**的贴图名（去重后，顺序稳定）。
    ///
    /// 顺序由 [`collect_textures`] 决定：按对象数组顺序首次出现的次序。
    /// 之所以要求稳定：调用方通常拿它当「上传顺序」，
    /// 顺序抖动会导致每帧重建纹理，帧率会莫名其妙地掉。
    ///
    /// ⚠ 这里列的是**这一帧实际会引用的贴图**，可能比 [`collect_textures`]
    /// 的返回值少（`alpha == 0` 的对象不贡献贴图，见 [`plan_frame`]）。
    /// 想一次性预加载整张 `.rat` 用 [`collect_textures`]，不要用这个。
    pub textures: Vec<String>,
    /// 本帧要画的四边形，**已按绘制顺序排好**（第一个最先画，后者盖前者）。
    ///
    /// 顺序 = 原版 `CGRatObj::Render` 的子 CGMan 中序：对象自己的资源头
    /// `priority`（`.t32/.tbm` → `Header::priority`，`.prm` → `PrmFile::aux`）
    /// `u32` 升序；同 priority 用 `source_object` 升序代替原版不可复现的
    /// `(+0x2C, 指针)` 兜底（`docs/152`）。未登记 priority 的对象按 0。
    pub quads: Vec<SceneQuad>,
}

impl ScenePlan {
    /// 只保留 `visible` 的四边形，顺序不变。
    ///
    /// 给「先别管不可见对象」的调用方用（例如真机上不想让 9 个对象里
    /// 5 个 alpha=0 的按钮白白提交顶点）。**调试时不要用这个**。
    pub fn visible_quads(&self) -> impl Iterator<Item = &SceneQuad> + '_ {
        self.quads.iter().filter(|q| q.visible)
    }

    /// 某个贴图名在本帧被引用的次数（诊断用；没有引用时返回 0）。
    pub fn references_to(&self, name: &str) -> usize {
        match self.textures.iter().position(|n| n == name) {
            Some(idx) => self.quads.iter().filter(|q| q.texture == idx).count(),
            None => 0,
        }
    }
}

/// 按钮四态变体贴图（`%sf` / `%sl` / `%sb`）套用常态四边形同一 stretch 后的绘制尺寸。
///
/// 原版 `.rat` 的 quad 尺寸 = `贴图宽高 × stretch/100`（`plan_frame` 对**常态**对象做的事）。
/// 变体是独立贴图，尺寸常与常态不同（实测 `pdbtn01.t32` 112×37、`pdbtn01f.t32` 112×38；
/// `pobtn01.t32` 68×25、`pobtn01f.t32` 78×35），必须按同一个 stretch 重算：
///
/// ```text
/// percent_x = dest.w / base_w
/// variant.w  = variant_w * percent_x
/// ```
///
/// 用整数反解比例而不是经百分比中转，与 `plan_frame` 的 `贴图宽 × stretch / 100` 逐位一致。
/// 边界：`dest` 任一维为 0（被压扁/淡出到不可见）→ 变体也为 0，不能「至少 1 像素」；
/// `base` 任一维为 0（尺寸未知）→ 退回变体原尺寸。
pub fn scaled_variant_size(
    base: (u32, u32),
    variant: (u32, u32),
    dest: (u32, u32),
) -> (u32, u32) {
    let axis = |base_side: u32, variant_side: u32, dest_side: u32| -> u32 {
        if dest_side == 0 {
            return 0;
        }
        if base_side == 0 {
            return variant_side;
        }
        let v = u64::from(variant_side) * u64::from(dest_side) / u64::from(base_side);
        u32::try_from(v).unwrap_or(u32::MAX)
    };
    (
        axis(base.0, variant.0, dest.0),
        axis(base.1, variant.1, dest.1),
    )
}

/// 变体贴图相对常态 quad 左上角的像素偏移。
///
/// `.t32` 头 `+0x0C/+0x10` 的 `(origin_x, origin_y)` 是这张贴图在 640×480 画面里
/// 「放在哪」的锚点（`docs/132` 实测 `pdbtn01` 与 `pdbtn01f` 都是 `(324,228)`，
/// 但 `pobtn01f` 这种带外扩金框的变体会比常态大一圈）。同一 stretch 下，
/// 变体左上角相对常态 quad 左上角偏移 `(variant_origin - base_origin) * (dest / base)`。
/// 没有任一方的 origin 时偏移为 0。
pub fn variant_origin_offset(
    base_size: (u32, u32),
    dest: (u32, u32),
    base_origin: Option<(i32, i32)>,
    variant_origin: Option<(i32, i32)>,
) -> (f32, f32) {
    let (Some((bx, by)), Some((vx, vy))) = (base_origin, variant_origin) else {
        return (0.0, 0.0);
    };
    let sx = dest.0 as f32 / base_size.0.max(1) as f32;
    let sy = dest.1 as f32 / base_size.1.max(1) as f32;
    ((vx - bx) as f32 * sx, (vy - by) as f32 * sy)
}
