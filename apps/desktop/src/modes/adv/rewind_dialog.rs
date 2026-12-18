//! Backlog 回跳确认框（`pdscr04.rat`）的**加载 / 绘制 / 按钮热点**。
//!
//! # 这一层补的是哪个缺口
//!
//! `68b3edd` 只做了回跳的**状态机**（[`super::rewind`]：选中行、弹窗挂着、
//! `110/111/112` 的语义），但**没有把框画出来** —— 玩家单击 Backlog 某一行之后
//! 屏幕上看不到任何东西，只能靠回车/`Esc` 盲操作。本模块补上 `.rat` 叠层。
//!
//! # 照抄的是 [`super::menu::MenuScene`]，不是另起一套
//!
//! 「ADV 里叠一张 `.rat` + 按钮热点 + 命中测试」这件事 `menu.rs` 已经做完且
//! 已被真机截图验证过。本模块与它是**同一条路**：
//!
//! | 环节 | 本模块 | `menu.rs` 对应物 |
//! |---|---|---|
//! | 解析 `.rat` | [`load_dialog`] | `load_menu` |
//! | 贴图上传 | [`load_texture`] | `load_texture` |
//! | `.prm` 实色叠加 | `crate::modes::collect_prms` + [`plan_frame_with_prm`] | 同 |
//! | 每帧四边形 | [`DialogScene::sprites`] | `MenuScene::sprites` |
//! | 按钮命中 | [`DialogScene::hit_test`]（`RatButtonManager`） | `MenuScene::hit_test` |
//! | 入场/退场相位 | [`DialogPhase`] + [`DialogScene::advance`] | `MenuPhase::advance` |
//!
//! **不共享代码**（而是各存一份 `load_texture` / `NON_TEXTURE_EXTENSIONS`）
//! 的理由与 `menu.rs` 里那两条注释相同：`super::rat_layer` 的同名函数是模块私有，
//! 改它的可见性不在本任务写作用域内。两处要同步改的点已在注释里标出。
//!
//! # 资源：为什么走 `router` 而不是写死路径
//!
//! `pdscr04.rat` 是 `dialog.tbl` 的 `DIALOG:go_next`（`docs/97` §5.1），
//! 真实路径要经 `ga_base.tbl → dialog.tbl → .rat` 三层跳。
//! [`router::resolve`] 就是那条链（`--route` 与它共用同一份代码），
//! 这里写死字符串只会让「路由说 `pdscr04`、实际画 `pdscr05`」这种错无从发现。
//!
//! # 弹窗类型仍是**临时复用** `go_next`
//!
//! 见 [`super::rewind`] 的模块文档：原版 6 种弹窗的文字烘在 `.t32` 里，
//! 我方没有动态文本渲染，所以借 `go_next`（语义「要跳过去吗」）。
//! [`super::rewind::REWIND_DIALOG_KIND`] 是唯一写死这个选择的地方，
//! 本模块通过 [`variant_for`] 从它推出 `.rat`，**不再写第二份**。
//!
//! # 入场/退场动画：**照 `MenuScene` 的相位机做的**
//!
//! 不是「先直接显示」的简化版。`pdscr04.rat` 的 `fade_in = 12` / `fade_out = 20`
//! （`tools/probe_rat.py --pak 32 --name pdscr04.rat` 实测），相位机与 `MenuScene`
//! 同构：
//!
//! ```text
//! Entering  t = 0..=12   拉伸 (100,0)→(100,100)，按钮**不可点**（原版 SetEffect(1) 期间禁用鼠标）
//! Ready     t = 12       停驻，可点
//! Exiting   t = 12..=20  收缩 (150,20)→(300,0)，播完自动关掉叠层
//! ```
//!
//! ⚠ 与原版的差异（诚实标注）：原版的 `DIALOG` 是**独立子 `CGMan`**（`sub_40DA30`），
//! 关掉时整个场景被拆掉；我方是叠层，退场动画因此画在**已回跳/仍在 Backlog**
//! 的画面上。视觉结果接近，但生命周期不同 —— 不要拿它推理原版。
//!
//! # 按钮：`pdscr04.rat` 里只有 **110 / 111** 两个按钮对象
//!
//! `docs/97` §5.1 记的三个 ID（`110` 是 / `111` 否 / `112` 备用确认）是
//! **6 张 `pdscrNN.rat` 共用的语义表**，但 `pdscr04.rat` 实测只有两个带
//! `buttonID` 的对象（`obj1 = 110`、`obj2 = 111`，`obj0/obj3` 是底板与文字、
//! `obj4` 是 `pdeff00.prm` 遮罩）。所以**命中测试只能返回 110/111**；
//! `112` 的「也等于是」由 [`super::rewind::RewindState::on_button`] 覆盖
//! （它走 `PendingDialog::resolve` → `decide_button`，与标题弹窗同一份语义）。
//! 这不是缺口，是资源的真实形状 —— 有测试钉住（`dialogs_two_buttons_are_110_111`）。

use std::collections::BTreeMap;

use rt_gfx::{Renderer, SpriteDraw};
use rt_rat_scene::{
    collect_textures, plan_frame, plan_frame_with_prm, FocusChange, PrmTable, RatButtonManager,
    TextureTable, VisualAvailability,
};

use crate::assets_source::Assets;
use crate::modes::router::{self, DialogVariant, SceneRequest};
use crate::modes::title::dialog::{DialogKind, CANCEL_BUTTON, CONFIRM_BUTTONS};

use super::rewind;

/// 不是贴图的扩展名 —— 它们是**特效参数**，`fmt-image` 解不出来。
///
/// 与 [`super::menu`] 里的同名常量是同一份名单（`.prm` / `.tan`，
/// 见 `fmt-rat` 的 `Object::extension` 文档）。
const NON_TEXTURE_EXTENSIONS: [&str; 2] = ["prm", "tan"];

/// 按钮四态变体要额外尝试的后缀（顺序 = `docs/97` §1.1 的 `Focus` / `Locked` / `Blocked`）。
///
/// 与 [`super::menu::BUTTON_VARIANT_SUFFIXES`] 同一份名单 —— 改一处必须改另一处。
const BUTTON_VARIANT_SUFFIXES: [char; 3] = ['f', 'l', 'b'];

/// 回跳确认框认作的按钮 ID（`110` 是 / `111` 否 / `112` 备用确认）。
///
/// 表本身来自 `docs/97` §5.1 与 [`crate::modes::title::dialog`] 的
/// [`CONFIRM_BUTTONS`] / [`CANCEL_BUTTON`] —— **不在这里重新写死 110/111/112**，
/// 否则「弹窗按钮语义」就有了两份真相。
pub(super) const DIALOG_BUTTON_IDS: [i32; 3] = [
    CONFIRM_BUTTONS[0],
    CANCEL_BUTTON,
    CONFIRM_BUTTONS[1],
];

/// `Iks2DGrp!0x62094AAA` 单次 `Update` 最多步进 3 帧（与 `menu::MAX_STEPS_PER_TICK` 同源）。
const MAX_STEPS_PER_TICK: u32 = 3;

/// 这个 `buttonID` 是不是回跳确认框的按钮。
fn is_dialog_button(id: i32) -> bool {
    DIALOG_BUTTON_IDS.contains(&id)
}

/// 弹窗类型 → `router` 的 dialog 变体。
///
/// 两边各有一张表（`DialogKind::table_key` 与 `DialogVariant::ALL` 的键名），
/// 用 **`dialog.tbl` 的键名**对上，而不是靠枚举声明顺序 —— 顺序一改，
/// 后者会让 `go_next` 悄悄变成 `save`。
fn variant_for(kind: DialogKind) -> Option<DialogVariant> {
    DialogVariant::ALL
        .iter()
        .find(|(key, _, _)| *key == kind.table_key())
        .map(|(_, variant, _)| *variant)
}

/// 确认框动画阶段（`SetEffect(1)` 入场 → 停驻 → `SetEffect(2)` 退场）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogPhase {
    /// 入场 `t = 0..=enter_end`（`pdscr04.rat` 为 `0..=12`）。动画期间按钮不可点。
    Entering,
    /// 停驻，响应鼠标点击。
    Ready,
    /// 退场 `t = enter_end..=exit_end`，播完自动把叠层关掉（防重入）。
    Exiting,
}

/// 已加载好、贴图已在 GPU 上的回跳确认框 `.rat`。
struct DialogScene {
    /// 描述表
    rat: fmt_rat::Rat,
    /// 贴图名 → 尺寸
    table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄
    ids: Vec<Option<rt_gfx::TextureId>>,
    /// 与 [`ids`] 同下标：是否启用加法混合（`Header::is_additive`）
    additive: Vec<bool>,
    /// `.prm` 全屏实色图元表（`pdeff00.prm` 压暗 Backlog 的那一层）。
    prm: PrmTable,
    /// 贴图名（小写）→ **绘制优先级**（贴图/图元文件头 `+0x08`）。
    ///
    /// # 为什么这个表必须存在（这是「框被自己的压暗层盖住」的根因）
    ///
    /// 原版 `CGMan` 的对象容器是红黑树，比较器 `sub_6208BC20`（`Iks2DGrp.dll`）
    /// 先比 `obj+0x0C`、再比 `obj+0x2C`、最后比对象指针；渲染循环
    /// `sub_6208DA00` 按**树中序**（= 优先级升序）绘制。而 `obj+0x0C` 的来源是
    /// **资源文件头 `+0x08`**：`.t32`/`.tbm` 走 `CGObj::Open`，`.prm` 走
    /// `CPRMObj::Open`（`0x62091970`，`this->bottom = *(v5+8)`，`this` 是
    /// `tagRECT*` ⇒ `right`=`+0x08`、`bottom`=`+0x0C`）。
    ///
    /// `pdscr04.rat` 的实测值（`_tmp/fix-rewind-visual/prio.py`，直读容器）：
    ///
    /// | 对象 | 文件 | 头 `+0x08` |
    /// |---|---|---|
    /// | obj0 | `pdbase.t32` | `0x0000F001` |
    /// | obj1 | `pdbtn00.t32` | `0x0000F100` |
    /// | obj2 | `pdbtn01.t32` | `0x0000F100` |
    /// | obj3 | `pdmes04.t32` | `0x0000F100` |
    /// | obj4 | `pdeff00.prm` | **`0x0000F000`** |
    ///
    /// ⇒ **压暗层优先级最低，原版最先画它**（垫在底板/按钮/文字**之下**），
    /// 所以「四周压暗、框本身正常」。我方原先按对象数组下标画（obj4 最后），
    /// 于是压暗层盖住了框自己 —— 这正是维护者报的「把弹窗也变暗了」。
    ///
    /// **证据等级：[A] 机器码 + 真实资源双证**（`docs/98` §3.1 有完整机器码表，
    /// `title/state.rs::push_scene_sprites` 是同一方案的已验收先例）。
    priorities: BTreeMap<String, u32>,
    /// 按钮四态变体贴图（`%sf` / `%sl` / `%sb`），键 `(base 名小写, 后缀)`。
    variant_ids: BTreeMap<(String, char), (rt_gfx::TextureId, u32, u32, bool)>,
    /// 本场景**每一次**成功的 `load_texture`（= 一次 `upload_cached`）换来的句柄，按 acquire 顺序。
    ///
    /// docs/163：`ids` / `variant_ids` 是有回填 / 覆盖的查表结构（变体名恰好也是常态名时
    /// 会覆盖 `ids` 里原来的句柄），不能拿来算引用数。释放只认这张表：每个 id 恰好一次。
    owned: Vec<rt_gfx::TextureId>,
    /// 每帧毫秒（`rat.millis_per_frame`），0 时按 16 兜底
    ms_per_frame: u32,
    /// 入场动画停驻 tick（`rat.fade_in` = 12）
    enter_end: u32,
    /// 退场动画结束 tick（`rat.end_tick()`，至少 `enter_end`）
    exit_end: u32,
    /// 当前播放阶段
    phase: DialogPhase,
    /// 当前 tick
    tick: u32,
    /// 毫秒累加余数 —— 与 `.rat` 的 `CGRatObj +0xA8` 同一套算法（见 [`super::rat_layer`]）
    remainder_ms: u32,
    /// 统一 `.rat` 按钮状态机（独占模式 + 四态变体）
    button_mgr: RatButtonManager,
}

impl DialogScene {
    /// 释放已上传到 GPU 的基础贴图与四态变体贴图。
    ///
    /// docs/163：只按 [`Self::owned`] 释放（每次 `upload_cached` 一条）。旧实现分别遍历
    /// `ids` 与 `variant_ids` —— 变体名回填进 `ids` 的同一个句柄会被 `free_texture` 两次，
    /// 常驻缓存下等于把别的持有者的引用 / 缓存自持的那一份也减掉。
    fn release_gpu(&self, renderer: &mut Renderer) {
        for &id in &self.owned {
            renderer.free_texture(id);
        }
    }

    /// 推进 `dt` 秒。返回 `true` 表示退场动画刚播完，宿主应把叠层关掉。
    fn advance(&mut self, dt: f32) -> bool {
        if self.phase == DialogPhase::Ready {
            return false;
        }
        self.remainder_ms += (dt.max(0.0) * 1000.0) as u32;
        let steps = (self.remainder_ms / self.ms_per_frame).min(MAX_STEPS_PER_TICK);
        self.remainder_ms %= self.ms_per_frame;
        if steps == 0 {
            return false;
        }
        match self.phase {
            DialogPhase::Entering => {
                self.tick = (self.tick + steps).min(self.enter_end);
                if self.tick >= self.enter_end {
                    self.phase = DialogPhase::Ready;
                }
                false
            }
            DialogPhase::Ready => false,
            DialogPhase::Exiting => {
                self.tick = (self.tick + steps).min(self.exit_end);
                self.tick >= self.exit_end
            }
        }
    }

    /// 触发退场动画（`SetEffect(2)`）。
    ///
    /// 防重入：已在退场时不重置位置（与 `MenuScene::start_exit` 同一个守卫）。
    fn start_exit(&mut self) {
        if self.phase == DialogPhase::Exiting {
            return;
        }
        self.phase = DialogPhase::Exiting;
        self.tick = self.enter_end;
        self.remainder_ms = 0;
        // ★ docs/167：与 `title::SceneState::begin_modal_fade_out` 同一条原版依据——
        // 对 `pdscr04.rat` 发 `SetEffect(2)`（`sub_40DE20` `0x40DE5F`）后引擎会
        // `sub_62092F60(btnmgr, 0)` → `sub_62093AE0` KillFocus（`0x620947EF`）。
        // 退场淡出第一帧起不再画 `%sf`（本框是 enhancement，但用的是同一张 `.rat`
        // 与同一套按钮状态机，不能比原版对话框多留一段焦点高亮）。
        self.button_mgr.clear_focus();
    }

    /// 把相位机拉回入场第一帧并清掉按钮焦点（docs/159 §4）。
    ///
    /// `request_open`（复用挂着上一轮 `.rat` 的叠层）与 `RewindDialog::reset`
    /// （宿主硬关）共用这一份复位，避免两处各写一半字段。
    fn restart_entrance(&mut self) {
        self.phase = DialogPhase::Entering;
        self.tick = 0;
        self.remainder_ms = 0;
        // 上一轮的 `%sf` 高亮不该留到新框上。
        self.button_mgr.set_focus();
    }

    /// 这一帧要画的精灵。
    ///
    /// `.prm`（`pdeff00.prm`）没有贴图句柄，必须分流出 [`SpriteDraw::solid`]：
    /// 颜色 = 该 tick 关键帧的 `AARRGGBB`，混合位取 `SolidFill.additive`。
    /// `obj4` 的关键帧实测是 `00000000 → 7F000000 → 7F000000 → 00000000`
    /// （`docs/95` §1.3 记的是 `pqeff00.prm` 的同型做法），所以它是**压暗**
    /// 而不是加亮 —— 混合位来自文件本身，不猜。
    fn sprites(&self) -> Vec<SpriteDraw> {
        let plan = plan_frame_with_prm(&self.rat, self.tick, &self.table, &self.prm);
        // 排序键与 `title/state.rs::push_scene_sprites` **完全同一套**：
        // `(优先级, 提交序号, 精灵)` 按升序排 —— 见 [`Self::priorities`] 的文档。
        // 同优先级时按提交顺序（原版次键是 `obj+0x2C`，我方约定用提交顺序，
        // `docs/98` §5 已如实标注这一条是**约定**不是机器码结论）。
        let mut items: Vec<(u32, usize, SpriteDraw)> = Vec::with_capacity(plan.quads.len());
        for quad in plan.visible_quads() {
            let name = self
                .rat
                .objects()
                .get(rt_rat_scene::pixel_source(&self.rat, quad.source_object))
                .map(|o| o.name.to_ascii_lowercase());
            let prio = name
                .and_then(|n| self.priorities.get(&n).copied())
                .unwrap_or(self.rat.priority);
            let seq = items.len();
            if let Some(fill) = quad.solid {
                let [_, r, g, b] = quad.argb().to_be_bytes();
                items.push((
                    prio,
                    seq,
                    SpriteDraw::solid(
                        quad.dest.x as f32,
                        quad.dest.y as f32,
                        (quad.dest.w as f32, quad.dest.h as f32),
                        [r, g, b, quad.alpha],
                    )
                    .with_additive(fill.additive),
                ));
                continue;
            }
            let Some(Some(base_id)) = self.ids.get(quad.texture) else {
                continue;
            };
            let base_add = self.additive.get(quad.texture).copied().unwrap_or(false);
            let (id, w, h, add) = self
                .button_draw(quad)
                .unwrap_or((*base_id, quad.dest.w, quad.dest.h, base_add));
            items.push((
                prio,
                seq,
                SpriteDraw {
                    size: Some((w as f32, h as f32)),
                    ..SpriteDraw::new(id, quad.dest.x as f32, quad.dest.y as f32)
                        .with_alpha(quad.alpha)
                        .with_additive(add)
                },
            ));
        }
        items.sort_by_key(|(prio, seq, _)| (*prio, *seq));
        items.into_iter().map(|(_, _, s)| s).collect()
    }

    /// 这个四边形该用哪张贴图、画多大。返回 `None` = 用常态贴图与 `dest` 原尺寸。
    ///
    /// 判据链与 [`super::menu::MenuScene::button_draw`] 一模一样：
    /// `buttonID < 0` → 常态；否则 `visual_for` 给后缀 → 查变体表。
    /// 尺寸按**同一关键帧的 `stretch%`** 重算（`%sf` 是独立贴图，尺寸可以不同）。
    fn button_draw(
        &self,
        quad: &rt_rat_scene::SceneQuad,
    ) -> Option<(rt_gfx::TextureId, u32, u32, bool)> {
        let obj = self.rat.objects().get(quad.source_object)?;
        if obj.button_id < 0 {
            return None;
        }
        let suffix = self.button_mgr.visual_for(obj.button_id).suffix()?;
        let base_name =
            &self.rat.objects()[rt_rat_scene::pixel_source(&self.rat, quad.source_object)].name;
        if base_name.is_empty() {
            return None;
        }
        let (id, vw, vh, add) = *self
            .variant_ids
            .get(&(base_name.to_ascii_lowercase(), suffix))?;
        let key = self.rat.sample(quad.source_object, self.tick)?;
        let (w, h) = (
            rt_rat_scene::scaled_side(vw, key.stretch_x),
            rt_rat_scene::scaled_side(vh, key.stretch_y),
        );
        Some((id, w, h, add))
    }

    /// 当前这一帧的按钮命中测试（`CGMan::PtCanClick` 的等价物）。
    ///
    /// 用**当前** `tick` 的矩形而不是最终定格帧：玩家点的是他此刻看到的东西。
    fn hit_test(&self, x: f32, y: f32) -> Option<i32> {
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        self.button_mgr.hit_test(&plan, &self.rat, x, y)
    }

    /// 鼠标点击：`down + move + up` 提交命中的按钮 ID（与 `MenuScene::click` 同路）。
    fn click(&mut self, x: f32, y: f32) -> Option<i32> {
        if self.phase == DialogPhase::Entering {
            // 入场期间禁用鼠标点击（`docs/95` §1.3 `sub_62092F60(0)` 的同一条判据）
            return None;
        }
        let plan = plan_frame(&self.rat, self.tick, &self.table);
        self.button_mgr
            .click_at(&plan, &self.rat, x, y, false)
            .map(|c| c.button_id)
    }
}

/// 入场动画的定格 tick：`0..=end_tick` 里「可见四边形最多、总缩放最接近 100%、
/// 并列取最早」的那一帧。
///
/// 与 [`super::menu::rest_tick`] / `crate::modes::title::anim::best_visible_tick`
/// 是**同一条规则**（都拿不到对方的私有函数，所以各存一份）。
/// 规则本身是**启发式**：原版的停帧逻辑未逆向，这里只在 `fade_in == 0` 时兜底。
fn rest_tick(rat: &fmt_rat::Rat, table: &TextureTable) -> u32 {
    let mut best = (0u32, 0usize, i64::MAX);
    for t in 0..=rat.end_tick() {
        let plan = plan_frame(rat, t, table);
        let visible: Vec<&rt_rat_scene::SceneQuad> = plan.visible_quads().collect();
        let count = visible.len();
        if count == 0 {
            continue;
        }
        let deviation: i64 = visible
            .iter()
            .map(|q| match rat.sample(q.source_object, t) {
                Some(k) => {
                    i64::from((k.stretch_x - rt_rat_scene::PERCENT).abs())
                        + i64::from((k.stretch_y - rt_rat_scene::PERCENT).abs())
                }
                None => 0,
            })
            .sum();
        let better = count > best.1 || (count == best.1 && deviation < best.2);
        if better {
            best = (t, count, deviation);
        }
    }
    best.0
}

// ---------------------------------------------------------------------------
// 叠层本身（Open / Pending / Loaded）
// ---------------------------------------------------------------------------

/// 回跳确认框的叠层宿主。
///
/// # 为什么「请求」与「加载」分开
///
/// 触发点在 [`super::AdvScene::handle_backlog_rewind`] —— 那里**只有 `&mut self`，
/// 没有 `Renderer`**，而加载 `.rat` 要上传贴图。所以点击只置
/// [`Self::request_open`]，真正的解析/上传发生在拿到 GPU 的 [`Self::sync`]
/// （由 `AdvScene::build_sprites` 每帧调用一次）。
///
/// 与 [`super::menu::Menu`] 的 `pending_open` / `sync` 是**同一个模式**：
/// 「状态在输入里改，副作用在绘制前做」。
#[derive(Default)]
pub(super) struct RewindDialog {
    /// 叠层**逻辑上开着**（含入场/退场动画期间）。
    open: bool,
    /// 已置位、但还没加载的打开请求。
    pending_open: bool,
    /// 已加载的 `.rat`。`None` = 还没加载，或加载失败，或已在退场后释放。
    scene: Option<DialogScene>,
}

impl RewindDialog {
    pub(super) fn new() -> Self {
        Self::default()
    }

    /// 叠层是否还该被画 / 该吃掉输入。
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// 贴图是否真的在 GPU 上（诊断/测试用）。
    #[cfg(test)]
    fn is_loaded(&self) -> bool {
        self.scene.is_some()
    }

    /// 请求打开（玩家已经弹出确认框）。重复请求无副作用。
    ///
    /// 若上一轮的 `.rat` 还挂着（`sync` 还没来得及释放），直接把相位机复位到
    /// 入场第一帧 —— 否则第二次弹框会**从上一轮退场结束的那一帧**开始，
    /// 看起来像「点了没反应」。
    pub(super) fn request_open(&mut self) {
        self.open = true;
        if let Some(scene) = self.scene.as_mut() {
            scene.restart_entrance();
            return;
        }
        self.pending_open = true;
    }

    /// 关掉（先播退场动画；播完由 [`Self::tick`] 收尾）。
    ///
    /// 幂等：重复调用不会把已经在退场的相位机拉回来。
    pub(super) fn close(&mut self) {
        match self.scene.as_mut() {
            Some(scene) => scene.start_exit(),
            None => {
                // 还没加载（无 GPU / 资源缺）⇒ 没有动画可播，直接关。
                self.open = false;
                self.pending_open = false;
            }
        }
    }

    /// 立刻关掉（不播退场动画）。宿主关闭 Backlog 时用。
    ///
    /// # 重置哪些字段（docs/159 §4）
    ///
    /// 这是 **enhancement**（原版没有 Backlog 回跳确认框）；原版 DIALOG 是父窗口的
    /// 子 `CGMan`（`sub_40DA30`），父 director 销毁时它一起消失 —— 没有「父界面关了、
    /// 子框还自己播退场」的路径。所以 `reset` 定义为**同帧硬关**，并把叠层的全部
    /// 瞬时态复位：
    /// * `open = false` —— [`Self::is_open`] / 宿主 `tick` 保活门立即为假；
    /// * `pending_open = false` —— 尚未加载的打开请求一并取消；
    /// * 已加载的 `DialogScene` 调 [`DialogScene::restart_entrance`]：`phase = Entering`、
    ///   `tick = 0`、`remainder_ms = 0`、`button_mgr.set_focus()` 清掉悬停焦点；
    /// * [`Self::sprites`] 在 `open == false` 时直接返回空 —— 即使调用方在 `sync`
    ///   之前就取精灵，也不会把旧帧再画出来（以前 `sprites()` 不看 `open`）。
    ///
    /// ⚠ **不丢 `scene`**：贴图只能在拿到 `Renderer` 的那一帧释放，
    /// 而这里（`handle` / `close_backlog`）没有 GPU。下一次 [`Self::sync`] 会看到
    /// `!open && scene.is_some()` 并把它们释放掉；进程直接退出时由
    /// [`Self::release_gpu`] 兜底。
    pub(super) fn reset(&mut self) {
        self.open = false;
        self.pending_open = false;
        if let Some(scene) = self.scene.as_mut() {
            scene.restart_entrance();
        }
    }

    /// 释放已上传的贴图（宿主 `release_gpu` / 换场景时用）。
    pub(super) fn release_gpu(&mut self, renderer: &mut Renderer) {
        if let Some(scene) = self.scene.take() {
            scene.release_gpu(renderer);
        }
        self.open = false;
        self.pending_open = false;
    }

    /// 若有待加载 / 该释放的，就现在做。返回 `true` = 状态变了。
    ///
    /// 加载失败**不静默**：打一行原因并把叠层关掉 —— 一个「点了行没反应」的
    /// 确认框比一个「资源缺」的报错难查得多（与 [`super::menu::Menu::sync`] 同理）。
    pub(super) fn sync(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) -> bool {
        // 退场播完（`tick` 已把 `open` 置 false）或宿主 `reset` 之后：
        // **在这里**释放贴图。`tick` 拿不到 `Renderer`，所以释放放在这条唯一
        // 有 GPU 的路径上，避免「关一次框漏 6 张图」。
        if !self.open && self.scene.is_some() {
            if let Some(scene) = self.scene.take() {
                scene.release_gpu(renderer);
            }
            return true;
        }
        if !self.pending_open {
            return false;
        }
        self.pending_open = false;

        let Some(assets) = assets else {
            eprintln!("  [Backlog] 资源入口不可用，回跳确认框无法显示");
            self.open = false;
            return true;
        };

        match load_dialog(assets, renderer) {
            Ok(scene) => {
                println!(
                    "  [Backlog] 回跳确认框 {}：{} 个对象 / 按钮 {:?} / priority {}",
                    rewind::REWIND_DIALOG_KIND.rat_name(),
                    scene.rat.num_objects(),
                    dialog_button_ids(&scene.rat),
                    scene.rat.priority
                );
                self.scene = Some(scene);
            }
            Err(why) => {
                eprintln!("  [Backlog] 回跳确认框加载失败：{why}");
                eprintln!("         框不会出现（回车 / Esc 仍然可用）");
                self.open = false;
            }
        }
        true
    }

    /// 推进入场/退场动画；退场播完时把叠层关掉（贴图在 `sync` 里释放）。
    pub(super) fn tick(&mut self, dt: f32) {
        let exit_done = match self.scene.as_mut() {
            Some(scene) => scene.advance(dt),
            None => false,
        };
        if exit_done {
            self.open = false;
        }
    }

    /// 这一帧的精灵。宿主把它们**追加在最后**（= 压在最上层）。
    pub(super) fn sprites(&self) -> Vec<SpriteDraw> {
        if !self.open {
            // docs/159：`reset()` 之后 `scene` 要到下一次 `sync` 才释放；这里按逻辑
            // 开关挡住，保证「reset 当帧起就不再画」不依赖绘制前一定跑过 `sync`。
            return Vec::new();
        }
        match &self.scene {
            Some(scene) => scene.sprites(),
            None => Vec::new(),
        }
    }

    /// 屏幕点命中了哪个按钮 → `buttonID`。`None` = 没命中任何按钮（点框外）。
    ///
    /// ⚠ 叠层还没加载（无 GPU）时恒 `None`：**绝不能**退化成「点哪里都算确认」。
    /// 那种实现下点屏幕角落也会回跳（`menu.rs` 早先的实机 bug 就是它）。
    pub(super) fn click(&mut self, x: f32, y: f32) -> Option<i32> {
        let scene = self.scene.as_mut()?;
        scene.click(x, y).filter(|id| is_dialog_button(*id))
    }

    /// 指针移动 → 更新按钮悬停焦点（`%sf` 高亮）。
    ///
    /// ★ docs/167：只有叠加层开着、且弹窗处在 `DialogPhase::Ready` 稳态时才更新焦点。
    /// 入场（`SetEffect(1)` 0→12）与退场（`SetEffect(2)` 12→20）期间引擎
    /// `push 0; call 0x62092F60(btnmgr,0)`（`0x62094848` / `0x620947EF`）把焦点清空并
    /// 置 `g_mouse_flags |= 8`，`OnMouseMove` 早退 —— 悬停不得切 `%sf`、不得响悬停音。
    /// 以前这里不看相位：入场淡入时鼠标一划过就亮，退场淡出时旧焦点还跟着淡出。
    pub(super) fn on_pointer_move(&mut self, x: f32, y: f32) -> FocusChange {
        if !self.open {
            return FocusChange::None;
        }
        let Some(scene) = self.scene.as_mut() else {
            return FocusChange::None;
        };
        if scene.phase != DialogPhase::Ready {
            return FocusChange::None;
        }
        let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
        scene
            .button_mgr
            .on_mouse_move_reported(&plan, &scene.rat, x, y, false)
    }

    /// 只装 `.rat` 几何、不上传贴图的叠层（单元测试专用）。
    ///
    /// 为什么测试要这个入口：`AdvScene` 的整合测试（`rewind_tests`）必须能
    /// 「点弹窗按钮的矩形中心」，而那条路径要一个**已加载**的叠层 —— 但单测
    /// 里没有 `Renderer`（真窗口）。所以给一个只建几何、句柄用假 `TextureId`
    /// 的构造，让「点 110 / 111 的命中矩形 ⇒ 确认 / 取消」能端到端被测。
    #[cfg(test)]
    pub(super) fn attach_geometry_for_test(&mut self, assets: &Assets) {
        self.open = true;
        self.pending_open = false;
        self.scene = Some(geometry_only_scene(assets));
    }

    /// 某个按钮**当前帧**命中矩形的中心（单元测试专用）。
    #[cfg(test)]
    pub(super) fn button_center_for_test(&self, button_id: i32) -> Option<(f32, f32)> {
        button_centers(self.scene.as_ref()?).get(&button_id).copied()
    }
}

/// `pdscr04.rat`（或任何被借用的弹窗 `.rat`）里带 `buttonID` 的对象编号。
///
/// 只用于日志与「资源的真实形状」自检 —— 命中测试由 `RatButtonManager` 做，
/// 不经过这个函数。
fn dialog_button_ids(rat: &fmt_rat::Rat) -> Vec<i32> {
    rat.objects()
        .iter()
        .map(|o| o.button_id)
        .filter(|id| *id >= 0)
        .collect()
}

// ---------------------------------------------------------------------------
// 加载
// ---------------------------------------------------------------------------

/// 解析 `dialog.tbl` 里 `REWIND_DIALOG_KIND` 那条的 `.rat` 并把贴图上传。
fn load_dialog(assets: &Assets, renderer: &mut Renderer) -> Result<DialogScene, String> {
    let variant = variant_for(rewind::REWIND_DIALOG_KIND).ok_or_else(|| {
        format!(
            "`{}` 对不上 router 的 dialog 变体表",
            rewind::REWIND_DIALOG_KIND.table_key()
        )
    })?;
    let path = router::resolve(SceneRequest::dialog(variant), None)
        .map_err(|e| format!("路由 Dialog({variant:?}) 失败：{e}"))?;
    let entry = path
        .entry()
        .ok_or_else(|| format!("路由结果不是容器内条目：{path:?}"))?;
    let raw = assets
        .read_path(entry)
        .map_err(|e| format!("读不到 {entry}：{e}"))?;
    let rat = fmt_rat::Rat::parse(&raw).map_err(|e| format!("{entry} 解析失败：{e}"))?;
    if rat.num_objects() == 0 {
        return Err(format!("{entry} 里一个对象都没有"));
    }

    let names = collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    let mut ids = Vec::with_capacity(names.len());
    let mut additive = Vec::with_capacity(names.len());
    // docs/163：每一次成功 `load_texture`（= 一次 `upload_cached`）记一条；释放只认这张表。
    let mut owned: Vec<rt_gfx::TextureId> = Vec::new();
    // `.prm` 先建表：几何/混合位来自文件，颜色每帧由 `.rat` 关键帧驱动。
    // 它顺带给回「`.prm` 名 → 文件头 `+0x08`」——那**就是**绘制优先级
    // （`CPRMObj::Open` 把它赋给 `CGObj+0x0C`，见 [`DialogScene::priorities`]）。
    let (prm, mut priorities) = crate::modes::collect_prms(assets, &names);
    for name in &names {
        match load_texture(assets, renderer, name) {
            Ok(Some((w, h, id, add, prio))) => {
                owned.push(id);
                table.insert(name, w, h);
                ids.push(Some(id));
                additive.push(add);
                priorities.insert(name.to_ascii_lowercase(), prio);
            }
            Ok(None) | Err(_) => {
                table.insert(name, 0, 0);
                ids.push(None);
                additive.push(false);
            }
        }
    }

    // 按钮四态变体贴图（`%sf` / `%sl` / `%sb`）：与 `menu.rs` 完全同一套判据。
    // 容器里没有的变体静默跳过（原版 `OpenGObj` 返回 NULL 时也只降级）。
    let mut variant_ids: BTreeMap<(String, char), (rt_gfx::TextureId, u32, u32, bool)> =
        BTreeMap::new();
    for index in 0..rat.num_objects() {
        if rat.objects()[index].button_id < 0 {
            continue;
        }
        let base_name = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
            .name
            .clone();
        if base_name.is_empty() {
            continue;
        }
        for suffix in BUTTON_VARIANT_SUFFIXES {
            let Some(variant_name) = rt_rat_scene::variant_name(&base_name, suffix) else {
                continue;
            };
            if let Ok(Some((w, h, id, add, _prio))) = load_texture(assets, renderer, &variant_name)
            {
                owned.push(id);
                let slot = table.insert(&variant_name, w, h);
                if slot == ids.len() {
                    ids.push(Some(id));
                    additive.push(add);
                } else {
                    if let Some(entry) = ids.get_mut(slot) {
                        *entry = Some(id);
                    }
                    if let Some(entry) = additive.get_mut(slot) {
                        *entry = add;
                    }
                }
                variant_ids.insert((base_name.to_ascii_lowercase(), suffix), (id, w, h, add));
            }
        }
    }

    let mut button_mgr = RatButtonManager::from_rat_filtered(&rat, |o| is_dialog_button(o.button_id));
    button_mgr.set_exclusive_mode(true);
    button_mgr.set_focus();
    for index in 0..rat.num_objects() {
        let obj = &rat.objects()[index];
        if obj.button_id < 0 {
            continue;
        }
        let base_name = rat.objects()[rt_rat_scene::pixel_source(&rat, index)]
            .name
            .to_ascii_lowercase();
        let has = |suffix: char| variant_ids.contains_key(&(base_name.clone(), suffix));
        button_mgr.set_available_visuals(
            obj.button_id,
            VisualAvailability {
                focus: has('f'),
                lock: has('l'),
                block: has('b'),
            },
        );
    }

    let enter_end = if rat.fade_in > 0 {
        u32::from(rat.fade_in)
    } else {
        rest_tick(&rat, &table)
    };
    let exit_end = rat.end_tick().max(enter_end);

    Ok(DialogScene {
        enter_end,
        exit_end,
        phase: DialogPhase::Entering,
        ms_per_frame: rat.millis_per_frame().unwrap_or(16).max(1),
        tick: 0,
        remainder_ms: 0,
        rat,
        table,
        ids,
        owned,
        additive,
        prm,
        priorities,
        variant_ids,
        button_mgr,
    })
}

/// 按名字取一张贴图、解码、上传。`Ok(None)` = 本来就不是贴图（不是错误）。
///
/// 与 [`super::menu::load_texture`] 同一份逻辑（那边是模块私有函数）。
///
/// 返回值最后一项是**文件头 `+0x08`**（= 绘制优先级）。它必须和贴图一起回来：
/// 单独再读一遍文件只为了一个 `u32` 会把「贴图解码失败但优先级读到了」这种
/// 半成功状态制造出来（那时这张图根本画不出来，优先级也没意义）。
fn load_texture(
    assets: &Assets,
    renderer: &mut Renderer,
    name: &str,
) -> Result<Option<(u32, u32, rt_gfx::TextureId, bool, u32)>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if NON_TEXTURE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(None);
    }
    // docs/146：与 `\RatShow` / 暂停菜单共用进程级已解码贴图 LRU（按名字缓存）。
    // 返回的 priority 来自同一缓存项（同一份 Header），不需要为此再读容器。
    // docs/163：GPU 侧走常驻缓存（默认解码选项 → key 就是小写贴图名）；每次成功调用
    // = 调用方拿到 1 份引用，由 `load_dialog` 记进 `DialogScene::owned`、`release_gpu` 恰好还一次。
    let img = crate::tex_cache::decode_image(assets, name)?;
    let id = renderer.upload_cached(name, &img.surface);
    Ok(Some((img.width, img.height, id, img.additive, img.priority)))
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

/// 只装 `.rat` 几何、不上传贴图的场景。
///
/// 命中测试只需要 `plan_frame` 算出的 `dest` 矩形，不需要 GPU。句柄用自增的
/// 假 `TextureId` 顶替（记录号即「第几张图」），于是「提交了哪几张」也能被
/// 精确断言（`menu.rs` 的 `scene_without_gpu` 同法）。
#[cfg(test)]
fn geometry_only_scene(assets: &Assets) -> DialogScene {
    let entry = rewind::REWIND_DIALOG_KIND.rat_name();
    let raw = assets
        .read_path(entry)
        .unwrap_or_else(|e| panic!("{entry} 必须在容器里：{e}"));
    let rat = fmt_rat::Rat::parse(&raw).expect(".rat 必须能解析");
    let names = collect_textures(&rat);
    let mut table = TextureTable::with_capacity(names.len());
    let mut next_handle = 2000u32;
    let mut ids = Vec::with_capacity(names.len());
    let mut additive = Vec::with_capacity(names.len());
    let mut priorities = BTreeMap::new();
    for name in &names {
        let header = assets
            .read_path(name)
            .ok()
            .and_then(|b| fmt_image::Header::parse(&b).ok());
        let size = header
            .as_ref()
            .map(|h| (h.width, h.height))
            .unwrap_or((0, 0));
        table.insert(name, size.0, size.1);
        if size.0 == 0 && size.1 == 0 {
            // `.prm`（不是贴图）：`sprites()` 走 solid 分支，不查 ids
            ids.push(None);
            additive.push(false);
        } else {
            next_handle += 1;
            ids.push(Some(rt_gfx::TextureId(next_handle)));
            additive.push(false);
            if let Some(h) = header {
                priorities.insert(name.to_ascii_lowercase(), h.priority);
            }
        }
    }
    let mut button_mgr = RatButtonManager::from_rat_filtered(&rat, |o| is_dialog_button(o.button_id));
    button_mgr.set_exclusive_mode(true);
    button_mgr.set_focus();
    let enter_end = u32::from(rat.fade_in).max(1);
    let exit_end = rat.end_tick().max(enter_end);
    let (prm, prm_priorities) = crate::modes::collect_prms(assets, &names);
    priorities.extend(prm_priorities);
    DialogScene {
        table,
        ids,
        owned: Vec::new(),
        additive,
        prm,
        priorities,
        variant_ids: BTreeMap::new(),
        ms_per_frame: 16,
        enter_end,
        exit_end,
        // 命中测试要的是**停驻帧**（入场期间按钮本来就不可点）
        phase: DialogPhase::Ready,
        tick: enter_end,
        remainder_ms: 0,
        rat,
        button_mgr,
    }
}

/// 弹窗的按钮几何：`buttonID → 命中矩形中心 (cx, cy)`。
///
/// 直接读 `plan_frame` —— 与 [`DialogScene::hit_test`] 用的是同一份几何，
/// 所以「用弹窗的命中矩形」不是另算一个矩形。
#[cfg(test)]
fn button_centers(scene: &DialogScene) -> BTreeMap<i32, (f32, f32)> {
    let plan = plan_frame(&scene.rat, scene.tick, &scene.table);
    let mut out = BTreeMap::new();
    for quad in plan.visible_quads() {
        let Some(obj) = scene.rat.objects().get(quad.source_object) else {
            continue;
        };
        if obj.button_id < 0 {
            continue;
        }
        let d = quad.dest;
        out.insert(
            obj.button_id,
            (
                d.x as f32 + d.w as f32 / 2.0,
                d.y as f32 + d.h as f32 / 2.0,
            ),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真实资源；没有 `D:\ga` 时整组跳过（与 `menu.rs` 的取向一致）。
    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// 弹窗类型 → 路由变体必须**按 `dialog.tbl` 的键名**对上，不能靠声明顺序。
    ///
    /// 钉住的决策：`REWIND_DIALOG_KIND = DialogKind::GoNext` 是唯一写死弹窗类型
    /// 的地方，`.rat` 名从它经 `router` 推出来。
    ///
    /// 变异：把 `variant_for` 改成按下标（`ALL[kind as usize]`）⇒ 本测试先红
    /// （`Exit` 会推出 `exit` 但 `GoNext` 的键名对不上时也无法察觉），
    /// 且 `dialog_route_is_pdscr04` 会画出 `pdscr00.rat`。
    #[test]
    fn variant_is_matched_by_table_key() {
        for kind in DialogKind::ALL {
            let variant = variant_for(kind).expect("6 种都必须能映射到路由变体");
            let (key, _, id) = DialogVariant::ALL
                .iter()
                .find(|(_, v, _)| *v == variant)
                .expect("变体必须在 ALL 里");
            assert_eq!(*key, kind.table_key(), "{kind:?} 的键名必须与路由表一致");
            assert_eq!(*id, kind.type_id(), "{kind:?} 的 type 号必须一致");
            // 两张表各自都能推出 `.rat` 名（`NN = type - 1`，`docs/97` §5.1）
            assert_eq!(format!("pdscr{:02}.rat", id - 1), kind.rat_name());
        }
    }

    /// `go_next` 的路由必须落到 `pdscr04.rat`（`docs/97` §5.1 的那张表）。
    #[test]
    fn dialog_route_is_pdscr04() {
        let Some(_assets) = real_assets() else {
            return;
        };
        let variant = variant_for(rewind::REWIND_DIALOG_KIND).expect("go_next 必须能路由");
        let path = router::resolve(SceneRequest::dialog(variant), None).expect("路由必须能解析");
        assert_eq!(
            path.entry(),
            Some("pdscr04.rat"),
            "回跳确认框临时复用 go_next ⇒ pdscr04.rat"
        );
    }

    /// `pdscr04.rat` 里只有 **110 / 111** 两个按钮对象。
    ///
    /// 钉住的决策：`112`（备用确认）在语义表里存在（`CONFIRM_BUTTONS`），
    /// 但这张 `.rat` 没有它的矩形 —— 所以**命中测试不可能返回 112**，
    /// `112` 的「也等于是」只能由 `RewindState::on_button` 覆盖。
    /// 这条测试把「资源的真实形状」写死，免得将来有人把
    /// 「点 112 ⇒ 确认」当成「命中测试的职责」去补一个假矩形。
    #[test]
    fn dialogs_two_buttons_are_110_111() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = geometry_only_scene(&assets);
        let mut ids = dialog_button_ids(&scene.rat);
        ids.sort_unstable();
        assert_eq!(ids, vec![110, 111], "pdscr04.rat 只有 110/111 两个按钮对象");
        assert!(
            !ids.contains(&CONFIRM_BUTTONS[1]),
            "112 不在这张 .rat 里（它是语义表里的备用确认，不是矩形）"
        );
        // 语义表仍然是三个 —— 两者是不同层面的东西，不能混。
        assert_eq!(DIALOG_BUTTON_IDS, [110, 111, 112]);
    }

    /// ★ 弹窗打开时精灵列表里**必须有 `pdscr04.rat` 的四边形**（不是空列表）。
    ///
    /// 钉住的决策：这是「玩家单击 Backlog 行之后看不看得到框」的唯一判据。
    /// 之前的缺口就是这里返回空列表（`.rat` 层根本没接）。
    ///
    /// 变异：把 `AdvScene::build_sprites` 里的 `sprites.extend(self.rewind_dialog.sprites())`
    /// 删掉 ⇒ 场景级测试 `dialog_quads_are_drawn_when_open` 变红；
    /// 把 [`DialogScene::sprites`] 改成 `Vec::new()` ⇒ 本条变红。
    #[test]
    fn sprites_contain_the_dialog_quads() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = geometry_only_scene(&assets);
        let sprites = scene.sprites();
        // 停驻帧：底板 + 两个按钮 + 文字 = 4 张图，外加 1 个 `.prm` 实色遮罩。
        assert_eq!(
            sprites.len(),
            5,
            "停驻帧应提交 5 个四边形（4 贴图 + 1 prm 遮罩），实际 {}",
            sprites.len()
        );
        // 两个按钮的贴图都必须在（`pdbtn00.t32` / `pdbtn01.t32`），
        // 且尺寸是 `.rat` 里那张图的真实尺寸 112×37 按 stretch 100% 的结果。
        let centers = button_centers(&scene);
        assert_eq!(centers.len(), 2, "停驻帧必须有两个可点按钮");
        for (id, (cx, cy)) in &centers {
            assert_eq!(
                scene.hit_test(*cx, *cy),
                Some(*id),
                "按钮 {id} 的中心 ({cx},{cy}) 必须命中它自己"
            );
        }
        // `.prm` 遮罩：`t=12` 时 alpha = 0x7F（`00000000 → 7F000000 → 7F000000`），
        // 不是加法混合。漏了它会让框后面**不压暗**（画面看起来"框飘在字上"）。
        //
        // 纯色四边形的最终不透明度是「颜色 A × `SpriteDraw::alpha` / 255」
        // （`rt-gfx/src/window.rs` 的 `solid_alpha` 文档），`.rat` 的 A 走颜色那一半，
        // 所以这里查的是 `solid[3]` 而不是 `alpha` 字段。
        let solids: Vec<_> = sprites.iter().filter(|s| s.solid.is_some()).collect();
        assert_eq!(solids.len(), 1, "`pdeff00.prm` 必须提交一个 640×480 实色四边形");
        assert_eq!(solids[0].size, Some((640.0, 480.0)));
        assert!(
            !solids[0].additive,
            "遮罩是压暗（`state & 0x2 == 0`），不能是加法混合"
        );
        assert_eq!(
            solids[0].solid.expect("纯色四边形必须带颜色")[3],
            0x7F,
            "停驻帧的遮罩 A 必须是 0x7F"
        );
    }

    /// ★ **压暗层必须排在框之前** —— 这是「弹窗被自己的压暗层盖住」的修复点。
    ///
    /// # 维护者症状
    ///
    /// > 退出游戏的背景遮罩是周围变暗、弹窗正常；你这个跳转的把弹窗也变暗了。
    ///
    /// # 原版为什么不会
    ///
    /// `CGMan` 的对象树比较器 `sub_6208BC20` 先比 `obj+0x0C`（= 资源文件头
    /// `+0x08`，见 [`DialogScene::priorities`]），渲染循环 `sub_6208DA00`
    /// 按树中序（优先级升序）画。`pdscr04.rat` / `pdscr00.rat` 两份资源的实测值
    /// 完全一致：`pdeff00.prm` = `0x0000F000`，`pdbase.t32` = `0x0000F001`，
    /// 按钮与文字 = `0x0000F100`。
    ///
    /// ⇒ **压暗层优先级最低 = 最先画 = 垫在底下**，框与文字在它上面 ⇒ 正常不暗。
    /// 我方原先按对象数组下标画（`pdeff00.prm` 是 obj4，最后画）⇒ 压暗层
    /// 盖住框自己。
    ///
    /// 钉住的决策：`sprites()` **按文件头优先级升序排序**，不是按对象下标。
    ///
    /// 变异：把 [`DialogScene::sprites`] 里的 `items.sort_by_key(...)` 删掉 ⇒
    /// 本条变红（solid 落回最后一位）。
    /// 变异：把 `priorities` 换成「按对象下标生成」⇒ 本条变红（数值对不上）。
    #[test]
    fn dim_layer_sorts_before_the_frame() {
        let Some(assets) = real_assets() else {
            return;
        };
        let scene = geometry_only_scene(&assets);

        // ① 优先级来自**文件头 `+0x08`**，逐个对实测值。
        assert_eq!(
            scene.priorities.get("pdeff00.prm").copied(),
            Some(0x0000_F000),
            "`pdeff00.prm` 头 +0x08 实测 0x0000F000（压暗层优先级最低）"
        );
        assert_eq!(
            scene.priorities.get("pdbase.t32").copied(),
            Some(0x0000_F001),
            "`pdbase.t32` 头 +0x08 实测 0x0000F001（底板比压暗层高 1）"
        );
        assert_eq!(
            scene.priorities.get("pdmes04.t32").copied(),
            Some(0x0000_F100),
            "`pdmes04.t32` 头 +0x08 实测 0x0000F100（文字在压暗层之上）"
        );

        // ② 排序结果：实色四边形必须是**第一个**，且框的贴图全在它之后。
        let sprites = scene.sprites();
        let solid_at: Vec<usize> = sprites
            .iter()
            .enumerate()
            .filter(|(_, s)| s.solid.is_some())
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            solid_at,
            vec![0],
            "压暗层（`pdeff00.prm`）必须排在所有框贴图**之前**，实际在 {solid_at:?}"
        );
        assert!(
            sprites.len() > 1 && sprites[1..].iter().all(|s| s.solid.is_none()),
            "压暗层之后必须全是贴图四边形（底板 / 按钮 / 文字）"
        );
    }

    /// ★ 点 110 ⇒ 确认；点 111 ⇒ 取消（用弹窗自己的命中矩形）。
    ///
    /// 钉住的决策：**按钮 → 结论**的映射来自 `docs/97` §5.1 的
    /// `0x0040DDD0`（110/112 = `result 1`，111 = `result 2`），
    /// 这里钉的是「命中测试真的把那一格交给哪个 ID」。
    ///
    /// 变异：把 `is_dialog_button` 的过滤去掉（允许任意 buttonID）⇒ 不影响；
    /// 把 `button_mgr` 的过滤改成 `|_| true` ⇒ 也不会变红（这张 `.rat` 只有两个
    /// 按钮）。真正会让它变红的是**把 110 与 111 的语义对调**（见场景级
    /// `click_110_confirms_and_111_cancels`）。
    #[test]
    fn click_hits_the_button_own_rect() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = geometry_only_scene(&assets);
        let centers = button_centers(&scene);
        for (id, (cx, cy)) in centers {
            assert_eq!(
                scene.click(cx, cy),
                Some(id),
                "点按钮 {id} 的中心必须返回 {id}"
            );
        }
    }

    /// ★ 点框外**不能**误触按钮（框外 = 底板之外的屏幕四角与按钮间隙）。
    ///
    /// 钉住的决策：原版点空白处什么都不发生（`0x4845` 是引擎命中测试之后才发的）。
    /// 变异：把 [`DialogScene::click`] 改成「没有命中就返回 110」⇒ 本条变红。
    #[test]
    fn click_outside_the_frame_hits_nothing() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = geometry_only_scene(&assets);
        for (x, y) in [
            (0.0, 0.0),
            (639.0, 0.0),
            (0.0, 479.0),
            (639.0, 479.0),
            (320.0, 470.0),
        ] {
            assert_eq!(
                scene.click(x, y),
                None,
                "({x},{y}) 在框外，不能命中任何按钮"
            );
        }
    }

    /// 入场动画期间按钮**不可点**（`SetEffect(1)` 期间禁用鼠标）。
    ///
    /// 钉住的决策：照 `MenuScene` 的相位机做，不是「立即可点」的简化版；
    /// `t=0` 时所有对象的 stretch 都是 `(100, 0)`（高度 0），
    /// 这时点任何位置都不该触发。
    ///
    /// 变异：把 [`DialogScene::click`] 里 `DialogPhase::Entering` 的早退删掉 ⇒
    /// 本条**可能**仍绿（矩形高度 0 也点不中）—— 所以这里同时断言相位机本身。
    #[test]
    fn entering_phase_is_not_clickable_and_settles_at_fade_in() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = geometry_only_scene(&assets);
        scene.phase = DialogPhase::Entering;
        scene.tick = 0;
        assert_eq!(scene.click(320.0, 240.0), None, "入场第一帧不可点");

        // 推进到停驻：`fade_in = 12`，每帧 16 ms ⇒ 12 帧 ≈ 192 ms。
        for _ in 0..40 {
            if scene.advance(0.016) {
                break;
            }
            if scene.phase == DialogPhase::Ready {
                break;
            }
        }
        assert_eq!(scene.phase, DialogPhase::Ready, "入场必须停在 Ready");
        assert_eq!(scene.tick, scene.enter_end, "停驻 tick 必须是 fade_in");
        // 到位之后能点。
        let centers = button_centers(&scene);
        let (&id, &(cx, cy)) = centers.iter().next().expect("必须有两个按钮");
        assert_eq!(scene.click(cx, cy), Some(id));
    }

    /// 退场动画播完返回 `true`（宿主据此把叠层关掉）。
    ///
    /// 变异：把 `advance` 的 `Exiting` 分支恒返回 `false` ⇒ 叠层永远不关，
    /// 回跳之后框还压在画面上（本条变红）。
    #[test]
    fn exit_finishes_after_fade_out() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut scene = geometry_only_scene(&assets);
        scene.phase = DialogPhase::Ready;
        scene.tick = scene.enter_end;
        scene.start_exit();
        assert_eq!(scene.phase, DialogPhase::Exiting);
        let mut done = false;
        for _ in 0..100 {
            if scene.advance(0.016) {
                done = true;
                break;
            }
        }
        assert!(done, "退场动画必须在 {} 帧内播完", scene.exit_end);
        assert_eq!(scene.tick, scene.exit_end);
    }

    /// 叠层宿主：请求 → （无 GPU）关掉；`reset` 清干净；重复 `close` 无损。
    #[test]
    fn holder_open_close_reset_without_gpu() {
        let mut dialog = RewindDialog::new();
        assert!(!dialog.is_open());
        dialog.request_open();
        assert!(dialog.is_open(), "请求打开之后逻辑上就是开着的");
        assert!(!dialog.is_loaded(), "还没加载（没有 GPU）");
        dialog.tick(0.016);
        assert!(dialog.is_open(), "没加载时 tick 不该把它关掉");
        dialog.close();
        assert!(!dialog.is_open(), "没加载时 close 直接关（没有动画可播）");
        dialog.close(); // 幂等
        dialog.request_open();
        dialog.reset();
        assert!(!dialog.is_open());
        assert!(dialog.sprites().is_empty());
    }

    /// 点框外 / 没加载时，宿主 `click` 恒 `None`（**不兜底成确认**）。
    #[test]
    fn holder_click_returns_none_without_a_loaded_scene() {
        let mut dialog = RewindDialog::new();
        dialog.request_open();
        assert_eq!(dialog.click(320.0, 240.0), None);
        assert!(dialog.is_open(), "点一下不该把框关掉");
    }

    /// docs/159 §4：`reset()` 是 enhancement 的「宿主关 Backlog → 同帧硬关」。
    /// 它必须把宿主字段（`open`/`pending_open`）与已加载场景的瞬时态一起复位，
    /// 并且 `sprites()` 从 `reset` 当帧起就不再吐出旧帧（不依赖 `sync` 先跑）。
    ///
    /// 变异：删 `reset()` 里的 `scene.restart_entrance()` ⇒ 相位/tick/焦点断言红；
    /// 删 `sprites()` 开头的 `if !self.open` ⇒ 「reset 后立刻为空」断言红。
    #[test]
    fn holder_reset_clears_overlay_state_and_hides_sprites_immediately() {
        let Some(assets) = real_assets() else { return };
        let mut dialog = RewindDialog::new();
        dialog.attach_geometry_for_test(&assets);
        assert!(dialog.is_open());
        assert!(!dialog.sprites().is_empty(), "停驻帧必须提交弹窗精灵");
        // `sprites()` 的 `open` 门控（docs/159）：`reset` 把场景复位到 Entering tick 0 后
        // 本身就可能没有可见四边形（t=0 全透明），所以这里在同一停驻帧上直接翻 `open`
        // 验证门控确实存在、且不依赖 `sync` 先释放场景。
        {
            let raw = dialog
                .scene
                .as_ref()
                .expect("已挂载场景")
                .sprites();
            assert!(!raw.is_empty(), "前提：底层 DialogScene 在停驻帧有可见精灵");
        }
        dialog.open = false;
        assert!(
            dialog.sprites().is_empty(),
            "open==false 时 sprites() 必须挡住旧帧（即使 scene 仍挂着 Ready 帧）"
        );
        dialog.open = true;
        assert!(!dialog.sprites().is_empty(), "恢复 open 后照常出帧");

        // 指针悬停到「是」按钮中心：产生 `%sf` 焦点（下一轮不许残留）。
        let (cx, cy) = dialog
            .button_center_for_test(110)
            .expect("真实 pdscr04.rat 必须有按钮 110 的命中矩形");
        dialog.on_pointer_move(cx, cy);
        assert!(
            dialog
                .scene
                .as_ref()
                .and_then(|s| s.button_mgr.focused_id())
                .is_some(),
            "悬停到按钮中心后应产生焦点（前提）"
        );

        // 退场中途被宿主硬关（例如退场期按右键关 Backlog）。
        dialog.close();
        assert_eq!(
            dialog.scene.as_ref().map(|s| s.phase),
            Some(DialogPhase::Exiting),
            "close() 先起播 SetEffect(2)（前提）"
        );
        assert!(!dialog.sprites().is_empty(), "退场帧仍要画（open 仍为真）");

        dialog.reset();
        assert!(!dialog.is_open(), "reset 后逻辑关闭");
        assert!(!dialog.pending_open, "reset 清掉未加载的打开请求");
        assert!(
            dialog.sprites().is_empty(),
            "reset 当帧起不再提交旧帧精灵（以前 sprites 不看 open，会再画一帧）"
        );
        {
            let scene = dialog
                .scene
                .as_ref()
                .expect("scene 留到下一次 sync 释放（这里没有 Renderer）");
            assert_eq!(scene.phase, DialogPhase::Entering, "相位复位到入场起点");
            assert_eq!(scene.tick, 0, "tick 复位到 0");
            assert_eq!(scene.remainder_ms, 0, "毫秒累加余数复位");
            assert_eq!(
                scene.button_mgr.focused_id(),
                None,
                "上一轮悬停焦点（%sf）必须清掉"
            );
        }

        // 没有 sync 帧插入时直接再打开：复用同一场景，从入场第一帧重新开始。
        dialog.request_open();
        assert!(dialog.is_open());
        let scene = dialog.scene.as_ref().expect("仍挂着上一轮场景");
        assert_eq!(scene.phase, DialogPhase::Entering);
        assert_eq!(scene.tick, 0);
        assert_eq!(scene.remainder_ms, 0);
        assert_eq!(scene.button_mgr.focused_id(), None);
        // 推进到停驻后又能正常显示（没有被 reset 锁死）。
        let mut frames = 0;
        while dialog.scene.as_ref().is_some_and(|s| s.phase == DialogPhase::Entering) {
            dialog.tick(0.016);
            frames += 1;
            assert!(frames < 100, "入场应在有限帧内到达 Ready");
        }
        assert!(dialog.is_open());
        assert_eq!(dialog.scene.as_ref().map(|s| s.phase), Some(DialogPhase::Ready));
        assert!(!dialog.sprites().is_empty(), "重开并播完入场后必须能画");
    }

    /// ★ docs/167：回跳确认框（enhancement，借真 `pdscr04.rat`）的按钮悬停焦点也必须绑定
    /// 弹窗自己的相位：只有 `Ready` 稳态可悬停；`close()` → `start_exit`（对应弹窗的
    /// `SetEffect(2)`）当帧就 KillFocus；入场 `Entering` 与退场 `Exiting` 期间
    /// `on_pointer_move` 都是 no-op（不切焦点、不提交 `%sf`）。
    ///
    /// 变异：删 `DialogScene::start_exit` 里 `self.button_mgr.clear_focus();` ⇒ 退场第一帧
    /// 焦点仍 Some(111)，本条红；删 `RewindDialog::on_pointer_move` 的相位门 ⇒ Entering
    /// / Exiting 期悬停又得到 `Entered(111)`，本条红。
    #[test]
    fn rewind_dialog_hover_focus_is_bound_to_the_dialog_phase() {
        let Some(assets) = real_assets() else {
            return;
        };
        let mut dialog = RewindDialog::new();
        dialog.attach_geometry_for_test(&assets);
        assert_eq!(
            dialog.scene.as_ref().map(|s| s.phase),
            Some(DialogPhase::Ready),
            "前提：几何夹具从停驻帧起步"
        );
        let (cx, cy) = dialog
            .button_center_for_test(111)
            .expect("pdscr04.rat 的「否」111 必须有命中中心");
        assert_eq!(
            dialog.scene.as_ref().unwrap().button_mgr.focused_id(),
            None,
            "Ready 初始无焦点"
        );

        // ① Ready 稳态：悬停「否」切焦点 111。
        let change = dialog.on_pointer_move(cx, cy);
        assert_eq!(change, FocusChange::Entered(111));
        assert_eq!(
            dialog.scene.as_ref().unwrap().button_mgr.focused_id(),
            Some(111)
        );

        // ② close() → start_exit（SetEffect(2) 12→20）：当帧 KillFocus。
        dialog.close();
        assert_eq!(
            dialog.scene.as_ref().map(|s| s.phase),
            Some(DialogPhase::Exiting)
        );
        assert_eq!(
            dialog.scene.as_ref().unwrap().button_mgr.focused_id(),
            None,
            "start_exit 必须清 button_mgr 焦点（SetEffect(2) → KillFocus）"
        );
        // 退场淡出全程：悬停「否」/「是」/空白都不能重新切焦点。
        let mut guard = 0;
        while dialog.is_open() {
            if let Some(scene) = dialog.scene.as_ref() {
                if scene.phase == DialogPhase::Exiting {
                    let t = scene.tick;
                    let change = dialog.on_pointer_move(cx, cy);
                    assert_eq!(change, FocusChange::None, "Exiting t={t}: 悬停必须 no-op");
                    assert_eq!(
                        dialog.scene.as_ref().unwrap().button_mgr.focused_id(),
                        None,
                        "Exiting t={t}: 焦点恒空"
                    );
                }
            }
            dialog.tick(0.016);
            guard += 1;
            assert!(guard < 100, "退场应在有限帧内关闭叠层");
        }
        assert!(!dialog.is_open());

        // ③ 入场 Entering：悬停同样不切焦点。
        dialog.request_open(); // scene 还在（tick 只改 open）→ restart_entrance()
        assert_eq!(
            dialog.scene.as_ref().map(|s| s.phase),
            Some(DialogPhase::Entering)
        );
        let change = dialog.on_pointer_move(cx, cy);
        assert_eq!(change, FocusChange::None, "Entering: 悬停必须 no-op");
        assert_eq!(
            dialog.scene.as_ref().unwrap().button_mgr.focused_id(),
            None,
            "Entering: 焦点恒空（SetEffect(1) → KillFocus）"
        );
    }
}
