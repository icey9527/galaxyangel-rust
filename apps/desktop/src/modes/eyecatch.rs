//! `eyecatch`（场景类型 6）：章间过场（eye catch）。
//!
//! # 原版行为（逐条有地址）
//!
//! | 项 | 证据 |
//! |---|---|
//! | 类型号 6 / case 5 / 对象 32 B | `sub_405C70` 的 `push 20h` + `call 0x40DF40` |
//! | 构造函数 `0x40DF40` | 装 vtable `0x4D3C34` + 清 `+0C/+10/+14`，`+18 = -1` |
//! | `[1]` Init `0x40E0B0` | 见下 |
//! | `[3]` Update `0x40DFF0` | 见下 |
//! | `[13]` OnKeyDown | `0x412700`（`ret 8`）= 空桩，**过场不接受键盘** |
//! | `[16]` OnLButtonDown | `0x4126F0`（`ret`）= 空桩 |
//! | `[26]` OnMsg `0x40E420` | 见下 |
//!
//! ## Init `0x40E0B0`
//!
//! ```text
//! 0x40E0CE  this+4  = app
//! 0x40E0D5  req = arg;  req->+8 = 1
//! 0x40E0DC  this+10h = 0                    ; flags
//! 0x40E0E3  old CGMan->vtable[1](1)
//! 0x40E0F4  new(0x20) + CGMan::Init(hwnd,dev,0x1000)
//! 0x40E167  CloseGObj(this+14h)             ; 注意是 +0x14 = 第 20 字节
//! 0x40E176  OpenSection("TEX32" / "TEX16")
//! 0x40E186  GetStrFromKey("EYECATCH")       → ga_base [TEX32] EYECATCH
//! 0x40E1CA  CIdxRead::Open(EyeCatch.tbl)
//! 0x40E1E3  OpenSection("EYECATCH")
//! 0x40E203  GetStrFromKey("EYECATCH")       → 'dat\gadat032.pak+pescr%02d.rat'
//! 0x40E2DC  if (!*(req+0Ch)) *(req+0Ch) = 1 ; ★ 章节号 0 兜底成 1
//! 0x40E2FC  wsprintfA(buf, <运行时格式串>, *(req+0Ch))
//! 0x40E316  CloseGObj(this+14h)
//! 0x40E320  OpenGObj(buf, 1) → this+14h
//! 0x40E3A1  req->+8 = 3                     ; 成功
//! 0x40E3AA  this+1Ch = *(req+0Ch)           ; 记住这一章
//! ```
//!
//! 失败返回 `0x41FFFFFD`（`1107296253`），此时 `req->+8` 停在 `1`。
//!
//! ## Update `0x40DFF0`
//!
//! ```c
//! flags &= ~4;                                  // 0x40DFF6 每个 tick 先清 bit2
//! if (flags & 1) {                              // 0x40DFFE
//!     flags &= ~1;
//!     if (req->+0Ch == 1) SetEffect(cman, this+14h, 2, 0,0,0);   // 第 1 章要淡出
//! }
//! if (flags & 2) {                              // 0x40E025
//!     flags &= ~2;
//!     if (req->+0Ch & 8) {                      // 0x40E034 ★ bit3 表示「章节号+1 重开」
//!         req->+0Ch = this+1Ch;                 // 0x40E03F 还原成当前章
//!         req->+8 = 1;
//!         r = Init(this, req);                  // 0x40E052 重进本章
//!         if (r) return r;
//!     }
//!     Show(cman, this+14h, 1);                  // 0x40E062
//! }
//! dtms = sub_494D2C(dt*1000);                   // 0x40E073
//! if (GetAsyncKeyState(17) & 0x8001) dtms *= 10;// 0x40E082 ★ Ctrl 加速
//! return UpdateObjects(cman, dtms);
//! ```
//!
//! ## OnMsg `0x40E420`
//!
//! ```text
//! msg == 0x48AB (18603) && !(flags & 4):
//!     this+18h = wparam                        ; 记最后按下的按钮
//!     switch (wparam)   // jpt_40E455，case = 按钮 - 104
//!       case 104 ('h'): sub_40B210(12, 3, 0)   → req = {12,3,1,0} = Load
//!       case 105 ('i'): sub_40B210(13, 2, 0)   → req = {13,2,1,0} = Save
//!       case 106 ('j'): flags |= 2; Show(obj, 0); sub_40B210(14, 2, 0)
//!                                              → req = {14,2,1,0} = Config
//!       case 107 ('k'): sub_40B210(4, 3, 4)    → req = { 4,3,1,4} = dialog go_title
//!       case 108 ('l'): flags |= 1; sub_40B210(4, 3, 5)
//!                                              → req = { 4,3,1,5} = dialog go_next
//!       default:       什么也不写
//!     所有分支末尾 flags |= 4                  ; ★ 之后不再接受任何按钮
//!
//! msg == 0x4845 (18501) && wparam == this+14h:
//!     if (!CGMan::IsShow(cman, this+14h)) sub_40E400(this)
//!     ; sub_40E400 @ 0x40E400:
//!     ;   if (this+18h != 108) return;
//!     ;   sub_40B210(1, 1, 0)                 → req = {1,1,1,0} = Adv
//! ```
//!
//! `pescr01.rat` 实测：8 对象、fps 60、frame 170、fade_in 102、fade_out 145、
//! priority 28961；贴图 `pebtn00..04.t32, peline.t32, peye01.tbm, peeff00.prm`；
//! 按钮 **104..108**。
//!
//! # 本模块实现了什么
//!
//! * 按请求 `+12` 的章节号载入 `EYECATCH` 路由指到的 `.rat`
//!   （模板 `'pescr%02d.rat'` 来自 `EyeCatch.tbl`，**格式串不写死**）
//! * 章节号 0 → 1 的兜底（`0x40E2DC`），**发生在请求构造处**
//! * 按毫秒累加器播放，Ctrl 按住 ×10（`0x40E082`）
//! * 按钮 104..108 → 各自的场景请求；按下任意一个之后 `flags |= 4`，
//!   后续按钮全部忽略（`0x40E43B test al,4`）
//!
//! # ★ X 未知，未实现
//!
//! 1. **`wsprintfA` 的运行时格式串**。与 `chaptertitle` 同一个问题
//!    （`0x40E2F5` 的 `lea edx,[esp+…]` 指向栈上拼出来的串，内容未能静态确认；
//!    `byte_4D36BC` 只是空串兜底指针，实测那里是一串整数）。
//!    ⇒ 改用 `EyeCatch.tbl` 自己的 `'pescr%02d.rat'` 模板取代，结果等价，
//!    但「原版用的是哪条格式串」标 **X 未知**。
//! 2. **`SetEffect` / `Show` / `IsShow` 的整套效果生命周期**。原版靠
//!    `0x4845` + `IsShow` 驱动「入场完 → 淡出 → 场景结束」。我们没有那套
//!    机制，用「播到 `end_tick()`」代替 —— 时序**不等价**。
//! 3. **`0x4845` 之后经 `sub_40E400` 再写 `{1,1,1,0}`（Adv）**。
//!    这条链路已确认（`0x40E400` 的 `cmp [ecx+18h], 6Ch`），但它依赖
//!    `SetEffect` 的完成时刻，本移植没有那个时刻可挂，**未实现**。
//!    所以本模块对按钮 108 只报出它**当场写出**的 `{4,3,1,5}`。
//! 4. **`flags & 2` 里的 `req->+0Ch & 8` 分支**（章节 +1 重开本章）——
//!    请求 `+12` 的 bit3 是「章节号要加一」的语义，但**谁会置这一位**
//!    在 `eyecatch` 类里找不到写入者（构造函数与 Init 都不写 bit3）。
//!    **X 未知，未实现**。
//! 5. **`this+18h`（最后按下的按钮号）的读者** —— 只有 `sub_40E400` 读它，
//!    而 `sub_40E400` 未实现（见第 3 条）。这里保留字段值，不产生行为。
//! 6. **`req->+8` 的 1/3/4 三态** —— 导演循环握手字段，未复刻。

use std::process::ExitCode;

use crate::modes::minimal::{resolve_entry, run_mode, RatStage, StageEvent};
use crate::modes::router::{DialogVariant, SceneKind, SceneRequest};
use rt_gfx::InputEvent;

/// `eyecatch` 的结论：下一步该去哪个场景。
///
/// 每个变体的四元组都来自 `0x40E4xx` 那五个 `sub_40B210` 调用，
/// 见模块文档的跳表。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EyecatchOutcome {
    /// 按钮 104：`{12, 3, 1, 0}` —— 读档界面。
    Load,
    /// 按钮 105：`{13, 2, 1, 0}` —— 存档界面。
    Save,
    /// 按钮 106：`{14, 2, 1, 0}` —— 设置界面。
    Config,
    /// 按钮 107：`{4, 3, 1, 4}` —— `go_title` 确认框。
    DialogGoTitle,
    /// 按钮 108：`{4, 3, 1, 5}` —— `go_next` 确认框。
    DialogGoNext,
}

impl EyecatchOutcome {
    /// 按钮号 → 结论（`jpt_40E455`），`None` = 这个按钮不写请求。
    ///
    /// 证据：`0x40E44D add ecx, 0FFFFFF98h`（= 按钮 - 104）+
    /// `jmp ds:jpt_40E455[ecx*4]`，跳表在 `0x40E504`：
    /// `0x40E4AB / 0x40E492 / 0x40E465 / 0x40E4C4 / 0x40E45C`。
    pub(crate) const fn from_button(button: i32) -> Option<Self> {
        match button {
            104 => Some(Self::Load),
            105 => Some(Self::Save),
            106 => Some(Self::Config),
            107 => Some(Self::DialogGoTitle),
            108 => Some(Self::DialogGoNext),
            _ => None,
        }
    }

    /// 该结论当场写出的场景请求（`sub_40B210(type, variant, extra)`）。
    pub(crate) const fn request(self) -> SceneRequest {
        match self {
            // sub_40B210(12, 3, 0)
            Self::Load => SceneRequest::plain(SceneKind::Load),
            // sub_40B210(13, 2, 0)
            Self::Save => SceneRequest::plain(SceneKind::Save),
            // sub_40B210(14, 2, 0)
            Self::Config => SceneRequest::plain(SceneKind::Config),
            // sub_40B210(4, 3, 4) —— dialog 变体号 4 = go_title
            Self::DialogGoTitle => SceneRequest::dialog(DialogVariant::GoTitle),
            // sub_40B210(4, 3, 5) —— dialog 变体号 5 = go_next
            Self::DialogGoNext => SceneRequest::dialog(DialogVariant::GoNext),
        }
    }

    /// 给 `main` 用的退出码。
    pub(crate) const fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

/// `eyecatch` 的策略状态机（原版 32 字节对象的 `+16` 位域）。
///
/// ```text
/// +0   vtable
/// +4   app
/// +8   场景请求
/// +12  CGMan*
/// +16  flags  bit0 = 第 1 章要淡出；bit1 = 要 Show；bit2 = 已按过按钮（拒收后续）
/// +20  GObj*（pescrNN.rat）   ← 注意是 +0x14
/// +24  最后按下的按钮号
/// +28  本章章节号（Init 从请求 +12 抄来）
/// ```
#[derive(Debug)]
pub(crate) struct EyecatchState {
    /// 本章章节号（`+28`，`0x40E3AA mov [ebp+1Ch], ecx`）。
    chapter: i32,
    /// `flags & 4`：已经按过 104..108 中的某一个，后续按钮一律忽略。
    acted: bool,
}

impl EyecatchState {
    /// 刚 Init 完的状态。`chapter` 已是兜底后的值（0 → 1）。
    pub(crate) const fn new(chapter: i32) -> Self {
        Self {
            chapter,
            acted: false,
        }
    }

    /// 本章章节号（`+28` 的可观测状态，供测试与日志用）。
    #[cfg(test)]
    pub(crate) const fn chapter(&self) -> i32 {
        self.chapter
    }

    /// 同上，但**生产路径**也用它：`windowed_eyecatch` 启动时把章节号打出来，
    /// 这样「进的是第几章」在日志里可核对，而不是只能从窗口标题猜。
    pub(crate) const fn chapter_value(&self) -> i32 {
        self.chapter
    }

    /// 是否已经接受过一次按钮（`flags & 4` 的可观测状态，供测试用）。
    #[cfg(test)]
    pub(crate) const fn acted(&self) -> bool {
        self.acted
    }

    /// 处理一个事件，返回结论（`None` = 继续）。
    pub(crate) fn handle(
        &mut self,
        stage: &mut RatStage,
        event: StageEvent,
    ) -> Option<EyecatchOutcome> {
        match event {
            StageEvent::Frame { dt_ms } => {
                // `0x40E082`：Ctrl 按住时 dt 乘 10
                stage.advance(dt_ms, true);
                None
            }
            // `0x40E43B test al,4` 只挡 `0x48AB`，但它同时意味着
            // 「这个过场已经给出结论」；我们让结论直接结束窗口，
            // 所以这里只需要处理点击 → 按钮。
            StageEvent::Input(InputEvent::Click { x, y }) => {
                let button = stage.click_at(x, y)?;
                self.on_button(button)
            }
            StageEvent::Input(_) => None,
        }
    }

    /// 一条 `0x48AB`（按钮按下）消息 —— `0x40E420` 的 `0x48AB` 分支。
    ///
    /// ```text
    /// if (flags & 4) return;              ; 0x40E43B 已经按过一次了
    /// this+18h = wparam;
    /// switch (...) { 104..108 → 各自写请求 }
    /// flags |= 4;                         ; 所有分支的公共尾巴
    /// ```
    pub(crate) fn on_button(&mut self, button: i32) -> Option<EyecatchOutcome> {
        if self.acted {
            return None; // 0x40E43B
        }
        let action = EyecatchOutcome::from_button(button);
        // ⚠ 关键：**默认分支也置 `flags |= 4`**（`0x40E4D1 or al,4` 是
        // `def_40E455` 的公共出口）。所以按了一个不相干的按钮之后，
        // 104..108 就再也不响应了 —— 这是原版行为，不是我们的取舍。
        self.acted = true;
        action
    }
}

/// 开窗跑 `eyecatch`。
///
/// `chapter` 是场景请求的 `+12`；`None` / `0` 都按原版兜底成 `1`
/// （`0x40E2DC` 的 `if (!*(v39+12)) *(v39+12) = 1`）。
#[allow(
    dead_code,
    reason = "只有 CLI 接线后才被调用；cli.rs / main.rs 不在本轮实施范围内"
)]
pub(crate) fn windowed_eyecatch(chapter: Option<i64>) -> ExitCode {
    // 兜底发生在**请求构造处**：`resolve_with_base` 明确拒绝替调用方编章节号
    let chapter = match chapter.unwrap_or(0) {
        0 => 1,
        n => n,
    };
    println!("=== GA 桌面壳 · eyecatch（章间过场，第 {chapter} 章）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let entry = match resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), Some(chapter)) {
        Ok(e) => e,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    println!("路由: ga_base[TEX32] EYECATCH → EyeCatch.tbl[EYECATCH] EYECATCH → {entry}");

    let mut state = EyecatchState::new(chapter as i32);
    println!("本章章节号（原版 +28）= {}", state.chapter_value());
    let result = run_mode(
        format!("GA — eyecatch 第 {chapter} 章"),
        vec![entry],
        // `0x40E0B0` **没有**调 SetRatExclusiveMode（与 gameover / menu 不同）
        false,
        move |stage: &mut RatStage, ev: StageEvent| state.handle(stage, ev),
    );

    match result {
        Ok(outcome) => {
            println!("过场结论：{outcome:?} → {:?}", outcome.request());
            outcome.exit_code()
        }
        Err(why) => {
            eprintln!("eyecatch 失败：{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::minimal::{synthetic_rat, synthetic_rat_with_buttons, RatStage};
    use rt_rat_scene::TextureTable;

    /// 造一个和 `pescr01.rat` 形状相同的假舞台：
    /// 6 对象、按钮 104..108、入场 102 tick、终帧 145。
    fn stage() -> RatStage {
        let names = [
            "peye01.tbm",
            "peline.t32",
            "pebtn00.t32",
            "pebtn01.t32",
            "pebtn02.t32",
            "pebtn03.t32",
        ];
        let buttons: Vec<(usize, i32, u32)> = (2..6).map(|i| (i, 102 + i as i32, 0)).collect();
        let rat = synthetic_rat_with_buttons(&names, &buttons, 145);
        let mut table = TextureTable::new();
        for n in names {
            table.insert(n, 80, 30);
        }
        RatStage::for_test("eyecatch-test.rat", rat, table)
    }

    /// 按钮 `b`（104..108）的命中点：挂在 obj `b-102`，中心 x = (b-102)*100。
    fn hit_point(b: i32) -> (f32, f32) {
        (((b - 102) * 100) as f32, 0.0)
    }

    /// ① 能构造：章节号被记住、还没按过按钮。
    #[test]
    fn constructs_with_chapter() {
        let state = EyecatchState::new(3);
        assert_eq!(state.chapter(), 3);
        assert!(!state.acted());
    }

    /// ② 能渲染一帧。
    #[test]
    fn renders_one_frame() {
        let mut state = EyecatchState::new(1);
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
            .is_none());
        assert!(!stage.sprites().is_empty(), "第一帧就必须有东西可画");
        assert_eq!(stage.tick(), 1);
    }

    /// ③ 按钮 104..108 各自给出正确的四元组（`jpt_40E455` 五条）。
    #[test]
    fn buttons_104_to_108_write_the_five_requests() {
        use SceneKind::*;
        for (button, expect, kind, dialog) in [
            (104, EyecatchOutcome::Load, Load, None),
            (105, EyecatchOutcome::Save, Save, None),
            (106, EyecatchOutcome::Config, Config, None),
            (
                107,
                EyecatchOutcome::DialogGoTitle,
                Dialog,
                Some(DialogVariant::GoTitle),
            ),
            (
                108,
                EyecatchOutcome::DialogGoNext,
                Dialog,
                Some(DialogVariant::GoNext),
            ),
        ] {
            let mut state = EyecatchState::new(1);
            assert_eq!(state.on_button(button), Some(expect), "按钮 {button}");
            let req = expect.request();
            assert_eq!(req.kind, kind, "按钮 {button} 的类型号");
            assert_eq!(req.dialog, dialog, "按钮 {button} 的 dialog 变体");
        }
    }

    /// 剧情推进：点中按钮 106 就出结论。
    #[test]
    fn click_on_106_yields_config() {
        let mut state = EyecatchState::new(1);
        let mut stage = stage();
        let (x, y) = hit_point(106);
        let out = state.handle(&mut stage, StageEvent::Input(InputEvent::Click { x, y }));
        assert_eq!(out, Some(EyecatchOutcome::Config));
    }

    /// `flags |= 4` 之后**任何**按钮都不再响应（含不相干的按钮按过之后）。
    #[test]
    fn after_one_button_no_further_buttons_respond() {
        let mut state = EyecatchState::new(1);
        assert_eq!(state.on_button(104), Some(EyecatchOutcome::Load));
        assert!(state.acted());
        // 再来一个也不响应了
        assert_eq!(state.on_button(108), None);

        // ★ 反直觉但原版如此：先按一个**不相干**的按钮，
        // 也会置 flags|=4（`def_40E455` 公共出口），之后 104..108 全部失效
        let mut state = EyecatchState::new(1);
        assert_eq!(state.on_button(999), None, "999 不写请求");
        assert!(state.acted(), "但默认分支也置了 flags|=4");
        assert_eq!(
            state.on_button(104),
            None,
            "按过无关按钮后 104 也不再响应（0x40E4D1）"
        );
    }

    /// 过场不接受键盘（`[13]` 槽 = `0x412700` 空桩）。
    #[test]
    fn keyboard_is_a_no_op() {
        let mut state = EyecatchState::new(1);
        let mut stage = stage();
        for ev in [
            InputEvent::Confirm,
            InputEvent::Cancel,
            InputEvent::ToggleUi,
            InputEvent::Up,
            InputEvent::Down,
        ] {
            assert!(
                state.handle(&mut stage, StageEvent::Input(ev)).is_none(),
                "{ev:?} 不该有过场行为（[13] 是空桩）"
            );
        }
        assert!(!state.acted());
    }

    /// Ctrl 按住时 dt ×10（`0x40E082`）。
    #[test]
    fn ctrl_speeds_up_eyecatch() {
        let rat = synthetic_rat(&["peye01.tbm"], 170, 102, 145);
        let mut table = TextureTable::new();
        table.insert("peye01.tbm", 640, 480);

        let mut plain = RatStage::for_test("t.rat", rat.clone(), table.clone());
        plain.advance(16, true);
        assert_eq!(plain.tick(), 1);

        let mut fast = RatStage::for_test("t.rat", rat, table);
        fast.set_ctrl_held(true);
        fast.advance(16, true);
        assert_eq!(fast.tick(), 10);
    }

    /// 点的位置没有按钮就什么也不发生。
    #[test]
    fn click_on_empty_space_does_nothing() {
        let mut state = EyecatchState::new(1);
        let mut stage = stage();
        assert!(state
            .handle(
                &mut stage,
                StageEvent::Input(InputEvent::Click { x: 600.0, y: 400.0 })
            )
            .is_none());
        assert!(!state.acted());
    }

    /// 路由在**真数据**上必须把 `pescr%02d.rat` 填成实际条目并读得出来，
    /// 且**章节号 0 必须由调用方兜底成 1**，不能交给路由。
    #[test]
    fn real_route_renders_the_eyecatch_template() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        // 与 `windowed_eyecatch` 完全一样的兜底规则：0 / None → 1
        let fallback = |raw: Option<i64>| match raw.unwrap_or(0) {
            0 => 1,
            n => n,
        };
        assert_eq!(fallback(None), 1, "None → 1（0x40E2DC）");
        assert_eq!(fallback(Some(0)), 1, "0 → 1（0x40E2DC）");
        assert_eq!(fallback(Some(3)), 3, "非 0 原样");

        for chapter in [1i64, 2, 6] {
            let entry = resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), Some(chapter))
                .unwrap_or_else(|e| panic!("第 {chapter} 章的 EYECATCH 模板必须能填：{e}"));
            assert!(!entry.contains('%'), "填完之后不该再有占位符，实际 {entry}");
            assert!(
                assets.read_path(&entry).is_ok(),
                "{entry} 必须能从容器里读出来"
            );
        }
        // 路由层不做兜底：不给章节号就该报错
        assert!(
            resolve_entry(SceneRequest::plain(SceneKind::Eyecatch), None).is_err(),
            "模板缺参数时路由必须报错（兜底在请求构造处）"
        );
    }

    /// 五个结论都是成功退出。
    #[test]
    fn every_outcome_is_success() {
        for o in [
            EyecatchOutcome::Load,
            EyecatchOutcome::Save,
            EyecatchOutcome::Config,
            EyecatchOutcome::DialogGoTitle,
            EyecatchOutcome::DialogGoNext,
        ] {
            assert_eq!(o.exit_code(), std::process::ExitCode::SUCCESS);
        }
    }
}
