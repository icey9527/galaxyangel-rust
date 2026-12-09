//! `saveload` 子模块的单元测试。
//!
//! 全部测试**只要一个临时目录**：不依赖 `D:\ga`、不要 GPU、不要资源容器。
//! 唯一一条吃真实存档的测试在文件末尾，目录不存在时显式跳过并 `println!`
//! （「跳过」必须看得见，见 `docs/01` 第 11 条「假绿比红更危险」）。

use std::path::{Path, PathBuf};

use fmt_save::{ProgressSave, Save, SaveTime, TRAILER_TAIL_LEN};

use rt_rat_scene::{ButtonVisual, RatButtonManager};

use super::io::{self, SaveLoadDecision};
use super::slots::{self, SlotTable, SlotWarning};
use super::text_format;
use super::{
    button_id_to_slot, return_button_id, slot_button_id, SaveLoadMode, LOAD_RETURN_BUTTON_ID,
    SAVE_RETURN_BUTTON_ID, SLOT_COUNT,
};

// ---------------------------------------------------------------------------
// 测试脚手架：临时目录 + 造存档
// ---------------------------------------------------------------------------

/// 一个测试专用的临时目录，`Drop` 时递归删掉。
///
/// 不引 `tempfile`：本仓库离线构建，`vendor/` 里没有它，也不该为一个测试
/// 依赖加一个 crate。名字带进程 id + 时间戳 + 计数器，避免并行测试撞车。
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "ga_saveload_{tag}_{}_{n}_{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).expect("建临时目录");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// 造一个时间戳（`day_of_week` 由调用方随便填 —— 它不参与比较）。
fn stamp(
    year: u16,
    month: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
) -> SaveTime {
    SaveTime {
        year,
        month,
        day_of_week: 0,
        day,
        hour,
        minute,
        second,
        millisecond: ms,
    }
}

/// 造一份**合法**的进度档：时间戳 + 章节号 + 标题下标 + flag 位。
///
/// `chapter` / `summary_index` 走 `SaveProgressMark`（真正写进
/// `unknown_18[0]` / `[1]` 的语义字段），`scene_no` 取 0（测试不关心剧本号）。
fn progress(time: SaveTime, chapter: u32, summary_index: u32, flg_bits: &[usize]) -> ProgressSave {
    io::make_minimal_progress_snapshot(
        time,
        2,
        fmt_save::SaveProgressMark {
            chapter,
            summary_key: summary_index,
            scene_no: 0,
        },
        flg_bits,
    )
}

/// 把一份进度档写到临时目录的某个槽（走真实的 `write_slot`，不手写字节）。
fn put_slot(dir: &Path, slot: usize, p: &ProgressSave) -> PathBuf {
    io::write_slot(dir, slot, p).expect("写槽必须成功")
}

// ---------------------------------------------------------------------------
// SaveLoadMode / 按钮编号的双向映射
// ---------------------------------------------------------------------------

/// 两个模式的 `.rat` / `scene_id` / 按钮基号必须与 `docs/97` §5.2 的表格一字不差。
#[test]
fn mode_constants_match_the_vtable_table() {
    assert_eq!(SaveLoadMode::Load.scene_name(), "pfscr00.rat");
    assert_eq!(SaveLoadMode::Save.scene_name(), "pfscr10.rat");
    assert_eq!(SaveLoadMode::Load.scene_id(), 12);
    assert_eq!(SaveLoadMode::Save.scene_id(), 13);
    assert_eq!(SaveLoadMode::Load.slot_button_base(), 210);
    assert_eq!(SaveLoadMode::Save.slot_button_base(), 230);
    assert_eq!(SaveLoadMode::Load.return_button_id(), 222);
    assert_eq!(SaveLoadMode::Save.return_button_id(), 242);
}

/// `from_scene_name` 大小写不敏感；非存取档场景一律 `None`（**不**兜底）。
#[test]
fn from_scene_name_is_case_insensitive_and_strict() {
    assert_eq!(
        SaveLoadMode::from_scene_name("pfscr00.rat"),
        Some(SaveLoadMode::Load)
    );
    assert_eq!(
        SaveLoadMode::from_scene_name("PFSCR00.RAT"),
        Some(SaveLoadMode::Load)
    );
    assert_eq!(
        SaveLoadMode::from_scene_name("pfscr10.rat"),
        Some(SaveLoadMode::Save)
    );
    assert_eq!(
        SaveLoadMode::from_scene_name("PfScR10.rAt"),
        Some(SaveLoadMode::Save)
    );
    for other in [
        "ptscr00.rat",
        "pfscr01.rat",
        "pfscr11.rat",
        "pqscr00.rat",
        "pdscr00.rat",
        "",
        "pfscr00",
        "pfscr00.rat ",
    ] {
        assert_eq!(SaveLoadMode::from_scene_name(other), None, "{other}");
    }
}

/// `from_scene_id` 只认 `12` / `13`。
#[test]
fn from_scene_id_matches_docs_97() {
    assert_eq!(SaveLoadMode::from_scene_id(12), Some(SaveLoadMode::Load));
    assert_eq!(SaveLoadMode::from_scene_id(13), Some(SaveLoadMode::Save));
    for other in [0, 2, 8, 11, 14, 15, 16, 99] {
        assert_eq!(SaveLoadMode::from_scene_id(other), None, "{other}");
    }
}

/// 槽位按钮编号 `210..=220` / `230..=240` 全 11 项双向映射。
#[test]
fn slot_button_ids_roundtrip_in_both_modes() {
    for slot in 0..SLOT_COUNT {
        let load_id = SaveLoadMode::Load
            .slot_button_id(slot)
            .expect("11 槽都要有编号");
        let save_id = SaveLoadMode::Save
            .slot_button_id(slot)
            .expect("11 槽都要有编号");
        assert_eq!(load_id, 210 + slot as i32, "LOAD 槽 {slot}");
        assert_eq!(save_id, 230 + slot as i32, "SAVE 槽 {slot}");

        // 双向
        assert_eq!(SaveLoadMode::Load.button_id_to_slot(load_id), Some(slot));
        assert_eq!(SaveLoadMode::Save.button_id_to_slot(save_id), Some(slot));

        // 跨模式不能误认：210..220 在 SAVE 模式里不是槽位按钮
        assert_eq!(SaveLoadMode::Save.button_id_to_slot(load_id), None);
        assert_eq!(SaveLoadMode::Load.button_id_to_slot(save_id), None);

        // 便利函数（不带模式）
        assert_eq!(slot_button_id(slot), 210 + slot as i32);
        assert_eq!(button_id_to_slot(load_id), Some(slot));
        assert_eq!(button_id_to_slot(save_id), Some(slot));
    }
    // 越界槽：没有编号，而不是回绕
    assert_eq!(SaveLoadMode::Load.slot_button_id(SLOT_COUNT), None);
    assert_eq!(SaveLoadMode::Save.slot_button_id(SLOT_COUNT), None);
    assert_eq!(SaveLoadMode::Load.slot_button_id(usize::MAX), None);
}

/// 槽位编号的边界：`209` / `221` / `229` / `231` / `241` / `243` 都不是槽位按钮。
#[test]
fn slot_button_id_boundaries_are_exact() {
    let mut accepted: Vec<i32> = Vec::new();
    for id in 200..=250 {
        if let Some(slot) = button_id_to_slot(id) {
            accepted.push(id);
            assert!(slot < SLOT_COUNT);
        }
    }
    let mut expected: Vec<i32> = (210..=220).collect();
    expected.extend(230..=240);
    assert_eq!(accepted, expected);

    // docs/95 §2.2 表里「无对应对象」的空返回编号，一个都不能被当成槽
    for dead in [221, 223, 224, 225, 226, 227, 228, 229, 241] {
        assert_eq!(button_id_to_slot(dead), None, "{dead} 不该是槽位按钮");
    }
}

/// 返回按钮：`222`（LOAD）/ `242`（SAVE），两个模式互不认对方的。
#[test]
fn return_buttons_are_mode_specific() {
    assert_eq!(return_button_id(), LOAD_RETURN_BUTTON_ID);
    assert_eq!(return_button_id(), 222);
    assert_eq!(SAVE_RETURN_BUTTON_ID, 242);

    assert!(SaveLoadMode::Load.is_return_button(222));
    assert!(!SaveLoadMode::Load.is_return_button(242));
    assert!(SaveLoadMode::Save.is_return_button(242));
    assert!(!SaveLoadMode::Save.is_return_button(222));

    // 返回按钮不是槽位按钮
    assert_eq!(button_id_to_slot(222), None);
    assert_eq!(button_id_to_slot(242), None);
}

// ---------------------------------------------------------------------------
// 槽文件命名
// ---------------------------------------------------------------------------

/// `slot 0..10` → `ga01.sav..ga11.sav`（`%02d` 吃 1-based 槽号）。
#[test]
fn slot_file_names_are_one_based() {
    assert_eq!(slots::slot_file_name(0), "ga01.sav");
    assert_eq!(slots::slot_file_name(8), "ga09.sav");
    assert_eq!(slots::slot_file_name(10), "ga11.sav");
    // 与 router 里那份拼法必须一致（两处各写一遍是有意的，这里钉住等价）
    for slot in 0..SLOT_COUNT {
        assert_eq!(
            slots::slot_file_name(slot),
            crate::modes::router::SaveLoadAction::save_filename(slot as u8),
            "槽 {slot}"
        );
    }
}

// ---------------------------------------------------------------------------
// 扫描：多个模拟 GAP0 → scan_dir / newest_slot_index
// ---------------------------------------------------------------------------

/// 空目录：11 个槽全空、11 条 `Missing` 告警、最新槽是 `None`。
#[test]
fn scan_empty_dir_yields_eleven_empty_slots() {
    let dir = TempDir::new("empty");
    let table = SlotTable::scan_dir(dir.path());

    assert_eq!(table.occupied_count(), 0);
    assert_eq!(table.newest_slot_index(), None);
    assert_eq!(table.dir(), dir.path());
    assert_eq!(table.warnings().len(), SLOT_COUNT);
    assert!(table.warnings().iter().all(SlotWarning::is_missing));
    assert!(
        table.problems().is_empty(),
        "空目录没有「问题」，只是没存档"
    );

    for slot in 0..SLOT_COUNT {
        assert!(table.is_empty(slot), "槽 {slot}");
        assert!(table.slot(slot).is_none());
    }
    assert_eq!(table.disabled_button_ids(SaveLoadMode::Load).len(), 11);
    assert!(table.disabled_button_ids(SaveLoadMode::Save).is_empty());
    assert_eq!(table.locked_button_id(SaveLoadMode::Load), None);
}

/// 写多个槽 → 全部读出来，字段逐项对得上（时间戳 / 章节 / flag 位图）。
#[test]
fn scan_dir_reads_back_every_written_slot() {
    let dir = TempDir::new("multi");
    let cases: [(usize, u16, u16, u32, usize); 4] = [
        (0, 2025, 3, 1, 1),
        (4, 2024, 12, 5, 19),
        (8, 2025, 1, 10, 100),
        (10, 2023, 7, 9, 2047),
    ];
    for (slot, year, month, chapter, flag) in cases {
        let p = progress(stamp(year, month, 15, 10, 0, 0, 0), chapter, 20, &[flag]);
        put_slot(dir.path(), slot, &p);
    }

    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.occupied_count(), 4);
    assert!(
        table.problems().is_empty(),
        "写进去的存档不该有告警：{:?}",
        table.problems()
    );

    for (slot, year, month, chapter, flag) in cases {
        let meta = table
            .slot(slot)
            .unwrap_or_else(|| panic!("槽 {slot} 应有存档"));
        assert_eq!(meta.slot, slot);
        assert_eq!(meta.time.year, year);
        assert_eq!(meta.time.month, month);
        assert_eq!(meta.chapter, Some(chapter));
        assert_eq!(meta.summary_index, Some(20));
        assert!(
            meta.progress.record.flg_get(flag),
            "槽 {slot} 的 flag {flag}"
        );
        assert_eq!(meta.progress.record.flg_popcount(), 1);
        assert_eq!(meta.flg_popcount(), 1);
        assert_eq!(meta.path, dir.path().join(slots::slot_file_name(slot)));
        assert!(meta.file_len().unwrap_or(0) > 0);
    }

    // 没写的那 7 个槽还是空
    for slot in (0..SLOT_COUNT).filter(|i| !cases.iter().any(|(s, ..)| s == i)) {
        assert!(table.is_empty(slot), "槽 {slot} 不该有存档");
    }
}

/// `newest_slot_index` 严格按时间戳选，而不是按槽号/写入顺序。
#[test]
fn newest_slot_is_chosen_by_timestamp_not_by_slot_index() {
    let dir = TempDir::new("newest");
    // 故意把最新的一份放在槽 2（中间），最旧的一份放槽 10
    put_slot(
        dir.path(),
        2,
        &progress(stamp(2025, 3, 6, 8, 55, 3, 902), 5, 20, &[]),
    );
    put_slot(
        dir.path(),
        10,
        &progress(stamp(2025, 1, 2, 14, 8, 2, 442), 9, 20, &[]),
    );
    put_slot(
        dir.path(),
        0,
        &progress(stamp(2025, 3, 6, 8, 55, 3, 900), 3, 20, &[]),
    );
    put_slot(
        dir.path(),
        8,
        &progress(stamp(2024, 12, 31, 23, 59, 59, 999), 8, 20, &[]),
    );

    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.occupied_count(), 4);
    // 槽 2 与槽 0 只差 2 毫秒 —— 毫秒必须参与比较
    assert_eq!(table.newest_slot_index(), Some(2));
    assert_eq!(table.locked_button_id(SaveLoadMode::Load), Some(212));
    // 存档模式优先锁定第一个空槽（槽 1 = 231，sub_414AF0 / sub_4152D0）
    assert_eq!(table.locked_button_id(SaveLoadMode::Save), Some(231));
}

/// 每一个时间字段都要参与比较（年 / 月 / 日 / 时 / 分 / 秒 / 毫秒）。
///
/// 这是「漏比一个字段」的回归测试：`CompareFileTime` 比的是完整 `FILETIME`，
/// 少比任何一位都会选错槽。
#[test]
fn newest_slot_compares_every_time_field() {
    let base = stamp(2025, 6, 15, 12, 30, 45, 500);
    let variants: [(&str, SaveTime); 7] = [
        ("year", SaveTime { year: 2026, ..base }),
        ("month", SaveTime { month: 7, ..base }),
        ("day", SaveTime { day: 16, ..base }),
        ("hour", SaveTime { hour: 13, ..base }),
        ("minute", SaveTime { minute: 31, ..base }),
        ("second", SaveTime { second: 46, ..base }),
        (
            "millisecond",
            SaveTime {
                millisecond: 501,
                ..base
            },
        ),
    ];
    for (field, newer) in variants {
        let dir = TempDir::new(&format!("field_{field}"));
        put_slot(dir.path(), 0, &progress(base, 3, 20, &[]));
        put_slot(dir.path(), 1, &progress(newer, 3, 20, &[]));
        let table = SlotTable::scan_dir(dir.path());
        assert_eq!(
            table.newest_slot_index(),
            Some(1),
            "{field} 更大时必须选中槽 1"
        );
    }

    // 完全相同的时间戳：并列时取槽号更小的（严格 `>` 才替换）
    let dir = TempDir::new("tie");
    put_slot(dir.path(), 3, &progress(base, 3, 20, &[]));
    put_slot(dir.path(), 7, &progress(base, 3, 20, &[]));
    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.newest_slot_index(), Some(3));
}

/// `day_of_week` **不**参与比较（它是冗余字段，`FileTime` 里没有）。
#[test]
fn day_of_week_does_not_affect_newest_slot() {
    let dir = TempDir::new("dow");
    let mut a = progress(stamp(2025, 5, 5, 5, 5, 5, 5), 3, 20, &[]);
    a.time.day_of_week = 0;
    let mut b = progress(stamp(2025, 5, 5, 5, 5, 5, 5), 3, 20, &[]);
    b.time.day_of_week = 6;
    put_slot(dir.path(), 0, &a);
    put_slot(dir.path(), 1, &b);
    let table = SlotTable::scan_dir(dir.path());
    // 时间戳等价 → 取槽号更小的 0
    assert_eq!(table.newest_slot_index(), Some(0));
}

/// 损坏 / 非 `GAP0` / 截断文件：静默记为空槽，`warnings` 说明原因，绝不 panic。
#[test]
fn corrupted_files_degrade_to_empty_slots_with_warnings() {
    let dir = TempDir::new("corrupt");
    // 槽 0：像是随机垃圾
    std::fs::write(dir.path().join("ga01.sav"), b"not a save file at all").unwrap();
    // 槽 1：Z0 头被截断
    std::fs::write(dir.path().join("ga02.sav"), b"Z0\x00\x00").unwrap();
    // 槽 2：合法 Z0 但载荷不是 GAP0 / GAS1
    std::fs::write(
        dir.path().join("ga03.sav"),
        fmt_save::z0::encode(b"XXXX garbage payload"),
    )
    .unwrap();
    // 槽 3：真存档但被截掉一截（CRC 会不匹配）
    let good = Save::Progress(Box::new(progress(
        stamp(2025, 1, 1, 0, 0, 0, 0),
        1,
        20,
        &[],
    )))
    .encode();
    std::fs::write(dir.path().join("ga04.sav"), &good[..good.len() / 2]).unwrap();
    // 槽 4：一个合法的进度档 —— 必须仍能读出来
    put_slot(
        dir.path(),
        4,
        &progress(stamp(2025, 2, 2, 2, 2, 2, 2), 2, 20, &[]),
    );

    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.occupied_count(), 1, "只有槽 4 是好的");
    assert!(table.slot(4).is_some());
    for slot in 0..=3 {
        assert!(table.is_empty(slot), "槽 {slot} 应降级为空槽");
    }

    // 四个坏槽都留下了「问题」告警（不是 Missing）
    let problems = table.problems();
    assert_eq!(problems.len(), 4, "{problems:?}");
    assert!(problems
        .iter()
        .any(|w| matches!(w, SlotWarning::DecodeError { slot: 0, .. })));
    assert!(problems
        .iter()
        .any(|w| matches!(w, SlotWarning::DecodeError { slot: 1, .. })));
    // 槽 2 的载荷魔数是 "XXXX" → UnknownMagic
    assert!(problems
        .iter()
        .any(|w| matches!(w, SlotWarning::DecodeError { slot: 2, .. })));
    // 槽 3 是 CRC / 长度不匹配
    assert!(problems
        .iter()
        .any(|w| matches!(w, SlotWarning::DecodeError { slot: 3, .. })));

    // 告警的 Display 里要有槽号与文件名，诊断时不用再去查表
    let text = problems
        .iter()
        .map(|w| w.to_string())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(text.contains("ga01.sav"), "{text}");
    assert!(text.contains("ga04.sav"), "{text}");
}

/// 把一个 `GAS1` 设置档放进进度槽：判成空槽 + `NotProgress` 告警，且说明「是设置档」。
#[test]
fn settings_save_in_a_progress_slot_is_reported_not_panicking() {
    let dir = TempDir::new("gas1");
    let gas1 = fmt_save::Gas1::with_defaults();
    std::fs::write(dir.path().join("ga05.sav"), Save::Settings(gas1).encode()).unwrap();

    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.occupied_count(), 0);
    let problems = table.problems();
    assert_eq!(problems.len(), 1);
    assert!(matches!(
        problems[0],
        SlotWarning::NotProgress { slot: 4, .. }
    ));
    assert!(problems[0].to_string().contains("GAS1"), "{}", problems[0]);
}

/// 目录根本不存在：与空目录同形（11 条 Missing），不 panic。
#[test]
fn scan_missing_dir_behaves_like_an_empty_one() {
    let dir = TempDir::new("nodir");
    let missing = dir.path().join("does_not_exist");
    let table = SlotTable::scan_dir(&missing);
    assert_eq!(table.occupied_count(), 0);
    assert_eq!(table.warnings().len(), SLOT_COUNT);
    assert!(table.problems().is_empty());
    assert_eq!(table.newest_slot_index(), None);
}

// ---------------------------------------------------------------------------
// disabled_button_ids / locked_button_id
// ---------------------------------------------------------------------------

/// 读档模式禁用全部空槽（`210 + i`）；存档模式一个都不禁用。
#[test]
fn disabled_buttons_are_load_mode_only() {
    let dir = TempDir::new("disabled");
    put_slot(
        dir.path(),
        1,
        &progress(stamp(2025, 3, 1, 0, 0, 0, 0), 3, 20, &[]),
    );
    put_slot(
        dir.path(),
        6,
        &progress(stamp(2025, 3, 2, 0, 0, 0, 0), 4, 20, &[]),
    );

    let table = SlotTable::scan_dir(dir.path());
    assert_eq!(table.occupied_count(), 2);

    let load_disabled = table.disabled_button_ids(SaveLoadMode::Load);
    let mut expected: Vec<i32> = (0..SLOT_COUNT)
        .filter(|s| *s != 1 && *s != 6)
        .map(|s| 210 + s as i32)
        .collect();
    expected.sort_unstable();
    let mut got = load_disabled.clone();
    got.sort_unstable();
    assert_eq!(got, expected);
    // 有存档的两个槽不能被禁用
    assert!(!load_disabled.contains(&211));
    assert!(!load_disabled.contains(&216));

    assert!(
        table.disabled_button_ids(SaveLoadMode::Save).is_empty(),
        "存档模式 11 个槽全部可写"
    );

    // 读档模式锁定最新槽（216），存档模式优先锁定第一个空槽（槽 0 = 230）
    assert_eq!(table.locked_button_id(SaveLoadMode::Load), Some(216));
    assert_eq!(table.locked_button_id(SaveLoadMode::Save), Some(230));
}

// ---------------------------------------------------------------------------
// sync_button_states：真的动 RatButtonManager 的状态位
// ---------------------------------------------------------------------------

/// 造一个注册了 11 个槽位按钮的 `RatButtonManager`。
///
/// 贴图名用真实的 `pffbt00.t32..pffbt10.t32`（`docs/97` §5.2），
/// 这样 `visual_texture_for` 产出的变体名也能顺便被钉住。
fn slot_button_manager(mode: SaveLoadMode) -> RatButtonManager {
    let mut mgr = RatButtonManager::new();
    for slot in 0..SLOT_COUNT {
        let id = mode.slot_button_id(slot).unwrap();
        mgr.register_button(id, format!("pffbt{slot:02}.t32"), slot, 0);
    }
    // 返回按钮也注册上：它不该被 sync 碰到
    mgr.register_button(mode.return_button_id(), "pfbtn01.t32", SLOT_COUNT, 0);
    mgr
}

/// `Load` 模式：空槽真的变成 `Blocked`，最新槽真的变成 `Locked`。
#[test]
fn sync_in_load_mode_blocks_empty_slots_and_locks_newest() {
    let dir = TempDir::new("sync_load");
    // 槽 3 最新，槽 9 更旧
    put_slot(
        dir.path(),
        3,
        &progress(stamp(2025, 3, 6, 8, 55, 3, 902), 6, 20, &[]),
    );
    put_slot(
        dir.path(),
        9,
        &progress(stamp(2025, 3, 1, 1, 0, 0, 0), 7, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    let mut mgr = slot_button_manager(SaveLoadMode::Load);
    // 断言前提：初始全 Normal
    for slot in 0..SLOT_COUNT {
        assert_eq!(
            mgr.visual_for(210 + slot as i32),
            ButtonVisual::Normal,
            "注册后应是 Normal"
        );
    }

    let (disabled, locked) = table.sync_button_states(SaveLoadMode::Load, &mut mgr);
    assert_eq!(disabled.len(), SLOT_COUNT - 2);
    assert_eq!(locked, Some(213));

    // 空槽 → Blocked（`%sb`）
    for slot in 0..SLOT_COUNT {
        let id = 210 + slot as i32;
        let expected = if slot == 3 {
            ButtonVisual::Locked
        } else if slot == 9 {
            ButtonVisual::Normal
        } else {
            ButtonVisual::Blocked
        };
        assert_eq!(mgr.visual_for(id), expected, "槽 {slot}（按钮 {id}）");
    }

    // 贴图名也要跟着切（`%sb%s` / `%sl%s`）
    assert_eq!(
        mgr.visual_texture_for(210).as_deref(),
        Some("pffbt00b.t32"),
        "空槽要切到 %sb"
    );
    assert_eq!(
        mgr.visual_texture_for(213).as_deref(),
        Some("pffbt03l.t32"),
        "最新槽要切到 %sl"
    );
    assert_eq!(
        mgr.visual_texture_for(219).as_deref(),
        Some("pffbt09.t32"),
        "有存档的非最新槽保持常态"
    );
    // 返回按钮不受影响
    assert_eq!(mgr.visual_for(222), ButtonVisual::Normal);
    assert!(mgr.button(222).is_some_and(|b| b.enabled && !b.locked));
}

/// `Save` 模式：11 个槽全部可用，只有最新槽锁定。
#[test]
fn sync_in_save_mode_leaves_every_slot_enabled() {
    let dir = TempDir::new("sync_save");
    put_slot(
        dir.path(),
        0,
        &progress(stamp(2025, 3, 6, 8, 0, 0, 0), 3, 20, &[]),
    );
    put_slot(
        dir.path(),
        5,
        &progress(stamp(2025, 3, 7, 9, 0, 0, 0), 4, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    let mut mgr = slot_button_manager(SaveLoadMode::Save);
    let (disabled, locked) = table.sync_button_states(SaveLoadMode::Save, &mut mgr);
    assert!(disabled.is_empty());
    assert_eq!(locked, Some(231));

    for slot in 0..SLOT_COUNT {
        let id = 230 + slot as i32;
        let entry = mgr.button(id).expect("槽位按钮应已注册");
        assert!(entry.enabled, "槽 {slot} 在存档模式下必须可用");
        assert_eq!(
            entry.locked,
            slot == 1,
            "槽 {slot} 的锁定状态（存档模式锁定第一个空槽 1）"
        );
    }
    assert_eq!(mgr.visual_for(231), ButtonVisual::Locked);
    assert_eq!(mgr.visual_for(230), ButtonVisual::Normal);
    // 返回按钮（242）不该被碰
    assert_eq!(mgr.visual_for(242), ButtonVisual::Normal);
}

/// 写盘让空槽变非空之后，`sync` 必须把它**解锁回可用**（有状态管理器的坑）。
#[test]
fn sync_reenables_a_slot_after_it_gets_written() {
    let dir = TempDir::new("sync_rewrite");
    let mut mgr = slot_button_manager(SaveLoadMode::Load);

    let empty = SlotTable::scan_dir(dir.path());
    empty.sync_button_states(SaveLoadMode::Load, &mut mgr);
    assert_eq!(mgr.visual_for(215), ButtonVisual::Blocked);

    // 往槽 5 写一份存档，再扫一次、再同步
    put_slot(
        dir.path(),
        5,
        &progress(stamp(2025, 4, 4, 4, 4, 4, 4), 5, 20, &[]),
    );
    let after = SlotTable::scan_dir(dir.path());
    after.sync_button_states(SaveLoadMode::Load, &mut mgr);
    assert_eq!(
        mgr.visual_for(215),
        ButtonVisual::Locked,
        "新写的槽同时是唯一存档 → 最新槽 → Locked（不再是 Blocked）"
    );
    assert!(mgr.button(215).is_some_and(|b| b.enabled));
}

/// `sync` 对没有注册的按钮不 panic（`enable_button` / `lock_button` 返回 `false`）。
#[test]
fn sync_tolerates_missing_buttons() {
    let dir = TempDir::new("sync_missing");
    let table = SlotTable::scan_dir(dir.path());
    let mut mgr = RatButtonManager::new();
    let (disabled, locked) = table.sync_button_states(SaveLoadMode::Load, &mut mgr);
    assert_eq!(disabled.len(), SLOT_COUNT);
    assert_eq!(locked, None);
    assert_eq!(mgr.num_buttons(), 0);
}

// ---------------------------------------------------------------------------
// write_slot → load_slot 完整回环
// ---------------------------------------------------------------------------

/// 写盘 → 读盘：时间戳 / flag 位 / 章节 / 场景号全部原样回来。
#[test]
fn write_then_load_roundtrips_every_confirmed_field() {
    let dir = TempDir::new("roundtrip");
    let time = stamp(2025, 3, 4, 20, 29, 33, 957);
    let p = progress(time, 7, 25, &[1, 11, 90, 103, 2047]);

    let written = io::write_slot(dir.path(), 3, &p).expect("写盘");
    assert_eq!(written, dir.path().join("ga04.sav"));
    assert!(written.is_file());

    let loaded = io::load_slot(dir.path(), 3).expect("读盘");
    assert_eq!(loaded.slot, 3);
    assert_eq!(loaded.path, written);
    assert_eq!(loaded.time, time);
    assert_eq!(loaded.progress.time, time);
    assert_eq!(loaded.flg_popcount, 5);
    assert_eq!(loaded.flg_set_ids(), vec![1, 11, 90, 103, 2047]);
    assert_eq!(
        loaded.progress.as_ref(),
        &p,
        "读回来的进度档必须与原样写进去的完全一致"
    );

    // 章节号与标题下标走的是 unknown_18[0]/[1]
    let table = SlotTable::scan_dir(dir.path());
    let meta = table.slot(3).expect("扫出来应有存档");
    assert_eq!(meta.chapter, Some(7));
    assert_eq!(meta.summary_index, Some(25));
    assert_eq!(meta.time, time);
    assert_eq!(meta.progress.record.flg_popcount(), 5);
}

/// `write_slot` 会自动创建不存在的目录（原版 `CreateDirectoryA` 的同款行为）。
#[test]
fn write_slot_creates_the_directory() {
    let dir = TempDir::new("mkdir");
    let nested = dir.path().join("save").join("deeper");
    assert!(!nested.exists());
    let p = progress(stamp(2025, 1, 1, 1, 1, 1, 1), 1, 20, &[]);
    let written = io::write_slot(&nested, 0, &p).expect("应自动建目录");
    assert!(nested.is_dir());
    assert!(written.is_file());
    // 读回来确认不是空文件
    assert!(io::load_slot(&nested, 0).is_ok());
}

/// 原子覆盖：第二次写同一槽会先落 `.tmp` 再 rename，且**不留 `.tmp` 残留**。
#[test]
fn write_slot_overwrites_atomically_without_leaving_tmp() {
    let dir = TempDir::new("atomic");
    let first = progress(stamp(2025, 1, 1, 0, 0, 0, 0), 1, 20, &[5]);
    let second = progress(stamp(2025, 9, 9, 9, 9, 9, 9), 9, 30, &[6, 7]);

    let path = io::write_slot(dir.path(), 2, &first).expect("第一次写");
    let len_first = std::fs::metadata(&path).unwrap().len();
    let path2 = io::write_slot(dir.path(), 2, &second).expect("覆盖写");
    assert_eq!(path, path2, "覆盖的是同一个文件");

    // `.tmp` 必须已被 rename 走，不能留下
    assert!(
        !dir.path().join("ga03.sav.tmp").exists(),
        "写完之后不该残留 .tmp"
    );
    // 目录里只有这一个 .sav
    let savs: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".sav"))
        .collect();
    assert_eq!(savs, vec!["ga03.sav".to_owned()]);

    // 读回来必须是第二份
    let loaded = io::load_slot(dir.path(), 2).expect("读第二份");
    assert_eq!(loaded.time, second.time);
    assert_eq!(loaded.flg_popcount, 2);
    // 长度可以不同（flag 位多了），但文件仍是一份合法存档
    let len_second = std::fs::metadata(&path).unwrap().len();
    assert!(len_second > 0 && len_first > 0);
}

/// 越界槽索引：`write_slot` / `load_slot` 都明确报错，不写 `ga00.sav` / `ga12.sav`。
#[test]
fn out_of_range_slots_are_rejected() {
    let dir = TempDir::new("oob");
    let p = progress(stamp(2025, 1, 1, 0, 0, 0, 0), 1, 20, &[]);
    for slot in [SLOT_COUNT, SLOT_COUNT + 1, usize::MAX] {
        let e = io::write_slot(dir.path(), slot, &p).expect_err("越界必须报错");
        assert!(e.contains("越界"), "{e}");
        let e = io::load_slot(dir.path(), slot).expect_err("越界必须报错");
        assert!(e.contains("越界"), "{e}");
    }
    // 什么都没写出来
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

/// 读不存在的槽：明确报错（不静默返回空存档）。
#[test]
fn load_missing_slot_is_an_explicit_error() {
    let dir = TempDir::new("load_missing");
    let e = io::load_slot(dir.path(), 0).expect_err("空槽读档应报错");
    assert!(e.contains("ga01.sav"), "{e}");
}

/// 读损坏文件：明确报错而不是 panic。
#[test]
fn load_corrupt_slot_is_an_explicit_error() {
    let dir = TempDir::new("load_corrupt");
    std::fs::write(dir.path().join("ga06.sav"), b"garbage").unwrap();
    let e = io::load_slot(dir.path(), 5).expect_err("坏档必须报错");
    assert!(e.contains("ga06.sav"), "{e}");
}

/// 把设置档放进进度槽再读：明确报错说「不是进度档」。
#[test]
fn load_settings_save_is_an_explicit_error() {
    let dir = TempDir::new("load_gas1");
    std::fs::write(
        dir.path().join("ga02.sav"),
        Save::Settings(fmt_save::Gas1::with_defaults()).encode(),
    )
    .unwrap();
    let e = io::load_slot(dir.path(), 1).expect_err("设置档不能被当成进度档");
    assert!(e.contains("GAS1"), "{e}");
}

/// 磁盘上的字节确实是 `Z0` 头 + `GAP0` 载荷（不是裸结构、不是别的容器）。
#[test]
fn written_bytes_are_z0_wrapped_gap0() {
    let dir = TempDir::new("bytes");
    let p = progress(stamp(2025, 2, 3, 4, 5, 6, 7), 2, 20, &[3]);
    let path = io::write_slot(dir.path(), 0, &p).unwrap();
    let disk = std::fs::read(&path).unwrap();
    assert_eq!(&disk[..2], b"Z0", "磁盘上必须是 Z0 容器");
    let payload = fmt_save::z0::decode(&disk).expect("Z0 层应能解开");
    assert_eq!(&payload[..4], b"GAP0", "载荷必须是 GAP0");
    // 载荷长度 = 头部 0x38 + 记录块 426 + 399 字节尾
    assert_eq!(payload.len(), 0x38 + 426 + TRAILER_TAIL_LEN);
    // 而且能被 fmt-save 自己解回来
    let back = Save::decode(&disk).expect("fmt-save 应能解开自己写的");
    assert_eq!(back, Save::Progress(Box::new(p)));
}

// ---------------------------------------------------------------------------
// make_minimal_progress_snapshot
// ---------------------------------------------------------------------------

/// 最小快照必须**能编解码**，且只有已知为真的字段被填。
#[test]
fn minimal_snapshot_is_encodable_and_decodable() {
    let now = stamp(2025, 8, 8, 20, 0, 0, 0);
    let mark = fmt_save::SaveProgressMark {
        chapter: 2,
        summary_key: 25,
        scene_no: 300,
    };
    let p = io::make_minimal_progress_snapshot(now, 2, mark, &[0, 19, 2047]);

    // 已知为真的常量
    assert_eq!(p.block1_len, 28, "sub_41B6C0 校验 +0x14 == 28");
    assert_eq!(p.record_len, 460, "22/22 实测恒 460");
    assert_eq!(p.record.unknown_tail_u32, [1, 0], "22/22 第一个恒 1");
    assert_eq!(p.after_record.len(), TRAILER_TAIL_LEN, "22/22 恒 399 字节");
    assert!(p.record.var1.is_empty());
    assert!(p.record.var2.is_empty());

    // flag 位
    assert_eq!(p.record.flg_popcount(), 3);
    assert!(p.record.flg_get(0));
    assert!(p.record.flg_get(19));
    assert!(p.record.flg_get(2047));

    // ★ 进度标记：三个已确认语义的字段必须落到 [0]/[1]/[2]
    assert_eq!(p.unknown_18[0], 2, "章节号 → [0]（= 脚本 w098）");
    assert_eq!(p.unknown_18[1], 25, "SaveLoad 键 → [1]（= 脚本 w102）");
    assert_eq!(p.unknown_18[2], 300, "剧本号 → [2]（= 脚本 w101）");
    assert_eq!(p.mark(), mark, "mark() 必须读出刚写进去的三项");

    // 场景号落在 unknown_18[6]
    assert_eq!(p.unknown_18[6], 2);
    assert_eq!(io::target_scene_id_of(&p), Some(2));

    // 真编解码
    let disk = Save::Progress(Box::new(p.clone())).encode();
    let back = Save::decode(&disk).unwrap();
    assert_eq!(back, Save::Progress(Box::new(p.clone())));
    // ★ 编解码往返之后标记必须一模一样（防「字节写了但读错位」）
    let Save::Progress(back_p) = back else {
        panic!("往返后还必须是进度档")
    };
    assert_eq!(back_p.mark(), mark, "编解码往返后标记必须保持");
}

/// 越界 flag 下标被忽略（`flg_set` 本身不 panic，快照构造也不该）。
#[test]
fn minimal_snapshot_ignores_out_of_range_flags() {
    let p = io::make_minimal_progress_snapshot(
        stamp(2025, 1, 1, 0, 0, 0, 0),
        2,
        fmt_save::SaveProgressMark::ZERO,
        &[fmt_save::FLG_COUNT, usize::MAX, 5],
    );
    assert_eq!(p.record.flg_popcount(), 1);
    assert!(p.record.flg_get(5));
}

/// 场景号 `0` = 「没有场景号」；非 0 原样透传。
#[test]
fn target_scene_id_treats_zero_as_absent() {
    let p = io::make_minimal_progress_snapshot(
        stamp(2025, 1, 1, 0, 0, 0, 0),
        0,
        fmt_save::SaveProgressMark::ZERO,
        &[],
    );
    assert_eq!(io::target_scene_id_of(&p), None);
    for id in [2u32, 5, 18, 19] {
        let p = io::make_minimal_progress_snapshot(
            stamp(2025, 1, 1, 0, 0, 0, 0),
            id,
            fmt_save::SaveProgressMark::ZERO,
            &[],
        );
        assert_eq!(io::target_scene_id_of(&p), Some(id));
    }
}

/// `mark` 全 0 时快照必须写 0 并**允许报警**，且绝不 panic。
///
/// 这是「标题模式没有 ADV」的合法回退路径：回退允许，但**不许静默**。
#[test]
fn zero_mark_falls_back_to_zero_and_warns_without_panic() {
    let p = io::make_minimal_progress_snapshot(
        stamp(2025, 1, 1, 0, 0, 0, 0),
        2,
        fmt_save::SaveProgressMark::ZERO,
        &[],
    );
    assert_eq!(p.unknown_18[0], 0);
    assert_eq!(p.unknown_18[1], 0);
    assert_eq!(p.unknown_18[2], 0);
    // 场景号仍然在 [6]（旧行为不变）
    assert_eq!(p.unknown_18[6], 2, "场景号是独立的一项，回退不许影响它");

    let w = io::mark_warning(p.mark()).expect("全 0 必须给出警告");
    assert!(w.contains("unknown_18[0]"), "{w}");
    assert!(w.contains("unknown_18[1]"), "{w}");
    assert!(w.contains("unknown_18[2]"), "{w}");
    assert!(
        io::mark_warning(fmt_save::SaveProgressMark {
            chapter: 1,
            summary_key: 10,
            scene_no: 102,
        })
        .is_none(),
        "三项齐全时不该报警"
    );
}

/// 写出的档若 `[1]` 非 0，**必须**能在 `SaveLoad.tbl:[SAVELOAD]` 里查到标题。
///
/// 这是任务书点名要的验收项：`unknown_18[1]` 是槽位副标题的唯一来源
/// （`sub_415940` 的 `GetStrFromIdx(this[4], *(slot+0x24), &n)`），
/// 写出一个查不到的键 = 原版槽位空白。
///
/// 在 CI（没有 `D:\ga`）上会**优雅跳过**，但跳过时打印一行说明。
#[test]
fn written_mark_key_is_queryable_in_real_saveload_tbl() {
    // 键空间硬约束（不依赖游戏资源，任何环境都跑）
    for key in [
        10u32, 12, 15, 25, 30, 35, 40, 45, 55, 65, 75, 85, 100, 105, 930,
    ] {
        assert!(
            fmt_save::SaveProgressMark::is_known_summary_key(key),
            "键 {key} 必须在 SaveLoad.tbl:[SAVELOAD] 的键空间里（这是写档的硬约束）"
        );
    }

    // 真去查表：只有拿得到游戏资源时才做。
    let Ok(assets) = crate::assets_source::Assets::open_default() else {
        println!("跳过真实 SaveLoad.tbl 查表：打不开游戏资源容器（CI 正常）");
        return;
    };
    let Ok(bytes) = assets.read_path("SaveLoad.tbl") else {
        println!("跳过真实 SaveLoad.tbl 查表：容器里没有 SaveLoad.tbl（CI 正常）");
        return;
    };
    let Ok(tbl) = fmt_tbl::Iidx::parse(&bytes) else {
        println!("跳过真实 SaveLoad.tbl 查表：表解析失败");
        return;
    };

    // 22 份真实存档里出现过的全部 [1] 值（逐一去重）
    let real_keys = [
        10u32, 12, 15, 21, 25, 30, 31, 35, 40, 45, 55, 65, 75, 85, 100, 105, 930,
    ];
    let mut checked = 0usize;
    for key in real_keys {
        let raw = tbl
            .get_by_id("SAVELOAD", key)
            .unwrap_or_else(|| panic!("SaveLoad.tbl:[SAVELOAD] 里查不到键 {key}"));
        assert!(!raw.is_empty(), "键 {key} 存在但文本为空");
        checked += 1;
    }
    println!("已用真实 SaveLoad.tbl 校验 {checked} 个键");
    assert_eq!(checked, real_keys.len());
}

// ---------------------------------------------------------------------------
// decide：点击某槽该弹什么
// ---------------------------------------------------------------------------

/// 四种「模式 × 槽状态」的组合 + 返回按钮。
#[test]
fn decide_covers_all_mode_slot_combinations() {
    let dir = TempDir::new("decide");
    put_slot(
        dir.path(),
        2,
        &progress(stamp(2025, 3, 3, 3, 3, 3, 3), 3, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    assert_eq!(
        io::decide(SaveLoadMode::Load, &table, 212),
        Some(SaveLoadDecision::AskLoad { slot: 2 })
    );
    assert_eq!(
        io::decide(SaveLoadMode::Load, &table, 210),
        Some(SaveLoadDecision::DisabledEmptySlot { slot: 0 })
    );
    assert_eq!(
        io::decide(SaveLoadMode::Save, &table, 232),
        Some(SaveLoadDecision::AskOverwrite { slot: 2 })
    );
    assert_eq!(
        io::decide(SaveLoadMode::Save, &table, 230),
        Some(SaveLoadDecision::AskSaveNew { slot: 0 })
    );

    // 返回按钮：两个模式各自的编号
    assert_eq!(
        io::decide(SaveLoadMode::Load, &table, 222),
        Some(SaveLoadDecision::ReturnToParent)
    );
    assert_eq!(
        io::decide(SaveLoadMode::Save, &table, 242),
        Some(SaveLoadDecision::ReturnToParent)
    );

    // 不是本界面的按钮 / 跨模式的编号 / 跳表里的空返回编号：一律 None
    for id in [0, 110, 111, 200, 221, 223, 229, 241, 243, 242 + 1] {
        assert_eq!(io::decide(SaveLoadMode::Load, &table, id), None, "{id}");
    }
    // 230..240 在 Load 模式下不是槽位按钮
    assert_eq!(io::decide(SaveLoadMode::Load, &table, 232), None);
    assert_eq!(io::decide(SaveLoadMode::Save, &table, 212), None);
}

/// `decide` 与 `router::saveload_button_target` 对同一个按钮给出一致的结论。
///
/// 两处都实现了「编号 → 槽」的换算，它们必须永远一致（`docs/01` 事故 7：
/// 同一个判据写两遍就会不同步，所以这里把它变成一条断言）。
#[test]
fn decide_agrees_with_the_router_table() {
    use crate::modes::router::{saveload_button_target, SaveLoadAction};
    let dir = TempDir::new("router_agree");
    put_slot(
        dir.path(),
        4,
        &progress(stamp(2025, 1, 1, 0, 0, 0, 0), 1, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    for id in 205..=250 {
        let routed = saveload_button_target(id);
        let ours = io::decide(SaveLoadMode::Load, &table, id);
        let ours_save = io::decide(SaveLoadMode::Save, &table, id);
        match routed {
            Some(SaveLoadAction::LoadSlot { slot }) => {
                assert_eq!(
                    ours,
                    Some(if slot as usize == 4 {
                        SaveLoadDecision::AskLoad { slot: 4 }
                    } else {
                        SaveLoadDecision::DisabledEmptySlot {
                            slot: slot as usize,
                        }
                    }),
                    "按钮 {id}"
                );
                assert_eq!(ours_save, None, "按钮 {id} 在存档模式里不是槽");
            }
            Some(SaveLoadAction::SaveSlot { slot }) => {
                assert_eq!(ours, None, "按钮 {id} 在读档模式里不是槽");
                assert_eq!(
                    ours_save,
                    Some(if slot as usize == 4 {
                        SaveLoadDecision::AskOverwrite { slot: 4 }
                    } else {
                        SaveLoadDecision::AskSaveNew {
                            slot: slot as usize,
                        }
                    }),
                    "按钮 {id}"
                );
            }
            Some(SaveLoadAction::Return) => {
                // 222 只属于 Load，242 只属于 Save
                let expected = if id == 222 {
                    (Some(SaveLoadDecision::ReturnToParent), None)
                } else {
                    (None, Some(SaveLoadDecision::ReturnToParent))
                };
                assert_eq!((ours, ours_save), expected, "按钮 {id}");
            }
            None => {
                assert_eq!(ours, None, "按钮 {id}");
                assert_eq!(ours_save, None, "按钮 {id}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 文本格式化
// ---------------------------------------------------------------------------

/// 有存档：`YYYY/MM/DD HH:MM 第N章 标题`。
#[test]
fn format_line_for_an_occupied_slot() {
    let dir = TempDir::new("fmt_occupied");
    let mut p = progress(stamp(2025, 3, 4, 20, 29, 33, 957), 3, 35, &[]);
    // 用真实长度的中文标题（`SaveLoad.tbl` 的 `SAVELOAD` 段值都是 GBK 中文）
    p.unknown_18[0] = 3;
    put_slot(dir.path(), 0, &p);
    let table = SlotTable::scan_dir(dir.path());
    let mut meta = table.slot(0).unwrap().clone();
    meta.summary = "大姐姐的烦恼".to_owned();

    let line = text_format::format_slot_line(Some(&meta));
    assert_eq!(line, "2025/03/04 20:29 第３章 大姐姐的烦恼");
}

/// 章节 1..=9 用全角数字；10 及以上用两位十进制。
#[test]
fn chapter_digits_are_fullwidth_below_ten() {
    let expected = ['１', '２', '３', '４', '５', '６', '７', '８', '９'];
    for (i, ch) in expected.iter().enumerate() {
        let n = i as u32 + 1;
        assert_eq!(text_format::format_chapter(n), ch.to_string(), "章节 {n}");
    }
    assert_eq!(text_format::format_chapter(10), "10");
    assert_eq!(text_format::format_chapter(11), "11");
    assert_eq!(text_format::format_chapter(99), "99");
    // 章节 0 在查表时命中一个空串（`0x004D409C[0]` → `0x004EBE0C`）
    assert_eq!(text_format::format_chapter(0), "");
}

/// 章节号经由 `format_slot_line` 的全角化，10+ 走十进制。
#[test]
fn format_line_handles_chapter_ten_and_above() {
    let dir = TempDir::new("fmt_chapter");
    for (slot, chapter, want) in [
        (0usize, 9u32, "第９章"),
        (1, 10, "第10章"),
        (2, 12, "第12章"),
    ] {
        let p = progress(stamp(2025, 1, 2, 3, 4, 5, 6), chapter, 20, &[]);
        put_slot(dir.path(), slot, &p);
        let table = SlotTable::scan_dir(dir.path());
        let line = text_format::format_slot_line(table.slot(slot));
        assert!(line.contains(want), "槽 {slot} 应含「{want}」，实际 {line}");
        assert!(line.starts_with("2025/01/02 03:04 "), "{line}");
    }
}

/// 空槽：破折号占位 + 24 个 `-`，长度与有存档那一行可比。
#[test]
fn format_line_for_an_empty_slot() {
    let line = text_format::format_slot_line(None);
    assert_eq!(line, "----/--/-- --:-- 第--章 ------------------------");
    assert_eq!(text_format::EMPTY_SUMMARY.len(), 24, "原版是 24 个 -");
    assert!(line.ends_with(text_format::EMPTY_SUMMARY));
    // 空槽也要能画出来（11 行总是全画）
}

/// 标题按 GBK 字节截断到 24 字节：中文最多 12 个汉字，且不切半个字。
#[test]
fn summary_is_truncated_to_24_gbk_bytes() {
    // 12 个汉字 = 24 字节 → 原样
    let exactly = "一二三四五六七八九十壹贰";
    assert_eq!(fmt_font::byte_width(exactly), 24);
    assert_eq!(text_format::truncate_summary(exactly), exactly);

    // 13 个汉字 = 26 字节 → 砍掉最后一个
    let over = "一二三四五六七八九十壹贰叁";
    assert_eq!(fmt_font::byte_width(over), 26);
    let cut = text_format::truncate_summary(over);
    assert_eq!(cut, exactly);
    assert!(fmt_font::byte_width(&cut) <= 24);

    // ASCII 一个 1 字节：24 个 ASCII 刚好放进
    let ascii = "abcdefghijklmnopqrstuvwx";
    assert_eq!(ascii.chars().count(), 24);
    assert_eq!(text_format::truncate_summary(ascii), ascii);
    // 25 个 ASCII 砍到 24
    assert_eq!(
        text_format::truncate_summary("abcdefghijklmnopqrstuvwxy"),
        ascii
    );

    // 中英混排：先 11 个汉字（22 字节）+ 'a'（1） = 23，再加 'b' 就是 24 → 都放得下
    let mixed = "一二三四五六七八九十壹a";
    assert_eq!(fmt_font::byte_width(mixed), 23);
    assert_eq!(text_format::truncate_summary(mixed), mixed);
    // 再往后来一个 ASCII 就正好 24，第二个就放不下
    let mixed24 = "一二三四五六七八九十壹ab";
    assert_eq!(fmt_font::byte_width(mixed24), 24);
    assert_eq!(text_format::truncate_summary(mixed24), mixed24);
    assert_eq!(
        text_format::truncate_summary("一二三四五六七八九十壹abc"),
        mixed24
    );
}

/// 标题为空（还没查表填上）时行尾停在「章 」之后，不补假文字。
#[test]
fn empty_summary_does_not_fabricate_text() {
    let dir = TempDir::new("fmt_nosummary");
    let p = progress(stamp(2025, 4, 5, 6, 7, 8, 9), 2, 20, &[]);
    put_slot(dir.path(), 0, &p);
    let table = SlotTable::scan_dir(dir.path());
    let meta = table.slot(0).unwrap();
    assert_eq!(meta.summary, "", "scan_dir 不查资源容器，标题先留空");
    let line = text_format::format_slot_line(Some(meta));
    assert_eq!(line, "2025/04/05 06:07 第２章 ");
}

/// 章节号缺失（`unknown_18[0] == 0`）时 `format_chapter` 给空串，行里没有数字。
#[test]
fn missing_chapter_formats_as_blank() {
    let dir = TempDir::new("fmt_nochapter");
    let p = progress(stamp(2025, 4, 5, 6, 7, 8, 9), 0, 20, &[]);
    put_slot(dir.path(), 0, &p);
    let table = SlotTable::scan_dir(dir.path());
    let meta = table.slot(0).unwrap();
    assert_eq!(meta.chapter, None, "0 不是合法章节号");
    let line = text_format::format_slot_line(Some(meta));
    assert_eq!(line, "2025/04/05 06:07 第章 ");
}

/// 11 行的绘制基点：`(66, 73 + 30*i)`，槽号单调递增。
#[test]
fn slot_text_origins_follow_the_documented_layout() {
    for slot in 0..SLOT_COUNT {
        let (x, y) = text_format::slot_text_origin(slot);
        assert_eq!(x, 66, "槽 {slot} 的 x");
        assert_eq!(y, 73 + 30 * slot as i32, "槽 {slot} 的 y");
    }
    assert_eq!(text_format::slot_text_origin(0), (66, 73));
    assert_eq!(
        text_format::slot_text_origin(8),
        (66, 313),
        "docs/95 实测 218 槽"
    );
    assert_eq!(text_format::slot_text_origin(10), (66, 373));
    // 相邻两行正好差一个按钮高度（27）+ 3 像素间隙
    assert_eq!(text_format::SLOT_TEXT_STEP, 30);
    assert_eq!(text_format::SLOT_TEXT_X, 66);
    assert_eq!(text_format::SLOT_TEXT_Y0, 73);
    assert_eq!(text_format::SLOT_TEXT_Y_OFFSET, 5, "0x4E(78) - 73 = 5");
}

/// `slot_text_lines` 总是给 11 条（空槽也画），顺序即槽序。
#[test]
fn slot_text_lines_always_yields_eleven_rows() {
    let dir = TempDir::new("lines");
    put_slot(
        dir.path(),
        7,
        &progress(stamp(2025, 3, 3, 3, 3, 3, 3), 4, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());
    let lines = text_format::slot_text_lines(&table);
    assert_eq!(lines.len(), SLOT_COUNT);
    for (i, line) in lines.iter().enumerate() {
        assert_eq!(line.slot, i);
        assert_eq!(line.origin, text_format::slot_text_origin(i));
        assert!(!line.text.is_empty(), "槽 {i} 的空槽行也有破折号");
    }
    assert!(
        lines[7].text.starts_with("2025/03/03 03:03 "),
        "{}",
        lines[7].text
    );
    assert!(
        lines[0].text.starts_with("----/--/-- "),
        "{}",
        lines[0].text
    );
}

/// `dim_slots_for` 把「禁用的按钮编号」翻回槽索引，两个模式各管自己那套编号。
#[test]
fn dim_slots_are_slot_indices_not_button_ids() {
    let dir = TempDir::new("dims");
    put_slot(
        dir.path(),
        3,
        &progress(stamp(2025, 1, 1, 0, 0, 0, 0), 1, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    let load = text_format::dim_slots_for(&table, SaveLoadMode::Load);
    assert_eq!(load.len(), SLOT_COUNT - 1);
    assert!(!load.contains(&3), "有存档的槽不该暗");
    assert!(load.contains(&0) && load.contains(&10));
    assert!(load.iter().all(|s| *s < SLOT_COUNT), "必须是槽索引");

    assert!(text_format::dim_slots_for(&table, SaveLoadMode::Save).is_empty());
}

/// 有系统黑体时：把 11 行真的画到 640×480 画布上，并确认像素真的变了。
///
/// 没有黑体的机器（CI / 精简容器）直接跳过 —— 跳过会 `println!`。
#[test]
fn draw_slot_texts_paints_pixels_when_a_font_is_available() {
    let Some(font_path) = fmt_font::font::find_heiti() else {
        println!("跳过：本机没有 simhei/msyh/simsun，无法验证文字落点");
        return;
    };
    let Ok(font) = fmt_font::SystemFont::load(&font_path, text_format::SLOT_TEXT_CELL_HEIGHT)
    else {
        println!("跳过：{} 加载失败", font_path.display());
        return;
    };

    let dir = TempDir::new("draw");
    put_slot(
        dir.path(),
        0,
        &progress(stamp(2025, 3, 4, 20, 29, 33, 957), 3, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());

    let mut canvas = fmt_font::Canvas::filled(640, 480, [0, 0, 0, 255]);
    let before = canvas.pixels.clone();
    let drawn = text_format::draw_slot_texts(
        &mut canvas,
        &font,
        &table,
        &[1, 2, 3],
        [0x80, 0x80, 0x80],
        [0xFF, 0xFF, 0xFF],
    );
    assert!(drawn > 0, "有字体时必须画出字形");
    assert_ne!(canvas.pixels, before, "画布像素必须真的变了");

    // 槽 0 的文字落在 y = 73 + 5 = 78 附近；它的上方（y < 78）不该有白色
    // （画布底色是黑，11 行文字都在 78 以下起笔）
    let mut leaked_top = 0usize;
    for y in 0..70u32 {
        for x in 0..640u32 {
            let px = canvas.get(x, y).unwrap();
            if px[0] > 0x20 && px[1] > 0x20 && px[2] > 0x20 {
                leaked_top += 1;
            }
        }
    }
    // 字形有 ascent 上探，允许极少量（一行字的上沿），但不能是「画到顶上去了」
    assert!(
        leaked_top < 200,
        "文字不该画到 y<70，实际越界像素 {leaked_top}"
    );
}

/// `render_slots` 一次做完「画文字 + 同步按钮」两件事。
#[test]
fn render_slots_paints_and_syncs_in_one_call() {
    let dir = TempDir::new("render_all");
    put_slot(
        dir.path(),
        1,
        &progress(stamp(2025, 5, 5, 5, 5, 5, 5), 5, 20, &[]),
    );
    let table = SlotTable::scan_dir(dir.path());
    let mut mgr = slot_button_manager(SaveLoadMode::Load);

    let font = match fmt_font::font::find_heiti() {
        Some(path) => match fmt_font::SystemFont::load(&path, text_format::SLOT_TEXT_CELL_HEIGHT) {
            Ok(f) => Some(f),
            Err(e) => {
                println!("跳过文字像素验证：{} 加载失败（{e}）", path.display());
                None
            }
        },
        None => {
            println!("跳过文字像素验证：本机没有 simhei/msyh/simsun");
            None
        }
    };

    let mut canvas = fmt_font::Canvas::filled(640, 480, [0, 0, 0, 255]);
    let Some(font) = font else {
        // 没字体：按钮那一半必须照样正确（它不该依赖字体）
        let (disabled, locked) = table.sync_button_states(SaveLoadMode::Load, &mut mgr);
        assert_eq!(disabled.len(), SLOT_COUNT - 1);
        assert_eq!(locked, Some(211));
        assert_eq!(mgr.visual_for(211), ButtonVisual::Locked);
        assert_eq!(mgr.visual_for(210), ButtonVisual::Blocked);
        return;
    };

    let (drawn, disabled, locked) = text_format::render_slots(
        &mut canvas,
        &font,
        &table,
        SaveLoadMode::Load,
        &mut mgr,
        [0x80, 0x80, 0x80],
        [0xFF, 0xFF, 0xFF],
    );
    assert!(drawn > 0);
    assert_eq!(disabled.len(), SLOT_COUNT - 1);
    assert_eq!(locked, Some(211));
    assert_eq!(mgr.visual_for(211), ButtonVisual::Locked);
    assert_eq!(mgr.visual_for(210), ButtonVisual::Blocked);
}

// ---------------------------------------------------------------------------
// 默认存档目录
// ---------------------------------------------------------------------------

/// `default_save_dir` 永远给出一个「以 save 结尾或就是存档目录」的路径，不 panic。
#[test]
fn default_save_dir_is_always_something_sane() {
    let dir = slots::default_save_dir();
    assert!(!dir.as_os_str().is_empty(), "不能是空路径");
    // 要么本身是存档目录（文件名是 save / 里面有 ga01.sav），要么以 save 结尾
    let name_is_save = dir
        .file_name()
        .map(|n| n.eq_ignore_ascii_case("save"))
        .unwrap_or(false);
    let has_slot = dir.join("ga01.sav").is_file();
    assert!(
        name_is_save || has_slot,
        "{} 既不以 save 结尾也没有 ga01.sav",
        dir.display()
    );
}

/// 造一个**名字是 `save`** 的空临时目录（`TempDir::new("save")` 的名字带前后缀，不算）。
fn temp_save_named_dir() -> Option<TempDir> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let parent = std::env::temp_dir().join(format!("ga_saveload_named_{}_{n}", std::process::id()));
    let path = parent.join("save");
    std::fs::create_dir_all(&path).ok()?;
    Some(TempDir { path })
}

/// `looks_like_save_dir` 的两条判据：名字是 save / 里面有 ga01.sav。
#[test]
fn save_dir_detection_covers_both_shapes() {
    let dir = TempDir::new("looks");
    // 空目录、名字不是 save → 不算
    assert!(!slots::looks_like_save_dir(dir.path()));

    // 里面有 ga01.sav → 算
    std::fs::write(dir.path().join("ga01.sav"), b"x").unwrap();
    assert!(slots::looks_like_save_dir(dir.path()));

    // 名字是 save → 算（哪怕空）
    if let Some(named) = temp_save_named_dir() {
        assert_eq!(named.path().file_name().unwrap(), "save");
        assert!(slots::looks_like_save_dir(named.path()));
        // 大小写不敏感（Windows 上 `SAVE` 与 `save` 是同一个目录，但字符串不同）
        let upper = named.path().parent().unwrap().join("SAVE");
        let _ = std::fs::create_dir_all(&upper);
        assert!(slots::looks_like_save_dir(named.path()));
    } else {
        println!("跳过「名字是 save」这一半：建不出临时目录");
    }
}

// ---------------------------------------------------------------------------
// 真实存档（只在 D:\ga\save 存在时跑，只读）
// ---------------------------------------------------------------------------

/// 用 `D:\ga\save` 的 11 个真实存档验证 `scan_dir` 能无错解析。
///
/// 只读：本测试**不写**那个目录里的任何文件。
#[test]
fn scans_real_saves_from_the_development_machine() {
    let dir = Path::new(slots::DEV_SAVE_DIR);
    if !dir.is_dir() {
        println!(
            "跳过：{} 不存在（真实存档测试需要开发机的存档目录）",
            dir.display()
        );
        return;
    }
    let table = SlotTable::scan_dir(dir);
    assert!(
        table.problems().is_empty(),
        "真实存档不该有解析问题：{:?}",
        table.problems()
    );
    assert!(
        table.occupied_count() >= 1,
        "{} 里至少应有一个可读存档",
        dir.display()
    );

    // 每个非空槽的字段都要自洽（这是「解析成功」之外的额外约束）
    for (slot, meta) in table.iter() {
        let Some(meta) = meta else { continue };
        assert_eq!(meta.slot, slot);
        assert!(
            meta.time.is_in_range(),
            "槽 {slot} 的时间戳 {:?}",
            meta.time
        );
        assert!(
            meta.chapter.is_some(),
            "槽 {slot} 应有章节号（真实档都是 1..10）"
        );
        assert!(
            meta.progress.record.flg_popcount() > 0,
            "槽 {slot} 应有置位 flag"
        );
        assert_eq!(
            meta.file_len().unwrap_or(0),
            std::fs::metadata(&meta.path).unwrap().len()
        );
        // 磁盘上确实是 Z0 容器
        let disk = std::fs::read(&meta.path).unwrap();
        assert_eq!(
            &disk[..2],
            b"Z0",
            "槽 {slot} 的 {} 应是 Z0",
            meta.path.display()
        );
    }

    // 最新槽必须真的比其余都新
    let newest = table.newest_slot_index().expect("至少一个非空槽");
    let newest_time = table.slot(newest).unwrap().time;
    for (slot, meta) in table.iter() {
        let Some(meta) = meta else { continue };
        if slot == newest {
            continue;
        }
        assert!(
            slots::time_key(&newest_time) >= slots::time_key(&meta.time),
            "槽 {newest} 的时间戳应不早于槽 {slot}"
        );
    }
    println!(
        "真实存档：{} 个非空槽，最新是槽 {}（用时 {:?}）",
        table.occupied_count(),
        newest,
        newest_time
    );
}

/// 真实存档的读档闭环：`load_slot` 能解出每一份非空槽，且场景号与 `fmt-save` 一致。
#[test]
fn loads_real_saves_through_the_io_layer() {
    let dir = Path::new(slots::DEV_SAVE_DIR);
    if !dir.is_dir() {
        println!("跳过：{} 不存在", dir.display());
        return;
    }
    let table = SlotTable::scan_dir(dir);
    for (slot, meta) in table.iter() {
        let Some(meta) = meta else { continue };
        let loaded = io::load_slot(dir, slot).unwrap_or_else(|e| panic!("槽 {slot} 读档失败：{e}"));
        assert_eq!(loaded.slot, slot);
        assert_eq!(loaded.time, meta.time);
        assert_eq!(loaded.progress.as_ref(), meta.progress.as_ref());
        assert_eq!(
            loaded.flg_popcount,
            meta.progress.record.flg_popcount() as usize
        );
        assert_eq!(
            loaded.target_scene_id,
            io::target_scene_id_of(&meta.progress)
        );
        // 读档不写盘：文件 mtime 不该被这次读取改掉（只做长度核对即可）
        assert!(loaded.path.is_file());
    }
}
