//! `menu`（场景类型 16）：游戏中的暂停菜单。
//!
//! # 原版行为（逐条有地址）
//!
//! | 项 | 证据 |
//! |---|---|
//! | 类型号 16 / case 15 / 对象 28 B | `sub_405C70` 的 `push 1Ch` + `call 0x412740` |
//! | 构造函数 `0x412740` | 装 vtable `0x4D3E84` + 清 `+0C/+10/+14`，`+18 = -1` |
//! | `[1]` Init `0x412840` | 见下 |
//! | `[3]` Update `0x4127F0` | **与 gameover 是同一个函数**：`sub_494D2C`；Ctrl 按住 ×10 |
//! | `[13]` OnKeyDown `0x412D20` | Esc：`if (!(flags&0x2000000)) flags|=0x2000000; SetEffect(obj,2,…)` |
//! | `[16]` OnLButtonDown | `0x4126F0`（`ret`）= 空桩，**点坐标不进状态机** |
//! | `[26]` OnMsg `0x412D60` | 见下 |
//!
//! ## Init `0x412840`（关键新证据：请求 `+12` 是**按钮可用位掩码**）
//!
//! ```text
//! 0x412867  req->+8 = 1
//! 0x41286E  this+10h = 0                       ; flags 清零
//! 0x412878  old CGMan->vtable[1](1)            ; 销毁旧 CGMan
//! 0x412882  new(0x20) + CGMan::Init(hwnd,dev,0x1000)
//! 0x4128EE  OpenSection("TEX32" / "TEX16")
//! 0x412926  GetStrFromKey("MENU")              → ga_base [TEX32] MENU
//!                                                 = 'dat\gadat000.pak+Menu.tbl'
//! 0x4129BF  CIdxRead::Open(Menu.tbl)
//! 0x4129D8  OpenSection("MENU")
//! 0x4129FD  GetStrFromKey("MENU")              → Menu.tbl [MENU] MENU
//!                                                 = 'dat\gadat032.pak+pqscr00.rat'
//! 0x412ABD  OpenGObj(pqscr00.rat, 1)      → this+14h
//! 0x412AFC  SetRatExclusiveMode(cman, obj, 1)
//! 0x412B0C  flags |= req->+0Ch & 7             ; ★ +0Ch = 三个按钮的可用位
//! 0x412B29  EnableRatButton(cman, obj, 92, flags & 1)         ; bit0 → 92
//! 0x412B3D  EnableRatButton(cman, obj, 91, (flags>>1) & 1)    ; bit1 → 91
//! 0x412B52  EnableRatButton(cman, obj, 93, (flags>>2) & 1)    ; bit2 → 93
//! 0x412B58  req->+8 = 3
//! ```
//!
//! 失败返回 `0xF1FF0000`；`OpenGObj` 失败则只把 `req->+8` 留在 `1`。
//!
//! ⇒ 请求四元组是 `{16, 3, 1, 掩码}`：`[3]` 不是 dialog 号，而是
//! **91/92/93 三个按钮的可用位**（bit1→91、bit0→92、bit2→93）。
//!
//! ## OnMsg `0x412D60`
//!
//! ```text
//! msg == 0x4845 && wparam == this+14h:
//!     if (CGMan::IsShow(cman, obj)) return;          ; 入场/其它效果，不管
//!     if (flags & 0x1000000) {                        ; 有挂起的按钮动作
//!         flags &= ~0x1000000;
//!         sub_412C00(this);                           ; ★ 这时才真正写请求
//!     } else {
//!         req->+8 = 5; req->+0Ch = 0;                 ; 退场 ⇒ 回 ADV
//!     }
//! msg == 0x48AB (18603):
//!     this+18h = wparam;                              ; 记最后按下的按钮
//!     if (wparam < 91) return;
//!     if (wparam <= 94) flags |= 0x1000000;           ; 91..94 置挂起位
//!     else if (wparam != 95) return;
//!     CGMan::SetEffect(cman, this+14h, 2, 0,0,0);     ; 放淡出
//! ```
//!
//! ## 按钮动作 `sub_412C00`（跳表 `jpt_412C2F`，`case = 按钮 - 91`）
//!
//! | 按钮 | 字符 | `case` | 写出的请求四元组 | 含义 |
//! |---:|---|---:|---|---|
//! | 91 | `'['` | 0 | `{12, 3, 1, 0}` | Load（读档）|
//! | 92 | `'\'` | 1 | `{13, 3, 1, 0}` | Save（存档）|
//! | 93 | `']'` | 2 | `{14, 2, 1, 1}` | Config（设置）|
//! | 94 | `'^'` | 3 | `{ 4, 3, 1, 4}` | Dialog `go_title`（回标题确认）|
//! | 95 | `'_'` | 默认 | **不写请求** | 只退场 ⇒ 回 ADV（`req->+8=5`）|
//!
//! 91/92/93/94 写完请求后还 `SetEffect(cman, obj, 1, 0,0,0)`（0x101 = 挂起父场景）。
//!
//! `pqscr00.rat` 实测：7 对象、fps 60、frame 25、fade_in 11、fade_out 23、
//! priority 57601；贴图 `pqbase.t32, pqbtn00..04.t32, pqeff00.prm`；
//! 按钮 91..95。
//!
//! # 本模块实现了什么
//!
//! * 载入 `MENU` 路由指到的 `.rat`（表链：`ga_base[TEX32] MENU` → `Menu.tbl[MENU] MENU`）
//! * `SetRatExclusiveMode(1)`（`0x412AFC` 确实调了）
//! * 按请求 `+12` 的 3 个位开关 91/92/93（`0x412B0C..0x412B52`）
//! * 播放入场 → 接受 91..95 → 退场 → 给出**目标场景**
//!
//! # ★ X 未知，未实现
//!
//! 1. **`CGMan` 的「挂起父场景 + 返回时重放 `SetEffect(1)`」** 这套栈机制
//!    （`= 1` 的 effect，`docs/97`）—— 我们没有那层栈。菜单结束时
//!    只把目标场景**报给调用方**，由调用方决定怎么切换。原版是把 ADV
//!    压栈后返回，两边时序**不等价**。
//! 2. **`req->+8` 的 1/3/4/5 四态** —— 导演循环的握手字段，未复刻。
//! 3. **`this+18h`（最后按下的按钮号）** —— 只在 `OnMsg` 里写、没有人读
//!    （全局搜 `+18h` 的读者只在这个类里），语义 **X 未知**，不复刻。
//! 4. **`0x4845` 的入场分支**（`IsShow` 为真时什么都不做）—— 我们用
//!    `fade_in` tick 当「入场完」，见 [`crate::modes::minimal`]。

use std::process::ExitCode;

use crate::modes::minimal::{resolve_entry, run_mode, RatStage, StageEvent};
use crate::modes::router::{DialogVariant, SceneKind, SceneRequest};
use rt_gfx::InputEvent;

/// `menu` 的结论：下一步该去哪个场景。
///
/// 对应 `sub_412C00` 写进 `app+796` 的那几种四元组，以及
/// `req->+8 = 5`（回 ADV）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuOutcome {
    /// 按钮 91 / 四元组 `{12,3,1,0}` —— 读档界面。
    Load,
    /// 按钮 92 / 四元组 `{13,3,1,0}` —— 存档界面。
    Save,
    /// 按钮 93 / 四元组 `{14,2,1,1}` —— 设置界面。
    Config,
    /// 按钮 94 / 四元组 `{4,3,1,4}` —— `go_title` 确认框。
    DialogGoTitle,
    /// 按钮 95 / Esc / `req->+8 = 5` —— 关掉菜单、回 ADV。
    BackToAdv,
}

impl MenuOutcome {
    /// 按钮号 → 结论（`sub_412C00` 的跳表），`None` = 这个按钮不产生请求。
    ///
    /// 证据：`jpt_412C2F` 的 4 个 `case` + 默认分支
    /// （`0x412D0C` 起 4 个 dword：`0x412C3D / 0x412C36 / 0x412C67 / 0x412CC7`）。
    pub(crate) const fn from_button(button: i32) -> Option<Self> {
        match button {
            91 => Some(Self::Load),
            92 => Some(Self::Save),
            93 => Some(Self::Config),
            94 => Some(Self::DialogGoTitle),
            // 95 走默认分支：不写四元组，只让 `req->+8 = 5`
            95 => Some(Self::BackToAdv),
            _ => None,
        }
    }

    /// 该结论对应的场景请求（`BackToAdv` 不属于本模块能表达的类型）。
    pub(crate) const fn request(self) -> Option<SceneRequest> {
        match self {
            Self::Load => Some(SceneRequest::plain(SceneKind::Load)),
            Self::Save => Some(SceneRequest::plain(SceneKind::Save)),
            Self::Config => Some(SceneRequest::plain(SceneKind::Config)),
            Self::DialogGoTitle => Some(SceneRequest::dialog(DialogVariant::GoTitle)),
            Self::BackToAdv => None,
        }
    }

    /// 给 `main` 用的退出码。
    pub(crate) const fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

/// 请求 `+12`（`this+10h` 的 bit0..2）→ 三个按钮的可用位。
///
/// | 位 | 按钮 | 屏幕上的位置 |
/// |---:|---:|---|
/// | bit0 | 92 | `pqbtn01.t32` |
/// | bit1 | 91 | `pqbtn00.t32` |
/// | bit2 | 93 | `pqbtn02.t32` |
///
/// 91 / 92 / 93 都受控，94 / 95 恒可用（`Init` 只对这三个调了
/// `EnableRatButton`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct MenuAvailability {
    /// 原始三位掩码（请求 `+12` 的低 3 位）。
    mask: u8,
}

impl MenuAvailability {
    /// 全部按钮可用（三位全 1）。测试用；生产值来自请求 `+12`。
    #[cfg(test)]
    pub(crate) const ALL: Self = Self { mask: 0b111 };

    /// 全部受控按钮禁用（只剩 94 / 95 能点）。测试用。
    #[cfg(test)]
    pub(crate) const NONE: Self = Self { mask: 0b000 };

    /// 从请求 `+12` 取低 3 位（`0x412B0F and eax, 7`）。
    ///
    /// 这是「引擎裸整数 → 按钮可用位」的唯一入口，生产调用点在
    /// `cli.rs` 把请求交给 [`windowed_menu`] 的那一侧 —— 那一侧不在本轮
    /// 实施范围内，所以暂时只有测试在调。
    #[allow(
        dead_code,
        reason = "生产调用点在 cli.rs 解析场景请求之后；cli.rs/main.rs 不在本轮实施范围"
    )]
    pub(crate) const fn from_request_field(raw: i32) -> Self {
        Self {
            mask: (raw as u8) & 0b111,
        }
    }

    /// 这个按钮当前是否可用。
    pub(crate) const fn allows(self, button: i32) -> bool {
        match button {
            // `0x412B1F..0x412B29`：92 ← bit0
            92 => self.mask & 0b001 != 0,
            // `0x412B31..0x412B3D`：91 ← bit1
            91 => self.mask & 0b010 != 0,
            // `0x412B45..0x412B52`：93 ← bit2
            93 => self.mask & 0b100 != 0,
            // 94 / 95 从未被 EnableRatButton 碰过 ⇒ 恒可用
            _ => true,
        }
    }

    /// 三个受控按钮的 `(buttonID, enabled)`，按原版 `EnableRatButton` 的调用顺序。
    pub(crate) const fn switches(self) -> [(i32, bool); 3] {
        [
            (92, self.mask & 0b001 != 0),
            (91, self.mask & 0b010 != 0),
            (93, self.mask & 0b100 != 0),
        ]
    }
}

/// `menu` 的策略状态机（原版 28 字节对象的 `+16` 位域）。
///
/// ```text
/// +0   vtable
/// +4   app
/// +8   场景请求
/// +12  CGMan*
/// +16  flags  bit0..2 = 按钮可用位；bit24 = 有挂起的按钮动作；bit25 = Esc 已按下
/// +20  GObj*（pqscr00.rat）
/// +24  最后按下的按钮号（语义未知，不复刻）
/// ```
#[derive(Debug)]
pub(crate) struct MenuState {
    availability: MenuAvailability,
    /// `flags & 0x1000000`：91..94 的动作已选定，等退场放完才写请求（`0x412D91`）。
    pending: Option<MenuOutcome>,
    /// `flags & 0x2000000`：Esc 已按下（`0x412D31`）。与 `pending` 是两个独立的位。
    escape_pressed: bool,
    /// 已请求「关掉菜单」（Esc 或按钮 95）—— 但它**不写四元组**，
    /// 靠退场后 `pending` 为空这条默认路径落成 `req->+8 = 5`。
    close_requested: bool,
}

impl MenuState {
    /// 刚 Init 完的状态。`availability` 来自请求 `+12`。
    pub(crate) const fn new(availability: MenuAvailability) -> Self {
        Self {
            availability,
            pending: None,
            escape_pressed: false,
            close_requested: false,
        }
    }

    /// 当前按钮可用位（供测试与日志用的可观测状态）。
    #[cfg(test)]
    pub(crate) const fn availability(&self) -> MenuAvailability {
        self.availability
    }

    /// `0x412B0C..0x412B52`：把可用位真正写到按钮管理器上。
    pub(crate) fn apply_availability(&self, stage: &mut RatStage) {
        for (button, enabled) in self.availability.switches() {
            stage.enable_button(button, enabled);
        }
    }

    /// 是否已选定一个按钮动作、正在等退场（`flags & 0x1000000` 的可观测状态）。
    #[cfg(test)]
    pub(crate) const fn pending(&self) -> Option<MenuOutcome> {
        self.pending
    }

    /// 处理一个事件，返回结论（`None` = 继续）。
    pub(crate) fn handle(
        &mut self,
        stage: &mut RatStage,
        event: StageEvent,
    ) -> Option<MenuOutcome> {
        match event {
            StageEvent::Frame { dt_ms } => {
                // `0x4127F0`：与 gameover 完全相同的 Update，Ctrl 按住 ×10
                stage.advance(dt_ms, true);
                // 原版靠 `0x4845` + `!IsShow` 判「退场放完」；我们用播到终帧
                if stage.tick() < stage.end_tick() {
                    return None;
                }
                // `flags & 0x1000000` 有挂起动作 ⇒ 现在才写请求（`sub_412C00`）
                if let Some(action) = self.pending.take() {
                    return Some(action);
                }
                // 否则就是 `req->+8 = 5`：退场完毕，回 ADV
                if self.escape_pressed || self.leaving_requested() {
                    return Some(MenuOutcome::BackToAdv);
                }
                None
            }
            StageEvent::Input(event) => {
                match event {
                    // `0x412D20`：Esc 只认 0x1B，且已有 bit25 时不重复放效果
                    InputEvent::Cancel => self.escape(),
                    // 只有 `Click` 才走到按钮命中；`menu` 的 OnLButtonDown 是空桩
                    InputEvent::Click { x, y } => {
                        if let Some(button) = stage.click_at(x, y) {
                            return self.on_button(button);
                        }
                    }
                    _ => {}
                }
                None
            }
        }
    }

    /// `0x412D20`：Esc 按下。
    ///
    /// 注意它**只置 bit25 + 放淡出**，不写任何请求 —— 请求在退场放完
    /// 之后由「没有挂起动作」这条默认路径写出（`req->+8 = 5`）。
    pub(crate) fn escape(&mut self) {
        if self.escape_pressed {
            return; // `0x412D2A test eax, 2000000h` → 已置位就什么都不做
        }
        self.escape_pressed = true;
        self.close_requested = true;
    }

    /// 是否已经请求退场（Esc 或某个按钮）。
    const fn leaving_requested(&self) -> bool {
        self.close_requested
    }

    /// 一条 `0x48AB`（按钮按下）消息 —— `0x412D60` 的前半段。
    ///
    /// ```text
    /// if (button < 91) return;              ; 0x412D81 jb
    /// if (button <= 94) flags |= 0x1000000; ; 0x412D86/0x412D91
    /// else if (button != 95) return;        ; 0x412D88/0x412D8B
    /// SetEffect(obj, 2);                    ; 0x412D98..0x412DA7
    /// ```
    pub(crate) fn on_button(&mut self, button: i32) -> Option<MenuOutcome> {
        let Some(action) = MenuOutcome::from_button(button) else {
            return None; // 91..95 之外：`0x412D7B..0x412DFB`
        };
        // 按钮被禁用时点不到 —— 原版靠 `EnableRatButton` 让
        // `PtCanClick` 命中不到它，我们额外再挡一层（`availability`）
        if !self.availability.allows(button) {
            return None;
        }
        if button == 95 {
            // 95 走跳表默认分支：**不写四元组**，只放淡出 ⇒ 退场后回 ADV
            self.close_requested = true;
        } else {
            // 91..94：`0x412D91 or [esi+10h], 1000000h` 置挂起位
            self.pending = Some(action);
        }
        None
    }
}

/// 开窗跑 `menu`。
///
/// `availability` 来自上层场景请求的 `+12`（见 [`MenuAvailability`]）。
#[allow(
    dead_code,
    reason = "只有 CLI 接线后才被调用；cli.rs / main.rs 不在本轮实施范围内"
)]
pub(crate) fn windowed_menu(availability: MenuAvailability) -> ExitCode {
    println!(
        "=== GA 桌面壳 · menu（暂停菜单，可用位 {:03b}）===",
        availability.mask
    );
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let entry = match resolve_entry(SceneRequest::plain(SceneKind::Menu), None) {
        Ok(e) => e,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    println!("路由: ga_base[TEX32] MENU → Menu.tbl[MENU] MENU → {entry}");

    let mut state = MenuState::new(availability);
    let result = run_mode(
        "GA — menu".to_owned(),
        vec![entry],
        // `0x412AFC` 调了 SetRatExclusiveMode(cman, obj, 1)
        true,
        move |stage: &mut RatStage, ev: StageEvent| {
            // 延迟到第一帧才写按钮可用位：`on_ready` 里 stage 刚建好，
            // 这里每帧幂等重放一次正是 `Init` 的效果，代价是 3 次查表
            state.apply_availability(stage);
            state.handle(stage, ev)
        },
    );

    match result {
        Ok(outcome) => {
            println!("菜单结论：{outcome:?}");
            if let Some(req) = outcome.request() {
                println!("下一场景请求：{req:?}");
            }
            outcome.exit_code()
        }
        Err(why) => {
            eprintln!("menu 失败：{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::minimal::{synthetic_rat_with_buttons, RatStage};
    use rt_rat_scene::TextureTable;

    /// 造一个和 `pqscr00.rat` 形状相同的假舞台：
    /// 6 对象、5 个按钮 91..95、8 tick 入场。对象沿横轴相距 100 px。
    fn stage() -> RatStage {
        let names = [
            "pqbase.t32",
            "pqbtn00.t32",
            "pqbtn01.t32",
            "pqbtn02.t32",
            "pqbtn03.t32",
            "pqbtn04.t32",
        ];
        // 按钮 91..95 依次挂在 obj 1..5 上（`pqscr00.rat` 实测就是 91..95）
        let buttons: Vec<(usize, i32, u32)> = (1..6).map(|i| (i, 90 + i as i32, 0)).collect();
        let rat = synthetic_rat_with_buttons(&names, &buttons, 8);
        let mut table = TextureTable::new();
        for n in names {
            table.insert(n, 60, 20);
        }
        RatStage::for_test("menu-test.rat", rat, table)
    }

    /// 按钮 `b`（91..95）的命中点：它在 `stage()` 里挂在 obj `b-90` 上，
    /// 中心 x = (b-90)*100（见 `minimal::synthetic_rat_impl`）。
    fn hit_point(b: i32) -> (f32, f32) {
        (((b - 90) * 100) as f32, 0.0)
    }

    /// ① 能构造：可用位默认全开，没有挂起动作。
    #[test]
    fn constructs_with_no_pending_action() {
        let state = MenuState::new(MenuAvailability::ALL);
        assert_eq!(state.pending(), None);
        assert!(state.availability().allows(91));
        assert!(state.availability().allows(92));
        assert!(state.availability().allows(93));
    }

    /// ② 能渲染一帧。
    #[test]
    fn renders_one_frame() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
            .is_none());
        assert!(!stage.sprites().is_empty(), "第一帧就必须有东西可画");
    }

    /// ③ 按钮 95 能退出（回 ADV）。
    #[test]
    fn button_95_goes_back_to_adv() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        let mut stage = stage();
        assert!(state.on_button(95).is_none(), "95 不立刻出结论，要先退场");
        let mut out = None;
        for _ in 0..500 {
            if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                out = Some(o);
                break;
            }
        }
        assert_eq!(out, Some(MenuOutcome::BackToAdv));
    }

    /// 91..94 各自给出正确的目标场景（`jpt_412C2F` 四条）。
    #[test]
    fn buttons_91_to_94_map_to_the_four_requests() {
        use SceneKind::*;
        let cases = [
            (91, MenuOutcome::Load, "Load"),
            (92, MenuOutcome::Save, "Save"),
            (93, MenuOutcome::Config, "Config"),
            (94, MenuOutcome::DialogGoTitle, "GoTitle dialog"),
        ];
        for (button, action, what) in cases {
            let mut state = MenuState::new(MenuAvailability::ALL);
            let mut stage = stage();
            assert!(state.on_button(button).is_none());
            assert_eq!(state.pending(), Some(action), "{what}");
            let mut out = None;
            for _ in 0..500 {
                if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                    out = Some(o);
                    break;
                }
            }
            assert_eq!(out, Some(action), "{what}");
            // 四个结论各自对应一个可表达的请求
            let req = action.request().expect("91..94 都必须有请求");
            match button {
                91 => assert_eq!(req.kind, Load),
                92 => assert_eq!(req.kind, Save),
                93 => assert_eq!(req.kind, Config),
                94 => {
                    assert_eq!(req.kind, Dialog);
                    assert_eq!(req.dialog, Some(DialogVariant::GoTitle));
                }
                _ => unreachable!(),
            }
        }
    }

    /// 91..95 之外的按钮一律不动（`0x412D81 jb` / `0x412D8B jz`）。
    #[test]
    fn other_buttons_are_ignored() {
        for button in [0, 90, 96, 360] {
            let mut state = MenuState::new(MenuAvailability::ALL);
            assert!(state.on_button(button).is_none());
            assert_eq!(state.pending(), None, "{button} 不该产生挂起动作");
        }
    }

    /// Esc 只置一次位，第二下什么都不做（`0x412D2A test eax,2000000h`）。
    #[test]
    fn escape_is_idempotent() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        assert!(!state.escape_pressed);
        state.escape();
        assert!(state.escape_pressed);
        state.escape();
        assert!(state.escape_pressed, "第二下不该清掉");
    }

    /// Esc 之后退场结束 ⇒ 回 ADV（与按钮 95 同一个出口）。
    #[test]
    fn escape_ends_back_to_adv() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        let mut stage = stage();
        state.escape();
        let mut out = None;
        for _ in 0..500 {
            if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                out = Some(o);
                break;
            }
        }
        assert_eq!(out, Some(MenuOutcome::BackToAdv));
    }

    /// 请求 `+12` 的位 → 按钮映射（`0x412B0F..0x412B52`），且位序是
    /// **bit0→92、bit1→91、bit2→93**（不是顺着的 91/92/93）。
    #[test]
    fn availability_bits_map_to_the_right_buttons() {
        let one = MenuAvailability::from_request_field(0b001);
        assert!(one.allows(92), "bit0 是 92");
        assert!(!one.allows(91), "bit0 不是 91");
        assert!(!one.allows(93));

        let two = MenuAvailability::from_request_field(0b010);
        assert!(two.allows(91), "bit1 是 91");
        assert!(!two.allows(92));

        let four = MenuAvailability::from_request_field(0b100);
        assert!(four.allows(93), "bit2 是 93");
        assert!(!four.allows(91));

        // 94 / 95 从来没人开关它们
        for m in [0b000u8, 0b001, 0b111] {
            let a = MenuAvailability::from_request_field(i32::from(m));
            assert!(a.allows(94) && a.allows(95), "94/95 恒可用（mask={m:03b}）");
        }
    }

    /// 被禁用的按钮点了也不产生动作。
    #[test]
    fn disabled_button_click_is_ignored() {
        // 只开 bit1 ⇒ 只有 91 可用
        let mut state = MenuState::new(MenuAvailability::from_request_field(0b010));
        assert!(state.on_button(92).is_none());
        assert_eq!(state.pending(), None, "92 被禁用，点了不该动");
        assert!(state.on_button(91).is_none());
        assert_eq!(state.pending(), Some(MenuOutcome::Load), "91 可用");
    }

    /// `apply_availability` 真的把开关写到按钮管理器上。
    ///
    /// 断言方式是**行为**而不是读内部字段：禁用之后原地点击应该命中不到。
    /// 这跟原版的因果链一致 —— `EnableRatButton(..., 0)` 清掉 `clickable`，
    /// 于是 `PtCanClick` 命中不到它。
    #[test]
    fn apply_availability_makes_disabled_buttons_unclickable() {
        // 只开 bit1 ⇒ 只有 91 可用
        let mut only91 = stage();
        MenuState::new(MenuAvailability::from_request_field(0b010)).apply_availability(&mut only91);
        assert_eq!(only91.click_at(hit_point(91).0, 0.0), Some(91), "bit1 → 91");
        assert_eq!(
            only91.click_at(hit_point(92).0, 0.0),
            None,
            "bit0 未置 → 92 禁用"
        );
        assert_eq!(
            only91.click_at(hit_point(93).0, 0.0),
            None,
            "bit2 未置 → 93 禁用"
        );

        // 全禁用 ⇒ 91/92/93 都点不到
        let mut none_allowed = stage();
        MenuState::new(MenuAvailability::NONE).apply_availability(&mut none_allowed);
        for b in [91, 92, 93] {
            let (x, y) = hit_point(b);
            assert_eq!(none_allowed.click_at(x, y), None, "{b} 被禁用后不该点得到");
        }
        // 94 / 95 从未被 EnableRatButton 碰过 ⇒ 仍可点
        for b in [94, 95] {
            let (x, y) = hit_point(b);
            assert_eq!(none_allowed.click_at(x, y), Some(b), "{b} 应恒可用");
        }
    }

    /// 路由在**真数据**上必须解出 `pqscr00.rat`（两层表链），且容器里真有它。
    #[test]
    fn real_route_resolves_through_the_two_level_table() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        let entry = resolve_entry(SceneRequest::plain(SceneKind::Menu), None)
            .expect("ga_base[TEX32] MENU → Menu.tbl[MENU] MENU 必须能解出");
        assert!(
            entry.to_ascii_lowercase().ends_with(".rat"),
            "解出来的应该是 .rat，实际 {entry}"
        );
        assert!(
            assets.read_path(&entry).is_ok(),
            "{entry} 必须能从容器里读出来"
        );
    }

    /// Ctrl 加速（`0x4127F0`，与 gameover 同源）。
    #[test]
    fn ctrl_speeds_up_menu() {
        use crate::modes::minimal::synthetic_rat;
        let rat = synthetic_rat(&["pqbase.t32"], 25, 1, 23);
        let mut table = TextureTable::new();
        table.insert("pqbase.t32", 640, 480);
        let mut fast = RatStage::for_test("t.rat", rat, table);
        fast.set_ctrl_held(true);
        fast.advance(16, true);
        assert_eq!(fast.tick(), 10);
    }

    /// 点在按钮 91 上等价于那条 `0x48AB` 消息。
    #[test]
    fn click_on_a_button_selects_it() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        let mut stage = stage();
        let (x, y) = hit_point(91);
        assert!(state
            .handle(&mut stage, StageEvent::Input(InputEvent::Click { x, y }))
            .is_none());
        assert_eq!(
            state.pending(),
            Some(MenuOutcome::Load),
            "点到 91 就该挂起读档"
        );
    }

    /// 点在空白处什么也不做。
    #[test]
    fn click_on_empty_space_does_nothing() {
        let mut state = MenuState::new(MenuAvailability::ALL);
        let mut stage = stage();
        assert!(state
            .handle(
                &mut stage,
                StageEvent::Input(InputEvent::Click { x: 600.0, y: 400.0 })
            )
            .is_none());
        assert_eq!(state.pending(), None);
    }

    /// `.prm` 遮罩在**最小模式底座**（[`RatStage`]）里也必须跟 `.rat` 关键帧走。
    ///
    /// # 为什么这条不能只在 `title` 里测
    ///
    /// `gameover` / `chaptertitle` / `menu` / `eyecatch` / `param` 五个模式画的全是
    /// [`RatStage::sprites`]（`modes/minimal.rs`），它和 `title` 是**两份**独立的
    /// `plan` 调用。只接 `title` 的话，这五个界面的全屏黑场仍然是常量色。
    ///
    /// 用真实 `pqscr00.rat`（MENU）+ 真实 `pqeff00.prm`：遮罩关键帧 A 是
    /// `0 → 0x7F → 0x7F → 0x1F → 0`（`tools/probe_rat.py --name pqscr00.rat`）。
    #[test]
    fn prm_mask_follows_the_real_keyframes_in_the_minimal_stage() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            return;
        };
        // 每次重建舞台：`RatStage` 不实现 `Clone`，而 tick 只能往前走
        let make_stage = || -> RatStage {
            let raw = assets
                .read_path("pqscr00.rat")
                .expect("pqscr00.rat 必须在容器里");
            let rat = fmt_rat::Rat::parse(&raw).expect("pqscr00.rat 必须能解析");
            let names = rt_rat_scene::collect_textures(&rat);
            let mut table = TextureTable::with_capacity(names.len());
            for name in &names {
                let header = assets
                    .read_path(name)
                    .ok()
                    .and_then(|b| fmt_image::Header::parse(&b).ok());
                match header {
                    Some(h) => {
                        table.insert(name, h.width, h.height);
                    }
                    // `.prm` 没有头部：几何由 `PrmTable` 给（`collect_prms` 从文件字节建）
                    None => {
                        table.insert(name, 0, 0);
                    }
                }
            }
            let (prm, _) = crate::modes::collect_prms(&assets, &names);
            assert_eq!(prm.len(), 1, "pqscr00.rat 只有一张 `.prm`");
            let mut stage = RatStage::for_test("pqscr00.rat", rat, table);
            stage.set_prm_for_test(0, prm);
            stage
        };

        // pqscr00 fps = 60 → 每帧 16 ms。
        // 取两个**不同**的关键帧值（0x7F / 0x1F）：常量色的写法只可能过一个。
        for (frames, expect) in [(6u32, 0x7Fu8), (18, 0x1Fu8)] {
            let mut stage = make_stage();
            stage.advance(frames * 16, false);
            assert_eq!(stage.tick(), frames, "前提：tick 推进到第 {frames} 帧");
            let sprites = stage.sprites();
            let solids: Vec<_> = sprites.iter().filter(|s| s.solid.is_some()).collect();
            assert_eq!(
                solids.len(),
                1,
                "t={frames} 必须画出 `pqeff00.prm`（实际 {} 个纯色四边形，共 {} 个精灵）",
                solids.len(),
                sprites.len()
            );
            let mask = solids[0];
            assert_eq!(
                mask.solid,
                Some([0, 0, 0, expect]),
                "t={frames} 的遮罩色必须取该 tick 的关键帧（0x{expect:02X}000000），不是常量"
            );
            assert_eq!(mask.size, Some((640.0, 480.0)));
            assert!(!mask.additive, "菜单遮罩不是加法混合");
        }
    }
}
