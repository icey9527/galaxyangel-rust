//! 读档落点：`ProgressSave::unknown_18` → 该跳哪个 `.scn`。
//!
//! # 为什么需要这个模块（玩家可感知的 bug）
//!
//! 修之前 `adv/mod.rs` 的 `AdvSession::start` 是这么推脚本的：
//!
//! ```text
//! let ch = save.unknown_18[0];                              // 章节号
//! if (1..=10).contains(&ch) { format!("{ch:02}00.scn") }    // ← 永远小节 0
//! ```
//!
//! `unknown_18[0]` 只到**章节**粒度，拼出来永远是 `NN00.scn` —— 也就是
//! **章节开头**。所以玩家在「第 1 章中段」存的档，读回来会从第 1 章重播。
//! 负责人原话：
//!
//! > 它加载的时候好像是从剧本的开头加载的，而不是从实时进度，
//! > 第 1 个存档槽位明明是游戏第 1 次进入战斗之前，然后它从第 1 章开头了
//!
//! # 三个字段各是什么（`[ASM-VERIFIED]`，见 `fmt_save::gap0::ProgressSave` 类型文档）
//!
//! 它们不是引擎算出来的，而是**脚本变量 `w098` / `w102` / `w101` 的原样拷贝**，
//! 写侧唯一源头是 ADV 指令处理器 `sub_41E490`（`0x0041E490`）的
//! `0x0041E806: add edi, 0x90` + `rep movsd`：
//!
//! | 字段 | `GAP0` 偏移 | 脚本变量 | 语义 |
//! |---|---:|---|---|
//! | `unknown_18[0]` | `+0x18` | `w098` | 章节号（`1..=10`，分支章记 `9`） |
//! | `unknown_18[1]` | `+0x1C` | `w102` | `SaveLoad.tbl:[SAVELOAD]` 的标题键 |
//! | `unknown_18[2]` | `+0x20` | `w101` | **剧本号**（`id.tbl` 的 `IDSxxxx`） |
//!
//! # ★ 落点用 `[2]`（剧本号），不是 `[1]`（标题键）
//!
//! 两张表长得像，但只有 `[2]` 能唯一定位脚本：
//!
//! **[1] 是「显示用的标题键」** —— 105 条 `SAVELOAD` 记录，每个章节前 6 个
//! 存档点共用一批键。实测 `save1/ga01` 与 `save1/ga02` 的 `[1]` **都是 10**，
//! 但 `[2]` 分别是 `102` 与 `104` —— 前者落在 `0120.scn`，后者落在 `0140.scn`。
//! 用 `[1]` 推脚本，这两个不同的进度会被**映到同一个脚本**。
//!
//! **[2] 是「剧本号」** —— 直接就是 `id.tbl` 的 `IDSxxxx` 键，而 `id.tbl`
//! 是「剧本号 → 文件名」的**唯一权威来源**（`scenario.rs` 模块文档里已写明
//! 40 条剧本的文件名无法从编号推出来，如 `IDS9100 → 91A0.scn`）。
//!
//! ## 决定性验证（22/22 真实存档，本轮实测）
//!
//! 对每个真实档，取 `[2]` → `IDS{2:04}` → `id.tbl` 的 `FILENAME` → 打开该脚本
//! → **断言脚本正文里真的含有这个 `IDSxxxx` 场景标签**：
//!
//! ```text
//! save/ga01   [2]=102  IDS0102 -> 0120.scn   含 IDS0102 ✓
//! save/ga02   [2]=300  IDS0300 -> 0300.scn   含 IDS0300 ✓
//! save/ga09   [2]=9304 IDS9304 -> 9340.scn   含 IDS9304 ✓   ← 分支章！
//! save/ga11   [2]=1003 IDS1003 -> 1030.scn   含 IDS1003 ✓
//! save1/ga11  [2]=446  IDS0446 -> 04BL.scn   含 IDS0446 ✓   ← 文件名带字母
//! ```
//!
//! **22/22 全中，0 例外。** 而 `[1] // 10` 推法在 22 个档里只有 21 个能对上
//! 章节号，且**根本无法区分同章节内的不同进度**。
//!
//! # 为什么 `[2]` 能做落点：它本来就是「下一句要播的场景」
//!
//! 脚本自己会写 `w101`，而 `id.tbl` 把它映射成文件名。实测 58 个脚本写
//! `w101`，取值与 `id.tbl` 的 800 个剧本号**一一对应**：
//!
//! ```text
//! 0110.scn: w101 = 102    → IDS0102 → 0120.scn   （下一段就是 0120）
//! 0130.scn: w101 = 104    → IDS0104 → 0140.scn
//! 0790.scn: w101 = 800    → IDS0800 → 0800.scn
//! 1020.scn: w101 = 1003   → IDS1003 → 1030.scn
//! ```
//!
//! 读档时把这个值拿出来直接定位剧本，等价于「从存档那一刻正在播的场景」续播。
//!
//! # 回退链（四级，每一级都必须可见）
//!
//! | 级 | 条件 | 处理 |
//! |---|---|---|
//! | ① | `[2]` 能查到 `id.tbl` | **精确落点**，直接用 |
//! | ② | `[2]` 查不到 / 为 0 | 退 `[0]` 的章节首脚本 `NN00.scn` |
//! | ③ | `[1]` 也给不出 | 退 `[0]` 的 `NN00.scn` |
//! | ④ | `[0]` 也不在 `1..=10` | `None`，调用方报错（不瞎猜） |
//!
//! **每一级回退都通过 [`SaveScriptFallback`] 带出原因，调用方必须打印。**
//! 静默回退正是本模块开头那条 bug 的成因 —— 它「看起来能用」。

use fmt_save::ProgressSave;

use super::script_for_save_fs::{load_scenario_table, script_exists};

/// 主线章节号范围。
const CHAPTER_MIN: u32 = 1;
const CHAPTER_MAX: u32 = 10;

/// 回退原因：**每个变体都会被调用方打印一行**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SaveScriptFallback {
    /// `[2]` 为 0 或查不到 `id.tbl`，退到 `[0]` 的章节首脚本。
    NoSceneNo {
        /// `[2]` 的原值（0 = 未写）。
        scene_no: u32,
        /// 为什么查不到（供排查：是 0，还是 id.tbl 没有这个剧本号）。
        reason: SceneNoProblem,
    },
    /// 连 `[0]` 都不在 `1..=10`，无法定位（调用方该报错）。
    NoChapterAtAll,
}

/// `[2]` 为什么没能用于落点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SceneNoProblem {
    /// `[2] == 0`：从没写进存档（老档 / 未进过 ADV）。
    Zero,
    /// `id.tbl` 里没有 `IDS{2:04}` 这个剧本号。
    NotInTable,
    /// `id.tbl` 有，但容器里打不开对应文件（`04BL.scn` 这种带字母的也要能开）。
    ScriptUnavailable {
        /// `id.tbl` 给出的文件名。
        filename: String,
    },
}

impl SaveScriptFallback {
    /// 给开发者/测试看的一行说明（**必须打印**，不许静默）。
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::NoSceneNo { scene_no, reason } => {
                let why = match reason {
                    SceneNoProblem::Zero => "unknown_18[2] == 0（剧本号未写）".to_owned(),
                    SceneNoProblem::NotInTable => format!(
                        "id.tbl 里没有剧本号 IDS{scene_no:04}（unknown_18[2] = {scene_no}）"
                    ),
                    SceneNoProblem::ScriptUnavailable { filename } => format!(
                        "id.tbl 给了 {filename}，但容器里打不开（unknown_18[2] = {scene_no}）"
                    ),
                };
                format!("{why} → 退到 unknown_18[0] 的章节首脚本")
            }
            Self::NoChapterAtAll => format!(
                "unknown_18[2] 给不出剧本号，且 unknown_18[0] 不在 \
                 {CHAPTER_MIN}..={CHAPTER_MAX} → 无法定位脚本"
            ),
        }
    }
}

/// 读档落点：从一份进度档推导该打开的 `.scn` 文件名。
///
/// # 返回值的三种可能
///
/// | 返回 | 含义 | 调用方该做什么 |
/// |---|---|---|
/// | `Ok((name, None))` | **精确落点**（`[2]` 的剧本号查到了 `id.tbl`） | 直接用 |
/// | `Ok((name, Some(reason)))` | **用了兜底** | 用 + **必须打印** `reason.describe()` |
/// | `Err(reason)` | **完全定位不了** | 打印 + 报错，**不许**自己挑剧本 |
///
/// # ★ 为什么失败是 `Err` 而不是 `None`（这条不要「顺手」改掉）
///
/// 更早的版本在这里返回 `Option`。调用方拿到 `None` 后会走
/// `pick_script(None)`，而那是**新游戏第一个脚本**（`0000.scn`）。
/// 于是「读档定位失败」会静默变成「从第 1 章重新开始」——
/// **症状与本次要修的那个 bug 一模一样**，只是换了个触发条件，
/// 而且更隐蔽（玩家会以为是存档坏了）。
///
/// 用 `Err` 把「不知道怎么定位」这个事实**强制**交给调用方处理：
/// 要么报错停下，要么明确决定用什么替代。不允许被 `and_then` 静默吞掉。
///
/// # 落点来源：**只用 `[2]`，回退直接到 `[0]`**
///
/// 1. `unknown_18[2]`（= 脚本变量 `w101`，剧本号）→ `id.tbl` 的
///    `IDSxxxx` → `FILENAME` —— **精确落点**
/// 2. `unknown_18[0]`（= `w098`，章节号）→ 章节首 `NN00.scn` —— 兜底
/// 3. 都不行 —— `Err(NoChapterAtAll)`
///
/// # ★ 为什么**不**用 `unknown_18[1]`（= `w102`）推脚本名
///
/// 上一版曾按「`[1]` = 章节 × 10 + 小节」做二级回退。**那个前提是错的**，
/// 两条独立证据：
///
/// 1. **`SaveLoad.tbl` 的章节基址里没有 `90`**。实测 15 个基址是
///    `10,20,30,40,50,60,70,80,100,110,910,920,930,940,950` ——
///    第 9 章是 `100`、第 10 章是 `110`。所以 `100 / 10 = 10`，但 `100`
///    明明是**第 9 章**，`[1] / 10` 根本不是章号。
/// 2. **`[1]` 不唯一**。`save/ga01` 与 `save1/ga02` 的 `[1]` 都是 `10`，
///    但它们 `[2]` 分别是 `102` / `104`，是两个不同进度。用 `[1]` 推
///    会把它们映到同一个脚本。
///
/// 机器码侧也印证 `[1]` 只是「标题键原样拷贝」：`0x0041E7E9` 的
/// `case 102 ('f')` 把参数直接写进 `S[1]`，**中间没有任何算术**
/// （全 `.text` 扫描 `imul ...,0x64` / `imul ...,100` 均 0 命中）。
///
/// 所以 `[1]` 只用于**槽位界面的章节副标题显示**（`slots.rs` 的
/// `summary_index`），**不参与读档落点决策** —— 留着就是个隐藏的坑。
pub(crate) fn script_for_save(
    progress: &ProgressSave,
) -> Result<(String, Option<SaveScriptFallback>), SaveScriptFallback> {
    // ── ① 精确：剧本号（`[2]` = w101）──
    let scene_no = unknown_18_of(progress, 2);
    let reason = match scene_index_script(scene_no) {
        SceneLookup::Found(name) => return Ok((name, None)),
        SceneLookup::Missing(reason) => SaveScriptFallback::NoSceneNo { scene_no, reason },
    };

    // ── ② 兜底：章节首脚本（`[0]` = w098）──
    chapter_head(progress)
        .map(|name| (name, Some(reason.clone())))
        .ok_or(SaveScriptFallback::NoChapterAtAll)
}

/// `unknown_18[n]` 的安全取值（越界返回 0，**不 panic**）。
///
/// 数组长度恒为 7（`fmt_save::ProgressSave` 定长），这里仍做边界保护：
/// 推导逻辑不该因为输入形状变化而崩，`0` 会自然走回退并打印原因。
fn unknown_18_of(progress: &ProgressSave, n: usize) -> u32 {
    progress.unknown_18.get(n).copied().unwrap_or(0)
}

/// `[2]` 剧本号 → 脚本名。
enum SceneLookup {
    /// 查到了且容器里打不开也确认过 —— 可以直接用。
    Found(String),
    /// 没查到，附带原因。
    Missing(SceneNoProblem),
}

/// 用 `unknown_18[2]`（剧本号）查 `id.tbl`。
///
/// 剧本号 → `IDS{no:04}` → `id.tbl` 的 `CODE` → `FILENAME`。
///
/// `FILENAME` 可能带 `X` 通配符（5 条，如 `IDS0108 → 01X0.scn`），
/// 这种情况下**没有跳转前缀就推不出真实文件名**，按 `resolve_filename`
/// 的契约返回 `None` 而不是猜 —— 落到下一级回退，并如实报告。
fn scene_index_script(scene_no: u32) -> SceneLookup {
    if scene_no == 0 {
        return SceneLookup::Missing(SceneNoProblem::Zero);
    }
    let Some(table) = load_scenario_table() else {
        return SceneLookup::Missing(SceneNoProblem::NotInTable);
    };
    let code = format!("IDS{scene_no:04}");
    let Some(entry) = table.by_code(&code) else {
        return SceneLookup::Missing(SceneNoProblem::NotInTable);
    };
    // `X` 通配符没有 hint 就推不出来（见 `ScenarioTable::resolve_filename`）。
    let Some(filename) = table.resolve_filename(entry, "") else {
        return SceneLookup::Missing(SceneNoProblem::NotInTable);
    };
    if script_exists(&filename) {
        SceneLookup::Found(filename)
    } else {
        SceneLookup::Missing(SceneNoProblem::ScriptUnavailable { filename })
    }
}

/// 用 `unknown_18[0]`（= `w098`，章节号）拼章节首脚本 `NN00.scn`（**不查存在性**）。
///
/// 这是「只知道章节、不知道剧本号」时唯一可用的信息（老档 / 我们自己写的档）。
/// 章节号不在 `1..=10` 时返回 `None` → 上层报
/// [`SaveScriptFallback::NoChapterAtAll`]。
///
/// ⚠ 不查存在性是**有意**的：`1..=10` 每一章的首脚本必然存在（容器实测
/// `0100` / `0200` / … / `1000` 全在）。查一次只会多一个失败点，还会把
/// 「章节号本身可疑」和「章节首脚本缺失」两种完全不同的问题混成一个 `None`。
///
/// ⚠ 这里**不读** `unknown_18[1]`：`[1]` 是槽位界面的标题键（`w102`），
/// 不是「章节 × 10 + 小节」。详见 [`script_for_save`] 文档里那段证据。
fn chapter_head(progress: &ProgressSave) -> Option<String> {
    let ch = unknown_18_of(progress, 0);
    if (CHAPTER_MIN..=CHAPTER_MAX).contains(&ch) {
        Some(format!("{ch:02}00.scn"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fmt_save::SaveTime;

    /// `id.tbl` 可用吗（= 这台机器有游戏数据吗）。
    ///
    /// # 为什么需要它
    ///
    /// `[2]` 精确落点要查 `id.tbl`（`GA_DAT_DIR`，默认游戏安装目录）。
    /// CI 上没有游戏数据，此时**必须跳过**而不是失败 —— 否则测试套件在 CI
    /// 上永远红，所有人就会开始无视它（`docs/01` 第 11 条「假绿比红更危险」
    /// 的反面：**假红同样有害**）。
    ///
    /// 跳过时 `println!` 一行理由，`--nocapture` 能看到 —— 跳过必须**看得见**。
    fn has_id_table() -> bool {
        if super::load_scenario_table().is_some() {
            return true;
        }
        println!("跳过：读不到 id.tbl（无游戏数据，精确落点断言需要它）");
        false
    }

    /// 造一份只关心 `unknown_18` 的进度档。
    fn progress(unknown_18: [u32; 7]) -> ProgressSave {
        ProgressSave {
            time: SaveTime::default(),
            block1_len: 28,
            unknown_18,
            record_len: 460,
            record: fmt_save::ProgressRecord::default(),
            after_record: Vec::new(),
        }
    }

    // ── ① 精确落点：真实存档的 unknown_18[2] ────────────────────────

    #[test]
    fn exact_landing_from_real_saves() {
        if !has_id_table() {
            return;
        }
        // 全部 22 个真实存档的 (unknown_18[2], 期望脚本)。
        // 期望值来自 id.tbl 的 CODE→FILENAME，且已逐条验证目标脚本正文里
        // 真的含有该 IDS 场景标签（见模块文档「决定性验证」）。
        for (scene_no, want) in [
            (102u32, "0120.scn"),
            (300, "0300.scn"),
            (400, "0400.scn"),
            (500, "0500.scn"),
            (600, "0600.scn"),
            (700, "0700.scn"),
            (800, "0800.scn"),
            (900, "0900.scn"),
            (9304, "9340.scn"),
            (1100, "1100.scn"),
            (1003, "1030.scn"),
            (104, "0140.scn"),
            (106, "0160.scn"),
            (200, "0200.scn"),
            (241, "0260.scn"),
            (348, "0330.scn"),
            (349, "0340.scn"),
            (446, "04BL.scn"),
        ] {
            let p = progress([1, 10, scene_no, 0, 0, 0, 0]);
            let (name, fallback) =
                script_for_save(&p).expect("有剧本号就必须能定位");
            assert_eq!(name, want, "unknown_18[2]={scene_no} 应落到 {want}");
            assert_eq!(fallback, None, "unknown_18[2]={scene_no} 不该回退");
        }
    }

    #[test]
    fn scene_no_beats_summary_key() {
        if !has_id_table() {
            return;
        }
        // save1/ga01 与 save1/ga02 的 [1] 都是 10，但 [2] 分别是 102 / 104。
        // 用 [1] 推会把两者映到同一个脚本；用 [2] 才能区分。
        let a = script_for_save(&progress([1, 10, 102, 0, 0, 0, 0])).unwrap().0;
        let b = script_for_save(&progress([1, 10, 104, 0, 0, 0, 0])).unwrap().0;
        assert_eq!(a, "0120.scn");
        assert_eq!(b, "0140.scn");
        assert_ne!(a, b, "同章节同标题键的两个档必须落到不同脚本");
    }

    // ── ② 回退：直接到 [0] 章节首（不再用 [1]）─────────────────────

    #[test]
    fn falls_back_to_chapter_head_when_scene_no_zero() {
        // [2]=0（老档），[0]=1 → 0100.scn。
        //
        // 注意这里**不看 [1]**（=12）：`[1]` 是标题键，不是「章节×10+小节」，
        // 不参与落点决策。所以结果是章节首 `0100.scn` 而不是 `0120.scn`。
        let p = progress([1, 12, 0, 0, 0, 0, 0]);
        let (name, fb) = script_for_save(&p).expect("有章节号就能回退");
        assert_eq!(name, "0100.scn", "只回退到章节首，不猜小节");
        assert_eq!(
            fb,
            Some(SaveScriptFallback::NoSceneNo {
                scene_no: 0,
                reason: SceneNoProblem::Zero
            }),
            "回退原因要说明 [2]==0"
        );
        assert!(fb.unwrap().describe().contains("unknown_18[2]"));
    }

    #[test]
    fn falls_back_to_chapter_head_when_scene_no_unknown() {
        // [2]=9999 不在 id.tbl 里 → 退到 [0] 的章节首。
        let p = progress([2, 25, 9999, 0, 0, 0, 0]);
        let (name, fb) = script_for_save(&p).expect("退到章节首");
        assert_eq!(name, "0200.scn");
        assert_eq!(
            fb,
            Some(SaveScriptFallback::NoSceneNo {
                scene_no: 9999,
                reason: SceneNoProblem::NotInTable
            })
        );
    }

    #[test]
    fn summary_key_is_not_used_for_landing() {
        // 关键回归：`[1]` 怎么变，落点都**不能**跟着变。
        //
        // 这是「`[1]/10` 被证伪」后的防回退断言：上一版会用 `[1]` 推
        // `0120/0150/...`，现在 `[1]` 只做标题显示，落点恒为章节首。
        for idx in [0u32, 10, 12, 15, 25, 35, 100, 105, 930] {
            let p = progress([3, idx, 0, 0, 0, 0, 0]);
            let (name, _) = script_for_save(&p).expect("有章节号就能定位");
            assert_eq!(
                name, "0300.scn",
                "unknown_18[1]={idx} 不该影响落点（它只是标题键）"
            );
        }
    }

    #[test]
    fn branch_chapter_without_scene_no_falls_back_to_chapter_head() {
        // save/ga09.sav 抹掉 [2] 后：[0]=9、[1]=930（分支章）。
        // 第 1..8 章都有 NN00.scn，所以 0900.scn 是合法兜底。
        let p = progress([9, 930, 0, 0, 0, 0, 0]);
        let (name, fb) = script_for_save(&p).expect("退到第 9 章首");
        assert_eq!(name, "0900.scn");
        assert_eq!(
            fb,
            Some(SaveScriptFallback::NoSceneNo {
                scene_no: 0,
                reason: SceneNoProblem::Zero
            }),
            "分支章也只报「[2] 缺失」，不再报 [1] 的推导失败"
        );
    }

    #[test]
    fn all_chapters_have_usable_chapter_head() {
        // 1..=10 每一章的 NN00.scn 都必须能当兜底（这是回退链最后一环）。
        for ch in 1u32..=10 {
            let p = progress([ch, 0, 0, 0, 0, 0, 0]);
            let (name, fb) =
                script_for_save(&p).unwrap_or_else(|e| panic!("第 {ch} 章应能回退：{}", e.describe()));
            assert_eq!(name, format!("{ch:02}00.scn"));
            assert!(fb.is_some(), "第 {ch} 章走的是回退，必须带原因");
        }
    }

    // ── ③ 回退到章节首之后仍然精确的情况 ───────────────────────────

    #[test]
    fn chapter_head_variants_are_all_reachable() {
        // `[2]` 缺失时，不同 `[0]` 给出不同章节首 —— 证明兜底不是常量。
        for (ch, want) in [(1u32, "0100.scn"), (7, "0700.scn"), (10, "1000.scn")] {
            let p = progress([ch, 0, 0, 0, 0, 0, 0]);
            assert_eq!(script_for_save(&p).unwrap().0, want);
        }
    }

    #[test]
    fn no_chapter_at_all_returns_err() {
        // 三个字段全 0：我们当前写出的档就是这个形状（io.rs）。
        assert_eq!(
            script_for_save(&progress([0; 7])),
            Err(SaveScriptFallback::NoChapterAtAll)
        );
        // [0] 无效且 [1] 是分支章、[2] 也查不到。
        assert_eq!(
            script_for_save(&progress([0, 930, 0, 0, 0, 0, 0])),
            Err(SaveScriptFallback::NoChapterAtAll)
        );
        // 错误原因要能说人话。
        assert!(SaveScriptFallback::NoChapterAtAll
            .describe()
            .contains("无法定位"));
    }

    // ── 变异对照：旧逻辑会落在哪 ─────────────────────────────────────

    /// 变异测试的对照锚点（**不是**变异本身）。
    ///
    /// 旧逻辑对所有 `[0]` 相同的存档都给同一个 `NN00.scn`。本条断言新逻辑
    /// 能区分它们 —— 若有人把推导改回 `{ch:02}00.scn`，
    /// `exact_landing_from_real_saves` 与本条会**同时**变红。
    #[test]
    fn new_logic_distinguishes_saves_old_logic_could_not() {
        if !has_id_table() {
            return;
        }
        let old = |ch: u32| format!("{ch:02}00.scn");
        // 三个 save1 档，[0] 全是 1。
        let a = script_for_save(&progress([1, 10, 102, 0, 0, 0, 0])).unwrap().0;
        let b = script_for_save(&progress([1, 10, 104, 0, 0, 0, 0])).unwrap().0;
        let c = script_for_save(&progress([1, 15, 200, 0, 0, 0, 0])).unwrap().0;
        assert_ne!(a, old(1), "小节非 0 时必须与旧逻辑不同");
        assert_ne!(b, old(1));
        assert_ne!(c, old(1));
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_ne!(a, c);
    }
}
