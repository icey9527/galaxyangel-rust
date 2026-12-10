//! `.rat` 场景 / 图层描述表解析。
//!
//! 规格来源：`docs/28-rat格式.md`（每个偏移、每个字段的置信度都写在那份文档里）；
//! 交叉验证工具：`tools/probe_rat.py`（Python 参考实现，958/958 精确到 EOF）。
//!
//! # 这不是图像格式
//!
//! `.rat` **不嵌像素**，它是一张「谁、在哪、什么时候、什么透明度」的描述表：
//!
//! ```text
//! gadat032.pak ──ptscr00.rat──┐
//!                             ├─► 9 个对象记录（名字 + 父子/按钮/旋转中心）
//!                             ├─► 9 条关键帧轨道（tick → 位置/缩放/透明度）
//!                             └─► 名字指向同容器里的 .tbm/.t32（真正的像素）
//! ```
//!
//! 所以本 crate **不取像素、不合成、不碰容器**：入口只收 `&[u8]`，
//! 出口是「对象表 + 轨道」。取像素是 `fmt-hub` + `fmt-image` 的事，
//! 合成是渲染层的事。分层与 `fmt-tbl` / `fmt-image` 一致。
//!
//! # 字节级布局
//!
//! ```text
//! +0x00  char[4]  "RAT "
//! +0x04  u16LE    fps        帧率（958 个样本全是 60）
//! +0x06  u16LE    state16    标志字，反编译只读 bit0
//! +0x08  u32LE    frame      动画总 tick 数
//! +0x0C  u16LE    fade_in
//! +0x0E  u16LE    fade_out   为 0 时引擎用 frame-1 兜底
//! +0x10  u32LE    priority   ⚠ 形状可疑，详见 [`Rat::priority`]
//! +0x14  u32LE    num_objects
//! +0x18  N × 56   对象记录
//! +...   N × (8 + 40 × keyCount)  关键帧轨道（**按对象序号**）
//! ```
//!
//! # EOF 自检是正确性的核心
//!
//! 解析结束时必须 `consumed == data.len()`，否则返回 [`RatError::TrailingBytes`]。
//! 958/958 个真实载荷都能精确解到文件末尾、**零残留字节** —— 这是布局正确的
//! 最强证据。因此本 crate 把「多出来的字节」当**错误**而不是容忍项：
//! 任何偏差都说明字段宽度或顺序理解错了，静默跳过只会让错误延迟到画面上去。
//!
//! # 各字段的置信度（照 docs/28 的约定，不重新拍）
//!
//! | 字段 | 置信度 | 说明 |
//! |---|---|---|
//! | magic / fps / frame / priority / num_objects | **[A]** | 反编译直接读出 |
//! | `state16` | **[A]** 是标志字、只读 bit0；**[C]** 其余各位 | 实测 bit0 置位 68/958 |
//! | `fade_in` / `fade_out` | **[A]** 是被单独读取的 u16；**[C]** 「淡入/淡出」这层语义 | |
//! | 对象 `name` | **[A]** | 被拼到目录前缀后交给 `CGMan::OpenGObj` |
//! | `l_parent` / `l_master` | **[A]** | 反编译的分组 / 复制两个分支 |
//! | `state`（对象） | **[A]** 是标志字；**[C]** 各 bit | 实测 10 种取值，全是 `0x3000` 家族 |
//! | `button_id` | **[A]** `-1` 即非按钮 | 实测按钮组内 1..N 单调 |
//! | `center_x/center_y` | **[A]** 是旋转中心；**[A]** **不是** `w/2` | 见 [`Object::center_x`] |
//! | `pos` / `diffuse` / `stretchX` / `stretchY` / `ptX` / `ptY` | **[A]** | `ptX/ptY` 是**左上角**，几何证明见 docs/28 §5.2 |
//! | `yaw` / `pitch` / `roll` / `sound_id` | **[C]** 名字来自同引擎 Xbox 实现，语义未验证 | |
//!
//! # 快速上手
//!
//! ```no_run
//! use fmt_rat::Rat;
//!
//! # fn load(_: &str) -> Vec<u8> { Vec::new() }
//! let raw = load("ptscr00.rat");
//! let rat = Rat::parse(&raw).expect("合法 RAT");
//! println!("{} 个对象，总长 {} tick", rat.num_objects(), rat.frame);
//!
//! // 标题菜单在 t=65 才让五个按钮全部不透明（docs/28 §6）
//! for (i, obj) in rat.objects().iter().enumerate() {
//!     if let Some(k) = rat.sample(i, 65) {
//!         println!("{} pt=({}, {}) diffuse={:08X}", obj.name, k.pt_x, k.pt_y, k.diffuse);
//!     }
//! }
//! ```
//!
//! # 边界
//!
//! * 畸形输入一律返回 [`RatError`]，**任何路径都不 panic、不会越界读**；
//! * `num_objects` / `keyCount` 先按「数据够不够」校验，再按数据量分配，
//!   所以一个被改坏的巨大计数不会导致天量分配；
//! * 名字里首个 NUL 之后的字节**不参与解析**（实测 4064/6440 条记录那里是残留垃圾，
//!   见 [`Object::name`]），这与 `tools/probe_rat.py` 的行为一致；
//! * 只读：本 crate 没有写出/编码器。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
mod sample;

#[cfg(test)]
mod tests;

pub use error::RatError;
pub use sample::lerp_i32;

/// 魔数 `"RAT "`（小端 u32 读出来是 `0x2054_4152` = 542392658）。
pub const RAT_MAGIC: [u8; 4] = *b"RAT ";

/// 头部长度。0x18 起是对象记录表。
pub const HEADER_LEN: usize = 0x18;

/// 一条对象记录的字节数（32 字节名字 + 6 个 32 位字段）。
pub const OBJECT_LEN: usize = 56;

/// 关键帧轨道头长度（`owner` + `keyCount`）。
pub const TRACK_HEADER_LEN: usize = 8;

/// 一个关键帧的字节数（10 个 32 位字段）。
pub const KEY_LEN: usize = 40;

/// 游戏里 `fps` 的实测值（958/958 都是它），仅用于文档与断言，解析不做限制。
pub const TICKS_PER_SECOND: u16 = 60;

/// 只判 magic、**不做解析**。
///
/// 容器里同时躺着 `.rat` / `.prm` / `.tan` / `.t32` 等好几种 magic，
/// 上层遍历容器时先用这个筛，避免对每个条目都走一遍完整解析。
pub fn is_rat(data: &[u8]) -> bool {
    data.len() >= HEADER_LEN && data[..4] == RAT_MAGIC
}

/// 一个关键帧：某一 tick 上这个对象的完整变换。
///
/// 字段顺序与宽度照 docs/28 §5，**全部小端**。
/// `pos` 与 `diffuse` 是有符号/无符号之别，但其余都是 `i32`——
/// 数值插值时按有符号算，`diffuse` 单独按通道处理（见 [`Rat::sample`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// 时间（tick）。`[A]` 实测轨道内单调递增、首帧几乎总是 0。
    pub pos: i32,
    /// `0xAARRGGBB`。`[A]` `A=0` 表示这一 tick **不可见**（不是「未设置」）。
    ///
    /// 实测 38393 对相邻关键帧里 RGB **从未变化**，只有 A 在变（21794 对），
    /// 所以「淡入淡出」就是 alpha 在跑。仍按通道插值，避免整数值插值造成串位。
    pub diffuse: u32,
    /// 偏航角。`[C]` 名字来自同引擎 Xbox 实现，语义未验证（实测 44821/44833 为 0）。
    pub yaw: i32,
    /// 俯仰角。`[C]` 同上（44825/44833 为 0）。
    pub pitch: i32,
    /// 翻滚角。`[C]` 同上（35419/44833 为 0，另有 45 / -135 / 180 等）。
    pub roll: i32,
    /// 横向缩放**百分比**，100 = 原尺寸。`[A]`
    pub stretch_x: i32,
    /// 纵向缩放**百分比**，100 = 原尺寸。`[A]`
    ///
    /// 实测 1364 个关键帧是 **0**（按钮「压扁」动画的首帧），是真实的 0 倍缩放，
    /// 不是「未设置」。渲染方按 `max(1, h * stretch_y / 100)` 处理即可。
    pub stretch_y: i32,
    /// 音效编号，`-1` = 无。`[C]` 触发时机未验证（44807/44833 为 -1）。
    pub sound_id: i32,
    /// 屏幕 **X 左上角**。`[A]`（几何证明见 docs/28 §5.2：`pt_x + 宽/2 == 320`）
    pub pt_x: i32,
    /// 屏幕 **Y 左上角**。`[A]`
    pub pt_y: i32,
}

impl Key {
    /// 从 40 字节解出一个关键帧。调用方保证长度足够。
    fn decode(b: &[u8]) -> Self {
        Self {
            pos: i32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            diffuse: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            yaw: i32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            pitch: i32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            roll: i32::from_le_bytes([b[16], b[17], b[18], b[19]]),
            stretch_x: i32::from_le_bytes([b[20], b[21], b[22], b[23]]),
            stretch_y: i32::from_le_bytes([b[24], b[25], b[26], b[27]]),
            sound_id: i32::from_le_bytes([b[28], b[29], b[30], b[31]]),
            pt_x: i32::from_le_bytes([b[32], b[33], b[34], b[35]]),
            pt_y: i32::from_le_bytes([b[36], b[37], b[38], b[39]]),
        }
    }

    /// `diffuse` 的 alpha 通道（0 = 这一 tick 不可见）。
    pub const fn alpha(&self) -> u8 {
        (self.diffuse >> 24) as u8
    }

    /// 这一帧是否完全不可见（`A == 0`）。
    ///
    /// 标题菜单的按钮在淡入前全是 `0x00FFFFFF`，用这个判断比比 `diffuse == 0` 可靠
    /// （黑底特效的 `diffuse` 是 `0x00000000`，RGB 部分为 0 但同样不可见）。
    pub const fn is_invisible(&self) -> bool {
        self.alpha() == 0
    }
}

/// 一条对象记录：用哪个贴图、挂在哪、是不是按钮、旋转中心在哪。
///
/// 注意这里**没有宽高**：宽高要去贴图头里取（`fmt_image::Header`）。
/// `center_x/center_y` 是**纹理局部坐标**，不是屏幕坐标；屏幕位置在关键帧的
/// `pt_x/pt_y` 里。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// 贴图文件名，例如 `ptbase.tbm`（首个 NUL 之前的部分）。
    ///
    /// `[A]` 会被拼到目录前缀后面交给 `CGMan::OpenGObj`，所以它确实是
    /// 同容器里的另一个条目名，不是内部块名。
    ///
    /// ⚠ **`docs/28` §4 写的「NUL 补齐」与实测不符**：6440 条记录里
    /// **4064 条**在首个 NUL 之后仍有非零字节，形状像残留的指针/堆垃圾
    /// （如 `00 a2 06 55 83 00 00 00 00 a2 04 50 04 00 00 00`）。
    /// 因为 RAT 仍能精确解到 EOF，这 32 字节确实只是名字字段，
    /// 所以解析在**首个 NUL 处截断**、忽略尾部（与 `probe_rat.py` 一致），
    /// 不把它当错误。
    ///
    /// 实测名字都是纯 ASCII 小写（例外：`pfeff00.PRM`、`Chbase06b.t32` 这类大写），
    /// 长度 9–13 字符，没有子目录分隔符。这里按 Latin-1 逐字节映射成 `String`，
    /// 保证任何字节都不丢。
    pub name: String,
    /// 父 / 分组对象索引，`-1` = 无父。`[A]`
    ///
    /// 反编译里它走的是**分组**分支：把本对象挂进父对象所在的组并给组计数 +1，
    /// **不复制像素、也不共享关键帧**。实测 554/6440 个对象有父，且索引恒在范围内。
    pub l_parent: i32,
    /// 复制源对象索引，`-1` = 按名字打开。`[A]`
    ///
    /// 反编译：`l_master != -1` 时走 `CGMan::CopyGObj(obj_list[l_master])`，
    /// 即**复用另一个对象的像素**（`pkchap01.tbm` 的 4 个副本就是这样）。
    /// 实测 3220/6440 个对象带 master，且索引恒在范围内。
    pub l_master: i32,
    /// 标志字。`[A]` 是标志字；`[C]` 各 bit 语义。
    ///
    /// 实测 10 种取值，全在 `0x3000` 家族：
    /// `0x3000`(1824) `0x3004`(1872) `0x300C`(1344) `0x3010`(106) `0x3008`(520)
    /// `0x3003`(404) `0x3002`(220) `0x3001`(130) `0x300D`(4) `0x3009`(16)。
    /// `docs/28` §4.2 只列了其中 6 种，实测多出 `0x3004/0x3008/0x3009/0x300C/0x300D`。
    pub state: u32,
    /// 按钮编号，`-1` = 不是按钮。`[A]`
    ///
    /// 实测 624/6440 个对象是按钮，同一张 RAT 内从 1 起单调递增
    /// （`ptscr00` 的 5 个按钮是 1..5，`pqscr00` 的 5 个是 91..95）。
    pub button_id: i32,
    /// 旋转中心 X（**纹理局部坐标**）。`[A]`
    ///
    /// ⚠ **这是逐对象手写的值，不能自己算 `宽/2`**。
    /// 全量 6332 个可测对象里 5449 个恰好等于 `宽/2`，另外 **883 个是刻意偏移**：
    /// `pteff03.t32` 600×132 → `(320,240)`（而不是 `(300,66)`）、
    /// `pveff00.t32` 960×128 → `(400,0)`、`pbp301i.t32` 21×21 → `(12,12)`。
    /// 分组子对象更明显：`pobtn01.t32` 68×25 抄的是父对象 `pobase.tbm` 的 `(320,240)`。
    /// 所以解码器必须原样读出来用。
    pub center_x: i32,
    /// 旋转中心 Y。见 [`Object::center_x`]。
    pub center_y: i32,
    /// 轨道头里的 `owner` 字段。`[A]` 是对象索引。
    ///
    /// 实测 **958/958 个载荷里恒等于对象序号**，但本 crate 仍原样保存它：
    /// 万一某个变体不相等，上层能看出来，而不是被解析器悄悄「修好」。
    pub track_owner: u32,
    /// 关键帧，按 `pos` 升序（实测 6440/6440 成立，且无重复 `pos`）。
    pub keys: Vec<Key>,
}

impl Object {
    /// 贴图扩展名（小写），例如 `"tbm"` / `"t32"` / `"prm"` / `"tan"`。
    ///
    /// 名字里没有点时为 `None`。实测 `.prm`(30 个名字) 与 `.tan`(2 个) **不是贴图**
    /// 而是特效参数，上层据此跳过它们即可 —— 本 crate 不猜。
    pub fn extension(&self) -> Option<String> {
        self.name
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
    }

    /// 不插值地取「tick `t` 时生效的那一帧」的下标（即最后一个 `pos <= t` 的帧）。
    ///
    /// 与 `tools/probe_rat.py` 的 `key_at()` 完全一致：`t` 早于首帧时返回 `0`。
    pub fn key_index_at(&self, t: i64) -> Option<usize> {
        if self.keys.is_empty() {
            return None;
        }
        // keys 按 pos 升序，partition_point 找出第一个 pos > t 的位置。
        // 减一是为了回到「pos <= t 的最后一个」，即当前所处的关键帧。
        // 用 saturating_sub：t 早于首帧时 partition_point 返回 0，
        // 此时应停在 key[0]（与 probe_rat.py 的 key_at() 行为一致）。
        let i = self
            .keys
            .partition_point(|k| i64::from(k.pos) <= t)
            .saturating_sub(1);
        Some(i)
    }
}

/// 解析后的一张 RAT 场景。
///
/// 借用了输入里的**名字与关键帧的值**（都复制成自有数据），因此 `Rat` 不携带生命周期，
/// 可以先解析再丢掉原始字节 —— 一张 RAT 最大也就几 KB（实测最大 5008 字节），
/// 关键帧最多个位数 KB，复制完全不成问题，换来的是调用方不必纠结借用的生命周期。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rat {
    /// 帧率（`0x04`）。`[A]` 反编译 `this[43] = 1000 / fps`；958/958 是 60。
    ///
    /// 畸形数据里可能是 0，本 crate 不做除法，见 [`Rat::millis_per_frame`]。
    pub fps: u16,
    /// 标志字（`0x06`）。`[A]` 是标志字、反编译只读 bit0（实测置位 68/958）；
    /// `[C]` 其余 15 位用途未知 —— 所以这里**原样保留 16 位**。
    pub state16: u16,
    /// 动画总 tick 数（`0x08`）。`[A]`
    pub frame: u32,
    /// 淡入时长（tick，`0x0C`）。`[A]` 被单独读取；`[C]` 「淡入」这层语义。
    pub fade_in: u16,
    /// 淡出时长（tick，`0x0E`）。`[A]` **0 时引擎用 `frame - 1` 兜底**（反编译证据），
    /// `[C]` 「淡出」这层语义。注意：958 个真实样本里**没有一个**是 0，
    /// 所以那条兜底分支只有反编译证据、没有数据证据 —— 见 [`Rat::end_tick`]。
    pub fade_out: u16,
    /// 优先级（`0x10`）。`[A]` 反编译存进 `this[3]`。
    ///
    /// ⚠ **值形状可疑，本 crate 只原样保留，不假装它是普通优先级**。
    /// 958 个样本全部落在低 16 位（高 16 位恒为 0），共 37 种取值，
    /// 例如 `0x1521`(242 次)、`0x1601`(118)、`0x1506`(110)、`0x7201`、
    /// `0x8202`、`0xDA01`、`0xE101`、`0x1111`、`0x0411`…
    ///
    /// 直觉上它像「两个字节各带一位标志」的复合量（低字节实测有 12 种取值：
    /// 00/01/02/06/11/12/16/21/31/51/61/81），但**没有任何证据支持**，
    /// 所以不做拆位、不做枚举、不参与排序。`docs/22` 里记过「priority 不能用于排序」。
    pub priority: u32,
    objects: Vec<Object>,
}

impl Rat {
    /// 解析一张 RAT。
    ///
    /// **严格**：解析完必须正好到 EOF，多一个字节都算错（[`RatError::TrailingBytes`]）。
    /// 958/958 个真实载荷都精确命中，所以这条检查是可依赖的正确性保证，
    /// 不是过度防御。
    ///
    /// 不会 panic：所有长度都先用 `checked_*` 算，再按数据量分配。
    pub fn parse(data: &[u8]) -> Result<Self, RatError> {
        if data.len() < HEADER_LEN {
            return Err(RatError::TooShort {
                need: HEADER_LEN,
                got: data.len(),
            });
        }
        let magic: [u8; 4] = [data[0], data[1], data[2], data[3]];
        if magic != RAT_MAGIC {
            return Err(RatError::BadMagic(magic));
        }

        let fps = u16::from_le_bytes([data[0x04], data[0x05]]);
        let state16 = u16::from_le_bytes([data[0x06], data[0x07]]);
        let frame = u32::from_le_bytes([data[0x08], data[0x09], data[0x0A], data[0x0B]]);
        let fade_in = u16::from_le_bytes([data[0x0C], data[0x0D]]);
        let fade_out = u16::from_le_bytes([data[0x0E], data[0x0F]]);
        let priority = u32::from_le_bytes([data[0x10], data[0x11], data[0x12], data[0x13]]);
        let num_objects = u32::from_le_bytes([data[0x14], data[0x15], data[0x16], data[0x17]]);

        // 对象表：先证明数据够，再按数据量分配（防止被改坏的巨大计数导致天量分配）
        let table_len = u64::from(num_objects) * OBJECT_LEN as u64;
        let table_end = HEADER_LEN as u64 + table_len;
        if table_end > data.len() as u64 {
            return Err(RatError::ObjectTablePastEof {
                count: num_objects,
                need: table_end,
                got: data.len(),
            });
        }
        let num_objects_usize = num_objects as usize;

        let mut objects = Vec::with_capacity(num_objects_usize);
        for i in 0..num_objects_usize {
            let at = HEADER_LEN + i * OBJECT_LEN;
            let rec = &data[at..at + OBJECT_LEN];
            objects.push(Object {
                name: decode_name(&rec[..32]),
                l_parent: i32::from_le_bytes([rec[32], rec[33], rec[34], rec[35]]),
                l_master: i32::from_le_bytes([rec[36], rec[37], rec[38], rec[39]]),
                state: u32::from_le_bytes([rec[40], rec[41], rec[42], rec[43]]),
                button_id: i32::from_le_bytes([rec[44], rec[45], rec[46], rec[47]]),
                center_x: i32::from_le_bytes([rec[48], rec[49], rec[50], rec[51]]),
                center_y: i32::from_le_bytes([rec[52], rec[53], rec[54], rec[55]]),
                track_owner: 0,
                keys: Vec::new(),
            });
        }

        // 关键帧轨道：**按对象序号**依次排列（不按 l_parent 归组）
        let mut off = table_end as usize;
        for (i, obj) in objects.iter_mut().enumerate() {
            let head_end = off + TRACK_HEADER_LEN;
            if head_end > data.len() {
                return Err(RatError::TrackHeaderPastEof {
                    index: i,
                    at: off as u64,
                    got: data.len(),
                });
            }
            let owner =
                u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            let key_count =
                u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]]);
            off = head_end;

            let keys_len = u64::from(key_count) * KEY_LEN as u64;
            let keys_end = off as u64 + keys_len;
            if keys_end > data.len() as u64 {
                return Err(RatError::KeysPastEof {
                    index: i,
                    count: key_count,
                    need: keys_end,
                    got: data.len(),
                });
            }
            let key_count = key_count as usize;
            let mut keys = Vec::with_capacity(key_count);
            for k in 0..key_count {
                let at = off + k * KEY_LEN;
                keys.push(Key::decode(&data[at..at + KEY_LEN]));
            }
            off += keys_len as usize;

            obj.track_owner = owner;
            obj.keys = keys;
        }

        // ★ EOF 自检：958/958 精确命中，任何偏差都是 bug
        if off != data.len() {
            return Err(RatError::TrailingBytes {
                consumed: off as u64,
                len: data.len(),
            });
        }

        Ok(Self {
            fps,
            state16,
            frame,
            fade_in,
            fade_out,
            priority,
            objects,
        })
    }

    /// 对象表。
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// 对象个数（= 头部 `0x14`）。
    pub fn num_objects(&self) -> usize {
        self.objects.len()
    }

    /// 解析实际消耗的字节数。永远等于输入长度（否则解析就失败了）。
    pub fn parsed_len(&self) -> usize {
        let tracks: usize = self
            .objects
            .iter()
            .map(|o| TRACK_HEADER_LEN + o.keys.len() * KEY_LEN)
            .sum();
        HEADER_LEN + self.objects.len() * OBJECT_LEN + tracks
    }

    /// 按对象名（忽略大小写）查序号。重名时返回第一个。
    pub fn object_index(&self, name: &str) -> Option<usize> {
        self.objects
            .iter()
            .position(|o| o.name.eq_ignore_ascii_case(name))
    }

    /// 场景的结束 tick：`fade_out` 非 0 就是它，为 0 就用 `frame - 1`。
    ///
    /// 这就是反编译里的兜底逻辑（`if (!v8) this[39] = v7 - 1;`）。
    /// `frame == 0` 的畸形数据返回 0，不 panic。
    ///
    /// # ⚠ 它**不是**「`.rat` 自己停住的那一帧」
    ///
    /// 机器码（`Iks2DGrp.dll` `CGRatObj::Update` = `sub_62094A10`，`0x62094C2B`）里
    /// `+0x9C`（= `fade_out`）只是 **effect 播放头在「淡出段」里的上限**：
    /// 播放头走到它时对象调 `Show(0)` 隐藏（`0x62094BD4`）。
    /// 「显示中停住的那一帧」是 [`Rat::rest_tick`]（= `fade_in`）。
    ///
    /// 所以本 crate 的两个 tick 各有各的用处，别混：
    /// * 标题/过场这类「播到底」的场景 → [`Rat::end_tick`]
    /// * ADV 里 `\RatShow` 之后的静止画面 → [`Rat::rest_tick`]
    pub fn end_tick(&self) -> u32 {
        if self.fade_out != 0 {
            u32::from(self.fade_out)
        } else {
            self.frame.saturating_sub(1)
        }
    }

    /// 静止帧 tick：`fade_in` —— effect 播放头**钳住并冻结**的那一帧。
    ///
    /// # 机器码依据（`Iks2DGrp.dll` `sub_62094A10`）
    ///
    /// ```asm
    /// ; 0x62094BA6：bit1（正在淡入）置位时
    /// mov  edx, [esi+0A0h]   ; effect 播放头
    /// mov  ecx, [esi+98h]    ; ★ +0x98 = fade_in（装载时从 .rat 头 0x0C 拷来）
    /// add  edx, edi          ; + 本帧 tick 数
    /// cmp  edx, ecx
    /// jl   loc_62094C2B      ; 还没到 → 继续推进
    /// or   al, 4             ; 到点 → 置 bit2（下一帧转成 bit3「冻结」）
    /// mov  [esi+0A0h], ecx   ; ★ 播放头钳在 fade_in
    /// ```
    ///
    /// `0x62094D00..0x62094D32` 再把 bit2 换成 bit3 + `PostMessage(0x4845)`
    /// （`RAT_EFFECT_FINISHED`）；`0x62094A8B` 处 `test byte [esi+7Ch],8 / jz`
    /// 说明 bit3 置位后**整段 effect 播放头逻辑被跳过** —— 也就是
    /// `state & 8 == 0` 的对象从这一刻起**不再采样关键帧**，值冻在 `fade_in`。
    ///
    /// 【数据现状】全部 958 个 `.rat` 载荷里 `fade_in <= end_tick`（958/958，
    /// 实测脚本 `_tmp/fix-rat/fade_ranges.py`），所以这个值不会越过淡出段上限。
    pub fn rest_tick(&self) -> u32 {
        u32::from(self.fade_in)
    }

    /// 每帧毫秒数（反编译：`1000 / fps`）。
    ///
    /// `fps == 0` 时返回 `None`：原版在这里会除零，本 crate 不复制这个崩溃。
    pub fn millis_per_frame(&self) -> Option<u32> {
        if self.fps == 0 {
            None
        } else {
            Some(1000 / u32::from(self.fps))
        }
    }

    /// tick → 毫秒（`tick * 1000 / fps`，`fps` 来自 `0x04`）。
    ///
    /// `fps == 0` 时返回 `None`。用 u64 算，不会溢出。
    pub fn tick_to_millis(&self, tick: u32) -> Option<u64> {
        let fps = u32::from(self.fps);
        if fps == 0 {
            return None;
        }
        Some(u64::from(tick) * 1000 / u64::from(fps))
    }

    /// 所有关键帧数（诊断 / 统计用）。
    pub fn total_keys(&self) -> usize {
        self.objects.iter().map(|o| o.keys.len()).sum()
    }
}

/// 名字字段：取首个 NUL 之前的部分，按 Latin-1 映射成 `String`。
///
/// 不做「尾部必须是 NUL」的校验：实测 4064/6440 条记录那里有残留垃圾
/// （见 [`Object::name`] 的说明），当错误处理会误杀 63% 的真实数据。
/// 32 字节里一个 NUL 都没有时按整段算（真实数据里没出现过）。
fn decode_name(field: &[u8]) -> String {
    let end = field.iter().position(|&b| b == 0).unwrap_or(field.len());
    field[..end].iter().map(|&b| b as char).collect()
}
