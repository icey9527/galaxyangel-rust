//! `mpXX_Y_Z.tbl` 关卡表：7 段 `STAGE / SCENE / AW_UNIT / EF_UNIT / MF_UNIT / MO_UNIT / LF_UNIT`。
//!
//! 真数据（22 张，`gadat002.pak` #329–354 不连续）：
//! 每张 7 段都在（`LF_UNIT` 全为空段）；`STAGE` 97 条（ordinal #1..#230 稀疏），
//! `SCENE` 77–102 条；每个单位占 17 条记录（基址 `#100 + 20*n`，偏移 +0..+16）。
//!
//! 字段可信度见各字段注释（A/B/C 的定义见 crate 文档）。

use std::collections::BTreeMap;
use std::fmt;

use fmt_tbl::Iidx;

use crate::raw::{collect_raw, RawEntry, RawSection};
use crate::SlgError;

/// 关卡表的 7 个段名（真数据每张都有）。
pub const MAP_SECTIONS: [&str; 7] = [
    "STAGE", "SCENE", "AW_UNIT", "EF_UNIT", "MF_UNIT", "MO_UNIT", "LF_UNIT",
];

/// 单位阵营（按段名区分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Faction {
    /// `AW_UNIT`：我方（真数据 150 个出生槽）。
    Aw,
    /// `EF_UNIT`：敌方（292 槽）。
    Ef,
    /// `MF_UNIT`：僚机/中立商船等（15 槽，`Unit_MF1.idx`）。
    Mf,
    /// `MO_UNIT`：地图物件（17 槽，`Unit_MO1.idx`）。
    Mo,
    /// `LF_UNIT`：22 张真表里全为 0 条记录（未见引用，保留段）。
    Lf,
}

impl Faction {
    /// 全部 5 个阵营，顺序 AW/EF/MF/MO/LF。
    pub const ALL: [Faction; 5] = [
        Faction::Aw,
        Faction::Ef,
        Faction::Mf,
        Faction::Mo,
        Faction::Lf,
    ];

    /// 对应的段名。
    pub const fn section(self) -> &'static str {
        match self {
            Self::Aw => "AW_UNIT",
            Self::Ef => "EF_UNIT",
            Self::Mf => "MF_UNIT",
            Self::Mo => "MO_UNIT",
            Self::Lf => "LF_UNIT",
        }
    }

    /// 短名（`AW` / `EF` / `MF` / `MO` / `LF`）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Aw => "AW",
            Self::Ef => "EF",
            Self::Mf => "MF",
            Self::Mo => "MO",
            Self::Lf => "LF",
        }
    }
}

impl fmt::Display for Faction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 一张关卡表里各阵营的单位槽数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct UnitCounts {
    pub aw: usize,
    pub ef: usize,
    pub mf: usize,
    pub mo: usize,
    pub lf: usize,
}

impl UnitCounts {
    /// 全部出生槽（含 LF）。
    pub fn total(&self) -> usize {
        self.aw + self.ef + self.mf + self.mo + self.lf
    }

    /// 非 LF 出生槽（docs/171 §2.4 的 474 = AW150 + EF292 + MO17 + MF15）。
    pub fn combat_total(&self) -> usize {
        self.total() - self.lf
    }
}

/// `STAGE` 段的类型化视图。
///
/// 每个字段的注释以 `#N` 标出 IIDX 里的 ordinal 键；所有键（含这里没列出的
/// `#200..#230` 条件块）都可以从 [`StageTable::get_raw`] / [`StageTable::value`] 取回。
#[derive(Debug, Clone, PartialEq)]
pub struct StageDef {
    /// `#1` 关标题（如 `ST0111`）。**A**
    pub title: String,
    /// `#2` 地图全宽（格数，真数据 32/48/64）：`sub_445E20` 为 0 时取 100，再 ×1000
    /// 写入 `battle+24`（世界单位），相机 ringB 夹取 `sub_43D660` 用其半值减 500。**A**
    pub num_2: i32,
    /// `#3` 地图全深（格数，真数据与 `#2` 相同）：同上写入 `battle+28`。**A**
    pub num_3: i32,
    /// `#5` 我方（AW）单位初始数；22/22 张都等于 `AW_UNIT` 槽数。**B**
    pub aw_count: i32,
    /// `#6` 敌方（EF）单位初始数；22/22 张都等于 `EF_UNIT` 槽数。**B**
    pub ef_count: i32,
    /// `#7` MF 单位数；4 张有 MF 的表都等于 `MF_UNIT` 槽数。**B**
    pub mf_count: i32,
    /// `#8` 整数；22 张真表全为 0，语义未证。**C**
    pub num_8: i32,
    /// `#9` MO 单位数；3 张有 MO 的表都等于 `MO_UNIT` 槽数。**B**
    pub mo_count: i32,
    /// `#10` 旗舰/模型 id（如 `MU103`）。**B**
    pub boss_model: String,
    /// `#11` 3D 坐标 `x,y,z`（如 `125,-16,523`）。**B**
    pub boss_pos: [f32; 3],
    /// `#20` 整数（真数据全为 15）。**C**
    pub param_20: i32,
    /// `#21` 整数（真数据全为 50）。**C**
    pub param_21: i32,
    /// `#25..#29` 的 ON/OFF 开关；下标 `key - 25`。真数据缺 `#28`（所以恒 `None`）。**C**
    pub switches_25_29: [Option<bool>; 5],
    /// `#30..#35` 胜利/目标条件**显示文本**（空串 = 该槽未用）。只是文本，不是判定代码。**A**（文本）/ B（"胜利"归类）
    pub win_texts: [String; 6],
    /// `#36..#38` 失败条件**显示文本**（空串 = 未用）。**A**（文本）/ B（"失败"归类）
    pub lose_texts: [String; 3],
    /// `#50..#54` 机师表文件名：真数据依次为 PA（我）/PE（敌）/PN（中立）/空/PO（物件）。空串 = 该关不用。**A**
    pub pilot_tables: [String; 5],
    /// `#60..#64` 单位定义文件名（`Unit_AW*.idx` 等）。**A**
    pub unit_indices: [String; 5],
    /// `#70` 武器表名（真数据恒 `Wepon1.idx`）。**A**
    pub weapon_table: String,
    /// `#77` `.mox`（如 `ob41.mox`）。**A**（值）/ C（用途）
    pub mox_77: String,
    /// `#78` `.mox`（如 `ob01.mox`）。**A**（值）/ C（用途）
    pub mox_78: String,
    /// `#80` 场景 `.x`（如 `hk01_1_1.x`）。**A**（值）/ C（用途）
    pub x_80: String,
    /// `#81` `.x` 或 `NULL`（如 `hy01_2_1.x`）。**A**（值）/ C（用途）
    pub x_81: String,
    /// `#82` `.x` 或 `NULL`（如 `hg07_1_1.x`）。**A**（值）/ C（用途）
    pub x_82: String,
    /// `#84` `dmXX.tbl`。**A**（值）/ C（用途）
    pub dm_table: String,
    /// `#85` `dmface32.tbl`。**A**（值）/ C（用途）
    pub dm_face_32: String,
    /// `#86` `dmface16.tbl`。**A**（值）/ C（用途）
    pub dm_face_16: String,
    /// `#87` `auXX.x`。**A**（值）/ C（用途）
    pub au_x: String,
    /// `#92` 整数（真数据恒 64）。语义未证。**C**
    pub num_92: i32,
    /// `#93` BGM 文件名（如 `BGM_S02.wav`）。**A**（值）
    pub bgm: String,
    /// `#94` 音效前缀（如 `SLGSE_riper_`）。**A**（值）
    pub se_94: String,
    /// `#95` 音效前缀（如 `SLGSE_supply_`）。**A**（值）
    pub se_95: String,
    /// `#100..#110` 的 11 个浮点参数（真数据如 `0.4, 0.5, 0.005, 0.015, …`）。语义未证。**C**
    pub float_params_100_110: [f32; 11],
    /// `#120..#122` 三个 `Effects*.tbl` 名。**A**（值）/ C（用途）
    pub effects_120_122: [String; 3],
    /// `#123..#125` 三个 `db*.tbl` 名。**A**（值）/ C（用途）
    pub db_123_125: [String; 3],
}

impl StageDef {
    fn from_section(sec: &RawSection) -> Result<Self, SlgError> {
        let mut switches = [None; 5];
        for (i, slot) in switches.iter_mut().enumerate() {
            let key = 25 + i as u32;
            if sec.raw(key).is_some() {
                *slot = Some(sec.req_on_off(key)?);
            }
        }
        Ok(Self {
            title: sec.req_text(1)?,
            num_2: sec.req_i32(2)?,
            num_3: sec.req_i32(3)?,
            aw_count: sec.req_i32(5)?,
            ef_count: sec.req_i32(6)?,
            mf_count: sec.req_i32(7)?,
            num_8: sec.req_i32(8)?,
            mo_count: sec.req_i32(9)?,
            boss_model: sec.req_text(10)?,
            boss_pos: sec.req_f32_list::<3>(11)?,
            param_20: sec.req_i32(20)?,
            param_21: sec.req_i32(21)?,
            switches_25_29: switches,
            win_texts: [
                sec.req_text(30)?,
                sec.req_text(31)?,
                sec.req_text(32)?,
                sec.req_text(33)?,
                sec.req_text(34)?,
                sec.req_text(35)?,
            ],
            lose_texts: [sec.req_text(36)?, sec.req_text(37)?, sec.req_text(38)?],
            pilot_tables: [
                sec.req_text(50)?,
                sec.req_text(51)?,
                sec.req_text(52)?,
                sec.req_text(53)?,
                sec.req_text(54)?,
            ],
            unit_indices: [
                sec.req_text(60)?,
                sec.req_text(61)?,
                sec.req_text(62)?,
                sec.req_text(63)?,
                sec.req_text(64)?,
            ],
            weapon_table: sec.req_text(70)?,
            mox_77: sec.req_text(77)?,
            mox_78: sec.req_text(78)?,
            x_80: sec.req_text(80)?,
            x_81: sec.req_text(81)?,
            x_82: sec.req_text(82)?,
            dm_table: sec.req_text(84)?,
            dm_face_32: sec.req_text(85)?,
            dm_face_16: sec.req_text(86)?,
            au_x: sec.req_text(87)?,
            num_92: sec.req_i32(92)?,
            bgm: sec.req_text(93)?,
            se_94: sec.req_text(94)?,
            se_95: sec.req_text(95)?,
            // 注意：这 11 个浮点各自占一个 ordinal 键（#100..#110），不是逗号列表。
            float_params_100_110: {
                let mut out = [0f32; 11];
                for (i, slot) in out.iter_mut().enumerate() {
                    *slot = sec.req_f32(100 + i as u32)?;
                }
                out
            },
            effects_120_122: [sec.req_text(120)?, sec.req_text(121)?, sec.req_text(122)?],
            db_123_125: [sec.req_text(123)?, sec.req_text(124)?, sec.req_text(125)?],
        })
    }

    /// 取 `#25..#29` 中的开关；键不在范围内或真数据缺该键时为 `None`。
    pub fn switch(&self, key: u32) -> Option<bool> {
        if (25..=29).contains(&key) {
            self.switches_25_29[(key - 25) as usize]
        } else {
            None
        }
    }

    /// 12 个胜利/失败条件文本槽（`#30..#35` 后接 `#36..#38`），过滤掉空串。
    pub fn condition_texts(&self) -> Vec<&str> {
        self.win_texts
            .iter()
            .chain(self.lose_texts.iter())
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .collect()
    }
}

/// `SCENE` 段的一条（ordinal 键稀疏）。`#1 = 场景名 .x`；其余键语义未细读（C）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneEntry {
    pub key: u32,
    pub value: String,
}

/// 一个出生单位：`AW_UNIT/EF_UNIT/MF_UNIT/MO_UNIT/LF_UNIT` 段里以
/// `base_key = 100 + 20*n` 为基址的 17 条记录（+0..+16）。
///
/// 字段语义：带编号的字段来自 docs/171 §2.4 的真样与 `mp01_units_full.txt`。
/// `+0..#4`、`+5` 矩阵、`+10/#16` ON/OFF、`+11` 指令文本为 **A**；
/// `+3` 状态、`+6` 两浮点、`+7..#9`、`+13`、`+14` 标志串、`+15` 数值为 **B/C**（形态确定，语义未证）。
#[derive(Debug, Clone, PartialEq)]
pub struct UnitSpawn {
    /// 该组第一条记录的键：`100 + 20*n`。
    pub base_key: u32,
    /// 槽号 `n`（= `(base_key - 100) / 20`；真数据 base 从 100 起）。
    pub slot: u32,
    /// `+0` 单位实例 id（`MU100` / `MU201` …）。**A**
    pub unit_id: String,
    /// `+1` 单位类型（`UN####`，指向 `Unit_*.idx` 的段名）。**A**
    pub unit_type: String,
    /// `+2` 机师 id（`PI####`，指向 `PA/PE/PN/PO` 表的段名）。**A**
    pub pilot_id: String,
    /// `+3` 状态字段（真数据全为 `NULL`）。语义未证。**C**
    pub status: String,
    /// `+4` 实例显示名（`GA001` / `ENEMY01` / `OBJECT01` …）。**A**
    pub display_name: String,
    /// `+5` 16 个浮点：4×4 世界矩阵（行主序、按存储顺序）。**A**（形态）/ B（行列约定未用汇编核）
    pub matrix: [f32; 16],
    /// `+6` 2 个浮点（真数据多为 `0.0,-1.0`，也有 `-90.0,-1.0`）。语义未证。**C**
    pub vec2: [f32; 2],
    /// `+7..#9` 三个 i32（真数据全 0）。语义未证。**C**
    pub ints_7_9: [i32; 3],
    /// `+10` ON/OFF（我方真数据 ON，敌方/物件 OFF）。**B**
    pub on_off_110: bool,
    /// `+11` 初始行动指令文本（真数据：`攻击` / `移动` / `待机`，GBK 解码）。**A**（文本）/ B（规则语义）
    pub action: String,
    /// `+12` 目标：攻击时是 `MU###` 目标 id；移动时是坐标分量（如 `9000`）；待机为 `0`。**A**（文本）/ B（按指令解释）
    pub target_id: String,
    /// `+13` i32：移动指令时为第二个坐标分量（如 `3000`），否则多为 0。**B**
    pub int_113: i32,
    /// `+14` 8 个 i32 的标志串（如 `1,1,0,0,0,0,0,0`）。语义未证。**C**
    pub flags_114: [i32; 8],
    /// `+15` i32 数值（真数据 0/300/500/1000…）。疑似速度/高度等，未证。**C**
    pub value_115: i32,
    /// `+16` ON/OFF（我方真数据 OFF；敌方/物件部分 ON）。**B**
    pub on_off_116: bool,
    /// 本组全部原始记录（按绝对键升序，通常 17 条）。未识别键也在这里。
    pub raw: Vec<RawEntry>,
}

impl UnitSpawn {
    fn from_group(
        section: &str,
        base_key: u32,
        mut entries: Vec<RawEntry>,
    ) -> Result<Self, SlgError> {
        entries.sort_by_key(|e| e.key);
        let raw_section = RawSection {
            name: section.to_string(),
            entries: entries.clone(),
        };
        let slot = base_key.saturating_sub(100) / 20;
        Ok(Self {
            base_key,
            slot,
            unit_id: raw_section.req_text(base_key)?,
            unit_type: raw_section.req_text(base_key + 1)?,
            pilot_id: raw_section.req_text(base_key + 2)?,
            status: raw_section.req_text(base_key + 3)?,
            display_name: raw_section.req_text(base_key + 4)?,
            matrix: raw_section.req_f32_list::<16>(base_key + 5)?,
            vec2: raw_section.req_f32_list::<2>(base_key + 6)?,
            ints_7_9: [
                raw_section.req_i32(base_key + 7)?,
                raw_section.req_i32(base_key + 8)?,
                raw_section.req_i32(base_key + 9)?,
            ],
            on_off_110: raw_section.req_on_off(base_key + 10)?,
            action: raw_section.req_text(base_key + 11)?,
            target_id: raw_section.req_text(base_key + 12)?,
            int_113: raw_section.req_i32(base_key + 13)?,
            flags_114: raw_section.req_i32_list::<8>(base_key + 14)?,
            value_115: raw_section.req_i32(base_key + 15)?,
            on_off_116: raw_section.req_on_off(base_key + 16)?,
            raw: entries,
        })
    }

    /// 取本组某个偏移（0..=19）的原始记录（键 = `base_key + offset`）。
    pub fn entry(&self, offset: u32) -> Option<&RawEntry> {
        self.raw.iter().find(|e| e.key == self.base_key + offset)
    }

    /// 按键取本组原始记录的文本（键是绝对键，如 `base_key + 17`）。
    pub fn text(&self, key: u32) -> Option<String> {
        self.raw.iter().find(|e| e.key == key).map(RawEntry::text)
    }
}

/// 一张关卡表（`mpXX_Y_Z.tbl`）的类型化视图 + 全部原始记录。
#[derive(Debug, Clone, PartialEq)]
pub struct StageTable {
    /// `STAGE` 段类型化字段。
    pub stage: StageDef,
    /// `SCENE` 段（按 key 升序）。
    pub scenes: Vec<SceneEntry>,
    pub aw_units: Vec<UnitSpawn>,
    pub ef_units: Vec<UnitSpawn>,
    pub mf_units: Vec<UnitSpawn>,
    pub mo_units: Vec<UnitSpawn>,
    pub lf_units: Vec<UnitSpawn>,
    /// 全表 7 段的原始记录（段表顺序 → 键升序；含 `#200..#230` 条件块与任何未识别键）。
    pub raw: Vec<RawEntry>,
}

impl StageTable {
    /// 解析一张关卡表。任何字段缺失/类型不符都返回 [`SlgError`]（绝不 panic）。
    pub fn parse(bytes: &[u8]) -> Result<Self, SlgError> {
        let iidx = Iidx::parse(bytes)?;
        let raw = collect_raw(&iidx);

        let stage_sec = RawSection::take(&iidx, "STAGE")?;
        let scene_sec = RawSection::take(&iidx, "SCENE")?;
        let aw_sec = RawSection::take(&iidx, "AW_UNIT")?;
        let ef_sec = RawSection::take(&iidx, "EF_UNIT")?;
        let mf_sec = RawSection::take(&iidx, "MF_UNIT")?;
        let mo_sec = RawSection::take(&iidx, "MO_UNIT")?;
        let lf_sec = RawSection::take(&iidx, "LF_UNIT")?;

        let stage = StageDef::from_section(&stage_sec)?;
        let scenes = scene_sec
            .entries
            .iter()
            .filter(|e| e.name.is_none())
            .map(|e| SceneEntry {
                key: e.key,
                value: e.text(),
            })
            .collect();

        Ok(Self {
            stage,
            scenes,
            aw_units: parse_unit_section(&aw_sec)?,
            ef_units: parse_unit_section(&ef_sec)?,
            mf_units: parse_unit_section(&mf_sec)?,
            mo_units: parse_unit_section(&mo_sec)?,
            lf_units: parse_unit_section(&lf_sec)?,
            raw,
        })
    }

    /// 某阵营的全部出生单位。
    pub fn units(&self, faction: Faction) -> &[UnitSpawn] {
        match faction {
            Faction::Aw => &self.aw_units,
            Faction::Ef => &self.ef_units,
            Faction::Mf => &self.mf_units,
            Faction::Mo => &self.mo_units,
            Faction::Lf => &self.lf_units,
        }
    }

    /// 各阵营单位槽数。
    pub fn counts(&self) -> UnitCounts {
        UnitCounts {
            aw: self.aw_units.len(),
            ef: self.ef_units.len(),
            mf: self.mf_units.len(),
            mo: self.mo_units.len(),
            lf: self.lf_units.len(),
        }
    }

    /// 按 `(段名, ordinal 键)` 取原始记录——**任何键都取得到**（条件块 `#200..#230` 等）。
    pub fn get_raw(&self, section: &str, key: u32) -> Option<&RawEntry> {
        self.raw
            .iter()
            .find(|e| e.section == section && e.name.is_none() && e.key == key)
    }

    /// 按 `(段名, ordinal 键)` 取 CP936 解码后的文本。
    pub fn value(&self, section: &str, key: u32) -> Option<String> {
        self.get_raw(section, key).map(RawEntry::text)
    }

    /// 人类可读摘要（供 [`crate::SlgTables::dump_summary`] 用）。
    pub fn dump_summary(&self) -> String {
        let c = self.counts();
        let mut s = format!(
            "StageTable {{ title={:?}, AW={}, EF={}, MF={}, MO={}, LF={}, scenes={}, records={} }}\n",
            self.stage.title,
            c.aw,
            c.ef,
            c.mf,
            c.mo,
            c.lf,
            self.scenes.len(),
            self.raw.len()
        );
        s.push_str(&format!(
            "  STAGE #2={} #3={} #8={} #10={:?} #11={:?} #20={} #21={} #92={}\n",
            self.stage.num_2,
            self.stage.num_3,
            self.stage.num_8,
            self.stage.boss_model,
            self.stage.boss_pos,
            self.stage.param_20,
            self.stage.param_21,
            self.stage.num_92
        ));
        s.push_str(&format!(
            "  #30..#35 win={:?}\n  #36..#38 lose={:?}\n",
            self.stage.win_texts, self.stage.lose_texts
        ));
        s.push_str(&format!(
            "  #50..#54 pilots={:?}\n  #60..#64 units={:?}\n  #70 weapon={:?}\n",
            self.stage.pilot_tables, self.stage.unit_indices, self.stage.weapon_table
        ));
        s.push_str(&format!(
            "  #77={:?} #78={:?} #80={:?} #81={:?} #82={:?}\n",
            self.stage.mox_77, self.stage.mox_78, self.stage.x_80, self.stage.x_81, self.stage.x_82
        ));
        s.push_str(&format!(
            "  #84={:?} #85={:?} #86={:?} #87={:?} #93={:?} #94={:?} #95={:?}\n",
            self.stage.dm_table,
            self.stage.dm_face_32,
            self.stage.dm_face_16,
            self.stage.au_x,
            self.stage.bgm,
            self.stage.se_94,
            self.stage.se_95
        ));
        s.push_str(&format!(
            "  #100..#110={:?}\n  #120..#122={:?} #123..#125={:?}\n",
            self.stage.float_params_100_110, self.stage.effects_120_122, self.stage.db_123_125
        ));
        for faction in Faction::ALL {
            for u in self.units(faction) {
                s.push_str(&format!(
                    "  {}[{}] #{} {} type={} pilot={} name={:?} action={:?} target={:?} #113={} #115={} #110={} #116={}\n",
                    faction,
                    u.slot,
                    u.base_key,
                    u.unit_id,
                    u.unit_type,
                    u.pilot_id,
                    u.display_name,
                    u.action,
                    u.target_id,
                    u.int_113,
                    u.value_115,
                    u.on_off_110,
                    u.on_off_116
                ));
            }
        }
        s
    }
}

/// 把一个单位段的记录按基址 `key / 20 * 20` 分组，解析成 `UnitSpawn`。
fn parse_unit_section(sec: &RawSection) -> Result<Vec<UnitSpawn>, SlgError> {
    let mut groups: BTreeMap<u32, Vec<RawEntry>> = BTreeMap::new();
    for e in &sec.entries {
        // 真数据全是 ordinal；named 记录（若有）不进组，仍保留在表级 raw 里。
        if e.name.is_some() {
            continue;
        }
        let base = e.key - e.key % 20;
        groups.entry(base).or_default().push(e.clone());
    }
    let mut out = Vec::with_capacity(groups.len());
    for (base, entries) in groups {
        out.push(UnitSpawn::from_group(&sec.name, base, entries)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faction_names_and_counts() {
        assert_eq!(Faction::Aw.section(), "AW_UNIT");
        assert_eq!(Faction::Lf.as_str(), "LF");
        let c = UnitCounts {
            aw: 6,
            ef: 13,
            mf: 0,
            mo: 0,
            lf: 0,
        };
        assert_eq!(c.total(), 19);
        assert_eq!(c.combat_total(), 19);
        let c2 = UnitCounts { lf: 2, ..c };
        assert_eq!(c2.total(), 21);
        assert_eq!(c2.combat_total(), 19);
    }
}
