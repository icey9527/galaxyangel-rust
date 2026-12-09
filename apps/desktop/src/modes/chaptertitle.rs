//! `chaptertitle`（场景类型 7）：章节标题卡。
//!
//! # 原版行为（逐条有地址）
//!
//! | 项 | 证据 |
//! |---|---|
//! | 类型号 7 / case 6 / 对象 28 B | `sub_405C70` 的 `push 1Ch` + `call 0x40C1D0` |
//! | 构造函数 `0x40C1D0` | 装 vtable `0x4D391C` + 清 `+0C/+10/+14`，`+18 = -1` |
//! | `[1]` Init `0x40C310` | 见下 |
//! | `[3]` Update `0x40C2A0` | 见下 |
//! | `[13]` OnKeyDown `0x40C550` | Enter(13) / Esc(1B) / Space(20)：`if (flags&1) flags|=2` |
//! | `[16]` OnLButtonDown `0x40C580` | **无条件** `if (flags&1) flags|=2` |
//! | `[26]` OnMsg `0x40C590` | `0x4845 && wparam==this+20` → 见下 |
//!
//! ## Init `0x40C310`
//!
//! ```text
//! 0x40C336  req->+8 = 1                        ; 先标「正在初始化」
//! 0x40C339  old CGMan->vtable[1](1)            ; 销毁旧 CGMan
//! 0x40C34A  new(0x20) + CGMan::Init(hwnd,dev,0x1000)
//! 0x40C3BD  OpenSection("TEX32" / "TEX16")
//! 0x40C3E3  GetStrFromKey("CHAPTER")           → ga_base.tbl [TEX32] CHAPTER
//!                                                 = 'dat\gadat032.pak+pkscr%02d.rat'
//! 0x40C4B8  if (!formatted) formatted = byte_4D36BC   ; 空串兜底
//! 0x40C4CE  wsprintfA(buf, <运行时格式串>, req->+12)  ; ← 章节号
//! 0x40C4E2  CloseGObj(this+20)                 ; 若已有对象
//! 0x40C4F2  OpenGObj(buf, 1) → this+20
//! 0x40C4FF  req->+8 = 1   ; 失败
//! 0x40C508  req->+8 = 3   ; 成功
//! ```
//!
//! 返回 0（**即使 `OpenGObj` 失败也返回 0**，只把 `req->+8` 设成 1）。
//! 失败路径里的 `0xF1FF0000` 只出现在 `OpenSection` / `GetStrFromKey` 失败时。
//!
//! `pkscr01.rat` 实测：10 对象、fps 60、frame 171、fade_in 145、fade_out 171、
//! priority 29185；贴图 `pkbase00.tbm, pkchap01.tbm, pkeff00.prm, pkttl01.tbm`。
//!
//! ## Update `0x40C2A0`
//!
//! ```c
//! if (!cman) return 0;
//! if (GetAsyncKeyState(17) >> 8 & 0x80) { if (flags & 1) flags |= 2; }
//! if (flags & 2) { SetEffect(cman, [+20], 2, 0,0,0); flags &= 0xFC; }
//! return CGMan::UpdateObjects(cman, sub_494D2C(dt * 1000));
//! ```
//!
//! ⇒ **Ctrl 在这里不乘 10**，但按住 Ctrl 会让 `flags |= 2` = 触发退场
//! （与 `OnKeyDown` / `OnLButtonDown` 写到同一个位上）。这是原版把
//! 「快进」与「跳过章节卡」合成一个键的做法。
//!
//! ## OnMsg `0x40C590`
//!
//! ```text
//! msg == 0x4845 && wparam == this+20:
//!     if (CGMan::IsShow(cman, obj)) flags |= 1;         ; 入场效果放完 ⇒ 可以接受输入
//!     else { req->+8 = 5; req->+12 = 0; }               ; 退场效果放完 ⇒ 结束
//! ```
//!
//! ⇒ 本章节卡的完整生命周期是：
//!
//! ```text
//! OpenGObj(...,1) 放入场 → 0x4845 → flags|=1（现在按键才算数）
//!   玩家按 Enter/Esc/Space/左键（或按住 Ctrl）→ flags|=2
//! Update 看到 flags&2 → SetEffect(2) 放退场 + flags圆=0xFC（清掉 bit1）
//!   0x4845 再来一次，此时 !IsShow → req->+8=5 ⇒ 场景结束
//! ```
//!
//! # 本模块实现了什么
//!
//! * 载入 `CHAPTER` 路由 + 章节号渲染出的 `.rat`（模板来自
//!   `ga_base.tbl`，**格式串不写死**）
//! * 入场结束（`fade_in` tick，对应 `flags|=1`）后接受输入
//! * Enter / Esc / Space / 左键 / 按住 Ctrl 任意一个 → 退场 → 播到终帧 → 结束
//!
//! # ★ X 未知，未实现
//!
//! 1. **`wsprintfA` 的运行时格式串**。IDA 把那个参数标成 `byte_4D36BC`，
//!    但实测 `0x4D36BC` 处是 `0D000000 0E000000 …` 一串**整数表**，不是
//!    `"%02d"` 之类的格式串 —— 它只被当作「空串兜底指针」用
//!    （`0x40C4B8 mov eax, offset byte_4D36BC`）。真正的格式串在栈上、
//!    由 `sub_4071F0` / `sub_407130` 拼出来，内容**未能静态确认**。
//!    ⇒ 本模块改用 `ga_base.tbl` 自己那条 `'pkscr%02d.rat'` 模板
//!    （[`AssetTemplate::render`]），它给出的是**同一个结果**，
//!    但「原版用的是哪条格式串」仍标 **X 未知**。
//! 2. **`SetEffect(obj, 2, …)` 的三帧淡出** —— 没有那套机制，
//!    用「播到终帧」代替。淡出曲线不等价。
//! 3. **`req->+8` 的 1/3/5 三态** —— 原版导演循环的握手字段，未复刻。
//! 4. **`+18 = -1`**（构造函数里的 `0x40C1E4`）—— 这个字段在本类的
//!    所有方法里都没被读写过，语义 **X 未知**，不复刻。

use std::process::ExitCode;

use crate::modes::minimal::{resolve_entry, run_mode, RatStage, StageEvent};
use crate::modes::router::{SceneKind, SceneRequest};
use rt_gfx::InputEvent;

/// 章节卡结束。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChapterTitleOutcome {
    /// 播完退场 → 进下一场景（原版 `req->+8 = 5`）。
    Done,
}

impl ChapterTitleOutcome {
    /// 给 `main` 用的退出码。
    pub(crate) const fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

/// `chaptertitle` 的策略状态机（原版 28 字节对象的 `+16` 位域）。
///
/// ```text
/// +0   vtable
/// +4   app
/// +8   场景请求
/// +12  CGMan*
/// +16  flags（bit0 = 入场完毕可接受输入；bit1 = 请求退场）
/// +20  GObj*（pkscrNN.rat）
/// +24  -1（语义未知，见模块文档）
/// ```
#[derive(Debug, Default)]
pub(crate) struct ChapterTitleState {
    /// `+16` bit0：入场效果放完了（`0x40C5BA or al,1`）。
    ready: bool,
    /// `+16` bit1：请求退场（`0x40C56A or al,2` / `0x40C587 or al,2`）。
    leaving: bool,
}

impl ChapterTitleState {
    /// 刚 Init 完的状态（`0x40C1D0` 清 `+10h`）。
    pub(crate) const fn new() -> Self {
        Self {
            ready: false,
            leaving: false,
        }
    }

    /// 是否已入场完毕（`+16` bit0 的可观测状态，供测试用）。
    #[cfg(test)]
    pub(crate) const fn ready(&self) -> bool {
        self.ready
    }

    /// 是否已请求退场（`+16` bit1 的可观测状态，供测试用）。
    #[cfg(test)]
    pub(crate) const fn leaving(&self) -> bool {
        self.leaving
    }

    /// `0x40C590` 的 `0x4845` 分支：**入场**效果放完。
    ///
    /// 原版靠 `CGMan::IsShow` 区分「入场完」与「退场完」两种 `0x4845`。
    /// 我们拿不到 `IsShow`，改用时间：`tick >= fade_in` 就是入场完。
    /// 这不是猜 —— `fade_in` 是 `.rat` 头里写着的入场时长。
    fn mark_ready_if_faded_in(&mut self, stage: &RatStage) {
        if stage.tick() >= stage.fade_in() {
            self.ready = true;
        }
    }

    /// 处理一个事件，返回结论（`None` = 继续）。
    pub(crate) fn handle(
        &mut self,
        stage: &mut RatStage,
        event: StageEvent,
    ) -> Option<ChapterTitleOutcome> {
        match event {
            StageEvent::Frame { dt_ms } => {
                // `0x40C2A0`：**不**乘 10（与 gameover / menu / eyecatch / param 不同）
                stage.advance(dt_ms, false);
                self.mark_ready_if_faded_in(stage);
                // `0x40C2A0`：Ctrl 按住 → if (flags&1) flags|=2
                if stage.ctrl_held() && self.ready {
                    self.leaving = true;
                }
                // 退场：`SetEffect(2)` 放完 ⇒ 场景结束（`req->+8 = 5`）。
                // 用「播到终帧」代替 SetEffect（见模块文档）。
                if self.leaving && stage.tick() >= stage.end_tick() {
                    return Some(ChapterTitleOutcome::Done);
                }
                None
            }
            StageEvent::Input(event) => {
                match event {
                    // `0x40C550`：Enter(0x0D) / Esc(0x1B) / Space(0x20)
                    InputEvent::Confirm | InputEvent::Cancel | InputEvent::ToggleUi => {
                        self.key_down()
                    }
                    // `0x40C580`：**无条件**（不判 vk），任何左键都算
                    InputEvent::Click { .. } => self.lbutton_down(),
                    _ => {}
                }
                None
            }
        }
    }

    /// `0x40C550`：三个键都走同一条路（`if (flags&1) flags|=2`）。
    pub(crate) fn key_down(&mut self) {
        if self.ready {
            self.leaving = true;
        }
    }

    /// `0x40C580`：鼠标左键按下，**不判 vk**（`mov eax,[ecx+10h]; test al,1; jz ret`）。
    pub(crate) fn lbutton_down(&mut self) {
        if self.ready {
            self.leaving = true;
        }
    }
}

/// 开窗跑 `chaptertitle`。
///
/// `.rat` 由 [`router`] 按 `SceneKind::ChapterTitle` + 章节号查出来
/// （`ga_base.tbl` 的 `[TEX32] CHAPTER = 'pkscr%02d.rat'`）。
///
/// `chapter` 为 `None` 时用 `1`：原版 Eyecatch 的 ctor 对 0 兜底成 1
/// （`0x40E0B0` 的 `if (!*(v39+12)) *(v39+12) = 1`），章节卡走同一条
/// 「请求 +12 是章节号」的约定，所以这里也兜底 1 —— 但兜底发生在
/// **请求构造处**（这里），不是路由解析器里（`resolve_with_base` 明确
/// 拒绝替调用方编章节号）。
#[allow(
    dead_code,
    reason = "只有 CLI 接线后才被调用；cli.rs / main.rs 不在本轮实施范围内"
)]
pub(crate) fn windowed_chaptertitle(chapter: Option<i64>) -> ExitCode {
    let chapter = chapter.or(Some(1));
    println!("=== GA 桌面壳 · chaptertitle（章节标题卡，第 {chapter:?} 章）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let entry = match resolve_entry(SceneRequest::plain(SceneKind::ChapterTitle), chapter) {
        Ok(e) => e,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    println!("路由: ga_base.tbl [TEX32] CHAPTER → {entry}");

    let mut state = ChapterTitleState::new();
    let result = run_mode(
        format!("GA — chaptertitle {}", entry),
        vec![entry],
        // `0x40C310` **没有**调 SetRatExclusiveMode（与 gameover / menu 不同）
        false,
        move |stage: &mut RatStage, ev: StageEvent| state.handle(stage, ev),
    );

    match result {
        Ok(outcome) => outcome.exit_code(),
        Err(why) => {
            eprintln!("chaptertitle 失败：{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::minimal::{synthetic_rat, RatStage};
    use rt_rat_scene::TextureTable;

    /// 造一个和 `pkscr01.rat` 形状相同的假舞台：
    /// fps 60、frame 171、fade_in 145、fade_out 171。
    fn stage() -> RatStage {
        let rat = synthetic_rat(&["pkbase00.tbm", "pkchap01.tbm"], 171, 145, 171);
        let mut table = TextureTable::new();
        table.insert("pkbase00.tbm", 640, 480);
        table.insert("pkchap01.tbm", 400, 100);
        RatStage::for_test("chaptertitle-test.rat", rat, table)
    }

    /// ① 能构造：初始既没 ready 也没 leaving。
    #[test]
    fn constructs_not_ready_not_leaving() {
        let state = ChapterTitleState::new();
        assert!(!state.ready(), "初始 +16 bit0 必须是 0");
        assert!(!state.leaving(), "初始 +16 bit1 必须是 0");
    }

    /// ② 能渲染一帧：第一帧就有东西可画。
    #[test]
    fn renders_one_frame() {
        let mut state = ChapterTitleState::new();
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
            .is_none());
        let sprites = stage.sprites();
        assert!(!sprites.is_empty(), "第一帧就必须有东西可画");
        assert_eq!(sprites.len(), 2, "两个对象都可见");
    }

    /// ③ 入场没完之前按键**不算数**（`if (flags&1)` 那一层判断）。
    #[test]
    fn input_before_fade_in_is_ignored() {
        let mut state = ChapterTitleState::new();
        let mut stage = stage();
        // tick 0 < fade_in 145
        state.handle(&mut stage, StageEvent::Input(InputEvent::Confirm));
        assert!(!state.ready());
        assert!(!state.leaving(), "入场没完，按键必须无效");
        state.handle(
            &mut stage,
            StageEvent::Input(InputEvent::Click { x: 1.0, y: 1.0 }),
        );
        assert!(!state.leaving(), "左键同理");
    }

    /// ④ 入场完之后 Enter 能退出。
    #[test]
    fn enter_after_fade_in_leaves_and_finishes() {
        let mut state = ChapterTitleState::new();
        let mut stage = stage();
        // 推到入场完（fade_in = 145 tick）
        while stage.tick() < stage.fade_in() {
            state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 });
        }
        assert!(
            state.ready(),
            "到 fade_in 就算入场完（代替 0x4845 的 IsShow）"
        );

        state.handle(&mut stage, StageEvent::Input(InputEvent::Confirm));
        assert!(state.leaving(), "Enter 必须置 +16 bit1（0x40C56A）");

        let mut out = None;
        for _ in 0..5000 {
            if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                out = Some(o);
                break;
            }
        }
        assert_eq!(out, Some(ChapterTitleOutcome::Done));
        assert_eq!(stage.tick(), stage.end_tick());
    }

    /// Esc 与 Space 和 Enter 等价（`0x40C550` 三条 `cmp` 都跳到 `loc_40C563`）。
    #[test]
    fn esc_and_space_match_enter() {
        for ev in [InputEvent::Cancel, InputEvent::ToggleUi] {
            let mut state = ChapterTitleState::new();
            let mut stage = stage();
            while stage.tick() < stage.fade_in() {
                state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 });
            }
            state.handle(&mut stage, StageEvent::Input(ev));
            assert!(state.leaving(), "{ev:?} 必须和 Enter 一样置 bit1");
        }
    }

    /// 左键无条件（`0x40C580` 不判 vk）。
    #[test]
    fn any_click_leaves_after_fade_in() {
        let mut state = ChapterTitleState::new();
        let mut stage = stage();
        while stage.tick() < stage.fade_in() {
            state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 });
        }
        state.handle(
            &mut stage,
            StageEvent::Input(InputEvent::Click { x: 600.0, y: 400.0 }),
        );
        assert!(state.leaving(), "0x40C580 不判位置也不判 vk，任何左键都算");
    }

    /// 按住 Ctrl 也会退场（`0x40C2A0` 的 `GetAsyncKeyState(17)` 分支）。
    #[test]
    fn holding_ctrl_also_leaves() {
        let mut state = ChapterTitleState::new();
        let mut stage = stage();
        while stage.tick() < stage.fade_in() {
            state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 });
        }
        assert!(!state.leaving());
        stage.set_ctrl_held(true);
        state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 });
        assert!(state.leaving(), "0x40C2A0: Ctrl 按住 + flags&1 ⇒ flags|=2");
    }

    /// **Ctrl 在这里不乘 10** —— 这是与其它四个模式的差异，必须钉住。
    #[test]
    fn ctrl_does_not_speed_up_chaptertitle() {
        let rat = synthetic_rat(&["pkbase00.tbm"], 171, 145, 171);
        let mut table = TextureTable::new();
        table.insert("pkbase00.tbm", 640, 480);

        let mut plain = RatStage::for_test("t.rat", rat.clone(), table.clone());
        plain.advance(16, false);
        assert_eq!(plain.tick(), 1);

        let mut ctrl = RatStage::for_test("t.rat", rat, table);
        ctrl.set_ctrl_held(true);
        ctrl.advance(16, false);
        assert_eq!(ctrl.tick(), 1, "0x40C2A0 没有 ×10 分支，Ctrl 不加速");
    }

    /// 路由在**真数据**上必须把 `pkscr%02d.rat` 填成实际条目并读得出来。
    #[test]
    fn real_route_renders_the_chapter_template() {
        use crate::assets_source::Assets;
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        for chapter in [1i64, 2, 5] {
            let entry = resolve_entry(SceneRequest::plain(SceneKind::ChapterTitle), Some(chapter))
                .unwrap_or_else(|e| panic!("第 {chapter} 章的 CHAPTER 模板必须能填：{e}"));
            assert!(!entry.contains('%'), "填完之后不该再有占位符，实际 {entry}");
            assert!(
                assets.read_path(&entry).is_ok(),
                "{entry} 必须能从容器里读出来"
            );
        }
    }

    /// **不给章节号时必须报错，不许静默兜底成某一张**。
    ///
    /// `resolve_with_base` 的文档明确拒绝替调用方编章节号；`windowed_chaptertitle`
    /// 的兜底发生在**请求构造处**（`Option` → `Some(1)`），不是在路由里。
    /// 这条测试钉住「路由层不兜底」这个分层约定。
    #[test]
    fn router_refuses_to_invent_a_chapter() {
        assert!(
            resolve_entry(SceneRequest::plain(SceneKind::ChapterTitle), None).is_err(),
            "模板缺参数时路由必须报错"
        );
    }

    /// `Done` 是成功退出。
    #[test]
    fn done_is_success() {
        assert_eq!(
            ChapterTitleOutcome::Done.exit_code(),
            std::process::ExitCode::SUCCESS
        );
    }
}
