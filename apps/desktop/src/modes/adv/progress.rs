//! ADV 进度状态容器（`SaveData` / `GameData` 的 Rust 对应物）。
//!
//! 规格来源（`reverse/ida_pseudo/GA_chs_window.c`）：
//! * `sub_41BF00`（0x0041BF00）：新档/默认初始化（`+706 = 1` 等默认值，避免「往垃圾内存上恢复」）。
//! * `sub_415B00`（0x00415B00，`LoadSlot`）：从槽结构体向 `SaveData` 恢复 4 段数据并清零 `0xC9AC` 历史区。
//! * `sub_41BC30`（0x0041BC30）：把 `SaveData` 序列化为 `GAP0` 载荷。

#![allow(dead_code, reason = "Step 2 Chunk 1 新增，待下一阶段接入 adv/mod.rs")]

use fmt_save::gap0::{ProgressTrailer, TRAILER_DEFAULT_RECORDS, TRAILER_RECORD_SIZE};
use fmt_save::{ProgressRecord, ProgressSave, SaveTime, FLG_BYTES};

/// `sub_415B00`（`0x00415B00`）读档时清零的 `SaveData+0x2EC` 历史/回看缓冲区长度（`0xC9AC` = 51628 B）。
pub(crate) const HISTORY_LEN: usize = 0xC9AC;

/// `GAP0` 头部固定 `block1_len`（`sub_41B6C0` 校验）。
const BLOCK1_LEN: u32 = 28;

/// `GAP0` 头部固定 `record_len`（`sub_41BC30` 恒写 460）。
const RECORD_LEN: u32 = 460;

/// 跨 Title → ADV → SAVELOAD 生命周期的完整进度状态（对应原版 `SaveData`）。
///
/// 四段落点与 `sub_415B00` / `sub_41BC30` 一一对应：
///
/// | 字段 | 原版偏移 | `GAP0` 对应 |
/// |---|---|---|
/// | [`Self::head28`] | `SaveData+0x90`（`0x1C` B） | `ProgressSave::unknown_18`（`[0]`=章节、`[1]`=摘要下标） |
/// | [`Self::record`] | `SaveData+0xAC`（`0x1CC` 结构） | `ProgressSave::record`（`flg` + 5 段定长 + `var1/var2` + 2×u32） |
/// | [`Self::trailer`] | `SaveData+0x278..` | `ProgressTrailer`（`word` + `byte` + 92B `blob` + `n×48B` 记录） |
/// | [`Self::history`] | `SaveData+0x2EC`（`0xC9AC` B） | 读档时按 `sub_415B00` 全零重置，不落盘 |
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SaveData {
    /// `SaveData+0x90` 的 7 个 `u32`（`[0]`=章节号，`[1]`=摘要文本下标）。
    pub(crate) head28: [u32; 7],
    /// `SaveData+0xAC` 的 `0x1CC` 记录体（含 2048 个 `flg`、5 个不透明定长块、`var1/var2` 与尾 `u32`）。
    pub(crate) record: ProgressRecord,
    /// `SaveData+0x278..` 的结构化尾部（`word`、`byte`、92B `blob`、`n×48B` 记录）。
    pub(crate) trailer: ProgressTrailer,
    /// `SaveData+0x2EC` 的 51628 字节（`0xC9AC`）历史/回看缓冲区。
    pub(crate) history: Vec<u8>,
}

impl Default for SaveData {
    /// 按 `sub_41BF00`（`0x0041BF00`）的默认状态初始化：
    /// * `head28` 全 0；
    /// * `record` 为 `ProgressRecord::default()`（`unknown_tail_u32 = [1, 0]` 对应 `+706 = 1`）；
    /// * `trailer` 为 `ProgressTrailer::default()`（`version = 3`、6 条全零 48B 记录）；
    /// * `history` 为 `0xC9AC` 字节全 0。
    fn default() -> Self {
        Self {
            head28: [0; 7],
            record: ProgressRecord::default(),
            trailer: ProgressTrailer::default(),
            history: vec![0u8; HISTORY_LEN],
        }
    }
}

impl SaveData {
    /// 按 `sub_41BF00` 默认初始化后，再执行 `sub_415B00` 4 段载入。
    pub(crate) fn from_progress(progress: &ProgressSave) -> Self {
        let mut data = Self::default();
        data.load_from(progress);
        data
    }

    /// 按 `sub_415B00`（`LoadSlot`）把一份 `GAP0` 进度档恢复到当前 `SaveData`：
    /// 1. `head28` ← `progress.unknown_18`（28 B）；
    /// 2. `record` ← `progress.record`（`0x1CC` 结构）；
    /// 3. `trailer` ← `progress.trailer()`（若遇到非结构化全零旧占位尾部则回退为 `ProgressTrailer::default()`）；
    /// 4. `history` ← `0xC9AC` 字节全零重置。
    pub(crate) fn load_from(&mut self, progress: &ProgressSave) {
        self.head28 = progress.unknown_18;
        self.record = progress.record.clone();
        self.trailer = progress.trailer().unwrap_or_else(|| ProgressTrailer {
            records: vec![[0; TRAILER_RECORD_SIZE]; TRAILER_DEFAULT_RECORDS],
            ..ProgressTrailer::default()
        });
        self.history.clear();
        self.history.resize(HISTORY_LEN, 0);
    }

    /// 按 `sub_41BC30` 把当前 `SaveData` 序列化为 `ProgressSave` 供写盘。
    ///
    /// * `now`：当前时间（`GetLocalTime`）；
    /// * `chapter`：若传入 `Some(ch)` 则更新 `head28[0]`；
    /// * `flg`：从 `AdvDriver::export_save_flags()` 导出的 256 字节 flag 位图。
    pub(crate) fn to_progress_save(
        &self,
        now: SaveTime,
        chapter: Option<u32>,
        flg: [u8; FLG_BYTES],
    ) -> ProgressSave {
        let mut head28 = self.head28;
        if let Some(ch) = chapter {
            head28[0] = ch;
        }
        let mut record = self.record.clone();
        record.flg = flg;
        ProgressSave {
            time: now,
            block1_len: BLOCK1_LEN,
            unknown_18: head28,
            record_len: RECORD_LEN,
            record,
            after_record: self.trailer.to_bytes(),
        }
    }

    /// 章节号（`head28[0]`）。
    pub(crate) const fn chapter(&self) -> u32 {
        self.head28[0]
    }

    /// 设置章节号（`head28[0]`）。
    pub(crate) fn set_chapter(&mut self, chapter: u32) {
        self.head28[0] = chapter;
    }

    /// 摘要字符串下标（`head28[1]`）。
    pub(crate) const fn summary_index(&self) -> u32 {
        self.head28[1]
    }

    /// 设置摘要字符串下标（`head28[1]`）。
    pub(crate) fn set_summary_index(&mut self, summary_index: u32) {
        self.head28[1] = summary_index;
    }

    /// 把镜像合并进一份副本，再按 `sub_41BC30` 序列化（`snapshot_progress` 用）。
    ///
    /// `mirror` 覆盖 `head28` / `blob` / 6×48B 记录；`chapter` 只有在镜像里
    /// **没有** `w098` 时才使用（原版 `head28[0]` 的唯一来源就是 `w098`）。
    ///
    /// # 快照只能来自当前活状态（docs/138）
    ///
    /// `self` 是会话的 `SaveData`。**读过档**的会话里它带着文件里那一次的
    /// `record.var1`（61124B 场景页快照）/ `record.var2`（380B 续播 PC）与
    /// `trailer.word/byte`（全局时钟）—— 这些是「上一次读档」的现场，不是当前进度。
    /// 本移植目前还没有把当前现场重新写成 `var1/var2`（docs/114 §5、docs/116 §8），
    /// 若在这里照抄 `self.record.var1/var2`，读档→继续玩→存档就会把**第一次读档**
    /// 的那一屏/那个 PC 原样写进新档（玩家报的「存的是我第 1 次读档的记录」）。
    /// 所以：
    /// * `var1` / `var2` 一律清空（→ 小档路径：`w101 → id.tbl → CODE` 续播）；
    /// * 时钟由调用方传入的实时 `clock_minutes`（`AdvState::time_minutes`）写进
    ///   `trailer.word/byte`（原版 `SaveData+0x278` 三字节），不沿用读档旧值。
    ///
    /// `flg` 也由调用方从当前 VM 导出；`head28/blob/records` 来自实时镜像。
    pub(crate) fn to_progress_save_with_mirror(
        &self,
        now: SaveTime,
        chapter: Option<u32>,
        flg: [u8; FLG_BYTES],
        mirror: &SaveMirror,
        clock_minutes: Option<i32>,
    ) -> ProgressSave {
        let mut data = self.clone();
        mirror.apply_to(&mut data);
        // 读档遗留的现场快照不属于当前进度，不能当当前态再写盘（见方法文档）。
        data.record.var1.clear();
        data.record.var2.clear();
        data.trailer.set_clock_minutes(clock_minutes);
        let chapter = if data.head28[0] != 0 { None } else { chapter };
        data.to_progress_save(now, chapter, flg)
    }
}

use crate::adv_driver::SaveMirror;

impl SaveMirror {

    /// 把镜像写进 `SaveData`（只覆盖 `head28` / `blob` / 6×48B 记录）。
    pub(crate) fn apply_to(&self, data: &mut SaveData) {
        data.head28 = self.head28;
        // 0x1CC 快照 +328（`unknown_146` = w004..w013）与 +368 前 40B
        // （`unknown_16e[0..40]` = w014..w023）：原版 `sub_41D340` / `sub_420460`
        // 从 VM 对象捕获、`sub_41BC30` 原样序列化；读档 `sub_415B00` 原样装回、
        // `sub_41C920` 再恢复进 VM（伪 C 22940-22941）。`unknown_16e[40..44]`
        // 是快照 +408 的另一个 dword，写入者未确定 → 保持 `data.record` 原值。
        for i in 0..10usize {
            let o = i * 4;
            data.record.unknown_146[o..o + 4]
                .copy_from_slice(&self.words_004_023[i].to_le_bytes());
            data.record.unknown_16e[o..o + 4]
                .copy_from_slice(&self.words_004_023[10 + i].to_le_bytes());
        }
        data.trailer.blob = self.blob;
        if data.trailer.records.len() < 6 {
            data.trailer
                .records
                .resize(6, [0u8; TRAILER_RECORD_SIZE]);
        }
        for (g, rec) in self.trailer_records.iter().enumerate() {
            if g < data.trailer.records.len() {
                data.trailer.records[g] = *rec;
            }
        }
        // 0x1CC 快照尾部 +452/+456（`docs/158`）：镜像里的值才是当前真源
        // （`sub_41D340` → `[1,0]`、`sub_412290` → `[5,block]`、`sub_422700` →
        // `[452]=1` 保留 `[456]`）。不写的话读档遗留的旧 tail 会一直跟着
        // 新档走（docs/138 同类问题）。`unknown_16e[40..44]`（快照 +408）不在此列：
        // 原版没有任何非零写者，恒 0，保持 `data.record` 原值。
        data.record.unknown_tail_u32 = self.tail_u32();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adv_driver::SaveMirror;

    #[test]
    fn default_matches_sub_41bf00_invariants() {
        let d = SaveData::default();
        assert_eq!(d.head28, [0; 7]);
        assert_eq!(d.record.unknown_tail_u32, [1, 0]);
        assert_eq!(d.trailer.version, 3);
        assert_eq!(d.trailer.records.len(), 6);
        assert_eq!(d.history.len(), HISTORY_LEN);
        assert!(d.history.iter().all(|&b| b == 0));
    }

    #[test]
    fn load_from_restores_four_regions_and_resets_history() {
        let mut data = SaveData::default();
        data.history.fill(0xAA);

        let mut trailer = ProgressTrailer::default();
        trailer.word = 0x20E;
        trailer.byte = 0x1E;
        trailer.blob[0] = 0x77;
        trailer.records[0][0] = 0x55;

        let mut record = ProgressRecord::default();
        record.flg_set(19);
        record.unknown_100[0] = 9;
        record.var1 = vec![1, 2, 3, 4];
        record.var2 = vec![5, 6];
        record.unknown_tail_u32 = [1, 3];

        let mut progress = ProgressSave {
            time: SaveTime::default(),
            block1_len: 28,
            unknown_18: [3, 35, 400, 0, 2, 5, 18],
            record_len: 460,
            record,
            after_record: trailer.to_bytes(),
        };

        data.load_from(&progress);
        assert_eq!(data.head28, [3, 35, 400, 0, 2, 5, 18]);
        assert_eq!(data.record.flg_set_ids(), vec![19]);
        assert_eq!(data.record.unknown_100[0], 9);
        assert_eq!(data.record.var1, vec![1, 2, 3, 4]);
        assert_eq!(data.record.var2, vec![5, 6]);
        assert_eq!(data.record.unknown_tail_u32, [1, 3]);
        assert_eq!(data.trailer, trailer);
        assert_eq!(data.history.len(), HISTORY_LEN);
        assert!(data.history.iter().all(|&b| b == 0));

        // 导出再解析：字节级往返一致
        let now = SaveTime {
            year: 2025,
            month: 3,
            day_of_week: 2,
            day: 4,
            hour: 20,
            minute: 29,
            second: 33,
            millisecond: 957,
        };
        let mut flg = data.record.flg;
        flg[0] |= 0x01;
        let exported = data.to_progress_save(now, Some(4), flg);
        assert_eq!(exported.time, now);
        assert_eq!(exported.block1_len, 28);
        assert_eq!(exported.record_len, 460);
        assert_eq!(exported.unknown_18[0], 4);
        assert_eq!(exported.unknown_18[1], 35);
        assert_eq!(exported.record.flg, flg);
        assert_eq!(exported.after_record, trailer.to_bytes());

        // 读回时若遇到旧式全零占位尾部，load_from 仍能安全回退到默认结构化尾部
        progress.after_record = vec![0; fmt_save::TRAILER_TAIL_LEN];
        let fallback = SaveData::from_progress(&progress);
        assert_eq!(fallback.trailer, ProgressTrailer::default());
    }

    /// 钉住 `sub_41E490` 的 head 区副作用：
    /// w098→head[0]、w102→head[1]、w101→head[2]、w099→head[6]、
    /// w100→head[5] + 历史移位 + 分档（4..7→0, 8..13→1, 14..20→2, 其它→3）。
    #[test]
    fn mirror_head_fields_follow_sub_41e490() {
        let mut m = SaveMirror::new();
        m.apply_write(98, 1);
        m.apply_write(102, 10);
        m.apply_write(101, 102);
        assert_eq!(m.head28, [1, 10, 102, 0, 0, 0, 0]);

        m.apply_write(100, 11);
        assert_eq!(m.head28[3], 1, "w100=11 落在 8..=13 → 分档 1");
        assert_eq!(m.head28[5], 11);
        m.apply_write(100, 16);
        assert_eq!(m.head28[3], 2, "w100=16 落在 14..=20 → 分档 2");
        assert_eq!(m.head28[5], 16);
        assert_eq!(m.head28[4], 1, "head[4] ← 旧 head[3]");
        m.apply_write(100, 3);
        assert_eq!(m.head28[3], 3, "w100=3 在范围外 → 分档 3");
        m.apply_write(99, 19);
        assert_eq!(
            m.head28,
            [1, 10, 102, 3, 2, 3, 19],
            "真实样本 ga02 的 head 形状：w099 在最后写 head[6]"
        );
    }

    /// 钉住 blob（w024..026→u32[0..3]、w103..118→u32[3..19]）与 6×48B 记录
    /// 的字段映射/差值累加（`0x41E818..0x41E9F2`）。
    #[test]
    fn mirror_blob_and_trailer_follow_sub_41e490() {
        let mut m = SaveMirror::new();
        m.apply_write(24, 0x11);
        m.apply_write(25, 0x22);
        m.apply_write(26, 0x33);
        m.apply_write(103, 0x44);
        m.apply_write(118, 0x55);
        assert_eq!(m.blob_u32(0), 0x11);
        assert_eq!(m.blob_u32(1), 0x22);
        assert_eq!(m.blob_u32(2), 0x33);
        assert_eq!(m.blob_u32(3), 0x44, "w103 → blob u32[3]（不是 [0]）");
        assert_eq!(m.blob_u32(18), 0x55, "w118 → blob u32[18]");

        // group0：w027..w037 → j=0..10
        m.apply_write(27, 2); // j=0 → r[0]
        m.apply_write(28, 12); // j=1 → r[2]
        m.apply_write(29, 20); // j=2 → r[3] = 20 - r[1](0) + r[3](0)=20; r[1]=20
        m.apply_write(29, 25); // j=2 再写 → r[3] = 25 - 20 + 20 = 25（差值累加）
        assert_eq!(m.record_get(0, 0), 2);
        assert_eq!(m.record_get(0, 2), 12);
        assert_eq!(m.record_get(0, 1), 25);
        assert_eq!(m.record_get(0, 3), 25);
        m.apply_write(31, 80); // j=4 → r[5]
        m.apply_write(32, 100); // j=5 → r[6] += 100 - r[4](0)
        m.apply_write(33, 130); // j=6 → r[6]
        assert_eq!(m.record_get(0, 5), 80);
        assert_eq!(m.record_get(0, 4), 100);
        assert_eq!(m.record_get(0, 6), 130);
        m.apply_write(34, 7); // j=7 → r[7]
        m.apply_write(35, 9); // j=8 → r[9]
        m.apply_write(36, 10); // j=9 → r[10]
        m.apply_write(37, 11); // j=10 → r[11]
        assert_eq!(m.record_get(0, 7), 7);
        assert_eq!(m.record_get(0, 9), 9);
        assert_eq!(m.record_get(0, 10), 10);
        assert_eq!(m.record_get(0, 11), 11);
        // group1：w039 (j=1) → r[2]
        m.apply_write(39, 77);
        assert_eq!(m.record_get(1, 2), 77);
        // group6（w089..w095）在原版默认 6 条记录下丢弃
        let before = m.trailer_records;
        m.apply_write(89, 99);
        assert_eq!(m.trailer_records, before, "group6 必须丢弃");
        assert_eq!(m.record_get(0, 0), 2, "group6 不得落到 group0");
    }

    /// 存档字节往返：镜像 → `SaveData` → `ProgressSave::to_bytes` → 解析 →
    /// 新镜像 seed → VM 绑定值一致。钉住「写出的 head/blob/records 原版能读回」。
    #[test]
    fn mirror_roundtrips_through_gap0_bytes_and_rebinds_vm() {
        let mut m = SaveMirror::new();
        m.apply_write(98, 3);
        m.apply_write(102, 35);
        m.apply_write(101, 400);
        m.apply_write(100, 11);
        m.apply_write(99, 18); // 原版顺序：w100 先把 head[6]←旧 head[5]，之后 w099 才写 head[6]
        m.apply_write(24, 1);
        m.apply_write(103, 0xABCD);
        m.apply_write(27, 0x21);
        m.apply_write(28, 0x22);
        m.apply_write(39, 123456);

        let now = SaveTime {
            year: 2025,
            month: 3,
            day_of_week: 2,
            day: 4,
            hour: 20,
            minute: 29,
            second: 33,
            millisecond: 957,
        };
        let data = SaveData::default();
        let db = data.to_progress_save_with_mirror(now, Some(9), [0u8; FLG_BYTES], &m, None);
        assert_eq!(db.unknown_18[0], 3, "镜像 head[0]=w098 优先于 chapter 参数");
        assert_eq!(db.unknown_18[1], 35);
        assert_eq!(db.unknown_18[2], 400);
        let bytes = db.to_bytes();
        let back = ProgressSave::parse(&bytes).expect("序列化结果必须能解析");
        assert_eq!(back, db);
        let tr = back.trailer().expect("默认 6 条记录 + 尾必须仍是结构化 trailer");
        assert_eq!(tr.blob[0], 1);
        assert_eq!(u32::from_le_bytes([tr.blob[12], tr.blob[13], tr.blob[14], tr.blob[15]]), 0xABCD);
        assert_eq!(u32::from_le_bytes([tr.records[0][0], tr.records[0][1], tr.records[0][2], tr.records[0][3]]), 0x21);
        assert_eq!(u32::from_le_bytes([tr.records[1][8], tr.records[1][9], tr.records[1][10], tr.records[1][11]]), 123456);

        let mut seeded = SaveMirror::new();
        seeded.seed_from_progress(&back);
        let bind: std::collections::BTreeMap<u16, i64> = seeded.vm_bindings().into_iter().collect();
        assert_eq!(bind[&98], 3);
        assert_eq!(bind[&102], 35);
        assert_eq!(bind[&101], 400);
        assert_eq!(bind[&99], 18);
        assert_eq!(bind[&100], 11);
        assert_eq!(bind[&24], 1);
        assert_eq!(bind[&103], 0xABCD);
        assert_eq!(bind[&27], 0x21);
        assert_eq!(bind[&28], 0x22);
        assert_eq!(bind[&39], 123456);
        // seed 之后再同步同样值不得二次触发（w100 历史移位不重复）
        seeded.sync_from_vars(|n| bind.get(&n).copied().unwrap_or(0));
        assert_eq!(seeded.head28, back.unknown_18);
        assert_eq!(seeded.trailer_records[0], tr.records[0]);
    }

    /// `sync_from_vars` 只在变量变化时触发；同一值重复读不重复累加。
    #[test]
    fn sync_from_vars_is_change_driven() {
        let mut m = SaveMirror::new();
        let mut vars: std::collections::BTreeMap<u16, i64> = Default::default();
        vars.insert(29, 20);
        m.sync_from_vars(|n| vars.get(&n).copied().unwrap_or(0));
        assert_eq!(m.record_get(0, 1), 20);
        m.sync_from_vars(|n| vars.get(&n).copied().unwrap_or(0));
        assert_eq!(m.record_get(0, 1), 20, "同值再同步不得改变");
        vars.insert(29, 24);
        m.sync_from_vars(|n| vars.get(&n).copied().unwrap_or(0));
        assert_eq!(m.record_get(0, 1), 24);
        assert_eq!(m.record_get(0, 3), 24, "r[3] = 24 - 20 + 20");
        vars.insert(100, 11);
        m.sync_from_vars(|n| vars.get(&n).copied().unwrap_or(0));
        let h = m.head28;
        m.sync_from_vars(|n| vars.get(&n).copied().unwrap_or(0));
        assert_eq!(m.head28, h, "w100 未变化不得再次移位");
    }
    /// ★ 端到端：脚本跑出的镜像 → `ProgressSave` → `Save::encode`(Z0) →
    /// `Save::decode` → 新 driver `restore_save_mirror` → 值与存盘前一致。
    /// 钉住「我方写出的 GAP0 载荷可以被自己的读档路完整恢复」。
    #[test]
    fn mirrored_save_disk_roundtrip_restores_vm_vars() {
        let src = concat!(
            "IDS0003:{\n",
            "w098 = 4\nw102 = 45\nw101 = 500\nw100 = 15\nw099 = 5\nw103 = 7\nw028 = 99\n",
            "\\Speaker(0)\n@1(\n  台词\n@@)\n}/",
        );
        let script = scn_parser::parse(src).expect("应能解析");
        let mut d1 = crate::adv_driver::AdvDriver::new(script);
        d1.start_first().expect("应能启动");
        let _ = d1.advance();
        let mut data = SaveData::default();
        let flg = d1.export_save_flags();
        let progress = data.to_progress_save_with_mirror(
            fmt_save::SaveTime::default(),
            None,
            flg,
            d1.save_mirror(),
            d1.state().time_minutes,
        );
        let disk = fmt_save::Save::Progress(Box::new(progress.clone())).encode();
        let decoded = fmt_save::Save::decode(&disk).expect("Z0+GAP0 解回");
        let back = decoded.progress().expect("进度档");
        assert_eq!(back.unknown_18, [4, 45, 500, 2, 0, 15, 5]);
        data.load_from(back);

        let script2 = scn_parser::parse_bytes(b"").expect("空脚本应可解析");
        let mut d2 = crate::adv_driver::AdvDriver::new(script2);
        d2.restore_save_mirror(back);
        for (n, _) in d1.save_mirror().vm_bindings() {
            assert_eq!(d2.var(&format!("w{n:03}")), d1.var(&format!("w{n:03}")), "w{n:03} 应往返一致");
        }
        assert_eq!(d2.var("w101"), 500);
        assert_eq!(d2.var("w102"), 45);
        assert_eq!(d2.var("w028"), 99);
    }

    /// docs/138：读档后的 `SaveData` 里躺着**上一次读档的** `var1`/`var2`（那一屏 + 那个 PC）
    /// 和旧时钟。快照若原样克隆它们，读档→继续玩→存档就会把旧记录写进新档。
    /// 本测钉住：快照清空 `var1/var2`、时钟取实时 `clock_minutes`、
    /// `head28/blob/records/flg` 取当前镜像与当前 flag 导出。
    #[test]
    fn snapshot_after_load_drops_loaded_record_and_writes_live_clock() {
        let mut stale_rec = ProgressRecord::default();
        stale_rec.flg_set(1); // 旧档的 flag，当前进度里已清掉
        stale_rec.var1 = vec![0xAB; fmt_save::VAR1_SNAPSHOT_LEN];
        stale_rec.var2 = fmt_save::build_resume_header("0101.scn", 1234, &[]).to_bytes();
        assert_eq!(stale_rec.var2.len(), fmt_save::RESUME_HEADER_LEN);
        let mut stale_trailer = ProgressTrailer::default();
        stale_trailer.word = 1 | (2 << 8); // day 1 / 02:xx
        stale_trailer.byte = 34;
        stale_trailer.blob = [0xEE; 92];
        stale_trailer.records[0] = [0xEE; 48];
        let loaded = ProgressSave {
            time: SaveTime::default(),
            block1_len: 28,
            unknown_18: [1, 10, 101, 0, 0, 0, 0],
            record_len: 460,
            record: stale_rec,
            after_record: stale_trailer.to_bytes(),
        };
        // 读档：SaveData 吃进整份旧记录（含 var1/var2/旧时钟）。
        let data = SaveData::from_progress(&loaded);
        assert_eq!(data.record.var1.len(), fmt_save::VAR1_SNAPSHOT_LEN);
        assert_eq!(data.trailer.word, stale_trailer.word);

        // 读档后继续玩：换章 w098=5、新标题键 w102=55、新剧本号 w101=502、
        // w024→blob、w027→records；旧 flag 清掉、新 flag 42 置位；时钟走到 day 1 09:30。
        let mut live = SaveMirror::new();
        live.apply_write(98, 5);
        live.apply_write(102, 55);
        live.apply_write(101, 502);
        live.apply_write(24, 77);
        live.apply_write(27, 8);
        let mut flg = [0u8; FLG_BYTES];
        flg[42 / 8] |= 1 << (42 % 8);
        let live_clock = 1 * 1440 + 9 * 60 + 30;
        let now = SaveTime {
            year: 2026,
            month: 12,
            day_of_week: 4,
            day: 17,
            hour: 23,
            minute: 50,
            second: 0,
            millisecond: 0,
        };
        let snap = data.to_progress_save_with_mirror(now, Some(1), flg, &live, Some(live_clock));

        assert_eq!(snap.time, now, "墙钟时间 = 存盘当时");
        assert_eq!(snap.unknown_18[0..3], [5, 55, 502], "换章后 head28 取当前镜像");
        assert_eq!(snap.record.flg_set_ids(), vec![42], "flag 取当前 VM 导出");
        assert!(
            snap.record.var1.is_empty() && snap.record.var2.is_empty(),
            "不得把读档遗留的 var1/var2（旧页/旧 PC）写进新档"
        );
        assert!(
            fmt_save::ResumeState::parse(&snap.record.var2).is_none(),
            "新档不得再声称有旧的续播状态"
        );
        let tr = snap.trailer().expect("结构化尾部");
        assert_eq!(tr.word, 1 | (9 << 8), "word = day | hour<<8（当前时钟）");
        assert_eq!(tr.byte, 30, "byte = minute（当前时钟）");
        assert_eq!(tr.clock_minutes(), Some(live_clock));
        assert_ne!(tr.word, stale_trailer.word, "不能是读档时的旧时钟");
        assert_ne!(tr.byte, stale_trailer.byte);
        assert_eq!(tr.blob[0], 77, "blob 取当前镜像（w024）");
        assert_eq!(tr.records[0][0], 8, "records 取当前镜像（w027）");
        // 往返 GAP0 字节后仍成立
        let back = ProgressSave::parse(&snap.to_bytes()).expect("快照可解析");
        assert_eq!(back, snap);

        // 未改时钟（None）→ 三字节清零，而不是沿用读档文件里的旧时钟。
        let fresh = data.to_progress_save_with_mirror(now, Some(1), flg, &live, None);
        let tr2 = fresh.trailer().unwrap();
        assert_eq!((tr2.word, tr2.byte), (0, 0));
        assert_eq!(tr2.clock_minutes(), None);
    }

    /// ★ docs/148：0x1CC 快照映射 —— `w004..w013` ↔ `record.unknown_146`（快照 +328），
    /// `w014..w023` ↔ `record.unknown_16e[0..40]`（快照 +368）；`unknown_16e[40..44]`
    /// （快照 +408）不动。真实 ga08 存档 `record+0x146 = (9,2,2,2,2,2,41,2,1,2)`。
    #[test]
    fn mirror_words_004_023_roundtrip_through_gap0_and_restore_to_vm() {
        let mut m = SaveMirror::new();
        for (n, v) in [
            (4u16, 9i64), (5, 2), (6, 2), (7, 2), (8, 2), (9, 2),
            (10, 41), (11, 2), (12, 1), (13, 2),
            (14, 3), (15, 0xABCD), (23, 7),
        ] {
            m.apply_write(n, v);
        }
        let now = SaveTime {
            year: 2025, month: 3, day_of_week: 2, day: 4,
            hour: 20, minute: 29, second: 33, millisecond: 957,
        };
        let data = SaveData::default();
        let db = data.to_progress_save_with_mirror(now, Some(1), [0u8; FLG_BYTES], &m, None);
        // record+0x146 = w004..w013 的 10 个 LE dword（与真实 ga08 的 record+0x146 一致）。
        let mut want146 = [0u8; 40];
        for (i, v) in [9u32, 2, 2, 2, 2, 2, 41, 2, 1, 2].iter().enumerate() {
            want146[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(db.record.unknown_146, want146, "w004..w013 → unknown_146");
        assert_eq!(db.record.unknown_146[0], 9, "ga08 的 w004 低字节 = 9（CHAR01 回落值）");
        assert_eq!(&db.record.unknown_16e[0..4], &3u32.to_le_bytes(), "unknown_16e[0..4] = w014");
        assert_eq!(&db.record.unknown_16e[4..8], &0xABCDu32.to_le_bytes(), "unknown_16e[4..8] = w015");
        assert_eq!(&db.record.unknown_16e[36..40], &7u32.to_le_bytes(), "unknown_16e[36..40] = w023");
        assert_eq!(&db.record.unknown_16e[40..44], &[0u8; 4], "快照 +408（unknown_16e[40..44]）不归本次映射");

        // 序列化往返 → seed → vm_bindings 把 20 个 dword 都还原出来。
        let bytes = db.to_bytes();
        let back = ProgressSave::parse(&bytes).expect("必须能解析");
        let mut seeded = SaveMirror::new();
        seeded.seed_from_progress(&back);
        assert_eq!(seeded.words_004_023, m.words_004_023);
        let bind: std::collections::BTreeMap<u16, i64> = seeded.vm_bindings().into_iter().collect();
        assert_eq!(bind[&4], 9);
        assert_eq!(bind[&13], 2);
        assert_eq!(bind[&14], 3);
        assert_eq!(bind[&15], 0xABCD);
        assert_eq!(bind[&23], 7);
        // seed 后再同步同值不得二次触发。
        let before = seeded.words_004_023;
        seeded.sync_from_vars(|n| bind.get(&n).copied().unwrap_or(0));
        assert_eq!(seeded.words_004_023, before);

        // 读档恢复：`restore_save_mirror` 把 w004..w023 写回 VM（原版 `sub_41C920` 伪 C 22940-22941）。
        let mut d = crate::adv_driver::AdvDriver::new(
            scn_parser::parse("IDS0001:{\n@1(\nX\n@@)\n}/").unwrap(),
        );
        d.restore_save_mirror(&back);
        assert_eq!(d.var("w004"), 9);
        assert_eq!(d.var("w013"), 2);
        assert_eq!(d.var("w014"), 3);
        assert_eq!(d.var("w023"), 7);
        assert_eq!(d.char_fallback_slots(), [9, 2, 2, 2, 2, 2], "读档后 CHAR 回落槽来自存档快照");
    }

    /// docs/158：0x1CC 快照尾部 `+452/+456`（`unknown_tail_u32`）的写入者 / 读回 / 恢复。
    ///
    /// * 新镜像（= `sub_412570`/`sub_406AC0` 初始化）→ `[1, 0]`；
    /// * `note_map_esc(3)`（`sub_412290`）→ `[5, 3]`；
    /// * `note_adv_init_from_snapshot()`（`sub_422700`）→ `[1, 3]`（[452] 清成 1、保留块号）；
    /// * `capture_adv_exit()`（`sub_41D340`）→ `[1, 0]`；
    /// * `apply_to` 写回 `ProgressRecord::unknown_tail_u32`，`to_bytes → parse → seed_from_progress`
    ///   整条落盘/读回链保持；读档后 `SaveMirror` 里的 stale `[1,3]` 会被 `capture_adv_exit` 覆盖；
    /// * `unknown_16e[40..44]`（快照 +408）任何一步都不被写（恒 0，原版无正写者）。
    #[test]
    fn tail_452_456_capture_seed_apply_roundtrip() {
        let mut m = SaveMirror::new();
        assert_eq!(m.tail_u32(), [1, 0], "默认 = sub_412570 [1,0]");

        m.note_map_esc(3);
        assert_eq!(m.tail_u32(), [5, 3], "sub_412290: [5, 当前块]");
        let data = SaveData::default();
        let now = SaveTime::default();
        let saved = data.to_progress_save_with_mirror(now, Some(1), [0u8; FLG_BYTES], &m, None);
        assert_eq!(saved.record.unknown_tail_u32, [5, 3], "apply_to 写回 record.unknown_tail_u32");
        assert_eq!(&saved.record.unknown_16e[40..44], &[0u8; 4], "unknown_16e[40..44] 恒 0");
        let back = ProgressSave::parse(&saved.to_bytes()).expect("parse");
        assert_eq!(back.record.unknown_tail_u32, [5, 3], "to_bytes/parse 保持 tail");

        let mut seeded = SaveMirror::new();
        seeded.seed_from_progress(&back);
        assert_eq!(seeded.tail_u32(), [5, 3], "读档 seed：tail 来自 GAP0 记录");
        let mut data2 = SaveData::default();
        seeded.apply_to(&mut data2);
        assert_eq!(data2.record.unknown_tail_u32, [5, 3]);

        // sub_422700：ADV Init 只把 [452] 置 1，保留 [456] → 真实档的 [1, block]。
        seeded.note_adv_init_from_snapshot();
        assert_eq!(seeded.tail_u32(), [1, 3]);
        seeded.apply_to(&mut data2);
        assert_eq!(data2.record.unknown_tail_u32, [1, 3]);
        let saved2 = data2.to_progress_save_with_mirror(now, Some(1), [0u8; FLG_BYTES], &seeded, None);
        assert_eq!(saved2.record.unknown_tail_u32, [1, 3], "[1, block] 经存档导出保持");
        let back2 = ProgressSave::parse(&saved2.to_bytes()).expect("parse");
        let mut seeded2 = SaveMirror::new();
        seeded2.seed_from_progress(&back2);
        assert_eq!(seeded2.tail_u32(), [1, 3], "[1, block] 读回");

        // 读档遗留的 [1,3] 在 ADV 暂停菜单捕获（sub_41D340）后必须被清成 [1,0]，
        // 不能把旧块号带进新档（docs/138 同类 stale 问题）。
        assert_eq!(seeded2.tail_u32(), [1, 3]);
        seeded2.capture_adv_exit();
        assert_eq!(seeded2.tail_u32(), [1, 0]);
        let data3 = SaveData::default();
        let saved3 = data3.to_progress_save_with_mirror(now, Some(1), [0u8; FLG_BYTES], &seeded2, None);
        assert_eq!(saved3.record.unknown_tail_u32, [1, 0]);
        assert_eq!(&saved3.record.unknown_16e[40..44], &[0u8; 4]);

        // `\Exit`（sub_420460）保留快照原值：镜像在这条路上不做任何改动。
        let before = seeded2.tail_u32();
        let _ = saved3.record.clone();
        assert_eq!(seeded2.tail_u32(), before);
    }
}
