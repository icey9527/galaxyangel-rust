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
//! # var2 头的布局（380 B，小端）
//!
//! ```text
//! +0x000  u16        BGM 槽 index（`this+470`）
//! +0x002  u8[84]     7×12 B SE 槽状态（`this+816`）
//! +0x058  char[260]  当前 `.scn` 文件名（`this+1500`，NUL 结尾 / NUL 填充）
//! +0x15C  u32        字节 PC，指向解压流（`this+1768` = 伪 C 的 `*((_DWORD*)this+442)` = `this+0x6E8`）
//! +0x160  u32        `this+2824`（保留）
//! +0x164  u32        `this+2844`（保留）
//! +0x168  u8         `this+904`（保留）
//! +0x16C  u32        `this+2820`（保留）
//! +0x174  u32        回跳帧数 `count`（= `this+2816`）
//! +0x178  u32        `this+900`（保留）
//! +0x17C  count×268  [`ResumeFrame`]
//! ```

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
    pub fn bgm_index(&self) -> u16 {
        u16::from_le_bytes([self.header[0], self.header[1]])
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
}
