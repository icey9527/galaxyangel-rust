//! 输入语义层：把窗口库的原始事件翻成**游戏语义**，并做坐标换算。
//!
//! # 为什么要这一层
//!
//! `window.rs` 之前是封闭的：事件只有「关窗 / Esc / 改尺寸 / 重绘」四种，
//! 画面算一次就再也不变。上层（`apps/desktop`）因此无法让 ADV 被点击推进，
//! 也做不出会动的菜单。
//!
//! 本模块提供两件事：
//!
//! 1. [`InputEvent`] —— 与 winit 解耦的语义事件。**上层不用 import winit**
//!    （`apps/desktop` 的 `Cargo.toml` 里确实没有 winit 依赖）。
//! 2. [`Viewport`] / [`to_game_coords`] —— 窗口像素 ↔ 逻辑坐标换算。
//!
//! # 坐标换算的**事实依据**（不是猜的）
//!
//! 渲染侧的换算在顶点着色器里（`renderer.rs` 的 `SHADER`），参数由
//! [`ViewTransform`] 算好：
//!
//! ```text
//! 表面像素 = 逻辑坐标 * scale + offset
//! scale    = min(surface_w / logical_w, surface_h / logical_h)
//! offset   = 居中后剩下的黑边（左右或上下）
//! ```
//!
//! 鼠标必须走**同一组** `scale/offset`，否则「画到哪」与「点到哪」会错位。
//! 所以 [`Viewport`] 不是另写一份数学，而是 [`ViewTransform`] 的一个
//! 「矩形视图」适配层（[`Viewport::from_view`]）——`window.rs` 直接拿
//! 渲染器当前生效的那个变换来构造它，**单一事实来源**。
//!
//! # 为什么黑边外的点返回 `None` 而不是 clamp
//!
//! 黑边是「画面之外」而不是「画面边缘的延伸」。clamp 会把黑边上的每一像素
//! 都变成一条贴着画面边缘的假点击（ADV 里就是「点黑边 = 点正文框最右列」），
//! 而且无法与真实点击区分。返回 `None` 让上层**明确知道「这次点击不算」**，
//! 这是可以表达的信息量更大的选择；需要 clamp 语义的调用方可以自己
//! `unwrap_or((0.0, 0.0))` 或在边界上做自己的处理。

use winit::event::{ElementState, MouseButton, MouseScrollDelta};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::renderer::ViewTransform;
use crate::logical_size;

/// 物理像素里一行滚轮折算多少像素（`PixelDelta` 分支用）。
///
/// 触控板走 `PixelDelta`（像素增量），鼠标滚轮走 `LineDelta`（行增量）。
/// 这个常量只影响触控板的手感：40 px/行 是 Windows 上常见的「一行」高度，
/// 取它能让触控板与滚轮在 backlog 翻页时步长接近。**不影响** LineDelta 的鼠标。
const PIXELS_PER_WHEEL_LINE: f32 = 40.0;

// ---------------------------------------------------------------------------
// 语义事件
// ---------------------------------------------------------------------------

/// 游戏语义的输入事件（与具体窗口库解耦）。
///
/// `Copy`：事件都是几个 f32 / i32，按值传递最省事，也让调用方可以在
/// `match` 之后继续用同一个值（例如先记日志再分发）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    /// 确认：**回车**（不是空格）。
    ///
    /// **左键不在这里**，左键走 [`InputEvent::Click`]（带位置），理由见那里。
    ///
    /// # 为什么不含空格
    ///
    /// [A] 原版空格是「切换 UI 显隐」，不是推进对白。
    /// 见 [`InputEvent::ToggleUi`] 的注释与 `docs/31-输入映射.md` §3.1。
    Confirm,
    /// 取消：**Esc 短按**。
    ///
    /// ⚠ **右键不在这里** —— 右键走 [`InputEvent::PointerCancel`]。
    /// 两者第一步相同（Backlog 开着都先退 Backlog），但 Esc 的级联最后一步是
    /// **进菜单**，右键是**切 UI 显隐**，合并成一个事件必然错一种。
    ///
    /// 注意 Esc 是否还兼作「退出」由 [`App::exit_on_escape`](crate::App::exit_on_escape)
    /// 决定：默认 `true` 保持旧行为（Esc 直接退出），关掉后 Esc 才只发本事件。
    Cancel,
    /// 方向：上
    Up,
    /// 方向：下
    Down,
    /// 方向：左
    Left,
    /// 方向：右
    Right,
    /// **Tab**（不带 Shift）：舰内游走 map 的按钮焦点「下一个」。
    ///
    /// 原版 `0x410AF0`（map KeyDown，vtable[14]）case 9：`GetAsyncKeyState(16)` 无 Shift →
    /// `sub_4026E0`（next，仅在按钮管理器状态 3 即 Armed 时动作）。与方向键/Enter 同属
    /// 「map 键盘焦点环」；ADV 正文/选项框目前**不消费**它（`tests/input_audit.rs` 登记为 Partial）。
    Tab,
    /// **Shift+Tab**：舰内游走 map 的按钮焦点「上一个」（`0x410AF0` case 9 + `HIBYTE(GetAsyncKeyState(16))`
    /// → `sub_402670` prev）。Shift 状态由窗口层 `WindowEvent::ModifiersChanged` 跟踪，在派发前把
    /// 同一物理按键的 [`InputEvent::Tab`] 换成本变体（`key_to_input` 本身不带修饰键参数）。
    BackTab,
    /// 切换 UI 显隐 —— 原版的**空格**。
    ///
    /// # 原版证据
    ///
    /// `0x423A47` 是跳转表 `cases 5,6,8` 里的第一项：
    ///
    /// ```asm
    /// 0x423A45  mov  eax, edi      ; edi = 按键码
    /// 0x423A47  sub  eax, 20h      ; 0x20 = Space
    /// 0x423A4A  jz   loc_423A01
    /// ```
    ///
    /// 而 `loc_423A01` 处：
    ///
    /// ```asm
    /// 0x423A01  mov  cl, [esi+0F148h]   ; cl = ui_enabled
    /// 0x423A07  test cl, cl
    /// 0x423A09  setz dl                 ; dl = !ui_enabled
    /// 0x423A0F  call sub_42B010         ; 设置显隐
    /// ```
    ///
    /// 即「把 `ui_enabled` 取反再设置」—— 标准的显示/隐藏切换。
    ToggleUi,
    /// **鼠标右键**：原版 `sub_423E30` 的「按状态分派」事件。
    ///
    /// # 为什么**不能**复用 [`InputEvent::Cancel`]（也不能复用 `ToggleUi`）
    ///
    /// Esc 与右键的投递链是**两条不同的虚表槽**：
    ///
    /// * Esc（`WM_KEYDOWN`）→ `0x4239D0` → `0x423C02` 的四级级联；
    /// * 右键（`WM_RBUTTONUP`）→ ADV 虚表槽 `0x4D4650`（`+0x90`）→ `sub_42BAA0`
    ///   → `sub_423E30`。
    ///
    /// 两者**只有第一步相同**，后面每一步都不一样：
    ///
    /// | 判据（按原版顺序先到先得） | Esc `0x423C02` | 右键 `0x423E30` |
    /// |---|---|---|
    /// | ① `adv+0x130 == 0x10`（Backlog 开着） | 关 Backlog，ret | 关 Backlog，ret（`sub_425DA0`） |
    /// | ② UI 关着（`adv+0xF148 == 0`） | **打开 UI**，ret | ——（并入 ④：状态 5..8 时置 1） |
    /// | ③ 自动播页开着 | 关自动，ret | **仅当 UI 也开着**：关自动，ret（`0x00423E6C`） |
    /// | ④ 其余 | **进菜单**（`adv+0x13C = 1`，切 menu 场景） | **状态 5..8 才切 UI 显隐**；其余直接返回 |
    ///
    /// ⇒ 合并成一个事件必然错一种：
    ///
    /// * 若右键发 [`InputEvent::Cancel`]：常规对白里按右键会**弹出暂停菜单**；
    /// * 若右键发 [`InputEvent::ToggleUi`]（本 crate 2026-12 之前的写法）：
    ///   Backlog 开着时按右键会**直接隐藏 UI**、而不是退出 Backlog ——
    ///   这正是玩家报的「上面点右键会直接把它隐藏掉，而不会返回」。
    ///
    /// # 名字的来历
    ///
    /// 原版没有「事件名」，`PointerCancel` 是移植侧取的：
    /// `Pointer` 标输入来源（鼠标指针，区别于键盘的 Esc），
    /// `Cancel` 标它与 Esc 共享第 ① 步「先退出最上层」，
    /// 但**不是同一个语义** —— 分派之后完全不同，所以必须是独立变体。
    ///
    /// 逐模式消费见 `apps/desktop/src/modes/adv/mod.rs` 的 `handle_pointer_cancel`
    /// （照抄 `sub_423E30` 的伪 C）。证据：`docs/63-鼠标右键语义.md` §十、
    /// `docs/31-输入映射.md` §3.2。
    PointerCancel,
    /// 切换自动播放 —— 原版的 **A** 键。
    ///
    /// # 原版证据
    ///
    /// `0x423BD9` 落在跳转表 `default case` 上：
    ///
    /// ```asm
    /// 0x423BD9  cmp  edi, 41h ; 'A'
    /// 0x423BDC  jnz  short loc_423C02
    /// 0x423BDE  mov  eax, [esi+4]
    /// 0x423BE9  mov  edi, [ecx+2E8h]    ; 自动模式相关字段
    /// ```
    ///
    /// # 为什么单独建模
    ///
    /// 这是**唯一**一个「字母键有游戏语义」的例子，而且与方向键冲突：
    /// 把 `A` 当「左」会让玩家按 A 想左移却开成自动播放。
    ToggleAuto,
    /// backlog（历史记录）**上翻一条**，也兼作「打开 backlog」。
    ///
    /// # 原版证据
    ///
    /// 同一张跳转表的第二项（`0x423A4D`，`0x21` = PageUp）：
    /// 去 `0x423AFF` 打开 backlog；已在 backlog 内（state 16）则
    /// 去 `sub_425970` 翻上一条。
    ///
    /// 原版**用同一个键**做「打开」和「上翻」，靠当前 state 区分，
    /// 所以这里也只建模成一个事件，由上层按状态解释。
    BacklogPrev,
    /// backlog **下翻一条**（`0x423B6C`，`0x22` = PageDown → `sub_425A70`）。
    BacklogNext,
    /// 快进（加速文本与动画）的**按住状态**。
    ///
    /// # 为什么不像别的事件那样只发「按下」
    ///
    /// 原版拿 Ctrl 当**持续态**：15 处调用点全部形如
    /// `if (ctrl_held) speed = 10;`，抬起就必须变回来。
    /// 这是本枚举里**唯一**需要抬起事件的情形，见 [`key_to_input`]。
    SkipHeld(bool),
    /// 鼠标位置（**游戏坐标 640×480**，已从窗口像素换算）。
    PointerMove {
        /// 游戏 X，`0..640`
        x: f32,
        /// 游戏 Y，`0..480`
        y: f32,
    },
    /// 鼠标指针离开窗口客户区（`WindowEvent::CursorLeft`）。
    PointerLeave,
    /// 鼠标左键**按下**（真窗口 `WM_LBUTTONDOWN`，游戏坐标 640×480）。
    ///
    /// 原版按下与松开是两条独立消息：`CApp::OnLButtonDown` → `CGMan::OnLButtonDown` → 场景
    /// `OnLButtonDown`（地图类 `0x4023F0`）。舰内游走 map 的按钮管理器按下只把 `this[13]` 3→4
    /// （Pressed）、`SetCapture`，**不确认**；按住期间 `PointerMove` 仍轮询焦点（拖到别的按钮
    /// 松开确认新的那个，拖出松开取消）。`Click` 仍是给其余界面的一次性「点击」语义（松开时由
    /// 窗口层经 [`MouseButtonTracker`] 合成）；地图在 `AdvScene` 闸门里忽略 `Click`，只认
    /// `PointerDown`/`PointerUp`。`MapScene::handle(Click)` 仍保留 = down+up+poll 供旧测试。
    PointerDown {
        /// 游戏 X，`0..640`
        x: f32,
        /// 游戏 Y，`0..480`
        y: f32,
    },
    /// 鼠标左键**松开**（真窗口 `WM_LBUTTONUP`，游戏坐标 640×480）。
    ///
    /// 地图 `sub_4024B0`：仅 `this[13]==4`（Pressed）时动作 → 松开瞬间重新命中，命中==焦点且
    /// 可用 → `this[13]=5`（Released；下一次 tick 5→6 → phase 3 淡出），否则 `this[13]=3` 取消。
    /// 松开点移出视口/客户区时坐标在画面外（`hit_button` 必然 `None` → 取消）。
    PointerUp {
        /// 游戏 X（可在 `0..640` 之外，表示松开在视口外）
        x: f32,
        /// 游戏 Y（可在 `0..480` 之外）
        y: f32,
    },
    /// 鼠标左键点击（**游戏坐标 640×480**）。
    ///
    /// 语义 = 一次完整的点击（按下+松开），供 ADV/菜单/选项框等其余界面使用；窗口层现在在
    /// **松开**时合成它（若这次左键按下被记录过），坐标取**按下点**（与旧实现按下时发出的
    /// `Click` 相同）。地图不用它做按下/松开状态机，而是消费 [`InputEvent::PointerDown`] /
    /// [`InputEvent::PointerUp`]（真窗口路径）；直接调用 `MapScene::handle(Click)` 仍保留
    /// 兼容（= down+up+poll）。
    ///
    /// # 为什么不额外再发一个 [`InputEvent::Confirm`]
    ///
    /// 左键在语义上确实等于「确认」，但一次点击发两个事件会逼上层去重，
    /// 漏了就是「点一下推进两句台词」。所以一个物理动作 = 一个事件：
    /// 需要「确认」语义的地方**同时匹配 `Confirm` 与 `Click`** 即可
    /// （ADV 推进就是这样用的）。
    Click {
        /// 游戏 X，`0..640`
        x: f32,
        /// 游戏 Y，`0..480`
        y: f32,
    },
    /// 滚轮。
    ///
    /// 正值 = 向上滚（winit 的 `LineDelta` 正 y 表示内容向下移，即视点向上翻），
    /// 负值 = 向下滚。
    ///
    /// # 原版**有**滚轮（我早期文档写反了）
    ///
    /// 早先这里写着「exe 里没有 `WM_MOUSEWHEEL` 的任何比较、`CGMan` 也没有
    /// `OnMouseWheel` 导出，所以原版没有滚轮」。**这个结论是错的**，两层都错：
    ///
    /// * `IksApp.dll` 导出了 `OnMouseWheel`，占据窗口 vtable 的 `+0x4C` 槽；
    /// * exe 的子类 vtable 在 `0x4D36C0`，它的 `+0x4C` 槽是**实函数 `0x4048A0`**，
    ///   不是空桩。反汇编（MCP 实测）：
    ///
    /// ```text
    /// 0x4048A0  test byte ptr [ecx+344h], 1   ; 一个开关位，关着就直接返回
    /// 0x4048A7  jz   locret_4048D2
    /// 0x4048A9  mov  eax, [ecx+314h]          ; 当前子对象，空则返回
    /// 0x4048AF  test eax, eax
    /// 0x4048B1  jz   locret_4048D2
    /// 0x4048B3  mov  eax, [ecx+310h]          ; 容器
    /// 0x4048B9  mov  ecx, [eax]
    /// 0x4048C4  mov  ecx, [ecx+18h]
    /// 0x4048CF  call dword ptr [edx+48h]      ; 三级转发到内层 vtable +0x48
    /// ```
    ///
    /// 也就是说：**开关打开 + 有当前对象** 时，滚轮会被转发给场景对象的
    /// `+0x48` 槽。原版到底有没有用它翻 backlog，取决于那个开关位与
    /// 内层 `+0x48` 的实现 —— 这一层还没查。
    ///
    /// 所以这个事件**可能**是原版行为，只是我还没确认到消费端。
    /// 在查清之前：保留事件，但**不**把它当作 `PageUp`/`PageDown` 的等价物。
    /// 参考 `docs/39-Iks基础层核对.md` §7.3 / §8.1。
    Wheel {
        /// 行数增量（`PixelDelta` 已折算成行，见 [`wheel_to_lines`]）
        delta: i32,
    },
    /// **SLG 战斗原始键码**（Windows VK，按下边沿；Shift 按住时 bit15=0x8000）。
    ///
    /// 原版 SLG 的 `sub_417A60`（0x417A60，docs/185 §4）直接读 `WM_KEYDOWN` 的 VK：
    /// `C` 切 cam1↔cam2、小键盘 2/4/6/8 平移、小键盘 +/− 缩放、Space 对焦、0..5 选 AW、
    /// H/M/A/F/G/S/R/I/O 下达指令。ADV/map 的语义映射表原本没有这些键（也没有修饰键信息）。
    /// 本仓既有键仍走原语义（方向键/Enter/Esc/A/Space 等），本变体只补 SLG 关心的键，
    /// **只在按下（Pressed）边沿产生**（小键盘平移/缩放允许系统自动重复；其余仅首次按下），
    /// 只有 `SlgScene::handle` 消费，其它模式忽略 → 不改 ADV/map/标题行为。
    SlgKey(u16),
    /// 真的要退出：窗口关闭按钮，或 `exit_on_escape = true` 时的 Esc。
    Quit,
}

impl InputEvent {
    /// 列出所有变体的名字（**穷尽 `match`，新增变体会编译失败**）。
    ///
    /// # 为什么需要这个
    ///
    /// 2026-12 用户报「原版 Esc 是调出菜单而不是退出」，暴露出一个结构性问题：
    /// `docs/31-输入映射.md` 里 61 行按键表早就逆好了，但代码只实现了其中一部分，
    /// **文档与代码之间没有任何对齐检查**，于是逆向成果在实现阶段被静默丢弃。
    ///
    /// 这个函数是那道检查的锚点：`apps/desktop/tests/input_audit.rs` 用它
    /// 拿到「枚举里到底有哪些事件」，逐个核对「ADV 有没有处理 / 有没有登记为未实现」。
    ///
    /// # 为什么不用 `strum` 之类的反射
    ///
    /// 本 crate 的格式层零外部依赖，`rt-gfx` 也只依赖 `winit`/`wgpu`。
    /// 更关键的是：**手写穷尽 `match` 在编译期就会因新增变体失败**，
    /// 比任何运行时反射都早。反射方案反而会让「忘记登记」变成运行时才暴露。
    pub const ALL_NAMES: &'static [&'static str] = &[
        "Confirm",
        "Cancel",
        "Up",
        "Down",
        "Left",
        "Right",
        "Tab",
        "BackTab",
        "ToggleUi",
        "PointerCancel",
        "ToggleAuto",
        "BacklogPrev",
        "BacklogNext",
        "SkipHeld",
        "PointerMove",
        "PointerLeave",
        "PointerDown",
        "PointerUp",
        "Click",
        "Wheel",
        "SlgKey",
        "Quit",
    ];

    /// 变体名（用于审计与日志）。
    ///
    /// ⚠ 加新变体后**这个 `match` 会编译失败**，逼你同时更新 [`Self::ALL_NAMES`]。
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Confirm => "Confirm",
            Self::Cancel => "Cancel",
            Self::Up => "Up",
            Self::Down => "Down",
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Tab => "Tab",
            Self::BackTab => "BackTab",
            Self::ToggleUi => "ToggleUi",
            Self::PointerCancel => "PointerCancel",
            Self::ToggleAuto => "ToggleAuto",
            Self::BacklogPrev => "BacklogPrev",
            Self::BacklogNext => "BacklogNext",
            Self::SkipHeld(_) => "SkipHeld",
            Self::PointerMove { .. } => "PointerMove",
            Self::PointerLeave => "PointerLeave",
            Self::PointerDown { .. } => "PointerDown",
            Self::PointerUp { .. } => "PointerUp",
            Self::Click { .. } => "Click",
            Self::Wheel { .. } => "Wheel",
            Self::SlgKey(_) => "SlgKey",
            Self::Quit => "Quit",
        }
    }
}

// ---------------------------------------------------------------------------
// 视口与坐标换算
// ---------------------------------------------------------------------------

/// 「逻辑画面」在窗口内区里占据的矩形（窗口物理像素）。
///
/// 等比缩放 + 居中，多出来的部分就是黑边。见模块文档「坐标换算的事实依据」。
///
/// # 与 [`ViewTransform`] 的关系
///
/// 这里**不重复**缩放数学：`x/y/w/h` 就是 [`ViewTransform::image_rect`] 的
/// 逐字段拷贝，`scale()` 就是它的 `scale`。保留这个类型是为了让输入侧与渲染侧
/// 的**数值来源唯一**（[`Viewport::from_view`]），同时不给调用方塞进
/// `surface_w` / `logical_w` 这些它用不到的字段。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// 左上角 X（窗口物理像素）
    pub x: f32,
    /// 左上角 Y（窗口物理像素）
    pub y: f32,
    /// 宽（窗口物理像素）
    pub w: f32,
    /// 高（窗口物理像素）
    pub h: f32,
    /// 等比缩放系数（逻辑像素 → 窗口物理像素），x/y 共用
    pub scale: f32,
}

impl Viewport {
    /// 从渲染器当前生效的视口变换派生 —— **正常路径只有这一个构造方式**。
    ///
    /// `window.rs` 每帧用 `renderer.view()` 喂它，于是鼠标换算与画面
    /// 用的是同一组 `scale/offset`：改了缩放/黑边，两边一起改，不可能漂移。
    pub fn from_view(v: &ViewTransform) -> Self {
        let r = v.image_rect();
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
            scale: v.scale,
        }
    }

    /// 按「逻辑分辨率 + 窗口尺寸」直接构造（等价于 `letterbox` 后取矩形）。
    ///
    /// `logical` 传当前逻辑分辨率（[`crate::logical_size`]），**不是**写死的 640×480 ——
    /// 高清 mod 换了逻辑分辨率之后，这个参数必须跟着变，否则画面与鼠标会错位。
    pub fn fit_with(logical: (u32, u32), window_w: u32, window_h: u32) -> Self {
        Self::from_view(&ViewTransform::letterbox(
            logical.0, logical.1, window_w, window_h,
        ))
    }

    /// 用**当前全局逻辑分辨率**把 `(逻辑, 窗口宽, 窗口高)` 里的逻辑部分补上。
    ///
    /// 旧签名是 `Viewport::fit(window_w, window_h)`（隐含逻辑 640×480）。
    /// 高清 mod 换了逻辑分辨率后那个隐含前提就不成立了 —— 所以默认值改成
    /// 从 [`crate::logical_size`] 读：调用点不必改，行为自动跟着逻辑分辨率走。
    pub fn fit(window_w: u32, window_h: u32) -> Self {
        Self::fit_with(logical_size(), window_w, window_h)
    }

    /// **改造前的事实行为**：逻辑坐标 1:1 等于窗口物理像素、原点左上、不缩放。
    ///
    /// 与 [`Viewport::fit`] 的区别只在窗口不是逻辑尺寸时：这里不缩放，
    /// 画面永远只占窗口左上角那一块（窗口拉大后右边和下边空着）。
    ///
    /// 保留它有两个用途：① `App::scale_to_window(false)` 能把缩放关掉、
    /// 退回改造前的老行为；② 测试里需要一个「不缩放」的显式参照。
    pub fn pixel_exact(logical: (u32, u32)) -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            w: logical.0.max(1) as f32,
            h: logical.1.max(1) as f32,
            scale: 1.0,
        }
    }

    /// 窗口像素 → 逻辑像素的缩放系数 `(sx, sy)`。
    ///
    /// 等比缩放时两者相等（本类型只有这一个 `scale` 字段，结构上不可能不等）。
    /// 保留元组返回是因为有调用点按元组取用；将来做「拉伸填满」时这里会分叉。
    pub fn scale(&self) -> (f32, f32) {
        (self.scale, self.scale)
    }

    /// 该点是否落在视口内（黑边上返回 `false`）。
    ///
    /// 用**半开区间** `[x, x+w)`：右/下边界那一列像素已经属于黑边，
    /// 这样换算出来的逻辑坐标严格落在 `0..logical_w` / `0..logical_h`，
    /// 正好是 `Vec` 下标与逻辑缓冲区能接受的范围。
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    /// 窗口像素 → 逻辑坐标。落在黑边上返回 `None`（理由见模块文档）。
    pub fn to_game(&self, px: f32, py: f32) -> Option<(f32, f32)> {
        if !self.contains(px, py) {
            return None;
        }
        // scale 恒为正（来自 max(1) 与正系数），不必防 0 除
        Some(((px - self.x) / self.scale, (py - self.y) / self.scale))
    }

    /// 逻辑坐标 → 窗口像素（画图时用，与 [`Viewport::to_game`] 互逆）。
    ///
    /// **不**做越界检查：超出画面的 sprite（例如 `UiLayout` 里已经报告的
    /// 「超出逻辑分辨率」窗口）本来就该被画出去然后被裁剪掉，
    /// 而不是在这里被悄悄丢掉位置。
    pub fn to_window(&self, gx: f32, gy: f32) -> (f32, f32) {
        (self.x + gx * self.scale, self.y + gy * self.scale)
    }
}

/// 窗口像素 → 逻辑坐标；落在黑边上返回 `None`。
///
/// 这是给测试与单点换算用的**便捷函数**：内部按 `Viewport::fit` 从窗口
/// 内区尺寸推出视口。需要复用同一个视口（每帧都要用）时，
/// 先建 [`Viewport`] 再调 [`Viewport::to_game`]，省掉重复计算。
///
/// * 640×480 → 恒等
/// * 1280×960 → 坐标减半
/// * 800×480 → 左右各 80 px 黑边（等比，取更紧的高），黑边上的点 `None`
pub fn to_game_coords(px: f32, py: f32, viewport_w: u32, viewport_h: u32) -> Option<(f32, f32)> {
    Viewport::fit(viewport_w, viewport_h).to_game(px, py)
}

// ---------------------------------------------------------------------------
// winit 事件 → 语义事件（适配层；上层不进这个文件也能用 InputEvent）
// ---------------------------------------------------------------------------

/// 键盘事件 → 语义事件。返回 `None` 表示这个键不参与游戏输入。
///
/// # ★ 触发时机：绝大多数键在 **KEYUP**，不是 KEYDOWN
///
/// 这条是整个文件的**核心事实**，`docs/74` 用完整反汇编逐键核实。
///
/// 原版有两个内层处理函数，分别挂在 `WM_KEYDOWN` 与 `WM_KEYUP`：
///
/// | 内层函数 | 消息 | 处理的 VK |
/// |---|---|---:|
/// | `0x423D10` | `WM_KEYDOWN` | **只 2 个**：`0x21` PageUp、`0x22` PageDown |
/// | `0x4239D0` | `WM_KEYUP` | **10 个**：Tab / Enter / Esc / Space / PageUp / PageDown / 四个方向键 / A |
///
/// 完整表见 `docs/74` §5.1。⇒ **除了 PageUp/PageDown，所有键都在抬起时触发。**
///
/// # 我（lead）原先在这里写错了什么
///
/// 第一版注释写的是：
///
/// ```text
/// // 抬起不算输入：本作的 UI 全是「按下即触发」，没有按住的状态机
/// // 其余键一律只在按下时触发（原版也只处理 keydown 分支）。
/// ```
///
/// **这两句都是错的。** 后果是每个键的触发边沿都与原版相反 ——
/// 表现为「按下去没反应、松开才动」，或者长按时行为完全不对。
///
/// # 键盘重复（`repeat`）的策略
///
/// 改成 KEYUP 触发后，`repeat` 的语义自然简化了：**抬起只会发生一次，
/// 不存在重复事件**。所以这里的 `repeat` 参数只对 KEYDOWN 派生的
/// PageUp/PageDown 有意义。
///
/// 方向键的长按连发在原版是**由计时器实现的**
/// （`docs/31`：`sub_423D10` 设 `SetTimerEvent(800ms, 循环)`，
/// `sub_425F10` 每 20ms 重发），**不是靠键盘重复**。
/// 我们目前没有那套计时器，所以长按方向键只会动一格 —— 这是**已知缺口**，
/// 不是靠 `repeat` 能补的。
///
/// `Escape` 这里**只**产出 [`InputEvent::Cancel`]；要不要拿它退出由
/// `window.rs` 按 `App::exit_on_escape` 决定。
/// SLG 战斗原始键 → Windows VK（docs/185 §4 `sub_417A60`；VK 码取 Win32 定义）。
///
/// 仅列 SLG 输入需要的键：`C`(0x43) 切相机；小键盘 2/4/6/8(0x62/64/66/68) 平移；
/// 小键盘 +/− (0x6B/0x6D) 缩放；`Space`(0x20) 对焦；`0..5`(0x30..0x35) 选 AW 槽；
/// `H/M/A/F/G/S/R/I/O`(0x48/4D/41/46/47/53/52/49/4F) 下达指令（Shift 组合由
/// [`apply_modifiers`] 写入高 bit 0x8000）。
pub fn slg_key_vk(code: KeyCode) -> Option<u16> {
    Some(match code {
        // docs/241：SLG 战斗原始键新增 Backspace(0x08) —— 仅用于玩家真实战斗预览的
        // “结束预览并返回 M1 等待”。不是原版 ADV/map 语义键（Released 仍无事件），
        // 也不改变任何既有键映射。
        KeyCode::Backspace => 0x08,
        KeyCode::KeyC => 0x43,
        KeyCode::Numpad2 => 0x62,
        KeyCode::Numpad4 => 0x64,
        KeyCode::Numpad6 => 0x66,
        KeyCode::Numpad8 => 0x68,
        KeyCode::NumpadAdd => 0x6B,
        KeyCode::NumpadSubtract => 0x6D,
        KeyCode::Space => 0x20,
        KeyCode::Digit0 => 0x30,
        KeyCode::Digit1 => 0x31,
        KeyCode::Digit2 => 0x32,
        KeyCode::Digit3 => 0x33,
        KeyCode::Digit4 => 0x34,
        KeyCode::Digit5 => 0x35,
        KeyCode::KeyH => 0x48,
        KeyCode::KeyM => 0x4D,
        KeyCode::KeyA => 0x41,
        KeyCode::KeyF => 0x46,
        KeyCode::KeyG => 0x47,
        KeyCode::KeyS => 0x53,
        KeyCode::KeyR => 0x52,
        KeyCode::KeyI => 0x49,
        KeyCode::KeyO => 0x4F,
        _ => return None,
    })
}

pub fn key_to_input(
    physical: PhysicalKey,
    state: ElementState,
    repeat: bool,
) -> Option<InputEvent> {
    let PhysicalKey::Code(code) = physical else {
        // 键盘布局认不出的键（`Unidentified`）：没有语义，忽略
        return None;
    };

    // Ctrl 需要**按住**的持续态：原版拿它当"按住快进"，
    // 15 处调用点全部形如 `if (ctrl_held) speed = 10`。
    // 它走全局 `GetAsyncKeyState` 轮询（`docs/74` §5.1），不在两个内层函数里。
    if matches!(code, KeyCode::ControlLeft | KeyCode::ControlRight) {
        return Some(InputEvent::SkipHeld(state == ElementState::Pressed));
    }

    // ★ PageUp / PageDown —— **只在 KEYDOWN 发**
    //
    // # 我在这里犯过一个错，值得记下来
    //
    // 第一版写的是「两个边沿都返回 Same 事件」，理由是「`docs/74` 说两个边沿
    // 都有分支」。**那是对 `docs/74` 的误读** —— 作者在 §8.2b 单独用一节
    // 警告的正是这个错误，而我恰好在读到之前就把代码写了。
    //
    // # 原版两个边沿做的是**不同的事**
    //
    // ```asm
    // ; KEYDOWN 0x423D4D（状态 5/8）
    // 00423D58  jne  0x423DF1          ; 不是 0x21 → 不做
    // 00423D5E  mov  [esi+0xF064],ecx  ; ★ 记下「重复键 = 0x21」
    // 00423D66  call 0x425BA0          ; ★ 开 backlog
    // 00423D6B  jmp  0x423D8E          ; ★ 挂 800ms 重复定时器
    //
    // ; KEYUP 0x423B6C
    // 00423B6C  mov  eax,[esi+0xF064]  ; 有重复定时器吗？
    // 00423B74  cmp  eax,ebx
    // 00423B76  jne  0x423B40          ; 有 → 删定时器 + 清 0xF064，**不翻页**
    // 00423B7A  call 0x425A70          ; 没有 → 才补一次单步翻
    // ```
    //
    // ⇒ **正常「按一下松开」时，翻页只发生在 KEYDOWN 那一次。**
    //   KEYUP 的翻页分支是「按下没成功打开 backlog」的**兜底路径**。
    //
    // # 所以这里只在 Pressed 发
    //
    // 我们**没有实现那套 800ms/20ms 重复定时器**（`docs/74` §8.4 #3），
    // 所以 KEYUP 的「删定时器」语义没有消费者。
    // 按 `docs/74` §8.2b 方案 1（作者推荐的、代价最小的那个）：
    // **只发 Pressed，Released 返回 None。**
    //
    // 若两边都发同一个事件 ⇒ 一次按键翻两页。这是 bug，不是原版行为。
    if matches!(code, KeyCode::PageUp | KeyCode::PageDown) {
        if state != ElementState::Pressed {
            // KEYUP：原版在这里撤定时器（我们没定时器），不产生翻页
            return None;
        }
        return Some(if matches!(code, KeyCode::PageUp) {
            InputEvent::BacklogPrev
        } else {
            InputEvent::BacklogNext
        });
    }

    // ★ SLG 战斗键（docs/185 §4）：原版 sub_417A60 读的是 WM_KEYDOWN（按下边沿），
    //   与上面 ADV/map 的 KEYUP 语义表是两套来源。这里只在 Pressed 产生 SlgKey；
    //   Released 仍会落到下面的语义表（例如 Space 抬起仍发 ToggleUi 给 ADV 切 UI）。
    //   小键盘平移/缩放允许系统自动重复（按住连续平移/缩放）；C、Space、0..5、指令键只认首次按下。
    if state == ElementState::Pressed {
        if let Some(vk) = slg_key_vk(code) {
            let repeatable = matches!(
                code,
                KeyCode::Numpad2
                    | KeyCode::Numpad4
                    | KeyCode::Numpad6
                    | KeyCode::Numpad8
                    | KeyCode::NumpadAdd
                    | KeyCode::NumpadSubtract
            );
            if !repeat || repeatable {
                return Some(InputEvent::SlgKey(vk));
            }
        }
    }

    // 其余键一律要求 `Released` —— 见 `docs/74` §5.1。
    if state != ElementState::Released {
        return None;
    }

    let is_repeatable = |ev: InputEvent| {
        // 方向键允许重复；其余键重复时丢弃
        if repeat {
            None
        } else {
            Some(ev)
        }
    };

    match code {
        // ---- 方向：允许自动重复。**只认方向键** ----
        //
        // [A] 原版**不认** W/A/S/D 作为方向：全 exe 没有
        // `cmp ..., 0x57/0x53/0x44` 形式的消息处理器比较，扫描命中 0。
        // 而且 `A`(0x41) 在原版是**切换自动模式**（`0x423BD9`），
        // 把它当「左」会让玩家按 A 想左移却开成自动播放。
        // 证据：`docs/31-输入映射.md` §3.3 / §7.1。
        KeyCode::ArrowUp => Some(InputEvent::Up),
        KeyCode::ArrowDown => Some(InputEvent::Down),
        KeyCode::ArrowLeft => Some(InputEvent::Left),
        KeyCode::ArrowRight => Some(InputEvent::Right),

        // ---- Tab / Shift+Tab：舰内游走 map 的焦点环（docs/147 §3） ----
        // 原版 `0x410AF0` 的 WM_KEYDOWN case 9 → 无 Shift `sub_4026E0` / 有 Shift `sub_402670`。
        // 这里与其余键同走 Released 边沿（本仓 docs/74 的约定）；修饰键不在本函数里，
        // `window.rs` 在派发前把 Shift 按住时的 Tab 换成 `BackTab`。
        KeyCode::Tab => is_repeatable(InputEvent::Tab),

        // ---- 确认：回车。**空格不是确认** ----
        //
        // [A] 空格在原版是「切换 UI 显隐」：`0x423A47` 是
        // `sub eax, 20h; jz loc_423A01`，而 `0x423A01` 处是
        // `mov cl,[esi+0F148h]; test cl,cl; setz dl; call sub_42B010`
        // —— 把 `ui_enabled` 取反后设置显隐。证据同上。
        KeyCode::Enter | KeyCode::NumpadEnter => is_repeatable(InputEvent::Confirm),

        // ---- 空格：切换 UI 显隐 ----
        KeyCode::Space => is_repeatable(InputEvent::ToggleUi),

        // ---- A：切换自动模式 ----
        // [A] `0x423BD9` 是 `cmp edi, 41h ; 'A'` 后走自动模式处理。
        KeyCode::KeyA => is_repeatable(InputEvent::ToggleAuto),

        // ---- backlog 翻页 ----
        //
        // ★ PageUp/PageDown **不在这里** —— 它们已在函数开头提前返回
        // （因为要同时响应 KEYDOWN 和 KEYUP 两个边沿，走不通下面这条
        //  「只有 Released 才发」的规则）。
        // 这里保留 unreachable 分支只为穷尽性，正常不会命中。
        KeyCode::PageUp | KeyCode::PageDown => None,

        KeyCode::Escape => is_repeatable(InputEvent::Cancel),

        // 退格：**原版没有任何证据**（`sub_4239D0` 的分支里没有 0x08）。
        // 这里不认它 —— 少一个键不会出错，多认一个键就会与原版行为不一致。
        _ => None,
    }
}

/// 窗口层修饰键归一化（`key_to_input` 不带修饰键，由 `window.rs` 跟踪
/// `WindowEvent::ModifiersChanged` 的 Shift 状态后调用）：
///
/// * Shift 按住 + [`InputEvent::Tab`] → [`InputEvent::BackTab`]（舰内游走 map 的 `0x410AF0` case 9：
///   `GetAsyncKeyState(16)` 高位非 0 → `sub_402670` prev）；
/// * 其余事件原样返回 —— Shift 只是修饰键，不单独产出语义事件；其它键 + Shift 仍按原键处理。
pub const fn apply_modifiers(semantic: InputEvent, shift: bool) -> InputEvent {
    match semantic {
        InputEvent::Tab if shift => InputEvent::BackTab,
        InputEvent::SlgKey(vk) if shift => InputEvent::SlgKey(vk | 0x8000),
        other => other,
    }
}

/// 鼠标键 → 语义事件。`cursor` 是窗口物理像素坐标，`vp` 是当前视口。
///
/// * 左键 → [`InputEvent::Click`]；**落在黑边上不产生事件**（`None`）
/// * 右键 → [`InputEvent::PointerCancel`]（ADV 里按状态分派：退 Backlog / 关自动 / 切 UI）
/// * 其余键（中键/侧键）→ `None`
///
/// 抬起一律返回 `None`：与键盘同理，本作只在按下时触发。
///
/// # 🔴 右键 = `sub_423E30` 的按状态分派（2026-12-10 机器码定案）
///
/// 投递链：ADV 虚表槽 `0x4D4650`（`+0x90`）→ `sub_42BAA0` → `sub_423E30`。
/// `sub_423E30` 的伪 C（`reverse/ida_pseudo/GA_chs_window.c` 的 `sub_423E30` 段）：
///
/// ```c
/// v4 = *(_DWORD *)(this + 304);                 // adv+0x130 主状态
/// if ( v4 == 16 ) return sub_425DA0(this);      // ① Backlog → 退出 Backlog
/// if ( v4 >= 5 && v4 <= 8 ) {                   // ② 可交互正文态
///     if ( *(_BYTE *)(this + 61768) ) {         //    ui_visible（adv+0xF148）
///         v6 = 0;
///         // auto 原文是 `*(*(*(this+4)+776)+744)`，即 `GameData+744`
///         if ( *(_DWORD *)(*(_DWORD *)(*(_DWORD *)(this + 4) + 776) + 744) )
///             return sub_426540(0);             //    自动开着 → **只关自动**
///     } else v6 = 1;                            //    UI 关着 → 打开
///     return sub_42B010(this, v6);              //    切 UI 显隐
/// }
/// return v4;                                    // ③ 其余状态什么都不做
/// ```
///
/// ⇒ 产出 [`InputEvent::PointerCancel`]，**不是** `ToggleUi`，**不是** `Cancel`。
/// 三者为什么必须分开（Esc 与右键只有第 ① 步相同、最后一步一个是「进菜单」
/// 一个是「切 UI」）见 [`InputEvent::PointerCancel`] 的对照表；
/// 逐模式消费见 `apps/desktop/src/modes/adv/mod.rs` 的 `handle_pointer_cancel`。
///
/// ## 用户实机实测说的是「其中一个分支」
///
/// 用户 2026-12 操作后指出（逐字）：
///
/// > 「自动是能点的，x，和右键一样是……隐藏对话框的……和空格是同一个」
///
/// 在**常规对白**（状态 5..8、UI 开着、自动关着）下这句完全成立 ——
/// 那正是 `sub_42B010(this, 0)` 那一支。但它只覆盖了分派里的**一个分支**：
/// Backlog（状态 16）与自动播页开着时，右键先做的不是隐藏 UI。
/// 把这段实机观察升格成「右键 = ToggleUi」就丢掉了前面两步，
/// 于是 Backlog 里按右键变成「隐藏 UI 而不是返回」（玩家 2026-12-10 报的 bug）。
///
/// ## 更早的结论（「右键什么都不做」）为什么错了（失效推理，保留供追溯）
///
/// 下面的「理由一/二/三」论证的是「`WM_RBUTTONDOWN` 的 `wParam` 够不到
/// `0x423D10` 状态机要求的键码」。**那个论证本身没错，但它只覆盖了一条通道。**
///
/// `0x4049C0`（`+0x64` 代理）里有**两条**调用，旧结论只追了第二条：
///
/// ```asm
/// 004049E8  ff 15 c8 30 4d 00   call dword ptr [0x4d30c8]   ; ★ 第一条：CGMan::OnRButtonDown
/// 004049E9  ...                                              ;    （旧结论从未追进它内部）
/// 00404A01  ff 52 60            call dword ptr [edx + 0x60]  ;   第二条：场景 +0x60（旧的论证对象）
/// ```
///
/// `0x4D30C8` 的 IAT 解析结果（`pefile`）：
///
/// ```text
/// 0x4D30C8 -> Iks2DGrp.dll :: ?OnRButtonDown@CGMan@@SAXIUtagPOINT@@@Z
/// ```
///
/// 它内部走到 `0x62093D60`：
///
/// ```asm
/// 62093D60  mov  eax, dword ptr [0x62123174]
/// 62093D65  test al, 8
/// 62093D67  jne  0x62093D7A        ; bit3 置位 → 直接返回（抑制位）
/// 62093D69  test al, 2
/// 62093D6B  je   0x62093D7A        ; bit1 未置位 → 直接返回
/// 62093D6D  and  al, 0xFD          ; 清 bit1
/// 62093D6F  mov  dword ptr [0x62123174], eax
/// 62093D74  jmp  dword ptr [0x6210C240]   ; 尾跳（目标待解析，见 task-71）
/// ```
///
/// ⇒ 右键**有独立的状态机通道**，与「把 `wParam` 当键码」那条互不相干。
/// 旧结论把「这条通道不可达」当成了「右键不可达」。
///
/// ## 教训
///
/// **一个函数里有两条调用时，只追其中一条就下「什么都不做」的结论是不成立的。**
/// 「找不到读者」不等于「没有读者」——`docs/01` §7.6 记过同族的问题
/// （「列全五种传递形态之前不要说没有读者」）。
///
/// ---
///
/// # （以下为**已失效**的旧推理，保留供追溯）
///
/// # 🔴 右键为什么是空操作（2026-12 更正）
///
/// 这里**曾经**写的是 `MouseButton::Right => Some(InputEvent::Cancel)` ——
/// 即把右键当成 Esc（取消/返回）。**那是编的，没有任何证据。**
///
/// `docs/63-鼠标右键语义.md` 把完整链条逆向到不可达，机器码如下
/// （本节结论由三条独立理由支撑，任一条成立即可推翻旧实现）：
///
/// ## 理由一：投递路径上 `wParam` 的取值域与消费端要求不相交
///
/// ```asm
/// ; 消费端 0x423D10（ADV 状态机），0x42B9E0 唯一调用点把 wParam 当「键码」传入
/// 00423D4D  mov  eax, [esp+0xc]      ; eax = wParam
/// 00423D51  mov  ecx, 0x21
/// 00423D56  cmp  eax, ecx
/// 00423D58  jne  0x423df1            ; ≠ 0x21 ⇒ 什么都不做
/// ```
///
/// 另一条有效分支（`0x423D6D`）是 `sub eax, 0x21 / je / dec eax / jne`，
/// 即接受 `0x21` 与 `0x22`。
///
/// 而 `WM_RBUTTONDOWN` 的 `wParam` 只承载 `MK_*` 修饰位：
/// `MK_LBUTTON=0x01`、`MK_RBUTTON=0x02`、`MK_SHIFT=0x04`、`MK_CONTROL=0x08`、
/// `MK_MBUTTON=0x10`。**全置位也只有 `0x1F < 0x21`** —— 永远够不到。
///
/// ⇒ 从数学上不可达，不是「很少发生」，是**不可能发生**。
///
/// ## 理由二：ADV 全代码区没有一处写光标模式字段
///
/// `docs/63` 扫了 42 个写 `+0x578` 的点，**没有一位落在 `0x42xxxx`**（ADV 区间）。
///
/// ## 理由三：命中标记的两个写入者都属于 3D 场景对象
///
/// ADV 里那套 3D 对象系统没有，所以标记恒为 0。
/// （这一条同时解释了用户观察到的「原版悬停也是普通态」—— 见 `cursor.rs`。）
///
/// ## 责任记录
///
/// `git log -S` 显示这个映射来自单次提交，**没有引用任何证据**。
/// `docs/58` / `docs/59` 当时只记为「未验证」，没有拦住实现。
/// 这正是 `docs/01` §3.0「先有证据再动手」要防的情况。
pub fn button_to_input(
    button: MouseButton,
    state: ElementState,
    cursor: Option<(f32, f32)>,
    vp: Viewport,
) -> Option<InputEvent> {
    // 无状态单条映射（左键按下/松开的 Click 合成需要跨两条消息记按下点 →
    // 窗口层用 [`MouseButtonTracker::on_mouse_input`]，本函数只表达单条原始消息）。
    if state != ElementState::Pressed {
        // 左键松开 → PointerUp（视口内；黑边/无光标 → None，由 tracker 发未裁剪坐标）。
        if button == MouseButton::Left {
            let (px, py) = cursor?;
            let (x, y) = vp.to_game(px, py)?;
            return Some(InputEvent::PointerUp { x, y });
        }
        return None;
    }
    match button {
        MouseButton::Left => {
            // 还没有过 CursorMoved（窗口刚建好就点）时拿不到位置：不发按下，
            // 免得给出一对假坐标 (0,0)
            let (px, py) = cursor?;
            let (x, y) = vp.to_game(px, py)?;
            Some(InputEvent::PointerDown { x, y })
        }
        // 右键 = 原版 `sub_423E30`（虚表 `0x4D4650`(+0x90) → `sub_42BAA0` → `0x423E30`）。
        //
        // 顺序照抄 `sub_423E30`：Backlog(状态 16) 开着 → 退出 Backlog（`sub_425DA0`）；
        // 状态 5..8 且 UI 开着且自动播页开着 → 只关自动（`sub_426540(0)`）；
        // 否则切 UI 显隐（`sub_42B010(ui_visible ? 0 : 1)`）。
        // ⇒ 产出 `PointerCancel`。
        //
        // ⚠ **不要**改回 `ToggleUi`：Backlog 里按右键会隐藏 UI 而不是返回
        // （2026-12 玩家报的正是这个）；也**不要**用 `Cancel`：那是 Esc，
        // 最后一步是进菜单。对照表见 [`InputEvent::PointerCancel`]。
        // （`input_audit.rs` 的 `right_click_has_its_own_event…` 按字面量找这一行，保持原拼写。）
        MouseButton::Right => Some(InputEvent::PointerCancel),
        _ => None,
    }
}

/// 窗口层左键的逐消息翻译器：把 `WindowEvent::MouseInput` 的 Left Pressed/Released 分别变成
/// [`InputEvent::PointerDown`] / [`InputEvent::PointerUp`]（原版 `CApp::OnLButtonDown` /
/// `OnLButtonUp` → 场景虚槽 `+0x40`/`+0x44` 是两条独立消息；舰内游走 map 的按钮管理器
/// `0x4023F0`/`0x4024B0` 需要「按下 → Pressed(4) → 拖出取消 / 松开确认」的中间态）。
///
/// 其余界面仍然只认一次性的 [`InputEvent::Click`]（在按下时立即推进台词等）。窗口层在
/// **松开**时合成一条 `Click`：
/// * 坐标取**按下点**（= 旧实现在 Pressed 时发出的 `Click` 坐标）→ 其它界面的坐标/次数不变；
/// * 只有本次左键按下是在视口内被记录过才合成（黑边上按下不产生任何事件；失焦清记录后不造假点击）；
/// * 地图在 `AdvScene` 的地图闸门里忽略 `Click`（只消费 `PointerDown`/`PointerUp`），所以
///   「按下 A → 拖出 → 松开」不会因为这条为其它界面合成的 `Click` 而误确认 A。
///
/// 松开点：若光标仍在视口内 → 换算后的游戏坐标；若移出视口（黑边/窗口外，仍按住捕获）→
/// 窗口像素的**未裁剪**游戏坐标（落在 `0..640 × 0..480` 之外，`hit_button` 必为 `None` → 取消）；
/// 若光标缓存已被 `CursorLeft` 清掉 → 用哨兵 `(-1,-1)`（同样在画面外 → 取消）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MouseButtonTracker {
    /// 本次左键按下时的游戏坐标（`None` = 当前没有已记录的左键按下）。
    left_press: Option<(f32, f32)>,
}

impl MouseButtonTracker {
    /// 初始状态：没有按下的左键。
    pub const fn new() -> Self {
        Self { left_press: None }
    }

    /// 失焦：丢掉未完成的按下记录（Windows 失焦时可能永远收不到 `WM_LBUTTONUP`）。
    pub fn on_focus_lost(&mut self) {
        self.left_press = None;
    }

    /// 当前是否记着一个尚未松开的左键按下（诊断/测试用）。
    pub const fn left_is_down(&self) -> bool {
        self.left_press.is_some()
    }

    /// 一条 `WindowEvent::MouseInput` → 按派发顺序的 0..2 条语义事件。
    pub fn on_mouse_input(
        &mut self,
        button: MouseButton,
        state: ElementState,
        cursor: Option<(f32, f32)>,
        vp: Viewport,
    ) -> Vec<InputEvent> {
        match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => {
                let Some((px, py)) = cursor else {
                    return Vec::new();
                };
                let Some((x, y)) = vp.to_game(px, py) else {
                    return Vec::new();
                };
                self.left_press = Some((x, y));
                vec![InputEvent::PointerDown { x, y }]
            }
            (MouseButton::Left, ElementState::Released) => {
                let press = self.left_press.take();
                let mut out = Vec::new();
                // 松开点：视口内 → 正常游戏坐标；视口外 → 未裁剪坐标；无光标缓存 → (-1,-1)。
                let release = match cursor {
                    Some((px, py)) => Some(
                        vp.to_game(px, py)
                            .unwrap_or(((px - vp.x) / vp.scale, (py - vp.y) / vp.scale)),
                    ),
                    None => None,
                };
                out.push(match release {
                    Some((x, y)) => InputEvent::PointerUp { x, y },
                    None => InputEvent::PointerUp { x: -1.0, y: -1.0 },
                });
                // 其余界面的 Click：坐标取按下点（原「Pressed 时发 Click」的等价语义）。
                if let Some((x, y)) = press {
                    out.push(InputEvent::Click { x, y });
                }
                out
            }
            // 右键只在按下时发一次 PointerCancel（松开不重复）；中键/其它键无事件。
            (MouseButton::Right, ElementState::Pressed) => vec![InputEvent::PointerCancel],
            _ => Vec::new(),
        }
    }
}

/// 滚轮增量 → 行数。`PixelDelta`（触控板）按 [`PIXELS_PER_WHEEL_LINE`] 折算。
///
/// 折算后仍然不足一行时**至少给 ±1**：触控板的细碎滚动如果被舍成 0，
/// 用户会觉得「滚了半天没反应」。方向由符号保留，本函数只保证
/// 「非零输入 → 非零输出」。
pub fn wheel_to_lines(delta: MouseScrollDelta) -> i32 {
    match delta {
        MouseScrollDelta::LineDelta(_, dy) => dy.round() as i32,
        MouseScrollDelta::PixelDelta(pos) => {
            let dy = pos.y as f32;
            if dy == 0.0 {
                return 0;
            }
            let lines = (dy / PIXELS_PER_WHEEL_LINE).trunc() as i32;
            if lines == 0 {
                // 不足一行：按方向给 1 行，别把细小滚动吃掉
                dy.signum() as i32
            } else {
                lines
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// [`InputEvent::ALL_NAMES`] 必须与 [`InputEvent::name`] 完全一致。
    ///
    /// # 为什么这条必须有
    ///
    /// `ALL_NAMES` 是为了给审计工具（`apps/desktop/tests/input_audit.rs`）遍历而手写的，
    /// 而 `name()` 是穷尽 `match`。两者可能不同步：加了变体、改了 `name()`，
    /// 却忘了改 `ALL_NAMES` —— 那样审计会**静默漏掉**新变体，
    /// 正是我们要防的那种失效。
    ///
    /// 所以这里对每个 `ALL_NAMES` 里的名字，构造一个真实变体、跑 `name()` 比对；
    /// 再反过来断言数量相等（防止 `ALL_NAMES` 少列）。
    #[test]
    fn all_names_matches_name_method() {
        // 每个变体的一个实例。**加新变体时这里也要加** ——
        // 但漏加会先被 `ALL_NAMES.len()` 的断言抓到。
        let samples: Vec<InputEvent> = vec![
            InputEvent::Confirm,
            InputEvent::Cancel,
            InputEvent::Up,
            InputEvent::Down,
            InputEvent::Left,
            InputEvent::Right,
            InputEvent::Tab,
            InputEvent::BackTab,
            InputEvent::ToggleUi,
            InputEvent::PointerCancel,
            InputEvent::ToggleAuto,
            InputEvent::BacklogPrev,
            InputEvent::BacklogNext,
            InputEvent::SkipHeld(true),
            InputEvent::PointerMove { x: 0.0, y: 0.0 },
            InputEvent::PointerLeave,
            InputEvent::PointerDown { x: 0.0, y: 0.0 },
            InputEvent::PointerUp { x: 0.0, y: 0.0 },
            InputEvent::Click { x: 0.0, y: 0.0 },
            InputEvent::Wheel { delta: 0 },
            InputEvent::SlgKey(0x43),
            InputEvent::Quit,
        ];

        assert_eq!(
            samples.len(),
            InputEvent::ALL_NAMES.len(),
            "`samples` 有 {} 个，`ALL_NAMES` 有 {} 个 —— 说明新增变体时漏了其中一处",
            samples.len(),
            InputEvent::ALL_NAMES.len()
        );

        for ev in &samples {
            let n = ev.name();
            assert!(
                InputEvent::ALL_NAMES.contains(&n),
                "`{n}` 不在 `ALL_NAMES` 里"
            );
        }

        // 无重复
        let uniq: std::collections::BTreeSet<&str> =
            InputEvent::ALL_NAMES.iter().copied().collect();
        assert_eq!(
            uniq.len(),
            InputEvent::ALL_NAMES.len(),
            "`ALL_NAMES` 里有重复项"
        );
    }

    /// 浮点比较：坐标换算是除发运算，不能直接 `==`。
    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    // ---- 1) 640×480：恒等映射 ----

    /// 视口与窗口完全重合时，逻辑坐标 == 窗口像素，一个数值都不许变。
    ///
    /// 这是「默认窗口尺寸下零视觉/零行为变化」的保证。
    #[test]
    fn viewport_640x480_is_identity() {
        let vp = Viewport::fit(640, 480);
        assert_eq!(
            vp,
            Viewport {
                x: 0.0,
                y: 0.0,
                w: 640.0,
                h: 480.0,
                scale: 1.0,
            }
        );

        // 四角与中心
        for (px, py) in [(0.0, 0.0), (320.0, 240.0), (639.0, 479.0), (12.0, 5.0)] {
            let (gx, gy) = to_game_coords(px, py, 640, 480).expect("视口内的点必须能换算");
            assert!(
                close(gx, px) && close(gy, py),
                "({px},{py}) 应当恒等，实际 ({gx},{gy})"
            );
        }
        // 非整数像素也要恒等（DPI 下会出现 0.5 这类坐标）
        let (gx, gy) = to_game_coords(100.5, 200.25, 640, 480).unwrap();
        assert!(close(gx, 100.5) && close(gy, 200.25));
    }

    // ---- 2) 1280×960：坐标减半 ----

    /// 整 2 倍窗口：逻辑坐标 = 窗口像素 / 2，范围仍是 0..640。
    #[test]
    fn viewport_1280x960_halves_coords() {
        assert_eq!(
            Viewport::fit(1280, 960),
            Viewport {
                x: 0.0,
                y: 0.0,
                w: 1280.0,
                h: 960.0,
                scale: 2.0,
            }
        );
        let (gx, gy) = to_game_coords(640.0, 480.0, 1280, 960).unwrap();
        assert!(
            close(gx, 320.0) && close(gy, 240.0),
            "中点应减半，实际 ({gx},{gy})"
        );

        let (gx, gy) = to_game_coords(0.0, 0.0, 1280, 960).unwrap();
        assert!(close(gx, 0.0) && close(gy, 0.0));

        // 右下角最后一个像素 → 639.5 / 479.5（仍在 640×480 之内）
        let (gx, gy) = to_game_coords(1279.0, 959.0, 1280, 960).unwrap();
        assert!(close(gx, 639.5) && close(gy, 479.5), "实际 ({gx},{gy})");
    }

    // ---- 2b) 等比缩放：允许小数倍（全屏必须真的铺满）----

    /// 1920×1080（16:9 全屏）：等比 **2.25**，左右各 240 px 黑边。
    ///
    /// # 这条测试改写过（原来是「必须整数倍」）
    ///
    /// 旧实现把倍率**向下取整**（1920×1080 取 2 倍），理由是 `Nearest` 采样在
    /// 非整数倍下会出现「粗一行细一行」的颗粒。代价是**全屏时画面只占
    /// 1280×960，四周一大片黑边** —— 那正是用户投诉的「点进全屏他都没办法
    /// 全屏」。现在优先保证铺满，像素颗粒是已知的、可接受的取舍。
    #[test]
    fn full_hd_uses_exact_ratio_2_25() {
        let vp = Viewport::fit(1920, 1080);
        assert!(
            close(vp.scale, 2.25),
            "1920×1080 必须等比 2.25，实际 {}",
            vp.scale
        );
        // 画面 1440×1080：高度铺满、左右各留 240
        assert!(close(vp.w, 1440.0) && close(vp.h, 1080.0), "实际 {vp:?}");
        assert!(close(vp.x, 240.0) && close(vp.y, 0.0), "实际 {vp:?}");
        // 左黑边外的点不属于画面
        assert_eq!(to_game_coords(0.0, 540.0, 1920, 1080), None);
        // 画面内：坐标按 2.25 反算
        let (gx, gy) = to_game_coords(240.0, 0.0, 1920, 1080).unwrap();
        assert!(close(gx, 0.0) && close(gy, 0.0));
        let (gx, gy) = to_game_coords(960.0, 540.0, 1920, 1080).unwrap();
        assert!(close(gx, 320.0) && close(gy, 240.0), "实际 ({gx},{gy})");
    }

    /// 本机全屏尺寸 2048×1152（125% DPI）：等比 **2.4**，左右各 256 px 黑边。
    ///
    /// 这是**这台机器真跑全屏时会走的路径**，所以单独钉一条。
    #[test]
    fn native_2048x1152_uses_exact_ratio_2_4() {
        let vp = Viewport::fit(2048, 1152);
        assert!(close(vp.scale, 2.4), "实际 {} 倍", vp.scale);
        assert!(close(vp.w, 1536.0) && close(vp.h, 1152.0), "实际 {vp:?}");
        assert!(close(vp.x, 256.0) && close(vp.y, 0.0), "实际 {vp:?}");
        // 高度铺满：逻辑 y=480 落在屏幕最底行附近
        let (_, gy) = to_game_coords(1024.0, 1151.0, 2048, 1152).unwrap();
        assert!(gy < 480.0 && gy > 479.0, "实际 gy={gy}");
    }

    /// 800×600（本机 DPI=120 时 `LogicalSize(640,480)` 的实际物理尺寸）：
    /// scale 1.5（不再是旧实现的吸附到 1 倍）。
    ///
    /// 这条钉的是**行为变更本身**：旧实现为了像素完美把倍率取整，
    /// 新实现为了「窗口多大就铺多大」用精确倍率。画面仍然是 4:3、
    /// 居中、不拉伸 —— 只是不再吸附。
    #[test]
    fn fractional_scale_is_used_instead_of_snapping() {
        let vp = Viewport::fit(800, 600);
        assert!(close(vp.scale, 1.25), "实际 {} 倍", vp.scale);
        assert_eq!((vp.w, vp.h), (800.0, 600.0));
        // 正好铺满，没有黑边
        assert!(close(vp.x, 0.0) && close(vp.y, 0.0));
    }

    /// 任意窗口尺寸下画面比例都不变（**永不拉伸**），且至少铺满一个方向。
    ///
    /// 取代了旧实现「倍率必须是整数」的那条断言：现在钉的语义是
    /// 「等比 + 居中 + 铺满」，比「倍数取整」更贴近用户要的「全屏」。
    #[test]
    fn viewport_always_keeps_aspect_and_fills_one_axis() {
        for (w, h) in [
            (640, 480),
            (800, 600),
            (1000, 750),
            (1280, 960),
            (1366, 768),
            (1920, 1080),
            (2048, 1152),
            (2560, 1440),
            (800, 480),
            (1000, 1000),
            (639, 479),
        ] {
            let vp = Viewport::fit(w, h);
            assert!(vp.scale > 0.0, "{w}×{h}: 倍率必须为正");
            assert!(
                close(vp.w / vp.h, 640.0 / 480.0),
                "{w}×{h}: 画面比例 {} 不是 4:3，画面被拉伸了",
                vp.w / vp.h
            );
            // 不超出窗口（1 px 容差吸收浮点尾差）
            assert!(
                vp.x >= -0.5 && vp.y >= -0.5,
                "{w}×{h}: 视口跑到窗口外（{vp:?}）"
            );
            assert!(
                vp.x + vp.w <= w as f32 + 0.5 && vp.y + vp.h <= h as f32 + 0.5,
                "{w}×{h}: 视口 {}×{} 超出窗口",
                vp.w,
                vp.h
            );
            // 至少一个方向铺满
            assert!(
                close(vp.w, w as f32) || close(vp.h, h as f32),
                "{w}×{h}: 两个方向都没铺满（{vp:?}）"
            );
        }
    }

    // ---- 3) 非 4:3：黑边 ----
    /// 800×480：等比缩放取更紧的高（系数 1.0），左右各留 80 px 黑边。
    ///
    /// 这是「不能拉伸变形」的直接后果：宽多出来的 160 px 全变成黑边。
    #[test]
    fn viewport_800x480_letterboxes_sides() {
        let vp = Viewport::fit(800, 480);
        assert!(
            close(vp.x, 80.0) && close(vp.y, 0.0),
            "水平居中，实际 {vp:?}"
        );
        assert!(close(vp.w, 640.0) && close(vp.h, 480.0), "实际 {vp:?}");

        // 黑边上：None
        assert_eq!(
            to_game_coords(0.0, 240.0, 800, 480),
            None,
            "左黑边必须 None"
        );
        assert_eq!(
            to_game_coords(79.9, 240.0, 800, 480),
            None,
            "贴着黑边右沿仍 None"
        );
        assert_eq!(
            to_game_coords(799.0, 240.0, 800, 480),
            None,
            "右黑边必须 None"
        );

        // 视口内：减去偏移
        let (gx, gy) = to_game_coords(80.0, 0.0, 800, 480).unwrap();
        assert!(close(gx, 0.0) && close(gy, 0.0), "视口左上角是游戏原点");
        let (gx, gy) = to_game_coords(400.0, 240.0, 800, 480).unwrap();
        assert!(close(gx, 320.0) && close(gy, 240.0), "实际 ({gx},{gy})");
        // 视口右边界前一像素 → 639.x，绝不出现 640
        let (gx, _) = to_game_coords(719.9, 240.0, 800, 480).unwrap();
        assert!(gx < 640.0 && gx > 639.0, "实际 gx={gx}");
    }

    /// 高窗口 480×480：等比后上下留黑边（换一个方向再钉一遍）。
    #[test]
    fn viewport_480x480_letterboxes_top_and_bottom() {
        let vp = Viewport::fit(480, 480);
        // 系数 = min(480/640, 480/480) = 0.75 → 游戏区 480×360，上下各 60
        assert!(close(vp.x, 0.0) && close(vp.y, 60.0), "实际 {vp:?}");
        assert!(close(vp.w, 480.0) && close(vp.h, 360.0), "实际 {vp:?}");

        assert_eq!(
            to_game_coords(240.0, 30.0, 480, 480),
            None,
            "上黑边必须 None"
        );
        assert_eq!(
            to_game_coords(240.0, 450.0, 480, 480),
            None,
            "下黑边必须 None"
        );
        let (gx, gy) = to_game_coords(240.0, 240.0, 480, 480).unwrap();
        assert!(close(gx, 320.0) && close(gy, 240.0), "中心仍应是游戏中心");
    }

    /// 非整数倍缩放（1000×1000）也要落在合法范围里。
    #[test]
    fn viewport_1000x1000_keeps_coords_in_range() {
        let vp = Viewport::fit(1000, 1000);
        let (gx, gy) = vp.to_game(500.0, 500.0).unwrap();
        assert!(close(gx, 320.0) && close(gy, 240.0), "实际 ({gx},{gy})");
        // 视口内每个采样点的逻辑坐标都必须落在 0..640 / 0..480
        for px in (0..1000).step_by(37) {
            for py in (0..1000).step_by(37) {
                if let Some((x, y)) = vp.to_game(px as f32, py as f32) {
                    assert!(
                        (0.0..640.0).contains(&x) && (0.0..480.0).contains(&y),
                        "({px},{py}) → ({x},{y}) 越界"
                    );
                }
            }
        }
    }

    /// 视口必须与渲染器用的是**同一个**变换：`from_view` 与 `fit_with` 数值一致。
    ///
    /// 这条钉住「画面与鼠标不会漂移」这个结构性质：`window.rs` 走
    /// `Viewport::from_view(&renderer.view())`，而测试里走 `fit_with`。
    /// 两条路算出来不同，就说明有人在这里另写了一份数学。
    #[test]
    fn viewport_from_view_matches_fit() {
        for (sw, sh) in [(640, 480), (1280, 960), (1920, 1080), (2048, 1152)] {
            let v = crate::renderer::ViewTransform::letterbox(640, 480, sw, sh);
            let a = Viewport::from_view(&v);
            let b = Viewport::fit_with((640, 480), sw, sh);
            assert_eq!(a, b, "{sw}×{sh}: 两条构造路径必须给出同一个视口");
        }
    }

    /// 高清逻辑分辨率下，视口按**新逻辑尺寸**算，不是写死的 640×480。
    #[test]
    fn viewport_follows_logical_size() {
        // 1280×960 逻辑装进 1280×960 窗口：恒等
        let vp = Viewport::fit_with((1280, 960), 1280, 960);
        assert_eq!(
            vp,
            Viewport {
                x: 0.0,
                y: 0.0,
                w: 1280.0,
                h: 960.0,
                scale: 1.0,
            }
        );
        // 同一块窗口，逻辑换回 640×480 → 2 倍
        let vp = Viewport::fit_with((640, 480), 1280, 960);
        assert_eq!(vp.scale, 2.0);
        // 逻辑 1280×960 装进 1920×1080：min(1.5, 1.125) = 1.125，左右黑边
        let vp = Viewport::fit_with((1280, 960), 1920, 1080);
        assert!(close(vp.scale, 1.125), "实际 {}", vp.scale);
        assert!(close(vp.w, 1440.0) && close(vp.h, 1080.0), "实际 {vp:?}");
        assert!(close(vp.x, 240.0), "实际 {vp:?}");
    }

    // ---- 4) 互逆与退化 ----

    /// `to_game` 与 `to_window` 必须互逆，否则「点击与画面」会错位。
    #[test]
    fn game_and_window_mapping_round_trip() {
        for (w, h) in [(640, 480), (1280, 960), (800, 480), (480, 480), (1000, 700)] {
            let vp = Viewport::fit(w, h);
            for (gx, gy) in [(0.0, 0.0), (123.5, 45.25), (639.0, 479.0), (320.0, 240.0)] {
                let (px, py) = vp.to_window(gx, gy);
                let (bx, by) = vp
                    .to_game(px, py)
                    .unwrap_or_else(|| panic!("{w}x{h}: 回算 ({gx},{gy}) 落到了视口外"));
                assert!(
                    close(bx, gx) && close(by, gy),
                    "{w}x{h}: ({gx},{gy}) → ({px},{py}) → ({bx},{by})"
                );
            }
        }
    }

    /// 窗口最小化（0 尺寸）不能出 NaN，也不能 panic。
    #[test]
    fn degenerate_window_does_not_produce_nan() {
        let vp = Viewport::fit(0, 0);
        assert!(vp.w.is_finite() && vp.h.is_finite() && vp.w > 0.0 && vp.h > 0.0);
        assert!(vp.scale.is_finite() && vp.scale > 0.0);
        // 全部落在外面 → None，不会给出 NaN 坐标
        assert_eq!(vp.to_game(0.0, 0.0), None);
    }

    // ---- 5) 键盘：语义映射（全部有原版证据，见 docs/31）----

    /// 方向键长按必须持续触发（`repeat` 不能把它吃掉）。
    #[test]
    fn arrow_keys_fire_on_keyup_but_pageup_fires_on_keydown() {
            // ★ 这是 `docs/74` §5.1 的核心分工，2026-12 修正。
            //
            // 原版 `0x423D10`（KEYDOWN）**只**处理 PageUp/PageDown；
            // 其余 10 个 VK 全在 `0x4239D0`（KEYUP）。
            //
            // 我原先的测试断言「方向键在 Pressed 时发」，**那是错的**。
            let pressed = ElementState::Pressed;
            let released = ElementState::Released;

            // 方向键：按下不发，抬起才发
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::ArrowDown), pressed, false),
                None,
                "方向键在 KEYDOWN 不发 —— 原版只在 KEYUP 处理它"
            );
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::ArrowDown), released, false),
                Some(InputEvent::Down),
                "方向键必须在 KEYUP 发"
            );

            // 回车：同样只在抬起
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::Enter), pressed, false),
                None,
                "回车在 KEYDOWN 不发"
            );
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::Enter), released, false),
                Some(InputEvent::Confirm),
                "回车必须在 KEYUP 发"
            );

            // PageUp 是唯一在 KEYDOWN 的键族 —— 但 **只在 KEYDOWN**
            //
            // ⚠ 这里的第一版断言写的是「两个边沿都要发」，那是在**保护一个 bug**：
            // 两边同一事件 ⇒ 一次按键翻两页。docs/74 §8.2b 用一整节警告这件事。
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::PageUp), pressed, false),
                Some(InputEvent::BacklogPrev),
                "PageUp 必须在 KEYDOWN 发 —— 它是 `0x423D10` 唯一处理的两个键之一"
            );
            assert_eq!(
                key_to_input(PhysicalKey::Code(KeyCode::PageUp), released, false),
                None,
                "PageUp 在 KEYUP **不能**再发一次翻页事件。\n\
                 原版 KEYUP（0x423B6C）的逻辑是：\n\
                   有重复定时器 → 删定时器、清 [0xF064]、**不翻页**\n\
                   没有定时器   → 才补一次单步翻（兜底路径）\n\
                 我们没实现 800ms 重复定时器，所以 KEYUP 无消费者。\n\
                 两边都发 = 一次按键翻两页（docs/74 §8.2b）。"
            );
    }

    /// docs/185 §4 / docs/189：SLG 战斗原始键（VK）只在 **Pressed** 产生 `SlgKey`，
    /// 不改变既有 ADV/map 的 KEYUP 语义；小键盘平移/缩放允许自动重复，其余键重复被丢弃；
    /// Shift 由 `apply_modifiers` 编入 bit15（0x8000），供指令 alt/H..R 使用。
    #[test]
    fn slg_raw_keys_fire_on_keydown_and_encode_shift() {
        let pressed = ElementState::Pressed;
        let released = ElementState::Released;
        let k = |code: KeyCode| PhysicalKey::Code(code);

        // C 切相机：按下发 VK 0x43；按住自动重复被丢弃（只首次按下）；抬起不发 SlgKey。
        assert_eq!(key_to_input(k(KeyCode::KeyC), pressed, false), Some(InputEvent::SlgKey(0x43)));
        assert_eq!(key_to_input(k(KeyCode::KeyC), pressed, true), None);
        assert_eq!(key_to_input(k(KeyCode::KeyC), released, false), None);

        // 小键盘 2/4/6/8 平移：VK 0x62/64/66/68；允许按住重复（repeat=true 仍发）。
        for (code, vk) in [
            (KeyCode::Numpad2, 0x62u16),
            (KeyCode::Numpad4, 0x64),
            (KeyCode::Numpad6, 0x66),
            (KeyCode::Numpad8, 0x68),
        ] {
            assert_eq!(key_to_input(k(code), pressed, false), Some(InputEvent::SlgKey(vk)));
            assert_eq!(key_to_input(k(code), pressed, true), Some(InputEvent::SlgKey(vk)));
            assert_eq!(key_to_input(k(code), released, false), None);
        }
        // 小键盘 + / −：VK 0x6B / 0x6D；同样允许重复。
        assert_eq!(key_to_input(k(KeyCode::NumpadAdd), pressed, false), Some(InputEvent::SlgKey(0x6B)));
        assert_eq!(key_to_input(k(KeyCode::NumpadAdd), pressed, true), Some(InputEvent::SlgKey(0x6B)));
        assert_eq!(key_to_input(k(KeyCode::NumpadSubtract), pressed, false), Some(InputEvent::SlgKey(0x6D)));
        assert_eq!(key_to_input(k(KeyCode::NumpadSubtract), pressed, true), Some(InputEvent::SlgKey(0x6D)));

        // Space：按下发 SlgKey(0x20)，抬起仍走既有 ToggleUi（ADV 切 UI），互不影响。
        assert_eq!(key_to_input(k(KeyCode::Space), pressed, false), Some(InputEvent::SlgKey(0x20)));
        assert_eq!(key_to_input(k(KeyCode::Space), released, false), Some(InputEvent::ToggleUi));

        // 数字 0..5 → VK 0x30..0x35（只 Top row；小键盘数字是平移键）；字母/指令键 VK。
        for (code, vk) in [
            (KeyCode::Digit0, 0x30u16),
            (KeyCode::Digit1, 0x31),
            (KeyCode::Digit2, 0x32),
            (KeyCode::Digit3, 0x33),
            (KeyCode::Digit4, 0x34),
            (KeyCode::Digit5, 0x35),
            (KeyCode::KeyH, 0x48),
            (KeyCode::KeyM, 0x4D),
            (KeyCode::KeyA, 0x41),
            (KeyCode::KeyF, 0x46),
            (KeyCode::KeyG, 0x47),
            (KeyCode::KeyS, 0x53),
            (KeyCode::KeyR, 0x52),
            (KeyCode::KeyI, 0x49),
            (KeyCode::KeyO, 0x4F),
        ] {
            assert_eq!(key_to_input(k(code), pressed, false), Some(InputEvent::SlgKey(vk)), "{code:?}");
            assert_eq!(key_to_input(k(code), pressed, true), None, "{code:?} 自动重复应被丢弃");
        }
        // A 的既有语义不变：抬起仍发 ToggleAuto（ADV 自动模式）。
        assert_eq!(key_to_input(k(KeyCode::KeyA), released, false), Some(InputEvent::ToggleAuto));

        // Shift 编码：只对 SlgKey 写 bit15；Tab 既有映射保持。
        assert_eq!(apply_modifiers(InputEvent::SlgKey(0x48), true), InputEvent::SlgKey(0x8048));
        assert_eq!(apply_modifiers(InputEvent::SlgKey(0x48), false), InputEvent::SlgKey(0x48));
        assert_eq!(apply_modifiers(InputEvent::SlgKey(0x41), true), InputEvent::SlgKey(0x8041));
        assert_eq!(apply_modifiers(InputEvent::Tab, true), InputEvent::BackTab);
        assert_eq!(apply_modifiers(InputEvent::Confirm, true), InputEvent::Confirm);
    }

    /// backlog 翻页键。
    #[test]
    fn page_keys_map_to_backlog() {
        let pressed = ElementState::Pressed;
        assert_eq!(
            key_to_input(PhysicalKey::Code(KeyCode::PageUp), pressed, false),
            Some(InputEvent::BacklogPrev)
        );
        assert_eq!(
            key_to_input(PhysicalKey::Code(KeyCode::PageDown), pressed, false),
            Some(InputEvent::BacklogNext)
        );
    }

    /// docs/147（M4）：Tab → `Tab`；Shift+Tab → `BackTab`。
    ///
    /// `key_to_input` 不带修饰键（签名冻结）：Shift 由 `window.rs` 跟踪
    /// `WindowEvent::ModifiersChanged` 后调用 [`apply_modifiers`] 归一化。
    #[test]
    fn tab_maps_to_tab_and_shift_tab_to_back_tab() {
        let pressed = ElementState::Pressed;
        let released = ElementState::Released;
        assert_eq!(
            key_to_input(PhysicalKey::Code(KeyCode::Tab), pressed, false),
            None,
            "与方向键/Enter 同走 Released 边沿"
        );
        assert_eq!(
            key_to_input(PhysicalKey::Code(KeyCode::Tab), released, false),
            Some(InputEvent::Tab)
        );
        assert_eq!(
            key_to_input(PhysicalKey::Code(KeyCode::Tab), released, true),
            None,
            "Tab 不是方向键：repeat 时丢弃"
        );
        // Shift 由窗口层跟踪；apply_modifiers：仅 Tab 在 Shift 下变 BackTab。
        assert_eq!(apply_modifiers(InputEvent::Tab, false), InputEvent::Tab);
        assert_eq!(apply_modifiers(InputEvent::Tab, true), InputEvent::BackTab);
        assert_eq!(apply_modifiers(InputEvent::BackTab, true), InputEvent::BackTab);
        assert_eq!(
            apply_modifiers(InputEvent::Right, true),
            InputEvent::Right,
            "Shift 不改其它键语义（不是新的方向事件）"
        );
        assert_eq!(InputEvent::Tab.name(), "Tab");
        assert_eq!(InputEvent::BackTab.name(), "BackTab");
        assert!(InputEvent::ALL_NAMES.contains(&"Tab") && InputEvent::ALL_NAMES.contains(&"BackTab"));
    }

    /// Ctrl 是唯一需要抬起事件的键（原版拿它当持续态）。
    #[test]
    fn ctrl_reports_held_state_on_both_edges() {
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::ControlLeft),
                ElementState::Pressed,
                false
            ),
            Some(InputEvent::SkipHeld(true))
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::ControlLeft),
                ElementState::Released,
                false
            ),
            Some(InputEvent::SkipHeld(false)),
            "Ctrl 抬起必须发事件，否则快进停不下来"
        );
        // 空格抬起**会**发事件（KEYUP 语义），所以这里改用未映射的 KeyZ
        // 验证「Ctrl 的特殊处理没把别的键带偏」
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::KeyZ),
                ElementState::Released,
                false
            ),
            None,
            "未映射键在抬起时仍应是 None"
        );
    }

    /// 退格：docs/241 起仅作为 SLG 战斗原始键（Pressed → SlgKey(0x08)，用于退出真实战斗预览）；
    /// 原版 ADV/map 语义表没有它 → Released 仍无事件、不产生任何 ADV/map 事件。
    #[test]
    fn backspace_is_only_an_slg_raw_key() {
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::Backspace),
                ElementState::Pressed,
                false
            ),
            Some(InputEvent::SlgKey(0x08)),
            "Backspace 只在 Pressed 发 SLG 原始键 0x08（docs/241 预览返回）"
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::Backspace),
                ElementState::Released,
                false
            ),
            None,
            "退格在原版 ADV/map 语义表（sub_4239D0）里不存在 → Released 仍无事件"
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::Backspace),
                ElementState::Pressed,
                true
            ),
            None,
            "Backspace 自动重复被丢弃（只认首次按下）"
        );
    }

    /// ★ 触发边沿的非对称性 —— 这次 KEYUP 修正的**回归防线**。
    ///
    /// 如果有人把触发边沿改回 `Pressed`，下面两组断言会立刻互相矛盾。
    #[test]
    fn key_release_and_unknown_keys_are_ignored() {
        // 未映射的键：两个边沿都不产生事件
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::KeyZ),
                ElementState::Pressed,
                false
            ),
            None,
            "未映射的键不该产生事件"
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::KeyZ),
                ElementState::Released,
                false
            ),
            None,
            "未映射的键在抬起时也不该产生事件"
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::Unidentified),
                ElementState::Pressed,
                false
            ),
            None,
            "认不出的物理键不该产生事件"
        );

        // ★ 已映射的键：KEYDOWN 必须静默，KEYUP 必须发事件
        //
        // 这是 `docs/74` §5.1 的直接编码：除了 PageUp/PageDown，
        // 所有键都在 `0x4239D0`（KEYUP）里处理。
        // 注意：Space / KeyA 还会在 KEYDOWN 产生 InputEvent::SlgKey（SLG 战斗原始键，docs/189；
        // 见 slg_raw_keys_fire_on_keydown_and_encode_shift），所以不放在这个「KEYDOWN 静默」循环里；
        // 它们抬起时仍各自产生 ToggleUi / ToggleAuto（已在上面 SLG 测试里断言）。
        for (code, name) in [
            (KeyCode::Enter, "回车"),
            (KeyCode::Escape, "Esc"),
            (KeyCode::ArrowUp, "上"),
            (KeyCode::ArrowDown, "下"),
            (KeyCode::ArrowLeft, "左"),
            (KeyCode::ArrowRight, "右"),
        ] {
            assert_eq!(
                key_to_input(PhysicalKey::Code(code), ElementState::Pressed, false),
                None,
                "{name}（{code:?}）在 KEYDOWN 不该发事件 —— docs/74：它只在 KEYUP"
            );
            assert!(
                key_to_input(PhysicalKey::Code(code), ElementState::Released, false).is_some(),
                "{name}（{code:?}）在 KEYUP 必须发事件，否则这个键彻底失效"
            );
        }
    }

    /// Esc 只产出 Cancel；「是否退出」由 App 的策略决定（默认退出）。
    ///
    /// Esc 在 **KEYUP**（`docs/74` §5.1：`0x423C02` default 分支，所有状态）。
    #[test]
    fn escape_maps_to_cancel_not_quit() {
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::Escape),
                ElementState::Pressed,
                false
            ),
            None,
            "Esc 在 KEYDOWN 不发"
        );
        assert_eq!(
            key_to_input(
                PhysicalKey::Code(KeyCode::Escape),
                ElementState::Released,
                false
            ),
            Some(InputEvent::Cancel),
            "Esc 必须在 KEYUP 发 Cancel"
        );
    }

    // ---- 6) 鼠标 ----

    /// 左键按下/松开分别产出 PointerDown/PointerUp，坐标是游戏坐标；黑边上不产生。
    /// （docs/164：原版 `WM_LBUTTONDOWN`/`WM_LBUTTONUP` 两条独立消息；`Click` 由松开时的
    /// `MouseButtonTracker` 合成，见下一条测试。）
    #[test]
    fn click_uses_game_coords_and_ignores_letterbox() {
        let vp = Viewport::fit(1280, 960);
        let ev = button_to_input(
            MouseButton::Left,
            ElementState::Pressed,
            Some((640.0, 480.0)),
            vp,
        );
        assert_eq!(ev, Some(InputEvent::PointerDown { x: 320.0, y: 240.0 }));

        // 800×480 的左黑边：不产生事件（clamp 会造出假点击）
        let vp = Viewport::fit(800, 480);
        assert_eq!(
            button_to_input(
                MouseButton::Left,
                ElementState::Pressed,
                Some((10.0, 240.0)),
                vp
            ),
            None,
            "黑边上的左键必须被忽略"
        );
        // 还没收到 CursorMoved 时点击：没有位置，不发假坐标
        assert_eq!(
            button_to_input(MouseButton::Left, ElementState::Pressed, None, vp),
            None
        );
        // 松开：视口内 → PointerUp（不是 Click；Click 由 tracker 合成）
        assert_eq!(
            button_to_input(
                MouseButton::Left,
                ElementState::Released,
                Some((400.0, 240.0)),
                vp
            ),
            Some(InputEvent::PointerUp { x: 320.0, y: 240.0 })
        );
        // 右键 = **`sub_423E30` 的按状态分派**（退 Backlog / 关自动 / 切 UI）。
        //
        // # 这条断言改过三次，每次的原因都值得记
        //
        // ① 最初断言 `Some(InputEvent::Cancel)` —— 把右键当成 Esc。
        //    那个映射**没有任何证据**，`docs/63` 用机器码证明它不可达。
        //
        // ② 随后改成断言 `None`（右键什么都不做）。依据是 `docs/63` §2.5
        //    「`wParam` 的 `MK_*` 位上界 `0x1F` < 消费端要求的 `0x21`」。
        //    **那个论证没错，但只覆盖了一条通道**：`0x4049C0` 里还有
        //    `CGMan::OnRButtonDown`（IAT `0x4D30C8`），旧结论从未追进它内部。
        //
        // ③ 随后断言 `ToggleUi`。依据是**用户实机实测**（2026-12）：
        //    「x，和右键一样是……隐藏对话框的……和空格是同一个」。
        //    实机观察本身没错，但它只覆盖了常规对白那**一个分支**。
        //
        // ④ 现在断言 `PointerCancel`。依据是 `sub_423E30` 的伪 C + 汇编
        //    （`0x423E30`：`mov eax,[ecx+130h]` / `cmp eax,10h` / `jnz` /
        //    `call sub_425DA0` / `retn 0Ch`）：状态 16（Backlog）时右键是
        //    **退出 Backlog**，不是隐藏 UI。玩家 2026-12-10 报的
        //    「上面点右键会直接把它隐藏掉，而不会返回」就是 ③ 漏掉的那一步。
        //
        // ⚠ 这条断言的**主要目的**是两个「不是」：
        //    * 不是 `Cancel`（Esc 四级级联，最后一步是进菜单）；
        //    * 不是 `ToggleUi`（只有状态 5..8 且非 Backlog/自动 才等价于它）。
        //    任何一个「改回去」都会让这条测试变红（变异测试要求）。
        assert_eq!(
            button_to_input(MouseButton::Right, ElementState::Pressed, None, vp),
            Some(InputEvent::PointerCancel),
            "右键 = `sub_423E30` 按状态分派（2026-12-10 机器码定案）；\
             不得产出 ToggleUi（Backlog 里会隐藏 UI 而不是返回），\
             也不得产出 Cancel（那是 Esc 的四级级联）"
        );
        // 右键与指针位置无关：给不给坐标都产出同一个事件
        assert_eq!(
            button_to_input(
                MouseButton::Right,
                ElementState::Pressed,
                Some((400.0, 240.0)),
                vp
            ),
            Some(InputEvent::PointerCancel),
            "右键的行为与指针位置无关"
        );
        // 定点反向断言：右键**不得**退化成 Esc 或空格的两个旧映射。
        //
        // 上面 `assert_eq!` 已经排除了它们，但仍然单独写一遍：
        // 一旦有人把映射改回去，报错信息里要能一眼看出「改回去的是哪一个」，
        // 而不是只看到「期望 PointerCancel，实际 ToggleUi/Cancel」。
        for wrong in [InputEvent::Cancel, InputEvent::ToggleUi] {
            assert_ne!(
                button_to_input(MouseButton::Right, ElementState::Pressed, None, vp),
                Some(wrong),
                "右键**不是** {wrong:?}：两者与原版 `sub_423E30` 的分派链不同步\
                 （详见 `InputEvent::PointerCancel` 的对照表）"
            );
        }
        // 抬起仍然不产出事件（本作只在按下时触发）
        assert_eq!(
            button_to_input(MouseButton::Right, ElementState::Released, None, vp),
            None,
            "右键抬起不重复触发"
        );
        // 中键不关心
        assert_eq!(
            button_to_input(
                MouseButton::Middle,
                ElementState::Pressed,
                Some((400.0, 240.0)),
                vp
            ),
            None
        );
    }

    /// docs/164：左键逐消息翻译器 —— Pressed→PointerDown、Released→PointerUp（+ 给其余界面的
    /// `Click`，坐标取按下点）。地图用 PointerDown/PointerUp 做 3→4→5 状态机，忽略 Click。
    #[test]
    fn left_button_tracker_separates_pointer_down_up_and_keeps_click_for_other_screens() {
        let vp = Viewport::fit(1280, 960); // 游戏坐标 = 窗口像素 / 2
        let mut t = MouseButtonTracker::new();
        // 按下：只发 PointerDown，不发 Click（否则地图按下就会把 Click 当作 down+up 确认）
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((200.0, 120.0)), vp),
            vec![InputEvent::PointerDown { x: 100.0, y: 60.0 }]
        );
        assert!(t.left_is_down());
        // 在同一点松开：先 PointerUp，再给其余界面一条 Click（坐标 = 按下点）
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Released, Some((200.0, 120.0)), vp),
            vec![
                InputEvent::PointerUp { x: 100.0, y: 60.0 },
                InputEvent::Click { x: 100.0, y: 60.0 },
            ]
        );
        assert!(!t.left_is_down());
        // 没有记录按下就松开（失焦后）：只发 PointerUp，不造假 Click
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Released, Some((200.0, 120.0)), vp),
            vec![InputEvent::PointerUp { x: 100.0, y: 60.0 }]
        );
        // 按下 A → 拖到 B 松开：PointerUp 取松开点 B（地图据此确认新按钮/取消），
        // 给其余界面的 Click 仍取按下点 A（= 旧实现在按下时发 Click 的等价语义，一次按下只发一条）
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((200.0, 120.0)), vp),
            vec![InputEvent::PointerDown { x: 100.0, y: 60.0 }]
        );
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Released, Some((800.0, 400.0)), vp),
            vec![
                InputEvent::PointerUp { x: 400.0, y: 200.0 },
                InputEvent::Click { x: 100.0, y: 60.0 },
            ]
        );
        // 黑边上按下不记录任何东西、不产事件；黑边上的松开只发 PointerUp（未裁剪坐标，画面外），
        // 因为没记录过按下 → 不合成 Click
        let vp800 = Viewport::fit(800, 480); // 游戏 640×480，scale=1，左右黑边各 80px
        assert!(t
            .on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((10.0, 240.0)), vp800)
            .is_empty());
        assert_eq!(
            t.on_mouse_input(MouseButton::Left, ElementState::Released, Some((10.0, 240.0)), vp800),
            vec![InputEvent::PointerUp { x: -70.0, y: 240.0 }]
        );
        // 视口内按下 → 拖进黑边/视口外松开：PointerUp 取**未裁剪**游戏坐标（-70 → hit_button None → 取消），
        // Click 仍取按下点（其它界面语义不变）
        let mut t2 = MouseButtonTracker::new();
        assert_eq!(
            t2.on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((200.0, 120.0)), vp800),
            vec![InputEvent::PointerDown { x: 120.0, y: 120.0 }]
        );
        assert_eq!(
            t2.on_mouse_input(MouseButton::Left, ElementState::Released, Some((10.0, 240.0)), vp800),
            vec![
                InputEvent::PointerUp { x: -70.0, y: 240.0 },
                InputEvent::Click { x: 120.0, y: 120.0 },
            ]
        );
        // 光标缓存被 CursorLeft 清掉后松开：PointerUp 用画面外哨兵 (-1,-1) → 地图取消；不确认
        let mut t3 = MouseButtonTracker::new();
        let _ = t3.on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((200.0, 120.0)), vp);
        assert_eq!(
            t3.on_mouse_input(MouseButton::Left, ElementState::Released, None, vp),
            vec![
                InputEvent::PointerUp { x: -1.0, y: -1.0 },
                InputEvent::Click { x: 100.0, y: 60.0 },
            ]
        );
        // 失焦清掉未完成的按下记录：回来松开只发 PointerUp，不发 Click
        let mut t4 = MouseButtonTracker::new();
        let _ = t4.on_mouse_input(MouseButton::Left, ElementState::Pressed, Some((200.0, 120.0)), vp);
        t4.on_focus_lost();
        assert!(!t4.left_is_down());
        assert_eq!(
            t4.on_mouse_input(MouseButton::Left, ElementState::Released, Some((200.0, 120.0)), vp),
            vec![InputEvent::PointerUp { x: 100.0, y: 60.0 }]
        );
        // 右键：按下 PointerCancel、松开无事件；中键无事件
        assert_eq!(
            t.on_mouse_input(MouseButton::Right, ElementState::Pressed, Some((200.0, 120.0)), vp),
            vec![InputEvent::PointerCancel]
        );
        assert!(t
            .on_mouse_input(MouseButton::Right, ElementState::Released, Some((200.0, 120.0)), vp)
            .is_empty());
        assert!(t
            .on_mouse_input(MouseButton::Middle, ElementState::Pressed, Some((200.0, 120.0)), vp)
            .is_empty());
        // 新变体的 name/ALL_NAMES
        assert_eq!(InputEvent::PointerDown { x: 0.0, y: 0.0 }.name(), "PointerDown");
        assert_eq!(InputEvent::PointerUp { x: 0.0, y: 0.0 }.name(), "PointerUp");
        assert!(InputEvent::ALL_NAMES.contains(&"PointerDown") && InputEvent::ALL_NAMES.contains(&"PointerUp"));
    }

    /// 滚轮：行增量保留符号与大小，像素增量折算成行且非零输入不丢。
    #[test]
    fn wheel_converts_lines_and_pixels() {
        assert_eq!(wheel_to_lines(MouseScrollDelta::LineDelta(0.0, 1.0)), 1);
        assert_eq!(wheel_to_lines(MouseScrollDelta::LineDelta(0.0, -3.0)), -3);
        assert_eq!(wheel_to_lines(MouseScrollDelta::LineDelta(0.0, 0.0)), 0);

        let px = |y: f64| MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, y));
        assert_eq!(wheel_to_lines(px(80.0)), 2, "80 px / 40 = 2 行");
        assert_eq!(wheel_to_lines(px(-120.0)), -3);
        // 不足一行也要有方向，不能被舍成 0
        assert_eq!(wheel_to_lines(px(5.0)), 1, "细小上滚不能被吃掉");
        assert_eq!(wheel_to_lines(px(-5.0)), -1);
        assert_eq!(wheel_to_lines(px(0.0)), 0);
    }
}
