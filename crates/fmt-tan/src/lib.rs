//! `TAN ` 多帧动画：文件解析 + 时长表驱动的播放器。
//!
//! # 分层
//!
//! ```text
//! fmt-tan  ── Tan（帧切片 + 时长表）──▶  调用方（rt-gfx::upload）
//!          ── TanAnim<F>（当前帧索引 + 剩余毫秒）
//! ```
//!
//! 本 crate **只解格式、只管时间轴**：
//!
//! * 不碰 GPU（帧句柄是什么由调用方的 `F` 决定，本 crate 不依赖 `rt-gfx`）；
//! * 不解像素（每帧是一张完整的 `T32 `，解码是 `fmt-image` 的活）；
//! * 不读容器（字节由调用方从 `Assets` 里读出来再传进来）。
//!
//! # 格式（`docs/57-ADV等待点击闪烁.md` §6，逐字节 + 机器码双向验证）
//!
//! ```text
//! +0x00 char[4]  "TAN "
//! +0x04 u32      flags（`0x01020500` 按钮族 / `0x01020D02` 光标族）
//! +0x08 u32      seqCount
//! +0x0C u32      frameCount（内嵌 `T32 ` 帧数）
//! +0x10 u32      currentSeqIndex（运行时用；文件里恒 0）
//! +0x14 u32      priority
//! +0x18 i32      posX
//! +0x1C i32      posY
//! +0x20 u32      W
//! +0x24 u32      H
//! +0x28 u32      seqOffset[seqCount]
//! +0x28+4*seqCount u32 frameOffset[frameCount]
//! ```
//!
//! 序列块（`seqOffset[i]` 处）：
//!
//! ```text
//! +0x00 u32      条目数 n
//! +0x04 u32      0
//! +0x08          条目 0 {帧号=0, 时长=首帧前等待}
//! +0x10..        条目 1..n-1 {u32 帧号; u32 时长ms}
//! ```
//!
//! `pacsr.tan` 的实测值：`n=16`、条目 0 = `{0, 150}`、条目 1..15 = 帧号
//! `1,2,3,4,5,6,7,8,7,6,5,4,3,2,1` 各 50 ms —— **往复（ping-pong），不是循环**，
//! 一个来回 `150 + 15×50 = 900 ms`（`docs/57` §3.2）。
//! 往复是**数据**（帧号序列本身就回折），不是代码分支：本 crate 只按表走，
//! 绝不自己算 `frame ± 1`。
//!
//! # 单帧 `.tan`（`frameCount == 1`）
//!
//! 原版 `CGTanObj::Load`（`sub_62099DE0`）对单帧与多帧走**同一条**加载：
//! 帧表里的每一帧都是一个内嵌的 `T32 ` / `4444` / `1555` / `TBM ` 贴图对象
//! （`sub_62097FD0` 分配 0xC4 字节的贴图对象，再调它的 Load 解帧），
//! `this[50]` = 当前帧对象，`CGTanObj::Render`（`sub_6209A4C0`）直接委托
//! `this[50]` 的 Render。单帧 `.tan` 只是「时间轴里只有一项、帧表只有一张」，
//! **照样是一张可见的图**（`docs/165` 实测全库仅 2 个 `.tan` 子对象：
//! `pxscr00.rat`/`pxbtn01.tan`、`cxscr00.rat`/`cxbtn01.tan`，都是 `frameCount=1`）。
//!
//! 所以解析分两个入口：
//!
//! * [`Tan::parse`]：**只要动画**（`frameCount >= 2`）——标题/ADV 的 `TanAnim`
//!   调用方沿用它，单帧仍返回 [`TanError::NotAnAnimation`]（旧行为不变）；
//! * [`Tan::parse_any`]：允许单帧——单帧 `.tan` 的 `frames[0]` 就是它静态显示的
//!   那一帧；多帧结果与 [`Tan::parse`] 逐字段相同。
//!
//! # 播放规则（`docs/57` §3.1，机器码 `0x6209A290`）
//!
//! ```text
//! 6209A2CE  sub  ecx, edi      ; 剩余毫秒 -= 本帧经过毫秒
//! 6209A2D6  jns                ; 非负 → 不换帧（**严格负数才换**）
//! 6209A391  add  eax, ecx      ; 换帧后把新帧时长加回
//! 6209A399  jns  …  else 夹 0   ; 负数夹到 0
//! ```
//!
//! [`TanAnim::advance`] 与这三条**逐条对应**，包括「`== 0` 不换帧」这个细节。
//! 另有两条同源语义（`docs/290` 移植核对，GPT 审计复核伪 C
//! `sub_6209A290`）：**每次调用最多换一格**（掉帧不追赶，加回新格时长后
//! 仍为负就夹 0）；头部 flags **bit19 = 1 时播完停在末格**，不再回卷。

#![forbid(unsafe_code)]

use std::fmt;

/// `TAN ` 头部长度（两张偏移表从这里开始）。
const HEADER_LEN: usize = 0x28;

/// 序列块里条目 0 的位置（相对块首）：`+0x08`。
const TIMELINE_ENTRY0: usize = 0x08;

/// 一个解析好的 `TAN ` 文件。
///
/// 帧以**字节切片**借出（每帧是一张完整的 `T32 `），解码交给调用方。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tan<'a> {
    /// 头部 `+0x04`：flags。bit17 = 动画总开关、bit19 = 播完停在末帧（`docs/57` §3.3）。
    pub flags: u32,
    /// 头部 `+0x14`：绘制优先级（**只有资源里有，代码里没有立即数**，`docs/57` §5.3）。
    pub priority: u32,
    /// 头部 `+0x18/+0x1C`：初始坐标（进入等待态后会被运行期按行号改写，`docs/57` §4.1）。
    pub pos: (i32, i32),
    /// 头部 `+0x20/+0x24`：画布宽高。
    pub size: (u32, u32),
    /// 时间轴：`(帧号, 该帧时长ms)`。条目 0 是「首帧前等待」，帧号恒 0。
    pub steps: Vec<(usize, u32)>,
    /// 帧字节切片，下标即**帧号**（序列里的帧号直接当数组下标用，`docs/57` §3.1）。
    pub frames: Vec<&'a [u8]>,
}

impl<'a> Tan<'a> {
    /// 解析一个 `TAN ` 文件，**允许单帧**（`frameCount == 1`）。
    ///
    /// 单帧与多帧的头部/时间轴/帧偏移表布局完全一样（原版 `CGTanObj::Load`
    /// 也是同一条路径）：单帧的结果是 `frames.len() == 1`、`steps` 为文件里
    /// 那唯一一条时间轴（真数据 `pxbtn01.tan` 是 `[(0, 1000)]`）。
    /// 帧 0 的字节切片是一张完整的内嵌贴图（`T32 ` / `4444` / `1555` / `TBM `），
    /// 解码交给调用方（`fmt_image::Surface::decode`）。
    ///
    /// `frameCount == 0` 仍是 [`TanError::NotAnAnimation`]（`frames: 0`）。
    /// 只要动画（拒绝单帧）的调用方用 [`Tan::parse`]。
    ///
    /// 失败一律返回 [`TanError`]，**绝不 panic**：容器里出现半截/异种数据时
    /// 上层应该「这张图不画」，不是把整个场景带崩。
    pub fn parse_any(bytes: &'a [u8]) -> Result<Self, TanError> {
        if bytes.len() < HEADER_LEN {
            return Err(TanError::TooShort {
                need: HEADER_LEN,
                got: bytes.len(),
            });
        }
        if &bytes[0..4] != b"TAN " {
            return Err(TanError::BadMagic([bytes[0], bytes[1], bytes[2], bytes[3]]));
        }
        let u32_at = |off: usize| -> Option<u32> {
            bytes
                .get(off..off + 4)
                .and_then(|s| s.try_into().ok())
                .map(u32::from_le_bytes)
        };

        let flags = u32_at(0x04).ok_or(TanError::Truncated { at: 0x04 })?;
        let n_tl = u32_at(0x08).ok_or(TanError::Truncated { at: 0x08 })? as usize;
        let n_fr = u32_at(0x0C).ok_or(TanError::Truncated { at: 0x0C })? as usize;
        let def_tl = u32_at(0x10).ok_or(TanError::Truncated { at: 0x10 })? as usize;
        let priority = u32_at(0x14).ok_or(TanError::Truncated { at: 0x14 })?;
        let pos_x = u32_at(0x18).ok_or(TanError::Truncated { at: 0x18 })? as i32;
        let pos_y = u32_at(0x1C).ok_or(TanError::Truncated { at: 0x1C })? as i32;
        let width = u32_at(0x20).ok_or(TanError::Truncated { at: 0x20 })?;
        let height = u32_at(0x24).ok_or(TanError::Truncated { at: 0x24 })?;

        // 0 帧没有任何可画的东西；`n_fr == 1` 是合法的单帧 `.tan`（原版照样画）。
        if n_fr == 0 {
            return Err(TanError::NotAnAnimation { frames: n_fr });
        }
        if n_tl == 0 {
            return Err(TanError::NoTimeline);
        }
        if def_tl >= n_tl {
            return Err(TanError::BadTimelineIndex {
                index: def_tl,
                count: n_tl,
            });
        }

        // 序列块 → 时间轴。
        let tl_off = u32_at(HEADER_LEN + 4 * def_tl)
            .ok_or(TanError::Truncated {
                at: HEADER_LEN + 4 * def_tl,
            })? as usize;
        let step_count = u32_at(tl_off).ok_or(TanError::Truncated { at: tl_off })? as usize;
        if step_count == 0 {
            return Err(TanError::EmptyTimeline);
        }
        let mut steps = Vec::with_capacity(step_count);
        for k in 0..step_count {
            let at = tl_off + TIMELINE_ENTRY0 + 8 * k;
            let frame = u32_at(at).ok_or(TanError::Truncated { at })? as usize;
            let dur = u32_at(at + 4).ok_or(TanError::Truncated { at: at + 4 })?;
            // 帧号越界时夹到末帧 —— 与迁移前的标题画面实现一致（原版是直接按下标取，
            // 越界会读到别的对象；夹住比崩掉更接近「不显示」）。
            steps.push((frame.min(n_fr - 1), dur));
        }

        // 帧偏移表 → 字节切片。末项在文件里可能是占位值，运行时固定写为文件总长
        // （`docs/57` §6，`sub_62099DE0`）。
        let fr_table = HEADER_LEN + 4 * n_tl;
        let mut offsets = Vec::with_capacity(n_fr + 1);
        for i in 0..n_fr {
            let at = fr_table + 4 * i;
            offsets.push(u32_at(at).ok_or(TanError::Truncated { at })? as usize);
        }
        offsets.push(bytes.len());

        let mut frames = Vec::with_capacity(n_fr);
        for i in 0..n_fr {
            let (start, end) = (offsets[i], offsets[i + 1]);
            if start >= end || end > bytes.len() {
                return Err(TanError::BadFrameRange {
                    index: i,
                    start,
                    end,
                    len: bytes.len(),
                });
            }
            frames.push(&bytes[start..end]);
        }

        Ok(Self {
            flags,
            priority,
            pos: (pos_x, pos_y),
            size: (width, height),
            steps,
            frames,
        })
    }

    /// 解析一个 `TAN ` 文件；**只接受动画**（`frameCount >= 2`）。
    ///
    /// 单帧（或零帧）返回 [`TanError::NotAnAnimation`]：这是标题/ADV 的
    /// `load_tan_anim` 沿用的「动画解析器」语义（单帧 `.tan` 该走静态帧路径，
    /// 见 [`Tan::parse_any`]）。多帧文件的结果与 [`Tan::parse_any`] 逐字段相同。
    pub fn parse(bytes: &'a [u8]) -> Result<Self, TanError> {
        let tan = Self::parse_any(bytes)?;
        if tan.frames.len() <= 1 {
            return Err(TanError::NotAnAnimation {
                frames: tan.frames.len(),
            });
        }
        Ok(tan)
    }

    /// 是否只有一个帧（单帧 `.tan`：静态显示 `frames[0]`，不换帧）。
    pub fn is_single_frame(&self) -> bool {
        self.frames.len() == 1
    }

    /// 首帧前的等待毫秒数（条目 0 的时长）。
    pub fn initial_wait_ms(&self) -> u32 {
        self.steps.first().map(|&(_, d)| d).unwrap_or(0)
    }

    /// 一个完整循环的毫秒数 = 首帧等待 + 全部条目时长之和。
    ///
    /// `pacsr.tan` 实测 `900`（`150 + 15×50`，`docs/57` §3.2）。
    pub fn cycle_ms(&self) -> u32 {
        self.steps.iter().map(|&(_, d)| d).sum()
    }

    /// 时间轴里的帧号序列（**格式的证据**：往复序列本身就写在这里）。
    pub fn frame_numbers(&self) -> impl Iterator<Item = usize> + '_ {
        self.steps.iter().map(|&(f, _)| f)
    }
}

/// 一帧的「画什么」：由调用方决定 `Id` 是什么（本 crate 只搬这个值）。
///
/// 标题画面与 ADV 都用 `TanFrame<rt_gfx::TextureId>`，但 `fmt-tan` 不依赖图形层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TanFrame<Id> {
    /// 这一帧已上传的贴图句柄。
    pub id: Id,
    /// 这一帧的像素尺寸（**每帧可能不同**，不能拿第 0 帧的尺寸套用）。
    pub size: (u32, u32),
    /// 这一帧是否加法混合：TAN 外头 flags bit1 与**该帧**内嵌帧头混合位的并集
    /// （原版把 `flags & 0xD02` 合入内嵌帧，`& 2` 控制加法混合，docs/290）。
    /// 按帧存：部分帧带加法位时不许污染其余帧（GPT 审计 2026-12-29）。
    pub additive: bool,
}

/// `.tan` 多帧动画的播放状态（对应原版 `CGTanObj` 的 `+0xC4/+0xC8/+0x1C` 三个字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TanAnim<F> {
    /// 各帧的「画什么」，下标即帧号。
    frames: Vec<F>,
    /// 时间轴：`(帧号, 该帧时长ms)`。
    steps: Vec<(usize, u32)>,
    /// 当前在时间轴的第几项。
    step_idx: usize,
    /// 当前这一项还剩多少毫秒（原版 `+0xC4`）。
    remaining_ms: i32,
    /// 头部 flags bit19：播完停在末格（不回卷）。`docs/57` §3.3。
    stop_at_end: bool,
    /// `stop_at_end` 且已越过末格：停播，`current_frame` 保持末格的帧。
    finished: bool,
}

impl<F> TanAnim<F> {
    /// 用「已加载好的帧」+ 时间轴建一个播放器。
    ///
    /// `remaining_ms` 初值取 **`steps[0].1`**（首帧前等待，`pacsr.tan` = 150 ms）——
    /// 原版在 `sub_62099DE0` 里就是拿条目 0 的时长初始化倒计时。
    ///
    /// 返回 `None` = 时间轴或帧表为空，没有可播的东西。
    pub fn new(frames: Vec<F>, steps: Vec<(usize, u32)>) -> Option<Self> {
        Self::with_flags(frames, steps, 0)
    }

    /// 同 [`Self::new`]，但把 TAN 头部 `flags` 一并交给播放器：
    /// bit19（`0x8_0000`）= 播完停在末格。生产加载入口必须走这里，
    /// 否则 bit19 的动画会被无条件回卷（`docs/290`）。
    pub fn with_flags(frames: Vec<F>, steps: Vec<(usize, u32)>, flags: u32) -> Option<Self> {
        if frames.is_empty() || steps.is_empty() {
            return None;
        }
        let remaining_ms = steps[0].1 as i32;
        Some(Self {
            frames,
            steps,
            step_idx: 0,
            remaining_ms,
            stop_at_end: flags & 0x8_0000 != 0,
            finished: false,
        })
    }

    /// 推进 `dt_ms` 毫秒，减穿倒计时就换帧。
    ///
    /// # 与机器码逐条对应（`docs/57` §3.1）
    ///
    /// * `dt_ms == 0` 直接返回 —— 静止保护：没有时间流逝就不该换帧；
    /// * `remaining -= dt`；
    /// * **严格 `< 0` 才换帧**（`jns` 的意思是「非负就跳走」，`== 0` 不算减穿）；
    /// * **每次调用最多换一格**（原版一次判断，掉帧不追赶）；
    /// * 换帧后把新帧时长加回；加完仍为负就夹 0（`docs/57` §3.1）；
    /// * 越过末格：bit19 = 0 回卷第 0 格，bit19 = 1 停在末格置 `finished`。
    pub fn advance(&mut self, dt_ms: u32) {
        // 单帧默认不推进（帧号不变）；但 bit19 单帧必须能走到 finished，
        // 否则停播判据永远不成立（GPT 审计 2026-12-29）。
        if dt_ms == 0
            || self.steps.is_empty()
            || self.finished
            || (self.frames.len() <= 1 && !self.stop_at_end)
        {
            return;
        }
        self.remaining_ms -= dt_ms as i32;
        if self.remaining_ms >= 0 {
            return;
        }
        if self.step_idx + 1 >= self.steps.len() {
            if self.stop_at_end {
                // 停在末格：remaining 保留负值（原版不清），finished 后不再推进。
                self.finished = true;
                return;
            }
            self.step_idx = 0;
        } else {
            self.step_idx += 1;
        }
        self.remaining_ms += self.steps[self.step_idx].1 as i32;
        if self.remaining_ms < 0 {
            self.remaining_ms = 0;
        }
    }

    /// bit19 停末帧是否已播完（停播后 `current_frame` 保持末格的帧）。
    pub const fn finished(&self) -> bool {
        self.finished
    }

    /// 当前该画哪一帧；时间轴或帧表对不上时 `None`。
    pub fn current_frame(&self) -> Option<&F> {
        let &(frame_idx, _) = self.steps.get(self.step_idx)?;
        self.frames.get(frame_idx)
    }

    /// 当前帧号（即 `frames` 的下标）；用于日志与断言。
    pub fn current_frame_index(&self) -> Option<usize> {
        self.steps.get(self.step_idx).map(|&(f, _)| f)
    }

    /// 当前在时间轴的第几项。
    pub fn step_idx(&self) -> usize {
        self.step_idx
    }

    /// 时间轴本体（`(帧号, 时长ms)`）。
    pub fn steps(&self) -> &[(usize, u32)] {
        &self.steps
    }

    /// 当前这一项还剩多少毫秒（换格后负数夹 0；bit19 停播时保留负值）。
    pub fn remaining_ms(&self) -> i32 {
        self.remaining_ms
    }

    /// 帧表。
    pub fn frames(&self) -> &[F] {
        &self.frames
    }
}

/// `.tan` 解析失败的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TanError {
    /// 连 40 字节头都不够。
    TooShort {
        /// 需要多少字节
        need: usize,
        /// 实际多少
        got: usize,
    },
    /// 魔数不是 `TAN `。
    BadMagic([u8; 4]),
    /// 头部某字段读不到（文件被截断）。
    Truncated {
        /// 出问题的文件偏移
        at: usize,
    },
    /// 只有一帧（或零帧），没有时间轴可言。
    NotAnAnimation {
        /// 头部写的帧数
        frames: usize,
    },
    /// 头部 `seqCount == 0`。
    NoTimeline,
    /// 时间轴块里的条目数 `== 0`。
    EmptyTimeline,
    /// 默认时间轴下标越界。
    BadTimelineIndex {
        /// 头部写的下标
        index: usize,
        /// 实际有几条时间轴
        count: usize,
    },
    /// 帧偏移表给出的区间不合法。
    BadFrameRange {
        /// 第几帧
        index: usize,
        /// 区间起点
        start: usize,
        /// 区间终点（不含）
        end: usize,
        /// 文件总长
        len: usize,
    },
}

impl fmt::Display for TanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { need, got } => write!(f, "TAN 长度不足（{got} < {need}）"),
            Self::BadMagic(m) => write!(f, "TAN 魔数不是 \"TAN \"（{m:?}）"),
            Self::Truncated { at } => write!(f, "TAN 在 0x{at:X} 处被截断"),
            Self::NotAnAnimation { frames } => write!(f, "TAN 帧数 {frames} <= 1，不是动画"),
            Self::NoTimeline => write!(f, "TAN 的 seqCount == 0"),
            Self::EmptyTimeline => write!(f, "TAN 时间轴块的条目数为 0"),
            Self::BadTimelineIndex { index, count } => {
                write!(f, "TAN 默认时间轴下标 {index} 越界（共 {count} 条）")
            }
            Self::BadFrameRange {
                index,
                start,
                end,
                len,
            } => write!(
                f,
                "TAN 第 {index} 帧区间 [{start}, {end}) 不合法（文件 {len} 字节）"
            ),
        }
    }
}

impl std::error::Error for TanError {}

#[cfg(test)]
mod tests;
