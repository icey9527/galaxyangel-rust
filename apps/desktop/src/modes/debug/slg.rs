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
use std::collections::VecDeque;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::{App, InputEvent, Renderer, SpriteDraw};

use super::{scan, value, DebugCmd};
use crate::assets_source::Assets;
use crate::audio::slg_sfx::{play_sfx_tick, SlgSfx};
use crate::modes::slg::{
    M2ApproachSnapshot, SlgOutcome, SlgResultSoa, SlgScene,
    M2APPROACH_WE200_FIRE_SHOT_DELAY, M2APPROACH_WE200_HIT_SHOT_DELAY,
    M2HEAVY_WE202_FIRE_SHOT_DELAY, M2HEAVY_WE202_FLIGHT_SHOT_DELAY, M2HEAVY_WE202_HIT_SHOT_DELAY,
    MAX_TIME_SCALE,
};
#[cfg(feature = "debug-tools")]
use crate::modes::slg::{M2BATTLE_FINISH_AT, M2BATTLE_PAIRS};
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

/// docs/226：`m2watch` / `m2battle` 的 **04_slot1_kill 调试截图门槛**（`battle_elapsed` 秒）。
///
/// 槽 1 命中/击毁真实发生在 ≈4.025s；旧门槛 4.26s（kill age ≈0.24s）下，真实 A03 粒子发射器
/// `0.125s/个` 的新时序只出生了 2 个粒子。这里**只把调试截图门槛**后移到 5.03s：kill age ≈1.0s、
/// 外层 A03 仍 hold（`1.41s` 前 alpha=1）、稳态 8 个粒子并发（年龄 0.0..0.875s，最老粒子帧 13
/// 尚未到纯黑帧 15）→ 截图能看到完整多粒子团簇。规则/真实时序/`05_aftermath`(5.15s) 均不变；
/// 已判定（ended）时仍按旧逻辑补发事件已发生但未截的项。
const M2_KILL_SHOT_AT: f32 = 5.03;

/// docs/219：`--cam-script m2watch` 的额外关键时刻截图（既有 5 张照旧生成，这 4 张只在该脚本下多存）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum M2WatchShot {
    /// 01：槽 0 已发射（开火首 tick 后，战斗约 0.02s）。
    Launch,
    /// 02：开火持续 >1.0s → 槽 1 请求 + 第二笔燃料（战斗约 1.02s）。
    Slot1Request,
    /// 03：槽 0 命中后约 0.23s（HP 30000→16001；战斗约 3.24s；docs/221 命中连播可见窗口）。
    Slot0Hit,
    /// 04：槽 1 命中击毁后约 1.0s（HP 16001→0、MU201 消失；战斗约 5.03s；docs/226 多粒子团簇）。
    Slot1Kill,
}

impl M2WatchShot {
    const COUNT: usize = 4;
    const ALL: [M2WatchShot; Self::COUNT] = [
        M2WatchShot::Launch,
        M2WatchShot::Slot1Request,
        M2WatchShot::Slot0Hit,
        M2WatchShot::Slot1Kill,
    ];

    fn index(self) -> usize {
        match self {
            Self::Launch => 0,
            Self::Slot1Request => 1,
            Self::Slot0Hit => 2,
            Self::Slot1Kill => 3,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Launch => "01_launch",
            Self::Slot1Request => "02_slot1_request",
            Self::Slot0Hit => "03_slot0_hit",
            Self::Slot1Kill => "04_slot1_kill",
        }
    }

    /// 额外截图文件名：`slg_0111_m2watch_01_launch.png` …（既有 `slg_0111_01_waiting.png` 等不动）。
    fn file(self, payload: u16) -> String {
        format!("slg_{payload:04x}_m2watch_{}.png", self.suffix())
    }
}

/// `m2watch` 触发判定用到的 MU101 0x1002 状态快照（`SlgScene::units()` 的 `combat` 字段）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct M2WatchCombat {
    beam_shots: u32,
    beam_window_closed: bool,
    beam_slot1_requested: bool,
    beam_hit_done: bool,
    beam_slot1_hit_done: bool,
}

impl M2WatchCombat {
    fn from_scene(scene: &SlgScene) -> Option<Self> {
        let c = scene
            .units()
            .iter()
            .find(|u| u.mu_id == "MU101")
            .and_then(|u| u.combat.as_ref())?;
        Some(Self {
            beam_shots: c.beam_shots,
            beam_window_closed: c.beam_window_closed,
            beam_slot1_requested: c.beam_slot1_requested,
            beam_hit_done: c.beam_hit_done,
            beam_slot1_hit_done: c.beam_slot1_hit_done,
        })
    }
}

/// 返回本帧新到时的 `m2watch` 额外截图（按 `ALL` 顺序）。条件是「真实 0x1002 状态事件 + 战斗时间下界」：
/// 事件没发生绝不提前截；`ended`（已判定、`battle_elapsed` 不再增长）时把事件已发生但还没截的补入队，
/// 防止已判定后时间阈值永远到不了而漏图。
fn m2watch_due(
    done: &[bool; M2WatchShot::COUNT],
    elapsed: f32,
    ended: bool,
    combat: Option<M2WatchCombat>,
) -> Vec<M2WatchShot> {
    let Some(c) = combat else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, shot) in M2WatchShot::ALL.into_iter().enumerate() {
        if done[i] {
            continue;
        }
        let due = match shot {
            M2WatchShot::Launch => c.beam_shots >= 1 && (ended || elapsed >= 0.02),
            M2WatchShot::Slot1Request => {
                c.beam_window_closed && c.beam_slot1_requested && (ended || elapsed >= 1.02)
            }
            // docs/221：命中 CEffect 按真实 oe521A.tbl 时序连播（A01 起始偏移 0.067s、A04 淡入到
            // 0.233s 满亮）；把 03/04 的截图门槛从命中当帧（age≈0.03，尚未到 A01 起始偏移）后移到
            // 命中后 ~0.23s，截到真实橙红 burst+ring 同时可见的画面。仍以真实事件 + 战斗时间下界触发。
            M2WatchShot::Slot0Hit => c.beam_hit_done && (ended || elapsed >= 3.24),
            // docs/226：04 门槛后移到 5.03s（kill age≈1.0s → A03 多粒子稳态 8 并发，外层仍 hold）。
            M2WatchShot::Slot1Kill => c.beam_slot1_hit_done && (ended || elapsed >= M2_KILL_SHOT_AT),
        };
        if due {
            out.push(shot);
        }
    }
    out
}

/// docs/222：`--cam-script m2battle`（仅 debug-tools 多舰 0x1002 切片演示）的 5 张额外关键时刻
/// 截图（既有 5 张照旧生成；这 5 张只在该脚本下多存）。文件名 `slg_<payload>_m2battle_*.png`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum M2BattleShot {
    /// 01：六舰槽 0 发射后约 0.02s（全部刚出膛的火花/短束）。
    Launch,
    /// 02：槽 1 全部请求后、战斗中段（约 2.45s：六条槽 0 束约 80% + 六条槽 1 束约 48%，共 12 束）。
    Beams,
    /// 03：六舰槽 0 全部命中后约 0.23s（战斗约 3.24s；每艘 EF 目标各自受击的橙红 burst+ring）。
    Slot0Hit,
    /// 04：六舰槽 1 全部命中/击毁后约 1.0s（战斗约 5.03s；六处多粒子团簇同时可见；docs/226）。
    Slot1Kill,
    /// 05：全部真实结算/特效过期后的余波（battle_elapsed≥5.15s；目标已消失、无残留 CEffect）。
    Aftermath,
}

impl M2BattleShot {
    const COUNT: usize = 5;
    const ALL: [M2BattleShot; Self::COUNT] = [
        M2BattleShot::Launch,
        M2BattleShot::Beams,
        M2BattleShot::Slot0Hit,
        M2BattleShot::Slot1Kill,
        M2BattleShot::Aftermath,
    ];

    fn index(self) -> usize {
        match self {
            Self::Launch => 0,
            Self::Beams => 1,
            Self::Slot0Hit => 2,
            Self::Slot1Kill => 3,
            Self::Aftermath => 4,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Launch => "01_launch",
            Self::Beams => "02_beams",
            Self::Slot0Hit => "03_slot0_hit",
            Self::Slot1Kill => "04_slot1_kill",
            Self::Aftermath => "05_aftermath",
        }
    }

    /// 额外截图文件名：`slg_0111_m2battle_01_launch.png` …（既有 5 张命名不动）。
    fn file(self, payload: u16) -> String {
        format!("slg_{payload:04x}_m2battle_{}.png", self.suffix())
    }
}

/// `m2battle` 触发判定用的聚合状态快照：6 个演示 AW 中已「发射 / 槽 1 请求 / 槽 0 命中 /
/// 槽 1 命中」的艘数（全部来自各舰自己的真实 0x1002 切片计时器，互不共享）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct M2BattleCombat {
    launched: usize,
    slot1_requested: usize,
    slot0_hit: usize,
    slot1_hit: usize,
}

impl M2BattleCombat {
    fn from_scene(scene: &SlgScene) -> Option<Self> {
        let units = scene.units();
        let mut c = Self::default();
        for (aw, _) in M2BATTLE_PAIRS.iter() {
            let stats = units
                .iter()
                .find(|u| u.mu_id == *aw)
                .and_then(|u| u.combat.as_ref())?;
            if stats.beam_shots >= 1 {
                c.launched += 1;
            }
            if stats.beam_window_closed && stats.beam_slot1_requested {
                c.slot1_requested += 1;
            }
            if stats.beam_hit_done {
                c.slot0_hit += 1;
            }
            if stats.beam_slot1_hit_done {
                c.slot1_hit += 1;
            }
        }
        Some(c)
    }
}

/// 返回本帧新到时的 `m2battle` 额外截图（按 `ALL` 顺序）。条件 = 「6 舰真实 0x1002 状态事件全部
/// 到位 + 战斗时间下界」（与 `m2watch_due` 同型：事件没发生绝不提前截；`ended` 时把事件已发生
/// 但时间阈值未到的项按顺序补发）。
fn m2battle_due(
    done: &[bool; M2BattleShot::COUNT],
    elapsed: f32,
    ended: bool,
    combat: Option<M2BattleCombat>,
) -> Vec<M2BattleShot> {
    let Some(c) = combat else {
        return Vec::new();
    };
    let total = M2BATTLE_PAIRS.len();
    let mut out = Vec::new();
    for (i, shot) in M2BattleShot::ALL.into_iter().enumerate() {
        if done[i] {
            continue;
        }
        let due = match shot {
            M2BattleShot::Launch => c.launched == total && (ended || elapsed >= 0.02),
            M2BattleShot::Beams => c.slot1_requested == total && (ended || elapsed >= 2.45),
            M2BattleShot::Slot0Hit => c.slot0_hit == total && (ended || elapsed >= 3.24),
            // docs/226：04 门槛后移到 5.03s（kill age≈1.0s、8 粒子并发）；05 余波仍等 5.15s。
            M2BattleShot::Slot1Kill => c.slot1_hit == total && (ended || elapsed >= M2_KILL_SHOT_AT),
            M2BattleShot::Aftermath => c.slot1_hit == total && (ended || elapsed >= M2BATTLE_FINISH_AT),
        };
        if due {
            out.push(shot);
        }
    }
    out
}

/// docs/227/233：`--cam-script m2approach`（仅 debug-tools）的 10 张额外关键时刻截图
/// （既有 5 张照旧生成；这 10 张只在该脚本下多存）。文件名 `slg_<payload>_m2approach_*.png`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum M2ApproachShot {
    /// 01：任务启动后第 1 tick（s_old=0 → 位置仍在初始 au 帧 GA002；MU101 追尾近景）。
    Start,
    /// 02：状态0 APPROACH 途中（dist≤12000；MU101 已明显离开出生点；追尾近景）。
    ApproachMid,
    /// 03：即将进入 far 阈值前（状态0 且 dist≤4300；双舰自动取景）。
    NearFar,
    /// 04：状态1 TRANSITION（dist<4000；双舰取景）。
    State1,
    /// 05：状态1 备用档中段（dist≤2200；双舰靠近中）。
    MidSpare,
    /// 06：状态2 ATTACK-RUN（dist<800；47E0B0 直飞，owner+1184=1）。
    State2,
    /// 07：debug bridge 0x1002 束飞行中（发射后 ≥1.5s；两舰取景可见光束）。
    BridgeBeam,
    /// 08：MU201 被击毁后（阵亡 ≥0.35s；击毁爆炸可见）。
    TargetKilled,
    /// 09（docs/233）：首次 WE200 FIRE（发弹成功）后 `M2APPROACH_WE200_FIRE_SHOT_DELAY` 个 tick
    /// （真实枪口 CEffect `oe150A01` 寿命 0.100s 内、motion 已长大）；仅 debug 新图，旧 8 图时点不变。
    We200Fire,
    /// 10（docs/233）：首次 WE200 HIT（命中 MU201）后 `M2APPROACH_WE200_HIT_SHOT_DELAY` 个 tick
    /// （真实命中 CEffect `oe080A01..03` 寿命 1.110s 内）；仅 debug 新图（同窗口有特效近景机位）。
    We200Hit,
}

impl M2ApproachShot {
    const COUNT: usize = 10;
    const ALL: [M2ApproachShot; Self::COUNT] = [
        M2ApproachShot::Start,
        M2ApproachShot::ApproachMid,
        M2ApproachShot::NearFar,
        M2ApproachShot::State1,
        M2ApproachShot::MidSpare,
        M2ApproachShot::State2,
        M2ApproachShot::BridgeBeam,
        M2ApproachShot::TargetKilled,
        M2ApproachShot::We200Fire,
        M2ApproachShot::We200Hit,
    ];

    fn index(self) -> usize {
        match self {
            Self::Start => 0,
            Self::ApproachMid => 1,
            Self::NearFar => 2,
            Self::State1 => 3,
            Self::MidSpare => 4,
            Self::State2 => 5,
            Self::BridgeBeam => 6,
            Self::TargetKilled => 7,
            Self::We200Fire => 8,
            Self::We200Hit => 9,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Start => "01_start",
            Self::ApproachMid => "02_approach_mid",
            Self::NearFar => "03_near_far",
            Self::State1 => "04_state1",
            Self::MidSpare => "05_mid_spare",
            Self::State2 => "06_state2",
            Self::BridgeBeam => "07_bridge_beam",
            Self::TargetKilled => "08_target_killed",
            Self::We200Fire => "09_we200_fire",
            Self::We200Hit => "10_we200_hit",
        }
    }

    /// 额外截图文件名：`slg_0111_m2approach_01_start.png` …（既有 5 张命名不动）。
    fn file(self, payload: u16) -> String {
        format!("slg_{payload:04x}_m2approach_{}.png", self.suffix())
    }
}

/// 返回本帧新到时的 `m2approach` 额外截图（按 `ALL` 顺序）。条件 = **真实任务/移动状态**
/// （不是帧号拍脑袋）：每项一旦满足就持续为真（`pending_shot` 被既有 5 张占用时入队等下一帧，不丢图）。
fn m2approach_due(
    done: &[bool; M2ApproachShot::COUNT],
    snap: Option<M2ApproachSnapshot>,
) -> Vec<M2ApproachShot> {
    let Some(s) = snap else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, shot) in M2ApproachShot::ALL.into_iter().enumerate() {
        if done[i] {
            continue;
        }
        let due = match shot {
            M2ApproachShot::Start => s.frames >= 1,
            M2ApproachShot::ApproachMid => s.task_state == 0 && s.frames > 1 && s.dist <= 12000.0,
            // frames==0（setup 当帧、任务尚未 tick，dist 还是 0）不得误判成“已接近”！
            M2ApproachShot::NearFar => s.frames > 0 && s.task_state == 0 && s.dist <= 4300.0,
            M2ApproachShot::State1 => {
                s.task_state == 1
                    && s.state1_entered_frame
                        .map_or(false, |f| s.frames >= f + 6)
            }
            M2ApproachShot::MidSpare => s.frames > 0 && s.task_state == 1 && s.dist <= 2200.0,
            M2ApproachShot::State2 => {
                s.task_state == 2
                    && s.state2_entered_frame
                        .map_or(false, |f| s.frames >= f + 2)
            }
            M2ApproachShot::BridgeBeam => {
                s.bridge_fired && s.bridge_fired_age.map_or(false, |a| a >= 1.5)
            }
            M2ApproachShot::TargetKilled => s.target_died_age.map_or(false, |a| a >= 0.35),
            M2ApproachShot::We200Fire => s
                .we200_fx_first_fire_frame
                .map_or(false, |f| s.frames >= f + M2APPROACH_WE200_FIRE_SHOT_DELAY),
            M2ApproachShot::We200Hit => s
                .we200_fx_first_hit_frame
                .map_or(false, |f| s.frames >= f + M2APPROACH_WE200_HIT_SHOT_DELAY),
        };
        if due {
            out.push(shot);
        }
    }
    out
}

/// docs/234/235：`--cam-script m2gunfight`（仅 debug-tools / 仅 0x0111）的 15 张额外关键时刻截图
/// （既有 5 张照旧生成；这 15 张只在该脚本下多存）。文件名 `slg_<payload>_m2gunfight_*.png`。
/// 时点全部由**真实事件/真实状态机**驱动（不是固定帧号）：state1/2 进入、WE200 FIRE/HIT、
/// state2→0 回转后的真实转向/再次 state1/state2、WE200 击毁、击毁后真实 `oe050A` 爆炸
/// （A01/A02 真实网格+motion → A03 粒子发射器近似 → 尾段淡出）各阶段、收尾夹具后。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum M2GunfightShot {
    /// 01：任务启动后第 1 tick（MU101 追尾近景；state0 dist≈19043）。
    Start,
    /// 02：第一轮状态0 APPROACH 途中（dist≤12000）。
    ApproachMid,
    /// 03：第一轮进入状态1 后 6 tick（dist<4000；双舰过肩取景）。
    State1,
    /// 04：第一轮进入状态2 后 2 tick（dist<800；ATTACK-RUN）。
    State2,
    /// 05：首次 WE200 FIRE 后 `M2APPROACH_WE200_FIRE_SHOT_DELAY` tick（真实枪口 CEffect 近景）。
    FirstWe200Fire,
    /// 06：首次 WE200 HIT 后 `M2APPROACH_WE200_HIT_SHOT_DELAY` tick（真实命中 CEffect 近景）。
    FirstHit,
    /// 07：第一次 state2→state0 回转中（真实 47DBB0 Normal 减速转向，θ∈[60°,150°]；过肩双舰取景）。
    TurnState0Reengage,
    /// 08：回转后再次进入状态1（第 2 轮接近；state1 进入后 6 tick）。
    ReengageState1,
    /// 09：第 2 次进入状态2 后 2 tick（第二轮 ATTACK-RUN；仅当目标仍存活走到这里）。
    SecondPassState2,
    /// 10：MU201 被 WE200 击毁后 +2 tick（≈0.033s；最后 HIT+2；killed_by=WE200、无 0x1002
    /// bridge；此时只有黄色命中火球/目标消失/HP0，击毁大爆炸 A01 尚未起亮）。
    TargetKilledByWe200,
    /// 11：WE200 击毁后 +6 tick（age≈0.10s）：真实 A01 `oe050A01` 网格+motion 近峰值（scale≈4、
    /// 表 alpha=1）+ A02 成长中。A01 真实总寿命仅 0.133s（8 tick），故早于用户示例的 +12 tick。
    KillExplosionA01A02,
    /// 12：击毁后 +12 tick（age≈0.20s）：A02 真实网格+motion 仍明显（半尺寸≈115、alpha≈0.86）
    /// + A03 第 1 个粒子（birth 0.125s）。
    KillExplosionEarly,
    /// 13：击毁后 +60 tick（age≈1.00s）：A03 真实粒子发射器近似稳态 8 粒子并发、A03 外层 hold 满亮。
    KillExplosionMid,
    /// 14：击毁后 +111 tick（age≈1.85s）：A03 外层淡出中（≈0.56）、8 粒子各自内层 alpha 的尾段。
    KillExplosionLate,
    /// 15：收尾夹具当 tick（目标阵亡 3.0s 后 MU103→0 → judge code=7 → GameOver；finish_done）。
    Finished,
}

impl M2GunfightShot {
    const COUNT: usize = 15;
    const ALL: [M2GunfightShot; Self::COUNT] = [
        M2GunfightShot::Start,
        M2GunfightShot::ApproachMid,
        M2GunfightShot::State1,
        M2GunfightShot::State2,
        M2GunfightShot::FirstWe200Fire,
        M2GunfightShot::FirstHit,
        M2GunfightShot::TurnState0Reengage,
        M2GunfightShot::ReengageState1,
        M2GunfightShot::SecondPassState2,
        M2GunfightShot::TargetKilledByWe200,
        M2GunfightShot::KillExplosionA01A02,
        M2GunfightShot::KillExplosionEarly,
        M2GunfightShot::KillExplosionMid,
        M2GunfightShot::KillExplosionLate,
        M2GunfightShot::Finished,
    ];

    fn index(self) -> usize {
        match self {
            Self::Start => 0,
            Self::ApproachMid => 1,
            Self::State1 => 2,
            Self::State2 => 3,
            Self::FirstWe200Fire => 4,
            Self::FirstHit => 5,
            Self::TurnState0Reengage => 6,
            Self::ReengageState1 => 7,
            Self::SecondPassState2 => 8,
            Self::TargetKilledByWe200 => 9,
            Self::KillExplosionA01A02 => 10,
            Self::KillExplosionEarly => 11,
            Self::KillExplosionMid => 12,
            Self::KillExplosionLate => 13,
            Self::Finished => 14,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Start => "01_start",
            Self::ApproachMid => "02_approach_mid",
            Self::State1 => "03_state1",
            Self::State2 => "04_state2",
            Self::FirstWe200Fire => "05_first_we200_fire",
            Self::FirstHit => "06_first_hit",
            Self::TurnState0Reengage => "07_turn_state0_reengage",
            Self::ReengageState1 => "08_reengage_state1",
            Self::SecondPassState2 => "09_second_pass_state2",
            Self::TargetKilledByWe200 => "10_target_killed_by_we200",
            Self::KillExplosionA01A02 => "11_we200_kill_explosion_a01_a02",
            Self::KillExplosionEarly => "12_we200_kill_explosion_early",
            Self::KillExplosionMid => "13_we200_kill_explosion_mid",
            Self::KillExplosionLate => "14_we200_kill_explosion_late",
            Self::Finished => "15_finished",
        }
    }

    /// 额外截图文件名：`slg_0111_m2gunfight_01_start.png` …（既有 5 张命名不动）。
    fn file(self, payload: u16) -> String {
        format!("slg_{payload:04x}_m2gunfight_{}.png", self.suffix())
    }
}

/// docs/235：m2gunfight 击毁后 `oe050A` 三个阶段的截图时点（`target_died_age` 秒下界；真实
/// `battle_elapsed` 逐 tick +1/60s → 依次落在 +2 / +6 / +12 / +60 / +111 tick）。只影响 debug
/// 截图触发，不改规则/时序；真实表寿命 A01 .133 / A02 .400 / A03 2.410s。
const M2_GUNFIGHT_KILLED_SHOT_AGE: f32 = 0.033;
const M2_GUNFIGHT_EXPLOSION_A01A02_AGE: f32 = 0.095;
const M2_GUNFIGHT_EXPLOSION_EARLY_AGE: f32 = 0.19;
const M2_GUNFIGHT_EXPLOSION_MID_AGE: f32 = 0.99;
const M2_GUNFIGHT_EXPLOSION_LATE_AGE: f32 = 1.84;

/// 返回本帧新到时的 `m2gunfight` 额外截图（按 `ALL` 顺序）。条件 = 真实任务状态/回转计数/
/// WE200 FIRE/HIT/击毁事件（不是帧号拍脑袋）：每项一旦满足即入队（pending 被占则等下一帧，不丢图）。
fn m2gunfight_due(
    done: &[bool; M2GunfightShot::COUNT],
    snap: Option<M2ApproachSnapshot>,
) -> Vec<M2GunfightShot> {
    let Some(s) = snap else {
        return Vec::new();
    };
    if !s.gunfight {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, shot) in M2GunfightShot::ALL.into_iter().enumerate() {
        if done[i] {
            continue;
        }
        let due = match shot {
            M2GunfightShot::Start => s.frames >= 1,
            M2GunfightShot::ApproachMid => {
                s.reengage_count == 0 && s.task_state == 0 && s.frames > 1 && s.dist <= 12000.0
            }
            M2GunfightShot::State1 => {
                s.reengage_count == 0
                    && s.task_state == 1
                    && s.state1_entered_frame.is_some_and(|f| s.frames >= f + 6)
            }
            M2GunfightShot::State2 => {
                s.reengage_count == 0
                    && s.task_state == 2
                    && s.state2_entered_frame.is_some_and(|f| s.frames >= f + 2)
            }
            M2GunfightShot::FirstWe200Fire => s
                .we200_fx_first_fire_frame
                .is_some_and(|f| s.frames >= f + M2APPROACH_WE200_FIRE_SHOT_DELAY),
            M2GunfightShot::FirstHit => s
                .we200_fx_first_hit_frame
                .is_some_and(|f| s.frames >= f + M2APPROACH_WE200_HIT_SHOT_DELAY),
            M2GunfightShot::TurnState0Reengage => {
                s.reengage_count >= 1
                    && s.task_state == 0
                    && s.last_reengage_frame.is_some_and(|f| s.frames >= f + 8)
                    && (60.0..=150.0).contains(&s.theta_deg)
            }
            M2GunfightShot::ReengageState1 => {
                s.reengage_count >= 1
                    && s.task_state == 1
                    && s.last_state1_entered_frame.is_some_and(|f| s.frames >= f + 6)
            }
            M2GunfightShot::SecondPassState2 => {
                s.state2_entries >= 2
                    && s.task_state == 2
                    && s.last_state2_entered_frame.is_some_and(|f| s.frames >= f + 2)
            }
            M2GunfightShot::TargetKilledByWe200 => {
                s.we200_killed_by == Some("WE200")
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_KILLED_SHOT_AGE)
            }
            // docs/235：WE200 击毁后真实 oe050A 爆炸各阶段（只认 WE200 归因；0x1002 不触发）。
            M2GunfightShot::KillExplosionA01A02 => {
                s.we200_killed_by == Some("WE200")
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_EXPLOSION_A01A02_AGE)
            }
            M2GunfightShot::KillExplosionEarly => {
                s.we200_killed_by == Some("WE200")
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_EXPLOSION_EARLY_AGE)
            }
            M2GunfightShot::KillExplosionMid => {
                s.we200_killed_by == Some("WE200")
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_EXPLOSION_MID_AGE)
            }
            M2GunfightShot::KillExplosionLate => {
                s.we200_killed_by == Some("WE200")
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_EXPLOSION_LATE_AGE)
            }
            // 收尾夹具与 judge code=7 在同一 tick：此时 04_verdict 已占用 pending → 本图入队，
            // 下一 tick 发射/捕获（scene 仍在 0.6s finish 窗口内 → 画面即 finished/verdict）。
            M2GunfightShot::Finished => s.finish_done,
        };
        if due {
            out.push(shot);
        }
    }
    out
}

/// docs/237：`--cam-script m2heavy`（仅 debug-tools）的 13 张额外关键时刻截图
/// （既有 5 张照旧生成；这 13 张只在该脚本下多存）。文件名 `slg_<payload>_m2heavy_*.png`。
/// 全部条件由真实任务状态/回转计数/WE202 LAUNCH/HIT/HP/kill FX 时点驱动（不按帧号拍脑袋）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum M2HeavyShot {
    /// 01：任务启动后第 1 tick（初始位置/追尾近景）。
    Start,
    /// 02：状态0 APPROACH 途中（dist≤12000）。
    ApproachMid,
    /// 03：首次状态1 TRANSITION（进入后 +6 tick）。
    State1,
    /// 04：首次状态2 ATTACK-RUN（进入后 +2 tick）。
    State2,
    /// 05：首次 WE202 LAUNCH 后 `M2HEAVY_WE202_FIRE_SHOT_DELAY` tick（近景拍真实枪口 oe103A01）。
    FirstWe202Launch,
    /// 06：首发 WE202 在飞（docs/238：LAUNCH 后 ≥`M2HEAVY_WE202_FLIGHT_SHOT_DELAY`=48 tick ≈0.80s、
    /// active>0、尚未命中）——此时用**真实弹体** `oe403A.mox`（真实 3D 网格，真实尺度 1.0）的
    /// 侧后跟拍近景，画面中可见真实导弹弹身/喷口。
    We202Flight,
    /// 07：首次 WE202 HIT 后 `M2HEAVY_WE202_HIT_SHOT_DELAY` tick（近景拍真实命中 oe050A 爆炸/HP 大降）。
    We202Hit,
    /// 08：state2→state0 真实回转再攻（theta 60..150°）。
    TurnState0Reengage,
    /// 09：再次进入状态1。
    ReengageState1,
    /// 10：再攻（reengage≥1）阶段 WE200 FIRE 后 +2 tick（真实再攻开火；真机该轮再攻在状态1即击杀，从未二次进入状态2）。
    ReengageWe200Fire,
    /// 11：最终击杀 moment（目标阵亡后 ≥0.033s；killer 按实际 WE200/WE202）。
    TargetKilled,
    /// 12：击毁 oe050A 爆炸中段（阵亡后 ≥0.99s）。
    KillExplosionMid,
    /// 13：收尾夹具 → GameOver。
    Finished,
}

impl M2HeavyShot {
    const COUNT: usize = 13;
    const ALL: [M2HeavyShot; Self::COUNT] = [
        M2HeavyShot::Start,
        M2HeavyShot::ApproachMid,
        M2HeavyShot::State1,
        M2HeavyShot::State2,
        M2HeavyShot::FirstWe202Launch,
        M2HeavyShot::We202Flight,
        M2HeavyShot::We202Hit,
        M2HeavyShot::TurnState0Reengage,
        M2HeavyShot::ReengageState1,
        M2HeavyShot::ReengageWe200Fire,
        M2HeavyShot::TargetKilled,
        M2HeavyShot::KillExplosionMid,
        M2HeavyShot::Finished,
    ];

    fn index(self) -> usize {
        match self {
            Self::Start => 0,
            Self::ApproachMid => 1,
            Self::State1 => 2,
            Self::State2 => 3,
            Self::FirstWe202Launch => 4,
            Self::We202Flight => 5,
            Self::We202Hit => 6,
            Self::TurnState0Reengage => 7,
            Self::ReengageState1 => 8,
            Self::ReengageWe200Fire => 9,
            Self::TargetKilled => 10,
            Self::KillExplosionMid => 11,
            Self::Finished => 12,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Start => "01_start",
            Self::ApproachMid => "02_approach_mid",
            Self::State1 => "03_state1",
            Self::State2 => "04_state2",
            Self::FirstWe202Launch => "05_first_we202_launch_muzzle",
            Self::We202Flight => "06_we202_missile_flight",
            Self::We202Hit => "07_we202_hit_explosion",
            Self::TurnState0Reengage => "08_turn_state0_reengage",
            Self::ReengageState1 => "09_reengage_state1",
            Self::ReengageWe200Fire => "10_reengage_we200_fire",
            Self::TargetKilled => "11_target_killed",
            Self::KillExplosionMid => "12_kill_explosion_mid",
            Self::Finished => "13_finished",
        }
    }

    /// 额外截图文件名：`slg_0111_m2heavy_01_start.png` …（既有 5 张命名不动）。
    fn file(self, payload: u16) -> String {
        format!("slg_{payload:04x}_m2heavy_{}.png", self.suffix())
    }
}

/// 返回本帧新到时的 `m2heavy` 额外截图（按 `ALL` 顺序）。条件 = 真实任务状态/回转计数/
/// WE202 LAUNCH/HIT/阵亡/kill FX（不是帧号拍脑袋）：每项一旦满足即入队（pending 被占则等下一帧，不丢图）。
fn m2heavy_due(
    done: &[bool; M2HeavyShot::COUNT],
    snap: Option<M2ApproachSnapshot>,
) -> Vec<M2HeavyShot> {
    let Some(s) = snap else {
        return Vec::new();
    };
    if !s.heavy {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, shot) in M2HeavyShot::ALL.into_iter().enumerate() {
        if done[i] {
            continue;
        }
        let due = match shot {
            M2HeavyShot::Start => s.frames >= 1,
            M2HeavyShot::ApproachMid => {
                s.reengage_count == 0 && s.task_state == 0 && s.frames > 1 && s.dist <= 12000.0
            }
            M2HeavyShot::State1 => {
                s.reengage_count == 0
                    && s.task_state == 1
                    && s.state1_entered_frame.is_some_and(|f| s.frames >= f + 6)
            }
            M2HeavyShot::State2 => {
                s.reengage_count == 0
                    && s.task_state == 2
                    && s.state2_entered_frame.is_some_and(|f| s.frames >= f + 2)
            }
            M2HeavyShot::FirstWe202Launch => s
                .we202_fx_first_fire_frame
                .is_some_and(|f| s.frames >= f + M2HEAVY_WE202_FIRE_SHOT_DELAY),
            M2HeavyShot::We202Flight => {
                s.target_alive
                    && s.we202_fx_first_fire_frame
                        .is_some_and(|f| s.frames >= f + M2HEAVY_WE202_FLIGHT_SHOT_DELAY)
                    && s.we202_active_shots > 0
                    && s.we202_hits == 0
            }
            M2HeavyShot::We202Hit => {
                s.we202_hits >= 1
                    && s.we202_fx_first_hit_frame
                        .is_some_and(|f| s.frames >= f + M2HEAVY_WE202_HIT_SHOT_DELAY)
            }
            M2HeavyShot::TurnState0Reengage => {
                s.reengage_count >= 1
                    && s.task_state == 0
                    && s.last_reengage_frame.is_some_and(|f| s.frames >= f + 8)
                    && (60.0..=150.0).contains(&s.theta_deg)
            }
            M2HeavyShot::ReengageState1 => {
                s.reengage_count >= 1
                    && s.task_state == 1
                    && s.last_state1_entered_frame.is_some_and(|f| s.frames >= f + 6)
            }
            M2HeavyShot::ReengageWe200Fire => {
                s.target_alive
                    && s.reengage_count >= 1
                    && s.last_reengage_frame.is_some_and(|r| {
                        s.we200_fx_last_fire_frame
                            .is_some_and(|f| f > r && s.frames >= f + M2APPROACH_WE200_FIRE_SHOT_DELAY)
                    })
            }
            M2HeavyShot::TargetKilled => {
                matches!(s.we200_killed_by, Some("WE200") | Some("WE202"))
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_KILLED_SHOT_AGE)
            }
            M2HeavyShot::KillExplosionMid => {
                matches!(s.we200_killed_by, Some("WE200") | Some("WE202"))
                    && s.target_died_age
                        .is_some_and(|a| a >= M2_GUNFIGHT_EXPLOSION_MID_AGE)
            }
            // 收尾夹具与 judge code=7 在同一 tick：本图入队，下一 tick 发射/捕获（0.6s finish 窗口内）。
            M2HeavyShot::Finished => s.finish_done,
        };
        if due {
            out.push(shot);
        }
    }
    out
}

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

/// 把 [`AutoInput`] 映射为自动注入的那**一次**输入事件；`None` = 不注入（`--slg-preview` 的
/// `auto=none` 即此路径：等待真实窗口 Enter/左键事件经 `Sandbox::input` 转发给 `SlgScene::handle`）。
fn auto_input_event(auto: AutoInput) -> Option<InputEvent> {
    match auto {
        AutoInput::Confirm => Some(InputEvent::Confirm),
        AutoInput::Click => Some(InputEvent::Click {
            x: 320.0,
            y: 240.0,
        }),
        AutoInput::Esc => Some(InputEvent::Cancel),
        AutoInput::None => None,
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
        &[
            "--payload",
            "--auto",
            "--expect",
            "--max-frames",
            "--camera",
            "--cam-script",
            "--time-scale",
        ],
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
            "none" | "orbit" | "zoom" | "drag" | "pan" | "toggle" | "numpadpan" | "numpadzoom" | "hoverbtn" | "hoverpad" | "draghold" | "beamtest" | "lowfuel" | "hoverslot" | "hpstates" | "hpstateshover" | "collapse" | "collapseexpand" | "collapseaway" | "cambutton" | "cambuttontwice" | "ratgreen" | "horizon" | "m2watch" | "m2battle" | "m2approach" | "m2gunfight" | "m2heavy" | "m2key" | "m2efduel" | "m2realjudge" | "m2realjudgeloss" => low,
            _ => return Err(format!("--cam-script 只支持 orbit/zoom/drag/pan/toggle/numpadpan/numpadzoom/hoverbtn/hoverpad/draghold/beamtest/lowfuel/hoverslot/hpstates/hpstateshover/collapse/collapseexpand/collapseaway/cambutton/cambuttontwice/ratgreen/horizon/m2watch/m2battle/m2approach/m2gunfight/m2heavy/m2key/m2efduel/m2realjudge/m2realjudgeloss/none，拿到 {raw:?}")),
            }
        }
    };
    // docs/251：`--time-scale N` 只对 `--cam-script m2realjudge` 有效（其它路线解析期就拒绝，
    // 避免“以为加速了其实没加速”的静默失败）。默认 1 = 旧行为（一帧一步）。
    let time_scale = match value(args, "--time-scale")? {
        Some(raw) => raw
            .parse::<u32>()
            .ok()
            .filter(|n| *n >= 1 && *n <= MAX_TIME_SCALE)
            .ok_or_else(|| {
                format!("--time-scale 需要 1..={MAX_TIME_SCALE} 的整数，拿到 {raw:?}")
            })?,
        None => 1,
    };
    // docs/252：`m2realjudgeloss`（= realjudge + 占位压制）同样允许 `--time-scale`（900 s 必须加速）。
    let time_scale_route = matches!(cam_script.as_str(), "m2realjudge" | "m2realjudgeloss");
    if time_scale != 1 && !time_scale_route {
        return Err(format!(
            "--time-scale 只对 --cam-script m2realjudge / m2realjudgeloss 生效（当前 cam-script={cam_script:?}；\
             其它路线必须保持 1× 以保证逐帧/逐像素回归）"
        ));
    }
    // docs/252：`m2realjudgeloss` 的预期结局是**失败**（900 s → code 6 → GameOver）。没显式给
    // `--expect` 时默认按 gameover 判 PASS（给了就一直用调用方的值，不静默覆盖）。
    let expected = if value(args, "--expect")?.is_none() && cam_script == "m2realjudgeloss" {
        Expected::GameOver
    } else {
        expected
    };
    Ok(DebugCmd::SlgSandbox {
        payload,
        auto: auto_name(auto).to_owned(),
        expect: expected.name().to_owned(),
        max_frames,
        camera,
        cam_script,
        time_scale,
    })
}

/// 执行 `--debug slg`。
pub(super) fn run(
    payload: u16,
    auto: &str,
    expect: &str,
    max_frames: u64,
    camera: &str,
    cam_script: &str,
    time_scale: u32,
) -> ExitCode {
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
        "m2watch" => "m2watch",
        "m2battle" => "m2battle",
        "m2approach" => "m2approach",
        "m2gunfight" => "m2gunfight",
        "m2heavy" => "m2heavy",
        "m2key" => "m2key",
        "m2efduel" => "m2efduel",
        "m2realjudge" => "m2realjudge",
        // docs/252：`m2realjudgeloss` = m2realjudge + 显式调试压制双方占位伤害（失败分支）。
        "m2realjudgeloss" => "m2realjudgeloss",
        other => {
            eprintln!("--cam-script 只支持 orbit/zoom/drag/pan/toggle/numpadpan/numpadzoom/hoverbtn/hoverpad/draghold/beamtest/lowfuel/hoverslot/hpstates/hpstateshover/collapse/collapseexpand/collapseaway/cambutton/cambuttontwice/ratgreen/horizon/m2watch/m2battle/m2approach/m2gunfight/m2heavy/m2key/m2efduel/m2realjudge/m2realjudgeloss/none，拿到 {other:?}");
            return ExitCode::FAILURE;
        }
    };
    // docs/251/252：`--time-scale` 只对 `m2realjudge` / `m2realjudgeloss`（解析期已拒绝其它组合，
    // 这里再守一道）。
    if time_scale != 1 && !matches!(cam_script, "m2realjudge" | "m2realjudgeloss") {
        eprintln!(
            "--time-scale 只对 --cam-script m2realjudge / m2realjudgeloss 生效（当前 cam-script={cam_script:?}）"
        );
        return ExitCode::FAILURE;
    }
    sandbox_run(
        payload, auto, expected, max_frames, camera, cam_script, time_scale, false,
    )
}

// ---------------------------------------------------------------------------
// docs/239：顶层玩家入口 `--slg-preview`（真实战斗预览；复用同一 SLG 沙箱）
// ---------------------------------------------------------------------------

/// `--slg-preview` 的固定运行参数（docs/239）：payload=0x0111、cam_script=`m2key`（frame 3 注入
/// M 键装载预览）、auto=none（**等待真实玩家 Enter/左键，不自动开打**）、expect=any、camera=cam1。
const PREVIEW_PAYLOAD: u16 = 0x0111;
const PREVIEW_MAX_FRAMES: u64 = 200_000;
const PREVIEW_CAMERA: &str = "cam1";
const PREVIEW_CAM_SCRIPT: &str = "m2key";

/// 预览参数（纯函数，供单测断言「auto none 时预览不会自动开打」）。
///
/// docs/241：预览**不形成 M1 outcome**（无 GameOver/Advance），因此 expect 恒为 `any`（旧
/// `expect=gameover` 仅属于旧调试路线 `m2heavy` 等）。`smoke=true` 仅对应环境变量
/// `GA_PREVIEW_AUTO_CONFIRM=1` 的自动化 smoke：用既有 `auto=confirm`（frame 4 注入一次
/// Confirm）跑完整场真实子集预览直到自然结束，不写进用户帮助。
fn preview_run_params(smoke: bool) -> (u16, AutoInput, Expected, u64, &'static str, &'static str) {
    let (auto, expected) = if smoke {
        (AutoInput::Confirm, Expected::Any)
    } else {
        (AutoInput::None, Expected::Any)
    };
    (
        PREVIEW_PAYLOAD,
        auto,
        expected,
        PREVIEW_MAX_FRAMES,
        PREVIEW_CAMERA,
        PREVIEW_CAM_SCRIPT,
    )
}

/// docs/239：`--slg-preview` 入口（仅 debug-tools；面向玩家的真实战斗预览）。
///
/// 复用现有 [`sandbox_run`]（同一 640×480 真窗口 / GPU 渲染 / 真实 3D / 截图 / summary / 收尾）：
/// * payload=0x0111、camera=cam1、cam_script=`m2key`：frame 3 由沙箱向真实 `SlgScene::handle`
///   注入 `InputEvent::SlgKey(0x4D)`（M 键），走 `SlgScene::debug_preview_load_on_m` 正常输入入口，
///   装载 `debug_m2heavy_setup()` + `debug_m2approach_view()`（WE200+WE202）；
/// * auto=none / expect=any：之后**不注入任何输入**，等待玩家真实 Enter 或鼠标左键 → 窗口事件层
///   转成 `InputEvent::Confirm` / `Click` → `SlgScene::handle` → `issue_all_attack` 开打；
/// * Backspace（SlgKey 0x08）：预览中随时结束预览并返回 M1 等待（仍在本独立沙箱场景内；
///   可再次按 M 装载，或 Esc/关窗退出）；预览自然结束后按 Backspace/Enter/左键 同样返回等待。
/// * Esc / 关窗退出：rt-gfx 的 `exit_on_escape(true)` 把 Esc 当作退出（发 `Quit` 并结束事件循环，
///   **不会**把 `Cancel` 送给 SlgScene 误触发「不下令开打」）；没有 outcome 且未失败 = 正常退出（0）。
/// * 预览自然结束（MU201 被真实 WE200/WE202 击毁 + 击毁爆炸播完 3.0s → `preview_finished=true`）：
///   打印 `[slg-preview] PREVIEW ENDED: MU201 destroyed ... MU103 alive ... outcome=None`，
///   成功退出 0（**不是** PASS outcome=GameOver）；手动模式保持结束帧显示，Esc/关窗退出 0。
/// * `GA_PREVIEW_AUTO_CONFIRM=1`（仅自动化 smoke，不写进用户帮助）：用既有 auto=confirm 由
///   frame 4 的自动 Confirm 跑完整场预览，自然结束后自动结束退出 0。
///
/// 限制（诚实边界）：这是进入真实战斗引擎的**预览入口**；任务由 debug 注入（非原版默认局/非完整 1:1），
/// 仅在默认 release（含 debug-tools feature）可用；无 debug-tools 的构建由 main.rs 打印「此构建不含预览」并失败。
pub(crate) fn run_preview() -> ExitCode {
    let smoke = std::env::var("GA_PREVIEW_AUTO_CONFIRM")
        .map(|v| v.trim() == "1")
        .unwrap_or(false);
    let (payload, auto, expected, max_frames, camera, cam_script) = preview_run_params(smoke);
    println!("[slg-preview] --slg-preview：真实战斗预览（640x480 真窗口；MU101 对 MU201；WE200+WE202 单舰子集，非原版完整战斗/非默认局）");
    println!("[slg-preview] 按 Enter 或鼠标左键开始；预览中按 Backspace 结束预览并返回等待；Esc 或关窗退出（Esc 直接退出，不会开打）");
    println!("[slg-preview] 预览结束 = MU201 被真实子集击毁 + 击毁爆炸播完（不压 MU103、不进入 M1 judge/finalize；outcome=None 属预期，不是失败）");
    if smoke {
        println!("[slg-preview] GA_PREVIEW_AUTO_CONFIRM=1（仅自动化 smoke）：auto=confirm（frame 4 注入一次 Confirm）→ 跑完整场预览直到自然结束");
    } else {
        println!("[slg-preview] auto=none：等待真实玩家 Enter/鼠标左键；不自动 Confirm");
    }
    // docs/251：`--slg-preview` 恒 1×（预览路线不加速；旧行为不变）。
    sandbox_run(payload, auto, expected, max_frames, camera, cam_script, 1, true)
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
    /// docs/251：`--time-scale N`（**只** `--cam-script m2realjudge` 允许；其它路线解析期就拒绝）。
    ///
    /// 语义 = **每个渲染帧跑 N 个 1/60 s 模拟 tick**（不是把 dt 乘大）：每一 tick 的 `dt` 仍是
    /// `1/60`，所以 16 帧 dt 环 / `0.16` 钳位 / judge 时序 / 真实子集的冷却与积分**与 1× 逐 tick
    /// 完全一致**，只是渲染帧数变少。**时间加速属调试，非原版**（原版没有加速输出；真实玩家看到的
    /// 是 1×）。默认 1 → 所有旧路线行为不变。
    time_scale: u32,
    /// draghold：frame 3 按下并移动，直到 frame 12 才释放（让 frame 10 的截图看到 L 按下态）。
    drag_release_pending: bool,
    /// docs/204：collapseexpand 在 frame 3 折叠后，frame 24 再点折叠底条重新展开（验证两态切换）。
    collapse_expand_pending: bool,
    /// docs/205：collapseaway 在 frame 3 折叠后，frame 22 把鼠标移开底条（验证非悬停普通 pgcbt00）。
    collapse_away_pending: bool,
    /// docs/207：cambuttontwice 在 frame 3 点击 pgcbt02 → cam2 后，frame 24 再点同一按钮 → 回 cam1。
    cambutton_twice_pending: bool,
    /// docs/219：`--cam-script m2watch` 的四个额外截图是否已入队（见 [`M2WatchShot`]）。
    m2watch_done: [bool; M2WatchShot::COUNT],
    /// docs/219：`m2watch` 额外截图队列。既有截图 `pending_shot` 占用时在此等待（不丢图、不改既有图时序）。
    m2watch_queue: VecDeque<M2WatchShot>,
    /// docs/222：`--cam-script m2battle` 的 5 张额外截图是否已入队（见 [`M2BattleShot`]）。
    m2battle_done: [bool; M2BattleShot::COUNT],
    /// docs/222：`m2battle` 额外截图队列（`pending_shot` 占用时在此等待，不丢图、不改既有图时序）。
    m2battle_queue: VecDeque<M2BattleShot>,
    /// docs/227：`--cam-script m2approach` 的 8 张额外截图是否已入队（见 [`M2ApproachShot`]）。
    m2approach_done: [bool; M2ApproachShot::COUNT],
    /// docs/227：`m2approach` 额外截图队列（`pending_shot` 占用时在此等待，不丢图、不改既有图时序）。
    m2approach_queue: VecDeque<M2ApproachShot>,
    /// docs/234/235：`--cam-script m2gunfight` 的 15 张额外截图是否已入队（见 [`M2GunfightShot`]）。
    m2gunfight_done: [bool; M2GunfightShot::COUNT],
    /// docs/234：`m2gunfight` 额外截图队列（`pending_shot` 占用时在此等待，不丢图、不改既有图时序）。
    m2gunfight_queue: VecDeque<M2GunfightShot>,
    /// docs/237：`--cam-script m2heavy` 的 13 张额外截图是否已入队（见 [`M2HeavyShot`]）。
    m2heavy_done: [bool; M2HeavyShot::COUNT],
    /// docs/237：`m2heavy` 额外截图队列（`pending_shot` 占用时在此等待，不丢图、不改既有图时序）。
    m2heavy_queue: VecDeque<M2HeavyShot>,
    /// docs/241：真实战斗预览（`--slg-preview` / `--cam-script m2key`，payload 0x0111）自然结束
    /// 检测/结束提示/结束截图状态。旧调试路线恒 false。
    preview_end_seen: bool,
    preview_end_shot_pending: bool,
    preview_end_shot_requested: bool,
    phase: Phase,
    scene: Option<SlgScene>,
    /// 真实 0x1002 战斗音效（SE21 命中音 / SE20 静默日志）：**首次 drain 到真实事件时才打开**；
    /// 默认 M1 占位局零事件 → 不打开容器、不解码、不碰音频。退出/Drop/收尾时停止并回收线程。
    sfx: Option<SlgSfx>,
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
    fn new(
        payload: u16,
        auto: AutoInput,
        expected: Expected,
        max_frames: u64,
        cam_script: &'static str,
        time_scale: u32,
    ) -> Self {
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
                    time_scale,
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
            time_scale,
            drag_release_pending: false,
            collapse_expand_pending: false,
            collapse_away_pending: false,
            cambutton_twice_pending: false,
            m2watch_done: [false; M2WatchShot::COUNT],
            m2watch_queue: VecDeque::new(),
            m2battle_done: [false; M2BattleShot::COUNT],
            m2battle_queue: VecDeque::new(),
            m2approach_done: [false; M2ApproachShot::COUNT],
            m2approach_queue: VecDeque::new(),
            m2gunfight_done: [false; M2GunfightShot::COUNT],
            m2gunfight_queue: VecDeque::new(),
            m2heavy_done: [false; M2HeavyShot::COUNT],
            m2heavy_queue: VecDeque::new(),
            preview_end_seen: false,
            preview_end_shot_pending: false,
            preview_end_shot_requested: false,
            phase: Phase::Slg,
            scene: None,
            sfx: None,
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
        time_scale: u32,
    ) -> Self {
        Self {
            assets: None,
            payload,
            auto,
            expected,
            max_frames,
            cam_script,
            time_scale,
            drag_release_pending: false,
            collapse_expand_pending: false,
            collapse_away_pending: false,
            cambutton_twice_pending: false,
            m2watch_done: [false; M2WatchShot::COUNT],
            m2watch_queue: VecDeque::new(),
            m2battle_done: [false; M2BattleShot::COUNT],
            m2battle_queue: VecDeque::new(),
            m2approach_done: [false; M2ApproachShot::COUNT],
            m2approach_queue: VecDeque::new(),
            m2gunfight_done: [false; M2GunfightShot::COUNT],
            m2gunfight_queue: VecDeque::new(),
            m2heavy_done: [false; M2HeavyShot::COUNT],
            m2heavy_queue: VecDeque::new(),
            preview_end_seen: false,
            preview_end_shot_pending: false,
            preview_end_shot_requested: false,
            phase: Phase::Done,
            scene: None,
            sfx: None,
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

    /// 每帧 `scene.tick` 后 drain 真实 0x1002 + WE200 音效事件并派发。
    ///
    /// * 默认 M1 / 未开火的局零事件 → 直接返回，不打开 SlgSfx（零音频开销）；
    /// * `BeamHit` → `play_hit()`（SE21，真实 `seb_0711.wav`；同帧多舰合并为一次）；
    /// * `BeamStart` → `play_start()`（SE20 资源缺失，只打一次静默日志）。
    /// * docs/233 `We200Fire` → `play_we200_fire()`（SE38 → `seb_0504.wav`，同 id 短去重 + `#1=2` 实例池）；
    /// * docs/233 `We200Hit` → `play_we200_hit()`（SE60 → `seb_0605.wav`，独立实例池）。
    /// 事件只来自真实 0x1002 路径（`SlgScene::step_beam_unit`）与 debug m2approach 的 WE200 链
    /// （FIRE 发弹成功 / HIT 命中 MU201）；M1 占位永不产生。两路日志分别 `[SLG-SFX]` / `[SLG-WE200-SFX]`。
    fn drain_sfx_events(&mut self) {
        let Some(scene) = self.scene.as_mut() else {
            return;
        };
        let events = scene.drain_sfx_events();
        // docs/242 §6.1：归并 + 日志 + 懒建播放器 + 派发全部走 `audio::slg_sfx` 的共享入口
        //（正常 AdvScene 的 SLG 分支用同一个函数，避免两份 7 臂 match 漂移）。
        // 空事件 → 内部立即 return：不构造 SlgSfx、不打印、不建线程（行为与旧内联版逐字一致）。
        play_sfx_tick(&mut self.sfx, &events);
    }

    /// 停止并回收仍在播的命中音（退出 / 收尾 / Drop；幂等）。
    fn stop_sfx(&mut self) {
        if let Some(sfx) = self.sfx.as_mut() {
            sfx.stop();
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

    /// `--cam-script m2watch` / `m2battle`：把对应队列里最前面的额外截图发出（`pending_shot`
    /// 一次只能有一个；被既有 5 张的 pending 占用时继续等下一帧，不覆盖、不丢图）。
    fn extra_pump(&mut self, renderer: &mut Renderer) {
        if self.pending_shot.is_some() {
            return;
        }
        match self.cam_script {
            "m2watch" => {
                if let Some(shot) = self.m2watch_queue.pop_front() {
                    let name = shot.file(self.payload);
                    println!("[slg-sandbox] m2watch 额外截图 → {name}");
                    self.request_shot(renderer, name);
                }
            }
            "m2battle" => {
                if let Some(shot) = self.m2battle_queue.pop_front() {
                    let name = shot.file(self.payload);
                    println!("[slg-sandbox] m2battle 额外截图 → {name}");
                    self.request_shot(renderer, name);
                }
            }
            "m2approach" => {
                if let Some(shot) = self.m2approach_queue.pop_front() {
                    let name = shot.file(self.payload);
                    println!("[slg-sandbox] m2approach 额外截图 → {name}");
                    self.request_shot(renderer, name);
                }
            }
            "m2gunfight" => {
                if let Some(shot) = self.m2gunfight_queue.pop_front() {
                    let name = shot.file(self.payload);
                    println!("[slg-sandbox] m2gunfight 额外截图 → {name}");
                    self.request_shot(renderer, name);
                }
            }
            "m2heavy" | "m2key" | "m2efduel" => {
                // docs/239：`m2key` 复用 m2heavy 的 13 个时点/文件名/入队逻辑（入口不同：M 键装载）。
                if let Some(shot) = self.m2heavy_queue.pop_front() {
                    let name = shot.file(self.payload);
                    println!("[slg-sandbox] m2heavy 额外截图 → {name}");
                    self.request_shot(renderer, name);
                }
            }
            _ => {}
        }
    }

    fn auto_event(&self) -> Option<InputEvent> {
        auto_input_event(self.auto)
    }

    /// docs/241：本沙箱路线是否走**玩家真实战斗预览**（`--slg-preview` 与 `--cam-script m2key`
    /// 都经 frame 3 的 M 键进入 preview=true；仅 0x0111）。旧 `m2heavy` 等路线恒 false。
    fn is_preview_route(&self) -> bool {
        self.payload == 0x0111 && (self.cam_script == "m2key" || self.cam_script == "m2efduel")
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
        // 1b) `m2watch` / `m2battle` 额外截图队列：pending 空出来就发下一张（Phase::Done 等最后一张时也走这里）。
        self.extra_pump(renderer);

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
                        "m2watch" => {
                            // docs/219：M2 0x1002 两槽命中真机观察（仅 debug）。先走既有 debug_beam_test()
                            // （把 M1 判定用的 MU101 挪到 MU201 旁 1500、只给它下令），再把 3D 的 MU101
                            // 实例也挪到 MU201 旁并把 cam1/cam2 调到同时容纳两舰的观测机位；
                            // 不注入任何 InputEvent，后续仍由既有自动 Confirm（frame 4）开打。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_beam_test();
                                scene.debug_m2watch_view();
                            }
                        }
                        "m2battle" => {
                            // docs/222：多舰 0x1002 切片演示（仅 debug-tools / 仅 0x0111）。先做规则层
                            // 夹具（6 AW 进各自目标的 1500 射程、HP 防护、白名单），再把 12 个 3D 实例
                            // 摆成 2×3 编队并取景；不注入任何 InputEvent，后续仍由既有自动 Confirm
                            // （frame 4）触发 issue_all_attack 的 m2battle 演示下令分支。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_m2battle_setup();
                                scene.debug_m2battle_view();
                            }
                        }
                        "m2approach" => {
                            // docs/227：单舰无避碰真实移动子集（仅 debug-tools / 仅 0x0111）。先建立
                            // debug 注入任务（MU101→MU201，从 au 帧出生世界矩阵起跑真实 489E50 状态机 +
                            // 47DBB0/E0B0/E170 + 455C20 普通分支），再设初始观测机位（追踪 MU101 近景）；
                            // 不注入 InputEvent，后续仍由既有自动 Confirm（frame 4）进入 issue_all_attack
                            // 的 m2approach 分支（只确认任务启动，不下 M1 全军攻击令/不进入占位战斗）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_m2approach_setup();
                                scene.debug_m2approach_view();
                            }
                        }
                        "m2heavy" => {
                            // docs/237：m2gunfight 基础 + 槽3 WE202 中型导弹（仅 debug-tools / 仅 0x0111）。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_m2heavy_setup();
                                scene.debug_m2approach_view();
                            }
                        }
                        "m2efduel" => {
                            // docs/245：`--cam-script m2efduel` —— 调试对局：MU101 侧 WE200/WE202
                            // 发弹被压到 0（**调试压制，非原版行为**），只观察 MU201 槽0 WE670 还击。
                            // 与 preview 完全同一套真实移动/火控/弹道/345 伤害/FX/SE 代码（preview=true，
                            // 因为只有 preview 才驱动 EF 还击），差别只是 `ef_duel_suppress_mu101`。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_m2efduel_setup();
                                scene.debug_m2approach_view();
                            }
                        }
                        "m2realjudge" | "m2realjudgeloss" => {
                            // docs/251（**仅 debug-tools / 仅 0x0111**）：真实战斗 + **真实判定**。
                            // 与 preview 完全同一套视觉/火控（preview=true：不画 debug 横幅、真炮塔转向、
                            // 真 FX/SE、WE670 还击），唯一差别 = **不冻结 judge**：`battle_elapsed`/`timer`
                            // 照常累加、M1 七条判定照常跑 → last_code/win/outcome/victory_write 真产生；
                            // 预览结束（preview_finished）也不再回 M1 等待，而是让 judge 决定结局。
                            // 其余 17 个单位继续走 M1 占位（占位不碰 MU101/MU201），所以 code 1 需要
                            // “真实打死 MU201 + 占位打死其余 12 个”（docs/250 §5.2）。
                            // `--time-scale N`（可选）在这里生效（每渲染帧 N 个 1/60s 子步）。
                            // docs/252：`m2realjudgeloss` = 同一套真实战斗 + **显式调试压制双方的
                            // M1 占位伤害** → 12 个 EF 不会死 → 只剩 900 s 到 → code 6 负（失败分支）。
                            let loss = self.cam_script == "m2realjudgeloss";
                            if self.payload != 0x0111 {
                                println!(
                                    "[slg-sandbox] cam-script {} 仅支持 payload=0x0111（当前 0x{:04X}）→ 不装载，按默认局流程",
                                    self.cam_script,
                                    self.payload
                                );
                            } else if let Some(scene) = self.scene.as_mut() {
                                if loss {
                                    scene.debug_m2realjudge_loss_setup();
                                } else {
                                    scene.debug_m2realjudge_setup();
                                }
                                // docs/252：`--time-scale N` **必须在装载之后**设（`debug_set_time_scale`
                                // 要求 `real_judge=true`；docs/251 把它放在装载前 → 真机上一直静默不生效）。
                                if self.time_scale != 1 {
                                    match scene.debug_set_time_scale(self.time_scale) {
                                        Ok(()) => println!(
                                            "[slg-sandbox] --time-scale {}×（仅 m2realjudge/m2realjudgeloss；**调试加速，非原版**）：每渲染帧 {} 个 1/60s 子步（每子步 dt 不变）",
                                            self.time_scale, self.time_scale
                                        ),
                                        Err(e) => eprintln!("[slg-sandbox] --time-scale 未生效：{e}"),
                                    }
                                }
                                scene.debug_m2approach_view();
                            }
                        }
                        "m2key" => {
                            // docs/239：**不直接调用 debug_m2heavy_setup**；向真实 `SlgScene::handle`
                            // 注入 M 键（SlgKey 0x4D），让 SlgScene 正常输入入口（awaiting_order +
                            // payload==0x0111 + 尚未启用 debug_m2approach）装载 m2heavy 预览。
                            // 之后仍由既有自动 Confirm（AUTO_INPUT_FRAME=4）照常走正常 Confirm 开打。
                            // 仅 0x0111：其它 payload 不注入（M 在 SlgScene 里也只对 0x0111 生效）。
                            if self.payload == 0x0111 {
                                evs.push(InputEvent::SlgKey(0x4D));
                            } else {
                                println!(
                                    "[slg-sandbox] cam-script m2key 仅支持 payload=0x0111（当前 0x{:04X}）→ 不注入 M 键；后续按默认局流程",
                                    self.payload
                                );
                            }
                        }
                        "m2gunfight" => {
                            // docs/234：真实移动子集 + WE200 普通机关炮实弹子集（仅 debug-tools / 仅 0x0111）。
                            // 与 m2approach 同样的 au 真值/真实骨架/枪口帧/motion/包围球初始化，但**无**
                            // 0x1002 特殊束/step_beam_unit/bridge：WE200 是唯一伤害来源，目标阵亡前真实
                            // 489E50 按 state2→0（回转）→1→2 多轮再攻。仍由既有自动 Confirm 启动任务。
                            if let Some(scene) = self.scene.as_mut() {
                                scene.debug_m2gunfight_setup();
                                scene.debug_m2approach_view();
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
                // 真实 0x1002 音效事件：tick 后立刻 drain 派发（默认 M1 局零事件 → 不碰音频）。
                self.drain_sfx_events();
                if want_mid {
                    self.shot_mid = true;
                    self.request_shot(renderer, format!("slg_{:04x}_03_mid.png", self.payload));
                }
                if want_verdict {
                    self.shot_verdict = true;
                    self.request_shot(renderer, format!("slg_{:04x}_04_verdict.png", self.payload));
                }
                // docs/219：`--cam-script m2watch` 的四个额外关键时刻（按真实 0x1002 状态 + battle_elapsed 触发）。
                // 放在既有截图请求之后：既有 5 张/其它脚本的时序不变；`pending_shot` 被占时入队等下一帧。
                if self.cam_script == "m2watch" {
                    let mut due: Vec<(M2WatchShot, f32, i64, bool)> = Vec::new();
                    if let Some(scene) = self.scene.as_ref() {
                        let elapsed = scene.battle_elapsed();
                        let ended = scene.last_code().is_some();
                        let combat = M2WatchCombat::from_scene(scene);
                        let (hp201, alive201) = scene
                            .units()
                            .iter()
                            .find(|u| u.mu_id == "MU201")
                            .map(|u| (u.hp, u.alive))
                            .unwrap_or((-1, false));
                        for shot in m2watch_due(&self.m2watch_done, elapsed, ended, combat) {
                            due.push((shot, elapsed, hp201, alive201));
                        }
                    }
                    for (shot, elapsed, hp201, alive201) in due {
                        self.m2watch_done[shot.index()] = true;
                        println!(
                            "[slg-sandbox] m2watch 时点 {}：battle_elapsed={elapsed:.3}s MU201 HP={hp201} alive={alive201}（入队）",
                            shot.suffix()
                        );
                        self.m2watch_queue.push_back(shot);
                    }
                    self.extra_pump(renderer);
                }
                // docs/222：`--cam-script m2battle` 的五个额外关键时刻（6 舰聚合的真实 0x1002 状态 +
                // battle_elapsed 下界）。同样放在既有截图请求之后：既有 5 张/其它脚本时序不变。
                if self.cam_script == "m2battle" {
                    let mut due: Vec<(M2BattleShot, f32, usize, usize)> = Vec::new();
                    if let Some(scene) = self.scene.as_ref() {
                        let elapsed = scene.battle_elapsed();
                        let ended = scene.last_code().is_some();
                        let combat = M2BattleCombat::from_scene(scene);
                        let (aw_alive, ef_alive) = scene.living();
                        for shot in m2battle_due(&self.m2battle_done, elapsed, ended, combat) {
                            due.push((shot, elapsed, aw_alive, ef_alive));
                        }
                    }
                    for (shot, elapsed, aw_alive, ef_alive) in due {
                        self.m2battle_done[shot.index()] = true;
                        println!(
                            "[slg-sandbox] m2battle 时点 {}：battle_elapsed={elapsed:.3}s AW存活={aw_alive} EF存活={ef_alive}（入队）",
                            shot.suffix()
                        );
                        self.m2battle_queue.push_back(shot);
                    }
                    self.extra_pump(renderer);
                }
                // docs/227：`--cam-script m2approach` 的八个额外关键时刻（真实任务状态/距离 + 0x1002
                // 事件触发；不是固定帧号）。同样放在既有截图请求之后：既有 5 张/其它脚本时序不变。
                if self.cam_script == "m2approach" {
                    let snap = self
                        .scene
                        .as_ref()
                        .and_then(|s| s.debug_m2approach_snapshot());
                    for shot in m2approach_due(&self.m2approach_done, snap.clone()) {
                        self.m2approach_done[shot.index()] = true;
                        if let Some(s) = snap.as_ref() {
                            println!(
                                "[slg-sandbox] m2approach 时点 {}：ticks={} state={} dist={:.1} s={:.2} P=({:.1},{:.1},{:.1}) elapsed={:.3}s bridge_fired={} beam_shots={} we200_fx(muzzle_spawns={},hit_spawns={},muzzle_active={},hit_active={},first_fire={:?},first_hit={:?})（入队）",
                                shot.suffix(),
                                s.frames,
                                s.task_state,
                                s.dist,
                                s.speed,
                                s.pos[0],
                                s.pos[1],
                                s.pos[2],
                                s.battle_elapsed,
                                s.bridge_fired,
                                s.beam_shots,
                                s.we200_fx_muzzle_spawns,
                                s.we200_fx_hit_spawns,
                                s.we200_fx_muzzle_active,
                                s.we200_fx_hit_active,
                                s.we200_fx_first_fire_frame,
                                s.we200_fx_first_hit_frame,
                            );
                        }
                        self.m2approach_queue.push_back(shot);
                    }
                    self.extra_pump(renderer);
                }
                // docs/234/235：`--cam-script m2gunfight` 的 15 张额外关键时刻（真实任务状态/回转计数/
                // WE200 FIRE/HIT/击毁事件驱动；击毁后 oe050A 爆炸按真实 kill age 分阶段；无 0x1002 bridge）。
                // 同样放在既有截图请求之后：既有 5 张时序不变。
                if self.cam_script == "m2gunfight" {
                    let snap = self
                        .scene
                        .as_ref()
                        .and_then(|s| s.debug_m2approach_snapshot());
                    for shot in m2gunfight_due(&self.m2gunfight_done, snap.clone()) {
                        self.m2gunfight_done[shot.index()] = true;
                        if let Some(s) = snap.as_ref() {
                            println!(
                                "[slg-sandbox] m2gunfight 时点 {}：ticks={} state={} dist={:.1} s={:.2} P=({:.1},{:.1},{:.1}) elapsed={:.3}s pass={} entries(state1={},state2={}) reengage(state2→0)={} theta={:.1}° HP={}/{} fuel={} we200(would_fire={},fired={},hits={},hp_dmg={},formula_dmg={},killed_by={:?}) bridge_fired={} bridge_calls={} beam_shots={} fx(muzzle_spawns={},hit_spawns={},muzzle_active={},hit_active={}) kill_fx(trigger_f={:?},age={:?},active={},died_age={:?})（入队）",
                                shot.suffix(),
                                s.frames,
                                s.task_state,
                                s.dist,
                                s.speed,
                                s.pos[0],
                                s.pos[1],
                                s.pos[2],
                                s.battle_elapsed,
                                s.reengage_count + 1,
                                s.state1_entries,
                                s.state2_entries,
                                s.reengage_count,
                                s.theta_deg,
                                s.target_hp,
                                s.target_max_hp,
                                s.owner_fuel,
                                s.we200_would_fire,
                                s.we200_shots_spawned,
                                s.we200_hits,
                                s.we200_total_damage,
                                s.we200_formula_damage_total,
                                s.we200_killed_by,
                                s.bridge_fired,
                                s.bridge_calls,
                                s.beam_shots,
                                s.we200_fx_muzzle_spawns,
                                s.we200_fx_hit_spawns,
                                s.we200_fx_muzzle_active,
                                s.we200_fx_hit_active,
                                s.we200_kill_fx_frame,
                                s.we200_kill_fx_age,
                                s.we200_kill_fx_active,
                                s.target_died_age,
                            );
                        }
                        self.m2gunfight_queue.push_back(shot);
                    }
                    self.extra_pump(renderer);
                }
                // docs/237：`--cam-script m2heavy` 的 13 张额外关键时刻（真实任务状态/回转计数/
                // WE202 LAUNCH/HIT/HP 降/最终击杀/oe050A 击毁爆炸；无 0x1002 bridge）。
                // 放在既有 5 张与 m2gunfight 块之后：旧路线时序/图一字不变。
                if self.cam_script == "m2heavy" || self.cam_script == "m2key" {
                    // docs/239：`m2key` 与 `m2heavy` 共用同一套 13 时点/队列/日志（入口不同）。
                    let snap = self
                        .scene
                        .as_ref()
                        .and_then(|s| s.debug_m2approach_snapshot());
                    for shot in m2heavy_due(&self.m2heavy_done, snap.clone()) {
                        self.m2heavy_done[shot.index()] = true;
                        if let Some(s) = snap.as_ref() {
                            println!(
                                "[slg-sandbox] m2heavy 时点 {}：ticks={} state={} dist={:.1} s={:.2} P=({:.1},{:.1},{:.1}) elapsed={:.3}s pass={} entries(state1={},state2={}) reengage(state2→0)={} theta={:.1}° HP={}/{} fuel={} we200(would_fire={},fired={},hits={},hp_dmg={},formula_dmg={}) we202(enabled={},candidates={},would_fire={},fired={},hits={},hp_dmg={},formula_dmg={},active={},cooldown={:.2}s,expiredMaxAge={},expiredTargetDead={}) killer={:?} kill_fx(trigger_f={:?},age={:?},active={},died_age={:?}) bridge_fired={} bridge_calls={} beam_shots={}（入队）",
                                shot.suffix(),
                                s.frames, s.task_state, s.dist, s.speed,
                                s.pos[0], s.pos[1], s.pos[2], s.battle_elapsed,
                                s.reengage_count + 1, s.state1_entries, s.state2_entries, s.reengage_count,
                                s.theta_deg, s.target_hp, s.target_max_hp, s.owner_fuel,
                                s.we200_would_fire, s.we200_shots_spawned, s.we200_hits, s.we200_total_damage, s.we200_formula_damage_total,
                                s.we202_enabled, s.we202_candidates, s.we202_would_fire, s.we202_shots_spawned,
                                s.we202_hits, s.we202_total_damage, s.we202_formula_damage_total, s.we202_active_shots, s.we202_cooldown,
                                s.we202_expired_max_age, s.we202_expired_target_dead,
                                s.we200_killed_by,
                                s.we200_kill_fx_frame, s.we200_kill_fx_age, s.we200_kill_fx_active, s.target_died_age,
                                s.bridge_fired, s.bridge_calls, s.beam_shots,
                            );
                        }
                        self.m2heavy_queue.push_back(shot);
                    }
                    self.extra_pump(renderer);
                }
                // docs/241：玩家真实战斗预览（`--slg-preview` / `m2key`）自然结束检测。MU201 被
                // 真实 WE200/WE202 击毁且击毁 oe050A 爆炸播完 3.0s → SlgScene `preview_finished=true`
                // 冻结结束帧（**不产生** last_code/outcome/finished）。打印诚实结果并拍结束帧；
                // auto!=none 的自动化 smoke 在结束帧渲染/截图后退出 0；auto=none 保持结束画面
                // 等玩家 Esc/关窗（或 Backspace 返回 M1 等待后再 Esc）。
                if self.is_preview_route() {
                    if let Some(scene) = self.scene.as_ref() {
                        if scene.preview_finished() {
                            if !self.preview_end_seen {
                                self.preview_end_seen = true;
                                self.preview_end_shot_pending = true;
                                let (hp201, alive201) =
                                    scene.unit("MU201").map_or((-1, false), |u| (u.hp, u.alive));
                                let (hp101, alive101) =
                                    scene.unit("MU101").map_or((-1, false), |u| (u.hp, u.alive));
                                let (hp103, alive103) =
                                    scene.unit("MU103").map_or((-1, false), |u| (u.hp, u.alive));
                                let (aw, ef) = scene.living();
                                // docs/245：结束文案/结论文按**真实结果**分叉（MU201 槽0 WE670 还击
                                // 可能先打掉 MU101；谁先死就写谁，不预设、不改判据）。
                                let mu101_killed =
                                    scene.preview_mu101_destroyed().unwrap_or(false);
                                let we670 = scene.preview_we670_hud();
                                let (w_fired, w_hits, w_last) = we670
                                    .map_or((0, 0, None), |t| (t.2, t.3, t.4));
                                if mu101_killed {
                                    println!(
                                        "[slg-preview] PREVIEW ENDED: MU101 destroyed hp={hp101} alive={alive101}（by MU201 槽0 WE670）| MU201 hp={hp201} alive={alive201} | MU103 hp={hp103} alive={alive103} | WE670 fired={w_fired} hits={w_hits} lastDmg={w_last:?} | last_code={:?} outcome=None finished={} | AW存活={aw} EF存活={ef} frame={} battle_elapsed={:.3}s",
                                        scene.last_code(),
                                        scene.is_finished(),
                                        scene.frame_count(),
                                        scene.battle_elapsed()
                                    );
                                    println!("[slg-preview] 真实战斗预览结束：MU101 被击毁（MU201 槽0 WE670 真实子集；不结算原版胜负）——outcome=None 属预期，不是失败");
                                } else {
                                    println!(
                                        "[slg-preview] PREVIEW ENDED: MU201 destroyed hp={hp201} alive={alive201} | MU101 hp={hp101} alive={alive101} | MU103 hp={hp103} alive={alive103} | WE670 fired={w_fired} hits={w_hits} | last_code={:?} outcome=None finished={} | AW存活={aw} EF存活={ef} frame={} battle_elapsed={:.3}s",
                                        scene.last_code(),
                                        scene.is_finished(),
                                        scene.frame_count(),
                                        scene.battle_elapsed()
                                    );
                                    println!("[slg-preview] 真实战斗预览结束：MU201 被击毁（WE200/WE202真实子集；不结算原版胜负）——outcome=None 属预期，不是失败");
                                }
                            }
                        }
                    }
                    if self.preview_end_shot_pending && self.pending_shot.is_none() {
                        self.preview_end_shot_pending = false;
                        self.preview_end_shot_requested = true;
                        self.request_shot(
                            renderer,
                            format!("slg_{:04x}_06_preview_finished.png", self.payload),
                        );
                    }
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
                // docs/241：自动化 smoke（auto!=none）在预览自然结束帧渲染/结束截图请求之后收尾；
                // `can_exit` 会等 `pending_shot` 被下一帧 flush 掉再真正关窗。auto=none 不自动退出。
                if self.is_preview_route()
                    && self.preview_end_seen
                    && self.auto != AutoInput::None
                    && self.preview_end_shot_requested
                {
                    self.phase = Phase::Done;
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
        // 收尾/退出：停掉并回收仍在播的命中音（通常 0.95s 短音早已自然结束；幂等）。
        if done_now {
            self.stop_sfx();
        }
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
        // docs/241：真实战斗预览路线（`--slg-preview` 与 `--cam-script m2key`，仅 0x0111）的独立
        // verdict：成功 = `preview_finished=true` 且**没有** M1 last_code/outcome/finished
        // （预览不结算原版胜负）。不看旧 `--expect`（旧 `expect gameover` 语义只属于旧调试路线）。
        if self.is_preview_route() {
            let Some(scene) = self.scene.as_ref() else {
                return Err("预览路线没有 SlgScene".to_owned());
            };
            if !scene.preview_finished() {
                return Err(format!(
                    "预览未自然结束（preview_finished=false frame={} phase={:?}）",
                    self.frame, self.phase
                ));
            }
            if scene.last_code().is_some() || self.outcome.is_some() || scene.is_finished() {
                return Err(format!(
                    "预览不应产生 M1 判定/outcome（last_code={:?} outcome={:?} finished={}）",
                    scene.last_code(),
                    self.outcome,
                    scene.is_finished()
                ));
            }
            return Ok(());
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

impl Drop for Sandbox {
    /// 兜底：沙箱在任意路径被丢弃（关窗 / 失败 / 测试）时，停掉并回收仍在播的命中音线程，
    /// 不留下 waveOut 句柄或悬挂线程。`SlgSfx::Drop` 自身也做同样的事（幂等）。
    fn drop(&mut self) {
        self.stop_sfx();
    }
}

fn sandbox_run(
    payload: u16,
    auto: AutoInput,
    expected: Expected,
    max_frames: u64,
    camera: &'static str,
    cam_script: &'static str,
    time_scale: u32,
    preview: bool,
) -> ExitCode {
    // docs/239：`preview=true` 仅由顶层 `--slg-preview`（run_preview）传入；`--debug slg` 恒 false。
    let kind = if preview { "预览启动（--slg-preview）" } else { "启动" };
    println!(
        "[slg-sandbox] {kind}：payload=0x{payload:04X} auto={} expect={} max_frames={max_frames} camera={camera} cam_script={cam_script} shots={}",
        auto_name(auto),
        expected.name(),
        crate::modes::shot_dir_from_env().map(|p| p.display().to_string()).unwrap_or_else(|| "(未设 GA_SHOT_DIR)".to_owned())
    );
    let shared: Rc<RefCell<Option<Sandbox>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let input_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);

    // 先把 `App` 建出来、拿句柄（回调闭包拿不到 `&mut App`）。
    //
    // docs/239：显式 `exit_on_escape(true)`（与 rt-gfx 默认一致）：真实窗口里按 Esc 走 Quit 并结束
    // 事件循环，**不会**把 `Cancel` 送给 `SlgScene::handle`（否则 awaiting_order 时 Esc 会「不下令开打」，
    // 预览里就变成 Esc 误开打）。`--debug slg --auto esc` 仍是沙箱直接注入 Cancel 的独立测试路径。
    let title = if preview {
        "GA - SLG 真实战斗预览（Enter/左键开始；Esc/关窗退出）"
    } else {
        "GA - SLG sandbox"
    };
    let app = App::new(title, (640, 480)).exit_on_escape(true);
    let exiter = app.exit_handle();

    let app = app.on_ready(Box::new(move |_renderer: &mut Renderer| {
        let mut sb = Sandbox::new(payload, auto, expected, max_frames, cam_script, time_scale);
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
                // docs/252（修正 docs/251 的时序 bug）：`--time-scale N` **不能**在这里设 —— 此刻
                // `real_judge` 还是 false（路线在 frame 3 才装载），`debug_set_time_scale` 会拒绝；
                // 真正生效点在 frame 3 装载 `m2realjudge`/`m2realjudgeloss` **之后**（见下）。
                // 1× （默认/所有旧路线）语义不变：仍是一帧一步。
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
    // 先停掉并回收仍在播的 SLG 命中音（仅真实 0x1002 切片会启动它），再取判定字段。
    let mut slot = shared.borrow_mut();
    if let Some(sb) = slot.as_mut() {
        sb.stop_sfx();
    }
    let Some(sb) = slot.as_ref() else {
        eprintln!("[slg-sandbox] FAIL: on_ready 未建立状态");
        return ExitCode::FAILURE;
    };
    // docs/227：`--cam-script m2approach` 的最终轨迹摘要（未启用该脚本时 None → 不打印）。
    if let Some(summary) = sb
        .scene
        .as_ref()
        .and_then(|s| s.debug_m2approach_summary())
    {
        println!("{summary}");
    }
    let verdict = sb.verdict();
    let outcome = sb.outcome;
    let frames = sb.frame;
    let shots = sb.shots_written;
    let phase = sb.phase;
    let failed = sb.failed.clone();
    let result_soa = sb.result_soa.clone();
    let preview_route = (cam_script == "m2key" || cam_script == "m2efduel") && payload == 0x0111;
    let preview_nat = preview_route && sb.scene.as_ref().is_some_and(|s| s.preview_finished());
    // docs/241：结束时再次读取单位状态（MU201 阵亡、MU103 仍存活、last_code/outcome 保持 None）。
    let preview_units = preview_route.then(|| {
        let s = sb.scene.as_ref().expect("preview route has scene");
        let u201 = s.unit("MU201").map_or((-1, false), |u| (u.hp, u.alive));
        let u101 = s.unit("MU101").map_or((-1, false), |u| (u.hp, u.alive));
        let u103 = s.unit("MU103").map_or((-1, false), |u| (u.hp, u.alive));
        // docs/245：谁被击毁 + WE670 真实统计（收尾打印用；不参与 PASS/FAIL 判据）。
        let mu101_killed = s.preview_mu101_destroyed().unwrap_or(false);
        let we670 = s
            .preview_we670_hud()
            .map_or((0, 0, None), |t| (t.2, t.3, t.4));
        (u201, u101, u103, s.last_code(), s.is_finished(), mu101_killed, we670)
    });
    drop(slot);
    if let Err(e) = run_result {
        eprintln!("[slg-sandbox] FAIL: 窗口循环失败：{e}");
        return ExitCode::FAILURE;
    }
    // docs/241：玩家真实战斗预览路线（`--slg-preview` / `m2key`，payload 0x0111）的结束判定。
    // 成功 = 无 failed 且（自然结束 preview_finished=true 且无 last_code/outcome/finished；或玩家
    // 中途 Esc/关窗/Backspace 返回 → outcome=None 的正常退出）。**不再**出现 `PASS outcome=
    // Some(GameOver)`；旧调试路线（m2heavy 等）继续走下面的 verdict/PASS/GameOver 语义。
    if preview_route {
        if let Some(msg) = &failed {
            println!("[slg-sandbox] FAIL: {msg}（frames={frames} shots={shots} phase={phase:?}）");
            return ExitCode::FAILURE;
        }
        if preview_nat {
            let (
                (hp201, alive201),
                (hp101, alive101),
                (hp103, alive103),
                last_code,
                finished,
                mu101_killed,
                (w_fired, w_hits, w_last),
            ) = preview_units.unwrap_or((
                (-1, false),
                (-1, false),
                (-1, false),
                None,
                false,
                false,
                (0, 0, None),
            ));
            // docs/245：按真实结果分叉（MU201 槽0 WE670 可能先打掉 MU101）。
            if mu101_killed {
                println!(
                    "[slg-preview] PREVIEW ENDED: MU101 destroyed hp={hp101} alive={alive101}（by MU201 槽0 WE670）| MU201 hp={hp201} alive={alive201} | MU103 hp={hp103} alive={alive103} | WE670 fired={w_fired} hits={w_hits} lastDmg={w_last:?} | last_code={last_code:?} outcome=None finished={finished} | frames={frames} shots={shots} → exit 0（真实子集预览：WE670 还击；不结算原版胜负、不写回剧情）"
                );
            } else {
                println!(
                    "[slg-preview] PREVIEW ENDED: MU201 destroyed hp={hp201} alive={alive201} | MU101 hp={hp101} alive={alive101} | MU103 hp={hp103} alive={alive103} | WE670 fired={w_fired} hits={w_hits} | last_code={last_code:?} outcome=None finished={finished} | frames={frames} shots={shots} → exit 0（真实子集预览：WE200+WE202；不结算原版胜负、不写回剧情）"
                );
            }
            return ExitCode::SUCCESS;
        }
        if outcome.is_none() {
            println!(
                "[slg-preview] 预览在自然结束前退出（Esc/关窗/Backspace 返回）：frames={frames} shots={shots} outcome=None → exit 0（未形成原版胜负）"
            );
            return ExitCode::SUCCESS;
        }
        println!(
            "[slg-sandbox] FAIL: 预览路线不应形成 M1 outcome={outcome:?}（frames={frames} shots={shots}）"
        );
        return ExitCode::FAILURE;
    }
    // docs/239（保留）：`--slg-preview` 的玩家正常退出路径（旧兼容；新逻辑已在上面 preview_route 处理）。
    if preview && outcome.is_none() && failed.is_none() {
        println!(
            "[slg-sandbox] 预览结束（玩家 Esc/关窗；未形成 outcome，属正常退出）：frames={frames} shots={shots}"
        );
        return ExitCode::SUCCESS;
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
    // docs/242 §6.1：`SfxTickPlan` / `plan_sfx_tick` 已搬到 `audio::slg_sfx`（与正常
    // AdvScene 的泵共用同一份实现）。本文件的断言内容一字未改，只补 import。
    use crate::audio::slg_sfx::{plan_sfx_tick, SfxTickPlan};
    use crate::modes::slg::SlgSfxEvent;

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
                time_scale,
            } => {
                assert_eq!(payload, 0x0111);
                assert_eq!(auto, "confirm");
                assert_eq!(expect, "advance");
                assert_eq!(max_frames, 60 * 60);
                assert_eq!(camera, "cam1");
                assert_eq!(cam_script, "none");
                assert_eq!(time_scale, 1, "默认 time-scale = 1（一帧一步，旧行为）");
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
                time_scale,
            } => {
                assert_eq!(payload, 0x0121);
                assert_eq!(auto, "click");
                assert_eq!(expect, "result");
                assert_eq!(max_frames, 123);
                assert_eq!(camera, "cam1");
                assert_eq!(cam_script, "none");
                assert_eq!(time_scale, 1);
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

    /// docs/219：`--cam-script m2watch` 被解析/运行入口接受（拒绝列表不受影响）。
    #[test]
    fn m2watch_cam_script_parses() {
        let args: Vec<String> = ["--cam-script", "m2watch"].iter().map(|s| s.to_string()).collect();
        match parse(&args).unwrap() {
            DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2watch"),
            other => panic!("unexpected {other:?}"),
        }
        let upper: Vec<String> = ["--cam-script", "M2Watch"].iter().map(|s| s.to_string()).collect();
        match parse(&upper).unwrap() {
            DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2watch"),
            other => panic!("unexpected {other:?}"),
        }
    }

    /// docs/219：四张额外截图的文件名后缀（既有 5 张命名不动）。
    #[test]
    fn m2watch_extra_shot_names() {
        assert_eq!(M2WatchShot::Launch.file(0x0111), "slg_0111_m2watch_01_launch.png");
        assert_eq!(M2WatchShot::Slot1Request.file(0x0111), "slg_0111_m2watch_02_slot1_request.png");
        assert_eq!(M2WatchShot::Slot0Hit.file(0x0111), "slg_0111_m2watch_03_slot0_hit.png");
        assert_eq!(M2WatchShot::Slot1Kill.file(0x0111), "slg_0111_m2watch_04_slot1_kill.png");
        for (i, s) in M2WatchShot::ALL.into_iter().enumerate() {
            assert_eq!(s.index(), i);
        }
        // 与既有 5 张的命名（slg_0111_01_waiting.png 等）不冲突。
        assert!(!M2WatchShot::Launch.file(0x0111).starts_with("slg_0111_01"));
    }

    /// docs/219：额外截图只在「真实 0x1002 事件已发生 + 战斗时间下界」到达时触发；
    /// 事件没发生不提前截；已判定（ended）时补发事件已发生但阈值未到的项；顺序固定。
    #[test]
    fn m2watch_due_requires_events_and_time_thresholds() {
        let done_none = [false; M2WatchShot::COUNT];
        let launch_only = M2WatchCombat {
            beam_shots: 1,
            ..Default::default()
        };
        // 还没开火：任何时间都不截。
        assert!(m2watch_due(&done_none, 10.0, false, None).is_empty());
        assert!(m2watch_due(&done_none, 10.0, false, Some(M2WatchCombat::default())).is_empty());
        // 01：开火后、0.02s 前不截；≥0.02s 才截。
        assert!(m2watch_due(&done_none, 0.01, false, Some(launch_only)).is_empty());
        assert_eq!(
            m2watch_due(&done_none, 0.02, false, Some(launch_only)),
            vec![M2WatchShot::Launch]
        );
        let mut done = [false; M2WatchShot::COUNT];
        done[M2WatchShot::Launch.index()] = true;
        assert!(m2watch_due(&done, 0.5, false, Some(launch_only)).is_empty());
        // 02：必须 window_closed && slot1_requested；1.02s 前不截。
        let closed = M2WatchCombat {
            beam_shots: 1,
            beam_window_closed: true,
            beam_slot1_requested: true,
            ..Default::default()
        };
        assert!(m2watch_due(&done, 1.01, false, Some(closed)).is_empty());
        assert_eq!(
            m2watch_due(&done, 1.02, false, Some(closed)),
            vec![M2WatchShot::Slot1Request]
        );
        let no_request = M2WatchCombat { beam_slot1_requested: false, ..closed };
        assert!(m2watch_due(&done, 2.0, false, Some(no_request)).is_empty());
        done[M2WatchShot::Slot1Request.index()] = true;
        // 03：必须 beam_hit_done；3.24s 前不截（命中后约 0.23s，真实表 A01 淡出中 + A04 满亮）。
        let hit0 = M2WatchCombat { beam_hit_done: true, ..closed };
        assert!(m2watch_due(&done, 3.23, false, Some(hit0)).is_empty());
        assert_eq!(m2watch_due(&done, 3.24, false, Some(hit0)), vec![M2WatchShot::Slot0Hit]);
        done[M2WatchShot::Slot0Hit.index()] = true;
        // 04：必须 beam_slot1_hit_done；docs/226 后移到 5.03s（kill age≈1.0s 多粒子团簇；旧 4.26s 不再截）。
        let hit1 = M2WatchCombat { beam_slot1_hit_done: true, ..hit0 };
        assert!(m2watch_due(&done, 4.25, false, Some(hit1)).is_empty());
        assert!(
            m2watch_due(&done, 4.26, false, Some(hit1)).is_empty(),
            "旧 4.26s（kill age≈0.24s，仅 2 粒子）不再触发 04"
        );
        assert!(m2watch_due(&done, M2_KILL_SHOT_AT - 0.01, false, Some(hit1)).is_empty());
        assert_eq!(
            m2watch_due(&done, M2_KILL_SHOT_AT, false, Some(hit1)),
            vec![M2WatchShot::Slot1Kill]
        );
        done[M2WatchShot::Slot1Kill.index()] = true;
        assert!(m2watch_due(&done, 99.0, false, Some(hit1)).is_empty(), "四项都截过后不再触发");
        // 全部未截但事件都发生 + 时间足够 → 按文件名顺序一次全出。
        assert_eq!(
            m2watch_due(&done_none, 99.0, false, Some(hit1)),
            M2WatchShot::ALL.to_vec()
        );
        // ended=false 时只看「事件已发生且时间阈值已到」的项：3.30s 时槽 1 尚未发生 → 不含 Slot1Kill。
        assert_eq!(
            m2watch_due(&done_none, 3.30, false, Some(hit0)),
            vec![M2WatchShot::Launch, M2WatchShot::Slot1Request, M2WatchShot::Slot0Hit]
        );
        // 已判定（battle_elapsed 停止增长）：事件已发生但阈值没到的项补发（ended=true → 不再看时间）。
        assert_eq!(
            m2watch_due(&done_none, 3.10, true, Some(hit1)),
            M2WatchShot::ALL.to_vec()
        );
        let mut done_until_launch = [false; M2WatchShot::COUNT];
        done_until_launch[0] = true;
        done_until_launch[1] = true;
        assert_eq!(
            m2watch_due(&done_until_launch, 0.5, true, Some(hit1.clone())),
            vec![M2WatchShot::Slot0Hit, M2WatchShot::Slot1Kill],
            "ended 时补发事件已发生的剩余项（顺序固定）"
        );
        // 没开火（beam_shots==0）时即便 ended 也不出 01。
        assert!(m2watch_due(&done_none, 0.5, true, Some(M2WatchCombat::default())).is_empty());
    }

    // ---- docs/222：`--cam-script m2battle`（多舰 0x1002 切片演示） ----

    /// m2battle 被 `parse()` 接受（小写/混合大小写），且不影响其它脚本/拒绝列表。
    #[test]
    fn m2battle_cam_script_parses() {
        for raw in ["m2battle", "M2Battle", "  M2BATTLE  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2battle"),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bad: Vec<String> = ["--cam-script", "m2battle2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("m2battle") && err.contains("m2battle2"), "错误文案应列 m2battle：{err}");
        // m2watch 仍是 m2watch（不被 m2battle 分支吞掉）。
        let args: Vec<String> = ["--cam-script", "m2watch"].iter().map(|s| s.to_string()).collect();
        match parse(&args).unwrap() {
            DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2watch"),
            other => panic!("unexpected {other:?}"),
        }
    }

    /// 5 张 m2battle 额外截图的文件名（既有 5 张与 m2watch 4 张命名不动、互不冲突）。
    #[test]
    fn m2battle_extra_shot_names() {
        assert_eq!(M2BattleShot::Launch.file(0x0111), "slg_0111_m2battle_01_launch.png");
        assert_eq!(M2BattleShot::Beams.file(0x0111), "slg_0111_m2battle_02_beams.png");
        assert_eq!(M2BattleShot::Slot0Hit.file(0x0111), "slg_0111_m2battle_03_slot0_hit.png");
        assert_eq!(M2BattleShot::Slot1Kill.file(0x0111), "slg_0111_m2battle_04_slot1_kill.png");
        assert_eq!(M2BattleShot::Aftermath.file(0x0111), "slg_0111_m2battle_05_aftermath.png");
        for (i, s) in M2BattleShot::ALL.into_iter().enumerate() {
            assert_eq!(s.index(), i);
        }
        let names: std::collections::BTreeSet<String> =
            M2BattleShot::ALL.iter().map(|s| s.file(0x0111)).collect();
        assert_eq!(names.len(), M2BattleShot::COUNT, "5 个文件名互不重复");
        assert!(!names.contains(&M2WatchShot::Launch.file(0x0111)));
        assert!(!M2BattleShot::Launch.file(0x0111).starts_with("slg_0111_01"));
        // 夹具常量：6 对且 12 个 MU 全不重复（各 AW 独立目标，无共享 target）。
        let mut ids: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        assert_eq!(M2BATTLE_PAIRS.len(), 6);
        for (aw, ef) in M2BATTLE_PAIRS.iter() {
            assert!(aw.starts_with("MU1"), "{aw}");
            assert!(ef.starts_with("MU2"), "{ef}");
            assert!(ids.insert(aw), "重复 AW {aw}");
            assert!(ids.insert(ef), "重复/共享单位 {ef}");
        }
        assert!(M2BATTLE_FINISH_AT > 4.26 && M2BATTLE_FINISH_AT < 6.0, "余波时点应在槽1命中后、且在 max-frames 650 内");
    }

    /// 触发条件：必须 6 舰状态事件全部到位 + 时间下界；少 1 艘不截；ended 时按顺序补发。
    #[test]
    fn m2battle_due_requires_all_six_events_and_time_thresholds() {
        let none = [false; M2BattleShot::COUNT];
        let partial = M2BattleCombat {
            launched: 5,
            ..Default::default()
        };
        assert!(m2battle_due(&none, 10.0, false, None).is_empty());
        assert!(m2battle_due(&none, 10.0, false, Some(M2BattleCombat::default())).is_empty());
        // 5/6 舰发射（少一艘）→ 不出 01；默认战斗时间下界 0.02s。
        assert!(m2battle_due(&none, 10.0, false, Some(partial)).is_empty());
        let launched = M2BattleCombat { launched: 6, ..Default::default() };
        assert!(m2battle_due(&none, 0.01, false, Some(launched)).is_empty());
        assert_eq!(m2battle_due(&none, 0.02, false, Some(launched)), vec![M2BattleShot::Launch]);
        let mut done = none;
        done[M2BattleShot::Launch.index()] = true;
        // 02：必须 6 舰槽 1 都已请求；2.45s 前不截。
        let req5 = M2BattleCombat { launched: 6, slot1_requested: 5, ..launched };
        assert!(m2battle_due(&done, 9.0, false, Some(req5)).is_empty(), "5/6 槽1请求不截");
        let req6 = M2BattleCombat { launched: 6, slot1_requested: 6, ..launched };
        assert!(m2battle_due(&done, 2.44, false, Some(req6)).is_empty());
        assert_eq!(m2battle_due(&done, 2.45, false, Some(req6)), vec![M2BattleShot::Beams]);
        done[M2BattleShot::Beams.index()] = true;
        // 03：必须 6 舰槽 0 全部命中；3.24s 前不截。
        let hit5 = M2BattleCombat { slot0_hit: 5, ..req6 };
        assert!(m2battle_due(&done, 9.0, false, Some(hit5)).is_empty());
        let hit6 = M2BattleCombat { slot0_hit: 6, ..req6 };
        assert!(m2battle_due(&done, 3.23, false, Some(hit6)).is_empty());
        assert_eq!(m2battle_due(&done, 3.24, false, Some(hit6)), vec![M2BattleShot::Slot0Hit]);
        done[M2BattleShot::Slot0Hit.index()] = true;
        // 04：必须 6 舰槽 1 全部命中/击毁；docs/226 后移到 5.03s（旧 4.26s 不再截）。
        let kill5 = M2BattleCombat { slot0_hit: 6, slot1_hit: 5, ..req6 };
        assert!(m2battle_due(&done, 9.0, false, Some(kill5)).is_empty());
        let kill6 = M2BattleCombat { slot1_hit: 6, ..kill5 };
        assert!(m2battle_due(&done, 4.25, false, Some(kill6)).is_empty());
        assert!(
            m2battle_due(&done, 4.26, false, Some(kill6)).is_empty(),
            "旧 4.26s 不再触发 04（多粒子团簇需 kill age≈1.0s）"
        );
        assert!(m2battle_due(&done, M2_KILL_SHOT_AT - 0.01, false, Some(kill6)).is_empty());
        assert_eq!(
            m2battle_due(&done, M2_KILL_SHOT_AT, false, Some(kill6)),
            vec![M2BattleShot::Slot1Kill]
        );
        assert!(
            M2_KILL_SHOT_AT < M2BATTLE_FINISH_AT,
            "04 截图门槛 5.03s 必须早于 05 余波/收尾夹具 5.15s（此时尚未判定/停发）"
        );
        done[M2BattleShot::Slot1Kill.index()] = true;
        // 05：余波要等战斗时钟到 M2BATTLE_FINISH_AT（5.15s）；之前不截。
        assert!(m2battle_due(&done, M2BATTLE_FINISH_AT - 0.01, false, Some(kill6)).is_empty());
        assert_eq!(
            m2battle_due(&done, M2BATTLE_FINISH_AT, false, Some(kill6)),
            vec![M2BattleShot::Aftermath]
        );
        done[M2BattleShot::Aftermath.index()] = true;
        assert!(m2battle_due(&done, 99.0, false, Some(kill6)).is_empty(), "5 项都截过后不再触发");
        // 全部未截 + 事件都发生 + 时间足够 → 按文件名顺序一次全出。
        assert_eq!(m2battle_due(&none, 99.0, false, Some(kill6)), M2BattleShot::ALL.to_vec());
        // ended=true（时间停止增长）：事件已发生的补发；只发生槽 0 的不含 04/05。
        assert_eq!(m2battle_due(&none, 3.0, true, Some(hit6)), vec![M2BattleShot::Launch, M2BattleShot::Beams, M2BattleShot::Slot0Hit]);
        assert_eq!(
            m2battle_due(&none, 0.5, true, Some(kill6)),
            M2BattleShot::ALL.to_vec(),
            "ended 时按顺序补发事件已发生的剩余项"
        );
        // 没开火时即便 ended 也不出任何图。
        assert!(m2battle_due(&none, 0.5, true, Some(M2BattleCombat::default())).is_empty());
    }

    /// 一帧 drain 到的事件 → 至多一次 `play_hit` / 一次 `play_start`（#1=1 同 id 单实例）。
    /// m2battle 六舰同帧命中/发射都只请求一次播放；空事件不触发任何播放。
    #[test]
    fn sfx_tick_plan_coalesces_same_frame_multi_ship_events() {
        assert_eq!(plan_sfx_tick(&[]), SfxTickPlan { hit: false, start: false, we200_fire: 0, we200_hit: 0, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() });
        let six_starts = vec![SlgSfxEvent::BeamStart; 6];
        assert_eq!(plan_sfx_tick(&six_starts), SfxTickPlan { hit: false, start: true, we200_fire: 0, we200_hit: 0, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() });
        let six_hits = vec![SlgSfxEvent::BeamHit; 6];
        assert_eq!(plan_sfx_tick(&six_hits), SfxTickPlan { hit: true, start: false, we200_fire: 0, we200_hit: 0, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() });
        let mut mixed = vec![SlgSfxEvent::BeamStart];
        mixed.extend(vec![SlgSfxEvent::BeamHit; 6]);
        assert_eq!(plan_sfx_tick(&mixed), SfxTickPlan { hit: true, start: true, we200_fire: 0, we200_hit: 0, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() });
        // docs/233：WE200 FIRE/HIT 各自计数（不并入 0x1002 的 start/hit；同 tick 2 发也照实记 2 个请求，
        // 由 SlgSfx 的 SE38/SE60 实例池再做 short dedupe / #1=2 上限）。
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::We200Fire]),
            SfxTickPlan { hit: false, start: false, we200_fire: 1, we200_hit: 0, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() }
        );
        assert_eq!(
            plan_sfx_tick(&[SlgSfxEvent::We200Hit]),
            SfxTickPlan { hit: false, start: false, we200_fire: 0, we200_hit: 1, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() }
        );
        let mixed_we200 = vec![
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::We200Fire,
            SlgSfxEvent::We200Fire,
            SlgSfxEvent::BeamHit,
            SlgSfxEvent::We200Hit,
            SlgSfxEvent::We200Hit,
            SlgSfxEvent::We200Hit,
        ];
        assert_eq!(
            plan_sfx_tick(&mixed_we200),
            SfxTickPlan { hit: true, start: true, we200_fire: 2, we200_hit: 3, we202_fire: 0, we202_hit: 0, we202_fly: 0 , ..SfxTickPlan::default() }
        );
        // 51 发完整序列（每 tick 1 FIRE，0.15s 间隔由规则层决定）：事件数守恒 → 51 次 play_we200_fire。
        let fifty_one: Vec<SfxTickPlan> = (0..51).map(|_| plan_sfx_tick(&[SlgSfxEvent::We200Fire])).collect();
        assert_eq!(fifty_one.iter().map(|p| p.we200_fire as u64).sum::<u64>(), 51);
        assert!(fifty_one.iter().all(|p| !p.hit && !p.start && p.we200_hit == 0), "不得冒充 0x1002 事件");
        // m2watch 真实一局的事件序列（逐 tick drain）：Start(槽0) → Start(槽1) → Hit(槽0) → Hit(槽1)。
        let seq = [
            vec![SlgSfxEvent::BeamStart],
            vec![SlgSfxEvent::BeamStart],
            vec![SlgSfxEvent::BeamHit],
            vec![SlgSfxEvent::BeamHit],
        ];
        let plans: Vec<SfxTickPlan> = seq.iter().map(|e| plan_sfx_tick(e)).collect();
        assert_eq!(plans.iter().filter(|p| p.hit).count(), 2, "槽 0/槽 1 命中各一次 play_hit");
        assert_eq!(plans.iter().filter(|p| p.start).count(), 2, "槽 0/槽 1 发射各一次 play_start");
    }

    // ---- docs/227：`--cam-script m2approach`（单舰无避碰真实移动子集） ----

    fn approach_snap() -> M2ApproachSnapshot {
        M2ApproachSnapshot {
            gunfight: false,
            real_judge: false,
            suppress_placeholder_damage: false,
            frames: 1,
            task_state: 0,
            task_done: false,
            dist: 19043.37,
            pos: [2800.0, 600.0, -6800.0],
            forward: [-0.069757, 0.0, -0.997564],
            speed: 0.0,
            accel: -200.0,
            theta_deg: 128.0,
            target_alive: true,
            target_pos: [-11300.0, 600.0, 6000.0],
            bridge_fired: false,
            bridge_calls: 0,
            bridge_fired_age: None,
            beam_shots: 0,
            target_died_age: None,
            battle_elapsed: 1.0 / 60.0,
            state1_entered_frame: None,
            state2_entered_frame: None,
            finish_done: false,
            state1_entries: 0,
            state2_entries: 0,
            reengage_count: 0,
            last_state1_entered_frame: None,
            last_state2_entered_frame: None,
            last_reengage_frame: None,
            owner_fuel: 10000,
            we200_enabled: false,
            we200_candidates: 0,
            we200_would_fire: 0,
            we200_barrel_fire: [0, 0],
            we200_rejected_range: 0,
            we200_rejected_angle: 0,
            we200_driven_ticks: 0,
            we200_reloads: 0,
            we200_shots_spawned: 0,
            we200_rejected_fuel: 0,
            we200_ammo_fuel: 0,
            we200_hits: 0,
            we200_hits_hp_applied: 0,
            we200_hits_gate_closed: 0,
            we200_total_damage: 0,
            we200_formula_damage_total: 0,
            we200_expired_range: 0,
            we200_expired_max_age: 0,
            we200_expired_target_dead: 0,
            we200_active_shots: 0,
            we200_target_center: [0.0; 3],
            we200_target_radius: 0.0,
            we200_target_vertices: 0,
            we200_killed_by: None,
            we200_fx_muzzle_spawns: 0,
            we200_fx_hit_spawns: 0,
            we200_fx_muzzle_active: 0,
            we200_fx_hit_active: 0,
            we200_fx_first_fire_frame: None,
            we200_fx_last_fire_frame: None,
            we200_fx_first_hit_frame: None,
            target_hp: 30000,
            target_max_hp: 30000,
            we200_kill_fx_frame: None,
            we200_kill_fx_age: None,
            we200_kill_fx_active: false,
            we200_kill_fx_world: None,
            heavy: false,
            we202_enabled: false,
            we202_candidates: 0,
            we202_would_fire: 0,
            we202_reloads: 0,
            we202_driven_ticks: 0,
            we202_shots_spawned: 0,
            we202_rejected_fuel: 0,
            we202_ammo_fuel: 0,
            we202_rejected_range: 0,
            we202_rejected_angle: 0,
            we202_rejected_outer: 0,
            we202_hits: 0,
            we202_hits_hp_applied: 0,
            we202_hits_gate_closed: 0,
            we202_total_damage: 0,
            we202_formula_damage_total: 0,
            we202_expired_max_age: 0,
            we202_expired_target_dead: 0,
            we202_active_shots: 0,
            we202_cooldown: 0.0,
            we202_preheat: 0.0,
            we202_fx_muzzle_spawns: 0,
            we202_fx_hit_spawns: 0,
            we202_fx_muzzle_active: 0,
            we202_fx_hit_active: 0,
            we202_fx_first_fire_frame: None,
            we202_fx_first_hit_frame: None,
            kill_fx_killer: None,
            // docs/245：旧 m2approach 路线不启用 WE670 还击。
            we670_enabled: false,
            we670_turret_yaw_deg: 0.0,
            we670_turret_pitch_deg: 0.0,
            we670_turret_turned: false,
            we670_candidates: 0,
            we670_would_fire: 0,
            we670_shots_spawned: 0,
            we670_hits: 0,
            we670_total_damage: 0,
            we670_formula_damage_total: 0,
            we670_rejected_range: 0,
            we670_rejected_angle: 0,
            we670_ammo_fuel: 0,
            mu101_hp: 5000,
            mu101_alive: true,
            mu101_killed_frame: None,
        }
    }

    #[test]
    fn m2approach_cam_script_parses_and_shot_names() {
        for raw in ["m2approach", "M2Approach", "  M2APPROACH  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2approach"),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bad: Vec<String> = ["--cam-script", "m2approach2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(
            err.contains("m2approach") && err.contains("m2approach2"),
            "错误文案应列 m2approach：{err}"
        );
        // 既有脚本不被吞。
        for (raw, want) in [("m2watch", "m2watch"), ("m2battle", "m2battle"), ("beamtest", "beamtest")] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, want),
                other => panic!("unexpected {other:?}"),
            }
        }
        // 10 张额外截图文件名（既有 5 张与 m2watch/m2battle 命名不动、互不冲突）。
        let want = [
            "slg_0111_m2approach_01_start.png",
            "slg_0111_m2approach_02_approach_mid.png",
            "slg_0111_m2approach_03_near_far.png",
            "slg_0111_m2approach_04_state1.png",
            "slg_0111_m2approach_05_mid_spare.png",
            "slg_0111_m2approach_06_state2.png",
            "slg_0111_m2approach_07_bridge_beam.png",
            "slg_0111_m2approach_08_target_killed.png",
            "slg_0111_m2approach_09_we200_fire.png",
            "slg_0111_m2approach_10_we200_hit.png",
        ];
        assert_eq!(M2ApproachShot::COUNT, 10);
        for (i, s) in M2ApproachShot::ALL.into_iter().enumerate() {
            assert_eq!(s.index(), i);
            assert_eq!(s.file(0x0111), want[i]);
        }
        let names: std::collections::BTreeSet<String> =
            M2ApproachShot::ALL.iter().map(|s| s.file(0x0111)).collect();
        assert_eq!(names.len(), M2ApproachShot::COUNT);
        for s in M2ApproachShot::ALL {
            assert!(!s.file(0x0111).starts_with("slg_0111_01"), "不与旧 5 张冲突");
            assert_ne!(s.file(0x0111), M2WatchShot::Launch.file(0x0111));
            assert_ne!(s.file(0x0111), M2BattleShot::Launch.file(0x0111));
        }
    }

    #[test]
    fn m2approach_due_follows_real_task_state_distance_and_events() {
        let none = [false; M2ApproachShot::COUNT];
        assert!(m2approach_due(&none, None).is_empty(), "未启用 m2approach → 不截");
        // 01 Start：任务至少跑过 1 tick（首 tick s_old=0 → 位置仍在初始 au 帧）。
        let mut s = approach_snap();
        s.frames = 0;
        assert!(m2approach_due(&none, Some(s.clone())).is_empty(), "frames=0 不截 Start");
        s.frames = 1;
        assert_eq!(m2approach_due(&none, Some(s.clone())), vec![M2ApproachShot::Start]);
        let mut done = none;
        done[M2ApproachShot::Start.index()] = true;
        // 02 ApproachMid：只在状态 0 且 dist≤12000 才截（19043→12000）。
        s.frames = 2;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "dist=19043 不截途中");
        s.dist = 12001.0;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty());
        s.dist = 12000.0;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::ApproachMid]);
        done[M2ApproachShot::ApproachMid.index()] = true;
        // 03 NearFar：只在状态 0 且 dist≤4300 才截。
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "dist=12000 不截 NearFar");
        s.dist = 4301.0;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty());
        s.dist = 4300.0;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::NearFar]);
        done[M2ApproachShot::NearFar.index()] = true;
        // 04 State1：必须 task_state==1 且进入后 ≥6 tick（0.1s 节拍后画面稳定）；dist 已 <4000。
        s.task_state = 1;
        s.dist = 3984.0;
        s.state1_entered_frame = Some(100);
        s.frames = 105;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "进入状态1仅 5 tick 不截");
        s.frames = 106;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::State1]);
        done[M2ApproachShot::State1.index()] = true;
        // 05 MidSpare：状态 1 且 dist≤2200。
        s.dist = 2201.0;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty());
        s.dist = 2200.0;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::MidSpare]);
        done[M2ApproachShot::MidSpare.index()] = true;
        // 06 State2：必须 task_state==2 且进入后 ≥2 tick（迁移当帧仍走状态1动作）。
        s.task_state = 2;
        s.state2_entered_frame = Some(200);
        s.frames = 201;
        s.dist = 782.0;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "状态2 迁移后第 1 tick 不截");
        s.frames = 202;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::State2]);
        done[M2ApproachShot::State2.index()] = true;
        // 07 BridgeBeam：必须真的从 debug bridge 发过 0x1002 束且飞行 age≥1.5s。
        s.bridge_fired_age = Some(1.4);
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "未 fired 不截");
        s.bridge_fired = true;
        s.bridge_fired_age = Some(1.49);
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "age<1.5 不截");
        s.bridge_fired_age = Some(1.5);
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::BridgeBeam]);
        done[M2ApproachShot::BridgeBeam.index()] = true;
        // 08 TargetKilled：必须目标真的阵亡且 age≥0.35s。
        s.target_alive = false;
        s.target_died_age = Some(0.34);
        assert!(m2approach_due(&done, Some(s.clone())).is_empty());
        s.target_died_age = Some(0.35);
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::TargetKilled]);
        done[M2ApproachShot::TargetKilled.index()] = true;
        // docs/233：09/10 只在**真实** WE200 FIRE/HIT 之后按 debug 延迟触发（不是帧号拍脑袋）：
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "未 FIRE/HIT → 不出 09/10");
        s.we200_fx_first_fire_frame = Some(1579);
        s.frames = 1579 + M2APPROACH_WE200_FIRE_SHOT_DELAY - 1;
        assert!(m2approach_due(&done, Some(s.clone())).is_empty(), "FIRE 后不足延迟不出 09");
        s.frames = 1579 + M2APPROACH_WE200_FIRE_SHOT_DELAY;
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::We200Fire]);
        s.frames = 1678 + M2APPROACH_WE200_HIT_SHOT_DELAY - 1;
        s.we200_fx_first_hit_frame = Some(1678);
        assert_eq!(m2approach_due(&done, Some(s.clone())), vec![M2ApproachShot::We200Fire], "HIT 后不足延迟不出 10");
        s.frames = 1678 + M2APPROACH_WE200_HIT_SHOT_DELAY;
        assert_eq!(
            m2approach_due(&done, Some(s.clone())),
            vec![M2ApproachShot::We200Fire, M2ApproachShot::We200Hit],
            "09/10 可同帧到期（此处模拟未及时截 09），按 ALL 顺序入队"
        );
        done[M2ApproachShot::We200Fire.index()] = true;
        done[M2ApproachShot::We200Hit.index()] = true;
        assert!(m2approach_due(&done, Some(s)).is_empty(), "10 项都截过后不再触发");
        // 快照只能处于一个状态：按真实推进依次检查各状态的入队顺序（同帧多个 due 时按 ALL 顺序）。
        s = approach_snap();
        s.frames = 400;
        s.dist = 4200.0; // 状态0 途中：Start/ApproachMid/NearFar
        assert_eq!(
            m2approach_due(&none, Some(s.clone())),
            vec![M2ApproachShot::Start, M2ApproachShot::ApproachMid, M2ApproachShot::NearFar]
        );
        s.task_state = 1; // 状态1：State1/MidSpare
        s.dist = 2100.0;
        s.state1_entered_frame = Some(100);
        s.frames = 400;
        let mut done_start = none;
        done_start[M2ApproachShot::Start.index()] = true;
        assert_eq!(
            m2approach_due(&done_start, Some(s.clone())),
            vec![M2ApproachShot::State1, M2ApproachShot::MidSpare]
        );
        s.task_state = 2; // 状态2 + bridge + 目标阵亡：State2/BridgeBeam/TargetKilled
        s.dist = 500.0;
        s.state2_entered_frame = Some(200);
        s.bridge_fired = true;
        s.bridge_fired_age = Some(2.0);
        s.target_died_age = Some(1.0);
        s.beam_shots = 1;
        assert_eq!(
            m2approach_due(&done_start, Some(s)),
            vec![M2ApproachShot::State2, M2ApproachShot::BridgeBeam, M2ApproachShot::TargetKilled]
        );
    }

    // ---- docs/234：`--cam-script m2gunfight`（真实移动子集 + WE200 实弹；无 0x1002 bridge） ----

    fn gunfight_snap() -> M2ApproachSnapshot {
        let mut s = approach_snap();
        s.gunfight = true;
        s.we200_enabled = true;
        s
    }

    #[test]
    fn m2gunfight_cam_script_parses_and_shot_names() {
        for raw in ["m2gunfight", "M2Gunfight", "  M2GUNFIGHT  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2gunfight"),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bad: Vec<String> = ["--cam-script", "m2gunfight2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("m2gunfight"), "错误文案应列 m2gunfight：{err}");
        // 旧脚本不被吞/不混用。
        for (raw, want) in [("m2approach", "m2approach"), ("m2watch", "m2watch"), ("m2battle", "m2battle")] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, want),
                other => panic!("unexpected {other:?}"),
            }
        }
        let want = [
            "slg_0111_m2gunfight_01_start.png",
            "slg_0111_m2gunfight_02_approach_mid.png",
            "slg_0111_m2gunfight_03_state1.png",
            "slg_0111_m2gunfight_04_state2.png",
            "slg_0111_m2gunfight_05_first_we200_fire.png",
            "slg_0111_m2gunfight_06_first_hit.png",
            "slg_0111_m2gunfight_07_turn_state0_reengage.png",
            "slg_0111_m2gunfight_08_reengage_state1.png",
            "slg_0111_m2gunfight_09_second_pass_state2.png",
            "slg_0111_m2gunfight_10_target_killed_by_we200.png",
            "slg_0111_m2gunfight_11_we200_kill_explosion_a01_a02.png",
            "slg_0111_m2gunfight_12_we200_kill_explosion_early.png",
            "slg_0111_m2gunfight_13_we200_kill_explosion_mid.png",
            "slg_0111_m2gunfight_14_we200_kill_explosion_late.png",
            "slg_0111_m2gunfight_15_finished.png",
        ];
        assert_eq!(M2GunfightShot::COUNT, 15);
        for (i, s) in M2GunfightShot::ALL.into_iter().enumerate() {
            assert_eq!(s.index(), i);
            assert_eq!(s.file(0x0111), want[i]);
            assert!(s.file(0x0111).contains("_m2gunfight_"));
            assert!(!s.file(0x0111).contains("_m2approach_"));
        }
        let names: Vec<String> = M2GunfightShot::ALL.iter().map(|s| s.file(0x0111)).collect();
        assert_eq!(names.len(), 15);
        assert!(names.iter().any(|n| n.contains("07_turn_state0_reengage")), "必须含回转截图");
        assert!(names.iter().any(|n| n.contains("10_target_killed_by_we200")), "必须含 WE200 击毁截图");
        for want_name in [
            "11_we200_kill_explosion_a01_a02",
            "12_we200_kill_explosion_early",
            "13_we200_kill_explosion_mid",
            "14_we200_kill_explosion_late",
            "15_finished",
        ] {
            assert!(
                names.iter().any(|n| n.contains(want_name)),
                "必须含 {want_name}：{names:?}"
            );
        }
    }

    #[test]
    fn m2gunfight_due_follows_real_state_reengage_and_we200_events() {
        let none = [false; M2GunfightShot::COUNT];
        // 非 m2gunfight（旧 m2approach）快照永不触发新路线截图（隔离旧路线）。
        let mut old = approach_snap();
        old.frames = 500;
        old.state1_entered_frame = Some(100);
        old.target_died_age = Some(2.0);
        old.finish_done = true;
        assert!(m2gunfight_due(&none, Some(old)).is_empty());
        assert!(m2gunfight_due(&none, None).is_empty());

        let mut done = none;
        let mut s = gunfight_snap(); // frames=1, state0, dist=19043.37, θ=128°, reengage=0
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::Start]);
        for x in &due {
            done[x.index()] = true;
        }
        // 第一轮接近中段（真实 dist ≤12000）。
        s.frames = 100;
        s.dist = 11000.0;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::ApproachMid]);
        for x in &due {
            done[x.index()] = true;
        }
        // 第一轮 state1：进入 +6 tick 才到时。
        s.task_state = 1;
        s.state1_entries = 1;
        s.state1_entered_frame = Some(200);
        s.last_state1_entered_frame = Some(200);
        s.frames = 205;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "state1 进入未满 +6 tick");
        s.frames = 206;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::State1]);
        for x in &due {
            done[x.index()] = true;
        }
        // 第一轮 state2：进入 +2 tick。
        s.task_state = 2;
        s.state2_entries = 1;
        s.state2_entered_frame = Some(300);
        s.last_state2_entered_frame = Some(300);
        s.frames = 301;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "state2 进入未满 +2 tick");
        s.frames = 302;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::State2]);
        for x in &due {
            done[x.index()] = true;
        }
        // 首次 WE200 FIRE / HIT（真实事件帧 + 固定 delay）。
        s.we200_fx_first_fire_frame = Some(320);
        s.frames = 320 + M2APPROACH_WE200_FIRE_SHOT_DELAY - 1;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "FIRE 近景时点未到");
        s.frames = 320 + M2APPROACH_WE200_FIRE_SHOT_DELAY;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::FirstWe200Fire]);
        for x in &due {
            done[x.index()] = true;
        }
        s.we200_fx_first_hit_frame = Some(340);
        s.frames = 340 + M2APPROACH_WE200_HIT_SHOT_DELAY - 1;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "HIT 近景时点未到");
        s.frames = 340 + M2APPROACH_WE200_HIT_SHOT_DELAY;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::FirstHit]);
        for x in &due {
            done[x.index()] = true;
        }
        // state2→0 回转：必须先有真实 reengage；θ 在 60..=150° 的转向中段才到时。
        s.reengage_count = 1;
        s.last_reengage_frame = Some(1000);
        s.task_state = 0;
        s.theta_deg = 175.0;
        s.frames = 1030;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "刚回转仍近乎背向 → 不截回转图");
        s.theta_deg = 170.0;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "θ>150° 未到回转中段");
        s.theta_deg = 120.0;
        s.frames = 1007;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "回转后 +8 tick 未到");
        s.frames = 1008;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::TurnState0Reengage]);
        for x in &due {
            done[x.index()] = true;
        }
        // 回转后再次 state1（第 2 轮）。
        s.task_state = 1;
        s.state1_entries = 2;
        s.last_state1_entered_frame = Some(1300);
        s.frames = 1306;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::ReengageState1]);
        for x in &due {
            done[x.index()] = true;
        }
        // 第二次进入 state2。
        s.task_state = 2;
        s.state2_entries = 2;
        s.last_state2_entered_frame = Some(1400);
        s.frames = 1401;
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "第二 pass state2 未到 +2");
        s.frames = 1402;
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::SecondPassState2]);
        for x in &due {
            done[x.index()] = true;
        }
        // WE200 击毁（docs/235）：10 在最后 HIT +2 tick（age≈0.033s）；0x1002 归因不触发任何击毁图。
        s.target_alive = false;
        s.target_hp = 0;
        s.we200_killed_by = Some("0x1002");
        s.target_died_age = Some(0.5);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "0x1002 归因不得触发 WE200 击毁图");
        s.we200_killed_by = Some("WE200");
        s.target_died_age = Some(0.0);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "击毁当 tick（age=0）不截 10");
        s.target_died_age = Some(1.0 / 60.0);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "最后 HIT 后 +1 tick 不截 10");
        s.target_died_age = Some(M2_GUNFIGHT_KILLED_SHOT_AGE);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::TargetKilledByWe200], "10 在最后 HIT 后 +2 tick（只有命中火球/目标消失）");
        for x in &due {
            done[x.index()] = true;
        }
        // 11：A01/A02 真实网格期（age≈0.10s，+6 tick；A01 真实寿命仅 0.133s）。
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_A01A02_AGE - 0.001);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "A01 峰值时点未到");
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_A01A02_AGE);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::KillExplosionA01A02]);
        for x in &due {
            done[x.index()] = true;
        }
        // 12：A02 + 第 1 个 A03 粒子（age≈0.20s，+12 tick）。
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_EARLY_AGE - 0.001);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "A02 早期时点未到");
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_EARLY_AGE);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::KillExplosionEarly]);
        for x in &due {
            done[x.index()] = true;
        }
        // 13：A03 稳态 8 粒子（age≈1.00s，+60 tick）。
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_MID_AGE - 0.001);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "A03 中段时点未到");
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_MID_AGE);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::KillExplosionMid]);
        for x in &due {
            done[x.index()] = true;
        }
        // 14：A03 外层淡出尾段（age≈1.85s，+111 tick；< 2.41s 总寿命）。
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_LATE_AGE - 0.001);
        assert!(m2gunfight_due(&done, Some(s.clone())).is_empty(), "A03 尾段时点未到");
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_LATE_AGE);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::KillExplosionLate]);
        for x in &due {
            done[x.index()] = true;
        }
        assert!(
            M2_GUNFIGHT_EXPLOSION_LATE_AGE < 2.41,
            "late 必须在真实总寿命 2.41s 内"
        );
        // 收尾夹具当 tick（目标阵亡 3.0s 后，> 2.41s）：finish_done → 15_finished 入队（与 04_verdict
        // 同 tick，由 pending 次序顺延一帧捕获）。
        s.finish_done = true;
        s.target_died_age = Some(3.0);
        let due = m2gunfight_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2GunfightShot::Finished]);
        for x in &due {
            done[x.index()] = true;
        }
        assert!(done.iter().all(|b| *b), "15 张全部到时：{done:?}");
        assert!(m2gunfight_due(&done, Some(s)).is_empty(), "全部截过后不再触发");
    }

    // ---- docs/237：`--cam-script m2heavy`（WE200+WE202；13 张新图） ----

    fn heavy_snap() -> M2ApproachSnapshot {
        let mut s = approach_snap();
        s.gunfight = true;
        s.heavy = true;
        s.we200_enabled = true;
        s.we202_enabled = true;
        s
    }

    #[test]
    fn m2heavy_cam_script_parses_and_shot_names() {
        for raw in ["m2heavy", "M2Heavy", "  M2HEAVY  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2heavy"),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bad: Vec<String> = ["--cam-script", "m2heavy2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("m2heavy") && err.contains("m2heavy2"), "{err}");
        // 旧脚本仍可解析（含 m2gunfight）。
        for (raw, want) in [("m2gunfight", "m2gunfight"), ("m2approach", "m2approach"), ("m2watch", "m2watch"), ("m2battle", "m2battle")] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, want),
                other => panic!("unexpected {other:?}"),
            }
        }
        let want = [
            "slg_0111_m2heavy_01_start.png",
            "slg_0111_m2heavy_02_approach_mid.png",
            "slg_0111_m2heavy_03_state1.png",
            "slg_0111_m2heavy_04_state2.png",
            "slg_0111_m2heavy_05_first_we202_launch_muzzle.png",
            "slg_0111_m2heavy_06_we202_missile_flight.png",
            "slg_0111_m2heavy_07_we202_hit_explosion.png",
            "slg_0111_m2heavy_08_turn_state0_reengage.png",
            "slg_0111_m2heavy_09_reengage_state1.png",
            "slg_0111_m2heavy_10_reengage_we200_fire.png",
            "slg_0111_m2heavy_11_target_killed.png",
            "slg_0111_m2heavy_12_kill_explosion_mid.png",
            "slg_0111_m2heavy_13_finished.png",
        ];
        assert_eq!(M2HeavyShot::COUNT, want.len());
        for (i, shot) in M2HeavyShot::ALL.into_iter().enumerate() {
            assert_eq!(shot.index(), i);
            assert_eq!(shot.file(0x0111), want[i]);
        }
        // 旧 gunfight 文件名不被 m2heavy 影响。
        assert_eq!(M2GunfightShot::FirstWe200Fire.file(0x0111), "slg_0111_m2gunfight_05_first_we200_fire.png");
    }

    #[test]
    fn m2heavy_due_events_drive_13_shots() {
        let none = [false; M2HeavyShot::COUNT];
        let old = approach_snap(); // heavy=false
        assert!(m2heavy_due(&none, Some(old)).is_empty(), "旧路线不得触发 m2heavy 图");
        assert!(m2heavy_due(&none, None).is_empty());
        let mut done = none;
        let mut s = heavy_snap();
        s.frames = 1;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::Start]);
        for x in &due { done[x.index()] = true; }
        s.frames = 10; s.task_state = 0; s.dist = 12000.0;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::ApproachMid]);
        for x in &due { done[x.index()] = true; }
        s.task_state = 1; s.state1_entered_frame = Some(100); s.frames = 105;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "state1 进入未满 +6");
        s.frames = 106;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::State1]);
        for x in &due { done[x.index()] = true; }
        s.task_state = 2; s.state2_entered_frame = Some(200); s.frames = 201;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "state2 进入未满 +2");
        s.frames = 202;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::State2]);
        for x in &due { done[x.index()] = true; }
        // WE202 LAUNCH：首次发帧后 DELAY tick；之前不触发。
        s.we202_fx_first_fire_frame = Some(1000);
        s.frames = 1000 + M2HEAVY_WE202_FIRE_SHOT_DELAY - 1;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "LAUNCH 近景时点未到");
        s.frames = 1000 + M2HEAVY_WE202_FIRE_SHOT_DELAY;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::FirstWe202Launch]);
        for x in &due { done[x.index()] = true; }
        // 飞行中（docs/238）：LAUNCH+FLIGHT_SHOT_DELAY(=48) 且 active>0、hits==0。
        s.we202_active_shots = 1; s.we202_hits = 0;
        s.frames = 1000 + M2HEAVY_WE202_FLIGHT_SHOT_DELAY - 1;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "飞行中跟拍时点未到（<+48）");
        s.frames = 1000 + M2HEAVY_WE202_FLIGHT_SHOT_DELAY;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::We202Flight]);
        for x in &due { done[x.index()] = true; }
        // 命中：首次 HIT 帧 + DELAY，且 hits≥1。
        s.we202_fx_first_hit_frame = Some(1300);
        s.we202_hits = 1; s.we202_active_shots = 0; s.we202_total_damage = 4200; s.we202_formula_damage_total = 4200;
        s.target_hp = 25800;
        s.frames = 1300 + M2HEAVY_WE202_HIT_SHOT_DELAY - 1;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "WE202 HIT 近景时点未到");
        s.frames = 1300 + M2HEAVY_WE202_HIT_SHOT_DELAY;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::We202Hit]);
        for x in &due { done[x.index()] = true; }
        // 回转：reengage>=1、state0、reengage 后 +8、theta 60..150。
        s.reengage_count = 1; s.task_state = 0; s.last_reengage_frame = Some(1400); s.theta_deg = 128.0; s.frames = 1407;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "回转后 +8 未到");
        s.frames = 1408;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::TurnState0Reengage]);
        for x in &due { done[x.index()] = true; }
        s.task_state = 1; s.last_state1_entered_frame = Some(1500); s.frames = 1505;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "reengage state1 +6 未到");
        s.frames = 1506;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::ReengageState1]);
        for x in &due { done[x.index()] = true; }
        // 再攻阶段 WE200 FIRE（真实再攻在状态1 即击杀，从未二次进入状态2 → 用再攻后的真实开火帧驱动）。
        s.frames = 1506; s.we200_fx_last_fire_frame = None;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "再攻尚未发弹（或无 last_fire_frame）不得截 10");
        s.we200_fx_last_fire_frame = Some(1600);
        s.frames = 1600 + M2APPROACH_WE200_FIRE_SHOT_DELAY - 1;
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "再攻 WE200 FIRE 后 +DELAY 未到");
        s.frames = 1600 + M2APPROACH_WE200_FIRE_SHOT_DELAY;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::ReengageWe200Fire]);
        for x in &due { done[x.index()] = true; }
        // 击杀：killed_by 任意普通武器（WE200 或 WE202），阵亡后 ≥0.033s；0x1002 归因不触发。
        s.we200_killed_by = Some("0x1002"); s.target_died_age = Some(0.5);
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "0x1002 归因不得触发 m2heavy 击杀图");
        s.we200_killed_by = Some("WE202"); s.target_died_age = Some(M2_GUNFIGHT_KILLED_SHOT_AGE - 0.001);
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "击毁当 tick age=0 不截");
        s.target_died_age = Some(M2_GUNFIGHT_KILLED_SHOT_AGE);
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::TargetKilled], "WE202 击杀同样触发（归因按实际）");
        for x in &due { done[x.index()] = true; }
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_MID_AGE - 0.001);
        assert!(m2heavy_due(&done, Some(s.clone())).is_empty(), "爆炸中段时点未到");
        s.target_died_age = Some(M2_GUNFIGHT_EXPLOSION_MID_AGE);
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::KillExplosionMid]);
        for x in &due { done[x.index()] = true; }
        s.finish_done = true;
        let due = m2heavy_due(&done, Some(s.clone()));
        assert_eq!(due, vec![M2HeavyShot::Finished]);
        for x in &due { done[x.index()] = true; }
        assert!(done.iter().all(|b| *b), "13 张全部到时：{done:?}");
        assert!(m2heavy_due(&done, Some(s)).is_empty(), "全部截过后不再触发");
    }

    // ---- docs/239：`--cam-script m2key`（frame 3 注入 M 键）与 `--slg-preview` 参数 ----

    /// `m2key` 被 parse()/run() 的 cam-script 列表接受（大小写/空白归一），错误文案列出 m2key；
    /// 旧脚本（含 m2heavy）仍解析为自身；不改变 `m2heavy` 的 13 张命名。
    #[test]
    fn m2key_cam_script_parses_and_keeps_old_scripts() {
        for raw in ["m2key", "M2Key", "  M2KEY  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, "m2key"),
                other => panic!("unexpected {other:?}"),
            }
        }
        let bad: Vec<String> = ["--cam-script", "m2key2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("m2key") && err.contains("m2key2"), "错误文案应列 m2key：{err}");
        // 旧脚本不被吞/不混用。
        for (raw, want) in [
            ("m2heavy", "m2heavy"),
            ("m2gunfight", "m2gunfight"),
            ("m2approach", "m2approach"),
            ("m2watch", "m2watch"),
            ("m2battle", "m2battle"),
            ("none", "none"),
        ] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, want),
                other => panic!("unexpected {other:?}"),
            }
        }
        // m2key 复用 m2heavy 的 13 张额外截图命名（既有 5 张 + 13 张 = 18 张不变）。
        assert_eq!(M2HeavyShot::COUNT, 13);
        assert_eq!(M2HeavyShot::Start.file(0x0111), "slg_0111_m2heavy_01_start.png");
        assert_eq!(M2HeavyShot::Finished.file(0x0111), "slg_0111_m2heavy_13_finished.png");
        assert!(!M2HeavyShot::Start.file(0x0111).contains("m2key"));
    }

    /// `--slg-preview` 的固定参数：payload=0x0111、cam_script=`m2key`、auto=none（不自动开打）、
    /// expect=any、max_frames=200000、camera=cam1；docs/241 起 smoke 开关也复用 auto=confirm +
    /// expect=any（预览不形成 outcome，自然结束由 preview_finished 判定，不再期待 GameOver）。
    #[test]
    fn preview_run_params_wait_for_real_player_and_use_m2key() {
        let (payload, auto, expected, max_frames, camera, cam_script) = preview_run_params(false);
        assert_eq!(payload, 0x0111);
        assert_eq!(auto, AutoInput::None, "预览默认 auto=none：不得自动 Confirm 开打");
        assert_eq!(expected, Expected::Any);
        assert_eq!(max_frames, 200_000);
        assert_eq!(camera, "cam1");
        assert_eq!(cam_script, "m2key", "预览复用 m2key（frame 3 注入 M 键走真实 handle）");
        // smoke 仅由 GA_PREVIEW_AUTO_CONFIRM=1 触发：复用既有 auto=confirm，但 expect 仍是 any
        // （预览不形成 M1 outcome；独立 verdict 看 preview_finished 且 last_code/outcome 为空）。
        let (p2, a2, e2, _, c2, s2) = preview_run_params(true);
        assert_eq!((p2, c2, s2), (0x0111, "cam1", "m2key"));
        assert_eq!(a2, AutoInput::Confirm);
        assert_eq!(e2, Expected::Any, "预览不形成 GameOver；expect 不得再是 gameover");
        // 默认参数确实不自动发事件（AutoInput::None → auto_input_event()==None）。
        assert!(
            auto_input_event(auto).is_none(),
            "auto=none 不得注入任何事件（预览不会自动开打）"
        );
        assert_eq!(auto_input_event(AutoInput::Confirm), Some(InputEvent::Confirm));
        assert_eq!(auto_name(auto), "none");
    }

}
    // ---- docs/251：`--cam-script m2realjudge` + `--time-scale N` ----

    /// `m2realjudge` 被解析接受（大小写/空白宽容），旧脚本一个都没被吞。
    #[test]
    fn m2realjudge_cam_script_parses_and_keeps_old_scripts() {
        for raw in ["m2realjudge", "M2RealJudge", "  M2REALJUDGE  "] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, time_scale, .. } => {
                    assert_eq!(cam_script, "m2realjudge");
                    assert_eq!(time_scale, 1, "默认 time-scale = 1");
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        // 旧脚本仍是自己（没被 m2realjudge 前缀/别名吞掉）。
        for (raw, want) in [
            ("m2key", "m2key"),
            ("m2heavy", "m2heavy"),
            ("m2gunfight", "m2gunfight"),
            ("m2approach", "m2approach"),
            ("m2efduel", "m2efduel"),
            ("none", "none"),
        ] {
            let args: Vec<String> = ["--cam-script", raw].iter().map(|s| s.to_string()).collect();
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { cam_script, .. } => assert_eq!(cam_script, want),
                other => panic!("unexpected {other:?}"),
            }
        }
        // 近似拼错必须报错，且错误文案里能看出正确名字。
        let bad: Vec<String> = ["--cam-script", "m2realjudge2"].iter().map(|s| s.to_string()).collect();
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("m2realjudge"), "错误文案应列 m2realjudge：{err}");
    }

    /// `--time-scale` 白名单：只接受 `m2realjudge` + 1..=64；其它组合解析期就拒绝（不许静默忽略）。
    #[test]
    fn time_scale_is_whitelisted_to_m2realjudge_only() {
        let mk = |extra: &[&str]| -> Vec<String> { extra.iter().map(|s| (*s).to_string()).collect() };
        // 1) m2realjudge 接受 1..=64。
        for n in ["1", "2", "8", "64"] {
            let args = mk(&["--cam-script", "m2realjudge", "--time-scale", n]);
            match parse(&args).unwrap() {
                DebugCmd::SlgSandbox { time_scale, .. } => {
                    assert_eq!(time_scale, n.parse::<u32>().unwrap())
                }
                other => panic!("unexpected {other:?}"),
            }
        }
        // 2) 越界/非数/0 拒绝。
        for n in ["0", "65", "x", "-1"] {
            let args = mk(&["--cam-script", "m2realjudge", "--time-scale", n]);
            assert!(parse(&args).is_err(), "--time-scale {n} 必须拒绝");
        }
        // 3) 其它 cam-script 配 N≠1 拒绝（保证旧路线逐帧回归）；N=1 允许（等价默认）。
        for script in ["none", "m2heavy", "m2key", "m2efduel", "m2approach", "m2gunfight", "toggle"] {
            let args = mk(&["--cam-script", script, "--time-scale", "2"]);
            let err = parse(&args).unwrap_err();
            assert!(
                err.contains("m2realjudge"),
                "{script} + --time-scale 2 的报错应点名 m2realjudge：{err}"
            );
            let ok = mk(&["--cam-script", script, "--time-scale", "1"]);
            match parse(&ok).unwrap() {
                DebugCmd::SlgSandbox { time_scale, .. } => assert_eq!(time_scale, 1),
                other => panic!("unexpected {other:?}"),
            }
        }
    }

    /// `m2realjudge` 与 `m2heavy`/`m2efduel` 等**互斥**：一次只能装一条 debug 路线
    /// （装载入口都是 `debug_m2approach_setup_impl`，第二次调用会覆盖；解析期不允许「同时」）。
    #[test]
    fn m2realjudge_is_mutually_exclusive_with_other_routes() {
        // cam-script 只能有一个值 → 同时给两个时，`scan` 不认识重复键/`value` 取第一个，
        // 无论如何都**只会**出现一条路线名（这里钉住"不会变成两条"这个结构事实）。
        let args: Vec<String> = ["--cam-script", "m2realjudge", "--cam-script", "m2heavy"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // 重复键在既有校验里是错误（scan 的未知/重复检查）；若被接受，至少不得产生两条路线。
        match parse(&args) {
            Err(_) => {}
            Ok(DebugCmd::SlgSandbox { cam_script, .. }) => {
                assert!(
                    cam_script == "m2realjudge" || cam_script == "m2heavy",
                    "只允许一条路线名，实际 {cam_script}"
                );
            }
            Ok(other) => panic!("unexpected {other:?}"),
        }
    }
