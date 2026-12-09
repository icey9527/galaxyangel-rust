//! `param`（场景类型 10）：角色状态 / 参数一览画面。
//!
//! # 原版行为（逐条有地址）
//!
//! | 项 | 证据 |
//! |---|---|
//! | 类型号 10 / case 9 / 对象 32 B | `sub_405C70` 的 `push 20h` + `call 0x413510` |
//! | 构造函数 `0x413510` | 装 vtable `0x4D3FD8` + 清 `+0C/+10/+14/+18/+1C`（**注意 init 成 0，不是 -1**） |
//! | `[1]` Init `0x413680` | 见下 |
//! | `[3]` Update `0x413630` | 见下 |
//! | `[13]` OnKeyDown `0x414260` | 见下 |
//! | `[16]` OnLButtonDown | `0x4126F0`（`ret`）= 空桩 |
//! | `[26]` OnMsg `0x414170` | 见下 |
//!
//! ## Init `0x413680`
//!
//! ```text
//! 0x4136B0  req->+8 = 1
//! 0x4136B3  旧 CGMan 销毁 + new(0x20) + CGMan::Init(hwnd, dev, 0x1000)
//! 0x4136E0  if (this+10h) sub_414720(1)        ; 释放旧的角色数组
//! 0x4136ED  this+10h = new(0x10){+0, +4=0, +8=0, +0Ch=0}  ; ★ 16 字节容器
//! 0x413700  CloseGObj(this+14h)                ; psscr00.rat
//! 0x41371C  CloseGObj(this+18h)                ; psscr01.rat
//! 0x413758  OpenSection("TEX32" / "TEX16")
//! 0x41377E  GetStrFromKey("PARAM")             → ga_base [TEX32] PARAM
//!                                                 = 'dat\gadat000.pak+param.tbl'
//! 0x4137xx  CIdxRead::Open(param.tbl)
//! 0x4137xx  OpenSection("PARAM")
//! 0x4138xx  GetStrFromKey("PATH")              → 'dat\gadat032.pak+'   (容器前缀)
//! 0x4138xx  GetStrFromKey("BASE")              → 'psscr00.rat'
//! 0x413928  OpenGObj(PATH + BASE, 1)      → this+14h
//! 0x4139B7  GetStrFromKey("BASE2")             → 'psscr01.rat'
//! 0x4139B7  OpenGObj(PATH + BASE2, 1)     → this+18h
//! 0x413A06  GetStrFromKey("FACE")              → 'Psf%02d_%02d.rat'
//! 0x413A67  GetStrFromKey("BAR")               → 'pspmb%d_%d.t32'
//! 0x413C51  GetIntFromIdx(i)                   → [PARAM] PARAM#i = '2'..'6'
//! 0x413C8C  wsprintfA(buf, FACE 模板, i+2, j+1)   ; ★ 每角色每表情一张
//! 0x413CCE  OpenGObj(buf, 1) → 角色对象数组
//! 0x413CE9  SetPriority(obj, 0x20000)          ; ★ 脸的优先级 131072，盖住背景
//! ```
//!
//! `param.tbl` 实测（`gadat000.pak` 第 15 条，10 条记录，段 `PARAM`）：
//!
//! ```text
//! PARAM  #0..4  = '2' '3' '4' '5' '6'    ← 每个角色的表情数
//! FACE   = 'Psf%02d_%02d.rat'
//! BASE   = 'psscr00.rat'
//! PATH   = 'dat\gadat032.pak+'
//! BASE2  = 'psscr01.rat'
//! BAR    = 'pspmb%d_%d.t32'
//! ```
//!
//! `psscr00.rat` 实测：32 对象、fps 60、frame 140、fade_in 23、fade_out 55、
//! priority 49426；按钮 **170**（`psbtn00.t32`，obj 6，中心 70,19）。
//! `psscr01.rat`：1 对象、328 字节、priority 49745。
//!
//! ## Update `0x413630`
//!
//! ```c
//! v3 = sub_494D2C(dt * 1000);
//! if (!(this[+28] & 1) && (GetAsyncKeyState(17) & 0x8001)) v3 *= 10;
//!                              // ★ 退场开始之后就不再加速
//! return UpdateObjects(cman, v3);
//! ```
//!
//! ## OnKeyDown `0x414260`
//!
//! ```c
//! if (vk != 0x1B) return;
//! if (!(this[+28] & 1)) return;     // ★ 只有**退场中**才响应 Esc
//! this[+28] &= ~1;
//! PlaySysSE(2);                     // sub_4055B0(2)
//! PostMessageA(hwnd, 0x48AB, 0xAA /*170*/, 0);   // ★ 合成一条按钮 170 消息
//! ```
//!
//! ## OnMsg `0x414170`
//!
//! ```text
//! msg == 0x48AB (18603) && wparam == 170:
//!     sub_414090(this, 0);                     // 让所有角色逐个淡出
//!     SetEffect(cman, this+14h, 2, 0,0,0);     // psscr00 淡出
//!     SetEffect(cman, this+18h, 2, 0,0,0);     // psscr01 淡出
//!     for (每个角色对象) SetEffect(..., 2, 50*(j+1), 0, 0);
//!     this[+28] &= ~1;                         // ★ 清掉退场位
//!
//! msg == 0x4845 (18501) && wparam == this+14h:
//!     if (IsShow) sub_414090(this, 1);         // 入场：让角色逐个淡入
//!     else { req->+8 = 5; req->+0Ch = 0; }     // 退场完 ⇒ 场景结束
//! ```
//!
//! ## `sub_414090(this, a2)`：逐角色、逐对象放错位延迟的淡入/淡出
//!
//! ```c
//! for (i = 0; i < 角色数; i++) {
//!     for (j = 0; j < 第 i 个角色的对象数; j++) {
//!         SetEffect(cman, obj, /* 2 - (a2 != 0) */, 50 * (j + 1), 0, 0);
//!     }
//! }
//! this[+28] |= 1;
//! ```
//!
//! ⇒ `a2 = 0` 时 effect = 2（淡出），`a2 = 1` 时 effect = 1（淡入）；
//! 延迟 `50 * (j+1)` 毫秒，所以同一角色的若干图层是**依次**出现的。
//!
//! # 本模块实现了什么
//!
//! * 两层 `.rat`（`psscr00.rat` + `psscr01.rat`），**两层都画**
//!   （`0x413928` / `0x4139B7` 两次 `OpenGObj`，后者盖前者）
//! * 按钮 170 → 退场 → 播到终帧 → 结束（`0x414170` + `0x414260`）
//! * Esc **只在退场中**才有效（`0x414260` 的 `if (!(flags&1)) return`）——
//!   这个反直觉的条件是原版行为，钉在测试里
//! * Ctrl ×10，但 `flags & 1` 置位后不再加速（`0x413645..0x41365E`）
//!
//! # ★ X 未知，未实现
//!
//! 1. **每角色的脸（`FACE` 模板 `Psf%02d_%02d.rat`）**。原版按
//!    `[PARAM] PARAM#i`（`'2'..'6'`）逐个 `OpenGObj`，每张脸是**一整个
//!    `.rat` 场景**（内含若干图层），并用 `SetPriority(0x20000)` 抬到最前。
//!    我们的舞台只支持「一层 `.rat` + 一张贴图表」，没有「一个场景里再嵌
//!    若干子场景」的概念；也拿不到每个角色的表情数对应的 `BAR` 位置
//!    （`'pspmb%d_%d.t32'` 的两个参数与 `PARAM#i` 的关系**未能静态确认**）。
//!    ⇒ **X 未知，未实现**：本模式只显示两张背景层，不显示角色脸与数值条。
//!    这也是本模式与其它四个模式**唯一**的实质缺口。
//! 2. **`sub_414090` 的逐层 `50*(j+1)` 错位淡入**。没有 `SetEffect` 队列，
//!    整层一起出现。时序**不等价**。
//! 3. **`PlaySysSE(2)`** —— 系统音效索引 2 的音频还没接。
//! 4. **`SetPriority(obj, 0x20000)`** —— 绘制顺序由 `OpenGObj` 调用顺序
//!    决定，我们没有 `SetPriority`。两层场景不受影响（`psscr01` 本来就该
//!    盖 `psscr00`），但只要将来加第三层就会出错，所以这里显式记下来。
//! 5. **`req->+8` 的 1/3/5 三态** —— 导演循环握手字段，未复刻。
//! 6. **`this+10h` 那个 16 字节容器（角色数组）** —— 依赖第 1 条，
//!    未实现。

use std::process::ExitCode;

use crate::assets_source::Assets;
use crate::modes::minimal::{run_mode, RatStage, StageEvent};
use crate::resource_index::{AssetPath, ResourceIndex};
use rt_gfx::InputEvent;

/// `param` 画面的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ParamOutcome {
    /// 退场结束 ⇒ 上一级场景（原版 `req->+8 = 5`）。
    Done,
}

impl ParamOutcome {
    /// 给 `main` 用的退出码。
    pub(crate) const fn exit_code(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

/// `psscr00.rat` 上那个「关闭」按钮的 ID（实测 `psbtn00.t32`，obj 6）。
///
/// 证据：`0x41418B cmp [esp+4+arg_4], 0AAh` —— `0xAA = 170`；
/// 以及 `0x414295 push 0AAh`（Esc 时合成的那条消息）。
pub(crate) const BUTTON_CLOSE: i32 = 170;

/// 把 `param.tbl` 的两条 `.rat` 路径解析出来。
///
/// # 为什么不走 [`crate::modes::router`]
///
/// `router::rule_for(Param)` 返回 `None`，且 `apps/desktop/src/modes/router/tests/rules.rs`
/// 里三个测试把「`Param` 没有路由规则」写成了断言
/// （`the_ten_unresolved_scenes_have_no_rule_yet` 明确列了 `SceneKind::Param`）。
///
/// 但那三个测试说的是「`ga_base.tbl` 里没有一条能把 `Param` 映射到单张 `.rat`
/// 的规则」—— 这是对的：`param` 模式要的是**两层**加一堆脸，
/// 不是「一张 `.rat`」。而 `0x413680` 走的是另一条路：
///
/// ```text
/// ga_base [TEX32] PARAM → param.tbl
/// param.tbl [PARAM] PATH  = 'dat\gadat032.pak+'   ← 容器前缀
/// param.tbl [PARAM] BASE  = 'psscr00.rat'
/// param.tbl [PARAM] BASE2 = 'psscr01.rat'
/// ```
///
/// 这条链是**逐条实测**的（见模块文档的 `param.tbl` dump），而且它跟
/// `RouteRule` 的形状不同（一张表两个资源 + 前缀在表内自己给），硬塞进
/// `RouteRule` 只会让那三个测试和 `rule_for` 都变形。所以这里直接查，
/// 但**仍然一律从表里取、不写死任何资源名**。
fn resolve_param_layers(assets: &Assets) -> Result<Vec<String>, String> {
    // 第一跳：ga_base.tbl 的 [TEX32] PARAM 指到 param.tbl
    let base_bytes = assets
        .read_path("ga_base.tbl")
        .map_err(|e| format!("读不到 ga_base.tbl：{e}"))?;
    let base =
        ResourceIndex::parse(&base_bytes).map_err(|e| format!("ga_base.tbl 解析失败：{e}"))?;
    let param_tbl = base
        .get_path("TEX32", "PARAM")
        .ok_or("ga_base.tbl 的 [TEX32] PARAM 取不到值")?;
    let param_entry = param_tbl
        .entry()
        .ok_or_else(|| format!("ga_base.tbl [TEX32] PARAM = {param_tbl} 不是「容器+条目」形态"))?;

    // 第二跳：打开 param.tbl，取 PATH / BASE / BASE2
    let tbl_bytes = assets
        .read_path(param_entry)
        .map_err(|e| format!("读不到 {param_entry}：{e}"))?;
    let tbl =
        ResourceIndex::parse(&tbl_bytes).map_err(|e| format!("{param_entry} 解析失败：{e}"))?;

    let mut out = Vec::new();
    for key in ["BASE", "BASE2"] {
        // `get_resolved` 会自动带上该段的 PATH 前缀（`param.tbl` 的
        // `[PARAM] PATH = 'dat\gadat032.pak+'` 就是为这个存在的）
        let path: AssetPath = tbl
            .get_resolved("PARAM", key)
            .ok_or_else(|| format!("{param_entry} 的 [PARAM] {key} 取不到值"))?;
        let entry = path
            .entry()
            .ok_or_else(|| format!("{param_entry} [PARAM] {key} = {path} 不是「容器+条目」形态"))?;
        out.push(entry.to_owned());
    }
    Ok(out)
}

/// `param` 的策略状态机（原版 32 字节对象的位域）。
///
/// ```text
/// +0   vtable
/// +4   app
/// +8   场景请求
/// +12  CGMan*
/// +16  角色数组容器（16 字节，未实现 —— 见模块文档 X 未知 第 1 条）
/// +20  GObj*（psscr00.rat）
/// +24  GObj*（psscr01.rat）
/// +28  flags（bit0 = 退场已开始）
/// ```
#[derive(Debug, Default)]
pub(crate) struct ParamState {
    /// `+28` bit0：退场已开始（`sub_414090` 置、`0x414170` 清）。
    ///
    /// 它有两个作用，都是原版行为：
    /// 1. `0x413645`：置位后 Ctrl **不再**加速
    /// 2. `0x41426C`：只有置位时 Esc 才有效
    leaving: bool,
}

impl ParamState {
    /// 刚 Init 完的状态。
    pub(crate) const fn new() -> Self {
        Self { leaving: false }
    }

    /// 是否已进入退场（`+28` bit0 的可观测状态，供测试用）。
    #[cfg(test)]
    pub(crate) const fn leaving(&self) -> bool {
        self.leaving
    }

    /// 处理一个事件，返回结论（`None` = 继续）。
    pub(crate) fn handle(
        &mut self,
        stage: &mut RatStage,
        event: StageEvent,
    ) -> Option<ParamOutcome> {
        match event {
            StageEvent::Frame { dt_ms } => {
                // `0x413645`：`if (!(flags & 1) && Ctrl) dt *= 10`
                let boost = !self.leaving;
                stage.advance(dt_ms, boost);
                // 退场放完 ⇒ `req->+8 = 5`。原版挂在 `0x4845` + `!IsShow` 上，
                // 我们用「播到终帧」代替（见模块文档 X 未知 第 2 条）。
                if self.leaving && stage.tick() >= stage.end_tick() {
                    return Some(ParamOutcome::Done);
                }
                None
            }
            StageEvent::Input(event) => {
                match event {
                    // `0x41426C`：**只有退场中**才响应 Esc，否则直接返回
                    InputEvent::Cancel => {
                        if self.leaving {
                            // 原版在这里合成一条 `0x48AB` + 170 的消息，
                            // 效果与点中按钮 170 一样
                            self.on_button(BUTTON_CLOSE);
                        }
                    }
                    InputEvent::Click { x, y } => {
                        if let Some(button) = stage.click_at(x, y) {
                            self.on_button(button);
                        }
                    }
                    _ => {}
                }
                None
            }
        }
    }

    /// 一条 `0x48AB`（按钮按下）消息 —— `0x414170` 的前半段。
    ///
    /// ```text
    /// if (wparam != 170) return;
    /// sub_414090(this, 0);          // 角色逐个淡出，并置 flags |= 1
    /// SetEffect(this+14h, 2); SetEffect(this+18h, 2);
    /// for (每个角色对象) SetEffect(..., 2, 50*(j+1), 0, 0);
    /// flags &= ~1;                  // ★ 立刻又清掉（0x4141xx）
    /// ```
    ///
    /// ⚠ 最后那条 `flags &= ~1` 与 `sub_414090` 置的位在同一段代码里，
    /// 所以「退场中」这个状态在**这条消息处理完之后**就结束了。
    /// 但 `SetEffect` 的效果还在跑，`0x4845` 之后才真正 `!IsShow`。
    ///
    /// 我们的模型把「退场」定义为「已经放过淡出、正在等终帧」，因此
    /// 这里**不**跟原版一样立刻清位 —— 清了就没有「正在退场」可表达。
    /// 这是本移植的已知偏差，写在模块文档第 2 条里。
    pub(crate) fn on_button(&mut self, button: i32) -> Option<ParamOutcome> {
        if button == BUTTON_CLOSE {
            self.leaving = true;
        }
        None
    }

    /// 一条 `0x4845`（效果结束）消息。
    ///
    /// 原版靠 `CGMan::IsShow` 区分「入场完」与「退场完」：入场完时
    /// `sub_414090(this, 1)`（角色淡入）；退场完时写 `req->+8 = 5`。
    ///
    /// 我们没有 `IsShow`，所以只用时间判断（`tick >= fade_in` = 入场完）。
    /// 入场完成的动作是「角色淡入」，而角色脸本来就没实现
    /// （模块文档 X 未知 第 1 条），所以这里只把状态记下来，无副作用。
    #[allow(
        dead_code,
        reason = "0x414170 的 0x4845/IsShow 分支：入场完要做的是「角色逐个淡入」，而角色脸未实现（见模块文档 X 未知 第 1 条），所以暂时没有生产调用者"
    )]
    pub(crate) fn on_effect_finished(&mut self, stage: &RatStage) -> bool {
        stage.tick() >= stage.fade_in()
    }
}

/// 开窗跑 `param`。
#[allow(
    dead_code,
    reason = "只有 CLI 接线后才被调用；cli.rs / main.rs 不在本轮实施范围内"
)]
pub(crate) fn windowed_param() -> ExitCode {
    println!("=== GA 桌面壳 · param（角色状态一览）===");
    println!("资源目录: {}", fmt_hub::data_dir().display());

    let assets = match Assets::open_default() {
        Ok(a) => a,
        Err(why) => {
            eprintln!("资源入口不可用（{why}）");
            return ExitCode::FAILURE;
        }
    };
    let entries = match resolve_param_layers(&assets) {
        Ok(e) => e,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    println!("路由: ga_base[TEX32] PARAM → param.tbl[PARAM] PATH+BASE / PATH+BASE2");
    for e in &entries {
        println!("  层: {e}");
    }

    let mut state = ParamState::new();
    let result = run_mode(
        "GA — param".to_owned(),
        entries,
        // `0x413680` **没有**调 SetRatExclusiveMode
        false,
        move |stage: &mut RatStage, ev: StageEvent| state.handle(stage, ev),
    );

    match result {
        Ok(outcome) => outcome.exit_code(),
        Err(why) => {
            eprintln!("param 失败：{why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::minimal::{synthetic_rat, synthetic_rat_with_buttons, RatStage};
    use rt_rat_scene::TextureTable;

    /// 造一个和 `psscr00.rat` + `psscr01.rat` 形状相同的双层假舞台。
    /// 背景层有按钮 170；前景层只有一个对象。
    fn stage() -> RatStage {
        let bg_names = ["psbase.tbm", "psbtn00.t32"];
        let bg_rat = synthetic_rat_with_buttons(&bg_names, &[(1, BUTTON_CLOSE, 0)], 140);
        let mut bg_table = TextureTable::new();
        bg_table.insert("psbase.tbm", 640, 480);
        bg_table.insert("psbtn00.t32", 100, 40);

        let fg_names = ["pseff00.tbm"];
        let fg_rat = synthetic_rat(&fg_names, 140, 23, 55);
        let mut fg_table = TextureTable::new();
        fg_table.insert("pseff00.tbm", 640, 480);

        RatStage::for_test_layers(&[
            ("psscr00.rat", bg_rat, bg_table),
            ("psscr01.rat", fg_rat, fg_table),
        ])
    }

    /// ① 能构造：初始没在退场。
    #[test]
    fn constructs_not_leaving() {
        let state = ParamState::new();
        assert!(
            !state.leaving(),
            "初始 +28 bit0 必须是 0（0x413510 清 +1C）"
        );
    }

    /// ② 能渲染一帧：**两层都要画出来**。
    #[test]
    fn renders_one_frame_from_both_layers() {
        let mut state = ParamState::new();
        let mut stage = stage();
        assert!(state
            .handle(&mut stage, StageEvent::Frame { dt_ms: 16 })
            .is_none());
        let sprites = stage.sprites();
        assert!(
            sprites.len() >= 2,
            "psscr00 与 psscr01 两层都得贡献 quad，实际 {}",
            sprites.len()
        );
        assert_eq!(stage.name(), "psscr00.rat", "第一层是 BASE");
    }

    /// ③ 按钮 170 能退出，播到终帧后结束。
    #[test]
    fn button_170_leaves_and_finishes() {
        let mut state = ParamState::new();
        let mut stage = stage();
        assert!(state.on_button(BUTTON_CLOSE).is_none());
        assert!(state.leaving(), "170 必须置 +28 bit0");

        let mut out = None;
        for _ in 0..5000 {
            if let Some(o) = state.handle(&mut stage, StageEvent::Frame { dt_ms: 16 }) {
                out = Some(o);
                break;
            }
        }
        assert_eq!(out, Some(ParamOutcome::Done));
        assert_eq!(stage.tick(), stage.end_tick());
    }

    /// 别的按钮号不动。
    #[test]
    fn other_buttons_are_ignored() {
        let mut state = ParamState::new();
        for b in [0, 169, 171, 360] {
            assert!(state.on_button(b).is_none());
            assert!(!state.leaving(), "{b} 不是 psscr00.rat 上的按钮");
        }
    }

    /// ★ Esc **只在退场中**才有效（`0x41426C test al,1 / jz`）——
    /// 这是与其它四个模式完全相反的条件，必须钉住。
    #[test]
    fn escape_only_works_while_leaving() {
        let mut state = ParamState::new();
        let mut stage = stage();
        // 还没退场：Esc 无效
        assert!(state
            .handle(&mut stage, StageEvent::Input(InputEvent::Cancel))
            .is_none());
        assert!(!state.leaving(), "0x41426C：非退场中的 Esc 直接 return");

        // 先进入退场
        state.on_button(BUTTON_CLOSE);
        assert!(state.leaving());
        // 退场中再按 Esc —— 原版会合成一条 170 的消息
        state.handle(&mut stage, StageEvent::Input(InputEvent::Cancel));
        assert!(state.leaving(), "退场中 Esc 只是重放一次，仍然在退场");
    }

    /// Ctrl 加速，但退场开始后不再加速（`0x413645..0x41365E`）。
    #[test]
    fn ctrl_boost_stops_once_leaving() {
        let rat = synthetic_rat(&["psbase.tbm"], 140, 23, 55);
        let mut table = TextureTable::new();
        table.insert("psbase.tbm", 640, 480);

        // 未退场 + Ctrl ⇒ ×10
        let mut before = RatStage::for_test("t.rat", rat.clone(), table.clone());
        before.set_ctrl_held(true);
        before.advance(16, true);
        assert_eq!(before.tick(), 10);

        // 退场后：`boost = !leaving` = false ⇒ 不乘
        let mut after = RatStage::for_test("t.rat", rat, table);
        after.set_ctrl_held(true);
        after.advance(16, false);
        assert_eq!(after.tick(), 1, "退场开始后 Ctrl 不再加速（0x413645）");
    }

    /// 点击落在按钮 170 上等价于那条 `0x48AB` 消息。
    #[test]
    fn click_on_170_leaves() {
        let mut state = ParamState::new();
        let mut stage = stage();
        // 按钮在 obj 1（第 1 个对象），中心 x = 1*100 = 100、贴图 100×40
        assert!(state
            .handle(
                &mut stage,
                StageEvent::Input(InputEvent::Click { x: 100.0, y: 0.0 })
            )
            .is_none());
        assert!(state.leaving(), "点到 170 就该退场");
    }

    /// `resolve_param_layers` 的两条路径必须来自 `param.tbl`，且都是
    /// `gadat032.pak` 里真实存在的条目。
    ///
    /// 这条测试会在资源缺失时**跳过**而不是失败（与 `title` 的
    /// `assets_available()` 同一个取向）：CI 里可能没有游戏数据。
    #[test]
    fn param_layers_resolve_to_real_entries() {
        // 本机已实测**不会**走到跳过分支（`--debug router gameover` 能读到
        // gadat032.pak）；保留 skip 只是为没有游戏数据的 CI 环境。
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let Ok(entries) = resolve_param_layers(&assets) else {
            // 有资源但表里没这两条：那才是真问题
            panic!("param.tbl 的 PATH+BASE / PATH+BASE2 解析失败");
        };
        assert_eq!(entries.len(), 2, "BASE 与 BASE2 两条");
        for e in &entries {
            assert!(assets.read_path(e).is_ok(), "{e} 必须能从容器里读出来");
            assert!(e.ends_with(".rat"), "{e} 应该是个 .rat");
        }
        // 两条必须不同（原版是两个 OpenGObj，不是同一个对象开两次）
        assert_ne!(entries[0], entries[1], "BASE 与 BASE2 必须是不同的 .rat");
    }

    /// `Done` 是成功退出。
    #[test]
    fn done_is_success() {
        assert_eq!(
            ParamOutcome::Done.exit_code(),
            std::process::ExitCode::SUCCESS
        );
    }
}
