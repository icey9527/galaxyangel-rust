//! `\Exit(5)` 的全屏 eyecatch（场景类型 6）——**独立场景**语义。
//!
//! > **2026-12-17：`docs/126-eyecatch过场按钮与等待输入.md` 补齐了本文的按钮 / 等待输入 /
//! > 退场语义。下面「原版是什么」一节已按机器码逐条复核并更正（旧版把 `flags & 1` 说成
//! > 「入场完成」并据此加了自动淡出，是错的：`flags & 1` 只由按钮 108 置位）。**
//!
//! # 原版是什么（逐条机器码，2026-12 复核）
//!
//! | 项 | 地址 | 内容 |
//! |---|---|---|
//! | ctor | `0x40DF40` | vtable `0x4D3C34`，`+0x10/+0x14/+0x18/+0x1C = 0`，`+0x18 = -1` |
//! | `[1]` Init | `0x40E0B0` | 读请求 `+0x0C`（**创建时**载荷 = 章节号，0 兜底成 1，`0x40E2DC`；同时存进 `this+0x1C`，`0x40E3AA`）→ 路由 `EYECATCH` → `OpenGObj(buf, 1)`（`SetEffect(1)`，并 `LoadButtons` 从 `.rat` 的 `buttonID` 建 104..108 五个按钮） |
//! | `[3]` Update | `0x40DFF0` | 开头 `flags &= ~4`（`0x40DFF6`）；`flags & 1` → 清 bit0，且 `req->+0x0C == 1`（= 对话框**确认**的 result，见下）才 `SetEffect(2)`（`0x40E007..0x40E01F`）；`flags & 2` → 清 bit1 并 `Show(obj, 1)`（`0x40E025..0x40E062`）；`dt*1000`，Ctrl 按住 ×10（`0x40E07A` 的 `GetAsyncKeyState(17)` / `test eax, 0x8001` / `lea edi,[edi+edi*4]; shl edi,1`）；`UpdateObjects` |
//! | `[13]` OnKeyDown | `0x412700` | `ret 8` —— **空桩，键盘不推进** |
//! | `[16]` OnLButtonDown | `0x4126F0` | `ret 0xc` —— **空桩**；按钮由 CGMan 按钮管理器命中后发 `0x48AB` |
//! | `[26]` OnMsg | `0x40E420` | `0x48AB`（按钮）：`if (flags & 4) return`（`0x40E43B`）；`this+0x18 = wparam`；switch（`jpt_40E455` @ `0x40E504`）：104→`sub_40B210(12,3,0)`；105→`(13,2,0)`；106→`flags|=2` + `Show(obj,0)` + `(14,2,0)`；107→`(4,3,4)`；108→`flags|=1` + `(4,3,5)`；**默认分支同样 `flags|=4`**（`0x40E4D1`）。`0x4845` 且 `wparam == this+0x14` 且 `!IsShow` → `sub_40E400`：`if (this+0x18 == 108) sub_40B210(1,1,0)` = 回 ADV |
//! | `0x40E400` | 0x40E400 | `cmp [ecx+0x18], 0x6C / jne ret` → `sub_40B210(1,1,0)` |
//!
//! ## 结论：原版**入场后不自动播完**，它在静止帧等按钮
//!
//! `OpenGObj(buf, 1)` = `SetEffect(1)`：effect 播放头 `0 → fade_in` 钳住并冻结
//! （`CGRatObj::Update` = `sub_62094A10`，`0x62094BA6` 段）。到 `fade_in` 后
//! `PostMessage(0x4845)` → `0x40E420` 的 `0x4845` 分支；`IsShow` 为真（对象还在屏上）
//! ⇒ **不会**调 `sub_40E400`，也**不会**动 `flags`。
//!
//! **没有任何「入场完成 → SetEffect(2)」的路径**：`this+0x10` 的 bit0 在整个类里
//! 只有 `0x40E45C`（按钮 **108**）一处写入（`or al,1`）。所以 Update 的
//! `flags & 1` 分支语义是「按过 108 之后，下一 tick 才转淡出」；而且
//! `req->+0x0C == 1` 的 `jne` 跳过了 `SetEffect(2)`。**`req+0x0C` 是父请求帧载荷**：
//! 创建时是章节号（仅 Init 用来拼 `pescrNN.rat`），对话框出栈时 `sub_404B20`
//! 在 `0x404BEA mov dword ptr [eax+0x14], ebx` 把它改写成 dialog 结果
//! （`sub_40DDD0`：110/112 → `1`，111 → `2`）。所以 `== 1` 的含义是「对话框点了是」，
//! **与章节号无关**（docs/131 更正 docs/126 §1.2/§1.3/§3）。
//! 在 `0x4845` 另一处（淡出播完、对象已被 `Show(0)`）才会走 `0x40E400`：
//! 只有「最后按的是 108」才写 `{1,1,0}`（type 1 = ADV）回 ADV。
//! **Ctrl 只把 `dtms` 乘 10**（`0x40E082..0x40E08C`），与 `SetEffect(2)` 无关。
//! 键盘（`[13] = 0x412700`）与原始左键（`[16] = 0x4126F0`）都是空桩。
//!
//! `this+0x10` 位域：bit0 = 按过 108（`0x40E45C`）；bit1 = 106 让 rat `Show(0)`，
//! 等下一 tick 的 `Show(obj,1)`（`0x40E465..0x40E473` / `0x40E025..0x40E062`）；
//! bit2 = 本 tick 已接受过一条 `0x48AB`（`0x40E43B` 拒收同 tick 的第二条，
//! **每 tick 开头 `0x40DFF6 and edx,0xFFFFFFFB` 清掉**）。旧文档「按下后永久拒收」是误读。
//!
//! ## 按钮从哪来（**不是** `peyeNN.tbm` / 独立按钮表）
//!
//! `pescr01..10.rat` 各 8 个对象：obj0..4 = `pebtn01/00/02/03/04.t32`（172×36，
//! `state = 0x3002`，**`buttonID = 104..108`**），obj5 `peline.t32`，obj6 `peyeNN.tbm`
//! （640×480 背景），obj7 `peeff00.prm`（全屏黑场）。原版 `CGRatObj::LoadButtons`
//! （`0x62094460`）→ `CGRatBtnMgr::AddButton`（`0x62092710`）从 `.rat` 对象的 buttonID
//! 建立按钮表（docs/92 §2 Q3/Q4）；**按钮的贴图就是 rat 自己的那 5 个四边形**，
//! 由 `RatScene::sprites()` / `plan_frame_dual_with_prm` 按关键帧画（`fade_in` 时
//! 5 个按钮 alpha 全 FF）。命中由 `RatScene::click_button_at`
//! （`RatButtonManager::from_rat` + `click_at` = `CGMan::PtCanClick` 的移植）给出。
//! 另：入场淡入期间引擎用全局 `g_mouse_flags` bit3 屏蔽所有按钮输入
//! （`CGRatObj::Play` 置位、`CGRatObj::Update` 到稳态清零，docs/92 §2 Q3.1）——
//! 所以本移植只在 `RatScene::is_frozen()`（= fade_in 完成）之后才把点击送进按钮表。
//!
//! # 我方做了什么
//!
//! * **全屏独立场景**：`\Exit(5)` 的请求是 `{type=6, sub=1, stage=1, payload}`；
//!   `sub=1` 在 `0x405C70` 里走「清空并重建节点链表」（旧场景被清理/销毁），
//!   不是 `\Chapter` 的 `sub=2` 压栈。所以这里**不垫 ADV 底图**：`AdvScene::tick`
//!   只推进过场，`AdvScene::sprites` 只返回过场所画的四边形 + 指针。
//! * **停在静止帧等按钮**：`PlayingIn` 到达 `fade_in` 冻结后**不再自动** `SetEffect(2)`。
//!   所有章都如此（第 1 章同样不自动）。`EyecatchScene::busy()` 在静止等待时为 `false`
//!   （宿主 `anim.set(false)`，不空转；有入场/淡出/待处理退场/待重显时为 `true`）。
//! * **点击 → 请求**：`AdvScene::handle` 的 eyecatch 分支把 `InputEvent::Click{x,y}`
//!   交给 [`EyecatchScene::click`] → `RatScene::click_button_at` 得 buttonID →
//!   [`EyecatchOutcome::from_button`] → [`EyecatchOutcome::request`] 存进
//!   `pending_request`；宿主 `AdvSession::take_scene_request()` 取走并走
//!   `OpenAdvOverlay`（与 ADV 暂停菜单的 Load/Save/Config 同一出口）。
//!   106 同时置「下 tick 前隐藏 rat」（原版 `flags|=2` + `Show(0)`）；
//!   108 同时置 `next_requested`（原版 `flags|=1`）；**任何**命中（含 104..108 之外
//!   的 buttonID，原版默认分支）都置 `acted`（`flags|=4`），在 `tick` 开头清掉。
//! * **108 → 退场**：`next_requested` 在 `tick` 里被消费 → `RatScene::start_fade_out()`
//!   （= `SetEffect(2)`）→ 播到 `Show(0)`（`RatScene::is_hidden()`）→ `Phase::Finished`
//!   → `AdvScene::tick` 的 eyecatch 分支 `retire_eyecatch()` + `advance()` 消费
//!   `deferred`（下一章 / 同块后文）。**所有章一致**：`req+0x0C == 1`（= 对话框确认）→
//!   `SetEffect(2)`（`0x40E00A..0x40E01F`）；**取消（111 → result `2`）→ `jne 0x40E025`
//!   跳过淡出**，`flags&1` 在下一 tick 被清掉但不生效，过场留在静止帧等按钮（docs/131）。
//!   宿主侧：`DialogVariant::GoNext` 确认/取消都回到 suspended ADV（`BackToParent`），
//!   但只有确认把结果 `1` 交给本场景（取消交 `2`）——
//!   `AdvSession::on_overlay_dialog_result` → [`EyecatchScene::on_parent_result`]（写回
//!   `req+0x0C` 的等价物）→ 下一 tick 消费 `next_requested` 时按 `dialog_result` 决定
//!   是否淡出。
//! * **时长全部来自 `.rat`**：入场 = `fade_in` tick，淡出 = `(end_tick - fade_in)` tick，
//!   整段 = `end_tick` tick，乘 `1000 / fps`（`fmt_rat::Rat::millis_per_frame`）。
//!   没有任何毫秒常量。
//! * **Ctrl 加速 ×10**：照 `0x40E082` 的 `GetAsyncKeyState(17) & 0x8001` 分支；只加速，
//!   不触发出场（机器码 `0x40E082..0x40E08C` 只改 `edi`）。
//! * **键盘与裸点击**：原版 `[13]`/`[16]` 是空桩 ⇒ 非 `Click` 的输入全部吞掉（不穿透），
//!   点不中按钮的 `Click` 也什么都不做。`PointerMove` 不跟踪悬停（eyecatch 的 rat 只有
//!   `pebtn00..04.t32` 常态贴图，没有 `%sf` 悬停变体；原版 `CGRatObj` 建 `%sf%s` 时
//!   `OpenGObj` 返回 NULL 即回退常态，见 docs/92 §2 Q3.4 / docs/97 §1.3）。
//! * **章节号**：`AdvDriver::var("w098")`。数据侧全库 54 处 `\Exit(5)` 里 44 处在
//!   同一脚本的 `\Exit(5)` 之前显式写 `w098 = 1..10`；另 10 处不写，依赖同一 VM
//!   里上一份脚本留下的值。0 按原版 Init `0x40E2DC` 的 `req->+0x0C == 0 → 1`
//!   兜底（见 [`chapter_for_request`]）。**没有**用字面量章号，也没有另造通道。
//! * **资源名**：一律经路由 `modes::minimal::resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), Some(chapter))`
//!   （`ga_base.tbl [TEX32] EYECATCH` → `EyeCatch.tbl [EYECATCH] EYECATCH` 的模板）。
//!   生产代码里没有任何 `.rat` 文件名。
//! * **未做/局限**：鼠标悬停 `%sf`（无变体贴图，原版也回退常态）；`flags & 2` 分支里的
//!   `req->+0x0C & 8` 重进本章（没有写入者，原版看起来是死分支）；淡出开始后的按钮
//!   （本移植 `PlayingOut/Finished` 不再接受点击）；`this+8` 请求的 `+8` 三态握手字段
//!   未复刻（宿主用 `Option` 表达）。

use rt_gfx::{Renderer, SpriteDraw, TextureId};
use rt_rat_scene::FocusChange;

use super::rat_layer::{self, RatScene};
use crate::assets_source::Assets;
use crate::modes::eyecatch::EyecatchOutcome;
use crate::modes::router::SceneRequest;

/// 过场的生命周期相位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// `SetEffect(1)`：`0 → fade_in`，到线冻结；冻结后停在静止帧**等按钮**（所有章）。
    PlayingIn,
    /// `SetEffect(2)`：`fade_in → fade_out`（108 置 `flags&1`、且 go_next 对话框**确认**
    /// 写回 `req+0x0C == 1` 之后才转段；取消 = 2 不转段，所有章一致，见模块文档 / docs/131）。
    PlayingOut,
    /// 走到 `end_tick()` 被 `Show(0)` 隐藏（原版此时第二个 `0x4845` → `req+8=5` 出栈 / 0x40E400）。
    Finished,
}

/// 场景加载不上时最多等多少帧就放弃，避免永久冻住脚本。
///
/// 正常路径下 `AdvScene::sprites` 在 **同一帧** 就会 `ensure_loaded`，这个上界只在
/// 「窗口被最小化 / 渲染器不可用」这类异常下才用得到。与 `chapter_card` 同一个
/// 保守取舍；**它不是时长常量**（120 帧 ≈ 2 秒只是常规 60fps 下的换算，不参与计时）。
const MAX_FRAMES_WITHOUT_SCENE: u32 = 120;

/// 原版 `0x40E2DC`：`if (!*(req+0x0C)) *(req+0x0C) = 1;`
///
/// 原版兜底发生在 Init 里（请求构造处不兜底）；对照 `modes::eyecatch::windowed_eyecatch`
/// 的同一规则（`resolve_entry` 明确拒绝替调用方编章节号）。
pub(crate) const fn chapter_for_request(raw: i64) -> i64 {
    if raw == 0 {
        1
    } else {
        raw
    }
}

/// 一张全屏 eyecatch（场景类型 6）的运行期状态。
pub(crate) struct EyecatchScene {
    /// 章节号（`w098` 经 0→1 兜底后的值；即原版 Init 读的 `*(req+0x0C)`）。
    chapter: i64,
    /// 路由给出的容器条目名（`EyeCatch.tbl` 的模板填出来的，例如 `pescr03.rat`）。
    entry: String,
    /// 已解析的描述表（**不碰 GPU**，时长全靠它）。
    rat: fmt_rat::Rat,
    /// 已装上 GPU 的 `.rat`。`None` = 还没到绘制帧 / 装失败。
    scene: Option<RatScene>,
    /// 当前相位。
    phase: Phase,
    /// Ctrl 是否按住（原版 `0x40E07A` 每帧轮询 `GetAsyncKeyState(17)`）。
    ctrl_held: bool,
    /// 还没装上 `scene` 的帧数（见 [`MAX_FRAMES_WITHOUT_SCENE`]）。
    frames_without_scene: u32,
    /// 原版 `this+0x10` bit0（`flags & 1`）：按钮 **108** 按过（`0x40E45C or al,1`）。
    ///
    /// 消费点：`tick` 开头（`0x40DFFE..0x40E004`）→ 清 bit0；是否 `SetEffect(2)`
    /// （`0x40E00A..0x40E01F`）还要看 [`Self::dialog_result`]。
    next_requested: bool,
    /// 原版父请求帧 `req+0x0C` 在子场景（对话框）出栈后的值 = dialog result：
    /// `1` = 确认（110/112）、`2` = 取消（111）；`None` = 还没有任何对话框结论写回。
    ///
    /// 写回点：`sub_404B20` `0x404BEA mov dword ptr [eax+0x14], ebx`（新栈顶=父节点，
    /// `+0x14` 即 `req+0x0C`）把 `sub_40DDD0` 写在对话框请求 `+0x0C` 的 result 搬进父请求。
    /// 读点：`0x40E00A cmp dword ptr [eax+0xC], 1`。**不是章节号**（章节另存 `chapter`，
    /// 等价 `this+0x1C`）。
    dialog_result: Option<u32>,
    /// 原版 `this+0x10` bit1（`flags & 2`）：106 让 rat `Show(0)`（`0x40E468..0x40E473`），
    /// 下一次 `tick` 的 `0x40E025..0x40E062` 分支把它清掉并重新 `Show(obj,1)`。
    suppressed: bool,
    /// 原版 `this+0x10` bit2（`flags & 4`）：本 tick 已接受过一条 `0x48AB`。
    ///
    /// `0x40E43B test al,4` 拒收同 tick 的第二条按钮消息；**每个 `tick` 开头
    /// `0x40DFF6 and edx,0xFFFFFFFB` 把它清掉**（只在同一 Update 周期内有效）。
    acted: bool,
    /// 原版 `this+0x18`：最后按下的按钮号（ctor 写 `-1`，`0x40E44A` 写 `wparam`）。
    last_button: i32,
    /// 待宿主取走的场景请求（原版 `sub_40B210` 写到 `app+0x31C` 的四元组）。
    pending_request: Option<SceneRequest>,
}

impl EyecatchScene {
    /// `sub_40DDD0` 写在对话框请求 `+0x0C` 的「取消」结果（按钮 111）。
    const DIALOG_RESULT_CANCELLED: u32 = 2;

    /// 用路由给出的条目名 + 已解析的 `.rat` 造一张过场。
    ///
    /// `.rat` 由调用方解析（它已经有 `Assets`），时长与相位在没有 GPU 的帧里也能算。
    pub(crate) fn new(chapter: i64, entry: String, rat: fmt_rat::Rat) -> Self {
        Self {
            chapter,
            entry,
            rat,
            scene: None,
            phase: Phase::PlayingIn,
            ctrl_held: false,
            frames_without_scene: 0,
            next_requested: false,
            dialog_result: None,
            suppressed: false,
            acted: false,
            last_button: -1,
            pending_request: None,
        }
    }

    /// 章节号（`w098` 兜底后的值；日志/测试用）。
    pub(crate) fn chapter(&self) -> i64 {
        self.chapter
    }

    /// 路由解析出来的条目名（日志/诊断用）。
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    /// 是否已经播完淡出（可以回 ADV）。
    pub(crate) fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// 当前相位（测试用）。
    #[cfg(test)]
    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    /// 原版 `this+0x18`：最后按下的按钮号（ctor 为 `-1`）。
    #[cfg(test)]
    pub(crate) fn last_button(&self) -> i32 {
        self.last_button
    }

    /// 原版 `flags & 4` 的当前值（只在同一 tick 内为真，测试用）。
    #[cfg(test)]
    pub(crate) fn acted(&self) -> bool {
        self.acted
    }

    /// 原版 `flags & 1` 是否还挂着（= 按过 108、下一 tick 要转淡出）。
    #[cfg(test)]
    pub(crate) fn next_requested(&self) -> bool {
        self.next_requested
    }

    /// `RatScene` 是否已经停在 `fade_in` 静止帧（= `flags |= 1` 的等价「入场完成」状态）。
    pub(crate) fn is_at_rest(&self) -> bool {
        self.scene.as_ref().is_some_and(RatScene::is_frozen)
    }

    /// 是否还需要逐帧推进（宿主 `anim.set(adv.busy())` 的输入之一）。
    ///
    /// * 入场还没到 `fade_in` → `true`；
    /// * 停在静止帧等按钮 → **`false`**（不空转 GPU；靠窗口输入唤醒）；
    /// * 按过 108、`next_requested` 还挂着 → `true`（下一 tick 要转淡出）；
    /// * 淡出中 → `true`；隐藏/结束 → `false`；
    /// * 106 让 rat 暂时隐藏、下一 tick 要 `Show(1)` → `true`；
    /// * 贴图还没装上（`scene == None`，异常兜底计时）→ `true`。
    pub(crate) fn busy(&self) -> bool {
        if self.phase == Phase::Finished {
            return false;
        }
        let Some(scene) = self.scene.as_ref() else {
            return true;
        };
        if self.acted || self.next_requested || self.suppressed {
            return true;
        }
        match self.phase {
            Phase::PlayingIn => !scene.is_frozen(),
            Phase::PlayingOut => !scene.is_hidden(),
            Phase::Finished => false,
        }
    }

    /// 记下 Ctrl 是否按住（原版每帧 `GetAsyncKeyState(17)` 的等价物）。
    pub(crate) fn set_skip_held(&mut self, held: bool) {
        self.ctrl_held = held;
    }

    /// 子场景（对话框）出栈时把结果写回父请求帧 `req+0x0C`
    /// （`sub_404B20` `0x404B9D..0x404BEA`：`ebx = 弹栈节点 req+0x0C`，新栈顶 `+0x14 = ebx`）。
    ///
    /// `result` = `sub_40DDD0` 写进对话框自己请求 `+0x0C` 的值：
    /// `1` = 确认（110 / 112，`0x40DDFE..0x40DE0B`），`2` = 取消（111，`0x40DDE9..0x40DDF6`）。
    /// 宿主 `OverlayBackToAdv` 在把 suspended ADV 放回时转交（`title::state::take_overlay_dialog_result`）。
    pub(crate) fn on_parent_result(&mut self, result: u32) {
        self.dialog_result = Some(result);
    }

    /// 父请求帧 `+0x0C` 上最近一次写回的 dialog 结果（测试用）。
    #[cfg(test)]
    pub(crate) fn dialog_result(&self) -> Option<u32> {
        self.dialog_result
    }

    /// `.rat` 的每帧毫秒数（`1000 / fps`）；`fps == 0` 的畸形数据返回 0。
    fn per_frame_ms(&self) -> u32 {
        self.rat.millis_per_frame().unwrap_or(0)
    }

    /// 入场段时长：`fade_in` tick × 每帧毫秒（`SetEffect(1)` 的 `0 → fade_in`）。
    pub(crate) fn entry_ms(&self) -> u32 {
        u32::from(self.rat.fade_in).saturating_mul(self.per_frame_ms())
    }

    /// 淡出段时长：`(end_tick - fade_in)` tick × 每帧毫秒（`SetEffect(2)` 的段长）。
    pub(crate) fn exit_ms(&self) -> u32 {
        self.rat
            .end_tick()
            .saturating_sub(u32::from(self.rat.fade_in))
            .saturating_mul(self.per_frame_ms())
    }

    /// 整段（入场 + 淡出）的时长：`end_tick` tick × 每帧毫秒。
    ///
    /// `end_tick` = `fade_out`（为 0 时 `frame - 1`，见 `fmt_rat::Rat::end_tick`）。
    /// 两个量都来自 `.rat` 文件头（`fps` / `frame` / `fade_out`），**不含毫秒常量**。
    pub(crate) fn total_ms(&self) -> u32 {
        self.rat.end_tick().saturating_mul(self.per_frame_ms())
    }

    /// 推进一帧（`0x40DFF0` + `CGRatObj::Update` 的等价物）。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        if self.phase == Phase::Finished {
            return;
        }
        // ---- `0x40DFF6 and edx, 0xFFFFFFFB`：每个 tick 开头清 `flags & 4` ----
        // 按钮消息的「已接受」标记只在同一个 Update 周期内有效；下一帧重新接受。
        self.acted = false;
        // ---- `0x40DFFE..0x40E004`：`if (flags & 1) { flags &= ~1; ... }` ----
        if self.next_requested {
            self.next_requested = false;
            // `0x40E007..0x40E01F`：`if (*(req+0x0C) == 1) SetEffect(cman, obj, 2,0,0,0)`。
            // `req+0x0C` 是对话框出栈时写回的结果（`0x404BEA` / `sub_40DDD0`）：
            //   Some(1) → 点了是 → SetEffect(2)
            //   Some(2) → 点了否 → `jne 0x40E025` 跳过 → 留在静止帧等按钮（docs/131）
            //   None    → 还没有任何对话框结论写回（108 的请求已交出、对话框还没回来时
            //             只驱动 EyecatchScene 的测试替身会直接 tick 到这里）：保留旧的
            //             「108 → 淡出」行为；生产路径上 108 必经开窗并由宿主写回结果，
            //             见 docs/131 §8「未做 / 局限」。
            let confirmed = self.dialog_result != Some(Self::DIALOG_RESULT_CANCELLED);
            if confirmed && self.phase == Phase::PlayingIn {
                if let Some(scene) = self.scene.as_mut() {
                    scene.start_fade_out();
                    self.phase = Phase::PlayingOut;
                }
            }
        }
        // ---- `0x40E025..0x40E062`：`if (flags & 2) { flags &= ~2; ... Show(obj,1); }` ----
        if self.suppressed {
            self.suppressed = false;
        }
        // fps == 0 的畸形数据：原版会除零；这里**不许**变成永不结束的过场
        // （否则 ADV 被永久冻结 —— 比缺动画更糟）。
        if self.per_frame_ms() == 0 {
            eprintln!(
                "[过场] {} 的 fps 为 0（畸形 .rat），无法播放，直接结束这张过场",
                self.entry
            );
            self.phase = Phase::Finished;
            return;
        }
        // `0x40E07A..0x40E08C`：Ctrl 按住 ⇒ dt × 10（`lea edi,[edi+edi*4]; shl edi,1`）。
        // 只改 dt（`edi`），不触发 SetEffect(2) —— 机器码里这一支没有调用。
        let dt = if self.ctrl_held {
            delta_ms.saturating_mul(10)
        } else {
            delta_ms
        };
        match self.phase {
            Phase::PlayingIn => match self.scene.as_mut() {
                Some(scene) => {
                    scene.advance(dt);
                    // 到 fade_in 冻结（`0x62094BD4` / `loc_62094D00`）后**停在这里等按钮**：
                    // 原版 `flags & 1` 不是入场完成标志（只由 108 置位），这里不自动转段。
                }
                None => {
                    self.frames_without_scene = self.frames_without_scene.saturating_add(1);
                    if self.frames_without_scene > MAX_FRAMES_WITHOUT_SCENE {
                        eprintln!(
                            "[过场] {} 迟迟没装上，放弃这张过场（ADV 继续）",
                            self.entry
                        );
                        self.phase = Phase::Finished;
                    }
                }
            },
            Phase::PlayingOut => match self.scene.as_mut() {
                Some(scene) => {
                    scene.advance(dt);
                    // `0x62094BD4`：淡出段播放头到 `fade_out` ⇒ `Show(0)`（hidden）。
                    if scene.is_hidden() {
                        self.phase = Phase::Finished;
                    }
                }
                None => self.phase = Phase::Finished,
            },
            Phase::Finished => {}
        }
    }

    /// 这一帧的 rat 是否正被 106 的 `Show(0)` 隐藏（原版 `flags & 2` 直到下一 tick）。
    #[cfg(test)]
    pub(crate) fn hidden_by_config(&self) -> bool {
        self.suppressed
    }

    /// 一个 `InputEvent::Click{x,y}`（`AdvScene::handle` 的 eyecatch 分支调）。
    ///
    /// 对应原版：`CGMan::OnLButtonUp` 命中按钮 → `PostMessage(0x48AB, buttonID)`
    /// → `0x40E420`。命中测试完全复用 [`RatScene::click_button_at`]（真实 `.rat`
    /// 的 `buttonID` + 当前帧 plan 的可见四边形，`CGMan::PtCanClick` 的移植）。
    ///
    /// 返回 `Some(outcome)` = 这次点击被按钮接收并产生请求（`pending_request` 同时置位），
    /// `None` = 没命中 / 还在入场 / 本 tick 已拒收过一条 / rat 被 106 隐藏。
    ///
    /// 门禁：
    /// * 只有 `PlayingIn` 且 `RatScene::is_frozen()`（入场淡入完成）才接 —— 原版
    ///   `CGRatObj::Play`/`Update` 的 `g_mouse_flags` bit3 在淡入期间屏蔽全部按钮；
    /// * `acted`（`flags & 4`）：同一 Update 周期内的第二条按钮消息在 `0x40E43B` 被拒；
    /// * `suppressed`（`flags & 2`）：106 已 `Show(obj,0)`，对象不可见 ⇒ `PtCanClick` 不命中。
    pub(crate) fn click(&mut self, x: f32, y: f32) -> Option<EyecatchOutcome> {
        if self.phase != Phase::PlayingIn || self.acted || self.suppressed {
            return None;
        }
        let scene = self.scene.as_mut()?;
        if !scene.is_frozen() {
            // fade_in 还没走完：引擎级按钮输入屏蔽（bit3）。
            return None;
        }
        let button = scene.click_button_at(x, y)?;
        self.on_button(button)
    }

    /// 一条 `0x48AB`（按钮消息）—— `0x40E420` 的 `0x48AB` 分支（命中后调用）。
    ///
    /// ```text
    /// if (flags & 4) return;              ; 0x40E43B 同 tick 只收一条
    /// this+0x18 = wparam;
    /// switch (wparam) {
    ///   104: sub_40B210(12,3,0); break;
    ///   105: sub_40B210(13,2,0); break;
    ///   106: flags |= 2; Show(obj,0); sub_40B210(14,2,0); break;
    ///   107: sub_40B210(4,3,4); break;
    ///   108: flags |= 1; sub_40B210(4,3,5); break;
    ///   default: ;
    /// }
    /// flags |= 4;                         ; 0x40E4D1（默认分支也走这里）
    /// ```
    fn on_button(&mut self, button: i32) -> Option<EyecatchOutcome> {
        // 只在 `click` 通过全部门禁（相位 / fade_in / acted / suppressed）后才会进来；
        // `0x40E43B` 的「同 tick 只收一条」由 `click` 的 `acted` 判断承担。
        self.last_button = button; // 0x40E44A：无条件记下 wparam（含未知按钮）
        let outcome = EyecatchOutcome::from_button(button);
        if let Some(o) = outcome {
            match o {
                EyecatchOutcome::Config => {
                    // 0x40E465..0x40E473：or al,2 → flags；Show(cman, obj, 0)
                    self.suppressed = true;
                }
                EyecatchOutcome::DialogGoNext => {
                    // 0x40E45C：or al,1（下一 tick 的 Update 才消费 → SetEffect(2)）
                    self.next_requested = true;
                }
                EyecatchOutcome::Load
                | EyecatchOutcome::Save
                | EyecatchOutcome::DialogGoTitle => {}
            }
            self.pending_request = Some(o.request());
        }
        self.acted = true; // 0x40E4D1 or al,4（默认分支也置位）
        outcome
    }

    /// 一个 `InputEvent::PointerMove{x,y}`（`AdvScene::handle` 的 eyecatch 分支调）：
    /// 把指针位置交给场景的 [`RatButtonManager`]（原版 `CGMan::OnMouseMove`
    /// `0x6208AD50` → `CGRatBtnMgr::OnMouseMove` `0x62093E10`）→ 命中 `CanFocus` 按钮
    /// 即 `SetFocus`（`0x62093A70`：置 bit1、切 `%sf` 贴图、发 `0x484A(0,0)` 悬停音），
    /// 移到空白即 `KillFocus`（`0x62093AE0`）恢复常态。
    ///
    /// 门禁与 [`Self::click`] 同一道（原版 `g_mouse_flags` / `SetEffect(1)`）：
    /// * 只在 `PlayingIn`、未被 106 `Show(0)` 隐藏、且 `RatScene::is_frozen()`
    ///   （`fade_in` 已到、`0x62094D16 call 0x62092F60(btnmgr, 1)` 已解禁）时接；
    /// * `acted`（同 tick 只收一条 `0x48AB`）**不**挡悬停 —— 它只挡按钮消息；
    /// * 淡出（`SetEffect(2)`）时 `RatScene::start_fade_out` 已 `KillFocus`。
    ///
    /// 返回值是焦点变化：`entered()` 给出新聚焦的按钮 ID（`adv/mod.rs` 据此按
    /// `notify_flags & 0x1000` 播悬停音）。
    pub(crate) fn pointer_move(&mut self, x: f32, y: f32) -> FocusChange {
        if self.phase != Phase::PlayingIn || self.suppressed {
            return FocusChange::None;
        }
        let Some(scene) = self.scene.as_mut() else {
            return FocusChange::None;
        };
        if !scene.is_frozen() {
            // fade_in 还没走完：按钮管理器还没挂回焦点链（`sub_62092F60(btnmgr, 0)`）。
            return FocusChange::None;
        }
        scene.hover_button_at(x, y)
    }

    /// `InputEvent::PointerLeave`：指针离开窗口 ⇒ `KillFocus`（清焦点与 `%sf`）。
    pub(crate) fn pointer_leave(&mut self) {
        if let Some(scene) = self.scene.as_mut() {
            scene.clear_button_focus();
        }
    }

    /// 当前持有焦点的按钮 ID（`g_focus_btn_id` 的本场景部分；无焦点 = `None`）。
    #[cfg(test)]
    pub(crate) fn focused_button(&self) -> Option<i32> {
        self.scene.as_ref().and_then(RatScene::focused_button)
    }

    /// 某个按钮的 `notify_flags`（`state & 0x7000`）：悬停音 `0x1000` 等。
    pub(crate) fn button_notify_flags(&self, button_id: i32) -> u32 {
        self.scene
            .as_ref()
            .and_then(|s| s.button_manager().button(button_id))
            .map(|e| e.notify_flags)
            .unwrap_or(0)
    }

    /// 取走待处理的场景请求（一次性；对应原版 `sub_40B210` 写 `app+0x31C` 后由
    /// `0x404B20` 的 `0x404CAA` 取走并清零）。
    pub(crate) fn take_request(&mut self) -> Option<SceneRequest> {
        self.pending_request.take()
    }

    /// 把 `.rat` 的贴图传上 GPU 并建出 [`RatScene`]（第一帧绘制时调一次）。
    ///
    /// 失败（资源读不到 / 解不开）**不冻脚本**：打一行日志，本过场直接结束。
    pub(crate) fn ensure_loaded(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) {
        if self.scene.is_some() || self.phase == Phase::Finished {
            return;
        }
        let Some(assets) = assets else {
            eprintln!("[过场] 没有资源入口，跳过 {}", self.entry);
            self.phase = Phase::Finished;
            return;
        };
        match rat_layer::scene_from_rat(self.rat.clone(), assets, renderer, &self.entry) {
            Ok(scene) => self.scene = Some(scene),
            Err(why) => {
                eprintln!("[过场] {} 装不上（{why}），跳过这张过场", self.entry);
                self.phase = Phase::Finished;
            }
        }
    }

    /// 这一帧要画的精灵（全屏过场：调用方**不得**垫 ADV 底图）。
    ///
    /// 5 个按钮就是 `RatScene::sprites()` 里 `pebtn00..04.t32` 的四边形（`.rat` 的
    /// obj0..4，见模块文档）；`suppressed`（106 的 `Show(0)`，到下一 tick）时为空。
    ///
    /// # 顺序 = 资源头 priority（`docs/152`；取代 `docs/129` 的 eyecatch 专用分组）
    ///
    /// `pescrNN.rat` 的数组把 5 个按钮（obj0..4）排在**全屏插画（obj6 `peyeNN.tbm`）之前**；
    /// `docs/129` 时共享层按数组序画 ⇒ 插画把按钮整块盖住，于是临时加了
    /// `RatScene::sprites_for_eyecatch()`（全屏不透明最先 → 其余非按钮 → 按钮 → `.prm`）。
    ///
    /// 真实贴图头证明原版本来就是这么分的（`docs/152` 全库扫描，`pescr01..11` / `cescr01..11`）：
    /// 插画 `peyeNN.tbm` = **0x7100**；5 个按钮 `pebtnNN.t32` + `peline.t32` = **0x7110**；
    /// `.prm` `peeff00.prm` 文件头 aux = **0x7120**。原版 `CGTexObj::Load` 把贴图头写进
    /// `CGObj+0x0C`、`CPRMObj::Open` 把 `.prm` 头写进同一字段，`CGRatObj::Render` 按子
    /// `CGMan` 树序（priority 升序）画 ⇒ 插画最先、按钮/分隔线在其上、黑幕最后 —— 与旧的
    /// 专用分组**同一效果**。共享层现在按头 priority 排，所以这里直接用
    /// [`RatScene::sprites`]（`docs/129` 的特殊顺序已删）。
    ///
    /// 与旧分组的唯一差别：`peline.t32`（0x7110）与按钮同 priority，原版同值 tie 是
    /// `(+0x2C=0, 堆指针)` 不可复现；本实现稳定保持数组序 ⇒ `peline` 排在 5 个按钮之后
    /// （旧分组硬把它放在按钮之前）。两者都不与按钮矩形重叠（`peline` 在 (460,423) 153×1，
    /// 按钮 y=276..426 的右边到 x=624，线在 y=423 横跨按钮下方），画面像素无差别。
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
        if self.suppressed {
            return Vec::new();
        }
        self.scene
            .as_ref()
            .map(RatScene::sprites)
            .unwrap_or_default()
    }

    /// 交出本过场持有的全部 GPU 贴图（过场结束 / 窗口关闭时调）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        match self.scene.take() {
            Some(mut scene) => scene.drain_textures(),
            None => Vec::new(),
        }
    }

    /// 不碰 GPU 的同形构造：相位/时长照常可推，贴图句柄为空。
    ///
    /// 供 `AdvScene` 集成测试用（那里没有窗口 ⇒ 没有 `Renderer`），与
    /// `chapter_card::ChapterCard::for_test` 同一条理由。
    #[cfg(test)]
    pub(crate) fn for_test(chapter: i64, entry: &str, rat: fmt_rat::Rat) -> Self {
        let mut eye = Self::new(chapter, entry.to_owned(), rat.clone());
        eye.scene = Some(rat_layer::scene_without_gpu(rat, entry));
        eye
    }

    /// 测试用：贴图尺寸表（无句柄）版本的过场 —— `click_button_at` / 命中矩形需要
    /// 真实尺寸才能算出 `dest` 四边形（空表会让所有四边形退化成 0 面积）。
    #[cfg(test)]
    pub(crate) fn for_test_with_table(
        chapter: i64,
        entry: &str,
        rat: fmt_rat::Rat,
        table: rt_rat_scene::TextureTable,
    ) -> Self {
        let mut eye = Self::new(chapter, entry.to_owned(), rat.clone());
        eye.scene = Some(rat_layer::scene_with_table_without_gpu(rat, table, entry));
        eye
    }

    /// 测试用：给一张**生产路径已经按路由建好**的过场挂上无 GPU 的 `RatScene`
    /// （同一份已解析的 `.rat`，只是没有贴图句柄）。
    ///
    /// 这样「`\Exit(5)` 事件 → 路由 → 读 `.rat` → 建过场」走的是生产代码，
    /// 只有贴图上传这一步被替身；相位/时长与生产路径同一份代码。
    #[cfg(test)]
    pub(crate) fn attach_gpu_free_scene(&mut self) {
        if self.scene.is_none() {
            self.scene = Some(rat_layer::scene_without_gpu(
                self.rat.clone(),
                &self.entry,
            ));
        }
    }

    /// 测试用：同上，但挂上**带尺寸表**的无句柄 `RatScene`，使按钮命中/四边形可算。
    #[cfg(test)]
    pub(crate) fn attach_gpu_free_scene_with_table(&mut self, table: rt_rat_scene::TextureTable) {
        self.scene = Some(rat_layer::scene_with_table_without_gpu(
            self.rat.clone(),
            table,
            &self.entry,
        ));
    }

    /// 测试用：已解析的 `.rat`（只读；`AdvScene` 集成测试要拿它算按钮四边形）。
    #[cfg(test)]
    pub(crate) fn rat(&self) -> &fmt_rat::Rat {
        &self.rat
    }

    /// 测试用：按真容器里的贴图头（`fmt_image::Header`）填一张尺寸表。
    ///
    /// 与生产 `rat_layer::scene_from_rat` 填的 `TextureTable` 同一批名字、同一批宽高；
    /// 只跳过 `.prm` / `.tan`（不是贴图）。读不到/解不开按 0 面积占位（同生产）。
    #[cfg(test)]
    pub(crate) fn real_table(&self, assets: &Assets) -> rt_rat_scene::TextureTable {
        let names = rt_rat_scene::collect_textures(&self.rat);
        let mut table = rt_rat_scene::TextureTable::with_capacity(names.len());
        for name in &names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "prm" || ext == "tan" {
                table.insert(name, 0, 0);
                continue;
            }
            match assets
                .read_path(name)
                .ok()
                .and_then(|bytes| fmt_image::Header::parse(&bytes).ok())
            {
                Some(h) => {
                    // `docs/152`：与生产 `scene_from_rat` 同形，连贴图头 priority 一起登记。
                    table.insert_with_priority(name, h.width, h.height, h.priority);
                }
                None => {
                    table.insert(name, 0, 0);
                }
            }
        }
        table
    }
}

/// 解析「第 `chapter` 章过场」该用哪个容器条目。
///
/// 唯一入口是路由（`ga_base.tbl [TEX32] EYECATCH` → `EyeCatch.tbl` 的模板），
/// **这里不出现任何文件名**。章节号按原版 Init 的 `*(req+0x0C)` 语义传下去。
pub(crate) fn resolve_entry(chapter: i64) -> Result<String, String> {
    let request =
        crate::modes::router::SceneRequest::plain(crate::modes::router::SceneKind::Eyecatch);
    crate::modes::minimal::resolve_entry(request, Some(chapter))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rt_rat_scene::{collect_textures, plan_frame_dual_with_prm, PrmTable, TextureTable};

    /// 造一个形状可控的假 `.rat`。`synthetic_rat(names, frame, fade_in, fade_out)` 的
    /// 每帧毫秒按默认 fps 算，需要时再改 `fps`。
    fn eye_with(fps: u16, frame: u32, fade_in: u16, fade_out: u16) -> EyecatchScene {
        let mut rat = crate::modes::minimal::synthetic_rat(&["peye01.tbm"], frame, fade_in, fade_out);
        rat.fps = fps;
        EyecatchScene::for_test(3, "pescr03.rat", rat)
    }

    /// 真容器可用吗？（CI 上没有数据目录时 real_* 整组跳过。）
    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    /// 真实 `.rat` → 用真实贴图头填的尺寸表（不碰 GPU）。
    ///
    /// 与生产 `rat_layer::scene_from_rat` 的 `TextureTable` 逐格同值：只跳过 `.prm`，
    /// 其余每个 `collect_textures` 的名字都读容器里的 `fmt_image::Header` 取宽高。
    pub(crate) fn real_texture_table(rat: &fmt_rat::Rat, assets: &Assets) -> TextureTable {
        let names = rt_rat_scene::collect_textures(rat);
        let mut table = TextureTable::with_capacity(names.len());
        for name in &names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "prm" || ext == "tan" {
                table.insert(name, 0, 0);
                continue;
            }
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 必须能从容器读出：{e}"));
            let header = fmt_image::Header::parse(&bytes)
                .unwrap_or_else(|e| panic!("{name} 的贴图头必须能解析：{e}"));
            // `docs/152`：贴图头 priority 是子对象排序主键（生产同形）。
            table.insert_with_priority(name, header.width, header.height, header.priority);
        }
        table
    }

    /// 合成一张带 5 个按钮（104..108）的假过场：按钮对象 1..5，纹理 100×30。
    ///
    /// 沿用 `synthetic_rat_with_buttons` 的几何：对象 i（0 = peye01.tbm 背景）的
    /// `pt_x = i*100, pt_y=0`，所以按钮 b（对象下标 b-103）的中心 =
    /// `((b-103)*100 + 50, 15)`。
    fn synthetic_with_buttons() -> (EyecatchScene, TextureTable) {
        let names = [
            "peye01.tbm",
            "pebtn00.t32",
            "pebtn01.t32",
            "pebtn02.t32",
            "pebtn03.t32",
            "pebtn04.t32",
        ];
        let buttons: Vec<(usize, i32, u32)> = (1..6).map(|i| (i, 103 + i as i32, 0)).collect();
        let rat = crate::modes::minimal::synthetic_rat_with_buttons(&names, &buttons, 170);
        let mut table = TextureTable::new();
        table.insert("peye01.tbm", 640, 480);
        for n in &names[1..] {
            table.insert(n, 100, 30);
        }
        let eye = EyecatchScene::for_test_with_table(3, "pescr03.rat", rat, table.clone());
        (eye, table)
    }

    fn button_center(button: i32) -> (f32, f32) {
        (((button - 103) * 100 + 50) as f32, 15.0)
    }

    /// 手搓一个 `.rat` 字节流（与 `modes::minimal::synthetic_rat_impl` 同一布局）——
    /// 用来造 `fade_in` 较长（入场未完成）的合成过场。
    fn raw_rat_with_fade_in(names: &[&str], button_ids: &[i32], frame: u32, fade_in: u16) -> fmt_rat::Rat {
        assert_eq!(names.len(), button_ids.len());
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&frame.to_le_bytes());
        b.extend_from_slice(&fade_in.to_le_bytes());
        b.extend_from_slice(&0u16.to_le_bytes());
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&(names.len() as u32).to_le_bytes());
        for (i, name) in names.iter().enumerate() {
            let mut rec = [0u8; 32];
            rec[..name.len()].copy_from_slice(name.as_bytes());
            b.extend_from_slice(&rec);
            b.extend_from_slice(&(-1i32).to_le_bytes());
            b.extend_from_slice(&(-1i32).to_le_bytes());
            b.extend_from_slice(&0x3002u32.to_le_bytes());
            b.extend_from_slice(&button_ids[i].to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes());
        }
        for i in 0..names.len() {
            b.extend_from_slice(&(i as u32).to_le_bytes());
            b.extend_from_slice(&frame.to_le_bytes());
            for t in 0..frame {
                let mut key = [0u8; 40];
                key[0..4].copy_from_slice(&(t as i32).to_le_bytes());
                key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
                key[20..24].copy_from_slice(&100i32.to_le_bytes());
                key[24..28].copy_from_slice(&100i32.to_le_bytes());
                key[32..36].copy_from_slice(&((i as i32) * 100).to_le_bytes());
                b.extend_from_slice(&key);
            }
        }
        fmt_rat::Rat::parse(&b).expect("合成 RAT 必须合法")
    }

    /// 把合成过场推进到静止帧（fade_in = 1）。
    fn settle(eye: &mut EyecatchScene) {
        for _ in 0..10 {
            if eye.is_at_rest() {
                break;
            }
            eye.tick(16);
        }
        assert!(eye.is_at_rest(), "合成过场应在 fade_in=1 后冻结在静止帧");
    }

    /// ① 时长全部来自 `.rat`：改 `fade_out` / `frame` / `fps` 都改时长。
    ///
    /// 变异点：把 `total_ms` 写成常量会让 `a != b` 与 `c` 的断言同时失败。
    #[test]
    fn duration_comes_from_the_rat_not_from_constants() {
        let a = eye_with(60, 170, 102, 145);
        // 每帧 1000/60 = 16 ms。
        assert_eq!(a.entry_ms(), 102 * 16, "入场 = fade_in × (1000/fps)");
        assert_eq!(a.exit_ms(), (145 - 102) * 16, "淡出 = (fade_out - fade_in) × (1000/fps)");
        assert_eq!(a.total_ms(), 145 * 16, "整段 = fade_out × (1000/fps)");

        // 改 fade_out ⇒ 整段与淡出都跟着变
        let b = eye_with(60, 170, 102, 160);
        assert_eq!(b.total_ms(), 160 * 16);
        assert_ne!(a.total_ms(), b.total_ms(), "不同的 .rat 不能算出同一个时长（常量）");

        // fade_out == 0 ⇒ end_tick 兜底 frame - 1（fmt_rat::Rat::end_tick 的规则）
        let c = eye_with(60, 100, 20, 0);
        assert_eq!(c.total_ms(), 99 * 16, "fade_out == 0 时 end_tick = frame - 1");

        // 改 fps ⇒ 每帧毫秒变
        let d = eye_with(30, 170, 102, 145);
        assert_eq!(d.total_ms(), 145 * 33, "fps 30 ⇒ 1000/30 = 33 ms/帧");
    }

    /// ② 入场到 `fade_in` 冻结后**停在静止帧等按钮**：长 tick 不自动淡出、不结束。
    ///
    /// 变异验证：把 `tick` 的 `PlayingIn` 分支改回 `if scene.is_frozen() { start_fade_out() }`
    /// → 这条红（phase 变 PlayingOut / Finished）。
    #[test]
    fn waits_at_rest_forever_and_never_auto_plays_out() {
        for chapter in [1i64, 2, 3, 5, 10] {
            let mut rat = crate::modes::minimal::synthetic_rat(&["peye01.tbm"], 60, 20, 44);
            rat.fps = 60;
            let mut eye = EyecatchScene::for_test(chapter, "pescr03.rat", rat);
            assert_eq!(eye.phase(), Phase::PlayingIn, "章 {chapter}");
            for frame in 0..5000u32 {
                eye.tick(16);
                assert_eq!(
                    eye.phase(),
                    Phase::PlayingIn,
                    "章 {chapter} 的第 {frame} 帧：静止帧等按钮期间不得自动转 PlayingOut"
                );
                assert!(!eye.is_finished(), "章 {chapter}：不得自动 Finished");
            }
            assert!(eye.is_at_rest(), "早已到 fade_in 静止帧");
            assert_eq!(eye.last_button(), -1, "没按过任何按钮");
            assert!(
                !eye.busy(),
                "章 {chapter}：静止等按钮时 busy 必须为 false（宿主 anim.set(false)，不空转）"
            );
            assert!(eye.take_request().is_none(), "静止时不该自己产出请求");
        }
    }

    /// ③ 按 108（go_next）：请求 dialog go_next + `flags|=1`；下一 tick 才转淡出，
    /// 走到 `end_tick` 隐藏 ⇒ Finished。
    ///
    /// 变异验证：删掉 `next_requested` 的处理（不调 `start_fade_out`）→ 永不结束；
    /// 把 `from_button(108)` 映射错 → 请求断言红。
    #[test]
    fn go_next_108_requests_dialog_then_fades_out_and_finishes() {
        for chapter in [1i64, 2, 5, 10] {
            let (mut eye, _) = synthetic_with_buttons();
            eye.chapter = chapter;
            settle(&mut eye);
            let (x, y) = button_center(108);
            assert_eq!(
                eye.click(x, y),
                Some(EyecatchOutcome::DialogGoNext),
                "章 {chapter}：点 108 应命中 DialogGoNext"
            );
            assert_eq!(eye.last_button(), 108, "this+0x18 = wparam");
            assert!(eye.next_requested(), "108 置 flags|=1（0x40E45C）");
            assert!(eye.acted(), "任何 0x48AB 都置 flags|=4");
            let req = eye.take_request().expect("108 必须写出请求");
            assert_eq!(req.kind, crate::modes::router::SceneKind::Dialog);
            assert_eq!(
                req.dialog,
                Some(crate::modes::router::DialogVariant::GoNext),
                "108 → {{4,3,1,5}} dialog go_next"
            );
            assert!(eye.take_request().is_none(), "请求取走一次就没了");
            assert_eq!(eye.phase(), Phase::PlayingIn, "点击当帧不改相位（等下一 tick）");
            assert!(eye.busy(), "next_requested 挂着时必须 busy，否则淡出永不开始");

            eye.tick(16); // 这一 tick 开头清 acted / 消费 flags&1 → SetEffect(2)
            assert!(!eye.next_requested(), "flags&1 已被消费（0x40E002）");
            assert_eq!(eye.phase(), Phase::PlayingOut, "章 {chapter}：转 SetEffect(2) 淡出段");
            assert!(eye.busy());
            let mut frames = 0;
            while !eye.is_finished() {
                eye.tick(16);
                frames += 1;
                assert!(frames < 10_000, "淡出必须能走完（end_tick）");
            }
            assert_eq!(eye.phase(), Phase::Finished);
            assert!(!eye.busy(), "结束后不保活");
            assert!(frames > 10, "淡出段有真实长度（合成 rat frame=170），实际 {frames} 帧");
        }
    }

    /// ③-b 回归（docs/131）：点 108 弹出 go_next 对话框后点「否」（111 → result `2`）：
    /// 原版 `0x404BEA` 把结果 `2` 写回父请求 `req+0x0C`；下一 tick `0x40DFFE` 无条件清
    /// `flags&1`，随后 `0x40E00A cmp [eax+0xC],1` **不成立**（`jne 0x40E025` 跳过）
    /// → **不 SetEffect(2)**，过场留在静止帧；长 tick 不结束；再点 108 并确认（result 1）
    /// 才转淡出。
    ///
    /// 变异验证：把 `tick` 的 `confirmed` 判回无条件 `true`（docs/126 的旧行为）→ 本测红。
    #[test]
    fn cancel_result_2_clears_the_108_latch_without_fading_out() {
        let (mut eye, _) = synthetic_with_buttons();
        settle(&mut eye);
        let (x, y) = button_center(108);
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::DialogGoNext));
        assert!(eye.next_requested(), "108 置 flags&1（0x40E45C）");
        let req = eye.take_request().expect("108 写请求 {4,3,1,5}");
        assert_eq!(req.dialog, Some(crate::modes::router::DialogVariant::GoNext));
        // 对话框点了「否」：sub_40DDD0 写 result=2 → 出栈时 0x404BEA 写回父请求 +0x0C。
        eye.on_parent_result(2);
        assert_eq!(eye.dialog_result(), Some(2), "父请求 +0x0C ← result 2");
        eye.tick(16);
        assert!(!eye.next_requested(), "flags&1 无条件被清（0x40E002）");
        assert_eq!(
            eye.phase(),
            Phase::PlayingIn,
            "result=2 → jne 0x40E025，不 SetEffect(2)；过场留在静止帧"
        );
        assert!(eye.is_at_rest(), "仍在静止帧");
        for _ in 0..500 {
            eye.tick(16);
        }
        assert_eq!(eye.phase(), Phase::PlayingIn, "取消后长 tick 仍不淡出");
        assert!(!eye.is_finished(), "取消绝不能让过场 Finished");
        assert!(!eye.busy(), "静止等按钮 → busy=false");
        assert!(eye.take_request().is_none(), "取消不产生新请求");
        // 再点 108，这回确认（110 → result 1）→ 下一 tick 才淡出。
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::DialogGoNext));
        assert!(eye.next_requested());
        assert!(eye.take_request().is_some());
        eye.on_parent_result(1);
        eye.tick(16);
        assert_eq!(eye.phase(), Phase::PlayingOut, "result=1 → SetEffect(2)");
    }

    /// ③-c 回归（docs/131）：107（go_title）只置 `flags&4`，**不置** `flags&1`
    /// （`0x40E4C4..0x40E4D6`）；无论对话框确认（1）/取消（2），eyecatch 的
    /// `SetEffect(2)` 分支都不会被触发（107 确认时原版 `sub_40DE20` `0x40DE75..0x40DEAF`
    /// 直接写 TITLE 请求 `{8,1,1,1}`，不经过这里的淡出）。过场留在静止帧。
    #[test]
    fn go_title_107_never_sets_the_108_latch_nor_fades_out() {
        let (mut eye, _) = synthetic_with_buttons();
        settle(&mut eye);
        let (x, y) = button_center(107);
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::DialogGoTitle));
        assert!(!eye.next_requested(), "107 不置 flags&1（0x40E4C4）");
        let req = eye.take_request().expect("107 写请求 {4,3,1,4}");
        assert_eq!(req.dialog, Some(crate::modes::router::DialogVariant::GoTitle));
        eye.on_parent_result(2);
        eye.tick(16);
        assert_eq!(eye.phase(), Phase::PlayingIn, "107 取消 → 留在静止帧");
        for _ in 0..200 {
            eye.tick(16);
        }
        assert_eq!(eye.phase(), Phase::PlayingIn, "107 取消后长 tick 不淡出");
        assert!(!eye.busy());
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::DialogGoTitle));
        eye.on_parent_result(1);
        eye.tick(16);
        assert_eq!(
            eye.phase(),
            Phase::PlayingIn,
            "107 确认也不走 108 的 flags&1 → SetEffect(2) 分支"
        );
    }

    /// ④ 其它四个按钮：各自的请求四元组；除了 106/108 的 flags 副作用外，停在静止帧。
    ///
    /// | 按钮 | 结论 | SceneRequest | flags |
    /// |---|---|---|---|
    /// | 104 | Load | plain(Load) ← `{12,3,1,0}` | 只 `|=4` |
    /// | 105 | Save | plain(Save) ← `{13,2,1,0}` | 只 `|=4` |
    /// | 106 | Config | plain(Config) ← `{14,2,1,0}` | `|=2`（`Show(0)`，下一 tick 复原） |
    /// | 107 | DialogGoTitle | dialog(GoTitle) ← `{4,3,1,4}` | 只 `|=4` |
    #[test]
    fn buttons_104_to_107_request_overlay_and_keep_the_eyecatch_at_rest() {
        use crate::modes::router::SceneKind;
        for (button, expect_kind, expect_dialog) in [
            (104, SceneKind::Load, None),
            (105, SceneKind::Save, None),
            (106, SceneKind::Config, None),
            (107, SceneKind::Dialog, Some(crate::modes::router::DialogVariant::GoTitle)),
        ] {
            let (mut eye, _) = synthetic_with_buttons();
            settle(&mut eye);
            let (x, y) = button_center(button);
            let outcome = eye.click(x, y).unwrap_or_else(|| panic!("按钮 {button} 必须命中"));
            assert_eq!(outcome.request().kind, expect_kind, "按钮 {button} 的类型");
            assert_eq!(outcome.request().dialog, expect_dialog, "按钮 {button} 的 dialog");
            assert_eq!(eye.last_button(), button);
            let req = eye.take_request().expect("必须写出请求");
            assert_eq!(req.kind, expect_kind);
            assert_eq!(req.dialog, expect_dialog);
            assert!(eye.busy(), "acted 还挂着 → busy（下一 tick 要清 acted / 复原隐藏）");
            eye.tick(16);
            assert_eq!(eye.phase(), Phase::PlayingIn, "按钮 {button} 不会让过场淡出");
            assert!(!eye.is_finished());
            assert!(eye.is_at_rest());
            assert!(!eye.acted(), "tick 开头清 flags&4（0x40DFF6）");
            assert!(!eye.busy(), "回到静止等按钮 → busy=false");
            eye.tick(16);
            assert_eq!(eye.phase(), Phase::PlayingIn, "再 tick 也不走");
        }
    }

    /// ⑤ 106 Config 的原版副作用：`flags|=2` + `Show(obj,0)` → sprites 空；下一 tick 复原。
    ///
    /// 变异验证：去掉 `suppressed` 的置位 → sprites 非空断言红；去掉 tick 里的清位 →
    /// 复原断言红。
    #[test]
    fn config_hides_the_rat_until_the_next_update_tick() {
        let (mut eye, _) = synthetic_with_buttons();
        settle(&mut eye);
        let (x, y) = button_center(106);
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::Config));
        assert!(eye.hidden_by_config(), "106 置 flags|=2（0x40E468）");
        assert!(
            eye.sprites().is_empty(),
            "Show(obj,0)（0x40E473）：隐藏期间一帧都不画"
        );
        // 隐藏期间再点也不命中（PtCanClick 跳过 hidden 对象）
        assert_eq!(eye.click(50.0, 15.0), None, "Show(0) 期间按钮不可点");
        assert!(eye.busy(), "下一 tick 要复原并 Show(1) → busy 保活一帧");
        eye.tick(16);
        assert!(!eye.hidden_by_config(), "0x40E025 分支清 flags&2 并 Show(obj,1)");
        assert!(!eye.acted(), "同一 tick 开头已清 acted");
        // 复原后同一按钮可以再点（原版只清 flags，不永久拒收）
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::Config));
    }

    /// ⑥ `flags & 4`（acted）只在同一 Update 周期内拒收：同 tick 第二击被忽略，
    /// 下一 tick 清掉后恢复可点。
    ///
    /// 变异验证：删掉 `on_button` 里的 `acted = true` 或 `click` 的 `acted` 判 →
    /// 第二击拿到请求断言红。
    #[test]
    fn acted_rejects_a_second_button_only_within_the_same_update_tick() {
        let (mut eye, _) = synthetic_with_buttons();
        settle(&mut eye);
        let (x104, y104) = button_center(104);
        let (x108, y108) = button_center(108);
        assert_eq!(eye.click(x104, y104), Some(EyecatchOutcome::Load));
        assert!(eye.acted(), "0x40E4D1 置 flags|=4");
        let req = eye.take_request().unwrap();
        assert_eq!(req.kind, crate::modes::router::SceneKind::Load);
        // 没 tick：第二条 0x48AB 在 0x40E43B 被拒
        assert_eq!(eye.click(x108, y108), None, "同 tick 第二条按钮消息必须被拒");
        assert!(eye.take_request().is_none(), "被拒的点击不写请求");
        assert!(!eye.next_requested(), "被拒的 108 不许置 flags|=1");
        assert_eq!(eye.last_button(), 104, "被拒的消息不更新 this+0x18");
        // 下一 tick 开头 0x40DFF6 清 flags|=4 → 又能点
        eye.tick(16);
        assert!(!eye.acted(), "每 tick 开头清 flags&4");
        assert_eq!(
            eye.click(x108, y108),
            Some(EyecatchOutcome::DialogGoNext),
            "清掉 later 之后 108 重新可点"
        );
        assert!(eye.next_requested());
        assert!(eye.take_request().is_some());
    }

    /// ⑦ 入场完成（`RatScene::is_frozen()`）之前点击无效：引擎 `g_mouse_flags` bit3 屏蔽。
    ///
    /// 注意合成 rat 的按钮在 t=0 就有 alpha FF（可见）——所以「点了没反应」只能来自
    /// 「未到 fade_in」这道门，而不是几何不可见。变异验证：去掉 `is_frozen` 判断 → 红。
    #[test]
    fn clicks_are_ignored_until_fade_in_has_frozen() {
        let names = [
            "peye01.tbm",
            "pebtn00.t32",
            "pebtn01.t32",
            "pebtn02.t32",
            "pebtn03.t32",
            "pebtn04.t32",
        ];
        let ids = [-1, 104, 105, 106, 107, 108];
        let mut table = TextureTable::new();
        table.insert("peye01.tbm", 640, 480);
        for n in &names[1..] {
            table.insert(n, 100, 30);
        }
        // fade_in = 40 tick：至少 40*16ms 才冻结。
        let rat40 = raw_rat_with_fade_in(&names, &ids, 170, 40);
        let mut eye = EyecatchScene::for_test_with_table(3, "pescr03.rat", rat40, table);
        let (x, y) = button_center(108);
        assert!(!eye.is_at_rest(), "前提：还没到 fade_in");
        // 入场途中（未到 fade_in）点按钮：全部忽略。
        let mut guard = 0;
        while !eye.is_at_rest() {
            assert_eq!(eye.click(x, y), None, "入场未完成时点击必须被吞");
            eye.tick(16);
            guard += 1;
            assert!(guard < 200, "fade_in=40 必须在有限帧内到静止帧");
        }
        assert!(eye.is_at_rest(), "fade_in=40 应已到静止帧");
        assert!(eye.take_request().is_none(), "入场期间没有产出任何请求");
        assert!(!eye.next_requested());
        // 到 rest 之后同一击点生效。
        assert_eq!(eye.click(x, y), Some(EyecatchOutcome::DialogGoNext));
    }

    /// ⑧ 点在按钮外 / 点空白：无请求、不置 acted、不推进相位。
    #[test]
    fn clicking_outside_the_buttons_does_nothing() {
        let (mut eye, _) = synthetic_with_buttons();
        settle(&mut eye);
        // 按钮占据 x=100..600, y=0..30 的五段（104..108 依次）；以下都不在其中：
        for (x, y) in [
            (0.0, 0.0),
            (640.0, 400.0),
            (50.0, 15.0),
            (150.0, 100.0),
            (650.0, 15.0),
        ] {
            assert_eq!(eye.click(x, y), None, "({x},{y}) 不在任何按钮上");
            assert!(eye.take_request().is_none());
            assert!(!eye.acted(), "没命中就没有 0x48AB，不置 flags|=4");
            assert_eq!(eye.last_button(), -1);
            assert_eq!(eye.phase(), Phase::PlayingIn);
            eye.tick(16);
            assert_eq!(eye.phase(), Phase::PlayingIn);
        }
    }

    /// ⑨ Ctrl 只加速（×10），不触发退场：静止帧按住 Ctrl 长 tick 仍停在 PlayingIn。
    ///
    /// 变异验证：在 Ctrl 分支里加 `start_fade_out()` → 这条红。
    #[test]
    fn ctrl_only_speeds_up_and_never_starts_fade_out() {
        // 入场阶段：Ctrl 让到达静止帧的帧数明显减少。
        let mut plain = eye_with(60, 170, 100, 145);
        let mut fast = eye_with(60, 170, 100, 145);
        fast.set_skip_held(true);
        let mut plain_frames = 0;
        let mut fast_frames = 0;
        for i in 1..=200 {
            if !plain.is_at_rest() {
                plain.tick(16);
                plain_frames = i;
            }
            if !fast.is_at_rest() {
                fast.tick(16);
                fast_frames = i;
            }
        }
        assert!(plain.is_at_rest() && fast.is_at_rest());
        assert!(
            fast_frames * 2 < plain_frames,
            "Ctrl 应把入场加速约 10 倍：plain={plain_frames} fast={fast_frames}"
        );
        // 到了静止帧之后，Ctrl 按住也不走。
        for _ in 0..1000 {
            fast.tick(16);
        }
        assert_eq!(fast.phase(), Phase::PlayingIn, "Ctrl 不触发 SetEffect(2)（0x40E082..0x40E08C 只改 edi）");
        assert!(fast.is_at_rest());
        assert!(!fast.busy());
        // 淡出阶段：Ctrl 也加速（按 108 后）。
        let (mut eye_plain, _) = synthetic_with_buttons();
        settle(&mut eye_plain);
        let (x, y) = button_center(108);
        eye_plain.click(x, y);
        let (mut eye_fast, _) = synthetic_with_buttons();
        settle(&mut eye_fast);
        eye_fast.click(x, y);
        eye_fast.set_skip_held(true);
        let mut pf = 0;
        while !eye_plain.is_finished() {
            eye_plain.tick(16);
            pf += 1;
            assert!(pf < 10_000);
        }
        let mut ff = 0;
        while !eye_fast.is_finished() {
            eye_fast.tick(16);
            ff += 1;
            assert!(ff < 10_000);
        }
        assert!(ff * 2 < pf, "Ctrl 应把淡出也加速约 10 倍：plain={pf} fast={ff}");
    }

    /// ⑩ 畸形数据（fps == 0）不许把 ADV 永久冻住。
    #[test]
    fn malformed_fps_zero_finishes_instead_of_hanging() {
        let mut eye = eye_with(0, 170, 20, 44);
        eye.tick(16);
        assert!(eye.is_finished(), "fps==0 的 .rat 必须直接结束，而不是永不前进");
    }

    /// ⑪ 章节号 0 → 1 兜底（`0x40E2DC`），非 0 原样。
    #[test]
    fn chapter_zero_falls_back_to_one_like_the_original_init() {
        assert_eq!(chapter_for_request(0), 1, "0 → 1（0x40E2DC）");
        assert_eq!(chapter_for_request(1), 1);
        assert_eq!(chapter_for_request(7), 7, "非 0 原样");
    }

    /// ⑫ 真数据：路由 + 头字段 + **按原版停在静止帧等按钮**（第 2..10 章 + 第 1 章）。
    ///
    /// 真 `pescr02..10`（含第 1 章）入场到 `fade_in` 后：长 tick 仍 `PlayingIn` / at rest，
    /// busy=false；只有点 108 后才 PlayingOut → Finished。旧版「自动播完」claim 的对照。
    #[test]
    fn real_route_and_pescrNN_wait_for_buttons_instead_of_auto_finishing() {
        let Some(assets) = real_assets() else {
            return; // 没有真容器（CI）：整条跳过，与其它 real_* 同约定
        };
        let entry1 = resolve_entry(1).expect("`[TEX32] EYECATCH` 模板必须能填出第 1 章");
        assert!(entry1.ends_with("01.rat"), "实际 {entry1}");
        let raw1 = assets.read_path(&entry1).expect("pescr01 可读");
        let rat1 = fmt_rat::Rat::parse(&raw1).expect("pescr01 可解析");
        // 真 pescr01 头：fps 60 / frame 170 / fade_in 102 / fade_out 145。
        assert_eq!(rat1.fps, 60, "{entry1} fps");
        assert_eq!(rat1.frame, 170, "{entry1} frame");
        assert_eq!(rat1.fade_in, 102, "{entry1} fade_in");
        assert_eq!(rat1.fade_out, 145, "{entry1} fade_out");
        let eye1 = EyecatchScene::new(1, entry1.clone(), rat1.clone());
        let per_frame = 1000 / u32::from(rat1.fps);
        assert_eq!(eye1.total_ms(), rat1.end_tick() * per_frame);
        assert!(eye1.total_ms() > 1000, "{entry1} 整段 > 1 s");
        // 贴图句柄为空也能拼 sprites（空表时不可见，但不 panic）。
        assert!(eye1.sprites().is_empty(), "无 GPU 构造的空句柄列表必须产出空精灵");

        for chapter in 1i64..=10 {
            let entry = resolve_entry(chapter)
                .unwrap_or_else(|e| panic!("第 {chapter} 章 EYECATCH 路由失败：{e}"));
            let raw = assets
                .read_path(&entry)
                .unwrap_or_else(|e| panic!("{entry} 必须能读出来：{e}"));
            let rat = fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{entry} 解析：{e}"));
            let table = real_texture_table(&rat, &assets);
            let (x108, y108) = real_button_center(&rat, &table, 108);
            let mut eye = EyecatchScene::for_test_with_table(chapter, &entry, rat.clone(), table);
            // 入场：16ms/帧，fade_in*16ms 左右到 rest。
            let mut entry_frames = 0;
            while !eye.is_at_rest() {
                eye.tick(16);
                entry_frames += 1;
                assert!(entry_frames < 3000, "{entry} 入场必须能到 fade_in");
            }
            assert_eq!(entry_frames as u32, u32::from(rat.fade_in) + 1, "{entry} 入场帧数 ≈ fade_in (+1 首帧)");
            assert_eq!(eye.phase(), Phase::PlayingIn, "{entry} 停在静止帧");
            // 静止后再长 tick 5000 帧：不淡出、不结束、不 busy（不空转）。
            for _ in 0..5000 {
                eye.tick(16);
            }
            assert_eq!(eye.phase(), Phase::PlayingIn, "{entry}：长 tick 后仍停在静止帧（不再自动播完）");
            assert!(!eye.is_finished(), "{entry}：不得自动 Finished");
            assert!(!eye.busy(), "{entry}：静止等按钮时 busy=false");
            assert!(eye.take_request().is_none(), "{entry}：静止时无请求");

            // 真按钮表：hit → 108 的 dialog go_next，下一 tick 起淡出，走到 Finished。
            assert_eq!(
                eye.click(x108, y108),
                Some(EyecatchOutcome::DialogGoNext),
                "{entry} 点 108"
            );
            assert!(eye.next_requested(), "{entry} 108 置 flags|=1");
            let req = eye.take_request().expect("108 请求");
            assert_eq!(req.kind, crate::modes::router::SceneKind::Dialog);
            assert_eq!(req.dialog, Some(crate::modes::router::DialogVariant::GoNext));
            eye.tick(16);
            assert_eq!(eye.phase(), Phase::PlayingOut, "{entry} 点 108 后下一 tick 转淡出");
            let mut out_frames = 0;
            while !eye.is_finished() {
                eye.tick(16);
                out_frames += 1;
                assert!(out_frames < 10_000, "{entry} 淡出必须走完");
            }
            let expect_out = rat.end_tick().saturating_sub(u32::from(rat.fade_in));
            assert!(
                (out_frames as u32) <= expect_out + 2 && out_frames as u32 >= expect_out.saturating_sub(2),
                "{entry} 淡出去 {expect_out} tick 左右，实际 {out_frames} 帧"
            );
        }
    }

    /// 真 `.rat` 在 `fade_in` 静止帧里按钮 `button` 的四边形中心（由真实贴图尺寸 +
    /// 关键帧 + stretch 算出来；不是硬编码坐标）。
    fn real_button_center(rat: &fmt_rat::Rat, table: &TextureTable, button: i32) -> (f32, f32) {
        let rest = u32::from(rat.fade_in);
        let plan = plan_frame_dual_with_prm(rat, rest, 0, table, &PrmTable::new());
        let objs = rat.objects();
        let q = plan
            .visible_quads()
            .into_iter()
            .find(|q| objs[q.source_object].button_id == button)
            .unwrap_or_else(|| panic!("真 .rat 静止帧里必须画出 buttonID={button} 的四边形"));
        (
            q.dest.x as f32 + q.dest.w as f32 / 2.0,
            q.dest.y as f32 + q.dest.h as f32 / 2.0,
        )
    }

    /// ⑬ 真数据 + 真实贴图尺寸表：5 个按钮四边形可见、位置/尺寸来自 `.rat` 关键帧，
    /// `RatButtonManager` 的命中矩形与它逐格一致（不是硬编码坐标）。
    #[test]
    fn real_buttons_come_from_the_rat_quads_and_hit_test_matches() {
        let Some(assets) = real_assets() else {
            return;
        };
        for chapter in 1i64..=10 {
            let entry = resolve_entry(chapter).expect("路由");
            let rat = fmt_rat::Rat::parse(&assets.read_path(&entry).expect("读")).expect("解析");
            let table = real_texture_table(&rat, &assets);
            let rest = u32::from(rat.fade_in);
            let plan = plan_frame_dual_with_prm(&rat, rest, 0, &table, &PrmTable::new());
            let objs = rat.objects();
            let mut buttons = Vec::new();
            for q in plan.visible_quads() {
                let o = &objs[q.source_object];
                if o.button_id >= 0 {
                    buttons.push((o.button_id, q.dest, q.alpha, o.name.clone()));
                }
            }
            buttons.sort_by_key(|b| b.0);
            assert_eq!(
                buttons.iter().map(|b| b.0).collect::<Vec<_>>(),
                vec![104, 105, 106, 107, 108],
                "{entry}：静止帧必须画出 5 个按钮对象（从 .rat 的 buttonID 来）"
            );
            // 贴图名来自 .rat 对象名（pebtn*.t32），不是运行时写死。
            for (_, _, alpha, name) in &buttons {
                assert!(alpha == &255, "{entry}：fade_in 时按钮 alpha 应为 FF（{name}）");
                assert!(name.ends_with(".t32"), "{entry}：按钮贴图来自 .rat: {name}");
            }
            // 位置/尺寸：obj0..4 全部 172×36，x=452，y 依次 276/312/348/384/426。
            let rects: Vec<(i32, i32, u32, u32)> = buttons
                .iter()
                .map(|(_, r, _, _)| (r.x, r.y, r.w, r.h))
                .collect();
            assert_eq!(
                rects,
                vec![
                    (452, 276, 172, 36),
                    (452, 312, 172, 36),
                    (452, 348, 172, 36),
                    (452, 384, 172, 36),
                    (452, 426, 172, 36),
                ],
                "{entry}：5 个按钮的矩形来自 .rat 关键帧"
            );
            let mgr = rt_rat_scene::RatButtonManager::from_rat(&rat);
            assert_eq!(mgr.num_buttons(), 5, "{entry}：CGRatObj::LoadButtons 建的按钮数");
            assert_eq!(mgr.enum_button_ids(), vec![104, 105, 106, 107, 108]);
            for (id, r, _, _) in &buttons {
                let (cx, cy) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
                assert_eq!(mgr.hit_test(&plan, &rat, cx, cy), Some(*id), "{entry}：中心命中 {id}");
                // 边界：左边界内、右边界外（半开区间）
                assert_eq!(mgr.hit_test(&plan, &rat, r.x as f32 + 0.5, cy), Some(*id), "{entry}：{id} 左边界");
                assert_eq!(mgr.hit_test(&plan, &rat, (r.x + r.w as i32) as f32, cy), None, "{entry}：{id} 右边界外");
            }
            assert_eq!(mgr.hit_test(&plan, &rat, 100.0, 100.0), None, "{entry}：空白处不命中");
        }
    }

    /// ⑬b **真机不可见的根因回归（docs/129）**：按真实 GPU 路径的形状
    /// （`collect_textures` 收名 → `load_texture` 读/解/上传 → `ids = Some(..)` →
    /// `set_prm(collect_prms(..))`）装 `pescrNN.rat`，逐章核对：
    ///
    /// 1. `collect_textures` 收齐 5 个 `pebtn*.t32`（不是只收背景/去重掉按钮）；
    /// 2. 5 个按钮的读字节 → `Header::parse` → `Surface::decode` 全部成功：172×36、
    ///    alpha 非零像素过半 ⇒ 生产 `load_texture` 对它们不会走 `Err`/`Ok(None)`；
    /// 3. 静止帧 `EyecatchScene::sprites()`（= 共享 `RatScene::sprites()`）里
    ///    **640×480 插画先画、5 个按钮面（172×36，alpha=FF）排在它之后** —— 依据是
    ///    真实贴图头 priority：`peyeNN.tbm`=0x7100 < `pebtn*.t32`/`peline.t32`=0x7110
    ///    < `peeff00.prm` aux=0x7120（`docs/152` 全库扫描）。
    ///
    /// `docs/129` 时共享层按 `.rat` 数组序（按钮 obj0..4 在插画 obj6 之前）⇒ 插画把按钮
    /// 整块盖住；当时临时加了 `RatScene::sprites_for_eyecatch()` 的专用分组（插画 →
    /// 非按钮 → 按钮 → `.prm`）。`docs/152` 把共享层改成资源头 priority 升序后，专用分组
    /// 已删（`sprites_for_eyecatch` 不再存在），本测试按**新次序**钉住同一可见性结论：
    /// 插画最先、5 个按钮随后（同 priority 0x7110 按数组序）、`peline` 在按钮之后
    /// （旧分组把它放在按钮之前；两者不重叠，像素无差别，见 `EyecatchScene::sprites` 注释）。
    ///
    /// 变异：把 `rat_layer::scene_from_rat` 的 `insert_with_priority` 改回 `insert`
    /// （或把 plan 的排序删掉）⇒ 所有 priority 视为未提供（0）⇒ 退回数组序（按钮先、
    /// 插画最后）⇒ 本测试红（docs/152 已实做）。
    #[test]
    fn real_pescr_buttons_load_and_are_painted_above_the_illustration_at_rest() {
        let Some(assets) = real_assets() else {
            return;
        };
        for chapter in 1i64..=10 {
            let entry = resolve_entry(chapter).expect("路由");
            let rat =
                fmt_rat::Rat::parse(&assets.read_path(&entry).expect("读")).expect("解析");
            let names = collect_textures(&rat);
            // ① 名字收集：5 个按钮面（obj0..4，注意 pebtn01 在 pebtn00 之前）+ peline +
            //    插画 peyeNN.tbm + peeff00.prm。去重按「像素来源」走，8 个对象各自独立。
            assert_eq!(names.len(), 8, "{entry}：8 个对象 → 8 个像素来源名，实际 {names:?}");
            assert_eq!(
                names[..5].iter().map(String::as_str).collect::<Vec<_>>(),
                vec![
                    "pebtn01.t32",
                    "pebtn00.t32",
                    "pebtn02.t32",
                    "pebtn03.t32",
                    "pebtn04.t32"
                ],
                "{entry}：前 5 个像素来源必须是 5 个按钮贴图（collect_textures 不得丢它们）"
            );
            assert_eq!(names[5], "peline.t32", "{entry}：obj5");
            assert!(names[6].ends_with(".tbm"), "{entry}：obj6 是全屏插画，实际 {}", names[6]);
            assert_eq!(names[7], "peeff00.prm", "{entry}：obj7 是 .prm 黑场");
            // ② `load_texture` 的无 GPU 前半段（读 → 头 → 解码）对 5 个按钮逐个成功。
            for name in &names[..5] {
                let bytes = assets
                    .read_path(name)
                    .unwrap_or_else(|e| panic!("{entry}：{name} 必须能从容器读出：{e}"));
                let header = fmt_image::Header::parse(&bytes)
                    .unwrap_or_else(|e| panic!("{entry}：{name} 头解析必须成功：{e}"));
                assert_eq!((header.width, header.height), (172, 36), "{entry}：{name} 尺寸");
                assert!(!header.is_additive(), "{entry}：{name} 是普通 alpha 混合（非加色）");
                let surface = fmt_image::Surface::decode(&bytes)
                    .unwrap_or_else(|e| panic!("{entry}：{name} 像素解码必须成功：{e}"));
                assert_eq!((surface.width, surface.height), (172, 36), "{entry}：{name} 解码尺寸");
                assert_eq!(surface.pixels.len(), 172 * 36 * 4, "{entry}：{name} RGBA 字节数");
                let opaque = surface.pixels.chunks_exact(4).filter(|p| p[3] != 0).count();
                assert!(
                    opaque > 172 * 36 / 2,
                    "{entry}：{name} 解码后必须有非零 alpha 像素（实际 {opaque}/{}）",
                    172 * 36
                );
            }
            // ③ 真尺寸表 + 真 `peeff00.prm` + 非 None 句柄（= 上传成功的形状）。
            let table = real_texture_table(&rat, &assets);
            let (prm, _) = crate::modes::collect_prms(&assets, &names);
            assert_eq!(prm.len(), 1, "{entry}：peeff00.prm 必须进 PrmTable");
            assert!(prm.get("peeff00.prm").is_some(), "{entry}：PrmTable 键名");
            let mut eye = EyecatchScene::new(chapter, entry.clone(), rat.clone());
            eye.scene = Some(rat_layer::scene_like_gpu_without_upload(
                rat.clone(),
                table.clone(),
                prm,
                &entry,
            ));
            while !eye.is_at_rest() {
                eye.tick(16);
            }
            assert_eq!(
                eye.scene.as_ref().expect("已装").effect_tick(),
                u32::from(rat.fade_in),
                "{entry}：静止帧 = fade_in"
            );
            let bg_id = rt_gfx::TextureId(1000 + 6); // names[6] = peyeNN.tbm
            let expected_buttons = [
                (rt_gfx::TextureId(1000), 276.0f32),
                (rt_gfx::TextureId(1001), 312.0),
                (rt_gfx::TextureId(1002), 348.0),
                (rt_gfx::TextureId(1003), 384.0),
                (rt_gfx::TextureId(1004), 426.0),
            ];
            // 静止帧：插画 + `peline.t32`（t=95 alpha=0 → t=103 alpha=FF 的线性插值，
            // t=102 得 223）+ 5 按钮；`peeff00.prm` 在 t=10..123 恒 0，不提交。
            let sprites = eye.sprites();
            let desc: Vec<String> = sprites
                .iter()
                .map(|s| format!("tex={:?} x={} y={} size={:?} alpha={} solid={:?}", s.texture, s.x, s.y, s.size, s.alpha, s.solid))
                .collect();
            assert_eq!(
                sprites.len(),
                7,
                "{entry}：静止帧必须提交 1 枚插画 + peline + 5 枚按钮；实际 {desc:#?}"
            );
            // 第 0 枚：全屏插画（先画 = 在下面）。
            assert_eq!(sprites[0].texture, bg_id, "{entry}：第一枚必须是插画 {desc:#?}");
            assert_eq!((sprites[0].x, sprites[0].y), (0.0, 0.0), "{entry}");
            assert_eq!(sprites[0].size, Some((640.0, 480.0)), "{entry}");
            assert_eq!(sprites[0].alpha, 255, "{entry}");
            assert!(sprites[0].solid.is_none(), "{entry}");
            // 第 1..=5 枚：5 个按钮面，压在插画之上（后画 = 在上面）。
            // 它们头 priority 都是 0x7110（与 peline 同值）→ 同值 tie 保持对象数组序：
            // obj0 pebtn01 → obj1 pebtn00 → obj2 pebtn02 → obj3 pebtn03 → obj4 pebtn04。
            // （docs/152 全库扫描：pescr01..11/cescr01..11 实测 0x7110，原版同值 tie 是
            // 堆指针序不可复现；本实现用稳定数组序，见 plan_frame_dual_with_prm 文档。）
            for (i, (tex, y)) in expected_buttons.into_iter().enumerate() {
                let s = &sprites[1 + i];
                assert_eq!(s.texture, tex, "{entry}：按钮面 #{i} 顺序/句柄 {desc:#?}");
                assert_eq!((s.x, s.y), (452.0, y), "{entry}：按钮面 #{i} 位置");
                assert_eq!(s.size, Some((172.0, 36.0)), "{entry}：按钮面 #{i} 尺寸");
                assert_eq!(s.alpha, 255, "{entry}：按钮面 #{i} 在 fade_in 静止帧 alpha=FF");
                assert!(!s.additive, "{entry}：按钮面 #{i} 非加色");
                assert!(s.solid.is_none(), "{entry}：按钮面 #{i} 不是 .prm 实色");
                assert!(
                    sprites.iter().position(|q| q.texture == bg_id).unwrap() < 1 + i,
                    "{entry}：插画必须画在按钮面之前（否则会盖住按钮）"
                );
            }
            // 第 6 枚：peline 分隔线（非按钮贴图，头 priority 同 0x7110）—— 同值 tie 按
            // 数组序 ⇒ 在 5 个按钮之后、插画之上。旧 `sprites_for_eyecatch` 分组把它放在
            // 按钮之前；两者矩形不重叠（peline y=423..424，按钮 y=276..420 或 426..462），
            // 所以像素结果相同，现在以头 priority + 数组序 tie 为准（`docs/152`）。
            assert_eq!(sprites[6].texture, rt_gfx::TextureId(1005), "{entry}：peline {desc:#?}");
            assert_eq!((sprites[6].x, sprites[6].y), (460.0, 423.0), "{entry}：peline 位置");
            assert_eq!(sprites[6].size, Some((153.0, 1.0)), "{entry}：peline 尺寸");
            assert!(
                sprites[6].alpha > 0 && sprites[6].alpha < 255,
                "{entry}：peline 在 t=102 是插值中的半透明（实际 {}）",
                sprites[6].alpha
            );
            assert!(sprites[6].solid.is_none(), "{entry}");
            // 共享层同源：通用 `RatScene::sprites()` 现在与 `EyecatchScene::sprites()` 同一次序
            // （不再有 eyecatch 专用分组，`sprites_for_eyecatch` 已删）——
            // 插画最先、5 按钮、peline 最后；数组序会让插画排在最后盖住按钮（docs/129 的旧根因）。
            let raw = eye.scene.as_ref().expect("已装").sprites();
            assert_eq!(raw.len(), 7, "{entry}：通用路径同样 7 枚");
            assert!(
                raw.iter().map(|s| s.texture).eq(sprites.iter().map(|s| s.texture)),
                "{entry}：共享 `RatScene::sprites()` 与 `EyecatchScene::sprites()` 必须逐枚同序"
            );
            assert_eq!(
                raw[0].texture, bg_id,
                "{entry}：共享层按头 priority（0x7100）把 640×480 插画排在最前"
            );
            assert!(
                raw[1..6].iter().all(|s| s.size == Some((172.0, 36.0))),
                "{entry}：接下来 5 枚是按钮（0x7110，同值按数组序）"
            );
            // 命中测试走 plan 几何，和绘制顺序无关：静止帧点 5 个按钮中心仍逐个命中。
            for button in 104..=108 {
                let (cx, cy) = real_button_center(&rat, &table, button);
                assert!(
                    eye.scene.as_mut().expect("已装").click_button_at(cx, cy) == Some(button),
                    "{entry}：按钮 {button} 中心必须可命中（能点）"
                );
            }
        }
    }

    /// ⑭ 结构护栏：生产代码里没有任何 `.rat` 文件名字面量（资源名只能来自路由）。
    #[test]
    fn production_code_has_no_rat_filename_literal() {
        let source = include_str!("eyecatch_scene.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("split 至少返回一段");
        for (i, line) in production.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            assert!(
                !code.contains("pescr"),
                "第 {} 行在代码里写死了 `.rat` 名字（资源名必须走路由）：{line}",
                i + 1
            );
        }
    }

    /// ⑮ 结构护栏：生产代码里不出现 buttonID 104..108 的魔法数字（映射只经
    /// `modes::eyecatch::EyecatchOutcome::from_button`）。
    #[test]
    fn production_code_does_not_hardcode_button_ids() {
        let source = include_str!("eyecatch_scene.rs");
        let production = source
            .split("#[cfg(test)]")
            .next()
            .expect("split 至少返回一段");
        for (i, line) in production.lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            for id in ["104", "105", "106", "107", "108"] {
                assert!(
                    !code.contains(id),
                    "第 {} 行出现按钮号 {id}（按钮→请求的映射只能在 EyecatchOutcome::from_button）：{line}",
                    i + 1
                );
            }
        }
    }

    // -----------------------------------------------------------------------
    // docs/133 · `.rat` 按钮焦点/选中态通用视觉（%sf 变体）：eyecatch 真数据回归
    // -----------------------------------------------------------------------

    /// ⑯ **数据事实复核（docs/133）**：`pescr01..10.rat` 的 5 个按钮都有 `%sf` 变体
    /// `pebtnNNf.t32`（在 gadat032.pak 容器里，172×36、非加法），`%sl` / `%sb` 不存在。
    ///
    /// docs/126「pebtn 没有变体」是误判：变体**不在 `.rat` 的对象名里**（`.rat` 只写了
    /// 常态名 `pebtnNN.t32`），但原版 `CGRatBtnMgr::AddButton`（`0x62092710`）拿按钮的
    /// 常态名派生 `%sf%s` 再按名字查容器（`0x62088B30`）→ 能查到，于是预先隐藏，
    /// `SetFocus` 时显示。本移植的 `scene_from_rat` 现在做同一条派生查找。
    #[test]
    fn real_eyecatch_buttons_have_focus_variants_in_the_container_but_no_locked_or_blocked_ones() {
        let Some(assets) = real_assets() else {
            return;
        };
        for chapter in 1i64..=10 {
            let entry = resolve_entry(chapter).expect("路由");
            let rat =
                fmt_rat::Rat::parse(&assets.read_path(&entry).expect("读")).expect("解析");
            let bases: Vec<String> = rat
                .objects()
                .iter()
                .filter(|o| o.button_id >= 0)
                .map(|o| o.name.clone())
                .collect();
            assert_eq!(bases.len(), 5, "{entry}：5 个按钮对象");
            for base in &bases {
                let f = rt_rat_scene::variant_name(base, 'f').expect("派生 %sf 名");
                let bytes = assets
                    .read_path(&f)
                    .unwrap_or_else(|e| panic!("{entry}：{f} 必须在容器里（%sf）：{e}"));
                let header = fmt_image::Header::parse(&bytes).expect("变体头解析");
                assert_eq!(
                    (header.width, header.height),
                    (172, 36),
                    "{entry}：{f} 与常态同尺寸"
                );
                assert!(!header.is_additive(), "{entry}：{f} 不是加法混合");
                for suffix in ['l', 'b'] {
                    let v = rt_rat_scene::variant_name(base, suffix).unwrap();
                    assert!(
                        assets.read_path(&v).is_err(),
                        "{entry}：{v} 不应存在（eyecatch 数据只有 %sf）"
                    );
                }
            }
        }
    }

    /// ⑰ **焦点视觉端到端（无 GPU，真 `pescr01.rat` + 真 `%sf` 变体）**：
    /// 1) 未到 `fade_in` 冻结（tick 0）→ `pointer_move` 被忽略，无焦点（原版入场期
    ///    `sub_62092F60(btnmgr, 0)` 禁用按钮管理器）；
    /// 2) 静止帧悬停「继续」(108) 区域 → `focused_button() == Some(108)`、报告 Entered(108)
    ///    （adv/mod.rs 据此按 `notify_flags & 0x1000` 播悬停音），`sprites()` 里
    ///    `pebtn04.t32` 被 `pebtn04f.t32` 替换（原位 452,426、172×36、alpha=255），其余 4 个仍是常态；
    /// 3) 移到「设置」(106) → 焦点转移，`pebtn02f` 亮、旧的 108 恢复常态；
    /// 4) 移到空白 → `KillFocus`，全部恢复常态；`pointer_leave()` 同样清焦点；
    /// 5) 退场 `SetEffect(2)`（`RatScene::start_fade_out`）→ 清焦点，不再画 `%sf`。
    ///
    /// 变异：去掉 `RatScene::sprites_with_source` 的变体分支 / 让 `EyecatchScene::pointer_move`
    /// 恒返回 `FocusChange::None` / 别名 `%sf` 的派生后缀 → 本测试必红。
    #[test]
    fn real_eyecatch_hover_paints_focus_variant_and_restores_on_leave_and_fade_out() {
        let Some(assets) = real_assets() else {
            return;
        };
        let entry = resolve_entry(1).expect("路由");
        let rat = fmt_rat::Rat::parse(&assets.read_path(&entry).expect("读")).expect("解析");
        let names = collect_textures(&rat);
        let table = real_texture_table(&rat, &assets);
        let (prm, _) = crate::modes::collect_prms(&assets, &names);
        let mut eye = EyecatchScene::new(1, entry.clone(), rat.clone());
        eye.scene = Some(rat_layer::scene_like_gpu_without_upload(
            rat.clone(),
            table,
            prm,
            &entry,
        ));
        eye.scene
            .as_mut()
            .unwrap()
            .attach_real_button_variants_for_test(&assets);

        let (f_108, f_107, f_106) = {
            let scene = eye.scene.as_ref().unwrap();
            (
                scene
                    .variant_texture_for_test("pebtn04.t32", 'f')
                    .expect("pebtn04f.t32 必须被装上（%sf）"),
                scene
                    .variant_texture_for_test("pebtn03.t32", 'f')
                    .expect("pebtn03f.t32"),
                scene
                    .variant_texture_for_test("pebtn02.t32", 'f')
                    .expect("pebtn02f.t32"),
            )
        };
        // `scene_like_gpu_without_upload`：ids[i] = 1000+i，names[4] = pebtn04.t32。
        let base_108 = TextureId(1004);

        // ① 入场期（tick 0 < fade_in）不接悬停。
        let change = eye.pointer_move(538.0, 444.0);
        assert_eq!(
            change,
            rt_rat_scene::FocusChange::None,
            "fade_in 未完成时指针移动不得产生焦点（按钮管理器尚未解禁）"
        );
        assert_eq!(eye.focused_button(), None);
        let sprites = eye.sprites();
        assert!(
            !sprites
                .iter()
                .any(|s| [f_108, f_107, f_106].contains(&s.texture)),
            "入场期不得画任何变体贴图"
        );

        while !eye.is_at_rest() {
            eye.tick(16);
        }
        assert_eq!(
            eye.scene.as_ref().unwrap().effect_tick(),
            u32::from(rat.fade_in)
        );
        assert_eq!(eye.focused_button(), None, "静止帧默认无焦点");

        assert_eq!(
            eye.button_notify_flags(108) & rt_rat_scene::NOTIFY_HOVER_SOUND,
            rt_rat_scene::NOTIFY_HOVER_SOUND,
            "pebtn04 的 state=0x3002 ⇒ notify_flags 含 0x1000（悬停音 0x484A(0,0)）"
        );

        // ② 静止帧悬停「继续」中心 (452+86, 426+18)。
        let change = eye.pointer_move(538.0, 444.0);
        assert_eq!(change.entered(), Some(108), "进入 108 必须报告焦点变化");
        assert_eq!(eye.focused_button(), Some(108));
        let sprites = eye.sprites();
        let lit = sprites
            .iter()
            .find(|s| s.texture == f_108)
            .expect("悬停后 sprites() 必须含 pebtn04f.t32 的 %sf 贴图");
        assert_eq!((lit.x, lit.y, lit.size), (452.0, 426.0, Some((172.0, 36.0))));
        assert_eq!(lit.alpha, 255);
        assert!(!lit.additive);
        assert!(
            !sprites.iter().any(|s| s.texture == base_108),
            "被悬停的 108 必须由 %sf 替换常态四边形"
        );
        for other in [f_107, f_106] {
            assert!(!sprites.iter().any(|s| s.texture == other), "未悬停的按钮保持常态");
        }
        // 仍然是 1 张插画 + 5 个按钮 + 1 个 .prm = 7 个精灵（替换而不是叠加）。
        assert_eq!(sprites.len(), 7, "变体替换后精灵总数不变");

        // ③ 移到「设置」106（y=348..384 → 中心 366）：焦点转移，108 恢复常态。
        let change = eye.pointer_move(538.0, 366.0);
        assert_eq!(change.entered(), Some(106));
        assert_eq!(eye.focused_button(), Some(106));
        let sprites = eye.sprites();
        assert!(sprites.iter().any(|s| s.texture == f_106), "106 切 pebtn02f.t32");
        assert!(
            !sprites.iter().any(|s| s.texture == f_108),
            "旧的 108 不得残留 %sf"
        );
        assert!(
            sprites.iter().any(|s| s.texture == base_108),
            "108 恢复常态 pebtn04.t32"
        );

        // ④ 移到空白：KillFocus → 全部恢复常态。
        let change = eye.pointer_move(100.0, 100.0);
        assert_eq!(change.entered(), None);
        assert_eq!(eye.focused_button(), None);
        let sprites = eye.sprites();
        assert!(
            !sprites
                .iter()
                .any(|s| [f_108, f_107, f_106].contains(&s.texture)),
            "移出按钮后不得残留任何 %sf 贴图"
        );
        assert!(sprites.iter().any(|s| s.texture == base_108));

        // ⑤ PointerLeave 也清焦点。
        eye.pointer_move(538.0, 444.0);
        assert_eq!(eye.focused_button(), Some(108));
        eye.pointer_leave();
        assert_eq!(eye.focused_button(), None);
        assert!(!eye.sprites().iter().any(|s| s.texture == f_108));

        // ⑥ 退场 SetEffect(2)：KillFocus，不再画 %sf。
        eye.pointer_move(538.0, 444.0);
        assert_eq!(eye.focused_button(), Some(108));
        eye.scene.as_mut().unwrap().start_fade_out();
        assert_eq!(
            eye.focused_button(),
            None,
            "SetEffect(2) 的 sub_62092F60(btnmgr, 0) ⇒ KillFocus"
        );
        let sprites = eye.sprites();
        assert!(!sprites.iter().any(|s| s.texture == f_108));
        assert!(sprites.iter().any(|s| s.texture == base_108));
    }
}
