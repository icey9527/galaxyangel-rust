//! `--debug adv-slg`：**正常 AdvScene 驱动到 SLG 的无人值守真机自测**（docs/244）。
//!
//! ```text
//! cargo run --offline -p desktop -- --debug adv-slg
//! target\release\desktop.exe --debug adv-slg --slot 0 --max-frames 20000
//! target\release\desktop.exe --debug adv-slg --no-m          # 对照：不按 M，直接默认 M1
//! target\release\desktop.exe --debug adv-slg --interrupt-frames 600
//! ```
//!
//! # 它测的是哪条路（这条路的每一环都是生产代码）
//!
//! ```text
//! SlotTable/default_save_dir → load_slot(0) = ga01.sav
//!   → AdvSession::start(..., loaded_save = Some(..), returns_to_title = false)
//!        └ AdvanceSession 内部 = prepare_adv_driver（读档续播 0130.scn@PC 2473 / var1 首屏）
//!   → AdvScene::tick（真实 dt，与玩家窗口同一个帧循环）
//!   → [本命令在每个需要 Confirm 的对话页注入 InputEvent::Confirm]
//!   → 真实脚本 0130.scn 第 178-181 行 <9998->IDS3100 + w004=0273 + w101=0104 + \Exit(2)
//!   → AdvScene::start_slg() → 真实 SlgScene（mp01_1_1.tbl，awaiting_order=true，frame=0）
//!   → [注入 SlgKey(0x4D) = 按 M] → SlgScene::debug_preview_load_on_m（真实输入入口，非直接 setup）
//!   → [注入 Confirm] → 真实子集预览跑帧（WE200/WE202，真 3D/真 HUD/无 debug 横幅）
//!   → 自然结束（preview_finished）或 --interrupt-frames 后 [注入 SlgKey(0x08) = Backspace]
//!   → [注入 Confirm] 回 M1 等待（快照恢复：MU201 HP 回 30000、MU103 活着、last_code=None）
//!   → [注入 Confirm] 默认 M1 全军攻击 → code=1 → 回写 blob[19]+750 / blob[21]+6
//!   → finish_slg_to_next_adv_chapter → 0140.scn / IDS0104 → 继续 tick 不崩
//! ```
//!
//! # 三条硬约束（用户明确要求）
//!
//! 1. **绝不使用真实鼠标/键盘**：本文件没有任何 `SetCursorPos` / `mouse_event` /
//!    `keybd_event` / `PostMessage`；所有输入都是进程内 `InputEvent` 直接交给
//!    `AdvSession::handle`（与玩家按键抵达的是**同一个**入口，只是不经过 OS）。
//! 2. **不是 `--debug slg` 的独立沙箱**：上下文永远是真实 `AdvScene`（存档载入 +
//!    `AdvScene::tick`/`handle`），SLG 由脚本 `\Exit(2)` 起出来，不是 `SlgScene::start` 直起。
//! 3. **不影响默认局/旧 debug 子命令/`--slg-preview`**：本文件只在
//!    `--debug adv-slg` 时被调用（`modes/debug/mod.rs` 一条分派臂）。
//!
//! # 与 `--debug slg` 沙箱的差别（为什么不能复用 `Sandbox`）
//!
//! | 项 | `--debug slg`（`debug/slg.rs` 的 `Sandbox`） | 本命令 |
//! |---|---|---|
//! | 上下文 | 直接 `SlgScene::start` | 真实 `AdvSession` → `AdvScene::tick` → `start_slg` |
//! | 时间 | 固定 1/60 模拟帧 | **真实墙钟 dt**（`App::on_frame` 给的 dt，与玩家窗口同源） |
//! | 音效 | `Sandbox::drain_sfx_events` 自己消费 | `AdvScene::tick` 的 SLG 分支（docs/242 泵） |
//! | 输入 | 沙箱按帧号注入 | 本命令的状态机按**观测到的状态**注入 |
//! | 截图 | 固定的 5 张 + 相机脚本额外图 | 关键阶段图（等待/M 装载/预览中/结束/回 M1/M1 判定/回 ADV） |
//!
//! 渲染与截图**复用**同一套 rt-gfx 路径（`Renderer::request_capture` +
//! `modes::save_captured_frame`），没有复制任何渲染细节。

use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::cell::RefCell;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw};

use super::{present, scan, value, DebugCmd};
use crate::adv_text::GameMode;
use crate::modes::adv::{AdvSession, AdvSlgProbe};
use crate::modes::title::saveload::{default_save_dir, load_slot};

// ---------------------------------------------------------------------------
// 参数
// ---------------------------------------------------------------------------

/// 自动推进 ADV 时，每隔多少帧注入一次 `Confirm`。
///
/// 为什么要「每隔几帧」而不是每帧：一屏对白要两次确认（第一次补完打字机、第二次进下一页），
/// 并且 `\gFade(0,0,2.0)` 的 2 秒转场期间输入会被明确拒绝（`[转场] … 暂不推进`）。
/// 12 帧 ≈ 0.2 s @60fps，足够打字机推进，也不会把「同一个拒绝」刷屏。
const ADV_CONFIRM_EVERY: u64 = 12;

/// 进 SLG 后等多少帧再拍等待态图（HUD 淡入 / RAT 计时，见 docs/242 §1.5）。
const SLG_SETTLE_FRAMES: u64 = 40;

/// 按 M 之后等多少帧再拍「已装载」图（装载日志 + HUD 重绘签名）。
const M_SETTLE_FRAMES: u64 = 20;

/// 预览返回 / M1 开始前的稳定帧数（让快照恢复后的 HUD/相机重绘一帧）。
const RETURN_SETTLE_FRAMES: u64 = 20;

/// 预览自然结束后再 tick 多少帧才收尾（留 1 帧给结束图落盘）。
const AFTER_DONE_FRAMES: u64 = 60;

/// 跳章后等多少帧再拍回 ADV 图。
///
/// 为什么要等：`finish_slg_to_next_adv_chapter` 落到 0140.scn 后同一帧继续取指，
/// 实测立刻又被剧本转到 `9999.scn`（IDS2000 章节转场）——那一瞬间是**淡出黑帧**。
/// 立刻拍只能拿到全黑图，证明不了「ADV 真的活了」。等转场淡入铺开再拍才有画面。
const ADV_AFTER_SHOT_FRAMES: u64 = 90;

/// 默认帧上限（真实墙钟下：预览约 55 s + M1 约 10 s，60fps 约 4000 帧；留足余量）。
const DEFAULT_MAX_FRAMES: u64 = 20_000;

/// 预览中段的截图时点（`battle_elapsed` 秒；真实子集的首次开火/命中都在 1~3 s 之间）。
const PREVIEW_MID_AT: f32 = 1.0;

/// 解析后的运行参数。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Opts {
    /// 存档槽（0 = `ga01.sav`）。
    pub(crate) slot: usize,
    /// `--no-m`：不按 M，验证「默认 M1 直通」的对照路径。
    pub(crate) no_m: bool,
    /// docs/251：`--realjudge`：SLG 等待态**直接装载 `m2realjudge` 路线**（真实战斗 + 真实判定），
    /// 然后 Confirm 开打 → 等 judge 出 code → 真 finalize → outcome → 回写 → 跳章。
    ///
    /// 与 `--no-m` 的默认 M1 直通、以及默认的「M 键预览 → 返回 M1」是三条**互斥**的路线，
    /// 解析期就拒绝组合。装载走 `SlgScene::debug_m2realjudge_setup()`（与
    /// `--debug slg --cam-script m2realjudge` 同一条 debug 夹具入口，**不新增任何输入键**）。
    pub(crate) realjudge: bool,
    /// docs/252：`--loss`（**必须**与 `--realjudge` 同用）：把装载的路线换成
    /// `m2realjudgeloss`（= realjudge + **显式调试压制双方 M1 占位伤害**）→ 12 个 EF 永不全灭
    /// → 900 s 到 → **code 6 负** → GameOver → type 17 回标题/干净退出；
    /// 断言「失败不写存档」（`victory_write=None`、存档 blob 逐字节不变）。
    pub(crate) loss: bool,
    /// docs/251：`--realjudge` 下的 `--time-scale N`（每个渲染帧跑 N 个 1/60s 子步；
    /// 通过 `SlgScene::debug_set_time_scale` 只对 `m2realjudge` 生效）。**调试加速，非原版**。
    pub(crate) time_scale: u32,
    /// `Some(n)`：预览跑 n 帧后按 Backspace 中途返回（不跑完整个预览）。
    pub(crate) interrupt_frames: Option<u64>,
    /// 渲染帧上限（防挂死）。
    pub(crate) max_frames: u64,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            slot: 0,
            no_m: false,
            realjudge: false,
            loss: false,
            time_scale: 1,
            interrupt_frames: None,
            max_frames: DEFAULT_MAX_FRAMES,
        }
    }
}

/// 解析 `--debug adv-slg [--slot N] [--no-m] [--realjudge [--loss] [--time-scale N]] [--interrupt-frames N] [--max-frames N]`。
pub(super) fn parse(args: &[String]) -> Result<DebugCmd, String> {
    scan(
        "adv-slg",
        args,
        &["--slot", "--max-frames", "--interrupt-frames", "--time-scale"],
        &["--no-m", "--realjudge", "--loss"],
        0,
    )?;
    let slot = match value(args, "--slot")? {
        Some(raw) => raw
            .parse::<usize>()
            .map_err(|_| format!("--debug adv-slg: --slot 需要 0..11 的数字，拿到 {raw:?}"))?,
        None => 0,
    };
    if slot > 11 {
        return Err(format!(
            "--debug adv-slg: --slot 越界（0..11 对应 ga01..ga12.sav），拿到 {slot}"
        ));
    }
    let interrupt_frames = match value(args, "--interrupt-frames")? {
        Some(raw) => {
            let n = raw.parse::<u64>().map_err(|_| {
                format!("--debug adv-slg: --interrupt-frames 需要正整数，拿到 {raw:?}")
            })?;
            if n == 0 {
                return Err("--debug adv-slg: --interrupt-frames 必须 > 0".to_owned());
            }
            Some(n)
        }
        None => None,
    };
    let max_frames = match value(args, "--max-frames")? {
        Some(raw) => {
            let n = raw.parse::<u64>().map_err(|_| {
                format!("--debug adv-slg: --max-frames 需要正整数，拿到 {raw:?}")
            })?;
            if n == 0 {
                return Err("--debug adv-slg: --max-frames 必须 > 0".to_owned());
            }
            n
        }
        None => DEFAULT_MAX_FRAMES,
    };
    // docs/251：`--realjudge` 与 `--no-m` 互斥（两条路线都要「SLG 等待态之后怎么开打」的决定权）。
    let realjudge = present(args, "--realjudge");
    let no_m = present(args, "--no-m");
    // docs/252：`--loss` 把 `--realjudge` 的路线换成 `m2realjudgeloss`（失败分支取证）。
    let loss = present(args, "--loss");
    if loss && !realjudge {
        return Err(
            "--debug adv-slg: --loss 必须与 --realjudge 同用（它只是把该路线换成 m2realjudgeloss）"
                .to_owned(),
        );
    }
    if no_m && loss {
        return Err("--debug adv-slg: --loss 与 --no-m 互斥（前者走真实判定失败分支，后者走默认 M1 直通）".to_owned());
    }
    if realjudge && no_m {
        return Err(
            "--debug adv-slg: --realjudge 与 --no-m 互斥（前者装载真实战斗+真实判定，后者走默认 M1 直通）"
                .to_owned(),
        );
    }
    let time_scale = match value(args, "--time-scale")? {
        Some(raw) => raw
            .parse::<u32>()
            .ok()
            .filter(|n| *n >= 1 && *n <= crate::modes::slg::MAX_TIME_SCALE)
            .ok_or_else(|| {
                format!(
                    "--debug adv-slg: --time-scale 需要 1..={} 的整数，拿到 {raw:?}",
                    crate::modes::slg::MAX_TIME_SCALE
                )
            })?,
        None => 1,
    };
    if time_scale != 1 && !realjudge {
        return Err(format!(
            "--debug adv-slg: --time-scale 只对 --realjudge 生效（保证默认 M1/预览路线逐帧回归）"
        ));
    }
    if realjudge && interrupt_frames.is_some() {
        return Err(
            "--debug adv-slg: --realjudge 无“中途返回 M1”语义（真结算），不能配 --interrupt-frames"
                .to_owned(),
        );
    }
    Ok(DebugCmd::AdvSlg {
        slot,
        no_m,
        realjudge,
        loss,
        time_scale,
        interrupt_frames,
        max_frames,
    })
}

// ---------------------------------------------------------------------------
// 纯逻辑状态机（单测直接打这张表，不需要窗口/GPU/存档）
// ---------------------------------------------------------------------------

/// 自动驱动的阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 推进真实 ADV，直到 `\Exit(2)` 起出 SLG。
    ToSlg,
    /// SLG 等待态（`awaiting_order=true`、`frame=0`）：拍等待图，然后按 M（或 `--no-m` 直接进 M1）。
    SlgWaiting,
    /// docs/251（仅 `--realjudge`）：已装载 `m2realjudge`，等玩家侧 Confirm 开打（真实战斗 + 真实判定）。
    RealJudgeLoaded,
    /// docs/251（仅 `--realjudge`）：真实战斗在跑，等 judge 出 code（`last_code` 出现）。
    RealJudgeRunning,
    /// docs/252（仅 `--realjudge --loss`）：judge 判出 code=6（负）后等真结算把 SLG 出栈
    /// （`apply_slg_outcome` → GameOver → type 17 交还宿主），然后做失败分支断言。
    RealJudgeLossSettled,
    /// 已注入 M，等 `preview_loaded`（仍 `awaiting`）。
    MLoaded,
    /// 预览在跑（真实子集帧）。
    PreviewRunning,
    /// 预览返回 M1 等待（Confirm 返回或 Backspace 返回）。
    PreviewReturn,
    /// 恢复后的 M1 等待：拍图 → 注入 Confirm 开打。
    M1Start,
    /// 默认 M1 跑帧，等 `code=1` / 脚本跳章。
    M1Running,
    /// 已跳 0140.scn / IDS0104：拍回 ADV 图。
    BackToAdv,
    /// 收尾：再多 tick 若干帧证明不崩。
    VerifyDone,
    /// 结束。
    Done,
}

/// 状态机输出的一条指令（运行时负责真正执行）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cmd {
    /// 进程内注入一个输入事件（`AdvSession::handle`；**不经过 OS**）。
    Inject(InputEvent),
    /// docs/251（仅 `--realjudge`）：直接对 SLG 装载 `m2realjudge` 规则层夹具。
    ///
    /// 为什么不是注入某个键：本路线**不发明玩家按键**（原版没有“真实判定开关”这种键），
    /// 装载点与 `--debug slg --cam-script m2realjudge` 完全同一条调用
    /// （`SlgScene::debug_m2realjudge_setup` + `debug_m2approach_view`），只作用于 debug 夹具层。
    LoadRealJudge,
    /// docs/252（仅 `--realjudge --loss`）：装载 `m2realjudgeloss`（realjudge + 占位伤害压制）。
    LoadRealJudgeLoss,
    /// 请求截一张图（名字见 [`Auto::shot_name`]）。
    Shot(String),
    /// 本阶段失败（打印原因、退出码非 0）。
    Fail(String),
    /// 全部通过，可以收尾退出。
    Finish,
}

/// 一帧的观测（由 [`AdvSlgProbe`] 转成，单测里可以手搓）。
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Obs {
    pub(crate) slg_present: bool,
    pub(crate) awaiting: bool,
    pub(crate) slg_frame: u64,
    pub(crate) preview_loaded: bool,
    pub(crate) preview_finished: bool,
    pub(crate) battle_elapsed: f32,
    pub(crate) last_code: Option<u8>,
    /// docs/259：SLG 出栈那一刻（`apply_slg_outcome`）的判定快照。只有出栈后才有值；
    /// 高倍 `--time-scale` 下「判出 code + 0.6 s 收尾 + 出栈」落在同一渲染帧时，探针的
    /// `slg_present`/`last_code` 取不到在屏判定帧，loss 分支用这里的快照兜底（断言不放宽）。
    pub(crate) last_code_on_exit: Option<u8>,
    pub(crate) win_on_exit: Option<bool>,
    pub(crate) elapsed_on_exit: f32,
    /// docs/251：胜负位（原版 `ctx+12684` 等价物；`m2realjudge` 真结算后才有值）。
    pub(crate) win: Option<bool>,
    /// docs/251：SLG 是否已 finalize（`finished`）。
    pub(crate) finished: bool,
    pub(crate) ef_alive: usize,
    pub(crate) aw_alive: usize,
    /// `MU201` 当前 HP（预览/战斗的击毁帧判据）。
    pub(crate) mu201_hp: i64,
    pub(crate) mu201_alive: bool,
    /// docs/245：`MU101` 当前 HP/alive（MU201 槽0 WE670 还击的目标；被击毁也走预览结束路径）。
    pub(crate) mu101_hp: i64,
    pub(crate) mu101_alive: bool,
    /// docs/245：预览结束时被击毁的是不是 MU101（`None` = 未结束/非预览）。
    pub(crate) preview_mu101_destroyed: Option<bool>,
    /// docs/245：WE670 真实统计 `(发弹, 命中, 最近一次命中伤害, MU101 是否已被 WE670 击毁)`。
    pub(crate) we670: Option<(u64, u64, Option<i64>, bool)>,
    pub(crate) script: String,
    pub(crate) jumps_has_0104: bool,
    pub(crate) adv_ended: bool,
    pub(crate) title_requested: bool,
}

impl Obs {
    pub(crate) fn from_probe(p: &AdvSlgProbe) -> Self {
        Self {
            slg_present: p.slg_present,
            awaiting: p.awaiting,
            slg_frame: p.slg_frame,
            preview_loaded: p.preview_loaded,
            preview_finished: p.preview_finished,
            battle_elapsed: p.battle_elapsed,
            last_code: p.last_code,
            last_code_on_exit: p.last_code_on_exit,
            win_on_exit: p.win_on_exit,
            elapsed_on_exit: p.elapsed_on_exit,
            win: p.win,
            finished: p.finished,
            ef_alive: p.ef_alive,
            aw_alive: p.aw_alive,
            mu201_hp: p.mu201.map(|(h, _)| h).unwrap_or(-1),
            mu201_alive: p.mu201.map(|(_, a)| a).unwrap_or(false),
            mu101_hp: p.mu101.map(|(h, _)| h).unwrap_or(-1),
            mu101_alive: p.mu101.map(|(_, a)| a).unwrap_or(false),
            preview_mu101_destroyed: p.preview_mu101_destroyed,
            we670: p.we670.map(|(f, h, _, d, k)| (f, h, d, k)),
            script: p.script.clone(),
            jumps_has_0104: p.jumps.iter().any(|j| j.contains("IDS0104")),
            adv_ended: p.adv_ended,
            title_requested: p.title_requested,
        }
    }

    /// 是否已经跳到下一章（`0140.scn` / `IDS0104`，docs/177 §7.2）——M1 `code=1` 的 `type 1` 落点。
    ///
    /// ⚠ 判据用**驱动层跳转台账**（`jumps` 里出现 `IDS0104`）而不是「当前 `script` 恰好叫 0140.scn」：
    /// 实测 `finish_slg_to_next_adv_chapter` 跳到 0140 之后，同一帧的 `advance()` 会继续取指，
    /// 很快又按剧本跳到 `9999.scn`（IDS2000 章节转场）。用脚本名判会在「刚好多跑了几帧」时假红。
    fn back_to_next_chapter(&self) -> bool {
        self.jumps_has_0104 || self.script.starts_with("0140")
    }
}

/// 自动驱动状态机：**只依赖观测**，不碰窗口/GPU/文件。
///
/// 为什么把它单独抽出来：真机跑一轮约 60~90 秒，无法在单测里跑；
/// 而「等待 SLG → 注入 M → 等装载 → Confirm → 预览 → 返回 → Confirm → M1 → 跳章」
/// 这条推进链才是最容易写错的地方（漏一次输入 = 永久卡住、多发一次 Confirm = 跳过阶段）。
/// 抽成纯函数后可以用合成观测序列把每一步钉死。
#[derive(Debug, Clone)]
pub(crate) struct Pilot {
    pub(crate) phase: Phase,
    /// 本阶段已过帧数（进入阶段的第一帧 = 1）。
    pub(crate) phase_frames: u64,
    /// 全局帧数（`--max-frames` 判据）。
    pub(crate) total_frames: u64,
    max_frames: u64,
    no_m: bool,
    /// docs/251：`--realjudge`（真实战斗 + 真实判定；与 `no_m` 互斥，解析期已保证）。
    realjudge: bool,
    /// docs/252：`--realjudge --loss`（失败分支：900s → code 6 → GameOver → type 17）。
    loss: bool,
    /// docs/259：`--time-scale`（只用于观测日志写明倍率，不参与判定）。
    time_scale: u32,
    /// docs/251：`--realjudge` 下**在屏时观测到**的判定 code / 胜负位 / 战斗时长。
    ///
    /// 为什么要在屏时抓：SLG 出栈（跳章）后 `scene.slg` 为 `None`，probe 取不到 `last_code`，
    /// 于是 verdict 断言只能在"SLG 还在屏、judge 刚判出"那一刻取值。`None` = 本局没判出。
    observed_code: Option<u8>,
    observed_win: Option<bool>,
    observed_elapsed: f32,
    /// docs/259：上面的 `observed_*` 是否取自 **SLG 出栈快照**（`last_code_on_exit`）。
    /// `true` = 高倍 `--time-scale` 下没有任何可用的在屏判定帧 → 04 截图跳过；
    /// 断言仍严格比 `Some(6)` / `Some(false)`（只改变取证来源，不放松判据）。
    pub(crate) observed_at_exit: bool,
    interrupt_frames: Option<u64>,
    /// M 键只按一次。
    m_pressed: bool,
    /// 预览中段图只拍一次。
    mid_shot_done: bool,
    /// MU201 被击毁那一帧只拍一次（预览的「战果」证据：目标真被击毁，不是只有 HUD 提示）。
    kill_shot_done: bool,
    /// 是否见过 `preview_finished`（决定返回 M1 要不要再注入 Confirm）。
    finished_seen: bool,
    /// 收尾计数。
    done_frames: u64,
    /// 已经发过的截图标签（去重，避免同一阶段重复拍）。
    shot_tags: Vec<&'static str>,
    finished: bool,
}

impl Pilot {
    pub(crate) fn new(opts: &Opts) -> Self {
        Self {
            phase: Phase::ToSlg,
            phase_frames: 0,
            total_frames: 0,
            max_frames: opts.max_frames,
            no_m: opts.no_m,
            realjudge: opts.realjudge,
            loss: opts.loss,
            time_scale: opts.time_scale,
            observed_code: None,
            observed_win: None,
            observed_elapsed: 0.0,
            observed_at_exit: false,
            interrupt_frames: opts.interrupt_frames,
            m_pressed: false,
            mid_shot_done: false,
            kill_shot_done: false,
            finished_seen: false,
            done_frames: 0,
            shot_tags: Vec::new(),
            finished: false,
        }
    }

    fn goto(&mut self, phase: Phase) {
        if self.phase != phase {
            println!(
                "[adv-slg] 阶段 {} → {}（全局帧 {}）",
                phase_name(self.phase),
                phase_name(phase),
                self.total_frames
            );
        }
        self.phase = phase;
        self.phase_frames = 0;
    }

    fn shot(&mut self, tag: &'static str) -> Option<Cmd> {
        if self.shot_tags.contains(&tag) {
            return None;
        }
        self.shot_tags.push(tag);
        Some(Cmd::Shot(tag.to_owned()))
    }

    /// 推进一帧：返回本帧要执行的指令（0..n 条）。
    pub(crate) fn decide(&mut self, o: &Obs) -> Vec<Cmd> {
        self.total_frames = self.total_frames.saturating_add(1);
        self.phase_frames = self.phase_frames.saturating_add(1);
        if self.total_frames > self.max_frames {
            return vec![Cmd::Fail(format!(
                "超过 --max-frames {}（停在阶段 {}）",
                self.max_frames,
                phase_name(self.phase)
            ))];
        }
        if self.finished {
            return vec![Cmd::Finish];
        }
        // 任何阶段：ADV 若已经请求回标题（GameOver 的 CleanExit/ReturnToTitle），直接失败。
        // docs/252：`--loss` 路线**预期**就是 GameOver → type 17 交还宿主，不算失败。
        if o.title_requested && self.phase != Phase::Done && !self.loss {
            return vec![Cmd::Fail(
                "ADV 请求回标题（SLG 走了 GameOver/\\Exit(4)）—— 全链路失败".to_owned(),
            )];
        }
        match self.phase {
            Phase::ToSlg => {
                if o.slg_present {
                    self.goto(Phase::SlgWaiting);
                    return Vec::new();
                }
                if o.adv_ended {
                    return vec![Cmd::Fail(
                        "ADV 已演完/卡住但没有起出 SLG（没走到 \\Exit(2)）".to_owned(),
                    )];
                }
                if self.total_frames % ADV_CONFIRM_EVERY == 0 {
                    return vec![Cmd::Inject(InputEvent::Confirm)];
                }
                Vec::new()
            }
            Phase::SlgWaiting => {
                if !o.slg_present {
                    return vec![Cmd::Fail("SLG 意外出栈（等待态消失）".to_owned())];
                }
                if self.phase_frames <= SLG_SETTLE_FRAMES {
                    if self.phase_frames == SLG_SETTLE_FRAMES {
                        if let Some(c) = self.shot("01_slg_waiting") {
                            return vec![c];
                        }
                    }
                    return Vec::new();
                }
                if self.realjudge {
                    // docs/251：装载 `m2realjudge`（真实战斗 + 真实判定）。先拍等待图，再装载；
                    // 装载后**仍 awaiting**（不自动开打），由下一阶段 Confirm 开始真实战斗。
                    self.goto(Phase::RealJudgeLoaded);
                    // docs/252：`--loss` 换装载 `m2realjudgeloss`（+ 显式调试压制占位伤害）。
                    if self.loss {
                        return vec![Cmd::LoadRealJudgeLoss];
                    }
                    return vec![Cmd::LoadRealJudge];
                }
                if self.no_m {
                    self.goto(Phase::M1Start);
                    // 下一帧 M1Start 再发 Confirm（stage 首帧 = 1）。
                    return Vec::new();
                }
                if !self.m_pressed {
                    self.m_pressed = true;
                    self.goto(Phase::MLoaded);
                    return vec![Cmd::Inject(InputEvent::SlgKey(0x4D))];
                }
                Vec::new()
            }
            Phase::MLoaded => {
                // docs/251：这一段只走默认 M 键预览路线（`--realjudge` 走 RealJudgeLoaded）。
                if !o.slg_present || !o.awaiting {
                    return vec![Cmd::Fail(format!(
                        "按 M 后 SLG 不在等待态（slg={} awaiting={} preview={}）",
                        o.slg_present, o.awaiting, o.preview_loaded
                    ))];
                }
                if !o.preview_loaded {
                    if self.phase_frames > 120 {
                        return vec![Cmd::Fail(
                            "按 M 后 120 帧内没有装载预览（preview_loaded 恒 false）".to_owned(),
                        )];
                    }
                    return Vec::new();
                }
                if self.phase_frames >= M_SETTLE_FRAMES {
                    if let Some(c) = self.shot("02_m_loaded") {
                        return vec![c];
                    }
                    self.goto(Phase::PreviewRunning);
                    return vec![Cmd::Inject(InputEvent::Confirm)];
                }
                Vec::new()
            }
            // docs/251（仅 `--realjudge`）：已装载 `m2realjudge`，仍 awaiting；拍装载图后
            // 注入 Confirm 开启真实战斗（走 `SlgScene::handle(Confirm)` → `issue_all_attack`
            // 的 realjudge 分支：**只启动真实任务 + 给其余 17 个单位下 M1 占位攻击令**）。
            Phase::RealJudgeLoaded => {
                if !o.slg_present || !o.awaiting {
                    return vec![Cmd::Fail(format!(
                        "装载 m2realjudge 后 SLG 不在等待态（slg={} awaiting={} preview={}）",
                        o.slg_present, o.awaiting, o.preview_loaded
                    ))];
                }
                if !o.preview_loaded {
                    if self.phase_frames > 120 {
                        return vec![Cmd::Fail(
                            "装载 m2realjudge 后 120 帧内 preview_loaded 恒 false（未装载）".to_owned(),
                        )];
                    }
                    return Vec::new();
                }
                if self.phase_frames >= M_SETTLE_FRAMES {
                    if let Some(c) = self.shot("02_realjudge_loaded") {
                        return vec![c];
                    }
                    self.goto(Phase::RealJudgeRunning);
                    return vec![Cmd::Inject(InputEvent::Confirm)];
                }
                Vec::new()
            }
            // docs/251（仅 `--realjudge`）：真实战斗 + 真实判定在跑。观测 `last_code`（judge 真值）。
            // 判出后**不再注入任何输入**：让 SLG 自己走 0.6s 收尾 → finalize → outcome →
            // `AdvScene::apply_slg_outcome` → 回写/跳章；到 BackToAdv 由后面的公共断言核对。
            Phase::RealJudgeRunning => {
                // docs/252（`--loss`）：失败分支。judge 判出（必须 code=6 负）后等真结算把 SLG
                // 出栈（`apply_slg_outcome` → GameOver → type 17 → 回标题/干净退出）。
                if self.loss {
                    // docs/259：高倍 `--time-scale`（如 64×）下一次 `AdvScene::tick` 可连跑
                    // 「判出 code + 0.6 s 收尾（约 37 子步）+ SLG 出栈」，探针可能整帧都采不到
                    // `slg_present && last_code=Some(6)`。`apply_slg_outcome` 已在出栈那一刻
                    // 把 `(last_code, win_bit, battle_elapsed)` 记进出栈快照；这里用快照兜底，
                    // 并如实记录「无在屏判定帧 → 跳过 04 截图」。**断言不放宽**：
                    // check_after_tick 的 loss_code6 仍要求 `Some(6)` && `Some(false)`。
                    if !o.slg_present && self.observed_code.is_none() {
                        let Some(code) = o.last_code_on_exit else {
                            return vec![Cmd::Fail(
                                "m2realjudgeloss：SLG 在判出前出栈（未形成失败结算；出栈快照 last_code=None）"
                                    .to_owned(),
                            )];
                        };
                        self.observed_code = Some(code);
                        self.observed_win = o.win_on_exit;
                        self.observed_elapsed = o.elapsed_on_exit;
                        self.observed_at_exit = true;
                        println!(
                            "[adv-slg] m2realjudgeloss 出栈快照：code={code} win={:?} battle_elapsed={:.3}s（{}× 无在屏判定帧：判定与 0.6s 收尾/出栈落在同一渲染帧 → 跳过 04_realjudge_loss_verdict 截图；断言仍要求 code=6/win=false）",
                            o.win_on_exit, o.elapsed_on_exit, self.time_scale
                        );
                        self.goto(Phase::RealJudgeLossSettled);
                        return Vec::new();
                    }
                    if let Some(code) = o.last_code {
                        self.observed_code = Some(code);
                        self.observed_win = o.win;
                        self.observed_elapsed = o.battle_elapsed;
                        if let Some(c) = self.shot("04_realjudge_loss_verdict") {
                            println!(
                                "[adv-slg] m2realjudgeloss 判定：code={code} win={:?} battle_elapsed={:.3}s（等 0.6s 收尾 → finalize → GameOver）",
                                o.win, o.battle_elapsed
                            );
                            return vec![c];
                        }
                        self.goto(Phase::RealJudgeLossSettled);
                        return Vec::new();
                    }
                    // docs/259：在屏采到 code 的那一帧，tick 里 SLG 可能已完成 0.6 s 收尾并出栈；
                    // 下一帧观测是 `slg_present=false` / `last_code=None` 但 `observed_code=Some`
                    // （首条 Fail 不命中、`last_code` 分支也不命中）。旧逻辑会停在本阶段空转到
                    // `--max-frames`（64× 复现到的第二种假 FAIL）→ 按观测转进收尾阶段等 05。
                    if self.observed_code.is_some() && !o.slg_present {
                        self.goto(Phase::RealJudgeLossSettled);
                        return Vec::new();
                    }
                    if !self.mid_shot_done && o.battle_elapsed >= PREVIEW_MID_AT {
                        self.mid_shot_done = true;
                        if let Some(c) = self.shot("03_realjudge_loss_combat") {
                            return vec![c];
                        }
                    }
                    return Vec::new();
                }
                if !o.slg_present {
                    return vec![Cmd::Fail("m2realjudge 战斗中 SLG 无提示出栈".to_owned())];
                }
                if let Some(code) = o.last_code {
                    if let Some(c) = self.shot("04_realjudge_verdict") {
                        println!(
                            "[adv-slg] m2realjudge 判定：code={code} win={:?} finished={} battle_elapsed={:.3}s（继续等 finalize/outcome/回写/跳章）",
                            o.win, o.finished, o.battle_elapsed
                        );
                        return vec![c];
                    }
                    // 记下**观测到的真 code**（SLG 出栈后 probe 就取不到了；verdict 断言用它）。
                    self.observed_code = Some(code);
                    self.observed_win = o.win;
                    self.observed_elapsed = o.battle_elapsed;
                    self.goto(Phase::M1Running);
                    return Vec::new();
                }
                // 战斗中段图（只拍一次）：真实 3D + HUD（预览皮肤）+ 我方/敌方存活。
                if !self.mid_shot_done && o.battle_elapsed >= PREVIEW_MID_AT {
                    self.mid_shot_done = true;
                    if let Some(c) = self.shot("03_realjudge_combat") {
                        return vec![c];
                    }
                }
                Vec::new()
            }
            // docs/252（`--realjudge --loss`）：judge 判出 code=6 后，等真结算把 SLG 出栈
            // （`apply_slg_outcome` → GameOver → type 17 交还宿主），然后收尾做失败分支断言。
            Phase::RealJudgeLossSettled => {
                if o.slg_present {
                    if self.phase_frames > 600 {
                        return vec![Cmd::Fail(
                            "m2realjudgeloss：判出后 600 帧内 SLG 未出栈（真结算/GameOver 未发生）"
                                .to_owned(),
                        )];
                    }
                    return Vec::new();
                }
                // SLG 已出栈：拍一张交还宿主的图，然后进收尾（断言在 check_after_tick）。
                if let Some(c) = self.shot("05_realjudge_loss_gameover") {
                    return vec![c];
                }
                self.goto(Phase::VerifyDone);
                Vec::new()
            }
            Phase::PreviewRunning => {
                if !o.slg_present {
                    return vec![Cmd::Fail("预览中 SLG 突然出栈".to_owned())];
                }
                if let Some(n) = self.interrupt_frames {
                    if self.phase_frames >= n {
                        let mut out = Vec::new();
                        if let Some(c) = self.shot("04_preview_interrupted") {
                            out.push(c);
                        }
                        out.push(Cmd::Inject(InputEvent::SlgKey(0x08)));
                        self.goto(Phase::PreviewReturn);
                        return out;
                    }
                }
                if o.preview_finished {
                    self.finished_seen = true;
                    self.goto(Phase::PreviewReturn);
                    return self.shot("05_preview_finished").into_iter().collect();
                }
                // docs/245：击毁帧判据从「MU201 死了」扩成「**任意一方**死了」——MU201 槽0 WE670
                // 还击 MU101 也是本预览的合法战果（谁先死按真实结果，不预设）。
                let mu201_dead = !o.mu201_alive && o.mu201_hp <= 0;
                let mu101_dead = o
                    .preview_mu101_destroyed
                    .unwrap_or(false)
                    || (!o.mu101_alive && o.mu101_hp <= 0);
                if !self.kill_shot_done && (mu201_dead || mu101_dead) {
                    self.kill_shot_done = true;
                    if let Some(c) = self.shot("04_preview_kill") {
                        return vec![c];
                    }
                }
                if !self.mid_shot_done && o.battle_elapsed >= PREVIEW_MID_AT {
                    self.mid_shot_done = true;
                    if let Some(c) = self.shot("03_preview_combat") {
                        return vec![c];
                    }
                }
                Vec::new()
            }
            Phase::PreviewReturn => {
                // docs/251：这一段只走「M 键预览 → 返回 M1」路线（`--realjudge` 不会进这里）。
                if self.phase_frames == 1 && self.finished_seen {
                    // 自然结束帧：Enter/左键返回 M1 等待（docs/241）。
                    return vec![Cmd::Inject(InputEvent::Confirm)];
                }
                if !o.slg_present {
                    return vec![Cmd::Fail("预览返回后 SLG 不在屏".to_owned())];
                }
                if o.preview_loaded {
                    if self.phase_frames > 120 {
                        return vec![Cmd::Fail(
                            "预览返回后 120 帧内仍在预览态（恢复失败）".to_owned(),
                        )];
                    }
                    return Vec::new();
                }
                if !o.awaiting || o.slg_frame != 0 {
                    if self.phase_frames > 120 {
                        return vec![Cmd::Fail(format!(
                            "预览返回后未恢复 M1 等待（awaiting={} frame={}）",
                            o.awaiting, o.slg_frame
                        ))];
                    }
                    return Vec::new();
                }
                if self.phase_frames >= RETURN_SETTLE_FRAMES {
                    if let Some(c) = self.shot("06_m1_waiting") {
                        return vec![c];
                    }
                    self.goto(Phase::M1Start);
                }
                Vec::new()
            }
            Phase::M1Start => {
                // 同一帧里「注入 Confirm + 换到 M1Running」：M1Start 本身没有要等的东西，
                // 拖到下一帧只会让测试和日志多一个空转步骤（也更容易数错帧）。
                if self.phase_frames == 1 {
                    self.goto(Phase::M1Running);
                    return vec![Cmd::Inject(InputEvent::Confirm)];
                }
                self.goto(Phase::M1Running);
                Vec::new()
            }
            Phase::M1Running => {
                if o.back_to_next_chapter() {
                    self.goto(Phase::BackToAdv);
                    return Vec::new();
                }
                if !o.slg_present && o.last_code.is_none() {
                    return vec![Cmd::Fail(
                        "M1 后 SLG 出栈但没有跳到 0140.scn/IDS0104（未形成 Advance）".to_owned(),
                    )];
                }
                Vec::new()
            }
            Phase::BackToAdv => {
                if self.phase_frames < ADV_AFTER_SHOT_FRAMES {
                    return Vec::new();
                }
                if let Some(c) = self.shot("07_back_to_adv") {
                    return vec![c];
                }
                self.goto(Phase::VerifyDone);
                Vec::new()
            }
            Phase::VerifyDone => {
                self.done_frames = self.done_frames.saturating_add(1);
                if self.done_frames >= AFTER_DONE_FRAMES {
                    self.goto(Phase::Done);
                    self.finished = true;
                    return vec![Cmd::Finish];
                }
                Vec::new()
            }
            Phase::Done => vec![Cmd::Finish],
        }
    }
}

fn phase_name(p: Phase) -> &'static str {
    match p {
        Phase::ToSlg => "ToSlg",
        Phase::SlgWaiting => "SlgWaiting",
        Phase::RealJudgeLoaded => "RealJudgeLoaded",
        Phase::RealJudgeRunning => "RealJudgeRunning",
        Phase::RealJudgeLossSettled => "RealJudgeLossSettled",
        Phase::MLoaded => "MLoaded",
        Phase::PreviewRunning => "PreviewRunning",
        Phase::PreviewReturn => "PreviewReturn",
        Phase::M1Start => "M1Start",
        Phase::M1Running => "M1Running",
        Phase::BackToAdv => "BackToAdv",
        Phase::VerifyDone => "VerifyDone",
        Phase::Done => "Done",
    }
}

/// docs/259：失败分支（`--realjudge --loss`）的判定码/胜负位唯一判据 —— 无论取自
/// 「在屏观测」还是「`apply_slg_outcome` 出栈快照」，都**只**接受 `code==Some(6)` 且
/// `win==Some(false)`；出栈快照只是换了取证来源，不放宽断言。
fn loss_code6_verdict_ok(code: Option<u8>, win: Option<bool>) -> bool {
    code == Some(6) && win == Some(false)
}

// ---------------------------------------------------------------------------
// 断言台账
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
struct Checks {
    items: Vec<(String, bool, String)>,
}

impl Checks {
    fn add(&mut self, name: impl Into<String>, pass: bool, detail: impl Into<String>) {
        let name = name.into();
        let detail = detail.into();
        println!(
            "[adv-slg] {} {}：{}",
            if pass { "✓" } else { "✗" },
            name,
            detail
        );
        self.items.push((name, pass, detail));
    }

    fn failures(&self) -> usize {
        self.items.iter().filter(|(_, ok, _)| !ok).count()
    }
}

// ---------------------------------------------------------------------------
// 运行时
// ---------------------------------------------------------------------------

/// 进入 SLG 时记下的基线（返回 M1 / 回写断言都用它做差）。
#[derive(Debug, Clone, Copy)]
struct Baseline {
    timer: f32,
    mu201_hp: i64,
    mu103_hp: i64,
    blob19: u32,
    blob21: u32,
    /// docs/252：整块 `P+0x27C` 92 B blob 的指纹（失败分支要求逐字节不变）。
    blob_hash: u64,
}

struct Auto {
    opts: Opts,
    pilot: Pilot,
    session: Option<AdvSession>,
    /// 读档结果：只在 `on_ready` 里被 take 一次（`LoadedSaveGame` 不是 `Copy`，
    /// 而 `on_ready` 是 `FnMut` 闭包，会被 `resumed` 再调）。
    pending_save: Option<crate::modes::title::saveload::LoadedSaveGame>,
    shot_dir: Option<PathBuf>,
    pending_shot: Option<String>,
    shots_written: u32,
    checks: Checks,
    baseline: Option<Baseline>,
    failed: Option<String>,
    exit_now: bool,
}

impl Auto {
    fn new(opts: Opts, save: crate::modes::title::saveload::LoadedSaveGame) -> Self {
        Self {
            pilot: Pilot::new(&opts),
            session: None,
            pending_save: Some(save),
            shot_dir: crate::modes::shot_dir_from_env(),
            pending_shot: None,
            shots_written: 0,
            checks: Checks::default(),
            baseline: None,
            failed: None,
            exit_now: false,
            opts,
        }
    }

    fn shot_name(&self, tag: &str) -> String {
        format!("advslg_slot{}_{}.png", self.opts.slot, tag)
    }

    fn flush_shot(&mut self, renderer: &mut Renderer) {
        let Some(tag) = self.pending_shot.clone() else {
            return;
        };
        let Some(frame) = renderer.take_capture() else {
            return;
        };
        self.pending_shot = None;
        self.shots_written += 1;
        let Some(dir) = self.shot_dir.as_ref() else {
            return;
        };
        let name = self.shot_name(&tag);
        match crate::modes::save_captured_frame(dir, &name, &frame) {
            Ok(path) => println!(
                "[adv-slg] 截图 #{} → {} ({}x{})",
                self.shots_written,
                path.display(),
                frame.width,
                frame.height
            ),
            Err(e) => println!("[adv-slg] 截图写盘失败：{e}"),
        }
    }

    fn request_shot(&mut self, renderer: &mut Renderer, tag: &str) {
        if self.shot_dir.is_none() || self.pending_shot.is_some() {
            return;
        }
        renderer.request_capture();
        self.pending_shot = Some(tag.to_owned());
    }

    fn tick_frame(&mut self, dt: f32, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.flush_shot(renderer);
        if let Some(msg) = self.failed.clone() {
            println!("[adv-slg] FAIL: {msg}");
            self.exit_now = true;
            return Vec::new();
        }
        if self.session.is_none() {
            self.failed = Some("会话未建立".to_owned());
            self.exit_now = true;
            return Vec::new();
        }
        // ① 用「上一帧结束后的状态」决定本帧注入什么（探针是 `&self`，先取完再可变借用）。
        let obs = Obs::from_probe(&self.session.as_ref().expect("刚判过 is_some").debug_slg_probe());
        let cmds = self.pilot.decide(&obs);
        let mut want_shot: Option<String> = None;
        {
            let session = self.session.as_mut().expect("刚判过 is_some");
            for cmd in cmds {
                match cmd {
                    Cmd::Inject(ev) => {
                        println!(
                            "[adv-slg] frame={} phase={} 注入 {:?}",
                            self.pilot.total_frames,
                            phase_name(self.pilot.phase),
                            ev
                        );
                        session.handle(ev);
                    }
                    Cmd::LoadRealJudge => {
                        println!(
                            "[adv-slg] frame={} phase={} 装载 m2realjudge（真实战斗 + 真实判定；debug 夹具，不加玩家按键）",
                            self.pilot.total_frames,
                            phase_name(self.pilot.phase)
                        );
                        session.debug_load_m2realjudge(self.opts.time_scale);
                    }
                    // docs/252：装载 `m2realjudgeloss`（realjudge + 显式调试压制双方占位伤害）。
                    Cmd::LoadRealJudgeLoss => {
                        println!(
                            "[adv-slg] frame={} phase={} 装载 m2realjudgeloss（真实战斗 + 真实判定 + **占位伤害已压制（调试；非原版）**；debug 夹具，不加玩家按键）",
                            self.pilot.total_frames,
                            phase_name(self.pilot.phase)
                        );
                        if !session.debug_load_m2realjudgeloss(self.opts.time_scale) {
                            self.failed = Some(
                                "装载 m2realjudgeloss 失败（占位压制未生效 / SLG 非等待态）".to_owned(),
                            );
                        }
                    }
                    Cmd::Shot(tag) => want_shot = Some(tag),
                    Cmd::Fail(msg) => {
                        self.failed = Some(msg);
                    }
                    Cmd::Finish => {
                        self.exit_now = true;
                    }
                }
            }
            // ② 真实 dt 推进（与玩家窗口同一条 `AdvScene::tick`；SLG 音效泵已在其 SLG 分支里）。
            session.tick(dt.max(0.0));
            // ②b docs/259：`04_realjudge_loss_verdict` 要截的是「SLG 在屏的判定帧」。Shot 指令在
            // `decide`（tick 前）发出、renderer 请求却在 tick 之后才交；高倍 `--time-scale` 下本帧
            // tick 可能已跑完 0.6 s 收尾并把 SLG 出栈（`sprites` 随即画回 ADV）——此时硬拍只会得到
            // 一张挂着 verdict 名字的 ADV 舰桥图（64× 基线实测）。所以 tick 后再确认一次：
            // 只有 `slg_present && last_code.is_some()` 才真正请求；否则如实跳过并打日志。
            // 32× 下 tick 后 SLG 仍带着 last_code 在屏 → 与旧逻辑同一帧请求，行为不变。
            if want_shot.as_deref() == Some("04_realjudge_loss_verdict") {
                let after_tick = session.debug_slg_probe();
                if !(after_tick.slg_present && after_tick.last_code.is_some()) {
                    println!(
                        "[adv-slg] {}× 无在屏判定帧（tick 前 last_code={:?}；tick 后 slg_present={} last_code={:?}，判定与 0.6s 收尾/出栈落在同一渲染帧）：跳过 04_realjudge_loss_verdict 截图（判据改用 apply_slg_outcome 出栈快照 last_code={:?} win={:?} @{:.3}s）",
                        self.opts.time_scale,
                        obs.last_code,
                        after_tick.slg_present,
                        after_tick.last_code,
                        after_tick.last_code_on_exit,
                        after_tick.win_on_exit,
                        after_tick.elapsed_on_exit
                    );
                    want_shot = None;
                }
            }
        }
        // ③ 渲染（SLG 在屏时 `sprites` 画真实 3D + HUD）。
        let sprites = self
            .session
            .as_mut()
            .expect("刚判过 is_some")
            .sprites(renderer);
        // ④ 截图请求放在渲染之后：capture 本轮 end_frame 的这批 batch。
        if let Some(tag) = want_shot {
            self.request_shot(renderer, &tag);
        }
        // ⑤ 用 tick 后的最新状态做过检（判定/回写断言都用它）。
        let after = self.session.as_ref().expect("刚判过 is_some").debug_slg_probe();
        self.check_after_tick(&after);
        sprites
    }

    fn check_after_tick(&mut self, p: &AdvSlgProbe) {
        // docs/252（`--realjudge --loss`）：失败分支的硬断言 —— 真 code 6 负、GameOver 交还宿主、
        // **不写存档**（`victory_write=None`，92 B blob 逐字节不变；docs/250 §4.2 第 ⑩ 步）。
        if self.opts.loss
            && !self.has_check("loss_code6")
            && !p.slg_present
            && self.pilot.observed_code.is_some()
        {
            let base = self.baseline;
            self.checks.add(
                "loss_code6",
                loss_code6_verdict_ok(self.pilot.observed_code, self.pilot.observed_win),
                format!(
                    "{}观测 code={:?} win={:?} battle_elapsed={:.3}s（期望 Some(6)/Some(false)；ctx+64<=1e-4）",
                    if self.pilot.observed_at_exit { "出栈快照（无在屏判定帧）" } else { "在屏" },
                    self.pilot.observed_code, self.pilot.observed_win, self.pilot.observed_elapsed
                ),
            );
            self.checks.add(
                "loss_type17_gameover",
                p.title_requested || p.exiting,
                format!(
                    "outcome=GameOver → type 17 交还宿主：title_requested={} exiting={}（M1 占位策略，非原版 type 17 场景）",
                    p.title_requested, p.exiting
                ),
            );
            self.checks.add(
                "loss_no_victory_write",
                !p.victory_write,
                format!(
                    "victory_write={}（失败必须为 false → 不写 P+0x27C/P+0x2DC/P+0xCC98）",
                    p.victory_write
                ),
            );
            self.checks.add(
                "loss_save_blob_unchanged",
                base.is_some_and(|b| b.blob_hash == p.blob_hash && b.blob19 == p.blob19 && b.blob21 == p.blob21),
                format!(
                    "92B blob 指纹 {:#x} → {:#x}（基线 {:?}）｜blob[19] {} → {}｜blob[21] {} → {}（失败必须逐字节不变）",
                    base.map(|b| b.blob_hash).unwrap_or(0),
                    p.blob_hash,
                    base.map(|b| b.blob_hash),
                    base.map(|b| b.blob19).unwrap_or(0),
                    p.blob19,
                    base.map(|b| b.blob21).unwrap_or(0),
                    p.blob21
                ),
            );
            self.checks.add(
                "loss_no_chapter_jump",
                !p.jumps.iter().any(|j| j.contains("IDS0104")),
                format!(
                    "跳转台账含 IDS0104={}（失败不得跳章）| script={} | EF 存活={}",
                    p.jumps.iter().any(|j| j.contains("IDS0104")),
                    p.script,
                    p.ef_alive
                ),
            );
        }
        // 等待态：进 SLG 后的第一帧就断言「真的在等待、frame=0、表是 mp01_1_1」。
        if p.slg_present && p.awaiting && self.baseline.is_none() && self.pilot.phase == Phase::SlgWaiting {
            self.baseline = Some(Baseline {
                timer: p.timer,
                mu201_hp: p.mu201.map(|(h, _)| h).unwrap_or(-1),
                mu103_hp: p.mu103.map(|(h, _)| h).unwrap_or(-1),
                blob19: p.blob19,
                blob21: p.blob21,
                blob_hash: p.blob_hash,
            });
            self.checks.add(
                "slg_waiting_state",
                p.slg_frame == 0 && p.awaiting && p.table.contains("mp01_1_1"),
                format!(
                    "table={} awaiting={} frame={} timer={:.3}s AW={}/6 EF={}/13 MU201.hp={:?} MU103.hp={:?}",
                    p.table,
                    p.awaiting,
                    p.slg_frame,
                    p.timer,
                    p.aw_alive,
                    p.ef_alive,
                    p.mu201.map(|(h, _)| h),
                    p.mu103.map(|(h, _)| h)
                ),
            );
        }
        // M 装载后：预览已装载、仍等待、仍是 frame 0（不自动开打）。
        if self.pilot.phase == Phase::MLoaded && !self.has_check("m_loaded_preview") && p.preview_loaded && p.awaiting {
            self.checks.add(
                "m_loaded_preview",
                p.preview_loaded && p.awaiting && p.slg_frame == 0,
                format!(
                    "preview_loaded={} awaiting={} frame={} last_code={:?}",
                    p.preview_loaded, p.awaiting, p.slg_frame, p.last_code
                ),
            );
        }
        // 预览返回：快照恢复的语义断言（docs/241）。
        if self.pilot.phase == Phase::PreviewReturn
            && !p.preview_loaded
            && p.awaiting
            && !self.has_check("preview_return_restored")
        {
            let base = self.baseline;
            let (mu201, mu103) = (
                p.mu201.map(|(h, a)| (h, a)).unwrap_or((-1, false)),
                p.mu103.map(|(h, a)| (h, a)).unwrap_or((-1, false)),
            );
            let ok = mu201.0 == 30000
                && mu201.0 == base.map(|b| b.mu201_hp).unwrap_or(30000)
                && mu201.1
                && mu103.1
                && mu103.0 == base.map(|b| b.mu103_hp).unwrap_or(30000)
                && p.last_code.is_none()
                && p.slg_frame == 0
                && base.map(|b| (p.timer - b.timer).abs() < 0.5).unwrap_or(true);
            self.checks.add(
                "preview_return_restored",
                ok,
                format!(
                    "MU201={}hp alive={}（基线 {:?}）| MU103={}hp alive={}（基线 {:?}）| last_code={:?} | frame={} timer={:.3}s（基线 {:.3}s）",
                    mu201.0,
                    mu201.1,
                    base.map(|b| b.mu201_hp),
                    mu103.0,
                    mu103.1,
                    base.map(|b| b.mu103_hp),
                    p.last_code,
                    p.slg_frame,
                    p.timer,
                    base.map(|b| b.timer).unwrap_or(f32::NAN)
                ),
            );
        }
        // M1 结果：全歼 + code=1（观测不到 last_code 时看 EF 存活数为 0）。
        if self.pilot.phase == Phase::BackToAdv && !self.has_check("m1_advance") {
            // 判据认**跳转台账**：`[跳转] → IDS0104（0140.scn）` 一旦入账就说明
            // `\Exit(2)` 快照 → 章节推进这条路走通了。当前 `script` 可能已经继续
            // 跳到 `9999.scn`（IDS2000 章节转场），所以不能要求它仍叫 0140.scn。
            let jumped_0104 = p.jumps.iter().any(|j| j.contains("IDS0104"));
            let ok = jumped_0104;
            self.checks.add(
                "m1_advance",
                ok,
                format!(
                    "跳转台账含 IDS0104={jumped_0104}（期望 true）| 当前 script={} | EF存活={} | slg={}",
                    p.script, p.ef_alive, p.slg_present
                ),
            );
            self.checks.add(
                "m1_verdict",
                // docs/251 `--realjudge`：判据用**在屏时抓到的真 code**（SLG 出栈后 probe 取不到）。
                // 其它路线保持原判据（last_code 或 EF 全灭）。
                if self.opts.realjudge {
                    self.pilot.observed_code == Some(1) && p.ef_alive == 0
                } else {
                    p.last_code == Some(1) || p.ef_alive == 0
                },
                format!(
                    "last_code={:?}{} | EF存活={}",
                    p.last_code,
                    if self.opts.realjudge {
                        format!(
                            "（在屏观测 code={:?} win={:?} battle_elapsed={:.3}s，期望 Some(1)/Some(true)）",
                            self.pilot.observed_code,
                            self.pilot.observed_win,
                            self.pilot.observed_elapsed
                        )
                    } else {
                        "（期望 Some(1)，观测可能在收尾瞬间已被消费）".to_owned()
                    },
                    p.ef_alive
                ),
            );
            if let Some(base) = self.baseline {
                let d19 = p.blob19.wrapping_sub(base.blob19);
                let d21 = p.blob21.wrapping_sub(base.blob21);
                self.checks.add(
                    "victory_writeback",
                    d19 == 750 && d21 == 6,
                    format!(
                        "blob[19] +{d19}（期望 750，{} → {}）| blob[21] +{d21}（期望 6，{} → {}）",
                        base.blob19, p.blob19, base.blob21, p.blob21
                    ),
                );
            }
            self.checks.add(
                "adv_alive_after_slg",
                !p.adv_ended,
                format!("adv_ended={} script={} busy={}", p.adv_ended, p.script, p.busy)
            );
        }
    }

    fn has_check(&self, name: &str) -> bool {
        self.checks.items.iter().any(|(n, _, _)| n == name)
    }

    fn summary(&self) -> (u32, u32, Option<String>) {
        let total = self.checks.items.len() as u32;
        let failed = self.checks.failures() as u32;
        (total, failed, self.failed.clone())
    }
}

// ---------------------------------------------------------------------------
// 入口
// ---------------------------------------------------------------------------

/// `--debug adv-slg` 的执行体（仅 `debug-tools`）。
pub(super) fn run(opts: Opts) -> ExitCode {
    println!("=== [adv-slg] 正常 AdvScene → SLG 无人值守自测（docs/244；仅 debug-tools 自测，不是给玩家用的功能）===");
    println!(
        "[adv-slg] 参数：slot={}（ga{:02}.sav）no_m={} interrupt_frames={:?} max_frames={}",
        opts.slot,
        opts.slot + 1,
        opts.no_m,
        opts.interrupt_frames,
        opts.max_frames
    );
    println!("[adv-slg] 输入全部是进程内 InputEvent（Confirm / SlgKey(0x4D) / SlgKey(0x08)）；不碰 OS 鼠标键盘");

    // 1) 真实存档载入（与标题读档同一条 API）。
    let dir = default_save_dir();
    println!("[adv-slg] 存档目录：{}（GA_SAVE_DIR 优先）", dir.display());
    let loaded = match load_slot(&dir, opts.slot) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[adv-slg] FAIL: 读档失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "[adv-slg] 读档成功：槽 {} · {}（{} B）· 时间 {:?}",
        loaded.slot + 1,
        loaded.path.display(),
        std::fs::metadata(&loaded.path).map(|m| m.len()).unwrap_or(0),
        loaded.time
    );

    if opts.no_m {
        println!("[adv-slg] --no-m：不按 M，直接走默认 M1 占位（对照组路径）");
    } else {
        println!("[adv-slg] 默认：SLG 等待态按 M 装载真实战斗预览 → Confirm 开打 → 返回 M1 → 再 Confirm 走默认 M1");
    }

    let shared: Rc<RefCell<Option<Auto>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);
    // 先建 `Auto`（含读档结果），`on_ready` 只做「take 一次 + 起会话」。
    // 这样 `LoadedSaveGame`（非 `Copy`）不会和 `FnMut` 闭包打架。
    *shared.borrow_mut() = Some(Auto::new(opts.clone(), loaded));

    let app = App::new("GA - adv-slg 自测（无键鼠注入；Esc/关窗退出）", (640, 480));
    let exiter = app.exit_handle();
    let exiter_ready = exiter.clone();
    let exiter_frame = exiter.clone();
    let anim = app.animate_handle();
    // docs/252：`--loss` 路线要观察 **type 17 的回标题策略**（`Exit4Policy::ReturnToTitle`），
    // 其它路线仍按既有 `CleanExit`（不改变任何旧行为）。
    let loss_returns_to_title = opts.loss;

    let app = app.on_ready(Box::new(move |renderer: &mut Renderer| {
        // `resumed` 可能再来一次（最小化/恢复）：第二次没有存档可 take，直接返回空列表。
        let mut slot = ready_shared.borrow_mut();
        if let Some(mut auto) = slot.take() {
            if let Some(save) = auto.pending_save.take() {
                match AdvSession::start(
                    None,
                    GameMode::Story,
                    renderer,
                    exiter_ready.clone(),
                    // 系统 UI 音效：本自测不需要（也不想多读一份 ga_syssnd.idx）。
                    None,
                    Some(save),
                    // returns_to_title = false → Exit4Policy::CleanExit（GameOver 时干净退出）。
                    // docs/252：`--loss` 用 true → ReturnToTitle（GameOver → title_requested）。
                    loss_returns_to_title,
                    false,
                ) {
                    Ok(session) => {
                        println!(
                            "[adv-slg] AdvSession::start 成功（真实 AdvScene；含存档续播/var1 首屏）"
                        );
                        auto.session = Some(session);
                    }
                    Err(e) => {
                        auto.failed = Some(format!("AdvSession::start 失败：{e}"));
                        auto.exit_now = true;
                    }
                }
            }
            *slot = Some(auto);
        }
        drop(slot);
        Vec::new()
    }));

    let app = app.on_frame(Box::new(move |dt: f32, renderer: &mut Renderer| {
        // 始终逐帧（真实墙钟 dt）；本自测不需要静止等待。
        anim.set(true);
        let mut slot = frame_shared.borrow_mut();
        let Some(auto) = slot.as_mut() else {
            return Vec::new();
        };
        let sprites = auto.tick_frame(dt, renderer);
        if auto.exit_now {
            exiter_frame.request_exit();
        }
        sprites
    }));

    let run_result = app.run();
    let mut slot = shared.borrow_mut();
    let Some(auto) = slot.as_mut() else {
        eprintln!("[adv-slg] FAIL: on_ready 未建立状态");
        return ExitCode::FAILURE;
    };
    if let Some(mut session) = auto.session.take() {
        session.shutdown_audio();
    }
    let (total, failed, fail_msg) = auto.summary();
    let shots = auto.shots_written;
    let frames = auto.pilot.total_frames;
    let phase = auto.pilot.phase;
    let err = run_result.err();

    println!("[adv-slg] 断言 {}/{} 通过；帧数 {}；截图 {} 张；最终阶段 {:?}", total - failed, total, frames, shots, phase);
    if let Some(msg) = &fail_msg {
        println!("[adv-slg] 失败原因：{msg}");
    }
    if let Some(e) = &err {
        println!("[adv-slg] 窗口循环错误：{e}");
    }
    if failed > 0 || fail_msg.is_some() || err.is_some() {
        println!("[adv-slg] FAIL：全链路未通过（exit 1）");
        return ExitCode::FAILURE;
    }
    if auto.opts.loss {
        if auto.pilot.observed_at_exit {
            // docs/259：高倍 `--time-scale` 下没有可用的在屏判定帧，code/win/elapsed 取自
            // `apply_slg_outcome` 的出栈快照；如实标注来源，不冒充「在屏」。
            println!(
                "[adv-slg] PASS：真实 AdvScene→SLG→**m2realjudgeloss（真实战斗+真实判定+占位伤害已压制·调试）**（出栈快照 code={:?} win={:?} @{:.3}s；{}× 无在屏判定帧，04 截图已按实跳过）→真 finalize→GameOver→type 17 交还宿主（回标题/干净退出）→**不写存档**（victory_write=None、blob 逐字节不变）→全链路通过（exit 0；仅 debug-tools 自测；无真实键鼠）",
                auto.pilot.observed_code, auto.pilot.observed_win, auto.pilot.observed_elapsed, auto.opts.time_scale
            );
        } else {
            println!(
                "[adv-slg] PASS：真实 AdvScene→SLG→**m2realjudgeloss（真实战斗+真实判定+占位伤害已压制·调试）**（在屏 code={:?} win={:?} @{:.3}s）→真 finalize→GameOver→type 17 交还宿主（回标题/干净退出）→**不写存档**（victory_write=None、blob 逐字节不变）→全链路通过（exit 0；仅 debug-tools 自测；无真实键鼠）",
                auto.pilot.observed_code, auto.pilot.observed_win, auto.pilot.observed_elapsed
            );
        }
    } else if auto.opts.realjudge {
        println!(
            "[adv-slg] PASS：真实 AdvScene→SLG→**m2realjudge 真实战斗+真实判定**（在屏 code={:?} win={:?} @{:.3}s）→真 finalize→outcome→真回写（blob[19]/[21] 增量）→0140.scn 跳章→全链路通过（exit 0；仅 debug-tools 自测；无真实键鼠）",
            auto.pilot.observed_code, auto.pilot.observed_win, auto.pilot.observed_elapsed
        );
    } else {
        println!(
            "[adv-slg] PASS：真实 AdvScene→SLG→M 预览→返回 M1→默认 M1 Advance→0140.scn 全链路通过（exit 0；仅 debug-tools 自测）"
        );
    }
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------------------
// 单测：状态机推进 + 帮助/解析（不依赖窗口、GPU、存档）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn pilot(opts: Opts) -> Pilot {
        Pilot::new(&opts)
    }

    fn base_obs() -> Obs {
        Obs {
            script: "0130.scn".to_owned(),
            ..Obs::default()
        }
    }

    fn slg_waiting_obs() -> Obs {
        Obs {
            slg_present: true,
            awaiting: true,
            slg_frame: 0,
            script: "0130.scn".to_owned(),
            aw_alive: 6,
            ef_alive: 13,
            ..Obs::default()
        }
    }

    fn has_inject(cmds: &[Cmd], ev: &InputEvent) -> bool {
        cmds.iter().any(|c| matches!(c, Cmd::Inject(e) if e == ev))
    }

    /// 把状态机一路推到 `want` 阶段（或失败），返回期间产生的全部指令。
    ///
    /// 为什么不在测试里写死「跑 N 帧」：阶段推进是按观测驱动的，帧数只是上限；
    /// 写死帧数会让测试在「正好卡在换阶段那一帧」时假红/假绿。
    fn drive_until(p: &mut Pilot, obs: &Obs, want: Phase, cap: u64) -> Vec<Cmd> {
        let mut out = Vec::new();
        for _ in 0..cap {
            if p.phase == want {
                return out;
            }
            out.extend(p.decide(obs));
        }
        assert_eq!(p.phase, want, "在 {cap} 帧内没有推进到 {want:?}");
        out
    }

    fn shots_of(cmds: &[Cmd]) -> Vec<String> {
        cmds.iter()
            .filter_map(|c| match c {
                Cmd::Shot(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    }

    /// 第一阶段：ADV 没有 SLG 时按节奏发 Confirm；SLG 一出现就停手并进等待态。
    #[test]
    fn to_slg_injects_confirm_then_stops_when_slg_appears() {
        let mut p = pilot(Opts::default());
        let mut injected = 0;
        for _ in 0..ADV_CONFIRM_EVERY * 3 {
            let cmds = p.decide(&base_obs());
            if has_inject(&cmds, &InputEvent::Confirm) {
                injected += 1;
            }
        }
        assert_eq!(injected, 3, "每 {ADV_CONFIRM_EVERY} 帧一次 Confirm");
        let cmds = p.decide(&slg_waiting_obs());
        assert!(cmds.is_empty(), "看到 SLG 的那一帧不该再注入 Confirm");
        assert_eq!(p.phase, Phase::SlgWaiting);
        // 之后再决定也不会把 Confirm 送进 SLG 等待态
        for _ in 0..SLG_SETTLE_FRAMES - 1 {
            let cmds = p.decide(&slg_waiting_obs());
            assert!(!has_inject(&cmds, &InputEvent::Confirm), "等待态绝不能被 Confirm 开打");
        }
    }

    /// 等待态：先拍等待图 → 按 M（**只按一次**）→ 等装载 → 拍装载图 → Enter 开打。
    #[test]
    fn waiting_press_m_once_then_confirm_after_loaded() {
        let mut p = pilot(Opts::default());
        p.phase = Phase::SlgWaiting;
        let mut shots = Vec::new();
        let mut m_presses = 0;
        let mut confirms_before_loaded = 0;
        for _ in 0..(SLG_SETTLE_FRAMES + M_SETTLE_FRAMES + 4) {
            let obs = if p.m_pressed {
                Obs {
                    preview_loaded: true,
                    ..slg_waiting_obs()
                }
            } else {
                slg_waiting_obs()
            };
            let cmds = p.decide(&obs);
            for c in &cmds {
                if let Cmd::Shot(t) = c {
                    shots.push(t.clone());
                }
                if has_inject(std::slice::from_ref(c), &InputEvent::SlgKey(0x4D)) {
                    m_presses += 1;
                }
                if has_inject(std::slice::from_ref(c), &InputEvent::Confirm) {
                    if !obs.preview_loaded {
                        confirms_before_loaded += 1;
                    }
                }
            }
        }
        assert_eq!(m_presses, 1, "M 键只能按一次");
        assert_eq!(confirms_before_loaded, 0, "装载前不能 Confirm（否则就是绕过 M 直接默认 M1）");
        assert!(shots.contains(&"01_slg_waiting".to_owned()), "应拍等待态图：{shots:?}");
        assert!(shots.contains(&"02_m_loaded".to_owned()), "应拍装载后图：{shots:?}");
        assert_eq!(p.phase, Phase::PreviewRunning, "装载后按 Enter 进入预览");
    }

    /// `--no-m`：不按 M，等待态直接 Confirm 进默认 M1（对照路径）。
    #[test]
    fn no_m_goes_straight_to_m1_without_pressing_m() {
        let mut p = pilot(Opts {
            no_m: true,
            ..Opts::default()
        });
        p.phase = Phase::SlgWaiting;
        // 等待态 → M1Start：这一段里绝不能出现 M 键
        let to_m1 = drive_until(&mut p, &slg_waiting_obs(), Phase::M1Start, 200);
        assert!(
            !to_m1.iter().any(|c| has_inject(std::slice::from_ref(c), &InputEvent::SlgKey(0x4D))),
            "--no-m 绝不能按 M"
        );
        // M1Start 第一帧注入 Confirm 开打（对照路径的「默认 M1」入口）
        let first = p.decide(&slg_waiting_obs());
        assert!(
            has_inject(&first, &InputEvent::Confirm),
            "对照路径要在等待态注入 Confirm 开打：{first:?}"
        );
        assert_eq!(p.phase, Phase::M1Running);
    }

    /// 预览自然结束：拍结束图 → Confirm 返回 → 恢复断言窗口 → 拍回 M1 图 → M1。
    #[test]
    fn preview_finished_returns_to_m1_then_confirm_runs_m1() {
        let mut p = pilot(Opts::default());
        p.phase = Phase::PreviewRunning;
        let mut shots = Vec::new();
        let running = Obs {
            preview_loaded: true,
            awaiting: false,
            slg_frame: 500,
            ..slg_waiting_obs()
        };
        // 预览中
        for _ in 0..30 {
            for c in p.decide(&running) {
                if let Cmd::Shot(t) = c {
                    shots.push(t);
                }
            }
        }
        // 自然结束
        let finished = Obs {
            preview_loaded: true,
            preview_finished: true,
            awaiting: false,
            ..running.clone()
        };
        for c in p.decide(&finished) {
            if let Cmd::Shot(t) = c {
                shots.push(t);
            }
        }
        assert_eq!(p.phase, Phase::PreviewReturn);
        assert!(shots.contains(&"05_preview_finished".to_owned()), "{shots:?}");
        // 返回帧：Confirm
        let restored = slg_waiting_obs();
        let mut confirmed = false;
        // 推到 M1Start 就停手：再往后一帧就会注入 M1 的 Confirm（那是下一步要断言的东西）。
        for _ in 0..(RETURN_SETTLE_FRAMES + 40) {
            if p.phase == Phase::M1Start {
                break;
            }
            let cmds = p.decide(&restored);
            confirmed |= has_inject(&cmds, &InputEvent::Confirm);
            for c in &cmds {
                if let Cmd::Shot(t) = c {
                    shots.push(t.clone());
                }
            }
        }
        assert!(confirmed, "自然结束后要注入 Confirm 返回 M1 等待");
        assert!(shots.contains(&"06_m1_waiting".to_owned()), "{shots:?}");
        assert_eq!(p.phase, Phase::M1Start, "返回帧之后才进 M1Start");
        // M1：同一帧里注入 Confirm 并换到 M1Running（然后跳到 0140 收尾）
        let m1 = p.decide(&restored);
        assert!(has_inject(&m1, &InputEvent::Confirm), "{m1:?}");
        assert_eq!(p.phase, Phase::M1Running);
        for _ in 0..600 {
            let _ = p.decide(&Obs {
                slg_present: true,
                awaiting: false,
                last_code: Some(1),
                ef_alive: 0,
                script: "0130.scn".to_owned(),
                ..Obs::default()
            });
        }
        let next = Obs {
            slg_present: false,
            script: "0140.scn".to_owned(),
            jumps_has_0104: true,
            ..Obs::default()
        };
        let cmds = p.decide(&next);
        assert_eq!(p.phase, Phase::BackToAdv);
        assert!(has_inject(&cmds, &InputEvent::Confirm) == false);
        // 等转场淡入 → 拍回 ADV 图 → 收尾
        for _ in 0..(ADV_AFTER_SHOT_FRAMES + AFTER_DONE_FRAMES + 10) {
            let _ = p.decide(&next);
        }
        assert_eq!(p.phase, Phase::Done);
    }

    /// 中途 Backspace：预览跑 N 帧后按 0x08 → 直接回 M1 等待（不需要再 Confirm 返回）。
    #[test]
    fn interrupt_frames_sends_backspace_and_returns_to_m1() {
        let mut p = pilot(Opts {
            interrupt_frames: Some(10),
            ..Opts::default()
        });
        p.phase = Phase::PreviewRunning;
        let running = Obs {
            preview_loaded: true,
            awaiting: false,
            ..slg_waiting_obs()
        };
        let mut backspace_at = None;
        for i in 1..=20u64 {
            let cmds = p.decide(&running);
            if has_inject(&cmds, &InputEvent::SlgKey(0x08)) {
                backspace_at = Some(i);
                break;
            }
        }
        assert_eq!(backspace_at, Some(10), "应在第 10 帧按 Backspace");
        assert_eq!(p.phase, Phase::PreviewReturn);
        assert_eq!(p.pilot_ret_confirm_needed(), false);
    }

    impl Pilot {
        /// 测试辅助：Backspace 路径返回时**不需要**再注入 Confirm（已经回到了等待态）。
        fn pilot_ret_confirm_needed(&self) -> bool {
            self.finished_seen
        }
    }

    /// ADV 演完但没起出 SLG：必须失败，不能静默卡住。
    #[test]
    fn adv_end_without_slg_is_a_failure() {
        let mut p = pilot(Opts::default());
        let cmds = p.decide(&Obs {
            adv_ended: true,
            ..Obs::default()
        });
        assert!(matches!(cmds.as_slice(), [Cmd::Fail(_)]), "{cmds:?}");
    }

    /// 超帧上限必须失败（防挂死）。
    #[test]
    fn max_frames_is_a_failure() {
        let mut p = pilot(Opts {
            max_frames: 5,
            ..Opts::default()
        });
        let mut last = Vec::new();
        for _ in 0..6 {
            last = p.decide(&base_obs());
        }
        assert!(matches!(last.as_slice(), [Cmd::Fail(_)]), "{last:?}");
    }

    /// 阶段图名字唯一、且顺序覆盖「等待/M 装载/预览/结束/回 M1/回 ADV」。
    #[test]
    fn shot_tags_cover_the_full_chain() {
        let mut p = pilot(Opts::default());
        let mut tags: Vec<String> = Vec::new();
        let loaded = Obs {
            preview_loaded: true,
            ..slg_waiting_obs()
        };
        let running = Obs {
            preview_loaded: true,
            awaiting: false,
            battle_elapsed: PREVIEW_MID_AT + 0.1,
            ..slg_waiting_obs()
        };
        let finished = Obs {
            preview_finished: true,
            ..running.clone()
        };
        let next = Obs {
            script: "0140.scn".to_owned(),
            jumps_has_0104: true,
            ..Obs::default()
        };
        // ToSlg → SlgWaiting（喂「SLG 已在屏」的观测，进入等待态不产生指令）
        tags.extend(shots_of(&drive_until(
            &mut p,
            &slg_waiting_obs(),
            Phase::SlgWaiting,
            200,
        )));
        // SlgWaiting → MLoaded（会拍等待态图 + 按 M）
        tags.extend(shots_of(&drive_until(&mut p, &slg_waiting_obs(), Phase::MLoaded, 200)));
        // MLoaded → PreviewRunning（会拍装载后图 + Confirm）
        tags.extend(shots_of(&drive_until(&mut p, &loaded, Phase::PreviewRunning, 200)));
        // 预览中 → 中段图
        tags.extend(shots_of(&p.decide(&running)));
        // MU201 击毁帧
        let killed = Obs {
            mu201_hp: 0,
            mu201_alive: false,
            ..running.clone()
        };
        tags.extend(shots_of(&p.decide(&killed)));
        // 自然结束 → PreviewReturn 结束图
        tags.extend(shots_of(&p.decide(&finished)));
        assert_eq!(p.phase, Phase::PreviewReturn);
        // 返回 M1 等待 → 回 M1 图
        tags.extend(shots_of(&drive_until(&mut p, &slg_waiting_obs(), Phase::M1Start, 300)));
        // M1Start 注入 → M1Running → 跳到 0140 → BackToAdv
        let _ = p.decide(&slg_waiting_obs());
        let _ = p.decide(&slg_waiting_obs());
        tags.extend(shots_of(&drive_until(&mut p, &next, Phase::BackToAdv, 200)));
        // BackToAdv：等转场淡入后才拍回 ADV 图
        tags.extend(shots_of(&drive_until(&mut p, &next, Phase::VerifyDone, 200)));
        for tag in [
            "01_slg_waiting",
            "02_m_loaded",
            "03_preview_combat",
            "04_preview_kill",
            "05_preview_finished",
            "06_m1_waiting",
            "07_back_to_adv",
        ] {
            assert!(tags.contains(&tag.to_owned()), "缺阶段图 {tag}：{tags:?}");
        }
        let mut uniq = tags.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), tags.len(), "同一阶段图不该重复拍：{tags:?}");
    }

    /// 解析：默认值、`--no-m`、数值校验（坏参数必须报错，不能静默忽略）。
    #[test]
    fn parse_defaults_and_validation() {
        let owned = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            parse(&owned(&[])).expect("默认应当解析成功"),
            DebugCmd::AdvSlg {
                slot: 0,
                no_m: false,
                realjudge: false,
                loss: false,
                time_scale: 1,
                interrupt_frames: None,
                max_frames: DEFAULT_MAX_FRAMES,
            }
        );
        assert_eq!(
            parse(&owned(&[
                "--slot",
                "2",
                "--no-m",
                "--interrupt-frames",
                "300",
                "--max-frames",
                "9000",
            ]))
            .expect("应当解析成功"),
            DebugCmd::AdvSlg {
                slot: 2,
                no_m: true,
                realjudge: false,
                loss: false,
                time_scale: 1,
                interrupt_frames: Some(300),
                max_frames: 9000,
            }
        );
        assert!(parse(&owned(&["--slot", "12"])).is_err(), "槽越界必须报错");
        assert!(parse(&owned(&["--slot", "x"])).is_err());
        assert!(parse(&owned(&["--interrupt-frames", "0"])).is_err());
        assert!(parse(&owned(&["--max-frames", "0"])).is_err());
        assert!(parse(&owned(&["--nosuch"])).is_err(), "拼错开关必须报错");
    }

    /// 帮助节必须登记 `adv-slg`，并标注「仅 debug-tools 自测」+ 明确不使用真实键鼠。
    #[test]
    fn help_section_documents_adv_slg_as_debug_only() {
        let sub = super::super::SUBCOMMANDS
            .iter()
            .find(|s| s.name == "adv-slg")
            .expect("SUBCOMMANDS 应登记 adv-slg");
        assert!(sub.args.contains("--slot"), "参数摘要应列出 --slot：{}", sub.args);
        assert!(sub.args.contains("--no-m"));
        assert!(sub.args.contains("--max-frames"));
        let text = sub.lines.join("\n");
        assert!(text.contains("仅 debug-tools"), "必须标明仅调试构建：{text}");
        assert!(
            text.contains("不使用真实鼠标") || text.contains("无键鼠"),
            "必须说明不注入真实输入：{text}"
        );
        assert!(text.contains("--no-m"), "必须说明对照路径：{text}");
    }

    fn loss_pilot(time_scale: u32) -> Pilot {
        let mut p = pilot(Opts {
            realjudge: true,
            loss: true,
            time_scale,
            ..Opts::default()
        });
        p.phase = Phase::RealJudgeRunning;
        p
    }

    /// docs/259：64× 一次 tick 内「判出 code=6 + 0.6 s 收尾 + SLG 出栈」→ 探针整帧采不到
    /// `slg_present && last_code=Some(6)`。loss 分支必须用 `apply_slg_outcome` 的出栈快照兜底：
    /// 不 Fail、不空转、记为出栈观测、跳过 04 截图（无在屏判定帧），并继续走 05/收尾。
    #[test]
    fn loss_falls_back_to_exit_snapshot_when_no_on_screen_verdict_frame() {
        let mut p = loss_pilot(64);
        let after_pop = Obs {
            slg_present: false,
            last_code: None,
            last_code_on_exit: Some(6),
            win_on_exit: Some(false),
            elapsed_on_exit: 900.622,
            title_requested: true,
            script: "9998.scn".to_owned(),
            ..Obs::default()
        };
        let cmds = p.decide(&after_pop);
        assert!(cmds.is_empty(), "出栈快照兜底不能发 Fail / 04 截图：{cmds:?}");
        assert_eq!(p.phase, Phase::RealJudgeLossSettled);
        assert_eq!(p.observed_code, Some(6));
        assert_eq!(p.observed_win, Some(false));
        assert!((p.observed_elapsed - 900.622).abs() < 1e-4);
        assert!(p.observed_at_exit, "必须如实标记取自出栈快照");
        assert!(!p.shot_tags.contains(&"04_realjudge_loss_verdict"), "04 截图必须跳过");
        assert!(loss_code6_verdict_ok(p.observed_code, p.observed_win));
        // 后续阶段照常：SLG 已出栈 → 拍 05 → VerifyDone（不依赖 04）。
        let cmds = p.decide(&after_pop);
        assert_eq!(shots_of(&cmds), vec!["05_realjudge_loss_gameover".to_owned()]);
        assert_eq!(p.phase, Phase::RealJudgeLossSettled);
        let _ = p.decide(&after_pop);
        assert_eq!(p.phase, Phase::VerifyDone);
    }

    /// docs/259：断言没放宽 —— 出栈快照同样必须 code==6 && win==Some(false) 才算过；
    /// None / 胜局 / 胜负位缺失都不过。
    #[test]
    fn loss_verdict_predicate_stays_strict_for_exit_snapshot() {
        assert!(loss_code6_verdict_ok(Some(6), Some(false)));
        for (code, win) in [
            (Some(6), Some(true)),
            (Some(6), None),
            (Some(1), Some(false)),
            (None, Some(false)),
            (Some(5), Some(false)),
            (Some(7), Some(false)),
        ] {
            assert!(!loss_code6_verdict_ok(code, win), "code={code:?} win={win:?} 不得通过");
        }
    }

    /// docs/259：出栈快照只有在 SLG 真的出栈（`!slg_present`）且还没拿到在屏观测时才兜底；
    /// SLG 还在屏时快照不得抢先覆盖判定。
    #[test]
    fn loss_exit_snapshot_is_ignored_while_slg_still_present() {
        let mut p = loss_pilot(64);
        let running_without_code = Obs {
            slg_present: true,
            last_code: None,
            last_code_on_exit: Some(6),
            win_on_exit: Some(false),
            elapsed_on_exit: 900.622,
            battle_elapsed: 0.0,
            ..Obs::default()
        };
        let cmds = p.decide(&running_without_code);
        assert!(cmds.is_empty(), "{cmds:?}");
        assert_eq!(p.phase, Phase::RealJudgeRunning);
        assert_eq!(p.observed_code, None);
        assert!(!p.observed_at_exit);
    }

    /// docs/259：第二种 64× 时序 —— decide 先在屏采到 code=6 并请求 04，但同一帧 tick 收完尾出栈；
    /// 下一帧 `slg_present=false` 且 `last_code=None`。旧逻辑既不 Fail 也不转阶段，空转到
    /// --max-frames；现在必须转 RealJudgeLossSettled 并继续拍 05，且保留在屏观测值（不被快照覆盖）。
    #[test]
    fn loss_transitions_to_settled_when_slg_pops_in_same_tick_after_on_screen_code() {
        let mut p = loss_pilot(64);
        let on_screen = Obs {
            slg_present: true,
            last_code: Some(6),
            win: Some(false),
            battle_elapsed: 900.022,
            script: "9998.scn".to_owned(),
            ..Obs::default()
        };
        let cmds = p.decide(&on_screen);
        assert_eq!(shots_of(&cmds), vec!["04_realjudge_loss_verdict".to_owned()]);
        assert_eq!(p.observed_code, Some(6));
        assert!(!p.observed_at_exit);
        let popped = Obs {
            slg_present: false,
            last_code: None,
            last_code_on_exit: Some(6),
            win_on_exit: Some(false),
            elapsed_on_exit: 900.622,
            title_requested: true,
            script: "9998.scn".to_owned(),
            ..Obs::default()
        };
        let cmds = p.decide(&popped);
        assert!(cmds.is_empty(), "出栈后应转阶段而不是 Fail/空转：{cmds:?}");
        assert_eq!(p.phase, Phase::RealJudgeLossSettled);
        assert_eq!(p.observed_code, Some(6));
        assert_eq!(p.observed_win, Some(false));
        assert!((p.observed_elapsed - 900.022).abs() < 1e-4, "保留在屏观测的 elapsed");
        assert!(!p.observed_at_exit, "在屏观测过就不算出栈快照兜底");
        let cmds = p.decide(&popped);
        assert_eq!(shots_of(&cmds), vec!["05_realjudge_loss_gameover".to_owned()]);
        assert_eq!(p.phase, Phase::RealJudgeLossSettled);
        let _ = p.decide(&popped);
        assert_eq!(p.phase, Phase::VerifyDone);
    }

    /// docs/259：SLG 出栈但连出栈快照都没有 last_code（真·判出前出栈）→ 仍必须 Fail（原断言保留）。
    #[test]
    fn loss_fails_when_slg_pops_without_code_and_without_exit_snapshot() {
        let mut p = loss_pilot(64);
        let popped = Obs {
            slg_present: false,
            last_code: None,
            last_code_on_exit: None,
            win_on_exit: None,
            title_requested: true,
            ..Obs::default()
        };
        let cmds = p.decide(&popped);
        assert!(matches!(cmds.as_slice(), [Cmd::Fail(_)]), "{cmds:?}");
        assert_eq!(p.phase, Phase::RealJudgeRunning);
    }

    /// docs/259：探针 → Obs 透传三个出栈快照字段（缺省 None/None/0.0）。
    #[test]
    fn obs_from_probe_carries_exit_snapshot() {
        let probe = AdvSlgProbe {
            last_code_on_exit: Some(6),
            win_on_exit: Some(false),
            elapsed_on_exit: 900.622,
            ..AdvSlgProbe::default()
        };
        let o = Obs::from_probe(&probe);
        assert_eq!(o.last_code_on_exit, Some(6));
        assert_eq!(o.win_on_exit, Some(false));
        assert!((o.elapsed_on_exit - 900.622).abs() < 1e-4);
        let empty = Obs::from_probe(&AdvSlgProbe::default());
        assert_eq!(empty.last_code_on_exit, None);
        assert_eq!(empty.win_on_exit, None);
        assert_eq!(empty.elapsed_on_exit, 0.0);
    }
}
