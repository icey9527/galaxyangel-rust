//! SLG M1 最小闭环状态机 —— **M1 开发占位，不是 1:1 实现**。
//!
//! 取证依据（docs/174、docs/175）：
//! - `ctx = slg + 0x50`；每帧 `sub_42E920(ctx, dt)` 先做 **16 帧滑动平均**（`v184 = Σring×0.0625`）
//!   再 `>= 0.16 → 0.16`，`ctx+64 -= v184`（`!ctx+8856` 时，夹 `[0, 5999]`），
//!   时间到 = `ctx+64 <= 0.0001f`（docs/174 §3.1/§3.3）。
//! - 初始指令 `#111` 字符串 → `待机/移动/攻击/必杀/护卫/补给/修理` = 1..7（本文件 [`order_code_from_text`]）。
//! - 七条胜负判定顺序 `6 → 7 → 1 → 2 → 3 → 4 → 5`（docs/174 §7.3）；`#222..#229` 保护名单的
//!   AND/ANY 公式照抄 §7.3 的 `v180[0..7]` 语义。
//! - 出结果后 `ctx+428 += v184`，`> 0.6f` 才把结果交出去（§7.5）；`#26=ON → type 3 (Result)`、
//!   `#26=OFF → type 1 (Advance)`，失败 → type 17 (GameOver)（§7.6）。
//!
//! # 真数据 vs 占位
//!
//! | 项 | 来源 | 级别 |
//! |---|---|---|
//! | 关卡表名/payload、6+13 / 9+12 个单位、MU/UN/PI/显示名、矩阵坐标、初始指令/目标 | `mp01_1_1.tbl` / `mp01_2_1.tbl` | **真** |
//! | 单位名/职业码/HP(#100,#107)/燃料(#102,#108)/SP(#109)/指令掩码(#120)/武器槽 WE### | `Unit_AW1.idx` / `Unit_EF1.idx` | **真** |
//! | 主武器 `#1/#2/#3/#7/#8/#9/#10..#23/#24` | `Wepon1.idx` | **真**（读入并显示） |
//! | 机师名 | `PA_0111.tbl` / `PE_0111.tbl`（等） | 真（仅显示，失败不致命） |
//! | 计时初值 `#20×60`、`#26` 路由、`#200/#201/#210/#211/#220/#221/#222..#229/#230` | STAGE | 真 |
//! | 命中率（100%）、开火间隔（0.5 s/发）、伤害（`ceil(max_hp / 击破发数)`）、击破发数（主武器 `#10`） | —— | **M1 占位** |
//! | 目标重选（目标死 → 最近存活敌人）、全军攻击命令、无移动/无 AI 评分 | —— | **M1 占位** |
//! | 结果行分组（`(UN 末 nibble) % 6`）、arrB=0、arrD=100×击坠、arrE=25×击坠、arrF=arrD+arrE、arrA=创建数、a_i/b_i/score_total/kill_total | —— | **M1 占位** |
//! | 2D 画面（640×480 深色底 + 文字 + HP 条） | `fmt-font` 系统黑体 + 自绘 | **M1 占位** |
//!
//! 原版伤害/命中/RNG/护盾公式**未找到**（docs/174 §5.2 末尾、§10 #1），移动/转向/索敌任务
//! 对象未读完（§10 #5）——以上占位是任务书明确允许的简化，不得当成 1:1。

use std::collections::{HashSet, VecDeque};
use std::fmt::Write as _;

use fmt_slg::{
    Faction, PilotTable, SpaParamTable, StageTable, UnitDef, UnitIndex, WeaponDef, WeaponTable,
};
use rt_gfx::input::InputEvent;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;

use super::{SlgOutcome, SlgResultSoa, SlgVictoryWrite};
use super::rules::{
    apply_beam_damage, beam_damage_raw, CombatStats, PilotCombat, SpaCombatParams,
};

/// 原版 `sub_459480` 构造 HUD 时对 `pgcbase` / `pgcbt01` 调 `SetEffect(1, 200ms)`（docs/185 §2.1）：
/// 控制台底图 + 底部细条从 α=0 淡入到基 α；`CGTexObj` 每 tick `elapsed += min(dt_ms,17)`。
pub(crate) const HUD_FADE_DURATION_MS: f32 = 200.0;

/// docs/204：`sub_45B290` 底部细条点击折叠/展开状态机常量。
/// - 展开→折叠：可见控制台项（pgcbase、pgcbt02..07、pgcpad0/1）SetEffect(2,200ms) 淡出；
///   底条 `pgcbt01` 保持；`+1228` 计时 0.25s（`1048576000`=0.25f）到期才 CloseGObj 并换成 `pgcbt00`。
/// - 折叠→展开：重开 `pgcbase` 等并 SetEffect(1,200ms) 淡入；底条换回 `pgcbt01`（L64148-64157，底条不淡入）。
pub(super) const HUD_COLLAPSE_FADE_MS: f32 = 200.0;
pub(super) const HUD_COLLAPSE_SWITCH_MS: f32 = 250.0;

/// docs/204：真实 HUD 控制台显隐阶段（对应 `this+1176` 展开/折叠位 + `this+1228` 计时）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum HudConsoleMode {
    /// 展开静息（开场 `pgcbase`/`pgcbt01` 200ms 淡入仍由 `hud_fade_elapsed_ms` 独立控制）。
    Open,
    /// 展开→折叠淡出中；`elapsed_ms` 0..250，底条仍显示 `pgcbt01`/`01f`，其它项按 1-elapsed/200 淡出。
    Collapsing { elapsed_ms: f32 },
    /// 折叠态：仅底条 `pgcbt00`/`pgcbt00f`（206×8@(217,472)）。
    Collapsed,
    /// 折叠→展开淡入中；`elapsed_ms` 0..200，底条 `pgcbt01` 立即全亮，其它项按 elapsed/200 淡入。
    Expanding { elapsed_ms: f32 },
}

/// 底条展开态 `pgcbt01/01f` 命中矩形：204×7 @(218,473)（`sub_45B290` 的 `this+952/956`）。
pub(super) fn hud_bar_expanded_at(x: f32, y: f32) -> bool {
    x >= 218.0 && x < 422.0 && y >= 473.0 && y < 480.0
}

/// 底条折叠态 `pgcbt00/00f` 命中矩形：206×8 @(217,472)。
pub(super) fn hud_bar_collapsed_at(x: f32, y: f32) -> bool {
    x >= 217.0 && x < 423.0 && y >= 472.0 && y < 480.0
}

/// docs/206：控制台相机切换按钮 `pgcbt02`（Console #7，20×20@(222,450) prio33024；
/// 悬停 `pgcbt02f` 22×22@(221,449) prio33026）。点击命中按常态 20×20 矩形。
pub(super) const HUD_CAM_BUTTON_RECT: (f32, f32, f32, f32) = (222.0, 450.0, 20.0, 20.0);

pub(super) fn hud_cam_button_at(x: f32, y: f32) -> bool {
    let (rx, ry, rw, rh) = HUD_CAM_BUTTON_RECT;
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// 鼠标在 HUD 手柄 `pgcpad1`（旋转）/`pgcpad0`（平移）上的拖动状态（docs/185 §4）。
#[derive(Clone, Copy, Debug)]
enum CamPadDrag {
    Rotate { last: [f32; 2] },
    Pan { last: [f32; 2] },
}

/// HUD 手柄命中测试（docs/185 §2.1）：`pgcpad1` 旋转（270,434 37×37）→ Some(true)；
/// `pgcpad0` 平移（333,434 37×37）→ Some(false)；其它 → None。
fn cam_pad_at(x: f32, y: f32) -> Option<bool> {
    let inside = |rx: f32, ry: f32| x >= rx && x < rx + 37.0 && y >= ry && y < ry + 37.0;
    if inside(270.0, 434.0) {
        Some(true)
    } else if inside(333.0, 434.0) {
        Some(false)
    } else {
        None
    }
}

/// 画面/日志/注释里统一使用的占位标签。
pub(crate) const SLG_M1_TAG: &str = "M1 开发占位";

/// 原版 dt 采样环长度（`ctx+2264` 的 16 个 float，docs/174 §3.1 第 1-2 步）。
pub(crate) const DT_RING_LEN: usize = 16;
/// 原版平滑后上限钳位（`if (v184 >= 0.16) v184 = 0.16`）。
pub(crate) const DT_CLAMP_SECONDS: f32 = 0.16;
/// 原版 `ctx+12688 = (v184 < 0.1)` 的阈值（M1 只保存标志，不使用）。
pub(crate) const DT_LOW_FLAG_THRESHOLD: f32 = 0.1;
/// 原版计时器上限钳位 `>5999 → 5999`。
pub(crate) const TIMER_MAX_SECONDS: f32 = 5999.0;
/// 原版收尾等待：`ctx+428 > 0.6f`（docs/174 §7.5）。
pub(crate) const FINISH_WAIT_SECONDS: f32 = 0.6;
/// 原版倍速常量（`slg+12780 / slg+12776`）：10× / 0.1×，在进 16 帧环**之前**乘。
/// **M1 不接这两个按键**（不发明按键），只在 [`SlgScene::speed_multiplier`] 保留算法位。
pub(crate) const SPEED_X10: f32 = 10.0;
pub(crate) const SPEED_X01: f32 = 0.1;

/// docs/251：`--time-scale N` 的上限（每个渲染帧最多跑 N 个 1/60 s 子步）。
///
/// 上限 64 的理由：子步是**独立的 M1 帧**（frame/dt 环/judge 各一次），N 太大会让单渲染帧的
/// 计算量失控（实时子集每步都要跑真实移动/弹簧/弹体/FX），而调试只需要“把 900 s 压缩一点”。
/// 默认 1（= 旧行为），**只有 `--cam-script m2realjudge` 允许设**。**时间加速属调试，非原版**。
pub(crate) const MAX_TIME_SCALE: u32 = 64;

/// **M1 占位**开火间隔：所有单位固定 0.5 s/发（原版武器 `#19` 秒等字段不用于间隔）。
pub(crate) const M1_FIRE_INTERVAL_SECONDS: f32 = 0.5;
/// **M1 占位**：主武器 `#10` 缺失时的「击破所需发数」回退。
pub(crate) const DEFAULT_SHOTS_TO_KILL: u32 = 8;
pub(crate) const MAX_SHOTS_TO_KILL: u32 = 99;
/// 结果块行数（docs/175 §4：`arrA[i]==0` 的行画「—」，M1 恒 7）。
pub(crate) const RESULT_ROWS: usize = 7;
/// 屏幕/日志保留的最近事件条数。
pub(crate) const LOG_MAX: usize = 7;

/// 指令码（任务书口径）：`待机=1 移动=2 攻击=3 必杀=4 护卫=5 补给=6 修理=7`。
pub(crate) const ORDER_IDLE: u8 = 1;
pub(crate) const ORDER_MOVE: u8 = 2;
pub(crate) const ORDER_ATTACK: u8 = 3;

/// M1 支持的 payload：`w004 & 0xFFFF` → nibble 拼表名（docs/171 §1.4/§2.3）。
/// - `0x0111`（w004=0273）→ `mp01_1_1.tbl`（`#26=OFF` → 胜后 `Advance`）
/// - `0x0121`（w004=0289）→ `mp01_2_1.tbl`（`#26=ON` → 胜后 `Result`）
pub(crate) const M1_SUPPORTED_PAYLOADS: [u16; 2] = [0x0111, 0x0121];

/// `payload → mp%1x%1x_%1x_%1x.tbl`（docs/171 §1.4：`w004=0273(0x111) → mp01_1_1.tbl`）。
pub(crate) fn table_name_for_payload(payload: u16) -> String {
    format!(
        "mp{:x}{:x}_{:x}_{:x}.tbl",
        (payload >> 12) & 0xF,
        (payload >> 8) & 0xF,
        (payload >> 4) & 0xF,
        payload & 0xF
    )
}

/// `#111` 指令文本 → M1 指令码（任务书口径 / docs/174 §4.1 反证）。
/// 返回 `None` 表示未知文本 → 调用方按「待机(1)」处理并记载原始文本。
pub(crate) fn order_code_from_text(text: &str) -> Option<u8> {
    match text.trim() {
        "待机" => Some(1),
        "移动" => Some(2),
        "攻击" => Some(3),
        "必杀" => Some(4),
        "护卫" => Some(5),
        "补给" => Some(6),
        "修理" => Some(7),
        _ => None,
    }
}

/// M2 第一版：是否为本轮已核实的 `UN1002`（类型码 0x1002，0x1002 类光束状态机见 docs/191）。
/// 其它低 nibble 相同的类型（如 UN1102 等）未经逐一核对，不纳入第一版。
pub(crate) fn is_beam_class_1002(un_type: &str) -> bool {
    let hex = un_type
        .trim()
        .strip_prefix("UN")
        .or_else(|| un_type.trim().strip_prefix("un"));
    match hex.and_then(|s| u32::from_str_radix(s, 16).ok()) {
        Some(code) => code == 0x1002,
        None => false,
    }
}

/// 真实 0x1002 光束路径产生的音效事件（**纯数据**；`SlgScene` 不依赖 audio）。
///
/// 只由 [`SlgScene::step_beam_unit`] 的真实 0x1002 切片产生（含 `debug-tools` 的
/// m2watch / m2battle 夹具）；M1 占位路径永不入队。正式构建（无 `debug-tools`）里
/// 队列本身不参与编译（见 [`SlgScene::drain_sfx_events`] 恒返回空）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlgSfxEvent {
    /// 发射：槽 0 开火（`sub_451E30`）或槽 1 请求/启动（`sub_4520C0` → `457890`），每个槽各一次。
    BeamStart,
    /// 命中结算（`sub_457CA0` 的槽 0 / 槽 1 分支，每次真实命中各一次，**包含击毁**）。
    BeamHit,
    /// docs/233：WE200 普通机关炮开火成功（`478A80` 发弹成功，每次 FIRE 一条）→ `SLGSE_fire04_`
    /// → SE38 → `seb_0504.wav`。**只**由 debug m2approach 的 WE200 FIRE 入队（不是 0x1002 SE20）。
    We200Fire,
    /// docs/233：WE200 命中 MU201（`4751E0` 命中分支，每次 HIT 一条，含扣血门关闭）→ `SLGSE_hit05_`
    /// → SE60 → `seb_0605.wav`。**只**由 WE200 HIT 入队（不是 0x1002 SE21）。
    We200Hit,
    /// docs/237：WE202 槽3 发射成功（`478A80` 发弹成功）→ `SLGSE_fire15_` → SE#49 → `seb_0515.wav`。
    We202Fire,
    /// docs/237：WE202 命中 MU201（4751E0 命中分支）→ `SLGSE_hit03_` → SE#58 → `seb_0603.wav`。
    We202Hit,
    /// docs/237：WE202 飞行 SE `SLGSE_flying07_` → SE#33 → `seb_0307.wav`。
    /// **近似触发点**：原版触发时机未闭合（docs/236 §7.2），只在发射成功时播一次。
    We202Fly,
    /// docs/245：MU201 槽0 **WE670** 开火成功（`478A80` 发弹成功，每次 FIRE 一条）→
    /// `SLGSE_fire02_` → SE#36 → `seb_0502.wav`。**只**由 preview 的 EF 还击 FIRE 入队
    /// （不是 0x1002 SE20、也不是 WE200 的 SE38 → 不同 wav/不同池）。
    We670Fire,
    /// docs/245：**WE670** 命中 MU101（`4751E0` 命中分支，每次 HIT 一条，含扣血门关闭）→
    /// `SLGSE_hit05_` → SE#60 → `seb_0605.wav`。与 WE200 命中**同一个真实 SE id/wav**，
    /// 但作为**独立事件类型**入队（便于日志/测试区分是谁打谁），播放侧共用 SE60 池。
    We670Hit,
}

/// docs/222（仅 debug-tools）：`--cam-script m2battle` 多舰 0x1002 切片演示的固定配对。
///
/// **这是 debug 演示夹具，不是原版多舰 AI/编制/目标分配**：6 艘 AW 里只有 MU101 是原版已核实的
/// `UN1002`；其余 5 艘（UN1001/UN1004/UN1530/UN1520×2）在演示里**临时**按 0x1002 的真实规则
/// （`step_beam_unit` 的同一套 SP/燃料/距离门/1.0s 持续窗口/3.0s 飞行门/两槽伤害公式/独立计时）
/// 代打一轮——不是原版这些舰种的真实行为。每个 AW 配一个独立 `UN2107`（30000 HP、独立
/// `CombatStats`、机师 PI2001/PI2003）目标；槽 0 / 槽 1 各自真实结算，击毁走既有分支。
#[cfg(feature = "debug-tools")]
pub(crate) const M2BATTLE_PAIRS: [(&str, &str); 6] = [
    ("MU100", "MU201"),
    ("MU101", "MU202"),
    ("MU102", "MU204"),
    ("MU103", "MU206"),
    ("MU104", "MU208"),
    ("MU105", "MU211"),
];
/// 演示配对的距离（0x1002 真实距离门 `(1000, 4000)` 内；沿用 m2watch 的 1500）。
#[cfg(feature = "debug-tools")]
pub(crate) const M2BATTLE_GAP: f32 = 1500.0;
/// 六舰两槽真实结算完毕后的收尾时点（`battle_elapsed` 秒）：晚于槽 1 命中 CEffect 的 1.0s
/// 寿命（4.02s + 1.0s）→ `05_aftermath` 余波图无残留特效。
#[cfg(feature = "debug-tools")]
pub(crate) const M2BATTLE_FINISH_AT: f32 = 5.15;
/// m2battle 演示用的 AW 占位防护 HP 增量（**仅 debug 夹具**：防 M1 占位 EF 在 3.0s 飞行命中前
/// 提前击毁射击手；只改 `hp` 不改 `max_hp`/光束伤害公式/目标 HP/SP/燃料）。
#[cfg(feature = "debug-tools")]
const M2BATTLE_GUARD_HP: i64 = 200_000;
/// 收尾用的 M1 占位 EF：原局初始待机且存活；演示结束后临时改令攻击受保护 MU103。
#[cfg(feature = "debug-tools")]
const M2BATTLE_FINISH_EF: &str = "MU203";

// ---------------------------------------------------------------------------
// docs/227（仅 debug-tools）：`--cam-script m2approach` 单舰无避碰真实移动子集
// ---------------------------------------------------------------------------

/// 演示执行者：AW 槽第一个 MU101（UN1002）。
#[cfg(feature = "debug-tools")]
const M2APPROACH_OWNER: &str = "MU101";
/// 演示目标：EF 最近目标 MU201（UN2107，静止）。
#[cfg(feature = "debug-tools")]
const M2APPROACH_TARGET: &str = "MU201";
/// docs/232：MU201 的真实模型资产名（mp01_1_1 `UN2107 #20`；只用于包围球来源日志）。
#[cfg(feature = "debug-tools")]
const M2APPROACH_TARGET_MOX: &str = "ou36A.mox";
/// debug 取景：两舰直线距离 > 此值时追踪 MU101 近景；≤ 此值后每帧过肩双舰取景（相机在 MU101 后上方
/// 沿 MU101→MU201 方向看；仅显示，不是原版规则）。真实首轮：并集 AABB 反算的最小距离在 4000 距离
/// 把两舰缩成 ~5px 小点 → 改用过肩机位。
#[cfg(feature = "debug-tools")]
const M2APPROACH_WIDE_FROM: f32 = 4500.0;
/// 轨迹摘要日志间隔（tick 数；60fps → 每 0.5s 一行 `[SLG-MOVE]`）。
#[cfg(feature = "slg-real")]
const M2APPROACH_TRACE_EVERY: u64 = 30;
/// 目标阵亡后等击毁爆炸演完再执行收尾夹具（秒；仅 debug 时点）。
#[cfg(feature = "debug-tools")]
const M2APPROACH_FINISH_DELAY: f32 = 1.6;
/// docs/235：m2gunfight 的收尾夹具延迟（秒；仅 debug 时点，旧路线仍用 1.6）。真实 `oe050A.tbl`
/// 总寿命 2.41s（A03 外层淡出到 2.41s），3.0s 让它在 GameOver 之前**自然播满**并在 Finish 前
/// 拍到 late 尾段；只延后 debug 夹具，不改任何规则/伤害/HP/燃料/帧率。
#[cfg(feature = "debug-tools")]
const M2GUNFIGHT_FINISH_DELAY: f32 = 3.0;
/// 安全上限：到点仍未触发收尾夹具也强制收尾（秒；防卡死）。
#[cfg(feature = "debug-tools")]
const M2APPROACH_SAFETY_FINISH: f32 = 80.0;
/// docs/233（仅 debug）：新截图 `09_we200_fire` 的时点 —— 首次 WE200 FIRE 后第几个 m2approach tick。
/// FIRE 当 tick 的枪口 CEffect age=0（motion scale 0）；+4 tick（≈0.0667s）时真实 motion scale≈0.3
/// 峰值、表 alpha≈1.0（fade_in 0.066 刚结束进 hold 0.001），是 0.100s 寿命内最亮最大的一帧。
/// **只影响新图，不改旧 8 图时点/规则时序**。
#[cfg(feature = "debug-tools")]
pub(crate) const M2APPROACH_WE200_FIRE_SHOT_DELAY: u64 = 4;
/// docs/233（仅 debug）：新截图 `10_we200_hit` 的时点 —— 首次 WE200 HIT 后第几个 m2approach tick。
/// +2 tick（≈0.033s）时真实 `oe080A01` motion scale≈0.33、表 alpha=1（fade_in=0），在 1.110s 寿命内。
#[cfg(feature = "debug-tools")]
pub(crate) const M2APPROACH_WE200_HIT_SHOT_DELAY: u64 = 2;
/// docs/233（仅 debug 新图 09/10 的近景机位，`(back, side, lift)` 相对效果点、沿 dir/right/up）：
/// 枪口：从炮口侧下方拉远到 ~124 看火焰（真实尺度峰值 ±13.5；贴舰 47 时被舰体底部挡住 → 拉远对暗空可见）；
/// 命中：离命中点 ~90 看真实火球/火花（峰值 8/16）。
/// 只在首次 FIRE/HIT 后 `DELAY..DELAY+2` 三个 tick 覆盖过肩机位；下一 tick 恢复标准取景。
#[cfg(feature = "debug-tools")]
const WE200_MUZZLE_CLOSEUP: (f32, f32, f32) = (25.0, 120.0, -12.0);
#[cfg(feature = "debug-tools")]
const WE200_HIT_CLOSEUP: (f32, f32, f32) = (40.0, 70.0, 40.0);
/// docs/237（仅 debug 新路线 m2heavy 的 WE202 事件近景；旧路线永不进入）：
/// 首次 WE202 LAUNCH 后第几 tick 拍枪口 `oe103A01`（真实表 0.133s：motion 已起、alpha 仍亮）；
/// 首次 WE202 HIT 后第几 tick 拍 `oe050A` 命中爆炸（0.033s ≈ A01/A02 已启动）。窗口各保持 10 tick
/// 以吸收 pending 截图顺延一帧；只影响新路线新图相机，不改规则/时序/伤害。
#[cfg(feature = "debug-tools")]
pub(crate) const M2HEAVY_WE202_FIRE_SHOT_DELAY: u64 = 2;
#[cfg(feature = "debug-tools")]
pub(crate) const M2HEAVY_WE202_HIT_SHOT_DELAY: u64 = 8;
/// docs/238（仅 debug m2heavy）：06 `06_we202_missile_flight` 的新时点 = 首次 WE202 LAUNCH 后
/// 第 48 个 m2approach tick（≈0.80s、age≈0.80s；真实飞行期 f≈1580，命中在 f=1858 之前很久）。
/// 这时导弹已离舰 ~300 世界单位（初速 250 加速到 ~450），真实尺度弹体不再贴着 MU101 舰体，
/// 侧后跟拍可清楚看到完整弹身（真实 LOD0 30.87×6 单位，FOV 30° 下 ~245px 长）。
pub(crate) const M2HEAVY_WE202_FLIGHT_SHOT_DELAY: u64 = 48;
/// 06 跟拍机位（display-only；相对真实弹体 AABB 中点、沿真实 dir/right/up）：
/// `back=40`（略靠后）、`side=95`（侧方）、`lift=22`（上方）→ 眼距 ≈106 世界单位，视角与弹轴
/// 夹角 ≈69°（弹身投影 ≈ 真实长度的 93%）；`look_shift_per_depth=0.0558` 把弹体放到画面中心
/// 下方 ≈50px（y≈290，HUD 顶栏 58..174 与底栏 425..480 之间）。不改资产尺度/弹体位置/朝向。
#[cfg(feature = "debug-tools")]
const WE202_MISSILE_CLOSEUP_BACK: f32 = 40.0;
#[cfg(feature = "debug-tools")]
const WE202_MISSILE_CLOSEUP_SIDE: f32 = 95.0;
#[cfg(feature = "debug-tools")]
const WE202_MISSILE_CLOSEUP_LIFT: f32 = 22.0;
#[cfg(feature = "debug-tools")]
const WE202_MISSILE_CLOSEUP_LOOK_SHIFT_PER_DEPTH: f32 = 0.0558;
/// 06 跟拍机位窗口宽度（tick）：floor=48，保证 pending 截图顺延 1..4 帧仍在跟随同一真实弹体；
/// 窗口内每 tick 都由该 tick 的真实 `We202Missile.pos/dir` 重算 → 真正跟拍，不是静态机位。
#[cfg(feature = "debug-tools")]
pub(crate) const M2HEAVY_WE202_FLIGHT_SHOT_WINDOW: u64 = 4;
/// WE202 枪口近景机位 `(back, side, lift)`：oe103A01 真实尺度未知 → 与 WE200 同型从侧下方拉远到 ~124；
/// 若资产实际峰值过大/过小只调此取景参数（不改资产尺度/不归一）。
#[cfg(feature = "debug-tools")]
const WE202_MUZZLE_CLOSEUP: (f32, f32, f32) = (60.0, 150.0, -25.0);
/// WE202 命中 oe050A 近景：A01/A02 峰值半尺寸 200/230 世界单位 → 与击毁爆炸近景同型 back≈1500。
#[cfg(feature = "debug-tools")]
const WE202_HIT_CLOSEUP_BACK: f32 = 900.0;

// ---------------------------------------------------------------------------
// docs/254 + docs/257（`slg-real`）：默认可玩流程里的真实对（per-payload 表）
//
// 这是 docs/253 §4 路线 A′ 的落地：真实 0x1002 光束切片（`step_beam_unit`）本来就不在
// 任何 cfg 门里、发布构建里每 tick 都在跑，只因默认局真实对初始距离超过射程门
// `Q+316 < d < Q+312` = (1000, 4000)）而**全程零输出**。这里只做三件事：
//   1. 把 owner/target 的 `M1Unit.pos/matrix` 一次性同步到 au 帧出生真值（两套坐标的桥，
//      docs/253 §3-2：不同步 → 距离门永远拿 #105 兜底坐标和 au 坐标相加，永远为假）；
//   2. 用 `move.rs` 的**真实** `489E50`/`47DBB0`/`47EAA0` 子集驱动 owner 飞向 target，
//      并把结果写回规则层 + 3D 实例（`debug_set_unit_world`）；
//   3. 进入真实距离门（与 `step_beam_unit` 同一个谓词 `CombatStats::in_beam_range`）
//      后**停止推进**并冻结位姿，让未门控的真实光束自己开火。
// **不是**原版完整 AI/避碰/路径规划；**不碰**相机；**没有**逐帧日志（只有 setup/停进的
// 事件级三行）。其余单位仍是 M1 占位（本关真实对见 [`M1_REAL_PAIRS`]）。
// ---------------------------------------------------------------------------

/// docs/257：默认可玩流程真实对的 **per-payload 表**（唯一真源）。
///
/// `payload → (owner_mu, target_mu)`：
/// * `0x0111` → `("MU101", "MU201")`：MU101=UN1002「功夫战机」，MU201=UN2107「巴莫尔级巡洋舰」HP30000；
/// * `0x0121` → `("MU102", "MU209")`：MU102=UN1002「功夫战机」，MU209=UN2110「斯帕德级驱逐舰」HP10000。
///
/// 同一个 `MU101` 槽位在两关装的舰种不同（0111=UN1002，0121=UN1001「幸运星」），
/// 所以 owner/target **不能**写成全局常量；0121 上真正能走 0x1002 的是 MU102。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_PAIRS: &[(u16, &str, &str)] = &[
    (0x0111, "MU101", "MU201"),
    (0x0121, "MU102", "MU209"),
];

/// docs/257：按 payload 查 [`M1_REAL_PAIRS`]；不在表内 → `None`（该关没有真实对）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_ids_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/258：默认可玩流程接近步的 **standoff**（停在多远处开打）。
///
/// docs/254 原本用「进真实的 0x1002 距离门 `(1000, 4000)` 就停」，实测停在 **3993.0** ——
/// 那是射程门的**边缘**（路线 A′ 为了让 0x1002 能开火选的最远可行点），**不是原版交战距离**。
/// 取 **2500**（∈ WE200 `300..3500` ∩ WE670 `1000..4000` ∩ 0x1002 `(1000, 4000)`）：
/// 距 0x1002 上限还有 1500、距 WE670 上限还有约 1600 的弹道余量；**不改任何原版数值**，
/// 只改我们自己这条接近步的停止点。
///
/// **只影响默认局的 `m1_real_approach_step`**；preview 路线（`--cam-script m2approach` 等）
/// 的 4000→800 两段行为一个字都不改（docs/227/245 已验）。
#[cfg(feature = "slg-real")]
const M1_REAL_STANDOFF: f32 = 2500.0;

/// docs/258：默认局 standoff **按 payload** 生效（只有 `0x0111` 用 2500；`0x0121` 保持
/// docs/257 的「进 (1000,4000) 距离门即停 @3991.3」逐字节不变 —— 0121 的 MU209 在 MU102
/// 到达 3991.3 后 3.0s 就被槽 0 一发击毁，不能因为 0111 的停点而改变 0121 的任何日志/帧号）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_standoff_for_payload(payload: u16) -> Option<f32> {
    match payload {
        0x0111 => Some(M1_REAL_STANDOFF),
        _ => None,
    }
}

/// docs/258：默认可玩流程里带 **MU201 槽0 WE670 还击** 的 payload（per-payload 门，唯一真源）。
///
/// 只有 `0x0111`（MU201=UN2107 巴莫尔级巡洋舰，槽0 真 WE670）有还击；
/// `0x0121` 的真实对是 MU102→MU209，**不给 0121 开 WE670**（docs/257 行为逐字节不变）。
/// 表项 `(payload, shooter_mu, mover_mu)`：shooter 是静止开火方，mover 是真实接近方（被还击）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_WE670_PAIRS: &[(u16, &str, &str)] =
    &[(0x0111, "MU201", "MU101")];

/// docs/258：按 payload 查 [`M1_REAL_WE670_PAIRS`]；表外 → `None`（该关不开 WE670 还击）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we670_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_WE670_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, shooter, mover)| (*shooter, *mover))
}

/// docs/265：默认可玩流程里带 **MU101 槽0 WE200（机关炮）／槽3 WE202（中型导弹）** 的 payload
/// （per-payload 门，唯一真源）。只有 `0x0111`（MU101=UN1002 功夫战机）有这两门普通武器；
/// `0x0121` 的真实对是 MU102→MU209，**不给 0121 开 WE200/WE202**（docs/257 行为逐字节不变）。
/// 表项 `(payload, owner_mu, target_mu)`：owner 是 UN1002 开火方（移动+接近），target 是静止目标。
/// 与 [`M1_REAL_PAIRS`] 的 `(owner, target)` 同向（由单测钉住）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_AW_WEAPONS: &[(u16, &str, &str)] = &[(0x0111, "MU101", "MU201")];

/// docs/265：按 payload 查 [`M1_REAL_AW_WEAPONS`]；表外 → `None`（该关不开 WE200/WE202）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_aw_weapons_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_AW_WEAPONS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/279（Round125）：**MU100 / WE100 第二实例的总开关**。默认 **false**。
///
/// 关闭时（默认）：不读 `GA001` 的 au 帧（`files_read` 不变）、不建 MU100 任务/`aw_state`、
/// 不同步 MU100 的规则层坐标、不建 WE100 运行态、不把 MU100 放进占位让位集合 →
/// 0111 / 0121 的默认局逐字节不变。
/// 打开时（仅测试夹具 / 后续经 lead 批准的产品开关）：MU100 作为**第二实例**与 MU101 并存：
/// `MoveSpec::un1001()`（真表）+ 自己的停点 1800 + `ProfileFireControl(WE100_SLOT, WE100)` +
/// `WeaponShots` + 目标真实包围球/系数 + `DamageGate`；`owner_type=0x1001`、
/// `special_weapon64=false`、`owner_rng_threshold_sum` 取 `CombatStats`（零成长 PI1001=1.50）。
pub(crate) const M1_ENABLE_MU100_WE100: bool = false;

/// docs/279：MU100→MU201（WE100）的 per-payload 表（唯一真源；只有 `0x0111`）。
/// 与 `M1_REAL_AW_WEAPONS` 分开：旧表/旧单实例路径一字不改，新表只服务第二实例。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_WE100_PAIRS: &[(u16, &str, &str)] = &[(0x0111, "MU100", "MU201")];

/// docs/279：按 payload 查 [`M1_REAL_WE100_PAIRS`]；表外 → `None`。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we100_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_WE100_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/279：MU100 的停点 —— **我方这条接近步的设计值，不是原版数值**。
/// WE100 射程 `[500, 2000]`：1800 离 max 留 200 给炮塔/枪口偏移（真实帧局部 ±8.7），
/// 离 min 留 1300；`1800 < far=4000` 且 `> near=500` → 能停在 state1 并由 state1 交接武器。
/// MU100 的停进判据是 `dist <= 本值`，**不调用** `m1_real_beam_gate`（0x1002 专属）/
/// `step_beam_unit`（MU100 是 UN1001，不是 0x1002 类）。
#[cfg(feature = "slg-real")]
const M1_REAL_MU100_STANDOFF: f32 = 1800.0;

/// docs/280（Round126）：**MU102 / WE400 第三实例的总开关**。默认 **false**。
///
/// 与 [`M1_ENABLE_MU100_WE100`] 分开：Round125 的「开关开 + 默认规则 → code7 @f=253」单测
/// 钉的是**只**多出 MU100 这一个真实实例时的后果；若把 MU102 也挂到同一开关上，那条
/// 既有断言的帧数会被第三个实例改变（占位少一个攻击者）。所以第三实例单开一个默认关开关，
/// 默认关时 0111/0121 与 Round125 的开关开单测都逐位不变。
/// 打开时：MU102 作为第三实例与 MU101（+ MU100，若其自身开关也开）并存：`MoveSpec::un1004()`
/// （真表）+ 自己的停点 3800 + `ProfileFireControl(WE400_SLOT, WE400)` + `WeaponShots` +
/// 目标真实包围球/系数 + `DamageGate`；`owner_type=0x1004`、`special_weapon64=false`、
/// `owner_rng_threshold_sum` 取 `CombatStats`（零成长 PI1004=1.10）。
pub(crate) const M1_ENABLE_MU102_WE400: bool = false;

/// docs/280：MU102→MU201（WE400）的 per-payload 表（唯一真源；只有 `0x0111`）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_WE400_PAIRS: &[(u16, &str, &str)] = &[(0x0111, "MU102", "MU201")];

/// docs/280：按 payload 查 [`M1_REAL_WE400_PAIRS`]；表外 → `None`。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we400_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_WE400_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/280：MU102 的停点 —— **我方这条接近步的设计值，不是原版数值**。
/// WE400 射程 `[3500, 5000]`：3800 离 min 留 300，离 max 留 1200（目标真实包围球半径
/// 166.476，炮塔帧局部偏移 ±26）；`3800 < far=5000` 且 `> near=1000` → 能停在 state1
/// （Spare）并由 state1 交接武器。MU102 的停进判据是 `dist <= 本值`，**不调用**
/// `m1_real_beam_gate`（0x1002 专属）/`step_beam_unit`。
#[cfg(feature = "slg-real")]
const M1_REAL_MU102_STANDOFF: f32 = 3800.0;

/// docs/281（Round127）：**MU103 / WE810 第四实例的总开关**。默认 **false**。
///
/// 与 [`M1_ENABLE_MU100_WE100`] / [`M1_ENABLE_MU102_WE400`] 分开（同 Round126 的理由：
/// 前两条开关各自的「开关开 + 默认规则」单测钉的是只多出那一个真实实例时的后果；
/// 且 MU103 是 protected 旗舰，退出占位攻击者会直接改 0111 的全局平衡）。默认关时
/// 0111/0121 与 Round125/Round126 的既有单测逐位不变。
/// 打开时：MU103 作为第四实例与 MU101（+ MU100/MU102 若各自开关也开）并存：
/// `MoveSpec::un1530()`（真表）+ 自己的停点 3800 + `ProfileFireControl(WE810_SLOT, WE810)` +
/// `WeaponShots` + 目标真实包围球/系数 + `DamageGate`；`owner_type=0x1000`（PI1000）、
/// `special_weapon64=false`、`owner_rng_threshold_sum` 取 `CombatStats`（零成长 PI1000=0.20
/// → 非确定 → 只走既有 1/1 确定性替代分支，`rng_substituted=true`）。
pub(crate) const M1_ENABLE_MU103_WE810: bool = false;

/// docs/281：MU103→MU201（WE810）的 per-payload 表（唯一真源；只有 `0x0111`）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_WE810_PAIRS: &[(u16, &str, &str)] = &[(0x0111, "MU103", "MU201")];

/// docs/281：按 payload 查 [`M1_REAL_WE810_PAIRS`]；表外 → `None`。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we810_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_WE810_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/281：MU103 的停点 —— **我方这条接近步的设计值，不是原版数值**。
/// WE810 射程 `[1000, 4000]`：3800 离 max 留 200（炮塔/枪口局部偏移及真实模型包围球半径
/// 166.476 之内），离 min 留 2800；`3800 < far=5000` 且 `> near=1000` → 能停在 state1
/// （Spare）并由 state1 交接武器。MU103 的停进判据是 `dist <= 本值`，**不调用**
/// `m1_real_beam_gate`（0x1002 专属）/`step_beam_unit`。
#[cfg(feature = "slg-real")]
const M1_REAL_MU103_STANDOFF: f32 = 3800.0;

/// docs/282（Round128）+ docs/283（Round129）：**MU104 / MU105 → WE821 家族（第五 + 第六实例）的总开关**。默认 **false**。
///
/// 与 [`M1_ENABLE_MU100_WE100`] / [`M1_ENABLE_MU102_WE400`] / [`M1_ENABLE_MU103_WE810`] 分开。
/// 打开时：表 [`M1_REAL_WE821_PAIRS`] 里的每个 owner（`0x0111` 下是 MU104 第五实例 + MU105 第六实例）
/// 各自独立建态（per-owner `Vec<M1RealWe821Owner>`），与 MU101（+ 其余实例若各自开关也开）并存：
/// `MoveSpec::un1520()`（真表）+ 自己的停点 3800 + `ProfileFireControl(WE821_SLOT, WE821)` +
/// **`We821Missiles`（制导弹体，不是 `WeaponShots` 普通弹体）** + 目标真实包围球/系数 +
/// `DamageGate`；`owner_type=0x1500`（PI1500）、`special_weapon64=false`、
/// `owner_rng_threshold_sum` 取 `CombatStats`（零成长 PI1500=0.10 → 非确定 → 只走既有
/// 1/1 确定性替代分支，`rng_substituted=true`；每发 raw=3150 只是该分支标称值）。
/// 默认关 → 两个 owner 都不建态、不读 au、不驱动、不让位。
pub(crate) const M1_ENABLE_MU104_WE821: bool = false;

/// docs/285（Round131）+ docs/287（Round133）：**EF 侧真实机动实例族的总开关**。默认 **false**。
///
/// 只做**移动**（不含开火）：表 [`M1_REAL_EF_ATTACKERS`] 里每个 owner 用同一份 UN2107 真表
/// `MoveSpec::un2107()` + `un2107_from_world_rows`（各自 au 出生帧 → 各自目标的 au 帧）跑
/// `tick_489e50` 三状态机 + `advance_motion_47eaa0` 位移；**不建**武器/火控/弹体，**不**调用
/// `step_beam_unit`，**不**做任何伤害。原版 EF 攻击任务经 `4825E0` case 2 → `489DB0` → `489E50`
/// 的证据见 docs/285 §B。默认关 → 不读 au、不建态、不驱动、不让位；0111/0121 逐字节不变。
///
/// docs/287：名字保留（既有夹具/回归引用它），语义 = **EF 攻击者（MU202 + MU206）共享的 MOVE 开关**。
pub(crate) const M1_ENABLE_MU202_MOVE: bool = false;

/// docs/286（Round132）+ docs/287（Round133）：**EF 攻击者族的 WE670 槽0 火控开关**。默认 **false**。
///
/// 只在 [`M1_ENABLE_MU202_MOVE`] 也打开（机动实例建态）时生效：`489E50` 的 `TaskStep.handoff`
/// （state1 TRANSITION / state2 ATTACK-RUN 的动作帧为 true）被消费 → 每帧驱动该 owner 自己的
/// `EfReturnFire`（真实 `ou36A_frame.x` 骨架：`ou36_Turret_01` + `muzzle01_1..3`；WE670 真值；
/// `owner_type=0x2001`（PI2001）；目标 = 该 owner 的初始目标，不是 MU101）。
/// 目标系数取 `units[target].combat` 的 `CombatStats` 真值：
/// * MU202→MU100：T+564=1.0、T+948=100、T+980=0.20、T+952=0.70 → 315/发；
/// * MU206→MU102：T+564=1.0、T+948=200、T+980=0.25、T+952=1.00 → 225/发（v53 恒 1.0）。
/// 默认关 → 不建火控、不读 `ou36A_frame.x`（仅 EF 火控路径）、不产生任何 WE670 事件/伤害；
/// Round131 的「只移动」实例与 MU201 的现有还击（→MU101，345/发）逐字节不变。
///
/// docs/287：名字保留（既有夹具/回归引用它），语义 = **EF 攻击者（MU202 + MU206）共享的 FIRE 开关**。
pub(crate) const M1_ENABLE_MU202_FIRE: bool = false;

/// docs/285：MU202 的 EF 机动对（docs/287 起是 [`M1_REAL_EF_ATTACKERS`] 的第一行；保留原文导出）。
/// 目标 MU100 静止于 au 帧 `GA001`（**子集口径**：本实例不驱动目标的机动）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_MU202_PAIR: (u16, &str, &str) = (0x0111, "MU202", "MU100");

/// docs/287（Round133）：**EF 侧 0x0111 的攻击者表（唯一真源）** —— `(payload, owner, target)`。
///
/// 两行都是 UN2107（同一 `MoveSpec::un2107` / 同一 `ou36A_frame.x` 槽0 WE670 / 同一 PI2001 →
/// `owner_type=0x2001`），共享默认关开关 [`M1_ENABLE_MU202_MOVE`] / [`M1_ENABLE_MU202_FIRE`]，
/// per-owner Vec 各自建态。目标都是 AW、静止于各自 au 出生帧（子集口径）：
/// * MU202（au ENEMY02）→ MU100（au GA001，UN1001/PI1001）；
/// * MU206（au ENEMY06）→ MU102（au GA004，UN1004/PI1004）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_EF_ATTACKERS: &[(u16, &str, &str)] =
    &[(0x0111, "MU202", "MU100"), (0x0111, "MU206", "MU102")];

/// docs/285：按 payload 查 [`M1_REAL_MU202_PAIR`]（Round131 接口保持）；表外 → `None`。
/// 要多 owner 用 [`m1_real_ef_attackers_for_payload`]。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_mu202_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    if M1_REAL_MU202_PAIR.0 == payload {
        Some((M1_REAL_MU202_PAIR.1, M1_REAL_MU202_PAIR.2))
    } else {
        None
    }
}

/// docs/287：按 payload 取 [`M1_REAL_EF_ATTACKERS`] 的**全部**行（表顺序：MU202 → MU206）；
/// 表外 → 空表。共享开关下每个 owner 各自一个实例（per-owner Vec）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_ef_attackers_for_payload(payload: u16) -> Vec<(&'static str, &'static str)> {
    M1_REAL_EF_ATTACKERS
        .iter()
        .filter(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
        .collect()
}

/// docs/282/283：`payload → (owner, target)` 的 WE821 per-owner 表（唯一真源；只有 `0x0111`）。
/// 同一 payload 可有多行（MU104 第五实例 + MU105 第六实例，共享同一个开关、同一套 WE821 数值/profile）。
#[cfg(feature = "slg-real")]
pub(crate) const M1_REAL_WE821_PAIRS: &[(u16, &str, &str)] =
    &[(0x0111, "MU104", "MU201"), (0x0111, "MU105", "MU201")];

/// docs/282：按 payload 查 [`M1_REAL_WE821_PAIRS`] 的**第一行**（MU104；Round128 接口保持）；
/// 表外 → `None`。要多 owner 时用 [`m1_real_we821_pairs_for_payload`]。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we821_for_payload(payload: u16) -> Option<(&'static str, &'static str)> {
    M1_REAL_WE821_PAIRS
        .iter()
        .find(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
}

/// docs/283：按 payload 取 [`M1_REAL_WE821_PAIRS`] 的**全部**行（表顺序：MU104 → MU105）；
/// 表外 → 空表。共享开关下每个 owner 各自一个实例（per-owner Vec）。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_we821_pairs_for_payload(payload: u16) -> Vec<(&'static str, &'static str)> {
    M1_REAL_WE821_PAIRS
        .iter()
        .filter(|(p, _, _)| *p == payload)
        .map(|(_, owner, target)| (*owner, *target))
        .collect()
}

/// docs/282：MU104 的停点 —— **我方这条接近步的设计值，不是原版数值**。
/// WE821 射程 `[2000, 4000]`：3800 离 max 留 200（炮塔/枪口局部偏移及真实模型包围球半径
/// 166.476 之内），离 min 留 1800；`3800 < far=4000` 且 `> near=500` → 能停在 state1
/// （Spare）并由 state1 交接武器。MU104 的停进判据是 `dist <= 本值`，**不调用**
/// `m1_real_beam_gate`（0x1002 专属）/`step_beam_unit`。
#[cfg(feature = "slg-real")]
const M1_REAL_MU104_STANDOFF: f32 = 3800.0;

/// docs/283：MU105 的停点 —— 与 MU104 同型同武器（UN1520 槽0 WE821，射程 `[2000, 4000]`），
/// 同样取 **我方接近步设计值 3800.0**（不是原版数值；`3800 < far=4000` 且 `> near=500` →
/// 能停在 state1（Spare）并由 state1 交接 WE821 火控）。
#[cfg(feature = "slg-real")]
const M1_REAL_MU105_STANDOFF: f32 = 3800.0;

/// docs/279：**per-unit 停点**（owner_mu → 停进距离）。MU101 保持 2500；MU100 → 1800；
/// MU102 → 3800；MU103 → 3800；MU104 → 3800；MU105 → 3800（docs/283）；其它 owner → `None`。
/// 旧 `m1_real_standoff_for_payload`（MU101 路径用）逐字不变。
#[cfg(feature = "slg-real")]
pub(crate) fn m1_real_standoff_for_owner(owner_mu: &str) -> Option<f32> {
    match owner_mu {
        "MU101" => Some(M1_REAL_STANDOFF),
        "MU100" => Some(M1_REAL_MU100_STANDOFF),
        "MU102" => Some(M1_REAL_MU102_STANDOFF),
        "MU103" => Some(M1_REAL_MU103_STANDOFF),
        "MU104" => Some(M1_REAL_MU104_STANDOFF),
        "MU105" => Some(M1_REAL_MU105_STANDOFF),
        _ => None,
    }
}

/// docs/283：WE821 家族日志里的实例标签（MU104 = 第五实例原文保持；MU105 = 第六实例）。
#[cfg(feature = "slg-real")]
fn m1_real_we821_label(owner_id: &str) -> &'static str {
    match owner_id {
        "MU104" => "MU104 第五实例",
        "MU105" => "MU105 第六实例",
        _ => "WE821 实例",
    }
}

/// docs/283：WE821 家族实例序号（Round128 的 MU104 日志 `setup（默认可玩流程第五实例` 原文保持）。
#[cfg(feature = "slg-real")]
fn m1_real_we821_ordinal(owner_id: &str) -> &'static str {
    if owner_id == "MU105" {
        "第六实例"
    } else {
        "第五实例"
    }
}

/// docs/254：默认可玩流程的 MU101→MU201 真实接近态（`slg-real`）。
///
/// 只用 `move.rs` 已有的真实子集对象（`MotionUnitState` + `MoveTask`），初始位姿来自
/// 0x0111 的 au 帧出生世界矩阵（`GA002` / `ENEMY01`，与 3D 实例同一份真值）。
#[cfg(feature = "slg-real")]
struct M1RealApproach {
    /// MU101 在 `units` 里的下标。
    owner_idx: usize,
    /// MU201 在 `units` 里的下标。
    target_idx: usize,
    /// MU101 的真实运动状态（`CUnit` 移动字段子集）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务（APPROACH → TRANSITION → ATTACK-RUN）。
    task: super::r#move::MoveTask,
    /// MU201 静止的 au 世界位置（`+88..96`）。
    target_pos: [f32; 3],
    /// MU201 的朝向 F（`+164..172`；静止目标只用于 Lead 计算）。
    target_forward: [f32; 3],
    /// 已推进的 tick 数（诊断/单测）。
    frames: u32,
    /// 已停止推进（进入真实射程门 or 目标已死）；此后永久冻结位姿。
    stopped: bool,
    /// docs/258（`debug-tools`）：MU201 槽0 WE670 还击 MU101 的运行态。
    /// `None` = 未建（资产/包围球/系数任一不可用，或本构建不带 `debug-tools`，或 payload 不在
    /// [`M1_REAL_WE670_PAIRS`] 表内）→ 默认局退化为 docs/254 的「MU101 单方面开火」，
    /// 不崩、不 panic、不压任何数值。
    #[cfg(feature = "slg-real")]
    ef_return_fire: Option<EfReturnFire>,
    /// docs/265（`slg-real`）：MU101 槽0 WE200 + 槽3 WE202 的运行态（与 preview 同一个
    /// `m2approach_build_weapon` 建出的同一套 `M2ApproachWeapon`，含 `we202: Option<We202Runtime>`）。
    /// `None` = 未建（资产/包围球/系数任一不可用，或 payload 不在 [`M1_REAL_AW_WEAPONS`] 表内，
    /// 或 HUD HP 注入探针）→ 默认局退化为只有 0x1002（+ WE670）的行为，不崩、不 panic、不压任何数值。
    #[cfg(feature = "slg-real")]
    aw_weapon: Option<M2ApproachWeapon>,
    /// docs/265：本 tick 的 `489E50` 动作状态（`1`=TRANSITION/Spare、`2`=ATTACK-RUN/FullThrottle、
    /// `0`=APPROACH/Normal 或尚未驱动）。WE200/WE202 的 `4847C0` 交接点只在状态 1/2 动作帧。
    /// MU101 进 standoff 冻结位姿后**继续沿用最后一个非 0 值**（冻结的是位移，不是战斗）。
    #[cfg(feature = "slg-real")]
    aw_state: u8,
}

/// docs/254（`slg-real`）：默认局真实接近步的只读快照（单测/诊断用）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealApproachSnapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// 当前 MU101→MU201 的 au 直线距离（`M1Unit.pos` 欧氏距离，与 `step_beam_unit` 同一物理量）。
    pub dist: f32,
    /// MU101 当前规则层位置。
    pub owner_pos: [f32; 3],
    /// `489E50` 当前状态（`0` APPROACH / `1` TRANSITION / `2` ATTACK-RUN）。
    pub task_state: u8,
}

/// docs/285（Round131，`slg-real`）：EF 侧 MU202（UN2107）→ MU100 的**只移动**实例状态。
/// 与 AW 实例同一套 `MotionUnitState`/`MoveTask`/`tick_489e50`，但没有任何武器运行态。
#[cfg(feature = "slg-real")]
struct M1RealMu202Mover {
    /// MU202 在 `units` 里的下标。
    owner_idx: usize,
    /// MU100 在 `units` 里的下标。
    target_idx: usize,
    /// MU202 的运动状态（`un2107_from_world_rows`：`MoveSpec::un2107()` 真表，`type_1000=false`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务。
    task: super::r#move::MoveTask,
    /// MU100 静止的 au 世界位置（`+88..96`）。
    target_pos: [f32; 3],
    /// MU100 的朝向 F（`+164..172`；静止目标只用于 Lead）。
    target_forward: [f32; 3],
    /// 已推进 tick 数。
    frames: u32,
    /// 已停止（仅在 owner/target 阵亡时置位；本实例**没有**停点——原版 489E50 没有 standoff）。
    stopped: bool,
    /// 判停 `(frame, dist)`。
    stopped_at: Option<(u64, f32)>,
    /// 首次进入 state1（TRANSITION）的 `(frame, dist)`（dist < far=5000）。
    first_state1: Option<(u64, f32)>,
    /// 首次进入 state2（ATTACK-RUN）的 `(frame, dist)`（dist < near=1000）。
    first_state2: Option<(u64, f32)>,
    /// docs/286：MU202 槽0 WE670 火控（仅在 `M1_ENABLE_MU202_FIRE` 打开且真实 3D 包围球可用时 `Some`）。
    /// 默认关 → `None`：Round131 的「只移动」行为逐字节不变。
    ef_return_fire: Option<EfReturnFire>,
    /// docs/286：最近一帧 `489E50` 的 handoff（state1/2 动作帧为 true）—— WE670 火控的使能来源。
    last_handoff: bool,
    /// docs/286：累计消费的 handoff 帧数（`handoff && 火控已建态`）。
    handoff_frames: u64,
}

/// docs/285（Round131）：MU202 EF 机动实例的只读快照（单测/诊断用）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealMu202Snapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// 当前 MU202→MU100(au) 的直线距离（`M1Unit.pos` 欧氏距离）。
    pub dist: f32,
    /// MU202 当前规则层位置。
    pub owner_pos: [f32; 3],
    /// MU100 的 au 世界位置（本实例的静止目标点）。
    pub target_pos: [f32; 3],
    /// `489E50` 当前状态（`0` APPROACH / `1` TRANSITION / `2` ATTACK-RUN）。
    pub task_state: u8,
    pub first_state1: Option<(u64, f32)>,
    pub first_state2: Option<(u64, f32)>,
    pub stopped_at: Option<(u64, f32)>,
    /// 当前速度 `+112`、油门 `+116`、速度界 `+124/+120`（诊断「按 un2107 速度/加速度动起来」）。
    pub s: f32,
    pub accel: f32,
    pub s_min: f32,
    pub s_max: f32,
    /// `((0x2107 & 0xF000) == 0x1000)` → 该实例为 false。
    pub type_1000: bool,
    /// 当前燃料（EF 0x2000 类不扣油 → 恒等于初值）。
    pub fuel: i64,
    /// `+1184`：state2 每帧置 1。
    pub attack_run: bool,
    /// docs/286：489E50 最近一帧的 handoff 标记（state1/2 动作帧 true）。
    pub last_handoff: bool,
    /// docs/286：已消费的 handoff 帧数（火控建态时为每帧 `handoff=true` 的累计）。
    pub handoff_frames: u64,
    /// docs/286：WE670 火控是否已建态（默认关 → false）。
    pub we670_built: bool,
}

/// docs/286：MU202 槽0 WE670 火控的只读诊断快照（仅单测用；None = 未建态）。
#[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealMu202We670Snapshot {
    /// 实弹生成数（`WeaponShots::spawned`）。
    pub spawned: u64,
    /// 命中数（`WeaponShots::hits`）。
    pub hits: u64,
    /// 实际扣血命中数（`hits_hp_applied`）。
    pub hits_hp_applied: u64,
    /// HP 实扣总量（`hit_damage_total`）。
    pub hit_damage_total: i64,
    /// 公式伤害累计（`hit_formula_damage_total`）。
    pub hit_formula_damage_total: i64,
    pub last_hit_dmg: Option<i64>,
    pub last_hit_frame: Option<u64>,
    pub first_in_range_frame: Option<u64>,
    pub killed_at: Option<f32>,
    pub killed_frame: Option<u64>,
    /// 最近一次火控 tick 实际使用的 `owner_type`（MU202 = PI2001 → 0x2001）。
    pub owner_type_used: u16,
    /// 目标系数快照（MU100 = PI1001 的 CombatStats 真值）。
    pub target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// 本实例的 MU202 规则层燃料（射击扣除 -5 的源/写回同一字段）。
    pub owner_fuel: i64,
    /// 火控实际被 tick 的帧数（`WeaponStats.driven_ticks`）—— 用于证明只在 handoff 帧驱动。
    pub driven_ticks: u64,
}

/// docs/279：MU100（UN1001）→ MU201 的 **WE100 运行态**（第二实例，默认关的新开关）。
///
/// 与 `M2ApproachWeapon`（WE200/WE202，旧 `WeaponFireControl`）/`EfReturnFire`（WE670）分开：
/// 火控是参数化的 `ProfileFireControl::from_profile(WE100_SLOT, WE100)`，弹体是 `WeaponShots`。
/// 伤害公式只有一份：`WeaponShots::advance` → `raw_4751e0_with` / `damage_4751e0_int`。
#[cfg(feature = "slg-real")]
struct M1RealWe100 {
    /// 参数化火控（WE100 profile：2 管 / 0.10s 错峰 / 0.20s 冷却 / 150 威力 / 1 燃料 / 2500 弹速）。
    fc: super::weapon::ProfileFireControl,
    /// 真实 `ou02A_frame.x` 骨架命名帧（`ou02_Turret_01` / `muzzle01_1` / `muzzle01_2`）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU201 的 `class_code`（CL11）→ 选择表索引 17 → 位值 4；& WE100 mask 0x1C = 4 通过。
    target_class_selector: u16,
    target_class_code: String,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: Vec<f32>,
    initial_fuel: i64,
    /// 实弹（`WeaponShots::advance` 线段-球 → 4751E0）。
    shots: super::weapon_shot::WeaponShots,
    /// 目标真实模型包围球（世界空间；MU201 静止 → setup 时求一次）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// 目标系数快照（`T+564/T+948/T+980/T+952`，来自 `CombatStats`）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// `4751E0` 扣血门三项（与 WE200 同一份取证值）。
    damage_gate: super::weapon_shot::DamageGate,
    /// 已打印的 `end_log` 下标（EXPIRE 去重）。
    logged_ends: usize,
    /// 目标最终被谁击杀（本实例只写 `Some("WE100")`）。
    killed_by: Option<&'static str>,
    /// 两管各自观测到的最小 θ（度）——验收「两管 θ≤4°」用。
    min_theta_deg: [f32; 2],
    /// 首次真实发弹的帧（日志/验收）。
    first_fire_frame: Option<u64>,
}

/// docs/279：MU100（UN1001）→ MU201 的真实接近态（第二实例）。与 `m1_real`（MU101）并存：
/// 各用自己的 `MotionUnitState`/`MoveTask`/`aw_state`；共享的只有 `self.units[MU201]` 这一份
/// HP 账（与 `self.units[MU100]` 这一份燃料）。**不**建第二份 WE670 还击。
#[cfg(feature = "slg-real")]
struct M1RealMu100 {
    owner_idx: usize,
    target_idx: usize,
    /// MU100 的真实运动状态（`MoveSpec::un1001()`，真表 `#110..#134`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务（`far=4000` / `near=500` 取 UN1001 真值）。
    task: super::r#move::MoveTask,
    target_pos: [f32; 3],
    target_forward: [f32; 3],
    frames: u32,
    stopped: bool,
    /// 本 tick 的 `489E50` 动作状态（1=TRANSITION/Spare、2=ATTACK-RUN/FullThrottle、0=否）；
    /// 冻结位姿后沿用最后一个非 0 值（冻结的是位移，不是战斗）。
    aw_state: u8,
    weapon: Option<M1RealWe100>,
    /// 首次进入 state1（`TurnAndThrottle(Spare)` 动作帧）的 `(frame, dist)`。
    first_state1: Option<(u64, f32)>,
    /// 首次判停（`dist <= 1800`）的 `(frame, dist)`。
    stopped_at: Option<(u64, f32)>,
}

/// docs/279：MU100 第二实例的只读快照（单测/诊断）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealMu100Snapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// MU100→MU201 的 au 欧氏距离（`M1Unit.pos`）。
    pub dist: f32,
    pub owner_pos: [f32; 3],
    pub task_state: u8,
    pub aw_state: u8,
    pub first_state1: Option<(u64, f32)>,
    pub stopped_at: Option<(u64, f32)>,
    pub fuel: i64,
}

/// docs/279：WE100 运行态快照（单测/验收）。数值全部来自真实运行（没有写死伤害）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct M1RealWe100Snapshot {
    pub stats: super::weapon::WeaponStats,
    pub shots_spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hit_formula_damage_total: i64,
    pub hit_damage_total: i64,
    /// 两管各自观测到的最小 θ（度）。
    pub min_theta_deg: [f32; 2],
    /// 每发命中的 `(raw, dmg, power, hp_before, hp_after, hp_applied, gate_open)`。
    pub hit_rows: Vec<(f32, i64, f32, i64, i64, bool, bool)>,
    pub fuel: i64,
    pub target_hp: i64,
    pub killed_by: Option<&'static str>,
    pub first_fire_frame: Option<u64>,
    pub initial_cooldown: f32,
    pub initial_preheat: f32,
    pub initial_timers: Vec<f32>,
    pub initial_fuel: i64,
}

/// docs/280：MU102（UN1004）→ MU201 的 **WE400 运行态**（第三实例，默认关的新开关）。
///
/// 与 `M1RealWe100` 同构：火控 `ProfileFireControl::from_profile(WE400_SLOT, WE400)`（单管 /
/// 0.0s 错峰 / 3.0s 冷却 / 2000 威力 / 50 燃料 / 0 弹速 / 1.0s 寿命 / 2° 容差 / 1° 散布 /
/// 射程 [3500,5000] / mask 0x0C / 炮塔不转）；弹体 `WeaponShots`（零弹速即时命中分支
/// `zero_speed_cshot_hit`）；伤害公式只有一份（`raw_4751e0_with` / `damage_4751e0_int`）。
#[cfg(feature = "slg-real")]
struct M1RealWe400 {
    /// 参数化火控（WE400 profile）。
    fc: super::weapon::ProfileFireControl,
    /// 真实 `ou05A_frame.x` 命名帧（`ou05_Turret_01` / `muzzle01_1`）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU201 的 `class_code`（CL11）→ 选择表索引 17 → 位值 4；& WE400 mask 0x0C = 4 通过。
    target_class_selector: u16,
    target_class_code: String,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: Vec<f32>,
    initial_fuel: i64,
    /// 实弹（`WeaponShots::advance` 零弹速分支 → 4751E0 单次结算）。
    shots: super::weapon_shot::WeaponShots,
    /// 目标真实模型包围球（世界空间；MU201 静止 → setup 时求一次）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// 目标系数快照（`T+564/T+948/T+980/T+952`，来自 `CombatStats`）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// `4751E0` 扣血门三项（与 WE200/WE100 同一份取证值）。
    damage_gate: super::weapon_shot::DamageGate,
    /// 已打印的 `end_log` 下标（EXPIRE 去重）。
    logged_ends: usize,
    /// 目标最终被谁击杀（本实例只写 `Some("WE400")`）。
    killed_by: Option<&'static str>,
    /// 单管观测到的最小 θ（度）——验收「θ≤2°」用。
    min_theta_deg: [f32; 1],
    /// 首次真实发弹的帧（日志/验收）。
    first_fire_frame: Option<u64>,
}

/// docs/280：MU102（UN1004）→ MU201 的真实接近态（第三实例）。与 `m1_real`（MU101）/
/// `m1_real_mu100`（MU100）并存：各用自己的 `MotionUnitState`/`MoveTask`/`aw_state`；
/// 共享的只有 `self.units[MU201]` 这一份 HP 账（与 `self.units[MU102]` 这一份燃料）。
#[cfg(feature = "slg-real")]
struct M1RealMu102 {
    owner_idx: usize,
    target_idx: usize,
    /// MU102 的真实运动状态（`MoveSpec::un1004()`，真表 `#110..#134`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务（`far=5000` / `near=1000` 取 UN1004 真值）。
    task: super::r#move::MoveTask,
    target_pos: [f32; 3],
    target_forward: [f32; 3],
    frames: u32,
    stopped: bool,
    /// 本 tick 的 `489E50` 动作状态（1=TRANSITION/Spare、2=ATTACK-RUN/FullThrottle、0=否）；
    /// 冻结位姿后沿用最后一个非 0 值（冻结的是位移，不是战斗）。
    aw_state: u8,
    weapon: Option<M1RealWe400>,
    /// 首次进入 state1（`TurnAndThrottle(Spare)` 动作帧）的 `(frame, dist)`。
    first_state1: Option<(u64, f32)>,
    /// 首次判停（`dist <= 3800`）的 `(frame, dist)`。
    stopped_at: Option<(u64, f32)>,
}

/// docs/280：MU102 第三实例的只读快照（单测/诊断）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealMu102Snapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// MU102→MU201 的 au 欧氏距离（`M1Unit.pos`）。
    pub dist: f32,
    pub owner_pos: [f32; 3],
    pub task_state: u8,
    pub aw_state: u8,
    pub first_state1: Option<(u64, f32)>,
    pub stopped_at: Option<(u64, f32)>,
    pub fuel: i64,
}

/// docs/280：WE400 运行态快照（单测/验收）。数值全部来自真实运行（没有写死伤害）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct M1RealWe400Snapshot {
    pub stats: super::weapon::WeaponStats,
    pub shots_spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hit_formula_damage_total: i64,
    pub hit_damage_total: i64,
    /// 单管观测到的最小 θ（度）。
    pub min_theta_deg: [f32; 1],
    /// 每发命中的 `(raw, dmg, power, hp_before, hp_after, hp_applied, gate_open)`。
    pub hit_rows: Vec<(f32, i64, f32, i64, i64, bool, bool)>,
    pub fuel: i64,
    pub target_hp: i64,
    pub killed_by: Option<&'static str>,
    pub first_fire_frame: Option<u64>,
    pub initial_cooldown: f32,
    pub initial_preheat: f32,
    pub initial_timers: Vec<f32>,
    pub initial_fuel: i64,
    /// 零速弹体命中时的 `(speed, traveled, age)` 观测（验收零弹速）。
    pub hit_speed_traveled_age: Vec<(f32, f32, f32)>,
    /// 每次命中的 `hit_frame`（验收「生成下一 tick 即时命中」与节奏）。
    pub hit_frames: Vec<u64>,
    /// 零速未命中到寿（MaxAge）次数。
    pub expired_max_age: u64,
    pub expired_range: u64,
    pub expired_target_dead: u64,
}

/// docs/281：MU103（UN1530）→ MU201 的 **WE810 运行态**（第四实例，默认关的新开关）。
///
/// 与 `M1RealWe100` 同构：火控 `ProfileFireControl::from_profile(WE810_SLOT, WE810)`（3 管 /
/// 0.0s 错峰（三管同帧齐射）/ 2.0s 冷却 / 500 威力 / 5 燃料 / 1500 弹速 / 8.0s 提前量上界 /
/// 3° 容差 / 3° 散布 / 射程 [1000,4000] / mask 0x1C / 炮塔 45°/s、限位 165°/60°/−10°）；
/// 弹体 `WeaponShots`（1500 弹速移动弹）；伤害公式只有一份（`raw_4751e0_with` /
/// `damage_4751e0_int`）。PI1000 `v17=0.20<1.0` → 既有 1/1 确定性替代分支（375/发）。
#[cfg(feature = "slg-real")]
struct M1RealWe810 {
    /// 参数化火控（WE810 profile）。
    fc: super::weapon::ProfileFireControl,
    /// 真实 `ou17A_frame.x` 命名帧（`ou17_Turret_01` / `muzzle01_1/2/3`）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU201 的 `class_code`（CL11）→ 选择表索引 17 → 位值 4；& WE810 mask 0x1C = 4 通过。
    target_class_selector: u16,
    target_class_code: String,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: Vec<f32>,
    initial_fuel: i64,
    /// 实弹（`WeaponShots::advance` 线段-球 → 4751E0）。
    shots: super::weapon_shot::WeaponShots,
    /// 目标真实模型包围球（世界空间；MU201 静止 → setup 时求一次）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// 目标系数快照（`T+564/T+948/T+980/T+952`，来自 `CombatStats`）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// `4751E0` 扣血门三项（与 WE200/WE100/WE400 同一份取证值）。
    damage_gate: super::weapon_shot::DamageGate,
    /// 已打印的 `end_log` 下标（EXPIRE 去重）。
    logged_ends: usize,
    /// 目标最终被谁击杀（本实例只写 `Some("WE810")`）。
    killed_by: Option<&'static str>,
    /// 三管各自观测到的最小 θ（度）——验收「三管 θ≤3°」用。
    min_theta_deg: [f32; 3],
    /// 首次真实发弹的帧（日志/验收）。
    first_fire_frame: Option<u64>,
    /// 479560 炮塔转向真正发生过的 tick 数（`tick.slew.turned`）——验收「炮塔转向」。
    slew_turned_ticks: u64,
    /// 首次产生候选（预热满 0.1s 的第一拍）时三管的 θ（度）——验收「先转向到位、θ 收敛到 ≤3°」。
    first_candidate_theta_deg: Option<[f32; 3]>,
    /// 已发弹候选里 `rng_substituted=true`（1/1 确定性替代分支）的条数——PI1000 `v17=0.20<1.0`。
    fired_rng_substituted: u64,
    /// 已发弹候选里 `rng_flags_certain=true` 的条数（WE810 必须恒 0）。
    fired_rng_certain: u64,
}

/// docs/281：MU103（UN1530）→ MU201 的真实接近态（第四实例）。与 `m1_real`（MU101）/
/// `m1_real_mu100`（MU100）/`m1_real_mu102`（MU102）并存：各用自己的 `MotionUnitState`/
/// `MoveTask`/`aw_state`；共享的只有 `self.units[MU201]` 这一份 HP 账（与
/// `self.units[MU103]` 这一份燃料）。
#[cfg(feature = "slg-real")]
struct M1RealMu103 {
    owner_idx: usize,
    target_idx: usize,
    /// MU103 的真实运动状态（`MoveSpec::un1530()`，真表 `#110..#134`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务（`far=5000` / `near=1000` 取 UN1530 真值）。
    task: super::r#move::MoveTask,
    target_pos: [f32; 3],
    target_forward: [f32; 3],
    frames: u32,
    stopped: bool,
    /// 本 tick 的 `489E50` 动作状态（1=TRANSITION/Spare、2=ATTACK-RUN/FullThrottle、0=否）；
    /// 冻结位姿后沿用最后一个非 0 值（冻结的是位移，不是战斗）。
    aw_state: u8,
    weapon: Option<M1RealWe810>,
    /// 首次进入 state1（`TurnAndThrottle(Spare)` 动作帧）的 `(frame, dist)`。
    first_state1: Option<(u64, f32)>,
    /// 首次判停（`dist <= 3800`）的 `(frame, dist)`。
    stopped_at: Option<(u64, f32)>,
}

/// docs/281：MU103 第四实例的只读快照（单测/诊断）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealMu103Snapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// MU103→MU201 的 au 欧氏距离（`M1Unit.pos`）。
    pub dist: f32,
    pub owner_pos: [f32; 3],
    pub task_state: u8,
    pub aw_state: u8,
    pub first_state1: Option<(u64, f32)>,
    pub stopped_at: Option<(u64, f32)>,
    pub fuel: i64,
}

/// docs/281：WE810 运行态快照（单测/验收）。数值全部来自真实运行（没有写死伤害）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct M1RealWe810Snapshot {
    pub stats: super::weapon::WeaponStats,
    pub shots_spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hit_formula_damage_total: i64,
    pub hit_damage_total: i64,
    /// 三管各自观测到的最小 θ（度）。
    pub min_theta_deg: [f32; 3],
    /// 每发命中的 `(raw, dmg, power, hp_before, hp_after, hp_applied, gate_open)`。
    pub hit_rows: Vec<(f32, i64, f32, i64, i64, bool, bool)>,
    pub fuel: i64,
    pub target_hp: i64,
    pub killed_by: Option<&'static str>,
    pub first_fire_frame: Option<u64>,
    pub initial_cooldown: f32,
    pub initial_preheat: f32,
    pub initial_timers: Vec<f32>,
    pub initial_fuel: i64,
    /// 每次命中的 `(speed, traveled, age)` 观测。
    pub hit_speed_traveled_age: Vec<(f32, f32, f32)>,
    /// 每次命中的 `hit_frame`（验收节奏/命中帧）。
    pub hit_frames: Vec<u64>,
    pub expired_max_age: u64,
    pub expired_range: u64,
    pub expired_target_dead: u64,
    /// 479560 两轴累积角（弧度）与真正转过的 tick 数——验收「WE810 炮塔 45°/s 转向」。
    pub turret_yaw_rad: f32,
    pub turret_pitch_rad: f32,
    pub slew_turned_ticks: u64,
    /// 首次候选时三管的 θ（度）。
    pub first_candidate_theta_deg: Option<[f32; 3]>,
    /// 已发弹候选里走 1/1 替代分支（`rng_substituted=true`）/ 确定分支（`rng_flags_certain=true`）的条数。
    pub fired_rng_substituted: u64,
    pub fired_rng_certain: u64,
}

/// docs/282：MU104（UN1520）→ MU201 的 **WE821 运行态**（第五实例，默认关的新开关）。
///
/// 火控 `ProfileFireControl::from_profile(WE821_SLOT, WE821)`（2 管 / 0.33s 错峰 / 5.0s 冷却 /
/// 3000 威力 / 1 燃料 / 初速 300 / 寿命 20s / 容差 30° / 散布 0° / 射程 [2000,4000] /
/// mask 0x0C / 转向 20°/s / 炮塔不转）；弹体 **`We821Missiles`**（制导弹体：初速 300、限速
/// 600/300、加速度 ±100/s、最大转向 20°/s、前 2/3 寿命制导、20s 寿命、线段-包围球一次结算）。
/// PI1500 `v17=0.10<1.0` → 既有 1/1 确定性替代分支（3150/发）。
#[cfg(feature = "slg-real")]
struct M1RealWe821 {
    /// 参数化火控（WE821 profile）。
    fc: super::weapon::ProfileFireControl,
    /// 真实 `ou22A_frame.x` 命名帧（`ou22_Turret_01` / `muzzle01_1/2`）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU201 的 `class_code`（CL11）→ 选择表索引 17 → 位值 4；& WE821 mask 0x0C = 4 通过。
    target_class_selector: u16,
    target_class_code: String,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: Vec<f32>,
    initial_fuel: i64,
    /// 制导导弹（`We821Missiles::advance`）。
    shots: super::weapon_shot::We821Missiles,
    /// 目标真实模型包围球（世界空间；MU201 静止 → setup 时求一次）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// 目标系数快照（`T+564/T+948/T+980/T+952`，来自 `CombatStats`）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// `4751E0` 扣血门三项（与 WE200/WE202/WE810 同一份取证值）。
    damage_gate: super::weapon_shot::DamageGate,
    /// 已打印的 `end_log` 下标（EXPIRE 去重）。
    logged_ends: usize,
    /// 目标最终被谁击杀（本实例只写 `Some("WE821")`）。
    killed_by: Option<&'static str>,
    /// 两管各自观测到的最小 θ（度）——验收「两管 θ≤30°」用。
    min_theta_deg: [f32; 2],
    /// 首次真实发弹的帧（日志/验收）。
    first_fire_frame: Option<u64>,
    /// 首次产生候选时的两管 θ（度）。
    first_candidate_theta_deg: Option<[f32; 2]>,
    /// 已发弹候选里 `rng_substituted=true`（1/1 确定性替代分支）的条数——PI1500 `v17=0.10<1.0`。
    fired_rng_substituted: u64,
    /// 已发弹候选里 `rng_flags_certain=true` 的条数（WE821 必须恒 0）。
    fired_rng_certain: u64,
}

/// docs/282/283：一个 WE821 owner（MU104 第五实例 / MU105 第六实例，均 UN1520）→ MU201 的真实接近态。
/// 每个 owner 各有自己的 `MotionUnitState`/`MoveTask`/`aw_state`/`M1RealWe821`；
/// 共享的只有 `self.units[MU201]` 这一份 HP 账（先手命中/immediate kill 对后手立即可见）。
#[cfg(feature = "slg-real")]
struct M1RealWe821Owner {
    owner_idx: usize,
    target_idx: usize,
    /// owner 的真实运动状态（`MoveSpec::un1520()`，真表 `#110..#134`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 三状态任务（`far=4000` / `near=500` 取 UN1520 真值）。
    task: super::r#move::MoveTask,
    target_pos: [f32; 3],
    target_forward: [f32; 3],
    frames: u32,
    stopped: bool,
    /// 本 tick 的 `489E50` 动作状态（1=TRANSITION/Spare、2=ATTACK-RUN/FullThrottle、0=否）。
    aw_state: u8,
    weapon: Option<M1RealWe821>,
    /// 首次进入 state1（`TurnAndThrottle(Spare)` 动作帧）的 `(frame, dist)`。
    first_state1: Option<(u64, f32)>,
    /// 首次判停（`dist <= 3800`）的 `(frame, dist)`。
    stopped_at: Option<(u64, f32)>,
}

/// docs/282/283：一个 WE821 owner 的只读快照（单测/诊断）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct M1RealWe821OwnerSnapshot {
    pub owner_idx: usize,
    pub target_idx: usize,
    pub frames: u32,
    pub stopped: bool,
    /// owner→MU201 的 au 欧氏距离（`M1Unit.pos`）。
    pub dist: f32,
    pub owner_pos: [f32; 3],
    pub task_state: u8,
    pub aw_state: u8,
    pub first_state1: Option<(u64, f32)>,
    pub stopped_at: Option<(u64, f32)>,
    pub fuel: i64,
}

/// docs/282：WE821 运行态快照（单测/验收）。数值全部来自真实运行（没有写死伤害）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct M1RealWe821Snapshot {
    pub stats: super::weapon::WeaponStats,
    pub shots_spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hit_formula_damage_total: i64,
    pub hit_damage_total: i64,
    /// 两管各自观测到的最小 θ（度）。
    pub min_theta_deg: [f32; 2],
    /// 每发命中的 `(raw, dmg, power, hp_before, hp_after, hp_applied, gate_open)`。
    pub hit_rows: Vec<(f32, i64, f32, i64, i64, bool, bool)>,
    pub fuel: i64,
    pub target_hp: i64,
    pub killed_by: Option<&'static str>,
    pub first_fire_frame: Option<u64>,
    pub initial_cooldown: f32,
    pub initial_preheat: f32,
    pub initial_timers: Vec<f32>,
    pub initial_fuel: i64,
    /// 每次命中的 `(speed, traveled, age)` 观测。
    pub hit_speed_traveled_age: Vec<(f32, f32, f32)>,
    /// 每次命中的 `hit_frame`（验收节奏/命中帧）。
    pub hit_frames: Vec<u64>,
    pub expired_max_age: u64,
    pub expired_range: u64,
    pub expired_target_dead: u64,
    /// 制导诊断：命中时观测到的速度极值、最大单 tick 转向角（rad）与命中时仍处制导段的条数。
    pub max_speed_seen: f32,
    pub min_speed_seen: f32,
    pub max_turn_step_rad: f32,
    pub hits_during_guidance: u64,
    /// 每次命中的 `(aim_point, offset_local, closest_distance, target_radius)`。
    pub hit_geometry: Vec<([f32; 3], [f32; 3], f32, f32)>,
    pub first_candidate_theta_deg: Option<[f32; 2]>,
    pub fired_rng_substituted: u64,
    pub fired_rng_certain: u64,
}

/// docs/254 + docs/257（`slg-real`）：读 `STAGE #87` 的 au 帧矩阵，取默认可玩流程本关真实对
/// （`owner_id` / `target_id`，来自 [`M1_REAL_PAIRS`]）的出生世界矩阵。
/// **规则层用**（不依赖 GPU/窗口/3D 实例）：与 `real3d` 构造 3D 实例同一数据
/// 源、同一匹配规则（`spawn.display_name` 大写 → 帧名），但只解析矩阵，不加载模型/贴图。
/// 任一环节读不到/缺帧 → `None`（调用方静默跳过，绝不 panic）。
#[cfg(feature = "slg-real")]
fn read_m1_real_au_rows<F>(
    read: &mut F,
    stage: &StageTable,
    owner_id: &str,
    target_id: &str,
) -> Option<([f32; 16], [f32; 16])>
where
    F: FnMut(&str) -> Result<Vec<u8>, String>,
{
    let owner_name = stage
        .aw_units
        .iter()
        .find(|s| s.unit_id == owner_id)
        .map(|s| s.display_name.trim().to_ascii_uppercase())?;
    let target_name = stage
        .ef_units
        .iter()
        .find(|s| s.unit_id == target_id)
        .map(|s| s.display_name.trim().to_ascii_uppercase())?;
    let au_x = stage.stage.au_x.trim().to_owned();
    if au_x.is_empty() || au_x.eq_ignore_ascii_case("NULL") {
        return None;
    }
    let bytes = read(&au_x).ok()?;
    let frames = super::real3d::frames_from_bytes(&bytes, &au_x).ok()?;
    Some((*frames.get(&owner_name)?, *frames.get(&target_name)?))
}

/// docs/285（Round131）：与 [`read_m1_real_au_rows`] 相同的 au 帧矩阵读取，但 owner/target 各自
/// **在 AW 与 EF 两组出生记录里都找**（EF 侧实例：owner=MU202 是 EF、target=MU100 是 AW）。
/// AW 侧既有调用仍走 `read_m1_real_au_rows`，本函数只给 EF 机动实例用（默认关不调用）。
#[cfg(feature = "slg-real")]
fn read_m1_real_au_rows_any<F>(
    read: &mut F,
    stage: &StageTable,
    owner_id: &str,
    target_id: &str,
) -> Option<([f32; 16], [f32; 16])>
where
    F: FnMut(&str) -> Result<Vec<u8>, String>,
{
    let spawn_of = |id: &str| {
        stage
            .aw_units
            .iter()
            .chain(stage.ef_units.iter())
            .find(|s| s.unit_id == id)
            .map(|s| s.display_name.trim().to_ascii_uppercase())
    };
    let owner_name = spawn_of(owner_id)?;
    let target_name = spawn_of(target_id)?;
    let au_x = stage.stage.au_x.trim().to_owned();
    if au_x.is_empty() || au_x.eq_ignore_ascii_case("NULL") {
        return None;
    }
    let bytes = read(&au_x).ok()?;
    let frames = super::real3d::frames_from_bytes(&bytes, &au_x).ok()?;
    Some((*frames.get(&owner_name)?, *frames.get(&target_name)?))
}

/// docs/227（仅 debug-tools）：`--cam-script m2approach` 的“单舰无避碰真实移动子集”演示态。
/// **显式 debug 注入**：在原版 0x0111 上给 MU101 建一个 `489E50` 三状态任务指向 MU201，从 au 帧
/// 出生世界矩阵（GA002/ENEMY01）运行真实公式；不是默认局行为、也不是完整 1:1。
#[cfg(feature = "slg-real")]
struct M2ApproachWeapon {
    /// 纯火控状态机（docs/230 §1：`weapon.rs`；docs/232：成功候选扣 5 燃料并 `fired`）。
    fc: super::weapon::WeaponFireControl,
    /// 真实 `ou03A_frame.x` 骨架命名帧世界矩阵（单位/模型空间，行主序）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU201 `CL11` → 479090 选择表索引 17 → 位值 4；& WE200 mask 0x1C 通过。
    target_class_selector: u16,
    /// 目标单位表 `#4` 类码（`CL11`），日志/摘要用。
    target_class_code: String,
    /// 累计统计（门 tick 数 vs 候选数分开记；docs/230）。
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: [f32; 2],
    initial_fuel: i64,
    /// 下一次周期汇总日志的 tick（每 30 个驱动 tick ≈0.5s）。
    next_periodic_log_frame: u64,
    /// 首次驱动详细行只打一次。
    logged_first_drive: bool,
    /// 目标失效后停止驱动只打一次。
    logged_stop: bool,
    /// docs/232：实弹飞行/包围球近似命中/4751E0 伤害（`weapon_shot.rs`）。
    shots: super::weapon_shot::WeaponShots,
    /// 目标真实模型包围球（世界空间；MU201 静止 → setup 时求一次）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// setup 时记录的真实网格包围球来源数据（日志/摘要/测试断言用）。
    sphere_info: M2ApproachSphereInfo,
    /// 目标系数快照（`T+564/T+948/T+980/T+952`，来自 `CombatStats`；生成事件时复制进 E）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    /// `4751E0` 扣血门三项（ctx+8852=0 / T+1440&0x20=1 / T+1180=0；bit0x20 为部分取证假设）。
    damage_gate: super::weapon_shot::DamageGate,
    /// `end_log` 已打印到的下标（EXPIRE 日志去重）。
    logged_ends: usize,
    /// 目标最终被谁击杀：`Some("WE200")` / `Some("0x1002")`（由各自命中路径写入）。
    killed_by: Option<&'static str>,
    /// docs/233：WE200 真实枪口/命中 CEffect 实例（仅 debug m2approach；与 0x1002 FX 独立）。
    fx: We200FxRuntime,
    /// docs/237：槽3 WE202 中型导弹运行态（仅 `--cam-script m2heavy`；None = 未启用）。
    we202: Option<We202Runtime>,
}

/// docs/233（仅 debug-tools）：WE200 一条真实枪口/命中 CEffect 实例记录。
/// `born_at` = FIRE/HIT 当 tick 的 `battle_elapsed`（秒）；`age = battle_elapsed − born_at`。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug)]
struct We200FxInstance {
    /// 锚点：枪口 = `E+116 muzzlePos`；命中 = 弹体线段-球真实命中点 `We200Hit.hit_pos`。
    at: [f32; 3],
    /// 方向：枪口 = `E+120 fireDir`；命中 = 弹体方向 `We200Hit.dir`。
    dir: [f32; 3],
    /// 上向量：枪口 = `E+124 muzzle_up`；命中 = 由 dir 构造的正交 up。
    up: [f32; 3],
    born_at: f32,
    born_frame: u64,
    shot_id: u64,
    barrel: u8,
    /// 第几次 FIRE / HIT（0 起；对应日志 #seq）。
    seq: u32,
}

/// docs/233（仅 debug-tools）：WE200 CEffect 运行态（仅 debug m2approach 的 WE200 链写）。
/// `muzzles`/`hits` 保留到超过真实表寿命（0.100s / 1.110s）后由 `prune_we200_fx` 清掉；
/// `first_*` 保留首次事件的位置/帧号供新截图时点与近景机位使用（不随时间清）。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug, Default)]
struct We200FxRuntime {
    muzzles: Vec<We200FxInstance>,
    hits: Vec<We200FxInstance>,
    first_muzzle: Option<We200FxInstance>,
    first_hit: Option<We200FxInstance>,
    /// 累计 spawn 数（= FIRE 成功次数 / HIT 次数，含扣血门关闭的 hit）。
    muzzle_spawned: u64,
    hit_spawned: u64,
    first_fire_frame: Option<u64>,
    /// docs/237：最近一次 WE200 FIRE 帧（m2heavy 再攻阶段截图 10_reengage_we200_fire 的时点依据）。
    last_fire_frame: Option<u64>,
    first_hit_frame: Option<u64>,
}

#[cfg(feature = "slg-real")]
impl We200FxRuntime {
    fn record_muzzle(
        &mut self,
        shot_id: u64,
        at: [f32; 3],
        dir: [f32; 3],
        up: [f32; 3],
        barrel: u8,
        frame: u64,
        born_at: f32,
    ) -> u32 {
        let seq = self.muzzle_spawned as u32;
        self.muzzle_spawned += 1;
        if self.first_fire_frame.is_none() {
            self.first_fire_frame = Some(frame);
        }
        self.last_fire_frame = Some(frame);
        let ev = We200FxInstance { at, dir, up, born_at, born_frame: frame, shot_id, barrel, seq };
        if self.first_muzzle.is_none() {
            self.first_muzzle = Some(ev.clone());
        }
        self.muzzles.push(ev);
        seq
    }

    fn record_hit(
        &mut self,
        shot_id: u64,
        at: [f32; 3],
        dir: [f32; 3],
        barrel: u8,
        frame: u64,
        born_at: f32,
    ) -> u32 {
        let seq = self.hit_spawned as u32;
        self.hit_spawned += 1;
        if self.first_hit_frame.is_none() {
            self.first_hit_frame = Some(frame);
        }
        // 命中网格是 3 张交叉 quad（A01/A02 局部 ±8 全轴），用与 dir 不平行的世界 up 构造正交基即可。
        let mut up = [0.0, 1.0, 0.0];
        let dl = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if dl > 1e-6 && (dir[1] / dl).abs() > 0.98 {
            up = [0.0, 0.0, 1.0];
        }
        let ev = We200FxInstance { at, dir, up, born_at, born_frame: frame, shot_id, barrel, seq };
        if self.first_hit.is_none() {
            self.first_hit = Some(ev.clone());
        }
        self.hits.push(ev);
        seq
    }

    /// 清掉超过真实表寿命的实例：枪口 >= 0.100s、命中 >= 1.110s。
    fn prune(&mut self, now: f32) {
        self.muzzles
            .retain(|e| now - e.born_at < super::real3d::FX_WE200_MUZZLE_LIFETIME);
        self.hits
            .retain(|e| now - e.born_at < super::real3d::FX_WE200_HIT_LIFETIME);
    }

    /// docs/237：WE202 实例寿命清理：枪口 `oe103A.tbl` 0.133s；命中 `oe050A.tbl` 2.41s。
    fn prune_we202(&mut self, now: f32) {
        self.muzzles
            .retain(|e| now - e.born_at < super::real3d::FX_WE202_MUZZLE_LIFETIME);
        self.hits
            .retain(|e| now - e.born_at < super::real3d::FX_WE202_HIT_LIFETIME);
    }
}

/// docs/245（仅 debug-tools，**仅 preview=true**）：MU201 槽0 真实武器 WE670 **还击 MU101** 运行态。
///
/// 与 `M2ApproachWeapon`（owner=MU101 移动 / target=MU201 静止）**并存且方向相反**：
/// * owner = MU201（`M2APPROACH_TARGET`，静止）——真实 `ou36A_frame.x` 骨架的 `ou36_Turret_01`
///   与 3 根 muzzle 帧 `muzzle01_1..3`；
/// * target = MU101（`M2APPROACH_OWNER`，移动）——**目标速度不能写 0**：用 `demo.unit.s` /
///   `demo.unit.forward()`，否则 WE670 的提前量二分（`+216=8s`）会退化成直瞄。
///
/// 真值来源（docs/245）：`Wepon1.idx` WE670（3 管 / `+52=0` / 冷却 2.0s / 威力 500 / 燃料 5 /
/// 弹速 1500 / 提前上界 8s / 容差 3° / 散布 3° / 射程 [1000,4000] / mask 0x0F）、
/// `Unit_EF1.idx` UN2107 槽0（`ou36_Turret_01` + `muzzle01_1..3`）、`PI2001` 系数（`A+564=0`、
/// `A+988=0.50`、`A+964=0.50`、`A+960=0.05`、`A+968=0`）、`PI1002` 目标系数
/// （`T+564=1.0`、`T+948=100`、`T+980=0.10`、`T+952=1.0`）→ `4751E0` f32 **345/发**。
///
/// **只在 `demo.preview == true` 时构建/驱动**（`preview=false` 一行都不执行、日志也不打）。
#[cfg(feature = "slg-real")]
struct EfReturnFire {
    /// 参数化火控（WE670 profile；3 管计时表是 `Vec`）。
    fc: super::weapon::ProfileFireControl,
    /// MU201 真实骨架 `ou36A_frame.x`（`ou36_Turret_01` / `muzzle01_1..3` 均来自这里）。
    skeleton: super::weapon::SkeletonFrames,
    /// MU101 的 `class_code`（`CL02`）→ 选择表索引 2 → 位值 2；`& mask 0x0F = 2` 通过。
    target_class_selector: u16,
    target_class_code: String,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timers: Vec<f32>,
    initial_fuel: i64,
    /// 弹体系统（复用 `weapon_shot.rs` 的 `WeaponShots`；`weapon_type=0x0670` 由 profile 传入）。
    shots: super::weapon_shot::WeaponShots,
    /// MU101 的真实模型包围球（世界空间；MU101 会移动 → 每 tick 重算）。
    target_sphere: super::weapon_shot::TargetSphere,
    /// MU101 的 mox 名（来源标注）。
    target_mox: String,
    /// MU101 目标系数（`T+564/T+948/T+980/T+952` 来自 `CombatStats`）。
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
    damage_gate: super::weapon_shot::DamageGate,
    /// WE670 真实枪口/命中 CEffect 实例（复用 `We200FxRuntime`：纯“实例 + 统计”，与 owner 无关）。
    fx: We200FxRuntime,
    /// 已打印的 `end_log` 下标。
    logged_ends: usize,
    /// 下一行周期汇总日志的 tick。
    next_periodic_log_frame: u64,
    logged_first_drive: bool,
    /// 首次进入射程门（`would_fire` 第一次可能）的 tick 与当时距离（日志/测试用）。
    first_in_range_frame: Option<u64>,
    first_in_range_dist: Option<f32>,
    /// 累计 479B50 候选里 `reject=Range` / `Angle` 的计数（日志核对）。
    rejected_range: u64,
    rejected_angle: u64,
    /// 最近一次命中 MU101 的伤害（HUD `← WE670 命中 −345` 用）与帧号。
    last_hit_dmg: Option<i64>,
    last_hit_frame: Option<u64>,
    /// MU101 被本武器击毁的时刻（`battle_elapsed`）与当 tick 的 MU101 真实世界矩阵。
    killed_at: Option<f32>,
    killed_world: Option<[f32; 16]>,
    /// 击杀时刻的帧号（日志）。
    killed_frame: Option<u64>,
    /// docs/258：默认局 WE670 火控门首次打开的事件级日志只打一次（preview 不走该门，恒 false）。
    logged_fire_gate: bool,
    /// docs/286：本实例火控最近一次 tick 实际传给 479B50 的 `owner_type`（诊断/单测核对 0x2001）。
    owner_type_used: u16,
}

/// docs/237（仅 debug-tools，仅 m2heavy）：槽3 WE202 中型导弹运行态。与 `We200Runtime`（`M2ApproachWeapon.fc`）
/// **完全独立**：自己的火控状态（cooldown/preheat/timer）、统计、导弹系统、CEffect 实例；燃料写回
/// 同一 `M1Unit.fuel`（唯一燃料源；WE200 先扣、WE202 后扣，顺序同 4847C0 槽循环）。
#[cfg(feature = "slg-real")]
struct We202Runtime {
    fc: super::weapon::We202FireControl,
    stats: super::weapon::WeaponStats,
    initial_cooldown: f32,
    initial_preheat: f32,
    initial_timer: f32,
    initial_fuel: i64,
    next_periodic_log_frame: u64,
    logged_first_drive: bool,
    logged_stop: bool,
    shots: super::weapon_shot::We202Missiles,
    fx: We200FxRuntime,
    logged_ends: usize,
}

#[cfg(feature = "slg-real")]
impl We202Runtime {
    fn new(initial_fuel: i64) -> Self {
        let fc = super::weapon::We202FireControl::we202();
        let initial_cooldown = fc.cooldown;
        let initial_preheat = fc.preheat;
        let initial_timer = fc.timer;
        Self {
            fc,
            stats: super::weapon::WeaponStats::default(),
            initial_cooldown,
            initial_preheat,
            initial_timer,
            initial_fuel,
            next_periodic_log_frame: 30,
            logged_first_drive: false,
            logged_stop: false,
            shots: super::weapon_shot::We202Missiles::default(),
            fx: We200FxRuntime::default(),
            logged_ends: 0,
        }
    }
}

/// docs/237：由目标真实世界矩阵（阵亡当 tick，行主序 16 float）构造一次性击毁爆炸记录。
#[cfg(feature = "debug-tools")]
fn m2_kill_fx_from_world(
    world: [f32; 16],
    owner_pos: [f32; 3],
    killed_at: f32,
    frame: u64,
    killer: &'static str,
) -> We200KillFx {
    let op = owner_pos;
    let mut hx = world[12] - op[0];
    let mut hz = world[14] - op[2];
    let hl = (hx * hx + hz * hz).sqrt();
    if hl > 1e-3 {
        hx /= hl;
        hz /= hl;
    } else {
        hx = 0.0;
        hz = -1.0;
    }
    let ang = 70.0_f32.to_radians();
    let view_dir = [
        hx * ang.cos() + hz * ang.sin(),
        0.0,
        -hx * ang.sin() + hz * ang.cos(),
    ];
    We200KillFx {
        target_id: M2APPROACH_TARGET,
        world,
        killed_at,
        frame,
        view_dir,
        killer,
    }
}

/// docs/235（仅 debug-tools，仅 m2gunfight）：**WE200 普通机关炮击毁 MU201** 瞬间写入的一次性
/// 真实 `oe050A` 击毁爆炸实例（独立于 `CombatStats.kill_fx_at` 的 0x1002 路径；旧路线/默认局
/// 恒 None）。锚点/朝向 = 阵亡当 tick 的 MU201 真实世界矩阵（3D 实例 ENEMY01 的 au 帧世界矩阵，
/// 同时等于 M1Unit.pos/matrix），不是拍脑袋坐标；`killed_at` = 该 tick 的 `battle_elapsed`（秒）。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug, PartialEq)]
struct We200KillFx {
    target_id: &'static str,
    /// docs/237：真实击杀归因：`"WE200"`（槽0 机关炮）或 `"WE202"`（槽3 中型导弹）。
    killer: &'static str,
    /// 行主序 16 float：前三行 3×3 = 朝向，`[12..15]` = 世界平移。
    world: [f32; 16],
    killed_at: f32,
    /// 写入当 tick 的 m2approach tick 计数（= 目标阵亡帧）。
    frame: u64,
    /// docs/235：仅 debug 新图 11..14 的爆炸近景机位方向（从相机指向锚点；阵亡当 tick 由
    /// MU101→MU201 水平方向绕 Y 侧转 70°，之后不随 MU101 运动变化）。只用于取景，不参与绘制
    /// 锚点/朝向/计时。
    view_dir: [f32; 3],
}

/// docs/232（仅 debug-tools）：MU201 真实 `.mox` 网格经当前实例世界矩阵后的世界 AABB / 外接球数据。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug)]
struct M2ApproachSphereInfo {
    /// 真实资产名（mp01_1_1 UN2107 `#20`；仅来源标注）。
    model_mox: &'static str,
    vertex_count: usize,
    part_count: usize,
    min: [f32; 3],
    max: [f32; 3],
    center: [f32; 3],
    /// 顶点到中心最大距离（命中判定用的球半径）。
    radius: f32,
    aabb_half_diagonal: f32,
}

#[cfg(feature = "debug-tools")]
struct M2ApproachDemo {
    /// docs/234：true = `--cam-script m2gunfight`（WE200 唯一伤害、无 0x1002 bridge、多轮回转再攻）；
    /// false = docs/227 的旧 `m2approach`（含 debug bridge；所有既有日志/时点/帧数逐字节不变）。
    gunfight: bool,
    /// docs/237：true = `--cam-script m2heavy`（m2gunfight 基础 + 槽3 WE202 中型导弹；无 0x1002 bridge）。
    /// 只有 `debug_m2heavy_setup` 设置；旧 m2gunfight 恒 false（旧数值/日志/截图逐字节不变）。
    heavy: bool,
    /// docs/241：**玩家主动进入的真实战斗预览**（M 键 / `--slg-preview` / `m2key`）为 true；
    /// 旧调试路线 `debug_m2approach_setup` / `debug_m2gunfight_setup` / `debug_m2heavy_setup` 恒 false。
    /// 只由这个独立状态决定“预览皮肤 / 不压 MU103 / 不进入 M1 judge-finalize / 可返回”，
    /// **不**用 heavy/gunfight 推断（旧 m2heavy 仍是 debug 横幅 + 夹具 + GameOver）。
    preview: bool,
    /// docs/251：**真实战斗 + 真实判定**路线（仅 debug-tools 的 `--cam-script m2realjudge`）。
    ///
    /// 复用 `preview=true` 的全部视觉/火控（不画 debug 横幅、真炮塔转向、真 FX/SE、WE670 还击），
    /// 但**不冻结** M1：`battle_elapsed`/`timer` 照常累加、`judge()` 照常跑 →
    /// `last_code`/`win`/`outcome`/`victory_write` 正常产生（真结算，不恢复 `PreviewSnapshot`）。
    ///
    /// 只有 `debug_m2realjudge_setup()` 置 true；`preview`/`m2weight`/旧路线恒 false。
    real_judge: bool,
    /// docs/252（**仅 debug-tools 的 `--cam-script m2realjudgeloss`**）：显式**调试压制** ——
    /// 双方**全部 M1 占位伤害归零**（5 个非真实 AW + 12 个非 MU201 的 EF 都不发弹、不扣血），
    /// 只保留 `MU101↔MU201` 的真实子集（WE200/WE202/WE670）。
    ///
    /// 目的：让 12 个 EF 不被占位打死 → 900 s 到 → **code 6 负**（docs/250 §5.2 / docs/251 R3
    /// 唯一没验证过的真实判定分支）。**非原版行为**（原版不会关掉占位规则），只在 loss 路线
    /// 置 true；默认局 / `--slg-preview` / `m2efduel` / `m2heavy` / `m2approach` / `m2gunfight` /
    /// `m2realjudge`（不带该开关时）恒 false → 占位循环逐字节不变。
    suppress_placeholder_damage: bool,
    /// docs/241：仅 preview=true：MU201 已被真实武器击毁且击毁爆炸演出（3.0s）播完后置 true；
    /// 表示“真实战斗预览结束”，**不是** M1 判定/outcome（last_code/win/outcome 保持 None）。
    /// 结束帧冻结等待玩家 Backspace（或 Enter/左键）返回 M1 等待；standalone 等待 Esc/关窗退出。
    preview_finished: bool,
    owner_idx: usize,
    target_idx: usize,
    /// MU101 的 UN1002 运动状态（47DBB0/47E0B0/47E170/455C20/47EAA0 子集；`slg::r#move`）。
    unit: super::r#move::MotionUnitState,
    /// `489E50` 任务（三状态 + 0.1s 节拍）。
    task: super::r#move::MoveTask,
    /// 目标当前位置/朝向（au 帧 ENEMY01；静止：speed=0）。
    target_pos: [f32; 3],
    target_forward: [f32; 3],
    /// task 已跑的 tick 数（= `step_units` 收到 1/60s dt 的次数）。
    frames: u64,
    /// 初始直线距离（au 帧，19043.37；≠ M1 `#105` 兜底矩阵的 11381）。
    initial_dist: f32,
    /// `issue_all_attack` 的 debug 注入确认日志只打一次。
    command_logged: bool,
    /// 下一次 `[SLG-MOVE]` 轨迹摘要的 tick 阈值。
    next_trace: u64,
    /// 首次进入状态 1 / 2 的 tick 与时刻（battle_elapsed 秒）。
    state1_entered_frame: Option<u64>,
    state2_entered_frame: Option<u64>,
    state1_entered_at: Option<f32>,
    state2_entered_at: Option<f32>,
    /// docs/234：重复进场计数（m2gunfight 多轮用；旧 m2approach 只进一次，额外字段不影响旧行为）。
    state1_entries: u32,
    state2_entries: u32,
    /// state2→state0（飞离 ≥4000 后回转再接近）的次数与最近一次 tick。
    reengage_count: u32,
    last_state1_entered_frame: Option<u64>,
    last_state2_entered_frame: Option<u64>,
    last_reengage_frame: Option<u64>,
    logged_state1: bool,
    logged_state2: bool,
    /// 武器交接点（原版会调 `4847C0`）在状态 1/2 动作帧上的计数；本 debug 路线不实际发普通武器。
    handoff_frames_state1: u64,
    handoff_frames_state2: u64,
    /// debug bridge：状态 2（FullThrottle 动作帧）且距离落在真实 0x1002 距离门时调用 `step_beam_unit`。
    bridge_calls: u64,
    bridge_fired_at: Option<f32>,
    /// 任务已返回 1（目标失效 → 47E170 刹停）；随后继续 455C20 减速到停。
    task_done: bool,
    /// 目标阵亡时刻（battle_elapsed；光束命中）。
    target_died_at: Option<f32>,
    /// docs/235：仅 m2gunfight — WE200 命中把 MU201 HP 从 >0 打到 0 的**那一 tick**写入一次
    /// （`Option` + `killed_by.is_none()` 双保险；此后 96 次命中/目标已死均不重复）。旧 m2approach
    /// 恒 None（旧的 0x1002 击毁继续走 `CombatStats.kill_fx_at`，逐字节不变）。
    we200_kill_fx: Option<We200KillFx>,
    /// 收尾夹具是否已执行（仅 debug）。
    finish_done: bool,
    /// 当前机位是否双舰宽景（false = MU101 追踪近景）。
    cam_wide: bool,
    /// 观测统计。
    min_dist: f32,
    max_s: f32,
    /// docs/230：WE200 普通武器火控候选子集（仅 debug m2approach；None = 骨架/映射不可用 → 不产生候选）。
    weapon: Option<M2ApproachWeapon>,
    /// docs/245：MU201 槽0 真实武器 WE670 还击 MU101（**仅 preview=true 时 Some**；其它路线恒 None
    /// → 一行不执行、日志也不打）。
    ef_return_fire: Option<EfReturnFire>,
    /// docs/245：MU101 被 WE670 击毁后「死亡后停止移动子集」的日志只打一次。
    logged_ef_kill_freeze: bool,
    /// docs/245：m2efduel 的「调试压制」日志只打一次。
    logged_ef_duel_suppress: bool,
    /// docs/247：预览炮塔子网格覆盖首次生效的日志只打一次（旧路线恒 false，不进这条路径）。
    logged_preview_turret_overlay: bool,
    /// docs/245（**仅 debug-tools 的 `--cam-script m2efduel`**）：把 MU101 侧的普通武器
    /// （WE200 槽0 + WE202 槽3）**压制为 0 发**，只观察 MU201 的 WE670 还击。
    /// **这是调试压制，不是原版行为**（原版不会让玩家舰不开火）；只在 preview=true 且该标志
    /// 为 true 时生效，其它路线恒 false → 一行都不执行。
    ef_duel_suppress_mu101: bool,
}

/// docs/227（仅 debug-tools）：`m2approach` 观测快照（debug 沙箱按真实状态触发额外截图用）。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct M2ApproachSnapshot {
    /// docs/234：是否 m2gunfight 路线（false = 旧 m2approach）。
    pub gunfight: bool,
    /// docs/237：是否 m2heavy 路线（true 时 m2gunfight 也为 true，并启用槽3 WE202）。
    pub heavy: bool,
    /// docs/251：是否 `m2realjudge` 路线（真实战斗 + **不冻结** judge；preview 恒 true）。
    pub real_judge: bool,
    /// docs/252：是否 `m2realjudgeloss` 路线 = realjudge + **显式调试压制占位伤害**
    /// （`--cam-script m2realjudge` 不带该开关、以及所有旧路线恒 false）。
    pub suppress_placeholder_damage: bool,
    /// task 已跑 tick 数。
    pub frames: u64,
    /// task+60 状态（0/1/2）。
    pub task_state: u8,
    pub task_done: bool,
    /// task+64 本 tick 的直线距离（task 失效后保持最后值）。
    pub dist: f32,
    pub pos: [f32; 3],
    pub forward: [f32; 3],
    pub speed: f32,
    pub accel: f32,
    /// F 与 (target−P) 的夹角（度）。
    pub theta_deg: f32,
    pub target_alive: bool,
    pub target_pos: [f32; 3],
    pub bridge_fired: bool,
    /// docs/234：debug bridge（`step_beam_unit`）被调用的次数（调用点计数；m2gunfight 恒 0）。
    pub bridge_calls: u64,
    /// 光束 bridge 发射后经过的 battle_elapsed 秒。
    pub bridge_fired_age: Option<f32>,
    pub beam_shots: u32,
    /// 目标阵亡后经过的 battle_elapsed 秒。
    pub target_died_age: Option<f32>,
    pub battle_elapsed: f32,
    pub state1_entered_frame: Option<u64>,
    pub state2_entered_frame: Option<u64>,
    pub finish_done: bool,
    /// docs/234：m2gunfight 多轮计数（进入 state1 / state2 / state2→0 回转的次数）与最近一次入口 tick。
    pub state1_entries: u32,
    pub state2_entries: u32,
    pub reengage_count: u32,
    pub last_state1_entered_frame: Option<u64>,
    pub last_state2_entered_frame: Option<u64>,
    pub last_reengage_frame: Option<u64>,
    /// MU101 当前燃料（M1Unit.fuel；= 10000 − 里程耗 − 5×发弹）。
    pub owner_fuel: i64,
    /// docs/230：WE200 火控候选子集是否启用（真实骨架已加载且目标类码映射成功）。
    pub we200_enabled: bool,
    /// 479B50 候选总数（到期管数；含 would_fire 与被拒）。
    pub we200_candidates: u64,
    pub we200_would_fire: u64,
    /// 分管 would_fire 次数（barrel0 / barrel1）。
    pub we200_barrel_fire: [u64; 2],
    /// 被拒候选：射程门 / 角度门。
    pub we200_rejected_range: u64,
    pub we200_rejected_angle: u64,
    /// 驱动 tick 数 / 重装次数。
    pub we200_driven_ticks: u64,
    pub we200_reloads: u64,
    /// docs/232：478A80 实际发弹数（would_fire 且燃料足）；与 `we200_would_fire`（479B50 门通过）区分。
    pub we200_shots_spawned: u64,
    /// 燃料不足被拒发次数（would_fire=true 但 unit+548<5：不写冷却/不生成弹）。
    pub we200_rejected_fuel: u64,
    /// WE200 弹耗燃料合计（5×shots_spawned；与移动里程耗/bridge 两笔 800 区分）。
    pub we200_ammo_fuel: i64,
    /// 命中次数 / 其中扣血门打开 HP 实际减少数 / 扣血门关闭未减数。
    pub we200_hits: u64,
    pub we200_hits_hp_applied: u64,
    pub we200_hits_gate_closed: u64,
    /// 命中造成的 HP 减少合计（只算真的扣了 HP 的）。
    pub we200_total_damage: i64,
    /// docs/234：命中公式伤害合计 Σ dmg（每发 4751E0 dmg=315；最后一发击毁仍计 315，≠ HP 实扣）。
    pub we200_formula_damage_total: i64,
    pub we200_expired_range: u64,
    pub we200_expired_max_age: u64,
    pub we200_expired_target_dead: u64,
    pub we200_active_shots: usize,
    /// 目标真实模型包围球（MU201 真实网格顶点×世界矩阵；世界空间）。
    pub we200_target_center: [f32; 3],
    pub we200_target_radius: f32,
    pub we200_target_vertices: usize,
    /// 目标最终被谁击杀：Some("WE200") / Some("0x1002") / None（尚存活或 WE200 未启用）。
    pub we200_killed_by: Option<&'static str>,
    /// docs/233：WE200 真实枪口/命中 CEffect 累计 spawn 数（= FIRE 发弹成功数 / HIT 命中数）。
    pub we200_fx_muzzle_spawns: u64,
    pub we200_fx_hit_spawns: u64,
    /// 当前仍在真实表寿命内的 WE200 CEffect 实例数（枪口 0.100s / 命中 1.110s）。
    pub we200_fx_muzzle_active: usize,
    pub we200_fx_hit_active: usize,
    /// 首次 WE200 FIRE / HIT 的 m2approach tick（debug 新图 09/10 的时点依据，不参与规则）。
    pub we200_fx_first_fire_frame: Option<u64>,
    /// docs/237：最近一次 WE200 FIRE 的 tick（再攻阶段截图 10 用；非 heavy 也填，不影响旧路线）。
    pub we200_fx_last_fire_frame: Option<u64>,
    pub we200_fx_first_hit_frame: Option<u64>,
    /// MU201 当前 HP（每 tick 快照；WE200 与 bridge 共写同一 M1Unit.hp）。
    pub target_hp: i64,
    /// MU201 max HP（30000；HUD/日志显示 HP/maxHP 用）。
    pub target_max_hp: i64,
    /// docs/235：m2gunfight 的 WE200 击毁真实 `oe050A` 爆炸触发帧/年龄/是否仍在真实寿命内/
    /// 阵亡当 tick 的 MU201 世界矩阵（仅 gunfight；旧 m2approach 与默认局恒 None/false）。
    pub we200_kill_fx_frame: Option<u64>,
    pub we200_kill_fx_age: Option<f32>,
    pub we200_kill_fx_active: bool,
    pub we200_kill_fx_world: Option<[f32; 16]>,
    /// docs/237：槽3 WE202 独立火控/导弹计数（非 heavy 恒 0 / None）。
    pub we202_enabled: bool,
    pub we202_candidates: u64,
    pub we202_would_fire: u64,
    pub we202_reloads: u64,
    pub we202_driven_ticks: u64,
    pub we202_shots_spawned: u64,
    pub we202_rejected_fuel: u64,
    pub we202_ammo_fuel: i64,
    pub we202_rejected_range: u64,
    pub we202_rejected_angle: u64,
    pub we202_rejected_outer: u64,
    pub we202_hits: u64,
    pub we202_hits_hp_applied: u64,
    pub we202_hits_gate_closed: u64,
    pub we202_total_damage: i64,
    pub we202_formula_damage_total: i64,
    pub we202_expired_max_age: u64,
    pub we202_expired_target_dead: u64,
    pub we202_active_shots: usize,
    pub we202_cooldown: f32,
    pub we202_preheat: f32,
    pub we202_fx_muzzle_spawns: u64,
    pub we202_fx_hit_spawns: u64,
    pub we202_fx_muzzle_active: usize,
    pub we202_fx_hit_active: usize,
    pub we202_fx_first_fire_frame: Option<u64>,
    pub we202_fx_first_hit_frame: Option<u64>,
    /// docs/237：击毁爆炸触发时的真实 killer（WE200/WE202；未触发 None）。
    pub kill_fx_killer: Option<&'static str>,
    /// docs/245：MU201 侧槽0 WE670 还击是否启用（preview=false 恒 false）。
    pub we670_enabled: bool,
    /// 479560 炮塔转向累积角（度）与最近一 tick 是否转过。
    pub we670_turret_yaw_deg: f32,
    pub we670_turret_pitch_deg: f32,
    pub we670_turret_turned: bool,
    /// WE670 火控/弹体统计（preview=false 恒 0）。
    pub we670_candidates: u64,
    pub we670_would_fire: u64,
    pub we670_shots_spawned: u64,
    pub we670_hits: u64,
    pub we670_total_damage: i64,
    pub we670_formula_damage_total: i64,
    pub we670_rejected_range: u64,
    pub we670_rejected_angle: u64,
    pub we670_ammo_fuel: i64,
    /// MU101 当前 HP/alive（WE670 的唯一 HP 源；preview=false 保持初始 5000/true）。
    pub mu101_hp: i64,
    pub mu101_alive: bool,
    /// MU101 被 WE670 击毁的 m2approach tick（None = 未击毁）。
    pub mu101_killed_frame: Option<u64>,
}

/// docs/241（仅 debug-tools）：进入真实战斗预览前对**会被预览 setup/step 改动的全部 M1 状态**
/// 拍的快照。返回时原样恢复 → `awaiting_order=true`，之后 Enter/左键 仍走默认 M1 占位到
/// Advance/Result 与写回，数值与“从未按过 M”的默认局一致（只有日志多一条返回提示）。
///
/// 3D 侧另存：MU101/MU201 的世界矩阵（预览中 MU101 被真实移动子集写、MU201 阵亡后不绘制）
/// 与相机两套 rig + active（预览取景每 tick 覆写）。`rebuild_camera` 由 rig 重算 eye/target/camera。
#[cfg(feature = "debug-tools")]
#[derive(Clone)]
struct PreviewSnapshot {
    units: Vec<M1Unit>,
    timer: f32,
    frame: u64,
    battle_elapsed: f32,
    dt_ring: [f32; DT_RING_LEN],
    dt_ring_idx: usize,
    smooth_dt: f32,
    low_dt_flag: bool,
    last_code: Option<u8>,
    win: Option<bool>,
    code_frame: Option<u64>,
    finish_elapsed: f32,
    outcome: Option<SlgOutcome>,
    finished: bool,
    outcome_taken: bool,
    victory_write: Option<SlgVictoryWrite>,
    shots_fired_aw: u32,
    shots_fired_ef: u32,
    ef_destroyed_by_aw: u32,
    aw_lost: u32,
    log: VecDeque<String>,
    log_seq: u64,
    awaiting_order: bool,
    sfx_events: VecDeque<SlgSfxEvent>,
    fx_draws_seen: usize,
    fx_we200_draws_seen: usize,
    fx_we202_draws_seen: usize,
    /// docs/245：WE670 层 draw 计数快照（默认局/旧路线恒 0）。
    fx_we670_draws_seen: usize,
    fx_we202_mesh_draws_seen: usize,
    fx_kill_draws_seen: usize,
    /// `SlgReal3d::debug_unit_world_rows` 的 4×4 行主序世界矩阵（MU101 会被移动子集覆写）。
    owner_world: Option<[f32; 16]>,
    target_world: Option<[f32; 16]>,
    /// `SlgReal3d::debug_camera_snapshot`（cam1/cam2 rig + cam2_active；无真实 3D 时 None）。
    camera: Option<super::real3d::SlgCameraSnapshot>,
}

/// docs/227（仅 debug-tools）：F 与 (target−P) 方向的夹角（弧度；日志/快照用）。
#[cfg(feature = "debug-tools")]
fn theta_between(f: [f32; 3], to: [f32; 3]) -> f32 {
    let fl = (f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).sqrt();
    let tl = (to[0] * to[0] + to[1] * to[1] + to[2] * to[2]).sqrt();
    if fl <= 0.0 || tl <= 0.0 {
        return 0.0;
    }
    let c = (f[0] * to[0] + f[1] * to[1] + f[2] * to[2]) / (fl * tl);
    c.clamp(-1.0, 1.0).acos()
}

/// docs/230（仅 debug-tools）：由移动子集 `MotionUnitState` 的 rot(3×3)/pos 构造行主序单位世界矩阵
/// （3D 实例读取失败时的兜底；正常路径优先用 real3d 的当前实例世界矩阵）。
#[cfg(feature = "slg-real")]
fn m2approach_unit_world_rows(unit: &super::r#move::MotionUnitState) -> [f32; 16] {
    let mut m = [0.0_f32; 16];
    for r in 0..3 {
        for c in 0..3 {
            m[r * 4 + c] = unit.rot[r][c];
        }
        m[r * 4 + 3] = 0.0;
    }
    m[12] = unit.pos[0];
    m[13] = unit.pos[1];
    m[14] = unit.pos[2];
    m[15] = 1.0;
    m
}

/// docs/230（仅 debug-tools）：为 m2approach 建 WE200 火控候选子集运行时。
/// 只读 `Assets::open_default()` 的 `ou03A_frame.x`（MU101 `ou03A.mox [Mesh] #Frame`）；
/// 解析走 fmt-x `parse_xof + extract_frame_worlds`（真实骨架命名帧，不用机体原点/朝向代替）。
/// 失败返回 Err（调用方只记一条 `[SLG-WE200] 未启用`，不产生候选、不影响既有 m2approach）。
#[cfg(feature = "slg-real")]
fn m2approach_build_weapon(
    target_class_code: &str,
    owner_fuel: i64,
    target_sphere: super::weapon_shot::TargetSphere,
    sphere_info: M2ApproachSphereInfo,
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
) -> Result<M2ApproachWeapon, String> {
    use super::weapon::{
        class_selector_for_code, class_selector_bit, SkeletonFrames, WeaponFireControl, WeaponStats,
        WE200_CLASS_MASK, WE200_MUZZLE_FRAMES, WE200_TURRET_FRAME, WE200_UNIT_SKELETON,
    };
    let assets = Assets::open_default()?;
    let bytes = assets
        .read_path(WE200_UNIT_SKELETON)
        .map_err(|e| format!("读不到 {WE200_UNIT_SKELETON}：{e}"))?;
    let skeleton = SkeletonFrames::from_x_bytes(&bytes)?;
    for name in [
        WE200_TURRET_FRAME,
        WE200_MUZZLE_FRAMES[0],
        WE200_MUZZLE_FRAMES[1],
    ] {
        if skeleton.get(name).is_none() {
            return Err(format!("{WE200_UNIT_SKELETON} 缺少命名帧 {name}"));
        }
    }
    let Some(target_class_selector) = class_selector_for_code(target_class_code) else {
        return Err(format!(
            "目标类码 {target_class_code:?} 不在 WE200 掩码映射（CL11/CL12/CL13）"
        ));
    };
    let bit = class_selector_bit(target_class_selector);
    if (bit & WE200_CLASS_MASK) == 0 {
        return Err(format!(
            "目标 {target_class_code}→选择表索引 {target_class_selector}→位值 {bit} 与 WE200 mask 0x{WE200_CLASS_MASK:X} 不匹配"
        ));
    }
    let fc = WeaponFireControl::we200();
    let initial_cooldown = fc.cooldown;
    let initial_preheat = fc.preheat;
    let initial_timers = fc.timers;
    Ok(M2ApproachWeapon {
        fc,
        skeleton,
        target_class_selector,
        target_class_code: target_class_code.trim().to_owned(),
        stats: WeaponStats::default(),
        initial_cooldown,
        initial_preheat,
        initial_timers,
        initial_fuel: owner_fuel,
        next_periodic_log_frame: 30,
        logged_first_drive: false,
        logged_stop: false,
        shots: super::weapon_shot::WeaponShots::default(),
        target_sphere,
        sphere_info,
        target_coeffs,
        // 4751E0 扣血门：ctx+8852==0 / T+1180==0（均按初始化 0 取证）；T+1440 bit0x20 为部分取证假设。
        damage_gate: super::weapon_shot::DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 },
        logged_ends: 0,
        killed_by: None,
        fx: We200FxRuntime::default(),
        we202: None,
    })
}

/// docs/258：WE670 还击驱动的**输入快照**（把原来只存在于 `M2ApproachDemo` 的输入抽出来）。
///
/// 两个调用点：
/// * `--cam-script` 的 preview/realjudge 路线（docs/245 逐字不变，`verbose=true`，`fire_gate=false`）；
/// * 默认可玩流程真实对（`slg-real` + `0x0111` + 已下攻击令，`verbose=false` 事件级日志，`fire_gate=true`）。
///
/// 只读输入，不含任何状态：状态仍在 [`EfReturnFire`] 里。
#[cfg(feature = "slg-real")]
struct EfReturnFireDrive {
    /// 射击方（静止）的 MU 名：preview 恒 `MU201`。
    shooter_mu: String,
    /// 移动方（被还击）的 MU 名：preview 恒 `MU101`。
    mover_mu: String,
    /// 射击方在 `units` 里的下标。
    owner_idx: usize,
    /// 移动方在 `units` 里的下标。
    target_idx: usize,
    /// 移动方的相对帧计数（日志用；preview 是 `demo.frames`）。
    frames: u64,
    /// 移动方当前真实速度（WE670 的提前量二分必须用它；默认局冻结后为 0）。
    target_speed: f32,
    /// 移动方到射击方的当前距离（日志用）。
    target_dist: f32,
    /// 射击方朝向 F（静止目标只用于 Lead 计算/首次驱动日志）。
    target_forward: [f32; 3],
    /// 3D 实例读不到时，用移动态拼出来的世界矩阵兜底。
    mover_world_rows: [f32; 16],
    /// 是否打逐帧/逐候选/周期汇总详细日志。preview=true；默认局=false（事件级）。
    verbose: bool,
    /// docs/258：默认局的**火控门** —— 只有 MU101 进入「可命中几何」（某个真实 muzzle 到
    /// MU101 真实包围球表面的距离 ≤ WE670 真实 `max_range`）才让 WE670 火控 tick / 开火。
    /// preview 恒 false（不加门，逐字不变）。
    fire_gate: bool,
    /// docs/286：`owner_type = unit+432 = pilot id 数字`（0x2001=PI2001）。Mu201/MU202 同 PI2001 → 0x2001；
    /// preview 恒 `OWNER_TYPE_MU201`（0x2001，逐字节不变）。
    owner_type: u16,
    /// docs/286：`489E50` 的 handoff（state1/2 动作帧）是否允许本 tick 驱动火控。
    /// MU201 的还击（静止）/preview 不经过 489E50 → 恒 true；MU202 的 EF 机动实例 → 取 `TaskStep.handoff`。
    /// false 时仍推进已发弹体（①），只跳过火控 tick（②）。
    handoff: bool,
}

/// docs/245（仅 debug-tools，仅 preview=true）：为 **MU201 槽0 WE670 还击 MU101** 建运行态。
///
/// 只读 `Assets::open_default()` 的 `ou36A_frame.x`（UN2107 `#20 = ou36A.mox [Mesh] #Frame`）；
/// 解析走 `SkeletonFrames::from_x_bytes`（真实骨架命名帧）。三个 muzzle 帧
/// `muzzle01_1..3` 与炮塔 `ou36_Turret_01` 必须全部存在（docs/245 §4.3，实测 36 帧）。
/// 目标类码由 MU101 的真实 `class_code`（`CL02`）映射 → 索引 2 → 位值 2；`& WE670 mask 0x0F = 2` 通过。
/// 失败返回 Err（调用方只记一条 `[SLG-WE670] 未启用`，不产生候选/弹体/日志）。
#[cfg(feature = "slg-real")]
fn m2approach_build_ef_return_fire(
    target_class_code: &str,
    owner_fuel: i64,
    target_sphere: super::weapon_shot::TargetSphere,
    target_coeffs: super::weapon_shot::We200TargetCoeffs,
) -> Result<EfReturnFire, String> {
    use super::weapon::{
        class_selector_bit, class_selector_for_code, SkeletonFrames, WE670, WE670_MUZZLE_FRAMES,
        WE670_TURRET_FRAME, WE670_UNIT_SKELETON,
    };
    let assets = Assets::open_default()?;
    let bytes = assets
        .read_path(WE670_UNIT_SKELETON)
        .map_err(|e| format!("读不到 {WE670_UNIT_SKELETON}：{e}"))?;
    let skeleton = SkeletonFrames::from_x_bytes(&bytes)?;
    for name in [
        WE670_TURRET_FRAME,
        WE670_MUZZLE_FRAMES[0],
        WE670_MUZZLE_FRAMES[1],
        WE670_MUZZLE_FRAMES[2],
    ] {
        if skeleton.get(name).is_none() {
            return Err(format!("{WE670_UNIT_SKELETON} 缺少命名帧 {name}"));
        }
    }
    let Some(target_class_selector) = class_selector_for_code(target_class_code) else {
        return Err(format!(
            "目标类码 {target_class_code:?} 不在选择表映射（CL01/CL02/CL11/CL12/CL13）"
        ));
    };
    let bit = class_selector_bit(target_class_selector);
    if (bit & WE670.class_mask) == 0 {
        return Err(format!(
            "目标 {target_class_code}→选择表索引 {target_class_selector}→位值 {bit} 与 WE670 mask 0x{:X} 不匹配",
            WE670.class_mask
        ));
    }
    let fc = super::weapon::ProfileFireControl::from_profile(0, WE670);
    let initial_cooldown = fc.cooldown;
    let initial_preheat = fc.preheat;
    let initial_timers = fc.timers.clone();
    Ok(EfReturnFire {
        fc,
        skeleton,
        target_class_selector,
        target_class_code: target_class_code.trim().to_owned(),
        stats: super::weapon::WeaponStats::default(),
        initial_cooldown,
        initial_preheat,
        initial_timers,
        initial_fuel: owner_fuel,
        shots: super::weapon_shot::WeaponShots::default(),
        target_sphere,
        target_mox: "ou03A.mox".to_owned(),
        target_coeffs,
        damage_gate: super::weapon_shot::DamageGate {
            ctx_8852: 0,
            target_1440: 0x20,
            target_1180: 0,
        },
        fx: We200FxRuntime::default(),
        logged_ends: 0,
        next_periodic_log_frame: 30,
        logged_first_drive: false,
        first_in_range_frame: None,
        first_in_range_dist: None,
        rejected_range: 0,
        rejected_angle: 0,
        last_hit_dmg: None,
        last_hit_frame: None,
        killed_at: None,
        killed_world: None,
        killed_frame: None,
        logged_fire_gate: false,
        owner_type_used: super::weapon::OWNER_TYPE_MU201,
    })
}

/// 指令码 → 画面/摘要用的中文标签。
pub(crate) fn order_label(order: u8) -> &'static str {
    match order {
        1 => "待机",
        2 => "移动",
        3 => "攻击",
        4 => "必杀",
        5 => "护卫",
        6 => "补给",
        7 => "修理",
        _ => "未证",
    }
}

/// **M1 占位**结果行映射：`row = (UN 类型码的低十六进制 nibble) % 6`（0..=5）。
///
/// 原版 `sub_435840`（docs/175 §3.4）是 `v6 = unit[430]&0xF`，只处理 `0x1000` 类，
/// `(type&0xF00)!=0 || v6>5 || (type&0xF0)>0x40` 时落 row 6 —— 若照抄，mp01_1_1 的
/// 全部 EF（UN2107/UN2110 是 0x2xxx）都会落 row 6，`a_i/b_i`（记录行 1..5）恒 0。
/// M1 故意改成 `% 6`（6→0、7→1），使 UN2107 的击坠落记录行 1、UN2110 落行 0，
/// **这是占位，不是原版分类**；换真实分类时这里要整体重写。
pub(crate) fn placeholder_result_row(un_type: &str) -> usize {
    let trimmed = un_type.trim();
    let hex = trimmed
        .strip_prefix("UN")
        .or_else(|| trimmed.strip_prefix("un"));
    match hex.and_then(|s| u32::from_str_radix(s, 16).ok()) {
        Some(code) => ((code & 0xF) % 6) as usize,
        None => 6,
    }
}

/// 真实武器定义在 M1 里的视图（字段全部来自 `Wepon1.idx`）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct M1Weapon {
    pub code: String,
    pub type_code: String,
    pub name: String,
    pub category: String,
    pub se_fire: String,
    pub se_hit: String,
    /// `#10..#23` 14 个原始文本（真数据；M1 只把 `#10` 用于占位击破发数，其余仅保存/显示）。
    pub fields: [String; fmt_slg::WEAPON_FIELDS],
    pub rgb: [i32; 3],
    /// **M1 占位**：`clamp(#10, 1, 99)` 当作「击破所需发数」。原版 `#10` 在 0x1001 类是
    /// 射界半角（度，documents/174 §5.2），**不是伤害**。
    pub shots_to_kill: u32,
}

impl M1Weapon {
    fn from_def(w: &WeaponDef) -> Self {
        let raw10 = w.field_f32(0).unwrap_or(DEFAULT_SHOTS_TO_KILL as f32);
        let shots = if raw10.is_finite() {
            raw10.round().clamp(1.0, MAX_SHOTS_TO_KILL as f32) as u32
        } else {
            DEFAULT_SHOTS_TO_KILL
        };
        Self {
            code: w.code.clone(),
            type_code: w.type_code.clone(),
            name: w.name.clone(),
            category: w.category.clone(),
            se_fire: w.se_fire.clone(),
            se_hit: w.se_hit.clone(),
            fields: w.fields.clone(),
            rgb: w.rgb_24,
            shots_to_kill: shots,
        }
    }
}

/// 一个战斗单位（AW 或 EF）。字段/语义见 docs/174 §2.5；**M1 只用到其中一部分**。
#[derive(Debug, Clone)]
pub(crate) struct M1Unit {
    /// `MU###`（记录 +0；= 对象 `unit+428`）。
    pub mu_id: String,
    /// `UN####`（记录 +1；= `unit+430`）。
    pub un_type: String,
    /// `Unit_*.idx #2` 中文名（真）。
    pub name: String,
    /// 出生记录 +4 的实例显示名（`GA001` / `ENEMY01` …；真）。
    pub spawn_name: String,
    /// #102 机师 id（`PI####`）。
    pub pilot_id: String,
    /// 机师表 `#2` 名字（显示用；表缺失/查不到时为空串）。
    pub pilot: String,
    /// UN `#4` 职业/舰种码（如 `CL02`）。
    pub class_code: String,
    /// UN `#5` 定位文本。
    pub role: String,
    pub faction: Faction,
    /// 当前 HP（真数据初值：`#107` 非 0 用它，否则回退 `#100`；docs/174 §2.5）。
    pub hp: i64,
    pub max_hp: i64,
    /// 当前燃料（`#108` 非 0 否则 `#102`）。
    pub fuel: i64,
    pub max_fuel: i64,
    /// SP（`#109`，真表缺键 → 0）。
    pub sp: i64,
    /// docs/205：三条 HUD 光环条计数（原版 `unit+844/+848/+852`），初始=当前值，
    /// 每 tick 若大于当前值则按 `(diff*dt*4)` 向当前值衰减（至少 1）；给 PrimeObj 细条用。
    pub halo_hp: i64,
    pub halo_fuel: i64,
    pub halo_sp: i64,
    /// M1 存活判据：`hp > 0`（不模拟 `unit+80` 的死亡演出计时）。
    pub alive: bool,
    /// 原版 `byte[unit+12]` 的活链分界字节（docs/250 §3.1/§3.2）：`<= 0x7F` 在活链内，
    /// `> 0x7F` 终止遍历。M1 不解析运行时对象，真表装载的全部单位按在链内建模（0）；
    /// 仅边界夹具会把头单位改成 `> 0x7F`（docs/270 D5）。
    pub chain_kind: u8,
    /// 当前指令码 1..16（初始来自 `#111` 文本）。
    pub order: u8,
    /// 初始 `#111` 原始文本（真）。
    pub initial_order_text: String,
    /// 当前命令文本（初始 = `#111`；M1 全军攻击后为「攻击」）。
    pub order_text: String,
    /// 初始 `#112` 解析成的目标 MU（`0`/空 → `None`）。
    pub target_mu: Option<String>,
    /// **M1 占位**开火冷却（秒）。
    pub cooldown: f32,
    /// **M1 占位**结果行（见 [`placeholder_result_row`]）。
    pub class_row: usize,
    /// UN `#120` 指令可用位掩码（真数据；M1 仅保存/显示，不做门控）。
    pub command_mask: u32,
    /// 世界坐标 —— 出生矩阵的平移分量 `matrix[12..15]`（真数据；M1 不移动，只用于最近目标）。
    pub pos: [f32; 3],
    /// 出生记录 +5 的 4×4 矩阵（行主序，真数据）。
    pub matrix: [f32; 16],
    /// UN 表的全部武器槽（`#308+20k` 的 WE###，按键升序；真数据）。
    pub weapons: Vec<String>,
    /// 主武器 = `weapons[0]` 在 `Wepon1.idx` 里的定义（真数据字段；缺失为 `None`）。
    pub primary_weapon: Option<M1Weapon>,
    /// **M1 占位**击破所需发数（= 主武器 `#10` 夹到 1..=99；无武器用 [`DEFAULT_SHOTS_TO_KILL`]）。
    pub shots_to_kill: u32,
    /// 已开火发数（统计）。
    pub shots_fired: u32,
    /// 已受击命中数（统计）。
    pub hits_taken: u32,
    /// M2 第一版真实战斗系数（0x1002 切片；机师缺失/缺键时为 None，退回 M1 占位）。
    pub combat: Option<CombatStats>,
}

impl M1Unit {
    pub fn is_aw(&self) -> bool {
        self.faction == Faction::Aw
    }

    /// HP 比例 `0.0..=1.0`（画面 HP 条用）。
    pub fn hp_fraction(&self) -> f32 {
        if self.max_hp <= 0 {
            0.0
        } else {
            (self.hp.max(0) as f32 / self.max_hp as f32).clamp(0.0, 1.0)
        }
    }
}

/// STAGE 里 M1 用到的条件位（`#200..#230` 与 `#26` 路由）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct StageRules {
    /// `#200`：敌方全灭 → code 1 胜。
    pub all_enemy_dead_win: bool,
    /// `#201`：指定 MU（`#202..#209`）全灭 → code 2 胜（**M1 未启用**，骨架）。
    pub specified_mu_dead_win: bool,
    /// `#210`：时间到且此 ON → code 5 胜。
    pub timeout_win: bool,
    /// `#211`：指定单位到达 → code 4 胜（docs/268/269；默认开关 [`M1_ENABLE_ARRIVAL_CODE4`] 关）。
    pub arrival_win: bool,
    /// `#220`：时间到 → code 6 负。
    pub timeout_lose: bool,
    /// `#221` 不命中原版 `sub_431D30`（不是精确的 `YES`/`ON`/`AND`）→ code 7 用 ANY 语义
    /// （否则 AND）；`#221` 缺失时不置 0x40 → AND（docs/250 §3.1 / docs/270 D1/D3）。
    pub protected_any: bool,
    /// `#222..#229` 保护名单（8 槽；空串 = 空槽）。`#221` 缺失/空时整块不读 → 恒空。
    pub protected: [String; 8],
    /// `#202..#209` code 2 的指定 MU 名单（M1 骨架用）。
    pub target_mus: [String; 8],
    /// `#212..#219` code 4「到达点取胜」的到达 MU 名单（8 槽；空串 = 空槽；docs/268 §2.4 / docs/269）。
    pub arrival_mus: [String; 8],
    /// `#230` code 3 击坠阈值（0 = 不启用）。
    pub kill_threshold: i64,
    /// `#26`（`switches_25_29[1]`）：胜后 `true → Result`，`false → Advance`。
    pub result_route_on: bool,
}

impl StageRules {
    /// docs/269：`pub(super)` 仅为单测从真实 STAGE 表复核 `#212..#219` 解析（行为不变）。
    pub(super) fn from_table(t: &StageTable) -> Self {
        fn on(t: &StageTable, key: u32) -> bool {
            t.get_raw("STAGE", key)
                .and_then(|e| e.parse_on_off())
                .unwrap_or(false)
        }
        fn text(t: &StageTable, key: u32) -> Option<String> {
            t.get_raw("STAGE", key).map(|e| e.text())
        }
        /// 原版 `sub_431D30`：`lstrcmpA` 依次比 `"YES"` / `"ON"` / `"AND"`（区分大小写，docs/268 §2.4）。
        fn on_yes_on_and(t: &StageTable, key: u32) -> bool {
            matches!(
                text(t, key).as_deref().map(str::trim),
                Some("YES") | Some("ON") | Some("AND")
            )
        }
        // docs/250 §3.1（sub_447710 case 7，伪 C 50499-50530；docs/270 D1/D3）：
        //   #221 缺失 → 不置 0x40（AND），且 #222..#229 整块不读；
        //   #221 存在 → sub_431D30(s) 为真（精确 YES/ON/AND）则 AND，否则置 0x40（ANY）。
        // 空串在 M1 的“块不读”口径下与缺失同列（protected 恒空）；它若作为存在的值，
        // 不命中 sub_431D30，protected_any 仍为 true（ANY）。
        let any_text = text(t, 221);
        let protected_any = any_text
            .as_deref()
            .is_some_and(|s| !sub_431d30_is_true(s));
        let protected = if any_text.as_deref().is_some_and(|s| !s.is_empty()) {
            std::array::from_fn(|i| {
                text(t, 222 + i as u32)
                    .and_then(|s| mu_slot(&s))
                    .unwrap_or_default()
            })
        } else {
            std::array::from_fn(|_| String::new())
        };
        Self {
            all_enemy_dead_win: on(t, 200),
            specified_mu_dead_win: on(t, 201),
            timeout_win: on(t, 210),
            // docs/268 §2.4：`#211` 的原版门是 `sub_431D30(s)`（YES/ON/AND），不是 parse_on_off。
            // 真数据 22 图 `#211` 只有 ON/OFF ⇒ 与旧口径无差（0111/0121 仍为 false）。
            arrival_win: on_yes_on_and(t, 211),
            timeout_lose: on(t, 220),
            protected_any,
            protected,
            target_mus: std::array::from_fn(|i| {
                text(t, 202 + i as u32)
                    .and_then(|s| mu_slot(&s))
                    .unwrap_or_default()
            }),
            arrival_mus: std::array::from_fn(|i| {
                text(t, 212 + i as u32)
                    .and_then(|s| mu_slot(&s))
                    .unwrap_or_default()
            }),
            kill_threshold: t
                .get_raw("STAGE", 230)
                .and_then(|e| e.parse_i32())
                .unwrap_or(0) as i64,
            result_route_on: t.stage.switch(26).unwrap_or(false),
        }
    }

    pub fn protected_list(&self) -> Vec<&str> {
        self.protected
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn target_list(&self) -> Vec<&str> {
        self.target_mus
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// `#212..#219` 到达名单（非空槽，按槽序；docs/269）。
    pub fn arrival_list(&self) -> Vec<&str> {
        self.arrival_mus
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn describe(&self) -> String {
        let mut s = format!(
            "#200={} #201={} #210={} #211={} #220={} #221={} protected={:?} #230={} #26={}",
            onoff(self.all_enemy_dead_win),
            onoff(self.specified_mu_dead_win),
            onoff(self.timeout_win),
            onoff(self.arrival_win),
            onoff(self.timeout_lose),
            if self.protected_any { "ANY" } else { "AND" },
            self.protected_list(),
            self.kill_threshold,
            onoff(self.result_route_on),
        );
        // docs/269：到达名单只在非空时追加 —— 0111/0121 的 `#212..#219` 全空，载入日志逐字不变。
        let arrival = self.arrival_list();
        if !arrival.is_empty() {
            let _ = write!(s, " arrival={arrival:?}");
        }
        s
    }
}

fn onoff(v: bool) -> &'static str {
    if v {
        "ON"
    } else {
        "OFF"
    }
}

/// 原版 `sub_431D30`（0x431D30..0x431D7A）的字符串布尔：依次 `lstrcmpA` 精确比较
/// `"YES"` / `"ON"` / `"AND"`（0x4E3290 / 0x4E328C / 0x4E3288），区分大小写、不 trim。
/// 仅这三个全大写常量返回真；其它文本（含小写、带空白）都是 false（docs/250 §3.1）。
fn sub_431d30_is_true(text: &str) -> bool {
    matches!(text, "YES" | "ON" | "AND")
}

/// `#112`/`#202..#209`/`#222..#229` 的 MU 槽文本 → `Option<String>`（空/`NULL`/`0` → 空槽）。
fn mu_slot(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("NULL") || t == "0" {
        None
    } else {
        Some(t.to_string())
    }
}

/// 从闭包读一张表：缺名/读失败 → `Err(中文原因)`（不 panic）。
fn read_table_bytes<F: FnMut(&str) -> Result<Vec<u8>, String>>(
    read: &mut F,
    name: &str,
) -> Result<Vec<u8>, String> {
    let n = name.trim();
    if n.is_empty() || n.eq_ignore_ascii_case("NULL") {
        return Err(format!("[SLG {SLG_M1_TAG}] 表名为空或 NULL（无法读取）"));
    }
    read(n).map_err(|e| format!("[SLG {SLG_M1_TAG}] 读不到表 {n}：{e}"))
}

/// 占位画面的贴图去向：真实路径是 [`Renderer`]；测试可注入记录型 sink，
/// 在无 GPU 的情况下走完「画布 → 上传/更新/释放 → SpriteDraw」全程
/// （与 `modes/map/mod.rs::MapTextureSink` 同型，但 slg 只需要 upload/update/free 三个动作）。
pub(super) trait SlgTextureSink {
    fn slg_upload(&mut self, surface: &fmt_image::Surface) -> TextureId;
    fn slg_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool;
    fn slg_free(&mut self, id: TextureId);
}

impl SlgTextureSink for Renderer {
    fn slg_upload(&mut self, surface: &fmt_image::Surface) -> TextureId {
        // 场景私有贴图，不进 `upload_cached` 的常驻缓存（每个 SlgScene 独占，原地更新）。
        self.upload(surface)
    }

    fn slg_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool {
        self.update_texture(id, surface)
    }

    fn slg_free(&mut self, id: TextureId) {
        self.free_texture(id);
    }
}

/// SLG M1 场景（`mp01_1_1` / `mp01_2_1` 的**开发占位**最小闭环）。
pub(crate) struct SlgScene {
    // ---- 加载结果（真数据） ----
    payload: u16,
    table_name: String,
    stage_title: String,
    files_read: Vec<String>,
    load_notes: Vec<String>,
    rules: StageRules,
    /// docs/269：STAGE `#82` 的到达区域四边形几何（code 4）。**仅** [`M1_ENABLE_ARRIVAL_CODE4`]
    /// 打开且 `#211` ON 时在 [`SlgScene::start_with`] 里读取；默认恒 `None`（0111/0121 不读 `#82`）。
    arrival_mesh: Option<fmt_x::ArrivalMesh>,
    /// M2 第一版：SPAPARAM `PARAMS` 的 0x1002 参数（表缺失/坏表 → None，退回 M1 占位）。
    spa_combat: Option<SpaCombatParams>,
    units: Vec<M1Unit>,
    aw_total: usize,
    ef_total: usize,
    unknown_order_texts: Vec<String>,

    // ---- 状态机（与 docs/174 §3.1/§7.5 对齐） ----
    /// `ctx+64`（秒）。
    timer: f32,
    initial_timer: f32,
    /// 16 槽 dt 采样环（`ctx+2264`）。
    dt_ring: [f32; DT_RING_LEN],
    dt_ring_idx: usize,
    /// 上一次的 `v184`（平滑+钳位后）。
    smooth_dt: f32,
    /// `ctx+12688`（`v184 < 0.1`）；M1 只保存。
    low_dt_flag: bool,
    /// 原版倍速（在采样前乘）；M1 恒 1.0，不接按键。
    speed_multiplier: f32,
    /// 战斗已推进的模拟时间（Σ v184；日志用）。
    battle_elapsed: f32,
    /// 第一次判定出的 code 1..7（粘性）。
    last_code: Option<u8>,
    /// 胜负（1..5 = 胜，6/7 = 负）；判定后写入。
    win: Option<bool>,
    /// 判定发生的帧号（`tick` 调用计数，从 1 起）。
    code_frame: Option<u64>,
    /// `ctx+428`：判定后的收尾累计（>0.6 s 形成 outcome）。
    finish_elapsed: f32,
    /// 已形成、待 `take_outcome` 取走的 outcome（一次性）。
    outcome: Option<SlgOutcome>,
    /// 胜利时构造的结果写回包。
    victory_write: Option<SlgVictoryWrite>,
    /// 是否已形成 outcome（= `!busy()`）。
    finished: bool,
    /// `outcome` 已被取走（诊断）。
    outcome_taken: bool,
    frame: u64,
    /// **M1 开发占位**（2026-12-20 真机反馈修正）：进场景后先冻结在 frame 0，等玩家第一条
    /// 指令才开打。旧行为是进场景即自动开跑：真实窗口里「转场时的点击被 ADV 吞掉 → 战斗
    /// 2.5s 后 MU103 阵亡 → GameOver → 回标题」，玩家来不及按 Enter/点击。
    /// `Confirm`/`Click` → 全军攻击并开打；`Cancel`（Esc）→ 不下令直接开打（看 GameOver 占位）；
    /// 直接调用 `issue_all_attack()` 也等同开打（测试/集成用）。等待期间 `busy()` 仍为 true。
    awaiting_order: bool,

    // ---- 统计 / 日志 ----
    shots_fired_aw: u32,
    shots_fired_ef: u32,
    ef_destroyed_by_aw: u32,
    aw_lost: u32,
    log: VecDeque<String>,
    log_seq: u64,

    // ---- 占位画面（GPU 资源 lazy） ----
    font_tried: bool,
    font_body: Option<fmt_font::SystemFont>,
    font_title: Option<fmt_font::SystemFont>,
    texture: Option<TextureId>,
    tex_sig: String,
    /// 最近一次构建的 640×480 画布（无 GPU 的自测用）。
    last_canvas: Option<fmt_font::Canvas>,
    // ---- 真实 3D 背景（懒加载；仅 sprites(Renderer) 路径；失败回退 M1 占位） ----
    real3d: Option<super::real3d::SlgReal3d>,
    real3d_tried: bool,
    real3d_failed: bool,
    /// 最近一次打印到 stdout 的 M2 真实 CEffect 静态网格 draw 数（仅变化时打一行 `[SLG-FX]`；
    /// 默认 M1 局始终 0→0，不产生日志）。
    fx_draws_seen: usize,
    /// docs/233：最近一次打印的 WE200 CEffect 实际提交 mesh draw 数（日志去重用；默认局恒 0）。
    fx_we200_draws_seen: usize,
    /// docs/237：上一帧 `[SLG-WE202-FX]` draw 计数（变化才打日志）。
    fx_we202_draws_seen: usize,
    /// docs/245：上一帧 `[SLG-WE670-FX]` draw 计数（枪口 oe101A/命中 oe070A/MU101 击毁 oe338A；
    /// 仅 preview 非 0，默认局/旧路线恒 0）。
    fx_we670_draws_seen: usize,
    /// docs/238：上一帧 `[SLG-WE202-MESH]` 真实弹体 draw 计数（变化或 >0 时逐帧打日志）。
    fx_we202_mesh_draws_seen: usize,
    /// docs/235：最近一次打印的 m2gunfight WE200 击毁 `oe050A` 爆炸实际提交 mesh draw 数（日志去重用）。
    fx_kill_draws_seen: usize,
    /// 仅 `--debug slg --camera cam2` 设置的调试相机选择（由 debug-tools 门控的 setter 写入）。
    cam2_debug: bool,
    /// 真实 HUD 资源（SLGF_32 首帧确定项；docs/185）；懒加载，仅在真实 3D 叠层路径使用。
    hud: Option<super::hud::SlgHud>,
    hud_tried: bool,
    /// HUD 开场淡入已累计毫秒（`pgcbase`/`pgcbt01` 的 SetEffect(1,200ms)；docs/195）。
    hud_fade_elapsed_ms: f32,
    /// docs/204：控制台底部细条点击折叠/展开状态机。
    hud_console_mode: HudConsoleMode,
    /// docs/208：HUD `.rat` 闪烁层播放时钟（毫秒，raw dt；60fps → 1 tick≈16.67ms，等待冻结期间照常走）。
    hud_rat_elapsed_ms: f32,
    /// 相机手柄拖动状态 / 本次按下是否落在手柄上（释放时合成的 Click 不得当开打）。
    cam_drag: Option<CamPadDrag>,
    cam_click_suppressed: bool,
    /// 最近一次鼠标位置（PointerMove/PointerDown 更新，PointerLeave 清空）：真实 HUD 的悬停 f 态用（docs/190）。
    mouse_pos: Option<[f32; 2]>,
    /// 仅 `--cam-script beamtest` 设置的调试状态：全军攻击命令只让 MU101 开火（docs/191）。
    debug_beam_only: bool,
    /// 仅 `--cam-script m2battle`（debug-tools）：多舰 0x1002 切片演示夹具已启用（docs/222）。
    debug_m2battle: bool,
    /// m2battle 收尾夹具是否已执行（一次性；见 [`Self::debug_m2battle_step_finish`]）。
    debug_m2battle_finish_done: bool,
    /// docs/226（仅 debug `m2watch`）：`debug_m2watch_view()` 设置 → 槽 1 命中后把「压 MU101/MU103
    /// HP→1」的 M1 收尾夹具延后到 `battle_elapsed ≥ debug_kill_finish_at`，让 04_slot1_kill 在
    /// kill age≈1.0s（A03 多粒子稳态 8 并发）截到后才自然 code=7。默认/beamtest/m2battle 恒 false。
    debug_hold_kill_finish: bool,
    /// docs/226（仅 debug `m2watch`）：延后收尾夹具的到点时刻（秒；None = 未排期/未启用）。
    debug_kill_finish_at: Option<f32>,
    /// docs/227（仅 debug-tools `--cam-script m2approach`）：单舰无避碰真实移动子集演示态。
    /// 默认局/其它脚本恒 None → 旧 M1 占位行为逐字不变。
    #[cfg(feature = "debug-tools")]
    debug_m2approach: Option<M2ApproachDemo>,
    /// docs/241（仅 debug-tools）：玩家真实战斗预览（M 键装载）进入前的 M1 状态快照；
    /// 返回（Backspace / 预览结束后 Enter·左键）时恢复并清空。默认局/旧调试路线恒 None。
    #[cfg(feature = "debug-tools")]
    preview_snapshot: Option<PreviewSnapshot>,
    /// 真实 0x1002 音效事件队列（仅 debug-tools；纯数据、不依赖 audio；由
    /// [`Self::drain_sfx_events`] 取走）。M1 占位 / 未开火 / 正式构建恒为空。
    #[cfg(feature = "debug-tools")]
    sfx_events: VecDeque<SlgSfxEvent>,
    /// docs/251（仅 debug-tools / 仅 `m2realjudge`）：`--time-scale N` = **每个 `tick()` 调用跑
    /// N 个 1/60 s 子步**（`tick()` 内部循环 `step_once`）。
    ///
    /// **恒 1 除 `m2realjudge` 路线显式设置** → 默认局与所有旧路线仍是一帧一步、逐位不变。
    /// **时间加速属调试，非原版**：每一子步的 `dt` 仍是调用方给的原值（16 帧 dt 环 / `0.16`
    /// 钳位 / 冷却 / 积分 / judge 时序与 1× **逐子步一致**），只是渲染帧数按 N 缩小。
    #[cfg_attr(not(feature = "debug-tools"), allow(dead_code))]
    real_judge_time_scale: u32,
    /// docs/254（`slg-real`）：默认可玩流程里 MU101/MU201 的 au 帧出生世界矩阵真值
    /// `(MU101, MU201)`。与 3D 实例同一数据源（`STAGE #87` → au `.x`，按显示名匹配）；
    /// 读不到 → `None` → 真实接近步静默跳过（默认局照旧纯 M1 占位，不崩）。
    #[cfg(feature = "slg-real")]
    m1_real_au: Option<([f32; 16], [f32; 16])>,
    /// docs/254（`slg-real`）：默认可玩流程里 MU101→MU201 的真实接近态；`None` = 未启用
    /// （没 3D/没 au 真值/不是默认局/已强制关闭）。只有这一对的 HP 由真实 0x1002 结算。
    #[cfg(feature = "slg-real")]
    m1_real: Option<M1RealApproach>,
    /// docs/279（`slg-real`）：MU100/WE100 第二实例的 au 出生帧真值 `(MU100, MU201)`。
    /// 只有总开关 [`M1_ENABLE_MU100_WE100`] 打开且 payload 在 [`M1_REAL_WE100_PAIRS`] 表内才读；
    /// 默认关 → `None`（不读文件、`files_read` 不变）。
    #[cfg(feature = "slg-real")]
    m1_real_mu100_au: Option<([f32; 16], [f32; 16])>,
    /// docs/279（`slg-real`）：MU100→MU201 的真实接近态 + WE100 运行态（第二实例）。
    /// 默认关 → 恒 `None`（不建态、不驱动、不让位）。
    #[cfg(feature = "slg-real")]
    m1_real_mu100: Option<M1RealMu100>,
    /// docs/279（`slg-real`）：MU100/WE100 第二实例的**运行态开关**（初值 = 编译期常量
    /// [`M1_ENABLE_MU100_WE100`] = `false`）。只有测试夹具用 `force_m1_mu100_we100_for_test`
    /// 打开；默认游玩恒 false。
    #[cfg(feature = "slg-real")]
    m1_mu100_we100_on: bool,
    /// docs/280（`slg-real`）：MU102/WE400 第三实例的 au 出生帧真值 `(MU102, MU201)`。
    /// 只有总开关 [`M1_ENABLE_MU102_WE400`] 打开且 payload 在 [`M1_REAL_WE400_PAIRS`] 表内才读；
    /// 默认关 → `None`（不读文件、`files_read` 不变）。
    #[cfg(feature = "slg-real")]
    m1_real_mu102_au: Option<([f32; 16], [f32; 16])>,
    /// docs/280（`slg-real`）：MU102→MU201 的真实接近态 + WE400 运行态（第三实例）。
    /// 默认关 → 恒 `None`（不建态、不驱动、不让位）。
    #[cfg(feature = "slg-real")]
    m1_real_mu102: Option<M1RealMu102>,
    /// docs/280（`slg-real`）：MU102/WE400 第三实例的运行态开关（初值 = 编译期常量
    /// [`M1_ENABLE_MU102_WE400`] = `false`）。只有测试夹具用 `force_m1_mu102_we400_for_test`
    /// 打开；默认游玩恒 false。
    #[cfg(feature = "slg-real")]
    m1_mu102_we400_on: bool,
    /// docs/281（`slg-real`）：MU103/WE810 第四实例的 au 出生帧真值 `(MU103, MU201)`。
    /// 只有总开关 [`M1_ENABLE_MU103_WE810`] 打开且 payload 在 [`M1_REAL_WE810_PAIRS`] 表内才读；
    /// 默认关 → `None`（不读文件、`files_read` 不变）。
    #[cfg(feature = "slg-real")]
    m1_real_mu103_au: Option<([f32; 16], [f32; 16])>,
    /// docs/281（`slg-real`）：MU103→MU201 的真实接近态 + WE810 运行态（第四实例）。
    /// 默认关 → 恒 `None`（不建态、不驱动、不让位）。
    #[cfg(feature = "slg-real")]
    m1_real_mu103: Option<M1RealMu103>,
    /// docs/281（`slg-real`）：MU103/WE810 第四实例的运行态开关（初值 = 编译期常量
    /// [`M1_ENABLE_MU103_WE810`] = `false`）。只有测试夹具用 `force_m1_mu103_we810_for_test`
    /// 打开；默认游玩恒 false。
    #[cfg(feature = "slg-real")]
    m1_mu103_we810_on: bool,
    /// docs/282/283（`slg-real`）：WE821 家族各 owner 的 au 出生帧真值
    /// `(owner_id, target_id, owner_rows, target_rows)`，表顺序（MU104 → MU105）。
    /// 只有总开关 [`M1_ENABLE_MU104_WE821`] 打开且 payload 在 [`M1_REAL_WE821_PAIRS`] 表内才读；
    /// 默认关 → 空表（不读文件、`files_read` 不变）。
    #[cfg(feature = "slg-real")]
    m1_real_we821_au: Vec<(&'static str, &'static str, [f32; 16], [f32; 16])>,
    /// docs/282/283（`slg-real`）：WE821 家族各 owner（MU104 第五实例、MU105 第六实例）的
    /// 真实接近态 + WE821 运行态 —— **per-owner Vec**，表顺序（MU104 先、MU105 后）。
    /// 默认关 → 空表（不建态、不驱动、不让位）。
    #[cfg(feature = "slg-real")]
    m1_real_we821: Vec<M1RealWe821Owner>,
    /// docs/282/283（`slg-real`）：WE821 家族（MU104 + MU105）的共享运行态开关
    /// （初值 = 编译期常量 [`M1_ENABLE_MU104_WE821`] = `false`）。只有测试夹具用
    /// `force_m1_mu104_we821_for_test` 打开；默认游玩恒 false。
    #[cfg(feature = "slg-real")]
    m1_mu104_we821_on: bool,
    /// docs/285/287（`slg-real`）：EF 攻击者表 [`M1_REAL_EF_ATTACKERS`] 各行的 au 出生帧真值
    /// `(owner_id, target_id, owner_rows, target_rows)`，表顺序（MU202→MU100、MU206→MU102）。
    /// 只有总开关 [`M1_ENABLE_MU202_MOVE`] 打开且 payload==0x0111 才读；
    /// 默认关 → 空表（不读文件、`files_read` 不变）。
    #[cfg(feature = "slg-real")]
    m1_real_ef_au: Vec<(&'static str, &'static str, [f32; 16], [f32; 16])>,
    /// docs/285/287（`slg-real`）：EF 侧真实机动态 —— **per-owner Vec**（表顺序）。默认关 → 空表。
    #[cfg(feature = "slg-real")]
    m1_real_ef: Vec<M1RealMu202Mover>,
    /// docs/285/287（`slg-real`）：EF 攻击者机动实例的运行态开关（初值 = [`M1_ENABLE_MU202_MOVE`]=false）。
    #[cfg(feature = "slg-real")]
    m1_mu202_move_on: bool,
    /// docs/286/287（`slg-real`）：EF 攻击者 WE670 火控的运行态开关（初值 = [`M1_ENABLE_MU202_FIRE`]=false；
    /// 只有测试夹具用 `force_m1_mu202_fire_for_test` 打开）。需要 [`Self::m1_mu202_move_on`] 也为 true。
    #[cfg(feature = "slg-real")]
    m1_mu202_fire_on: bool,
    /// docs/254（`slg-real`）：**仅单测**用来做 A/B 对照（关掉接近步 → 逐字节回到旧默认局）。
    #[cfg(feature = "slg-real")]
    m1_real_off: bool,
    /// docs/258：`--cam-script hpstates` / `hpstateshover` 是**人工注入 HP** 的 HUD 渲染探针
    /// （其文档写明「仅 debug 改 HP 字段，不改战斗规则」）。它把 MU101 强注成 500 HP，而默认局
    /// 真实的 WE670 还击两发（345×2，t≈28.69s）会把 500 HP 的 MU101 打死 → 探针走不到它要验的
    /// verdict / finished 画面。故**只在这两个 HUD 探针**里豁免 WE670 还击（0x1002 真实对与占位
    /// 照旧）。正常游玩不受影响：真实 MU101 是 5000 HP，两发后 4310 存活。
    hud_hp_probe: bool,
    /// docs/279：**仅单测夹具** —— 「只有 MU100 真实」的长计时线：关闭主实例（MU101 的
    /// 0x1002 / WE200 / WE202 / WE670）并压制全部 M1 占位伤害，只留 MU100 第二实例的
    /// 真实 489E50 接近 + WE100 火控/实弹。默认局没有任何入口能置位（恒 false）。
    /// 存在的理由：默认 0111 在 29.32s 全歼结束、MU100 最早 ~32.9s 才进 WE100 射程
    /// （docs/277 §4 时间线阻塞），默认规则下看不到 WE100 发弹。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu100_only_fixture: bool,
    /// docs/280：**仅单测夹具** —— 「只有 MU102 真实」的长计时线：关闭主实例（MU101）与
    /// MU100 第二实例（若开关也开）并压制全部 M1 占位伤害，只留 MU102 第三实例的真实
    /// 489E50 接近 + WE400 火控/实弹。默认局没有任何入口能置位（恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu102_only_fixture: bool,
    /// docs/281：**仅单测夹具** —— 「只有 MU103 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102 第二/第三实例（若开关也开）并压制全部 M1 占位伤害，只留 MU103 第四实例的
    /// 真实 489E50 接近 + WE810 火控/实弹。默认局没有任何入口能置位（恒 false）。
    /// 存在的理由：默认 0111 在 29.32s 全歼结束，而 MU103 初距 21771.771、UN1530 `A=25`/
    /// `s_max=150` → 进 state1（far=5000）约 115s、到停点 3800 约 124s，默认局根本走不到。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu103_only_fixture: bool,
    /// docs/282：**仅单测夹具** —— 「只有 MU104 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102/MU103 实例（若开关也开）并压制全部 M1 占位伤害，只留 MU104 第五实例的
    /// 真实 489E50 接近 + WE821 火控/制导弹体。默认局没有任何入口能置位（恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu104_only_fixture: bool,
    /// docs/283：**仅单测夹具** —— 「只有 MU105 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102/MU103 实例，并且只让 MU104/MU105 这族里的 **MU105** 建态（MU104 不建），
    /// 压制全部 M1 占位伤害，只留 MU105 第六实例的真实 489E50 接近 + WE821 火控/制导弹体。
    /// 默认局没有任何入口能置位（恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu105_only_fixture: bool,
    /// docs/285：**仅单测夹具** —— 「只有 MU202（EF）真实机动」的长计时线：关闭其它全部真实实例
    /// （MU101 主实例、MU100/102/103/WE821），压制全部 M1 占位伤害，只留 MU202 的
    /// `MoveSpec::un2107` + `tick_489e50` 接近（只移动、不开火）。默认局没有任何入口能置位（恒 false）。
    /// docs/287：EF 攻击者表中只有 MU202 建态（MU206 不建）。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu202_only_fixture: bool,
    /// docs/287：**仅单测夹具** —— 「只有 MU206（EF）真实机动 + 开火」的长计时线：关闭其它全部真实实例
    /// 并压制全部 M1 占位伤害，EF 攻击者表中只让 MU206 建态（MU202 不建）。默认局恒 false。
    #[cfg(all(feature = "slg-real", test))]
    m1_mu206_only_fixture: bool,
}

impl SlgScene {
    // =====================================================================
    // 加载
    // =====================================================================

    /// 从真实资源加载 M1 场景。
    ///
    /// `payload` = `w004 & 0xFFFF`（原版 `{type=2,sub=1,stage=1,payload}` 的低 16 位）；
    /// 只支持 `0x0111`→`mp01_1_1.tbl` 与 `0x0121`→`mp01_2_1.tbl`。
    /// 其它 payload / 缺表 / 解析失败 → `Err(中文原因)`，**不 panic**（`AdvScene` 收到 Err
    /// 后记日志并退回旧行为继续 ADV）。
    pub fn start(assets: &Assets, payload: u16) -> Result<Self, String> {
        Self::start_with(payload, |name| assets.read_path(name))
    }

    /// 与 [`SlgScene::start`] 相同，但由调用方提供「表名 → 字节」的读取闭包
    /// （测试用它注入缺表/坏字节；真实路径只经 `Assets::read_path`）。
    pub(super) fn start_with<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(
            payload,
            read,
            M1_ENABLE_MU100_WE100,
            M1_ENABLE_MU102_WE400,
            M1_ENABLE_MU103_WE810,
            M1_ENABLE_MU104_WE821,
            M1_ENABLE_MU202_MOVE,
        )
    }

    /// docs/279/280/281/282：`start_with` 的实现；`enable_mu100` / `enable_mu102` / `enable_mu103` /
    /// `enable_mu104` = 是否打开 MU100/WE100 第二实例 / MU102/WE400 第三实例 / MU103/WE810 第四实例 /
    /// MU104/WE821 第五实例（生产 = 编译期常量，四者都 false；测试夹具用 `start_mu100_we100_for_test` /
    /// `start_mu102_we400_for_test` / `start_mu103_we810_for_test` / `start_mu104_we821_for_test` 各开
    /// 一个 —— 只有这时才多读对应的 au 帧 `GA001` / `GA004` / `FRIENDLY01` / `FRIENDLY02` / `FRIENDLY03`）。
    #[allow(clippy::too_many_arguments)]
    fn start_with_opts<F>(
        payload: u16,
        mut read: F,
        enable_mu100: bool,
        enable_mu102: bool,
        enable_mu103: bool,
        enable_mu104: bool,
        enable_mu202: bool,
    ) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        // 不带 `slg-real` 时这些开关不参与任何建态（保持无新增警告）。
        #[cfg(not(feature = "slg-real"))]
        let _ = (enable_mu100, enable_mu102, enable_mu103, enable_mu104, enable_mu202);
        let table_name = table_name_for_payload(payload);
        if !M1_SUPPORTED_PAYLOADS.contains(&payload) {
            return Err(format!(
                "[SLG {SLG_M1_TAG}] 不支持的 payload=0x{payload:04X}（{table_name}）：M1 只支持 \
                 0x0111→mp01_1_1.tbl 与 0x0121→mp01_2_1.tbl"
            ));
        }
        let mut files_read: Vec<String> = Vec::new();
        let mut load_notes: Vec<String> = Vec::new();

        // 1) 关卡表（真数据）
        let stage_bytes = read_table_bytes(&mut read, &table_name)?;
        let stage = StageTable::parse(&stage_bytes).map_err(|e| {
            format!("[SLG {SLG_M1_TAG}] 解析关卡表 {table_name} 失败：{e}")
        })?;
        files_read.push(table_name.clone());

        let counts = stage.counts();
        if counts.mf + counts.mo + counts.lf > 0 {
            return Err(format!(
                "[SLG {SLG_M1_TAG}] {table_name} 含 MF/MO/LF 单位（MF={} MO={} LF={}）：\
                 M1 只支持纯 AW/EF 编制",
                counts.mf, counts.mo, counts.lf
            ));
        }
        if stage.aw_units.is_empty() || stage.ef_units.is_empty() {
            return Err(format!(
                "[SLG {SLG_M1_TAG}] {table_name} 的 AW_UNIT({}) / EF_UNIT({}) 为空，无法开战",
                stage.aw_units.len(),
                stage.ef_units.len()
            ));
        }

        // 2) 单位表（`#60` AW / `#61` EF；其它阵营 M1 不使用）
        let mut unit_tables: [Option<UnitIndex>; 2] = [None, None];
        for (slot, label) in [(0usize, "AW"), (1usize, "EF")] {
            let un_name = stage.stage.unit_indices[slot].trim().to_string();
            if un_name.is_empty() || un_name.eq_ignore_ascii_case("NULL") {
                return Err(format!(
                    "[SLG {SLG_M1_TAG}] {table_name} 的 STAGE #{} 单位表名为空（{label}）",
                    60 + slot
                ));
            }
            let bytes = read_table_bytes(&mut read, &un_name)?;
            let parsed = UnitIndex::from_bytes(&bytes).map_err(|e| {
                format!("[SLG {SLG_M1_TAG}] 解析单位表 {un_name}（{label}）失败：{e}")
            })?;
            files_read.push(un_name);
            unit_tables[slot] = Some(parsed);
        }

        // 3) 武器表（`#70` → `Wepon1.idx`，真数据 92 段）
        let weapon_name = stage.stage.weapon_table.trim().to_string();
        if weapon_name.is_empty() || weapon_name.eq_ignore_ascii_case("NULL") {
            return Err(format!(
                "[SLG {SLG_M1_TAG}] {table_name} 的 STAGE #70 武器表名为空"
            ));
        }
        let weapon_bytes = read_table_bytes(&mut read, &weapon_name)?;
        let weapon_table = WeaponTable::parse(&weapon_bytes).map_err(|e| {
            format!("[SLG {SLG_M1_TAG}] 解析武器表 {weapon_name} 失败：{e}")
        })?;
        files_read.push(weapon_name);

        // 3b) M2 第一版：SPAPARAM（0x1002 真实参数；失败非致命 → 退回 M1 占位并记 note）。
        let mut spa_combat: Option<SpaCombatParams> = None;
        match read("SPAPARAM.tbl") {
            Ok(bytes) => match SpaParamTable::parse(&bytes)
                .map_err(|e| format!("{e}"))
                .and_then(|t| SpaCombatParams::from_spaparam(&t))
            {
                Ok(p) => {
                    files_read.push("SPAPARAM.tbl".to_string());
                    spa_combat = Some(p);
                }
                Err(e) => load_notes.push(format!(
                    "SPAPARAM.tbl 读取/解析失败（M2 0x1002 真实切片关闭，其余 M1 占位）：{e}"
                )),
            },
            Err(e) => load_notes.push(format!(
                "SPAPARAM.tbl 读取失败（M2 0x1002 真实切片关闭，其余 M1 占位）：{e}"
            )),
        }

        // 4) 机师表（只用于显示名字；可选，失败不致命）
        let mut pilot_tables: Vec<Option<PilotTable>> = Vec::new();
        for slot in 0..2 {
            let pname = stage.stage.pilot_tables[slot].trim().to_string();
            if pname.is_empty() || pname.eq_ignore_ascii_case("NULL") {
                pilot_tables.push(None);
                continue;
            }
            match read(&pname) {
                Ok(bytes) => match PilotTable::parse(&bytes) {
                    Ok(t) => {
                        files_read.push(pname);
                        pilot_tables.push(Some(t));
                    }
                    Err(e) => {
                        load_notes.push(format!("机师表 {pname} 解析失败（不影响战斗，仅无名显示）：{e}"));
                        pilot_tables.push(None);
                    }
                },
                Err(e) => {
                    load_notes.push(format!("机师表 {pname} 读取失败（不影响战斗，仅无名显示）：{e}"));
                    pilot_tables.push(None);
                }
            }
        }

        // 5) 组单位（先 AW 后 EF，固定顺序 = 每帧更新顺序）
        let mut units: Vec<M1Unit> = Vec::with_capacity(counts.aw + counts.ef);
        let mut unknown_order_texts: Vec<String> = Vec::new();
        for (slot, faction, spawns) in [
            (0usize, Faction::Aw, stage.aw_units.as_slice()),
            (1usize, Faction::Ef, stage.ef_units.as_slice()),
        ] {
            let table = unit_tables[slot]
                .as_ref()
                .expect("单位表在步骤 2 已确保存在");
            for spawn in spawns {
                let def: &UnitDef = table.get(&spawn.unit_type).ok_or_else(|| {
                    format!(
                        "[SLG {SLG_M1_TAG}] {table_name}: {} 的 {} 引用了单位 {}，但单位表里没有该段",
                        faction.as_str(),
                        spawn.unit_id,
                        spawn.unit_type
                    )
                })?;
                let max_hp = def.i32(100).ok_or_else(|| {
                    format!(
                        "[SLG {SLG_M1_TAG}] 单位 {}（{}）缺少 #100（最大 HP）",
                        def.code, def.name
                    )
                })? as i64;
                // docs/174 §2.5：+540 = #107（0 则回退 #100）；#107/#108 在 mp01 的 UN 表里缺键。
                let hp = def
                    .i32(107)
                    .filter(|&v| v > 0)
                    .map(i64::from)
                    .unwrap_or(max_hp);
                let max_fuel = def.i32(102).unwrap_or(0) as i64;
                let fuel = def
                    .i32(108)
                    .filter(|&v| v > 0)
                    .map(i64::from)
                    .unwrap_or(max_fuel);
                let sp = def.i32(109).unwrap_or(0) as i64;
                let command_mask = def.u32(120).unwrap_or(0);
                let initial_order_text = spawn.action.trim().to_string();
                let order = match order_code_from_text(&initial_order_text) {
                    Some(c) => c,
                    None => {
                        // 其它文本当待机并记载（任务书口径）。
                        unknown_order_texts.push(format!(
                            "{}: {:?} → 待机(1)",
                            spawn.unit_id, initial_order_text
                        ));
                        ORDER_IDLE
                    }
                };
                let target_mu = mu_slot(&spawn.target_id);
                let primary_weapon = def
                    .weapons
                    .first()
                    .and_then(|code| weapon_table.get(code))
                    .map(M1Weapon::from_def);
                let shots_to_kill = primary_weapon
                    .as_ref()
                    .map(|w| w.shots_to_kill)
                    .unwrap_or(DEFAULT_SHOTS_TO_KILL);
                let pilot_def = pilot_tables[slot]
                    .as_ref()
                    .and_then(|t| t.get(&spawn.pilot_id));
                let pilot = pilot_def
                    .map(|p| p.name.clone())
                    .unwrap_or_default();
                // M2 第一版：机师原始基础值（#3/#4/#11/#13）+ UN #133 → 真实战斗系数。
                let armor = i64::from(def.i32(133).unwrap_or(0));
                // docs/232：4751E0 的 v53 系数源 `unit+952` ← UN `#134`（原版 atof，float；缺键→0）。
                let t952 = def.f32(134).unwrap_or(0.0);
                let combat = pilot_def
                    .and_then(PilotCombat::from_pilot)
                    .map(|pc| CombatStats::new(&pc, armor, t952));
                units.push(M1Unit {
                    mu_id: spawn.unit_id.clone(),
                    un_type: spawn.unit_type.clone(),
                    name: def.name.clone(),
                    spawn_name: spawn.display_name.clone(),
                    pilot_id: spawn.pilot_id.clone(),
                    pilot,
                    class_code: def.class_code.clone(),
                    role: def.role.clone(),
                    faction,
                    hp,
                    max_hp,
                    fuel,
                    max_fuel,
                    sp,
                    halo_hp: hp,
                    halo_fuel: fuel,
                    halo_sp: sp,
                    alive: hp > 0,
                    chain_kind: 0,
                    order,
                    initial_order_text: initial_order_text.clone(),
                    order_text: initial_order_text,
                    target_mu,
                    cooldown: 0.0,
                    class_row: placeholder_result_row(&spawn.unit_type),
                    command_mask,
                    pos: [spawn.matrix[12], spawn.matrix[13], spawn.matrix[14]],
                    matrix: spawn.matrix,
                    weapons: def.weapons.clone(),
                    primary_weapon,
                    shots_to_kill,
                    shots_fired: 0,
                    hits_taken: 0,
                    combat,
                });
            }
        }

        let initial_timer = stage.stage.param_20 as f32 * 60.0;
        let rules = StageRules::from_table(&stage);
        // docs/269：code 4 的到达几何（STAGE `#82` → hgXX_Y_Z.x）。
        // **只在独立开关打开且 `#211` ON 时读**：默认开关关 → 0111/0121 不读 #82、files_read/日志/哈希逐字不变。
        let arrival_mesh = if M1_ENABLE_ARRIVAL_CODE4 && rules.arrival_win {
            load_arrival_mesh(&stage, &mut read, &mut files_read, &mut load_notes)
        } else {
            None
        };
        let aw_total = units.iter().filter(|u| u.is_aw()).count();
        let ef_total = units.len() - aw_total;
        let mut scene = Self {
            payload,
            table_name,
            stage_title: stage.stage.title.clone(),
            files_read,
            load_notes,
            rules,
            arrival_mesh,
            spa_combat,
            units,
            aw_total,
            ef_total,
            unknown_order_texts,
            timer: initial_timer,
            initial_timer,
            dt_ring: [0.0; DT_RING_LEN],
            dt_ring_idx: 0,
            smooth_dt: 0.0,
            low_dt_flag: false,
            speed_multiplier: 1.0,
            battle_elapsed: 0.0,
            last_code: None,
            win: None,
            code_frame: None,
            finish_elapsed: 0.0,
            outcome: None,
            victory_write: None,
            finished: false,
            outcome_taken: false,
            frame: 0,
            awaiting_order: true,
            shots_fired_aw: 0,
            shots_fired_ef: 0,
            ef_destroyed_by_aw: 0,
            aw_lost: 0,
            log: VecDeque::new(),
            log_seq: 0,
            font_tried: false,
            font_body: None,
            font_title: None,
            texture: None,
            tex_sig: String::new(),
            last_canvas: None,
            real3d: None,
            real3d_tried: false,
            real3d_failed: false,
    fx_draws_seen: 0,
            fx_we200_draws_seen: 0,
            fx_we202_draws_seen: 0,
            fx_we670_draws_seen: 0,
            fx_we202_mesh_draws_seen: 0,
            fx_kill_draws_seen: 0,
            cam2_debug: false,
            hud: None,
            hud_tried: false,
        hud_fade_elapsed_ms: 0.0,
        hud_console_mode: HudConsoleMode::Open,
        hud_rat_elapsed_ms: 0.0,
            cam_drag: None,
            cam_click_suppressed: false,
            mouse_pos: None,
            debug_beam_only: false,
            debug_m2battle: false,
            debug_m2battle_finish_done: false,
            debug_hold_kill_finish: false,
            debug_kill_finish_at: None,
            #[cfg(feature = "debug-tools")]
            debug_m2approach: None,
            #[cfg(feature = "debug-tools")]
            preview_snapshot: None,
            #[cfg(feature = "debug-tools")]
            sfx_events: VecDeque::new(),
            real_judge_time_scale: 1,
            #[cfg(feature = "slg-real")]
            m1_real_au: if matches!(payload, 0x0111 | 0x0121) {
                // docs/257：per-payload 表决定本关的 owner/target（0111=MU101→MU201，0121=MU102→MU209）。
                m1_real_ids_for_payload(payload).and_then(|(owner_id, target_id)| {
                    read_m1_real_au_rows(&mut read, &stage, owner_id, target_id)
                })
            } else {
                // 白名单之外（既不在 M1_SUPPORTED_PAYLOADS 也不在 M1_REAL_PAIRS）**不读**：
                // 保持 `files_read` 与旧基线逐字一致，也不给没取证的关开口子。
                None
            },
            #[cfg(feature = "slg-real")]
            m1_real: None,
            // docs/279：MU100/WE100 第二实例的 au 出生帧（GA001 / ENEMY01）。默认关 → 不读、None。
            #[cfg(feature = "slg-real")]
            m1_real_mu100_au: if enable_mu100 && payload == 0x0111 {
                m1_real_we100_for_payload(payload)
                    .and_then(|(owner_id, target_id)| read_m1_real_au_rows(&mut read, &stage, owner_id, target_id))
            } else {
                None
            },
            #[cfg(feature = "slg-real")]
            m1_real_mu100: None,
            #[cfg(feature = "slg-real")]
            m1_mu100_we100_on: enable_mu100,
            // docs/280：MU102/WE400 第三实例的 au 出生帧（GA004 / ENEMY01）。默认关 → 不读、None。
            #[cfg(feature = "slg-real")]
            m1_real_mu102_au: if enable_mu102 && payload == 0x0111 {
                m1_real_we400_for_payload(payload)
                    .and_then(|(owner_id, target_id)| read_m1_real_au_rows(&mut read, &stage, owner_id, target_id))
            } else {
                None
            },
            #[cfg(feature = "slg-real")]
            m1_real_mu102: None,
            #[cfg(feature = "slg-real")]
            m1_mu102_we400_on: enable_mu102,
            // docs/281：MU103/WE810 第四实例的 au 出生帧（FRIENDLY01 / ENEMY01）。默认关 → 不读、None。
            #[cfg(feature = "slg-real")]
            m1_real_mu103_au: if enable_mu103 && payload == 0x0111 {
                m1_real_we810_for_payload(payload)
                    .and_then(|(owner_id, target_id)| read_m1_real_au_rows(&mut read, &stage, owner_id, target_id))
            } else {
                None
            },
            #[cfg(feature = "slg-real")]
            m1_real_mu103: None,
            #[cfg(feature = "slg-real")]
            m1_mu103_we810_on: enable_mu103,
            // docs/282/283：WE821 家族（MU104=第五实例 FRIENDLY02、MU105=第六实例 FRIENDLY03）各自的
            // au 出生帧（目标都是 ENEMY01）。默认关 → 不读、空表。
            #[cfg(feature = "slg-real")]
            m1_real_we821_au: if enable_mu104 && payload == 0x0111 {
                m1_real_we821_pairs_for_payload(payload)
                    .into_iter()
                    .filter_map(|(owner_id, target_id)| {
                        read_m1_real_au_rows(&mut read, &stage, owner_id, target_id)
                            .map(|(owner_rows, target_rows)| (owner_id, target_id, owner_rows, target_rows))
                    })
                    .collect()
            } else {
                Vec::new()
            },
            #[cfg(feature = "slg-real")]
            m1_real_we821: Vec::new(),
            #[cfg(feature = "slg-real")]
            m1_mu104_we821_on: enable_mu104,
            // docs/285/287（Round131/133）：EF 攻击者表各行的 au 出生帧
            // （MU202=ENEMY02→MU100=GA001；MU206=ENEMY06→MU102=GA004）。
            // 默认关 → 不读、空表（files_read 不变）。
            #[cfg(feature = "slg-real")]
            m1_real_ef_au: if enable_mu202 && payload == 0x0111 {
                m1_real_ef_attackers_for_payload(payload)
                    .into_iter()
                    .filter_map(|(owner_id, target_id)| {
                        read_m1_real_au_rows_any(&mut read, &stage, owner_id, target_id)
                            .map(|(owner_rows, target_rows)| {
                                (owner_id, target_id, owner_rows, target_rows)
                            })
                    })
                    .collect()
            } else {
                Vec::new()
            },
            #[cfg(feature = "slg-real")]
            m1_real_ef: Vec::new(),
            #[cfg(feature = "slg-real")]
            m1_mu202_move_on: enable_mu202,
            // docs/286：编译期常量 false（生产恒关）；测试夹具用 force_m1_mu202_fire_for_test 打开。
            #[cfg(feature = "slg-real")]
            m1_mu202_fire_on: M1_ENABLE_MU202_FIRE,
            #[cfg(feature = "slg-real")]
            m1_real_off: false,
            hud_hp_probe: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu100_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu102_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu103_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu104_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu105_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu202_only_fixture: false,
            #[cfg(all(feature = "slg-real", test))]
            m1_mu206_only_fixture: false,
        };
        let (aw_alive, ef_alive) = scene.living();
        let init = format!(
            "[{SLG_M1_TAG}] 载入 {} ({})：AW {} 存活 / {} 初始，EF {} 存活 / {} 初始；\
             计时 {:.0}s（#20={}×60）；#26={}；规则 {}",
            scene.table_name,
            scene.stage_title,
            aw_alive,
            scene.aw_total,
            ef_alive,
            scene.ef_total,
            scene.initial_timer,
            stage.stage.param_20,
            if scene.rules.result_route_on { "ON→Result" } else { "OFF→Advance" },
            scene.rules.describe()
        );
        scene.push_log(init.clone());
        let notes = scene.load_notes.clone();
        for note in &notes {
            scene.push_log(format!("[{SLG_M1_TAG}] {note}"));
        }
        let unknown_orders = scene.unknown_order_texts.join("; ");
        if !unknown_orders.is_empty() {
            scene.push_log(format!(
                "[{SLG_M1_TAG}] 未知 #111 文本按待机处理：{}",
                unknown_orders
            ));
        }
        println!("[SLG] {init}");
        Ok(scene)
    }

    // =====================================================================
    // 步进（docs/174 §3.1/§7.5）
    // =====================================================================

    /// 推进一帧。`dt` = 真实帧间隔（秒）。
    ///
    /// 顺序照 `sub_42E920` 的 M1 子集：
    /// 1. 采样 `dt × 倍速` 入 16 槽环 → `v184 = Σring × 0.0625`（**先平均**）→ `>=0.16 → 0.16`；
    /// 2. 战斗未判定时：单位更新（占位开火）→ 计时 `-= v184`（夹 `[0,5999]`）→ 胜负判定；
    /// 3. 已判定后：`finish += v184`，`> 0.6` 形成 outcome（只形成一次）。
    pub fn tick(&mut self, dt: f32) {
        // docs/195：真实 HUD `pgcbase`/`pgcbt01` 开场淡入（SetEffect(1,200ms)）。
        // 原版 `CGTexObj` 每 tick `elapsed += min(dt_ms,17)`；淡入只依赖渲染时钟，
        // 不受 M1「等待指令冻结」(awaiting_order) 影响，所以放在冻结 return 之前推进。
        if self.hud_fade_elapsed_ms < HUD_FADE_DURATION_MS {
            let ms = if dt.is_finite() && dt > 0.0 {
                (dt * 1000.0).min(17.0)
            } else {
                0.0
            };
            self.hud_fade_elapsed_ms = (self.hud_fade_elapsed_ms + ms).min(HUD_FADE_DURATION_MS);
        }
        // docs/204：控制台折叠/展开计时只依赖帧时钟（同 HUD 淡入，等待指令冻结期间也推进）。
        self.advance_hud_console(dt);
        // docs/208：HUD `.rat`（pgured/pgumax）时间轴时钟：按 raw dt 累计毫秒（不随等待冻结停）。
        if dt.is_finite() && dt > 0.0 {
            self.hud_rat_elapsed_ms += dt * 1000.0;
        }
        // docs/241（仅 debug-tools）：玩家真实战斗预览的独立状态。preview=true 时：
        // ① MU201 击毁 + 爆炸演出 3.0s 后 `preview_finished` → 冻结结束帧等玩家返回/退出；
        // ② 战斗计时照走（step_units 内的真实移动/实弹/爆炸依赖 battle_elapsed），但**不**
        //    扣 M1 900s 计时、**不**走 M1 judge/finalize → 永不产生 last_code/outcome/GameOver。
        // 默认局与旧调试路线（preview=false）走下面原有分支，逐字不变。
        // docs/251：`m2realjudge`（`real_judge=true`）**不**在这两条门控里 —— 它要的正是“真实战斗照跑，
        // 但 judge 不冻结”。`preview_active` 只表示“冻结 M1 的 preview 语义”，与“预览皮肤”无关。
        #[cfg(feature = "debug-tools")]
        let preview_done = self
            .debug_m2approach
            .as_ref()
            .is_some_and(|d| d.preview && !d.real_judge && d.preview_finished);
        #[cfg(not(feature = "debug-tools"))]
        let preview_done = false;
        if preview_done {
            return;
        }
        // **M1 开发占位（真机反馈修正，docs/177 §4.6）**：等玩家第一条指令期间完全冻结：
        // 不采样 dt、不推进单位/计时/收尾、frame 保持 0（`busy()` 仍为 true，宿主的帧循环
        // 与 `sprites()` 照常运行以显示等待提示）。收到指令后下面才开始原有步进。
        if self.awaiting_order {
            return;
        }
        // docs/251：`--time-scale N` = 本帧跑 N 个**独立子步**（每一子步仍是一帧的正常量化：
        // frame +=1、dt 环采样、0.16 钳位、judge/收尾各一次）。N 恒 1（默认/所有旧路线）→
        // 下面就是原来那一帧的全部逻辑，逐位不变。子步中途已形成 outcome（`!busy()`）→
        // 立即收手（原版一帧只走一次状态机，这里只为压缩渲染帧数，不额外推进已结束的战局）。
        for _ in 0..self.effective_time_scale() {
            self.step_once(dt);
            if self.finished {
                break;
            }
        }
    }

    /// 一帧（一个 1/60 s 量化的状态机步）。`tick()` 默认只调一次；`m2realjudge` 的
    /// `--time-scale N` 会在同一渲染帧里连调 N 次（每步的 `dt` 不变）。
    fn step_once(&mut self, dt: f32) {
        // docs/251：preview 冻结门控（real_judge 例外）。放在子步内是因为 `--time-scale` 的
        // 子步之间状态可能变化（如 preview_finished 被置位）；N=1 时与放在外层完全等价。
        #[cfg(feature = "debug-tools")]
        let preview_active = self
            .debug_m2approach
            .as_ref()
            .is_some_and(|d| d.preview && !d.real_judge);
        #[cfg(not(feature = "debug-tools"))]
        let preview_active = false;
        self.frame = self.frame.wrapping_add(1);

        // 原版 slg::Update 在进 sub_42E920 之前乘倍速（10×/0.1×）；M1 恒 1.0，不接按键。
        // docs/251：`--time-scale N` **不**改这里 —— 它是“每帧跑 N 个 1/60 s 子步”（见 `tick`），
        // 所以每一子步的 dt 仍是原值（16 帧环/0.16 钳位/冷却/积分逐子步与 1× 一致）。
        let raw = if dt.is_finite() && dt > 0.0 {
            dt * self.speed_multiplier
        } else {
            0.0
        };

        // step 1：16 槽采样环（ctx+2264 / ctx+2328）。
        self.dt_ring[self.dt_ring_idx] = raw;
        self.dt_ring_idx = (self.dt_ring_idx + 1) % DT_RING_LEN;
        // step 2：固定 16 槽求平均（不是只除已填槽）→ 记录 <0.1 标志 → 上限钳位。
        let mut v = self.dt_ring.iter().sum::<f32>() * 0.0625;
        self.low_dt_flag = v < DT_LOW_FLAG_THRESHOLD;
        if v >= DT_CLAMP_SECONDS {
            v = DT_CLAMP_SECONDS;
        }
        self.smooth_dt = v;

        if self.finished {
            return;
        }

        // step 3-7：只有还没判定时才推进单位与计时。
        if self.last_code.is_none() {
            self.battle_elapsed += v;
            self.step_units(v);
            // docs/241：preview 时冻结 M1 计时并跳过 M1 judge（预览不结算原版胜负、不会 900s 超时判负）。
            if !preview_active {
            // `if (!ctx+8856) ctx+64 -= v184`；`<0→0; >5999→5999`。
            self.timer = (self.timer - v).clamp(0.0, TIMER_MAX_SECONDS);
            if let Some(code) = self.judge() {
                self.last_code = Some(code);
                self.win = Some(code <= 5);
                self.code_frame = Some(self.frame);
                self.finish_elapsed = 0.0;
                if code == 5 || code == 6 {
                    self.timer = 0.0;
                }
                let why = match code {
                    1 => "全歼敌军舰队（#200，敌方存活数 == 0）",
                    5 => "时间到且 #210=ON",
                    6 => "时间耗尽（#220=ON，ctx+64 <= 0.0001）",
                    7 => "保护单位全灭（#222..#229 & #221=AND，按原版 v180 公式）",
                    _ => "扩展条件（M1 未启用）",
                };
                let line = format!(
                    "[{SLG_M1_TAG}] 判定 code={code} {} @t={:.2}s frame={} 计时剩 {:.3}s",
                    if code <= 5 { "胜" } else { "负" },
                    self.battle_elapsed,
                    self.frame,
                    self.timer
                );
                self.push_log(line);
                self.push_log(format!("[{SLG_M1_TAG}] 判定依据：{why}；进入 0.6s 收尾（ctx+428 += v184）"));
                println!(
                    "[SLG] [{SLG_M1_TAG}] {} 判定 code={code}（{why}）@t={:.2}s frame={} → 0.6s 收尾",
                    self.table_name, self.battle_elapsed, self.frame
                );
            }
            }
        }

        // step 8：ctx+428 += v184；>0.6f → 形成结果（原版紧接着 sub_42E020(1)）。
        if self.last_code.is_some() && !preview_active {
            self.finish_elapsed += v;
            if self.finish_elapsed > FINISH_WAIT_SECONDS {
                self.finalize();
            }
        }
    }

    /// 单位更新（**M1 占位**）：只有 `order == 攻击(3)` 且存活的单位参与；
    /// 目标死/无 → 自动改打最近存活敌人；冷却到 → 打一发：
    /// - 命中 = 100%（无随机）；
    /// - 伤害 = `ceil(target.max_hp / attacker.shots_to_kill)`（整数，至少 1）；
    /// - 冷却 `+= 0.5s`（固定占位间隔）。
    /// 按 units 顺序（先 AW 后 EF）逐个处理，同帧内先手击毁对后手立即可见。
    fn step_units(&mut self, dt: f32) {
        // docs/205：HUD 光环条回落（sub_46FBC0/unit update L88013-88041）：
        // 若 +844/+848/+852 > 当前 +540/+548/+556，按 (diff*dt*4) 取整衰减（0 时至少 1）。
        let decay = |halo: &mut i64, cur: i64| {
            if *halo > cur {
                let mut d = ((*halo - cur) as f64 * f64::from(dt) * 4.0) as i64;
                if d == 0 {
                    d = 1;
                }
                *halo -= d;
            }
        };
        for u in self.units.iter_mut() {
            decay(&mut u.halo_hp, u.hp);
            decay(&mut u.halo_fuel, u.fuel);
            decay(&mut u.halo_sp, u.sp);
        }
        // docs/254（`slg-real`，仅默认可玩流程）：MU101→MU201 的真实接近步。
        // **必须在下面的占位循环（含 `step_beam_unit`）之前**：真实 0x1002 的距离门
        // `Q+316 < d < Q+312` 读的是 `M1Unit.pos`，不先推进位置就永远读不到变化。
        // `--cam-script`/预览/演示夹具路线里本函数立即返回（`m1_real_route()`），逐字节不变。
        #[cfg(feature = "slg-real")]
        self.m1_real_approach_step(dt);
        // docs/279（`slg-real`）：MU100/WE100 第二实例（默认关的新开关；关 → 空操作）。
        // 放在 MU101 主实例之后：同一 tick 内 MU101 先动/先结算，MU100 再动；共享的只有
        // `units[MU201].hp` 这一份账（先手死亡对后手立即可见，与占位循环同序）。
        #[cfg(feature = "slg-real")]
        self.m1_real_mu100_step(dt);
        // docs/280（`slg-real`）：MU102/WE400 第三实例（默认关的新开关；关 → 空操作）。
        // 排在 MU101、MU100 之后：顺序固定 MU101 → MU100 → MU102。
        #[cfg(feature = "slg-real")]
        self.m1_real_mu102_step(dt);
        // docs/281（`slg-real`）：MU103/WE810 第四实例（默认关的新开关；关 → 空操作）。
        // 排在最后：顺序固定 MU101 → MU100 → MU102 → MU103。
        #[cfg(feature = "slg-real")]
        self.m1_real_mu103_step(dt);
        // docs/282/283（`slg-real`）：WE821 家族（MU104 第五实例、MU105 第六实例，共享默认关开关；
        // 关 → 空操作）。排在最后：顺序固定 MU101 → MU100 → MU102 → MU103 → MU104 → MU105。
        #[cfg(feature = "slg-real")]
        self.m1_real_we821_step(dt);
        // docs/285/287（Round131/133，`slg-real`）：EF 攻击者表（MU202→MU100、MU206→MU102）的
        // **per-owner** 机动/火控实例（共享默认关开关；关 → 空操作）。排在所有 AW 实例之后。
        #[cfg(feature = "slg-real")]
        self.m1_real_ef_attackers_step(dt);
        // docs/227（仅 debug-tools）：`--cam-script m2approach` 的单舰真实移动子集接管本局单位更新：
        // 只推进 MU101 的 489E50 任务 + 47DBB0/E0B0/E170 + 47EAA0→455C20 普通分支；其余单位保持静止，
        // 不走 M1 占位开火/伤害。默认局/其它脚本该字段恒 None → 下面的旧 M1 占位逻辑逐字不变。
        #[cfg(feature = "debug-tools")]
        if self.debug_m2approach.is_some() {
            self.debug_m2approach_step(dt);
            // docs/251（**仅 `--cam-script m2realjudge`**）：真实子集只结算 MU101/MU201 这一对；
            // 其余 17 个单位仍要按 M1 占位互打（否则 12 个 EF 永不死 → code 1 永远不可达，
            // docs/250 §5.2）。所以本路线**不**在这里 return，继续走下面的占位循环，
            // 但循环/选敌都避开这一对（`real_judge_pair`）。其它路线（preview/m2approach/
            // m2gunfight/m2heavy/m2efduel）`real_judge=false` → 仍然立刻 return，逐字不变。
            if !self.debug_m2approach.as_ref().is_some_and(|d| d.real_judge) {
                return;
            }
        }
        // docs/251（**仅** `m2realjudge`）：这一对的 HP 只由 `debug_m2approach` 的真实武器链
        // 结算，占位既不当攻击者也不当目标。其它路线恒 None → 逐字节不变。
        let rj_pair = self.real_judge_pair();
        // docs/254（**仅**默认可玩流程）：同样是 MU101→MU201 这一对，但驱动者是**未门控的**
        // `step_beam_unit`（真实 0x1002 槽 0），不是 debug 武器链。两者互斥（路线也互斥）。
        #[cfg(feature = "slg-real")]
        let m1_pair = self.m1_real_active_pair();
        // docs/279（默认关的新开关）：MU100 第二实例的真实 owner —— 占位不得再当攻击者
        // （它已由 `m1_real_mu100_step` 的真实 489E50/WE100 接管）。默认关 → None。
        #[cfg(feature = "slg-real")]
        let m1_we100_owner = self.m1_real_mu100_owner_idx();
        // docs/280（默认关的新开关）：MU102 第三实例的真实 owner —— 占位不得再当攻击者。
        #[cfg(feature = "slg-real")]
        let m1_we400_owner = self.m1_real_mu102_owner_idx();
        // docs/281（默认关的新开关）：MU103 第四实例的真实 owner —— 占位不得再当攻击者。
        #[cfg(feature = "slg-real")]
        let m1_we810_owner = self.m1_real_mu103_owner_idx();
        // docs/282/283（默认关的共享开关）：WE821 家族（MU104/MU105）已真实的 owner —— 占位不得再当攻击者。
        #[cfg(feature = "slg-real")]
        let m1_we821_owners = self.m1_real_we821_owner_idxs();
        // docs/285/287（默认关的新开关）：EF 攻击者表里已真实建态的 owner（MU202/MU206）——
        // 占位不得再当攻击者（由它接管的只有位移/真实 WE670，不允许占位替它开火/结算伤害）。
        #[cfg(feature = "slg-real")]
        let m1_ef_move_owners = self.m1_real_ef_owner_idxs();
        // docs/252（**仅 `--cam-script m2realjudgeloss`**，显式调试压制）：`n = 0` → 下面整段占位
        // （选敌 / 冷却 / 占位伤害 `ceil(max_hp/shots_to_kill)` / 击毁计数）一行都不跑 ⇒ 双方占位伤害
        // 恒 0，只留 MU101↔MU201 的真实子集。其它路线该标志恒 false → `n = units.len()`，逐字节不变。
        let n = if self.placeholder_damage_suppressed() {
            0
        } else {
            self.units.len()
        };
        for i in 0..n {
            if !self.units[i].alive || self.units[i].order != ORDER_ATTACK {
                continue;
            }
            // docs/251：这一对的 HP 只由真实子集结算 → 占位不得当攻击者（也不得被选成目标）。
            if rj_pair.is_some_and(|(o, t)| i == o || i == t) {
                continue;
            }
            // docs/279：MU100 第二实例的 owner 已真实化 → 占位不得对它结算（也不当攻击者）。
            #[cfg(feature = "slg-real")]
            if m1_we100_owner == Some(i) {
                continue;
            }
            // docs/280：MU102 第三实例的 owner 已真实化 → 占位不得对它结算（也不当攻击者）。
            #[cfg(feature = "slg-real")]
            if m1_we400_owner == Some(i) {
                continue;
            }
            // docs/281：MU103 第四实例的 owner 已真实化 → 占位不得对它结算（也不当攻击者）。
            #[cfg(feature = "slg-real")]
            if m1_we810_owner == Some(i) {
                continue;
            }
            // docs/282/283：WE821 家族（MU104 第五实例 / MU105 第六实例）的 owner 已真实化
            // → 占位不得对它结算（也不当攻击者）。
            #[cfg(feature = "slg-real")]
            if m1_we821_owners.contains(&i) {
                continue;
            }
            // docs/285/287：EF 机动实例的 owner 已真实化 → 占位不得对它结算（也不当攻击者）。
            #[cfg(feature = "slg-real")]
            if m1_ef_move_owners.contains(&i) {
                continue;
            }
            // docs/254（默认可玩流程的唯一真实对）：
            // * 目标 MU201：不当占位攻击者（它本就该待机；显式挡住更安全）；
            // * 所有者 MU101：**必须**在这里显式调 `step_beam_unit` —— 上面把它从占位里排除后，
            //   循环里就没有别的入口会驱动它了。距离门不满足时它也 `return true`
            //   （= 由真实规则接管、本帧不开火，与 docs/253 §2 的「默认局 MU101 零输出」同行为），
            //   区别只是现在它会真的飞过去，直到进 (1000,4000) 才开火。
            #[cfg(feature = "slg-real")]
            if let Some((o, t)) = m1_pair {
                if i == t {
                    continue;
                }
                if i == o {
                    self.step_beam_unit(i, t, dt);
                    continue;
                }
            }
            // 1) 目标：仍存活则沿用；否则重选最近存活敌人（占位规则）。
            let target_idx = match self.units[i].target_mu.clone() {
                Some(ref id) => match self.units.iter().position(|u| u.alive && u.mu_id == *id) {
                    Some(t) => t,
                    None => match self.nearest_living_enemy(i) {
                        Some(t) => {
                            self.units[i].target_mu = Some(self.units[t].mu_id.clone());
                            t
                        }
                        None => continue,
                    },
                },
                None => match self.nearest_living_enemy(i) {
                    Some(t) => {
                        self.units[i].target_mu = Some(self.units[t].mu_id.clone());
                        t
                    }
                    None => continue,
                },
            };
            // docs/251（仅 `m2realjudge`）：既有 `target_mu` 可能还指着 MU101/MU201（开局 `#111`
            // 或全军攻击的默认分配）——本路线这两个单位的 HP 只由真实子集结算，占位不得打。
            // docs/254：默认可玩流程同理（`m1_pair`）——**这一步是必须的**：全军攻击默认把
            // 6 艘 AW 全指向最近的 MU201，若不在这里改派，5 艘 AW 的占位伤害会在第 1 帧就把
            // MU201 打死（34500 > 30000），MU101 的飞行就没有意义了。
            let avoid = rj_pair.or({
                #[cfg(feature = "slg-real")]
                {
                    m1_pair
                }
                #[cfg(not(feature = "slg-real"))]
                {
                    None
                }
            });
            let target_idx = match avoid {
                Some((o, t)) if target_idx == o || target_idx == t => {
                    match self.nearest_living_enemy(i) {
                        Some(n) => {
                            self.units[i].target_mu = Some(self.units[n].mu_id.clone());
                            n
                        }
                        None => {
                            self.units[i].target_mu = None;
                            continue;
                        }
                    }
                }
                _ => target_idx,
            };
            // 2) M2 第一版：0x1002 光束真实切片（docs/191）。返回 true = 本帧已由真实规则接管。
            if self.step_beam_unit(i, target_idx, dt) {
                continue;
            }
            // 3) 占位冷却。
            self.units[i].cooldown -= dt;
            if self.units[i].cooldown > 0.0 {
                continue;
            }
            self.units[i].cooldown += M1_FIRE_INTERVAL_SECONDS;
            // 3) 占位伤害：ceil(max_hp / 击破所需发数)，整数运算。
            let shots = self.units[i].shots_to_kill.max(1) as i64;
            let target_max_hp = self.units[target_idx].max_hp.max(1);
            let dmg = ((target_max_hp + shots - 1) / shots).max(1);
            self.units[i].shots_fired += 1;
            let attacker_aw = self.units[i].is_aw();
            if attacker_aw {
                self.shots_fired_aw += 1;
            } else {
                self.shots_fired_ef += 1;
            }
            self.units[target_idx].hp = (self.units[target_idx].hp - dmg).max(0);
            self.units[target_idx].hits_taken += 1;
            let killed = self.units[target_idx].hp <= 0;
            let attacker_mu = self.units[i].mu_id.clone();
            let attacker_wpn = self
                .units[i]
                .primary_weapon
                .as_ref()
                .map(|w| w.code.clone())
                .unwrap_or_else(|| "∅".to_string());
            let target_mu = self.units[target_idx].mu_id.clone();
            let target_aw = self.units[target_idx].is_aw();
            if killed {
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if attacker_aw && !target_aw {
                    self.ef_destroyed_by_aw += 1;
                } else if !attacker_aw && target_aw {
                    self.aw_lost += 1;
                }
                let target_name = self.units[target_idx].name.clone();
                let line = format!(
                    "[M1占位 t={:.2}s] {}({}) 击毁 {}「{}」 伤害 {}（ceil({}/{})）",
                    self.battle_elapsed,
                    attacker_mu,
                    attacker_wpn,
                    target_mu,
                    target_name,
                    dmg,
                    target_max_hp,
                    shots
                );
                self.push_log(line);
            }
        }
        // docs/222（仅 debug-tools）：m2battle 六舰两槽真实结算完毕且战斗时钟到点后，执行一次性
        // 收尾夹具（让既有 M1 占位/判定把战局自然带到 code 7 → GameOver）。默认/其它脚本不触发。
        #[cfg(feature = "debug-tools")]
        self.debug_m2battle_step_finish();
        // docs/226（仅 debug-tools）：m2watch 延后收尾夹具到点后压 HP（在单位更新后、judge 前）。
        #[cfg(feature = "debug-tools")]
        self.debug_m2watch_step_finish();
    }

    // =====================================================================
    // docs/254（`slg-real`）：默认可玩流程的 MU101→MU201 真实接近步
    // =====================================================================

    /// docs/254 + docs/257：本局是否启用**默认可玩流程的真实对**（不是任何 debug 演示夹具 /
    /// `--cam-script` 沙箱路线，且 payload 在 [`M1_REAL_PAIRS`] 表内）。
    ///
    /// 让路的理由各不相同但都必需：`debug_m2approach` 覆盖 m2approach/m2gunfight/m2heavy/
    /// m2key 预览/m2efduel/m2realjudge/m2realjudgeloss（它们各自接管 MU101 的位置/HP）；
    /// `beamtest`/`m2watch` 走 `debug_beam_only` + `debug_hold_kill_finish`；`m2battle` 走
    /// `debug_m2battle`。这些都**不是**默认可玩流程，本接近步一行都不许动它们。
    ///
    /// **per-payload 表**（docs/257）：[`M1_REAL_PAIRS`] 目前有两条：
    /// * `0x0111` → MU101(UN1002)→MU201(UN2107, HP30000)：docs/254 已端到端取证；
    /// * `0x0121` → MU102(UN1002)→MU209(UN2110, HP10000)：docs/257 已端到端取证
    ///   （`0x0121` 的 MU101 是 UN1001「幸运星」，不是 0x1002 类，不能当 owner；
    ///   docs/256 的失败尝试就是把 MU101 当成了 owner）。
    /// 表外 payload → `false`（不读 au、不建接近态、不钉目标）。
    #[cfg(feature = "slg-real")]
    fn m1_real_payload(&self) -> bool {
        debug_assert_eq!(
            matches!(self.payload, 0x0111 | 0x0121),
            self.m1_real_pair().is_some(),
            "白名单与 M1_REAL_PAIRS 表必须同口径"
        );
        matches!(self.payload, 0x0111 | 0x0121)
    }

    /// docs/257：本关真实对的 `(owner_id, target_id)` —— **per-payload 表查表**
    /// （[`M1_REAL_PAIRS`]；表外 → `None`）。这是默认可玩流程真实对 owner/target 的
    /// 唯一来源（docs/254 的全局常量 `M1_REAL_OWNER`/`M1_REAL_TARGET` 已删除）。
    #[cfg(feature = "slg-real")]
    fn m1_real_pair(&self) -> Option<(&'static str, &'static str)> {
        m1_real_ids_for_payload(self.payload)
    }

    #[cfg(feature = "slg-real")]
    fn m1_real_route(&self) -> bool {
        if self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if !self.m1_real_payload() {
            return false;
        }
        // **必须已经真的下了攻击令**：真实接近步是「全军攻击」的后果，不是自动战斗。
        // 玩家按 Esc（不下令开打）时本步一行都不该跑 —— 那一局的占位平衡与 docs/253 之前
        // 逐字节一致（`no_attack_flagship_dies_or_timeout_gives_gameover` 就是这条护栏）。
        let Some((owner_id, _target_id)) = self.m1_real_pair() else {
            return false;
        };
        let Some(owner) = self.units.iter().find(|u| u.mu_id == owner_id) else {
            return false;
        };
        if owner.order != ORDER_ATTACK {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/254 + docs/257：默认局已接通真实对的 `(owner_idx, target_idx)` 下标（未启用 → `None`）。
    /// 具体是哪两个 unit_id 由 [`Self::m1_real_pair`]（per-payload 表）决定。
    #[cfg(feature = "slg-real")]
    fn m1_real_active_pair(&self) -> Option<(usize, usize)> {
        self.m1_real.as_ref().map(|s| (s.owner_idx, s.target_idx))
    }

    /// docs/251 + docs/254：M1 占位必须**回避**的单位下标 `(owner, target)`。
    /// `m2realjudge` 的真实对优先（逐字不变）；否则用默认可玩流程的真实对（未启用 → `None`）。
    fn placeholder_pair(&self) -> Option<(usize, usize)> {
        if let Some(p) = self.real_judge_pair() {
            return Some(p);
        }
        #[cfg(feature = "slg-real")]
        {
            return self.m1_real_active_pair();
        }
        #[cfg(not(feature = "slg-real"))]
        {
            None
        }
    }

    /// docs/254（`slg-real`）：真实 0x1002 的距离门 —— **唯一判据来源**是
    /// `CombatStats::in_beam_range`（`step_beam_unit` 自己用的那个谓词：
    /// `Q+316 < d < Q+312`，真值 (1000, 4000) 来自真实 `SPAPARAM` `#211`/`#210`）。
    /// 这里不另立阈值、不猜数字。
    #[cfg(feature = "slg-real")]
    fn m1_real_beam_gate(&self, owner_idx: usize, dist: f32) -> bool {
        match (self.units[owner_idx].combat.as_ref(), self.spa_combat.as_ref()) {
            (Some(stats), Some(params)) => stats.in_beam_range(dist, params),
            _ => false,
        }
    }

    /// docs/254 + docs/257（`slg-real`）：一次性建立默认可玩流程本关真实对
    /// （per-payload 表：[`M1_REAL_PAIRS`]）的真实接近态。
    ///
    /// 条件：默认可玩流程 + au 帧出生真值可用 + 两只单位都存活。任一不满足 → **静默** `false`
    /// （默认局在没有 3D/资产的情况下照旧纯 M1 占位，不打印、不 panic）。
    /// 成功时做两件**只做一次**的事：
    /// ① `M1Unit.pos/matrix` 同步到 au 出生真值（两套坐标的桥，docs/253 §3-2）；
    /// ② 打一行事件级日志（两舰真实坐标 + 初始距离 + 「占位让位」口径）。
    #[cfg(feature = "slg-real")]
    fn m1_real_approach_init(&mut self) -> bool {
        if self.m1_real.is_some() {
            return true;
        }
        if !self.m1_real_route() {
            return false;
        }
        let Some((owner_id, target_id)) = self.m1_real_pair() else {
            return false;
        };
        let Some((owner_rows, target_rows)) = self.m1_real_au else {
            return false;
        };
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        let unit = super::r#move::MotionUnitState::un1002_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let dx = target_pos[0] - unit.pos[0];
        let dy = target_pos[1] - unit.pos[1];
        let dz = target_pos[2] - unit.pos[2];
        let initial_dist = (dx * dx + dy * dy + dz * dz).sqrt();
        // ---- 坐标桥（只做一次，与 docs/227 setup 的写法同一套）----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        let (min_r, max_r) = self
            .spa_combat
            .as_ref()
            .map(|p| (p.min_range, p.max_range))
            .unwrap_or((f64::NAN, f64::NAN));
        let line = format!(
            "[SLG-REAL] 默认可玩流程真实对已接通：{owner}→{tgt}（当前**唯一**接通的一对；其余 {rest} 个单位仍是 M1 占位）。\
             坐标桥（docs/253 §3-2，只在默认局首帧做一次）：{owner} au=({ox:.0},{oy:.0},{oz:.0}) / \
             {tgt} au=({tx:.0},{ty:.0},{tz:.0})，初始距离 {initial_dist:.1}；\
             真实 0x1002 距离门 = ({min_r:.0}, {max_r:.0})（SPAPARAM #211/#210，step_beam_unit 同一谓词）；\
             占位已让位：这一对的 HP 只由真实规则结算，**{tgt} 只能被真实 0x1002 击杀**（若真实光束不开火它会一直活着）；\
             接近用真实 489E50/47DBB0/47EAA0 子集（docs/227），不碰相机、无逐帧日志",
            owner = owner_id,
            tgt = target_id,
            // docs/257：从硬编码的 17 改成按本关实际单位数计算（0111: 19-2=17 逐字不变；0121: 21-2=19）。
            rest = self.units.len().saturating_sub(2),
            ox = unit.pos[0],
            oy = unit.pos[1],
            oz = unit.pos[2],
            tx = target_pos[0],
            ty = target_pos[1],
            tz = target_pos[2],
        );
        println!("[SLG] {line}");
        self.push_log(line);
        // docs/258：**MU201 槽0 WE670 还击 MU101** 在默认局建态（只在 `M1_REAL_WE670_PAIRS`
        // 表内的 payload 才建，目前仅 0x0111；同 preview 走同一个 build 函数、同一套真值）。
        // 失败**静默**降级为 docs/254 的单方面开火（只记一条事件级日志），绝不压任何数值。
        #[cfg(feature = "slg-real")]
        let ef_return_fire = if self.hud_hp_probe {
            // docs/258：HUD 三态探针（人工 HP）豁免 WE670 还击 —— 探针不是真实战斗场景。
            None
        } else {
            match m1_real_we670_for_payload(self.payload) {
            Some((shooter_id, mover_id)) => {
                debug_assert_eq!(target_id, shooter_id, "WE670 表 shooter 必须等于真实对 target");
                debug_assert_eq!(owner_id, mover_id, "WE670 表 mover 必须等于真实对 owner");
                self.m1_real_build_ef_return_fire(owner_idx, target_idx, shooter_id, mover_id)
            }
            None => None,
            }
        };
        // docs/265：**MU101 槽0 WE200 + 槽3 WE202** 在默认局建态（只在 `M1_REAL_AW_WEAPONS` 表内的
        // payload 才建，目前仅 0x0111；与 preview 走同一个 `m2approach_build_weapon`、同一套真值）。
        // HUD 三态探针（人工注入 MU101 HP 的渲染夹具）同样豁免这两门武器 —— 与 WE670 的探针豁免同口径，
        // 只影响 `--cam-script hpstates/hpstateshover`，正常游玩一行不变。失败静默降级（只记一条日志）。
        #[cfg(feature = "slg-real")]
        let aw_weapon = if self.hud_hp_probe {
            None
        } else {
            match m1_real_aw_weapons_for_payload(self.payload) {
                Some((aw_id, tgt_id)) => {
                    debug_assert_eq!(owner_id, aw_id, "WE200/WE202 表 owner 必须等于真实对 owner");
                    debug_assert_eq!(target_id, tgt_id, "WE200/WE202 表 target 必须等于真实对 target");
                    self.m1_real_build_aw_weapons(owner_idx, target_idx, aw_id, tgt_id)
                }
                None => None,
            }
        };
        self.m1_real = Some(M1RealApproach {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            #[cfg(feature = "slg-real")]
            ef_return_fire,
            #[cfg(feature = "slg-real")]
            aw_weapon,
            #[cfg(feature = "slg-real")]
            aw_state: 0,
        });
        true
    }

    /// docs/258（`debug-tools`，仅默认可玩流程真实对 + [`M1_REAL_WE670_PAIRS`] 表内 payload）：
    /// 为 MU201 槽0 WE670 还击建运行态。
    ///
    /// 走与 preview **完全相同**的 [`m2approach_build_ef_return_fire`]（同一份真实资产解析、
    /// 同一套系数、同一个 `345/发`）—— 这里只负责取参数。任一前置不可用 → `None`（降级）。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_ef_return_fire(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        shooter_id: &str,
        mover_id: &str,
    ) -> Option<EfReturnFire> {
        let owner_sphere = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(mover_id));
        let Some(os) = owner_sphere else {
            let line = format!(
                "[SLG-WE670] 未启用（默认局）：取不到 {mover_id} 真实模型包围球 → {shooter_id} 不开火（退化为 docs/254 单方面开火；不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: self.units[owner_idx].combat.as_ref().map_or(0.0, |c| c.sp_ratio),
            armor_t948: self.units[owner_idx].combat.as_ref().map_or(0, |c| c.armor),
            defense_t980: self.units[owner_idx].combat.as_ref().map_or(0.0, |c| c.defense),
            t952: self.units[owner_idx].combat.as_ref().map_or(1.0, |c| c.t952),
        };
        let target_sphere =
            super::weapon_shot::TargetSphere { center: os.center, radius: os.radius };
        let owner_class = self.units[owner_idx].class_code.clone();
        match m2approach_build_ef_return_fire(
            &owner_class,
            self.units[target_idx].fuel,
            target_sphere,
            target_coeffs,
        ) {
            Ok(mut ef) => {
                ef.target_mox = "ou03A.mox".to_owned();
                let src = self.units[target_idx].combat.as_ref().map(|oc| {
                    super::weapon_shot::We200SourceCoeffs {
                        sp_ratio_a564: oc.sp_ratio,
                        a960: oc.a960,
                        a964: oc.a964,
                        a968: oc.a968,
                        attack_a988: oc.attack,
                    }
                });
                let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
                let raw = src.map_or(0.0, |sc| {
                    super::weapon_shot::raw_4751e0_with(
                        1,
                        1,
                        super::weapon::WE670.power,
                        &sc,
                        &target_coeffs,
                        v53,
                    )
                });
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let mover = &self.units[owner_idx];
                // **事件级**：只在 setup 打一行（默认局无逐帧日志）。
                let line = format!(
                    "[SLG-WE670] setup（默认可玩流程真实对）：{shooter_id} 槽0 真实 WE670「电磁轨道炮」还击 {mover_id}｜\
                     真实骨架 {}（{} 命名帧；turret={}、muzzles={}/{}/{} 均在）｜真实 Wepon1.idx WE670：3 管 / cooldown +168=2.0s / \
                     power +172=500 / fuel +180=5 / speed +184=1500 / lead_max +216=8.0s / tol +152=3° / spread +156=3° / range [1000,4000] / mask 0x{:X}｜\
                     目标 {mover_id}（{owner_un}）{owner_class}→见 setup 明细｜{mover_id} HP {}/{} → 需 {} 发击毁（ceil(max/{}，**未调数值**）｜\
                     4751E0：raw={:.3} → dmg={}（与 preview 逐项同源）｜距离门 [1000,4000] 用炮塔帧 {} 算；\
                     **火控门**：只有 {mover_id} 进入可命中几何（真实 muzzle 到其包围球表面 ≤ WE670 真实 max_range 4000）才启用火控/开火｜\
                     **日志为事件级**（setup/火控门打开/首次进射程门/每发 FIRE/每发 HIT/击毁），无逐帧/逐候选/周期汇总",
                    super::weapon::WE670_UNIT_SKELETON,
                    ef.skeleton.len(),
                    super::weapon::WE670_TURRET_FRAME,
                    super::weapon::WE670_MUZZLE_FRAMES[0],
                    super::weapon::WE670_MUZZLE_FRAMES[1],
                    super::weapon::WE670_MUZZLE_FRAMES[2],
                    super::weapon::WE670.class_mask,
                    mover.hp,
                    mover.max_hp,
                    (mover.max_hp + dmg.max(1) - 1) / dmg.max(1),
                    dmg.max(1),
                    raw,
                    dmg,
                    super::weapon::WE670_TURRET_FRAME,
                    owner_un = mover.un_type,
                );
                println!("{line}");
                self.push_log(line);
                Some(ef)
            }
            Err(e) => {
                let line = format!(
                    "[SLG-WE670] 未启用（默认局）：{e} → {shooter_id} 不开火（退化为 docs/254 单方面开火；不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                None
            }
        }
    }

    /// docs/265（`slg-real`，仅默认可玩流程 + [`M1_REAL_AW_WEAPONS`] 表内 payload）：
    /// 为 MU101 的 **槽0 WE200 机关炮 + 槽3 WE202 中型导弹** 建运行态。
    ///
    /// 走与 preview/m2realjudge **完全相同**的 [`m2approach_build_weapon`]（同一份
    /// `ou03A_frame.x` 骨架、同一套系数、同一个 `raw → dmg`）与 `We202Runtime::new`（独立火控）；
    /// 这里只负责取参数（目标 MU201 的真实模型包围球 / 双方 `CombatStats` / 目标类码）并打 setup 行。
    /// 任一前置不可用 → `None`（并记一条事件级日志；不压任何数值）。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_aw_weapons(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M2ApproachWeapon> {
        let target_un = self.units[target_idx].un_type.clone();
        let target_class = self.units[target_idx].class_code.clone();
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE200] 未启用（默认局）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE200/WE202 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE200] 未启用（默认局）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE200/WE202 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let sphere_info = M2ApproachSphereInfo {
            model_mox: "ou36A.mox",
            vertex_count: sb.vertex_count,
            part_count: sb.part_count,
            min: sb.min,
            max: sb.max,
            center: sb.center,
            radius: sb.radius,
            aabb_half_diagonal: sb.aabb_half_diagonal,
        };
        let target_sphere =
            super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let fuel = self.units[owner_idx].fuel;
        match m2approach_build_weapon(&target_class, fuel, target_sphere, sphere_info, target_coeffs) {
            Ok(mut w) => {
                // setup 的“预期单发伤害”与命中结算用同一纯函数（E+68=E+72=1 由 478A80 的 PI1002 else 分支确定）。
                let src = super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: owner_combat.sp_ratio,
                    a960: owner_combat.a960,
                    a964: owner_combat.a964,
                    a968: owner_combat.a968,
                    attack_a988: owner_combat.attack,
                };
                let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
                let raw200 = super::weapon_shot::raw_4751e0_with(
                    1,
                    1,
                    super::weapon::WE200_POWER,
                    &src,
                    &target_coeffs,
                    v53,
                );
                let dmg200 = super::weapon_shot::damage_4751e0_int(raw200);
                let raw202 = super::weapon_shot::raw_4751e0_with(
                    1,
                    1,
                    super::weapon::WE202_POWER,
                    &src,
                    &target_coeffs,
                    v53,
                );
                let dmg202 = super::weapon_shot::damage_4751e0_int(raw202);
                let bit = super::weapon::class_selector_bit(w.target_class_selector);
                let tgt_hp = self.units[target_idx].hp;
                let tgt_max = self.units[target_idx].max_hp;
                let line200 = format!(
                    "[SLG-WE200] setup（默认可玩流程真实对）：{owner_id} 槽0 真实 WE200「机关炮」→ {target_id}｜\
                     真实骨架 {}（{} 命名帧；turret={}、muzzles={}/{} 均在）｜真实 Wepon1.idx WE200：2 管 / 错峰 +52=0.1s / \
                     cooldown +168=0.15s / power +172={:.0} / fuel +180={} / speed +184={:.0} / tol +152=4° / spread +156=2° / \
                     range [300,3500] / mask 0x{:X}｜目标 {target_id}（{target_un}）{target_class}→选择表索引 {}→位值 {}；& mask = {} 通过｜\
                     4751E0：v53={:.3} raw={:.4} → dmg={}（与 preview 同一个 raw_4751e0_with/damage_4751e0_int）｜\
                     真实目标包围球（真实模型顶点 × 当前世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.3}；{target_id} HP {}/{}｜\
                     **同一套火控与系数**（`m2approach_build_weapon`，未调任何数值）｜\
                     MU201 真实死亡只由真值结算：WE200 伤害写回 `M1Unit.hp`（4751E0）；0x1002 与 WE670 照旧｜\
                     **日志为事件级**（setup/首次驱动/每发 FIRE/每发 HIT/每发 EXPIRE/击毁），无逐帧/逐候选/周期汇总",
                    super::weapon::WE200_UNIT_SKELETON,
                    w.skeleton.len(),
                    super::weapon::WE200_TURRET_FRAME,
                    super::weapon::WE200_MUZZLE_FRAMES[0],
                    super::weapon::WE200_MUZZLE_FRAMES[1],
                    super::weapon::WE200_POWER,
                    super::weapon::WE200_FUEL_COST,
                    super::weapon::WE200_BULLET_SPEED,
                    super::weapon::WE200_CLASS_MASK,
                    w.target_class_selector,
                    bit,
                    bit & super::weapon::WE200_CLASS_MASK,
                    v53,
                    raw200,
                    dmg200,
                    sb.center[0],
                    sb.center[1],
                    sb.center[2],
                    sb.radius,
                    tgt_hp,
                    tgt_max,
                );
                println!("{line200}");
                self.push_log(line200);
                // docs/237/265：槽3 WE202 运行态（独立火控/计时/冷却/燃料/弹体；与 WE200 完全分开）。
                let have_turret = w.skeleton.get(super::weapon::WE202_TURRET_FRAME).is_some();
                let have_muzzle = w.skeleton.get(super::weapon::WE202_MUZZLE_FRAME).is_some();
                if have_turret && have_muzzle {
                    let rt = We202Runtime::new(fuel);
                    let s202 = format!(
                        "[SLG-WE202] setup（默认可玩流程真实对）：{owner_id} 槽3 真实 WE202「中型导弹」→ {target_id}｜\
                         真实骨架 {} 命名帧 {} / {} 均在｜真实 Wepon1.idx WE202：1 管 / 错峰 +52=0 / cooldown +168={:.0}s / \
                         power +172={:.0} / fuel +180={} / speed +184={:.0} / tol +152=10° / spread +156=0 / \
                         range [2000,4000] / turn +188=45°/s / accel +204=±250/s / speed [250,800] / lifetime +216=30s / \
                         mask 0x{:X}（{target_class}→索引 {}→位值 {}；& mask = {} 通过）｜\
                         4751E0：v53={:.3} raw={:.4} → dmg={}（与 preview 同一个 raw_4751e0_with/damage_4751e0_int）｜\
                         独立 cooldown={:.3}/preheat={:.3}/timer={:.1}/fuel={}（不与 WE200 共用；燃料写回同一个 `M1Unit.fuel`）｜\
                         `We202Runtime::new`（与 `--cam-script m2heavy` 同一份实现，未调任何数值）｜**日志为事件级**（setup/每发 WOULD_FIRE/LAUNCH/HIT/EXPIRE/击毁）",
                        super::weapon::WE200_UNIT_SKELETON,
                        super::weapon::WE202_TURRET_FRAME,
                        super::weapon::WE202_MUZZLE_FRAME,
                        super::weapon::WE202_COOLDOWN_AFTER_FIRE,
                        super::weapon::WE202_POWER,
                        super::weapon::WE202_FUEL_COST,
                        super::weapon::WE202_BULLET_SPEED,
                        super::weapon::WE202_CLASS_MASK,
                        w.target_class_selector,
                        bit,
                        bit & super::weapon::WE202_CLASS_MASK,
                        v53,
                        raw202,
                        dmg202,
                        rt.initial_cooldown,
                        rt.initial_preheat,
                        rt.initial_timer,
                        rt.initial_fuel,
                    );
                    println!("{s202}");
                    self.push_log(s202);
                    w.we202 = Some(rt);
                } else {
                    let s = format!(
                        "[SLG-WE202] 未启用（默认局）：{WE200} 缺少槽3命名帧 {} / {}（存在 turret={have_turret} muzzle={have_muzzle}）→ 仅 WE200",
                        super::weapon::WE202_TURRET_FRAME,
                        super::weapon::WE202_MUZZLE_FRAME,
                        WE200 = super::weapon::WE200_UNIT_SKELETON,
                    );
                    println!("{s}");
                    self.push_log(s);
                }
                Some(w)
            }
            Err(e) => {
                let line = format!(
                    "[SLG-WE200] 未启用（默认局）：{e} → {owner_id} 的 WE200/WE202 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                None
            }
        }
    }

    /// docs/254 + docs/257（`slg-real`，仅默认可玩流程）：每 tick 推进本关真实对
    /// （per-payload 表 owner→target）的真实接近，
    /// 进入真实射程门后冻结位姿。事件级日志只有 setup / 停进 / 目标阵亡三行（**无逐帧日志**）。
    #[cfg(feature = "slg-real")]
    fn m1_real_approach_step(&mut self, dt: f32) {
        use super::r#move::{advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction};

        // docs/279：**仅单测夹具**「只有 MU100 真实」：主实例（MU101 的 0x1002/WE200/WE202/WE670）
        // 整个不建态/不驱动（默认局恒 false → 一位不改）。
        #[cfg(all(feature = "slg-real", test))]
        if self.m1_mu100_only_fixture
            || self.m1_mu102_only_fixture
            || self.m1_mu103_only_fixture
            || self.m1_mu104_only_fixture
            || self.m1_mu105_only_fixture
            || self.m1_mu202_only_fixture
            || self.m1_mu206_only_fixture
        {
            return;
        }
        if self.m1_real.is_none() && !self.m1_real_approach_init() {
            return;
        }
        let Some(mut st) = self.m1_real.take() else {
            return;
        };
        if st.stopped {
            // docs/258：**位姿冻结 ≠ 停战**。MU101 进 standoff 后冻结位移，但 MU201 的 WE670
            // 还要继续冷却/开火，已发弹体也要继续飞 —— 否则冻结那一 tick 之后 WE670 就彻底停摆。
            self.m1_real_drive_ef_return_fire(&mut st, dt);
            // docs/265：同上 —— WE200/WE202 也继续冷却/发弹/推进弹体（沿用冻结前最后一个状态）。
            self.m1_real_drive_aw_weapons(&mut st, dt);
            self.m1_real = Some(st);
            return;
        }
        // docs/257：日志/3D 写回用的 unit_id 一律取自已建态的索引（per-payload 表决定），不再用全局常量。
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        if !owner_alive || !target_alive {
            st.stopped = true;
            let line = if target_alive {
                format!(
                    "[SLG-REAL t={:.2}s] {} 已阵亡 → 停止接近（真实对失效，不再推进位移；其余单位照旧占位）",
                    self.battle_elapsed, owner_id
                )
            } else {
                format!(
                    "[SLG-REAL t={:.2}s] {} 已被真实 0x1002 击毁 → 停止接近（占位已让位：它只能被真实光束打死）",
                    self.battle_elapsed, target_id
                )
            };
            println!("[SLG] {line}");
            self.push_log(line);
            // docs/258：目标阵亡后已发弹体仍按真实规则继续飞（目标已死 → 失效；射手已死 → 不再开火）。
            self.m1_real_drive_ef_return_fire(&mut st, dt);
            // docs/265：同上 —— MU201 阵亡后已发 WE200/WE202 弹体继续推进（target_dead/到期），不再发新弹。
            self.m1_real_drive_aw_weapons(&mut st, dt);
            self.m1_real = Some(st);
            return;
        }
        // 停止条件 = **真实 0x1002 距离门本身**（与 step_beam_unit 同一谓词）**且**（仅 0x0111）
        // 已推进到默认局自己的 standoff 2500（docs/258；不是原版数值，是我们这条接近步的停点）。
        // 0121 的 standoff 是 None → 保持 docs/257 的「进距离门即停」逐字节不变。
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        let standoff = m1_real_standoff_for_payload(self.payload);
        let reached_standoff = standoff.map_or(true, |s| dist <= s);
        if self.m1_real_beam_gate(st.owner_idx, dist) && reached_standoff {
            st.stopped = true;
            let (min_r, max_r) = self
                .spa_combat
                .as_ref()
                .map(|p| (p.min_range, p.max_range))
                .unwrap_or((f64::NAN, f64::NAN));
            // 3D 实例里的 owner 世界平移（与规则层同步的证据；无 3D → None）。
            let inst = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .map(|m| format!("({:.1},{:.1},{:.1})", m[12], m[13], m[14]))
                .unwrap_or_else(|| "无 3D".to_string());
            let line = match standoff {
                Some(standoff) => format!(
                    "[SLG-REAL t={:.2}s f={}] {} 已推进到默认局 standoff {standoff:.0}（真实 0x1002 距离门 \
                     ({min_r:.0} < d < {max_r:.0}) 内）：\
                     d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（两者同步）→ \
                     **停止推进并冻结位姿**（不撞上去/不穿过；后续每 tick 仍由未门控的 \
                     step_beam_unit 用真实规则判定开火/命中，MU201 的 WE670 也有足够弹道余量）",
                    self.battle_elapsed,
                    self.frame,
                    owner_id,
                    dist,
                    st.unit.pos[0],
                    st.unit.pos[1],
                    st.unit.pos[2],
                ),
                None => format!(
                    "[SLG-REAL t={:.2}s f={}] {} 已进入真实 0x1002 距离门 ({min_r:.0} < d < {max_r:.0})：\
                     d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（两者同步）→ \
                     **停止推进并冻结位姿**（不撞上去/不穿过；后续每 tick 仍由未门控的 \
                     step_beam_unit 用真实规则判定开火/命中）",
                    self.battle_elapsed,
                    self.frame,
                    owner_id,
                    dist,
                    st.unit.pos[0],
                    st.unit.pos[1],
                    st.unit.pos[2],
                ),
            };
            println!("[SLG] {line}");
            self.push_log(line);
            self.m1_real_drive_ef_return_fire(&mut st, dt);
            self.m1_real_drive_aw_weapons(&mut st, dt);
            self.m1_real = Some(st);
            return;
        }
        // 真实 489E50 一帧（APPROACH/TRANSITION/ATTACK-RUN）+ 47EAA0 宏观步（速度位移/燃料）。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0, // MU201 静止（au 帧无运动；与 docs/227 同口径）
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        // docs/265：与 preview 的 `drive_state` 同口径 —— WE200/WE202 的 `4847C0` 交接点只在
        // 状态 1（TRANSITION / Spare）与状态 2（ATTACK-RUN / FullThrottle）动作帧；
        // 记下最后一个非 0 值，冻结位姿后继续沿用它（冻结的是位移，不是战斗）。
        let aw_state = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => 1,
            TaskAction::FullThrottle => 2,
            _ => 0,
        };
        if aw_state != 0 {
            st.aw_state = aw_state;
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（照抄 docs/227 的写回：pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        // docs/258：MU201 槽0 WE670 还击 —— **每 tick 驱动一次**（含位姿冻结后的 tick）。
        self.m1_real_drive_ef_return_fire(&mut st, dt);
        // docs/265：MU101 槽0 WE200 + 槽3 WE202 —— 每 tick 推进弹体；状态 1/2 动作帧驱动火控。
        self.m1_real_drive_aw_weapons(&mut st, dt);
        self.m1_real = Some(st);
    }

    // =====================================================================
    // docs/279（Round125，`slg-real`）：MU100 / WE100 第二实例（默认关的新开关）
    // =====================================================================

    /// docs/279：第二实例是否可建态/可驱动。默认关（`m1_mu100_we100_on=false`）→ 恒 false。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu100_route(&self) -> bool {
        // docs/280：**仅单测夹具**「只有 MU102 真实」：MU100 第二实例不建态（即使其开关开）。
        #[cfg(all(feature = "slg-real", test))]
        if self.m1_mu102_only_fixture
            || self.m1_mu103_only_fixture
            || self.m1_mu104_only_fixture
            || self.m1_mu105_only_fixture
            || self.m1_mu202_only_fixture
            || self.m1_mu206_only_fixture
        {
            return false;
        }
        if !self.m1_mu100_we100_on || self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if self.hud_hp_probe {
            return false;
        }
        if m1_real_we100_for_payload(self.payload).is_none() {
            return false;
        }
        let Some((owner_id, _)) = m1_real_we100_for_payload(self.payload) else {
            return false;
        };
        let Some(owner) = self.units.iter().find(|u| u.mu_id == owner_id && u.is_aw() && u.alive) else {
            return false;
        };
        if owner.order != ORDER_ATTACK {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/279：MU100 已建态时的 owner 下标（占位让位用）。默认关 → None。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu100_owner_idx(&self) -> Option<usize> {
        self.m1_real_mu100.as_ref().map(|s| s.owner_idx)
    }

    /// docs/279：每 tick 驱动 MU100 第二实例（`step_units` 在 `m1_real_approach_step` 之后调用）。
    /// 默认关 → 空操作。事件级日志：setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu100_step(&mut self, dt: f32) {
        use super::r#move::{advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction};

        if self.m1_real_mu100.is_none() && !self.m1_real_mu100_init() {
            return;
        }
        let Some(mut st) = self.m1_real_mu100.take() else {
            return;
        };
        if st.stopped {
            // 冻结的是位移，不是战斗：WE100 火控/已发弹体照旧每 tick 驱动。
            self.m1_real_drive_we100(&mut st, dt);
            self.m1_real_mu100 = Some(st);
            return;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        if !owner_alive || !target_alive {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let line = if target_alive {
                format!(
                    "[SLG-WE100 t={:.2}s f={}] {owner_id} 已阵亡 → 停止接近（MU100 第二实例失效；已发 WE100 弹体仍按真实规则推进）",
                    self.battle_elapsed, self.frame
                )
            } else {
                format!(
                    "[SLG-WE100 t={:.2}s f={}] {target_id} 已被真实规则击毁 → {owner_id} 停止接近（共享 HP 账已归零；已发 WE100 弹体继续推进到失效）",
                    self.battle_elapsed, self.frame
                )
            };
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we100(&mut st, dt);
            self.m1_real_mu100 = Some(st);
            return;
        }
        // docs/279：**per-unit 停点** —— MU100 用 `dist <= 1800`（我方设计值，WE100 射程 [500,2000] 内），
        // **不调用** `m1_real_beam_gate`（那是 0x1002 专属）/`step_beam_unit`。
        // 顺序同 MU101：本 tick 先判停，再 tick 状态机 → 停点必须 < far=4000（1800 满足）。
        if dist <= M1_REAL_MU100_STANDOFF {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let inst = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .map(|m| format!("({:.1},{:.1},{:.1})", m[12], m[13], m[14]))
                .unwrap_or_else(|| "无 3D".to_string());
            let line = format!(
                "[SLG-WE100 t={:.2}s f={}] {owner_id} 已推进到自己的停点 {:.0}（WE100 射程 [500,2000] 内；**我方接近步设计值，非原版数值**）：\
                 d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（同步）→ **停止推进并冻结位姿**（不调用 m1_real_beam_gate / step_beam_unit：MU100 是 UN1001，不是 0x1002 类）；\
                 后续每 tick 仍由真实 WE100 火控（ProfileFireControl，state1 已交接）判定开火/命中",
                self.battle_elapsed,
                self.frame,
                M1_REAL_MU100_STANDOFF,
                dist,
                st.unit.pos[0],
                st.unit.pos[1],
                st.unit.pos[2],
            );
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we100(&mut st, dt);
            self.m1_real_mu100 = Some(st);
            return;
        }
        // 真实 489E50 一帧（UN1001 的 far=4000/near=500/A=100 真值）+ 47EAA0 宏观步（速度位移/燃料）。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0, // MU201 静止
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        let aw_state = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => 1,
            TaskAction::FullThrottle => 2,
            _ => 0,
        };
        if aw_state != 0 {
            st.aw_state = aw_state;
        }
        if aw_state == 1 && st.first_state1.is_none() {
            st.first_state1 = Some((self.frame, dist));
            let line = format!(
                "[SLG-WE100 t={:.2}s f={}] {owner_id} 进入 state1（489E50 TRANSITION / Spare；dist {:.1} < far=4000，UN1001 真表）：\
                 由 state1 交接 WE100 火控（aw_state=1）；d 仍 > WE100 max_range 2000 → 射程门照常拒，继续接近到停点 {:.0}",
                self.battle_elapsed, self.frame, dist, M1_REAL_MU100_STANDOFF
            );
            println!("{line}");
            self.push_log(line);
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        self.m1_real_drive_we100(&mut st, dt);
        self.m1_real_mu100 = Some(st);
    }

    /// docs/279：一次性建立 MU100 第二实例（真实 UN1001 机动 + 坐标桥 + WE100 运行态）。
    /// 前置：总开关开（默认 false）+ 0x0111 + 主实例已建（MU201 已同步 au）+ MU100 已下攻击令。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu100_init(&mut self) -> bool {
        if self.m1_real_mu100.is_some() {
            return true;
        }
        if !self.m1_real_mu100_route() {
            return false;
        }
        let Some((owner_id, target_id)) = m1_real_we100_for_payload(self.payload) else {
            return false;
        };
        let Some((owner_rows, target_rows)) = self.m1_real_mu100_au else {
            return false;
        };
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        // docs/277 §3 真表 `#110..#134`：UN1001（不是 UN1002 的替身）。
        let unit = super::r#move::MotionUnitState::un1001_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = super::r#move::len3([
            target_pos[0] - unit.pos[0],
            target_pos[1] - unit.pos[1],
            target_pos[2] - unit.pos[2],
        ]);
        // ---- 目标坐标桥：MU201 的规则层 pos/matrix 同步 au 帧 ENEMY01（幂等：主实例已同步时
        // 写的是同一组值；夹具「只有 MU100 真实」时由本实例独自完成，不依赖主实例）。----
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        // ---- 坐标桥（只做一次）：MU100 规则层 pos/matrix → au 帧 GA001，3D 实例同点 ----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(owner_id, unit.rot, unit.pos);
        }
        let weapon = self.m1_real_build_we100(owner_idx, target_idx, owner_id, target_id);
        let spec = unit.spec;
        let line = format!(
            "[SLG-WE100] setup（MU100 第二实例；默认关开关 M1_ENABLE_MU100_WE100 仅由测试夹具打开）：{owner_id}→{target_id}｜\
             真实 UN1001 机动表 #110..#134：normal {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ spare {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ \
             A={:.0} / fuel_per_1000={} / far={:.0} / near={:.0} / type_1000=true｜\
             坐标桥：{owner_id} au=({:.1},{:.1},{:.1}) → {target_id} au=({:.1},{:.1},{:.1})，初始距离 {:.3}｜\
             停点 {:.0}（**我方接近步设计值，非原版数值**；WE100 射程 [500,2000] 内）｜\
             占位让位：{owner_id} 不再作为占位攻击者；{target_id} 仍只由真实规则结算（共享同一份 HP 账）｜\
             **不调用** m1_real_beam_gate / step_beam_unit（MU100 是 UN1001，不是 0x1002 类）｜\
             owner_type=0x1001（PI1001） / special_weapon64=false / owner_rng_threshold_sum 取 CombatStats（零成长 1.50）｜\
             日志为事件级（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁），无逐帧/逐候选/周期汇总",
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.fuel_per_1000,
            spec.far,
            spec.near,
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            M1_REAL_MU100_STANDOFF,
        );
        println!("{line}");
        self.push_log(line);
        self.m1_real_mu100 = Some(M1RealMu100 {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            aw_state: 0,
            weapon,
            first_state1: None,
            stopped_at: None,
        });
        true
    }

    // =====================================================================
    // docs/285（Round131，`slg-real`）：MU202（EF，UN2107）→ MU100 的 EF 侧真实机动实例
    // （默认关开关 `M1_ENABLE_MU202_MOVE`；**只移动，不含开火**）
    // =====================================================================

    /// docs/285/287：EF 攻击者表某一行（owner→target）是否可建态/可驱动。默认关 → 恒 false。
    /// 原版依据（docs/285 §B）：该 EF 的 `#111='攻击'`（索引 2）、`#132=<target>`、`#134` bit0x80 置位 →
    /// `4825E0` case 2 建 `489DB0` 攻击任务；本实例就是该任务在 Rust 侧的最小切片。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_route_for(&self, owner_id: &str, target_id: &str) -> bool {
        // 其它「只有 X 真实」夹具激活时，EF 攻击者实例不建态（对称于其它实例对夹具的排斥）。
        #[cfg(all(feature = "slg-real", test))]
        {
            if self.m1_mu100_only_fixture
                || self.m1_mu102_only_fixture
                || self.m1_mu103_only_fixture
                || self.m1_mu104_only_fixture
                || self.m1_mu105_only_fixture
            {
                return false;
            }
            // docs/287：EF 专用夹具下只让被指定的那一个 owner 建态（其余 EF 攻击者不建）。
            if self.m1_mu202_only_fixture && owner_id != "MU202" {
                return false;
            }
            if self.m1_mu206_only_fixture && owner_id != "MU206" {
                return false;
            }
        }
        if !self.m1_mu202_move_on || self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if self.hud_hp_probe {
            return false;
        }
        let Some(owner) = self
            .units
            .iter()
            .find(|u| u.mu_id == owner_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        // 原版 EF 攻击任务来自 #111 初始指令（`order=攻击`）与记录目标 `#132`；
        // 玩家「全军攻击」只改 AW 的指令（issue_all_attack 跳过非 AW），不改 EF 的。
        if owner.order != ORDER_ATTACK {
            return false;
        }
        if owner.target_mu.as_deref() != Some(target_id) {
            return false;
        }
        if !self
            .units
            .iter()
            .any(|u| u.mu_id == target_id && u.is_aw() && u.alive)
        {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/285/287：EF 攻击者已建态时的 owner 下标表（占位让位用）。默认关 → 空表。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_owner_idxs(&self) -> Vec<usize> {
        self.m1_real_ef.iter().map(|s| s.owner_idx).collect()
    }

    /// docs/287：EF 攻击者表（MU202→MU100、MU206→MU102）的每 tick 驱动入口（per-owner Vec）。
    /// 默认关 → 空操作。先为表内尚未建态的 owner 建态（各自 au 帧/目标）；再逐个 owner 驱动。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_attackers_step(&mut self, dt: f32) {
        if !self.m1_mu202_move_on || self.m1_real_off {
            return;
        }
        self.m1_real_ef_init_pending();
        if self.m1_real_ef.is_empty() {
            return;
        }
        let mut movers = std::mem::take(&mut self.m1_real_ef);
        for st in movers.iter_mut() {
            self.m1_real_ef_step_one(st, dt);
        }
        self.m1_real_ef = movers;
    }

    /// docs/287：把 `m1_real_ef_au` 里尚未建态的 owner 逐个建态（route 不通过 → 跳过，下一 tick 再试）。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_init_pending(&mut self) {
        let pending: Vec<(&'static str, &'static str, [f32; 16], [f32; 16])> = self
            .m1_real_ef_au
            .iter()
            .filter(|(owner_id, _, _, _)| {
                !self
                    .m1_real_ef
                    .iter()
                    .any(|s| self.units[s.owner_idx].mu_id == *owner_id)
            })
            .copied()
            .collect();
        for (owner_id, target_id, owner_rows, target_rows) in pending {
            let _ = self.m1_real_ef_init_one(owner_id, target_id, owner_rows, target_rows);
        }
    }

    /// docs/285/287：每 tick 驱动单个 EF owner 的机动（`step_units` 在其它真实实例之后调用）。
    /// 只跑 `489E50` 三状态 + `47EAA0` 位移；`ef_return_fire` 为 Some 时按 handoff 驱动 WE670。
    /// 没有停点（原版 489E50 没有 standoff）：从初距一路进 state1（dist < far=5000）、
    /// 再进 state2（dist < near=1000，ATTACK-RUN）；state2 远离到 ≥ far 则回 state0（原版回环）。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_step_one(&mut self, st: &mut M1RealMu202Mover, dt: f32) {
        use super::r#move::{
            advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction, TaskState,
        };

        // docs/286/287：以规则层 `M1Unit.fuel` 为准读回（WE670 每发 -5 写在同一字段；EF 0x2000 类移动本身
        // 不扣油）。若不做这一步，下面的 `units.fuel = st.unit.fuel` 写回会把射击消耗覆盖回 30000。
        st.unit.fuel = self.units[st.owner_idx].fuel;
        if st.stopped {
            // 已停（owner/target 阵亡）→ 不再消费 handoff（新弹停发），已发弹体继续推进到失效。
            self.m1_real_ef_drive_we670(st, dt, false);
            return;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        if !owner_alive || !target_alive {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let line = if target_alive {
                format!(
                    "[SLG-EF-MOVE t={:.2}s f={}] {owner_id}（EF 机动实例）已阵亡 → 停止推进（只移动切片；无武器、无已发弹体）",
                    self.battle_elapsed, self.frame
                )
            } else {
                format!(
                    "[SLG-EF-MOVE t={:.2}s f={}] {target_id} 已阵亡 → {owner_id} 的 489E50 目标失效 → 停止推进（只移动切片）",
                    self.battle_elapsed, self.frame
                )
            };
            println!("{line}");
            self.push_log(line);
            // docs/286：射手/目标阵亡后已发 WE670 弹体仍照常推进（目标已死 → TargetDead 失效）。
            self.m1_real_ef_drive_we670(st, dt, false);
            return;
        }
        // 原版 489E50 一帧（UN2107 真表 far=5000/near=1000/A=25）+ 47EAA0 宏观步。
        // 目标是静止 au 出生点（speed=0 → Lead = pos）；本实例不驱动目标机动。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0,
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        // docs/286：消费 handoff —— `TaskStep.handoff` 是原版「state1/2 动作帧会调 4847C0」的标记；
        // 本实例用它作 WE670 火控使能（state0 不驱动火控；state1 TRANSITION / state2 ATTACK-RUN 才驱动）。
        st.last_handoff = step.handoff;
        debug_assert!(
            matches!(
                step.action,
                TaskAction::TurnAndThrottle(MoveMode::Normal)
                    | TaskAction::TurnAndThrottle(MoveMode::Spare)
                    | TaskAction::FullThrottle
            ),
            "目标有效 → 489E50 不会 Brake"
        );
        let fire_now = st.ef_return_fire.is_some();
        match st.task.state {
            TaskState::Transition if st.first_state1.is_none() => {
                st.first_state1 = Some((self.frame, dist));
                let tail = if fire_now {
                    "消费 handoff → WE670 槽0 火控（state1 动作帧起每帧 tick）"
                } else {
                    "只移动，不含任何武器（handoff 不消费）"
                };
                let line = format!(
                    "[SLG-EF-MOVE t={:.2}s f={}] {owner_id} 进入 state1（489E50 TRANSITION / Spare；dist {:.1} < far={:.0}，UN2107 真表）：                     s={:.2} a={:.2} s_min={:.0} s_max={:.0}｜{tail}",
                    self.battle_elapsed, self.frame, dist, st.unit.spec.far,
                    st.unit.s, st.unit.accel, st.unit.s_min, st.unit.s_max
                );
                println!("{line}");
                self.push_log(line);
            }
            TaskState::AttackRun if st.first_state2.is_none() => {
                st.first_state2 = Some((self.frame, dist));
                let tail = if fire_now {
                    "消费 handoff：WE670 槽0 火控 tick（EF 武器实例，不调用 AW 的 4847C0 通用槽循环）"
                } else {
                    "只移动切片：不调用 4847C0、不开火"
                };
                let line = format!(
                    "[SLG-EF-MOVE t={:.2}s f={}] {owner_id} 进入 state2（489E50 ATTACK-RUN / FullThrottle；dist {:.1} < near={:.0}，UN2107 真表）：                     s={:.2} a={:.2}｜{tail}",
                    self.battle_elapsed, self.frame, dist, st.unit.spec.near,
                    st.unit.s, st.unit.accel
                );
                println!("{line}");
                self.push_log(line);
            }
            _ => {}
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        // docs/286：handoff → WE670 火控（默认关时 ef_return_fire=None → 空操作，Round131 逐字节不变）。
        if fire_now && step.handoff {
            st.handoff_frames = st.handoff_frames.saturating_add(1);
        }
        self.m1_real_ef_drive_we670(st, dt, step.handoff);
    }

    /// docs/286/287：EF owner 槽0 WE670 的每 tick 驱动（**消费 handoff**）。未建火控 → 空操作。
    ///
    /// * `handoff=true`（489E50 state1/2 动作帧）：`ef_return_fire_step` 先推进已发弹体，再在本
    ///   tick 驱动火控（该 owner 自己的 `EfReturnFire`，与其它 owner / MU201 的实例完全独立）；
    /// * `handoff=false`（state0 / 阵亡）：只推进已发弹体，不驱动火控；
    /// * 真实世界矩阵：owner 用 3D 实例（本 tick 已 `debug_set_unit_world` 同步）兜底 `units.matrix`；
    ///   目标为静止子集（speed=0），用 3D 实例当前帧兜底规则层矩阵。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_drive_we670(&mut self, st: &mut M1RealMu202Mover, dt: f32, handoff: bool) {
        if st.ef_return_fire.is_none() {
            return;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let dist = super::r#move::len3([
            st.target_pos[0] - st.unit.pos[0],
            st.target_pos[1] - st.unit.pos[1],
            st.target_pos[2] - st.unit.pos[2],
        ]);
        let mover_world_rows = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_world_rows(&target_id))
            .unwrap_or(self.units[st.target_idx].matrix);
        let drive = EfReturnFireDrive {
            shooter_mu: owner_id,
            mover_mu: target_id,
            // 方向：owner = 射击方（EF 攻击者），target = 该 owner 的初始目标（被射击方）。
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames as u64,
            // 目标在本子集静止于它的 au 出生帧（本实例不驱动目标机动）→ 真实速度 0。
            target_speed: 0.0,
            target_dist: dist,
            target_forward: st.target_forward,
            mover_world_rows,
            verbose: false,
            // 与默认局 MU201 还击同一道火控门：真实 muzzle→真实包围球表面 ≤ WE670 max_range 才启用火控。
            fire_gate: true,
            // docs/286/287：MU202/MU206 = PI2001 → unit+432 = 0x2001（OWNER_TYPE_MU201 就是 0x2001 真值）。
            owner_type: super::weapon::OWNER_TYPE_MU201,
            handoff,
        };
        let mut slot = st.ef_return_fire.take();
        self.ef_return_fire_step(&mut slot, drive, dt);
        st.ef_return_fire = slot;
    }

    /// docs/285/287：一次性建立某个 EF owner 的机动实例（真实 UN2107 机动 + 坐标桥；火控开关开时含 WE670）。
    /// 前置：开关开（默认 false）+ route 通过 + au 帧可用。
    #[cfg(feature = "slg-real")]
    fn m1_real_ef_init_one(
        &mut self,
        owner_id: &'static str,
        target_id: &'static str,
        owner_rows: [f32; 16],
        target_rows: [f32; 16],
    ) -> bool {
        if !self.m1_real_ef_route_for(owner_id, target_id) {
            return false;
        }
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        // docs/285 §A：`MoveSpec::un2107()` 真表 + `type_1000=false`（0x2107 & 0xF000 == 0x2000）。
        let unit = super::r#move::MotionUnitState::un2107_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = super::r#move::len3([
            target_pos[0] - unit.pos[0],
            target_pos[1] - unit.pos[1],
            target_pos[2] - unit.pos[2],
        ]);
        // ---- 目标坐标桥：目标的规则层 pos/matrix 同步 au 出生帧（幂等）----
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        // ---- 坐标桥（只做一次）：owner 规则层 pos/matrix → 它的 au 出生帧，3D 实例同点 ----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(owner_id, unit.rot, unit.pos);
            // docs/286：火控开关开时，目标的真实 3D 世界矩阵也对齐到它的 au 出生帧
            // （与规则层桥同源 → 目标包围球/世界矩阵都来自真实模型）。
            if self.m1_mu202_fire_on {
                let trot = [
                    [target_rows[0], target_rows[1], target_rows[2]],
                    [target_rows[4], target_rows[5], target_rows[6]],
                    [target_rows[8], target_rows[9], target_rows[10]],
                ];
                let _ = r3d.debug_set_unit_world(target_id, trot, target_pos);
            }
        }
        // docs/286：默认关（`M1_ENABLE_MU202_FIRE=false`）→ ef_return_fire=None（Round131 只移动逐字节不变）。
        let fire_on = self.m1_mu202_fire_on;
        let ef_return_fire = if fire_on {
            self.m1_real_mu202_build_we670(owner_idx, target_idx, owner_id, target_id)
        } else {
            None
        };
        let fire_now = ef_return_fire.is_some();
        let fire_note = if fire_now {
            format!("含 WE670 槽0 火控：消费 489E50 handoff（state1/2 动作帧）驱动；目标 {target_id}")
        } else if fire_on {
            "火控开关开但 WE670 未建态 → 只移动、不含开火".to_owned()
        } else {
            "只移动、不含开火".to_owned()
        };
        let weapon_note = if fire_now {
            format!("**没有停点/不调用 step_beam_unit**；武器只有 WE670 槽0（真实骨架+4751E0→{target_id} HP）")
        } else {
            "**没有停点/不调用 step_beam_unit/不建任何武器**".to_owned()
        };
        let damage_note = if fire_now {
            format!("占位让位：{owner_id} 不再作为占位攻击者；伤害只来自真实 WE670")
        } else {
            format!("占位让位：{owner_id} 不再作为占位攻击者；本实例不产生任何伤害")
        };
        let spec = unit.spec;
        let line = format!(
            "[SLG-EF-MOVE] setup（{owner_id} EF 侧真实机动实例；默认关开关 M1_ENABLE_MU202_MOVE 仅由测试夹具打开；**{fire_note}**）：             {owner_id}→{target_id}｜真实 UN2107 机动表 #110..#134：normal {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ spare {:.0}..{:.0}（ω {:.0}°→{:.0}°）/              A={:.0} / fuel_per_1000={} / far={:.0} / near={:.0} / type_1000=false（0x2107 & 0xF000 == 0x2000，不扣油）｜             坐标桥：{owner_id} au=({:.1},{:.1},{:.1}) → {target_id} au=({:.1},{:.1},{:.1})（静止；本实例不驱动目标机动），初始距离 {:.3}｜             489E50 三状态：state1 门 dist < far={:.0}、state2 门 dist < near={:.0}；{weapon_note}｜             {damage_note}｜             原版依据（docs/285 §B）：MF 0x2000 的 #111=攻击 经 4825E0 case 2 → 489DB0 → 489E50（与 AW 同一工厂/同一任务类型）",
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.fuel_per_1000,
            spec.far,
            spec.near,
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            spec.far,
            spec.near,
        );
        println!("{line}");
        self.push_log(line);
        self.m1_real_ef.push(M1RealMu202Mover {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            stopped_at: None,
            first_state1: None,
            first_state2: None,
            ef_return_fire,
            last_handoff: false,
            handoff_frames: 0,
        });
        true
    }

    /// docs/286：为 MU202 建 **槽0 WE670 火控**（`EfReturnFire`）—— 目标 = MU202 的初始目标 MU100。
    ///
    /// 与 MU201 的还击走**同一个** [`m2approach_build_ef_return_fire`]（同一份 `ou36A_frame.x`
    /// 骨架：`ou36_Turret_01` + `muzzle01_1..3`、同一套 WE670 真值/profile），区别只有：
    /// * 目标类码 = MU100 的 `class_code`（`CL02`，与 MU101 同 → WE670 mask 0x0F 通过）；
    /// * 目标系数 = `units[MU100].combat` 的 `CombatStats` 真值（PI1001：T+564=1.0、T+948=100、
    ///   T+980=0.20、T+952=0.70）→ `raw_4751e0_with` 315.0 → dmg 315/发（**不是** MU101 的 345）；
    /// * 目标包围球 = `real3d.debug_unit_bounding_sphere("MU100")` 的真实模型近似；
    /// * `owner_type = 0x2001`（MU202 = PI2001，同 MU201）。
    ///
    /// 任一前置（真实 3D 包围球 / `CombatStats` / 骨架）不可用 → 记一条事件级日志并返回 None
    /// （该实例退化为 Round131 的只移动，不崩溃、不压任何数值）。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu202_build_we670(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<EfReturnFire> {
        use super::weapon::WE670;
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE670] 未启用（{owner_id} EF 火控实例）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE670 不开火（退化为只移动；不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE670] 未启用（{owner_id} EF 火控实例）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE670 不开火（退化为只移动；不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let target_sphere =
            super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_class = self.units[target_idx].class_code.clone();
        match m2approach_build_ef_return_fire(
            &target_class,
            self.units[owner_idx].fuel,
            target_sphere,
            target_coeffs,
        ) {
            Ok(mut ef) => {
                // docs/287：目标 mox 仅来源标注（不参与结算）：MU100=UN1001→ou02A.mox；MU102=UN1004→ou05A.mox。
                ef.target_mox = match self.units[target_idx].un_type.as_str() {
                    "UN1004" => "ou05A.mox",
                    "UN1002" => "ou03A.mox",
                    _ => "ou02A.mox",
                }
                .to_owned();
                let owner_pilot = self.units[owner_idx].pilot_id.clone();
                let target_pilot = self.units[target_idx].pilot_id.clone();
                let target_un = self.units[target_idx].un_type.clone();
                let src = super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: owner_combat.sp_ratio,
                    a960: owner_combat.a960,
                    a964: owner_combat.a964,
                    a968: owner_combat.a968,
                    attack_a988: owner_combat.attack,
                };
                let v17_sum = src.a968 + src.a960 + src.sp_ratio_a564;
                let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
                let raw = super::weapon_shot::raw_4751e0_with(
                    1,
                    1,
                    WE670.power,
                    &src,
                    &target_coeffs,
                    v53,
                );
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let max_hp = self.units[target_idx].max_hp;
                let line = format!(
                    "[SLG-WE670] setup（{owner_id} EF 机动实例 → {target_id}）：{owner_id} 槽0 真实 WE670「电磁轨道炮」火控（消费 489E50 handoff；仅测试夹具/开关 M1_ENABLE_MU202_FIRE 打开时建态）｜\
                     真实骨架 {}（{} 命名帧；turret={}、muzzles={}/{}/{} 均在）｜WE670 真值：3 管 / cooldown +168=2.0s / power +172=500 / fuel +180=5 / speed +184=1500 / lead_max +216=8.0s / tol +152=3° / spread +156=3° / range [1000,4000] / mask 0x{:X}｜\
                     owner_type=0x{:04X}（{owner_id} = {owner_pilot}）｜目标 {target_id}（{}）类码 {target_class} → WE670 mask 通过｜\
                     {target_id} HP {}/{} → 需 {} 发击毁（ceil(max_hp/dmg)）｜\
                     4751E0 目标真值：T+564={:.2} T+948={} T+980={:.4} T+952={:.2}（{target_id} = {target_un}/{target_pilot} 的 CombatStats 真值，按 4751E0 逐项代入）｜\
                     源真值：A+564={:.2} A+988={:.3} A+964={:.3} E+68=1 E+72=1（{owner_pilot} v17={:.2} 的确定性替代）｜v53={:.3}（ctx_13292 未取证 → 既有 None 口径 1.0）→ raw={:.4} → dmg={}｜\
                     火控门：真实 muzzle 到 {target_id} 真实包围球表面 ≤ WE670 真实 max_range {:.1}｜handoff 门：仅 489E50 state1/2 动作帧驱动火控（state0 不消费 handoff）｜\
                     日志为事件级（setup/火控门打开/首次进射程门/每发 FIRE/每发 HIT/击毁）",
                    super::weapon::WE670_UNIT_SKELETON,
                    ef.skeleton.len(),
                    super::weapon::WE670_TURRET_FRAME,
                    super::weapon::WE670_MUZZLE_FRAMES[0],
                    super::weapon::WE670_MUZZLE_FRAMES[1],
                    super::weapon::WE670_MUZZLE_FRAMES[2],
                    WE670.class_mask,
                    super::weapon::OWNER_TYPE_MU201,
                    self.units[target_idx].un_type,
                    max_hp,
                    max_hp,
                    (max_hp + dmg.max(1) - 1) / dmg.max(1),
                    target_coeffs.sp_ratio_t564,
                    target_coeffs.armor_t948,
                    target_coeffs.defense_t980,
                    target_coeffs.t952,
                    src.sp_ratio_a564,
                    src.attack_a988,
                    src.a964,
                    v17_sum,
                    v53,
                    raw,
                    dmg,
                    WE670.max_range,
                );
                println!("{line}");
                self.push_log(line);
                Some(ef)
            }
            Err(e) => {
                let line = format!(
                    "[SLG-WE670] 未启用（{owner_id} EF 火控实例）：{e} → {owner_id} 的 WE670 不开火（退化为只移动；不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                None
            }
        }
    }

    /// docs/279：为 MU100 建 **WE100 运行态**（`ProfileFireControl::from_profile(WE100_SLOT, WE100)` +
    /// `WeaponShots` + 目标真实包围球/系数 + `DamageGate`）。真实骨架 `ou02A_frame.x` 的
    /// `ou02_Turret_01` / `muzzle01_1` / `muzzle01_2`。任一前置不可用 → 只记一条事件级日志 + None。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_we100(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M1RealWe100> {
        use super::weapon::{
            class_selector_bit, class_selector_for_code, ProfileFireControl, SkeletonFrames, WE100,
            WE100_CLASS_MASK, WE100_MUZZLE_FRAMES, WE100_SLOT, WE100_TURRET_FRAME, WE100_UNIT_SKELETON,
        };
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE100] 未启用（默认局 MU100 第二实例）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE100 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE100] 未启用（默认局 MU100 第二实例）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE100 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_class = self.units[target_idx].class_code.clone();
        let Some(target_class_selector) = class_selector_for_code(&target_class) else {
            let line = format!(
                "[SLG-WE100] 未启用（默认局 MU100 第二实例）：目标类码 {target_class:?} 不在选择表映射（CL11/CL12/CL13）→ WE100 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let bit = class_selector_bit(target_class_selector);
        if (bit & WE100_CLASS_MASK) == 0 {
            let line = format!(
                "[SLG-WE100] 未启用（默认局 MU100 第二实例）：目标 {target_class}→选择表索引 {target_class_selector}→位值 {bit} 与 WE100 mask 0x{WE100_CLASS_MASK:X} 不匹配 → WE100 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        }
        let skeleton = match Assets::open_default()
            .and_then(|a| a.read_path(WE100_UNIT_SKELETON).map_err(|e| format!("读不到 {WE100_UNIT_SKELETON}：{e}")))
            .and_then(|bytes| SkeletonFrames::from_x_bytes(&bytes))
        {
            Ok(s) => s,
            Err(e) => {
                let line = format!(
                    "[SLG-WE100] 未启用（默认局 MU100 第二实例）：{e} → {owner_id} 的 WE100 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        };
        for name in [WE100_TURRET_FRAME, WE100_MUZZLE_FRAMES[0], WE100_MUZZLE_FRAMES[1]] {
            if skeleton.get(name).is_none() {
                let line = format!(
                    "[SLG-WE100] 未启用（默认局 MU100 第二实例）：{WE100_UNIT_SKELETON} 缺少命名帧 {name} → WE100 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        }
        let target_sphere = super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let src = super::weapon_shot::We200SourceCoeffs {
            sp_ratio_a564: owner_combat.sp_ratio,
            a960: owner_combat.a960,
            a964: owner_combat.a964,
            a968: owner_combat.a968,
            attack_a988: owner_combat.attack,
        };
        let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
        let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
        let raw = super::weapon_shot::raw_4751e0_with(1, 1, WE100.power, &src, &target_coeffs, v53);
        let dmg = super::weapon_shot::damage_4751e0_int(raw);
        let fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let initial_cooldown = fc.cooldown;
        let initial_preheat = fc.preheat;
        let initial_timers = fc.timers.clone();
        let tgt_hp = self.units[target_idx].hp;
        let tgt_max = self.units[target_idx].max_hp;
        let line = format!(
            "[SLG-WE100] setup（默认可玩流程第二实例；默认关开关仅由测试夹具打开）：{owner_id} 槽0 真实 WE100「火神炮」→ {target_id}｜\
             真实骨架 {WE100_UNIT_SKELETON}（{} 命名帧；turret={WE100_TURRET_FRAME}、muzzles={}/{} 均在）｜\
             真实 Wepon1.idx WE100：2 管 / 错峰 +52={:.2}s / cooldown +168={:.2}s / power +172={:.0} / fuel +180={} / speed +184={:.0} / \
             lead_max +216={:.1}s / tol +152={:.0}° / spread +156={:.0}° / range [{:.0},{:.0}] / mask 0x{:X} / turn +188={:.0}｜\
             目标 {target_id}（{}）{target_class}→选择表索引 {target_class_selector}→位值 {bit}；& mask = {} 通过｜\
             4751E0：v53={v53:.3} raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；**不写死伤害**）｜\
             owner_type=0x1001（PI1001）/ special_weapon64=false / owner_rng_threshold_sum={rng_sum:.2}（CombatStats 实取）｜\
             真实目标包围球（真实模型顶点 × 当前世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.3}；{target_id} HP {tgt_hp}/{tgt_max}｜\
             ProfileFireControl::from_profile(WE100_SLOT, WE100) + WeaponShots + DamageGate（与 WE100 切片同一内核，未调任何数值）｜\
             **日志为事件级**（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / 每发 EXPIRE / 击毁）",
            skeleton.len(),
            WE100_MUZZLE_FRAMES[0],
            WE100_MUZZLE_FRAMES[1],
            WE100.stagger,
            WE100.cooldown,
            WE100.power,
            WE100.fuel_cost,
            WE100.bullet_speed,
            WE100.lead_max,
            WE100.tolerance_rad.to_degrees(),
            WE100.spread_rad.to_degrees(),
            WE100.min_range,
            WE100.max_range,
            WE100.class_mask,
            WE100.turn_rate,
            self.units[target_idx].un_type,
            bit & WE100_CLASS_MASK,
            sb.center[0],
            sb.center[1],
            sb.center[2],
            sb.radius,
        );
        println!("{line}");
        self.push_log(line);
        Some(M1RealWe100 {
            fc,
            skeleton,
            target_class_selector,
            target_class_code: target_class.trim().to_owned(),
            stats: super::weapon::WeaponStats::default(),
            initial_cooldown,
            initial_preheat,
            initial_timers,
            initial_fuel: self.units[owner_idx].fuel,
            shots: super::weapon_shot::WeaponShots::default(),
            target_sphere,
            target_coeffs,
            // 4751E0 扣血门：与 WE200 同一份取证值（ctx+8852=0 / T+1440 bit0x20 / T+1180=0）。
            damage_gate: super::weapon_shot::DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 },
            logged_ends: 0,
            killed_by: None,
            min_theta_deg: [f32::INFINITY; 2],
            first_fire_frame: None,
        })
    }

    /// docs/279：MU100 第二实例的每 tick 驱动（WE100）。
    ///
    /// 顺序同 `M2ApproachWeapon`/`EfReturnFire`：**先 `advance` 旧弹**（线段-球 → 4751E0 → 写回
    /// `self.units[MU201].hp` 这一份共享账），**再**在 `aw_state != 0 && 目标存活` 时
    /// `ProfileFireControl::tick`（炮塔/两枪口 = 真实 `ou02A_frame.x` 命名帧 × 本 tick MU100 世界矩阵）；
    /// 每个 `fired` 候选 → `spawn_from_profile_candidate`（真实 WE100 profile 事件）。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_we100(&mut self, st: &mut M1RealMu100, dt: f32) {
        let Some(mut w) = st.weapon.take() else {
            return;
        };
        let owner_idx = st.owner_idx;
        let target_idx = st.target_idx;
        let frame = self.frame;
        let state = st.aw_state;
        let owner_id = self.units[owner_idx].mu_id.clone();
        let target_id = self.units[target_idx].mu_id.clone();
        // ---- 1) 先推进已存在的 WE100 弹体 ----
        if w.shots.active_count() > 0 {
            use super::weapon_shot::ShotTargetState;
            let mut tgt_state = ShotTargetState {
                alive: self.units[target_idx].alive,
                sphere: w.target_sphere,
                hp: self.units[target_idx].hp,
                max_hp: self.units[target_idx].max_hp,
            };
            let hits = w.shots.advance(dt, frame, state, &mut tgt_state, &w.damage_gate, None);
            self.units[target_idx].hp = tgt_state.hp.max(0);
            let t_hit = self.battle_elapsed;
            if !tgt_state.alive && self.units[target_idx].alive {
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                    self.ef_destroyed_by_aw += 1;
                }
                w.killed_by = Some("WE100");
            }
            for h in &hits {
                let msg = format!(
                    "[SLG-WE100 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | \
                     线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球 debug 近似，非原版 CShot 几何碰撞）| \
                     4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                     HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，与 MU101/0x1002/WE200 同一份）；4751E0 真值、未调任何数值",
                    t_hit,
                    frame,
                    h.state,
                    h.shot_id,
                    h.slot,
                    h.barrel,
                    h.age,
                    h.speed,
                    h.traveled,
                    h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                    h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                    h.target_center[0], h.target_center[1], h.target_center[2],
                    h.target_radius,
                    h.self_radius,
                    h.closest_distance,
                    h.hp_ratio,
                    h.v53,
                    h.sp_ratio_a564,
                    h.power,
                    h.attack_a988,
                    h.a964,
                    h.e68,
                    h.e72,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    h.raw,
                    h.dmg,
                    h.hp_before,
                    h.hp_after,
                    h.gate_open,
                    h.hp_applied,
                    h.killed,
                );
                println!("{msg}");
                self.push_log(msg);
                if h.killed {
                    let kmsg = format!(
                        "[SLG-WE100 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽0 真实 WE100「火神炮」命中击毁（HP {}→0；4751E0 真值；普通武器链 478A80→结构体弹体→真实模型包围球近似命中，**不是** 0x1002 光束）",
                        t_hit, frame, h.hp_before
                    );
                    println!("{kmsg}");
                    self.push_log(kmsg);
                }
            }
            let total_ends = w.shots.end_log.len();
            let mut from = w.logged_ends.min(total_ends);
            while from < total_ends {
                let (id, end) = w.shots.end_log[from];
                from += 1;
                let sh = w.shots.shots.iter().find(|s| s.id == id);
                let emsg = format!(
                    "[SLG-WE100 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（射程/寿命/目标死亡；不结算伤害）",
                    t_hit,
                    frame,
                    state,
                    id,
                    end.label(),
                    sh.map_or(0.0, |s| s.age),
                    sh.map_or(0.0, |s| s.traveled),
                    sh.map_or(0.0, |s| s.pos[0]),
                    sh.map_or(0.0, |s| s.pos[1]),
                    sh.map_or(0.0, |s| s.pos[2]),
                    end.label(),
                );
                println!("{emsg}");
                self.push_log(emsg);
            }
            w.logged_ends = total_ends;
        }
        // ---- 2) 再驱动 WE100 火控（仅 state != 0 且目标存活）----
        let target_alive = self.units[target_idx].alive;
        if state != 0 && target_alive {
            use super::weapon::{
                frame_pose, mat4_mul, ProfileTickInputs, WeaponTarget, OWNER_TYPE_MU100,
                WE100, WE100_MUZZLE_FRAMES, WE100_TURRET_FRAME, WE100_UNIT_SKELETON,
            };
            let Some(src) = self.units[owner_idx].combat.as_ref().map(|oc| {
                super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: oc.sp_ratio,
                    a960: oc.a960,
                    a964: oc.a964,
                    a968: oc.a968,
                    attack_a988: oc.attack,
                }
            }) else {
                st.weapon = Some(w);
                return;
            };
            // 单位世界矩阵 = 3D 实例当前帧（读不到才用移动子集拼）；与 WE200/WE670 同法。
            let owner_rows = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .unwrap_or_else(|| m2approach_unit_world_rows(&st.unit));
            let turret_local = w
                .skeleton
                .get(WE100_TURRET_FRAME)
                .expect("m1_real_build_we100 已校验 turret 帧存在");
            let muzzle_locals = [
                w.skeleton.get(WE100_MUZZLE_FRAMES[0]).expect("已校验 muzzle01_1 帧存在"),
                w.skeleton.get(WE100_MUZZLE_FRAMES[1]).expect("已校验 muzzle01_2 帧存在"),
            ];
            let turret_world = mat4_mul(&turret_local, &owner_rows);
            let muzzle_worlds = [
                mat4_mul(&muzzle_locals[0], &owner_rows),
                mat4_mul(&muzzle_locals[1], &owner_rows),
            ];
            let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
            let inputs = ProfileTickInputs {
                turret: frame_pose(&turret_world),
                muzzles: muzzle_worlds.iter().map(frame_pose).collect(),
                target: WeaponTarget {
                    pos: st.target_pos,
                    speed: 0.0, // MU201 静止
                    forward: st.target_forward,
                    class_selector: w.target_class_selector,
                    target_1192_positive: target_alive,
                },
                // docs/277 §1.3：MU100 = PI1001 → unit+432 = 0x1001（外层门对活目标放行；死目标属豁免）。
                owner_type: OWNER_TYPE_MU100,
                paused_448: false,
                paused_452: false,
                special_weapon64: false, // WE100 +64=0x100 != ctx+24=0x104
                fuel: self.units[owner_idx].fuel,
                fire_gate_closed: false,
                owner_rng_threshold_sum: rng_sum,
            };
            let tick = w.fc.tick(&inputs, dt);
            if tick.fuel_after != tick.fuel_before {
                self.units[owner_idx].fuel = tick.fuel_after;
                st.unit.fuel = tick.fuel_after;
            }
            w.stats.record_parts(tick.reloaded, tick.reload_block, &tick.candidates, state, frame);
            for c in &tick.candidates {
                if c.barrel < 2 {
                    w.min_theta_deg[c.barrel] = w.min_theta_deg[c.barrel].min(c.theta_deg);
                }
            }
            let tgt_coeffs = w.target_coeffs;
            let v53 = super::weapon_shot::v53_coeff(1.0, tgt_coeffs.t952, None).unwrap_or(1.0);
            for c in tick.candidates.iter().filter(|c| c.fired) {
                let Some(id) = w.shots.spawn_from_profile_candidate(
                    c,
                    frame,
                    &WE100,
                    &src,
                    &tgt_coeffs,
                    c.barrel as u16,
                ) else {
                    continue;
                };
                if w.first_fire_frame.is_none() {
                    w.first_fire_frame = Some(frame);
                }
                let raw = super::weapon_shot::raw_4751e0_with(
                    c.e68,
                    c.e72,
                    WE100.power,
                    &src,
                    &tgt_coeffs,
                    v53,
                );
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let msg = format!(
                    "[SLG-WE100 t={:.2}s f={} state={} FIRE] shot={id} slot={} barrel={} | θ={:.4}°（tol +152={:.1}°）/ range={:.2}（turret→target；WE100 [{:.0},{:.0}] 含端点）/ aim=({:.3},{:.3},{:.3}) / muzzlePos=({:.3},{:.3},{:.3}) dir=({:.4},{:.4},{:.4}) | \
                     E+0={} E+8={:.0} E+16={} E+20={:.0} E+48={:.1} E+68={} E+72={} | 4751E0：raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int）| \
                     fuel {}→{}（WE100 +180=1/发）cooldown→{:.2} | owner_type=0x1001 / special_weapon64=false / rng_threshold_sum={rng_sum:.2}（≥1.0 → E+68/E+72 确定 1/1）| 真实骨架 {WE100_UNIT_SKELETON} 帧 × MU100 世界矩阵",
                    self.battle_elapsed,
                    frame,
                    state,
                    c.slot,
                    c.barrel,
                    c.theta_deg,
                    c.tolerance_deg,
                    c.range,
                    WE100.min_range,
                    WE100.max_range,
                    c.aim[0], c.aim[1], c.aim[2],
                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                    WE100.code,
                    WE100.power,
                    WE100.fuel_cost,
                    WE100.bullet_speed,
                    WE100.lead_max,
                    c.e68,
                    c.e72,
                    c.fuel_before,
                    c.fuel_after,
                    tick.cooldown_after,
                );
                println!("{msg}");
                self.push_log(msg);
            }
        }
        st.weapon = Some(w);
    }

    // =====================================================================
    // docs/280（Round126，`slg-real`）：MU102 / WE400 第三实例（默认关的新开关）
    // =====================================================================

    /// docs/280：第三实例是否可建态/可驱动。默认关（`m1_mu102_we400_on=false`）→ 恒 false。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu102_route(&self) -> bool {
        // docs/279：**仅单测夹具**「只有 MU100 真实」：MU102 第三实例不建态。
        #[cfg(all(feature = "slg-real", test))]
        if self.m1_mu100_only_fixture
            || self.m1_mu103_only_fixture
            || self.m1_mu104_only_fixture
            || self.m1_mu105_only_fixture
            || self.m1_mu202_only_fixture
            || self.m1_mu206_only_fixture
        {
            return false;
        }
        if !self.m1_mu102_we400_on || self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if self.hud_hp_probe {
            return false;
        }
        if m1_real_we400_for_payload(self.payload).is_none() {
            return false;
        }
        let Some((owner_id, _)) = m1_real_we400_for_payload(self.payload) else {
            return false;
        };
        let Some(owner) = self.units.iter().find(|u| u.mu_id == owner_id && u.is_aw() && u.alive) else {
            return false;
        };
        if owner.order != ORDER_ATTACK {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/280：MU102 已建态时的 owner 下标（占位让位用）。默认关 → None。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu102_owner_idx(&self) -> Option<usize> {
        self.m1_real_mu102.as_ref().map(|s| s.owner_idx)
    }

    /// docs/280：每 tick 驱动 MU102 第三实例（`step_units` 在 `m1_real_mu100_step` 之后调用）。
    /// 默认关 → 空操作。事件级日志：setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu102_step(&mut self, dt: f32) {
        use super::r#move::{advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction};

        if self.m1_real_mu102.is_none() && !self.m1_real_mu102_init() {
            return;
        }
        let Some(mut st) = self.m1_real_mu102.take() else {
            return;
        };
        if st.stopped {
            // 冻结的是位移，不是战斗：WE400 火控/已发弹体照旧每 tick 驱动。
            self.m1_real_drive_we400(&mut st, dt);
            self.m1_real_mu102 = Some(st);
            return;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        if !owner_alive || !target_alive {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let line = if target_alive {
                format!(
                    "[SLG-WE400 t={:.2}s f={}] {owner_id} 已阵亡 → 停止接近（MU102 第三实例失效；已发 WE400 弹体仍按真实规则推进）",
                    self.battle_elapsed, self.frame
                )
            } else {
                format!(
                    "[SLG-WE400 t={:.2}s f={}] {target_id} 已被真实规则击毁 → {owner_id} 停止接近（共享 HP 账已归零；已发 WE400 弹体继续推进到失效）",
                    self.battle_elapsed, self.frame
                )
            };
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we400(&mut st, dt);
            self.m1_real_mu102 = Some(st);
            return;
        }
        // docs/280：**per-unit 停点** —— MU102 用 `dist <= 3800`（我方设计值，WE400 射程
        // [3500,5000] 内，`< far=5000` 且 `> near=1000`），**不调用** `m1_real_beam_gate` /
        // `step_beam_unit`（MU102 是 UN1004，不是 0x1002 类）。顺序同 MU101/MU100：先判停，再 tick。
        if dist <= M1_REAL_MU102_STANDOFF {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let inst = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .map(|m| format!("({:.1},{:.1},{:.1})", m[12], m[13], m[14]))
                .unwrap_or_else(|| "无 3D".to_string());
            let line = format!(
                "[SLG-WE400 t={:.2}s f={}] {owner_id} 已推进到自己的停点 {:.0}（WE400 射程 [3500,5000] 内；**我方接近步设计值，非原版数值**）：\
                 d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（同步）→ **停止推进并冻结位姿**（不调用 m1_real_beam_gate / step_beam_unit：MU102 是 UN1004，不是 0x1002 类）；\
                 后续每 tick 仍由真实 WE400 火控（ProfileFireControl，state1 已交接）判定开火/命中",
                self.battle_elapsed,
                self.frame,
                M1_REAL_MU102_STANDOFF,
                dist,
                st.unit.pos[0],
                st.unit.pos[1],
                st.unit.pos[2],
            );
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we400(&mut st, dt);
            self.m1_real_mu102 = Some(st);
            return;
        }
        // 真实 489E50 一帧（UN1004 的 far=5000/near=1000/A=50 真值）+ 47EAA0 宏观步（速度位移/燃料）。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0, // MU201 静止
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        let aw_state = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => 1,
            TaskAction::FullThrottle => 2,
            _ => 0,
        };
        if aw_state != 0 {
            st.aw_state = aw_state;
        }
        if aw_state == 1 && st.first_state1.is_none() {
            st.first_state1 = Some((self.frame, dist));
            let line = format!(
                "[SLG-WE400 t={:.2}s f={}] {owner_id} 进入 state1（489E50 TRANSITION / Spare；dist {:.1} < far=5000，UN1004 真表）：\
                 由 state1 交接 WE400 火控（aw_state=1）；d 仍 > WE400 max_range 5000? 否 → 射程 [3500,5000] 照常判，继续接近到停点 {:.0}",
                self.battle_elapsed, self.frame, dist, M1_REAL_MU102_STANDOFF
            );
            println!("{line}");
            self.push_log(line);
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        self.m1_real_drive_we400(&mut st, dt);
        self.m1_real_mu102 = Some(st);
    }

    /// docs/280：一次性建立 MU102 第三实例（真实 UN1004 机动 + 坐标桥 + WE400 运行态）。
    /// 前置：第三实例开关开（默认 false）+ 0x0111 + MU102 已下攻击令。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu102_init(&mut self) -> bool {
        if self.m1_real_mu102.is_some() {
            return true;
        }
        if !self.m1_real_mu102_route() {
            return false;
        }
        let Some((owner_id, target_id)) = m1_real_we400_for_payload(self.payload) else {
            return false;
        };
        let Some((owner_rows, target_rows)) = self.m1_real_mu102_au else {
            return false;
        };
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        // docs/280 真表 `#110..#134`：UN1004（不是 UN1001/UN1002 的替身）。
        let unit = super::r#move::MotionUnitState::un1004_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = super::r#move::len3([
            target_pos[0] - unit.pos[0],
            target_pos[1] - unit.pos[1],
            target_pos[2] - unit.pos[2],
        ]);
        // ---- 目标坐标桥：MU201 的规则层 pos/matrix 同步 au 帧 ENEMY01（幂等：其它实例已同步时
        // 写的是同一组值；夹具「只有 MU102 真实」时由本实例独自完成，不依赖主实例）。----
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        // ---- 坐标桥（只做一次）：MU102 规则层 pos/matrix → au 帧 GA004，3D 实例同点 ----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(owner_id, unit.rot, unit.pos);
        }
        let weapon = self.m1_real_build_we400(owner_idx, target_idx, owner_id, target_id);
        let spec = unit.spec;
        let line = format!(
            "[SLG-WE400] setup（MU102 第三实例；默认关开关 M1_ENABLE_MU102_WE400 仅由测试夹具打开）：{owner_id}→{target_id}｜\
             真实 UN1004 机动表 #110..#134：normal {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ spare {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ \
             A={:.0} / fuel_per_1000={} / far={:.0} / near={:.0} / type_1000=true｜\
             坐标桥：{owner_id} au=({:.1},{:.1},{:.1}) → {target_id} au=({:.1},{:.1},{:.1})，初始距离 {:.3}｜\
             停点 {:.0}（**我方接近步设计值，非原版数值**；WE400 射程 [3500,5000] 内，< far=5000）｜\
             占位让位：{owner_id} 不再作为占位攻击者；{target_id} 仍只由真实规则结算（共享同一份 HP 账）｜\
             **不调用** m1_real_beam_gate / step_beam_unit（MU102 是 UN1004，不是 0x1002 类）｜\
             owner_type=0x1004（PI1004） / special_weapon64=false / owner_rng_threshold_sum 取 CombatStats（零成长 1.10）｜\
             日志为事件级（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁），无逐帧/逐候选/周期汇总",
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.fuel_per_1000,
            spec.far,
            spec.near,
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            M1_REAL_MU102_STANDOFF,
        );
        println!("{line}");
        self.push_log(line);
        self.m1_real_mu102 = Some(M1RealMu102 {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            aw_state: 0,
            weapon,
            first_state1: None,
            stopped_at: None,
        });
        true
    }

    /// docs/280：为 MU102 建 **WE400 运行态**（`ProfileFireControl::from_profile(WE400_SLOT, WE400)` +
    /// `WeaponShots` + 目标真实包围球/系数 + `DamageGate`）。真实骨架 `ou05A_frame.x` 的
    /// `ou05_Turret_01` / `muzzle01_1`。任一前置不可用 → 只记一条事件级日志 + None。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_we400(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M1RealWe400> {
        use super::weapon::{
            class_selector_bit, class_selector_for_code, ProfileFireControl, SkeletonFrames, WE400,
            WE400_CLASS_MASK, WE400_MUZZLE_FRAMES, WE400_SLOT, WE400_TURRET_FRAME, WE400_UNIT_SKELETON,
        };
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE400] 未启用（默认局 MU102 第三实例）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE400 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE400] 未启用（默认局 MU102 第三实例）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE400 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_class = self.units[target_idx].class_code.clone();
        let Some(target_class_selector) = class_selector_for_code(&target_class) else {
            let line = format!(
                "[SLG-WE400] 未启用（默认局 MU102 第三实例）：目标类码 {target_class:?} 不在选择表映射（CL11/CL12/CL13）→ WE400 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let bit = class_selector_bit(target_class_selector);
        if (bit & WE400_CLASS_MASK) == 0 {
            let line = format!(
                "[SLG-WE400] 未启用（默认局 MU102 第三实例）：目标 {target_class}→选择表索引 {target_class_selector}→位值 {bit} 与 WE400 mask 0x{WE400_CLASS_MASK:X} 不匹配 → WE400 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        }
        let skeleton = match Assets::open_default()
            .and_then(|a| a.read_path(WE400_UNIT_SKELETON).map_err(|e| format!("读不到 {WE400_UNIT_SKELETON}：{e}")))
            .and_then(|bytes| SkeletonFrames::from_x_bytes(&bytes))
        {
            Ok(s) => s,
            Err(e) => {
                let line = format!(
                    "[SLG-WE400] 未启用（默认局 MU102 第三实例）：{e} → {owner_id} 的 WE400 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        };
        for name in [WE400_TURRET_FRAME, WE400_MUZZLE_FRAMES[0]] {
            if skeleton.get(name).is_none() {
                let line = format!(
                    "[SLG-WE400] 未启用（默认局 MU102 第三实例）：{WE400_UNIT_SKELETON} 缺少命名帧 {name} → WE400 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        }
        let target_sphere = super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let src = super::weapon_shot::We200SourceCoeffs {
            sp_ratio_a564: owner_combat.sp_ratio,
            a960: owner_combat.a960,
            a964: owner_combat.a964,
            a968: owner_combat.a968,
            attack_a988: owner_combat.attack,
        };
        let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
        let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
        let raw = super::weapon_shot::raw_4751e0_with(1, 1, WE400.power, &src, &target_coeffs, v53);
        let dmg = super::weapon_shot::damage_4751e0_int(raw);
        let fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
        let initial_cooldown = fc.cooldown;
        let initial_preheat = fc.preheat;
        let initial_timers = fc.timers.clone();
        let tgt_hp = self.units[target_idx].hp;
        let tgt_max = self.units[target_idx].max_hp;
        let line = format!(
            "[SLG-WE400] setup（默认可玩流程第三实例；默认关开关仅由测试夹具打开）：{owner_id} 槽0 真实 WE400「大口径光束炮」→ {target_id}｜\
             真实骨架 {WE400_UNIT_SKELETON}（{} 命名帧；turret={WE400_TURRET_FRAME}、muzzle={} 均在）｜\
             真实 Wepon1.idx WE400：1 管 / 错峰 +52={:.2}s / cooldown +168={:.2}s / power +172={:.0} / fuel +180={} / speed +184={:.0}（零弹速即时命中）/ \
             lead_max +216={:.1}s / tol +152={:.0}° / spread +156={:.0}° / range [{:.0},{:.0}] / mask 0x{:X} / turn +188={:.0}｜\
             目标 {target_id}（{}）{target_class}→选择表索引 {target_class_selector}→位值 {bit}；& mask = {} 通过｜\
             4751E0：v53={v53:.3} raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；**不写死伤害**）｜\
             owner_type=0x1004（PI1004）/ special_weapon64=false / owner_rng_threshold_sum={rng_sum:.2}（CombatStats 实取）｜\
             真实目标包围球（真实模型顶点 × 当前世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.3}；{target_id} HP {tgt_hp}/{tgt_max}｜\
             ProfileFireControl::from_profile(WE400_SLOT, WE400) + WeaponShots（零速分支 zero_speed_cshot_hit）+ DamageGate（与 WE400 切片同一内核，未调任何数值）｜\
             **日志为事件级**（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / 每发 EXPIRE / 击毁）",
            skeleton.len(),
            WE400_MUZZLE_FRAMES[0],
            WE400.stagger,
            WE400.cooldown,
            WE400.power,
            WE400.fuel_cost,
            WE400.bullet_speed,
            WE400.lead_max,
            WE400.tolerance_rad.to_degrees(),
            WE400.spread_rad.to_degrees(),
            WE400.min_range,
            WE400.max_range,
            WE400.class_mask,
            WE400.turn_rate,
            self.units[target_idx].un_type,
            bit & WE400_CLASS_MASK,
            sb.center[0],
            sb.center[1],
            sb.center[2],
            sb.radius,
        );
        println!("{line}");
        self.push_log(line);
        Some(M1RealWe400 {
            fc,
            skeleton,
            target_class_selector,
            target_class_code: target_class.trim().to_owned(),
            stats: super::weapon::WeaponStats::default(),
            initial_cooldown,
            initial_preheat,
            initial_timers,
            initial_fuel: self.units[owner_idx].fuel,
            shots: super::weapon_shot::WeaponShots::default(),
            target_sphere,
            target_coeffs,
            // 4751E0 扣血门：与 WE200/WE100 同一份取证值（ctx+8852=0 / T+1440 bit0x20 / T+1180=0）。
            damage_gate: super::weapon_shot::DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 },
            logged_ends: 0,
            killed_by: None,
            min_theta_deg: [f32::INFINITY; 1],
            first_fire_frame: None,
        })
    }

    /// docs/280：MU102 第三实例的每 tick 驱动（WE400 零弹速即时命中）。
    ///
    /// 顺序同 `m1_real_drive_we100`：**先 `advance` 旧弹**（零速分支 `zero_speed_cshot_hit` →
    /// `raw_4751e0_with`/`damage_4751e0_int` → 写回 `self.units[MU201].hp` 这一份共享账），
    /// **再**在 `aw_state != 0 && 目标存活` 时 `ProfileFireControl::tick`（炮塔/单管 muzzle =
    /// 真实 `ou05A_frame.x` 命名帧 × 本 tick MU102 世界矩阵）；每个 `fired` 候选 →
    /// `spawn_from_profile_candidate(..., &WE400, ...)`（真实 WE400 profile 事件）。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_we400(&mut self, st: &mut M1RealMu102, dt: f32) {
        let Some(mut w) = st.weapon.take() else {
            return;
        };
        let owner_idx = st.owner_idx;
        let target_idx = st.target_idx;
        let frame = self.frame;
        let state = st.aw_state;
        let owner_id = self.units[owner_idx].mu_id.clone();
        let target_id = self.units[target_idx].mu_id.clone();
        // ---- 1) 先推进已存在的 WE400 弹体（零弹速分支在 advance 内）----
        if w.shots.active_count() > 0 {
            use super::weapon_shot::ShotTargetState;
            let mut tgt_state = ShotTargetState {
                alive: self.units[target_idx].alive,
                sphere: w.target_sphere,
                hp: self.units[target_idx].hp,
                max_hp: self.units[target_idx].max_hp,
            };
            let hits = w.shots.advance(dt, frame, state, &mut tgt_state, &w.damage_gate, None);
            self.units[target_idx].hp = tgt_state.hp.max(0);
            let t_hit = self.battle_elapsed;
            if !tgt_state.alive && self.units[target_idx].alive {
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                    self.ef_destroyed_by_aw += 1;
                }
                w.killed_by = Some("WE400");
            }
            for h in &hits {
                let msg = format!(
                    "[SLG-WE400 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | \
                     零速即时命中（zero_speed_cshot_hit；线段 = muzzle + range_dir，目标半径 ×0.5）：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球 debug 近似，非原版 CShot 几何碰撞）| \
                     4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                     HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，与 MU101/0x1002/WE200/WE100 同一份）；4751E0 真值、未调任何数值",
                    t_hit,
                    frame,
                    h.state,
                    h.shot_id,
                    h.slot,
                    h.barrel,
                    h.age,
                    h.speed,
                    h.traveled,
                    h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                    h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                    h.target_center[0], h.target_center[1], h.target_center[2],
                    h.target_radius,
                    h.self_radius,
                    h.closest_distance,
                    h.hp_ratio,
                    h.v53,
                    h.sp_ratio_a564,
                    h.power,
                    h.attack_a988,
                    h.a964,
                    h.e68,
                    h.e72,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    h.raw,
                    h.dmg,
                    h.hp_before,
                    h.hp_after,
                    h.gate_open,
                    h.hp_applied,
                    h.killed,
                );
                println!("{msg}");
                self.push_log(msg);
                if h.killed {
                    let kmsg = format!(
                        "[SLG-WE400 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽0 真实 WE400「大口径光束炮」即时命中击毁（HP {}→0；4751E0 真值；普通武器链 478A80→零速 CShot 即时线段-球，**不是** 0x1002 光束）",
                        t_hit, frame, h.hp_before
                    );
                    println!("{kmsg}");
                    self.push_log(kmsg);
                }
            }
            let total_ends = w.shots.end_log.len();
            let mut from = w.logged_ends.min(total_ends);
            while from < total_ends {
                let (id, end) = w.shots.end_log[from];
                from += 1;
                let sh = w.shots.shots.iter().find(|s| s.id == id);
                let emsg = format!(
                    "[SLG-WE400 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（零速弹体：未命中 → 原地保留到 1.0s 寿命；目标死亡；不结算伤害）",
                    t_hit,
                    frame,
                    state,
                    id,
                    end.label(),
                    sh.map_or(0.0, |s| s.age),
                    sh.map_or(0.0, |s| s.traveled),
                    sh.map_or(0.0, |s| s.pos[0]),
                    sh.map_or(0.0, |s| s.pos[1]),
                    sh.map_or(0.0, |s| s.pos[2]),
                    end.label(),
                );
                println!("{emsg}");
                self.push_log(emsg);
            }
            w.logged_ends = total_ends;
        }
        // ---- 2) 再驱动 WE400 火控（仅 state != 0 且目标存活）----
        let target_alive = self.units[target_idx].alive;
        if state != 0 && target_alive {
            use super::weapon::{
                frame_pose, mat4_mul, ProfileTickInputs, WeaponTarget, OWNER_TYPE_MU102,
                WE400, WE400_MUZZLE_FRAMES, WE400_TURRET_FRAME, WE400_UNIT_SKELETON,
            };
            let Some(src) = self.units[owner_idx].combat.as_ref().map(|oc| {
                super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: oc.sp_ratio,
                    a960: oc.a960,
                    a964: oc.a964,
                    a968: oc.a968,
                    attack_a988: oc.attack,
                }
            }) else {
                st.weapon = Some(w);
                return;
            };
            // 单位世界矩阵 = 3D 实例当前帧（读不到才用移动子集拼）；与 WE200/WE670/WE100 同法。
            let owner_rows = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .unwrap_or_else(|| m2approach_unit_world_rows(&st.unit));
            let turret_local = w
                .skeleton
                .get(WE400_TURRET_FRAME)
                .expect("m1_real_build_we400 已校验 turret 帧存在");
            let muzzle_local = w
                .skeleton
                .get(WE400_MUZZLE_FRAMES[0])
                .expect("已校验 muzzle01_1 帧存在");
            let turret_world = mat4_mul(&turret_local, &owner_rows);
            let muzzle_world = mat4_mul(&muzzle_local, &owner_rows);
            let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
            let inputs = ProfileTickInputs {
                turret: frame_pose(&turret_world),
                muzzles: vec![frame_pose(&muzzle_world)],
                target: WeaponTarget {
                    pos: st.target_pos,
                    speed: 0.0, // MU201 静止
                    forward: st.target_forward,
                    class_selector: w.target_class_selector,
                    target_1192_positive: target_alive,
                },
                // docs/277 §1.3：MU102 = PI1004 → unit+432 = 0x1004（活目标放行；不属 0x1001/0x1005 豁免）。
                owner_type: OWNER_TYPE_MU102,
                paused_448: false,
                paused_452: false,
                special_weapon64: false, // WE400 +64=0x400 != ctx+24=0x104
                fuel: self.units[owner_idx].fuel,
                fire_gate_closed: false,
                owner_rng_threshold_sum: rng_sum,
            };
            let tick = w.fc.tick(&inputs, dt);
            if tick.fuel_after != tick.fuel_before {
                self.units[owner_idx].fuel = tick.fuel_after;
                st.unit.fuel = tick.fuel_after;
            }
            w.stats.record_parts(tick.reloaded, tick.reload_block, &tick.candidates, state, frame);
            for c in &tick.candidates {
                if c.barrel < 1 {
                    w.min_theta_deg[c.barrel] = w.min_theta_deg[c.barrel].min(c.theta_deg);
                }
            }
            let tgt_coeffs = w.target_coeffs;
            let v53 = super::weapon_shot::v53_coeff(1.0, tgt_coeffs.t952, None).unwrap_or(1.0);
            for c in tick.candidates.iter().filter(|c| c.fired) {
                let Some(id) = w.shots.spawn_from_profile_candidate(
                    c,
                    frame,
                    &WE400,
                    &src,
                    &tgt_coeffs,
                    c.barrel as u16,
                ) else {
                    continue;
                };
                if w.first_fire_frame.is_none() {
                    w.first_fire_frame = Some(frame);
                }
                let raw = super::weapon_shot::raw_4751e0_with(
                    c.e68,
                    c.e72,
                    WE400.power,
                    &src,
                    &tgt_coeffs,
                    v53,
                );
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let msg = format!(
                    "[SLG-WE400 t={:.2}s f={} state={} FIRE] shot={id} slot={} barrel={} | θ={:.4}°（tol +152={:.1}°）/ range={:.2}（turret→target；WE400 [{:.0},{:.0}] 含端点）/ aim=({:.3},{:.3},{:.3}) / muzzlePos=({:.3},{:.3},{:.3}) dir=({:.4},{:.4},{:.4}) | \
                     E+0={} E+8={:.0} E+16={} E+20={:.0} E+48={:.1} E+68={} E+72={} | 4751E0：raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int）| \
                     fuel {}→{}（WE400 +180=50/发）cooldown→{:.2} | owner_type=0x1004 / special_weapon64=false / rng_threshold_sum={rng_sum:.2}（≥1.0 → E+68/E+72 确定 1/1）| 真实骨架 {WE400_UNIT_SKELETON} 帧 × MU102 世界矩阵｜零弹速：本 tick 生成，下一 tick advance 即时命中",
                    self.battle_elapsed,
                    frame,
                    state,
                    c.slot,
                    c.barrel,
                    c.theta_deg,
                    c.tolerance_deg,
                    c.range,
                    WE400.min_range,
                    WE400.max_range,
                    c.aim[0], c.aim[1], c.aim[2],
                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                    WE400.code,
                    WE400.power,
                    WE400.fuel_cost,
                    WE400.bullet_speed,
                    WE400.lead_max,
                    c.e68,
                    c.e72,
                    c.fuel_before,
                    c.fuel_after,
                    tick.cooldown_after,
                );
                println!("{msg}");
                self.push_log(msg);
            }
        }
        st.weapon = Some(w);
    }

    // =====================================================================
    // docs/281（Round127，`slg-real`）：MU103 / WE810 第四实例（默认关的新开关）
    // =====================================================================

    /// docs/281：第四实例是否可建态/可驱动。默认关（`m1_mu103_we810_on=false`）→ 恒 false。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu103_route(&self) -> bool {
        // 仅单测夹具「只有 MU100 / 只有 MU102 真实」：MU103 第四实例不建态。
        #[cfg(all(feature = "slg-real", test))]
        if self.m1_mu100_only_fixture
            || self.m1_mu102_only_fixture
            || self.m1_mu104_only_fixture
            || self.m1_mu105_only_fixture
            || self.m1_mu202_only_fixture
            || self.m1_mu206_only_fixture
        {
            return false;
        }
        if !self.m1_mu103_we810_on || self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if self.hud_hp_probe {
            return false;
        }
        if m1_real_we810_for_payload(self.payload).is_none() {
            return false;
        }
        let Some((owner_id, _)) = m1_real_we810_for_payload(self.payload) else {
            return false;
        };
        let Some(owner) = self.units.iter().find(|u| u.mu_id == owner_id && u.is_aw() && u.alive) else {
            return false;
        };
        if owner.order != ORDER_ATTACK {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/281：MU103 已建态时的 owner 下标（占位让位用）。默认关 → None。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu103_owner_idx(&self) -> Option<usize> {
        self.m1_real_mu103.as_ref().map(|s| s.owner_idx)
    }

    /// docs/281：每 tick 驱动 MU103 第四实例（`step_units` 在 `m1_real_mu102_step` 之后调用）。
    /// 默认关 → 空操作。事件级日志：setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu103_step(&mut self, dt: f32) {
        use super::r#move::{advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction};

        if self.m1_real_mu103.is_none() && !self.m1_real_mu103_init() {
            return;
        }
        let Some(mut st) = self.m1_real_mu103.take() else {
            return;
        };
        if st.stopped {
            // 冻结的是位移，不是战斗：WE810 火控/已发弹体照旧每 tick 驱动。
            self.m1_real_drive_we810(&mut st, dt);
            self.m1_real_mu103 = Some(st);
            return;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        if !owner_alive || !target_alive {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let line = if target_alive {
                format!(
                    "[SLG-WE810 t={:.2}s f={}] {owner_id} 已阵亡 → 停止接近（MU103 第四实例失效；已发 WE810 弹体仍按真实规则推进）",
                    self.battle_elapsed, self.frame
                )
            } else {
                format!(
                    "[SLG-WE810 t={:.2}s f={}] {target_id} 已被真实规则击毁 → {owner_id} 停止接近（共享 HP 账已归零；已发 WE810 弹体继续推进到失效）",
                    self.battle_elapsed, self.frame
                )
            };
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we810(&mut st, dt);
            self.m1_real_mu103 = Some(st);
            return;
        }
        // docs/281：**per-unit 停点** —— MU103 用 `dist <= 3800`（我方设计值，WE810 射程
        // [1000,4000] 内，`< far=5000` 且 `> near=1000`），**不调用** `m1_real_beam_gate` /
        // `step_beam_unit`（MU103 是 UN1530，不是 0x1002 类）。顺序同 MU101/MU100/MU102：先判停，再 tick。
        if dist <= M1_REAL_MU103_STANDOFF {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let inst = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .map(|m| format!("({:.1},{:.1},{:.1})", m[12], m[13], m[14]))
                .unwrap_or_else(|| "无 3D".to_string());
            let line = format!(
                "[SLG-WE810 t={:.2}s f={}] {owner_id} 已推进到自己的停点 {:.0}（WE810 射程 [1000,4000] 内；**我方接近步设计值，非原版数值**）：\
                 d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（同步）→ **停止推进并冻结位姿**（不调用 m1_real_beam_gate / step_beam_unit：MU103 是 UN1530，不是 0x1002 类）；\
                 后续每 tick 仍由真实 WE810 火控（ProfileFireControl，state1 已交接）判定开火/命中",
                self.battle_elapsed,
                self.frame,
                M1_REAL_MU103_STANDOFF,
                dist,
                st.unit.pos[0],
                st.unit.pos[1],
                st.unit.pos[2],
            );
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we810(&mut st, dt);
            self.m1_real_mu103 = Some(st);
            return;
        }
        // 真实 489E50 一帧（UN1530 的 far=5000/near=1000/A=25 真值）+ 47EAA0 宏观步（速度位移/燃料）。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0, // MU201 静止
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        let aw_state = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => 1,
            TaskAction::FullThrottle => 2,
            _ => 0,
        };
        if aw_state != 0 {
            st.aw_state = aw_state;
        }
        if aw_state == 1 && st.first_state1.is_none() {
            st.first_state1 = Some((self.frame, dist));
            let line = format!(
                "[SLG-WE810 t={:.2}s f={}] {owner_id} 进入 state1（489E50 TRANSITION / Spare；dist {:.1} < far=5000，UN1530 真表）：\
                 由 state1 交接 WE810 火控（aw_state=1）；继续接近到停点 {:.0}",
                self.battle_elapsed, self.frame, dist, M1_REAL_MU103_STANDOFF
            );
            println!("{line}");
            self.push_log(line);
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        self.m1_real_drive_we810(&mut st, dt);
        self.m1_real_mu103 = Some(st);
    }

    /// docs/281：一次性建立 MU103 第四实例（真实 UN1530 机动 + 坐标桥 + WE810 运行态）。
    /// 前置：第四实例开关开（默认 false）+ 0x0111 + MU103 已下攻击令 + 读到 `FRIENDLY01`/`ENEMY01` au 帧。
    #[cfg(feature = "slg-real")]
    fn m1_real_mu103_init(&mut self) -> bool {
        if self.m1_real_mu103.is_some() {
            return true;
        }
        if !self.m1_real_mu103_route() {
            return false;
        }
        let Some((owner_id, target_id)) = m1_real_we810_for_payload(self.payload) else {
            return false;
        };
        let Some((owner_rows, target_rows)) = self.m1_real_mu103_au else {
            return false;
        };
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        // docs/281 真表 `#110..#134`：UN1530（不是 UN1001/UN1002/UN1004 的替身）。
        let unit = super::r#move::MotionUnitState::un1530_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = super::r#move::len3([
            target_pos[0] - unit.pos[0],
            target_pos[1] - unit.pos[1],
            target_pos[2] - unit.pos[2],
        ]);
        // ---- 目标坐标桥：MU201 的规则层 pos/matrix 同步 au 帧 ENEMY01（幂等）----
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        // ---- 坐标桥（只做一次）：MU103 规则层 pos/matrix → au 帧 FRIENDLY01，3D 实例同点 ----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(owner_id, unit.rot, unit.pos);
        }
        let weapon = self.m1_real_build_we810(owner_idx, target_idx, owner_id, target_id);
        let spec = unit.spec;
        let line = format!(
            "[SLG-WE810] setup（MU103 第四实例；默认关开关 M1_ENABLE_MU103_WE810 仅由测试夹具打开）：{owner_id}→{target_id}｜\
             真实 UN1530 机动表 #110..#134：normal {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ spare {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ \
             A={:.0} / fuel_per_1000={} / far={:.0} / near={:.0} / type_1000=true｜\
             坐标桥：{owner_id} au=({:.1},{:.1},{:.1}) → {target_id} au=({:.1},{:.1},{:.1})，初始距离 {:.3}｜\
             停点 {:.0}（**我方接近步设计值，非原版数值**；WE810 射程 [1000,4000] 内，< far=5000）｜\
             占位让位：{owner_id} 不再作为占位攻击者；{target_id} 仍只由真实规则结算（共享同一份 HP 账）｜\
             **不调用** m1_real_beam_gate / step_beam_unit（MU103 是 UN1530，不是 0x1002 类）｜\
             owner_type=0x1000（PI1000） / special_weapon64=false / owner_rng_threshold_sum 取 CombatStats（零成长 0.20 < 1.0 → E+68/E+72 非确定，按既有 1/1 替代分支）｜\
             日志为事件级（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / EXPIRE / 击毁），无逐帧/逐候选/周期汇总",
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.fuel_per_1000,
            spec.far,
            spec.near,
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            M1_REAL_MU103_STANDOFF,
        );
        println!("{line}");
        self.push_log(line);
        self.m1_real_mu103 = Some(M1RealMu103 {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            aw_state: 0,
            weapon,
            first_state1: None,
            stopped_at: None,
        });
        true
    }

    /// docs/281：为 MU103 建 **WE810 运行态**（`ProfileFireControl::from_profile(WE810_SLOT, WE810)` +
    /// `WeaponShots` + 目标真实包围球/系数 + `DamageGate`）。真实骨架 `ou17A_frame.x` 的
    /// `ou17_Turret_01` / `muzzle01_1` / `muzzle01_2` / `muzzle01_3`。任一前置不可用 → 只记一条
    /// 事件级日志 + None（不压任何数值）。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_we810(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M1RealWe810> {
        use super::weapon::{
            class_selector_bit, class_selector_for_code, ProfileFireControl, SkeletonFrames, WE810,
            WE810_CLASS_MASK, WE810_MUZZLE_FRAMES, WE810_SLOT, WE810_TURRET_FRAME, WE810_UNIT_SKELETON,
        };
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE810] 未启用（默认局 MU103 第四实例）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE810 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE810] 未启用（默认局 MU103 第四实例）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE810 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_class = self.units[target_idx].class_code.clone();
        let Some(target_class_selector) = class_selector_for_code(&target_class) else {
            let line = format!(
                "[SLG-WE810] 未启用（默认局 MU103 第四实例）：目标类码 {target_class:?} 不在选择表映射（CL11/CL12/CL13）→ WE810 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let bit = class_selector_bit(target_class_selector);
        if (bit & WE810_CLASS_MASK) == 0 {
            let line = format!(
                "[SLG-WE810] 未启用（默认局 MU103 第四实例）：目标 {target_class}→选择表索引 {target_class_selector}→位值 {bit} 与 WE810 mask 0x{WE810_CLASS_MASK:X} 不匹配 → WE810 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        }
        let skeleton = match Assets::open_default()
            .and_then(|a| a.read_path(WE810_UNIT_SKELETON).map_err(|e| format!("读不到 {WE810_UNIT_SKELETON}：{e}")))
            .and_then(|bytes| SkeletonFrames::from_x_bytes(&bytes))
        {
            Ok(s) => s,
            Err(e) => {
                let line = format!(
                    "[SLG-WE810] 未启用（默认局 MU103 第四实例）：{e} → {owner_id} 的 WE810 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        };
        for name in [
            WE810_TURRET_FRAME,
            WE810_MUZZLE_FRAMES[0],
            WE810_MUZZLE_FRAMES[1],
            WE810_MUZZLE_FRAMES[2],
        ] {
            if skeleton.get(name).is_none() {
                let line = format!(
                    "[SLG-WE810] 未启用（默认局 MU103 第四实例）：{WE810_UNIT_SKELETON} 缺少命名帧 {name} → WE810 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        }
        let target_sphere = super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let src = super::weapon_shot::We200SourceCoeffs {
            sp_ratio_a564: owner_combat.sp_ratio,
            a960: owner_combat.a960,
            a964: owner_combat.a964,
            a968: owner_combat.a968,
            attack_a988: owner_combat.attack,
        };
        let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
        let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
        let raw = super::weapon_shot::raw_4751e0_with(1, 1, WE810.power, &src, &target_coeffs, v53);
        let dmg = super::weapon_shot::damage_4751e0_int(raw);
        let fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
        let initial_cooldown = fc.cooldown;
        let initial_preheat = fc.preheat;
        let initial_timers = fc.timers.clone();
        let tgt_hp = self.units[target_idx].hp;
        let tgt_max = self.units[target_idx].max_hp;
        let line = format!(
            "[SLG-WE810] setup（默认可玩流程第四实例；默认关开关仅由测试夹具打开）：{owner_id} 槽0 真实 WE810「电磁轨道炮」→ {target_id}｜\
             真实骨架 {WE810_UNIT_SKELETON}（{} 命名帧；turret={WE810_TURRET_FRAME}、muzzles={}/{}/{} 均在）｜\
             真实 Wepon1.idx WE810：{} 管 / 错峰 +52={:.2}s（三管同帧齐射）/ cooldown +168={:.2}s / power +172={:.0} / fuel +180={} / speed +184={:.0} / \
             lead_max +216={:.1}s / tol +152={:.0}° / spread +156={:.0}° / range [{:.0},{:.0}] / mask 0x{:X} / turn +188={:.0}｜\
             炮塔 +24={:.0}°/s、水平限位 +28={:.0}°、垂直上限 +32={:.0}° / 下限 +36={:.0}°（479560 会真的转；容差 3°）｜\
             目标 {target_id}（{}）{target_class}→选择表索引 {target_class_selector}→位值 {bit}；& mask = {} 通过｜\
             4751E0：v53={v53:.3} raw(1/1)={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；**不写死伤害**）｜\
             owner_type=0x1000（PI1000）/ special_weapon64=false / owner_rng_threshold_sum={rng_sum:.2}（CombatStats 实取；< 1.0 → 非确定，既有政策走 1/1 替代分支，rng_substituted=true；不声称原版必然 1/1）｜\
             真实目标包围球（真实模型顶点 × 当前世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.3}；{target_id} HP {tgt_hp}/{tgt_max}｜\
             ProfileFireControl::from_profile(WE810_SLOT, WE810) + WeaponShots + DamageGate（与 WE810 切片同一内核，未调任何数值）｜\
             **日志为事件级**（setup / state1 / 停进 / 每发 FIRE / 每发 HIT / 每发 EXPIRE / 击毁）",
            skeleton.len(),
            WE810_MUZZLE_FRAMES[0],
            WE810_MUZZLE_FRAMES[1],
            WE810_MUZZLE_FRAMES[2],
            WE810.barrel_count,
            WE810.stagger,
            WE810.cooldown,
            WE810.power,
            WE810.fuel_cost,
            WE810.bullet_speed,
            WE810.lead_max,
            WE810.tolerance_rad.to_degrees(),
            WE810.spread_rad.to_degrees(),
            WE810.min_range,
            WE810.max_range,
            WE810.class_mask,
            WE810.turn_rate,
            WE810.turret_rate.to_degrees(),
            WE810.turret_yaw_limit.to_degrees(),
            WE810.turret_pitch_hi.to_degrees(),
            WE810.turret_pitch_lo.to_degrees(),
            self.units[target_idx].un_type,
            bit & WE810_CLASS_MASK,
            sb.center[0],
            sb.center[1],
            sb.center[2],
            sb.radius,
        );
        println!("{line}");
        self.push_log(line);
        Some(M1RealWe810 {
            fc,
            skeleton,
            target_class_selector,
            target_class_code: target_class.trim().to_owned(),
            stats: super::weapon::WeaponStats::default(),
            initial_cooldown,
            initial_preheat,
            initial_timers,
            initial_fuel: self.units[owner_idx].fuel,
            shots: super::weapon_shot::WeaponShots::default(),
            target_sphere,
            target_coeffs,
            // 4751E0 扣血门：与 WE200/WE100/WE400 同一份取证值（ctx+8852=0 / T+1440 bit0x20 / T+1180=0）。
            damage_gate: super::weapon_shot::DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 },
            logged_ends: 0,
            killed_by: None,
            min_theta_deg: [f32::INFINITY; 3],
            first_fire_frame: None,
            slew_turned_ticks: 0,
            first_candidate_theta_deg: None,
            fired_rng_substituted: 0,
            fired_rng_certain: 0,
        })
    }

    /// docs/281：MU103 第四实例的每 tick 驱动（WE810：三管同帧齐射 / 2.0s 冷却 / 1500 弹速移动弹）。
    ///
    /// 顺序同 `m1_real_drive_we100`：**先 `advance` 旧弹**（线段-球 → 4751E0 → 写回
    /// `self.units[MU201].hp` 这一份共享账），**再**在 `aw_state != 0 && 目标存活` 时
    /// `ProfileFireControl::tick`（炮塔/三枪口 = 真实 `ou17A_frame.x` 命名帧 × 本 tick MU103 世界矩阵；
    /// 炮塔按 WE810 profile 的 45°/s 经既有 `slew_turret_479560` 转向）；每个 `fired` 候选 →
    /// `spawn_from_profile_candidate(..., &WE810, ...)`（真实 WE810 profile 事件）。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_we810(&mut self, st: &mut M1RealMu103, dt: f32) {
        let Some(mut w) = st.weapon.take() else {
            return;
        };
        let owner_idx = st.owner_idx;
        let target_idx = st.target_idx;
        let frame = self.frame;
        let state = st.aw_state;
        let owner_id = self.units[owner_idx].mu_id.clone();
        let target_id = self.units[target_idx].mu_id.clone();
        // ---- 1) 先推进已存在的 WE810 弹体 ----
        if w.shots.active_count() > 0 {
            use super::weapon_shot::ShotTargetState;
            let mut tgt_state = ShotTargetState {
                alive: self.units[target_idx].alive,
                sphere: w.target_sphere,
                hp: self.units[target_idx].hp,
                max_hp: self.units[target_idx].max_hp,
            };
            let hits = w.shots.advance(dt, frame, state, &mut tgt_state, &w.damage_gate, None);
            self.units[target_idx].hp = tgt_state.hp.max(0);
            let t_hit = self.battle_elapsed;
            if !tgt_state.alive && self.units[target_idx].alive {
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                    self.ef_destroyed_by_aw += 1;
                }
                w.killed_by = Some("WE810");
            }
            for h in &hits {
                let msg = format!(
                    "[SLG-WE810 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | \
                     线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球 debug 近似，非原版 CShot 几何碰撞）| \
                     4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                     HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，与 MU101/0x1002/WE200/WE100/WE400 同一份）；4751E0 真值、未调任何数值",
                    t_hit,
                    frame,
                    h.state,
                    h.shot_id,
                    h.slot,
                    h.barrel,
                    h.age,
                    h.speed,
                    h.traveled,
                    h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                    h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                    h.target_center[0], h.target_center[1], h.target_center[2],
                    h.target_radius,
                    h.self_radius,
                    h.closest_distance,
                    h.hp_ratio,
                    h.v53,
                    h.sp_ratio_a564,
                    h.power,
                    h.attack_a988,
                    h.a964,
                    h.e68,
                    h.e72,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    h.raw,
                    h.dmg,
                    h.hp_before,
                    h.hp_after,
                    h.gate_open,
                    h.hp_applied,
                    h.killed,
                );
                println!("{msg}");
                self.push_log(msg);
                if h.killed {
                    let kmsg = format!(
                        "[SLG-WE810 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽0 真实 WE810「电磁轨道炮」命中击毁（HP {}→0；4751E0 真值；普通武器链 478A80→结构体弹体→真实模型包围球近似命中，**不是** 0x1002 光束）",
                        t_hit, frame, h.hp_before
                    );
                    println!("{kmsg}");
                    self.push_log(kmsg);
                }
            }
            let total_ends = w.shots.end_log.len();
            let mut from = w.logged_ends.min(total_ends);
            while from < total_ends {
                let (id, end) = w.shots.end_log[from];
                from += 1;
                let sh = w.shots.shots.iter().find(|s| s.id == id);
                let emsg = format!(
                    "[SLG-WE810 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（射程/寿命/目标死亡；不结算伤害）",
                    t_hit,
                    frame,
                    state,
                    id,
                    end.label(),
                    sh.map_or(0.0, |s| s.age),
                    sh.map_or(0.0, |s| s.traveled),
                    sh.map_or(0.0, |s| s.pos[0]),
                    sh.map_or(0.0, |s| s.pos[1]),
                    sh.map_or(0.0, |s| s.pos[2]),
                    end.label(),
                );
                println!("{emsg}");
                self.push_log(emsg);
            }
            w.logged_ends = total_ends;
        }
        // ---- 2) 再驱动 WE810 火控（仅 state != 0 且目标存活）----
        let target_alive = self.units[target_idx].alive;
        if state != 0 && target_alive {
            use super::weapon::{
                frame_pose, mat4_mul, ProfileTickInputs, WeaponTarget, OWNER_TYPE_MU103,
                WE810, WE810_MUZZLE_FRAMES, WE810_TURRET_FRAME, WE810_UNIT_SKELETON,
            };
            let Some(src) = self.units[owner_idx].combat.as_ref().map(|oc| {
                super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: oc.sp_ratio,
                    a960: oc.a960,
                    a964: oc.a964,
                    a968: oc.a968,
                    attack_a988: oc.attack,
                }
            }) else {
                st.weapon = Some(w);
                return;
            };
            // 单位世界矩阵 = 3D 实例当前帧（读不到才用移动子集拼）；与 WE200/WE670/WE100/WE400 同法。
            let owner_rows = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .unwrap_or_else(|| m2approach_unit_world_rows(&st.unit));
            let turret_local = w
                .skeleton
                .get(WE810_TURRET_FRAME)
                .expect("m1_real_build_we810 已校验 turret 帧存在");
            let muzzle_locals = [
                w.skeleton.get(WE810_MUZZLE_FRAMES[0]).expect("已校验 muzzle01_1 帧存在"),
                w.skeleton.get(WE810_MUZZLE_FRAMES[1]).expect("已校验 muzzle01_2 帧存在"),
                w.skeleton.get(WE810_MUZZLE_FRAMES[2]).expect("已校验 muzzle01_3 帧存在"),
            ];
            let turret_world = mat4_mul(&turret_local, &owner_rows);
            let muzzle_worlds = [
                mat4_mul(&muzzle_locals[0], &owner_rows),
                mat4_mul(&muzzle_locals[1], &owner_rows),
                mat4_mul(&muzzle_locals[2], &owner_rows),
            ];
            let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
            let inputs = ProfileTickInputs {
                turret: frame_pose(&turret_world),
                muzzles: muzzle_worlds.iter().map(frame_pose).collect(),
                target: WeaponTarget {
                    pos: st.target_pos,
                    speed: 0.0, // MU201 静止
                    forward: st.target_forward,
                    class_selector: w.target_class_selector,
                    target_1192_positive: target_alive,
                },
                // docs/277 §1.3：MU103 = PI1000 → unit+432 = 0x1000（活目标照常放行）。
                owner_type: OWNER_TYPE_MU103,
                paused_448: false,
                paused_452: false,
                special_weapon64: false, // WE810 +64=0x810 != ctx+24=0x104
                fuel: self.units[owner_idx].fuel,
                fire_gate_closed: false,
                owner_rng_threshold_sum: rng_sum,
            };
            let tick = w.fc.tick(&inputs, dt);
            if tick.slew.turned {
                w.slew_turned_ticks = w.slew_turned_ticks.saturating_add(1);
            }
            if w.first_candidate_theta_deg.is_none() && !tick.candidates.is_empty() {
                let mut th = [f32::INFINITY; 3];
                for c in &tick.candidates {
                    if c.barrel < 3 {
                        th[c.barrel] = c.theta_deg;
                    }
                }
                w.first_candidate_theta_deg = Some(th);
            }
            if tick.fuel_after != tick.fuel_before {
                self.units[owner_idx].fuel = tick.fuel_after;
                st.unit.fuel = tick.fuel_after;
            }
            w.stats.record_parts(tick.reloaded, tick.reload_block, &tick.candidates, state, frame);
            for c in &tick.candidates {
                if c.barrel < 3 {
                    w.min_theta_deg[c.barrel] = w.min_theta_deg[c.barrel].min(c.theta_deg);
                }
            }
            let tgt_coeffs = w.target_coeffs;
            let v53 = super::weapon_shot::v53_coeff(1.0, tgt_coeffs.t952, None).unwrap_or(1.0);
            for c in tick.candidates.iter().filter(|c| c.fired) {
                if c.rng_substituted {
                    w.fired_rng_substituted = w.fired_rng_substituted.saturating_add(1);
                }
                if c.rng_flags_certain {
                    w.fired_rng_certain = w.fired_rng_certain.saturating_add(1);
                }
                let Some(id) = w.shots.spawn_from_profile_candidate(
                    c,
                    frame,
                    &WE810,
                    &src,
                    &tgt_coeffs,
                    c.barrel as u16,
                ) else {
                    continue;
                };
                if w.first_fire_frame.is_none() {
                    w.first_fire_frame = Some(frame);
                }
                let raw = super::weapon_shot::raw_4751e0_with(
                    c.e68,
                    c.e72,
                    WE810.power,
                    &src,
                    &tgt_coeffs,
                    v53,
                );
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let msg = format!(
                    "[SLG-WE810 t={:.2}s f={} state={} FIRE] shot={id} slot={} barrel={} | θ={:.4}°（tol +152={:.1}°）/ range={:.2}（turret→target；WE810 [{:.0},{:.0}] 含端点）/ aim=({:.3},{:.3},{:.3}) / muzzlePos=({:.3},{:.3},{:.3}) dir=({:.4},{:.4},{:.4}) | \
                     E+0={} E+8={:.0} E+16={} E+20={:.0} E+48={:.1} E+68={} E+72={} | 4751E0：raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；1/1 替代分支）| \
                     fuel {}→{}（WE810 +180=5/发）cooldown→{:.2} | owner_type=0x1000 / special_weapon64=false / rng_threshold_sum={rng_sum:.2}（< 1.0 → E+68/E+72 非确定；rng_substituted={}，不声称原版必然 1/1）| 真实骨架 {WE810_UNIT_SKELETON} 帧 × MU103 世界矩阵｜三管同帧齐射（#306=0）",
                    self.battle_elapsed,
                    frame,
                    state,
                    c.slot,
                    c.barrel,
                    c.theta_deg,
                    c.tolerance_deg,
                    c.range,
                    WE810.min_range,
                    WE810.max_range,
                    c.aim[0], c.aim[1], c.aim[2],
                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                    WE810.code,
                    WE810.power,
                    WE810.fuel_cost,
                    WE810.bullet_speed,
                    WE810.lead_max,
                    c.e68,
                    c.e72,
                    c.fuel_before,
                    c.fuel_after,
                    tick.cooldown_after,
                    c.rng_substituted,
                );
                println!("{msg}");
                self.push_log(msg);
            }
        }
        st.weapon = Some(w);
    }

    // =====================================================================
    // docs/282（Round128）+ docs/283（Round129），`slg-real`：WE821 家族
    //   MU104 第五实例 / MU105 第六实例 —— per-owner Vec + 共享开关 M1_ENABLE_MU104_WE821
    // =====================================================================

    /// docs/283：某个 WE821 owner 是否可建态/可驱动。共享开关默认关 → 恒 false。
    #[cfg(feature = "slg-real")]
    fn m1_real_we821_route_for(&self, owner_id: &str) -> bool {
        // 仅单测夹具「只有 MU100 / MU102 / MU103 真实」：WE821 家族不建态。
        #[cfg(all(feature = "slg-real", test))]
        {
            if self.m1_mu100_only_fixture || self.m1_mu102_only_fixture || self.m1_mu103_only_fixture {
                return false;
            }
            if self.m1_mu202_only_fixture || self.m1_mu206_only_fixture {
                return false;
            }
            // 「只有 MU104 真实」/「只有 MU105 真实」夹具：只留各自那一个 owner（默认局两者恒 false）。
            if self.m1_mu104_only_fixture && owner_id != "MU104" {
                return false;
            }
            if self.m1_mu105_only_fixture && owner_id != "MU105" {
                return false;
            }
        }
        if !self.m1_mu104_we821_on || self.m1_real_off || self.finished || self.last_code.is_some() {
            return false;
        }
        if self.hud_hp_probe {
            return false;
        }
        let Some(owner) = self.units.iter().find(|u| u.mu_id == owner_id && u.is_aw() && u.alive) else {
            return false;
        };
        if owner.order != ORDER_ATTACK {
            return false;
        }
        #[cfg(feature = "debug-tools")]
        {
            if self.debug_m2approach.is_some()
                || self.debug_beam_only
                || self.debug_m2battle
                || self.debug_hold_kill_finish
            {
                return false;
            }
        }
        true
    }

    /// docs/282/283：WE821 家族已建态的所有 owner 下标（占位让位用）。默认关 → 空表。
    #[cfg(feature = "slg-real")]
    fn m1_real_we821_owner_idxs(&self) -> Vec<usize> {
        self.m1_real_we821.iter().map(|s| s.owner_idx).collect()
    }

    /// docs/282/283：每 tick 驱动 WE821 家族（`step_units` 在 `m1_real_mu103_step` 之后调用）。
    /// 默认关 → 空操作。表顺序（MU104 → MU105）：各自惰性建态；同一 tick 内先驱动的 owner
    /// 对共享 `units[MU201].hp` 的结算对后驱动的 owner 立即可见。
    #[cfg(feature = "slg-real")]
    fn m1_real_we821_step(&mut self, dt: f32) {
        let pairs = m1_real_we821_pairs_for_payload(self.payload);
        for (owner_id, _) in pairs {
            let already = self
                .m1_real_we821
                .iter()
                .any(|s| self.units[s.owner_idx].mu_id == owner_id);
            if !already {
                self.m1_real_we821_init(owner_id);
            }
        }
        if self.m1_real_we821.is_empty() {
            return;
        }
        let mut pending = std::mem::take(&mut self.m1_real_we821);
        let mut stepped = Vec::with_capacity(pending.len());
        while !pending.is_empty() {
            let st = pending.remove(0);
            let st = self.m1_real_we821_step_one(st, dt);
            stepped.push(st);
        }
        self.m1_real_we821 = stepped;
    }

    /// docs/282/283：驱动一个 WE821 owner（原 Round128 `m1_real_mu104_step` 主体，逐字保留语义；
    /// 只有 owner 名字/自己的停点/日志标签按 per-owner 取）。
    #[cfg(feature = "slg-real")]
    fn m1_real_we821_step_one(&mut self, mut st: M1RealWe821Owner, dt: f32) -> M1RealWe821Owner {
        use super::r#move::{advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction};

        if st.stopped {
            // 冻结的是位移，不是战斗：WE821 火控/在飞导弹照旧每 tick 驱动。
            self.m1_real_drive_we821(&mut st, dt);
            return st;
        }
        let owner_id = self.units[st.owner_idx].mu_id.clone();
        let target_id = self.units[st.target_idx].mu_id.clone();
        let label = m1_real_we821_label(&owner_id);
        let standoff = m1_real_standoff_for_owner(&owner_id).unwrap_or(M1_REAL_MU104_STANDOFF);
        let owner_alive = self.units[st.owner_idx].alive;
        let target_alive = self.units[st.target_idx].alive;
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        if !owner_alive || !target_alive {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let line = if target_alive {
                format!(
                    "[SLG-WE821 t={:.2}s f={}] {owner_id} 已阵亡 → 停止接近（{label}失效；在飞 WE821 导弹仍按真实规则推进）",
                    self.battle_elapsed, self.frame
                )
            } else {
                format!(
                    "[SLG-WE821 t={:.2}s f={}] {target_id} 已被真实规则击毁 → {owner_id} 停止接近（共享 HP 账已归零；在飞 WE821 导弹继续推进到失效）",
                    self.battle_elapsed, self.frame
                )
            };
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we821(&mut st, dt);
            return st;
        }
        // docs/282/283：**per-unit 停点** —— MU104/MU105 都用 `dist <= 3800`（我方设计值，WE821 射程
        // [2000,4000] 内，`< far=4000` 且 `> near=500`），**不调用** `m1_real_beam_gate` /
        // `step_beam_unit`（UN1520，不是 0x1002 类）。
        if dist <= standoff {
            st.stopped = true;
            st.stopped_at = Some((self.frame, dist));
            let inst = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .map(|m| format!("({:.1},{:.1},{:.1})", m[12], m[13], m[14]))
                .unwrap_or_else(|| "无 3D".to_string());
            let line = format!(
                "[SLG-WE821 t={:.2}s f={}] {owner_id} 已推进到自己的停点 {:.0}（WE821 射程 [2000,4000] 内；**我方接近步设计值，非原版数值**）：\
                 d={:.1}；规则层 P=({:.1},{:.1},{:.1})，3D 实例 P={inst}（同步）→ **停止推进并冻结位姿**（不调用 m1_real_beam_gate / step_beam_unit：{owner_id} 是 UN1520，不是 0x1002 类）；\
                 后续每 tick 仍由真实 WE821 火控（ProfileFireControl，state1 已交接）判定开火/制导弹体飞行命中",
                self.battle_elapsed,
                self.frame,
                standoff,
                dist,
                st.unit.pos[0],
                st.unit.pos[1],
                st.unit.pos[2],
            );
            println!("{line}");
            self.push_log(line);
            self.m1_real_drive_we821(&mut st, dt);
            return st;
        }
        // 真实 489E50 一帧（UN1520 的 far=4000/near=500/A=40 真值）+ 47EAA0 宏观步。
        let target = MoveTarget {
            pos: st.target_pos,
            speed: 0.0, // MU201 静止
            forward: st.target_forward,
            valid: true,
            flag_48: 0.0,
        };
        let step = tick_489e50(&mut st.task, &mut st.unit, &target, dt);
        let aw_state = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => 1,
            TaskAction::FullThrottle => 2,
            _ => 0,
        };
        if aw_state != 0 {
            st.aw_state = aw_state;
        }
        if aw_state == 1 && st.first_state1.is_none() {
            st.first_state1 = Some((self.frame, dist));
            let line = format!(
                "[SLG-WE821 t={:.2}s f={}] {owner_id} 进入 state1（489E50 TRANSITION / Spare；dist {:.1} < far=4000，UN1520 真表）：\
                 由 state1 交接 WE821 火控（aw_state=1）；继续接近到停点 {:.0}",
                self.battle_elapsed, self.frame, dist, standoff
            );
            println!("{line}");
            self.push_log(line);
        }
        let _ = advance_motion_47eaa0(&mut st.unit, dt);
        st.frames = st.frames.saturating_add(1);
        // 写回规则层（pos + 3×3 朝向 + 平移 + 燃料）+ 3D 实例世界矩阵。
        self.units[st.owner_idx].pos = st.unit.pos;
        self.units[st.owner_idx].fuel = st.unit.fuel;
        {
            let m = &mut self.units[st.owner_idx];
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = st.unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = st.unit.pos[0];
            m.matrix[13] = st.unit.pos[1];
            m.matrix[14] = st.unit.pos[2];
            m.matrix[15] = 1.0;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(&owner_id, st.unit.rot, st.unit.pos);
        }
        self.m1_real_drive_we821(&mut st, dt);
        st
    }

    /// docs/282/283：一次性建立一个 WE821 owner 实例（真实 UN1520 机动 + 坐标桥 + WE821 运行态）。
    /// `owner_id_wanted` = 表 [`M1_REAL_WE821_PAIRS`] 里的 owner 名（MU104 第五实例 / MU105 第六实例）；
    /// 已建过 → true（幂等）。
    #[cfg(feature = "slg-real")]
    fn m1_real_we821_init(&mut self, owner_id_wanted: &str) -> bool {
        if self
            .m1_real_we821
            .iter()
            .any(|s| self.units[s.owner_idx].mu_id == owner_id_wanted)
        {
            return true;
        }
        if !self.m1_real_we821_route_for(owner_id_wanted) {
            return false;
        }
        let Some((owner_id, target_id)) = m1_real_we821_pairs_for_payload(self.payload)
            .into_iter()
            .find(|(owner, _)| *owner == owner_id_wanted)
        else {
            return false;
        };
        let Some((_, _, owner_rows, target_rows)) = self
            .m1_real_we821_au
            .iter()
            .find(|(owner, _, _, _)| *owner == owner_id)
            .copied()
        else {
            return false;
        };
        let Some(owner_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive)
        else {
            return false;
        };
        let Some(target_idx) = self
            .units
            .iter()
            .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive)
        else {
            return false;
        };
        let fuel = self.units[owner_idx].fuel;
        // docs/282 真表 `#110..#134`：UN1520（斯帕德级，不是 UN1001/1002/1004/1530 的替身）。
        let unit = super::r#move::MotionUnitState::un1520_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = super::r#move::len3([
            target_pos[0] - unit.pos[0],
            target_pos[1] - unit.pos[1],
            target_pos[2] - unit.pos[2],
        ]);
        // ---- 目标坐标桥：MU201 的规则层 pos/matrix 同步 au 帧 ENEMY01（幂等）----
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        // ---- 坐标桥（每个 owner 只做一次）：规则层 pos/matrix → 自己的 au 帧（MU104=FRIENDLY02 / MU105=FRIENDLY03），3D 实例同点 ----
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(target_id.to_owned());
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(owner_id, unit.rot, unit.pos);
        }
        let weapon = self.m1_real_build_we821(owner_idx, target_idx, owner_id, target_id);
        let spec = unit.spec;
        let label = m1_real_we821_label(owner_id);
        let standoff = m1_real_standoff_for_owner(owner_id).unwrap_or(M1_REAL_MU104_STANDOFF);
        let line = format!(
            "[SLG-WE821] setup（{label}；默认关开关 M1_ENABLE_MU104_WE821 仅由测试夹具打开）：{owner_id}→{target_id}｜\
             真实 UN1520 机动表 #110..#134：normal {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ spare {:.0}..{:.0}（ω {:.0}°→{:.0}°）/ \
             A={:.0} / fuel_per_1000={} / far={:.0} / near={:.0} / type_1000=true｜\
             坐标桥：{owner_id} au=({:.1},{:.1},{:.1}) → {target_id} au=({:.1},{:.1},{:.1})，初始距离 {:.3}｜\
             停点 {:.0}（**我方接近步设计值，非原版数值**；WE821 射程 [2000,4000] 内，< far=4000）｜\
             占位让位：{owner_id} 不再作为占位攻击者；{target_id} 仍只由真实规则结算（共享同一份 HP 账）｜\
             **不调用** m1_real_beam_gate / step_beam_unit（{owner_id} 是 UN1520，不是 0x1002 类）｜\
             owner_type=0x1500（PI1500） / special_weapon64=false / owner_rng_threshold_sum 取 CombatStats（零成长 0.10 < 1.0 → E+68/E+72 非确定，按既有 1/1 替代分支）｜\
             日志为事件级（setup / state1 / 停进 / 每发 LAUNCH / 每发 HIT / EXPIRE / 击毁），无逐帧/逐候选/周期汇总",
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.fuel_per_1000,
            spec.far,
            spec.near,
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            standoff,
        );
        println!("{line}");
        self.push_log(line);
        self.m1_real_we821.push(M1RealWe821Owner {
            owner_idx,
            target_idx,
            unit,
            task: super::r#move::MoveTask::new(target_pos),
            target_pos,
            target_forward,
            frames: 0,
            stopped: false,
            aw_state: 0,
            weapon,
            first_state1: None,
            stopped_at: None,
        });
        true
    }

    /// docs/282：为 MU104 建 **WE821 运行态**（`ProfileFireControl::from_profile(WE821_SLOT, WE821)` +
    /// **`We821Missiles`（制导弹体）** + 目标真实包围球/系数 + `DamageGate`）。真实骨架
    /// `ou22A_frame.x` 的 `ou22_Turret_01` / `muzzle01_1` / `muzzle01_2`。任一前置不可用 → 只记一条
    /// 事件级日志 + None（不压任何数值）。
    #[cfg(feature = "slg-real")]
    fn m1_real_build_we821(
        &mut self,
        owner_idx: usize,
        target_idx: usize,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M1RealWe821> {
        use super::weapon::{
            class_selector_bit, class_selector_for_code, ProfileFireControl, SkeletonFrames, WE821,
            WE821_CLASS_MASK, WE821_MUZZLE_FRAMES, WE821_SLOT, WE821_TURRET_FRAME, WE821_UNIT_SKELETON,
        };
        let ordinal = m1_real_we821_ordinal(owner_id);
        let label = m1_real_we821_label(owner_id);
        let Some(sb) = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(target_id))
        else {
            let line = format!(
                "[SLG-WE821] 未启用（默认局 {label}）：取不到 {target_id} 真实模型包围球 → {owner_id} 的 WE821 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let (Some(owner_combat), Some(target_combat)) = (
            self.units[owner_idx].combat.clone(),
            self.units[target_idx].combat.clone(),
        ) else {
            let line = format!(
                "[SLG-WE821] 未启用（默认局 {label}）：{owner_id}/{target_id} 的 CombatStats 不可用（机师系数缺失）→ WE821 不开火（不压任何数值）"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let target_class = self.units[target_idx].class_code.clone();
        let Some(target_class_selector) = class_selector_for_code(&target_class) else {
            let line = format!(
                "[SLG-WE821] 未启用（默认局 {label}）：目标类码 {target_class:?} 不在选择表映射（CL11/CL12/CL13）→ WE821 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        };
        let bit = class_selector_bit(target_class_selector);
        if (bit & WE821_CLASS_MASK) == 0 {
            let line = format!(
                "[SLG-WE821] 未启用（默认局 {label}）：目标 {target_class}→选择表索引 {target_class_selector}→位值 {bit} 与 WE821 mask 0x{WE821_CLASS_MASK:X} 不匹配 → WE821 不开火"
            );
            println!("{line}");
            self.push_log(line);
            return None;
        }
        let skeleton = match Assets::open_default()
            .and_then(|a| a.read_path(WE821_UNIT_SKELETON).map_err(|e| format!("读不到 {WE821_UNIT_SKELETON}：{e}")))
            .and_then(|bytes| SkeletonFrames::from_x_bytes(&bytes))
        {
            Ok(s) => s,
            Err(e) => {
                let line = format!(
                    "[SLG-WE821] 未启用（默认局 {label}）：{e} → {owner_id} 的 WE821 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        };
        for name in [
            WE821_TURRET_FRAME,
            WE821_MUZZLE_FRAMES[0],
            WE821_MUZZLE_FRAMES[1],
        ] {
            if skeleton.get(name).is_none() {
                let line = format!(
                    "[SLG-WE821] 未启用（默认局 {label}）：{WE821_UNIT_SKELETON} 缺少命名帧 {name} → WE821 不开火（不压任何数值）"
                );
                println!("{line}");
                self.push_log(line);
                return None;
            }
        }
        let target_sphere = super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
        let target_coeffs = super::weapon_shot::We200TargetCoeffs {
            sp_ratio_t564: target_combat.sp_ratio,
            armor_t948: target_combat.armor,
            defense_t980: target_combat.defense,
            t952: target_combat.t952,
        };
        let src = super::weapon_shot::We200SourceCoeffs {
            sp_ratio_a564: owner_combat.sp_ratio,
            a960: owner_combat.a960,
            a964: owner_combat.a964,
            a968: owner_combat.a968,
            attack_a988: owner_combat.attack,
        };
        let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
        let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
        let raw = super::weapon_shot::raw_4751e0_with(1, 1, WE821.power, &src, &target_coeffs, v53);
        let dmg = super::weapon_shot::damage_4751e0_int(raw);
        let fc = ProfileFireControl::from_profile(WE821_SLOT, WE821);
        let initial_cooldown = fc.cooldown;
        let initial_preheat = fc.preheat;
        let initial_timers = fc.timers.clone();
        let tgt_hp = self.units[target_idx].hp;
        let tgt_max = self.units[target_idx].max_hp;
        let line = format!(
            "[SLG-WE821] setup（默认可玩流程{ordinal}；默认关开关仅由测试夹具打开）：{owner_id} 槽0 真实 WE821「反舰导弹」→ {target_id}｜\
             真实骨架 {WE821_UNIT_SKELETON}（{} 命名帧；turret={WE821_TURRET_FRAME}、muzzles={}/{} 均在）｜\
             真实 Wepon1.idx WE821：{} 管 / 错峰 +52={:.2}s / cooldown +168={:.2}s / power +172={:.0} / fuel +180={} / speed +184={:.0} / \
             lead_max +216={:.1}s / tol +152={:.0}° / spread +156={:.0}° / range [{:.0},{:.0}] / mask 0x{:X} / turn +188={:.0}°/s｜\
             炮塔 +24={:.0}°/s、限位全 0（479560 立即返回，炮塔不转）｜\
             目标 {target_id}（{}）{target_class}→选择表索引 {target_class_selector}→位值 {bit}；& mask = {} 通过｜\
             4751E0：v53={v53:.3} raw(1/1)={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；**不写死伤害**）｜\
             owner_type=0x1500（PI1500）/ special_weapon64=false / owner_rng_threshold_sum={rng_sum:.2}（CombatStats 实取；< 1.0 → 非确定，既有政策走 1/1 替代分支，rng_substituted=true；不声称原版必然 1/1）｜\
             真实目标包围球（真实模型顶点 × 当前世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.3}；{target_id} HP {tgt_hp}/{tgt_max}｜\
             ProfileFireControl::from_profile(WE821_SLOT, WE821) + **We821Missiles（制导弹体：初速 300 / 限速 600,300 / ±100/s / 最大转向 20°/s / 前 2/3 寿命制导 / 20s 寿命）** + DamageGate（与 WE821 切片同一内核，未调任何数值）｜\
             **日志为事件级**（setup / state1 / 停进 / 每发 LAUNCH / 每发 HIT / 每发 EXPIRE / 击毁）",
            skeleton.len(),
            WE821_MUZZLE_FRAMES[0],
            WE821_MUZZLE_FRAMES[1],
            WE821.barrel_count,
            WE821.stagger,
            WE821.cooldown,
            WE821.power,
            WE821.fuel_cost,
            WE821.bullet_speed,
            WE821.lead_max,
            WE821.tolerance_rad.to_degrees(),
            WE821.spread_rad.to_degrees(),
            WE821.min_range,
            WE821.max_range,
            WE821.class_mask,
            WE821.turn_rate.to_degrees(),
            WE821.turret_rate.to_degrees(),
            self.units[target_idx].un_type,
            bit & WE821_CLASS_MASK,
            sb.center[0],
            sb.center[1],
            sb.center[2],
            sb.radius,
        );
        println!("{line}");
        self.push_log(line);
        Some(M1RealWe821 {
            fc,
            skeleton,
            target_class_selector,
            target_class_code: target_class.trim().to_owned(),
            stats: super::weapon::WeaponStats::default(),
            initial_cooldown,
            initial_preheat,
            initial_timers,
            initial_fuel: self.units[owner_idx].fuel,
            shots: super::weapon_shot::We821Missiles::default(),
            target_sphere,
            target_coeffs,
            // 4751E0 扣血门：与 WE200/WE202/WE100/WE810 同一份取证值（ctx+8852=0 / T+1440 bit0x20 / T+1180=0）。
            damage_gate: super::weapon_shot::DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 },
            logged_ends: 0,
            killed_by: None,
            min_theta_deg: [f32::INFINITY; 2],
            first_fire_frame: None,
            first_candidate_theta_deg: None,
            fired_rng_substituted: 0,
            fired_rng_certain: 0,
        })
    }

    /// docs/282：MU104 第五实例的每 tick 驱动（WE821：2 管错峰 0.33s / 5.0s 冷却 / 制导导弹）。
    ///
    /// 顺序同 `m1_real_drive_we810`：**先 `advance` 旧导弹**（`We821Missiles::advance` 制导/线段-球
    /// → 4751E0 → 写回 `self.units[MU201].hp` 这一份共享账），**再**在 `aw_state != 0 && 目标存活` 时
    /// `ProfileFireControl::tick`（炮塔/两枪口 = 真实 `ou22A_frame.x` 命名帧 × 本 tick MU104 世界矩阵；
    /// 炮塔全 0 → `slew_turret_479560` 立即返回，不转）；每个 `fired` 候选 →
    /// `We821Missiles::spawn_from_candidate(..., &WE821, ...)`（真实 WE821 profile 事件 → 制导弹体）。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_we821(&mut self, st: &mut M1RealWe821Owner, dt: f32) {
        let Some(mut w) = st.weapon.take() else {
            return;
        };
        let owner_idx = st.owner_idx;
        let target_idx = st.target_idx;
        let frame = self.frame;
        let state = st.aw_state;
        let owner_id = self.units[owner_idx].mu_id.clone();
        let target_id = self.units[target_idx].mu_id.clone();
        // ---- 1) 先推进已存在的 WE821 制导导弹（同 m1_real_drive_aw_weapons 的 WE202 段）----
        if w.shots.active_count() > 0 {
            use super::weapon_shot::{ShotTargetState, ShotEnd};
            let target_alive_now = self.units[target_idx].alive;
            let target_hp_now = self.units[target_idx].hp;
            let target_max_hp_now = self.units[target_idx].max_hp;
            let target_pos_now = st.target_pos;
            let tm = self.units[target_idx].matrix;
            let target_rot = [
                [tm[0], tm[1], tm[2]],
                [tm[4], tm[5], tm[6]],
                [tm[8], tm[9], tm[10]],
            ];
            let mut tgt_state = ShotTargetState {
                alive: target_alive_now,
                sphere: w.target_sphere,
                hp: target_hp_now,
                max_hp: target_max_hp_now,
            };
            let hits = w.shots.advance(
                dt,
                frame,
                state,
                &mut tgt_state,
                target_pos_now,
                target_rot,
                &w.damage_gate,
                None,
            );
            self.units[target_idx].hp = tgt_state.hp.max(0);
            let t_hit = self.battle_elapsed;
            if !tgt_state.alive && self.units[target_idx].alive {
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                    self.ef_destroyed_by_aw += 1;
                }
                w.killed_by = Some("WE821");
            }
            for h in &hits {
                let msg = format!(
                    "[SLG-WE821 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} bornFrame={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) aimPoint=({:.3},{:.3},{:.3}) offsetLocal=({:.3},{:.3},{:.3}) | \
                     线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球 debug 近似，非原版 CShot 几何碰撞；无 AOE/近炸/多目标）| \
                     4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                     HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，与 MU101/0x1002/WE200/WE202/WE810 同一份；共享目标账）；4751E0 真值、未调任何数值；制导段 age<{:.4}s",
                    t_hit,
                    frame,
                    h.state,
                    h.shot_id,
                    h.slot,
                    h.barrel,
                    h.born_frame,
                    h.age,
                    h.speed,
                    h.traveled,
                    h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                    h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                    h.aim_point[0], h.aim_point[1], h.aim_point[2],
                    h.offset_local[0], h.offset_local[1], h.offset_local[2],
                    h.target_center[0], h.target_center[1], h.target_center[2],
                    h.target_radius,
                    h.self_radius,
                    h.closest_distance,
                    h.hp_ratio,
                    h.v53,
                    h.sp_ratio_a564,
                    h.power,
                    h.attack_a988,
                    h.a964,
                    h.e68,
                    h.e72,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    h.raw,
                    h.dmg,
                    h.hp_before,
                    h.hp_after,
                    h.gate_open,
                    h.hp_applied,
                    h.killed,
                    super::weapon_shot::WE821_GUIDANCE_END_AGE,
                );
                println!("{msg}");
                self.push_log(msg);
                if h.killed {
                    let kmsg = format!(
                        "[SLG-WE821 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽0 真实 WE821「反舰导弹」命中击毁（HP {}→0；4751E0 真值；MS2F 制导弹体 We821Missiles 近似命中，**不是** 0x1002 光束）",
                        t_hit, frame, h.hp_before
                    );
                    println!("{kmsg}");
                    self.push_log(kmsg);
                }
            }
            let total_ends = w.shots.end_log.len();
            let mut from = w.logged_ends.min(total_ends);
            while from < total_ends {
                let (id, end) = w.shots.end_log[from];
                from += 1;
                if end == ShotEnd::Hit {
                    continue; // 命中已在 HIT 行记录；EXPIRE 只记未命中结束
                }
                let sh = w.shots.missiles.iter().find(|s| s.id == id);
                let emsg = format!(
                    "[SLG-WE821 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（20s 到寿=age≥20s 或目标死亡；不按累计距离失效——射程只用于火控候选门；不结算伤害；同 WE202 既有近似）",
                    t_hit,
                    frame,
                    state,
                    id,
                    end.label(),
                    sh.map_or(0.0, |s| s.age),
                    sh.map_or(0.0, |s| s.traveled),
                    sh.map_or(0.0, |s| s.pos[0]),
                    sh.map_or(0.0, |s| s.pos[1]),
                    sh.map_or(0.0, |s| s.pos[2]),
                    end.label(),
                );
                println!("{emsg}");
                self.push_log(emsg);
            }
            w.logged_ends = total_ends;
        }
        // ---- 2) 再驱动 WE821 火控（仅 state != 0 且目标存活）----
        let target_alive = self.units[target_idx].alive;
        if state != 0 && target_alive {
            use super::weapon::{
                frame_pose, mat4_mul, ProfileTickInputs, WeaponTarget, OWNER_TYPE_MU104,
                OWNER_TYPE_MU105, WE821, WE821_MUZZLE_FRAMES, WE821_TURRET_FRAME,
                WE821_UNIT_SKELETON,
            };
            let Some(src) = self.units[owner_idx].combat.as_ref().map(|oc| {
                super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: oc.sp_ratio,
                    a960: oc.a960,
                    a964: oc.a964,
                    a968: oc.a968,
                    attack_a988: oc.attack,
                }
            }) else {
                st.weapon = Some(w);
                return;
            };
            // 单位世界矩阵 = 3D 实例当前帧（读不到才用移动子集拼）；与 WE810/WE202 同法。
            let owner_rows = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .unwrap_or_else(|| m2approach_unit_world_rows(&st.unit));
            let turret_local = w
                .skeleton
                .get(WE821_TURRET_FRAME)
                .expect("m1_real_build_we821 已校验 turret 帧存在");
            let muzzle_locals = [
                w.skeleton.get(WE821_MUZZLE_FRAMES[0]).expect("已校验 muzzle01_1 帧存在"),
                w.skeleton.get(WE821_MUZZLE_FRAMES[1]).expect("已校验 muzzle01_2 帧存在"),
            ];
            let turret_world = mat4_mul(&turret_local, &owner_rows);
            let muzzle_worlds = [
                mat4_mul(&muzzle_locals[0], &owner_rows),
                mat4_mul(&muzzle_locals[1], &owner_rows),
            ];
            let rng_sum = src.a968 + src.a960 + src.sp_ratio_a564;
            let inputs = ProfileTickInputs {
                turret: frame_pose(&turret_world),
                muzzles: muzzle_worlds.iter().map(frame_pose).collect(),
                target: WeaponTarget {
                    pos: st.target_pos,
                    speed: 0.0, // MU201 静止
                    forward: st.target_forward,
                    class_selector: w.target_class_selector,
                    target_1192_positive: target_alive,
                },
                // docs/277 §1.3 / docs/283：MU104 与 MU105 = PI1500 → unit+432 = 0x1500（同一值，活目标照常放行）。
                owner_type: if owner_id == "MU105" { OWNER_TYPE_MU105 } else { OWNER_TYPE_MU104 },
                paused_448: false,
                paused_452: false,
                special_weapon64: false, // WE821 +64=0x821 != ctx+24=0x104
                fuel: self.units[owner_idx].fuel,
                fire_gate_closed: false,
                owner_rng_threshold_sum: rng_sum,
            };
            let tick = w.fc.tick(&inputs, dt);
            if w.first_candidate_theta_deg.is_none() && !tick.candidates.is_empty() {
                let mut th = [f32::INFINITY; 2];
                for c in &tick.candidates {
                    if c.barrel < 2 {
                        th[c.barrel] = c.theta_deg;
                    }
                }
                w.first_candidate_theta_deg = Some(th);
            }
            if tick.fuel_after != tick.fuel_before {
                self.units[owner_idx].fuel = tick.fuel_after;
                st.unit.fuel = tick.fuel_after;
            }
            w.stats.record_parts(tick.reloaded, tick.reload_block, &tick.candidates, state, frame);
            for c in &tick.candidates {
                if c.barrel < 2 {
                    w.min_theta_deg[c.barrel] = w.min_theta_deg[c.barrel].min(c.theta_deg);
                }
            }
            let tgt_coeffs = w.target_coeffs;
            let v53 = super::weapon_shot::v53_coeff(1.0, tgt_coeffs.t952, None).unwrap_or(1.0);
            let target_radius = w.target_sphere.radius;
            for c in tick.candidates.iter().filter(|c| c.fired) {
                if c.rng_substituted {
                    w.fired_rng_substituted = w.fired_rng_substituted.saturating_add(1);
                }
                if c.rng_flags_certain {
                    w.fired_rng_certain = w.fired_rng_certain.saturating_add(1);
                }
                let frame_id = w
                    .skeleton
                    .index_of(WE821_MUZZLE_FRAMES[c.barrel.min(1)])
                    .unwrap_or(0);
                let Some(id) = w.shots.spawn_from_candidate(
                    c,
                    frame,
                    &src,
                    &tgt_coeffs,
                    frame_id,
                    target_radius,
                ) else {
                    continue;
                };
                if w.first_fire_frame.is_none() {
                    w.first_fire_frame = Some(frame);
                }
                let off = w
                    .shots
                    .missiles
                    .iter()
                    .find(|m| m.id == id)
                    .map_or([0.0; 3], |m| m.offset_local);
                let raw = super::weapon_shot::raw_4751e0_with(
                    c.e68,
                    c.e72,
                    WE821.power,
                    &src,
                    &tgt_coeffs,
                    v53,
                );
                let dmg = super::weapon_shot::damage_4751e0_int(raw);
                let msg = format!(
                    "[SLG-WE821 t={:.2}s f={} state={} LAUNCH] shot={id} slot={} barrel={} bornFrame={} muzzleFrameId={} | θ={:.4}°（tol +152={:.1}°）/ range={:.2}（turret→target；WE821 [{:.0},{:.0}] 含端点）/ aim=({:.3},{:.3},{:.3}) / muzzlePos=({:.3},{:.3},{:.3}) dir=({:.4},{:.4},{:.4}) up=({:.3},{:.3},{:.3}) | \
                     E+0={} E+8={:.0} E+16={} E+20={:.0} E+48={:.1} E+68={} E+72={} | 4751E0：raw={raw:.4} → dmg={dmg}（同一个 raw_4751e0_with/damage_4751e0_int；1/1 替代分支）| \
                     fuel {}→{}（WE821 +180=1/发）cooldown→{:.2} | owner_type=0x1500 / special_weapon64=false / rng_threshold_sum={rng_sum:.2}（< 1.0 → E+68/E+72 非确定；rng_substituted={}，不声称原版必然 1/1）| 真实骨架 {WE821_UNIT_SKELETON} 帧 × {owner_id} 世界矩阵｜\
                     生成制导弹体 We821Missile（非 748B CShot）：初速 300、限速 [300,600]、±100/s、最大转向 20°/s、前 2/3 寿命≈13.333s 制导、20s 寿命；offsetLocal=({:.4},{:.4},{:.4})（|offset|≤0.5R={:.4}，确定性替身，非原版随机表）；出生 age=0 pos=muzzlePos 本 tick 不前进",
                    self.battle_elapsed,
                    frame,
                    state,
                    c.slot,
                    c.barrel,
                    frame,
                    frame_id,
                    c.theta_deg,
                    c.tolerance_deg,
                    c.range,
                    WE821.min_range,
                    WE821.max_range,
                    c.aim[0], c.aim[1], c.aim[2],
                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                    c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                    WE821.code,
                    WE821.power,
                    WE821.fuel_cost,
                    WE821.bullet_speed,
                    WE821.lead_max,
                    c.e68,
                    c.e72,
                    c.fuel_before,
                    c.fuel_after,
                    tick.cooldown_after,
                    c.rng_substituted,
                    off[0], off[1], off[2],
                    0.5 * target_radius,
                );
                println!("{msg}");
                self.push_log(msg);
            }
        }
        st.weapon = Some(w);
    }

    /// docs/258（`debug-tools`，仅默认可玩流程真实对 + [`M1_REAL_WE670_PAIRS`] 表内 payload）：
    /// MU201 槽0 WE670 每 tick 驱动。
    ///
    /// **必须每 tick 都调**，包括 MU101 进 standoff 冻结位姿之后 —— 冻结的是位移，不是战斗：
    /// 已发弹体要继续飞、火控要继续冷却/齐射。未建态（`ef_return_fire == None`）时是空操作。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_ef_return_fire(&mut self, st: &mut M1RealApproach, dt: f32) {
        if st.ef_return_fire.is_none() {
            return;
        }
        let Some((shooter_id, mover_id)) = m1_real_we670_for_payload(self.payload) else {
            return;
        };
        let dist = super::r#move::len3([
            st.target_pos[0] - self.units[st.owner_idx].pos[0],
            st.target_pos[1] - self.units[st.owner_idx].pos[1],
            st.target_pos[2] - self.units[st.owner_idx].pos[2],
        ]);
        let drive = EfReturnFireDrive {
            shooter_mu: shooter_id.to_owned(),
            mover_mu: mover_id.to_owned(),
            // 注意方向相反：owner = MU201（射击方），target = MU101（被还击方）。
            owner_idx: st.target_idx,
            target_idx: st.owner_idx,
            frames: st.frames as u64,
            // docs/258：**这一 tick 的真实位移速度**。`stopped` 后位姿被冻结 → 实际位移速度就是 0；
            // 若仍报 `st.unit.s`（冻结前的巡航值），WE670 的提前量二分会把一个**静止**目标瞄准到
            // 前方 → 三管齐射全部从目标旁边飞过（docs/255 s2c/s2d 实测 0 命中）。报 0 是事实，不是调数值。
            target_speed: if st.stopped { 0.0 } else { st.unit.s },
            target_dist: dist,
            target_forward: st.target_forward,
            mover_world_rows: m2approach_unit_world_rows(&st.unit),
            verbose: false,
            // docs/258：默认局火控门（只在 MU101 进入可命中几何后才启用 WE670 火控）。
            fire_gate: true,
            // docs/286：MU201 = PI2001 → 0x2001（真值，不随 owner 变；MU202 同 PI2001）。
            owner_type: super::weapon::OWNER_TYPE_MU201,
            // MU201 的还击不经过 489E50（静止炮塔）→ 每 tick 都允许火控（逐字节不变）。
            handoff: true,
        };
        let mut slot = st.ef_return_fire.take();
        self.ef_return_fire_step(&mut slot, drive, dt);
        st.ef_return_fire = slot;
    }

    /// docs/265（`slg-real`，仅默认可玩流程 + [`M1_REAL_AW_WEAPONS`] 表内 payload）：
    /// MU101 槽0 WE200 机关炮 + 槽3 WE202 中型导弹每 tick 驱动。
    ///
    /// **必须每 tick 都调**（含 MU101 进 standoff 冻结位姿之后、MU201 阵亡之后）：
    /// * 先推进已存在的弹体（WE200：`WeaponShots::advance` 线段-球 → `4751E0` 真值写
    ///   `self.units[target_idx].hp`；WE202：`We202Missiles::advance` 导引/命中 → 同一公式）；
    /// * 再在 `state`（1=TRANSITION/Spare、2=ATTACK-RUN/FullThrottle）非 0 且目标存活时驱动火控
    ///   `w.fc.tick` / `h.fc.tick`（与 preview 同一个 `WeaponFireControl::tick` /
    ///   `We202FireControl::tick`，输入构建与 `debug_m2approach_step` 逐字段同源）：
    ///   成功候选 `478A80` 扣燃料/写冷却 → `spawn_from_candidate` 生成结构体弹体 → FIRE/LAUNCH。
    ///
    /// 与 preview/realjudge 的**差别只有日志与展示**：这里不打逐帧/逐候选/周期汇总、
    /// 不写 `we200_kill_fx`（击毁爆炸不是规则）、不改任何输入/系数/数值/时序（同一 tick 内
    /// 顺序也是「先推进旧弹体、再驱动火控」）。未建态 → 空操作。
    #[cfg(feature = "slg-real")]
    fn m1_real_drive_aw_weapons(&mut self, st: &mut M1RealApproach, dt: f32) {
        let Some(mut w) = st.aw_weapon.take() else {
            return;
        };
        let owner_idx = st.owner_idx;
        let target_idx = st.target_idx;
        let frame = self.frame;
        let state = st.aw_state;
        let owner_id = self.units[owner_idx].mu_id.clone();
        let target_id = self.units[target_idx].mu_id.clone();
        // ---- 1) 先推进已存在的 WE200 弹体（与 debug_m2approach_step 同一顺序 / 同一函数）----
        if w.shots.active_count() > 0 {
            use super::weapon_shot::ShotTargetState;
            let mut tgt_state = ShotTargetState {
                alive: self.units[target_idx].alive,
                sphere: w.target_sphere,
                hp: self.units[target_idx].hp,
                max_hp: self.units[target_idx].max_hp,
            };
            let hits = w.shots.advance(dt, frame, state, &mut tgt_state, &w.damage_gate, None);
            // HP 回写 M1Unit（唯一 HP 源 = self.units[..].hp；0x1002 读的也是这一份）。
            self.units[target_idx].hp = tgt_state.hp.max(0);
            let t_hit = self.battle_elapsed;
            if !tgt_state.alive && self.units[target_idx].alive {
                // WE200 命中把目标 HP 打到 0：真实普通武器链（4751E0 真值）的结果。
                self.units[target_idx].alive = false;
                self.units[target_idx].target_mu = None;
                if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                    self.ef_destroyed_by_aw += 1;
                }
                w.killed_by = Some("WE200");
            }
            for h in &hits {
                let msg = format!(
                    "[SLG-WE200 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | \
                     线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球 debug 近似，非原版 CShot 几何碰撞）| \
                     4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                     HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，同一份）；4751E0 真值、未调任何数值；命中 CEffect/SE 已记录（同 tick [SLG-WE200-FX]/[SLG-WE200-SFX]）",
                    t_hit,
                    frame,
                    h.state,
                    h.shot_id,
                    h.slot,
                    h.barrel,
                    h.age,
                    h.speed,
                    h.traveled,
                    h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                    h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                    h.target_center[0], h.target_center[1], h.target_center[2],
                    h.target_radius,
                    h.self_radius,
                    h.closest_distance,
                    h.hp_ratio,
                    h.v53,
                    h.sp_ratio_a564,
                    h.power,
                    h.attack_a988,
                    h.a964,
                    h.e68,
                    h.e72,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    h.raw,
                    h.dmg,
                    h.hp_before,
                    h.hp_after,
                    h.gate_open,
                    h.hp_applied,
                    h.killed,
                );
                println!("{msg}");
                self.push_log(msg);
                let born_at = self.battle_elapsed;
                let _ = w.fx.record_hit(
                    h.shot_id,
                    h.hit_pos,
                    h.dir,
                    h.barrel as u8,
                    frame,
                    born_at,
                );
                self.push_sfx_event(SlgSfxEvent::We200Hit);
                if h.killed {
                    let kmsg = format!(
                        "[SLG-WE200 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽0 真实 WE200「机关炮」命中击毁（HP {}→0；4751E0 真值；普通武器链 478A80→结构体弹体→真实模型包围球近似命中，**不是** 0x1002 光束）",
                        t_hit, frame, h.hp_before
                    );
                    println!("{kmsg}");
                    self.push_log(kmsg);
                }
            }
            let total_ends = w.shots.end_log.len();
            let mut from = w.logged_ends.min(total_ends);
            while from < total_ends {
                let (id, end) = w.shots.end_log[from];
                from += 1;
                let s = w.shots.shots.iter().find(|s| s.id == id);
                let emsg = format!(
                    "[SLG-WE200 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（射程/寿命/目标死亡；不结算伤害）",
                    t_hit,
                    frame,
                    state,
                    id,
                    end.label(),
                    s.map_or(0.0, |s| s.age),
                    s.map_or(0.0, |s| s.traveled),
                    s.map_or(0.0, |s| s.pos[0]),
                    s.map_or(0.0, |s| s.pos[1]),
                    s.map_or(0.0, |s| s.pos[2]),
                    end.label(),
                );
                println!("{emsg}");
                self.push_log(emsg);
            }
            w.logged_ends = total_ends;
        }
        w.fx.prune(self.battle_elapsed);
        // ---- 2) 再推进已存在的 WE202 导弹（与 debug_m2approach_step 同一顺序 / 同一函数）----
        // `w.we202` 只借 `w` 的这一个字段；`w.skeleton`/`w.target_sphere`/`w.damage_gate` 等是其余字段。
        if w.we202.is_some() {
            let target_alive_now = self.units[target_idx].alive;
            let target_hp_now = self.units[target_idx].hp;
            let target_max_hp_now = self.units[target_idx].max_hp;
            let target_pos_now = st.target_pos;
            let tm = self.units[target_idx].matrix;
            let target_rot = [
                [tm[0], tm[1], tm[2]],
                [tm[4], tm[5], tm[6]],
                [tm[8], tm[9], tm[10]],
            ];
            let damage_gate = w.damage_gate;
            let mut ends_to_log: Vec<(u64, super::weapon_shot::ShotEnd)> = Vec::new();
            if let Some(h) = w.we202.as_mut() {
                if h.shots.active_count() > 0 {
                    use super::weapon_shot::ShotTargetState;
                    let mut tgt_state = ShotTargetState {
                        alive: target_alive_now,
                        sphere: w.target_sphere,
                        hp: target_hp_now,
                        max_hp: target_max_hp_now,
                    };
                    let hits = h.shots.advance(
                        dt,
                        frame,
                        state,
                        &mut tgt_state,
                        target_pos_now,
                        target_rot,
                        &damage_gate,
                        None,
                    );
                    self.units[target_idx].hp = tgt_state.hp.max(0);
                    let t_hit = self.battle_elapsed;
                    if !tgt_state.alive && self.units[target_idx].alive {
                        self.units[target_idx].alive = false;
                        self.units[target_idx].target_mu = None;
                        if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                            self.ef_destroyed_by_aw += 1;
                        }
                        w.killed_by = Some("WE202");
                    }
                    for hit in &hits {
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) aimPoint=({:.3},{:.3},{:.3}) offsetLocal=({:.3},{:.3},{:.3}) | \
                             线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（包围球 debug 近似，非原版 CShot 几何碰撞；无 AOE/近炸/多目标）| \
                             4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（f32/trunc/max10）| \
                             HP {}→{} gate={} hpApplied={} killed={} | 写回 {target_id}.hp（M1Unit.hp，同一份）；4751E0 真值、未调任何数值；命中 CEffect/SE 已记录",
                            t_hit,
                            frame,
                            hit.state,
                            hit.shot_id,
                            hit.slot,
                            hit.barrel,
                            hit.age,
                            hit.speed,
                            hit.traveled,
                            hit.prev_pos[0], hit.prev_pos[1], hit.prev_pos[2],
                            hit.hit_pos[0], hit.hit_pos[1], hit.hit_pos[2],
                            hit.aim_point[0], hit.aim_point[1], hit.aim_point[2],
                            hit.offset_local[0], hit.offset_local[1], hit.offset_local[2],
                            hit.target_center[0], hit.target_center[1], hit.target_center[2],
                            hit.target_radius,
                            hit.self_radius,
                            hit.closest_distance,
                            hit.hp_ratio,
                            hit.v53,
                            hit.sp_ratio_a564,
                            hit.power,
                            hit.attack_a988,
                            hit.a964,
                            hit.e68,
                            hit.e72,
                            w.target_coeffs.sp_ratio_t564,
                            w.target_coeffs.armor_t948,
                            w.target_coeffs.defense_t980,
                            w.target_coeffs.t952,
                            hit.raw,
                            hit.dmg,
                            hit.hp_before,
                            hit.hp_after,
                            hit.gate_open,
                            hit.hp_applied,
                            hit.killed,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                        let born_at = self.battle_elapsed;
                        let _ = h.fx.record_hit(
                            hit.shot_id,
                            hit.hit_pos,
                            hit.dir,
                            hit.barrel as u8,
                            frame,
                            born_at,
                        );
                        self.push_sfx_event(SlgSfxEvent::We202Hit);
                        if hit.killed {
                            let kmsg = format!(
                                "[SLG-WE202 t={:.2}s f={}] KILL：{target_id} 被 {owner_id} 槽3 真实 WE202「中型导弹」命中击毁（HP {}→0；killer=WE202；4751E0 f32 真值，最后一发截断；无 AOE/近炸）",
                                t_hit, frame, hit.hp_before
                            );
                            println!("{kmsg}");
                            self.push_log(kmsg);
                        }
                    }
                    let total_ends = h.shots.end_log.len();
                    let from = h.logged_ends.min(total_ends);
                    ends_to_log.extend_from_slice(&h.shots.end_log[from..total_ends]);
                    h.logged_ends = total_ends;
                    for (id, end) in &ends_to_log {
                        let s = h.shots.missiles.iter().find(|s| s.id == *id);
                        let emsg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（寿命 30s=age≥30s 或目标死亡；不结算伤害；≈原版 CShot 到期销毁，路径近似）",
                            t_hit,
                            frame,
                            state,
                            id,
                            end.label(),
                            s.map_or(0.0, |s| s.age),
                            s.map_or(0.0, |s| s.traveled),
                            s.map_or(0.0, |s| s.pos[0]),
                            s.map_or(0.0, |s| s.pos[1]),
                            s.map_or(0.0, |s| s.pos[2]),
                            end.label(),
                        );
                        println!("{emsg}");
                        self.push_log(emsg);
                    }
                }
                h.fx.prune_we202(self.battle_elapsed);
            }
        }
        // ---- 3) 目标存活且本 tick 处于状态 1/2 动作帧 → 驱动两门火控（与 preview 同一套 tick）----
        let target_alive = self.units[target_idx].alive;
        if state != 0 && target_alive {
            use super::weapon::{
                frame_pose, mat4_mul, WeaponTarget, WeaponTickInputs, OWNER_TYPE_MU101,
                WE200_MUZZLE_FRAMES, WE200_TURRET_FRAME, WE202_MUZZLE_FRAME, WE202_TURRET_FRAME,
            };
            // 单位世界矩阵 = 真实 3D 实例当前帧（本 tick 刚同步）；读不到才用移动子集 rot/pos 兜底。
            let unit_rows = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_world_rows(&owner_id))
                .unwrap_or_else(|| m2approach_unit_world_rows(&st.unit));
            let turret_local = w
                .skeleton
                .get(WE200_TURRET_FRAME)
                .expect("m2approach_build_weapon 已校验 turret 帧存在");
            let muzzle_locals = [
                w.skeleton
                    .get(WE200_MUZZLE_FRAMES[0])
                    .expect("m2approach_build_weapon 已校验 muzzle01_1 帧存在"),
                w.skeleton
                    .get(WE200_MUZZLE_FRAMES[1])
                    .expect("m2approach_build_weapon 已校验 muzzle01_2 帧存在"),
            ];
            let turret_world = mat4_mul(&turret_local, &unit_rows);
            let muzzle_worlds = [
                mat4_mul(&muzzle_locals[0], &unit_rows),
                mat4_mul(&muzzle_locals[1], &unit_rows),
            ];
            // 本 tick 攻击者系数快照（来自真实 CombatStats；与 preview/realjudge 同一份）。
            let owner_coeffs_now = self.units[owner_idx].combat.as_ref().map(|oc| {
                super::weapon_shot::We200SourceCoeffs {
                    sp_ratio_a564: oc.sp_ratio,
                    a960: oc.a960,
                    a964: oc.a964,
                    a968: oc.a968,
                    attack_a988: oc.attack,
                }
            });
            let owner_rng_sum = owner_coeffs_now
                .map_or(0.0, |c| c.a968 + c.a960 + c.sp_ratio_a564);
            let inputs = WeaponTickInputs {
                turret: frame_pose(&turret_world),
                muzzles: [frame_pose(&muzzle_worlds[0]), frame_pose(&muzzle_worlds[1])],
                target: WeaponTarget {
                    pos: st.target_pos,
                    speed: 0.0, // MU201 静止（task 的 Lead 也用 target+112=0）
                    forward: st.target_forward,
                    class_selector: w.target_class_selector,
                    target_1192_positive: self.units[target_idx].alive,
                },
                // docs/277 §1.3：owner_type = unit+432 = pilot id 数字；MU101 = PI1002 → 0x1002。
                owner_type: OWNER_TYPE_MU101,
                paused_448: false,
                paused_452: false,
                special_weapon64: false, // WE200 +64=0x200 != ctx+24=0x104
                fuel: self.units[owner_idx].fuel,
                owner_rng_threshold_sum: owner_rng_sum,
            };
            let tick = w.fc.tick(&inputs, dt);
            // 478A80 的 AW 燃料扣减写回（唯一燃料源 = M1Unit.fuel；st.unit.fuel 同步）。
            if tick.fuel_after != tick.fuel_before {
                self.units[owner_idx].fuel = tick.fuel_after;
                st.unit.fuel = tick.fuel_after;
            }
            let first_drive = w.stats.driven_ticks == 0;
            w.stats.record(&tick, state, frame);
            let t = self.battle_elapsed;
            let state_label = if state == 1 { "TRANSITION" } else { "ATTACK-RUN" };
            if first_drive {
                let unit_pose = frame_pose(&unit_rows);
                let msg = format!(
                    "[SLG-WE200 t={:.2}s f={} state={} {state_label}] 首次驱动（默认可玩流程真实对，事件级）：与 preview/realjudge 同一个 `WeaponFireControl::tick`（合并模型：478690 入口冷却递减 + 固定 {target_id} 目标一次 479090）｜\
                     单位世界矩阵=3D 实例当前帧 pos=({:.3},{:.3},{:.3})；turret=({:.3},{:.3},{:.3}) muzzle0=({:.3},{:.3},{:.3}) muzzle1=({:.3},{:.3},{:.3})；aim=({:.3},{:.3},{:.3}) lead_t={:.4}s；\
                     cooldown={:.4} preheat={:.4} timers=[{:.4},{:.4}] fuel={} | 成功候选：扣 5 燃料 / 冷却 0.15s / 生成结构体弹体（We200Shot）；飞行/包围球近似命中/4751E0 扣血见 FIRE/HIT 行",
                    t,
                    frame,
                    state,
                    unit_pose.pos[0], unit_pose.pos[1], unit_pose.pos[2],
                    inputs.turret.pos[0], inputs.turret.pos[1], inputs.turret.pos[2],
                    inputs.muzzles[0].pos[0], inputs.muzzles[0].pos[1], inputs.muzzles[0].pos[2],
                    inputs.muzzles[1].pos[0], inputs.muzzles[1].pos[1], inputs.muzzles[1].pos[2],
                    tick.aim[0], tick.aim[1], tick.aim[2],
                    tick.lead_time,
                    tick.cooldown_after,
                    tick.preheat_after,
                    tick.timers_after[0],
                    tick.timers_after[1],
                    tick.fuel_after,
                );
                println!("{msg}");
                self.push_log(msg);
            }
            for c in &tick.candidates {
                if c.fired {
                    let src = owner_coeffs_now;
                    let tc = w.target_coeffs;
                    let frame_id = w
                        .skeleton
                        .index_of(WE200_MUZZLE_FRAMES[c.barrel.min(1)])
                        .unwrap_or(0);
                    let spawned = match src.as_ref() {
                        Some(src) => w.shots.spawn_from_candidate(c, frame, src, &tc, frame_id),
                        None => None,
                    };
                    if let Some(id) = spawned {
                        let spread_deg = (c.spread_az_rad.abs() + c.spread_el_rad.abs()).to_degrees();
                        let sinfo = &w.sphere_info;
                        let fmsg = format!(
                            "[SLG-WE200 t={:.2}s f={} state={} {state_label}] FIRE shot={} slot={} barrel={} bornFrame={} | \
                             muzzleFrameId={}（E+132）muzzlePos=({:.4},{:.4},{:.4})（E+116）dir=({:.6},{:.6},{:.6})（E+120，spread={:.4}° 确定性替代）up=({:.3},{:.3},{:.3})（E+124）| \
                             E: weaponType=0x{:04X} mask=0x{:X} power={:.1} fuelCost={} speed={:.1} maxAge={:.3}s range={:.1} minRange={:.1} E+68={} E+72={} E+140={} E+144={} E+148={:?} E+152={:?} E+208={} | \
                             fuel {}→{}（-5；mile_fuel 另扣：本 tick 前移动已写回 fuel）| 生成结构体 We200Shot（非原版 748B CShot）：出生 age=0 pos=muzzlePos；本 tick 不前进，下一 tick 起 age+=dt、pos+=dir×2000×dt | \
                             目标真实模型包围球（debug 近似）：model={} parts={} verts={} center=({:.3},{:.3},{:.3}) radius={:.3} aabbHalfDiag={:.3} | 枪口 CEffect/开火 SE 已记录（同 tick [SLG-WE200-FX]/[SLG-WE200-SFX]）",
                            t,
                            frame,
                            state,
                            id,
                            c.slot,
                            c.barrel,
                            frame,
                            frame_id,
                            c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                            c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                            spread_deg,
                            c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                            super::weapon_shot::WE200_EVENT_WEAPON_TYPE,
                            super::weapon::WE200_CLASS_MASK,
                            super::weapon::WE200_POWER,
                            super::weapon::WE200_FUEL_COST,
                            super::weapon::WE200_BULLET_SPEED,
                            super::weapon_shot::WE200_EVENT_MAX_AGE,
                            super::weapon::WE200_MAX_RANGE,
                            super::weapon::WE200_MIN_RANGE,
                            c.e68,
                            c.e72,
                            super::weapon_shot::WE200_EVENT_E140,
                            super::weapon_shot::WE200_EVENT_E144,
                            super::weapon_shot::WE200_EVENT_HIT_CEFFECT,
                            super::weapon_shot::WE200_EVENT_HIT_SE,
                            super::weapon_shot::WE200_EVENT_E208,
                            c.fuel_before,
                            c.fuel_after,
                            sinfo.model_mox,
                            sinfo.part_count,
                            sinfo.vertex_count,
                            sinfo.center[0], sinfo.center[1], sinfo.center[2],
                            sinfo.radius,
                            sinfo.aabb_half_diagonal,
                        );
                        println!("{fmsg}");
                        self.push_log(fmsg);
                        let born_at = self.battle_elapsed;
                        let _ = w.fx.record_muzzle(
                            id,
                            c.muzzle_pos,
                            c.fire_dir,
                            c.muzzle_up,
                            c.barrel as u8,
                            frame,
                            born_at,
                        );
                        self.push_sfx_event(SlgSfxEvent::We200Fire);
                    }
                }
            }
            // ---------------- docs/265：WE202 槽3 火控（独立状态；同一 `We202FireControl::tick`）----------------
            if w.we202.is_some() {
                let t_local = w
                    .skeleton
                    .get(WE202_TURRET_FRAME)
                    .expect("m2approach_build_weapon 已校验 ou03_Turret_04 存在");
                let m_local = w
                    .skeleton
                    .get(WE202_MUZZLE_FRAME)
                    .expect("m2approach_build_weapon 已校验 muzzle04_1 存在");
                let t_world = mat4_mul(&t_local, &unit_rows);
                let m_world = mat4_mul(&m_local, &unit_rows);
                let fuel_now = self.units[owner_idx].fuel;
                let inp202 = WeaponTickInputs {
                    turret: frame_pose(&t_world),
                    muzzles: [frame_pose(&m_world), frame_pose(&m_world)],
                    target: WeaponTarget {
                        pos: st.target_pos,
                        speed: 0.0,
                        forward: st.target_forward,
                        class_selector: w.target_class_selector,
                        target_1192_positive: self.units[target_idx].alive,
                    },
                    owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002
                    paused_448: false,
                    paused_452: false,
                    special_weapon64: false, // WE202 +64=0x202 != ctx+24=0x104
                    fuel: fuel_now,
                    owner_rng_threshold_sum: owner_rng_sum,
                };
                let target_sphere_radius = w.target_sphere.radius;
                let target_coeffs_202 = w.target_coeffs;
                let mut spawned_msgs: Vec<(u64, String)> = Vec::new();
                let mut sfx_events: Vec<SlgSfxEvent> = Vec::new();
                if let Some(h) = w.we202.as_mut() {
                    let tick2 = h.fc.tick(&inp202, dt);
                    if tick2.fuel_after != tick2.fuel_before {
                        self.units[owner_idx].fuel = tick2.fuel_after;
                        st.unit.fuel = tick2.fuel_after;
                    }
                    let first2 = h.stats.driven_ticks == 0;
                    h.stats.record(&tick2, state, frame);
                    let t2 = self.battle_elapsed;
                    if first2 {
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} {state_label}] 首次驱动（默认可玩流程真实对，事件级；独立火控，不与 WE200 共用 cooldown/preheat/timer/fuel 状态）：与 preview/realjudge 同一个 `We202FireControl::tick`（合并模型：入口冷却递减 + 479090 非提前量 aim=target.pos → 479560 +24=0 立即返回 → 预热/冷却/mask/管数门 → timer=0 单管 → 479B50 射程 [2000,4000] / θ≤10° → 478A80 扣 1 燃料/写 20s 冷却/发射）｜\
                             turret=({:.4},{:.4},{:.4}) muzzle04_1=({:.4},{:.4},{:.4}) aim=({:.4},{:.4},{:.4}) lead_t={:.4}s cooldown={:.4} preheat={:.4} timer={:.1} fuel={}（tick 后）| 发射/命中/伤害见 LAUNCH/HIT/EXPIRE",
                            t2,
                            frame,
                            state,
                            inp202.turret.pos[0], inp202.turret.pos[1], inp202.turret.pos[2],
                            inp202.muzzles[0].pos[0], inp202.muzzles[0].pos[1], inp202.muzzles[0].pos[2],
                            tick2.aim[0], tick2.aim[1], tick2.aim[2],
                            tick2.lead_time,
                            tick2.cooldown_after,
                            tick2.preheat_after,
                            h.fc.timer,
                            tick2.fuel_after,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                    }
                    for c in &tick2.candidates {
                        if c.fired {
                            let src = owner_coeffs_now;
                            let frame_id = w.skeleton.index_of(WE202_MUZZLE_FRAME).unwrap_or(0);
                            let spawned = match src.as_ref() {
                                Some(src) => h.shots.spawn_from_candidate(
                                    c,
                                    frame,
                                    src,
                                    &target_coeffs_202,
                                    frame_id,
                                    target_sphere_radius,
                                ),
                                None => None,
                            };
                            if let Some(id) = spawned {
                                let off = h
                                    .shots
                                    .missiles
                                    .iter()
                                    .find(|m| m.id == id)
                                    .map_or([0.0; 3], |m| m.offset_local);
                                let off_len = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
                                let lmsg = format!(
                                    "[SLG-WE202 t={:.2}s f={} state={} {state_label}] LAUNCH shot={} slot=3 barrel=0 bornFrame={} | \
                                     muzzleFrameId={}（E+132）muzzlePos=({:.4},{:.4},{:.4})（E+116 = 真实 muzzle04_1 世界位置）dir=({:.6},{:.6},{:.6})（E+120 = dirSpread=dirRaw；spread=0°）up=({:.4},{:.4},{:.4})（E+124）| \
                                     E: weaponType=0x{:04X} mask=0x{:X} power={:.1} fuelCost={} speed={:.1} maxAge={:.3}s range={:.1} minRange={:.1} E+68={} E+72={} E+140=0 E+144={} E+148={:?} E+152={:?} | turn=0.78539813rad/s(45°/s) maxSpeed=800 minSpeed=250 accel=250 | \
                                     fuel {}→{}（-1）| 生成结构体 We202Missile（非 748B CShot）：出生 age=0 pos=muzzlePos 本 tick 不前进；下一 tick 起 age<20s 归巢 aimPoint=target.pos+目标3×3×offsetLocal({:.4},{:.4},{:.4})（|offset|={:.4}≤0.5R={:.4}；确定性替身，省略 wobble）、最大转向 45°/s 轴角旋转、当前方向与期望夹角≤135° 加速+250/s / >135° 减速−250/s、速度 clamp[250,800]、pos += dir×speed_old×dt；age≥20s 恒速直飞（近似）；寿命 30s；线段-包围球（半径 {:.4}+自半径 0）命中一次→4751E0 f32 真值伤害/发（无 AOE/近炸/多目标）| 枪口 CEffect/SE 已记录",
                                    t2,
                                    frame,
                                    state,
                                    id,
                                    frame,
                                    frame_id,
                                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                                    c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                                    super::weapon::WE202_TYPE_CODE,
                                    super::weapon::WE202_CLASS_MASK,
                                    super::weapon::WE202_POWER,
                                    super::weapon::WE202_FUEL_COST,
                                    super::weapon::WE202_BULLET_SPEED,
                                    super::weapon::WE202_LIFETIME,
                                    super::weapon::WE202_MAX_RANGE,
                                    super::weapon::WE202_MIN_RANGE,
                                    c.e68,
                                    c.e72,
                                    super::weapon::WE202_WEAPON_392,
                                    super::weapon_shot::WE202_EVENT_HIT_CEFFECT,
                                    super::weapon_shot::WE202_EVENT_HIT_SE,
                                    c.fuel_before,
                                    c.fuel_after,
                                    off[0], off[1], off[2],
                                    off_len,
                                    0.5 * target_sphere_radius,
                                    target_sphere_radius,
                                );
                                spawned_msgs.push((id, lmsg));
                                let born_at = self.battle_elapsed;
                                let _ = h.fx.record_muzzle(
                                    id,
                                    c.muzzle_pos,
                                    c.fire_dir,
                                    c.muzzle_up,
                                    0,
                                    frame,
                                    born_at,
                                );
                                sfx_events.push(SlgSfxEvent::We202Fire);
                                sfx_events.push(SlgSfxEvent::We202Fly);
                            }
                        }
                    }
                }
                for (_, msg) in spawned_msgs {
                    println!("{msg}");
                    self.push_log(msg);
                }
                for ev in sfx_events {
                    self.push_sfx_event(ev);
                }
            }
        }
        st.aw_weapon = Some(w);
    }

    /// docs/254（`slg-real`）：默认局真实接近步的只读快照（单测/诊断用）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_approach_snapshot(&self) -> Option<M1RealApproachSnapshot> {
        let st = self.m1_real.as_ref()?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealApproachSnapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            task_state: st.task.state.code(),
        })
    }

    /// docs/258：**仅单测/诊断** —— 默认局 WE670 还击的累计统计
    /// `(spawned, hits, hits_hp_applied, hit_damage_total)`（`None` = 本局未建 WE670 态）。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub fn m1_real_we670_stats(&self) -> Option<(u64, u64, u64, i64)> {
        let st = self.m1_real.as_ref()?;
        let ef = st.ef_return_fire.as_ref()?;
        Some((
            ef.shots.spawned,
            ef.shots.hits,
            ef.shots.hits_hp_applied,
            ef.shots.hit_damage_total,
        ))
    }

    /// docs/265：**仅单测/诊断** —— 默认局 MU101 的 WE200/WE202 累计统计：
    /// `(WE200 spawned, WE200 hits, WE200 hits_hp_applied, WE200 hit_damage_total,
    ///   WE202 launched, WE202 hits, WE202 hits_hp_applied, WE202 hit_damage_total)`。
    /// WE202 未启用时后 4 项为 0；WE200/WE202 未建态 → `None`。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub fn m1_real_aw_stats(&self) -> Option<(u64, u64, u64, i64, u64, u64, u64, i64)> {
        let st = self.m1_real.as_ref()?;
        let w = st.aw_weapon.as_ref()?;
        let (mut a, mut b, mut c, mut d) = (0u64, 0u64, 0u64, 0i64);
        if let Some(h) = w.we202.as_ref() {
            a = h.shots.spawned;
            b = h.shots.hits;
            c = h.shots.hits_hp_applied;
            d = h.shots.hit_damage_total;
        }
        Some((
            w.shots.spawned,
            w.shots.hits,
            w.shots.hits_hp_applied,
            w.shots.hit_damage_total,
            a,
            b,
            c,
            d,
        ))
    }

    /// docs/279：**仅单测/诊断** —— MU100 第二实例的只读快照（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu100_snapshot(&self) -> Option<M1RealMu100Snapshot> {
        let st = self.m1_real_mu100.as_ref()?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealMu100Snapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            task_state: st.task.state.code(),
            aw_state: st.aw_state,
            first_state1: st.first_state1,
            stopped_at: st.stopped_at,
            fuel: self.units[st.owner_idx].fuel,
        })
    }

    /// docs/285：**仅单测/诊断** —— MU202（EF，UN2107）的只读快照（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu202_snapshot(&self) -> Option<M1RealMu202Snapshot> {
        self.m1_real_ef_snapshot_for_owner("MU202")
    }

    /// docs/287：**仅单测/诊断** —— MU206（EF，UN2107）→ MU102 的只读快照。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu206_snapshot(&self) -> Option<M1RealMu202Snapshot> {
        self.m1_real_ef_snapshot_for_owner("MU206")
    }

    /// docs/287：按 owner 名取 EF 攻击者快照（per-owner Vec；MU202/MU206 共用同一结构）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_ef_snapshot_for_owner(&self, owner_id: &str) -> Option<M1RealMu202Snapshot> {
        let st = self
            .m1_real_ef
            .iter()
            .find(|s| self.units[s.owner_idx].mu_id == owner_id)?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealMu202Snapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            target_pos: st.target_pos,
            task_state: st.task.state.code(),
            first_state1: st.first_state1,
            first_state2: st.first_state2,
            stopped_at: st.stopped_at,
            s: st.unit.s,
            accel: st.unit.accel,
            s_min: st.unit.s_min,
            s_max: st.unit.s_max,
            type_1000: st.unit.type_1000,
            fuel: self.units[st.owner_idx].fuel,
            attack_run: st.unit.attack_run,
            last_handoff: st.last_handoff,
            handoff_frames: st.handoff_frames,
            we670_built: st.ef_return_fire.is_some(),
        })
    }

    /// docs/286：**仅单测/诊断** —— MU202 槽0 WE670 火控的只读统计（`None` = 未建态 / 默认关）。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub fn m1_real_mu202_we670_stats(&self) -> Option<M1RealMu202We670Snapshot> {
        self.m1_real_ef_we670_stats_for_owner("MU202")
    }

    /// docs/287：**仅单测/诊断** —— MU206（→ MU102）槽0 WE670 火控的只读统计。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub fn m1_real_mu206_we670_stats(&self) -> Option<M1RealMu202We670Snapshot> {
        self.m1_real_ef_we670_stats_for_owner("MU206")
    }

    /// docs/287：按 owner 名取 EF 攻击者槽0 WE670 火控统计（per-owner Vec）。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub fn m1_real_ef_we670_stats_for_owner(
        &self,
        owner_id: &str,
    ) -> Option<M1RealMu202We670Snapshot> {
        let st = self
            .m1_real_ef
            .iter()
            .find(|s| self.units[s.owner_idx].mu_id == owner_id)?;
        let ef = st.ef_return_fire.as_ref()?;
        Some(M1RealMu202We670Snapshot {
            spawned: ef.shots.spawned,
            hits: ef.shots.hits,
            hits_hp_applied: ef.shots.hits_hp_applied,
            hit_damage_total: ef.shots.hit_damage_total,
            hit_formula_damage_total: ef.shots.hit_formula_damage_total,
            last_hit_dmg: ef.last_hit_dmg,
            last_hit_frame: ef.last_hit_frame,
            first_in_range_frame: ef.first_in_range_frame,
            killed_at: ef.killed_at,
            killed_frame: ef.killed_frame,
            owner_type_used: ef.owner_type_used,
            target_coeffs: ef.target_coeffs,
            owner_fuel: self.units[st.owner_idx].fuel,
            driven_ticks: ef.stats.driven_ticks,
        })
    }

    /// docs/279：**仅单测/诊断** —— WE100 运行态累计统计（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we100_stats(&self) -> Option<M1RealWe100Snapshot> {
        let st = self.m1_real_mu100.as_ref()?;
        let w = st.weapon.as_ref()?;
        Some(M1RealWe100Snapshot {
            stats: w.stats.clone(),
            shots_spawned: w.shots.spawned,
            hits: w.shots.hits,
            hits_hp_applied: w.shots.hits_hp_applied,
            hit_formula_damage_total: w.shots.hit_formula_damage_total,
            hit_damage_total: w.shots.hit_damage_total,
            min_theta_deg: w.min_theta_deg,
            hit_rows: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.raw, h.dmg, h.power, h.hp_before, h.hp_after, h.hp_applied, h.gate_open))
                .collect(),
            fuel: self.units[st.owner_idx].fuel,
            target_hp: self.units[st.target_idx].hp,
            killed_by: w.killed_by,
            first_fire_frame: w.first_fire_frame,
            initial_cooldown: w.initial_cooldown,
            initial_preheat: w.initial_preheat,
            initial_timers: w.initial_timers.clone(),
            initial_fuel: w.initial_fuel,
        })
    }

    /// docs/280：**仅单测/诊断** —— MU102 第三实例的只读快照（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu102_snapshot(&self) -> Option<M1RealMu102Snapshot> {
        let st = self.m1_real_mu102.as_ref()?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealMu102Snapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            task_state: st.task.state.code(),
            aw_state: st.aw_state,
            first_state1: st.first_state1,
            stopped_at: st.stopped_at,
            fuel: self.units[st.owner_idx].fuel,
        })
    }

    /// docs/280：**仅单测/诊断** —— WE400 运行态累计统计（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we400_stats(&self) -> Option<M1RealWe400Snapshot> {
        let st = self.m1_real_mu102.as_ref()?;
        let w = st.weapon.as_ref()?;
        Some(M1RealWe400Snapshot {
            stats: w.stats.clone(),
            shots_spawned: w.shots.spawned,
            hits: w.shots.hits,
            hits_hp_applied: w.shots.hits_hp_applied,
            hit_formula_damage_total: w.shots.hit_formula_damage_total,
            hit_damage_total: w.shots.hit_damage_total,
            min_theta_deg: w.min_theta_deg,
            hit_rows: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.raw, h.dmg, h.power, h.hp_before, h.hp_after, h.hp_applied, h.gate_open))
                .collect(),
            fuel: self.units[st.owner_idx].fuel,
            target_hp: self.units[st.target_idx].hp,
            killed_by: w.killed_by,
            first_fire_frame: w.first_fire_frame,
            initial_cooldown: w.initial_cooldown,
            initial_preheat: w.initial_preheat,
            initial_timers: w.initial_timers.clone(),
            initial_fuel: w.initial_fuel,
            hit_speed_traveled_age: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.speed, h.traveled, h.age))
                .collect(),
            hit_frames: w.shots.hit_log.iter().map(|h| h.hit_frame).collect(),
            expired_max_age: w.shots.expired_max_age,
            expired_range: w.shots.expired_range,
            expired_target_dead: w.shots.expired_target_dead,
        })
    }

    /// docs/281：**仅单测/诊断** —— MU103 第四实例的只读快照（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu103_snapshot(&self) -> Option<M1RealMu103Snapshot> {
        let st = self.m1_real_mu103.as_ref()?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealMu103Snapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            task_state: st.task.state.code(),
            aw_state: st.aw_state,
            first_state1: st.first_state1,
            stopped_at: st.stopped_at,
            fuel: self.units[st.owner_idx].fuel,
        })
    }

    /// docs/281：**仅单测/诊断** —— WE810 运行态累计统计（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we810_stats(&self) -> Option<M1RealWe810Snapshot> {
        let st = self.m1_real_mu103.as_ref()?;
        let w = st.weapon.as_ref()?;
        Some(M1RealWe810Snapshot {
            stats: w.stats.clone(),
            shots_spawned: w.shots.spawned,
            hits: w.shots.hits,
            hits_hp_applied: w.shots.hits_hp_applied,
            hit_formula_damage_total: w.shots.hit_formula_damage_total,
            hit_damage_total: w.shots.hit_damage_total,
            min_theta_deg: w.min_theta_deg,
            hit_rows: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.raw, h.dmg, h.power, h.hp_before, h.hp_after, h.hp_applied, h.gate_open))
                .collect(),
            fuel: self.units[st.owner_idx].fuel,
            target_hp: self.units[st.target_idx].hp,
            killed_by: w.killed_by,
            first_fire_frame: w.first_fire_frame,
            initial_cooldown: w.initial_cooldown,
            initial_preheat: w.initial_preheat,
            initial_timers: w.initial_timers.clone(),
            initial_fuel: w.initial_fuel,
            hit_speed_traveled_age: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.speed, h.traveled, h.age))
                .collect(),
            hit_frames: w.shots.hit_log.iter().map(|h| h.hit_frame).collect(),
            expired_max_age: w.shots.expired_max_age,
            expired_range: w.shots.expired_range,
            expired_target_dead: w.shots.expired_target_dead,
            turret_yaw_rad: w.fc.yaw_accum,
            turret_pitch_rad: w.fc.pitch_accum,
            slew_turned_ticks: w.slew_turned_ticks,
            first_candidate_theta_deg: w.first_candidate_theta_deg,
            fired_rng_substituted: w.fired_rng_substituted,
            fired_rng_certain: w.fired_rng_certain,
        })
    }

    /// docs/282/283：**仅单测/诊断** —— 指定 WE821 owner（"MU104" / "MU105"）的只读快照
    /// （`None` = 该 owner 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we821_owner_snapshot(&self, owner_id: &str) -> Option<M1RealWe821OwnerSnapshot> {
        let st = self
            .m1_real_we821
            .iter()
            .find(|s| self.units[s.owner_idx].mu_id == owner_id)?;
        let a = self.units[st.owner_idx].pos;
        Some(M1RealWe821OwnerSnapshot {
            owner_idx: st.owner_idx,
            target_idx: st.target_idx,
            frames: st.frames,
            stopped: st.stopped,
            dist: super::r#move::len3([
                st.target_pos[0] - a[0],
                st.target_pos[1] - a[1],
                st.target_pos[2] - a[2],
            ]),
            owner_pos: a,
            task_state: st.task.state.code(),
            aw_state: st.aw_state,
            first_state1: st.first_state1,
            stopped_at: st.stopped_at,
            fuel: self.units[st.owner_idx].fuel,
        })
    }

    /// docs/282：MU104 第五实例只读快照（= `m1_real_we821_owner_snapshot("MU104")`；Round128 接口保持）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu104_snapshot(&self) -> Option<M1RealWe821OwnerSnapshot> {
        self.m1_real_we821_owner_snapshot("MU104")
    }

    /// docs/283：MU105 第六实例只读快照（= `m1_real_we821_owner_snapshot("MU105")`）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_mu105_snapshot(&self) -> Option<M1RealWe821OwnerSnapshot> {
        self.m1_real_we821_owner_snapshot("MU105")
    }

    /// docs/282/283：**仅单测/诊断** —— 指定 WE821 owner 的运行态累计统计（`None` = 未建态 / 默认关）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we821_stats_for_owner(&self, owner_id: &str) -> Option<M1RealWe821Snapshot> {
        let st = self
            .m1_real_we821
            .iter()
            .find(|s| self.units[s.owner_idx].mu_id == owner_id)?;
        let w = st.weapon.as_ref()?;
        Some(M1RealWe821Snapshot {
            stats: w.stats.clone(),
            shots_spawned: w.shots.spawned,
            hits: w.shots.hits,
            hits_hp_applied: w.shots.hits_hp_applied,
            hit_formula_damage_total: w.shots.hit_formula_damage_total,
            hit_damage_total: w.shots.hit_damage_total,
            min_theta_deg: w.min_theta_deg,
            hit_rows: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.raw, h.dmg, h.power, h.hp_before, h.hp_after, h.hp_applied, h.gate_open))
                .collect(),
            fuel: self.units[st.owner_idx].fuel,
            target_hp: self.units[st.target_idx].hp,
            killed_by: w.killed_by,
            first_fire_frame: w.first_fire_frame,
            initial_cooldown: w.initial_cooldown,
            initial_preheat: w.initial_preheat,
            initial_timers: w.initial_timers.clone(),
            initial_fuel: w.initial_fuel,
            hit_speed_traveled_age: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.speed, h.traveled, h.age))
                .collect(),
            hit_frames: w.shots.hit_log.iter().map(|h| h.hit_frame).collect(),
            expired_max_age: w.shots.expired_max_age,
            expired_range: 0, // We821Missiles 不按累计距离失效（同 WE202 近似）
            expired_target_dead: w.shots.expired_target_dead,
            max_speed_seen: w.shots.max_speed_seen,
            min_speed_seen: w.shots.min_speed_seen,
            max_turn_step_rad: w.shots.max_turn_step_rad,
            hits_during_guidance: w
                .shots
                .hit_log
                .iter()
                .filter(|h| h.age < super::weapon_shot::WE821_GUIDANCE_END_AGE)
                .count() as u64,
            hit_geometry: w
                .shots
                .hit_log
                .iter()
                .map(|h| (h.aim_point, h.offset_local, h.closest_distance, h.target_radius))
                .collect(),
            first_candidate_theta_deg: w.first_candidate_theta_deg,
            fired_rng_substituted: w.fired_rng_substituted,
            fired_rng_certain: w.fired_rng_certain,
        })
    }

    /// docs/282：MU104 第五实例的 WE821 运行态累计统计（Round128 接口保持）。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we821_stats(&self) -> Option<M1RealWe821Snapshot> {
        self.m1_real_we821_stats_for_owner("MU104")
    }

    /// docs/283：MU105 第六实例的 WE821 运行态累计统计。
    #[cfg(feature = "slg-real")]
    pub fn m1_real_we821_stats_mu105(&self) -> Option<M1RealWe821Snapshot> {
        self.m1_real_we821_stats_for_owner("MU105")
    }

    /// docs/254（`slg-real`）：默认居里真实对是否已接通（HUD 护栏标签/日志口径用）。
    pub fn m1_real_pair_active(&self) -> bool {
        #[cfg(feature = "slg-real")]
        {
            return self.m1_real.is_some();
        }
        #[cfg(not(feature = "slg-real"))]
        {
            false
        }
    }

    /// docs/254：**仅单测**的 A/B 对照开关 —— 关掉默认可玩流程的真实接近步，
    /// 用来钉住「其它 17 单位 / 默认局占位」逐字节回到 docs/253 之前的行为。
    #[cfg(feature = "slg-real")]
    pub fn force_m1_real_off_for_test(&mut self) {
        self.m1_real_off = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
        self.m1_real_ef.clear();
    }

    /// docs/279：**仅单测夹具** —— 「只有 MU100 真实」的长计时线：关闭主实例（MU101）并压制
    /// 全部 M1 占位伤害，只留 MU100 第二实例的真实接近 + WE100。用于跨过 docs/277 §4 的
    /// 时间线阻塞（默认 0111 在 29.32s 全歼结束）。生产路径没有这个入口。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu100_only_fixture_for_test(&mut self) {
        self.m1_mu100_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/279：**仅单测**的夹具开关 —— 打开/关闭 MU100/WE100 第二实例（默认 false）。
    /// 生产路径没有任何入口能改 `m1_mu100_we100_on`；默认局恒 = 编译期常量 `false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu100_we100_for_test(&mut self, on: bool) {
        self.m1_mu100_we100_on = on;
    }

    /// docs/279：**仅单测夹具** —— 用“总开关已打开”构造真实场景（等价于编译期把
    /// `M1_ENABLE_MU100_WE100` 置 true：会多读 `GA001` 的 au 帧）。生产路径没有这个入口；
    /// 默认 `SlgScene::start` 仍走 `M1_ENABLE_MU100_WE100=false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu100_we100_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, true, false, false, false, false)
    }

    /// docs/280：**仅单测夹具** —— 「只有 MU102 真实」的长计时线：关闭主实例（MU101）并压制
    /// 全部 M1 占位伤害，只留 MU102 第三实例的真实接近 + WE400。默认局没有任何入口能置位。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu102_only_fixture_for_test(&mut self) {
        self.m1_mu102_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/280：**仅单测**的夹具开关 —— 打开/关闭 MU102/WE400 第三实例（默认 false）。
    /// 生产路径没有任何入口能改 `m1_mu102_we400_on`；默认局恒 = 编译期常量 `false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu102_we400_for_test(&mut self, on: bool) {
        self.m1_mu102_we400_on = on;
    }

    /// docs/280：**仅单测夹具** —— 用“第三实例开关已打开”构造真实场景（等价于编译期把
    /// `M1_ENABLE_MU102_WE400` 置 true：会多读 `GA004` 的 au 帧）。生产路径没有这个入口；
    /// 默认 `SlgScene::start` 仍走 `M1_ENABLE_MU102_WE400=false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu102_we400_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, false, true, false, false, false)
    }

    /// docs/281：**仅单测夹具** —— 「只有 MU103 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102 第二/第三实例（若开关也开）并压制全部 M1 占位伤害，只留 MU103 第四实例的
    /// 真实接近 + WE810。默认局没有任何入口能置位（`m1_mu103_only_fixture` 恒 false）。
    /// 存在的理由：默认 0111 在 29.32s 全歼结束，MU103 初距 21771.771 / UN1530 `A=25` →
    /// 进 state1（far=5000）约 115s、到停点 3800 约 124s，默认局看不到 WE810。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu103_only_fixture_for_test(&mut self) {
        self.m1_mu103_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_we821.clear();
    }

    /// docs/281：**仅单测**的夹具开关 —— 打开/关闭 MU103/WE810 第四实例（默认 false）。
    /// 生产路径没有任何入口能改 `m1_mu103_we810_on`；默认局恒 = 编译期常量 `false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu103_we810_for_test(&mut self, on: bool) {
        self.m1_mu103_we810_on = on;
    }

    /// docs/281：**仅单测夹具** —— 用“第四实例开关已打开”构造真实场景（等价于编译期把
    /// `M1_ENABLE_MU103_WE810` 置 true：会多读 `FRIENDLY01`/`ENEMY01` 的 au 帧）。生产路径没有
    /// 这个入口；默认 `SlgScene::start` 仍走 `M1_ENABLE_MU103_WE810=false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu103_we810_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, false, false, true, false, false)
    }

    /// docs/282：**仅单测夹具** —— 「只有 MU104 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102/MU103 实例（若开关也开）并压制全部 M1 占位伤害，只留 MU104 第五实例的
    /// 真实接近 + WE821 火控/制导弹体。默认局没有任何入口能置位（`m1_mu104_only_fixture` 恒 false）。
    /// docs/283：本夹具只放行 WE821 家族里的 MU104（`m1_mu104_only_fixture` → route 对 MU105 返回 false）。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu104_only_fixture_for_test(&mut self) {
        self.m1_mu104_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/283：**仅单测夹具** —— 「只有 MU105 真实」的长计时线：关闭主实例（MU101）与
    /// MU100/MU102/MU103 实例，并只让 WE821 家族里的 MU105 第六实例建态（MU104 不建），
    /// 压制全部 M1 占位伤害。默认局没有任何入口能置位（`m1_mu105_only_fixture` 恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu105_only_fixture_for_test(&mut self) {
        self.m1_mu105_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/282/283：**仅单测**的夹具开关 —— 打开/关闭 WE821 家族（MU104 第五实例 + MU105 第六实例）
    /// 的共享运行态开关（默认 false）。生产路径没有任何入口能改 `m1_mu104_we821_on`；默认局恒 =
    /// 编译期常量 `false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu104_we821_for_test(&mut self, on: bool) {
        self.m1_mu104_we821_on = on;
    }

    /// docs/282/283：**仅单测夹具** —— 用“WE821 家族共享开关已打开”构造真实场景（等价于编译期把
    /// `M1_ENABLE_MU104_WE821` 置 true：会多读 `FRIENDLY02`/`FRIENDLY03`/`ENEMY01` 的 au 帧）。
    /// 生产路径没有这个入口；默认 `SlgScene::start` 仍走 `M1_ENABLE_MU104_WE821=false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu104_we821_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, false, false, false, true, false)
    }

    /// docs/283：**仅单测夹具** —— 与 [`SlgScene::start_mu104_we821_for_test`] 同一个共享开关
    /// （`M1_ENABLE_MU104_WE821`）构造真实场景；别名只为验收 MU105 第六实例时语义清晰。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu105_we821_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, false, false, false, true, false)
    }

    /// docs/285：**仅单测夹具** —— 「只有 MU202（EF，UN2107）真实机动」的长计时线：
    /// 关掉主实例（MU101）与 MU100/MU102/MU103/WE821 真实实例，压制全部 M1 占位伤害，
    /// 只留 MU202 的 `MoveSpec::un2107` + `tick_489e50` 接近（只移动，无开火/无伤害）。
    /// 存在的理由：默认 0111 在 29.32s 全歼结束，而 MU202 初距 20769、`far=5000` →
    /// 进 state1 约 100s，默认局走不到。默认局没有任何入口能置位（`m1_mu202_only_fixture` 恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu202_only_fixture_for_test(&mut self) {
        self.m1_mu202_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/287：**仅单测夹具** —— 「只有 MU206（EF，UN2107）→ MU102 的真实机动 + 开火」的长计时线：
    /// 关掉主实例（MU101）与 MU100/MU102/MU103/WE821 真实实例，压制全部 M1 占位伤害，
    /// EF 攻击者表只让 MU206 建态（MU202 不建）。默认局没有任何入口能置位（恒 false）。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn enable_m1_mu206_only_fixture_for_test(&mut self) {
        self.m1_mu206_only_fixture = true;
        self.m1_real = None;
        self.m1_real_mu100 = None;
        self.m1_real_mu102 = None;
        self.m1_real_mu103 = None;
        self.m1_real_we821.clear();
    }

    /// docs/285：**仅单测**的夹具开关 —— 打开/关闭 MU202 EF 机动实例（默认 false）。
    /// 生产路径没有任何入口能改 `m1_mu202_move_on`；默认局恒 = 编译期常量 `false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu202_move_for_test(&mut self, on: bool) {
        self.m1_mu202_move_on = on;
    }
    /// docs/286：**仅单测**的夹具开关 —— 打开/关闭 MU202 槽0 WE670 火控（默认 = `M1_ENABLE_MU202_FIRE` = false）。
    /// 需要 `m1_mu202_move_on` 也为 true（机动实例才建态）。生产路径没有这个入口。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn force_m1_mu202_fire_for_test(&mut self, on: bool) {
        self.m1_mu202_fire_on = on;
    }

    /// docs/285：**仅单测夹具** —— 用“MU202 EF 机动开关已打开”构造真实场景（等价于编译期把
    /// `M1_ENABLE_MU202_MOVE` 置 true：会多读 `ENEMY02`/`GA001` 的 au 帧）。生产路径没有这个入口；
    /// 默认 `SlgScene::start` 仍走 `M1_ENABLE_MU202_MOVE=false`。
    #[cfg(all(feature = "slg-real", test))]
    pub(crate) fn start_mu202_move_for_test<F>(payload: u16, read: F) -> Result<Self, String>
    where
        F: FnMut(&str) -> Result<Vec<u8>, String>,
    {
        Self::start_with_opts(payload, read, false, false, false, false, true)
    }

    /// docs/258：**仅单测** —— 挂上真实 3D 实例（`SlgReal3d::load_default(payload)`），使 headless
    /// 单测也能走「默认局 MU201 槽0 WE670 还击」整条链（真实骨架/包围球/世界矩阵/弹体）。
    /// 不改任何生产路径；返回 false = 本环境读不到资产（调用方跳过，与其它依赖真实资产的老测试同型）。
    #[cfg(all(feature = "slg-real", feature = "debug-tools", test))]
    pub(crate) fn attach_real3d_for_test(&mut self, payload: u16) -> bool {
        match super::real3d::SlgReal3d::load_default(payload) {
            Ok(r) => {
                self.real3d = Some(r);
                true
            }
            Err(_) => false,
        }
    }

    /// M2 第一版：0x1002 光束开火/伤害（docs/191）。返回 `true` 表示本帧由真实规则接管
    /// （无论是否满足开火门控），调用方不得再走 M1 占位；返回 `false` = 退回 M1 占位。
    ///
    /// 已接：SPAPARAM `PARAMS #250/#251/#210/#211/#213/#280/#281`；真实距离门控
    /// `Q+316 < d < Q+312`；`sub_451E30` SP/首笔燃料；机师 `#14` 成长合并（存档记录，docs/192）；
    /// `sub_4520C0` 持续 `>Q+764`(1.0s) 第二笔燃料；`sub_457CA0` 飞行满 `Q+760*0.001`(3.0s) 才
    /// 命中、伤害公式与击坠判定（docs/193；仅计时器，无光束对象/轨迹/特效）。
    /// 未接：射界角 `Q+320`/提前量/朝向、槽 1 生成/索敌/飞行、连射与 SP 回充（只开火 1 次）、
    /// 扣血三标志门控与最后攻击者句柄。
    fn step_beam_unit(&mut self, i: usize, target_idx: usize, dt: f32) -> bool {
        // docs/222（仅 debug-tools）：`m2battle` 演示白名单里的 6 艘 AW 临时强制走 0x1002 切片
        // （其中 5 艘原版类型不是 UN1002 —— 演示代打，不是原版真实行为；正式/默认局 forced 恒 false）。
        #[cfg(feature = "debug-tools")]
        let forced = self.debug_m2battle
            && M2BATTLE_PAIRS
                .iter()
                .any(|(aw, _)| self.units[i].mu_id == *aw);
        #[cfg(not(feature = "debug-tools"))]
        let forced = false;
        if !forced && !is_beam_class_1002(&self.units[i].un_type) {
            return false;
        }
        let Some(params) = self.spa_combat.clone() else {
            return false;
        };
        let Some(attacker) = self.units[i].combat.clone() else {
            return false;
        };
        // 已开火后的每帧：①开火持续阶段（sub_4520C0）：`+1776 += dt`，`> Q+764`（1.0s）时
        // 结束并再扣一笔 `Q+324` 燃料（第二笔 800）；②光束飞行（sub_457CA0 61663-61668）：
        // `this+348 > 0.05` 且 `>= Q+760*0.001`（3.0s）才命中结算。本轮不建真实光束对象/
        // 轨迹/特效，只按累计飞行时间到点结算一次；之后仍受 `beam_shots==0` 单发上限约束。
        if attacker.beam_shots > 0 {
            if !attacker.beam_window_closed {
                let elapsed = attacker.beam_elapsed + dt;
                let fire_window = params.fire_window_sec as f32;
                if elapsed > fire_window {
                    let fuel_cost = params.fuel_cost;
                    let before_fuel = self.units[i].fuel;
                    if let Some(stats) = self.units[i].combat.as_mut() {
                        stats.beam_elapsed = elapsed;
                        stats.beam_window_closed = true;
                        // docs/199：sub_4520C0 在 >Q+764 时置 unit+1856=1（槽 1 请求）。
                        stats.beam_slot1_requested = true;
                    }
                    self.units[i].fuel = (before_fuel - fuel_cost).max(0);
                    self.units[i].cooldown = 0.0;
                    let mu = self.units[i].mu_id.clone();
                    let line = format!(
                        "[M2-0x1002 t={:.2}s] {} 开火持续 {:.3}s > Q+764 {:.3}s 结束（sub_4520C0）：再扣燃料 {} → {}（本发两笔共 {}）",
                        self.battle_elapsed,
                        mu,
                        elapsed,
                        fire_window,
                        before_fuel,
                        self.units[i].fuel,
                        fuel_cost * 2,
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    let slot1_line = format!(
                        "[M2-0x1002 t={:.2}s] {} 槽1触发（+1856=1，sub_4520C0）：光束对象 slot1 请求启动，按文档还需本槽独立飞行满 Q+760×0.001 {:.3}s 才命中（docs/199）",
                        self.battle_elapsed,
                        mu,
                        (params.q760 * 0.001) as f32
                    );
                    self.push_log(slot1_line.clone());
                    println!("[SLG] {slot1_line}");
                    // 真实 0x1002 槽 1 请求/启动：原版 sub_4520C0 置 +1856 → 457890 启槽 1 并触发 SE20。
                    self.push_sfx_event(SlgSfxEvent::BeamStart);
                } else if let Some(stats) = self.units[i].combat.as_mut() {
                    stats.beam_elapsed = elapsed;
                }
            }
            // 命中门控与结算（sub_457CA0）：飞行满 `Q+760*0.001`（3.0s）才进伤害分支；
            // 命中帧读攻击方当前 `+564`（首发后 SP=0、倍率保持 1.0）；槽 0 基数 Q+752。
            if !attacker.beam_hit_done {
                let flight = attacker.beam_flight + dt;
                let hit_delay = (params.q760 * 0.001) as f32;
                if flight > 0.05 && flight >= hit_delay {
                    if let Some(stats) = self.units[i].combat.as_mut() {
                        stats.beam_flight = flight;
                        stats.beam_hit_done = true;
                        // 仅可视命中闪光寿命计时：记录命中发生时的战斗时钟（不改规则/伤害）。
                        stats.beam_hit_at = Some(self.battle_elapsed);
                    }
                    let target_live = self.units[target_idx].alive;
                    let target_combat = self.units[target_idx].combat.clone();
                    let attacker_now = self.units[i].combat.clone();
                    if target_live {
                        if let (Some(att), Some(target)) = (attacker_now, target_combat) {
                            let base = params.damage_base(0);
                            let raw = beam_damage_raw(&att, &target, base);
                            let old_hp = self.units[target_idx].hp;
                            let (new_hp, dealt, killed) = apply_beam_damage(old_hp, raw);
                            self.units[target_idx].hp = new_hp;
                            self.units[target_idx].hits_taken += 1;
                            let attacker_mu = self.units[i].mu_id.clone();
                            let target_mu = self.units[target_idx].mu_id.clone();
                            let target_name = self.units[target_idx].name.clone();
                            let attacker_aw = self.units[i].is_aw();
                            let target_aw = self.units[target_idx].is_aw();
                            let (dx, dy, dz) = (
                                self.units[target_idx].pos[0] - self.units[i].pos[0],
                                self.units[target_idx].pos[1] - self.units[i].pos[1],
                                self.units[target_idx].pos[2] - self.units[i].pos[2],
                            );
                            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                            let line = format!(
                                "[M2-0x1002 t={:.2}s] {} 光束槽0命中 {}「{}」：HP {}→{}，伤害 {}（raw={:.5} = (SP倍率{:.2}+1)×基数{}×攻击{:.2} − (目标SP倍率{:.2}+1)×防御{:.2}×装甲{}；距离{:.1}∈({:.0},{:.0})；飞行{:.3}s≥Q+760×0.001 {:.3}s；当前燃料{}；SP {}，倍率{:.2}）",
                                self.battle_elapsed,
                                attacker_mu,
                                target_mu,
                                target_name,
                                old_hp,
                                new_hp,
                                dealt,
                                raw,
                                att.sp_ratio,
                                base as f32,
                                att.attack,
                                target.sp_ratio,
                                target.defense,
                                target.armor,
                                dist,
                                params.min_range,
                                params.max_range,
                                flight,
                                hit_delay,
                                self.units[i].fuel,
                                att.sp,
                                att.sp_ratio,
                            );
                            self.push_log(line.clone());
                            println!("[SLG] {line}");
                            // 真实 0x1002 槽 0 命中结算（原版 sub_457CA0 播 SE21）；击毁同属这一次命中。
                            self.push_sfx_event(SlgSfxEvent::BeamHit);
                            if killed {
                                self.units[target_idx].alive = false;
                                self.units[target_idx].target_mu = None;
                                // docs/224（仅可视）：真实 0x1002 槽 0 命中把目标 alive 打到 false →
                                // 记录击毁二次爆炸起点/目标（一次；不改任何规则数值）。
                                if let Some(stats) = self.units[i].combat.as_mut() {
                                    stats.mark_kill_fx(&target_mu, self.battle_elapsed);
                                }
                                if attacker_aw && !target_aw {
                                    self.ef_destroyed_by_aw += 1;
                                } else if !attacker_aw && target_aw {
                                    self.aw_lost += 1;
                                }
                                let kill_line = format!(
                                    "[M2-0x1002 t={:.2}s] {} 光束槽0击毁 {}「{}」",
                                    self.battle_elapsed, attacker_mu, target_mu, target_name
                                );
                                self.push_log(kill_line.clone());
                                println!("[SLG] {kill_line}");
                            }
                            // docs/200：debug 收尾延后到槽 1 命中之后（debug_beam_after_slot_hit(1)），
                            // 以便真机 beamtest 同时验证槽 0 与槽 1 两次命中；槽 0 命中时不再压 HP。
                        }
                    }
                } else if let Some(stats) = self.units[i].combat.as_mut() {
                    stats.beam_flight = flight;
                }
            }
            // docs/199/200：槽 1（+1856 请求 → 光束对象 4576A0 每帧 457890：1888=1、obj+348=0 →
            // 457CA0 按 slot=1 选 Q+756 基数）。请求在窗口关闭当 tick 置位，从下一 tick 开始累计飞行。
            if attacker.beam_slot1_requested && !attacker.beam_slot1_hit_done {
                let flight = if attacker.beam_slot1_started {
                    attacker.beam_slot1_flight + dt
                } else {
                    // 启动帧：457890 置 obj+348=0，随后本帧 457CA0 计入 dt。
                    dt
                };
                let hit_delay = (params.q760 * 0.001) as f32;
                if flight > 0.05 && flight >= hit_delay {
                    if let Some(stats) = self.units[i].combat.as_mut() {
                        stats.beam_slot1_started = true;
                        stats.beam_slot1_flight = flight;
                        stats.beam_slot1_hit_done = true;
                        stats.beam_slot1_hit_at = Some(self.battle_elapsed);
                    }
                    let target_live = self.units[target_idx].alive;
                    let target_combat = self.units[target_idx].combat.clone();
                    let attacker_now = self.units[i].combat.clone();
                    if target_live {
                        if let (Some(att), Some(target)) = (attacker_now, target_combat) {
                            let base = params.damage_base(1);
                            let raw = beam_damage_raw(&att, &target, base);
                            let old_hp = self.units[target_idx].hp;
                            let (new_hp, dealt, killed) = apply_beam_damage(old_hp, raw);
                            self.units[target_idx].hp = new_hp;
                            self.units[target_idx].hits_taken += 1;
                            let attacker_mu = self.units[i].mu_id.clone();
                            let target_mu = self.units[target_idx].mu_id.clone();
                            let target_name = self.units[target_idx].name.clone();
                            let attacker_aw = self.units[i].is_aw();
                            let target_aw = self.units[target_idx].is_aw();
                            let (dx, dy, dz) = (
                                self.units[target_idx].pos[0] - self.units[i].pos[0],
                                self.units[target_idx].pos[1] - self.units[i].pos[1],
                                self.units[target_idx].pos[2] - self.units[i].pos[2],
                            );
                            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                            let line = format!(
                                "[M2-0x1002 t={:.2}s] {} 光束槽1命中 {}「{}」：HP {}→{}，伤害 {}（raw={:.5} = (SP倍率{:.2}+1)×基数{}×攻击{:.2} − (目标SP倍率{:.2}+1)×防御{:.2}×装甲{}；距离{:.1}∈({:.0},{:.0})；飞行{:.3}s≥Q+760×0.001 {:.3}s；当前燃料{}；SP {}，倍率{:.2}）",
                                self.battle_elapsed,
                                attacker_mu,
                                target_mu,
                                target_name,
                                old_hp,
                                new_hp,
                                dealt,
                                raw,
                                att.sp_ratio,
                                base as f32,
                                att.attack,
                                target.sp_ratio,
                                target.defense,
                                target.armor,
                                dist,
                                params.min_range,
                                params.max_range,
                                flight,
                                hit_delay,
                                self.units[i].fuel,
                                att.sp,
                                att.sp_ratio,
                            );
                            self.push_log(line.clone());
                            println!("[SLG] {line}");
                            // 真实 0x1002 槽 1 命中结算（原版 sub_457CA0 播 SE21）；击毁同属这一次命中。
                            self.push_sfx_event(SlgSfxEvent::BeamHit);
                            if killed {
                                self.units[target_idx].alive = false;
                                self.units[target_idx].target_mu = None;
                                // docs/224（仅可视）：真实 0x1002 槽 1 命中击毁 → 记录二次爆炸起点/目标。
                                if let Some(stats) = self.units[i].combat.as_mut() {
                                    stats.mark_kill_fx(&target_mu, self.battle_elapsed);
                                }
                                if attacker_aw && !target_aw {
                                    self.ef_destroyed_by_aw += 1;
                                } else if !attacker_aw && target_aw {
                                    self.aw_lost += 1;
                                }
                                let kill_line = format!(
                                    "[M2-0x1002 t={:.2}s] {} 光束槽1击毁 {}「{}」",
                                    self.battle_elapsed, attacker_mu, target_mu, target_name
                                );
                                self.push_log(kill_line.clone());
                                println!("[SLG] {kill_line}");
                            }
                            // debug 专用收尾：槽 1 命中已取证后压 MU101/MU103 HP 让战局自然 code=7。
                            #[cfg(feature = "debug-tools")]
                            self.debug_beam_after_slot_hit(1);
                        }
                    }
                } else if let Some(stats) = self.units[i].combat.as_mut() {
                    stats.beam_slot1_started = true;
                    stats.beam_slot1_flight = flight;
                }
            }
            return true;
        }
        let Some(target) = self.units[target_idx].combat.clone() else {
            return true; // 光束类但目标无机师系数：不结算，也不退回占位
        };
        let (dx, dy, dz) = (
            self.units[target_idx].pos[0] - self.units[i].pos[0],
            self.units[target_idx].pos[1] - self.units[i].pos[1],
            self.units[target_idx].pos[2] - self.units[i].pos[2],
        );
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        // 真实距离门控（sub_451E30 只判目标/距离/夹角，没有 SP≥100 或燃料足的门槛）。
        // `beam_shots > 0` 是第一版的单发上限（连射/冷却/SP 回充未接），不是原版规则。
        if attacker.beam_shots > 0 || !attacker.in_beam_range(dist, &params) {
            return true;
        }
        let base = params.damage_base(0);
        let fuel_cost = params.fuel_cost;
        let fire_window = params.fire_window_sec as f32;

        // 可视光束的结束点/命中点 = 开火当帧的真实目标（3D 位置由 SlgReal3d 从实例世界平移取）。
        let fire_target_mu = self.units[target_idx].mu_id.clone();
        // 消耗（先于伤害）：sub_451E30（SP 先扣，SP>100 才重算倍率；否则 SP=0 且倍率保持），
        // 燃料 Q+324 只扣第一笔（sub_4520C0 持续结束时的第二笔未接）。
        {
            let me = &mut self.units[i];
            if let Some(stats) = me.combat.as_mut() {
                stats.consume_fire_sp();
                stats.beam_shots += 1;
                stats.beam_elapsed = 0.0;
                stats.beam_window_closed = false;
                stats.beam_flight = 0.0;
                stats.beam_hit_done = false;
                stats.beam_slot1_requested = false;
                stats.beam_slot1_started = false;
                stats.beam_slot1_flight = 0.0;
                stats.beam_slot1_hit_done = false;
                stats.beam_target_mu = Some(fire_target_mu);
                stats.beam_hit_at = None;
                stats.beam_slot1_hit_at = None;
                stats.kill_fx_at = None;
                stats.kill_fx_target_mu = None;
            }
            me.fuel = (me.fuel - fuel_cost).max(0);
            me.cooldown = fire_window;
            me.shots_fired += 1;
        }
        // 开火当帧只记发射与预计伤害，不扣目标 HP：sub_457CA0 要飞行满 Q+760*0.001(3.0s)
        // 才进入命中分支（命中帧读 `att+564`，此刻 SP 已扣，倍率用扣后值）。
        let attacker_after = self.units[i].combat.clone().unwrap_or_else(|| attacker.clone());
        let raw_pred = beam_damage_raw(&attacker_after, &target, base);
        let attacker_aw = self.units[i].is_aw();
        if attacker_aw {
            self.shots_fired_aw += 1;
        } else {
            self.shots_fired_ef += 1;
        }
        let attacker_mu = self.units[i].mu_id.clone();
        let target_mu = self.units[target_idx].mu_id.clone();
        let target_name = self.units[target_idx].name.clone();
        let hit_delay = (params.q760 * 0.001) as f32;
        let line = format!(
            "[M2-0x1002 t={:.2}s] {} 光束槽0发射（sub_451E30）→ {}「{}」：距离{:.1}∈({:.0},{:.0})，基数{}，SP {}→{}，倍率{:.2}，燃料→{}；预计命中伤害 raw={:.5}→{}（飞行满 Q+760×0.001={:.3}s 才结算，sub_457CA0）",
            self.battle_elapsed,
            attacker_mu,
            target_mu,
            target_name,
            dist,
            params.min_range,
            params.max_range,
            base as f32,
            attacker.sp,
            attacker_after.sp,
            attacker_after.sp_ratio,
            self.units[i].fuel,
            raw_pred,
            raw_pred as i64,
            hit_delay,
        );
        self.push_log(line.clone());
        println!("[SLG] {line}");
        // 真实 0x1002 槽 0 发射（原版 sub_451E30 → 457890 播 SE20）。
        self.push_sfx_event(SlgSfxEvent::BeamStart);
        true
    }

    /// 与 `i` 阵营不同、存活的最近单位下标（平方距离，坐标取矩阵平移；并列取下标小者）。
    fn nearest_living_enemy(&self, i: usize) -> Option<usize> {
        let me = &self.units[i];
        // docs/251（debug `m2realjudge`）+ docs/254（默认可玩流程）：M1 占位必须回避
        // MU101/MU201 这一对（它们只由真实规则结算 HP）。两条真实对互斥，合并成一个入口；
        // 都不生效时 `pair` 恒 None → 选择逻辑逐字不变。
        let pair = self.placeholder_pair();
        let mut best: Option<(usize, f32)> = None;
        for (j, other) in self.units.iter().enumerate() {
            if !other.alive || other.faction == me.faction {
                continue;
            }
            if pair.is_some_and(|(o, t)| j == o || j == t) {
                continue;
            }
            let dx = other.pos[0] - me.pos[0];
            let dy = other.pos[1] - me.pos[1];
            let dz = other.pos[2] - me.pos[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            match best {
                Some((_, bd)) if d2 >= bd => {}
                _ => best = Some((j, d2)),
            }
        }
        best.map(|(j, _)| j)
    }

    /// docs/251（仅 debug-tools `--cam-script m2realjudge`）：M1 占位必须**回避**的两个单位下标
    /// `(MU101 owner, MU201 target)`——这一对的 HP 只由真实子集（WE200/WE202/WE670）结算，
    /// 占位既不能当攻击者也不能当目标，否则真实 HP 会被占位公式污染。
    ///
    /// 其它路线（默认局 / preview / m2approach / m2gunfight / m2heavy / m2efduel）恒 `None`
    /// → 下面的占位规则与选敌逻辑一个字节都不变。
    fn real_judge_pair(&self) -> Option<(usize, usize)> {
        #[cfg(feature = "debug-tools")]
        {
            let d = self.debug_m2approach.as_ref()?;
            if d.real_judge {
                return Some((d.owner_idx, d.target_idx));
            }
        }
        None
    }

    /// docs/251（仅 debug-tools / 仅 `m2realjudge`）：当前是否处于「真实战斗 + 真实判定」路线。
    ///
    /// 默认局与所有旧路线（preview/m2approach/m2gunfight/m2heavy/m2efduel）恒 `false`。
    pub fn real_judge_demo_enabled(&self) -> bool {
        #[cfg(feature = "debug-tools")]
        {
            if let Some(d) = self.debug_m2approach.as_ref() {
                return d.real_judge;
            }
        }
        false
    }

    /// docs/252（仅 debug-tools / 仅 `--cam-script m2realjudgeloss`）：当前是否处于
    /// 「占位伤害已压制」的调试路线（= `real_judge` + `suppress_placeholder_damage`）。
    ///
    /// 默认局、`--slg-preview`、`m2efduel`、`m2heavy`、`m2approach`、`m2gunfight`、以及
    /// **不带该开关的 `m2realjudge`** 恒 `false`。
    pub fn placeholder_damage_suppressed(&self) -> bool {
        // docs/279：**仅单测夹具**「只有 MU100 真实」的长计时线：压制全部 M1 占位伤害。
        #[cfg(all(feature = "slg-real", test))]
        if self.m1_mu100_only_fixture
            || self.m1_mu102_only_fixture
            || self.m1_mu103_only_fixture
            || self.m1_mu104_only_fixture
            || self.m1_mu105_only_fixture
            || self.m1_mu202_only_fixture
            || self.m1_mu206_only_fixture
        {
            return true;
        }
        #[cfg(feature = "debug-tools")]
        {
            if let Some(d) = self.debug_m2approach.as_ref() {
                return d.real_judge && d.suppress_placeholder_damage;
            }
        }
        false
    }

    /// docs/251（仅 debug-tools / 仅 `m2realjudge`）：`--time-scale N` 的当前倍率
    /// （**只在本路线生效**；其它路线恒 1）。
    pub fn time_scale(&self) -> u32 {
        self.effective_time_scale()
    }

    /// `tick()` 实际使用的子步数：只有 `m2realjudge` 路线会 > 1（并夹到 1..=64）。
    fn effective_time_scale(&self) -> u32 {
        if self.real_judge_demo_enabled() {
            self.real_judge_time_scale.clamp(1, MAX_TIME_SCALE)
        } else {
            1
        }
    }

    /// docs/251（仅 debug-tools / 仅 `m2realjudge`）：设置 `--time-scale N`（1..=`MAX_TIME_SCALE`）。
    ///
    /// 拒绝 0/超上限/非本路线（返回 `Err`，**不改**任何状态）。**时间加速属调试，非原版**。
    #[cfg(feature = "debug-tools")]
    pub fn debug_set_time_scale(&mut self, scale: u32) -> Result<(), String> {
        if !self.real_judge_demo_enabled() {
            return Err(
                "--time-scale 只对 --cam-script m2realjudge 生效（当前路线 real_judge=false；不改任何状态）"
                    .to_owned(),
            );
        }
        if scale == 0 || scale > MAX_TIME_SCALE {
            return Err(format!(
                "--time-scale 需要 1..={MAX_TIME_SCALE}，拿到 {scale}"
            ));
        }
        self.real_judge_time_scale = scale;
        Ok(())
    }

    /// 存活数 `(AW, EF)`。
    fn living_counts(&self) -> (usize, usize) {
        let aw = self
            .units
            .iter()
            .filter(|u| u.alive && u.faction == Faction::Aw)
            .count();
        let ef = self
            .units
            .iter()
            .filter(|u| u.alive && u.faction == Faction::Ef)
            .count();
        (aw, ef)
    }

    /// 原版活链头 `byte[head+12] > 0x7F`：链头即哨兵/分界（等价于空链）。
    /// `Vec` 为空也按空链处理（原版此时取到的是分界哨兵，docs/250 §3.1；docs/270 D5）。
    fn head_ends_active_chain(&self) -> bool {
        self.units
            .first()
            .map_or(true, |u| u.chain_kind > 0x7F)
    }

    /// 胜负判定（docs/174 §7.3 的原版顺序：**6 → 7 → 1 → 2 → 3 → 4 → 5**）。
    /// 调用方保证当前尚未出结果（`last_code == None`）。
    fn judge(&self) -> Option<u8> {
        // code 6（0x10）：#220 ON && ctx+8==-1 && ctx+64 <= 0.0001 → 负。
        if self.rules.timeout_lose && self.timer <= 0.0001 {
            return Some(6);
        }
        // code 7（0x20；#221 不命中 sub_431D30（非 YES/ON/AND）时再或 0x40）：
        // 保护名单公式（见 check_protected）。
        // 原版无条件 `ctx+7508 |= 0x20`，所以恒检查。
        if self.check_protected() {
            return Some(7);
        }
        // code 1（0x01）：#200 ON。原版先取链头；`byte[head+12] > 0x7F` 直接胜
        // （0x42FBB4 cmp byte[ecx+0xc],0x7f / 0x42FBB8 ja 0x42FBE6；伪 C 36456-36461）。
        // 否则扫到活链分界，找不到“活着的敌单位”才胜（docs/270 D5）。
        if self.rules.all_enemy_dead_win
            && (self.head_ends_active_chain() || self.living_counts().1 == 0)
        {
            return Some(1);
        }
        // code 2 / 3：M1 未启用（骨架，见 check_extra_codes）。
        if let Some(code) = self.check_extra_codes() {
            return Some(code);
        }
        // code 4（到达点取胜）：docs/268/269。**独立开关**（默认关）—— 与 M1_ENABLE_EXTRA_CODES 无关；
        // 位置在原版顺序 code 3 之后、code 5 之前。开关关 → 一次也不调用（0111/0121 行为不变）。
        if M1_ENABLE_ARRIVAL_CODE4 {
            if let Some(code) = self.check_arrival() {
                return Some(code);
            }
        }
        // code 5（0x04）：#210 ON && ctx+8==-1 && ctx+64 <= 0.0001 → 胜（与 #220 互斥）。
        if self.rules.timeout_win && self.timer <= 0.0001 {
            return Some(5);
        }
        None
    }

    /// code 7：照抄 docs/174 §7.3 的 `v180[0..7]` 语义。
    ///
    /// - `v[i]=1`；空槽 → `((~0x7508_mask)>>6)&1`：AND（0x20，bit6=0）→ **1**；
    ///   ANY（0x60，bit6=1）→ **0**；
    /// - 名单里的 MU 在活单位里找到 → `v[i]=0`；
    /// - ANY（`#221` 不命中 `sub_431D30`，即不是精确 `YES`/`ON`/`AND`）：任一 `v[i]!=0` → 负；
    ///   AND：全部 `v[i]!=0` → 负（= 名单里**全部** MU 阵亡；空槽恒 1 不挡）。
    ///
    /// 单名单 + AND（mp01_1_1 `[MU103]`、mp01_2_1 `[MU100]`）：该 MU 死 → 负。
    fn check_protected(&self) -> bool {
        let mut v = [1u8; 8];
        for (i, name) in self.rules.protected.iter().enumerate() {
            if name.is_empty() {
                // ((~mask) >> 6) & 1：AND 模式（mask 无 0x40）→ 1；ANY → 0。
                v[i] = if self.rules.protected_any { 0 } else { 1 };
            } else if self
                .units
                .iter()
                .any(|u| u.alive && u.mu_id.eq_ignore_ascii_case(name))
            {
                v[i] = 0;
            }
        }
        if self.rules.protected_any {
            v.iter().any(|&x| x != 0)
        } else {
            v.iter().all(|&x| x != 0)
        }
    }

    /// **M1 未启用的 code 2/3 通用检查器骨架**（docs/174 §7.3）。
    ///
    /// - code 2（`#201` ON + `#202..#209` 名单）：8 个指定 MU 在活单位里全找不到 → 胜；
    ///   活链头 `byte[head+12] > 0x7F`（空链）→ 直接胜（docs/270 D5）；
    /// - code 3（`#230` ≠ 0）：总击坠（M1 用本场 AW 击毁 EF 数）≥ 阈值 → 胜；
    /// - code 4（`#211` ON）**不在这里**：由独立开关 [`M1_ENABLE_ARRIVAL_CODE4`] 门控的
    ///   [`SlgScene::check_arrival`] 实现（docs/269），保持 `M1_ENABLE_EXTRA_CODES=false` 不动。
    ///
    /// 通过常量 [`M1_ENABLE_EXTRA_CODES`] 保持关闭：mp01_1_1 / mp01_2_1 靠 code 1 / 6 / 7 即可闭环。
    pub(super) fn check_extra_codes(&self) -> Option<u8> {
        if !M1_ENABLE_EXTRA_CODES {
            return None;
        }
        self.check_extra_codes_enabled()
    }

    /// [`Self::check_extra_codes`] 去掉生产总闸后的分支体。
    ///
    /// docs/270：`pub(super)` 仅为单测直接覆盖 code 2（`M1_ENABLE_EXTRA_CODES` 是常量 false，
    /// 默认局仍由 [`Self::check_extra_codes`] 的总闸挡住）。这里不读也不改那个常量。
    pub(super) fn check_extra_codes_enabled(&self) -> Option<u8> {
        if self.rules.specified_mu_dead_win {
            // 原版 0x42FC8E cmp byte[ecx+0xc],0x7f / 0x42FC92 ja 0x42FCFD：
            // 链头即分界 → 空链直接胜（伪 C 36486-36491；docs/270 D5）。
            if self.head_ends_active_chain() {
                return Some(2);
            }
            let targets = self.rules.target_list();
            if !targets.is_empty()
                && targets.iter().all(|name| {
                    !self
                        .units
                        .iter()
                        .any(|u| u.alive && u.mu_id.eq_ignore_ascii_case(name))
                })
            {
                return Some(2);
            }
        }
        if self.rules.kill_threshold > 0
            && i64::from(self.ef_destroyed_by_aw) >= self.rules.kill_threshold
        {
            return Some(3);
        }
        // code 4（到达）：见 check_arrival（独立开关，不随本骨架开启）。
        None
    }

    /// code 4「到达点取胜」（docs/268 §1.3 / docs/269）：
    ///
    /// 门：`#211` ON（`rules.arrival_win`）且 `#82` 到达网格已装载（`arrival_mesh.is_some()`，=
    /// 原版 `ctx+744 != 0`）。然后照原版的循环顺序：
    ///
    /// ```text
    /// v172 = 0
    /// for u in 全体单位（M1 = self.units 顺序）:
    ///     if !u.alive { continue }                    // u+1192 <= 0（还没死）
    ///     for 槽 in #212..#219（按槽序）:
    ///         if 槽空 || 槽名 != u.mu_id { continue }  // id/gen 匹配 → M1 用 MU 名
    ///         v172 = 1
    ///         if 四边形数 == 0 { continue }            // 原版 ctx+760 == 0：本槽不做几何检查
    ///         for k in 0..四边形数:
    ///             if !(dot(normalize(mid_k − u.pos), N[k]) > 0.0) {
    ///                 return None                     // ★ 任一 ≤0/NaN → 整条 code 4 放弃（去查 code 5）
    ///             }
    /// if v172 != 0 { Some(4) } else { None }
    /// ```
    ///
    /// 「整条放弃」是原版怪癖（`0x430016 jne 0x4300B0`）：只要有一个「匹配的槽 × 活着的单位」没过
    /// 几何，同 tick 其它单位即便在区域内也不判胜（下一逻辑帧重来）。所以这里**不能**在第一个通过
    /// 几何的匹配单位处提前 `return Some(4)`。
    ///
    /// M1 近似：原版按句柄 `(id&0xFFF, gen&0xFFFFF)` 匹配 + 活链遍历；M1 没有句柄/代次，按
    /// `mu_id`（ASCII 不区分大小写，同 check_protected 口径）匹配，`u.alive`（hp>0）近似
    /// `float[u+1192] <= 0`（docs/268 §2.5 / §8 C4-6）。
    pub(super) fn check_arrival(&self) -> Option<u8> {
        if !self.rules.arrival_win {
            return None;
        }
        let mesh = self.arrival_mesh.as_ref()?;
        let mut matched = false;
        for u in &self.units {
            if !u.alive {
                continue;
            }
            for name in self.rules.arrival_mus.iter() {
                if name.is_empty() || !u.mu_id.eq_ignore_ascii_case(name) {
                    continue;
                }
                matched = true;
                if mesh.quads.is_empty() {
                    // 原版 ctx+760 == 0：本槽无几何要查 → 下一槽（v172 已置 1）。
                    continue;
                }
                if !mesh.contains(u.pos) {
                    // ★ 任一四边形 dot ≤ 0 / NaN → 整条 code 4 放弃（不是只跳这个单位/槽）。
                    return None;
                }
            }
        }
        if matched {
            Some(4)
        } else {
            None
        }
    }

    /// 收尾到点：形成 outcome（一次性），胜利时构造结果写回包。
    fn finalize(&mut self) {
        let Some(code) = self.last_code else {
            return;
        };
        let win = code <= 5;
        self.win = Some(win);
        let outcome = if !win {
            SlgOutcome::GameOver
        } else if self.rules.result_route_on {
            SlgOutcome::Result
        } else {
            SlgOutcome::Advance
        };
        if win && self.victory_write.is_none() {
            self.victory_write = Some(self.build_victory_write());
        }
        self.finished = true;
        self.outcome = Some(outcome);
        let line = format!(
            "[{SLG_M1_TAG}] 收尾完成（ctx+428={:.3}s > 0.60s）→ {:?}：#26={}，code={}",
            self.finish_elapsed,
            outcome,
            if self.rules.result_route_on { "ON" } else { "OFF" },
            code
        );
        self.push_log(line.clone());
        println!("[SLG] [{SLG_M1_TAG}] {} 收尾完成 → {:?}（code={}）", self.table_name, outcome, code);
    }

    /// **M1 占位**结果块（docs/175 §3.2/§3.4/§4/§5.1 的字段关系，数值全是占位）：
    ///
    /// - `soa.count = 7`；
    /// - `arr_a[i]` = 该类**创建数**（本场全部 19 / 21 个单位在开局一次性创建；M1 无增援），
    ///   分类用 [`placeholder_result_row`]：`(UN 末 nibble) % 6`（**占位**，非原版 0x1000 类判断）；
    /// - `arr_b[i] = 0`（原版语义未证 docs/175 §3.4/§10；置 0 避免 style 2 清行）；
    /// - `arr_c[i]` = 我方击毁的敌方单位数，按被击毁者同一行映射分组；
    /// - `arr_d[i] = 100 × arr_c[i]`（战斗评价占位分）；`arr_e[i] = 25 × arr_c[i]`（额外得分占位）；
    /// - `arr_f[i] = arr_d[i] + arr_e[i]`（docs/175 §3.4 `sub_435840` 的 arrF=arrD+arrE）；
    /// - `a_i[k] = arr_d[k+1] + arr_e[k+1]`（记录 k ↔ 结果行 k+1，docs/175 §3.2/§4），
    ///   `b_i[k] = arr_c[k+1]`，`score_total = Σ a_i[0..5]`，`kill_total = Σ b_i[0..5]`
    ///   （M1 占位：decoder 把 TOTAL c5 当旧 P+712 + score_total、c4 当旧 P+720 + kill_total）。
    fn build_victory_write(&self) -> SlgVictoryWrite {
        let mut soa = SlgResultSoa::default();
        soa.count = RESULT_ROWS as u32;
        for u in &self.units {
            soa.arr_a[u.class_row] += 1;
            if u.faction == Faction::Ef && !u.alive {
                soa.arr_c[u.class_row] += 1;
            }
        }
        for i in 0..RESULT_ROWS {
            soa.arr_d[i] = 100 * soa.arr_c[i];
            // M1 占位额外得分：每击坠 25 分（故意非 0，好让 arrF=arrD+arrE 的关系可被测试盯住）。
            soa.arr_e[i] = 25 * soa.arr_c[i];
            soa.arr_f[i] = soa.arr_d[i] + soa.arr_e[i];
        }
        let mut w = SlgVictoryWrite {
            soa,
            a_i: [0; 5],
            b_i: [0; 5],
            score_total: 0,
            kill_total: 0,
        };
        for k in 0..5 {
            w.a_i[k] = w.soa.arr_d[k + 1].saturating_add(w.soa.arr_e[k + 1]);
            w.b_i[k] = w.soa.arr_c[k + 1];
        }
        w.score_total = w.a_i.iter().sum();
        w.kill_total = w.b_i.iter().sum();
        w
    }

    // =====================================================================
    // 公共 API（lead 的 AdvScene 按此调用）
    // =====================================================================

    /// 输入处理：
    /// * **相机控制（docs/185 §4，真实 3D 已加载时生效）**：
    ///   - `Up/Down/Left/Right` → `sub_44E6B0(0,±32)` / `(±32,0)`：pitch/yaw ±32×0.005，pitch 限 |p|<0.4π；
    ///   - `Wheel` → `sub_44E080(∓96)`：向上滚拉近、向下滚拉远（原版小键盘 ±；滚轮映射 docs/185 标 C，暂按此语义）；
    ///   - 鼠标按在 `pgcpad1`（270..307,434..471）拖动 → `sub_44E6B0(dx,dy)` 旋转；
    ///     按在 `pgcpad0`（333..370,434..471）拖动 → `sub_44E2F0(dx,-dy)` 平移（只动 ringB x/z）；
    ///   - 按在手柄上产生的释放 `Click` 被吞掉，不会误触 M1 开打；未按在手柄上的 Click 仍走 M1 占位开打。
    ///   - 未接：`C` 切 cam1↔cam2（rt-gfx `InputEvent` 目前没有字母键事件）、小键盘 2/4/6/8/±、`Space` 对焦、
    ///     `0..5` 选机与 7 类指令键；这些待原始键码事件接入（docs/185 §4）。
    /// * **M1 占位交互（非原版输入映射）**：
    ///   - `Confirm`（Enter）或未被吞掉的 `Click`（左键）→ 开打 + [`Self::issue_all_attack`]；
    ///   - `Cancel`（Esc）→ 不下令直接开打（可观察 GameOver 占位）；已开打后无操作；
    ///   - 其它事件忽略（`_ => {}` 兜底，不 panic）。
    ///
    /// 进场景后先冻结（[`Self::awaiting_order`]）直到收到上述指令：避免真实窗口里转场
    /// 吞掉点击后，战斗无人操作 2.5s 自动全灭回标题（docs/177 §4.6 真机反馈修正）。
    pub fn handle(&mut self, event: rt_gfx::input::InputEvent) {
        match event {
            InputEvent::Up => self.cam_rotate(0.0, 32.0),
            InputEvent::Down => self.cam_rotate(0.0, -32.0),
            InputEvent::Left => self.cam_rotate(32.0, 0.0),
            InputEvent::Right => self.cam_rotate(-32.0, 0.0),
            InputEvent::Wheel { delta } => {
                if delta > 0 {
                    self.cam_zoom(-96.0);
                } else if delta < 0 {
                    self.cam_zoom(96.0);
                }
            }
            InputEvent::PointerDown { x, y } => {
                self.mouse_pos = Some([x, y]);
                self.cam_drag = match cam_pad_at(x, y) {
                    Some(true) => Some(CamPadDrag::Rotate { last: [x, y] }),
                    Some(false) => Some(CamPadDrag::Pan { last: [x, y] }),
                    None => None,
                };
                self.cam_click_suppressed = self.cam_drag.is_some();
            }
            InputEvent::PointerMove { x, y } => {
                self.mouse_pos = Some([x, y]);
                if let Some(drag) = self.cam_drag {
                    match drag {
                        CamPadDrag::Rotate { last } => {
                            let (dx, dy) = (x - last[0], y - last[1]);
                            self.cam_drag = Some(CamPadDrag::Rotate { last: [x, y] });
                            self.cam_rotate(dx, dy);
                        }
                        CamPadDrag::Pan { last } => {
                            let (dx, dy) = (x - last[0], y - last[1]);
                            self.cam_drag = Some(CamPadDrag::Pan { last: [x, y] });
                            self.cam_pan(dx, -dy);
                        }
                    }
                }
            }
            InputEvent::PointerUp { .. } => self.cam_drag = None,
            InputEvent::PointerLeave => {
                self.cam_drag = None;
                self.mouse_pos = None;
            }
            InputEvent::SlgKey(vk) => self.handle_slg_key(vk),
            InputEvent::Confirm => {
                self.cam_click_suppressed = false;
                // docs/241：预览装载/进行中不落 M1 全军攻击；预览结束帧的 Enter = 返回 M1 等待。
                // 注意：预览已装载但仍 awaiting_order 时，Enter 仍是“确认开打”（走 issue_all_attack
                // 的 debug_m2approach 分支，只启动预览任务不下 M1 全军攻击令）。
                // docs/251：`m2realjudge` 路线**没有**“返回 M1 等待”语义（真结算）；战斗中的
                // Enter/左键一律忽略，结局由 judge 决定。
                #[cfg(feature = "debug-tools")]
                if self.debug_preview_active() && !self.awaiting_order {
                    if self.real_judge_demo_enabled() {
                        return;
                    }
                    if self.debug_preview_is_finished() {
                        self.debug_preview_return("Enter（预览结束）");
                    }
                    return;
                }
                self.awaiting_order = false;
                self.issue_all_attack();
            }
            InputEvent::Click { x, y } => {
                if self.cam_click_suppressed {
                    self.cam_click_suppressed = false;
                } else if self.hud_console_click(x, y) {
                    // docs/204：底部细条点击只折叠/展开 HUD 控制台，不当作开打指令。
                } else {
                    // docs/241：预览装载/进行中左键不落 M1 开打；预览结束帧的左键 = 返回 M1 等待。
                    #[cfg(feature = "debug-tools")]
                    if self.debug_preview_active() && !self.awaiting_order {
                        // docs/251：`m2realjudge` 不返回 M1 等待（真结算）。
                        if self.real_judge_demo_enabled() {
                            return;
                        }
                        if self.debug_preview_is_finished() {
                            self.debug_preview_return("Click（预览结束）");
                        }
                        return;
                    }
                    self.awaiting_order = false;
                    self.issue_all_attack();
                }
            }
            InputEvent::Cancel => {
                // docs/241：**不**把 Esc 当作预览返回键（standalone 的 Esc 由窗口层直接退出；
                // normal SlgScene 的 Esc 在未装载预览时保持原 Cancel 语义）。预览已装载时
                // Cancel 若仍走「不下令开打」会与 debug_m2approach 抢占 tick → 这里只忽略。
                #[cfg(feature = "debug-tools")]
                if self.debug_preview_active() {
                    return;
                }
                if self.awaiting_order {
                    self.awaiting_order = false;
                    println!(
                        "[SLG] [{SLG_M1_TAG}] Esc：不下令直接开打（M1 占位）—— 待机舰队会被 EF 打光 → GameOver 占位（type 17 → 回标题/退出）"
                    );
                }
            }
            _ => {}
        }
    }

    fn cam_rotate(&mut self, a2: f32, a3: f32) {
        if let Some(r3d) = self.real3d.as_mut() {
            r3d.rotate_camera(a2, a3);
        }
    }

    fn cam_pan(&mut self, a2: f32, a3: f32) {
        if let Some(r3d) = self.real3d.as_mut() {
            r3d.pan_camera(a2, a3);
        }
    }

    fn cam_zoom(&mut self, a: f32) {
        if let Some(r3d) = self.real3d.as_mut() {
            r3d.zoom_camera(a);
        }
    }

    /// 最近鼠标位置（内容坐标 640×480）；供 docs/190 真实 HUD 悬停 f 态命中测试。
    pub(super) fn hud_mouse(&self) -> Option<[f32; 2]> {
        self.mouse_pos
    }

    /// 当前是否正按住相机手柄：Some(true)=pgcpad1 旋转（显示 L 态）、Some(false)=pgcpad0 平移（显示 L 态）、None=未按住。
    pub(super) fn cam_drag_pad(&self) -> Option<bool> {
        match self.cam_drag {
            Some(CamPadDrag::Rotate { .. }) => Some(true),
            Some(CamPadDrag::Pan { .. }) => Some(false),
            None => None,
        }
    }

    /// SLG 原始战斗键（`InputEvent::SlgKey(vk)`，docs/185 §4 / `sub_417A60`；docs/189）。
    ///
    /// 本轮接入：`C`(0x43) 切 cam1↔cam2（`sub_42DA20`→`SlgReal3d::toggle_camera`）；
    /// 小键盘 2/4/6/8(0x62/64/66/68)→`pan_camera`：2=(0,+32)、4=(+32,0)、6=(−32,0)、8=(0,−32)；
    /// 小键盘 +/− (0x6B/0x6D)→`zoom_camera(∓96)`。无真实 3D 时 no-op。
    ///
    /// 未接（原版语义已取证，但需要选中/指令系统）：`Space`(0x20) 对焦/清焦、`0..5`(0x30..0x35)
    /// 选 AW 槽、`H/M/A/F/G/S/R`（Shift→alt）与 `I/O` 下达指令（`sub_44FF40`）；本轮只把
    /// 原始键码送到这里（静默忽略），不改 M1 占位规则/开打状态。
    ///
    /// docs/239（仅 debug-tools，仅 0x0111）：`M`(0x4D) 在 `awaiting_order` 且尚未启用任何
    /// debug_m2approach 时 = **装载真实战斗预览**（`debug_m2heavy_setup` + `debug_m2approach_view`；
    /// WE200+WE202 debug 注入任务，不是原版指令 M=移动）；装载后仍保持 `awaiting_order`，等玩家
    /// Enter/左键正常 Confirm 开打；重复按 M 不重复 setup。未按 M 的默认局/旧路线不变。
    fn handle_slg_key(&mut self, vk: u16) {
        match vk & 0x7FFF {
            0x08 => {
                // docs/241（仅 debug-tools）：Backspace = 结束真实战斗预览并返回 M1 等待
                // （装载后/进行中/结束帧均可；未装载预览时 no-op）。不是原版指令键；normal
                // SlgScene 的 Esc 语义不变，standalone 的 Esc 仍由窗口层直接退出。
                // docs/251：`m2realjudge` **没有**“返回 M1 等待”语义（真结算，结局由 judge 决定）
                // → Backspace 明确拒绝并如实记一行日志，不静默吞掉（避免误以为“按了没用”）。
                #[cfg(feature = "debug-tools")]
                if self.debug_preview_active() {
                    if self.real_judge_demo_enabled() {
                        let line = "[SLG-REALJUDGE] Backspace 被忽略：本路线不恢复 PreviewSnapshot、不返回 M1 等待；结局由 M1 judge 决定（等 code 1/6/7 或 --max-frames 到）".to_owned();
                        println!("[SLG] {line}");
                        self.push_log(line);
                        return;
                    }
                    self.debug_preview_return("Backspace");
                }
            }
            0x43 => {
                self.toggle_camera("C");
            }
            0x62 => self.cam_pan(0.0, 32.0),   // Numpad2：向下平移
            0x64 => self.cam_pan(32.0, 0.0),   // Numpad4：向左平移
            0x66 => self.cam_pan(-32.0, 0.0),  // Numpad6：向右平移
            0x68 => self.cam_pan(0.0, -32.0),  // Numpad8：向上平移
            0x6B => self.cam_zoom(-96.0),      // Numpad+：拉近
            0x6D => self.cam_zoom(96.0),       // Numpad-：拉远
            0x4D => {
                // docs/239（仅 debug-tools，仅 0x0111）：M = 装载真实战斗预览（非原版指令 M）。
                // 无 debug-tools 构建里此臂为空（M 键无效，行为与之前一致）。
                #[cfg(feature = "debug-tools")]
                self.debug_preview_load_on_m();
            }
            _ => {}
        }
    }

    /// docs/239（仅 debug-tools，仅 0x0111）：`M`(0x4D) 的真实战斗预览装载入口。
    ///
    /// 触发条件：`awaiting_order == true`（尚未开打/尚未下令）、`payload == 0x0111`、
    /// `debug_m2approach.is_none()`（尚未启用任何 debug 移动路线；含已按 M 装载 / 旧 m2heavy 直装）。
    /// 动作 = [`Self::debug_m2heavy_setup`] + [`Self::debug_m2approach_view`]（与 `--cam-script m2heavy`
    /// 同一套规则/3D/FX 引擎），**不改 `awaiting_order`**（仍等玩家 Enter/左键正常 Confirm 才开打）。
    /// 成功装载打印清晰提示（普通 stdout + push_log）；重复按 M / 其它 payload / 已开打 / 已启用路线 = no-op。
    #[cfg(feature = "debug-tools")]
    fn debug_preview_load_on_m(&mut self) {
        if !self.awaiting_order || self.payload != 0x0111 || self.debug_m2approach.is_some() {
            return;
        }
        // docs/241：先确保真实 3D 已存在（若此前未加载则按默认 loader 惰性加载），再对
        // **所有会被预览 setup/step 改动的 M1 状态 + 3D 世界矩阵 + 相机 rig** 拍快照。
        // setup 不改相机/3D 世界；view 才覆写相机 → 快照在 setup+view 之前。
        self.ensure_real3d();
        let (owner_world, target_world, camera) = match self.real3d.as_ref() {
            Some(r3d) => (
                r3d.debug_unit_world_rows(M2APPROACH_OWNER),
                r3d.debug_unit_world_rows(M2APPROACH_TARGET),
                r3d.debug_camera_snapshot(),
            ),
            None => (None, None, None),
        };
        let snapshot = PreviewSnapshot {
            units: self.units.clone(),
            timer: self.timer,
            frame: self.frame,
            battle_elapsed: self.battle_elapsed,
            dt_ring: self.dt_ring,
            dt_ring_idx: self.dt_ring_idx,
            smooth_dt: self.smooth_dt,
            low_dt_flag: self.low_dt_flag,
            last_code: self.last_code,
            win: self.win,
            code_frame: self.code_frame,
            finish_elapsed: self.finish_elapsed,
            outcome: self.outcome,
            finished: self.finished,
            outcome_taken: self.outcome_taken,
            victory_write: self.victory_write.clone(),
            shots_fired_aw: self.shots_fired_aw,
            shots_fired_ef: self.shots_fired_ef,
            ef_destroyed_by_aw: self.ef_destroyed_by_aw,
            aw_lost: self.aw_lost,
            log: self.log.clone(),
            log_seq: self.log_seq,
            awaiting_order: self.awaiting_order,
            sfx_events: self.sfx_events.clone(),
            fx_draws_seen: self.fx_draws_seen,
            fx_we200_draws_seen: self.fx_we200_draws_seen,
            fx_we202_draws_seen: self.fx_we202_draws_seen,
            fx_we670_draws_seen: self.fx_we670_draws_seen,
            fx_we202_mesh_draws_seen: self.fx_we202_mesh_draws_seen,
            fx_kill_draws_seen: self.fx_kill_draws_seen,
            owner_world,
            target_world,
            camera,
        };
        // 只有玩家入口以 preview=true 调 setup；旧调试路线仍走 debug_m2heavy_setup()（preview=false）。
        self.debug_m2heavy_preview_setup();
        self.debug_m2approach_view();
        if self.debug_preview_active() {
            self.preview_snapshot = Some(snapshot);
            let line = "真实战斗预览已装载：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）；按 Enter/左键 开始 · Backspace 取消并返回 M1 等待 · 预览不结算原版胜负/不回写剧情".to_owned();
            println!("[SLG] {line}");
            self.push_log(line);
        }
    }

    /// docs/241（仅 debug-tools）：当前是否处于玩家真实战斗预览态（`preview=true`）。
    #[cfg(feature = "debug-tools")]
    fn debug_preview_active(&self) -> bool {
        self.debug_m2approach.as_ref().is_some_and(|d| d.preview)
    }

    /// docs/241（仅 debug-tools）：预览是否已自然结束（MU201 击毁 + 爆炸演出播完；不是 M1 outcome）。
    #[cfg(feature = "debug-tools")]
    fn debug_preview_is_finished(&self) -> bool {
        self.debug_m2approach
            .as_ref()
            .is_some_and(|d| d.preview && d.preview_finished)
    }

    /// docs/241（仅 debug-tools）：当前展示的路线是否为玩家真实战斗预览（HUD 皮肤/沙箱用）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_demo_enabled(&self) -> bool {
        self.debug_preview_active()
    }

    /// docs/241（仅 debug-tools）：预览是否已自然结束（standalone `--slg-preview` 结束判定用）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_finished(&self) -> bool {
        self.debug_preview_is_finished()
    }

    /// docs/245（仅 debug-tools）：预览 HUD 的 WE670 还击状态快照，`(MU101 hp, MU101 max_hp,
    /// WE670 发弹数, WE670 命中数, 最近一次命中伤害, 最近一次命中帧, MU101 是否已被 WE670 击毁)`。
    /// 与真实规则状态一一对应（不发弹时全 0、None）；无 debug-tools / 非预览路线 → `None`
    /// （render.rs 因此**不画** WE670 行，默认局/旧路线像素逐字节不变）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_we670_hud(&self) -> Option<(i64, i64, u64, u64, Option<i64>, Option<u64>, bool)> {
        let d = self.debug_m2approach.as_ref()?;
        if !d.preview {
            return None;
        }
        let mu101 = &self.units[d.owner_idx];
        let ef = d.ef_return_fire.as_ref()?;
        Some((
            mu101.hp,
            mu101.max_hp,
            ef.shots.spawned,
            ef.shots.hits,
            ef.last_hit_dmg,
            ef.last_hit_frame,
            ef.killed_at.is_some(),
        ))
    }

    /// 无 debug-tools 构建：不存在 WE670 还击 → 恒 None（render.rs 不画该行）。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_we670_hud(&self) -> Option<(i64, i64, u64, u64, Option<i64>, Option<u64>, bool)> {
        None
    }

    /// docs/245（仅 debug-tools）：预览结束时谁被击毁：`Some(true)` = MU101 被 MU201 的 WE670
    /// 击毁、`Some(false)` = MU201 被 MU101 的 WE200/WE202 击毁、`None` = 未结束/非预览。
    /// HUD 结束文案与 `--slg-preview`/`adv-slg` 的收尾判定都用它（不预设谁先死）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_mu101_destroyed(&self) -> Option<bool> {
        let d = self.debug_m2approach.as_ref()?;
        if !d.preview {
            return None;
        }
        let mu101_dead = d
            .ef_return_fire
            .as_ref()
            .is_some_and(|ef| ef.killed_at.is_some());
        Some(mu101_dead)
    }

    /// 无 debug-tools 构建：恒 None。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_mu101_destroyed(&self) -> Option<bool> {
        None
    }

    /// docs/245（仅 debug-tools）：MU201 槽0 WE670 的真实规格行（HUD 用；非预览路线 → None，
    /// 因此旧路线不画、像素不变）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_we670_spec_line(&self) -> Option<String> {
        let d = self.debug_m2approach.as_ref()?;
        if !d.preview {
            return None;
        }
        if d.ef_return_fire.is_none() {
            return Some(
                "MU201 槽0 WE670 未启用（骨架/类码不可用）· MU201 不还击".to_owned(),
            );
        }
        // docs/246：两行返回（`\n` 分隔）—— 单行 971px 会被 HUD 的 max_w 截断成半句，
        // 把「仅槽0/其余 5 槽未接/单舰子集」这类诚实边界切掉。
        // 第 1 行：武器真值（名称/管数/冷却/威力/目标）；第 2 行：射程/容差/散布 + 子集边界。
        Some(format!(
            "MU201 槽0 WE670「电磁轨道炮」×{}管 {:.1}s/齐射 → MU101 345/发\n射程[{:.0},{:.0}] 容差{:.0}° 散布{:.0}° · 子集仅槽0 其余5槽未接",
            super::weapon::WE670.barrel_count,
            super::weapon::WE670.cooldown,
            super::weapon::WE670.min_range,
            super::weapon::WE670.max_range,
            super::weapon::WE670.tolerance_rad.to_degrees(),
            super::weapon::WE670.spread_rad.to_degrees(),
        ))
    }

    /// 无 debug-tools 构建：恒 None。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_we670_spec_line(&self) -> Option<String> {
        None
    }

    /// docs/247（仅 debug-tools）：预览 HUD 的炮塔角度行（`479560` 累积角的**真实**数值，
    /// 不是编的常量）。`None` = 非预览路线/WE670 未启用 → render.rs 不画该行（旧路线像素不变）。
    ///
    /// 文案里明写「画面已转」：本行数值与 `draw` 里施加到 `ou36_Turret_01` 子树的旋转同源
    /// （`ProfileFireControl::turret_yaw_rad/turret_pitch_rad`），所以屏幕上炮管朝向确实跟着转。
    #[cfg(feature = "debug-tools")]
    pub fn preview_turret_pose_line(&self) -> Option<String> {
        let d = self.debug_m2approach.as_ref()?;
        if !d.preview {
            return None;
        }
        let ef = d.ef_return_fire.as_ref()?;
        let yaw = ef.fc.turret_yaw_rad().to_degrees();
        let pitch = ef.fc.turret_pitch_rad().to_degrees();
        Some(format!(
            "炮塔 yaw {yaw:.1}° / pitch {pitch:.1}°（479560 子集，画面已转）"
        ))
    }

    /// 无 debug-tools 构建：恒 None。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_turret_pose_line(&self) -> Option<String> {
        None
    }

    /// docs/248（仅 debug-tools）：预览 HUD 的**槽3 WE672 真实状态行**。
    ///
    /// 真表结论：`Wepon1.idx` WE672 `#100/#101/#102 = CL11/CL12/CL01` →
    /// `weapon+148 = 4|8|1 = 0x0D`（`sub_431CB0` 的 `sscanf("%x")` 解析 17/18/1）；
    /// MU101 = `CL02` → 选择表索引 2 → 位值 2 → `2 & 0x0D == 0` →
    /// `479090` 第 4 道门恒假 → **槽3 永远不出候选**。这条行不是「未完成」，是**真值结论**；
    /// 文案里**不许**出现「还击」「待接」「TODO」。
    ///
    /// 非预览路线 → `None`（旧路线/默认局一个像素都不画）。
    #[cfg(feature = "debug-tools")]
    pub fn preview_we672_slot_line(&self) -> Option<String> {
        let d = self.debug_m2approach.as_ref()?;
        if !d.preview {
            return None;
        }
        Some(format!(
            "槽3 WE672「{}」mask 0x{:02X} 不含 CL02 → 不参与（真表）",
            super::weapon::WE672_NAME,
            super::weapon::WE672_CLASS_MASK,
        ))
    }

    /// 无 debug-tools 构建：恒 None。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_we672_slot_line(&self) -> Option<String> {
        None
    }

    /// 无 debug-tools 构建：不存在真实战斗预览路线，恒 false（HUD render 调用同一 API）。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_demo_enabled(&self) -> bool {
        false
    }

    /// 无 debug-tools 构建：不存在真实战斗预览路线，恒 false。
    #[cfg(not(feature = "debug-tools"))]
    pub fn preview_finished(&self) -> bool {
        false
    }

    /// docs/241（仅 debug-tools）：退出真实战斗预览（Backspace 任意时刻 / 预览结束帧 Enter·左键）：
    /// 恢复进入预览前的全部 M1 状态 + 3D 世界矩阵/相机 rig → `awaiting_order=true` 的正常等待，
    /// 清 `debug_m2approach`/`preview_snapshot` 与相关 finisher 状态；之后 Enter/左键 仍走默认 M1
    /// 占位（all-attack → judge → finalize → Advance/Result → victory_write）。预览期间冻结 M1
    /// 计时/judge，所以不会产生 last_code/outcome/GameOver，也不会回写剧情。
    ///
    /// 只允许在 preview=true 时调用；旧调试路线（preview=false）的夹具/GameOver 语义不受影响。
    #[cfg(feature = "debug-tools")]
    fn debug_preview_return(&mut self, via: &str) {
        if !self.debug_preview_active() {
            return;
        }
        // docs/251：`m2realjudge` 路线**不**恢复快照（真结算）。这里再守一道：即使从别的入口
        // 调到本函数，也绝不把已经跑出来的真实战果/判定擦掉。
        if self.real_judge_demo_enabled() {
            let line = format!(
                "[SLG-REALJUDGE] 预览返回请求（{via}）被拒绝：m2realjudge 路线不恢复 PreviewSnapshot、不返回 M1 等待；\
                 last_code={:?} win={:?} outcome={:?}（保留真实结算结果）",
                self.last_code, self.win, self.outcome
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        let Some(snap) = self.preview_snapshot.take() else {
            // 理论上装载成功一定有快照；缺失时至少退出预览路线回等待，并如实记录（不伪造恢复）。
            self.debug_m2approach = None;
            self.awaiting_order = true;
            self.tex_sig.clear();
            let line = format!(
                "[SLG-PREVIEW] 预览返回（{via}）：缺少进入预览前的快照，仅退出预览路线并回到 awaiting_order=true（其余数值未恢复）"
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        };
        let preview_frames = self.debug_m2approach.as_ref().map_or(0, |d| d.frames);
        let was_finished = self
            .debug_m2approach
            .as_ref()
            .is_some_and(|d| d.preview_finished);
        // 恢复全部 M1 状态（逐字段与进入预览前一致）。
        self.units = snap.units;
        self.timer = snap.timer;
        self.frame = snap.frame;
        self.battle_elapsed = snap.battle_elapsed;
        self.dt_ring = snap.dt_ring;
        self.dt_ring_idx = snap.dt_ring_idx;
        self.smooth_dt = snap.smooth_dt;
        self.low_dt_flag = snap.low_dt_flag;
        self.last_code = snap.last_code;
        self.win = snap.win;
        self.code_frame = snap.code_frame;
        self.finish_elapsed = snap.finish_elapsed;
        self.outcome = snap.outcome;
        self.finished = snap.finished;
        self.outcome_taken = snap.outcome_taken;
        self.victory_write = snap.victory_write;
        self.shots_fired_aw = snap.shots_fired_aw;
        self.shots_fired_ef = snap.shots_fired_ef;
        self.ef_destroyed_by_aw = snap.ef_destroyed_by_aw;
        self.aw_lost = snap.aw_lost;
        self.log = snap.log;
        self.log_seq = snap.log_seq;
        self.awaiting_order = snap.awaiting_order;
        self.sfx_events = snap.sfx_events;
        self.fx_draws_seen = snap.fx_draws_seen;
        self.fx_we200_draws_seen = snap.fx_we200_draws_seen;
        self.fx_we202_draws_seen = snap.fx_we202_draws_seen;
        self.fx_we670_draws_seen = snap.fx_we670_draws_seen;
        self.fx_we202_mesh_draws_seen = snap.fx_we202_mesh_draws_seen;
        self.fx_kill_draws_seen = snap.fx_kill_draws_seen;
        // 3D：MU101/MU201 真实世界矩阵恢复；相机两套 rig + active 恢复后重建相机（eye/target/camera）。
        if let Some(r3d) = self.real3d.as_mut() {
            if let Some(w) = snap.owner_world {
                let _ = r3d.debug_restore_unit_world_rows(M2APPROACH_OWNER, &w);
            }
            if let Some(w) = snap.target_world {
                let _ = r3d.debug_restore_unit_world_rows(M2APPROACH_TARGET, &w);
            }
            if let Some(cam) = snap.camera {
                r3d.debug_restore_camera(cam);
            }
        }
        // 预览结束后离开：清空预览路线（含 finisher/weapon 状态）；相机拖动/按键抑制复位。
        self.debug_m2approach = None;
        self.cam_drag = None;
        self.cam_click_suppressed = false;
        // HUD：签名含 preview 状态；再显式清一次缓存签名，保证下一帧立刻重绘回 M1 等待皮肤。
        self.tex_sig.clear();
        let line = format!(
            "[SLG-PREVIEW] 预览返回（{via}）：已恢复进入预览前的 M1 状态 → awaiting_order={} frame={} timer={:.3}s battle_elapsed={:.3}s last_code={:?} outcome={:?}；debug_m2approach=None；预览帧数={preview_frames} preview_finished={was_finished}；MU103 hp={} alive={}；按 Enter/左键 仍走默认 M1 占位（不结算原版胜负）",
            self.awaiting_order,
            self.frame,
            self.timer,
            self.battle_elapsed,
            self.last_code,
            self.outcome,
            self.unit("MU103").map_or(-1, |u| u.hp),
            self.unit("MU103").is_some_and(|u| u.alive),
        );
        println!("[SLG] {line}");
        self.push_log(line);
    }

    /// docs/189/206：cam1↔cam2 切换（`sub_42DA20(ctx,0)`）。`C` 键（0x43）与控制台 `pgcbt02/02f`
    /// 点击共用同一路径：`SlgReal3d::toggle_camera`。无真实 3D 时只记日志不 panic。
    pub(super) fn toggle_camera(&mut self, via: &str) {
        // docs/217：sub_42DA20(ctx,0) 开头在 ctx+8852（结果/收尾锁，见 docs/174/185 §5.2）非 0 时直接返回；
        // C 键与 HUD pgcbt02 共用此路径 → 出结果后（last_code 已置或 finished）不得再切相机。
        if self.last_code.is_some() || self.finished {
            let line = format!("[SLG-CAM] {via} → 已出结果/收尾（ctx+8852 锁）忽略切换（sub_42DA20 提前返回）");
            self.push_log(line.clone());
            println!("[SLG] {line}");
            return;
        }
        if let Some(r3d) = self.real3d.as_mut() {
            let cam2 = r3d.toggle_camera();
            println!(
                "[SLG-CAM] {via} → 当前相机 {}",
                if cam2 { "cam2（全景机位；docs/182 初值+对焦目标，未平滑）" } else { "cam1" }
            );
        } else {
            println!("[SLG-CAM] {via} → 无真实 3D（toggle_camera no-op）");
        }
    }

    /// 是否还在等玩家第一条指令（**M1 占位**）：此时 `tick` 不推进、`busy()` 仍为 `true`。
    pub fn awaiting_order(&self) -> bool {
        self.awaiting_order
    }

    /// 战斗进行中 / 0.6s 收尾等待 → `true`；**形成 outcome 后即 `false`**（取走后仍 `false`）。
    pub fn busy(&self) -> bool {
        !self.finished
    }

    /// 收尾完成后一次性交出 outcome（`Advance` / `Result` / `GameOver`）；第二次调用 `None`。
    pub fn take_outcome(&mut self) -> Option<SlgOutcome> {
        if !self.finished {
            return None;
        }
        let out = self.outcome.take();
        if out.is_some() {
            self.outcome_taken = true;
        }
        out
    }

    /// 胜利时 `Some`（含结果 SoA + 累加包）；失败/未判定 `None`。
    /// 在判定后 0.6 s 收尾形成 outcome 的那一刻构造。
    pub fn victory_write(&self) -> Option<&SlgVictoryWrite> {
        self.victory_write.as_ref()
    }

    /// 真实 0x1002 路径入队一个音效事件（仅 `debug-tools` 构建有效；其它构建编译为空操作）。
    ///
    /// 队列由 [`Self::drain_sfx_events`] 取走；有两个消费者（docs/242 §5.1）：
    /// `--debug slg` 沙箱的 `Sandbox::drain_sfx_events` 与正常 `AdvScene` 的 SLG 分支泵
    /// （两者都走共享的 `audio::slg_sfx::play_sfx_tick`）。设 64 条上限（m2battle 一轮共 24 条），
    /// 防止未来忘记 drain 时无界增长。**默认 M1 占位路径永不调用本函数**。
    fn push_sfx_event(&mut self, event: SlgSfxEvent) {
        #[cfg(feature = "debug-tools")]
        {
            const SFX_EVENT_QUEUE_CAP: usize = 64;
            if self.sfx_events.len() >= SFX_EVENT_QUEUE_CAP {
                self.sfx_events.pop_front();
            }
            self.sfx_events.push_back(event);
        }
        #[cfg(not(feature = "debug-tools"))]
        {
            let _ = event;
        }
    }

    /// 取走自上次 drain 以来真实 0x1002 路径产生的音效事件（FIFO、一次取空）。
    ///
    /// 只有 `debug-tools` 构建的真实 0x1002 切片（[`Self::step_beam_unit`]，含 m2watch/m2battle
    /// 夹具）会入队；默认 M1 占位局 / 正式构建（`--no-default-features`）恒为空。
    /// 事件是纯数据，本方法不碰音频、不阻塞。
    pub fn drain_sfx_events(&mut self) -> Vec<SlgSfxEvent> {
        #[cfg(feature = "debug-tools")]
        {
            self.sfx_events.drain(..).collect()
        }
        #[cfg(not(feature = "debug-tools"))]
        {
            Vec::new()
        }
    }

    /// M2 0x1002 可视特效输入（纯数据；**仅真实规则层 `beam_shots > 0` 的单位**才产生条目）。
    ///
    /// * 飞行中：`slotN_progress = clamp(flight / (Q+760×0.001), 0, 1)`（真实规则计时器：
    ///   槽 0 `beam_flight`、槽 1 仅在 `beam_slot1_requested` 后 `beam_slot1_flight`）；
    /// * 命中后：`slotN_hit_age = battle_elapsed − hit_at`（`hit_at` 在命中分支记录；
    ///   超过 `FX_HIT_LIFETIME` 后 `SlgReal3d::hit_plan` 不再画）；
    /// * 起点 = 攻击方 3D 实例世界平移、终点/命中点 = 开火当帧记录的真实目标 3D 实例世界平移
    ///   （均由 `SlgReal3d` 查 3D 实例，不用规则层 `M1Unit.pos`）。
    ///
    /// 默认 M1 局（或任何 `beam_shots == 0` 的状态）返回空 Vec → `draw_effects` 不提交 draw。
    pub(super) fn beam_fx_states(&self) -> Vec<super::real3d::BeamFxState> {
        let Some(params) = self.spa_combat.as_ref() else {
            return Vec::new();
        };
        let flight_sec = (params.q760 * 0.001) as f32;
        let progress = |flight: f32| -> f32 {
            if flight_sec > 0.0 {
                (flight / flight_sec).clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let age = |at: Option<f32>| at.map(|t| (self.battle_elapsed - t).max(0.0));
        let mut out = Vec::new();
        for u in &self.units {
            let Some(c) = u.combat.as_ref() else {
                continue;
            };
            if c.beam_shots == 0 {
                continue;
            }
            let Some(target_id) = c.beam_target_mu.clone() else {
                continue;
            };
            let slot0_progress = if c.beam_hit_done {
                None
            } else {
                Some(progress(c.beam_flight))
            };
            let slot1_progress = if c.beam_slot1_requested && !c.beam_slot1_hit_done {
                Some(progress(c.beam_slot1_flight))
            } else {
                None
            };
            let slot0_hit_age = age(c.beam_hit_at);
            let slot1_hit_age = age(c.beam_slot1_hit_at);
            if slot0_progress.is_none()
                && slot1_progress.is_none()
                && slot0_hit_age.is_none()
                && slot1_hit_age.is_none()
            {
                continue;
            }
            out.push(super::real3d::BeamFxState {
                attacker_id: u.mu_id.clone(),
                target_id,
                slot0_progress,
                slot1_progress,
                slot0_hit_age,
                slot1_hit_age,
            });
        }
        out
    }

    /// docs/224/226：击毁二次爆炸（真实 `oe050A.tbl` → `oe050A01..03`）的纯可视输入。
    ///
    /// ① 既有 0x1002 路径：只认 [`CombatStats::kill_fx_at`]/[`CombatStats::kill_fx_target_mu`]：
    /// 二者只在 `step_beam_unit` 的真实 0x1002 槽 0/1 命中 `killed` 分支写入（`beam_shots > 0`）。
    /// 默认 M1 局（`beam_shots == 0`）、M1 占位击毁、m2battle 收尾夹具的 MU103 死亡都不会产生条目。
    /// ② docs/235 仅 m2gunfight：WE200 普通机关炮命中把 MU201 HP 从 >0 打到 0 的**那一 tick**
    /// 在 `M2ApproachDemo.we200_kill_fx` 写入一次（`Option` 一次性；与 `beam_shots` 无关，旧
    /// m2approach/默认局恒 None）。它复用**同一**真实 `oe050A` 段数据与 `KillFxState` 绘制，只把
    /// `anchor_world` 设为阵亡当 tick 的真实 MU201 世界矩阵（平移+朝向）；总寿命 2.41s 到点自然停止。
    /// 战斗已判定（`last_code.is_some()`）后不再提交（`battle_elapsed` 已冻结；避免击毁火球僵在
    /// 结算画面，也保持 beamtest 的 04_verdict/05_finished 既有基线）。不改任何规则/伤害/HP/计时。
    ///
    /// docs/226：`kill_seq` = 按 `self.units` 稳定顺序数到的第几个真实击毁（从 0 起；每帧一致，
    /// 因为 `kill_fx_at` 一次写入后不变）；`killed_at` = 真实 `kill_fx_at`（秒，恒定）。
    /// 二者只用于 `real3d` 给 A03 粒子随机偏移算**固定种子**（同一次击毁每帧/每次重跑一致），
    /// 不参与任何规则/伤害/计时。
    pub(super) fn kill_fx_states(&self) -> Vec<super::real3d::KillFxState> {
        if self.last_code.is_some() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut kill_seq = 0u32;
        for u in &self.units {
            let Some(c) = u.combat.as_ref() else {
                continue;
            };
            if c.beam_shots == 0 {
                continue;
            }
            let (Some(at), Some(target_id)) = (c.kill_fx_at, c.kill_fx_target_mu.as_ref()) else {
                continue;
            };
            let age = (self.battle_elapsed - at).max(0.0);
            out.push(super::real3d::KillFxState {
                target_id: target_id.clone(),
                age,
                kill_seq,
                killed_at: at,
                anchor_world: None,
            });
            kill_seq += 1;
        }
        #[cfg(feature = "debug-tools")]
        if let Some(k) = self
            .debug_m2approach
            .as_ref()
            .and_then(|d| d.we200_kill_fx.as_ref())
        {
            let age = (self.battle_elapsed - k.killed_at).max(0.0);
            if age < super::real3d::FX_KILL_LIFETIME {
                out.push(super::real3d::KillFxState {
                    target_id: k.target_id.to_owned(),
                    age,
                    kill_seq,
                    killed_at: k.killed_at,
                    anchor_world: Some(k.world),
                });
            }
        }
        out
    }

    /// docs/233：WE200 真实枪口/命中 CEffect 可视输入（纯数据；**仅 debug m2approach 的 WE200 链**）。
    ///
    /// 只从 `M2ApproachWeapon.fx`（WE200 FIRE 发弹成功 / WE200 HIT 命中时写入）取；0x1002 bridge 的
    /// 光束/命中/击毁永不产生这些条目；默认 M1 局（`debug_m2approach=None`）恒为空。
    /// age = `battle_elapsed − born_at`（秒）；按真实表寿命过滤（枪口 `oe150A.tbl` 0.100s、命中
    /// `oe080A.tbl` 1.110s，含粒子段寿命）。已判定（`last_code.is_some()`）后不画（同 kill 层）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn we200_fx_states(&self) -> Vec<super::real3d::We200FxState> {
        use super::real3d::{We200FxKind, We200FxState};
        if self.last_code.is_some() {
            return Vec::new();
        }
        let Some(w) = self.debug_m2approach.as_ref().and_then(|d| d.weapon.as_ref()) else {
            return Vec::new();
        };
        let now = self.battle_elapsed;
        let mut out = Vec::with_capacity(w.fx.muzzles.len() + w.fx.hits.len());
        for e in &w.fx.muzzles {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE200_MUZZLE_LIFETIME {
                continue;
            }
            out.push(We200FxState {
                kind: We200FxKind::Muzzle,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
            });
        }
        for e in &w.fx.hits {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE200_HIT_LIFETIME {
                continue;
            }
            out.push(We200FxState {
                kind: We200FxKind::Hit,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
            });
        }
        out
    }

    /// 非 debug-tools 构建：WE200 CEffect 运行态不存在 → 恒空（正式构建零额外绘制）。
    #[cfg(not(feature = "debug-tools"))]
    pub(super) fn we200_fx_states(&self) -> Vec<super::real3d::We200FxState> {
        Vec::new()
    }

    /// docs/245：WE670（MU201 槽0）真实枪口/命中/MU101 击毁 CEffect 可视输入。
    ///
    /// 只从 `EfReturnFire.fx`（WE670 FIRE 发弹成功 / HIT 命中 / MU101 阵亡时写入）取；
    /// **仅 preview=true 时**该运行态存在，默认局/旧 m2approach/m2gunfight/m2heavy 恒空
    /// → 不产生任何 draw、像素不变。age 按真实表寿命过滤（枪口 `oe101A.tbl` 0.466s、
    /// 命中 `oe070A.tbl` 1.31s、MU101 击毁 `oe338A.tbl` 1.0s）。
    ///
    /// 注意：与其它层不同，**MU101 被击毁后预览才刚进入结束演出**（`preview_finished` 在
    /// 爆炸播完后才置位），所以这里不因 `last_code.is_some()` 提前清空；仍以真实寿命为准。
    #[cfg(feature = "debug-tools")]
    pub(super) fn we670_fx_states(&self) -> Vec<super::real3d::We670FxState> {
        use super::real3d::{We670FxKind, We670FxState};
        if self.last_code.is_some() {
            return Vec::new();
        }
        let Some(ef) = self
            .debug_m2approach
            .as_ref()
            .and_then(|d| d.ef_return_fire.as_ref())
        else {
            return Vec::new();
        };
        let now = self.battle_elapsed;
        let mut out = Vec::with_capacity(ef.fx.muzzles.len() + ef.fx.hits.len() + 1);
        for e in &ef.fx.muzzles {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE670_MUZZLE_LIFETIME {
                continue;
            }
            out.push(We670FxState {
                kind: We670FxKind::Muzzle,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
                born_at: e.born_at,
            });
        }
        for e in &ef.fx.hits {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE670_HIT_LIFETIME {
                continue;
            }
            out.push(We670FxState {
                kind: We670FxKind::Hit,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
                born_at: e.born_at,
            });
        }
        // MU101 击毁 oe338A（1.0s）：锚点/朝向 = 阵亡当 tick 的真实世界矩阵（固定，不随帧变）。
        if let (Some(t0), Some(w)) = (ef.killed_at, ef.killed_world) {
            let age = (now - t0).max(0.0);
            if age < super::real3d::FX_MU101_DESTROY_LIFETIME {
                out.push(We670FxState {
                    kind: We670FxKind::Destroy,
                    at: [w[12], w[13], w[14]],
                    dir: [w[8], w[9], w[10]],
                    up: [w[4], w[5], w[6]],
                    age,
                    seq: 0,
                    barrel: 0,
                    shot_id: 0,
                    born_frame: ef.killed_frame.unwrap_or(0),
                    born_at: t0,
                });
            }
        }
        out
    }

    /// 非 debug-tools 构建：WE670 CEffect 运行态不存在 → 恒空（正式构建零额外绘制）。
    #[cfg(not(feature = "debug-tools"))]
    pub(super) fn we670_fx_states(&self) -> Vec<super::real3d::We670FxState> {
        Vec::new()
    }

    /// docs/237：WE202 槽3 枪口/命中 CEffect 可视输入（仅 debug m2heavy 的 WE202 LAUNCH/HIT 链）。
    /// 枪口寿命 0.133s（oe103A.tbl）；命中寿命 2.410s（oe050A.tbl）。已判定后不画（同其它层）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn we202_fx_states(&self) -> Vec<super::real3d::We202FxState> {
        use super::real3d::{We202FxKind, We202FxState};
        if self.last_code.is_some() {
            return Vec::new();
        }
        let Some(h) = self
            .debug_m2approach
            .as_ref()
            .and_then(|d| d.weapon.as_ref())
            .and_then(|w| w.we202.as_ref())
        else {
            return Vec::new();
        };
        let now = self.battle_elapsed;
        let mut out = Vec::with_capacity(h.fx.muzzles.len() + h.fx.hits.len());
        for e in &h.fx.muzzles {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE202_MUZZLE_LIFETIME {
                continue;
            }
            out.push(We202FxState {
                kind: We202FxKind::Muzzle,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
                born_at: e.born_at,
            });
        }
        for e in &h.fx.hits {
            let age = (now - e.born_at).max(0.0);
            if age >= super::real3d::FX_WE202_HIT_LIFETIME {
                continue;
            }
            out.push(We202FxState {
                kind: We202FxKind::Hit,
                at: e.at,
                dir: e.dir,
                up: e.up,
                age,
                seq: e.seq,
                barrel: e.barrel,
                shot_id: e.shot_id,
                born_frame: e.born_frame,
                born_at: e.born_at,
            });
        }
        out
    }

    /// 非 debug-tools 构建：WE202 CEffect 运行态不存在 → 恒空。
    #[cfg(not(feature = "debug-tools"))]
    pub(super) fn we202_fx_states(&self) -> Vec<super::real3d::We202FxState> {
        Vec::new()
    }

    /// docs/238：WE202 槽3 **真实弹体**每帧可视输入（纯只读：直接读活动 `We202Missile` 的
    /// 真实 `pos/dir/speed/age/born_frame`，不改任何字段、不推进积分、不影响火控/伤害/冷却）。
    ///
    /// 只返回 `active == true` 的导弹（生成当 tick age=0 已 active → 可见；命中/到期/目标死亡后
    /// `active=false` → 立即不再返回 → 停止绘制）。多枚通用（按生成顺序）。仅 debug m2heavy 的
    /// WE202 运行态存在条目；默认局、旧 m2approach/m2gunfight 的 `we202=None` → 恒空。
    /// 已判定（`last_code.is_some()`）后返回空（同其它 FX 层；收尾后不再画）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn we202_missile_states(&self) -> Vec<super::real3d::We202MissileState> {
        use super::real3d::We202MissileState;
        if self.last_code.is_some() {
            return Vec::new();
        }
        let Some(h) = self
            .debug_m2approach
            .as_ref()
            .and_then(|d| d.weapon.as_ref())
            .and_then(|w| w.we202.as_ref())
        else {
            return Vec::new();
        };
        h.shots
            .missiles
            .iter()
            .filter(|m| m.active)
            .map(|m| We202MissileState {
                shot_id: m.id,
                pos: m.pos,
                dir: m.dir,
                speed: m.speed,
                age: m.age,
                born_frame: m.born_frame,
            })
            .collect()
    }

    /// 非 debug-tools 构建：WE202 运行态/真实弹体不存在 → 恒空（正式构建零额外绘制）。
    #[cfg(not(feature = "debug-tools"))]
    pub(super) fn we202_missile_states(&self) -> Vec<super::real3d::We202MissileState> {
        Vec::new()
    }

    /// 640×480 画面（2026-12-20：真实 3D 背景 + 太空元素近似 + M1 占位 HUD 叠层）：
    /// * 真实 3D 可用时：先向 `Renderer` 提交真实 3D（au 帧单位 + cam1 首帧 + 真灯光），
    ///   再返回 2D 列表：**太空元素**（仅 0x0111：`planet_01` 行星公告板 `ob20A_0.dds` 普通 alpha +
    ///   `frea_01` CFlare 光斑 `ob60A.bmp` 加法；按当前相机把真实世界点投影为逻辑坐标，2D 近似）
    ///   在前、**半透明 M1 占位 HUD 叠层**在后（背景 alpha=0，文字/面板仍明确标 M1 占位，不是原版 HUD）；
    ///   3D pass 由 `Renderer::end_frame` 先录制，2D 列表按本 Vec 顺序叠在其上（太空元素→HUD）。
    /// * 真实 3D 不可用/失败时：保持旧 M1 占位画面（实色底 + 占位画布）——
    ///   行为与 [`Self::sprites_with_sink`] 完全一致。
    pub fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.ensure_real3d();
        // docs/238：仅 debug m2heavy——沙箱里真实 3D 可能已在 cam-script（m2heavy setup）生效之前的
        // 第 1 帧用默认 loader 加载；此时在 setup 后的第一帧惰性追加真实弹体模型（一次性；旧 31 个
        // fx_models 下标/旧绘制不变；默认/旧路线永不进入此分支 → 不加载、不重上传、像素不变）。
        #[cfg(feature = "debug-tools")]
        {
            let mut mesh_enable_log: Option<(String, bool)> = None;
            if self.m2heavy_demo_enabled() {
                if let Some(r3d) = self.real3d.as_mut() {
                    if r3d.we202_missile_model_index().is_none() {
                        match r3d.enable_we202_missile(renderer) {
                            Ok(note) => mesh_enable_log = Some((note, true)),
                            Err(note) => mesh_enable_log = Some((note, false)),
                        }
                    }
                }
            }
            if let Some((note, ok)) = mesh_enable_log {
                let msg = if ok {
                    format!("[SLG-WE202-MESH] debug m2heavy 启用真实弹体（仅本路线；默认/旧路线不加载、不绘制）：{note}")
                } else {
                    format!("[SLG-WE202-MESH] 真实弹体未启用（不绘制弹体、不伪造）：{note}")
                };
                println!("{msg}");
                self.push_log(msg);
            }
        }
        if self.real3d.is_some() && !self.real3d_failed {
            // M2 0x1002 可视特效输入：默认 M1 局为空（`beam_shots==0`）→ 不提交 effect draw。
            let fx_inputs = self.beam_fx_states();
            // docs/224：真实 0x1002 命中击毁时的额外 oe050A 二次爆炸层（默认局/收尾后为空）。
            let kill_inputs = self.kill_fx_states();
            // docs/233：WE200 普通机关炮真实枪口/命中 CEffect 层（仅 debug m2approach 的 WE200 FIRE/HIT；
            // 默认局/0x1002 旧路线恒空）。
            let we200_inputs = self.we200_fx_states();
            // docs/237：WE202 槽3 枪口 oe103A01 / 命中 oe050A CEffect 层（仅 debug m2heavy；其余恒空）。
            let we202_inputs = self.we202_fx_states();
            // docs/238：WE202 槽3 真实弹体（活动 We202Missile 的真实 pos/dir；仅 debug m2heavy；
            // 默认/旧路线/命中或到期后恒空）。
            let we202_missile_inputs = self.we202_missile_states();
            // docs/245：WE670（MU201 槽0）枪口 oe101A / 命中 oe070A / MU101 击毁 oe338A 层
            // （仅 preview 的 EF 还击；默认局/旧路线恒空）。
            let we670_inputs = self.we670_fx_states();
            let mut r3d = self.real3d.take().expect("checked is_some");
            // docs/247（仅 preview）：把 479560 累积角交给渲染层，让真实炮塔子网格
            // （`ou36_Turret_01` → `ou36_cannon_1`）跟着转。非预览路线/WE670 未启用/两轴为 0 →
            // 清空覆盖 → `draw` 逐字节走旧路径（默认 0111 与旧 m2heavy/m2gunfight/m2approach 不变）。
            #[cfg(feature = "debug-tools")]
            {
                let pose = self
                    .debug_m2approach
                    .as_ref()
                    .filter(|d| d.preview)
                    .and_then(|d| d.ef_return_fire.as_ref())
                    .map(|ef| (ef.fc.turret_yaw_rad(), ef.fc.turret_pitch_rad()));
                match pose {
                    Some((yaw, pitch)) => {
                        let applied = r3d.set_preview_turret_pose(M2APPROACH_TARGET, yaw, pitch);
                        // docs/247：首次真正把旋转施加到炮塔子树时打一行（**不是**每帧刷屏），
                        // 让真机日志能自证「画面炮塔确实在转」而不是只在 HUD 里报数。
                        // 只在**真的转起来**（>3°）时打这一行：装载首帧的累积角是 1e-5 量级，
                        // 那时打日志会写成「yaw=-0.0°」，看起来像没转 —— 不如等它转出可见角度。
                        let first_overlay = match self.debug_m2approach.as_mut() {
                            Some(d)
                                if applied
                                    && !d.logged_preview_turret_overlay
                                    && yaw.abs().max(pitch.abs()) > 3f32.to_radians() =>
                            {
                                d.logged_preview_turret_overlay = true;
                                true
                            }
                            _ => false,
                        };
                        if first_overlay {
                            let pivot = r3d.turret_pivot(M2APPROACH_TARGET);
                            let part_count = r3d.turret_part_count(M2APPROACH_TARGET);
                            let line = format!(
                                "[SLG-WE670-TURRET] 炮塔子网格覆盖已生效：ou36_Turret_01 子树 part={part_count} | pivot={pivot:?} | yaw={:.1}° pitch={:.1}°（与火控同一份累积角；旧路线不建此覆盖）",
                                yaw.to_degrees(),
                                pitch.to_degrees(),
                            );
                            // 与 `[SLG-WE670]`/`[SLG-WE670-FX]` 一致：既进日志环也打到 stdout，
                            // 这样真机日志能直接自证「炮塔覆盖确实生效」，不用只信截图。
                            println!("{line}");
                            self.push_log(line);
                        }
                    }
                    None => r3d.clear_preview_turret_pose(),
                }
            }
            // 存活集合来自 M1 占位规则（不是原版规则）：阵亡单位不再出现在 3D 背景里。
            let alive: HashSet<String> = self
                .units
                .iter()
                .filter(|u| u.alive)
                .map(|u| u.mu_id.clone())
                .collect();
            let res = r3d.draw(renderer, &alive);
            // 真实 CEffect 静态网格（3D 加法混合）：仅规则层 `beam_shots>0` 且飞行中/命中后 0.6s 内。
            let fx_total_drawn = if res.is_ok() {
                r3d.draw_effects_with_weapons_missiles_and_we670(
                    renderer,
                    &fx_inputs,
                    &kill_inputs,
                    &we200_inputs,
                    &we202_inputs,
                    &we202_missile_inputs,
                    &we670_inputs,
                )
            } else {
                0
            };
            let we200_drawn = if res.is_ok() { r3d.fx_we200_draws_last } else { 0 };
            let we202_drawn = if res.is_ok() { r3d.fx_we202_draws_last } else { 0 };
            let we202_mesh_drawn = if res.is_ok() { r3d.fx_we202_missile_draws_last } else { 0 };
            let we202_mesh_model = if res.is_ok() { r3d.we202_missile_model_index() } else { None };
            // docs/235：m2gunfight WE200 击毁的真实 oe050A 层单独计数（旧 0x1002 击毁层不受影响）。
            let gunfight_kill_drawn = if res.is_ok() { r3d.fx_gunfight_kill_draws_last } else { 0 };
            // docs/245：WE670 层实际提交数（枪口/命中/MU101 击毁；仅 preview 非 0）。
            let we670_drawn = if res.is_ok() { r3d.fx_we670_draws_last } else { 0 };
            // `[SLG-FX]` 日志只统计 0x1002 层（oe130/oe521/oe050），WE200 层单独记 `[SLG-WE200-FX]`。
            let fx_drawn = fx_total_drawn
                .saturating_sub(we200_drawn)
                .saturating_sub(we202_drawn)
                .saturating_sub(we202_mesh_drawn)
                .saturating_sub(gunfight_kill_drawn)
                .saturating_sub(we670_drawn);
            self.real3d = Some(r3d);
            if fx_drawn != self.fx_draws_seen {
                println!(
                    "[SLG-FX] M2 0x1002 真实 CEffect motion 关键帧 draw 数 {} → {}（battle_elapsed={:.3}s；oe130A01/oe130A02 光束 + oe521A.tbl 命中连播 + oe050A.tbl 击毁二次爆炸（oe050A01/02 网格+motion；oe050A03 真实粒子发射器近似：0.125s/个、半径≤75、每粒子1.0s内层alpha、0.064s/帧、帧15纯黑跳过、固定种子静止多粒子、quad:半径=2:1），真实 3D 加法混合，展示近似非原版 1:1）",
                    self.fx_draws_seen, fx_drawn, self.battle_elapsed
                );
                self.fx_draws_seen = fx_drawn;
            }
            if we200_drawn != self.fx_we200_draws_seen {
                println!(
                    "[SLG-WE200-FX] draw {} → {}（battle_elapsed={:.3}s；WE200 真实枪口 oe150A01 / 命中 oe080A01..03 层；与 0x1002 FX 独立；真实资产尺度+motion，A03 粒子段为真实图集单 billboard 展示近似，非原版发射器；各部分计 1 draw）",
                    self.fx_we200_draws_seen, we200_drawn, self.battle_elapsed
                );
                self.fx_we200_draws_seen = we200_drawn;
            }
            if we670_drawn != self.fx_we670_draws_seen {
                println!(
                    "[SLG-WE670-FX] draw {} → {}（battle_elapsed={:.3}s；WE670 真实枪口 oe101A01..06 0.466s / 命中 oe070A01..03 1.31s / MU101 击毁 oe338A01 1.0s 层；与 0x1002 FX / WE200 FX / WE202 FX 独立计数；真实资产尺度+motion，命中 A03 为真实图集单 billboard 展示近似，非原版发射器；各部分计 1 draw）",
                    self.fx_we670_draws_seen, we670_drawn, self.battle_elapsed
                );
                self.fx_we670_draws_seen = we670_drawn;
            }
            if we202_drawn != self.fx_we202_draws_seen {
                println!(
                    "[SLG-WE202-FX] draw {} → {}（battle_elapsed={:.3}s；WE202 真实枪口 oe103A01 0.133s / 命中 oe050A A01+A02+A03 2.410s 层；与 0x1002 FX / WE200 FX 独立计数；真实资产尺度+motion，A03 为固定种子静止粒子近似，非原版发射器；各部分计 1 draw）",
                    self.fx_we202_draws_seen, we202_drawn, self.battle_elapsed
                );
                self.fx_we202_draws_seen = we202_drawn;
            }
            // docs/238：WE202 真实弹体逐帧日志（有弹体时每帧一行；draw 归零时补一行收尾）。
            // 内容：模型下标/真实资产、本帧实际提交 draw 数（每枚 LOD0 2 part）、真实弹体世界位置/
            // 速度方向/速度/年龄/活跃数，与活动 We202Missile 逐字段一致（纯只读日志）。
            if we202_mesh_drawn != self.fx_we202_mesh_draws_seen || we202_mesh_drawn > 0 {
                let (frame, active, first) = {
                    #[cfg(feature = "debug-tools")]
                    {
                        (
                            self.debug_m2approach.as_ref().map_or(0, |d| d.frames),
                            self.we202_missile_states().len(),
                            we202_missile_inputs.first().cloned(),
                        )
                    }
                    #[cfg(not(feature = "debug-tools"))]
                    {
                        (0u64, 0usize, None::<super::real3d::We202MissileState>)
                    }
                };
                match first {
                    Some(m) => {
                        let dl = (m.dir[0] * m.dir[0] + m.dir[1] * m.dir[1] + m.dir[2] * m.dir[2]).sqrt();
                        println!(
                            "[SLG-WE202-MESH] f={frame} t={:.3}s draw {} → {}（真实弹体 fx_models[{:?}] oe403A.mox：LOD0=oe403A_0.x（LOD1/2 不叠加）+oe403A_frame.x 真 3D 网格 2 part、普通不透明受光、真实尺度 1.0；active={active} 枚；shot#{} pos=({:.3},{:.3},{:.3}) dir=({:.5},{:.5},{:.5}) |dir|={:.4} speed={:.2} age={:.4}s；位置/朝向 = 本 tick 真实 We202Missile.pos/dir，未改弹道/规则）",
                            self.battle_elapsed,
                            self.fx_we202_mesh_draws_seen,
                            we202_mesh_drawn,
                            we202_mesh_model,
                            m.shot_id,
                            m.pos[0], m.pos[1], m.pos[2],
                            m.dir[0], m.dir[1], m.dir[2],
                            dl, m.speed, m.age,
                        );
                    }
                    None => {
                        println!(
                            "[SLG-WE202-MESH] f={frame} t={:.3}s draw {} → {}（活动 We202Missile=0：命中/到期/目标死亡/判定后不再绘制；真实弹体 fx_models[{:?}] 模型仍加载但不提交 draw）",
                            self.battle_elapsed,
                            self.fx_we202_mesh_draws_seen,
                            we202_mesh_drawn,
                            we202_mesh_model,
                        );
                    }
                }
                self.fx_we202_mesh_draws_seen = we202_mesh_drawn;
            }
            if gunfight_kill_drawn != self.fx_kill_draws_seen {
                let k_age = kill_inputs
                    .iter()
                    .find(|k| k.anchor_world.is_some())
                    .map(|k| k.age);
                println!(
                    "[SLG-WE200-KILLFX] draw {} → {}（battle_elapsed={:.3}s；kill_age={:?}s；真实 oe050A.tbl 击毁爆炸：A01 oe050A01 真实网格+motion 0.133s / A02 oe050A02 真实网格+motion 0.400s / A03 oe050A03 真实粒子发射器近似 2.410s（0.125s/个、稳态最多8并发、每粒1.0s内层alpha、0.064s/帧、帧15纯黑跳过、固定种子）；锚点=MU201 阵亡时真实世界矩阵平移、A01/A02 网格继承其朝向；仅 m2gunfight WE200 击毁；与 0x1002 FX / WE200 muzzle-hit FX 独立计数；按 2.410s 表寿命自然结束）",
                    self.fx_kill_draws_seen, gunfight_kill_drawn, self.battle_elapsed, k_age
                );
                self.fx_kill_draws_seen = gunfight_kill_drawn;
            }
            match res {
                Ok(()) => {
                    // 2D 列表顺序 = 绘制顺序：先太空元素（3D 之后），再 HUD（盖在最上层）。
                    // HUD 仍是一张整幅透明画布贴图，命中/悬停/rat 等逻辑与列表内容无关。
                    let hud = self.sprites_with_sink_mode(renderer, true);
                    let space = self
                        .real3d
                        .as_ref()
                        .map(|r| r.space_sprites(renderer))
                        .unwrap_or_default();
                    if space.is_empty() {
                        return hud;
                    }
                    let mut out = Vec::with_capacity(space.len() + hud.len());
                    out.extend(space);
                    out.extend(hud);
                    return out;
                }
                Err(e) => {
                    self.real3d_failed = true;
                    let msg = format!("[SLG-3D] 真实 3D 绘制失败，回退 M1 占位画面：{e}");
                    println!("{msg}");
                    self.push_log(msg);
                }
            }
        }
        self.sprites_with_sink(renderer)
    }

    /// 仅 `--cam-script beamtest`：调试 M2 0x1002 真实切片（docs/191）。
    /// 用当前存档的 6×48B trailer 记录重算所有已装载单位的机师成长系数（docs/192）。
    ///
    /// `SlgScene::start` 只拿到资产：默认按新档零记录（a5=0,a6=0）合并；真实 ADV 对局在
    /// `adv/mod.rs::start_slg` 中用 `AdvDriver::save_mirror().trailer_records` 覆盖为存档真值。
    /// `#14=0` 的单位不合并；`g = #14-1` 取 records[g].dword7/dword1（夹 [-2,2]/[0,20]）。
    pub(crate) fn apply_save_pilot_growth(&mut self, records: &[[u8; 48]; 6]) {
        for unit in &mut self.units {
            if let Some(c) = unit.combat.as_mut() {
                c.apply_save_growth(records);
            }
        }
    }

    /// debug 专用收尾（docs/200/226）：槽 1 命中已取证后，把 MU101（占位坦克）与受保护 MU103 压到 1 HP，
    /// 让 M1 占位战局同一 tick 自然判负 code=7 收尾；不改光束伤害/MU201 HP/SP。槽 0 命中时不再提前触发。
    ///
    /// docs/226：`--cam-script m2watch`（`debug_m2watch_view` 设 `debug_hold_kill_finish`）把压 HP 的
    /// **debug 时点**延后到 `battle_elapsed ≥ 5.10s`：等 04_slot1_kill 在 5.03s（kill age≈1.0s、A03
    /// 多粒子 8 并发）截到后再让 M1 占位判负停发，避免 5.03s 前提前 code=7。beamtest 等其它 debug
    /// 路线不设该开关 → 仍立即压 HP（原行为/原哈希不变）。只动 debug 时点，不改规则/伤害/真实时序。
    #[cfg(feature = "debug-tools")]
    fn debug_beam_after_slot_hit(&mut self, slot: usize) {
        if slot != 1 || !self.debug_beam_only {
            return;
        }
        if self.debug_hold_kill_finish {
            if self.debug_kill_finish_at.is_none() {
                let at = 5.10f32;
                self.debug_kill_finish_at = Some(at);
                let line = format!(
                    "[M2-0x1002 调试] 槽1命中已取证；m2watch 收尾夹具（MU101/MU103 HP→1）延后到 battle_elapsed≥{at:.2}s（等 04_slot1_kill 截 A03 多粒子 8 并发；仅 debug 时点，不改命中/伤害/规则）"
                );
                self.push_log(line.clone());
                println!("[SLG] {line}");
            }
            return;
        }
        self.debug_apply_beam_finish_hp();
    }

    /// docs/226（仅 debug-tools）：m2watch 延后收尾夹具到点（`battle_elapsed ≥ debug_kill_finish_at`）
    /// 执行一次：压 MU101/MU103 HP→1（与旧 `debug_beam_after_slot_hit` 同一逻辑/同一日志），随后
    /// 由 `tick` 的 judge 走既有 M1 占位规则自然 code=7。只改 debug 时点。
    #[cfg(feature = "debug-tools")]
    fn debug_m2watch_step_finish(&mut self) {
        if let Some(at) = self.debug_kill_finish_at {
            if self.battle_elapsed >= at {
                self.debug_kill_finish_at = None;
                self.debug_apply_beam_finish_hp();
            }
        }
    }

    /// docs/200/226：把 MU101 与受保护 MU103 压到 1 HP（仅 debug 收尾夹具；不改光束伤害/MU201）。
    #[cfg(feature = "debug-tools")]
    fn debug_apply_beam_finish_hp(&mut self) {
        let mut before_101 = None;
        if let Some(m) = self.units.iter_mut().find(|u| u.mu_id == "MU101" && u.alive) {
            before_101 = Some(m.hp);
            m.hp = 1;
        }
        let mut before_103 = None;
        if let Some(m) = self.units.iter_mut().find(|u| u.mu_id == "MU103" && u.alive) {
            before_103 = Some(m.hp);
            m.hp = 1;
        }
        if before_101.is_some() && before_103.is_some() {
            let line = format!(
                "[M2-0x1002 调试] 槽1命中已取证；MU101 HP {}→1、受保护 MU103 HP {}→1（仅促使 M1 占位战局自然收尾进入 code=7；不改命中伤害/MU201）",
                before_101.unwrap_or_default(),
                before_103.unwrap_or_default()
            );
            self.push_log(line.clone());
            println!("[SLG] {line}");
        }
    }

    /// docs/197：`--cam-script lowfuel` 真机验证 HUD pguem 警告（仅 debug 改 MU102/MU103 燃料，不改任何战斗/规则）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_low_fuel(&mut self) {
        let mut changes: Vec<(String, i64, i64, &'static str)> = Vec::new();
        for u in self.units.iter_mut() {
            if u.mu_id == "MU102" && u.max_fuel > 0 {
                let old = u.fuel;
                u.fuel = (u.max_fuel * 20 / 100).max(1);
                changes.push((u.mu_id.clone(), old, u.fuel, "20% → pguem1"));
            } else if u.mu_id == "MU103" && u.max_fuel > 0 {
                let old = u.fuel;
                u.fuel = 0;
                changes.push((u.mu_id.clone(), old, u.fuel, "0% → pguem2"));
            }
        }
        for (mu, old, new, why) in changes {
            let line = format!(
                "[HUD-调试] {mu} 燃料 {old}→{new}（{why}；仅 --cam-script lowfuel，用于真机验证 pguem1/2 警告图标，不改战斗规则）"
            );
            self.push_log(line.clone());
            println!("[SLG] {line}");
        }
    }

/// docs/208：`--cam-script ratgreen` 真机验证满 SP 绿闪 `pgumax1..5.rat`（`sub_46E940` L76317-29：
/// 槽>0 且 `unit+556`(SP) ≥ 100 才 Show）。mp01_1_1 的 AW 解析 SP 全为 0，故只在本 debug 探针里把
/// 6 个 AW 的 SP（与光环 SP）置 100（不改 HP/燃料/规则；仅 debug-tools 构建）。
#[cfg(feature = "debug-tools")]
pub fn debug_rat_sp_full(&mut self) {
    let mut n = 0;
    for u in self.units.iter_mut().filter(|u| u.is_aw()) {
        u.sp = 100;
        u.halo_sp = 100;
        n += 1;
    }
    let line = format!("[HUD-调试] AW {n} 槽 SP（+556）与光环SP（+852）置 100 → 槽1..5 应显示 pgumax1..5 真 .rat 绿闪（仅 --cam-script ratgreen）");
    self.push_log(line.clone());
    println!("[SLG] {line}");
}

/// docs/203：`--cam-script hpstates` / `hpstateshover` 真机验证 ShortCut 图标 HP 三态
    /// `_1`（中血）/`_2`（低血）/`_2B`（失效）与悬停 `_1f`（仅 debug 改 MU100..MU102 的 HP 字段，
    /// 不改 SP/燃料/AI/规则；MU102 仅把 max_hp 置 0 触发 _2B，当前 HP 仍 30000、alive 不变）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_hp_states(&mut self) {
        // docs/258：人工 HP 注入探针 → 豁免默认局 WE670 还击（否则 500 HP 的 MU101 会被真打死）。
        self.hud_hp_probe = true;
        let mut changes: Vec<(String, i64, i64, &'static str)> = Vec::new();
        for u in self.units.iter_mut() {
            if u.mu_id == "MU100" && u.max_hp > 0 {
                let old = (u.hp, u.max_hp);
                // 80%：等待态还是 _0；真机开打后 EF 占位首击（约 -1/3 最大HP）把它打进
                // 0.25<r≤0.5 的 _1 中血区间（帧10 after_command 实测色为黄/金框）。
                u.hp = (u.max_hp * 80) / 100;
                changes.push((u.mu_id.clone(), old.0, u.max_hp, "80% → 受击后落入 _1 中血区间（悬停 _1f）"));
            } else if u.mu_id == "MU101" && u.max_hp > 0 {
                let old = (u.hp, u.max_hp);
                u.hp = (u.max_hp * 10) / 100; // 0.10 → r≤0.25 → _2 低血（红）
                changes.push((u.mu_id.clone(), old.0, u.max_hp, "10% → _2 低血"));
            } else if u.mu_id == "MU102" {
                let old = (u.hp, u.max_hp);
                u.max_hp = 0; // 最大 HP=0 → hp_icon_state=3 → _2B 失效（不改当前 HP/alive）
                changes.push((u.mu_id.clone(), old.0, old.1, "最大HP=0 → _2B 失效（当前HP保留、不改alive）"));
            }
        }
        for (mu, old_hp, max_or_old_max, why) in changes {
            let line = if mu == "MU102" {
                format!("[HUD-调试] {mu} 当前HP {old_hp}、最大HP {max_or_old_max}→0（{why}；仅 --cam-script hpstates/hpstateshover，用于真机验证 ShortCut 图标 HP 三态 _1/_2/_2B，不改战斗规则）")
            } else {
                let hp_now = self.units.iter().find(|u| u.mu_id == mu).map(|u| u.hp).unwrap_or(0);
                format!("[HUD-调试] {mu} HP {old_hp}→{hp_now}/{max_or_old_max}（{why}；仅 --cam-script hpstates/hpstateshover，用于真机验证 ShortCut 图标 HP 三态，不改战斗规则）")
            };
            self.push_log(line.clone());
            println!("[SLG] {line}");
        }
    }

    ///
    /// 原版 0x1002 需先移动进入 `Q+316<d<Q+312`（1000..4000）；M1 单位静止且出生距离 >10000，
    /// 正常对局第一版永不满足门控。本调试方法把 MU101 移到 MU201 旁 1500（真实区间内），
    /// 并让全军攻击命令只给 MU101 下令，以真机验证新档零记录下的伤害 13999
    /// （PI1002 #14=2 → g=1，a5=a6=0 → attack=0.5*0.70=0.35f32 截断）：MU201 HP 30000→16001。
    /// 不写 MU101 SP / MU201 HP；但为了真机能看到飞行满 `Q+760*0.001=3.0s` 后的真实命中
    /// （MU101 会被 M1 占位 EF 在 ~1s 打死；受保护 MU103 会在 ~2.5s 被打死提前判负 code=7），
    /// debug 专用临时提高 MU101 HP +200000（保射击手到 3.0s）与 MU103 HP +61000（让战局活过 3.0s）；
    /// 真实命中结算后 debug 把 MU101 与 MU103 都压到 1 HP 促使 M1 占位战局很快自然判负 code=7（仅 debug 收尾，不改伤害/MU201/SP）。
    /// 日志明示；`--max-frames` 需 ≥300。不改真实光束伤害与 MU201 数值。
    #[cfg(feature = "debug-tools")]
    pub fn debug_beam_test(&mut self) {
        self.debug_beam_only = true;
        let Some(tpos) = self
            .units
            .iter()
            .find(|u| u.mu_id == "MU201")
            .map(|u| u.pos)
        else {
            println!("[SLG] [M2-0x1002 调试] 未找到 MU201，beamtest 跳过");
            return;
        };
        if let Some(a) = self.units.iter_mut().find(|u| u.mu_id == "MU101") {
            a.pos = [tpos[0] + 1500.0, tpos[1], tpos[2]];
            a.order = ORDER_IDLE;
            a.target_mu = None;
            let hp_before = a.hp;
            a.hp += 200000;
            let line = format!(
                "[M2-0x1002 调试] 把 MU101 放到 MU201 旁 1500 处（原出生距离 >10000，需先移动才能进真实射程）；pos={:?}；HP {}→{}（+200000 仅防 M1 占位 EF 在 3.0s 飞行命中前打死射击手；不改 SP/MU201 数据）",
                a.pos, hp_before, a.hp
            );
            println!("[SLG] {line}");
            self.push_log(line);
        }
        if let Some(m) = self.units.iter_mut().find(|u| u.mu_id == "MU103" && u.alive) {
            let before = m.hp;
            m.hp += 61000;
            let line = format!(
                "[M2-0x1002 调试] 受保护单位 MU103 HP {}→{}（+61000，仅让真机战局活过 3.0s 飞行门控；不改 MU201/MU101 数据）",
                before, m.hp
            );
            println!("[SLG] {line}");
            self.push_log(line);
        }
    }

    /// 仅 `--cam-script m2watch`（debug-tools）：在 `debug_beam_test()` 之后调用。
    ///
    /// 真实 3D 的 MU101/MU201 实例来自 au 帧（GA002 / ENEMY01：相距约 19043），与 M1 占位
    /// `M1Unit.pos`（`#105` 兜底矩阵）不是同一套坐标——`debug_beam_test()` 只挪了后者。
    /// 所以这里让 `SlgReal3d::debug_frame_m2watch` 把 **3D 的 MU101** 也挪到 3D MU201 旁 1500，
    /// 再把 cam1/cam2 调到能同时容纳两舰的观测机位（不切 active 相机、不改任何规则/伤害）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2watch_view(&mut self) {
        // docs/226：m2watch 的 04 截图后移到 5.03s（kill age≈1.0s）；槽 1 命中后的 M1 收尾夹具
        // （压 HP→1 → code=7）同步延后到 5.10s，避免 5.03s 前提前判负停发 kill_fx。只动 debug 时点。
        self.debug_hold_kill_finish = true;
        let Some(r3d) = self.real3d.as_mut() else {
            let line = "[SLG-CAM] m2watch：真实 3D 未加载，跳过观测机位（仍保留 debug_beam_test 的规则调试）".to_owned();
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        };
        match r3d.debug_frame_m2watch("MU101", "MU201", 1500.0) {
            Some(v) => {
                let cands = v
                    .candidates
                    .iter()
                    .map(|c| match c.dist {
                        Some(d) => format!(
                            "yaw={:.0}°→d={:.1}/NDC x[{:.3},{:.3}] y[{:.3},{:.3}]/中心距{:.3}NDC{}",
                            c.yaw_deg,
                            d,
                            c.ndc_bounds[0],
                            c.ndc_bounds[1],
                            c.ndc_bounds[2],
                            c.ndc_bounds[3],
                            c.center_sep_ndc,
                            if c.chosen { "【选中】" } else { "" }
                        ),
                        None => format!(
                            "yaw={:.0}°→不可行（NDC x[{:.3},{:.3}] y[{:.3},{:.3}]/中心距{:.3}NDC）",
                            c.yaw_deg,
                            c.ndc_bounds[0],
                            c.ndc_bounds[1],
                            c.ndc_bounds[2],
                            c.ndc_bounds[3],
                            c.center_sep_ndc
                        ),
                    })
                    .collect::<Vec<_>>()
                    .join("；");
                let line = format!(
                    "[SLG-CAM] m2watch 观测机位：3D MU101（{}）{:?} → {:?}（= 3D MU201（{}）{:?} + (1500,0,0)）；\
                     target={:?}（两舰世界包围盒并集中心）选中 yaw={:.1}° pitch={:.1}° d={:.1}（cam1/cam2 同设，active 不切；\
                     NDC x[{:.3},{:.3}] y[{:.3},{:.3}]；逻辑屏 640×480 包围盒 x[{:.1},{:.1}] y[{:.1},{:.1}]）；\
                     候选：[{}]（首选原版 cam1 首帧朝向 125°/受光面；仅当 125° 不可行或比旧 yaw=0 机位 2771.8 更远时，\
                     在 90/60/45° 可行候选中取所需距离最小者；NDC 边距 0.86；两舰中心投影间距仅作诊断）",
                    v.watcher_display,
                    v.watcher_before,
                    v.watcher_after,
                    v.target_display,
                    v.target_pos,
                    v.target,
                    v.yaw.to_degrees(),
                    v.pitch.to_degrees(),
                    v.dist,
                    v.ndc_bounds[0],
                    v.ndc_bounds[1],
                    v.ndc_bounds[2],
                    v.ndc_bounds[3],
                    v.screen_bounds[0],
                    v.screen_bounds[2],
                    v.screen_bounds[1],
                    v.screen_bounds[3],
                    cands,
                );
                println!("[SLG] {line}");
                self.push_log(line);
            }
            None => {
                let line = "[SLG-CAM] m2watch：找不到 MU101/MU201 的 3D 实例或包围盒非法，跳过观测机位".to_owned();
                println!("[SLG] {line}");
                self.push_log(line);
            }
        }
    }

    /// docs/222（仅 debug-tools）：`--cam-script m2battle` 多舰演示的规则层夹具，在 frame 3 由
    /// debug 沙箱调用（随后 `issue_all_attack` 给白名单 6 舰各自下令）。
    ///
    /// 只做这些（全部是 debug 编队/防护夹具，**不改真实光束公式/计时/伤害**）：
    /// * 对 `M2BATTLE_PAIRS` 每一对：把 AW 的规则层 `pos`（及 `matrix` 平移）挪到配对 EF 的
    ///   `pos + (1500,0,0)` → 真实距离门 `1000 < d < 4000` 成立（沿用 m2watch 的 1500）；
    /// * 6 艘 AW `hp += 200000`（不改 `max_hp`）防 M1 占位 EF 在 3.0s 飞行命中前打死射击手；
    /// * 记 `debug_m2battle=true` → `step_units` 对白名单强制走 `step_beam_unit`（5 艘非 UN1002
    ///   临时按 0x1002 代打，日志明示）；其它 AW 设待机，避免 M1 占位抢先击毁演示目标。
    ///
    /// 目标 EF（UN2107，HP 30000，机师 PI2001/PI2003 → 各自独立 `CombatStats`）的 HP/SP/燃料与
    /// 公式一律不动。仅 0x0111（6 AW + 13 EF）可用；缺表/缺单位 → 不改任何东西并记日志。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2battle_setup(&mut self) {
        if self.debug_m2battle {
            println!("[SLG-DEMO] m2battle 已设置，跳过重复 setup（不改任何数值）");
            return;
        }
        // ① 先完整校验（任何问题 → 不半布置）。
        let mut problems: Vec<String> = Vec::new();
        if self.payload != 0x0111 {
            problems.push(format!("payload=0x{:04X}（m2battle 固定用 0x0111 的 6 AW / 13 EF）", self.payload));
        }
        if self.spa_combat.is_none() {
            problems.push("SPAPARAM.tbl 的 0x1002 参数未装载（真实切片不可用）".to_owned());
        }
        let mut pairs: Vec<(usize, usize)> = Vec::with_capacity(M2BATTLE_PAIRS.len());
        let mut seen_targets: HashSet<usize> = HashSet::new();
        if problems.is_empty() {
            for &(aw, ef) in M2BATTLE_PAIRS.iter() {
                let ai = self.units.iter().position(|u| u.mu_id == aw && u.alive && u.is_aw());
                let ei = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == ef && u.alive && !u.is_aw());
                match (ai, ei) {
                    (Some(a), Some(e)) => {
                        if !seen_targets.insert(e) {
                            problems.push(format!("目标 {ef} 被重复配对（必须每个 AW 独立目标）"));
                        }
                        if self.units[a].combat.is_none() {
                            problems.push(format!("{aw} 无 CombatStats（机师表 #3/#4/#11/#13 缺键）"));
                        }
                        if self.units[e].combat.is_none() {
                            problems.push(format!("{ef} 无 CombatStats（机师表 #3/#4/#11/#13 缺键）"));
                        }
                        pairs.push((a, e));
                    }
                    _ => problems.push(format!("缺单位或已阵亡：{aw}→{ef}")),
                }
            }
        }
        if !problems.is_empty() {
            let line = format!(
                "[SLG-DEMO] m2battle 演示夹具未启用（{}）；不改任何单位/默认规则",
                problems.join("；")
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        // ② 校验通过后才改规则层。
        let whitelist: Vec<&str> = M2BATTLE_PAIRS.iter().map(|p| p.0).collect();
        let mut fixture_lines: Vec<String> = Vec::new();
        for &(a, e) in &pairs {
            let tpos = self.units[e].pos;
            let apos_before = self.units[a].pos;
            let apos = [tpos[0] + M2BATTLE_GAP, tpos[1], tpos[2]];
            let hp_before = self.units[a].hp;
            let (aw, ef, aw_un, ef_un, ef_hp, ef_max) = {
                let ua = &self.units[a];
                let ue = &self.units[e];
                (
                    ua.mu_id.clone(),
                    ue.mu_id.clone(),
                    ua.un_type.clone(),
                    ue.un_type.clone(),
                    ue.hp,
                    ue.max_hp,
                )
            };
            let dx = tpos[0] - apos[0];
            let dy = tpos[1] - apos[1];
            let dz = tpos[2] - apos[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            {
                let ua = &mut self.units[a];
                ua.pos = apos;
                ua.matrix[12] = apos[0];
                ua.matrix[13] = apos[1];
                ua.matrix[14] = apos[2];
                ua.hp += M2BATTLE_GUARD_HP;
                ua.order = ORDER_IDLE;
                ua.order_text = "待机".to_string();
                ua.target_mu = None;
                ua.cooldown = 0.0;
            }
            let hp_after = self.units[a].hp;
            let mut line = format!(
                "[M2-0x1002 调试] m2battle 夹具：{aw}（{aw_un}）→ {ef}（{ef_un}，HP {ef_hp}/{ef_max}，独立 CombatStats→独立受击）：\
                 AW 规则坐标 {:?} → {:?}（= 目标 pos + (1500,0,0)，真实距离 {dist:.1}∈(1000,4000)）；\
                 AW HP {hp_before}→{hp_after}（+{M2BATTLE_GUARD_HP} 仅防 M1 占位 EF 在 3.0s 飞行命中前打死射击手；不改目标 HP/SP/燃料/光束公式）",
                apos_before, apos,
            );
            if !is_beam_class_1002(&aw_un) {
                line.push_str("；该舰原版类型不是 UN1002 —— 演示中临时按 0x1002 公式/计时器代打（非原版真实行为）");
            }
            fixture_lines.push(line);
        }
        // 其它 AW 保持待机：demo 只让白名单 6 舰开火（避免 M1 占位伤害抢先击毁演示目标）。
        for u in self.units.iter_mut() {
            if u.is_aw() && !whitelist.contains(&u.mu_id.as_str()) {
                u.order = ORDER_IDLE;
                u.order_text = "待机".to_string();
                u.target_mu = None;
            }
        }
        self.debug_m2battle = true;
        self.debug_m2battle_finish_done = false;
        let banner = "[SLG-DEMO] m2battle 多舰 0x1002 切片演示（仅 debug-tools；非原版多舰 AI/编制/移动；各舰临时按 0x1002 真实公式与真实 oe130/oe521 网格特效代打一轮；默认局不变）".to_owned();
        println!("[SLG] {banner}");
        self.push_log(banner);
        for line in fixture_lines {
            println!("[SLG] {line}");
            self.push_log(line);
        }
    }

    /// docs/222（仅 debug-tools）：m2battle 收尾夹具（由 `step_units` 末尾每 tick 调；一次性）。
    ///
    /// 触发 = 6 个演示攻击方的两槽都已真实结算（`beam_slot1_hit_done`）**且** `battle_elapsed ≥
    /// M2BATTLE_FINISH_AT`（5.15s，晚于槽 1 命中 CEffect 的 1.0s 寿命 → 余波图干净）。
    /// 动作：把受保护 MU103 的 HP 压到 1（其 200000 防护夹具已完成使命），并让原本待机、存活的
    /// M1 占位 EF `MU203` 临时改令攻击 MU103 → 下一 tick 既有 M1 占位开火击毁 → 既有 `judge()`
    /// 的 code 7 → GameOver → 既有 0.6s 收尾 → outcome。
    /// **只用于让演示自然退出**：不改光束伤害/公式/目标 HP/判定逻辑；默认局/其它脚本不触发。
    #[cfg(feature = "debug-tools")]
    fn debug_m2battle_step_finish(&mut self) {
        if !self.debug_m2battle || self.debug_m2battle_finish_done {
            return;
        }
        if self.last_code.is_some() || self.finished {
            return;
        }
        if self.battle_elapsed < M2BATTLE_FINISH_AT {
            return;
        }
        let all_done = M2BATTLE_PAIRS.iter().all(|(aw, _)| {
            self.units
                .iter()
                .find(|u| u.mu_id == *aw)
                .and_then(|u| u.combat.as_ref())
                .is_some_and(|c| c.beam_slot1_hit_done)
        });
        if !all_done {
            return;
        }
        let Some(before_103) = self
            .units
            .iter()
            .find(|u| u.mu_id == "MU103" && u.alive)
            .map(|u| u.hp)
        else {
            return;
        };
        let target_ids: Vec<&str> = M2BATTLE_PAIRS.iter().map(|p| p.1).collect();
        let finisher = if self
            .units
            .iter()
            .any(|u| u.mu_id == M2BATTLE_FINISH_EF && u.alive && !u.is_aw())
        {
            Some(M2BATTLE_FINISH_EF.to_string())
        } else {
            self.units
                .iter()
                .find(|u| u.alive && !u.is_aw() && !target_ids.contains(&u.mu_id.as_str()))
                .map(|u| u.mu_id.clone())
        };
        let Some(ef) = finisher else {
            return;
        };
        if let Some(m) = self.units.iter_mut().find(|u| u.mu_id == "MU103") {
            m.hp = 1;
        }
        if let Some(f) = self.units.iter_mut().find(|u| u.mu_id == ef) {
            f.order = ORDER_ATTACK;
            f.order_text = "攻击".to_string();
            f.target_mu = Some("MU103".to_string());
            f.cooldown = 0.0;
        }
        self.debug_m2battle_finish_done = true;
        let elapsed = self.battle_elapsed;
        let line = format!(
            "[M2-0x1002 调试] m2battle 收尾（battle_elapsed={elapsed:.2}s，六舰两槽真实结算均已完成）：受保护 MU103 HP {before_103}→1；\
             原本待机且存活的 M1 占位 EF {ef} 临时改令攻击 MU103 → 下一 tick 由既有 M1 占位开火击毁 → judge code 7 → GameOver → 0.6s 收尾\
             （仅 debug 收尾夹具；不改光束伤害/公式/目标 HP/默认局）"
        );
        println!("[SLG] {line}");
        self.push_log(line);
    }

    /// 仅 `--cam-script m2battle`（debug-tools；docs/222）：在 `debug_m2battle_setup()` 之后调用。
    /// 让 `SlgReal3d::debug_frame_m2battle` 把 12 个演示 3D 实例摆成 2×3 编队并对全部实例取景；
    /// 不改规则/伤害，不切 active 相机。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2battle_view(&mut self) {
        if !self.debug_m2battle {
            let line = "[SLG-CAM] m2battle：规则层演示夹具未启用，跳过多舰观测机位（不改相机/3D 实例）".to_owned();
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        let Some(r3d) = self.real3d.as_mut() else {
            let line = "[SLG-CAM] m2battle：真实 3D 未加载，跳过多舰观测机位（仍保留规则层演示夹具）".to_owned();
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        };
        match r3d.debug_frame_m2battle(&M2BATTLE_PAIRS, M2BATTLE_GAP) {
            Some(v) => {
                let cands = v
                    .candidates
                    .iter()
                    .map(|c| match c.dist {
                        Some(d) => format!(
                            "yaw={:.0}°→d={:.1}/NDC x[{:.3},{:.3}] y[{:.3},{:.3}]/对间中心平均距{:.3}NDC{}",
                            c.yaw_deg,
                            d,
                            c.ndc_bounds[0],
                            c.ndc_bounds[1],
                            c.ndc_bounds[2],
                            c.ndc_bounds[3],
                            c.center_sep_ndc,
                            if c.chosen { "【选中】" } else { "" }
                        ),
                        None => format!(
                            "yaw={:.0}°→不可行（NDC x[{:.3},{:.3}] y[{:.3},{:.3}]）",
                            c.yaw_deg,
                            c.ndc_bounds[0],
                            c.ndc_bounds[1],
                            c.ndc_bounds[2],
                            c.ndc_bounds[3]
                        ),
                    })
                    .collect::<Vec<_>>()
                    .join("；");
                let pairs = v
                    .pairs
                    .iter()
                    .map(|p| {
                        format!(
                            "{}（{}）屏({:.1},{:.1})→{}（{}）屏({:.1},{:.1})",
                            p.attacker_id,
                            p.attacker_display,
                            p.attacker_screen[0],
                            p.attacker_screen[1],
                            p.target_id,
                            p.target_display,
                            p.target_screen[0],
                            p.target_screen[1]
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("；");
                let others = if v.other_instances_visible.is_empty() {
                    "无".to_owned()
                } else {
                    v.other_instances_visible.join("、")
                };
                let line = format!(
                    "[SLG-CAM] m2battle 多舰观测机位：{np} 对 {ni} 实例；每对 3D 攻击方 = 布局目标点 − 屏幕右向 × {gap:.0}（沿用 yaw=125°/pitch=−16° 屏幕平面，只平移世界矩阵 rows[3]、保留旋转；各对同深度）；\
                     target={t:?}（{ni} 实例世界 AABB 并集中心）选中 yaw={yaw:.1}° pitch={pitch:.1}° d={dist:.1}（cam1/cam2 同设，active 不切；\
                     NDC x[{x0:.3},{x1:.3}] y[{y0:.3},{y1:.3}]，允许框 ±{mx:.2}/±{my:.2}；逻辑屏 640×480 包围盒 x[{sx0:.1},{sx1:.1}] y[{sy0:.1},{sy1:.1}]）；\
                     宽景 CEffect 展示倍率 ×{zoom:.2}（仅 m2battle 显示补偿：真实 timer/锚点/公式/伤害不变，束身只加粗不拉长；默认/m2watch=1.0）；\
                     各对屏幕中心：{pairs}；候选：[{cands}]；其他落入画内的非演示单位：{others}",
                    np = v.pairs.len(),
                    ni = v.pairs.len() * 2,
                    gap = M2BATTLE_GAP,
                    t = v.target,
                    yaw = v.yaw.to_degrees(),
                    pitch = v.pitch.to_degrees(),
                    dist = v.dist,
                    x0 = v.ndc_bounds[0],
                    x1 = v.ndc_bounds[1],
                    y0 = v.ndc_bounds[2],
                    y1 = v.ndc_bounds[3],
                    mx = 0.84f32,
                    my = 0.74f32,
                    sx0 = v.screen_bounds[0],
                    sx1 = v.screen_bounds[2],
                    sy0 = v.screen_bounds[1],
                    sy1 = v.screen_bounds[3],
                    zoom = v.fx_view_zoom,
                );
                println!("[SLG] {line}");
                self.push_log(line);
            }
            None => {
                let line = "[SLG-CAM] m2battle：找不到全部 12 个 3D 演示实例或机位/包围盒非法，跳过多舰观测机位（不改相机）".to_owned();
                println!("[SLG] {line}");
                self.push_log(line);
            }
        }
    }

    /// docs/222：m2battle 演示夹具当前是否启用（测试/诊断用；默认局恒 false）。
    #[cfg(feature = "debug-tools")]
    pub fn m2battle_demo_enabled(&self) -> bool {
        self.debug_m2battle
    }

    // =====================================================================
    // docs/227（仅 debug-tools）：`--cam-script m2approach` 单舰无避碰真实移动子集
    // =====================================================================

    /// docs/227（仅 debug-tools）：`--cam-script m2approach` 规则层夹具 —— **显式 debug 注入**一个
    /// `489E50` 三状态任务（owner=MU101、target=MU201），从原版 au 帧出生世界矩阵（GA002 / ENEMY01）
    /// 的 P/朝向开始运行“无避碰单舰真实移动子集”（47DBB0 / 47E0B0 / 47E170 / 455C20 普通分支 /
    /// 47EAA0 y夹+燃料）。仅把 M1 的占位坐标同步到 au 真值（`#105` 兜底矩阵不是原版出生位；
    /// 3D 从第 0 帧起就用 au 帧），**不移动任何单位、不写内部 state**；任务从 state 0 clock 0 起跑。
    ///
    /// 明确边界：非默认局、非完整 1:1；省略 47CBA0 避碰、433440 路径规划、47C9E0 滚转、喊话、
    /// 普通武器链（4847C0 只计数）；0x1002 光束仅在状态 2 动作帧内以 debug bridge 显式触发一次。
    /// 其它单位保持默认/静止（本 debug 路线不进入 M1 占位开火/伤害）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2approach_setup(&mut self) {
        self.debug_m2approach_setup_impl(false, false, false, false);
    }

    /// docs/234（仅 debug-tools，仅 0x0111）：`--cam-script m2gunfight` 规则层夹具。
    /// 复用 m2approach 的初始化（同一 au 真值/真实骨架/枪口帧/motion/包围球/CombatStats），但
    /// **绝不**调用 `step_beam_unit`/0x1002 bridge：WE200 是唯一伤害来源，目标阵亡前 489E50 按真实
    /// state2→0→1→2 回转多次再攻。旧 `debug_m2approach_setup` 的行为/日志/截图时点完全不变。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2gunfight_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, false, false, false);
    }

    /// docs/237（仅 debug-tools，仅 0x0111）：`--cam-script m2heavy` 规则层夹具。
    /// 复用 `m2gunfight` 的全部基础（真实移动/多轮回转/WE200/收尾/真实 oe050A 击毁爆炸，无 0x1002 bridge），
    /// 额外启用 MU101 槽3 WE202 中型导弹（独立火控/冷却/预热/燃料扣 1/弹；真实枪口 oe103A01、命中 oe050A）。
    /// 旧 `m2gunfight` / `m2approach` 完全不受影响（独立 `heavy` 标志）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2heavy_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, true, false, false);
    }

    /// docs/241（仅 debug-tools，仅 0x0111）：**玩家真实战斗预览**的规则层入口（preview=true）。
    /// 仅由 `debug_preview_load_on_m`（M 键 / `--slg-preview` / `--cam-script m2key`）调用：
    /// 同一套真实移动子集 + WE200 槽0 机关炮 + WE202 槽3 导弹 + 击毁 oe050A 爆炸；区别只在
    /// `M2ApproachDemo.preview=true` → 预览皮肤（不画 debug 横幅）/不压 MU103/不进入 M1
    /// judge·finalize·outcome/可返回 M1 等待。旧 `debug_m2heavy_setup()` 仍恒 preview=false。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2heavy_preview_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, true, true, false);
    }

    /// docs/245（**仅 debug-tools，仅 0x0111**）：`--cam-script m2efduel` 规则层入口。
    ///
    /// 场景语义 = 「**调试：MU101 不开火，仅观察 MU201 槽0 WE670 还击**」。与 `preview` 完全
    /// 同一套真实移动/火控/弹道/伤害/FX/SE 代码，唯一差别是 `ef_duel_suppress_mu101=true`
    /// → **MU101 侧的 WE200/WE202 发弹数被压到 0**（不调任何数值：WE670 的 3 管/2.0s 冷却/
    /// 345 伤害/射程[1000,4000]/容差3°/散布3° 全部真值，MU101 的 HP 5000 也是真值）。
    ///
    /// **明确边界**：MU101 不开火是**调试压制，不是原版行为**（原版玩家舰会正常用 WE200/WE202
    /// 还击）。本路线只为给「MU101 被击毁」分支提供**真实数据**证据（15 发 × 345）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2efduel_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, true, true, false);
        if let Some(d) = self.debug_m2approach.as_mut() {
            d.ef_duel_suppress_mu101 = true;
        }
    }

    /// docs/251（**仅 debug-tools，仅 0x0111**）：`--cam-script m2realjudge` 规则层入口。
    ///
    /// 场景语义 = 「**真实战斗照常跑，但**不冻结** M1 的七条 judge**」：
    ///
    /// * 视觉/火控与 `preview`（docs/241）**完全同一套**：`preview=true` → 不画 debug 横幅、
    ///   真炮塔转向（docs/247）、真 FX/SE（docs/233/237）、MU201 槽0 WE670 真还击（docs/245）；
    /// * **不冻结**：`tick()` 里 `battle_elapsed`/`timer` 照常累加、`judge()` 照常跑
    ///   → `last_code`/`win`/`outcome`/`victory_write` 正常产生（真结算）；
    /// * **不拍/不恢复 `PreviewSnapshot`**：本路线没有“返回 M1 等待”语义（Backspace 被拒绝）；
    /// * `preview_finished` 仍然只在「我方观战结束」时置位（MU201 或 MU101 被击毁 + 击毁爆炸播完），
    ///   但**不再冻结 tick**：judge 决定结局（docs/250 §5.2 推演：只击毁 MU201 拿不到 code 1，
    ///   其余 12 个 EF 要靠 M1 占位打完才可能 code 1；否则 900 s 到 → code 6 负）。
    ///
    /// **DEBUG 边界（不许当成原版）**：MU101/MU201 这一对由真实子集驱动（真实移动/WE200/WE202/
    /// WE670/真实 HP），其余 17 个单位（5 AW + 12 EF）仍由 M1 **占位**规则互打（占位伤害/0.5 s 间隔），
    /// 且占位不把这一对当攻击者或目标（避免占位伤害污染真实 HP）；结果数字仍是 M1 占位公式
    /// （`arrC/D/E/F` 非 `sub_435840` 原版口径）。**默认局与其它路线一行不变**。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2realjudge_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, true, true, true);
    }

    /// docs/252（**仅 debug-tools，仅 0x0111**）：`--cam-script m2realjudgeloss` 规则层入口
    /// = `m2realjudge` **+ 显式调试压制双方的 M1 占位伤害**。
    ///
    /// 语义：真实战斗照常跑（WE200/WE202/WE670 真值、真炮塔、真 FX/SE、judge **不冻结**），
    /// 但 5 个非真实 AW 与 12 个非 MU201 的 EF **不再发占位弹、不再扣血** → 12 个 EF 不会
    /// 被占位清空 → `#200`（13 EF 全灭）永远不成立 → 900 s 到 → **code 6 负**（`ctx+64 <= 1e-4`，
    /// `ctx+12684=0`，docs/250 §1.3/§4.2 第 ⑩ 步：失败不写任何存档）。
    ///
    /// **这是调试压制，不是原版行为**：原版不会关闭占位规则；本开关只为把 docs/250 §5.2 推演
    /// 里唯一没被验证过的真实分支（900 s → code 6 负）跑出来。默认局与其它路线一行不变。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2realjudge_loss_setup(&mut self) {
        self.debug_m2approach_setup_impl(true, true, true, true);
        let Some(d) = self.debug_m2approach.as_mut() else {
            // setup 拒绝（payload≠0x0111 / 找不到 MU101/MU201 / 3D 未加载）：它已自己打过日志。
            return;
        };
        d.suppress_placeholder_damage = true;
        let line = "[SLG-REALJUDGE] 占位伤害已压制（调试；非原版）：双方 M1 占位开火/伤害全部归零 \
                    （5 个非真实 AW + 12 个非 MU201 的 EF 都不发弹、不扣血），只保留 MU101↔MU201 的真实子集 \
                    （WE200/WE202/WE670）；因此 12 个 EF 不会被占位清空 → #200 不成立 → 只剩 900s 到 → code 6 负 \
                    （docs/250 §5.2 / docs/252）。此开关仅 `--cam-script m2realjudgeloss` 置位，默认局与其它路线不变"
            .to_owned();
        println!("[SLG] {line}");
        self.push_log(line);
    }

    #[cfg(feature = "debug-tools")]
    fn debug_m2approach_setup_impl(
        &mut self,
        gunfight: bool,
        heavy: bool,
        preview: bool,
        real_judge: bool,
    ) {
        use super::r#move::{MotionUnitState, MoveTask};
        // docs/241：route 仅用于日志文本；preview 路线的日志明确标 preview（不影响旧路线文本）。
        let route = if real_judge {
            "m2realjudge"
        } else if preview {
            "preview"
        } else if heavy {
            "m2heavy"
        } else if gunfight {
            "m2gunfight"
        } else {
            "m2approach"
        };
        if self.debug_m2approach.is_some() {
            println!("[SLG-DEMO] {route} 已设置，跳过重复 setup");
            return;
        }
        if preview && self.preview_snapshot.is_some() {
            // 理论上不可能（preview_snapshot 只在装载成功后 Some，return 时清空/None 才可再装载）。
            println!("[SLG-PREVIEW] preview 已在预览态，跳过重复 setup");
            return;
        }
        if self.payload != 0x0111 {
            let line = format!(
                "[SLG-DEMO] {route} 未启用：仅支持 0x0111（拿到 payload=0x{:04X}）；不改任何单位/规则",
                self.payload,
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        let owner_idx = self
            .units
            .iter()
            .position(|u| u.mu_id == M2APPROACH_OWNER && u.alive && u.is_aw());
        let target_idx = self
            .units
            .iter()
            .position(|u| u.mu_id == M2APPROACH_TARGET && u.alive && !u.is_aw());
        let (Some(owner_idx), Some(target_idx)) = (owner_idx, target_idx) else {
            let line = format!(
                "[SLG-DEMO] {route} 未启用：找不到存活的 MU101（AW）/MU201（EF）；不改任何单位/规则"
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        };
        self.ensure_real3d();
        let owner_rows = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_world_rows(M2APPROACH_OWNER));
        let target_rows = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_world_rows(M2APPROACH_TARGET));
        let (Some(owner_rows), Some(target_rows)) = (owner_rows, target_rows) else {
            let line = format!(
                "[SLG-DEMO] {route} 未启用：真实 3D 未加载或找不到 MU101/MU201 的 au 帧世界矩阵（不改任何单位/规则）"
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        };
        let fuel = self.units[owner_idx].fuel;
        let unit = MotionUnitState::un1002_from_world_rows(owner_rows, fuel);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        let initial_dist = ((target_pos[0] - unit.pos[0]).powi(2)
            + (target_pos[1] - unit.pos[1]).powi(2)
            + (target_pos[2] - unit.pos[2]).powi(2))
        .sqrt();
        let task = MoveTask::new(target_pos);
        // 同步 M1 占位坐标为 au 真值（与 3D 实例同一套坐标；不是把舰“瞬移”——3D 实例从首帧就在此）。
        {
            let m = &mut self.units[owner_idx];
            m.pos = unit.pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = unit.rot[r][c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = unit.pos[0];
            m.matrix[13] = unit.pos[1];
            m.matrix[14] = unit.pos[2];
            m.matrix[15] = 1.0;
            m.target_mu = Some(M2APPROACH_TARGET.to_owned());
        }
        {
            let m = &mut self.units[target_idx];
            m.pos = target_pos;
            for r in 0..3 {
                for c in 0..3 {
                    m.matrix[r * 4 + c] = target_rows[r * 4 + c];
                }
                m.matrix[r * 4 + 3] = 0.0;
            }
            m.matrix[12] = target_pos[0];
            m.matrix[13] = target_pos[1];
            m.matrix[14] = target_pos[2];
            m.matrix[15] = 1.0;
        }
        let un = self.units[owner_idx].un_type.clone();
        let target_un = self.units[target_idx].un_type.clone();
        let target_class = self.units[target_idx].class_code.clone();
        let spec = unit.spec;
        let f = unit.forward();
        let banner = if real_judge {
            "[SLG-REALJUDGE] 真实战斗 + 真实判定（仅 debug `--cam-script m2realjudge`；非原版完整战斗/非默认局）：\
             MU101 对 MU201 用与 preview 完全同一套真实子集（真实 489E50 移动回转 + WE200 槽0 机关炮 + WE202 槽3 中型导弹实弹 + \
             MU201 槽0 WE670 还击 + 真实枪口/命中/击毁 CEffect 与 SE + 真炮塔转向），**但 preview 的“冻结 judge”被去掉**：\
             battle_elapsed/timer 照常累加、M1 七条判定（6→7→1→2→3→4→5）照常跑 → last_code/win/outcome/victory_write 正常产生，\
             预览结束（preview_finished）也不再回 M1 等待，而是让 judge 决定结局并照常 finalize → outcome → 回写 → 跳章；\
             不拍/不恢复 PreviewSnapshot（本路线无“返回 M1”语义）。\
             其余 17 个单位（5 AW + 12 EF）仍由 M1 占位规则互打（占位伤害/0.5s 间隔；占位不把 MU101/MU201 当攻击者或目标）；\
             因此 code 1 要求 13 个 EF 全灭 = “真实打死 MU201” + “占位打死其余 12 个”，只击毁 MU201 拿不到 code 1（docs/250 §5.2）；\
             无 0x1002 特殊束/bridge（oe130/oe521 恒 0）；省略避碰(47CBA0)/路径(433440)/完整自动索敌/CShot 几何（线段-包围球近似）"
                .to_owned()
        } else if preview {
            "[SLG-PREVIEW] 真实战斗预览（玩家主动进入；非原版完整战斗/非默认局）：MU101 对 MU201 单舰子集——真实 489E50 移动回转 + WE200 槽0 机关炮 + WE202 槽3 中型导弹实弹 + 击毁 oe050A 爆炸；\
             无 0x1002 特殊束；省略避碰(47CBA0)/路径(433440)/自动索敌全分支/CShot 几何（线段-包围球近似）；\
             MU201 真实 HP→0 后不压 MU103、不进入 M1 judge/finalize/outcome（不结算原版胜负、不回写剧情）；击毁爆炸演完（3.0s）后预览结束，Backspace 可随时返回 M1 等待"
                .to_owned()
        } else if heavy {
            "[SLG-DEMO] m2heavy：真实移动子集+WE200槽0机关炮+WE202槽3中型导弹实弹（debug注入任务；无0x1002桥；非默认局/非完整1:1；省略47CBA0避碰/433440路径/完整478690自动索敌/CShot几何，包围球近似）；\
             MU101 真实 489E50 回转循环（state2 飞离≥4000→state0 47DBB0 Normal 减速转向→<4000→state1 47DBB0 Spare→<800→state2 47E0B0 加速攻击，可多轮）；\
             WE200=槽0 机关炮（不变：would_fire→扣5燃料/0.15冷却→2000弹速/3500射程→315伤害/发；oe150A01/oe080A01..03+SE38/SE60）；\
             WE202=槽3 中型导弹（独立计时/冷却/预热：mask0x04 对 MU201 CL11→位值4 通过；+52=0 单管 muzzle04_1；aim=target.pos 非提前量不二分；range[2000,4000]/θ≤10°；cooldown20s/fuel1/power4000/speed250/寿命30s/转向45°/s/加速250/s [250,800]）；\
             导弹真实 muzzle 出生、仅 age<20s 归巢（target.pos+目标3x3×固定随机偏移≤0.5R；省略 wobble）、>135°减速≤135°加速、线段-包围球近似命中→4751E0 f32 4200伤害/发（无AOE/近炸/多目标）；\
             真实 CEffect：枪口 oe103A01 0.133s / 命中 oe050A 2.41s（与击毁同表独立实例）；SE fire15/hit03/flying07（flying 发射时近似一次）；\
             WE201 槽1/2 mask0x10 对 MU201 CL11 永远 class_gate 拒（只读记录，不做其导弹）；\
             绝无 0x1002 特殊束/step_beam_unit/无 oe130·oe521；任一普通武器（WE200 或 WE202）击毁 MU201 时触发真实 oe050A.tbl 击毁爆炸（killed_by 按实际归因）；目标阵亡后仅本路线 debug 收尾夹具（等约3.0s→爆炸自然播满→MU103→judge code=7→GameOver）"
                .to_owned()
        } else if gunfight {
            "[SLG-DEMO] m2gunfight：真实移动子集+WE200普通机关炮实弹子集（debug注入任务；无0x1002桥；非默认局/非完整1:1；省略47CBA0避碰/433440路径/完整478690自动索敌/CShot几何，包围球近似）；\
             MU101 真实 489E50 回转循环（state2 飞离≥4000→state0 47DBB0 Normal 减速转向→<4000→state1 47DBB0 Spare→<800→state2 47E0B0 加速攻击，可多轮）；\
             WE200=槽0 唯一伤害来源（真实火控 would_fire→478A80 扣5燃料/写0.15冷却→结构体弹体飞行速度2000/射程3500→线段-MU201真实模型包围球(ou36A radius166.476)近似命中→4751E0 f32 315伤害/发；真实枪口/命中 CEffect+SE：oe150A01 / oe080A01..03（A03单billboard近似）+ SE38/SE60）；\
             绝无 0x1002 特殊束/step_beam_unit/无 oe130·oe521；WE200 击毁 MU201 时复用既有真实 oe050A.tbl 三段击毁爆炸（锚点=MU201 阵亡时真实世界矩阵；OE050A01/02 真实网格+motion、A03 真实粒子发射器近似；总寿命2.41s；仅此一次）；目标阵亡后仅本路线 debug 收尾夹具（等约3.0s→爆炸自然播满→MU103→既有 judge code=7→GameOver）"
                .to_owned()
        } else {
            "[SLG-DEMO] m2approach 单舰无避碰真实移动子集（debug注入任务；非默认局/非完整1:1；省略47CBA0避碰/433440路径/47C9E0滚转/喊话）；WE200普通武器=debug实弹子集（478A80扣燃料/冷却→结构体弹体飞行→MU201真实模型包围球近似命中→4751E0公式扣血；非原版CShot几何碰撞/非748B）；WE200真实枪口/命中 CEffect+SE 已接（docs/233：SLG_EFFECT_MUZZLE/HIT_SmallShell000→oe150A/oe080A 表链→真实网格+motion / A03 粒子单billboard近似；SLGSE_fire04_/hit05_→SE38/SE60→seb_0504/0605.wav）；画面光束=既有0x1002特殊束debug bridge（非WE200机关炮）".to_owned()
        };
        let detail = format!(
            "[SLG-MOVE] setup：MU101（{un}）从原版 au 帧 GA002 出生世界矩阵起跑 pos=({:.1},{:.1},{:.1}) F=({:.4},{:.4},{:.4}) s=0 fuel={fuel}；\
             MU201（{target_un}）au 帧 ENEMY01 静止 pos=({:.1},{:.1},{:.1})；初始直线距离 {:.2}；\
             UN1002 spec：正常 s∈[{:.0},{:.0}] ω {:.0}°→{:.0}°；备用 s∈[{:.0},{:.0}] ω {:.0}°→{:.0}°；A={:.0}；far={:.0} near={:.0}；\
             任务由 debug 注入：task+60=0 APPROACH、task+8=0（0.1s 决策节拍；未写内部状态冒充）",
            unit.pos[0],
            unit.pos[1],
            unit.pos[2],
            f[0],
            f[1],
            f[2],
            target_pos[0],
            target_pos[1],
            target_pos[2],
            initial_dist,
            spec.s_min_normal,
            spec.s_max_normal,
            spec.omega_normal_at_min_deg,
            spec.omega_normal_at_max_deg,
            spec.s_min_spare,
            spec.s_max_spare,
            spec.omega_spare_at_min_deg,
            spec.omega_spare_at_max_deg,
            spec.accel,
            spec.far,
            spec.near,
        );
        for l in [&banner, &detail] {
            println!("[SLG] {l}");
            self.push_log(l.clone());
        }
        // docs/232：WE200 普通武器 debug 实弹子集（仅 m2approach；真实骨架帧 + 当前单位世界矩阵 +
        // MU201 真实网格顶点包围球近似 + 4751E0 公式）。
        let target_combat = self.units[target_idx].combat.clone();
        let owner_combat = self.units[owner_idx].combat.clone();
        let sphere_dbg = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(M2APPROACH_TARGET));
        let weapon_result: Result<M2ApproachWeapon, String> =
            match (sphere_dbg, owner_combat.as_ref(), target_combat.as_ref()) {
                (Some(sb), Some(_oc), Some(tc)) => {
                    let sphere_info = M2ApproachSphereInfo {
                        model_mox: M2APPROACH_TARGET_MOX,
                        vertex_count: sb.vertex_count,
                        part_count: sb.part_count,
                        min: sb.min,
                        max: sb.max,
                        center: sb.center,
                        radius: sb.radius,
                        aabb_half_diagonal: sb.aabb_half_diagonal,
                    };
                    let target_sphere =
                        super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
                    let target_coeffs = super::weapon_shot::We200TargetCoeffs {
                        sp_ratio_t564: tc.sp_ratio,
                        armor_t948: tc.armor,
                        defense_t980: tc.defense,
                        t952: tc.t952,
                    };
                    m2approach_build_weapon(&target_class, fuel, target_sphere, sphere_info, target_coeffs)
                }
                (None, _, _) => Err(
                    "取不到 MU201 的真实模型顶点包围球（real3d 未加载或无网格顶点）".to_owned(),
                ),
                (_, None, _) => Err("MU101 的 CombatStats 不可用（机师系数缺失）".to_owned()),
                (_, _, None) => Err("MU201 的 CombatStats 不可用（机师系数缺失）".to_owned()),
            };
        let weapon = match weapon_result {
            Ok(mut w) => {
                let bit = super::weapon::class_selector_bit(w.target_class_selector);
                // setup 的“预期单发伤害”与命中结算用同一纯函数（E+68=E+72=1 由 478A80 的 PI1002 else 分支确定）。
                let (raw, dmg, v53, src) = match (owner_combat.as_ref(), target_combat.as_ref()) {
                    (Some(oc), Some(tc)) => {
                        let src = super::weapon_shot::We200SourceCoeffs {
                            sp_ratio_a564: oc.sp_ratio,
                            a960: oc.a960,
                            a964: oc.a964,
                            a968: oc.a968,
                            attack_a988: oc.attack,
                        };
                        let tc2 = super::weapon_shot::We200TargetCoeffs {
                            sp_ratio_t564: tc.sp_ratio,
                            armor_t948: tc.armor,
                            defense_t980: tc.defense,
                            t952: tc.t952,
                        };
                        let v53 = super::weapon_shot::v53_coeff(1.0, tc2.t952, None).unwrap_or(0.0);
                        let raw = super::weapon_shot::raw_4751e0_with(
                            1,
                            1,
                            super::weapon::WE200_POWER,
                            &src,
                            &tc2,
                            v53,
                        );
                        (raw, super::weapon_shot::damage_4751e0_int(raw), v53, Some(src))
                    }
                    _ => (0.0, 0, 0.0, None),
                };
                let sinfo = &w.sphere_info;
                let msg = format!(
                    "[SLG-WE200] setup：真实骨架 {} 已解析（{} 个命名帧；turret={}、muzzles={}/{} 均存在）| \
                     目标 MU201（{target_un}）{target_class}→选择表索引 {}→位值 {}；& mask 0x{:X} = {}（通过）| \
                     初值 cooldown={:.4} preheat={:.4} timers=[{:.1},{:.1}] fuel={}（unit+548；发弹每发 −5，另扣里程）| \
                     目标真实包围球（mox={}，{} parts / {} 顶点 × 实例世界矩阵）：AABB min=({:.3},{:.3},{:.3}) max=({:.3},{:.3},{:.3}) center=({:.3},{:.3},{:.3}) radius={:.4} aabbHalfDiag={:.4}（世界单位；MU201 静止→setup 求一次；碰撞=线段-包围球 debug 近似，自半径 {}，非原版 CShot 几何碰撞）| \
                     4751E0 系数：A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → v53={:.3} raw={:.3} dmg={}（docs/232 更正 docs/231 的 262；A+964=机师#6 原值不合并）| \
                     扣血门 ctx+8852=0 / T+1440&0x20=1（部分取证假设）/ T+1180=0 | \
                     仅 debug {route}：每 tick 合并一次冷却递减+固定 MU201 目标一次 479090（省略 478690 自动索敌全分支/同帧第二次 479090，非 1:1 每帧时序）| \
实弹=结构体 We200Shot（非原版 748B CShot）；散布=确定性替代 RNG（非原版进程 RNG 序列）；开火/命中 CEffect+SE 已接（docs/233：真实表链 + 真实 motion；A03 粒子段单 billboard 近似；SE38/SE60 实例池；见 [SLG-WE200-FX]/[SLG-WE200-SFX]）；回 SP 未做",
                    super::weapon::WE200_UNIT_SKELETON,
                    w.skeleton.len(),
                    super::weapon::WE200_TURRET_FRAME,
                    super::weapon::WE200_MUZZLE_FRAMES[0],
                    super::weapon::WE200_MUZZLE_FRAMES[1],
                    w.target_class_selector,
                    bit,
                    super::weapon::WE200_CLASS_MASK,
                    bit & super::weapon::WE200_CLASS_MASK,
                    w.initial_cooldown,
                    w.initial_preheat,
                    w.initial_timers[0],
                    w.initial_timers[1],
                    w.initial_fuel,
                    sinfo.model_mox,
                    sinfo.part_count,
                    sinfo.vertex_count,
                    sinfo.min[0], sinfo.min[1], sinfo.min[2],
                    sinfo.max[0], sinfo.max[1], sinfo.max[2],
                    sinfo.center[0], sinfo.center[1], sinfo.center[2],
                    sinfo.radius,
                    sinfo.aabb_half_diagonal,
                    super::weapon_shot::WE200_SHOT_SELF_RADIUS,
                    src.map_or(0.0, |s| s.sp_ratio_a564),
                    super::weapon::WE200_POWER,
                    src.map_or(0.0, |s| s.attack_a988),
                    src.map_or(0.0, |s| s.a964),
                    1,
                    1,
                    w.target_coeffs.sp_ratio_t564,
                    w.target_coeffs.armor_t948,
                    w.target_coeffs.defense_t980,
                    w.target_coeffs.t952,
                    v53,
                    raw,
                    dmg,
                );
                println!("{msg}");
                self.push_log(msg);
                if heavy {
                    // docs/237：WE201 槽1/2 只读 class_gate 记录（永不对 MU201 武装；不做其火控/导弹）。
                    let (w11_sel, w11_bit, w11_pass) = super::weapon::we201_class_gate(&w.target_class_code)
                        .unwrap_or((0, 0, false));
                    let g201 = format!(
                        "[SLG-WE201] class_gate=拒（只读记录；不做其火控/导弹/不发弹）：slot=1,2（ou03_Turret_02/03，3管 muzzle02_1..3/muzzle03_1..3，{}）| \
                         目标 MU201 {target_class}→选择表索引 {w11_sel}→位值 {w11_bit}；& mask 0x{:X} = {} → {}（0 → 永不重装/永不 479B50）",
                        super::weapon::WE201_TABLE_NOTE,
                        super::weapon::WE201_CLASS_MASK,
                        w11_bit & super::weapon::WE201_CLASS_MASK,
                        if w11_pass { "通过" } else { "拒" },
                    );
                    println!("{g201}");
                    self.push_log(g201);
                    // docs/237：槽3 WE202 运行态（独立火控/统计/导弹/FX；与 WE200 完全分开）。
                    let have_turret = w.skeleton.get(super::weapon::WE202_TURRET_FRAME).is_some();
                    let have_muzzle = w.skeleton.get(super::weapon::WE202_MUZZLE_FRAME).is_some();
                    if have_turret && have_muzzle {
                        let rt = We202Runtime::new(fuel);
                        let bit4 = super::weapon::class_selector_bit(w.target_class_selector);
                        let s202 = format!(
                            "[SLG-WE202] setup：槽3 WE202 中型导弹（真实 Wepon1.idx WE202 + Unit_AW1.idx UN1002 槽3；真实 ou03A_frame.x 名称帧 {} / {} 存在）| \
                             1管、fire_interval +52=0、mask +148=0x04（MU201 {target_class}→索引 {}→位值 {}；& 0x04 = {} 通过）、cooldown +168=20s、fuel +180=1/发、power +172=4000、speed +184=250、tol +152=10°、spread +156=0、range min/max +164/+160=2000/4000、turn +188=45°/s=0.785398、min/max/accel +200/+196/+204=250/800/250、+208/+212=0.25π/0.75π、lifetime +216=30s、+24=0（479560 不转炮塔立即返回）、+40=0、+392=1（E+144=1；仅记录不回SP）| \
                             479090 非提前量：aim=target.pos（三浮点；不二分、不用 +216）｜独立 cooldown={:.3}/preheat={:.3}/timer={:.1}/fuel={}（不与 WE200 共用）｜\
                             导弹弹体=结构体 We202Missile（非748B CShot）：真实 muzzle04_1 世界位置出生、初速250、正向/轴向角制导仅 age<20s（45°/s、±250/s、clamp[250,800]）、目标点=target.pos+目标3x3×确定性固定偏移(≤0.5R；省略 wobble)、寿命30s、线段-MU201真实模型包围球(半径{:.4})近似命中一次→4751E0 f32 4200伤害/发（无AOE/近炸/多目标）｜\
                             仅 debug {route}；旧 m2gunfight/m2approach 不启用 WE202",
                            super::weapon::WE202_TURRET_FRAME,
                            super::weapon::WE202_MUZZLE_FRAME,
                            w.target_class_selector,
                            bit4,
                            bit4 & super::weapon::WE202_CLASS_MASK,
                            rt.initial_cooldown,
                            rt.initial_preheat,
                            rt.initial_timer,
                            rt.initial_fuel,
                            w.target_sphere.radius,
                        );
                        println!("{s202}");
                        self.push_log(s202);
                        w.we202 = Some(rt);
                    } else {
                        let s = format!(
                            "[SLG-WE202] 未启用：ou03A_frame.x 缺少槽3命名帧 {} / {}（存在 turret={have_turret} muzzle={have_muzzle}）→ 仅 WE200",
                            super::weapon::WE202_TURRET_FRAME,
                            super::weapon::WE202_MUZZLE_FRAME,
                        );
                        println!("{s}");
                        self.push_log(s);
                    }
                }
                Some(w)
            }
            Err(e) => {
                let msg = format!(
                    "[SLG-WE200] 未启用：{e}（继续既有 {route}；不产生任何 WE200 候选/弹体/日志）"
                );
                println!("{msg}");
                self.push_log(msg);
                None
            }
        };
        // docs/245（**仅 preview=true**）：MU201 槽0 WE670 还击 MU101。preview=false 时整段不执行
        // （不读资产、不建运行态、不打任何日志）→ 旧 m2approach/m2gunfight/m2heavy 与默认局逐字不变。
        let owner_un = self.units[owner_idx].un_type.clone();
        let ef_return_fire: Option<EfReturnFire> = if preview {
            let owner_sphere = self
                .real3d
                .as_ref()
                .and_then(|r| r.debug_unit_bounding_sphere(M2APPROACH_OWNER));
            let owner_combat = self.units[owner_idx].combat.clone();
            match (owner_sphere, owner_combat.as_ref(), self.units[target_idx].combat.as_ref()) {
                (Some(os), Some(_oc), Some(_tc)) => {
                    let target_sphere =
                        super::weapon_shot::TargetSphere { center: os.center, radius: os.radius };
                    let target_coeffs = super::weapon_shot::We200TargetCoeffs {
                        sp_ratio_t564: self.units[owner_idx]
                            .combat
                            .as_ref()
                            .map_or(0.0, |c| c.sp_ratio),
                        armor_t948: self.units[owner_idx]
                            .combat
                            .as_ref()
                            .map_or(0, |c| c.armor),
                        defense_t980: self.units[owner_idx]
                            .combat
                            .as_ref()
                            .map_or(0.0, |c| c.defense),
                        t952: self.units[owner_idx].combat.as_ref().map_or(1.0, |c| c.t952),
                    };
                    let owner_class = self.units[owner_idx].class_code.clone();
                    match m2approach_build_ef_return_fire(
                        &owner_class,
                        self.units[target_idx].fuel,
                        target_sphere,
                        target_coeffs,
                    ) {
                        Ok(mut ef) => {
                            ef.target_mox = "ou03A.mox".to_owned();
                            let src = self.units[target_idx].combat.as_ref().map(|oc| {
                                super::weapon_shot::We200SourceCoeffs {
                                    sp_ratio_a564: oc.sp_ratio,
                                    a960: oc.a960,
                                    a964: oc.a964,
                                    a968: oc.a968,
                                    attack_a988: oc.attack,
                                }
                            });
                            let v53 = super::weapon_shot::v53_coeff(1.0, target_coeffs.t952, None).unwrap_or(1.0);
                            let raw = src.map_or(0.0, |sc| {
                                super::weapon_shot::raw_4751e0_with(
                                    1,
                                    1,
                                    super::weapon::WE670.power,
                                    &sc,
                                    &target_coeffs,
                                    v53,
                                )
                            });
                            let dmg = super::weapon_shot::damage_4751e0_int(raw);
                            let mu101 = &self.units[owner_idx];
                            let msg = format!(
                                "[SLG-WE670] setup：MU201（{target_un}）槽0 真实武器 WE670「电磁轨道炮」还击 MU101（**仅 preview=true**；preview=false 一行不执行）| \
                                 真实骨架 {} 已解析（{} 个命名帧；turret={}、muzzles={}/{}/{} 均存在）| \
                                 真实 Wepon1.idx WE670：3 管 +52=0.0（无错峰→同 tick 三管齐射）/ cooldown +168=2.0s / power +172=500 / fuel +180=5 / speed +184=1500 / lead_max +216=8.0s / tol +152=3° / spread +156=3° / range [1000,4000] / mask +148=0x0F / turn +188=0（普通弹道→提前量二分 10 次，非导弹分支）| \
                                 目标 MU101（{owner_un}）{owner_class}→选择表索引 {}→位值 {}；& mask 0x{:X} = {}（通过）| \
                                 MU101 真实模型包围球（mox={}，{} parts / {} 顶点 × 实例世界矩阵）：center=({:.3},{:.3},{:.3}) radius={:.4}（**MU101 会移动 → 每 tick 重算**）| \
                                 4751E0 系数（攻方 PI2001 / 受方 PI1002）：A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} A+960={:.2} A+968={:.2} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → v53={:.3} raw={:.3} dmg={}（docs/245 §3.2；f32 逐项）| \
                                 MU101 HP {}/{} → 需 {} 发击毁（ceil(max/345)）| \
                                 E+68/E+72：PI2001 的 v17=A+968+A+960+A+564={:.2} < 1.0 → **不是数学确定**（约 94.9% 走 else 得 1/1→345、约 5.1% 进第二抽可能 E+68=0→34）；本子集不复刻原版 ctx+504/+508 随机表 → 候选 `rngSubstituted=true` 并如实打日志；扣血门 ctx+8852=0 / T+1440&0x20=1（部分取证假设）/ T+1180=0 | \
                                 起手距离 {:.2} > 4000 → **起初不能开火**（射程门 [1000,4000] 用炮塔帧 ou36_Turret_01 算，不为好看调射程）；MU101 真实接近到 ≤4000 才开火",
                                super::weapon::WE670_UNIT_SKELETON,
                                ef.skeleton.len(),
                                super::weapon::WE670_TURRET_FRAME,
                                super::weapon::WE670_MUZZLE_FRAMES[0],
                                super::weapon::WE670_MUZZLE_FRAMES[1],
                                super::weapon::WE670_MUZZLE_FRAMES[2],
                                ef.target_class_selector,
                                super::weapon::class_selector_bit(ef.target_class_selector),
                                super::weapon::WE670.class_mask,
                                super::weapon::class_selector_bit(ef.target_class_selector)
                                    & super::weapon::WE670.class_mask,
                                ef.target_mox,
                                os.part_count,
                                os.vertex_count,
                                os.center[0], os.center[1], os.center[2],
                                os.radius,
                                src.map_or(0.0, |c| c.sp_ratio_a564),
                                super::weapon::WE670.power,
                                src.map_or(0.0, |c| c.attack_a988),
                                src.map_or(0.0, |c| c.a964),
                                src.map_or(0.0, |c| c.a960),
                                src.map_or(0.0, |c| c.a968),
                                target_coeffs.sp_ratio_t564,
                                target_coeffs.armor_t948,
                                target_coeffs.defense_t980,
                                target_coeffs.t952,
                                v53,
                                raw,
                                dmg,
                                mu101.hp,
                                mu101.max_hp,
                                (mu101.max_hp + dmg.max(1) - 1) / dmg.max(1),
                                src.map_or(0.0, |c| c.a968 + c.a960 + c.sp_ratio_a564),
                                initial_dist,
                            );
                            // **不进环形日志**（`LOG_MAX=7`）：setup 已有 banner/detail/WE200/WE202 四行，
                            // 再压一行会把 `[SLG-PREVIEW]` setup 横幅挤出窗口（既有断言「恰好 1 条」）。
                            // 真机 stdout 完整可见；屏幕日志由首次驱动 tick 的 `[SLG-WE670] 首次驱动` 行补
                            // 同样的关键规格（管数/冷却/射程/伤害/需几发/起手距离）。
                            println!("{msg}");
                            Some(ef)
                        }
                        Err(e) => {
                            let msg = format!(
                                "[SLG-WE670] 未启用（preview 继续跑 MU101→MU201 单方面；MU201 不开火）：{e}"
                            );
                            println!("{msg}");
                            self.push_log(msg);
                            None
                        }
                    }
                }
                _ => {
                    let msg = "[SLG-WE670] 未启用（preview 继续跑 MU101→MU201 单方面；MU201 不开火）：取不到 MU101 的真实模型包围球或双方 CombatStats".to_owned();
                    println!("{msg}");
                    self.push_log(msg);
                    None
                }
            }
        } else {
            None
        };
        self.debug_m2approach = Some(M2ApproachDemo {
            gunfight,
            heavy,
            preview,
            real_judge,
            suppress_placeholder_damage: false,
            preview_finished: false,
            owner_idx,
            target_idx,
            unit,
            task,
            target_pos,
            target_forward,
            frames: 0,
            initial_dist,
            command_logged: false,
            next_trace: 1,
            state1_entered_frame: None,
            state2_entered_frame: None,
            state1_entered_at: None,
            state2_entered_at: None,
            state1_entries: 0,
            state2_entries: 0,
            reengage_count: 0,
            last_state1_entered_frame: None,
            last_state2_entered_frame: None,
            last_reengage_frame: None,
            logged_state1: false,
            logged_state2: false,
            handoff_frames_state1: 0,
            handoff_frames_state2: 0,
            bridge_calls: 0,
            bridge_fired_at: None,
            task_done: false,
            target_died_at: None,
            we200_kill_fx: None,
            finish_done: false,
            cam_wide: false,
            min_dist: initial_dist,
            max_s: 0.0,
            weapon,
            ef_return_fire,
            logged_ef_kill_freeze: false,
            ef_duel_suppress_mu101: false,
            logged_ef_duel_suppress: false,
            logged_preview_turret_overlay: false,
        });
    }

    /// docs/245（**仅 preview=true**）：MU201 槽0 WE670 还击 MU101 的每 tick 驱动。
    ///
    /// 与 WE200 同序（docs/230/232 的 4847C0→479090→479B50→478A80 链），只是 owner/target 反过来：
    /// ① 先推进**已存在**的 WE670 弹体（每 tick；线段-MU101 真实包围球近似命中 → `4751E0` 扣
    ///    `M1Unit.hp`，MU101 的 HP 与 `alive` 是唯一 HP 源）；② 再驱动一次参数化火控
    ///    （`ProfileFireControl::tick`：冷却递减 + 提前量二分 + 预热门 + 冷却/掩码/管数门 + 3 管
    ///    同帧齐装 + 479B50 射程/角度门 + 478A80 燃料门）；成功候选在本 tick 末尾生成弹体。
    ///
    /// MU101 移动：目标位置/朝向/速度取自 3D 实例当前帧与移动子集（**速度不写 0**，WE670 的
    /// 提前量二分 `+216=8s` 才有意义）。MU101 被击毁 → 记 `killed_at/killed_world`（预览结束
    /// 由上层 `preview_finished` 语义处理，仍在 MU101 真实世界矩阵处播 `oe338A` 1.0s）。
    ///
    /// 明确近似（docs/245 §7）：`+301..304 → +24` 的落点未逐字段闭合 → **不转炮塔**（`479560`
    /// 直通，射击只用 muzzle 帧世界矩阵）；`E+68/E+72` 对 PI2001 是 RNG 依赖 → 确定性替代并如实
    /// 标注；碰撞仍是线段-包围球（非 CShot 几何）。
    #[cfg(feature = "debug-tools")]
    fn debug_ef_return_fire_step(&mut self, demo: &mut M2ApproachDemo, dt: f32) {
        let owner_idx = demo.target_idx; // MU201（射击方，静止）
        let target_idx = demo.owner_idx; // MU101（被还击方，移动）
        if !demo.preview {
            return;
        }
        // docs/258：抽成**共用实现** —— preview 路线（docs/245）逐字节不变（`verbose=true`，
        // 逐帧/每候选/周期汇总日志全保留；`fire_gate=false` 不加任何门）；默认可玩流程真实对走
        // 同一份 impl（`verbose=false`，只留事件级；`fire_gate=true` 只在可命中几何后启用火控）。
        let drive = EfReturnFireDrive {
            shooter_mu: M2APPROACH_TARGET.to_owned(),
            mover_mu: M2APPROACH_OWNER.to_owned(),
            owner_idx,
            target_idx,
            frames: demo.frames,
            target_speed: demo.unit.s,
            target_dist: demo.task.dist,
            target_forward: demo.target_forward,
            mover_world_rows: m2approach_unit_world_rows(&demo.unit),
            verbose: true,
            fire_gate: false,
            // docs/286：preview 的 owner 恒 MU201（PI2001 → 0x2001）；不经过 489E50 → handoff 恒真。
            owner_type: super::weapon::OWNER_TYPE_MU201,
            handoff: true,
        };
        self.ef_return_fire_step(&mut demo.ef_return_fire, drive, dt);
    }

    /// docs/258：WE670 还击的**共用驱动**（preview 与默认可玩流程真实对同一份实现）。
    ///
    /// `drive.verbose=false` 时只打事件级日志（setup 在调用方、火控门打开、首次进射程门、
    /// 每发 FIRE/HIT、击毁），逐帧/每候选/周期汇总全部跳过 —— 默认局 3600 帧不会被日志拖垮 fps。
    /// `drive.fire_gate=true`（仅默认局）时，火控 `fc.tick`（冷却/预热/瞄准/候选/发弹）只在
    /// MU101 进入**可命中几何**之后才运行：某个真实 muzzle 世界位置到 MU101 真实包围球表面的
    /// 最短距离 ≤ WE670 真实 `max_range`（4000，真值未改）。门关时**不开火、不耗燃料、不耗冷却**；
    /// **已发弹体照常推进**（上一 tick 发出的不受影响）。preview `fire_gate=false` → 一位不改。
    #[cfg(feature = "slg-real")]
    fn ef_return_fire_step(
        &mut self,
        slot: &mut Option<EfReturnFire>,
        drive: EfReturnFireDrive,
        dt: f32,
    ) {
        let owner_idx = drive.owner_idx; // MU201（射击方，静止）
        let target_idx = drive.target_idx; // MU101（被还击方，移动）
        let verbose = drive.verbose;
        // docs/286：日志里的双方名字来自 drive（默认 MU201/MU101 逐字不变；MU202→MU100 时如实标注）。
        let shooter = drive.shooter_mu.as_str();
        let mover = drive.mover_mu.as_str();
        let other_weapon_note: String = if drive.mover_mu == "MU101" {
            "MU101 的 WE200 另一本账".to_owned()
        } else {
            format!("{} 的武器另计", drive.mover_mu)
        };
        let kill_dmg_note = if drive.mover_mu == "MU101" {
            "4751E0 f32 345/发"
        } else {
            "4751E0 f32 按该目标 CombatStats 真值/发"
        };
        // MU201 世界矩阵：3D 实例当前帧（静止；读不到才用 M1Unit.matrix 兜底）。
        let owner_rows = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_world_rows(&drive.shooter_mu))
            .unwrap_or(self.units[owner_idx].matrix);
        // MU101 世界矩阵：移动子集每 tick 写进 3D 实例（读不到才用移动态拼）。
        let target_rows = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_world_rows(&drive.mover_mu))
            .unwrap_or(drive.mover_world_rows);
        let target_pos = [target_rows[12], target_rows[13], target_rows[14]];
        let target_forward = [target_rows[8], target_rows[9], target_rows[10]];
        // MU101 真实速度（这一 tick 的真实位移速度；默认局冻结后是 0，preview 是移动子集当前 s）。
        let target_speed = drive.target_speed;
        let mu101_alive = self.units[target_idx].alive;
        let mu201_alive = self.units[owner_idx].alive;
        // MU101 真实包围球（每 tick 重算：MU101 在动）。
        let sphere_now = self
            .real3d
            .as_ref()
            .and_then(|r| r.debug_unit_bounding_sphere(&drive.mover_mu));
        let mut ended_lines: Vec<String> = Vec::new();
        let mut hit_lines: Vec<String> = Vec::new();
        let mut fire_lines: Vec<String> = Vec::new();
        let mut tick_lines: Vec<String> = Vec::new();
        let mut new_candidates: Vec<(usize, [f32; 3], [f32; 3], u16, u64, bool)> = Vec::new();
        let mut sfx_events: Vec<SlgSfxEvent> = Vec::new();
        let mut kill_now: Option<(f32, [f32; 16], i64)> = None;
        let mut tier_log: Option<String> = None;
        let mut periodic_log: Option<String> = None;
        let battle_elapsed = self.battle_elapsed;
        let frames = drive.frames;
        let mut fuel_after_write: Option<i64> = None;
        if let Some(ef) = slot.as_mut() {
            if let Some(sb) = sphere_now {
                ef.target_sphere = super::weapon_shot::TargetSphere { center: sb.center, radius: sb.radius };
            }
            // ---- ① 推进已存在弹体 ----
            if ef.shots.active_count() > 0 {
                use super::weapon_shot::ShotTargetState;
                let mut tgt_state = ShotTargetState {
                    alive: mu101_alive,
                    sphere: ef.target_sphere,
                    hp: self.units[target_idx].hp,
                    max_hp: self.units[target_idx].max_hp,
                };
                let hits = ef.shots.advance(
                    dt,
                    frames,
                    0, // WE670 只在 preview 驱动（不是 MU101 的 489E50 状态动作帧）
                    &mut tgt_state,
                    &ef.damage_gate,
                    None,
                );
                let hp_after = tgt_state.hp.max(0);
                self.units[target_idx].hp = hp_after;
                if !tgt_state.alive && self.units[target_idx].alive {
                    self.units[target_idx].alive = false;
                    self.units[target_idx].target_mu = None;
                    self.aw_lost = self.aw_lost.saturating_add(1);
                    ef.killed_at = Some(battle_elapsed);
                    ef.killed_world = Some(target_rows);
                    ef.killed_frame = Some(frames);
                    kill_now = Some((battle_elapsed, target_rows, hp_after));
                }
                for h in &hits {
                    ef.last_hit_dmg = Some(h.dmg);
                    ef.last_hit_frame = Some(frames);
                    hit_lines.push(format!(
                        "[SLG-WE670 t={:.2}s f={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | 线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；{mover} 真实模型包围球 debug 近似，非原版 CShot 几何）| 4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| {mover} HP {}→{} gate={} hpApplied={} killed={} | E+68/E+72 非确定（PI2001 v17=0.05，约 94.9% 得 1/1；本子集确定性替代）",
                        battle_elapsed,
                        frames,
                        h.shot_id,
                        h.slot,
                        h.barrel,
                        h.age,
                        h.speed,
                        h.traveled,
                        h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                        h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                        h.target_center[0], h.target_center[1], h.target_center[2],
                        h.target_radius,
                        h.self_radius,
                        h.closest_distance,
                        h.hp_ratio,
                        h.v53,
                        h.sp_ratio_a564,
                        h.power,
                        h.attack_a988,
                        h.a964,
                        h.e68,
                        h.e72,
                        ef.target_coeffs.sp_ratio_t564,
                        ef.target_coeffs.armor_t948,
                        ef.target_coeffs.defense_t980,
                        ef.target_coeffs.t952,
                        h.raw,
                        h.dmg,
                        h.hp_before,
                        h.hp_after,
                        h.gate_open,
                        h.hp_applied,
                        h.killed,
                    ));
                    let fseq = ef.fx.record_hit(
                        h.shot_id,
                        h.hit_pos,
                        h.dir,
                        h.barrel as u8,
                        frames,
                        battle_elapsed,
                    );
                    sfx_events.push(SlgSfxEvent::We670Hit);
                    hit_lines.push(format!(
                        "[SLG-WE670-FX] t={:.2}s f={} HIT shot={} barrel={}｜命中 CEffect={}（EFSm2Nm #70 → EffectsA #70=oe070A.tbl → Effect0/1/2，表总寿命 1.31s）｜锚点 hitPos=({:.3},{:.3},{:.3})（弹体线段-球真实命中点）dir=({:.3},{:.3},{:.3})｜记录 #{}，activeHits={}｜同 tick 入队 [SLG-WE670-SFX] hit05（SE60，与 WE200 同一 SE 池）",
                        battle_elapsed,
                        frames,
                        h.shot_id,
                        h.barrel,
                        super::weapon::WE670_HIT_CEFFECT,
                        h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                        h.dir[0], h.dir[1], h.dir[2],
                        fseq,
                        ef.fx.hits.len(),
                    ));
                }
                let total_ends = ef.shots.end_log.len();
                let mut from = ef.logged_ends.min(total_ends);
                while from < total_ends {
                    let (id, end) = ef.shots.end_log[from];
                    from += 1;
                    let sh = ef.shots.shots.iter().find(|s| s.id == id);
                    ended_lines.push(format!(
                        "[SLG-WE670 t={:.2}s f={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（射程/寿命/目标死亡；不结算伤害）",
                        battle_elapsed,
                        frames,
                        id,
                        end.label(),
                        sh.map_or(0.0, |s| s.age),
                        sh.map_or(0.0, |s| s.traveled),
                        sh.map_or(0.0, |s| s.pos[0]),
                        sh.map_or(0.0, |s| s.pos[1]),
                        sh.map_or(0.0, |s| s.pos[2]),
                        end.label(),
                    ));
                }
                ef.logged_ends = total_ends;
            }
            // ---- ② 驱动火控（MU101 存活且 MU201 存活时；MU101 死后不再开火）----
            // docs/286：`drive.handoff` 是 MU202 的 `489E50` 交接门（state1/2 动作帧才 true）；
            // MU201 的静止还击 / preview 恒 true → 逐字节不变。
            if mu101_alive && mu201_alive && drive.handoff {
                use super::weapon::{
                    frame_pose, mat4_mul, ProfileTickInputs, WE670_MUZZLE_FRAMES,
                    WE670_TURRET_FRAME,
                };
                // docs/286：owner_type 来自 drive（MU201/MU202 同 PI2001 → 0x2001）。
                let turret_local = ef
                    .skeleton
                    .get(WE670_TURRET_FRAME)
                    .expect("m2approach_build_ef_return_fire 已校验 turret 帧存在");
                let muzzle_locals = [
                    ef.skeleton
                        .get(WE670_MUZZLE_FRAMES[0])
                        .expect("已校验 muzzle01_1 帧存在"),
                    ef.skeleton
                        .get(WE670_MUZZLE_FRAMES[1])
                        .expect("已校验 muzzle01_2 帧存在"),
                    ef.skeleton
                        .get(WE670_MUZZLE_FRAMES[2])
                        .expect("已校验 muzzle01_3 帧存在"),
                ];
                let turret_world = mat4_mul(&turret_local, &owner_rows);
                let muzzle_worlds = [
                    mat4_mul(&muzzle_locals[0], &owner_rows),
                    mat4_mul(&muzzle_locals[1], &owner_rows),
                    mat4_mul(&muzzle_locals[2], &owner_rows),
                ];
                let src_coeffs = self.units[owner_idx].combat.as_ref().map(|oc| {
                    super::weapon_shot::We200SourceCoeffs {
                        sp_ratio_a564: oc.sp_ratio,
                        a960: oc.a960,
                        a964: oc.a964,
                        a968: oc.a968,
                        attack_a988: oc.attack,
                    }
                });
                let rng_sum = src_coeffs.map_or(0.0, |c| c.a968 + c.a960 + c.sp_ratio_a564);
                // docs/258：**默认局火控门**（preview `fire_gate=false` → 恒 open，一位不改）。
                // 可命中几何 = 某个真实 muzzle 世界位置到 MU101 真实包围球表面的最短距离
                // ≤ WE670 真实 `max_range`（4000 真值；不改弹体 `traveled >= max_range` 的失效口径）。
                // 门关 → `fire_gate_closed=true`：478A80 的发弹提交被拒（`FireReject::FireGate`：
                // 不扣燃料、不写冷却、不生成弹体）；预热/冷却/瞄准/转塔照常与原版同拍，
                // 已发弹体在上面 ① 照常推进。
                let mut fire_gate_open = true;
                if drive.fire_gate {
                    let sphere = ef.target_sphere;
                    let mut best_surface = f32::INFINITY;
                    for m in &muzzle_worlds {
                        let d = super::r#move::len3([
                            m[12] - sphere.center[0],
                            m[13] - sphere.center[1],
                            m[14] - sphere.center[2],
                        ]) - sphere.radius;
                        if d < best_surface {
                            best_surface = d;
                        }
                    }
                    fire_gate_open = best_surface <= super::weapon::WE670.max_range;
                    if fire_gate_open && !ef.logged_fire_gate {
                        ef.logged_fire_gate = true;
                        tick_lines.push(format!(
                            "[SLG-WE670 t={:.2}s f={}] 火控门打开：{} 已进入可命中几何（真实 muzzle→{} 真实包围球表面最短距离 {:.2} ≤ WE670 真实 max_range {:.1}）→ 启用 WE670 火控（此前不开火、不耗燃料、不耗冷却）",
                            battle_elapsed,
                            frames,
                            drive.mover_mu,
                            drive.mover_mu,
                            best_surface,
                            super::weapon::WE670.max_range,
                        ));
                    }
                }
                let inputs = ProfileTickInputs {
                    turret: frame_pose(&turret_world),
                    muzzles: muzzle_worlds.iter().map(frame_pose).collect(),
                    target: super::weapon::WeaponTarget {
                        pos: target_pos,
                        speed: target_speed,
                        forward: target_forward,
                        class_selector: ef.target_class_selector,
                        target_1192_positive: mu101_alive,
                    },
                    // docs/277 §1.3：owner_type = unit+432 = pilot id 数字；MU201/MU202 = PI2001 → 0x2001。
                    // docs/286：来自 drive（默认/preview 恒 OWNER_TYPE_MU201 = 0x2001）。
                    owner_type: drive.owner_type,
                    paused_448: false,
                    paused_452: false,
                    special_weapon64: false, // WE670 +64=0x670 != ctx+24=0x104
                    fuel: self.units[owner_idx].fuel,
                    fire_gate_closed: !fire_gate_open,
                    owner_rng_threshold_sum: rng_sum,
                };
                let was_first = ef.stats.driven_ticks == 0;
                ef.owner_type_used = drive.owner_type;
                let tick = ef.fc.tick(&inputs, dt);
                if tick.fuel_after != tick.fuel_before {
                    fuel_after_write = Some(tick.fuel_after);
                }
                ef.stats.record_parts(
                    tick.reloaded,
                    tick.reload_block,
                    &tick.candidates,
                    0,
                    frames,
                );
                if was_first {
                    ef.next_periodic_log_frame = frames + M2APPROACH_TRACE_EVERY;
                    ef.logged_first_drive = true;
                    // docs/258：逐字段诊断行**仅 preview**（逐字不变）；默认局 `verbose=false`。
                    if verbose {
                    tick_lines.push(format!(
                        "[SLG-WE670 t={:.2}s f={}] 首次驱动（preview 真机实物：MU201 静止 / MU101 移动）：合并 tick=478690 入口冷却递减 + 一次 479090；\
                         MU201 世界矩阵 pos=({:.3},{:.3},{:.3}) F=({:.4},{:.4},{:.4})；turret=({:.3},{:.3},{:.3}) muzzle0/1/2=({:.3},{:.3},{:.3})/({:.3},{:.3},{:.3})/({:.3},{:.3},{:.3})；\
                         MU101 target pos=({:.3},{:.3},{:.3}) speed={:.3}（**真实速度，不写 0**）F=({:.4},{:.4},{:.4})；aim=({:.3},{:.3},{:.3}) lead_t={:.4}s（10 次二分，上界 +216=8s）；\
                         cooldown={:.4} preheat={:.4} timers={:?} fuel={}（MU201 unit+548）| E+68/E+72 非确定（PI2001 v17={:.2}）：本子集按 94.9% 的 else 分支确定性替代 1/1 → 345/发；5.1% 可能的 34 未建模 | 起手距离 {:.2} > 4000 → 射程门拒（不开火）",
                        battle_elapsed,
                        frames,
                        inputs.turret.pos[0], inputs.turret.pos[1], inputs.turret.pos[2],
                        drive.target_forward[0], drive.target_forward[1], drive.target_forward[2],
                        inputs.turret.pos[0], inputs.turret.pos[1], inputs.turret.pos[2],
                        inputs.muzzles[0].pos[0], inputs.muzzles[0].pos[1], inputs.muzzles[0].pos[2],
                        inputs.muzzles[1].pos[0], inputs.muzzles[1].pos[1], inputs.muzzles[1].pos[2],
                        inputs.muzzles[2].pos[0], inputs.muzzles[2].pos[1], inputs.muzzles[2].pos[2],
                        target_pos[0], target_pos[1], target_pos[2],
                        target_speed,
                        target_forward[0], target_forward[1], target_forward[2],
                        tick.aim[0], tick.aim[1], tick.aim[2],
                        tick.lead_time,
                        tick.cooldown_after,
                        tick.preheat_after,
                        tick.timers_after,
                        tick.fuel_after,
                        rng_sum,
                        drive.target_dist,
                    ));
                    }
                }
                if ef.first_in_range_frame.is_none() && tick.candidates.iter().any(|c| c.reject.is_none()) {
                    ef.first_in_range_frame = Some(frames);
                    ef.first_in_range_dist = Some(drive.target_dist);
                    // docs/258：**事件级**（preview 与默认局都打；默认局的「首次进入射程门」证据）。
                    tick_lines.push(format!(
                        "[SLG-WE670 t={:.2}s f={}] 首次进入 WE670 射程门（{mover} 真实接近到 ≤4000；射程用炮塔帧 {} 到 {mover} 距离算）：dist={:.2}；此后按 +168=2.0s 冷却齐射（3 管同帧）",
                        battle_elapsed,
                        frames,
                        WE670_TURRET_FRAME,
                        drive.target_dist,
                    ));
                }
                for c in &tick.candidates {
                    if c.reject.is_some() {
                        match c.reject {
                            Some(super::weapon::RejectReason::Range) => ef.rejected_range += 1,
                            Some(super::weapon::RejectReason::Angle) => ef.rejected_angle += 1,
                            _ => {}
                        }
                    }
                    // docs/258：逐候选诊断行**仅 preview**（逐字不变）；默认局 `verbose=false` 不打。
                    if verbose {
                    tick_lines.push(format!(
                        "[SLG-WE670 t={:.2}s f={}] slot={} barrel={} θ={:.4}° tol={:.4}° would_fire={} reject={} | muzzlePos=({:.3},{:.3},{:.3}) aim=({:.3},{:.3},{:.3}) range={:.2}（门 [1000,4000]）| cooldown={:.4} (cd_eval={:.4}) preheat={:.4} timers={:?} | dirRaw=({:.4},{:.4},{:.4}) fireDir≈({:.4},{:.4},{:.4}) spread=±{:.4}°（确定性近似样本，非原版 RNG 序列）| fired={} fireReject={} fuel {}→{} E+68={} E+72={} rngCertain={} rngSubstituted={}",
                        battle_elapsed,
                        frames,
                        c.slot,
                        c.barrel,
                        c.theta_deg,
                        c.tolerance_deg,
                        c.would_fire,
                        c.reject.map_or("none", |r| r.label()),
                        c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                        c.aim[0], c.aim[1], c.aim[2],
                        c.range,
                        tick.cooldown_after,
                        c.cooldown_at_eval,
                        tick.preheat_after,
                        tick.timers_after,
                        c.dir_raw[0], c.dir_raw[1], c.dir_raw[2],
                        c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                        (c.spread_az_rad.abs() + c.spread_el_rad.abs()).to_degrees(),
                        c.fired,
                        c.fire_reject.map_or("none", |r| r.label()),
                        c.fuel_before,
                        c.fuel_after,
                        c.e68,
                        c.e72,
                        c.rng_flags_certain,
                        c.rng_substituted,
                    ));
                    }
                    if c.fired {
                        let frame_id = ef
                            .skeleton
                            .index_of(WE670_MUZZLE_FRAMES[c.barrel.min(2)])
                            .unwrap_or(0);
                        new_candidates.push((
                            c.barrel,
                            c.fire_dir,
                            c.muzzle_pos,
                            frame_id,
                            c.e68 as u64 * 10 + c.e72 as u64,
                            c.rng_substituted,
                        ));
                        fire_lines.push(format!(
                            "[SLG-WE670 t={:.2}s f={} FIRE] slot=0 barrel={} muzzleFrame={} muzzleFrameId={} muzzlePos=({:.4},{:.4},{:.4}) dir=({:.6},{:.6},{:.6})（spread={:.4}° 确定性替代）up=({:.3},{:.3},{:.3}) | E: weaponType=0x{:04X} mask=0x{:X} power={:.1} fuelCost={} speed={:.1} maxAge={:.3}s range={:.1} minRange={:.1} E+68={} E+72={}（PI2001 非确定：约 94.9% 得 1/1）| {shooter} fuel {}→{}（-5；{other_weapon_note}）",
                            battle_elapsed,
                            frames,
                            c.barrel,
                            WE670_MUZZLE_FRAMES[c.barrel.min(2)],
                            frame_id,
                            c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                            c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                            (c.spread_az_rad.abs() + c.spread_el_rad.abs()).to_degrees(),
                            c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                            super::weapon::WE670.code,
                            super::weapon::WE670.class_mask,
                            super::weapon::WE670.power,
                            super::weapon::WE670.fuel_cost,
                            super::weapon::WE670.bullet_speed,
                            super::weapon::WE670.lead_max,
                            super::weapon::WE670.max_range,
                            super::weapon::WE670.min_range,
                            c.e68,
                            c.e72,
                            c.fuel_before,
                            c.fuel_after,
                        ));
                    }
                }
                // 生成弹体（本 tick 末尾，age=0；下一 tick 起前进）。
                for (barrel, _dir, _mp, frame_id, _ej, _subst) in &new_candidates {
                    let cand = tick
                        .candidates
                        .iter()
                        .find(|c| c.barrel == *barrel && c.fired);
                    let Some(cand) = cand else { continue };
                    let Some(src) = src_coeffs else { continue };
                    let spawned = ef.shots.spawn_from_profile_candidate(
                        cand,
                        frames,
                        &super::weapon::WE670,
                        &src,
                        &ef.target_coeffs,
                        *frame_id,
                    );
                    if let Some(id) = spawned {
                        let fseq = ef.fx.record_muzzle(
                            id,
                            cand.muzzle_pos,
                            cand.fire_dir,
                            cand.muzzle_up,
                            cand.barrel as u8,
                            frames,
                            battle_elapsed,
                        );
                        sfx_events.push(SlgSfxEvent::We670Fire);
                        fire_lines.push(format!(
                            "[SLG-WE670-FX] t={:.2}s f={} FIRE shot={} barrel={}｜枪口 CEffect={}（EFSm2Nm #101 → EffectsA #101=oe101A.tbl → Effect0..5，表总寿命 0.466s）｜锚点 muzzlePos=({:.3},{:.3},{:.3})（真实骨架 muzzle01_{} 世界位置）dir=({:.3},{:.3},{:.3})｜记录 #{}，activeMuzzles={}｜同 tick 入队 [SLG-WE670-SFX] fire02（SE36/seb_0502.wav）",
                            battle_elapsed,
                            frames,
                            id,
                            cand.barrel,
                            super::weapon::WE670_MUZZLE_CEFFECT,
                            cand.muzzle_pos[0], cand.muzzle_pos[1], cand.muzzle_pos[2],
                            cand.barrel + 1,
                            cand.fire_dir[0], cand.fire_dir[1], cand.fire_dir[2],
                            fseq,
                            ef.fx.muzzles.len(),
                        ));
                    }
                }
                // docs/258：周期汇总**仅 preview**（默认局 `verbose=false` → 事件级，避免 fps 崩）。
                if verbose && (frames == ef.next_periodic_log_frame || frames > ef.next_periodic_log_frame) {
                    ef.next_periodic_log_frame = frames + M2APPROACH_TRACE_EVERY;
                    let st = &ef.stats;
                    periodic_log = Some(format!(
                        "[SLG-WE670 t={:.2}s f={} 周期汇总] MU201 槽0 WE670：driven={} reload={}（门：preheat={} cooldown={} mask={} barrel={} paused={}）候选={} would_fire={} 分管[{},{},{}] 拒：range={} angle={} outer={} | 实弹={} 命中={} 扣血={} 公式伤害={} 燃料={}（MU201）| MU101 HP {}/{} dist={:.1} | fx: muzzle={} hit={}",
                        battle_elapsed,
                        frames,
                        st.driven_ticks,
                        st.reloads,
                        st.preheat_blocked_ticks,
                        st.cooldown_blocked_gates,
                        st.class_blocked_gates,
                        st.barrel_blocked_gates,
                        st.paused_ticks,
                        st.candidate_attempts,
                        st.would_fire,
                        st.would_fire_barrel[0],
                        st.would_fire_barrel[1],
                        st.would_fire_barrel_2,
                        ef.rejected_range,
                        ef.rejected_angle,
                        st.rejected_outer,
                        ef.shots.spawned,
                        ef.shots.hits,
                        ef.shots.hit_damage_total,
                        ef.shots.hit_formula_damage_total,
                        tick.fuel_after,
                        self.units[target_idx].hp,
                        self.units[target_idx].max_hp,
                        drive.target_dist,
                        ef.fx.muzzle_spawned,
                        ef.fx.hit_spawned,
                    ));
                }
            }
            ef.fx.prune(battle_elapsed);
        }
        if let Some(f) = fuel_after_write {
            self.units[owner_idx].fuel = f;
        }
        for l in ended_lines
            .into_iter()
            .chain(hit_lines)
            .chain(fire_lines)
            .chain(tick_lines)
        {
            println!("{l}");
            self.push_log(l);
        }
        if let Some(l) = periodic_log {
            println!("{l}");
            self.push_log(l);
        }
        if let Some(l) = tier_log.take() {
            println!("{l}");
            self.push_log(l);
        }
        for e in sfx_events {
            self.push_sfx_event(e);
        }
        if let Some((t, world, hp)) = kill_now {
            let pos = [world[12], world[13], world[14]];
            let rows_txt = world
                .iter()
                .map(|v| format!("{v:.6}"))
                .collect::<Vec<_>>()
                .join(",");
            let msg = format!(
                "[SLG-WE670 t={:.2}s f={}] KILL：{mover} 被 {shooter} 槽0 WE670「电磁轨道炮」命中击毁（HP {}→0；真实普通武器链 4847C0→479090→479B50→478A80→结构体弹体→线段-{mover}真实包围球近似→{kill_dmg_note}；**不是** 0x1002 bridge）｜锚点 = {mover} 阵亡当 tick 的真实世界矩阵 pos=({:.3},{:.3},{:.3}) world=[{}]｜击毁 FX=SLG_EFFECT_DESTROY_MinimumExplosion008（EFSm2Nm #338 → EffectsA #338=oe338A.tbl → Effect0 oe338A01.mox，表 total 1.0s；**不复用 oe050A**）｜预览结束语义见 [SLG-PREVIEW]（last_code/outcome 保持 None，不结算原版胜负）",
                t, frames, hp, pos[0], pos[1], pos[2], rows_txt
            );
            println!("{msg}");
            self.push_log(msg);
        }
    }

    /// docs/227（仅 debug-tools）：`--cam-script m2approach` 初始观测机位（frame 3，任务开跑前）。
    /// 两舰 au 距离 ~19043：先给 MU101 追尾近景（看清起点舰体）；`dist ≤ 4500` 后由 step 自动切
    /// 过肩双舰取景（相机在 MU101 后上方、沿 MU101→MU201 方向看；MU101 大而清、MU201 同框）。
    /// 仅 debug 取景，不改默认相机。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2approach_view(&mut self) {
        let route = match self.debug_m2approach.as_ref() {
            Some(d) if d.real_judge => "m2realjudge",
            Some(d) if d.preview => "preview",
            Some(d) if d.gunfight => "m2gunfight",
            _ => "m2approach",
        };
        if self.debug_m2approach.is_none() {
            let line = "[SLG-CAM] m2approach：规则层演示未启用，跳过观测机位（不改相机）".to_owned();
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        let initial_dist = self.debug_m2approach.as_ref().map_or(0.0, |d| d.initial_dist);
        let view = {
            let Some(r3d) = self.real3d.as_mut() else {
                let line = format!("[SLG-CAM] {route}：真实 3D 未加载，跳过观测机位（不改相机）");
                println!("[SLG] {line}");
                self.push_log(line);
                return;
            };
            r3d.debug_frame_m2approach_chase(M2APPROACH_OWNER)
        };
        match view {
            Some(v) => {
                let line = format!(
                    "[SLG-CAM] {route} 初始观测机位（追踪 MU101 近景）：yaw={:.0}° pitch={:.0}° d={:.1} target=({:.1},{:.1},{:.1}) NDC x[{:.3},{:.3}] y[{:.3},{:.3}]；\
                     两舰初始 au 距离 {:.1}；>{:.0} 时追踪 MU101 近景，≤{:.0} 后每帧过肩双舰取景（相机在 MU101 后上方、沿 MU101→MU201 方向：MU101 大而清、MU201 同框；仅 debug 取景）",
                    v.yaw_deg, v.pitch_deg, v.dist, v.target[0], v.target[1], v.target[2],
                    v.ndc_bounds[0], v.ndc_bounds[1], v.ndc_bounds[2], v.ndc_bounds[3],
                    initial_dist, M2APPROACH_WIDE_FROM, M2APPROACH_WIDE_FROM
                );
                println!("[SLG] {line}");
                self.push_log(line);
                if let Some(d) = self.debug_m2approach.as_mut() {
                    d.cam_wide = false;
                }
            }
            None => {
                let line = format!(
                    "[SLG-CAM] {route}：找不到 MU101 的 3D 实例或其世界包围盒非法，跳过初始观测机位（不改相机）"
                );
                println!("[SLG] {line}");
                self.push_log(line);
            }
        }
    }

    /// docs/227（仅 debug-tools）：`--cam-script m2approach` 每 tick（由 `step_units` 在 m2approach 模式接管）：
    /// 1. `489E50` 状态机（→ `47DBB0` / `47E0B0` / `47E170`；`4847C0` 只计数）；
    /// 2. `47EAA0` 宏观步：y 夹 + `455C20` 普通分支（旧速度位移）+ `0x1000` 类燃料；
    /// 3. 同步 `M1Unit.pos/matrix/fuel` 与 3D 实例世界矩阵（3D 渲染能看到 MU101 移动/转向）；
    /// 4. debug 取景（追踪 MU101 ↔ 过肩双舰取景）；
    /// 5. 状态 2 动作帧且真实距离门 (1000,4000) 命中时，显式调既有 `step_beam_unit`（debug bridge，仅一次）。
    #[cfg(feature = "debug-tools")]
    fn debug_m2approach_step(&mut self, dt: f32) {
        use super::r#move::{
            advance_motion_47eaa0, tick_489e50, MoveMode, MoveTarget, TaskAction, TaskState,
        };
        let Some(mut demo) = self.debug_m2approach.take() else {
            return;
        };
        let owner_idx = demo.owner_idx;
        let target_idx = demo.target_idx;
        let gunfight = demo.gunfight;
        let heavy = demo.heavy;
        // docs/241：preview 路线的日志标签用 "preview"（只影响文案；旧路线保持原文）。
        let preview = demo.preview;
        // docs/251：`m2realjudge` 独立标签（用于“仅本路线”的日志文案；数值/时序与 preview 同源）。
        let real_judge = demo.real_judge;
        // docs/252：`m2realjudgeloss` 是 realjudge + 占位压制，日志标签单独标出来（数值/时序同源）。
        let route = if demo.suppress_placeholder_damage {
            "m2realjudgeloss"
        } else if real_judge {
            "m2realjudge"
        } else if preview {
            "preview"
        } else if heavy {
            "m2heavy"
        } else if gunfight {
            "m2gunfight"
        } else {
            "m2approach"
        };
        // 0x1002 切片可能扣过燃料（两笔 800）→ 以 M1Unit.fuel 为准读回；47EAA0 再按 #118=15/1000 扣油。
        demo.unit.fuel = self.units[owner_idx].fuel;
        demo.frames += 1;
        let target = MoveTarget {
            pos: demo.target_pos,
            speed: 0.0, // MU201 静止（M1 占位单位无速度字段；au 帧无运动）
            forward: demo.target_forward,
            valid: self.units[target_idx].alive,
            flag_48: 0.0, // docs/227 §4：target+48 语义未证 → 只走 near=800 条件
        };
        // docs/245（**仅 preview=true**）：MU101 被 MU201 槽0 WE670 击毁后，冻结 489E50 移动子集
        // （原版会走 `47E170` 失效路径刹车，本子集直接停在阵亡位姿），避免"已阵亡的舰还在飞"。
        // preview=false 时 `ef_return_fire` 恒 None → 本段一行不执行。
        let ef_killed_mu101 = demo.preview
            && demo
                .ef_return_fire
                .as_ref()
                .is_some_and(|ef| ef.killed_at.is_some());
        let step = if ef_killed_mu101 {
            if !demo.logged_ef_kill_freeze {
                demo.logged_ef_kill_freeze = true;
                let msg = format!(
                    "[SLG-WE670 t={:.2}s f={}] MU101 已被 MU201 槽0 WE670 击毁 → 死亡后停止驱动 489E50 移动子集（原版会走 47E170 失效路径刹车并 return 1；本子集直接冻结在阵亡位姿，不再写 pos/rot/速度）；MU101 仍保留其真实世界矩阵作为 oe338A 击毁爆炸的锚点；预览结束语义见 [SLG-PREVIEW]（last_code/outcome/win 保持 None）",
                    self.battle_elapsed, demo.frames
                );
                println!("[SLG] {msg}");
                self.push_log(msg);
            }
            super::r#move::TaskStep {
                action: super::r#move::TaskAction::Brake,
                done: true,
                handoff: false,
                transition: None,
            }
        } else {
            tick_489e50(&mut demo.task, &mut demo.unit, &target, dt)
        };
        // 0.1s 决策节拍里的状态迁移（日志 + 时刻统计）。
        if let Some(new_state) = step.transition {
            let t = self.battle_elapsed;
            let msg = format!(
                "[SLG-MOVE t={:.2}s f={}] 0.1s节拍状态迁移 → state {} {}（本 tick 由节拍前状态执行动作；task+64 dist={:.2}；task+8 余 {:.4}s）",
                t,
                demo.frames,
                new_state.code(),
                new_state.label(),
                demo.task.dist,
                demo.task.clock
            );
            println!("[SLG] {msg}");
            self.push_log(msg);
            match new_state {
                TaskState::Transition => {
                    demo.state1_entries += 1;
                    demo.last_state1_entered_frame = Some(demo.frames);
                    if demo.state1_entered_frame.is_none() {
                        demo.state1_entered_frame = Some(demo.frames);
                        demo.state1_entered_at = Some(t);
                    }
                }
                TaskState::AttackRun => {
                    demo.state2_entries += 1;
                    demo.last_state2_entered_frame = Some(demo.frames);
                    if demo.state2_entered_frame.is_none() {
                        demo.state2_entered_frame = Some(demo.frames);
                        demo.state2_entered_at = Some(t);
                    }
                }
                TaskState::Approach => {
                    // docs/234：state2 飞离 ≥4000 → 真实 state0（回转再接近）。
                    demo.reengage_count += 1;
                    demo.last_reengage_frame = Some(demo.frames);
                }
            }
            // docs/234：m2gunfight 多轮回转的显式日志（仅新路线；旧 m2approach 不打印这些行）。
            if gunfight {
                let pass = demo.reengage_count + 1;
                let extra = match new_state {
                    TaskState::Transition if demo.state1_entries >= 2 => format!(
                        "[SLG-MOVE t={:.2}s f={}] {route} 再次接近：state0→state1（第 {} 轮；第 {} 次进入状态1 TRANSITION；task+64 dist={:.2}；本 tick 仍走节拍前状态动作）",
                        t, demo.frames, pass, demo.state1_entries, demo.task.dist
                    ),
                    TaskState::AttackRun if demo.state2_entries >= 2 => format!(
                        "[SLG-MOVE t={:.2}s f={}] {route} 再次进入攻击：state1→state2（第 {} 轮；第 {} 次进入状态2 ATTACK-RUN；task+64 dist={:.2}；本 tick 仍走节拍前状态动作）",
                        t, demo.frames, pass, demo.state2_entries, demo.task.dist
                    ),
                    TaskState::Approach => format!(
                        "[SLG-MOVE t={:.2}s f={}] {route} 回转：state2→state0（第 {} 次 state2→0；state 由 489E50 0.1s 节拍真实迁移；未瞬移 pos/朝向；task+64 dist={:.2}；下一 tick 起由 47DBB0 Normal 真实减速/转向）",
                        t, demo.frames, demo.reengage_count, demo.task.dist
                    ),
                    _ => String::new(),
                };
                if !extra.is_empty() {
                    println!("[SLG] {extra}");
                    self.push_log(extra);
                }
            }
        }
        // 每种动作的首次日志 / 交接点计数。
        match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => {
                demo.handoff_frames_state1 += 1;
                if !demo.logged_state1 {
                    demo.logged_state1 = true;
                    let msg = if heavy {
                        format!(
                            "[SLG-DEMO t={:.2}s f={}] 状态1 TRANSITION 动作开始：47DBB0(owner, task+40, dt, a4=1 备用档 s∈[250,400]) 每帧转向/油门；\
                             武器交接点 4847C0：本 debug 路线驱动 WE200 槽0 机关炮实弹子集 + WE202 槽3 中型导弹（独立火控/冷却/预热/燃料；478A80 fired→WE200扣5/WE202扣1→写冷却0.15/20s→结构体弹体飞行→包围球近似命中→4751E0公式扣血；WE200 315/发、WE202 4200/发；省略478690自动索敌全分支/同帧第二次479090；无0x1002桥）",
                            self.battle_elapsed, demo.frames
                        )
                    } else { format!(
                        "[SLG-DEMO t={:.2}s f={}] 状态1 TRANSITION 动作开始：47DBB0(owner, task+40, dt, a4=1 备用档 s∈[250,400]) 每帧转向/油门；\
                         武器交接点 4847C0(owner,target,dt)：原版随后调用普通武器链 → 本 debug 路线只驱动 WE200 固定目标 debug 实弹子集（478A80 fired→扣5燃料/写0.15冷却→结构体 We200Shot 飞行→真实模型包围球近似命中→4751E0公式扣血；省略478690自动索敌全分支/同帧第二次479090；碰撞/时序/音效近似见 docs/232）",
                        self.battle_elapsed, demo.frames
                    ) };
                    println!("[SLG] {msg}");
                    self.push_log(msg);
                }
            }
            TaskAction::FullThrottle => {
                demo.handoff_frames_state2 += 1;
                if !demo.logged_state2 {
                    demo.logged_state2 = true;
                    let msg = if heavy {
                        format!(
                            "[SLG-DEMO t={:.2}s f={}] 状态2 ATTACK-RUN 动作开始：owner+1184=1；47E0B0 加满油门(s_min=100,s_max=650,a=+200)直飞（不转向）；\
                             武器交接点 4847C0：本 debug 路线驱动 WE200 槽0（fired 扣5燃料/写0.15冷却/弹速2000/射程3500→315）与 WE202 槽3（独立状态；would_fire→扣1燃料/写20s冷却→真实 muzzle04_1 出生导弹初速250→制导/命中→4200）；\
                             m2heavy **无 0x1002 特殊束/step_beam_unit/bridge**（不调用、不产生 oe130/oe521）：WE200 与 WE202 是仅有的两个普通武器伤害来源（任一击杀按实际归因）；飞离 ≥4000 后 489E50 回 state0 真实回转再接近",
                            self.battle_elapsed, demo.frames
                        )
                    } else if gunfight {
                        format!(
                            "[SLG-DEMO t={:.2}s f={}] 状态2 ATTACK-RUN 动作开始：owner+1184=1；47E0B0 加满油门(s_min=100,s_max=650,a=+200)直飞（不转向）；\
                             武器交接点 4847C0：本 debug 路线只驱动 WE200 槽0 debug 实弹子集（fired 候选扣5燃料/写0.15冷却并生成结构体弹体，逐 tick 飞行→真实模型包围球近似命中→4751E0扣血）；\
                             m2gunfight **无 0x1002 特殊束/step_beam_unit/bridge**（不调用、不产生 oe130/oe521）：WE200 是唯一伤害来源；飞离 ≥4000 后 489E50 回 state0 真实回转再接近",
                            self.battle_elapsed, demo.frames
                        )
                    } else {
                        format!(
                        "[SLG-DEMO t={:.2}s f={}] 状态2 ATTACK-RUN 动作开始：owner+1184=1；47E0B0 加满油门(s_min=100,s_max=650,a=+200)直飞（不转向）；\
                         武器交接点 4847C0：本 debug 路线只驱动 WE200 固定目标 debug 实弹子集（fired 候选扣5燃料/写0.15冷却并生成结构体弹体，逐 tick 飞行→真实模型包围球近似命中→4751E0扣血）；\
                         画面光束=既有 0x1002 特殊束 debug bridge，仅在状态2动作帧且真实距离门 (1000,4000) 命中时显式调用（非 489E50 自然结果，不是 WE200 机关炮）",
                        self.battle_elapsed, demo.frames
                        )
                    };
                    println!("[SLG] {msg}");
                    self.push_log(msg);
                }
            }
            TaskAction::Brake => {
                if !demo.task_done {
                    demo.task_done = true;
                    let msg = format!(
                        "[SLG-MOVE t={:.2}s f={}] 目标失效（MU201 alive=false）→ 489E50 调 47E170 刹车并 return 1（任务结束）；此后仅 455C20 把速度刹到 0",
                        self.battle_elapsed, demo.frames,
                    );
                    println!("[SLG] {msg}");
                    self.push_log(msg);
                }
            }
            TaskAction::TurnAndThrottle(MoveMode::Normal) => {}
        }
        // 47EAA0 宏观步（任务动作之后）：y 夹 + 455C20 普通分支（旧速度位移）+ 燃料。
        let info = advance_motion_47eaa0(&mut demo.unit, dt);
        demo.max_s = demo.max_s.max(info.old_s);
        demo.min_dist = demo.min_dist.min(demo.task.dist);
        // 写回 M1Unit（pos/matrix/fuel；M1 占位单位在 3D 里也读这个坐标做 BEAM 距离门等）与 3D 实例世界矩阵。
        self.units[owner_idx].pos = demo.unit.pos;
        self.units[owner_idx].fuel = demo.unit.fuel;
        {
            let m = &mut self.units[owner_idx].matrix;
            for r in 0..3 {
                for c in 0..3 {
                    m[r * 4 + c] = demo.unit.rot[r][c];
                }
                m[r * 4 + 3] = 0.0;
            }
            m[12] = demo.unit.pos[0];
            m[13] = demo.unit.pos[1];
            m[14] = demo.unit.pos[2];
            m[15] = 1.0;
        }
        // 3D 同步 + debug 取景（真实 3D 存在时）。
        let mut cam_switch: Option<String> = None;
        if let Some(r3d) = self.real3d.as_mut() {
            let _ = r3d.debug_set_unit_world(M2APPROACH_OWNER, demo.unit.rot, demo.unit.pos);
            // docs/234：m2gunfight 第一次回转后（reengage_count>0）始终用过肩双舰取景（回转期间 dist 会到
            // ~4800，两舰仍同框）；旧 m2approach 的阈值/切换日志逐字不变。
            let wide = demo.task.dist <= M2APPROACH_WIDE_FROM || (gunfight && demo.reengage_count > 0);
            if wide {
                match r3d.debug_frame_m2approach_shoulder(M2APPROACH_OWNER, M2APPROACH_TARGET) {
                    Some(v) => {
                        if !demo.cam_wide {
                            cam_switch = Some(format!(
                                "[SLG-CAM t={:.2}s f={}] m2approach 机位切换：追踪 MU101 近景 → 过肩双舰取景（dist {:.1} ≤ {:.0}；相机在 MU101 后方 240/右偏 60/上 36、看向前方 90 处，沿 MU101→MU201 方向）；yaw={:.1}° pitch={:.1}° d={:.1} target=({:.1},{:.1},{:.1}) 两舰 AABB 并集 NDC x[{:.3},{:.3}] y[{:.3},{:.3}]（仅 debug 取景）",
                                self.battle_elapsed, demo.frames, demo.task.dist, M2APPROACH_WIDE_FROM,
                                v.yaw_deg, v.pitch_deg, v.dist, v.target[0], v.target[1], v.target[2],
                                v.ndc_bounds[0], v.ndc_bounds[1], v.ndc_bounds[2], v.ndc_bounds[3]
                            ));
                        }
                    }
                    None => {
                        if !demo.cam_wide {
                            cam_switch = Some(format!(
                                "[SLG-CAM t={:.2}s f={}] m2approach 双舰取景不可用（实例/包围盒非法），保持上一机位（仅 debug 取景）",
                                self.battle_elapsed, demo.frames
                            ));
                        }
                    }
                }
            } else {
                let _ = r3d.debug_frame_m2approach_chase(M2APPROACH_OWNER);
            }
            demo.cam_wide = wide;
        }
        if let Some(msg) = cam_switch {
            println!("[SLG] {msg}");
            self.push_log(msg);
        }
        // docs/230/232（仅 debug-tools，m2approach）：WE200 普通武器 debug 实弹子集。
        // ① 先推进**已存在**弹体（每 tick；含非驱动帧）：age+=dt、pos+=dir*2000*dt、线段-目标真实模型
        //    包围球近似命中 → 4751E0 公式扣 MU201 HP（唯一 HP 源 = M1Unit.hp）；超 3500 射程/目标死亡失效。
        // ② 再在状态 1/2 动作帧（与 4847C0 交接点同一条件）且目标存活时驱动一次火控；成功候选
        //    （fired）在本 tick 末尾生成结构体弹体（age=0），下一 tick 起才前进。
        let drive_state: Option<u8> = match step.action {
            TaskAction::TurnAndThrottle(MoveMode::Spare) => Some(1),
            TaskAction::FullThrottle => Some(2),
            _ => None,
        };
        // docs/245（**仅 `--cam-script m2efduel`**）：把 MU101 侧的 WE200/WE202 发弹压到 **0 发**，
        // 只观察 MU201 槽0 WE670 还击。**这是调试压制，不是原版行为**（原版玩家舰会正常还击）；
        // 不调任何数值（WE670 的 3 管/2.0s/345/射程[1000,4000] 与 MU101 的 HP 5000 全是真值）。
        // 其它路线该标志恒 false → 一行都不执行，旧路线日志/像素/统计逐字不变。
        let ef_duel_suppress = demo.ef_duel_suppress_mu101;
        if ef_duel_suppress && !demo.logged_ef_duel_suppress {
            demo.logged_ef_duel_suppress = true;
            let msg = format!(
                "[SLG-WE670 t={:.2}s f={}] **调试压制**：MU101 侧 WE200 槽0 / WE202 槽3 发弹数被压到 0（仅 `--cam-script m2efduel`；**不是原版行为** —— 原版玩家舰会正常用 WE200/WE202 还击）→ 本路线只观察 MU201 槽0 WE670 还击；MU101 的 HP 5000 / WE670 的 3 管·2.0s 冷却·345/发·射程[1000,4000]·容差3°·散布3° 全部真值未调；目的：给「MU101 被击毁」分支提供真实数据证据（15 发×345=5175 ≥ 5000）",
                self.battle_elapsed, demo.frames
            );
            println!("[SLG] {msg}");
            self.push_log(msg);
        }
        if let Some(w) = demo.weapon.as_mut() {
            if w.shots.active_count() > 0 {
                use super::weapon_shot::ShotTargetState;
                let mut tgt_state = ShotTargetState {
                    alive: self.units[target_idx].alive,
                    sphere: w.target_sphere,
                    hp: self.units[target_idx].hp,
                    max_hp: self.units[target_idx].max_hp,
                };
                let hits = w.shots.advance(
                    dt,
                    demo.frames,
                    drive_state.unwrap_or(0),
                    &mut tgt_state,
                    &w.damage_gate,
                    None, // ctx+13292 未取证；T+952==1.0 → v53 恒 1.0，不依赖该阈值
                );
                // HP 回写 M1Unit（bridge 的 apply_beam_damage 读的就是同一个 self.units[..].hp）。
                self.units[target_idx].hp = tgt_state.hp.max(0);
                if !tgt_state.alive && self.units[target_idx].alive {
                    // WE200 命中把目标 HP 打到 0：真实普通链（debug 碰撞近似）结果。
                    // docs/235（仅 m2gunfight）：在目标阵亡的**这一 tick** 快照 MU201 的真实世界矩阵
                    // （3D 实例 ENEMY01 的 au 帧世界矩阵 = 目标实际位置+朝向；读不到才用 M1Unit.matrix
                    // 兜底——setup 时已从同一矩阵同步），一次性写入 we200_kill_fx（Option + killed_by
                    // 双保险；后续 HIT / 目标已死均不会再次进入本分支）。
                    if gunfight && w.killed_by.is_none() && demo.we200_kill_fx.is_none() {
                        let from_real3d = self
                            .real3d
                            .as_ref()
                            .and_then(|r| r.debug_unit_world_rows(M2APPROACH_TARGET));
                        let world = from_real3d.unwrap_or(self.units[target_idx].matrix);
                        let killed_at = self.battle_elapsed;
                        // 仅 debug 新图 11..14 的爆炸近景机位方向：阵亡当 tick 的 MU101→MU201 水平方向
                        // 绕 Y 侧转 70°（固定在状态里，之后不随 MU101 飞过而旋转；不参与爆炸绘制）。
                        let op = self.units[owner_idx].pos;
                        let mut hx = world[12] - op[0];
                        let mut hz = world[14] - op[2];
                        let hl = (hx * hx + hz * hz).sqrt();
                        if hl > 1e-3 {
                            hx /= hl;
                            hz /= hl;
                        } else {
                            hx = 0.0;
                            hz = -1.0;
                        }
                        let ang = 70.0_f32.to_radians();
                        let view_dir = [
                            hx * ang.cos() + hz * ang.sin(),
                            0.0,
                            -hx * ang.sin() + hz * ang.cos(),
                        ];
                        demo.we200_kill_fx = Some(We200KillFx {
                            target_id: M2APPROACH_TARGET,
                            killer: "WE200",
                            world,
                            killed_at,
                            frame: demo.frames,
                            view_dir,
                        });
                        let pos = [world[12], world[13], world[14]];
                        let rows_txt = world
                            .iter()
                            .map(|v| format!("{v:.6}"))
                            .collect::<Vec<_>>()
                            .join(",");
                        let kfx_msg = format!(
                            "[SLG-WE200-KILLFX t={:.3}s f={}] TRIGGER：MU201 被 WE200 普通机关炮命中击毁（HP {}→0；killer=WE200；非 0x1002 bridge）→ 启动真实 oe050A.tbl 击毁爆炸链（EffectsA #50）：\
                             Effect0 oe050A01.mox 真实网格+真实 motion 0.133s / Effect1 oe050A02.mox 真实网格+真实 motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似 2.410s（0.125s/个、稳态最多8并发、每粒1.0s内层alpha、0.064s/帧、帧15纯黑跳过、固定种子静止粒子；docs/226）｜\
                             三段 total 最大 = 2.410s（表总寿命；自然衰减，不随 GameOver 提前截断：m2gunfight 收尾夹具延后到阵亡后 {:.1}s）｜\
                             锚点 = MU201 阵亡当 tick 的真实世界矩阵（source={}）pos=({:.3},{:.3},{:.3}) world=[{}]（行主序 16 float；平移 rows[12..15]，朝向 rows[0..2][0..2] 用于 A01/A02 真实网格；A03 是世界空间发射器+相机向 billboard）｜\
                             仅此一次（we200_kill_fx=Some；不随每次 HIT 重复；目标已死后不会重复）｜无 0x1002 bridge/step_beam_unit/oe130/oe521/SE20/SE21",
                            killed_at,
                            demo.frames,
                            hits.iter()
                                .find(|h| h.killed)
                                .map_or(-1, |h| h.hp_before),
                            M2GUNFIGHT_FINISH_DELAY,
                            if from_real3d.is_some() {
                                "real3d.debug_unit_world_rows(MU201)=ENEMY01 au 世界矩阵（3D 实例当前帧）"
                            } else {
                                "M1Unit.matrix 兜底"
                            },
                            pos[0],
                            pos[1],
                            pos[2],
                            rows_txt,
                        );
                        println!("{kfx_msg}");
                        self.push_log(kfx_msg);
                    }
                    self.units[target_idx].alive = false;
                    self.units[target_idx].target_mu = None;
                    if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                        self.ef_destroyed_by_aw += 1;
                    }
                    w.killed_by = Some("WE200");
                }
                let t_hit = self.battle_elapsed;
                for h in &hits {
                    let msg = format!(
                        "[SLG-WE200 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) | \
                         线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（≤半径 → 命中；真实模型包围球debug近似，非原版CShot几何碰撞）| \
                         4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（trunc/max10）| \
                         HP {}→{} gate(ctx+8852==0,T+1440&0x20!=0(部分取证假设),T+1180==0)={} hpApplied={} killed={} | 命中CEffect/SE 已记录（docs/233：SLG_EFFECT_HIT_SmallShell000 / SLGSE_hit05_ → 同 tick 的 [SLG-WE200-FX]/[SLG-WE200-SFX]）；回 SP 仍未做",
                        t_hit,
                        demo.frames,
                        h.state,
                        h.shot_id,
                        h.slot,
                        h.barrel,
                        h.age,
                        h.speed,
                        h.traveled,
                        h.prev_pos[0], h.prev_pos[1], h.prev_pos[2],
                        h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                        h.target_center[0], h.target_center[1], h.target_center[2],
                        h.target_radius,
                        h.self_radius,
                        h.closest_distance,
                        h.hp_ratio,
                        h.v53,
                        h.sp_ratio_a564,
                        h.power,
                        h.attack_a988,
                        h.a964,
                        h.e68,
                        h.e72,
                        w.target_coeffs.sp_ratio_t564,
                        w.target_coeffs.armor_t948,
                        w.target_coeffs.defense_t980,
                        w.target_coeffs.t952,
                        h.raw,
                        h.dmg,
                        h.hp_before,
                        h.hp_after,
                        h.gate_open,
                        h.hp_applied,
                        h.killed,
                    );
                    println!("{msg}");
                    self.push_log(msg);
                    // docs/233：WE200 真实命中 CEffect/SE（只在 WE200 弹体命中 MU201 的这一分支；
                    // 与 0x1002 bridge 的 oe521/SE21 完全独立）。锚点 = 弹体线段-球真实命中点 hit_pos。
                    let born_at = self.battle_elapsed;
                    let fseq = w.fx.record_hit(
                        h.shot_id,
                        h.hit_pos,
                        h.dir,
                        h.barrel as u8,
                        demo.frames,
                        born_at,
                    );
                    self.push_sfx_event(SlgSfxEvent::We200Hit);
                    let fxmsg = format!(
                        "[SLG-WE200-FX] t={:.2}s f={} HIT shot={} barrel={}｜命中 CEffect=SLG_EFFECT_HIT_SmallShell000（EFSm2Nm #80 → EffectsA #80=oe080A.tbl → Effect0 oe080A01.mox 真实网格+motion 0.200s / Effect1 oe080A02.mox 真实网格+motion 0.310s / Effect2 oe080A03.mox 粒子→真实图集单 billboard 展示近似，表总寿命 1.110s）｜锚点 hitPos=({:.3},{:.3},{:.3})（弹体线段-球真实命中点）dir=({:.3},{:.3},{:.3})｜记录 #{}，activeHits={}｜同 tick 入队 [SLG-WE200-SFX] hit05（SE60）",
                        t_hit,
                        demo.frames,
                        h.shot_id,
                        h.barrel,
                        h.hit_pos[0], h.hit_pos[1], h.hit_pos[2],
                        h.dir[0], h.dir[1], h.dir[2],
                        fseq,
                        w.fx.hits.len(),
                    );
                    println!("{fxmsg}");
                    self.push_log(fxmsg);
                    if h.killed {
                        let kmsg = format!(
                            "[SLG-WE200 t={:.2}s f={}] KILL：MU201 被 WE200 普通机关炮命中击毁（HP {}→0；WE200 是真实普通武器 debug 链：478A80→结构体弹体→真实模型包围球近似命中→4751E0 公式；**不是** 0x1002 debug bridge 顶替；碰撞近似/扣血门bit0x20假设见 docs/232；真实枪口/命中 CEffect+SE 见 docs/233，回SP 未做）",
                            t_hit, demo.frames, h.hp_before
                        );
                        println!("{kmsg}");
                        self.push_log(kmsg);
                    }
                }
                // 非命中失效（射程/寿命/目标死亡）各打一行。
                let total_ends = w.shots.end_log.len();
                let mut from = w.logged_ends.min(total_ends);
                while from < total_ends {
                    let (id, end) = w.shots.end_log[from];
                    from += 1;
                    let s = w.shots.shots.iter().find(|s| s.id == id);
                    let emsg = format!(
                        "[SLG-WE200 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（射程/寿命/目标死亡；不结算伤害）",
                        t_hit,
                        demo.frames,
                        drive_state.unwrap_or(0),
                        id,
                        end.label(),
                        s.map_or(0.0, |s| s.age),
                        s.map_or(0.0, |s| s.traveled),
                        s.map_or(0.0, |s| s.pos[0]),
                        s.map_or(0.0, |s| s.pos[1]),
                        s.map_or(0.0, |s| s.pos[2]),
                        end.label(),
                    );
                    println!("{emsg}");
                    self.push_log(emsg);
                }
                w.logged_ends = total_ends;
            }
            // docs/233：清掉超过真实表寿命（枪口 0.100s / 命中 1.110s）的 CEffect 实例
            // （即使本 tick 已无在飞弹也要清，否则旧实例会残留在快照的 active 计数里）。
            w.fx.prune(self.battle_elapsed);
            // docs/237：WE202 槽3 中型导弹推进（仅 m2heavy 时 Some；独立于 WE200 的弹体/计时/FX）。
            if let Some(h) = w.we202.as_mut() {
                if h.shots.active_count() > 0 {
                    use super::weapon_shot::ShotTargetState;
                    let mut tgt_state = ShotTargetState {
                        alive: self.units[target_idx].alive,
                        sphere: w.target_sphere,
                        hp: self.units[target_idx].hp,
                        max_hp: self.units[target_idx].max_hp,
                    };
                    // MU201 世界矩阵 3×3（行主序；target.pos+目标3×3×局部随机偏移 的旋转部分）。
                    let tm = self.units[target_idx].matrix;
                    let target_rot = [
                        [tm[0], tm[1], tm[2]],
                        [tm[4], tm[5], tm[6]],
                        [tm[8], tm[9], tm[10]],
                    ];
                    let hits = h.shots.advance(
                        dt,
                        demo.frames,
                        drive_state.unwrap_or(0),
                        &mut tgt_state,
                        demo.target_pos,
                        target_rot,
                        &w.damage_gate,
                        None, // T+952==1.0 → v53 恒 1.0，不依赖 ctx+13292
                    );
                    self.units[target_idx].hp = tgt_state.hp.max(0);
                    let t_hit = self.battle_elapsed;
                    if !tgt_state.alive && self.units[target_idx].alive {
                        // WE202 命中把 MU201 HP 打到 0：真实归因 WE202/槽3（不得标 WE200）。
                        if gunfight && w.killed_by.is_none() && demo.we200_kill_fx.is_none() {
                            let from_real3d = self
                                .real3d
                                .as_ref()
                                .and_then(|r| r.debug_unit_world_rows(M2APPROACH_TARGET));
                            let world = from_real3d.unwrap_or(self.units[target_idx].matrix);
                            let killed_at = self.battle_elapsed;
                            let op = self.units[owner_idx].pos;
                            demo.we200_kill_fx = Some(m2_kill_fx_from_world(
                                world,
                                op,
                                killed_at,
                                demo.frames,
                                "WE202",
                            ));
                            let kfx_msg = format!(
                                "[SLG-WE202-KILLFX t={:.3}s f={}] TRIGGER：MU201 被 WE202 槽3 中型导弹命中击毁（HP {}→0；killer=WE202；非 0x1002 bridge）→ 启动真实 oe050A.tbl 击毁爆炸链（EffectsA #50；与 WE202 命中 CEffect 同表但独立实例）：\
                                 Effect0 oe050A01.mox 真实网格+真实 motion 0.133s / Effect1 oe050A02.mox 真实网格+真实 motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似 2.410s（固定种子静止粒子；docs/226）｜\
                                 表总寿命 2.410s；m2heavy 收尾夹具延后 {:.1}s（> 2.41s）让爆炸自然播满｜\
                                 锚点 = MU201 阵亡当 tick 的真实世界矩阵（source={}）pos=({:.3},{:.3},{:.3}) world=[{}]｜仅此一次（we200_kill_fx=Some）｜无 0x1002 bridge/step_beam_unit/oe130/oe521/SE20/SE21",
                                killed_at,
                                demo.frames,
                                hits.iter().find(|x| x.killed).map_or(-1, |x| x.hp_before),
                                M2GUNFIGHT_FINISH_DELAY,
                                if from_real3d.is_some() {
                                    "real3d.debug_unit_world_rows(MU201)=ENEMY01 au 世界矩阵"
                                } else {
                                    "M1Unit.matrix 兜底"
                                },
                                world[12], world[13], world[14],
                                world.iter().map(|v| format!("{v:.6}")).collect::<Vec<_>>().join(","),
                            );
                            println!("{kfx_msg}");
                            self.push_log(kfx_msg);
                        }
                        self.units[target_idx].alive = false;
                        self.units[target_idx].target_mu = None;
                        if self.units[owner_idx].is_aw() && !self.units[target_idx].is_aw() {
                            self.ef_destroyed_by_aw += 1;
                        }
                        w.killed_by = Some("WE202");
                    }
                    for hit in &hits {
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} HIT] shot={} slot={} barrel={} | age={:.4}s speed={:.2} traveled={:.2} prevPos=({:.3},{:.3},{:.3}) hitPos=({:.3},{:.3},{:.3}) aimPoint=({:.3},{:.3},{:.3}) offsetLocal=({:.3},{:.3},{:.3}) | \
                             线段-球：targetCenter=({:.3},{:.3},{:.3}) targetRadius={:.3} selfRadius={:.3} closestDist={:.3}（包围球debug近似，非原版CShot几何碰撞；无AOE/近炸/多目标）| \
                             4751E0：hp_ratio={:.5} v53={:.3} A+564={:.2} W+172={:.1} A+988={:.3} A+964={:.3} E+68={} E+72={} T+564={:.2} T+948={} T+980={:.2} T+952={:.3} → raw={:.4} → dmg={}（f32/trunc/max10）| \
                             HP {}→{} gate={} hpApplied={} killed={} | 命中 CEffect=SLG_EFFECT_HIT_MiddleExplosion000（oe050A 2.41s）/ SE=SLGSE_hit03_（SE58）；同 tick [SLG-WE202-FX]/[SLG-WE202-SFX]；回 SP 未做",
                            t_hit,
                            demo.frames,
                            hit.state,
                            hit.shot_id,
                            hit.slot,
                            hit.barrel,
                            hit.age,
                            hit.speed,
                            hit.traveled,
                            hit.prev_pos[0], hit.prev_pos[1], hit.prev_pos[2],
                            hit.hit_pos[0], hit.hit_pos[1], hit.hit_pos[2],
                            hit.aim_point[0], hit.aim_point[1], hit.aim_point[2],
                            hit.offset_local[0], hit.offset_local[1], hit.offset_local[2],
                            hit.target_center[0], hit.target_center[1], hit.target_center[2],
                            hit.target_radius,
                            hit.self_radius,
                            hit.closest_distance,
                            hit.hp_ratio,
                            hit.v53,
                            hit.sp_ratio_a564,
                            hit.power,
                            hit.attack_a988,
                            hit.a964,
                            hit.e68,
                            hit.e72,
                            w.target_coeffs.sp_ratio_t564,
                            w.target_coeffs.armor_t948,
                            w.target_coeffs.defense_t980,
                            w.target_coeffs.t952,
                            hit.raw,
                            hit.dmg,
                            hit.hp_before,
                            hit.hp_after,
                            hit.gate_open,
                            hit.hp_applied,
                            hit.killed,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                        let born_at = self.battle_elapsed;
                        let fseq = h.fx.record_hit(
                            hit.shot_id,
                            hit.hit_pos,
                            hit.dir,
                            hit.barrel as u8,
                            demo.frames,
                            born_at,
                        );
                        self.push_sfx_event(SlgSfxEvent::We202Hit);
                        let fxmsg = format!(
                            "[SLG-WE202-FX] t={:.2}s f={} HIT shot={} barrel={}｜命中 CEffect=SLG_EFFECT_HIT_MiddleExplosion000（EFSm2Nm #50 → EffectsA #50=oe050A.tbl → Effect0 oe050A01.mox 真实网格+motion 0.133s / Effect1 oe050A02.mox 真实网格+motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似 2.410s；表总寿命 2.410s）｜锚点 hitPos=({:.3},{:.3},{:.3}) dir=({:.3},{:.3},{:.3})｜记录 #{}，activeHits={}｜同 tick 入队 [SLG-WE202-SFX] hit03（SE58）",
                            t_hit,
                            demo.frames,
                            hit.shot_id,
                            hit.barrel,
                            hit.hit_pos[0], hit.hit_pos[1], hit.hit_pos[2],
                            hit.dir[0], hit.dir[1], hit.dir[2],
                            fseq,
                            h.fx.hits.len(),
                        );
                        println!("{fxmsg}");
                        self.push_log(fxmsg);
                        if hit.killed {
                            let kmsg = format!(
                                "[SLG-WE202 t={:.2}s f={}] KILL：MU201 被 WE202 槽3 中型导弹命中击毁（HP {}→0；killer=WE202；4751E0 f32 4200/发，最后一发截断；无AOE/近炸；真实导引/碰撞为 debug 近似；真实枪口 oe103A01/命中 oe050A CEffect+SE fire15/hit03/flying07，回SP 未做）",
                                t_hit, demo.frames, hit.hp_before
                            );
                            println!("{kmsg}");
                            self.push_log(kmsg);
                        }
                    }
                    let total_ends = h.shots.end_log.len();
                    let mut from = h.logged_ends.min(total_ends);
                    while from < total_ends {
                        let (id, end) = h.shots.end_log[from];
                        from += 1;
                        let s = h.shots.missiles.iter().find(|s| s.id == id);
                        let emsg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} EXPIRE] shot={} end={} age={:.4}s traveled={:.2} pos=({:.3},{:.3},{:.3}) | 失效原因：{}（寿命30s=age≥30s 或 目标死亡；不结算伤害；≈原版CShot到期销毁，路径近似）",
                            t_hit,
                            demo.frames,
                            drive_state.unwrap_or(0),
                            id,
                            end.label(),
                            s.map_or(0.0, |s| s.age),
                            s.map_or(0.0, |s| s.traveled),
                            s.map_or(0.0, |s| s.pos[0]),
                            s.map_or(0.0, |s| s.pos[1]),
                            s.map_or(0.0, |s| s.pos[2]),
                            end.label(),
                        );
                        println!("{emsg}");
                        self.push_log(emsg);
                    }
                    h.logged_ends = total_ends;
                }
                // 清掉超过真实表寿命（枪口 0.133s / 命中 2.410s）的 WE202 CEffect 实例。
                h.fx.prune_we202(self.battle_elapsed);
            }
        }
        let target_alive = self.units[target_idx].alive;
        if let (Some(state_drive), true) = (drive_state, target_alive && !ef_duel_suppress) {
            if let Some(w) = demo.weapon.as_mut() {
                use super::weapon::{
                    frame_pose, mat4_mul, WeaponTarget, WeaponTickInputs, OWNER_TYPE_MU101,
                    WE200_MUZZLE_FRAMES, WE200_TURRET_FRAME,
                };
                // 单位世界矩阵 = 真实 3D 实例当前帧（本 tick 刚同步）；读不到才用移动子集 rot/pos 兜底。
                let unit_rows = self
                    .real3d
                    .as_ref()
                    .and_then(|r| r.debug_unit_world_rows(M2APPROACH_OWNER))
                    .unwrap_or_else(|| m2approach_unit_world_rows(&demo.unit));
                let turret_local = w
                    .skeleton
                    .get(WE200_TURRET_FRAME)
                    .expect("m2approach_build_weapon 已校验 turret 帧存在");
                let muzzle_locals = [
                    w.skeleton
                        .get(WE200_MUZZLE_FRAMES[0])
                        .expect("m2approach_build_weapon 已校验 muzzle01_1 帧存在"),
                    w.skeleton
                        .get(WE200_MUZZLE_FRAMES[1])
                        .expect("m2approach_build_weapon 已校验 muzzle01_2 帧存在"),
                ];
                // 骨架帧世界矩阵（局部）× 单位实例世界矩阵 → 世界姿态（行主序、行向量约定）。
                let turret_world = mat4_mul(&turret_local, &unit_rows);
                let muzzle_worlds = [
                    mat4_mul(&muzzle_locals[0], &unit_rows),
                    mat4_mul(&muzzle_locals[1], &unit_rows),
                ];
                // 本 tick 攻击者系数快照（生成事件 E+76..E+96 用；来自真实 CombatStats）。
                let owner_coeffs_now = self.units[owner_idx].combat.as_ref().map(|oc| {
                    super::weapon_shot::We200SourceCoeffs {
                        sp_ratio_a564: oc.sp_ratio,
                        a960: oc.a960,
                        a964: oc.a964,
                        a968: oc.a968,
                        attack_a988: oc.attack,
                    }
                });
                let owner_rng_sum = owner_coeffs_now
                    .map_or(0.0, |c| c.a968 + c.a960 + c.sp_ratio_a564);
                let inputs = WeaponTickInputs {
                    turret: frame_pose(&turret_world),
                    muzzles: [frame_pose(&muzzle_worlds[0]), frame_pose(&muzzle_worlds[1])],
                    target: WeaponTarget {
                        pos: demo.target_pos,
                        speed: 0.0, // MU201 静止（task 的 Lead 也用 target+112=0）
                        forward: demo.target_forward,
                        class_selector: w.target_class_selector,
                        target_1192_positive: self.units[target_idx].alive,
                    },
                    // docs/277 §1.3：owner_type = unit+432 = pilot id 数字；MU101 = PI1002 → 0x1002。
                    owner_type: OWNER_TYPE_MU101,
                    paused_448: false,
                    paused_452: false,
                    special_weapon64: false, // WE200 +64=0x200 != ctx+24=0x104
                    fuel: self.units[owner_idx].fuel,
                    owner_rng_threshold_sum: owner_rng_sum,
                };
                let tick = w.fc.tick(&inputs, dt);
                // docs/232：478A80 的 AW 燃料扣减写回（唯一燃料源 = M1Unit.fuel；demo.unit.fuel 同步）。
                if tick.fuel_after != tick.fuel_before {
                    self.units[owner_idx].fuel = tick.fuel_after;
                    demo.unit.fuel = tick.fuel_after;
                }
                let first_drive = w.stats.driven_ticks == 0;
                if first_drive {
                    // 周期汇总从首次驱动起每 30 个驱动 tick 一次（避免首 tick 就打“周期汇总”）。
                    w.next_periodic_log_frame = demo.frames + M2APPROACH_TRACE_EVERY;
                }
                w.stats.record(&tick, state_drive, demo.frames);
                let t = self.battle_elapsed;
                let state_label = if state_drive == 1 { "TRANSITION" } else { "ATTACK-RUN" };
                let unit_pose = frame_pose(&unit_rows);
                if first_drive {
                    let msg = format!(
                        "[SLG-WE200 t={:.2}s f={} state={} {} dist={:.2}] 首次驱动（debug 实弹子集）：合并 tick=478690 入口冷却递减 + 固定 MU201 目标一次 479090；\
                         省略 478690 自动索敌全分支/同帧第二次 479090（非 1:1 每帧时序）；单位世界矩阵=3D实例当前帧 pos=({:.3},{:.3},{:.3}) F=({:.4},{:.4},{:.4})；\
                         turret=({:.3},{:.3},{:.3}) muzzle0=({:.3},{:.3},{:.3}) muzzle1=({:.3},{:.3},{:.3})；aim=({:.3},{:.3},{:.3}) lead_t={:.4}s；\
cooldown={:.4} preheat={:.4} timers=[{:.4},{:.4}] fuel={}（unit+548；tick 后）| 成功候选：扣5燃料/冷却0.15/生成结构体弹体（We200Shot，非748B CShot），飞行/包围球近似命中/4751E0扣血见 FIRE/HIT 行；散布=确定性近似（非原版 RNG 序列）；枪口 CEffect/开火 SE 已接（docs/233：[SLG-WE200-FX]/[SLG-WE200-SFX]）",
                        t,
                        demo.frames,
                        state_drive,
                        state_label,
                        demo.task.dist,
                        unit_pose.pos[0],
                        unit_pose.pos[1],
                        unit_pose.pos[2],
                        unit_pose.forward[0],
                        unit_pose.forward[1],
                        unit_pose.forward[2],
                        inputs.turret.pos[0],
                        inputs.turret.pos[1],
                        inputs.turret.pos[2],
                        inputs.muzzles[0].pos[0],
                        inputs.muzzles[0].pos[1],
                        inputs.muzzles[0].pos[2],
                        inputs.muzzles[1].pos[0],
                        inputs.muzzles[1].pos[1],
                        inputs.muzzles[1].pos[2],
                        tick.aim[0],
                        tick.aim[1],
                        tick.aim[2],
                        tick.lead_time,
                        tick.cooldown_after,
                        tick.preheat_after,
                        tick.timers_after[0],
                        tick.timers_after[1],
                        tick.fuel_after,
                    );
                    println!("{msg}");
                    self.push_log(msg);
                }
                // 每个 479B50 候选一行（≈每 0.15s 一发 / 2 管错峰 → 全程约百行，不刷屏）。
                for c in &tick.candidates {
                    let spread_deg = (c.spread_az_rad.abs() + c.spread_el_rad.abs()).to_degrees();
                    let msg = format!(
                        "[SLG-WE200 t={:.2}s f={} state={} {} dist={:.2}] slot={} barrel={} θ={:.4}° tol={:.4}° would_fire={} reject={} | \
                         muzzlePos=({:.3},{:.3},{:.3}) aim=({:.3},{:.3},{:.3}) range={:.2} | cooldown={:.4} (cd_eval={:.4}) preheat={:.4} timer={:.1}（到期哨兵） timers=[{:.3},{:.3}] | \
                         dirRaw=({:.4},{:.4},{:.4}) fireDir≈({:.4},{:.4},{:.4}) spread=±{:.4}°（确定性近似样本，非原版 RNG 序列） | \
                         fired={} fireReject={} fuel {}→{}（478A80：unit+548 -= weapon+180=5 仅当 fired；不足→拒发/不写冷却/不生成弹）E+68={} E+72={} rngCertain={}",
                        t,
                        demo.frames,
                        state_drive,
                        state_label,
                        demo.task.dist,
                        c.slot,
                        c.barrel,
                        c.theta_deg,
                        c.tolerance_deg,
                        c.would_fire,
                        c.reject.map_or("none", |r| r.label()),
                        c.muzzle_pos[0],
                        c.muzzle_pos[1],
                        c.muzzle_pos[2],
                        c.aim[0],
                        c.aim[1],
                        c.aim[2],
                        c.range,
                        tick.cooldown_after,
                        c.cooldown_at_eval,
                        tick.preheat_after,
                        c.timer_reset,
                        tick.timers_after[0],
                        tick.timers_after[1],
                        c.dir_raw[0],
                        c.dir_raw[1],
                        c.dir_raw[2],
                        c.fire_dir[0],
                        c.fire_dir[1],
                        c.fire_dir[2],
                        spread_deg,
                        c.fired,
                        c.fire_reject.map_or("none", |r| r.label()),
                        c.fuel_before,
                        c.fuel_after,
                        c.e68,
                        c.e72,
                        c.rng_flags_certain,
                    );
                    println!("{msg}");
                    self.push_log(msg);
                    // docs/232：478A80 真正发弹（fired）→ 在本 tick 末尾生成结构体弹体 + FIRE 日志。
                    if c.fired {
                        let src = owner_coeffs_now;
                        let tc = w.target_coeffs;
                        let frame_id = w
                            .skeleton
                            .index_of(WE200_MUZZLE_FRAMES[c.barrel.min(1)])
                            .unwrap_or(0);
                        let spawned = match src.as_ref() {
                            Some(src) => w.shots.spawn_from_candidate(
                                c,
                                demo.frames,
                                src,
                                &tc,
                                frame_id,
                            ),
                            None => None,
                        };
                        if let Some(id) = spawned {
                            let si = &w.sphere_info;
                            let fmsg = format!(
                                "[SLG-WE200 t={:.2}s f={} state={}] FIRE shot={} slot={} barrel={} bornFrame={} | \
                                 muzzleFrameId={}（E+132，本子集=骨架命名帧下标）muzzlePos=({:.4},{:.4},{:.4})（E+116）dir=({:.6},{:.6},{:.6})（E+120，spread={:.4}° 确定性替代）up=({:.3},{:.3},{:.3})（E+124）| \
                                 E: weaponType=0x{:04X} mask=0x{:X} power={:.1} fuelCost={} speed={:.1} maxAge={:.3}s range={:.1} minRange={:.1} E+68={} E+72={} E+140={} E+144={} E+68/E+72=1（PI1002 else；v17=1.30≥1.0）E+148={:?}（命中 CEffect 名；由 HIT 分支播放并记 [SLG-WE200-FX]）E+152={:?}（命中 SE 名；由 HIT 分支播放并记 [SLG-WE200-SFX]）E+208={} | \
                                 fuel {}→{}（-5；mile_fuel 另扣：本 tick 前移动已写回 fuel）| \
                                 生成结构体 We200Shot（非原版 748B CShot）；出生 age=0 pos=muzzlePos；本 tick 不前进，下一 tick 起 age+=dt、pos+=dir*2000*dt | \
                                 目标真实模型包围球(debug近似)：model={} parts={} verts={} center=({:.3},{:.3},{:.3}) radius={:.3} aabbHalfDiag={:.3} | 碰撞非原版CShot几何；枪口 CEffect/开火 SE 已记录（docs/233：同 tick 的 [SLG-WE200-FX]/[SLG-WE200-SFX]）",
                                t,
                                demo.frames,
                                state_drive,
                                id,
                                c.slot,
                                c.barrel,
                                demo.frames,
                                frame_id,
                                c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                                c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                                spread_deg,
                                c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                                super::weapon_shot::WE200_EVENT_WEAPON_TYPE,
                                super::weapon::WE200_CLASS_MASK,
                                super::weapon::WE200_POWER,
                                super::weapon::WE200_FUEL_COST,
                                super::weapon::WE200_BULLET_SPEED,
                                super::weapon_shot::WE200_EVENT_MAX_AGE,
                                super::weapon::WE200_MAX_RANGE,
                                super::weapon::WE200_MIN_RANGE,
                                c.e68,
                                c.e72,
                                super::weapon_shot::WE200_EVENT_E140,
                                super::weapon_shot::WE200_EVENT_E144,
                                super::weapon_shot::WE200_EVENT_HIT_CEFFECT,
                                super::weapon_shot::WE200_EVENT_HIT_SE,
                                super::weapon_shot::WE200_EVENT_E208,
                                c.fuel_before,
                                c.fuel_after,
                                si.model_mox,
                                si.part_count,
                                si.vertex_count,
                                si.center[0], si.center[1], si.center[2],
                                si.radius,
                                si.aabb_half_diagonal,
                            );
                            println!("{fmsg}");
                            self.push_log(fmsg);
                            // docs/233：WE200 真实枪口 CEffect/开火 SE —— 只在 478A80 发弹成功（spawned=Some）
                            // 的这一分支（与 0x1002 bridge 的 oe130/SE20 无关）。位置/朝向 = E+116 muzzlePos /
                            // E+120 fireDir / E+124 up；寿命 = 真实 oe150A.tbl Effect0 0.100s。
                            let born_at = self.battle_elapsed;
                            let fseq = w.fx.record_muzzle(
                                id,
                                c.muzzle_pos,
                                c.fire_dir,
                                c.muzzle_up,
                                c.barrel as u8,
                                demo.frames,
                                born_at,
                            );
                            self.push_sfx_event(SlgSfxEvent::We200Fire);
                            let fxmsg = format!(
                                "[SLG-WE200-FX] t={:.2}s f={} FIRE shot={} barrel={}｜枪口 CEffect=SLG_EFFECT_MUZZLE_SmallShell000（EFSm2Nm #150 → EffectsA #150=oe150A.tbl → Effect0 oe150A01.mox：真实网格 42 顶点/14 三角 + 真实 motion 0.100s（scale 0→0.3 峰值），表 start 0/fade_in .066/hold .001/fade_out .033，寿命 0.100s；沿 E+120 dir=({:.3},{:.3},{:.3}) / E+124 up=({:.3},{:.3},{:.3}) 定向）｜锚点 muzzlePos=({:.3},{:.3},{:.3})（E+116，{} muzzle 帧）｜记录 #{}，activeMuzzles={}｜同 tick 入队 [SLG-WE200-SFX] fire04（SE38）",
                                t,
                                demo.frames,
                                id,
                                c.barrel,
                                c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                                c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                                c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                                if c.barrel.min(1) == 0 { "muzzle01_1" } else { "muzzle01_2" },
                                fseq,
                                w.fx.muzzles.len(),
                            );
                            println!("{fxmsg}");
                            self.push_log(fxmsg);
                        }
                    }
                }
                // 周期汇总（每 30 个驱动 tick ≈0.5s）：门阻塞 tick 数与候选/拒绝计数。
                if demo.frames >= w.next_periodic_log_frame {
                    while w.next_periodic_log_frame <= demo.frames {
                        w.next_periodic_log_frame += M2APPROACH_TRACE_EVERY;
                    }
                    let st = &w.stats;
                    let msg = format!(
                        "[SLG-WE200 t={:.2}s f={} state={} {} dist={:.2}] 周期汇总（每 {} 驱动 tick）：driven_ticks={} reloads={} | \
                         门阻塞 preheat_ticks={} cooldown_gates={} class_gates={} barrel_gates={} paused_ticks={} | \
                         候选 attempts={} would_fire={}(barrel0={},barrel1={}) rejected(range={},angle={},outer={},skipped_target_invalid_ticks={}) | \
                         fired(478A80实际发弹)={} rejected_fuel={} | ammo_fuel={}（WE200 -5×fired）total_fuel={}（=初始−里程耗−ammo_fuel−bridge两笔800；mile_fuel 与 ammo_fuel 分开）| \
                         弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) total_damage={} expired(range={},maxAge={},targetDead={}) | cooldown={:.4} preheat={:.4} timers=[{:.3},{:.3}] | muzzle0=({:.3},{:.3},{:.3}) aim=({:.3},{:.3},{:.3}) | \
                         目标HP={}/{} killedBy={:?} | 弹体=结构体We200Shot；碰撞=真实模型包围球debug近似（非原版CShot几何）；伤害=4751E0公式；扣血门bit0x20部分取证假设",
                        t,
                        demo.frames,
                        state_drive,
                        state_label,
                        demo.task.dist,
                        M2APPROACH_TRACE_EVERY,
                        st.driven_ticks,
                        st.reloads,
                        st.preheat_blocked_ticks,
                        st.cooldown_blocked_gates,
                        st.class_blocked_gates,
                        st.barrel_blocked_gates,
                        st.paused_ticks,
                        st.candidate_attempts,
                        st.would_fire,
                        st.would_fire_barrel[0],
                        st.would_fire_barrel[1],
                        st.rejected_range,
                        st.rejected_angle,
                        st.rejected_outer,
                        st.skipped_target_invalid_ticks,
                        st.shots_spawned,
                        st.rejected_fuel,
                        st.ammo_fuel_spent,
                        tick.fuel_after,
                        w.shots.spawned,
                        w.shots.active_count(),
                        w.shots.hits,
                        w.shots.hits_hp_applied,
                        w.shots.hits_gate_closed,
                        w.shots.hit_damage_total,
                        w.shots.expired_range,
                        w.shots.expired_max_age,
                        w.shots.expired_target_dead,
                        tick.cooldown_after,
                        tick.preheat_after,
                        tick.timers_after[0],
                        tick.timers_after[1],
                        inputs.muzzles[0].pos[0],
                        inputs.muzzles[0].pos[1],
                        inputs.muzzles[0].pos[2],
                        tick.aim[0],
                        tick.aim[1],
                        tick.aim[2],
                        self.units[target_idx].hp,
                        self.units[target_idx].max_hp,
                        w.killed_by,
                    );
                    println!("{msg}");
                    self.push_log(msg);
                }
                // ---------------- docs/237：WE202 槽3 火控（独立状态；仅 m2heavy 时 Some）----------------
                if let Some(h) = w.we202.as_mut() {
                    let t_local = w
                        .skeleton
                        .get(super::weapon::WE202_TURRET_FRAME)
                        .expect("setup 已校验 ou03_Turret_04 存在");
                    let m_local = w
                        .skeleton
                        .get(super::weapon::WE202_MUZZLE_FRAME)
                        .expect("setup 已校验 muzzle04_1 存在");
                    let t_world = mat4_mul(&t_local, &unit_rows);
                    let m_world = mat4_mul(&m_local, &unit_rows);
                    let fuel_now = self.units[owner_idx].fuel;
                    let inp202 = WeaponTickInputs {
                        turret: frame_pose(&t_world),
                        muzzles: [frame_pose(&m_world), frame_pose(&m_world)],
                        target: WeaponTarget {
                            pos: demo.target_pos,
                            speed: 0.0,
                            forward: demo.target_forward,
                            class_selector: w.target_class_selector,
                            target_1192_positive: self.units[target_idx].alive,
                        },
                        owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002
                        paused_448: false,
                        paused_452: false,
                        special_weapon64: false, // WE202 +64=0x202 != ctx+24=0x104
                        fuel: fuel_now,
                        owner_rng_threshold_sum: owner_rng_sum,
                    };
                    let tick2 = h.fc.tick(&inp202, dt);
                    if tick2.fuel_after != tick2.fuel_before {
                        self.units[owner_idx].fuel = tick2.fuel_after;
                        demo.unit.fuel = tick2.fuel_after;
                    }
                    let first2 = h.stats.driven_ticks == 0;
                    if first2 {
                        h.next_periodic_log_frame = demo.frames + M2APPROACH_TRACE_EVERY;
                    }
                    h.stats.record(&tick2, state_drive, demo.frames);
                    let t2 = self.battle_elapsed;
                    if first2 {
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} {} dist={:.2}] 首次驱动（槽3 独立火控，不与 WE200 共用 cooldown/preheat/timer/fuel 状态）：合并 tick=478690 入口冷却递减 + 479090 非提前量（+188=45°/s>1e-4 且 +184=250≥1e-4 → aim=target.pos，不二分、不用+216）→ 479560 +24=0 立即返回（不转炮塔）；\
                             preheat 0.1s 节拍 → cooldown<=1e-4/mask 0x04&位值/管数>0 门 → timer=0 单管 → 479B50：射程 dist(turret04.pos, target.pos)∈[2000,4000]、θ=acos(fwd(muzzle04_1 世界) · normalize(aim−muzzlePos))≤10° → would_fire → 478A80 fuel<1 拒/足则扣1、写 cooldown=20s、发射 | \
                             turret=({:.4},{:.4},{:.4}) muzzle04_1=({:.4},{:.4},{:.4}) aim=({:.4},{:.4},{:.4})（=target.pos）lead_t={:.4}s cooldown={:.4} preheat={:.4} timer={:.1} fuel={}（tick 后）| 发射/命中/伤害/CEffect/SE 见 [SLG-WE202] WOULD_FIRE/LAUNCH/HIT/EXPIRE 与 [SLG-WE202-FX]/[SLG-WE202-SFX]",
                            t2,
                            demo.frames,
                            state_drive,
                            state_label,
                            demo.task.dist,
                            inp202.turret.pos[0], inp202.turret.pos[1], inp202.turret.pos[2],
                            inp202.muzzles[0].pos[0], inp202.muzzles[0].pos[1], inp202.muzzles[0].pos[2],
                            tick2.aim[0], tick2.aim[1], tick2.aim[2],
                            tick2.lead_time,
                            tick2.cooldown_after,
                            tick2.preheat_after,
                            h.fc.timer,
                            tick2.fuel_after,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                    }
                    for c in &tick2.candidates {
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} {} dist={:.2}] slot=3 barrel=0 WOULD_FIRE={} reject={} θ={:.5}° tol={:.5}° | \
                             turretPos=({:.3},{:.3},{:.3}) muzzlePos=({:.3},{:.3},{:.3}) aim=({:.3},{:.3},{:.3}) range={:.3}（turret04.pos→target.pos）| \
                             dirRaw=({:.5},{:.5},{:.5}) fireDir=({:.5},{:.5},{:.5}) fwd=({:.5},{:.5},{:.5}) spread=0°（+156=0；RNG 仍两次自增 idx={}）| \
                             cooldown={:.4} (cd_eval={:.4}) preheat={:.4} timer={:.1}（哨兵）| fired={} fireReject={} fuel {}→{}（-1 仅当 fired；不足→拒发/不写冷却/不生成弹）E+68={} E+72={} rngCertain={}",
                            t2,
                            demo.frames,
                            state_drive,
                            state_label,
                            demo.task.dist,
                            c.would_fire,
                            c.reject.map_or("none", |r| r.label()),
                            c.theta_deg,
                            c.tolerance_deg,
                            inp202.turret.pos[0], inp202.turret.pos[1], inp202.turret.pos[2],
                            c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                            c.aim[0], c.aim[1], c.aim[2],
                            c.range,
                            c.dir_raw[0], c.dir_raw[1], c.dir_raw[2],
                            c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                            c.muzzle_fwd[0], c.muzzle_fwd[1], c.muzzle_fwd[2],
                            h.fc.rng_index,
                            tick2.cooldown_after,
                            c.cooldown_at_eval,
                            tick2.preheat_after,
                            c.timer_reset,
                            c.fired,
                            c.fire_reject.map_or("none", |r| r.label()),
                            c.fuel_before,
                            c.fuel_after,
                            c.e68,
                            c.e72,
                            c.rng_flags_certain,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                        if c.fired {
                            let src = owner_coeffs_now;
                            let tc = w.target_coeffs;
                            let frame_id = w.skeleton.index_of(super::weapon::WE202_MUZZLE_FRAME).unwrap_or(0);
                            let spawned = match src.as_ref() {
                                Some(src) => h.shots.spawn_from_candidate(
                                    c,
                                    demo.frames,
                                    src,
                                    &tc,
                                    frame_id,
                                    w.target_sphere.radius,
                                ),
                                None => None,
                            };
                            if let Some(id) = spawned {
                                let off = h
                                    .shots
                                    .missiles
                                    .iter()
                                    .find(|m| m.id == id)
                                    .map_or([0.0; 3], |m| m.offset_local);
                                let off_len = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
                                let lmsg = format!(
                                    "[SLG-WE202 t={:.2}s f={} state={}] LAUNCH shot={} slot=3 barrel=0 bornFrame={} | \
                                     muzzleFrameId={}（E+132，骨架命名帧下标）muzzlePos=({:.4},{:.4},{:.4})（E+116 = 真实 muzzle04_1 世界位置）dir=({:.6},{:.6},{:.6})（E+120 = dirSpread = dirRaw；spread=0°）up=({:.4},{:.4},{:.4})（E+124）| \
                                     E: weaponType=0x{:04X} mask=0x{:X} power={:.1} fuelCost={} speed={:.1} maxAge={:.3}s range={:.1} minRange={:.1} E+68={} E+72={} E+140=0 E+144={} E+148={:?} E+152={:?} | turn=0.78539813rad/s(45°/s) maxSpeed=800 minSpeed=250 accel=250 +208=0.25π +212=0.75π | \
                                     fuel {}→{}（-1；mile 燃料另已扣）| 生成结构体 We202Missile（非748B CShot）：出生 age=0 pos=muzzlePos 本 tick 不前进；下一 tick 起 dt=1/60：age<20s 归巢 aimPoint=target.pos+目标3x3×offsetLocal({:.4},{:.4},{:.4})（|offset|={:.4}≤0.5R={:.4}；确定性替身，省略 wobble）、最大转向 45°/s 轴角旋转、当前方向与期望夹角≤135°加速+250/s />135°减速−250/s、速度 clamp[250,800]、pos += dir×speed_old×dt、速度更新 speed+accel×dt；age≥20s 恒速直飞（近似）；寿命30s；线段-包围球（半径{:.4}+自半径0）命中一次→4751E0 f32 4200伤害/发（无AOE/近炸/多目标）| \
                                     弹体主模型 oe403A/oe250A 未绘制（见 docs/237 限制）；枪口 CEffect oe103A01 0.133s / SE fire15（SE49）+ flying07（SE33，发射时近似一次）",
                                    t2,
                                    demo.frames,
                                    state_drive,
                                    id,
                                    demo.frames,
                                    frame_id,
                                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                                    c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                                    super::weapon::WE202_TYPE_CODE,
                                    super::weapon::WE202_CLASS_MASK,
                                    super::weapon::WE202_POWER,
                                    super::weapon::WE202_FUEL_COST,
                                    super::weapon::WE202_BULLET_SPEED,
                                    super::weapon::WE202_LIFETIME,
                                    super::weapon::WE202_MAX_RANGE,
                                    super::weapon::WE202_MIN_RANGE,
                                    c.e68,
                                    c.e72,
                                    super::weapon::WE202_WEAPON_392,
                                    super::weapon_shot::WE202_EVENT_HIT_CEFFECT,
                                    super::weapon_shot::WE202_EVENT_HIT_SE,
                                    c.fuel_before,
                                    c.fuel_after,
                                    off[0], off[1], off[2],
                                    off_len,
                                    0.5 * w.target_sphere.radius,
                                    w.target_sphere.radius,
                                );
                                println!("{lmsg}");
                                self.push_log(lmsg);
                                let born_at = self.battle_elapsed;
                                let fseq = h.fx.record_muzzle(
                                    id,
                                    c.muzzle_pos,
                                    c.fire_dir,
                                    c.muzzle_up,
                                    0,
                                    demo.frames,
                                    born_at,
                                );
                                self.push_sfx_event(SlgSfxEvent::We202Fire);
                                self.push_sfx_event(SlgSfxEvent::We202Fly);
                                let fxmsg = format!(
                                    "[SLG-WE202-FX] t={:.2}s f={} LAUNCH shot={} barrel=0｜枪口 CEffect=SLG_EFFECT_MUZZLE_LargeBeam002（EFSm2Nm #103 → EffectsA #103=oe103A.tbl → Effect0 oe103A01.mox：真实网格+真实 motion，表 start 0/fade_in 0/hold 0.003/fade_out 0.13，寿命 0.133s；真实资产尺度 base_scale=1.0，不做展示归一；沿 E+120 dir=({:.4},{:.4},{:.4}) / E+124 up=({:.4},{:.4},{:.4}) 定向，局部 +Z→dir）｜锚点 muzzlePos=({:.4},{:.4},{:.4})（muzzle04_1 真实世界位置）｜记录 #{}，activeMuzzles={}｜同 tick 入队 [SLG-WE202-SFX] fire15（SE49）+ flying07（SE33，发射时近似一次）",
                                    t2,
                                    demo.frames,
                                    id,
                                    c.fire_dir[0], c.fire_dir[1], c.fire_dir[2],
                                    c.muzzle_up[0], c.muzzle_up[1], c.muzzle_up[2],
                                    c.muzzle_pos[0], c.muzzle_pos[1], c.muzzle_pos[2],
                                    fseq,
                                    h.fx.muzzles.len(),
                                );
                                println!("{fxmsg}");
                                self.push_log(fxmsg);
                            }
                        }
                    }
                    if demo.frames >= h.next_periodic_log_frame {
                        while h.next_periodic_log_frame <= demo.frames {
                            h.next_periodic_log_frame += M2APPROACH_TRACE_EVERY;
                        }
                        let st = &h.stats;
                        let msg = format!(
                            "[SLG-WE202 t={:.2}s f={} state={} {} dist={:.2}] 周期汇总（每 {} 驱动 tick）：driven_ticks={} reloads={} | 门阻塞 preheat={} cooldown={} class={} barrel={} paused={} | 候选 attempts={} would_fire={} rejected(range={},angle={},outer={},skipped_target_invalid_ticks={}) | fired(478A80实际发弹)={} rejected_fuel={} | ammo_fuel={}（WE202 −1×fired）| 弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) total_damage={} formula_damage={} expired(maxAge={},targetDead={}) | cooldown={:.4} preheat={:.4} timer={:.2} | muzzle04_1=({:.3},{:.3},{:.3}) aim=({:.3},{:.3},{:.3}) | 目标HP={}/{} killedBy={:?}",
                            t2,
                            demo.frames,
                            state_drive,
                            state_label,
                            demo.task.dist,
                            M2APPROACH_TRACE_EVERY,
                            st.driven_ticks,
                            st.reloads,
                            st.preheat_blocked_ticks,
                            st.cooldown_blocked_gates,
                            st.class_blocked_gates,
                            st.barrel_blocked_gates,
                            st.paused_ticks,
                            st.candidate_attempts,
                            st.would_fire,
                            st.rejected_range,
                            st.rejected_angle,
                            st.rejected_outer,
                            st.skipped_target_invalid_ticks,
                            st.shots_spawned,
                            st.rejected_fuel,
                            st.ammo_fuel_spent,
                            h.shots.spawned,
                            h.shots.active_count(),
                            h.shots.hits,
                            h.shots.hits_hp_applied,
                            h.shots.hits_gate_closed,
                            h.shots.hit_damage_total,
                            h.shots.hit_formula_damage_total,
                            h.shots.expired_max_age,
                            h.shots.expired_target_dead,
                            tick2.cooldown_after,
                            tick2.preheat_after,
                            h.fc.timer,
                            inp202.muzzles[0].pos[0], inp202.muzzles[0].pos[1], inp202.muzzles[0].pos[2],
                            tick2.aim[0], tick2.aim[1], tick2.aim[2],
                            self.units[target_idx].hp,
                            self.units[target_idx].max_hp,
                            w.killed_by,
                        );
                        println!("{msg}");
                        self.push_log(msg);
                    }
                }
            }
        } else if !target_alive {
            // MU201 阵亡后停：489E50 目标失效→47E170 Brake/return 1；不再调用 WE200 火控（无有效目标）。
            if let Some(w) = demo.weapon.as_mut() {
                if w.stats.driven_ticks > 0 {
                    w.stats.skipped_target_invalid_ticks += 1;
                    if !w.logged_stop {
                        w.logged_stop = true;
                        let st = &w.stats;
                        let msg = format!(
                            "[SLG-WE200 t={:.2}s f={}] 停止驱动：MU201 alive=false（目标失效；489E50 走 47E170 Brake/return 1）→ 此后不再调用 WE200 火控（无有效目标）；\
                             此前 driven_ticks={} reloads={} candidates={} would_fire={}(barrel0={},barrel1={}) rejected(range={},angle={},outer={}) cooldown={:.4} timers=[{:.3},{:.3}] | \
                             fired(实际发弹)={} rejected_fuel={} ammo_fuel={} shots(spawned={},hits={},hpApplied={},gateClosed={},damage={},expiredRange={}) killedBy={:?} activeLeft={}",
                            self.battle_elapsed,
                            demo.frames,
                            st.driven_ticks,
                            st.reloads,
                            st.candidate_attempts,
                            st.would_fire,
                            st.would_fire_barrel[0],
                            st.would_fire_barrel[1],
                            st.rejected_range,
                            st.rejected_angle,
                            st.rejected_outer,
                            w.fc.cooldown,
                            w.fc.timers[0],
                            w.fc.timers[1],
                            st.shots_spawned,
                            st.rejected_fuel,
                            st.ammo_fuel_spent,
                            w.shots.spawned,
                            w.shots.hits,
                            w.shots.hits_hp_applied,
                            w.shots.hits_gate_closed,
                            w.shots.hit_damage_total,
                            w.shots.expired_range,
                            w.killed_by,
                            w.shots.active_count(),
                        );
                        println!("{msg}");
                        self.push_log(msg);
                    }
                }
                if let Some(h) = w.we202.as_mut() {
                    if h.stats.driven_ticks > 0 {
                        h.stats.skipped_target_invalid_ticks += 1;
                        if !h.logged_stop {
                            h.logged_stop = true;
                            let st = &h.stats;
                            let msg = format!(
                                "[SLG-WE202 t={:.2}s f={}] 停止驱动：MU201 alive=false（目标失效；489E50 走 47E170 Brake/return 1）→ 此后不再调用 WE202 火控（无有效目标；在飞导弹下一 tick 起按目标死亡失效 TargetDead）；\
                                 此前 driven_ticks={} reloads={} candidates={} would_fire={} rejected(range={},angle={},outer={}) cooldown={:.4} preheat={:.4} timer={:.2} | fired(实际发弹)={} rejected_fuel={} ammo_fuel={} shots(spawned={},active={},hits={},hpApplied={},gateClosed={},damage={},formula={},expiredMaxAge={},expiredTargetDead={}) killedBy={:?}",
                                self.battle_elapsed,
                                demo.frames,
                                st.driven_ticks,
                                st.reloads,
                                st.candidate_attempts,
                                st.would_fire,
                                st.rejected_range,
                                st.rejected_angle,
                                st.rejected_outer,
                                h.fc.cooldown,
                                h.fc.preheat,
                                h.fc.timer,
                                st.shots_spawned,
                                st.rejected_fuel,
                                st.ammo_fuel_spent,
                                h.shots.spawned,
                                h.shots.active_count(),
                                h.shots.hits,
                                h.shots.hits_hp_applied,
                                h.shots.hits_gate_closed,
                                h.shots.hit_damage_total,
                                h.shots.hit_formula_damage_total,
                                h.shots.expired_max_age,
                                h.shots.expired_target_dead,
                                w.killed_by,
                            );
                            println!("{msg}");
                            self.push_log(msg);
                        }
                    }
                }
            }
        }
        // debug bridge：状态 2 的动作帧（47E0B0 + 4847C0 位置）且目标存活、尚未发过束 → 调既有 0x1002
        // 特殊束切片 step_beam_unit；它内部按真实距离门 (Q+316=1000, Q+312=4000) 决定发射时机。
        // 发射后只要目标还活着就每 tick 继续调 step_beam_unit：既有切片的束飞行/命中计时
        // （+1856 槽1 请求、3.0s 飞行、命中结算）都在这一个函数里推进；不调用它计时就停住（首次
        // 真机跑已暴露：只调“发射那一 tick”导致 BeamStart 后永不 BeamHit）。
        // **不是** 4847C0→479090→479B50 普通武器链的自然结果；伤害/计时全部沿用既有切片。
        let attack_run_action = matches!(step.action, TaskAction::FullThrottle);
        // docs/234：m2gunfight **绝不** 调用 0x1002 特殊束切片（无 debug bridge）；旧 m2approach 逐字不变。
        if !gunfight && self.units[target_idx].alive && !demo.task_done {
            let shots_before = self.units[owner_idx]
                .combat
                .as_ref()
                .map_or(0, |c| c.beam_shots);
            if shots_before > 0 {
                // 已发射：继续推进既有 0x1002 切片的飞行/命中计时（每 tick 一次，直到目标阵亡）。
                let _ = self.step_beam_unit(owner_idx, target_idx, dt);
            } else if attack_run_action {
                // 尚未发射：只在状态 2 动作帧（47E0B0 + 4847C0 位置）尝试；切片内部按真实距离门决定是否出膛。
                demo.bridge_calls += 1;
                let dx = self.units[target_idx].pos[0] - self.units[owner_idx].pos[0];
                let dy = self.units[target_idx].pos[1] - self.units[owner_idx].pos[1];
                let dz = self.units[target_idx].pos[2] - self.units[owner_idx].pos[2];
                let dist_now = (dx * dx + dy * dy + dz * dz).sqrt();
                let _ = self.step_beam_unit(owner_idx, target_idx, dt);
                let shots_after = self.units[owner_idx]
                    .combat
                    .as_ref()
                    .map_or(0, |c| c.beam_shots);
                if shots_after > 0 {
                    demo.bridge_fired_at = Some(self.battle_elapsed);
                    let msg = format!(
                        "[SLG-DEMO t={:.2}s f={}] debug bridge：状态2 ATTACK-RUN 动作帧内显式调用既有 0x1002 特殊束切片 step_beam_unit（451E30 真实距离门：直线距离 {:.1} ∈ (1000,4000)）；\
                         这是 debug bridge 到特殊束路径，**非普通武器链** 4847C0→479090→47950/479B50，也非 489E50 的自然结果；**画面里的光束来自此既有 451E30 特殊束 debug bridge，不是 WE200 机关炮**；WE200 是另一条独立的 debug 普通武器链（478A80→结构体弹体→真实模型包围球近似→4751E0，见 `[SLG-WE200] FIRE/HIT/EXPIRE` 日志），与光束互不顶替，两者都写同一个 M1Unit.hp（WE200 先扣会使光束剩余 HP 变少：如实记录，不改光束公式）。只发一次（此后每 tick 继续调 step_beam_unit 推进切片自身的束飞行/命中计时直到目标阵亡），伤害/计时按既有切片（不新增/不改公式）",
                        self.battle_elapsed, demo.frames, dist_now
                    );
                    println!("[SLG] {msg}");
                    self.push_log(msg);
                }
            }
        }
        // docs/245（**仅 preview=true**）：MU201 槽0 真实武器 WE670 还击 MU101 —— 与 WE200 的
        // 「owner 移动 / target 静止」方向相反，跑在同一 tick 内（不另开 step，避免与 battle_elapsed
        // 与时序冲突）。preview=false 时 `ef_return_fire` 恒 None → 本段一行不执行、日志也不打。
        if demo.preview {
            self.debug_ef_return_fire_step(&mut demo, dt);
        }
        // 击杀归因：WE200 命中路径已写 Some("WE200")；否则若本 tick 目标已死 → 是既有 0x1002 bridge。
        if !self.units[target_idx].alive {
            if let Some(w) = demo.weapon.as_mut() {
                if w.killed_by.is_none() && !gunfight {
                    w.killed_by = Some("0x1002");
                }
            }
        }
        // 目标阵亡时刻（击杀者按实际命中路径记录）记录。
        if !self.units[target_idx].alive && demo.target_died_at.is_none() {
            demo.target_died_at = Some(self.battle_elapsed);
            let killer = demo
                .weapon
                .as_ref()
                .and_then(|w| w.killed_by)
                .unwrap_or(if gunfight { "UNKNOWN" } else { "0x1002" });
            let msg = format!(
                "[SLG-MOVE t={:.2}s f={}] MU201 目标已被 {} 击毁（alive=false, hp={}）；下一 tick 489E50 将走目标失效→47E170/return 1；WE200 命中数={} 总伤害={}（若 killer=WE200 则 0x1002 bridge 未参与/未顶替；若 killer=0x1002 则 WE200 已先扣到当前 HP 后由光束收尾）",
                self.battle_elapsed,
                demo.frames,
                killer,
                self.units[target_idx].hp,
                demo.weapon.as_ref().map_or(0, |w| w.shots.hits),
                demo.weapon.as_ref().map_or(0, |w| w.shots.hit_damage_total),
            );
            println!("[SLG] {msg}");
            self.push_log(msg);
            if demo.heavy {
                if let Some(h) = demo.weapon.as_ref().and_then(|w| w.we202.as_ref()) {
                    let wmsg = format!(
                        "[SLG-WE202 t={:.2}s f={}] 目标阵亡归因核对：killer={}（按实际命中路径）；WE202 槽3 命中数={} 公式伤害合计={} HP实扣合计={} 发弹数={}（冷却20s/寿命30s/燃料1每发；WE202 与 WE200 是仅有的两个普通武器伤害来源；无0x1002 bridge）",
                        self.battle_elapsed, demo.frames, killer, h.shots.hits, h.shots.hit_formula_damage_total, h.shots.hit_damage_total, h.shots.spawned
                    );
                    println!("{wmsg}");
                    self.push_log(wmsg);
                }
            }
        }
        // docs/241：preview=true → **绝不**执行压 MU103 的 debug 收尾夹具、**绝不**进入 M1
        // judge/finalize/outcome。MU201 真实 HP→0 且击毁 oe050A 爆炸演出（3.0s > 2.41s 总寿命）
        // 播完后，只置独立的 `preview_finished`（预览结束，不是原版胜负）。
        if demo.preview {
            if !demo.preview_finished {
                // docs/241：MU201 被击毁 → 等 oe050A 击毁爆炸（3.0s）播完。
                let since_death = demo
                    .target_died_at
                    .map(|t| self.battle_elapsed - t)
                    .unwrap_or(-1.0);
                // docs/245：**MU101 被 MU201 槽0 WE670 击毁** → 等 oe338A 击毁爆炸（1.0s）播完后同样
                // 置 `preview_finished`（走 docs/241 的冻结/快照恢复路径；last_code/outcome/win 恒 None，
                // 不结算原版胜负、不写回剧情）。两个方向谁先死都如实记录，不预设。
                let mu101_killed_at = demo
                    .ef_return_fire
                    .as_ref()
                    .and_then(|ef| ef.killed_at);
                let since_mu101_death = mu101_killed_at
                    .map(|t| self.battle_elapsed - t)
                    .unwrap_or(-1.0);
                let mu101_kill_due = mu101_killed_at.is_some()
                    && since_mu101_death >= super::real3d::FX_MU101_DESTROY_LIFETIME;
                if since_death >= M2GUNFIGHT_FINISH_DELAY || mu101_kill_due {
                    demo.preview_finished = true;
                    let t = self.battle_elapsed;
                    // docs/251：`m2realjudge` 的“预览结束”只表示**我方观战结束**，不是战斗结束：
                    // 计时/judge 继续跑（结局由 judge 决定）。这里只打一行诚实的现状，不改任何数值，
                    // 也**不**沿用 preview 那句 “last_code=None / 不进入 judge” 的文案（那对本路线是假的）。
                    if demo.real_judge {
                        let (aw_alive, ef_alive) = self.living_counts();
                        let line = format!(
                            "[SLG-REALJUDGE t={:.2}s f={}] 观战结束（preview_finished=true）但**不结算**：\
                             MU101 hp={} alive={} · MU201 hp={} alive={} · MU103 hp={} alive={}；\
                             存活 AW {aw_alive}/{} EF {ef_alive}/{} · last_code={:?} win={:?}（judge 仍在跑；\
                             本路线不恢复快照、不回 M1 等待；结局由 M1 七条判定决定：13 EF 全灭→code 1、900s 到→code 6、MU103 死→code 7）",
                            t,
                            demo.frames,
                            self.units[owner_idx].hp,
                            self.units[owner_idx].alive,
                            self.units[target_idx].hp,
                            self.units[target_idx].alive,
                            self.unit("MU103").map_or(-1, |u| u.hp),
                            self.unit("MU103").is_some_and(|u| u.alive),
                            self.aw_total,
                            self.ef_total,
                            self.last_code,
                            self.win,
                        );
                        println!("[SLG] {line}");
                        self.push_log(line);
                        self.debug_m2approach = Some(demo);
                        return;
                    }
                    let killer = demo
                        .weapon
                        .as_ref()
                        .and_then(|w| w.killed_by)
                        .unwrap_or("WE200/WE202");
                    let u201 = &self.units[target_idx];
                    let u101 = &self.units[owner_idx];
                    let (u103_hp, u103_alive) = self
                        .units
                        .iter()
                        .find(|u| u.mu_id == "MU103")
                        .map_or((-1, false), |u| (u.hp, u.alive));
                    let ef_stats = demo.ef_return_fire.as_ref().map(|ef| {
                        (
                            ef.shots.spawned,
                            ef.shots.hits,
                            ef.shots.hit_damage_total,
                            ef.killed_at.is_some(),
                            ef.rejected_range,
                            ef.rejected_angle,
                            ef.first_in_range_frame,
                            ef.first_in_range_dist,
                        )
                    });
                    let line = if mu101_killed_at.is_some() {
                        // docs/245：MU101 被 MU201 的 WE670 打掉（与 docs/241 的 MU201 被击毁句式对称）。
                        let (spawned, hits, dmg, _, rej_range, rej_angle, first_f, first_d) = ef_stats
                            .unwrap_or((0, 0, 0, true, 0, 0, None, None));
                        format!(
                            "[SLG-PREVIEW t={:.2}s f={}] 真实战斗预览结束：MU101 被击毁（MU201 槽0 WE670 真实子集；不结算原版胜负）｜MU201 hp={} alive={} · MU101 hp={} alive={}；MU103 hp={} uv={}（未被夹具改动）；WE670 发弹={} 命中={} 扣血={}（3 管齐射/冷却2.0s/射程[1000,4000]）· 首次进入射程 f={:?} dist={:?} · 拒发 range={} angle={}；击毁爆炸 oe338A01（1.0s，真实 SLG_EFFECT_DESTROY_MinimumExplosion008→EFSm2Nm #338）已播完；last_code=None win=None outcome=None；不进入 M1 judge/finalize、不写回剧情；按 Backspace 或 Enter/左键 返回 M1 等待",
                            t,
                            demo.frames,
                            u201.hp,
                            u201.alive,
                            u101.hp,
                            u101.alive,
                            u103_hp,
                            u103_alive,
                            spawned,
                            hits,
                            dmg,
                            first_f,
                            first_d,
                            rej_range,
                            rej_angle,
                        )
                    } else {
                        format!(
                            "[SLG-PREVIEW t={:.2}s f={}] 真实战斗预览结束：MU201 被击毁（WE200/WE202真实子集；不结算原版胜负）｜killer={killer} MU201 hp={} alive={}；MU101 hp={} alive={}（未被 WE670 击毁）· MU103 hp={} alive={}（未被夹具改动）；WE670 发弹={:?} 命中={:?}；last_code=None win=None outcome=None；不进入 M1 judge/finalize；按 Backspace 或 Enter/左键 返回 M1 等待",
                            t,
                            demo.frames,
                            u201.hp,
                            u201.alive,
                            u101.hp,
                            u101.alive,
                            u103_hp,
                            u103_alive,
                            ef_stats.map(|s| s.0),
                            ef_stats.map(|s| s.1),
                        )
                    };
                    println!("[SLG] {line}");
                    self.push_log(line);
                }
            }
        // 收尾夹具（仅 debug 演示；不改默认局）：目标阵亡后等爆炸演完（或安全上限）→ 把受保护单位
        // MU103 置阵亡，让既有 M1 占位 judge 自然判 code 7 → GameOver，给本 debug 路线确定 outcome。
        } else if !demo.finish_done {
            let since_death = demo
                .target_died_at
                .map(|t| self.battle_elapsed - t)
                .unwrap_or(-1.0);
            // docs/234：m2gunfight 没有 80s 安全上限（目标存活时必须继续真实回转循环；只有在目标阵亡后
            // 才触发收尾夹具）。docs/235：m2gunfight 的延迟从 1.6s 改为 3.0s（> 真实 oe050A 总寿命
            // 2.41s），让 WE200 击毁爆炸自然播满并在 PASS 前拍到 late 尾段；旧 m2approach 仍 1.6s。
            let finish_delay = if gunfight {
                M2GUNFIGHT_FINISH_DELAY
            } else {
                M2APPROACH_FINISH_DELAY
            };
            let due = since_death >= finish_delay
                || (!gunfight && self.battle_elapsed >= M2APPROACH_SAFETY_FINISH);
            if due {
                demo.finish_done = true;
                let msg = if let Some(m) = self
                    .units
                    .iter_mut()
                    .find(|u| u.mu_id == "MU103" && u.alive)
                {
                    let old = m.hp;
                    m.hp = 0;
                    m.alive = false;
                    format!(
                        "[SLG-DEMO t={:.2}s f={}] {route} 收尾夹具（仅 debug 演示；不改默认局）：受保护单位 MU103 HP {}→0/阵亡 → 既有 M1 占位 judge 自然判负 code=7 → GameOver（原版此时并无此效果；只为给本 debug 路线确定 outcome）",
                        self.battle_elapsed, demo.frames, old,
                    )
                } else {
                    format!(
                        "[SLG-DEMO t={:.2}s f={}] {route} 收尾夹具到点但找不到存活 MU103（无法触发 code 7）",
                        self.battle_elapsed, demo.frames
                    )
                };
                println!("[SLG] {msg}");
                self.push_log(msg);
            }
        }
        // 轨迹摘要日志（每 30 tick ≈ 0.5s）。
        if demo.frames >= demo.next_trace {
            while demo.next_trace <= demo.frames {
                demo.next_trace += M2APPROACH_TRACE_EVERY;
            }
            let f = demo.unit.forward();
            let to = [
                demo.target_pos[0] - demo.unit.pos[0],
                demo.target_pos[1] - demo.unit.pos[1],
                demo.target_pos[2] - demo.unit.pos[2],
            ];
            let theta_deg = theta_between(f, to).to_degrees();
            // docs/234：m2gunfight 追加轮次/HP 信息（旧 m2approach 为空串 → 旧日志逐字节不变）。
            let extra = if gunfight {
                format!(
                    " | pass={} entries(state1={},state2={}) reengage(state2→0)={} targetHP={}/{}",
                    demo.reengage_count + 1,
                    demo.state1_entries,
                    demo.state2_entries,
                    demo.reengage_count,
                    self.units[target_idx].hp,
                    self.units[target_idx].max_hp,
                )
            } else {
                String::new()
            };
            let msg = format!(
                "[SLG-MOVE t={:.2}s f={}] state={} {} | s={:.2} accel={:+.0} s∈[{:.0},{:.0}] | F=({:.3},{:.3},{:.3}) P=({:.1},{:.1},{:.1}) | dist={:.1} θ={:.1}° fuel={} | 交接 state1={} state2={} bridge_calls={}{extra}",
                self.battle_elapsed,
                demo.frames,
                demo.task.state.code(),
                demo.task.state.label(),
                demo.unit.s,
                demo.unit.accel,
                demo.unit.s_min,
                demo.unit.s_max,
                f[0],
                f[1],
                f[2],
                demo.unit.pos[0],
                demo.unit.pos[1],
                demo.unit.pos[2],
                demo.task.dist,
                theta_deg,
                demo.unit.fuel,
                demo.handoff_frames_state1,
                demo.handoff_frames_state2,
                demo.bridge_calls
            );
            println!("[SLG] {msg}");
            self.push_log(msg);
        }
        // docs/233（仅 debug 新图 09/10）：首次 WE200 FIRE/HIT 后的短窗口内，把本 tick 的相机临时
        // 覆盖为特效近景机位（标准过肩/追尾取景已在本 tick 前段设过 → 下一 tick 自动恢复）。
        // 只在 `DELAY..=DELAY+2` 三个 tick 生效；旧 8 图时点（01..08）都不落在窗口内，不改默认/
        // 旧路线相机，也不改规则/时序/伤害/燃料。
        if let Some(w) = demo.weapon.as_ref() {
            let fx = &w.fx;
            let in_window = |first: Option<u64>, delay: u64| -> bool {
                first.is_some_and(|f| demo.frames >= f + delay && demo.frames <= f + delay + 2)
            };
            let fire_win = in_window(fx.first_fire_frame, M2APPROACH_WE200_FIRE_SHOT_DELAY);
            let hit_win = in_window(fx.first_hit_frame, M2APPROACH_WE200_HIT_SHOT_DELAY);
            let first_fire_tick = fx
                .first_fire_frame
                .is_some_and(|f| demo.frames == f + M2APPROACH_WE200_FIRE_SHOT_DELAY);
            let first_hit_tick = fx
                .first_hit_frame
                .is_some_and(|f| demo.frames == f + M2APPROACH_WE200_HIT_SHOT_DELAY);
            if let Some(r3d) = self.real3d.as_mut() {
                if hit_win {
                    if let Some(ev) = fx.first_hit.as_ref() {
                        let (back, side, lift) = WE200_HIT_CLOSEUP;
                        if let Some((eye, look, dist)) = r3d.debug_frame_m2approach_fx_closeup(
                            ev.at, ev.dir, ev.up, back, side, lift,
                        ) {
                            if first_hit_tick {
                                let msg = format!(
                                    "[SLG-WE200-FX] t={:.2}s f={} debug 新图 10_we200_hit 特效近景机位（仅该时点窗口；旧 8 图/默认相机不变）：eye=({:.2},{:.2},{:.2}) look=hitPos=({:.3},{:.3},{:.3}) dist={:.2}（真实命中 CEffect 尺度 ±8..16 世界单位在过肩机位仅几像素 → 近景可见）",
                                    self.battle_elapsed,
                                    demo.frames,
                                    eye[0], eye[1], eye[2],
                                    look[0], look[1], look[2],
                                    dist
                                );
                                println!("{msg}");
                                self.push_log(msg);
                            }
                        }
                    }
                } else if fire_win {
                    if let Some(ev) = fx.first_muzzle.as_ref() {
                        let (back, side, lift) = WE200_MUZZLE_CLOSEUP;
                        if let Some((eye, look, dist)) = r3d.debug_frame_m2approach_fx_closeup(
                            ev.at, ev.dir, ev.up, back, side, lift,
                        ) {
                            if first_fire_tick {
                                let msg = format!(
                                    "[SLG-WE200-FX] t={:.2}s f={} debug 新图 09_we200_fire 特效近景机位（仅该时点窗口；旧 8 图/默认相机不变）：eye=({:.2},{:.2},{:.2}) look=muzzlePos=({:.3},{:.3},{:.3}) dist={:.2}（真实枪口 CEffect 尺度峰值 ±13.5 世界单位；不放大资产）",
                                    self.battle_elapsed,
                                    demo.frames,
                                    eye[0], eye[1], eye[2],
                                    look[0], look[1], look[2],
                                    dist
                                );
                                println!("{msg}");
                                self.push_log(msg);
                            }
                        }
                    }
                }
            }
        }
        // docs/237（仅 m2heavy）：新图 WE202 枪口/命中近景窗口（标准过肩/追尾/爆炸近景以外仅本 tick 临时覆盖）。
        if heavy {
            if let Some(h) = demo.weapon.as_ref().and_then(|w| w.we202.as_ref()) {
                let fx2 = &h.fx;
                let hit_win = fx2.first_hit_frame.is_some_and(|f| {
                    demo.frames >= f + M2HEAVY_WE202_HIT_SHOT_DELAY
                        && demo.frames <= f + M2HEAVY_WE202_HIT_SHOT_DELAY + 10
                });
                let fire_win = fx2.first_fire_frame.is_some_and(|f| {
                    demo.frames >= f + M2HEAVY_WE202_FIRE_SHOT_DELAY
                        && demo.frames <= f + M2HEAVY_WE202_FIRE_SHOT_DELAY + 8
                });
                if hit_win {
                    if let Some(ev) = fx2.first_hit.as_ref() {
                        let op = self.units[owner_idx].pos;
                        let mut hx = ev.at[0] - op[0];
                        let mut hz = ev.at[2] - op[2];
                        let hl = (hx * hx + hz * hz).sqrt();
                        if hl > 1e-3 { hx /= hl; hz /= hl; } else { hx = 0.0; hz = -1.0; }
                        let ang = 70.0_f32.to_radians();
                        let vd = [hx * ang.cos() + hz * ang.sin(), 0.0, -hx * ang.sin() + hz * ang.cos()];
                        const SHIFT: f32 = 0.0558;
                        if let Some(r3d) = self.real3d.as_mut() {
                            let _ = r3d.debug_frame_killfx_closeup(
                                ev.at, vd, [0.0, 1.0, 0.0],
                                WE202_HIT_CLOSEUP_BACK, 0.0, 0.0,
                                WE202_HIT_CLOSEUP_BACK * SHIFT,
                            );
                        }
                    }
                } else if fire_win {
                    if let Some(ev) = fx2.first_muzzle.as_ref() {
                        if let Some(r3d) = self.real3d.as_mut() {
                            let _ = r3d.debug_frame_m2approach_fx_closeup(
                                ev.at, ev.dir, ev.up,
                                WE202_MUZZLE_CLOSEUP.0, WE202_MUZZLE_CLOSEUP.1, WE202_MUZZLE_CLOSEUP.2,
                            );
                        }
                    }
                }
                // docs/238（仅 m2heavy）：06_we202_missile_flight 的真实弹体跟拍机位。窗口 =
                // 首发 LAUNCH 后 `FLIGHT_SHOT_DELAY(48)` .. `+WINDOW(4)` tick（≈0.80s，真实飞行期；
                // 与 05 的 +2..+10、07 的 hit+8..+18 都不重叠）。每 tick 都用**本 tick**的活动
                // We202Missile 真实 pos/dir 重算相机 → 跟随真实飞行；不移动/缩放弹体、不改朝向/
                // 物理/规则。窗口结束下一 tick 自动恢复标准过肩/追尾机位。
                let flight_win = fx2.first_fire_frame.is_some_and(|f| {
                    demo.frames >= f + M2HEAVY_WE202_FLIGHT_SHOT_DELAY
                        && demo.frames
                            <= f + M2HEAVY_WE202_FLIGHT_SHOT_DELAY + M2HEAVY_WE202_FLIGHT_SHOT_WINDOW
                });
                if flight_win {
                    if let Some(m) = h.shots.missiles.iter().find(|m| m.active) {
                        let (shot_id, pos, dir, speed, age) = (m.id, m.pos, m.dir, m.speed, m.age);
                        let first_tick = fx2.first_fire_frame.is_some_and(|f| {
                            demo.frames == f + M2HEAVY_WE202_FLIGHT_SHOT_DELAY
                        });
                        let mut cam_log: Option<String> = None;
                        if let Some(r3d) = self.real3d.as_mut() {
                            if let Some((eye, look, dist)) = r3d.debug_frame_m2we202_missile_closeup(
                                pos,
                                dir,
                                [0.0, 1.0, 0.0],
                                super::real3d::WE202_MISSILE_CENTER_AHEAD,
                                WE202_MISSILE_CLOSEUP_BACK,
                                WE202_MISSILE_CLOSEUP_SIDE,
                                WE202_MISSILE_CLOSEUP_LIFT,
                                WE202_MISSILE_CLOSEUP_LOOK_SHIFT_PER_DEPTH,
                            ) {
                                if first_tick {
                                    cam_log = Some(format!(
                                        "[SLG-WE202-MESH] t={:.3}s f={} 06_we202_missile_flight debug 跟拍机位（仅该时点窗口；不改弹体位置/朝向/尺度/规则）：shot#{} age={:.4}s speed={:.2} pos=({:.3},{:.3},{:.3}) dir=({:.5},{:.5},{:.5}) eye=({:.2},{:.2},{:.2}) look=({:.2},{:.2},{:.2}) dist={:.2} hard-coded(back={:.0},side={:.0},lift={:.0}) look_shift_per_depth={:.4}；看点=真实弹体 LOD0 AABB 中点 pos+dir×{:.4}（oe403A_0.x z∈[−5.8185,25.050]），真实尺度 1.0 不放大；窗口内每 tick 按该 tick 真实 pos/dir 重算，结束后恢复标准机位",
                                        self.battle_elapsed,
                                        demo.frames,
                                        shot_id,
                                        age,
                                        speed,
                                        pos[0], pos[1], pos[2],
                                        dir[0], dir[1], dir[2],
                                        eye[0], eye[1], eye[2],
                                        look[0], look[1], look[2],
                                        dist,
                                        WE202_MISSILE_CLOSEUP_BACK,
                                        WE202_MISSILE_CLOSEUP_SIDE,
                                        WE202_MISSILE_CLOSEUP_LIFT,
                                        WE202_MISSILE_CLOSEUP_LOOK_SHIFT_PER_DEPTH,
                                        super::real3d::WE202_MISSILE_CENTER_AHEAD,
                                    ));
                                }
                            }
                        }
                        if let Some(msg) = cam_log {
                            println!("{msg}");
                            self.push_log(msg);
                        }
                    }
                }
                // docs/237：11_target_killed（阵亡后 ~0.033..0.095s）击毁瞬间近景：killer 按实际
                // （WE200 槽0 或 WE202 槽3）。锚点/朝向/时序不变，仅该时点窗口临时换机位；0.095s 起
                // 交给下方 gunfight 的 oe050A 阶段近景（同一真实爆炸实例，不重复触发）。
                if let Some(k) = demo.we200_kill_fx.as_ref() {
                    let age = (self.battle_elapsed - k.killed_at).max(0.0);
                    if (0.033..0.095).contains(&age) {
                        let anchor = [k.world[12], k.world[13], k.world[14]];
                        const BACK: f32 = 1500.0;
                        if let Some(r3d) = self.real3d.as_mut() {
                            if let Some((eye, look, dist)) = r3d.debug_frame_killfx_closeup(
                                anchor,
                                k.view_dir,
                                [0.0, 1.0, 0.0],
                                BACK,
                                0.0,
                                0.0,
                                BACK * 0.0558,
                            ) {
                                if age - 0.033 < 0.02 {
                                    let msg = format!(
                                        "[SLG-KILLFX] t={:.3}s f={} heavy 11_target_killed 击毁瞬间近景（killer={}；仅该时点窗口；不改锚点/朝向/计时/资产尺度）：kill_age={:.3}s eye=({:.2},{:.2},{:.2}) look=({:.2},{:.2},{:.2}) dist={:.1} back={:.0} view_dir=({:.3},{:.3},{:.3})；下一 tick 恢复标准机位",
                                        self.battle_elapsed, demo.frames, k.killer, age,
                                        eye[0], eye[1], eye[2], look[0], look[1], look[2], dist, BACK,
                                        k.view_dir[0], k.view_dir[1], k.view_dir[2],
                                    );
                                    println!("{msg}");
                                    self.push_log(msg);
                                }
                            }
                        }
                    }
                }
            }
        }
        // docs/235（仅 m2gunfight）：新图 11..14 的 `oe050A` 爆炸各阶段在**真实 kill age** 到时的那几个
        // tick，把本 tick 相机临时改为围绕 MU201 真实锚点的爆炸近景（侧向 70°、看点在锚点上方 →
        // 爆炸落在 HUD 顶栏/底栏之间的安全区；不移动锚点、不改朝向/计时/资产尺度、不改任何规则）。
        // 每 tick 开头已按标准过肩/追尾取景，窗口一过下一 tick 自动恢复；窗口宽度 0.04s 只覆盖
        // 到时后 2~3 个 tick（若 pending 截图顺延一帧仍能取到同一阶段）。
        if gunfight {
            if let Some(k) = demo.we200_kill_fx.as_ref() {
                let age = (self.battle_elapsed - k.killed_at).max(0.0);
                const KILLFX_SHOT_AGES: [(f32, f32, &str); 4] = [
                    (0.095, 1500.0, "11_we200_kill_explosion_a01_a02"),
                    (0.19, 1500.0, "12_we200_kill_explosion_early"),
                    (0.99, 2200.0, "13_we200_kill_explosion_mid"),
                    (1.84, 2200.0, "14_we200_kill_explosion_late"),
                ];
                for (th, back, shot) in KILLFX_SHOT_AGES {
                    if age >= th && age < th + 0.04 {
                        let anchor = [k.world[12], k.world[13], k.world[14]];
                        // 让锚点落在画面中心下方 ≈50px（安全区中心）：shift/back = (50/240)·tan(15°)。
                        const KILLFX_LOOK_SHIFT_PER_BACK: f32 = 0.0558;
                        if let Some(r3d) = self.real3d.as_mut() {
                            if let Some((eye, look, dist)) = r3d.debug_frame_killfx_closeup(
                                anchor,
                                k.view_dir,
                                [0.0, 1.0, 0.0],
                                back,
                                0.0,
                                0.0,
                                back * KILLFX_LOOK_SHIFT_PER_BACK,
                            ) {
                                if age - th < 0.02 {
                                    let (fx_prefix, fx_label): (&str, &str) = if heavy {
                                        (
                                            "[SLG-KILLFX]",
                                            match shot {
                                                "11_we200_kill_explosion_a01_a02" => "heavy_kill_explosion_a01_a02",
                                                "12_we200_kill_explosion_early" => "heavy_kill_explosion_early",
                                                "13_we200_kill_explosion_mid" => "heavy_kill_explosion_mid",
                                                _ => "heavy_kill_explosion_late",
                                            },
                                        )
                                    } else {
                                        ("[SLG-WE200-KILLFX]", shot)
                                    };
                                    let msg = format!(
                                        "{fx_prefix} t={:.3}s f={} debug 新图 {} 爆炸近景机位（仅该时点窗口；不改锚点/朝向/计时/资产尺度）：kill_age={:.3}s eye=({:.2},{:.2},{:.2}) look=({:.2},{:.2},{:.2}) dist={:.1} back={:.0} view_dir=({:.3},{:.3},{:.3})；看点在 MU201 真实锚点上方 {:.1} → 爆炸团落在 HUD 顶栏与底栏之间安全区；下一 tick 恢复标准过肩/追尾机位",
                                        self.battle_elapsed,
                                        demo.frames,
                                        fx_label,
                                        age,
                                        eye[0], eye[1], eye[2],
                                        look[0], look[1], look[2],
                                        dist,
                                        back,
                                        k.view_dir[0], k.view_dir[1], k.view_dir[2],
                                        back * KILLFX_LOOK_SHIFT_PER_BACK,
                                    );
                                    println!("{msg}");
                                    self.push_log(msg);
                                }
                            }
                        }
                        break;
                    }
                }
            }
        }
        self.debug_m2approach = Some(demo);
    }

    /// docs/227（仅 debug-tools）：m2approach 观测快照（无 m2approach 时 None；默认局不变）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2approach_snapshot(&self) -> Option<M2ApproachSnapshot> {
        let d = self.debug_m2approach.as_ref()?;
        let unit = &self.units[d.owner_idx];
        let f = d.unit.forward();
        let to = [
            d.target_pos[0] - d.unit.pos[0],
            d.target_pos[1] - d.unit.pos[1],
            d.target_pos[2] - d.unit.pos[2],
        ];
        let z = d.weapon.as_ref().and_then(|w| w.we202.as_ref());
        // docs/245：WE670 还击状态（preview=false → None，所有 we670_* 字段恒 0/false）。
        let ef = d.ef_return_fire.as_ref();
        Some(M2ApproachSnapshot {
            gunfight: d.gunfight,
            heavy: d.heavy,
            real_judge: d.real_judge,
            suppress_placeholder_damage: d.suppress_placeholder_damage,
            frames: d.frames,
            task_state: d.task.state.code(),
            task_done: d.task_done,
            dist: d.task.dist,
            pos: d.unit.pos,
            forward: f,
            speed: d.unit.s,
            accel: d.unit.accel,
            theta_deg: theta_between(f, to).to_degrees(),
            target_alive: unit.alive && self.units[d.target_idx].alive,
            target_pos: d.target_pos,
            bridge_fired: d.bridge_fired_at.is_some(),
            bridge_calls: d.bridge_calls,
            bridge_fired_age: d.bridge_fired_at.map(|t| (self.battle_elapsed - t).max(0.0)),
            beam_shots: unit.combat.as_ref().map_or(0, |c| c.beam_shots),
            target_died_age: d
                .target_died_at
                .map(|t| (self.battle_elapsed - t).max(0.0)),
            battle_elapsed: self.battle_elapsed,
            state1_entered_frame: d.state1_entered_frame,
            state2_entered_frame: d.state2_entered_frame,
            finish_done: d.finish_done,
            state1_entries: d.state1_entries,
            state2_entries: d.state2_entries,
            reengage_count: d.reengage_count,
            last_state1_entered_frame: d.last_state1_entered_frame,
            last_state2_entered_frame: d.last_state2_entered_frame,
            last_reengage_frame: d.last_reengage_frame,
            owner_fuel: unit.fuel,
            we200_enabled: d.weapon.is_some(),
            we200_candidates: d.weapon.as_ref().map_or(0, |w| w.stats.candidate_attempts),
            we200_would_fire: d.weapon.as_ref().map_or(0, |w| w.stats.would_fire),
            we200_barrel_fire: d
                .weapon
                .as_ref()
                .map_or([0, 0], |w| w.stats.would_fire_barrel),
            we200_rejected_range: d.weapon.as_ref().map_or(0, |w| w.stats.rejected_range),
            we200_rejected_angle: d.weapon.as_ref().map_or(0, |w| w.stats.rejected_angle),
            we200_driven_ticks: d.weapon.as_ref().map_or(0, |w| w.stats.driven_ticks),
            we200_reloads: d.weapon.as_ref().map_or(0, |w| w.stats.reloads),
            we200_shots_spawned: d.weapon.as_ref().map_or(0, |w| w.shots.spawned),
            we200_rejected_fuel: d.weapon.as_ref().map_or(0, |w| w.stats.rejected_fuel),
            we200_ammo_fuel: d.weapon.as_ref().map_or(0, |w| w.stats.ammo_fuel_spent),
            we200_hits: d.weapon.as_ref().map_or(0, |w| w.shots.hits),
            we200_hits_hp_applied: d.weapon.as_ref().map_or(0, |w| w.shots.hits_hp_applied),
            we200_hits_gate_closed: d.weapon.as_ref().map_or(0, |w| w.shots.hits_gate_closed),
            we200_total_damage: d.weapon.as_ref().map_or(0, |w| w.shots.hit_damage_total),
            we200_formula_damage_total: d
                .weapon
                .as_ref()
                .map_or(0, |w| w.shots.hit_formula_damage_total),
            we200_expired_range: d.weapon.as_ref().map_or(0, |w| w.shots.expired_range),
            we200_expired_max_age: d.weapon.as_ref().map_or(0, |w| w.shots.expired_max_age),
            we200_expired_target_dead: d.weapon.as_ref().map_or(0, |w| w.shots.expired_target_dead),
            we200_active_shots: d.weapon.as_ref().map_or(0, |w| w.shots.active_count()),
            we200_target_center: d.weapon.as_ref().map_or([0.0; 3], |w| w.target_sphere.center),
            we200_target_radius: d.weapon.as_ref().map_or(0.0, |w| w.target_sphere.radius),
            we200_target_vertices: d.weapon.as_ref().map_or(0, |w| w.sphere_info.vertex_count),
            we200_killed_by: d.weapon.as_ref().and_then(|w| w.killed_by),
            we200_fx_muzzle_spawns: d.weapon.as_ref().map_or(0, |w| w.fx.muzzle_spawned),
            we200_fx_hit_spawns: d.weapon.as_ref().map_or(0, |w| w.fx.hit_spawned),
            we200_fx_muzzle_active: d.weapon.as_ref().map_or(0, |w| w.fx.muzzles.len()),
            we200_fx_hit_active: d.weapon.as_ref().map_or(0, |w| w.fx.hits.len()),
            we200_fx_first_fire_frame: d.weapon.as_ref().and_then(|w| w.fx.first_fire_frame),
            we200_fx_last_fire_frame: d.weapon.as_ref().and_then(|w| w.fx.last_fire_frame),
            we200_fx_first_hit_frame: d.weapon.as_ref().and_then(|w| w.fx.first_hit_frame),
            target_hp: self.units[d.target_idx].hp,
            target_max_hp: self.units[d.target_idx].max_hp,
            we200_kill_fx_frame: d.we200_kill_fx.as_ref().map(|k| k.frame),
            we200_kill_fx_age: d
                .we200_kill_fx
                .as_ref()
                .map(|k| (self.battle_elapsed - k.killed_at).max(0.0)),
            we200_kill_fx_active: d.we200_kill_fx.as_ref().is_some_and(|k| {
                self.last_code.is_none()
                    && (self.battle_elapsed - k.killed_at).max(0.0)
                        < super::real3d::FX_KILL_LIFETIME
            }),
            we200_kill_fx_world: d.we200_kill_fx.as_ref().map(|k| k.world),
            we202_enabled: z.is_some(),
            we202_candidates: z.map_or(0, |h| h.stats.candidate_attempts),
            we202_would_fire: z.map_or(0, |h| h.stats.would_fire),
            we202_reloads: z.map_or(0, |h| h.stats.reloads),
            we202_driven_ticks: z.map_or(0, |h| h.stats.driven_ticks),
            we202_shots_spawned: z.map_or(0, |h| h.shots.spawned),
            we202_rejected_fuel: z.map_or(0, |h| h.stats.rejected_fuel),
            we202_ammo_fuel: z.map_or(0, |h| h.stats.ammo_fuel_spent),
            we202_rejected_range: z.map_or(0, |h| h.stats.rejected_range),
            we202_rejected_angle: z.map_or(0, |h| h.stats.rejected_angle),
            we202_rejected_outer: z.map_or(0, |h| h.stats.rejected_outer),
            we202_hits: z.map_or(0, |h| h.shots.hits),
            we202_hits_hp_applied: z.map_or(0, |h| h.shots.hits_hp_applied),
            we202_hits_gate_closed: z.map_or(0, |h| h.shots.hits_gate_closed),
            we202_total_damage: z.map_or(0, |h| h.shots.hit_damage_total),
            we202_formula_damage_total: z.map_or(0, |h| h.shots.hit_formula_damage_total),
            we202_expired_max_age: z.map_or(0, |h| h.shots.expired_max_age),
            we202_expired_target_dead: z.map_or(0, |h| h.shots.expired_target_dead),
            we202_active_shots: z.map_or(0, |h| h.shots.active_count()),
            we202_cooldown: z.map_or(0.0, |h| h.fc.cooldown),
            we202_preheat: z.map_or(0.0, |h| h.fc.preheat),
            we202_fx_muzzle_spawns: z.map_or(0, |h| h.fx.muzzle_spawned),
            we202_fx_hit_spawns: z.map_or(0, |h| h.fx.hit_spawned),
            we202_fx_muzzle_active: z.map_or(0, |h| h.fx.muzzles.len()),
            we202_fx_hit_active: z.map_or(0, |h| h.fx.hits.len()),
            we202_fx_first_fire_frame: z.and_then(|h| h.fx.first_fire_frame),
            we202_fx_first_hit_frame: z.and_then(|h| h.fx.first_hit_frame),
            kill_fx_killer: d.we200_kill_fx.as_ref().map(|k| k.killer),
            we670_enabled: ef.is_some(),
            we670_turret_yaw_deg: ef.map_or(0.0, |e| e.fc.yaw_accum.to_degrees()),
            we670_turret_pitch_deg: ef.map_or(0.0, |e| e.fc.pitch_accum.to_degrees()),
            we670_turret_turned: ef.is_some_and(|e| e.fc.turret_turned),
            we670_candidates: ef.map_or(0, |e| e.stats.candidate_attempts),
            we670_would_fire: ef.map_or(0, |e| e.stats.would_fire),
            we670_shots_spawned: ef.map_or(0, |e| e.shots.spawned),
            we670_hits: ef.map_or(0, |e| e.shots.hits),
            we670_total_damage: ef.map_or(0, |e| e.shots.hit_damage_total),
            we670_formula_damage_total: ef.map_or(0, |e| e.shots.hit_formula_damage_total),
            we670_rejected_range: ef.map_or(0, |e| e.stats.rejected_range),
            we670_rejected_angle: ef.map_or(0, |e| e.stats.rejected_angle),
            we670_ammo_fuel: ef.map_or(0, |e| e.shots.spawned as i64 * 5),
            mu101_hp: self.units[d.owner_idx].hp,
            mu101_alive: self.units[d.owner_idx].alive,
            mu101_killed_frame: ef.and_then(|e| e.killed_frame),
        })
    }

    /// docs/227（仅 debug-tools）：m2approach 画面横幅的动态状态行（render.rs 叠在 3D 之上）；
    /// 未启用 m2approach 时 None（默认局画面逐字节不变）。
    #[cfg(feature = "debug-tools")]
    pub(crate) fn debug_m2approach_hud_line(&self) -> Option<String> {
        let d = self.debug_m2approach.as_ref()?;
        // docs/241：玩家真实战斗预览**不**画旧 debug 横幅/动态状态行（render.rs 的
        // `if let Some(line)` 整块因此跳过；preview 皮肤由 build_real_hud 的预览护栏标签负责）。
        // 旧调试路线（preview=false，含 m2heavy/m2gunfight/m2approach）逐字不变。
        // docs/251：`m2realjudge` 同样 preview=true → 这里也返回 None（不画 debug 横幅，像素与 preview 同源）。
        if d.preview {
            return None;
        }
        if d.gunfight {
            let w = d.weapon.as_ref();
            if d.heavy {
                let z = w.and_then(|w| w.we202.as_ref());
                return Some(format!(
                    "p{} st{} d={:.0} HP={} F={} | W200 {}/{} W202 {}/{} dmg{} cd{:.0}",
                    d.reengage_count + 1,
                    d.task.state.code(),
                    d.task.dist,
                    self.units[d.target_idx].hp,
                    self.units[d.owner_idx].fuel,
                    w.map_or(0, |w| w.shots.spawned),
                    w.map_or(0, |w| w.shots.hits),
                    z.map_or(0, |h| h.shots.spawned),
                    z.map_or(0, |h| h.shots.hits),
                    z.map_or(0, |h| h.shots.hit_formula_damage_total),
                    z.map_or(0.0, |h| h.fc.cooldown),
                ));
            }
            return Some(format!(
                "pass={} state={} dist={:.0} HP={} fuel={} s={:.0} f={} hit={}",
                d.reengage_count + 1,
                d.task.state.code(),
                d.task.dist,
                self.units[d.target_idx].hp,
                self.units[d.owner_idx].fuel,
                d.unit.s,
                w.map_or(0, |w| w.shots.spawned),
                w.map_or(0, |w| w.shots.hits),
            ));
        }
        Some(format!(
            "state {} {} s={:.0} a={:+.0} dist={:.0} P=({:.0},{:.0},{:.0})",
            d.task.state.code(),
            d.task.state.label(),
            d.unit.s,
            d.unit.accel,
            d.task.dist,
            d.unit.pos[0],
            d.unit.pos[1],
            d.unit.pos[2],
        ))
    }

    /// docs/227（仅 debug-tools）：m2approach 轨迹摘要（真机运行结束由 debug 沙箱打印）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_m2approach_summary(&self) -> Option<String> {
        let d = self.debug_m2approach.as_ref()?;
        // docs/251：`m2realjudge` 用独立摘要（关键差异 = judge/结算真值；移动/武器明细沿用 heavy 段）。
        if d.real_judge {
            // 移动/WE200/WE202 明细与 `m2heavy` 是**同一套代码**（同一真实子集），只是路线名不同 →
            // 把段内标签换成 m2realjudge（数值/字段一字不改；诚实标注见下方 REALJUDGE 段）。
            let mut s = self.debug_m2heavy_summary(d).replace("m2heavy", "m2realjudge");
            // docs/252：loss 路线的段标签也换成 m2realjudgeloss（数值/字段一字不改）。
            if d.suppress_placeholder_damage {
                s = s.replace("m2realjudge", "m2realjudgeloss");
            }
            let (aw, ef) = self.living_counts();
            let mut judge = format!(
                "\n[SLG-REALJUDGE-SUMMARY] m2realjudge：真实战斗 + **真实判定**（不冻结 judge；不恢复 PreviewSnapshot）\
                 ｜ticks={} (≈{:.2}s) battle_elapsed={:.3}s timer剩={:.3}s/初{:.0}s｜preview_finished={}｜\
                 last_code={:?} win={:?} code_frame={:?} finish_elapsed={:.3}s outcome={:?} finished={} victory_write={}｜\
                 存活 AW {aw}/{} EF {ef}/{}｜ef_destroyed_by_aw={} aw_lost={} shots(aw/ef)={}/{}｜\
                 判定口径=真实 HP 直接进 M1 七条（6→7→1→2→3→4→5）；#200=ON 要求 13 个 EF 全灭 → \
                 只击毁 MU201 拿不到 code 1（docs/250 §5.2 实测结论见 docs/251）；\
                 边界=MU101/MU201 由真实子集驱动、其余 17 个单位仍是 M1 占位（占位不碰这一对）；\
                 占位伤害压制={}（**仅 `--cam-script m2realjudgeloss` 的显式调试开关；非原版**：\
                 压制时双方占位不产伤害 → 12 个 EF 不会死 → 只能 900s → code 6 负）；\
                 结果数字仍是 M1 占位公式（arrC/D/E/F 非 sub_435840 原版口径）；time_scale={}（调试加速，非原版）",
                d.frames,
                d.frames as f32 / 60.0,
                self.battle_elapsed,
                self.timer,
                self.initial_timer,
                d.preview_finished,
                self.last_code,
                self.win,
                self.code_frame,
                self.finish_elapsed,
                self.outcome,
                self.finished,
                if self.victory_write.is_some() { "Some" } else { "None" },
                self.aw_total,
                self.ef_total,
                self.ef_destroyed_by_aw,
                self.aw_lost,
                self.shots_fired_aw,
                self.shots_fired_ef,
                if self.placeholder_damage_suppressed() {
                    "ON（调试压制；非原版）"
                } else {
                    "OFF"
                },
                self.real_judge_time_scale,
            );
            if let Some(w) = self.victory_write.as_ref() {
                judge.push_str(&format!(
                    "\n[SLG-REALJUDGE-WRITEBACK] m2realjudge：胜利结果写回包（M1 占位口径）count={} arrA={:?} arrC={:?} arrD={:?} arrE={:?} arrF={:?} score_total={} kill_total={}",
                    w.soa.count, w.soa.arr_a, w.soa.arr_c, w.soa.arr_d, w.soa.arr_e, w.soa.arr_f,
                    w.score_total, w.kill_total
                ));
            }
            // docs/252：`m2realjudgeloss` 的失败分支取证行（逐条对上 docs/250 §1.3 code 6 与 §4.2 第 ⑩ 步）。
            if d.suppress_placeholder_damage {
                let cond = self.timer <= 0.0001;
                let mu103_alive = self.unit("MU103").is_some_and(|u| u.alive);
                let mu101 = self.unit("MU101").map_or((-1, false), |u| (u.hp, u.alive));
                judge.push_str(&format!(
                    "\n[SLG-REALJUDGE-LOSS] m2realjudgeloss：失败分支真机取证（docs/252）｜\
                     code 判定条件 ctx+64<=1e-4：timer_remaining={:.6}s → {}（docs/250 §1.3）｜\
                     win 位 ctx+12684={:?}（失败必须 false）｜victory_write={}（失败**不得**产生结果写回包 → \
                     不写 P+0x27C/P+0x2DC/P+0xCC98，docs/250 §4.2 第 ⑩ 步）｜outcome={:?}（outcome_taken={}:\
                     沙箱读完即取走 → 打印时可能为 None；失败分支必须是 GameOver）｜\
                     12 个非 MU201 的 EF 存活={}（占位压制 → 永不全灭 ⇒ code 1 不可达）｜MU103 alive={}（占位压制 ⇒ code 7 不可达）｜\
                     MU101 hp={} alive={}｜占位伤害=**已压制（调试；非原版）**｜time_scale={}（调试加速，非原版）",
                    self.timer,
                    cond,
                    self.win,
                    if self.victory_write.is_some() { "Some（异常！）" } else { "None" },
                    self.outcome,
                    self.outcome_taken,
                    self.living_counts().1,
                    mu103_alive,
                    mu101.0,
                    mu101.1,
                    self.real_judge_time_scale,
                ));
            }
            s.push_str(&judge);
            return Some(s);
        }
        if d.gunfight {
            if d.heavy {
                return Some(self.debug_m2heavy_summary(d));
            }
            return Some(self.debug_m2gunfight_summary(d));
        }
        let u = &d.unit;
        let f = u.forward();
        let mut s = format!(
            "[SLG-MOVE-SUMMARY] m2approach：ticks={} (≈{:.2}s) 初始AU距离={:.2} → 最终 task+64 dist={:.2}；task state={} {} task_done={}；\
             s={:.2} accel={:+.0} F=({:.4},{:.4},{:.4}) P=({:.2},{:.2},{:.2}) prev=({:.2},{:.2},{:.2})；\
             min_dist={:.2} max_s={:.2} fuel={} odometer={:.2}；进入状态1 f={:?} t={:?}，状态2 f={:?} t={:?}；\
             武器交接点帧数 state1={} state2={}；bridge_calls={} bridge_fired_at={:?} beam_shots={}；\
             目标阵亡 t={:?}；finish_done={}；边界=无避碰单舰真实移动子集（省略47CBA0避碰/433440路径/47C9E0滚转/喊话）；\
             普通武器链只做了 WE200 固定目标 debug 实弹子集（478A80扣燃料/冷却→结构体弹体→真实模型包围球近似命中→4751E0扣血→真实枪口/命中 CEffect+SE（docs/233，命中粒子段/弹体碰撞为近似）；非原版CShot几何）；非默认局/非完整1:1",
            d.frames, d.frames as f32 / 60.0, d.initial_dist, d.task.dist, d.task.state.code(), d.task.state.label(), d.task_done,
            u.s, u.accel, f[0], f[1], f[2], u.pos[0], u.pos[1], u.pos[2], u.prev_pos[0], u.prev_pos[1], u.prev_pos[2],
            d.min_dist, d.max_s, u.fuel, u.odometer, d.state1_entered_frame, d.state1_entered_at, d.state2_entered_frame, d.state2_entered_at,
            d.handoff_frames_state1, d.handoff_frames_state2, d.bridge_calls, d.bridge_fired_at,
            self.units[d.owner_idx].combat.as_ref().map_or(0, |c| c.beam_shots),
            d.target_died_at, d.finish_done
        );
        if let Some(w) = &d.weapon {
            let st = &w.stats;
            s.push_str(&format!(
                "\n[SLG-WE200-SUMMARY] m2approach：槽0 WE200 debug 实弹子集（仅 debug m2approach；非完整普通武器链、非 1:1 每帧时序）：\
                 driven_ticks={}(state1={},state2={},skipped_target_invalid_ticks={}) reloads={}；\
                 门阻塞 preheat_ticks={} cooldown_gates={} class_gates={} barrel_gates={} paused_ticks={}；\
                 候选 attempts={} would_fire={}(barrel0={},barrel1={}) rejected(range={},angle={},outer={})；\
                 478A80 实际发弹 shots_spawned={} rejected_fuel={} ammo_fuel={}（每发5；fuel 初始{} → 最终{}，其中 ammo_fuel={}，其余={} 为移动里程耗+bridge(每发两笔800=1600×beam_shots)）| \
                 首个候选 f={:?} 首个would_fire f={:?} 最后would_fire f={:?}；\
                 初始 timers=[{:.2},{:.2}] cooldown={:.4} preheat={:.4} → 最终 timers=[{:.3},{:.3}] cooldown={:.4} preheat={:.4}；\
                 弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) total_damage={} expired(range={},maxAge={},targetDead={}) | \
                 目标 MU201 HP={}/{} killed_by={:?} | \
                 包围球（真实网格顶点×世界矩阵；debug 近似，非原版 CShot 几何碰撞）：mox={} parts={} vertices={} AABB=({:.3},{:.3},{:.3})..({:.3},{:.3},{:.3}) center=({:.3},{:.3},{:.3}) radius={:.4} aabbHalfDiag={:.4} selfRadius={:.2}；\
                 伤害 4751E0（PI1002→UN2107 真值）：A+564=1.00 W+172=300 A+988=0.35 A+964=0.50 E+68=1 E+72=1 T+564=0.00 T+948=0 T+980=0.00 T+952=1.000 → v53=1.000（T+952==1.0 与 ctx+13292 无关）raw=315.000 → dmg=315/发（docs/232 更正 docs/231 的 262：A+964=机师#6 原值 0.50，不参与成长合并）；\
                 扣血门 ctx+8852==0 / T+1440&0x20!=0（bit0x20 部分取证假设）/ T+1180==0；\
                 骨架={}（{} 个命名帧；turret={} muzzle={}/{}；局部帧×MU101当前3D实例世界矩阵）；目标 {}→选择表索引{}→位值{} & mask 0x{:X}；\
                 省略478690自动索敌全分支/已记录目标分支/同帧第二次479090；合并tick=入口冷却递减+固定MU201目标一次479090（在移动/3D世界矩阵同步后调用，未复刻原版帧内先后）；\
                 preheat冷却门失败也消耗0.1节拍；60fps离散下 timer[1]=0.1 同tick已减dt → 次管约5帧(0.083s)后到期，每轮两发后需0.3s再重装（平均0.15s/发）；\
                 散布=确定性替代样本（ctx+508 两次自增结构照搬；非原版进程RNG/ctx+504随机表序列）；弹体=结构体 We200Shot（非原版748B CShot）；每 tick age+=dt/pos+=dir*2000*dt，生成 tick age=0 不前进；\
                 超 3500 射程或 age≥3.0s 或目标死亡失效；命中=线段-目标包围球（自半径0）；\
                 开火/命中 CEffect+SE 已接（docs/233：EFSm2Nm→EffectsA→oe150A/oe080A 真实表链 + 真实 motion；A03 粒子段仅真实图集单 billboard 展示近似；SE38/SE60 经符号表→SLG_SE.tbl→wav）；\
                 muzzle=真实 oe150A01（0.100s）spawns={} 当前在寿命内={}，hit=真实 oe080A01/02+A03近似（1.110s）spawns={} 当前在寿命内={}，首次 FIRE f={:?} / HIT f={:?}；未做回SP、受击表现；\
                 画面光束=既有0x1002特殊束debug bridge（451E30），不是WE200机关炮",
                st.driven_ticks,
                st.state1_ticks,
                st.state2_ticks,
                st.skipped_target_invalid_ticks,
                st.reloads,
                st.preheat_blocked_ticks,
                st.cooldown_blocked_gates,
                st.class_blocked_gates,
                st.barrel_blocked_gates,
                st.paused_ticks,
                st.candidate_attempts,
                st.would_fire,
                st.would_fire_barrel[0],
                st.would_fire_barrel[1],
                st.rejected_range,
                st.rejected_angle,
                st.rejected_outer,
                st.shots_spawned,
                st.rejected_fuel,
                st.ammo_fuel_spent,
                w.initial_fuel,
                self.units[d.owner_idx].fuel,
                st.ammo_fuel_spent,
                w.initial_fuel - self.units[d.owner_idx].fuel - st.ammo_fuel_spent,
                st.first_attempt_frame,
                st.first_would_fire_frame,
                st.last_would_fire_frame,
                w.initial_timers[0],
                w.initial_timers[1],
                w.initial_cooldown,
                w.initial_preheat,
                w.fc.timers[0],
                w.fc.timers[1],
                w.fc.cooldown,
                w.fc.preheat,
                w.shots.spawned,
                w.shots.active_count(),
                w.shots.hits,
                w.shots.hits_hp_applied,
                w.shots.hits_gate_closed,
                w.shots.hit_damage_total,
                w.shots.expired_range,
                w.shots.expired_max_age,
                w.shots.expired_target_dead,
                self.units[d.target_idx].hp,
                self.units[d.target_idx].max_hp,
                w.killed_by,
                w.sphere_info.model_mox,
                w.sphere_info.part_count,
                w.sphere_info.vertex_count,
                w.sphere_info.min[0],
                w.sphere_info.min[1],
                w.sphere_info.min[2],
                w.sphere_info.max[0],
                w.sphere_info.max[1],
                w.sphere_info.max[2],
                w.sphere_info.center[0],
                w.sphere_info.center[1],
                w.sphere_info.center[2],
                w.sphere_info.radius,
                w.sphere_info.aabb_half_diagonal,
                super::weapon_shot::WE200_SHOT_SELF_RADIUS,
                super::weapon::WE200_UNIT_SKELETON,
                w.skeleton.len(),
                super::weapon::WE200_TURRET_FRAME,
                super::weapon::WE200_MUZZLE_FRAMES[0],
                super::weapon::WE200_MUZZLE_FRAMES[1],
                w.target_class_code,
                w.target_class_selector,
                super::weapon::class_selector_bit(w.target_class_selector),
                super::weapon::WE200_CLASS_MASK,
                w.fx.muzzle_spawned,
                w.fx.muzzles.len(),
                w.fx.hit_spawned,
                w.fx.hits.len(),
                w.fx.first_fire_frame,
                w.fx.first_hit_frame,
            ));
        } else {
            s.push_str(
                "\n[SLG-WE200-SUMMARY] m2approach：WE200 debug 实弹子集未启用（真实骨架/目标类码映射/真实模型包围球/CombatStats 任一不可用；无候选/弹体输出）",
            );
        }
        Some(s)
    }

    /// docs/234（仅 debug-tools）：`m2gunfight` 摘要（真实多轮回转 + WE200 槽0 唯一伤害；无 0x1002 bridge）。
    #[cfg(feature = "debug-tools")]
    fn debug_m2gunfight_summary(&self, d: &M2ApproachDemo) -> String {
        let u = &d.unit;
        let f = u.forward();
        let beam_shots = self.units[d.owner_idx].combat.as_ref().map_or(0, |c| c.beam_shots);
        let mut s = format!(
            "[SLG-MOVE-SUMMARY] m2gunfight：ticks={} (≈{:.2}s) 初始AU距离={:.2} → 最终 task+64 dist={:.2}；task state={} {} task_done={}；\
             s={:.2} accel={:+.0} F=({:.4},{:.4},{:.4}) P=({:.2},{:.2},{:.2}) prev=({:.2},{:.2},{:.2})；\
             min_dist={:.2} max_s={:.2} fuel={} odometer={:.2}；首次进入状态1 f={:?} t={:?}，状态2 f={:?} t={:?}；\
             多轮：state1_entries={} state2_entries={} reengage_count(state2→0)={}；last_state1 f={:?} last_state2 f={:?} last_reengage f={:?}；\
             武器交接点帧数 state1={} state2={}；bridge_calls={} bridge_fired_at={:?} beam_shots={}（m2gunfight 必须为 0/false/0：无 0x1002 bridge）；\
             目标阵亡 t={:?}；finish_done={}；边界=无避碰单舰真实移动子集（省略47CBA0避碰/433440路径/完整478690自动索敌/CShot几何，包围球近似）；\
             回转：state2 飞离≥4000 → state0（47DBB0 Normal 真实减速转向）→ dist<4000 state1（47DBB0 Spare）→ dist<800 state2（47E0B0 加速攻击），未瞬移 pos/朝向；\
             WE200 槽0 为唯一伤害来源；非默认局/非完整1:1",
            d.frames, d.frames as f32 / 60.0, d.initial_dist, d.task.dist, d.task.state.code(), d.task.state.label(), d.task_done,
            u.s, u.accel, f[0], f[1], f[2], u.pos[0], u.pos[1], u.pos[2], u.prev_pos[0], u.prev_pos[1], u.prev_pos[2],
            d.min_dist, d.max_s, u.fuel, u.odometer, d.state1_entered_frame, d.state1_entered_at, d.state2_entered_frame, d.state2_entered_at,
            d.state1_entries, d.state2_entries, d.reengage_count,
            d.last_state1_entered_frame, d.last_state2_entered_frame, d.last_reengage_frame,
            d.handoff_frames_state1, d.handoff_frames_state2, d.bridge_calls, d.bridge_fired_at, beam_shots,
            d.target_died_at, d.finish_done,
        );
        if let Some(w) = &d.weapon {
            let st = &w.stats;
            s.push_str(&format!(
                "\n[SLG-WE200-SUMMARY] m2gunfight：槽0 WE200 debug 实弹子集（仅 debug m2gunfight；WE200 为 MU201 唯一伤害来源；无0x1002桥；非完整普通武器链/非1:1每帧时序）：\
                 driven_ticks={}(state1={},state2={},skipped_target_invalid_ticks={}) reloads={}；\
                 候选 attempts={} would_fire={}(barrel0={},barrel1={}) rejected(range={},angle={},outer={})；\
                 478A80 实际发弹 shots_spawned={} rejected_fuel={}（would_fire = fired + rejected_fuel）ammo_fuel={}（5×fired）；fuel 初始{} → 最终{}（= 10000 − 里程耗 − ammo_fuel；bridge 燃料 0）；odometer余={:.2}；\
                 首个候选 f={:?} 首个would_fire f={:?} 最后would_fire f={:?}；\
                 弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) | HP实扣 total_damage={}（最后一发按 max(0,hp−dmg) 截断）| 公式伤害 formula_damage_total={}（=命中数×315，含击毁发满额315）| expired(range={},maxAge={},targetDead={}) | \
                 目标 MU201 HP={}/{} killed_by={:?}（WE200/槽0；非0x1002）；\
                 包围球（真实网格顶点×世界矩阵；debug 近似，非原版 CShot 几何碰撞）：mox={} parts={} vertices={} center=({:.3},{:.3},{:.3}) radius={:.4} aabbHalfDiag={:.4} selfRadius={:.2}；\
                 伤害 4751E0（PI1002→UN2107 真值；f32）：A+564=1.00 W+172=300 A+988=0.35 A+964=0.50 E+68=1 E+72=1 T+564=0.00 T+948=0 T+980=0.00 T+952=1.000 → v53=1.000 raw=315.000 → dmg=315/发；\
                 扣血门 ctx+8852==0 / T+1440&0x20!=0（bit0x20 部分取证假设）/ T+1180==0；\
                 骨架={}（{} 个命名帧；turret={} muzzle={}/{}；局部帧×MU101当前3D实例世界矩阵）；目标 {}→选择表索引{}→位值{} & mask 0x{:X}；\
                 省略478690自动索敌全分支/已记录目标分支/同帧第二次479090；合并tick=入口冷却递减+固定MU201目标一次479090；散布=确定性替代样本；弹体=结构体 We200Shot（非原版748B CShot）；每 tick age+=dt/pos+=dir*2000*dt；\
                 命中=线段-目标真实模型包围球（自半径0）；开火/命中 CEffect+SE 已接（docs/233：oe150A01 枪口 0.100s、oe080A01..03 命中 1.110s（A03 单 billboard 近似）；SE38/SE60）；\
                 muzzle spawns={} 当前在寿命内={}，hit spawns={} 当前在寿命内={}，首次 FIRE f={:?} / HIT f={:?}；未做回SP、受击表现；\
                 **无 0x1002 特殊束/debug bridge/step_beam_unit**：bridge_calls=0、bridge_fired_at=None、beam_shots=0（不产生 oe130/oe521/SE20/SE21）；非默认局/非完整1:1",
                st.driven_ticks,
                st.state1_ticks,
                st.state2_ticks,
                st.skipped_target_invalid_ticks,
                st.reloads,
                st.candidate_attempts,
                st.would_fire,
                st.would_fire_barrel[0],
                st.would_fire_barrel[1],
                st.rejected_range,
                st.rejected_angle,
                st.rejected_outer,
                st.shots_spawned,
                st.rejected_fuel,
                st.ammo_fuel_spent,
                w.initial_fuel,
                self.units[d.owner_idx].fuel,
                u.odometer,
                st.first_attempt_frame,
                st.first_would_fire_frame,
                st.last_would_fire_frame,
                w.shots.spawned,
                w.shots.active_count(),
                w.shots.hits,
                w.shots.hits_hp_applied,
                w.shots.hits_gate_closed,
                w.shots.hit_damage_total,
                w.shots.hit_formula_damage_total,
                w.shots.expired_range,
                w.shots.expired_max_age,
                w.shots.expired_target_dead,
                self.units[d.target_idx].hp,
                self.units[d.target_idx].max_hp,
                w.killed_by,
                w.sphere_info.model_mox,
                w.sphere_info.part_count,
                w.sphere_info.vertex_count,
                w.sphere_info.center[0],
                w.sphere_info.center[1],
                w.sphere_info.center[2],
                w.sphere_info.radius,
                w.sphere_info.aabb_half_diagonal,
                super::weapon_shot::WE200_SHOT_SELF_RADIUS,
                super::weapon::WE200_UNIT_SKELETON,
                w.skeleton.len(),
                super::weapon::WE200_TURRET_FRAME,
                super::weapon::WE200_MUZZLE_FRAMES[0],
                super::weapon::WE200_MUZZLE_FRAMES[1],
                w.target_class_code,
                w.target_class_selector,
                super::weapon::class_selector_bit(w.target_class_selector),
                super::weapon::WE200_CLASS_MASK,
                w.fx.muzzle_spawned,
                w.fx.muzzles.len(),
                w.fx.hit_spawned,
                w.fx.hits.len(),
                w.fx.first_fire_frame,
                w.fx.first_hit_frame,
            ));
        } else {
            s.push_str(
                "\n[SLG-WE200-SUMMARY] m2gunfight：WE200 debug 实弹子集未启用（无候选/弹体；无 0x1002 bridge）",
            );
        }
        if let Some(k) = &d.we200_kill_fx {
            let pos = [k.world[12], k.world[13], k.world[14]];
            let rows_txt = k
                .world
                .iter()
                .map(|v| format!("{v:.6}"))
                .collect::<Vec<_>>()
                .join(",");
            s.push_str(&format!(
                "\n[SLG-WE200-KILLFX-SUMMARY] m2gunfight：WE200 普通机关炮击毁 MU201 时触发真实 oe050A.tbl 击毁爆炸 1 次（EffectsA #50；killer=WE200；非 0x1002 bridge；不产生 oe130/oe521/SE20/SE21）：\
                 触发 f={} t={:.3}s；锚点=MU201 阵亡当 tick 真实世界矩阵 pos=({:.3},{:.3},{:.3}) world=[{}]（行主序；平移 rows[12..15]，朝向 rows[0..2][0..2] 用于 A01/A02 网格；A03 世界空间+相机 billboard）；\
                 段：Effect0 oe050A01.mox 真实网格+motion 0.133s / Effect1 oe050A02.mox 真实网格+motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似（0.125s/个、稳态最多8并发、每粒1.0s内层alpha、0.064s/帧、帧15纯黑跳过、固定种子静止粒子；docs/226）｜总寿命 2.410s（A01/A02/A03 最大 total）；自然衰减到 2.410s 结束（不随每次 HIT/已死目标重复；m2gunfight 收尾夹具延后到阵亡后 {:.1}s → GameOver 前播满）；\
                 与 0x1002 路径（CombatStats.kill_fx_at）独立：m2gunfight 的 beam_shots 恒 0/bridge_calls 恒 0",
                k.frame,
                k.killed_at,
                pos[0],
                pos[1],
                pos[2],
                rows_txt,
                M2GUNFIGHT_FINISH_DELAY,
            ));
        }
        s
    }

    /// docs/237（仅 debug-tools）：`m2heavy` 摘要（真实多轮回转 + WE200 槽0 + WE202 槽3；无 0x1002 bridge）。
    #[cfg(feature = "debug-tools")]
    fn debug_m2heavy_summary(&self, d: &M2ApproachDemo) -> String {
        let u = &d.unit;
        let f = u.forward();
        let beam_shots = self.units[d.owner_idx].combat.as_ref().map_or(0, |c| c.beam_shots);
        let mut s = format!(
            "[SLG-MOVE-SUMMARY] m2heavy：ticks={} (≈{:.2}s) 初始AU距离={:.2} → 最终 task+64 dist={:.2}；task state={} {} task_done={}；\
             s={:.2} accel={:+.0} F=({:.4},{:.4},{:.4}) P=({:.2},{:.2},{:.2})；min_dist={:.2} max_s={:.2} fuel={} odometer={:.2}；首次进入状态1 f={:?} t={:?}，状态2 f={:?} t={:?}；\
             多轮：state1_entries={} state2_entries={} reengage_count(state2→0)={}；last_state1 f={:?} last_state2 f={:?} last_reengage f={:?}；\
             武器交接点帧数 state1={} state2={}；bridge_calls={} bridge_fired_at={:?} beam_shots={}（m2heavy 必须为 0/false/0：无 0x1002 bridge）；\
             目标阵亡 t={:?}；finish_done={}；killer={:?}；边界=真实移动子集（省略47CBA0避碰/433440路径/完整478690自动索敌/CShot几何；包围球近似）；\
             WE200 槽0 + WE202 槽3 是仅有的两个普通武器伤害来源（旧 m2gunfight/m2approach/默认局不启用 WE202）；非默认局/非完整1:1",
            d.frames, d.frames as f32 / 60.0, d.initial_dist, d.task.dist, d.task.state.code(), d.task.state.label(), d.task_done,
            u.s, u.accel, f[0], f[1], f[2], u.pos[0], u.pos[1], u.pos[2],
            d.min_dist, d.max_s, u.fuel, u.odometer, d.state1_entered_frame, d.state1_entered_at, d.state2_entered_frame, d.state2_entered_at,
            d.state1_entries, d.state2_entries, d.reengage_count,
            d.last_state1_entered_frame, d.last_state2_entered_frame, d.last_reengage_frame,
            d.handoff_frames_state1, d.handoff_frames_state2, d.bridge_calls, d.bridge_fired_at, beam_shots,
            d.target_died_at, d.finish_done, d.weapon.as_ref().and_then(|w| w.killed_by),
        );
        if let Some(w) = &d.weapon {
            let st = &w.stats;
            s.push_str(&format!(
                "\n[SLG-WE200-SUMMARY] m2heavy：槽0 WE200（与 WE202 独立状态；仅 debug m2heavy；无0x1002桥）：\
                 driven_ticks={}(state1={},state2={},skipped_target_invalid_ticks={}) reloads={}；候选 attempts={} would_fire={}(barrel0={},barrel1={}) rejected(range={},angle={},outer={})；\
                 478A80 实际发弹 shots_spawned={} rejected_fuel={} ammo_fuel={}（5×fired）；fuel 初始{} → 最终{}（= 10000 − 里程耗 − 5×WE200发 − 1×WE202发；bridge 燃料 0）；odometer余={:.2}；\
                 首个候选 f={:?} 首个would_fire f={:?} 最后would_fire f={:?}；弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) | HP实扣 total_damage={} | 公式伤害 formula_damage_total={}（=命中数×315）| expired(range={},maxAge={},targetDead={}) | \
                 目标 MU201 HP={}/{} killed_by={:?}；包围球 mox={} verts={} center=({:.3},{:.3},{:.3}) radius={:.4} selfRadius={:.2}；伤害 4751E0 f32：315/发；\
                 真实 CEffect：枪口 oe150A01(0.100s) / 命中 oe080A01..03(1.110s)；SE fire04(SE38)/hit05(SE60)；FX spawns muzzle={} hit={} active muzzle={} hit={}；\
                 省略478690自动索敌全分支/同帧第二次479090；非1:1每帧时序",
                st.driven_ticks, st.state1_ticks, st.state2_ticks, st.skipped_target_invalid_ticks,
                st.reloads, st.candidate_attempts, st.would_fire, st.would_fire_barrel[0], st.would_fire_barrel[1],
                st.rejected_range, st.rejected_angle, st.rejected_outer,
                st.shots_spawned, st.rejected_fuel, st.ammo_fuel_spent,
                w.initial_fuel, self.units[d.owner_idx].fuel, w.initial_fuel - self.units[d.owner_idx].fuel - st.ammo_fuel_spent,
                st.first_attempt_frame, st.first_would_fire_frame, st.last_would_fire_frame,
                w.shots.spawned, w.shots.active_count(), w.shots.hits, w.shots.hits_hp_applied, w.shots.hits_gate_closed,
                w.shots.hit_damage_total, w.shots.hit_formula_damage_total,
                w.shots.expired_range, w.shots.expired_max_age, w.shots.expired_target_dead,
                self.units[d.target_idx].hp, self.units[d.target_idx].max_hp, w.killed_by,
                w.sphere_info.model_mox, w.sphere_info.vertex_count,
                w.sphere_info.center[0], w.sphere_info.center[1], w.sphere_info.center[2],
                w.sphere_info.radius, super::weapon_shot::WE200_SHOT_SELF_RADIUS,
                w.fx.muzzle_spawned, w.fx.hit_spawned, w.fx.muzzles.len(), w.fx.hits.len(),
            ));
        } else {
            s.push_str("\n[SLG-WE200-SUMMARY] m2heavy：WE200 未启用（无候选/弹体）");
        }
        if let Some(w) = &d.weapon {
            if let Some(h) = &w.we202 {
                let st = &h.stats;
                s.push_str(&format!(
                    "\n[SLG-WE202-SUMMARY] m2heavy：槽3 WE202 中型导弹（独立火控/冷却/预热/导弹/FX；仅 debug m2heavy；无0x1002桥；真实 Wepon1.idx WE202 + Unit_AW1.idx UN1002 槽3 + ou03A_frame.x 帧 {} / {}）：\
                     enabled=true driven_ticks={}(state1={},state2={},skipped_target_invalid_ticks={}) reloads={}；\
                     门阻塞 preheat_ticks={} cooldown_gates={} class_gates={} barrel_gates={} paused_ticks={}；\
                     候选 attempts={} would_fire={} rejected(range={},angle={},outer={})；478A80 实际发弹 shots_spawned={} rejected_fuel={} ammo_fuel={}（1×fired）｜\
                     首个 would_fire f={:?} 最后 would_fire f={:?}；弹体 spawned={} active={} hits={}(hpApplied={},gateClosed={}) HP实扣 total_damage={} 公式伤害 formula_damage_total={}（=命中数×4200；最后一发按 HP 截断）expired(maxAge={},targetDead={})；\
                     独立状态 cooldown={:.4}s preheat={:.4} timer={:.1} fuel(读取自 M1Unit) 初始{}；\
                     参数真值：槽3 1管 +52=0 +24=0 +40=0 +392=1；turret={} muzzle={}；mask +148=0x04（MU201 {}→选择表索引{}→位值{} & 0x04 = {} 通过）；cooldown +168=20s；fuel +180=1/发；power +172=4000；speed +184=250；tol +152=10°（0.17453292）；spread +156=0（RNG 仍两次自增）；range min/max +164/+160=2000/4000；turn +188=45°/s=0.78539813；min/max/accel +200/+196/+204=250/800/250；+208/+212=0.25π/0.75π；lifetime +216=30s；\
                     火控：合并 tick 冷却 max(0,cd−dt)；+188>1e-4 且 +184≥1e-4 → aim=target.pos（非提前量、不二分、不用+216）；preheat+=dt 满0.1先减0.1；cooldown<=1e-4、mask&class、管数>0 → timer=0；到期 479B50：外层门同现有、射程以 turret04 帧世界位置→target.pos ∈[2000,4000]、θ=acos(fwd(muzzle04_1 世界)·dirRaw)≤10°、spread 0 → would_fire；成功写 cooldown=20s、fuel 足才扣1、生成导弹、写 shot count；WE200 独立计时器/冷却/预热；\
                     导弹近似（非748B CShot）：出生位置=muzzle04_1 真实世界位置、初速=250、方向=dirSpread(=dirRaw)；dt=1/60；仅 age<20s(2/3×30s) 制导：aimPoint=target.pos+目标世界3×3×固定随机偏移（确定性 SplitMix64 替身，|offset|≤0.5R={:.4}；省略 wobble CShot+712..740）；最大转向 45°/s 真实归一化轴角旋转（不瞬转）；当前方向与期望夹角≤135° 加速+250/s、>135° 减速−250/s；速度 clamp[250,800]；位置 pos+=dir×speed_old×dt（455C20 旧速度）；age≥20s 恒速直飞（明确近似）；寿命 30s 或目标死亡失效；线段(prev→new)-MU201 真实模型包围球（半径{:.4}+自半径0）命中一次→弹死；无 AOE/近炸/多目标；\
                     伤害 4751E0 同公式 f32：A+564=1.00 W+172=4000 A+988=0.35 A+964=0.50 E+68=1 E+72=1 T+564=0.00 T+948=0 T+980=0.00 T+952=1.000 → v53=1.000 raw=4200.000 → dmg=4200/发；扣血门 ctx+8852==0 / T+1440&0x20!=0（部分取证假设）/ T+1180==0；\
                     真实 CEffect：枪口 SLG_EFFECT_MUZZLE_LargeBeam002→EFSm2Nm#103→oe103A.tbl→oe103A01.mox（真实网格+motion 0.133s）/ 命中 SLG_EFFECT_HIT_MiddleExplosion000→EFSm2Nm#50→oe050A.tbl（与击毁同表；A01/A02 网格+motion+A03 粒子图集近似，2.410s；独立实例）；FX spawns muzzle={} hit={} active muzzle={} hit={}；\
                     真实 SE：fire SLGSE_fire15_→SE#49→seb_0515.wav(#1=1)；hit SLGSE_hit03_→SE#58→seb_0603.wav(#1=2)；flying SLGSE_flying07_→SE#33→seb_0307.wav(#1=2；原版触发点未闭合→发射成功时近似播一次)；独立 voice/池；\
                     WE201 槽1/2：class_gate=拒（mask0x10 只收 CL13；MU201 CL11→位值4 → 4&0x10=0 永不过；只读记录，未做其火控/导弹）；非默认局/非完整1:1",
                    super::weapon::WE202_TURRET_FRAME, super::weapon::WE202_MUZZLE_FRAME,
                    st.driven_ticks, st.state1_ticks, st.state2_ticks, st.skipped_target_invalid_ticks,
                    st.reloads, st.preheat_blocked_ticks, st.cooldown_blocked_gates, st.class_blocked_gates, st.barrel_blocked_gates, st.paused_ticks,
                    st.candidate_attempts, st.would_fire, st.rejected_range, st.rejected_angle, st.rejected_outer,
                    st.shots_spawned, st.rejected_fuel, st.ammo_fuel_spent,
                    st.first_would_fire_frame, st.last_would_fire_frame,
                    h.shots.spawned, h.shots.active_count(), h.shots.hits, h.shots.hits_hp_applied, h.shots.hits_gate_closed,
                    h.shots.hit_damage_total, h.shots.hit_formula_damage_total, h.shots.expired_max_age, h.shots.expired_target_dead,
                    h.fc.cooldown, h.fc.preheat, h.fc.timer, h.initial_fuel,
                    super::weapon::WE202_TURRET_FRAME, super::weapon::WE202_MUZZLE_FRAME,
                    w.target_class_code, w.target_class_selector, super::weapon::class_selector_bit(w.target_class_selector), super::weapon::class_selector_bit(w.target_class_selector) & super::weapon::WE202_CLASS_MASK,
                    0.5 * w.target_sphere.radius, w.target_sphere.radius,
                    h.fx.muzzle_spawned, h.fx.hit_spawned, h.fx.muzzles.len(), h.fx.hits.len(),
                ));
            } else {
                s.push_str("\n[SLG-WE202-SUMMARY] m2heavy：WE202 未启用（仅 WE200）");
            }
        }
        if let Some(k) = &d.we200_kill_fx {
            let pos = [k.world[12], k.world[13], k.world[14]];
            let rows_txt = k.world.iter().map(|v| format!("{v:.6}")).collect::<Vec<_>>().join(",");
            s.push_str(&format!(
                "\n[SLG-KILLFX-SUMMARY] m2heavy：killer={} 击毁 MU201 时触发真实 oe050A.tbl 击毁爆炸 1 次（EffectsA #50；与 WE202 命中 CEffect 同表但独立实例；非 0x1002 bridge；不产生 oe130/oe521/SE20/SE21）：\
                 触发 f={} t={:.3}s；锚点=MU201 阵亡当 tick 真实世界矩阵 pos=({:.3},{:.3},{:.3}) world=[{}]；\
                 段：Effect0 oe050A01.mox 真实网格+motion 0.133s / Effect1 oe050A02.mox 真实网格+motion 0.400s / Effect2 oe050A03.mox 真实粒子发射器近似 2.410s；总寿命 2.410s；m2heavy 收尾夹具延后 {:.1}s 让爆炸自然播满；\
                 归因：{}（WE202 击杀时 killed_by=\"WE202\"、槽3；WE200 击杀时 killed_by=\"WE200\"、槽0；不得混标）",
                k.killer, k.frame, k.killed_at, pos[0], pos[1], pos[2], rows_txt, M2GUNFIGHT_FINISH_DELAY,
                if k.killer == "WE202" { "WE202 槽3 中型导弹" } else { "WE200 槽0 普通机关炮" },
            ));
        }
        s
    }

    /// docs/227（仅 debug-tools）：m2approach 演示是否启用（测试/诊断用；默认局恒 false）。
    #[cfg(feature = "debug-tools")]
    pub fn m2approach_demo_enabled(&self) -> bool {
        self.debug_m2approach.is_some()
    }

    /// docs/234（仅 debug-tools）：当前是否为 `--cam-script m2gunfight` 路线（默认局恒 false）。
    #[cfg(feature = "debug-tools")]
    pub fn m2gunfight_demo_enabled(&self) -> bool {
        self.debug_m2approach.as_ref().is_some_and(|d| d.gunfight)
    }

    /// docs/237（仅 debug-tools）：当前是否为 `--cam-script m2heavy` 路线（默认局/旧路线恒 false）。
    #[cfg(feature = "debug-tools")]
    pub fn m2heavy_demo_enabled(&self) -> bool {
        self.debug_m2approach.as_ref().is_some_and(|d| d.heavy)
    }

    /// 仅 `--debug slg --camera cam2`：让真实 3D 首次加载时用 cam2 初值调试相机
    /// （docs/182 §6.2；不是原版首帧路径，只用于查看场景背景/小行星）。
    #[cfg(feature = "debug-tools")]
    pub fn debug_set_camera_cam2(&mut self) {
        self.cam2_debug = true;
    }

    /// 懒加载真实 3D 的 CPU 数据（每场景只试一次；不开窗/无 GPU 的测试路径不会调用）。
    /// 只读默认 `Assets`（`Assets::open_default()`）：与 `SlgScene::start` 的资产源一致。
    fn ensure_real3d(&mut self) {
        if self.real3d_tried {
            return;
        }
        self.real3d_tried = true;
        #[cfg(feature = "debug-tools")]
        let loaded = if self.m2heavy_demo_enabled() {
            // docs/238：仅 debug m2heavy 额外加载 WE202 真实弹体 `oe403A.mox`（追加到 fx_models，
            // 旧下标/旧绘制不动）；默认局/旧 m2approach/m2gunfight 仍走原 loader（不加载弹体）。
            super::real3d::SlgReal3d::load_default_heavy(self.payload)
        } else if self.cam2_debug {
            super::real3d::SlgReal3d::load_default_cam2(self.payload)
        } else {
            super::real3d::SlgReal3d::load_default(self.payload)
        };
        #[cfg(not(feature = "debug-tools"))]
        let loaded = super::real3d::SlgReal3d::load_default(self.payload);
        match loaded {
            Ok(r3d) => {
                println!("[SLG-3D] {}", r3d.info);
                self.push_log(format!("[SLG-3D] {}", r3d.info));
                for w in &r3d.warnings {
                    println!("[SLG-3D] 警告：{w}");
                    self.push_log(format!("[SLG-3D] 警告：{w}"));
                }
                self.real3d = Some(r3d);
                self.ensure_hud();
            }
            Err(e) => {
                println!("[SLG-3D] 真实 3D 未启用，保持 M1 占位画面：{e}");
                self.push_log(format!("[SLG-3D] 真实 3D 未启用（回退占位）：{e}"));
            }
        }
    }

    /// 懒加载真实 HUD 贴图（docs/185 §2.7 的 1–5 确定项）；失败则叠层回退到紧凑 M1 占位护栏条。
    fn ensure_hud(&mut self) {
        if self.hud_tried {
            return;
        }
        self.hud_tried = true;
        match super::hud::SlgHud::load_default() {
            Ok(h) => {
                println!("[SLG-HUD] {}", h.info);
                self.push_log(format!("[SLG-HUD] {}", h.info));
                for w in &h.warnings {
                    println!("[SLG-HUD] 警告：{w}");
                    self.push_log(format!("[SLG-HUD] 警告：{w}"));
                }
                self.hud = Some(h);
            }
            Err(e) => {
                println!("[SLG-HUD] 真实 HUD 未启用（叠层回退紧凑 M1 占位护栏条）：{e}");
                self.push_log(format!("[SLG-HUD] 真实 HUD 未启用（回退紧凑占位）：{e}"));
            }
        }
    }

    /// [`Self::sprites`] 的泛型实现（真实路径用 `Renderer`，无 GPU 测试注入记录型 sink）。
    /// 始终是旧 M1 实色占位画面（测试基线）；真实 3D 半透明叠层只在 `sprites` 里走。
    pub(super) fn sprites_with_sink<S: SlgTextureSink>(&mut self, sink: &mut S) -> Vec<SpriteDraw> {
        self.sprites_with_sink_mode(sink, false)
    }

    fn sprites_with_sink_mode<S: SlgTextureSink>(&mut self, sink: &mut S, overlay3d: bool) -> Vec<SpriteDraw> {
        let signature = format!("{}|{}", if overlay3d { "3d" } else { "2d" }, self.display_signature());
        if self.texture.is_none() || self.tex_sig != signature {
            self.ensure_fonts();
            let canvas = if overlay3d {
                super::render::build_overlay(self, self.hud.as_ref(), self.font_body.as_ref(), self.font_title.as_ref())
            } else {
                super::render::build(self, self.font_body.as_ref(), self.font_title.as_ref())
            };
            let surface = fmt_image::Surface {
                width: canvas.width,
                height: canvas.height,
                pixels: super::render::unpremultiply(canvas.pixels.clone()),
            };
            let tex = match self.texture.take() {
                Some(old) if sink.slg_update(old, &surface) => old,
                Some(old) => {
                    sink.slg_free(old);
                    sink.slg_upload(&surface)
                }
                None => sink.slg_upload(&surface),
            };
            self.texture = Some(tex);
            self.tex_sig = signature;
            self.last_canvas = Some(canvas);
        }
        if overlay3d {
            // 不要实色全屏底：3D pass 已画完，2D pass 只叠 HUD（透明区域露出 3D）。
            let mut out = Vec::new();
            if let Some(tex) = self.texture {
                out.push(SpriteDraw::new(tex, 0.0, 0.0));
            }
            return out;
        }
        let mut out = vec![SpriteDraw::solid(0.0, 0.0, (640.0, 480.0), [8, 12, 20, 255])];
        if let Some(tex) = self.texture {
            out.push(SpriteDraw::new(tex, 0.0, 0.0));
        }
        out
    }

    /// 释放本场景上传的全部贴图（幂等：第一次 `free_texture`，之后无操作）。
    pub fn release_gpu(&mut self, renderer: &mut Renderer) {
        self.release_gpu_with_sink(renderer);
        if let Some(r3d) = self.real3d.as_mut() {
            r3d.release_gpu(renderer);
        }
    }

    /// [`Self::release_gpu`] 的泛型实现（无 GPU 测试用）。
    pub(super) fn release_gpu_with_sink<S: SlgTextureSink>(&mut self, sink: &mut S) {
        if let Some(id) = self.texture.take() {
            sink.slg_free(id);
        }
        self.tex_sig.clear();
    }

    // ---- 供测试/集成观察 ----

    pub fn table_name(&self) -> &str {
        &self.table_name
    }

    /// 剩余秒（`ctx+64`；`#20×60` 起，按平滑 dt 递减）。
    pub fn timer_remaining(&self) -> f32 {
        self.timer
    }

    /// `(我方 AW 存活数, 敌方存活数)`。
    pub fn living(&self) -> (usize, usize) {
        self.living_counts()
    }

    /// 判定的原版 code 1..7（到达时写入，粘性；未判定 `None`）。
    pub fn last_code(&self) -> Option<u8> {
        self.last_code
    }

    /// 胜负位（原版 `ctx+12684` 的等价物：`code<=5` → true，6/7 → false）。
    ///
    /// 原版这个位是**独立写**的（docs/250 §2：8 处写各自对应七条 code），M1 用 `code<=5`
    /// 推断（结论等价、来源不同）。docs/251 的 `m2realjudge` 路线读它做真机证据。
    pub fn win_bit(&self) -> Option<bool> {
        self.win
    }

    /// 占位命令：全部存活我方 → 攻击最近存活敌人（可重复调用；已判定后不收）。
    pub fn issue_all_attack(&mut self) {
        if self.last_code.is_some() || self.finished {
            self.push_log(format!("[{SLG_M1_TAG}] 已判定/收尾，忽略全军攻击命令"));
            return;
        }
        // 直接调用（测试/集成）也视为「收到第一条指令」：放行 `tick`。
        self.awaiting_order = false;
        // docs/227（仅 debug-tools）：`--cam-script m2approach` 的 debug 注入确认：只让已建立的
        // 489E50 任务（MU101→MU201）开始随 tick 运行；**不**给其它单位下攻击令，也**不**进入
        // M1 占位开火/伤害（其它单位保持默认待机/静止）。默认局/其它脚本 debug_m2approach 恒 None。
        #[cfg(feature = "debug-tools")]
        let real_judge_route = self.debug_m2approach.as_ref().is_some_and(|d| d.real_judge);
        #[cfg(feature = "debug-tools")]
        if self.debug_m2approach.is_some() {
            let first = match self.debug_m2approach.as_mut() {
                Some(d) => {
                    let f = !d.command_logged;
                    d.command_logged = true;
                    f
                }
                None => false,
            };
            if first {
                let line = if real_judge_route {
                    // docs/251：真实战斗 + **真实判定**。MU101↔MU201 由真实子集驱动；其余 17 个单位
                    // （5 AW + 12 EF）照旧走 M1 占位（否则 12 个 EF 永不掉血 → code 1 不可达）。
                    "[SLG-REALJUDGE] 收到确认：真实战斗开始（MU101↔MU201 真实子集：489E50 移动 + WE200/WE202 实弹 + MU201 槽0 WE670 还击 + 真实 FX/SE/炮塔）；\
                     **不冻结 judge**：battle_elapsed/timer 照常累加、M1 七条判定照常跑；\
                     其余 17 个单位继续按 M1 占位互打（占位不把 MU101/MU201 当攻击者或目标）；\
                     结局由 judge 决定（code 1 需 13 个 EF 全灭，故要“真实打死 MU201 + 占位打死其余 12 个”），\
                     不是 preview 的“不结算”；诊断边界见 docs/251"
                        .to_owned()
                } else if self.debug_m2approach.as_ref().is_some_and(|d| d.preview) {
                    // docs/241：玩家真实战斗预览开始（不打印旧 debug 演示文案；不改旧路线日志）。
                    "真实战斗预览开始（收到确认）：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）→ 真实移动/实弹/击毁爆炸；\
                     不进入 M1 占位开火/judge/finalize/outcome；按 Backspace 可随时结束预览并返回 M1 等待；预览不结算原版胜负、不回写剧情"
                        .to_owned()
                } else if self.debug_m2approach.as_ref().is_some_and(|d| d.gunfight) {
                    "[SLG-DEMO] m2gunfight：收到确认（auto confirm）→ debug 注入的 489E50 任务启动（MU101→MU201，状态0 APPROACH，task+8 起算）；\
                     WE200 槽0 普通机关炮实弹子集仅在状态1/2驱动；**无 0x1002 bridge**（绝不调用 step_beam_unit）；\
                     不给其它单位下攻击令、不进入 M1 占位开火/伤害（其余单位保持默认/静止）；非默认局、非完整 1:1"
                        .to_owned()
                } else {
                    "[SLG-DEMO] m2approach：收到确认（auto confirm）→ debug 注入的 489E50 任务启动（MU101→MU201，状态0 APPROACH，task+8 起算）；\
                            不给其它单位下攻击令、不进入 M1 占位开火/伤害（其余单位保持默认/静止）；非默认局、非完整 1:1"
                        .to_owned()
                };
                println!("[SLG] {line}");
                self.push_log(line);
            }
            // docs/251：只有 `m2realjudge` 继续往下走「全军攻击」占位下令（其余路线逐字不变）。
            if !real_judge_route {
                return;
            }
        }
        // docs/222（仅 debug-tools）：`--cam-script m2battle` 多舰 0x1002 切片演示 ——
        // 6 个白名单 AW 各自攻击固定独立目标（不是原版多舰 AI/目标分配，也不改默认全军攻击分配）。
        #[cfg(feature = "debug-tools")]
        if self.debug_m2battle {
            let mut assigned: Vec<String> = Vec::new();
            for &(aw, ef) in M2BATTLE_PAIRS.iter() {
                let Some(ai) = self.units.iter().position(|u| u.mu_id == aw && u.alive) else {
                    continue;
                };
                let Some(ei) = self.units.iter().position(|u| u.mu_id == ef && u.alive) else {
                    continue;
                };
                self.units[ai].order = ORDER_ATTACK;
                self.units[ai].order_text = "攻击".to_string();
                self.units[ai].target_mu = Some(self.units[ei].mu_id.clone());
                assigned.push(format!("{aw}→{ef}"));
            }
            let line = format!(
                "[M2-0x1002 调试] m2battle 演示下令：{} 艘 AW 各自攻击独立 EF 目标（{}）；其余 AW 待机\
                 （仅 debug-tools 演示夹具，不是原版多舰 AI/编制/目标分配；不改默认全军攻击）",
                assigned.len(),
                assigned.join(", ")
            );
            println!("[SLG] {line}");
            self.push_log(line);
            return;
        }
        // M2 调试切片（docs/191）：`--cam-script beamtest` 下只让 MU101 打最近敌人，
        // 其余 AW 保持待机 —— 避免 M1 占位伤害抢先击毁光束目标、掩盖真实 28000 伤害。
        if self.debug_beam_only {
            if let Some(i) = self.units.iter().position(|u| u.mu_id == "MU101" && u.alive) {
                if let Some(t) = self.nearest_living_enemy(i) {
                    let tid = self.units[t].mu_id.clone();
                    self.units[i].order = ORDER_ATTACK;
                    self.units[i].order_text = "攻击".to_string();
                    self.units[i].target_mu = Some(tid.clone());
                    let line = format!(
                        "[M2-0x1002 调试] 仅 MU101 下令攻击 {}（其余 AW 待机；M1 占位保护不影响真实切片）",
                        tid
                    );
                    println!("[SLG] {line}");
                    self.push_log(line);
                }
            }
            return;
        }
        let n = self.units.len();
        let mut assigned: Vec<String> = Vec::new();
        let mut ordered = 0u32;
        for i in 0..n {
            if !self.units[i].alive || !self.units[i].is_aw() {
                continue;
            }
            let target = self.nearest_living_enemy(i);
            self.units[i].order = ORDER_ATTACK;
            self.units[i].order_text = "攻击".to_string();
            match target {
                Some(t) => {
                    let tid = self.units[t].mu_id.clone();
                    self.units[i].target_mu = Some(tid.clone());
                    assigned.push(format!("{}→{}", self.units[i].mu_id, tid));
                    ordered += 1;
                }
                None => {
                    self.units[i].target_mu = None;
                }
            }
        }
        let line = format!(
            "[M1占位命令] 全军攻击：{} 个存活我方 → 最近存活敌人（{}）",
            ordered,
            assigned.join(", ")
        );
        self.push_log(line);
        // docs/254 + docs/257（`slg-real`）：默认可玩流程里 owner 的指令目标**固定**为
        // per-payload 表（[`M1_REAL_PAIRS`]）给的 target —— 0111: MU101→MU201；
        // 0121: MU102→MU209。上面 `nearest_living_enemy` 给的是“最近敌人”；这里显式钉死：
        // 真实接近步的目标 = 真实 0x1002 的目标 = 表里的 target，三者必须是同一个索引，
        // 否则 owner 会飞向 A 却对 B 算距离门。
        // 表外 payload → `m1_real_pair()` 为 `None` → `issue_all_attack` 目标分配逐字不变。
        #[cfg(feature = "slg-real")]
        if let Some((owner_id, target_id)) = self.m1_real_pair() {
            let target = self
                .units
                .iter()
                .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive);
            let owner = self
                .units
                .iter()
                .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive);
            if let (Some(o), Some(t)) = (owner, target) {
                self.units[o].target_mu = Some(self.units[t].mu_id.clone());
                // 空闲命令文本只是玩家看到的一行；真实目标由上面两个索引决定。
            }
        }
        // docs/279（默认关的新开关）：MU100 第二实例的目标**显式钉死** MU100→MU201，
        // 不靠 `nearest_living_enemy` 重选（否则会飞向 A 却对 B 算距离/开火）。
        #[cfg(feature = "slg-real")]
        if self.m1_mu100_we100_on {
            if let Some((owner_id, target_id)) = m1_real_we100_for_payload(self.payload) {
                let target = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive);
                let owner = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive);
                if let (Some(o), Some(t)) = (owner, target) {
                    self.units[o].target_mu = Some(self.units[t].mu_id.clone());
                }
            }
        }
        // docs/280（默认关的新开关）：MU102 第三实例的目标同样**显式钉死** MU102→MU201。
        #[cfg(feature = "slg-real")]
        if self.m1_mu102_we400_on {
            if let Some((owner_id, target_id)) = m1_real_we400_for_payload(self.payload) {
                let target = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive);
                let owner = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive);
                if let (Some(o), Some(t)) = (owner, target) {
                    self.units[o].target_mu = Some(self.units[t].mu_id.clone());
                }
            }
        }
        // docs/282/283（默认关的共享开关）：WE821 家族（MU104 第五实例 / MU105 第六实例）的目标同样
        // **显式钉死** → MU201（表 [`M1_REAL_WE821_PAIRS`] 的每一行各自钉）。
        #[cfg(feature = "slg-real")]
        if self.m1_mu104_we821_on {
            for (owner_id, target_id) in m1_real_we821_pairs_for_payload(self.payload) {
                let target = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive);
                let owner = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive);
                if let (Some(o), Some(t)) = (owner, target) {
                    self.units[o].target_mu = Some(self.units[t].mu_id.clone());
                }
            }
        }
        // docs/281（默认关的新开关）：MU103 第四实例的目标同样**显式钉死** MU103→MU201。
        #[cfg(feature = "slg-real")]
        if self.m1_mu103_we810_on {
            if let Some((owner_id, target_id)) = m1_real_we810_for_payload(self.payload) {
                let target = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == target_id && !u.is_aw() && u.alive);
                let owner = self
                    .units
                    .iter()
                    .position(|u| u.mu_id == owner_id && u.is_aw() && u.alive);
                if let (Some(o), Some(t)) = (owner, target) {
                    self.units[o].target_mu = Some(self.units[t].mu_id.clone());
                }
            }
        }
        println!("[SLG] [{SLG_M1_TAG}] {} 全军攻击：{} 个我方 → {:?}", self.table_name, ordered,
            self.units
                .iter()
                .filter(|u| u.is_aw() && u.alive)
                .map(|u| (u.mu_id.as_str(), u.target_mu.as_deref()))
                .collect::<Vec<_>>());
    }

    /// 多行状态摘要（测试/日志用，纯文本）。
    pub fn summary(&self) -> String {
        let mut s = String::new();
        let _ = writeln!(
            s,
            "SLG {SLG_M1_TAG} · {} (payload=0x{:04X}, {}, 非 1:1)",
            self.table_name, self.payload, self.stage_title
        );
        let state = if self.awaiting_order && self.last_code.is_none() && !self.finished {
            "等待指令（未开打）：Enter/左键 = 全军攻击开打；Esc = 不下令开打（可看 GameOver 占位）—— M1 占位"
                .to_string()
        } else if self.finished {
            format!("已形成 outcome {:?}", self.outcome)
        } else if self.last_code.is_some() {
            format!("收尾中 {:.3}/0.60s", self.finish_elapsed)
        } else {
            "进行中".to_string()
        };
        let _ = writeln!(
            s,
            "状态: {state} | busy={} | frame={} | 判定 code={:?} @frame={:?} | 胜={:?}",
            self.busy(),
            self.frame,
            self.last_code,
            self.code_frame,
            self.win
        );
        let (aw, ef) = self.living();
        let _ = writeln!(
            s,
            "存活: AW {aw}/{} EF {ef}/{} | 击毁 EF {} | 损失 AW {} | 开火 AW {} 发 / EF {} 发",
            self.aw_total,
            self.ef_total,
            self.ef_destroyed_by_aw,
            self.aw_lost,
            self.shots_fired_aw,
            self.shots_fired_ef
        );
        let _ = writeln!(
            s,
            "计时: 剩 {:.3}s / 初 {:.1}s | smooth_dt={:.6}s（16 帧环均值, 钳 {:.2}）| low_dt={} | 战斗已推进 {:.3}s",
            self.timer,
            self.initial_timer,
            self.smooth_dt,
            DT_CLAMP_SECONDS,
            self.low_dt_flag,
            self.battle_elapsed
        );
        let _ = writeln!(s, "条件(真): {}", self.rules.describe());
        let _ = writeln!(s, "读过的表(真): {}", self.files_read.join(", "));
        for u in &self.units {
            let wpn = match &u.primary_weapon {
                Some(w) => format!("{}「{}」{}发/击破(占位 #10={})", w.code, w.name, u.shots_to_kill, w.fields[0]),
                None => format!("无主武器（占位 {}发/击破）", u.shots_to_kill),
            };
            let _ = writeln!(
                s,
                "  [{}] {} {} {} HP {}/{} 燃料 {}/{} SP {} 命令 {}({}) 初始{:?} 目标 {} 阵位 {} {} 行{} {}",
                u.faction.as_str(),
                u.mu_id,
                u.un_type,
                u.name,
                u.hp,
                u.max_hp,
                u.fuel,
                u.max_fuel,
                u.sp,
                order_label(u.order),
                u.order,
                u.initial_order_text,
                u.target_mu.as_deref().unwrap_or("—"),
                u.alive,
                wpn,
                u.class_row,
                if u.alive { "存活" } else { "阵亡" }
            );
        }
        if !self.unknown_order_texts.is_empty() {
            let _ = writeln!(s, "未知 #111 文本: {}", self.unknown_order_texts.join("; "));
        }
        let _ = writeln!(s, "最近日志（{} 条）:", self.log.len());
        for l in &self.log {
            let _ = writeln!(s, "  {l}");
        }
        s
    }

    // ---- 额外只读观察（测试/调试） ----

    pub fn payload(&self) -> u16 {
        self.payload
    }

    /// 关卡标题（STAGE `#1`，如 `ST0111`）。
    pub fn stage_title(&self) -> &str {
        &self.stage_title
    }

    /// 是否已形成 outcome（= `!busy()`）。
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn units(&self) -> &[M1Unit] {
        &self.units
    }

    pub fn unit(&self, mu_id: &str) -> Option<&M1Unit> {
        self.units.iter().find(|u| u.mu_id == mu_id)
    }

    /// 初始计时（`#20 × 60` 秒）。
    pub fn initial_timer_seconds(&self) -> f32 {
        self.initial_timer
    }

    /// 上一步的平滑后有效 dt（`v184`）。
    pub fn smooth_dt_seconds(&self) -> f32 {
        self.smooth_dt
    }

    /// `ctx+12688`（`v184 < 0.1`）。
    pub fn low_dt_flag(&self) -> bool {
        self.low_dt_flag
    }

    /// 判定后的收尾累计（`ctx+428`，秒；>0.6 形成 outcome）。
    pub fn finish_elapsed_seconds(&self) -> f32 {
        self.finish_elapsed
    }

    /// 判定发生的帧号（`tick` 调用计数，从 1 起）。
    pub fn code_frame(&self) -> Option<u64> {
        self.code_frame
    }

    pub fn frame_count(&self) -> u64 {
        self.frame
    }

    pub fn rules(&self) -> &StageRules {
        &self.rules
    }

    pub fn files_read(&self) -> &[String] {
        &self.files_read
    }

    pub fn logs(&self) -> Vec<String> {
        self.log.iter().cloned().collect()
    }

    /// 真实 HUD 开场淡入系数 0..=1（`pgcbase`/`pgcbt01` 专用；docs/195）。
    pub(crate) fn hud_fade_alpha(&self) -> f32 {
        (self.hud_fade_elapsed_ms / HUD_FADE_DURATION_MS).clamp(0.0, 1.0)
    }

    /// docs/204：推进控制台折叠/展开状态机（`SetEffect` 淡出 200ms + 0.25s 后换底条；展开淡入 200ms）。
    fn advance_hud_console(&mut self, dt: f32) {
        let ms = if dt.is_finite() && dt > 0.0 { dt * 1000.0 } else { 0.0 };
        match self.hud_console_mode {
            HudConsoleMode::Open | HudConsoleMode::Collapsed => {}
            HudConsoleMode::Collapsing { elapsed_ms } => {
                let next = elapsed_ms + ms;
                if next >= HUD_COLLAPSE_SWITCH_MS {
                    self.hud_console_mode = HudConsoleMode::Collapsed;
                } else {
                    self.hud_console_mode = HudConsoleMode::Collapsing { elapsed_ms: next };
                }
            }
            HudConsoleMode::Expanding { elapsed_ms } => {
                // 原版 SetEffect(1,200)：每 tick elapsed += min(dt_ms,17)。
                let next = elapsed_ms + ms.min(17.0);
                if next >= HUD_COLLAPSE_FADE_MS {
                    self.hud_console_mode = HudConsoleMode::Open;
                } else {
                    self.hud_console_mode = HudConsoleMode::Expanding { elapsed_ms: next };
                }
            }
        }
    }

    pub(super) fn hud_console_mode(&self) -> HudConsoleMode {
        self.hud_console_mode
    }

    /// docs/208：HUD `.rat` 当前 tick（fps=60；pgured/pgumax 都 60fps、frame=50）。
    pub(super) fn hud_rat_tick(&self) -> u32 {
        (self.hud_rat_elapsed_ms * 0.06).max(0.0) as u32
    }

    /// 控制台非底条项（pgcbase、pgcbt02..07、pgcpad0/1）的淡入/淡出系数 0..=1；底条单独处理。
    pub(super) fn hud_console_items_alpha(&self) -> f32 {
        match self.hud_console_mode {
            HudConsoleMode::Collapsing { elapsed_ms } => {
                (1.0 - elapsed_ms / HUD_COLLAPSE_FADE_MS).clamp(0.0, 1.0)
            }
            HudConsoleMode::Expanding { elapsed_ms } => {
                (elapsed_ms / HUD_COLLAPSE_FADE_MS).clamp(0.0, 1.0)
            }
            HudConsoleMode::Open | HudConsoleMode::Collapsed => 1.0,
        }
    }

    /// docs/204：底条 `pgcbt01/01f`（展开）与 `pgcbt00/00f`（折叠）的点击处理。
    /// 返回 true 表示本次 Click 被 HUD 底条消费（不进入 M1 开打）。淡出计时中（Collapsing）
    /// 全函数早退（原版 `+1228>0` 时跳过输入处理）：底条区域点击被吞掉但不重复触发。
    fn hud_console_click(&mut self, x: f32, y: f32) -> bool {
        match self.hud_console_mode {
            HudConsoleMode::Open | HudConsoleMode::Expanding { .. } => {
                if hud_bar_expanded_at(x, y) {
                    self.hud_console_mode = HudConsoleMode::Collapsing { elapsed_ms: 0.0 };
                    let line = format!(
                        "[HUD-折叠] 点击展开底条 pgcbt01（{x:.1},{y:.1}）→ 控制台淡出 200ms，0.25s 后 CloseGObj 并换折叠底条 pgcbt00（sub_45B290 L63940/L63621）"
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    return true;
                }
                if hud_cam_button_at(x, y) {
                    // docs/206：sub_45B290 L64330-64350：pgcbt02/02f 悬停命中且 +1180（按下本帧）&& !+1192
                    // → 清 ctx+2352/+2356、清 +1180、调 sub_42DA20(ctx,0)（翻 ctx+7816 相机 + 换 ctx+10552）。
                    // 本实现：同一 Click 先被 HUD 消费，不开打；相机切换复用 C 键路径（SlgReal3d::toggle_camera）。
                    let line = format!(
                        "[HUD-按钮] 点击 pgcbt02（{x:.1},{y:.1}）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）"
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    self.toggle_camera("HUD pgcbt02 点击");
                    return true;
                }
                false
            }
            HudConsoleMode::Collapsed => {
                if !hud_bar_collapsed_at(x, y) {
                    return false;
                }
                self.hud_console_mode = HudConsoleMode::Expanding { elapsed_ms: 0.0 };
                let line = format!(
                    "[HUD-折叠] 点击折叠底条 pgcbt00（{x:.1},{y:.1}）→ 重开 pgcbase 等并淡入 200ms，底条换回 pgcbt01（sub_45B290 L64002/L64148）"
                );
                self.push_log(line.clone());
                println!("[SLG] {line}");
                true
            }
            HudConsoleMode::Collapsing { .. } => {
                // 原版 +1228 计时中不处理任何按钮输入（直接 goto LABEL_461）；底条区域点击被 HUD 吞掉。
                // 控制台矩形（pgcbase 206×47@(217,433)）内的按钮点击同样吞掉，不当作开打。
                let console_rect = x >= 217.0 && x < 423.0 && y >= 433.0 && y < 480.0;
                hud_bar_expanded_at(x, y) || hud_bar_collapsed_at(x, y) || console_rect
            }
        }
    }

    pub fn aw_total(&self) -> usize {
        self.aw_total
    }

    /// HUD 左列快捷槽可用 AW 槽数（docs/185 §2.3：6 槽；有单位的槽才亮图标；这里按 AW 单位数截到 6）。
    pub(super) fn aw_slot_count(&self) -> usize {
        self.units.iter().filter(|u| u.is_aw()).count().min(6)
    }

    /// 左列快捷槽 0..5 对应 AW 单位的 `(当前燃料, 最大燃料)`（docs/197：HUD `pguem1/2` 条件用）。
    /// 与 `aw_slot_count` 同一顺序（`units` 中前 6 个 AW，含阵亡单位，保持与现有槽图标一致）。
    pub(super) fn aw_slot_fuels(&self) -> Vec<(i64, i64)> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| (u.fuel, u.max_fuel))
            .collect()
    }

    /// 左列快捷槽 0..5 对应 AW 单位的 `(当前 HP, 最大 HP)`（docs/202：HUD 图标 HP 三态 `_0/_1/_2/_2B`）。
    pub(super) fn aw_slot_hps(&self) -> Vec<(i64, i64)> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| (u.hp, u.max_hp))
            .collect()
    }

    /// docs/205：左列 6 槽 PrimeObj 细条输入（前 6 个 AW 的当前/光环 HP、燃料、SP）。
    pub(super) fn aw_slot_bars(&self) -> Vec<super::hud::SlotBarInput> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| super::hud::SlotBarInput {
                hp: u.hp,
                max_hp: u.max_hp,
                halo_hp: u.halo_hp,
                fuel: u.fuel,
                max_fuel: u.max_fuel,
                halo_fuel: u.halo_fuel,
                sp: u.sp,
                halo_sp: u.halo_sp,
            })
            .collect()
    }

    /// HUD 槽悬停光标 `pgusel` 的冻结门控（原版 `sub_46FBC0` L76866-76 的 `!ctx[8856]`）：
    /// 本实现中 `ctx+8856` 对应 M1 的「已判定 code（收尾中）或已 finished」冻结；等待指令不算冻结。
    pub(super) fn hud_slots_frozen(&self) -> bool {
        self.last_code.is_some() || self.finished
    }

    /// docs/288：控制台缩放按钮 `pgcbt04B`（拉近禁用）/ `pgcbt05B`（拉远禁用）状态。
    /// 未绑定目标选择柄时，`target_radius` 传 `None` 使用原版回退半径 `40.0`。
    pub(super) fn hud_zoom_disabled(&self) -> (bool, bool) {
        let Some(r3d) = self.real3d.as_ref() else {
            return (false, false);
        };
        let (_, _, dist, _) = r3d.camera_pose();
        let is_cam2 = r3d.camera_is_cam2();
        super::hud::zoom_disabled_flags(dist, is_cam2, None)
    }

    pub fn ef_total(&self) -> usize {
        self.ef_total
    }

    pub fn shots_fired(&self) -> (u32, u32) {
        (self.shots_fired_aw, self.shots_fired_ef)
    }

    /// 战斗已推进的模拟时间（Σ v184；与 `[M2-0x1002 t=…]` 日志同源，秒）。只读。
    /// `--cam-script m2watch` 用它选择额外截图的时点（判定后不再增长 → 停止）。
    pub fn battle_elapsed(&self) -> f32 {
        self.battle_elapsed
    }

    #[cfg(test)]
    pub(crate) fn force_timer_for_test(&mut self, seconds: f32) {
        self.timer = seconds;
    }

    /// docs/251：仅单测用——本场「我方击毁的敌方单位数」（`ef_destroyed_by_aw`）。
    /// `m2realjudge` 的测试用它核对「1 个真实 + 12 个占位 = 13」这一诚实事实。
    #[cfg(test)]
    pub(crate) fn ef_destroyed_by_aw_for_test(&self) -> u32 {
        self.ef_destroyed_by_aw
    }

    #[cfg(test)]
    pub(crate) fn set_rule_for_test(&mut self, f: impl FnOnce(&mut StageRules)) {
        f(&mut self.rules);
    }

    /// docs/224：仅单测用——压低某个目标 HP 以验证「真实 0x1002 槽 0 命中击毁」的视觉触发分支。
    /// 只改 HP 字段（不改规则/伤害公式/光束状态）；生产构建不编译。
    #[cfg(test)]
    pub(crate) fn set_unit_hp_for_test(&mut self, mu_id: &str, hp: i64) {
        if let Some(u) = self.units.iter_mut().find(|u| u.mu_id == mu_id) {
            u.hp = hp.max(1);
        }
    }

    /// 无 GPU 自测入口：加载字体（若有）并构建当前 640×480 占位画布。
    #[cfg(test)]
    pub(crate) fn canvas_preview_for_test(&mut self) -> fmt_font::Canvas {
        self.ensure_fonts();
        super::render::build(self, self.font_body.as_ref(), self.font_title.as_ref())
    }

    /// docs/242 单测辅助：当前 SFX 事件队列里还没被取走的条数。
    ///
    /// 宿主（debug 沙箱 / 正常 `AdvScene` 泵）必须**每 tick** drain 一次；这个访问器让
    /// 测试能在 `tick` 之后直接断言「泵已取空」，而不是靠间接计数猜。
    #[cfg(all(test, feature = "debug-tools"))]
    pub(crate) fn pending_sfx_event_count_for_test(&self) -> usize {
        self.sfx_events.len()
    }

    /// docs/241：无 GPU 自测入口——构建真实 HUD 叠层画布（真实 `SLGF_32` 贴图；含预览皮肤 vs
    /// 旧 debug 横幅的像素级对比）。返回 `(canvas, 是否加载到正文字体)`；HUD 资源不可用 → None。
    #[cfg(all(test, feature = "debug-tools"))]
    pub(crate) fn real_hud_canvas_for_test(&mut self) -> Option<(fmt_font::Canvas, bool)> {
        self.ensure_fonts();
        let hud = super::hud::SlgHud::load_default().ok()?;
        let canvas = super::render::build_real_hud(self, &hud, self.font_body.as_ref());
        Some((canvas, self.font_body.is_some()))
    }

    #[cfg(test)]
    pub(crate) fn last_canvas_for_test(&self) -> Option<&fmt_font::Canvas> {
        self.last_canvas.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn texture_handle_for_test(&self) -> Option<TextureId> {
        self.texture
    }

    // ---- 内部：日志 / 字体 / 画面签名 ----

    fn push_log(&mut self, line: impl Into<String>) {
        let line = line.into();
        self.log_seq = self.log_seq.wrapping_add(1);
        while self.log.len() >= LOG_MAX {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }

    fn ensure_fonts(&mut self) {
        if self.font_tried {
            return;
        }
        self.font_tried = true;
        let Some(path) = fmt_font::font::find_heiti() else {
            eprintln!("[SLG][{SLG_M1_TAG}] 找不到系统黑体（simhei/msyh/simsun）：占位画面只画深色底+面板/HP 条，无文字");
            return;
        };
        match fmt_font::SystemFont::load(&path, 15.0) {
            Ok(f) => self.font_body = Some(f),
            Err(e) => eprintln!("[SLG][{SLG_M1_TAG}] 正文占位字体加载失败（{e}）：占位画面无正文文字"),
        }
        match fmt_font::SystemFont::load(&path, 20.0) {
            Ok(f) => self.font_title = Some(f),
            Err(e) => eprintln!("[SLG][{SLG_M1_TAG}] 标题占位字体加载失败（{e}）：标题退回正文/不画"),
        }
    }

    /// 画面需要重绘的签名：任何会影响显示的状态变化都改变它（避免每帧重光栅化）。
    fn display_signature(&self) -> String {
        let mut s = String::with_capacity(768);
        let _ = write!(
            s,
            "awaiting={};code={:?};fin={};fe10={};logseq={};timerceil={};frame={};elapsed_sec={};aw={};ef={};busy={}",
            self.awaiting_order,
            self.last_code,
            self.finished,
            (self.finish_elapsed * 10.0) as i64,
            self.log_seq,
            self.timer.ceil() as i64,
            self.frame,
            self.battle_elapsed.ceil() as i64,
            self.aw_total,
            self.ef_total,
            self.finished
        );
        // docs/241：HUD 皮肤/文字缓存签名必须含 preview 状态（以及 preview_finished），否则
        // 按 M 装载/预览结束时 awaiting/frame/units 可能未变 → 旧画布不重绘，debug 横幅或
        // 旧等待文案会残留在屏幕上。默认局/旧路线的像素不变（只是缓存键多了常量字段）。
        #[cfg(feature = "debug-tools")]
        let (preview, preview_done) = self
            .debug_m2approach
            .as_ref()
            .map_or((false, false), |d| (d.preview, d.preview_finished));
        #[cfg(not(feature = "debug-tools"))]
        let (preview, preview_done) = (false, false);
        let _ = write!(
            s,
            ";preview={};preview_done={}",
            preview as u8, preview_done as u8
        );
        // docs/245：预览 HUD 新增 MU101 HP / `← WE670 命中 −N` / MU201 武器行 / MU101 被击毁结束文案
        // → 这些状态变化必须进签名，否则 HUD 画布缓存不会重绘（MU101 挨打时 frame/units 未必变）。
        #[cfg(feature = "debug-tools")]
        if let Some((hp, max_hp, fired, hits, last_dmg, last_frame, killed)) = self.preview_we670_hud()
        {
            let _ = write!(
                s,
                ";w670={hp}/{max_hp}:{fired}:{hits}:{:?}:{:?}:{}",
                last_dmg, last_frame, killed as u8
            );
        }
        for u in &self.units {
            let _ = write!(
                s,
                "|{}:{}:{}:{}:{}:{}:{}",
                u.mu_id,
                u.alive as u8,
                u.hp,
                u.order,
                u.target_mu.as_deref().unwrap_or("-"),
                u.shots_fired,
                u.hits_taken
            );
        }
        s
    }
}

/// **M1 占位**：`ctx+7508` 的 code 2/3/4 骨架总开关（见 [`SlgScene::check_extra_codes`]）。
const M1_ENABLE_EXTRA_CODES: bool = false;

/// docs/269：code 4「到达点取胜」的**独立**总开关。**默认 `false`**。
///
/// 与 [`M1_ENABLE_EXTRA_CODES`] 无关（那个保持 `false`，code 2/3 仍不启用）：
/// - 关：`judge()` 不调用 [`SlgScene::check_arrival`]，`start_with` 不读 STAGE `#82`
///   → 0111/0121 默认局的读表清单/日志/胜负/哈希逐字不变；
/// - 开：`#211` ON 且 `#82` 解析成功时按 docs/268 §1.3 的几何判 code 4（`hgXX_Y_Z.x` 的 4/5 个
///   四边形，全部 `dot(normalize(mid−pos), N) > 0` 才胜）。**原版 code 4 是否真是活代码仍未证**
///   （docs/268 §4 的 `lstrcmpA` 网格名失配疑点），所以不默认打开。
const M1_ENABLE_ARRIVAL_CODE4: bool = false;

/// docs/269：读 STAGE `#82` 的到达区域网格（`hgXX_Y_Z.x`）→ [`fmt_x::ArrivalMesh`]。
///
/// 只在 [`M1_ENABLE_ARRIVAL_CODE4`] 打开且 `#211` ON 时由 [`SlgScene::start_with`] 调用。
/// 读不到 / `NULL` / 解析失败 → `None` + 记一条 note（**不致命**，与 M1 对可选资源的既有口径一致；
/// 原版 `#82` 失败只是 `ctx+744=0`，不报错）。成功才把文件名记进 `files_read`。
fn load_arrival_mesh<F>(
    stage: &StageTable,
    read: &mut F,
    files_read: &mut Vec<String>,
    load_notes: &mut Vec<String>,
) -> Option<fmt_x::ArrivalMesh>
where
    F: FnMut(&str) -> Result<Vec<u8>, String>,
{
    let name = stage.stage.x_82.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("NULL") {
        load_notes.push("code 4：STAGE #82 为空/NULL → 无到达几何（code 4 不判）".to_string());
        return None;
    }
    match read(name) {
        Ok(bytes) => match fmt_x::parse_arrival_mesh(&bytes) {
            Ok(mesh) => {
                files_read.push(name.to_string());
                Some(mesh)
            }
            Err(e) => {
                load_notes.push(format!(
                    "code 4：到达网格 {name} 解析失败（code 4 不判，其余照旧）：{e}"
                ));
                None
            }
        },
        Err(e) => {
            load_notes.push(format!(
                "code 4：到达网格 {name} 读取失败（code 4 不判，其余照旧）：{e}"
            ));
            None
        }
    }
}

/// docs/269：**仅单测**的夹具入口 —— 直接装/改 code 4 的到达几何与名单（默认流程不经过这里）。
#[cfg(test)]
impl SlgScene {
    pub(super) fn debug_install_arrival(
        &mut self,
        mesh: Option<fmt_x::ArrivalMesh>,
        arrival_win: bool,
        arrival_mus: [&str; 8],
    ) {
        self.rules.arrival_win = arrival_win;
        self.rules.arrival_mus = arrival_mus.map(|s| s.to_string());
        self.arrival_mesh = mesh;
    }

    pub(super) fn debug_units_mut(&mut self) -> &mut Vec<M1Unit> {
        &mut self.units
    }

    /// docs/270：仅单测直接验 `judge()` 的 code 1 头单位退化分支（不经过 tick/计时/开火）。
    pub(super) fn judge_for_test(&self) -> Option<u8> {
        self.judge()
    }
}

/// 手写 `Debug`（不打印字体/贴图句柄；只给测试的 `unwrap_err` / 日志一个短摘要）。
impl std::fmt::Debug for SlgScene {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlgScene")
            .field("table_name", &self.table_name)
            .field("payload", &self.payload)
            .field("living", &self.living_counts())
            .field("timer", &self.timer)
            .field("last_code", &self.last_code)
            .field("finished", &self.finished)
            .finish_non_exhaustive()
    }
}
