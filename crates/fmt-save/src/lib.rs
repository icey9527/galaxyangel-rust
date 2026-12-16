//! 存档格式：`save\ga%02d.sav` —— `Z0` 容器 + `GAS1` 设置 / `GAP0` 进度。
//!
//! 规格来源：**`docs/52-存档格式.md`**（本 crate 的每个数字都能在那份文档里查到出处）。
//! 该文档推翻了 `docs/38` 的旧结论：真实 `.sav` **不是** `GAS0` + 132 字节，
//! 而是 `Z0` deflate 包装，解开后是 `GAS1`（设置，144 字节）或 `GAP0`（进度）。
//!
//! # 三层，不要混
//!
//! ```text
//! 磁盘  .sav  = "Z0" + u32BE size + u32BE crc32 + raw deflate   ← z0.rs
//! 载荷        = "GAS1" + 144 字节设置结构                       ← gas1.rs
//!             | "GAP0" + 时间戳 + 记录块 + 变长尾                ← gap0.rs
//! ```
//!
//! `docs/52` §八 8.1 的原话是「**不要**把 `.sav` 当成裸结构读」。所以这里
//! 先 [`z0::decode`] 出载荷，再按魔数分派 —— 绝不在磁盘字节上直接找 `GAS1`。
//!
//! # `GAS0` 不实现
//!
//! `GAS0`（132 字节载荷）是**旧格式分支**：`sub_41B2D0` / `sub_41B400` 里确实有这段代码，
//! 但本机 **24 个真实存档里 0 个用它**（`docs/52` §七 U6）。没有样本就无法验证，
//! 因此本 crate **不实现** `GAS0` 的读写。遇到时明确报 [`SaveError::LegacyGas0`]，
//! 而不是按「144 减 3 个 dword」的推测去重排 —— 那是 `docs/52` §八 8.2 脚注里的
//! 推断，不是验证过的结论。
//!
//! # 未确认项一律标 TODO，不编实现
//!
//! `docs/52` §七 列的 U1..U7 在本 crate 里的落点：
//!
//! | 项 | 内容 | 本 crate 的处理 |
//! |---|---|---|
//! | U1 | 三个音量谁对应语音/音效 | 字段叫 `volume_a/b/c`，不叫 voice/se/pcm |
//! | U2 | `flg` flag N 对应哪段剧情 | 只提供位读写，不提供命名常量 |
//! | U3 | 记录块 `+0x100..+0x199` 与 399 字节尾部的含义 | 全部按不透明字节透传 |
//! | U4 | `save1\` 目录是谁建的 | 与本 crate 无关（路径不进来） |
//! | U5 | 自动/快速存档 | 未实现（没有第二套路径的证据） |
//! | U6 | `GAS0` 为何与真实文件矛盾 | 不实现，见上 |
//! | U7 | `GAP0` 头 `+0x18..+0x33` 的 8 个 u32 | **前三项已确认**（见 [`SaveProgressMark`]）：章节号 / `SaveLoad` 键 / 剧本号，来自脚本 `w098`/`w102`/`w101`。后四项仍原样透传 |
//!
//! # 快速上手
//!
//! ```
//! use fmt_save::Save;
//!
//! # fn load() -> Vec<u8> { Vec::new() }
//! let disk = load();                       // 一份 .sav 的全部字节
//! match Save::decode(&disk) {
//!     Ok(Save::Settings(s)) => {
//!         // 三个音量是已确认的字段；语义（BGM/语音/音效）仍未确认
//!         println!("音量 {:?}", s.settings.volumes());
//!     }
//!     Ok(Save::Progress(p)) => {
//!         // 时间戳 + flg 位图是可靠的；其余只是透传
//!         println!("{} 个 flag 已置位", p.record.flg_popcount());
//!     }
//!     Err(e) => println!("读不出来: {e}"),
//! }
//! ```
//!
//! # 写方向
//!
//! [`Save::encode`] 写出的是 `Z0` + **stored deflate**，长度与 CRC 都按真实载荷算。
//! 原版的 inflate 能读这种流，代价只是文件变大。原因见 [`z0`] 的模块文档。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod gap0;
pub mod gas1;
pub mod resume;
pub mod z0;

#[cfg(test)]
mod testdata;

use std::fmt;

pub use gap0::{
    missing_mark_warning, Gap0Error, ProgressRecord, ProgressSave, SaveProgressMark, SaveTime,
    FLG_BYTES, FLG_COUNT, GAP0_MAGIC, HEADER_LEN, LARGE_LEN, RECORD_FIXED_LEN, SMALL_LEN,
    TRAILER_TAIL_LEN,
};
pub use gas1::{
    Gas1, Gas1Error, GasSettings, DEFAULT_VOLUME_A, DEFAULT_VOLUME_B, DEFAULT_VOLUME_C, GAS1_MAGIC,
    TEX_DEPTH_32,
};
pub use resume::{
    build_resume_header, parse_scene_snapshot, ResumeFrame, ResumeState, SavedHistory,
    SavedSceneSnapshot, SeSlot, RESUME_COUNT_OFFSET, RESUME_DIALOGUE_FLAG_OFFSET, RESUME_FILENAME_LEN,
    RESUME_FILENAME_OFFSET, RESUME_FRAME_LEN, RESUME_HEADER_LEN, RESUME_PC_OFFSET,
    RESUME_SE_SLOT_COUNT, RESUME_SE_SLOT_LEN, RESUME_SE_SLOTS_OFFSET, RESUME_SPEAKER_OFFSET,
    RESUME_VM_STATE_OFFSET, VAR1_BG_OFFSET, VAR1_CURRENT_LARGE_OFFSET,
    VAR1_GCUT_MODE_OFFSET, VAR1_HISTORY_BITS_LEN, VAR1_HISTORY_BITS_OFFSET, VAR1_HISTORY_LEN,
    VAR1_HISTORY_OFFSET, VAR1_HISTORY_SLOTS, VAR1_HISTORY_SLOTS_OFFSET, VAR1_HISTORY_SLOT_LEN,
    VAR1_HISTORY_TEXT_LEN, VAR1_MINIFACE_OFFSET, VAR1_PAGES_OFFSET, VAR1_PAGE_COUNT,
    VAR1_PAGE_RECORD_LEN, VAR1_PAGE_TEXT_LEN, VAR1_PORTRAIT_SLOTS_OFFSET, VAR1_SNAPSHOT_LEN,
    VAR1_TEXT_LATCH_OFFSET,
};
pub use z0::{Z0Error, Z0Header, Z0_HEADER_LEN, Z0_MAGIC};

/// 一份存档文件的全部内容（已过 Z0 层）。
///
/// 枚举而不是「一个带 kind 字段的结构体」：设置档与进度档的载荷长度和字段
/// 完全不同（152 vs 881/62385），用枚举让「拿到进度档却读音量」在编译期就报错。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Save {
    /// `GAS1` 设置存档（槽 0 就是它）。
    Settings(Gas1),
    /// `GAP0` 进度存档（槽 1..11）。
    ///
    /// 装箱：`ProgressSave` 里有 256 + 10 + 20 + 40 + 40 + 44 字节的内联数组，
    /// 明显比 `Gas1` 大，不装箱会让每个 `Save` 都占大结构体的体积。
    Progress(Box<ProgressSave>),
}

/// 任何一层失败的总错误。
///
/// 分三层包而不是抹平成一个字符串：调用方通常想知道「是压缩层坏了（文件损坏）
/// 还是结构不认识（格式不对）」—— 前者可以提示玩家重新读，后者是程序问题。
#[derive(Debug)]
pub enum SaveError {
    /// `Z0` 层（解压 / 长度 / CRC）失败。
    Z0(Z0Error),
    /// `GAS1` 层失败。
    Gas1(Gas1Error),
    /// `GAP0` 层失败。
    Gap0(Gap0Error),
    /// 载荷魔数不是本 crate 认识的任何一种。
    UnknownMagic(
        /// 实际读到的 4 字节魔数。
        [u8; 4],
    ),
    /// 载荷太短，连 4 字节魔数都没有。
    EmptyPayload,
    /// 是 `GAS0`（旧格式 132 字节）。本 crate 有意不实现，见模块文档。
    LegacyGas0,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Z0(e) => write!(f, "{e}"),
            Self::Gas1(e) => write!(f, "{e}"),
            Self::Gap0(e) => write!(f, "{e}"),
            Self::UnknownMagic(m) => {
                write!(f, "存档载荷魔数未知: {m:02X?}（只认识 GAS1 / GAP0）")
            }
            Self::EmptyPayload => write!(f, "存档载荷为空（Z0 解出了 0 字节）"),
            Self::LegacyGas0 => write!(
                f,
                "这是 GAS0（旧格式 132 字节）。本机 24 个真实存档里 0 个使用它，\
                 没有样本可验证，故未实现（docs/52 §七 U6）"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<Z0Error> for SaveError {
    fn from(e: Z0Error) -> Self {
        Self::Z0(e)
    }
}

impl From<Gas1Error> for SaveError {
    fn from(e: Gas1Error) -> Self {
        Self::Gas1(e)
    }
}

impl From<Gap0Error> for SaveError {
    fn from(e: Gap0Error) -> Self {
        Self::Gap0(e)
    }
}

impl Save {
    /// 从磁盘字节解出一份存档（`Z0` 解压 + 魔数分派 + 结构解析）。
    pub fn decode(disk: &[u8]) -> Result<Self, SaveError> {
        let payload = z0::decode(disk)?;
        Self::parse_payload(&payload)
    }

    /// 从**已解压**的载荷解出一份存档。
    ///
    /// 与 [`Save::decode`] 分开的理由：`fmt-hub` 那条链路已经能把 `Z0` 条目流式解出来，
    /// 上层手里拿到的就是载荷；这时不该再要求它把载荷包回 `Z0` 才能调本函数。
    pub fn parse_payload(payload: &[u8]) -> Result<Self, SaveError> {
        if payload.len() < 4 {
            return Err(SaveError::EmptyPayload);
        }
        let magic = [payload[0], payload[1], payload[2], payload[3]];
        match magic {
            GAS1_MAGIC => Ok(Self::Settings(Gas1::parse(payload)?)),
            GAP0_MAGIC => Ok(Self::Progress(Box::new(ProgressSave::parse(payload)?))),
            // 旧格式：明确拒绝，不猜
            [b'G', b'A', b'S', b'0'] => Err(SaveError::LegacyGas0),
            other => Err(SaveError::UnknownMagic(other)),
        }
    }

    /// 序列化成**载荷**字节（`GAS1` / `GAP0`），不含 `Z0` 层。
    pub fn to_payload(&self) -> Vec<u8> {
        match self {
            Self::Settings(s) => s.to_bytes(),
            Self::Progress(p) => p.to_bytes(),
        }
    }

    /// 序列化成**磁盘**字节（`Z0` + stored deflate）。
    pub fn encode(&self) -> Vec<u8> {
        z0::encode(&self.to_payload())
    }

    /// 是不是设置档。
    pub const fn is_settings(&self) -> bool {
        matches!(self, Self::Settings(_))
    }

    /// 是不是进度档。
    pub const fn is_progress(&self) -> bool {
        matches!(self, Self::Progress(_))
    }

    /// 设置档的话取出结构。
    pub const fn settings(&self) -> Option<&GasSettings> {
        match self {
            Self::Settings(s) => Some(&s.settings),
            Self::Progress(_) => None,
        }
    }

    /// 进度档的话取出内容。
    pub fn progress(&self) -> Option<&ProgressSave> {
        match self {
            Self::Settings(_) => None,
            Self::Progress(p) => Some(p),
        }
    }

    /// 载荷的魔数（4 字节）。
    pub fn magic(&self) -> [u8; 4] {
        match self {
            Self::Settings(_) => GAS1_MAGIC,
            Self::Progress(_) => GAP0_MAGIC,
        }
    }
}

/// 存档槽号对应的文件名（`ga_base.tbl [BASE] SAVEDATA` = `save\ga%02d.sav`）。
///
/// **槽号与文件名编号一一对应，不做偏移**：槽 1 → `ga01.sav`，槽 11 → `ga11.sav`。
///
/// ⚠ **曾误加 `-1`**：旧实现写 `slot.saturating_sub(1)`，理由是「`%02d` 是 1-based
/// 但文件从 `ga00.sav` 起」。**这个前提是错的** —— `ga00.sav` 是**设置档**
/// （`GAS1` 头，84 B），不是进度槽位；11 个进度档正好是 `ga01..ga11`。
///
/// `0x0041500E` 的计数器初值 `0xB = 11` 与 `ga01..ga11` 的**个数**一致，
/// 说明槽号 `1..=11` 直接对应文件 `ga01..ga11`。
///
/// 设置档有自己的读取路径（`sub_403E10` 启动时载入），不经过本函数。
pub fn save_file_name(slot: u32) -> String {
    format!("ga{:02}.sav", slot)
}

/// 设置档的文件名（固定 `ga00.sav`）。
///
/// **设置档不是进度槽位** —— 它是 `GAS1` 头（84 B），与 11 个 `GAP0` 进度档不同类。
/// 原版启动时由 `sub_403E10` 单独载入，不经过槽位循环。
///
/// 实现上复用 [`save_file_name`] 的 `ga{:02}.sav` 模板并传 `0`：
/// **`0` 不是合法进度槽号，正是「设置档」的专用编号**，所以不新增字面量。
pub fn settings_file_name() -> String {
    // 槽 0 = 设置档（进度槽是 1..=11）
    save_file_name(0)
}

/// 存档路径里的目录名（`docs/52` §四：`CreateDirectoryA` 建的是 `save` 目录）。
pub const SAVE_DIR: &str = "save";

/// **进度槽位总数 = 11**（`ga01.sav..ga11.sav`）。
///
/// 证据（`[ASM-VERIFIED]`，2026-12-08 复核）：
/// ```text
/// 0x00414FEE: push  0x1b28                ; 一次分配 6952 B
/// 0x0041500E: mov   [esp+0x18], 0xb       ; 计数器 = 11
/// 0x00415016: <循环体>
/// 0x00415039: add   edi, 0x278            ; 步进 632 B
/// 0x0041503F: dec   eax
/// 0x00415048: jne   0x415016              ; 循环 11 次
/// ```
/// `11 × 0x278 = 0x1B28 = 6952` 精确整除 —— 循环次数**唯一自洽解是 11**。
///
/// ⚠ **曾误记为 12**：旧注释写「`v56 = 11` 循环 12 次」是把**计数器初值**
/// 当成了**循环次数**。初值 11 + `dec`/`jne` 的结构 = 执行 11 次，不是 12 次。
/// 若按 12 次算，`12 × 632 = 7584 > 6952`，循环体必然越界。
///
/// ⚠ **`ga00.sav` 不在槽位内**：它是独立的**设置档**（`GAS1` 头，84 B），
/// 与 11 个进度档（`GAP0` 头）不同类。磁盘上 `ga00..ga11` 共 12 个文件
/// = 1 个设置档 + 11 个进度档。
pub const SLOT_COUNT: u32 = 11;

#[cfg(test)]
mod tests {
    use super::testdata::{hex, payload_of, GA00_DISK_HEX, GA00_SAVE1_DISK_HEX, GA02_DISK_HEX};
    use super::*;

    // ------------------------------------------------------------------
    // 固定样本（不依赖外部文件）—— 从 docs/52 §六 抄来的真实特征值
    // ------------------------------------------------------------------

    /// `save\ga00.sav`：设置档，三个音量 700/179/658、位深 32。
    #[test]
    fn fixed_sample_settings_slot0() {
        let save = Save::decode(&hex(GA00_DISK_HEX)).expect("save/ga00.sav 应当解析成功");
        assert!(save.is_settings());
        let s = save.settings().expect("是设置档");
        assert_eq!(s.volumes(), (700, 179, 658));
        assert!(s.uses_tex32());
        assert!(save.progress().is_none());
        assert_eq!(save.magic(), *b"GAS1");
        // 载荷 152 字节
        assert_eq!(save.to_payload().len(), 152);
    }

    /// `save\ga02.sav`：进度档，时间 2025-03-04 20:29:33.957，24 个 flag。
    #[test]
    fn fixed_sample_progress_slot2() {
        let save = Save::decode(&hex(GA02_DISK_HEX)).expect("save/ga02.sav 应当解析成功");
        assert!(save.is_progress());
        let p = save.progress().expect("是进度档");
        assert_eq!(
            (
                p.time.year,
                p.time.month,
                p.time.day,
                p.time.hour,
                p.time.minute,
                p.time.second
            ),
            (2025, 3, 4, 20, 29, 33)
        );
        assert_eq!(p.record.flg_popcount(), 24);
        assert!(save.settings().is_none());
        assert_eq!(save.magic(), *b"GAP0");
        assert_eq!(save.to_payload().len(), SMALL_LEN);
        assert_eq!(p.after_record.len(), TRAILER_TAIL_LEN);
    }

    /// 两个设置档：音量一致、机器相关字段不同。
    #[test]
    fn fixed_samples_two_settings_agree_on_volumes() {
        let a = Save::decode(&hex(GA00_DISK_HEX)).unwrap();
        let b = Save::decode(&hex(GA00_SAVE1_DISK_HEX)).unwrap();
        let (a, b) = (a.settings().expect("设置档"), b.settings().expect("设置档"));
        assert_eq!(a.volumes(), (700, 179, 658));
        assert_eq!(b.volumes(), (700, 179, 658));
        assert_eq!(a.unknown_50[0], b.unknown_50[0], "第一个 dword 相同");
        assert_ne!(a.unknown_50[2], b.unknown_50[2], "第三个 dword 不同");
    }

    // ------------------------------------------------------------------
    // 往返（固定样本，磁盘字节级）
    // ------------------------------------------------------------------

    /// 解析 → 序列化 → **磁盘字节完全相同**。
    ///
    /// 注意这不只是「载荷相同」：`z0::encode` 用 stored 块，所以磁盘字节会变
    /// （原版用真压缩）。所以这条测试比的是「载荷往返」，磁盘字节另行断言
    /// 「能被自己解回来」。真正的磁盘字节相等只对**原样写回**成立 —— 见
    /// `docs/52` §八 8.5 的取舍说明。
    #[test]
    fn fixed_samples_payload_roundtrip_is_lossless() {
        for hex_src in [GA00_DISK_HEX, GA00_SAVE1_DISK_HEX, GA02_DISK_HEX] {
            let disk = hex(hex_src);
            let original_payload = z0::decode(&disk).expect("应当解压成功");
            let save = Save::decode(&disk).expect("应当解析成功");
            assert_eq!(
                save.to_payload(),
                original_payload,
                "载荷往返必须逐字节相同（{} 字节）",
                original_payload.len()
            );
        }
    }

    /// 载荷 → 磁盘 → 载荷：字节完全相同。
    #[test]
    fn fixed_samples_disk_roundtrip_is_lossless() {
        for hex_src in [GA00_DISK_HEX, GA00_SAVE1_DISK_HEX, GA02_DISK_HEX] {
            let save = Save::decode(&hex(hex_src)).unwrap();
            let payload = save.to_payload();

            let written = save.encode();
            assert!(z0::is_z0(&written));

            let reread = Save::decode(&written).expect("自己写出的磁盘字节必须能自己读回");
            assert_eq!(reread, save, "结构往返应当相等");
            assert_eq!(reread.to_payload(), payload, "载荷必须相同");

            // 磁盘字节与原始不同（因为我们不压缩），但**头里的长度/CRC 必须一致**
            let orig = z0::Z0Header::parse(&hex(hex_src)).unwrap();
            let new = z0::Z0Header::parse(&written).unwrap();
            assert_eq!(orig.original_size, new.original_size);
            assert_eq!(orig.crc32, new.crc32, "CRC 覆盖的是载荷，必须相同");
        }
    }

    /// 改一个音量后，磁盘字节里只有该字段变化（载荷层面验证）。
    #[test]
    fn editing_volume_changes_only_that_field() {
        let save = Save::decode(&hex(GA00_DISK_HEX)).unwrap();
        let before = save.to_payload();

        let mut edited = match save {
            Save::Settings(s) => Save::Settings(s),
            Save::Progress(_) => unreachable!(),
        };
        if let Save::Settings(s) = &mut edited {
            s.settings.volume_a = 350;
        }
        let after = edited.to_payload();
        assert_eq!(before.len(), after.len());
        let diffs: Vec<usize> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .collect();
        // 载荷 +0x08 是结构起点，音量 A 在结构 +0x14 → 字段落在载荷 [0x1C, 0x20)。
        // 700 = 0x2BC（BC 02）、350 = 0x15E（5E 01），所以变化的字节是 0x1C 与 0x1D。
        assert!(
            diffs.iter().all(|&i| (0x1C..0x20).contains(&i)),
            "只应改动音量 A 的 4 个字节，实际差异: {diffs:02X?}"
        );
        assert_eq!(diffs, vec![0x1C, 0x1D], "值 700→350 恰好改两个字节");
        assert_eq!(edited.settings().unwrap().volumes(), (350, 179, 658));
    }

    // ------------------------------------------------------------------
    // 魔数分派与错误
    // ------------------------------------------------------------------

    #[test]
    fn dispatches_by_magic() {
        assert!(matches!(
            Save::parse_payload(&payload_of(GA00_DISK_HEX)),
            Ok(Save::Settings(_))
        ));
        assert!(matches!(
            Save::parse_payload(&payload_of(GA02_DISK_HEX)),
            Ok(Save::Progress(_))
        ));
    }

    #[test]
    fn rejects_gas0_without_guessing() {
        // 造一个形状正确的 GAS0：魔数 + 132
        let mut p = b"GAS0".to_vec();
        p.extend_from_slice(&132u32.to_le_bytes());
        p.extend_from_slice(&[0u8; 132]);
        assert!(matches!(
            Save::parse_payload(&p),
            Err(SaveError::LegacyGas0)
        ));
        let msg = SaveError::LegacyGas0.to_string();
        assert!(msg.contains("GAS0"), "错误消息应当说清是 GAS0: {msg}");
        assert!(msg.contains("U6"), "应当指向 docs/52 §七 U6: {msg}");
    }

    #[test]
    fn rejects_unknown_magic_and_empty() {
        assert!(matches!(
            Save::parse_payload(&[]),
            Err(SaveError::EmptyPayload)
        ));
        assert!(matches!(
            Save::parse_payload(b"RIFF"),
            Err(SaveError::UnknownMagic(m)) if &m == b"RIFF"
        ));
        assert!(matches!(
            Save::parse_payload(b"XX"),
            Err(SaveError::EmptyPayload)
        ));
    }

    #[test]
    fn z0_failure_is_surfaced_as_z0() {
        let mut disk = hex(GA00_DISK_HEX);
        disk[6] ^= 0xFF; // 改坏 CRC
        assert!(matches!(Save::decode(&disk), Err(SaveError::Z0(_))));
        // 错误消息应当保留 CRC 字样（区分「压缩流坏了」与「格式不认识」）
        assert!(Save::decode(&disk)
            .unwrap_err()
            .to_string()
            .contains("CRC32"));
    }

    /// 任意截断都**不能产生出与完整文件不同的内容**。
    ///
    /// 不断言「一定 Err」：deflate 的 `BFINAL` 块可能在文件末尾之前就结束
    /// （实测 ga02 截到 286/294 仍能解出完整的 881 字节），此时剩余字节本来就
    /// 不参与解压。真正该守的约束是「截断不会骗出一份**不一样**的存档」。
    #[test]
    fn truncation_never_yields_different_content() {
        let disk = hex(GA02_DISK_HEX);
        let full = Save::decode(&disk).expect("完整文件必须能读");
        for cut in 0..disk.len() {
            match Save::decode(&disk[..cut]) {
                Err(_) => {}
                Ok(s) => assert_eq!(s, full, "cut={cut} 解出了**不同**的存档"),
            }
        }
    }

    // ------------------------------------------------------------------
    // 路径与槽位
    // ------------------------------------------------------------------

    /// 槽号与进度文件名**一一对应**：槽 1 → `ga01.sav`，槽 11 → `ga11.sav`。
    ///
    /// ⚠ 本测试曾断言「槽 1 → `ga00.sav`」并断言 `SLOT_COUNT == 12`，
    /// 那是把**设置档 `ga00.sav`** 误当成进度槽 1。已更正，证据见 `SLOT_COUNT` 与
    /// `save_file_name` 的文档注释。
    #[test]
    fn slot_number_is_one_based() {
        // 槽 1..=11 直接对应 ga01..ga11，不做偏移
        assert_eq!(save_file_name(1), "ga01.sav", "槽 1 → ga01.sav");
        assert_eq!(save_file_name(2), "ga02.sav");
        assert_eq!(save_file_name(11), "ga11.sav", "槽 11 → ga11.sav");

        // 11 个进度槽（0x0041500E 计数器初值 0xB）
        assert_eq!(SLOT_COUNT, 11);
        assert_eq!(
            save_file_name(SLOT_COUNT),
            "ga11.sav",
            "最后一个槽位对应最后一个进度档"
        );

        assert_eq!(SAVE_DIR, "save");
    }

    /// `ga00.sav` 是**设置档**，不是进度槽 —— 它不经过 `save_file_name`。
    ///
    /// 磁盘上 `ga00..ga11` 共 12 个文件 = 1 个设置档 + 11 个进度档。
    /// 这个区分是 `SLOT_COUNT` 从 12 改回 11 的全部理由。
    #[test]
    fn settings_slot_is_not_a_progress_slot() {
        // 进度文件名永远不会产出 ga00.sav
        for slot in 1..=SLOT_COUNT {
            assert_ne!(
                save_file_name(slot),
                "ga00.sav",
                "ga00.sav 是设置档，不应出现在任何进度槽位"
            );
        }
        // 设置档走独立路径（GAS1 头），不在此 crate 的槽位命名内
        assert_eq!(SLOT_COUNT, 11, "1 个设置档 + 11 个进度档 = 磁盘 12 个文件");
    }
}
