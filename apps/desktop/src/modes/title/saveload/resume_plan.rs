//! 读档续播落点（`docs/114`）：回答「读这份档，从哪个 `.scn` 的哪一行开始」。
//!
//! # 原版的两条路（`sub_42B730` `0x42B730`）
//!
//! ```text
//! 读档 && SaveData.record.var2 指针非空
//!     → sub_41C920：文件名 = var2 头 +0x58；字节 PC = var2 头 +0x15C
//!       （真正存盘时的位置，可以和 w101 推出来的文件不同）
//! 否则
//!     → sub_41C250：w101 → id.tbl["ID_%04d"].FILENAME / CODE
//!       → SCE_OFFSET[CODE] → this+1768（.scn 里该场景块 `IDSxxxx:{` 的偏移）
//! ```
//!
//! 22 份真实样本实测（`_tmp/fix-load-resume/probe2.txt`）：
//!
//! * 6 份大档带 `var2`：`save/ga01` var2=`0130.scn@2473`（w101=102 → `0120.scn`，**不同**）、
//!   `save/ga09`=`9360.scn@1149`、`save1/ga02`=`0140.scn@263`、`save1/ga03`=`0160.scn@8352`、
//!   `save1/ga07`=`0330.scn@4115`、`save1/ga11`=`04BL.scn@7594`；
//! * 其余 16 份小档 `var2` 为空：`w101 → id.tbl → FILENAME`，`SCE_OFFSET[CODE]` 全部指向该
//!   文件里的 `IDSxxxx:{` 场景头（`save1/ga05` 的 `0260.scn@2803 = IDS0241:{` 不是文件头！）。
//!
//! ⇒ 小档必须从 **CODE 对应场景**起播（不是我方之前的 `start_first()` = 文件第一个场景）；
//! 大档必须用 var2 的文件名 + 字节 PC。
//!
//! # 我方怎么映射字节 PC
//!
//! `Team A` 的字节偏移 → `scn_parser::Script::line_at_byte` 得到行号；再在解析后的
//! `parsed.scenes` 里取「场景头行号 ≤ 该行」的最后一个场景，交给
//! `Vm::start_at_line(scene, line)`（取起始行号 ≤ line 的最后一条摊平指令）。
//! 这一层只产出「文件名 + 起点描述」，不碰 VM。

use fmt_save::{ProgressSave, ResumeState};

use super::script_for_save::{script_for_save, SaveScriptFallback};
use super::script_for_save_fs::{load_scenario_table, script_exists};

/// 读档起点是怎么定出来的（每一支都要能说清）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResumeOrigin {
    /// `var2` 头：`script` 文件里从解压流字节偏移 `pc` 所在的那一行继续。
    SavedState {
        /// var2 头 `+0x15C` 的字节 PC。
        pc: u32,
    },
    /// 没有 var2：`w101 → id.tbl → CODE`，从该 `CODE` 场景块（= `SCE_OFFSET[CODE]`）起播。
    SceneBlock {
        /// `id.tbl` 里的 `CODE`（= 该文件里的场景 ID，如 `IDS0241`）。
        scene_id: String,
        /// `w101` 的原值（诊断用）。
        scene_no: u32,
    },
    /// `w101` 不可用 → 我方回退到章节首 `NN00.scn` 的第一个场景（原版无此回退）。
    ChapterHead,
}

impl ResumeOrigin {
    /// 给日志/测试看的一行说明。
    pub(crate) fn describe(&self, script: &str) -> String {
        match self {
            Self::SavedState { pc } => format!("var2 续播点：{script} @ 字节偏移 {pc}"),
            Self::SceneBlock { scene_id, scene_no } => {
                format!("w101={scene_no} → {scene_id} 场景块（{script}）")
            }
            Self::ChapterHead => format!("章节首脚本 {script} 的第一个场景（回退）"),
        }
    }
}

/// 读档落点计划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResumePlan {
    /// 该打开的 `.scn` 文件名。
    pub(crate) script: String,
    /// 起点描述。
    pub(crate) origin: ResumeOrigin,
    /// 走了回退时的原因（调用方必须打印）。
    pub(crate) fallback: Option<SaveScriptFallback>,
}

/// 从一份进度档推导读档落点（见模块文档）。
///
/// 规则顺序与原版 `sub_42B730` 一致：
/// 1. `var2` 可解析且文件名非空、容器里存在 → [`ResumeOrigin::SavedState`]（原版 `sub_41C920` 分支）；
/// 2. 否则走 `w101 → id.tbl`：查得到 → [`ResumeOrigin::SceneBlock`]（原版 `sub_41C250` 分支）；
/// 3. 仍不行 → 章节首回退（我方兜底，带 `fallback` 原因）。
pub(crate) fn resume_plan(progress: &ProgressSave) -> Result<ResumePlan, SaveScriptFallback> {
    // ① var2：原版存盘时的真实位置（文件名 + 字节 PC）
    if let Some(state) = ResumeState::parse(&progress.record.var2) {
        match state.script_name() {
            Some(name) if script_exists(name) => {
                return Ok(ResumePlan {
                    script: name.to_owned(),
                    origin: ResumeOrigin::SavedState { pc: state.pc() },
                    fallback: None,
                });
            }
            Some(name) => {
                println!(
                    "  [读档续播] ⚠ var2 头指向 {name}，但容器里没有这个脚本 → 回退 w101 落点"
                );
            }
            None => {
                println!("  [读档续播] ⚠ var2 头里没有文件名（全 NUL）→ 回退 w101 落点");
            }
        }
    }

    // ② w101 → id.tbl → FILENAME / CODE
    let (name, fallback) = script_for_save(progress)?;
    if fallback.is_none() {
        let scene_no = progress.unknown_18.get(2).copied().unwrap_or(0);
        if let Some(table) = load_scenario_table() {
            if let Some(entry) = table.by_number(scene_no) {
                if entry.filename.eq_ignore_ascii_case(&name) {
                    return Ok(ResumePlan {
                        script: name,
                        origin: ResumeOrigin::SceneBlock {
                            scene_id: entry.code.clone(),
                            scene_no,
                        },
                        fallback: None,
                    });
                }
            }
        }
        // 表在这一刻读不到了（理论上 script_for_save 已确认过；防环境变化）：退回章节首规则
        return Ok(ResumePlan {
            script: name,
            origin: ResumeOrigin::ChapterHead,
            fallback: Some(SaveScriptFallback::NoSceneNo {
                scene_no,
                reason: super::script_for_save::SceneNoProblem::NotInTable,
            }),
        });
    }

    // ③ 章节首回退
    Ok(ResumePlan {
        script: name,
        origin: ResumeOrigin::ChapterHead,
        fallback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fmt_save::{ProgressRecord, SaveTime};

    fn progress_with(var2: Vec<u8>, unknown_18: [u32; 7]) -> ProgressSave {
        ProgressSave {
            time: SaveTime::default(),
            block1_len: 28,
            unknown_18,
            record_len: 460,
            record: ProgressRecord {
                var2,
                ..ProgressRecord::default()
            },
            after_record: Vec::new(),
        }
    }

    fn has_game_data() -> bool {
        let ok = load_scenario_table().is_some();
        if !ok {
            println!("跳过：读不到 id.tbl（无游戏数据）");
        }
        ok
    }

    #[test]
    fn var2_wins_over_w101_even_when_w101_points_elsewhere() {
        if !has_game_data() {
            return;
        }
        // save/ga01 的形状：w101=102 → 0120.scn，但 var2 写的是 0130.scn@2473。
        let var2 = fmt_save::build_resume_header("0130.scn", 2473, &[]).to_bytes();
        let plan = resume_plan(&progress_with(var2, [1, 10, 102, 0, 0, 0, 0])).unwrap();
        assert_eq!(plan.script, "0130.scn", "var2 的脚本名优先于 w101 推导");
        assert_eq!(plan.origin, ResumeOrigin::SavedState { pc: 2473 });
        assert!(plan.fallback.is_none());
    }

    #[test]
    fn empty_var2_falls_back_to_w101_scene_block_code() {
        if !has_game_data() {
            return;
        }
        // save1/ga05 的形状：w101=241 → 0260.scn 的 IDS0241 场景（SCE_OFFSET=2803，不是文件头）。
        let plan = resume_plan(&progress_with(Vec::new(), [2, 21, 241, 0, 0, 4, 5])).unwrap();
        assert_eq!(plan.script, "0260.scn");
        assert_eq!(
            plan.origin,
            ResumeOrigin::SceneBlock {
                scene_id: "IDS0241".to_owned(),
                scene_no: 241
            },
            "小档必须从 CODE 对应场景起播，不是文件第一个场景"
        );
        assert!(plan.fallback.is_none());
    }

    #[test]
    fn var2_with_missing_script_falls_back_to_w101() {
        if !has_game_data() {
            return;
        }
        let var2 = fmt_save::build_resume_header("nosuch.scn", 123, &[]).to_bytes();
        let plan = resume_plan(&progress_with(var2, [2, 25, 300, 0, 0, 0, 0])).unwrap();
        assert_eq!(plan.script, "0300.scn");
        assert_eq!(
            plan.origin,
            ResumeOrigin::SceneBlock {
                scene_id: "IDS0300".to_owned(),
                scene_no: 300
            }
        );
    }

    #[test]
    fn zero_mark_still_errors_like_before() {
        let e = resume_plan(&progress_with(Vec::new(), [0; 7])).unwrap_err();
        assert_eq!(e, SaveScriptFallback::NoChapterAtAll);
    }
}
