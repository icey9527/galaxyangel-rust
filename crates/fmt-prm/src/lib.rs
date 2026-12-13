//! `.prm` —— **没有贴图的纯色 D3D 图元**（全屏遮罩 / 界面黑底板）。
//!
//! # 它是什么（一句话）
//!
//! 原版 `CPRMObj` 是「一个 D3D 图元 + 一组顶点 + 一个颜色」，
//! 颜色**不由文件决定**，而是每个 tick 从 `.rat` 关键帧的 `diffuse` 灌进顶点色。
//! 所以 `.prm` 文件里只有几何与几个标志位 —— 真正的淡入淡出全在 `.rat` 里。
//!
//! 规格来源：`_tmp/rev-prm-overlay/SPEC-prm.md`
//! （机器码 `CPRMObj::Open` `Iks2DGrp.dll 0x62091970` 逐条核对版）。
//!
//! # 分层
//!
//! ```text
//! fmt-hub    ── 容器条目 ──▶ Vec<u8>（干净载荷，**只读**）
//! fmt-prm    ── magic 判别 + 头/顶点解析 ──▶ PrmFile { state, rect, verts, .. }
//! rt-rat-scene ── 按 .rat 关键帧取 diffuse + 对象变换 ──▶ SceneQuad（实色四边形）
//! ```
//!
//! 本 crate **不碰容器、不碰 `.rat`、不碰 GPU**：入口只收 `&[u8]`，
//! 「这个 tick 该是什么颜色」是 `rt-rat-scene` 的事（原文见 SPEC §3）。
//!
//! # 格式（全部字段，`size = 0x28 + 8 * N`）
//!
//! ```text
//! off    size  type     field
//! 0x00    4    char[4]  magic "PRM "（机器码比较常量 0x204D5250）
//! 0x04    4    u32      state/flags —— **整字 OR 进 CGObj->flags(+0x08)**
//! 0x08    4    u32      aux     -> CGObj+0x0C
//! 0x0C    4    u32      static_diffuse（AARRGGBB）-> CGObj+0x78
//! 0x10    4    u32      D3DPRIMITIVETYPE（实测恒 5 = TRIANGLESTRIP）
//! 0x14    4    u32      vertex count N
//! 0x18   16    i32[4]   rect = (left, top, right, bottom)
//! 0x28  8*N    i32[2]   vertex[N] = (x, y)   ← 文件里是**整数**，Open 里转 float
//! ```
//!
//! **尺寸不是取屏幕尺寸**：`640×480` 逐一写在文件的 `rect` 与 4 个顶点里。
//! 全仓 106 个 `.prm` 的几何完全一致（只有 `state` / `aux` 不同）。
//!
//! # 三个容易搞错的点（都是 SPEC 里用机器码否掉过的假设）
//!
//! 1. **`state & 0x10` 不是可见性开关**，而是「diffuse 走 `.rat` 关键帧通道」的使能位。
//!    注意它来自**两处 OR 起来**：`.prm` 文件里 `+0x04` 实测恒 `0x01000100`（不含 `0x10`），
//!    而 `.rat` 里对应对象的 `+0x28` 实测恒 `0x3010`（**含** `0x10`）——
//!    原版把前者整字 OR 进 `CGObj->flags`，所以合成后的 flags 是 `0x01003110`。
//!    可见性只有 `flags & 1`（隐藏）与 `flags & 0x1000`（未打开）两个闸门，
//!    两者在发行数据里都由 `.rat` 那边提供。
//! 2. **`state & 0x02` 才是加法混合**（`DESTBLEND = ONE`）。`pteff01.prm` 就带这一位，
//!    所以本 crate 把它暴露成 [`PrmFile::is_additive`]，渲染层必须照做。
//! 3. **`static_diffuse` 在发行数据里永远用不到**（由于上一条：`.rat` 对象恒置 `0x10`，
//!    于是 `CPRMObj::Update` 的 `test al,0x30` 走 `+0x4C` 的动画色而不是 `+0x78` 的常量色）。
//!    它照样解出来，因为**「解出来」和「用它」是两件事**，后者由调用方决定。
//!
//! # 快速上手
//!
//! ```no_run
//! # fn load(_: &str) -> Vec<u8> { Vec::new() }
//! let bytes = load("pqeff00.prm");
//! let prm = fmt_prm::parse(&bytes).expect("合法 .prm");
//! assert_eq!(prm.vertex_count(), 4);
//! // 顶点包围盒 = 全屏 (0,0)-(640,480)；颜色这一层**不知道**，要问 .rat
//! let b = prm.bounds().expect("非空几何");
//! assert_eq!((b.left, b.top, b.right, b.bottom), (0, 0, 640, 480));
//! # let _ = prm.is_additive();
//! ```
//!
//! # 边界
//!
//! * 任何输入都不 panic（所有读取走 `get()`/`checked_*`）；
//! * 坏 magic、头被截断、顶点区被截断、顶点数为 0 —— **四类错误分别报**，
//!   不合并成一句「格式错误」（诊断时「差 8 字节」和「magic 写错」完全是两件事）；
//! * 只读：本 crate 没有编码器，也不写任何文件。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;

/// `.prm` 的四字 magic（`50 52 4D 20`，机器码里是常量 `0x204D5250`）。
pub const PRM_MAGIC: [u8; 4] = *b"PRM ";

/// 固定头长：顶点表从 `0x28` 开始（格式里**没有**版本号/头长字段）。
pub const HEADER_LEN: usize = 0x28;

/// 单个顶点在文件里的字节数：`i32 x, i32 y`（内存里会被展开成 32 字节）。
pub const VERTEX_LEN: usize = 8;

/// `D3DPRIMITIVETYPE` 的 `D3DPT_TRIANGLESTRIP`：发行数据 106/106 都是它。
pub const PRIM_TRIANGLESTRIP: u32 = 5;

/// `state` 的位 0：**隐藏/锁定**（`CGObj::Render` 第一道闸门 `test al,1`）。
pub const STATE_HIDDEN: u32 = 0x0000_0001;

/// `state` 的位 1：**加法混合**（`DESTBLEND = D3DBLEND_ONE`）。
pub const STATE_ADDITIVE: u32 = 0x0000_0002;

/// `state` 的位 4：**diffuse 走 `.rat` 关键帧动画通道**（不是可见性开关）。
///
/// `.prm` **文件**里这一位是 0（`0x01000100 & 0x10 == 0`）；它是 `.rat` 对象那边
/// 的 `+0x28 = 0x3010` 带过来的。列出来是为了让「两个来源 OR 成 flags」这件事可见。
pub const STATE_ANIMATED_DIFFUSE: u32 = 0x0000_0010;

/// `state` 的位 12：**已打开**（`CGObj::Render` 第二道闸门 `test ah,0x10`）。
///
/// `.prm` **文件**里这一位是 0（真的是 0：`0x01000100 & 0x1000 == 0`），
/// 它是 `.rat` 对象在 `Open` 时置上去的。列出来是为了让读者看得见这个闸门的存在。
pub const STATE_OPENED: u32 = 0x0000_1000;

/// 一个解析后的 `.prm`。
///
/// 字段顺序与文件头逐字段对应，字段名也尽量和 SPEC/伪 C 一致（方便对着看）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrmFile {
    /// `0x04` 标志字。**整字 OR 进 `CGObj->flags`**，所以低位的语义与贴图头一致
    /// （bit0 隐藏 / bit1 加法混合 / bit4 动画 diffuse）。
    pub state: u32,
    /// `0x08` 辅助字段（`-> CGObj+0x0C`）。发行数据里是 `0x0000A000`/`0x0000E000` 这类值，
    /// 语义未定 —— 原样保留，不猜。
    pub aux: u32,
    /// `0x0C` 静态回退色（`AARRGGBB`，`-> CGObj+0x78`）。
    ///
    /// 只在合并后的 flags 满足 `flags & 0x30 == 0` 时才会被用到，而发行数据里
    /// `.rat` 对象恒置 `0x10`，所以**实测永不生效**。解出来是为了完整性，不是拿来画。
    pub static_diffuse: u32,
    /// `0x10` `D3DPRIMITIVETYPE`（实测恒 [`PRIM_TRIANGLESTRIP`]）。
    pub prim_type: u32,
    /// `0x18` 矩形 `(left, top, right, bottom)`，**文件里写死的 640×480**。
    ///
    /// 它是图元的包围矩形（`memcpy` 进 `CGObj+0x20..+0x2C`），
    /// 与顶点是**两个独立来源**：本 crate 把它们都解出来、并在
    /// [`PrmFile::bounds`] 里同时给出「顶点实际围出的范围」，
    /// 两者在发行数据里一致，但不假设一定一致。
    pub rect: PrmRect,
    /// `0x28 + 8*i` 顶点表，`(x, y)` 整数（游戏坐标）。
    pub verts: Vec<PrmVertex>,
}

impl PrmFile {
    /// `state & 0x02`：是否加法混合（`DESTBLEND = ONE`）。
    pub const fn is_additive(&self) -> bool {
        self.state & STATE_ADDITIVE != 0
    }

    /// `state & 0x01`：是否隐藏（`CGObj::Render` 的第一道闸门）。
    pub const fn is_hidden(&self) -> bool {
        self.state & STATE_HIDDEN != 0
    }

    /// `state & 0x10`：diffuse 是否走 `.rat` 关键帧通道。
    ///
    /// **不是可见性开关**（SPEC §5）。注意判断的是**文件里那一个字**：
    /// 发行数据里 `.prm` 的 `+0x04` 恒 `0x01000100`，所以这里对真实文件恒为 `false`；
    /// 生效的 `0x10` 由 `.rat` 对象的 `state`（恒 `0x3010`）带来 ——
    /// 合成后才是 `0x01003110`。
    pub const fn is_diffuse_animated(&self) -> bool {
        self.state & STATE_ANIMATED_DIFFUSE != 0
    }

    /// `prim_type` 是否是三角带（唯一的实测取值，也是本 crate 唯一支持的图元类型）。
    pub const fn is_triangle_strip(&self) -> bool {
        self.prim_type == PRIM_TRIANGLESTRIP
    }

    /// 顶点数。
    pub fn vertex_count(&self) -> usize {
        self.verts.len()
    }

    /// 这个文件「应该」有多少字节（`0x28 + 8*N`）。
    ///
    /// 真实载荷恒等于它；比它长的载荷不算错（容器可能有对齐填充），
    /// 但调用方值得知道差值 —— 所以这是个可查的量，而不是一条隐式假设。
    pub fn file_len(&self) -> usize {
        HEADER_LEN + VERTEX_LEN * self.verts.len()
    }

    /// 顶点实际围出的包围盒；顶点为空或退化（宽/高 <= 0）时返回 `None`。
    ///
    /// # 为什么另给一个 `bounds`，而不是直接用 [`PrmFile::rect`]
    ///
    /// `rect` 是**文件里写的一行数据**，`bounds` 是**由真正要提交的顶点算出来的**。
    /// 渲染的是顶点（D3D 只认顶点流），所以合成层必须用 `bounds`；
    /// 若哪天某个 `.prm` 的 `rect` 与顶点不一致，那正是一个该被看见的异常，
    /// 而不是被「反正都是 640×480」掩盖过去。
    pub fn bounds(&self) -> Option<PrmRect> {
        let mut iter = self.verts.iter();
        let first = iter.next()?;
        let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
        for v in iter {
            left = left.min(v.x);
            top = top.min(v.y);
            right = right.max(v.x);
            bottom = bottom.max(v.y);
        }
        let rect = PrmRect {
            left,
            top,
            right,
            bottom,
        };
        if rect.is_empty() {
            None
        } else {
            Some(rect)
        }
    }
}

/// 一个顶点：文件里是 `i32 x, i32 y`（游戏坐标，640×480 体系）。
///
/// 内存里原版会把每个顶点展开成 32 字节（`x@+0 y@+4 z@+8 diffuse@+0x10`），
/// 这里**不**复现那层布局：那是运行时顶点缓冲的事，与文件格式无关。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PrmVertex {
    /// 游戏坐标 X（整数，可越出 0..640）。
    pub x: i32,
    /// 游戏坐标 Y（整数，可越出 0..480）。
    pub y: i32,
}

/// 由四个 `i32` 组成的矩形（`left, top, right, bottom`，**不是**左上角+宽高）。
///
/// 用 `right/bottom` 而不是宽高，是因为文件与 `CGObj+0x20..+0x2C` 就是这个形状 ——
/// 少一次加减就少一处能算错的余地。要宽高用 [`PrmRect::width`] / [`PrmRect::height`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PrmRect {
    /// 左边界
    pub left: i32,
    /// 上边界
    pub top: i32,
    /// 右边界
    pub right: i32,
    /// 下边界
    pub bottom: i32,
}

impl PrmRect {
    /// `right - left`（饱和：被改坏的数据不会溢出回绕）。
    pub const fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    /// `bottom - top`（饱和）。
    pub const fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    /// 宽或高 <= 0（退化矩形，画不出面积）。
    pub const fn is_empty(self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }
}

/// `.prm` 的解析错误。**四类分开报**，不合并成一句「格式错误」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrmError {
    /// 前 4 字节不是 `PRM `。
    BadMagic {
        /// 实际读到的 4 字节。
        got: [u8; 4],
    },
    /// 载荷太短（连 magic / 头都读不全）。
    TooShort {
        /// 至少需要多少字节。
        need: usize,
        /// 实际有多少字节。
        got: usize,
    },
    /// 顶点数为 0：没有图元可画，按畸形数据处理。
    ///
    /// 依据：`size = 0x28 + 8*N`，`N = 0` 意味着文件里一个顶点都没有 ——
    /// `CPRMObj::Open` 会建出一个永远画不出东西的对象。真实数据里 0 例。
    BadVertexCount {
        /// 文件里声明的顶点数。
        count: u32,
    },
    /// 声明的顶点数要的字节数超过了载荷长度（文件被截断）。
    VerticesOutOfRange {
        /// 按声明算出的总长（`0x28 + 8*N`）。
        need: u64,
        /// 实际载荷长度。
        got: usize,
    },
}

impl fmt::Display for PrmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic { got } => write!(
                f,
                ".prm magic 不是 \"PRM \"（实际 {:02X?} = {:?}）",
                got,
                String::from_utf8_lossy(got)
            ),
            Self::TooShort { need, got } => {
                write!(f, ".prm 载荷太短：需要 {need} 字节，只有 {got} 字节")
            }
            Self::BadVertexCount { count } => write!(f, ".prm 顶点数为 {count}（必须 >= 1）"),
            Self::VerticesOutOfRange { need, got } => write!(
                f,
                ".prm 顶点区超出载荷：按声明需要 {need} 字节，只有 {got} 字节"
            ),
        }
    }
}

impl std::error::Error for PrmError {}

/// 前 4 字节是不是 `PRM `（**只判 magic，不解析**）。
///
/// 给「按 magic 分派」的调用方用：贴图走 `fmt-image`，`.rat` 走 `fmt-rat`，
/// `.prm` 走本 crate。不足 4 字节返回 `false`。
pub fn is_prm(data: &[u8]) -> bool {
    data.get(..4) == Some(&PRM_MAGIC[..])
}

/// 解析一个 `.prm` 载荷。
///
/// 校验顺序（同时也是错误优先级）：magic → 头长 → 顶点数非 0 → 顶点区不越界。
/// 先校验再分配：顶点数再大也不会因为「先 `with_capacity` 再说」而吃光内存。
///
/// 载荷比 `0x28 + 8*N` 长**不算错**（容器可能有对齐填充）；
/// 差多少可以用 [`PrmFile::file_len`] 自己算。
pub fn parse(data: &[u8]) -> Result<PrmFile, PrmError> {
    if data.len() < 4 {
        return Err(PrmError::TooShort {
            need: 4,
            got: data.len(),
        });
    }
    let mut magic = [0u8; 4];
    magic.copy_from_slice(&data[..4]);
    if magic != PRM_MAGIC {
        return Err(PrmError::BadMagic { got: magic });
    }
    if data.len() < HEADER_LEN {
        return Err(PrmError::TooShort {
            need: HEADER_LEN,
            got: data.len(),
        });
    }

    let state = read_u32(data, 0x04)?;
    let aux = read_u32(data, 0x08)?;
    let static_diffuse = read_u32(data, 0x0C)?;
    let prim_type = read_u32(data, 0x10)?;
    let count = read_u32(data, 0x14)?;

    if count == 0 {
        return Err(PrmError::BadVertexCount { count });
    }
    // 用 u64 算长度：`count` 是文件里的 u32，`8 * count` 在 usize 上可能溢出。
    let need = HEADER_LEN as u64 + VERTEX_LEN as u64 * u64::from(count);
    if need > data.len() as u64 {
        return Err(PrmError::VerticesOutOfRange {
            need,
            got: data.len(),
        });
    }

    let rect = PrmRect {
        left: read_i32(data, 0x18)?,
        top: read_i32(data, 0x1C)?,
        right: read_i32(data, 0x20)?,
        bottom: read_i32(data, 0x24)?,
    };

    // 走到这里 `count` 已经由「载荷够长」反证过不会大到吃光内存
    let mut verts = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let at = HEADER_LEN + i * VERTEX_LEN;
        verts.push(PrmVertex {
            x: read_i32(data, at)?,
            y: read_i32(data, at + 4)?,
        });
    }

    Ok(PrmFile {
        state,
        aux,
        static_diffuse,
        prim_type,
        rect,
        verts,
    })
}

/// 读一个小端 `u32`；越界报 [`PrmError::TooShort`]（**不 panic**）。
fn read_u32(data: &[u8], offset: usize) -> Result<u32, PrmError> {
    let end = offset.checked_add(4).ok_or(PrmError::TooShort {
        need: usize::MAX,
        got: data.len(),
    })?;
    let bytes = data.get(offset..end).ok_or(PrmError::TooShort {
        need: end,
        got: data.len(),
    })?;
    let mut b = [0u8; 4];
    b.copy_from_slice(bytes);
    Ok(u32::from_le_bytes(b))
}

/// 读一个小端 `i32`；越界报 [`PrmError::TooShort`]（**不 panic**）。
fn read_i32(data: &[u8], offset: usize) -> Result<i32, PrmError> {
    Ok(read_u32(data, offset)? as i32)
}

#[cfg(test)]
mod tests;
