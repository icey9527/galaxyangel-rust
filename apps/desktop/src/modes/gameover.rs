//! `gameover`（场景类型 17）：游戏结束画面。
//!
//! # 原版行为（逐条有地址）
//!
//! | 项 | 证据 |
//! |---|---|
//! | 类型号 17 / case 16 / 对象 24 B | `sub_405C70` 的 `push 18h` + `call 0x40E550` |
//! | 构造函数 `0x40E550` | 只装 vtable `0x4D3CD4` + 清 `+0C/+10/+14`，**无窗口/资源动作** |
//! | `[1]` Init `0x40E5F0` | 见下 |
//! | `[3]` Update `0x4127F0` | `sub_494D2C(dt*1000)`；`GetAsyncKeyState(17)` 置位时 ×10 |
//! | `[13]` OnKeyDown `0x40E950` | Esc：`if (flags&1) return; flags|=1; PlaySysSE(2); SetEffect(obj,2,…)` |
//! | `[16]` OnLButtonDown | `0x004126F0`（`ret`）= 空桩，**gameover 不响应点击落点** |
//! | `[26]` OnMsg `0x40E8E0` | 见下 |
//!
//! ## Init `0x40E5F0`
//!
//! ```text
//! 0x40E614  req->+8 = 1                  ; 先标「正在初始化」
//! 0x40E624  old CGMan->vtable[1](1)      ; 销毁旧 CGMan
//! 0x40E62E  operator new(0x20) + CGMan::Init(hwnd, dev, 0x1000)
//! 0x40E689  CloseGObj(this+16)           ; 若已有对象
//! 0x40E6AC  OpenSection("TEX32" / "TEX16")
//! 0x40E6E1  GetStrFromKey("GAMEOVER")    → ga_base.tbl [TEX32] GAMEOVER
//!                                            = 'dat\gadat032.pak+pnscr00.rat'
//! 0x40E7xx  OpenGObj(name, 1) → this+16
//! 0x40E7xx  SetRatExclusiveMode(cman, obj, 1)
//! 0x40E7xx  req->+8 = 3                  ; 初始化完成
//! ```
//!
//! 失败返回 `0xF11F0005`（`1107296253`）。
//!
//! ## OnMsg `0x40E8E0`
//!
//! ```text
//! msg == 0x4845 (18501) && wparam == this+16:
//!     if (!CGMan::IsShow(cman, obj)) sub_40E8B0(this)
//!     ; sub_40E8B0 @ 0x40E8B0 写 *(app+796) = {8, 1, 1, 0}
//!     ;                                        ↑ 场景类型 8 = title
//! msg == 0x48AB (18603) && wparam == 360:
//!     this+20 |= 1                        ; 「退场中」
//!     CGMan::SetEffect(cman, this+16, 2, 0, 0, 0)
//! ```
//!
//! ⇒ **两条输入都通向标题画面**：Esc（`0x40E950`）与按钮 360（`0x40E8E0`）
//! 都只是「置退场位 + 放淡出效果」，真正换场发生在对象不可见之后，
//! 由 `sub_40E8B0` 写请求 `{8,1,1,0}` 完成。
//!
//! `pnscr00.rat` 实测：21 对象、fps 60、frame 120、fade_in 62、fade_out 106、
//! priority 55809；唯一按钮是 **360**（`pnbtn00.t32`）。
//!
//! # 本模块实现了什么
//!
//! * 载入 `GAMEOVER` 那条路由指到的 `.rat`（经 [`router`]，名字不写死）
//! * 按毫秒累加器播放，Ctrl 时 ×10（`0x4127F0`）
//! * Esc 或按钮 360 → **退场 → 回标题**
//!
//! # ★ X 未知，未实现
//!
//! 1. **`sub_40E400`（`if (this[6]==108) sub_40B210(1,1,0)` → 进 adv）** ——
//!    它只被 `eyecatch` 的 `OnMsg 0x40E420` 调用，**gameover 的任何方法都不调它**；
//!    而 `pnscr00.rat` 里也没有 `buttonID == 108` 的对象。所以「gameover 里
//!    按 108 去 adv」这条链路**在原版里不存在**，不实现。
//! 2. **`SetEffect(obj, 2, …)` 的淡出**（effect=2，`docs/97`）—— 那是
//!    `CGMan` 内部的三帧淡出，我们没有那套机制。这里用「退场位 + 播到终帧」
//!    近似：**淡出曲线与 `SetEffect` 不等价**，是本移植的已知差异。
//! 3. **`PlaySysSE(2)`**（`sub_4055B0(2)`）—— 系统音效索引 2 的音频还没接。
//! 4. **`req->+8` 的三态生命周期（1 → 3 → 5）** —— 原版靠「导演循环」
//!    读那个字段决定下一步；我们没有那层循环，用返回值代替。语义等价，
//!    但字段本身没有复刻。

use std::process::ExitCode;

use crate::modes::minimal::{resolve_entry, run_mode, RatStage, StageEvent};
use crate::modes::router::{SceneKind, SceneRequest};

/// 游戏结束画面的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameOverOutcome {
    /// 退场结束 → 回标题画面（原版 `sub_40E8B0` 写请求 `{8,1,1,0}`）。
    ToTitle,
}

impl GameOverOutcome {
    /// 给 `main` 用的退出码。
    pub(crate) const fn exit_code(self) -> ExitCode {
        match self {
            // 回标题**不是**失败：它是原版正常流程（游戏结束 → 标题）
            Self::ToTitle => ExitCode::SUCCESS,
        }
    }
}

/// `pnscr00.rat` 里那个「退场」按钮的 ID（实测 `pnbtn00.t32`，obj 20）。
///
/// 证据：`0x40E8F3 cmp [esp+4+arg_4], 168h` —— `0x168 = 360`。
pub(crate) const BUTTON_LEAVE: i32 = 360;

/// `gameover` 的策略状态机（原版那 24 字节对象的 `+20` 位域）。
///
/// 原版字段：
///
/// ```text
/// +0   vtable
/// +4   app
/// +8   场景请求
/// +12  CGMan*
/// +16  GObj*（pnscr00.rat）
/// +20  flags（bit0 = 退场中）
/// ```
#[derive(Debug, Default)]
pub(crate) struct GameOverState {
    /// `+20` bit0：已经进入退场（Esc 或按钮 360 置的）。
    leaving: bool,
}

impl GameOverState {
    /// 刚 Init 完的状态（`0x40E5F0` 之后的 `+20` 是 0）。
    pub(crate) const fn new() -> Self {
        Self { leaving: false }
    }

    /// 是否已经在退场（`+20` bit0 的可观测状态，供测试与日志用）。
    #[cfg(test)]
    pub(crate) const fn leaving(&self) -> bool {
        self.leaving
    }

    /// 处理一个事件，返回结论（`None` = 继续）。
    pub(crate) fn handle(
        &mut self,
        stage: &mut RatStage,
        event: StageEvent,
    ) -> Option<GameOverOutcome> {
        match event {
            StageEvent::Frame { dt_ms } => {
                // `0x4127F0`：Ctrl 按住时把 dt 乘 10
                stage.advance(dt_ms, true);
                // 原版是「对象不可见时」回标题；对象不可见的原因是
                // `SetEffect(obj,2)` 放完。我们没有 SetEffect，用「播到终帧」
                // 当这个时刻（见模块文档「X 未知，未实现」第 2 条）。
                if self.leaving && stage.tick() >= stage.end_tick() {
                    return Some(GameOverOutcome::ToTitle);
                }
                None
            }
            StageEvent::Input(event) => match event {
                // `0x40E950`：Esc。`cmp eax, 1Bh`；`if (flags&1) return` 是
                // 「已经在退场就别重放一遍效果」
                rt_gfx::InputEvent::Cancel => {
                    if !self.leaving {
                        self.leaving = true;
                    }
                    None
                }
                // 按钮 360：`0x40E8F3 cmp [esp+4+arg_4], 168h`
                rt_gfx::InputEvent::Click { x, y } => {
                    if let Some(button) = stage.click_at(x, y) {
                        self.on_button(button)
                    } else {
                        None
                    }
                }
                _ => None,
            },
        }
    }

    /// 一条 `0x48AB`（按钮按下）消息。
    ///
    /// 独立成方法而不是塞在 `handle` 里：原版就是一个 `OnMsg` 分支，
    /// 拆出来之后测试可以**不造坐标**直接喂按钮号。
    pub(crate) fn on_button(&mut self, button: i32) -> Option<GameOverOutcome> {
        if button == BUTTON_LEAVE {
            // `0x40E903 or al,1` —— 这个分支**不检查**是否已在退场（与 Esc 不同）
            self.leaving = true;
        }
        None
    }

    /// 一条 `0x48AB` / `0x4845` 原始消息（`OnMsg` 的忠实镜像）。
    ///
    /// `wparam` 对 `0x48AB` 是 `buttonID`，对 `0x4845` 是对象句柄（我们
    /// 拿不到指针，传 `0` 表示「就是我们那一个对象」）。
    ///
    /// 生产路径不走原始消息号（输入是 `rt_gfx::InputEvent`，按钮号来自
    /// `RatStage::click_at`）。留着它是为了让测试能逐字对照 `OnMsg`。
    #[cfg(test)]
    pub(crate) fn on_message(&mut self, msg: u32, wparam: i32) -> Option<GameOverOutcome> {
        use crate::modes::minimal::MSG_BUTTON_PRESSED;
        match msg {
            MSG_BUTTON_PRESSED => self.on_button(wparam),
            // `0x4845`（效果结束）在 `handle` 里由「播到终帧」代替，
            // 因为 `wparam == obj` 这一条判断我们无法做（见模块文档）
            _ => None,
        }
    }
}

/// 开窗跑 `gameover`。
///
/// `.rat` 由 [`router`] 按 `SceneKind::GameOver` 查出来（`ga_base.tbl` 的
/// `[TEX32] GAMEOVER`），**名字不写死在代码里**。
#[allow(
    dead_code,
    reason = "只有 CLI 接线后才被调用；cli.rs / main.rs 不在本轮实施范围内"
)]
pub(crate) fn windowed_gameover() -> ExitCode {
    println!("=== GA 桌面壳 · gameover（游戏结束）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let entry = match resolve_entry(SceneRequest::plain(SceneKind::GameOver), None) {
        Ok(e) => e,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    println!("路由: ga_base.tbl [TEX32] GAMEOVER → {entry}");

    let mut state = GameOverState::new();
    let result = run_mode(
        "GA — gameover".to_owned(),
        vec![entry],
        // `0x40E5F0` 调了 `SetRatExclusiveMode(cman, obj, 1)`
        true,
        move |stage: &mut RatStage, ev: StageEvent| stage_handle(&mut state, stage, ev),
    );

    match result {
        Ok(outcome) => outcome.exit_code(),
        Err(why) => {
            eprintln!("gameover 失败：{why}");
            ExitCode::FAILURE
        }
    }
}

/// 把「策略状态机」与「舞台」粘在一起的小函数。
///
/// 存在的理由：`run_mode` 的回调签名是 `FnMut(&mut RatStage, StageEvent)`，
/// 而状态机是另一个对象；这一层薄薄的桥让状态机可以独立单测
/// （不需要 `run_mode`、不需要窗口）。
fn stage_handle(
    state: &mut GameOverState,
    stage: &mut RatStage,
    ev: StageEvent,
) -> Option<GameOverOutcome> {
    state.handle(stage, ev)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets_source::Assets;
    use crate::modes::minimal::{
        synthetic_rat, synthetic_rat_with_buttons, RatStage, StageEvent, MSG_BUTTON_PRESSED,
    };
    use rt_gfx::InputEvent;
    use rt_rat_scene::TextureTable;

    /// 造一个和 `pnscr00.rat` 形状相同的假舞台：2 个对象、1 个按钮 360、
    /// 12 tick 的入场。
    fn stage() -> RatStage {
        let rat = synthetic_rat_with_buttons(&["pnbase.tbm", "pnbtn00.t32"], &[(1, 360, 0)], 12);
        let mut table = TextureTable::new();
        table.insert("pnbase.tbm", 640, 480);
        table.insert("pnbtn00.t32", 100, 40);
        RatStage::for_test("gamesover-test.rat", rat, table)
    }

    /// ① 能构造：新建的状态不在退场、tick 从 0 开始。
    #[test]
    fn constructs_with_leaving_clear() {
        let state = GameOverState::new();
        assert!(
            !state.leaving(),
            "初始 +20 bit0 必须是 0（0x40E550 清 +14h）"
        );
        let stage = stage();
        assert_eq!(stage.tick(), 0);
        assert_eq!(stage.num_objects(), 2);
    }

    /// ② 能渲染一帧：推进一帧后 `sprites()` 非空，且贴图句柄都在。
    #[test]
    fn renders_one_frame() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
            .is_none());
        assert_eq!(stage.tick(), 1, "16ms ÷ (1000/60)=16ms ⇒ 前进 1 tick");
        let sprites = stage.sprites();
        assert!(!sprites.is_empty(), "第一帧就必须有东西可画");
        assert!(sprites.iter().all(|s| s.alpha > 0));
    }

    /// ③ Esc 能退出：先置退场，播到终帧后给出 `ToTitle`。
    #[test]
    fn escape_leaves_and_returns_to_title() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Input(InputEvent::Cancel))
            .is_none());
        assert!(state.leaving(), "Esc 必须置 +20 bit0（0x40E966）");
        // 一路推到终帧
        let mut out = None;
        for _ in 0..2000 {
            if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                out = Some(o);
                break;
            }
        }
        assert_eq!(out, Some(GameOverOutcome::ToTitle));
        assert_eq!(stage.tick(), stage.end_tick());
    }

    /// Esc 的第二下不能重放退场（`0x40E950` 的 `if (flags&1) return`）。
    #[test]
    fn second_escape_is_ignored() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        state.handle(&mut stage, StageEvent::Input(InputEvent::Cancel));
        assert!(state.leaving());
        // 再按一下：状态不变，仍然只有一个退场
        assert!(state
            .handle(&mut stage, StageEvent::Input(InputEvent::Cancel))
            .is_none());
        assert!(state.leaving());
    }

    /// 按钮 360（`0x168`）退场；别的按钮号不动。
    #[test]
    fn button_360_leaves_but_other_buttons_do_not() {
        let mut state = GameOverState::new();
        assert!(state.on_button(361).is_none());
        assert!(!state.leaving(), "361 不是 pnscr00.rat 上的按钮，必须无视");

        assert!(state.on_message(MSG_BUTTON_PRESSED, 360).is_none());
        assert!(
            state.leaving(),
            "0x48AB + 0x168 必须置 +20 bit0（0x40E903）"
        );
    }

    /// 点击落在按钮 360 上等价于那条 `0x48AB` 消息。
    #[test]
    fn click_on_button_360_leaves() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        // 按钮挂在 obj 1 上 ⇒ 合成 .rat 里 pt_x = 1*100 = 100，贴图 100×40
        // ⇒ 覆盖 x∈[100,200)、y∈[0,40)
        let out = state.handle(
            &mut stage,
            StageEvent::Input(InputEvent::Click { x: 110.0, y: 5.0 }),
        );
        assert!(out.is_none());
        assert!(state.leaving(), "点到 360 就该退场（与 0x48AB 等价）");
    }

    /// 点在空白处什么也不做。
    #[test]
    fn click_on_empty_space_does_nothing() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        assert!(state
            .handle(
                &mut stage,
                StageEvent::Input(InputEvent::Click { x: 600.0, y: 400.0 })
            )
            .is_none());
        assert!(!state.leaving());
    }

    /// Ctrl 按住时 dt 乘 10（`0x4127F0`）。
    #[test]
    fn ctrl_triples_speed_by_ten() {
        let rat = synthetic_rat(&["pnbase.tbm"], 120, 1, 106);
        let mut table = TextureTable::new();
        table.insert("pnbase.tbm", 640, 480);

        let mut plain = RatStage::for_test("t.rat", rat.clone(), table.clone());
        plain.advance(16, true);
        assert_eq!(plain.tick(), 1);

        let mut fast = RatStage::for_test("t.rat", rat, table);
        fast.set_ctrl_held(true);
        fast.advance(16, true);
        assert_eq!(fast.tick(), 10, "Ctrl ⇒ dt×10 ⇒ 16*10=160ms ⇒ 10 tick");
    }

    /// 没在退场时，播到终帧也**不**回标题（否则一进 gameover 就自动走了）。
    #[test]
    fn reaching_the_end_without_leaving_stays() {
        let mut state = GameOverState::new();
        let mut stage = stage();
        for _ in 0..2000 {
            assert!(state
                .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
                .is_none());
        }
        assert_eq!(stage.tick(), stage.end_tick());
        assert!(!state.leaving());
    }

    /// 路由在**真数据**上必须解出 `pnscr00.rat`，且容器里真有它。
    ///
    /// 没有游戏数据时跳过（与 `title` 的 `assets_available()` 同一取向）。
    #[test]
    fn real_route_resolves_to_an_existing_rat() {
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let entry = resolve_entry(SceneRequest::plain(SceneKind::GameOver), None)
            .expect("ga_base[TEX32] GAMEOVER 必须能解出条目名");
        assert!(
            entry.to_ascii_lowercase().ends_with(".rat"),
            "解出来的应该是 .rat，实际 {entry}"
        );
        assert!(
            assets.read_path(&entry).is_ok(),
            "{entry} 必须能从容器里读出来"
        );
    }

    /// `exit_code`：回标题是成功，不是失败。
    #[test]
    fn to_title_is_success() {
        assert_eq!(
            GameOverOutcome::ToTitle.exit_code(),
            std::process::ExitCode::SUCCESS
        );
    }
}
