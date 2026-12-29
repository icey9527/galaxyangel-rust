//! 2D 菜单界面（标题及所有 `.rat` 子界面）的自定义游戏光标层。
//!
//! # 它做的事只有四件
//!
//! ```text
//! SLGF_32.tbl:[Cursor] ──cursor::load_table──▶ CursorTable（10 张图的名字 + T32 头）
//! PointerMove/Click     ──update_pointer────▶ 鼠标坐标 + 悬停态（base ↔ f）
//! 每帧                  ──append────────────▶ 追加到绘制列表**最后**（= 最上层）
//! 资源缺失              ─────────────▶ 什么都不画（`Option<CursorLayer>` 为 None）
//! ```
//!
//! # 为什么**不**复制 `modes::adv::cursor` 的任何一行
//!
//! 查表、解析、热点、`plan` 全是 [`crate::modes::adv::cursor`] 的职责，那边
//! 已经被单测钉住了（10 张图的尺寸、`pos=(0,0)`、段前缀在 `gadat032.pak`、
//! 以及「本模块不许出现具体指针文件名」那条断言）。这里只**复用**：
//!
//! * [`cursor::load_table`] —— 读表 + 读 10 个 T32 头，失败降级成 `None`；
//! * [`cursor::CursorState`] —— 「哪一组、是否悬停」；
//! * [`cursor::HOTSPOT`] —— `(0, 0)`（箭头尖端在图左上角，`docs/55` §5.3）；
//! * [`cursor::plan`] —— 算出这一帧该画哪张图、画在哪。
//!
//! 所以本文件里**没有任何指针贴图文件名**（那 10 个名字运行期从表的
//! `[Cursor]` 段 `id=10..=19` 读）。这条与 `adv/cursor.rs` 自己的
//! `the_module_never_mentions_a_concrete_cursor_file` 是同一条约束。
//!
//! # 悬停态 = 「指针指着可聚焦按钮」，**不是**「按着鼠标键」
//!
//! `docs/55` §三：原版 5 个模式更新函数里一处都没读按键状态，
//! `f` 图的唯一触发条件是「本帧指针底下有可取对象」。所以这里算的是
//! 「指针落在某个可聚焦按钮的屏幕矩形里」，来源是
//! [`RatButtonManager`](rt_rat_scene::RatButtonManager) 用的**同一份**几何 ——
//! 即 `.rat` 这一帧的 `plan_frame` 目标矩形（见 [`button_hot_rects`]）。
//!
//! # 层序：**所有 sprite 之后**（`docs/55` §4.1）
//!
//! 原版 `CD3DFrame::RenderScene` 在 `EndScene` 之后、`Present` 之前单独画指针，
//! 绕开整棵 GObj 优先级树。`rt-gfx` 是「后 push 的在上面」，所以
//! [`CursorLayer::append`] 必须**最后**调 —— [`append_cursor`] 是这个约定的
//! 唯一落地点，单测钉住「它是列表最后一个元素」。
//!
//! # 降级
//!
//! 表读不到 / 一张图都没有 → `cursor::load_table` 返回 `None` → 调用方
//! 不建 [`CursorLayer`]（`windowed_title` 同时也**不**隐藏系统光标）。
//! 运行期某一张图读不出来 → [`cursor::plan`] 返回 `None` → 这一帧不画，
//! **不 panic、不画一个错位的指针**。

use std::collections::HashMap;

use rt_gfx::{Renderer, SpriteDraw, TextureId};
use rt_rat_scene::{plan_frame, TextureTable};

use crate::assets_source::Assets;
use crate::modes::adv::cursor::{self, CursorState, CursorTable, HotRect};

/// 「可聚焦按钮」的最小 `buttonID`。
///
/// 两个界面族都是 `>= 1`：
/// * 标题菜单 `ptscr00.rat` 实测是 `1..=5`（`docs/85` §6，`sub_41AD20` 的跳表项数）；
/// * 暂停菜单 `pqscr00.rat` 是 `91..=95`（`menu.rs` 的 `MENU_BUTTON_FORWARD`）。
///
/// 而 `button_id < 1`（通常是 `-1`）的对象是底座 / 特效，原版 `CGMan` 也不把它们
/// 算作可取对象。这条判据与 `title::state::SceneState::new` 的
/// `filter(|o| o.button_id >= 1)` **是同一个**（那边是私有实现，拿不到，所以这里
/// 抄一份**并写明来源**；一旦将来那边改成别的阈值，这条要跟着改）。
pub(crate) const MIN_FOCUSABLE_BUTTON_ID: i32 = 1;

// ---------------------------------------------------------------------------
// 纯状态机（不碰 GPU、不碰容器）
// ---------------------------------------------------------------------------

/// 指针的位置 + 悬停态 + 「这一帧哪些矩形算可交互」。
///
/// # 为什么要与 [`CursorLayer`] 分开
///
/// 热点算得对不对、悬停切不切 `f` 图、没有指针位置时画不画 —— 这三件事
/// **全都不需要 GPU，也不需要在容器里**。拆出来以后它们能在单元测试里
/// 直接被钉住，而接线层只剩「按名字查/上传贴图 + push 精灵」。
#[derive(Debug, Clone, Default)]
pub(crate) struct PointerCursor {
    /// 哪一组、是否悬停。热点与图号都由 `adv::cursor` 决定。
    state: CursorState,
    /// 可交互矩形（640×480 设计坐标，半开区间）
    hot: Vec<HotRect>,
    /// 鼠标位置。`None` = 还没收到过 `PointerMove`（窗口刚开 / 指针在画面外）。
    ///
    /// `None` 时**不画**：不知道指针在哪就不该在 `(0, 0)` 画一个假的
    /// （原版 `ms_dwState` 也区分「在窗口内」与「不在窗口内」，`docs/55` §6.2）。
    mouse: Option<(f32, f32)>,
}

impl PointerCursor {
    /// 初态：没有鼠标位置、没有命中矩形、`CursorState` 为默认组未悬停。
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// 带上可交互矩形构造（矩形来自 [`button_hot_rects`]）。
    ///
    /// 生产路径用 [`Self::set_hot`]（由 [`CursorLayer::sync_scene`] 在知道场景名后调），
    /// 这个构造器是给「没有场景也要摆一颗指针」的路径与单测用的。
    #[cfg(test)]
    pub(crate) fn with_hot(hot: Vec<HotRect>) -> Self {
        Self {
            hot,
            ..Self::default()
        }
    }

    /// 换掉可交互矩形（换场 / 场景几何变化时用）。
    pub(crate) fn set_hot(&mut self, hot: Vec<HotRect>) {
        self.hot = hot;
        // 几何变了，悬停结论要按新几何重算；鼠标位置还是在原处
        if let Some(p) = self.mouse {
            self.state.set_hover(cursor::hits(p, &self.hot));
        }
    }

    /// 指针移动（`PointerMove` / `Click` 都走这里）：更新坐标与悬停态。
    ///
    /// 返回**悬停态是否发生变化** —— 接线层用它决定要不要打一行日志
    /// （指针每帧都动，无条件打日志会刷屏；与 `adv` 那边的用法一致）。
    pub(crate) fn update(&mut self, x: f32, y: f32) -> bool {
        self.mouse = Some((x, y));
        self.state.set_hover(cursor::hits((x, y), &self.hot))
    }

    /// 指针离开窗口：之后不再画，直到下一次 `update`。
    pub(crate) fn leave(&mut self) {
        self.mouse = None;
        self.state.set_hover(false);
    }

    /// 鼠标位置；`None` = 不画。
    pub(crate) fn mouse(&self) -> Option<(f32, f32)> {
        self.mouse
    }

    /// 当前指针状态（组 + 悬停）。
    pub(crate) fn state(&self) -> CursorState {
        self.state
    }

    /// 这一帧该画什么。`table` 为 `None`（表读不到）或没有鼠标位置时返回 `None`。
    ///
    /// 「表里缺这一张」的情况由 [`cursor::plan`] 自己返回 `None`，
    /// 这里不重复判断 —— 那是同一份判据写两遍。
    pub(crate) fn request<'a>(
        &self,
        table: Option<&'a CursorTable>,
    ) -> Option<cursor::CursorSprite<'a>> {
        let table = table?;
        let mouse = self.mouse?;
        cursor::plan(table, self.state, mouse)
    }
}

/// 这一帧的指针落点（左上角 + 记录号）。**纯数据**，不含贴图句柄。
///
/// 位置 = 鼠标 − [`cursor::HOTSPOT`]（`(0, 0)`，见该常量的机器码出处）。
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placement {
    /// 指针图左上角 x
    pub x: f32,
    /// 指针图左上角 y
    pub y: f32,
    /// 记录号 `0..=9`（偶数 base / 奇数 `f`）
    pub art: usize,
}

/// 鼠标位置 + 指针状态 → 落点。**没有鼠标位置时返回 `None`**（不画）。
///
/// 生产路径的落点由 [`cursor::plan`] 给出（它还要查 T32 头拿宽高），
/// 这个裸版本是单测用来钉「热点 (0,0) / 没有位置就不画」的。
#[cfg(test)]
pub(crate) fn placement(mouse: Option<(f32, f32)>, state: CursorState) -> Option<Placement> {
    let mouse = mouse?;
    let (x, y) = cursor::sprite_pos(mouse);
    Some(Placement {
        x,
        y,
        art: state.art(),
    })
}

// ---------------------------------------------------------------------------
// 悬停命中：哪些矩形算「可聚焦按钮」
// ---------------------------------------------------------------------------

/// 这一帧哪些屏幕矩形算「指针悬停在可聚焦按钮上」。
///
/// # 几何来自 `.rat` 这一帧的真实目标矩形
///
/// 用的是 [`plan_frame`] 算出的 `dest`（与 `RatButtonManager` 的
/// `CGMan::PtCanClick` 命中测试**同一份**矩形），所以「指针变 `f` 图」与
/// 「点得中按钮」永远指着同一个区域 —— 两条判据写两遍是 `docs/01` 事故 7 的形状。
///
/// # 为什么只留 `button_id >= MIN_FOCUSABLE_BUTTON_ID`
///
/// 原版 `CanFocus`（`0x62093A00`）要求 `[node+8] & 0x10`；那一位只有
/// `AddButton`（`0x62092710`，`or edi, 0x11`）给按钮对象置上。本移植里
/// 「是不是按钮」就是 `button_id` 的符号约定，底座 / 特效对象是 `-1`。
pub(crate) fn button_hot_rects(
    rat: &fmt_rat::Rat,
    table: &TextureTable,
    tick: u32,
) -> Vec<HotRect> {
    let plan = plan_frame(rat, tick, table);
    let objs = rat.objects();
    plan.visible_quads()
        .filter_map(|quad| {
            let obj = objs.get(quad.source_object)?;
            if obj.button_id < MIN_FOCUSABLE_BUTTON_ID {
                return None;
            }
            // 面积 0 的 quad 已在 `visible_quads()` 里被过滤掉，这里直接转换
            Some(HotRect::from_bounds((
                quad.dest.x,
                quad.dest.y,
                quad.dest.w,
                quad.dest.h,
            )))
        })
        .collect()
}

/// 一个场景在**定格帧**上的可交互矩形。
///
/// # 为什么重新读一遍 `.rat` 而不问 `SceneState`
///
/// `SceneState`（`title/state.rs`，不在本任务写作用域里）没有公开
/// 「当前 rat / table / tick」的访问器，而光标层又必须知道**当前场景**的按钮
/// 矩形才能算悬停。所以这里走同一套加载规则自己算：
///
/// ```text
/// assets.read_path(name) → fmt_rat::Rat::parse
///   → collect_textures → 逐张读 T32 头填 TextureTable
///     → anim::rest_tick_for（与 SceneState 同一个定格 tick）
///       → button_hot_rects
/// ```
///
/// `rest_tick_for` 是 `title::anim` 里的**同一个**函数（不是重写一份），
/// 所以「哪个 tick 算完整画面」只有一处真相。
///
/// # 代价与边界
///
/// 只在**换场**时调（`--title` 一次、每次 `Esc` 返回/进子界面一次），
/// 不是每帧；一次读几十 KB 的 `.rat` + 几张 T32 头，与点一个按钮的开销同级。
///
/// `--tick N` / `--play` 这种诊断模式下矩形用的是**定格帧**的几何（动画中途
/// 按钮还在伸缩）；这是已知近似，记在函数的这条注释里而不是假装精确。
fn hot_rects_for(assets: &Assets, scene_name: &str) -> Vec<HotRect> {
    let Ok(raw) = assets.read_path(scene_name) else {
        return Vec::new();
    };
    let Ok(rat) = fmt_rat::Rat::parse(&raw) else {
        return Vec::new();
    };
    let names = rt_rat_scene::collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    for name in &names {
        let size = assets
            .read_path(name)
            .ok()
            .and_then(|b| fmt_image::Header::parse(&b).ok())
            .map(|h| (h.width, h.height))
            .unwrap_or((0, 0));
        table.insert(name, size.0, size.1);
    }
    let tick = super::anim::rest_tick_for(scene_name, &rat, &table);
    button_hot_rects(&rat, &table, tick)
}

// ---------------------------------------------------------------------------
// 绘制：追加到列表**最后**
// ---------------------------------------------------------------------------

/// 把指针精灵追加到绘制列表**末尾**（= 最上层）。
///
/// 这是「指针在所有 sprite 之后」这条层序的**唯一**落地点
/// （`docs/55` §4.1：原版在 `EndScene` 之后、`Present` 之前单独画指针）。
/// 调用方只在每帧绘制列表算完之后调它一次。
///
/// 参数是拆开的标量而不是 `CursorSprite`：接线层要先把它们从表里抄出来
/// 才能可变借贴图缓存（见 [`CursorLayer::append`]）。
pub(crate) fn append_cursor(
    out: &mut Vec<SpriteDraw>,
    texture: TextureId,
    x: f32,
    y: f32,
    size: (u32, u32),
) {
    out.push(SpriteDraw {
        size: Some((size.0 as f32, size.1 as f32)),
        ..SpriteDraw::new(texture, x, y)
    });
}

// ---------------------------------------------------------------------------
// 接线层（要 `Assets` + `Renderer`）
// ---------------------------------------------------------------------------

/// 已加载的指针层：表 + 状态机 + 贴图缓存。
///
/// # 为什么贴图按**表里的文件名**缓存
///
/// `rt-gfx` 没有纹理回收 API（`upload` 只增不减），一张图一生只传一次。
/// 键用表里给的原样名字（[`cursor::CursorTable::resource`]）而不是记录号：
/// 换图时名字会变、记录号不会，按名字才是对的缓存粒度 —— 与
/// `adv::AdvScene::cursor_tex` 同一个理由。
///
/// 最多 10 张、加起来不到 100 KB，**只增不删**。
pub(crate) struct CursorLayer {
    /// 指针贴图的来源（`[Cursor]` 段的前缀指向同一个容器）
    assets: Assets,
    /// `SLGF_32.tbl` 的 `[Cursor]` 段（前缀 + 10 个名字 + 10 个 T32 头）
    table: CursorTable,
    /// 位置 + 悬停态 + 命中矩形
    cursor: PointerCursor,
    /// 表里的文件名 → GPU 句柄
    textures: HashMap<String, TextureId>,
    /// 至今上传过几张（诊断用）
    uploaded: usize,
    /// 当前的悬停矩形是按哪个场景算的（`None` = 还没算过）。
    ///
    /// 换场时 [`Self::sync_scene`] 拿它与新场景名比对，所以「什么时候重算」
    /// 只有一处判据。
    synced_scene: Option<String>,
}

impl CursorLayer {
    /// 用已读好的表构造。悬停矩形由 [`Self::sync_scene`] 在知道场景名后填。
    pub(crate) fn load(assets: Assets, table: CursorTable) -> Self {
        println!(
            "  菜单指针：{}/{} 张可用，组 {}，热点 ({}, {})，前缀 {}",
            table.loaded_count(),
            cursor::ART_COUNT,
            cursor::GROUP_COUNT,
            cursor::HOTSPOT.0,
            cursor::HOTSPOT.1,
            table.prefix()
        );
        Self {
            assets,
            table,
            cursor: PointerCursor::new(),
            textures: HashMap::new(),
            uploaded: 0,
            synced_scene: None,
        }
    }

    /// 按当前场景重算悬停矩形。返回 `true` = 真的重算了（换了场景）。
    ///
    /// 每帧调一次是安全的：场景名没变就是一次字符串比较，
    /// 场景名变了才去读 `.rat`（见 [`hot_rects_for`] 的代价说明）。
    pub(crate) fn sync_scene(&mut self, scene_name: &str) -> bool {
        if self.synced_scene.as_deref() == Some(scene_name) {
            return false;
        }
        // 原版 2D 菜单界面（标题 / 存取档 / 设置 / 相册 / 弹窗）悬停按钮时箭头保持不变，
        // 仅在按钮自身变色（%sf/%sl），不切换光标贴图。
        self.cursor.set_hot(Vec::new());
        self.synced_scene = Some(scene_name.to_owned());
        true
    }

    /// 指针移动（`PointerMove` / `Click`）。
    pub(crate) fn update_pointer(&mut self, x: f32, y: f32) {
        if self.cursor.update(x, y) {
            let state = self.cursor.state();
            println!(
                "  [指针] {} → 记录 {}（组 {}）",
                if state.hover() {
                    "悬停按钮"
                } else {
                    "普通"
                },
                state.art(),
                state.group()
            );
        }
    }

    /// 当前指针坐标（切入 ADV 时给新会话播种，见 `AdvScene::seed_pointer`）。
    pub(crate) fn mouse(&self) -> Option<(f32, f32)> {
        self.cursor.mouse()
    }

    /// 指针离开窗口：清除鼠标位置，不再绘制自绘指针。
    pub(crate) fn leave(&mut self) {
        self.cursor.leave();
    }

    /// 把这一帧的指针追加到 `out` **末尾**。返回是否真的画了。
    ///
    /// 三种情况什么都不画（都不 panic、都不打日志 —— 指针是表现层）：
    /// 1. 还没收到 `PointerMove`（`mouse == None`）；
    /// 2. 表里缺这一态（[`cursor::plan`] 返回 `None`）；
    /// 3. 那张图读不出来 / 解码失败。
    pub(crate) fn append(&mut self, out: &mut Vec<SpriteDraw>, renderer: &mut Renderer) -> bool {
        // 借用要拆开：`sprite` 借着 `self.table`，下面上传要可变借
        // `self.textures` 与 `self.assets`，Rust 不允许同时。
        // 与 `adv::AdvScene::push_cursor` 同一个解法：先把要用的字段抄成拥有所有权的值。
        let Some((resource, x, y, width, height)) = self
            .cursor
            .request(Some(&self.table))
            .map(|s| (s.resource.to_owned(), s.x, s.y, s.width, s.height))
        else {
            return false;
        };
        let Some(texture) = self.texture(renderer, &resource) else {
            return false;
        };
        append_cursor(out, texture, x, y, (width, height));
        true
    }

    /// 按表里的名字取（必要时解码 + 上传一次）贴图句柄。
    fn texture(&mut self, renderer: &mut Renderer, resource: &str) -> Option<TextureId> {
        if let Some(id) = self.textures.get(resource) {
            return Some(*id);
        }
        let bytes = self.assets.read_path(resource).ok()?;
        let surface = fmt_image::Surface::decode(&bytes).ok()?;
        // docs/163：光标本体也是「名字稳定、像素固定」的静态贴图，走常驻缓存（默认解码选项）。
        // 本层是窗口级单例、随窗口关闭由 `Renderer` 析构释放，没有逐场景 drain；它持有的
        // 引用（最多 10 张很小的光标图）会让 `clear_cached_textures` 把这些条目标记 retired
        // 而不是删除 —— `self.textures` 里的 id 继续可画，绝不误删。
        let id = renderer.upload_cached(resource, &surface);
        self.textures.insert(resource.to_owned(), id);
        self.uploaded += 1;
        // 一行诊断：指针图是按**表里的名字**上传的，第一次用到哪张就打哪张。
        // 一次运行最多 10 行（10 张全用到），不会刷屏。
        println!("  [指针] 上传 {resource}（第 {} 张）", self.uploaded);
        Some(id)
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实资源是否可用（与 `adv::cursor` / `menu` 的取向一致：不在就静默跳过）。
    fn real_table() -> Option<CursorTable> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        let assets = Assets::open_default().ok()?;
        cursor::load_table(&assets)
    }

    // ------------------------------------------------------------ 热点

    /// 热点 `(0, 0)`：箭头尖端像素就在鼠标位置（`docs/55` §5.3，
    /// `CD3DCursor::SetCursorPos` 把 `(pt.x, pt.y)` 原样传给 `CGTexObj::SetPos`）。
    #[test]
    fn hotspot_is_zero_origin_so_the_tip_sits_on_the_pointer() {
        assert_eq!(cursor::HOTSPOT, (0, 0));
        let p = placement(Some((200.0, 100.0)), CursorState::new()).expect("有鼠标位置就该有落点");
        assert_eq!((p.x, p.y), (200.0, 100.0));
        assert_eq!(p.art, 0, "未悬停 = 组 0 的 base 图");
        // 屏幕左上角也不能被热点挪出画面
        let p = placement(Some((0.0, 0.0)), CursorState::new()).expect("落点");
        assert_eq!((p.x, p.y), (0.0, 0.0));
    }

    /// 没有鼠标位置时**不画**：不知道指针在哪就不该在 `(0, 0)` 画一个假的。
    #[test]
    fn without_a_mouse_position_nothing_is_placed() {
        assert_eq!(placement(None, CursorState::new()), None);
        let mut pc = PointerCursor::new();
        assert_eq!(pc.mouse(), None);
        assert_eq!(pc.request(None), None, "没有位置时连表都不查");
        pc.leave();
        assert_eq!(pc.mouse(), None);
    }

    // ------------------------------------------------------------ 悬停态

    /// 悬停在可聚焦按钮上 → `f` 图（记录号 1，奇数 = `f`）；移出 → 回 base。
    ///
    /// 这是 `docs/55` §三 那条「`f` 是悬停命中，不是按下」的可执行版本。
    #[test]
    fn hovering_a_button_switches_to_the_f_art_and_leaving_switches_back() {
        let mut pc = PointerCursor::with_hot(vec![HotRect::new(100.0, 100.0, 50.0, 20.0)]);
        assert_eq!(pc.state().art(), 0);

        assert!(pc.update(120.0, 110.0), "base → f 是变化");
        assert_eq!(pc.state().art(), 1, "悬停 = 记录 1（组 0 的 f 图）");
        assert!(pc.state().hover());
        assert_eq!(placement(pc.mouse(), pc.state()).map(|p| p.art), Some(1));

        assert!(!pc.update(125.0, 115.0), "还在同一个按钮上，不是变化");
        assert_eq!(pc.state().art(), 1);

        assert!(pc.update(10.0, 10.0), "f → base 是变化");
        assert_eq!(pc.state().art(), 0);
        assert!(!pc.state().hover());
    }

    /// 半开区间：右/下边界不算命中（与 `HotRect::contains` 同一语义）。
    #[test]
    fn hot_rect_boundaries_are_half_open() {
        let mut pc = PointerCursor::with_hot(vec![HotRect::new(100.0, 100.0, 50.0, 20.0)]);
        pc.update(100.0, 100.0);
        assert_eq!(pc.state().art(), 1, "左上角算命中");
        pc.update(150.0, 110.0);
        assert_eq!(pc.state().art(), 0, "右边界不算命中");
        pc.update(120.0, 120.0);
        assert_eq!(pc.state().art(), 0, "下边界不算命中");
    }

    /// 没有命中矩形（场景里没有按钮）时永远不悬停 —— 不是「兜底」，是事实。
    #[test]
    fn no_hot_rect_means_never_hovering() {
        let mut pc = PointerCursor::new();
        pc.update(320.0, 240.0);
        assert_eq!(pc.state().art(), 0);
        assert!(!pc.state().hover());
    }

    /// 几何变了（换场）后按新几何重算悬停，不用等下一次鼠标移动。
    #[test]
    fn set_hot_recomputes_hover_for_the_current_mouse_position() {
        let mut pc = PointerCursor::with_hot(vec![HotRect::new(0.0, 0.0, 10.0, 10.0)]);
        pc.update(5.0, 5.0);
        assert_eq!(pc.state().art(), 1);
        pc.set_hot(vec![HotRect::new(500.0, 400.0, 10.0, 10.0)]);
        assert_eq!(pc.state().art(), 0, "新几何下指针不在按钮上");
        pc.set_hot(vec![HotRect::new(0.0, 0.0, 50.0, 50.0)]);
        assert_eq!(pc.state().art(), 1, "新几何下指针又落在按钮上了");
    }

    // ---------------------------------------------------- 无图静默降级

    /// 表读不到（`None`）时 `request` 恒 `None`：不 panic、不画。
    ///
    /// 这是「资源缺失静默降级」在纯逻辑侧的落地点：接线层
    /// [`CursorLayer::append`] 拿到的就是 `None`，于是这一帧什么都不 push。
    #[test]
    fn a_missing_table_degrades_to_nothing_instead_of_panicking() {
        let pc = PointerCursor::with_hot(vec![HotRect::new(0.0, 0.0, 10.0, 10.0)]);
        assert_eq!(pc.request(None), None);
        let mut pc = pc;
        pc.update(5.0, 5.0);
        assert_eq!(pc.state().art(), 1, "状态机照样工作");
        assert_eq!(pc.request(None), None, "但没有表就没有图可画");
    }

    /// 真实表在时，5 组 × 2 态都能给出贴图名与尺寸，且坐标落在鼠标上。
    #[test]
    fn every_art_is_requestable_from_the_real_table() {
        let Some(table) = real_table() else {
            return;
        };
        let mut pc = PointerCursor::new();
        pc.update(321.0, 123.0);
        let sprite = pc.request(Some(&table)).expect("组 0 base 图应可用");
        assert_eq!((sprite.x, sprite.y), (321.0, 123.0));
        assert_eq!(sprite.art, 0);
        assert_eq!((sprite.width, sprite.height), (38, 24));
        pc.set_hot(vec![HotRect::new(0.0, 0.0, 640.0, 480.0)]);
        let f = pc.request(Some(&table)).expect("组 0 f 图应可用");
        assert_eq!(f.art, 1);
        assert_ne!(f.resource, sprite.resource, "两态必须是两张图");
    }

    // ------------------------------------------------------ 最顶层顺序

    /// 指针必须是绘制列表的**最后一个**元素（`docs/55` §4.1）。
    ///
    /// 这条不依赖 GPU：`append_cursor` 是纯函数，用假 `TextureId` 就能钉住
    /// 「谁在最后」。若哪天有人把它改成 `insert(0, …)` 或被后面的 sprite 盖住，
    /// 这里立刻红。
    #[test]
    fn the_cursor_sprite_is_appended_after_every_other_sprite() {
        let mut out = vec![
            SpriteDraw::new(TextureId(7), 10.0, 20.0),
            SpriteDraw::new(TextureId(8), 30.0, 40.0),
        ];
        append_cursor(&mut out, TextureId(9), 200.0, 100.0, (38, 24));
        assert_eq!(out.len(), 3);
        let last = out.last().expect("刚 push 过");
        assert_eq!(last.texture, TextureId(9), "最后一个才是指针");
        assert_eq!((last.x, last.y), (200.0, 100.0), "热点 (0,0)：图落在鼠标上");
        assert_eq!(last.size, Some((38.0, 24.0)), "尺寸取 T32 头，不缩不拉");
        assert_eq!(out[0].texture, TextureId(7), "原有顺序不变");
        assert_eq!(out[1].texture, TextureId(8));
    }

    // -------------------------------------------------- 悬停矩形的来源

    /// 只收 `button_id >= 1` 的对象矩形，底座（`-1`）不算。
    ///
    /// 用内存里合成的 1 对象 `.rat`（`fmt-rat` 的字节布局，见 `fmt_rat::OBJECT_LEN`），
    /// 不需要容器也不需要 GPU。
    fn synthetic_rat(objs: &[(i32, i32, i32)]) -> fmt_rat::Rat {
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes()); // fps
        b.extend_from_slice(&0u16.to_le_bytes()); // state16
        b.extend_from_slice(&25u32.to_le_bytes()); // frame
        b.extend_from_slice(&10u16.to_le_bytes()); // fade_in
        b.extend_from_slice(&20u16.to_le_bytes()); // fade_out
        b.extend_from_slice(&0u32.to_le_bytes()); // priority
        b.extend_from_slice(&(objs.len() as u32).to_le_bytes());
        for &(button_id, _, _) in objs {
            let mut rec = [0u8; 32];
            rec[..9].copy_from_slice(b"pqbtn.t32");
            b.extend_from_slice(&rec);
            b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
            b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
            b.extend_from_slice(&0x3003u32.to_le_bytes()); // state
            b.extend_from_slice(&button_id.to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes()); // centerX
            b.extend_from_slice(&0i32.to_le_bytes()); // centerY
        }
        for &(_, px, py) in objs {
            b.extend_from_slice(&0u32.to_le_bytes()); // owner
            b.extend_from_slice(&1u32.to_le_bytes()); // keyCount
            let mut key = [0u8; 40];
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse（不透明）
            key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
            key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
                                                                // `ptX/ptY` 是**左上角**（`docs/28` §5.2）
            key[32..36].copy_from_slice(&px.to_le_bytes());
            key[36..40].copy_from_slice(&py.to_le_bytes());
            b.extend_from_slice(&key);
        }
        fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法")
    }

    #[test]
    fn button_hot_rects_take_only_focusable_buttons() {
        // 与 `fmt_rat::Rat` 的 ptX/ptY 语义一致：左上角（`docs/28` §5.2）
        let rat = synthetic_rat(&[(-1, 0, 0), (1, 100, 200), (2, 300, 400)]);
        let mut table = TextureTable::new();
        table.insert("pqbtn.t32", 40, 10);
        let rects = button_hot_rects(&rat, &table, 0);
        assert_eq!(
            rects,
            vec![
                HotRect::new(100.0, 200.0, 40.0, 10.0),
                HotRect::new(300.0, 400.0, 40.0, 10.0)
            ],
            "底座（button_id = -1）不该进命中列表"
        );

        // 与状态机联动：落在第 1 个按钮上 → f 图
        let mut pc = PointerCursor::with_hot(rects);
        pc.update(110.0, 205.0);
        assert_eq!(pc.state().art(), 1);
        pc.update(5.0, 5.0);
        assert_eq!(pc.state().art(), 0);
    }

    /// 尺寸未知（`(0, 0)`）的贴图产出不可见 quad，因此也不会成为悬停目标。
    #[test]
    fn unknown_texture_size_yields_no_hot_rect() {
        let rat = synthetic_rat(&[(1, 100, 200)]);
        let mut table = TextureTable::new();
        table.insert("pqbtn.t32", 0, 0);
        assert!(button_hot_rects(&rat, &table, 0).is_empty());
    }
}
