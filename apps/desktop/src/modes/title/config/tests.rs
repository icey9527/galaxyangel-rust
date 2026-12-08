//! `CONFIG` 子模块的单元测试。
//!
//! 五组：33 个按钮映射、`sync_button_locks` 的真实锁定态、`ConfigSession` 的
//! 确定/取消闭环、`save_gas1`→`load_gas1` 的真实往返、`ConfigPreviewAudio` 的降级。
//!
//! 所有需要写盘的用例都写进 `target/test_tmp/<唯一名>/`，结束前删掉自己那份
//! （与 `assets_source.rs` 的测试同一套做法，理由见 `unique_dir` 的文档）。

use std::path::PathBuf;

use fmt_save::{GasSettings, Save, TEX_DEPTH_32};
use rt_rat_scene::{ButtonVisual, RatButtonManager};

use super::gas1_io;
use super::mapping::{
    self, Group, GroupKey, OptionSlot, VolumeAction, VolumeRow, MUTE_PLACEHOLDER,
};
use super::preview::{ConfigPreviewAudio, PreviewKind};
use super::state::{ConfigOutcome, ConfigSession};
use super::*;

// ---------------------------------------------------------------------------
// 辅助
// ---------------------------------------------------------------------------

/// 一个「全默认」的设置档。
fn default_gas() -> fmt_save::Gas1 {
    fmt_save::Gas1::with_defaults()
}

/// 建一个注册了 `10..=43` 全部按钮的按钮管理器（模拟 `poscr01.rat` 的对象表）。
///
/// 贴图名按 `pobtnNN` 的真实命名规律生成（`docs/35` §3.4：`pobtn01..13` → ID 10..22、
/// `pobtn15..34` → ID 24..43），这样一个「ID ↔ 名字」的错位也会被测出来。
fn config_button_manager() -> RatButtonManager {
    let mut mgr = RatButtonManager::new();
    let mut source = 0usize;
    for mapping in mapping::all() {
        let nn = mapping.button_id - 9;
        mgr.register_button(
            mapping.button_id,
            format!("pobtn{nn:02}.t32"),
            source,
            0x3003 & rt_rat_scene::NOTIFY_MASK,
        );
        source += 1;
    }
    mgr
}

/// 每个测试一个唯一目录（并行跑测试时同名目录会互相删文件）。
///
/// 与 `assets_source.rs` 的测试同一套做法：**不用** `std::env::temp_dir()`
/// （本机 `%TEMP%` 会被 ACL 拒绝），用 `target/test_tmp`。
fn unique_dir(tag: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test_tmp")
        .join(format!(
            "config_{tag}_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

// ---------------------------------------------------------------------------
// ① 33 个按钮映射
// ---------------------------------------------------------------------------

/// ID 集合必须**恰好**是 `10..=22 ∪ 24..=43`：33 个、无重复、**不含 23**。
#[test]
fn button_ids_are_exactly_the_documented_set() {
    let ids: Vec<i32> = mapping::all().iter().map(|m| m.button_id).collect();
    assert_eq!(ids.len(), 33, "docs/97 §3.3：全部 33 个按钮");

    let mut expected: Vec<i32> = (10..=22).chain(24..=43).collect();
    assert_eq!(expected.len(), 33);
    expected.sort_unstable();
    let mut got = ids.clone();
    got.sort_unstable();
    assert_eq!(got, expected, "ID 集合必须就是 10..=22 加 24..=43");

    assert!(!ids.contains(&23), "23 在 .rat 里不存在（pobtn14 被跳过）");
    assert_eq!(mapping::for_button(23), None, "23 必须查不到");

    // 自身升序（映射表按 ID 排序，单测才能拿顺序当断言）
    assert!(
        ids.windows(2).all(|w| w[0] < w[1]),
        "表必须按 buttonID 升序"
    );
}

/// 33 行逐条核对 `docs/97` §3.3 的值表（**四个组一起**，不允许少测一组）。
#[test]
fn every_option_button_writes_the_documented_value() {
    // (按钮, 偏移槽, 写入值)——来自 `0x004D39E0..0x004D3AEC` 那 5 张表
    let expected: [(i32, OptionSlot, u32); 13] = [
        (10, OptionSlot::Unknown00, 2),
        (11, OptionSlot::Unknown00, 1),
        (12, OptionSlot::Unknown00, 0),
        (13, OptionSlot::Unknown04, 2),
        (14, OptionSlot::Unknown04, 1),
        (15, OptionSlot::Unknown04, 0),
        (16, OptionSlot::Unknown08, 0),
        (17, OptionSlot::Unknown08, 1),
        (18, OptionSlot::TexDepth, 16),
        (19, OptionSlot::TexDepth, TEX_DEPTH_32),
        (20, OptionSlot::Unknown10, 2),
        (21, OptionSlot::Unknown10, 1),
        (22, OptionSlot::Unknown10, 0),
    ];
    for (id, slot, value) in expected {
        let m = mapping::for_button(id).unwrap_or_else(|| panic!("{id} 必须有映射"));
        assert_eq!(m.group, Group::Option { slot, value }, "按钮 {id}");
        assert_eq!(m.group_key(), Some(GroupKey::Option(slot)));

        // 真的写进对应偏移（其它字段不动）
        let mut s = GasSettings::default();
        m.apply(&mut s);
        assert_eq!(slot.read(&s), value, "按钮 {id} 应写入 {value}");
        assert!(m.is_selected(&s), "写完之后这一格就是选中态");
    }
}

/// 每组的默认值（`docs/97` §3.3「默认值」列）必须让出厂设置有且只有一个选中项。
#[test]
fn defaults_select_exactly_one_button_per_group() {
    let s = GasSettings::default();
    // 默认：+0x00=1（按钮 11）、+0x04=1（14）、+0x08=1（17）、
    //       位深=32（19）、+0x10=0（22）
    let mut selected: Vec<i32> = mapping::all()
        .iter()
        .filter(|m| m.is_selected(&s))
        .map(|m| m.button_id)
        .collect();
    selected.sort_unstable();
    assert_eq!(
        selected,
        vec![11, 14, 17, 19, 22, 29, 35, 41],
        "出厂设置下每组一个：单选 11/14/17/19/22 + 三条音量行的**第 5 档**\
         （默认 700/179/658 正是三行最大值，不是静音格）"
    );

    // 每组恰好一个
    for key in mapping::GROUP_KEYS {
        let n = mapping::all()
            .iter()
            .filter(|m| m.group_key() == Some(key) && m.is_selected(&s))
            .count();
        assert_eq!(n, 1, "{key:?} 组应当恰好一个选中项，实际 {n}");
    }
}

/// 三组音量：静音格 + 5 档，值逐条来自 `docs/97` §3.3 的三张表。
#[test]
fn every_volume_button_writes_the_documented_level() {
    let rows: [(VolumeRow, i32, [i32; 5]); 3] = [
        (VolumeRow::Bgm, 24, [3050, 2151, 1389, 879, 700]),
        (VolumeRow::Voice, 30, [2520, 1630, 868, 358, 179]),
        (VolumeRow::Se, 36, [3008, 2109, 1327, 837, 658]),
    ];
    for (row, mute_id, levels) in rows {
        // 静音格
        let m = mapping::for_button(mute_id).expect("静音格必须有映射");
        assert_eq!(
            m.group,
            Group::Volume {
                row,
                action: VolumeAction::Mute {
                    placeholder: MUTE_PLACEHOLDER
                }
            },
            "{row:?} 的静音格"
        );
        let mut s = GasSettings::default();
        let prev_vol = row.volume(&s);
        m.apply(&mut s);
        assert!(row.is_muted(&s), "{row:?} 应当静音");
        assert_eq!(row.volume(&s), prev_vol, "静音只切标志位，不覆盖原档位音量");
        assert!(m.is_selected(&s));
        // 再次点击静音格：解除静音（`*a4 = (*a4 == 0)`），原档位音量仍在
        m.apply(&mut s);
        assert!(!row.is_muted(&s), "{row:?} 再点一次静音格应当解除静音");
        assert_eq!(row.volume(&s), prev_vol);

        // 5 档
        for (i, level) in levels.iter().enumerate() {
            let id = mute_id + 1 + i as i32;
            let m = mapping::for_button(id).unwrap_or_else(|| panic!("{id} 必须有映射"));
            assert_eq!(
                m.group,
                Group::Volume {
                    row,
                    action: VolumeAction::Level { level: *level }
                },
                "{row:?} 的第 {} 档",
                i + 1
            );
            let mut s = GasSettings::default();
            // 先静音，确认选档会**清掉**静音标志
            row.set_muted(&mut s, true);
            m.apply(&mut s);
            assert!(!row.is_muted(&s), "{row:?} 选档必须解除静音");
            assert_eq!(row.volume(&s), *level, "按钮 {id} 应写入 {level}");
            assert!(m.is_selected(&s));
        }
    }

    // 三行数值各不相同（不能共用一个系数）
    assert_ne!(mapping::BGM_LEVELS, mapping::VOICE_LEVELS);
    assert_ne!(mapping::VOICE_LEVELS, mapping::SE_LEVELS);
    assert_ne!(mapping::BGM_LEVELS, mapping::SE_LEVELS);
    // 静音值 4700 不在任何一行的档位里（它从不参与选档）
    for levels in [
        mapping::BGM_LEVELS,
        mapping::VOICE_LEVELS,
        mapping::SE_LEVELS,
    ] {
        assert!(
            !levels.contains(&MUTE_PLACEHOLDER),
            "4700 只是占位，不是档位"
        );
    }
}

/// 42 / 43 是动作按钮：不写设置块、不属于任何互斥组、永远不是「选中态」。
#[test]
fn confirm_and_cancel_are_actions_not_options() {
    for (id, group) in [(42, Group::ConfirmSave), (43, Group::CancelRevert)] {
        let m = mapping::for_button(id).expect("42/43 必须有映射");
        assert_eq!(m.group, group);
        assert_eq!(m.group_key(), None, "{id} 不参与互斥");
        let before = GasSettings::default();
        let mut s = before;
        m.apply(&mut s);
        assert_eq!(s, before, "{id} 不该改设置块");
        assert!(!m.is_selected(&before), "{id} 没有选中态");
    }
}

/// 互斥组：同组内 `is_selected` 至多一个为真（对任意随机设置都成立）。
#[test]
fn groups_are_mutually_exclusive_for_any_settings() {
    // 用几组有代表性的设置：默认、全 0、每组都取第一个值、每组都取最后一个值
    let mut cases: Vec<GasSettings> = Vec::new();
    cases.push(GasSettings::default());
    cases.push(GasSettings {
        unknown_00: [0; 3],
        tex_depth: 0,
        unknown_10: 0,
        volume_a: 0,
        volume_b: 0,
        volume_c: 0,
        unknown_18: 0,
        unknown_20: 0,
        unknown_28: 0,
        ..GasSettings::default()
    });
    // 每组都取「组内第一条」
    let mut s = GasSettings::default();
    for key in mapping::GROUP_KEYS {
        let first = mapping::buttons_in_group(key)[0];
        mapping::for_button(first).unwrap().apply(&mut s);
    }
    cases.push(s);
    // 每组都取「组内最后一条」
    let mut s = GasSettings::default();
    for key in mapping::GROUP_KEYS {
        let last = *mapping::buttons_in_group(key).last().unwrap();
        mapping::for_button(last).unwrap().apply(&mut s);
    }
    cases.push(s);

    for s in cases {
        for key in mapping::GROUP_KEYS {
            let n = mapping::all()
                .iter()
                .filter(|m| m.group_key() == Some(key) && m.is_selected(&s))
                .count();
            assert!(n <= 1, "{key:?} 组在 {s:?} 下选中了 {n} 个（必须 ≤ 1）");
        }
    }
}

/// 按钮 `23` 与所有界外编号都返回 `None`（不兜底、不 panic）。
#[test]
fn foreign_button_ids_are_ignored() {
    for id in [
        -1,
        0,
        1,
        9,
        23,
        44,
        45,
        110,
        210,
        242,
        999,
        i32::MIN,
        i32::MAX,
    ] {
        assert_eq!(mapping::for_button(id), None, "按钮 {id} 不该有映射");
    }
}

// ---------------------------------------------------------------------------
// ② 锁定态同步（真的调 RatButtonManager）
// ---------------------------------------------------------------------------

/// `sync_button_locks` 之后，当前设置选中的按钮真的是
/// `ButtonVisual::Locked`，其余 `10..=41` 是 `Normal`。
#[test]
fn sync_button_locks_sets_locked_visuals() {
    let mut mgr = config_button_manager();
    let session = ConfigSession::new(default_gas());
    session.sync_button_locks(&mut mgr);

    let expected_locked = session.locked_button_ids();
    assert!(!expected_locked.is_empty(), "出厂设置下每组都该有一格被锁");

    for id in mapping::LOCK_RANGE {
        let want = expected_locked.contains(&id);
        let got = mgr.visual_for(id);
        if want {
            assert_eq!(got, ButtonVisual::Locked, "按钮 {id} 应当 Locked");
        } else {
            assert_eq!(got, ButtonVisual::Normal, "按钮 {id} 应当 Normal");
        }
    }
    // 42/43 不在锁定范围里（它们没有选中态，sync 一次都没碰过它们）
    for id in [42, 43] {
        assert_eq!(
            mgr.visual_for(id),
            ButtonVisual::Normal,
            "42/43 不在 sync 范围内，必须保持 Normal"
        );
    }
}

/// 同组互斥：换一档之后，旧的解锁、新的锁定，**同组仍恰好一个 Locked**。
#[test]
fn selection_moves_lock_within_the_group_only() {
    let mut mgr = config_button_manager();
    let mut session = ConfigSession::new(default_gas());
    session.sync_button_locks(&mut mgr);
    assert_eq!(
        mgr.visual_for(11),
        ButtonVisual::Locked,
        "默认 +0x00 = 1 → 按钮 11"
    );

    // 点按钮 12（+0x00 = 0）
    match session.on_button(12) {
        ConfigOutcome::Updated { locked_buttons, .. } => {
            assert!(locked_buttons.contains(&12));
            assert!(!locked_buttons.contains(&11), "同组的旧值必须解锁");
        }
        other => panic!("点 12 应当是 Updated，实际 {other:?}"),
    }
    session.sync_button_locks(&mut mgr);
    assert_eq!(mgr.visual_for(12), ButtonVisual::Locked, "新值应当锁定");
    assert_eq!(mgr.visual_for(11), ButtonVisual::Normal, "旧值必须解锁");

    // 组内永远恰好一个 Locked
    for key in mapping::GROUP_KEYS {
        let locked: Vec<i32> = mapping::buttons_in_group(key)
            .into_iter()
            .filter(|id| mgr.visual_for(*id) == ButtonVisual::Locked)
            .collect();
        assert_eq!(
            locked.len(),
            1,
            "{key:?} 组应当恰好一个 Locked，实际 {locked:?}"
        );
    }
}

/// 换音量档也会把同组的静音格解锁（音量组是一个 `GroupKey`，6 格互斥）。
#[test]
fn volume_level_unlocks_the_mute_cell() {
    let mut mgr = config_button_manager();
    let mut session = ConfigSession::new(default_gas());
    session.sync_button_locks(&mut mgr);
    assert_eq!(
        mgr.visual_for(29),
        ButtonVisual::Locked,
        "默认 BGM 音量 700 = 第 5 档 → 按钮 29 锁定"
    );
    assert_eq!(mgr.visual_for(24), ButtonVisual::Normal, "静音格未选中");

    match session.on_button(29) {
        ConfigOutcome::Updated {
            locked_buttons,
            preview,
        } => {
            assert_eq!(
                preview,
                Some(PreviewKind::Bgm { gain: 700 }),
                "最大档 → 试听 BGM"
            );
            assert!(!locked_buttons.contains(&24), "静音格必须解锁");
            assert!(locked_buttons.contains(&29));
        }
        other => panic!("点 29 应当是 Updated，实际 {other:?}"),
    }
    session.sync_button_locks(&mut mgr);
    assert_eq!(mgr.visual_for(29), ButtonVisual::Locked);
    assert_eq!(mgr.visual_for(24), ButtonVisual::Normal);

    // 再点静音：静音格锁定，同组 5 档音量按钮同步进入 Blocked（`%sb`，对应 `sub_40D820`）
    session.on_button(24);
    session.sync_button_locks(&mut mgr);
    assert_eq!(mgr.visual_for(24), ButtonVisual::Locked);
    assert_eq!(mgr.visual_for(29), ButtonVisual::Blocked);

    // 再次点击静音格：解除静音，恢复 5 档音量按钮并重新锁定原档位 29
    session.on_button(24);
    session.sync_button_locks(&mut mgr);
    assert_eq!(mgr.visual_for(24), ButtonVisual::Normal);
    assert_eq!(mgr.visual_for(29), ButtonVisual::Locked);
}

/// 反复 sync 是**幂等**的（第二次不会因为「已经锁了」而失败成 Normal）。
#[test]
fn sync_is_idempotent() {
    let mut mgr = config_button_manager();
    let session = ConfigSession::new(default_gas());
    let first: Vec<ButtonVisual> = mapping::LOCK_RANGE.map(|id| mgr.visual_for(id)).collect();
    assert_eq!(
        first,
        mapping::LOCK_RANGE
            .map(|id| mgr.visual_for(id))
            .collect::<Vec<_>>(),
        "读两次结果相同"
    );
    session.sync_button_locks(&mut mgr);
    let once: Vec<(i32, ButtonVisual)> = mapping::LOCK_RANGE
        .map(|id| (id, mgr.visual_for(id)))
        .collect();
    session.sync_button_locks(&mut mgr);
    let twice: Vec<(i32, ButtonVisual)> = mapping::LOCK_RANGE
        .map(|id| (id, mgr.visual_for(id)))
        .collect();
    assert_eq!(once, twice, "sync 必须幂等（先全解锁再锁才做得到）");
}

// ---------------------------------------------------------------------------
// ③ ConfigSession 闭环
// ---------------------------------------------------------------------------

/// 点 `42` 交出**修改后**的设置；点 `43` 严格还原 `original`（逐字节）。
#[test]
fn confirm_returns_edited_and_cancel_restores_original_exactly() {
    let original = default_gas();

    // ---- 确定 ----
    let mut session = ConfigSession::new(original);
    session.on_button(12); // +0x00 = 0
    session.on_button(18); // 位深 16
    session.on_button(37); // SE 第一档 3008
    let edited = session.editing().settings;
    assert_ne!(edited, original.settings, "改过之后必须不同");

    match session.on_button(42) {
        ConfigOutcome::ConfirmAndSave(gas) => {
            assert_eq!(gas.settings, edited, "42 交出的是编辑镜像");
            assert_ne!(gas, original, "而且确实与进入时不同");
            assert_eq!(gas.settings.unknown_00[0], 0);
            assert_eq!(gas.settings.tex_depth, 16);
            assert_eq!(gas.settings.volume_c, 3008);
            assert_eq!(gas.settings.unknown_28, 0, "选档要解除 SE 静音");
        }
        other => panic!("点 42 应当是 ConfirmAndSave，实际 {other:?}"),
    }

    // ---- 取消 ----
    let mut session = ConfigSession::new(original);
    assert!(!session.is_dirty());
    session.on_button(20); // +0x10 = 2
    session.on_button(25); // BGM 第一档
    assert!(session.is_dirty());
    match session.on_button(43) {
        ConfigOutcome::CancelAndRevert(gas) => {
            assert_eq!(gas, original, "43 必须严格还原进入前的设置");
            assert_eq!(gas.to_bytes(), original.to_bytes(), "逐字节相同");
        }
        other => panic!("点 43 应当是 CancelAndRevert，实际 {other:?}"),
    }
    assert!(!session.is_dirty(), "取消之后会话不再脏");
    // 取消之后再点按钮，改的是还原后的镜像（不是上一份脏镜像）
    session.on_button(10);
    assert_eq!(session.editing().settings.unknown_00[0], 2);
}

/// `original` 在整个会话里**从不被写**（否则取消就还原不出原值）。
#[test]
fn original_is_never_mutated() {
    let original = default_gas();
    let mut session = ConfigSession::new(original);
    for mapping in mapping::all() {
        session.on_button(mapping.button_id);
        assert_eq!(
            *session.original(),
            original,
            "点了 {} 之后 original 变了",
            mapping.button_id
        );
    }
}

/// `on_button` 对界外按钮返回 `Ignored`，且不改任何状态。
#[test]
fn unknown_buttons_are_ignored_without_side_effects() {
    let original = default_gas();
    let mut session = ConfigSession::new(original);
    for id in [23, 0, 9, 44, 999, -1] {
        assert_eq!(session.on_button(id), ConfigOutcome::Ignored, "按钮 {id}");
        assert_eq!(*session.editing(), original, "按钮 {id} 不该改镜像");
    }
}

/// 单选组不试听，音量档按行给出正确的 `PreviewKind`。
#[test]
fn preview_kind_follows_the_volume_row() {
    let cases: [(i32, PreviewKind); 5] = [
        (25, PreviewKind::Bgm { gain: 3050 }),
        (35, PreviewKind::Voice { gain: 179 }),
        (36 + 1, PreviewKind::Se { gain: 3008 }),
        (40, PreviewKind::Se { gain: 837 }),
        (31, PreviewKind::Voice { gain: 2520 }),
    ];
    for (id, want) in cases {
        let mut session = ConfigSession::new(default_gas());
        match session.on_button(id) {
            ConfigOutcome::Updated { preview, .. } => {
                assert_eq!(preview, Some(want), "按钮 {id} 的试听")
            }
            other => panic!("按钮 {id} 应当是 Updated，实际 {other:?}"),
        }
    }
    // 单选组 / 静音格：不试听
    for id in [10, 19, 22, 24, 30, 36] {
        let mut session = ConfigSession::new(default_gas());
        match session.on_button(id) {
            ConfigOutcome::Updated { preview, .. } => {
                assert_eq!(preview, None, "按钮 {id} 不该试听")
            }
            other => panic!("按钮 {id} 应当是 Updated，实际 {other:?}"),
        }
    }
}

/// `locked_button_ids` 与 `sync_button_locks` 用同一份判据（不是两处各算一遍）。
#[test]
fn locked_ids_match_the_manager_after_sync() {
    let mut session = ConfigSession::new(default_gas());
    session.on_button(14);
    session.on_button(19);
    session.on_button(33);
    let mut mgr = config_button_manager();
    session.sync_button_locks(&mut mgr);

    let from_mgr: Vec<i32> = mapping::LOCK_RANGE
        .filter(|id| mgr.visual_for(*id) == ButtonVisual::Locked)
        .collect();
    assert_eq!(from_mgr, session.locked_button_ids());
}

/// `selected_per_group`：8 个组每组恰好一个，且覆盖全部 8 个组。
#[test]
fn every_group_has_exactly_one_selection() {
    let session = ConfigSession::new(default_gas());
    let picked = session.selected_per_group();
    assert_eq!(
        picked.len(),
        mapping::GROUP_KEYS.len(),
        "8 个组都要有选中项"
    );
    let keys: Vec<GroupKey> = picked.iter().map(|(k, _)| *k).collect();
    for key in mapping::GROUP_KEYS {
        assert!(keys.contains(&key), "{key:?} 组没有选中项");
    }
}

/// 每组按钮数：三条 3 档 / 两条 2 档 / 三条 6 格 = 3+3+2+2+3+6+6+6 = 31，
/// 加 42/43 共 33。
#[test]
fn group_sizes_add_up_to_33() {
    let total: usize = mapping::GROUP_KEYS
        .iter()
        .map(|k| mapping::buttons_in_group(*k).len())
        .sum();
    assert_eq!(total, 31, "参与互斥的按钮共 31 个");
    assert_eq!(total + 2, mapping::all().len(), "加 42/43 正好 33");

    let sizes: Vec<(GroupKey, usize)> = mapping::GROUP_KEYS
        .iter()
        .map(|k| (*k, mapping::buttons_in_group(*k).len()))
        .collect();
    assert_eq!(
        sizes,
        vec![
            (GroupKey::Option(OptionSlot::Unknown00), 3),
            (GroupKey::Option(OptionSlot::Unknown04), 3),
            (GroupKey::Option(OptionSlot::Unknown08), 2),
            (GroupKey::Option(OptionSlot::TexDepth), 2),
            (GroupKey::Option(OptionSlot::Unknown10), 3),
            (GroupKey::Volume(VolumeRow::Bgm), 6),
            (GroupKey::Volume(VolumeRow::Voice), 6),
            (GroupKey::Volume(VolumeRow::Se), 6),
        ]
    );
}

// ---------------------------------------------------------------------------
// ④ 真实读写盘（Z0 + GAS1）
// ---------------------------------------------------------------------------

/// `save_gas1` → `load_gas1`：字段逐个相同，磁盘字节也相同（真走 `fmt-save` 编解码）。
#[test]
fn save_then_load_roundtrips_field_by_field() {
    let dir = unique_dir("roundtrip");
    let path = gas1_io::settings_path_in(&dir);
    assert!(!path.exists(), "写之前不该存在：{}", path.display());

    let mut gas = default_gas();
    gas.settings.unknown_00 = [3, 2, 1];
    gas.settings.tex_depth = 16;
    gas.settings.unknown_10 = 0x1234_5678;
    gas.settings.volume_a = 3050;
    gas.settings.unknown_18 = 1;
    gas.settings.volume_b = 179;
    gas.settings.unknown_20 = 0;
    gas.settings.volume_c = 658;
    gas.settings.unknown_3c = 62;
    gas.settings.unknown_40 = 0xFEFF_E7FF;
    gas.settings.unknown_50 = [0xDC00_3FFF, 0, 0, 0, 0, 0, 0, 0];

    gas1_io::save_gas1(&path, &gas).expect("写盘应当成功");
    assert!(path.exists(), "写完之后必须存在：{}", path.display());
    assert_eq!(
        path.file_name().unwrap(),
        "ga00.sav",
        "设置档固定是 ga00.sav（槽 1）"
    );
    assert!(
        !gas1_io::tmp_path(&path).exists(),
        "临时文件必须已经被 rename 掉"
    );

    let back = gas1_io::load_gas1(&path).expect("重读应当成功");
    assert_eq!(back, gas, "整份结构往返必须相等");
    assert_eq!(back.settings, gas.settings, "逐字段相同");
    assert_eq!(
        back.settings.volumes(),
        (3050, 179, 658),
        "三个音量原样回来"
    );
    assert_eq!(back.settings.unknown_10, 0x1234_5678, "未知字段也原样");
    assert_eq!(back.settings.unknown_3c, 62);
    assert_eq!(back.settings.unknown_50[0], 0xDC00_3FFF);
    assert_eq!(back.declared_len, 144);

    // 磁盘字节：再写一遍到另一个路径，两份必须逐字节相同
    let other = dir.join("copy.sav");
    gas1_io::save_gas1(&other, &back).expect("再写一份");
    let a = std::fs::read(&path).unwrap();
    let b = std::fs::read(&other).unwrap();
    assert_eq!(a, b, "同结构的两次编码必须逐字节相同");
    // 真的是 Z0 + GAS1（不是裸结构）
    assert_eq!(&a[..2], b"Z0", "磁盘层是 Z0 容器");
    assert!(Save::decode(&a).is_ok(), "自己写出的必须能被 fmt-save 读回");
    assert!(
        matches!(Save::decode(&a), Ok(Save::Settings(_))),
        "载荷必须是设置档"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// 文件不存在时 `load_or_default` 返回出厂默认（首次启动的正常路径）。
#[test]
fn load_or_default_falls_back_when_missing() {
    let dir = unique_dir("missing");
    let path = gas1_io::settings_path_in(&dir);
    let gas = gas1_io::load_or_default(&path).expect("文件不存在不是错误");
    assert_eq!(gas, default_gas());
    assert_eq!(gas.settings.volumes(), (700, 179, 658));
    // 而「直接读」必须报错（两者语义不同）
    let err = gas1_io::load_gas1(&path).expect_err("直接读必须报错");
    assert!(err.contains("ga00.sav"), "错误信息要点出路径：{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 文件存在但坏了 → 报错，**不**静默退回默认（否则玩家以为设置被重置了）。
#[test]
fn corrupt_file_is_an_error_not_a_silent_default() {
    let dir = unique_dir("corrupt");
    let path = gas1_io::settings_path_in(&dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"not a save file at all").unwrap();

    let err = gas1_io::load_or_default(&path).expect_err("坏文件必须报错");
    assert!(
        err.contains("压缩层") || err.contains("Z0") || err.contains("载荷"),
        "错误要能看出坏在哪一层：{err}"
    );

    // 进度档（GAP0）被当成设置档读 → 明确报错，不是「当成默认值」。
    // 这是「路径错了」（读了 ga02.sav 那种进度档）最常见的表现。
    let mut record = fmt_save::ProgressRecord::default();
    record.unknown_tail_u32 = [1, 0];
    let progress = fmt_save::ProgressSave {
        time: fmt_save::SaveTime {
            year: 2025,
            month: 3,
            day_of_week: 2,
            day: 4,
            hour: 20,
            minute: 29,
            second: 33,
            millisecond: 957,
        },
        block1_len: 28,
        unknown_18: [0; 7],
        // 22/22 实测恒 460（`docs/52` §1.4），解析不靠它切分
        record_len: 460,
        record,
        // 399 字节尾（`docs/52` §七 U3：内容未确认，原样透传）
        after_record: vec![0u8; fmt_save::TRAILER_TAIL_LEN],
    };
    let payload = progress.to_bytes();
    assert_eq!(payload.len(), fmt_save::SMALL_LEN, "小进度档 881 字节");
    assert_eq!(&payload[..4], &fmt_save::GAP0_MAGIC);
    std::fs::write(&path, Save::Progress(Box::new(progress)).encode()).unwrap();
    let err = gas1_io::load_or_default(&path).expect_err("进度档不能当成设置档");
    assert!(
        err.contains("进度档") && err.contains("GAP0"),
        "错误要点名「这是进度档」：{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `save_gas1` 自动建父目录（`save/` 首次启动不存在）。
#[test]
fn save_creates_missing_parent_directories() {
    let dir = unique_dir("mkdir");
    // 故意多一层不存在的目录
    let path = dir.join("a").join("b").join("save").join("ga00.sav");
    assert!(!path.parent().unwrap().exists());
    gas1_io::save_gas1(&path, &default_gas()).expect("应当自动建目录");
    assert!(path.exists());
    assert_eq!(gas1_io::load_gas1(&path).unwrap(), default_gas());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 覆盖写：第二次写替换掉第一份（不是追加，也不是留下两份）。
#[test]
fn second_save_replaces_the_first_atomically() {
    let dir = unique_dir("overwrite");
    let path = gas1_io::settings_path_in(&dir);
    let mut first = default_gas();
    first.settings.volume_a = 3050;
    gas1_io::save_gas1(&path, &first).unwrap();

    let mut second = default_gas();
    second.settings.volume_a = 700;
    second.settings.tex_depth = 16;
    gas1_io::save_gas1(&path, &second).unwrap();

    let back = gas1_io::load_gas1(&path).unwrap();
    assert_eq!(back, second);
    assert_ne!(back, first, "旧内容必须已经被替换");
    // 目录里只有目标文件（没有残留 .tmp）
    let names: Vec<String> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec!["ga00.sav".to_owned()],
        "不该留下临时文件：{names:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

/// 默认路径的形状：`save/ga00.sav`（相对路径，与原版一致）。
#[test]
fn default_path_is_save_ga00_sav() {
    let p = gas1_io::default_settings_path();
    assert_eq!(p.file_name().unwrap(), "ga00.sav");
    assert_eq!(p.parent().unwrap().file_name().unwrap(), "save");
    assert!(p.is_relative(), "原版用相对路径，重制版也别绑死开发机目录");
    // 设置档不是进度槽位，走独立常量（槽号 1..=11 是进度档）
    assert_eq!(gas1_io::default_settings_path().file_name().unwrap(), "ga00.sav");
    assert_eq!(gas1_io::save_dir(), PathBuf::from("save"));
}

// ---------------------------------------------------------------------------
// ⑤ 试听（无容器静默降级）
// ---------------------------------------------------------------------------

/// 三个文件名逐条钉住（`config.tbl` 的 `SOUND` 段，`docs/35` §3.2）。
#[test]
fn preview_file_names_match_config_tbl() {
    assert_eq!(PreviewKind::Bgm { gain: 0 }.file_name(), "BGM_A01.wav");
    assert_eq!(PreviewKind::Voice { gain: 0 }.file_name(), "GA101111.wav");
    assert_eq!(PreviewKind::Se { gain: 0 }.file_name(), "sea_0108.wav");
    // 三路互不相同
    let names = [
        PreviewKind::Bgm { gain: 0 }.file_name(),
        PreviewKind::Voice { gain: 0 }.file_name(),
        PreviewKind::Se { gain: 0 }.file_name(),
    ];
    for (i, a) in names.iter().enumerate() {
        for b in &names[i + 1..] {
            assert_ne!(a, b);
        }
    }
    // 增益原样保留
    assert_eq!(PreviewKind::Bgm { gain: 3050 }.gain(), 3050);
    assert_eq!(PreviewKind::Voice { gain: 179 }.gain(), 179);
    assert_eq!(PreviewKind::Se { gain: 658 }.gain(), 658);
}

/// 没有容器时：`play` 返回 `false`、不 panic、计数与诊断说清原因（静默降级）。
#[test]
fn preview_degrades_silently_without_containers() {
    let mut audio = ConfigPreviewAudio::open_with(Err("模拟：容器打不开".to_owned()));
    assert!(!audio.is_available());
    assert_eq!(audio.counts(), (0, 0));
    assert!(
        !audio.diagnostics().is_empty(),
        "必须留下失败原因（不静默吞掉）"
    );
    assert!(audio.diagnostics()[0].contains("模拟"));

    for kind in [
        PreviewKind::Bgm { gain: 700 },
        PreviewKind::Voice { gain: 179 },
        PreviewKind::Se { gain: 658 },
    ] {
        assert!(!audio.play(kind), "没有容器时必须返回 false");
    }
    // 请求被记下了，但一条线程都没起（不会挂住进程）
    assert_eq!(audio.counts(), (3, 0));
    audio.request_stop_all(); // 空操作，但不应 panic
}

/// 三路各自一个槽：同一行重播只用一个槽，跨行不互相顶掉（用计数器间接验证）。
#[test]
fn preview_rows_are_distinct_channels() {
    use super::preview::PreviewRow;
    assert_eq!(PreviewKind::Bgm { gain: 0 }.row(), PreviewRow::Bgm);
    assert_eq!(PreviewKind::Voice { gain: 0 }.row(), PreviewRow::Voice);
    assert_eq!(PreviewKind::Se { gain: 0 }.row(), PreviewRow::Se);
    // 下标 0/1/2 互不相同（这是「跨行不打断」的前提）
    let idx = [
        PreviewKind::Bgm { gain: 0 }.row().index_for_test(),
        PreviewKind::Voice { gain: 0 }.row().index_for_test(),
        PreviewKind::Se { gain: 0 }.row().index_for_test(),
    ];
    assert_eq!(idx, [0, 1, 2]);
}

// ---------------------------------------------------------------------------
// ⑥ 场景识别
// ---------------------------------------------------------------------------

/// `poscr01..04.rat` 与 `TEX16` 的 `coscr01..04.rat` 四种形态都认，其它界面不认。
#[test]
fn is_config_scene_accepts_only_the_four_variants() {
    for rat in variant_rat_names() {
        assert!(is_config_scene(rat), "{rat} 应当被认出");
        assert!(is_config_scene(&rat.to_ascii_uppercase()), "大小写不敏感");
        assert!(
            is_config_scene(&format!(r"dat\gadat032.pak+{rat}")),
            "FN_BASE 拼好的成员路径也要认"
        );
    }
    for rat in ["coscr01.rat", "coscr02.rat", "coscr03.rat", "coscr04.rat"] {
        assert!(is_config_scene(rat), "{rat} (TEX16) 应当被认出");
        assert!(is_config_scene(&rat.to_ascii_uppercase()), "大小写不敏感");
        assert!(
            is_config_scene(&format!(r"dat\gadat032.pak+{rat}")),
            "TEX16 成员路径也要认"
        );
    }
    assert_eq!(
        variant_rat_names(),
        ["poscr01.rat", "poscr02.rat", "poscr03.rat", "poscr04.rat"]
    );
    for name in [
        "",
        "poscr00.rat",
        "poscr05.rat",
        "coscr00.rat",
        "coscr05.rat",
        "poscr01.t32",
        "ptscr00.rat",
        "pdscr00.rat",
        "pfscr00.rat",
        "pxscr00.rat",
    ] {
        assert!(!is_config_scene(name), "{name:?} 不该被当成 CONFIG");
    }
}

/// 键 → `.rat`（`config.tbl` 的 4 条，`docs/97` §3.1）。
#[test]
fn keys_map_to_the_documented_rats() {
    assert_eq!(rat_for_key("CONFIG"), Some("poscr01.rat"));
    assert_eq!(rat_for_key("DISABLE_V"), Some("poscr02.rat"));
    assert_eq!(rat_for_key("DISABLE_A"), Some("poscr03.rat"));
    assert_eq!(rat_for_key("DISABLE_AV"), Some("poscr04.rat"));
    assert_eq!(
        rat_for_key("config"),
        Some("poscr01.rat"),
        "键名大小写不敏感"
    );
    assert_eq!(rat_for_key("NOPE"), None);
}

/// 表里 24..=41 的 `level` 必须与 `VolumeRow::levels()` 逐项一致。
///
/// 这条把「行的档位表」与「按钮表里的具体值」绑在一起：改了其中一处而漏掉
/// 另一处，玩家点下去听到的音量与界面上高亮的位置就会不一致。
#[test]
fn volume_button_levels_match_the_row_tables() {
    for row in [VolumeRow::Bgm, VolumeRow::Voice, VolumeRow::Se] {
        let table = row.levels();
        let from_buttons: Vec<i32> = mapping::all()
            .iter()
            .filter(|m| matches!(m.group, Group::Volume { row: r, action: VolumeAction::Level { .. } } if r == row))
            .map(|m| match m.group {
                Group::Volume { action: VolumeAction::Level { level }, .. } => level,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            from_buttons,
            table.to_vec(),
            "行 {row:?} 的按钮档位必须与 levels() 一致"
        );
        // 出厂默认值必须出现在档位表里（否则「默认」点不出高亮）
        assert!(
            table.contains(&row.default_volume()),
            "行 {row:?} 的出厂默认值 {} 必须在档位表 {table:?} 里",
            row.default_volume()
        );
    }
}

/// B3：`CONFIG` BGM 试听退场淡出时长为 500 ms（`SetFadeOut(..., 0x1F4)`），VOICE / SE 单次播放且 100 ms 淡出。
#[test]
fn preview_requests_match_original_looping_and_fade_out() {
    let bgm = PreviewKind::Bgm { gain: 700 }.request();
    assert!(bgm.looping);
    assert_eq!(bgm.fade_out_ms, 500);

    let voice = PreviewKind::Voice { gain: 179 }.request();
    assert!(!voice.looping);
    assert_eq!(voice.fade_out_ms, 100);

    let se = PreviewKind::Se { gain: 658 }.request();
    assert!(!se.looping);
    assert_eq!(se.fade_out_ms, 100);
}

// ---------------------------------------------------------------------------
// ⑥ DISABLE_V / DISABLE_A / DISABLE_AV 限制模式
// ---------------------------------------------------------------------------

#[test]
fn disable_v_disables_whole_voice_row() {
    let session = ConfigSession::new_with(
        default_gas(),
        Restrictions {
            voice: true,
            restricted_items: false,
        },
    );
    let mut mgr = config_button_manager();
    session.sync_button_locks(&mut mgr);

    for id in 30..=35 {
        assert!(
            !mgr.button(id).expect("按钮存在").enabled,
            "DISABLE_V 时语音行按钮 {id} 必须禁用"
        );
    }
    for id in (24..=29).chain(36..=41).chain(20..=22) {
        assert!(
            mgr.button(id).expect("按钮存在").enabled,
            "仅 DISABLE_V 时按钮 {id} 不应被禁用"
        );
    }
}

#[test]
fn disable_v_blocks_voice_button_click() {
    let mut session = ConfigSession::new_with(
        default_gas(),
        Restrictions {
            voice: true,
            restricted_items: false,
        },
    );
    let before = *session.editing();
    for id in 30..=35 {
        assert!(
            matches!(session.on_button(id), ConfigOutcome::Blocked { button_id, .. } if button_id == id),
            "DISABLE_V 下点击语音按钮 {id} 必须返回 Blocked"
        );
        assert_eq!(*session.editing(), before, "Blocked 不得改写 editing");
    }
}

#[test]
fn restricted_items_disable_20_22() {
    let mut session = ConfigSession::new_with(
        default_gas(),
        Restrictions {
            voice: false,
            restricted_items: true,
        },
    );
    let mut mgr = config_button_manager();
    session.sync_button_locks(&mut mgr);

    for id in 20..=22 {
        assert!(
            !mgr.button(id).expect("按钮存在").enabled,
            "DISABLE_A 时按钮 {id} 必须禁用"
        );
    }
    for id in 30..=35 {
        assert!(
            mgr.button(id).expect("按钮存在").enabled,
            "仅 DISABLE_A 时语音行按钮 {id} 不应禁用"
        );
    }
    let before = *session.editing();
    for id in 20..=22 {
        assert!(
            matches!(session.on_button(id), ConfigOutcome::Blocked { button_id, .. } if button_id == id),
            "DISABLE_A 下点击受限按钮 {id} 必须返回 Blocked"
        );
        assert_eq!(*session.editing(), before, "Blocked 不得改写 editing");
    }
}

#[test]
fn title_vs_ingame_variant_selection() {
    assert_eq!(
        (
            Restrictions::none().key_for(),
            Restrictions::none().variant_for()
        ),
        ("CONFIG", "poscr01.rat")
    );
    let disable_v = Restrictions {
        voice: true,
        restricted_items: false,
    };
    assert_eq!(
        (disable_v.key_for(), disable_v.variant_for()),
        ("DISABLE_V", "poscr02.rat")
    );
    let disable_a = Restrictions {
        voice: false,
        restricted_items: true,
    };
    assert_eq!(
        (disable_a.key_for(), disable_a.variant_for()),
        ("DISABLE_A", "poscr03.rat")
    );
    let disable_av = Restrictions {
        voice: true,
        restricted_items: true,
    };
    assert_eq!(
        (disable_av.key_for(), disable_av.variant_for()),
        ("DISABLE_AV", "poscr04.rat")
    );
}
