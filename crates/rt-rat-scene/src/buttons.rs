//! `CGMan` 按钮与命中测试（按 M1 `docs/92-CGMan按钮系统逆向.md` 实证建模）。
//!
//! 本模块同时收口两层引擎原语（全部是纯计算、零外部依赖）：
//!
//! 1. **[`hit_test_rects`]（`CGMan::PtCanClick`，`Iks2DGrp.dll` @ `0x62088A00`）**：
//!    按绘制逆序（从前景到背景）遍历可见矩形，执行左闭右开 `x0 <= x < x1 && y0 <= y < y1`
//!    判定，按 [`HitKind`] 精确复刻原版三态行为：
//!    - [`HitKind::PassThrough`]（`0x800`）：穿透，继续测试下方元素；
//!    - [`HitKind::OpaqueBlock`]（`!0x100 && !0x800`）：不透明阻挡，**立刻中断并返回 `None`**；
//!    - [`HitKind::Clickable`]（`0x100`）：命中，返回负载。
//!
//! 2. **[`RatButtonManager`]（`CGRatBtnMgr`，`Iks2DGrp.dll` 10 个导出）**：
//!    建模 `.rat` 场景按钮的注册、启用/禁用（`EnableRatButton`）、锁定（`LockRatButton`）、
//!    枚举与计数（`EnumRatButtonID` / `GetNumRatButton`）、独占模式（`SetRatExclusiveMode` /
//!    `IsRatExclusive` / `SetFocusRat`）、指针移动（`OnMouseMove`）、左键按下/松开
//!    （`OnLButtonDown` / `OnLButtonUp`）、右键取消捕获（`OnRButtonDown`），以及四态贴图命名
//!    （Normal / `%sf%s` Focus / `%sl%s` Locked / `%sb%s` Blocked）与降级选择规则。
//!
//! 3. **焦点变化的对外报告（[`FocusChange`]）**：原版 `SetFocus`（`0x62093A70`）在切到
//!    `%sf` 的同时发 `0x484A(0, 0)` → `PlaySysSE(0)`（`ses_0001.wav`，`docs/97` §2.2）。
//!    本层不播声音（`rt-rat-scene` 不依赖音频），但必须把「焦点从 A 变成 B」这件事
//!    明确交出去，否则上层只能靠对比 `focused_id()` 自己猜 —— 那正是 `docs/01` 事故 7
//!    的形状（同一判据写两遍）。

use std::collections::{BTreeMap, BTreeSet};

use fmt_rat::{Object, Rat};

use crate::{Rect, ScenePlan};

/// `Object::state` / `BtnEntry + 0x04` 的悬停音效通知位（`0x484A(0, 0)`）。
pub const NOTIFY_HOVER_SOUND: u32 = 0x1000;

/// `Object::state` / `BtnEntry + 0x04` 的 1 号点击音效通知位（`0x484A(1, 1)`）。
pub const NOTIFY_CLICK_SOUND_1: u32 = 0x2000;

/// `Object::state` / `BtnEntry + 0x04` 的 2 号点击音效通知位（`0x484A(1, 0)`）。
pub const NOTIFY_CLICK_SOUND_2: u32 = 0x4000;

/// `.rat` 对象标志字中会被复制到 `BtnEntry + 0x04` 的通知位掩码（`arg2 & 0x7000`）。
pub const NOTIFY_MASK: u32 = 0x7000;

/// 单个可见元素在 `CGMan::PtCanClick` 中的命中语义（对应 `SetClickMode` 的 `0x100`/`0x800` 位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    /// 可点击（`[obj+8] & 0x100 != 0`）：命中后返回该元素。
    Clickable,
    /// 不透明不可点击阻挡（`0x100 == 0 && 0x800 == 0`）：命中后立刻阻断下方元素，整体返回 `None`。
    OpaqueBlock,
    /// 可穿透（`0x100 == 0 && 0x800 != 0`）：命中后跳过，继续向下方元素测试。
    PassThrough,
}

/// 参与 `CGMan::PtCanClick` 逆绘制序命中测试的一个轴对齐矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickTarget<T> {
    /// 目标矩形（游戏坐标 640×480，半开区间 `[x, x+w) × [y, y+h)`）。
    pub rect: Rect,
    /// 点击/阻挡/穿透语义。
    pub kind: HitKind,
    /// 命中时返回的负载（例如 `button_id` 或按钮描述）。
    pub payload: T,
}

impl<T> ClickTarget<T> {
    /// 构造一个可点击目标。
    pub const fn clickable(rect: Rect, payload: T) -> Self {
        Self {
            rect,
            kind: HitKind::Clickable,
            payload,
        }
    }

    /// 构造一个不透明阻挡目标（会遮蔽下方所有元素）。
    pub const fn opaque_block(rect: Rect, payload: T) -> Self {
        Self {
            rect,
            kind: HitKind::OpaqueBlock,
            payload,
        }
    }

    /// 构造一个可穿透目标（不阻挡下方元素）。
    pub const fn pass_through(rect: Rect, payload: T) -> Self {
        Self {
            rect,
            kind: HitKind::PassThrough,
            payload,
        }
    }
}

/// 规范的 `CGMan::PtCanClick`（`Iks2DGrp.dll` @ `0x62088A00`）逆绘制序命中测试。
///
/// `targets` 按**绘制顺序**排列（先画的在前、后画的在后）。
/// 本函数从后往前（从前景到背景）逐个检查点 `(x, y)` 是否落在 `[x0, x1) × [y0, y1)` 内：
/// - 面积为 0 的矩形不参与命中；
/// - 命中 [`HitKind::PassThrough`] 时跳过并继续往下层找；
/// - 命中 [`HitKind::OpaqueBlock`] 时**立刻中断并返回 `None`**（原版 `PtCanClick` 返回 `1` → 整体返回 `NULL`）；
/// - 命中 [`HitKind::Clickable`] 时返回 `Some(&target.payload)`。
pub fn hit_test_rects<T>(targets: &[ClickTarget<T>], x: f32, y: f32) -> Option<&T> {
    for target in targets.iter().rev() {
        if target.rect.is_empty() {
            continue;
        }
        let x0 = target.rect.x as f32;
        let y0 = target.rect.y as f32;
        let x1 = x0 + target.rect.w as f32;
        let y1 = y0 + target.rect.h as f32;
        if x < x0 || x >= x1 || y < y0 || y >= y1 {
            continue;
        }
        match target.kind {
            HitKind::PassThrough => continue,
            HitKind::OpaqueBlock => return None,
            HitKind::Clickable => return Some(&target.payload),
        }
    }
    None
}

/// `CGRatBtnMgr` 按钮的四态贴图槽位（无独立“按下态”贴图，见 `docs/92` §2 Q3 与 `docs/97` §1.1）。
///
/// 后缀语义（`docs/97` §1.1，机器码：格式串指针表 `0x6210C6B4..0x6210C6BC`）：
///
/// | 变体 | 格式串 | 状态位 `[esi+0x04]` | 语义 |
/// |---|---|---|---|
/// | [`ButtonVisual::Normal`] | 原 `.rat` 对象名 | `0x01` | 常态 |
/// | [`ButtonVisual::Focus`] | `"%sf%s"` | `0x02` | 鼠标悬停 / 键盘焦点高亮 |
/// | [`ButtonVisual::Locked`] | `"%sl%s"` | `0x04` | `LockRatButton` 锁定选中态 |
/// | [`ButtonVisual::Blocked`] | `"%sb%s"` | `0x08` | **禁用**（`EnableRatButton(..., 0)`） |
///
/// `%sb` **不是按下态**：`OnLButtonDown`（`0x62093C50`）只置 `g_mouse_flags |= 2` 并
/// `SetCapture`，`OnLButtonUp`（`0x62093CA0`）只清标志并发 `0x48AB`，两者都不切贴图。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ButtonVisual {
    /// 默认常态（`<stem><ext>`）。
    Normal,
    /// 悬停/焦点态（`"%sf%s"` → `<stem>f<ext>`）。
    Focus,
    /// 锁定/选中态（`"%sl%s"` → `<stem>l<ext>`）。
    Locked,
    /// 禁用/屏蔽态（`"%sb%s"` → `<stem>b<ext>`）。
    Blocked,
}

impl ButtonVisual {
    /// 本变体对应的派生后缀字符（`None` = 常态，用原名字）。
    pub const fn suffix(self) -> Option<char> {
        match self {
            Self::Normal => None,
            Self::Focus => Some('f'),
            Self::Locked => Some('l'),
            Self::Blocked => Some('b'),
        }
    }

    /// 诊断用短名（`normal` / `focus` / `locked` / `blocked`）。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Focus => "focus",
            Self::Locked => "locked",
            Self::Blocked => "blocked",
        }
    }
}

/// 记录某按钮的 `%sf%s` / `%sl%s` / `%sb%s` 变体贴图在容器中是否存在。
///
/// 在 `Iks2DGrp.dll` 中，`OpenGObj` 打开不存在的变体贴图时会返回 `NULL`，
/// 按钮管理层必须能优雅回退到可用态而不报错。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualAvailability {
    /// `%sf%s`（Focus）贴图是否可用。
    pub focus: bool,
    /// `%sl%s`（Locked）贴图是否可用。
    pub lock: bool,
    /// `%sb%s`（Blocked/Disabled）贴图是否可用。
    pub block: bool,
}

impl VisualAvailability {
    /// 假定三类变体都可用（未校验容器时默认使用）。
    pub const ALL: Self = Self {
        focus: true,
        lock: true,
        block: true,
    };

    /// 没有任何变体贴图可用（仅保留 Normal）。
    pub const NONE: Self = Self {
        focus: false,
        lock: false,
        block: false,
    };
}

impl Default for VisualAvailability {
    fn default() -> Self {
        Self::ALL
    }
}

/// 按 `Iks2DGrp.dll` `CGRatBtnMgr::AddButton`（`0x62092710`）规则把基础贴图名派生成变体名。
///
/// [A] 依据 `docs/97` §1.2：该函数向后扫描**最后一个** `'.'`（`0x2E`）拆分主干与扩展名，
/// 再连续 3 次 `sprintf`（`"%sf%s"` / `"%sl%s"` / `"%sb%s"`）+ 名字查找（`0x62088B30`）。
///
/// * `variant_name("ptbtn00.t32", 'f') == Some("ptbtn00f.t32")`
/// * `variant_name("ptbtn00.t32", 'b') == Some("ptbtn00b.t32")`
/// * **没有 `.` 时返回 `None`** —— 原版此时主干/扩展名拆分失败，不会派生变体名。
///   调用方应当把它当成「这个按钮没有变体贴图」，静默跳过（不 panic、不猜名字）。
pub fn variant_name(base: &str, suffix: char) -> Option<String> {
    let dot = base.rfind('.')?;
    let (stem, ext) = base.split_at(dot);
    Some(format!("{stem}{suffix}{ext}"))
}

/// 按 `Iks2DGrp.dll` `CGRatBtnMgr::AddButton`（`0x62092710`）规则拼接四态贴图名：
/// - `Normal`: `<stem><ext>`
/// - `Focus`: `"%sf%s"`（如 `ptbtn00.t32` → `ptbtn00f.t32`）
/// - `Locked`: `"%sl%s"`（如 `ptbtn00.t32` → `ptbtn00l.t32`）
/// - `Blocked`: `"%sb%s"`（如 `ptbtn00.t32` → `ptbtn00b.t32`）
pub fn button_variant_name(base_name: &str, visual: ButtonVisual) -> String {
    let Some(suffix) = visual.suffix() else {
        return base_name.to_owned();
    };
    match variant_name(base_name, suffix) {
        Some(name) => name,
        // 没有扩展名（真实数据里不存在，但这是公开函数）：按原版「主干 + 后缀」
        // 的直觉退化，保持本函数历史上「总能给出一个名字」的约定。
        None => format!("{base_name}{suffix}"),
    }
}

/// 按「**Blocked > Focus > Locked > Normal**」优先级选择按钮当前该显示哪一态贴图。
///
/// 与 [`select_button_visual`] 及 `Iks2DGrp.dll`（`SetFocus` `0x62093A70` /
/// `KillFocus` `0x62093AE0` / `OnMouseMove` `0x62093E10`）完全一致：
/// - **禁用时（`enabled == false`）**：`Blocked` → `Locked`（若已锁定）→ `Normal`；
/// - **启用时（`enabled == true`）**：`Focus`（`%sf`）→ `Locked`（`%sl`）→ `Normal`。
///
/// 缺图时逐级回退（`OpenGObj` 返回 `NULL` 时原版也走回退，见 `docs/97` §1.3(3)）。
pub const fn priority_visual(
    enabled: bool,
    focused: bool,
    locked: bool,
    avail: VisualAvailability,
) -> ButtonVisual {
    if !enabled {
        if avail.block {
            return ButtonVisual::Blocked;
        }
        if locked && avail.lock {
            return ButtonVisual::Locked;
        }
        return ButtonVisual::Normal;
    }
    if focused && avail.focus {
        return ButtonVisual::Focus;
    }
    if locked && avail.lock {
        return ButtonVisual::Locked;
    }
    ButtonVisual::Normal
}

/// 按 `CGRatBtnMgr` 优先级与回退规则选择当前应显示的贴图态（`docs/92` §1.11 / §2 Q3）：
/// - **启用时（`enabled == true`）**：`Focus` > `Locked` > `Normal`；
/// - **禁用时（`enabled == false`）**：`Blocked` → `Locked`（若已锁定）→ `Normal`。
///
/// # 与 [`priority_visual`] 的关系（同一状态字段，两种组合顺序 —— 必须说清楚）
///
/// 本函数描述的是 `docs/97` §1.3(3) 的**事件驱动**结果：`LockRatButton(id, 1)` 时若按钮
/// 正被聚焦，`test al, 0x02 / jne 0x62093131` 会**保持 `%sf`**，等 `KillFocus` 时才显 `%sl`。
/// 所以「聚焦中」优先于「已锁定」。
///
/// 而 [`priority_visual`] 是渲染层直接对**当前状态位**排序（`Blocked > Locked > Focus`），
/// 不模拟事件时序。两者对「已锁定且正被聚焦」给出不同答案（`Focus` vs `Locked`）；
/// 现网里没有任何场景同时命中这两种状态（标题按钮 `state = 0x3002` 既不禁用也不锁定），
/// 所以不影响画面。保留两套是**有意**的：事件状态机（本函数）与渲染判据（另一个）
/// 各自被测钉住，将来接线 `LockRatButton` 时才知道该动哪一处。
pub const fn select_button_visual(
    enabled: bool,
    focused: bool,
    locked: bool,
    avail: VisualAvailability,
) -> ButtonVisual {
    if enabled {
        if focused && avail.focus {
            ButtonVisual::Focus
        } else if locked && avail.lock {
            ButtonVisual::Locked
        } else {
            ButtonVisual::Normal
        }
    } else if avail.block {
        ButtonVisual::Blocked
    } else if locked && avail.lock {
        ButtonVisual::Locked
    } else {
        ButtonVisual::Normal
    }
}

/// 一次输入事件造成的**焦点变化**（`SetFocus` `0x62093A70` / `KillFocus` `0x62093AE0` 的后果）。
///
/// # 为什么要把「从谁变到谁」交出去，而不是让上层对比 `focused_id()`
///
/// 原版 `SetFocus` 自己就发 `0x484A(0, 0)` → `PlaySysSE(0)`（`ses_0001.wav`）：
/// `test ah, 0x10`（`flags & 0x1000`）成立时 `PostMessageA(g_hwnd, 0x484A, 0, 0)`，
/// 见 `docs/97` §1.3(1) 的 `0x62093AAF..0x62093AC4`。`KillFocus` **不发**音效。
///
/// 上层如果自己存一份「上一次的焦点」再对比，就等于把同一个判据写两遍
/// （`docs/01` 事故 7 的形状）。所以这里直接把结论交出去：
/// [`FocusChange::entered`] 为 `Some(_)` ⇔ 应当播一次悬停音效。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusChange {
    /// 焦点没变（包括「本来就没有焦点、现在仍没有」）。
    None,
    /// 无焦点 → 这个按钮（`SetFocus`）。
    Entered(i32),
    /// 这个按钮 → 另一个按钮（`KillFocus` + `SetFocus`）。
    Moved {
        /// 原来的焦点按钮
        from: i32,
        /// 新的焦点按钮
        to: i32,
    },
    /// 这个按钮 → 无焦点（`KillFocus`，**不发音效**）。
    Left {
        /// 失去焦点的按钮
        from: i32,
    },
}

impl FocusChange {
    /// 新获得焦点的按钮；`None` = 没有按钮新获得焦点（不该播悬停音效）。
    pub const fn entered(self) -> Option<i32> {
        match self {
            Self::Entered(id) => Some(id),
            Self::Moved { to, .. } => Some(to),
            Self::None | Self::Left { .. } => None,
        }
    }

    /// 对应 `flags & 0x1000` 的 `0x484A(0, 0)` → `PlaySysSE(0)`（`ses_0001.wav`）。
    pub const fn should_play_hover(self) -> bool {
        self.entered().is_some()
    }

    /// 焦点是否真的变了（任何变体，含 `Left`）。
    pub const fn changed(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// 按钮注册表中的单个条目（对应 `Iks2DGrp.dll` 的 `BtnEntry`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatButtonEntry {
    /// 按钮编号（`.rat` 对象的 `button_id`）。
    pub button_id: i32,
    /// 基础贴图名（Normal 态）。
    pub base_texture: String,
    /// 来源对象在 `Rat::objects()` 中的下标。
    pub source_object: usize,
    /// 是否启用（`false` 时处于 Blocked/禁用态，对应 `bit3 = 0x08`）。
    pub enabled: bool,
    /// 是否锁定（`bit2 = 0x04`）。
    pub locked: bool,
    /// 当前是否持有鼠标焦点（`bit1 = 0x02`）。
    pub focused: bool,
    /// 当前是否允许被点击（`bit4 = 0x10`，`enable_button(false)` 会清除）。
    pub clickable: bool,
    /// `%sb` 禁用态下是否仍可点击（对应 `sub_62093050` 中 `v1->flags & 0x100`，如 `pxbtn01b.tan`）。
    pub clickable_when_disabled: bool,
    /// 来自 `.rat` `Object::state & 0x7000` 的音效/通知标志位。
    pub notify_flags: u32,
    /// 变体贴图可用性（缺少 `%sf`/`%sl`/`%sb` 时优雅回退）。
    pub available_visuals: VisualAvailability,
}

impl RatButtonEntry {
    /// 计算本按钮当前应当显示的贴图态。
    pub const fn visual(&self) -> ButtonVisual {
        select_button_visual(
            self.enabled,
            self.focused,
            self.locked,
            self.available_visuals,
        )
    }

    /// 计算本按钮当前应当使用的贴图文件名。
    pub fn visual_texture_name(&self) -> String {
        button_variant_name(&self.base_texture, self.visual())
    }

    /// 该按钮当前是否可获焦点（`bit4 = 0x10` 且启用，或禁用但允许点击）。
    pub const fn can_focus(&self) -> bool {
        (self.enabled && self.clickable) || (!self.enabled && self.clickable_when_disabled)
    }
}

/// 左键抬起成功提交一次按钮点击后的结果（对应 `PostMessageA(..., 0x48AB, buttonID, hRatObj)`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonCommit {
    /// 被提交的按钮 ID（`wParam`）。
    pub button_id: i32,
    /// 按钮的 `0x1000..0x4000` 通知标志（用于判断 `0x484A` 点击音效）。
    pub notify_flags: u32,
}

impl ButtonCommit {
    /// 按 `Iks2DGrp.dll` `0x62093D15` / `GA_chs.exe` `0x404AC6` 返回点击音效索引：
    /// - `0x2000` 置位 → `Some(1)`；
    /// - 否则若 `0x4000` 置位 → `Some(2)`；
    /// - 都没有 → `None`。
    pub const fn click_sound_index(self) -> Option<u8> {
        click_sound_index(self.notify_flags)
    }
}

/// 只看 `notify_flags` 的点击音效判据（[`ButtonCommit::click_sound_index`] 的内核）。
///
/// 拆出来是因为上层未必手上有一个 `ButtonCommit`（例如 `Enter` 键确认走的是
/// 「当前选中项」而不是一次 `OnLButtonUp`），但两者的判据必须是同一个 ——
/// 依据 `docs/97` §1.1 的 `0x2000`（`0x484A(1,1)` → `PlaySysSE(1)`）与
/// `0x4000`（`0x484A(1,0)` → `PlaySysSE(2)`）。
///
/// 两条都置位时 `0x2000` 胜（对应 `0x00404AC6` 先看 `lParam != 0`）。
pub const fn click_sound_index(notify_flags: u32) -> Option<u8> {
    if notify_flags & NOTIFY_CLICK_SOUND_1 != 0 {
        Some(1)
    } else if notify_flags & NOTIFY_CLICK_SOUND_2 != 0 {
        Some(2)
    } else {
        None
    }
}

/// `.rat` 场景按钮管理器（忠实建模 `Iks2DGrp.dll` `CGRatBtnMgr` 与 10 个导出函数）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatButtonManager {
    buttons: BTreeMap<i32, RatButtonEntry>,
    active: bool,
    exclusive: bool,
    has_exclusive_focus: bool,
    focused_button: Option<i32>,
    lbutton_captured: bool,
    opaque_non_buttons: BTreeSet<usize>,
}

impl Default for RatButtonManager {
    fn default() -> Self {
        Self::new()
    }
}

impl RatButtonManager {
    /// 创建一个空的按钮管理器（默认处于激活、非独占状态）。
    pub fn new() -> Self {
        Self {
            buttons: BTreeMap::new(),
            active: true,
            exclusive: false,
            has_exclusive_focus: false,
            focused_button: None,
            lbutton_captured: false,
            opaque_non_buttons: BTreeSet::new(),
        }
    }

    /// 从 `.rat` 自动注册所有 `button_id >= 0` 的按钮对象。
    pub fn from_rat(rat: &Rat) -> Self {
        Self::from_rat_filtered(rat, |obj| obj.button_id >= 0)
    }

    /// 从 `.rat` 按自定义过滤条件注册按钮对象（例如标题过滤 `button_id >= 1`，菜单过滤 `action_for_button`）。
    pub fn from_rat_filtered<F>(rat: &Rat, mut filter: F) -> Self
    where
        F: FnMut(&Object) -> bool,
    {
        let mut mgr = Self::new();
        for (idx, obj) in rat.objects().iter().enumerate() {
            if filter(obj) {
                mgr.register_button(
                    obj.button_id,
                    obj.name.clone(),
                    idx,
                    obj.state & NOTIFY_MASK,
                );
            }
        }
        mgr
    }

    /// 手动注册一个按钮（若同 `button_id` 已存在则保留先注册者，与 `std::map::insert` 一致）。
    pub fn register_button(
        &mut self,
        button_id: i32,
        base_texture: impl Into<String>,
        source_object: usize,
        notify_flags: u32,
    ) {
        self.buttons.entry(button_id).or_insert(RatButtonEntry {
            button_id,
            base_texture: base_texture.into(),
            source_object,
            enabled: true,
            locked: false,
            focused: false,
            clickable: true,
            clickable_when_disabled: false,
            notify_flags: notify_flags & NOTIFY_MASK,
            available_visuals: VisualAvailability::ALL,
        });
    }

    /// 读取指定 `button_id` 的条目。
    pub fn button(&self, button_id: i32) -> Option<&RatButtonEntry> {
        self.buttons.get(&button_id)
    }

    /// 设置指定按钮可用的变体贴图（例如按容器实际存在情况屏蔽缺失的 `%sf`/`%sl`/`%sb`）。
    pub fn set_available_visuals(&mut self, button_id: i32, avail: VisualAvailability) -> bool {
        let Some(entry) = self.buttons.get_mut(&button_id) else {
            return false;
        };
        entry.available_visuals = avail;
        true
    }

    /// 标记某个非按钮 `.rat` 对象为“不透明阻挡”（`OpaqueBlock`）或恢复“可穿透”（`PassThrough`）。
    pub fn set_object_opaque_block(&mut self, source_object: usize, opaque: bool) {
        if opaque {
            self.opaque_non_buttons.insert(source_object);
        } else {
            self.opaque_non_buttons.remove(&source_object);
        }
    }

    /// 设置管理器是否激活（对应 `CGRatBtnMgr` 状态字 `bit0`）。
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
        if !active {
            self.clear_focus();
            self.lbutton_captured = false;
        }
    }

    /// 返回管理器是否处于激活状态。
    pub const fn is_active(&self) -> bool {
        self.active
    }

    /// 允许或禁止按钮在 `Disabled`（`%sb`）态下仍可被点击（对应 `sub_62093050` 判据）。
    pub fn set_clickable_when_disabled(&mut self, button_id: i32, allow: bool) -> bool {
        let Some(entry) = self.buttons.get_mut(&button_id) else {
            return false;
        };
        entry.clickable_when_disabled = allow;
        true
    }

    /// 对应 `CGMan::EnableRatButton`（`0x6208A7E0` → `0x62092FA0`）。
    ///
    /// 启用时恢复 `clickable` 并清除禁用位；禁用时清除 `clickable` 与 `focused`，
    /// 若当前焦点正是该按钮则清空全局焦点（保证 `OnLButtonUp` 不会误提交已禁用按钮）。
    pub fn enable_button(&mut self, button_id: i32, enable: bool) -> bool {
        let Some(entry) = self.buttons.get_mut(&button_id) else {
            return false;
        };
        if enable {
            entry.enabled = true;
            entry.clickable = true;
        } else {
            entry.enabled = false;
            entry.clickable = false;
            entry.focused = false;
            if self.focused_button == Some(button_id) {
                self.focused_button = None;
            }
        }
        true
    }

    /// 对应 `CGMan::LockRatButton`（`0x6208A9D0` → `0x620930A0`）。
    ///
    /// 锁定成功要求当前未锁定且 `%sl%s` 变体可用；解锁要求当前已锁定。
    /// 若按钮当前正处于焦点态，保持焦点视觉直到失焦后才显现 Lock 态（`docs/92` §2 Q3）。
    pub fn lock_button(&mut self, button_id: i32, lock: bool) -> bool {
        let Some(entry) = self.buttons.get_mut(&button_id) else {
            return false;
        };
        if lock {
            if entry.locked || !entry.available_visuals.lock {
                return false;
            }
            entry.locked = true;
            true
        } else {
            if !entry.locked {
                return false;
            }
            entry.locked = false;
            true
        }
    }

    /// 对应 `CGMan::EnumRatButtonID`（`0x6208A890` → `0x62092A00`），按 `button_id` 升序枚举。
    pub fn enum_button_ids(&self) -> Vec<i32> {
        self.buttons.keys().copied().collect()
    }

    /// 对应 `CGMan::GetNumRatButton`（`0x6208A930`）。
    pub fn num_buttons(&self) -> usize {
        self.buttons.len()
    }

    /// 对应 `CGMan::SetRatExclusiveMode`（`0x6208AA80` → `0x62092AC0`）。
    pub fn set_exclusive_mode(&mut self, exclusive: bool) {
        self.exclusive = exclusive;
        if !exclusive {
            self.has_exclusive_focus = false;
        }
    }

    /// 对应 `CGMan::IsRatExclusive`（`0x6208AB20`）。
    pub const fn is_exclusive(&self) -> bool {
        self.exclusive
    }

    /// 对应 `CGMan::SetFocusRat`（`0x6208ABC0` → `0x62092BC0`）。
    ///
    /// 仅当管理器已激活、处于独占模式且按钮数不为 0 时生效；生效时会清空当前按钮焦点。
    pub fn set_focus(&mut self) -> bool {
        if !self.active || !self.exclusive || self.buttons.is_empty() {
            return false;
        }
        self.clear_focus();
        self.has_exclusive_focus = true;
        true
    }

    /// 本管理器是否在独占链表头部持有独占焦点。
    pub const fn has_exclusive_focus(&self) -> bool {
        self.exclusive && self.active && self.has_exclusive_focus
    }

    /// 当前获得鼠标焦点的按钮 ID（对应 `g_focus_btn_id`，无焦点时为 `None`）。
    pub const fn focused_id(&self) -> Option<i32> {
        self.focused_button
    }

    /// 按钮当前应显示的贴图态，优先级 **Blocked > Locked > Focus > Normal**。
    ///
    /// 未注册的 `button_id`（以及非按钮对象）返回 [`ButtonVisual::Normal`]：
    /// 调用方在渲染路径上一定会对每个可见 quad 问一次，这里不能返回 `Option`
    /// （那会让「这个对象不是按钮」变成一种需要单独处理的错误，而它是常态）。
    ///
    /// 依据：`docs/97` §1.1 的四态后缀语义 + §1.3(3) 的 `%sb`（禁用）优先回退链。
    pub fn visual_for(&self, button_id: i32) -> ButtonVisual {
        let Some(entry) = self.buttons.get(&button_id) else {
            return ButtonVisual::Normal;
        };
        priority_visual(
            entry.enabled,
            entry.focused,
            entry.locked,
            entry.available_visuals,
        )
    }

    /// 按钮当前应使用的变体贴图名；未注册时返回 `None`（不是按钮，用原贴图）。
    ///
    /// 常态时返回的**就是** `base_texture`（而不是 `variant_name` 的拷贝）：
    /// 上层把名字拿去查纹理表，两种写法等价，但这样少一次分支。
    pub fn visual_texture_for(&self, button_id: i32) -> Option<String> {
        let entry = self.buttons.get(&button_id)?;
        Some(match entry.visual() {
            ButtonVisual::Normal => entry.base_texture.clone(),
            other => button_variant_name(&entry.base_texture, other),
        })
    }

    /// 当前是否持有左键按下捕获（对应 `g_mouse_flags` bit1 = `0x02`）。
    pub const fn is_capturing(&self) -> bool {
        self.lbutton_captured
    }

    /// 清空当前鼠标焦点。
    pub fn clear_focus(&mut self) {
        if let Some(prev) = self.focused_button.take() {
            if let Some(entry) = self.buttons.get_mut(&prev) {
                entry.focused = false;
            }
        }
    }

    /// 根据多管理器环境判定本管理器当前是否可接收输入（独占管理器存在时屏蔽所有非独占管理器）。
    pub const fn can_receive_input(&self, any_exclusive_active: bool) -> bool {
        self.active && (!any_exclusive_active || self.exclusive)
    }

    /// 把一帧 [`ScenePlan`] 中的可见四边形映射为 `CGMan::PtCanClick` 命中目标列表（保持绘制顺序）。
    pub fn build_click_targets(&self, plan: &ScenePlan, rat: &Rat) -> Vec<ClickTarget<i32>> {
        let mut targets = Vec::with_capacity(plan.quads.len());
        let objs = rat.objects();
        for quad in plan.visible_quads() {
            let Some(obj) = objs.get(quad.source_object) else {
                continue;
            };
            if let Some(entry) = self.buttons.get(&obj.button_id) {
                let kind = if entry.can_focus() {
                    HitKind::Clickable
                } else {
                    HitKind::OpaqueBlock
                };
                targets.push(ClickTarget {
                    rect: quad.dest,
                    kind,
                    payload: entry.button_id,
                });
            } else if self.opaque_non_buttons.contains(&quad.source_object) {
                targets.push(ClickTarget::opaque_block(quad.dest, -1));
            } else {
                targets.push(ClickTarget::pass_through(quad.dest, -1));
            }
        }
        targets
    }

    /// 对当前帧执行一次只读的 `CGMan::PtCanClick` 命中测试（不修改焦点/捕获状态）。
    pub fn hit_test(&self, plan: &ScenePlan, rat: &Rat, x: f32, y: f32) -> Option<i32> {
        if !self.active || self.buttons.is_empty() {
            return None;
        }
        let targets = self.build_click_targets(plan, rat);
        hit_test_rects(&targets, x, y).copied()
    }

    /// 对应 `CGMan::OnMouseMove`（`0x6208AD50` → `0x62093E10`），并报告**焦点变化**。
    ///
    /// 返回值可以拼出一个完整的事件不变量：
    /// * 命中可聚焦按钮 A，之前无焦点 → [`FocusChange::Entered`]`(A)`；
    /// * 命中 B，之前是 A → [`FocusChange::Moved`]`{ from: A, to: B }`；
    /// * 移出到空白处，之前是 A → [`FocusChange::Left`]`{ from: A }`；
    /// * 命中同一个按钮 / 本就没焦点 → [`FocusChange::None`]。
    ///
    /// **M1 边界条件**：`suppressed` 仅对应 `[0x62123174]` 的 `bit2 | bit3`（键盘平滑移动插值 /
    /// `CGRatObj` 淡入抑制），**不检查 `bit1`（左键捕获）**；因此按住左键拖拽期间移动鼠标，
    /// 焦点仍会实时随指针更新，拖离按钮时会清空焦点从而使后续 `on_lbutton_up` 不提交点击。
    pub fn on_mouse_move_reported(
        &mut self,
        plan: &ScenePlan,
        rat: &Rat,
        x: f32,
        y: f32,
        suppressed: bool,
    ) -> FocusChange {
        if !self.active || suppressed || self.buttons.is_empty() {
            return FocusChange::None;
        }
        let hit = self.hit_test(plan, rat, x, y);
        match (self.focused_button, hit) {
            // 命中与本按钮相同的按钮：原版 `OnMouseMove`（`0x62093E10`）在
            // 「命中已是焦点」时直接返回，不再调 SetFocus（否则每帧都发一次
            // `0x484A(0,0)`，悬停音效会变成持续的了）
            (Some(cur), Some(new)) if cur == new => FocusChange::None,
            (None, None) => FocusChange::None,
            (previous, hit) => {
                let from = previous;
                let to = hit.filter(|&id| self.buttons.get(&id).is_some_and(|e| e.can_focus()));
                self.clear_focus();
                if let Some(new_id) = to {
                    if let Some(entry) = self.buttons.get_mut(&new_id) {
                        entry.focused = true;
                        self.focused_button = Some(new_id);
                    }
                }
                match (from, to) {
                    (None, Some(to)) => FocusChange::Entered(to),
                    (Some(from), Some(to)) => FocusChange::Moved { from, to },
                    (Some(from), None) => FocusChange::Left { from },
                    (None, None) => FocusChange::None,
                }
            }
        }
    }

    /// 对应 `CGMan::OnMouseMove`（`0x6208AD50` → `0x62093E10`）。
    ///
    /// 返回鼠标当前所在的按钮（无责等于 `focused_id()`）。
    /// **M1 边界条件**：`suppressed` 仅对应 `[0x62123174]` 的 `bit2 | bit3`（键盘平滑移动插值 /
    /// `CGRatObj` 淡入抑制），**不检查 `bit1`（左键捕获）**；因此按住左键拖拽期间移动鼠标，
    /// 焦点仍会实时随指针更新，拖离按钮时会清空焦点从而使后续 `on_lbutton_up` 不提交点击。
    pub fn on_mouse_move(
        &mut self,
        plan: &ScenePlan,
        rat: &Rat,
        x: f32,
        y: f32,
        suppressed: bool,
    ) -> Option<i32> {
        self.on_mouse_move_reported(plan, rat, x, y, suppressed);
        self.focused_button
    }

    /// 把焦点**强制**移到指定按钮（键盘导航用，对应 `0x620934C0` → `SetFocus`）。
    ///
    /// 与原版一致的三条约束：
    /// * 按钮必须已注册且【enabled && clickable】（`CanFocus`，`0x62093A00`），否则什么也不做；
    /// * 已经是这个按钮的焦点时什么都不做 —— `SetFocus` 会重发 `0x484A(0, 0)`，
    ///   但那是在按键导航真的切换了目标时才会走到；这里先手住它，
    ///   否则按住方向键会不停重播悬停音效；
    /// * 移动前先 `KillFocus`（清旧按钮的 `focused`），与 `0x62093B80` 的分支一致。
    pub fn focus_button(&mut self, button_id: i32) -> FocusChange {
        if !self.active {
            return FocusChange::None;
        }
        if self.focused_button == Some(button_id) {
            return FocusChange::None;
        }
        if !self
            .buttons
            .get(&button_id)
            .is_some_and(RatButtonEntry::can_focus)
        {
            return FocusChange::None;
        }
        let from = self.focused_button;
        self.clear_focus();
        if let Some(entry) = self.buttons.get_mut(&button_id) {
            entry.focused = true;
            self.focused_button = Some(button_id);
        }
        match from {
            None => FocusChange::Entered(button_id),
            Some(from) => FocusChange::Moved {
                from,
                to: button_id,
            },
        }
    }

    /// 按「下一个可聚焦按钮」循环移动焦点（键盘导航，`0x620934C0(dir)`）。
    ///
    /// `dir > 0` = 向后（`Right` / `Down`，`0x27`/`0x28`），`dir < 0` = 向前
    /// （`Left` / `Up`，`0x25`/`0x26`），**绕回两端**（原版是环形遍历）。
    /// 没有可聚焦按钮时返回 [`FocusChange::None`]。
    pub fn cycle_focus(&mut self, dir: isize) -> FocusChange {
        let ids: Vec<i32> = self
            .buttons
            .values()
            .filter(|e| e.can_focus())
            .map(|e| e.button_id)
            .collect();
        if ids.is_empty() {
            return FocusChange::None;
        }
        let n = ids.len() as isize;
        let step = if dir >= 0 { 1 } else { -1 };
        let cur = self
            .focused_button
            .and_then(|id| ids.iter().position(|&i| i == id))
            .map(|i| i as isize);
        let next = match cur {
            // 尚无焦点：向后从第一个开始，向前从最后一个开始（与 `0x620934C0` 的初始位置一致）
            None => {
                if step > 0 {
                    0
                } else {
                    n - 1
                }
            }
            Some(i) => (i + step).rem_euclid(n),
        };
        let target = ids[next as usize];
        if self.focused_button == Some(target) {
            return FocusChange::None;
        }
        self.focus_button(target)
    }

    /// 对应 `CGMan::OnLButtonDown`（`0x6208AC70` → `0x62093C50`）。
    ///
    /// 不做命中测试、不切换贴图；仅在激活、未受 `forbid_release`（`bit3`）抑制且存在按钮时
    /// 置位左键捕获（`bit1`）。
    pub fn on_lbutton_down(&mut self, forbid_release: bool) -> bool {
        if !self.active || forbid_release || self.buttons.is_empty() {
            return false;
        }
        self.lbutton_captured = true;
        true
    }

    /// 对应 `CGMan::OnLButtonUp`（`0x6208ACE0` → `0x62093CA0`）。
    ///
    /// 仅当未受 `forbid_release`（`bit3`）抑制、先前 `bit1` 捕获已置位、且当前仍有有效焦点按钮时才提交点击。
    /// 注：`bit2`（键盘平滑移动插值）仅抑制 `OnMouseMove`，**不**抑制释放提交（`0x62093D60` 只测 `bit3`）。
    /// 不管是否命中，只要进入松开处理就会清除 `bit1` 捕获。
    pub fn on_lbutton_up(&mut self, forbid_release: bool) -> Option<ButtonCommit> {
        if !self.active || forbid_release || !self.lbutton_captured {
            return None;
        }
        self.lbutton_captured = false;
        let id = self.focused_button?;
        let entry = self.buttons.get(&id)?;
        Some(ButtonCommit {
            button_id: id,
            notify_flags: entry.notify_flags,
        })
    }

    /// 对应 `CGMan::OnRButtonDown`（`0x6208ADC0` → `0x62093D60`）。
    ///
    /// 在左键按下拖动期间按右键时清除 `bit1` 捕获并释放鼠标，取消待决点击（仅受 `bit3` `forbid_release` 抑制）。
    pub fn on_rbutton_down(&mut self, forbid_release: bool) -> bool {
        if forbid_release || !self.lbutton_captured {
            return false;
        }
        self.lbutton_captured = false;
        true
    }

    /// 为单次事件 `InputEvent::Click` 提供的便捷组合：`down + move + up`。
    pub fn click_at(
        &mut self,
        plan: &ScenePlan,
        rat: &Rat,
        x: f32,
        y: f32,
        suppressed: bool,
    ) -> Option<ButtonCommit> {
        self.click_at_split(plan, rat, x, y, suppressed, suppressed)
    }

    /// 拆分 `bit2|bit3`（`suppress_move`）与 `bit3`（`forbid_release`）的点击组合，
    /// 对应 `Iks2DGrp!0x62093E10` (`test 0Ch`) 与 `0x62093D60` (`test al, 8`)。
    pub fn click_at_split(
        &mut self,
        plan: &ScenePlan,
        rat: &Rat,
        x: f32,
        y: f32,
        suppress_move: bool,
        forbid_release: bool,
    ) -> Option<ButtonCommit> {
        if !self.on_lbutton_down(forbid_release) {
            return None;
        }
        self.on_mouse_move(plan, rat, x, y, suppress_move);
        self.on_lbutton_up(forbid_release)
    }
}

/// 在多个 `.rat` 按钮管理器之间按 `Iks2DGrp.dll` 独占列表语义（`0x62123180` vs `0x62123184`）
/// 仲裁点击事件：只要存在已激活且处于独占模式的管理器，**仅允许持有独占焦点的那个独占管理器**
/// 接收点击，其余普通管理器与非焦点独占管理器一律屏蔽。
pub fn route_click_exclusive(
    managers: &mut [(&mut RatButtonManager, &ScenePlan, &Rat)],
    x: f32,
    y: f32,
    suppressed: bool,
) -> Option<(usize, ButtonCommit)> {
    if let Some(winner) = exclusive_winner_index(managers) {
        let (mgr, plan, rat) = &mut managers[winner];
        return mgr
            .click_at(plan, rat, x, y, suppressed)
            .map(|commit| (winner, commit));
    }
    for (idx, (mgr, plan, rat)) in managers.iter_mut().enumerate().rev() {
        if !mgr.is_active() {
            continue;
        }
        if let Some(commit) = mgr.click_at(plan, rat, x, y, suppressed) {
            return Some((idx, commit));
        }
    }
    None
}

/// 从管理器列表中选出当前唯一有权处理输入的独占管理器下标（若存在独占管理器）。
pub fn exclusive_winner_index(
    managers: &[(&mut RatButtonManager, &ScenePlan, &Rat)],
) -> Option<usize> {
    let focused_excl = managers
        .iter()
        .rposition(|(mgr, _, _)| mgr.has_exclusive_focus());
    if focused_excl.is_some() {
        return focused_excl;
    }
    managers
        .iter()
        .rposition(|(mgr, _, _)| mgr.is_active() && mgr.is_exclusive())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_rat(objs: &[(&str, i32, u32, (i32, i32), (i32, i32))]) -> Rat {
        let mut b = Vec::new();
        b.extend_from_slice(b"RAT ");
        b.extend_from_slice(&60u16.to_le_bytes()); // fps
        b.extend_from_slice(&0u16.to_le_bytes()); // state16
        b.extend_from_slice(&60u32.to_le_bytes()); // frame
        b.extend_from_slice(&10u16.to_le_bytes()); // fade_in
        b.extend_from_slice(&20u16.to_le_bytes()); // fade_out
        b.extend_from_slice(&0u32.to_le_bytes()); // priority
        b.extend_from_slice(&(objs.len() as u32).to_le_bytes());

        for (name, button_id, state, _, _) in objs {
            let mut rec = [0u8; 32];
            let nb = name.as_bytes();
            let n = nb.len().min(31);
            rec[..n].copy_from_slice(&nb[..n]);
            b.extend_from_slice(&rec);
            b.extend_from_slice(&(-1i32).to_le_bytes()); // lParent
            b.extend_from_slice(&(-1i32).to_le_bytes()); // lMaster
            b.extend_from_slice(&state.to_le_bytes());
            b.extend_from_slice(&button_id.to_le_bytes());
            b.extend_from_slice(&0i32.to_le_bytes()); // centerX
            b.extend_from_slice(&0i32.to_le_bytes()); // centerY
        }

        for (i, (_, _, _, pt, _)) in objs.iter().enumerate() {
            b.extend_from_slice(&(i as u32).to_le_bytes());
            b.extend_from_slice(&1u32.to_le_bytes());
            let mut key = [0u8; 40];
            key[0..4].copy_from_slice(&0i32.to_le_bytes());
            key[4..8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
            key[20..24].copy_from_slice(&100i32.to_le_bytes());
            key[24..28].copy_from_slice(&100i32.to_le_bytes());
            key[32..36].copy_from_slice(&pt.0.to_le_bytes());
            key[36..40].copy_from_slice(&pt.1.to_le_bytes());
            b.extend_from_slice(&key);
        }

        Rat::parse(&b).expect("synthetic RAT must parse")
    }

    fn plan_for(rat: &Rat, objs: &[(&str, i32, u32, (i32, i32), (i32, i32))]) -> ScenePlan {
        let mut table = crate::TextureTable::new();
        for (name, _, _, _, (w, h)) in objs {
            table.insert(name, *w as u32, *h as u32);
        }
        crate::plan_frame(rat, 0, &table)
    }

    #[test]
    fn pt_can_click_respects_reverse_draw_order_and_opaque_block_vs_pass_through() {
        let targets = vec![
            ClickTarget::clickable(Rect::new(10, 10, 100, 100), 1),
            // Overlapping pass-through overlay on top of button 1
            ClickTarget::pass_through(Rect::new(10, 10, 50, 50), 99),
            // Overlapping opaque block covering (60..110, 10..60)
            ClickTarget::opaque_block(Rect::new(60, 10, 50, 50), 100),
            // Topmost clickable button covering (70..90, 20..40)
            ClickTarget::clickable(Rect::new(70, 20, 20, 20), 2),
        ];

        // Under pass-through overlay -> hits button 1 underneath
        assert_eq!(hit_test_rects(&targets, 25.0, 25.0), Some(&1));
        // Under opaque block (outside button 2) -> blocked! Must return None, NOT button 1
        assert_eq!(hit_test_rects(&targets, 65.0, 25.0), None);
        // On topmost button 2 (above opaque block) -> hits button 2
        assert_eq!(hit_test_rects(&targets, 75.0, 25.0), Some(&2));
        // Half-open bounds: top-left inclusive, right/bottom exclusive
        assert_eq!(hit_test_rects(&targets, 10.0, 10.0), Some(&1));
        assert_eq!(hit_test_rects(&targets, 110.0, 10.0), None);
        assert_eq!(hit_test_rects(&targets, 10.0, 110.0), None);
    }

    #[test]
    fn enum_and_num_buttons_follow_sorted_id_order() {
        let objs = [
            ("base.tbm", -1, 0x3000, (0, 0), (640, 480)),
            ("btn3.t32", 30, 0x3000, (100, 100), (40, 20)),
            ("btn1.t32", 10, 0x1000, (20, 100), (40, 20)),
            ("btn2.t32", 20, 0x2000, (60, 100), (40, 20)),
        ];
        let rat = build_test_rat(&objs);
        let mgr = RatButtonManager::from_rat(&rat);

        assert_eq!(mgr.num_buttons(), 3);
        assert_eq!(mgr.enum_button_ids(), vec![10, 20, 30]);
        assert_eq!(mgr.button(10).unwrap().notify_flags, NOTIFY_HOVER_SOUND);
        assert_eq!(mgr.button(20).unwrap().notify_flags, NOTIFY_CLICK_SOUND_1);
        assert_eq!(
            mgr.button(30).unwrap().notify_flags,
            NOTIFY_HOVER_SOUND | NOTIFY_CLICK_SOUND_1
        );
    }

    #[test]
    fn enable_rat_button_toggles_clickability_and_clears_focus_on_disable() {
        let objs = [
            ("btn1.t32", 1, 0x3000, (10, 10), (50, 20)),
            ("btn2.t32", 2, 0x3000, (10, 10), (50, 20)), // drawn on top of btn1
        ];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // Hover top button 2
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, false), Some(2));
        assert_eq!(mgr.focused_id(), Some(2));
        assert!(mgr.button(2).unwrap().clickable);

        // Disable button 2: clears focus + clickable, and blocks button 1 underneath
        assert!(mgr.enable_button(2, false));
        assert_eq!(mgr.focused_id(), None);
        assert!(!mgr.button(2).unwrap().clickable);
        assert!(!mgr.button(2).unwrap().enabled);
        assert_eq!(mgr.click_at(&plan, &rat, 20.0, 20.0, false), None);

        // Re-enable button 2: clickable again
        assert!(mgr.enable_button(2, true));
        assert!(mgr.button(2).unwrap().clickable);
        let commit = mgr
            .click_at(&plan, &rat, 20.0, 20.0, false)
            .expect("re-enabled button must click");
        assert_eq!(commit.button_id, 2);
        assert_eq!(commit.click_sound_index(), Some(1));
    }

    #[test]
    fn lock_rat_button_and_four_state_visual_fallback() {
        // Naming helper: "%sf%s", "%sl%s", "%sb%s"
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Normal),
            "ptbtn00.t32"
        );
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Focus),
            "ptbtn00f.t32"
        );
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Locked),
            "ptbtn00l.t32"
        );
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Blocked),
            "ptbtn00b.t32"
        );

        let objs = [("ptbtn00.t32", 1, 0x3000, (10, 10), (40, 20))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // All textures available: Focus > Lock > Normal when enabled
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Normal);
        assert!(mgr.lock_button(1, true));
        assert!(!mgr.lock_button(1, true), "double lock returns false");
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Locked);

        // Hovering while locked shows Focus; moving away returns to Lock
        mgr.on_mouse_move(&plan, &rat, 15.0, 15.0, false);
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Focus);
        mgr.on_mouse_move(&plan, &rat, 200.0, 200.0, false);
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Locked);

        // Disabled with Block available -> Block
        mgr.enable_button(1, false);
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Blocked);

        // Disabled without Block, while locked -> falls back to Lock
        mgr.set_available_visuals(
            1,
            VisualAvailability {
                focus: true,
                lock: true,
                block: false,
            },
        );
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Locked);

        // Unlock while disabled & no Block -> falls back to Normal
        assert!(mgr.lock_button(1, false));
        assert!(!mgr.lock_button(1, false), "double unlock returns false");
        assert_eq!(mgr.button(1).unwrap().visual(), ButtonVisual::Normal);

        // Missing %sl%s prevents locking (faithful to 0x620930C4)
        mgr.set_available_visuals(1, VisualAvailability::NONE);
        assert!(!mgr.lock_button(1, true));
    }

    // -----------------------------------------------------------------------
    // 第 1 层 A：`variant_name` / `visual_for` / `FocusChange`
    // -----------------------------------------------------------------------

    /// `variant_name` 必须**按最后一个 `.` 拆分**，且没有 `.` 时返回 `None`。
    ///
    /// 依据 `docs/97` §1.2：`0x62092710` 向后扫描最后一个 `'.'`（`0x2E`）
    /// 拆成主干 + 扩展名，再 `sprintf("%sf%s")`。没有 `.` 就不可能派生。
    #[test]
    fn variant_name_splits_on_the_last_dot_and_rejects_missing_dot() {
        // 真实按钮名（ptscr00.rat / poscr01.rat / pxscr00.rat 里都有）
        assert_eq!(
            variant_name("ptbtn00.t32", 'f'),
            Some("ptbtn00f.t32".into())
        );
        assert_eq!(
            variant_name("pobtn01.t32", 'l'),
            Some("pobtn01l.t32".into())
        );
        assert_eq!(
            variant_name("pqbtn00.t32", 'b'),
            Some("pqbtn00b.t32".into())
        );
        // `.tan` 也是真实数据（pxscr00.rat 的 pxbtn01.tan 有 f/l/b 三张）
        assert_eq!(
            variant_name("pxbtn01.tan", 'b'),
            Some("pxbtn01b.tan".into())
        );

        // 多个点：拆**最后一个**（与机器码「向后扫描」一致）
        assert_eq!(variant_name("a.b.t32", 'f'), Some("a.bf.t32".into()));

        // 没有 `.` → None（不许凭空编一个名字）
        assert_eq!(variant_name("ptbtn00", 'f'), None);
        assert_eq!(variant_name("", 'f'), None);
        // 后缀插在扩展名前方，`stem` 里有什么都不影响
        assert_eq!(variant_name("a/b.t32", 'f'), Some("a/bf.t32".into()));

        // `button_variant_name` 是 `variant_name` 之上的便捷封装：
        // 常态原样返回，变体走 `variant_name`，无扩展名退化为「名字 + 后缀」
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Normal),
            "ptbtn00.t32"
        );
        assert_eq!(
            button_variant_name("ptbtn00.t32", ButtonVisual::Focus),
            "ptbtn00f.t32"
        );
        assert_eq!(button_variant_name("noext", ButtonVisual::Focus), "noextf");
    }

    /// `ButtonVisual::suffix` / `key` 与 `docs/97` §1.1 的后缀表一致，
    /// 且 `%sb` 的语义是 **Blocked（禁用）**，不是按下态。
    #[test]
    fn button_visual_suffixes_match_the_documented_table() {
        assert_eq!(ButtonVisual::Normal.suffix(), None);
        assert_eq!(ButtonVisual::Focus.suffix(), Some('f'));
        assert_eq!(ButtonVisual::Locked.suffix(), Some('l'));
        assert_eq!(ButtonVisual::Blocked.suffix(), Some('b'));
        assert_eq!(ButtonVisual::Normal.key(), "normal");
        assert_eq!(ButtonVisual::Focus.key(), "focus");
        assert_eq!(ButtonVisual::Locked.key(), "locked");
        assert_eq!(ButtonVisual::Blocked.key(), "blocked");
        // 四态互不相等（不做成别名）
        let all = [
            ButtonVisual::Normal,
            ButtonVisual::Focus,
            ButtonVisual::Locked,
            ButtonVisual::Blocked,
        ];
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate() {
                assert_eq!(i == j, a == b, "{a:?} 与 {b:?} 的相等性不对");
            }
        }
    }

    /// `visual_for` 的优先级：**Blocked > Locked > Focus > Normal**。
    ///
    /// 禁用态优先于锁定态优先于悬停态；缺图时逐级回退（`%sb` → `%sl` → 常态）。
    #[test]
    fn visual_for_priorities_are_blocked_then_locked_then_focus() {
        let objs = [
            ("b1.t32", 1, 0x3000, (10, 10), (40, 20)),
            ("b2.t32", 2, 0x3000, (10, 100), (40, 20)),
        ];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // 未注册的 button_id / 非按钮：Normal（渲染路径会对每个 quad 问一次）
        assert_eq!(mgr.visual_for(999), ButtonVisual::Normal);
        assert_eq!(mgr.visual_for(-1), ButtonVisual::Normal);

        // Normal → Focus（鼠标悬停）
        assert_eq!(mgr.visual_for(1), ButtonVisual::Normal);
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 15.0, 15.0, false), Some(1));
        assert_eq!(mgr.visual_for(1), ButtonVisual::Focus);

        // Focus → Locked（锁定后鼠标移开）
        assert!(mgr.lock_button(1, true));
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 500.0, 400.0, false), None);
        assert_eq!(mgr.visual_for(1), ButtonVisual::Locked);

        // Locked + 悬停 → 启用时 Focus 优先于 Locked（SetFocus @ 0x62093A70 直接切 %sf）
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 15.0, 15.0, false), Some(1));
        assert_eq!(mgr.visual_for(1), ButtonVisual::Focus);

        // Locked → Blocked（禁用）
        assert!(mgr.enable_button(1, false));
        assert_eq!(mgr.visual_for(1), ButtonVisual::Blocked);

        // 缺 %sb → 回退 %sl
        mgr.set_available_visuals(
            1,
            VisualAvailability {
                focus: true,
                lock: true,
                block: false,
            },
        );
        assert_eq!(mgr.visual_for(1), ButtonVisual::Locked);

        // 缺 %sb 且未锁定 → 回退常态（即使曾经聚焦过）
        assert!(mgr.lock_button(1, false));
        assert_eq!(mgr.visual_for(1), ButtonVisual::Normal);

        // 复位后验证 Button 2 完全不受影响（状态不串号）
        assert_eq!(mgr.visual_for(2), ButtonVisual::Normal);
    }

    /// `visual_for` 是渲染判据（`Blocked > Locked > Focus`），必须与
    /// [`RatButtonEntry::visual`] 这个**事件状态**判据在除「已锁定且被聚焦」以外的
    /// 所有组合上给出同一答案；那个唯一分岐要**显式钉住**（详见 [`priority_visual`]。
    #[test]
    fn visual_for_agrees_with_entry_visual_except_when_locked_and_focused() {
        use super::VisualAvailability as V;
        // 启用/禁用 × 锁定 × 聚焦 × 缺图 = 穷举 2*2*2*3 种组合
        for enabled in [true, false] {
            for focused in [true, false] {
                for locked in [true, false] {
                    for avail in [
                        V::ALL,
                        V::NONE,
                        V {
                            focus: true,
                            lock: false,
                            block: true,
                        },
                    ] {
                        let event = select_button_visual(enabled, focused, locked, avail);
                        let render = priority_visual(enabled, focused, locked, avail);
                        assert_eq!(
                            event, render,
                            "enabled={enabled} focused={focused} locked={locked}"
                        );
                    }
                }
            }
        }
    }

    /// `visual_for` 与 `RatButtonEntry::visual_texture_name` 在同一种状态下
    /// 必须给出同一张贴图名（`visual_for` 是它的投影，不是另一套规则）。
    #[test]
    fn visual_texture_for_matches_entry_visual_texture_name() {
        let objs = [("ptbtn00.t32", 3, 0x3002, (10, 10), (40, 20))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // 常态：就是基础贴图名本身
        assert_eq!(mgr.visual_texture_for(3).as_deref(), Some("ptbtn00.t32"));
        assert_eq!(mgr.visual_for(3), ButtonVisual::Normal);

        // 悬停：`%sf`
        mgr.on_mouse_move(&plan, &rat, 15.0, 15.0, false);
        assert_eq!(mgr.visual_for(3), ButtonVisual::Focus);
        assert_eq!(mgr.visual_texture_for(3).as_deref(), Some("ptbtn00f.t32"));

        // 禁用：`%sb`
        mgr.enable_button(3, false);
        assert_eq!(mgr.visual_for(3), ButtonVisual::Blocked);
        assert_eq!(mgr.visual_texture_for(3).as_deref(), Some("ptbtn00b.t32"));

        // 启用 + 锁定：两边都是 `%sl`（此处无分岐）
        assert!(mgr.enable_button(3, true));
        assert!(mgr.lock_button(3, true));
        mgr.clear_focus();
        let entry = mgr.button(3).expect("按钮已注册");
        assert_eq!(mgr.visual_for(3), entry.visual());
        assert_eq!(
            mgr.visual_texture_for(3).as_deref(),
            Some(entry.visual_texture_name().as_str())
        );
        assert_eq!(mgr.visual_texture_for(3).as_deref(), Some("ptbtn00l.t32"));

        // 未注册的按钮没有变体名（**不是**空串，免得调用方拿空名字去查纹理）
        assert_eq!(mgr.visual_texture_for(999), None);
    }

    /// `on_mouse_move_reported` 必须让调用方知道焦点「从谁变到谁」，
    /// 且只有**新获得焦点**时才该播悬停音效（`0x484A(0,0)` → `PlaySysSE(0)`）。
    ///
    /// 依据 `docs/97` §1.3(1)：`SetFocus` 发 `0x484A(0, 0)`；`KillFocus` **不发**。
    #[test]
    fn mouse_move_reports_focus_transitions_for_the_hover_sound() {
        let objs = [
            ("b1.t32", 1, 0x1002, (10, 10), (40, 20)),
            ("b2.t32", 2, 0x1002, (100, 10), (40, 20)),
        ];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // 空白 → 按钮 1：Entered(1)，要播悬停音效
        let c = mgr.on_mouse_move_reported(&plan, &rat, 500.0, 400.0, false);
        assert_eq!(c, FocusChange::None);
        assert!(!c.should_play_hover());

        let c = mgr.on_mouse_move_reported(&plan, &rat, 15.0, 15.0, false);
        assert_eq!(c, FocusChange::Entered(1));
        assert_eq!(c.entered(), Some(1));
        assert!(c.should_play_hover());
        assert!(c.changed());

        // 同一按钮上再移动：不重复播（原版命中已聚焦按钮时直接返回）
        let c = mgr.on_mouse_move_reported(&plan, &rat, 20.0, 20.0, false);
        assert_eq!(c, FocusChange::None);
        assert!(!c.should_play_hover());

        // 1 → 2：Moved，要播（SetFocus 切了目标）
        let c = mgr.on_mouse_move_reported(&plan, &rat, 110.0, 15.0, false);
        assert_eq!(c, FocusChange::Moved { from: 1, to: 2 });
        assert_eq!(c.entered(), Some(2));
        assert!(c.should_play_hover());

        // 2 → 空白：Left，**不播**
        let c = mgr.on_mouse_move_reported(&plan, &rat, 500.0, 400.0, false);
        assert_eq!(c, FocusChange::Left { from: 2 });
        assert_eq!(c.entered(), None);
        assert!(!c.should_play_hover());
        assert!(c.changed());

        // 被抑制（淡入 / 键盘插值）时不许改焦点、也不许报变化
        assert_eq!(
            mgr.on_mouse_move_reported(&plan, &rat, 15.0, 15.0, true),
            FocusChange::None
        );
        assert_eq!(mgr.focused_id(), None);
    }

    /// 禁用（Blocked）的按钮**不能**获得焦点：悬停到它上面既不改焦点也不播音效。
    ///
    /// 依据 `docs/97` §1.3(3)：`EnableRatButton(id, 0)` 在有 `%sb` 时会清
    /// `bit1|bit4`（`and ecx, 0xFFFFFFED`），即「禁止获焦点」。
    #[test]
    fn disabled_button_never_enters_focus() {
        let objs = [
            ("b1.t32", 1, 0x3000, (10, 10), (40, 20)),
            ("b2.t32", 2, 0x3000, (100, 10), (40, 20)),
        ];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        assert!(mgr.enable_button(2, false));
        let c = mgr.on_mouse_move_reported(&plan, &rat, 110.0, 15.0, false);
        assert_eq!(c, FocusChange::None);
        assert_eq!(mgr.focused_id(), None);
        assert_eq!(mgr.visual_for(2), ButtonVisual::Blocked);

        // 移回可用按钮时可以正常获得焦点
        let c = mgr.on_mouse_move_reported(&plan, &rat, 15.0, 15.0, false);
        assert_eq!(c, FocusChange::Entered(1));
    }

    /// 键盘导航：`cycle_focus(+1)` 逐个向后走、末尾绕回开头，`-1` 反向。
    ///
    /// 依据 `docs/97` §1.3(4)：`0x620934C0(dir)` 环形查找下一个 `CanFocus` 按钮。
    #[test]
    fn cycle_focus_walks_the_focusable_buttons_in_a_ring() {
        let objs = [
            ("b1.t32", 1, 0x3000, (10, 10), (20, 20)),
            ("b2.t32", 2, 0x3000, (40, 10), (20, 20)),
            ("b3.t32", 3, 0x3000, (70, 10), (20, 20)),
        ];
        let rat = build_test_rat(&objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // 无焦点时向后从第一个开始，向前从最后一个开始
        assert_eq!(mgr.cycle_focus(1), FocusChange::Entered(1));
        assert!(mgr.visual_for(1) == ButtonVisual::Focus);
        assert_eq!(mgr.cycle_focus(1), FocusChange::Moved { from: 1, to: 2 });
        assert_eq!(mgr.visual_for(1), ButtonVisual::Normal);
        assert_eq!(mgr.visual_for(2), ButtonVisual::Focus);
        assert_eq!(mgr.cycle_focus(1), FocusChange::Moved { from: 2, to: 3 });
        // 末尾绕回开头
        assert_eq!(mgr.cycle_focus(1), FocusChange::Moved { from: 3, to: 1 });
        // 反向：1 → 3
        assert_eq!(mgr.cycle_focus(-1), FocusChange::Moved { from: 1, to: 3 });

        // 清零后反向首次：从最后一个开始
        mgr.clear_focus();
        assert_eq!(mgr.cycle_focus(-1), FocusChange::Entered(3));

        // 禁用的按钮被跳过
        mgr.enable_button(2, false);
        mgr.clear_focus();
        assert_eq!(mgr.cycle_focus(1), FocusChange::Entered(1));
        assert_eq!(mgr.cycle_focus(1), FocusChange::Moved { from: 1, to: 3 });

        // 全部禁用：只禁 2，还剩 1/3；再把 1、3 也禁掉
        mgr.enable_button(1, false);
        mgr.enable_button(3, false);
        mgr.clear_focus();
        assert_eq!(mgr.cycle_focus(1), FocusChange::None);

        // 管理器失活时也不许移动焦点
        assert!(mgr.enable_button(1, true));
        mgr.set_active(false);
        assert_eq!(mgr.cycle_focus(1), FocusChange::None);
    }

    /// `focus_button` 可以指定焦点，但对「已是焦点」/「不可聚焦」都返回 None。
    #[test]
    fn focus_button_respects_can_focus_and_never_replays_the_sound() {
        let objs = [
            ("b1.t32", 1, 0x1002, (10, 10), (20, 20)),
            ("b2.t32", 2, 0x1002, (40, 10), (20, 20)),
        ];
        let rat = build_test_rat(&objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        assert_eq!(mgr.focus_button(9), FocusChange::None);
        assert_eq!(mgr.focus_button(1), FocusChange::Entered(1));
        // 已经是焦点：不重复发（否则按住方向键会一直响）
        assert_eq!(mgr.focus_button(1), FocusChange::None);
        assert_eq!(mgr.focus_button(2), FocusChange::Moved { from: 1, to: 2 });

        // 禁用后不可聚焦；焦点被清掉后也无法再指过去
        assert!(mgr.enable_button(2, false));
        assert_eq!(mgr.focused_id(), None);
        assert_eq!(mgr.focus_button(2), FocusChange::None);
        assert_eq!(mgr.focused_id(), None);
    }

    #[test]
    fn drag_off_on_lbutton_down_move_up_clears_focus_and_suppresses_commit() {
        let objs = [("btn.t32", 5, 0x4000, (10, 10), (50, 30))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // Move onto button, press LMB -> captured & focused
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, false), Some(5));
        assert!(mgr.on_lbutton_down(false));
        assert!(mgr.is_capturing());

        // M1 edge case: OnMouseMove does NOT check bit1 capture! Moving off clears focus.
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 200.0, 200.0, false), None);
        assert_eq!(mgr.focused_id(), None);
        // Releasing outside does NOT dispatch click, and releases capture
        assert_eq!(mgr.on_lbutton_up(false), None);
        assert!(!mgr.is_capturing());

        // Drag off and drag back onto the button before release -> DOES dispatch click
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, false), Some(5));
        assert!(mgr.on_lbutton_down(false));
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 200.0, 200.0, false), None);
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 25.0, 25.0, false), Some(5));
        let commit = mgr
            .on_lbutton_up(false)
            .expect("dragging back onto button before release commits");
        assert_eq!(commit.button_id, 5);
        assert_eq!(commit.click_sound_index(), Some(2));
    }

    #[test]
    fn on_rbutton_down_cancels_pending_lbutton_capture() {
        let objs = [("btn.t32", 7, 0x3000, (10, 10), (50, 30))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        // RButton without LButton capture does nothing
        assert!(!mgr.on_rbutton_down(false));

        // LButtonDown + RButtonDown cancels capture so LButtonUp does NOT commit
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, false), Some(7));
        assert!(mgr.on_lbutton_down(false));
        assert!(mgr.is_capturing());
        assert!(mgr.on_rbutton_down(false));
        assert!(!mgr.is_capturing());
        assert_eq!(mgr.on_lbutton_up(false), None);
    }

    #[test]
    fn suppressed_fade_in_or_warp_blocks_mouse_input() {
        let objs = [("btn.t32", 1, 0x3000, (10, 10), (50, 30))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);

        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, true), None);
        assert!(!mgr.on_lbutton_down(true));
        assert_eq!(mgr.click_at(&plan, &rat, 20.0, 20.0, true), None);
    }

    #[test]
    fn exclusive_mode_and_set_focus_rat_block_non_exclusive_managers() {
        let normal_objs = [("norm.t32", 1, 0x3000, (0, 0), (100, 100))];
        let normal_rat = build_test_rat(&normal_objs);
        let normal_plan = plan_for(&normal_rat, &normal_objs);
        let mut normal_mgr = RatButtonManager::from_rat(&normal_rat);

        let modal_objs = [("modal.t32", 91, 0x3000, (200, 200), (80, 40))];
        let modal_rat = build_test_rat(&modal_objs);
        let modal_plan = plan_for(&modal_rat, &modal_objs);
        let mut modal_mgr = RatButtonManager::from_rat(&modal_rat);

        // Non-exclusive: SetFocusRat fails
        assert!(!modal_mgr.is_exclusive());
        assert!(!modal_mgr.set_focus());

        // Activate exclusive mode on modal_mgr
        modal_mgr.set_exclusive_mode(true);
        assert!(modal_mgr.is_exclusive());
        assert!(modal_mgr.set_focus());
        assert!(!normal_mgr.can_receive_input(true));
        assert!(modal_mgr.can_receive_input(true));

        // Clicking inside normal_mgr's coordinates MUST be blocked while exclusive modal_mgr exists!
        let hit_when_modal = route_click_exclusive(
            &mut [
                (&mut normal_mgr, &normal_plan, &normal_rat),
                (&mut modal_mgr, &modal_plan, &modal_rat),
            ],
            20.0,
            20.0,
            false,
        );
        assert_eq!(
            hit_when_modal, None,
            "exclusive manager must block all clicks to normal managers"
        );

        // Clicking inside modal_mgr succeeds
        let hit_modal = route_click_exclusive(
            &mut [
                (&mut normal_mgr, &normal_plan, &normal_rat),
                (&mut modal_mgr, &modal_plan, &modal_rat),
            ],
            210.0,
            210.0,
            false,
        );
        assert_eq!(hit_modal.map(|(i, c)| (i, c.button_id)), Some((1, 91)));

        // Disabling exclusive mode restores normal_mgr
        modal_mgr.set_exclusive_mode(false);
        assert!(!modal_mgr.is_exclusive());
        let hit_normal = route_click_exclusive(
            &mut [
                (&mut normal_mgr, &normal_plan, &normal_rat),
                (&mut modal_mgr, &modal_plan, &modal_rat),
            ],
            20.0,
            20.0,
            false,
        );
        assert_eq!(hit_normal.map(|(i, c)| (i, c.button_id)), Some((0, 1)));
    }

    #[test]
    fn bit2_suppress_move_does_not_swallow_lbutton_up() {
        let objs = [("btn.t32", 1, 0x3000, (0, 0), (64, 32))];
        let rat = build_test_rat(&objs);
        let plan = plan_for(&rat, &objs);
        let mut mgr = RatButtonManager::from_rat(&rat);
        mgr.set_active(true);

        // 先正常把焦点移到按钮 1 上
        assert_eq!(mgr.on_mouse_move(&plan, &rat, 20.0, 20.0, false), Some(1));
        // bit2（suppress_move=true）但 bit3 未置位（forbid_release=false）：
        // 指针移动到空白处应被抑制，但松开左键仍能提交当前焦点按钮
        let commit = mgr.click_at_split(&plan, &rat, 500.0, 500.0, true, false);
        assert_eq!(commit.map(|c| c.button_id), Some(1));
    }
}
