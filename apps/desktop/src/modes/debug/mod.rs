//! `--debug <子命令>`：**所有调试功能唯一的入口**。
//!
//! ```text
//! cargo run --offline -p desktop -- --debug title --scene ptbtn00.rat --tick 59
//! cargo run --offline -p desktop -- --debug dump-window TALK_WIN
//! cargo run --offline -p desktop -- --debug windows --by-priority
//! cargo run --offline -p desktop -- --debug sweep --limit 10 --verbose
//! cargo run --offline -p desktop -- --debug play-audio title.wav
//! cargo run --offline -p desktop -- --debug headless --ui
//! cargo run --offline -p desktop -- --debug route 3
//! ```
//!
//! # 为什么要一个统一入口
//!
//! 统一之前 `cli.rs` 有 25 个平铺开关，其中 15 个是纯调试用的（场景预览、窗口导出、
//! sweep、单曲播放、headless…）。它们混在游戏开关里，`--help` 要读很久才知道哪个是
//! 玩家用的；而发布构建又必须一个都不带。收进 `--debug <子命令>` 之后：
//!
//! * 玩家要用的开关只剩 4 个：`--adv` / `--mode` / `--fullscreen` / `--logical-size`
//! * 调试功能整块受 `debug-tools` feature 控制，发布构建（`--no-default-features`）
//!   在**编译期**剔除，`--help` 里连调试节都不会出现
//! * 加新调试功能只改本目录，`cli.rs` / `main.rs` 一行都不用动
//!
//! # 加一个调试子命令要改哪里（就这几处）
//!
//! 1. [`SUBCOMMANDS`] 加一行（名字 + 别名 + 参数摘要 + 逐行说明）——
//!    帮助文本与「未知子命令」的报错清单都从这张表生成，不存在第二份清单
//! 2. [`DebugCmd`] 加一个变体（**参数随变体走**，不散成 `Cli` 的字段）
//! 3. [`DebugCmd::parse`] 里加一条 `match` arm
//! 4. [`run`] 里加一条 `match` arm
//! 5. 新文件写该子命令的参数解析与实现
//!
//! 1~4 都在本文件，5 只是一个新文件。`cli.rs`、`main.rs` 不用动：
//! `main.rs` 只有**一处** `#[cfg(feature = "debug-tools")]` 的 `Action::Debug` 分派。
//!
//! # 旧（平铺开关）→ 新（子命令）对照
//!
//! | 旧（平铺开关） | 新 |
//! |---|---|
//! | `--title` / `--scene NAME`（± `--tick` / `--play`） | `--debug title` |
//! | `--route N` | `--debug route N` |
//! | `--dump-window KEY` | `--debug dump-window KEY` |
//! | `--ui`（± `--hide` / `--by-priority`） | `--debug windows`（别名 `ui`） |
//! | `--headless`（± `--ui` / `--by-priority`） | `--debug headless` |
//! | `--interactive`（± `--hide` / `--by-priority`） | `--debug interactive` |
//! | `--sweep`（± `--limit` / `--verbose`） | `--debug sweep` |
//! | `--play-audio NAME`（± `--audio-*`） | `--debug play-audio NAME` |
//!
//! 行为一一对应：每个子命令的 `run` 都是**直接调用迁移前那个函数**，
//! 本目录只多了一层「参数搬运」，没有一处业务逻辑被改写。
//!
//! # 本模块负责
//!
//! * 子命令表（[`SUBCOMMANDS`]）、解析分派（[`DebugCmd::parse`]）、执行分派（[`run`]）
//! * `--debug` 在 `--help` 里的那一节（[`print_help_section`]）
//! * 各子命令共用的参数小工具（[`value`] / [`values`] / [`present`] /
//!   [`order`] / [`scan`]）
//!
//! # 本模块不负责
//!
//! * 各模式的实际实现（仍在 `modes::title` / `modes::sweep` / … 里，一个都没搬）
//! * 全局显示开关（`--fullscreen` / `--logical-size`，由 `cli.rs` 统一解析）
//! * `--adv` 等游戏入口（不是调试功能，不在这里）

mod advrun;
mod advslg;
mod d3;
mod dump_window;
mod headless;
mod interactive;
mod play_audio;
mod route;
mod router;
pub(crate) mod slg;
mod sweep;
mod title;
mod windows;

#[cfg(test)]
mod tests;

use std::process::ExitCode;

use crate::ui_layout::DrawOrder;

// ---------------------------------------------------------------------------
// 子命令表：**唯一**的一处
// ---------------------------------------------------------------------------

/// 一个调试子命令的元数据。
///
/// 帮助节与「未知子命令」报错都从 [`SUBCOMMANDS`] 生成，所以这张表既是
/// 「有哪些子命令」的唯一清单，也是给人看的那份文档。
pub(crate) struct Subcommand {
    /// 子命令名（`--debug <name>`）。
    pub(crate) name: &'static str,
    /// 等价别名（为了兼容任务书里两种写法都出现过的情况）。
    pub(crate) aliases: &'static [&'static str],
    /// 名字后面还能跟什么（写给人看的摘要；真解析在各自的 `parse` 里）。
    pub(crate) args: &'static str,
    /// 逐行详细说明，帮助里原样打印。
    pub(crate) lines: &'static [&'static str],
}

/// **唯一**的子命令表。
///
/// 加一个调试功能：这里加一行，再加 [`DebugCmd`] 变体、`parse` arm、`run` arm
/// 和一个新文件。除此之外没有别处要改。
pub(crate) const SUBCOMMANDS: &[Subcommand] = &[
    Subcommand {
        name: "title",
        aliases: &[],
        args: "[--scene NAME] [--tick N] [--play]",
        lines: &[
            "开窗画真画面：一张 .rat 场景（默认标题菜单 ptscr00.rat）",
            "  --scene NAME 画任意 .rat，例：pqscr00.rat（暂停菜单）、poscr01.rat（设置）",
            "  --tick N     冻结在该 tick（.rat 是错峰淡入：ptscr00 在 t=0 只有底图，",
            "               t=59 才是五按钮全不透明 —— 逐帧核对时用它钉住时刻）",
            "  --play       从 t=0 开始按墙钟推进（看淡入过程）；默认定格在完整画面",
        ],
    },
    Subcommand {
        name: "route",
        aliases: &[],
        args: "N",
        lines: &[
            "不开窗，只打印标题菜单按第 N 个按钮（1..5）会去哪：场景类型 + 表段键 + 目标 .rat",
            "  与 --debug title 里按回车走同一张路由表（modes::router），所以结果逐字节相同",
            "  1=新游戏 2=读档 3=设置 4=鉴赏 5=退出确认（不是退出程序）",
        ],
    },
    Subcommand {
        name: "router",
        aliases: &[],
        args: "NAME",
        lines: &[
            "不开窗，按【场景名】查路由：走哪张表哪一段哪一键 + 目标 .rat + 该文件是否真的存在",
            "  与 --debug route 的区别：那个按按钮号问，这个按场景名问（能查没有按钮的关卡）",
            "  状态行会给出解压后字节数 —— 有大小才算「规则指的文件真的在」",
            "  例：--debug router load / --debug router appendix / --debug router title",
        ],
    },
    Subcommand {
        name: "advrun",
        aliases: &[],
        args: "SCRIPT [--max-steps N] [--verbose]",
        lines: &[
            "不开窗、不渲染、不碰 GPU，只跑 ADV 的 VM：看脚本能不能连续推进",
            "  每步打印 Advance 变体名 + 时长/选项数，末尾给跳转链与结论",
            "  --max-steps N  步数上限（默认 200）",
            "  --verbose      打印每屏对白文本 + 说话人（默认只统计屏数，看不出内容）",
            "  检测「原地打转」：同一种变体连续 60 次即报警",
            "  例：--debug advrun 0000.scn --verbose / --debug advrun 0110 --max-steps 500",
            "  ⚠ 日志里的 step 是【整条跳转链】的，起始脚本可能一句对白都没有",
            "  ⚠ 本命令不修任何东西：它只报告卡在哪，怎么修是人的决定",
        ],
    },
    Subcommand {
        name: "windows",
        aliases: &["ui"],
        args: "[--hide KEY]... [--by-priority]",
        lines: &[
            "开窗，按 docs/11 §6.2 绘制全部 10 个 ADV 窗口",
            "  --hide KEY     隐藏某个窗口（可重复），例如 --hide BS_WIN",
            "  --by-priority  按 T32 头的 priority 排序绘制（会互相遮挡，仅作对照）",
        ],
    },
    Subcommand {
        name: "headless",
        aliases: &[],
        args: "[--ui] [--by-priority]",
        lines: &[
            "不开窗，加载 pawwin.t32 并打印尺寸与像素统计",
            "  --ui           改为加载全部 10 个窗口并打印实际矩形（含断言核对）",
            "  --by-priority  同上；按 T32 头的 priority 排（仅作对照）",
        ],
    },
    Subcommand {
        name: "interactive",
        aliases: &[],
        args: "[--hide KEY]... [--by-priority]",
        lines: &[
            "开窗画 10 个窗口，键鼠可切换显隐（输入系统演示）",
            "  方向键选题、空格切换、左键点选、右键/Esc 复位；本模式 Esc 不退出，关窗按钮退出",
            "  --hide KEY     初始隐藏某个窗口（可重复）",
            "  --by-priority  按 T32 头的 priority 排序绘制（仅作对照）",
        ],
    },
    Subcommand {
        name: "dump-window",
        aliases: &[],
        args: "KEY",
        lines: &[
            "不开窗，把单个 UI 窗口导出成 PNG（写到 target/window_dump/KEY.png）",
        ],
    },
    Subcommand {
        name: "sweep",
        aliases: &[],
        args: "[--limit N] [--verbose]",
        lines: &[
            "不开窗，批量跑所有含台词的脚本，统计剧情模式完成度",
            "  --limit N    只跑前 N 个脚本（None = 全部）",
            "  --verbose    每个脚本打印一行结果",
        ],
    },
    Subcommand {
        name: "play-audio",
        aliases: &[],
        args: "NAME [--audio-gain N] [--audio-fade-ms N] [--audio-loop] [--audio-secs F]",
        lines: &[
            "不开窗，把容器里的 wav 真正播出来（waveOut，单声道 16-bit）",
            "  例：--debug play-audio title.wav（标题 BGM，100.1 秒 / 44100 Hz）",
            "  解码走 IMA ADPCM 流式路径，不整块解进内存",
            "  --audio-gain N     原版增益语义（数值越大越响，0 = 满，内部取负成 -N 厘贝）",
            "  --audio-fade-ms N  sin() 淡入 N 毫秒（原版标题 BGM 是 3000）",
            "  --audio-loop       循环播放（原版 BGM 的 PlayWave flags bit0）",
            "  --audio-secs F     只播 F 秒后退出（验收用，例：--audio-secs 10）",
        ],
    },
    Subcommand {
        name: "slg",
        aliases: &[],
        args: "[--payload HEX] [--auto confirm|click|esc|none] [--expect advance|result|gameover|any] [--max-frames N] [--camera cam1|cam2] [--cam-script orbit|zoom|drag|pan|toggle|numpadpan|numpadzoom|hoverbtn|hoverpad|draghold|beamtest|lowfuel|hoverslot|hpstates|hpstateshover|collapse|collapseexpand|collapseaway|cambutton|cambuttontwice|ratgreen|horizon|m2watch|m2battle|m2approach|m2gunfight|m2heavy|m2key|m2efduel|m2realjudge|m2realjudgeloss] [--time-scale N]",
        lines: &[
            "开真窗口（640×480 GPU）直接起 SLG 场景：自动注入输入 + GA_SHOT_DIR 回读截图 + 退出码",
            "  代理/CI 自测用：不需要人手工读档；payload=0x0111 默认 auto=confirm expect=advance（约 9.5s 全歼回 ADV）",
            "  --payload HEX     0x0111 → mp01_1_1（默认）；0x0121 → mp01_2_1（#26=ON，胜后自动进 slg_result 截图再 ESC 退场 expect=result）",
            "  --auto MODE       confirm（默认）=自动 Enter；click=自动左键；esc=等待态 Esc 不下令开打（看 GameOver）；none=不注入、把真实键鼠交给场景",
            "  --expect OUTCOME  advance|result|gameover|any；不符合则退出码 1（默认按 auto/payload 推断）",
            "  --max-frames N    上限（默认 3600 渲染帧，每帧固定 1/60s 模拟）；超时退出码 1",
            "  --camera MODE     cam1（默认）=原版首帧最小实现固定机位；cam2=调试用 cam2 初值公式（docs/182 §6.2，看全场景小行星；不是原版首帧/正式相机控制）",
            "  --cam-script S    （相机输入真机自测）orbit=8×Left+2×Up（方向键旋转）；zoom=50×Wheel 向下（拉远到 ~51k）；drag=在 pgcpad1 按住拖动旋转；pan=在 pgcpad0 按住拖动平移；toggle=SlgKey(0x43) 按 C 切 cam2；numpadpan=2×小键盘2 + 2×小键盘4（SlgKey 0x62/0x64 平移）；numpadzoom=20×小键盘−（SlgKey 0x6D 拉远）；hoverbtn=PointerMove(385,460) 悬停 pgcbt06；hoverpad=PointerMove(288,452) 悬停 pgcpad1；draghold=PointerDown+Move 后保持按住到 frame 12（截图 02 见 L 态）；horizon=7×Down（cam2 初值 pitch 0.35π→≈−0.0204 rad 地平线）+14×Wheel(+1)（d 119999→min 30000，进入 far=188100 内看到 planet_01/frea_01；建议配 --camera cam2）；m2watch=只用于 0x0111：frame 3 先 debug_beam_test()（M1 判定用 MU101→MU201 旁 1500、只给 MU101 下令），再把 3D 的 MU101 实例挪到 MU201 旁 1500 并把 cam1/cam2 调到同时容纳两舰的观测机位（docs/221：首选原版 cam1 首帧朝向 yaw=125°/pitch=−16°、AABB 并集中心，NDC 边距 0.86；125° 不可行或比旧 yaw=0 机位远时在 90/60/45° 可行候选中取最近者）；约 0.02/1.02/3.24/5.03s 额外截 4 张（见下；03 在命中后 ~0.23s 截真实 oe521A.tbl 连播的橙红 burst+ring；04 在击毁后 ~1.0s 截 A03 多粒子团簇 8 并发，docs/226）；m2battle=只用于 0x0111（docs/222，多舰 0x1002 切片演示，仅 debug 演示夹具、不是原版多舰 AI）：frame 3 把 6 艘 AW（MU100/101/102/103/104/105）规则层挪到各自独立 EF 目标（MU201/202/204/206/208/211，UN2107 30000HP）旁 1500 并 +200000 防护 HP，6 舰先后在 issue_all_attack 中各自下令；其中仅 MU101 原版是 UN1002，其余 5 艘由 debug 白名单临时按 0x1002 真实公式/计时器代打一轮（真实两槽伤害/飞行/燃料/SP，不改公式；默认局不变）；3D 12 实例摆成 2×3 编队，cam1/cam2 取 yaw=125°/pitch=−16° 的最小可行距离（逐实例 AABB 角点、NDC 框 ±0.84/±0.74，避开 HUD）；宽景 CEffect 展示倍率 ×1.7（仅显示补偿：星芒/爆炸绕真实锚点放大、束身只加粗不拉长；真实计时/位置/伤害不变；默认/m2watch=1.0）；约 0.02/2.45/3.24/5.03/5.15s 额外截 5 张（launch/beams/slot0_hit/slot1_kill/aftermath；04 击毁后 ~1.0s 截 A03 多粒子团簇 8 并发，docs/226）；5.15s 后 debug 收尾夹具（MU103 HP→1、待机 MU203 临时打 MU103）让既有 M1 占位/判定自然 code 7 → GameOver（建议 --max-frames 650 --expect gameover）；默认空=none",
            "  截图（需 GA_SHOT_DIR 环境变量）：slg_<payload>_01_waiting / 02_after_command / 03_mid / 04_verdict / 05_finished；",
            "    --cam-script m2watch 另外多存 4 张：slg_<payload>_m2watch_01_launch / 02_slot1_request / 03_slot0_hit / 04_slot1_kill（既有 5 张不变；建议 --max-frames 650 --expect gameover）；",
            "    --cam-script m2battle 另外多存 5 张：slg_<payload>_m2battle_01_launch / 02_beams / 03_slot0_hit / 04_slot1_kill / 05_aftermath（既有 5 张不变；仅 0x0111；缺表/缺单位时不启用夹具并保持原 5 张流程）；",
            "    --cam-script m2approach（docs/229；仅 0x0111、仅 debug）：单舰无避碰真实移动子集 —— frame 3 显式 debug 注入 489E50 三状态任务 MU101→MU201（从 au 帧出生世界矩阵起跑：47DBB0 转向/油门分档 + 47E0B0/47E170 + 455C20 普通分支 + 47EAA0 y夹/燃料；省略 47CBA0 避碰/433440 路径/47C9E0 滚转/喊话/普通武器链，4847C0 只计数；状态2 动作帧内 debug bridge 显式调既有 0x1002 切片）；其它单位静止、不走 M1 占位开火；另外多存 8 张 slg_<payload>_m2approach_01_start / 02_approach_mid / 03_near_far / 04_state1 / 05_mid_spare / 06_state2 / 07_bridge_beam / 08_target_killed（既有 5 张不变）；",
            "    --cam-script m2gunfight（docs/234/235；仅 0x0111、仅 debug）：真实移动子集+WE200普通机关炮实弹子集 —— 与 m2approach 同源 au 真值/真实骨架/枪口帧/motion/包围球初始化，但**无** 0x1002 特殊束/step_beam_unit/bridge；WE200 槽0 是唯一伤害来源（would_fire→扣5燃料/0.15冷却→弹速2000/射程3500→线段-真实模型包围球近似命中→4751E0 315伤害/发 + 真实枪口/命中 CEffect+SE）；489E50 真实 state2 飞离≥4000→state0 减速转向→<4000 state1→<800 state2 多轮回转，直到 MU201 hp≤0；**WE200 击毁 MU201 当 tick 复用既有真实 oe050A.tbl 三段击毁爆炸**（锚点/朝向=MU201 阵亡时真实世界矩阵；A01/A02 真实网格+motion、A03 真实粒子发射器近似 2.41s；仅一次、自然衰减；不产生 oe130/oe521/SE20/SE21）；目标阵亡 3.0s 后（爆炸播满）仅本路线 debug 收尾夹具（MU103→judge code7→GameOver）；另外多存 15 张 slg_<payload>_m2gunfight_01_start / 02_approach_mid / 03_state1 / 04_state2 / 05_first_we200_fire / 06_first_hit / 07_turn_state0_reengage / 08_reengage_state1 / 09_second_pass_state2 / 10_target_killed_by_we200 / 11_we200_kill_explosion_a01_a02 / 12_we200_kill_explosion_early / 13_we200_kill_explosion_mid / 14_we200_kill_explosion_late / 15_finished（既有 5 张不变）；",
            "    --cam-script m2heavy（docs/237/238；仅 0x0111、仅 debug）：m2gunfight 基础 + WE202 槽3 中型导弹（独立火控/冷却/预热/燃料/包围球近似命中 4200/发；真实枪口 oe103A01、命中/击毁 oe050A+SE；真实弹体 oe403A.mox 仅 heavy 加载）；13 张 slg_<payload>_m2heavy_* 额外图（含 06 真实弹体跟拍）；",
            "    --cam-script m2key（docs/239/241；仅 0x0111、仅 debug）：玩家真实战斗预览的入口自证路线——frame 3 **不直接 setup**，而是向真实 SlgScene::handle 注入 InputEvent::SlgKey(0x4D)（M 键走正常输入入口装载 preview=true 的预览皮肤/无夹具/可返回 M1）；frame 4 仍由既有自动 Confirm 开打；真实 WE200/WE202 击毁 MU201 + 3.0s 爆炸后 preview_finished=true（不压 MU103、不产生 last_code/outcome、**不是** PASS GameOver；独立预览 verdict：PASS preview-finished / 日志 [slg-preview] PREVIEW ENDED）；旧基线/18 图/3309/PASS GameOver 仍由旧路线 m2heavy 覆盖；",
            "    --cam-script m2realjudge（docs/251；仅 0x0111、仅 debug）：**真实战斗 + 真实判定**——与 preview 完全同一套视觉/火控（不画 debug 横幅、真炮塔转向、真 FX/SE、MU201 槽0 WE670 真还击），唯一差别是**不冻结 judge**：battle_elapsed/timer 照常累加、M1 七条判定照常跑 → last_code/win/outcome/victory_write 真产生；观战结束（preview_finished）后**不回 M1 等待**（不恢复 PreviewSnapshot），由 judge 决定结局并照常 finalize；其余 17 个单位仍走 M1 占位（占位不碰 MU101/MU201），故 code 1 需“真实打死 MU201 + 占位打死其余 12 个”（docs/250 §5.2），否则 900s 到 → code 6 负；日志 [SLG-REALJUDGE] / [SLG-REALJUDGE-SUMMARY]；",
            "    --cam-script m2realjudgeloss（docs/252；仅 0x0111、仅 debug）：m2realjudge + **显式调试压制双方 M1 占位伤害**（5 个非真实 AW + 12 个非 MU201 的 EF 都不发弹/不扣血，只留 MU101↔MU201 真实子集）→ 12 个 EF 永不全灭 ⇒ code 1 不可达 → 900s 到 → **code 6 负**（ctx+64<=1e-4、ctx+12684=0）→ finalize → outcome=GameOver → type 17 回标题策略；**失败不写任何存档**（victory_write=None、blob 不变）。默认 expect=gameover；配 --time-scale N 加速到 900s。**占位压制是调试行为，非原版**；日志 [SLG-REALJUDGE] 占位伤害已压制 / [SLG-REALJUDGE-LOSS]；",
            "  --time-scale N    （docs/251/252；**只**配 --cam-script m2realjudge / m2realjudgeloss）：每个渲染帧跑 N 个 1/60s 子步（1..=64；每子步 dt 不变 → 16 帧环/0.16 钳位/judge 时序/冷却逐子步与 1× 一致，只是渲染帧数按 N 缩小）。**时间加速属调试，非原版**；其它 cam-script 配 N≠1 直接报错（保证旧路线逐帧回归）；",
            "    #26=ON 时另有 result_01_resting / result_02_fading / result_03_done（GPU 回读 PNG，同一路径与 adv/title 相同）",
            "  例：GA_SHOT_DIR=target/slg_shots target/release/desktop.exe --debug slg --payload 0x0111",
        ],
    },
    Subcommand {
        name: "adv-slg",
        aliases: &[],
                        args: "[--slot N] [--no-m] [--realjudge [--time-scale N]] [--interrupt-frames N] [--max-frames N]",
        lines: &[
            "仅 debug-tools 自测（不是给玩家用的功能）：无人值守跑「真实存档 → 正常 AdvScene → SLG → M 键真实战斗预览 → 返回 M1 → 默认 M1 Advance」全链路",
            "  **不使用真实鼠标/键盘**：没有任何 SetCursorPos / mouse_event / keybd_event / PostMessage；",
            "  所有输入都是进程内 InputEvent（Confirm / SlgKey(0x4D) M / SlgKey(0x08) Backspace）直接交给真实 AdvSession::handle",
            "  --slot N           真实存档槽（0 = ga01.sav；读档走 SlotTable/load_slot，与标题读档同一条 API；尊重 GA_SAVE_DIR）",
            "  --no-m             对照路径：SLG 等待态不按 M，直接 Confirm 走默认 M1（用于核对回写/跳章，截图哈希与沙箱不同属正常）",
            "  --interrupt-frames N  预览跑 N 帧后按 Backspace 中途返回 M1（不跑完整个预览；默认跑完直至 preview_finished）",
            "  --max-frames N     渲染帧上限（默认 20000；超时退出码 1）",
            "  阶段日志：[adv-slg] 阶段名 + 注入事件 + 断言摘要；退出码 0 = 全链路通过，非 0 = 失败并打印原因",
            "  截图（需 GA_SHOT_DIR）：advslg_slotN_01_slg_waiting / 02_m_loaded / 03_preview_combat / 04_preview_kill /",
            "    05_preview_finished / 06_m1_waiting / 07_back_to_adv（--interrupt-frames 时第 4 张改为 04_preview_interrupted）",
                            "  docs/251：`--realjudge` 装载 `m2realjudge`（真实战斗 + **真实判定**，不冻结 judge）→ 真 finalize →",
                            "    outcome → 真回写（blob[19]/[21]）→ 0140.scn 跳章；与 `--no-m` 互斥；可配 `--time-scale N`（1..=64，**调试加速，非原版**）",
                            "  例：GA_SHOT_DIR=target/advslg target/release/desktop.exe --debug adv-slg",
                            "  例：target/release/desktop.exe --debug adv-slg --realjudge --time-scale 8",
            "  ⚠ 仍只用 MU101↔MU201 单舰子集（docs/241 边界）；正常存档带机师成长，数值与 --debug slg 沙箱不同，不要对齐沙箱哈希",
        ],
    },
    Subcommand {
        name: "3d",
        aliases: &[],
        args: "[--unit MU100 | --units A,B | --all] [--payload 0x0111|0x0121] [--camera debug|real] [--eye dx,dy,dz] [--dist D] [--lod N] [--matrix unit|au] [--model-scale S]",
        lines: &[
            "开真窗口（640×480 GPU）画真实 3D 首帧：mp01_1_1 真实单位模型（默认 MU100 幸运星 → ou02A.mox → 默认 LOD0 ou02A_0.x + 2 张 BMP）",
            "  经 rt-gfx 新 3D pass（深度/贴图/双灯近似）→ GA_SHOT_DIR 的 GPU 回读 PNG：slg3d_<unit>_<payload>.png",
            "  --unit MU100       AW_UNIT/EF_UNIT 的 unit_id（首版支持 0x0111/0x0121 表里的单位；默认 MU100）",
            "  --payload HEX      0x0111 → mp01_1_1（默认）；0x0121 → mp01_2_1",
            "  --eye dx,dy,dz     相对单位世界矩阵平移的 debug 机位偏移（默认 0,12,110）；不是原版相机（sub_43E960 未解码）",
            "  --lod N            选择 .mox [Mesh] #N 细节档（默认 0 = _0.x 最高细节；_1.._3 为低 LOD，_4 为空；不是把各档叠加）",
            "  --units A,B        多个单位同帧绘制（例 MU100,MU101；按各自世界矩阵；用于深度遮挡/顺序无关验收）",
            "  --all              绘制表里全部 AW+EF 单位（多单位时相机自动取景；也可用 --dist 指定距离、--eye 作为方向向量）",
            "  --dist D           显式相机到目标距离（默认单单位 |eye|、多单位按包围半径自动取景）",
            "  --matrix unit|au   单位世界矩阵来源：au=au01_1_1.x 同名帧世界矩阵（0x0111 默认，19/19 命中）；unit=UnitSpawn.matrix（#105 兜底）",
            "  --model-scale S    debug 可视化：把每个单位的本地模型缩放 ×S（默认 1.0；真实世界位置不变；原版模型尺寸比例未核实时仅用于近看多单位遮挡）",
            "  --camera debug|real  默认 debug=沙箱调试机位；real=原版 cam1 首帧（docs/182：STAGE#11 yaw/pitch/distance + STAGE#10 焦点单位 au 帧 target；未含 0xA4 偏移/半径 r→d_min clamp/盒碰撞）",
            "  口径：真实投影 SCENE#960（fovY=30°, near=50, far=188100）；真实 Light1/Light2 颜色；灯光方向=SCENE#1 场景 x 的 Light 帧世界矩阵第 3 行（D3DLIGHT8.Direction 候选）；变体 A；相机仍 debug",
            "  仅 debug-tools feature；不接 SlgScene/不改 M1 占位；真数据解析见 crates/fmt-x（docs/179/180）",
        ],
    },
];

/// 解析后的调试命令。**参数随变体走**，不再散成 `Cli` 的一堆 `Option` 字段。
///
/// 这也是「调试参数不会再混进游戏参数」的编译期保证：发布构建里这个枚举
/// 根本不存在，`Cli` 里也就没有 `scene` / `tick` / `audio_gain` 这些字段。
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum DebugCmd {
    /// `--debug title [--scene NAME] [--tick N] [--play]`（旧 `--title` / `--scene`）。
    Title {
        scene: Option<String>,
        tick: Option<u32>,
        play: bool,
    },
    /// `--debug route N`（旧 `--route N`）。
    Route(i32),
    /// `--debug router NAME`：按**场景名**查路由（`--debug route` 按按钮号）。
    ///
    /// 两者的分工见 [`router`] 的模块文档。
    Router(crate::modes::router::SceneKind),
    /// `--debug advrun SCRIPT [--max-steps N]`：无窗跑 VM，诊断能否连续推进。
    ///
    /// 见 [`advrun`] 的模块文档（为什么不需要 GPU、为什么不修任何东西）。
    AdvRun {
        script: String,
        max_steps: Option<usize>,
        verbose: bool,
        list_scenes: bool,
    },
    /// `--debug windows`（旧 `--ui`）。
    Windows {
        hide: Vec<String>,
        order: DrawOrder,
    },
    /// `--debug headless [--ui]`（旧 `--headless`）。
    Headless {
        ui: bool,
        order: DrawOrder,
    },
    /// `--debug interactive`（旧 `--interactive`）。
    Interactive {
        hide: Vec<String>,
        order: DrawOrder,
    },
    /// `--debug dump-window KEY`（旧 `--dump-window KEY`）。
    DumpWindow(String),
    /// `--debug sweep [--limit N] [--verbose]`（旧 `--sweep`）。
    Sweep {
        limit: Option<usize>,
        verbose: bool,
    },
    /// `--debug play-audio NAME`（旧 `--play-audio NAME`）。
    PlayAudio {
        name: String,
        gain: Option<i32>,
        fade_ms: Option<u32>,
        looping: bool,
        secs: Option<f64>,
    },
    /// `--debug slg`：SLG 自主真机沙箱（开真窗口 + 自动注入 + GA_SHOT_DIR 截图 + 退出码）。
    SlgSandbox {
        payload: u16,
        auto: String,
        expect: String,
        max_frames: u64,
        /// "cam1"（默认，原版首帧最小实现）或 "cam2"（调试：cam2 初值公式看全场景）。
        camera: String,
        /// 相机输入脚本："none"（默认）/"orbit"/"zoom"/"drag"/"pan"（debug 真机自测注入）。
        cam_script: String,
        /// docs/251：`--time-scale N`（**只** `--cam-script m2realjudge` 允许；默认 1 = 一帧一步）。
        ///
        /// 语义 = 每个渲染帧跑 N 个 1/60 s 子步（每子步 dt 不变 → 时序/钳位/judge 与 1× 逐子步一致）。
        /// **时间加速属调试，非原版**。
        time_scale: u32,
    },
    /// `--debug 3d`：真实 3D 首帧渲染沙箱（fmt-x 真模型 + rt-gfx 3D pass + GA_SHOT_DIR 回读）。
    Sandbox3d {
        units: Vec<String>,
        all: bool,
        payload: u16,
        eye: [f32; 3],
        dist: Option<f32>,
        lod: usize,
        matrix_source: String,
        model_scale: f32,
        camera: String,
    },
    /// `--debug adv-slg`（docs/244）：正常 AdvScene 驱动的 SLG 全链路无人值守自测。
    ///
    /// 见 [`advslg`] 的模块文档（为什么不是 `--debug slg` 的独立沙箱、为什么不碰真实键鼠）。
    AdvSlg {
        /// 存档槽（0 = `ga01.sav`）。
        slot: usize,
        /// `--no-m`：不按 M，验证默认 M1 直通的对照路径。
        no_m: bool,
        /// docs/251：`--realjudge`：等待态直接装载 `m2realjudge`（真实战斗 + 真实判定），
        /// 验证「真 code → 真 finalize → outcome → 回写 → 跳章」闭环。与 `--no-m` 互斥。
        realjudge: bool,
        /// docs/252：`--loss`（必须与 `--realjudge` 同用）：装载 `m2realjudgeloss`
        /// （realjudge + 显式调试压制双方占位伤害）→ 900s → code 6 负 → GameOver；
        /// 断言失败不写存档（`victory_write=None`、存档 blob 逐字节不变）。
        loss: bool,
        /// docs/251：`--realjudge` 下的 `--time-scale N`（**调试加速，非原版**；默认 1）。
        time_scale: u32,
        /// `Some(n)`：预览 n 帧后 Backspace 中途返回。
        interrupt_frames: Option<u64>,
        max_frames: u64,
    },
}

impl DebugCmd {
    /// **唯一**的子命令分派处。`args` 是 `--debug` 之后的全部 token
    /// （不含 `--debug` 本身）。
    ///
    /// 子命令必须紧跟在 `--debug` 后面：写成 `--debug --by-priority windows`
    /// 会报「未知子命令 --by-priority」并把可用清单列出来。
    pub(crate) fn parse(args: &[String]) -> Result<Self, String> {
        // 全局显示开关允许出现在任意位置（旧 CLI 的行为），先摘掉交给 cli.rs。
        let args = strip_globals(args);
        let Some((name, rest)) = args.split_first() else {
            return Err(usage_error("缺少调试子命令"));
        };
        match name.as_str() {
            "title" => title::parse(rest),
            "route" => route::parse(rest),
            "router" => router::parse(rest),
            "advrun" => advrun::parse(rest),
            // `ui` 是 `windows` 的别名：两种写法在任务书里都出现过，
            // 它们指向**同一个**实现（不是两份），所以维护上仍是一处。
            "windows" | "ui" => windows::parse(rest),
            "headless" => headless::parse(rest),
            "interactive" => interactive::parse(rest),
            "dump-window" => dump_window::parse(rest),
            "sweep" => sweep::parse(rest),
            "play-audio" => play_audio::parse(rest),
            "slg" => slg::parse(rest),
            "3d" => d3::parse(rest),
            "adv-slg" => advslg::parse(rest),
            other => Err(usage_error(&format!("未知的调试子命令 {other:?}"))),
        }
    }
}

/// 执行一条调试命令。
///
/// 每条 arm 都只是把参数交给 `modes::` 里**迁移前就在用的那个函数** ——
/// 这里不做任何业务判断，所以行为与统一入口之前逐字节一致。
pub(crate) fn run(cmd: DebugCmd) -> ExitCode {
    match cmd {
        DebugCmd::Title { scene, tick, play } => title::run(scene, tick, play),
        DebugCmd::Route(button) => route::run(button),
        DebugCmd::Router(kind) => router::run(kind),
        DebugCmd::AdvRun {
            script,
            max_steps,
            verbose,
            list_scenes,
        } => advrun::run(&script, max_steps, verbose, list_scenes),
        DebugCmd::Windows { hide, order } => windows::run(&hide, order),
        DebugCmd::Headless { ui, order } => headless::run(ui, order),
        DebugCmd::Interactive { hide, order } => interactive::run(&hide, order),
        DebugCmd::DumpWindow(key) => dump_window::run(&key),
        DebugCmd::Sweep { limit, verbose } => sweep::run(limit, verbose),
        DebugCmd::PlayAudio {
            name,
            gain,
            fade_ms,
            looping,
            secs,
        } => play_audio::run(&name, gain, fade_ms, looping, secs),
    DebugCmd::SlgSandbox {
        payload,
        auto,
        expect,
        max_frames,
        camera,
        cam_script,
        time_scale,
    } => slg::run(
        payload,
        &auto,
        &expect,
        max_frames,
        &camera,
        &cam_script,
        time_scale,
    ),
        DebugCmd::Sandbox3d {
            units,
            all,
            payload,
            eye,
            dist,
            lod,
            matrix_source,
            model_scale,
            camera,
        } => d3::run(d3::Opts3d {
            units,
            all,
            payload,
            eye,
            dist,
            lod,
            matrix_source: match matrix_source.as_str() {
                "au" => d3::MatrixSource::Au,
                _ => d3::MatrixSource::Unit,
            },
            model_scale,
            camera: match camera.as_str() {
                "real" => d3::CameraMode::Real,
                _ => d3::CameraMode::Debug,
            },
        }),
        DebugCmd::AdvSlg {
            slot,
            no_m,
            realjudge,
            loss,
            time_scale,
            interrupt_frames,
            max_frames,
        } => advslg::run(advslg::Opts {
            slot,
            no_m,
            realjudge,
            loss,
            time_scale,
            interrupt_frames,
            max_frames,
        }),
    }
}

// ---------------------------------------------------------------------------
// 帮助
// ---------------------------------------------------------------------------

/// `--debug` 在 `--help` 里的那一节。
///
/// 由 [`SUBCOMMANDS`] **生成**，不手写第二份清单 —— 加了子命令而忘记写帮助
/// 这件事在这里不可能发生。发布构建里整个模块不参与编译，所以那一节也不存在。
pub(crate) fn print_help_section() {
    println!();
    println!("调试（调试用，发布构建不包含；开发构建默认已编入）：");
    println!("  --debug <子命令> [选项]");
    println!("                 统一入口，子命令互斥；写错子命令会打印可用清单。");
    for sub in SUBCOMMANDS {
        let alias = if sub.aliases.is_empty() {
            String::new()
        } else {
            format!("（别名 {}）", sub.aliases.join(" / "))
        };
        println!("    {:<12} {}{alias}", sub.name, sub.args);
        for line in sub.lines {
            println!("                 {line}");
        }
    }
    println!("  发布构建（--no-default-features）里既没有这一节，也没有 --debug。");
}

// ---------------------------------------------------------------------------
// 各子命令共用的参数小工具
// ---------------------------------------------------------------------------

/// 允许出现在子命令后面的**全局显示开关**。
///
/// 旧 CLI 里 `--fullscreen` / `--logical-size` 与任何入口都能混用
/// （`--ui --fullscreen`、`--title --fullscreen` 都成立），新入口必须保持这一点：
/// `--debug windows --fullscreen` 仍然是「开窗画 10 个窗口 + 全屏」。
/// 真正的解析在 `cli.rs`，这里只把这两个 token 摘掉。
const GLOBAL_FLAGS: &[&str] = &["--fullscreen"];
const GLOBAL_VALUE_FLAGS: &[&str] = &["--logical-size"];

/// 摘掉全局显示开关（连同 `--logical-size` 的值）。
fn strip_globals(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut i = 0;
    while i < args.len() {
        let token = args[i].as_str();
        if GLOBAL_FLAGS.contains(&token) {
            i += 1;
            continue;
        }
        if GLOBAL_VALUE_FLAGS.contains(&token) {
            // 连同它的值一起跳过；值缺失时 cli.rs 会报错，这里不重复报。
            i += 2;
            continue;
        }
        out.push(args[i].clone());
        i += 1;
    }
    out
}

/// 取 `--flag VALUE` 的第一个值（`None` = 这个开关没出现）。
///
/// 重复给同一个开关时取**第一次**（与旧 CLI 的 `position()` 语义相同）。
pub(super) fn value(args: &[String], flag: &str) -> Result<Option<String>, String> {
    let Some(idx) = args.iter().position(|a| a == flag) else {
        return Ok(None);
    };
    match args.get(idx + 1) {
        Some(v) => Ok(Some(v.clone())),
        None => Err(format!("{flag} 后面需要一个值")),
    }
}

/// 取可重复的 `--flag VALUE`（全部值，按出现顺序）。
pub(super) fn values(args: &[String], flag: &str) -> Vec<String> {
    // 与旧 CLI 的 --hide 实现逐字符等价（结尾缺值的那次会因 zip 短一截而忽略）。
    args.iter()
        .zip(args.iter().skip(1))
        .filter(|(a, _)| a.as_str() == flag)
        .map(|(_, v)| v.clone())
        .collect()
}

/// `--flag` 是否出现。
pub(super) fn present(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

/// 绘制顺序：默认按 `docs/16` §2 的固定层次，给了 `--by-priority` 才按 T32 头排。
pub(super) fn order(args: &[String]) -> DrawOrder {
    if present(args, "--by-priority") {
        DrawOrder::Priority
    } else {
        DrawOrder::Layered
    }
}

/// 扫一遍子命令参数：校验「没有未识别的 token」，并按顺序返回**位置参数**。
///
/// 为什么不各子命令自己 `find(|a| !a.starts_with('-'))`：那样会把 `--audio-gain`
/// 的**值**当成位置参数（`--debug play-audio --audio-gain 700 title.wav` 会拿到
/// `"700"` 当资源名）。这里统一按「开关 → 跳过一个值」走，位置参数与开关值
/// 不会混淆。
///
/// 为什么要校验未知 token 而不是静默忽略：`--debug sweep --limit 10 --verbos`
/// （少一个 e）在旧的平铺开关里会被悄悄当成「不加 --verbose」，输出看起来
/// 完全正常，人只会去怀疑统计数据不对。统一入口既然承诺「写错就报可用清单」，
/// 同一个原则就要贯穿到开关级别。
///
/// `positional` 是这个子命令最多接受的位置参数个数（`dump-window KEY` /
/// `route N` / `play-audio NAME` 各一个，其余为 0）。
pub(super) fn scan(
    sub: &str,
    args: &[String],
    value_flags: &[&str],
    bare_flags: &[&str],
    positional: usize,
) -> Result<Vec<String>, String> {
    let mut positionals: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let token = args[i].as_str();
        if value_flags.contains(&token) {
            // 连同值一起跳过。值缺失由 `value` / `values` 负责报错，
            // 这里不重复报（否则同一个错误会有两份文案）。
            i += 2;
            continue;
        }
        if bare_flags.contains(&token) {
            i += 1;
            continue;
        }
        if !token.starts_with('-') && positionals.len() < positional {
            positionals.push(token.to_owned());
            i += 1;
            continue;
        }
        return Err(format!(
            "--debug {sub}: 未识别的参数 {token:?}（可用选项见 desktop --help 的调试节）"
        ));
    }
    Ok(positionals)
}

/// 「缺少子命令 / 未知子命令」时的报错：**列出可用清单**，不要静默失败。
fn usage_error(headline: &str) -> String {
    let mut msg = format!("{headline}\n\n可用的调试子命令（desktop --debug <子命令> [选项]）：\n");
    for sub in SUBCOMMANDS {
        msg.push_str(&format!("  {:<12} {}", sub.name, sub.args));
        if !sub.aliases.is_empty() {
            msg.push_str(&format!("（别名 {}）", sub.aliases.join(" / ")));
        }
        msg.push('\n');
    }
    msg.push_str("\n每个子命令的详细说明见 `desktop --help` 的调试节。");
    msg
}
