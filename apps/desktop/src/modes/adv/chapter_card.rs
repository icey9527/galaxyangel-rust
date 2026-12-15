//! `\Chapter(n)` 的章节标题卡覆盖层（场景类型 7）。
//!
//! # 原版是什么（逐条机器码，全部 `[ASM-VERIFIED]`）
//!
//! `\Chapter(n)` **不换场景**，它往**场景栈顶压一个独立的场景节点**：
//!
//! ```text
//! 0x00429099  push 0 / call 0x425370        ; FontClear(0) ⇒ 0x42537A 清 adv+0x25CD 锁存位
//! 0x004290A6  call 0x423FF0(0xb)            ; adv+0x130 = 11（挂起 ADV 取指）
//! 0x004290C7  [game+0x31c..] = (7, 2, 1, 章节号)
//! 0x004290DA  [[adv+0x20]+8] = 4            ; ★ 请求记录的 state 字段（**不是**锁存位）
//! ```
//!
//! 引擎帧 `sub_404B20`（`0x404B20`）看到 `[game+0x31c] != 0` 就把 4 个 dword 快照
//! 并清空，交给 `sub_405C70(frame, tmp)`；它的 `case 7` 走
//! `sub_403140(28)` + ctor `0x40C1D0`（vtable `0x4D391C`），再调 `[1]` Init
//! `0x40C310`（`TEX32` 段 `CHAPTER` 键 = `pkscr%02d.rat`）。
//!
//! **`req[1] == 2` ⇒ 新节点压栈，不销毁旧场景**：`sub_405C70` 的 `LABEL_37`
//! 里 `v12 = a2[1]; if (v12 == 1) { 销毁全部旧场景 }` —— 只有 `== 1` 才清场。
//! 而 `sub_404B20` 每帧**只** `Update` 栈顶那一个节点：
//!
//! ```asm
//! ; 0x404Bxx: v5 = **(_DWORD **)(this + 784)      ; 栈顶节点
//! ;            (**(v5 + 24) + 12)(*(v5 + 24), dt)   ; 只有它的 [3] Update 被调
//! ```
//!
//! ⇒ **卡片在屏上期间 ADV 场景整帧不动**：不取指、不推进打字机、不推进任何
//! `adv+0x130` 子状态。所以 `sub_423FF0(0xb)` 那个「挂起」实际上会一直持续到
//! 卡片出栈，直到那时才会走 `sub_429070` 的态 1 / 态 2 把 `adv+0x130` 写回 1。
//! （不是「合计挂起 2 帧」—— 那 2 帧是卡片**前后**的交接帧。）
//!
//! # 卡片在屏上停多久（A1 的结论）
//!
//! **没有独立计时器**。逐条排掉：
//!
//! | 位置 | 内容 | 是不是计时器 |
//! |---|---|---|
//! | ctor `0x40C1D0` | 只写 vtable / `+4` / `+0C/+10/+14=0` / `+18=-1` | 否 |
//! | vtable `0x4D391C[7]` = `0x4126F0` | `ret 0xc`（空桩，与基类同一个） | **否** |
//! | `[3]` Update `0x40C2A0` | Ctrl 轮询 + `flags&2` → `SetEffect(2)` + `UpdateObjects(dt)` | 否 |
//! | `[26]` OnMsg `0x40C590` | `0x4845`：`IsShow` 为真 → `flags|=1`；为假 → `req+8=5` | 否 |
//! | Init `0x40C310` | 建 CGMan + `OpenGObj(路径, 1)`（= `SetEffect(1)`） | 否 |
//!
//! 唯一的时间来源是 `.rat` 自己的时间轴（`CGRatObj::Update` = `sub_62094A10`，
//! 见 `fmt-rat/src/lib.rs` 的 `rest_tick` / `end_tick` 文档）：
//!
//! * `OpenGObj(..., 1)` ⇒ `SetEffect(1)` ⇒ 播放头 `0 → fade_in` 钳住并冻结，
//!   同时置冻结位并发 `0x4845` ⇒ 原版此刻 `flags |= 1`（开始接受输入）；
//! * 玩家按键 / 左键 / 按住 Ctrl ⇒ `flags |= 2` ⇒ `0x40C2A0` 调 `SetEffect(2)`；
//! * 淡出段播放头 `fade_in → fade_out`，走到 `fade_out` 时 `Show(0)`（`0x62094BD4`）
//!   ⇒ 又一个 `0x4845`，这次 `IsShow` 为假 ⇒ `req+8 = 5` ⇒ 卡片出栈。
//!
//! ⇒ **原版是「入场 `fade_in` 帧 + 无限等输入 + 淡出 `(fade_out - fade_in)` 帧」**，
//! 没有任何「播完自动消失」。
//!
//! ## 我方为什么**必须**加一个上界（已知差异，写在这里而不是藏起来）
//!
//! 复刻版是可交互的运行期：没有输入就永远不结束的覆盖层 = **脚本死锁**
//! （`docs/01` 事故 7 的同一形状）。所以这里给静止段取一个**来自 `.rat` 文件本身**
//! 的上界 —— 静止段 = `.rat` 时间轴上入场之后的**剩余部分**：
//!
//! ```text
//! 入场 = fade_in                      ticks
//! 静止 = fade_out - fade_in           ticks（.rat 自己写的淡出起点之前那一段）
//! 淡出 = fade_out - fade_in           ticks（SetEffect(2) 的段长）
//! ```
//!
//! 三个量都来自 `.rat` 头（`fps` / `fade_in` / `fade_out`），**没有一处毫秒常量**。
//! 玩家按键仍按原版走（入场完成后任意确认/取消/空格/左键/Ctrl ⇒ 立刻转淡出）。
//!
//! # 卡片怎么结束 / 被顶掉（A3 的结论）
//!
//! | 触发 | 原版 | 这里 |
//! |---|---|---|
//! | 玩家输入 | `flags|=2` → `SetEffect(2)` → `Show(0)` → `req+8=5` → 出栈 | 同 |
//! | 静止段走完 | 原版**没有**这条（见上） | 我方上界，转淡出 |
//! | 又来一条 `\Chapter` | **不可能**：ADV 场景整帧不 Update，脚本取不到指；且 `adv+0x134` 已到 2（`0x429081 dec/je` 只释放不重发） | 单实例，先结束再谈新卡 |
//! | 窗口关闭 | 析构 `0x40C220` 把 vtable 换回基类并 `vtable[1](cgman, 1)` — CGMan 连同 GObj 一起销毁 | `drain_textures()` |
//!
//! ⇒ **不会叠两张卡**：同时最多一张，`ChapterCard` 是 `Option`，新的请求只会
//! 在旧卡出栈后才有机会被处理（而且驱动层照原版只发一次）。
//!
//! # 层序
//!
//! 原版卡片是**另一个场景节点**，它自己有一个 `CGMan`，而 ADV 场景的 `CGMan`
//! 先被创建 ⇒ 卡片的顶点**后写** ⇒ 压在 ADV 的一切之上，包括 ADV 自己的
//! `\gFade` 全屏遮罩（那是 ADV 那个 `CGMan` 里的对象，priority `0xFFFF`，
//! 但只在本场景内排序）。所以这里在 [`super::AdvScene::sprites`] 里把它
//! push 在**所有** ADV 层之后、自绘指针之前。
//!
//! # 资源名从哪来
//!
//! 一律走路由：`modes::minimal::resolve_entry(SceneRequest::plain(SceneKind::ChapterTitle), 章节号)`，
//! 它读 `ga_base.tbl` 的 `[TEX32] CHAPTER`（模板 `pkscr%02d.rat`）。
//! **本文件没有任何 `.rat` 文件名字面量** —— 有测试钉着这一条。

use rt_gfx::{Renderer, SpriteDraw, TextureId};

use super::rat_layer::{self, RatScene};
use crate::assets_source::Assets;

/// 章节卡的生命周期相位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 入场淡入（原版 `OpenGObj(...,1)` 的 `SetEffect(1)`，`0 → fade_in`）。
    Entering,
    /// 入场完成、静止（原版 `0x40C590` 的 `flags |= 1`），等输入或等静止段走完。
    Holding,
    /// `SetEffect(2)` 的淡出段（`0x40C2A0` 的 `flags & 2` 分支，`fade_in → fade_out`）。
    Leaving,
    /// `Show(0)` 之后（原版 `req+8 = 5` ⇒ 节点出栈）。
    Finished,
}

/// 没有 GPU（或资源坏了）时最多等多少帧就放弃，避免永久冻住 ADV。
///
/// 正常路径下第一帧的 `sprites()` 就会把 `.rat` 装上，这个上界只在
/// 「窗口被最小化 / 渲染器不可用」这类异常下才用得到。120 帧 ≈ 2 秒。
const MAX_ENTER_FRAMES_WITHOUT_SCENE: u32 = 120;

/// 一张章节标题卡。
pub(crate) struct ChapterCard {
    /// 章节号（`\Chapter(n)` 的 `n`，原版 `[game+0x31c + 0xc]`）。
    chapter: u32,
    /// 路由解析出来的条目名（`CHAPTER` 模板渲染结果，例如 `pkscr03.rat`）。
    entry: String,
    /// 已解析的描述表（**不碰 GPU**，时长全靠它）。
    rat: fmt_rat::Rat,
    /// 已装上的 `.rat`（贴图在 GPU 上）。`None` = 还没到绘制帧 / 装失败。
    scene: Option<RatScene>,
    /// 当前相位。
    phase: Phase,
    /// 静止段剩余毫秒（`Phase::Holding` 时有意义）。
    hold_left_ms: u32,
    /// Ctrl 是否按住（原版 `0x40C2AA` 的 `GetAsyncKeyState(17)`）。
    skip_held: bool,
    /// 玩家已经按过键（原版 `flags |= 2`）。
    exit_requested: bool,
    /// 还没装上 `scene` 的帧数（见 [`MAX_ENTER_FRAMES_WITHOUT_SCENE`]）。
    frames_without_scene: u32,
}

impl ChapterCard {
    /// 用路由给出的条目名 + 已解析的 `.rat` 造一张卡。
    ///
    /// `.rat` 由调用方解析（它已经有 `Assets`），这样时长（`fade_in` /
    /// `fade_out` / `fps`）在**没有 GPU 的帧**里也算得出来 —— 否则
    /// `tick()` 就得等 `sprites()` 先把贴图传上去，两处时序会互相等。
    pub(crate) fn new(chapter: u32, entry: String, rat: fmt_rat::Rat) -> Self {
        Self {
            chapter,
            entry,
            rat,
            scene: None,
            phase: Phase::Entering,
            hold_left_ms: 0,
            skip_held: false,
            exit_requested: false,
            frames_without_scene: 0,
        }
    }

    /// 章节号。
    pub(crate) fn chapter(&self) -> u32 {
        self.chapter
    }

    /// 当前相位。测试与诊断用（生产路径只读 [`Self::is_finished`]）。
    #[allow(dead_code, reason = "诊断/测试接口：钉住相位机的每一档")]
    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    /// 路由解析出来的条目名（诊断与测试用）。
    #[allow(dead_code, reason = "诊断接口：实机排查章节卡用了哪个资源")]
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    /// 是否已经结束（可以出栈）。
    pub(crate) fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// 入场是否已经完成（原版 `flags & 1`，即 `0x40C590` 收到第一次 `0x4845`）。
    ///
    /// 原版的三个输入入口（`0x40C550` / `0x40C580` / `0x40C2A0`）都写着
    /// `if (flags & 1)` —— 入场没完之前的按键**不算数**。
    #[allow(dead_code, reason = "诊断/测试接口：钉住 `flags & 1` 的门槛")]
    pub(crate) fn ready(&self) -> bool {
        matches!(self.phase, Phase::Holding | Phase::Leaving)
    }

    /// 记下 Ctrl 是否按住（原版每帧 `GetAsyncKeyState(17)`）。
    pub(crate) fn set_skip_held(&mut self, held: bool) {
        self.skip_held = held;
    }

    /// `flags |= 2` 这个位本身（原版 `+16` bit1）。
    ///
    /// 测试用：`0x40C550` / `0x40C580` 是在**按键入口**判 `flags & 1` 的，
    /// 不只靠 `Update` 里的那条 `if (flags & 1)`。少了入口那道门，
    /// 「入场没完时按下的键」会被记下来、等入场一结束就立刻把卡片推走
    /// （玩家看到的是「画面刚亮就没了」）。
    #[cfg(test)]
    pub(crate) fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// 玩家按了键 / 点了左键（原版 `0x40C550` / `0x40C580` 的 `flags |= 2`）。
    ///
    /// 入场没完时**无效** —— 三处机器码都先 `test al,1`。
    pub(crate) fn request_exit(&mut self) {
        if self.phase == Phase::Holding {
            self.exit_requested = true;
        }
    }

    /// `.rat` 的每帧毫秒数（`1000 / fps`）。`fps == 0` 的畸形数据返回 0。
    fn per_frame_ms(&self) -> u32 {
        self.rat.millis_per_frame().unwrap_or(0)
    }

    /// 入场段时长（`fade_in` tick × 每帧毫秒）。
    pub(crate) fn entry_ms(&self) -> u32 {
        u32::from(self.rat.fade_in).saturating_mul(self.per_frame_ms())
    }

    /// 静止段时长 = `.rat` 时间轴上「入场之后、淡出起点之前」那一段。
    ///
    /// 原版没有这一段的上界（无限等输入），这是我方为防死锁加的上界，
    /// 见模块文档「我方为什么必须加一个上界」。
    pub(crate) fn hold_ms(&self) -> u32 {
        let rest = u32::from(self.rat.fade_in);
        let end = self.rat.end_tick();
        end.saturating_sub(rest).saturating_mul(self.per_frame_ms())
    }

    /// 淡出段时长（`SetEffect(2)` 走 `fade_in → fade_out`）。
    pub(crate) fn exit_ms(&self) -> u32 {
        self.hold_ms()
    }

    /// 卡在屏上的总时长（三个量全部来自 `.rat`，没有任何毫秒常量）。
    #[allow(dead_code, reason = "测试接口：钉住「时长不是常量」")]
    pub(crate) fn total_ms(&self) -> u32 {
        self.entry_ms()
            .saturating_add(self.hold_ms())
            .saturating_add(self.exit_ms())
    }

    /// 推进一帧（`0x40C2A0` + `CGRatObj::Update` 的等价物）。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        if self.phase == Phase::Finished {
            return;
        }
        // 对象自己那条时间轴（`sub_62094A10`）：`0 → fade_in` 钳住并发 `0x4845`。
        if let Some(scene) = self.scene.as_mut() {
            scene.advance(delta_ms);
        }
        match self.phase {
            Phase::Entering => {
                if self.scene.is_none() {
                    self.frames_without_scene = self.frames_without_scene.saturating_add(1);
                    if self.frames_without_scene > MAX_ENTER_FRAMES_WITHOUT_SCENE {
                        // 装不上就别冻住脚本（`docs/01` 事故 7：宁可少一张卡，
                        // 不许「状态存在但过程永不结束」）。
                        eprintln!("[章节卡] {} 迟迟没装上，放弃这张卡（脚本继续）", self.entry);
                        self.phase = Phase::Finished;
                        return;
                    }
                }
                // `0x40C590`：`0x4845` + `IsShow` 为真 ⇒ `flags |= 1`。
                // `RatScene::is_frozen()` 就是「播放头钳在 fade_in」那一刻。
                if self.scene.as_ref().is_some_and(RatScene::is_frozen) {
                    self.phase = Phase::Holding;
                    self.hold_left_ms = self.hold_ms();
                }
            }
            Phase::Holding => {
                // 输入优先（原版三条输入入口都直接 `flags |= 2`）。
                // Ctrl 与 `0x40C2A0` 同一条判据：按住 + `flags & 1`。
                if self.exit_requested || self.skip_held {
                    self.begin_leave();
                } else {
                    self.hold_left_ms = self.hold_left_ms.saturating_sub(delta_ms);
                    if self.hold_left_ms == 0 {
                        self.begin_leave();
                    }
                }
            }
            Phase::Leaving => {
                // `Show(0)`（`0x62094BD4`）⇒ 原版第二个 `0x4845`，`req+8 = 5`。
                if self.scene.as_ref().is_none_or(RatScene::is_hidden) {
                    self.phase = Phase::Finished;
                }
            }
            Phase::Finished => {}
        }
    }

    /// `SetEffect(2)`：进入淡出段（`0x40C2D8 call [0x4d30b8]` 的等价物）。
    fn begin_leave(&mut self) {
        match self.scene.as_mut() {
            Some(scene) => {
                scene.start_fade_out();
                self.phase = Phase::Leaving;
            }
            // 没装上就没什么可淡的：直接结束，不去冻脚本。
            None => self.phase = Phase::Finished,
        }
    }

    /// 把 `.rat` 的贴图传上 GPU 并建出 [`RatScene`]（第一帧绘制时调一次）。
    ///
    /// 失败（资源读不到 / 解不开）**不冻脚本**：打一行日志，本卡直接结束。
    pub(crate) fn ensure_loaded(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) {
        if self.scene.is_some() || self.phase == Phase::Finished {
            return;
        }
        let Some(assets) = assets else {
            eprintln!("[章节卡] 没有资源入口，跳过 {}", self.entry);
            self.phase = Phase::Finished;
            return;
        };
        match rat_layer::scene_from_rat(self.rat.clone(), assets, renderer, &self.entry) {
            Ok(scene) => self.scene = Some(scene),
            Err(why) => {
                eprintln!("[章节卡] {} 装不上（{why}），跳过这张卡", self.entry);
                self.phase = Phase::Finished;
            }
        }
    }

    /// 这一帧要画的精灵。层序由调用方决定（见模块文档「层序」）。
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
        self.scene
            .as_ref()
            .map(RatScene::sprites)
            .unwrap_or_default()
    }

    /// 交出本卡持有的全部 GPU 贴图（窗口关闭时调）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        match self.scene.take() {
            Some(mut scene) => scene.drain_textures(),
            None => Vec::new(),
        }
    }

    /// 不碰 GPU 的同形构造：相位/时长照常可推，贴图句柄为空。
    ///
    /// 供 `modes::adv` 的集成测试用（那里没有窗口 ⇒ 没有 `Renderer`），
    /// 与 `rat_layer::RatLayer::prepare_for_test` 是同一条理由：
    /// 「卡片会不会冻住脚本 / 会不会自己结束」必须能在 `cargo test` 里验证。
    #[cfg(test)]
    pub(crate) fn for_test(chapter: u32, entry: &str, rat: fmt_rat::Rat) -> Self {
        let mut card = Self::new(chapter, entry.to_owned(), rat.clone());
        card.scene = Some(rat_layer::scene_without_gpu(rat, entry));
        card
    }
}

/// 解析「第 `chapter` 章���章节卡」该用哪个容器条目。
///
/// 唯一入口是路由（`ga_base.tbl` 的 `[TEX32] CHAPTER`，模板 `pkscr%02d.rat`），
/// **这里不出现任何文件名**。章节号按原版 `[game+0x31c + 0xc]` 的 32 位值传下去。
pub(crate) fn resolve_entry(chapter: u32) -> Result<String, String> {
    let request =
        crate::modes::router::SceneRequest::plain(crate::modes::router::SceneKind::ChapterTitle);
    crate::modes::minimal::resolve_entry(request, Some(i64::from(chapter)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rt_rat_scene::TextureTable;

    /// 造一个形状可控的假 `.rat`（`frame` / `fade_in` / `fade_out` 都给定）。
    fn card_with(fps: u16, frame: u32, fade_in: u16, fade_out: u16) -> ChapterCard {
        let rat = crate::modes::minimal::synthetic_rat(&["pkbase00.tbm"], frame, fade_in, fade_out);
        let mut rat = rat;
        rat.fps = fps;
        let mut card = ChapterCard::new(3, "pkscr03.rat".to_owned(), rat);
        card.scene = Some(rat_layer::scene_without_gpu(
            card.rat.clone(),
            "pkscr03.rat",
        ));
        card
    }

    /// 推到入场完成（`is_frozen`）为止，返回推进的帧数。
    fn advance_until_ready(card: &mut ChapterCard) -> u32 {
        let mut frames = 0;
        while !card.ready() {
            card.tick(16);
            frames += 1;
            assert!(frames < 10_000, "入场必须能结束（不许卡在 Entering）");
        }
        frames
    }

    /// ① 时长**全部**来自 `.rat`：改 `fade_out` 会改静止段，改 `fps` 会改每帧毫秒。
    ///
    /// 变异点：把 `hold_ms` 写成常量（例如 1000）会让两条断言同时失败。
    #[test]
    fn duration_comes_from_the_rat_not_from_constants() {
        let a = card_with(60, 171, 145, 171);
        // 每帧 1000/60 = 16 ms；静止段 = (171-145) tick × 16 = 416 ms
        assert_eq!(a.entry_ms(), 145 * 16, "入场 = fade_in × (1000/fps)");
        assert_eq!(
            a.hold_ms(),
            26 * 16,
            "静止段 = (fade_out - fade_in) × (1000/fps)"
        );
        assert_eq!(a.total_ms(), (145 + 26 + 26) * 16);

        // 换一张 `.rat`（fade_out 更长）⇒ 静止段跟着变
        let b = card_with(60, 171, 145, 171 + 30);
        assert_eq!(
            b.hold_ms(),
            (171 + 30 - 145) * 16,
            "静止段必须随 .rat 的 fade_out 变化"
        );
        assert_ne!(
            a.total_ms(),
            b.total_ms(),
            "两张不同帧数的 .rat 不能算出同一个时长 —— 那说明时长是常量"
        );

        // 换 fps ⇒ 每帧毫秒变
        let c = card_with(30, 171, 145, 171);
        assert_eq!(c.entry_ms(), 145 * 33, "fps 30 ⇒ 1000/30 = 33 ms/帧");
    }

    /// ② 入场没完之前的按键**不算数**（原版三处都先 `test al,1`）。
    #[test]
    fn input_before_the_entry_ends_is_ignored() {
        let mut card = card_with(60, 171, 145, 171);
        card.request_exit();
        assert!(
            !card.exit_requested(),
            "入场没完时的按键连 `flags |= 2` 都不许置位（`0x40C55x` 的 `test al,1` 在入口）"
        );
        assert_eq!(card.phase(), Phase::Entering, "入场没完时按键不许转账");
        card.tick(16);
        assert_eq!(card.phase(), Phase::Entering);
    }

    /// ③ 入场完成后按键 ⇒ 立刻转淡出 ⇒ 走完 `fade_out - fade_in` 后结束。
    #[test]
    fn input_after_entry_starts_the_fade_out_and_finishes() {
        let mut card = card_with(60, 183, 20, 44);
        advance_until_ready(&mut card);
        assert_eq!(card.phase(), Phase::Holding);
        card.request_exit();
        assert!(card.exit_requested(), "入场完成后按键必须置 `flags |= 2`");
        card.tick(16);
        assert_eq!(card.phase(), Phase::Leaving, "按键必须转账到淡出段");
        let mut frames = 0;
        while !card.is_finished() {
            card.tick(16);
            frames += 1;
            assert!(frames < 10_000, "淡出必须能结束");
        }
        assert_eq!(card.phase(), Phase::Finished);
    }

    /// ④ 没有任何输入时，静止段走完**自动**转淡出并结束（不退化成永久卡死）。
    #[test]
    fn no_input_still_finishes_after_the_hold() {
        let mut card = card_with(60, 183, 20, 44);
        advance_until_ready(&mut card);
        let hold = card.hold_ms();
        assert!(hold > 0, "前提：静止段必须是非 0（否则这条什么也没测）");
        // 静止段还剩 1 ms 时不许走
        card.tick(hold - 1);
        assert_eq!(card.phase(), Phase::Holding, "静止段没走完不许转淡出");
        card.tick(1);
        assert_eq!(card.phase(), Phase::Leaving, "静止段走完必须自动转淡出");
        let mut frames = 0;
        while !card.is_finished() {
            card.tick(16);
            frames += 1;
            assert!(frames < 10_000, "自动退场必须能结束");
        }
    }

    /// ⑤ 按住 Ctrl 也会退场（`0x40C2A0` 的 `GetAsyncKeyState(17)` 分支）。
    #[test]
    fn holding_ctrl_also_leaves() {
        let mut card = card_with(60, 183, 20, 44);
        advance_until_ready(&mut card);
        card.set_skip_held(true);
        card.tick(16);
        assert_eq!(
            card.phase(),
            Phase::Leaving,
            "Ctrl 按住 + 入场完成 ⇒ 转淡出"
        );
    }

    /// ⑥ 入场没完成时按住 Ctrl **不许**退场（机器码里同样有 `test al,1`）。
    #[test]
    fn ctrl_before_entry_does_not_leave() {
        let mut card = card_with(60, 183, 200, 260);
        card.set_skip_held(true);
        card.tick(16);
        assert_eq!(card.phase(), Phase::Entering, "入场没完时 Ctrl 不该退场");
    }

    /// ⑦ **真数据**：第 3 章那张 `.rat` 必须解析得出来，且三段时长都真的来自它。
    ///
    /// 这条与 ① 分工不同：① 用的是合成 `.rat`（改参数看时长跟着变），
    /// 这里用的是**容器里那张真的 `pkscr03.rat`** —— 它同时钉住
    /// 「路由给出的条目真能读出来」与「时长 = 文件头字段」，任何一处退化成
    /// 常量或写死文件名都会失败。
    #[test]
    fn real_pkscr03_timeline_comes_from_the_file() {
        let Ok(assets) = Assets::open_default() else {
            return; // 没有真容器（CI）：整条跳过，与其它 real_* 同约定
        };
        let entry = resolve_entry(3).expect("`[TEX32] CHAPTER` 模板必须能填出第 3 章");
        let raw = assets
            .read_path(&entry)
            .unwrap_or_else(|e| panic!("{entry} 必须能读出来：{e}"));
        let rat = fmt_rat::Rat::parse(&raw).unwrap_or_else(|e| panic!("{entry} 必须能解析：{e}"));
        let card = ChapterCard::new(3, entry.clone(), rat.clone());
        let per_frame = 1000 / u32::from(rat.fps);
        assert_eq!(
            card.entry_ms(),
            u32::from(rat.fade_in) * per_frame,
            "{entry} 的入场时长必须等于 fade_in × (1000/fps)"
        );
        assert!(
            card.entry_ms() > 0 && card.hold_ms() > 0 && card.exit_ms() > 0,
            "{entry} 的三段时长都非 0（fade_in={} / fade_out={} / fps={}）",
            rat.fade_in,
            rat.fade_out,
            rat.fps
        );
        assert!(
            card.total_ms() > 1000,
            "{entry} 的整卡时长不该短于 1 s（实际 {} ms）",
            card.total_ms()
        );
    }
}
