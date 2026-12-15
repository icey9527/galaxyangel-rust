//! `\Exit(5)` 的全屏 eyecatch（场景类型 6）——**独立场景**语义。
//!
//! # 原版是什么（逐条机器码，2026-12 复核）
//!
//! | 项 | 地址 | 内容 |
//! |---|---|---|
//! | ctor | `0x40DF40` | vtable `0x4D3C34`，`+0x10/+0x14/+0x18/+0x1C = 0`，`+0x18 = -1` |
//! | `[1]` Init | `0x40E0B0` | 读请求 `+0x0C`（章节号，0 兜底成 1，`0x40E2DC`）→ 路由 `EYECATCH` → `OpenGObj(buf, 1)`（`SetEffect(1)`） |
//! | `[3]` Update | `0x40DFF0` | `flags & 1` 且 `req->+0x0C == 1` ⇒ `SetEffect(2)`；`flags & 2` ⇒ `Show`；`dt*1000`，Ctrl 按住 ×10（`0x40E07A` 的 `GetAsyncKeyState(17)` / `test eax, 0x8001` / `lea edi,[edi+edi*4]; shl edi,1`）；`UpdateObjects` |
//! | `[13]` OnKeyDown | `0x412700` | `ret 8` —— **空桩，键盘不推进** |
//! | `[16]` OnLButtonDown | `0x4126F0` | `ret 0xc` —— **空桩**；按钮由 CGMan 按钮管理器命中后发 `0x48AB` |
//! | `[26]` OnMsg | `0x40E420` | `0x48AB`（按钮）：104=Load / 105=Save / 106=Config / 107=dialog go_title / 108=dialog go_next，全部置 `flags |= 4`；`0x4845` + `IsShow==0`：若最后按钮是 108 (`0x6C`) 则 `sub_40B210(1,1,0)` = 回 ADV |
//!
//! ## 结论：原版**不自动播完**，它在等按钮
//!
//! `OpenGObj(buf, 1)` = `SetEffect(1)`：effect 播放头 `0 → fade_in` 钳住并冻结
//! （`CGRatObj::Update` = `sub_62094A10`，`0x62094BA6` 段）。到 `fade_in` 后
//! `PostMessage(0x4845)` → `0x40E420` 的 `0x4845` 分支；`IsShow` 为真（对象还在屏上）
//! ⇒ **不会**调 `sub_40E400`。`Update` 里只有 `req->+0x0C == 1`（第 1 章）会在
//! `flags & 1` 时自动 `SetEffect(2)`（`0x40E007..0x40E01F`）；其余章节停在
//! 静止帧，等鼠标点 104..108 任一按钮。键盘（`[13] = 0x412700`）与原始左键
//! （`[16] = 0x4126F0`）都是空桩。docs/81 §2 也把它定性为「过场/眼捕画面」。
//!
//! # 我方做了什么、**哪些是保守取舍**
//!
//! * **全屏独立场景**：`\Exit(5)` 的请求是 `{type=6, sub=1, stage=1, payload}`；
//!   `sub=1` 在 `0x405C70` 里走「清空并重建节点链表」（旧场景被清理/销毁），
//!   不是 `\Chapter` 的 `sub=2` 压栈。所以这里**不垫 ADV 底图**：`AdvScene::tick`
//!   只推进过场，`AdvScene::sprites` 只返回过场所画的四边形 + 指针。
//! * **自动播完（保守选择，非机器码结论）**：原版停在 `fade_in` 等按钮 104..108；
//!   本移植的 ADV 层还没有过场按钮 → 场景跳转的接线（按钮 104..108 的输出是
//!   Load/Save/Config/Dialog，见 `modes::eyecatch::EyecatchOutcome`），若不自动
//!   推进就是**永久冻住脚本**（`docs/01` 事故 7 的同一形状）。所以这里入场后
//!   自动 `SetEffect(2)`（= `start_fade_out`）并走到 `.rat` 的 `end_tick()`。
//!   这是为避免死锁的取舍，不是「原版自动播完」。
//! * **时长全部来自 `.rat`**：入场 = `fade_in` tick，淡出 = `(end_tick - fade_in)` tick，
//!   整段 = `end_tick` tick，乘 `1000 / fps`（`fmt_rat::Rat::millis_per_frame`）。
//!   `end_tick` = `fade_out`（为 0 时 `frame - 1`）—— `fmt-rat` 的文档明确说
//!   「标题/过场这类『播到底』的场景」用它。**没有任何毫秒常量**。
//! * **Ctrl 加速 ×10**：照 `0x40E082` 的 `GetAsyncKeyState(17) & 0x8001` 分支。
//! * **输入**：过场在屏时 `AdvScene::handle` 把所有输入吞掉（只继续记账 Ctrl，
//!   让 ×10 生效）；原版键盘/裸左键是空桩，所以吞掉键盘不违背机器码。
//!   **未做**：鼠标点中 104..108 写出 `{12,3,1,0}` / `{13,2,1,0}` / `{14,2,1,0}` /
//!   `{4,3,1,4}` / `{4,3,1,5}` 后的场景切换（`modes::eyecatch::EyecatchOutcome`
//!   已有这些四元组，ADR 层还没有把它们接进 `AdvSession::take_scene_request`）。
//! * **章节号**：`AdvDriver::var("w098")`。数据侧全库 54 处 `\Exit(5)` 里 44 处在
//!   同一脚本的 `\Exit(5)` 之前显式写 `w098 = 1..10`；另 10 处不写，依赖同一 VM
//!   里上一份脚本留下的值。0 按原版 Init `0x40E2DC` 的 `req->+0x0C == 0 → 1`
//!   兜底（见 [`chapter_for_request`]）。**没有**用字面量章号，也没有另造通道。
//! * **资源名**：一律经路由 `modes::minimal::resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), Some(chapter))`
//!   （`ga_base.tbl [TEX32] EYECATCH` → `EyeCatch.tbl [EYECATCH] EYECATCH` 的模板）。
//!   生产代码里没有任何 `.rat` 文件名。

use rt_gfx::{Renderer, SpriteDraw, TextureId};

use super::rat_layer::{self, RatScene};
use crate::assets_source::Assets;

/// 过场的生命周期相位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// `SetEffect(1)`：`0 → fade_in`，到线冻结（原版此刻 `flags |= 1`、可接受按钮）。
    PlayingIn,
    /// `SetEffect(2)`：`fade_in → fade_out`（我方自动转段；原版仅第 1 章自动、其余等按钮）。
    PlayingOut,
    /// 走到 `end_tick()` 被 `Show(0)` 隐藏（原版此时第二个 `0x4845` → `req+8=5` 出栈）。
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
}

impl EyecatchScene {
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

    /// 是否已经播完（可以回 ADV）。
    pub(crate) fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// 当前相位（测试用）。
    #[cfg(test)]
    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    /// 记下 Ctrl 是否按住（原版每帧 `GetAsyncKeyState(17)` 的等价物）。
    pub(crate) fn set_skip_held(&mut self, held: bool) {
        self.ctrl_held = held;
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

    /// 整段自动播放的时长：`end_tick` tick × 每帧毫秒。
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
        let dt = if self.ctrl_held {
            delta_ms.saturating_mul(10)
        } else {
            delta_ms
        };
        match self.phase {
            Phase::PlayingIn => match self.scene.as_mut() {
                Some(scene) => {
                    scene.advance(dt);
                    // `0x4845` + `IsShow` 为真 ⇒ `flags |= 1`；下一步原版只在第 1 章
                    // 自动 `SetEffect(2)`，我方对所有章节自动转段（保守取舍，见模块文档）。
                    if scene.is_frozen() {
                        scene.start_fade_out();
                        self.phase = Phase::PlayingOut;
                    }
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
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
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
mod tests {
    use super::*;

    /// 造一个形状可控的假 `.rat`。`synthetic_rat(names, frame, fade_in, fade_out)` 的
    /// 每帧毫秒按默认 fps 算，需要时再改 `fps`。
    fn eye_with(fps: u16, frame: u32, fade_in: u16, fade_out: u16) -> EyecatchScene {
        let mut rat = crate::modes::minimal::synthetic_rat(&["peye01.tbm"], frame, fade_in, fade_out);
        rat.fps = fps;
        EyecatchScene::for_test(3, "pescr03.rat", rat)
    }

    /// 一直 tick（16 ms/帧）直到播完；返回帧数。
    fn run_until_done(eye: &mut EyecatchScene) -> u32 {
        let mut frames = 0;
        while !eye.is_finished() {
            eye.tick(16);
            frames += 1;
            assert!(frames < 100_000, "过场必须能自己结束（不许永久冻住 ADV）");
        }
        frames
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

    /// ② 从相位机看：先入场（冻结在 fade_in）→ 自动淡出 → 到 end_tick 隐藏 ⇒ Finished。
    #[test]
    fn auto_playback_runs_fade_in_then_fade_out_and_finishes() {
        let mut eye = eye_with(60, 170, 20, 44);
        assert_eq!(eye.phase(), Phase::PlayingIn);
        assert!(!eye.is_finished());
        let mut saw_out = false;
        let mut frames = 0;
        while !eye.is_finished() {
            eye.tick(16);
            frames += 1;
            assert!(frames < 10_000, "自动播放必须能结束");
            match eye.phase() {
                Phase::PlayingIn => assert!(!saw_out, "不能从淡出段回到入场段"),
                Phase::PlayingOut => saw_out = true,
                Phase::Finished => {}
            }
        }
        assert!(saw_out, "必须先经过 SetEffect(2) 淡出段再结束");
        // 20 tick 入场 + 24 tick 淡出，每 tick 16ms，约 44~46 帧（首帧强制 1ms + 隐藏判定多 1 帧）。
        assert!(
            (40..=48).contains(&frames),
            "整段应约等于 end_tick = 44 个 16ms 帧，实际 {frames} 帧"
        );
    }

    /// ③ 按住 Ctrl 时 dt ×10（`0x40E082` / `0x40E089..0x40E08C`），帧数显著变少。
    #[test]
    fn ctrl_speeds_up_playback() {
        let mut plain = eye_with(60, 170, 20, 44);
        let plain_frames = run_until_done(&mut plain);

        let mut fast = eye_with(60, 170, 20, 44);
        fast.set_skip_held(true);
        let fast_frames = run_until_done(&mut fast);

        assert!(
            fast_frames * 2 < plain_frames,
            "Ctrl 应把过场加速约 10 倍：plain={plain_frames} fast={fast_frames}"
        );
    }

    /// ④ 畸形数据（fps == 0）不许把 ADV 永久冻住。
    #[test]
    fn malformed_fps_zero_finishes_instead_of_hanging() {
        let mut eye = eye_with(0, 170, 20, 44);
        eye.tick(16);
        assert!(eye.is_finished(), "fps==0 的 .rat 必须直接结束，而不是永不前进");
    }

    /// ⑤ 章节号 0 → 1 兜底（`0x40E2DC`），非 0 原样。
    #[test]
    fn chapter_zero_falls_back_to_one_like_the_original_init() {
        assert_eq!(chapter_for_request(0), 1, "0 → 1（0x40E2DC）");
        assert_eq!(chapter_for_request(1), 1);
        assert_eq!(chapter_for_request(7), 7, "非 0 原样");
    }

    /// ⑥ 真数据：路由填出的第 3 章条目可读可解析，且时长等于文件头字段。
    #[test]
    fn real_route_and_pescr03_timeline_come_from_the_file() {
        let Ok(assets) = Assets::open_default() else {
            return; // 没有真容器（CI）：整条跳过，与其它 real_* 同约定
        };
        let entry = resolve_entry(3).expect("`[TEX32] EYECATCH` 模板必须能填出第 3 章");
        assert!(
            entry.ends_with("03.rat"),
            "模板填出来的条目应以 03.rat 结尾，实际 {entry}"
        );
        let raw = assets
            .read_path(&entry)
            .unwrap_or_else(|e| panic!("{entry} 必须能读出来：{e}"));
        let rat = fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{entry} 必须能解析：{e}"));
        let eye = EyecatchScene::new(3, entry.clone(), rat.clone());
        let per_frame = 1000 / u32::from(rat.fps);
        assert_eq!(eye.total_ms(), rat.end_tick() * per_frame);
        assert!(
            eye.total_ms() > 1000,
            "{entry} 的整段时长不该短于 1 s（实际 {} ms）",
            eye.total_ms()
        );
        // 真 pescr01 头：fps 60 / frame 170 / fade_in 102 / fade_out 145。
        let entry1 = resolve_entry(1).expect("第 1 章路由");
        let raw1 = assets.read_path(&entry1).expect("pescr01 可读");
        let rat1 = fmt_rat::Rat::parse(&raw1).expect("pescr01 可解析");
        let eye1 = EyecatchScene::new(1, entry1.clone(), rat1.clone());
        assert_eq!(rat1.fps, 60, "{entry1} fps");
        assert_eq!(rat1.frame, 170, "{entry1} frame");
        assert_eq!(rat1.fade_in, 102, "{entry1} fade_in");
        assert_eq!(rat1.fade_out, 145, "{entry1} fade_out");
        assert_eq!(eye1.total_ms(), 145 * 16, "第 1 章整段 = fade_out × (1000/fps)");
        // 贴图句柄为空也能拼 sprites（空表时不可见，但不 panic）。
        assert!(eye1.sprites().is_empty(), "无 GPU 构造的空句柄列表必须产出空精灵");
    }

    /// ⑦ 结构护栏：生产代码里没有任何 `.rat` 文件名字面量（资源名只能来自路由）。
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
}
