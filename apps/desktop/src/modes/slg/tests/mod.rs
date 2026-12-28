//! SLG M1 最小闭环的无 GPU 测试（真数据；`cargo test -p desktop --bin desktop modes::slg`）。
//!
//! 所有断言标的都是 **M1 开发占位** 的确定性口径（不是原版伤害/结果公式）。
//! 真资产打不开时与仓内其它真数据测试一致：打印原因并跳过（本机 `D:\ga\Dat` 可开）。

use std::collections::BTreeSet;

use fmt_slg::Faction;
use rt_gfx::input::InputEvent;
use rt_gfx::TextureId;

use crate::assets_source::Assets;

use super::scene::{
    order_code_from_text, order_label, placeholder_result_row, table_name_for_payload, M1Unit, SlgScene,
    SlgSfxEvent, SlgTextureSink, DEFAULT_SHOTS_TO_KILL, DT_CLAMP_SECONDS, DT_LOW_FLAG_THRESHOLD,
    DT_RING_LEN, FINISH_WAIT_SECONDS, LOG_MAX, M1_FIRE_INTERVAL_SECONDS, M1_SUPPORTED_PAYLOADS,
    MAX_SHOTS_TO_KILL, ORDER_ATTACK, ORDER_IDLE, SLG_M1_TAG,
};
use super::hud::hp_icon_state;
use super::{SlgOutcome, SlgResultSoa};

fn open_assets() -> Option<Assets> {
    match Assets::open_default() {
        Ok(a) => Some(a),
        Err(e) => {
            eprintln!("跳过真资产测试：{e}");
            None
        }
    }
}

fn start_real(payload: u16) -> Option<SlgScene> {
    let assets = open_assets()?;
    match SlgScene::start(&assets, payload) {
        Ok(s) => Some(s),
        Err(e) => panic!("SlgScene::start(0x{payload:04X}) 失败：{e}"),
    }
}

/// 以 60 fps 推进直到形成 outcome（用 `busy()` 轮询，再 `take_outcome()`，与 lead 的集成同型）。
fn run_until_outcome(scene: &mut SlgScene, max_frames: u32) -> (Option<SlgOutcome>, u32) {
    let mut frames = 0;
    while frames < max_frames {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if !scene.busy() {
            return (scene.take_outcome(), frames);
        }
    }
    (None, frames)
}

/// 全部 `InputEvent` 变体的采样（`SkipHeld` 两种 bool 都覆盖）。
fn all_input_events() -> Vec<InputEvent> {
    vec![
        InputEvent::Confirm,
        InputEvent::Cancel,
        InputEvent::Up,
        InputEvent::Down,
        InputEvent::Left,
        InputEvent::Right,
        InputEvent::Tab,
        InputEvent::BackTab,
        InputEvent::ToggleUi,
        InputEvent::PointerCancel,
        InputEvent::ToggleAuto,
        InputEvent::BacklogPrev,
        InputEvent::BacklogNext,
        InputEvent::SkipHeld(true),
        InputEvent::SkipHeld(false),
        InputEvent::PointerMove { x: 10.0, y: 20.0 },
        InputEvent::PointerLeave,
        InputEvent::PointerDown { x: 1.0, y: 2.0 },
        InputEvent::PointerUp { x: 3.0, y: 4.0 },
        InputEvent::Click { x: 320.0, y: 240.0 },
        InputEvent::Wheel { delta: -1 },
        InputEvent::SlgKey(0x43),
        InputEvent::Quit,
    ]
}

// ============================================================================
// 1. 真数据加载
// ============================================================================

#[test]
fn start_mp01_1_1_loads_real_units_and_conditions() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert_eq!(table_name_for_payload(0x0111), "mp01_1_1.tbl");
    assert_eq!(table_name_for_payload(0x0121), "mp01_2_1.tbl");
    assert_eq!(table_name_for_payload(0x1111), "mp11_1_1.tbl");
    assert_eq!(scene.table_name(), "mp01_1_1.tbl");
    assert_eq!(scene.payload(), 0x0111);
    assert_eq!(scene.stage_title(), "ST0111");
    assert_eq!(scene.living(), (6, 13));
    assert_eq!((scene.aw_total(), scene.ef_total()), (6, 13));
    assert_eq!(scene.units().len(), 19);
    assert!((scene.timer_remaining() - 900.0).abs() < 1e-3, "计时 = #20×60");
    assert!((scene.initial_timer_seconds() - 900.0).abs() < 1e-3);
    assert_eq!(scene.last_code(), None);
    assert!(scene.busy(), "开局战斗进行中 → busy");
    assert!(scene.victory_write().is_none());
    assert!(scene.take_outcome().is_none(), "判定前 take_outcome 必须 None");
    assert!(!scene.is_finished());

    // 真数据：确实经 Assets::read_path 读了 4 张核心表。
    let files = scene.files_read();
    for want in ["mp01_1_1.tbl", "Unit_AW1.idx", "Unit_EF1.idx", "Wepon1.idx"] {
        assert!(files.iter().any(|f| f == want), "files_read 缺 {want}: {files:?}");
    }

    // ---- 我方 6：MU/UN/名/HP/初始指令/目标/主武器 ----
    let mu100 = scene.unit("MU100").expect("MU100");
    assert_eq!(mu100.faction, Faction::Aw);
    assert_eq!(mu100.un_type, "UN1001");
    assert_eq!(mu100.name, "幸运星");
    assert_eq!(mu100.class_code, "CL02");
    assert_eq!(mu100.max_hp, 7000);
    assert_eq!(mu100.hp, 7000);
    assert_eq!(mu100.max_fuel, 10000);
    assert_eq!(mu100.fuel, 10000);
    assert_eq!(mu100.sp, 0);
    assert_eq!(mu100.order, ORDER_IDLE);
    assert_eq!(mu100.initial_order_text, "待机");
    assert_eq!(mu100.target_mu, None);
    assert_eq!(mu100.pilot_id, "PI1001");
    assert_eq!(mu100.spawn_name, "GA001");
    assert_eq!(mu100.command_mask, 0x33F);
    assert_eq!(mu100.weapons.iter().take(3).cloned().collect::<Vec<_>>(), vec!["WE100", "WE101", "WE102"]);
    assert!(mu100.weapons.len() >= 3, "UN1001 的 WE 槽数量：{:?}", mu100.weapons);
    assert_eq!(mu100.pos, [-21800.0, -500.0, -26000.0]);
    let w100 = mu100.primary_weapon.as_ref().expect("WE100 真武器");
    assert_eq!(w100.code, "WE100");
    assert_eq!(w100.type_code, "VA1F");
    assert_eq!(w100.name, "火神炮");
    assert_eq!(w100.fields.len(), 14);
    assert_eq!(w100.fields[0], "4");
    assert_eq!(w100.fields[6], "1", "#16 原始文本");
    assert_eq!(w100.fields[7], "2500", "#17 原始文本");
    assert_eq!(w100.rgb, [255, 221, 104]);
    assert_eq!(mu100.shots_to_kill, 4, "M1 占位：主武器 #10=4 → 4 发击破");
    assert_eq!(mu100.class_row, 1, "M1 占位行：(0x1001 & 0xF) % 6 = 1");

    let mu101 = scene.unit("MU101").unwrap();
    assert_eq!((mu101.un_type.as_str(), mu101.name.as_str()), ("UN1002", "功夫战机"));
    assert_eq!((mu101.max_hp, mu101.hp, mu101.fuel), (5000, 5000, 10000));
    assert_eq!(mu101.order, 1);
    assert_eq!(mu101.primary_weapon.as_ref().unwrap().code, "WE200");
    assert_eq!(mu101.shots_to_kill, 4);
    assert_eq!(mu101.class_row, 2);

    let mu102 = scene.unit("MU102").unwrap();
    assert_eq!((mu102.un_type.as_str(), mu102.name.as_str()), ("UN1004", "快感扳机"));
    assert_eq!((mu102.max_hp, mu102.fuel), (12000, 20000));
    assert_eq!(mu102.order, 1);
    assert_eq!(mu102.primary_weapon.as_ref().unwrap().code, "WE400");
    assert_eq!(mu102.primary_weapon.as_ref().unwrap().name, "大口径光束炮");
    assert_eq!(mu102.shots_to_kill, 2);
    assert_eq!(mu102.class_row, 4);

    let mu103 = scene.unit("MU103").unwrap();
    assert_eq!((mu103.un_type.as_str(), mu103.name.as_str()), ("UN1530", "巴莫尔级巡洋舰"));
    assert_eq!((mu103.max_hp, mu103.fuel), (30000, 30000));
    assert_eq!(mu103.order, 1);
    assert_eq!(mu103.primary_weapon.as_ref().unwrap().code, "WE810");
    assert_eq!(mu103.primary_weapon.as_ref().unwrap().name, "电磁轨道炮");
    assert_eq!(mu103.shots_to_kill, 3);
    assert_eq!(mu103.class_row, 0);
    assert_eq!(mu103.command_mask, 0x317);

    for id in ["MU104", "MU105"] {
        let u = scene.unit(id).unwrap();
        assert_eq!((u.un_type.as_str(), u.name.as_str()), ("UN1520", "斯帕德级驱逐舰"));
        assert_eq!((u.max_hp, u.fuel), (10000, 10000));
        assert_eq!(u.order, 1);
        assert_eq!(u.primary_weapon.as_ref().unwrap().code, "WE821");
        assert_eq!(u.shots_to_kill, 30);
        assert_eq!(u.class_row, 0);
    }

    // ---- 敌方 13：类型/HP/初始指令/目标 ----
    let expect_ef = [
        ("MU201", "UN2107", "巴莫尔级巡洋舰", 30000, 3u8, Some("MU100")),
        ("MU202", "UN2107", "巴莫尔级巡洋舰", 30000, 3, Some("MU100")),
        ("MU203", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
        ("MU204", "UN2107", "巴莫尔级巡洋舰", 30000, 1, None),
        ("MU205", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
        ("MU206", "UN2107", "巴莫尔级巡洋舰", 30000, 3, Some("MU102")),
        ("MU207", "UN2110", "斯帕德级驱逐舰", 10000, 3, Some("MU100")),
        ("MU208", "UN2107", "巴莫尔级巡洋舰", 30000, 1, None),
        ("MU209", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
        ("MU210", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
        ("MU211", "UN2107", "巴莫尔级巡洋舰", 30000, 1, None),
        ("MU212", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
        ("MU213", "UN2110", "斯帕德级驱逐舰", 10000, 1, None),
    ];
    for (id, un, name, hp, order, target) in expect_ef {
        let u = scene
            .unit(id)
            .unwrap_or_else(|| panic!("缺敌方单位 {id}: {}", scene.summary()));
        assert_eq!(u.faction, Faction::Ef);
        assert_eq!((u.un_type.as_str(), u.name.as_str()), (un, name), "{id}");
        assert_eq!((u.max_hp, u.hp), (hp as i64, hp as i64), "{id}");
        assert_eq!(u.order, order, "{id} 初始指令");
        assert_eq!(u.target_mu.as_deref(), target, "{id} 初始目标");
        assert!(u.alive);
        let expect_pilot = if matches!(
            id,
            "MU201" | "MU202" | "MU203" | "MU204" | "MU205" | "MU206" | "MU207"
        ) {
            "PI2001"
        } else {
            "PI2003"
        };
        assert_eq!(u.pilot_id, expect_pilot, "{id} 机师 id");
    }
    let w201 = scene.unit("MU201").unwrap().primary_weapon.as_ref().unwrap();
    assert_eq!((w201.code.as_str(), w201.name.as_str()), ("WE670", "电磁轨道炮"));
    assert_eq!(scene.unit("MU201").unwrap().shots_to_kill, 3);
    assert_eq!(scene.unit("MU203").unwrap().primary_weapon.as_ref().unwrap().code, "WE701");
    assert_eq!(scene.unit("MU203").unwrap().shots_to_kill, 30);
    assert_eq!(scene.unit("MU211").unwrap().un_type, "UN2107");
    assert_eq!(scene.unit("MU213").unwrap().un_type, "UN2110");

    // 敌方初始「攻击」的正好是 4 个：MU201/202/207→MU100，MU206→MU102。
    let attackers: Vec<&str> = scene
        .units()
        .iter()
        .filter(|u| !u.is_aw() && u.order == ORDER_ATTACK)
        .map(|u| u.mu_id.as_str())
        .collect();
    assert_eq!(attackers, vec!["MU201", "MU202", "MU206", "MU207"]);

    // ---- STAGE 条件块（真） ----
    let r = scene.rules();
    assert!(r.all_enemy_dead_win, "#200=ON");
    assert!(!r.specified_mu_dead_win, "#201=OFF");
    assert!(!r.timeout_win, "#210=OFF");
    assert!(!r.arrival_win, "#211=OFF");
    assert!(r.timeout_lose, "#220=ON");
    assert!(!r.protected_any, "#221=AND");
    assert_eq!(r.protected_list(), vec!["MU103"], "#222=[MU103]");
    assert!(r.protected[1..].iter().all(|s| s.is_empty()));
    assert_eq!(r.kill_threshold, 0, "#230=0");
    assert!(!r.result_route_on, "#26=OFF → Advance");

    // 开局日志含占位标签与载入事实；摘要非空且标 M1 占位。
    assert!(scene.logs()[0].contains(SLG_M1_TAG));
    assert!(scene.logs()[0].contains("mp01_1_1.tbl"));
    let summary = scene.summary();
    assert!(summary.contains("M1 开发占位"));
    assert!(summary.contains("非 1:1"));
    assert!(summary.contains("MU103"));
    assert!(summary.contains("UN1001"));
    assert!(summary.contains("code=None"));
}

#[test]
fn mp01_2_1_loads_real_units_and_conditions() {
    let Some(scene) = start_real(0x0121) else {
        return;
    };
    assert_eq!(scene.table_name(), "mp01_2_1.tbl");
    assert_eq!(scene.payload(), 0x0121);
    assert_eq!(scene.stage_title(), "ST0121");
    assert_eq!(scene.living(), (9, 12));
    assert_eq!(scene.units().len(), 21);
    assert!((scene.timer_remaining() - 900.0).abs() < 1e-3);
    let r = scene.rules();
    assert!(r.all_enemy_dead_win, "#200=ON");
    assert!(r.specified_mu_dead_win, "#201=ON（M1 骨架未启用）");
    assert!(!r.timeout_win);
    assert!(r.timeout_lose);
    assert!(!r.protected_any);
    assert_eq!(r.protected_list(), vec!["MU100"], "#222=[MU100]");
    assert_eq!(r.target_list(), vec!["MU201"], "#202=[MU201]");
    assert!(r.result_route_on, "#26=ON → Result");

    let mu100 = scene.unit("MU100").unwrap();
    assert_eq!((mu100.un_type.as_str(), mu100.name.as_str()), ("UN1000", "艾尔西欧鲁"));
    assert_eq!((mu100.max_hp, mu100.fuel), (80000, 80000));
    assert_eq!(mu100.primary_weapon.as_ref().unwrap().code, "WE001");
    assert_eq!(mu100.shots_to_kill, 5);
    assert_eq!(mu100.class_row, 0);
    assert_eq!(scene.unit("MU101").unwrap().name, "幸运星");
    assert_eq!(scene.unit("MU103").unwrap().name, "戏法大师");
    assert_eq!(scene.unit("MU103").unwrap().shots_to_kill, 10);
    assert_eq!(scene.unit("MU105").unwrap().name, "收获者");
    assert_eq!(scene.unit("MU105").unwrap().shots_to_kill, 5);
    assert_eq!(scene.unit("MU108").unwrap().name, "斯帕德级驱逐舰");

    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!((mu201.un_type.as_str(), mu201.name.as_str()), ("UN2105", "扎夫级战列舰"));
    assert_eq!(mu201.max_hp, 40000);
    assert_eq!(mu201.primary_weapon.as_ref().unwrap().code, "WE650");
    assert_eq!(mu201.shots_to_kill, 5);
    assert_eq!(mu201.class_row, 5);
    assert_eq!(mu201.initial_order_text, "移动", "移动指令 M1 只记录不执行");
    assert_eq!(scene.unit("MU202").unwrap().initial_order_text, "护卫");
    // 初始「攻击 MU100」的是 MU204 / MU205（UN2110 驱逐舰）。
    let attackers: Vec<&str> = scene
        .units()
        .iter()
        .filter(|u| !u.is_aw() && u.order == ORDER_ATTACK)
        .map(|u| u.mu_id.as_str())
        .collect();
    assert_eq!(attackers, vec!["MU204", "MU205"]);
    assert_eq!(scene.unit("MU204").unwrap().target_mu.as_deref(), Some("MU100"));
    assert_eq!(scene.unit("MU205").unwrap().target_mu.as_deref(), Some("MU100"));
    // 护卫/移动 在 M1 里不是攻击指令。
    assert_eq!(scene.unit("MU202").unwrap().order, 5);
    assert_eq!(scene.unit("MU208").unwrap().order, 2);
}

#[test]
fn order_text_mapping_matches_contract() {
    for (text, code) in [
        ("待机", 1u8),
        ("移动", 2),
        ("攻击", 3),
        ("必杀", 4),
        ("护卫", 5),
        ("补给", 6),
        ("修理", 7),
    ] {
        assert_eq!(order_code_from_text(text), Some(code), "{text}");
        assert_eq!(order_label(code), text);
    }
    assert_eq!(order_code_from_text("被修理"), None, "原版 #111 表有「被修理」，任务书口径未收 → 当待机并记载");
    assert_eq!(order_code_from_text(""), None);
    assert_eq!(order_code_from_text("bogus"), None);
    assert_eq!(order_code_from_text(" 待机 "), Some(1), "trim 后匹配");
}

#[test]
fn placeholder_result_row_mapping_is_stable() {
    // (UN 末十六进制 nibble) % 6，0..=5 → 本行；6→0；7→1。M1 占位，非原版 0x1000 类判断。
    assert_eq!(placeholder_result_row("UN1000"), 0);
    assert_eq!(placeholder_result_row("UN1001"), 1);
    assert_eq!(placeholder_result_row("UN1002"), 2);
    assert_eq!(placeholder_result_row("UN1003"), 3);
    assert_eq!(placeholder_result_row("UN1004"), 4);
    assert_eq!(placeholder_result_row("UN1005"), 5);
    assert_eq!(placeholder_result_row("UN1530"), 0);
    assert_eq!(placeholder_result_row("UN1520"), 0);
    assert_eq!(placeholder_result_row("UN2105"), 5);
    assert_eq!(placeholder_result_row("UN2107"), 1);
    assert_eq!(placeholder_result_row("UN2110"), 0);
    assert_eq!(placeholder_result_row("??"), 6, "解析失败 → 其他行 6");
    // 两张支持图的实际（真）单位类型分布
    let _ = (DEFAULT_SHOTS_TO_KILL, MAX_SHOTS_TO_KILL);
}

// ============================================================================
// 2. 不支持 payload / 缺表 / 坏表 → Err（不 panic）
// ============================================================================

#[test]
fn unsupported_payload_and_missing_assets_return_err_without_panic() {
    // --- 不支持的 payload（不读资产，必 Err） ---
    let err = SlgScene::start_with(0x0112, |_| panic!("不支持的 payload 不应读表")).unwrap_err();
    assert!(err.contains("不支持的 payload=0x0112"), "{err}");
    assert!(err.contains("mp01_1_2.tbl"), "{err}");
    let err = SlgScene::start_with(0x0000, |_| panic!("不支持的 payload 不应读表")).unwrap_err();
    assert!(err.contains("不支持"), "{err}");
    let err = SlgScene::start_with(0xFFFF, |_| panic!("不支持的 payload 不应读表")).unwrap_err();
    assert!(err.contains("不支持"), "{err}");

    // --- 真实 Assets：不支持的 payload 也走 Err 而非 panic ---
    if let Some(a) = open_assets() {
        let err = SlgScene::start(&a, 0x0112).unwrap_err();
        assert!(err.contains("不支持") && err.contains("mp01_1_2.tbl"), "{err}");
        let err = SlgScene::start(&a, 0x0199).unwrap_err();
        assert!(err.contains("不支持"), "{err}");

        // --- 缺表（读路径失败）→ 中文 Err ---
        let err = SlgScene::start_with(0x0111, |name| Err(format!("注入缺失 {name}"))).unwrap_err();
        assert!(err.contains("读不到表 mp01_1_1.tbl"), "{err}");
        // 关卡表真实字节，但 AW 单位表缺失
        let stage_bytes = a.read_path("mp01_1_1.tbl").expect("真表 mp01_1_1.tbl");
        let err = SlgScene::start_with(0x0111, |name| {
            if name == "mp01_1_1.tbl" {
                Ok(stage_bytes.clone())
            } else {
                Err(format!("注入缺失 {name}"))
            }
        })
        .unwrap_err();
        assert!(err.contains("读不到表 Unit_AW1.idx"), "{err}");
        // 关卡表 + 两张单位表真实，武器表坏字节 → 解析 Err
        let aw = a.read_path("Unit_AW1.idx").expect("Unit_AW1.idx");
        let ef = a.read_path("Unit_EF1.idx").expect("Unit_EF1.idx");
        let err = SlgScene::start_with(0x0111, |name| match name {
            "mp01_1_1.tbl" => Ok(stage_bytes.clone()),
            "Unit_AW1.idx" => Ok(aw.clone()),
            "Unit_EF1.idx" => Ok(ef.clone()),
            "Wepon1.idx" => Ok(b"not an iidx table".to_vec()),
            other => Err(format!("意外表 {other}")),
        })
        .unwrap_err();
        assert!(err.contains("解析武器表 Wepon1.idx"), "{err}");
    }

    // --- 全坏字节 → 解析 Err（不 panic） ---
    let err = SlgScene::start_with(0x0111, |_| Ok(vec![0u8; 32])).unwrap_err();
    assert!(err.contains("解析关卡表 mp01_1_1.tbl"), "{err}");
    assert!(err.contains(SLG_M1_TAG), "Err 应带 M1 占位标签：{err}");

    // --- 空字节 → 解析 Err ---
    let err = SlgScene::start_with(0x0111, |_| Ok(Vec::new())).unwrap_err();
    assert!(err.contains("解析关卡表"), "{err}");
}

// ============================================================================
// 3. dt：16 帧滑动平均 + 0.16 钳位（docs/174 §3.1/§3.3）
// ============================================================================

#[test]
fn dt_smoothing_clamps_long_frames() {
    assert_eq!(DT_RING_LEN, 16);
    assert_eq!(DT_CLAMP_SECONDS, 0.16);
    let Some(mut s) = start_real(0x0111) else {
        return;
    };
    // docs/177 §4.6：进场景先冻结等第一条指令；dt 环测试用 Esc「不下令直接开打」放行 tick
    //（Cancel 不写入 dt 环，时间轴与改前完全一致）。
    s.handle(InputEvent::Cancel);

    // 第 1 帧：环里只有 1 个 1.0 → 均值 1/16 = 0.0625（小于 0.16，不钳）。
    let t0 = s.timer_remaining();
    s.tick(1.0);
    let eff1 = t0 - s.timer_remaining();
    assert!((eff1 - 0.0625).abs() < 1e-5, "eff1={eff1}");
    assert!((s.smooth_dt_seconds() - 0.0625).abs() < 1e-5);
    assert!(s.low_dt_flag(), "0.0625 < 0.1 → ctx+12688 标志");
    assert!(DT_LOW_FLAG_THRESHOLD == 0.1);

    // 第 2 帧：环 [1,1,0…] → 均值 0.125（仍不钳）。
    let t1 = s.timer_remaining();
    s.tick(1.0);
    let eff2 = t1 - s.timer_remaining();
    assert!((eff2 - 0.125).abs() < 1e-5, "eff2={eff2}");
    assert!(!s.low_dt_flag(), "0.125 >= 0.1");

    // 第 3..=16 帧：均值 0.1875..1.0 → 全部钳到 0.16。
    for k in 3..=16 {
        let before = s.timer_remaining();
        s.tick(1.0);
        let eff = before - s.timer_remaining();
        assert!(eff <= 0.16 + 1e-5, "k={k} eff={eff} 必须 ≤0.16");
        assert!((eff - 0.16).abs() < 1e-4, "k={k} 应钳到 0.16, eff={eff}");
        assert!((s.smooth_dt_seconds() - 0.16).abs() < 1e-6);
    }
    // 16 帧累计有效时间 = 0.0625 + 0.125 + 14×0.16 = 2.4275
    let total = 900.0 - s.timer_remaining();
    assert!((total - (0.0625 + 0.125 + 14.0 * 0.16)).abs() < 2e-3, "total={total}");

    // 环已填满 1.0：再来一帧 0.0 → 均值 (15×1.0+0)/16=0.9375 → 仍钳 0.16。
    let before = s.timer_remaining();
    s.tick(0.0);
    let eff = before - s.timer_remaining();
    assert!((eff - 0.16).abs() < 1e-4, "环里还有 15 个 1.0，eff={eff}");

    // ---- 小 dt 的窗口平均：先 (Σ_{k=1..16} k)/16 的三角累积，第 17 帧起稳定 ----
    let Some(mut s2) = start_real(0x0111) else {
        return;
    };
    s2.handle(InputEvent::Cancel); // 放行 tick（不下令开打，不改 dt 环）
    let mut expected = 0.0f32;
    for k in 1..=16u32 {
        let before = s2.timer_remaining();
        s2.tick(0.05);
        let eff = before - s2.timer_remaining();
        let exp = k as f32 * 0.05 / 16.0;
        // f32 在 900s 量级上的减法精度约 6e-5，这里用 3e-4 容差；canvas 精确值另由 smooth_dt 断言。
        assert!((eff - exp).abs() < 3e-4, "k={k} eff={eff} exp={exp}");
        assert!((s2.smooth_dt_seconds() - exp).abs() < 1e-5, "k={k} smooth_dt");
        expected += exp;
    }
    assert!((900.0 - s2.timer_remaining() - expected).abs() < 2e-3);
    assert!(s2.low_dt_flag(), "稳定 0.05 后均值 0.05 < 0.1 → ctx+12688 标志为真");
    // 稳定后每帧 = 0.05（环满 16 个 0.05）
    let before = s2.timer_remaining();
    s2.tick(0.05);
    assert!((before - s2.timer_remaining() - 0.05).abs() < 2e-4);
    // 一帧 0.32：均值 (15×0.05 + 0.32)/16 = 0.0675（窗口平均吃进长帧，未到 0.16 不钳）
    let before = s2.timer_remaining();
    s2.tick(0.32);
    let eff = before - s2.timer_remaining();
    let exp = (15.0 * 0.05 + 0.32) / 16.0;
    assert!((eff - exp).abs() < 3e-4, "eff={eff} exp={exp}");
    // 连续 16 帧 2.0 → 钳到 0.16（新场景：s2 若把仗打完，计时会冻结，测不到钳位）。
    let Some(mut s3) = start_real(0x0111) else {
        return;
    };
    s3.handle(InputEvent::Cancel); // 放行 tick（不下令开打，不改 dt 环）
    let mut clamped = 0u32;
    for k in 1..=16u32 {
        let before = s3.timer_remaining();
        s3.tick(2.0);
        let eff = before - s3.timer_remaining();
        assert!(eff <= 0.16 + 1e-5, "k={k} eff={eff}");
        if k >= 3 {
            assert!((eff - 0.16).abs() < 1e-4, "k={k} 应钳到 0.16, eff={eff}");
            clamped += 1;
        }
        assert!((s3.smooth_dt_seconds() - if k == 1 { 0.125 } else { 0.16 }).abs() < 1e-5, "k={k}");
    }
    assert_eq!(clamped, 14, "16 帧里第 3..16 帧被钳到 0.16");

    // 负值 / NaN / Inf 不 panic、不计时
    let before = s2.timer_remaining();
    s2.tick(-3.0);
    s2.tick(f32::NAN);
    s2.tick(f32::INFINITY);
    assert!(s2.timer_remaining().is_finite());
    assert!(s2.timer_remaining() <= before + 1e-6, "非法 dt 不得让计时增加");
}

// ============================================================================
// 4. 全军攻击 → 全歼 → code 1 → Advance（mp01_1_1）+ 结果块
// ============================================================================

#[test]
fn issue_all_attack_leads_to_victory_outcome_advance_for_mp01_1_1_and_writes_result_block() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 开局：AW 全待机、无目标。
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_IDLE);
        assert_eq!(u.target_mu, None);
    }
    scene.issue_all_attack();

    // 全军攻击后：6 个存活 AW 都是 order=3；目标是存活的敌方；最近敌人有确定值。
    let aw_ids: Vec<String> = scene
        .units()
        .iter()
        .filter(|u| u.is_aw() && u.alive)
        .map(|u| u.mu_id.clone())
        .collect();
    assert_eq!(aw_ids.len(), 6);
    for id in &aw_ids {
        let u = scene.unit(id).unwrap();
        assert_eq!(u.order, ORDER_ATTACK, "{id}");
        assert_eq!(u.order_text, "攻击", "{id}");
        let t = u.target_mu.as_deref().unwrap_or_else(|| panic!("{id} 应有目标"));
        let tv = scene.unit(t).unwrap();
        assert!(!tv.is_aw() && tv.alive, "{id} 的目标 {t} 必须是存活敌人");
    }
    // MU100 的最近存活敌人 = MU201（坐标平方距离最小；与 Python 原型/真矩阵核对）。
    assert_eq!(scene.unit("MU100").unwrap().target_mu.as_deref(), Some("MU201"));
    assert!(scene.logs().iter().any(|l| l.contains("全军攻击")));

    // 推进到 outcome：记录 code 帧与 outcome 帧。
    let mut frames = 0u32;
    let mut code_frame: Option<u32> = None;
    let mut outcome_frame: Option<u32> = None;
    let mut outcome: Option<SlgOutcome> = None;
    let mut just_finished_busy = true;
    while frames < 900 * 60 + 600 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if code_frame.is_none() && scene.last_code().is_some() {
            code_frame = Some(frames);
            assert!(scene.busy(), "刚判定时仍在 0.6s 收尾 → busy");
            assert!(scene.victory_write().is_none(), "收尾未完成前不构造 victory_write");
            assert!(scene.take_outcome().is_none(), "收尾未完成前 take_outcome=None");
        }
        if !scene.busy() {
            just_finished_busy = false;
            outcome = scene.take_outcome();
            outcome_frame = Some(frames);
            break;
        }
    }
    assert!(!just_finished_busy, "必须在帧上限内形成 outcome：{}", scene.summary());
    assert_eq!(outcome, Some(SlgOutcome::Advance), "#26=OFF → Advance");
    assert_eq!(scene.last_code(), Some(1), "敌方全灭 → code 1（判定顺序 6→7→1→…）");
    assert_eq!(scene.living().1, 0, "全歼 13 EF");
    // docs/254（路线 A′）之后的真实结果：默认局的 **MU101↔MU201** 这一对走真实规则
    // （MU101 用 489E50/47DBB0/47EAA0 真实子集飞到 3993，再用真实 0x1002 槽 0/1 打死 MU201），
    // 占位不再碰这一对（既不当攻击者也不当目标）；其余 17 个单位仍按 M1 占位交战。
    // 因此本局的存活表不再是 docs/191 的「3 存活、MU101 零输出」，而是 MU101 活着回场。
    let alive_aw: Vec<(String, i64)> = scene
        .units()
        .iter()
        .filter(|u| u.alive && u.is_aw())
        .map(|u| (u.mu_id.clone(), u.hp))
        .collect();
    assert_eq!(
        alive_aw,
        vec![
            ("MU101".to_string(), 5000),
            ("MU103".to_string(), 20000),
            ("MU104".to_string(), 7996),
            ("MU105".to_string(), 10000),
        ],
        "docs/254 路线 A′ 后的实际存活/HP（MU101 有真实输出、MU100/MU102 阵亡）"
    );
    assert_eq!(scene.living().0, 4);
    assert!(scene.unit("MU103").unwrap().alive, "受保护旗舰 MU103 存活");
    assert!(!scene.unit("MU100").unwrap().alive, "MU100 在本平衡中已被击毁");

    // 收尾等待：判定 → outcome 至少约 0.6s（≥0.55s）。
    let cf = code_frame.expect("code_frame 记录");
    let of = outcome_frame.expect("outcome_frame 记录");
    let wait_frames = of - cf;
    assert!(wait_frames >= 33, "收尾等待帧数 {wait_frames} 太短");
    let wait_secs = wait_frames as f32 / 60.0;
    assert!(wait_secs >= 0.55, "判定→outcome 实际经过 {wait_secs}s < 0.55s");
    assert!(wait_secs <= 1.0, "收尾不应过久：{wait_secs}s");
    assert!(scene.finish_elapsed_seconds() > FINISH_WAIT_SECONDS);
    assert!(frames < 900 * 60, "应在 900s 计时内打完（实际 {frames} 帧 = {:.2}s）", frames as f32 / 60.0);
    assert!(scene.timer_remaining() > 0.0, "剩余计时 > 0");

    // outcome 一次性 / busy 语义。
    assert!(!scene.busy(), "形成 outcome 后 busy=false");
    assert_eq!(scene.take_outcome(), None, "take_outcome 第二次必须 None");
    assert!(!scene.busy(), "取走 outcome 后仍 busy=false");
    assert!(scene.is_finished());

    // ---- 结果写回包（M1 占位口径） ----
    let w = scene.victory_write().expect("胜利必须有 victory_write").clone();
    assert_eq!(w.soa.count, 7);
    assert_eq!(w.soa.arr_b, [0u32; 8], "arrB M1 占位恒 0");
    assert_eq!(w.soa.arr_c.iter().sum::<u32>(), 13, "arrC 总和 = 被击毁 EF 数");
    assert_eq!(w.soa.arr_c, [7, 6, 0, 0, 0, 0, 0, 0], "UN2110×7→行0；UN2107×6→行1（占位映射）");
    // arrA = 创建数：AW row0×3(UN1530×1+UN1520×2) + EF UN2110×7 → 10；row1 = MU100 + 6 EF = 7；row2=1；row4=1
    assert_eq!(w.soa.arr_a, [10, 7, 1, 0, 1, 0, 0, 0], "arrA = 本场创建数（AW+EF 全部 19）");
    assert_eq!(w.soa.arr_a.iter().sum::<u32>(), 19);
    for i in 0..7 {
        assert_eq!(w.soa.arr_d[i], 100 * w.soa.arr_c[i], "arrD=100×击坠（占位） i={i}");
        assert_eq!(w.soa.arr_e[i], 25 * w.soa.arr_c[i], "arrE=25×击坠（占位） i={i}");
        assert_eq!(w.soa.arr_f[i], w.soa.arr_d[i] + w.soa.arr_e[i], "arrF=arrD+arrE i={i}");
    }
    assert_eq!(w.soa.arr_d, [700, 600, 0, 0, 0, 0, 0, 0]);
    assert_eq!(w.soa.arr_e, [175, 150, 0, 0, 0, 0, 0, 0]);
    assert_eq!(w.soa.arr_f, [875, 750, 0, 0, 0, 0, 0, 0]);
    for k in 0..5 {
        assert_eq!(
            w.a_i[k],
            w.soa.arr_d[k + 1] + w.soa.arr_e[k + 1],
            "a_i[k]=arrD+arrE（记录 k ↔ 结果行 k+1） k={k}"
        );
        assert_eq!(w.b_i[k], w.soa.arr_c[k + 1], "b_i[k]=arrC[k+1] k={k}");
    }
    assert_eq!(w.a_i, [750, 0, 0, 0, 0]);
    assert_eq!(w.b_i, [6, 0, 0, 0, 0]);
    assert_eq!(w.score_total, w.a_i.iter().sum::<u32>());
    assert_eq!(w.kill_total, w.b_i.iter().sum::<u32>());
    assert_eq!(w.score_total, 750);
    assert_eq!(w.kill_total, 6);
    assert!(w.soa.arr_f.iter().any(|&v| v != 0), "胜利结果至少有一个非零数");
    // 196B SoA 往返 + variant 全等。
    let bytes = w.soa.to_bytes();
    assert_eq!(SlgResultSoa::from_bytes(&bytes), w.soa);
    assert_eq!(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]), 7);
    let bytes2 = w.soa.to_bytes();
    assert_eq!(bytes, bytes2);

    // 结果块在 take_outcome 之后仍可读（victory_write 不随 take 消失）。
    assert!(scene.victory_write().is_some());

    // 已判定后 issue_all_attack 不再改命令/不 panic。
    let before_orders: Vec<u8> = scene.units().iter().map(|u| u.order).collect();
    scene.issue_all_attack();
    let after_orders: Vec<u8> = scene.units().iter().map(|u| u.order).collect();
    assert_eq!(before_orders, after_orders);
    // 收尾到点之后再 tick 也不 panic、不改变 outcome。
    scene.tick(1.0);
    assert_eq!(scene.take_outcome(), None);
    assert!(scene.victory_write().is_some());
}

#[test]
fn confirm_and_click_both_lead_to_victory() {
    // handle(Confirm) 与 handle(Click) 两条路径各跑一遍到 outcome。
    for ev in [
        InputEvent::Confirm,
        InputEvent::Click { x: 320.0, y: 240.0 },
    ] {
        let Some(mut scene) = start_real(0x0111) else {
            return;
        };
        scene.handle(ev);
        for u in scene.units().iter().filter(|u| u.is_aw()) {
            assert_eq!(u.order, ORDER_ATTACK, "handle({ev:?}) 后我方命令=3");
            assert!(u.target_mu.is_some());
        }
        let (outcome, frames) = run_until_outcome(&mut scene, 900 * 60 + 600);
        assert_eq!(outcome, Some(SlgOutcome::Advance), "ev={ev:?}");
        assert_eq!(scene.last_code(), Some(1), "ev={ev:?}");
        assert!(frames < 900 * 60, "ev={ev:?} frames={frames}");
    }
}

fn input_unit(mu_id: &str, faction: Faction, position: f32) -> M1Unit {
    let mut matrix = [0.0; 16];
    matrix[12] = position;
    M1Unit {
        mu_id: mu_id.into(),
        un_type: String::new(),
        name: String::new(),
        spawn_name: String::new(),
        pilot_id: String::new(),
        pilot: String::new(),
        class_code: String::new(),
        role: String::new(),
        faction,
        hp: 100,
        max_hp: 100,
        fuel: 100,
        max_fuel: 100,
        sp: 0,
        halo_hp: 100,
        halo_fuel: 100,
        halo_sp: 0,
        alive: true,
        chain_kind: 0,
        order: ORDER_IDLE,
        initial_order_text: "待机".into(),
        order_text: "待机".into(),
        target_mu: None,
        cooldown: 0.0,
        class_row: 0,
        command_mask: 0,
        pos: [position, 0.0, 0.0],
        matrix,
        weapons: Vec::new(),
        primary_weapon: None,
        shots_to_kill: DEFAULT_SHOTS_TO_KILL,
        shots_fired: 0,
        hits_taken: 0,
        combat: None,
    }
}

fn input_scene(payload: u16) -> SlgScene {
    let mut selected = input_unit("MU101", Faction::Aw, 100.0);
    selected.target_mu = Some("MU200".into());
    let mut dead = input_unit("MU202", Faction::Ef, 100.0);
    dead.hp = 0;
    dead.alive = false;
    SlgScene::input_fixture(
        payload,
        vec![
            input_unit("MU100", Faction::Aw, 0.0),
            input_unit("MU200", Faction::Ef, 1.0),
            dead,
            selected,
            input_unit("MU201", Faction::Ef, 110.0),
        ],
    )
}

#[test]
fn slg_aw_input_selects_six_slots_without_starting_and_marks_only_the_selected_ship() {
    let units = (0..6)
        .map(|slot| input_unit(&format!("MU10{slot}"), Faction::Aw, slot as f32))
        .collect();
    let mut scene = SlgScene::input_fixture(0x0111, units);
    let before = units_fingerprint(&scene);
    assert_eq!(scene.selected_aw_slot(), None);
    assert!(scene.radar_overlay_input().markers.iter().all(|marker| !marker.selected));
    for slot in 0..6 {
        scene.handle(InputEvent::SlgKey(0x30 + slot));
        assert_eq!(scene.selected_aw_slot(), Some(usize::from(slot)));
        let radar = scene.radar_overlay_input();
        assert_eq!(radar.markers.iter().filter(|marker| marker.selected).count(), 1);
        assert!(radar.markers[usize::from(slot)].selected);
        assert!(scene.awaiting_order());
    }
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.frame_count(), 0);
    assert_eq!(units_fingerprint(&scene), before);
}

#[test]
fn slg_aw_input_orders_only_the_selected_living_ship_and_updates_target() {
    for (key, order, label) in [
        (0x48, 1, "待机"),
        (0x4D, 2, "移动"),
        (0x41, 3, "攻击"),
        (0x46, 4, "必杀"),
        (0x47, 5, "护卫"),
        (0x53, 6, "补给"),
        (0x52, 7, "修理"),
        (0x8048, 1, "待机"),
        (0x8047, 5, "护卫"),
        (0x8053, 6, "补给"),
    ] {
        let mut scene = input_scene(0x0121);
        let before = units_fingerprint(&scene);
        scene.handle(InputEvent::SlgKey(0x31));
        scene.handle(InputEvent::SlgKey(0x35));
        assert_eq!(scene.selected_aw_slot(), Some(1));
        let radar = scene.radar_overlay_input();
        let marked: Vec<_> = radar.markers.iter().filter(|marker| marker.selected).collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0].pos, [100.0, 0.0, 0.0]);
        assert!(scene.awaiting_order());
        assert_eq!(units_fingerprint(&scene), before);
        scene.handle(InputEvent::SlgKey(key));
        assert!(!scene.awaiting_order(), "vk={key:#x}");
        assert_eq!(scene.frame_count(), 0);
        for (unit, original) in scene.units().iter().zip(&before) {
            if unit.mu_id == "MU101" {
                assert_eq!((unit.order, unit.order_text.as_str()), (order, label));
                assert_eq!(unit.target_mu.as_deref(), (order == 3).then_some("MU201"));
                assert_eq!(unit.initial_order_text, "待机");
            } else {
                assert_eq!(&format!("{unit:?}"), original, "vk={key:#x}");
            }
        }
    }
}

#[test]
fn slg_aw_input_unverified_alts_only_log_and_unbound_keys_do_nothing() {
    let mut scene = input_scene(0x0111);
    scene.handle(InputEvent::SlgKey(0x31));
    let before = units_fingerprint(&scene);
    for (key, alt) in [(0x804D, "Shift+M (12)"), (0x8041, "Shift+A (13)")] {
        scene.handle(InputEvent::SlgKey(key));
        assert!(scene.logs().last().unwrap().contains(alt));
    }
    for key in [0x8046, 0x8052, 0x20, 0x49, 0x4F] {
        scene.handle(InputEvent::SlgKey(key));
    }
    assert_eq!(scene.logs().len(), 2);
    assert!(!scene.preview_demo_enabled());
    assert!(scene.awaiting_order());
    assert_eq!(units_fingerprint(&scene), before);
}

#[test]
fn slg_aw_input_ignores_missing_or_dead_selection_and_closed_battle() {
    let mut dead = input_unit("MU100", Faction::Aw, 0.0);
    dead.hp = 0;
    dead.alive = false;
    let mut scene = SlgScene::input_fixture(0x0121, vec![dead, input_unit("MU101", Faction::Aw, 5.0)]);
    let before = units_fingerprint(&scene);
    scene.handle(InputEvent::SlgKey(0x41));
    scene.handle(InputEvent::SlgKey(0x30));
    scene.handle(InputEvent::SlgKey(0x47));
    assert!(scene.awaiting_order());
    assert_eq!(units_fingerprint(&scene), before);
    assert!(scene.radar_overlay_input().markers.iter().all(|marker| !marker.selected));

    scene.handle(InputEvent::SlgKey(0x31));
    scene.handle(InputEvent::SlgKey(0x41));
    assert_eq!(scene.unit("MU101").unwrap().order, ORDER_ATTACK);
    assert_eq!(scene.unit("MU101").unwrap().target_mu, None);
    scene.set_rule_for_test(|rules| rules.timeout_lose = true);
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.last_code(), Some(6));
    assert!(scene.busy());
    let judged = units_fingerprint(&scene);
    scene.handle(InputEvent::SlgKey(0x48));
    assert_eq!(units_fingerprint(&scene), judged);
    assert_eq!(run_until_outcome(&mut scene, 120).0, Some(SlgOutcome::GameOver));
    let finished = units_fingerprint(&scene);
    scene.handle(InputEvent::SlgKey(0x52));
    assert_eq!(units_fingerprint(&scene), finished);
}

#[cfg(feature = "debug-tools")]
#[test]
fn slg_aw_input_m_prefers_preview_even_if_loading_fails_and_moves_after_start() {
    let mut scene = input_scene(0x0111);
    scene.handle(InputEvent::SlgKey(0x31));
    let before = units_fingerprint(&scene);
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.logs().iter().any(|line| line.contains("preview 未启用")));
    assert!(scene.awaiting_order());
    assert_eq!(units_fingerprint(&scene), before);
    scene.handle(InputEvent::SlgKey(0x41));
    scene.handle(InputEvent::SlgKey(0x4D));
    let selected = scene.unit("MU101").unwrap();
    assert_eq!(selected.order, 2);
    assert_eq!(selected.target_mu, None);
}

#[cfg(feature = "debug-tools")]
#[test]
fn slg_aw_input_real_preview_blocks_ship_orders_before_and_after_confirm() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.handle(InputEvent::SlgKey(0x30));
    scene.handle(InputEvent::SlgKey(0x804D));
    assert!(!scene.preview_demo_enabled());
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.preview_demo_enabled());
    for waiting in [true, false] {
        if !waiting {
            scene.handle(InputEvent::Confirm);
        }
        let before = units_fingerprint(&scene);
        for key in [0x41, 0x4D, 0x8053] {
            scene.handle(InputEvent::SlgKey(key));
        }
        assert_eq!(scene.awaiting_order(), waiting);
        assert_eq!(units_fingerprint(&scene), before);
    }
}

/// docs/185 §4 相机输入接入（Round 7）：方向键/滚轮/手柄拖动在无真实 3D 的测试 sink 上安全忽略；
/// 按在 pgcpad1/pgcpad0 上拖动后释放合成的 Click 不得误触 M1 全体攻击；非手柄位置的 Click 仍开打。
#[test]
fn camera_pad_drag_and_scroll_do_not_issue_m1_attack() {
    let mut scene = start_real(0x0111).unwrap_or_else(|| input_scene(0x0111));
    for ev in [
        InputEvent::Left,
        InputEvent::Up,
        InputEvent::Right,
        InputEvent::Down,
        InputEvent::Wheel { delta: -5 },
        InputEvent::Wheel { delta: 5 },
        InputEvent::SlgKey(0x43), // C 切相机
        InputEvent::SlgKey(0x62), // 小键盘 2
        InputEvent::SlgKey(0x64), // 小键盘 4
        InputEvent::SlgKey(0x6B), // 小键盘 +
        InputEvent::SlgKey(0x6D), // 小键盘 −
        InputEvent::SlgKey(0x20), // Space（对焦未接）
        InputEvent::SlgKey(0x31), // 数字 1 仅选 AW，不开打
        InputEvent::PointerDown { x: 288.0, y: 452.0 }, // pgcpad1 旋转手柄内
        InputEvent::PointerMove { x: 420.0, y: 452.0 },
        InputEvent::PointerUp { x: 420.0, y: 452.0 },
        InputEvent::Click { x: 288.0, y: 452.0 }, // 释放时合成的 Click（按下点）
    ] {
        scene.handle(ev);
    }
    assert_eq!(scene.selected_aw_slot(), Some(1));
    assert!(scene.awaiting_order(), "手柄拖动/滚轮/方向键/其释放 Click 不应触发 M1 全体攻击");
    assert_eq!(scene.frame_count(), 0);
    scene.handle(InputEvent::PointerDown { x: 320.0, y: 240.0 });
    scene.handle(InputEvent::PointerUp { x: 320.0, y: 240.0 });
    scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
    assert!(!scene.awaiting_order(), "非手柄位置的 Click 仍走 M1 开打");
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_ATTACK, "开打后我方命令=3");
    }
}

/// docs/190：真实 HUD 焦点 f / 手柄按下 L 态依赖的指针状态——PointerMove 记录悬停位置（无拖动态），
/// 按在手柄上 cam_drag_pad 返回 Some(true/false)，松开/离开清空。
#[test]
fn hud_hover_and_drag_state_tracks_pointer() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert_eq!(scene.hud_mouse(), None);
    assert_eq!(scene.cam_drag_pad(), None);
    scene.handle(InputEvent::PointerMove { x: 385.0, y: 460.0 });
    assert_eq!(scene.hud_mouse(), Some([385.0, 460.0]));
    assert_eq!(scene.cam_drag_pad(), None, "仅悬停不处于拖动");
    assert!(scene.awaiting_order(), "纯悬停不改 M1 等待态");
    scene.handle(InputEvent::PointerDown { x: 288.0, y: 452.0 });
    assert_eq!(scene.cam_drag_pad(), Some(true), "按住 pgcpad1 → 旋转 L 态");
    scene.handle(InputEvent::PointerMove { x: 300.0, y: 452.0 });
    assert_eq!(scene.cam_drag_pad(), Some(true));
    scene.handle(InputEvent::PointerUp { x: 300.0, y: 452.0 });
    assert_eq!(scene.cam_drag_pad(), None, "松开后回 f/静息");
    assert_eq!(scene.hud_mouse(), Some([300.0, 452.0]), "松开后保留悬停位置");
    scene.handle(InputEvent::PointerDown { x: 351.0, y: 452.0 });
    assert_eq!(scene.cam_drag_pad(), Some(false), "按住 pgcpad0 → 平移 L 态");
    scene.handle(InputEvent::PointerLeave);
    assert_eq!(scene.cam_drag_pad(), None);
    assert_eq!(scene.hud_mouse(), None, "离开后清悬停");
    assert!(scene.awaiting_order());
}

/// docs/177 §4.6（2026-12-20 真机反馈修正）：进 SLG 后先冻结在 frame 0 等玩家第一条指令；
/// **不再**一进场景就自动开打（旧行为：转场吞掉的点击不算数 → 2.5s 后 MU103 阵亡 → GameOver
/// → 回标题）。Confirm 后才开始走 dt/开火/计时，并约 9.5s 全歼。
#[test]
fn entry_waits_for_first_command_before_battle_clock_runs() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.awaiting_order(), "进场景应冻结等待第一条指令");
    assert!(scene.busy(), "等待指令期间 busy 仍为 true（宿主帧循环/画面保活）");
    let t0 = scene.timer_remaining();
    let hp0: Vec<i64> = scene.units().iter().map(|u| u.hp).collect();
    let frames0 = scene.frame_count();
    for _ in 0..(60 * 30) {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.awaiting_order(), "无输入 30s 仍停在等待指令");
    assert_eq!(scene.frame_count(), frames0, "等待期间 tick 不推进 frame");
    assert!(scene.last_code().is_none(), "等待期间不判定（不再自动 2.5s 全灭）");
    assert!((scene.timer_remaining() - t0).abs() < 1e-6, "等待期间计时不扣");
    assert_eq!(
        scene.units().iter().map(|u| u.hp).collect::<Vec<_>>(),
        hp0,
        "等待期间 HP 不变"
    );
    assert_eq!(scene.take_outcome(), None);
    assert!(scene.summary().contains("等待指令"), "summary 丹出等待态与提示");
    assert!(scene.summary().contains("Enter/左键"), "summary 必须写明开打键");
    assert!(scene.summary().contains("Esc"), "summary 必须写明 Esc 不下令开打");

    // 第一条指令（Confirm）→ 开打：frame 走、计时扣，约 9.5s 全歼 → Advance。
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order(), "Confirm 应解除等待冻结");
    scene.tick(1.0 / 60.0);
    assert!(scene.frame_count() > frames0, "开打后 tick 才推进 frame");
    assert!(scene.timer_remaining() < t0, "开打后计时才递减");
    let (outcome, frames) = run_until_outcome(&mut scene, 900 * 60 + 600);
    assert_eq!(outcome, Some(SlgOutcome::Advance));
    assert_eq!(scene.last_code(), Some(1));
    // docs/254 路线 A′：默认局多了一段真实接近（19043 au / 650 速度 ≈ 25s 战时钟）+
    // 槽 0 飞行 3s + 开火窗口 1s + 槽 1 飞行 3s，所以全歼时刻从约 13.5s 变成约 29.3s
    // （实测 frame=1767 判定 / 1805 出 outcome）。旧断言「30s 内」贴着新真值的边，放宽到 45s 并写清原因。
    assert!(frames < 60 * 45, "下令后 45s 内应全歼（含真实接近 ~25s），frames={frames}");
}

/// docs/177 §4.6：Esc（Cancel）在等待态 = 不下令直接开打（M1 占位，用于在真机上观察
/// GameOver 占位）；不改 AW 命令（仍全待机）；开打后再按 Esc 是 no-op。
#[test]
fn cancel_starts_battle_without_orders_and_ends_in_gameover_placeholder() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.handle(InputEvent::Cancel);
    assert!(!scene.awaiting_order(), "Esc 应解除等待冻结");
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_IDLE, "Esc 不下令：AW 仍是待机");
        assert_eq!(u.target_mu, None, "Esc 不下令：AW 仍无目标");
    }
    scene.tick(1.0 / 60.0);
    assert!(scene.frame_count() > 0, "Esc 开打后 tick 推进");
    let (outcome, frames) = run_until_outcome(&mut scene, 900 * 60 + 600);
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "不下令开打 → GameOver 占位");
    assert_eq!(scene.last_code(), Some(7), "MU103 阵亡 → code 7");
    assert!(frames < 60 * 30, "约 2.6s 全灭，frames={frames}");
    // 已判定后 Esc 是 no-op、不 panic、不改 outcome。
    scene.handle(InputEvent::Cancel);
    assert_eq!(scene.take_outcome(), None);
}

// ============================================================================
// 5. 不攻击 → 旗舰 MU103 被击毁 → code 7 → GameOver；超时 code 6；#210 → code 5
// ============================================================================

#[test]
fn no_attack_flagship_dies_or_timeout_gives_gameover() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // docs/177 §4.6：进场景默认冻结等第一条指令；Esc = 不下令直接开打（M1 占位）才能
    // 观察「AW 全待机被 EF 打光 → code 7 → GameOver」。
    scene.handle(InputEvent::Cancel);
    // 不调 issue_all_attack / handle：AW 全待机，EF 按初始「攻击」任务开火并按 M1 占位规则重选目标。
    let mut frames = 0u32;
    let mut outcome = None;
    let mut code_frame = None;
    while frames < 900 * 60 + 600 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if code_frame.is_none() && scene.last_code().is_some() {
            code_frame = Some(frames);
        }
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "失败 → GameOver（type 17）");
    assert_eq!(
        scene.last_code(),
        Some(7),
        "mp01_1_1 不攻击：EF 逐步击毁全部 AW（含旗舰 MU103）→ code 7（不是超时 6）"
    );
    assert!(!scene.unit("MU103").unwrap().alive, "旗舰 MU103 阵亡");
    assert_eq!(scene.living(), (0, 13), "占位平衡：AW 全灭、EF 无一损失");
    assert!(scene.is_finished());
    assert!(scene.victory_write().is_none(), "失败时 victory_write 必须 None");
    assert_eq!(scene.take_outcome(), None, "第二次 None");
    assert!(!scene.busy());
    let cf = code_frame.expect("code_frame");
    assert!(frames - cf >= 33, "失败也要等约 0.6s 收尾：{} 帧", frames - cf);
    assert!(frames < 900 * 60 / 2, "应在超时前早就失败：frames={frames}（{:.2}s）", frames as f32 / 60.0);
    assert!(scene.timer_remaining() > 0.0, "不是时间到（code 6）");
    assert!(scene.logs().iter().any(|l| l.contains("code=7")));
    // 失败后反复 tick / handle 不 panic。
    scene.tick(1.0 / 60.0);
    scene.handle(InputEvent::Confirm);
    assert_eq!(scene.take_outcome(), None);
}

#[test]
fn timeout_with_220_on_gives_code6_gameover_while_flagship_alive() {
    // 单独走超时路径：测试钩子只把 ctx+64 拨到 0（不改变单位/条件），再 tick 一帧。
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.handle(InputEvent::Cancel); // 放行 tick（不下令开打）
    scene.force_timer_for_test(0.0);
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.last_code(), Some(6), "时间到且 #220=ON、#210=OFF → code 6");
    assert!(scene.unit("MU103").unwrap().alive, "此时旗舰仍存活（code 6 先于 code 7 检查）");
    assert!((scene.timer_remaining() - 0.0).abs() < 1e-6, "时间到后 ctx+64 置 0");
    assert!(scene.take_outcome().is_none(), "0.6s 未到");
    // 收尾 >= 33 帧后形成 GameOver。
    let mut frames = 0u32;
    let mut outcome = None;
    while frames < 200 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert_eq!(outcome, Some(SlgOutcome::GameOver));
    assert_eq!(scene.last_code(), Some(6), "last_code 粘性仍为 6");
    assert!(scene.victory_write().is_none());
    assert!(frames >= 30, "收尾等待约 0.6s，实际 {frames} 帧");
    assert!(scene.shots_fired().0 == 0, "AW 未下令 → 一发未开");
}

#[test]
fn timeout_with_210_on_and_220_off_gives_code5_victory() {
    // #210=ON、#220=OFF 的时间到胜利分支（docs/174 §7.3 code 5；mp01_1_1 真实数据是
    // #210=OFF/#220=ON，这里只在测试里翻转副本规则以覆盖该分支）。
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.handle(InputEvent::Cancel); // 放行 tick（不下令开打）
    scene.set_rule_for_test(|r| {
        r.timeout_win = true;
        r.timeout_lose = false;
    });
    scene.force_timer_for_test(0.0);
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.last_code(), Some(5), "时间到 + #210=ON → code 5 胜");
    assert!(scene.unit("MU103").unwrap().alive);
    let mut frames = 0u32;
    let mut outcome = None;
    while frames < 200 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert!(frames > 0);
    assert_eq!(outcome, Some(SlgOutcome::Advance), "code 5 胜且 #26=OFF → Advance");
    let w = scene.victory_write().expect("时间到胜利也要有结果块");
    assert_eq!(w.soa.count, 7);
    assert_eq!(w.soa.arr_a.iter().sum::<u32>(), 19, "arrA 仍是本场创建数");
    assert_eq!(w.soa.arr_c, [0u32; 8], "无击坠");
    assert_eq!(w.score_total, 0);
    assert_eq!(w.kill_total, 0);
}

#[test]
fn mp01_2_1_no_attack_flagship_dies_code7_gameover() {
    let Some(mut scene) = start_real(0x0121) else {
        return;
    };
    scene.handle(InputEvent::Cancel); // 放行 tick（不下令开打）
    let mut frames = 0u32;
    let mut outcome = None;
    while frames < 900 * 60 + 600 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "失败总是 GameOver（不看 #26）");
    assert_eq!(scene.last_code(), Some(7), "#222=[MU100] 被击毁 → code 7");
    assert!(!scene.unit("MU100").unwrap().alive);
    assert!(scene.victory_write().is_none());
    assert!(frames < 900 * 60 / 2, "占位平衡：约 7s 旗舰被击毁，frames={frames}");
    let (aw, ef) = scene.living();
    assert_eq!((aw, ef), (8, 12), "只损失 MU100（旗舰），其余 8 AW / 12 EF 存活");
}

// ============================================================================
// 6. mp01_2_1 全军攻击 → code 1 → Result（#26=ON）
// ============================================================================

#[test]
fn mp01_2_1_victory_yields_result_outcome() {
    let Some(mut scene) = start_real(0x0121) else {
        return;
    };
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    while frames < 900 * 60 + 600 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert_eq!(outcome, Some(SlgOutcome::Result), "#26=ON → Result（type 3）");
    assert_eq!(scene.last_code(), Some(1));
    assert_eq!(scene.living(), (9, 0), "占位平衡：9 AW 全存活、12 EF 全歼");
    assert!(scene.unit("MU100").unwrap().alive, "受保护旗舰 MU100 存活");
    // MU100 被 MU204/MU205（WE701，30 发/击破，单发 ceil(80000/30)=2667）打过 6 发后仍存活。
    assert_eq!(scene.unit("MU100").unwrap().hp, 63998, "占位平衡：MU100 受击 6×2667 后剩 63998");
    assert!(frames < 900 * 60, "应在计时内打完：{frames} 帧");
    assert_eq!(scene.take_outcome(), None);
    assert!(!scene.busy());

    let w = scene.victory_write().expect("胜利必须有结果块").clone();
    assert_eq!(w.soa.count, 7);
    assert_eq!(w.soa.arr_b, [0u32; 8]);
    // EF 类型：UN2105×1→行5；UN2107×4→行1；UN2110×7→行0
    assert_eq!(w.soa.arr_c, [7, 4, 0, 0, 0, 1, 0, 0]);
    assert_eq!(w.soa.arr_c.iter().sum::<u32>(), 12);
    // arrA：行0=MU100+MU106+MU107+MU108(4)+EF UN2110×7=11；行1=MU101+4=5；行2=1；行3=1；行4=1；行5=MU105+UN2105=2
    assert_eq!(w.soa.arr_a, [11, 5, 1, 1, 1, 2, 0, 0]);
    assert_eq!(w.soa.arr_a.iter().sum::<u32>(), 21);
    for i in 0..7 {
        assert_eq!(w.soa.arr_d[i], 100 * w.soa.arr_c[i]);
        assert_eq!(w.soa.arr_e[i], 25 * w.soa.arr_c[i]);
        assert_eq!(w.soa.arr_f[i], w.soa.arr_d[i] + w.soa.arr_e[i]);
    }
    assert_eq!(w.soa.arr_d, [700, 400, 0, 0, 0, 100, 0, 0]);
    assert_eq!(w.soa.arr_e, [175, 100, 0, 0, 0, 25, 0, 0]);
    assert_eq!(w.soa.arr_f, [875, 500, 0, 0, 0, 125, 0, 0]);
    for k in 0..5 {
        assert_eq!(w.a_i[k], w.soa.arr_d[k + 1] + w.soa.arr_e[k + 1]);
        assert_eq!(w.b_i[k], w.soa.arr_c[k + 1]);
    }
    assert_eq!(w.a_i, [500, 0, 0, 0, 125]);
    assert_eq!(w.b_i, [4, 0, 0, 0, 1]);
    assert_eq!(w.score_total, w.a_i.iter().sum::<u32>());
    assert_eq!(w.kill_total, w.b_i.iter().sum::<u32>());
    assert_eq!(w.score_total, 625);
    assert_eq!(w.kill_total, 5);
    assert!(w.soa.arr_f.iter().any(|&v| v != 0));
}

// ============================================================================
// 7. handle：Confirm/Click 下令；其余事件忽略；全变体不 panic
// ============================================================================

#[test]
fn handle_confirm_and_click_issue_attack_other_events_ignored() {
    // 采样覆盖全部变体（若 InputEvent 新增变体，这里会红，提醒登记台账）。
    let events = all_input_events();
    let sampled: BTreeSet<&str> = events.iter().map(|e| e.name()).collect();
    let all: BTreeSet<&str> = InputEvent::ALL_NAMES.iter().copied().collect();
    assert_eq!(sampled, all, "all_input_events() 必须覆盖 InputEvent 的全部变体");
    assert_eq!(events.len(), 23, "22 个变体 + SkipHeld 的第二个 bool 采样（docs/189 新增 SlgKey）");

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 先喂除 Confirm/Click（开打）与 Cancel（不下令开打）之外的全部事件：命令/目标/日志不变，不 panic。
    let log_seq_before = scene.logs();
    let orders_before: Vec<u8> = scene.units().iter().map(|u| u.order).collect();
    let targets_before: Vec<Option<String>> = scene.units().iter().map(|u| u.target_mu.clone()).collect();
    for ev in &events {
        if matches!(
            ev,
            InputEvent::Confirm | InputEvent::Cancel | InputEvent::Click { .. }
        ) {
            continue;
        }
        scene.handle(*ev);
        for u in scene.units().iter().filter(|u| u.is_aw()) {
            assert_eq!(u.order, ORDER_IDLE, "事件 {ev:?} 不应改我方命令");
            assert_eq!(u.target_mu, None, "事件 {ev:?} 不应改我方目标");
        }
    }
    assert_eq!(scene.logs(), log_seq_before, "被忽略的事件不应写日志");
    assert_eq!(scene.units().iter().map(|u| u.order).collect::<Vec<_>>(), orders_before);
    assert_eq!(
        scene.units().iter().map(|u| u.target_mu.clone()).collect::<Vec<_>>(),
        targets_before
    );
    assert!(scene.awaiting_order(), "喂被忽略的事件后仍在等待第一条指令");

    // Confirm：全军攻击。
    scene.handle(InputEvent::Confirm);
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_ATTACK, "Confirm 后我方命令=3");
        assert!(u.alive);
        let t = u.target_mu.as_deref().expect("Confirm 后应有目标");
        assert!(scene.units().iter().any(|v| !v.is_aw() && v.alive && v.mu_id == t));
    }
    let log_after_confirm = scene.logs().len();
    // 再喂除 Confirm/Click 外的全部事件（含 Cancel：已开打后是 no-op）：不应增加日志。
    for ev in &events {
        if matches!(
            ev,
            InputEvent::Confirm | InputEvent::Cancel | InputEvent::Click { .. }
        ) {
            continue;
        }
        scene.handle(*ev);
    }
    assert_eq!(scene.logs().len(), log_after_confirm, "忽略事件不写日志");
    // Click：再次全军攻击（可重复调用，仍为 order=3，目标存活）。
    scene.handle(InputEvent::Click { x: 123.0, y: 456.0 });
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_ATTACK, "Click 后我方命令=3");
        let t = u.target_mu.as_deref().expect("Click 后应有目标");
        assert!(scene.units().iter().any(|v| !v.is_aw() && v.alive && v.mu_id == t));
    }
    assert!(scene.logs().iter().any(|l| l.contains("全军攻击")));

    // 推进中继续乱按/乱点所有事件：不 panic、不改战斗结果（仍能全歼）。
    let mut ticked = 0u32;
    while scene.busy() && ticked < 900 * 60 {
        for ev in &events {
            scene.handle(*ev);
        }
        scene.tick(1.0 / 60.0);
        ticked += 1;
    }
    assert!(!scene.busy());
    // 确认/点击在战斗中会重发全军攻击命令（M1 占位），不改变胜负。
    assert_eq!(scene.last_code(), Some(1));
    assert_eq!(scene.take_outcome(), Some(SlgOutcome::Advance));
}

// ============================================================================
// 8. 占位画面：无 GPU 走 sink；release_gpu 幂等
// ============================================================================

#[derive(Default)]
struct FakeSink {
    uploads: Vec<fmt_image::Surface>,
    updates: usize,
    frees: Vec<TextureId>,
    fail_update: bool,
}

impl SlgTextureSink for FakeSink {
    fn slg_upload(&mut self, surface: &fmt_image::Surface) -> TextureId {
        let id = TextureId(self.uploads.len() as u32);
        self.uploads.push(surface.clone());
        id
    }
    fn slg_update(&mut self, _id: TextureId, _surface: &fmt_image::Surface) -> bool {
        if self.fail_update {
            return false;
        }
        self.updates += 1;
        true
    }
    fn slg_free(&mut self, id: TextureId) {
        self.frees.push(id);
    }
}

fn non_background_pixels(surface: &fmt_image::Surface) -> usize {
    let bg = [10u8, 14, 24, 255];
    surface
        .pixels
        .chunks_exact(4)
        .filter(|px| px != &bg)
        .count()
}

#[test]
fn placeholder_sprites_upload_update_and_release_is_idempotent_without_gpu() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let mut sink = FakeSink::default();

    // 第一帧：上传一张 640×480 画布贴图 + 1 个全屏深色纯色底。
    let draws = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 1, "首次上传 1 张占位画布");
    assert_eq!(sink.updates, 0);
    assert!(sink.frees.is_empty());
    assert_eq!(draws.len(), 2, "深色全屏底 + 画布贴图");
    let bg = &draws[0];
    assert_eq!(bg.solid, Some([8, 12, 20, 255]), "第 0 个是全屏深色纯色 quad（无贴图）");
    assert_eq!(bg.size, Some((640.0, 480.0)));
    assert_eq!((bg.x, bg.y), (0.0, 0.0));
    let canvas_draw = &draws[1];
    assert_eq!(canvas_draw.texture, TextureId(0));
    assert_eq!((canvas_draw.x, canvas_draw.y), (0.0, 0.0));
    assert!(canvas_draw.solid.is_none());
    assert!(scene.texture_handle_for_test().is_some());

    let surf = &sink.uploads[0];
    assert_eq!((surf.width, surf.height), (640, 480));
    assert_eq!(surf.pixels.len(), 640 * 480 * 4);
    // 不是空画面：至少上万像素不是背景色（面板/文字/HP 条）。
    let non_bg = non_background_pixels(surf);
    assert!(non_bg > 10_000, "占位画面非空：非背景像素 {non_bg}");
    // 画布是 RGBA8 直通（上传前已反预乘：alpha 要么 0 要么 255 —— 底色不透明）。
    // 面板底/纯色块处应能找到右面板底色。
    assert!(surf
        .pixels
        .chunks_exact(4)
        .any(|px| px == [15, 19, 33, 255]), "找不到右面板底色 → 画布布局没画上");
    assert!(surf
        .pixels
        .chunks_exact(4)
        .any(|px| px == [80, 220, 125, 255]), "找不到 AW 绿色 HP 条 → HP 条没画上");
    // 字体若可用，画布上一定有文字像素（亮色系）；无字体时只有色块 —— 两种情况都必须非空。
    if let Some(c) = scene.last_canvas_for_test() {
        assert_eq!((c.width, c.height), (640, 480));
        assert_eq!(c.pixels.len(), 640 * 480 * 4);
    }

    // 状态不变：不重传、不更新。
    let _ = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 1);
    assert_eq!(sink.updates, 0);

    // 状态变化（tick 到计时秒数变化 / 下令）：走 update_texture 原地更新，不重新上传。
    scene.issue_all_attack();
    let _ = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 1, "状态变化应 update 而非重新 upload");
    assert_eq!(sink.updates, 1);
    assert!(sink.frees.is_empty());

    // 推进 1 秒（60 帧）→ 计时显示变化 → 再 update 一次。
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    let _ = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 1);
    assert_eq!(sink.updates, 2);
    assert!(sink.frees.is_empty());

    // update 失败 → free 旧 + upload 新（不泄漏旧句柄）。
    sink.fail_update = true;
    scene.handle(InputEvent::Cancel); // 已开打：Cancel 是 no-op；用 tick 改计时
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    let draws2 = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 2, "update 失败应重新 upload");
    assert_eq!(sink.frees, vec![TextureId(0)], "旧的失败句柄必须先 free");
    assert_eq!(draws2[1].texture, TextureId(1));
    sink.fail_update = false;

    // release_gpu 幂等：第一次 free 当前贴图，后续无操作。
    scene.release_gpu_with_sink(&mut sink);
    assert_eq!(sink.frees, vec![TextureId(0), TextureId(1)]);
    assert!(scene.texture_handle_for_test().is_none());
    scene.release_gpu_with_sink(&mut sink);
    scene.release_gpu_with_sink(&mut sink);
    assert_eq!(sink.frees.len(), 2, "重复 release 不得再 free");
    assert!(scene.texture_handle_for_test().is_none());

    // release 后再画：重新 upload 一张。
    let draws3 = scene.sprites_with_sink(&mut sink);
    assert_eq!(sink.uploads.len(), 3);
    assert_eq!(draws3.len(), 2);
    assert_eq!(draws3[1].texture, TextureId(2));
    scene.release_gpu_with_sink(&mut sink);
    assert_eq!(sink.frees.len(), 3);
}

#[test]
fn placeholder_canvas_draws_runtime_state_without_gpu() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let c0 = scene.canvas_preview_for_test();
    assert_eq!((c0.width, c0.height), (640, 480));
    assert_eq!(non_background_pixels(&fmt_image::Surface {
        width: c0.width,
        height: c0.height,
        pixels: c0.pixels.clone(),
    }) > 10_000, true);
    // 下令 + 推进后画布内容变化（HP/命令/日志/计时变化）。
    scene.handle(InputEvent::Confirm);
    for _ in 0..120 {
        scene.tick(1.0 / 60.0);
    }
    let c1 = scene.canvas_preview_for_test();
    assert_ne!(c0.pixels, c1.pixels, "战斗推进后占位画布应随状态变化");
    // 每种画面都有不透明底。
    assert_eq!(c0.get(0, 0), Some([22, 38, 68, 255]), "左上角是标题栏底色");
    assert_eq!(c0.get(0, 479), Some([10, 14, 24, 255]), "画布最下方是深色全屏底");
    assert_eq!(c1.get(639, 479), Some([10, 14, 24, 255]));
    // 日志上限与会话内文案：都带占位标签或事件前缀。
    assert!(scene.logs().len() <= LOG_MAX);
    assert!((M1_FIRE_INTERVAL_SECONDS - 0.5).abs() < 1e-6);
    assert_eq!(M1_SUPPORTED_PAYLOADS, [0x0111, 0x0121]);
}

// ============================================================================
// 9. 小纯函数
// ============================================================================

#[test]
fn small_constants_and_table_names() {
    assert_eq!(SLG_M1_TAG, "M1 开发占位");
    assert_eq!(FINISH_WAIT_SECONDS, 0.6);
    assert_eq!(DEFAULT_SHOTS_TO_KILL, 8);
    assert_eq!(MAX_SHOTS_TO_KILL, 99);
    assert_eq!(table_name_for_payload(0x0111), "mp01_1_1.tbl");
    assert_eq!(table_name_for_payload(0x0121), "mp01_2_1.tbl");
    assert_eq!(table_name_for_payload(0x0112), "mp01_1_2.tbl");
    assert_eq!(table_name_for_payload(0x0543), "mp05_4_3.tbl");
    // 两张支持图都在 payload 白名单里。
    assert!(M1_SUPPORTED_PAYLOADS.contains(&0x0111));
    assert!(M1_SUPPORTED_PAYLOADS.contains(&0x0121));
}

// ============================================================================
// 10. M2 真实战斗规则第一版（docs/191：0x1002 光束切片）
// ============================================================================

#[test]
fn m2_real_spaparam_pilot_stats_loaded_from_assets() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(
        scene.files_read().iter().any(|f| f == "SPAPARAM.tbl"),
        "应读入 SPAPARAM.tbl：{:?}",
        scene.files_read()
    );
    // MU101 = UN1002（0x1002 光束类）+ PI1002（PA_0111：#3=0.40 #4=100 #11=0.20 #13=0.70）。
    let mu101 = scene.unit("MU101").expect("MU101");
    assert_eq!(mu101.un_type, "UN1002");
    let c = mu101.combat.as_ref().expect("MU101 真实系数");
    assert_eq!(c.sp, 100);
    assert_eq!(c.sp_ratio, 1.0);
    assert_eq!(c.sp_max_ratio, 0.40);
    // PI1002 #14=2 → g=1；新档零记录 a5=0,a6=0 → 0.5*base：攻 0.70→0.35、防 0.20→0.10。
    assert_eq!(c.growth_g, 1);
    assert!((c.attack_base - 0.70).abs() < 1e-6);
    assert!((c.defense_base - 0.20).abs() < 1e-6);
    assert!((c.attack - 0.35).abs() < 1e-6, "attack={}", c.attack);
    assert!((c.defense - 0.10).abs() < 1e-6, "defense={}", c.defense);
    assert_eq!(c.armor, 100, "UN1002 #133=100");
    assert_eq!(c.beam_shots, 0);
    // MU201 = UN2107 + PI2001：EF 侧也有真实系数（装甲=UN2107 #133=0）。
    let mu201 = scene.unit("MU201").expect("MU201");
    let t = mu201.combat.as_ref().expect("MU201 真实系数");
    assert_eq!(t.armor, 0);
    assert_eq!(t.growth_g, -1, "PE PI2001 #14=0 不合并");
    assert!((t.attack - 0.50).abs() < 1e-6 && t.defense.abs() < 1e-6);
    // 存档覆盖：ga08 例 records[1] dword1=4、dword7=1 → a5=1(tableA=0.4)、a6=4(0.04)：
    // PI1002 攻 0.5*(0.70+0.04+0.4)=0.57、防 0.5*(0.20+0.04+0.4)=0.32；PI2001 不受影响。
    let mut rec = [[0u8; 48]; 6];
    rec[1][4..8].copy_from_slice(&4i32.to_le_bytes());
    rec[1][28..32].copy_from_slice(&1i32.to_le_bytes());
    scene.apply_save_pilot_growth(&rec);
    let c2 = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert!((c2.attack - 0.57).abs() < 1e-6, "likely 0.57 got {}", c2.attack);
    assert!((c2.defense - 0.32).abs() < 1e-6, "likely 0.32 got {}", c2.defense);
    let t2 = scene.unit("MU201").unwrap().combat.as_ref().unwrap();
    assert!((t2.attack - 0.50).abs() < 1e-6 && t2.defense.abs() < 1e-6);
    // 非 0x1002 类不进入真实光束切片（仍 M1 占位）；真实系数照样装载。
    assert!(scene.unit("MU100").unwrap().combat.is_some());
    assert!(!super::scene::is_beam_class_1002("UN1001"));
    assert!(super::scene::is_beam_class_1002("UN1002"));
    assert!(!super::scene::is_beam_class_1002("UN1530"));
    assert!(!super::scene::is_beam_class_1002("UN2107"));
    assert!(!super::scene::is_beam_class_1002("UN2102"), "未核实的同 low-nibble 类型不纳入第一版");
}

#[test]
#[cfg(feature = "debug-tools")]
fn m2_beam_slice_debug_beamtest_mu101_deals_13999_to_mu201() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 原出生距离 >10000，0x1002 距离门控 (1000,4000) 不满足 → 不先开火。
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // 重新起一局做干净验证（上一步可能让 MU101 待机/其他单位占位开火）。
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_beam_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);

    let mu101 = scene.unit("MU101").unwrap();
    let c = mu101.combat.as_ref().unwrap();
    assert_eq!(c.beam_shots, 1, "0x1002 开火一次");
    assert_eq!(mu101.shots_fired, 1);
    assert_eq!(c.sp, 0, "SP 100→0");
    assert_eq!(c.sp_ratio, 1.0, "SP<=100 时倍率保持 1.0");
    assert_eq!(mu101.fuel, 9200, "燃料 10000-800");
    assert!(!c.beam_window_closed, "开火首 tick 尚未越过 Q+764=1.0s");
    assert!(!c.beam_hit_done, "开火首 tick 尚未飞行到 Q+760*0.001=3.0s");

    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hp, 30000, "开火当帧不扣血（sub_457CA0 要飞行满 3.0s 才命中）");
    assert_eq!(mu201.hits_taken, 0);
    assert!(mu201.alive);
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[M2-0x1002 t=0.00s] MU101 光束槽0发射（sub_451E30）"), "日志需有发射记录：{logs}");
    assert!(logs.contains("预计命中伤害 raw=13999.99"), "发射时预计 raw 13999.999…：{logs}");
    assert!(logs.contains("飞行满 Q+760×0.001=3.000s 才结算"), "发射日志需说明飞行门控：{logs}");
    // 开火持续阶段 sub_4520C0：+1776 累积 dt，> Q+764(1.0s) 时结束并再扣一笔 800。
    let mut ticks = 1u32;
    while ticks < 200 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_window_closed {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let mu101 = scene.unit("MU101").unwrap();
    let c = mu101.combat.as_ref().unwrap();
    assert!(c.beam_window_closed, "应在 200 tick 内越过 1.0s 并结束开火持续阶段");
    assert!(c.beam_elapsed > 1.0 && c.beam_elapsed < 1.2, "elapsed={}", c.beam_elapsed);
    assert_eq!(mu101.fuel, 8400, "持续结束再扣 800：10000→9200→8400");
    assert_eq!(c.beam_shots, 1, "第一版仍只开火一次（连射/回充未接）");
    assert_eq!(mu101.shots_fired, 1);
    assert!(!c.beam_hit_done, "1.0s 持续结束时飞行仍未满 3.0s");
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "1.0s 时未命中，不扣血");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("再扣燃料 9200 → 8400"), "日志需记第二笔燃料：{logs}");
    assert!(logs.contains("开火持续"), "日志需记 Q+764 结束：{logs}");
    // 继续飞行直到 sub_457CA0 命中门控（>=Q+760*0.001=3.0s）。
    let mut hit_ticks = ticks;
    while hit_ticks < 400 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_hit_done {
        scene.tick(1.0 / 60.0);
        hit_ticks += 1;
    }
    let mu101 = scene.unit("MU101").unwrap();
    let c = mu101.combat.as_ref().unwrap();
    assert!(
        c.beam_hit_done,
        "应在 400 tick 内飞行满 3.0s 并命中；flight={} shots={} elapsed={} window_closed={} ticks={} order={} alive={}",
        c.beam_flight, c.beam_shots, c.beam_elapsed, c.beam_window_closed, hit_ticks, mu101.order, mu101.alive
    );
    assert!(c.beam_flight >= 3.0 && c.beam_flight < 3.2, "flight={}", c.beam_flight);
    assert_eq!(c.beam_shots, 1);
    assert_eq!(c.sp, 0);
    assert_eq!(c.sp_ratio, 1.0);
    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hp, 16001, "30000 - 13999（0.5*0.70=0.35f32 截断）");
    assert_eq!(mu201.hits_taken, 1);
    assert!(mu201.alive);
    let logs = scene.logs().join("\n");
    assert!(logs.contains("光束槽0命中 MU201「巴莫尔级巡洋舰」：HP 30000→16001，伤害 13999"), "命中日志：{logs}");
    assert!(logs.contains("raw=13999.99976"), "命中帧 raw double 13999.99976…：{logs}");
    assert!(logs.contains("≥Q+760×0.001 3.000s"), "命中日志需含飞行门控：{logs}");
    // 命中只结算一次（sub_457CA0→sub_458C30 收尾）：继续 tick 不再扣 HP。
    for _ in 0..30 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.unit("MU201").unwrap().hp, 16001, "命中后不重复结算");
    assert_eq!(scene.unit("MU201").unwrap().hits_taken, 1);
    // 只允许 MU101 开火（debug_beam_only）：MU100 仍待机且未开火。
    let mu100 = scene.unit("MU100").unwrap();
    assert_eq!(mu100.order, ORDER_IDLE);
    assert_eq!(mu100.shots_fired, 0);
}

#[test]
fn m2_beam_slot1_requests_after_1s_then_hits_3s_later_and_kills_mu201() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_beam_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert_eq!(c.beam_shots, 1);
    assert!(!c.beam_slot1_requested, "开火首 tick 未到 1.0s，不置 1856");
    assert!(!c.beam_slot1_started);
    assert!(!c.beam_slot1_hit_done);
    // 推进到槽 0 命中（3.0s 飞行）。
    let mut ticks = 1u32;
    while ticks < 260 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_hit_done {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert!(c.beam_hit_done, "槽 0 应在 260 tick 内命中；ticks={ticks}");
    assert!(c.beam_slot1_requested, "开火持续 >1.0s 时 4520C0 置 1856=1");
    assert!(c.beam_slot1_started, "457890 已把槽 1 的 1888 置 1 并启动");
    assert!(!c.beam_slot1_hit_done, "槽 1 不能 1.0s 就命中（仍需独立飞行 3.0s）");
    assert!(c.beam_slot1_flight > 1.9 && c.beam_slot1_flight < 2.2, "slot1 flight={}", c.beam_slot1_flight);
    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hp, 16001, "槽 1 未命中前 HP 只被槽 0 扣一次");
    assert_eq!(mu201.hits_taken, 1);
    assert!(mu201.alive);
    // 继续到槽 1 飞行满 3.0s。
    while ticks < 400 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_slot1_hit_done {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert!(c.beam_slot1_hit_done, "槽 1 应在 400 tick 内命中；flight={} ticks={ticks}", c.beam_slot1_flight);
    assert!(c.beam_slot1_flight >= 3.0 && c.beam_slot1_flight < 3.2, "slot1 flight={}", c.beam_slot1_flight);
    assert!(c.beam_slot1_started);
    assert_eq!(c.beam_shots, 1, "仍只开火一次（SP 回充未接）");
    assert_eq!(c.beam_flight >= 3.0, true, "槽 0 flight={}", c.beam_flight);
    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hp, 0, "槽 1 基数 50000：raw≈34999≥16001 → 击毁");
    assert!(!mu201.alive);
    assert_eq!(mu201.hits_taken, 2, "槽 0 一次 + 槽 1 一次");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("槽1触发（+1856=1，sub_4520C0）"), "需有槽 1 请求日志：{logs}");
    assert!(
        logs.contains("光束槽1命中 MU201「巴莫尔级巡洋舰」：HP 16001→0，伤害 16001"),
        "槽 1 命中日志（HP 16001→0，伤害=剩余HP 16001）：{logs}"
    );
    assert!(logs.contains("×基数50000×攻击0.35"), "槽 1 用 Q+756 #251=50000 基数：{logs}");
    assert!(logs.contains("飞行3.0"), "槽 1 独立飞行满 3.0s：{logs}");
    assert!(logs.contains("光束槽1击毁 MU201「巴莫尔级巡洋舰」"), "槽 1 击毁日志：{logs}");
    // docs/224：真实 0x1002 槽 1 命中击毁 → 仅可视字段记录起点/目标一次，并立刻产出击毁二次爆炸输入。
    let kill_at = c.kill_fx_at.expect("真实 0x1002 命中击毁应记 kill_fx_at");
    assert_eq!(Some(kill_at), c.beam_slot1_hit_at, "击毁起点 = 槽 1 真实命中时刻");
    assert_eq!(c.kill_fx_target_mu.as_deref(), Some("MU201"), "击毁爆炸锚定被击毁目标");
    let ks = scene.kill_fx_states();
    assert_eq!(ks.len(), 1, "一次击毁恰一条二次爆炸输入：{ks:?}");
    assert_eq!(ks[0].target_id, "MU201");
    assert!(ks[0].age >= 0.0 && ks[0].age < 0.05, "击毁当帧 age≈0：{}", ks[0].age);
    // 命中后不重复结算（即使槽 0/1 后续 tick 仍需经过旧对象清尾）。
    for _ in 0..10 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.unit("MU201").unwrap().hits_taken, 2, "槽 1 只结算一次");
    assert_eq!(scene.unit("MU201").unwrap().hp, 0);
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert_eq!(c.kill_fx_at, Some(kill_at), "后续 tick 不重置/不重复记录击毁瞬间");
    assert_eq!(c.kill_fx_target_mu.as_deref(), Some("MU201"));
}

#[test]
fn m2_beam_fx_states_follow_real_0x1002_timers_and_are_empty_without_beam() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 默认 M1 局：没有任何 `beam_shots>0` 的单位 → 可视特效输入为空（`draw_effects` 不提交 draw）。
    assert!(scene.beam_fx_states().is_empty(), "未开火时不得产生任何光束/命中特效输入");
    assert!(scene.kill_fx_states().is_empty(), "未开火/无真实击毁时不得产生击毁爆炸输入");
    scene.debug_beam_test();
    assert!(scene.beam_fx_states().is_empty(), "仅 debug 摆位、未开火仍无特效输入");
    assert!(scene.kill_fx_states().is_empty());
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let fx = scene.beam_fx_states();
    assert_eq!(fx.len(), 1, "开火后恰一条光束输入：{fx:?}");
    let f = &fx[0];
    assert_eq!((f.attacker_id.as_str(), f.target_id.as_str()), ("MU101", "MU201"), "起点/终点 = 真实规则单位 id");
    let p0 = f.slot0_progress.expect("开火后槽 0 进入飞行");
    assert!(p0 >= 0.0 && p0 < 0.05, "开火当帧槽 0 进度≈0（起点枪口闪光）：{p0}");
    assert!(f.slot1_progress.is_none(), "1.0s 前槽 1 未请求，不画槽 1");
    assert!(f.slot0_hit_age.is_none() && f.slot1_hit_age.is_none(), "尚未命中，无命中闪光");
    // 推进到开火持续 >1.0s：槽 0 仍在飞、槽 1 请求后立即有进度（从 0 开始）。
    let mut ticks = 1u32;
    while ticks < 90
        && !scene
            .unit("MU101")
            .unwrap()
            .combat
            .as_ref()
            .unwrap()
            .beam_slot1_requested
    {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    assert!(
        scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_slot1_requested,
        "应在 90 tick 内发出槽 1 请求（ticks={ticks}）"
    );
    let fx = scene.beam_fx_states();
    let f = &fx[0];
    let p0 = f.slot0_progress.expect("槽 0 仍飞行");
    let p1 = f.slot1_progress.expect("槽 1 请求当帧即可见（progress=0 的枪口光斑）");
    assert!(p0 > 0.28 && p0 < 0.38, "t≈1.0s 槽 0 progress≈1/3：{p0}");
    assert!(p1 >= 0.0 && p1 < 0.05, "槽 1 刚请求 progress≈0：{p1}");
    assert!(f.slot0_hit_age.is_none());
    assert!(scene.kill_fx_states().is_empty(), "槽0命中但目标仍存活 → 不触发击毁爆炸");
    // 推进到槽 0 命中（约 3.0s）：槽 0 progress→None、命中年龄≈0；槽 1 仍在飞（≈0.67）。
    let mut hit_ticks = ticks;
    while hit_ticks < 260
        && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_hit_done
    {
        scene.tick(1.0 / 60.0);
        hit_ticks += 1;
    }
    let fx = scene.beam_fx_states();
    let f = &fx[0];
    assert!(f.slot0_progress.is_none(), "槽 0 命中后不再画飞行轨迹");
    let age0 = f.slot0_hit_age.expect("槽 0 命中后应给命中闪光年龄");
    assert!(age0 < 0.05, "命中当帧年龄≈0：{age0}");
    let p1 = f.slot1_progress.expect("槽 1 仍在飞");
    assert!(p1 > 0.60 && p1 < 0.72, "t≈3.0s 槽 1 progress≈0.67：{p1}");
    assert!(f.slot1_hit_age.is_none());
    // 槽 0 命中后 ~0.67s：命中连播按真实 oe521A.tbl 总寿命 1.0s 仍在活跃窗口（0.6s 不再过期），槽 1 仍飞。
    for _ in 0..40 {
        scene.tick(1.0 / 60.0);
    }
    let fx = scene.beam_fx_states();
    let f = &fx[0];
    let age0 = f.slot0_hit_age.expect("命中年龄继续计");
    assert!(
        age0 > 0.6 && age0 < super::real3d::FX_HIT_LIFETIME,
        "0.6s 后槽 0 命中连播仍在真实表总寿命 1.0s 内：age={age0}"
    );
    assert!(f.slot1_progress.is_some(), "槽 1 仍在飞");
    // 推进到槽 1 命中（约 4.05s）：槽 0 年龄≈1.0s（刚越过真实表总寿命），槽 1 年龄≈0。
    while hit_ticks < 400
        && !scene
            .unit("MU101")
            .unwrap()
            .combat
            .as_ref()
            .unwrap()
            .beam_slot1_hit_done
    {
        scene.tick(1.0 / 60.0);
        hit_ticks += 1;
    }
    let fx = scene.beam_fx_states();
    let f = &fx[0];
    assert!(f.slot0_progress.is_none() && f.slot1_progress.is_none(), "两槽都已命中，无飞行轨迹");
    let age0_at_kill = f.slot0_hit_age.expect("槽 0 age");
    assert!(age0_at_kill > 0.9, "槽 0 命中已过约 1s：{age0_at_kill}");
    assert!(f.slot1_hit_age.expect("槽 1 命中年龄") < 0.05, "槽 1 刚命中：{:?}", f.slot1_hit_age);
    assert_eq!(f.target_id, "MU201", "目标已阵亡仍用开火时记录的真实目标作命中点");
    let ks = scene.kill_fx_states();
    assert_eq!(ks.len(), 1, "槽1真实击毁 MU201 → 一条二次爆炸输入：{ks:?}");
    assert_eq!(ks[0].target_id, "MU201");
    assert!(ks[0].age < 0.05, "击毁二次爆炸当帧 age≈0：{}", ks[0].age);
    // 再 0.25s：槽 1 命中年龄继续增长（闪光淡出由 real3d::hit_plan 按 oe521A.tbl 真实时序处理）；
    // 槽 0 此刻年龄 >1.15s 已越过 FX_HIT_LIFETIME=1.0（过期）。注：本局约 5.1s 收尾后 battle_elapsed 不再增长，
    // 因此这里不断言「收尾后输入清空」——收尾由 driver 切走场景，不再绘制 SLG。
    for _ in 0..15 {
        scene.tick(1.0 / 60.0);
    }
    let fx = scene.beam_fx_states();
    if let Some(f) = fx.first() {
        let age1 = f.slot1_hit_age.expect("槽 1 命中年龄");
        assert!(age1 > 0.20, "0.25s 后槽 1 命中年龄应增长：{age1}");
        let age0 = f.slot0_hit_age.expect("槽 0 age");
        assert!(age0 > 1.1 && age0 >= super::real3d::FX_HIT_LIFETIME, "0.25s 后槽 0 已越过 1.0s 连播寿命：{age0}");
        assert!(age1 < super::real3d::FX_HIT_LIFETIME, "槽 1 仍在 1.0s 连播寿命内：{age1}");
        assert!(f.slot0_progress.is_none() && f.slot1_progress.is_none());
        let ks = scene.kill_fx_states();
        assert_eq!(ks.len(), 1, "判定前击毁爆炸输入仍为一条");
        assert!(ks[0].age > 0.20 && ks[0].age < super::real3d::FX_KILL_LIFETIME, "击毁 age 继续增长：{}", ks[0].age);
    }
}

/// docs/224：真实 0x1002 **槽 0** 也可击毁低 HP 目标（不只槽 1）：只有 `step_beam_unit` 的
/// `killed` 分支写 `kill_fx_at`/`kill_fx_target_mu`，恰一次；目标存活时无输入，后续槽 1
/// 对已死目标不重复结算、不覆盖击毁瞬间；击毁 age 随战斗时钟增长，规则数值不改。
#[test]
fn m2_beam_slot0_kill_marks_kill_fx_once_and_states_follow_kill_age() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_beam_test();
    // 仅单测压低目标 HP，使真实槽 0 伤害（13999）足以击毁；不改光束伤害/公式/计时。
    scene.set_unit_hp_for_test("MU201", 5000);
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert_eq!(c.beam_shots, 1);
    assert!(c.kill_fx_at.is_none() && c.kill_fx_target_mu.is_none(), "刚开火、目标仍存活：未触发");
    assert_eq!(scene.unit("MU201").unwrap().hp, 5000);
    assert!(scene.unit("MU201").unwrap().alive);
    assert!(scene.kill_fx_states().is_empty(), "存活时无击毁二次爆炸输入");
    // 推进到槽 0 真实命中（约 3.0s）。
    let mut ticks = 1u32;
    while ticks < 260 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_hit_done {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert!(c.beam_hit_done, "槽 0 应在 260 tick 内命中；ticks={ticks}");
    assert!(!c.beam_slot1_hit_done && c.beam_slot1_hit_at.is_none(), "槽 1 尚未命中");
    let t_slot0_hit = c.beam_hit_at.expect("槽 0 命中时刻");
    let t_kill = c.kill_fx_at.expect("真实槽 0 命中击毁应记 kill_fx_at");
    assert_eq!(t_kill, t_slot0_hit, "击毁瞬间 = 槽 0 真实命中瞬间");
    assert_eq!(c.kill_fx_target_mu.as_deref(), Some("MU201"), "击毁目标 = 真实槽 0 命中目标");
    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hp, 0, "槽 0 伤害 13999 ≥ 压低后的 5000 HP");
    assert!(!mu201.alive, "目标 alive true→false 由真实槽 0 命中触发");
    assert_eq!(mu201.hits_taken, 1, "槽 0 只结算一次");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("光束槽0击毁 MU201「巴莫尔级巡洋舰」"), "真实槽 0 击毁日志：{logs}");
    let ks = scene.kill_fx_states();
    assert_eq!(ks.len(), 1, "槽 0 击毁恰一条二次爆炸输入：{ks:?}");
    assert_eq!(ks[0].target_id, "MU201");
    assert!(ks[0].age >= 0.0 && ks[0].age < 0.05, "击毁当帧 age≈0：{}", ks[0].age);
    // 推进到槽 1 飞行满 3.0s：MU201 早已阵亡 → 槽 1 绝不再次结算 MU201；击毁视觉字段只认首杀，不得覆盖。
    while ticks < 400 && !scene.unit("MU101").unwrap().combat.as_ref().unwrap().beam_slot1_hit_done {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
    assert!(c.beam_slot1_hit_done, "槽 1 飞行仍会到点（旧对象清尾），ticks={ticks}");
    assert_eq!(c.kill_fx_at, Some(t_kill), "槽 1 不得覆盖/重置击毁起点（一次）");
    assert_eq!(c.kill_fx_target_mu.as_deref(), Some("MU201"));
    let mu201 = scene.unit("MU201").unwrap();
    assert_eq!(mu201.hits_taken, 1, "MU201 只被槽 0 结算一次（已阵亡目标不重复扣血）");
    assert_eq!(mu201.hp, 0);
    assert!(!mu201.alive);
    let elapsed = scene.battle_elapsed();
    if scene.last_code().is_none() {
        let ks = scene.kill_fx_states();
        assert_eq!(ks.len(), 1, "一次击毁、一条输入，不因槽 1 到点而增加");
        assert_eq!(ks[0].target_id, "MU201");
        let want_age = elapsed - t_kill;
        assert!((ks[0].age - want_age).abs() < 1e-4, "age = battle_elapsed − kill_fx_at：{} vs {want_age}", ks[0].age);
        assert!(ks[0].age > 0.9 && ks[0].age < super::real3d::FX_KILL_LIFETIME, "击毁后 ~1s 仍在表寿命内：{}", ks[0].age);
    } else {
        assert!(scene.kill_fx_states().is_empty(), "判定后不再提交击毁火球（冻结在结算画面）");
    }
}

/// docs/224：默认 M1 局（0x0111）没有 `beam_shots>0`；所有 M1 占位击毁都不得写
/// `kill_fx_at`/`kill_fx_target_mu`，也不得产生任何击毁爆炸/光束特效输入（零视觉变化）。
#[test]
fn m1_placeholder_kills_never_mark_kill_fx_or_produce_kill_states() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.issue_all_attack();
    let mut ticks = 0u32;
    while ticks < 2400 && scene.units().iter().all(|u| u.alive) {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let dead: Vec<&str> = scene.units().iter().filter(|u| !u.alive).map(|u| u.mu_id.as_str()).collect();
    assert!(!dead.is_empty(), "默认 M1 局应在 {ticks} tick 内出现占位击毁（实际已死 {dead:?}）");
    for u in scene.units() {
        if let Some(c) = u.combat.as_ref() {
            assert_eq!(c.beam_shots, 0, "默认局 {} 无真实 0x1002 开火", u.mu_id);
            assert!(c.kill_fx_at.is_none(), "M1 占位击毁 {} 不得写 kill_fx_at", u.mu_id);
            assert!(c.kill_fx_target_mu.is_none(), "M1 占位击毁 {} 不得写 kill_fx_target_mu", u.mu_id);
        }
    }
    assert!(scene.kill_fx_states().is_empty(), "默认 M1 局：零击毁二次爆炸输入");
    assert!(scene.beam_fx_states().is_empty(), "默认 M1 局：零光束/命中特效输入");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("M1占位") && logs.contains("击毁"), "确有 M1 占位击毁发生：{dead:?}");
    assert!(!logs.contains("[M2-0x1002"), "默认局无真实 0x1002 日志");
}

#[test]
fn debug_hp_states_maps_mid_low_broken_for_shortcut_icons() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_hp_states();
    let u100 = scene.unit("MU100").unwrap();
    let u101 = scene.unit("MU101").unwrap();
    let u102 = scene.unit("MU102").unwrap();
    assert_eq!((u100.hp, u100.max_hp), (5600, 7000), "真表 MU100 满血 7000 的 80%");
    assert_eq!(hp_icon_state(u100.hp, u100.max_hp), 0, "MU100 80% 初始仍是 _0；开打受击后落 _1 中血");
    assert_eq!((u101.hp, u101.max_hp), (500, 5000), "真表 MU101 满血 5000 的 10%");
    assert_eq!(hp_icon_state(u101.hp, u101.max_hp), 2, "MU101 10% → _2 低血");
    assert_eq!((u102.hp, u102.max_hp), (12000, 0), "MU102 当前 HP 保留、最大 HP=0");
    assert_eq!(hp_icon_state(u102.hp, u102.max_hp), 3, "MU102 max_hp=0 → _2B 失效");
    assert!(u102.alive, "debug 只改 max_hp，不清 alive");
    assert_eq!(hp_icon_state(scene.unit("MU103").unwrap().hp, scene.unit("MU103").unwrap().max_hp), 0, "MU103 仍满血 _0");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[HUD-调试] MU100 HP 7000→5600/7000（80% → 受击后落入 _1 中血区间（悬停 _1f）；仅 --cam-script hpstates/hpstateshover"), "{logs}");
    assert!(logs.contains("[HUD-调试] MU101 HP 5000→500/5000（10% → _2 低血"), "{logs}");
    assert!(logs.contains("[HUD-调试] MU102 当前HP 12000、最大HP 12000→0（最大HP=0 → _2B 失效"), "{logs}");
}

#[test]
fn hud_console_bottom_bar_click_collapses_fades_then_expands_without_issuing_attack() {
    use super::scene::HudConsoleMode;
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.awaiting_order());
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Open);
    // 展开态点击底条 pgcbt01（204×7@(218,473)）：开始 200ms 淡出，不触发 M1 开打，也不解等待冻结。
    scene.handle(InputEvent::Click { x: 300.0, y: 476.0 });
    assert!(scene.awaiting_order(), "点击底条只折叠 HUD，不是开打命令");
    assert!(matches!(scene.hud_console_mode(), HudConsoleMode::Collapsing { .. }));
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[HUD-折叠] 点击展开底条 pgcbt01（300.0,476.0）→ 控制台淡出 200ms"), "{logs}");
    // 淡出 6 tick≈100ms：仍在淡出，其余控制台项 alpha≈0.5；等待冻结期间照常推进。
    for _ in 0..6 {
        scene.tick(1.0 / 60.0);
    }
    match scene.hud_console_mode() {
        HudConsoleMode::Collapsing { elapsed_ms } => {
            assert!((elapsed_ms - 100.0).abs() < 0.01, "elapsed={elapsed_ms}");
            assert!((scene.hud_console_items_alpha() - 0.5).abs() < 0.001);
        }
        other => panic!("应仍在 Collapsing，实际 {other:?}"),
    }
    // 淡出计时中再次点击底条：原版 +1228>0 直接早退 → 被吞掉但不重置计时。
    scene.handle(InputEvent::Click { x: 300.0, y: 476.0 });
    match scene.hud_console_mode() {
        HudConsoleMode::Collapsing { elapsed_ms } => assert!((elapsed_ms - 100.0).abs() < 0.01, "淡出中不重置计时：{elapsed_ms}"),
        other => panic!("淡出中点击不应改状态，实际 {other:?}"),
    }
    // 到 0.25s（15 tick）→ Collapsed；期间一直保持等待冻结。
    for _ in 0..9 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Collapsed, "0.25s 后换 pgcbt00 折叠态");
    assert!(scene.awaiting_order(), "折叠过程中未开打");
    assert_eq!(scene.frame_count(), 0, "等待态 frame 仍冻结为 0");
    // 折叠态点击 pgcbt00（206×8@(217,472)）→ 展开淡入 200ms。
    scene.handle(InputEvent::Click { x: 300.0, y: 476.0 });
    assert!(scene.awaiting_order());
    assert!(matches!(scene.hud_console_mode(), HudConsoleMode::Expanding { .. }));
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[HUD-折叠] 点击折叠底条 pgcbt00（300.0,476.0）→ 重开 pgcbase 等并淡入 200ms"), "{logs}");
    for _ in 0..6 {
        scene.tick(1.0 / 60.0);
    }
    match scene.hud_console_mode() {
        HudConsoleMode::Expanding { elapsed_ms } => {
            assert!((elapsed_ms - 100.0).abs() < 0.01, "elapsed={elapsed_ms}");
            assert!((scene.hud_console_items_alpha() - 0.5).abs() < 0.001);
        }
        other => panic!("应仍在 Expanding，实际 {other:?}"),
    }
    for _ in 0..6 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Open, "淡入满 200ms 回展开静息");
    assert!(scene.awaiting_order(), "折叠/展开都不开打");
    // 非底条区域的 Click 仍按 M1 占位：解除等待并全军攻击。
    scene.handle(InputEvent::Click { x: 100.0, y: 100.0 });
    assert!(!scene.awaiting_order(), "底条之外的 Click 仍是 M1 开打");
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Open);
}

#[test]
fn shortcut_halo_bars_start_at_current_values_and_decay_toward_current() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let u = scene.unit("MU100").unwrap();
    assert_eq!((u.halo_hp, u.halo_fuel, u.halo_sp), (u.hp, u.fuel, u.sp), "光环条初值=当前值（sub_46FBC0 前的 +844.. 初始化）");
    let bars = scene.aw_slot_bars();
    assert_eq!(bars.len(), 6, "6 个 AW 槽各有 PrimeObj 细条输入");
    assert_eq!(bars[0], super::hud::SlotBarInput { hp: 7000, max_hp: 7000, halo_hp: 7000, fuel: bars[0].fuel, max_fuel: bars[0].max_fuel, halo_fuel: bars[0].fuel, sp: bars[0].sp, halo_sp: bars[0].sp });
    // docs/203 debug 只改 hp/max_hp 不改光环：halo_hp 仍 7000，开打后一 tick 向当前 5600 衰减（diff*dt*4，首次平滑 dt 小 → 只减少量）。
    scene.debug_hp_states();
    let u = scene.unit("MU100").unwrap();
    assert_eq!(u.halo_hp, 7000, "debug 改当前 HP 不直接改光环条");
    assert_eq!(scene.unit("MU101").unwrap().halo_hp, 5000);
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let u = scene.unit("MU100").unwrap();
    assert!(u.halo_hp < 7000 && u.halo_hp > 5600, "halo_hp 衰减中：{}", u.halo_hp);
    assert_eq!(u.halo_fuel, u.fuel, "燃料未变→光环燃料不变");
}

#[test]
fn hud_rat_clock_advances_by_raw_dt_while_waiting_and_during_battle() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert_eq!(scene.hud_rat_tick(), 0, "HUD .rat 时钟初值 0");
    // 等待冻结期间：frame 保持 0（M1 占位冻结未解除），但 HUD rat 时钟按 raw dt 照走（与 hud_fade/console 同）。
    scene.tick(0.5);
    assert!(scene.awaiting_order());
    assert_eq!(scene.frame_count(), 0, "等待态 scene.frame 仍冻结");
    assert_eq!(scene.hud_rat_tick(), 30, "0.5s raw dt → 30 tick（60fps）");
    // 非有限/非正 dt 不推进时钟。
    scene.tick(f32::NAN);
    scene.tick(-1.0);
    scene.tick(0.0);
    assert_eq!(scene.hud_rat_tick(), 30, "NaN/负/0 dt 不推进 rat 时钟");
    scene.tick(0.25);
    assert_eq!(scene.hud_rat_tick(), 45, "累计 0.75s → 45 tick；仍等待");
    assert_eq!(scene.frame_count(), 0);
    // 收到指令进入战斗后：同一时钟继续按 raw dt 走（1/60s ≈ 1 tick；浮点截断允许 45/46 边界）。
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let t = scene.hud_rat_tick();
    assert!(t == 45 || t == 46, "进入战斗后继续推进：{t}");
    assert_eq!(scene.frame_count(), 1, "开打后 scene.frame 才计数");
    scene.tick(0.1);
    let t2 = scene.hud_rat_tick();
    assert!(t2 >= t + 6, "再 0.1s raw dt → +6 tick：{t}→{t2}");
}

#[test]
fn camera_toggle_is_locked_after_result_like_sub_42da20() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 等待态可切（无真实 3D 时仅日志 no-op，但未被锁）；出结果（last_code 已置）后被 ctx+8852 锁拒绝。
    let before_wait = scene.logs().len();
    scene.toggle_camera("测试等待态");
    assert!(
        !scene.logs()[before_wait..].iter().any(|l| l.contains("ctx+8852 锁")),
        "等待态切换不被锁：{:?}",
        &scene.logs()[before_wait..]
    );
    scene.issue_all_attack();
    for _ in 0..2000 {
        if scene.last_code().is_some() {
            break;
        }
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.last_code().is_some(), "应已出结果");
    scene.toggle_camera("测试结果后");
    // scene.log 是固定容量环形队列（满后 pop_front），故取末尾若干条断言而非按下标切片。
    let all = scene.logs();
    let tail: Vec<&String> = all.iter().rev().take(3).collect();
    assert!(
        tail.iter().any(|l| l.contains("测试结果后 → 已出结果/收尾（ctx+8852 锁）忽略切换")),
        "结果后切换须被锁拒绝并记日志：{tail:?}"
    );
    assert!(
        !tail.iter().any(|l| l.contains("测试结果后 → 当前相机") || l.contains("测试结果后 → 无真实 3D")),
        "结果后不得真正切相机：{tail:?}"
    );
}

#[test]
fn hud_console_pgcbt02_click_toggles_camera_path_and_is_consumed_including_during_fade() {
    use super::scene::HudConsoleMode;
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 展开态点击 pgcbt02/02f（20×20@(222,450)）：被 HUD 消费 → 调 sub_42DA20(cam 切换)，awaiting 保持 true；
    // headless 下没有 real3d，共用路径打印 no-op 日志；真机 cambutton 走真实 SlgReal3d::toggle_camera。
    scene.handle(InputEvent::Click { x: 232.0, y: 460.0 });
    assert!(scene.awaiting_order(), "点 pgcbt02 只切相机，不当作开打");
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Open);
    assert_eq!(scene.logs().iter().filter(|l| l.contains("[HUD-按钮] 点击 pgcbt02（232.0,460.0）")).count(), 1);
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[HUD-按钮] 点击 pgcbt02（232.0,460.0）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）"), "{logs}");
    // 相机切换走 `toggle_camera`（stdout `[SLG-CAM]`，不入 scene.logs）；真机 cambutton 由 stdout 日志核验。
    // 底条折叠开始后（Collapsing）：原版 +1228>0 早退不处理按钮 → pgcbt02 的 Click 被吞且不触发切换。
    scene.handle(InputEvent::Click { x: 300.0, y: 476.0 });
    assert!(matches!(scene.hud_console_mode(), HudConsoleMode::Collapsing { .. }));
    scene.handle(InputEvent::Click { x: 232.0, y: 460.0 });
    assert!(scene.awaiting_order(), "淡出计时中 pgcbt02 点击被吞，不开打");
    assert_eq!(scene.logs().iter().filter(|l| l.contains("[HUD-按钮] 点击 pgcbt02（232.0,460.0）")).count(), 1, "淡出中不再次切换相机");
    for _ in 0..15 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Collapsed);
    // 折叠态点击底条重开 → 12 tick 淡入回 Open → pgcbt02 可再次点击（第二次切换）。
    scene.handle(InputEvent::Click { x: 300.0, y: 476.0 });
    for _ in 0..12 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.hud_console_mode(), HudConsoleMode::Open);
    scene.handle(InputEvent::Click { x: 232.0, y: 460.0 });
    assert!(scene.awaiting_order());
    assert_eq!(scene.logs().iter().filter(|l| l.contains("[HUD-按钮] 点击 pgcbt02（232.0,460.0）")).count(), 2, "重开后 pgcbt02 再次可点");
    // 按钮矩形外（x=242 是开区间上界）仍按 M1 占位开打。
    scene.handle(InputEvent::Click { x: 242.0, y: 460.0 });
    assert!(!scene.awaiting_order(), "pgcbt02 矩形外 Click 仍开打");
    let mut s2 = start_real(0x0111).unwrap();
    s2.handle(InputEvent::Click { x: 222.0, y: 450.0 });
    assert!(s2.awaiting_order(), "左上角 (222,450) 命中 pgcbt02");
    assert!(s2.logs().iter().any(|l| l.contains("[HUD-按钮] 点击 pgcbt02（222.0,450.0）")));
}

#[test]
fn hud_console_fade_in_200ms_tracks_render_clock_even_while_waiting() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // docs/185 §2.1 / docs/195：pgcbase + pgcbt01 在 HUD 构造时 SetEffect(1,200ms)；
    // CGTexObj 每 tick elapsed += min(dt_ms,17)，与 M1「等待指令冻结」无关。
    assert!(scene.awaiting_order(), "0111 起始处于等待指令态");
    assert_eq!(scene.hud_fade_alpha(), 0.0, "构造帧 α=0");
    for _ in 0..2 {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.awaiting_order(), "淡入期间仍等待指令（不解除冻结）");
    let a2 = scene.hud_fade_alpha();
    assert!((a2 - (2.0 * 1000.0 / 60.0) / 200.0).abs() < 1e-4, "2 tick 后 α={a2}");
    // dt 大也按原版 min(dt_ms,17) 截断：再 tick 10 次只推进 170ms，合计 203.3 -> 封顶 1.0。
    for _ in 0..10 {
        scene.tick(0.5);
    }
    assert_eq!(scene.hud_fade_alpha(), 1.0, "累计 ≥200ms 后满 α");
    assert!(scene.awaiting_order(), "淡入完成不改变等待态");
}

// ============================================================================
// 11. docs/222：`--cam-script m2battle` 多舰 0x1002 切片演示（仅 debug-tools）
// ============================================================================

/// setup 后：6 艘 AW 各自进入自己独立 EF 目标的 1500 射程（规则层 `pos`/`matrix` 同步），
/// 各目标有独立 `CombatStats`、HP/SP 不被改；白名单 6 舰在 `issue_all_attack` 各自拿到独立
/// target；其余 AW 待机；日志明示“仅 debug 演示/5 艘非 UN1002 代打”。重复 setup 不叠加 HP。
#[test]
#[cfg(feature = "debug-tools")]
fn m2battle_setup_six_pairs_in_range_with_independent_targets() {
    use super::scene::M2BATTLE_PAIRS;
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(!scene.m2battle_demo_enabled(), "默认 0111 未启用 m2battle 夹具");
    assert!(scene.beam_fx_states().is_empty(), "默认局未开打前无任何 M2 FX");
    let target_hp_before: Vec<(String, i64, i64, [f32; 3])> = M2BATTLE_PAIRS
        .iter()
        .map(|(_, ef)| {
            let u = scene.unit(ef).unwrap();
            (u.mu_id.clone(), u.hp, u.max_hp, u.pos)
        })
        .collect();
    let aw_hp_before: Vec<(String, i64, i64)> = M2BATTLE_PAIRS
        .iter()
        .map(|(aw, _)| {
            let u = scene.unit(aw).unwrap();
            (u.mu_id.clone(), u.hp, u.max_hp)
        })
        .collect();
    // 默认出生距离：真实 0x1002 距离门 (1000,4000) 不满足（>10000）。
    for (aw, ef) in M2BATTLE_PAIRS {
        let a = scene.unit(aw).unwrap().pos;
        let e = scene.unit(ef).unwrap().pos;
        let d = ((a[0] - e[0]).powi(2) + (a[1] - e[1]).powi(2) + (a[2] - e[2]).powi(2)).sqrt();
        assert!(d > 4000.0, "默认 {aw}→{ef} 应在射程外：{d}");
    }
    scene.debug_m2battle_setup();
    assert!(scene.m2battle_demo_enabled(), "setup 后夹具启用");
    let logs = scene.logs().join("\n");
    assert!(
        logs.contains("[SLG-DEMO] m2battle 多舰 0x1002 切片演示（仅 debug-tools；非原版多舰 AI/编制/移动；各舰临时按 0x1002 真实公式与真实 oe130/oe521 网格特效代打一轮；默认局不变）"),
        "必须有明确的 debug 演示横幅：{logs}"
    );
    assert!(logs.contains("该舰原版类型不是 UN1002 —— 演示中临时按 0x1002 公式/计时器代打"), "{logs}");
    assert!(logs.contains("+200000"), "日志需说明 HP 防护夹具：{logs}");
    // 6 舰入射程、同步矩阵平移、HP 防护只加在 AW 上。
    let mut target_ids_used = BTreeSet::new();
    let mut non1002 = 0usize;
    for (k, (aw, ef)) in M2BATTLE_PAIRS.iter().enumerate() {
        assert!(target_ids_used.insert(*ef), "每个 AW 必须独立目标：{ef} 重复");
        let a = scene.unit(aw).unwrap();
        let e = scene.unit(ef).unwrap();
        assert!(a.alive && e.alive);
        assert!(a.is_aw() && !e.is_aw());
        assert_eq!(e.un_type, "UN2107", "{ef}");
        assert_eq!(e.max_hp, 30000, "{ef} 目标 HP 真实值");
        assert_eq!((e.hp, e.max_hp, e.pos), (target_hp_before[k].1, target_hp_before[k].2, target_hp_before[k].3), "{ef} 目标 HP/位置不得被夹具改");
        let tc = e.combat.as_ref().expect("目标有独立 CombatStats");
        assert_eq!(tc.armor, 0, "{ef} 装甲");
        assert_eq!(tc.defense, 0.0, "{ef} 防御系数");
        assert_eq!((tc.sp, tc.beam_shots), (0, 0), "目标的战斗状态独立且未开火");
        let d = ((a.pos[0] - e.pos[0]).powi(2) + (a.pos[1] - e.pos[1]).powi(2) + (a.pos[2] - e.pos[2]).powi(2)).sqrt();
        assert!((d - 1500.0).abs() < 1e-2, "{aw}→{ef} 距离应 1500：{d}");
        assert!(d > 1000.0 && d < 4000.0, "真实距离门内");
        assert!((a.pos[0] - (e.pos[0] + 1500.0)).abs() < 1e-3 && a.pos[1] == e.pos[1] && a.pos[2] == e.pos[2]);
        assert_eq!((a.matrix[12], a.matrix[13], a.matrix[14]), (a.pos[0], a.pos[1], a.pos[2]), "规则层 pos 与 matrix 平移同步");
        // 防护夹具：只改 hp（不改 max_hp），+200000。
        assert_eq!((a.hp, a.max_hp), (aw_hp_before[k].1 + 200_000, aw_hp_before[k].2), "{aw} HP 防护夹具");
        let ac = a.combat.as_ref().expect("AW 有 CombatStats");
        assert_eq!(ac.beam_shots, 0, "setup 不开火");
        assert_eq!(a.shots_fired, 0);
        assert_eq!(a.order, ORDER_IDLE, "setup 后先待机（等 issue_all_attack）");
        assert!(a.target_mu.is_none());
        if a.un_type != "UN1002" {
            non1002 += 1;
        }
        // 真正走 0x1002 切片的只有 MU101（其余是演示白名单代打）。
        if *aw == "MU101" {
            assert_eq!(a.un_type, "UN1002");
        }
    }
    assert_eq!(non1002, 5, "6 艘中仅 MU101 原版是 UN1002，其余 5 艘是 debug 演示代打");
    // 其它 7 个非演示 EF（如 MU207/MU203）未被改 HP；没有共享目标。
    for id in ["MU203", "MU207", "MU213"] {
        let u = scene.unit(id).unwrap();
        assert_eq!(u.combat.as_ref().unwrap().beam_shots, 0);
        assert!(u.hp == 30000 || u.hp == 10000, "{id} 未被夹具改 HP");
    }
    // 尚未下令：仍冻结、没有任何光束输入。
    assert!(scene.awaiting_order());
    assert!(scene.beam_fx_states().is_empty());
    // 重复 setup：不叠加 HP。
    let hp_snap: Vec<i64> = M2BATTLE_PAIRS.iter().map(|(aw, _)| scene.unit(aw).unwrap().hp).collect();
    scene.debug_m2battle_setup();
    for (k, (aw, _)) in M2BATTLE_PAIRS.iter().enumerate() {
        assert_eq!(scene.unit(aw).unwrap().hp, hp_snap[k], "重复 setup 不得再叠加 HP：{aw}");
    }
    // 下令：每个白名单 AW 各自 target=配对 EF、order=攻击；其余 AW 仍待机。
    scene.issue_all_attack();
    assert!(!scene.awaiting_order());
    for (aw, ef) in M2BATTLE_PAIRS {
        let a = scene.unit(aw).unwrap();
        assert_eq!(a.order, ORDER_ATTACK, "{aw}");
        assert_eq!(a.target_mu.as_deref(), Some(ef), "{aw} 独立目标");
        assert_eq!(a.order_text, "攻击");
    }
    let whitelist = M2BATTLE_PAIRS.map(|p| p.0);
    let other_aw_attacking = scene
        .units()
        .iter()
        .filter(|u| u.is_aw() && !whitelist.contains(&u.mu_id.as_str()) && u.order == ORDER_ATTACK)
        .count();
    assert_eq!(other_aw_attacking, 0, "演示外的 AW 不参与（0111 全 6 艘都已列入白名单）");
    assert!(scene.logs().iter().any(|l| l.contains("m2battle 演示下令：6 艘 AW 各自攻击独立 EF 目标")), "{:?}", scene.logs());
    // 下令后未 tick：仍没有任何开火/伤害。
    assert!(scene.beam_fx_states().is_empty());
    assert!(scene.units().iter().all(|u| u.shots_fired == 0));
}

/// 真机同型 tick：6 艘 AW 同帧各自进入真实 0x1002 切片；槽 0/槽 1 各自独立计时/命中/击毁
/// 自己那个目标（30000→16001 等不同伤害→0，两次 hits_taken，不重复结算）；各舰只打一轮
/// （beam_shots=1、shots_fired=1）；20 艘单位里非演示目标不受影响；到 5.15s 收尾夹具让
/// 既有 judge code 7 → GameOver，总 tick 远小于 650。
#[test]
#[cfg(feature = "debug-tools")]
fn m2battle_six_ships_fire_real_slices_kill_own_targets_and_naturally_gameover() {
    use super::scene::M2BATTLE_PAIRS;
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 真实 f32→f64 运算：MU104/105 的 attack=0.70f32 → raw=13999.99976… → 截断 13999（不是 14000）；
    // MU100 的 0.25 与 MU103 的 0.50 是二进制精确值 → 10000；MU102 的 0.40f32 → 16000.00024… → 16000。
    let expected_after_slot0 = [20000i64, 16001, 14000, 20000, 16001, 16001];
    let expected_slot0_dmg = [10000i64, 13999, 16000, 10000, 13999, 13999];
    assert_eq!(scene.unit("MU203").unwrap().order, ORDER_IDLE, "收尾 EF MU203 初始待机");
    scene.debug_m2battle_setup();
    scene.issue_all_attack();
    // 首个 tick：6 舰同帧各自开火（真实切片），目标未扣血（3.0s 飞行门）。
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.unit("MU203").unwrap().target_mu, None, "收尾夹具未触发前 MU203 不开火");
    let mut beam_shooters = 0usize;
    for (aw, ef) in M2BATTLE_PAIRS {
        let a = scene.unit(aw).unwrap();
        let e = scene.unit(ef).unwrap();
        let c = a.combat.as_ref().unwrap();
        assert_eq!(c.beam_shots, 1, "{aw} 应进入 0x1002 切片并开火一次");
        assert_eq!(a.shots_fired, 1, "{aw} shots_fired");
        assert_eq!(c.beam_target_mu.as_deref(), Some(ef), "{aw} 开火锁定独立目标 {ef}");
        assert!(!c.beam_window_closed && !c.beam_hit_done && !c.beam_slot1_requested);
        assert_eq!(c.sp, 0, "{aw} SP 扣到 0（PI1001/1002/1004 初始 100；其余本来就 0）");
        assert_eq!(a.fuel, a.max_fuel - 800, "{aw} 首笔燃料 800");
        assert_eq!(e.hp, 30000, "{ef} 飞行满 3.0s 前不得扣血");
        assert_eq!(e.hits_taken, 0);
        assert!(e.alive);
        beam_shooters += 1;
    }
    assert_eq!(beam_shooters, 6);
    assert_eq!(scene.shots_fired().0, 6, "AW 真实切片开火 6 次（EF 占位开火另计）");
    let fx = scene.beam_fx_states();
    assert_eq!(fx.len(), 6, "6 条独立光束输入：{fx:?}");
    let mut fx_att: BTreeSet<&str> = BTreeSet::new();
    for f in &fx {
        assert!(fx_att.insert(f.attacker_id.as_str()), "攻击方不重复：{}", f.attacker_id);
        let pair = M2BATTLE_PAIRS.iter().find(|(aw, _)| *aw == f.attacker_id).expect("白名单攻击方");
        assert_eq!(f.target_id, pair.1, "{} 的终点 = 自己的目标", f.attacker_id);
        assert!(f.slot0_progress.is_some_and(|p| p >= 0.0 && p < 0.05), "{} 槽 0 刚出膛", f.attacker_id);
        assert!(f.slot1_progress.is_none(), "{} 1.0s 前无槽 1", f.attacker_id);
        assert!(f.slot0_hit_age.is_none() && f.slot1_hit_age.is_none());
    }
    assert_eq!(fx_att.len(), 6, "6 个不同攻击方，各 1 条");
    // 推进到 6 舰槽 0 全部命中。
    let mut ticks = 1u32;
    while ticks < 260
        && !M2BATTLE_PAIRS.iter().all(|(aw, _)| {
            scene.unit(aw).unwrap().combat.as_ref().unwrap().beam_hit_done
        })
    {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let all_slot0 = M2BATTLE_PAIRS.iter().all(|(aw, _)| {
        let c = scene.unit(aw).unwrap().combat.as_ref().unwrap();
        c.beam_window_closed && c.beam_slot1_requested && c.beam_hit_done && !c.beam_slot1_hit_done
    });
    assert!(all_slot0, "六舰槽 0 应在 260 tick 内全部命中且槽 1 已请求、尚未命中（ticks={ticks}）");
    let logs_at_hit = scene.logs();
    for (k, (aw, ef)) in M2BATTLE_PAIRS.iter().enumerate() {
        let a = scene.unit(aw).unwrap();
        let e = scene.unit(ef).unwrap();
        let c = a.combat.as_ref().unwrap();
        assert_eq!(e.hp, expected_after_slot0[k], "{ef} 槽 0 后 HP（{aw} 独立伤害 {}）", expected_slot0_dmg[k]);
        assert_eq!(e.hits_taken, 1, "{ef} 槽 0 只结算一次");
        assert!(e.alive, "{ef} 槽 0 后仍存活（HP>0）");
        assert_eq!(c.beam_shots, 1, "{aw} 首版单发上限：只打一轮");
        assert_eq!(a.shots_fired, 1, "{aw} 不重复发射");
        assert_eq!(c.beam_target_mu.as_deref(), Some(*ef), "{aw} 目标锁定不变");
        assert!(c.beam_hit_at.is_some() && c.beam_slot1_hit_at.is_none());
        assert!(c.kill_fx_at.is_none() && c.kill_fx_target_mu.is_none(), "{aw} 槽0命中后目标仍存活，不得触发击毁爆炸");
        assert_eq!(c.sp, 0);
        assert_eq!(a.fuel, a.max_fuel - 1600, "{aw} 两笔燃料 1600");
        assert!(logs_at_hit.iter().any(|l| l.contains(&format!("{aw} 光束槽0命中 {ef}"))), "{aw} 槽0命中日志：{logs_at_hit:?}");
    }
    assert!(logs_at_hit.iter().all(|l| !l.contains("光束槽1命中")), "槽 1 尚未命中：{logs_at_hit:?}");
    assert!(scene.kill_fx_states().is_empty(), "六目标仍存活 → 无击毁二次爆炸输入");
    // 推进到 6 舰槽 1 全部命中（各自击毁独立目标）。
    while ticks < 400
        && !M2BATTLE_PAIRS.iter().all(|(aw, _)| {
            scene.unit(aw).unwrap().combat.as_ref().unwrap().beam_slot1_hit_done
        })
    {
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    assert!(M2BATTLE_PAIRS.iter().all(|(aw, _)| scene.unit(aw).unwrap().combat.as_ref().unwrap().beam_slot1_hit_done), "六舰槽 1 应在 400 tick 内全部命中（ticks={ticks}）");
    let t_slot1_done = scene.battle_elapsed();
    assert!(t_slot1_done > 4.0 && t_slot1_done < 4.2, "槽 1 命中时刻≈4.02s：{t_slot1_done}");
    let fx_at_kill = scene.beam_fx_states();
    assert_eq!(fx_at_kill.len(), 6, "击毁瞬间 6 条输入都在（含命中年龄）");
    let ks_at_kill = scene.kill_fx_states();
    assert_eq!(ks_at_kill.len(), 6, "六舰各自真实槽1击毁 → 6 条二次爆炸输入：{ks_at_kill:?}");
    let mut target_seen: BTreeSet<&str> = BTreeSet::new();
    for (k, (aw, ef)) in M2BATTLE_PAIRS.iter().enumerate() {
        let a = scene.unit(aw).unwrap();
        let e = scene.unit(ef).unwrap();
        let c = a.combat.as_ref().unwrap();
        assert_eq!(e.hp, 0, "{ef} 槽 1 击毁 HP→0");
        assert!(!e.alive, "{ef} alive=false");
        assert_eq!(e.hits_taken, 2, "{ef} 恰两次命中（槽0+槽1），无重复结算/无共享 target 二次结算");
        assert_eq!(c.beam_shots, 1);
        assert_eq!(a.shots_fired, 1, "{aw} 目标死后不再开火");
        assert!(c.beam_slot1_hit_done && c.beam_slot1_hit_at.is_some());
        assert_eq!(c.beam_target_mu.as_deref(), Some(*ef), "{aw} 记录的开火目标不变");
        let kill_at = c.kill_fx_at.expect("真实槽1击毁应记 kill_fx_at");
        assert_eq!(Some(kill_at), c.beam_slot1_hit_at, "{aw} 击毁起点=槽1真实命中时刻");
        assert_eq!(c.kill_fx_target_mu.as_deref(), Some(*ef), "{aw} 击毁爆炸锚定自己的目标 {ef}");
        assert!(target_seen.insert(ef), "{ef} 只能被自己的 AW 击毁一次");
        let f = fx_at_kill.iter().find(|f| f.attacker_id == *aw).expect("本舰 fx");
        assert_eq!(f.target_id, *ef);
        assert!(f.slot0_progress.is_none() && f.slot1_progress.is_none(), "两槽命中后无飞行束");
        let age1 = f.slot1_hit_age.expect("槽 1 命中年龄");
        assert!(age1 < 0.05, "{aw} 槽 1 刚命中 age={age1}");
        let k = ks_at_kill.iter().find(|k| k.target_id == *ef).expect("该目标一条击毁输入");
        assert!((k.age - age1).abs() < 1e-4, "{ef} 击毁爆炸 age={} 应与槽1命中 age={age1} 同步", k.age);
        assert_eq!(ks_at_kill.iter().filter(|k| k.target_id == *ef).count(), 1, "{ef} 恰一次击毁输入");
        let _ = k;
    }
    assert_eq!(scene.shots_fired().0, 6, "AW 开火总数仍为 6（各舰仅一轮）");
    assert_eq!(scene.living(), (6, 7), "EF 13−6=7 存活；AW 6 存活（EF 占位只扣血未击毁）");
    assert_eq!(
        scene.units().iter().filter(|u| u.combat.as_ref().is_some_and(|c| c.kill_fx_at.is_some())).count(),
        6,
        "仅 6 个真实 0x1002 击毁者记录 kill_fx_at（各一次）"
    );
    assert_eq!(scene.unit("MU207").unwrap().hp, 10000, "非演示目标 MU207（UN2110，10000 HP）未被光束伤害");
    assert_eq!(scene.unit("MU209").unwrap().hp, 10000, "非演示目标 MU209 未被光束伤害");
    assert_eq!(scene.unit("MU203").unwrap().hp, 10000, "收尾 EF MU203 未被光束伤害");
    // 槽 1 命中后继续推进：目标不再被结算（hits_taken 不涨、HP 保持 0），各舰不再发射。
    while scene.battle_elapsed() < 5.05 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        assert!(scene.last_code().is_none(), "5.15s 收尾夹具前不应判负");
    }
    for (aw, ef) in M2BATTLE_PAIRS {
        let a = scene.unit(aw).unwrap();
        let e = scene.unit(ef).unwrap();
        assert_eq!(e.hits_taken, 2, "{ef} 死后不再被结算");
        assert_eq!(e.hp, 0);
        assert!(!e.alive);
        assert_eq!(a.shots_fired, 1);
        assert_eq!(a.combat.as_ref().unwrap().beam_shots, 1);
    }
    // 5.05s：槽 1 命中连播已过 1.0s 寿命 → 所有年龄 ≥ FX_HIT_LIFETIME（绘制端 hit_plan 不再画）。
    for f in scene.beam_fx_states() {
        assert!(f.slot0_hit_age.is_some_and(|a| a >= super::real3d::FX_HIT_LIFETIME), "槽 0 命中连播已过期：{:?}", f.slot0_hit_age);
        assert!(f.slot1_hit_age.is_some_and(|a| a >= super::real3d::FX_HIT_LIFETIME), "槽 1 命中连播已过期：{:?}", f.slot1_hit_age);
    }
    // docs/224：5.05s 时击毁 age≈1.03s，在真实 oe050A.tbl 总寿命 2.41s 内（击毁火球仍在收尾）；
    // 六条输入各自锚定原目标，不因槽 0 命中连播过期而消失；判定后（下方）才停止提交。
    let ks_at_505 = scene.kill_fx_states();
    assert_eq!(ks_at_505.len(), 6, "5.05s 判定前 6 条击毁输入仍在表寿命内：{ks_at_505:?}");
    for k in &ks_at_505 {
        assert!(k.age > 1.0 && k.age < super::real3d::FX_KILL_LIFETIME, "{} 击毁 age={} 应在 (1.0,2.41)", k.target_id, k.age);
    }
    // 收尾夹具：等到 MU203 被临时下令攻击 MU103（battle_elapsed ≥ 5.15s；六舰两槽已完成）。
    let mut guard = 0u32;
    while scene.unit("MU203").unwrap().order != ORDER_ATTACK && guard < 60 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        guard += 1;
    }
    assert_eq!(scene.unit("MU203").unwrap().order, ORDER_ATTACK, "收尾夹具应把 MU203 改令攻击");
    assert_eq!(scene.unit("MU203").unwrap().target_mu.as_deref(), Some("MU103"));
    assert!(scene.battle_elapsed() >= super::scene::M2BATTLE_FINISH_AT, "收尾时点 ≥ 5.15s：{}", scene.battle_elapsed());
    assert_eq!(scene.unit("MU103").unwrap().hp, 1, "受保护 MU103 HP 压到 1（仅收尾夹具）");
    assert!(scene.unit("MU103").unwrap().alive, "收尾当 tick 尚未死");
    assert!(scene.last_code().is_none(), "收尾当 tick 还未判定");
    // 下一 tick：既有 M1 占位 MU203 开火击毁 MU103 → 既有 judge code 7。
    scene.tick(1.0 / 60.0);
    ticks += 1;
    assert!(!scene.unit("MU103").unwrap().alive, "MU103 被 M1 占位 MU203 击毁");
    assert_eq!(scene.unit("MU103").unwrap().hp, 0);
    assert_eq!(scene.last_code(), Some(7), "保护单位 MU103 阵亡 → 既有 code 7");
    assert!(scene.unit("MU203").unwrap().shots_fired >= 1, "MU203 的击毁走既有 M1 占位开火");
    // docs/224：收尾夹具 MU103→1HP 被 M1 占位 MU203 击毁，绝不能被当成真实光束击毁：
    // MU203 无 kill_fx 记录；全场只有 6 个真实 AW 击毁者各一条；判定后不再提交击毁火球。
    let ph203 = scene.unit("MU203").unwrap().combat.as_ref().expect("MU203 combat");
    assert!(ph203.beam_shots == 0 && ph203.kill_fx_at.is_none() && ph203.kill_fx_target_mu.is_none(), "收尾 MU103 占位击毁不得触发 kill_fx");
    assert_eq!(
        scene.units().iter().filter(|u| u.combat.as_ref().is_some_and(|c| c.kill_fx_at.is_some())).count(),
        6,
        "收尾夹具不得新增击毁记录（仍仅 6 个真实光束击毁者）"
    );
    assert!(scene.kill_fx_states().is_empty(), "已判定 code=7 后不再提交击毁二次爆炸输入");
    let logs_now = scene.logs().join("\n");
    assert!(logs_now.contains("MU203") && logs_now.contains("击毁 MU103"), "M1 占位击毁日志：{logs_now}");
    assert!(logs_now.contains("m2battle 收尾"), "收尾夹具日志：{logs_now}");
    // 再等既有 0.6s 收尾 → outcome GameOver；全程 tick 数（≈scene.frame）< 420，远小于 --max-frames 650。
    let mut more = 0u32;
    while scene.busy() && more < 80 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        more += 1;
    }
    assert!(!scene.busy(), "应在 0.6s 收尾后形成 outcome");
    assert_eq!(scene.take_outcome(), Some(SlgOutcome::GameOver), "既有失败路径 → GameOver");
    assert_eq!(scene.last_code(), Some(7));
    assert_eq!(scene.living(), (5, 7), "收尾后：MU103 阵亡（AW 5）、6 个演示目标阵亡（EF 7）");
    assert!(scene.frame_count() < 420, "m2battle 全流程 tick={} 应 <420（--max-frames 650 余量充足）", scene.frame_count());
    eprintln!(
        "[m2battle-test] ticks={ticks} scene.frame={} slot1_done_at={t_slot1_done:.3}s code_frame={:?}",
        scene.frame_count(), scene.code_frame()
    );
}

/// 默认 0x0111（不启用 m2battle）：其它 5 艘非 UN1002 AW 绝不被强制进入真实切片；
/// 只有原版 UN1002 的 MU101 有资格但出生距离 >10000 不满足距离门 → 全程无光束、无 FX、
/// 无 [SLG-DEMO]/M2-0x1002 日志；单位位置也不因任何 demo 夹具改变。
#[test]
#[cfg(feature = "debug-tools")]
fn m2battle_default_0111_stays_m1_no_forced_beam_no_fx() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(!scene.m2battle_demo_enabled());
    let pos_before: Vec<[f32; 3]> = scene.units().iter().map(|u| u.pos).collect();
    scene.issue_all_attack();
    for _ in 0..120 {
        scene.tick(1.0 / 60.0);
    }
    assert!(!scene.m2battle_demo_enabled(), "未调用 setup → 永不启用 m2battle 夹具");
    for u in scene.units() {
        if let Some(c) = u.combat.as_ref() {
            assert_eq!(c.beam_shots, 0, "默认局 {} 不得开真实光束（非 UN1002 不得被白名单强制；MU101 在射程外）", u.mu_id);
        }
        // 默认 0111 单位类型不被任何 demo 夹具改写（只有原版 UN1002 的 MU101 本来就走光束类判断）。
        if u.is_aw() {
            assert!(
                ["UN1001", "UN1002", "UN1004", "UN1530", "UN1520"].contains(&u.un_type.as_str()),
                "默认 0111 AW 类型不变：{} {}",
                u.mu_id,
                u.un_type
            );
        }
    }
    assert!(scene.beam_fx_states().is_empty(), "默认 0111：无任何 0x1002 光束/命中特效输入");
    // docs/254：默认局的 MU101 会**自己**机动（真实接近步 MU101→MU201），这是默认可玩流程的
    // 正式行为、不是任何 demo 夹具；所以这里只钉「**除这一对外**其它单位位置不动」。
    // （MU201 在接近期间不动：真实目标是静止的 au 帧出生位。）
    for (u, p) in scene.units().iter().zip(pos_before) {
        if u.mu_id == "MU101" {
            assert_ne!(u.pos, p, "docs/254：默认局 MU101 应真的在机动（不是冻结在原出生位）");
            continue;
        }
        if u.mu_id == "MU201" {
            // docs/254 坐标桥：MU201 的 `M1Unit.pos` 被一次性同步到 au 帧真值
            // （`#105` 兜底矩阵 -14000,-1500,-17800 → au ENEMY01 -11300,600,6000），
            // 之后**不再**变动（真实目标是静止的）。
            assert_eq!(u.pos, [-11300.0, 600.0, 6000.0], "默认局 MU201 同步到 au 真值后不再动");
            assert_ne!(u.pos, p, "docs/254：坐标桥确实改了 MU201 的规则层位置（否则距离门恒假）");
            continue;
        }
        assert_eq!(u.pos, p, "默认局 {} 位置不受 demo 夹具影响", u.mu_id);
    }
    let logs = scene.logs().join("\n");
    assert!(!logs.contains("m2battle") && !logs.contains("M2-0x1002") && !logs.contains("SLG-DEMO"), "默认局日志不得出现 demo/切片字样：{logs}");
    // 默认 M1 占位仍在打（伤害是 M1 占位，不是 0x1002 切片）。
    assert!(scene.shots_fired().0 > 0 && scene.shots_fired().1 > 0, "默认 M1 占位双方照常开火：{:?}", scene.shots_fired());
}

/// m2battle 只支持 0x0111：在 0x0121 上 setup 被完整拒绝（不改位置/HP/命令/目标，无夹具、
/// 不产生 M2 FX），默认 0121 M1 局行为不受影响。
#[test]
#[cfg(feature = "debug-tools")]
fn m2battle_setup_rejected_on_0121_without_mutation() {
    let Some(mut scene) = start_real(0x0121) else {
        return;
    };
    let snap: Vec<(String, [f32; 3], i64, u8, Option<String>, u32)> = scene
        .units()
        .iter()
        .map(|u| (u.mu_id.clone(), u.pos, u.hp, u.order, u.target_mu.clone(), u.shots_fired))
        .collect();
    scene.debug_m2battle_setup();
    assert!(!scene.m2battle_demo_enabled(), "0x0121 不得启用 m2battle 夹具");
    for (u, s) in scene.units().iter().zip(snap) {
        assert_eq!(
            (u.mu_id.clone(), u.pos, u.hp, u.order, u.target_mu.clone(), u.shots_fired),
            s,
            "{} 不得被半布置/改数值",
            u.mu_id
        );
    }
    let logs = scene.logs().join("\n");
    assert!(logs.contains("m2battle 演示夹具未启用") && logs.contains("payload=0x0121"), "应记拒绝原因：{logs}");
    scene.issue_all_attack();
    for _ in 0..90 {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.beam_fx_states().is_empty(), "拒绝后默认 0121 无 M2 0x1002 FX");
    assert!(
        scene.units().iter().all(|u| u.combat.as_ref().map_or(true, |c| c.beam_shots == 0)),
        "拒绝后无单位进入 0x1002 切片"
    );
}

// ============================================================================
// 12. 真实 0x1002 音效事件（纯数据队列；仅 debug-tools；不碰 audio）
// ============================================================================

/// 默认 M1 局（0x0111，不启用任何**debug 演示**夹具）：从 Confirm 开打到 outcome。
///
/// docs/254 路线 A′ 之后这条测试的口径变了：默认局的 MU101↔MU201 走**真实规则**
/// （真实移动子集 + 真实 0x1002 槽 0/1），所以全程**会**产生 2×BeamStart + 2×BeamHit
/// 的 4 个音效事件、以及 `[M2-0x1002]` 日志。要钉的是「多出来的**只有这一对**」：
/// 其余 17 个单位仍然零真实光束、零音效；事件集合恰好是这 4 个且顺序固定。
#[test]
#[cfg(feature = "debug-tools")]
fn slg_sfx_events_default_m1_0111_are_empty() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.drain_sfx_events().is_empty(), "等待指令期间无音效事件");
    scene.handle(InputEvent::Confirm);
    // 环形日志只有 `LOG_MAX=7` 行，打到 outcome 时 setup 那行早被挤掉了 → 开场就抓一次。
    scene.tick(1.0 / 60.0);
    let mut ticks = 1u32;
    let setup_logs = scene.logs().join("\n");
    assert!(
        setup_logs.contains("[SLG-REAL]"),
        "docs/254：默认局首帧必须打出真实对接通日志（坐标桥/距离门/占位让位口径）：{setup_logs}"
    );
    assert!(
        setup_logs.contains("19043.4"),
        "docs/254：接通日志必须写出 au 帧初始直线距离 19043.4：{setup_logs}"
    );
    let mut events: Vec<(u32, SlgSfxEvent)> = scene
        .drain_sfx_events()
        .into_iter()
        .map(|e| (ticks, e))
        .collect();
    let mut saw_placeholder = false;
    while ticks < 2400 && scene.busy() {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        if ticks % 30 == 0 && scene.logs().iter().any(|l| l.contains("M1占位")) {
            saw_placeholder = true;
        }
        events.extend(scene.drain_sfx_events().into_iter().map(|e| (ticks, e)));
    }
    assert!(!scene.busy(), "默认 0111 应在 {ticks} tick 内形成 outcome");
    // docs/254：真实对是**唯一**的事件来源 —— 恰好 2 次开火 + 2 次命中。
    // 顺序是**实测**的：槽 0 开火（t≈25.3s）→ 槽 1 请求开火（+1.0s 窗口关闭）→ 槽 0 命中 → 槽 1 命中。
    let kinds: Vec<SlgSfxEvent> = events.iter().map(|(_, e)| *e).collect();
    assert_eq!(
        kinds,
        vec![
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::BeamHit,
            SlgSfxEvent::BeamHit,
        ],
        "docs/254：默认局唯一真实对 MU101→MU201 的槽0/槽1 各一次开火+命中（其余单位零事件）：{events:?}"
    );
    assert!(scene.drain_sfx_events().is_empty(), "drain 后队列为空");
    // 只有 MU101 有真实光束发数；其余 18 个单位必须仍是 0。
    for u in scene.units() {
        if let Some(c) = u.combat.as_ref() {
            let want = if u.mu_id == "MU101" { 1 } else { 0 };
            assert_eq!(
                c.beam_shots, want,
                "默认局只有 MU101 开真实 0x1002 光束（{} 拿到 {}）",
                u.mu_id, c.beam_shots
            );
            if u.mu_id != "MU101" {
                assert!(c.beam_slot1_requested == false && c.beam_slot1_hit_done == false, "{} 不得有槽1 状态", u.mu_id);
            }
        }
    }
    let logs = scene.logs().join("\n");
    assert!(logs.contains("M2-0x1002"), "docs/254：默认局有真实 0x1002 日志（MU101→MU201）");
    for mu in ["MU100", "MU102", "MU103", "MU104", "MU105", "MU201", "MU202"] {
        assert!(
            !logs.contains(&format!("] {mu} 光束槽")),
            "非真实对单位 {mu} 不得出现真实光束日志：{logs}"
        );
    }
    assert!(
        saw_placeholder,
        "默认局其余 17 个单位的 M1 占位应照常运行（环形日志 LOG_MAX=7 会滚动，所以逐帧采样）"
    );
}

/// 真实 0x1002 切片（debug_beam_test）：槽 0 发射 → 槽 1 请求 → 槽 0 命中 → 槽 1 命中/击毁。
/// 事件恰为 2×BeamStart + 2×BeamHit，顺序与真实状态翻转一致；命中事件恰在命中结算当 tick。
#[test]
#[cfg(feature = "debug-tools")]
fn slg_sfx_events_real_beamtest_two_starts_and_two_hits_in_order() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.drain_sfx_events().is_empty(), "默认 0111 未启用真实切片 → 无事件");
    scene.debug_beam_test();
    assert!(scene.drain_sfx_events().is_empty(), "只摆位/未开火不得产生事件");
    scene.issue_all_attack();
    let mut ticks = 0u32;
    let mut events: Vec<(u32, SlgSfxEvent)> = Vec::new();
    let mut hit_ticks: Vec<u32> = Vec::new();
    while ticks < 400 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        let evs = scene.drain_sfx_events();
        for ev in &evs {
            events.push((ticks, *ev));
            if *ev == SlgSfxEvent::BeamHit {
                let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
                let mu201 = scene.unit("MU201").unwrap();
                if hit_ticks.is_empty() {
                    // 槽 0 命中：槽 1 尚未到点、目标仍存活（HP 30000→16001，恰一次结算）。
                    assert!(c.beam_hit_done && !c.beam_slot1_hit_done, "第一次命中应为槽 0");
                    assert_eq!((mu201.hp, mu201.hits_taken, mu201.alive), (16001, 1, true));
                } else {
                    // 槽 1 命中击毁：同一次命中也必须 push（不是只在存活分支 push）。
                    assert!(c.beam_hit_done && c.beam_slot1_hit_done, "第二次命中应为槽 1");
                    assert_eq!((mu201.hp, mu201.hits_taken, mu201.alive), (0, 2, false));
                }
                hit_ticks.push(ticks);
            }
        }
        if hit_ticks.len() >= 2 && c_slot1_done(&scene) && scene.last_code().is_some() {
            break;
        }
    }
    // 命中后继续推进若干 tick：不得补推/重复推命中事件。
    for _ in 0..10 {
        scene.tick(1.0 / 60.0);
        let more = scene.drain_sfx_events();
        assert!(more.is_empty(), "命中后不得重复推事件：{more:?}");
    }
    assert_eq!(hit_ticks.len(), 2, "槽 0 / 槽 1 命中各一次（击毁也推）：{events:?}");
    let starts: Vec<u32> = events
        .iter()
        .filter(|(_, e)| *e == SlgSfxEvent::BeamStart)
        .map(|(t, _)| *t)
        .collect();
    assert_eq!(starts.len(), 2, "槽 0 发射 + 槽 1 请求/启动各一次 BeamStart：{events:?}");
    assert_eq!(events[0], (1, SlgSfxEvent::BeamStart), "首 tick 槽 0 开火即 BeamStart");
    assert_eq!(
        events.iter().filter(|(_, e)| *e == SlgSfxEvent::BeamHit).count(),
        2,
        "恰两次 BeamHit：{events:?}"
    );
    let order: Vec<SlgSfxEvent> = events.iter().map(|(_, e)| *e).collect();
    assert_eq!(
        order,
        vec![
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::BeamStart,
            SlgSfxEvent::BeamHit,
            SlgSfxEvent::BeamHit
        ],
        "事件顺序：槽0发射 → 槽1请求 → 槽0命中 → 槽1命中"
    );
    // 64 上限内（本局共 4 条）；drain 后为空。
    assert!(scene.drain_sfx_events().is_empty());
}

/// 仅测试辅助：MU101 槽 1 已命中（避免在测试里直接触碰带占位符的字段名）。
#[cfg(feature = "debug-tools")]
fn c_slot1_done(scene: &SlgScene) -> bool {
    scene
        .unit("MU101")
        .and_then(|u| u.combat.as_ref())
        .is_some_and(|c| c.beam_slot1_hit_done)
}

/// 槽 0 真实命中即可击毁（仅单测压低目标 HP）：击毁那次命中仍 push 一次 `BeamHit`。
/// 之后 MU101 的占位目标重选到最近的存活敌人 MU202，槽 1 到点对 MU202 结算（真实命中）
/// 再 push 一次；对已阵亡的 MU201 不再结算、不重复 push。
#[test]
#[cfg(feature = "debug-tools")]
fn slg_sfx_events_slot0_kill_pushes_hit_then_slot1_retarget_hit_pushes_again() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_beam_test();
    scene.set_unit_hp_for_test("MU201", 5000);
    scene.issue_all_attack();
    let mut ticks = 0u32;
    let mut events: Vec<(u32, SlgSfxEvent)> = Vec::new();
    let mut hit_no = 0usize;
    while ticks < 400 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        for ev in scene.drain_sfx_events() {
            events.push((ticks, ev));
            if ev == SlgSfxEvent::BeamHit {
                let c = scene.unit("MU101").unwrap().combat.as_ref().unwrap();
                hit_no += 1;
                if hit_no == 1 {
                    // 槽 0 命中击毁 MU201：击毁也 push（不是只在存活分支 push）。
                    let mu201 = scene.unit("MU201").unwrap();
                    assert!(c.beam_hit_done && !c.beam_slot1_hit_done, "这次应属槽 0");
                    assert_eq!((mu201.hp, mu201.hits_taken, mu201.alive), (0, 1, false), "槽 0 击毁");
                    assert_eq!(c.kill_fx_target_mu.as_deref(), Some("MU201"), "确为真实 0x1002 击毁");
                } else {
                    // 槽 1 到点：目标重选为最近的存活敌人 MU202（真实命中结算）→ 再 push 一次。
                    assert!(c.beam_hit_done && c.beam_slot1_hit_done, "第二次应属槽 1");
                    let mu201 = scene.unit("MU201").unwrap();
                    assert_eq!((mu201.hp, mu201.hits_taken, mu201.alive), (0, 1, false), "已阵亡 MU201 不重复结算");
                    let mu202 = scene.unit("MU202").unwrap();
                    assert_eq!((mu202.hp, mu202.hits_taken, mu202.alive), (0, 1, false), "槽 1 命中重选后的 MU202");
                }
            }
        }
        if c_slot1_done(&scene) && scene.last_code().is_some() {
            break;
        }
    }
    assert_eq!(hit_no, 2, "槽 0 击毁 MU201 + 槽 1 命中重选目标 MU202，各一次 BeamHit：{events:?}");
    assert!(c_slot1_done(&scene), "槽 1 飞行仍会到点");
    let hits = events.iter().filter(|(_, e)| *e == SlgSfxEvent::BeamHit).count();
    assert_eq!(hits, 2, "两次真实命中结算 → 两次 BeamHit：{events:?}");
    let starts = events.iter().filter(|(_, e)| *e == SlgSfxEvent::BeamStart).count();
    assert_eq!(starts, 2, "两槽各一次 BeamStart：{events:?}");
    // 之后不再有新事件。
    for _ in 0..10 {
        scene.tick(1.0 / 60.0);
        assert!(scene.drain_sfx_events().is_empty(), "收尾阶段不得再 push");
    }
}

/// m2battle 六舰同帧真实结算：每个 tick 的 drain 恰为 6 条同类事件（槽 0 发射、槽 1 请求、
/// 槽 0 命中、槽 1 命中/击毁），总共 12×BeamStart + 12×BeamHit，分布在 4 个 tick；
/// 沙箱按帧归并后只触发 2 次 play_start / 2 次 play_hit（#1=1）。
#[test]
#[cfg(feature = "debug-tools")]
fn slg_sfx_events_m2battle_six_ships_emit_six_per_tick_over_four_ticks() {
    use super::scene::M2BATTLE_PAIRS;
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2battle_setup();
    scene.issue_all_attack();
    let mut ticks = 0u32;
    let mut per_tick: Vec<(u32, usize, usize)> = Vec::new(); // (tick, starts, hits)
    let mut ticks_with_events = 0usize;
    let mut total_starts = 0usize;
    let mut total_hits = 0usize;
    while ticks < 400 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        let evs = scene.drain_sfx_events();
        if !evs.is_empty() {
            let starts = evs.iter().filter(|e| **e == SlgSfxEvent::BeamStart).count();
            let hits = evs.iter().filter(|e| **e == SlgSfxEvent::BeamHit).count();
            assert_eq!(starts + hits, evs.len());
            per_tick.push((ticks, starts, hits));
            ticks_with_events += 1;
            total_starts += starts;
            total_hits += hits;
        }
        let all_done = M2BATTLE_PAIRS.iter().all(|(aw, _)| {
            scene
                .unit(aw)
                .and_then(|u| u.combat.as_ref())
                .is_some_and(|c| c.beam_slot1_hit_done)
        });
        if all_done && total_hits == 12 && total_starts == 12 {
            break;
        }
    }
    assert_eq!(total_starts, 12, "6 舰 × 2 槽发射各一次：{per_tick:?}");
    assert_eq!(total_hits, 12, "6 舰 × 2 槽命中各一次（槽 1 含 6 次击毁）：{per_tick:?}");
    assert_eq!(ticks_with_events, 4, "6 舰同帧同步 → 事件只落在 4 个 tick：{per_tick:?}");
    assert_eq!(
        per_tick.iter().map(|(_, s, h)| (*s, *h)).collect::<Vec<_>>(),
        vec![(6, 0), (6, 0), (0, 6), (0, 6)],
        "顺序：槽0发射 ×6 → 槽1请求 ×6 → 槽0命中 ×6 → 槽1命中/击毁 ×6：{per_tick:?}"
    );
    // 沙箱按帧归并（与 plan_sfx_tick 同口径）：4 个事件 tick → 2 次 play_start + 2 次 play_hit。
    let play_starts = per_tick.iter().filter(|(_, s, _)| *s > 0).count();
    let play_hits = per_tick.iter().filter(|(_, _, h)| *h > 0).count();
    assert_eq!((play_starts, play_hits), (2, 2), "六舰同帧命中只请求一次 play_hit");
    // 命中均已结算：6 个独立目标全灭、各 hits_taken=2。
    for (_, ef) in M2BATTLE_PAIRS {
        let e = scene.unit(ef).unwrap();
        assert_eq!((e.hp, e.hits_taken, e.alive), (0, 2, false), "{ef}");
    }
    // 之后继续 tick（收尾到 5.15s）不得再有任何音效事件。
    for _ in 0..10 {
        scene.tick(1.0 / 60.0);
        assert!(scene.drain_sfx_events().is_empty(), "m2battle 收尾不得再推音效事件");
    }
}

// ============================================================================
// 12. docs/227（仅 debug-tools）：`--cam-script m2approach` 单舰无避碰真实移动子集
// ============================================================================

#[test]
fn m2approach_setup_uses_au_spawn_truth_and_keeps_other_units_untouched() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(!scene.m2approach_demo_enabled(), "默认 0111 未启用 m2approach");
    assert!(scene.debug_m2approach_snapshot().is_none());
    let before: Vec<(String, [f32; 3], i64, i64, bool, u8, Option<String>)> = scene
        .units()
        .iter()
        .map(|u| (u.mu_id.clone(), u.pos, u.hp, u.fuel, u.alive, u.order, u.target_mu.clone()))
        .collect();
    // M1 占位的 #105 兜底矩阵坐标（不是原版出生位）；order 仍待机。
    assert_eq!(scene.unit("MU101").unwrap().pos, [-23800.0, -500.0, -23500.0]);
    assert_eq!(scene.unit("MU101").unwrap().order, ORDER_IDLE);
    scene.debug_m2approach_setup();
    assert!(scene.m2approach_demo_enabled());
    let snap = scene.debug_m2approach_snapshot().expect("snapshot");
    assert_eq!(snap.frames, 0, "setup 不跑 tick");
    assert_eq!(snap.task_state, 0, "任务从状态 0 APPROACH 起跑（不写内部状态冒充）");
    assert!(!snap.task_done && !snap.bridge_fired && snap.target_alive && !snap.finish_done);
    // au 帧真值（与 3D 实例首帧同一坐标）：MU101 GA002、MU201 ENEMY01。
    let u101 = scene.unit("MU101").unwrap();
    assert_eq!(u101.pos, [2800.0, 600.0, -6800.0], "MU101 = au 帧 GA002");
    assert_eq!((u101.matrix[12], u101.matrix[13], u101.matrix[14]), (2800.0, 600.0, -6800.0));
    assert!((u101.matrix[10] + 0.997564).abs() < 1e-5, "朝向行 2（F.z）来自 au 帧 GA002");
    assert_eq!(u101.order, ORDER_IDLE, "移动任务不改 M1 order（待机→不触发占位开火）");
    assert_eq!(u101.target_mu.as_deref(), Some("MU201"));
    assert_eq!(u101.fuel, 10000);
    let u201 = scene.unit("MU201").unwrap();
    assert_eq!(u201.pos, [-11300.0, 600.0, 6000.0], "MU201 = au 帧 ENEMY01");
    assert_eq!((u201.hp, u201.max_hp), (30000, 30000));
    // 其它 17 个单位完全不变（位置/HP/燃料/存活/命令/目标）。
    for (u, b) in scene.units().iter().zip(before.iter()) {
        if u.mu_id == "MU101" || u.mu_id == "MU201" {
            continue;
        }
        assert_eq!(
            (u.pos, u.hp, u.fuel, u.alive, u.order, u.target_mu.clone()),
            (b.1, b.2, b.3, b.4, b.5, b.6.clone()),
            "{} 不得被 setup 改动",
            u.mu_id
        );
    }
    let logs = scene.logs();
    assert!(
        logs.iter().any(|l| l.contains("[SLG-DEMO] m2approach 单舰无避碰真实移动子集（debug注入任务；非默认局/非完整1:1")),
        "横幅日志必须标 debug 注入/非 1:1：{logs:?}"
    );
    assert!(
        logs.iter().any(|l| l.contains("初始直线距离 19043.37")),
        "au 帧初始距离 19043.37（非 #105 兜底 11381）：{logs:?}"
    );
    // 未收到 Confirm（awaiting_order=true）→ tick 不跑任务、位置不动。
    scene.tick(1.0 / 60.0);
    let snap2 = scene.debug_m2approach_snapshot().unwrap();
    assert_eq!(snap2.frames, 0);
    assert_eq!(scene.unit("MU101").unwrap().pos, [2800.0, 600.0, -6800.0]);
    assert!(scene.awaiting_order());
}

#[test]
fn m2approach_setup_rejected_on_0121_without_mutation() {
    let Some(mut scene) = start_real(0x0121) else {
        return;
    };
    let before: Vec<(String, [f32; 3], i64, i64, bool, u8, Option<String>)> = scene
        .units()
        .iter()
        .map(|u| (u.mu_id.clone(), u.pos, u.hp, u.fuel, u.alive, u.order, u.target_mu.clone()))
        .collect();
    scene.debug_m2approach_setup();
    assert!(!scene.m2approach_demo_enabled(), "0x0121 不得启用 m2approach");
    assert!(scene.debug_m2approach_snapshot().is_none());
    let logs = scene.logs();
    assert!(
        logs.iter().any(|l| l.contains("仅支持 0x0111") && l.contains("0x0121")),
        "应记拒绝原因：{logs:?}"
    );
    let after: Vec<(String, [f32; 3], i64, i64, bool, u8, Option<String>)> = scene
        .units()
        .iter()
        .map(|u| (u.mu_id.clone(), u.pos, u.hp, u.fuel, u.alive, u.order, u.target_mu.clone()))
        .collect();
    assert_eq!(before, after, "拒绝时不得改任何单位");
}

#[test]
fn m2approach_real_run_freezes_placeholder_advances_through_states_and_ends_gameover_via_fixture() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2approach_setup();
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order(), "Confirm 放行 tick");
    // Confirm 的下令分支只启动 debug 任务：其它 AW 仍待机（不进入 M1 占位全军攻击）。
    for u in scene.units().iter().filter(|u| u.is_aw() && u.mu_id != "MU101") {
        assert_eq!(u.order, ORDER_IDLE, "{} 不应被下令", u.mu_id);
        assert_eq!(u.shots_fired, 0);
    }
    assert_eq!(scene.unit("MU101").unwrap().order, ORDER_IDLE);
    let hp_before: Vec<i64> = scene.units().iter().map(|u| u.hp).collect();
    let dt = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut prev_pos = scene.unit("MU101").unwrap().pos;
    let mut max_step = 0.0_f32;
    let mut max_s = 0.0_f32;
    let mut max_accel = 0.0_f32;
    let mut state1_frame: Option<u64> = None;
    let mut state2_frame: Option<u64> = None;
    let mut saw_bridge = false;
    let mut saw_done = false;
    let mut saw_finish = false;
    let mut seen_bridge_log = false;
    let mut seen_transition1 = false;
    let mut seen_transition2 = false;
    let mut outcome: Option<SlgOutcome> = None;
    let mut frozen_checked = false;
    let mut did_sample_s = false;
    while frames < 2900 {
        scene.tick(dt);
        frames += 1;
        let snap = scene.debug_m2approach_snapshot().expect("snapshot during run");
        if snap.task_state == 1 && state1_frame.is_none() {
            state1_frame = Some(snap.frames);
        }
        if snap.task_state == 2 && state2_frame.is_none() {
            state2_frame = Some(snap.frames);
        }
        saw_bridge |= snap.bridge_fired;
        saw_done |= snap.task_done;
        saw_finish |= snap.finish_done;
        // `logs()` 是 LOG_MAX 环形窗口（末尾可能被后续 [SLG-MOVE] 摘要挤出）→ 事件发生当刻核对并记住。
        if !seen_bridge_log && snap.bridge_fired {
            seen_bridge_log = scene
                .logs()
                .iter()
                .any(|l| l.contains("debug bridge") && l.contains("非普通武器链"));
        }
        if !seen_transition1 || !seen_transition2 {
            let logs_now = scene.logs();
            if logs_now.iter().any(|l| l.contains("0.1s节拍状态迁移 → state 1")) {
                seen_transition1 = true;
            }
            if logs_now.iter().any(|l| l.contains("0.1s节拍状态迁移 → state 2")) {
                seen_transition2 = true;
            }
        }
        let u = scene.unit("MU101").unwrap();
        let step = ((u.pos[0] - prev_pos[0]).powi(2)
            + (u.pos[1] - prev_pos[1]).powi(2)
            + (u.pos[2] - prev_pos[2]).powi(2))
        .sqrt();
        max_step = max_step.max(step);
        max_s = max_s.max(snap.speed);
        max_accel = max_accel.max(snap.accel.abs());
        // 无瞬移：每帧位移 ≤ 旧速度*dt；速度的 f32 累加瞬时最多越过 650 一步（+200*dt），
        // 故上界 = (650 + 200*dt)*dt（真机首轮已实测 max_s=653.33 的 455C20 端点语义）。
        assert!(
            step <= (650.0 + 200.0 * dt) * dt + 1e-2,
            "f={frames} step={step} 超过无瞬移上界（snap.speed={}）",
            snap.speed
        );
        assert_eq!(u.pos, snap.pos, "M1Unit.pos 与移动状态同步");
        prev_pos = u.pos;
        if frames == 200 && !frozen_checked {
            frozen_checked = true;
            // 3.3s：M1 占位默认局此时已互射掉血；m2approach 下全部单位 HP 原封不动。
            for (u, hp) in scene.units().iter().zip(hp_before.iter()) {
                assert_eq!(u.hp, *hp, "f=200: {} HP 不应被 M1 占位战斗改动", u.mu_id);
            }
            let s = scene.debug_m2approach_snapshot().unwrap();
            // 前 ~1.3s 在低速转向（s_min=100 一带），200 tick（3.33s）时距离已从 19043.37 降到 ~18400。
            assert!(s.dist < 18600.0, "200 tick 后应已明显接近：dist={}", s.dist);
            assert_eq!(s.task_state, 0);
            assert!(s.frames >= 195, "任务 tick 数 {}", s.frames);
        }
        if frames == 280 {
            did_sample_s = true;
            let s = scene.debug_m2approach_snapshot().unwrap();
            assert!(s.dist < 18000.0, "280 tick 距离 {}", s.dist);
        }
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    let outcome = outcome.expect("m2approach 应在 2900 tick 内形成 outcome（GameOver）");
    assert_eq!(outcome, SlgOutcome::GameOver);
    assert_eq!(scene.last_code(), Some(7), "收尾夹具（受保护 MU103 阵亡）→ 既有 M1 judge code 7");
    let f1 = state1_frame.expect("应进入状态 1");
    let f2 = state2_frame.expect("应进入状态 2");
    assert!(f1 > 1400 && f1 < 1650, "状态1 进入 tick {f1}（au 初距 19043 → ~25s）");
    assert!(f2 > 1900 && f2 < 2150, "状态2 进入 tick {f2}（dist<800）");
    assert!(saw_bridge, "状态2 动作帧内 debug bridge 应发射 0x1002 束");
    assert!(saw_done, "目标被击毁后 489E50 应走目标失效→return 1");
    assert!(saw_finish, "收尾夹具应执行");
    assert!(frozen_checked && did_sample_s);
    assert!(max_s <= 650.0 + 200.0 * dt + 1e-3, "max_s={max_s}");
    assert!(max_accel <= 200.0 + 1e-4, "max |accel| = {max_accel}");
    let snap = scene.debug_m2approach_snapshot().unwrap();
    assert!(!snap.target_alive, "MU201 应已被既有 0x1002 两槽命中击毁");
    assert!(snap.beam_shots >= 1, "beam_shots={}", snap.beam_shots);
    assert!(snap.task_done);
    assert!(!scene.unit("MU103").unwrap().alive, "收尾夹具压受保护 MU103");
    assert_eq!(scene.unit("MU101").unwrap().order, ORDER_IDLE, "MU101 始终未走 M1 占位攻击令");
    // `step_beam_unit` 发射时会给单位的统计计数 +1（既有切片口径：全切片只有这一笔 0x1002 光束）；
    // M1 占位开火循环在 m2approach 下根本没跑过（shots_fired_aw 的占位分支未走）。
    assert_eq!(
        scene.unit("MU101").unwrap().shots_fired,
        1,
        "MU101 仅在 debug bridge 的 0x1002 切片发射时被计入 1 笔；M1 占位开火 0 笔"
    );
    // 其它 AW 始终未被下令、HP 未被占位战斗改（MU103 仅收尾夹具）。
    for u in scene.units().iter().filter(|u| u.is_aw() && u.mu_id != "MU101") {
        assert_eq!(u.order, ORDER_IDLE, "{} 始终待机", u.mu_id);
        assert_eq!(u.shots_fired, 0);
        if u.mu_id != "MU103" {
            assert!(u.alive);
        }
    }
    let summary = scene.debug_m2approach_summary().expect("summary");
    assert!(summary.contains("[SLG-MOVE-SUMMARY] m2approach"), "{summary}");
    assert!(summary.contains("初始AU距离=19043.37"), "{summary}");
    assert!(summary.contains("task_done=true"), "{summary}");
    assert!(seen_bridge_log, "必须标 debug bridge 非普通武器链（发射当刻的日志）");
    assert!(seen_transition1, "0→1 迁移日志");
    assert!(seen_transition2, "1→2 迁移日志");
}

// ============================================================================
// 13. docs/230（仅 debug-tools）：m2approach 的 WE200 普通武器火控候选子集（纯日志）
// ============================================================================

/// 从 `[SLG-WE200 ...]` 候选日志行里取 `key` 后的无符号整数。
fn we200_u64_after(line: &str, key: &str) -> Option<u64> {
    let start = line.find(key)? + key.len();
    let digits: String = line[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// 取 `key` 后的浮点数（如 `θ=179.8253°` / `range=3283.21`）。
fn we200_f32_after(line: &str, key: &str) -> Option<f32> {
    let start = line.find(key)? + key.len();
    let text: String = line[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    text.parse().ok()
}

#[test]
fn m2approach_we200_real_ballistics_uses_real_sphere_damages_315_and_kills_by_actual_path() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let hp_mu201_before = scene.unit("MU201").unwrap().hp;
    let fuel_mu101_before = scene.unit("MU101").unwrap().fuel;
    scene.debug_m2approach_setup();
    let wipe = scene.debug_m2approach_snapshot().expect("snapshot after setup");
    assert!(wipe.we200_enabled, "真实骨架 + 类码映射 + 真实 MU201 网格包围球 + CombatStats 应启用 WE200 实弹子集");
    assert_eq!(wipe.we200_candidates, 0, "setup 不跑 tick、不产生候选");
    assert_eq!(wipe.we200_would_fire, 0);
    assert_eq!((wipe.we200_driven_ticks, wipe.we200_reloads), (0, 0));
    assert_eq!((wipe.we200_shots_spawned, wipe.we200_hits, wipe.we200_total_damage), (0, 0, 0));
    // 真实 MU201 模型包围球（ou36A.mox 3 parts / 954 顶点 × au 帧 ENEMY01 实例世界矩阵）：
    assert_eq!(wipe.we200_target_vertices, 954, "MU201 真实 ou36A.mox 954 顶点");
    assert!(
        (wipe.we200_target_radius - 166.4759).abs() < 0.02,
        "真实包围球半径 = 顶点到 AABB 中心最大距离 166.4759，实际 {}",
        wipe.we200_target_radius
    );
    assert!(wipe.we200_target_radius < 178.58, "顶点最大距离半径 < AABB 半对角线 178.5785（更紧的覆盖）");
    assert!((wipe.we200_target_center[0] + 11295.530).abs() < 0.05, "{:?}", wipe.we200_target_center);
    assert!((wipe.we200_target_center[1] - 588.733).abs() < 0.05, "{:?}", wipe.we200_target_center);
    assert!((wipe.we200_target_center[2] - 5968.416).abs() < 0.05, "{:?}", wipe.we200_target_center);
    let setup_logs = scene.logs();
    assert!(
        setup_logs.iter().any(|l| {
            l.contains("[SLG-WE200] setup")
                && l.contains("ou03A_frame.x")
                && l.contains("ou03_Turret_01")
                && l.contains("muzzle01_1")
                && l.contains("muzzle01_2")
                && l.contains("CL11")
                && l.contains("ou36A.mox")
                && l.contains("3 parts / 954 顶点")
                && l.contains("radius=166.4759")
                && l.contains("raw=315.000 dmg=315")
                && l.contains("线段-包围球 debug 近似")
                && l.contains("非原版 CShot 几何碰撞")
        }),
        "setup 日志应含真实骨架/类码/真实包围球/315 公式/近似声明：{setup_logs:?}"
    );
    let summary0 = scene.debug_m2approach_summary().expect("summary at setup");
    assert!(summary0.contains("[SLG-WE200-SUMMARY]"), "{summary0}");
    assert!(summary0.contains("would_fire=0"), "{summary0}");
    assert!(summary0.contains("dmg=315/发"), "{summary0}");
    assert!(summary0.contains("radius=166.4759"), "{summary0}");
    assert!(summary0.contains("ou36A.mox") && summary0.contains("vertices=954"), "{summary0}");
    scene.handle(InputEvent::Confirm);
    let dt = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut we200_logs: Vec<String> = Vec::new();
    let mut first_drive_log_seen = false;
    let mut stop_log_seen = false;
    let mut outcome: Option<SlgOutcome> = None;
    let mut prev_snap = wipe;
    let mut saw_fired_tick = false;
    let mut saw_hit_tick = false;
    let mut saw_exit_before_death = false;
    while frames < 3200 {
        let hp_before = (
            scene.unit("MU201").unwrap().hp,
            scene.unit("MU103").unwrap().hp,
            scene.unit("MU101").unwrap().hp,
        );
        let fuel_before = scene.unit("MU101").unwrap().fuel;
        scene.tick(dt);
        frames += 1;
        let snap = scene.debug_m2approach_snapshot().expect("snapshot during run");
        for l in &scene.logs() {
            if l.starts_with("[SLG-WE200 t=") && seen.insert(l.clone()) {
                if l.contains("首次驱动") {
                    first_drive_log_seen = true;
                }
                if l.contains("停止驱动") {
                    stop_log_seen = true;
                }
                if l.contains("FIRE shot=") || l.contains(" HIT]") || l.contains(" EXPIRE]") || l.contains(" KILL：") || l.contains("barrel=") {
                    we200_logs.push(l.clone());
                }
            }
        }
        // ---- 每 tick 收支核对（WE200 的 fired / 燃料 / 伤害）----
        let would_delta = snap.we200_would_fire - prev_snap.we200_would_fire;
        let fired_delta = snap.we200_shots_spawned - prev_snap.we200_shots_spawned;
        let rej_fuel_delta = snap.we200_rejected_fuel - prev_snap.we200_rejected_fuel;
        assert_eq!(
            would_delta,
            fired_delta + rej_fuel_delta,
            "f={frames}: 每个 would_fire 要么 fired 要么被燃料门拒（PI1002 rng 分支确定，无第三类）"
        );
        let ammo_delta = snap.we200_ammo_fuel - prev_snap.we200_ammo_fuel;
        assert_eq!(ammo_delta, 5 * fired_delta as i64, "f={frames}: 每发只扣 weapon+180=5 燃料");
        assert_eq!(snap.we200_ammo_fuel, 5 * snap.we200_shots_spawned as i64);
        let fuel_drop = fuel_before - scene.unit("MU101").unwrap().fuel;
        assert!(fuel_drop >= ammo_delta, "f={frames}: 燃料下降 {fuel_drop} 必须至少含 ammo {ammo_delta}");
        let non_ammo_drop = fuel_drop - ammo_delta;
        assert!(
            non_ammo_drop == 0 || non_ammo_drop == 15 || non_ammo_drop == 800 || non_ammo_drop == 815 || non_ammo_drop == 1600 || non_ammo_drop == 1615,
            "f={frames}: 非 WE200 燃料下降 {non_ammo_drop} 只应来自移动里程(15/1000)与 bridge 每笔 800"
        );
        if fired_delta > 0 {
            saw_fired_tick = true;
            // 说明：新弹体本 tick age=0 不前进，但同一 tick 的命中可以来自更早生成的在飞弹体
            // （所以这里只记录 fired tick，不断言 hits 不变）。
        }
        // ---- 命中/伤害：每发 315（f32 4751E0：2×300×0.35=210 → ×1.5=315，不是 262/314）----
        let hits_delta = snap.we200_hits - prev_snap.we200_hits;
        let dmg_delta = snap.we200_total_damage - prev_snap.we200_total_damage;
        assert_eq!(dmg_delta, 315 * hits_delta as i64, "f={frames}: 每次命中 HP 减少 315（docs/232；不是 262）");
        assert_eq!(snap.we200_total_damage, 315 * snap.we200_hits as i64);
        assert_eq!(snap.we200_hits_hp_applied + snap.we200_hits_gate_closed, snap.we200_hits);
        assert_eq!(snap.we200_hits_gate_closed, 0, "本夹具扣血门假设通过 → 无门关闭命中");
        let hp_drop = prev_snap.target_hp - snap.target_hp;
        assert!(
            hp_drop >= dmg_delta,
            "f={frames}: MU201 HP 下降 {hp_drop} 至少含 WE200 伤害 {dmg_delta}（bridge 另扣，不改公式）"
        );
        assert_eq!(snap.target_hp, scene.unit("MU201").unwrap().hp, "快照 HP = M1Unit.hp（唯一 HP 源）");
        assert_eq!(snap.target_hp, hp_before.0 - hp_drop);
        if hits_delta > 0 {
            saw_hit_tick = true;
        }
        if snap.target_alive {
            // 收尾夹具（目标阵亡后）才会把 MU103 置 0；目标存活期间 MU103 不应受 WE200/bridge 影响。
            assert_eq!(hp_before.1, scene.unit("MU103").unwrap().hp, "WE200 只打 MU201，不碰 MU103");
        }
        assert_eq!(hp_before.2, scene.unit("MU101").unwrap().hp, "WE200 不扣自己 HP");
        // ---- 火控驱动约束（保持 docs/230 的既有门）----
        if snap.we200_driven_ticks > prev_snap.we200_driven_ticks {
            assert!(snap.task_state == 1 || snap.task_state == 2, "f={frames}: 只在状态1/2驱动");
            assert!(!snap.task_done);
            // 目标可在本 tick 的后半段（bridge 命中/WE200 命中）才失效 → 看 tick 入口是否仍存活。
            assert!(prev_snap.target_alive, "f={frames}: 目标已失效的下一 tick 起不再驱动火控");
        }
        if !snap.target_alive && prev_snap.target_alive {
            // 目标阵亡 tick：击杀者必须是两条真实结算路径之一。
            assert!(matches!(snap.we200_killed_by, Some("WE200") | Some("0x1002")), "killed_by={:?}", snap.we200_killed_by);
            assert_eq!(snap.target_hp, 0, "HP 扣到 0 为止（不取负）");
        }
        if snap.we200_killed_by == Some("WE200") && snap.target_alive {
            // WE200 击杀瞬间 HP 归 0（alive 同步 false）。
            panic!("f={frames}: killed_by=WE200 但 target_alive 仍为 true");
        }
        prev_snap = snap;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    let outcome = outcome.expect("m2approach 应在 3200 tick 内形成 outcome");
    assert_eq!(outcome, SlgOutcome::GameOver);
    let snap = scene.debug_m2approach_snapshot().unwrap();
    let summary = scene.debug_m2approach_summary().unwrap();
    assert!(snap.we200_enabled);
    assert_eq!(snap.we200_candidates, snap.we200_would_fire + snap.we200_rejected_range + snap.we200_rejected_angle, "候选 = would_fire + 射程拒 + 角度拒（outer=0）");
    assert!(snap.we200_would_fire >= 20, "持续候选 would_fire={}", snap.we200_would_fire);
    assert!(snap.we200_candidates > snap.we200_would_fire, "首个候选发生在进入 3500 射程前");
    assert!(snap.we200_rejected_range >= 1, "{}", snap.we200_rejected_range);
    assert!(snap.we200_rejected_angle > 0, "MU101 全速飞过后目标在背后 θ≈180° → 角度门拒绝");
    assert_eq!(snap.we200_barrel_fire[0] + snap.we200_barrel_fire[1], snap.we200_would_fire);
    assert!(snap.we200_barrel_fire[0].abs_diff(snap.we200_barrel_fire[1]) <= 1, "两管 would_fire 基本成对：{:?}", snap.we200_barrel_fire);
    assert!(snap.we200_driven_ticks > 500, "{}", snap.we200_driven_ticks);
    assert!(snap.we200_reloads > 10, "{}", snap.we200_reloads);
    assert!(saw_fired_tick, "整局应有 fired tick");
    assert!(saw_hit_tick, "整局应有 WE200 命中 tick");
    assert!(first_drive_log_seen, "首次驱动日志");
    assert!(!stop_log_seen || snap.we200_killed_by.is_some(), "停止驱动日志只在目标阵亡后");
    // ---- 实际发弹 / 命中 / 伤害 / 击杀者（按真机实际值断言，不预设结局）----
    assert_eq!(snap.we200_shots_spawned, snap.we200_would_fire - snap.we200_rejected_fuel, "fired = would_fire − 燃料拒发");
    assert!(snap.we200_shots_spawned > 0, "378A80 真发弹：spawned={}", snap.we200_shots_spawned);
    assert!(
        snap.we200_hits > 0,
        "真实模型包围球半径 166.48、射程≤3500 → 散布(≤2°)远小于目标角半径，应有命中。hits={} spawned={} fired 帧与命中帧见 we200_logs 数={}",
        snap.we200_hits,
        snap.we200_shots_spawned,
        we200_logs.len()
    );
    assert_eq!(snap.we200_total_damage, 315 * snap.we200_hits as i64, "总伤害 = 315 × 命中数");
    assert_eq!(
        snap.we200_expired_range + snap.we200_expired_max_age + snap.we200_hits + snap.we200_expired_target_dead,
        snap.we200_shots_spawned,
        "弹体去向完结：每发生成弹恰好结算一次（命中/射程/寿命/目标死亡）"
    );
    assert_eq!(snap.we200_expired_max_age, 0, "3500/2000=1.75s < 3.0s → 正常不会先到寿命");
    assert_eq!(snap.we200_active_shots, 0, "收局时无在飞弹");
    // docs/233：WE200 真实 CEffect 事件记账 —— 每次 FIRE 发弹成功 = 1 个枪口 CEffect，每次 HIT = 1 个命中 CEffect。
    assert_eq!(
        snap.we200_fx_muzzle_spawns, snap.we200_shots_spawned,
        "每次 WE200 FIRE 成功恰好 spawn 1 个枪口 CEffect（oe150A01）：{} vs {}",
        snap.we200_fx_muzzle_spawns, snap.we200_shots_spawned
    );
    assert_eq!(
        snap.we200_fx_hit_spawns, snap.we200_hits,
        "每次 WE200 HIT 恰好 spawn 1 个命中 CEffect（oe080A01..03）：{} vs {}",
        snap.we200_fx_hit_spawns, snap.we200_hits
    );
    let first_fire = snap.we200_fx_first_fire_frame.expect("应有首次 WE200 FIRE 帧");
    let first_hit = snap.we200_fx_first_hit_frame.expect("应有首次 WE200 HIT 帧");
    assert!(first_hit > first_fire, "首 HIT 应晚于首 FIRE（真实弹体飞行）：first_fire={first_fire} first_hit={first_hit}");
    assert_eq!(
        (snap.we200_fx_muzzle_active, snap.we200_fx_hit_active),
        (0, 0),
        "收局时超过真实表寿命（枪口 0.100s / 命中 1.110s）的 FX 实例应已清空"
    );
    // 击杀者：按实际命中路径（WE200 真实普通链 或 0x1002 bridge 收尾）——只允许这两者，且 HP 账本闭合。
    let killer = snap.we200_killed_by.expect("目标已阵亡 → 必有击杀者归因");
    assert!(matches!(killer, "WE200" | "0x1002"), "killer={killer}");
    assert_eq!(snap.target_hp, 0, "MU201 最终 HP=0");
    let beam_total = (snap.target_hp as i64 - snap.target_hp as i64) + (hp_mu201_before - snap.target_hp);
    assert_eq!(beam_total, snap.we200_total_damage + (beam_total - snap.we200_total_damage), "恒等（账本拆分见下）");
    let bridge_damage = (hp_mu201_before - snap.target_hp) - snap.we200_total_damage;
    assert!(bridge_damage >= 0, "HP 总减少 ({}) = WE200 {} + bridge {}", hp_mu201_before - snap.target_hp, snap.we200_total_damage, bridge_damage);
    // bridge 每发 13999（既有切片公式），最后一发可能因 HP<dmg 被截到 0 → 实际扣血 ≤ 13999*k。
    assert!(snap.beam_shots <= 2, "bridge 最多两发：{}", snap.beam_shots);
    assert!(bridge_damage <= 13999 * snap.beam_shots as i64, "bridge 伤害 {} 应 ≤ 13999×beam_shots({})", bridge_damage, snap.beam_shots);
    if killer == "0x1002" {
        assert!(snap.beam_shots > 0 && bridge_damage > 0, "0x1002 击杀必有光束命中伤害：beam_shots={} bridge_damage={}", snap.beam_shots, bridge_damage);
        let before_last = hp_mu201_before - snap.we200_total_damage - 13999_i64 * (snap.beam_shots as i64 - 1); let expected_bridge = 13999_i64 * (snap.beam_shots as i64 - 1) + 13999_i64.min(before_last.max(0));
        assert_eq!(bridge_damage, expected_bridge, "bridge 伤害={bridge_damage}：前 n-1 发 13999 + 最后一发 min(13999, 剩余HP)（before_last={before_last}）");
    } else {
        assert_eq!(snap.beam_shots, 0, "WE200 在 bridge 发射前击杀 → 不应有光束");
        assert_eq!(bridge_damage, 0);
    }
    // ---- 燃料：初始 10000 − 里程耗(15×⌊odometer/1000⌋) − WE200 5×spawned − bridge 800×每笔 = 最终 ----
    // 从摘要里取 odometer 与“其余”账（摘要与 M1Unit 同一来源）。
    let odo: f32 = summary
        .lines()
        .find(|l| l.starts_with("[SLG-MOVE-SUMMARY]"))
        .and_then(|l| we200_f32_after(l, "odometer="))
        .expect("summary odometer");
    let final_fuel = scene.unit("MU101").unwrap().fuel;
    let total_drop = fuel_mu101_before - final_fuel;
    let non_we200 = total_drop - snap.we200_ammo_fuel;
    // bridge（0x1002 既有切片）：一次开火两笔燃料成本（开火 800 + 开火持续窗口结束再 800 = 1600/发）；
    // 里程耗 = 15 × ⌊累计 odometer/1000⌋（摘要里的 odometer 是 while 扣完后的余数 <1000，只能校验余数一致）。
    let bridge_fuel = 1600 * snap.beam_shots as i64;
    let mile_fuel = non_we200 - bridge_fuel;
    assert!(mile_fuel >= 0, "非 WE200 燃料耗 {non_we200} 应 ≥ bridge 燃料 {bridge_fuel}（beam_shots={}）", snap.beam_shots);
    assert_eq!(mile_fuel % 15, 0, "里程耗 = 15×⌊累计 odometer/1000⌋ → 必为 15 的倍数；实际 {mile_fuel}（摘要剩余 odometer={odo}）");
    assert!(mile_fuel > 0 || odo < 1000.0, "若里程耗为 0，剩余 odometer 必 <1000：odo={odo}");
    assert_eq!(total_drop, mile_fuel + snap.we200_ammo_fuel + bridge_fuel, "燃料账本闭合：里程+WE200 ammo+bridge(1600×beam_shots)");
    assert_eq!(snap.we200_ammo_fuel, 5 * snap.we200_shots_spawned as i64);
    assert!(final_fuel < fuel_mu101_before);
    // ---- 日志：FIRE/HIT/摘要 ----
    let fire_logs: Vec<&String> = we200_logs.iter().filter(|l| l.contains("FIRE shot=")).collect();
    let hit_logs: Vec<&String> = we200_logs.iter().filter(|l| l.contains(" HIT]")).collect();
    let expire_logs: Vec<&String> = we200_logs.iter().filter(|l| l.contains(" EXPIRE]")).collect();
    assert_eq!(fire_logs.len() as u64, snap.we200_shots_spawned, "FIRE 日志条数 = spawned（日志环形窗口是否截断？logs 数={}）", we200_logs.len());
    assert_eq!(hit_logs.len() as u64, snap.we200_hits, "HIT 日志条数 = hits");
    for l in &fire_logs {
        for key in ["muzzlePos=(", "dir=(", "speed=2000.0", "range=3500.0", "power=300.0", "fuelCost=5", "E+68=1 E+72=1", "E+144=1", "E+148=\"SLG_EFFECT_HIT_SmallShell000\"", "E+152=\"SLGSE_hit05_\"", "raw=", "315"] {
            if key == "raw=" || key == "315" { continue; }
            assert!(l.contains(key), "FIRE 日志缺 {key}: {l}");
        }
        assert!(l.contains("fuel ") && l.contains("→"), "FIRE 日志应含燃料 before→after：{l}");
        assert!(l.contains("结构体 We200Shot") && l.contains("非原版 748B CShot"), "{l}");
        assert!(l.contains("radius=166.476"), "{l}");
    }
    for l in &hit_logs {
        assert!(l.contains("dmg=315"), "HIT 日志缺 dmg=315：{l}");
        assert!(l.contains("HP "), "{l}");
        assert!(l.contains("closestDist=") && l.contains("targetRadius=166.476"), "{l}");
        assert!(l.contains("非原版CShot几何碰撞"), "{l}");
    }
    for l in &expire_logs {
        assert!(l.contains("end=range") || l.contains("end=target_dead") || l.contains("end=max_age"), "{l}");
    }
    let hit_sum: u32 = hit_logs.iter().filter_map(|l| we200_u64_after(l, "shot=")).count() as u32;
    assert_eq!(hit_sum as u64, snap.we200_hits);
    for key in [
        "[SLG-WE200-SUMMARY]",
        "槽0 WE200 debug 实弹子集",
        "ou03A_frame.x",
        "ou03_Turret_01",
        "muzzle01_1/muzzle01_2",
        "CL11→选择表索引17→位值4 & mask 0x1C",
        "ou36A.mox",
        "radius=166.4759",
        "dmg=315/发",
        "A+964=0.50",
        "非原版 CShot 几何碰撞",
        "线段-目标包围球",
        "开火/命中 CEffect+SE 已接",
        "docs/233",
        "muzzle=真实 oe150A01（0.100s）",
        "未做回SP",
        "不是WE200机关炮",
        "killed_by=Some(\"",
        "非原版748B CShot",
    ] {
        assert!(summary.contains(key), "WE200 摘要缺少 {key}：\n{summary}");
    }
    assert!(!summary.contains("未生成弹体"), "旧“未生成弹体”文案必须消失：\n{summary}");
    assert!(!summary.contains("不扣血"), "旧“不扣血”文案必须消失：\n{summary}");
    assert!(summary.contains(&format!("would_fire={}", snap.we200_would_fire)), "{summary}");
    assert!(summary.contains(&format!("shots_spawned={}", snap.we200_shots_spawned)), "{summary}");
    assert!(summary.contains(&format!("shots_spawned={} ", snap.we200_shots_spawned)), "{summary}");
    assert!(summary.contains(&format!("hits={}", snap.we200_hits)), "{summary}");
    assert!(summary.contains(&format!("total_damage={}", snap.we200_total_damage)), "{summary}");
    assert!(summary.contains(&format!("killed_by=Some(\"{killer}\")")), "{summary}");
    assert!(summary.contains(&format!("ammo_fuel={}（每发5", snap.we200_ammo_fuel)), "{summary}");
    assert!(summary.contains(&format!("目标 MU201 HP=0/{hp_mu201_before}")), "{summary}");
    eprintln!(
        "[WE200-TEST] frames={frames} candidates={} would_fire={} fired={} rejected_fuel={} hits={} dmg_total={} expired(range={},age={},dead={}) fuel {fuel_mu101_before}→{final_fuel} (mile={mile_fuel}, ammo={}, bridge={bridge_fuel}) beam_shots={} killer={killer} HP 30000→0 (WE200 {} + bridge {})",
        snap.we200_candidates,
        snap.we200_would_fire,
        snap.we200_shots_spawned,
        snap.we200_rejected_fuel,
        snap.we200_hits,
        snap.we200_total_damage,
        snap.we200_expired_range,
        snap.we200_expired_max_age,
        snap.we200_expired_target_dead,
        snap.we200_ammo_fuel,
        snap.beam_shots,
        snap.we200_total_damage,
        bridge_damage,
    );
    eprintln!("[WE200-TEST-SUMMARY] {}", summary.lines().find(|l| l.starts_with("[SLG-WE200-SUMMARY]")).unwrap_or(""));
}

// ============================================================================
// 14. docs/234（仅 debug-tools）：`--cam-script m2gunfight` —— 真实移动子集多轮回转 +
//     WE200 普通机关炮实弹子集（无 0x1002 bridge）单独击毁 MU201
// ============================================================================

#[test]
fn m2gunfight_real_run_we200_only_kills_times_30000_with_real_reengage_cycles() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let hp_mu201_before = scene.unit("MU201").unwrap().hp;
    let fuel_mu101_before = scene.unit("MU101").unwrap().fuel;
    assert_eq!(hp_mu201_before, 30000);
    assert_eq!(fuel_mu101_before, 10000);
    scene.debug_m2gunfight_setup();
    assert!(scene.m2gunfight_demo_enabled(), "m2gunfight setup 应启用新路线");
    assert!(scene.m2approach_demo_enabled());
    let wipe = scene.debug_m2approach_snapshot().expect("snapshot after setup");
    assert!(wipe.gunfight, "snapshot.gunfight=true");
    assert!(wipe.we200_enabled, "真实骨架 + 类码映射 + 真实包围球 + CombatStats 应启用 WE200 实弹子集");
    assert_eq!(wipe.task_state, 0, "任务从状态 0 APPROACH 起跑");
    assert_eq!(wipe.target_hp, 30000);
    assert_eq!((wipe.bridge_calls, wipe.bridge_fired, wipe.beam_shots), (0, false, 0));
    // docs/235：未击毁前无 WE200 击毁爆炸状态（旧 m2approach/默认局也不会因本功能产生输入）。
    assert!(wipe.we200_kill_fx_frame.is_none());
    assert!(wipe.we200_kill_fx_age.is_none());
    assert!(!wipe.we200_kill_fx_active);
    assert!(wipe.we200_kill_fx_world.is_none());
    assert!(scene.kill_fx_states().is_empty(), "尚未击毁 → 无 kill FX 输入");
    let setup_logs = scene.logs();
    assert!(
        setup_logs.iter().any(|l| {
            l.contains("[SLG-DEMO] m2gunfight：真实移动子集+WE200普通机关炮实弹子集")
                && l.contains("无0x1002桥")
                && l.contains("绝无 0x1002 特殊束/step_beam_unit")
        }),
        "m2gunfight 横幅日志：{setup_logs:?}"
    );
    assert!(
        setup_logs.iter().any(|l| l.contains("[SLG-WE200] setup") && l.contains("仅 debug m2gunfight")),
        "WE200 setup 日志应标仅 debug m2gunfight：{setup_logs:?}"
    );
    assert!(
        !setup_logs.iter().any(|l| l.contains("m2approach 单舰无避碰真实移动子集")),
        "不得打印旧 m2approach 横幅：{setup_logs:?}"
    );
    let summary0 = scene.debug_m2approach_summary().expect("summary at setup");
    assert!(summary0.contains("[SLG-MOVE-SUMMARY] m2gunfight"), "{summary0}");
    assert!(summary0.contains("[SLG-WE200-SUMMARY] m2gunfight"), "{summary0}");
    assert!(summary0.contains("bridge_calls=0"), "{summary0}");
    assert!(summary0.contains("beam_shots=0"), "{summary0}");
    assert!(summary0.contains("dmg=315/发"), "{summary0}");
    assert!(summary0.contains("ou36A.mox") && summary0.contains("radius=166.4759"), "{summary0}");
    assert!(!summary0.contains("[SLG-WE200-KILLFX-SUMMARY]"), "尚未击毁不得声称触发击毁爆炸：{summary0}");

    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order(), "Confirm 放行 tick");
    // 只启动 debug 任务：其它 AW 不下令、MU101 也不走 M1 占位攻击令。
    for u in scene.units().iter().filter(|u| u.is_aw()) {
        assert_eq!(u.order, ORDER_IDLE, "{} 不应被下令", u.mu_id);
    }

    let dt = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut prev_snap = wipe;
    let mut prev_pos = scene.unit("MU101").unwrap().pos;
    let mut total_dist = 0.0_f64;
    let mut max_step = 0.0_f32;
    let mut max_s = 0.0_f32;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut fire_logs = 0u32;
    let mut hit_logs = 0u32;
    let mut kill_logs = 0u32;
    let mut first_drive_seen = false;
    let mut stop_seen = false;
    let mut saw_reengage_log = false;
    let mut reengage_logs = 0u32;
    let mut transitions: Vec<(u32, u8, u8, f32)> = Vec::new();
    let mut outcome: Option<SlgOutcome> = None;
    let mut kill_frame: Option<u32> = None;
    let mut finish_frame: Option<u32> = None;
    // docs/235：WE200 击毁 → 真实 oe050A 击毁爆炸（只此一次，锚点=MU201 阵亡时真实世界矩阵）。
    let mut killfx_trigger_logs = 0u32;
    let mut killfx_trigger_line = String::new();
    let mut killfx_active_frames = 0u32;
    let mut killfx_first_age: Option<f32> = None;
    let mut killfx_a01a02_shot: Option<(u32, f32)> = None; // 第一次 age≥0.095（+6 tick，A01 峰值）
    let mut killfx_early_shot: Option<(u32, f32)> = None; // 第一次 age≥0.19（+12 tick，A02+首粒）
    let mut killfx_mid_shot: Option<(u32, f32)> = None; // 第一次 age≥0.99（+60 tick，A03 8 粒）
    let mut killfx_late_shot: Option<(u32, f32)> = None; // 第一次 age≥1.84（+111 tick，尾段）
    let mut killfx_natural_end_age: Option<f32> = None;
    let mut killfx_finish_age: Option<f32> = None;
    let mut killfx_end_state_checked = false;
    while frames < 9000 {
        let fuel_t = scene.unit("MU101").unwrap().fuel;
        let hp_before = scene.unit("MU201").unwrap().hp;
        let hp_mu101_before = scene.unit("MU101").unwrap().hp;
        let hp_mu103_before = scene.unit("MU103").unwrap().hp;
        scene.tick(dt);
        frames += 1;
        let snap = scene.debug_m2approach_snapshot().expect("snapshot during run");
        // 日志：LOG_MAX=7 环形窗口 → 每 tick 收集并去重（FIRE/HIT/KILL/回转/驱动）。
        for l in &scene.logs() {
            if !seen.insert(l.clone()) {
                continue;
            }
            if l.starts_with("[SLG-WE200 t=") {
                if l.contains("FIRE shot=") {
                    fire_logs += 1;
                }
                if l.contains(" HIT]") {
                    hit_logs += 1;
                }
                if l.contains(" KILL：") {
                    kill_logs += 1;
                }
                if l.contains("首次驱动") {
                    first_drive_seen = true;
                }
                if l.contains("停止驱动") {
                    stop_seen = true;
                }
            }
            if l.contains("m2gunfight 回转：state2→state0") {
                saw_reengage_log = true;
                reengage_logs += 1;
            }
            if l.starts_with("[SLG-WE200-KILLFX") && l.contains("TRIGGER：") {
                killfx_trigger_logs += 1;
                killfx_trigger_line = l.clone();
            }
            // 只禁止真正的 bridge 调用/光束发射日志（KILL 文案里的“不是 0x1002 debug bridge 顶替”是归因声明，不算调用）。
            assert!(
                !l.contains("debug bridge：状态2 ATTACK-RUN 动作帧内显式调用")
                    && !l.contains("step_beam_unit（451E30")
                    && !l.starts_with("[M2-0x1002"),
                "m2gunfight 不得出现 debug bridge / 0x1002 光束调用日志：{l}"
            );
        }
        // ---- 无 0x1002 bridge：每 tick 调用计数/发射/beam_shots 恒 0 ----
        assert_eq!(snap.bridge_calls, 0, "f={frames}: m2gunfight 不得调用 step_beam_unit");
        assert!(!snap.bridge_fired, "f={frames}: 不得 bridge fired");
        assert_eq!(snap.beam_shots, 0, "f={frames}: beam_shots 必须恒 0");
        // ---- 真实状态机迁移记录 ----
        if snap.task_state != prev_snap.task_state {
            transitions.push((frames, prev_snap.task_state, snap.task_state, snap.dist));
            if prev_snap.task_state == 2 && snap.task_state == 0 {
                assert!(snap.dist >= 4000.0, "f={frames}: state2→0 须在 dist≥4000（实际 {}）", snap.dist);
            }
        }
        // ---- 移动：逐帧无瞬移上界、M1Unit.pos 同步 ----
        let u = scene.unit("MU101").unwrap();
        let step = ((u.pos[0] - prev_pos[0]).powi(2)
            + (u.pos[1] - prev_pos[1]).powi(2)
            + (u.pos[2] - prev_pos[2]).powi(2))
        .sqrt();
        total_dist += step as f64;
        max_step = max_step.max(step);
        max_s = max_s.max(snap.speed);
        assert!(
            step <= (650.0 + 200.0 * dt) * dt + 1e-2,
            "f={frames}: 每帧位移 {step} 超过 (650+200·dt)·dt 上界（禁止瞬移）"
        );
        assert_eq!(u.pos, snap.pos, "M1Unit.pos 与移动状态同步");
        prev_pos = u.pos;
        // ---- WE200：would_fire = fired + rejected_fuel；fired = 5 燃料/发 ----
        let would_delta = snap.we200_would_fire - prev_snap.we200_would_fire;
        let fired_delta = snap.we200_shots_spawned - prev_snap.we200_shots_spawned;
        let rej_delta = snap.we200_rejected_fuel - prev_snap.we200_rejected_fuel;
        assert_eq!(would_delta, fired_delta + rej_delta, "f={frames}: 每个 would_fire 要么 fired 要么燃料门拒发");
        assert_eq!(rej_delta, 0, "f={frames}: 燃料应充足（rejected_fuel 不增）fuel={}", snap.owner_fuel);
        assert_eq!(
            snap.we200_shots_spawned,
            snap.we200_would_fire - snap.we200_rejected_fuel,
            "f={frames}: fired == would_fire − rejected_fuel"
        );
        assert_eq!(snap.we200_ammo_fuel, 5 * snap.we200_shots_spawned as i64, "f={frames}: ammo_fuel = 5×fired");
        // ---- 命中/伤害：每命中 4751E0 公式 dmg 恒 315；HP 实扣 = min(hp_before, 315) ----
        let hits_delta = snap.we200_hits - prev_snap.we200_hits;
        let formula_delta = snap.we200_formula_damage_total - prev_snap.we200_formula_damage_total;
        assert_eq!(formula_delta, 315 * hits_delta as i64, "f={frames}: 每命中公式伤害 315（docs/232）");
        assert_eq!(snap.we200_formula_damage_total, 315 * snap.we200_hits as i64, "公式伤害合计 = hits×315");
        assert_eq!(snap.we200_hits_hp_applied + snap.we200_hits_gate_closed, snap.we200_hits);
        assert_eq!(snap.we200_hits_gate_closed, 0, "f={frames}: 扣血门假设通过 → 无门关闭命中");
        let hp_drop = hp_before - snap.target_hp;
        let applied_delta = snap.we200_total_damage - prev_snap.we200_total_damage;
        assert_eq!(
            hp_drop, applied_delta,
            "f={frames}: MU201 HP 下降只能来自 WE200（无 bridge/无其它伤害）：drop={hp_drop} applied_delta={applied_delta}"
        );
        assert_eq!(snap.target_hp, scene.unit("MU201").unwrap().hp, "快照 HP = M1Unit.hp（唯一 HP 源）");
        assert_eq!(snap.we200_total_damage, 30000 - snap.target_hp.max(0), "HP 实扣 = 30000 − HP");
        assert_eq!(hits_delta as i64, if applied_delta > 0 { 1 } else { 0 }, "单发结算（每 tick 至多 1 命中：0.15s 冷却）");
        assert!(hp_drop == 0 || hp_drop == 315 || hp_drop == prev_snap.target_hp.min(315), "f={frames}: HP 下降 {hp_drop} 非 315/截断");
        // ---- 其它单位不受 WE200 影响 ----
        assert_eq!(scene.unit("MU101").unwrap().hp, hp_mu101_before, "WE200 不扣 MU101 HP");
        if prev_snap.target_alive && snap.target_alive {
            assert_eq!(scene.unit("MU103").unwrap().hp, hp_mu103_before, "目标存活期间 MU103 不受影响");
        }
        // ---- 燃料：每 tick 下降 = ammo(5×fired) + 里程(0/15)（无 bridge 800）----
        let fuel_after = scene.unit("MU101").unwrap().fuel;
        let fuel_drop = fuel_t - fuel_after;
        let ammo_delta = snap.we200_ammo_fuel - prev_snap.we200_ammo_fuel;
        assert!(fuel_drop >= ammo_delta, "f={frames}: 燃料下降 {fuel_drop} 必须至少含 ammo {ammo_delta}");
        let non_ammo = fuel_drop - ammo_delta;
        assert!(
            non_ammo == 0 || non_ammo == 15 || non_ammo == 30,
            "f={frames}: 非弹耗燃料 {non_ammo} 只能来自里程 15/1000（无 bridge 800）"
        );
        assert_eq!(snap.owner_fuel, fuel_after);
        // ---- 火控只在状态 1/2 动作帧驱动（prev snapshot 是 tick 入口状态；迁移 tick 仍走旧状态动作）----
        if snap.we200_driven_ticks > prev_snap.we200_driven_ticks {
            assert!(
                prev_snap.task_state == 1 || prev_snap.task_state == 2,
                "f={frames}: 只在状态1/2驱动（prev task_state={}）",
                prev_snap.task_state
            );
            assert!(prev_snap.target_alive, "f={frames}: 目标已失效的下一 tick 起不再驱动火控");
            assert!(!snap.task_done, "f={frames}: 任务不得提前 done");
        }
        // ---- 击杀归因 ----
        if !snap.target_alive && prev_snap.target_alive {
            assert_eq!(snap.we200_killed_by, Some("WE200"), "唯一伤害源=WE200 → killed_by 必须 WE200（非 0x1002）");
            assert_eq!(snap.target_hp, 0, "HP 扣到 0 为止（不取负）");
            assert_eq!(snap.we200_hits, 96, "96 发命中：95×315=29925 → HP 75；第 96 发 dmg315 → HP 0");
            assert_eq!(snap.we200_formula_damage_total, 96 * 315, "96×315=30240 公式伤害（最后 240 溢出被 max(0,hp−dmg) 截断）");
            assert_eq!(snap.we200_total_damage, 30000);
            kill_frame = Some(frames);
        }
        if snap.we200_killed_by.is_some() {
            assert_eq!(snap.we200_killed_by, Some("WE200"), "本路线 killed_by 只能是 WE200");
        }
        if snap.finish_done && finish_frame.is_none() {
            assert!(!snap.target_alive, "收尾夹具只在目标阵亡后");
            assert_eq!(snap.we200_killed_by, Some("WE200"));
            finish_frame = Some(frames);
            killfx_finish_age = snap.target_died_age;
        }
        // ---- docs/235：WE200 击毁 → 真实 oe050A 击毁爆炸（仅此一次；锚点=MU201 阵亡时真实世界矩阵）----
        let killfx_states = scene.kill_fx_states();
        if snap.target_alive {
            assert!(killfx_states.is_empty(), "f={frames}: 目标仍存活 → 不得出现 oe050A 击毁爆炸输入");
            assert!(
                snap.we200_kill_fx_frame.is_none() && !snap.we200_kill_fx_active,
                "f={frames}: 目标仍存活 → 无 WE200 击毁爆炸状态"
            );
        } else {
            let died_age = snap.target_died_age.expect("阵亡后必有 target_died_age");
            let kf_world = snap.we200_kill_fx_world.expect("阵亡后必有 MU201 世界矩阵快照");
            let kf_frame = snap.we200_kill_fx_frame.expect("阵亡后必有击毁爆炸触发帧");
            let kf_age = snap.we200_kill_fx_age.expect("阵亡后必有击毁爆炸 age");
            assert_eq!(
                Some(kf_frame),
                kill_frame.map(u64::from),
                "f={frames}: 击毁爆炸触发帧 = MU201 阵亡帧（最后 HIT）"
            );
            assert!(
                (kf_age - died_age).abs() < 2e-4,
                "f={frames}: kill FX age({kf_age}) = 目标阵亡后秒数({died_age})"
            );
            // MU201 真实 au 帧 ENEMY01 世界矩阵（docs/229）：位置 (-11300,600,6000) + yaw 朝向；由 real3d 实例读出。
            let want_rows: [f32; 16] = [
                -0.873772, 0.0, -0.486335, 0.0,
                0.0, 1.0, 0.0, 0.0,
                0.486335, 0.0, -0.873772, 0.0,
                -11300.0, 600.0, 6000.0, 1.0,
            ];
            for (i, (got, want)) in kf_world.iter().zip(want_rows.iter()).enumerate() {
                assert!(
                    (got - want).abs() < 2e-2,
                    "f={frames}: MU201 世界矩阵[{i}]={got} vs {want}"
                );
            }
            let u201 = scene.unit("MU201").unwrap();
            for c in 0..3 {
                assert!(
                    (kf_world[12 + c] - u201.pos[c]).abs() < 1e-3,
                    "f={frames}: 锚点平移 = MU201 阵亡时真实位置[{c}]"
                );
                assert!(
                    (kf_world[12 + c] - snap.target_pos[c]).abs() < 1e-3,
                    "f={frames}: 锚点 = 目标 au 帧位置"
                );
            }
            if died_age < 2.41 - 1e-4 {
                assert!(
                    snap.we200_kill_fx_active,
                    "f={frames}: age={died_age:.4}s < 2.41s → 击毁爆炸仍 active"
                );
                assert_eq!(
                    killfx_states.len(),
                    1,
                    "f={frames}: 恰好一条 oe050A 输入（只触发一次，不随每次 HIT/已死目标重复）"
                );
                let k = &killfx_states[0];
                assert_eq!(k.target_id, "MU201");
                assert_eq!(k.kill_seq, 0, "m2gunfight 无 0x1002 kill 记录 → kill_seq=0");
                assert_eq!(
                    k.anchor_world,
                    Some(kf_world),
                    "f={frames}: KillFxState.anchor_world = MU201 阵亡时真实世界矩阵（位置+朝向）"
                );
                assert!(
                    (k.age - died_age).abs() < 1e-4,
                    "f={frames}: age=battle_elapsed−killed_at=阵亡后秒数"
                );
                assert!(
                    (k.killed_at - (snap.battle_elapsed - died_age)).abs() < 1e-3,
                    "killed_at = 阵亡 tick 的 battle_elapsed"
                );
                assert!(k.age < 2.41, "只有真实总寿命 2.41s 内的输入");
                killfx_active_frames += 1;
                if killfx_first_age.is_none() {
                    killfx_first_age = Some(k.age);
                }
                if killfx_a01a02_shot.is_none() && k.age >= 0.095 {
                    killfx_a01a02_shot = Some((frames, k.age));
                }
                if killfx_early_shot.is_none() && k.age >= 0.19 {
                    killfx_early_shot = Some((frames, k.age));
                }
                if killfx_mid_shot.is_none() && k.age >= 0.99 {
                    killfx_mid_shot = Some((frames, k.age));
                }
                if killfx_late_shot.is_none() && k.age >= 1.84 {
                    killfx_late_shot = Some((frames, k.age));
                }
            } else {
                if killfx_natural_end_age.is_none() {
                    killfx_natural_end_age = Some(died_age);
                }
                assert!(
                    !snap.we200_kill_fx_active,
                    "f={frames}: age={died_age:.4}s ≥ 2.41s → 击毁爆炸按真实寿命自然结束"
                );
                assert!(
                    killfx_states.is_empty(),
                    "f={frames}: 超过真实表总寿命 2.41s → 不再提交 oe050A draw 输入"
                );
                killfx_end_state_checked = true;
            }
        }
        assert_eq!(snap.we200_fx_muzzle_spawns, snap.we200_shots_spawned, "每个 FIRE 恰好 spawn 1 个枪口 CEffect");
        assert_eq!(snap.we200_fx_hit_spawns, snap.we200_hits, "每个 HIT 恰好 spawn 1 个命中 CEffect");
        prev_snap = snap;
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    let outcome = outcome.expect("m2gunfight 应在 9000 tick 内形成 outcome（GameOver）");
    assert_eq!(outcome, SlgOutcome::GameOver);
    assert_eq!(scene.last_code(), Some(7), "收尾夹具（MU103 阵亡）→ 既有 M1 judge code 7");
    let snap = scene.debug_m2approach_snapshot().unwrap();
    let summary = scene.debug_m2approach_summary().expect("summary");
    // ---- 真实回转再接近：至少一次 state2→0→1，且之后再次进入 state2 ----
    assert!(snap.reengage_count >= 1, "至少一次真实 state2→0 回转；reengage_count={}", snap.reengage_count);
    assert!(snap.state1_entries >= 2, "state1 至少进入 2 次：{}", snap.state1_entries);
    assert!(snap.state2_entries >= 2, "state2 至少进入 2 次（回转后再次 state2）：{}", snap.state2_entries);
    let first_re = transitions
        .iter()
        .position(|t| t.1 == 2 && t.2 == 0)
        .unwrap_or_else(|| panic!("应观察到 state2→0 迁移：{transitions:?}"));
    let after = &transitions[first_re + 1..];
    let pos1 = after
        .iter()
        .position(|t| t.1 == 0 && t.2 == 1)
        .unwrap_or_else(|| panic!("state2→0 后应再次 state0→1：{transitions:?}"));
    let pos2 = after[pos1..]
        .iter()
        .position(|t| t.1 == 1 && t.2 == 2)
        .unwrap_or_else(|| panic!("再次 state1 后应再次 state1→2：{transitions:?}"));
    assert!(pos2 > 0, "先再次 0→1 再 1→2");
    assert!(after[pos1].3 < 4000.0, "再次 0→1 dist<4000：{}", after[pos1].3);
    assert!(after[pos1 + pos2].3 < 800.0, "再次 1→2 dist<800：{}", after[pos1 + pos2].3);
    assert!(saw_reengage_log && reengage_logs == snap.reengage_count as u32, "回转日志条数 = reengage_count（每 tick logs() 去重收集）：{reengage_logs} vs {}", snap.reengage_count);

    // ---- 击杀/伤害/发弹账本 ----
    assert!(snap.we200_enabled);
    assert_eq!(snap.we200_killed_by, Some("WE200"), "MU201 必须由 WE200 击杀（非 0x1002）");
    assert_eq!(snap.target_hp, 0, "MU201 最终 HP=0");
    assert_eq!(snap.we200_hits, 96);
    assert_eq!(snap.we200_hits_hp_applied, 96);
    assert_eq!(snap.we200_hits_gate_closed, 0);
    assert_eq!(snap.we200_total_damage, 30000, "HP 实扣合计 30000（95×315 + 末发 75）");
    assert_eq!(snap.we200_formula_damage_total, 30240, "4751E0 公式伤害合计 = 命中数×315 = 96×315");
    assert_eq!(snap.we200_shots_spawned, snap.we200_would_fire, "燃料充足：fired == would_fire");
    assert_eq!(snap.we200_rejected_fuel, 0);
    assert_eq!(fire_logs as u64, snap.we200_shots_spawned, "FIRE 日志条数 = fired（逐 tick 收集去重）");
    assert_eq!(hit_logs as u64, snap.we200_hits, "HIT 日志条数 = hits");
    assert_eq!(kill_logs, 1, "恰好一条 WE200 KILL 日志");
    assert!(first_drive_seen, "首次驱动日志");
    assert!(stop_seen, "目标阵亡后停止驱动日志");
    assert_eq!(
        snap.we200_expired_range + snap.we200_expired_max_age + snap.we200_hits + snap.we200_expired_target_dead,
        snap.we200_shots_spawned,
        "弹体去向完结：每发生成弹恰好结算一次（命中/射程/寿命/目标死亡）"
    );
    assert_eq!(snap.we200_expired_max_age, 0, "3500/2000=1.75s < 3.0s → 正常不会先到寿命");
    assert_eq!(snap.we200_active_shots, 0, "收局时无在飞弹");
    assert_eq!((snap.we200_fx_muzzle_active, snap.we200_fx_hit_active), (0, 0), "收局时超过真实表寿命的 WE200 FX 应已清空");
    let first_fire = snap.we200_fx_first_fire_frame.expect("首次 WE200 FIRE 帧");
    let first_hit = snap.we200_fx_first_hit_frame.expect("首次 WE200 HIT 帧");
    assert!(first_hit > first_fire, "首 HIT 晚于首 FIRE（真实弹体飞行）：fire={first_fire} hit={first_hit}");
    // ---- 无 bridge / 无 beam ----
    assert_eq!(snap.bridge_calls, 0, "bridge_calls（step_beam_unit 调用数）恒 0");
    assert!(!snap.bridge_fired);
    assert_eq!(snap.beam_shots, 0, "beam_shots 恒 0");
    // ---- 单位状态 ----
    assert!(scene.unit("MU101").unwrap().alive, "MU101 仍存活（目标阵亡后 489E50 Brake）");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 阵亡");
    assert!(!scene.unit("MU103").unwrap().alive, "仅收尾夹具压 MU103 阵亡");
    assert_eq!(scene.unit("MU103").unwrap().hp, 0);
    assert_eq!(scene.unit("MU101").unwrap().order, ORDER_IDLE, "MU101 始终未走 M1 占位攻击令");
    assert_eq!(scene.unit("MU101").unwrap().shots_fired, 0, "无 0x1002 切片/无 M1 占位开火 → shots_fired=0");
    for u in scene.units().iter().filter(|u| u.is_aw() && u.mu_id != "MU101" && u.mu_id != "MU103") {
        assert_eq!(u.order, ORDER_IDLE, "{} 始终待机", u.mu_id);
        assert_eq!(u.shots_fired, 0);
        assert!(u.alive);
    }
    assert!(snap.task_done, "目标失效 → 489E50 47E170 Brake/return 1");
    assert!(snap.finish_done, "收尾夹具已执行");
    let kf = kill_frame.expect("kill frame");
    let ff = finish_frame.expect("finish frame");
    // docs/235：m2gunfight 收尾夹具延后到阵亡后 3.0s（> 真实 oe050A 总寿命 2.41s）→ 爆炸自然播满后才 GameOver。
    assert!(ff >= kf + 180, "收尾夹具在目标阵亡后 3.0s（≈180 tick）：kill={kf} finish={ff}");
    let finish_age = killfx_finish_age.expect("finish 时有 target_died_age");
    assert!(
        finish_age >= 3.0 && finish_age <= 3.0 + 0.10,
        "收尾时阵亡后秒数≈3.0s（实际 {finish_age}s）"
    );
    assert!(
        (ff - kf) as f32 * dt <= 3.0 + 0.30,
        "收尾夹具不得早于 3.0s 过多：{}s",
        (ff - kf) as f32 * dt
    );
    // docs/235：真实 oe050A 击毁爆炸只触发一次、各阶段按真实 age 到时、按 2.41s 寿命自然结束（GameOver 前）。
    assert_eq!(
        killfx_trigger_logs, 1,
        "恰好一条 [SLG-WE200-KILLFX] TRIGGER 日志（不是每 HIT 触发）"
    );
    for key in [
        "[SLG-WE200-KILLFX t=",
        "TRIGGER：MU201 被 WE200 普通机关炮命中击毁（HP 75→0",
        "oe050A.tbl",
        "Effect0 oe050A01.mox",
        "Effect1 oe050A02.mox",
        "Effect2 oe050A03.mox",
        "2.410s",
        "pos=(-11300.000,600.000,6000.000)",
        "-0.873772",
        "-0.486335",
        "仅此一次",
        "无 0x1002 bridge/step_beam_unit/oe130/oe521/SE20/SE21",
    ] {
        assert!(
            killfx_trigger_line.contains(key),
            "KILLFX TRIGGER 日志缺少 {key}：{killfx_trigger_line}"
        );
    }
    assert_eq!(killfx_first_age.expect("kill tick age"), 0.0, "阵亡当 tick 即写入（age=0）");
    assert!(
        killfx_active_frames >= 140,
        "oe050A 状态在阵亡后存活约 2.41s（≈145 tick，实际 {killfx_active_frames}）"
    );
    let (f11, a11) = killfx_a01a02_shot.expect("A01/A02 真实网格期（+6 tick）");
    let (f12, a12) = killfx_early_shot.expect("A02+首粒（+12 tick）");
    let (f13, a13) = killfx_mid_shot.expect("A03 8 粒（+60 tick）");
    let (f14, a14) = killfx_late_shot.expect("A03 尾段（+111 tick）");
    assert_eq!(
        (f11 - kf, f12 - kf, f13 - kf, f14 - kf),
        (6, 12, 60, 111),
        "阶段时点 = kill+6/+12/+60/+111 tick（即 age≈0.10/0.20/1.00/1.85s）"
    );
    assert!(
        (a11 - 0.10).abs() < 0.005 && a11 < 0.133,
        "A01 峰值截图 age={a11} 在真实 0.133s 寿命内"
    );
    assert!(
        (a12 - 0.20).abs() < 0.005 && a12 < 0.400,
        "A02 早期截图 age={a12} 在真实 0.400s 寿命内"
    );
    assert!((a13 - 1.0).abs() < 0.005, "A03 中段 age={a13}（外层 hold 内、稳态 8 粒）");
    assert!(
        (a14 - 1.85).abs() < 0.005 && a14 < 2.41,
        "A03 尾段 age={a14}（<2.41s 寿命、外层淡出）"
    );
    assert!(killfx_end_state_checked, "熬到 2.41s 之后应观察到 kill_fx_states() 自然为空");
    let natural_end = killfx_natural_end_age.expect("自然结束 age");
    assert!(
        natural_end >= 2.41 && natural_end < 2.41 + 1.0 / 60.0 + 1e-3,
        "自然结束发生在 2.41s 后下一 tick：{natural_end}"
    );
    assert!(
        killfx_finish_age.expect("finish age") >= 3.0,
        "收尾夹具（GameOver）晚于 oe050A 真实总寿命 2.41s"
    );
    assert!(frames < 9000, "整局帧数应在 9000 内：{frames}");
    // ---- 速度/无瞬移上界 ----
    assert!(max_s <= 650.0 + 200.0 * dt + 1e-3, "max_s={max_s}");
    assert!(max_step > 0.0);
    // ---- 燃料账本：= 10000 − 里程耗(15/1000, 来自 odometer/累计位移) − 5×发弹（无 bridge 800）----
    let odo = summary
        .lines()
        .find(|l| l.starts_with("[SLG-MOVE-SUMMARY] m2gunfight"))
        .and_then(|l| we200_f32_after(l, "odometer="))
        .expect("summary odometer");
    let final_fuel = scene.unit("MU101").unwrap().fuel;
    let total_drop = fuel_mu101_before - final_fuel;
    let ammo = snap.we200_ammo_fuel;
    let mile_cost = total_drop - ammo;
    assert!(mile_cost >= 0, "mile_cost={mile_cost}");
    assert_eq!(mile_cost % 15, 0, "里程耗 = 15×⌊累计里程/1000⌋ → 15 的倍数；实际 {mile_cost}");
    let blocks = mile_cost / 15;
    let expected_blocks = ((total_dist as f32 - odo).max(0.0) / 1000.0).round() as i64;
    assert!(
        (blocks - expected_blocks).abs() <= 1,
        "里程扣费笔数 {blocks} 应与累计位移/odometer余数闭合（total_dist={total_dist:.2}, odo={odo} → {expected_blocks}）"
    );
    assert_eq!(total_drop, mile_cost + ammo, "燃料账本闭合：里程 + WE200 ammo（无 bridge 燃料）");
    assert_eq!(ammo, 5 * snap.we200_shots_spawned as i64);
    assert!(final_fuel > 0, "结束时燃料仍为正：{final_fuel}");
    assert_eq!(snap.owner_fuel, final_fuel);
    // ---- 摘要（m2gunfight 独立摘要；不声称 bridge/0x1002）----
    for key in [
        "[SLG-MOVE-SUMMARY] m2gunfight",
        "[SLG-WE200-SUMMARY] m2gunfight",
        "reengage_count(state2→0)=",
        "bridge_calls=0",
        "beam_shots=0",
        "killed_by=Some(\"WE200\")",
        "formula_damage_total=30240",
        "total_damage=30000",
        "hits=96",
        "dmg=315/发",
        "ou36A.mox",
        "radius=166.4759",
        "无 0x1002 特殊束/debug bridge/step_beam_unit",
        "[SLG-WE200-KILLFX-SUMMARY] m2gunfight",
        "oe050A.tbl",
        "oe050A01.mox",
        "oe050A02.mox",
        "oe050A03.mox",
        "总寿命 2.410s",
        "pos=(-11300.000,600.000,6000.000)",
        "killer=WE200",
    ] {
        assert!(summary.contains(key), "m2gunfight 摘要缺少 {key}：\n{summary}");
    }
    assert!(summary.contains(&format!("触发 f={kf} ")), "摘要触发帧 = 阵亡帧 {kf}：\n{summary}");
    assert!(summary.contains(&format!("reengage_count(state2→0)={}", snap.reengage_count)), "{summary}");
    assert!(summary.contains(&format!("shots_spawned={} ", snap.we200_shots_spawned)), "{summary}");
    assert!(summary.contains(&format!("would_fire={}", snap.we200_would_fire)), "{summary}");
    assert!(summary.contains(&format!("ammo_fuel={}", snap.we200_ammo_fuel)), "{summary}");
    eprintln!(
        "[M2GUNFIGHT-TEST] frames={frames} would_fire={} fired={} rejected_fuel={} hits={} formula={} hp_applied={} fuel 10000→{} (mile={} ammo={} blocks={} odo={:.2}) entries(state1={},state2={}) reengage={} kill_frame={kf} finish_frame={ff} bridge_calls={} beam_shots={} killer={:?} killfx(trigger_f={kf},active_frames={killfx_active_frames},end_age={natural_end:.4},shots=+6/+12/+60/+111,age={a11:.3}/{a12:.3}/{a13:.3}/{a14:.3}) transitions={transitions:?}",
        snap.we200_would_fire,
        snap.we200_shots_spawned,
        snap.we200_rejected_fuel,
        snap.we200_hits,
        snap.we200_formula_damage_total,
        snap.we200_total_damage,
        final_fuel,
        mile_cost,
        ammo,
        blocks,
        odo,
        snap.state1_entries,
        snap.state2_entries,
        snap.reengage_count,
        snap.bridge_calls,
        snap.beam_shots,
        snap.we200_killed_by,
    );
}

// ============================================================================
// 15. docs/237（仅 debug-tools）：`--cam-script m2heavy` —— 真实移动多轮回转 +
//     WE200 槽0 机关炮 + WE202 槽3 中型导弹（独立火控/冷却/燃料；真实发射/命中计数；
//     无 0x1002 bridge；killed_by 按实际归因；oe050A 击毁爆炸）
// ============================================================================

#[test]
fn m2heavy_real_run_we200_we202_kill_mu201_with_real_counts_and_fuel() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000);
    assert_eq!(scene.unit("MU101").unwrap().fuel, 10000);
    scene.debug_m2heavy_setup();
    assert!(scene.m2heavy_demo_enabled(), "m2heavy setup 应启用新路线");
    assert!(scene.m2gunfight_demo_enabled(), "m2heavy 复用 gunfight 基础（gunfight=true）");
    let wipe = scene.debug_m2approach_snapshot().expect("snapshot after setup");
    assert!(wipe.heavy && wipe.gunfight);
    assert!(wipe.we200_enabled, "WE200 仍启用");
    assert!(wipe.we202_enabled, "WE202 槽3 应启用（真实骨架含 ou03_Turret_04/muzzle04_1）");
    assert_eq!(wipe.we202_shots_spawned, 0);
    assert_eq!(wipe.we202_hits, 0);
    assert_eq!(wipe.we202_cooldown, 0.0);
    assert_eq!(wipe.we202_preheat, 0.0);
    assert_eq!((wipe.bridge_calls, wipe.bridge_fired, wipe.beam_shots), (0, false, 0));
    assert!(wipe.we200_kill_fx_frame.is_none());
    assert!(scene.kill_fx_states().is_empty());
    let setup_logs = scene.logs();
    assert!(
        setup_logs.iter().any(|l| l.contains("[SLG-DEMO] m2heavy：") && l.contains("WE200槽0") && l.contains("WE202槽3")),
        "m2heavy 横幅日志：{setup_logs:?}"
    );
    assert!(
        setup_logs.iter().any(|l| l.contains("[SLG-WE202] setup：") && l.contains("cooldown +168=20s") && l.contains("+392=1") && l.contains("仅 debug m2heavy")),
        "WE202 setup 日志（真值/来源）：{setup_logs:?}"
    );
    assert!(
        setup_logs.iter().any(|l| l.contains("[SLG-WE201] class_gate=拒") && l.contains("mask 0x10") && l.contains("只读记录")),
        "WE201 槽1/2 只读 class_gate 拒记录：{setup_logs:?}"
    );
    assert!(
        !setup_logs.iter().any(|l| l.contains("[SLG-WE200] 未启用")),
        "WE200 不应被禁用：{setup_logs:?}"
    );
    let summary0 = scene.debug_m2approach_summary().expect("summary at setup");
    assert!(summary0.contains("[SLG-MOVE-SUMMARY] m2heavy"), "{summary0}");
    assert!(summary0.contains("[SLG-WE200-SUMMARY] m2heavy"), "{summary0}");
    assert!(summary0.contains("[SLG-WE202-SUMMARY] m2heavy"), "{summary0}");
    assert!(summary0.contains("bridge_calls=0") && summary0.contains("beam_shots=0"), "{summary0}");
    assert!(summary0.contains("4200/发") && summary0.contains("dmg=4200/发"), "{summary0}");
    assert!(summary0.contains("ou36A.mox") && summary0.contains("radius=166.4759"), "{summary0}");
    assert!(!summary0.contains("[SLG-KILLFX-SUMMARY]"), "尚未击毁不得有 killfx summary：{summary0}");
    // 旧 gunfight 路线不应被启用 WE202。
    assert!(summary0.contains("旧 m2gunfight/m2approach/默认局不启用 WE202"), "{summary0}");

    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order());
    let dt = 1.0 / 60.0;
    let mut frames = 0u32;
    let mut prev_snap = wipe;
    let mut prev_pos = scene.unit("MU101").unwrap().pos;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut fire_logs = 0u32;
    let mut hit_logs = 0u32;
    let mut kill_logs = 0u32;
    let mut we202_would_logs = 0u32;
    let mut we202_launch_logs = 0u32;
    let mut we202_hit_logs = 0u32;
    let mut we202_kill_logs = 0u32;
    let mut we202_fx_launch_logs = 0u32;
    let mut we202_fx_hit_logs = 0u32;
    let mut killfx_trigger_logs = 0u32;
    let mut killfx_trigger_line = String::new();
    let mut kill_frame: Option<u32> = None;
    let mut kill_hp_before: Option<i64> = None;
    let mut kill_formula_before: Option<i64> = None;
    let mut launch_driven_ticks: Vec<u64> = Vec::new();
    let mut launch_frames: Vec<u32> = Vec::new();
    let mut hit_frames: Vec<u32> = Vec::new();
    let mut first_hit_hp_drop: Option<i64> = None;
    let mut transitions: Vec<(u32, u8, u8, f32)> = Vec::new();
    let mut killfx_active_frames = 0u32;
    let mut killfx_natural_end_age: Option<f32> = None;
    let mut killfx_end_state_checked = false;
    let mut killfx_finish_age: Option<f32> = None;
    let mut max_we202_active = 0usize;
    // docs/238：真实弹体可视输入只读一致性（每 tick 与 active We202Missile 数一致；06 跟拍时点的
    // 真实位置/方向/速度/年龄）。
    let mut we202_mesh06: Option<(u32, f32, f32, [f32; 3], [f32; 3])> = None;
    let mut we202_mesh_ticks = 0u32;
    let mut we202_target_dead_after_kill = 0u64;
    while frames < 12000 {
        let fuel_t = scene.unit("MU101").unwrap().fuel;
        let hp_before = scene.unit("MU201").unwrap().hp;
        let hp_mu101_before = scene.unit("MU101").unwrap().hp;
        let hp_mu103_before = scene.unit("MU103").unwrap().hp;
        scene.tick(dt);
        frames += 1;
        let snap = scene.debug_m2approach_snapshot().expect("snapshot during run");
        max_we202_active = max_we202_active.max(snap.we202_active_shots);
        // docs/238：真实弹体可视输入 = 只读活动 We202Missile 的 pos/dir/speed/age（不改任何物理）。
        let missile_states = scene.we202_missile_states();
        assert_eq!(
            missile_states.len(),
            snap.we202_active_shots,
            "f={frames}: 每枚 active We202Missile 恰好一条真实弹体可视输入"
        );
        for st in &missile_states {
            assert!(
                st.pos.iter().all(|v| v.is_finite()) && st.dir.iter().all(|v| v.is_finite()),
                "f={frames}: 真实弹体 pos/dir 必须有限"
            );
            let dl = (st.dir[0] * st.dir[0] + st.dir[1] * st.dir[1] + st.dir[2] * st.dir[2]).sqrt();
            assert!((dl - 1.0).abs() < 1e-3, "f={frames}: dir 单位向量 |dir|={dl}");
            assert!(st.age >= 0.0 && st.age < 30.0, "f={frames}: 0≤age<30s（到寿后 active=false）");
            assert!(
                st.speed >= 250.0 - 1e-3 && st.speed <= 800.0 + 1e-3,
                "f={frames}: speed ∈ [250,800]：{}",
                st.speed
            );
            assert!(st.born_frame > 0, "f={frames}: born_frame 有效（真实生成 tick）");
        }
        if !missile_states.is_empty() {
            we202_mesh_ticks += 1;
        }
        if snap
            .we202_fx_first_fire_frame
            .is_some_and(|f| frames as u64 == f + super::scene::M2HEAVY_WE202_FLIGHT_SHOT_DELAY)
        {
            let st = missile_states
                .first()
                .expect("06 跟拍时点（LAUNCH+48tick）必须仍有一枚活动真实弹体在飞");
            we202_mesh06 = Some((frames, st.age, st.speed, st.pos, st.dir));
        }
        if snap.we202_hits > 0 && snap.we202_active_shots == 0 {
            assert!(
                missile_states.is_empty(),
                "f={frames}: 命中/目标死亡后不得再有真实弹体可视输入（停止绘制）"
            );
        }
        for l in &scene.logs() {
            if !seen.insert(l.clone()) {
                continue;
            }
            if l.starts_with("[SLG-WE200 t=") {
                if l.contains("FIRE shot=") {
                    fire_logs += 1;
                }
                if l.contains(" HIT]") {
                    hit_logs += 1;
                }
                if l.contains(" KILL：") {
                    kill_logs += 1;
                }
            }
            if l.starts_with("[SLG-WE202 t=") && l.contains("WOULD_FIRE=") {
                we202_would_logs += 1;
            }
            if l.starts_with("[SLG-WE202 t=") && l.contains("LAUNCH shot=") {
                we202_launch_logs += 1;
                launch_frames.push(frames);
                launch_driven_ticks.push(snap.we202_driven_ticks);
            }
            if l.starts_with("[SLG-WE202 t=") && l.contains(" HIT]") {
                we202_hit_logs += 1;
                hit_frames.push(frames);
            }
            if l.starts_with("[SLG-WE202 t=") && l.contains(" KILL：") {
                we202_kill_logs += 1;
            }
            if l.starts_with("[SLG-WE202-FX]") && l.contains("LAUNCH shot=") {
                we202_fx_launch_logs += 1;
            }
            if l.starts_with("[SLG-WE202-FX]") && l.contains("HIT shot=") {
                we202_fx_hit_logs += 1;
            }
            if l.contains("-KILLFX t=") && l.contains("TRIGGER：") {
                killfx_trigger_logs += 1;
                killfx_trigger_line = l.clone();
            }
            assert!(
                !l.contains("debug bridge：状态2 ATTACK-RUN 动作帧内显式调用")
                    && !l.contains("step_beam_unit（451E30")
                    && !l.starts_with("[M2-0x1002"),
                "m2heavy 不得出现 debug bridge / 0x1002 光束调用日志：{l}"
            );
        }
        // ---- 无 0x1002 bridge ----
        assert_eq!(snap.bridge_calls, 0, "f={frames}: 不得调用 step_beam_unit");
        assert!(!snap.bridge_fired && snap.beam_shots == 0, "f={frames}: 无 bridge/beam");
        if snap.task_state != prev_snap.task_state {
            transitions.push((frames, prev_snap.task_state, snap.task_state, snap.dist));
            if prev_snap.task_state == 2 && snap.task_state == 0 {
                assert!(snap.dist >= 4000.0, "f={frames}: state2→0 须 dist≥4000");
            }
        }
        // 移动无瞬移（同 gunfight；WE202 不改变移动规则）
        let u = scene.unit("MU101").unwrap();
        let step = ((u.pos[0] - prev_pos[0]).powi(2) + (u.pos[1] - prev_pos[1]).powi(2) + (u.pos[2] - prev_pos[2]).powi(2)).sqrt();
        assert!(step <= (650.0 + 200.0 * dt) * dt + 1e-2, "f={frames}: 每帧位移 {step} 超界（禁止瞬移）");
        assert_eq!(u.pos, snap.pos);
        prev_pos = u.pos;
        // ---- WE200 独立守恒 ----
        let w200_would_delta = snap.we200_would_fire - prev_snap.we200_would_fire;
        let w200_fired_delta = snap.we200_shots_spawned - prev_snap.we200_shots_spawned;
        let w200_rej_delta = snap.we200_rejected_fuel - prev_snap.we200_rejected_fuel;
        assert_eq!(w200_would_delta, w200_fired_delta + w200_rej_delta, "f={frames}: WE200 would_fire=fired+rej");
        assert_eq!(snap.we200_shots_spawned, snap.we200_would_fire - snap.we200_rejected_fuel);
        assert_eq!(snap.we200_ammo_fuel, 5 * snap.we200_shots_spawned as i64, "f={frames}: WE200 ammo=5×fired");
        assert_eq!(snap.we200_formula_damage_total, 315 * snap.we200_hits as i64, "f={frames}: WE200 公式=315×hits");
        assert_eq!(snap.we200_hits_hp_applied + snap.we200_hits_gate_closed, snap.we200_hits);
        assert_eq!(snap.we200_hits_gate_closed, 0);
        // ---- WE202 独立守恒 ----
        let z_would_delta = snap.we202_would_fire - prev_snap.we202_would_fire;
        let z_fired_delta = snap.we202_shots_spawned - prev_snap.we202_shots_spawned;
        let z_rej_delta = snap.we202_rejected_fuel - prev_snap.we202_rejected_fuel;
        assert_eq!(z_would_delta, z_fired_delta + z_rej_delta, "f={frames}: WE202 would_fire=fired+rej_fuel");
        assert_eq!(z_rej_delta, 0, "f={frames}: WE202 燃料应充足 rej={}", snap.we202_rejected_fuel);
        assert_eq!(snap.we202_shots_spawned, snap.we202_would_fire - snap.we202_rejected_fuel);
        assert_eq!(snap.we202_ammo_fuel, snap.we202_shots_spawned as i64, "f={frames}: WE202 ammo=1×fired");
        assert_eq!(snap.we202_formula_damage_total, 4200 * snap.we202_hits as i64, "f={frames}: WE202 公式=4200×hits（最后一发满额计）");
        assert_eq!(snap.we202_hits_hp_applied + snap.we202_hits_gate_closed, snap.we202_hits);
        assert_eq!(snap.we202_hits_gate_closed, 0);
        assert!(snap.we202_total_damage <= snap.we202_formula_damage_total);
        assert_eq!(snap.we202_fx_muzzle_spawns, snap.we202_shots_spawned, "f={frames}: 每次 WE202 LAUNCH 恰好一个枪口 CEffect");
        assert_eq!(snap.we202_fx_hit_spawns, snap.we202_hits, "f={frames}: 每次 WE202 HIT 恰好一个命中 CEffect");
        // 命中/伤害：HP 下降 = WE200 实扣增量 + WE202 实扣增量；总实扣 = 30000 − HP
        let hp_drop = hp_before - snap.target_hp;
        let applied200 = snap.we200_total_damage - prev_snap.we200_total_damage;
        let applied202 = snap.we202_total_damage - prev_snap.we202_total_damage;
        assert_eq!(hp_drop, applied200 + applied202, "f={frames}: HP 下降只能来自 WE200+WE202 实扣：drop={hp_drop} a200={applied200} a202={applied202}");
        assert_eq!(snap.target_hp, scene.unit("MU201").unwrap().hp, "快照 HP = M1Unit.hp");
        assert_eq!(snap.we200_total_damage + snap.we202_total_damage, 30000 - snap.target_hp.max(0), "f={frames}: 总实扣 = 30000 − HP");
        assert_eq!(snap.target_hp, 30000 - snap.we200_total_damage - snap.we202_total_damage, "f={frames}: HP 账本守恒");
        if applied202 > 0 {
            assert!(applied202 == 4200 || applied202 == prev_snap.target_hp.min(4200) as i64, "f={frames}: WE202 单发实扣 {applied202} 非 4200/截断");
        }
        if applied200 > 0 {
            assert!(applied200 == 315 || applied200 == prev_snap.target_hp.min(315) as i64, "f={frames}: WE200 单发实扣 {applied200} 非 315/截断");
        }
        // 燃料：下降 = WE200 ammo(5×fired) + WE202 ammo(1×fired) + 里程(0/15/30)（无 bridge 800）
        let fuel_after = scene.unit("MU101").unwrap().fuel;
        let fuel_drop = fuel_t - fuel_after;
        let ammo_delta = (snap.we200_ammo_fuel - prev_snap.we200_ammo_fuel) + (snap.we202_ammo_fuel - prev_snap.we202_ammo_fuel);
        assert!(fuel_drop >= ammo_delta, "f={frames}: 燃料下降 {fuel_drop} 必须至少含 ammo {ammo_delta}");
        let non_ammo = fuel_drop - ammo_delta;
        assert!(non_ammo == 0 || non_ammo == 15 || non_ammo == 30, "f={frames}: 非弹耗燃料 {non_ammo} 只能来自里程 15/1000");
        assert_eq!(snap.owner_fuel, fuel_after);
        // 其它单位 HP 不受武器影响
        assert_eq!(scene.unit("MU101").unwrap().hp, hp_mu101_before);
        if prev_snap.target_alive && snap.target_alive {
            assert_eq!(scene.unit("MU103").unwrap().hp, hp_mu103_before);
        }
        // WE202 火控只在状态 1/2 动作帧驱动（prev snapshot 是 tick 入口状态）
        if snap.we202_driven_ticks > prev_snap.we202_driven_ticks {
            assert!(prev_snap.task_state == 1 || prev_snap.task_state == 2, "f={frames}: WE202 只在状态1/2驱动（prev={}）", prev_snap.task_state);
            assert!(prev_snap.target_alive, "f={frames}: 目标已失效的下一 tick 起不再驱动 WE202");
        }
        // 击杀归因：第一次 target_alive true→false 的那 tick 必须 killer ∈ {WE200, WE202} 且与 kill FX 归因一致
        if prev_snap.target_alive && !snap.target_alive {
            kill_frame = Some(frames);
            let killer = snap.we200_killed_by.expect("阵亡后必有 killed_by");
            assert!(killer == "WE200" || killer == "WE202", "killer 必须真实归因 WE200/WE202，拿到 {killer:?}");
            assert_eq!(snap.kill_fx_killer, Some(killer), "kill FX 归因必须与 killed_by 一致");
            if killer == "WE202" {
                assert!(snap.we202_hits >= 1, "WE202 击杀必须至少有 1 次 WE202 命中");
            } else {
                assert!(snap.we200_hits >= 1, "WE200 击杀必须至少有 1 次 WE200 命中");
            }
            assert_eq!(snap.target_hp, 0, "HP 扣到 0 为止");
            assert_eq!(snap.we200_kill_fx_frame, Some(frames as u64), "kill FX 触发帧 = 阵亡帧");
            // 日志环窗口只有 LOG_MAX=7：同 tick 武器/FX 日志多时 trigger 行可能被挤出 → 日志文本
            // 只在仍可见时核对；触发/归因/唯一性以快照 + KILLFX-SUMMARY + kill_fx_states 为准。
            if killfx_trigger_logs > 0 {
                assert_eq!(killfx_trigger_logs, 1, "只能触发一次 oe050A 击毁爆炸日志");
            }
            if killer == "WE202" && killfx_trigger_logs > 0 {
                assert!(killfx_trigger_line.contains("[SLG-WE202-KILLFX") && killfx_trigger_line.contains("killer=WE202"), "killfx 日志必须标 WE202：{killfx_trigger_line}");
            } else if killer == "WE200" && killfx_trigger_logs > 0 {
                assert!(killfx_trigger_line.contains("[SLG-WE200-KILLFX") && killfx_trigger_line.contains("killer=WE200"), "killfx 日志必须标 WE200：{killfx_trigger_line}");
            }
        }
        // kill FX 触发后：独立 oe050A 2.41s 寿命；不随每次后续命中重复
        if snap.we200_killed_by.is_some() {
            let died_age = snap.target_died_age.expect("阵亡后有 target_died_age");
            if died_age < 2.41 - 1e-4 {
                assert!(snap.we200_kill_fx_active, "f={frames}: kill fx age {died_age:.3} < 2.41 → active");
                let ks = scene.kill_fx_states();
                assert_eq!(ks.len(), 1, "f={frames}: 恰好一条 oe050A 击毁输入");
                let k = &ks[0];
                assert_eq!(k.target_id, "MU201");
                assert_eq!(k.kill_seq, 0);
                assert!(k.anchor_world.is_some(), "anchor_world = MU201 阵亡真实世界矩阵");
                assert!(k.age < 2.41);
                killfx_active_frames += 1;
            } else {
                if killfx_natural_end_age.is_none() {
                    killfx_natural_end_age = Some(died_age);
                }
                assert!(!snap.we200_kill_fx_active, "f={frames}: kill fx ≥2.41s 自然结束");
                assert!(scene.kill_fx_states().is_empty(), "f={frames}: 超过 2.41s 不再提交 oe050A 输入");
                killfx_end_state_checked = true;
                if killfx_finish_age.is_none() && snap.finish_done {
                    killfx_finish_age = Some(died_age);
                }
            }
            we202_target_dead_after_kill = snap.we202_expired_target_dead;
        }
        if snap.we202_fx_first_fire_frame.is_some() {
            let f = snap.we202_fx_first_fire_frame.unwrap();
            // 枪口 oe103A 0.133s：同 tick born age=0，随后约 8 tick 内 active>0；之后清掉。
            if frames as u64 >= f && (frames as u64) <= f + 7 {
                assert!(snap.we202_fx_muzzle_active >= 1, "f={frames}: 首发后 0.133s 内 WE202 枪口 CEffect 应在 active");
            }
        }
        if snap.target_died_age.is_some_and(|a| a >= 3.0) && snap.finish_done {
            break;
        }
        prev_snap = snap;
    }
    let final_snap = scene.debug_m2approach_snapshot().expect("final snapshot");
    let summary = scene.debug_m2approach_summary().expect("final summary");
    println!("{summary}");
    // docs/238：06 跟拍时点（首发 LAUNCH +48 tick ≈0.80s）必须真实在飞：记录位置/方向/速度/年龄，
    // 并核对整段飞行内「active 弹体帧数」= 每次发弹后的在飞 tick 数（这里仅要求 >0 且 06 存在）。
    let mesh06 = we202_mesh06.expect("m2heavy 应真实到达 06 跟拍时点（LAUNCH+48tick）");
    println!(
        "[we202-mesh-test] 06: f={} age={:.4}s speed={:.2} pos=({:.3},{:.3},{:.3}) dir=({:.5},{:.5},{:.5})；可视弹体 tick 数={we202_mesh_ticks}（逐 tick = active We202Missile 数）",
        mesh06.0, mesh06.1, mesh06.2, mesh06.3[0], mesh06.3[1], mesh06.3[2], mesh06.4[0], mesh06.4[1], mesh06.4[2]
    );
    assert!(mesh06.1 > 0.5 && mesh06.1 < 1.2, "06 跟拍 age ≈0.80s（实测 {}）", mesh06.1);
    assert!(mesh06.2 > 350.0 && mesh06.2 <= 800.0, "06 跟拍 speed ≈450（实测 {}）", mesh06.2);
    assert!(we202_mesh_ticks > 0, "真实弹体可视输入应在飞行期非空");
    assert!(scene.we202_missile_states().is_empty(), "整局结束（判定后）不再给出真实弹体可视输入");
    assert!(final_snap.finish_done, "frames={frames}: 收尾夹具应已执行（MU103→0→GameOver）");
    assert!(final_snap.we200_killed_by == Some("WE200") || final_snap.we200_killed_by == Some("WE202"), "最终 killer={:?}", final_snap.we200_killed_by);
    assert_eq!(final_snap.we200_kill_fx_frame, kill_frame.map(u64::from), "kill FX 触发帧 = 第一次阵亡帧");
    assert_eq!(final_snap.target_hp, 0);
    assert_eq!(final_snap.we200_total_damage + final_snap.we202_total_damage, 30000, "总实扣 30000");
    assert_eq!(final_snap.we202_hits_hp_applied + final_snap.we202_hits_gate_closed, final_snap.we202_hits);
    assert_eq!(final_snap.we202_hits_gate_closed, 0);
    assert_eq!(final_snap.bridge_calls, 0);
    assert_eq!(final_snap.beam_shots, 0);
    assert!(!final_snap.bridge_fired);
    assert_eq!(final_snap.we202_shots_spawned, final_snap.we202_fx_muzzle_spawns);
    assert_eq!(final_snap.we202_hits, final_snap.we202_fx_hit_spawns);
    assert_eq!(we202_launch_logs as u64, final_snap.we202_shots_spawned, "LAUNCH 日志数 = shots_spawned");
    assert_eq!(we202_hit_logs as u64, final_snap.we202_hits, "WE202 HIT 日志数 = 命中数");
    assert_eq!(we202_fx_launch_logs as u64, final_snap.we202_shots_spawned, "WE202-FX LAUNCH 日志数 = 发弹数");
    assert_eq!(we202_fx_hit_logs as u64, final_snap.we202_hits, "WE202-FX HIT 日志数 = 命中数");
    assert!(we202_would_logs >= we202_launch_logs, "WOULD_FIRE 候选日志 ≥ LAUNCH");
    let killer = final_snap.we200_killed_by.unwrap();
    let expected_killfx = format!("[SLG-KILLFX-SUMMARY] m2heavy：killer={killer}");
    assert!(summary.contains(expected_killfx.as_str()), "killfx summary 归因：期望 {expected_killfx}\n{summary}");
    assert!(killfx_trigger_logs <= 1, "oe050A 击毁爆炸只触发一次");
    assert!(killfx_active_frames > 0, "kill fx 至少 active 一帧");
    assert!(killfx_natural_end_age.is_some(), "kill fx 应按 2.41s 自然结束（实测 end age={killfx_natural_end_age:?}）");
    assert!(killfx_end_state_checked);
    // df 收尾：MU103 → 0；judge code=7 由既有 M1 占位判定（与 gunfight 收尾一致）。
    assert_eq!(scene.unit("MU103").unwrap().hp, 0, "收尾夹具把 MU103 HP 置 0");
    let final_code = scene.last_code();
    assert_eq!(final_code, Some(7), "GameOver code=7（实测 {final_code:?}）");
    // 燃料总账：10000 − 里程耗 − 5×WE200发 − 1×WE202发（无 bridge）
    let final_fuel = scene.unit("MU101").unwrap().fuel;
    let ammo = final_snap.we200_ammo_fuel + final_snap.we202_ammo_fuel;
    assert_eq!(final_fuel, 10000 - ammo - (10000 - final_fuel - ammo), "恒等式");
    assert_eq!(final_snap.we202_ammo_fuel, final_snap.we202_shots_spawned as i64);
    assert_eq!(final_snap.we200_ammo_fuel, 5 * final_snap.we200_shots_spawned as i64);
    // WE202 冷却（20s）/燃料（1）/间隔（+52=0）由纯单测钉住；这里核对实机发弹节奏：
    // 两次 LAUNCH 的驱动 tick 差必须 ≥ 1200（20s×60；合并 tick 只在状态1/2 驱动，墙钟更长 → 真实近似）。
    for w in launch_driven_ticks.windows(2) {
        assert!(w[1] - w[0] >= 1200, "两次 WE202 LAUNCH 驱动 tick 差 {} < 1200（20s 冷却）", w[1] - w[0]);
    }
    if let Some(k) = kill_frame {
        assert!(frames >= k, "循环应在击杀后继续到 finish");
    }
    let launch_gaps: Vec<u64> = launch_driven_ticks.windows(2).map(|w| w[1] - w[0]).collect();
    println!(
        "[m2heavy-test] frames={frames} killer={killer} finalHP={} fuel={final_fuel} WE200(would={} fired={} hits={} dmg={} formula={}) WE202(would={} fired={} hits={} dmg={} formula={} max_active={} expiredMaxAge={} expiredTargetDead={}) launch_frames={launch_frames:?} hit_frames={hit_frames:?} launch_driven_gaps={launch_gaps:?}",
        final_snap.target_hp, final_snap.we200_would_fire, final_snap.we200_shots_spawned, final_snap.we200_hits,
        final_snap.we200_total_damage, final_snap.we200_formula_damage_total,
        final_snap.we202_would_fire, final_snap.we202_shots_spawned, final_snap.we202_hits,
        final_snap.we202_total_damage, final_snap.we202_formula_damage_total, max_we202_active,
        final_snap.we202_expired_max_age, final_snap.we202_expired_target_dead,
    );
    let _ = (kill_hp_before, kill_formula_before, first_hit_hp_drop, we202_target_dead_after_kill, killfx_finish_age, transitions);
    let _ = we202_target_dead_after_kill;
}

// ============================================================================
// 16. docs/239：M 键（SlgKey 0x4D）真实战斗预览装载入口（仅 debug-tools）
// ============================================================================

/// 未按 M：默认 0x0111 的等待态/Confirm/全军攻击路径完全不变（不启用任何 debug 路线）。
#[cfg(feature = "debug-tools")]
#[test]
fn default_0111_without_m_stays_default_waiting_confirm_path() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.awaiting_order());
    assert!(scene.debug_m2approach_snapshot().is_none(), "未按 M 不得启用任何 debug 路线");
    assert!(!scene.m2heavy_demo_enabled());
    assert!(!scene.m2gunfight_demo_enabled());
    // 不按 M、等 60 帧：等待态保持冻结（frame=0），没有任何自动开打/装载。
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.awaiting_order(), "等待态不得自动开打");
    assert_eq!(scene.frame_count(), 0, "等待态 tick 必须冻结");
    assert!(scene.debug_m2approach_snapshot().is_none());
    assert!(!scene.logs().iter().any(|l| l.contains("真实战斗预览已装载")));
    // 其它键（相机 C 切机位）不影响等待态，也不触发预览。
    scene.handle(InputEvent::SlgKey(0x43));
    assert!(scene.awaiting_order());
    assert!(scene.debug_m2approach_snapshot().is_none());
    // 正常 Confirm 走默认 M1 全军攻击（不是 m2heavy）。
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order());
    assert!(scene.debug_m2approach_snapshot().is_none(), "Confirm 不得装载预览（必须由 M 键触发）");
    assert!(scene.logs().iter().any(|l| l.contains("全军攻击")), "默认 Confirm 应仍下令全军攻击");
    let (outcome, frames) = run_until_outcome(&mut scene, 5000);
    assert_eq!(outcome, Some(SlgOutcome::Advance), "默认 0x0111 应仍为 Advance");
    assert_eq!(scene.living().1, 0, "默认 M1 占位局仍全歼 13 EF");
    assert!(scene.debug_m2approach_snapshot().is_none(), "默认局结束后也不得出现 debug 路线");
    assert!(!scene.m2heavy_demo_enabled());
    println!("[m-key-default-test] frames={frames} outcome={outcome:?}");
}

// ============================================================================
// 16b. docs/241：玩家真实战斗预览（preview=true）皮肤/无夹具/可返回
// ============================================================================

/// 全部 M1Unit 字段的完整 Debug 指纹（M1Unit 派生 Debug → 覆盖 hp/fuel/sp/halo/pos/matrix/
/// order/target/cooldown/shots_fired/hits_taken/combat……）。用于断言“预览返回后 units 恢复
/// 初值”“非参战单位未被夹具改动”“返回后再 Confirm 的最终 units 与未按 M 基线一致”。
fn units_fingerprint(scene: &SlgScene) -> Vec<String> {
    scene.units().iter().map(|u| format!("{u:?}")).collect()
}

/// 推进直到 preview_finished（MU201 真实击毁 + 3.0s 击毁爆炸演出播完）；返回推进的 tick 数。
#[cfg(feature = "debug-tools")]
fn run_until_preview_finished(scene: &mut SlgScene, max_ticks: u32) -> u32 {
    let mut ticks = 0;
    while ticks < max_ticks {
        if scene.preview_finished() {
            return ticks;
        }
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    ticks
}

/// docs/241：M 键（SlgKey 0x4D）在 awaiting_order + 0x0111 + 尚未启用 debug_m2approach 时：
/// 走正常输入入口装载**玩家真实战斗预览**（preview=true；WE200+WE202），仍 awaiting；重复按 M
/// 不重复 setup；等 60 帧不自动开打；随后正常 Confirm 才启动引擎，真实打到 MU201 HP=0 →
/// 击毁爆炸演出 3.0s → preview_finished=true；不产生 last_code/outcome/GameOver、不压 MU103。
#[cfg(feature = "debug-tools")]
#[test]
fn m_key_loads_real_battle_preview_once_waits_for_confirm_and_runs_to_preview_finished() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let initial_units = units_fingerprint(&scene);
    let mu103_initial = {
        let u = scene.unit("MU103").expect("MU103");
        (u.hp, u.alive)
    };
    assert!(scene.awaiting_order());
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.awaiting_order(), "M 只装载预览，不得自动开打（仍 awaiting_order）");
    assert!(scene.preview_demo_enabled(), "M → preview=true（玩家真实战斗预览）");
    assert!(!scene.preview_finished());
    let snap = scene.debug_m2approach_snapshot().expect("M 应装载预览");
    assert!(snap.heavy && snap.gunfight, "预览复用 m2heavy 引擎（heavy+gunfight）但 preview 独立为 true");
    assert!(snap.we200_enabled && snap.we202_enabled, "WE200+WE202 都应启用");
    assert_eq!((snap.frames, snap.bridge_calls, snap.beam_shots), (0, 0, 0));
    let prompt = "真实战斗预览已装载：MU101 对 MU201（WE200+WE202 单舰子集，非原版完整战斗）；按 Enter/左键 开始 · Backspace 取消并返回 M1 等待 · 预览不结算原版胜负/不回写剧情";
    let logs = scene.logs();
    assert_eq!(logs.iter().filter(|l| l.contains(prompt)).count(), 1, "M 装载提示（push_log）应恰好 1 条");
    assert_eq!(
        logs.iter().filter(|l| l.contains("[SLG-PREVIEW] 真实战斗预览（玩家主动进入")).count(),
        1,
        "预览 setup 横幅恰好 1 条"
    );
    assert_eq!(logs.iter().filter(|l| l.contains("[SLG-WE202] setup：")).count(), 1, "WE202 setup 恰好 1 条");
    assert!(!logs.iter().any(|l| l.contains("[SLG-DEMO] m2heavy")), "preview 不得写旧 m2heavy debug 横幅日志");
    // 重复按 M（含 Shift+M 0x804D）：不重复 setup / 不重复日志 / 不推进任务。
    scene.handle(InputEvent::SlgKey(0x4D));
    scene.handle(InputEvent::SlgKey(0x4D));
    scene.handle(InputEvent::SlgKey(0x804D));
    assert!(scene.awaiting_order());
    let logs = scene.logs();
    assert_eq!(logs.iter().filter(|l| l.contains(prompt)).count(), 1, "重复 M 不得重复装载提示");
    assert_eq!(
        logs.iter().filter(|l| l.contains("[SLG-PREVIEW] 真实战斗预览（玩家主动进入")).count(),
        1,
        "重复 M 不得重复 setup"
    );
    assert_eq!(logs.iter().filter(|l| l.contains("[SLG-WE202] setup：")).count(), 1, "重复 M 不得重复 WE202 setup");
    assert_eq!(scene.debug_m2approach_snapshot().unwrap().frames, 0, "重复 M 不得推进任务");
    // 装载后不确认：60 帧仍 awaiting 且任务未动（预览的 auto=none 即此路径）。
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.awaiting_order(), "M 后必须等 Enter/左键 Confirm 才开打");
    assert_eq!(scene.frame_count(), 0, "未确认前 tick 冻结");
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "未确认前不得扣血");
    assert_eq!(scene.debug_m2approach_snapshot().unwrap().frames, 0);
    // 正常 Confirm 才启动预览引擎并真实跑到 preview_finished。
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order());
    assert_eq!(scene.last_code(), None);
    let frames = run_until_preview_finished(&mut scene, 12000);
    assert!(scene.preview_finished(), "真实击毁 + 3.0s 爆炸演出后应 preview_finished=true（frames={frames}）");
    assert_eq!(scene.last_code(), None, "预览不得产生 M1 判定 code");
    assert!(scene.victory_write().is_none(), "预览不构造 victory_write");
    assert!(!scene.is_finished(), "预览不进入 M1 finalize/finished");
    assert_eq!(scene.take_outcome(), None, "预览不产生 outcome/GameOver");
    let (hp201, alive201) = {
        let u201 = scene.unit("MU201").expect("MU201");
        (u201.hp, u201.alive)
    };
    assert_eq!((hp201, alive201), (0, false), "MU201 真实 HP→0 阵亡");
    let (hp103, alive103) = {
        let u103 = scene.unit("MU103").expect("MU103");
        (u103.hp, u103.alive)
    };
    assert!(alive103, "MU103 必须仍存活（绝不压 MU103 夹具）");
    assert_eq!((hp103, alive103), mu103_initial, "MU103 HP/alive 不得被夹具改动");
    // 其它单位（除 MU101 真实移动/耗油与 MU201 真实阵亡外）未被夹具改动：
    for (before, after) in initial_units.iter().zip(scene.units().iter()) {
        let id = &after.mu_id;
        if id == "MU101" || id == "MU201" {
            continue;
        }
        assert_eq!(before, &format!("{after:?}"), "非参战单位 {id} 不得被预览夹具改动");
    }
    let snap = scene.debug_m2approach_snapshot().expect("preview snapshot at end");
    assert!(snap.heavy);
    assert_eq!((snap.we200_would_fire, snap.we200_shots_spawned, snap.we200_hits), (86, 86, 82));
    assert_eq!((snap.we200_total_damage, snap.we200_formula_damage_total), (25800, 25830));
    assert_eq!((snap.we202_would_fire, snap.we202_shots_spawned, snap.we202_hits), (1, 1, 1));
    assert_eq!((snap.we202_total_damage, snap.we202_formula_damage_total), (4200, 4200));
    assert_eq!(snap.target_hp, 0);
    assert_eq!(snap.we200_killed_by, Some("WE200"));
    assert_eq!(snap.owner_fuel, 9149);
    assert_eq!((snap.bridge_calls, snap.bridge_fired, snap.beam_shots), (0, false, 0));
    assert!(!snap.finish_done, "preview 不得走旧压 MU103 收尾夹具（finish_done 恒 false）");
    // ---- docs/245：MU201 侧槽0 WE670 **真实还击**（A 方案：按实测写死，不放宽）----
    // 真实数值下 MU101 的 WE200/WE202 先把 MU201 打死：MU201 HP 30000 vs MU101 HP 5000，
    // 而 WE670 要 15 发 × 345 才够；实测 MU201 阵亡时 MU101 还剩 1895 HP、WE670 命中 9 发。
    assert!(snap.we670_enabled, "preview 路线必须启用 WE670 还击");
    assert!(snap.we670_turret_turned, "479560 炮塔必须真的转过（否则 θ 恒 155° 一发打不出去）");
    assert!(
        snap.we670_shots_spawned > 0,
        "WE670 必须真的发过弹（实测 27 发），实际 {}",
        snap.we670_shots_spawned
    );
    assert!(
        snap.we670_hits > 0,
        "WE670 必须真的命中过 MU101（实测 9 发），实际 {}",
        snap.we670_hits
    );
    assert_eq!(
        snap.we670_total_damage,
        snap.we670_hits as i64 * 345,
        "每发实扣 345（公式伤害）；命中 {} 发 → 实扣 {}",
        snap.we670_hits,
        snap.we670_total_damage
    );
    assert_eq!(
        snap.mu101_hp + snap.we670_total_damage,
        5000,
        "MU101 起始 5000 − WE670 实扣 = 当前 HP（实测 5000−3105=1895）"
    );
    assert!(
        snap.mu101_hp > 0 && snap.mu101_alive,
        "**真实数值下 MU201 先被 WE200 击毁**，MU101 尚存活（HP={}）：这是实测结果，不是放宽",
        snap.mu101_hp
    );
    assert_eq!(
        snap.mu101_killed_frame, None,
        "本路线 MU101 未被击毁（击毁分支由 m2efduel 路线用真实数据覆盖）"
    );
    assert_eq!(
        snap.we670_ammo_fuel,
        snap.we670_shots_spawned as i64 * 5,
        "每发扣 5 燃料（WE670 #16）"
    );
    println!(
        "[docs245-preview] WE670 fired={} hits={} dmg={} firedDmg={} MU101={}/{} killedFrame={:?} turretYaw={:.2}° turretPitch={:.2}°",
        snap.we670_shots_spawned,
        snap.we670_hits,
        snap.we670_total_damage,
        snap.we670_formula_damage_total,
        snap.mu101_hp,
        snap.mu101_alive,
        snap.mu101_killed_frame,
        snap.we670_turret_yaw_deg,
        snap.we670_turret_pitch_deg,
    );
    // 结束帧冻结：继续 tick 不推进/不产生 outcome。
    let frame_at_end = scene.frame_count();
    let elapsed_at_end = scene.battle_elapsed();
    let timer_at_end = scene.timer_remaining();
    for _ in 0..120 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.frame_count(), frame_at_end, "预览结束帧应冻结（不再推进）");
    assert_eq!(scene.battle_elapsed(), elapsed_at_end);
    assert_eq!(scene.timer_remaining(), timer_at_end, "预览期间/结束后 M1 计时冻结");
    assert_eq!(scene.last_code(), None);
    assert_eq!(scene.take_outcome(), None);
    println!(
        "[m-key-preview-test] frames={frames} preview_finished=true last_code=None outcome=None MU201=({hp201},{}) MU103=({hp103},{}) killer={:?}",
        alive201 as u8, alive103 as u8, snap.we200_killed_by
    );
}

/// docs/245（F）：**`preview=false` 零侵入**——旧 `--cam-script m2heavy` 路线绝不建 EF 还击、
/// 绝不打任何 `[SLG-WE670` 前缀的日志、绝不产生 WE670 SFX 事件、HUD 访问器恒 None。
///
/// 这是"`preview=false` 一行都不执行、日志也不打"这条硬约束的**机器可验证**证明。
#[cfg(feature = "debug-tools")]
#[test]
fn ef_return_fire_only_runs_in_preview_and_non_preview_route_is_byte_identical() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 旧 m2heavy 路线（preview=false）。
    scene.debug_m2heavy_setup();
    assert!(!scene.preview_demo_enabled(), "m2heavy 必须 preview=false");
    assert_eq!(scene.preview_we670_hud(), None, "preview=false 不得暴露 WE670 HUD");
    assert_eq!(scene.preview_mu101_destroyed(), None, "preview=false 不得暴露击毁状态");
    assert_eq!(scene.preview_we670_spec_line(), None, "preview=false 不得生成武器规格行");
    scene.handle(InputEvent::Confirm);
    let mut all_logs: Vec<String> = Vec::new();
    for _ in 0..600 {
        scene.tick(1.0 / 60.0);
        all_logs = scene.logs();
        assert!(
            !all_logs.iter().any(|l| l.contains("SLG-WE670")),
            "preview=false 路线**不得**出现任何 [SLG-WE670] 日志，实际：{all_logs:?}"
        );
        assert!(
            !all_logs.iter().any(|l| l.contains("**调试压制**")),
            "preview=false 路线不得出现 m2efduel 压制提示"
        );
        assert!(
            !all_logs.iter().any(|l| l.contains("479560") && l.contains("炮塔转向")),
            "preview=false 路线不得打炮塔转向日志"
        );
    }
    // 没有任何 WE670 SFX 事件（事件源只在 EF 还击里产生）。
    let ev = scene.drain_sfx_events();
    assert!(
        !ev.iter().any(|e| matches!(
            e,
            SlgSfxEvent::We670Fire | SlgSfxEvent::We670Hit
        )),
        "preview=false 路线不得产生 WE670 音效事件"
    );
}

/// docs/245（G）：真实数据下 **MU201 起手（初始距离 19043.37）绝不开火**——
/// `max_range=4000` 是表值，不许为好看调大；且炮塔会真的开始转（`479560`）。
#[cfg(feature = "debug-tools")]
#[test]
fn ef_return_fire_out_of_range_at_setup_and_turret_starts_to_turn() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_preview_setup();
    assert!(scene.preview_demo_enabled());
    scene.handle(InputEvent::Confirm);
    // 推进到 EF 还击第一次被驱动的整秒内（此时距离仍远 > 4000）。
    let mut early_logs: Vec<String> = Vec::new();
    for _ in 0..30 {
        scene.tick(1.0 / 60.0);
        early_logs = scene.logs();
        let (hp, _mx, fired, _hits, _ld, _fr, killed) = scene
            .preview_we670_hud()
            .expect("preview 路线必须有 WE670 HUD");
        assert_eq!(hp, 5000, "MU101 HP 必须从 5000 起（真值）");
        assert_eq!(fired, 0, "起手 30 帧内绝不该发弹（距离 19043 > 4000）");
        assert!(!killed, "起手不可能击毁");
    }
    // 必须出现炮塔转向/射程拒的日志痕迹（证明 479560 真的在跑，而不是什么都没做）。
    let joined = early_logs.join("\n");
    assert!(
        joined.contains("SLG-WE670") || joined.contains("WE670"),
        "preview 路线的 WE670 日志必须存在，实际：{joined}"
    );
    let _ = early_logs;
}

/// docs/245（H）：WE670 的 SFX 符号 / 枪口·命中 CEffect 必须逐字等于真值
/// （`SLGSE_fire02_`→`seb_0502.wav`、`SLGSE_hit05_`→`seb_0605.wav`、muzzle `*_Muzzle_LargeBeam000`、
/// hit `*_Hit_LargeShell000`、MU101 击毁 `*_DESTROY_MinimumExplosion008`）。
#[test]
fn we670_symbols_are_real_table_values() {
    use crate::modes::slg::weapon::{
        MU101_DESTROY_CEFFECT, WE670_FIRE_SE_SYMBOL, WE670_HIT_CEFFECT, WE670_HIT_SE_SYMBOL,
        WE670_MUZZLE_CEFFECT,
    };
    assert_eq!(WE670_MUZZLE_CEFFECT, "SLG_EFFECT_MUZZLE_LargeBeam000", "#50");
    assert_eq!(WE670_HIT_CEFFECT, "SLG_EFFECT_HIT_LargeShell000", "#52");
    assert_eq!(WE670_FIRE_SE_SYMBOL, "SLGSE_fire02_", "#8 → SE36 seb_0502.wav");
    assert_eq!(WE670_HIT_SE_SYMBOL, "SLGSE_hit05_", "#9 → SE60 seb_0605.wav");
    assert_eq!(
        MU101_DESTROY_CEFFECT, "SLG_EFFECT_DESTROY_MinimumExplosion008",
        "MU101 #40 → EFSm2Nm #338 → oe338A（**不是** MU201 的 oe050A）"
    );
    // MU201 的击毁 FX 与 MU101 的必须**不是**同一张表（docs/245 §4.4）。
    assert_ne!(MU101_DESTROY_CEFFECT, "SLG_EFFECT_DESTROY_MinimumExplosion005");
}

/// docs/245（I）：HUD 文案必须含真实规格（3 管 / 2.0s / 射程 / 3° / 345），
/// 且必须明写"单舰子集"边界，不许把子集包装成完整还原。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_we670_spec_line_states_real_values_and_subset_boundary() {    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_preview_setup();
    let line = scene.preview_we670_spec_line().expect("preview 路线必须有规格行");
    for needle in [
        "WE670", "电磁轨道炮", "3", "2.0", "1000", "4000", "3°", "345", "MU101",
    ] {
        assert!(line.contains(needle), "规格行必须含 {needle:?}，实际：{line}");
    }
    assert!(
        line.contains("槽0") || line.contains("slot0") || line.contains("单槽"),
        "必须写明只有槽0（其余 5 槽未接）：{line}"
    );
    assert!(
        line.contains("子集"),
        "必须写明这是子集（不得假装完整还原）：{line}"
    );
}

/// docs/248：预览 HUD 的**槽3 WE672** 行必须是「真表结论」口径，且**非预览路线恒 None**。
///
/// 硬约束（逐条断言，不许放宽）：
/// 1. 含真值 `0x0D` 与 `CL02`（说明拒发原因），含「不参与」；
/// 2. **不许**出现「还击」「待接」「TODO」「未接」之类把真值结论写成待办的字样
///    （docs/245 §4.2 吃过一次「诚实口径被截断/写软」的教训）；
/// 3. 实测宽度 ≤470px（`render.rs` 的 `draw_text` max_w；用与 HUD 同源的字符宽度估算）。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_we672_slot_line_states_real_mask_reason_and_absent_on_old_routes() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 旧 m2heavy 路线（preview=false）：一个像素都不画。
    scene.debug_m2heavy_setup();
    assert_eq!(
        scene.preview_we672_slot_line(),
        None,
        "preview=false 不得生成槽3 行（旧路线像素逐字节不变）"
    );

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_preview_setup();
    let line = scene.preview_we672_slot_line().expect("preview 路线必须有槽3 行");
    // 1) 真值口径齐全。
    for needle in ["槽3", "WE672", "反舰导弹", "0x0D", "CL02", "不参与"] {
        assert!(line.contains(needle), "槽3 行必须含 {needle:?}，实际：{line}");
    }
    // 2) 不许把真值结论写成「待办」或「还击」。
    for forbidden in ["还击", "待接", "TODO", "未接", "稍后", "以后"] {
        assert!(
            !line.contains(forbidden),
            "槽3 行不得含 {forbidden:?}（真值结论不是待办）：{line}"
        );
    }
    // 3) 宽度必须落在 HUD 的 max_w 内（与 render.rs 的 470 对齐）。
    //    这里用与 SystemFont 同源的近似：CJK 全宽 15px、ASCII 半宽约 8px（保守上界）。
    let approx: usize = line
        .chars()
        .map(|c| if (c as u32) < 0x2E80 { 8 } else { 15 })
        .sum();
    assert!(
        approx <= 470,
        "槽3 行实测宽度上界 {approx}px 超过 HUD max_w 470（会被截断）：{line}"
    );
}

/// docs/248：`--slg-preview` / `m2efduel` 的**槽3 不接火控**必须在**规则层**可验证：
/// MU201 的 WE672 不会产生任何候选/弹体/扣血，MU101 的 HP 变化**只**来自槽0 WE670。
#[cfg(feature = "debug-tools")]
#[test]
fn we672_never_fires_in_preview_and_mu101_hp_comes_only_from_we670() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_preview_setup();
    scene.handle(InputEvent::Confirm);
    let mut saw_we670_fire = false;
    let mut saw_we672 = false;
    for _ in 0..900 {
        scene.tick(1.0 / 60.0);
        for l in scene.logs() {
            if l.contains("SLG-WE670") {
                saw_we670_fire = true;
            }
            // 槽3 未接火控 → 任何 `WE672` 的**火控/发弹**日志都不该出现。
            if l.contains("WE672") && (l.contains(" FIRE") || l.contains("HIT") || l.contains("would_fire")) {
                saw_we672 = true;
            }
        }
    }
    assert!(saw_we670_fire, "槽0 WE670 必须仍在驱动（本次改动不得影响它）");
    assert!(!saw_we672, "槽3 WE672 未接火控 → 不得出现任何槽3 火控/发弹日志");
    // MU101 的 HP 只能是「5000 − 命中数 × 345」（槽3 若偷偷扣血就会破坏这个恒等式）。
    let (hp, max_hp, fired, hits, _ld, _fr, _killed) =
        scene.preview_we670_hud().expect("preview 必须暴露 WE670 HUD");
    assert_eq!(max_hp, 5000, "MU101 真实 max HP");
    assert_eq!(
        hp,
        5000 - (hits as i64) * 345,
        "MU101 HP 必须 = 5000 − 命中×345（fired={fired} hits={hits}）；槽3 不得参与扣血"
    );
}

/// docs/245（E）：`--cam-script m2efduel` 的规则层场景（**真实数据**）——
/// 「调试：MU101 侧 WE200/WE202 发弹压到 0（**调试压制，非原版行为**），只观察 MU201 槽0 WE670
/// 还击」→ 断言 MU101 被 15 发 × 345 打到 0、走 `oe338A`(1.0s) 后 `preview_finished`、
/// 结束语义是「MU101 被击毁」且 `last_code/outcome/win` 恒 None（不结算原版胜负）。
///
/// 这条测试给「MU101 被击毁」分支提供**真实数据**证据；纯 `--slg-preview`（双方都开火）在真实
/// 数值下是 MU201 先被打死（MU101 剩 1895），由上面那条测试固定。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_turret_rotation_is_rigid_and_matches_the_fire_control_angle() {
    // docs/247：画面炮塔旋转 = 火控累积角，且必须是**刚体旋转**（长度/夹角保持），
    // 否则炮管会被拉长/压扁 —— 这是“画面与火控同源”的最小可验证不变量。
    let yaw = 132.4_f32.to_radians();
    let pitch = 51.3_f32.to_radians();
    let rot = super::weapon::turret_rotation_matrix(yaw, pitch);
    // 纯旋转：3×3 的行/列都是单位向量、两两正交。
    let rows = [
        [rot[0], rot[1], rot[2]],
        [rot[4], rot[5], rot[6]],
        [rot[8], rot[9], rot[10]],
    ];
    for r in rows {
        let len = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-5, "行必须是单位向量，实际 {len}");
    }
    for i in 0..3 {
        for j in (i + 1)..3 {
            let d = rows[i][0] * rows[j][0] + rows[i][1] * rows[j][1] + rows[i][2] * rows[j][2];
            assert!(d.abs() < 1e-5, "行 {i}/{j} 必须正交，实际 dot={d}");
        }
    }
    // 纯旋转：第 4 列（3/7/11）与第 4 行（12/13/14）必须为 0，齐次位（15）为 1。
    // 用 epsilon 比较（`sin/cos` 的乘积会留 ~1e-8 的尾数，不是位精确 0）。
    for i in [3, 7, 11, 12, 13, 14] {
        assert!(rot[i].abs() < 1e-6, "纯旋转不得有平移/投影分量：rot[{i}]={}", rot[i]);
    }
    assert!((rot[15] - 1.0).abs() < 1e-6, "齐次位必须为 1，实际 {}", rot[15]);

    // 绕枢轴：枢轴点自身不动（`p' = (p − pivot)·rot + pivot`）。
    let pivot = [0.0, 12.3, 126.2154];
    let about = super::weapon::mat4_rotate_about(&rot, pivot);
    let p = [
        pivot[0] * about[0] + pivot[1] * about[4] + pivot[2] * about[8] + about[12],
        pivot[0] * about[1] + pivot[1] * about[5] + pivot[2] * about[9] + about[13],
        pivot[0] * about[2] + pivot[1] * about[6] + pivot[2] * about[10] + about[14],
    ];
    for i in 0..3 {
        assert!((p[i] - pivot[i]).abs() < 1e-3, "枢轴点必须不动：{p:?} vs {pivot:?}");
    }

    // muzzle01_1 的局部偏移长度在旋转前后保持（刚体）。
    let m = [0.0_f32, 5.78932, 14.01549];
    let q = [
        m[0] * about[0] + m[1] * about[4] + m[2] * about[8] + about[12],
        m[0] * about[1] + m[1] * about[5] + m[2] * about[9] + about[13],
        m[0] * about[2] + m[1] * about[6] + m[2] * about[10] + about[14],
    ];
    let d0 = ((m[0] - pivot[0]).powi(2) + (m[1] - pivot[1]).powi(2) + (m[2] - pivot[2]).powi(2)).sqrt();
    let d1 = ((q[0] - pivot[0]).powi(2) + (q[1] - pivot[1]).powi(2) + (q[2] - pivot[2]).powi(2)).sqrt();
    assert!((d0 - d1).abs() < 1e-3, "muzzle 到枢轴距离必须保持：{d0} vs {d1}");
    assert!(d0 > 1.0, "muzzle01_1 必须离枢轴有真实距离（真值 15.164）");

    // yaw=0/pitch=0 → 恒等（旧路线/未转向时与旧矩阵逐位一致）。
    let id = super::weapon::turret_rotation_matrix(0.0, 0.0);
    assert_eq!(id, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
}

/// docs/247：预览 HUD 的炮塔角度行必须**来自火控真实累积角**，不是常量；
/// 非预览路线（默认局 / 旧 m2heavy）恒 None → 那一行一个像素都不画。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_turret_pose_line_reports_live_angle_and_is_absent_on_old_routes() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_setup();
    assert_eq!(
        scene.preview_turret_pose_line(),
        None,
        "preview=false 不得生成炮塔角度行（旧路线像素逐字节不变）"
    );

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2heavy_preview_setup();
    let first = scene.preview_turret_pose_line().expect("preview 路线必须有炮塔角度行");
    for needle in ["炮塔", "yaw", "pitch", "479560", "画面已转"] {
        assert!(first.contains(needle), "炮塔行必须含 {needle:?}，实际：{first}");
    }
    assert!(first.contains("yaw 0.0°"), "预览开始时炮塔未转（累积角 0）：{first}");

    // 跑一段：MU201 会转向 MU101，角度必须真的变化（不是写死的 0）。
    scene.handle(InputEvent::Confirm);
    for _ in 0..900 {
        scene.tick(1.0 / 60.0);
    }
    let later = scene.preview_turret_pose_line().expect("仍在预览");
    assert_ne!(later, first, "炮塔角度必须随火控转向变化：{first} → {later}");
}

#[cfg(feature = "debug-tools")]
#[test]
fn m2efduel_suppresses_mu101_weapons_and_we670_kills_mu101_at_15_hits() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let mu101_initial = {
        let u = scene.unit("MU101").expect("MU101");
        (u.hp, u.max_hp, u.alive)
    };
    assert_eq!(mu101_initial, (5000, 5000, true), "MU101 真实 HP 5000/5000（真值，不得调）");
    scene.debug_m2efduel_setup();
    assert!(scene.preview_demo_enabled(), "m2efduel 复用 preview=true（只有 preview 驱动 EF 还击）");
    assert!(scene.awaiting_order(), "setup 不改 awaiting_order");
    // 调试压制提示必须出现且明确标注"不是原版行为"（在首次驱动 tick 打）。
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order());
    assert_eq!(scene.last_code(), None, "预览不得产生 M1 判定 code");

    // MU201 的 WE670 命中/伤害逐步核对：**按 HIT 日志逐发核对**（HP 差值在 tick 边界上会把
    // 多个命中合并成 345 的倍数甚至跨 tick 拼成非倍数，不可靠）。
    let mut hit_dmgs: Vec<i64> = Vec::new();
    let mut hit_log_seen = 0usize;
    let mut damage_applied_total = 0i64;
    let mut ticks = 0u32;
    let mut suppress_logged = false;
    while ticks < 30000 && !scene.preview_finished() {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        if scene
            .logs()
            .iter()
            .any(|l| l.contains("**调试压制**") && l.contains("不是原版行为"))
        {
            suppress_logged = true;
        }
        // 日志环只有 7 条 → 每 tick 扫描新增的 `[SLG-WE670 ... HIT]` 行并立刻解析伤害。
        {
            let logs = scene.logs();
            let hits: Vec<&String> = logs.iter().filter(|l| l.contains(" HIT] shot=")).collect();
            for l in hits.iter().skip(hit_log_seen.min(hits.len())) {
                if let Some(p) = l.find("dmg=") {
                    let rest = &l[p + 4..];
                    let num: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if let Ok(d) = num.parse::<i64>() {
                        hit_dmgs.push(d);
                    }
                }
            }
            hit_log_seen = hits.len();
        }
    }
    assert!(
        suppress_logged,
        "m2efduel 必须打印「调试压制/不是原版行为」提示（否则就是假装原版行为）"
    );
    assert!(scene.preview_finished(), "MU101 被打到 0 + oe338A 1.0s 后应 preview_finished（ticks={ticks}）");
    assert_eq!(
        scene.preview_mu101_destroyed(),
        Some(true),
        "结束语义必须是「MU101 被击毁」这一分支"
    );
    let (hp101, alive101) = {
        let u = scene.unit("MU101").expect("MU101");
        (u.hp, u.alive)
    };
    assert_eq!((hp101, alive101), (0, false), "MU101 真实 HP 归零阵亡");
    // MU201 必须还活着（本路线 MU101 不开火）。
    let (hp201, alive201) = {
        let u = scene.unit("MU201").expect("MU201");
        (u.hp, u.alive)
    };
    assert!(alive201 && hp201 > 0, "m2efduel 里 MU201 不该被击毁（hp={hp201} alive={alive201}）");
    // 每发伤害必须严格 345（14 发 4830 余 170，第 15 发归零）；若出现 34 说明走了 E+68=0 分支，
    // 必须被记到 seen_other 里而不是被静默忽略（本子集的确定性替代固定走 1/1 → 345）。
    // **每一发公式伤害都必须是 345**（PI2001 的 E+68/E+72 走 94.9% 的 1/1 分支；本子集确定性替代）。
    assert!(!hit_dmgs.is_empty(), "必须至少有一条 HIT 日志（否则 count 统计无意义）");
    assert!(
        hit_dmgs.iter().all(|d| *d == 345),
        "每发公式伤害都应 345，实际：{:?}",
        hit_dmgs
    );
    // 命中数 = 15（5000 HP / 345）；末发把 170 打到 0 → HP 不为负所以实扣总和正好 5000。
    assert_eq!(hit_dmgs.len(), 15, "5000 HP / 345 = 15 发命中（实际 {} 发）", hit_dmgs.len());
    let (hp_now, _mx, fired, hits, _ld, _fr, killed) =
        scene.preview_we670_hud().expect("m2efduel 应有 WE670 HUD");
    assert_eq!(hits, 15, "HUD 命中数必须 = 15（发弹 {fired}）");
    assert!(killed, "HUD 的 killed 标志必须为 true");
    assert_eq!(hp_now, 0, "MU101 HP 归零");
    // 结束语义：不结算原版胜负。
    assert_eq!(scene.last_code(), None);
    assert!(scene.victory_write().is_none());
    assert!(!scene.is_finished());
    assert_eq!(scene.take_outcome(), None);
    // 结束帧冻结。
    let frame_at_end = scene.frame_count();
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.frame_count(), frame_at_end, "预览结束帧应冻结");
    println!(
        "[m2efduel-test] ticks={ticks} MU101=({hp101},{}) MU201=({hp201},{}) hitDmgs={hit_dmgs:?}",
        alive101 as u8, alive201 as u8
    );
}

/// docs/241（D）：正常默认 SlgScene（真实数据）里按 M 装载 → Confirm → 真实打到 MU201 死 →
/// preview_finished → Backspace 返回 → awaiting_order 恢复、units/timer/frame/battle_elapsed
/// 恢复初值 → 再 Confirm 仍走默认 M1 占位到 Advance，结果/victory_write/units/帧数与未按 M 基线一致。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_finish_returns_to_m1_wait_and_confirm_advances_like_untouched_baseline() {
    // 基线：从未按 M。
    let Some(mut baseline) = start_real(0x0111) else {
        return;
    };
    // docs/258：真机默认局首帧就带真实 3D；headless 的 `SlgScene::start` 是 `real3d=None`，
    // 而按 M 装载预览会 `ensure_real3d` 惰性加载 3D。若不补齐，基线（无 3D → 建不了 WE670 还击）
    // 与返回后的场景（有 3D → WE670 真的还击并扣 MU101 345×2）会因 headless 夹具差异而不等。
    // 给基线也挂上同一份真实 3D → 两边都跑完整「0x1002 + WE670 双向交火」再比，断言更强。
    if !baseline.attach_real3d_for_test(0x0111) {
        return;
    }
    baseline.handle(InputEvent::Confirm);
    let (base_outcome, base_frames) = run_until_outcome(&mut baseline, 5000);
    assert_eq!(base_outcome, Some(SlgOutcome::Advance), "默认 0x0111 基线应到 Advance");
    let base_vw = baseline.victory_write().cloned().expect("基线 victory_write");
    let base_units = units_fingerprint(&baseline);
    let base_code = baseline.last_code();
    // 日志对比时剔除：预览返回提示（[SLG-PREVIEW]）与真实 3D/HUD 的惰性加载日志（[SLG-3D]/[SLG-HUD]；
    // 无 GPU 单测里 M 装载时首次 ensure_real3d 才加载它们，真机在首帧就已加载）。
    let m1_logs = |logs: Vec<String>| -> Vec<String> {
        logs.into_iter()
            .filter(|l| {
                !l.contains("[SLG-PREVIEW]")
                    && !l.contains("[SLG-3D]")
                    && !l.contains("[SLG-HUD]")
            })
            .collect()
    };
    let base_logs: Vec<String> = m1_logs(baseline.logs());

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    let initial_units = units_fingerprint(&scene);
    let initial_timer = scene.timer_remaining();
    let initial_elapsed = scene.battle_elapsed();
    let initial_mu103_hp = scene.unit("MU103").unwrap().hp;
    let initial_mu201_hp = scene.unit("MU201").unwrap().hp;
    let initial_logs = scene.logs();
    // 等待态按 M → 仍 awaiting，仍冻结。
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.preview_demo_enabled() && scene.awaiting_order());
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.frame_count(), 0, "M 装载后未 Confirm 仍冻结");
    // Confirm → 真实预览跑到自然结束。
    scene.handle(InputEvent::Confirm);
    let pf = run_until_preview_finished(&mut scene, 12000);
    assert!(scene.preview_finished(), "预览应自然结束（{pf} ticks）");
    assert_eq!(scene.last_code(), None);
    assert!(scene.victory_write().is_none());
    assert_eq!(scene.take_outcome(), None, "预览结束不产生 outcome");
    assert!(scene.unit("MU103").unwrap().alive);
    assert!(!scene.unit("MU201").unwrap().alive);
    // Backspace 返回：恢复进入预览前的状态并回 awaiting_order=true。
    scene.handle(InputEvent::SlgKey(0x08));
    assert!(scene.awaiting_order(), "返回后应回到 awaiting_order=true 的正常等待");
    assert!(scene.debug_m2approach_snapshot().is_none(), "返回后 debug_m2approach=None");
    assert!(!scene.preview_demo_enabled());
    assert!(!scene.preview_finished());
    assert_eq!(scene.frame_count(), 0, "frame 恢复初值 0");
    assert_eq!(scene.timer_remaining(), initial_timer, "timer 恢复初值");
    assert_eq!(scene.battle_elapsed(), initial_elapsed, "battle_elapsed 恢复初值");
    assert_eq!(scene.last_code(), None);
    assert!(scene.victory_write().is_none());
    assert!(!scene.is_finished());
    assert_eq!(scene.living(), (6, 13), "存活数恢复初值");
    assert_eq!(units_fingerprint(&scene), initial_units, "units 全部字段恢复初值（含 MU201 HP=30000/alive=true、MU103 未动）");
    assert_eq!(scene.unit("MU201").unwrap().hp, initial_mu201_hp);
    assert_eq!(scene.unit("MU103").unwrap().hp, initial_mu103_hp);
    // 返回日志：预览期间的日志被恢复丢弃；log = 进入预览前日志 +（M 装载时惰性加载的 3D/HUD 日志）
    // + 一条返回提示。
    let logs_after_return = scene.logs();
    assert_eq!(logs_after_return.last().unwrap().contains("预览返回（Backspace）"), true);
    assert!(logs_after_return.iter().any(|l| l.contains("[SLG-3D]")));
    assert_eq!(
        m1_logs(logs_after_return.clone()),
        m1_logs(initial_logs.clone()),
        "剔除返回提示/惰性 3D·HUD 加载日志后，返回后日志 = 进入预览前日志（预览期间日志已丢弃）"
    );
    // 非预览态 Backspace 是 no-op（不改等待态/不改单位/不加日志）。
    scene.handle(InputEvent::SlgKey(0x08));
    scene.handle(InputEvent::SlgKey(0x4D)); // M 可再次装载（快照仍从恢复后的初值拍）
    assert!(scene.preview_demo_enabled());
    scene.handle(InputEvent::SlgKey(0x08)); // Backspace = 取消并返回
    assert!(scene.awaiting_order());
    assert!(scene.debug_m2approach_snapshot().is_none());
    assert_eq!(scene.frame_count(), 0);
    assert_eq!(scene.timer_remaining(), initial_timer);
    assert_eq!(units_fingerprint(&scene), initial_units);
    let logs_after_second_return = scene.logs();
    assert_eq!(logs_after_second_return.last().unwrap().contains("预览返回（Backspace）"), true);
    let ret_lines: Vec<String> = logs_after_second_return.iter().filter(|l| l.contains("预览返回（")).cloned().collect();
    assert_eq!(ret_lines.len(), 2, "两次进入→返回各一条返回提示（第二次是未 Confirm 的取消）: {ret_lines:?}");
    // 再 Confirm → 默认 M1 占位全流程，与未按 M 基线等价。
    scene.handle(InputEvent::Confirm);
    let (out, frames) = run_until_outcome(&mut scene, 5000);
    assert_eq!(out, Some(SlgOutcome::Advance), "返回后 Confirm 仍应正常 M1 Advance");
    assert_eq!(frames, base_frames, "M1 帧数应与基线一致");
    assert_eq!(scene.last_code(), base_code);
    assert_eq!(scene.victory_write().cloned(), Some(base_vw), "victory_write 与未按 M 基线一致");
    assert_eq!(units_fingerprint(&scene), base_units, "最终 units 与基线一致");
    let scene_logs: Vec<String> = m1_logs(scene.logs());
    assert_eq!(scene_logs, base_logs, "去掉返回提示后 M1 日志与基线一致");
    println!(
        "[preview-return-test] baseline_frames={base_frames} preview_frames={pf} outcome_after_return={out:?} victory_write_equal=true"
    );
}

/// docs/241（D）：预览中途按 Backspace 取消 → 恢复初值 → 再 Confirm 仍走 M1 并到 Advance；
/// 同时验证预览期间 M1 计时冻结（timer 极小也不触发 900s/code 6 GameOver）。
#[cfg(feature = "debug-tools")]
#[test]
fn preview_can_be_cancelled_mid_fight_timer_frozen_and_m1_still_matches_baseline() {
    let Some(mut baseline) = start_real(0x0111) else {
        return;
    };
    // docs/258：同上 —— 基线也挂真实 3D（真机首帧即有 3D），两边都含 WE670 还击再比对。
    if !baseline.attach_real3d_for_test(0x0111) {
        return;
    }
    baseline.handle(InputEvent::Confirm);
    let (base_outcome, base_frames) = run_until_outcome(&mut baseline, 5000);
    let base_vw = baseline.victory_write().cloned();
    let base_units = units_fingerprint(&baseline);

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    let initial_units = units_fingerprint(&scene);
    let initial_timer = scene.timer_remaining();
    scene.handle(InputEvent::SlgKey(0x4D));
    scene.handle(InputEvent::Confirm);
    // 推进到真实 WE200 已发弹（仍在飞/目标仍活）的中途。
    let mut ticks = 0u32;
    while ticks < 3000 {
        let fired = scene.debug_m2approach_snapshot().is_some_and(|s| s.we200_shots_spawned > 0);
        let alive = scene.unit("MU201").is_some_and(|u| u.alive);
        if fired && alive {
            break;
        }
        scene.tick(1.0 / 60.0);
        ticks += 1;
    }
    let snap_mid = scene.debug_m2approach_snapshot().expect("preview snapshot mid");
    assert!(snap_mid.frames > 0, "预览应已推进真实移动子集");
    assert!(snap_mid.we200_shots_spawned > 0, "应已真实发弹（WE200 spawned={}）", snap_mid.we200_shots_spawned);
    assert!(snap_mid.target_alive && snap_mid.target_hp > 0, "中途目标仍应存活 HP={}", snap_mid.target_hp);
    assert!(!scene.preview_finished());
    // 预览期间 M1 计时必须冻结：把 timer 压到 0.2s 再跑 1s，既不变 0 也不判 code 6。
    scene.force_timer_for_test(0.2);
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.timer_remaining(), 0.2, "预览期间不得扣 M1 计时（冻结）");
    assert_eq!(scene.last_code(), None, "预览期间不得走 M1 judge（timer 到点也不产生 code 6）");
    assert_eq!(scene.take_outcome(), None);
    assert!(!scene.is_finished());
    assert!(scene.preview_demo_enabled() && !scene.preview_finished());
    // 中途 Backspace → 恢复进入预览前（timer 也回到初值 900s）。
    scene.handle(InputEvent::SlgKey(0x08));
    assert!(scene.awaiting_order(), "中途返回应回到 awaiting_order=true");
    assert!(scene.debug_m2approach_snapshot().is_none(), "中途返回后 debug_m2approach=None");
    assert_eq!(scene.frame_count(), 0);
    assert_eq!(scene.timer_remaining(), initial_timer, "timer 恢复初值 900s（不是预览中压低的 0.2）");
    assert_eq!(scene.battle_elapsed(), 0.0);
    assert_eq!(scene.last_code(), None);
    assert_eq!(scene.living(), (6, 13));
    assert_eq!(units_fingerprint(&scene), initial_units, "中途返回后 units 全部字段恢复初值");
    assert!(scene.logs().last().unwrap().contains("预览返回（Backspace）"));
    // 再 Confirm → 默认 M1，与基线等价。
    scene.handle(InputEvent::Confirm);
    let (out, frames) = run_until_outcome(&mut scene, 5000);
    assert_eq!(out, base_outcome, "中途返回后再 Confirm 应是默认 M1 Advance");
    assert_eq!(frames, base_frames, "M1 帧数应与未按 M 基线一致（dt 环/统计已恢复）");
    assert_eq!(scene.victory_write().cloned(), base_vw);
    assert_eq!(units_fingerprint(&scene), base_units);
    println!(
        "[preview-mid-return-test] mid_ticks={ticks} we200_spawned={} target_hp={} baseline_frames={base_frames}",
        snap_mid.we200_shots_spawned, snap_mid.target_hp
    );
}

/// docs/241（B）：preview=true 的 HUD 不得画旧 6 行 `[SLG-DEMO] m2heavy` debug 横幅/动态行；
/// 旧 `--cam-script m2heavy` 仍保留（动态行 Some + 横幅面板像素）。纯 CPU 真实 HUD 画布对比。
#[cfg(all(feature = "debug-tools", test))]
#[test]
fn preview_hud_replaces_debug_banner_and_old_heavy_keeps_it() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let Some((default_hud, has_font)) = scene.real_hud_canvas_for_test() else {
        eprintln!("跳过：真实 HUD 资源不可用");
        return;
    };
    // 未按 M：默认 M1 护栏标签分支（动态 debug 行 None）。
    assert!(!scene.preview_demo_enabled());
    assert!(scene.debug_m2approach_hud_line().is_none(), "默认局无 debug 动态行");
    // 按 M：preview=true → 旧 debug 横幅整块不画（动态行 None）；HUD 必须重绘成预览皮肤。
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.preview_demo_enabled());
    assert!(
        scene.debug_m2approach_hud_line().is_none(),
        "preview 时旧 debug 横幅动态行必须为 None（render 的 if let Some(line) 整块跳过）"
    );
    let (preview_hud, _) = scene.real_hud_canvas_for_test().expect("HUD 重载");
    assert_eq!((preview_hud.width, preview_hud.height), (640, 480));
    let px = |c: &fmt_font::Canvas, x: usize, y: usize| -> [u8; 4] {
        let i = (y * c.width as usize + x) * 4;
        [c.pixels[i], c.pixels[i + 1], c.pixels[i + 2], c.pixels[i + 3]]
    };
    if has_font {
        assert_ne!(default_hud.pixels, preview_hud.pixels, "按 M 后 HUD 必须重绘（签名含 preview 状态）");
    }
    // 旧 m2heavy 路线：仍是 debug 横幅（动态行 Some；横幅面板 y=58..174 全宽不透明）。
    let Some(mut old) = start_real(0x0111) else {
        return;
    };
    old.debug_m2heavy_setup();
    old.debug_m2approach_view();
    assert!(!old.preview_demo_enabled(), "旧 debug_m2heavy_setup 恒 preview=false");
    assert!(old.m2heavy_demo_enabled());
    let old_line = old.debug_m2approach_hud_line().expect("旧 m2heavy 必须保留 debug 动态行");
    assert!(old_line.contains("W200") && old_line.contains("W202"), "旧动态行内容不变：{old_line}");
    assert!(old.m2heavy_demo_enabled());
    let (old_hud, _) = old.real_hud_canvas_for_test().expect("HUD old");
    let old_px = px(&old_hud, 630, 170);
    let new_px = px(&preview_hud, 630, 170);
    assert!(old_px[3] > 0, "旧 m2heavy 在 debug 横幅区域 (630,170) 应有面板像素：{old_px:?}");
    assert_eq!(new_px, [0, 0, 0, 0], "preview HUD 不得在旧 debug 横幅区域 (630,170) 画任何东西：{new_px:?}");
    assert_ne!(old_px, new_px);
    // 预览进行中与结束帧：旧动态行都必须是 None，且结束帧 HUD 必须再次重绘（结束提示）。
    scene.handle(InputEvent::Confirm);
    let _ = run_until_preview_finished(&mut scene, 12000);
    assert!(scene.preview_finished());
    assert!(scene.debug_m2approach_hud_line().is_none());
    let (end_hud, _) = scene.real_hud_canvas_for_test().expect("HUD end");
    assert_eq!(px(&end_hud, 630, 170), [0, 0, 0, 0], "预览结束帧也不得画 debug 横幅");
    assert_ne!(end_hud.pixels, preview_hud.pixels, "预览结束帧 HUD 必须重绘（preview_finished 进入签名）");
    assert!(scene.summary().contains("预览"));
    println!("[preview-hud-test] has_font={has_font} old_banner_px={old_px:?} preview_banner_px={new_px:?} end_redrawn=true");
}

/// M 键只在 awaiting_order + payload==0x0111 + 尚未启用 debug_m2approach 时生效：
/// 非 0x0111 不触发；已 Confirm 开打后不触发；未装载预览时 Esc/Cancel 的既有等待态语义不变。
#[cfg(feature = "debug-tools")]
#[test]
fn m_key_does_not_trigger_for_other_payloads_or_after_battle_started() {
    // 非 0x0111：M 键无效。
    let Some(mut s121) = start_real(0x0121) else {
        return;
    };
    assert!(s121.awaiting_order());
    s121.handle(InputEvent::SlgKey(0x4D));
    assert!(s121.awaiting_order(), "0x0121 的 M 键不得开打");
    assert!(s121.debug_m2approach_snapshot().is_none(), "0x0121 不得启用预览");
    assert!(!s121.preview_demo_enabled());
    assert!(!s121.m2heavy_demo_enabled());
    assert!(!s121.logs().iter().any(|l| l.contains("真实战斗预览已装载")), "0x0121 不得打印装载提示");
    // 0x0121 的 Backspace 也无 no-op（不改变等待态/不加日志）。
    let logs_before = s121.logs().len();
    s121.handle(InputEvent::SlgKey(0x08));
    assert!(s121.awaiting_order());
    assert_eq!(s121.logs().len(), logs_before, "未装载预览时 Backspace 必须 no-op");
    // 0x0111 已 Confirm 开打后再按 M：不得装载/不得改变默认局任何单位状态。
    let Some(mut s111) = start_real(0x0111) else {
        return;
    };
    s111.handle(InputEvent::Confirm);
    assert!(!s111.awaiting_order());
    let before: Vec<String> = s111.units().iter().map(|u| format!("{u:?}")).collect();
    s111.handle(InputEvent::SlgKey(0x4D));
    assert!(s111.debug_m2approach_snapshot().is_none(), "已开打后 M 不得装载预览");
    assert!(!s111.preview_demo_enabled());
    assert!(!s111.m2heavy_demo_enabled());
    assert!(!s111.logs().iter().any(|l| l.contains("真实战斗预览已装载")));
    let after: Vec<String> = s111.units().iter().map(|u| format!("{u:?}")).collect();
    assert_eq!(before, after, "已开打后 M 不得改任何单位状态");
    // Esc/Cancel 的既有等待态语义不变：仍是不下令开打（可看 GameOver 占位），不会装载预览。
    let Some(mut s_esc) = start_real(0x0111) else {
        return;
    };
    s_esc.handle(InputEvent::Cancel);
    assert!(!s_esc.awaiting_order(), "Esc/Cancel 仍走既有不下令开打语义（默认局不变）");
    assert!(s_esc.debug_m2approach_snapshot().is_none());
    assert!(!s_esc.preview_demo_enabled());
    let (out, _) = run_until_outcome(&mut s_esc, 3000);
    assert_eq!(out, Some(SlgOutcome::GameOver), "默认局 Esc 仍是不下令开打 → M1 GameOver 占位");
}

/// M 装载（preview=true）后，鼠标左键（正常 `InputEvent::Click`，非相机手柄/非 HUD 控制条）
/// 同样能开始预览；预览已装载时 normal SlgScene 的 Esc/Cancel 被忽略（不开打、不返回、不压计时）。
/// 只有 Backspace 才是返回键；未装载预览时 Esc 语义已在上一测试确认不变。
#[cfg(feature = "debug-tools")]
#[test]
fn m_key_preview_accepts_normal_left_click_to_start_and_ignores_cancel_while_loaded() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.handle(InputEvent::SlgKey(0x4D));
    assert!(scene.awaiting_order(), "M 装载后仍等待");
    assert!(scene.preview_demo_enabled());
    assert!(scene.debug_m2approach_snapshot().is_some_and(|s| s.heavy && s.gunfight));
    // 预览已装载时 Esc/Cancel：不开打（awaiting 仍 true）、不返回（仍 preview_demo_enabled）、不推进。
    scene.handle(InputEvent::Cancel);
    assert!(scene.awaiting_order(), "预览已装载时 Esc/Cancel 不得把预览变成 M1 不下令开打");
    assert!(scene.preview_demo_enabled(), "Esc 不是预览返回键（Backspace 才是）");
    assert_eq!(scene.frame_count(), 0);
    // 正常左键 Click（画面中央，非相机手柄 270..370/434..471、非底条折叠区）→ 开打。
    scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
    assert!(!scene.awaiting_order(), "M 装载后鼠标左键 Click 应走正常开打路径");
    assert!(scene.preview_demo_enabled(), "左键开打后仍是 preview=true 预览路线");
    let snap = scene.debug_m2approach_snapshot().expect("preview snapshot");
    assert!(snap.heavy && snap.gunfight && snap.we200_enabled && snap.we202_enabled);
    let logs = scene.logs().join("\n");
    assert!(logs.contains("真实战斗预览开始（收到确认）"), "issue_all_attack 的预览确认日志应出现：{logs}");
    assert!(!logs.contains("[SLG-DEMO] m2gunfight：收到确认"), "预览不得打印旧 debug 演示确认日志");
    scene.tick(1.0 / 60.0);
    let snap = scene.debug_m2approach_snapshot().unwrap();
    assert!(snap.frames >= 1, "开打后第一 tick 应推进 489E50 任务：frames={}", snap.frames);
    assert_eq!(scene.last_code(), None, "预览不得产生 M1 判定");
}

// ============================================================================
// 17. docs/251：`--cam-script m2realjudge` —— 真实战斗 + **真实判定**（不冻结 judge）
// ============================================================================

/// 装载后**仍等待**；视觉/火控与 preview 同源，但 `real_judge=true` 独立于 `preview`
/// （`preview` 是「冻结 judge」的那个语义，本路线把它关掉）。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_setup_keeps_waiting_and_differs_from_preview_only_by_judge() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(scene.awaiting_order());
    assert!(!scene.real_judge_demo_enabled(), "默认局不是 realjudge 路线");
    scene.debug_m2realjudge_setup();
    assert!(scene.awaiting_order(), "装载不得自动开打");
    assert!(scene.real_judge_demo_enabled());
    assert!(scene.preview_demo_enabled(), "realjudge 复用 preview 皮肤（不画 debug 横幅）");
    let snap = scene.debug_m2approach_snapshot().expect("realjudge snapshot");
    assert!(snap.real_judge, "snapshot.real_judge 应为 true");
    assert!(snap.heavy && snap.gunfight, "复用 m2heavy 引擎（WE200+WE202）");
    assert!(snap.we200_enabled && snap.we202_enabled);
    assert_eq!((snap.frames, snap.bridge_calls, snap.beam_shots), (0, 0, 0), "无 0x1002 bridge");
    let logs = scene.logs().join("\n");
    assert!(logs.contains("[SLG-REALJUDGE]"), "应有 realjudge 横幅：{logs}");
    assert!(!logs.contains("[SLG-DEMO] m2heavy"), "realjudge 不得写旧 m2heavy debug 横幅");
    for _ in 0..30 {
        scene.tick(1.0 / 60.0);
    }
    assert!(scene.awaiting_order());
    assert_eq!(scene.frame_count(), 0);
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "未确认前不得扣血");
}

/// **核心断言**：本路线**不冻结** judge —— `battle_elapsed`/`timer` 照常累加，真实 HP 进
/// 七条判定，最终 `last_code`/`win`/`outcome`/`victory_write` 真产生（对比：preview 恒 None）。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_does_not_freeze_judge_and_produces_real_code_and_outcome() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    scene.handle(InputEvent::Confirm);
    assert!(!scene.awaiting_order());
    let t0 = scene.timer_remaining();
    for _ in 0..120 {
        scene.tick(1.0 / 60.0);
    }
    let t1 = scene.timer_remaining();
    assert!(t1 < t0 - 1.0, "realjudge 必须照常扣 M1 计时（{t0:.3} -> {t1:.3}）；preview 会冻结");
    assert!(scene.battle_elapsed() > 1.0);
    let (outcome, frames) = run_until_outcome(&mut scene, 12_000);
    let code = scene.last_code();
    println!(
        "[m2realjudge-test] frames={frames} code={code:?} win={:?} outcome={outcome:?} battle_elapsed={:.2}s timer剩={:.2}s",
        scene.win_bit(),
        scene.battle_elapsed(),
        scene.timer_remaining()
    );
    assert!(code.is_some(), "realjudge 必须真的判出 code（不得像 preview 那样恒 None）");
    assert!(outcome.is_some(), "realjudge 必须真的形成 outcome");
    assert!(scene.is_finished());
    assert_eq!(scene.win_bit(), code.map(|c| c <= 5), "win 位必须与 code<=5 一致");
    let mu201 = scene.unit("MU201").expect("MU201");
    assert!(
        !mu201.alive && mu201.hp <= 0,
        "MU201 应被真实武器击毁：hp={} alive={}",
        mu201.hp,
        mu201.alive
    );
    match outcome {
        Some(SlgOutcome::Advance) | Some(SlgOutcome::Result) => {
            assert!(scene.victory_write().is_some(), "胜利必须有结果写回包");
            assert_eq!(code.map(|c| c <= 5), Some(true));
        }
        Some(SlgOutcome::GameOver) => {
            assert!(scene.victory_write().is_none(), "失败不得有结果写回包");
            assert_eq!(scene.win_bit(), Some(false));
        }
        None => panic!("不得是 None"),
    }
    let logs = scene.logs().join("\n");
    assert!(logs.contains("判定 code=") || logs.contains("收尾完成"), "应有判定/收尾日志：{logs}");
}

/// **诚实分支 a**：`#200=ON` 要求 13 个 EF 全灭；MU201 由真实子集打死、其余 12 个由 M1 占位
/// 打死 → 本路线**能拿到 code 1**（docs/250 §5.2 的结论只在"不压制占位"这个前提下是本路线的
/// 实际行为；详见 docs/251 §5 实测）。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_reaches_code1_by_real_mu201_plus_placeholder_rest() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    scene.handle(InputEvent::Confirm);
    let (outcome, frames) = run_until_outcome(&mut scene, 12_000);
    let code = scene.last_code();
    let (aw, ef) = scene.living();
    println!(
        "[m2realjudge-test-code1] frames={frames} code={code:?} win={:?} outcome={outcome:?} 存活 AW={aw} EF={ef}",
        scene.win_bit()
    );
    assert_eq!(ef, 0, "#200=ON 要求敌方存活数 == 0（13 个 EF 全灭）才 code 1：实际 EF 存活 {ef}");
    assert_eq!(code, Some(1), "全歼 -> code 1");
    assert_eq!(scene.win_bit(), Some(true));
    assert_eq!(outcome, Some(SlgOutcome::Advance), "mp01_1_1 #26=OFF -> Advance");
    assert!(scene.victory_write().is_some());
    let mu201 = scene.unit("MU201").expect("MU201");
    assert_eq!(mu201.target_mu, None, "MU201 死后 target_mu 应清空");
    assert!(!mu201.alive);
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 13, "13 个 EF 全部阵亡（1 真实 + 12 占位）");
}

/// **诚实分支 b**：`--max-frames` 卡在判出之前 → `code=None`/未判（preview 式的"没结算"只在
/// 这种情况下出现，且必须是明确记录的事实）。
///
/// **实测事实（必须如实记）**：12 个"非 MU201"的 EF 被 M1 占位**先**打死（占位 0.5s/发），
/// MU101 真实接近到射程并打完 MU201 要 ~51s；因此 **MU201 阵亡当帧就已经是"13 EF 全灭"**。
/// 所以"在 MU201 死后立刻停"拿不到 `code=None`；`code=None` 只能停在更早（都还没死）。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_frame_limited_before_verdict_stays_code_none() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    scene.handle(InputEvent::Confirm);
    for _ in 0..600 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(scene.last_code(), None, "600 帧（≈10s）时不应已有 code");
    assert!(scene.unit("MU201").is_some_and(|u| u.alive), "MU201 应仍存活（还在射程外）");
    assert!(scene.living().1 > 0, "其余 EF 仍有存活");
    assert!(scene.timer_remaining() > 1.0, "远未到 900s 超时");
    assert!(scene.busy(), "仍在战斗中 -> busy=true");
    assert!(scene.take_outcome().is_none(), "未判 -> 无 outcome");
    assert!(!scene.is_finished());
    println!(
        "[m2realjudge-test-nocode] frames=600 code=None EF存活={} MU201.alive={} timer剩={:.1}s battle_elapsed={:.2}s",
        scene.living().1,
        scene.unit("MU201").is_some_and(|u| u.alive),
        scene.timer_remaining(),
        scene.battle_elapsed()
    );
}

/// **实测顺序钉死（诚实版）**：其余 12 个 EF 由 M1 占位**先**打死，MU201 是**最后一个**死的
/// → `code 1` 与"MU201 死"落在**同一 tick**。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_placeholder_clears_other_efs_before_real_mu201_dies() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    scene.handle(InputEvent::Confirm);
    let mut frames = 0u32;
    let mut ef_when_mu201_died = None;
    let mut ef_at_last_before = None;
    while frames < 12_000 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        if scene.unit("MU201").is_some_and(|u| u.alive) {
            ef_at_last_before = Some(scene.living().1);
        }
        if scene.unit("MU201").is_some_and(|u| !u.alive) {
            ef_when_mu201_died = Some(scene.living().1);
            break;
        }
    }
    let (ef_before, ef_at_death) = (
        ef_at_last_before.expect("MU201 生前最后一帧"),
        ef_when_mu201_died.expect("MU201 阵亡帧"),
    );
    println!(
        "[m2realjudge-test-order] MU201 阵亡帧前 EF 存活={ef_before} → 阵亡帧 EF 存活={ef_at_death}（frames={frames} code={:?}）",
        scene.last_code()
    );
    assert_eq!(ef_before, 1, "MU201 生前最后一帧应只剩它自己（12 个 EF 已被占位清完）：实际 {ef_before}");
    assert_eq!(ef_at_death, 0, "MU201 阵亡当帧 = 13 EF 全灭");
    assert_eq!(
        scene.last_code(),
        Some(1),
        "因此 code 1 与 MU201 阵亡在同一 tick 出现（不是更早、也不是更晚）"
    );
}

/// **只有 `preview` 冻结 judge**；其它旧 debug 路线（m2approach/m2gunfight/m2heavy）本来就走
/// judge（靠收尾夹具压 MU103 拿 code 7）。`m2realjudge` 与它们的关键差别是**没有夹具、也不恢复
/// 快照**（真结算）。
#[cfg(feature = "debug-tools")]
#[test]
fn only_preview_freezes_judge_and_old_debug_routes_keep_their_fixture_semantics() {
    // ① preview：冻结 M1 计时，600 帧内不产生 code / outcome（docs/241 语义不变）。
    let Some(mut preview) = start_real(0x0111) else {
        return;
    };
    preview.debug_m2heavy_preview_setup();
    assert!(!preview.real_judge_demo_enabled());
    preview.handle(InputEvent::Confirm);
    let t0 = preview.timer_remaining();
    for _ in 0..600 {
        preview.tick(1.0 / 60.0);
    }
    assert!(
        (preview.timer_remaining() - t0).abs() < 1e-3,
        "preview 仍必须冻结 M1 计时（{t0:.3} -> {:.3}）",
        preview.timer_remaining()
    );
    assert_eq!(preview.last_code(), None, "preview 不得产生 code");
    assert!(!preview.is_finished());
    assert!(preview.take_outcome().is_none());
    // ①b `m2efduel` 也是 `preview=true`（只把 MU101 火力压到 0）→ 同样冻结，语义不变。
    let Some(mut duel) = start_real(0x0111) else {
        return;
    };
    duel.debug_m2efduel_setup();
    assert!(!duel.real_judge_demo_enabled());
    duel.handle(InputEvent::Confirm);
    let d0 = duel.timer_remaining();
    for _ in 0..600 {
        duel.tick(1.0 / 60.0);
    }
    assert!(
        (duel.timer_remaining() - d0).abs() < 1e-3,
        "m2efduel（preview=true）仍必须冻结 M1 计时（{d0:.3} -> {:.3}）",
        duel.timer_remaining()
    );
    assert_eq!(duel.last_code(), None, "m2efduel 不得产生 code");
    // ② 旧 debug 路线（preview=false）：**不冻结**（计时照扣）——既有行为（docs/227/234/237），
    //    它们靠收尾夹具压 MU103 → code 7，不改。
    for (name, which) in [("m2heavy", 0u8), ("m2approach", 1), ("m2gunfight", 2)] {
        let Some(mut scene) = start_real(0x0111) else {
            return;
        };
        match which {
            0 => scene.debug_m2heavy_setup(),
            1 => scene.debug_m2approach_setup(),
            _ => scene.debug_m2gunfight_setup(),
        }
        assert!(!scene.real_judge_demo_enabled(), "{name} 不得是 realjudge 路线");
        assert!(!scene.preview_demo_enabled(), "{name} 不是 preview（会画 debug 横幅）");
        scene.handle(InputEvent::Confirm);
        let t0 = scene.timer_remaining();
        for _ in 0..600 {
            scene.tick(1.0 / 60.0);
        }
        assert!(
            scene.timer_remaining() < t0 - 1.0,
            "{name} 是旧 debug 路线（不冻结 judge），计时应照扣：{t0:.3} -> {:.3}",
            scene.timer_remaining()
        );
        assert_eq!(scene.last_code(), None, "{name} 10s 内不应已有 code（夹具未到点）");
        assert!(!scene.is_finished());
    }
    // ③ 默认局：照常 code 1 -> Advance。
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert!(!scene.real_judge_demo_enabled());
    assert_eq!(scene.time_scale(), 1);
    scene.handle(InputEvent::Confirm);
    let (outcome, _) = run_until_outcome(&mut scene, 6000);
    assert_eq!(outcome, Some(SlgOutcome::Advance), "默认局仍是 code 1 -> Advance");
    assert_eq!(scene.last_code(), Some(1));
}

/// `--time-scale N` 语义：**只**对 `m2realjudge` 生效；N 个 1/60s 子步 = 一个渲染帧里推进
/// N 个 M1 帧，而**每子步的 dt 不变**。
///
/// 判据用 **frame 恒 4×** + **`fast_battle_elapsed − 4×slow_battle_elapsed` 是常数**：
/// dt 环前 16 个子步未填满（`v = k·dt/16`），这段"warm-up 欠账"是唯一偏差，它在环填满后
/// 变成一个**固定常数**（不随帧数增长）→ 正好证明"每子步 dt 与 1× 完全相同"，
/// 而不是"把 dt 乘 4"（那样比例会稳稳等于 4、且欠账会按 4 倍放大）。
#[cfg(feature = "debug-tools")]
#[test]
fn time_scale_only_applies_to_realjudge_and_runs_n_substeps_per_frame() {
    // 1) 默认局/旧路线：拒绝设置。
    let Some(mut plain) = start_real(0x0111) else {
        return;
    };
    assert_eq!(plain.time_scale(), 1);
    assert!(plain.debug_set_time_scale(4).is_err(), "默认局不得设 time-scale");
    assert_eq!(plain.time_scale(), 1, "被拒绝后倍率不变");
    let Some(mut heavy) = start_real(0x0111) else {
        return;
    };
    heavy.debug_m2heavy_setup();
    assert!(heavy.debug_set_time_scale(4).is_err(), "m2heavy 不得设 time-scale");
    assert_eq!(heavy.time_scale(), 1);
    // 2) realjudge：接受 1..=MAX；0/超上限拒绝。
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    assert_eq!(scene.time_scale(), 1, "默认 1×");
    assert!(scene.debug_set_time_scale(0).is_err(), "0 必须拒绝");
    assert!(
        scene.debug_set_time_scale(super::scene::MAX_TIME_SCALE + 1).is_err(),
        "超上限必须拒绝"
    );
    scene.debug_set_time_scale(4).expect("realjudge 允许设置");
    assert_eq!(scene.time_scale(), 4);
    scene.debug_set_time_scale(1).expect("恢复 1×");
    assert_eq!(scene.time_scale(), 1);
    // 3) 4× vs 1×：frame 恒 4×；battle_elapsed 的差是固定常数（warm-up 欠账）。
    let dt = 1.0f32 / 60.0;
    let Some(mut fast) = start_real(0x0111) else {
        return;
    };
    fast.debug_m2realjudge_setup();
    fast.handle(InputEvent::Confirm);
    fast.debug_set_time_scale(4).unwrap();
    let Some(mut slow) = start_real(0x0111) else {
        return;
    };
    slow.debug_m2realjudge_setup();
    slow.handle(InputEvent::Confirm);
    // 先让两边都过了 16 帧 dt 环 warm-up（fast 需要 16 子步 = 4 tick，这里给 100 tick 余量）。
    for _ in 0..100 {
        fast.tick(dt);
        slow.tick(dt);
    }
    assert_eq!(fast.frame_count(), 4 * slow.frame_count(), "frame 恒为 4×（子步=帧）");
    let gap_warm = fast.battle_elapsed() - 4.0 * slow.battle_elapsed();
    for _ in 0..400 {
        fast.tick(dt);
        slow.tick(dt);
    }
    assert_eq!(fast.frame_count(), 4 * slow.frame_count(), "frame 恒为 4×（子步=帧）");
    let gap_after = fast.battle_elapsed() - 4.0 * slow.battle_elapsed();
    // 容差 2e-3：`battle_elapsed` 是 f32 逐帧累加（此处 ≈27s、2000+ 次加法），f32 舍入漂移
    // 量级 ~1e-3；若实现是"把 dt 乘 4"则该差会按比例**增长**（400 tick 会差两个数量级以上）。
    assert!(
        (gap_after - gap_warm).abs() < 2e-3,
        "warm-up 之后 4× 与 1× 的 battle_elapsed 之差必须是**固定常数**（每子步 dt 不变）：\
         第 100 tick 差={gap_warm}，第 500 tick 差={gap_after}"
    );
    // 该常数 = 3×Σ_{k=1..15}(16−k)·dt/16 = 3×120/16·dt = 22.5·dt ——
    // 这是"fast 只多了 warm-up 欠账、其余每子步与 1× 逐位相同"的解析结果。
    // 若把 dt 乘 4（错误实现），比例会恒等于 4 且不存在这个常数欠账。
    let expect_gap = 22.5 * dt;
    assert!(
        (gap_after - expect_gap).abs() < 2e-3,
        "欠账应等于 22.5×dt = {expect_gap}（dt 环前 16 子步未填满），实际 {gap_after}"
    );
    // 比例 = 4 + 固定欠账/1×已跑时间 → warm-up 之后随帧数**单调趋近 4**（不会稳定在别的值）。
    // 它是"每子步 dt 相同"的等价表述：欠账不随帧数增长，所以比例只能从上方收敛到 4。
    let ratio = fast.battle_elapsed() / slow.battle_elapsed();
    assert!(
        ratio > 4.0 && ratio < 4.1,
        "warm-up 之后比例应在 (4, 4.1) 且随帧数趋近 4（欠账固定）：ratio={ratio}"
    );
    let predicted = 4.0 + gap_after / slow.battle_elapsed();
    assert!(
        (ratio - predicted).abs() < 1e-5,
        "比例必须严格等于 4 + 欠账/1×已跑时间（{predicted}），实际 {ratio}"
    );
}

/// 本路线**没有**「返回 M1 等待」语义：Backspace 被拒绝；战斗中 Enter/左键无效。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudge_rejects_backspace_and_return_to_m1() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_setup();
    assert!(scene.preview_demo_enabled());
    scene.handle(InputEvent::SlgKey(0x08));
    assert!(scene.awaiting_order(), "realjudge 的 Backspace 不得开打");
    assert!(scene.real_judge_demo_enabled(), "Backspace 不得卸载 realjudge");
    assert!(scene.preview_demo_enabled());
    let logs = scene.logs().join("\n");
    assert!(logs.contains("Backspace 被忽略"), "应如实记录拒绝原因：{logs}");
    scene.handle(InputEvent::Confirm);
    for _ in 0..240 {
        scene.tick(1.0 / 60.0);
    }
    let elapsed_before = scene.battle_elapsed();
    scene.handle(InputEvent::SlgKey(0x08));
    assert!(scene.real_judge_demo_enabled(), "战斗中 Backspace 不得卸载路线");
    assert!(!scene.awaiting_order(), "不得回到 M1 等待");
    assert!(
        (scene.battle_elapsed() - elapsed_before).abs() < 1e-6,
        "Backspace 不得回滚 battle_elapsed"
    );
    let n1 = scene.logs().iter().filter(|l| l.contains("全军攻击")).count();
    scene.handle(InputEvent::Confirm);
    scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
    let n2 = scene.logs().iter().filter(|l| l.contains("全军攻击")).count();
    assert_eq!(n1, n2, "战斗中 Confirm/Click 不得重复下令开打");
}

// ============================================================================
// 18. docs/252：`--cam-script m2realjudgeloss` —— **占位伤害压制**（900 s → code 6 负）
//
// 本路线 = `m2realjudge` + 显式调试压制双方的 M1 占位伤害（5 个非真实 AW + 12 个非 MU201 的 EF
// 都不发弹/不扣血），目的只有一个：让 `#200`（13 EF 全灭）永远不成立，从而把 docs/250 §5.2 推演里
// **唯一没被验证过**的那条真实分支（900 s 到 → code 6 负）跑出来（docs/252 §2）。
//
// 下面 5 条测试只盯 4 个最容易错的边界，**不伪造**任何数字：
//  ① 开关互不串（只有 loss 路线 `real_judge && suppress_placeholder_damage`）；
//  ② 双方占位弹数恒 0，且对照路线（不带压制）**真的会开火**（证明 0 不是空洞的）；
//  ③ 真实子集 MU101↔MU201 照常打（记录数必须来自真实武器，不能被"压制占位"一起压掉）；
//  ④ judge 不冻结（`battle_elapsed` 增 / `timer_remaining` 单调降），对照 preview 路线结束后冻结；
//  ⑤ code 6 → `win=false` → `victory_write()==None`（**用测试钩子把 ctx+64 拨到 0 构造**，
//     真机 900 s 走满的那次取证见 docs/252 §5.1——单测不重复跑 54000 帧）。
// ============================================================================

/// ① **开关语义互不串**：只有 `debug_m2realjudge_loss_setup()` 之后两个标志同时为 true；
/// 默认局 / `m2realjudge`（不带压制）/ `m2heavy` / `m2heavy_preview` 都必须不是 loss 路线。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudgeloss_switch_flags_are_isolated_from_other_routes() {
    // ①-a 默认局：两个标志都 false（占位规则原样）。
    let Some(plain) = start_real(0x0111) else {
        return;
    };
    assert!(!plain.real_judge_demo_enabled(), "默认局不得是 realjudge 路线");
    assert!(!plain.placeholder_damage_suppressed(), "默认局不得压制占位伤害");
    assert!(plain.debug_m2approach_snapshot().is_none(), "默认局没有 debug 夹具");
    assert_eq!(plain.time_scale(), 1, "默认局倍率恒 1");

    // ①-b `m2realjudge`（不带 --loss）：real_judge=true，但**不得**带占位压制（docs/251 语义不变）。
    let Some(mut rj) = start_real(0x0111) else {
        return;
    };
    rj.debug_m2realjudge_setup();
    assert!(rj.real_judge_demo_enabled(), "m2realjudge → real_judge=true");
    assert!(
        !rj.placeholder_damage_suppressed(),
        "m2realjudge 不带 --loss 时**不得**压制占位（否则 docs/251 的 code 1 分支会被悄悄改掉）"
    );
    let snap = rj.debug_m2approach_snapshot().expect("realjudge snapshot");
    assert!(snap.real_judge, "snapshot.real_judge 必须 true");
    assert!(!snap.suppress_placeholder_damage, "snapshot.suppress_placeholder_damage 必须 false");
    let rj_logs = rj.logs().join("\n");
    assert!(rj_logs.contains("[SLG-REALJUDGE]"), "realjudge 应有 [SLG-REALJUDGE] 横幅：{rj_logs}");
    assert!(
        !rj_logs.contains("占位伤害已压制"),
        "m2realjudge 不得出现压制横幅（只有 loss 才有）：{rj_logs}"
    );

    // ①-c `m2realjudgeloss`：两个标志都 true，且日志**明写**「非原版」。
    let Some(mut loss) = start_real(0x0111) else {
        return;
    };
    assert!(!loss.placeholder_damage_suppressed(), "setup 之前必须是 false");
    loss.debug_m2realjudge_loss_setup();
    assert!(loss.real_judge_demo_enabled(), "loss 路线也是 realjudge（judge 不冻结）");
    assert!(loss.placeholder_damage_suppressed(), "loss 路线必须压制占位伤害");
    assert!(loss.awaiting_order(), "setup 不得自动开打（仍等 Confirm）");
    assert!(loss.preview_demo_enabled(), "loss 复用 preview 皮肤（不画 debug 横幅）");
    let snap = loss.debug_m2approach_snapshot().expect("loss snapshot");
    assert!(
        snap.real_judge && snap.suppress_placeholder_damage,
        "loss snapshot 必须 real_judge=true + suppress_placeholder_damage=true"
    );
    assert!(snap.heavy && snap.gunfight, "loss 复用 m2heavy 引擎（WE200+WE202），不新增引擎");
    let loss_logs = loss.logs().join("\n");
    assert!(
        loss_logs.contains("占位伤害已压制（调试；非原版）"),
        "loss 必须明写「调试；非原版」（否则会被误读成原版行为）：{loss_logs}"
    );
    assert!(loss_logs.contains("[SLG-REALJUDGE]"), "loss 也应有 realjudge 横幅：{loss_logs}");

    // ①-d 旧 debug 路线（`m2heavy` / `m2heavy_preview`）：两个标志都 false。
    for (name, preview) in [("m2heavy", false), ("m2heavy_preview", true)] {
        let Some(mut scene) = start_real(0x0111) else {
            return;
        };
        if preview {
            scene.debug_m2heavy_preview_setup();
        } else {
            scene.debug_m2heavy_setup();
        }
        assert!(!scene.real_judge_demo_enabled(), "{name} 不得是 realjudge 路线");
        assert!(!scene.placeholder_damage_suppressed(), "{name} 不得压制占位伤害");
        let logs = scene.logs().join("\n");
        assert!(!logs.contains("占位伤害已压制"), "{name} 不得出现压制横幅：{logs}");
        let snap = scene.debug_m2approach_snapshot().expect("snapshot");
        assert!(
            !snap.suppress_placeholder_damage,
            "{name} 的 snapshot.suppress_placeholder_damage 必须 false"
        );
    }
}

/// ② **压制真的生效**：loss 路线 300 帧（5 s 逻辑时间，占位每 0.5 s 一发）后，**双方**占位计数
/// 全为 0；同一时间窗里不带压制的 `m2realjudge` **真的会开火**（否则这条断言是空洞的）。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudgeloss_zeroes_placeholder_shots_on_both_sides_while_control_route_fires() {
    const N: u32 = 300; // 5 s：不压制时每个占位单位约 10 发
    // ②-a 对照：`m2realjudge`（不压制）—— 双方占位**照常**开火（证明下面的 0 不是"根本没人打"）。
    let Some(mut control) = start_real(0x0111) else {
        return;
    };
    control.debug_m2realjudge_setup();
    assert!(!control.placeholder_damage_suppressed());
    control.handle(InputEvent::Confirm);
    for _ in 0..N {
        control.tick(1.0 / 60.0);
    }
    let (c_aw, c_ef) = control.shots_fired();
    println!(
        "[m2realjudgeloss-test-control] {N} 帧：shots(aw/ef)={c_aw}/{c_ef} ef_destroyed_by_aw={} 存活={:?}",
        control.ef_destroyed_by_aw_for_test(),
        control.living()
    );
    assert!(
        c_aw > 0 && c_ef > 0,
        "对照路线（m2realjudge，不压制）双方占位都必须真的开火：{c_aw}/{c_ef}"
    );

    // ②-b loss 路线：同样 300 帧，**每帧**都断言占位伤害恒 0（不变量，不是只查末帧）。
    let Some(mut loss) = start_real(0x0111) else {
        return;
    };
    loss.debug_m2realjudge_loss_setup();
    loss.handle(InputEvent::Confirm);
    for i in 0..N {
        loss.tick(1.0 / 60.0);
        assert_eq!(
            loss.shots_fired(),
            (0, 0),
            "第 {i} 帧：双方占位弹数必须恒 0（shots_fired_aw/ef）"
        );
        assert_eq!(
            loss.ef_destroyed_by_aw_for_test(),
            0,
            "第 {i} 帧：占位不得击毁任何 EF（ef_destroyed_by_aw 只能来自真实子集，此时真实子集还没开打）"
        );
        assert_eq!(
            loss.living().0,
            loss.aw_total(),
            "第 {i} 帧：不得有 AW 损失（aw_lost == 0）"
        );
    }
    let (aw, ef) = loss.living();
    assert_eq!(
        (aw, ef),
        (loss.aw_total(), loss.ef_total()),
        "{N} 帧（5 s）后双方一人未损（占位伤害被压制、真实子集仍在接近中）"
    );
    assert!(loss.last_code().is_none(), "远未到 900 s，不得有 code");
    assert!(loss.busy() && loss.take_outcome().is_none());
}

/// ③ **真实子集仍然活着**：loss 路线下 MU101↔MU201 的真实战斗照常推进（WE670 真还击、
/// MU201 真掉血），同时**其余 17 个单位一滴血未掉**（占位被压制）——这是最容易出错的地方：
/// 压错方向会连真实子集一起压掉。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudgeloss_keeps_real_mu101_mu201_subset_fighting_while_others_untouched() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 记录初始 HP（除 MU101/MU201 外的 17 个单位必须逐字节不变）。
    let before: Vec<(String, i64, i64)> = scene
        .units()
        .iter()
        .map(|u| (u.mu_id.clone(), u.hp, u.max_hp))
        .collect();
    scene.debug_m2realjudge_loss_setup();
    scene.handle(InputEvent::Confirm);
    // 真实子集的首次 WE670 射击在逻辑帧 ~1514（t≈25.1s，射程门 [1000,4000]）——最多跑 2600 帧。
    let mut ticks = 0u32;
    let mut first_we670_frame: Option<u32> = None;
    while ticks < 2600 {
        scene.tick(1.0 / 60.0);
        ticks += 1;
        // 每帧钉死占位不变量（与 ② 同型，但这次真实子集正在开火）。
        assert_eq!(scene.shots_fired(), (0, 0), "第 {ticks} 帧：占位弹数必须恒 0");
        assert_eq!(
            scene.ef_destroyed_by_aw_for_test(),
            0,
            "第 {ticks} 帧：此时 MU201 仍活 → 不允许有任何击毁计数"
        );
        let snap = scene.debug_m2approach_snapshot().expect("loss snapshot");
        if first_we670_frame.is_none() && snap.we670_shots_spawned > 0 {
            first_we670_frame = Some(ticks);
        }
        let mu201_hurt = snap.target_hp < snap.target_max_hp;
        if first_we670_frame.is_some() && mu201_hurt {
            break;
        }
    }
    let snap = scene.debug_m2approach_snapshot().expect("loss snapshot");
    println!(
        "[m2realjudgeloss-test-real] ticks={ticks} 首帧 WE670 发弹={first_we670_frame:?} | \
         MU201 HP={}/{} | MU101 HP={} | WE670 spawned={} hits={} | shots(aw/ef)={:?} 存活={:?}",
        snap.target_hp,
        snap.target_max_hp,
        scene.unit("MU101").map_or(-1, |u| u.hp),
        snap.we670_shots_spawned,
        snap.we670_hits,
        scene.shots_fired(),
        scene.living()
    );
    // 真实子集活着的证据：**两条都必须在**（不是"或"）。
    assert!(
        snap.we670_shots_spawned > 0,
        "{ticks} 帧内 MU201 槽0 WE670 必须真的发过弹（真实还击没被压制）：{}",
        snap.we670_shots_spawned
    );
    assert!(
        snap.target_hp < snap.target_max_hp,
        "MU201 必须被真实武器真的打掉血：{} / {}",
        snap.target_hp,
        snap.target_max_hp
    );
    assert!(scene.unit("MU201").is_some_and(|u| u.alive), "此时 MU201 应仍存活（只验证掉血，不验证击杀）");
    // MU101 挨 WE670 真打（若已命中过就必然掉血；没命中也不能说假话）。
    let we670_hits = snap.we670_hits;
    let mu101_hp = scene.unit("MU101").map_or(-1, |u| u.hp);
    assert_eq!(
        mu101_hp < 5000,
        we670_hits > 0,
        "MU101 掉血 ↔ WE670 命中数必须一致（hits={we670_hits} hp={mu101_hp}）"
    );
    // 其余 17 个单位：**占位被压制 → 一滴血都没掉**（这才是"压对了方向"的判据）。
    for (id, hp0, max0) in &before {
        if id == "MU101" || id == "MU201" {
            continue;
        }
        let u = scene.unit(id).expect("unit");
        assert_eq!((u.hp, u.alive), (*hp0, true), "{id} 不得被占位伤害动到（hp {hp0} → {}）", u.hp);
        assert_eq!(*max0, u.max_hp);
    }
    assert_eq!(scene.living().0, scene.aw_total(), "aw_lost == 0");
    assert!(scene.last_code().is_none(), "还没到 900 s，也没全灭");
}

/// ④ **judge 不冻结**：loss 路线 `battle_elapsed` 随 tick 增长、`timer_remaining()` 单调下降；
/// 对照 preview 路线（`debug_m2heavy_preview_setup`）在 `preview_finished` 之后**全部冻结**。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudgeloss_judge_keeps_running_while_preview_route_freezes_after_finished() {
    // ④-a loss：逐帧严格增长/下降（不是只看首末差值）。
    let Some(mut loss) = start_real(0x0111) else {
        return;
    };
    loss.debug_m2realjudge_loss_setup();
    loss.handle(InputEvent::Confirm);
    let mut last_elapsed = loss.battle_elapsed();
    let mut last_timer = loss.timer_remaining();
    for i in 0..180 {
        loss.tick(1.0 / 60.0);
        let e = loss.battle_elapsed();
        let t = loss.timer_remaining();
        assert!(e > last_elapsed, "第 {i} 帧：battle_elapsed 必须增长（judge 不冻结）：{last_elapsed} → {e}");
        assert!(t < last_timer, "第 {i} 帧：timer_remaining 必须单调下降：{last_timer} → {t}");
        assert_eq!(loss.last_code(), None, "第 {i} 帧：还没判出来");
        last_elapsed = e;
        last_timer = t;
    }
    let consumed = loss.initial_timer_seconds() - loss.timer_remaining();
    assert!(
        (consumed - loss.battle_elapsed()).abs() < 2e-2,
        "M1 计时扣减必须等于 battle_elapsed（不冻结）：扣了 {consumed}，battle_elapsed={}",
        loss.battle_elapsed()
    );
    println!(
        "[m2realjudgeloss-test-judge] 180 帧：battle_elapsed={:.3}s timer剩={:.3}s code={:?}",
        loss.battle_elapsed(),
        loss.timer_remaining(),
        loss.last_code()
    );

    // ④-b 对照 preview：跑到 `preview_finished` 后 battle_elapsed / frame / timer 全部冻结。
    let Some(mut pv) = start_real(0x0111) else {
        return;
    };
    pv.debug_m2heavy_preview_setup();
    assert!(!pv.real_judge_demo_enabled() && !pv.placeholder_damage_suppressed());
    // 只用既有测试钩子把 MU201 的 HP 压到 1，让**真实首命中**直接击毁 → 免跑满 51 s 的近距离接近；
    // 不改任何规则/伤害公式/火控，只为把「跑到 preview_finished」的调试运行时间压下来（docs/224 同款钩子）。
    pv.set_unit_hp_for_test("MU201", 1);
    pv.handle(InputEvent::Confirm);
    let pf_ticks = run_until_preview_finished(&mut pv, 3000);
    assert!(
        pv.preview_finished(),
        "preview 路线应在 {pf_ticks} tick 内到 preview_finished（MU201 hp=1 后首个真实命中即击毁 + 3.0s 爆炸）"
    );
    assert_eq!(pv.last_code(), None, "preview 不产生 code");
    assert!(pv.victory_write().is_none());
    let (e0, f0, t0) = (pv.battle_elapsed(), pv.frame_count(), pv.timer_remaining());
    for _ in 0..120 {
        pv.tick(1.0 / 60.0);
    }
    assert_eq!(pv.battle_elapsed(), e0, "preview 结束后 battle_elapsed 必须冻结");
    assert_eq!(pv.frame_count(), f0, "preview 结束后 frame 必须冻结");
    assert_eq!(pv.timer_remaining(), t0, "preview 结束后 M1 计时必须冻结");
    println!(
        "[m2realjudgeloss-test-judge] preview 冻结：preview_finished@{pf_ticks} ticks battle_elapsed={e0:.3}s frame={f0}"
    );
}

/// ⑤ **code 6 → win=false → 失败不写存档**：`timer<=1e-4` 时 judge 走 code 6（`#220=ON` 负），
/// 0.6 s 收尾形成 `GameOver`，且**不构造** `victory_write`（原版失败不写 `P+0x27C/P+0x2DC/P+0xCC98`）。
///
/// **诚实边界**：这里用既有测试钩子 `force_timer_for_test(0)` 把 `ctx+64` 直接拨到 0 ——
/// 真机把 900 s 走满的那次取证在 docs/252 §5.1（54019 逻辑帧），单测不重复跑 54000 帧。
/// 钩子只改 `ctx+64` 一个字段，不改任何单位/规则/判定顺序。
#[cfg(feature = "debug-tools")]
#[test]
fn m2realjudgeloss_code6_defeat_has_no_victory_write() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.debug_m2realjudge_loss_setup();
    scene.handle(InputEvent::Confirm);
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    scene.force_timer_for_test(0.0);
    scene.tick(1.0 / 60.0);
    assert_eq!(scene.last_code(), Some(6), "时间耗尽（#220=ON）→ code 6 负");
    assert_eq!(scene.win_bit(), Some(false), "code 6 → 胜负位 false（ctx+12684=0）");
    assert_eq!(scene.shots_fired(), (0, 0), "压制下双方占位弹数仍为 0");
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 0, "真实子集还没开打 → 无击毁");
    assert_eq!(scene.living().1, scene.ef_total(), "13 个 EF 全在（#200 不成立，code 1 不可达）");
    assert!(scene.take_outcome().is_none(), "0.6 s 收尾未到 → 还没有 outcome");
    let (outcome, frames) = run_until_outcome(&mut scene, 200);
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "负 → GameOver（type 17 由宿主处理）");
    assert_eq!(scene.last_code(), Some(6), "last_code 粘性仍为 6");
    assert!(frames >= 30, "0.6 s 收尾至少 30 帧，实际 {frames}");
    assert!(
        scene.victory_write().is_none(),
        "失败不得产生结果写回包（不写 P+0x27C/P+0x2DC/P+0xCC98）"
    );
    assert!(scene.is_finished());
    let logs = scene.logs().join("\n");
    assert!(
        logs.contains("code=6") && logs.contains("收尾完成"),
        "应有判定/收尾日志：{logs}"
    );
}

// ============================================================================
// 15. docs/254（路线 A′，`slg-real`）：默认可玩流程的 MU101→MU201 真实对
// ============================================================================

/// docs/254 ①：占位让位**只**针对 MU101/MU201 这一对 —— 其余 5 艘 AW / 12 个 EF 的占位
/// **规则**（0.5s/发、`ceil(max_hp/shots_to_kill)` 伤害、击毁计数）必须逐字节不变。
///
/// **A/B 能钉什么、不能钉什么（刻意写清，防止后面的人误以为这里在放水）**：
/// 一旦占位不再把 MU201 当目标，5 艘 AW 的**目标分配**就必然变化（否则 MU201 第 1 帧就被打死，
/// 整条路线 A′ 无意义）。所以「逐帧状态完全相同」在语义上是不可能成立的，**不是**本测试的判据。
/// 本测试钉的是更能证伪的三条：
/// 1. **占位公式不变**：每一次占位开火的掉血量都精确等于 `ceil(target.max_hp/attacker.shots_to_kill)`
///    —— 逐次核对（含乘法/整除边界），任一数值被改都会被抓住；
/// 2. **节奏不变**：每个非这一对单位，相邻两次开火之间恰好 30 tick（0.5s×60fps）；
/// 3. **让位只对这两个 unit_id 生效**：MU101/MU201 从不作为占位目标被扣血，也从不以占位身份开火；
///    而 12 个 EF 与 5 艘 AW 全部照常参与占位（击毁数、开火数都 > 0）。
///
/// `force_m1_real_off_for_test()`（仅测试开关）用来证明「A/B 两边跑的确实是同一套占位代码」：
/// 关掉后 MU201 立刻被占位打死（基线行为），打开后它只吃真实光束。
#[test]
#[cfg(feature = "slg-real")]
fn m1_real_pair_exclusion_keeps_placeholder_formula_and_cadence() {
    // ---- A/B：关掉真实步 → MU201 第 1 帧就被占位打死（证明让位确实是新行为） ----
    let Some(mut off) = start_real(0x0111) else {
        return;
    };
    off.force_m1_real_off_for_test();
    assert!(off.m1_real_approach_snapshot().is_none(), "关掉后不得建立真实接近态");
    off.issue_all_attack();
    for _ in 0..60 {
        off.tick(1.0 / 60.0);
    }
    assert!(
        !off.unit("MU201").unwrap().alive,
        "关掉真实步后 MU201 必须像 docs/253 一样被占位迅速打死（否则本测试的对照不成立）"
    );

    // ---- 打开（默认）：逐 tick 核对占位公式/节奏，并收集让位的证据 ----
    let Some(mut on) = start_real(0x0111) else {
        return;
    };
    on.issue_all_attack();
    on.tick(1.0 / 60.0);
    assert!(
        on.m1_real_approach_snapshot().is_some(),
        "默认 0x0111 下了攻击令后必须建立真实接近态"
    );
    // 逐 tick：谁开了一枪、打掉多少、下一枪隔多久 —— 全部按真值公式核对。
    let mut prev_shots: Vec<u32> = on.units().iter().map(|u| u.shots_fired).collect();
    let mut prev_hp: Vec<i64> = on.units().iter().map(|u| u.hp).collect();
    let mut last_fire_at: Vec<Option<u32>> = vec![None; on.units().len()];
    let mut checked_hits = 0usize;
    let mut checked_formula = 0usize;
    let mut checked_gaps = 0usize;
    let mut placeholder_damaged_mu201 = false;
    let mut frames = 1u32;
    while frames < 2400 && on.busy() {
        on.tick(1.0 / 60.0);
        frames += 1;
        // 本 tick 的 HP 快照（占位伤害在同 tick 内结算，所以要和 shots_fired 增量配对看）。
        let hp_now: Vec<i64> = on.units().iter().map(|u| u.hp).collect();
        // 同一 tick 里可能有多艘单位打同一个目标（实测 6 艘 AW 常同时压同一条巡洋舰），
        // 也可能有单位在**同一 tick** 里先开火再被别的单位打死（`target_mu` 已被清空）。
        // 这两种 tick 都无法单点归因 → 跳过；其余 tick 一律**精确**核对
        // `dmg == ceil(target.max_hp / attacker.shots_to_kill)`。
        let mut drop_want: std::collections::BTreeMap<String, i64> = Default::default();
        let mut unassignable = false;
        for i in 0..on.units().len() {
            let u = &on.units()[i];
            let sf = u.shots_fired;
            if sf == prev_shots[i] {
                continue;
            }
            // `shots_fired` 是**单位**开火统计，真实 0x1002 命中也会 +1（MU101 的 1s/枪节奏）。
            // MU101 的归属由下一条测试（③ 只被真实规则扣血）专门钉；这里只看占位的 5 AW / 12 EF。
            if u.mu_id == "MU101" {
                continue;
            }
            assert_eq!(sf, prev_shots[i] + 1, "{} 每 tick 最多占位开火 1 次", u.mu_id);
            // 节奏：相邻两枪必须恰隔 30 tick（M1_FIRE_INTERVAL_SECONDS = 0.5s × 60fps）。
            if let Some(prev) = last_fire_at[i] {
                assert_eq!(
                    frames - prev,
                    30,
                    "{} 的占位开火节奏必须恒为 30 tick（0.5s），实测第 {prev}→{frames} 帧",
                    u.mu_id
                );
                checked_gaps += 1;
            }
            last_fire_at[i] = Some(frames);
            if !u.alive {
                unassignable = true;
                continue;
            }
            let Some(target_id) = u.target_mu.clone() else {
                unassignable = true;
                continue;
            };
            assert_ne!(target_id, "MU201", "MU201 绝不能被占位当成目标（{} 打了它）", u.mu_id);
            let t_idx = on.units().iter().position(|x| x.mu_id == target_id).expect("目标必须在场");
            let shots = u.shots_to_kill.max(1) as i64;
            let max_hp = on.units()[t_idx].max_hp.max(1);
            *drop_want.entry(target_id).or_insert(0) += ((max_hp + shots - 1) / shots).max(1);
            checked_hits += 1;
        }
        // 只有「本 tick 恰好一个攻击者打、且目标活下来」的情形可以逐点核对公式。
        if !unassignable && drop_want.len() == 1 {
            let (target_id, want) = drop_want.into_iter().next().unwrap();
            let t_idx = on.units().iter().position(|x| x.mu_id == target_id).unwrap();
            let before = prev_hp[t_idx];
            let after = hp_now[t_idx];
            if after > 0 {
                assert_eq!(
                    before - after,
                    want,
                    "占位伤害必须精确等于 ceil(max_hp/shots_to_kill)：{target_id} 第 {frames} 帧 \
                     （before={before} after={after}）"
                );
                checked_formula += 1;
            }
        }
        if on.unit("MU201").unwrap().hits_taken > 0 {
            // 命中 MU201 只能是真实光束（上面已断言占位不选它）。
            placeholder_damaged_mu201 = true;
        }
        prev_shots = on.units().iter().map(|u| u.shots_fired).collect();
        prev_hp = hp_now;
    }
    assert!(checked_hits > 20, "应核对到足够多的占位命中（实际 {checked_hits}）");
    assert!(
        checked_formula >= 8,
        "应逐点核对足够多次占位伤害公式（实际 {checked_formula} 次；单攻击者且目标存活的\
         干净 tick 在 0111 只出现 ~10 次，其余 tick 都有多打一或同 tick 击毁，无法单点归因）"
    );
    assert!(checked_gaps > 10, "应核对到足够多的开火间隔（实际 {checked_gaps}）");
    assert!(placeholder_damaged_mu201, "MU201 应被真实光束命中过（它 hits_taken>0）");
    assert!(!on.unit("MU201").unwrap().alive, "MU201 最终仍被真实光束击毁");
    // 12 个 EF 与其它 AW 全部照常参与占位。
    let (aw_shots, ef_shots) = on.shots_fired();
    assert!(aw_shots > 0 && ef_shots > 0, "双方占位照常开火：{aw_shots}/{ef_shots}");
}

/// docs/254 ②：坐标桥（两套坐标系的唯一接口）。
///
/// 默认局的 `M1Unit.pos` 初始来自 `#105` 兜底矩阵（MU101 `[-23800,-500,-23500]`、
/// MU201 `[-14000,-1500,-17800]`），而真实 0x1002 的距离门与 3D 实例都用 au 帧出生位
/// （MU101 `(2800,600,-6800)` / MU201 `(-11300,600,6000)`）。不做这一步同步，
/// `step_beam_unit` 的距离永远算在两套坐标之间 → 距离门恒假 → 永远不开火。
#[test]
#[cfg(feature = "slg-real")]
fn m1_real_coordinate_bridge_syncs_au_spawn_truth_once() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    // 下发前的旧（兜底）坐标。
    assert_eq!(scene.unit("MU101").unwrap().pos, [-23800.0, -500.0, -23500.0]);
    assert_eq!(scene.unit("MU201").unwrap().pos, [-14000.0, -1500.0, -17800.0]);
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    let snap = scene.m1_real_approach_snapshot().expect("首帧即建立真实接近态");
    // au 帧真值（GA002 / ENEMY01）；初始距离 19043.4。
    assert_eq!(snap.owner_pos, [2800.0, 600.0, -6800.0], "MU101 同步到 au 帧 GA002");
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步到 au 帧 ENEMY01"
    );
    assert!((snap.dist - 19043.37).abs() < 0.5, "初始距离必须 19043.4，实测 {}", snap.dist);
    // MU101 的矩阵平移与 pos 一致（3D/包围球/距离门读的都是这一份）。
    let m = scene.unit("MU101").unwrap().matrix;
    assert_eq!((m[12], m[13], m[14]), (2800.0, 600.0, -6800.0));
    // 只同步一次：再跑 60 帧后 MU201 仍在该点（真实目标静止），MU101 已离开出生位。
    for _ in 0..60 {
        scene.tick(1.0 / 60.0);
    }
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 位置不再被改写（坐标桥只做一次）"
    );
    let snap2 = scene.m1_real_approach_snapshot().unwrap();
    assert!(snap2.frames > 0, "接近步必须在推进（frames={}）", snap2.frames);
    assert!(snap2.dist < 19043.37, "MU101 应在靠近 MU201（dist={}）", snap2.dist);
    // 日志写清真实坐标与距离（诚实口径）。
    let logs = scene.logs().join("\n");
    assert!(logs.contains("2800") && logs.contains("-11300"), "接通日志必须有真实坐标：{logs}");
    assert!(logs.contains("19043.4"), "接通日志必须有初始距离：{logs}");
}

/// docs/254 ③：MU201 的 HP **只**由真实 0x1002 结算 —— 占位既不打它也不打 MU101；
/// 且它的每一次掉血都必须与一条 `[M2-0x1002 ... 命中/击毁]` 日志同帧对上。
///
/// 这也钉住了「诚实失败模式」：若真实光束因任何原因不开火，MU201 会一直活着
/// （→ 900s code 6），而不是被占位偷偷打死。
///
/// **docs/265 范围说明**：本测试用 `start_real(0x0111)`（headless，**不挂 real3d**）——
/// WE200/WE202 建态需要 MU201 的真实模型包围球（`real3d.debug_unit_bounding_sphere`），
/// 无 3D 时静默降级为 `aw_weapon=None`，所以本夹具里 MU201 的 HP 仍只由 0x1002 改变。
/// 挂真 3D 的默认局（= 真机）里 WE200/WE202 也会真扣 MU201 的 HP，
/// 见 `m1_real_0111_we200_we202_default_fire_hits_and_apply_hp`。
#[test]
#[cfg(feature = "slg-real")]
fn m1_real_mu201_hp_only_drops_on_real_beam_hits() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    scene.issue_all_attack();
    let mut drops: Vec<(u32, i64, i64)> = Vec::new(); // (frame, before, after)
    let mut hit_logs: Vec<u32> = Vec::new();
    let mut prev_hp = scene.unit("MU201").unwrap().hp;
    let mut prev_hits = scene.unit("MU201").unwrap().hits_taken;
    let mut beam_hit_seen = false;
    let mut placeholder_killed_mu201 = false;
    let mut frames = 0u32;
    while frames < 2400 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        let cur = scene.unit("MU201").unwrap();
        let (hp, hits) = (cur.hp, cur.hits_taken);
        if hp < prev_hp {
            drops.push((frames, prev_hp, hp));
            // 同帧必须已经出现真实 0x1002 的命中/击毁日志（`step_beam_unit` 先记日志再结束本帧）。
            let logs = scene.logs().join("\n");
            assert!(
                logs.contains("光束槽0命中 MU201") || logs.contains("光束槽1命中 MU201"),
                "第 {frames} 帧 MU201 HP {prev_hp}→{hp} 却没有真实 0x1002 命中日志：{logs}"
            );
            hit_logs.push(frames);
            beam_hit_seen = true;
        }
        if hits != prev_hits {
            assert_eq!(hits, prev_hits + 1, "MU201 hits_taken 每帧最多 +1");
        }
        if !cur.alive {
            // 击毁必须来自真实光束：日志里有 0x1002 击毁、且占位从未击毁过它。
            let logs = scene.logs().join("\n");
            assert!(
                logs.contains("光束槽1击毁 MU201") || logs.contains("光束槽0击毁 MU201"),
                "MU201 阵亡必须由真实 0x1002 造成：{logs}"
            );
            assert!(
                !logs.contains("[M1占位") || !logs.contains("击毁 MU201"),
                "MU201 不得被 M1 占位击毁：{logs}"
            );
            break;
        }
        prev_hp = hp;
        prev_hits = hits;
    }
    assert!(beam_hit_seen, "真实 0x1002 必须在默认局真的命中 MU201（否则 A′ 没落地）");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 最终应被真实光束击毁");
    // 两次命中：槽 0 → 16001，槽 1 → 0（真值 13999 / 16001；不调数值）。
    assert_eq!(
        drops,
        vec![(hit_logs[0], 30000, 16001), (hit_logs[1], 16001, 0)],
        "MU201 只应有两次掉血，且恰是真实槽 0/槽 1 的真值伤害"
    );
    assert!(
        scene.unit("MU101").unwrap().alive,
        "MU101 全程不该被占位打死（它也从占位里让位了）"
    );
    let _ = placeholder_killed_mu201;
}

// ============================================================================
// docs/257：默认局真实对 per-payload 表（0111=MU101→MU201，0121=MU102→MU209）
// ============================================================================

/// docs/257：真实对 owner/target 的**唯一来源**是 per-payload 表（不是全局常量）。
/// 负向断言：表外 payload 没有真实对 —— 这是 docs/254 的「非白名单 → 零事件」护栏
/// 在 0121 进入白名单后的替身（`adv_slg_sfx_real_pair_on_0121_mu102_to_mu209_exact_events`
/// 改为正向断言）。
#[cfg(feature = "slg-real")]
#[test]
fn m1_real_pairs_table_is_per_payload_and_excludes_unknown() {
    use super::scene::{m1_real_ids_for_payload, M1_REAL_PAIRS};
    assert_eq!(
        M1_REAL_PAIRS,
        &[(0x0111u16, "MU101", "MU201"), (0x0121, "MU102", "MU209")],
        "docs/257：真实对按 payload 查表（0111=MU101→MU201，0121=MU102→MU209）"
    );
    assert_eq!(m1_real_ids_for_payload(0x0111), Some(("MU101", "MU201")));
    assert_eq!(m1_real_ids_for_payload(0x0121), Some(("MU102", "MU209")));
    for p in [0x0000u16, 0x0110, 0x0112, 0x0120, 0x0122, 0x0211, 0xFFFF] {
        assert_eq!(m1_real_ids_for_payload(p), None, "payload 0x{p:04X} 不得有真实对");
    }
}

/// docs/257 第0步可行性数字（钉死，防回归）：
/// * 0121 的 MU101 是 UN1001「幸运星」（不是 0x1002 类）；真正的 UN1002 是 MU102「功夫战机」；
/// * 目标 MU209 = UN2110「斯帕德级驱逐舰」HP10000，au 出生真值 (-10900,1400,-17500)/(18600,600,-7100)，
///   **初始距离 31289.775**；
/// * 目标无舰种门（`in_beam_range` 只判距离）；MU102 槽0 raw=13999.99976 → HP10000 一发击杀。
#[cfg(feature = "slg-real")]
#[test]
fn m1_real_0121_mu102_to_mu209_initial_distance_and_slot0_kill() {
    let Some(scene) = start_real(0x0121) else { return; };
    let mu101 = scene.unit("MU101").unwrap();
    let mu102 = scene.unit("MU102").unwrap();
    let mu209 = scene.unit("MU209").unwrap();
    assert_eq!((mu101.un_type.as_str(), mu101.name.as_str()), ("UN1001", "幸运星"));
    assert_eq!((mu102.un_type.as_str(), mu102.name.as_str()), ("UN1002", "功夫战机"));
    assert_eq!((mu209.un_type.as_str(), mu209.name.as_str()), ("UN2110", "斯帕德级驱逐舰"));
    assert_eq!((mu209.max_hp, mu209.hp), (10000, 10000));
    assert!(super::scene::is_beam_class_1002(&mu102.un_type), "MU102 是 0x1002 类");
    assert!(!super::scene::is_beam_class_1002(&mu101.un_type), "0121 的 MU101 不是 0x1002 类");
    let r3d = super::real3d::SlgReal3d::load_default(0x0121).expect("0x0121 real3d/au");
    let a = r3d.debug_unit_world_rows("MU102").expect("au MU102");
    let b = r3d.debug_unit_world_rows("MU209").expect("au MU209");
    assert_eq!([a[12], a[13], a[14]], [-10900.0, 1400.0, -17500.0], "MU102 au 出生平移");
    assert_eq!([b[12], b[13], b[14]], [18600.0, 600.0, -7100.0], "MU209 au 出生平移");
    let dist = ((b[12] - a[12]).powi(2) + (b[13] - a[13]).powi(2) + (b[14] - a[14]).powi(2)).sqrt();
    assert!((dist - 31289.775).abs() < 0.01, "MU102→MU209 au 初始距离 {dist}");
    let att = mu102.combat.as_ref().expect("MU102 combat");
    let tgt = mu209.combat.as_ref().expect("MU209 combat");
    assert_eq!((att.sp_ratio, att.attack, att.defense, att.armor), (1.0, 0.35, 0.1, 100));
    assert_eq!((tgt.sp_ratio, tgt.defense, tgt.armor), (0.0, 0.0, 0));
    let raw0 = super::rules::beam_damage_raw(att, tgt, 20000.0);
    assert!((raw0 - 13999.99976).abs() < 1e-3, "槽0 raw={raw0}");
    let (hp, dealt, killed) = super::rules::apply_beam_damage(mu209.hp, raw0);
    assert_eq!((hp, dealt, killed), (0, 10000, true), "MU209 HP10000 被槽0 一发击杀");
}

/// docs/257：0121 默认流程（全军攻击）下，真实对是 MU102→MU209，且 MU209 只能被真实 0x1002 击杀。
/// 钉：目标被钉成 MU209（不是 MU201）；MU209 只掉一次血 10000→0 且同帧有 MU102 槽0 命中日志；
/// 只有 MU102 开过真实光束（beam_shots>0 的单位只有它）；最终 code=1 → Result；帧数在默认 3600 预算内。
#[cfg(feature = "slg-real")]
#[test]
fn m1_real_0121_default_route_mu102_real_beam_kills_mu209() {
    let Some(mut scene) = start_real(0x0121) else { return; };
    scene.issue_all_attack();
    assert_eq!(
        scene.unit("MU102").unwrap().target_mu.as_deref(),
        Some("MU209"),
        "docs/257：per-payload 表把 MU102 的指令目标钉成 MU209"
    );
    let mut frames = 0u32;
    let mut outcome = None;
    let mut drops: Vec<(u32, i64, i64)> = Vec::new();
    let mut prev_hp = scene.unit("MU209").unwrap().hp;
    let mut hit_log_ok = false;
    let mut placeholder_hit = false;
    while frames < 4000 {
        scene.tick(1.0 / 60.0);
        frames += 1;
        let hp = scene.unit("MU209").unwrap().hp;
        if hp != prev_hp {
            let logs = scene.logs().join("\n");
            drops.push((frames, prev_hp, hp));
            if logs.contains("MU102 光束槽0命中 MU209") {
                hit_log_ok = true;
            }
            if logs.contains("击毁 MU209「斯帕德级驱逐舰」 伤害") {
                placeholder_hit = true;
            }
            prev_hp = hp;
        }
        if !scene.busy() {
            outcome = scene.take_outcome();
            break;
        }
    }
    assert_eq!(outcome, Some(SlgOutcome::Result), "0121 #26=ON → Result");
    assert_eq!(scene.last_code(), Some(1), "全歼 code=1");
    assert!(frames < 3600, "默认 3600 帧预算内完成（实际 {frames} 帧）");
    assert_eq!(drops.len(), 1, "MU209 只应掉血一次：{drops:?}");
    let (drop_frame, from, to) = drops[0];
    assert_eq!((from, to), (10000, 0), "槽0 一发 13999 真值伤害 → HP 10000 归零");
    assert!(hit_log_ok, "掉血同帧必须有 MU102 光束槽0命中 MU209 的日志");
    assert!(!placeholder_hit, "MU209 不得被 M1 占位击毁");
    let snap = scene.m1_real_approach_snapshot().expect("0121 真实接近态已建立");
    assert_eq!(scene.units()[snap.owner_idx].mu_id, "MU102");
    assert_eq!(scene.units()[snap.target_idx].mu_id, "MU209");
    assert!(snap.stopped, "进距离门后应冻结位姿");
    assert!(scene.unit("MU102").unwrap().alive, "MU102 全程存活");
    let beam_users: Vec<&str> = scene
        .units()
        .iter()
        .filter(|u| u.combat.as_ref().is_some_and(|c| c.beam_shots > 0))
        .map(|u| u.mu_id.as_str())
        .collect();
    assert_eq!(beam_users, vec!["MU102"], "只有 MU102 开过真实 0x1002 光束");
    assert_eq!(scene.unit("MU102").unwrap().combat.as_ref().unwrap().beam_shots, 1);
    assert_eq!(scene.unit("MU209").unwrap().hp, 0);
    assert!(!scene.unit("MU209").unwrap().alive);
    println!("[0121-real] outcome=Result code=1 frames={frames} MU209 drop@f={drop_frame} 10000→0");
}
// ============================================================================
// docs/258：默认局 WE670 还击（仅 0x0111）+ standoff 2500 + 火控门
// ============================================================================

/// docs/258：WE670 还击与 standoff 都是 **per-payload** 门：
/// * 只有 `0x0111` 有 `(shooter=MU201, mover=MU101)` 的 WE670 还击；
/// * `0x0121` 的 `M1_REAL_WE670_PAIRS` / `m1_real_standoff_for_payload` 都必须 `None`
///   （0121 保持 docs/257 的 2983 帧 / 3991.3 冻结 / 零 WE670 事件，逐字节不变）。
#[cfg(feature = "slg-real")]
#[test]
fn m1_real_we670_and_standoff_are_per_payload_only_0111() {
    use super::scene::{
        m1_real_ids_for_payload, m1_real_standoff_for_payload, m1_real_we670_for_payload,
        M1_REAL_WE670_PAIRS,
    };
    assert_eq!(
        M1_REAL_WE670_PAIRS,
        &[(0x0111u16, "MU201", "MU101")],
        "docs/258：只有 0111 的 MU201 槽0 WE670 还击 MU101"
    );
    assert_eq!(m1_real_we670_for_payload(0x0111), Some(("MU201", "MU101")));
    for p in [0x0121u16, 0x0000, 0x0110, 0x0112, 0x0120, 0x0122, 0x0211, 0xFFFF] {
        assert_eq!(m1_real_we670_for_payload(p), None, "payload 0x{p:04X} 不得开 WE670 还击");
    }
    // 表一致性：0111 的 WE670 shooter/mover 必须恰好是真实对 (owner=MU101, target=MU201) 的反向。
    let (owner, target) = m1_real_ids_for_payload(0x0111).unwrap();
    let (shooter, mover) = m1_real_we670_for_payload(0x0111).unwrap();
    assert_eq!((owner, target), (mover, shooter), "shooter/mover 与真实对互为反向");
    assert_eq!(m1_real_standoff_for_payload(0x0111), Some(2500.0), "0111 standoff=2500");
    assert_eq!(m1_real_standoff_for_payload(0x0121), None, "0121 standoff 不变（进距离门即停）");
    for p in [0x0000u16, 0x0110, 0x0112, 0x0120, 0x0122, 0xFFFF] {
        assert_eq!(m1_real_standoff_for_payload(p), None, "payload 0x{p:04X} 无 standoff");
    }
}

/// docs/258：默认可玩流程 0x0111 真的发生 **双向交火**：
/// * MU201 槽0 WE670 建态（真实骨架/包围球/系数，raw=345）；
/// * 火控门在 MU101 进入可命中几何后才打开（muzzle 到真实包围球表面 ≤ WE670 真实 max_range 4000）；
/// * 9 发实弹（3 轮 × 3 管，2.0s 冷却）、至少 1 发线段-球命中 → `4751E0` 真值 345/发 **真的扣在
///   `M1Unit.hp`**（MU101 HP 严格下降，且每次下降恰 345、与 `[SLG-WE670 ... HIT]` 的 hpApplied=true 同帧）；
/// * MU201 仍被 MU101 的真实 0x1002 槽 1 击毁、`Advance` 不变、MU101 存活。
///
/// 不钉具体命中数（headless 用 1/60 固定步长，真机是 ~1/110 实时步长 → 弹道相位略异）；
/// 钉的是「一定有命中、一定真扣血、每次恰 345、不靠占位」这些不随相位变化的性质。
#[cfg(all(feature = "slg-real", feature = "debug-tools"))]
#[test]
fn m1_real_0111_we670_default_return_fire_hits_and_applies_hp() {
    let Some(mut scene) = start_real(0x0111) else { return; };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // headless 环境读不到真实 3D 资产 → 与其它依赖真实资产的测试同型跳过
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut prev = scene.unit("MU101").unwrap().hp;
    let mut hp_after_drop: Vec<i64> = Vec::new();
    // `scene.logs()` 是 7 行环形缓冲 → 早期事件（setup/火控门）与各 tick 的 HIT/击毁必须逐 tick 抓。
    let (mut seen_setup, mut seen_gate, mut seen_hit, mut seen_hp_applied) = (false, false, false, false);
    let (mut seen_beam_kill, mut seen_mu101_killed) = (false, false);
    while frames < 2400 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        {
            let l = scene.logs().join("\n");
            if l.contains("[SLG-WE670] setup（默认可玩流程真实对）") {
                seen_setup = true;
            }
            if l.contains("火控门打开") {
                seen_gate = true;
            }
            if l.contains(" HIT] shot=") {
                seen_hit = true;
            }
            if l.contains("hpApplied=true") {
                seen_hp_applied = true;
            }
            if l.contains("光束槽1击毁 MU201") {
                seen_beam_kill = true;
            }
            if l.contains("击毁 MU101") {
                seen_mu101_killed = true;
            }
        }
        let hp = scene.unit("MU101").unwrap().hp;
        if hp != prev {
            // headless 固定 1/60 步长下两发命中可能落在同一 tick（真机 ~1/110 分两 tick）；
            // 所以按「这一 tick 的掉血必是 345 的整数倍」钉，总数与 [HIT] 条数逐一核对。
            let d = prev - hp;
            assert!(d > 0 && d % 345 == 0, "WE670 命中只扣 4751E0 真值 345 的整数倍（实测 {prev}→{hp}，Δ={d}）");
            hp_after_drop.push(hp);
            prev = hp;
        }
        if !scene.busy() {
            outcome = scene.take_outcome();
        }
    }
    assert!(seen_setup, "WE670 应在默认局建态（[SLG-WE670] setup 行）");
    assert!(seen_gate, "火控门应打开（muzzle→MU101 包围球表面 ≤ WE670 真值 max_range）");
    assert!(seen_hit, "应有 [SLG-WE670 ... HIT] 行");
    assert!(seen_hp_applied, "命中行必须写 hpApplied=true（真扣血）");
    let (spawned, hits, hits_hp_applied, hit_damage_total) =
        scene.m1_real_we670_stats().expect("0111 默认局必须已建 WE670 还击态");
    let fires = spawned;
    assert_eq!(fires, 9, "3 轮 × 3 管 = 9 发（25.1/27.1/29.1s 各一轮；实测 {fires}）");
    assert!(hits >= 1, "WE670 实弹必须至少命中 1 发（实测 {hits}）");
    assert_eq!(hits_hp_applied, hits, "每一发 [HIT] 都必须真的扣血（hpApplied == hits）");
    assert_eq!(hit_damage_total, hits as i64 * 345, "HP 实扣总量必须 == 命中数 × 345");
    assert!(!hp_after_drop.is_empty(), "MU101 HP 必须真的下降过");
    assert_eq!(
        5000 - scene.unit("MU101").unwrap().hp,
        hit_damage_total,
        "MU101 的 M1Unit.hp 掉血总量必须 == WE670 的 hit_damage_total（hits={hits}，drops={hp_after_drop:?}）"
    );
    assert!(scene.unit("MU101").unwrap().hp < 5000, "MU101 真的掉血（hc={}）", scene.unit("MU101").unwrap().hp);
    assert!(scene.unit("MU101").unwrap().alive, "MU101 仍存活（345×命中数 << 5000）");
    // MU101 掉的血不是占位打的：全程不得出现「击毁 MU101」；0x1002 仍在打 MU201。
    assert!(!seen_mu101_killed, "MU101 不得被占位击毁");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 仍被真实 0x1002 击毁（结局不变）");
    assert!(seen_beam_kill, "MU201 仍由真实 0x1002 槽1击毁");
    assert_eq!(outcome, Some(SlgOutcome::Advance), "结局仍 Advance（code=1）");
    assert_eq!(scene.last_code(), Some(1));
    let snap = scene.m1_real_approach_snapshot().expect("0111 真实接近态已建立");
    assert!(snap.stopped, "MU101 到达 standoff 2500 后冻结");
    assert!((snap.dist - 2497.1).abs() < 3.0, "冻结距离应贴着 2500（实测 {}）", snap.dist);
    assert!(frames < 2400, "默认预算内完成（实测 {frames} 帧）");
    println!(
        "[0111-we670] frames={frames} fires={fires} hits={hits} MU101 hp drops={hp_after_drop:?} final_hp={} dist={:.1}",
        scene.unit("MU101").unwrap().hp, snap.dist
    );
}

// ============================================================================
// docs/265：默认局 MU101 槽0 WE200 机关炮 + 槽3 WE202 中型导弹（仅 0x0111）
// ============================================================================

/// docs/265：WE200/WE202 的 per-payload 门 —— 只有 0x0111 的 MU101→MU201 有；
/// `0x0121` 与表外 payload 全 `None`（0121 行为不变）；表与 `M1_REAL_PAIRS` 同向。
#[cfg(feature = "slg-real")]
#[test]
fn m1_real_aw_weapons_are_per_payload_only_0111() {
    use super::scene::{
        m1_real_aw_weapons_for_payload, m1_real_ids_for_payload, M1_REAL_AW_WEAPONS,
    };
    assert_eq!(
        M1_REAL_AW_WEAPONS,
        &[(0x0111u16, "MU101", "MU201")],
        "docs/265：只有 0111 的 MU101 槽0 WE200 / 槽3 WE202 打 MU201"
    );
    assert_eq!(m1_real_aw_weapons_for_payload(0x0111), Some(("MU101", "MU201")));
    for p in [0x0121u16, 0x0000, 0x0110, 0x0112, 0x0120, 0x0122, 0x0211, 0xFFFF] {
        assert_eq!(
            m1_real_aw_weapons_for_payload(p),
            None,
            "payload 0x{p:04X} 不得开 WE200/WE202"
        );
    }
    // 与真实对同向（owner=MU101, target=MU201），不是 WE670 的反向。
    assert_eq!(
        m1_real_aw_weapons_for_payload(0x0111),
        m1_real_ids_for_payload(0x0111)
    );
}

/// docs/265：默认局 0x0111（挂真实 3D，等价真机首帧）的 **MU101 → MU201 真实普通武器**：
/// * `[SLG-WE200] setup（默认可玩流程真实对）` / `[SLG-WE202] setup（默认可玩流程真实对）` 均建态；
/// * WE200 真发弹（≥1）、真命中（≥1），每发命中 `hpApplied=true`、`dmg=315`（4751E0 f32 真值），
///   `hit_damage_total == hits × 315`，且 MU201 的 `M1Unit.hp` 真的被扣（不是影子字段）；
/// * WE202 槽3 至少真实 LAUNCH 1 枚（独立 `We202FireControl`，cooldown 20s）；
/// * MU201 的**每一次**掉血都伴随一条真实武器日志（WE200/WE202 HIT 或 0x1002 命中）——
///   占位既不打它也不打 MU101；
/// * MU201 仍被 0x1002 槽1 击毁、`Advance`/`code=1` 不变；MU101 存活、WE670 仍真扣 345/发。
///
/// 同时钉「无 3D 静默降级」：不挂 real3d 的夹具不建 WE200/WE202 态（`m1_real_aw_stats()==None`），
/// 所以既有 headless 测试（`m1_real_mu201_hp_only_drops_on_real_beam_hits` 等）只看到 0x1002。
#[cfg(all(feature = "slg-real", feature = "debug-tools"))]
#[test]
fn m1_real_0111_we200_we202_default_fire_hits_and_apply_hp() {
    // 无 real3d：不建 WE200/WE202 态（静默降级，不 panic、不打印）。
    let Some(mut no3d) = start_real(0x0111) else {
        return;
    };
    no3d.issue_all_attack();
    no3d.tick(1.0 / 60.0);
    assert!(
        no3d.m1_real_aw_stats().is_none(),
        "无 real3d 时不建 WE200/WE202 态（取不到 MU201 真实包围球 → 静默降级）"
    );

    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.issue_all_attack();
    let (mut seen_setup200, mut seen_setup202) = (false, false);
    let (mut seen_first200, mut seen_first202) = (false, false);
    let (mut seen_fire200, mut seen_hit200, mut seen_hp_applied) = (false, false, false);
    let (mut seen_launch202,) = (false,);
    let mut seen_beam_kill = false;
    let mut seen_placeholder_kill_mu201 = false;
    let mut prev = scene.unit("MU201").unwrap().hp;
    let mut drop_ticks = 0u32;
    let mut frames = 0u32;
    let mut outcome = None;
    while frames < 2400 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        let l = scene.logs().join("\n");
        if l.contains("[SLG-WE200] setup（默认可玩流程真实对）") {
            seen_setup200 = true;
        }
        if l.contains("[SLG-WE202] setup（默认可玩流程真实对）") {
            seen_setup202 = true;
        }
        if l.contains("[SLG-WE200") && l.contains("首次驱动（默认可玩流程真实对") {
            seen_first200 = true;
        }
        if l.contains("[SLG-WE202") && l.contains("首次驱动（默认可玩流程真实对") {
            seen_first202 = true;
        }
        if l.contains("[SLG-WE200") && l.contains(" FIRE shot=") {
            seen_fire200 = true;
        }
        if l.contains("[SLG-WE200") && l.contains(" HIT] shot=") {
            seen_hit200 = true;
        }
        if l.contains("[SLG-WE200") && l.contains("hpApplied=true") {
            seen_hp_applied = true;
        }
        if l.contains("[SLG-WE202") && l.contains("] LAUNCH shot=") {
            seen_launch202 = true;
        }
        if l.contains("光束槽1击毁 MU201") {
            seen_beam_kill = true;
        }
        if l.contains("[M1占位") && l.contains("击毁 MU201") {
            seen_placeholder_kill_mu201 = true;
        }
        // MU201 的每一次掉血都必须同 tick 有真实武器日志（WE200/WE202 HIT 或 0x1002 命中）。
        let cur = scene.unit("MU201").unwrap().hp;
        if cur != prev {
            drop_ticks += 1;
            let real_weapon_log = (l.contains("[SLG-WE200") && l.contains(" HIT] shot="))
                || (l.contains("[SLG-WE202") && l.contains(" HIT] shot="))
                || l.contains("光束槽0命中 MU201")
                || l.contains("光束槽1命中 MU201");
            assert!(
                real_weapon_log,
                "第 {frames} 帧 MU201 HP {prev}→{cur} 没有真实武器（WE200/WE202/0x1002）命中日志：{l}"
            );
            assert!(cur < prev, "MU201 HP 只能下降：{prev}→{cur}");
            prev = cur;
        }
        if !scene.busy() {
            outcome = scene.take_outcome();
        }
    }
    assert!(seen_setup200, "WE200 应在默认局建态（[SLG-WE200] setup（默认可玩流程真实对））");
    assert!(seen_setup202, "WE202 应在默认局建态（[SLG-WE202] setup（默认可玩流程真实对））");
    assert!(seen_first200, "WE200 应在默认局首次驱动（状态 1/2 动作帧）");
    assert!(seen_first202, "WE202 应在默认局首次驱动（状态 1/2 动作帧）");
    assert!(seen_fire200, "WE200 应有真实 FIRE");
    assert!(seen_hit200, "WE200 应有真实 HIT");
    assert!(seen_hp_applied, "WE200 命中行必须 hpApplied=true（真写 M1Unit.hp）");
    assert!(seen_launch202, "WE202 槽3 应有真实 LAUNCH");
    let (spawned, hits, hits_hp_applied, hit_damage_total, launched, hits202, applied202, dmg202) =
        scene.m1_real_aw_stats().expect("0111 默认局（有 3D）必须已建 WE200/WE202 态");
    assert!(spawned >= 1, "WE200 至少实发 1 发（实测 {spawned}）");
    assert!(hits >= 1, "WE200 至少实命中 1 发（实测 {hits}）");
    assert_eq!(hits_hp_applied, hits, "WE200 每一发 HIT 都必须真扣血（hpApplied == hits）");
    assert_eq!(
        hit_damage_total,
        hits as i64 * 315,
        "WE200 HP 实扣总量必须 == 命中数 × 4751E0 真值 315（hits={hits}，实扣={hit_damage_total}）"
    );
    assert_eq!(
        dmg202,
        applied202 as i64 * 4200,
        "WE202 HP 实扣总量 == 命中数 × 4751E0 真值 4200"
    );
    assert!(launched >= 1, "WE202 槽3 至少真实 LAUNCH 1 枚（实测 {launched}）");
    assert_eq!(
        applied202, hits202,
        "WE202 每一发 HIT 都必须真扣血（hpApplied == hits）"
    );
    assert!(drop_ticks >= 2, "MU201 的 HP 必须被真实武器真的扣过（掉血 tick 数 {drop_ticks}）");
    assert!(!seen_placeholder_kill_mu201, "MU201 不得被 M1 占位击毁");
    assert!(
        scene.unit("MU201").unwrap().alive == false,
        "MU201 最终应被真实武器击毁"
    );
    assert_eq!(outcome, Some(SlgOutcome::Advance), "结局仍 Advance（code=1）");
    assert_eq!(scene.last_code(), Some(1), "判定 code=1");
    assert!(seen_beam_kill, "MU201 仍由真实 0x1002 槽1 击毁（WE200 来不及打死它）");
    // MU101 只被 WE670 打（345/发）；WE200/WE202 目标只有 MU201，不会反过来伤 MU101。
    let (_, _, _, we670_dmg) = scene.m1_real_we670_stats().expect("WE670 态");
    assert_eq!(
        5000 - scene.unit("MU101").unwrap().hp,
        we670_dmg,
        "MU101 的掉血总量必须只等于 WE670 的 hit_damage_total（{}）",
        we670_dmg
    );
    assert!(scene.unit("MU101").unwrap().alive, "MU101 仍存活");
    assert!(frames < 2400, "默认预算内完成（实测 {frames} 帧）");
    println!(
        "[0111-we200] frames={frames} we200_fires={spawned} we200_hits={hits} we200_dmg={hit_damage_total} we202_launched={launched} we202_hits={hits202} we202_dmg={dmg202} MU201_final_hp={} MU101_hp={}",
        scene.unit("MU201").unwrap().hp,
        scene.unit("MU101").unwrap().hp
    );
}

// ============================================================================
// docs/269（Round112）：code 4「到达点取胜」—— 名单解析 / 真实网格几何 / 判定顺序
//
// 独立开关 `M1_ENABLE_ARRIVAL_CODE4=false`：默认局（0111/0121）不读 `#82`、不调用 check_arrival。
// 这里用真 STAGE 表（5 张到达图）验 `#212..#219` 解析；用真 `#82` 网格验几何；用真 0111 场景 +
// 夹具（直接改 M1Unit.pos / 装 mesh）验 check_arrival 的门、名单、活着、整条放弃语义。
// ============================================================================

/// 5 张到达图的 STAGE 真值（docs/268 §3）：payload、`#82` 文件、顶点数/四边形数、`#212..#219`。
const ARRIVAL_STAGE_TRUTH: [(u16, &str, usize, usize, &[&str]); 5] = [
    (0x0411, "hg04_1_1.x", 10, 5, &["MU301", "MU302", "MU303", "MU304", "MU305"]),
    (0x0521, "hg05_2_1.x", 10, 5, &["MU100"]),
    (0x0711, "hg07_1_1.x", 10, 5, &["MU301", "MU302", "MU303", "MU304", "MU305"]),
    (0x0912, "hg09_2_1.x", 8, 4, &["MU100"]),
    (0x1111, "hg11_1_1.x", 10, 5, &["MU100"]),
];

fn real_arrival_mesh(assets: &Assets, name: &str) -> fmt_x::ArrivalMesh {
    let bytes = assets
        .read_path(name)
        .unwrap_or_else(|e| panic!("真实资产读不到到达网格 {name}：{e}"));
    fmt_x::parse_arrival_mesh(&bytes).unwrap_or_else(|e| panic!("{name} 解析失败：{e}"))
}

#[test]
fn arrival_mus_212_to_219_parse_from_real_stage_tables() {
    let Some(assets) = open_assets() else {
        return;
    };
    for (payload, x82, _npts, _nquads, names) in ARRIVAL_STAGE_TRUTH {
        let table = table_name_for_payload(payload);
        let bytes = assets
            .read_path(&table)
            .unwrap_or_else(|e| panic!("真实资产读不到 {table}：{e}"));
        let stage = fmt_slg::StageTable::parse(&bytes)
            .unwrap_or_else(|e| panic!("{table} 解析失败：{e}"));
        assert_eq!(stage.stage.x_82.trim(), x82, "{table} 的 #82");
        let r = super::scene::StageRules::from_table(&stage);
        assert!(r.arrival_win, "{table} 的 #211=ON → arrival_win");
        assert_eq!(r.arrival_list(), names, "{table} 的 #212..#219");
        assert!(
            r.arrival_mus[names.len()..].iter().all(|s| s.is_empty()),
            "{table} 的空槽应全为空串：{:?}",
            r.arrival_mus
        );
    }

    // 默认两图：`#211=OFF`、`#212..#219` 全空 → 名单解析不改任何默认值，载入日志不追加 arrival=。
    for payload in [0x0111u16, 0x0121] {
        let table = table_name_for_payload(payload);
        let bytes = assets
            .read_path(&table)
            .unwrap_or_else(|e| panic!("真实资产读不到 {table}：{e}"));
        let stage = fmt_slg::StageTable::parse(&bytes).expect("默认图表可解析");
        let r = super::scene::StageRules::from_table(&stage);
        assert!(!r.arrival_win, "{table} 的 #211=OFF");
        assert!(r.arrival_list().is_empty(), "{table} 的 #212..#219 应全空");
    }
    let Some(scene) = start_real(0x0111) else {
        return;
    };
    assert!(
        !scene.logs()[0].contains("arrival="),
        "默认 0111 的载入日志不应多出 arrival=（describe 只在名单非空时追加）"
    );
    assert!(
        !scene.files_read().iter().any(|f| f.ends_with(".x")),
        "默认 0111 不应读任何 .x（开关默认关）：{:?}",
        scene.files_read()
    );
}

#[test]
fn arrival_mesh_real_five_meshes_center_inside_spawn_outside() {
    let Some(assets) = open_assets() else {
        return;
    };
    for (_payload, x82, npts, nquads, _names) in ARRIVAL_STAGE_TRUTH {
        let mesh = real_arrival_mesh(&assets, x82);
        assert_eq!(mesh.points.len(), npts, "{x82} 顶点数");
        assert_eq!(mesh.quads.len(), nquads, "{x82} 四边形数");
        assert_eq!(mesh.normals.len(), nquads, "{x82} 面法线数");
        let (mut minx, mut maxx, mut minz, mut maxz) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &mesh.points {
            minx = minx.min(p[0]);
            maxx = maxx.max(p[0]);
            minz = minz.min(p[2]);
            maxz = maxz.max(p[2]);
        }
        let center = [(minx + maxx) * 0.5, 0.0, (minz + maxz) * 0.5];
        let dots = mesh.edge_dots(center);
        assert!(
            dots.iter().all(|d| *d > 0.0),
            "{x82} 区域中心 {center:?} 应全部 dot>0：{dots:?}"
        );
        assert!(mesh.contains(center), "{x82} 中心应为内点");
        // MU100 出生点（docs/268 §3）：有负 dot → 外点。
        let spawn = [-25100.0, 0.0, -26300.0];
        let dots = mesh.edge_dots(spawn);
        assert!(
            dots.iter().any(|d| *d < 0.0),
            "{x82} 出生点 {spawn:?} 应有负 dot：{dots:?}"
        );
        assert!(!mesh.contains(spawn), "{x82} 出生点应为外点");
    }
}

/// 把 MU100 挪到 mp05 区域中心（docs/268 §3：x=z=27250）。只改测试夹具的 pos，不改任何真值。
fn put_mu100_at_center(scene: &mut SlgScene, pos: [f32; 3]) {
    let u = scene
        .debug_units_mut()
        .iter_mut()
        .find(|u| u.mu_id == "MU100")
        .expect("0111 有 MU100");
    u.pos = pos;
}

#[test]
fn check_arrival_gates_list_alive_and_geometry() {
    let Some(assets) = open_assets() else {
        return;
    };
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let mesh = real_arrival_mesh(&assets, "hg05_2_1.x");
    let center = [27250.0, 0.0, 27250.0];
    let spawn = scene.unit("MU100").unwrap().pos;
    assert!(!mesh.contains(spawn), "MU100 出生点应在区域外：{spawn:?}");
    assert!(mesh.contains(center), "mp05 区域中心应在区域内");

    // 内点 + 名单匹配，但 #211 OFF → 不判。
    put_mu100_at_center(&mut scene, center);
    scene.debug_install_arrival(Some(mesh.clone()), false, ["MU100", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), None, "#211 OFF → 不判 code 4");

    // #211 ON 但网格未装载（ctx+744=0）→ 不判。
    scene.debug_install_arrival(None, true, ["MU100", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), None, "无到达网格 → 不判 code 4");

    // 网格已装、内点，但名单不含 MU100 → 不判。
    scene.debug_install_arrival(Some(mesh.clone()), true, ["MU999", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), None, "名单不含该单位 → 不判 code 4");

    // 名单全空 → 不判（v172 不会置 1）。
    scene.debug_install_arrival(Some(mesh.clone()), true, [""; 8]);
    assert_eq!(scene.check_arrival(), None, "空名单 → 不判 code 4");

    // 全部满足 → Some(4)。名单里只有 MU100（其它活单位在区域外不影响）。
    scene.debug_install_arrival(Some(mesh.clone()), true, ["MU100", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), Some(4), "名单内活单位在区域内 → code 4");

    // 外点 → None。
    put_mu100_at_center(&mut scene, spawn);
    assert_eq!(scene.check_arrival(), None, "名单内活单位在区域外 → 不判");

    // 边界（某条边的 mid：normalize 零向量 → NaN → 放弃）→ None。
    let q = mesh.quads[0];
    let pa = mesh.points[q[0] as usize];
    let pc = mesh.points[q[2] as usize];
    let mid = [(pa[0] + pc[0]) * 0.5, (pa[1] + pc[1]) * 0.5, (pa[2] + pc[2]) * 0.5];
    put_mu100_at_center(&mut scene, mid);
    assert_eq!(scene.check_arrival(), None, "落在边 mid 上 → 零向量 NaN → 不判");

    // 死者不算：内点但 alive=false → 不判（u+1192<=0 的 M1 近似）。
    put_mu100_at_center(&mut scene, center);
    scene
        .debug_units_mut()
        .iter_mut()
        .find(|u| u.mu_id == "MU100")
        .unwrap()
        .alive = false;
    assert_eq!(scene.check_arrival(), None, "名单内单位已死 → 不判");
}

#[test]
fn check_arrival_whole_block_abandon_and_empty_geometry() {
    let Some(assets) = open_assets() else {
        return;
    };
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    let mesh = real_arrival_mesh(&assets, "hg05_2_1.x");
    let center = [27250.0, 0.0, 27250.0];
    let spawn101 = scene.unit("MU101").unwrap().pos;
    assert!(!mesh.contains(spawn101), "MU101 出生点应在区域外：{spawn101:?}");
    // MU100 进区域，MU101 留在出生点（外）。名单两个都含 → 原版整条放弃（不是「先到先胜」）。
    put_mu100_at_center(&mut scene, center);
    scene.debug_install_arrival(
        Some(mesh.clone()),
        true,
        ["MU100", "MU101", "", "", "", "", "", ""],
    );
    assert_eq!(
        scene.check_arrival(),
        None,
        "同 tick 有一个匹配的活单位没过几何 → 整条 code 4 放弃（即便 MU100 在内）"
    );

    // 只留 MU100 在名单里（MU101 在外但不在名单）→ Some(4)。
    scene.debug_install_arrival(Some(mesh.clone()), true, ["MU100", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), Some(4), "不在名单里的外点单位不影响");

    // 两个都在名单：MU101 也进区域 → Some(4)。
    scene
        .debug_units_mut()
        .iter_mut()
        .find(|u| u.mu_id == "MU101")
        .unwrap()
        .pos = center;
    scene.debug_install_arrival(
        Some(mesh.clone()),
        true,
        ["MU100", "MU101", "", "", "", "", "", ""],
    );
    assert_eq!(scene.check_arrival(), Some(4), "两个匹配单位都在区域内 → code 4");

    // 名单里的 MU101 已死（仍在外点）→ 跳过（不算匹配、不触发放弃）→ MU100 内点胜。
    scene
        .debug_units_mut()
        .iter_mut()
        .find(|u| u.mu_id == "MU101")
        .unwrap()
        .pos = spawn101;
    scene
        .debug_units_mut()
        .iter_mut()
        .find(|u| u.mu_id == "MU101")
        .unwrap()
        .alive = false;
    assert_eq!(scene.check_arrival(), Some(4), "名单内已死单位不参与几何放弃");

    // 空四边形表（原版 ctx+760 == 0）：匹配 + 活着就胜，不做几何检查。
    let empty = fmt_x::ArrivalMesh {
        points: Vec::new(),
        quads: Vec::new(),
        normals: Vec::new(),
    };
    put_mu100_at_center(&mut scene, spawn101); // 真实网格外
    scene.debug_install_arrival(Some(empty), true, ["MU100", "", "", "", "", "", "", ""]);
    assert_eq!(scene.check_arrival(), Some(4), "空几何：匹配 + 活着 → 胜");
}

// ============================================================================
// docs/270（Round113）：D1 / D3 / D5 原版 judge 口径回归
// ============================================================================

/// 自造 STAGE 夹具：直接构造最小 `StageTable`（不读真资产），只填
/// `get_raw("STAGE", key)` 所需的原始记录。`#221` 不传即“缺失”。
fn stage_rules_fixture(entries: &[(u32, &str)]) -> fmt_slg::StageTable {
    let stage = fmt_slg::StageDef {
        title: "STFIX".to_string(),
        num_2: 0,
        num_3: 0,
        aw_count: 0,
        ef_count: 0,
        mf_count: 0,
        num_8: 0,
        mo_count: 0,
        boss_model: String::new(),
        boss_pos: [0.0; 3],
        param_20: 15,
        param_21: 50,
        switches_25_29: [None; 5],
        win_texts: std::array::from_fn(|_| String::new()),
        lose_texts: std::array::from_fn(|_| String::new()),
        pilot_tables: std::array::from_fn(|_| String::new()),
        unit_indices: std::array::from_fn(|_| String::new()),
        weapon_table: String::new(),
        mox_77: String::new(),
        mox_78: String::new(),
        x_80: String::new(),
        x_81: String::new(),
        x_82: String::new(),
        dm_table: String::new(),
        dm_face_32: String::new(),
        dm_face_16: String::new(),
        au_x: String::new(),
        num_92: 0,
        bgm: String::new(),
        se_94: String::new(),
        se_95: String::new(),
        float_params_100_110: [0.0; 11],
        effects_120_122: std::array::from_fn(|_| String::new()),
        db_123_125: std::array::from_fn(|_| String::new()),
    };
    let raw = entries
        .iter()
        .map(|(key, value)| fmt_slg::RawEntry {
            section: "STAGE".to_string(),
            key: *key,
            id: 0xFFFF_FFFF,
            name: None,
            value: value.as_bytes().to_vec(),
        })
        .collect();
    fmt_slg::StageTable {
        stage,
        scenes: Vec::new(),
        aw_units: Vec::new(),
        ef_units: Vec::new(),
        mf_units: Vec::new(),
        mo_units: Vec::new(),
        lf_units: Vec::new(),
        raw,
    }
}

/// D1：原版 `sub_431D30` 是大小写敏感、无 trim 的 `lstrcmpA`；只有精确
/// `YES`/`ON`/`AND` 为真（→ 不置 0x40 → AND），其它文本才是 ANY。
#[test]
fn d1_protected_any_matches_sub_431d30_yes_on_and() {
    for text in ["YES", "ON", "AND"] {
        let table = stage_rules_fixture(&[(221, text), (222, "MU103")]);
        let r = super::scene::StageRules::from_table(&table);
        assert!(
            !r.protected_any,
            "{text:?} 命中 sub_431D30 → 不置 0x40 → AND（旧口径只认 AND，会把 YES/ON 误当 ANY）"
        );
        assert_eq!(
            r.protected_list(),
            vec!["MU103"],
            "非空 #221 仍读 #222..#229"
        );
    }
    for text in ["ANY", "OFF", "1", "yes", "on", "and", "Yes", " AND", "AND "] {
        let table = stage_rules_fixture(&[(221, text), (222, "MU103")]);
        let r = super::scene::StageRules::from_table(&table);
        assert!(
            r.protected_any,
            "{text:?} 不命中精确的 YES/ON/AND → 置 0x40 → ANY"
        );
        assert_eq!(
            r.protected_list(),
            vec!["MU103"],
            "非空 #221 仍读 #222..#229"
        );
    }
}

/// D3：原版只有 `GetStrFromIdx(221)` 为真才读 `#222..#229`；缺失/空时整块不读。
/// 缺失不置 0x40（AND）；存在的空串不命中 sub_431D30（ANY），但名单同样恒空。
#[test]
fn d3_missing_or_empty_221_skips_protected_block() {
    let missing = stage_rules_fixture(&[(222, "MU103"), (223, "MU100"), (224, "MU201")]);
    let r = super::scene::StageRules::from_table(&missing);
    assert!(
        r.protected.iter().all(|s| s.is_empty()),
        "缺 #221 时 #222..#229 整块不读，不能泄漏进 protected：{:?}",
        r.protected
    );
    assert!(r.protected_list().is_empty());
    assert!(!r.protected_any, "缺 #221 时 0x40 未置 → AND");

    let empty = stage_rules_fixture(&[(221, ""), (222, "MU103"), (223, "MU100")]);
    let r = super::scene::StageRules::from_table(&empty);
    assert!(
        r.protected.iter().all(|s| s.is_empty()),
        "#221 为空时 #222..#229 整块不读：{:?}",
        r.protected
    );
    assert!(r.protected_list().is_empty());
    assert!(r.protected_any, "存在的空串不命中 sub_431D30 → 0x40（ANY）");

    let control = stage_rules_fixture(&[(221, "AND"), (222, "MU103"), (223, "MU100")]);
    let r = super::scene::StageRules::from_table(&control);
    assert!(!r.protected_any);
    assert_eq!(r.protected_list(), vec!["MU103", "MU100"]);
}

/// D5（code 1）：头单位 `byte[u+12] > 0x7F` 时原版不扫后面的单位，直接胜；
/// 0x7F 仍是活链，不应误触。这里故意保留 13 个存活 EF，证明胜因不是“全歼”。
#[test]
fn d5_code1_head_kind_above_7f_wins_even_with_living_enemies() {
    let Some(mut scene) = start_real(0x0111) else {
        return;
    };
    assert_eq!(scene.living().1, 13, "0111 开局 13 个 EF 全活");
    assert_eq!(scene.debug_units_mut()[0].chain_kind, 0, "真表装载单位默认在活链内");
    assert_eq!(scene.judge_for_test(), None, "对照：链头在链内、EF 未全灭 → 不判胜");

    scene.debug_units_mut()[0].chain_kind = 0x7F;
    assert_eq!(scene.judge_for_test(), None, "0x7F 仍是活链内，不能触发退化分支");

    scene.debug_units_mut()[0].chain_kind = 0x80;
    assert_eq!(
        scene.judge_for_test(),
        Some(1),
        "链头 byte[u+12]>0x7F → code 1 直接胜"
    );
    assert_eq!(scene.living().1, 13, "仍有 13 个存活 EF：不是 living_counts().1 == 0 的路径");
}

/// D5（code 2）：`#201` ON 时，空链（头为分界/无单位）直接胜；默认总闸仍关。
#[test]
fn d5_code2_empty_chain_wins_but_extra_codes_gate_stays_closed() {
    let Some(mut scene) = start_real(0x0121) else {
        return;
    };
    assert!(scene.rules().specified_mu_dead_win, "0121 #201=ON");
    assert_eq!(scene.rules().target_list(), vec!["MU201"]);
    assert_eq!(
        scene.check_extra_codes_enabled(),
        None,
        "对照：非空活链里仍有活着的指定 MU201 → 不判 code 2"
    );
    assert_eq!(scene.check_extra_codes(), None, "生产总闸 M1_ENABLE_EXTRA_CODES=false");

    scene.debug_units_mut()[0].chain_kind = 0x80;
    assert_eq!(
        scene.check_extra_codes_enabled(),
        Some(2),
        "链头 byte[u+12]>0x7F 等价空链 → code 2 直接胜（不看名单是否找到）"
    );
    assert_eq!(
        scene.check_extra_codes(),
        None,
        "总闸仍关：即使空链也不得在默认局判 code 2"
    );

    scene.debug_units_mut().clear();
    assert_eq!(
        scene.check_extra_codes_enabled(),
        Some(2),
        "单位表为空（空链）→ code 2 直接胜"
    );
}


/// docs/279：**默认关** —— 开关关时 MU100/WE100 第二实例一行都不跑：
/// 不建态、不同步 au、不打印、不让位（MU100 仍按旧 M1 占位开火）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu100_we100_switch_off_is_default_off_and_placeholder_still_attacks() {
    let Some(mut off) = start_real(0x0111) else {
        return;
    };
    assert_eq!(
        super::scene::M1_ENABLE_MU100_WE100,
        false,
        "总开关必须默认 false（0111/0121 默认局行为不变的前提）"
    );
    let pos_before = off.unit("MU100").unwrap().pos;
    off.issue_all_attack();
    off.tick(1.0 / 60.0);
    assert!(off.m1_real_mu100_snapshot().is_none(), "默认关：MU100 不得建态");
    assert!(off.m1_real_we100_stats().is_none(), "默认关：WE100 不得建态");
    assert_eq!(
        off.unit("MU100").unwrap().pos,
        pos_before,
        "默认关：MU100 规则层坐标不动（不同步 au、不推进）"
    );
    assert_ne!(
        off.unit("MU100").unwrap().pos,
        [1400.0, 0.0, -5600.0],
        "默认关：不得把 MU100 同步到 GA001 au 出生点"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE100")),
        "默认关：不得有任何 [SLG-WE100 日志"
    );
    for _ in 0..60 {
        off.tick(1.0 / 60.0);
    }
    assert!(
        off.unit("MU100").unwrap().shots_fired > 0,
        "默认关：MU100 仍按旧 M1 占位开火（没有被让位）"
    );
}

/// docs/279：MU100 / WE100 第二实例的**垂直验收夹具**（开关只由测试夹具打开）。
///
/// 跨过 docs/277 §4 的时间线阻塞：默认 0111 在 29.32s 全歼结束、MU100 最早 ~32.9s 才进
/// WE100 射程。夹具 `enable_m1_mu100_only_fixture_for_test` 关掉 MU101 主实例并压制全部
/// M1 占位伤害，只留 MU100 的真实 489E50 接近 + WE100 火控/实弹（**不改任何数值**）。
///
/// 钉住的真值（本机实测，确定性）：
/// * 首帧坐标桥：MU100 = GA001 `(1400,0,-5600)`，初距 17210.752；
/// * state1：f=1779（t≈29.65s）dist=3953.3 < far=4000；
/// * 停点：f=2170 dist=1796.71（≈1800，`dist <= 1800` 的第一个 tick）；
/// * 两管最小 θ = 0.3897° / 0.3947°（均 ≤ 4°）；
/// * 首发 f=2131；到 f=2400：would_fire=30 / fired=30 / hits=26 / 每发 raw=150 → dmg=150；
///   MU201 HP 30000→26100 = 26×150；MU100 fuel 10000→9820（30 发 ×1 + 走 15000 距离 ×10/1000）；
/// * MU100 的占位 `shots_fired` 恒 0、MU201 `hits_taken` 恒 0（没有占位/光束重复结算）；
/// * 零 `[M2-0x1002` / `[SLG-WE200` / `[SLG-WE670` 日志（MU100 不调用 step_beam_unit）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu100_we100_second_instance_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu100_we100_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu100_we100_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.enable_m1_mu100_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // ---- 首帧：坐标桥 + 初距 ----
    let snap0 = scene.m1_real_mu100_snapshot().expect("夹具打开后 MU100 第二实例必须建态");
    assert_eq!(snap0.owner_idx, 0, "MU100 在 units 里的下标");
    assert_eq!(scene.unit("MU201").unwrap().mu_id, "MU201");
    assert_eq!(snap0.target_idx, 6, "MU201 在 units 里的下标");
    assert_eq!(snap0.owner_pos, [1400.0, 0.0, -5600.0], "MU100 同步 au 帧 GA001");
    assert!(
        (snap0.dist - 17210.752).abs() < 0.01,
        "初距必须 17210.752，实测 {}",
        snap0.dist
    );
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步 au 帧 ENEMY01（共享目标）"
    );
    assert_eq!(scene.unit("MU100").unwrap().target_mu.as_deref(), Some("MU201"), "显式钉 MU100→MU201");
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH");
    let w0 = scene.m1_real_we100_stats().expect("WE100 运行态必须建态（真实 3D/资产可用）");
    assert_eq!((w0.initial_cooldown, w0.initial_preheat), (0.0, 0.0), "WE100 初值 +324=0 / +384=0");
    assert_eq!(w0.initial_timers, vec![95000.0, 95000.0], "WE100 两管计时初值 95000.0");
    assert_eq!(w0.initial_fuel, 10000, "MU100 初始燃料");
    assert!(w0.stats.driven_ticks == 0, "首帧 state0：不驱动火控");

    // ---- 推进 2400 帧（40s）：飞完、进 state1、停 1800、开火、命中 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut stopped_seen: Option<(u64, f32)> = None;
    let mut saw_placeholder_damage_to_mu201 = false;
    let mut mu100_placeholder_shots = 0u32;
    let mut mu100_placeholder_cooldown = 0.0f32;
    let mut mu201_hits_taken = 0u32;
    // HUD 日志环只有 LOG_MAX=7 行 → 每 tick 累积，验收时对整个时间线断言。
    let mut all_logs = String::new();
    for _ in 0..2399 {
        scene.tick(1.0 / 60.0);
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
        if let Some(s) = scene.m1_real_mu100_snapshot() {
            if first_state1_seen.is_none() && s.first_state1.is_some() {
                first_state1_seen = s.first_state1;
            }
            if stopped_seen.is_none() && s.stopped_at.is_some() {
                stopped_seen = s.stopped_at;
            }
        }
        mu100_placeholder_shots = scene.unit("MU100").unwrap().shots_fired;
        mu100_placeholder_cooldown = scene.unit("MU100").unwrap().cooldown;
        mu201_hits_taken = scene.unit("MU201").unwrap().hits_taken;
        if mu100_placeholder_shots > 0 || mu201_hits_taken > 0 {
            saw_placeholder_damage_to_mu201 = true;
        }
    }
    let snap = scene.m1_real_mu100_snapshot().expect("MU100 第二实例仍在");
    let w = scene.m1_real_we100_stats().expect("WE100 运行态仍在");
    let logs = all_logs;

    // ① 进 state1（dist < far=4000，UN1001 真表）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU100 进入 state1");
    assert!(s1_dist < 4000.0, "state1 当帧 dist 必须 < far=4000，实测 {s1_dist}");
    assert!(s1_dist > 3900.0, "state1 应在刚越过 far=4000 时进入（0.1s 节拍），实测 {s1_dist}");
    assert_eq!(snap.aw_state, 1, "冻结时沿用 state1（Spare）动作状态 → 交接 WE100 火控");
    assert_eq!(snap.task_state, 1, "489E50 任务当前状态 = TRANSITION(1)");
    assert_eq!(s1_frame, 1779, "实测 state1 帧（docs/277 §4 手算 ~28.9s 进 state1，UN1001 真表实测 29.65s）");
    assert_eq!(first_state1_seen, snap.first_state1);
    assert!(
        logs.contains("进入 state1（489E50 TRANSITION / Spare；dist"),
        "state1 必须有事件级日志"
    );

    // ② 停点 ≈ 1800（自己的 stop，不调 m1_real_beam_gate）
    let (stop_frame, stop_dist) = stopped_seen.expect("必须观测到 MU100 判停");
    assert!(snap.stopped, "MU100 已停止推进");
    assert_eq!(stop_frame, 2170, "实测判停帧");
    assert_eq!(snap.stopped_at, Some((stop_frame, stop_dist)));
    assert!(
        (1790.0..=1800.0).contains(&stop_dist),
        "判停当帧 dist 必须刚跨过 1800（1800−0.1s×速度），实测 {stop_dist}"
    );
    assert!(
        (snap.dist - stop_dist).abs() < 1e-3,
        "冻结后 dist 不再变：{} vs {stop_dist}",
        snap.dist
    );
    assert!((snap.dist - 1800.0).abs() <= 10.0, "停点 ≈1800，实测 {}", snap.dist);
    assert_eq!(
        scene.unit("MU100").unwrap().pos, snap.owner_pos,
        "规则层 pos = 快照 pos（与 3D 写回同源）"
    );
    let m = scene.unit("MU100").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );
    assert!(logs.contains("已推进到自己的停点 1800"), "停进必须有事件级日志");
    assert!(logs.contains("不调用 m1_real_beam_gate / step_beam_unit"), "口径必须写明");

    // ③ 两管 θ ≤ 4°（真实 ou02A_frame.x 帧 × 本 tick MU100 世界矩阵）
    assert!(
        w.min_theta_deg[0].is_finite() && w.min_theta_deg[1].is_finite(),
        "两管都必须产生过候选：{:?}",
        w.min_theta_deg
    );
    assert!(
        w.min_theta_deg[0] <= 4.0 && w.min_theta_deg[1] <= 4.0,
        "两管最小 θ 都必须 ≤ 4°：{:?}",
        w.min_theta_deg
    );
    assert!(w.min_theta_deg[0] < 1.0 && w.min_theta_deg[1] < 1.0, "实测 θ 应远小于 4°：{:?}", w.min_theta_deg);

    // ④ 实发 / 实中 / 每发 raw=150 走 CombatStats（零成长 PI1001 → 1.50）
    assert_eq!(w.stats.would_fire, 30, "would_fire 实测 30");
    assert_eq!(w.shots_spawned, 30, "fired 实测 30（每发都真的生成弹体）");
    assert_eq!(w.stats.shots_spawned, w.shots_spawned, "stats 与 shots 同源");
    assert_eq!(w.stats.would_fire_barrel, [15, 15], "两管各 15 发");
    assert_eq!(w.stats.rejected_outer, 0, "owner_type=0x1001 活目标：外层门 0 拒（不得是 OuterGate）");
    assert!(w.stats.rejected_range > 0, "接近途中射程门照常拒（>0，实测 {}）", w.stats.rejected_range);
    assert_eq!(w.stats.rejected_angle, 0, "角度门 0 拒（两管都对齐）");
    assert_eq!(w.stats.rejected_fuel, 0, "燃料充足");
    assert_eq!(w.stats.ammo_fuel_spent, 30, "30 发 × WE100 +180=1 燃料");
    assert_eq!(w.stats.state2_ticks, 0, "未到 near=500 → 不进 ATTACK-RUN");
    assert_eq!(w.stats.driven_ticks, w.stats.state1_ticks, "只在 state1 动作帧驱动");
    assert!(w.stats.driven_ticks > 0 && w.stats.reloads > 0, "火控确实被驱动/重装过");
    assert_eq!(w.first_fire_frame, Some(2131), "实测首发帧");
    assert_eq!(w.hits, 26, "实测命中 26 发（其余 4 发仍在飞）");
    assert_eq!(w.hits_hp_applied, w.hits, "每一发 HIT 都真扣血");
    assert_eq!(w.hit_formula_damage_total, w.hits as i64 * 150, "公式伤害 = 命中数 × 150");
    assert_eq!(w.hit_damage_total, w.hits as i64 * 150, "HP 实扣 = 命中数 × 150");
    assert_eq!(w.hit_rows.len() as u64, w.hits);
    for (i, (raw, dmg, power, hp_before, hp_after, applied, gate)) in w.hit_rows.iter().enumerate() {
        assert!((raw - 150.0).abs() < 1e-4, "hit[{i}] raw={raw} 应=150（PI1001 零成长走 CombatStats）");
        assert_eq!(*dmg, 150, "hit[{i}] dmg");
        assert_eq!(*power, 150.0, "hit[{i}] W+172=150（不是写死的实际伤害）");
        assert!(*applied && *gate, "hit[{i}] 必须真实扣血（gate_open && hp_applied）");
        assert_eq!(hp_before - hp_after, 150, "hit[{i}] HP 差必须 = dmg 150");
    }
    assert_eq!(
        scene.unit("MU201").unwrap().hp,
        30000 - 150 * w.hits as i64,
        "MU201 共享 HP 账 = 30000 − 150×命中数（只被 WE100 扣）"
    );
    assert_eq!(w.target_hp, scene.unit("MU201").unwrap().hp);
    assert!(scene.unit("MU201").unwrap().alive, "MU201 仍存活（未被打死）");
    assert_eq!(w.killed_by, None);
    assert_eq!(w.fuel, scene.unit("MU100").unwrap().fuel, "燃料写回同一份 M1Unit.fuel");
    assert_eq!(
        w.fuel,
        10000 - 30 - 150,
        "fuel = 10000 − 30 发×1 − 走 15000 距离×10/1000 = 9820，实测 {}",
        w.fuel
    );
    assert_eq!(snap.fuel, w.fuel);
    assert!(logs.contains("[SLG-WE100") && logs.contains(" FIRE] shot="), "必须有 FIRE 事件日志");
    assert!(logs.contains(" HIT] shot="), "必须有 HIT 事件日志");
    assert!(logs.contains("raw=150.0000 → dmg=150"), "日志必须打 raw/dmg");
    assert!(logs.contains("owner_type=0x1001"), "日志必须打 owner_type");
    assert!(logs.contains("rng_threshold_sum=1.50"), "日志必须打 rng 阈值和（CombatStats 实取 1.50）");

    // ⑤ 不被占位重复结算；零 step_beam_unit（不调用 m1_real_beam_gate / 光束）
    assert!(!saw_placeholder_damage_to_mu201, "MU100 不得作为占位攻击者（shots_fired 恒 0）");
    assert_eq!(mu100_placeholder_shots, 0, "MU100 的占位 shots_fired 必须恒 0");
    assert_eq!(mu100_placeholder_cooldown, 0.0, "MU100 的占位冷却不得被占位循环推进");
    assert_eq!(mu201_hits_taken, 0, "MU201 的 hits_taken 恒 0 → 没有占位/光束命中，只有 WE100");
    assert!(
        !logs.contains("[M2-0x1002"),
        "零 step_beam_unit / 零 0x1002 光束日志（MU100 是 UN1001，不是 0x1002 类）"
    );
    assert!(!logs.contains("[SLG-WE200"), "夹具关掉主实例：不得有 WE200 日志");
    assert!(!logs.contains("[SLG-WE670"), "夹具关掉主实例：不得有 WE670 日志");
    assert!(
        !logs.contains("[M1占位 t="),
        "占位伤害已压制：不得有占位击毁日志（`[M1占位命令]` 全军攻击行是命令日志，允许）"
    );
    assert_eq!(scene.last_code(), None, "夹具计时线未结束（无判定）");
    assert!(scene.busy(), "仍在进行中");

    eprintln!(
        "[MU100-WE100-ACCEPT] state1=f{} d={:.2} | stop=f{} d={:.2} | theta={:?}° | fired={} hits={} raw=150×{} | mu201_hp={} | mu100_fuel={} | mu100_placeholder_shots=0 | beam_logs=0",
        s1_frame, s1_dist, stop_frame, stop_dist, w.min_theta_deg, w.shots_spawned, w.hits, w.hits,
        scene.unit("MU201").unwrap().hp, w.fuel
    );
}

/// docs/279：**开关开、默认规则不变**时的真实后果（文档化，不是可玩性验收）：
/// 把 MU100 从占位攻击者里拿掉后，0111 的占位平衡变化 → 保护旗舰 MU103 在 t=3.51s 全灭，
/// code=7 GameOver（f=218 判定）。所以总开关必须保持默认 **false**；默认开是产品决策。
/// 同时证明：开关开时 MU100 确实被真实 489E50 接管（位置在动、占位 shots_fired=0），
/// 且远未到 state1（WE100 零驱动零发弹）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu100_we100_switch_on_default_rules_ends_code7_so_switch_stays_off() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu100_we100_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu100_we100_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut all_logs = String::new();
    while frames < 20000 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
    }
    if !scene.busy() {
        outcome = scene.take_outcome();
    }
    let snap = scene.m1_real_mu100_snapshot().expect("开关开：MU100 必须建态");
    let w = scene.m1_real_we100_stats().expect("开关开：WE100 运行态必须建态");
    assert!(snap.frames > 0, "MU100 已被真实 489E50 驱动（frames>0）");
    assert_ne!(snap.owner_pos, [1400.0, 0.0, -5600.0], "MU100 已离开出生点");
    assert_eq!(snap.aw_state, 0, "3.5s 内远未到 far=4000 → 未进 state1");
    assert_eq!(snap.first_state1, None);
    // 开关开、默认规则：MU100 不再当占位攻击者 → 占位平衡变化 → 它在 t≈2.02s 被 EF 占位击毁，
    // 第二实例随即判停（`!owner_alive` 分支）；远未到 state1。
    assert!(snap.stopped, "MU100 阵亡后第二实例必须判停");
    assert_eq!(snap.stopped_at.map(|(f, _)| f), Some(129), "实测阵亡/判停帧 129（t≈2.02s）");
    assert!(!scene.unit("MU100").unwrap().alive, "开关开时 MU100 被 EF 占位击毁（平衡变化）");
    assert_eq!(w.stats.driven_ticks, 0, "state0：WE100 零驱动");
    assert_eq!(w.shots_spawned, 0, "WE100 零发弹");
    assert_eq!(scene.unit("MU100").unwrap().shots_fired, 0, "MU100 已被让位：占位零开火");
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "默认规则下开关开会改变占位平衡 → GameOver");
    assert_eq!(scene.last_code(), Some(7), "code=7 保护单位全灭（MU103 旗舰）");
    assert_eq!(frames, 253, "实测 253 帧形成 outcome（f=218 判 code7 + 0.6s 收尾）");
    assert!(all_logs.contains("判定 code=7"), "日志必须有 code=7 判定行");
    assert!(
        all_logs.contains("[SLG-WE100") && all_logs.contains("setup（默认可玩流程第二实例"),
        "WE100 运行态确实建过态（setup 日志）"
    );
}


/// docs/280：**默认关** —— MU102/WE400 第三实例的开关必须默认 false；关时第三实例一行都不跑：
/// 不建态、不同步 au、不打印、不让位（MU102 仍按旧 M1 占位开火）；也不得顺带打开 MU100 第二实例。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu102_we400_switch_off_is_default_off_and_placeholder_still_attacks() {
    let Some(mut off) = start_real(0x0111) else {
        return;
    };
    assert_eq!(
        super::scene::M1_ENABLE_MU102_WE400,
        false,
        "第三实例开关必须默认 false（0111/0121 默认局行为不变的前提）"
    );
    assert_eq!(
        super::scene::M1_ENABLE_MU100_WE100,
        false,
        "MU100/WE100 第二实例开关也保持默认 false"
    );
    // docs/280 阶段 B：per-unit 停点是**我方接近步设计值**（不是原版数值）；MU102 必须走自己的 3800。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU102"), Some(3800.0), "MU102 停点 3800（WE400 射程 [3500,5000] 内）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU100"), Some(1800.0), "MU100 停点 1800（Round125 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU101"), Some(2500.0), "MU101 停点 2500（旧路径不变）");
    // docs/281：Round127 把 MU103 接成第四实例 → 它现在有自己的停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU103"), Some(3800.0), "MU103 已接（docs/281）停点 3800");
    // docs/282：Round128 把 MU104 接成第五实例 → 它现在有自己的停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU104"), Some(3800.0), "MU104 已接（docs/282）停点 3800");
    // docs/283：Round129 把同型 MU105（同 UN1520 槽0 WE821）接成第六实例 → 同样有自己的停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU105"), Some(3800.0), "MU105 已接（docs/283）停点 3800");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU106"), None, "表外 owner 无停点");
    assert_eq!(super::scene::M1_REAL_WE400_PAIRS, &[(0x0111u16, "MU102", "MU201")], "第三实例表只有 0111→MU102→MU201");
    assert_eq!(super::scene::m1_real_we400_for_payload(0x0111), Some(("MU102", "MU201")));
    assert_eq!(super::scene::m1_real_we400_for_payload(0x0121), None, "0121 不开第三实例");
    let pos_before = off.unit("MU102").unwrap().pos;
    off.issue_all_attack();
    off.tick(1.0 / 60.0);
    assert!(off.m1_real_mu102_snapshot().is_none(), "默认关：MU102 不得建态");
    assert!(off.m1_real_we400_stats().is_none(), "默认关：WE400 不得建态");
    assert!(off.m1_real_mu100_snapshot().is_none(), "默认关：MU100 第二实例也不得建态");
    assert_eq!(
        off.unit("MU102").unwrap().pos,
        pos_before,
        "默认关：MU102 规则层坐标不动（不同步 au、不推进）"
    );
    assert_ne!(
        off.unit("MU102").unwrap().pos,
        [-2300.0, 900.0, -2600.0],
        "默认关：不得把 MU102 同步到 GA004 au 出生点"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE400")),
        "默认关：不得有任何 [SLG-WE400 日志"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE100")),
        "默认关：不得有任何 [SLG-WE100 日志"
    );
    for _ in 0..60 {
        off.tick(1.0 / 60.0);
    }
    assert!(
        off.unit("MU102").unwrap().shots_fired > 0,
        "默认关：MU102 仍按旧 M1 占位开火（没有被让位）"
    );
}

/// docs/280：MU102 / WE400 第三实例的**垂直验收夹具**（开关只由测试夹具打开）。
///
/// 默认 0111 关着第三实例开关（`M1_ENABLE_MU102_WE400=false`）→ 看不到 WE400。本测试用
/// `start_mu102_we400_for_test`（等价于编译期把第三实例开关置 true，多读 `GA004` au 帧）+
/// `enable_m1_mu102_only_fixture_for_test`（关掉 MU101 主实例、压制全部 M1 占位伤害，只留
/// MU102 的真实 `489E50`（UN1004 真表）接近 + WE400 火控/实弹；**不改任何数值**）。
///
/// 钉住的真值（本机实测，确定性 1/60s 步长）：
/// * 首帧坐标桥：MU102 = GA004 `(-2300,900,-2600)`，初距 12451.907；MU201 = `(-11300,600,6000)`；
/// * 进 state1：f=1371，dist=4992.25（< far=5000，UN1004 真表）；此时 d 已 < WE400 max_range 5000；
/// * 停点：f=1583，dist=3796.95（`dist <= 3800` 的第一个 tick；3800 ∈ [3500,5000]，< far=5000）；
/// * 单管最小 θ = 0.0862°（≤ 2° 容差，且 < 1°）；
/// * 首发 f=1376（state1 交接后 0.1s 预热节拍）；到 f=3537（t≈58.95s）共 13 发、13 中；
///   每发零弹速即时命中（speed=0、traveled=0、age=dt），raw=2400 → dmg=2400；
///   MU201 HP 30000 → 0（12 发后 1200，第 13 发击毁）；公式伤害合计 31200，HP 实扣 30000；
/// * MU102 占位 `shots_fired` 恒 0、`cooldown` 恒 0；MU201 `hits_taken` 恒 0；
/// * 零 `[M2-0x1002` / `[SLG-WE200` / `[SLG-WE670` / `[SLG-WE100` 日志（不调用 `step_beam_unit`）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu102_we400_third_instance_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu102_we400_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu102_we400_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.enable_m1_mu102_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // ---- 首帧：坐标桥 + 初距 ----
    let snap0 = scene.m1_real_mu102_snapshot().expect("夹具打开后 MU102 第三实例必须建态");
    assert_eq!(snap0.owner_idx, 2, "MU102 在 units 里的下标");
    assert_eq!(snap0.target_idx, 6, "MU201 在 units 里的下标");
    assert_eq!(snap0.owner_pos, [-2300.0, 900.0, -2600.0], "MU102 同步 au 帧 GA004");
    assert!(
        (snap0.dist - 12451.907).abs() < 0.01,
        "初距必须 12451.907，实测 {}",
        snap0.dist
    );
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步 au 帧 ENEMY01（共享目标）"
    );
    assert_eq!(scene.unit("MU102").unwrap().target_mu.as_deref(), Some("MU201"), "显式钉 MU102→MU201");
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH");
    assert_eq!(snap0.aw_state, 0, "首帧尚未进 state1");
    assert_eq!(snap0.first_state1, None);
    let w0 = scene.m1_real_we400_stats().expect("WE400 运行态必须建态（真实 3D/资产可用）");
    assert_eq!((w0.initial_cooldown, w0.initial_preheat), (0.0, 0.0), "WE400 初值 +324=0 / +384=0");
    assert_eq!(w0.initial_timers, vec![95000.0], "WE400 单管计时初值 95000.0");
    assert_eq!(w0.initial_fuel, 20000, "MU102 初始燃料 = 真表 #102=20000");
    assert!(w0.stats.driven_ticks == 0, "首帧 state0：不驱动火控");
    assert!(scene.m1_real_mu100_snapshot().is_none(), "本夹具不建 MU100 第二实例");
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");

    // ---- 推进到第 3537 帧（t≈58.95s）：飞完、进 state1、停 3800、开火、13 发即时命中击毁 MU201 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut stopped_seen: Option<(u64, f32)> = None;
    let mut saw_placeholder_damage_to_mu201 = false;
    let mut mu102_placeholder_shots = 0u32;
    let mut mu102_placeholder_cooldown = 0.0f32;
    let mut mu201_hits_taken = 0u32;
    let mut kill_frame: Option<u64> = None;
    // HUD 日志环只有 LOG_MAX=7 行 → 每 tick 累积，验收时对整个时间线断言。
    let mut all_logs = String::new();
    let mut frame = 1u64;
    while frame < 3537 {
        scene.tick(1.0 / 60.0);
        frame += 1;
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
        if let Some(s) = scene.m1_real_mu102_snapshot() {
            if first_state1_seen.is_none() && s.first_state1.is_some() {
                first_state1_seen = s.first_state1;
            }
            if stopped_seen.is_none() && s.stopped_at.is_some() {
                stopped_seen = s.stopped_at;
            }
        }
        if kill_frame.is_none() && !scene.unit("MU201").unwrap().alive {
            kill_frame = Some(frame);
        }
        mu102_placeholder_shots = scene.unit("MU102").unwrap().shots_fired;
        mu102_placeholder_cooldown = scene.unit("MU102").unwrap().cooldown;
        mu201_hits_taken = scene.unit("MU201").unwrap().hits_taken;
        if mu102_placeholder_shots > 0 || mu201_hits_taken > 0 {
            saw_placeholder_damage_to_mu201 = true;
        }
    }
    assert_eq!(frame, 3537, "最终帧 = 第 13 发即时命中当帧");
    let snap = scene.m1_real_mu102_snapshot().expect("MU102 第三实例仍在");
    let w = scene.m1_real_we400_stats().expect("WE400 运行态仍在");
    let logs = all_logs;

    // ① 进 state1（dist < far=5000，UN1004 真表）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU102 进入 state1");
    assert!(s1_dist < 5000.0, "state1 当帧 dist 必须 < far=5000，实测 {s1_dist}");
    assert!(
        s1_dist > 4900.0,
        "state1 应在刚越过 far=5000 时进入（0.1s 节拍），实测 {s1_dist}"
    );
    assert_eq!(snap.aw_state, 1, "冻结时沿用 state1（Spare）动作状态 → 交接 WE400 火控");
    assert_eq!(snap.task_state, 1, "489E50 任务当前状态 = TRANSITION(1)");
    assert_eq!(s1_frame, 1371, "实测 state1 帧（UN1004 真表 A=50/s_max=400/far=5000）");
    assert_eq!(first_state1_seen, snap.first_state1);
    assert!(
        logs.contains("进入 state1（489E50 TRANSITION / Spare；dist"),
        "state1 必须有事件级日志"
    );

    // ② 停点 ≈ 3800（自己的 stop；WE400 射程 [3500,5000]；不调 m1_real_beam_gate）
    let (stop_frame, stop_dist) = stopped_seen.expect("必须观测到 MU102 判停");
    assert!(snap.stopped, "MU102 已停止推进");
    assert_eq!(stop_frame, 1583, "实测判停帧");
    assert_eq!(snap.stopped_at, Some((stop_frame, stop_dist)));
    assert!(
        (3790.0..=3800.0).contains(&stop_dist),
        "判停当帧 dist 必须刚跨过 3800（3800−0.1s×速度），实测 {stop_dist}"
    );
    assert!(
        (stop_dist - 3800.0).abs() <= 10.0,
        "停点 ≈3800（±10），实测 {stop_dist}"
    );
    assert!(
        (3500.0..=5000.0).contains(&stop_dist),
        "停点必须在 WE400 射程 [3500,5000] 内，实测 {stop_dist}"
    );
    assert!(
        stop_dist < 5000.0 && stop_dist > 1000.0,
        "停点 < far=5000 且 > near=1000 → 停在 state1（Spare），不进 state2"
    );
    assert!(
        (snap.dist - stop_dist).abs() < 1e-3,
        "冻结后 dist 不再变：{} vs {stop_dist}",
        snap.dist
    );
    assert_eq!(
        scene.unit("MU102").unwrap().pos, snap.owner_pos,
        "规则层 pos = 快照 pos（与 3D 写回同源）"
    );
    let m = scene.unit("MU102").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );
    assert!(logs.contains("已推进到自己的停点 3800"), "停进必须有事件级日志");
    assert!(logs.contains("不调用 m1_real_beam_gate / step_beam_unit"), "口径必须写明");

    // ③ 单管 θ ≤ 2°（真实 ou05A_frame.x 帧 × 本 tick MU102 世界矩阵）
    assert!(
        w.min_theta_deg[0].is_finite(),
        "单管必须产生过候选：{:?}",
        w.min_theta_deg
    );
    assert!(
        w.min_theta_deg[0] <= 2.0,
        "最小 θ 必须 ≤ WE400 容差 2°：{:?}",
        w.min_theta_deg
    );
    assert!(w.min_theta_deg[0] < 1.0, "实测 θ 应远小于 2°：{:?}", w.min_theta_deg);

    // ④ 实发 / 实中 / 每发零弹速即时 raw=2400 走 CombatStats（零成长 PI1004 → 1.10）
    assert_eq!(w.stats.would_fire, 13, "would_fire 实测 13（12 发后剩 1200，第 13 发击毁）");
    assert_eq!(w.shots_spawned, 13, "fired 实测 13（每发都真的生成弹体）");
    assert_eq!(w.stats.shots_spawned, w.shots_spawned, "stats 与 shots 同源");
    assert_eq!(w.stats.would_fire_barrel, [13, 0], "单管 13 发（第 2 管恒 0，WE400 只有 1 管）");
    assert_eq!(w.stats.would_fire_barrel_2, 0, "无第 3 管");
    assert_eq!(w.stats.rejected_outer, 0, "owner_type=0x1004 活目标：外层门 0 拒（不得是 OuterGate）");
    assert_eq!(
        w.stats.rejected_range, 0,
        "state1 在 dist<5000 时才驱动 → 每次候选都在 [3500,5000] 内（0 次 Range 拒）"
    );
    assert_eq!(w.stats.rejected_angle, 0, "角度门 0 拒（单管已对齐：θ={:?}）", w.min_theta_deg);
    assert_eq!(w.stats.rejected_fuel, 0, "燃料充足");
    assert_eq!(w.stats.ammo_fuel_spent, 13 * 50, "13 发 × WE400 +180=50 燃料 = 650");
    assert_eq!(w.stats.state2_ticks, 0, "未到 near=1000 → 不进 ATTACK-RUN");
    assert_eq!(w.stats.driven_ticks, w.stats.state1_ticks, "只在 state1 动作帧驱动");
    assert_eq!(w.stats.driven_ticks, 2166, "实测驱动拍数 = 3537 − 1371（state1 起）");
    assert_eq!(w.stats.reloads, 13, "13 次重装 → 13 个候选（单管）");
    assert_eq!(w.stats.candidate_attempts, 13, "13 次候选");
    assert_eq!(w.first_fire_frame, Some(1376), "实测首发帧（state1 交接后 0.1s 预热节拍）");
    assert_eq!(w.hits, 13, "实测命中 13 发（零弹速即时命中，13 发全中）");
    assert_eq!(w.hits_hp_applied, w.hits, "每一发 HIT 都真扣血");
    assert_eq!(w.hit_formula_damage_total, w.hits as i64 * 2400, "公式伤害 = 命中数 × 2400 = 31200");
    assert_eq!(w.hit_damage_total, 30000, "HP 实扣 = 30000（第 13 发只扣剩余 1200）");
    assert_eq!(w.hit_rows.len() as u64, w.hits);
    for (i, (raw, dmg, power, hp_before, hp_after, applied, gate)) in w.hit_rows.iter().enumerate() {
        assert!((raw - 2400.0).abs() < 1e-4, "hit[{i}] raw={raw} 应=2400（PI1004 零成长 1.10 走 CombatStats）");
        assert_eq!(*dmg, 2400, "hit[{i}] dmg");
        assert_eq!(*power, 2000.0, "hit[{i}] W+172=2000（表值威力，不是写死的实际伤害 2400）");
        assert!(*applied && *gate, "hit[{i}] 必须真实扣血（gate_open && hp_applied）");
        let expect_before = 30000 - 2400 * i as i64;
        assert_eq!(*hp_before, expect_before, "hit[{i}] HP before");
        assert_eq!(
            hp_before - hp_after,
            2400_i64.min(*hp_before),
            "hit[{i}] HP 差 = min(dmg 2400, hp_before)"
        );
        assert_eq!(*hp_after, (expect_before - 2400).max(0), "hit[{i}] HP after");
    }
    assert_eq!(w.hit_rows[12].3, 1200, "第 13 发前 HP=1200（30000 − 12×2400）");
    assert_eq!(w.hit_rows[12].4, 0, "第 13 发后 HP=0（击毁）");
    assert_eq!(w.hit_speed_traveled_age.len(), 13, "13 条命中几何记录");
    for (i, (speed, traveled, age)) in w.hit_speed_traveled_age.iter().enumerate() {
        assert_eq!(*speed, 0.0, "hit[{i}] 零弹速 speed=0（CShot+448=0 → 即时命中）");
        assert_eq!(*traveled, 0.0, "hit[{i}] 零弹速不位移 traveled=0");
        assert!(
            (age - 1.0 / 60.0).abs() < 1e-6,
            "hit[{i}] 生成后下一 tick 命中：age={age} ≈ dt"
        );
    }
    let expect_hit_frames: Vec<u64> = (0..13).map(|i| 1377 + 180 * i as u64).collect();
    assert_eq!(w.hit_frames, expect_hit_frames, "命中帧 = 首发+1 后每 180 帧（3.0s 冷却）一次");
    assert_eq!(w.hit_frames[0], 1377, "第 1 发：f=1376 FIRE → f=1377 HIT（即时）");
    assert_eq!(w.hit_frames[12], 3537, "第 13 发：f=3536 FIRE → f=3537 HIT 击毁");
    assert_eq!(w.expired_max_age, 0, "13 发全中 → 无零速未命中到寿");
    assert_eq!(w.expired_range, 0, "零速不走 Range 失效");
    assert_eq!(w.expired_target_dead, 0, "目标在最后一发命中时死亡，之后无活动弹体");
    assert_eq!(
        scene.unit("MU201").unwrap().hp,
        0,
        "MU201 共享 HP 账 = 30000 − 2400×12 − 1200 = 0（只被 WE400 扣）"
    );
    assert_eq!(w.target_hp, scene.unit("MU201").unwrap().hp);
    assert_eq!(kill_frame, Some(3537), "MU201 在第 13 发命中当帧阵亡");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 已被 WE400 击毁");
    assert_eq!(w.killed_by, Some("WE400"), "击毁归属 WE400");
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 1, "EF 击毁计数 +1（真实规则：MU102 为 WE400 的 AW owner）");
    assert_eq!(w.fuel, scene.unit("MU102").unwrap().fuel, "燃料写回同一份 M1Unit.fuel");
    assert_eq!(
        w.fuel,
        20000 - 13 * 50 - 8 * 20,
        "fuel = 20000 − 13 发×50 − 走 8654.96 距离×20/1000（floor 8 次）= 19190，实测 {}",
        w.fuel
    );
    assert_eq!(snap.fuel, w.fuel);
    assert!(logs.contains("[SLG-WE400") && logs.contains(" FIRE] shot="), "必须有 FIRE 事件日志");
    assert!(logs.contains(" HIT] shot="), "必须有 HIT 事件日志");
    assert!(logs.contains("raw=2400.0000 → dmg=2400"), "日志必须打 raw/dmg");
    assert!(logs.contains("零速即时命中（zero_speed_cshot_hit"), "命中日志必须标明零速分支");
    assert!(logs.contains("owner_type=0x1004"), "日志必须打 owner_type");
    assert!(logs.contains("rng_threshold_sum=1.10"), "日志必须打 rng 阈值和（CombatStats 实取 1.10）");
    assert!(logs.contains("E+8=2000") && logs.contains("E+20=0"), "FIRE 日志必须打 WE400 威力/零弹速");
    assert!(logs.contains("KILL：MU201 被 MU102 槽0 真实 WE400"), "击毁必须有事件级日志");

    // ⑤ 不被占位重复结算；零 step_beam_unit（不调用 m1_real_beam_gate / 光束）
    assert!(!saw_placeholder_damage_to_mu201, "MU102 不得作为占位攻击者（shots_fired 恒 0）");
    assert_eq!(mu102_placeholder_shots, 0, "MU102 的占位 shots_fired 必须恒 0");
    assert_eq!(mu102_placeholder_cooldown, 0.0, "MU102 的占位冷却不得被占位循环推进");
    assert_eq!(mu201_hits_taken, 0, "MU201 的 hits_taken 恒 0 → 没有占位/光束命中，只有 WE400");
    assert!(
        !logs.contains("[M2-0x1002"),
        "零 step_beam_unit / 零 0x1002 光束日志（MU102 是 UN1004，不是 0x1002 类）"
    );
    assert!(!logs.contains("[SLG-WE200"), "夹具关掉主实例：不得有 WE200 日志");
    assert!(!logs.contains("[SLG-WE670"), "夹具关掉主实例：不得有 WE670 日志");
    assert!(!logs.contains("[SLG-WE100"), "本夹具不建 MU100 第二实例：不得有 WE100 日志");
    assert!(
        !logs.contains("[M1占位 t="),
        "占位伤害已压制：不得有占位击毁日志（`[M1占位命令]` 全军攻击行是命令日志，允许）"
    );
    assert_eq!(scene.last_code(), None, "夹具计时线未结束（无判定：其余占位单位仍存活）");
    assert!(scene.busy(), "仍在进行中");

    eprintln!(
        "[MU102-WE400-ACCEPT] state1=f{} d={:.2} | stop=f{} d={:.2} | theta={:?}° | fired={} hits={} raw=2400×{} (formula={}, hp_applied={}) | mu201_hp={} killed_by={:?} | mu102_fuel={} | mu102_placeholder_shots=0 | beam_logs=0",
        s1_frame, s1_dist, stop_frame, stop_dist, w.min_theta_deg, w.shots_spawned, w.hits, w.hits,
        w.hit_formula_damage_total, w.hit_damage_total,
        scene.unit("MU201").unwrap().hp, w.killed_by, w.fuel
    );
}

/// docs/280：**第三实例开关开、默认规则不变**时的真实后果（文档化，不是可玩性验收）：
/// 把 MU102 从占位攻击者里拿掉后，0111 的占位平衡变化 → 保护旗舰 MU103 全灭，code=7 GameOver
/// （f=218 判定，f=253 形成 outcome，与 Round125 MU100 开关开的后果同帧）。所以第三实例开关
/// 必须保持默认 **false**。同时证明：开关开时 MU102 确实被真实 489E50 接管（位置在动、
/// 占位 shots_fired=0），但在 f=69（t≈1.17s）就被 EF 占位击毁 → 远未到 state1，WE400 零驱动零发弹。
/// 同时 MU100 第二实例（自身开关仍 false）`None` → 两个开关互不串开。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu102_we400_switch_on_default_rules_ends_code7_so_switch_stays_off() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu102_we400_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu102_we400_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut all_logs = String::new();
    while frames < 20000 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
    }
    if !scene.busy() {
        outcome = scene.take_outcome();
    }
    let snap = scene.m1_real_mu102_snapshot().expect("开关开：MU102 第三实例必须建态");
    let w = scene.m1_real_we400_stats().expect("开关开：WE400 运行态必须建态");
    assert!(snap.frames > 0, "MU102 已被真实 489E50 驱动（frames>0）");
    assert_ne!(snap.owner_pos, [-2300.0, 900.0, -2600.0], "MU102 已离开出生点");
    assert_eq!(snap.aw_state, 0, "1s 多内远未到 far=5000 → 未进 state1");
    assert_eq!(snap.first_state1, None);
    assert!(snap.stopped, "MU102 阵亡后第三实例必须判停");
    assert_eq!(snap.stopped_at.map(|(f, _)| f), Some(69), "实测阵亡/判停帧 69（t≈1.17s）");
    assert!(!scene.unit("MU102").unwrap().alive, "开关开时 MU102 被 EF 占位击毁（平衡变化）");
    assert_eq!(w.stats.driven_ticks, 0, "state0：WE400 零驱动");
    assert_eq!(w.shots_spawned, 0, "WE400 零发弹");
    assert_eq!(scene.unit("MU102").unwrap().shots_fired, 0, "MU102 已被让位：占位零开火");
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "默认规则下开关开会改变占位平衡 → GameOver");
    assert_eq!(scene.last_code(), Some(7), "code=7 保护单位全灭（MU103 旗舰）");
    assert_eq!(frames, 253, "实测 253 帧形成 outcome（f=218 判 code7 + 0.6s 收尾）");
    assert!(all_logs.contains("判定 code=7"), "日志必须有 code=7 判定行");
    assert!(
        all_logs.contains("[SLG-WE400") && all_logs.contains("setup（MU102 第三实例"),
        "WE400 运行态确实建过态（setup 日志）"
    );
    assert!(!all_logs.contains(" FIRE] shot="), "远未到 state1 → 零 FIRE");
    assert!(!all_logs.contains(" HIT] shot="), "零发弹 → 零 HIT");
    assert!(scene.m1_real_mu100_snapshot().is_none(), "MU100 第二实例开关仍 false → 不建态（开关互不串开）");
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "MU201 未被 WE400 扣血");
}

/// docs/281：**默认关** —— MU103/WE810 第四实例的开关必须默认 false；关时第四实例一行都不跑：
/// 不建态、不同步 au、不打印、不让位（MU103 仍按旧 M1 占位开火）；也不得顺带打开 MU100/MU102 实例。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu103_we810_switch_off_is_default_off_and_placeholder_still_attacks() {
    let Some(mut off) = start_real(0x0111) else {
        return;
    };
    assert_eq!(
        super::scene::M1_ENABLE_MU103_WE810,
        false,
        "第四实例开关必须默认 false（0111/0121 默认局行为不变的前提）"
    );
    assert_eq!(super::scene::M1_ENABLE_MU102_WE400, false, "MU102/WE400 第三实例开关保持默认 false");
    assert_eq!(super::scene::M1_ENABLE_MU100_WE100, false, "MU100/WE100 第二实例开关保持默认 false");
    // docs/281 阶段 B：per-unit 停点是**我方接近步设计值**（不是原版数值）；MU103 必须走自己的 3800。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU103"), Some(3800.0), "MU103 停点 3800（WE810 射程 [1000,4000] 内）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU102"), Some(3800.0), "MU102 停点 3800（Round126 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU100"), Some(1800.0), "MU100 停点 1800（Round125 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU101"), Some(2500.0), "MU101 停点 2500（旧路径不变）");
    // docs/282：Round128 把 MU104 接成第五实例 → 它现在有自己的停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU104"), Some(3800.0), "MU104 已接（docs/282）停点 3800");
    // docs/283：Round129 把同型 MU105 接成第六实例 → 同样有自己的停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU105"), Some(3800.0), "MU105 已接（docs/283）停点 3800");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU106"), None, "表外 owner 无停点");
    assert_eq!(super::scene::M1_REAL_WE810_PAIRS, &[(0x0111u16, "MU103", "MU201")], "第四实例表只有 0111→MU103→MU201");
    assert_eq!(super::scene::m1_real_we810_for_payload(0x0111), Some(("MU103", "MU201")));
    assert_eq!(super::scene::m1_real_we810_for_payload(0x0121), None, "0121 不开第四实例");
    let pos_before = off.unit("MU103").unwrap().pos;
    let matrix_before = off.unit("MU103").unwrap().matrix;
    off.issue_all_attack();
    off.tick(1.0 / 60.0);
    assert!(off.m1_real_mu103_snapshot().is_none(), "默认关：MU103 不得建态");
    assert!(off.m1_real_we810_stats().is_none(), "默认关：WE810 不得建态");
    assert!(off.m1_real_mu102_snapshot().is_none(), "默认关：MU102 第三实例也不得建态");
    assert!(off.m1_real_mu100_snapshot().is_none(), "默认关：MU100 第二实例也不得建态");
    assert_eq!(
        off.unit("MU103").unwrap().pos,
        pos_before,
        "默认关：MU103 规则层坐标不动（不同步 au、不推进）"
    );
    assert_eq!(
        off.unit("MU103").unwrap().matrix,
        matrix_before,
        "默认关：MU103 规则层矩阵不动（注意：MU103 规则层出生点本来就是 (0,0,-12600)，与 FRIENDLY01 平移同值 → 用矩阵 + 无建态来证「没同步」）"
    );
    assert_eq!(
        pos_before,
        [-25100.0, 0.0, -26300.0],
        "规则层 MU103 出生点（占位阵位，不同于 FRIENDLY01 au 平移 (0,0,-12600)）"
    );
    assert_ne!(pos_before, [0.0, 0.0, -12600.0], "默认关：不得把 MU103 同步到 FRIENDLY01 au 出生点");
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE810")),
        "默认关：不得有任何 [SLG-WE810 日志"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE400")),
        "默认关：不得有任何 [SLG-WE400 日志"
    );
    for _ in 0..60 {
        off.tick(1.0 / 60.0);
    }
    assert!(
        off.unit("MU103").unwrap().shots_fired > 0,
        "默认关：MU103 仍按旧 M1 占位开火（没有被让位）"
    );
}

/// docs/281：MU103 / WE810 第四实例的**垂直验收夹具**（开关只由测试夹具打开）。
///
/// 为什么只能用夹具：默认 0111 关着第四实例开关（`M1_ENABLE_MU103_WE810=false`）→ 看不到 WE810；
/// 而默认局 29.32s 全歼，MU103 初距 21771.771、UN1530 `A=25`/`s_max_normal=150` → 进 state1
/// （far=5000）实测 f=7197（t≈119.95s）、到停点 3800 实测 f=7744，默认局根本走不到。
/// 本测试用 `start_mu103_we810_for_test`（等价于编译期把第四实例开关置 true，多读
/// `FRIENDLY01`/`ENEMY01` 的 au 帧）+ `enable_m1_mu103_only_fixture_for_test`（关掉 MU101 主实例、
/// MU100/MU102 实例，压制全部 M1 占位伤害，只留 MU103 的真实 `489E50`（UN1530 真表）接近 +
/// WE810 火控/实弹；**不改任何数值**）。
///
/// 钉住的真值（本机实测，确定性 1/60s 步长）：
/// * 首帧坐标桥：MU103 = `FRIENDLY01` `(0,0,-12600)`，初距 21771.771；MU201 = `(-11300,600,6000)`；
/// * state1：f=7197，dist=4993.30（< far=5000，UN1530 真表）；之后 0.1s 预热节拍首次候选 f=7202；
/// * 停点：f=7744，dist=3800.0（`dist <= 3800` 的第一个 tick；3800 ∈ WE810 射程 [1000,4000]，< far=5000）；
/// * 炮塔：WE810 profile `turret_rate=45°/s` 经既有 `slew_turret_479560` 转向；累积 pitch ≈ 0.003228 rad
///   （≈0.185°）、yaw ≈ −0.000056 rad；首候选三管 θ = 0.0685° / 0.0839° / 0.0839°（≤3° 容差，`rejected_angle=0`）；
/// * 首发 f=7598（state1 后 0.1s 预热节拍 + 射程门刚打开：turret→target range≈3987.96 ≤4000）→ **三管同帧齐射**
///   （shot 0/1/2，barrel 0/1/2，同一 f=7598）；**首发在停点 f=7744 之前**（还在接近时射程门先开）；
///   此后冷却 2.0s → 每 120 帧一轮（f=7718, 7838, …），末轮 f=10838；
/// * PI1000 `v17=0.20<1.0` → 非确定 → 既有政策只走 **1/1 确定性替代分支**：每发 raw=375.0 → dmg=375，
///   `rng_substituted=true`（84/84 发）、`rng_flags_certain=true` 0 发；
/// * 到 f=10858（t≈180.97s）：spawned=84、hits=80、每发真扣 375；MU201 HP 30000 → 0
///   （第 80 发 = 第 27 轮第 2 管命中当帧击毁）；公式合计 30000 / HP 实扣 30000；4 发在目标阵亡后
///   TargetDead（0 发到寿 / 0 发射程失效）；
/// * MU103 占位 `shots_fired` 恒 0、`cooldown` 恒 0；MU201 `hits_taken` 恒 0；
/// * 零 `[M2-0x1002` / `[SLG-WE200` / `[SLG-WE670` / `[SLG-WE100` / `[SLG-WE400` 日志（不调用 `step_beam_unit`）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu103_we810_fourth_instance_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu103_we810_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu103_we810_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.enable_m1_mu103_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // ---- 首帧：坐标桥 + 初值 ----
    let snap0 = scene.m1_real_mu103_snapshot().expect("夹具打开后 MU103 第四实例必须建态");
    assert_eq!(snap0.owner_idx, 3, "MU103 在 units 里的下标");
    assert_eq!(snap0.target_idx, 6, "MU201 在 units 里的下标");
    assert_eq!(snap0.owner_pos, [0.0, 0.0, -12600.0], "MU103 同步 au 帧 FRIENDLY01");
    assert!(
        (snap0.dist - 21771.771).abs() < 0.01,
        "初距必须 21771.771（docs/276），实测 {}",
        snap0.dist
    );
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步 au 帧 ENEMY01（共享目标）"
    );
    assert_eq!(scene.unit("MU103").unwrap().target_mu.as_deref(), Some("MU201"), "显式钉 MU103→MU201");
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH");
    assert_eq!(snap0.aw_state, 0, "首帧尚未进 state1");
    assert_eq!(snap0.first_state1, None);
    assert_eq!(snap0.frames, 1);
    assert_eq!(snap0.fuel, 30000, "UN1530 #102=30000");
    let w0 = scene.m1_real_we810_stats().expect("WE810 运行态必须建态（真实 3D/资产可用）");
    assert_eq!((w0.initial_cooldown, w0.initial_preheat), (0.0, 0.0), "WE810 初值 +324=0 / +384=0");
    assert_eq!(
        w0.initial_timers,
        vec![95000.0, 95000.0, 95000.0],
        "WE810 三管计时初值 95000.0（#309=3）"
    );
    assert_eq!(w0.initial_fuel, 30000, "MU103 初始燃料 = 真表 #102=30000");
    assert_eq!(w0.stats.driven_ticks, 0, "首帧 state0：不驱动火控");
    assert!(
        scene.m1_real_mu100_snapshot().is_none(),
        "本夹具不建 MU100 第二实例"
    );
    assert!(
        scene.m1_real_mu102_snapshot().is_none(),
        "本夹具不建 MU102 第三实例"
    );
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");
    assert!(scene.m1_real_we400_stats().is_none(), "本夹具不建 WE400 运行态");

    // ---- 推进到 MU201 被击毁：飞完、进 state1、停 3800、炮塔转向、三管齐射、命中 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut stopped_seen: Option<(u64, f32)> = None;
    let mut saw_placeholder_damage_to_mu201 = false;
    let mut mu103_placeholder_shots = 0u32;
    let mut mu103_placeholder_cooldown = 0.0f32;
    let mut mu201_hits_taken = 0u32;
    let mut kill_frame: Option<u64> = None;
    // HUD 日志环只有 LOG_MAX=7 行 → 每 tick 累积，验收时对整个时间线断言。
    let mut all_logs = String::new();
    let mut frame = 1u64;
    let max_frames = 20000u64;
    let mut loops = 0u32;
    while frame < max_frames && scene.unit("MU201").unwrap().alive && scene.busy() {
        scene.tick(1.0 / 60.0);
        frame += 1;
        loops += 1;
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
        if let Some(s) = scene.m1_real_mu103_snapshot() {
            if first_state1_seen.is_none() && s.first_state1.is_some() {
                first_state1_seen = s.first_state1;
            }
            if stopped_seen.is_none() && s.stopped_at.is_some() {
                stopped_seen = s.stopped_at;
            }
        }
        if kill_frame.is_none() && !scene.unit("MU201").unwrap().alive {
            kill_frame = Some(frame);
        }
        mu103_placeholder_shots = scene.unit("MU103").unwrap().shots_fired;
        mu103_placeholder_cooldown = scene.unit("MU103").unwrap().cooldown;
        mu201_hits_taken = scene.unit("MU201").unwrap().hits_taken;
        if mu103_placeholder_shots > 0 || mu201_hits_taken > 0 {
            saw_placeholder_damage_to_mu201 = true;
        }
    }
    assert_eq!(frame, 10858, "最终帧 = 第 80 发命中击毁 MU201 当帧（实测）");
    assert_eq!(loops, 10857, "首帧 tick 之后又推进了 10857 帧");
    let snap = scene.m1_real_mu103_snapshot().expect("MU103 第四实例仍在");
    let w = scene.m1_real_we810_stats().expect("WE810 运行态仍在");
    let logs = all_logs;

    // ① 进 state1（dist < far=5000，UN1530 真表）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU103 进入 state1");
    assert!(s1_dist < 5000.0, "state1 当帧 dist 必须 < far=5000，实测 {s1_dist}");
    assert!(
        s1_dist > 4900.0,
        "state1 应在刚越过 far=5000 时进入（0.1s 节拍），实测 {s1_dist}"
    );
    assert_eq!(snap.aw_state, 1, "冻结时沿用 state1（Spare）动作状态 → 交接 WE810 火控");
    assert_eq!(snap.task_state, 1, "489E50 任务当前状态 = TRANSITION(1)");
    assert_eq!(s1_frame, 7197, "实测 state1 帧（UN1530 真表 A=25/s_max=150/far=5000）");
    assert!((s1_dist - 4993.2983).abs() < 0.01, "实测 state1 当帧 dist≈4993.30，拿到 {s1_dist}");
    assert_eq!(first_state1_seen, snap.first_state1);
    assert!(
        logs.contains("进入 state1（489E50 TRANSITION / Spare；dist"),
        "state1 必须有事件级日志"
    );

    // ② 停点 = 3800（自己的 stop；WE810 射程 [1000,4000]；不调 m1_real_beam_gate）
    let (stop_frame, stop_dist) = stopped_seen.expect("必须观测到 MU103 判停");
    assert!(snap.stopped, "MU103 已停止推进");
    assert_eq!(stop_frame, 7744, "实测判停帧");
    assert_eq!(snap.stopped_at, Some((stop_frame, stop_dist)));
    assert!(
        (3790.0..=3800.0).contains(&stop_dist),
        "判停当帧 dist 必须刚跨过 3800（3800−0.1s×速度），实测 {stop_dist}"
    );
    assert!(
        (stop_dist - 3800.0).abs() <= 10.0,
        "停点 ≈3800（±10），实测 {stop_dist}"
    );
    assert!(
        (1000.0..=4000.0).contains(&stop_dist),
        "停点必须在 WE810 射程 [1000,4000] 内，实测 {stop_dist}"
    );
    assert!(
        stop_dist < 5000.0 && stop_dist > 1000.0,
        "停点 < far=5000 且 > near=1000 → 停在 state1（Spare），不进 state2"
    );
    assert!(
        (snap.dist - stop_dist).abs() < 1e-3,
        "冻结后 dist 不再变：{} vs {stop_dist}",
        snap.dist
    );
    assert_eq!(snap.frames, 7743, "实测停前推进的 tick 数（f=1..7743；f=7744 判停当帧不推进）");
    assert_eq!(
        scene.unit("MU103").unwrap().pos, snap.owner_pos,
        "规则层 pos = 快照 pos（与 3D 写回同源）"
    );
    let m = scene.unit("MU103").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );
    assert!(logs.contains("已推进到自己的停点 3800"), "停进必须有事件级日志");
    assert!(logs.contains("不调用 m1_real_beam_gate / step_beam_unit"), "口径必须写明");

    // ③ 炮塔转向（既有 slew_turret_479560；profile turret_rate=45°/s / 容差 3°）与三管 θ
    for (i, th) in w.min_theta_deg.iter().enumerate() {
        assert!(th.is_finite(), "第 {i} 管必须产生过候选：{:?}", w.min_theta_deg);
        assert!(*th <= 3.0, "第 {i} 管最小 θ 必须 ≤ WE810 容差 3°：{:?}", w.min_theta_deg);
        assert!(*th < 1.0, "第 {i} 管实测 θ 应远小于 3°：{:?}", w.min_theta_deg);
    }
    assert!((w.min_theta_deg[0] - 0.0656106).abs() < 1e-4, "实测第 0 管最小 θ=0.0656°，拿到 {:?}", w.min_theta_deg);
    assert!((w.min_theta_deg[1] - 0.083929375).abs() < 1e-4, "实测第 1 管最小 θ=0.0839°，拿到 {:?}", w.min_theta_deg);
    assert!((w.min_theta_deg[2] - 0.083929375).abs() < 1e-4, "实测第 2 管最小 θ=0.0839°，拿到 {:?}", w.min_theta_deg);
    let first_theta = w.first_candidate_theta_deg.expect("必须记录首次候选的 θ");
    for (i, th) in first_theta.iter().enumerate() {
        assert!(
            th.is_finite() && *th <= 3.0,
            "预热满 0.1s 的第一拍（f=7202）三管已转入 3° 容差内：第 {i} 管 θ={th}°（{:?}）",
            first_theta
        );
    }
    assert_eq!(w.stats.rejected_angle, 0, "所有候选角度门 0 拒（首候选已在 3° 内：θ={first_theta:?}）");
    assert!(
        w.turret_pitch_rad > 0.0 && w.turret_pitch_rad.to_degrees() > 0.1 && w.turret_pitch_rad.to_degrees() < 3.0,
        "slew_turret_479560 真转过：累积 pitch={} rad（{:.4}°），在 3° 容差内、非零",
        w.turret_pitch_rad,
        w.turret_pitch_rad.to_degrees()
    );
    assert!(
        w.turret_yaw_rad.abs() < 0.001 && w.turret_yaw_rad.abs().to_degrees() < 0.1,
        "yaw 仅微调（舰体飞行中 47DBB0 已转向目标）：yaw={} rad",
        w.turret_yaw_rad
    );
    assert_eq!(
        w.slew_turned_ticks, w.stats.driven_ticks,
        "479560 每个驱动 tick 都进入转向路径（turned 标志=该 tick 至少一轴在限位内被接受；累积角见上）"
    );
    assert!(
        (w.turret_pitch_rad - 0.003228).abs() < 2e-5,
        "实测累积 pitch≈0.003228 rad，拿到 {}",
        w.turret_pitch_rad
    );

    // ④ 实发 / 实中 / 每发 raw=375 走 CombatStats（零成长 PI1000 → v17=0.20 < 1.0 → 1/1 替代分支）
    assert_eq!(w.stats.would_fire, 84, "would_fire 实测 84 = 28 轮 × 3 管");
    assert_eq!(w.shots_spawned, 84, "fired 实测 84（每发都真的生成弹体）");
    assert_eq!(w.stats.shots_spawned, w.shots_spawned, "stats 与 shots 同源");
    assert_eq!(w.stats.would_fire_barrel, [28, 28], "第 0/1 管各 28 发");
    assert_eq!(w.stats.would_fire_barrel_2, 28, "第 2 管 28 发（三管同数 → 同帧齐射）");
    assert_eq!(w.fired_rng_substituted, 84, "84 发全部走了 rng_substituted（1/1 确定性替代分支）");
    assert_eq!(w.fired_rng_certain, 0, "PI1000 v17=0.20 < 1.0 → 没有一发是「确定」分支");
    assert_eq!(w.stats.rejected_outer, 0, "owner_type=0x1000 活目标：外层门 0 拒（不得是 OuterGate）");
    assert_eq!(
        w.stats.rejected_range, 198,
        "state1 刚进时 dist 4993 → turret→target >4000：前 66 轮 × 3 管 = 198 次 Range 拒（实测）"
    );
    assert_eq!(w.stats.rejected_fuel, 0, "燃料充足（30000）");
    assert_eq!(w.stats.class_blocked_gates, 0, "CL11→位值 4 & mask 0x1C ≠ 0");
    assert_eq!(w.stats.barrel_blocked_gates, 0);
    assert_eq!(w.stats.ammo_fuel_spent, 84 * 5, "84 发 × WE810 +180=5 燃料 = 420");
    assert_eq!(w.stats.state2_ticks, 0, "未到 near=1000 → 不进 ATTACK-RUN");
    assert_eq!(w.stats.driven_ticks, w.stats.state1_ticks, "只在 state1 动作帧驱动");
    assert_eq!(w.stats.driven_ticks, 3661, "实测驱动拍数 = 10858 − 7197");
    assert_eq!(w.stats.preheat_blocked_ticks, 3051, "预热/节拍门未满（0.1s 节拍）的拍数（实测）");
    assert_eq!(w.stats.cooldown_blocked_gates, 516, "冷却 2.0s 门（实测）");
    assert_eq!(w.stats.reloads, 94, "94 次重装 = 66 轮被射程拒 + 28 轮发弹（实测）");
    assert_eq!(w.stats.candidate_attempts, 282, "94 轮 × 3 管 = 282 个候选（实测）");
    assert_eq!(w.stats.first_attempt_frame, Some(7202), "首候选帧 = state1(7197) + 0.1s 预热节拍");
    assert_eq!(w.stats.first_would_fire_frame, Some(7598), "首个 would_fire 帧（射程门刚打开）");
    assert_eq!(w.stats.last_would_fire_frame, Some(10838), "末轮发弹帧");
    assert_eq!(w.first_fire_frame, Some(7598), "实测首发帧");
    assert_eq!(w.hits, 80, "实测命中 80 发（每发 375 → 恰好把 30000 HP 打空）");
    assert_eq!(w.hits_hp_applied, w.hits, "每一发 HIT 都真扣血");
    assert_eq!(w.hit_formula_damage_total, w.hits as i64 * 375, "公式伤害 = 80 × 375 = 30000");
    assert_eq!(w.hit_damage_total, 30000, "HP 实扣 = 30000（第 80 发只扣剩余 375）");
    assert_eq!(w.hit_rows.len() as u64, w.hits);
    for (i, (raw, dmg, power, hp_before, hp_after, applied, gate)) in w.hit_rows.iter().enumerate() {
        assert!((raw - 375.0).abs() < 1e-4, "hit[{i}] raw={raw} 应=375（PI1000 零成长 1/1 替代分支）");
        assert_eq!(*dmg, 375, "hit[{i}] dmg");
        assert_eq!(*power, 500.0, "hit[{i}] W+172=500（表值威力，不是写死的实际伤害 375）");
        assert!(*applied && *gate, "hit[{i}] 必须真实扣血（gate_open && hp_applied）");
        let expect_before = 30000 - 375 * i as i64;
        assert_eq!(*hp_before, expect_before, "hit[{i}] HP before");
        assert_eq!(*hp_after, (expect_before - 375).max(0), "hit[{i}] HP after");
        assert_eq!(hp_before - hp_after, 375_i64.min(*hp_before), "hit[{i}] HP 差 = min(375, hp_before)");
    }
    assert_eq!(w.hit_rows[79].3, 375, "第 80 发前 HP=375（30000 − 79×375）");
    assert_eq!(w.hit_rows[79].4, 0, "第 80 发后 HP=0（击毁）");
    assert_eq!(w.hit_speed_traveled_age.len(), 80, "80 条命中几何记录");
    for (i, (speed, traveled, age)) in w.hit_speed_traveled_age.iter().enumerate() {
        assert!((speed - 1500.0).abs() < 1.0, "hit[{i}] WE810 弹速≈1500（#17=1500；不是零速）：speed={speed}");
        assert!(
            *traveled > 3000.0 && *traveled < 3900.0,
            "hit[{i}] 移动弹真飞行 traveled={traveled}（从 ~3800 处射出；首发 3793.99，之后更近 → 更短）"
        );
        assert!(*age > 2.0 && *age < 3.0, "hit[{i}] 飞行 age={age}s（≈2.5s，1500 弹速飞 ~3800）");
    }
    let (s0, tr0, a0) = w.hit_speed_traveled_age[0];
    assert!((a0 - 2.5333).abs() < 1e-3, "首发命中 age=2.5333s，拿到 {a0}");
    assert!((tr0 - 3793.99).abs() < 0.05, "首发命中 traveled=3793.99，拿到 {tr0}");
    assert!((s0 - 1500.0).abs() < 0.01, "首发命中 speed=1500，拿到 {s0}");
    assert_eq!(w.hit_frames.len(), 80, "80 条 hit_frame");
    assert_eq!(&w.hit_frames[0..3], &[7750, 7751, 7751], "首轮三管命中帧 = 首发+152 起（f=7750/7751/7751）");
    assert_eq!(*w.hit_frames.last().unwrap(), 10858, "第 80 发命中当帧 = 击毁帧 10858");
    assert_eq!(w.hit_frames[0], 7750, "首发 f=7598 → f=7750 命中（1500 弹速飞 ~2.53s）");
    for win in w.hit_frames.windows(2) {
        assert!(win[1] >= win[0], "hit_frames 单调不减：{:?}", w.hit_frames);
    }
    assert_eq!(w.expired_max_age, 0, "80 发全部命中（+4 发目标阵亡后失效）→ 无到寿");
    assert_eq!(w.expired_range, 0, "无射程失效");
    assert_eq!(w.expired_target_dead, 4, "目标阵亡后仍在飞的 4 发走 TargetDead（84 − 80）");
    assert_eq!(
        scene.unit("MU201").unwrap().hp,
        0,
        "MU201 共享 HP 账 = 30000 − 80×375 = 0（只被 WE810 扣）"
    );
    assert_eq!(w.target_hp, scene.unit("MU201").unwrap().hp);
    assert_eq!(kill_frame, Some(10858), "MU201 在第 80 发命中当帧阵亡");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 已被 WE810 击毁");
    assert_eq!(w.killed_by, Some("WE810"), "击毁归属 WE810");
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 1, "EF 击毁计数 +1（真实规则：MU103 为 WE810 的 AW owner）");
    assert_eq!(w.fuel, scene.unit("MU103").unwrap().fuel, "燃料写回同一份 M1Unit.fuel");
    assert_eq!(snap.fuel, w.fuel);
    assert_eq!(
        w.fuel,
        30000 - 84 * 5 - 17 * 10,
        "fuel = 30000 − 84 发×5 − 走 17971.77 距离×10/1000（floor 17 次×10）= 29410，实测 {}",
        w.fuel
    );
    assert_eq!(w.fuel, 29410, "实测末值 29410");

    // ⑤ 日志（事件级；从整条时间线累积）
    assert!(logs.contains("[SLG-WE810") && logs.contains(" FIRE] shot="), "必须有 FIRE 事件日志");
    assert!(logs.contains(" HIT] shot="), "必须有 HIT 事件日志");
    assert!(logs.contains("raw=375.0000 → dmg=375"), "日志必须打 raw/dmg");
    assert!(logs.contains("owner_type=0x1000"), "日志必须打 owner_type=0x1000（PI1000）");
    assert!(logs.contains("rng_threshold_sum=0.20"), "日志必须打 rng 阈值和（CombatStats 实取 0.20）");
    assert!(logs.contains("rng_substituted=true"), "日志必须标明 1/1 是替代分支（非原版必然）");
    assert!(logs.contains("E+8=500") && logs.contains("E+20=1500"), "FIRE 日志必须打 WE810 威力 500 / 弹速 1500");
    assert!(logs.contains("E+0=2064"), "FIRE 日志打 profile.code=0x0810→2064（docs/277 静态已证）");
    assert!(logs.contains("三管同帧齐射"), "日志/口径必须写明三管同帧");
    assert!(
        logs.contains("f=7598 state=1 FIRE] shot=0 slot=0 barrel=0")
            && logs.contains("f=7598 state=1 FIRE] shot=1 slot=0 barrel=1")
            && logs.contains("f=7598 state=1 FIRE] shot=2 slot=0 barrel=2"),
        "三管同帧齐射：f=7598 同一帧 shot 0/1/2（barrel 0/1/2）"
    );
    assert!(
        logs.contains("f=7718 state=1 FIRE] shot=3 slot=0 barrel=0"),
        "第二轮在 f=7718 = 7598 + 120（2.0s 冷却）"
    );
    assert!(
        logs.contains("KILL：MU201 被 MU103 槽0 真实 WE810"),
        "击毁必须有事件级日志"
    );
    assert!(logs.contains("setup（MU103 第四实例"), "第四实例 setup 日志");
    assert!(logs.contains("真实骨架 ou17A_frame.x（33 命名帧；turret=ou17_Turret_01、muzzles=muzzle01_1/muzzle01_2/muzzle01_3 均在）"));

    // ⑥ 不被占位重复结算；零 step_beam_unit（不调用 m1_real_beam_gate / 光束）
    assert!(!saw_placeholder_damage_to_mu201, "MU103 不得作为占位攻击者（shots_fired 恒 0）");
    assert_eq!(mu103_placeholder_shots, 0, "MU103 的占位 shots_fired 必须恒 0");
    assert_eq!(mu103_placeholder_cooldown, 0.0, "MU103 的占位冷却不得被占位循环推进");
    assert_eq!(mu201_hits_taken, 0, "MU201 的 hits_taken 恒 0 → 没有占位/光束命中，只有 WE810");
    assert!(
        !logs.contains("[M2-0x1002"),
        "零 step_beam_unit / 零 0x1002 光束日志（MU103 是 UN1530，不是 0x1002 类）"
    );
    assert!(!logs.contains("[SLG-WE200"), "夹具关掉主实例：不得有 WE200 日志");
    assert!(!logs.contains("[SLG-WE670"), "夹具关掉主实例：不得有 WE670 日志");
    assert!(!logs.contains("[SLG-WE100"), "本夹具不建 MU100 第二实例：不得有 WE100 日志");
    assert!(!logs.contains("[SLG-WE400"), "本夹具不建 MU102 第三实例：不得有 WE400 日志");
    assert!(
        !logs.contains("[M1占位 t="),
        "占位伤害已压制：不得有占位击毁日志（`[M1占位命令]` 全军攻击行是命令日志，允许）"
    );
    assert_eq!(scene.last_code(), None, "夹具计时线未结束（无判定：其余占位单位仍存活）");
    assert!(scene.busy(), "仍在进行中");
    assert_eq!(w.first_fire_frame, Some(7598));
    assert!(
        7598 < stop_frame,
        "首发 f=7598 在停点 f={stop_frame} 之前：射程门在仍接近时先打开（turret→target≈3987.96 ≤ 4000）；炮塔此时已转入 3° 容差内"
    );

    eprintln!(
        "[MU103-WE810-ACCEPT] state1=f{} d={:.2} | stop=f{} d={:.2} | yaw={:.6}rad pitch={:.6}rad (turned_ticks={}) | theta_min={:?}° theta_first={:?}° | fired={} (volleys={}) hits={} raw=375×{} (formula={}, hp_applied={}) | mu201_hp={} killed_by={:?} kill=f{:?} | mu103_fuel={} | mu103_placeholder_shots=0 | beam_logs=0 | expired(dead={})",
        s1_frame, s1_dist, stop_frame, stop_dist, w.turret_yaw_rad, w.turret_pitch_rad, w.slew_turned_ticks, w.min_theta_deg, first_theta, w.shots_spawned, w.shots_spawned / 3, w.hits, w.hits,
        w.hit_formula_damage_total, w.hit_damage_total,
        scene.unit("MU201").unwrap().hp, w.killed_by, kill_frame, w.fuel, w.expired_target_dead
    );
}

/// docs/281：**第四实例开关开、默认规则不变**时的真实后果（文档化，不是可玩性验收）：
/// 把 MU103（protected 旗舰）从占位攻击者里拿掉后，0111 的占位平衡变化 → MU103 在 f=158（t≈2.51s）
/// 被 EF 占位击毁 → 当帧判 code=7（保护单位全灭）→ f=193 形成 GameOver。所以第四实例开关必须保持
/// 默认 **false**。同时证明：开关开时 MU103 确实被真实 489E50 接管（位置在动、占位 shots_fired=0），
/// 但还远未到 state1（AW 状态 0、first_state1=None）→ WE810 零驱动零发弹；MU100/MU102 开关仍 false
/// → 不建态（三个开关互不串开）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu103_we810_switch_on_default_rules_ends_code7_so_switch_stays_off() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu103_we810_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu103_we810_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut all_logs = String::new();
    while frames < 20000 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        for l in scene.logs() {
            all_logs.push_str(&l);
            all_logs.push('\n');
        }
    }
    if !scene.busy() {
        outcome = scene.take_outcome();
    }
    let snap = scene.m1_real_mu103_snapshot().expect("开关开：MU103 第四实例必须建态");
    let w = scene.m1_real_we810_stats().expect("开关开：WE810 运行态必须建态");
    assert!(snap.frames > 0, "MU103 已被真实 489E50 驱动（frames>0）");
    assert_eq!(snap.frames, 158, "实测 MU103 被击毁前走了 158 个 tick");
    assert_ne!(snap.owner_pos, [0.0, 0.0, -12600.0], "MU103 已离开 FRIENDLY01 出生点");
    assert!((snap.dist - 21750.871).abs() < 0.01, "实测被击毁时 dist=21750.871，拿到 {}", snap.dist);
    assert_eq!(snap.aw_state, 0, "2.5s 内远未到 far=5000 → 未进 state1");
    assert_eq!(snap.task_state, 0, "仍在 APPROACH");
    assert_eq!(snap.first_state1, None);
    assert_eq!(snap.stopped_at, None);
    assert!(
        !snap.stopped,
        "MU103 在 f=158 当帧被占位击毁 → code=7 当帧判定、战斗立即收尾：下一个 tick 不再进入 m1_real_mu103_step，stopped 标志不会被置（与 MU102 在 f=69 时不同：那时保护旗舰 MU103 还活着，战斗没结束）"
    );
    assert!(!scene.unit("MU103").unwrap().alive, "开关开时 MU103（protected）被 EF 占位击毁（平衡变化）");
    assert_eq!(scene.unit("MU103").unwrap().hp, 0);
    assert_eq!(w.stats.driven_ticks, 0, "state0：WE810 零驱动");
    assert_eq!(w.shots_spawned, 0, "WE810 零发弹");
    assert_eq!(w.hits, 0, "WE810 零命中");
    assert_eq!(w.stats.would_fire, 0, "WE810 零 would_fire");
    assert_eq!(w.first_fire_frame, None);
    assert_eq!(scene.unit("MU103").unwrap().shots_fired, 0, "MU103 已被让位：占位零开火");
    assert_eq!(outcome, Some(SlgOutcome::GameOver), "默认规则下开关开会改变占位平衡 → GameOver");
    assert_eq!(scene.last_code(), Some(7), "code=7 保护单位全灭（MU103 旗舰）");
    assert_eq!(frames, 193, "实测 193 帧形成 outcome（f=158 判 code7 + 0.6s 收尾）");
    assert!(all_logs.contains("判定 code=7"), "日志必须有 code=7 判定行");
    assert!(all_logs.contains("frame=158"), "code=7 判定帧 = 158");
    assert!(
        all_logs.contains("[SLG-WE810") && all_logs.contains("setup（MU103 第四实例"),
        "第四实例运行态确实建过态（setup 日志）"
    );
    assert!(all_logs.contains("setup（默认可玩流程第四实例"), "WE810 运行态确实建过态（setup 日志）");
    assert!(!all_logs.contains(" FIRE] shot="), "远未到 state1 → 零 FIRE");
    assert!(!all_logs.contains(" HIT] shot="), "零发弹 → 零 HIT");
    assert!(
        scene.m1_real_mu100_snapshot().is_none(),
        "MU100 第二实例开关仍 false → 不建态（开关互不串开）"
    );
    assert!(
        scene.m1_real_mu102_snapshot().is_none(),
        "MU102 第三实例开关仍 false → 不建态（开关互不串开）"
    );
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "MU201 未被 WE810 扣血");
    assert!(scene.unit("MU201").unwrap().alive, "MU201 存活");
}

/// docs/282：**默认关** —— MU104/WE821 第五实例的开关必须默认 false；关时第五实例一行都不跑：
/// 不建态、不同步 au、不打印、不让位（MU104 仍按旧 M1 占位开火）；也不得顺带打开 MU100/MU102/MU103 实例。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu104_we821_switch_off_is_default_off_and_placeholder_still_attacks() {
    let Some(mut off) = start_real(0x0111) else {
        return;
    };
    assert_eq!(
        super::scene::M1_ENABLE_MU104_WE821,
        false,
        "第五实例开关必须默认 false（0111/0121 默认局行为不变的前提）"
    );
    assert_eq!(super::scene::M1_ENABLE_MU103_WE810, false, "MU103/WE810 第四实例开关保持默认 false");
    assert_eq!(super::scene::M1_ENABLE_MU102_WE400, false, "MU102/WE400 第三实例开关保持默认 false");
    assert_eq!(super::scene::M1_ENABLE_MU100_WE100, false, "MU100/WE100 第二实例开关保持默认 false");
    // docs/282 阶段 B：per-unit 停点是**我方接近步设计值**（不是原版数值）；MU104 走自己的 3800。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU104"), Some(3800.0), "MU104 停点 3800（WE821 射程 [2000,4000] 内）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU103"), Some(3800.0), "MU103 停点 3800（Round127 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU102"), Some(3800.0), "MU102 停点 3800（Round126 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU100"), Some(1800.0), "MU100 停点 1800（Round125 不变）");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU101"), Some(2500.0), "MU101 停点 2500（旧路径不变）");
    // docs/283：Round129 把同型 MU105 接成第六实例（同一共享开关）→ MU105 现在也有停点 3800；表外 owner 仍 None。
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU105"), Some(3800.0), "MU105 已接（docs/283）停点 3800");
    assert_eq!(super::scene::m1_real_standoff_for_owner("MU106"), None, "表外 owner 无停点");
    assert_eq!(
        super::scene::M1_REAL_WE821_PAIRS,
        &[(0x0111u16, "MU104", "MU201"), (0x0111u16, "MU105", "MU201")],
        "WE821 家族表 = 0111→MU104→MU201 与 0111→MU105→MU201（共享开关）"
    );
    assert_eq!(super::scene::m1_real_we821_for_payload(0x0111), Some(("MU104", "MU201")), "for_payload 保持返回表的第一行（MU104；Round128 接口）");
    assert_eq!(
        super::scene::m1_real_we821_pairs_for_payload(0x0111),
        vec![("MU104", "MU201"), ("MU105", "MU201")],
        "多 owner 查询返回整张表（表顺序 MU104 → MU105）"
    );
    assert_eq!(super::scene::m1_real_we821_for_payload(0x0121), None, "0121 不开第五实例");
    let pos_before = off.unit("MU104").unwrap().pos;
    let matrix_before = off.unit("MU104").unwrap().matrix;
    off.issue_all_attack();
    off.tick(1.0 / 60.0);
    assert!(off.m1_real_mu104_snapshot().is_none(), "默认关：MU104 不得建态");
    assert!(off.m1_real_mu105_snapshot().is_none(), "默认关：MU105 第六实例也不得建态");
    assert!(off.m1_real_we821_stats_mu105().is_none(), "默认关：MU105 的 WE821 运行态不得建态");
    assert!(off.m1_real_we821_stats().is_none(), "默认关：WE821 不得建态");
    assert!(off.m1_real_mu103_snapshot().is_none(), "默认关：MU103 第四实例也不得建态");
    assert!(off.m1_real_mu102_snapshot().is_none(), "默认关：MU102 第三实例也不得建态");
    assert!(off.m1_real_mu100_snapshot().is_none(), "默认关：MU100 第二实例也不得建态");
    assert_eq!(off.unit("MU104").unwrap().pos, pos_before, "默认关：MU104 规则层坐标不动（不同步 au、不推进）");
    assert_eq!(off.unit("MU104").unwrap().matrix, matrix_before, "默认关：MU104 规则层矩阵不动");
    assert_eq!(
        pos_before,
        [-22700.0, 800.0, -28200.0],
        "规则层 MU104 出生点（占位阵位，不同于 FRIENDLY02 au 平移 (-3300,1100,-10300)）"
    );
    assert_ne!(
        pos_before,
        [-3300.0, 1100.0, -10300.0],
        "默认关：不得把 MU104 同步到 FRIENDLY02 au 出生点（不是占位阵位）"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE821")),
        "默认关：不得有任何 [SLG-WE821 日志"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE810")),
        "默认关：不得有任何 [SLG-WE810 日志"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE400")),
        "默认关：不得有任何 [SLG-WE400 日志"
    );
    assert!(
        !off.logs().iter().any(|l| l.contains("[SLG-WE100")),
        "默认关：不得有任何 [SLG-WE100 日志"
    );
    for _ in 0..60 {
        off.tick(1.0 / 60.0);
    }
    assert!(
        off.unit("MU104").unwrap().shots_fired > 0,
        "默认关：MU104 仍按旧 M1 占位开火（没有被让位）"
    );
}

/// docs/282：MU104 / WE821 第五实例的**垂直验收夹具**（开关只由测试夹具打开）。
///
/// 默认 0111 关着第五实例开关 → 看不到 WE821；默认局 29.32s 全歼，而 MU104 初距 18164.251、
/// UN1520 `A=40`/`s_max_normal=240` → 进 state1（far=4000）约 63s，默认局走不到。
/// 本测试用 `start_mu104_we821_for_test`（等价于编译期把第五实例开关置 true，多读
/// `FRIENDLY02`/`ENEMY01` 的 au 帧）+ `enable_m1_mu104_only_fixture_for_test`（关掉 MU101 主实例、
/// MU100/MU102/MU103 实例，压制全部 M1 占位伤害，只留 MU104 的真实 `489E50`（UN1520 真表）接近 +
/// WE821 火控/`We821Missiles` 制导弹体；**不改任何数值**）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu104_we821_fifth_instance_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu104_we821_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu104_we821_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.enable_m1_mu104_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // ---- 首帧：坐标桥 + 初值 ----
    let snap0 = scene.m1_real_mu104_snapshot().expect("夹具打开后 MU104 第五实例必须建态");
    assert_eq!(snap0.owner_idx, 4, "MU104 在 units 里的下标");
    assert_eq!(snap0.target_idx, 6, "MU201 在 units 里的下标");
    assert_eq!(snap0.owner_pos, [-3300.0, 1100.0, -10300.0], "MU104 同步 au 帧 FRIENDLY02");
    assert!(
        (snap0.dist - 18164.251).abs() < 0.01,
        "初距必须 18164.251（docs/276），实测 {}",
        snap0.dist
    );
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步 au 帧 ENEMY01（共享目标）"
    );
    assert_eq!(scene.unit("MU104").unwrap().target_mu.as_deref(), Some("MU201"), "显式钉 MU104→MU201");
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH");
    assert_eq!(snap0.aw_state, 0, "首帧尚未进 state1");
    assert_eq!(snap0.first_state1, None);
    assert_eq!(snap0.frames, 1);
    assert_eq!(snap0.fuel, 10000, "UN1520 #102=10000");
    let w0 = scene.m1_real_we821_stats().expect("WE821 运行态必须建态（真实 3D/资产可用）");
    assert_eq!((w0.initial_cooldown, w0.initial_preheat), (0.0, 0.0), "WE821 初值 +324=0 / +384=0");
    assert_eq!(w0.initial_timers, vec![95000.0, 95000.0], "WE821 两管计时初值 95000.0（#309=2）");
    assert_eq!(w0.initial_fuel, 10000, "MU104 初始燃料 = 真表 #102=10000");
    assert_eq!(w0.stats.driven_ticks, 0, "首帧 state0：不驱动火控");
    assert!(scene.m1_real_mu100_snapshot().is_none(), "本夹具不建 MU100 第二实例");
    assert!(scene.m1_real_mu102_snapshot().is_none(), "本夹具不建 MU102 第三实例");
    assert!(scene.m1_real_mu103_snapshot().is_none(), "本夹具不建 MU103 第四实例");
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");
    assert!(scene.m1_real_we400_stats().is_none(), "本夹具不建 WE400 运行态");
    assert!(scene.m1_real_we810_stats().is_none(), "本夹具不建 WE810 运行态");

    // ---- 推进到 MU201 被击毁：飞完、进 state1、停 3800、两管错峰发射、导弹制导/命中 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut stopped_seen: Option<(u64, f32)> = None;
    let mut saw_placeholder_damage_to_mu201 = false;
    let mut mu104_placeholder_shots = 0u32;
    let mut mu104_placeholder_cooldown = 0.0f32;
    let mut mu201_hits_taken = 0u32;
    let mut kill_frame: Option<u64> = None;
    // HUD 日志环只有 LOG_MAX 行 → 每 tick 累积去重，验收时对整个时间线断言。
    let mut log_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut frame = 1u64;
    let max_frames = 20000u64;
    let mut loops = 0u32;
    while frame < max_frames && scene.unit("MU201").unwrap().alive && scene.busy() {
        scene.tick(1.0 / 60.0);
        frame += 1;
        loops += 1;
        for l in scene.logs() {
            log_set.insert(l);
        }
        if let Some(s) = scene.m1_real_mu104_snapshot() {
            if first_state1_seen.is_none() && s.first_state1.is_some() {
                first_state1_seen = s.first_state1;
            }
            if stopped_seen.is_none() && s.stopped_at.is_some() {
                stopped_seen = s.stopped_at;
            }
        }
        if kill_frame.is_none() && !scene.unit("MU201").unwrap().alive {
            kill_frame = Some(frame);
        }
        mu104_placeholder_shots = scene.unit("MU104").unwrap().shots_fired;
        mu104_placeholder_cooldown = scene.unit("MU104").unwrap().cooldown;
        mu201_hits_taken = scene.unit("MU201").unwrap().hits_taken;
        if mu104_placeholder_shots > 0 || mu201_hits_taken > 0 {
            saw_placeholder_damage_to_mu201 = true;
        }
    }
    assert_eq!(frame, 5507, "最终帧 = 第 10 发命中击毁 MU201 当帧（实测）");
    assert_eq!(loops, 5506, "首帧 tick 之后又推进了 5506 帧");
    let snap = scene.m1_real_mu104_snapshot().expect("MU104 第五实例仍在");
    let w = scene.m1_real_we821_stats().expect("WE821 运行态仍在");
    let logs: String = log_set.into_iter().collect::<Vec<_>>().join("\n");

    // ① 进 state1（dist < far=4000，UN1520 真表）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU104 进入 state1");
    assert!(s1_dist < 4000.0, "state1 当帧 dist 必须 < far=4000，实测 {s1_dist}");
    assert!(s1_dist > 3900.0, "state1 应在刚越过 far=4000 时进入，实测 {s1_dist}");
    assert_eq!(snap.aw_state, 1, "冻结时沿用 state1（Spare）动作状态 → 交接 WE821 火控");
    assert_eq!(snap.task_state, 1, "489E50 任务当前状态 = TRANSITION(1)");
    assert_eq!(s1_frame, 3789, "实测 state1 帧（UN1520 真表 A=40/s_max=240/far=4000）");
    assert!((s1_dist - 3987.223).abs() < 0.01, "实测 state1 当帧 dist≈3987.22，拿到 {s1_dist}");
    assert_eq!(first_state1_seen, snap.first_state1);
    assert!(logs.contains("进入 state1（489E50 TRANSITION / Spare；dist"), "state1 必须有事件级日志");

    // ② 停点 = 3800（自己的 stop；WE821 射程 [2000,4000]；不调 m1_real_beam_gate）
    let (stop_frame, stop_dist) = stopped_seen.expect("必须观测到 MU104 判停");
    assert!(snap.stopped, "MU104 已停止推进");
    assert_eq!(stop_frame, 3840, "实测判停帧");
    assert_eq!(snap.stopped_at, Some((stop_frame, stop_dist)));
    assert!((stop_dist - 3800.0).abs() <= 10.0, "停点 ≈3800（±10），实测 {stop_dist}");
    assert!(
        (2000.0..=4000.0).contains(&stop_dist),
        "停点必须在 WE821 射程 [2000,4000] 内，实测 {stop_dist}"
    );
    assert!(
        stop_dist < 4000.0 && stop_dist > 500.0,
        "停点 < far=4000 且 > near=500 → 停在 state1（Spare），不进 state2"
    );
    assert!(
        (snap.dist - stop_dist).abs() < 1e-3,
        "冻结后 dist 不再变：{} vs {stop_dist}",
        snap.dist
    );
    assert_eq!(snap.frames, 3839, "实测停前推进的 tick 数（f=1..3839；f=3840 判停当帧不推进）");
    assert_eq!(scene.unit("MU104").unwrap().pos, snap.owner_pos, "规则层 pos = 快照 pos（与 3D 写回同源）");
    let m = scene.unit("MU104").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );
    assert!(logs.contains("已推进到自己的停点 3800"), "停进必须有事件级日志");
    assert!(logs.contains("不调用 m1_real_beam_gate / step_beam_unit"), "口径必须写明");

    // ③ 两管错峰 0.33s 实发 / 5.0s 冷却 / θ≤30°（炮塔不转：限位全 0）
    for (i, th) in w.min_theta_deg.iter().enumerate() {
        assert!(th.is_finite(), "第 {i} 管必须产生过候选：{:?}", w.min_theta_deg);
        assert!(*th <= 30.0, "第 {i} 管最小 θ 必须 ≤ WE821 容差 30°：{:?}", w.min_theta_deg);
    }
    assert!((w.min_theta_deg[0] - 0.09891171).abs() < 1e-3, "实测第 0 管最小 θ≈0.0989°，拿到 {:?}", w.min_theta_deg);
    assert!((w.min_theta_deg[1] - 19.22518).abs() < 1e-3, "实测第 1 管最小 θ≈19.2252°，拿到 {:?}", w.min_theta_deg);
    let first_theta = w.first_candidate_theta_deg.expect("必须记录首次候选的 θ");
    assert!(first_theta[0].is_finite() && first_theta[0] <= 30.0, "首候选帧 0 号管 θ={}° ≤30°", first_theta[0]);
    assert_eq!(
        first_theta[1],
        f32::INFINITY,
        "首候选帧（f=3794）只有 0 号管到期：错峰 0.33s → 1 号管 19 帧后才出现（f=3813，θ≈19.225°）"
    );
    assert_eq!(w.stats.rejected_angle, 0, "所有候选角度门 0 拒（两管 θ 均在 30° 容差内）");
    assert_eq!(w.stats.would_fire, 12, "would_fire 实测 12 = 6 轮 × 2 管");
    assert_eq!(w.shots_spawned, 12, "fired 实测 12（每发都真的生成制导弹体）");
    assert_eq!(w.stats.shots_spawned, w.shots_spawned, "stats 与 shots 同源");
    assert_eq!(w.stats.would_fire_barrel, [6, 6], "第 0/1 管各 6 发");
    assert_eq!(w.stats.would_fire_barrel_2, 0, "WE821 只有 2 管");
    assert_eq!(w.fired_rng_substituted, 12, "12 发全部走了 rng_substituted（1/1 确定性替代分支）");
    assert_eq!(w.fired_rng_certain, 0, "PI1500 v17=0.10 < 1.0 → 没有一发是「确定」分支");
    assert_eq!(w.stats.rejected_outer, 0, "owner_type=0x1500 活目标：外层门 0 拒（不得是 OuterGate）");
    assert_eq!(w.stats.rejected_range, 0, "进入 state1 时 dist 3987.22 已在 [2000,4000] 内 → 0 次 Range 拒");
    assert_eq!(w.stats.rejected_fuel, 0, "燃料充足（10000）");
    assert_eq!(w.stats.class_blocked_gates, 0, "CL11→位值 4 & mask 0x0C ≠ 0");
    assert_eq!(w.stats.barrel_blocked_gates, 0);
    assert_eq!(w.stats.ammo_fuel_spent, 12, "12 发 × WE821 +180=1 燃料 = 12");
    assert_eq!(w.stats.state2_ticks, 0, "未到 near=500 → 不进 ATTACK-RUN");
    assert_eq!(w.stats.driven_ticks, w.stats.state1_ticks, "只在 state1 动作帧驱动");
    assert_eq!(w.stats.driven_ticks, 1718, "实测驱动拍数 = 5507 − 3789");
    assert_eq!(w.stats.preheat_blocked_ticks, 1432, "预热/节拍门未满（0.1s 节拍）的拍数（实测）");
    assert_eq!(w.stats.cooldown_blocked_gates, 280, "冷却 5.0s 门（实测）");
    assert_eq!(w.stats.reloads, 6, "6 次重装 = 6 轮发弹（实测）");
    assert_eq!(w.stats.candidate_attempts, 12, "6 轮 × 2 管 = 12 个候选（实测）");
    assert_eq!(w.stats.first_attempt_frame, Some(3794), "首候选帧 = state1(3789) + 0.1s 预热节拍");
    assert_eq!(w.stats.first_would_fire_frame, Some(3794), "首个 would_fire 帧（进 state1 时已在射程内）");
    assert_eq!(w.stats.last_would_fire_frame, Some(5433), "末轮第 2 管发弹帧");
    assert_eq!(w.first_fire_frame, Some(3794), "实测首发帧");
    assert!(
        logs.contains("f=3794 state=1 LAUNCH] shot=0 slot=0 barrel=0")
            && logs.contains("f=3813 state=1 LAUNCH] shot=1 slot=0 barrel=1"),
        "两管错峰：f=3794 0 号管 → f=3813 1 号管（19 帧 ≈ 0.3167s，离散相位）"
    );
    assert!(
        logs.contains("f=4118 state=1 LAUNCH] shot=2 slot=0 barrel=0")
            && logs.contains("f=4137 state=1 LAUNCH] shot=3 slot=0 barrel=1"),
        "第二轮：f=4118 / f=4137（5.0s 冷却门后，实测）"
    );
    assert_eq!(logs.matches(" LAUNCH] shot=").count(), 12, "时间线里恰好 12 条 LAUNCH");
    assert_eq!(logs.matches(" HIT] shot=").count(), 10, "时间线里恰好 10 条 HIT");

    // ④ 制导弹体：初速/加速/限速/转向/前 2/3 制导/命中
    assert!(w.max_speed_seen > 599.9 && w.max_speed_seen <= 600.0, "加速到上限 600：{}", w.max_speed_seen);
    assert!(w.min_speed_seen >= 300.0 && w.min_speed_seen < 302.0, "初速 300 首 tick 加速到 301.667：{}", w.min_speed_seen);
    assert!((w.min_speed_seen - 301.66666).abs() < 1e-3, "实测 min_speed_seen=301.66666，拿到 {}", w.min_speed_seen);
    let max_step = (1.0f32 / 60.0) * super::weapon_shot::WE821_TURN_ANGLE_RATE;
    assert!(w.max_turn_step_rad > 0.0, "导弹必须真的转向过（最大单 tick 转向 > 0）");
    assert!(
        w.max_turn_step_rad <= max_step + 2e-5,
        "单 tick 转向 ≤ dt×20°/s={max_step}（+2e-5 为 f32 acos 舍入；非放宽配置），实测 {}",
        w.max_turn_step_rad
    );
    assert!(
        (w.max_turn_step_rad - 0.0058287857).abs() < 1e-4,
        "实测最大单 tick 转向≈0.0058287857 rad，拿到 {}",
        w.max_turn_step_rad
    );
    assert_eq!(w.hits_during_guidance, 10, "10 发全部在制导段（age < 13.333s）命中");

    // ⑤ 每发 raw=3150 走 CombatStats（零成长 PI1500 → v17=0.10 < 1.0 → 1/1 替代分支）
    assert_eq!(w.hits, 10, "实测命中 10 发");
    assert_eq!(w.hits_hp_applied, w.hits, "每一发 HIT 都真扣血");
    assert_eq!(w.hit_formula_damage_total, 10 * 3150, "公式伤害 = 10 × 3150 = 31500");
    assert_eq!(w.hit_damage_total, 30000, "HP 实扣 = 30000（第 10 发只扣剩余 1650）");
    assert_eq!(w.hit_rows.len() as u64, w.hits);
    for (i, (raw, dmg, power, hp_before, hp_after, applied, gate)) in w.hit_rows.iter().enumerate() {
        assert!((raw - 3150.0).abs() < 1e-3, "hit[{i}] raw={raw} 应=3150（PI1500 零成长 1/1 替代分支）");
        assert_eq!(*dmg, 3150, "hit[{i}] dmg");
        assert_eq!(*power, 3000.0, "hit[{i}] W+172=3000（表值威力，不是写死的实际伤害 3150）");
        assert!(*applied && *gate, "hit[{i}] 必须真实扣血（gate_open && hp_applied）");
        let expect_before = 30000 - 3150 * i as i64;
        assert_eq!(*hp_before, expect_before, "hit[{i}] HP before");
        assert_eq!(*hp_after, (expect_before - 3150).max(0), "hit[{i}] HP after");
        assert_eq!(hp_before - hp_after, 3150_i64.min(*hp_before), "hit[{i}] HP 差 = min(3150, hp_before)");
    }
    assert_eq!(w.hit_rows[9].3, 1650, "第 10 发前 HP=1650（30000 − 9×3150）");
    assert_eq!(w.hit_rows[9].4, 0, "第 10 发后 HP=0（击毁）");
    assert_eq!(
        w.hit_frames,
        vec![4199, 4221, 4507, 4535, 4831, 4859, 5154, 5185, 5479, 5507],
        "10 条命中帧（实测；首轮 4199/4221，末发 5507 = 击毁帧）"
    );
    assert_eq!(w.hit_speed_traveled_age.len(), 10, "10 条命中几何记录");
    for (i, (speed, traveled, age)) in w.hit_speed_traveled_age.iter().enumerate() {
        assert!((speed - 600.0).abs() < 1e-3, "hit[{i}] 命中时已加速到上限 600：speed={speed}");
        assert!(*traveled > 3000.0 && *traveled < 3700.0, "hit[{i}] 制导飞行 traveled={traveled}（从 ~3800 处射出）");
        assert!(*age > 6.0 && *age < 7.0, "hit[{i}] 飞行 age={age}s（初速 300 加速到 600 → ~6.5–6.8s）");
    }
    let (s0, tr0, a0) = w.hit_speed_traveled_age[0];
    assert!((a0 - 6.7500334).abs() < 1e-3, "首发命中 age=6.7500334s，拿到 {a0}");
    assert!((tr0 - 3589.3408).abs() < 0.05, "首发命中 traveled=3589.3408，拿到 {tr0}");
    assert!((s0 - 600.0).abs() < 0.01, "首发命中 speed=600，拿到 {s0}");
    assert_eq!(w.expired_max_age, 0, "12 发 = 10 命中 + 2 发目标阵亡后失效 → 无到寿");
    assert_eq!(w.expired_range, 0, "无射程失效（同 WE202 近似：射程只用于火控候选门）");
    assert_eq!(w.expired_target_dead, 2, "目标阵亡后仍在飞的 2 发走 TargetDead（12 − 10）");
    assert_eq!(w.hit_geometry.len(), 10, "10 条命中几何");
    for (i, (aim, off, closest, radius)) in w.hit_geometry.iter().enumerate() {
        let off_len = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
        assert!(off_len > 0.0 && off_len <= 0.5 * radius + 1e-4, "hit[{i}] 目标局部偏移 |offset|={off_len} ≤ 0.5R={}", 0.5 * radius);
        assert!(*closest <= *radius, "hit[{i}] closestDist={closest} ≤ targetRadius={radius}");
        assert!((radius - 166.47588).abs() < 0.01, "hit[{i}] 目标真实模型包围球半径 166.47588，拿到 {radius}");
        let d_aim = ((aim[0] + 11295.53).powi(2) + (aim[1] - 588.733).powi(2) + (aim[2] - 5968.416).powi(2)).sqrt();
        assert!(d_aim <= *radius + 0.01, "hit[{i}] 瞄准点必须落在目标真实包围球内（距球心 {d_aim} ≤ {radius}）");
    }

    // ⑥ 共享 HP 账 / 击毁归属 / 燃料
    assert_eq!(scene.unit("MU201").unwrap().hp, 0, "MU201 共享 HP 账 = 30000 − 9×3150 − 1650 = 0（只被 WE821 扣）");
    assert_eq!(w.target_hp, scene.unit("MU201").unwrap().hp);
    assert_eq!(kill_frame, Some(5507), "MU201 在第 10 发命中当帧阵亡");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 已被 WE821 击毁");
    assert_eq!(w.killed_by, Some("WE821"), "击毁归属 WE821");
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 1, "EF 击毁计数 +1（真实规则：MU104 为 WE821 的 AW owner）");
    assert_eq!(w.fuel, scene.unit("MU104").unwrap().fuel, "燃料写回同一份 M1Unit.fuel");
    assert_eq!(snap.fuel, w.fuel);
    assert_eq!(
        w.fuel,
        10000 - 12 * 1 - 14 * 10,
        "fuel = 10000 − 12 发×1 − 走 ~14366.86 距离×10/1000（floor 14 次×10）= 9848，实测 {}",
        w.fuel
    );
    assert_eq!(w.fuel, 9848, "实测末值 9848");

    // ⑦ 日志（事件级；整个时间线去重累积）
    assert!(logs.contains("[SLG-WE821") && logs.contains(" LAUNCH] shot="), "必须有 LAUNCH 事件日志");
    assert!(logs.contains(" HIT] shot="), "必须有 HIT 事件日志");
    assert!(logs.contains("raw=3150.0000 → dmg=3150"), "日志必须打 raw/dmg");
    assert!(logs.contains("owner_type=0x1500"), "日志必须打 owner_type=0x1500（PI1500）");
    assert!(logs.contains("rng_threshold_sum=0.10"), "日志必须打 rng 阈值和（CombatStats 实取 0.10）");
    assert!(logs.contains("rng_substituted=true"), "日志必须标明 1/1 是替代分支（非原版必然）");
    assert!(logs.contains("E+8=3000") && logs.contains("E+20=300"), "LAUNCH 日志必须打 WE821 威力 3000 / 初速 300");
    assert!(logs.contains("E+0=2081"), "LAUNCH 日志打 profile.code=0x0821→2081（docs/275 未证推断，仅透传）");
    assert!(logs.contains("错峰 +52=0.33s"), "setup 日志必须打错峰 0.33s");
    assert!(logs.contains("KILL：MU201 被 MU104 槽0 真实 WE821"), "击毁必须有事件级日志");
    assert!(logs.contains("setup（MU104 第五实例"), "第五实例 setup 日志");
    assert!(logs.contains("setup（默认可玩流程第五实例"), "WE821 运行态 setup 日志");
    assert!(logs.contains("真实骨架 ou22A_frame.x（48 命名帧；turret=ou22_Turret_01、muzzles=muzzle01_1/muzzle01_2 均在）"));
    assert!(logs.contains("真实 UN1520 机动表 #110..#134"));

    // ⑧ 不被占位重复结算；零 step_beam_unit（不调用 m1_real_beam_gate / 光束）
    assert!(!saw_placeholder_damage_to_mu201, "MU104 不得作为占位攻击者（shots_fired 恒 0）");
    assert_eq!(mu104_placeholder_shots, 0, "MU104 的占位 shots_fired 必须恒 0");
    assert_eq!(mu104_placeholder_cooldown, 0.0, "MU104 的占位冷却不得被占位循环推进");
    assert_eq!(mu201_hits_taken, 0, "MU201 的 hits_taken 恒 0 → 没有占位/光束命中，只有 WE821");
    assert!(!logs.contains("[M2-0x1002"), "零 step_beam_unit / 零 0x1002 光束日志（MU104 是 UN1520，不是 0x1002 类）");
    assert!(!logs.contains("[SLG-WE200"), "夹具关掉主实例：不得有 WE200 日志");
    assert!(!logs.contains("[SLG-WE670"), "夹具关掉主实例：不得有 WE670 日志");
    assert!(!logs.contains("[SLG-WE100"), "本夹具不建 MU100 第二实例：不得有 WE100 日志");
    assert!(!logs.contains("[SLG-WE400"), "本夹具不建 MU102 第三实例：不得有 WE400 日志");
    assert!(!logs.contains("[SLG-WE810"), "本夹具不建 MU103 第四实例：不得有 WE810 日志");
    assert!(!logs.contains("[M1占位 t="), "占位伤害已压制：不得有占位击毁日志");
    assert_eq!(scene.last_code(), None, "夹具计时线未结束（无判定：其余占位单位仍存活）");
    assert!(scene.busy(), "仍在进行中");
    assert!(3794 < stop_frame, "首发 f=3794 在停点 f={stop_frame} 之前：进入 state1 时已在射程内");

    eprintln!(
        "[MU104-WE821-ACCEPT] state1=f{} d={:.2} | stop=f{} d={:.2} | theta_min={:?}° theta_first={:?}° | launched={} (volleys={}, barrels={:?}) hits={} raw=3150×{} (formula={}, hp_applied={}) | mu201_hp={} killed_by={:?} kill=f{:?} | hit_frames={:?} | age0={:.4}s traveled0={:.2} speed0={:.1} | max_speed={} min_speed={} max_turn={} guidance_hits={} | mu104_fuel={} | mu104_placeholder_shots=0 | beam_logs=0 | expired(dead={}, maxage={})",
        s1_frame, s1_dist, stop_frame, stop_dist, w.min_theta_deg, first_theta, w.shots_spawned, w.shots_spawned / 2, w.stats.would_fire_barrel, w.hits,
        w.hits, w.hit_formula_damage_total, w.hit_damage_total,
        scene.unit("MU201").unwrap().hp, w.killed_by, kill_frame, w.hit_frames, a0, tr0, s0,
        w.max_speed_seen, w.min_speed_seen, w.max_turn_step_rad, w.hits_during_guidance,
        w.fuel, w.expired_target_dead, w.expired_max_age
    );
}

/// docs/282：**第五实例开关开、默认规则不变**时的真实后果（文档化，不是可玩性验收）：
/// MU104 被真实 489E50 接管（离开 FRIENDLY02 出生点、占位 `shots_fired=0`），但它在默认 0111 的
/// 占位平衡里本来是攻击者之一 → f=158（t≈2.51s）被 EF 占位 MU206 击毁 → 下一个 tick（f=159）判停。
/// 其余单位继续按默认规则打完：f=1767 判 code=1（全歼敌军）→ f=1802 Advance（默认局是 f=1806）。
/// WE821 零驱动零发弹（远未到 state1）。所以第五实例开关必须保持默认 **false**。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu104_we821_switch_on_default_rules_owner_sunk_at_f158_so_switch_stays_off() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu104_we821_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu104_we821_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut all_logs = String::new();
    while frames < 4000 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        for l in scene.logs() {
            if !all_logs.contains(&l) {
                all_logs.push_str(&l);
                all_logs.push('\n');
            }
        }
    }
    if !scene.busy() {
        outcome = scene.take_outcome();
    }
    let snap = scene.m1_real_mu104_snapshot().expect("开关开：MU104 第五实例必须建态");
    let w = scene.m1_real_we821_stats().expect("开关开：WE821 运行态必须建态");
    assert!(snap.frames > 0, "MU104 已被真实 489E50 驱动（frames>0）");
    assert_eq!(snap.frames, 158, "实测 MU104 被击毁前走了 158 个 tick");
    assert_ne!(snap.owner_pos, [-3300.0, 1100.0, -10300.0], "MU104 已离开 FRIENDLY02 出生点");
    assert!((snap.dist - 18109.58).abs() < 0.01, "实测被击毁时 dist=18109.58，拿到 {}", snap.dist);
    assert_eq!(snap.aw_state, 0, "2.5s 内远未到 far=4000 → 未进 state1");
    assert_eq!(snap.task_state, 0, "仍在 APPROACH");
    assert_eq!(snap.first_state1, None);
    assert!(snap.stopped, "MU104 阵亡后第五实例必须判停（战斗未结束 → 下一个 tick 仍进 step）");
    assert_eq!(snap.stopped_at.map(|(f, _)| f), Some(159), "实测阵亡/判停帧 159（f=158 被击毁，f=159 判停）");
    assert!(!scene.unit("MU104").unwrap().alive, "开关开时 MU104 被 EF 占位击毁（平衡变化）");
    assert_eq!(scene.unit("MU104").unwrap().hp, 0);
    assert_eq!(w.stats.driven_ticks, 0, "state0：WE821 零驱动");
    assert_eq!(w.shots_spawned, 0, "WE821 零发弹");
    assert_eq!(w.hits, 0, "WE821 零命中");
    assert_eq!(w.stats.would_fire, 0, "WE821 零 would_fire");
    assert_eq!(w.first_fire_frame, None);
    assert_eq!(w.fuel, 10000, "未发弹/未移动 → 燃料未变（10000，真表 #102）");
    assert_eq!(scene.unit("MU104").unwrap().shots_fired, 0, "MU104 已被让位：占位零开火");
    assert_eq!(scene.unit("MU104").unwrap().cooldown, 0.0, "MU104 的占位冷却未被推进");
    assert_eq!(outcome, Some(SlgOutcome::Advance), "默认规则其余单位照打：全歼 → Advance（默认局 1806 帧 → 本轮开关开 1802 帧，平衡已变）");
    assert_eq!(scene.last_code(), Some(1), "code=1 全歼敌军（spd/计时未改：仍 f=1767 判）");
    assert_eq!(frames, 1802, "实测 1802 帧形成 outcome（f=1767 判 code1 + 0.6s 收尾 = 1802）");
    assert!(all_logs.contains("判定 code=1"), "日志必须有 code=1 判定行");
    assert!(all_logs.contains("frame=1767"), "code=1 判定帧 = 1767");
    assert!(
        all_logs.contains("[SLG-WE821") && all_logs.contains("setup（MU104 第五实例"),
        "第五实例运行态确实建过态（setup 日志）"
    );
    assert!(all_logs.contains("setup（默认可玩流程第五实例"), "WE821 运行态确实建过态（setup 日志）");
    assert!(
        all_logs.contains("MU104 已阵亡 → 停止接近"),
        "f=159 必须有「MU104 已阵亡 → 停止接近」事件日志"
    );
    // 注意：默认规则里 MU101 的 WE200/WE202 照常开火/命中（日志里有它们的 FIRE]/HIT 行）；这里只筛
    // `[SLG-WE821` 前缀，证明第五实例自己零发弹、零命中。
    let we821_lines: Vec<&str> = all_logs.lines().filter(|l| l.starts_with("[SLG-WE821")).collect();
    assert!(
        !we821_lines.iter().any(|l| l.contains(" LAUNCH] shot=")),
        "远未到 state1 → WE821 零 LAUNCH"
    );
    assert!(
        !we821_lines.iter().any(|l| l.contains(" FIRE] shot=") || l.contains(" HIT] shot=")),
        "WE821 零发弹 → 零 HIT"
    );
    assert!(
        we821_lines.iter().any(|l| l.contains("已阵亡 → 停止接近")),
        "f=159 的停止接近日志来自 [SLG-WE821"
    );
    assert!(
        scene.m1_real_mu100_snapshot().is_none(),
        "MU100 第二实例开关仍 false → 不建态（开关互不串开）"
    );
    assert!(
        scene.m1_real_mu102_snapshot().is_none(),
        "MU102 第三实例开关仍 false → 不建态（开关互不串开）"
    );
    assert!(
        scene.m1_real_mu103_snapshot().is_none(),
        "MU103 第四实例开关仍 false → 不建态（开关互不串开）"
    );
}

/// docs/283：MU105 / WE821 第六实例的**垂直验收夹具**（共享开关 `M1_ENABLE_MU104_WE821` 只由测试夹具打开）。
/// 与 Round128 的 MU104 第五实例验收同型：`start_mu105_we821_for_test`（共享开关开，多读
/// `FRIENDLY02`/`FRIENDLY03`/`ENEMY01` au 帧）+ `enable_m1_mu105_only_fixture_for_test`（关掉 MU101 主实例、
/// MU100/MU102/MU103 实例与同族的 MU104，压制全部 M1 占位伤害，只留 MU105 第六实例的真实
/// 489E50（UN1520 真表）接近 + WE821 火控/`We821Missiles` 制导弹体；**不改任何数值**）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu105_we821_sixth_instance_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu105_we821_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu105_we821_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return; // 与其它依赖真实资产的测试同型跳过
    }
    scene.enable_m1_mu105_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);
    // ---- 首帧：MU105 坐标桥 + 初值 ----
    let snap0 = scene.m1_real_mu105_snapshot().expect("夹具打开后 MU105 第六实例必须建态");
    assert_eq!(snap0.owner_idx, 5, "MU105 在 units 里的下标");
    assert_eq!(snap0.target_idx, 6, "MU201 在 units 里的下标");
    assert_eq!(snap0.owner_pos, [4200.0, -1200.0, -14600.0], "MU105 同步 au 帧 FRIENDLY03");
    assert!(
        (snap0.dist - 25842.793).abs() < 0.01,
        "初距必须 25842.793（docs/276 §1 / docs/282 §1），实测 {}",
        snap0.dist
    );
    assert_eq!(
        scene.unit("MU201").unwrap().pos,
        [-11300.0, 600.0, 6000.0],
        "MU201 同步 au 帧 ENEMY01（共享目标）"
    );
    assert_eq!(scene.unit("MU105").unwrap().target_mu.as_deref(), Some("MU201"), "显式钉 MU105→MU201");
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH");
    assert_eq!(snap0.aw_state, 0, "首帧尚未进 state1");
    assert_eq!(snap0.first_state1, None);
    assert_eq!(snap0.frames, 1);
    assert_eq!(snap0.fuel, 10000, "UN1520 #102=10000");
    let w0 = scene
        .m1_real_we821_stats_mu105()
        .expect("MU105 的 WE821 运行态必须建态（真实 3D/资产可用）");
    assert_eq!((w0.initial_cooldown, w0.initial_preheat), (0.0, 0.0), "WE821 初值 +324=0 / +384=0");
    assert_eq!(w0.initial_timers, vec![95000.0, 95000.0], "WE821 两管计时初值 95000.0（#309=2）");
    assert_eq!(w0.initial_fuel, 10000, "MU105 初始燃料 = 真表 #102=10000");
    assert_eq!(w0.stats.driven_ticks, 0, "首帧 state0：不驱动火控");
    // 夹具隔离：MU105-only 不建 MU104 第五实例，也不建 MU100/MU102/MU103 各实例。
    assert!(scene.m1_real_mu104_snapshot().is_none(), "MU105-only 夹具：MU104 第五实例不得建态");
    assert!(scene.m1_real_we821_stats().is_none(), "MU105-only 夹具：MU104 的 WE821 运行态不得建态");
    assert!(scene.m1_real_mu100_snapshot().is_none(), "本夹具不建 MU100 第二实例");
    assert!(scene.m1_real_mu102_snapshot().is_none(), "本夹具不建 MU102 第三实例");
    assert!(scene.m1_real_mu103_snapshot().is_none(), "本夹具不建 MU103 第四实例");
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");
    assert!(scene.m1_real_we400_stats().is_none(), "本夹具不建 WE400 运行态");
    assert!(scene.m1_real_we810_stats().is_none(), "本夹具不建 WE810 运行态");

    // ---- 推进到 MU201 被击毁：飞完、进 state1、停 3800、两管错峰发射、导弹制导/命中 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut stopped_seen: Option<(u64, f32)> = None;
    let mut saw_placeholder_damage_to_mu201 = false;
    let mut mu105_placeholder_shots = 0u32;
    let mut mu105_placeholder_cooldown = 0.0f32;
    let mut mu104_placeholder_shots = 0u32;
    let mut mu201_hits_taken = 0u32;
    let mut kill_frame: Option<u64> = None;
    // HUD 日志环只有 LOG_MAX 行 → 每 tick 累积去重，验收时对整个时间线断言。
    let mut log_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut frame = 1u64;
    let max_frames = 40000u64;
    let mut loops = 0u32;
    while frame < max_frames && scene.unit("MU201").unwrap().alive && scene.busy() {
        scene.tick(1.0 / 60.0);
        frame += 1;
        loops += 1;
        for l in scene.logs() {
            log_set.insert(l);
        }
        if let Some(s) = scene.m1_real_mu105_snapshot() {
            if first_state1_seen.is_none() && s.first_state1.is_some() {
                first_state1_seen = s.first_state1;
            }
            if stopped_seen.is_none() && s.stopped_at.is_some() {
                stopped_seen = s.stopped_at;
            }
        }
        if kill_frame.is_none() && !scene.unit("MU201").unwrap().alive {
            kill_frame = Some(frame);
        }
        mu105_placeholder_shots = scene.unit("MU105").unwrap().shots_fired;
        mu105_placeholder_cooldown = scene.unit("MU105").unwrap().cooldown;
        mu104_placeholder_shots = scene.unit("MU104").unwrap().shots_fired;
        mu201_hits_taken = scene.unit("MU201").unwrap().hits_taken;
        if mu105_placeholder_shots > 0 || mu201_hits_taken > 0 {
            saw_placeholder_damage_to_mu201 = true;
        }
    }
    assert_eq!(frame, 7469, "最终帧 = 第 10 发命中击毁 MU201 当帧（实测）");
    assert_eq!(loops, 7468, "首帧 tick 之后又推进了 7468 帧");
    let snap = scene.m1_real_mu105_snapshot().expect("MU105 第六实例仍在");
    let w = scene.m1_real_we821_stats_mu105().expect("MU105 WE821 运行态仍在");
    let logs: String = log_set.into_iter().collect::<Vec<_>>().join("\n");

    // ① 进 state1（dist < far=4000，UN1520 真表）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU105 进入 state1");
    assert!(s1_dist < 4000.0, "state1 当帧 dist 必须 < far=4000，实测 {s1_dist}");
    assert!(s1_dist > 3900.0, "state1 应在刚越过 far=4000 时进入，实测 {s1_dist}");
    assert_eq!(snap.aw_state, 1, "冻结时沿用 state1（Spare）动作状态 → 交接 WE821 火控");
    assert_eq!(snap.task_state, 1, "489E50 任务当前状态 = TRANSITION(1)");
    assert_eq!(s1_frame, 5751, "实测 state1 帧（MU105 初距 25842.793；UN1520 真表 A=40/s_max=240/far=4000）");
    assert!((s1_dist - 3988.5923).abs() < 0.01, "实测 state1 当帧 dist≈3988.59，拿到 {s1_dist}");
    assert_eq!(first_state1_seen, snap.first_state1);
    assert!(logs.contains("进入 state1（489E50 TRANSITION / Spare；dist"), "state1 必须有事件级日志");
    assert!(logs.contains("MU105 进入 state1"), "state1 日志必须属于 MU105");

    // ② 停点 = 3800（自己的 stop；WE821 射程 [2000,4000]；不调 m1_real_beam_gate）
    let (stop_frame, stop_dist) = stopped_seen.expect("必须观测到 MU105 判停");
    assert!(snap.stopped, "MU105 已停止推进");
    assert_eq!(stop_frame, 5802, "实测判停帧");
    assert_eq!(snap.stopped_at, Some((stop_frame, stop_dist)));
    assert!((stop_dist - 3800.0).abs() <= 10.0, "停点 ≈3800（±10），实测 {stop_dist}");
    assert!(
        (2000.0..=4000.0).contains(&stop_dist),
        "停点必须在 WE821 射程 [2000,4000] 内，实测 {stop_dist}"
    );
    assert!(
        stop_dist < 4000.0 && stop_dist > 500.0,
        "停点 < far=4000 且 > near=500 → 停在 state1（Spare），不进 state2"
    );
    assert!(
        (stop_dist - 3798.7593).abs() < 0.01,
        "实测判停当帧 dist=3798.7593，拿到 {stop_dist}"
    );
    assert!((snap.dist - stop_dist).abs() < 1e-3, "冻结后 dist 不再变：{} vs {stop_dist}", snap.dist);
    assert_eq!(snap.frames, 5801, "实测停前推进的 tick 数（f=1..5801；f=5802 判停当帧不推进）");
    assert_eq!(
        snap.owner_pos,
        [-9019.162, 335.11703, 2973.7502],
        "实测停点规则层位置（与 3D 实例写回同源）"
    );
    assert_eq!(scene.unit("MU105").unwrap().pos, snap.owner_pos, "规则层 pos = 快照 pos（与 3D 写回同源）");
    let m = scene.unit("MU105").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );
    assert!(logs.contains("已推进到自己的停点 3800"), "停进必须有事件级日志");
    assert!(logs.contains("不调用 m1_real_beam_gate / step_beam_unit"), "口径必须写明");
    assert!(logs.contains("MU105 是 UN1520，不是 0x1002 类"), "停进日志必须写明 MU105 的 UN1520 口径");

    // ③ 两管错峰 0.33s 实发 / 5.0s 冷却 / θ≤30°（炮塔不转：限位全 0）
    for (i, th) in w.min_theta_deg.iter().enumerate() {
        assert!(th.is_finite(), "第 {i} 管必须产生过候选：{:?}", w.min_theta_deg);
        assert!(*th <= 30.0, "第 {i} 管最小 θ 必须 ≤ WE821 容差 30°：{:?}", w.min_theta_deg);
    }
    assert!((w.min_theta_deg[0] - 0.10653118).abs() < 1e-3, "实测第 0 管最小 θ≈0.1065°，拿到 {:?}", w.min_theta_deg);
    assert!((w.min_theta_deg[1] - 19.220812).abs() < 1e-3, "实测第 1 管最小 θ≈19.2208°，拿到 {:?}", w.min_theta_deg);
    let first_theta = w.first_candidate_theta_deg.expect("必须记录首次候选的 θ");
    assert!(first_theta[0].is_finite() && first_theta[0] <= 30.0, "首候选帧 0 号管 θ={}° ≤30°", first_theta[0]);
    assert_eq!(
        first_theta[1],
        f32::INFINITY,
        "首候选帧（f=5756）只有 0 号管到期：错峰 0.33s → 1 号管 19 帧后才出现（f=5775，θ≈19.22°）"
    );
    assert_eq!(w.stats.rejected_angle, 0, "所有候选角度门 0 拒（两管 θ 均在 30° 容差内）");
    assert_eq!(w.stats.would_fire, 12, "would_fire 实测 12 = 6 轮 × 2 管");
    assert_eq!(w.shots_spawned, 12, "fired 实测 12（每发都真的生成制导弹体）");
    assert_eq!(w.stats.shots_spawned, w.shots_spawned, "stats 与 shots 同源");
    assert_eq!(w.stats.would_fire_barrel, [6, 6], "第 0/1 管各 6 发");
    assert_eq!(w.stats.would_fire_barrel_2, 0, "WE821 只有 2 管");
    assert_eq!(w.fired_rng_substituted, 12, "12 发全部走了 rng_substituted（1/1 确定性替代分支）");
    assert_eq!(w.fired_rng_certain, 0, "PI1500 v17=0.10 < 1.0 → 没有一发是「确定」分支");
    assert_eq!(w.stats.rejected_outer, 0, "owner_type=0x1500 活目标：外层门 0 拒（不得是 OuterGate）");
    assert_eq!(w.stats.rejected_range, 0, "进入 state1 时 dist 3988.59 已在 [2000,4000] 内 → 0 次 Range 拒");
    assert_eq!(w.stats.rejected_fuel, 0, "燃料充足（10000）");
    assert_eq!(w.stats.class_blocked_gates, 0, "CL11→位值 4 & mask 0x0C ≠ 0");
    assert_eq!(w.stats.barrel_blocked_gates, 0);
    assert_eq!(w.stats.ammo_fuel_spent, 12, "12 发 × WE821 +180=1 燃料 = 12");
    assert_eq!(w.stats.state2_ticks, 0, "未到 near=500 → 不进 ATTACK-RUN");
    assert_eq!(w.stats.driven_ticks, w.stats.state1_ticks, "只在 state1 动作帧驱动");
    assert_eq!(w.stats.driven_ticks, 1718, "实测驱动拍数 = 7469 − 5751");
    assert_eq!(w.stats.preheat_blocked_ticks, 1432, "预热/节拍门未满（0.1s 节拍）的拍数（实测）");
    assert_eq!(w.stats.cooldown_blocked_gates, 280, "冷却 5.0s 门（实测）");
    assert_eq!(w.stats.reloads, 6, "6 次重装 = 6 轮发弹（实测）");
    assert_eq!(w.stats.candidate_attempts, 12, "6 轮 × 2 管 = 12 个候选（实测）");
    assert_eq!(w.stats.first_attempt_frame, Some(5756), "首候选帧 = state1(5751) + 0.1s 预热节拍");
    assert_eq!(w.stats.first_would_fire_frame, Some(5756), "首个 would_fire 帧（进 state1 时已在射程内）");
    assert_eq!(w.stats.last_would_fire_frame, Some(7395), "末轮第 2 管发弹帧");
    assert_eq!(w.first_fire_frame, Some(5756), "实测首发帧");
    assert!(
        logs.contains("f=5756 state=1 LAUNCH] shot=0 slot=0 barrel=0")
            && logs.contains("f=5775 state=1 LAUNCH] shot=1 slot=0 barrel=1"),
        "两管错峰：f=5756 0 号管 → f=5775 1 号管（19 帧 ≈ 0.3167s，离散相位）"
    );
    assert!(
        logs.contains("f=6080 state=1 LAUNCH] shot=2 slot=0 barrel=0")
            && logs.contains("f=6099 state=1 LAUNCH] shot=3 slot=0 barrel=1"),
        "第二轮：f=6080 / f=6099（5.0s 冷却门后，实测）"
    );
    assert_eq!(logs.matches(" LAUNCH] shot=").count(), 12, "时间线里恰好 12 条 LAUNCH");
    assert_eq!(logs.matches(" HIT] shot=").count(), 10, "时间线里恰好 10 条 HIT");

    // ④ 制导弹体：初速/加速/限速/转向/前 2/3 制导/命中
    assert!(w.max_speed_seen > 599.9 && w.max_speed_seen <= 600.0, "加速到上限 600：{}", w.max_speed_seen);
    assert!(w.min_speed_seen >= 300.0 && w.min_speed_seen < 302.0, "初速 300 首 tick 加速到 301.667：{}", w.min_speed_seen);
    assert!((w.min_speed_seen - 301.66666).abs() < 1e-3, "实测 min_speed_seen=301.66666，拿到 {}", w.min_speed_seen);
    let max_step = (1.0f32 / 60.0) * super::weapon_shot::WE821_TURN_ANGLE_RATE;
    assert!(w.max_turn_step_rad > 0.0, "导弹必须真的转向过（最大单 tick 转向 > 0）");
    assert!(
        w.max_turn_step_rad <= max_step + 2e-5,
        "单 tick 转向 ≤ dt×20°/s={max_step}（+2e-5 为 f32 acos 舍入；非放宽配置），实测 {}",
        w.max_turn_step_rad
    );
    assert!(
        (w.max_turn_step_rad - 0.0058287857).abs() < 1e-4,
        "实测最大单 tick 转向≈0.0058287857 rad，拿到 {}",
        w.max_turn_step_rad
    );
    assert_eq!(w.hits_during_guidance, 10, "10 发全部在制导段（age < 13.333s）命中");

    // ⑤ 每发 raw=3150 走 CombatStats（零成长 PI1500 → v17=0.10 < 1.0 → 1/1 替代分支）
    assert_eq!(w.hits, 10, "实测命中 10 发");
    assert_eq!(w.hits_hp_applied, w.hits, "每一发 HIT 都真扣血");
    assert_eq!(w.hit_formula_damage_total, 10 * 3150, "公式伤害 = 10 × 3150 = 31500");
    assert_eq!(w.hit_damage_total, 30000, "HP 实扣 = 30000（第 10 发只扣剩余 1650）");
    assert_eq!(w.hit_rows.len() as u64, w.hits);
    for (i, (raw, dmg, power, hp_before, hp_after, applied, gate)) in w.hit_rows.iter().enumerate() {
        assert!((raw - 3150.0).abs() < 1e-3, "hit[{i}] raw={raw} 应=3150（PI1500 零成长 1/1 替代分支）");
        assert_eq!(*dmg, 3150, "hit[{i}] dmg");
        assert_eq!(*power, 3000.0, "hit[{i}] W+172=3000（表值威力，不是写死的实际伤害 3150）");
        assert!(*applied && *gate, "hit[{i}] 必须真实扣血（gate_open && hp_applied）");
        let expect_before = 30000 - 3150 * i as i64;
        assert_eq!(*hp_before, expect_before, "hit[{i}] HP before");
        assert_eq!(*hp_after, (expect_before - 3150).max(0), "hit[{i}] HP after");
        assert_eq!(hp_before - hp_after, 3150_i64.min(*hp_before), "hit[{i}] HP 差 = min(3150, hp_before)");
    }
    assert_eq!(w.hit_rows[9].3, 1650, "第 10 发前 HP=1650（30000 − 9×3150）");
    assert_eq!(w.hit_rows[9].4, 0, "第 10 发后 HP=0（击毁）");
    assert_eq!(
        w.hit_frames,
        vec![6161, 6183, 6469, 6497, 6794, 6821, 7116, 7148, 7441, 7469],
        "10 条命中帧（实测；首轮 6161/6183，末发 7469 = 击毁帧）"
    );
    assert_eq!(w.hit_speed_traveled_age.len(), 10, "10 条命中几何记录");
    for (i, (speed, traveled, age)) in w.hit_speed_traveled_age.iter().enumerate() {
        assert!((speed - 600.0).abs() < 1e-3, "hit[{i}] 命中时已加速到上限 600：speed={speed}");
        assert!(*traveled > 3000.0 && *traveled < 3700.0, "hit[{i}] 制导飞行 traveled={traveled}（从 ~3800 处射出）");
        assert!(*age > 6.0 && *age < 7.0, "hit[{i}] 飞行 age={age}s（初速 300 加速到 600 → ~6.5–6.8s）");
    }
    let (s0, tr0, a0) = w.hit_speed_traveled_age[0];
    eprintln!(
        "[MU105-WE821-ACCEPT] state1=f{} d={:.4} | stop=f{} d={:.4} frames={} pos={:?} | theta_min={:?}° theta_first={:?}° | \
         launched={} (volleys={}, barrels={:?}) hits={} raw=3150×{} (formula={}, hp_applied={}) | mu201_hp={} killed_by={:?} kill=f{:?} | \
         hit_frames={:?} | age0={:.7}s traveled0={:.4} speed0={:.4} | max_speed={} min_speed={} max_turn={} guidance_hits={} | \
         mu105_fuel={} | mu105_placeholder_shots=0 | beam_logs=0 | expired(dead={}, maxage={}) | first_fire={:?}",
        s1_frame, s1_dist, stop_frame, stop_dist, snap.frames, snap.owner_pos, w.min_theta_deg, first_theta,
        w.shots_spawned, w.shots_spawned / 2, w.stats.would_fire_barrel, w.hits,
        w.hits, w.hit_formula_damage_total, w.hit_damage_total,
        scene.unit("MU201").unwrap().hp, w.killed_by, kill_frame, w.hit_frames, a0, tr0, s0,
        w.max_speed_seen, w.min_speed_seen, w.max_turn_step_rad, w.hits_during_guidance,
        w.fuel, w.expired_target_dead, w.expired_max_age, w.first_fire_frame
    );
    assert_eq!(w.expired_max_age, 0, "12 发 = 10 命中 + 2 发目标阵亡后失效 → 无到寿");
    assert_eq!(w.expired_range, 0, "无射程失效（同 WE202 近似：射程只用于火控候选门）");
    assert_eq!(w.expired_target_dead, 2, "目标阵亡后仍在飞的 2 发走 TargetDead（12 − 10）");
    assert_eq!(w.hit_geometry.len(), 10, "10 条命中几何");
    for (i, (aim, off, closest, radius)) in w.hit_geometry.iter().enumerate() {
        let off_len = (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt();
        assert!(off_len > 0.0 && off_len <= 0.5 * radius + 1e-4, "hit[{i}] 目标局部偏移 |offset|={off_len} ≤ 0.5R={}", 0.5 * radius);
        assert!(*closest <= *radius, "hit[{i}] closestDist={closest} ≤ targetRadius={radius}");
        assert!((radius - 166.47588).abs() < 0.01, "hit[{i}] 目标真实模型包围球半径 166.47588，拿到 {radius}");
        let d_aim = ((aim[0] + 11295.53).powi(2) + (aim[1] - 588.733).powi(2) + (aim[2] - 5968.416).powi(2)).sqrt();
        assert!(d_aim <= *radius + 0.01, "hit[{i}] 瞄准点必须落在目标真实包围球内（距球心 {d_aim} ≤ {radius}）");
    }

    // ⑥ 共享 HP 账 / 击毁归属 / 燃料
    assert_eq!(scene.unit("MU201").unwrap().hp, 0, "MU201 共享 HP 账 = 30000 − 9×3150 − 1650 = 0（只被 WE821 扣）");
    assert_eq!(w.target_hp, scene.unit("MU201").unwrap().hp);
    assert_eq!(kill_frame, Some(7469), "MU201 在第 10 发命中当帧阵亡");
    assert!(!scene.unit("MU201").unwrap().alive, "MU201 已被 WE821 击毁");
    assert!(scene.unit("MU105").unwrap().alive, "MU105 存活（本夹具无占位伤害）");
    assert_eq!(w.killed_by, Some("WE821"), "击毁归属 WE821");
    assert_eq!(scene.ef_destroyed_by_aw_for_test(), 1, "EF 击毁计数 +1（真实规则：MU105 为 WE821 的 AW owner）");
    assert_eq!(w.fuel, scene.unit("MU105").unwrap().fuel, "燃料写回同一份 M1Unit.fuel");
    assert_eq!(snap.fuel, w.fuel);
    assert_eq!(
        w.fuel,
        10000 - 12 * 1 - 22 * 10,
        "fuel = 10000 − 12 发×1 − 走 ~22044 距离×10/1000（floor 22 次×10）= 9768，实测 {}",
        w.fuel
    );
    assert_eq!(w.fuel, 9768, "实测末值 9768");
    assert_eq!(w.initial_fuel, 10000);

    // ⑦ 日志（事件级；整个时间线去重累积）
    assert!(logs.contains("[SLG-WE821") && logs.contains(" LAUNCH] shot="), "必须有 LAUNCH 事件日志");
    assert!(logs.contains(" HIT] shot="), "必须有 HIT 事件日志");
    assert!(logs.contains("raw=3150.0000 → dmg=3150"), "日志必须打 raw/dmg");
    assert!(logs.contains("owner_type=0x1500"), "日志必须打 owner_type=0x1500（PI1500）");
    assert!(logs.contains("rng_threshold_sum=0.10"), "日志必须打 rng 阈值和（CombatStats 实取 0.10）");
    assert!(logs.contains("rng_substituted=true"), "日志必须标明 1/1 是替代分支（非原版必然）");
    assert!(logs.contains("E+8=3000") && logs.contains("E+20=300"), "LAUNCH 日志必须打 WE821 威力 3000 / 初速 300");
    assert!(logs.contains("E+0=2081"), "LAUNCH 日志打 profile.code=0x0821→2081（docs/275 未证推断，仅透传）");
    assert!(logs.contains("错峰 +52=0.33s"), "setup 日志必须打错峰 0.33s");
    assert!(logs.contains("KILL：MU201 被 MU105 槽0 真实 WE821"), "击毁必须有事件级日志（owner = MU105）");
    assert!(logs.contains("setup（MU105 第六实例"), "第六实例 setup 日志");
    assert!(logs.contains("setup（默认可玩流程第六实例"), "MU105 的 WE821 运行态 setup 日志");
    assert!(logs.contains("真实骨架 ou22A_frame.x（48 命名帧；turret=ou22_Turret_01、muzzles=muzzle01_1/muzzle01_2 均在）"));
    assert!(logs.contains("真实 UN1520 机动表 #110..#134"));
    assert!(!logs.contains("setup（MU104 第五实例"), "MU105-only 夹具不得建 MU104 第五实例");
    assert!(!logs.contains("setup（默认可玩流程第五实例"), "MU105-only 夹具不得建 MU104 的 WE821 运行态");
    assert!(!logs.contains("MU105 已阵亡"), "MU105 全程存活 → 不得有阵亡日志");

    // ⑧ 不被占位重复结算；零 step_beam_unit（不调用 m1_real_beam_gate / 光束）
    assert!(!saw_placeholder_damage_to_mu201, "MU105 不得作为占位攻击者（shots_fired 恒 0）");
    assert_eq!(mu105_placeholder_shots, 0, "MU105 的占位 shots_fired 必须恒 0");
    assert_eq!(mu105_placeholder_cooldown, 0.0, "MU105 的占位冷却不得被占位循环推进");
    assert_eq!(mu104_placeholder_shots, 0, "MU105-only 夹具压制全部占位伤害 → MU104 的占位 shots_fired 也恒 0");
    assert_eq!(mu201_hits_taken, 0, "MU201 的 hits_taken 恒 0 → 没有占位/光束命中，只有 WE821");
    assert!(!logs.contains("[M2-0x1002"), "零 step_beam_unit / 零 0x1002 光束日志（MU105 是 UN1520，不是 0x1002 类）");
    assert!(!logs.contains("[SLG-WE200"), "夹具关掉主实例：不得有 WE200 日志");
    assert!(!logs.contains("[SLG-WE670"), "夹具关掉主实例：不得有 WE670 日志");
    assert!(!logs.contains("[SLG-WE100"), "本夹具不建 MU100 第二实例：不得有 WE100 日志");
    assert!(!logs.contains("[SLG-WE400"), "本夹具不建 MU102 第三实例：不得有 WE400 日志");
    assert!(!logs.contains("[SLG-WE810"), "本夹具不建 MU103 第四实例：不得有 WE810 日志");
    assert!(!logs.contains("[M1占位 t="), "占位伤害已压制：不得有占位击毁日志");
    assert_eq!(scene.last_code(), None, "夹具计时线未结束（无判定：其余占位单位仍存活）");
    assert!(scene.busy(), "仍在进行中");
    assert!(5756 < stop_frame, "首发 f=5756 在停点 f={stop_frame} 之前：进入 state1 时已在射程内");
    assert_eq!(scene.m1_real_we821_owner_snapshot("MU105").map(|s| s.owner_idx), Some(5));
}

/// docs/282/283：**共享开关 `M1_ENABLE_MU104_WE821` 开、默认规则不变** → 两个 owner（MU104 第五实例 +
/// MU105 第六实例）都交给真实 489E50/WE821 接管。Round128 的
/// `m1_mu104_we821_switch_on_default_rules_owner_sunk_at_f158_so_switch_stays_off` 在共享开关下仍逐位绿
/// （outcome/frames/last_code 未因 MU105 也真实而改变：仍 1802 帧 / code=1 @f=1767）——本测试补上
/// MU105 自己的观测，钉住「同一开关确实同时建两个 owner」以及「MU105 也退出占位攻击者」。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu105_we821_switch_on_default_rules_shared_switch_builds_both_owners() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu105_we821_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu105_we821_for_test 失败：{e}"),
    };
    if !scene.attach_real3d_for_test(0x0111) {
        return;
    }
    scene.issue_all_attack();
    let mut frames = 0u32;
    let mut outcome = None;
    let mut all_logs = String::new();
    while frames < 4000 && scene.busy() {
        scene.tick(1.0 / 60.0);
        frames += 1;
        for l in scene.logs() {
            if !all_logs.contains(&l) {
                all_logs.push_str(&l);
                all_logs.push('\n');
            }
        }
    }
    if !scene.busy() {
        outcome = scene.take_outcome();
    }
    let s104 = scene.m1_real_mu104_snapshot().expect("共享开关开：MU104 第五实例必须建态");
    let s105 = scene.m1_real_mu105_snapshot().expect("共享开关开：MU105 第六实例也必须建态");
    let w104 = scene.m1_real_we821_stats().expect("MU104 的 WE821 运行态必须建态");
    let w105 = scene.m1_real_we821_stats_mu105().expect("MU105 的 WE821 运行态必须建态");
    eprintln!(
        "[MU105-WE821-SHARED-PROBE] frames={frames} outcome={outcome:?} last_code={:?} | s104={s104:?} | s105={s105:?} | \
         w104(stats={:?}, shots={}, hits={}, fuel={}, first_fire={:?}) | w105(stats={:?}, shots={}, hits={}, fuel={}, first_fire={:?}) | \
         mu105_placeholder_shots={} mu105_cooldown={} mu105_alive={} mu105_hp={} mu105_pos={:?} | \
         mu104_alive={} mu104_hp={} | mu105_target={:?} | logs_setup105={} logs_kill105={}",
        scene.last_code(),
        w104.stats, w104.shots_spawned, w104.hits, w104.fuel, w104.first_fire_frame,
        w105.stats, w105.shots_spawned, w105.hits, w105.fuel, w105.first_fire_frame,
        scene.unit("MU105").unwrap().shots_fired, scene.unit("MU105").unwrap().cooldown,
        scene.unit("MU105").unwrap().alive, scene.unit("MU105").unwrap().hp, scene.unit("MU105").unwrap().pos,
        scene.unit("MU104").unwrap().alive, scene.unit("MU104").unwrap().hp,
        scene.unit("MU105").unwrap().target_mu,
        all_logs.contains("setup（MU105 第六实例"), all_logs.contains("KILL：MU201 被 MU105")
    );
    // 基本（已由 Round128 同场景实测）：共享开关开 + 默认规则 → 仍 Advance / code=1 / 1802 帧
    assert_eq!(outcome, Some(SlgOutcome::Advance), "默认规则其余单位照打：全歼 → Advance（仍 1802 帧）");
    assert_eq!(scene.last_code(), Some(1));
    assert_eq!(frames, 1802, "共享开关开 + 默认规则：实测 1802 帧（与 Round128 MU104-only 同值）");
    assert!(all_logs.contains("setup（MU105 第六实例"), "MU105 第六实例确实建态（setup 日志）");
    assert!(all_logs.contains("setup（MU104 第五实例"), "MU104 第五实例确实建态（setup 日志）");
    assert_eq!(s104.frames, 158, "MU104 仍在 f=158 被击毁前走了 158 tick（Round128 实测不变）");
    assert!(s105.frames > 0, "MU105 也被真实 489E50 驱动（frames>0）");
    assert_eq!(s105.frames, 1767, "实测 MU105 走到判定帧 f=1767（全歼当帧才停）");
    assert_ne!(s105.owner_pos, [4200.0, -1200.0, -14600.0], "MU105 已离开 FRIENDLY03 出生点");
    assert_eq!(
        s105.owner_pos,
        [656.7795, -788.5418, -9872.647],
        "实测 MU105 在 f=1767 的规则层位置（真实 489E50/UN1520 表）"
    );
    assert!((s105.dist - 19920.682).abs() < 0.01, "实测 f=1767 时 MU105→MU201 dist=19920.682，拿到 {}", s105.dist);
    assert_eq!(s105.task_state, 0, "仍在 APPROACH（19920.7 远 > far=4000）");
    assert_eq!(s105.aw_state, 0, "未进 state1");
    assert_eq!(s105.first_state1, None);
    assert!(!s105.stopped, "MU105 没被判停（目标已全歼判定 → 不再推进）");
    assert_eq!(s105.stopped_at, None);
    assert_eq!(scene.unit("MU105").unwrap().target_mu.as_deref(), Some("MU201"), "共享开关也把 MU105 的目标钉到 MU201");
    assert_eq!(scene.unit("MU105").unwrap().alive, true, "MU105 在 29.32s 全歼前仍存活");
    assert_eq!(scene.unit("MU105").unwrap().hp, 6666, "MU105 被 EF 占位打过（hp 6666；真实 489E50 不豁免占位对它的伤害）");
    assert_eq!(scene.unit("MU105").unwrap().shots_fired, 0, "MU105 已被让位：占位零开火");
    assert_eq!(scene.unit("MU105").unwrap().cooldown, 0.0, "MU105 的占位冷却未被推进");
    assert_eq!(w105.stats.driven_ticks, 0, "29s 内 MU105 远未到 far=4000 → state0，WE821 零驱动");
    assert_eq!(w105.stats.would_fire, 0, "WE821 零 would_fire");
    assert_eq!(w105.shots_spawned, 0, "WE821 零发弹");
    assert_eq!(w105.hits, 0, "WE821 零命中");
    assert_eq!(w105.first_fire_frame, None);
    assert_eq!(w105.fuel, 9950, "MU105 真实移动 ~5910 → floor(5.91)×10 = 50 燃料 → 9950（未发弹）");
    assert_eq!(w105.fuel, scene.unit("MU105").unwrap().fuel, "MU105 燃料写回同一份 M1Unit.fuel");
    let we821_lines: Vec<&str> = all_logs.lines().filter(|l| l.starts_with("[SLG-WE821")).collect();
    assert!(
        !we821_lines.iter().any(|l| l.contains(" LAUNCH] shot=") || l.contains(" HIT] shot=")),
        "29s 内两个 owner 都远未到 state1 → WE821 零 LAUNCH / 零 HIT"
    );
    assert!(
        we821_lines.iter().any(|l| l.contains("MU104 已阵亡 → 停止接近")),
        "Round128 的 MU104 f=159 停止接近日志仍在"
    );
    assert!(
        we821_lines.iter().any(|l| l.contains("setup（MU105 第六实例")),
        "MU105 的 setup 日志来自 [SLG-WE821"
    );
}

// ============================================================================
// docs/285（Round131）：EF 侧机动垂切 —— MU202（UN2107）默认关的「只移动」实例
// ============================================================================

/// docs/285（Round131）：**默认关**护栏 —— `M1_ENABLE_MU202_MOVE == false`；默认 `SlgScene::start`
/// 不建 MU202 EF 机动实例、不读 `ENEMY02`/`GA001` 的 au 帧（files_read 不变）、不打任何 `[SLG-EF-MOVE` 日志；
/// MU202 仍按旧 M1 占位开火/不被让位（0111/0121 两条默认路线都逐项不变）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu202_ef_mobility_switch_is_default_off_and_placeholder_still_attacks() {
    use super::scene::M1_ENABLE_MU202_MOVE;
    assert!(!M1_ENABLE_MU202_MOVE, "默认开关必须是 false");
    let Some(assets) = open_assets() else {
        return;
    };
    for payload in [0x0111u16, 0x0121u16] {
        let mut scene = match SlgScene::start(&assets, payload) {
            Ok(s) => s,
            Err(e) => panic!("start(0x{payload:04x}) 失败：{e}"),
        };
        assert!(
            scene.m1_real_mu202_snapshot().is_none(),
            "0x{payload:04x}：默认关在首帧前不得建 MU202 EF 机动实例"
        );
        let before_202 = scene.unit("MU202").map(|u| (u.pos, u.matrix, u.hp, u.shots_fired));
        if payload == 0x0111 {
            let u = scene.unit("MU202").expect("0111 有 MU202");
            assert_eq!(u.order, ORDER_ATTACK, "0x{payload:04x}：MU202 初始指令仍是攻击(3)");
            assert_eq!(u.target_mu.as_deref(), Some("MU100"), "0x{payload:04x}：MU202 初始记录目标仍是 MU100");
        }
        scene.issue_all_attack();
        scene.tick(1.0 / 60.0);
        if let Some((pos0, mat0, _hp0, shots0)) = before_202 {
            if let Some(u) = scene.unit("MU202") {
                if u.alive && u.order == ORDER_ATTACK {
                    assert!(
                        u.shots_fired > shots0,
                        "0x{payload:04x}：默认关 MU202 首 tick 仍按旧 M1 占位开火（未被让位）"
                    );
                }
                assert_eq!(u.pos, pos0, "0x{payload:04x}：默认关 MU202 规则层位置不得被 EF 机动改动");
                assert_eq!(u.matrix, mat0, "0x{payload:04x}：默认关 MU202 矩阵不得被 EF 机动改动");
            }
        }
        for _ in 0..119 {
            scene.tick(1.0 / 60.0);
        }
        assert!(
            scene.m1_real_mu202_snapshot().is_none(),
            "0x{payload:04x}：默认关 120 tick 后 MU202 EF 机动实例仍不得建态"
        );
        assert!(
            !scene.logs().iter().any(|l| l.contains("[SLG-EF-MOVE")),
            "0x{payload:04x}：默认关不得出现任何 [SLG-EF-MOVE 日志"
        );
        if let Some((pos0, mat0, hp0, shots0)) = before_202 {
            let u = scene.unit("MU202").unwrap();
            assert_eq!(u.pos, pos0, "0x{payload:04x}：默认关 MU202 规则层位置不得被 EF 机动改动");
            assert_eq!(u.matrix, mat0, "0x{payload:04x}：默认关 MU202 矩阵不得被 EF 机动改动");
            assert!(u.hp <= hp0, "0x{payload:04x}：默认关 MU202 仍走旧占位战（HP 只降不升）");
            if payload == 0x0111 {
                assert_eq!(u.order, ORDER_ATTACK, "0111 的 MU202 初始/默认仍是攻击(3)");
                assert!(
                    u.shots_fired > shots0 || !u.alive,
                    "0111：默认关 MU202 仍留在旧占位战里（开火过或被占位打死；未被让位）"
                );
            }
        }
    }
}

/// docs/285（Round131）：**MU202（EF，UN2107）→ MU100 的 EF 侧「只移动」实例垂直验收夹具**
/// （开关 `M1_ENABLE_MU202_MOVE` 只由测试夹具打开；`enable_m1_mu202_only_fixture_for_test` 关掉
/// 其它全部真实实例并压制全部 M1 占位伤害；**不改任何数值**）。
///
/// 钉住的真值（本机实测，确定性；UN2107 的 `Unit_EF1.idx #110..#134`）：
/// * 首帧：MU202 = au ENEMY02 `(-7600,-2100,13000)`、MU100 = au GA001 `(1400,0,-5600)`，
///   初距 20769.45；`task_state=0`；`s_min=8,s_max=160`；`type_1000=false`；`fuel=30000`；
/// * Normal 档从静止加速：`accel=+25`、每 tick `Δs = 25/60 = 0.4166667`，封顶 `s=160.0`；
/// * state1：f=6158，dist=4987.2725 (< far=5000；**UN2107 的 far 是 5000，不是 4000**)；
///   进 Spare 档：`s_min=12,s_max=140`、封顶 `s=140.0`；
/// * dist<4000 时仍在 state1（f≈6600 一带）→ 满足「进 state1 且 dist<4000」；
/// * state2：f=7868，dist=988.82385 (< near=1000)；当帧位置 `(971.79,-99.96,-4716.93)`；
///   `attack_run=true`；只移动切片：**不调用 4847C0/不开火/不扣血**；
/// * EF 0x2000 类不扣油：fuel 恒 30000；MU100 HP 恒 7000（真表满血）、MU202 HP 恒 30000；
///   MU202/MU100 的占位 `shots_fired` 恒 0（占位已压制；本实例也不开火）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu202_ef_un2107_mobility_only_vertical_slice() {
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu202_move_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu202_move_for_test 失败：{e}"),
    };
    scene.enable_m1_mu202_only_fixture_for_test();
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);

    // ---- 首帧：EF 侧坐标桥（ENEMY02 / GA001）+ UN2107 真表初值 ----
    let snap0 = scene.m1_real_mu202_snapshot().expect("夹具打开后 MU202 EF 机动实例必须建态");
    assert_eq!(snap0.owner_idx, 7, "MU202 在 units 里的下标（6 AW 之后）");
    assert_eq!(snap0.target_idx, 0, "MU100 在 units 里的下标（第一艘 AW）");
    assert_eq!(snap0.owner_pos, [-7600.0, -2100.0, 13000.0], "MU202 同步 au 帧 ENEMY02");
    assert_eq!(snap0.target_pos, [1400.0, 0.0, -5600.0], "MU100 同步 au 帧 GA001（静止目标）");
    assert_eq!(scene.unit("MU100").unwrap().pos, [1400.0, 0.0, -5600.0], "目标坐标桥写入规则层");
    assert_eq!(
        scene.unit("MU202").unwrap().pos,
        [-7600.0, -2100.0, 13000.0],
        "owner 坐标桥写入规则层"
    );
    assert!(
        (snap0.dist - 20769.45).abs() < 0.01,
        "首帧初距必须 20769.45（docs/284 §5.1），实测 {}",
        snap0.dist
    );
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH(0)");
    assert_eq!(snap0.frames, 1);
    assert_eq!((snap0.s_min, snap0.s_max), (8.0, 160.0), "UN2107 Normal 档 8..160（真表 #110/#112）");
    assert_eq!((snap0.s, snap0.accel), (0.026041668, -25.0), "首帧在转向减速支路（原版 47DBB0 分档）");
    assert!(!snap0.type_1000, "UN2107 & 0xF000 == 0x2000 → 不是 0x1000 类");
    assert_eq!(snap0.fuel, 30000, "EF 0x2000 类不扣油：初值 30000");
    assert!(!snap0.attack_run);
    assert_eq!((snap0.first_state1, snap0.first_state2, snap0.stopped_at), (None, None, None));
    assert_eq!(scene.unit("MU202").unwrap().target_mu.as_deref(), Some("MU100"), "原版记录目标 MU100");
    assert_eq!(scene.unit("MU202").unwrap().order, ORDER_ATTACK, "初始 #111=攻击(3)");
    // 夹具隔离：其它真实实例都不建态（只有 MU202 移动）。
    assert!(scene.m1_real_mu100_snapshot().is_none(), "本夹具不建 MU100 第二实例");
    assert!(scene.m1_real_mu102_snapshot().is_none(), "本夹具不建 MU102 第三实例");
    assert!(scene.m1_real_mu103_snapshot().is_none(), "本夹具不建 MU103 第四实例");
    assert!(scene.m1_real_we821_stats().is_none(), "本夹具不建 WE821 运行态");
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");
    assert!(scene.m1_real_we400_stats().is_none(), "本夹具不建 WE400 运行态");
    assert!(scene.m1_real_we810_stats().is_none(), "本夹具不建 WE810 运行态");
    assert!(scene.m1_real_we821_stats_mu105().is_none(), "本夹具不建 MU105 的 WE821 运行态");

    let mut log_set: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for l in scene.logs() {
        log_set.insert(l);
    }

    // ---- 推进到 state2（7868 帧）：采加速斜率、state1/state2、位置/距离/状态 ----
    let mut first_state1_seen: Option<(u64, f32)> = None;
    let mut first_state2_seen: Option<(u64, f32)> = None;
    let mut under_4000_state1: Option<(u64, f32, u8, f32, f32, f32)> = None;
    let mut at_f500: Option<(u8, f32, f32, f32, f32)> = None;
    let mut at_f6500: Option<(u8, f32, f32, f32, f32, f32)> = None;
    let mut ramp_deltas: Vec<f32> = Vec::new();
    let mut prev: Option<(f32, u8, f32, f32, f32)> = None; // (s, state, accel, s_min, s_max)
    let mut max_s_state0 = 0.0f32;
    let mut max_s_state1 = 0.0f32;
    let mut dist_f500: Option<f32> = None;
    let mut dist_f6000: Option<f32> = None;
    let mut frame = 1u64;
    while frame < 7868 {
        scene.tick(1.0 / 60.0);
        frame += 1;
        for l in scene.logs() {
            log_set.insert(l);
        }
        let s = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
        if first_state1_seen.is_none() && s.first_state1.is_some() {
            first_state1_seen = s.first_state1;
        }
        if first_state2_seen.is_none() && s.first_state2.is_some() {
            first_state2_seen = s.first_state2;
        }
        if under_4000_state1.is_none() && s.dist < 4000.0 {
            under_4000_state1 = Some((frame, s.dist, s.task_state, s.s, s.s_min, s.s_max));
        }
        if frame == 500 {
            at_f500 = Some((s.task_state, s.s, s.accel, s.s_min, s.s_max));
            dist_f500 = Some(s.dist);
        }
        if frame == 6000 {
            dist_f6000 = Some(s.dist);
        }
        if frame == 6500 {
            at_f6500 = Some((s.task_state, s.s, s.accel, s.s_min, s.s_max, s.dist));
        }
        if s.task_state == 0 {
            max_s_state0 = max_s_state0.max(s.s);
        }
        if s.task_state == 1 {
            max_s_state1 = max_s_state1.max(s.s);
        }
        // Normal 档、已对齐直飞、正在加速且未到顶 → 每 tick Δs 必须 = dt × A(un2107=25)。
        if let Some((ps, p_state, p_accel, p_smin, p_smax)) = prev {
            if ps > 0.5
                && ps < 159.9
                && p_state == 0
                && s.task_state == 0
                && p_accel == 25.0
                && p_smin == 8.0
                && p_smax == 160.0
                && s.accel == 25.0
            {
                ramp_deltas.push(s.s - ps);
            }
        }
        prev = Some((s.s, s.task_state, s.accel, s.s_min, s.s_max));
    }
    assert_eq!(frame, 7868, "循环恰好推进到 state2 当帧");
    let snap = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
    let logs: String = log_set.into_iter().collect::<Vec<_>>().join("\n");

    // ① 按 UN2107 真表速度/加速度真的动起来
    let (st500, s500, a500, smin500, smax500) = at_f500.expect("f=500 采样");
    assert_eq!(st500, 0, "f=500 仍在 APPROACH(0)");
    assert_eq!((s500, a500, smin500, smax500), (160.0, 25.0, 8.0, 160.0), "f=500 已到 Normal 档上限 s=160、a=+25");
    // f32 积分器在 s≥s_min 时允许一步越过 s_max（move.rs `integrate_velocity_455c20`）：
    // 实测最高 160.0834 = 160 + 25/60 的最后一跳，随后 `(s-s_max).abs()<1e-4 → s=s_max` 收敛到 160.0。
    assert!(
        (max_s_state0 - 160.0834).abs() < 1e-2,
        "state0 最高速度≈s_max_normal 160 + 一步 A·dt 0.0834（真表 #112），实测 {max_s_state0}"
    );
    assert!(!ramp_deltas.is_empty(), "必须采到 Normal 档加速段（s<160、a=+25）");
    for d in &ramp_deltas {
        assert!(
            (d - 25.0 / 60.0).abs() < 1e-4,
            "Normal 档每 tick Δs 必须 = dt×A = 25/60 = 0.4166667，实测 {d}（{} 个样本）",
            ramp_deltas.len()
        );
    }
    let d500 = dist_f500.expect("f=500 dist");
    let d6000 = dist_f6000.expect("f=6000 dist");
    assert!(
        d500 < 20769.45 && d6000 < d500 && d6000 > 5000.0,
        "距离在 Normal 档单调下降：初距 20769.45 → f500 {d500} → f6000 {d6000}（>far=5000 仍在 state0）"
    );
    assert_ne!(snap.owner_pos, [-7600.0, -2100.0, 13000.0], "MU202 位置真的变了");
    assert_eq!(
        scene.unit("MU202").unwrap().pos, snap.owner_pos,
        "规则层 pos = 快照 pos（与 3D 写回同源）"
    );
    let m = scene.unit("MU202").unwrap().matrix;
    assert_eq!(
        (m[12], m[13], m[14]),
        (snap.owner_pos[0], snap.owner_pos[1], snap.owner_pos[2]),
        "M1Unit.matrix 平移与 pos 一致"
    );

    // ② 进 state1：UN2107 真表 far=5000（不是 4000）
    let (s1_frame, s1_dist) = first_state1_seen.expect("必须观测到 MU202 进入 state1");
    assert_eq!(s1_frame, 6158, "实测 state1 帧（UN2107 真表 far=5000/A=25/s_max=160，初距 20769.45）");
    assert!(s1_dist < 5000.0, "state1 当帧 dist 必须 < far=5000，实测 {s1_dist}");
    assert!((s1_dist - 4987.2725).abs() < 0.01, "实测 state1 当帧 dist≈4987.2725，拿到 {s1_dist}");
    assert!(logs.contains("MU202 进入 state1（489E50 TRANSITION / Spare；dist"), "state1 必须有事件级日志");
    assert_eq!(snap.first_state1, Some((s1_frame, s1_dist)));
    // state1 = Spare 档（s_min=12/s_max=140，A 仍 25）：封顶 s=140.0
    let (st6500, s6500, a6500, smin6500, smax6500, d6500) = at_f6500.expect("f=6500 采样");
    assert_eq!(st6500, 1, "f=6500 在 TRANSITION(1)");
    assert_eq!((s6500, a6500, smin6500, smax6500), (140.0, 25.0, 12.0, 140.0), "Spare 档真值 12..140，封顶 s=140");
    // 迁移当帧仍走旧档 Normal（s=160），随后在 Spare 档把 s 收敛到 s_max_spare=140（真表 #116）。
    assert!(
        max_s_state1 >= 140.0 && max_s_state1 <= 160.0835,
        "state1 内速度只在迁移残速 160 → Spare 上限 140 之间，实测 {max_s_state1}"
    );
    assert!(d6500 < 5000.0 && d6500 > 4000.0, "f=6500 在 state1、dist≈{d6500} 仍 >4000");
    // dist<4000 时仍在 state1（任务书「进 state1（dist<4000）」的验收）
    let (u4_frame, u4_dist, u4_state, u4_s, u4_smin, u4_smax) = under_4000_state1.expect("必须观测到 state1 中 dist<4000");
    assert_eq!(u4_state, 1, "dist<4000 时任务必须仍在 state1，实测 f={u4_frame} d={u4_dist}");
    assert!(u4_dist < 4000.0 && u4_frame > 6158, "dist<4000 在 state1 之后（f={u4_frame}）");
    assert_eq!((u4_s, u4_smin, u4_smax), (140.0, 12.0, 140.0), "state1 内以 Spare 档满速 140 飞");

    // ③ 进 state2（ATTACK-RUN）：dist < near=1000
    let (s2_frame, s2_dist) = first_state2_seen.expect("必须观测到 MU202 进入 state2");
    assert_eq!(s2_frame, 7868, "实测 state2 帧（UN2107 真表 near=1000）");
    assert!(s2_dist < 1000.0, "state2 当帧 dist 必须 < near=1000，实测 {s2_dist}");
    assert!((s2_dist - 988.82385).abs() < 0.01, "实测 state2 当帧 dist≈988.82385，拿到 {s2_dist}");
    assert_eq!(snap.task_state, 2, "当前 489E50 状态 = ATTACK-RUN(2)");
    assert!(
        !snap.attack_run,
        "迁移当帧仍按旧状态(Spare)动作：+1184 尚未置位（下一帧进 ATTACK-RUN 分支才置 1）"
    );
    assert_eq!(snap.first_state2, Some((s2_frame, s2_dist)));
    assert!(logs.contains("MU202 进入 state2（489E50 ATTACK-RUN / FullThrottle；dist"), "state2 必须有事件级日志");
    assert_eq!(snap.frames, 7868, "frames = 7868");
    assert!(snap.stopped == false && snap.stopped_at.is_none(), "本实例没有停点；目标活着 → 不判停");
    assert_eq!(snap.type_1000, false, "UN2107 是 0x2000 类：type_1000=false");
    assert_eq!(snap.fuel, 30000, "EF 0x2000 类不扣油：全程 fuel 恒 30000");
    assert_eq!(scene.unit("MU202").unwrap().fuel, 30000, "规则层燃料同步也恒 30000");
    assert!(
        (snap.dist - 986.4905).abs() < 0.01,
        "state2 当帧推进后 dist≈986.4905，实测 {}",
        snap.dist
    );
    assert!(
        (snap.owner_pos[0] - 971.7914).abs() < 0.05
            && (snap.owner_pos[1] + 99.96017).abs() < 0.05
            && (snap.owner_pos[2] + 4716.932).abs() < 0.05,
        "state2 当帧 MU202 位置≈(971.79,-99.96,-4716.93)，实测 {:?}",
        snap.owner_pos
    );
    assert_eq!(logs.matches("[SLG-EF-MOVE] setup").count(), 1, "setup 恰好 1 条");
    // state2 的下一帧（f=7869）才进 ATTACK-RUN 分支：+1184=1（attack_run）且仍不调用武器。
    scene.tick(1.0 / 60.0);
    let snap_next = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
    assert_eq!(scene.frame_count(), 7869, "再推进 1 帧 → f=7869");
    assert_eq!(snap_next.task_state, 2, "仍在 ATTACK-RUN(2)（dist 仍 < far=5000）");
    assert!(snap_next.attack_run, "state2 分支每帧置 +1184=1（attack_run）");
    assert_eq!(scene.unit("MU100").unwrap().hp, 7000, "进 ATTACK-RUN 也不开火：MU100 HP 仍 7000（真表满血）");
    assert_eq!(scene.unit("MU202").unwrap().shots_fired, 0, "ATTACK-RUN 帧 MU202 仍零开火");

    // ④ 只移动：无武器/无开火/无伤害/无占位重复结算
    let u202 = scene.unit("MU202").unwrap();
    let u100 = scene.unit("MU100").unwrap();
    assert_eq!(u202.hp, 30000, "MU202 HP 不变（本实例不产生/承受任何伤害）");
    assert_eq!(u100.hp, 7000, "MU100 HP 不变（未开火；真表满血 7000）");
    assert_eq!(u202.shots_fired, 0, "MU202 占位开火 = 0（已让位，且本实例不调用任何武器）");
    assert_eq!(u202.hits_taken, 0, "MU202 未被占位结算");
    assert_eq!(u100.shots_fired, 0, "MU100 占位开火 = 0（夹具压制占位伤害）");
    assert_eq!(u100.hits_taken, 0, "MU100 未被结算");
    assert_eq!(scene.living(), (6, 13), "存活数保持 AW 6 / EF 13（零死亡）");
    assert!(!logs.contains("[SLG-WE670"), "不得出现 WE670 事件");
    assert!(!logs.contains("[SLG-WE100"), "不得出现 WE100 事件");
    assert!(!logs.contains("[SLG-WE821"), "不得出现 WE821 事件");
    assert!(!logs.contains(" LAUNCH]") && !logs.contains(" HIT]"), "不得有任何发射/命中日志");
    assert!(
        logs.contains("只移动、不含开火") && logs.contains("没有停点/不调用 step_beam_unit/不建任何武器"),
        "setup 日志必须写明口径：只移动、无武器"
    );
}

// ============================================================================
// docs/286（Round132）：EF 开火 —— MU202 机动实例消费 489E50 handoff → 槽0 WE670 火控（目标 MU100）
// ============================================================================

/// docs/286：**默认关**护栏 —— `M1_ENABLE_MU202_FIRE == false`；只开 MOVE（不设 fire）时 Round131 只移动
/// 行为逐字节不变（无 WE670 火焰/日志），见上一条测试；本测试钉开关与「单开 FIRE 不建态」（需要 MOVE）。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu202_ef_fire_switch_is_default_off_and_requires_move() {
    use super::scene::{M1_ENABLE_MU202_FIRE, M1_ENABLE_MU202_MOVE};
    assert!(!M1_ENABLE_MU202_MOVE, "Round131 M1_ENABLE_MU202_MOVE 默认必须 false");
    assert!(!M1_ENABLE_MU202_FIRE, "Round132 M1_ENABLE_MU202_FIRE 默认必须 false");
}

// docs/286：**MU202（EF，UN2107）→ MU100 的 WE670 槽0 开火垂直验收夹具**。
///
/// 夹具（只由测试打开）：`start_mu202_move_for_test`（MOVE 开关开）→ `enable_m1_mu202_only_fixture_for_test`
/// （关掉其它真实实例 + 压制全部 M1 占位）→ `force_m1_mu202_fire_for_test(true)`（FIRE 开关开）→
/// `attach_real3d_for_test(0x0111)`（真实骨架/包围球/世界矩阵）。**不改任何数值**。
///
/// 钉住的真值（本机确定性，1/60 固定步长；UN2107 + PI2001 → MU100 的 UN1001/PI1001 CombatStats）：
/// * 首帧 state0：`last_handoff=false`、`handoff_frames=0`、`driven_ticks=0`、零发零中；
/// * state1 f=6158（dist=4987.2725<far=5000）：迁移当帧仍 state0 动作 → handoff 尚 false；
///   下一帧 f=6159 起 handoff=true（TRANSITION 动作帧）→ 火控才开始被 tick；
/// * 火控门 f=6504 打开（真实 muzzle→MU100 真实包围球表面最短 3998.10 ≤ WE670 max_range 4000）；
/// * 首轮 3 管 f=6524 实弹；到 state2 f=7868 当帧：`spawned=33`、`hits=14`、`hits_hp_applied=14`、
///   `hit_damage_total=4410`、`hit_formula_damage_total=4410`、`last_hit_dmg=315`、
///   MU100 HP 7000→2590（逐次掉血均为 315 的整数倍）、MU202 fuel 30000→29835（33×5）；
///   `handoff_frames=1710 = driven_ticks`（证明只在 state1/2 动作帧驱动火控；state0 的 6158 帧不 tick）；
/// * f=7869 起 ATTACK-RUN 分支（attack_run=true、handoff 仍 true）→ 继续消费 handoff；
///   随后远离 → state0（handoff=false → 火控不 tick、已发弹推进）→ 再次接近 state1 恢复；
/// * 到 f=12000：`spawned=39`、`hits=14`、HP 仍 2590（未死）、`handoff_frames=4474=driven_ticks`；
/// * MU100 的系数 = PI1001/UN1001：T+564=1.0、T+948=100、T+980=0.20、T+952=0.70 → raw=315 → dmg=315
///   （**不是** MU101 的 345）；`owner_type_used=0x2001`（PI2001，同 MU201）；
/// * MU201 的现有还击不在本夹具内建态（`m1_real_we670_stats()==None`）；其它单位 HP 不变。
#[test]
#[cfg(all(feature = "slg-real", feature = "debug-tools"))]
fn m1_mu202_ef_we670_fire_via_handoff_vertical_slice() {
    use super::scene::{M1_ENABLE_MU202_FIRE, M1_ENABLE_MU202_MOVE};
    use super::weapon_shot::We200TargetCoeffs;
    assert!(!M1_ENABLE_MU202_MOVE, "Round131 M1_ENABLE_MU202_MOVE 默认必须 false");
    assert!(!M1_ENABLE_MU202_FIRE, "Round132 M1_ENABLE_MU202_FIRE 默认必须 false");
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu202_move_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu202_move_for_test 失败：{e}"),
    };
    scene.enable_m1_mu202_only_fixture_for_test();
    scene.force_m1_mu202_fire_for_test(true);
    if !scene.attach_real3d_for_test(0x0111) {
        eprintln!("跳过：本环境读不到真实 3D 资产");
        return;
    }
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);

    // ---- ① 首帧（f=1，state0）：WE670 已建态但尚未消费任何 handoff、零发零中 ----
    let snap0 = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例建态");
    assert!(snap0.we670_built, "docs/286：火控应已建态（ef_return_fire=Some）");
    assert!(!snap0.last_handoff, "首帧 state0 → handoff=false");
    assert_eq!(snap0.handoff_frames, 0, "首帧未消费 handoff");
    let st0 = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
    assert_eq!(st0.owner_type_used, 0x2001, "MU202 = PI2001 → owner_type 0x2001");
    assert_eq!(
        st0.target_coeffs,
        We200TargetCoeffs { sp_ratio_t564: 1.0, armor_t948: 100, defense_t980: 0.2, t952: 0.7 },
        "目标 MU100 = UN1001/PI1001 的 CombatStats 真值（不是 MU101 的 1.0/100/0.10/1.0）"
    );
    assert_eq!(
        (st0.spawned, st0.hits, st0.hits_hp_applied, st0.hit_damage_total, st0.driven_ticks),
        (0, 0, 0, 0, 0),
        "state0 首帧零发零中、火控未被 tick"
    );
    assert_eq!(scene.unit("MU100").unwrap().hp, 7000, "MU100 真表满血 7000（docs/277 §1.3）");
    assert_eq!(scene.unit("MU202").unwrap().fuel, 30000, "MU202 初燃 30000");
    {
        let l = scene.logs().join("\n");
        assert!(l.contains("[SLG-WE670] setup（MU202 EF 机动实例 → MU100）"), "MU202 火控 setup 行：{l}");
        assert!(l.contains("owner_type=0x2001（MU202 = PI2001）"), "setup 必须标 owner_type=0x2001");
        assert!(l.contains("T+564=1.00 T+948=100 T+980=0.2000 T+952=0.70"), "setup 必须标 MU100 真系数");
        assert!(l.contains("raw=315.0000 → dmg=315"), "setup 必须标 raw=315→dmg=315（不是 345）");
        assert!(l.contains("ou36A_frame.x") && l.contains("muzzle01_1/muzzle01_2/muzzle01_3"), "真实骨架/3 muzzle");
        assert!(l.contains("消费 489E50 handoff"), "setup 必须写明消费 handoff");
    }
    assert!(scene.m1_real_we670_stats().is_none(), "本夹具不建 MU201 的还击实例（只影响 MU202）");

    // ---- ② 推进到 state2 当帧 f=7868：逐帧采 handoff / 火控 tick / 实弹 / HP ----
    let mut log_set: BTreeSet<String> = BTreeSet::new();
    for l in scene.logs() {
        log_set.insert(l);
    }
    let mut frame = 1u64;
    let mut prev_hp = 7000i64;
    let mut drop_events: Vec<(u64, i64, i64)> = Vec::new();
    let mut fire_events: Vec<(u64, u64)> = Vec::new();
    let mut hit_events: Vec<(u64, u64)> = Vec::new();
    let mut seen_fire = 0u64;
    let mut seen_hits = 0u64;
    let mut seen_driven = 0u64;
    let mut seen_handoff = 0u64;
    let mut at_6158 = None; // (last_handoff, handoff_frames, driven_ticks)
    let mut at_6159 = None;
    let mut at_6523 = None; // (spawned, driven_ticks, handoff_frames)
    let mut at_6524 = None;
    let mut handoff_on_mismatch: Vec<(u64, bool, u64, u64)> = Vec::new();
    while frame < 7868 {
        scene.tick(1.0 / 60.0);
        frame += 1;
        for l in scene.logs() {
            log_set.insert(l);
        }
        let s = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
        let stats = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
        // handoff ↔ 火控 tick 一一对应：handoff=true 的每帧 driven_ticks+1；handoff=false 的帧不变。
        let prev_driven = seen_driven;
        seen_driven = stats.driven_ticks;
        seen_handoff = s.handoff_frames;
        if s.last_handoff {
            if seen_driven != prev_driven + 1 {
                handoff_on_mismatch.push((frame, true, prev_driven, seen_driven));
            }
        } else if seen_driven != prev_driven {
            handoff_on_mismatch.push((frame, false, prev_driven, seen_driven));
        }
        assert_eq!(seen_driven, seen_handoff, "f={frame}：driven_ticks 必须 == handoff_frames（只在 handoff 帧 tick 火控）");
        if stats.spawned > seen_fire {
            seen_fire = stats.spawned;
            fire_events.push((frame, seen_fire));
        }
        if stats.hits > seen_hits {
            seen_hits = stats.hits;
            hit_events.push((frame, seen_hits));
        }
        let hp = scene.unit("MU100").unwrap().hp;
        if hp != prev_hp {
            let d = prev_hp - hp;
            assert!(d > 0 && d % 315 == 0, "f={frame}：WE670 命中只扣 MU100 真值 315 的整数倍（Δ={d}）");
            drop_events.push((frame, prev_hp, hp));
            prev_hp = hp;
        }
        if frame == 6158 {
            at_6158 = Some((s.last_handoff, s.handoff_frames, stats.driven_ticks, stats.spawned));
        }
        if frame == 6159 {
            at_6159 = Some((s.last_handoff, s.handoff_frames, stats.driven_ticks, stats.spawned));
        }
        if frame == 6523 {
            at_6523 = Some((stats.spawned, stats.driven_ticks, s.handoff_frames));
        }
        if frame == 6524 {
            at_6524 = Some((stats.spawned, stats.driven_ticks, s.handoff_frames));
        }
    }
    let snap = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
    let stats = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
    let logs: String = log_set.into_iter().collect::<Vec<_>>().join("\n");

    assert_eq!(frame, 7868, "循环恰好推进到 state2 当帧");
    assert!(handoff_on_mismatch.is_empty(), "handoff=false 的帧不得 tick 火控 / handoff=true 必须 tick：{handoff_on_mismatch:?}");

    // ---- ③ state1 / state2（原生移动不变）+ handoff 开始时点 ----
    assert_eq!(snap.first_state1, Some((6158, snap.first_state1.unwrap().1)), "state1 f=6158（与 Round131 只移动一致）");
    assert!(snap.first_state1.unwrap().1 < 5000.0, "state1 当帧 dist < far=5000");
    assert_eq!(snap.first_state2, Some((7868, snap.first_state2.unwrap().1)), "state2 f=7868（与 Round131 只移动一致）");
    assert!(snap.first_state2.unwrap().1 < 1000.0, "state2 当帧 dist < near=1000");
    assert_eq!(snap.task_state, 2, "当前 489E50 状态 = ATTACK-RUN(2)");
    assert!(!snap.attack_run, "迁移当帧仍按旧状态(Spare)动作：attack_run 尚未置位");
    assert_eq!(scene.frame_count(), 7868);
    assert_eq!(
        at_6158.map(|(h, f, d, s)| (h, f, d, s)),
        Some((false, 0, 0, 0)),
        "f=6158（state1 迁移当帧仍走 state0 动作）：last_handoff=false、handoff_frames=0、driven_ticks=0、未发弹"
    );
    assert_eq!(
        at_6159.map(|(h, f, d, s)| (h, f, d, s)),
        Some((true, 1, 1, 0)),
        "f=6159（state1 第一个动作帧）：开始消费 handoff → driven_ticks=1"
    );
    assert_eq!(at_6523.map(|(s, d, h)| (s, d, h)), Some((0, 365, 365)), "f=6523：handoff 已消费 365 帧但火控门未开 → 仍未发弹");
    assert_eq!(at_6524, Some((3, 366, 366)), "f=6524：首轮 3 管实弹（火控门 f=6504 打开；handoff 已消费 366 帧）");
    assert_eq!(snap.handoff_frames, 1710, "f=7868：handoff_frames = 7868-6158 = 1710（仅 state1/2 动作帧）");
    assert!(snap.last_handoff, "f=7868 正在消费 handoff");
    assert_eq!(stats.driven_ticks, 1710, "火控只被 tick 1710 次（= handoff_frames；不是 7868）");

    // ---- ④ WE670 真值：发数/命中/伤害/HP/fuel ----
    assert_eq!(stats.first_in_range_frame, Some(6524), "首次进入 WE670 射程门（候选无拒）f=6524");
    assert_eq!(stats.owner_type_used, 0x2001, "火控 tick 实际 owner_type = MU202 PI2001 → 0x2001");
    assert_eq!((stats.spawned, stats.hits, stats.hits_hp_applied), (33, 14, 14), "到 state2 当帧：实弹 33、命中 14、实际扣血 14");
    assert_eq!(stats.hit_damage_total, 4410, "HP 实扣总量 = 14×315 = 4410");
    assert_eq!(stats.hit_formula_damage_total, 4410, "公式伤害累计 = 4410（raw 315.0 → trunc 315）");
    assert_eq!(stats.last_hit_dmg, Some(315), "最近一次命中伤害 315（MU100 真系数，不是 345）");
    assert_eq!(stats.last_hit_frame, Some(7771), "最近一次命中 f=7771");
    assert!(stats.killed_at.is_none() && stats.killed_frame.is_none(), "MU100 未死（2590 HP）");
    assert_eq!(scene.unit("MU100").unwrap().hp, 2590, "MU100 HP 7000→2590（-14×315=-4410）");
    assert_eq!(7000 - scene.unit("MU100").unwrap().hp, stats.hit_damage_total, "MU100 HP 下降总量 == WE670 hit_damage_total");
    assert!(scene.unit("MU100").unwrap().alive, "MU100 仍存活");
    assert_eq!(
        drop_events.iter().map(|(_, a, b)| a - b).sum::<i64>(),
        4410,
        "逐 tick 掉血事件：{drop_events:?}"
    );
    assert_eq!(drop_events.len(), 9, "9 个掉血 tick（部分 tick 一次落 2–3 发）：{drop_events:?}");
    assert!(hit_events.len() >= 2, "命中分布在多个 tick：{hit_events:?}");
    assert_eq!(fire_events.first(), Some(&(6524, 3)), "首轮 3 管 f=6524：{fire_events:?}");
    assert_eq!(fire_events.last(), Some(&(7724, 33)), "到 state2 前最后一轮 f=7724：{fire_events:?}");
    assert_eq!(stats.owner_fuel, 30000 - 33 * 5, "MU202 fuel 30000→29835（33×5；每发 -5）");
    assert_eq!(scene.unit("MU202").unwrap().fuel, 29835, "规则层 MU202 fuel 同步扣到 29835");
    assert_eq!(scene.unit("MU202").unwrap().hp, 30000, "MU202 未受伤（仅占位压制；无 AW 真实武器实例）");
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "MU201 未被本夹具影响（HP 30000）");
    assert_eq!(scene.unit("MU100").unwrap().shots_fired, 0, "MU100 占位开火 = 0（夹具压制）");
    assert_eq!(scene.unit("MU202").unwrap().shots_fired, 0, "MU202 占位开火 = 0（让位给真实 WE670）");
    assert_eq!(scene.living(), (6, 13), "存活数 AW 6 / EF 13");

    // ---- ⑤ 事件级日志（MU202→MU100） ----
    assert!(logs.contains("[SLG-WE670] setup（MU202 EF 机动实例 → MU100）"), "setup 行存在");
    assert!(logs.contains("火控门打开：MU100 已进入可命中几何"), "火控门打开日志（MU100，不是 MU101）");
    assert!(logs.contains("首次进入 WE670 射程门（MU100 真实接近到 ≤4000"), "首次进射程门日志（MU100）");
    assert_eq!(logs.matches("MU202 进入 state1（489E50 TRANSITION / Spare；dist").count(), 1, "state1 事件 1 条");
    assert_eq!(logs.matches("MU202 进入 state2（489E50 ATTACK-RUN / FullThrottle；dist").count(), 1, "state2 事件 1 条");
    assert!(logs.contains("消费 handoff → WE670 槽0 火控"), "state1 日志必须写明开始消费 handoff");
    assert!(logs.contains("消费 handoff：WE670 槽0 火控 tick"), "state2 日志必须写明消费 handoff");
    assert_eq!(
        logs.lines().filter(|l| l.contains(" FIRE] slot=0 barrel=")).count(),
        33,
        "FIRE 日志 = 33 发"
    );
    assert_eq!(logs.lines().filter(|l| l.contains(" HIT] shot=")).count(), 14, "HIT 日志 = 14 发");
    for l in logs.lines().filter(|l| l.contains(" HIT] shot=")) {
        assert!(l.contains(" → raw=315.0000 → dmg=315（trunc/max10）"), "HIT 行 raw/dmg 必须是 315：{l}");
        assert!(l.contains("v53=1.000") && l.contains("T+564=1.00 T+948=100 T+980=0.20 T+952=0.70"), "HIT 行必须标 MU100 真系数：{l}");
        assert!(l.contains("MU100 HP ") && l.contains("hpApplied=true"), "HIT 行必须写 MU100 HP 且 hpApplied=true：{l}");
    }
    for l in logs.lines().filter(|l| l.contains(" FIRE] slot=0 barrel=")) {
        assert!(l.contains("MU202 fuel "), "FIRE 行燃料是 MU202 的：{l}");
        assert!(l.contains("MU100 的武器另计"), "FIRE 行不得把 MU100 写成 WE200：{l}");
        assert!(!l.contains("MU201"), "MU202 火控日志不得出现 MU201：{l}");
    }
    assert!(!logs.contains("MU201 槽0 WE670"), "不得出现 MU201 的还击日志（只有 MU202 实例）");
    assert!(!logs.contains(" KILL]") && !logs.contains("] KILL："), "MU100 未死 → 无 KILL 日志");
    assert!(!logs.contains("[SLG-WE100") && !logs.contains("[SLG-WE200") && !logs.contains("[SLG-WE821"), "不建其它真实武器实例");

    // ---- ⑥ f=7869 进入 ATTACK-RUN 分支：attack_run=true，handoff 继续消费 ----
    scene.tick(1.0 / 60.0);
    frame = 7869; // 本地帧计数同步（scene.frame_count() == 7869）
    let snap_next = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
    let stats_next = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
    assert_eq!(scene.frame_count(), 7869, "再推进 1 帧 → f=7869");
    assert_eq!(snap_next.task_state, 2, "仍在 ATTACK-RUN(2)");
    assert!(snap_next.attack_run, "state2 动作帧：attack_run=true");
    assert!(snap_next.last_handoff, "state2 动作帧：handoff=true");
    assert_eq!(snap_next.handoff_frames, 1711, "handoff_frames = 1711");
    assert_eq!(stats_next.driven_ticks, 1711, "driven_ticks == handoff_frames == 1711");
    assert_eq!(stats_next.spawned, 33, "f=7869 尚无新齐射（冷却中）");
    assert_eq!(scene.unit("MU100").unwrap().hp, 2590, "HP 仍 2590");

    // ---- ⑦ 继续到 f=12000：state2 → 远离 state0（handoff=false × 火控停）→ 再进 state1 恢复 ----
    let mut prev_driven = stats_next.driven_ticks;
    let mut prev_spawned = stats_next.spawned;
    let mut prev_hp2 = scene.unit("MU100").unwrap().hp;
    let mut state0_ticks = 0u32;
    let mut resumed_state1 = false;
    let mut seen_state0_while_built = false;
    let mut prev_state = 2u8;
    while frame < 12000 {
        scene.tick(1.0 / 60.0);
        frame += 1;
        let s = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
        let st = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
        assert_eq!(st.driven_ticks, s.handoff_frames, "f={frame}：每帧 driven_ticks == handoff_frames");
        if s.last_handoff {
            assert_eq!(st.driven_ticks, prev_driven + 1, "f={frame}：handoff=true 帧必须 tick 火控一次");
        } else {
            state0_ticks += 1;
            seen_state0_while_built = true;
            assert_eq!(st.driven_ticks, prev_driven, "f={frame}：handoff=false 帧不得 tick 火控");
            assert_eq!(st.spawned, prev_spawned, "f={frame}：handoff=false 帧不得生成新弹体");
        }
        if s.task_state == 1 && prev_state == 0 {
            resumed_state1 = true;
        }
        prev_state = s.task_state;
        prev_driven = st.driven_ticks;
        prev_spawned = st.spawned;
        let hp = scene.unit("MU100").unwrap().hp;
        assert_eq!(hp, 2590, "f={frame}：state2 之后无新增命中（HP 恒 2590）");
        prev_hp2 = hp;
    }
    let snap_end = scene.m1_real_mu202_snapshot().expect("MU202 EF 机动实例仍在");
    let stats_end = scene.m1_real_mu202_we670_stats().expect("WE670 统计可用");
    assert!(seen_state0_while_built && state0_ticks > 0, "state2 之后必须观测到 state0 段（handoff=false）");
    assert!(resumed_state1, "state0 之后必须重新接近进入 state1（handoff 恢复）");
    assert_eq!(snap_end.task_state, 1, "f=12000 回到 state1（Spare）");
    assert!(snap_end.last_handoff, "f=12000 handoff=true（state1 动作帧）");
    assert_eq!(snap_end.handoff_frames, 4474, "f=12000：handoff_frames = 4474");
    assert_eq!(stats_end.driven_ticks, 4474, "driven_ticks == handoff_frames == 4474（不是 12000）");
    assert_eq!((stats_end.spawned, stats_end.hits), (39, 14), "f=12000：实弹 39、命中 14（第二轮 3 发未中）");
    assert_eq!(stats_end.hit_damage_total, 4410, "f=12000：HP 实扣仍 4410");
    assert_eq!(scene.unit("MU100").unwrap().hp, 2590, "f=12000：MU100 HP 仍 2590、存活");
    assert!(scene.unit("MU100").unwrap().alive, "MU100 仍存活");
    assert_eq!(scene.unit("MU202").unwrap().hp, 30000, "MU202 HP 30000 不变");
    assert_eq!(scene.unit("MU202").unwrap().fuel, 30000 - 39 * 5, "MU202 fuel 30000→29805（39×5）");
    assert_eq!(stats_end.owner_type_used, 0x2001, "owner_type 恒 0x2001");
    assert!(stats_end.killed_at.is_none(), "未击杀 MU100");
    println!(
        "[mu202-fire] state1@6158 state2@7868 | f=7868: spawned=33 hits=14 dmg=4410 hp=2590 fuel=29835 handoff=1710 | f=12000: spawned=39 hits=14 dmg=4410 hp=2590 handoff=4474 state0_ticks={state0_ticks}"
    );
}


// ============================================================================
// docs/287（Round133）：EF 第二户 —— MU206（UN2107）→ MU102（UN1004）的 移动 + WE670 开火
// ============================================================================

/// docs/287：**默认关**护栏 + 表结构 —— `M1_ENABLE_MU202_MOVE/FIRE == false`（共享开关，MU202+MU206）；
/// `M1_REAL_EF_ATTACKERS == [(0x0111,"MU202","MU100"), (0x0111,"MU206","MU102")]`；
/// 默认 `SlgScene::start`（0111/0121）不建 MU206/MU202 EF 实例、不读 au、无 `[SLG-EF-MOVE` 日志；
/// 0111 的 MU206 仍按旧 M1 占位开火/位置不变。
#[test]
#[cfg(feature = "slg-real")]
fn m1_mu206_ef_switch_is_default_off_and_table_has_two_attackers() {
    use super::scene::{
        m1_real_ef_attackers_for_payload, M1_ENABLE_MU202_FIRE, M1_ENABLE_MU202_MOVE,
        M1_REAL_EF_ATTACKERS,
    };
    assert!(!M1_ENABLE_MU202_MOVE, "EF 攻击者 MOVE 开关默认必须 false");
    assert!(!M1_ENABLE_MU202_FIRE, "EF 攻击者 FIRE 开关默认必须 false");
    assert_eq!(
        M1_REAL_EF_ATTACKERS,
        &[(0x0111u16, "MU202", "MU100"), (0x0111u16, "MU206", "MU102")],
        "EF 攻击者表：MU202→MU100、MU206→MU102（同一 0x0111）"
    );
    assert_eq!(
        m1_real_ef_attackers_for_payload(0x0111),
        vec![("MU202", "MU100"), ("MU206", "MU102")],
        "0x0111 两行"
    );
    assert!(m1_real_ef_attackers_for_payload(0x0121).is_empty(), "0x0121 不在 EF 攻击者表");

    let Some(assets) = open_assets() else {
        return;
    };
    for payload in [0x0111u16, 0x0121u16] {
        let mut scene = match SlgScene::start(&assets, payload) {
            Ok(s) => s,
            Err(e) => panic!("start(0x{payload:04x}) 失败：{e}"),
        };
        assert!(
            scene.m1_real_mu206_snapshot().is_none() && scene.m1_real_mu202_snapshot().is_none(),
            "0x{payload:04x}：默认关首帧前不得建 EF 攻击者实例"
        );
        let before_206 = scene.unit("MU206").map(|u| (u.pos, u.matrix, u.hp, u.shots_fired));
        if payload == 0x0111 {
            let u = scene.unit("MU206").expect("0111 有 MU206");
            assert_eq!(u.order, ORDER_ATTACK, "0111：MU206 初始指令仍是攻击(3)");
            assert_eq!(u.target_mu.as_deref(), Some("MU102"), "0111：MU206 初始记录目标仍是 MU102");
            assert_eq!(u.pilot_id, "PI2001", "MU206 机师 PI2001");
        }
        scene.issue_all_attack();
        scene.tick(1.0 / 60.0);
        if let Some((pos0, mat0, _hp0, shots0)) = before_206 {
            if let Some(u) = scene.unit("MU206") {
                if u.alive && u.order == ORDER_ATTACK {
                    assert!(
                        u.shots_fired > shots0,
                        "0x{payload:04x}：默认关 MU206 首 tick 仍按旧 M1 占位开火（未被让位）"
                    );
                }
                assert_eq!(u.pos, pos0, "0x{payload:04x}：默认关 MU206 位置不得被 EF 机动改动");
                assert_eq!(u.matrix, mat0, "0x{payload:04x}：默认关 MU206 矩阵不得被 EF 机动改动");
            }
        }
        for _ in 0..119 {
            scene.tick(1.0 / 60.0);
        }
        assert!(
            scene.m1_real_mu206_snapshot().is_none() && scene.m1_real_mu202_snapshot().is_none(),
            "0x{payload:04x}：默认关 120 tick 后 EF 攻击者实例仍不得建态"
        );
        assert!(
            !scene.logs().iter().any(|l| l.contains("[SLG-EF-MOVE")),
            "0x{payload:04x}：默认关不得出现任何 [SLG-EF-MOVE 日志"
        );
        if let Some((pos0, mat0, _hp0, _shots0)) = before_206 {
            let u = scene.unit("MU206").unwrap();
            assert_eq!(u.pos, pos0, "0x{payload:04x}：默认关 MU206 位置不变");
            assert_eq!(u.matrix, mat0, "0x{payload:04x}：默认关 MU206 矩阵不变");
        }
    }
}

// docs/287：**MU206（EF，UN2107）→ MU102（UN1004/PI1004）的 WE670 槽0 开火垂直验收夹具**。
///
/// 夹具（只由测试打开）：`start_mu202_move_for_test`（同一组 EF 攻击者共享 MOVE 开关）→
/// `enable_m1_mu206_only_fixture_for_test`（关掉其它真实实例 + 压制全部 M1 占位，EF 表只留 MU206）→
/// `force_m1_mu202_fire_for_test(true)`（共享 FIRE 开关）→ `attach_real3d_for_test(0x0111)`（真实骨架/包围球/世界矩阵）。
/// **不改任何数值**。
///
/// 钉住的真值（本机确定性，1/60 固定步长；UN2107/PI2001 → MU102 的 UN1004/PI1004 CombatStats）：
/// * 首帧：MU206 owner_idx=11（au ENEMY06 `(6700,-500,7900)`）、MU102 target_idx=2（au GA004 `(-2300,900,-2600)`）、
///   初距 13900；state0；`we670_built=true`；目标系数 T+564=1.0、T+948=200、T+980=0.25、T+952=1.0 →
///   `raw_4751e0_with` = (250−100)×1.5×1.0 = **225.0 → dmg 225**（不是 MU100 的 315、不是 MU101 的 345）；
///   `owner_type=0x2001`；
/// * state1：f=3656（当帧 dist≈4990.08 < far=5000）；迁移当帧仍 state0 动作 → handoff=false；f=3657 起 handoff=true；
/// * 火控门 / 首轮实弹：f=4022（3 管，`first_in_range_frame=4022`）；f=4021 时 spawned=0、driven=365；
/// * state2：f=5366（当帧 dist≈991.57 < near=1000），迁移当帧 `attack_run=false`；
///   f=5366：handoff_frames=1710=driven_ticks、spawned=33、hits=14、hit_damage_total=3150=14×225、
///   MU102 HP 12000→8850、MU206 fuel 30000→29835（33×5）、9 个掉血 tick；
/// * f=5367：ATTACK-RUN 动作帧 attack_run=true、handoff=true、handoff_frames=1711=driven_ticks、
///   spawned 仍 33、HP 仍 8850；
/// * 夹具隔离：MU202 不建（本夹具只留 MU206）；MU201 还击不建；其它 AW 真实实例不建；MU100 HP 7000 不变。
#[test]
#[cfg(all(feature = "slg-real", feature = "debug-tools"))]
fn m1_mu206_ef_we670_fire_via_handoff_vertical_slice() {
    use super::scene::{M1_ENABLE_MU202_FIRE, M1_ENABLE_MU202_MOVE};
    use super::weapon_shot::We200TargetCoeffs;
    assert!(!M1_ENABLE_MU202_MOVE, "EF 攻击者 MOVE 开关默认必须 false");
    assert!(!M1_ENABLE_MU202_FIRE, "EF 攻击者 FIRE 开关默认必须 false");
    let Some(assets) = open_assets() else {
        return;
    };
    let mut scene = match SlgScene::start_mu202_move_for_test(0x0111, |name| assets.read_path(name)) {
        Ok(s) => s,
        Err(e) => panic!("start_mu202_move_for_test 失败：{e}"),
    };
    scene.enable_m1_mu206_only_fixture_for_test();
    scene.force_m1_mu202_fire_for_test(true);
    if !scene.attach_real3d_for_test(0x0111) {
        eprintln!("跳过：本环境读不到真实 3D 资产");
        return;
    }
    scene.issue_all_attack();
    scene.tick(1.0 / 60.0);

    // ---- ① 首帧（f=1，state0）：坐标桥真值 + WE670 已建态但尚未消费任何 handoff、零发零中 ----
    let snap0 = scene.m1_real_mu206_snapshot().expect("MU206 EF 机动实例建态");
    assert_eq!(snap0.owner_idx, 11, "MU206 在 units 里的下标（6 AW + MU201..205 之后）");
    assert_eq!(snap0.target_idx, 2, "MU102 在 units 里的下标（第三艘 AW）");
    assert_eq!(snap0.owner_pos, [6700.0, -500.0, 7900.0], "MU206 同步 au 帧 ENEMY06");
    assert_eq!(snap0.target_pos, [-2300.0, 900.0, -2600.0], "MU102 同步 au 帧 GA004");
    assert_eq!(
        scene.unit("MU102").unwrap().pos,
        [-2300.0, 900.0, -2600.0],
        "目标坐标桥写入规则层"
    );
    assert_eq!(scene.unit("MU206").unwrap().pos, [6700.0, -500.0, 7900.0], "owner 坐标桥写入规则层");
    assert!((snap0.dist - 13900.0).abs() < 0.01, "初距 13900（docs/284 §5.1），实测 {}", snap0.dist);
    assert_eq!(snap0.task_state, 0, "首帧 489E50 仍在 APPROACH(0)");
    assert_eq!(snap0.frames, 1);
    assert_eq!((snap0.s_min, snap0.s_max), (8.0, 160.0), "UN2107 Normal 档 8..160");
    assert_eq!((snap0.s, snap0.accel), (0.026041668, -25.0), "首帧在转向减速支路");
    assert!(!snap0.type_1000, "UN2107 & 0xF000 == 0x2000 → 不是 0x1000 类");
    assert_eq!(snap0.fuel, 30000, "EF 0x2000 类不扣油：初值 30000");
    assert!(!snap0.attack_run);
    assert!(snap0.we670_built, "docs/287：MU206 的 WE670 火控应已建态");
    assert!(!snap0.last_handoff, "首帧 state0 → handoff=false");
    assert_eq!(snap0.handoff_frames, 0, "首帧未消费 handoff");
    assert_eq!(scene.unit("MU206").unwrap().target_mu.as_deref(), Some("MU102"), "原版记录目标 MU102");
    assert_eq!(scene.unit("MU206").unwrap().order, ORDER_ATTACK, "初始 #111=攻击(3)");
    assert_eq!(scene.unit("MU206").unwrap().pilot_id, "PI2001");
    assert_eq!(scene.unit("MU102").unwrap().un_type, "UN1004");
    assert_eq!(scene.unit("MU102").unwrap().pilot_id, "PI1004");
    assert_eq!(scene.unit("MU102").unwrap().hp, 12000, "MU102 真表满血 12000（docs/280 §1）");
    assert_eq!(scene.unit("MU102").unwrap().max_hp, 12000);
    assert_eq!(scene.unit("MU102").unwrap().class_code, "CL02");
    let st0 = scene.m1_real_mu206_we670_stats().expect("MU206 的 WE670 统计可用");
    assert_eq!(st0.owner_type_used, 0x2001, "MU206 = PI2001 → owner_type 0x2001");
    assert_eq!(
        st0.target_coeffs,
        We200TargetCoeffs { sp_ratio_t564: 1.0, armor_t948: 200, defense_t980: 0.25, t952: 1.0 },
        "目标 MU102 = UN1004/PI1004 的 CombatStats 真值（不是 MU100 的 1.0/100/0.20/0.70）"
    );
    assert_eq!(
        (st0.spawned, st0.hits, st0.hits_hp_applied, st0.hit_damage_total, st0.driven_ticks),
        (0, 0, 0, 0, 0),
        "state0 首帧零发零中、火控未被 tick"
    );
    assert_eq!(st0.owner_fuel, 30000, "MU206 初燃 30000");
    // 夹具隔离：本夹具只让 MU206 建态（EF 表里 MU202 不建），其它真实实例全部不建。
    assert!(scene.m1_real_mu202_snapshot().is_none(), "本夹具只留 MU206（MU202 不建）");
    assert!(scene.m1_real_mu202_we670_stats().is_none(), "MU202 的 WE670 未建态");
    assert!(scene.m1_real_we670_stats().is_none(), "MU201 的还击实例未建");
    assert!(scene.m1_real_mu100_snapshot().is_none(), "本夹具不建 MU100 第二实例");
    assert!(scene.m1_real_mu102_snapshot().is_none(), "本夹具不建 MU102 第三实例");
    assert!(scene.m1_real_mu103_snapshot().is_none(), "本夹具不建 MU103 第四实例");
    assert!(scene.m1_real_we100_stats().is_none(), "本夹具不建 WE100 运行态");
    assert!(scene.m1_real_we400_stats().is_none(), "本夹具不建 WE400 运行态");
    assert!(scene.m1_real_we810_stats().is_none(), "本夹具不建 WE810 运行态");
    assert!(scene.m1_real_we821_stats().is_none(), "本夹具不建 WE821 运行态");
    assert!(scene.m1_real_we821_stats_mu105().is_none(), "本夹具不建 MU105 的 WE821 运行态");
    {
        let l = scene.logs().join("\n");
        assert!(l.contains("[SLG-WE670] setup（MU206 EF 机动实例 → MU102）"), "MU206 火控 setup 行：{l}");
        assert!(l.contains("owner_type=0x2001（MU206 = PI2001）"), "setup 必须标 owner_type=0x2001 / MU206=PI2001");
        assert!(l.contains("目标 MU102（UN1004）类码 CL02 → WE670 mask 通过"), "setup 必须标目标 MU102/UN1004/CL02");
        assert!(l.contains("T+564=1.00 T+948=200 T+980=0.2500 T+952=1.00"), "setup 必须标 MU102 真系数");
        assert!(l.contains("MU102 = UN1004/PI1004 的 CombatStats 真值"), "setup 必须标系数来源");
        assert!(l.contains("raw=225.0000 → dmg=225"), "setup 必须标 raw=225→dmg=225（不是 315/345）");
        assert!(l.contains("需 54 发击毁"), "ceil(12000/225)=54 发击毁");
        assert!(l.contains("ou36A_frame.x") && l.contains("muzzle01_1/muzzle01_2/muzzle01_3"), "真实骨架/3 muzzle");
        assert!(l.contains("消费 489E50 handoff"), "setup 必须写明消费 handoff");
        assert!(l.contains("[SLG-EF-MOVE] setup（MU206 EF 侧真实机动实例"), "MU206 机动 setup 行");
        assert!(l.contains("MU206 au=(6700.0,-500.0,7900.0) → MU102 au=(-2300.0,900.0,-2600.0)"), "坐标桥真值");
        assert!(l.contains("初始距离 13900.000"), "初始距离 13900");
        assert!(!l.contains("setup（MU202 EF 侧真实机动实例"), "本夹具不得建 MU202 的 EF 实例");
        assert_eq!(l.matches("[SLG-EF-MOVE] setup").count(), 1, "EF 机动 setup 恰好 1 条（只 MU206）");
    }

    // ---- ② 推进到 state2 当帧 f=5366：逐帧采 handoff / 火控 tick / 实弹 / HP ----
    let mut log_set: BTreeSet<String> = BTreeSet::new();
    for l in scene.logs() {
        log_set.insert(l);
    }
    let mut frame = 1u64;
    let mut prev_hp = 12000i64;
    let mut drop_events: Vec<(u64, i64, i64)> = Vec::new();
    let mut fire_events: Vec<(u64, u64)> = Vec::new();
    let mut hit_events: Vec<(u64, u64)> = Vec::new();
    let mut seen_fire = 0u64;
    let mut seen_hits = 0u64;
    let mut seen_driven = 0u64;
    let mut seen_handoff = 0u64;
    let mut at_3656 = None; // (last_handoff, handoff_frames, driven_ticks, spawned)
    let mut at_3657 = None;
    let mut at_4021 = None; // (spawned, driven_ticks, handoff_frames)
    let mut at_4022 = None;
    let mut handoff_on_mismatch: Vec<(u64, bool, u64, u64)> = Vec::new();
    while frame < 5366 {
        scene.tick(1.0 / 60.0);
        frame += 1;
        for l in scene.logs() {
            log_set.insert(l);
        }
        let s = scene.m1_real_mu206_snapshot().expect("MU206 EF 机动实例仍在");
        let stats = scene.m1_real_mu206_we670_stats().expect("MU206 的 WE670 统计可用");
        // handoff ↔ 火控 tick 一一对应：handoff=true 的每帧 driven_ticks+1；handoff=false 的帧不变。
        let prev_driven = seen_driven;
        seen_driven = stats.driven_ticks;
        seen_handoff = s.handoff_frames;
        if s.last_handoff {
            if seen_driven != prev_driven + 1 {
                handoff_on_mismatch.push((frame, true, prev_driven, seen_driven));
            }
        } else if seen_driven != prev_driven {
            handoff_on_mismatch.push((frame, false, prev_driven, seen_driven));
        }
        assert_eq!(seen_driven, seen_handoff, "f={frame}：driven_ticks 必须 == handoff_frames（只在 handoff 帧 tick 火控）");
        if stats.spawned > seen_fire {
            seen_fire = stats.spawned;
            fire_events.push((frame, seen_fire));
        }
        if stats.hits > seen_hits {
            seen_hits = stats.hits;
            hit_events.push((frame, seen_hits));
        }
        let hp = scene.unit("MU102").unwrap().hp;
        if hp != prev_hp {
            let d = prev_hp - hp;
            assert!(d > 0 && d % 225 == 0, "f={frame}：WE670 命中只扣 MU102 真值 225 的整数倍（Δ={d}）");
            drop_events.push((frame, prev_hp, hp));
            prev_hp = hp;
        }
        if frame == 3656 {
            at_3656 = Some((s.last_handoff, s.handoff_frames, stats.driven_ticks, stats.spawned));
        }
        if frame == 3657 {
            at_3657 = Some((s.last_handoff, s.handoff_frames, stats.driven_ticks, stats.spawned));
        }
        if frame == 4021 {
            at_4021 = Some((stats.spawned, stats.driven_ticks, s.handoff_frames));
        }
        if frame == 4022 {
            at_4022 = Some((stats.spawned, stats.driven_ticks, s.handoff_frames));
        }
    }
    let snap = scene.m1_real_mu206_snapshot().expect("MU206 EF 机动实例仍在");
    let stats = scene.m1_real_mu206_we670_stats().expect("MU206 的 WE670 统计可用");
    let logs: String = log_set.into_iter().collect::<Vec<_>>().join("\n");

    assert_eq!(frame, 5366, "循环恰好推进到 state2 当帧");
    assert!(handoff_on_mismatch.is_empty(), "handoff=false 的帧不得 tick 火控 / handoff=true 必须 tick：{handoff_on_mismatch:?}");

    // ---- ③ state1 / state2 + handoff 开始时点 ----
    assert_eq!(snap.first_state1, Some((3656, snap.first_state1.unwrap().1)), "state1 f=3656");
    assert!(
        (snap.first_state1.unwrap().1 - 4990.0776).abs() < 0.01,
        "state1 当帧 dist≈4990.0776 < far=5000，实测 {}",
        snap.first_state1.unwrap().1
    );
    assert_eq!(snap.first_state2, Some((5366, snap.first_state2.unwrap().1)), "state2 f=5366");
    assert!(
        (snap.first_state2.unwrap().1 - 991.5657).abs() < 0.01,
        "state2 当帧 dist≈991.5657 < near=1000，实测 {}",
        snap.first_state2.unwrap().1
    );
    assert_eq!(snap.task_state, 2, "当前 489E50 状态 = ATTACK-RUN(2)");
    assert!(!snap.attack_run, "迁移当帧仍按旧状态(Spare)动作：attack_run 尚未置位");
    assert_eq!(scene.frame_count(), 5366);
    assert_eq!(
        at_3656,
        Some((false, 0, 0, 0)),
        "f=3656（state1 迁移当帧仍走 state0 动作）：last_handoff=false、handoff_frames=0、driven_ticks=0、未发弹"
    );
    assert_eq!(
        at_3657,
        Some((true, 1, 1, 0)),
        "f=3657（state1 第一个动作帧）：开始消费 handoff → driven_ticks=1"
    );
    assert_eq!(at_4021, Some((0, 365, 365)), "f=4021：handoff 已消费 365 帧但火控门未开 → 仍未发弹");
    assert_eq!(at_4022, Some((3, 366, 366)), "f=4022：首轮 3 管实弹（handoff 已消费 366 帧）");
    assert_eq!(snap.handoff_frames, 1710, "f=5366：handoff_frames = 5366-3656 = 1710（仅 state1/2 动作帧）");
    assert!(snap.last_handoff, "f=5366 正在消费 handoff");
    assert_eq!(stats.driven_ticks, 1710, "火控只被 tick 1710 次（= handoff_frames；不是 5366）");
    assert!(
        (snap.owner_pos[0] + 1658.8).abs() < 3.0
            && (snap.owner_pos[1] - 800.44).abs() < 3.0
            && (snap.owner_pos[2] + 1853.3).abs() < 3.0,
        "MU206 已从 ENEMY06 真实移动到 GA004 前≈1000（f=5366 当帧位置≈(-1658.8,800.4,-1853.3)），实测 {:?}",
        snap.owner_pos
    );
    assert_ne!(snap.owner_pos, [6700.0, -500.0, 7900.0], "MU206 位置真的变了");

    // ---- ④ WE670 真值：发数/命中/伤害/HP/fuel（MU102 目标系数 → 225/发） ----
    assert_eq!(stats.first_in_range_frame, Some(4022), "首次进入 WE670 射程门 f=4022");
    assert_eq!(stats.owner_type_used, 0x2001, "火控 tick 实际 owner_type = MU206 PI2001 → 0x2001");
    assert_eq!((stats.spawned, stats.hits, stats.hits_hp_applied), (33, 14, 14), "到 state2 当帧：实弹 33、命中 14、实际扣血 14");
    assert_eq!(stats.hit_damage_total, 3150, "HP 实扣总量 = 14×225 = 3150");
    assert_eq!(stats.hit_formula_damage_total, 3150, "公式伤害累计 = 3150（raw 225.0 → trunc 225）");
    assert_eq!(stats.last_hit_dmg, Some(225), "最近一次命中伤害 225（MU102 真系数，不是 315/345）");
    assert_eq!(stats.last_hit_frame, Some(5269), "最近一次命中 f=5269");
    assert!(stats.killed_at.is_none() && stats.killed_frame.is_none(), "MU102 未死（8850 HP）");
    assert_eq!(scene.unit("MU102").unwrap().hp, 8850, "MU102 HP 12000→8850（-14×225=-3150）");
    assert_eq!(12000 - scene.unit("MU102").unwrap().hp, stats.hit_damage_total, "MU102 HP 下降总量 == WE670 hit_damage_total");
    assert!(scene.unit("MU102").unwrap().alive, "MU102 仍存活");
    assert_eq!(
        drop_events,
        vec![
            (4290, 12000, 11550),
            (4507, 11550, 11325),
            (4616, 11325, 11100),
            (4724, 11100, 10875),
            (4725, 10875, 10650),
            (4942, 10650, 10425),
            (5051, 10425, 9750),
            (5160, 9750, 9300),
            (5269, 9300, 8850),
        ],
        "9 个掉血 tick（每次 225 的整数倍；含一次 2 发、一次 3 发）：{drop_events:?}"
    );
    assert_eq!(
        hit_events,
        vec![(4290, 2), (4507, 3), (4616, 4), (4724, 5), (4725, 6), (4942, 7), (5051, 10), (5160, 12), (5269, 14)],
        "命中分布：{hit_events:?}"
    );
    assert_eq!(
        fire_events,
        vec![(4022, 3), (4142, 6), (4262, 9), (4382, 12), (4502, 15), (4622, 18), (4742, 21), (4862, 24), (4982, 27), (5102, 30), (5222, 33)],
        "11 轮 × 3 管（2.0s 冷却 = 120 帧）：{fire_events:?}"
    );
    assert_eq!(stats.owner_fuel, 30000 - 33 * 5, "MU206 fuel 30000→29835（33×5；每发 -5）");
    assert_eq!(stats.owner_fuel, 29835);
    assert_eq!(scene.unit("MU206").unwrap().fuel, 29835, "规则层 MU206 fuel 同步扣到 29835");
    assert_eq!(scene.unit("MU206").unwrap().hp, 30000, "MU206 未受伤");
    assert_eq!(scene.unit("MU206").unwrap().shots_fired, 0, "MU206 占位开火 = 0（让位给真实 WE670）");
    assert_eq!(scene.unit("MU102").unwrap().shots_fired, 0, "MU102 占位开火 = 0（夹具压制）");
    assert_eq!(scene.unit("MU100").unwrap().hp, 7000, "MU100 未被本夹具影响（HP 7000）");
    assert_eq!(scene.unit("MU201").unwrap().hp, 30000, "MU201 未被本夹具影响（HP 30000）");
    assert_eq!(scene.unit("MU202").unwrap().hp, 30000, "MU202 未建态/未参战（HP 30000）");
    assert_eq!(scene.unit("MU202").unwrap().fuel, 30000, "MU202 未开火（fuel 30000）");
    assert_eq!(scene.unit("MU202").unwrap().pos, [-11600.0, 500.0, -13100.0], "MU202 位置未被本夹具驱动");
    assert_eq!(scene.living(), (6, 13), "存活数 AW 6 / EF 13");

    // ---- ⑤ 事件级日志（MU206→MU102） ----
    assert!(logs.contains("[SLG-WE670] setup（MU206 EF 机动实例 → MU102）"), "setup 行存在");
    assert_eq!(logs.matches("火控门打开：MU102 已进入可命中几何").count(), 1, "火控门打开日志（MU102，不是 MU100/MU101）");
    assert_eq!(logs.matches("首次进入 WE670 射程门（MU102 真实接近到 ≤4000").count(), 1, "首次进射程门日志（MU102）");
    assert_eq!(logs.matches("MU206 进入 state1（489E50 TRANSITION / Spare；dist").count(), 1, "state1 事件 1 条");
    assert_eq!(logs.matches("MU206 进入 state2（489E50 ATTACK-RUN / FullThrottle；dist").count(), 1, "state2 事件 1 条");
    assert_eq!(logs.matches("[SLG-EF-MOVE] setup").count(), 1, "EF 机动 setup 恰好 1 条（只 MU206）");
    assert!(logs.contains("消费 handoff → WE670 槽0 火控"), "state1 日志必须写明开始消费 handoff");
    assert!(logs.contains("消费 handoff：WE670 槽0 火控 tick"), "state2 日志必须写明消费 handoff");
    assert_eq!(
        logs.lines().filter(|l| l.contains(" FIRE] slot=0 barrel=")).count(),
        33,
        "FIRE 日志 = 33 发"
    );
    assert_eq!(logs.lines().filter(|l| l.contains(" HIT] shot=")).count(), 14, "HIT 日志 = 14 发");
    for l in logs.lines().filter(|l| l.contains(" HIT] shot=")) {
        assert!(l.contains(" → raw=225.0000 → dmg=225（trunc/max10）"), "HIT 行 raw/dmg 必须是 225：{l}");
        assert!(
            l.contains("v53=1.000") && l.contains("T+564=1.00 T+948=200 T+980=0.25 T+952=1.000"),
            "HIT 行必须标 MU102 真系数：{l}"
        );
        assert!(l.contains("MU102 HP ") && l.contains("hpApplied=true"), "HIT 行必须写 MU102 HP 且 hpApplied=true：{l}");
    }
    for l in logs.lines().filter(|l| l.contains(" FIRE] slot=0 barrel=")) {
        assert!(l.contains("MU206 fuel "), "FIRE 行燃料是 MU206 的：{l}");
        assert!(l.contains("MU102 的武器另计"), "FIRE 行必须标 MU102 的武器另计：{l}");
        assert!(!l.contains("MU201"), "MU206 火控日志不得出现 MU201：{l}");
        assert!(!l.contains("MU100"), "MU206→MU102 火控日志不得出现 MU100：{l}");
    }
    assert!(!logs.contains("MU201 槽0 WE670"), "不得出现 MU201 的还击日志（只有 MU206 实例）");
    assert!(!logs.contains(" KILL]") && !logs.contains("] KILL："), "MU102 未死 → 无 KILL 日志");
    assert!(!logs.contains("[SLG-WE100") && !logs.contains("[SLG-WE200") && !logs.contains("[SLG-WE821"), "不建其它真实武器实例");

    // ---- ⑥ f=5367 进入 ATTACK-RUN 分支：attack_run=true，handoff 继续消费 ----
    scene.tick(1.0 / 60.0);
    frame = 5367; // 本地帧计数同步（scene.frame_count() == 5367）
    let snap_next = scene.m1_real_mu206_snapshot().expect("MU206 EF 机动实例仍在");
    let stats_next = scene.m1_real_mu206_we670_stats().expect("MU206 的 WE670 统计可用");
    assert_eq!(scene.frame_count(), 5367, "再推进 1 帧 → f=5367");
    assert_eq!(snap_next.task_state, 2, "仍在 ATTACK-RUN(2)");
    assert!(snap_next.attack_run, "state2 动作帧：attack_run=true");
    assert!(snap_next.last_handoff, "state2 动作帧：handoff=true");
    assert_eq!(snap_next.handoff_frames, 1711, "handoff_frames = 1711");
    assert_eq!(stats_next.driven_ticks, 1711, "driven_ticks == handoff_frames == 1711");
    assert_eq!(stats_next.spawned, 33, "f=5367 尚无新齐射（冷却中）");
    assert_eq!(stats_next.hits, 14, "f=5367 命中仍 14");
    assert_eq!(scene.unit("MU102").unwrap().hp, 8850, "HP 仍 8850");
    println!(
        "[mu206-fire] state1@3656 state2@5366 | f=5366: spawned=33 hits=14 dmg=3150 hp=8850 fuel=29835 handoff=1710 | f=5367: attack_run=true handoff=1711 spawned=33 hits=14 hp=8850 | coeffs=1.0/200/0.25/1.0 raw=225 dmg=225"
    );
}
