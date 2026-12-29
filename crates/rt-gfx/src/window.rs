//! winit 0.30 事件循环 + 渲染循环 + 输入分发。
//!
//! # winit 0.30 的顺序约束
//!
//! **窗口只能在 `resumed()` 里建**：`EventLoop::new()` 之前建窗口会 panic
//! （0.30 把窗口创建挪进了 `ActiveEventLoop`）。所以 [`App`] 一开始什么
//! 都没有，`resumed` 里才拿到窗口与 [`Renderer`]。
//!
//! 贴图上传因此也必须发生在 `resumed` 之后：调用方通过
//! [`App::on_ready`] 注册一个回调，渲染器建好后立刻执行一次，
//! 在那里做 `upload` 并返回绘制列表。
//!
//! # 为什么要 `Arc<Window>`
//!
//! `wgpu::Instance::create_surface` 需要窗口活得比 surface 久，
//! 且 `Surface<'static>` 要求所有权。用 `Arc` 一份给 surface，
//! 一份留在 `App` 里推送事件。
//!
//! # 三条回调各管一段
//!
//! ```text
//! resumed ──▶ on_ready(&mut Renderer) -> Vec<SpriteDraw>              只调一次：上传贴图
//! 输入事件 ─▶ on_input(InputEvent, &mut Renderer) -> Vec<SpriteDraw>   每次输入都调
//! 每帧     ─▶ on_frame(dt, &mut Renderer) -> Vec<SpriteDraw>          每次重绘前都调
//! ```
//!
//! [`App::on_ready`] 解决「贴图只能在有 GPU 之后上传」；
//! [`App::on_input`] 解决「绘制列表要随输入变化」；
//! [`App::on_frame`] 解决「绘制列表要**随时间**变化」。
//!
//! 最后一个不是锦上添花：`.rat` 的动画几乎全是 alpha 在跑
//! （38393 对相邻关键帧里 RGB 从未变化，见 `docs/28-rat格式.md` §5.4），
//! 而 alpha 不随时间推进就永远是一张静态图 —— 标题菜单的五个按钮只能
//! 「啪」地同时出现，错峰淡入做不出来。所以只要游戏画面里有动画，
//! 就需要一个「每帧都会被问一次：这一帧画什么」的钩子。
//!
//! 三者返回的列表语义相同：**整体替换**当前的绘制列表
//! （见 [`App::on_input`] 的说明）。同时注册了 [`App::on_frame`] 时，
//! 它**独占**本帧的画面 —— 这条取舍的完整理由写在 [`App::on_frame`] 上。
//!
//! # 逐帧节奏从哪来
//!
//! 不另开线程、不另设定时器：`ControlFlow::Poll` + [`about_to_wait`] 里的
//! `request_redraw()` 已经保证「每一轮事件循环恰好一次 `RedrawRequested`」，
//! 而 `on_frame` 就在 `RedrawRequested` 里、`begin_frame` 成功之后被调用一次。
//! 上限由 present 的 vsync 决定，下限由事件循环的轮询决定。
//!
//! [`about_to_wait`]: ApplicationHandler::about_to_wait
//!
//! # 坐标：逻辑坐标 ↔ 窗口像素
//!
//! [`SpriteDraw`] 里的 `x/y/size` 全部是**逻辑坐标**（默认 640×480 那套），
//! 直接原样交给 [`Renderer`] —— 「逻辑 → 表面像素」的等比缩放与居中
//! 由顶点着色器一次算完（[`crate::ViewTransform`] 提供 `scale` / `offset`）。
//!
//! 鼠标走**同一个**变换的反向（[`Viewport::from_view`] + [`Viewport::to_game`]），
//! 所以**画到哪就能点到哪**，黑边上的点击不产生事件。
//!
//! 逻辑分辨率与窗口像素因此完全解耦：
//!
//! ```text
//! 640×480 窗口   → scale 1.00，无黑边（绘制参数与改造前逐参数相同）
//! 1280×960 窗口  → scale 2.00，无黑边
//! 2048×1152 全屏 → scale 2.40，画面 1536×1152，左右各 256 黑边
//! ```
//!
//! # 全屏
//!
//! [`set_start_fullscreen`] 设一个「下次开窗就全屏」的请求（命令行 `--fullscreen`
//! 走这条路）；[`App::set_fullscreen`] 是运行时开关，F11 直接翻它。
//! 两条路径都只改 winit 的窗口状态，**逻辑分辨率不变** —— 全屏能铺满靠的是
//! 上面的等比缩放，而不是把游戏改成去画 1920×1080。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::input::{self, InputEvent, Viewport};
use crate::renderer::{RenderError, Renderer, TextureId};

/// 进程级的「开窗时是否直接全屏」标志。
///
/// # 为什么是全局而不是 `App` 的字段
///
/// 命令行 `--fullscreen` 是**进程启动参数**，而 `App::new` 在各模式里被调用
/// （7 处），逐个加一个参数就要改 7 个签名 —— 且它们和「全屏」毫无业务关系。
/// 用它当「下个窗口要全屏」的一次性请求，各模式一行都不用改。
///
/// # 为什么用 `AtomicBool` 而不是 `static mut`
///
/// 本 crate `#![forbid(unsafe_code)]`。原子读写的成本在这里可以忽略
/// （只在开窗时读一次）。
static START_FULLSCREEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 请求「下一次建窗时直接进入全屏」。
///
/// 必须在 `App::run()` **之前**调用（命令行解析完就调）。
/// 已经开着的窗口要用 [`App::set_fullscreen`] 切换。
pub fn set_start_fullscreen(yes: bool) {
    START_FULLSCREEN.store(yes, std::sync::atomic::Ordering::Relaxed);
}

/// 当前「开窗时是否全屏」的请求值。
pub fn start_fullscreen() -> bool {
    START_FULLSCREEN.load(std::sync::atomic::Ordering::Relaxed)
}

/// 一帧要画的东西：贴图句柄 + **游戏坐标**位置。
#[derive(Debug, Clone, Copy)]
pub struct SpriteDraw {
    /// 已上传的贴图
    pub texture: TextureId,
    /// 游戏坐标 X（左上角，640×480 体系）
    pub x: f32,
    /// 游戏坐标 Y（左上角，640×480 体系）
    pub y: f32,
    /// 绘制尺寸 `(w, h)`，单位**游戏坐标**。
    ///
    /// `None` = 用贴图自身尺寸（整张原尺寸绘制）。
    /// 裁剪时这里会是裁剪块的大小。
    pub size: Option<(f32, f32)>,
    /// 要画贴图的哪一部分：`(u0, v0, u1, v1)`，归一化 0..1。
    ///
    /// 默认整张 `(0,0,1,1)`。用 [`SpriteDraw::clipped`] 可以只画一部分，
    /// 这让"一张 T32 里有多个部件"的情况可以只显示其中一块
    /// （见 `docs/22-UI分层细化.md`）。
    pub uv: [f32; 4],
    /// 透明度 `0..=255`。`255` = 完全不透明（默认），`0` = 完全不可见。
    ///
    /// # 为什么是 `u8` 而不是 `f32`
    ///
    /// 这个字段的源头是 `.rat` 关键帧的 `diffuse`（`0xAARRGGBB`，A 就是 u8），
    /// 中间不做任何表示转换，换算只发生在 [`Renderer::draw_uv_alpha`] 里。
    /// 用 `f32` 会让「255 是不是等于 1.0」变成一个各调用点自己决定的问题。
    ///
    /// 默认 255 保证了改造前的所有调用点（只写 `new` / `clipped`）行为不变。
    pub alpha: u8,
    /// 是否使用加法混合（`BlendMode::Additive`，对应 `Iks2DGrp.c:11829` `flags & 2 != 0`）。
    pub additive: bool,
    /// **无贴图纯色填充**：`Some([R, G, B, A])` 时忽略 [`SpriteDraw::texture`] 与
    /// [`SpriteDraw::uv`]，用这个颜色填满 `(x, y, size)`。
    ///
    /// # 它对应什么
    ///
    /// `.prm`（原版 `CPRMObj`）：一组顶点 + 每个 tick 由 `.rat` 灌进来的顶点色，
    /// **没有纹理名**。D3D 侧的材质 stage 是 `COLORARG1 = TEXTURE`，采到的是
    /// 空闲纹理（语义上等于纯白），所以 `MODULATE(TEXTURE, DIFFUSE) == DIFFUSE` ——
    /// 纯色就是这么来的（`_tmp/rev-prm-overlay/SPEC-prm.md` §4）。
    ///
    /// # 不透明度
    ///
    /// 最终 A = `颜色.A * alpha / 255`。两者都给 alpha 时**相乘**而不是二选一：
    /// 调用方要么只给颜色里的 A（`alpha` 保持 255），要么只给 `alpha`
    /// （颜色 A 给 255），要么两者都给 —— 三种都自洽，没有「哪一处被静默忽略」。
    pub solid: Option<[u8; 4]>,
}

impl SpriteDraw {
    /// 按贴图 + 位置构造（画整张，尺寸取贴图自身，完全不透明）。
    pub fn new(texture: TextureId, x: f32, y: f32) -> Self {
        Self {
            texture,
            x,
            y,
            size: None,
            uv: [0.0, 0.0, 1.0, 1.0],
            alpha: u8::MAX,
            additive: false,
            solid: None,
        }
    }

    /// 只画贴图的一部分。
    ///
    /// * `dst_size` —— 画在屏幕上的尺寸 `(w, h)`，通常等于 `src` 的宽高（1:1）
    /// * `src` —— 贴图内要采样的矩形 `(x, y, w, h)`，单位贴图像素
    /// * `texture_size` —— 整张贴图的尺寸
    ///
    /// 三者关系：`stride` 决定采样哪块，`dst_size` 决定画多大。
    pub fn clipped(
        texture: TextureId,
        x: f32,
        y: f32,
        dst_size: (u32, u32),
        src: (u32, u32, u32, u32),
        texture_size: (u32, u32),
    ) -> Self {
        let (tw, th) = (texture_size.0.max(1) as f32, texture_size.1.max(1) as f32);
        let (sx, sy, sw, sh) = src;
        let u0 = (sx as f32 / tw).clamp(0.0, 1.0);
        let v0 = (sy as f32 / th).clamp(0.0, 1.0);
        let u1 = ((sx + sw) as f32 / tw).clamp(0.0, 1.0);
        let v1 = ((sy + sh) as f32 / th).clamp(0.0, 1.0);
        Self {
            texture,
            x,
            y,
            size: Some((dst_size.0 as f32, dst_size.1 as f32)),
            uv: [u0, v0, u1, v1],
            alpha: u8::MAX,
            additive: false,
            solid: None,
        }
    }

    /// 构造一个**无贴图**的纯色四边形（`.prm` 的等价物）。
    ///
    /// `size` 必须显式给：没有贴图就没人能回答「原尺寸是多少」。
    /// `rgba[3]` 可以直接放关键帧的 alpha（此时不要再 `.with_alpha()` 一遍，
    /// 否则会相乘 —— 这是刻意的语义，见 [`SpriteDraw::solid`] 字段的说明）。
    ///
    /// 加法混合用 `.with_additive(true)` 挂上去（`.prm` 的 `state & 0x2`）。
    pub fn solid(x: f32, y: f32, size: (f32, f32), rgba: [u8; 4]) -> Self {
        Self {
            // 纯色四边形不采样贴图；这个句柄只是一个不可能被用在真实纹理上的哨兵。
            // `Renderer::free_texture` 对越界句柄是幂等的，误传也不会污染槽位池。
            texture: TextureId(u32::MAX),
            x,
            y,
            size: Some(size),
            uv: [0.0, 0.0, 1.0, 1.0],
            alpha: u8::MAX,
            additive: false,
            solid: Some(rgba),
        }
    }

    /// 设置透明度（builder 风格，可链式调用）。
    ///
    /// 单独一个方法而不是往 `new` 加参数：现有的 5 处调用点（`ui_layout`、
    /// `plain`、`adv`、`interactive`）一行都不用改，`.rat` 侧则写成
    /// `SpriteDraw::new(t, x, y).with_alpha(k.alpha)`，读起来就是「再多一个属性」。
    pub fn with_alpha(mut self, alpha: u8) -> Self {
        self.alpha = alpha;
        self
    }

    /// 设置加法混合（`true` = `SrcAlpha + One`，用于 `flags & 2 != 0` 的光效贴图）。
    pub fn with_additive(mut self, additive: bool) -> Self {
        self.additive = additive;
        self
    }
}

/// 纯色四边形的最终不透明度：`颜色.A * alpha / 255`。
///
/// 两处 alpha 同时存在时**相乘**而不是二选一：它们语义不同 ——
/// [`SpriteDraw::alpha`] 是「整体再淡一点」（`.rat` 关键帧的 A），
/// 颜色里的 A 是「这个纯色本身多不透明」。
///
/// `255`（默认值）恒等于「不参与运算」（`a * 255 / 255 == a`），
/// 所以只用其中一处也正确 —— 这条性质由 `combine_alpha_is_identity_for_255` 钉住。
fn combine_alpha(color_a: u8, alpha: u8) -> u8 {
    (u16::from(color_a) * u16::from(alpha) / 255) as u8
}

/// 渲染器就绪后的回调：上传贴图、返回要画什么。
///
/// 参数是刚建好的 [`Renderer`]，返回绘制列表。
pub type SetupFn = Box<dyn FnMut(&mut Renderer) -> Vec<SpriteDraw>>;

/// 输入回调：收到一个语义输入事件，可以改自己的状态，返回**新的**绘制列表。
///
/// # 返回值语义：整体替换
///
/// 返回的列表会**整体替换**当前绘制列表。所以「这次输入不改变画面」时，
/// 请把上一次的列表（或重新算一遍的等价列表）原样返回 ——
/// 返回空 `Vec` 的含义是**清屏**，不是「不变」。
///
/// 为什么不做成 `Option<Vec<_>>`：调用方多数是「改了个可见标志再全量重算」，
/// 每次都得包一层 `Some` 反而啰嗦；而「返回空 = 清屏」是一条容易记住的规则。
///
/// # 为什么参数里有 `&mut Renderer`
///
/// 后续模式要在输入里上传新贴图（例如翻页换背景）。现在演示模式用不到，
/// 但接口先留出来，免得将来再加一个回调类型。
///
/// # 同时注册了 [`App::on_frame`] 时
///
/// 本回调**仍然会被调用**（状态变更照常生效），但它的返回值不再决定画面 ——
/// 画面由 [`App::on_frame`] 每帧重算。所以两者要共享同一份状态
/// （现有模式用的都是 `Rc<RefCell<_>>`），否则「输入改了状态却没人画」。
pub type InputFn = Box<dyn FnMut(InputEvent, &mut Renderer) -> Vec<SpriteDraw>>;

/// 逐帧回调：**每渲染一帧前调用一次**，返回这一帧要画的精灵列表。
///
/// 参数 `dt` 是距上一帧的秒数（`f32`），调用方拿它推进自己的时间轴。
/// 与 [`InputFn`] 的区别只有一条：那个**只在有输入时**触发，
/// 这个**每帧**都触发 —— 动画只能靠后者。
///
/// # `dt` 的两条保证
///
/// * **第一帧不是 0**，而是恒定的一帧时长（1/60 秒，即 `.rat` 的一个游戏帧）。
///   这一帧的墙钟耗时里塞着建窗口、请求 GPU、编译着色器，直接用会得到
///   几百毫秒的假 `dt`，动画一开始就跳过去一大段。
/// * **不会超过 0.1 秒**（stall 截断）。拖窗口、最小化、断点都会让事件循环
///   停几百毫秒到几秒；不截断的话恢复时的第一帧会「快进」掉整段动画
///   （标题菜单会直接跳到淡出后的黑屏）。截断的代价是这段时间被丢弃，
///   这正是游戏中「卡顿」该有的表现。
///
/// 两个数字见 [`FIRST_FRAME_DT`] / [`MAX_FRAME_DT`]。
///
/// # ⚠️ `dt` 只能做动画，**不能做长计时**
///
/// 上面第二条保证（截断）对动画是对的，但它让「用 `dt` 累加到 1.5 秒以上」
/// 的计时**系统性偏慢且随时间累积**：一次 500 ms 卡顿被截成 100 ms，
/// 基于 `dt` 的 1500 ms 计时就变慢 400 ms。原版用绝对时间（QPC），
/// 没有这个问题（`docs/39-Iks基础层核对.md` §5.5 / §8.6）。
///
/// 所以：
///
/// * **动画**（`.rat` alpha、打字机）→ 继续用 `dt` 累加，**与原本一致**：
///   原版打字机也只用 `dt`（`docs/34-打字机.md`）。
/// * **长计时**（自动翻页 1500 / 2500 / 300 ms）→ 用 [`crate::Deadline`]，
///   在闭包里持有、每帧 `poll()` 一次。**`on_frame` 的签名因此不需要变。**
///
/// # 与 [`InputFn`] 同时注册时
///
/// `on_frame` 的返回值决定画面，`on_input` 的返回值不参与绘制
/// （`on_input` 本身照常被调用，状态变更照常生效）。
/// 理由与代价见 [`App::on_frame`]。
pub type FrameFn = Box<dyn FnMut(f32, &mut Renderer) -> Vec<SpriteDraw>>;

/// 可以从**回调闭包**里调用的退出句柄（见 [`App::exit_handle`]）。
///
/// # 为什么需要单独一个类型
///
/// [`App::request_exit`] 要 `&mut self`，而 `on_input` / `on_frame` 的闭包
/// 执行时 `App` 已经被可变借用了 —— 闭包拿不到 `&mut App`。
/// `ActiveEventLoop` 又只在事件处理函数里可见，闭包同样拿不到。
///
/// 于是退一步：`App` 持有 `Arc<AtomicBool>`，闭包拿同一份 `Arc`。
/// 回调里 `store(true)`，`about_to_wait` 里读出来并 `event_loop.exit()`。
///
/// # 为什么不能在回调里直接退
///
/// 当前这轮 `RedrawRequested` 可能正画到一半（已 `begin_frame` 未
/// `end_frame`）。在回调中途 `exit()` 会让事件循环在**不完整的帧**上退出，
/// 部分驱动上表现为黑屏或设备丢失。
/// 所以只置标志位，统一在 `about_to_wait` 消费 —— 那时这一帧已经画完。
#[derive(Clone, Debug)]
pub struct ExitHandle {
    flag: Arc<AtomicBool>,
}

impl ExitHandle {
    /// 请求退出（可重复调用，幂等）。
    pub fn request_exit(&self) {
        self.flag.store(true, Ordering::Relaxed);
    }

    /// 是否已请求退出。调试与测试用。
    pub fn is_requested(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }
}

/// 可以从**回调闭包**里调用的逐帧开关（见 [`App::animate_handle`]）。
///
/// # 为什么需要单独一个类型
///
/// 与 [`ExitHandle`] 完全同一个理由：[`App::set_animate`] 要 `&mut self`，
/// 而 `on_frame` / `on_input` 的闭包执行时 `App` 已被可变借用，拿不到。
///
/// 而「这一帧画完还有没有东西在动」只有**帧回调自己**知道（它持有打字机、
/// 淡变、`.rat` 槽位、倒计时）。所以判据必须写在回调里，开关就也得能在
/// 回调里设。
///
/// # 典型用法
///
/// ```no_run
/// # use rt_gfx::window::App;
/// let mut app = App::new("demo", (640, 480));
/// let anim = app.animate_handle();
/// app = app.on_frame(Box::new(move |dt, _r| {
///     // 这一帧画完之后，下一轮还跑不跑
///     anim.set(self_busy());
///     Vec::new()
/// }));
/// # fn self_busy() -> bool { true }
/// ```
///
/// # 🔴 自锁风险（漏一项 = 永久卡死）
///
/// 设成 `false` 之后，`on_frame` 就不再被调用 —— **包括负责把它设回 `true`
/// 的回调自己**。所以任何靠 `dt` 推进的状态都必须出现在判据里：
///
/// | 状态 | 靠什么推进 | 漏了会怎样 |
/// |---|---|---|
/// | `\Wait` 倒计时 | `dt` 累减 | **脚本永久停住** |
/// | 淡变 | `dt` 累加 | 画面停在半透明 |
/// | 打字机 | `dt` 累加 | 字打一半不动 |
/// | `.rat` 动画 | `dt` | 动画冻住 |
///
/// 反过来，「等玩家按键」这种**不由 `dt` 推进**的状态不该进判据 ——
/// 它由窗口事件唤醒，正是要省掉的那种空转。
#[derive(Clone, Debug)]
pub struct AnimateHandle {
    flag: Arc<AtomicBool>,
}

impl AnimateHandle {
    /// 这一帧画完之后，下一轮要不要继续跑。
    pub fn set(&self, yes: bool) {
        self.flag.store(yes, Ordering::Relaxed);
    }

    /// 当前值。调试与测试用。
    pub fn get(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }
}

/// 每帧的第一帧 `dt`。
///
/// # 为什么是「一帧」而不是 0，也不是真实墙钟差值
///
/// * 不是 0：`dt == 0` 的一帧意味着「这一帧什么都没过去」，
///   纯靠累加 `dt` 推进的时间轴会原地不动，`1.0 / dt` 这类统计还会炸；
///   `.rat` 恒 60fps，给它恰好一帧的初值，误差最大 16.7ms，肉眼看不出。
/// * 也不是真实差值：第一帧的墙钟耗时里包含建窗口 + 请求设备 + 编译管线，
///   慢机器上几百毫秒很正常，那会让动画**一开窗就跳过前几百毫秒**。
///   与其猜一个「合理滞后」，不如从第一帧开始就按游戏帧率走。
pub const FIRST_FRAME_DT: f32 = 1.0 / 60.0;

/// 单帧 `dt` 的上限：0.1 秒（60fps 下约 6 个游戏帧）。
///
/// # 为什么是 0.1
///
/// * 常见 stall 的量级都远大于它：拖动窗口、最小化、断点、首次着色器编译，
///   几百毫秒到几秒。0.1 能把这些全部压平。
/// * 0.1 秒在 60fps 的动画里只相当于跳 6 帧 —— 对一次 2 秒的淡入是 5%，
///   肉眼看不出来；而如果不截断，一次 3 秒的最小化就会让标题菜单
///   直接跳完整段淡入淡出。
/// * 再小（例如 1/60）就等于「掉帧时时间不走」，动画会莫名其妙变慢；
///   再大（例如 1 秒）又挡不住一次正常的最小化。
///
/// # ⚠️ 这条截断只适用于动画，不适用于长计时
///
/// 截断丢掉的真实时间对动画是**特性**（卡顿不该让画面瞬移），但它会让
/// 「用 `dt` 累加到 1.5 秒以上」的计时系统性偏慢：一次 500 ms 卡顿被截成
/// 100 ms，基于 `dt` 的 1500 ms 计时就慢 400 ms，且连续掉帧时**误差累积**。
/// 原版用 QPC 绝对到期时间，没有这个问题
/// （`docs/39-Iks基础层核对.md` §5.5 / §8.6）。
///
/// 长计时请用 [`crate::Deadline`]（墙钟绝对时间 + `poll` 消费即清除），
/// 在 `on_frame` 的闭包里持有它即可，**不需要**改 [`FrameFn`] 的签名。
/// **不要**为了迁就长计时去调大这个常量 —— 那会毁掉动画的卡顿保护。
pub const MAX_FRAME_DT: f32 = 0.1;

/// 逐帧 `dt` 的计时器。
///
/// # 为什么单独成一个类型
///
/// 它把「时间怎么算」从「事件循环怎么转」里拆出来：`tick` 接受「现在」这个
/// 时刻参数，于是单测能直接给出任意间隔（16ms、5 秒、时间倒流），
/// 既不用真的等，也不必为了测 clamp 去等 0.1 秒。
/// 真机上只有一个调用点：`RedrawRequested` 里传 `Instant::now()`。
#[derive(Debug)]
struct FrameClock {
    /// 上一次取样时刻；`None` = 还没取过样，下一次就是第一帧
    last: Option<Instant>,
}

impl FrameClock {
    fn new() -> Self {
        Self { last: None }
    }

    /// 取一次 `dt`（秒）：第一帧给 [`FIRST_FRAME_DT`]，
    /// 之后是墙钟差值并截断到 `[0, MAX_FRAME_DT]`。
    ///
    /// 用 `saturating_duration_since` 而不是 `duration_since`：真机上 `Instant`
    /// 单调，但截断成 0 比「理论上不可能」的 panic 便宜得多。
    fn tick(&mut self, now: Instant) -> f32 {
        let Some(prev) = self.last.replace(now) else {
            return FIRST_FRAME_DT;
        };
        now.saturating_duration_since(prev)
            .as_secs_f32()
            .clamp(0.0, MAX_FRAME_DT)
    }

    /// 还没取过样（第一帧还没来）。只给单测用。
    #[cfg(test)]
    fn is_fresh(&self) -> bool {
        self.last.is_none()
    }
}

/// 把「按键事件 + 时刻」翻译成「要发给上层的语义事件」的**纯逻辑**。
///
/// # 为什么单独成一个类型（而不是塞进 [`App`]）
///
/// [`App`] 的方法要 `&mut Renderer`（`dispatch` 里调 `input` 回调），
/// 而单测里造不出 `Renderer`（它要 `Arc<Window>` 和真 GPU）。
/// 把「该发什么事件」从「发给谁」里剥出来之后，
/// **端到端时序就能在 `cargo test` 里完整验证** —— 这正是本类型存在的理由。
///
/// `App` 里持有一个实例，`RedrawRequested` / `KeyboardInput` 都委托给它。
///
/// # 与 [`crate::repeat::KeyRepeat`] 的分工
///
/// [`crate::repeat::KeyRepeat`] 只管「现在该重复几次」（纯计时，不认识按键事件）；
/// 本类型管「一次按键进来该产出哪些事件、每帧该补发哪些事件」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct KeyRepeatRouter {
    /// 计时状态
    repeat: crate::repeat::KeyRepeat,
}

impl KeyRepeatRouter {
    /// 没有键按住。
    fn idle() -> Self {
        Self {
            repeat: crate::repeat::KeyRepeat::idle(),
        }
    }

    /// 本类型的计时器（测试用：验证「系统 repeat 不重置计时」这类内部状态）。
    #[cfg(test)]
    fn repeat(&self) -> &crate::repeat::KeyRepeat {
        &self.repeat
    }

    /// 处理一次「按下」：返回调用方**现在**该发的事件。
    ///
    /// # 为什么按下那一刻返回 `[BacklogPrev]`
    ///
    /// 原版 KEYDOWN（`0x423D5E`→`0x423D66`）自己动一次，**然后**才挂 800ms
    /// 定时器。所以「按一下松开」是 1 次，不是 0 次。
    /// 重复只从 800ms 之后才开始补。
    fn on_press(&mut self, key: crate::repeat::RepeatKey, now: Instant) -> Vec<InputEvent> {
        if self.repeat.on_key_down(key, now) {
            vec![backlog_event(key)]
        } else {
            // 系统键盘 repeat 送来的重复 KEYDOWN：不翻页、不重置计时
            Vec::new()
        }
    }

    /// 处理一次「抬起」。返回空 —— 原版抬起只撤定时器，**不翻页**
    /// （`0x423B76 jne 0x423B40` 只删；翻页那条是「按下没成功」的兜底）。
    fn on_release(&mut self, key: crate::repeat::RepeatKey) -> Vec<InputEvent> {
        self.repeat.on_key_up(key);
        Vec::new()
    }

    /// 每帧调用：返回本帧要补发的事件（0 条或多条）。
    ///
    /// 可能 >1：掉帧时一帧跨过多个 20ms 边界，`tick` 会把欠的条数一次给出。
    fn on_tick(&mut self, now: Instant) -> Vec<InputEvent> {
        let count = self.repeat.tick(now);
        if count == 0 {
            return Vec::new();
        }
        // `tick` 只在处于连发状态时才非 0，所以这里 `active()` 必然有值
        match self.repeat.active() {
            Some(key) => vec![backlog_event(key); count as usize],
            None => Vec::new(),
        }
    }

    /// 失焦：断链（不需要按键）。
    fn on_focus_lost(&mut self) {
        self.repeat.clear();
    }
}

/// `RepeatKey` → 对应的 backlog 翻页事件（与 `input.rs` 的键盘映射一致）。
fn backlog_event(key: crate::repeat::RepeatKey) -> InputEvent {
    match key {
        crate::repeat::RepeatKey::PageUp => InputEvent::BacklogPrev,
        crate::repeat::RepeatKey::PageDown => InputEvent::BacklogNext,
    }
}

/// 把 winit 的物理键映射成「允许重复」的键。
///
/// # 为什么只映射 PageUp / PageDown
///
/// 原版 `0x423D10`（`WM_KEYDOWN` 分派）**只处理 `0x21`/`0x22` 两个键**，
/// 其余键（含四个方向键）只在 `WM_KEYUP` 响应一次，**没有重复定时器**
/// （`docs/74` §0 / `docs/75` §4）。
///
/// 所以这里返回 `None` 的键**不会**被喂给调度器 —— 方向键写再多也不会连发。
/// 这是有意为之：多实现一个错误行为比少实现一个功能更糟。
fn repeat_key_for(physical: PhysicalKey) -> Option<crate::repeat::RepeatKey> {
    match physical {
        PhysicalKey::Code(KeyCode::PageUp) => Some(crate::repeat::RepeatKey::PageUp),
        PhysicalKey::Code(KeyCode::PageDown) => Some(crate::repeat::RepeatKey::PageDown),
        _ => None,
    }
}

/// 同一帧内合并高频 `CursorMoved` 并去重相同逻辑坐标。
///
/// 高刷新率鼠标（125~1000Hz）会在两次 VSync 之间连续投递多条 `CursorMoved`：
/// 若每条都同步执行上层 `on_input` 并请求重绘，会不必要地反复重建绘制列表。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct PointerCoalescer {
    last_sent: Option<(f32, f32)>,
    pending: Option<(f32, f32)>,
}

impl PointerCoalescer {
    /// 记录新逻辑坐标：若与待派发或最近一次已派发坐标完全相同则返回 `false`。
    fn queue(&mut self, pos: (f32, f32)) -> bool {
        if self.pending == Some(pos) || (self.pending.is_none() && self.last_sent == Some(pos)) {
            return false;
        }
        self.pending = Some(pos);
        true
    }

    /// 取出合并后的最新坐标并记为已派发。
    fn take(&mut self) -> Option<(f32, f32)> {
        let pos = self.pending.take()?;
        self.last_sent = Some(pos);
        Some(pos)
    }

    /// 清空待处理移动**与已派发坐标**（光标离开窗口/失焦时使用）。
    ///
    /// `last_sent` 也必须清：场景已收到 `PointerLeave` 把自绘指针清掉，
    /// 若光标从**相同坐标**重新进入，旧 `last_sent` 会把这次移动去重掉，
    /// 系统光标已隐藏、自绘指针又不画——两个光标都没有。
    fn clear_pending(&mut self) {
        self.pending = None;
        self.last_sent = None;
    }
}

/// 窗口外壳：持有 event loop 与渲染器。
pub struct App {
    title: String,
    inner_size: (u32, u32),
    /// 在 `resumed` 里被填上
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    /// 要画的 sprite（游戏坐标；由 `setup` / `input` 生成）
    sprites: Vec<SpriteDraw>,
    /// 渲染器建好后的初始化回调
    setup: Option<SetupFn>,
    /// 输入回调
    input: Option<InputFn>,
    /// 逐帧回调（每帧渲染前一次）。`Some` 时由它接管画面
    frame: Option<FrameFn>,
    /// 逐帧 `dt` 的计时器（只在 `frame` 存在时才会被推进）
    clock: FrameClock,
    /// PageUp / PageDown 的「按住连翻」调度器（原版 800ms + 20ms 一次性链）。
    ///
    /// 见 [`crate::repeat`] 与 `docs/75`。**本字段不与 `clock` 共用时间源**：
    /// 帧时钟算的是「距上一帧多久」（用于动画），这里是「按住多久了」
    /// （用于长计时）。两者都由调用方传 `now` 进来，故不会引入两套时钟。
    key_repeat: KeyRepeatRouter,
    /// 启动失败时留给 `run` 返回的错误
    error: Option<RenderError>,
    /// 当前视口（逻辑画面在窗口里占哪块），`Resized` 时重算
    viewport: Viewport,
    /// 光标最后一次出现的**窗口物理像素**位置
    cursor: Option<(f32, f32)>,
    /// 最近一次 `WindowEvent::ModifiersChanged` 的修饰键状态（winit 0.30；KeyEvent 本身不带）。
    /// 目前只用来把 Shift 按住时的 Tab 归一化成 [`InputEvent::BackTab`]（舰内游走 map，docs/147）。
    modifiers: ModifiersState,
    /// 同帧高频鼠标移动合并器
    pointer_coalescer: PointerCoalescer,
    /// 左键逐消息翻译器（docs/164）：`MouseInput` Left Pressed/Released → `PointerDown` /
    /// `PointerUp`（+ 松开时合成供其余界面用的 `Click`，坐标取按下点）。
    /// 原版 `WM_LBUTTONDOWN`/`WM_LBUTTONUP` 是两条独立消息（`CApp::OnLButtonDown/Up`），
    /// 舰内游走 map 的按钮管理器 3→4→5 状态机与拖出取消依赖它。
    mouse_buttons: input::MouseButtonTracker,
    /// 是否把逻辑画面等比适配进窗口（`false` = 改造前的左上角 1:1）
    scale_to_window: bool,
    /// Esc 是否直接退出（`true` = 改造前行为）
    exit_on_escape: bool,
    /// 是否接受 F11 切换全屏（默认 `true`；无头/自动化场景可关掉）
    fullscreen_key: bool,
    /// 当前是否全屏（运行时状态，由 [`App::set_fullscreen`] / F11 维护）
    fullscreen: bool,
    /// 是否隐藏系统鼠标指针（默认 `false`；见 [`App::hide_system_cursor`]）
    hide_system_cursor: bool,
    /// 光标当前是否在窗口内（`CursorEntered`/`CursorLeft` 维护；建窗时按在内处理，
    /// 与旧行为一致，随后由进出事件纠正）。
    cursor_inside: bool,
    /// 窗口当前是否有焦点（`Focused` 维护；建窗时按有焦点处理）。
    focused: bool,
    /// 是否要**逐帧**跑（默认 `true`）。`false` 时事件循环进等待态，
    /// 只在有输入/需重绘时醒一次。见 [`App::animate`]。
    ///
    /// 用 `Arc<AtomicBool>` 而非 `bool`：回调里要通过 [`AnimateHandle`] 改它，
    /// 而回调拿不到 `&mut App`（理由同 [`ExitHandle`]）。
    animate_flag: Arc<AtomicBool>,
    /// 空闲时的唤醒间隔（见 [`App::idle_interval`]）
    idle_interval: Duration,
    /// 外部请求退出。用 `Arc<AtomicBool>` 而不是 `bool`，
    /// 因为发起请求的是**闭包**（拿不到 `&mut App`），见 [`App::exit_handle`]。
    exit_flag: Arc<AtomicBool>,
}

impl App {
    /// 建一个外壳。真正的窗口要等 `resumed`。
    pub fn new(title: impl Into<String>, inner_size: (u32, u32)) -> Self {
        Self {
            title: title.into(),
            inner_size,
            window: None,
            renderer: None,
            sprites: Vec::new(),
            setup: None,
            input: None,
            frame: None,
            clock: FrameClock::new(),
            key_repeat: KeyRepeatRouter::idle(),
            error: None,
            // 窗口还没建，先用「不缩放」的视口占位；`init` 里会换成渲染器算出的真实视口
            viewport: Viewport::pixel_exact(crate::logical_size()),
            cursor: None,
            modifiers: ModifiersState::empty(),
            pointer_coalescer: PointerCoalescer::default(),
            mouse_buttons: input::MouseButtonTracker::new(),
            scale_to_window: true,
            exit_on_escape: true,
            fullscreen_key: true,
            // 起始全屏来自进程级请求（命令行 `--fullscreen`），见 `set_start_fullscreen`
            fullscreen: start_fullscreen(),
            hide_system_cursor: false,
            cursor_inside: true,
            focused: true,
            animate_flag: Arc::new(AtomicBool::new(true)),
            idle_interval: Duration::from_millis(16),
            exit_flag: Arc::new(AtomicBool::new(false)),
        }
    }

    /// 注册「渲染器就绪」回调。
    ///
    /// 贴图上传必须放在这里，因为 winit 0.30 之前没有窗口、
    /// 也就没有 surface 可以配渲染器。
    pub fn on_ready(mut self, setup: SetupFn) -> Self {
        self.setup = Some(setup);
        self
    }

    /// 注册输入回调。见 [`InputFn`] 关于返回值语义的说明。
    pub fn on_input(mut self, input: InputFn) -> Self {
        self.input = Some(input);
        self
    }

    /// 注册逐帧回调：**每渲染一帧前调用一次**，返回这一帧要画的列表。
    ///
    /// 参数 `dt` 是距上一帧的秒数，由本模块算好：第一帧是 `FIRST_FRAME_DT`
    /// （1/60 秒），之后是墙钟差值截断到 `MAX_FRAME_DT`（0.1 秒）。
    /// 调用方不必自己 `Instant::now()` —— 否则每个模式都要重写一遍
    /// 「首帧给多少」和「stall 怎么截断」，而且十有八九会漏掉后者。
    ///
    /// # `on_frame` 与 [`App::on_input`] 同时注册时：**画面归 `on_frame`**
    ///
    /// 这是加这个钩子时唯一需要判断的事，结论是「每帧只有一个绘制权威」：
    ///
    /// * `on_frame` 的返回值**整体替换**绘制列表，决定这一帧；
    /// * `on_input` 照常被调用、状态变更照常生效，但它的返回值不再参与绘制；
    /// * **不注册 `on_frame` 时，行为与加这个钩子之前逐字节相同** ——
    ///   现有 5 个模式（`--ui` / `--adv` / `--interactive` / `--title` / `plain`）
    ///   一行都不用改，`on_input` 的语义也没变。
    ///
    /// ## 为什么不是「`on_input` 的返回值优先」
    ///
    /// 那个方案（输入时的返回值优先、其余帧交给 `on_frame`）会让**同一条时间轴
    /// 画出两种画面**：这一帧画谁的列表，取决于这一帧有没有输入事件。
    /// 对动画来说就是「一动鼠标 / 一按键，动画停一帧」——
    /// 恰恰是这次要消除的现象（错峰淡入必须是连续的）。
    ///
    /// 而且 `on_input` 会被键盘连发（`KeyEvent::repeat`）连续触发，
    /// 一帧内可能来好几个事件，「谁优先」就退化成「这一帧被哪个输入事件劫持」，
    /// 画面会随按键节奏抽搐。
    ///
    /// ## 这样并不会让输入「延迟一帧」
    ///
    /// `on_input` 的返回值仍然立刻写进绘制列表（[`InputFn`] 的语义没动），
    /// 而 `on_frame` 在**同一帧**紧接着用它自己的状态重算一遍 ——
    /// 只要两者共享同一份状态（`--interactive` / `--title` 用的都是
    /// `Rc<RefCell<_>>`），输入造成的状态变更就在**同一帧**可见。
    /// 不是延迟一帧，是「由同一个权威在最新的时刻算这一帧」。
    ///
    /// ## 代价（写在这里免得踩）
    ///
    /// 如果状态**只**存在 `on_input` 闭包内部、`on_frame` 看不到，
    /// 那么注册 `on_frame` 之后那部分状态就不会反映到画面上。
    /// 同时注册两者时，状态必须共享，不能各存一份。
    ///
    /// # 什么时候被调用
    ///
    /// [`Renderer::begin_frame`] 成功之后、绘制 sprite 之前，每帧一次。
    /// 交换链没拿到图像（最小化 / 表面过期）时**不调用、也不推进 `dt`**：
    /// 看不见的帧不该吃掉动画进度。
    pub fn on_frame(mut self, frame: FrameFn) -> Self {
        self.frame = Some(frame);
        self
    }

    /// 是否把逻辑画面等比适配进窗口（默认 `true`）。
    ///
    /// * `true`（默认）：画面按 `min(win_w/logical_w, win_h/logical_h)`
    ///   等比缩放并居中，多出来的部分是黑边。全屏能铺满靠的就是它。
    ///   鼠标换算用同一个变换，**所见即所点**。
    /// * `false`：退回改造前的事实行为 —— 画面 1:1 贴在左上角、不缩放，
    ///   窗口放大后右下角空着。仅在需要逐像素对照旧行为时用。
    ///
    /// 窗口恰好等于逻辑分辨率时两种设置**完全等价**（缩放 1.0、偏移 0）。
    pub fn scale_to_window(mut self, yes: bool) -> Self {
        self.scale_to_window = yes;
        self
    }

    /// 是否接受 **F11** 切换全屏（默认 `true`）。
    ///
    /// 关掉它的场景：自动化截图 / 无人值守跑，不希望一个误按键把窗口
    /// 变成全屏（全屏后截图脚本按标题找窗口仍然能work，但排版会变）。
    pub fn fullscreen_key(mut self, yes: bool) -> Self {
        self.fullscreen_key = yes;
        self
    }

    /// 运行时切换全屏（`--fullscreen` 与 F11 都走这里）。
    ///
    /// # 只用 `Borderless(None)`，不用 `Exclusive`
    ///
    /// `Exclusive` 会**改显示模式**（分辨率/刷新率）。那对这个项目是坏事：
    /// ① 640×480 时代就很常见的显示模式切换在现代驱动的宽屏上会黑屏几秒；
    /// ② 我们的画面本来就是「任意表面尺寸都能等比铺满」，不需要独占模式
    ///    来保证分辨率；③ `Exclusive` 失败时会 fallback，行为因驱动而异。
    ///
    /// `Borderless(None)`（无边框、当前显示器）只是把窗口铺到屏幕上，
    /// surface 尺寸变成屏幕物理像素，然后由 [`crate::ViewTransform`] 等比铺满 ——
    /// 这正是用户说的「真的全屏」，而不是「等倍数放大」。
    ///
    /// # 逻辑分辨率不变
    ///
    /// 这里**不动** `Renderer::set_logical_size`：全屏只改窗口尺寸，
    /// 铺满由着色器里的 `scale/offset` 完成。
    pub fn set_fullscreen(&mut self, on: bool) {
        let Some(window) = self.window.as_ref() else {
            // 窗口还没建（`resumed` 之前）：只记状态，`init` 里会带上
            self.fullscreen = on;
            return;
        };
        if self.fullscreen == on {
            return;
        }
        self.fullscreen = on;
        window.set_fullscreen(if on {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        });
        // 全屏切换后 `Resized` 会跟着来，但**不能只靠它**：某些平台上
        // 切换是异步的，且 `Resized` 若因尺寸未变而不触发，视口就会停在旧值。
        // 这里主动同步一次（`inner_size` 是切换后的即时值）。
        let size = window.inner_size();
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.resize(size.width, size.height);
        }
        self.refresh_viewport();
        // 全屏切换在部分平台会重置光标可见性，切换后按当前状态重同步一次。
        self.sync_system_cursor();
    }

    /// 当前是否全屏。
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// Esc 是否直接退出（默认 `true`，与改造前一致）。
    ///
    /// # 为什么默认仍然是「退出」
    ///
    /// `cli.rs` 的帮助文本与各模式的中文提示都写着「（Esc 退出）」，
    /// 默认值一改，用户按 Esc 会「什么都不发生」，那是行为漂移。
    /// 所以默认走老路；要用 Esc 表示「取消/返回」的新模式
    /// （`--interactive`，将来的 ADV）显式调用 `exit_on_escape(false)`，
    /// 那时 Esc 只发 [`InputEvent::Cancel`]，退出走窗口关闭按钮。
    ///
    /// # 为什么不做「长按 Esc 退出」
    ///
    /// 那需要额外的时间基准与按下/抬起配对，还会让普通 Esc 带上延迟
    /// （要等超时才知道是短按）。为省一个按钮引入一套状态机与手感问题不值得，
    /// 关窗按钮本来就是明确的退出路径。
    pub fn exit_on_escape(mut self, yes: bool) -> Self {
        self.exit_on_escape = yes;
        self
    }

    /// 是否隐藏系统鼠标指针（默认 `false` = 保持显示）。
    ///
    /// # 谁需要它
    ///
    /// 自己画指针的模式（`--adv` 的原版自绘指针，见 `docs/55`）。
    /// 两个指针同时出现在屏幕上是不对的 —— 原版 `Iks2DGrp.dll` 的
    /// `SetCursorPos` 里就是 `while (ShowCursor(FALSE) > 0)`，
    /// 目的正是让系统光标不出现（`docs/55` §6.1）。
    ///
    /// # 为什么做成 `App` 的开关而不是让各模式自己调 `winit`
    ///
    /// ① 只有窗口层持有 `Arc<Window>`，模式层拿不到；
    /// ② 「什么时候恢复」是全局问题（退出模式时要还回去），
    /// 由建窗/拆窗的同一处管理才不会有模式忘记恢复而让用户
    /// **鼠标彻底消失**（那比看到两个指针糟得多）。
    ///
    /// 实现上由 `sync_system_cursor` 统一同步：建窗、光标进出、得失焦、
    /// 全屏切换都会按「自绘模式 + 在窗内 + 有焦点」重算系统光标可见性。
    pub fn hide_system_cursor(mut self, yes: bool) -> Self {
        self.hide_system_cursor = yes;
        self
    }

    /// 请求**干净退出**（关掉事件循环，`run()` 正常返回 `Ok`）。
    ///
    /// # 为什么需要它
    ///
    /// 关窗按钮（`CloseRequested`）和 Esc 都能退出，但两者都是**输入**。
    /// 游戏里还有一类「程序自己决定的退出」：
    ///
    /// * 标题画面点「退出游戏」，或 `\Exit` 指令走完
    /// * 一局结束后回标题、标题再退 —— 这是**两段**独立的生命周期
    ///
    /// 没有这个 API 时，`--adv` / 标题模式里能画的按钮**只能打印不能跳转**，
    /// 因为帧回调/输入回调都拿不到 `ActiveEventLoop`。
    ///
    /// # 用法
    ///
    /// 在 [`App::on_input`] / [`App::on_frame`] 回调里调用**闭包捕获的**
    /// [`App::exit_handle`]，而不是 `App` 本身（回调执行时 `App` 已被可变借用）：
    ///
    /// ```no_run
    /// # use rt_gfx::window::App;
    /// let mut app = App::new("demo", (640, 480));
    /// let exiter = app.exit_handle();
    /// app = app.on_input(Box::new(move |ev, _r| {
    ///     if matches!(ev, rt_gfx::input::InputEvent::Quit) {
    ///         exiter.request_exit();
    ///     }
    ///     Vec::new()
    /// }));
    /// ```
    ///
    /// 请求不会立刻生效：`about_to_wait` 里统一消费，保证当前这轮
    /// 帧回调**完整跑完**（否则可能停在画了一半的帧上）。
    pub fn request_exit(&mut self) {
        self.exit_flag.store(true, Ordering::Relaxed);
    }

    /// 取一个可以从回调里调用的退出句柄（见 [`App::request_exit`]）。
    pub fn exit_handle(&self) -> ExitHandle {
        ExitHandle {
            flag: self.exit_flag.clone(),
        }
    }

    /// 设「是否逐帧跑」。`false` = 事件循环进等待态，有输入才醒。
    ///
    /// # 为什么要有这个开关（实测数据）
    ///
    /// 改造前 `about_to_wait` 每轮都 `request_redraw()`，配合
    /// `ControlFlow::Poll` 就是**永不停歇地空转**。实测（20 秒窗口，
    /// `TotalProcessorTime` 差值）：
    ///
    /// | 场景 | 空闲 CPU |
    /// |---|---:|
    /// | `--adv` 静止等回车 | **18–24%** |
    /// | 只画一张静态图 | 相近 |
    ///
    /// 用户的原话是「游戏挺卡的」。**这正是原因**：CPU 空转 → 降频/抢核 → 掉帧。
    ///
    /// 关掉逐帧之后，静止画面（等玩家按回车、没有淡变、没有 `.rat` 动画）
    /// 不再重绘，CPU 立刻掉到个位数。
    ///
    /// # 谁该关它
    ///
    /// 有动画的模式要**自己判断**：这一帧画完还有没有东西在动？
    ///
    /// ```text
    /// 还要跑 ⟺ 等待倒计时未完 ‖ 打字机没打完 ‖ 淡变没结束 ‖ .rat 动画有活槽
    /// ```
    ///
    /// 判断写在各模式的 `tick()` 里（那是它唯一知道的地方），每帧末尾设一次。
    ///
    /// ⚠ **默认是 `true`**（保持改造前行为）——关掉逐帧会让所有依赖
    /// `on_frame` 的动画停住，默认 `false` 会静默弄坏现有模式。
    ///
    /// # ⚠ 在 `on_frame` / `on_input` 里请用 [`App::animate_handle`]
    ///
    /// 这个方法要 `&mut self`，回调执行时 `App` 已被可变借用，拿不到。
    /// 回调里请用 [`App::animate_handle`] 取得的句柄（与 [`ExitHandle`] 同理）。
    pub fn set_animate(&mut self, yes: bool) {
        self.animate_flag.store(yes, Ordering::Relaxed);
    }

    /// 当前是否逐帧跑。调试与测试用。
    pub fn animate(&self) -> bool {
        self.animate_flag.load(Ordering::Relaxed)
    }

    /// 取一个可以从回调里调用的逐帧开关句柄。
    ///
    /// # 用法
    ///
    /// ```no_run
    /// # use rt_gfx::window::App;
    /// let mut app = App::new("demo", (640, 480));
    /// let anim = app.animate_handle();
    /// app = app.on_frame(Box::new(move |dt, _r| {
    ///     let busy = dt > 0.0;      // 换成真正的「还有东西在动」判据
    ///     anim.set(busy);           // 这一帧画完之后，下一轮跑不跑
    ///     Vec::new()
    /// }));
    /// ```
    ///
    /// # 🔴 漏设会导致永久卡死
    ///
    /// 一旦设成 `false`，`on_frame` 就不再被调用 —— **包括负责把它设回
    /// `true` 的那个回调自己**。所以任何靠 `dt` 推进的状态（倒计时、淡变、
    /// 打字机）都必须出现在 `busy` 判据里，否则该状态永远推不完，
    /// 于是 `busy` 永远是 `false`，自锁。
    ///
    /// 例：`\Wait` 倒计时靠 `dt` 累减 —— 漏了 `wait_left > 0.0` 这一项，
    /// 等待一开始就把自己锁死，脚本永久停住。
    pub fn animate_handle(&self) -> AnimateHandle {
        AnimateHandle {
            flag: self.animate_flag.clone(),
        }
    }

    /// 空闲时的唤醒间隔（默认 16 ms）。
    ///
    /// 事件循环进等待态时用它做 `WaitUntil`：既不会空转，也不会
    /// 「一直等下去导致时间跳变」。16 ms ≈ 一帧，保证从静止切回动画时
    /// 第一帧的 `dt` 不会离谱地大。
    pub fn idle_interval(mut self, d: Duration) -> Self {
        self.idle_interval = d;
        self
    }

    /// 当前视口。调试与测试用。
    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// 按渲染器**当前生效**的变换重算视口。
    ///
    /// # 为什么不再自己算一遍
    ///
    /// 画面（着色器里的 `scale/offset`）和鼠标（[`Viewport`]）必须是同一组数。
    /// 这里直接读 `renderer.view()`，结构上就不可能漂移 ——
    /// 旧实现在这里另写一份 `Viewport::fit`，`Renderer` 那边又自己算 NDC，
    /// 两份数学一旦不同步就是「点歪」而不会报错。
    fn refresh_viewport(&mut self) {
        if let Some(renderer) = self.renderer.as_ref() {
            self.viewport = Viewport::from_view(&renderer.view());
        }
    }

    /// 把语义事件交给上层，并用返回的列表替换绘制列表。
    ///
    /// # 按键重复（长按连翻）
    ///
    /// 除了一次性的键盘事件，本函数**还会**在 PageUp/PageDown 处于按住状态时，
    /// 按原版的 800ms + 20ms 节奏补发多条 [`InputEvent::BacklogPrev`] /
    /// [`InputEvent::BacklogNext`]。补发走同一条 `input` 回调，
    /// 所以上层（`modes/adv/menu.rs` 等）已有的 backlog 翻页处理**不需要改**。
    ///
    /// 细节见 [`Self::route_key_repeat`] 与 [`crate::repeat`]。
    fn dispatch(&mut self, event: InputEvent) {
        self.flush_pending_pointer_move();
        let (Some(input), Some(renderer)) = (self.input.as_mut(), self.renderer.as_mut()) else {
            return;
        };
        self.sprites = input(event, renderer);
        // 🔴 有输入就要重绘一次。
        //
        // 改造前靠 `ControlFlow::Poll` 每轮重绘兜底；现在静止时会进等待态，
        // 输入回调改了 `sprites` 却没人画 —— 表现是「按了键没反应」，
        // 直到下一次窗口事件把它蹭出来。这个 bug 极难归因（时快时慢）。
        //
        // 放在 `dispatch` 里而不是调用点（键盘/鼠标/滚轮各一处）：
        // 只要走了输入分发就必须重绘，不可能漏。
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }

    /// 把合并后的最新一次 `PointerMove` 交给上层（确保在后续点击/重绘前生效）。
    fn flush_pending_pointer_move(&mut self) {
        let Some((x, y)) = self.pointer_coalescer.take() else {
            return;
        };
        let (Some(input), Some(renderer)) = (self.input.as_mut(), self.renderer.as_mut()) else {
            return;
        };
        self.sprites = input(InputEvent::PointerMove { x, y }, renderer);
    }

    /// 键盘事件的完整处理：`input.rs` 的语义转化 **+** 按键重复补发。
    ///
    /// # 为什么必须在这里动手，而不是改 `input.rs`
    ///
    /// `input::key_to_input` 对 PageUp/PageDown 的 **KEYUP 返回 `None`**，
    /// 这是**有意为之**（`docs/74` §8.2b 方案 1）：原版 KEYUP 是「撤定时器」，
    /// 不是「再翻一页」，两边都发会让一次按键翻两页。
    /// 但「撤回」这个动作正是重复调度器需要的信号 —— 于是它被吞掉，
    /// `KeyRepeat` 就永远收不到抬起，连发停不下来。
    ///
    /// 所以：**`key_to_input` 一个字节都不动**（它的签名与语义已冻结，
    /// `apps/desktop/tests/behavior_evidence.rs` 锁着），
    /// 而是在调用它**之前**单独把 PageUp/PageDown 的按下/抬起喂给调度器。
    ///
    /// # 时间源
    ///
    /// 用调用方传进来的 `now`（事件循环里就是 `Instant::now()` 那一刻，与
    /// `clock.tick` 同一个采样点），不在内部另取一次 —— 一次事件只该有一个
    /// 「现在」。
    ///
    /// # ⚠️ 隐式耦合：单看本函数无法看出「按一下会翻一条」
    ///
    /// **本函数丢弃 `KeyRepeatRouter::on_press` 的返回值**，因为
    /// `input::key_to_input` 在 `Pressed` 时**已经**为 PageUp/PageDown 产出了
    /// [`InputEvent::BacklogPrev`] / [`InputEvent::BacklogNext`]。
    /// 两边都转发 ⇒ 一次按键翻两页（`docs/74` §8.2b 警告的那个 bug）。
    ///
    /// **⇒ 若将来修改 `key_to_input`，让 PageUp/PageDown 在 `Pressed` 返回
    /// `None`（例如「反正调度器会发」），必须同时改这里，否则「点按」会
    /// 完全失效**（调度器的首次返回值被丢、`key_to_input` 又不给，
    /// 于是按一下什么都不翻）。反过来，若把这里的 `let _ =` 改成真的转发，
    /// **点按会翻两条**。
    ///
    /// 两处的契约是：
    ///
    /// | 场景 | 谁负责产出那一条 |
    /// |---|---|
    /// | PageUp/PageDown **按下**（首次） | `key_to_input`（本函数丢弃调度器的） |
    /// | PageUp/PageDown **按住连发** | 本函数每帧经 [`Self::route_key_repeat`] 补发 |
    /// | PageUp/PageDown **抬起** | 都不产出（原版只撤定时器，`0x423B40`） |
    ///
    /// 这条耦合由一个测试守着（`pressed_contract_is_not_double_fired`），
    /// 但那只验证 router 一侧，**改 `key_to_input` 时仍需人来对齐这里**。
    fn on_key_at(&mut self, event_loop: &ActiveEventLoop, key: KeyEvent, now: Instant) {
        // ① 先喂重复调度器（它只认 PageUp/PageDown，别的键返回 None）。
        //
        // # 按下时**不**立即转发它返回的事件
        //
        // 调度器在「首次按下」时返回 `[BacklogPrev]`，而下面 ② 的
        // `key_to_input` 在 Pressed 时**也会**返回 `BacklogPrev`。
        // 两边都转发就会一次按键翻两页 —— 正是 `docs/74` §8.2b 警告的那个 bug。
        //
        // 所以这里把它**丢弃**，只借用它的副作用（开始计时）。
        // 「按一下翻一条」完全由原有路径负责，本函数对普通按键是**零行为变化**。
        //
        // ⚠️ 这个 `let _ =` 是有前提的：**`key_to_input` 在 Pressed 时必须
        // 继续产出 BacklogPrev/BacklogNext**。若它改成返回 None，点按会完全失效。
        // 完整契约见本函数的文档注释「隐式耦合」一节。
        //
        // 这也顺带处理了系统键盘 repeat：`on_press` 对已在连发的同一个键返回空、
        // 且不重置计时；而 `key_to_input` 对 Pressed 会照常返回 BacklogPrev，
        // 于是「按住时系统 repeat 也会多翻几条」—— 这点与原版一致吗？
        // **不一致**：原版 `0x423D10` 对 `[0xF064]` 已有的键走「先删再挂」
        // （`0x423D96`→`0x423DB5`），同样会多翻。所以保留是更接近原版的做法，
        // 而且真实连发由 800ms/20ms 主导，系统 repeat 只是叠加。
        let _ = match repeat_key_for(key.physical_key) {
            Some(rk) => {
                if key.state == winit::event::ElementState::Pressed {
                    self.key_repeat.on_press(rk, now)
                } else {
                    self.key_repeat.on_release(rk)
                }
            }
            None => Vec::new(),
        };

        // ② 再走原有的语义转换与分发（**完全未改动**）
        self.on_key(event_loop, key);
    }

    /// 系统光标此刻该不该可见：只有「自绘指针模式 + 光标在窗内 + 窗口有焦点」
    /// 三者齐备才藏。失焦或移出窗口必须还回去，否则用户切到别的程序时
    /// 鼠标会消失；得焦/移回时再藏，避免与自绘指针同屏两个。
    fn system_cursor_visible(hide: bool, inside: bool, focused: bool) -> bool {
        !(hide && inside && focused)
    }

    /// 把 [`Self::system_cursor_visible`] 的结论同步到真窗口。
    /// 所有会改变三要素的事件（建窗、进出、得失焦、全屏切换）都走这里，
    /// 不许各处自己调 `set_cursor_visible`——散调必然漏一条路径。
    fn sync_system_cursor(&self) {
        if let Some(window) = self.window.as_ref() {
            window.set_cursor_visible(Self::system_cursor_visible(
                self.hide_system_cursor,
                self.cursor_inside,
                self.focused,
            ));
        }
    }

    /// 失焦时断链 —— 见 `WindowEvent::Focused(false)` 的说明。
    fn on_focus_lost(&mut self) {
        self.key_repeat.on_focus_lost();
        // 失焦时左键的 WM_LBUTTONUP 可能永远收不到（与 KEYUP 同理）：丢掉未完成的按下记录，
        // 免得回来后第一次松开用旧按下点合成一条假 Click。
        self.mouse_buttons.on_focus_lost();
    }

    /// 每帧补发按键重复事件。返回**本帧补发了几条**（测试与调试用）。
    ///
    /// # 为什么在 `RedrawRequested` 里调
    ///
    /// 原版 `0x425F10` 是定时器回调，我们这里用「每帧问一次」等价表达：
    /// 帧率再低也不会漏条数，因为 `tick` 返回的是「这段时间内应发的总数」，
    /// 不是「该不该发」（掉帧补发，见 `repeat::KeyRepeat::tick`）。
    ///
    /// # 抽成独立函数的原因
    ///
    /// `RedrawRequested` 里拿不到 `&mut self`（`renderer` 已借出），
    /// 而这条逻辑又**必须能单测**（端到端「按住 850ms 至少翻 2 次」）。
    /// 所以调用点只负责传 `now`，逻辑全在这里。
    fn route_key_repeat(&mut self, now: Instant) -> u32 {
        let events = self.key_repeat.on_tick(now);
        for event in &events {
            self.dispatch(*event);
        }
        events.len() as u32
    }


    /// 决定这一帧画什么：注册了 [`App::on_frame`] 就用它刚返回的列表
    /// （**整体替换**），否则沿用现有列表（来自 `on_ready` / `on_input`）。
    ///
    /// # 为什么抽成一个函数
    ///
    /// 这条「画面归 `on_frame`」的规则是本模块最需要钉住的一条语义，
    /// 但它埋在 `RedrawRequested` 里、旁边就是 `Renderer`。
    /// 抽成不碰 GPU、不碰事件循环的纯函数之后，单测可以直接验证它
    /// （端到端「每帧真的被调用一次」需要真实窗口 + 设备，只能靠跑起界面看，
    /// `cargo test` 里造不出来）。
    fn resolve_sprites(sprites: &mut Vec<SpriteDraw>, frame_out: Option<Vec<SpriteDraw>>) {
        if let Some(fresh) = frame_out {
            // 返回空 `Vec` 的含义是**清屏**，不是「不变」——
            // 与 `on_input` 的约定一致（见 [`InputFn`]）。
            *sprites = fresh;
        }
    }

    /// 跑起来，直到用户关窗（`exit_on_escape` 时还包括 Esc）。
    ///
    /// 返回 `Err` 表示窗口/渲染器建不起来（无 GPU、无桌面会话等）。
    pub fn run(mut self) -> Result<(), RenderError> {
        let event_loop =
            EventLoop::new().map_err(|e| RenderError::Surface(format!("事件循环创建失败: {e}")))?;
        // # 为什么不再无条件 `Poll`
        //
        // 改造前这里是 `ControlFlow::Poll` —— 事件循环**永不阻塞**。
        // 配合 `about_to_wait` 里每轮都 `request_redraw()`，效果是：
        // 即使画面完全静止（等玩家按回车、没有动画），也在满速重绘。
        //
        // 实测（20 秒 `TotalProcessorTime` 差值，`--adv` 静止）：
        //
        // | 版本 | 空闲 CPU |
        // |---|---:|
        // | `Poll` + 每轮重绘 | **18–24%** |
        // | 静止时进等待态 | **7–8%** |
        //
        // 用户报的「游戏挺卡的」主要就是这个：CPU 空转 → 抢核/降频 → 掉帧。
        //
        // 现在改成 `Wait`：有事件才醒。真正需要逐帧时
        // （[`App::animate`] 为 `true`），`about_to_wait` 会用
        // `WaitUntil(now + idle_interval)` 把它变回近似 `Poll` 的节奏。
        event_loop.set_control_flow(ControlFlow::Wait);

        event_loop
            .run_app(&mut self)
            .map_err(|e| RenderError::Surface(format!("事件循环运行失败: {e}")))?;

        if let Some(err) = self.error.take() {
            return Err(err);
        }
        Ok(())
    }

    /// 建窗口 + 渲染器 + 上传贴图。
    fn init(&mut self, event_loop: &ActiveEventLoop) -> Result<(), RenderError> {
        // # 为什么用 `PhysicalSize` 而不是 `LogicalSize`
        //
        // `LogicalSize(640, 480)` 会被 winit 按系统 DPI 缩放换算成物理像素：
        // 125% 缩放的机器上就是 **800×600**，于是 640×480 的游戏画面被放大
        // 1.25 倍 —— 而「逻辑坐标 = 物理像素」是这里所有换算的前提。
        //
        // 用 `PhysicalSize` 则窗口**就是** 640×480 个物理像素，与逻辑分辨率
        // 一一对应，缩放系数精确是 1（画面与改造前逐参数相同）。
        // 窗口被拉大/全屏时才由着色器等比放大 —— 那时 DPI 完全不影响结果。
        let attrs = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(winit::dpi::PhysicalSize::new(
                self.inner_size.0,
                self.inner_size.1,
            ))
            .with_resizable(true);

        // 起始全屏（`--fullscreen`）：在**建窗属性**里给，而不是建完再 `set_fullscreen`。
        // 后者会让窗口先以 640×480 闪一下再变大，且部分驱动上会触发两次 Resized。
        let attrs = if self.fullscreen {
            attrs.with_fullscreen(Some(Fullscreen::Borderless(None)))
        } else {
            attrs
        };

        let window = Arc::new(
            event_loop
                .create_window(attrs)
                .map_err(|e| RenderError::Surface(format!("创建窗口失败: {e}")))?,
        );

        // 系统鼠标指针：自绘指针的模式必须关掉它，否则屏幕上有两个指针。
        //
        // 位置在 `create_window` 之后、`setup` 之前 —— `setup` 会立刻算第一帧的
        // 绘制列表，那时指针位置已经定好，系统光标必须已经不在。
        //
        // 注：这里**不**碰 `CursorMoved` / `CursorLeft`，事件照常发 ——
        // 隐藏的是系统光标的**绘制**，不是指针设备。
        window.set_cursor_visible(Self::system_cursor_visible(
            self.hide_system_cursor,
            self.cursor_inside,
            self.focused,
        ));

        let mut renderer = Renderer::new(window.clone())?;
        // 等比适配开关同步给渲染器（它才是算 scale/offset 的地方）
        renderer.fit_to_surface(self.scale_to_window);
        // 逻辑分辨率取运行时值（高清 mod 可能换过），不是写死的常量
        let (lw, lh) = crate::logical_size();
        renderer.set_logical_size(lw, lh);

        // 渲染器就绪 → 立刻上传贴图并拿到绘制列表
        if let Some(mut setup) = self.setup.take() {
            self.sprites = setup(&mut renderer);
        }

        self.window = Some(window);
        self.renderer = Some(renderer);
        self.refresh_viewport();
        self.trace_view("init");
        Ok(())
    }

    /// `GA_GFX_TRACE=1` 时打印当前「逻辑 → 表面」变换，一次 resize 一行。
    ///
    /// # 为什么值得留在产品代码里
    ///
    /// 「全屏到底铺对了没有」这件事无法在 `cargo test` 里验证到像素：单测能钉死
    /// 算术，但「这组数真的进了着色器、表面真的这么大」只有真窗口知道。
    /// 而本机实测 **DXGI flip 交换链的截图抓不到**（`CopyFromScreen` /
    /// `PrintWindow` / `BitBlt` 四种方式拿到的都是无关的合成伪影），
    /// 于是「读一行数字」成了唯一可靠的现场验证手段。
    ///
    /// 默认关闭（要显式设环境变量），开销是一次
    /// [`debug_trace::gfx_trace`](crate::debug_trace::gfx_trace) 调用，
    /// 不开时不会产生任何输出。发布构建（关掉 `debug-tools`）里 `gfx_trace()`
    /// 恒 `false`，整段被 DCE 掉。
    fn trace_view(&self, tag: &str) {
        if !crate::debug_trace::gfx_trace() {
            return;
        }
        let Some(r) = self.renderer.as_ref() else {
            return;
        };
        let v = r.view();
        eprintln!(
            "[gfx] {tag} 窗口={}x{} 逻辑={}x{} scale={} offset=({}, {}) 画面={}x{} 全屏={}",
            v.surface_w as u32,
            v.surface_h as u32,
            v.logical_w as u32,
            v.logical_h as u32,
            v.scale,
            v.offset_x,
            v.offset_y,
            v.image_rect().w,
            v.image_rect().h,
            self.fullscreen
        );
    }

    /// 处理键盘：翻成语义事件，按 `exit_on_escape` 决定 Esc 的去向。
    ///
    /// F11 在这里被**就地**处理成全屏切换，不产生 [`InputEvent`]：
    /// 它是窗口层的关心点（`rt-gfx` 的事），不该让每个模式自己实现一遍，
    /// 也不该污染游戏语义层（原版根本没有全屏键，见 `docs/31`）。
    fn on_key(&mut self, event_loop: &ActiveEventLoop, key: KeyEvent) {
        if self.fullscreen_key
            && key.state == winit::event::ElementState::Pressed
            && matches!(key.physical_key, PhysicalKey::Code(KeyCode::F11))
        {
            // 长按 F11 会被 winit 重复送 repeated 事件，逐次翻转会来回闪，
            // 所以重复事件直接吃掉。
            if !key.repeat {
                let on = !self.fullscreen;
                self.set_fullscreen(on);
            }
            return;
        }

        let Some(semantic) = input::key_to_input(key.physical_key, key.state, key.repeat) else {
            return;
        };
        // Shift 是修饰键：winit 0.30 的 `KeyEvent` 不带修饰键状态，只能从 `ModifiersChanged`
        // 缓存的 `self.modifiers` 取。Tab+Shift → BackTab（map 焦点「上一个」）；其余原样。
        let semantic = input::apply_modifiers(semantic, self.modifiers.shift_key());

        // Esc：默认沿用旧行为（直接退出）。旧行为下 Esc 不产生 Cancel，
        // 免得上层收到一个「取消」却马上就要被关掉。
        if semantic == InputEvent::Cancel
            && matches!(key.physical_key, PhysicalKey::Code(KeyCode::Escape))
            && self.exit_on_escape
        {
            self.dispatch(InputEvent::Quit);
            event_loop.exit();
            return;
        }

        self.dispatch(semantic);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // winit 0.30：窗口只能在这里建。
        // Android 上会多次 resumed，已经有窗口就不重建。
        if self.window.is_some() {
            return;
        }
        if let Err(e) = self.init(event_loop) {
            eprintln!("初始化失败：{e}");
            self.error = Some(e);
            event_loop.exit();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                // 关窗按钮是**唯一**无条件退出的路径
                self.dispatch(InputEvent::Quit);
                event_loop.exit();
            }

            WindowEvent::KeyboardInput {
                event: key_event, ..
            } => self.on_key_at(event_loop, key_event, Instant::now()),

            WindowEvent::Focused(false) => {
                // 失焦时 KEYUP 可能**永远收不到**（窗口已不是焦点，系统不再投递）。
                // 原版靠「KEYUP 一定会来」断链；我们没这个保证，
                // 所以失焦时显式断链，否则切出去再回来会持续自动翻页。
                self.on_focus_lost();
                // 光标同步：失焦必须把系统光标还回去，并通知场景清掉自绘指针
                // （与 CursorLeft 同口径），否则切出去鼠标消失、画面上还冻着
                // 一枚旧位置的自绘指针。
                self.focused = false;
                self.cursor = None;
                self.pointer_coalescer.clear_pending();
                self.sync_system_cursor();
                self.dispatch(InputEvent::PointerLeave);
            }
            WindowEvent::Focused(true) => {
                // 得焦：光标仍在窗内时重新藏系统光标（失焦时已还回去，
                // 部分平台得焦也不会自动恢复隐藏态）。
                self.focused = true;
                self.sync_system_cursor();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (px, py) = (position.x as f32, position.y as f32);
                self.cursor = Some((px, py));
                // 只有落在游戏画面内才产生 PointerMove：黑边上的移动仍然更新
                // 光标缓存（否则点回画面内会用到很旧的位置），但不发给游戏。
                if let Some((x, y)) = self.viewport.to_game(px, py) {
                    if self.pointer_coalescer.queue((x, y)) {
                        if let Some(window) = self.window.as_ref() {
                            window.request_redraw();
                        }
                    }
                }
            }

            WindowEvent::CursorEntered { .. } => {
                self.cursor_inside = true;
                self.sync_system_cursor();
            }

            WindowEvent::CursorLeft { .. } => {
                // 光标离开窗口：清掉缓存、恢复系统指针可见（避免拖出客户区后光标消失），
                // 并通知场景清除自绘指针位置。
                self.cursor_inside = false;
                self.cursor = None;
                self.pointer_coalescer.clear_pending();
                self.sync_system_cursor();
                self.dispatch(InputEvent::PointerLeave);
            }

            WindowEvent::MouseInput { state, button, .. } => {
                // 原版 `CApp::OnLButtonDown`/`OnLButtonUp` 是两条独立消息（docs/164）：
                // Left Pressed → PointerDown；Left Released → PointerUp +（按下点已记录时）Click。
                // 其余界面忽略 PointerDown/Up、继续用 Click；map 在 AdvScene 闸门里忽略 Click。
                for semantic in self
                    .mouse_buttons
                    .on_mouse_input(button, state, self.cursor, self.viewport)
                {
                    self.dispatch(semantic);
                }
            }

            WindowEvent::MouseWheel { delta, .. } => {
                // `phase` 不参与判断：Started/Moved/Ended 三段增量相加正好是总滚动量，
                // 逐段转发等于总和，不需要去重。
                let delta = input::wheel_to_lines(delta);
                if delta != 0 {
                    self.dispatch(InputEvent::Wheel { delta });
                }
            }

            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
                // 视口依赖交换链尺寸，必须在 resize 之后重算
                self.refresh_viewport();
                self.trace_view("resize");
                // 🔴 必须显式请求重绘。
                //
                // 改造前靠 `ControlFlow::Poll` + 每轮 `request_redraw` 兜底，
                // 所以 resize 后不用管。现在静止时会进等待态，
                // **不在这里请求就永远不重绘** —— 拉大窗口会看到黑边或旧画面。
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }

            // 🔴 遮挡恢复：静止时事件循环在等待，没人请求重绘。
            // 不处理它，窗口被别的窗口盖住再露出来会**保持空白**。
            // 这是从 `ControlFlow::Poll` 改成 `Wait` 后必须补回来的一条。
            WindowEvent::Occluded(false) => {
                if let Some(window) = self.window.as_ref() {
                    window.request_redraw();
                }
            }

            WindowEvent::RedrawRequested => {
                // ① 先交付本帧合并后的最新鼠标坐标，确保 `on_frame` 与按键重复看到最新指针位置。
                self.flush_pending_pointer_move();
                // ② 按键重复补发**必须在借出 `renderer` 之前**：
                //    `route_key_repeat` 内部会 `dispatch`（再借 `self.input`），
                //    与下面 `self.renderer.as_mut()` 冲突。
                //    放在这里也顺带保证「补发的翻页在同一帧生效」，不会滞后一帧。
                self.route_key_repeat(Instant::now());

                let Some(renderer) = self.renderer.as_mut() else {
                    return;
                };
                if !renderer.begin_frame() {
                    // 交换链没准备好（最小化 / 过期），下一帧再来。
                    // **这里不推进 `dt`**：看不见的帧不该吃掉动画进度。
                    return;
                }

                // 逐帧回调：先算出这一帧要画什么，再画。
                //
                // 借用上要按字段拆开（`frame` / `clock` / `sprites` / `renderer`
                // 互不相干），所以这里不调 `&mut self` 的方法。
                let frame_out = match self.frame.as_mut() {
                    Some(frame) => {
                        let dt = self.clock.tick(Instant::now());
                        Some(frame(dt, renderer))
                    }
                    None => None,
                };
                Self::resolve_sprites(&mut self.sprites, frame_out);

                // 位置和尺寸**原样**交给渲染器：它们是逻辑坐标，而
                // 「逻辑 → 表面像素」的等比缩放 + 居中在顶点着色器里做一次。
                //
                // 这里**绝不能**再乘一遍视口缩放 —— 那会把画面放大两次
                // （窗口 1280×960 时变成 4 倍），而且黑边也会偏。
                for sprite in &self.sprites {
                    let (gw, gh) = match sprite.size {
                        Some(sz) => sz,
                        None => match sprite.solid {
                            // 纯色四边形没有「贴图自身尺寸」可问：`size` 必须显式给
                            Some(_) => continue,
                            None => match renderer.texture_size(sprite.texture) {
                                Some((tw, th)) => (tw as f32, th as f32),
                                None => continue,
                            },
                        },
                    };
                    let blend = if sprite.additive {
                        crate::renderer::BlendMode::Additive
                    } else {
                        crate::renderer::BlendMode::Alpha
                    };
                    // 无贴图纯色四边形（`.prm`）：颜色 A 与 `alpha` 相乘后交给渲染器，
                    // 渲染器用一张 1×1 白贴图 × 顶点色画出纯色（不需要新管线）。
                    if let Some([r, g, b, a]) = sprite.solid {
                        renderer.draw_solid(
                            crate::renderer::Rect::new(sprite.x, sprite.y, gw, gh),
                            [r, g, b, combine_alpha(a, sprite.alpha)],
                            blend,
                        );
                        continue;
                    }
                    // 用 `draw_uv_alpha` 而不是 `draw`，这样 `SpriteDraw::clipped`
                    // 设置的 UV 子区域才会生效（全图时 uv 就是 0..1，等价），
                    // 且 `SpriteDraw::with_alpha` 设的透明度才会落到顶点上
                    // （alpha 255 时换算系数精确是 1.0，与改造前逐位相同）。
                    renderer.draw_uv_alpha_blend(
                        sprite.texture,
                        crate::renderer::Rect::new(sprite.x, sprite.y, gw, gh),
                        sprite.uv,
                        sprite.alpha,
                        blend,
                    );
                }
                renderer.end_frame();
            }

            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // ① 消费退出请求。
        //
        // 放在**最前**：如果这一帧已经画完（`about_to_wait` 在所有事件处理之后），
        // 立刻退出比多跑一轮干净。`swap` 而不是 `load`，避免重复处理。
        if self.exit_flag.swap(false, Ordering::Relaxed) {
            event_loop.exit();
            return;
        }

        let Some(window) = self.window.as_ref() else {
            return;
        };

        // ② 决定这一轮的节奏。
        //
        // 这是 `ControlFlow::Wait` 之上的手动节流：
        //
        // * `animate == true` → 请求重绘，并用 `WaitUntil(+16ms)` 把「下一轮」
        //   钉在一帧之后。等价于改造前的 `Poll`，但**有明确的间隔**，
        //   不会在事件密集时空转。
        // * `animate == false` → **完全不请求重绘**。画面静止就真的不动，
        //   下一轮由窗口事件（键鼠/尺寸/暴露）唤醒。
        //
        // 为什么静止时还要 `WaitUntil`：不能纯 `Wait`。恢复动画时（比如玩家
        // 按下回车触发了淡变），若事件循环睡得太久，第一帧的 `dt` 会被
        // `MAX_FRAME_DT` 截断，动画一开头就跳一截。16 ms 的唤醒保证
        // `dt` 始终在一帧量级。
        if self.animate_flag.load(Ordering::Relaxed) {
            window.request_redraw();
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + self.idle_interval,
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{SCREEN_HEIGHT, SCREEN_WIDTH};

    /// 老 API `SpriteDraw::new` 必须产出「完全不透明」—— 回归保护。
    ///
    /// 加这个字段之前没有「透明」这个概念，等价于 alpha 永远是满的。
    /// 现有 5 个调用点全靠默认值，默认值错了整个 UI 会一起变透明。
    #[test]
    fn new_sprite_is_opaque() {
        let s = SpriteDraw::new(TextureId(3), 12.0, 34.0);
        assert_eq!(s.alpha, u8::MAX);
        assert_eq!(s.alpha, 255);
        assert_eq!(s.uv, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(s.size, None);
        assert_eq!((s.x, s.y), (12.0, 34.0));
    }

    /// `clipped` 也一样默认不透明（`BS_WIN` 等裁剪窗口不该变淡）。
    #[test]
    fn clipped_sprite_is_opaque() {
        let s = SpriteDraw::clipped(
            TextureId(1),
            61.0,
            7.0,
            (133, 15),
            (390, 0, 133, 15),
            (640, 360),
        );
        assert_eq!(s.alpha, 255);
        assert_eq!(s.size, Some((133.0, 15.0)));
        // UV 仍然按 src/texture_size 算，没被 alpha 影响
        assert!((s.uv[0] - 390.0 / 640.0).abs() < 1e-6);
        assert!((s.uv[3] - 15.0 / 360.0).abs() < 1e-6);
    }

    /// `with_alpha` 只改 alpha，其余字段原样保留（链式、可重复设）。
    #[test]
    fn with_alpha_preserves_other_fields() {
        let base = SpriteDraw::new(TextureId(9), 100.0, 200.0);
        let faded = base.with_alpha(0);
        assert_eq!(faded.alpha, 0);
        assert_eq!(faded.texture, base.texture);
        assert_eq!((faded.x, faded.y), (base.x, base.y));
        assert_eq!(faded.size, base.size);
        assert_eq!(faded.uv, base.uv);

        // 再链一次覆盖前值
        assert_eq!(faded.with_alpha(128).alpha, 128);
    }

    /// `with_alpha(255)` 与不调用 `with_alpha` 完全等价 —— 老画面零漂移的保证。
    #[test]
    fn with_alpha_255_is_identity() {
        let plain = SpriteDraw::new(TextureId(2), 1.0, 2.0);
        let explicit = SpriteDraw::new(TextureId(2), 1.0, 2.0).with_alpha(u8::MAX);
        // Debug 比较覆盖所有字段，比逐字段断言更不容易漏
        assert_eq!(format!("{plain:?}"), format!("{explicit:?}"));
    }

    /// `.rat` 的 `diffuse` A=0 语义是「当前不可见」（docs/28 §5.4）。
    /// 这条把那个语义钉在 API 上：A=0 就该是 alpha 0，不是「不画」。
    #[test]
    fn rat_invisible_diffuse_maps_to_zero_alpha() {
        // diffuse = 0x00FFFFFF → A = 0x00
        let a = 0x00FF_FFFFu32 >> 24;
        assert_eq!(a, 0);
        let s = SpriteDraw::new(TextureId(5), 0.0, 0.0).with_alpha(a as u8);
        assert_eq!(s.alpha, 0);

        // diffuse = 0xFFFFFFFF → A = 0xFF
        let a = 0xFFFF_FFFFu32 >> 24;
        assert_eq!(a, 255);
        assert_eq!(
            SpriteDraw::new(TextureId(5), 0.0, 0.0)
                .with_alpha(a as u8)
                .alpha,
            255
        );
    }

    // -----------------------------------------------------------------------
    // 逐帧回调（`on_frame`）
    //
    // 端到端「每帧真的被调用一次」需要真实窗口 + GPU 设备，`cargo test` 里
    // 造不出 `Renderer`（它的 `new` 要 `Arc<Window>`），所以这里测的是它
    // **两块可分离的契约**：
    //   1. `dt` 怎么算（`FrameClock`：首帧初值、墙钟差值、stall 截断）；
    //   2. 这一帧画谁的列表（`resolve_sprites`：`on_frame` 独占、无回调零漂移）。
    // 真的每帧都调 —— 由 `RedrawRequested` 里唯一的调用点保证，跑起界面肉眼验。
    // -----------------------------------------------------------------------

    /// 第一帧的 `dt` 必须是一个**非零的定值**（`.rat` 的一个游戏帧）。
    #[test]
    fn first_frame_dt_is_one_game_frame() {
        let mut clock = FrameClock::new();
        assert!(clock.is_fresh(), "还没 tick 过就该是 fresh");

        let dt = clock.tick(Instant::now());
        assert_eq!(dt, FIRST_FRAME_DT, "第一帧给固定初值");
        assert!((dt - 1.0 / 60.0).abs() < 1e-6, "初值应当是一个 60fps 的帧");
        assert!(dt > 0.0, "初值不能是 0，否则靠累加 dt 的时间轴原地不动");
        assert!(!clock.is_fresh(), "tick 过就不再是 fresh");
    }

    /// 第一帧的 `dt` 不能受「建窗口 + 请求 GPU + 编译着色器」耗时的影响。
    ///
    /// 这条是初值设计的关键：如果第一帧用真实墙钟差值，慢机器上开窗后
    /// 动画会从几百毫秒之后开始 —— 标题菜单一出现就已经淡入了一半。
    #[test]
    fn first_frame_dt_ignores_setup_time() {
        let t0 = Instant::now();
        // 模拟极端情况：从建 App 到第一帧过了 2 秒
        let mut slow = FrameClock::new();
        assert_eq!(slow.tick(t0 + Duration::from_secs(2)), FIRST_FRAME_DT);

        // 与「立刻就到第一帧」完全相同 —— 与墙钟无关
        let mut fast = FrameClock::new();
        assert_eq!(fast.tick(t0), FIRST_FRAME_DT);
    }

    /// 第二帧起 `dt` 就是墙钟差值（16.667ms ≈ 0.016667 秒）。
    #[test]
    fn frame_dt_follows_wall_clock() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();
        let _first = clock.tick(t0);

        let dt = clock.tick(t0 + Duration::from_micros(16_667));
        assert!(
            (dt - 0.016_667).abs() < 1e-4,
            "16.667ms 应当算成约 0.0167 秒，得到 {dt}"
        );

        let dt = clock.tick(t0 + Duration::from_millis(33));
        assert!(
            (dt - 0.016_333).abs() < 1e-4,
            "第二段差值是 16.333ms，得到 {dt}"
        );
    }

    /// 拖窗口 / 最小化 / 断点之后的巨大间隔必须被截断到 [`MAX_FRAME_DT`]。
    ///
    /// 不截断的话，恢复窗口时的第一帧会把整段动画「快进」掉：
    /// 标题菜单会直接从淡入开始跳到淡出后的黑屏。
    #[test]
    fn frame_dt_is_clamped_after_stall() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();
        let _first = clock.tick(t0);

        assert_eq!(clock.tick(t0 + Duration::from_secs(5)), MAX_FRAME_DT);
        assert_eq!(MAX_FRAME_DT, 0.1, "上限就是 0.1 秒");

        // 刚好越过上限也截断。注意基准已被上一步推到 t0+5s。
        let after_stall = t0 + Duration::from_secs(5);
        assert_eq!(
            clock.tick(after_stall + Duration::from_millis(101)),
            MAX_FRAME_DT
        );

        // 略低于上限则保留原值（99ms 不该被截成 100ms）
        let near = clock.tick(after_stall + Duration::from_millis(200));
        assert!((near - 0.099).abs() < 1e-4, "99ms 不该被截断，得到 {near}");
        assert!(near < MAX_FRAME_DT);
    }

    /// 两帧之间没有时间流逝时 `dt` 是 0.0（合法值，调用方不该拿它做除数）。
    #[test]
    fn frame_dt_can_be_zero_when_instant_repeats() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();
        let _first = clock.tick(t0);
        assert_eq!(clock.tick(t0), 0.0);
    }

    /// `Instant` 真机上单调，所以「时间倒流」只可能来自时钟源异常；
    /// 真出现时截断成 0 而不是 panic，且计时器要能继续走。
    #[test]
    fn frame_dt_saturates_instead_of_panicking() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();
        let _first = clock.tick(t0);

        let _ = clock.tick(t0 + Duration::from_millis(10));
        // 倒流：`last` 比 `now` 还晚
        assert_eq!(clock.tick(t0), 0.0, "倒流截断成 0，不 panic");

        // 之后恢复正常：基准已被更新成 t0，所以 20ms 就是 20ms
        let dt = clock.tick(t0 + Duration::from_millis(20));
        assert!(
            (dt - 0.020).abs() < 1e-4,
            "倒流之后计时器要能继续走，得到 {dt}"
        );
    }

    /// 连续 60 帧（模拟 60fps 的一秒）累计的 `dt` 应当约等于 1 秒。
    ///
    /// 这条是「首帧初值 + 每帧差值」合起来的可行性验证：
    /// 时间轴按 `dt` 累加时，一秒就是一秒，不会因为首帧而整体偏移。
    /// 调用顺序与 `RedrawRequested` 里一致：每帧一次 `tick`。
    #[test]
    fn sixty_frames_advance_about_one_second() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();
        let mut total = 0.0f32;
        for i in 0..60u64 {
            total += clock.tick(t0 + Duration::from_micros(i * 16_667));
        }
        assert!(
            (total - 1.0).abs() < 0.01,
            "60 帧应当累加约 1 秒，得到 {total}"
        );
    }

    /// 注册了 `on_frame` → 它的返回值**整体替换**绘制列表。
    #[test]
    fn frame_list_replaces_previous() {
        let mut sprites = vec![
            SpriteDraw::new(TextureId(1), 0.0, 0.0),
            SpriteDraw::new(TextureId(2), 10.0, 20.0),
        ];
        let fresh = vec![SpriteDraw::new(TextureId(3), 5.0, 6.0).with_alpha(7)];

        App::resolve_sprites(&mut sprites, Some(fresh));

        assert_eq!(sprites.len(), 1);
        assert_eq!(sprites[0].texture, TextureId(3));
        assert_eq!(sprites[0].alpha, 7, "alpha 也要原样搬过来（淡入靠它）");
    }

    /// 没注册 `on_frame`（`None`）→ 沿用现有列表。
    ///
    /// 这是「不注册时零漂移」的机制保证：现有 5 个模式只注册 `on_ready` /
    /// `on_input`，它们每一帧都走这条分支，列表一个字节都不会被改。
    #[test]
    fn no_frame_callback_keeps_previous_list() {
        let original = vec![SpriteDraw::new(TextureId(9), 1.0, 2.0)];
        let mut sprites = original.clone();

        App::resolve_sprites(&mut sprites, None);

        assert_eq!(format!("{sprites:?}"), format!("{original:?}"));
    }

    /// 回调返回空列表 = **清屏**，不是「保持不变」。
    ///
    /// 与 [`InputFn`] 的约定保持一致；动画里「这一帧什么都不该画」是常见状态
    /// （标题菜单淡出末尾就是全黑），所以这条语义必须固定下来。
    #[test]
    fn empty_frame_list_clears_the_screen() {
        let mut sprites = vec![SpriteDraw::new(TextureId(1), 0.0, 0.0)];
        App::resolve_sprites(&mut sprites, Some(Vec::new()));
        assert!(sprites.is_empty());
    }

    /// 新建的 `App` 不带任何回调 —— 逐帧回调是纯可选项。
    #[test]
    fn app_starts_without_any_callback() {
        let app = App::new("test", (SCREEN_WIDTH, SCREEN_HEIGHT));
        assert!(app.setup.is_none());
        assert!(app.input.is_none());
        assert!(app.frame.is_none(), "默认不注册逐帧回调");
        assert!(app.clock.is_fresh(), "没有回调就不该推进 dt");
        assert!(app.sprites.is_empty());
    }

    /// `on_frame` 只填自己的槽位，**不动** `on_ready` / `on_input`。
    ///
    /// 三种回调是独立注册的：`--title` 之后要同时用上三者
    /// （`on_ready` 上传贴图、`on_input` 改选中项、`on_frame` 推进时间轴）。
    #[test]
    fn on_frame_registers_without_touching_other_callbacks() {
        let app = App::new("test", (SCREEN_WIDTH, SCREEN_HEIGHT))
            .on_ready(Box::new(|_| Vec::new()))
            .on_input(Box::new(|_, _| Vec::new()))
            .on_frame(Box::new(|dt: f32, _| {
                // 顺带验证签名：回调能拿到 dt，且 `dt` 的类型是 f32
                assert!(dt >= 0.0);
                Vec::new()
            }));

        assert!(app.setup.is_some(), "on_ready 不该被 on_frame 顶掉");
        assert!(app.input.is_some(), "on_input 不该被 on_frame 顶掉");
        assert!(app.frame.is_some(), "on_frame 自己注册上了");
        assert!(app.clock.is_fresh(), "注册回调不等于已经过了一帧");

        // 只注册 on_frame 也成立（不强制要求 on_ready / on_input）
        let only_frame = App::new("t", (1, 1)).on_frame(Box::new(|_, _| Vec::new()));
        assert!(only_frame.frame.is_some());
        assert!(only_frame.setup.is_none());
        assert!(only_frame.input.is_none());
    }

    // -----------------------------------------------------------------------
    // 全屏：进程级初值 + 初始状态
    //
    // 真窗口无法在单测里建（winit 只允许在 `resumed` 里创建），所以这里钉的是
    // **窗口创建之前**就能确定的部分：进程级开关的语义、以及 `App` 的初始状态。
    // 「全屏后表面多大、画面怎么摆」由 renderer 的 GPU 测试与真机 trace 覆盖。
    // -----------------------------------------------------------------------

    /// 这几条测试都改进程级静态量，必须串行（`cargo test` 默认多线程）。
    static FULLSCREEN_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// `set_start_fullscreen` 是**粘性**的：设了就一直是 `true`，直到显式取消。
    ///
    /// 为什么不能做成「读一次就清掉」的一次性标志：各模式的 `App::new` 调用点
    /// 分散在 `modes/` 里，一个进程里可能被调用多次。一次性的标志会让
    /// 「第二次开窗就变回窗口模式」，而且只在多窗口路径下暴露。
    #[test]
    fn start_fullscreen_flag_is_sticky() {
        let _guard = FULLSCREEN_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let original = start_fullscreen();
        set_start_fullscreen(true);
        assert!(start_fullscreen(), "设了就该读到 true");
        assert!(start_fullscreen(), "再读一次仍然是 true（不是一次性）");
        set_start_fullscreen(false);
        assert!(!start_fullscreen(), "显式关掉才会变回 false");

        set_start_fullscreen(original);
    }

    /// 系统光标可见性真值表：仅「自绘模式 + 在窗内 + 有焦点」时隐藏。
    /// 失焦/移出任一成立都必须还回去（切程序鼠标不能消失），
    /// 非自绘模式永不隐藏（指针表缺失降级时靠系统光标）。
    #[test]
    fn system_cursor_visible_truth_table() {
        assert!(!App::system_cursor_visible(true, true, true));
        assert!(App::system_cursor_visible(true, true, false), "失焦还回去");
        assert!(App::system_cursor_visible(true, false, true), "移出还回去");
        assert!(App::system_cursor_visible(true, false, false));
        assert!(App::system_cursor_visible(false, true, true), "非自绘永不藏");
        assert!(App::system_cursor_visible(false, false, false));
    }

    /// 同坐标重入：Leave 后从相同坐标移回必须再次派发移动，
    /// 否则系统光标已藏、自绘指针被去重挡住，两个都没有。
    #[test]
    fn pointer_coalescer_reentry_at_same_position_dispatches_again() {
        let mut c = PointerCoalescer::default();
        assert!(c.queue((10.0, 20.0)));
        assert_eq!(c.take(), Some((10.0, 20.0)));
        assert!(!c.queue((10.0, 20.0)), "未离开时同坐标去重");
        c.clear_pending(); // CursorLeft / 失焦
        assert!(c.queue((10.0, 20.0)), "重入同坐标必须再派发");
        assert_eq!(c.take(), Some((10.0, 20.0)));
    }

    /// 新建的 `App` 默认是**窗口模式**，且 F11 开关默认开启。
    #[test]
    fn app_defaults_to_windowed_with_f11_enabled() {
        let _guard = FULLSCREEN_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let original = start_fullscreen();
        set_start_fullscreen(false);

        let app = App::new("test", (SCREEN_WIDTH, SCREEN_HEIGHT));
        assert!(!app.fullscreen, "默认不是全屏");
        assert!(app.fullscreen_key, "F11 默认可用");
        assert!(!app.is_fullscreen());
        // 窗口未建时的视口：像素精确 = 逻辑分辨率本身
        assert_eq!(app.viewport.w, SCREEN_WIDTH as f32);
        assert_eq!(app.viewport.h, SCREEN_HEIGHT as f32);
        assert_eq!(app.viewport.x, 0.0);
        assert_eq!(app.viewport.y, 0.0);
        assert_eq!(app.viewport.scale, 1.0);

        set_start_fullscreen(original);
    }

    /// `App::new` 会跟随进程级 `set_start_fullscreen(true)`。
    #[test]
    fn app_follows_process_wide_fullscreen_flag() {
        let _guard = FULLSCREEN_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        let original = start_fullscreen();
        set_start_fullscreen(true);

        let app = App::new("test", (SCREEN_WIDTH, SCREEN_HEIGHT));
        assert!(app.fullscreen, "`--fullscreen` 必须让 App 以全屏状态起步");
        assert!(app.is_fullscreen());

        set_start_fullscreen(original);
    }

    /// `fullscreen_key(false)` 能关掉 F11。
    #[test]
    fn fullscreen_key_can_be_disabled() {
        let app = App::new("test", (SCREEN_WIDTH, SCREEN_HEIGHT)).fullscreen_key(false);
        assert!(!app.fullscreen_key);
    }

    /// 两个 `dt` 常量要自洽：首帧是正的、是一个游戏帧、且**没被上限削掉**；
    /// 上限确实是 0.1 秒。
    ///
    /// 全部拿 `tick` 的返回值来断言（不直接比常量），这样测的是实际行为：
    /// 常量名改了、`clamp` 写反了都会红。
    #[test]
    fn frame_dt_constants_are_sane() {
        let t0 = Instant::now();
        let mut clock = FrameClock::new();

        let first = clock.tick(t0);
        assert!(first > 0.0, "首帧 dt 必须是正的");
        assert!(first < MAX_FRAME_DT, "首帧本身不该被上限截断");
        assert!(
            (first - 1.0 / 60.0).abs() < 1e-6,
            "首帧应当是一个 60fps 的帧"
        );

        let stalled = clock.tick(t0 + Duration::from_secs(30));
        assert!(
            (stalled - 0.1).abs() < 1e-6,
            "上限应当是 0.1 秒，得到 {stalled}"
        );
    }

    /// `AnimateHandle` 必须与 `App` 看到同一个值。
    ///
    /// # 为什么这条必须有
    ///
    /// 句柄是 `Arc<AtomicBool>` 的克隆。如果哪天有人「优化」成
    /// `App` 存 `bool`、句柄存另一份，两边就会各说各话：
    /// `about_to_wait` 读 `App` 的（永远 `true`）⇒ 优化白做、CPU 又回去，
    /// 且**不报错**。这类退化只能靠测试钉住。
    #[test]
    fn animate_handle_shares_state_with_app() {
        let app = App::new("t", (64, 64));
        assert!(app.animate(), "默认必须逐帧，否则现有动画全停");

        let h = app.animate_handle();
        assert!(h.get());

        // 句柄改 → App 必须看得见
        h.set(false);
        assert!(!app.animate(), "句柄设 false 后 App 必须也是 false");

        h.set(true);
        assert!(app.animate(), "句柄设 true 后 App 必须也是 true");
    }

    /// 句柄克隆出去之后仍然指向同一份状态。
    ///
    /// 真实用法就是 `let h = app.animate_handle();` 然后 `move` 进闭包 ——
    /// 所以克隆语义必须正确。
    #[test]
    fn animate_handle_clone_shares_state() {
        let app = App::new("t", (64, 64));
        let a = app.animate_handle();
        let b = a.clone();

        a.set(false);
        assert!(!b.get(), "克隆必须共享同一份 Arc");
        assert!(!app.animate());

        b.set(true);
        assert!(a.get());
        assert!(app.animate());
    }

    /// `ExitHandle` 同理：请求位必须被 `App` 看到，且可重复请求。
    #[test]
    fn exit_handle_shares_state_with_app() {
        let app = App::new("t", (64, 64));
        let h = app.exit_handle();
        assert!(!h.is_requested(), "初始不该是「已请求退出」");

        h.request_exit();
        assert!(h.is_requested());
        assert!(
            app.exit_flag.load(Ordering::Relaxed),
            "句柄请求退出后，App 的退出位必须已置"
        );

        // 幂等：重复请求不出错、也不改变后果
        h.request_exit();
        h.request_exit();
        assert!(h.is_requested());
    }

    /// 空闲间隔默认 16 ms（约一帧）。
    ///
    /// 这个值的意义：`animate == false` 时事件循环用 `WaitUntil(+idle_interval)`
    /// 唤醒，恢复动画时首帧的 `dt` 才不会被 `MAX_FRAME_DT` 截断。
    /// 改成 0 会让静止时又变回空转；改太大动画一开头就会跳一截。
    #[test]
    fn idle_interval_defaults_to_one_frame() {
        let app = App::new("t", (64, 64));
        assert_eq!(app.idle_interval, Duration::from_millis(16));
    }

    // -----------------------------------------------------------------------
    // 按键重复：端到端（`KeyRepeatRouter`）
    //
    // `App` 本身在单测里造不出来（`Renderer` 要真 GPU + `Arc<Window>`），
    // 所以这里测的是 `App` **实际委托**的那个对象：
    // `on_key_at` → `router.on_press/on_release`，
    // `RedrawRequested` → `route_key_repeat` → `router.on_tick`。
    // 下面每条都按**真实事件循环的调用顺序**驱动它。
    // -----------------------------------------------------------------------

    use crate::repeat::RepeatKey;

    /// 按 **16ms 帧**从 `from_ms` 推进到 `to_ms`（含端点），把每帧产出收集起来。
    ///
    /// 每帧分两步，顺序与 `window_event` 完全一致：
    /// ① `KeyboardInput`（如果有）→ ② `RedrawRequested` → `route_key_repeat`。
    ///
    /// # ⚠️ 16ms 不整除 20ms，会产生「多一次/少一次」的噪声
    ///
    /// 重复间隔是 20ms，而 60fps 帧长是 16.67ms。用 16 的整数步进时，
    /// 某一帧可能同时跨过 800 和 820 两个边界 → `tick` 一次补 2 条。
    /// 这不是 bug（掉帧补发是**要求**的行为，见 `repeat::stall_catches_up_*`），
    /// 但它让「精确次数」依赖步进的相位。
    ///
    /// 所以需要**精确次数**的测试改用 [`run_steady_frames`]（帧长 20ms，
    /// 与重复间隔对齐，模拟理想的帧率），这里只用于「至少 N 次」这类断言。
    fn run_frames(
        router: &mut KeyRepeatRouter,
        base: Instant,
        from_ms: u64,
        to_ms: u64,
        out: &mut Vec<InputEvent>,
    ) {
        run_with_step(router, base, from_ms, to_ms, 16, out);
    }

    /// 用指定帧长推进（见 [`run_frames`] 关于步进的说明）。
    fn run_with_step(
        router: &mut KeyRepeatRouter,
        base: Instant,
        from_ms: u64,
        to_ms: u64,
        step_ms: u64,
        out: &mut Vec<InputEvent>,
    ) {
        let mut t = from_ms;
        while t <= to_ms {
            out.extend(router.on_tick(base + Duration::from_millis(t)));
            t += step_ms;
        }
    }

    /// 用 **20ms 帧长**推进（与重复间隔对齐）—— 次数才能精确断言。
    ///
    /// 另外在末尾**补问一次 `to_ms`**，保证端点边界（800/820/...）被覆盖到，
    /// 不依赖步进是否整除。
    fn run_steady_frames(
        router: &mut KeyRepeatRouter,
        base: Instant,
        from_ms: u64,
        to_ms: u64,
        out: &mut Vec<InputEvent>,
    ) {
        run_with_step(router, base, from_ms, to_ms, 20, out);
        out.extend(router.on_tick(base + Duration::from_millis(to_ms)));
    }

    /// ★ **端到端**：按下 PageUp → 推进 850ms（分多帧）→ 松开，
    /// 断言 `BacklogPrev` 被发出 **≥ 2 次**（1 次按下 + 至少 1 次重复）。
    ///
    /// 这条是 P2 的验收标准：「长按能连翻」，而不仅仅是「有个模块」。
    #[test]
    fn e2e_holding_pageup_emits_multiple_backlog_prev() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted: Vec<InputEvent> = Vec::new();

        // ① 按下页（KEYDOWN）—— 原版这一下自己翻一条
        emitted.extend(router.on_press(RepeatKey::PageUp, base));

        // ② 推进到 850ms，每 16ms 一帧（真实 60fps 的节奏）
        run_frames(&mut router, base, 16, 850, &mut emitted);

        // ③ 松开（KEYUP）—— 原版只撤定时器，不翻页
        emitted.extend(router.on_release(RepeatKey::PageUp));

        let prevs = emitted
            .iter()
            .filter(|e| **e == InputEvent::BacklogPrev)
            .count();

        assert!(
            prevs >= 2,
            "按住 850ms 至少该发出 2 次 BacklogPrev（1 次按下 + ≥1 次重复），实际 {prevs} 次：{emitted:?}"
        );
        // 上限：按下 1 + 800/820/840 三个边界最多 3 次重复 = 4。
        // （16ms 步进的相位可能让某帧同时跨过 820 和 840）
        assert!(
            prevs <= 4,
            "不该超过 4 次（按下 1 + 最多 3 个边界），实际 {prevs}：{emitted:?}"
        );
    }

    /// 同一条流程，改用与重复间隔对齐的 20ms 帧长 —— 次数可以**精确**断言。
    ///
    /// 850ms 内跨过的边界是 800 / 820 / 840 三个 ⇒ 1（按下）+ 3 = 4 次。
    #[test]
    fn e2e_holding_pageup_exact_count_with_aligned_frames() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageUp, base));
        run_steady_frames(&mut router, base, 20, 850, &mut emitted);
        emitted.extend(router.on_release(RepeatKey::PageUp));

        assert_eq!(
            emitted,
            vec![
                InputEvent::BacklogPrev, // 按下（原版 KEYDOWN 自己翻一条）
                InputEvent::BacklogPrev, // 800ms 第 1 次重复
                InputEvent::BacklogPrev, // 820ms 第 2 次
                InputEvent::BacklogPrev, // 840ms 第 3 次
            ],
            "850ms 应当正好 4 次（按下 1 + 800/820/840 三个边界），实际 {emitted:?}"
        );
    }

    /// 松开之后**不再**有任何事件 —— 松开本身不翻页，后续帧也不补发。
    #[test]
    fn e2e_release_stops_emission() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageUp, base));
        run_frames(&mut router, base, 16, 800, &mut emitted);
        let before = emitted.len();

        // 松开
        let on_release = router.on_release(RepeatKey::PageUp);
        assert!(on_release.is_empty(), "KEYUP 不该翻页（原版只撤定时器）");

        // 再推进 2 秒
        run_frames(&mut router, base, 816, 2800, &mut emitted);
        assert_eq!(emitted.len(), before, "松开后不该再有任何事件");
    }

    /// 长按 PageDown 产出的是 `BacklogNext`，不是 `BacklogPrev`。
    #[test]
    fn e2e_holding_pagedown_emits_backlog_next() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageDown, base));
        run_steady_frames(&mut router, base, 20, 900, &mut emitted);
        emitted.extend(router.on_release(RepeatKey::PageDown));

        let nexts = emitted
            .iter()
            .filter(|e| **e == InputEvent::BacklogNext)
            .count();
        let prevs = emitted
            .iter()
            .filter(|e| **e == InputEvent::BacklogPrev)
            .count();

        // 按下 1 + 800/820/840/860/880/900 六个边界 = 7
        assert_eq!(
            nexts, 7,
            "900ms 内应当 7 次 BacklogNext，实际 {nexts}：{emitted:?}"
        );
        assert_eq!(prevs, 0, "PageDown 不该产出 BacklogPrev");
    }

    /// 短暂点按（按住 100ms 就松）**只有按下那 1 次**，不出重复。
    ///
    /// 这条守住「普通按一下还是翻一条」——接线不能把单击变成连翻。
    #[test]
    fn e2e_quick_tap_emits_exactly_once() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageUp, base));
        run_frames(&mut router, base, 16, 100, &mut emitted);
        emitted.extend(router.on_release(RepeatKey::PageUp));
        run_frames(&mut router, base, 116, 3000, &mut emitted);

        assert_eq!(
            emitted,
            vec![InputEvent::BacklogPrev],
            "快速点按应当正好 1 次 BacklogPrev，实际 {emitted:?}"
        );
    }

    /// 失焦断链：切走之后即使没有再收到 KEYUP 也不会一直翻。
    ///
    /// 原版依赖「KEYUP 一定会来」，我们的窗口失焦时 KEYUP 可能收不到，
    /// 所以 `Focused(false)` 必须显式断链。
    #[test]
    fn e2e_focus_lost_breaks_the_chain() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageUp, base));
        run_frames(&mut router, base, 16, 800, &mut emitted);
        assert!(!emitted.is_empty(), "800ms 时应有事件");

        router.on_focus_lost();
        let before = emitted.len();

        // 失焦后推进 5 秒，**没有 KEYUP**
        run_frames(&mut router, base, 816, 5000, &mut emitted);
        assert_eq!(
            emitted.len(),
            before,
            "失焦后不该继续翻页（否则切出去再回来会一直翻）"
        );
    }

    /// 系统键盘 repeat 送来的重复 KEYDOWN 不额外翻页、也不重置 800ms 计时。
    #[test]
    fn e2e_system_repeat_does_not_reset_delay() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();
        let mut emitted = Vec::new();

        emitted.extend(router.on_press(RepeatKey::PageUp, base));
        // 系统在 100/200/.../700 送来 repeat KEYDOWN
        for ms in (100..=700).step_by(100) {
            let evs = router.on_press(RepeatKey::PageUp, base + Duration::from_millis(ms));
            assert!(evs.is_empty(), "系统 repeat 不该额外翻页（{ms}ms）");
        }
        // 计时仍从 t0 起算
        assert_eq!(router.repeat().active(), Some(RepeatKey::PageUp));
        let evs = router.on_tick(base + Duration::from_millis(800));
        assert_eq!(evs, vec![InputEvent::BacklogPrev], "800ms 准点触发");
    }

    /// `repeat_key_for` 只认 PageUp/PageDown —— **方向键返回 `None`**。
    ///
    /// 这是 `docs/75` §4 在接线层的落点：方向键永远进不了调度器。
    #[test]
    fn repeat_key_for_maps_only_page_keys() {
        assert_eq!(
            repeat_key_for(PhysicalKey::Code(KeyCode::PageUp)),
            Some(RepeatKey::PageUp)
        );
        assert_eq!(
            repeat_key_for(PhysicalKey::Code(KeyCode::PageDown)),
            Some(RepeatKey::PageDown)
        );

        // 方向键 / 空格 / 回车 / Esc 全部不参与重复
        for code in [
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::Space,
            KeyCode::Enter,
            KeyCode::Escape,
            KeyCode::KeyA,
        ] {
            assert_eq!(
                repeat_key_for(PhysicalKey::Code(code)),
                None,
                "{code:?} 不该参与按键重复（原版只给 0x21/0x22 挂定时器）"
            );
        }
    }

    /// 新建的 `App` 不带任何连发状态。
    #[test]
    fn app_starts_without_key_repeat() {
        let app = App::new("t", (64, 64));
        assert_eq!(app.key_repeat.repeat().active(), None);
    }

    /// 「按一下只翻一条」的契约：`on_press` 会返回一条，但 `on_key_at`
    /// **必须把它丢掉**（由 `key_to_input` 负责那一条）。
    ///
    /// 这条钉住 `on_key_at` 文档里「隐式耦合」一节的**前提**：
    /// 调度器首次按下确实会给出事件，所以 `let _ =` 丢弃它是有意义的；
    /// 若哪天 `on_press` 改成返回空，这个前提就变了，这条会红。
    #[test]
    fn pressed_contract_is_not_double_fired() {
        let base = Instant::now();
        let mut router = KeyRepeatRouter::idle();

        // 调度器首次按下**确实**给出一条（这是它被丢弃的前提）
        let from_router = router.on_press(RepeatKey::PageUp, base);
        assert_eq!(
            from_router,
            vec![InputEvent::BacklogPrev],
            "on_press 首次按下应当给出一条；若这里变空，`on_key_at` 里的 `let _ =` \
             就必须改成真的转发，否则点按会失效"
        );

        // 同一时刻 800ms 还没到 ⇒ tick 不给东西；也就是说「按一下」的
        // 那一条**只能**来自 key_to_input，不可能来自 tick
        assert!(
            router.on_tick(base).is_empty(),
            "按下瞬间 tick 不该产出 —— 否则加上 key_to_input 就成两条"
        );
    }

    // -----------------------------------------------------------------------
    // 接线存在性：`RedrawRequested` 里那行 `route_key_repeat` 不能被删
    //
    // 上面所有 e2e 测试走的都是 `KeyRepeatRouter`，**没有一条经过
    // `App::route_key_repeat` 这个包装**（它要 `&mut self` + `App`，而单测
    // 造不出 `Renderer`）。后果是：如果有人删掉 `RedrawRequested` 里那行
    // `self.route_key_repeat(Instant::now());`，**全部测试仍然全绿**，
    // 而长按连翻会静默失效。
    //
    // 这是 `docs/01` 教训 20「遍历 ≠ 覆盖」的同构变体：
    // **测了 A 不代表测了「A 被 B 调用」**。
    //
    // 所以这里退一步做**源码级断言**。比「抽函数」诚实：抽走只把调用挪到
    // 更好测的地方，挪走之后同样可以再删；而源码断言直接钉住
    // 「调用存在」这个事实本身。
    // -----------------------------------------------------------------------

    /// 取出**生产代码**部分（`#[cfg(test)] mod tests` 之前）。
    ///
    /// # 为什么不能直接 `contains` 整个文件
    ///
    /// `include_str!` 读到的是**整个** `window.rs`，而本测试自己的注释里也写着
    /// `route_key_repeat` / `self.on_focus_lost()` —— 只做 `contains` 会**假绿**。
    /// 所以必须先把测试模块切掉，只在生产代码里找。
    ///
    /// # 为什么按行切而不是按 `"\n#[cfg(test)]\n"` 切
    ///
    /// 本文件的换行是 **CRLF**（Windows，且编辑器会规范化），
    /// 写死 `\n` 的分隔符会**匹配不上**，于是 `split().next()` 返回整个文件，
    /// 断言就退化成「在整个文件（含测试自己）里找」—— 仍然是假绿。
    /// 所以这里逐行判断、两种换行都认。
    fn production_source() -> String {
        const SRC: &str = include_str!("window.rs");
        let mut out = String::new();
        let mut in_tests = false;
        for line in SRC.lines() {
            let t = line.trim_end();
            if t == "#[cfg(test)]" {
                in_tests = true;
            }
            if in_tests {
                break;
            }
            out.push_str(t);
            out.push('\n');
        }
        out
    }

    /// `App` 的帧循环**确实**调用了 `route_key_repeat`。
    ///
    /// # 这个测试拦的是什么
    ///
    /// 把 `RedrawRequested` 里的 `self.route_key_repeat(Instant::now());` 删掉
    /// ⇒ 本测试红。没有它，那次删除是**静默**的（所有 e2e 测试直接测 router，
    /// 根本不经过 `App`）。
    #[test]
    fn app_frame_loop_actually_routes_key_repeat() {
        const SRC: &str = include_str!("window.rs");
        let prod = production_source();

        // ⓪ 切分自检：必须真的切掉了测试模块，否则下面的 contains 全是假绿
        assert!(
            prod.len() < SRC.len(),
            "切分失败：生产代码段应当短于整个文件（{} vs {}）",
            prod.len(),
            SRC.len()
        );
        assert!(
            !prod.contains("mod tests {"),
            "切分失败：生产代码段里不该还有 `mod tests {{`"
        );

        // ① 定义存在
        assert!(
            prod.contains("fn route_key_repeat("),
            "`App::route_key_repeat` 的定义不见了"
        );

        // ② **调用**存在 —— 这是真正的缺口
        let call = "self.route_key_repeat(Instant::now());";
        assert!(
            prod.contains(call),
            "帧循环（RedrawRequested）里没有调用 `{call}` —— \
             长按连翻会静默失效，而所有 e2e 测试仍然全绿（它们直接测 router）"
        );

        // ③ 调用点必须在 `RedrawRequested` 分支里，而不是别的什么地方。
        let call_pos = prod.find(call).expect("② 已经确认存在");
        let branch_pos = prod
            .rfind("WindowEvent::RedrawRequested =>")
            .expect("找不到 RedrawRequested 分支");
        assert!(
            branch_pos < call_pos,
            "`{call}` 不在 `RedrawRequested` 分支里（分支在 {branch_pos}，调用在 {call_pos}）"
        );
        // 且不能跑到下一个分支去（下一个是 `_ => {}`）
        let after_call = &prod[call_pos..];
        assert!(
            !after_call[..after_call.len().min(400)].contains("_ => {}"),
            "调用点跑出了 `RedrawRequested` 分支"
        );
    }

    /// 失焦断链的**调用**也存在（同上的盲点，一并钉住）。
    ///
    /// # 必须检查「在 `Focused(false)` 分支里」
    ///
    /// 第一版只做了 `prod.contains("self.on_focus_lost();")`，
    /// 变异验证时发现**删掉那行调用后测试仍然绿** —— 因为
    /// `App::on_focus_lost` 的方法体里也有 `self.key_repeat.on_focus_lost();`，
    /// 那句恰好`contains`匹配得上。所以这里改成定位**分支内的调用点**，
    /// 并且要求它出现的位置在 `WindowEvent::Focused(false)` 之后、
    /// 下一个 `WindowEvent::` 之前。
    #[test]
    fn app_focus_lost_actually_clears_key_repeat() {
        let prod = production_source();

        // ① 分支存在
        let branch = "WindowEvent::Focused(false) =>";
        let branch_pos = prod
            .find(branch)
            .unwrap_or_else(|| panic!("找不到 `{branch}` 分支 —— 失焦断链的入口没了"));

        // ② 该分支体（到下一个 WindowEvent 分支为止）里必须真的有调用
        let body = &prod[branch_pos..];
        let end = body[1..]
            .find("WindowEvent::")
            .map_or(body.len(), |p| p + 1);
        let body = &body[..end];
        assert!(
            body.contains("self.on_focus_lost();"),
            "`WindowEvent::Focused(false)` 分支里没有调用 `self.on_focus_lost()` —— \
             切走窗口后连发不会停\n分支体：{body}"
        );

        // ③ 断链逻辑本身确实连着 `KeyRepeatRouter`（方法体那一层，单独查）
        assert!(
            prod.contains("self.key_repeat.on_focus_lost()"),
            "`App::on_focus_lost` 没有真正调 `KeyRepeatRouter::on_focus_lost`"
        );
    }

    #[test]
    fn pointer_coalescer_dedups_identical_coords_and_keeps_latest() {
        let mut c = PointerCoalescer::default();
        assert!(c.queue((100.0, 200.0)));
        // 与待派发坐标完全相同时不重复触发重绘
        assert!(!c.queue((100.0, 200.0)));
        // 连续高频移动只保留最后一帧坐标
        assert!(c.queue((110.0, 205.0)));
        assert!(c.queue((120.0, 210.0)));
        assert_eq!(c.take(), Some((120.0, 210.0)));
        assert_eq!(c.take(), None);
        // 与刚派发完的坐标相同也不重复触发
        assert!(!c.queue((120.0, 210.0)));
        // 离开窗口清空尚未派发的移动
        assert!(c.queue((150.0, 220.0)));
        c.clear_pending();
        assert_eq!(c.take(), None);
    }

    // ------------------------------------------------ 无贴图纯色四边形（.prm）

    /// `255` 必须精确等于「不参与运算」—— 这条决定了两处 alpha 能否安全共存。
    ///
    /// 若将来有人把它改成「四舍五入」或「相加钳位」，只给其中一处 alpha 的
    /// 调用点就会整体变亮/变暗，而画面错了不会报错。
    #[test]
    fn combine_alpha_is_identity_for_255() {
        for a in [0u8, 1, 63, 127, 128, 200, 254, 255] {
            assert_eq!(combine_alpha(a, 255), a, "alpha=255 时颜色 A 原样通过");
            assert_eq!(combine_alpha(255, a), a, "颜色 A=255 时 alpha 原样通过");
        }
        // 两端：任一处为 0 就是全透明；两处都满就是全不透明
        assert_eq!(combine_alpha(0, 255), 0);
        assert_eq!(combine_alpha(255, 0), 0);
        assert_eq!(combine_alpha(255, 255), 255);
        // 两处都给一半 → 四分之一（乘性语义，不是「取较小值」）
        assert_eq!(combine_alpha(128, 128), 64);
    }

    /// `SpriteDraw::solid` 必须把「颜色 + 显式尺寸」一次给全，且默认不加法混合。
    #[test]
    fn solid_sprite_carries_color_and_explicit_size() {
        let s = SpriteDraw::solid(0.0, 0.0, (640.0, 480.0), [0, 0, 0, 0x7F]);
        assert_eq!(s.solid, Some([0, 0, 0, 0x7F]), "颜色原样保留（AARRGGBB 的 A 在这里）");
        assert_eq!(s.size, Some((640.0, 480.0)), "没有贴图就必须显式给尺寸");
        assert_eq!((s.x, s.y), (0.0, 0.0));
        assert_eq!(
            s.alpha,
            u8::MAX,
            "默认 alpha 满：颜色里的 A 才是这一帧真正的透明度"
        );
        assert!(!s.additive, "默认非加法（.prm 的 state & 0x2 == 0）");
        // 哨兵句柄不能撞上任何真实贴图槽：u32::MAX 永远越界，free_texture 对它幂等
        assert_eq!(s.texture, TextureId(u32::MAX));

        // 加法混合（.prm 的 state & 0x2）用 builder 挂
        let add = s.with_additive(true);
        assert!(add.additive);
        assert_eq!(add.solid, s.solid, "加法混合不改变颜色本身");
    }

    /// 有贴图的 sprite 必须保持 `solid == None` —— 「纯色」是特例，不是默认。
    #[test]
    fn textured_sprites_have_no_solid_payload() {
        assert_eq!(SpriteDraw::new(TextureId(3), 1.0, 2.0).solid, None);
        assert_eq!(
            SpriteDraw::clipped(TextureId(3), 0.0, 0.0, (10, 10), (0, 0, 10, 10), (10, 10)).solid,
            None
        );
    }

    /// docs/164：`WindowEvent::MouseInput` 分支必须走 `mouse_buttons.on_mouse_input(...)` 并把返回的
    /// 每条语义事件都 dispatch 出去（Left Pressed→PointerDown；Left Released→PointerUp + Click）。
    /// 只测 `input.rs` 的纯函数不够：窗口分支若退回 `button_to_input` 的单条映射，真实窗口的
    /// 「按住中间态 / 拖出取消」仍然坏，而所有纯函数测试全绿。
    #[test]
    fn mouse_input_branch_dispatches_every_event_from_mouse_button_tracker() {
        let prod = production_source();
        let branch = "WindowEvent::MouseInput { state, button, .. } =>";
        let pos = prod
            .find(branch)
            .unwrap_or_else(|| panic!("找不到 `{branch}` 分支 —— 左键按下/松开没接线"));
        let body = &prod[pos..];
        let end = body[1..]
            .find("WindowEvent::")
            .map_or(body.len(), |p| p + 1);
        let body = &body[..end];
        // rustfmt 会把长调用拆成多行：剥掉空白再查，避免对换行/缩进敏感。
        let flat: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("self.mouse_buttons.on_mouse_input(button,state,self.cursor,self.viewport)"),
            "MouseInput 分支没有调用 `MouseButtonTracker::on_mouse_input`：\n{body}"
        );
        assert!(
            flat.contains("forsemanticin") && flat.contains("self.dispatch(semantic)"),
            "MouseInput 分支必须把 tracker 返回的每条事件（PointerUp 与 Click 是两条）都 dispatch：\n{body}"
        );
        assert!(
            prod.contains("mouse_buttons: input::MouseButtonTracker::new()"),
            "`App` 没有初始化 `mouse_buttons` 字段"
        );
        assert!(
            prod.contains("self.mouse_buttons.on_focus_lost();"),
            "`on_focus_lost` 没有清掉未完成的左键按下记录（回来第一次松开会发假 Click）"
        );
    }
}
