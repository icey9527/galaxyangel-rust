//! 读档续播状态：`GAP0` 记录块里的两段变长块 `var1` / `var2`（`docs/114`）。
//!
//! # 逆向结论（`GA_chs_window.exe`）
//!
//! | 块 | 写入（存盘） | 读回（读档） | 内容 |
//! |---|---|---|---|
//! | `var1` | `sub_42ABD0` `0x42ABD0` → `CMem::Alloc(0xEEC4)` = **61124 B** | `sub_42A670` 按场景对象字段逐段还原 | **ADV 场景对象运行时快照**（17×516 文本页 / 声音通道 / 0xC9AC=51628 B 的 history 区 …），不是紧凑的 backlog 列表 |
//! | `var2` | `sub_41D340` `0x41D340` → 380 B 头 + `count×268` B 回跳帧 | `sub_41C920` `0x41C920` | **脚本解释器续播状态**：当前 `.scn` 名、字节 PC、BGM/SE 等 + 回跳栈（`<` 调用帧：文件名 260B + 字节 PC） |
//!
//! # 什么时候用 `var2`
//!
//! `sub_42B730`（ADV 构造）`0x42B730`：
//!
//! ```text
//! if ( a2+12 /* 是读档 */ && SaveData.record+444 /* var2 指针非空 */ )
//!     sub_41C920(...)   → 用 var2 的 filename + pc 精确续播
//! else
//!     sub_41C250(...)   → w101 → id.tbl[ID_%04d] → 文件名 + SCE_OFFSET[CODE] → 场景起点
//! ```
//!
//! 22 份真实样本里只有 6 份带 `var2`（都是 62385 B 的「大档」），且这 6 份的
//! `var2.filename` 与 `w101 → id.tbl` 推出来的文件名**并不总是同一个**
//! （`save/ga01`：w101=102 → `0120.scn`，而 var2 写的是 `0130.scn`）；
//! `var2.pc` 指向该 `.scn` 里的实际续播位置（如 `0130.scn@2473` = `\Speaker(099)`）。
//!
//! 所以「`w101` 定文件 + 从场景头起播」只对 **不带 var2 的小档**成立。
//!
//! # var2 头的布局（380 B，小端；`sub_41C920` L22811-22835 的 `v65[]`）
//!
//! `v65[22]` = 字节 88；文件名占 260 B（到 348 = 0x15C）。之后 **每个字段都是
//! dword 下标**：`v65[88]` = 352 = 0x160 是字节 PC（`this[442]` = `this+0x6E8`）。
//!
//! ```text
//! +0x000  u16        BGM 槽 index（`this+470`，`*((_WORD*)this + 470)`）
//! +0x002  u8[84]     7×12 B SE 槽状态（`this+204` dword 下标 = 字节 816）
//! +0x058  char[260]  当前 `.scn` 文件名（`this+1500`，NUL 结尾 / NUL 填充）→ 到 0x15C
//! +0x15C  u32        保留（文件名槽后的空 dword 87）
//! +0x160  u32        字节 PC（`v65[88]` → `this[442]` = `this+0x6E8` = `this+1768`）
//! +0x164  u32        `this[706]` = `this+2824`（`v65[89]`）
//! +0x168  u32        `this[711]` = `this+2844`：`@1(`=1 / `@0(`=0 的对话块类型标志
//! +0x16C  u8         `this+904`：当前说话人编号（`sub_41C920` 用它查 ADV_SYS `"%03d"` 取人名）
//! +0x170  u32        `this[705]` = `this+2820`：解释器状态（3 = 页已交出、等玩家点击）
//! +0x174  u32        `this[704]` = `this+2816`：回跳帧数 `count`
//! +0x178  u32        `this[225]` = `this+900`（BGM 音量档；`sub_4034E0(this[225],0,0)`）
//! +0x17C  count×268  [`ResumeFrame`]
//! ```
//!
//! ⚠ `docs/114` §4 的表把 0x160 起的几个字段写成了 0x15C 起（少了一个 dword，
//! 把文件名后那个空 dword 87 当成了 PC）；`ResumeState::pc()` 从第一版起就按
//! **352（0x160）** 读，与 `v65[88]` 一致。见 `docs/116` §1。
//!
//! # 读档后第一屏 = `var1` 的页区（不是 PC 之后的下一块）
//!
//! `sub_41C920` 只还原 PC / 文件名 / BGM / 说话人编号等解释器状态；屏幕上的
//! **当前页文本**由 `sub_42A670` 从 `var1` 的 17×516 页区还原（`this+852 ←
//! var1+508`，L32486）。所以原版读档后的第一屏是**存盘时屏幕上那一页**
//! （`var1+508` 的非空页）；字节 PC 指向 `@@)` 之后的下一条命令，是**玩家点
//! 下一句时**才继续执行的位置。见 [`SavedSceneSnapshot`] 与 `docs/116`。
//!
//! # `var1+9496` 是 Backlog 环形缓冲（`0xC9AC` = 51628 B，`docs/120`）
//!
//! 两端都整块搬：`sub_42ABD0` `qmemcpy(v3 + 2374, this + 9900, 0xC9AC)`（2374×4
//! = 9496），`sub_42A670` `qmemcpy(this + 9900, v8 + 9496, 0xC9AC)`。它**不是**
//! 紧凑的「文本数组」，而是 ADV 场景对象的 100 槽环形 Backlog 原样落地：
//!
//! ```text
//! +0x0000  u8          wrapped（回绕过置 1；`this+0x26AC`）
//! +0x0001  u8[3]       对齐 / 未用（真实档 0）
//! +0x0004  u32         write（下一条写入槽号 0..100；`this+0x26B0`）
//! +0x0008  u32         read（存盘时阅读游标；`this+0x26B4`，开卷时 `sub_425BA0` 重算）
//! +0x000C  u32         未识别（真实档 0）
//! +0x0010  [516; 100]  槽 i 正文：[u8; 512] NUL 结尾的 GBK 文本（`\c(0)…`
//!                      / 说话人名 `\c(4)…\c(0)`）+ [u8; 4] 溢出余量（不清零）
//! +0xC99C  u8[13]      100 位「大字体」属性（`sub_4264A0` @ `this+0xF048`）；
//!                      ★ 与槽 99 的 +512..+516 溢出余量**重叠**，并多出 9 B
//! +0xC9A9  u8[3]       对齐 / 未用（真实档是未初始化垃圾，如 `ad 41 00`）
//! ```
//!
//! 槽 = 512 B 文本 + 4 B 余量 = 516 B（`sub_424F40` 的 `shl idx,7; add idx,idx`）。
//! 空槽（`"\c(0) "` 之类只剩空白的，或全 0 的页尾分隔槽）是原版的分页记号，
//! **是有效历史内容**（Backlog 打开时按顺序渲染 17 行，空槽只占行号）。

/// var2 固定头长度。
pub const RESUME_HEADER_LEN: usize = 380;
/// 每个回跳帧的落盘长度（内存里是 540 B，只存前 268 B）。
pub const RESUME_FRAME_LEN: usize = 268;
/// 文件名在头里的偏移。
pub const RESUME_FILENAME_OFFSET: usize = 88;
/// 文件名槽长度（含 NUL）。
pub const RESUME_FILENAME_LEN: usize = 260;
/// 字节 PC 在头里的偏移。
pub const RESUME_PC_OFFSET: usize = 352;
/// 回跳帧数在头里的偏移。
pub const RESUME_COUNT_OFFSET: usize = 372;
/// `var1` 快照的固定长度（`sub_42ABD0` 的 `CMem::Alloc(0xEEC4)`）。
pub const VAR1_SNAPSHOT_LEN: usize = 61_124;

/// `var1+0x508`：17×516 的文本页区（`sub_42A670` L32486 的 `this+852 ← v8+508`）。
pub const VAR1_PAGES_OFFSET: usize = 508;
/// 单条页记录的长度：4 B 标志 + 512 B（`516*depth + this + 3052` 的页区记录）。
pub const VAR1_PAGE_RECORD_LEN: usize = 516;
/// 页记录条数（`sub_41D00` 的 `v2 = 17`；`sub_41EF70` 清 17 槽）。
pub const VAR1_PAGE_COUNT: usize = 17;
/// 单页正文容量（字节，页记录内偏移 +4）。
pub const VAR1_PAGE_TEXT_LEN: usize = 512;
/// `var1+9284`：`this+61772` = `\gCut(n)` 的档位（`adv+0xF14C`，`docs/120` 更正：
/// 旧文档叫它「当前页号」，实际是 `sub_429930` 写的 `[this+0xf14c]`；样本恒 1）。
pub const VAR1_GCUT_MODE_OFFSET: usize = 9284;
/// `var1+9292`：小头像 MINIFACE 号（`sub_426E40(*(v8+9292))`，L32455）。
pub const VAR1_MINIFACE_OFFSET: usize = 9292;
/// `var1+9296`：背景 BG 号（`this+536 ← *(v8+9296)`，L32463；`sub_424010/424070` 用它切背景）。
pub const VAR1_BG_OFFSET: usize = 9296;
/// `var1+9312/9316/9320`：立绘三槽（`this+548/552/556`，L32466-32468）。
pub const VAR1_PORTRAIT_SLOTS_OFFSET: usize = 9312;
/// `var1+9288`：`this+9677`（`adv+0x25CD`，文本已填槽的锁存位）。
pub const VAR1_TEXT_LATCH_OFFSET: usize = 9288;
/// `var1+9289`：`this+9678`（`adv+0x25CE`，当前「大字体」开关；下一条普通对白槽
/// 的字体位取它，`sub_424F40` L28611）。
pub const VAR1_CURRENT_LARGE_OFFSET: usize = 9289;
/// `var1+9496`：Backlog 环形缓冲整块（`0xC9AC` = 51628 B；`docs/120`）。
pub const VAR1_HISTORY_OFFSET: usize = 9496;
/// Backlog 区长度（`sub_42A670` L32540 的 `0xC9AC`）。
pub const VAR1_HISTORY_LEN: usize = 0xC9AC;
/// Backlog 环槽数（`sub_4264A0` 的 `cmp ecx, 0x64` / `sub_425BA0` 的 `% 100`）。
pub const VAR1_HISTORY_SLOTS: usize = 100;
/// 单槽步进：`129 dword = 516 B`（`sub_424F40` `shl edi,7; add edi,edx` ×4）。
pub const VAR1_HISTORY_SLOT_LEN: usize = 516;
/// 单槽文本缓冲：`rep stosd` 清 `0x80` dword = 512 B（其后 4 B 是溢出余量）。
pub const VAR1_HISTORY_TEXT_LEN: usize = 512;
/// 槽数组在 history 区里的偏移（`this+9916` − `this+9900`）。
pub const VAR1_HISTORY_SLOTS_OFFSET: usize = 16;
/// 每槽 1 bit 的「大字体」属性在 history 区里的偏移（`this+61512` − `this+9900`）。
///
/// 注意它落在槽 99 的 +512..+516 溢出余量里（阴影 4 B）并向后延伸 9 B；原版
/// 结构就是这样重叠的（`sub_4264A0` 的 `[eax+esi+0xf048]`），读的时候按 13 B 扫。
pub const VAR1_HISTORY_BITS_OFFSET: usize = 51612;
/// 每槽字体位的字节数（`ceil(100 / 8)`）。
pub const VAR1_HISTORY_BITS_LEN: usize = 13;
/// var2 头里说话人编号（`this+904`）的偏移。
pub const RESUME_SPEAKER_OFFSET: usize = 0x16C;
/// var2 头里对话块类型标志（`this+2844`，`@1(`=1 / `@0(`=0）的偏移。
pub const RESUME_DIALOGUE_FLAG_OFFSET: usize = 0x168;
/// var2 头里解释器状态（`this+2820`）的偏移。
pub const RESUME_VM_STATE_OFFSET: usize = 0x170;
/// `var2` 头里 7 个 SE 槽的起始偏移（`&v65[1]`；`this+816`，`docs/122`）。
pub const RESUME_SE_SLOTS_OFFSET: usize = 0x004;
/// SE 槽个数（`sub_41C920` 的循环计数器 `v45 = 7`）。
pub const RESUME_SE_SLOT_COUNT: usize = 7;
/// 单个 SE 槽的字节数（`v32 += 6` 个 u16；`sub_41D340` 的 `0x54` = 7×12）。
pub const RESUME_SE_SLOT_LEN: usize = 12;

/// `var2+4` 起 7×12 B 的 SE 槽（`this+816`；`docs/122`）。
///
/// | 偏移 | 类型 | 字段 | 原版写入者（`sub_41FD10` 机器码） |
/// |---|---|---|---|
/// | `+0` | u16 | [`SeSlot::id`]：ADV_SE 表索引 | `*(WORD*)(this + 4*(3n+201)) = *(WORD*)(this+11848)`（`\Se` 的 arg4） |
/// | `+2` | u8 | [`SeSlot::volume`]：音量档位 0..=5 | `*(BYTE*)(base+818) = *(BYTE*)(this+11840)`（`\Se` 的 arg2） |
/// | `+3` | u8 | [`SeSlot::pad`]：对齐/未用（运行时不写，真实档恒 0） | — |
/// | `+4` | u32 | [`SeSlot::looping`]：循环标志（`== 1` 时 `PlayWave(.., 1, 0)`） | `*(DWORD*)(base+820) = *(DWORD*)(this+11844)`（`\Se` 的 arg3） |
/// | `+8` | u32 | [`SeSlot::active`]：槽占用标志（`\Se` 恒写 1，`\SeStateChg` 清 0） | `*(DWORD*)(base+824) = 1` |
///
/// `sub_41C920` 读档重播的门卫（`0x41D149`–`0x41D170`）要求 **四项全非 0**：
/// `id != 0 && looping != 0 && volume != 0 && active != 0`。见 [`SeSlot::replays_on_load`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeSlot {
    /// `+0`：音效号（`ADV_SE` 表索引；0 = 空槽）。
    pub id: u16,
    /// `+2`：音量档位（0..=5；>5 在 `sub_41FB00` 里夹到 5）。
    pub volume: u8,
    /// `+3`：对齐/未用。
    pub pad: u8,
    /// `+4`：循环标志（`\Se` 的 arg3，`== 1` 时 `PlayWave(..., 1, 0)`）。
    pub looping: u32,
    /// `+8`：槽占用标志（`\Se` 写 1，`\SeStateChg` 清 0）。
    pub active: u32,
}

impl SeSlot {
    /// 从 12 B 原始字节解一个槽（小端）。
    pub fn parse(raw: &[u8; RESUME_SE_SLOT_LEN]) -> Self {
        Self {
            id: u16::from_le_bytes([raw[0], raw[1]]),
            volume: raw[2],
            pad: raw[3],
            looping: u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]),
            active: u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]),
        }
    }

    /// 序列化成 12 B。
    pub fn to_bytes(&self) -> [u8; RESUME_SE_SLOT_LEN] {
        let mut out = [0u8; RESUME_SE_SLOT_LEN];
        out[0..2].copy_from_slice(&self.id.to_le_bytes());
        out[2] = self.volume;
        out[3] = self.pad;
        out[4..8].copy_from_slice(&self.looping.to_le_bytes());
        out[8..12].copy_from_slice(&self.active.to_le_bytes());
        out
    }

    /// 原版读档（`sub_41C920` `0x41D149`–`0x41D170`）是否重播这个槽。
    ///
    /// 四个 `test ... ; je skip`：`id`(u16) / `looping`(+4) / `volume`(u8 +2) /
    /// `active`(+8) **全部非 0** 才 `OpenWave → SetVolume → PlayWave`。
    /// 因此「只打了 `\SeStateChg` 的清了占用位」或「一次性播放（looping=0）」
    /// 的槽在读档时**不会**重播 —— 6 份真实大档的槽都过不了这道门。
    pub const fn replays_on_load(&self) -> bool {
        self.id != 0 && self.looping != 0 && self.volume != 0 && self.active != 0
    }
}

/// `var1+9496` 起 51628 B 的 Backlog 环形缓冲（`docs/120`）。
///
/// 槽位语义与 `AdvScene` 的 Backlog 一一对应（本 crate 只交原始字节，不解码）：
///
/// | 本结构 | 原版 | 说明 |
/// |---|---|---|
/// | [`SavedHistory::wrapped`] | `this+9900` | 环回绕过 |
/// | [`SavedHistory::write`] | `this+9904` | 下一条写入槽号（也等于「已写条数」，回绕后模 100） |
/// | [`SavedHistory::read`] | `this+9908` | Backlog 阅读游标（`sub_425BA0` 开卷时按 write 重算） |
/// | [`SavedHistory::slots`] | `this+9916` 起 100×516 | 槽正文（GBK 字节，NUL 截止） |
/// | [`SavedHistory::large_bits`] | `this+61512` 起 13 B | 每槽 1 bit 大字体（`sub_4264A0` / `sub_426500`） |
///
/// 逻辑顺序：`wrapped == false` 时 `0..write`；`wrapped == true` 时从 `write`
/// 起绕一圈（`write, write+1, …, 99, 0, …, write-1`）。槽文本是**原版已格式化**
/// 的 Backlog 行：普通对白/正文 `\c(0)…`，说话人名/选项 `\c(4)…\c(0)`，页尾空槽。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedHistory {
    /// `this+9900`：环是否回绕过（`!= 0`）。
    pub wrapped: bool,
    /// `this+9904`：`write` 游标 / 已写槽数（回绕后为下一条要写的槽号）。
    pub write: u32,
    /// `this+9908`：存盘时 Backlog 的阅读游标（`read`）。
    pub read: u32,
    /// 100 个环槽的正文（GBK 原始字节，到首个 NUL 为止；空槽为空 `Vec`）。
    pub slots: Vec<Vec<u8>>,
    /// 100 位「大字体」属性（LSB 在前：槽 `i` = `(bits[i/8] >> (i%8)) & 1`）。
    pub large_bits: [u8; VAR1_HISTORY_BITS_LEN],
}

impl SavedHistory {
    /// 第 `index` 个环槽（按槽号，不是时间顺序）的原始 GBK 文本；越界返回空。
    pub fn slot(&self, index: usize) -> &[u8] {
        self.slots.get(index).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 第 `index` 个环槽的「大字体」位（`sub_426500` 的同一读法）。
    pub fn is_large(&self, index: usize) -> bool {
        index < VAR1_HISTORY_SLOTS
            && (self.large_bits[index / 8] >> (index % 8)) & 1 != 0
    }

    /// 按时间顺序（最旧 → 最新）遍历槽号；与 `AdvScene` 的 Backlog 读法一致。
    pub fn chronological_indices(&self) -> Vec<usize> {
        let n = if self.wrapped {
            VAR1_HISTORY_SLOTS
        } else {
            (self.write as usize).min(VAR1_HISTORY_SLOTS)
        };
        (0..n)
            .map(|chrono| {
                if self.wrapped {
                    (self.write as usize + chrono) % VAR1_HISTORY_SLOTS
                } else {
                    chrono
                }
            })
            .collect()
    }
}

/// `var1` 61124 B 场景快照里读档第一屏要用的部分（`docs/116` + `docs/120`）。
///
/// 文本页区：`sub_42A670` 把 `var1+508` 的 17×516 页区原样拷回 `this+852`
/// （`qmemcpy(this+852, v8+508, 0x2244)`），所以存盘时屏幕上的**当前页**
/// 就在里面（非空页）。背景、小头像、立绘三槽则来自 `var1+9296` 起的一段
/// 字段（见各常量）。
///
/// 页面正文按原样保留为 **GBK 字节**（本 crate 不依赖代码页表，解码交给调用方）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedSceneSnapshot {
    /// 当前页的文本行（按页区顺序，只含非空记录；每行是该页记录里的原始 GBK 字节）。
    pub pages: Vec<Vec<u8>>,
    /// 背景 BG 号（`var1+9296`）。
    pub bg_id: u32,
    /// 小头像 MINIFACE 号（`var1+9292`；0 = 空）。
    pub miniface: u32,
    /// 立绘三槽（`var1+9312/9316/9320`；0 = 空槽）。
    pub portrait_slots: [u32; 3],
    /// `\gCut(n)` 档位（`var1+9284` → `this+61772` = `adv+0xF14C`；`docs/120` 更正）。
    pub gcut_mode: u32,
    /// 文本已填槽锁存位（`var1+9288` → `this+9677` = `adv+0x25CD`）。
    pub text_latched: bool,
    /// 当前「大字体」开关（`var1+9289` → `this+9678` = `adv+0x25CE`）。
    pub text_large: bool,
    /// Backlog 环形缓冲（`var1+9496`，`0xC9AC` B）。
    pub history: SavedHistory,
}

/// 解析 `var1`（61124 B 场景快照）里读档第一屏所需的字段（`docs/116` §2）。
///
/// 长度不对（小档 `var1` 为空 / 不是 `sub_42ABD0` 的快照）⇒ `None`。
/// 页区记录 = `4 B flag + 512 B NUL 结尾文本`；文本非空（到首个 NUL 为止
/// 有内容）的记录按顺序收进 [`SavedSceneSnapshot::pages`]。
pub fn parse_scene_snapshot(var1: &[u8]) -> Option<SavedSceneSnapshot> {
    if var1.len() != VAR1_SNAPSHOT_LEN {
        return None;
    }
    let dword = |off: usize| -> Option<u32> {
        Some(u32::from_le_bytes(var1.get(off..off + 4)?.try_into().ok()?))
    };
    let mut pages = Vec::new();
    for i in 0..VAR1_PAGE_COUNT {
        let base = VAR1_PAGES_OFFSET + i * VAR1_PAGE_RECORD_LEN;
        let text = var1.get(base + 4..base + VAR1_PAGE_RECORD_LEN)?;
        let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
        if end > 0 {
            pages.push(text[..end].to_vec());
        }
    }
    let history = var1.get(VAR1_HISTORY_OFFSET..VAR1_HISTORY_OFFSET + VAR1_HISTORY_LEN)?;
    let mut slots = Vec::with_capacity(VAR1_HISTORY_SLOTS);
    for i in 0..VAR1_HISTORY_SLOTS {
        let base = VAR1_HISTORY_SLOTS_OFFSET + i * VAR1_HISTORY_SLOT_LEN;
        let text = history.get(base..base + VAR1_HISTORY_TEXT_LEN)?;
        let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
        slots.push(text[..end].to_vec());
    }
    let mut large_bits = [0u8; VAR1_HISTORY_BITS_LEN];
    large_bits.copy_from_slice(
        history.get(VAR1_HISTORY_BITS_OFFSET..VAR1_HISTORY_BITS_OFFSET + VAR1_HISTORY_BITS_LEN)?,
    );
    let history = SavedHistory {
        wrapped: history[0] != 0,
        write: u32::from_le_bytes(history[4..8].try_into().ok()?),
        read: u32::from_le_bytes(history[8..12].try_into().ok()?),
        slots,
        large_bits,
    };
    Some(SavedSceneSnapshot {
        pages,
        bg_id: dword(VAR1_BG_OFFSET)?,
        miniface: dword(VAR1_MINIFACE_OFFSET)?,
        portrait_slots: [
            dword(VAR1_PORTRAIT_SLOTS_OFFSET)?,
            dword(VAR1_PORTRAIT_SLOTS_OFFSET + 4)?,
            dword(VAR1_PORTRAIT_SLOTS_OFFSET + 8)?,
        ],
        gcut_mode: dword(VAR1_GCUT_MODE_OFFSET)?,
        text_latched: var1[VAR1_TEXT_LATCH_OFFSET] != 0,
        text_large: var1[VAR1_CURRENT_LARGE_OFFSET] != 0,
        history,
    })
}

/// 一个回跳帧（`<` 调用的返回点，`sub_41F1D0` / `sub_41EC60`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeFrame {
    /// 返回时所在的 `.scn` 文件名（260 B NUL 结尾）。
    pub filename: String,
    /// 返回时的解压流字节偏移（`this+1768`）。
    pub pc: u32,
}

/// `var2` 解出来的续播状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeState {
    /// 原样 380 B 头（未识别的字段全部原样保留，便于往返）。
    pub header: [u8; RESUME_HEADER_LEN],
    /// 回跳栈帧（按落盘顺序）。
    pub frames: Vec<ResumeFrame>,
}

impl ResumeState {
    /// 解析 `ProgressRecord::var2`。
    ///
    /// 与 `sub_41C920` 的判据一致：**空 / 短于 380 B** ⇒ `None`（原版在这个
    /// 分支上只看 `var2` 指针是否为空；小档的 `var2` 长度就是 0）。
    /// 帧数按头里的 `count` 读，但最多读到实际字节数为止（不在坏档上越界）。
    /// 头里没有文件名（全 NUL）时仍返回 `Some`，由 [`Self::script_name`] 返回
    /// `None`，调用方自行回退。
    pub fn parse(var2: &[u8]) -> Option<Self> {
        let header: [u8; RESUME_HEADER_LEN] = var2.get(..RESUME_HEADER_LEN)?.try_into().ok()?;
        let declared = u32::from_le_bytes(header[RESUME_COUNT_OFFSET..RESUME_COUNT_OFFSET + 4].try_into().ok()?);
        let avail = (var2.len() - RESUME_HEADER_LEN) / RESUME_FRAME_LEN;
        let count = (declared as usize).min(avail);
        let mut frames = Vec::with_capacity(count);
        for i in 0..count {
            let base = RESUME_HEADER_LEN + i * RESUME_FRAME_LEN;
            let raw = &var2[base..base + RESUME_FRAME_LEN];
            let name_bytes = &raw[..RESUME_FILENAME_LEN];
            let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(RESUME_FILENAME_LEN);
            let filename = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
            let pc = u32::from_le_bytes(raw[264..268].try_into().ok()?);
            frames.push(ResumeFrame { filename, pc });
        }
        Some(Self { header, frames })
    }

    /// 头里的当前 `.scn` 文件名（NUL 截止；空 / 不是合法 UTF-8 ASCII 时 `None`）。
    pub fn script_name(&self) -> Option<&str> {
        let raw = &self.header[RESUME_FILENAME_OFFSET..RESUME_FILENAME_OFFSET + RESUME_FILENAME_LEN];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
        if end == 0 {
            return None;
        }
        let s = std::str::from_utf8(&raw[..end]).ok()?;
        // 文件名只应含可打印 ASCII；带控制字符说明这不是合法续播头
        if s.bytes().any(|b| !(0x20..0x7f).contains(&b)) {
            return None;
        }
        Some(s)
    }

    /// 头里的字节 PC（解压流偏移，0 起）。
    pub fn pc(&self) -> u32 {
        u32::from_le_bytes(self.header[RESUME_PC_OFFSET..RESUME_PC_OFFSET + 4].try_into().unwrap_or([0; 4]))
    }

    /// 头里声明的回跳帧数（可能大于实际能解出的帧数）。
    pub fn declared_frame_count(&self) -> u32 {
        u32::from_le_bytes(
            self.header[RESUME_COUNT_OFFSET..RESUME_COUNT_OFFSET + 4]
                .try_into()
                .unwrap_or([0; 4]),
        )
    }

    /// 头里的 BGM 槽 index（`this+470`）。
    ///
    /// `sub_41C920` L22818/L22865：读回后写 `this+470`，随后按 `ADV_BGM` 表
    /// 取第 `bgm_index` 项并用 `sub_4033B0` 播放。真实 6 个大档里它等于存盘时
    /// 正在放的那首（`ga01`=37、`ga09`=21、`ga02`=21、`ga03`=37、`ga07`=37、
    /// `ga11`=37），与各自脚本里最后一条 `\BGM(1,…)` 的编号一致（`docs/116` §3）。
    pub fn bgm_index(&self) -> u16 {
        u16::from_le_bytes([self.header[0], self.header[1]])
    }

    /// 头里的当前说话人编号（`this+904`，var2 头字节 `0x16C`）。
    ///
    /// `sub_41C920` L22856-22857：`wsprintf("%03d", *(u8*)(this+904))` 查
    /// `ADV_SYS` 的说话人名。真实样本：`ga01`=1、`ga09`=16、`ga02`=7、
    /// `ga03`=1、`ga07`=7、`ga11`=1 —— 与 `var1` 页区里存盘时那一页的
    /// `\Speaker(n)` 一致。
    pub fn speaker_id(&self) -> u8 {
        self.header[RESUME_SPEAKER_OFFSET]
    }

    /// 头里的对话块类型标志（`this+2844`，var2 头 dword `0x168`）。
    /// `1` = 最近一个 `@1(`（普通台词），`0` = `@0(`（旁白）。
    pub fn dialogue_flag(&self) -> u32 {
        u32::from_le_bytes(
            self.header[RESUME_DIALOGUE_FLAG_OFFSET..RESUME_DIALOGUE_FLAG_OFFSET + 4]
                .try_into()
                .unwrap_or([0; 4]),
        )
    }

    /// 头里的解释器状态（`this+2820`，var2 头 dword `0x170`；`3` = 页已交出）。
    pub fn vm_state(&self) -> u32 {
        u32::from_le_bytes(
            self.header[RESUME_VM_STATE_OFFSET..RESUME_VM_STATE_OFFSET + 4]
                .try_into()
                .unwrap_or([0; 4]),
        )
    }

    /// 头里 `+0x004` 起 7×12 B 的 SE 槽（`this+816`，`docs/122`）。
    ///
    /// `sub_41C920` 的 `qmemcpy(this + 816, &v65[1], 0x54)`（`0x41CD75`：
    /// `rep movsd` 21 dword）读回后，按 `0x41D135`–`0x41D240` 的 7 次循环
    /// 逐槽判定 `replays_on_load()`；槽号 = 下标 + 1（1..=7）。
    pub fn se_slots(&self) -> [SeSlot; RESUME_SE_SLOT_COUNT] {
        let mut out = [SeSlot::default(); RESUME_SE_SLOT_COUNT];
        for (i, slot) in out.iter_mut().enumerate() {
            let base = RESUME_SE_SLOTS_OFFSET + i * RESUME_SE_SLOT_LEN;
            let raw: &[u8; RESUME_SE_SLOT_LEN] = self.header[base..base + RESUME_SE_SLOT_LEN]
                .try_into()
                .expect("7×12 B 全在 380 B 头内");
            *slot = SeSlot::parse(raw);
        }
        out
    }

    /// 写回一个 SE 槽（存盘写方向 / 测试用）。
    pub fn set_se_slot(&mut self, index: usize, slot: &SeSlot) {
        assert!(index < RESUME_SE_SLOT_COUNT, "SE 槽下标 0..7");
        let base = RESUME_SE_SLOTS_OFFSET + index * RESUME_SE_SLOT_LEN;
        self.header[base..base + RESUME_SE_SLOT_LEN].copy_from_slice(&slot.to_bytes());
    }

    /// BGM 槽 index 的写入口（存盘写方向用）。
    pub fn set_bgm_index(&mut self, index: u16) {
        self.header[0..2].copy_from_slice(&index.to_le_bytes());
    }

    /// 序列化回 `var2` 字节（头原样 + 帧）。
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(RESUME_HEADER_LEN + self.frames.len() * RESUME_FRAME_LEN);
        out.extend_from_slice(&self.header);
        for f in &self.frames {
            let mut raw = [0u8; RESUME_FRAME_LEN];
            let nb = f.filename.as_bytes();
            let n = nb.len().min(RESUME_FILENAME_LEN - 1);
            raw[..n].copy_from_slice(&nb[..n]);
            raw[264..268].copy_from_slice(&f.pc.to_le_bytes());
            out.extend_from_slice(&raw);
        }
        out
    }
}

/// 用一份 `var2` 头构造续播状态（存盘写方向用；未识别字段给 0 / 默认）。
///
/// 只填已逆清楚的字段：文件名、字节 PC、帧数；其余保持 0（与 `sub_41D340`
/// 从新游戏起的初始值一致，见 `sub_41BF00` 的构造器默认值）。
pub fn build_resume_header(filename: &str, pc: u32, frames: &[ResumeFrame]) -> ResumeState {
    let mut header = [0u8; RESUME_HEADER_LEN];
    let nb = filename.as_bytes();
    let n = nb.len().min(RESUME_FILENAME_LEN - 1);
    header[RESUME_FILENAME_OFFSET..RESUME_FILENAME_OFFSET + n].copy_from_slice(&nb[..n]);
    header[RESUME_PC_OFFSET..RESUME_PC_OFFSET + 4].copy_from_slice(&pc.to_le_bytes());
    header[RESUME_COUNT_OFFSET..RESUME_COUNT_OFFSET + 4]
        .copy_from_slice(&(frames.len() as u32).to_le_bytes());
    ResumeState {
        header,
        frames: frames.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_or_empty_var2_is_not_a_resume_state() {
        assert!(ResumeState::parse(&[]).is_none());
        assert!(ResumeState::parse(&[0u8; 379]).is_none());
        let zeros = [0u8; RESUME_HEADER_LEN];
        let st = ResumeState::parse(&zeros).expect("380 个 0 仍是合法长度");
        assert_eq!(st.script_name(), None, "全 NUL 文件名必须报 None，不能返回空串");
        assert_eq!(st.pc(), 0);
        assert!(st.frames.is_empty());
    }

    #[test]
    fn header_fields_are_read_at_the_original_offsets() {
        let st = build_resume_header("0130.scn", 2473, &[]);
        let bytes = st.to_bytes();
        assert_eq!(bytes.len(), 380);
        assert_eq!(&bytes[88..96], b"0130.scn");
        assert_eq!(u32::from_le_bytes(bytes[352..356].try_into().unwrap()), 2473);
        assert_eq!(u32::from_le_bytes(bytes[372..376].try_into().unwrap()), 0);
        let back = ResumeState::parse(&bytes).unwrap();
        assert_eq!(back.script_name(), Some("0130.scn"));
        assert_eq!(back.pc(), 2473);
    }

    #[test]
    fn frames_roundtrip_with_filename_and_pc() {
        let st = build_resume_header(
            "04BL.scn",
            7594,
            &[
                ResumeFrame { filename: "0100.scn".into(), pc: 100 },
                ResumeFrame { filename: "0120.scn".into(), pc: 200 },
            ],
        );
        let bytes = st.to_bytes();
        assert_eq!(bytes.len(), 380 + 2 * 268);
        let back = ResumeState::parse(&bytes).unwrap();
        assert_eq!(back.declared_frame_count(), 2);
        assert_eq!(back.frames, st.frames);
    }

    #[test]
    fn declared_count_beyond_data_does_not_panic_or_overread() {
        let mut st = build_resume_header("04BL.scn", 10, &[]);
        st.header[RESUME_COUNT_OFFSET..RESUME_COUNT_OFFSET + 4].copy_from_slice(&99u32.to_le_bytes());
        let bytes = st.to_bytes();
        let back = ResumeState::parse(&bytes).unwrap();
        assert!(back.frames.is_empty());
        assert_eq!(back.declared_frame_count(), 99);
    }

    #[test]
    fn header_scene_fields_are_read_at_v65_dword_offsets() {
        // `sub_41C920`：v65[88]=0x160 PC、v65[89]=0x164、v65[90]=0x168（this[711]）、
        // v65[91]=0x16C 低字节说话人（this+904）、v65[92]=0x170（this[705]=2820）、
        // v65[93]=0x174 count、v65[94]=0x178（this[225]=900）。
        let mut st = build_resume_header("9360.scn", 1149, &[]);
        st.header[0..2].copy_from_slice(&21u16.to_le_bytes());
        st.header[0x168..0x16C].copy_from_slice(&1u32.to_le_bytes());
        st.header[0x16C] = 16;
        st.header[0x170..0x174].copy_from_slice(&3u32.to_le_bytes());
        let bytes = st.to_bytes();
        let back = ResumeState::parse(&bytes).unwrap();
        assert_eq!(back.pc(), 1149, "PC 在 0x160（=352），不是文件名尾部的 0x15C");
        assert_eq!(back.bgm_index(), 21, "BGM 槽 u16 @ +0");
        assert_eq!(back.dialogue_flag(), 1, "this[711]=2844 @ 0x168：@1( 为 1");
        assert_eq!(back.speaker_id(), 16, "this+904 低字节 @ 0x16C：说话人编号");
        assert_eq!(back.vm_state(), 3, "this[705]=2820 @ 0x170：页已交出");
        let mut st2 = back.clone();
        st2.set_bgm_index(37);
        assert_eq!(ResumeState::parse(&st2.to_bytes()).unwrap().bgm_index(), 37);
    }

    #[test]
    fn se_slots_are_seven_twelve_byte_records_at_header_offset_4() {
        // `sub_41D340`：qmemcpy(&v47[1], this+816, 0x54) → var2+4 起 7×12 B；
        // `sub_41C920`：qmemcpy(this+816, &v65[1], 0x54) 后逐槽 4 个门卫。
        let mut st = build_resume_header("0130.scn", 2473, &[]);
        st.header[0..2].copy_from_slice(&37u16.to_le_bytes()); // BGM 紧邻在前
        // 槽 0：`ga09.sav` 的真实字节 18 00 03 00 00000000 00000000
        let ga09_raw: [u8; 12] = [0x18, 0x00, 0x03, 0x00, 0, 0, 0, 0, 0, 0, 0, 0];
        st.set_se_slot(0, &SeSlot::parse(&ga09_raw));
        // 槽 6（最后一个，字节 4+6*12=76..88）：四项全非 0
        let live = SeSlot { id: 0x1234, volume: 5, pad: 0, looping: 1, active: 1 };
        st.set_se_slot(6, &live);
        let bytes = st.to_bytes();
        assert_eq!(&bytes[4..16], &ga09_raw, "槽 0 在 var2+4..+16，原样落盘");
        assert_eq!(&bytes[76..88], &live.to_bytes(), "槽 6 在 var2+76..+88（7×12 的末尾）");
        let back = ResumeState::parse(&bytes).unwrap();
        let slots = back.se_slots();
        assert_eq!(slots[0], SeSlot { id: 24, volume: 3, pad: 0, looping: 0, active: 0 },
            "ga09 槽 0：id=24 vol=3 loop=0 active=0（\\SeStateChg 清过占用位）");
        for (i, s) in slots.iter().enumerate().take(6).skip(1) {
            assert_eq!(*s, SeSlot::default(), "槽 {i} 应为空（真实档 84 B 其余全 0）");
        }
        assert_eq!(slots[6], live);
        assert_eq!(back.bgm_index(), 37, "SE 区起点 +4 不能碰到 +0 的 BGM u16");
        // 门卫：四项全非 0 才重播（0x41D149 id / 0x41D155 loop / 0x41D160 vol / 0x41D16B active）
        assert!(!slots[0].replays_on_load(), "loop=0、active=0 ⇒ 原版读档不重播");
        assert!(slots[6].replays_on_load(), "四项全非 0 ⇒ 重播");
        for (zero_off, name) in [(0usize, "id"), (2, "volume"), (4, "looping"), (8, "active")] {
            let mut raw = live.to_bytes();
            for b in &mut raw[zero_off..zero_off + if zero_off == 0 || zero_off == 2 { 2 } else { 4 }] {
                *b = 0;
            }
            assert!(!SeSlot::parse(&raw).replays_on_load(), "清掉 {name} ⇒ 不重播");
        }
    }

    #[test]
    fn var1_snapshot_pages_bg_miniface_and_slots_are_parsed_at_original_offsets() {
        let mut v = vec![0u8; VAR1_SNAPSHOT_LEN];
        // 页区：17×516，4 B flag + 512 B NUL 结尾文本
        v[VAR1_PAGES_OFFSET + 4..VAR1_PAGES_OFFSET + 4 + 6].copy_from_slice(b"line-1");
        let p1 = VAR1_PAGES_OFFSET + VAR1_PAGE_RECORD_LEN;
        v[p1 + 4..p1 + 4 + 6].copy_from_slice(b"line-2");
        // 第 3 条为空（全 0）⇒ 不进 pages
        v[VAR1_BG_OFFSET..VAR1_BG_OFFSET + 4].copy_from_slice(&53u32.to_le_bytes());
        v[VAR1_MINIFACE_OFFSET..VAR1_MINIFACE_OFFSET + 4].copy_from_slice(&3u32.to_le_bytes());
        v[VAR1_PORTRAIT_SLOTS_OFFSET..VAR1_PORTRAIT_SLOTS_OFFSET + 4]
            .copy_from_slice(&0u32.to_le_bytes());
        v[VAR1_PORTRAIT_SLOTS_OFFSET + 4..VAR1_PORTRAIT_SLOTS_OFFSET + 8]
            .copy_from_slice(&223u32.to_le_bytes());
        v[VAR1_PORTRAIT_SLOTS_OFFSET + 8..VAR1_PORTRAIT_SLOTS_OFFSET + 12]
            .copy_from_slice(&0u32.to_le_bytes());
        v[VAR1_GCUT_MODE_OFFSET..VAR1_GCUT_MODE_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());
        v[VAR1_TEXT_LATCH_OFFSET] = 1;
        v[VAR1_CURRENT_LARGE_OFFSET] = 0;
        let snap = parse_scene_snapshot(&v).expect("61124 B 必须解析出快照");
        assert_eq!(snap.pages, vec![b"line-1".to_vec(), b"line-2".to_vec()]);
        assert_eq!(snap.bg_id, 53, "背景号来自 var1+9296");
        assert_eq!(snap.miniface, 3, "小头像号来自 var1+9292");
        assert_eq!(snap.portrait_slots, [0, 223, 0], "立绘三槽来自 var1+9312/9316/9320");
        assert_eq!(snap.gcut_mode, 1, "var1+9284 是 \\gCut 档位（this+61772 = adv+0xF14C）");
        assert!(snap.text_latched, "var1+9288 = this+9677（adv+0x25CD）");
        assert!(!snap.text_large, "var1+9289 = this+9678（adv+0x25CE）");
        assert_eq!(snap.history.slots.len(), VAR1_HISTORY_SLOTS, "history 区总有 100 个槽");
        assert!(snap.history.slots.iter().all(Vec::is_empty), "全 0 的槽数组 ⇒ 100 个空槽");
        assert!(!snap.history.wrapped && snap.history.write == 0 && snap.history.read == 0);
        assert!(parse_scene_snapshot(&[]).is_none(), "小档 var1 为空 ⇒ None");
        assert!(parse_scene_snapshot(&v[..VAR1_SNAPSHOT_LEN - 1]).is_none(), "长度不对 ⇒ None");
    }

    #[test]
    fn var1_history_ring_is_parsed_at_the_original_offsets() {
        // `docs/120`：var1+9496 起 0xC9AC = history 区。
        //   +0 wrapped / +4 write / +8 read / +0x10 起 100×516 槽 / +51612 起 13 B 字体位。
        let mut v = vec![0u8; VAR1_SNAPSHOT_LEN];
        let h = VAR1_HISTORY_OFFSET;
        v[h] = 1; // wrapped
        v[h + 4..h + 8].copy_from_slice(&3u32.to_le_bytes()); // write = 3
        v[h + 8..h + 12].copy_from_slice(&2u32.to_le_bytes()); // read = 2
        let slot = |i: usize| h + VAR1_HISTORY_SLOTS_OFFSET + i * VAR1_HISTORY_SLOT_LEN;
        // 槽 2：`\c(0)` + GBK "中"（D6 D0）
        v[slot(2)..slot(2) + 7].copy_from_slice(b"\\c(0)\xD6\xD0");
        v[slot(1)..slot(1) + 6].copy_from_slice(b"line-1");
        // 槽 0 为空（页尾空槽）
        // 字体位：槽 0 与槽 99 置 1（槽 99 的位在 13 B 的最后一位：byte 12 bit 3）
        v[h + VAR1_HISTORY_BITS_OFFSET] = 0b0000_0001;
        v[h + VAR1_HISTORY_BITS_OFFSET + 12] = 0b0000_1000;
        // 槽 99 的 +512..+516 溢出余量与字体位的前 4 B 重叠：写 0x00 不能清掉位 ——
        // 先放位，再看槽 99 的文本（不受影响，因为 99 = 512 B 文本 + 4 B 余量）
        let snap = parse_scene_snapshot(&v).expect("61124 B 必须解析出快照");
        let hist = &snap.history;
        assert_eq!(hist.slots.len(), VAR1_HISTORY_SLOTS);
        assert!(hist.wrapped, "wrapped 来自 var1+9496+0");
        assert_eq!(hist.write, 3, "write 来自 +4（this+9904）");
        assert_eq!(hist.read, 2, "read 来自 +8（this+9908）");
        assert_eq!(hist.slot(1), b"line-1", "槽 1 = +0x10 + 1*516");
        assert_eq!(hist.slot(2), b"\\c(0)\xD6\xD0", "槽 2 正文原样是 GBK 字节");
        assert!(hist.slot(0).is_empty(), "槽 0 是空槽（页尾分隔）");
        assert_eq!(hist.slot(99), b"", "槽 99 的 512 B 文本不受字体位重叠影响");
        assert!(hist.is_large(0), "大字位 0 来自 +51612 的 bit0");
        assert!(hist.is_large(99), "大字位 99 来自 +51612+12 的 bit3");
        assert!(!hist.is_large(1));
        assert!(!hist.is_large(100), "越界槽号返回 false（sub_426500 的 cmp 0x64）");
        // 时间顺序：wrapped=true → write=3 起绕一圈：3,4,…,99,0,1,2
        let order = hist.chronological_indices();
        assert_eq!(order.len(), 100);
        assert_eq!(order[0], 3);
        assert_eq!(order[96], 99);
        assert_eq!(order[97], 0);
        assert_eq!(order[99], 2);
        // 未回绕：只走 0..write
        let mut h2 = hist.clone();
        h2.wrapped = false;
        h2.write = 2;
        assert_eq!(h2.chronological_indices(), vec![0, 1]);
    }
}
