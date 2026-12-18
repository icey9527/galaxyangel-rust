//! 「最小 `.rat` 场景模式」的公共舞台：加载 / 绘制 / 推进 / 按钮 / 窗口壳。
//!
//! 这是 `gameover` / `chaptertitle` / `menu` / `eyecatch` / `param` 五个模式的
//! **共用底座**。五个模式的原版对象分别是 24 / 28 / 28 / 32 / 32 字节
//! （`sub_405C70` 各 `case` 里 `push <size>` 的立即数，见
//! `docs/re_map/10-游戏模式总表.md`），构造函数本身只做「装 vtable + 清指针」
//! （`0x40E550` / `0x40C1D0` / `0x412740` / `0x40DF40` / `0x413510`），
//! 真正的行为全在 vtable 的 `[1]`(Init) / `[3]`(Update) / `[13]`(OnKeyDown) /
//! `[16]`(OnLButtonDown) / `[26]`(OnMsg) 里。
//!
//! 所以五个模式的差异**只有策略**，舞台完全相同：
//!
//! | 步骤 | 原版 | 本模块 |
//! |---|---|---|
//! | 读 `.rat` + 上传贴图 | `CGMan::Init` / `OpenGObj` | [`RatStage::load`] |
//! | 每帧推进 | `sub_494D2C` 毫秒累加器 | [`RatStage::advance`] |
//! | 合成绘制列表 | `CGMan` 内部 | [`RatStage::sprites`] |
//! | 按钮命中 | `CGMan::PtCanClick` | [`RatStage::click_at`] |
//! | 事件循环 | `IksApp` 窗口 + `OnMsg` | [`run_mode`] |
//!
//! # 为什么这里自己写一份贴图加载，而不复用 `title::load`
//!
//! 与 [`crate::modes::adv::rat_layer`] 的 `load_texture` 是**同一个理由**：
//! `title::load::LoadedScene` 与它的一批辅助函数是 `pub(super)`，跨模块拿不到；
//! 而 `title` 在本轮的实施范围里是**只读**的（任务书明确「不要动 `adv` /
//! `title` / `slg`」）。
//!
//! 所以这里把「容器 → 头 → 像素 → 上传」那 5 步重写一遍。`adv` 那边先例在前，
//! 代价（约 60 行重复）换来的是**不去改别人的可见性**。要说重复了什么：
//! 重复的是「读字节 + 解头 + 解像素 + 上传」的**编排**；`.rat` / `.t32` / `.prm`
//! 的格式解析仍然全部在 `fmt-rat` / `fmt-image` 里，一行都没有重写。
//!
//! # 为什么舞台是「多层」而不是「一层」
//!
//! `param` 的 `Init`（`0x413680`）会开**两个** GObj：
//!
//! ```text
//! 0x413928  OpenGObj(PATH + BASE)   → [this+20]   实测 = psscr00.rat
//! 0x4139B7  OpenGObj(PATH + BASE2)  → [this+24]   实测 = psscr01.rat
//! ```
//!
//! 两张 `.rat` 的 priority 分别是 49426 / 49745，所以后者盖前者 —— 按
//! `OpenGObj` 的调用顺序画就是对的。与其给 `param` 单开一条特例路径，
//! 不如让舞台天生支持「一组层」，单场景模式就传 1 个元素。
//!
//! # 本模块不处理 `.tan`
//!
//! 实测这 5 张场景的贴图清单里**一张 `.tan` 都没有**（`pneff00.prm` /
//! `pkeff00.prm` / `pqeff00.prm` / `peeff00.prm` 那一族全是 `.prm`）。所以
//! `.tan` 在这里按「不是贴图」占位成 0 面积，而不是抄一份
//! `title::load::load_tan_anim`（那是 60 行 TAN 时间轴代码，抄过来也没有
//! 调用者）。将来真有 `.tan` 场景进来时，表现是「那张图不显示」，
//! 不是画错位置 —— 可以接受的退化，而且不会静默错。

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw, TextureId, SCREEN_HEIGHT, SCREEN_WIDTH};
use rt_rat_scene::{
    collect_textures, plan_frame, plan_frame_with_prm, PrmTable, RatButtonManager, TextureTable,
    NOTIFY_MASK,
};

use crate::assets_source::Assets;

// ---------------------------------------------------------------------------
// 舞台
// ---------------------------------------------------------------------------

/// 一层已加载的 `.rat`：描述表 + 贴图表 + GPU 句柄 + 自己的 tick。
struct Layer {
    /// 容器内条目名（`pnscr00.rat`），日志用。
    entry: String,
    rat: fmt_rat::Rat,
    table: TextureTable,
    /// 与 [`collect_textures`] 同下标：GPU 句柄。没上传的是 `None`。
    ids: Vec<Option<TextureId>>,
    /// 与 `ids` 同下标：是否加法混合（`Header::is_additive`）。
    additive: Vec<bool>,
    /// `.prm` 全屏实色图元表（几何 + 混合位；颜色每帧跟 `.rat` 关键帧走）。
    ///
    /// 与 [`crate::modes::title::load::LoadedScene::prm`] 同一个类型、同一个理由：
    /// `.prm` 没有像素数据，不能解成「1×1 常量色贴图」—— 那样淡入淡出的黑场
    /// 永远是同一个颜色（`docs/98` §3）。
    prm: PrmTable,
    tick: u32,
    /// 毫秒累加器的余数（原版 `CGRatObj +0xA8`）。
    remainder_ms: u32,
}

impl Layer {
    fn sprites(&self) -> Vec<SpriteDraw> {
        let plan = plan_frame_with_prm(&self.rat, self.tick, &self.table, &self.prm);
        let mut out = Vec::with_capacity(plan.quads.len());
        for quad in plan.visible_quads() {
            // `.prm` 分支必须在查 `ids` 之前：它没有贴图句柄（见 `docs/98` §3）
            if let Some(fill) = quad.solid {
                let [_, r, g, b] = quad.argb().to_be_bytes();
                out.push(
                    SpriteDraw::solid(
                        quad.dest.x as f32,
                        quad.dest.y as f32,
                        (quad.dest.w as f32, quad.dest.h as f32),
                        [r, g, b, quad.alpha],
                    )
                    .with_additive(fill.additive),
                );
                continue;
            }
            let Some(Some(id)) = self.ids.get(quad.texture) else {
                continue;
            };
            let add = self.additive.get(quad.texture).copied().unwrap_or(false);
            out.push(SpriteDraw {
                size: Some((quad.dest.w as f32, quad.dest.h as f32)),
                ..SpriteDraw::new(*id, quad.dest.x as f32, quad.dest.y as f32)
                    .with_alpha(quad.alpha)
                    .with_additive(add)
            });
        }
        out
    }

    fn advance(&mut self, delta_ms: u32) {
        let Some(per_frame) = self.rat.millis_per_frame() else {
            // fps == 0 的畸形数据：`1000/0` 在原版是除零。这里不推进，也不 panic
            return;
        };
        if per_frame == 0 {
            return;
        }
        self.remainder_ms = self.remainder_ms.saturating_add(delta_ms);
        let ticks = self.remainder_ms / per_frame;
        if ticks == 0 {
            return;
        }
        self.remainder_ms -= ticks * per_frame;
        let end = self.rat.end_tick();
        self.tick = self.tick.saturating_add(ticks).min(end);
    }
}

/// 一个模式的画面舞台：一层或多层 `.rat` + 一份按钮管理器。
///
/// 按钮管理器是**一份**而不是每层一份：原版每个场景只有一个 `CGMan`，
/// 所有 `OpenGObj` 开的对象都注册进同一个 `CGRatBtnMgr`，
/// `PtCanClick` 也是在整个 `CGMan` 的逆绘制序上做命中（`0x62093E10`）。
pub(crate) struct RatStage {
    layers: Vec<Layer>,
    buttons: RatButtonManager,
    /// Ctrl 是否按住（对应原版 `GetAsyncKeyState(17)` 的轮询结果）。
    ctrl_held: bool,
}

impl RatStage {
    /// 从容器读一组 `.rat`、上传全部贴图，得到可以开始播的舞台。
    ///
    /// 顺序即绘制顺序（后者盖前者），与原版 `OpenGObj` 的调用顺序一致。
    ///
    /// `exclusive` 对应 `CGMan::SetRatExclusiveMode(cman, obj, 1)`：实测只有
    /// `menu`（`0x412840`）与 `gameover`（`0x40E5F0`）调了它，
    /// `chaptertitle` / `eyecatch` / `param` 都没调，所以由调用方给。
    pub(crate) fn load(
        entries: &[&str],
        exclusive: bool,
        renderer: &mut Renderer,
    ) -> Result<Self, String> {
        let assets = Assets::open_default().map_err(|e| format!("资源入口不可用（{e}）"))?;
        Self::load_with_assets(&assets, entries, exclusive, renderer)
    }

    /// 同 [`load`](Self::load)，但复用调用方已打开的 [`Assets`]。
    pub(crate) fn load_with_assets(
        assets: &Assets,
        entries: &[&str],
        exclusive: bool,
        renderer: &mut Renderer,
    ) -> Result<Self, String> {
        if entries.is_empty() {
            return Err("舞台至少要有一层 .rat".to_owned());
        }
        let mut layers = Vec::with_capacity(entries.len());
        let mut buttons: Option<RatButtonManager> = None;
        for entry in entries {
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
            // `.prm` 先建表：它不是贴图，几何与混合位来自文件本身
            // （名字后缀只认一处：`crate::modes::collect_prms`）
            let (prm, _priorities) = crate::modes::collect_prms(assets, &names);
            for name in &names {
                match decode_texture(assets, name) {
                    // 尺寸以**贴图自己的头**为准：`plan_frame` 的 dest.w/h 是
                    // 「贴图宽高 × stretch%」，填错了位置就全错。
                    // docs/152 / docs/165：priority 同样来自贴图头 `+0x08`
                    // （原版 `CGTexObj::Load` 把它写进 `CGObj+0x0C`），必须用
                    // `insert_with_priority` 登记，`plan_frame_with_prm` 才会按
                    // 头 priority 稳定升序输出（与原版子 CGMan 树序一致）。
                    Ok(Some((w, h, add, prio, surface))) => {
                        table.insert_with_priority(name, w, h, prio);
                        ids.push(Some(renderer.upload(&surface)));
                        additive.push(add);
                    }
                    // 本来就不是贴图（`.tan` / 未知扩展名）：占位成 0 面积，
                    // `plan_frame` 会把它标成不可见。**不往 ids 里塞假句柄。**
                    // `.prm` 的 priority 由 `PrmTable::insert` 自动登记（文件头 aux），
                    // 与这里的贴图主键走同一个共享排序（docs/152 §3.2）。
                    Ok(None) => {
                        table.insert(name, 0, 0);
                        ids.push(None);
                        additive.push(false);
                    }
                    // 名字查不到 / 贴图坏了：同样占位，但把原因打出来
                    Err(why) => {
                        println!("    {name}: {why}");
                        table.insert(name, 0, 0);
                        ids.push(None);
                        additive.push(false);
                    }
                }
            }

            // 按钮在第一层上建，后续层往里**追加**（同一个 CGMan 语义）
            match buttons.as_mut() {
                None => buttons = Some(RatButtonManager::from_rat(&rat)),
                Some(mgr) => {
                    for (idx, obj) in rat.objects().iter().enumerate() {
                        if obj.button_id >= 0 {
                            mgr.register_button(
                                obj.button_id,
                                obj.name.clone(),
                                idx,
                                obj.state & NOTIFY_MASK,
                            );
                        }
                    }
                }
            }

            layers.push(Layer {
                entry: entry.to_string(),
                rat,
                table,
                ids,
                additive,
                prm,
                tick: 0,
                remainder_ms: 0,
            });
        }

        let mut buttons = buttons.expect("entries 非空时至少建了一层");
        buttons.set_exclusive_mode(exclusive);

        Ok(Self {
            layers,
            buttons,
            ctrl_held: false,
        })
    }

    /// 第一层的条目名（日志用）。
    pub(crate) fn name(&self) -> &str {
        &self.layers[0].entry
    }

    /// 第一层的当前 tick。
    pub(crate) fn tick(&self) -> u32 {
        self.layers[0].tick
    }

    /// 第一层的终帧 tick（`fade_out`，为 0 时兜底 `frame - 1`）。
    pub(crate) fn end_tick(&self) -> u32 {
        self.layers[0].rat.end_tick()
    }

    /// 第一层的淡入结束 tick（`fade_in`）。
    ///
    /// 实测语义就是「入场动画什么时候完成」：`chaptertitle` 的
    /// `OnMsg`（`0x40C590`）在收到 `0x4845 RAT_EFFECT_FINISHED` 时才
    /// 置 `flags |= 1`（=「可以接受输入」），而那个消息是 `OpenGObj(..., 1)`
    /// 请求的入场效果放的。我们拿 `fade_in` 当这个时刻 ——
    /// 它是**数据里写着**的入场时长，不是猜的。
    pub(crate) fn fade_in(&self) -> u32 {
        u32::from(self.layers[0].rat.fade_in)
    }

    /// 第一层的对象数（日志/测试用）。
    pub(crate) fn num_objects(&self) -> usize {
        self.layers[0].rat.num_objects()
    }

    /// 全部层里成功上传的贴图张数（日志用）。
    pub(crate) fn uploaded_count(&self) -> usize {
        self.layers
            .iter()
            .map(|l| l.ids.iter().filter(|i| i.is_some()).count())
            .sum()
    }

    /// Ctrl 是否按住。
    pub(crate) const fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    /// 测试用：直接设置 Ctrl 状态。
    #[cfg(test)]
    pub(crate) fn set_ctrl_held(&mut self, held: bool) {
        self.ctrl_held = held;
    }

    /// 开/关一个按钮（对应 `CGMan::EnableRatButton`，`0x6208A8C0`）。
    ///
    /// 只有 `menu` 用：`0x412840` 按请求 `+12` 的第 0/1/2 位分别开关
    /// 91（读档）/ 92（存档）/ 93（设置）。
    pub(crate) fn enable_button(&mut self, button_id: i32, enable: bool) -> bool {
        self.buttons.enable_button(button_id, enable)
    }

    /// 把当前 tick 算成 `SpriteDraw` 列表（顺序即绘制顺序，后者盖前者）。
    ///
    /// 多层按加载顺序拼接 —— 与原版 `OpenGObj` 的调用顺序一致。
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
        let mut out = Vec::new();
        for layer in &self.layers {
            out.extend(layer.sprites());
        }
        out
    }

    /// 全部层按 `delta_ms` 推进。
    ///
    /// `boost_with_ctrl` = 该模式在 Ctrl 按住时是否把 `dt` 乘 10。
    /// 这是**逐模式不同**的，不能写死在这里：
    ///
    /// | 模式 | Update | Ctrl × 10 |
    /// |---|---|---|
    /// | `gameover` / `menu` | `0x4127F0` | 是 |
    /// | `eyecatch` | `0x40DFF0` | 是 |
    /// | `param` | `0x413630` | 是（但 `flags & 1` 置位后不再加） |
    /// | `chaptertitle` | `0x40C2A0` | **否** |
    ///
    /// # 为什么是毫秒累积而不是「每帧 +1」
    ///
    /// 原版 `CGRatObj_update`（`Iks2DGrp.dll` `0x62094A10`）：
    ///
    /// ```c
    /// v6 = 1000 / fps;                     // 每帧毫秒（fps=60 ⇒ 16）
    /// v7 = deltaMs + this[42];
    /// while (v7 >= v6) { v7 -= v6; ++v9; } // 本帧跨几个 tick
    /// ```
    ///
    /// 直接「每帧 +1」会让速度随实际帧率漂。
    ///
    /// # 钳在 `end_tick()`
    ///
    /// `fade_out` 的语义是「淡出开始 tick」，超过它原版会钳住
    /// （`0x62094B40` 那条 `if (v26 > v25) this[40] = v25`），所以钳住
    /// 是原版行为，不是我们的简化。
    pub(crate) fn advance(&mut self, delta_ms: u32, boost_with_ctrl: bool) {
        let dt = if boost_with_ctrl && self.ctrl_held {
            delta_ms.saturating_mul(10)
        } else {
            delta_ms
        };
        for layer in &mut self.layers {
            layer.advance(dt);
        }
    }

    /// 一次点击：`CGMan::PtCanClick` 逆绘制序命中 → 提交那个按钮。
    ///
    /// 返回被点中的 `buttonID`（原版 `0x4845` / `0x48AB` 消息的 `wParam`）。
    ///
    /// 多层时**从最后一层往前**试（后画的在上面，先被点到）。层内由
    /// [`RatButtonManager::build_click_targets`] 自己按逆绘制序处理。
    pub(crate) fn click_at(&mut self, x: f32, y: f32) -> Option<i32> {
        for layer in self.layers.iter().rev() {
            let plan = plan_frame(&layer.rat, layer.tick, &layer.table);
            if let Some(commit) = self.buttons.click_at(&plan, &layer.rat, x, y, false) {
                return Some(commit.button_id);
            }
        }
        None
    }

    /// 测试用：不碰 GPU 直接拼一个单层舞台。
    ///
    /// [`TextureId`] 只是 `u32` 的 newtype，真句柄只有 [`Renderer`] 能发；
    /// 这里填递增的假句柄。这样 `sprites()` 的几何/透明度/可见性逻辑
    /// 可以完全脱离 GPU 验证 —— 与 `title` 的测试同一套办法。
    #[cfg(test)]
    pub(crate) fn for_test(entry: &str, rat: fmt_rat::Rat, table: TextureTable) -> Self {
        Self::for_test_layers(&[(entry, rat, table)])
    }

    /// 测试用：多层版本。
    #[cfg(test)]
    pub(crate) fn for_test_layers(layers: &[(&str, fmt_rat::Rat, TextureTable)]) -> Self {
        let mut built = Vec::with_capacity(layers.len());
        let mut buttons: Option<RatButtonManager> = None;
        for (entry, rat, table) in layers {
            let tex_count = table.len();
            let ids: Vec<Option<TextureId>> = (0..tex_count)
                .map(|i| Some(TextureId(i as u32 + 1)))
                .collect();
            match buttons.as_mut() {
                None => buttons = Some(RatButtonManager::from_rat(rat)),
                Some(mgr) => {
                    for (idx, obj) in rat.objects().iter().enumerate() {
                        if obj.button_id >= 0 {
                            mgr.register_button(
                                obj.button_id,
                                obj.name.clone(),
                                idx,
                                obj.state & NOTIFY_MASK,
                            );
                        }
                    }
                }
            }
            built.push(Layer {
                entry: entry.to_string(),
                rat: rat.clone(),
                table: table.clone(),
                ids,
                additive: vec![false; tex_count],
                prm: PrmTable::new(),
                tick: 0,
                remainder_ms: 0,
            });
        }
        Self {
            layers: built,
            buttons: buttons.expect("layers 非空"),
            ctrl_held: false,
        }
    }

    /// 测试用：把一份真实的 `.prm` 表挂到第 `layer` 层上（不碰 GPU）。
    ///
    /// 存在的理由：`.prm` 的几何/混合位来自**文件字节**，而 [`Self::for_test`]
    /// 只能给 `.rat` 与贴图表。要验证「颜色跟关键帧走」，必须让真实解析出来的
    /// 表进到链条里，否则测的只是「空表时 .prm 不可见」。
    #[cfg(test)]
    pub(crate) fn set_prm_for_test(&mut self, layer: usize, prm: PrmTable) {
        self.layers[layer].prm = prm;
    }
}

// ---------------------------------------------------------------------------
// 贴图解码
// ---------------------------------------------------------------------------

/// 解一张贴图。`Ok(None)` = 本来就不是贴图（`.prm` / `.tan`），`Err` = 真错误。
///
/// 成功时返回 `(宽, 高, 加法混合位, 资源头 priority, 像素)`：priority 是贴图头
/// `+0x08`（`fmt_image::Header::priority`），调用方用 `TextureTable::insert_with_priority`
/// 登记它（docs/152；原版 `CGTexObj::Load` 写 `CGObj+0x0C`，子 `CGMan` 按它树序绘制）。
///
/// `.prm` **不是贴图**：它是 `CPRMObj`（72 字节，`Iks2DGrp.dll` `0x62091970`），
/// 只有顶点 + 混合位，颜色每个 tick 由 `.rat` 关键帧灌进来。所以这里返回 `None`，
/// 几何/混合位在 [`RatStage::load_with_assets`] 里进 [`PrmTable`]（其 `insert` 自动
/// 登记文件头 `aux` 作 priority），颜色每帧由 [`plan_frame_with_prm`] 取（`docs/98` §3）。
///
/// 以前这里解成「1×1 纯色 Surface + 文件里的 640×480」—— 那张图的颜色取自
/// `.rat` **首帧**，一旦上传就固定了，全屏淡入淡出永远不变色（实际症状）。
fn decode_texture(
    assets: &Assets,
    name: &str,
) -> Result<Option<(u32, u32, bool, u32, fmt_image::Surface)>, String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    // `.tan` 是时间轴动画，本模块不处理（见模块文档）；
    // `.prm` 是实色图元，几何/混合位走 `PrmTable`，颜色走关键帧
    if ext == "tan" || ext == "prm" {
        return Ok(None);
    }

    let bytes = assets
        .read_path(name)
        .map_err(|e| format!("容器里找不到它（{e}）"))?;

    let header = fmt_image::Header::parse(&bytes).map_err(|e| format!("头解析失败：{e}"))?;
    let surface = fmt_image::Surface::decode(&bytes).map_err(|e| format!("像素解码失败：{e}"))?;
    Ok(Some((
        header.width,
        header.height,
        header.is_additive(),
        header.priority,
        surface,
    )))
}

// ---------------------------------------------------------------------------
// 路由：把场景请求变成容器内条目名
// ---------------------------------------------------------------------------

/// 按场景请求查出容器内 `.rat` 条目名。
///
/// 这是五个模式**唯一**获取资源名的入口 —— 名字一律来自
/// `ga_base.tbl` / 子表的链路，没有一处写死（见
/// `apps/desktop/tests/no_hardcoded_resources.rs` 的约束）。
///
/// # 为什么错误信息是「给人看的一句话」而不是 `RouteError`
///
/// 调用方全都在 `main` 的一次性入口里，拿到之后只会 `eprintln!` 然后返回
/// 失败退出码。把 `RouteError` 往上抛只会让五个文件各写一遍同样的 `match`。
/// （`RouteError` 自己的 `Display` 已经把「哪张表哪一段哪一键」写清楚了。）
pub(crate) fn resolve_entry(
    request: crate::modes::router::SceneRequest,
    chapter: Option<i64>,
) -> Result<String, String> {
    let path = crate::modes::router::resolve(request, chapter).map_err(|e| e.to_string())?;
    path.entry()
        .map(str::to_owned)
        .ok_or_else(|| format!("路由给出的路径 {} 不是「容器+条目」形态", path))
}

// ---------------------------------------------------------------------------
// 窗口壳
// ---------------------------------------------------------------------------

/// 喂给模式策略的事件。
///
/// 只分两类：原版**输入**（窗口消息 → vtable 槽）与**一帧的时间片**。
///
/// 后者不直接替模式推进动画，而是把 `dt_ms` 交给策略 —— 因为「Ctrl 时
/// `dt × 10`」这件事在四个模式里是**不同**的（见 [`RatStage::advance`]），
/// 写死在壳里就等于替 `chaptertitle` 编了一个原版没有的行为。
#[derive(Debug, Clone, Copy)]
pub(crate) enum StageEvent {
    /// 一个语义输入事件（`rt_gfx::InputEvent`）。
    Input(InputEvent),
    /// 一帧过去，`dt_ms` 是这一帧的墙钟毫秒。
    Frame {
        /// 墙钟毫秒。
        dt_ms: u32,
    },
}

/// 开窗跑一个最小 `.rat` 模式，直到策略给出结论。
///
/// * `entries`：容器内 `.rat` 条目名（由各模式自己经
///   [`router`](crate::modes::router) 解析出来，**不在这里拼名字**）
/// * `policy`：模式策略。收到事件后返回 `Some(结论)` 表示「这个模式的使命
///   完成了，可以关窗」；返回 `None` 表示继续。
///
/// 返回 `Err` 在**开窗失败、加载失败、或用户直接关窗而策略没给结论**时出现。
pub(crate) fn run_mode<O, F>(
    window_title: String,
    entries: Vec<String>,
    exclusive: bool,
    policy: F,
) -> Result<O, String>
where
    O: Copy + 'static,
    F: FnMut(&mut RatStage, StageEvent) -> Option<O> + 'static,
{
    let stage: Rc<RefCell<Option<RatStage>>> = Rc::new(RefCell::new(None));
    let outcome: Rc<Cell<Option<O>>> = Rc::new(Cell::new(None));
    let failure: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    // 策略要同时被两个回调闭包用，而闭包都是 `move` 的 —— 各自 clone 一份 `Rc`
    let policy = Rc::new(RefCell::new(policy));

    let app = App::new(window_title, (SCREEN_WIDTH, SCREEN_HEIGHT))
        // Esc 交给模式自己解释：`menu` 的 Esc 是「关菜单」而不是「退程序」
        // （`0x412D20`），所以不能让它直接关窗。
        .exit_on_escape(false);
    let exiter = app.exit_handle();

    let ready_stage = Rc::clone(&stage);
    let ready_failure = Rc::clone(&failure);
    let ready_exiter = exiter.clone();
    let ready_entries: Vec<String> = entries;

    let input_stage = Rc::clone(&stage);
    let input_outcome = Rc::clone(&outcome);
    let input_policy = Rc::clone(&policy);
    let input_exiter = exiter.clone();

    let frame_stage = Rc::clone(&stage);
    let frame_outcome = Rc::clone(&outcome);
    let frame_policy = Rc::clone(&policy);
    let frame_exiter = exiter.clone();

    let app = app
        .on_ready(Box::new(move |renderer: &mut Renderer| {
            let refs: Vec<&str> = ready_entries.iter().map(String::as_str).collect();
            match RatStage::load(&refs, exclusive, renderer) {
                Ok(s) => {
                    println!(
                        "  已加载 {}：{} 个对象、{} 张贴图、终帧 {}、淡入 {}",
                        s.name(),
                        s.num_objects(),
                        s.uploaded_count(),
                        s.end_tick(),
                        s.fade_in()
                    );
                    let sprites = s.sprites();
                    *ready_stage.borrow_mut() = Some(s);
                    sprites
                }
                Err(why) => {
                    eprintln!("场景加载失败：{why}");
                    *ready_failure.borrow_mut() = Some(why);
                    ready_exiter.request_exit();
                    Vec::new()
                }
            }
        }))
        .on_frame(Box::new(
            move |dt: f32, _renderer: &mut Renderer| -> Vec<SpriteDraw> {
                // `dt` 是**秒**（`rt_gfx::FrameFn`），换成本模式的毫秒整数。
                // 负数 / NaN / 巨大值（窗口刚建好时会出现）一律钳掉，
                // 免得 `as u32` 的饱和转换把一帧变成几十秒。
                let dt_ms = if dt.is_finite() && dt > 0.0 {
                    ((dt * 1000.0) as u32).min(1000)
                } else {
                    0
                };
                let mut slot = frame_stage.borrow_mut();
                let Some(stage) = slot.as_mut() else {
                    return Vec::new();
                };
                if let Some(done) = frame_policy.borrow_mut()(stage, StageEvent::Frame { dt_ms }) {
                    frame_outcome.set(Some(done));
                    frame_exiter.request_exit();
                }
                stage.sprites()
            },
        ))
        .on_input(Box::new(
            move |event: InputEvent, _renderer: &mut Renderer| {
                let mut slot = input_stage.borrow_mut();
                let Some(stage) = slot.as_mut() else {
                    return Vec::new();
                };
                // Ctrl 是**持续态**（`InputEvent::SkipHeld`，见 `rt_gfx::input`），
                // 原版用 `GetAsyncKeyState(17)` 每次 Update 轮询。所以这里把它
                // 记在舞台上，让各模式的 `advance(.., true)` 读到同一个结论。
                if let InputEvent::SkipHeld(held) = event {
                    stage.ctrl_held = held;
                }
                if let Some(done) = input_policy.borrow_mut()(stage, StageEvent::Input(event)) {
                    input_outcome.set(Some(done));
                    input_exiter.request_exit();
                }
                stage.sprites()
            },
        ));

    app.run().map_err(|e| format!("开窗失败：{e}"))?;

    if let Some(why) = failure.borrow_mut().take() {
        return Err(why);
    }
    outcome
        .take()
        .ok_or_else(|| "窗口关闭时这个模式还没有给出结论".to_owned())
}

// ---------------------------------------------------------------------------
// 测试工具
// ---------------------------------------------------------------------------

/// 原版 `0x48AB` 消息（`docs/36-菜单跳转.md`：18603 = 按钮按下）。
///
/// 生产路径不走原始消息号 —— 我们的输入是 `rt_gfx::InputEvent`，
/// 「点到了哪个按钮」是 `RatStage::click_at` 的返回值。保留这个常量是
/// 为了让 `gameover` 的 `OnMsg` 能被逐字对照与单测。
#[cfg(test)]
pub(crate) const MSG_BUTTON_PRESSED: u32 = 0x48AB;

/// 造一张 `names.len()` 对象 × `frame` tick 的合成 `.rat`，全部对象**始终不透明**。
///
/// 手工拼字节，布局见 `fmt_rat` 的解析器：
///
/// ```text
/// "RAT " | fps u16 | state16 u16 | frame u32 | fade_in u16 | fade_out u16
///        | priority u32 | count u32
/// 然后 每对象：32 字节名记录 + 6×i32
/// 再   每对象：owner u32 + keyCount u32 + keyCount × 40 字节 key
/// ```
///
/// 对象沿横轴相距 100 px（`pt_x = i * 100`），各模式的测试据此算出命中点，
/// 这样「点到了哪一个按钮」才是可断言的。
#[cfg(test)]
pub(crate) fn synthetic_rat(
    names: &[&str],
    frame: u32,
    fade_in: u16,
    fade_out: u16,
) -> fmt_rat::Rat {
    synthetic_rat_impl(names, &[], frame, fade_in, fade_out)
}

/// 造一张带按钮对象的合成 `.rat`：第 `button_at` 个对象挂 `button_id`。
///
/// `button_id` 传 `-1` 就是普通对象。`tags` 给出每个对象的 `state` 位
/// （按钮通知标志 `0x1000..0x4000`）。
#[cfg(test)]
pub(crate) fn synthetic_rat_with_buttons(
    names: &[&str],
    buttons: &[(usize, i32, u32)],
    frame: u32,
) -> fmt_rat::Rat {
    synthetic_rat_impl(names, buttons, frame, 1, 0)
}

#[cfg(test)]
fn synthetic_rat_impl(
    names: &[&str],
    buttons: &[(usize, i32, u32)],
    frame: u32,
    fade_in: u16,
    fade_out: u16,
) -> fmt_rat::Rat {
    let mut b = Vec::new();
    b.extend_from_slice(b"RAT ");
    b.extend_from_slice(&60u16.to_le_bytes()); // fps
    b.extend_from_slice(&0u16.to_le_bytes()); // state16
    b.extend_from_slice(&frame.to_le_bytes());
    b.extend_from_slice(&fade_in.to_le_bytes());
    b.extend_from_slice(&fade_out.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes()); // priority
    b.extend_from_slice(&(names.len() as u32).to_le_bytes());

    for (i, name) in names.iter().enumerate() {
        let mut rec = [0u8; 32];
        rec[..name.len()].copy_from_slice(name.as_bytes());
        b.extend_from_slice(&rec);
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
        b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
        let (bid, state) = buttons
            .iter()
            .find(|(at, _, _)| *at == i)
            .map(|(_, id, st)| (*id, 0x3000 | *st))
            .unwrap_or((-1, 0x3000));
        b.extend_from_slice(&state.to_le_bytes());
        b.extend_from_slice(&bid.to_le_bytes());
        // `center_x/center_y` 是**纹理局部坐标**的缩放锚点（见 `fmt_rat::Object`），
        // 不是屏幕位置；屏幕位置在关键帧的 `pt_x/pt_y` 里。留 0 表示不偏移。
        b.extend_from_slice(&0i32.to_le_bytes()); // centerX
        b.extend_from_slice(&0i32.to_le_bytes()); // centerY
    }

    for i in 0..names.len() {
        b.extend_from_slice(&(i as u32).to_le_bytes()); // owner
        b.extend_from_slice(&frame.to_le_bytes()); // keyCount
        for t in 0..frame {
            let mut key = [0u8; 40];
            key[0..4].copy_from_slice(&(t as i32).to_le_bytes()); // pos
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // diffuse A=255
            key[20..24].copy_from_slice(&100i32.to_le_bytes()); // stretchX
            key[24..28].copy_from_slice(&100i32.to_le_bytes()); // stretchY
                                                                // 对象沿横轴相距 100 像素排开，让测试里每个按钮的命中区互不重叠，
                                                                // 「点到了哪一个」才是有意义的断言。
            key[32..36].copy_from_slice(&((i as i32) * 100).to_le_bytes()); // pt_x
            key[36..40].copy_from_slice(&0i32.to_le_bytes()); // pt_y
            b.extend_from_slice(&key);
        }
    }
    fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法")
}

/// docs/165：`--minimal` 公共舞台（`RatStage`）按贴图头 priority 排序的真数据测试。
///
/// `RatStage::load_with_assets` 需要真 `Renderer`（无窗口测试拿不到），所以这里
/// 按生产同形拼表：对真 `.rat` 的每个名字调 `decode_texture`（生产同一个函数）
/// 取 `(w,h,add,priority,surface)` → `TextureTable::insert_with_priority` →
/// `RatStage::for_test`（假句柄 = collect_textures 下标 + 1）。排序发生在共享层
/// `plan_frame_with_prm`，与生产完全同一条路径；「生产确实用了
/// insert_with_priority」由下面的源码护栏钉住。
#[cfg(test)]
mod tests {
    use super::*;

    /// 真贴图头 `+0x08` 的 priority 必须由 `decode_texture` 原样透出，
    /// 尺寸与像素仍来自同一张图。
    #[test]
    fn decode_texture_reports_real_header_priority() {
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        for (name, want) in [
            ("psbase.tbm", 0xC000u32),
            ("pseff04.tbm", 0xC001),
            ("psbtn00.t32", 0xC111),
        ] {
            let raw = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 应可读：{e}"));
            let header = fmt_image::Header::parse(&raw).expect("贴图头可解析");
            let (w, h, _add, prio, surface) = decode_texture(&assets, name)
                .unwrap_or_else(|e| panic!("{name} 应能解码：{e}"))
                .unwrap_or_else(|| panic!("{name} 必须是贴图"));
            assert_eq!(
                prio, header.priority,
                "{name}: decode_texture 必须原样返回 Header::priority"
            );
            assert_eq!(prio, want, "{name}: 真数据头 priority");
            assert_eq!((w, h), (header.width, header.height));
            assert_eq!((surface.width, surface.height), (w, h));
        }
    }

    /// 真 `psscr00.rat`（param 的 BASE，32 个对象全是 T32/TBM）：`RatStage::sprites()`
    /// 的可见次序必须 = 按每个贴图的**资源头 priority** 稳定升序（同值保持数组序），
    /// 而不是旧实现的数组序 / 全 0。
    #[test]
    fn real_psscr00_stage_sprites_follow_texture_header_priority() {
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let raw = assets
            .read_path("psscr00.rat")
            .expect("真容器里应有 psscr00.rat");
        let rat = fmt_rat::Rat::parse(&raw).expect("psscr00.rat 可解析");
        let names = collect_textures(&rat);
        assert_eq!(rat.num_objects(), 32, "psscr00 的 32 个对象全部是贴图");
        // `collect_textures` 按名字去重：32 个对象共享 13 个名字（pseff06×8 等）。
        assert_eq!(names.len(), 13, "32 个对象 → 13 个不同贴图名");

        let mut table = TextureTable::with_capacity(names.len());
        let mut header_priorities: Vec<u32> = Vec::with_capacity(names.len());
        for name in &names {
            let raw = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 应可读：{e}"));
            let header = fmt_image::Header::parse(&raw).expect("贴图头可解析");
            let (w, h, _add, prio, surface) = decode_texture(&assets, name)
                .unwrap_or_else(|e| panic!("{name} 应能解码：{e}"))
                .unwrap_or_else(|| panic!("{name} 必须是贴图"));
            assert_eq!((w, h), (header.width, header.height));
            assert_eq!((surface.width, surface.height), (w, h));
            assert_eq!(prio, header.priority, "{name}: 头 priority");
            header_priorities.push(prio);
            // 与生产 `load_with_assets` 同一行：登记贴图头 priority。
            table.insert_with_priority(name, w, h, prio);
        }
        assert_eq!(header_priorities[names.iter().position(|n| n == "psbase.tbm").unwrap()], 0xC000);
        assert_eq!(header_priorities[names.iter().position(|n| n == "psbtn00.t32").unwrap()], 0xC111);

        let mut stage = RatStage::for_test("psscr00.rat", rat.clone(), table.clone());
        // 推进到静止帧（fade_in = 23；per-frame = 1000/60 = 16ms）。
        for _ in 0..500 {
            if stage.tick() >= stage.fade_in() {
                break;
            }
            stage.advance(16, false);
        }
        assert_eq!(stage.tick(), 23, "psscr00 的 fade_in = 23");
        assert_eq!(stage.fade_in(), 23);

        // 独立期望：直接拿原始字节解析出的 header.priority + 闭包形态（数组序）的
        // 可见集合，按 (priority, source_object) 稳定升序；不经过 TextureTable::priority_of。
        let quads = rt_rat_scene::plan_quads_dual_with_prm(
            &rat,
            stage.tick(),
            stage.tick(),
            |n| table.size_of(n),
            |_| None,
        );
        let mut keyed: Vec<(u32, usize, u32)> = quads
            .iter()
            .filter(|q| q.visible)
            .map(|q| {
                (
                    header_priorities[q.texture],
                    q.source_object,
                    q.texture as u32 + 1, // for_test 的假句柄 = 下标 + 1
                )
            })
            .collect();
        let array_order: Vec<u32> = keyed.iter().map(|(_, _, id)| *id).collect();
        keyed.sort_by_key(|(p, i, _)| (*p, *i));
        let want: Vec<u32> = keyed.iter().map(|(_, _, id)| *id).collect();

        let got: Vec<u32> = stage.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(got, want, "RatStage::sprites() 必须按贴图头 priority 稳定升序");
        assert_eq!(got.len(), array_order.len(), "重排不增不减");
        assert_eq!(got.len(), 20, "psscr00 静止帧可见 20 个");
        assert_ne!(
            got, array_order,
            "真 psscr00 上 priority 序必须不同于数组序（否则测不出修复）"
        );
    }

    /// 源码护栏：生产段（`mod tests` 之前）的贴图分支必须用 `insert_with_priority`，
    /// 不得退回 plain `insert(name, w, h)`（后者不登记 priority → 共享层按 0 → 数组序）。
    #[test]
    fn production_stage_registers_texture_header_priority() {
        let src = include_str!("minimal.rs");
        let cut = src
            .find("\n#[cfg(test)]\nmod tests {")
            .expect("minimal.rs 里应有 tests 模块");
        let prod = &src[..cut];
        assert!(
            prod.contains("table.insert_with_priority(name, w, h, prio);"),
            "生产贴图分支必须用 insert_with_priority 登记贴图头 priority"
        );
        assert!(
            !prod.contains("table.insert(name, w, h);"),
            "生产贴图分支不得退回 plain insert(name, w, h)（docs/152 的旧缺口）"
        );
        assert!(
            prod.contains("header.priority,"),
            "decode_texture 必须把 Header::priority 透出"
        );
    }
}
