//! 把「RAT + 时刻 + 贴图尺寸 + `.prm` 几何」算成一帧的四边形列表。
//!
//! # 绘制顺序：就是对象数组顺序
//!
//! 这是本模块**最需要克制**的地方。手上关于「层次」的材料全部是**否定式**的：
//!
//! | 线索 | 已知 | 能不能用来排序 |
//! |---|---|---|
//! | 对象数组顺序 | 实测稳定、与 `docs/28` 的示意图一致；原版 `CGObj::Render` 没有任何 depth test 代码 | **用**（作为默认） |
//! | `priority`（头部 `+0x10`） | 形状可疑（`0x7201`/`0x8202`/`0xDA01`），语义未确认 | **不能**，`docs/22` 已记过「priority 不能用于排序」 |
//! | `lMaster` | 是 `CGMan::CopyGObj` 的复制源 | **不能**，它不是层级 |
//! | `lParent` | 是分组，不复制像素、不共享关键帧 | **不能**，子对象并不因此「盖住父对象」 |
//! | `state`（对象 `+0x28`） | 是标志字，各 bit 语义未验证 | **不能** |
//! | `buttonID` | 按钮编号 | **不能**，编号不是层号（`ptscr00` 是 1..5，`pqscr00` 是 91..95） |
//!
//! 所以这里**按数组顺序输出、不排序**。一个反直觉的后果要讲清楚：
//! `ptscr00.rat` 的装饰条 `pteff03.t32`（obj1）在数组里排在底图 `ptbase.tbm`（obj0）
//! **之后**，所以它盖在底图上 —— 这正是「装饰条盖在背景之上」想要的效果。
//!
//! ## `.prm` 对象**确实会产出四边形**（旧注释在这里是错的，已改）
//!
//! 本模块以前写着「`.prm` 不是贴图，在真实渲染里它们本来就不会产出四边形，所以不冲突」。
//! **那是错的**：`.prm` 是原版 `CPRMObj`，一个**无贴图的实色 D3D 图元**
//! （`CPRMObj::Render` 直接 `jmp CGObj::Render`，`Iks2DGrp.dll 0x62091720`）。
//! 它的可见性只有两个闸门 —— `flags & 1`（隐藏）与 `flags & 0x1000`（未打开），
//! **没有任何「按 effect 阶段」的闸门**，也没有 depth test：
//! 顺序**完全**由对象提交顺序决定（纯 Painter）。证据与逐条机器码见
//! `_tmp/rev-prm-overlay/SPEC-prm.md` §4/§5。
//!
//! 所以 `pqscr00.rat`（MENU）里 obj0 的 `pqeff00.prm` 是**最先画**的全屏黑遮罩，
//! 后面展开的面板与按钮盖在它上面；而 `ptscr00.rat`（TITLE）里 obj2 的
//! `pteff01.prm` 排在底图与装饰条**之后**、按钮**之前**，于是它盖住底图但不会盖住按钮。
//! 这不是「特效对象总在顶层」——它就在自己的下标位置上。把它从列表里丢掉
//! （旧行为）会让 MENU 的压暗背景、CONFIG 的黑底板、TITLE 的浮现**整块消失**。
//!
//! **[A] 置信度说明**：`.prm` 这一条现在是「有机器码 + 真实数据双重支持」；
//! 而「对象数组顺序 = 绘制顺序」本身在上一层仍是 **[C]**（没有原版渲染循环的
//! 直接反编译证据，只有 `CGObj::Render` 里「没有 depth test」这个反证）。
//! 如果将来实测发现某个对象该盖住别人却盖不住，**先怀疑这里**，
//! 但改动必须带回证据，不要凭「看起来该在上层」去发明规则。
//!
//! # 几何：三件事，全部有据
//!
//! ```text
//! dest.x = key.pt_x                      ← [A] 左上角（docs/28 §5.2 几何证明）
//! dest.y = key.pt_y                      ← [A]
//! dest.w = tex_w * key.stretch_x / 100   ← [A] 百分比，100 = 原尺寸
//! dest.h = tex_h * key.stretch_y / 100   ← [A]
//! alpha  = key.diffuse >> 24             ← [A] 0 = 这一 tick 不可见
//! ```
//!
//! **`center_x/center_y` 完全不参与**。它是**旋转中心**（纹理局部坐标），
//! 而本层忽略旋转（见下）。它也**绝不**是「贴图宽/2」的替代品 ——
//! 全量 6332 个对象里 883 个是刻意偏移的手写值。任何「顺手用 center 算位置」
//! 的写法都会在这 883 个上画错地方，且错得很像「图片没对齐」而不像崩溃。
//!
//! # 已知未实现：旋转
//!
//! `yaw/pitch/roll` 语义未验证（44821/44833 个关键帧的三个角都是 0），
//! 所以这里**只产出轴对齐矩形**，不产出旋转矩阵。
//! 影响面被数据本身限制得很小：只有 `roll ∈ {45, -135, 180}` 的 2284 个关键帧
//! （约 5%）在视觉上会缺一个旋转，其余 95% 不受影响。
//! 接口上不预埋「旋转角度」字段 —— 埋一个永远是 0 的字段只会让人误以为已经实现了。
//!
//! # 缩放是**左上角锚定**的
//!
//! `[C]` 证据不足：`probe_rat.py`（唯一出过正确 PNG 的参考实现）用
//! 「先把图 resize 成新尺寸、再贴到 `pt`」，效果等价于以**左上角**为锚点缩放。
//! 以 `center` 为锚点是同样自然的一种解释，但没有任何实测支持它，
//! 而且两种解释只在 `stretch != 100` 且 `center != (0,0)` 时才有差异。
//! 这里跟随参考实现，并把差异点写在这里，而不是假装它不存在。
//!
//! # `.prm`：无贴图实色四边形
//!
//! 一个指向 `.prm` 的对象产出**一个**四边形，其余字段与贴图四边形同构：
//!
//! ```text
//! dest   = 文件里的顶点包围盒，经与贴图**同一条**对象变换（pt / center / stretch）
//! alpha  = key.diffuse >> 24        ← 每个 tick 由 `.rat` 关键帧插值出来
//! tint   = key.diffuse & 0xFFFFFF   ← RGB 也来自关键帧（虽然实测恒为 0x000000）
//! solid  = Some(SolidFill { additive: prm.state & 0x2 != 0 })
//! ```
//!
//! * **几何来自文件**（`640×480` 逐字写在 `.prm` 里，不取屏幕尺寸），
//!   本层不假设任何尺寸；文件解析在 `fmt-prm`。
//! * **颜色来自 `.rat`**：`CPRMObj::Update` 用 `+0x4C`（每帧算的 diffuse）填每个顶点的
//!   颜色，而 `+0x4C` 是 `CGRatObj` 按关键帧写进去的。所以「黑场 0x00 → 0x7F → 0x00」
//!   这种渐变压根不在 `.prm` 里，也不在 `SetEffect` 里 —— 全在关键帧数据里。
//! * **混合位来自 `.prm`**：`state & 0x2` → `DESTBLEND = ONE`（加法）。`pteff01.prm`
//!   是发行数据里唯一带这一位的样本，漏掉它会把黑底光效画成黑块。
//!
//! ## 为什么要 `PrmTable`（而不是在对象名上判 `.prm` 后缀就够）
//!
//! 后缀只能回答「它不是贴图」；**画多大、混不混合**必须看文件。本层不开文件
//! （它是纯计算层，与 `TextureTable` 同一个道理），所以由调用方把
//! `fmt_prm::parse` 的结果装进 [`PrmTable`] 传进来。
//!
//! 反过来说：**没传 `PrmTable` 时 `.prm` 对象的行为与改动前完全一致**
//! （按「尺寸未知」处理：面积 0、`visible == false`、`solid == None`）。
//! 这条不是妥协，而是为了让「贴图尺寸表已经塞了 `.prm` 的 640×480 兜底」
//! 那些既有调用点**一行都不用改**（`apps/desktop` 就是这么干的）；
//! 想拿到真正的实色图元，传 `PrmTable` 即可。

use std::collections::BTreeMap;

use fmt_prm::PrmFile;
use fmt_rat::Rat;

use crate::{
    collect_textures, pixel_source, Rect, ScenePlan, SceneQuad, SolidFill, TextureTable, PERCENT,
};

/// 按百分比缩放一条边（`base * percent / 100`）。
///
/// # 为什么用「向下取整的整数除法」
///
/// 参考实现 `tools/probe_rat.py` 用的是 `w * stretch // 100`。
/// 那是**唯一一个已经出过正确画面的实现**，所以本层刻意和它对齐：
/// 若改用四舍五入，本层与参考实现会差 1 像素，而这种差异**没有第三方证据
/// 能判定谁对**，只会制造无谓的争论。
///
/// # 为什么 `percent <= 0` 返回 0，而不是 `max(1, ..)`
///
/// `stretchY = 0` 在真实数据里有 1364 个关键帧，是**真实的 0 倍缩放**
/// （按钮被压扁的动画首帧，见 `docs/28` §5.3）。
/// `docs/28` 建议「渲染时按 `max(1, ..)` 处理」是为了防止除零/崩溃，
/// 但那是**渲染层的安全阀**，不是几何真相。本层如实给 0，
/// 由 [`SceneQuad::visible`] 把「面积 0」翻译成「这一帧不画」——
/// 这样「压扁」和「被隐藏」在数据上是两件可分的事。
pub fn scaled_side(base: u32, percent: i32) -> u32 {
    if percent <= 0 || base == 0 {
        return 0;
    }
    let v = i64::from(base) * i64::from(percent) / i64::from(PERCENT);
    // percent 与 base 都是有限正数，乘积不可能超 u32，但仍走 clamp 做到「不可能 panic」
    v.clamp(0, i64::from(u32::MAX)) as u32
}

/// 按百分比缩放一条**可带符号**的坐标（`value * percent / 100`，朝零截断）。
///
/// 与 [`scaled_side`] 同一套取整规则，只是接受负数 —— `.prm` 的顶点可能落在
/// 负坐标上（文件格式不禁止，只是发行数据都从 0 开始）。
fn scaled_coord(value: i32, percent: i32) -> i32 {
    if percent <= 0 {
        return 0;
    }
    let v = i64::from(value) * i64::from(percent) / i64::from(PERCENT);
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// 一个 `.prm` 对象要画的**局部**矩形 + 混合位（由 [`fmt_prm::PrmFile`] 预先算好）。
///
/// 存「局部几何」而不是「最终屏幕矩形」：最终矩形还要叠上对象的
/// `pt_x/pt_y`、`center_x/center_y` 与 `stretch_x/stretch_y`，那些是**每 tick 变**的，
/// 而文件里的顶点是**不变**的。把两者拆开，`PrmTable` 就可以在加载期建一次。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrmQuad {
    /// 顶点包围盒（`.prm` 文件坐标，未叠加对象变换）。
    pub local: Rect,
    /// `state & 0x2`：加法混合（`DESTBLEND = ONE`）。
    ///
    /// 非加法时是 `INVSRCALPHA`。
    pub additive: bool,
}

impl PrmQuad {
    /// 从解析好的 `.prm` 取出本层需要的两件事。
    ///
    /// 返回 `None` 的三种情况（都**不**猜、**不**兜底成 640×480）：
    ///
    /// 1. 图元不是三角带（`prim_type != 5`）—— 本层只会画轴对齐四边形；
    /// 2. 顶点为空（`fmt_prm::parse` 已经拒掉，这里再挡一次）；
    /// 3. 顶点围出的面积是 0（退化几何）。
    pub fn from_prm(prm: &PrmFile) -> Option<Self> {
        if !prm.is_triangle_strip() {
            return None;
        }
        let b = prm.bounds()?;
        Some(Self {
            local: Rect::new(b.left, b.top, b.width() as u32, b.height() as u32),
            additive: prm.is_additive(),
        })
    }
}

/// 「`.prm` 名 → 局部几何 + 混合位」的表，由调用方在渲染前填好。
///
/// 与 [`TextureTable`] 完全同构（小写名为键、保留首次插入的拼写无关紧要，
/// 因为这里只存几何）。填法：
///
/// ```no_run
/// # fn load(_: &str) -> Vec<u8> { Vec::new() }
/// # fn names_of(_: &fmt_rat::Rat) -> Vec<String> { Vec::new() }
/// # let rat = fmt_rat::Rat::parse(&load("pqscr00.rat")).unwrap();
/// use rt_rat_scene::PrmTable;
///
/// let mut prms = PrmTable::new();
/// for name in names_of(&rat) {
///     if !name.to_ascii_lowercase().ends_with(".prm") {
///         continue;
///     }
///     if let Ok(prm) = fmt_prm::parse(&load(&name)) {
///         prms.insert(&name, &prm); // 不支持/退化的返回 false，只是不进表
///     }
/// }
/// # let _ = prms;
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrmTable {
    /// 小写 `.prm` 名 → 几何 + 混合位。
    entries: BTreeMap<String, PrmQuad>,
    /// 小写 `.prm` 名 → 文件头 `+0x08`（`fmt_prm::PrmFile::aux`）的 priority。
    ///
    /// 原版 `CPRMObj::Open`（`0x62091970`）把 `.prm` 文件头 `+0x08` **赋值**给
    /// `CGObj+0x0C`（`this->bottom = *(v5 + 8)`，`this` 是 `tagRECT*`）——
    /// 与 T32/TBM 贴图头写进同一个排序主键、同一个量纲（`docs/102` §1.2、`docs/98`）。
    /// 所以 `.prm` 子对象和贴图子对象在同一个 priority 序列里排；漏了它，
    /// 遮罩/压暗层与面板的先后就会退回数组序（`docs/152`）。
    ///
    /// 用 `insert_quad` 手工登记（或 `.prm` 解析失败）→ 没有条目 → 排序时按 0。
    priorities: BTreeMap<String, u32>,
}

impl PrmTable {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记一个 `.prm`。返回 `false` 表示这个文件**画不出来**
    /// （不是三角带 / 空顶点 / 零面积），那时不会留下任何条目。
    pub fn insert(&mut self, name: &str, prm: &PrmFile) -> bool {
        let Some(quad) = PrmQuad::from_prm(prm) else {
            return false;
        };
        self.insert_quad(name, quad);
        // 同一个 `+0x08`：`CPRMObj::Open` 把它写进 `CGObj+0x0C`（排序主键）。
        self.insert_priority(name, prm.aux);
        true
    }

    /// 直接登记一个已经算好的 [`PrmQuad`]（加载期已经解析过时用）。
    ///
    /// 不带 priority —— 用 [`PrmTable::insert`] 才会从文件头取；需要手工指定的
    /// 调用方用 [`PrmTable::insert_priority`]。
    pub fn insert_quad(&mut self, name: &str, quad: PrmQuad) {
        self.entries.insert(name.to_ascii_lowercase(), quad);
    }

    /// 登记（或覆盖）一个 `.prm` 的 priority（文件头 `+0x08`，即 `PrmFile::aux`）。
    pub fn insert_priority(&mut self, name: &str, priority: u32) {
        self.priorities.insert(name.to_ascii_lowercase(), priority);
    }

    /// 按名字（忽略大小写）查 `.prm` 的 priority；没登记 → `None`（排序时按 0）。
    pub fn priority_of(&self, name: &str) -> Option<u32> {
        self.priorities.get(&name.to_ascii_lowercase()).copied()
    }

    /// 按名字（忽略大小写）查。
    pub fn get(&self, name: &str) -> Option<PrmQuad> {
        self.entries.get(&name.to_ascii_lowercase()).copied()
    }

    /// 已登记的数量。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 是否一条都没登记。
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 全部名字（小写，已排序）。
    pub fn names(&self) -> impl Iterator<Item = &str> + '_ {
        self.entries.keys().map(String::as_str)
    }
}

/// 不计贴图尺寸这一层、只按回调取尺寸，按双时间轴（`effect_tick` / `loop_tick`）算出这一帧的四边形列表。
///
/// 等价于 [`plan_quads_dual_with_prm`] 且「一个 `.prm` 都不认识」。
pub fn plan_quads_dual<F>(
    rat: &Rat,
    effect_tick: u32,
    loop_tick: u32,
    size_of: F,
) -> Vec<SceneQuad>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
{
    plan_quads_dual_with_prm(rat, effect_tick, loop_tick, size_of, |_| None)
}

/// [`plan_quads_dual`] 的完整形态：额外认识 `.prm`（无贴图实色图元）。
///
/// 对应 `CGRatObj::Update`（`Iks2DGrp.dll 0x62094A10`）的双时间轴采样规则：
/// 对每个对象 `i`，若 `objs[i].state & 0x08 != 0` 则按 `loop_tick` 采样，否则按 `effect_tick` 采样。
///
/// * `size_of(name)`：贴图名的宽高（`.prm` 名不会被问，也可能返回 `None`）；
/// * `prm_of(name)`：`.prm` 名的局部几何 + 混合位。返回 `Some` 时该对象产出
///   **实色四边形**（`solid` 字段有值），不再走贴图分支。
///
/// 两个回调都按**像素来源名**调用（即 `lMaster` 解析之后的名字），与
/// [`collect_textures`] 给出的是同一批名字。
///
/// ⚠ 本函数只拿两个**闭包**，不知道任何对象的 priority ⇒ 输出**严格按对象
/// 数组顺序**（`source_object` 升序）。要原版 `CGRatObj::Render` 的
/// `(资源头 priority, source_object)` 次序，请用带 [`TextureTable`] /
/// [`PrmTable`] 的 [`plan_frame_dual_with_prm`] / [`plan_frame_with_prm`]
/// （它们先调本函数、再按表里登记的 priority 稳定排序；`docs/152`）。
///
/// `size_of` 对每个**像素来源**贴图名调用一次（同名的多个对象共用一次查询结果，
/// 所以实现上先建了名字→尺寸的局部表）。返回 `None` 表示「这张图拿不到尺寸」
/// —— 那时会产出一个面积 0、`visible == false` 的占位 quad，**不丢弃**。
pub fn plan_quads_dual_with_prm<F, G>(
    rat: &Rat,
    effect_tick: u32,
    loop_tick: u32,
    mut size_of: F,
    mut prm_of: G,
) -> Vec<SceneQuad>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
    G: FnMut(&str) -> Option<PrmQuad>,
{
    let objs = rat.objects();
    let names = collect_textures(rat);

    // 对象下标 → 贴图下标（`usize::MAX` = 该对象指不到任何贴图）
    let mut object_texture = Vec::with_capacity(objs.len());
    // 每张贴图的尺寸，**只查一次**：同一张图被 4 个对象引用时不该查 4 遍
    let mut sizes: Vec<(u32, u32)> = vec![(0, 0); names.len()];
    let mut sizes_known = vec![false; names.len()];
    for i in 0..objs.len() {
        let src = pixel_source(rat, i);
        let name = &objs[src].name;
        if name.is_empty() {
            object_texture.push(usize::MAX);
            continue;
        }
        let Some(idx) = names.iter().position(|n| n.eq_ignore_ascii_case(name)) else {
            // collect_textures 与 pixel_source 用的是同一套逻辑，正常走不到这里
            object_texture.push(usize::MAX);
            continue;
        };
        if !sizes_known[idx] {
            // 尺寸只问一次：None 与 Some((0,0)) 在这里**等价**（都是「画不出来」），
            // 所以直接用 (0,0) 表示，不需要 Option 这一层
            sizes[idx] = size_of(name).unwrap_or((0, 0));
            sizes_known[idx] = true;
        }
        object_texture.push(idx);
    }

    let mut out = Vec::with_capacity(objs.len());
    for (i, &tex) in object_texture.iter().enumerate() {
        // 没有贴图名 = 畸形的对象记录（真实数据 6440/6440 都有名字）。
        // 这不是「对象被隐藏」，是「这条记录根本指不到图」，所以从列表里略过：
        // 若给它一个哨兵贴图下标，调用方一取 `textures[idx]` 就越界，
        // 那种崩溃离现场太远、太难查。
        if tex == usize::MAX {
            continue;
        }

        // 采样：按对象 state bit 3（0x08）选择 loop_tick 或 effect_tick，
        // 与 fmt-rat 的插值规则完全一致，本层不重复实现数值逻辑
        let tick = if objs[i].state & 0x08 != 0 {
            loop_tick
        } else {
            effect_tick
        };
        let Some(key) = rat.sample(i, tick) else {
            // 轨道为空：真实数据 6440/6440 都至少有 1 帧，纯防御分支。
            // 没有位置信息可用，给一个不可见的零矩形，保证「对象数 == quad 数」可核对。
            out.push(SceneQuad {
                texture: tex,
                dest: Rect::zero(),
                alpha: 0,
                tint: 0,
                solid: None,
                visible: false,
                source_object: i,
            });
            continue;
        };

        // `Iks2Dgrp.c:19516` (`CGObj::SetScale` + `sub_6208EF80` + `D3DXMatrixTransformation`):
        // 缩放锚点为对象记录的 `(center_x, center_y)`（纹理局部坐标）；`stretch == 100` 时偏移为 0。
        // 贴图与 `.prm` 共用这一套对象变换（原版 `CPRMObj::Update` 同样把顶点乘上 `[+0x6C]+0x50` 的世界矩阵）。
        let ox = ((i64::from(objs[i].center_x) * i64::from(100 - key.stretch_x)) / 100) as i32;
        let oy = ((i64::from(objs[i].center_y) * i64::from(100 - key.stretch_y)) / 100) as i32;
        let alpha = key.alpha();

        // ---- 分支 1：`.prm` —— 无贴图实色四边形 ----
        //
        // 几何是**文件里的顶点**，不是贴图尺寸；颜色是**这个 tick 的 diffuse**。
        // `texture` 字段仍指向该 `.prm` 的名字槽位（诊断用），渲染层看 `solid` 决定怎么画。
        if let Some(prm) = prm_of(&names[tex]) {
            let dest = Rect {
                x: key
                    .pt_x
                    .saturating_add(ox)
                    .saturating_add(scaled_coord(prm.local.x, key.stretch_x)),
                y: key
                    .pt_y
                    .saturating_add(oy)
                    .saturating_add(scaled_coord(prm.local.y, key.stretch_y)),
                w: scaled_side(prm.local.w, key.stretch_x),
                h: scaled_side(prm.local.h, key.stretch_y),
            };
            out.push(SceneQuad {
                texture: tex,
                dest,
                alpha,
                tint: key.diffuse & 0x00FF_FFFF,
                solid: Some(SolidFill {
                    additive: prm.additive,
                }),
                visible: alpha != 0 && !dest.is_empty(),
                source_object: i,
            });
            continue;
        }

        // ---- 分支 2：普通贴图 ----
        let (tw, th) = sizes[tex];

        let dest_w = scaled_side(tw, key.stretch_x);
        let dest_h = scaled_side(th, key.stretch_y);
        let dest = Rect {
            x: key.pt_x + ox,
            y: key.pt_y + oy,
            w: dest_w,
            h: dest_h,
        };
        out.push(SceneQuad {
            texture: tex,
            dest,
            alpha,
            // 只留 RGB：alpha 单独一个字段，避免「同一个量存两遍、两处不一致」
            tint: key.diffuse & 0x00FF_FFFF,
            solid: None,
            // 两条独立理由：淡到 0，或者被压扁到没有面积。任一成立都不该提交顶点。
            visible: alpha != 0 && !dest.is_empty(),
            source_object: i,
        });
    }
    out
}

/// 不计贴图尺寸这一层、只按回调取尺寸，算出这一帧的四边形列表。
///
/// 等价于 `plan_quads_dual(rat, t, t, size_of)`。
pub fn plan_quads<F>(rat: &Rat, t: u32, size_of: F) -> Vec<SceneQuad>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
{
    plan_quads_dual(rat, t, t, size_of)
}

/// [`plan_quads`] 的完整形态：额外认识 `.prm`。
///
/// 等价于 `plan_quads_dual_with_prm(rat, t, t, size_of, prm_of)`。
pub fn plan_quads_with_prm<F, G>(rat: &Rat, t: u32, size_of: F, prm_of: G) -> Vec<SceneQuad>
where
    F: FnMut(&str) -> Option<(u32, u32)>,
    G: FnMut(&str) -> Option<PrmQuad>,
{
    plan_quads_dual_with_prm(rat, t, t, size_of, prm_of)
}

/// 给定 RAT 与双时间轴（`effect_tick` / `loop_tick`），算出这一帧要画什么。
///
/// 等价于 [`plan_frame_dual_with_prm`] 且「一个 `.prm` 都不认识」
/// —— `.prm` 对象会退化成「尺寸未知」的不可见占位（与 [`plan_frame`] 一致）。
pub fn plan_frame_dual(
    rat: &Rat,
    effect_tick: u32,
    loop_tick: u32,
    textures: &TextureTable,
) -> ScenePlan {
    plan_frame_dual_with_prm(rat, effect_tick, loop_tick, textures, &PrmTable::new())
}

/// [`plan_frame_dual`] 的完整形态：额外认识 `.prm`（实色图元）。
///
/// 对每个对象 `i`，若 `objs[i].state & 0x08 != 0` 则按 `loop_tick` 采样，否则按 `effect_tick` 采样。
/// 其余语义与 [`plan_frame_with_prm`] 完全一致。
///
/// # 绘制顺序 = 原版子 `CGMan` 的树序（`docs/152`）
///
/// 原版 `CGRatObj::Render`（`sub_62094E20`）不按 `.rat` 对象数组画，而是
/// `CGMan::EnumGObj(*(this + 0x8C))` 中序遍历子 `CGMan` 的红黑树：键为
/// `(obj+0x0C priority `u32` 无符号升序, obj+0x2C `i32` 有符号, 对象指针)`
/// （比较器 `sub_6208BC20`，`docs/37` §4.2）。每个子对象的 priority 来自它自己
/// 加载的资源头，**不是** `.rat` 数组下标：
///
/// * `.t32` / `.tbm` 子对象 → 贴图头 `+0x08`（`fmt_image::Header::priority`；
///   `CGTexObj::Load` 结尾 `v3->bottom = v4[2]` 即 `obj+0x0C`）；调用方用
///   [`TextureTable::insert_with_priority`] 登记。
/// * `.prm` 子对象 → 文件头 `+0x08`（`fmt_prm::PrmFile::aux`；`CPRMObj::Open`
///   `this->bottom = *(v5+8)`）；[`PrmTable::insert`] 自动登记。
/// * 没有登记 priority 的对象（调用方沿用旧 [`TextureTable::insert`]、手工
///   `insert_quad`，或本层不绘制的 `.tan`）按 **0** 处理。
///
/// **同 priority 的 tie**：原版次键 `obj+0x2C` 对普通子对象恒为 0（基类构造
/// `sub_6208BD20` 的 `SetRectEmpty(obj+0x20)` 清零、加载/按钮没有 setter），
/// 再平手退化为**堆指针序** —— 那是不可复现的。本层用 `source_object`
/// （= `.rat` 对象数组下标）升序代替：key 为 `(priority, source_object)`，
/// 稳定、确定。**全部 priority 为 0 时**，结果就是对象数组序（等价于旧行为）。
///
/// `quads` 只重排、不增不减；`SceneQuad.texture` 仍指向 [`ScenePlan::textures`]
/// （= [`collect_textures`] 的数组序），下标语义不变。
pub fn plan_frame_dual_with_prm(
    rat: &Rat,
    effect_tick: u32,
    loop_tick: u32,
    textures: &TextureTable,
    prms: &PrmTable,
) -> ScenePlan {
    // 先定名字表，再让几何按这张表取尺寸 —— 顺序不能反：
    // SceneQuad::texture 是这张表的下标，表必须是唯一真相。
    let names = collect_textures(rat);
    let mut quads = plan_quads_dual_with_prm(
        rat,
        effect_tick,
        loop_tick,
        |name| textures.size_of(name),
        |name| prms.get(name),
    );
    // 原版 `CGRatObj::Render` = 子 CGMan 中序：(priority u32, +0x2C i32, 指针)。
    // 主键取对象自己的资源头 priority（贴图头 / .prm 头）；tie 用 source_object
    // 代替不可复现的 (+0x2C=0, 堆指针) —— 见本函数文档。
    quads.sort_by_key(|q| {
        let name = &names[q.texture];
        let priority = if q.solid.is_some() {
            prms.priority_of(name)
        } else {
            textures.priority_of(name)
        };
        (priority.unwrap_or(0), q.source_object)
    });
    ScenePlan {
        textures: names,
        quads,
    }
}

/// 给定 RAT 与 tick，算出这一帧要画什么。
///
/// `textures` 是调用方预先填好的「贴图名 → 尺寸」表
/// （通常由 [`collect_textures`] 逐个查 `fmt-image` 得到）。
/// 表里没有的名字按「尺寸未知」处理：产出面积 0、`visible == false` 的占位 quad。
///
/// 返回的 [`ScenePlan::textures`] **恒等于 [`collect_textures`] 的结果**，
/// 与 `t` 无关。这是刻意的：`SceneQuad::texture` 是这张表的下标，
/// 若表内容随帧变化，同一个下标在不同帧就指不同贴图，调用方的纹理缓存必然错乱。
/// 「这一帧实际用到哪几张」用 [`ScenePlan::visible_quads`] 自己算。
///
/// # 复杂度
///
/// `O(对象数 × 贴图数)` 的字符串比较（真实数据里两者都是个位数）。
/// 没有建 `HashMap` 是因为 `usize` 下标的表本来就有序，
/// 为 9 个元素引入一个哈希容器反而更慢也更难读。
pub fn plan_frame(rat: &Rat, t: u32, textures: &TextureTable) -> ScenePlan {
    plan_frame_dual(rat, t, t, textures)
}

/// [`plan_frame`] 的完整形态：额外认识 `.prm`（无贴图实色四边形）。
///
/// 传了 `prms` 之后，`.prm` 对象会产出**一个全屏（按文件顶点）的实色四边形**，
/// 颜色取该 tick 的关键帧 `diffuse`、混合位取文件里的 `state & 0x2`，
/// 并和贴图对象一起按**资源头 priority 升序**排（`docs/152`；同 priority 按
/// `source_object` 稳定升序代替原版的堆指针序）。调用方没登记 priority 的对象
/// 按 0 处理 ⇒ 全部未登记时就是对象数组序。
///
/// 不传 `prms` 请用 [`plan_frame`] —— 两者对非 `.prm` 对象的输出**逐字段相同**。
pub fn plan_frame_with_prm(
    rat: &Rat,
    t: u32,
    textures: &TextureTable,
    prms: &PrmTable,
) -> ScenePlan {
    plan_frame_dual_with_prm(rat, t, t, textures, prms)
}
