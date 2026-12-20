//! `--debug slg`：**SLG 自主真机沙箱** —— 开真窗口（GPU 渲染 640×480），
//! 用真实资源直接起 `SlgScene`（以及 `#26=ON` 时的 `SlgResultScene`），按帧
//! 注入玩家输入（`Confirm`/`Click`/`Cancel`），用 `GA_SHOT_DIR` 的 GPU 回读
//! 路径自动存 PNG，并按期望 outcome 返回退出码。
//!
//! 用途（2026-12-20 用户要求：代理自己测，不再让用户手测）：
//! * `--debug slg --payload 0x0111 --expect advance`：进入等待态 → 自动 Confirm
//!   → 约 9.5s 全歼 → 回 `Advance`；截图：等待 / 下令后 / 中途 / 判定 / 收尾。
//! * `--debug slg --payload 0x0121 --expect result`：胜利 → 进 `SlgResultScene`
//!   （真 `Result.tbl`/`ppscr00.rat`/数字）→ 静止帧截图 → 自动 ESC 淡出 → 再截图 → `Result`。
//! * `--debug slg --payload 0x0111 --auto esc --expect gameover`：等待态 Esc（不下令开打）
//!   → 约 2.5s 全灭 → `GameOver`（M1 占位回标题/退出路径的判定端）。
//! * `--auto none`：不自动注入；窗口里的真实键鼠事件原样交给 SLG/结算场景（手动沙箱）。
//!
//! 约定：
//! * 模拟时间固定为每渲染帧 `1/60s`（不依赖墙钟，截图/结果可复现）；`--max-frames` 防挂死。
//! * 只有设了 `GA_SHOT_DIR` 才截图（与 adv/title 同一开关、同一 `save_captured_frame` 写盘）；
//!   未设时只跑行为和退出码。
//! * 本命令是 `debug-tools` feature 下的调试沙箱；正式版（`--no-default-features`）不含它。
//! * 不改战斗规则/占位口径：只驱动现有 `SlgScene`/`SlgResultScene`；3D 真实画面接入后，
//!   同一个沙箱命令就是逐帧截图对照的入口。

use std::cell::RefCell;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw};

use super::{scan, value, DebugCmd};
use crate::assets_source::Assets;
use crate::modes::slg::{SlgOutcome, SlgResultSoa, SlgScene};
use crate::modes::slg_result::SlgResultScene;

/// 自动输入在进 SLG 后的第几帧注入（先留等待态给截图 `slg_XX_01_waiting.png`）。
const AUTO_INPUT_FRAME: u64 = 4;
/// 中途截图时机（未判定且开打后）。
const MID_SHOT_FRAME: u64 = 200;
/// 结算画面静止帧截图（fade_in=69 tick 之后）。
const RESULT_REST_FRAME: u64 = 78;
/// 结算画面自动 ESC 的帧（先让静止帧截图被下一帧读回）。
const RESULT_CANCEL_FRAME: u64 = 86;
/// 结算画面淡出中途截图（Cancel 后 24 帧 ≈ 69+24=93，fade_out=118 之前）。
const RESULT_FADE_SHOT_FRAME: u64 = RESULT_CANCEL_FRAME + 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoInput {
    Confirm,
    Click,
    Esc,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expected {
    Advance,
    Result,
    GameOver,
    Any,
}

impl Expected {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw.to_ascii_lowercase().as_str() {
            "advance" => Ok(Self::Advance),
            "result" => Ok(Self::Result),
            "gameover" => Ok(Self::GameOver),
            "any" => Ok(Self::Any),
            other => Err(format!(
                "--debug slg: --expect 只能是 advance|result|gameover|any，拿到 {other:?}"
            )),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Advance => "advance",
            Self::Result => "result",
            Self::GameOver => "gameover",
            Self::Any => "any",
        }
    }

    fn accepts(self, outcome: SlgOutcome) -> bool {
        match self {
            Self::Any => true,
            Self::Advance => outcome == SlgOutcome::Advance,
            Self::Result => outcome == SlgOutcome::Result,
            Self::GameOver => outcome == SlgOutcome::GameOver,
        }
    }
}

fn parse_auto(raw: &str) -> Result<AutoInput, String> {
    match raw.to_ascii_lowercase().as_str() {
        "confirm" => Ok(AutoInput::Confirm),
        "click" => Ok(AutoInput::Click),
        "esc" | "cancel" => Ok(AutoInput::Esc),
        "none" => Ok(AutoInput::None),
        other => Err(format!(
            "--debug slg: --auto 只能是 confirm|click|esc|none，拿到 {other:?}"
        )),
    }
}

fn auto_name(a: AutoInput) -> &'static str {
    match a {
        AutoInput::Confirm => "confirm",
        AutoInput::Click => "click",
        AutoInput::Esc => "esc",
        AutoInput::None => "none",
    }
}

fn parse_payload(raw: &str) -> Result<u16, String> {
    let t = raw.trim();
    let hex = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    u16::from_str_radix(hex, 16)
        .map_err(|_| format!("--payload 需要十六进制 u16（例 0x0111 / 0111 / 111），拿到 {raw:?}"))
}

fn default_expected(auto: AutoInput, payload: u16) -> Expected {
    match auto {
        AutoInput::Esc => Expected::GameOver,
        AutoInput::Confirm | AutoInput::Click => {
            if payload == 0x0121 {
                Expected::Result
            } else {
                Expected::Advance
            }
        }
        AutoInput::None => Expected::Any,
    }
}

/// 解析 `--payload HEX` / `--auto MODE` / `--expect OUTCOME` / `--max-frames N`。
pub(super) fn parse(args: &[String]) -> Result<DebugCmd, String> {
    scan(
        "slg",
        args,
        &["--payload", "--auto", "--expect", "--max-frames", "--camera", "--cam-script"],
        &[],
        0,
    )?;
    let payload = match value(args, "--payload")? {
        Some(raw) => parse_payload(&raw)?,
        None => 0x0111,
    };
    let auto = match value(args, "--auto")? {
        Some(raw) => parse_auto(&raw)?,
        None => AutoInput::Confirm,
    };
    let expected = match value(args, "--expect")? {
        Some(raw) => Expected::parse(&raw)?,
        None => default_expected(auto, payload),
    };
    let max_frames = match value(args, "--max-frames")? {
        Some(raw) => raw
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("--max-frames 需要正整数，拿到 {raw:?}"))?,
        None => 60 * 60,
    };
    let camera = match value(args, "--camera")? {
        None => "cam1".to_owned(),
        Some(raw) if raw.eq_ignore_ascii_case("cam1") => "cam1".to_owned(),
        Some(raw) if raw.eq_ignore_ascii_case("cam2") => "cam2".to_owned(),
        Some(raw) => return Err(format!("--camera 只支持 cam1/cam2，拿到 {raw:?}")),
    };
    let cam_script = match value(args, "--cam-script")? {
        None => "none".to_owned(),
        Some(raw) => {
            let low = raw.trim().to_ascii_lowercase();
            match low.as_str() {
            "none" | "orbit" | "zoom" | "drag" | "pan" | "toggle" | "numpadpan" | "numpadzoom" | "hoverbtn" | "hoverpad" | "draghold" | "beamtest" | "lowfuel" | "hoverslot" | "hpstates" | "hpstateshover" | "collapse" | "collapseexpand" | "collapseaway" | "cambutton" | "cambuttontwice" | "ratgreen" | "horizon" => low,
            _ => return Err(format!("--cam-script 只支持 orbit/zoom/drag/pan/toggle/numpadpan/numpadzoom/hoverbtn/hoverpad/draghold/beamtest/lowfuel/hoverslot/hpstates/hpstateshover/collapse/collapseexpand/collapseaway/cambutton/cambuttontwice/ratgreen/horizon/none，拿到 {raw:?}")),
            }
        }
    };
    Ok(DebugCmd::SlgSandbox {
        payload,
        auto: auto_name(auto).to_owned(),
        expect: expected.name().to_owned(),
        max_frames,
        camera,
        cam_script,
    })
}

/// 执行 `--debug slg`。
pub(super) fn run(payload: u16, auto: &str, expect: &str, max_frames: u64, camera: &str, cam_script: &str) -> ExitCode {
    let auto = match parse_auto(auto) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let expected = match Expected::parse(expect) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    let camera = match camera.trim().to_ascii_lowercase().as_str() {
        "cam1" => "cam1",
        "cam2" => "cam2",
        other => {
            eprintln!("--camera 只支持 cam1/cam2，拿到 {other:?}");
            return ExitCode::FAILURE;
        }
    };
    let cam_script = match cam_script.trim().to_ascii_lowercase().as_str() {
        "none" | "" => "none",
        "orbit" => "orbit",
        "zoom" => "zoom",
        "drag" => "drag",
        "pan" => "pan",
        "toggle" => "toggle",
        "numpadpan" => "numpadpan",
        "numpadzoom" => "numpadzoom",
        "hoverbtn" => "hoverbtn",
        "hoverpad" => "hoverpad",
        "draghold" => "draghold",
        "beamtest" => "beamtest",
        "lowfuel" => "lowfuel",
        "hoverslot" => "hoverslot",
        "hpstates" => "hpstates",
        "hpstateshover" => "hpstateshover",
        "collapse" => "collapse",
        "collapseexpand" => "collapseexpand",
        "collapseaway" => "collapseaway",
        "cambutton" => "cambutton",
        "cambuttontwice" => "cambuttontwice",
        "ratgreen" => "ratgreen",
        "horizon" => "horizon",
        other => {
            eprintln!("--cam-script 只支持 orbit/zoom/drag/pan/toggle/numpadpan/numpadzoom/hoverbtn/hoverpad/draghold/beamtest/lowfuel/hoverslot/hpstates/hpstateshover/collapse/collapseexpand/collapseaway/cambutton/cambuttontwice/ratgreen/horizon/none，拿到 {other:?}");
            return ExitCode::FAILURE;
        }
    };
    sandbox_run(payload, auto, expected, max_frames, camera, cam_script)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Slg,
    Result,
    Done,
}

struct Sandbox {
    assets: Option<Assets>,
    payload: u16,
    auto: AutoInput,
    expected: Expected,
    max_frames: u64,
    cam_script: &'static str,
    /// draghold：frame 3 按下并移动，直到 frame 12 才释放（让 frame 10 的截图看到 L 按下态）。
    drag_release_pending: bool,
    /// docs/204：collapseexpand 在 frame 3 折叠后，frame 24 再点折叠底条重新展开（验证两态切换）。
    collapse_expand_pending: bool,
    /// docs/205：collapseaway 在 frame 3 折叠后，frame 22 把鼠标移开底条（验证非悬停普通 pgcbt00）。
    collapse_away_pending: bool,
    /// docs/207：cambuttontwice 在 frame 3 点击 pgcbt02 → cam2 后，frame 24 再点同一按钮 → 回 cam1。
    cambutton_twice_pending: bool,
    phase: Phase,
    scene: Option<SlgScene>,
    result: Option<SlgResultScene>,
    outcome: Option<SlgOutcome>,
    frame: u64,
    auto_fired: bool,
    failed: Option<String>,
    shot_dir: Option<PathBuf>,
    pending_shot: Option<String>,
    shots_written: u32,
    shot_waiting: bool,
    shot_after_cmd: bool,
    shot_mid: bool,
    shot_verdict: bool,
    shot_finished: bool,
    res_frame: u64,
    res_cancel_sent: bool,
    res_shot_rest: bool,
    res_shot_fade: bool,
    res_shot_done: bool,
    result_soa: Option<SlgResultSoa>,
}

impl Sandbox {
    fn new(payload: u16, auto: AutoInput, expected: Expected, max_frames: u64, cam_script: &'static str) -> Self {
        let assets = match Assets::open_default() {
            Ok(a) => a,
            Err(e) => {
                return Self::failed(
                    format!("Assets::open_default 失败：{e}"),
                    payload,
                    auto,
                    expected,
                    max_frames,
                    cam_script,
                );
            }
        };
        Self {
            assets: Some(assets),
            payload,
            auto,
            expected,
            max_frames,
            cam_script,
            drag_release_pending: false,
            collapse_expand_pending: false,
            collapse_away_pending: false,
            cambutton_twice_pending: false,
            phase: Phase::Slg,
            scene: None,
            result: None,
            outcome: None,
            frame: 0,
            auto_fired: false,
            failed: None,
            shot_dir: crate::modes::shot_dir_from_env(),
            pending_shot: None,
            shots_written: 0,
            shot_waiting: false,
            shot_after_cmd: false,
            shot_mid: false,
            shot_verdict: false,
            shot_finished: false,
            res_frame: 0,
            res_cancel_sent: false,
            res_shot_rest: false,
            res_shot_fade: false,
            res_shot_done: false,
            result_soa: None,
        }
    }

    fn failed(
        msg: String,
        payload: u16,
        auto: AutoInput,
        expected: Expected,
        max_frames: u64,
        cam_script: &'static str,
    ) -> Self {
        Self {
            assets: None,
            payload,
            auto,
            expected,
            max_frames,
            cam_script,
            drag_release_pending: false,
            collapse_expand_pending: false,
            collapse_away_pending: false,
            cambutton_twice_pending: false,
            phase: Phase::Done,
            scene: None,
            result: None,
            outcome: None,
            frame: 0,
            auto_fired: false,
            failed: Some(msg),
            shot_dir: crate::modes::shot_dir_from_env(),
            pending_shot: None,
            shots_written: 0,
            shot_waiting: false,
            shot_after_cmd: false,
            shot_mid: false,
            shot_verdict: false,
            shot_finished: false,
            res_frame: 0,
            res_cancel_sent: false,
            res_shot_rest: false,
            res_shot_fade: false,
            res_shot_done: false,
            result_soa: None,
        }
    }

    fn request_shot(&mut self, renderer: &mut Renderer, name: String) {
        if self.shot_dir.is_none() || self.pending_shot.is_some() {
            return;
        }
        renderer.request_capture();
        self.pending_shot = Some(name);
    }

    /// 取回**上一帧**请求的 GPU 回读并写盘。返回 `true` = 这次真的写了一张。
    fn flush_shot(&mut self, renderer: &mut Renderer) -> bool {
        let Some(name) = self.pending_shot.clone() else {
            return false;
        };
        let Some(frame) = renderer.take_capture() else {
            return false;
        };
        self.pending_shot = None;
        self.shots_written = self.shots_written.saturating_add(1);
        let Some(dir) = self.shot_dir.as_ref() else {
            return false;
        };
        match crate::modes::save_captured_frame(dir, &name, &frame) {
            Ok(path) => {
                println!(
                    "[slg-sandbox] 截图 #{} → {} ({}x{})",
                    self.shots_written,
                    path.display(),
                    frame.width,
                    frame.height
                );
                true
            }
            Err(e) => {
                println!("[slg-sandbox] 截图写盘失败：{e}");
                false
            }
        }
    }

    fn auto_event(&self) -> Option<InputEvent> {
        match self.auto {
            AutoInput::Confirm => Some(InputEvent::Confirm),
            AutoInput::Click => Some(InputEvent::Click {
                x: 320.0,
                y: 240.0,
            }),
            AutoInput::Esc => Some(InputEvent::Cancel),
            AutoInput::None => None,
        }
    }

    fn start_result(&mut self, renderer: &mut Renderer) {
        let Some(w) = self.scene.as_ref().and_then(|s| s.victory_write()).cloned() else {
            self.failed = Some("Result outcome 但没有 victory_write".to_owned());
            self.phase = Phase::Done;
            return;
        };
        // 与 `AdvDriver::note_slg_victory` 的写回同口径构造结算输入（fresh SaveMirror：记录全 0）：
        // 记录 k=0..4: dword9=a_i、dword10=a_i、dword11=b_i；记录 5 不动；blob[19]=score_total、blob[21]=kill_total。
        let mut records = [[0u8; 48]; 6];
        for k in 0..5 {
            records[k][9 * 4..9 * 4 + 4].copy_from_slice(&w.a_i[k].to_le_bytes());
            records[k][10 * 4..10 * 4 + 4].copy_from_slice(&w.a_i[k].to_le_bytes());
            records[k][11 * 4..11 * 4 + 4].copy_from_slice(&w.b_i[k].to_le_bytes());
        }
        let mut blob = [0u8; 92];
        blob[19 * 4..19 * 4 + 4].copy_from_slice(&w.score_total.to_le_bytes());
        blob[21 * 4..21 * 4 + 4].copy_from_slice(&w.kill_total.to_le_bytes());
        let soa = w.soa.clone();
        let Some(assets) = self.assets.as_ref() else {
            self.failed = Some("没有 Assets 入口".to_owned());
            self.phase = Phase::Done;
            return;
        };
        match SlgResultScene::start(assets, &soa, &records, &blob) {
            Ok(r) => {
                if let Some(mut old) = self.scene.take() {
                    old.release_gpu(renderer);
                }
                self.result = Some(r);
                self.result_soa = Some(soa);
                self.phase = Phase::Result;
                self.res_frame = 0;
                println!(
                    "[slg-sandbox] 胜利 outcome=Result → 起 SlgResultScene（count={} score_total={} kill_total={}；fresh 记录/blob 演示写回口径）",
                    w.soa.count, w.score_total, w.kill_total
                );
                if let Some(r) = self.result.as_ref() {
                    println!("[slg-sandbox] {}", r.summary());
                }
            }
            Err(e) => {
                self.failed = Some(format!("SlgResultScene::start 失败：{e}"));
                self.phase = Phase::Done;
            }
        }
    }

    /// 处理一帧：flush 截图 → 步进/输入 → 请求截图 → 返回 sprites 与是否关窗。
    fn frame(&mut self, renderer: &mut Renderer) -> (Vec<SpriteDraw>, bool) {
        // 1) 先取回上一帧请求的截图（若没有 pending 直接返回 false）。
        let _ = self.flush_shot(renderer);

        if let Some(msg) = &self.failed {
            println!("[slg-sandbox] FAIL: {msg}");
            return (Vec::new(), true);
        }

        self.frame = self.frame.wrapping_add(1);
        if self.frame > self.max_frames {
            self.failed = Some(format!("超过 --max-frames {} 仍未完成", self.max_frames));
            return (Vec::new(), true);
        }

        let mut sprites = Vec::new();
        match self.phase {
            Phase::Slg => {
                // 相机输入脚本（docs/185 §4 真机自测；frame 3 = 等待截图之后、自动确认之前）。
                if self.frame == 3 && self.cam_script != "none" {
                    let mut evs: Vec<InputEvent> = Vec::new();
                    match self.cam_script {
                        "orbit" => {
                            for _ in 0..8 {
                                evs.push(InputEvent::Left);
                            }
                            for _ in 0..2 {
                                evs.push(InputEvent::Up);
                            }
                        }
                        "zoom" => {
                            for _ in 0..50 {
                                evs.push(InputEvent::Wheel { delta: -1 });
                            }
                        }
                        "drag" => {
                            evs.push(InputEvent::PointerDown { x: 288.0, y: 452.0 });
                            evs.push(InputEvent::PointerMove { x: 500.0, y: 452.0 });
                            evs.push(InputEvent::PointerUp { x: 500.0, y: 452.0 });
                        }
                        "pan" => {
                            evs.push(InputEvent::PointerDown { x: 351.0, y: 452.0 });
                            evs.push(InputEvent::PointerMove { x: 471.0, y: 452.0 });
                            evs.push(InputEvent::PointerUp { x: 471.0, y: 452.0 });
                        }
                        "toggle" => {
                            evs.push(InputEvent::SlgKey(0x43));
                        }
                        "numpadpan" => {
                            for _ in 0..2 {
                                evs.push(InputEvent::SlgKey(0x62)); // Numpad2：(0,+32)
                            }
                            for _ in 0..2 {
                                evs.push(InputEvent::SlgKey(0x64)); // Numpad4：(+32,0)
                            }
                        }
                        "numpadzoom" => {
                            for _ in 0..20 {
                                evs.push(InputEvent::SlgKey(0x6D));
                            }
                        }
                        "hoverbtn" => {
                            evs.push(InputEvent::PointerMove { x: 385.0, y: 460.0 }); // pgcbt06 (374..394,450..470)
                        }
                        "hoverpad" => {
                            evs.push(InputEvent::PointerMove { x: 288.0, y: 452.0 }); // pgcpad1 (270..307,434..471)
                        }
                        "hoverslot" => {
                            // docs/198：悬停占用槽 0 的图标（MU100，图标 16..42,291..317）→ pgubt1_0f + pgusel。
                            evs.push(InputEvent::PointerMove { x: 25.0, y: 305.0 });
                        }
                        "draghold" => {
                            evs.push(InputEvent::PointerDown { x: 288.0, y: 452.0 });
                            evs.push(InputEvent::PointerMove { x: 500.0, y: 452.0 });
                            self.drag_release_pending = true;
                        }
                        "beamtest" => {
                            // M2 0x1002 真实切片调试（docs/191）：把 MU101 放到 MU201 旁 1500，
                            // 并让随后自动 Confirm 的全军攻击只作用于 MU101（其余保持待机）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_beam_test();
                            }
                        }
                        "lowfuel" => {
                            // docs/197：仅把 MU102/MU103 燃料调低以验证真实 HUD pguem1/2；不改战斗规则。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_low_fuel();
                            }
                        }
                        "hpstates" => {
                            // docs/203：仅调 MU100/MU101/MU102 的 HP 字段显示 _1/_2/_2B（不悬停）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_hp_states();
                            }
                        }
                        "hpstateshover" => {
                            // docs/203：同样三态，并悬停占用槽 0（MU100 中血 → _1f + pgusel）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_hp_states();
                            }
                            evs.push(InputEvent::PointerMove { x: 25.0, y: 305.0 });
                        }
                        "collapse" => {
                            // docs/204：悬停展开底条 pgcbt01（204×7@(218,473)）并点击 → 折叠控制台。
                            evs.push(InputEvent::PointerMove { x: 320.0, y: 476.0 });
                            evs.push(InputEvent::Click { x: 320.0, y: 476.0 });
                        }
                        "collapseexpand" => {
                            // docs/204：先折叠，frame 24（已过 0.25s 换到 pgcbt00）再点击折叠底条重新展开。
                            evs.push(InputEvent::PointerMove { x: 320.0, y: 476.0 });
                            evs.push(InputEvent::Click { x: 320.0, y: 476.0 });
                            self.collapse_expand_pending = true;
                        }
                        "collapseaway" => {
                            // docs/205：先悬停点击折叠，随后把鼠标移开底条 → 折叠态应显示普通 pgcbt00（非 00f）。
                            evs.push(InputEvent::PointerMove { x: 320.0, y: 476.0 });
                            evs.push(InputEvent::Click { x: 320.0, y: 476.0 });
                            self.collapse_away_pending = true;
                        }
                        "cambutton" => {
                            // docs/206：悬停/点击控制台相机按钮 pgcbt02（20×20@(222,450)；悬停 pgcbt02f 22×22@(221,449)）
                            // → sub_42DA20(ctx,0) cam1↔cam2，且该 Click 不得触发 M1 开打。
                            evs.push(InputEvent::PointerMove { x: 232.0, y: 460.0 });
                            evs.push(InputEvent::Click { x: 232.0, y: 460.0 });
                        }
                        "cambuttontwice" => {
                            // docs/207：同一 HUD 相机按钮连续点两次：cam1 → cam2（frame3）→ cam1（frame24）。
                            evs.push(InputEvent::PointerMove { x: 232.0, y: 460.0 });
                            evs.push(InputEvent::Click { x: 232.0, y: 460.0 });
                            self.cambutton_twice_pending = true;
                        }
                        "ratgreen" => {
                            // docs/208：AW 槽 SP 置 100 → 槽1..5 满 SP 绿闪 pgumax1..5.rat 真机目视（其余不改）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_rat_sp_full();
                            }
                        }
                        "horizon" => {
                            // 太空元素真机验收（建议同时 `--camera cam2`）：cam2 初值 pitch=0.35π（俯视 63°）。
                            // 7×Down = cam_rotate(0,-32) → pitch −= 32×0.005 = 0.16 rad/次，
                            // 得 pitch≈−0.02044 rad（抬到地平线上方 1.17°，未触 |p|<0.4π 限位）。
                            // 再 14×Wheel(+1) → cam_zoom(−96)：d' = d·0.904 重复 14 次后夹到 cam2 min=30000。
                            // 原因：不拉近时 planet_01 / frea_01 的 view 深度≈235k/242k > far=188100，会按
                            // 3D 裁剪口径（NDC z∈[0,1]）被远平面裁掉；拉到 30000 后 depth≈145k/152k < far，
                            // 两点同时落在 640×480 逻辑屏内（planet≈(61.7,254.5) 30.9px；flare≈(395.3,153.3) 353.8×176.9px）。
                            // 只用于 debug-tools 真机截图；正式玩法不含本脚本。
                            for _ in 0..7 {
                                evs.push(InputEvent::Down);
                            }
                            for _ in 0..14 {
                                evs.push(InputEvent::Wheel { delta: 1 });
                            }
                        }
                        _ => {}
                    }
                    println!(
                        "[slg-sandbox] frame={} 相机输入脚本 {}（{} 个事件）",
                        self.frame,
                        self.cam_script,
                        evs.len()
                    );
                    if let Some(scene) = self.scene.as_mut() {
                        for ev in evs {
                            scene.handle(ev);
                        }
                    }
                }
                if self.drag_release_pending && self.frame == 12 {
                    self.drag_release_pending = false;
                    println!("[slg-sandbox] frame={} 释放相机手柄拖动（draghold）", self.frame);
                    if let Some(scene) = self.scene.as_mut() {
                        scene.handle(InputEvent::PointerUp { x: 500.0, y: 452.0 });
                    }
                }
                if self.collapse_expand_pending && self.frame == 24 {
                    self.collapse_expand_pending = false;
                    println!("[slg-sandbox] frame={} 点击折叠底条 pgcbt00 重新展开控制台（collapseexpand）", self.frame);
                    if let Some(scene) = self.scene.as_mut() {
                        scene.handle(InputEvent::Click { x: 320.0, y: 476.0 });
                    }
                }
                if self.collapse_away_pending && self.frame == 22 {
                    self.collapse_away_pending = false;
                    println!("[slg-sandbox] frame={} 鼠标移开底条（collapseaway：悬停 f → 普通 pgcbt00）", self.frame);
                    if let Some(scene) = self.scene.as_mut() {
                        scene.handle(InputEvent::PointerMove { x: 100.0, y: 100.0 });
                    }
                }
                if self.cambutton_twice_pending && self.frame == 24 {
                    self.cambutton_twice_pending = false;
                    println!("[slg-sandbox] frame={} 第二次点击 pgcbt02（cambuttontwice：cam2 → cam1）", self.frame);
                    if let Some(scene) = self.scene.as_mut() {
                        scene.handle(InputEvent::Click { x: 232.0, y: 460.0 });
                    }
                }
                // 自动输入（等待态留 4 帧供截图）。
                if !self.auto_fired && self.frame >= AUTO_INPUT_FRAME {
                    if let Some(ev) = self.auto_event() {
                        println!("[slg-sandbox] frame={} 自动注入 {:?}", self.frame, ev);
                        if let Some(scene) = self.scene.as_mut() {
                            scene.handle(ev);
                        }
                        self.auto_fired = true;
                    }
                }
                // 等待态截图（在确认前，scene 仍冻结）。
                if self.frame == 2 && !self.shot_waiting {
                    self.shot_waiting = true;
                    self.request_shot(renderer, format!("slg_{:04x}_01_waiting.png", self.payload));
                }
                if self.frame == 10 && self.auto_fired && !self.shot_after_cmd {
                    self.shot_after_cmd = true;
                    self.request_shot(renderer, format!("slg_{:04x}_02_after_command.png", self.payload));
                }
                let mut want_mid = false;
                let mut want_verdict = false;
                if let Some(scene) = self.scene.as_mut() {
                    scene.tick(1.0 / 60.0);
                    want_mid = self.frame >= MID_SHOT_FRAME
                        && scene.last_code().is_none()
                        && !scene.awaiting_order()
                        && !self.shot_mid;
                    want_verdict = scene.last_code().is_some() && !self.shot_verdict;
                }
                if want_mid {
                    self.shot_mid = true;
                    self.request_shot(renderer, format!("slg_{:04x}_03_mid.png", self.payload));
                }
                if want_verdict {
                    self.shot_verdict = true;
                    self.request_shot(renderer, format!("slg_{:04x}_04_verdict.png", self.payload));
                }
                // 取 outcome（可能在上一段 tick 形成）。
                let out = self.scene.as_mut().and_then(|s| s.take_outcome());
                if let Some(out) = out {
                    self.outcome = Some(out);
                    println!(
                        "[slg-sandbox] frame={} SlgScene outcome={:?} code={:?}",
                        self.frame,
                        out,
                        self.scene.as_ref().and_then(|s| s.last_code())
                    );
                    match out {
                        SlgOutcome::Result => {
                            self.start_result(renderer);
                        }
                        SlgOutcome::Advance | SlgOutcome::GameOver => {
                            if !self.shot_finished {
                                self.shot_finished = true;
                                self.request_shot(
                                    renderer,
                                    format!("slg_{:04x}_05_finished.png", self.payload),
                                );
                            }
                            self.phase = Phase::Done;
                        }
                    }
                }
                if let Some(scene) = self.scene.as_mut() {
                    sprites = scene.sprites(renderer);
                }
            }
            Phase::Result => {
                self.res_frame = self.res_frame.wrapping_add(1);
                let mut want_rest = false;
                let mut want_fade = false;
                let mut want_done = false;
                if let Some(r) = self.result.as_mut() {
                    if self.res_frame == RESULT_REST_FRAME && !self.res_shot_rest {
                        want_rest = true;
                    }
                    r.tick(1.0 / 60.0);
                    if self.res_frame == RESULT_CANCEL_FRAME
                        && !self.res_cancel_sent
                        && matches!(self.auto, AutoInput::Confirm | AutoInput::Click | AutoInput::Esc)
                    {
                        self.res_cancel_sent = true;
                        println!("[slg-sandbox] result frame={} 自动注入 Cancel(ESC)", self.res_frame);
                        r.handle(InputEvent::Cancel);
                    }
                    if self.res_frame == RESULT_FADE_SHOT_FRAME && !self.res_shot_fade {
                        want_fade = true;
                    }
                    if r.is_done() && !self.res_shot_done {
                        want_done = true;
                    }
                }
                if want_rest {
                    self.res_shot_rest = true;
                    self.request_shot(
                        renderer,
                        format!("slg_{:04x}_result_01_resting.png", self.payload),
                    );
                }
                if want_fade {
                    self.res_shot_fade = true;
                    self.request_shot(
                        renderer,
                        format!("slg_{:04x}_result_02_fading.png", self.payload),
                    );
                }
                if want_done {
                    self.res_shot_done = true;
                    self.request_shot(
                        renderer,
                        format!("slg_{:04x}_result_03_done.png", self.payload),
                    );
                }
                let done = self.result.as_ref().is_some_and(|r| r.is_done());
                if let Some(r) = self.result.as_mut() {
                    sprites = r.sprites(renderer);
                }
                if done {
                    println!(
                        "[slg-sandbox] result frame={} is_done → 退出",
                        self.res_frame
                    );
                    self.phase = Phase::Done;
                }
            }
            Phase::Done => {}
        }

        // 2) 都完成后：等最后一张截图的 pending 被下一帧 flush 掉再关窗。
        //    —— 与 adv/title 相同的两条约束：request_capture 在 sprites 前、读回在下一帧。
        let done_now = self.phase == Phase::Done;
        let can_exit = done_now && self.pending_shot.is_none();
        (sprites, can_exit)
    }

    fn input(&mut self, event: InputEvent) {
        if self.auto != AutoInput::None {
            return;
        }
        match self.phase {
            Phase::Slg => {
                if let Some(scene) = self.scene.as_mut() {
                    scene.handle(event);
                }
            }
            Phase::Result => {
                if let Some(r) = self.result.as_mut() {
                    r.handle(event);
                }
            }
            Phase::Done => {}
        }
    }

    fn verdict(&self) -> Result<(), String> {
        if let Some(msg) = &self.failed {
            return Err(msg.clone());
        }
        let Some(out) = self.outcome else {
            return Err(format!("没有拿到 outcome（frame={} phase={:?}）", self.frame, self.phase));
        };
        if !self.expected.accepts(out) {
            return Err(format!(
                "outcome={out:?} 不符合 --expect {}（payload=0x{:04X}）",
                self.expected.name(),
                self.payload
            ));
        }
        Ok(())
    }
}

fn sandbox_run(payload: u16, auto: AutoInput, expected: Expected, max_frames: u64, camera: &'static str, cam_script: &'static str) -> ExitCode {
    println!(
        "[slg-sandbox] 启动：payload=0x{payload:04X} auto={} expect={} max_frames={max_frames} camera={camera} cam_script={cam_script} shots={}",
        auto_name(auto),
        expected.name(),
        crate::modes::shot_dir_from_env().map(|p| p.display().to_string()).unwrap_or_else(|| "(未设 GA_SHOT_DIR)".to_owned())
    );
    let shared: Rc<RefCell<Option<Sandbox>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let input_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);

    // 先把 `App` 建出来、拿句柄（回调闭包拿不到 `&mut App`）。
    let app = App::new("GA - SLG sandbox", (640, 480));
    let exiter = app.exit_handle();

    let app = app.on_ready(Box::new(move |_renderer: &mut Renderer| {
        let mut sb = Sandbox::new(payload, auto, expected, max_frames, cam_script);
        let scene = match sb.assets.as_ref() {
            Some(assets) => SlgScene::start(assets, payload),
            None => Err("没有 Assets 入口".to_owned()),
        };
        match scene {
            Ok(mut scene) => {
                if camera == "cam2" {
                    scene.debug_set_camera_cam2();
                    println!("[slg-sandbox] 调试相机 cam2（docs/182 初值公式；仅看全场景，不是原版首帧路径）");
                }
                println!("[slg-sandbox] SlgScene::start 成功（payload=0x{payload:04X}）");
                println!("[slg-sandbox] {}", scene.summary());
                sb.scene = Some(scene);
            }
            Err(e) => {
                sb.failed = Some(format!("SlgScene::start 失败：{e}"));
                sb.phase = Phase::Done;
            }
        }
        *ready_shared.borrow_mut() = Some(sb);
        Vec::new()
    }));

    let app = app.on_input(Box::new(move |event: InputEvent, _renderer: &mut Renderer| {
        let mut slot = input_shared.borrow_mut();
        if let Some(sb) = slot.as_mut() {
            sb.input(event);
        }
        Vec::new()
    }));

    let app = app.on_frame(Box::new(move |_dt: f32, renderer: &mut Renderer| {
        let mut slot = frame_shared.borrow_mut();
        let Some(sb) = slot.as_mut() else {
            return Vec::new();
        };
        let (sprites, exit_now) = sb.frame(renderer);
        if exit_now {
            exiter.request_exit();
        }
        sprites
    }));

    let run_result = app.run();
    let slot = shared.borrow();
    let Some(sb) = slot.as_ref() else {
        eprintln!("[slg-sandbox] FAIL: on_ready 未建立状态");
        return ExitCode::FAILURE;
    };
    let verdict = sb.verdict();
    let outcome = sb.outcome;
    let frames = sb.frame;
    let shots = sb.shots_written;
    let phase = sb.phase;
    let failed = sb.failed.clone();
    let result_soa = sb.result_soa.clone();
    drop(slot);
    if let Err(e) = run_result {
        eprintln!("[slg-sandbox] FAIL: 窗口循环失败：{e}");
        return ExitCode::FAILURE;
    }
    if let Some(soa) = &result_soa {
        println!(
            "[slg-sandbox] 结果块 count={} arrC={:?} arrF={:?}",
            soa.count, soa.arr_c, soa.arr_f
        );
    }
    match verdict {
        Ok(()) => {
            println!(
                "[slg-sandbox] PASS outcome={:?} phase={:?} frames={frames} shots={shots}（payload=0x{:04X} auto={} expect={}）",
                outcome,
                phase,
                payload,
                auto_name(auto),
                expected.name()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("[slg-sandbox] FAIL: {e}（frames={frames} shots={shots} phase={phase:?} failed={failed:?}）");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------------------
// 纯解析测试（不开窗/不碰资源）
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_parses_hex_with_or_without_prefix() {
        assert_eq!(parse_payload("0x0111").unwrap(), 0x0111);
        assert_eq!(parse_payload("0111").unwrap(), 0x0111);
        assert_eq!(parse_payload("111").unwrap(), 0x0111);
        assert_eq!(parse_payload("0X0121").unwrap(), 0x0121);
        assert!(parse_payload("0x99999").is_err());
        assert!(parse_payload("xyz").is_err());
    }

    #[test]
    fn auto_and_expect_parse_and_defaults() {
        assert_eq!(parse_auto("confirm").unwrap(), AutoInput::Confirm);
        assert_eq!(parse_auto("CLICK").unwrap(), AutoInput::Click);
        assert_eq!(parse_auto("esc").unwrap(), AutoInput::Esc);
        assert_eq!(parse_auto("cancel").unwrap(), AutoInput::Esc);
        assert_eq!(parse_auto("none").unwrap(), AutoInput::None);
        assert!(parse_auto("nope").is_err());
        assert!(Expected::parse("nope").is_err());
        assert_eq!(default_expected(AutoInput::Confirm, 0x0111), Expected::Advance);
        assert_eq!(default_expected(AutoInput::Confirm, 0x0121), Expected::Result);
        assert_eq!(default_expected(AutoInput::Click, 0x0121), Expected::Result);
        assert_eq!(default_expected(AutoInput::Esc, 0x0121), Expected::GameOver);
        assert_eq!(default_expected(AutoInput::None, 0x0111), Expected::Any);
    }

    #[test]
    fn expected_accepts_exact_outcome() {
        assert!(Expected::Advance.accepts(SlgOutcome::Advance));
        assert!(!Expected::Advance.accepts(SlgOutcome::Result));
        assert!(Expected::Result.accepts(SlgOutcome::Result));
        assert!(Expected::GameOver.accepts(SlgOutcome::GameOver));
        assert!(Expected::Any.accepts(SlgOutcome::GameOver));
    }

    #[test]
    fn parse_defaults_and_errors() {
        let none: Vec<String> = Vec::new();
        match parse(&none).unwrap() {
            DebugCmd::SlgSandbox {
                payload,
                auto,
                expect,
                max_frames,
                camera,
                cam_script,
            } => {
                assert_eq!(payload, 0x0111);
                assert_eq!(auto, "confirm");
                assert_eq!(expect, "advance");
                assert_eq!(max_frames, 60 * 60);
                assert_eq!(camera, "cam1");
                assert_eq!(cam_script, "none");
            }
            other => panic!("unexpected {other:?}"),
        }
        let args: Vec<String> = ["--payload", "0x0121", "--auto", "click", "--expect", "result", "--max-frames", "123"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        match parse(&args).unwrap() {
            DebugCmd::SlgSandbox {
                payload,
                auto,
                expect,
                max_frames,
                camera,
                cam_script,
            } => {
                assert_eq!(payload, 0x0121);
                assert_eq!(auto, "click");
                assert_eq!(expect, "result");
                assert_eq!(max_frames, 123);
                assert_eq!(camera, "cam1");
                assert_eq!(cam_script, "none");
            }
            other => panic!("unexpected {other:?}"),
        }
        let bad: Vec<String> = ["--max-frames", "0"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&bad).is_err());
        let bad: Vec<String> = ["--bogus"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&bad).is_err());
        let cam: Vec<String> = ["--camera", "cam2"].iter().map(|s| s.to_string()).collect();
        match parse(&cam).unwrap() {
            DebugCmd::SlgSandbox { camera, .. } => assert_eq!(camera, "cam2"),
            other => panic!("unexpected {other:?}"),
        }
        let bad_cam: Vec<String> = ["--camera", "orbit"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&bad_cam).is_err());
        let script: Vec<String> = ["--cam-script", "orbit"].iter().map(|s| s.to_string()).collect();
        match parse(&script).unwrap() {
            DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "orbit"),
            other => panic!("unexpected {other:?}"),
        }
        let bad_script: Vec<String> = ["--cam-script", "spin"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&bad_script).is_err());
    }
}
