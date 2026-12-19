//! 图形与窗口层：wgpu 渲染、正交投影与 sprite 批处理。
//!
//! # 分层
//!
//! ```text
//! fmt-image  ── Surface（RGBA8）──▶  rt-gfx  ── 屏幕 ──▶  winit 窗口
//! ```
//!
//! 本 crate **只做「把一个 Surface 画到窗口」**：
//!
//! * 不读容器、不解贴图（那是 `fmt-hub` / `fmt-image`）；
//! * 不解析 T32 头（`pos_x/pos_y/width/height` 由调用方从
//!   [`fmt_image::Header`] 读出来再传进来）；
//! * 不做 UI 布局（那是 `docs/10` / `docs/11` 的规则）。
//!
//! 唯一的例外是**无贴图纯色四边形**（原版 `.prm` 的 `CPRMObj`）：
//! 它没有纹理，只有顶点与颜色。这类图元走 [`Renderer::draw_solid`] /
//! [`SpriteDraw::solid`] —— 实现方式是「1×1 白贴图 × 顶点色」，
//! 与贴图路线共用同一条管线、同一条 tint 通道，**没有第二条渲染路径**。
//!
//! # 坐标
//!
//! 全部用**逻辑坐标**（游戏坐标），原点左上、Y 向下 —— 与原版 D3D8 的 2D 习惯一致。
//!
//! 逻辑分辨率默认是 640×480（[`SCREEN_WIDTH`] / [`SCREEN_HEIGHT`]），
//! 但它是**运行时可换的值**（[`set_logical_size`]）：将来的高清 / 超分 mod
//! 只要把资源与布局换成 1280×960 再调一次，所有按逻辑坐标画的东西就整体
//! 换到新分辨率，**调用方一行都不用改**。
//!
//! 「逻辑坐标 → 窗口/全屏的实际像素」由 [`renderer::ViewTransform`] 做
//! **等比缩放 + 居中**（多出来的部分是黑边），换算只发生在顶点着色器里一次。
//! 也就是说，窗口或全屏的像素尺寸**与游戏逻辑完全解耦**：
//!
//! ```text
//! 640×480 窗口  → scale 1.00，无黑边（与改造前的画面逐位相同）
//! 1920×1080 全屏 → scale 2.25，画面 1440×1080，左右各 240 黑边
//! 2048×1152 全屏 → scale 2.40，画面 1536×1152，左右各 256 黑边
//! ```
//!
//! # 输入
//!
//! [`InputEvent`] 是与 winit 解耦的语义事件层。上层（`apps/desktop`）通过
//! [`App::on_input`] 接收它，**不需要依赖 winit**。鼠标坐标在进入上层之前
//! 就已经按**同一个** [`renderer::ViewTransform`] 换算成逻辑坐标，
//! 所以「画到哪就能点到哪」；落在黑边上的点不产生事件。
//!
//! # 时间
//!
//! [`App::on_frame`] 是**每帧**都会调用的回调，参数 `dt` 是距上一帧的秒数
//! （首帧固定 1/60 秒、之后截断到 0.1 秒，见 [`window::FIRST_FRAME_DT`] /
//! [`window::MAX_FRAME_DT`]）。它是 `.rat` 淡入淡出这类「只靠 alpha 变化」
//! 的动画唯一能跑起来的途径 —— 输入回调只在有输入时触发，动画会停住。
//!
//! 两种回调同时注册时**画面归 `on_frame`**（每帧只有一个绘制权威），
//! 取舍理由写在 [`App::on_frame`] 上。
//!
//! ## `dt` 只能做动画，**不能做长计时**
//!
//! `MAX_FRAME_DT` 的截断对动画是对的，但会让「用 `dt` 累加到 1.5 秒以上」的
//! 计时**系统性偏慢且随时间累积**（`docs/39-Iks基础层核对.md` §5.5 / §8.6）。
//! 自动翻页（1500 / 2500 / 300 ms）这类长计时必须用绝对时间：
//!
//! ```text
//! 动画（.rat alpha、打字机）  →  on_frame 的 dt 累加     （原版也是）
//! 长计时（自动翻页）          →  Deadline（墙钟绝对时间） （原版是 CMMTimer）
//! ```
//!
//! 所以本 crate 提供 [`Deadline`]：自带 `Instant` 时间源、`poll` 消费即清除，
//! 由调用方自己持有（**不需要**改 `on_frame` 的签名 —— 它返回的是
//! 「这一帧画什么」，计时状态本来就该归上层）。
//!
//! ```no_run
//! use std::time::Duration;
//! use rt_gfx::Deadline;
//!
//! // 每次显示一段正文时挂一个倒计时（原版 0x424DE8 的 SetTimerEvent）
//! let mut auto_page = Deadline::after(Duration::from_millis(1500));
//! // 每帧（on_frame 里）问一次；到期只返回一次 true，不会连推两页
//! if auto_page.poll(std::time::Instant::now()) {
//!     // 推进到下一段正文，然后重新武装
//!     auto_page.arm(Duration::from_millis(1500));
//! }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod clock;
/// 调试跟踪开关的唯一读取点（`GA_GFX_TRACE`）。
///
/// 单独一个文件是为了「发正式版时能整块删掉」，见模块文档。
pub mod debug_trace;
pub mod input;
pub mod math3d;
pub mod renderer;
pub mod renderer3d;
pub mod repeat;
pub mod window;

pub use clock::{AutoPageSpeed, AutoPageTimer, Deadline};
pub use input::{to_game_coords, InputEvent, Viewport};
pub use math3d::Mat4;
pub use repeat::{KeyRepeat, RepeatKey, REPEAT_DELAY_MS, REPEAT_INTERVAL_MS};
pub use renderer::{
    upload_cache_bytes, BlendMode, CapturedFrame, Rect, ReleaseOutcome, RenderError, Renderer,
    TextureId, UploadCache, Vertex, ViewTransform, DEFAULT_UPLOAD_CACHE_MAX_BYTES,
    DEFAULT_UPLOAD_CACHE_MAX_ENTRIES,
};
pub use renderer3d::{
    Camera3d, Light3d, Material3d, MeshDraw, MeshHandle, MeshVertex, MAX_LIGHTS3D,
};
pub use window::{App, FrameFn, InputFn, SetupFn, SpriteDraw};

/// 原版画面的**默认**逻辑分辨率（`docs/11` §6 的矩形都对得上 640×480）。
///
/// # 这是「默认值」，不是「硬编码的屏幕尺寸」
///
/// 它有两个角色，别混：
///
/// 1. **资源与布局的坐标系**：`ui_layout` 的矩形、`bg` 的 640×480、
///    打字机画布都是按这个坐标系写的，所以它必须保持 640×480 ——
///    改了它，那些**已经写死的资源尺寸**就全错了。
/// 2. **运行时逻辑分辨率的初值**：`Renderer` 建好时用它，
///    之后可以被 [`set_logical_size`] 替换（高清 mod）。
///
/// 真正决定「画面在窗口/全屏里怎么铺」的是 [`ViewTransform`]，
/// 与这两个常量无关 —— 窗口是 640×480 还是 4K，逻辑坐标都不变。
pub const SCREEN_WIDTH: u32 = 640;
/// 默认逻辑高度（含义见 [`SCREEN_WIDTH`]）
pub const SCREEN_HEIGHT: u32 = 480;

/// 把**逻辑分辨率**换成 `(w, h)` —— 给将来的高清 / 超分 mod 留的入口。
///
/// # 它到底改了什么
///
/// 只改「逻辑坐标这一套有多大」，进而改「逻辑 → 表面」的缩放系数：
/// 原本铺满 640×480 的画面，在 1280×960 逻辑下依然铺满同一块屏幕，
/// 只是每个逻辑像素占的物理像素少一半（可以画下 4 倍细节）。
///
/// # 必须在开窗前调用
///
/// 本函数改的是**全局默认值**，由 [`App::run`] 建 [`Renderer`] 时读到。
/// 窗口已经开起来之后再调，对**正在跑的那个渲染器无效** ——
/// 那种情形要用 [`Renderer::set_logical_size`]（它立刻生效）。
///
/// # 为什么是 `AtomicU32` 而不是 `static mut`
///
/// 本 crate `#![forbid(unsafe_code)]`，而且 `App` 里没有任何地方能保证
/// 「只有一个线程在读」。原子操作不需要 `unsafe`、也不需要锁，
/// 换一次逻辑分辨率是两次独立的 `store`，代价可以忽略（启动期调用一次）。
/// 先写宽再写高：两者之间存在极短的「宽已换、高没换」的窗口，
/// 但 [`logical_size`] 会读这两个**不同的原子**——所以真正的消费方
/// （`Renderer::new`）在同一线程里紧挨着调用，不存在并发观察者。
///
/// # 返回值
///
/// 尺寸为 0 时**忽略**（保持原值）并返回 `false`：0 会让缩放系数变成无穷大，
/// 一帧之内整个画面消失，而且没有任何显式报错 —— 静默坏掉最难查。
pub fn set_logical_size(w: u32, h: u32) -> bool {
    if w == 0 || h == 0 {
        return false;
    }
    LOGICAL_WIDTH.store(w, std::sync::atomic::Ordering::Relaxed);
    LOGICAL_HEIGHT.store(h, std::sync::atomic::Ordering::Relaxed);
    true
}

/// 当前逻辑分辨率 `(w, h)`。默认 `(640, 480)`，可被 [`set_logical_size`] 替换。
pub fn logical_size() -> (u32, u32) {
    (
        LOGICAL_WIDTH.load(std::sync::atomic::Ordering::Relaxed),
        LOGICAL_HEIGHT.load(std::sync::atomic::Ordering::Relaxed),
    )
}

/// 逻辑分辨率的运行时值。初值是编译期常量 [`SCREEN_WIDTH`] / [`SCREEN_HEIGHT`]。
static LOGICAL_WIDTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(SCREEN_WIDTH);
/// 逻辑分辨率的运行时值（含义见 [`LOGICAL_WIDTH`]）
static LOGICAL_HEIGHT: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(SCREEN_HEIGHT);

#[cfg(test)]
mod logical_size_tests {
    use super::*;

    /// 默认值就是 640×480 —— 「不破坏现有行为」的第一条。
    #[test]
    fn default_logical_size_is_640x480() {
        // 注意：这条测试不能与改全局值的测试并行跑（见下面 `set_logical_size_round_trip`
        // 的说明），所以放在同一个 `mod` 里、并且在断言前先重置一次。
        assert!(set_logical_size(SCREEN_WIDTH, SCREEN_HEIGHT));
        assert_eq!(logical_size(), (640, 480));
        assert_eq!((SCREEN_WIDTH, SCREEN_HEIGHT), (640, 480));
    }

    /// `set_logical_size` 真的换掉了值，且 0 会被拒绝（不静默毁掉画面）。
    ///
    /// # 为什么要恢复现场
    ///
    /// 这两个原子是**进程全局**的（`cargo test` 默认多线程共享同一进程）。
    /// 测试结束时恢复成 640×480，否则同进程里其它依赖默认值的测试会随机红。
    /// 不能指望「先跑的测试恰好不是我」—— 那是最难复现的一类 flaky。
    #[test]
    fn set_logical_size_switches_and_rejects_zero() {
        let saved = logical_size();
        assert!(set_logical_size(1280, 960));
        assert_eq!(logical_size(), (1280, 960), "高清 mod 的逻辑分辨率要真的生效");

        // 0 一律拒绝，且**不改动**已有值
        assert!(!set_logical_size(0, 960), "宽为 0 必须被拒绝");
        assert!(!set_logical_size(1280, 0), "高为 0 必须被拒绝");
        assert_eq!(logical_size(), (1280, 960), "被拒绝的调用不能改动现有值");

        // 恢复现场
        assert!(set_logical_size(saved.0, saved.1));
        assert_eq!(logical_size(), saved);
    }
}
