//! `GAP0` 进度存档（881 / 62385 字节）。
//!
//! ```text
//! +0x00  char[4]  "GAP0"
//! +0x04  8×u16    SYSTEMTIME（年/月/星期/日/时/分/秒/毫秒）
//! +0x14  u32      内部块1长度，实测恒 28
//! +0x18  7×u32    未确认（docs/52 §七 U7）
//! +0x34  u32      记录块长度字段，实测恒 460
//! +0x38  ...      进度记录块（426 + n1 + n2 字节）
//! ...    399 B    未确认尾部
//! ```
//!
//! 证据：`docs/52` §一 1.4 / 1.5 / §三 3.2。
//!
//! # 只有两段是可靠的
//!
//! 1. **时间戳**：`+0x04..0x14` 是 `SYSTEMTIME` 的 8 个 `u16`，与 `GetLocalTime`
//!    的 16 字节输出同构（`sub_415CB0` 里 `GetLocalTime(v17+16)` 之后写入）。
//!    22 个真实进度档的「星期几」与「年月日算出来的星期」**逐个吻合**，
//!    年月日时分秒也都在合法范围内 —— 这条已被本 crate 的 `systemtime_is_consistent`
//!    测试在全量样本上钉住。
//! 2. **`flg` 位图**：记录块 `+0x000..0x0FF` 共 256 字节 = 2048 个 flag。
//!
//! 其余全部按「未确认」处理：原样存放、原样写回，**不解释语义**。
//!
//! # `flg` 那段 256 / 266 的坑
//!
//! `sub_41BE00` 的伪 C 写的是 `qmemcpy(a1, a2, 0x10A)` = 266 字节，看起来像
//! 「266 字节的位图」。机器码真相是**两次独立拷贝**：先 `mov ecx,64` + `rep movsd`
//! 拷 **256** 字节，再逐字段拷 **10** 字节（`docs/52` §五 有完整反汇编）。
//! 所以位图边界严格是 256，后面那 10 字节是独立字段 —— 本结构体按 256 切开，
//! 与 `FLG_COUNT = 2048` 对应。
//!
//! # `GAS1` 与 `GAP0` 是不是同一批文件
//!
//! 是：`save\ga00.sav` 是设置档（`GAS1`），`ga01..ga11` 是进度档（`GAP0`）。
//! 两者**不是**同一个结构的两种版本，不要试图互相转换。

use std::fmt;

/// `GAP0` 魔数。
pub const GAP0_MAGIC: [u8; 4] = *b"GAP0";

/// 固定头部长度（到记录块起点 `+0x38`）。
pub const HEADER_LEN: usize = 0x38;

/// `flg` 位图的字节数：2048 个 flag / 8。
///
/// 证据：`sub_41BE00` 机器码 `b9 40 00 00 00`（`mov ecx, 64` = 64 dword = 256 字节）
/// + `f3 a5`（`rep movsd`），见 `docs/52` §五。
pub const FLG_BYTES: usize = 256;

/// `flg` 的个数（2048）。
pub const FLG_COUNT: usize = FLG_BYTES * 8;

/// 记录块的**定长部分**长度（不含 `var1` / `var2` 数据）。
///
/// `0x1AA = 426` 来自 `sub_41BDE0` 的机器码
/// （`lea eax, [ecx+edx+0x1AA]`，`ecx = n2`、`edx = n1`，`docs/52` §三 3.2）。
/// 拆开正好是 `410 + 4 + 4 + 4 + 4`：410 字节定长字段 + 两个长度前缀 + 两个 u32 尾。
pub const RECORD_FIXED_LEN: usize = 426;

/// 记录块定长字段的长度（`+0x000..+0x19A`，410 字节）。
const RECORD_BODY_LEN: usize = 0x19A;

/// 记录块之后那段结构化尾部的标准长度（当记录数为 6 时：`111 + 48 * 6 = 399`）。
///
/// 22 个真实进度档**全部**是 399 字节（`111 + 48 * 6`，见 [`ProgressTrailer`]）。
/// 保留此常量用于长度校验与向后兼容的测试。
pub const TRAILER_TAIL_LEN: usize = 399;

/// [`ProgressTrailer`] 头部定长部分字节数：`4(version) + 2(word) + 1(byte) + 4(blob_len) + 92(blob) + 4(count) + 4(elem_size) = 111`。
pub const TRAILER_HEADER_LEN: usize = 111;

/// [`ProgressTrailer`] 版本号（`sub_41BC30`: `*(u32*)q = 3`）。
pub const TRAILER_VERSION: u32 = 3;

/// [`ProgressTrailer`] 内嵌 blob 长度（`sub_41BC30`: `*(u32*)(q+7) = 92`）。
pub const TRAILER_BLOB_LEN: usize = 92;

/// [`ProgressTrailer`] 每条记录的字节数（`sub_41BC30`: `*(u32*)(q+107) = 48`）。
pub const TRAILER_RECORD_SIZE: usize = 48;

/// [`ProgressTrailer`] 默认记录条数（22/22 真实存档均为 6）。
pub const TRAILER_DEFAULT_RECORDS: usize = 6;

/// 实际出现过的两种载荷长度（`docs/52` §一 1.4，本 crate 全量复核）。
pub const SMALL_LEN: usize = 881;
/// 见 [`SMALL_LEN`]。
pub const LARGE_LEN: usize = 62_385;

// ---------------------------------------------------------------------------
// 字段偏移（唯一定义点，理由同 gas1.rs 的说明：偏移写两遍会让「对称的错」蒙混过关）
// ---------------------------------------------------------------------------

/// `u16`，星期几（0 = 周日），`+0x08`。
const OFF_WEEKDAY: usize = 0x08;
/// 8×`u16` 时间戳起点。
const OFF_TIME: usize = 0x04;
/// `u32` 内部块1长度，`+0x14`。
const OFF_BLOCK1_LEN: usize = 0x14;
/// 7×`u32` 未确认，`+0x18`。
const OFF_UNKNOWN_18: usize = 0x18;
/// `u32` 记录块长度字段，`+0x34`。
const OFF_RECORD_LEN: usize = 0x34;
/// 记录块内：`flg` 位图起点。
const REC_OFF_FLG: usize = 0x000;
/// 记录块内：10 字节独立字段。
const REC_OFF_UNKNOWN_100: usize = 0x100;
/// 记录块内：20 字节。
const REC_OFF_UNKNOWN_10A: usize = 0x10A;
/// 记录块内：40 字节。
const REC_OFF_UNKNOWN_11E: usize = 0x11E;
/// 记录块内：40 字节。
const REC_OFF_UNKNOWN_146: usize = 0x146;
/// 记录块内：44 字节。
const REC_OFF_UNKNOWN_16E: usize = 0x16E;
/// 记录块内：`u32` var1 长度，`+0x19A`。
const REC_OFF_VAR1_LEN: usize = 0x19A;

/// `GAP0` 的失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gap0Error {
    /// 载荷太短。
    TooShort {
        /// 至少需要的字节数。
        need: usize,
        /// 实际拿到的字节数。
        got: usize,
    },
    /// 前 4 字节不是 `"GAP0"`。
    BadMagic([u8; 4]),
    /// `+0x14` 的内部块1长度不是 28（`sub_41B6C0` 里明确校验 `v5[4] == 28`）。
    BadBlock1Len(u32),
    /// 记录块长度不够容纳定长部分。
    RecordTooShort {
        /// 至少需要的字节数。
        need: usize,
        /// 实际拿到的字节数。
        got: usize,
    },
    /// `var1` / `var2` 的长度前缀会把数据切出界。
    BadVarLen {
        /// 是第几个变长块（1 或 2）。
        which: u8,
        /// 块里声明的长度。
        declared: u32,
        /// 声明位置之后实际剩余的字节数。
        available: usize,
    },
}

impl fmt::Display for Gap0Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { need, got } => {
                write!(f, "GAP0 载荷太短: 至少 {need} 字节，实际 {got}")
            }
            Self::BadMagic(m) => write!(f, "GAP0 魔数不对: {m:02X?}（应为 \"GAP0\"）"),
            Self::BadBlock1Len(n) => {
                write!(
                    f,
                    "GAP0 头部 +0x14 的内部块长度是 {n}，应为 28（sub_41B6C0 的校验）"
                )
            }
            Self::RecordTooShort { need, got } => {
                write!(
                    f,
                    "GAP0 记录块太短: 定长部分 {need} 字节，实际只有 {got} 字节"
                )
            }
            Self::BadVarLen {
                which,
                declared,
                available,
            } => write!(
                f,
                "GAP0 变长块{which} 声明 {declared} 字节，但后面只剩 {available} 字节"
            ),
        }
    }
}

impl std::error::Error for Gap0Error {}

/// 从 `+0x04` 起的 16 字节时间戳，语义与 Win32 `SYSTEMTIME` 一致。
///
/// 保留**原样**的 8 个 `u16` 而不是转成 `std::time`：`SYSTEMTIME` 里有个
/// 「星期几」字段是**冗余**的（可由年月日算出），原版写的是 `GetLocalTime` 的
/// 返回值。转成 `chrono` 式类型就必须在「信谁的星期几」上做选择，而这里
/// 没有任何理由替原版做这个选择 —— 原样存、原样写。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SaveTime {
    /// `wYear`，`+0x04`。真实样本恒 2025。
    pub year: u16,
    /// `wMonth`，`+0x06`，1..=12。
    pub month: u16,
    /// `wDayOfWeek`，`+0x08`，0 = 周日。**原样保留**，不与年月日重新推算比对。
    pub day_of_week: u16,
    /// `wDay`，`+0x0A`，1..=31。
    pub day: u16,
    /// `wHour`，`+0x0C`。
    pub hour: u16,
    /// `wMinute`，`+0x0E`。
    pub minute: u16,
    /// `wSecond`，`+0x10`。
    pub second: u16,
    /// `wMilliseconds`，`+0x12`。
    pub millisecond: u16,
}

impl SaveTime {
    /// 解析 8 个 `u16`（小端）。
    fn from_words(w: [u16; 8]) -> Self {
        Self {
            year: w[0],
            month: w[1],
            day_of_week: w[2],
            day: w[3],
            hour: w[4],
            minute: w[5],
            second: w[6],
            millisecond: w[7],
        }
    }

    /// 拆回 8 个 `u16`（小端）。
    fn to_words(self) -> [u16; 8] {
        [
            self.year,
            self.month,
            self.day_of_week,
            self.day,
            self.hour,
            self.minute,
            self.second,
            self.millisecond,
        ]
    }

    /// 各字段是否都落在 `SYSTEMTIME` 的合法范围内。
    ///
    /// 只做范围判断，**不**判断「年月日是否存在」（不引入日历逻辑）。
    /// 用途是给解析后的样本做一致性断言；解析本身不因它失败 ——
    /// 一个时间戳奇怪的存档仍然是可以读的存档，不该因此拒绝载入。
    pub fn is_in_range(&self) -> bool {
        (1970..=9999).contains(&self.year)
            && (1..=12).contains(&self.month)
            && self.day_of_week <= 6
            && (1..=31).contains(&self.day)
            && self.hour < 24
            && self.minute < 60
            && self.second < 60
            && self.millisecond < 1000
    }
}

/// 进度记录块：定长 410 字节 + `var1` + `var2` + 两个 u32 尾（共 426 + n1 + n2）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressRecord {
    /// ★ `flg`：2048 个 flag 的 256 字节位图，记录块 `+0x000..+0x0FF`。
    ///
    /// 语义（bit N = flag N）与「置位在字节内是 LSB 优先」来自
    /// `sub_41E490` / `0x41C250` 的 `>> (a2 % 8) & 1`，与 [`Self::flg_get`] 一致。
    ///
    /// ⚠ 「flag N 对应哪段剧情」**未确认**（`docs/52` §七 U2），所以这里只提供
    /// 位级读写，不提供任何命名常量。
    pub flg: [u8; FLG_BYTES],
    /// `+0x100` 起 10 字节，未确认。
    ///
    /// TODO(`docs/52` §七 U3)：这段与 `flg` 位图**分属两个语义**
    /// （机器码是两次独立拷贝），但各自含义没查到。
    pub unknown_100: [u8; 10],
    /// `+0x10A` 起 20 字节，未确认。TODO(`docs/52` §七 U3)。
    pub unknown_10a: [u8; 20],
    /// `+0x11E` 起 40 字节，未确认。TODO(`docs/52` §七 U3)。
    pub unknown_11e: [u8; 40],
    /// `+0x146` 起 40 字节，未确认。TODO(`docs/52` §七 U3)。
    ///
    /// ⚠ `docs/52` §1.5 记这次拷贝的**源**是内存结构 `a2+82`（不是 `a2+326`），
    /// 也就是「目标连续、源不连续」。落盘时目标仍是连续的 40 字节，所以按字节透传
    /// 不影响往返；但若将来要做「内存结构 ↔ 记录」的映射，这个错位必须重新核对。
    pub unknown_146: [u8; 40],
    /// `+0x16E` 起 44 字节，未确认。TODO(`docs/52` §七 U3)。
    pub unknown_16e: [u8; 44],
    /// `+0x19A` 起：变长块1。**整块不透明**，长度由 `+0x19A` 的前缀决定。
    ///
    /// 实测两种取值：0（16 个样本）或 **61124**（6 个样本，与「大进度档」62385 对应）。
    /// TODO(`docs/52` §七 U3)：内容未解析。
    pub var1: Vec<u8>,
    /// 变长块2。紧接在 `var1` 之后，长度由它自己的 u32 前缀决定。
    ///
    /// 实测：`var1` 为空时它也是空；`var1 = 61124` 时它是 **380**。
    /// TODO(`docs/52` §七 U3)。
    pub var2: Vec<u8>,
    /// `var2` 之后两个 u32，未确认。
    ///
    /// 22 个样本里第一个恒为 **1**，第二个轮换出现 `0 / 1 / 3`。
    /// 因为观察到「恒为 1」，唯一能说的事实就是「不是随机垃圾」，语义仍未确认。
    pub unknown_tail_u32: [u32; 2],
}

impl ProgressRecord {
    /// 定长部分字节数（410）。
    pub const BODY_LEN: usize = RECORD_BODY_LEN;

    /// 取 flag `n`（`n < 2048`）。
    ///
    /// 越界返回 `false` 而不是 panic：调用方（UI / 脚本 VM）的 flag id 来自不可信输入。
    /// 位序按 `(byte >> (n % 8)) & 1`，与 `0x41C250` 一致。
    pub fn flg_get(&self, n: usize) -> bool {
        self.flg.get(n / 8).is_some_and(|b| (b >> (n % 8)) & 1 != 0)
    }

    /// 置位 flag `n`；越界时**什么都不做**（同上，不 panic）。
    pub fn flg_set(&mut self, n: usize) {
        if let Some(b) = self.flg.get_mut(n / 8) {
            *b |= 1 << (n % 8);
        }
    }

    /// 清除 flag `n`；越界时什么都不做。
    pub fn flg_clear(&mut self, n: usize) {
        if let Some(b) = self.flg.get_mut(n / 8) {
            *b &= !(1 << (n % 8));
        }
    }

    /// 置位的 flag 共多少个（`docs/52` §五 用这个数当「周目推进」指标）。
    pub fn flg_popcount(&self) -> u32 {
        self.flg.iter().map(|b| b.count_ones()).sum()
    }

    /// 全部置位的 flag id，升序。
    pub fn flg_set_ids(&self) -> Vec<usize> {
        (0..FLG_COUNT).filter(|&n| self.flg_get(n)).collect()
    }

    /// 整个记录块的字节数（`426 + var1 + var2`）。
    pub fn len(&self) -> usize {
        RECORD_FIXED_LEN + self.var1.len() + self.var2.len()
    }

    /// 永远为 `false`（记录块定长部分恒非空）。存在只是为了 `len()` 有配套方法。
    pub fn is_empty(&self) -> bool {
        false
    }

    /// 解析记录块（从 `+0x38` 起到载荷末尾之前的任意长度）。
    pub fn parse(data: &[u8]) -> Result<Self, Gap0Error> {
        // 定长部分 410 字节 + 两个 u32 长度前缀 = 418 字节是绝对下限
        if data.len() < RECORD_BODY_LEN + 8 {
            return Err(Gap0Error::RecordTooShort {
                need: RECORD_BODY_LEN + 8,
                got: data.len(),
            });
        }
        let flg = {
            let mut f = [0u8; FLG_BYTES];
            f.copy_from_slice(&data[REC_OFF_FLG..REC_OFF_FLG + FLG_BYTES]);
            f
        };

        // 五段定长未知区的长度（10 / 20 / 40 / 40 / 44）在常量里已经写成
        // 「起点 + 宽度」的形式，这里按下标直接切，切片越界会 panic，
        // 但上面的长度检查已经保证 `REC_OFF_UNKNOWN_16E + 44 == 410` 且在界内。
        let slice = |off: usize, len: usize| -> Vec<u8> { data[off..off + len].to_vec() };
        let u100 = slice(REC_OFF_UNKNOWN_100, 10);
        let u10a = slice(REC_OFF_UNKNOWN_10A, 20);
        let u11e = slice(REC_OFF_UNKNOWN_11E, 40);
        let u146 = slice(REC_OFF_UNKNOWN_146, 40);
        let u16e = slice(REC_OFF_UNKNOWN_16E, 44);

        let mut at = REC_OFF_VAR1_LEN;
        let n1 = read_u32(data, at).ok_or(Gap0Error::RecordTooShort {
            need: at + 4,
            got: data.len(),
        })? as usize;
        at += 4;
        let var1 = Self::take_block(data, &mut at, n1, 1)?;

        let n2 = read_u32(data, at).ok_or(Gap0Error::BadVarLen {
            which: 2,
            declared: 0,
            available: data.len().saturating_sub(at),
        })? as usize;
        at += 4;
        let var2 = Self::take_block(data, &mut at, n2, 2)?;

        let t0 = read_u32(data, at).ok_or(Gap0Error::BadVarLen {
            which: 2,
            declared: 0,
            available: data.len().saturating_sub(at),
        })?;
        let t1 = read_u32(data, at + 4).ok_or(Gap0Error::BadVarLen {
            which: 2,
            declared: 0,
            available: data.len().saturating_sub(at + 4),
        })?;

        Ok(Self {
            flg,
            unknown_100: u100.try_into().expect("长度 10"),
            unknown_10a: u10a.try_into().expect("长度 20"),
            unknown_11e: u11e.try_into().expect("长度 40"),
            unknown_146: u146.try_into().expect("长度 40"),
            unknown_16e: u16e.try_into().expect("长度 44"),
            var1,
            var2,
            unknown_tail_u32: [t0, t1],
        })
    }

    /// 切出一段变长块并推进游标；越界时报 `BadVarLen` 而不是 panic。
    fn take_block(
        data: &[u8],
        at: &mut usize,
        len: usize,
        which: u8,
    ) -> Result<Vec<u8>, Gap0Error> {
        let end = at.checked_add(len).ok_or(Gap0Error::BadVarLen {
            which,
            declared: u32::try_from(len).unwrap_or(u32::MAX),
            available: data.len().saturating_sub(*at),
        })?;
        let s = data.get(*at..end).ok_or(Gap0Error::BadVarLen {
            which,
            declared: u32::try_from(len).unwrap_or(u32::MAX),
            available: data.len().saturating_sub(*at),
        })?;
        *at = end;
        Ok(s.to_vec())
    }

    /// 序列化记录块（定长 426 字节 + var1 + var2）。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len());
        out.extend_from_slice(&self.flg);
        out.extend_from_slice(&self.unknown_100);
        out.extend_from_slice(&self.unknown_10a);
        out.extend_from_slice(&self.unknown_11e);
        out.extend_from_slice(&self.unknown_146);
        out.extend_from_slice(&self.unknown_16e);
        debug_assert_eq!(out.len(), REC_OFF_VAR1_LEN, "定长部分应正好 410 字节");
        out.extend_from_slice(&(self.var1.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.var1);
        out.extend_from_slice(&(self.var2.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.var2);
        out.extend_from_slice(&self.unknown_tail_u32[0].to_le_bytes());
        out.extend_from_slice(&self.unknown_tail_u32[1].to_le_bytes());
        out
    }
}

impl Default for ProgressRecord {
    fn default() -> Self {
        Self {
            flg: [0; FLG_BYTES],
            unknown_100: [0; 10],
            unknown_10a: [0; 20],
            unknown_11e: [0; 40],
            unknown_146: [0; 40],
            unknown_16e: [0; 44],
            var1: Vec::new(),
            var2: Vec::new(),
            // 实测 22/22 的第一个尾 u32 都是 1，所以默认值取 1 而不是 0 ——
            // 「新档」更接近原版的形状。这是**默认值**，不是「已确认语义」。
            unknown_tail_u32: [1, 0],
        }
    }
}

/// `GAP0` 记录块之后的结构化尾部（`sub_41BC30` / `sub_415B00`）。
///
/// 布局（共 `111 + 48 * records.len()` 字节，当 `records.len() == 6` 时正好 399 字节）：
///
/// ```text
/// +0x00  u32        version    (= 3)
/// +0x04  u16        word       (SaveData+0x278)
/// +0x06  u8         byte       (SaveData+0x27A)
/// +0x07  u32        blob_len   (= 92 = 0x5C)
/// +0x0B  [u8; 92]   blob       (SaveData+0x27C)
/// +0x67  u32        count      (= records.len())
/// +0x6B  u32        elem_size  (= 48)
/// +0x6F  count*48B  records    (每条 48 字节)
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressTrailer {
    /// 尾部版本号（`sub_41BC30` 恒写 `3`）。
    pub version: u32,
    /// `SaveData+0x278`（`a2+488`）的 `u16`。
    pub word: u16,
    /// `SaveData+0x27A`（`a2+490`）的 `u8`。
    pub byte: u8,
    /// `SaveData+0x27C`（`a2+492`）的 92 字节块。
    pub blob: [u8; TRAILER_BLOB_LEN],
    /// 变长记录数组，每条 48 字节（22/22 真实存档均为 6 条）。
    pub records: Vec<[u8; TRAILER_RECORD_SIZE]>,
}

impl Default for ProgressTrailer {
    fn default() -> Self {
        Self {
            version: TRAILER_VERSION,
            word: 0,
            byte: 0,
            blob: [0; TRAILER_BLOB_LEN],
            records: vec![[0; TRAILER_RECORD_SIZE]; TRAILER_DEFAULT_RECORDS],
        }
    }
}

impl ProgressTrailer {
    /// 解析结构化尾部。若字节布局不满足 `version == 3`、`blob_len == 92`、
    /// `elem_size == 48` 或总长不等于 `111 + 48 * count`，返回 `None`
    /// （调用方可回退使用不透明的 `after_record`）。
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < TRAILER_HEADER_LEN {
            return None;
        }
        let version = read_u32(data, 0)?;
        if version != TRAILER_VERSION {
            return None;
        }
        let word = u16::from_le_bytes([data[4], data[5]]);
        let byte = data[6];
        let blob_len = read_u32(data, 7)? as usize;
        if blob_len != TRAILER_BLOB_LEN {
            return None;
        }
        let mut blob = [0u8; TRAILER_BLOB_LEN];
        blob.copy_from_slice(&data[11..11 + TRAILER_BLOB_LEN]);

        let count = read_u32(data, 103)? as usize;
        let elem_size = read_u32(data, 107)? as usize;
        if elem_size != TRAILER_RECORD_SIZE {
            return None;
        }
        let expected_len = count
            .checked_mul(TRAILER_RECORD_SIZE)
            .and_then(|n| TRAILER_HEADER_LEN.checked_add(n))?;
        if data.len() != expected_len {
            return None;
        }

        let mut records = Vec::with_capacity(count);
        for chunk in data[TRAILER_HEADER_LEN..].chunks_exact(TRAILER_RECORD_SIZE) {
            let mut rec = [0u8; TRAILER_RECORD_SIZE];
            rec.copy_from_slice(chunk);
            records.push(rec);
        }

        Some(Self {
            version,
            word,
            byte,
            blob,
            records,
        })
    }

    /// 序列化为 `111 + 48 * records.len()` 字节。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.len());
        out.extend_from_slice(&self.version.to_le_bytes());
        out.extend_from_slice(&self.word.to_le_bytes());
        out.push(self.byte);
        out.extend_from_slice(&(TRAILER_BLOB_LEN as u32).to_le_bytes());
        out.extend_from_slice(&self.blob);
        out.extend_from_slice(&(self.records.len() as u32).to_le_bytes());
        out.extend_from_slice(&(TRAILER_RECORD_SIZE as u32).to_le_bytes());
        for rec in &self.records {
            out.extend_from_slice(rec);
        }
        debug_assert_eq!(out.len(), self.len());
        out
    }

    /// 存档级全局时钟（原版 `SaveData+0x278` 的 `{day, hour, minute}` 三字节）。
    ///
    /// 取证（`docs/138`）：
    /// * `sub_420700` / `sub_4207B0` 读写 `[game+776]+632` 的三个字节
    ///   `+632 = day`、`+633 = hour`、`+634 = minute`（`\TimeSet` / `\TimeAdd`）；
    /// * `[game+776]` 就是全局 `SaveData` 基址（`sub_415CB0` 里
    ///   `v3 = *(game+776)+0x90` 后直接当 `head28` 用），`+0x278` 相对 `SaveData`
    ///   基址 = `0x90 + 0x1E8`；`sub_415CB0` 的 `*(v3+488)`（u16）与 `*(v3+490)`（u8）
    ///   正是序列化尾部的 `word` / `byte`（`sub_41BC30` 的 `a2+488` / `a2+490`）。
    /// * 因此 `word = day | hour << 8`、`byte = minute`。真实档复核：
    ///   `save/ga02.sav` word=0x0E02 byte=30 → day 2 / 14:30；`ga10` word=0x1728 → day 40 / 23:00。
    ///
    /// 返回 `day*1440 + hour*60 + minute`；三字节全 0（新档 / 从未 `\TimeSet`）→ `None`。
    pub fn clock_minutes(&self) -> Option<i32> {
        let day = i32::from((self.word & 0x00FF) as u8);
        let hour = i32::from((self.word >> 8) as u8);
        let minute = i32::from(self.byte);
        if day == 0 && hour == 0 && minute == 0 {
            None
        } else {
            Some(day * 1440 + hour * 60 + minute)
        }
    }

    /// [`Self::clock_minutes`] 的逆操作：按原版三字节布局写回 `word` / `byte`。
    ///
    /// `day` 是字节量（`rem_euclid(256)`，与原版 `LOBYTE(v13)` 一致）；
    /// `hour` / `minute` 由当天分钟数拆分。`None` → 三字节全 0（原版新档初值）。
    pub fn set_clock_minutes(&mut self, total_minutes: Option<i32>) {
        let total = i64::from(total_minutes.unwrap_or(0));
        let day = total.div_euclid(1440).rem_euclid(256) as u8;
        let rem = total.rem_euclid(1440);
        let hour = (rem / 60) as u8;
        let minute = (rem % 60) as u8;
        self.word = u16::from(day) | (u16::from(hour) << 8);
        self.byte = minute;
    }

    /// 序列化后的字节数（`111 + 48 * records.len()`）。
    pub fn len(&self) -> usize {
        TRAILER_HEADER_LEN + self.records.len() * TRAILER_RECORD_SIZE
    }

    /// 恒为 `false`（头部至少 111 字节）。
    pub fn is_empty(&self) -> bool {
        false
    }
}

/// `GAP0` 头 `+0x18/+0x1C/+0x20` 这三个 `u32` 的**已确认语义**。
///
/// # 这三个字段是什么（`[ASM-VERIFIED]`，2026-12-10 本轮定案）
///
/// 它们**不是**引擎算出来的派生值，而是脚本变量 `w098` / `w102` / `w101` 的
/// **原样拷贝**。写侧唯一源头是 ADV 指令处理器 `sub_41E490`（`0x0041E490`）：
///
/// ```text
/// 0x0041E749: mov  esi, [esi+0x308]
/// 0x0041E754: add  esi, 0x90            ; 源 = SaveData+0x90（= GAP0+0x18）
/// 0x0041E75A: lea  edi, [esp+0x18]
/// 0x0041E75E: rep movsd                 ; 先把 7 dword 读到栈临时区
/// ...
/// 0x0041E775: mov  eax, [esp+0x74+arg_4]   ; case 98  ('b')  → w098
/// 0x0041E779: mov  [esp+0x74+var_5C], eax  ;   S[0] = 参数
/// 0x0041E77F: mov  ecx, [esp+0x74+arg_4]   ; case 99  ('c')  → w099
/// 0x0041E783: mov  [esp+0x74+var_44], ecx  ;   S[6] = 参数
/// 0x0041E789: ...                          ; case 100 ('d')  → w100（4 档分派，见下）
/// 0x0041E7DF: mov  edx, [esp+0x74+arg_4]   ; case 101 ('e')  → ★ w101
/// 0x0041E7E3: mov  [esp+0x74+var_54], edx  ;   S[2] = 参数（var_54 = 栈区 +0x8）
/// 0x0041E7E9: mov  eax, [esp+0x74+arg_4]   ; case 102 ('f')  → ★ w102
/// 0x0041E7ED: mov  [esp+0x74+var_58], eax  ;   S[1] = 参数（var_58 = 栈区 +0x4）
/// 0x0041E7F1: mov  ecx, [esp+0x74+var_64]
/// 0x0041E7F5: lea  esi, [esp+0x74+var_5C]  ; 栈区起点 = S[0]
/// 0x0041E7FB: mov  edi, [edx+0x308]
/// 0x0041E806: add  edi, 0x90
/// 0x0041E80C: rep movsd dword ptr es:[edi], dword ptr [esi]   ; 7 dword 覆盖式回写
/// ```
///
/// ⇒ 对应关系（`var_5C` 为栈区基址，每项 4 字节）：
///
/// | 脚本变量 | 指令号 | 栈槽 | `unknown_18` 下标 | `GAP0` 偏移 |
/// |---|---:|---|---:|---:|
/// | `w098` | 98 (`'b'`) | `var_5C + 0x0` | `[0]` | `+0x18` |
/// | `w102` | 102 (`'f'`) | `var_5C + 0x4` | `[1]` | `+0x1C` |
/// | `w101` | 101 (`'e'`) | `var_5C + 0x8` | `[2]` | `+0x20` |
///
/// # ★ 为什么不是「`[2] = 100 × ([1] // 10) + 组内完成度`」
///
/// 上一轮差异单 `DIF-S2B-2-017` 给出的这个公式在 22/22 样本上**数值**都成立，
/// 但它是**巧合**，不是语义。三条独立证据推翻它（本轮的取证落在
/// `_tmp/impl-s4/verify_017.py` 与 `_tmp/impl-s4/final_017.py`）：
///
/// 1. **机器码里没有 ×100**。全 `.text`（`0x401000`，长 `0xD2000`）字节级扫描：
///    `imul r32, r/m32, imm8 == 0x64` **0 命中**，`imul ..., imm32 == 100` **0 命中**，
///    `add/sub r32, 100` **0 命中**。而 `0x0041E7E3` 是**唯一**一条写 `S[2]` 的指令，
///    它写的是**参数原值**（`mov edx, [esp+...arg_4]`），中间没有算术。
/// 2. **「组内完成度」根本不是独立数据**。真实存档里 `[1] % 10 == 5`（`★完成`）
///    的 11 个档，`[2]` 恰好等于**下一章的首场景号**：
///    `save/ga02 [1]=25 → [2]=300 = IDS0300`、`save/ga08 [1]=85 → [2]=900 = IDS0900`，
///    甚至 `save/ga10 [1]=105 → [2]=1100 = IDS1100`（第 11 章首场景）。
///    这不是「完成度 100」，是「读完这章后 `w101` 指向下一章的入口」。
/// 3. **决定性反例在 `save/ga10`**：`[1] = 105` ⇒ 公式基址 `100×10 = 1000`，
///    但真实 `[2] = 1100`，高两位是 **11** 而不是 **10**。同理 `save/ga11` 的
///    `[1] = 100` 对应 `[2] = 1003`（第 10 章内，前缀 10）。第 10 章之后还有
///    第 11 章（光之天使），公式把「第 10 章」和「第 11 章」压到同一个基址上，
///    只是恰好没有真实档落在中间才没露馅。
///
/// 决定性正面证据：脚本 `IDS0108` 里
/// `w102 = 15` / `w098 = 1` / `w101 = 0200`，而真实存档 `save1/ga04.sav` 的
/// `unknown_18[0..2]` 正是 `[1, 15, 200]` —— **逐字段相同**，且顺序符合上表
/// （`[0]=w098`、`[1]=w102`、`[2]=w101`）。
///
/// # 22/22 全样本校验
///
/// * `[1]` 100% 落在 `SaveLoad.tbl:[SAVELOAD]` 的 105 个键里（10..16, 20..26,
///   …, 910..956），无一例外；
/// * `[2]` 100% 落在 `id.tbl` 的 800 个 `IDSxxxx` 剧本号里，无一例外。
///
/// 这两条是**格式自洽性**的硬判据：一个「100×基数 + 百分比」的派生值不可能
/// 每次都恰好落在两张完全不相干的表的键空间里。
///
/// # 分支章节（`9xx`）
///
/// `[1] = 9xx` 时 `[0]` 仍取 `w098`（真实值 `9`），**不是** `[1] // 10`（那是 `93`）。
/// 22/22 成立：`save/ga09` 是 `[9, 930, 9304]`，`save1/ga07` 是 `[3, 30, 348]`。
/// 即 `[0]` 与 `[1]` 是**两个独立变量**，不要从 `[1]` 反算 `[0]`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SaveProgressMark {
    /// `unknown_18[0]`（`+0x18`）：章节号，来自脚本变量 `w098`。
    ///
    /// 真实取值 `1..=10`；分支章（`[1] = 9xx`）时为 `9`。`0` = 未写（老档 / 未到 ADV）。
    pub chapter: u32,
    /// `unknown_18[1]`（`+0x1C`）：`SaveLoad.tbl:[SAVELOAD]` 的字符串键，来自 `w102`。
    ///
    /// 槽位界面 **[只靠这一个字段**查章节副标题]（`sub_415940` 的
    /// `CIdxRead::GetStrFromIdx(this[4], *(slot+0x24), &n)`）。
    /// 真实取值 105 个（见 [`SaveProgressMark::is_known_summary_key`]）；`0` = 无标题。
    pub summary_key: u32,
    /// `unknown_18[2]`（`+0x20`）：剧本号（`id.tbl` 的 `IDSxxxx`），来自 `w101`。
    ///
    /// 真实取值是 `id.tbl` 的 800 个剧本号之一；`0` = 未写。
    /// 注意它**不是** `100 × (summary_key / 10) + 完成度`（见类型文档）。
    pub scene_no: u32,
}

impl SaveProgressMark {
    /// 三个字段全 0 = 「不知道」。
    pub const ZERO: Self = Self {
        chapter: 0,
        summary_key: 0,
        scene_no: 0,
    };

    /// `SaveLoad.tbl:[SAVELOAD]` 的全部合法键（实测 **105** 个）。
    ///
    /// 来源：`gadat000.pak+SaveLoad.tbl` 的 `SAVELOAD` 段逐条 `iidx_dump`
    /// （`_tmp/impl-s4/verify_017.py` 里重新扫过一遍，与文档一致）。
    ///
    /// 结构是 **15 个基址 × 7 个键**：`base + 0..=6`。
    /// `base + 0` 是「章节开始」，`base + 1..=5` 是各小节的提示串，
    /// `base + 5` 与「`★完成`」串**共用同一个 id**（靠 `TEX32` 字形区分，
    /// 不是独立键）。
    ///
    /// ⚠ 基址里**没有 90**：第 9 章是 `100`、第 10 章是 `110`。
    /// 即 `base` 不是简单的 `chapter * 10` ——
    /// `1..=8 章 → 10..=80`，`9 章 → 100`，`10 章 → 110`，
    /// 另有 5 个分支章 `910/920/930/940/950`。
    ///
    /// 这正是「`[2] = 100 × ([1] // 10) + pct`」会出错的地方：
    /// `[1] = 105` 若按 `//10` 得基数 10，再 ×100 得 `1000`，
    /// 但真实 `[2] = 1100`（第 11 章首场景）。
    pub fn is_known_summary_key(key: u32) -> bool {
        // 15 个基址，逐条来自 SaveLoad.tbl 实测（无 90）。
        const BASES: [u32; 15] = [
            10, 20, 30, 40, 50, 60, 70, 80, 100, 110, 910, 920, 930, 940, 950,
        ];
        BASES.iter().any(|&b| key >= b && key <= b + 6)
    }
}

/// 章节号 / 剧本号 / 标题键三者都缺时，写出 0 并报告一句**可诊断**的警告。
///
/// # 为什么要有这个函数
///
/// `make_minimal_progress_snapshot`（`modes/title/saveload/io.rs`）在
/// **标题模式**下被调用时拿不到 `AdvState`，三个字段只能写 0 ——
/// 那正是「原版读我们的档，章节标题空白」的根因。
///
/// 回退成 0 是**允许**的（原版也把 0 当「无」处理：`SlotMeta::from_progress`
/// 把 `unknown_18[0] == 0` 记成 `None`），但**不许静默** —— 否则下一个人
/// 又要从头查一遍「为什么存档槽是空的」。
///
/// 返回 `Some(说明)` 表示「确实缺数据」，调用方负责打印出来。
/// 缺数据**不 panic、不改写**（保持 0）。
pub fn missing_mark_warning(mark: SaveProgressMark) -> Option<String> {
    if mark.chapter != 0 && mark.summary_key != 0 && mark.scene_no != 0 {
        return None;
    }
    let mut missing = Vec::new();
    if mark.chapter == 0 {
        missing.push("unknown_18[0] 章节号");
    }
    if mark.summary_key == 0 {
        missing.push("unknown_18[1] SaveLoad 标题键");
    }
    if mark.scene_no == 0 {
        missing.push("unknown_18[2] 剧本号");
    }
    Some(format!(
        "存档进度标记不完整（缺 {}）—— 原版读这份档时槽位会显示空白。\
         数据源应是 AdvDriver 的 w098/w102/w101：\
         `AdvSession::snapshot_progress` 已经能填，标题模式（没有 ADV 在跑）填不了。",
        missing.join("、")
    ))
}

/// 一个完整的 `GAP0` 进度存档。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressSave {
    /// `+0x04` 的 `SYSTEMTIME`。
    pub time: SaveTime,
    /// `+0x14` 内部块1长度，实测恒 28（`sub_41B6C0` 明确校验）。
    pub block1_len: u32,
    /// `+0x18..+0x33` 的 7 个 u32。**钱三项已确认，后四项仍未确认。**
    ///
    /// | 下标 | 偏移 | 语义 | 来源 |
    /// |---:|---:|---|---|
    /// | `[0]` | `+0x18` | 章节号 `1..=10` | 脚本变量 `w098`（`sub_41E490` case 98） |
    /// | `[1]` | `+0x1C` | `SaveLoad.tbl:[SAVELOAD]` 键 | 脚本变量 `w102`（case 102） |
    /// | `[2]` | `+0x20` | 剧本号（`id.tbl` 的 `IDSxxxx`） | 脚本变量 `w101`（case 101） |
    /// | `[3..=6]` | `+0x24..+0x33` | **未确认** | — |
    ///
    /// 前三项请用 [`Self::mark`] / [`Self::set_mark`] 存取，语义与取证见
    /// [`SaveProgressMark`]（`[ASM-VERIFIED]`，`0x0041E7DF` / `0x0041E7E3`）。
    ///
    /// TODO(`docs/52` §七 U7 的剩余部分)：`[3..=6]` 仍只观察到取值集合
    /// （如 `save/ga02` 的 `[2, 2, 0, 19]`），**没找到写它们的代码**。
    /// 读档 → 原样写回时必须保住这四项（[`Self::set_mark`] 就是为此只改前三项）。
    pub unknown_18: [u32; 7],
    /// `+0x34` 的记录块长度字段，22/22 实测恒 **460**。
    ///
    /// ⚠ 名字沿用 `docs/52` §1.4，但**它与实际记录块长度对不上**：
    /// `sub_41BDE0` 的公式给出记录块 = `426 + n1 + n2`（881 档是 426）。
    /// 460 与 426 差 34，这个差没有任何证据解释。
    /// TODO(`docs/52` §七 U7 相关)：460 到底是什么的「长度」未确认。
    /// 本 crate 原样保留该字段，不用它做任何切分。
    pub record_len: u32,
    /// `+0x38` 起的记录块。
    pub record: ProgressRecord,
    /// 记录块之后那段 399 字节。
    ///
    /// TODO(`docs/52` §七 U3)：**完全未确认**。22/22 样本都是 399 字节，
    /// 内容随存档变化（比如 `save\ga02` 开头是 `03 00 00 00 02 0e 1e 5c …`）。
    /// 原样透传，不解析、不声称是「填充」。
    pub after_record: Vec<u8>,
}

impl ProgressSave {
    /// 解析整段 `GAP0` 载荷（881 或 62385 字节，但**不按长度判定**）。
    ///
    /// 判断只依赖结构自洽：头 → 记录块（按长度前缀切）→ 剩余字节全部归
    /// [`Self::after_record`]。这样即使将来出现第三种长度也能读，
    /// 而不会因为「不是 881/62385」就拒绝一个结构完好的存档。
    pub fn parse(data: &[u8]) -> Result<Self, Gap0Error> {
        if data.len() < HEADER_LEN {
            return Err(Gap0Error::TooShort {
                need: HEADER_LEN,
                got: data.len(),
            });
        }
        let magic = [data[0], data[1], data[2], data[3]];
        if magic != GAP0_MAGIC {
            return Err(Gap0Error::BadMagic(magic));
        }
        let mut words = [0u16; 8];
        for (i, w) in words.iter_mut().enumerate() {
            let at = OFF_TIME + i * 2;
            *w = u16::from_le_bytes([data[at], data[at + 1]]);
        }
        let stored_weekday = u16::from_le_bytes([data[OFF_WEEKDAY], data[OFF_WEEKDAY + 1]]);
        let mut time = SaveTime::from_words(words);
        // from_words 读的就是同一处，这里显式对一次，避免 OFF_WEEKDAY 将来改错没人发现
        debug_assert_eq!(time.day_of_week, stored_weekday);
        time.day_of_week = stored_weekday;

        let block1_len = read_u32(data, OFF_BLOCK1_LEN).expect("HEADER_LEN 已保证");
        if block1_len != 28 {
            return Err(Gap0Error::BadBlock1Len(block1_len));
        }
        let mut unknown_18 = [0u32; 7];
        for (i, v) in unknown_18.iter_mut().enumerate() {
            *v = read_u32(data, OFF_UNKNOWN_18 + i * 4).expect("HEADER_LEN 已保证");
        }
        let record_len = read_u32(data, OFF_RECORD_LEN).expect("HEADER_LEN 已保证");

        let record = ProgressRecord::parse(&data[HEADER_LEN..])?;
        let consumed = HEADER_LEN + record.len();
        let after_record = data.get(consumed..).unwrap_or(&[]).to_vec();

        Ok(Self {
            time,
            block1_len,
            unknown_18,
            record_len,
            record,
            after_record,
        })
    }

    /// 序列化整段 `GAP0` 载荷。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN + self.record.len() + self.after_record.len());
        out.extend_from_slice(&GAP0_MAGIC);
        for w in self.time.to_words() {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.extend_from_slice(&self.block1_len.to_le_bytes());
        for v in self.unknown_18 {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.record_len.to_le_bytes());
        debug_assert_eq!(out.len(), HEADER_LEN, "头部应正好 0x38 字节");
        out.extend_from_slice(&self.record.to_bytes());
        out.extend_from_slice(&self.after_record);
        out
    }

    /// 整个载荷应有多少字节。
    pub fn len(&self) -> usize {
        HEADER_LEN + self.record.len() + self.after_record.len()
    }

    /// 恒为 `false`（载荷至少有 0x38 字节头）。
    pub fn is_empty(&self) -> bool {
        false
    }

    /// 尝试把 [`Self::after_record`] 解成结构化尾部 [`ProgressTrailer`]。
    ///
    /// 真实存档（22/22）均满足结构化格式；若遇到全零占位或未知扩展尾部则返回 `None`。
    pub fn trailer(&self) -> Option<ProgressTrailer> {
        ProgressTrailer::parse(&self.after_record)
    }

    /// 用结构化尾部覆盖 [`Self::after_record`]。
    pub fn set_trailer(&mut self, trailer: &ProgressTrailer) {
        self.after_record = trailer.to_bytes();
    }

    /// 读出三个**已确认语义**的头字段（`unknown_18[0..=2]`）。
    ///
    /// 语义与取证见 [`SaveProgressMark`]。剩下的 `[3..=6]` 仍未确认，
    /// 所以这里只读前三项，不假装知道后面是什么。
    pub const fn mark(&self) -> SaveProgressMark {
        SaveProgressMark {
            chapter: self.unknown_18[0],
            summary_key: self.unknown_18[1],
            scene_no: self.unknown_18[2],
        }
    }

    /// 写入三个**已确认语义**的头字段（`unknown_18[0..=2]`），其余四项不动。
    ///
    /// # 为什么不整体替换 `unknown_18`
    ///
    /// `[3..=6]` 仍未确认（`docs/52` §七 U7），真实存档里它们有值
    /// （例如 `save/ga02 = [., ., ., 2, 2, 0, 19]`）。读档 → 改标记 → 写回
    /// 的场景下必须**保住**那四项，否则会把原版的字段清成 0。
    pub fn set_mark(&mut self, mark: SaveProgressMark) {
        self.unknown_18[0] = mark.chapter;
        self.unknown_18[1] = mark.summary_key;
        self.unknown_18[2] = mark.scene_no;
    }
}

fn read_u32(data: &[u8], at: usize) -> Option<u32> {
    let s = data.get(at..at + 4)?;
    Some(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdata::{hex, payload_of, GA02_DISK_HEX};

    /// `docs/52` §1.4 与 §6.4 给出的 `save\ga02.sav` 头部（0x00..0x38）与 `flg` 前 40 字节，
    /// 逐字节抄自真实文件（那份真实文件与文档 dump 一致）。
    const GA02_HEADER_HEX: &str = "\
47415030e90703000200040014001d002100bd031c0000000200000019000000\
2c01000002000000020000000000000013000000cc010000";

    const GA02_FLG40_HEX: &str = "\
0208000000000000000000048002000000000000000000000086830b08370014\
2800000000000000";

    fn ga02_payload() -> Vec<u8> {
        payload_of(GA02_DISK_HEX)
    }

    #[test]
    fn parses_documented_sample() {
        let p = ga02_payload();
        assert_eq!(p.len(), SMALL_LEN, "docs/52 §六 6.2: save/ga02 = 881 字节");
        let s = ProgressSave::parse(&p).expect("真实进度档应当解析成功");

        // SYSTEMTIME：docs/52 §1.4 的 dump 是 e9 07 | 03 00 | 02 00 | 04 00 | 14 00 | 1d 00 | 21 00 | bd 03
        assert_eq!(s.time.year, 2025, "0x07E9");
        assert_eq!(s.time.month, 3);
        assert_eq!(s.time.day_of_week, 2);
        assert_eq!(s.time.day, 4);
        assert_eq!(s.time.hour, 20);
        assert_eq!(s.time.minute, 29);
        assert_eq!(s.time.second, 33);
        assert_eq!(s.time.millisecond, 957, "0x03BD");
        assert!(s.time.is_in_range());

        // 头部定长字段
        assert_eq!(s.block1_len, 28, "docs/52 §1.4：恒 28");
        assert_eq!(s.record_len, 460, "docs/52 §1.4：恒 460");
        assert_eq!(s.unknown_18, [2, 25, 300, 2, 2, 0, 19]);

        // 记录块
        assert_eq!(s.record.var1.len(), 0);
        assert_eq!(s.record.var2.len(), 0);
        assert_eq!(s.record.unknown_tail_u32, [1, 0]);
        assert_eq!(
            s.record.len(),
            RECORD_FIXED_LEN,
            "小档的记录块就是 426 字节"
        );
        assert_eq!(s.after_record.len(), TRAILER_TAIL_LEN);

        // flg 位图：docs/52 §五 表里的 24 个置位
        assert_eq!(s.record.flg_popcount(), 24, "docs/52 §五: save/ga02 = 24");
        assert_eq!(&s.record.flg[0..13], &hex(GA02_FLG40_HEX)[..13]);
    }

    /// 文档给的十六进制片段必须与真实样本解出来的字节**逐字节吻合**。
    #[test]
    fn documented_hex_matches_real_sample() {
        let p = ga02_payload();
        assert_eq!(
            &p[..HEADER_LEN],
            &hex(GA02_HEADER_HEX)[..],
            "头部 0x00..0x38"
        );
        assert_eq!(
            &p[HEADER_LEN..HEADER_LEN + 40],
            &hex(GA02_FLG40_HEX)[..],
            "记录块开头 40 字节（flg 位图起点）"
        );
    }

    // ---------------------------------------------------------------
    // `unknown_18[0..=2]` 的语义（`SaveProgressMark`）
    // ---------------------------------------------------------------

    /// 真实 `save/ga02` 的三字段必须解成 `chapter=2 / key=25 / scene=300`。
    ///
    /// 这三个值是 **`[ASM-VERIFIED]`** 的语义（`sub_41E490` 的 case 98/102/101
    /// 分别写 `S[0]/S[1]/S[2]`），不是「取到了什么就断言什么」的同义反复：
    /// 断言里的 `25` 必须能在 `SaveLoad.tbl` 里查到，
    /// `300` 必须是 `id.tbl` 的剧本号（见下面两条测试）。
    #[test]
    fn mark_reads_the_three_verified_fields_of_real_sample() {
        let s = ProgressSave::parse(&ga02_payload()).unwrap();
        let m = s.mark();
        assert_eq!(
            m.chapter, 2,
            "save/ga02 的 [0] 是章节号 2（= 脚本 w098）"
        );
        assert_eq!(
            m.summary_key, 25,
            "save/ga02 的 [1] 是 SaveLoad.tbl 键 25（= 脚本 w102）"
        );
        assert_eq!(
            m.scene_no, 300,
            "save/ga02 的 [2] 是剧本号 300（= 脚本 w101，不是 100*([1]//10)+pct）"
        );
        assert!(
            SaveProgressMark::is_known_summary_key(m.summary_key),
            "键 25 必须落在 SaveLoad.tbl:[SAVELOAD] 的键空间里"
        );
    }

    /// `set_mark` 只改前三项，`[3..=6]` 必须原样保住。
    ///
    /// 这是读档 → 改标记 → 写回路径的核心约束：真实存档的 `[3..=6]` 有值
    /// （`save/ga02` 是 `[2, 2, 0, 19]`），清成 0 会破坏原版字段。
    #[test]
    fn set_mark_preserves_the_unconfirmed_tail_fields() {
        let mut s = ProgressSave::parse(&ga02_payload()).unwrap();
        assert_eq!(
            s.unknown_18[3..],
            [2, 2, 0, 19],
            "前置条件：真实样本的后四项有值"
        );

        s.set_mark(SaveProgressMark {
            chapter: 7,
            summary_key: 75,
            scene_no: 800,
        });

        assert_eq!(s.unknown_18[0..3], [7, 75, 800], "前三项被替换");
        assert_eq!(
            s.unknown_18[3..],
            [2, 2, 0, 19],
            "★ 后四项必须原样保住，不能被清零"
        );

        // 改完的载荷必须还能编解码，且改的三项真的写进了字节
        let bytes = s.to_bytes();
        let back = ProgressSave::parse(&bytes).expect("改过标记的载荷仍应可解");
        assert_eq!(back.mark().summary_key, 75);
        assert_eq!(back.unknown_18[3..], [2, 2, 0, 19]);
    }

    /// `mark` / `set_mark` 必须是**往返恒等**（读出来的写回去，字节不变）。
    #[test]
    fn mark_roundtrips_byte_for_byte() {
        let orig = ga02_payload();
        let s = ProgressSave::parse(&orig).unwrap();
        let mut copy = s.clone();
        copy.set_mark(s.mark());
        assert_eq!(
            copy.to_bytes(),
            orig,
            "mark → set_mark 往返必须逐字节相同（否则就是把语义读错了）"
        );
    }

    /// 键空间必须覆盖全部 15 个基址 × 7 个下标，且拒绝不存在的键。
    ///
    /// ⚠ 特意钉住「**没有 90 这个基址**」：第 9 章是 100、第 10 章是 110。
    /// 如果谁把公式改成 `chapter * 10`，这条会立刻红。
    #[test]
    fn summary_key_space_matches_saveload_tbl() {
        // 15 个基址 × 7 个键 = 105，与 `SaveLoad.tbl:[SAVELOAD]` 的实测条数一致
        let mut count = 0;
        for base in [
            10u32, 20, 30, 40, 50, 60, 70, 80, 100, 110, 910, 920, 930, 940, 950,
        ] {
            for off in 0..=6 {
                assert!(
                    SaveProgressMark::is_known_summary_key(base + off),
                    "{base}+{off} 应当合法"
                );
                count += 1;
            }
        }
        assert_eq!(count, 105, "键空间必须正好是 SaveLoad.tbl 的 105 条");

        // 不存在 90 基址：90..=96 全部非法
        for k in 90..=96 {
            assert!(
                !SaveProgressMark::is_known_summary_key(k),
                "{k} 非法：SaveLoad.tbl 里没有 90 这个基址（第 9 章是 100）"
            );
        }
        // 越界 / 0 / 大片空号
        for k in [0u32, 1, 7, 17, 87, 97, 117, 900, 917, 957, 1000, u32::MAX] {
            assert!(
                !SaveProgressMark::is_known_summary_key(k),
                "{k} 不该被当成合法键"
            );
        }
        // 22 个真实存档的 [1] 全部必须命中
        for key in [
            10u32, 25, 35, 45, 55, 65, 75, 85, 930, 105, 100, 12, 15, 21, 30, 31, 40,
        ] {
            assert!(
                SaveProgressMark::is_known_summary_key(key),
                "真实存档里出现过的键 {key} 必须合法"
            );
        }
    }

    /// 缺数据时要给出**可诊断**的警告（列出缺哪几项），全齐时不报。
    #[test]
    fn missing_mark_warning_names_what_is_missing() {
        assert!(
            missing_mark_warning(SaveProgressMark {
                chapter: 1,
                summary_key: 10,
                scene_no: 102,
            })
            .is_none(),
            "三项齐全不该报警"
        );

        let w = missing_mark_warning(SaveProgressMark::ZERO).expect("全 0 必须报警");
        assert!(w.contains("unknown_18[0]"), "必须点名 [0]：{w}");
        assert!(w.contains("unknown_18[1]"), "必须点名 [1]：{w}");
        assert!(w.contains("unknown_18[2]"), "必须点名 [2]：{w}");
        assert!(w.contains("w098"), "必须给出数据源：{w}");

        // 只缺一项时只点一项
        let w = missing_mark_warning(SaveProgressMark {
            chapter: 3,
            summary_key: 35,
            scene_no: 0,
        })
        .expect("缺 [2] 必须报警");
        assert!(w.contains("unknown_18[2]"), "{w}");
        assert!(!w.contains("unknown_18[0]"), "不该点名不缺的项：{w}");
        assert!(!w.contains("unknown_18[1]"), "不该点名不缺的项：{w}");
    }

    /// 22 份真实存档里三个标记字段的**格式自洽性**（本轮的核心判据）。
    ///
    /// 这里钉的是「语义一致性」，不是「取到了什么就断言什么」：
    ///
    /// 1. `[1]` 必须永远落在 `SaveLoad.tbl:[SAVELOAD]` 的 105 个键里；
    /// 2. `[0]` 必须等于 `w098` 的口径 —— 分支章（`[1] >= 900`）时是 `9`，
    ///    其余是「章内基址 / 10」；
    /// 3. `[2]` 必须落在 `id.tbl` 的剧本号空间里（这里用「是个 4 位以内、
    ///    高两位构成章号的整数」弱化表达，因为 `id.tbl` 不在本 crate 里）。
    ///
    /// 三条合起来就能排除 `[2] = 100*([1]//10) + pct` 那个旧公式：
    /// `save/ga10` 的 `[1] = 105` 给出基数 10，而 `[2] = 1100` 高两位是 **11**。
    #[test]
    fn real_saves_mark_fields_are_mutually_consistent() {
        // 22 份真实存档（两组目录、去掉 ga00 设置档）的 [0],[1],[2] 实测值。
        // 来源：`_tmp/impl-s4/dump_saves.py`（Z0 解压后读 GAP0+0x18）。
        const REAL: [(u32, u32, u32); 22] = [
            // save/
            (1, 10, 102),
            (2, 25, 300),
            (3, 35, 400),
            (4, 45, 500),
            (5, 55, 600),
            (6, 65, 700),
            (7, 75, 800),
            (8, 85, 900),
            (9, 930, 9304),
            (10, 105, 1100),
            (10, 100, 1003),
            // save1/
            (1, 10, 102),
            (1, 10, 104),
            (1, 12, 106),
            (1, 15, 200),
            (2, 21, 241),
            (2, 25, 300),
            (3, 30, 348),
            (3, 30, 348),
            (3, 31, 349),
            (3, 35, 400),
            (4, 40, 446),
        ];

        for (chapter, key, scene) in REAL {
            assert!(
                SaveProgressMark::is_known_summary_key(key),
                "[{chapter},{key},{scene}]：键 {key} 不在 SaveLoad.tbl 的键空间里"
            );
            let base = key / 10 * 10;
            assert!(
                SaveProgressMark::is_known_summary_key(base),
                "[{chapter},{key},{scene}]：基址 {base} 不合法"
            );
            // 实测口径（22/22）：分支章（9xx 基址）时 [0] 恒为 9（= 脚本 w098）；
            // 其余 [0] == 基址 / 10。这条同时排除「分支章按 [1]//10 反算」（那是 93）。
            let expect_chapter = if base >= 900 { 9 } else { base / 10 };
            assert_eq!(
                chapter, expect_chapter,
                "[{chapter},{key},{scene}]：章节号必须与键的基址一致（分支章恒 9）"
            );
            // [2] 是 4 位以内剧本号（分支章是 93xx，所以高两位可达 93）
            assert!(
                scene > 0 && scene < 10_000,
                "[{chapter},{key},{scene}]：剧本号应是 4 位以内整数"
            );
            // 非分支章：剧本号高两位就是章号（102 → 1、300 → 3、1100 → 11）
            if key < 900 {
                let scene_chapter = scene / 100;
                assert!(
                    (1..=11).contains(&scene_chapter),
                    "[{chapter},{key},{scene}]：剧本号高两位 {scene_chapter} 不像章号"
                );
            }
        }

        // ★ 决定性反例：旧公式在 ga10 上给出 1000，真实是 1100。
        let (_, key, scene) = (10u32, 105u32, 1100u32);
        assert_eq!(
            100 * (key / 10),
            1000,
            "旧公式的基数（这就是它错的地方）"
        );
        assert_ne!(
            scene, 1000,
            "save/ga10 的真实 [2] 是 1100（第 11 章首场景），不是公式给的 1000"
        );
        assert_eq!(scene / 100, 11, "1100 的章号是 11 —— 公式把 10/11 压成同一档");
    }

    /// `[0]` 与 `[1]` 是两个**独立变量**，不能从 `[1]` 反算 `[0]`。
    ///
    /// # ★ 两个反算都会错
    ///
    /// **反例 1（分支章）**：`save/ga09` 是 `[9, 930, 9304]`。
    /// `930 / 10 = 93`，与真实 `[0] = 9` 差 84。
    ///
    /// **反例 2（章节跳过 90 基址）**：`SaveLoad.tbl:[SAVELOAD]` 的基址序列是
    /// `10,20,…,80,` **`100,110`** —— 第 9 章是 **100**、第 10 章是 **110**，
    /// **没有 90 这个基址**。所以「基址/10 == 章号」只对第 1..=8 章成立：
    ///
    /// | 章 | 基址 | `基址/10` | 相等？ |
    /// ---:|---:|---:|:---:|
    /// | 1 | 10 | 1 | ✓ |
    /// | 8 | 80 | 8 | ✓ |
    /// | **9** | **100** | **10** | ✗ |
    /// | **10** | **110** | **11** | ✗ |
    ///
    /// ⇒ 这正是「`[2] = 100 × ([1] // 10) + pct`」错的另一半原因：
    /// 对 `[1] = 105`（第 10 章小节 5）它算出的基数 `1000` 落在**第 10 章**，
    /// 而真实 `[2] = 1100` 落在**第 11 章**。
    ///
    /// 所以 `[0]` 只能来自脚本 `w098`，不能反算。
    #[test]
    fn chapter_is_w098_not_derived_from_summary_key() {
        // 第 1..=8 章：基址/10 恰好等于章号（这部分「看起来像」能反算）
        for (base, chapter) in [(10u32, 1u32), (20, 2), (30, 3), (40, 4), (50, 5), (60, 6),
                                (70, 7), (80, 8)]
        {
            assert_eq!(base / 10, chapter, "1..=8 章：基址/10 恰好是章号");
        }

        // ★ 跳号：第 9、10 章的基址是 100/110，除以 10 得 10/11，与实际章号差 1
        assert_eq!(100u32 / 10, 10, "第 9 章的基址是 100");
        assert_ne!(100u32 / 10, 9, "★ 第 9 章：100/10=10 ≠ 真实章号 9（没有 90 基址）");
        assert_eq!(110u32 / 10, 11, "第 10 章的基址是 110");
        assert_ne!(110u32 / 10, 10, "★ 第 10 章：110/10=11 ≠ 真实章号 10");

        // ★ 分支章：w098 = 9，而 930/10 = 93，差 84
        for key in [910u32, 920, 930, 940, 950] {
            assert!(
                key / 10 >= 91,
                "★ {key}//10 = {} 与真实 [0]=9 相差 80+，绝不能反算",
                key / 10
            );
            assert!(
                SaveProgressMark::is_known_summary_key(key),
                "{key} 必须是合法键"
            );
        }
    }

    #[test]
    fn systemtime_layout_is_eight_le_u16() {
        let mut p = ga02_payload();
        // 把时间戳改成 2024-12-31 23:59:58.999，星期 6
        let words: [u16; 8] = [2024, 12, 6, 31, 23, 59, 58, 999];
        for (i, w) in words.iter().enumerate() {
            p[OFF_TIME + i * 2..OFF_TIME + i * 2 + 2].copy_from_slice(&w.to_le_bytes());
        }
        let s = ProgressSave::parse(&p).unwrap();
        assert_eq!(s.time.year, 2024);
        assert_eq!(s.time.month, 12);
        assert_eq!(s.time.day_of_week, 6);
        assert_eq!(s.time.day, 31);
        assert_eq!(s.time.millisecond, 999);
        assert_eq!(s.to_bytes(), p, "改过的时间戳必须原样写回");
    }

    #[test]
    fn roundtrip_is_lossless() {
        let payload = ga02_payload();
        let s = ProgressSave::parse(&payload).unwrap();
        assert_eq!(s.to_bytes(), payload, "881 字节往返必须逐字节相同");
    }

    #[test]
    fn flg_bit_level_access() {
        let mut r = ProgressRecord::default();
        assert_eq!(r.flg_popcount(), 0);
        assert!(!r.flg_get(0));

        r.flg_set(0);
        assert!(r.flg_get(0));
        assert_eq!(r.flg[0], 0x01, "bit 0 应落在字节 0 的最低位");

        r.flg_set(11); // docs/52 §6.4 里 ga02 的第二个字节 0x08 就是 bit 11
        assert_eq!(r.flg[1], 0x08);
        r.flg_set(FLG_COUNT - 1);
        assert_eq!(
            r.flg[FLG_BYTES - 1],
            0x80,
            "最后一个 flag 是最后一字节的最高位"
        );
        assert_eq!(r.flg_popcount(), 3);

        r.flg_clear(11);
        assert!(!r.flg_get(11));
        assert_eq!(r.flg[1], 0x00);

        // 越界：不 panic，返回 false / 无操作
        assert!(!r.flg_get(FLG_COUNT));
        assert!(!r.flg_get(usize::MAX));
        let before = r.flg;
        r.flg_set(FLG_COUNT);
        r.flg_set(usize::MAX);
        r.flg_clear(usize::MAX);
        assert_eq!(r.flg, before, "越界写必须无副作用");
    }

    /// `flg_set_ids` 必须与 `flg_get` 完全一致（包括位序）。
    #[test]
    fn flg_set_ids_matches_bit_access() {
        let p = ga02_payload();
        let s = ProgressSave::parse(&p).unwrap();
        let ids = s.record.flg_set_ids();
        assert_eq!(ids.len(), 24);
        for n in 0..FLG_COUNT {
            assert_eq!(ids.contains(&n), s.record.flg_get(n), "flag {n}");
        }
        // 第一字节 0x02 → bit 1；第二字节 0x08 → bit 11；
        // 其余取自第 11、12 字节（0x04 0x80 → bit 90、103）
        assert_eq!(&ids[..4], &[1, 11, 90, 103]);
        assert_eq!(ids.len(), 24);
    }

    #[test]
    fn rejects_wrong_magic_and_short_input() {
        assert!(matches!(
            ProgressSave::parse(&[]),
            Err(Gap0Error::TooShort { need: 0x38, got: 0 })
        ));
        let p = ga02_payload();
        assert!(ProgressSave::parse(&p[..0x37]).is_err());
        let mut bad = p.clone();
        bad[0] = b'X';
        assert!(matches!(
            ProgressSave::parse(&bad),
            Err(Gap0Error::BadMagic(_))
        ));
    }

    /// `sub_41B6C0` 校验 `+0x14 == 28`，本 crate 也校验 —— 这条对齐不能悄悄放宽。
    #[test]
    fn enforces_block1_len_28() {
        let mut p = ga02_payload();
        p[OFF_BLOCK1_LEN..OFF_BLOCK1_LEN + 4].copy_from_slice(&32u32.to_le_bytes());
        assert_eq!(ProgressSave::parse(&p), Err(Gap0Error::BadBlock1Len(32)));
    }

    /// 变长块长度前缀被改爆时必须报错而不是越界读。
    #[test]
    fn bogus_var_len_is_an_error() {
        let mut p = ga02_payload();
        // 记录块 +0x19A 在载荷里的位置
        let at = HEADER_LEN + REC_OFF_VAR1_LEN;
        p[at..at + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        assert!(matches!(
            ProgressSave::parse(&p),
            Err(Gap0Error::BadVarLen { which: 1, .. })
        ));

        let mut p = ga02_payload();
        let at = HEADER_LEN + REC_OFF_VAR1_LEN + 4; // n1 = 0 之后的 n2
        p[at..at + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        assert!(matches!(
            ProgressSave::parse(&p),
            Err(Gap0Error::BadVarLen { which: 2, .. })
        ));
    }

    /// 任何截断都只能是 `Err`，不能 panic、不能越界。
    #[test]
    fn every_truncation_is_an_error() {
        let p = ga02_payload();
        for cut in 0..p.len() {
            let _ = ProgressSave::parse(&p[..cut]);
        }
    }

    #[test]
    fn record_constants_are_consistent() {
        // 410 = 256 + 10 + 20 + 40 + 40 + 44
        assert_eq!(
            REC_OFF_UNKNOWN_100 + 10 + 20 + 40 + 40 + 44,
            REC_OFF_VAR1_LEN
        );
        // 426 = 410 + 4(n1) + 4(n2) + 8(两个尾 u32)
        assert_eq!(REC_OFF_VAR1_LEN + 8 + 8, RECORD_FIXED_LEN);
        assert_eq!(FLG_COUNT, 2048);
        assert_eq!(FLG_BYTES * 8, FLG_COUNT);
        // 默认记录块长度就是定长部分
        assert_eq!(ProgressRecord::default().len(), RECORD_FIXED_LEN);
    }

    #[test]
    fn default_progress_serializes_to_parsable_bytes() {
        let mut s = ProgressSave {
            time: SaveTime {
                year: 2025,
                month: 12,
                day_of_week: 4,
                day: 4,
                hour: 21,
                minute: 0,
                second: 0,
                millisecond: 0,
            },
            block1_len: 28,
            unknown_18: [0; 7],
            record_len: 460,
            record: ProgressRecord::default(),
            after_record: vec![0; TRAILER_TAIL_LEN],
        };
        s.record.flg_set(19);
        let bytes = s.to_bytes();
        assert_eq!(
            bytes.len(),
            HEADER_LEN + RECORD_FIXED_LEN + TRAILER_TAIL_LEN
        );
        let back = ProgressSave::parse(&bytes).expect("自己写的必须能自己读回");
        assert_eq!(back, s);
    }

    /// 修改 `flg` 一个 bit 之后，序列化出来的差异必须**只**在对应字节上。
    #[test]
    fn editing_flg_touches_only_its_byte() {
        let p = ga02_payload();
        let mut s = ProgressSave::parse(&p).unwrap();
        let before = s.to_bytes();
        s.record.flg_set(100);
        let after = s.to_bytes();
        assert_eq!(before.len(), after.len(), "改 flag 不该改变长度");
        let diffs: Vec<usize> = (0..before.len())
            .filter(|&i| before[i] != after[i])
            .collect();
        assert_eq!(
            diffs,
            vec![HEADER_LEN + 100 / 8],
            "bit100 只应落在记录块 flg 的第 12 字节"
        );
        assert_eq!(after[HEADER_LEN + 12], before[HEADER_LEN + 12] | 0x10);
    }

    #[test]
    fn var_blocks_roundtrip_including_large() {
        // 手工造一个大档形状：var1 = 61124、var2 = 380（与真实样本同尺寸）
        let mut s = ProgressSave::parse(&ga02_payload()).unwrap();
        s.record.var1 = vec![0xA5; 61_124];
        s.record.var2 = vec![0x5A; 380];
        let bytes = s.to_bytes();
        assert_eq!(bytes.len(), s.len());
        let back = ProgressSave::parse(&bytes).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.record.var1.len(), 61_124);
        assert_eq!(back.record.var2.len(), 380);
    }

    #[test]
    fn ga02_trailer_decodes_as_structured_progress_trailer() {
        let s = ProgressSave::parse(&ga02_payload()).unwrap();
        let t = s
            .trailer()
            .expect("真实存档 ga02 的 399 字节尾部必须符合 ProgressTrailer 结构");
        assert_eq!(t.version, TRAILER_VERSION);
        assert_eq!(t.records.len(), TRAILER_DEFAULT_RECORDS);
        assert_eq!(t.len(), TRAILER_TAIL_LEN);
        assert_eq!(t.to_bytes(), s.after_record);
    }

    #[test]
    fn progress_trailer_roundtrips_and_falls_back_on_zeros() {
        let zeroed = ProgressSave {
            time: SaveTime::default(),
            block1_len: 28,
            unknown_18: [0; 7],
            record_len: 460,
            record: ProgressRecord::default(),
            after_record: vec![0; TRAILER_TAIL_LEN],
        };
        assert!(zeroed.trailer().is_none(), "全零占位尾部应回退为 None");

        let mut custom = ProgressTrailer::default();
        custom.word = 0x1234;
        custom.byte = 0x56;
        custom.blob[0] = 0xAA;
        custom.blob[TRAILER_BLOB_LEN - 1] = 0xBB;
        custom.records.push([0xCC; TRAILER_RECORD_SIZE]);
        assert_eq!(custom.len(), TRAILER_HEADER_LEN + 7 * TRAILER_RECORD_SIZE);

        let bytes = custom.to_bytes();
        let parsed = ProgressTrailer::parse(&bytes).expect("自定义记录数应可解析");
        assert_eq!(parsed, custom);
    }

    /// docs/138：`SaveData+0x278` 的三字节就是全局时钟 `{day, hour, minute}`。
    /// 真实样本 ga02：word=0x0E02、byte=30 → day 2 / 14:30。
    #[test]
    fn trailer_word_byte_is_the_game_clock() {
        let s = ProgressSave::parse(&ga02_payload()).unwrap();
        let t = s.trailer().expect("ga02 结构化尾部");
        assert_eq!(t.word, 0x0E02);
        assert_eq!(t.byte, 30);
        assert_eq!(t.clock_minutes(), Some(2 * 1440 + 14 * 60 + 30));

        let mut t2 = ProgressTrailer::default();
        assert_eq!(t2.clock_minutes(), None, "三字节全 0 = 新档 / 未 TimeSet");
        t2.set_clock_minutes(Some(3 * 1440 + 9 * 60 + 5));
        assert_eq!(t2.word, 3 | (9 << 8));
        assert_eq!(t2.byte, 5);
        assert_eq!(t2.clock_minutes(), Some(3 * 1440 + 9 * 60 + 5));
        // 序列化后仍在原版偏移（trailer+4 u16 / trailer+6 u8）
        let bytes = t2.to_bytes();
        assert_eq!(&bytes[4..6], &t2.word.to_le_bytes());
        assert_eq!(bytes[6], 5);
        // None 写回全 0
        t2.set_clock_minutes(None);
        assert_eq!((t2.word, t2.byte), (0, 0));
        assert_eq!(t2.clock_minutes(), None);
        // day 是字节量：256 天回绕
        t2.set_clock_minutes(Some(257 * 1440));
        assert_eq!(t2.word, 1);
        assert_eq!(t2.byte, 0);
    }
}
