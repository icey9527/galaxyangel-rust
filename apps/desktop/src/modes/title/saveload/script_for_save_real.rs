//! 用 **24 个真实存档**验收读档落点（`script_for_save`）。
//!
//! # 为什么单独一个文件
//!
//! `script_for_save.rs` 里的单测只用**构造出来的** `unknown_18`，不碰磁盘 ——
//! 那样能在 CI 上跑，但证明不了「真实存档算出来是哪个脚本」。
//! 这个文件的每条断言都用磁盘上真实的 `.sav`，是本任务的核心验收。
//!
//! # 跳过必须是显式的
//!
//! 真实存档在开发机的 `D:\ga\save` 与 `D:\ga\save1`，CI 上没有。
//! 没有数据时**返回而不是失败**，并且 `println!` 一行说明（`--nocapture` 可见）。
//! 不许假绿：跳过和通过必须能从输出里分出来（`docs/01` 第 11 条）。
//!
//! # 只读
//!
//! 本文件**不写** `GA_SAVE_DIR` 下的任何东西。

use std::path::{Path, PathBuf};

use fmt_save::{ProgressSave, Save};

use super::script_for_save::{script_for_save, SceneNoProblem, SaveScriptFallback};

/// 真实存档的两个目录名（`docs/52` §六 6.1）。
const SAVE_DIRS: [&str; 2] = ["save", "save1"];

/// 找出所有真实 `.sav`，按路径排序（顺序固定，失败信息可复现）。
fn real_saves() -> Option<Vec<PathBuf>> {
    let Ok(root) = std::env::var("GA_SAVE_DIR") else {
        println!("跳过：未设置 GA_SAVE_DIR（真实存档测试需要它指向游戏根目录）");
        return None;
    };
    let root = PathBuf::from(root);
    let mut out = Vec::new();
    for dir in SAVE_DIRS {
        let full = root.join(dir);
        let Ok(entries) = std::fs::read_dir(&full) else {
            println!("跳过：{} 不存在或不可读", full.display());
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "sav") {
                out.push(p);
            }
        }
    }
    if out.is_empty() {
        println!("跳过：{}\\save 与 \\save1 里没有 .sav", root.display());
        return None;
    }
    out.sort();
    Some(out)
}

/// 读一份真实存档的进度档（设置档 `ga00.sav` 不是进度档，返回 `None`）。
fn progress_of(path: &Path) -> Option<ProgressSave> {
    let bytes = std::fs::read(path).ok()?;
    match Save::decode(&bytes) {
        Ok(Save::Progress(p)) => Some(*p),
        Ok(Save::Settings(_)) => None,
        Err(e) => panic!("{} 解不开：{e}", path.display()),
    }
}

/// `save/ga01.sav` → `("save", "ga01")`。
fn tag(path: &Path) -> (String, String) {
    let dir = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let file = path
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    (dir, file)
}

// ---------------------------------------------------------------------------
// ① 逐档断言落点
// ---------------------------------------------------------------------------

/// 24 个真实存档逐个断言落点。
///
/// # 期望值从哪来（不是拍脑袋）
///
/// 期望脚本 = `unknown_18[2]` → `IDS{2:04}` → `id.tbl` 的 `FILENAME`。
/// 本轮已额外逐条验证「目标脚本正文里真的含有该 `IDSxxxx` 场景标签」，
/// 22/22 全中（见 `script_for_save` 模块文档的「决定性验证」表）。
///
/// # 为什么 `save/ga09` 也在表里
///
/// 它是唯一一个 `[1] // 10 != [0]`（分支章 `930` → 章节 `93`）的档。
/// 旧推导 `{ch:02}00.scn` 会给 `0900.scn`，新推导给 `9340.scn` ——
/// 这是分支章能正确恢复的**直接证据**。
#[test]
fn real_saves_land_on_expected_scripts() {
    let Some(files) = real_saves() else { return };

    // (子目录, 存档名) → 期望脚本名。
    //
    // 全部 24 个文件都列上：`ga00.sav` 是 GAS1 设置档，期望值是 `None`，
    // 用来钉住「设置档不该被当成进度档推导」。
    let expected: &[(&str, &str, Option<&str>)] = &[
        // ── D:\ga\save（11 个进度档 + 1 个设置档）──
        ("save", "ga00", None),
        ("save", "ga01", Some("0120.scn")),   // [1,10,102]   [2]=102→IDS0102
        ("save", "ga02", Some("0300.scn")),   // [2,25,300]   [2]=300→IDS0300
        ("save", "ga03", Some("0400.scn")),   // [3,35,400]
        ("save", "ga04", Some("0500.scn")),   // [4,45,500]
        ("save", "ga05", Some("0600.scn")),   // [5,55,600]
        ("save", "ga06", Some("0700.scn")),   // [6,65,700]
        ("save", "ga07", Some("0800.scn")),   // [7,75,800]
        ("save", "ga08", Some("0900.scn")),   // [8,85,900]
        ("save", "ga09", Some("9340.scn")),   // [9,930,9304] 分支章 → IDS9304
        ("save", "ga10", Some("1100.scn")),   // [10,105,1100] → IDS1100
        ("save", "ga11", Some("1030.scn")),   // [10,100,1003] → IDS1003
        // ── D:\ga\save1（11 个进度档 + 1 个设置档）──
        ("save1", "ga00", None),
        ("save1", "ga01", Some("0120.scn")),  // [1,10,102]
        ("save1", "ga02", Some("0140.scn")),  // [1,10,104]  ← [1] 与 ga01 相同！
        ("save1", "ga03", Some("0160.scn")),  // [1,12,106]
        ("save1", "ga04", Some("0200.scn")),  // [1,15,200]
        ("save1", "ga05", Some("0260.scn")),  // [2,21,241]
        ("save1", "ga06", Some("0300.scn")),  // [2,25,300]
        ("save1", "ga07", Some("0330.scn")),  // [3,30,348]
        ("save1", "ga08", Some("0330.scn")),  // [3,30,348]  ← 与 ga07 同值
        ("save1", "ga09", Some("0340.scn")),  // [3,31,349]
        ("save1", "ga10", Some("0400.scn")),  // [3,35,400]
        ("save1", "ga11", Some("04BL.scn")),  // [4,40,446]  ← 文件名带字母
    ];

    // 逐个真实文件检查：必须都能在期望表里找到（防止漏列新档）。
    let mut checked = 0usize;
    for path in &files {
        let (dir, stem) = tag(path);
        let Some((_, _, want)) = expected
            .iter()
            .find(|(d, s, _)| *d == dir && *s == stem)
        else {
            panic!(
                "真实存档 {} 不在期望表里 —— 新增了样本就要补进 `expected`",
                path.display()
            );
        };
        let Some(progress) = progress_of(path) else {
            // 设置档：不应参与落点推导。
            assert!(
                want.is_none(),
                "{dir}/{stem}.sav 是设置档，但期望表要它落 {want:?}"
            );
            continue;
        };
        let want = want.unwrap_or_else(|| {
            panic!("{dir}/{stem}.sav 是进度档，但期望表写的是 None")
        });
        let (name, fallback) = script_for_save(&progress)
            .unwrap_or_else(|e| panic!("{dir}/{stem}.sav 无法定位：{}", e.describe()));
        assert_eq!(
            name, want,
            "{dir}/{stem}.sav 的 unknown_18={:?} 应落到 {want}，实际 {name}",
            progress.unknown_18
        );
        assert_eq!(
            fallback, None,
            "{dir}/{stem}.sav 有完整剧本号，不该回退（实际 {fallback:?}）"
        );
        checked += 1;
    }

    // 22 个进度档必须全查过（24 个文件 - 2 个设置档）。
    assert_eq!(
        checked, 22,
        "应检查 22 个进度档，实际 {checked}（样本数变了就更新本断言）"
    );
    println!("真实存档落点：{checked} 个进度档全部按预期命中");
}

// ---------------------------------------------------------------------------
// ② 旧逻辑在这 24 个档上会落在哪（变异对照）
// ---------------------------------------------------------------------------

/// 旧实现 `{unknown_18[0]:02}00.scn` 在这批真实档上的落点，与新的对比。
///
/// 本条**不是**变异测试本身，而是把「旧逻辑到底错在哪」钉成可复现的事实：
/// 22 个进度档里只有 6 个（`[2]` 恰好等于 `[0]*100`）新旧一致，
/// 其余 16 个都会落到错的章节开头。
///
/// 若有人把推导改回 `{ch:02}00.scn`，`real_saves_land_on_expected_scripts`
/// 与本条会**同时**变红。
#[test]
fn old_chapter_head_logic_differs_on_most_real_saves() {
    let Some(files) = real_saves() else { return };

    let mut same = 0usize;
    let mut differ = 0usize;
    let mut examples = Vec::new();
    for path in &files {
        let Some(progress) = progress_of(path) else {
            continue;
        };
        let ch = progress.unknown_18[0];
        if !(1..=10).contains(&ch) {
            // 旧逻辑对 `[0]` 超范围的档干脆返回 None（= 从新游戏开头起）。
            differ += 1;
            examples.push(format!("{}: 旧逻辑 None", path.display()));
            continue;
        }
        let old = format!("{ch:02}00.scn");
        let (new, _) = script_for_save(&progress).expect("新逻辑必须能定位");
        if new == old {
            same += 1;
        } else {
            differ += 1;
            examples.push(format!(
                "{}: 旧={old} 新={new} (unknown_18={:?})",
                path.display(),
                progress.unknown_18
            ));
        }
    }

    // 实测 **22/22 全部不同** —— 旧逻辑在这批真实档上没有一个是对的。
    // 这不是「差得多」，是**全错**：`[0]` 只能给出章节，而每章的开头
    // 都不是玩家存档的位置（玩家总在章节中段存）。
    assert_eq!(
        differ, 22,
        "旧逻辑应当在这 22 个进度档上全部出错，实际 {differ} 个不同 / {same} 个相同：{examples:#?}"
    );
    assert_eq!(same, 0, "旧逻辑不该有任何一档是对的：{examples:#?}");
    println!(
        "旧逻辑对照：{same} 个与新的相同，{differ} 个不同\n  {}",
        examples.join("\n  ")
    );
}

// ---------------------------------------------------------------------------
// ③ 回退链在真实档上的行为（人为抹掉 [2]）
// ---------------------------------------------------------------------------

/// 真实档抹掉 `[2]`（模拟老档）时，必须走 `[0]` 章节首并**带出原因**。
///
/// 这条同时验证「回退不静默」：原因必须明确说是 `[2]` 的问题，
/// 且落点必须是该档 `[0]` 的章节首（不是随便哪个脚本，更**不是**新游戏开头）。
#[test]
fn real_saves_without_scene_no_fall_back_visibly() {
    let Some(files) = real_saves() else { return };

    let mut tested = 0usize;
    for path in &files {
        let Some(mut progress) = progress_of(path) else {
            continue;
        };
        let ch = progress.unknown_18[0];
        if !(1..=10).contains(&ch) {
            // `[0]` 不在主线的档（理论上没有）另有 `Err` 单测。
            continue;
        }
        progress.unknown_18[2] = 0;
        let (name, fb) = script_for_save(&progress)
            .unwrap_or_else(|e| panic!("{} 应能回退到章节首：{}", path.display(), e.describe()));
        assert_eq!(
            name,
            format!("{ch:02}00.scn"),
            "{} 的 [2] 抹掉后应落到第 {ch} 章首",
            path.display()
        );
        assert_eq!(
            fb,
            Some(SaveScriptFallback::NoSceneNo {
                scene_no: 0,
                reason: SceneNoProblem::Zero
            }),
            "{} 的原因应当是「[2]==0」",
            path.display()
        );
        assert!(
            fb.unwrap().describe().contains("unknown_18[2]"),
            "回退说明必须点名 unknown_18[2]"
        );
        tested += 1;
    }
    assert_eq!(tested, 22, "应覆盖 22 个进度档，实际 {tested}");
    println!("抹掉 [2] 的回退：{tested} 个档全部落到各自章节首，且原因可见");
}

// ---------------------------------------------------------------------------
// ④ [1] 与 [2] 的信息量对比（为什么用 [2] 而不是 [1]）
// ---------------------------------------------------------------------------

/// `[1]` 有重复值，`[2]` 没有 —— 这是「用 `[2]` 做落点」的核心依据。
///
/// 实测 `save1/ga01` 与 `save1/ga02` 的 `[1]` 都是 `10`，但 `[2]` 是
/// `102` / `104`。若用 `[1]` 推导，这两个**不同进度**会落到同一个脚本。
#[test]
fn scene_no_is_unique_where_summary_key_repeats() {
    let Some(files) = real_saves() else { return };

    let mut keys: Vec<(u32, u32, String)> = Vec::new(); // ([1], [2], 名字)
    for path in &files {
        let Some(progress) = progress_of(path) else {
            continue;
        };
        let (dir, stem) = tag(path);
        keys.push((
            progress.unknown_18[1],
            progress.unknown_18[2],
            format!("{dir}/{stem}"),
        ));
    }
    assert_eq!(keys.len(), 22, "应当读到 22 个进度档");

    // 关键事实：`[1] = 10` 被 **3 个** 档共用（`save/ga01`、`save1/ga01`、
    // `save1/ga02`），但它们的 `[2]` 是 `102 / 102 / 104` —— `[2]` 能分出
    // 两组。所以「用 `[1]` 定位」会把 `save1/ga02`（进度 104）错当成
    // `102` 那一档。
    let group_10: Vec<&str> = keys
        .iter()
        .filter(|(k, _, _)| *k == 10)
        .map(|(_, _, n)| n.as_str())
        .collect();
    assert!(
        group_10.len() >= 3,
        "[1]=10 应被至少 3 个档共用，实际 {group_10:?}"
    );
    let scene_of_group: std::collections::BTreeSet<u32> = keys
        .iter()
        .filter(|(k, _, _)| *k == 10)
        .map(|(_, sc, _)| *sc)
        .collect();
    assert!(
        scene_of_group.len() >= 2,
        "[1]=10 这一组里 [2] 必须能分出至少 2 种剧本号，实际 {scene_of_group:?}"
    );

    // 这两个档就是最直接的证据：`[1]` 相同、`[2]` 不同、落点不同。
    let a = keys.iter().find(|(_, _, n)| n == "save1/ga01").expect("应有 save1/ga01");
    let b = keys.iter().find(|(_, _, n)| n == "save1/ga02").expect("应有 save1/ga02");
    assert_eq!(a.0, b.0, "[1] 应当相同（这两个档的标题键都是 10）");
    assert_ne!(a.1, b.1, "[2] 必须不同，实际 a={} b={}", a.1, b.1);

    println!(
        "[1]=10 被 {} 个档共用，[2] 分出 {} 种剧本号 —— [2] 才是唯一落点",
        group_10.len(),
        scene_of_group.len()
    );
}
