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
/// `var1+9284`：`this+61772`（存盘时的当前页号；`sub_42A670` L32452-32454）。
pub const VAR1_PAGE_INDEX_OFFSET: usize = 9284;
/// `var1+9292`：小头像 MINIFACE 号（`sub_426E40(*(v8+9292))`，L32455）。
pub const VAR1_MINIFACE_OFFSET: usize = 9292;
/// `var1+9296`：背景 BG 号（`this+536 ← *(v8+9296)`，L32463；`sub_424010/424070` 用它切背景）。
pub const VAR1_BG_OFFSET: usize = 9296;
/// `var1+9312/9316/9320`：立绘三槽（`this+548/552/556`，L32466-32468）。
pub const VAR1_PORTRAIT_SLOTS_OFFSET: usize = 9312;
/// var2 头里说话人编号（`this+904`）的偏移。
pub const RESUME_SPEAKER_OFFSET: usize = 0x16C;
/// var2 头里对话块类型标志（`this+2844`，`@1(`=1 / `@0(`=0）的偏移。
pub const RESUME_DIALOGUE_FLAG_OFFSET: usize = 0x168;
/// var2 头里解释器状态（`this+2820`）的偏移。
pub const RESUME_VM_STATE_OFFSET: usize = 0x170;

/// `var1` 61124 B 场景快照里读档第一屏要用的部分（`docs/116`）。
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
    /// 存盘时当前页号（`var1+9284`）。
    pub page_index: u32,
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
    Some(SavedSceneSnapshot {
        pages,
        bg_id: dword(VAR1_BG_OFFSET)?,
        miniface: dword(VAR1_MINIFACE_OFFSET)?,
        portrait_slots: [
            dword(VAR1_PORTRAIT_SLOTS_OFFSET)?,
            dword(VAR1_PORTRAIT_SLOTS_OFFSET + 4)?,
            dword(VAR1_PORTRAIT_SLOTS_OFFSET + 8)?,
        ],
        page_index: dword(VAR1_PAGE_INDEX_OFFSET)?,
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
        v[VAR1_PAGE_INDEX_OFFSET..VAR1_PAGE_INDEX_OFFSET + 4].copy_from_slice(&1u32.to_le_bytes());
        let snap = parse_scene_snapshot(&v).expect("61124 B 必须解析出快照");
        assert_eq!(snap.pages, vec![b"line-1".to_vec(), b"line-2".to_vec()]);
        assert_eq!(snap.bg_id, 53, "背景号来自 var1+9296");
        assert_eq!(snap.miniface, 3, "小头像号来自 var1+9292");
        assert_eq!(snap.portrait_slots, [0, 223, 0], "立绘三槽来自 var1+9312/9316/9320");
        assert_eq!(snap.page_index, 1);
        assert!(parse_scene_snapshot(&[]).is_none(), "小档 var1 为空 ⇒ None");
        assert!(parse_scene_snapshot(&v[..VAR1_SNAPSHOT_LEN - 1]).is_none(), "长度不对 ⇒ None");
    }
}
