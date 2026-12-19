//! 舰内游走（`map`，director type 5）M4：淡变相位 + 真解码（docs/147）。
//!
//! 原版依据（`reverse/ida_pseudo/GA_chs_window.c`）：
//!
//! | 原版 | 伪 C 行 | 本移植 |
//! |---|---|---|
//! | `0x40ED80` 建窗 | 11888-12328 | `open` 读 map.tbl + Face.tbl + Bg.tbl + 图头 |
//! | `0x410CA0` phase0 载块 | 13162-13261 | `sprites()` 每帧按当前块派生（底图/按钮/PLACE/MINIFACE/小人/文字） |
//! | `0x402130` 按钮四态 | 797-907 | [`MapButton::visible_sprites`]（focused/disabled/flags 位） |
//! | `0x402670/0x4026E0` 焦点环 | 1096-1156 | `move_focus`：**全部未 `&4` 按钮**（含 0..3 换块按钮） |
//! | `0x4115F0` COM/脸/说话人 | 13565-13698 | `displayed_text` / `displayed_face`（focus<4 → 该块块级说明；None → 当前块说明） |
//! | `0x411480` MINIFACE | 13521-13561 | `FaceTable` → `MapRole::Face` |
//! | `0x411970` PLACE 图 | 13702-13737 | `PlaceTable` → `MapRole::Place` |
//! | `0x411E80` CHARA 小人 | 13885-14051 | `MapRole::Character`（`1004+100*v7+row` 坐标） |
//! | `0x4110C0` 换块 | 13326-13355 | `switch_block`：`block=结果`、重筛行、focus=None、state[3]=block |
//! | `0x410AF0` 输入 | 13006-13048 | `handle` / `handle_tab` |
//!
//! # M4：淡变相位（原版机器码证据见 docs/147）
//! * `0x410CA0` 建块 → `sub_4121F0(100)` → `0x411250(this, 1, ms, 0, 0)`：所有对象
//!   `SetEffect(effect=1, ms=100)` = alpha 0→满，**线性 100ms**（不是全屏黑幕/.prm）。
//! * `sub_6208E910`（对象效果 tick）每帧 `elapsed += min(dt, 17)`，`alpha = from + elapsed*(to-from)/duration`；
//!   到满时 `PostMessage(0x4845, obj)`。`sub_411060` 只认哨兵对象 `this+4692`（= `MAP:BASE` = `PMBASE.TBM`）：
//!   phase 1 → 2（`sub_401CB0` 按钮管理器 1→2、`sub_410BE0(this,1)` 显示全部/文字层）。
//! * 确认（`sub_4029F0` 状态 3→5 / 鼠标 3→4→5）后 `0x410CA0` 置 phase 3 并 `0x411250(this, 2, ms,0,0)` = 100ms
//!   淡出到 alpha 0；哨兵完成 → phase 4；下一帧 `sub_4110C0` 派发：结果 ≤3 换块（=0 重建 → 再次淡入），
//!   ≥4 写 28B 并请求 ADV。
//! * 首个 `sub_410CA0` 之前 `0x40ED80` 末尾 `sub_410BE0(this, 0)` 把全部对象设为不可见；`SetEffect` 自己把对象
//!   标回可见并从 alpha 0 起淡。4400 组里索引 3..7（说话人 + 三行 COM 等）在 `0x411250` 里是 `Show(0)`：
//!   淡入/淡出期间不画文字层，只有淡入完成（Armed）才显示。
//! * Esc 菜单前原版**没有**淡出（`sub_412290` 直接开菜单），我方同样直接 `Menu`；
//!   非 Armed 的 Esc 按原版置 `this+4416` 锁存，phase 2 第一帧消费 → `Menu`（M5）；
//! * 按钮 flags/状态机（M5）：`&1` 矩形前缀、`&0x10` 禁用保留常态图、`&0x40` 按下时播点击音、
//!   `&0x80` 静音、`0x80000000` 隐藏、pressed 4/5/6（**不换图**，焦点跟随鼠标、拖出取消）、
//!   `sub_402DB0` 悬停/点击音经 `drain_sounds()` 交宿主 `SysSfx`、`4417` BGM 淡出等待、
//!   `*(game+776)+8==0` → 1ms 过渡；
//!   按钮管理器 `sub_402AE0` 对各按钮状态图的逐对象 SetEffect 细节未逐位还原 → 统一用全局淡变 alpha。
//! * PMBASE.TBM 是 `TBM ` colorBits=16：旧默认 `A1R5G5B5` 把 bit15 当 alpha（305303/307200 透明，
//!   红网格全丢）；原版是 `D3DFMT_R5G6B5`（`Tbm16Layout::Rgb565`，无 alpha）→ 地图解图显式用
//!   `decode_with(DecodeOptions { tbm16: Tbm16Layout::Rgb565 })`（M5 按 docs/154 跟随原版）。
//!
//! # 仍未做
//! * `0x1CC` 快照：`CHARxx` 的 `Wxx` 值无法解析（M3）→ 只画纯数字 CHAR（tbi_01）；
//! * `P_xx`：`sub_40FE80` 格式已读清，但实测 10 张 tbi 表都没有 `P_xx` 键（失败关闭保留）；
//! * ~~`PtCanClick` 的逐像素对象命中仍是图头矩形近似~~ → **docs/164 已按原版还原**：
//!   `CGMan::PtCanClick`（0x62088A00）遍历全部可见对象（`sprites()`，priority 升序插入 → 逆序测试），
//!   对象 flags = 图头 `status & 0xD02`：`0x100` 可点击 / `0x400` 查 1-bit alpha 掩码 /
//!   `0x800`（且非可点击）穿透。矩形外或掩码透明像素 → 继续向下；命中可点击对象 → 按
//!   `100+i` / `200+i` / `400+i` 反查按钮下标（`300+i` 槽不匹配）；命中「不可点击、非穿透、
//!   不透明」对象 → 整体 NULL（挡住下方按钮）。TBM（`CGTbmObj::PtCanClick`）从不查掩码 → 整矩形阻挡。
//!   左键按下/松开分别是独立语义事件 `PointerDown`/`PointerUp`（`0x4023F0`/`0x4024B0`），
//!   松开时 `Click` 只给其它界面、地图闸门丢弃。
//! * 地图 BGM 播放器（`this+16`）未移植 → `bgm_playing` 恒 false，`4417` BGM 淡出分支只就绪未触发
//!   （见 `docs/156`；本项已由 task `p20-map-bgm` 更新，此行为旧 M4 遗留文字）。

pub mod table;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use fmt_font::render::Canvas;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;
use crate::speakers::SpeakerNames;

pub use table::{BlockDef, EventRow, FaceTable, GameClock, MapButton, MapTable, PlaceTable, TbiTable};

/// docs/170：`MapScene::open_with_snapshot` 的分段耗时（**只读诊断，仅测试构建**）。
///
/// 无 GPU 的 debug bench 用 `last_open_profile()` 取最近一次 `open*` 的拆解：
/// 读表 / tbi / 说话人表 / 辅助表 / 76 个图头（`read_path + Header::parse` + 命中掩码解码）/
/// BGM 表 / 收尾。间隔是 `Instant::now()` 的墙钟毫秒；`#[cfg(test)]` 之外字段不参与生产逻辑。
#[cfg(test)]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MapOpenProfile {
    pub map_table_ms: f64,
    pub tbi_read_ms: f64,
    pub speakers_ms: f64,
    pub tbi_parse_ms: f64,
    pub aux_tables_ms: f64,
    pub headers_ms: f64,
    /// `need()` 实际走到 `read_path` 的图数（含缺失的可选图）。
    pub header_reads: usize,
    /// `need()` 命中进程级图头缓存的次数（docs/170）。
    pub header_cache_hits: usize,
    /// 为命中掩码解码的贴图数。
    pub mask_decodes: usize,
    /// `need()` 里 `assets.read_path` 的累计耗时（debug；含失败）。
    pub header_read_ms: f64,
    /// `need()` 里为命中掩码 `Surface::decode` 的累计耗时（debug）。
    pub mask_decode_ms: f64,
    /// `read_path` 失败的图数（可选图缺失 → 跳过）。
    pub missing_reads: usize,
    pub bgm_ms: f64,
    pub tail_ms: f64,
    pub total_ms: f64,
}

#[cfg(test)]
thread_local! {
    static LAST_OPEN_PROFILE: std::cell::RefCell<Option<MapOpenProfile>> =
        const { std::cell::RefCell::new(None) };
}

/// docs/170：最近一次 `open*` 的分段耗时（bench 用；仅测试构建）。
#[cfg(test)]
pub(crate) fn last_open_profile() -> Option<MapOpenProfile> {
    LAST_OPEN_PROFILE.with(|p| *p.borrow())
}

/// 一次输入后地图给出的「下一步请求」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapOutcome {
    /// 地图继续在屏。
    None,
    /// Esc：请宿主打开暂停菜单（原版 `0x412290` 写 `{16,3,1,7}`）。
    Menu,
    /// 选中一条有效事件：宿主应写 28B 状态并请求 ADV `{1,1,1,0}`。
    Selected {
        /// tbi 的 `ID` → `id.tbl` 的 `ID_%04d`。
        script_id: u32,
        /// 当前块（0..3，= state[3]）。
        block: u32,
        /// 事件号 = 块内行号（0..N-1；原版 `state[5]`）。
        event: u32,
    },
}

/// 精灵的语义角色（测试/诊断用；层序只看 [`MapSprite::priority`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapRole {
    Base,
    Window,
    /// `Bg.tbl [PLACE]` 的地名标题图（`0x411970`，177×15）。
    Place,
    /// `Face.tbl [MINIFACE]` 的脸（`0x411480`，102×120）。
    Face,
    /// 按钮组的一员（`1xx/2xx/3xx/4xx` 可能同帧各一张；看 `resource` 区分）。
    Button(usize),
    Clock(u8),
    /// `0x411E80` 的角色小人（row = 事件行，slot = CHAR01..06 的 0..5）。
    Character { row: usize, slot: usize },
}

/// 计划里的一个精灵（还没有 TextureId）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSprite {
    pub resource: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// 图像头 `+0x08`（`CGObj` 的绘制优先级；数值小先画）。
    pub priority: u32,
    /// 图像头 `+0x04` 的 `status & 0x02`：原版 `CGObj::Render`（`Iks2DGrp` `0x6208DBA0`）
    /// 按 `flags & 2` 把 `D3DRS_DESTBLEND` 切成 `ONE`（加法混合）。实测 map 资源里
    /// **21 张 `*f.t32` 悬停图**（`PMPB*_..f.t32`，`status=01000502`）带这一位；
    /// M2 的 `gpu_sprites` 没把 `additive` 传给 `SpriteDraw` → 悬停高亮被画成普通 alpha（docs/143）。
    pub additive: bool,
    /// 当前相位下的绘制 alpha（`SpriteDraw.alpha`）：淡入 `0→255`、淡出 `255→0`、Armed = 255；
    /// 原版 `sub_6208E910` 给每个对象算的 `+0x46` 当前 alpha（线性插值，整数除法）。
    pub alpha: u8,
    pub role: MapRole,
}

/// `0x410CA0` 的子相位（原版 `this+4400`）：
/// 0/1 = 建块后淡入（`FadeIn`），2 = 可交互（`Armed`），3 = 淡出（`FadeOut`），4 = 派发（`Dispatch`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPhase {
    /// `0x411250(this, 1, 100, 0, 0)`：alpha 0 → 满，`MAP_FADE_MS` 毫秒；`handle` 不收输入。
    FadeIn,
    /// 原版 phase 2（按钮管理器状态 3）：可交互；18501 到达后 `sub_410BE0(this, 1)` 显示文字层。
    Armed,
    /// `0x411250(this, 2, 100, 0, 0)`：alpha 满 → 0；`handle` 不收输入。
    FadeOut,
    /// 原版 phase 4：淡出完成后的下一帧（`sub_4110C0`）派发：换块并重新淡入 / 发出事件请求。
    Dispatch,
}

/// 淡出结束后要派发的结果（`sub_4110C0` 的 `result <= 3` 与 `>= 4` 两路）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPending {
    /// 换到该块（`sub_4110C0` 置 `subphase=0` → 重建 → 再淡入）。
    Block(u32),
    /// 选事件：写 28B 并请求 ADV（`MapOutcome::Selected` 在淡出完成后才给出）。
    Event {
        script_id: u32,
        block: u32,
        event: u32,
    },
}

/// 按钮管理器状态（原版 `this[13]`，`sub_401CB0/401CD0/4023F0/4024B0/4029F0/402750`）：
///
/// * `Idle(1)`：`sub_401C80` 停用 / 刚构造；`sub_401440` 建完是状态 1；
/// * `Ready(2)`：`0x411060`（18501 淡入完成）调 `sub_401CB0` 1→2；下一帧 `sub_401CD0` 才 2→3；
/// * `Armed(3)`：可悬停/点击/键盘；`handle` 只在这个状态收确认/导航；
/// * `Pressed(4)`：鼠标按下（`sub_4023F0`，`SetCapture`）——焦点仍跟随鼠标（`sub_401CD0` case 4）；
/// * `Released(5)`：鼠标松开且仍在有效按钮上（`sub_4024B0`）/ 键盘 Enter（`sub_4029F0`）置 5；
/// * `Clicked(6)`：下一次 `sub_401CD0` case 5 → 6；`0x410CA0` 只在 `this[13]==6 && sub_401DF0()!=-1` 时
///   进 phase 3（`0x410D42`）。**pressed 4/5/6 不切换按钮贴图**（`sub_402130` 只看 flags 与焦点）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapButtonState {
    Idle = 1,
    Ready = 2,
    Armed = 3,
    Pressed = 4,
    Released = 5,
    Clicked = 6,
}

/// `sub_402DB0(this, a2)` 的两个系统音（`PlaySysSE` 的底层）：
/// * `a2=0` → `GetStrFromIdx(0)` = `ga_syssnd.idx[GA_SYSSOUND]` 第 0 条 = `ses_0001.wav`
///   → [`SysSfx::play_hover`](crate::audio::sys_sfx::SysSfx::play_hover)；
/// * `a2=1` → 第 1 条 = `ses_0003.wav`
///   → [`SysSfx::play_confirm`](crate::audio::sys_sfx::SysSfx::play_confirm)。
///
/// 地图状态机只排队，不直接持有音频设备（宿主 `AdvScene` 从 `drain_sounds()` 取出并用 `SysSfx` 播）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapSound {
    Hover,
    Confirm,
}

/// 原版 `sub_4121F0(100)`：淡变 100ms（配置项 `*(game+776)+8 == 0` — GAS1 `unknown_00[2]`
/// / `skip_transitions` — 时退化为 1ms，见 [`MapScene::set_skip_transitions`]；默认 100）。
pub const MAP_FADE_MS: u32 = 100;
/// 原版 `sub_6208E910`：`if (a2 >= 17) a2 = 17` —— 单帧 dt 上限 17ms（≥ `ceil(100/17)=6` 帧完成）。
pub const MAP_FADE_DT_CAP_MS: u32 = 17;
/// 原版 `0x410D95..0x410DA5`：选事件时若 BGM 在播，`sub_403540(this+16, sub_4121F0(200))`
/// 给 BGM 做 200ms 淡出（`config[2]==0` → `sub_4121F0` 返回 1ms）；`this+4417=1` 时 phase 4
/// 等 `0x4741`（CDS fade-out 完成消息）再 `sub_4110C0` 派发。
pub const MAP_BGM_FADE_MS: u32 = 200;

/// 图像头里对排布有用的字段（`T32/TBM` 头 `+0x08` priority、`+0x0C/+0x10` pos）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImageRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    priority: u32,
    /// `Header::status & 0x02`（加法混合）。
    additive: bool,
    /// 原版对象 flags `0x100`（`CGMan::SetClickMode(hObj, 1, 0)` / `.t32` 头 `status & 0x100`）：
    /// 可点击。`PtCanClick` 命中后返回 3（对象句柄）而非 1（阻挡）。
    clickable: bool,
    /// 原版对象 flags `0x400`：命中时查 1-bit alpha 掩码（`[obj+0xBC]`）。
    alpha_hit: bool,
    /// 原版对象 flags `0x800`：不可点击时穿透（`PtCanClick` 返回 0 继续向下）。
    /// 载荷：loader `0x620981B0` 把头 `+0x04` 的 `status & 0xD02` 或进对象 flags。
    pass_through: bool,
}

/// 原版 `CGTexObj::PtCanClick`（`Iks2DGrp` `0x62098C70`）用的 1-bit alpha 命中掩码。
///
/// 机器码/伪 C（`0x620981B0` `.t32` loader + `0x62098C70` 命中）：
/// * 只有对象 flags `& 0x400` 置位时才在 `PtInRect` 之后查掩码 `[obj+0xBC]`；
/// * 掩码按**画布宽** `x + y * width` 行主序打包成 32 位字（`div(index, 32)` 的 quot/rem）；
/// * 位 = 1 表示该像素在源数据里 alpha 非零（`T32 ` 取 BGRA 第 4 字节 != 0；`T32` 4444 取高半字节；
///   1555 取 bit15）。半透明（alpha 1..254）同样算不透明，不是按 128 阈值。
///
/// 我方用 `fmt_image::Surface::decode`（已按原版像素格式解码成 RGBA8）的 `alpha != 0`
/// 生成同一张位图；`Surface` 的 tile 合成 / 画布坐标与原版 loader 的掩码写位一一对应。
#[derive(Debug, Clone, PartialEq, Eq)]
struct AlphaMask {
    width: u32,
    height: u32,
    /// 行主序 `x + y*width`；bit=1 → 不透明。
    bits: Vec<u64>,
}

impl AlphaMask {
    fn from_surface(surface: &fmt_image::Surface) -> Self {
        let w = surface.width as usize;
        let h = surface.height as usize;
        let mut bits = vec![0u64; (w * h + 63) / 64];
        for (i, px) in surface.pixels.chunks_exact(4).enumerate() {
            if px[3] != 0 {
                bits[i / 64] |= 1u64 << (i % 64);
            }
        }
        Self {
            width: surface.width,
            height: surface.height,
            bits,
        }
    }

    /// 画布坐标 `(x, y)` 处是否不透明（越界 = 透明）。
    fn opaque(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return false;
        }
        let i = y as usize * self.width as usize + x as usize;
        (self.bits[i / 64] >> (i % 64)) & 1 != 0
    }
}

/// map 用的资源位深套。原版 `0x40ED80` 按 `*(game+776)+12 == 32` 选
/// `TEX32` / `TEX16`（`ga_base.tbl` 的 `[TEX32]/[TEX16]`：`MAP → Map.tbl / Map16.tbl`、
/// `BG → Bg.tbl / Bg16.tbl`、`FACE → Face.tbl / Face16.tbl`）。
///
/// 我方全局资源索引固定 TEX32（`resource_index.rs`），所以 `MapScene::open` 默认用
/// TEX32；只有 TEX32 的表/资源打不开时才**数据探测**回退到 TEX16（`D:\ga\Dat` 两套都在，
/// 用户截图是 16-bit 日文素材 → 用户环境需要 TEX16）。测试可显式用 [`MapScene::open_with`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapAssetSet {
    Tex32,
    Tex16,
}

impl MapAssetSet {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Tex32 => "TEX32",
            Self::Tex16 => "TEX16",
        }
    }
    /// `map.tbl` 的候选文件名（大小写两种写法都试）。
    fn map_table_names(self) -> &'static [&'static str] {
        match self {
            Self::Tex32 => &["map.tbl", "Map.tbl"],
            Self::Tex16 => &["Map16.tbl", "map16.tbl"],
        }
    }
    fn face_table_name(self) -> &'static str {
        match self {
            Self::Tex32 => "Face.tbl",
            Self::Tex16 => "Face16.tbl",
        }
    }
    fn place_table_name(self) -> &'static str {
        match self {
            Self::Tex32 => "Bg.tbl",
            Self::Tex16 => "Bg16.tbl",
        }
    }
}

/// 0x1CC 快照（`game+776+172`，460 B）里地图真正会读的字段。
///
/// 原版 `sub_40FF90` 对 `CHAR01..06` 的解析（伪 C 12814-12828，机器码
/// `0x4104F6..0x410570`）：值首字符是 `'0'..'9'` → `atoi`；否则取
/// **快照 +328+4*slot 的 dword 低字节**。快照 +328..+368 这 10 个 dword 是
/// VM 的 `w004..w013`（`sub_420460` `\Exit` 捕获，伪 C 25260-25261；
/// `sub_41D340` ADV 退出捕获；`sub_41C250` ADV Init 恢复，伪 C 22587），
/// 所以 `CHAR01..06` 的回落值 = `w004..w009` 的低 8 位。真实 tbi 里
/// `W02..W06` 恒等于槽号 `W{slot}`（126 处，无一例外），也就是「取该槽的角色」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MapSnapshot {
    /// 快照 +328..+352 六个 dword（= `w004..w009`）的低字节，按 CHAR 槽 1..6 排列。
    pub char_slots: [u8; 6],
    /// 快照 +352 的 dword 低 16 位（= VM `w010`）：地图 BGM 的 `adv_sound.tbl`
    /// `[ADV_BGM]` ordinal key（`sub_40ED80` @ 0x40EF3A..0x40EF70：`mov eax,[esp+0x294]`
    /// = 0x1CC 快照 +0x160 = `w010`，`and eax,0xffff` 后交给 `GetStrFromIdx`）。
    /// `0` = 无 BGM（原版缓存 `this+4678` 初值也是 0 → 不发任何播放命令）。
    pub bgm_id: u16,
}

/// 地图 BGM（原版 `this+16` = `*(game+820)` 共享 BGM 包装）要宿主执行的动作。
///
/// 状态机只排队，不持有音频设备 —— 与 [`MapSound`] 同一分工：宿主 `AdvScene`
/// 从 [`MapScene::drain_bgm_ops`] 取出，落到 `AdvDriver` 的
/// `audio::adv_audio::ChannelSet`（与 ADV `\Bgm` 共用一个 BGM 槽，对应原版
/// `app+820` 的唯一 wave 句柄）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapBgmOp {
    /// `sub_4033B0(B, this+4418)` + `sub_403420(B, 1, 0, 0)`：循环、无淡入。
    /// `id` = `w010`（`ADV_BGM` key），`file` = 查表得到的 wav 名；
    /// `fade_out_ms` = 以后 `setfadeout` 的时长（`sub_4121F0(200)` → 200，关动画 1）。
    Play {
        id: u32,
        file: String,
        fade_out_ms: u32,
    },
    /// `sub_403540(B, sub_4121F0(200))`：选事件且 BGM 在播 → 开始淡出。
    /// 宿主应立即 `stop_bgm()`（通道按 `Play::fade_out_ms` 在后台淡出）。
    FadeOut { ms: u32 },
    /// `0x4741` 淡出完成 → `sub_403490` StopWave + `sub_4034B0` CloseWave。
    Stop,
}

/// 原版 `ga_base.tbl BASE:ADV_SND` → `adv_sound.tbl`；BGM 段名 `ADV_BGM`。
const MAP_BGM_TABLE: &str = "adv_sound.tbl";
const MAP_BGM_SECTION: &str = "ADV_BGM";

/// 原版 `0x40ED80` 12001-12003：`GetStrFromIdx(adv_sound.tbl[ADV_BGM], w010 & 0xFFFF)`。
///
/// 真实数据：`41 → BGM_A20.wav`、`26 → BGM_A07.wav`（`ADV_BGM` 是 ordinal 段，
/// key 存在 `Entry::key`，value 为拉丁 1 文件名）。id 0 / 表缺失 / 无此条 → `None`。
///
/// docs/170：整张 `adv_sound.tbl` 的 `ADV_BGM` 映射按 `Assets::dir()` 进程级缓存；
/// 同一取值顺序保持「第一条 `name.is_none()` 且 key 相等、value 非空的条目胜出」
/// （`entry().or_insert()` 只在空槽写入非空值）。
fn resolve_map_bgm_file(assets: &Assets, id: u16) -> Option<String> {
    if id == 0 {
        return None;
    }
    let dir_key = assets.dir().to_string_lossy().to_ascii_lowercase();
    let mut guard = lock_cache(map_bgm_cache());
    if let Some(map) = guard.get(&dir_key) {
        return map.get(&id).cloned();
    }
    let raw = assets.read_path(MAP_BGM_TABLE).ok()?;
    let tbl = fmt_tbl::Iidx::parse(&raw).ok()?;
    let mut map: HashMap<u16, String> = HashMap::new();
    for e in tbl.entries_in(MAP_BGM_SECTION) {
        if e.name.is_some() {
            continue;
        }
        let Ok(key) = u16::try_from(e.key) else { continue };
        let s = e.value_latin1();
        if !s.is_empty() {
            map.entry(key).or_insert(s);
        }
    }
    let found = map.get(&id).cloned();
    guard.insert(dir_key, Arc::new(map));
    found
}

/// docs/170：进程级地图静态缓存。清一色**只读静态资源**（原版数据容器约定只读），
/// 键 = `Assets::dir()`（小写）+ 资源名 / 位深套 / tbi_no，因此同一数据目录的不同
/// `Assets` 实例（每次 `Assets::open_default()`）共享；临时目录测试彼此隔离。
///
/// 背景（docs/170 §1）：`open` 的 `need()` 对 **150 个名字**逐个 `read_path`（整文件解压）
/// + `Header::parse`，debug 实测 **724–966ms**（其中 read_path 864ms）。图头与解析后的表
/// 跨 `MapScene` 复用后，再进地图（选完事件回 ADV 再 `\Exit(1)`、读档、同进程再次开图）
/// 的 `open` 只剩查表 + clone。
///
/// **只缓存确定性结果**：读取失败 / 解析失败也按原错误文本缓存（相同目录重复 open 仍得到
/// 逐字相同的错误/跳过语义，缺失的可选图不再每次重试 40+ 个容器的查找）；`header_reads`
/// 只统计真正走到 `read_path` 的次数，命中缓存的计入 `header_cache_hits`。
fn lock_cache<T>(m: &'static Mutex<T>) -> MutexGuard<'static, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// `need()` 里一张图的图头结果（缓存值；`ImageRect` / `AlphaMask` 都是纯数据）。
#[derive(Debug, Clone)]
enum CachedMask {
    /// 不需要命中掩码（无 `0x400` / TBM / 可点击且穿透）。
    NotNeeded,
    /// 掩码已建（`open` 时 clone 一份进 MapScene —— `AlphaMask` 约 w*h/8 字节）。
    Ready(AlphaMask),
    /// 需要但 `tex_cache` 解码失败：保存原因，每次 open 仍打印同一句 eprintln（旧行为）。
    DecodeFailed(String),
}

#[derive(Debug, Clone)]
enum CachedHeader {
    Ready { rect: ImageRect, mask: CachedMask },
    /// `read_path` 失败（原始 `{e}`）：`required` 时旧文案 `读不到资源 {name}：{e}`，否则跳过。
    ReadFailed(String),
    /// `Header::parse` 失败（原始 `{e}`）：旧实现无论 required 与否都返回 Err。
    ParseFailed(String),
}

fn map_header_cache() -> &'static Mutex<HashMap<String, CachedHeader>> {
    static C: OnceLock<Mutex<HashMap<String, CachedHeader>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn map_table_cache() -> &'static Mutex<HashMap<String, MapTable>> {
    static C: OnceLock<Mutex<HashMap<String, MapTable>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn face_table_cache() -> &'static Mutex<HashMap<String, FaceTable>> {
    static C: OnceLock<Mutex<HashMap<String, FaceTable>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn place_table_cache() -> &'static Mutex<HashMap<String, PlaceTable>> {
    static C: OnceLock<Mutex<HashMap<String, PlaceTable>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn speaker_cache() -> &'static Mutex<HashMap<String, Arc<SpeakerNames>>> {
    static C: OnceLock<Mutex<HashMap<String, Arc<SpeakerNames>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn tbi_cache() -> &'static Mutex<HashMap<String, Arc<TbiTable>>> {
    static C: OnceLock<Mutex<HashMap<String, Arc<TbiTable>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}
fn map_bgm_cache() -> &'static Mutex<HashMap<String, Arc<HashMap<u16, String>>>> {
    static C: OnceLock<Mutex<HashMap<String, Arc<HashMap<u16, String>>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

/// docs/170：`open` 里每张图 `Header::parse` 只需要前面一小段（`T32` 偏移表在 0x20、
/// `TBM` 在 0x28，加 `parts * 4` 字节偏移表；常规 parts=1..4 → ≤44 字节）。
/// 取 512 字节足够；更长的偏移表（parts > ~110）在 `Header::parse` 失败后回退全量读，
/// 失败语义与旧实现一致。
const MAP_HEADER_PREFIX_MAX: usize = 512;

/// 读 `map.tbl`/`Map16.tbl` 并解析（进程级缓存；失败不缓存 → 每次仍按旧路径报错）。
fn load_map_table_cached(assets: &Assets, dir_key: &str, set: MapAssetSet) -> Result<MapTable, String> {
    let key = format!("{dir_key}|{}", set.label());
    if let Some(t) = lock_cache(map_table_cache()).get(&key) {
        return Ok(t.clone());
    }
    let raw = read_map_table(assets, set)?;
    let parsed = MapTable::parse(&raw)?;
    lock_cache(map_table_cache()).insert(key, parsed.clone());
    Ok(parsed)
}

fn load_face_table_cached(assets: &Assets, dir_key: &str, set: MapAssetSet) -> FaceTable {
    let key = format!("{dir_key}|{}", set.label());
    if let Some(t) = lock_cache(face_table_cache()).get(&key) {
        return t.clone();
    }
    let parsed = assets
        .read_path(set.face_table_name())
        .or_else(|_| {
            if set == MapAssetSet::Tex32 {
                assets.read_path("face.tbl")
            } else {
                Err(String::from("no lower-case TEX16 face table"))
            }
        })
        .ok()
        .and_then(|b| FaceTable::parse(&b).ok())
        .unwrap_or_default();
    lock_cache(face_table_cache()).insert(key, parsed.clone());
    parsed
}

fn load_place_table_cached(assets: &Assets, dir_key: &str, set: MapAssetSet) -> PlaceTable {
    let key = format!("{dir_key}|{}", set.label());
    if let Some(t) = lock_cache(place_table_cache()).get(&key) {
        return t.clone();
    }
    let parsed = assets
        .read_path(set.place_table_name())
        .or_else(|_| {
            if set == MapAssetSet::Tex32 {
                assets.read_path("bg.tbl")
            } else {
                Err(String::from("no lower-case TEX16 bg table"))
            }
        })
        .ok()
        .and_then(|b| PlaceTable::parse(&b).ok())
        .unwrap_or_default();
    lock_cache(place_table_cache()).insert(key, parsed.clone());
    parsed
}

/// `adv_sys.tbl [SPEAKER]` 解析结果（进程级缓存；失败 → `None` 不缓存，与旧路径一致）。
fn load_speakers_cached(assets: &Assets, dir_key: &str) -> Option<Arc<SpeakerNames>> {
    if let Some(s) = lock_cache(speaker_cache()).get(dir_key) {
        return Some(Arc::clone(s));
    }
    let parsed = assets
        .read_path("adv_sys.tbl")
        .ok()
        .and_then(|b| SpeakerNames::parse(&b).ok())?;
    let arc = Arc::new(parsed);
    // docs/178：与 `load_tbi_cached` 同型的并发先查后插竞态（并行测试暴露）——
    // 两个线程都 miss 后各 parse 一份，后插者覆盖先插者、先插者却返回自己的 Arc ⇒
    // `Arc::ptr_eq(&a.speakers,&b.speakers)` 偶发失败。第二次检查与 insert 放同一把锁内，
    // 后到者直接拿到权威 Arc。
    let mut cache = lock_cache(speaker_cache());
    if let Some(s) = cache.get(dir_key) {
        return Some(Arc::clone(s));
    }
    cache.insert(dir_key.to_string(), Arc::clone(&arc));
    Some(arc)
}

/// `tbi_%02d.tbl` 解析结果（键 = dir + tbi_no；解析依赖的 SPEAKER 表只随目录变）。
/// 失败不缓存（每次仍给出原来的 `Err(String)`）。
fn load_tbi_cached(
    assets: &Assets,
    dir_key: &str,
    tbi_no: u32,
    speakers: Option<&SpeakerNames>,
) -> Result<Arc<TbiTable>, String> {
    let key = format!("{dir_key}|{tbi_no}");
    if let Some(t) = lock_cache(tbi_cache()).get(&key) {
        return Ok(Arc::clone(t));
    }
    let tbi_name = TbiTable::file_name(tbi_no);
    let tbi_raw = assets
        .read_path(&tbi_name)
        .map_err(|e| format!("读不到 {tbi_name}（state[0]={tbi_no}）：{e}"))?;
    let parsed = Arc::new(TbiTable::parse(tbi_no, &tbi_raw, speakers)?);
    // docs/177：并发 open 同一 tbi（并行测试/未来后台）时**先查后插必须在同一把锁内**：
    // 否则两个线程都 miss → 都 parse → 后插者的 Arc 覆盖前者，先插线程却返回自己的
    // `parsed` ⇒ 「同 key 的热 open 复用同一份 Arc」不成立（真机单线程也有同样语义：
    // 缓存里只应有一份权威 Arc）。现在第二个到达者直接拿到权威 Arc，不再覆盖。
    let mut cache = lock_cache(tbi_cache());
    if let Some(t) = cache.get(&key) {
        return Ok(Arc::clone(t));
    }
    cache.insert(key, Arc::clone(&parsed));
    Ok(parsed)
}

/// 测试/bench 专用：清空所有进程级地图静态缓存（冷/热 open 对照；生产永不调用）。
#[cfg(test)]
pub(crate) fn clear_map_static_caches() {
    lock_cache(map_header_cache()).clear();
    lock_cache(map_table_cache()).clear();
    lock_cache(face_table_cache()).clear();
    lock_cache(place_table_cache()).clear();
    lock_cache(speaker_cache()).clear();
    lock_cache(tbi_cache()).clear();
    lock_cache(map_bgm_cache()).clear();
}

/// docs/170：Armed 空闲期的逐帧预取状态（方案 a：主线程、每帧最多 1 张，不做后台线程）。
///
/// * `Idle`：本轮空闲期还没开始（`needs_tick()` 为真 → 下一次 tick 建队列）；切块后 /
///   菜单返回 / `release_gpu` 之后重新置 Idle（已进 `textures` 的不再重做）。
/// * `Active { decode, upload }`：`decode` = 还没解码的名字（tick 里每帧 CPU decode 1 张进
///   `tex_cache`，随后移入 `upload`）；`upload` = 已解码、等 `gpu_sprites_with` 每帧上传 1 张。
/// * `Done`：本轮预取完成 → `needs_tick()` 不再因此为真（宿主可睡眠，不常驻帧循环）。
#[derive(Debug, Default)]
enum MapPrefetch {
    #[default]
    Idle,
    Active {
        decode: VecDeque<String>,
        upload: VecDeque<String>,
    },
    Done,
}

/// 地图场景（M2）。
pub struct MapScene {
    table: MapTable,
    /// docs/170：跨 MapScene 复用的解析结果（`Arc`；`open` 命中缓存时零解析）。
    tbi: Arc<TbiTable>,
    block: u32,
    clock: GameClock,
    /// 这一份场景是从哪套位深表读出来的（`MapAssetSet::Tex32` / `Tex16`）。
    asset_set: MapAssetSet,
    /// 场景自己的 28B 副本：`[3]` 随 `switch_block` 同步（选择事件时由
    /// `MapOutcome::Selected{block}` 交给 driver 去写 28B，原版 `0x4110C0` 只在那时写存档态）。
    state28: [u32; 7],
    flags: [u8; 256],
    /// `CHARxx = Wxx` 的 0x1CC 快照回落值（`w004..w009` 低字节；见 [`MapSnapshot`]）。
    char_fallback: [u8; 6],
    rows: Vec<Option<EventRow>>,
    /// 按钮管理器当前索引 `this[14]`（0..BTNMAX-1）；原版初始 **-1**（无选中）。
    /// 永远不会指向 `&4` 禁用/空槽按钮。
    focus: Option<usize>,
    /// 鼠标最近一次**命中可交互按钮**的索引（诊断用；= 原版 `this[14]` 的鼠标来源）。
    hover: Option<usize>,
    outcome: MapOutcome,
    /// 原版 `this+4400` 子相位。`open` 之后从 `FadeIn(0ms)` 起步（`0x410CA0` phase0 的
    /// `SetEffect(1, 100)`）；到 `Armed` 才接受输入、才画文字层。
    phase: MapPhase,
    /// 当前淡变已过毫秒（原版每个对象 `+60`；所有对象同时同长 → 一个全局值即可）。
    fade_elapsed_ms: u32,
    /// 淡出完成后要派发的结果（`sub_4110C0`）；仅 `FadeOut`/`Dispatch` 有意义。
    pending: Option<MapPending>,
    /// 按钮管理器 `this[13]`（见 [`MapButtonState`]）。
    manager: MapButtonState,
    /// 最近一次指针位置（原版 `0x401F00` 每帧 `GetCursorPos` 轮询；Armed/Pressed 下焦点跟随它）。
    pointer: Option<(f32, f32)>,
    /// 待宿主播的 `sub_402DB0` 系统音（见 [`MapSound`]）。
    sounds: Vec<MapSound>,
    /// 原版 `this+4416`：Esc 锁存。`0x410AF0` case 27 在任意子相位只写 1；`0x410CA0` 只在 phase 2 消费。
    esc_latched: bool,
    /// 原版 `*(game+776)+8 == 0` → `sub_4121F0(a2)` 返回 1ms（GAS1 `unknown_00[2]`，我方
    /// [`crate::modes::adv::settings::RuntimeConfig::skip_transitions`] 的「关闭动画」）。
    skip_transitions: bool,
    /// 快照 +352 的 `w010` 低 16 位（`ADV_BGM` 的 key；`0` = 不播）。
    bgm_id: u16,
    /// 原版 `this+4418`：`w010` 查 `adv_sound.tbl [ADV_BGM]` 得到的 wav 资源名
    /// （如 `BGM_A20.wav`）。`None` = id 0 / 表里没有这条 → 不播（也不影响菜单返回重播：
    /// 原版重播用的是这条路径，空串时 `sub_4033B0` 返回 0）。
    bgm_file: Option<String>,
    /// 原版配置块 `config[6]`（`*(game+776)+24` = GAS1 `unknown_18`）≠ 0：
    /// **BGM 静音开关**。宿主从 `GasSettings::unknown_18` 同步（[`Self::set_bgm_muted`]）。
    bgm_muted: bool,
    /// 原版 `this+4678` 的等价：Init（`0x40ED80`）时「`w010` 首次查表并决定起播」待做。
    /// 宿主在 map 打开后第一次 [`Self::sync_map_bgm`] 前调 [`Self::begin_initial_bgm`]。
    bgm_init_pending: bool,
    /// 原版 `this+4417` 在「暂停菜单挂起期间」的复用值：Esc（`sub_412290`）写
    /// `4417 = config[6] != 0`（当时是否静音）。菜单关闭后 `sub_412470` 用它判重播。
    esc_bgm_muted: bool,
    /// 暂停菜单挂起中（`on_menu_open` 置位；`on_menu_return` 清）。原版主相位 3。
    in_menu: bool,
    /// 原版 `this+16`（= `*(game+820)` 共享 BGM 包装）是否在播（`sub_403520`）。
    /// 由宿主按真实 `ChannelSet::is_bgm_playing()` 回写，**不是**乐观值：
    /// 没有音频通道 / 打开失败 / 淡出档停了 → false。
    bgm_playing: bool,
    /// 原版 `this+4417`：选事件时给正在播的 BGM `SetFadeOut(200ms)`，淡完前不派发。
    /// `Some(ms)` = 还在等 BGM 淡出（剩余毫秒）；`None` = 4417 为 0。
    bgm_fade_wait_ms: Option<u32>,
    /// 待宿主执行的 BGM 动作（[`MapBgmOp`]；按产生顺序消费）。
    bgm_ops: Vec<MapBgmOp>,
    face_tbl: FaceTable,
    place_tbl: PlaceTable,
    speakers: Option<Arc<SpeakerNames>>,
    /// 所有已读过头的资源（键 = 小写资源名）——**含全部 4 块的**，换块不需要重读。
    rects: BTreeMap<String, ImageRect>,
    /// 原版 `CGTexObj::PtCanClick` 的 1-bit alpha 命中掩码（键 = 小写资源名）。
    /// 只在 `open*` 时对 `status & 0x400` 且可能影响命中结果的图（可点击，或不可点击且不穿透）
    /// 解码一次并常驻（原版在 `OpenGObj` 载入时就建好 `[obj+0xBC]`，不是按需重建）。
    /// 其它图（`0x800` 穿透、纯矩形命中）不建掩码，命中路径直接跳过。
    hit_masks: BTreeMap<String, AlphaMask>,
    /// 已上传的贴图句柄（键 = 小写资源名）。
    textures: BTreeMap<String, TextureId>,
    /// 文字画布贴图（一次一张；焦点/块变化时 `update_texture`）。
    text_tex: Option<TextureId>,
    text_key: Option<TextKey>,
    /// docs/170：Armed 空闲逐帧预取（见 [`MapPrefetch`]）。
    prefetch: MapPrefetch,
}

/// 三行 COM + 说话人（文字层是否需要重画的判据）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TextKey {
    lines: [String; 3],
    speaker: String,
}

impl MapScene {
    /// 从真资产构造。`state28` 是原版 `[save+0x90]` 的 28B（`SaveMirror::head28`），
    /// `clock` 是共享时钟（`AdvDriver::clock`），`flags` 是 `export_save_flags()` 的 256 B 位图。
    ///
    /// `state28[0]` → `tbi_%02d.tbl`；`state28[3]` → 块（取 `map.tbl` 的 `BLOCKNO` 匹配）。
    pub fn open(
        assets: &Assets,
        state28: [u32; 7],
        clock: GameClock,
        flags: &[u8; 256],
    ) -> Result<Self, String> {
        Self::open_snapshot(assets, state28, clock, flags, MapSnapshot::default())
    }

    /// 同 [`Self::open`]，但带上 0x1CC 快照里地图会读的字段（`CHARxx = Wxx` 回落值）。
    pub fn open_snapshot(
        assets: &Assets,
        state28: [u32; 7],
        clock: GameClock,
        flags: &[u8; 256],
        snapshot: MapSnapshot,
    ) -> Result<Self, String> {
        // 默认 TEX32（与全局资源索引一致）。TEX32 打不开而 16-bit 表存在 → 数据探测回退 TEX16。
        match Self::open_with_snapshot(
            assets,
            MapAssetSet::Tex32,
            state28,
            clock,
            flags,
            snapshot,
        ) {
            Ok(m) => Ok(m),
            Err(e32) => {
                if read_map_table(assets, MapAssetSet::Tex16).is_err() {
                    return Err(e32);
                }
                Self::open_with_snapshot(
                    assets,
                    MapAssetSet::Tex16,
                    state28,
                    clock,
                    flags,
                    snapshot,
                )
                    .map_err(|e16| format!("TEX32：{e32}；TEX16 回退也失败：{e16}"))
            }
        }
    }

    /// 同 [`Self::open_snapshot`]，但当前块号强制用 `block`（docs/158）。
    ///
    /// 原版 `sub_40EB70`（map Init）有两条路：
    /// * `request.payload == 0`（`\Exit(1)` 正常进入）：`node+4964 ← state[3]`（`game+776+144`）；
    /// * `request.payload != 0`（读档回到地图：`sub_416030` 读档完成后发
    ///   `{type=snapshot[452], sub=1, stage=1, payload=1}`）：`sub_412600(local←snapshot)`，
    ///   `node+4964 ← local[456]`（快照尾部第二个 dword = 存档里的地图块号），
    ///   **不看** `state[3]`。
    ///
    /// 这里把 `state28[3]` 换成 `block` 再走同一条 open 链：地图的「当前块」字段
    /// 与 `state28[3]` 保持一致（`block()`、事件 `Selected.block` 都取它）。
    pub fn open_snapshot_in_block(
        assets: &Assets,
        state28: [u32; 7],
        block: u32,
        clock: GameClock,
        flags: &[u8; 256],
        snapshot: MapSnapshot,
    ) -> Result<Self, String> {
        let mut s28 = state28;
        s28[3] = block;
        Self::open_snapshot(assets, s28, clock, flags, snapshot)
    }

    /// 指定资源位深套打开（不自动回退）。测试/诊断用；`open` 内部也走这里。
    pub fn open_with(
        assets: &Assets,
        asset_set: MapAssetSet,
        state28: [u32; 7],
        clock: GameClock,
        flags: &[u8; 256],
    ) -> Result<Self, String> {
        Self::open_with_snapshot(assets, asset_set, state28, clock, flags, MapSnapshot::default())
    }

    /// 指定资源位深套 + 0x1CC 快照字段打开（`open_snapshot` 内部走这里）。
    pub fn open_with_snapshot(
        assets: &Assets,
        asset_set: MapAssetSet,
        state28: [u32; 7],
        clock: GameClock,
        flags: &[u8; 256],
        snapshot: MapSnapshot,
    ) -> Result<Self, String> {
        #[cfg(test)]
        let (mut profile, mut t_mark) = (MapOpenProfile::default(), std::time::Instant::now());
        #[cfg(test)]
        macro_rules! lap {
            ($field:ident) => {{
                profile.$field = t_mark.elapsed().as_secs_f64() * 1000.0;
                t_mark = std::time::Instant::now();
            }};
        }
        // docs/170：静态表解析结果进程级缓存（键 = Assets::dir() + 位深套）；失败不缓存。
        let dir_key = assets.dir().to_string_lossy().to_ascii_lowercase();
        let table = load_map_table_cached(assets, &dir_key, asset_set)?;
        #[cfg(test)]
        lap!(map_table_ms);
        let tbi_no = state28[0];
        let speakers = load_speakers_cached(assets, &dir_key);
        #[cfg(test)]
        lap!(speakers_ms);
        // tbi 的读 + 解析都在 load_tbi_cached 里（缓存命中时零读盘/零解析）；
        // 失败信息逐字保持旧文案「读不到 tbi_%02d.tbl（state[0]=…）：…」。
        let tbi = load_tbi_cached(assets, &dir_key, tbi_no, speakers.as_deref())?;
        #[cfg(test)]
        lap!(tbi_parse_ms);
        // `0x40ED80` 的 5 张表：map.tbl(+0) / Face.tbl(+28) / Bg.tbl(+56) / Adv.tbl(+84) /
        // adv_sys.tbl(+112)。地图用到的只有 Face.tbl[MINIFACE] 与 Bg.tbl[PLACE]（都可选）。
        let face_tbl = load_face_table_cached(assets, &dir_key, asset_set);
        let place_tbl = load_place_table_cached(assets, &dir_key, asset_set);
        #[cfg(test)]
        lap!(aux_tables_ms);

        let block = state28[3];
        let block_def = table
            .block(block)
            .ok_or_else(|| format!("map.tbl 没有 BLOCKNO={block} 的块（state[3] 只应 0..3）"))?
            .clone();
        if block_def.base0().is_none() {
            return Err(format!("BLOCK{} 没有 BASE0（底图缺失）", block + 1));
        }

        // 读所有可能用到的图像头（纯数据、无 GPU）。缺一张可选图就跳过；当前块的底图缺失则报错。
        // M2：**把 4 块的资源全读一遍**——换块（0x4110C0 <=3 分支）时原版会重建按钮管理器重载图，
        // 这里表与图头常驻，换块只是切换派生结果。
        let mut rects = BTreeMap::new();
        let mut hit_masks: BTreeMap<String, AlphaMask> = BTreeMap::new();
        let mut need = |name: &str,
                        rects: &mut BTreeMap<String, ImageRect>,
                        hit_masks: &mut BTreeMap<String, AlphaMask>,
                        required: bool|
         -> Result<(), String> {
            if name.is_empty() {
                return Ok(());
            }
            let key = name.to_ascii_lowercase();
            if rects.contains_key(&key) {
                return Ok(());
            }
            // docs/170：进程级图头缓存（键 = dir + 小写名）。命中 → 零读盘零解码；
            // 未命中 → 只读前缀解析图头（非掩码图不再整文件解压）。失败结果同样缓存。
            let cache_key = format!("{dir_key}|{key}");
            let hit = lock_cache(map_header_cache()).get(&cache_key).cloned();
            let entry = if let Some(e) = hit {
                #[cfg(test)]
                {
                    profile.header_cache_hits += 1;
                }
                e
            } else {
                let computed = (|| -> CachedHeader {
                    #[cfg(test)]
                    {
                        profile.header_reads += 1;
                    }
                    #[cfg(test)]
                    let t_read = std::time::Instant::now();
                    let prefix = assets.read_path_prefix(name, MAP_HEADER_PREFIX_MAX);
                    #[cfg(test)]
                    {
                        profile.header_read_ms += t_read.elapsed().as_secs_f64() * 1000.0;
                    }
                    let bytes = match prefix {
                        Ok(b) => b,
                        Err(e) => {
                            #[cfg(test)]
                            {
                                profile.missing_reads += 1;
                            }
                            return CachedHeader::ReadFailed(e);
                        }
                    };
                    // 常规图头（T32/TBM 偏移表 + parts*4）在 512B 前缀内；前缀解析失败
                    // （parts 特别多被截断 / 前缀里就是坏数据）→ 回退全量读，让错误文案与
                    // 旧实现（read_path 整读 + Header::parse）逐字一致。
                    let h = match fmt_image::Header::parse(&bytes) {
                        Ok(h) => h,
                        Err(_) => {
                            #[cfg(test)]
                            let t_full = std::time::Instant::now();
                            let full = assets.read_path(name);
                            #[cfg(test)]
                            {
                                profile.header_read_ms += t_full.elapsed().as_secs_f64() * 1000.0;
                            }
                            let full = match full {
                                Ok(b) => b,
                                Err(e) => {
                                    #[cfg(test)]
                                    {
                                        profile.missing_reads += 1;
                                    }
                                    return CachedHeader::ReadFailed(e);
                                }
                            };
                            match fmt_image::Header::parse(&full) {
                                Ok(h) => h,
                                Err(e) => return CachedHeader::ParseFailed(format!("{e}")),
                            }
                        }
                    };
                    // 原版 `.t32` loader（`0x620981B0`）把文件头 `+0x04` 的 `status & 0xD02` 或进对象 flags：
                    // `0x100` 可点击、`0x400` 查 1-bit alpha 掩码、`0x800` 不可点击时穿透。
                    let clickable = h.status & 0x100 != 0;
                    let alpha_hit = h.status & 0x400 != 0;
                    let pass_through = h.status & 0x800 != 0;
                    // `CGTbmObj::PtCanClick`（`0x6209B5E0`）从不查掩码（只看 rect），TBM 即便带 0x400 也不建。
                    // `!clickable && pass_through` 的对象在 `CGTexObj::PtCanClick` 第一行就返回 0，
                    // 像素无关 → 不建掩码。
                    let needs_mask = alpha_hit && !h.kind.is_tbm() && (clickable || !pass_through);
                    let mask = if needs_mask {
                        #[cfg(test)]
                        {
                            profile.mask_decodes += 1;
                        }
                        #[cfg(test)]
                        let t_mask = std::time::Instant::now();
                        // docs/170：掩码需要像素 → 走 tex_cache 解码一次并留缓存；
                        // 随后 `upload_if_needed` 的 `decode_image_detailed` 命中同一 `Arc`。
                        let decoded =
                            crate::tex_cache::decode_image_detailed(assets, name, map_decode_options());
                        #[cfg(test)]
                        {
                            profile.mask_decode_ms += t_mask.elapsed().as_secs_f64() * 1000.0;
                        }
                        match decoded {
                            Ok(c) => CachedMask::Ready(AlphaMask::from_surface(&c.surface)),
                            Err(e) => CachedMask::DecodeFailed(e.message()),
                        }
                    } else {
                        CachedMask::NotNeeded
                    };
                    CachedHeader::Ready {
                        rect: ImageRect {
                            x: h.pos_x,
                            y: h.pos_y,
                            w: h.width as i32,
                            h: h.height as i32,
                            priority: h.priority,
                            additive: h.status & 0x02 != 0,
                            clickable,
                            alpha_hit,
                            pass_through,
                        },
                        mask,
                    }
                })();
                lock_cache(map_header_cache()).insert(cache_key, computed.clone());
                computed
            };
            match entry {
                CachedHeader::Ready { rect, mask } => {
                    match mask {
                        CachedMask::NotNeeded => {}
                        CachedMask::Ready(m) => {
                            hit_masks.insert(key.clone(), m);
                        }
                        CachedMask::DecodeFailed(e) => {
                            eprintln!("  [地图] 命中掩码 {name} 解码失败（退化为矩形命中）：{e}");
                        }
                    }
                    rects.insert(key, rect);
                    Ok(())
                }
                CachedHeader::ReadFailed(e) => {
                    if required {
                        Err(format!("读不到资源 {name}：{e}"))
                    } else {
                        Ok(())
                    }
                }
                CachedHeader::ParseFailed(e) => Err(format!("资源 {name} 头解析失败：{e}")),
            }
        };
        need(&table.map_base, &mut rects, &mut hit_masks, true)?;
        for (bi, def) in table.blocks.iter().enumerate() {
            let is_current = def.block_no == block;
            for name in &def.bases {
                need(name, &mut rects, &mut hit_masks, is_current)?;
            }
            // 可选：窗口、数字、按钮（含 3xx/4xx）、块级说明的 FACE（实测无）。
            for name in &def.buttons {
                for n in name.sprites.iter().flatten() {
                    need(n, &mut rects, &mut hit_masks, false)?;
                }
            }
        }
        let w = &table.windows;
        for name in [
            w.talk_win.as_str(),
            w.face_win.as_str(),
            w.place_win.as_str(),
            w.time_win.as_str(),
            w.semicolon.as_str(),
        ] {
            need(name, &mut rects, &mut hit_masks, false)?;
        }
        for name in &w.digits {
            need(name, &mut rects, &mut hit_masks, false)?;
        }
        // PLACE（4 块的地名标题图）与所有 MINIFACE（tbi 里出现过的 FACE + 块级 FACE）。
        for b in 0..=3u32 {
            if let Some(name) = place_tbl.resolve(b) {
                let name = name.to_owned();
                need(&name, &mut rects, &mut hit_masks, false)?;
            }
        }
        let mut faces: Vec<u32> = table.blocks.iter().map(|b| b.face).collect();
        faces.extend(tbi.rows.values().map(|r| r.face));
        faces.sort_unstable();
        faces.dedup();
        for f in faces {
            if let Some(name) = face_tbl.resolve(f) {
                let name = name.to_owned();
                need(&name, &mut rects, &mut hit_masks, false)?;
            }
        }
        // CHARA 小人（32×32）：pmchr1_* 在容器里缺失（表里有映射但没有文件）→ 跳过。
        for name in table.chara.values() {
            need(name, &mut rects, &mut hit_masks, false)?;
        }
        #[cfg(test)]
        lap!(headers_ms);

        // `0x40ED80` 12001-12003：`this+4418` = 前缀 + `BASE:BGM` + `ADV_BGM[w010]`；
        // 查表失败/ id 0 时为空串（不播）。
        let bgm_file = resolve_map_bgm_file(assets, snapshot.bgm_id);
        #[cfg(test)]
        lap!(bgm_ms);
        let rows = tbi.active_rows(block, clock.minute_of_day(), flags);
        #[cfg(test)]
        {
            lap!(tail_ms);
            profile.total_ms = t_mark.elapsed().as_secs_f64() * 1000.0
                + profile.map_table_ms
                + profile.tbi_read_ms
                + profile.speakers_ms
                + profile.tbi_parse_ms
                + profile.aux_tables_ms
                + profile.headers_ms
                + profile.bgm_ms
                + profile.tail_ms;
            LAST_OPEN_PROFILE.with(|p| *p.borrow_mut() = Some(profile));
        }
        // docs/170：进场淡入完成后（Armed+Armed）才开始预取；无图头（for_test）直接 Done。
        let prefetch = if rects.is_empty() { MapPrefetch::Done } else { MapPrefetch::Idle };
        Ok(Self {
            table,
            tbi,
            block,
            clock,
            asset_set,
            state28,
            flags: *flags,
            char_fallback: snapshot.char_slots,
            rows,
            // 原版 `0x40FB60` / ctor：`this[4968] = -1`（无选中）→ 初始显示**块级说明**
            //（`0x4115F0(this, block, -1)` 走 `a3 >= BTNMAX` 分支）。
            focus: None,
            hover: None,
            outcome: MapOutcome::None,
            phase: MapPhase::FadeIn,
            fade_elapsed_ms: 0,
            pending: None,
            manager: MapButtonState::Idle,
            pointer: None,
            sounds: Vec::new(),
            esc_latched: false,
            skip_transitions: false,
            bgm_id: snapshot.bgm_id,
            bgm_file: bgm_file.clone(),
            bgm_muted: false,
            bgm_init_pending: bgm_file.is_some(),
            esc_bgm_muted: false,
            in_menu: false,
            bgm_playing: false,
            bgm_fade_wait_ms: None,
            bgm_ops: Vec::new(),
            face_tbl,
            place_tbl,
            speakers,
            rects,
            hit_masks,
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
            prefetch,
        })
    }

    // ── 只读状态（测试/日志） ────────────────────────────────────────────

    pub fn table(&self) -> &MapTable {
        &self.table
    }
    pub fn block(&self) -> u32 {
        self.block
    }
    pub fn block_def(&self) -> Option<&BlockDef> {
        self.table.block(self.block)
    }
    pub fn tbi(&self) -> &TbiTable {
        &self.tbi
    }
    pub fn tbi_no(&self) -> u32 {
        self.tbi.tbi_no
    }
    pub fn clock(&self) -> GameClock {
        self.clock
    }
    /// 这份场景读的是 TEX32 还是 TEX16 表/图（数据探测结果）。
    pub fn asset_set(&self) -> MapAssetSet {
        self.asset_set
    }
    pub fn state28(&self) -> [u32; 7] {
        self.state28
    }
    /// 0x1CC 快照回落值（`w004..w009` 低字节，按 CHAR 槽 1..6）。
    pub fn char_fallback(&self) -> [u8; 6] {
        self.char_fallback
    }
    /// 当前块每行筛出的有效事件（`None` = 空槽/禁用）。
    pub fn rows(&self) -> &[Option<EventRow>] {
        &self.rows
    }
    /// 按钮管理器当前索引（原版 `this[14]`）；`None` = -1（无选中）。
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }
    /// 鼠标最近命中的可交互按钮（诊断用）。
    pub fn hover(&self) -> Option<usize> {
        self.hover
    }
    pub fn outcome(&self) -> &MapOutcome {
        &self.outcome
    }
    /// 子相位（原版 `this+4400`）。
    pub fn phase(&self) -> MapPhase {
        self.phase
    }
    /// 当前淡变已过毫秒（`0..=100`）。
    pub fn fade_elapsed_ms(&self) -> u32 {
        self.fade_elapsed_ms
    }
    /// 淡出结束后要派发的结果（`None` = 无待派发）。
    pub fn pending(&self) -> Option<MapPending> {
        self.pending
    }
    /// 按钮管理器状态（原版 `this[13]`，见 [`MapButtonState`]）。
    pub fn manager_state(&self) -> MapButtonState {
        self.manager
    }
    /// 原版 `this+4416`：淡变期间按下的 Esc 是否已锁存、等 Armed 后第一帧开菜单。
    pub fn esc_latched(&self) -> bool {
        self.esc_latched
    }
    /// 原版 `sub_4121F0` 的 `*(game+776)+8 == 0`（GAS1 `unknown_00[2]` == 0 = 关闭过渡）：
    /// 开启后淡入/淡出与 BGM 淡出都退化为 1ms。
    pub fn skip_transitions(&self) -> bool {
        self.skip_transitions
    }
    /// 设置「跳过过渡」配置（`AdvScene::start_map` 从 `runtime_config.skip_transitions` 传入）。
    pub fn set_skip_transitions(&mut self, skip: bool) {
        self.skip_transitions = skip;
    }
    /// 原版 `this+16` BGM 播放器是否在播（`sub_403520`）。
    /// 宿主按真实 `ChannelSet::is_bgm_playing()` 回写（无音频通道 → false）。
    /// 注意：**不清 `4417` 的淡出等待** —— 原版 4417 只在 `0x4741` 到达时清 0；
    /// 开始淡出后 `IsPlaying` 会先变 false，等待仍要走满 `sub_4121F0(200)` ms。
    pub fn set_bgm_playing(&mut self, playing: bool) {
        self.bgm_playing = playing;
    }
    /// 原版 `this+4417` 是否在等 BGM 淡出（`Some` = 处于等待）。
    pub fn bgm_fade_pending(&self) -> bool {
        self.bgm_fade_wait_ms.is_some()
    }
    /// 快照 +352 的 `w010`（`ADV_BGM` key）。
    pub fn bgm_id(&self) -> u16 {
        self.bgm_id
    }
    /// `this+4418` 解析出的 BGM 资源名（如 `BGM_A20.wav`）；`None` = 不播。
    pub fn bgm_file(&self) -> Option<&str> {
        self.bgm_file.as_deref()
    }
    /// 原版 `sub_403520` 的真实 BGM 在播状态（由宿主回写）。
    pub fn bgm_playing(&self) -> bool {
        self.bgm_playing
    }
    /// 当前 `config[6]`（BGM 静音；`GasSettings::unknown_18 != 0`）。
    pub fn bgm_muted(&self) -> bool {
        self.bgm_muted
    }
    /// 设置 `config[6]`（BGM 静音）。宿主在每帧 sync 与 `apply_runtime_config` 后同步。
    pub fn set_bgm_muted(&mut self, muted: bool) {
        self.bgm_muted = muted;
    }
    /// 当前是否处于「暂停菜单挂起」。
    pub fn in_menu(&self) -> bool {
        self.in_menu
    }
    /// 取出待宿主执行的 BGM 动作（[`MapBgmOp`]）。
    pub fn drain_bgm_ops(&mut self) -> Vec<MapBgmOp> {
        std::mem::take(&mut self.bgm_ops)
    }
    /// 原版 `0x40ED80` 的 BGM 起播决定（Init 一次）：`w010` 查表非空且 `!config[6]`
    /// → 排一个 [`MapBgmOp::Play`]。静音/无曲目 → 什么也不排（但 `this+4418` 路径仍保留，
    /// 供 Esc 静音→菜单取消静音→返回时 `sub_412470` 重播）。
    pub fn begin_initial_bgm(&mut self) {
        if !std::mem::take(&mut self.bgm_init_pending) {
            return;
        }
        if self.bgm_muted {
            return;
        }
        let Some(file) = self.bgm_file.clone() else { return };
        self.bgm_ops.push(MapBgmOp::Play {
            id: u32::from(self.bgm_id),
            file,
            fade_out_ms: self.configured_fade_ms(MAP_BGM_FADE_MS),
        });
    }
    /// 原版 `sub_412290`（Esc → 暂停菜单）：`this+4404/+4408` 存旧相位、`this+4396=3`，
    /// **`this+4417 = config[6] != 0`**（当时是否静音）。**不触碰 BGM 在播句柄**
    /// —— 0x412290..0x41246F 里没有任何 `sub_4034xx` 调用，暂停菜单也不播 BGM。
    pub fn on_menu_open(&mut self, bgm_muted: bool) {
        self.esc_bgm_muted = bgm_muted;
        self.in_menu = true;
        // docs/170：Esc 菜单打开 → 丢弃进行中的预取（已上传的句柄留在 textures 里，
        // 菜单返回后按剩余名字重新建队列；不在菜单里偷偷解码/上传）。
        self.cancel_prefetch();
    }
    /// 原版 `sub_412470`（菜单返回，主相位 3→旧相位）：仅当
    /// `4417 == 1 && config[6] == 0`（Esc 时静音、菜单里取消了静音）时
    /// `sub_4033B0(B, this+4418)` + `sub_403420(B,1,0,0)` **重开 BGM**。
    /// 其它情况（原先在播/仍静音/路径空）什么都不做：在播的 BGM 从 Esc 起就没停过。
    ///
    /// 返回 `true` = 宿主应重播（已排入 `bgm_ops` 一个 Play）。只生效一次（清 `in_menu`）。
    pub fn on_menu_return(&mut self, bgm_muted: bool) -> bool {
        if !self.in_menu {
            return false;
        }
        self.in_menu = false;
        let reopen = self.esc_bgm_muted && !bgm_muted && self.bgm_file.is_some();
        self.esc_bgm_muted = false;
        if reopen {
            let file = self.bgm_file.clone().unwrap_or_default();
            self.bgm_ops.push(MapBgmOp::Play {
                id: u32::from(self.bgm_id),
                file,
                fade_out_ms: self.configured_fade_ms(MAP_BGM_FADE_MS),
            });
        }
        reopen
    }
    /// 取出自上次调用以来 `sub_402DB0` 排队的系统音（宿主用 `SysSfx` 播放）。
    pub fn drain_sounds(&mut self) -> Vec<MapSound> {
        std::mem::take(&mut self.sounds)
    }
    /// Armed（phase 2 **且**按钮管理器状态 3 **且**无未消费结论）才接受输入与选择。
    /// 原版 18501 只把 `this[13]` 1→2，下一帧 `sub_401CD0` 才 2→3（`0x401CB0`/`0x401CD0`）。
    pub fn is_ready(&self) -> bool {
        self.phase == MapPhase::Armed
            && self.manager == MapButtonState::Armed
            && self.outcome == MapOutcome::None
    }
    /// 当前所有淡变对象的 alpha（原版 `sub_6208E910`：`from + elapsed*(to-from)/duration`）。
    /// from/to 以对象基础 alpha 255 计（地图图片资源 `*+0x78` 高字节都是 255）：
    /// * 淡入（effect 1）：`0 → 255`，`elapsed*255/100`；
    /// * 淡出（effect 2）：`255 → 0`，`255 + elapsed*(0-255)/100`（C 的整数除法向 0 截断）；
    /// * Armed：255（已满）；
    /// * Dispatch（原版 phase 4，淡出已到点）：**0** —— 原版 `SetEffect(2)` 到点后对象的
    ///   alpha 就停在 end=0，phase 4 只是等 `sub_4110C0` 派发（有 `4417` 时还要多等 BGM
    ///   淡出，最多 200ms）。旧实现给 Dispatch 返回 255，于是每次换块/选事件都「淡到黑 →
    ///   整屏弹亮一下 → 再黑/再淡入」，这就是用户看到的「不连贯 / 闪一下」。
    ///   证据：`0x411060` phase 3→4 只改子相位；`sub_6208E910` 到点后 `+0x46/current` = end = 0
    ///   （见 docs/147 §2.1、docs/166 §1）。
    pub fn fade_duration_ms(&self) -> u32 {
        self.configured_fade_ms(MAP_FADE_MS)
    }
    /// 原版 `sub_4121F0(a2)`：`config[2]==0` → 1ms；`a2<=1` → 1ms；否则原值。
    fn configured_fade_ms(&self, requested: u32) -> u32 {
        if self.skip_transitions || requested <= 1 {
            1
        } else {
            requested
        }
    }
    pub fn fade_alpha(&self) -> u8 {
        let base: i32 = 255;
        let duration = self.fade_duration_ms();
        let e = self.fade_elapsed_ms.min(duration) as i32;
        let d = duration as i32;
        let a = match self.phase {
            MapPhase::FadeIn => e * base / d,
            MapPhase::FadeOut => base + e * (0 - base) / d,
            MapPhase::Armed => base,
            // phase 4：淡出已完成，对象 alpha 停在 0（`from + elapsed*(to-from)/duration`，elapsed=duration）。
            MapPhase::Dispatch => 0,
        };
        a.clamp(0, 255) as u8
    }

    // ── docs/170：Armed 空闲逐帧预取（方案 a；主线程，无后台线程） ───────────────

    /// 预取允许的帧：地图已 Armed、按钮管理器 Armed、无未消费结论、不在菜单里、
    /// 没有锁存的 Esc。用户按下鼠标（Pressed）或进入淡出/淡入后立刻不再满足 → 预取停，
    /// 输入处理（`handle`）不等待任何预取。
    fn prefetch_allowed(&self) -> bool {
        self.phase == MapPhase::Armed
            && self.manager == MapButtonState::Armed
            && self.outcome == MapOutcome::None
            && !self.in_menu
            && !self.esc_latched
            && self.pending.is_none()
    }

    /// 本轮空闲期的预取队列：其它块（从当前块的下一块起循环）优先，然后所有 `rects`
    /// 里还没进 `textures` 的名字。只取名字，不读盘不解码。
    fn prefetch_queue(&self) -> VecDeque<String> {
        let mut order: Vec<String> = Vec::new();
        let mut add = |name: &str, order: &mut Vec<String>| {
            if name.is_empty() {
                return;
            }
            let key = name.to_ascii_lowercase();
            if self.rects.contains_key(&key)
                && !self.textures.contains_key(&key)
                && !order.contains(&key)
            {
                order.push(key);
            }
        };
        let w = &self.table.windows;
        for step in 1..4u32 {
            let b = (self.block + step) % 4;
            let Some(def) = self.table.block(b) else { continue };
            add(&self.table.map_base, &mut order);
            for name in &def.bases {
                add(name, &mut order);
            }
            for name in [
                w.talk_win.as_str(),
                w.face_win.as_str(),
                w.place_win.as_str(),
                w.time_win.as_str(),
                w.semicolon.as_str(),
            ] {
                add(name, &mut order);
            }
            for name in &w.digits {
                add(name, &mut order);
            }
            if let Some(name) = self.place_tbl.resolve(b) {
                let name = name.to_owned();
                add(&name, &mut order);
            }
            for btn in &def.buttons {
                for name in btn.sprites.iter().flatten() {
                    add(name, &mut order);
                }
            }
            if let Some(name) = self.face_tbl.resolve(def.face) {
                let name = name.to_owned();
                add(&name, &mut order);
            }
            // 小人：该块行里的 CHARA 名任意（按行/快照决定）→ 把 CHARA 表全部值加入兜底。
            for name in self.table.chara.values() {
                add(name, &mut order);
            }
        }
        for key in self.rects.keys() {
            if !self.textures.contains_key(key) && !order.contains(key) {
                order.push(key.clone());
            }
        }
        order.into()
    }

    /// docs/170：Armed 空闲时推进 **CPU 解码** 一步（每帧最多 1 张，进 `tex_cache`）。
    /// [`AdvScene::tick`](crate::modes::adv) 的地图分支在 `tick_ms` 之后调用（宿主有 assets）。
    /// 没有 assets 的测试场景 → 直接 `Done`（不把帧循环挂住）。返回 true = 本步处理了一张。
    pub fn prefetch_cpu_step(&mut self, assets: Option<&Assets>) -> bool {
        if !self.prefetch_allowed() || matches!(self.prefetch, MapPrefetch::Done) {
            return false;
        }
        let Some(assets) = assets else {
            self.prefetch = MapPrefetch::Done;
            return false;
        };
        if matches!(self.prefetch, MapPrefetch::Idle) {
            let queue = self.prefetch_queue();
            if queue.is_empty() {
                self.prefetch = MapPrefetch::Done;
                return false;
            }
            self.prefetch = MapPrefetch::Active {
                decode: queue,
                upload: VecDeque::new(),
            };
        }
        let name = match &mut self.prefetch {
            MapPrefetch::Active { decode, .. } => decode.pop_front(),
            _ => None,
        };
        let Some(name) = name else {
            if self.prefetch_queues_empty() {
                self.prefetch = MapPrefetch::Done;
            }
            return false;
        };
        // 只暖 CPU：GPU 上传在 sprites() 的 `prefetch_upload_step`（每个绘制帧 1 张）。
        let ok = match crate::tex_cache::decode_image_detailed(assets, &name, map_decode_options()) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("  [地图] 预取贴图 {name} 读不到/解码失败：{}", e.message());
                false
            }
        };
        if ok {
            if let MapPrefetch::Active { upload, .. } = &mut self.prefetch {
                upload.push_back(name);
            }
        }
        if self.prefetch_queues_empty() {
            self.prefetch = MapPrefetch::Done;
        }
        ok
    }

    fn prefetch_queues_empty(&self) -> bool {
        match &self.prefetch {
            MapPrefetch::Active { decode, upload } => decode.is_empty() && upload.is_empty(),
            _ => true,
        }
    }

    /// docs/170：每个绘制帧最多上传 1 张「已解码、待上传」的预取贴图（由
    /// [`Self::gpu_sprites_with`] 末尾调用 → 真实 Renderer 走 `upload_cached`，句柄记入
    /// `textures`，`drain_textures` / `release_gpu` 照旧恰好释放一次）。**本帧 `plan` 已在
    /// 调用前算完** → 预取不改变当前可见 sprites / 时序 / alpha。
    fn prefetch_upload_step(
        &mut self,
        assets: Option<&Assets>,
        sink: &mut dyn MapTextureSink,
    ) -> bool {
        if !self.prefetch_allowed() {
            return false;
        }
        let Some(assets) = assets else {
            self.prefetch = MapPrefetch::Done;
            return false;
        };
        let name = match &mut self.prefetch {
            MapPrefetch::Active { upload, .. } => upload.pop_front(),
            _ => return false,
        };
        let Some(name) = name else {
            if self.prefetch_queues_empty() {
                self.prefetch = MapPrefetch::Done;
            }
            return false;
        };
        let _ = self.upload_if_needed(Some(assets), sink, &name);
        if self.prefetch_queues_empty() {
            self.prefetch = MapPrefetch::Done;
        }
        true
    }

    /// docs/170：丢弃进行中的预取状态（Esc 菜单 / 开始淡出 / 切块 / 释放 GPU 时调用）。
    /// 置回 `Idle`：已进 `textures` / `tex_cache` 的结果不丢，下一次回到 Armed+Armed 空闲时
    /// 只对剩余名字重新建队列。`rects` 为空（for_test）→ `Done`。
    pub fn cancel_prefetch(&mut self) {
        self.prefetch = if self.rects.is_empty() {
            MapPrefetch::Done
        } else {
            MapPrefetch::Idle
        };
    }

    /// 诊断：预取是否还没结束（`Idle`/`Active`）。[`Self::needs_tick`] 含此项。
    pub fn prefetch_pending(&self) -> bool {
        matches!(self.prefetch, MapPrefetch::Idle | MapPrefetch::Active { .. })
    }
    /// 测试开关（docs/170）：立即结束本轮预取（置 `Done`）。给**只调用 `tick()`、没有
    /// Renderer/FakeSink 可上传**的旧宿主状态机测试用：让它们保留原来的「Armed+Armed
    /// → 可睡眠」断言；生产宿主不调用（`cfg(test)`）。
    #[cfg(test)]
    pub fn disable_prefetch_for_test(&mut self) {
        self.prefetch = MapPrefetch::Done;
    }
    /// 诊断：已持有（绘制或预取上传）的贴图句柄数（不含文字画布）。
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// 宿主帧循环是否必须继续逐帧推进地图（原版 `0x410A30` 每帧都调 `Update` → `sub_410CA0` +
    /// `CGMan::UpdateObjects(dt*1000)`）。[`AdvScene::busy`](crate::modes::adv) 的地图分支靠它
    /// 决定 `anim.set(...)`：
    ///
    /// * 淡入/淡出/派发等待（含 `4417` BGM 淡出计时）只在 `tick_ms` 里按 `dt` 推进；
    /// * 按钮管理器的 `Ready→Armed`（`sub_401CD0` case 2 的 2→3）、`Released→Clicked`（5→6）
    ///   也只在 `tick_ms` 里发生；
    /// * `Armed` 时锁存的 `4416`（淡入期按下的 Esc）同样要等下一次 `tick_ms` 才消费。
    ///
    /// 旧 `busy()` 只返回 `menu.is_open()` → 地图一淡变帧循环就停在最后一帧半透明上，
    /// 要等下一个键鼠事件（`App::dispatch → request_redraw`）才走一帧 → 用户看到
    /// 「卡在一个变暗的画面 / 切块很卡 / 第一下点击没反应」（docs/166 §1）。
    /// 静止在 `Armed + Armed + 无等待` 的交互态才返回 false（省 CPU；原版常转，我方事件驱动）。
    pub fn needs_tick(&self) -> bool {
        self.phase != MapPhase::Armed
            || self.manager != MapButtonState::Armed
            || self.bgm_fade_wait_ms.is_some()
            || self.esc_latched
            // docs/170：Armed+Armed 空闲期的逐帧预取未完成 → 继续要帧；预取完（Done）
            // 立刻交回 false（宿主 ControlFlow::Wait，不常驻帧循环）。
            || matches!(self.prefetch, MapPrefetch::Idle | MapPrefetch::Active { .. })
    }
    /// 文字层（说话人 + 三行 COM）是否该画：原版 `0x411250` 对 `this+4700` 组索引 3..7 是
    /// `CGMan::Show(obj, 0)`（隐藏），只有淡入完成 `sub_410BE0(this, 1)` 后才显示 → 仅 Armed。
    pub fn text_visible(&self) -> bool {
        self.phase == MapPhase::Armed
    }
    /// 当前块会画的 PLACE 地名图（`0x411970`）。
    pub fn place_resource(&self) -> Option<&str> {
        self.place_tbl.resolve(self.block)
    }
    /// 当前块会画出的 MINIFACE 脸图（`0x411480`，FACE=0 / 缺表 → None）。
    pub fn face_resource(&self) -> Option<&str> {
        self.face_tbl.resolve(self.displayed_face())
    }
    /// 宿主已消费掉本层给的结论（例如 Esc 的 [`MapOutcome::Menu`] 已落到暂停菜单上）：
    /// 回到可继续交互的状态。原版菜单是压栈，关闭后地图的状态机照旧跑（`0x412290`）。
    pub fn clear_outcome(&mut self) {
        self.outcome = MapOutcome::None;
    }
    /// 推进地图主状态（原版 `0x410A30` 每帧：先 `sub_410CA0` 再 `CGMan::UpdateObjects(dt*1000)`）。
    /// 返回这一帧要交给宿主的结论：
    ///
    /// * `FadeIn`：`elapsed += min(dt,17)`；到 100ms（`skip_transitions` 时 1ms）的同一 tick →
    ///   `phase=Armed`、按钮管理器 `1→2`（对应哨兵 `PMBASE.TBM` 的 `18501` → `sub_411060` +
    ///   `sub_401CB0`）；下一次 tick 的 `sub_401CD0` 才 `2→3`（[`Self::is_ready`] 才为 true）；
    /// * `Armed`：先消费 `4416` Esc 锁存（开菜单，返回 `Menu`）；否则轮询按钮管理器：
    ///   `Ready→Armed`；`Armed/Pressed` 用最近指针位置重算悬停；`Released→Clicked` 后
    ///   `0x410CA0` 的 phase 2 判据 `this[13]==6 && sub_401DF0()!=-1` → 换块/选事件进入淡出；
    /// * `FadeOut`：`elapsed += min(dt,17)`；到 100ms → `Dispatch`（原版 phase 3→4）；
    /// * `4417`（BGM 淡出等待，[`Self::bgm_fade_wait_ms`]）**从 `begin_fade_out` 起与画面淡出
    ///   并行计时**、按未截断的 `dt_ms` 递减（原版是 `0x410D95` 在进 phase 3 的同一次 Update 里
    ///   `SetFadeOut(200)`，`0x4741` 到点时若 `phase>=3 && 4417` 就清 4417 + Stop/Close）；
    ///   在 `FadeOut` 期间到点 → 清 4417、排 `Stop`（画面淡出照旧到 100ms 才进 Dispatch）；
    ///   在 `Dispatch` 期间到点 → 清 4417、排 `Stop`、**本次 tick** 直接派发；
    /// * `Dispatch`：`4417` 仍置位 → 不派发（对象 alpha 已是 0）；否则执行 `sub_4110C0`：
    ///   换块 → `FadeIn(0)`；事件 → `outcome=Selected`。
    ///
    /// `dt_ms == 0` 不推进（原版 `sub_6208E910` 开头 `if (!a2) return 0`）；
    /// 单帧上限 17ms 也是原版（`if (a2>=17) v4=17`）—— 120Hz 以上/卡顿都不能让 100ms 少于 6 帧。
    pub fn tick_ms(&mut self, dt_ms: u32) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        // `this+4417`：0x4741 只在 phase >= 3 时被 `0x410A90` 消费。SetFadeOut(200) 在
        // `begin_fade_out`（进 phase 3）里发出 → 计时从那一刻起与画面淡出并行，不等到 Dispatch。
        if let Some(wait) = self.bgm_fade_wait_ms {
            if self.phase == MapPhase::FadeOut || self.phase == MapPhase::Dispatch {
                if dt_ms >= wait {
                    self.bgm_fade_wait_ms = None;
                    // `0x410A90` 的 `0x4741`（BGM 淡出完成）：清 4417 → `sub_403490` StopWave
                    // → `sub_4034B0` CloseWave。
                    self.bgm_playing = false;
                    self.bgm_ops.push(MapBgmOp::Stop);
                } else if dt_ms > 0 {
                    self.bgm_fade_wait_ms = Some(wait - dt_ms);
                }
            }
        }
        if self.phase == MapPhase::Dispatch {
            // 原版 `0x410CA0` 13265-13266：`phase==4 && !4417` 才 `sub_4110C0`。
            // `4417` 仍置位 → 本帧不派发（上面已按 dt 扣过计时）。
            if self.bgm_fade_wait_ms.is_some() {
                return MapOutcome::None;
            }
            self.dispatch_pending();
            return self.outcome.clone();
        }
        if self.phase == MapPhase::Armed {
            // `0x410CA0` 13269-13273：phase 2 先看 `4416`，若锁存 → `sub_412290` 开菜单（不看按钮状态）。
            if self.esc_latched {
                self.esc_latched = false;
                self.outcome = MapOutcome::Menu;
                return self.outcome.clone();
            }
            // `0x410CA0` 13274：`v2 = sub_401CD0(button_mgr)`（按钮状态机/悬停轮询）。
            self.poll_manager();
            return self.outcome.clone();
        }
        if dt_ms == 0 {
            return MapOutcome::None;
        }
        let step = dt_ms.min(MAP_FADE_DT_CAP_MS);
        let duration = self.fade_duration_ms();
        self.fade_elapsed_ms = (self.fade_elapsed_ms + step).min(duration);
        if self.fade_elapsed_ms >= duration {
            self.phase = match self.phase {
                MapPhase::FadeIn => {
                    // 18501 → `sub_411060`：`this[1100]=2` + `sub_401CB0(mgr)` 1→2（下一次轮询才 3）。
                    self.manager = MapButtonState::Ready;
                    MapPhase::Armed
                }
                MapPhase::FadeOut => MapPhase::Dispatch,
                other => other,
            };
        }
        self.outcome.clone()
    }

    /// 按钮管理器 `sub_401CD0` 的状态机推进（在 phase 2 每帧 Update 开头由 `0x410CA0` 调用）：
    ///
    /// | `this[13]` | 动作 |
    /// |---|---|
    /// | 2 | `sub_4020D0(1)`；`this[13]=3`；返回 `this[14]` |
    /// | 3/4 | 轮询 `sub_401F00`；焦点变化才改 `this[14]`、`sub_4020D0(1)`、非 `&0x80` 播 `sub_402DB0(0)` |
    /// | 5 | `this[13]=6` |
    /// | 6 | 不动（返回 `this[14]`） |
    ///
    /// 随后 `0x410CA0` 13279：`this[13]==6 && sub_401DF0()!=-1` → phase 3 淡出。
    fn poll_manager(&mut self) {
        match self.manager {
            MapButtonState::Idle => return,
            MapButtonState::Ready => {
                self.manager = MapButtonState::Armed;
                return;
            }
            MapButtonState::Armed | MapButtonState::Pressed => {
                self.poll_hover_from_pointer();
                return;
            }
            MapButtonState::Released => {
                self.manager = MapButtonState::Clicked;
            }
            MapButtonState::Clicked => {}
        }
        // state 6：`sub_401DF0`：focus 有效且非 &4 → 返回 focus；否则 -1。
        if let Some(i) = self.focus {
            if self.is_enabled(i) {
                if i < 4 {
                    self.begin_fade_out(MapPending::Block(i as u32));
                } else {
                    let _ = self.select(i);
                }
                return;
            }
        }
        // 合法路径不会以状态 6 + 无效焦点到达（sub_4024B0/4029F0 已拒绝）；恢复可交互避免卡死。
        self.manager = MapButtonState::Armed;
    }

    /// 原版 `0x401CD0` case 3/4 的 `sub_401F00` 轮询（每帧按当前鼠标位置重算命中的可交互按钮）。
    fn poll_hover_from_pointer(&mut self) {
        let Some((x, y)) = self.pointer else { return };
        let hit = self.hit_button(x, y);
        self.hover = hit;
        if hit == self.focus {
            return;
        }
        self.focus = hit;
        if let Some(i) = hit {
            if self.is_enabled(i) && !self.button_sfx_muted(i) {
                self.sounds.push(MapSound::Hover);
            }
        }
    }

    fn button_sfx_muted(&self, i: usize) -> bool {
        self.block_def()
            .and_then(|d| d.buttons.get(i))
            .is_none_or(|b| b.is_sfx_muted_by_flag())
    }

    fn button_plays_click_on_down(&self, i: usize) -> bool {
        self.block_def()
            .and_then(|d| d.buttons.get(i))
            .is_some_and(|b| b.plays_click_on_mouse_down())
    }

    /// 键盘换焦点后 `sub_402750` 的悬停音：焦点有效、非 `&4`、非 `&0x80` → `sub_4022DB0(this, 0)`。
    fn keyboard_hover_sound(&mut self) {
        if let Some(i) = self.focus {
            if self.is_enabled(i) && !self.button_sfx_muted(i) {
                self.sounds.push(MapSound::Hover);
            }
        }
    }

    /// 淡出完成后下一帧的 `sub_4110C0`（phase 4 且 `this+4417 == 0` 时调用）。
    fn dispatch_pending(&mut self) {
        match self.pending.take() {
            Some(MapPending::Block(b)) => {
                self.apply_block(b);
                // `sub_4110C0` 置子相位 0 → 下一次 Update 重建 → `phase=1` + `0x411250(1, 100)`。
                self.phase = MapPhase::FadeIn;
                self.fade_elapsed_ms = 0;
                self.manager = MapButtonState::Idle;
            }
            Some(MapPending::Event {
                script_id,
                block,
                event,
            }) => {
                self.phase = MapPhase::Armed;
                self.manager = MapButtonState::Armed;
                self.outcome = MapOutcome::Selected {
                    script_id,
                    block,
                    event,
                };
            }
            None => {
                self.phase = MapPhase::Armed;
                self.manager = MapButtonState::Armed;
            }
        }
    }

    /// 进入 100ms 淡出（`0x4110CA0` phase 2 的确认分支：置 `subphase=3` + `0x411250(this,2,100,0,0)`）。
    fn begin_fade_out(&mut self, pending: MapPending) {
        // docs/170：确认换块/选事件进入淡出 → 立即停预取（不延迟这次输入；新块淡入完成
        // 回到 Armed+Armed 空闲后，apply_block 已把状态置回 Idle，会按剩余名字重新预取）。
        self.cancel_prefetch();
        // 原版 0x410D84..0x410DB5：只有事件（结果>=4）且 this+16 BGM 在播才给 4417 置位。
        // 并对同一 BGM 调 `sub_403540(this+16, sub_4121F0(200))` = SetFadeOut(200ms)。
        // 宿主立即 stop_bgm()（通道按起播时记下的 200/1ms 做后台淡出）；本状态机
        // 只按毫秒数等待 `0x4741`，不依赖音频线程回信。
        self.bgm_fade_wait_ms = match pending {
            MapPending::Event { .. } if self.bgm_playing => {
                let ms = self.configured_fade_ms(MAP_BGM_FADE_MS);
                self.bgm_ops.push(MapBgmOp::FadeOut { ms });
                Some(ms)
            }
            _ => None,
        };
        self.pending = Some(pending);
        self.phase = MapPhase::FadeOut;
        self.fade_elapsed_ms = 0;
    }
    /// 当前焦点对应的事件行（焦点不是事件按钮 / 空槽 → `None`）。
    pub fn focus_row(&self) -> Option<&EventRow> {
        let i = self.focus?;
        self.rows.get(i.checked_sub(4)?)?.as_ref()
    }

    /// 当前**显示**的三行 COM + 说话人名（`0x4115F0`）：
    ///
    /// * `focus` 在 `0..4` → 悬停的是换块按钮 → 显示 **BLOCK{focus+1}** 的块级 COM/SPEAKER；
    /// * `focus` 为 `None`（原版 -1）或 `>= BTNMAX` → 显示**当前块**的块级 COM/SPEAKER；
    /// * `4 <= focus < BTNMAX` → 该事件行（`focus-4`）的 COM/SPEAKER。
    pub fn displayed_text(&self) -> ([String; 3], String) {
        let block_text = |bn: u32| -> ([String; 3], String) {
            match self.table.block(bn) {
                Some(d) => {
                    let name = if d.speaker == 0 {
                        String::new()
                    } else {
                        self.speakers
                            .as_ref()
                            .and_then(|s| s.get(d.speaker))
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!("{:03}", d.speaker))
                    };
                    (d.com.clone(), name)
                }
                None => (Default::default(), String::new()),
            }
        };
        match self.focus {
            Some(i) if i < 4 => block_text(i as u32),
            Some(i) => {
                if let Some(Some(row)) = self.rows.get(i - 4) {
                    (row.com.clone(), row.speaker_name.clone())
                } else {
                    block_text(self.block)
                }
            }
            None => block_text(self.block),
        }
    }

    /// 当前显示的脸号（`0x4115F0` → `sub_411480(GetIntFromKey(aFace))`）。
    /// 块级说明的 FACE：实测 4 块都没有该键 → 0；事件行 FACE 实测 `01` / `22`。
    pub fn displayed_face(&self) -> u32 {
        match self.focus {
            Some(i) if i >= 4 => match self.rows.get(i - 4) {
                Some(Some(row)) => row.face,
                _ => self.block_def().map_or(0, |d| d.face),
            },
            Some(i) => self.table.block(i as u32).map_or(0, |d| d.face),
            None => self.block_def().map_or(0, |d| d.face),
        }
    }

    /// 按钮 `i` 是否可交互（`0x401E50` 有效索引 + `0x401CD0/0x402670` 的 `flags & 4` 过滤）：
    ///
    /// * 按钮存在且 `flags & 4 == 0`（换块按钮 0..3 也是可交互的！当前块那个是 `&4`）；
    /// * 事件槽 `4..4+N`：该行必须有有效事件（空槽在 `0x410CA0` 里被置 `flags = 4`）；
    /// * `i >= 4+N` 的静态按钮：只要没有 `&4` 就按原版算可用（实测数据里它们都是 `&4`）。
    pub fn is_enabled(&self, i: usize) -> bool {
        let Some(def) = self.block_def() else { return false };
        let Some(b) = def.buttons.get(i) else { return false };
        // `0x4026B7`/`0x4026F2` 键盘导航跳过 `flags & 0x80000004`；隐藏按钮 `Show(0)` 也不可点。
        if b.is_disabled_by_flag() || b.is_hidden_by_flag() {
            return false;
        }
        if let Some(row) = i.checked_sub(4).filter(|r| *r < self.rows.len()) {
            return self.rows[row].is_some();
        }
        true
    }

    fn enabled_buttons(&self) -> Vec<usize> {
        let btn_max = self.block_def().map_or(0, |b| b.buttons.len());
        (0..btn_max).filter(|&i| self.is_enabled(i)).collect()
    }

    /// 键盘 Tab / Shift+Tab（`0x410AF0`）：**全部可用按钮**（含 0..3 换块按钮）之间循环。
    ///
    /// `0x410AF0` case 9：无 Shift → `sub_4026E0`（下一项）；Shift 按住 → `sub_402670`（上一项）。
    /// 原版这两个函数只在按钮管理器 `this[13]==3`（= Armed）时动作 → 淡变期间/已决策后不动焦点。
    /// 窗口层：`rt-gfx::InputEvent::Tab`（Shift 由 `window.rs` 的 `ModifiersChanged` 跟踪转 `BackTab`）。
    pub fn handle_tab(&mut self, backwards: bool) -> MapOutcome {
        if self.outcome != MapOutcome::None
            || self.phase != MapPhase::Armed
            || self.manager != MapButtonState::Armed
        {
            return MapOutcome::None;
        }
        self.move_focus(!backwards);
        // `sub_402670/4026E0` → `sub_402750`：换完焦点后对有效焦点播悬停音（除非 &0x80）。
        self.keyboard_hover_sound();
        MapOutcome::None
    }

    /// `0x4026E0`（next）/ `0x402670`（prev）：原版从 `this[14]` 出发逐个试，跳过
    /// `flags & 0x80000004 != 0` 的按钮。
    ///
    /// * next：`None`（-1）→ 从 0 开始；`Some(f)` → `(f+1) % n` 开始循环找；
    /// * prev：`None` → 原版先把 `this[14]` 置 0（→ 先试 0），之后 `0 → n-1` 递减。
    fn move_focus(&mut self, forward: bool) {
        let n = self.block_def().map_or(0, |b| b.buttons.len());
        if n == 0 {
            self.focus = None;
            return;
        }
        if forward {
            let mut cand = match self.focus {
                Some(f) if f + 1 < n => f + 1,
                _ => 0,
            };
            for _ in 0..n {
                if self.is_enabled(cand) {
                    self.focus = Some(cand);
                    return;
                }
                cand = (cand + 1) % n;
            }
        } else {
            let mut cand = match self.focus {
                None => 0,
                Some(0) => n - 1,
                Some(f) => f - 1,
            };
            for _ in 0..n {
                if self.is_enabled(cand) {
                    self.focus = Some(cand);
                    return;
                }
                cand = if cand == 0 { n - 1 } else { cand - 1 };
            }
        }
    }

    /// 命中测试（原版 `sub_401F00`，伪 C 677-752）：
    ///
    /// 1. **`&1` 预循环**：按钮下标从小到大；`&4` 禁用/空槽跳过；遇到第一个 `&1==0` 的按钮
    ///    立刻 `break` 转为对象命中；对连续 `&1` 按钮用 `sub_402070` 判 `sub_401DB0` 的
    ///    `this[18][i]`（= `200+i` 悬停图）**矩形**，先命中者胜（保持原样，不查 alpha）。
    /// 2. **`PtCanClick` 路径**（`&1==0`，4 块真实数据全部走这里）：
    ///    * `CGMan::PtCanClick`（`Iks2DGrp` `0x62088A00`）从 `CGMan` 对象树 `end()`
    ///      用中序前驱**逆序**（priority 降序；同 priority 插入序逆序）遍历可见对象，跳过隐藏
    ///      （`flags & 1`）；逐个调虚槽 `+0x1C`（`CGTexObj::PtCanClick` `0x62098C70` /
    ///      `CGTbmObj::PtCanClick` `0x6209B5E0`）：
    ///      - 不可点击且 `flags & 0x800` 穿透 → 返回 0（继续向下）；
    ///      - 在 `GetRect` 矩形内才继续，否则 0；
    ///      - 对象 flags `& 0x400` → 查 1-bit alpha 掩码 `[obj+0xBC]`，透明像素返回 0（继续向下）；
    ///      - 命中且不透明：可点击（`&0x100`）返回 3（对象句柄），否则返回 1 → `PtCanClick` 整体 NULL
    ///        （**挡住下方所有对象**）。
    ///    * 返回的对象句柄再在 `this[17]=100+i` / `this[18]=200+i` / `this[20]=400+i` 三个数组里
    ///      按按钮下标升序反查，命中者胜（`this[19]=300+i` 不参与反查）。
    ///
    /// 我方 `self.sprites()` 就是当前每帧按 `priority` 稳定排序的可见对象计划（`Show(1)` 的集合；
    /// 稳定排序保留同优先级的插入序）→ 反向遍历它即 `CGMan::PtCanClick` 的顺序。对象 flags 取
    /// `.t32` load 时并入的 `header.status & 0xD02`（`0x100/0x400/0x800`，见 [`ImageRect`]）。
    /// 特别地（真实数据，见 docs/164 表）：换块按钮 `pmfbt0*.t32` 带 `0x100|0x400|0x800`；
    /// 事件按钮常态 `1xx` = `0x500`、悬停 `2xx` = `0x502`（`0x100|0x400` + 加法）→ 可点击 + 掩码；
    /// 锁定态 `3xx` 与 `PMPOP*` 只带 `0x800`（不可点击）→ 整图穿透；小人 `pmchr*` 带 `0x400|0x800`
    /// 且不可点击 → 也穿透；`Pap*` 地名图只带 `0x400` 且不可点击非穿透 → **不透明像素挡住下方**
    /// （原版行为）；底图 `PMBASE.TBM` / `PMPBASE0..3.T32` = `0x01000000` → 不可点击非穿透无掩码
    /// → 整矩形阻挡（`CGTbmObj` 从不查掩码）。
    pub fn hit_button(&self, x: f32, y: f32) -> Option<usize> {
        let inside = |r: &ImageRect| x >= r.x as f32 && x < (r.x + r.w) as f32 && y >= r.y as f32 && y < (r.y + r.h) as f32;
        // ① `&1` 连续前缀的矩形命中（`0x401F00` 第一个循环）。
        if let Some(def) = self.block_def() {
            for (i, b) in def.buttons.iter().enumerate() {
                let empty_row = i >= 4 && self.rows.get(i - 4).is_some_and(|r| r.is_none());
                if b.is_disabled_by_flag() || empty_row {
                    continue;
                }
                if !b.rect_hit_by_flag() {
                    break;
                }
                let Some(name) = b.rect_hit_sprite() else { continue };
                if let Some(r) = self.rects.get(&name.to_ascii_lowercase()) {
                    if inside(r) {
                        return Some(i);
                    }
                }
            }
        }
        // ② PtCanClick：可见对象计划逆序（= priority 降序 / 同 priority 插入序逆序）。
        for s in self.sprites().iter().rev() {
            let key = s.resource.to_ascii_lowercase();
            let Some(r) = self.rects.get(&key) else { continue };
            let clickable = r.clickable;
            let pass_through = r.pass_through;
            // `CGTexObj::PtCanClick` 第一行：`(flags & 0x100) == 0 && (flags & 0x800) != 0` → 0 穿透。
            if !clickable && pass_through {
                continue;
            }
            // `PtInRect(GetRect())`：用当前矩形（时钟数字等被 `Move` 过的对象以计划坐标为最终位置）。
            if !(x >= s.x as f32
                && x < (s.x + s.w) as f32
                && y >= s.y as f32
                && y < (s.y + s.h) as f32)
            {
                continue;
            }
            // flags & 0x400 → 查 1-bit alpha 掩码；透明像素返回 0 → 继续向下。
            if r.alpha_hit {
                let opaque = match self.hit_masks.get(&key) {
                    Some(mask) => mask.opaque(x.floor() as i32 - s.x, y.floor() as i32 - s.y),
                    // 掩码缺失（解码失败）：只能退化为矩形不透明。
                    None => true,
                };
                if !opaque {
                    continue;
                }
            }
            if clickable {
                // 可点击且不透明 → 返回对象句柄 → `sub_401F00` 按 100+i / 200+i / 400+i 反查。
                // 不是这三个数组里的对象（例如 PT 文字/PRM 或其它可点击图）→ 反查失败 → `0x401F00`
                // 重复轮询后仍落到 -1；这里直接返回 None（不会再落到该对象下方的按钮）。
                return self.button_index_for_object(&s.resource);
            }
            // 不可点击、不透明、非穿透 → `PtCanClick` 返回 1 → 返回 NULL（挡住下方的按钮）。
            return None;
        }
        None
    }

    /// 原版 `sub_401F00` 拿到 `PtCanClick` 的 `CGObj*` 后反查按钮下标：
    /// 只比对 `this[17]=100+i`、`this[18]=200+i`、`this[20]=400+i`（`sub_401E60` 只比对前两个），
    /// **不比对 `this[19]=300+i`**（禁用/lock 层不是可点击按钮的对象）。
    fn button_index_for_object(&self, resource: &str) -> Option<usize> {
        let def = self.block_def()?;
        for (i, b) in def.buttons.iter().enumerate() {
            for slot in [0usize, 1, 3] {
                if b.sprites[slot]
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(resource))
                {
                    return Some(i);
                }
            }
        }
        None
    }

    // ── 输入 ────────────────────────────────────────────────────────────

    /// 处理一条语义输入，返回地图的结论（`None` = 继续）。
    pub fn handle(&mut self, event: rt_gfx::input::InputEvent) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        // 原版 `0x410AF0` case 27：Esc 只写 `this+4416 = 1`，不看主/按钮子相位；
        // `0x410CA0` 只在 phase 2 开头消费它（`0x410CF6` → `sub_412290`，返回/菜单关闭后恢复 Armed）。
        // 若此刻已在可交互状态 → 直接开菜单；否则锁存，等淡入后的第一个 phase 2 Update。
        if matches!(event, rt_gfx::input::InputEvent::Cancel) {
            if self.phase == MapPhase::Armed && self.manager == MapButtonState::Armed {
                self.esc_latched = false;
                self.outcome = MapOutcome::Menu;
            } else {
                self.esc_latched = true;
            }
            return self.outcome.clone();
        }
        // 原版：鼠标只在 `0x410CA0` phase 2 里经 `sub_401CD0` 轮询；Tab/方向/Enter 由按钮管理器
        // 处理，而 `sub_402670/4026E0/4029F0` 全部要求 `this[13]==3` —— 淡入完成只把管理器置 2，
        // 下一帧轮询才 3；淡出期间 5/6 → 都不动焦点/不确认。
        // state 4（鼠标按住）仍要收 PointerMove：原版 `sub_401CD0` case 4 继续轮询
        // `sub_401F00`，焦点跟随鼠标（拖到另一按钮＝换焦点；拖出＝-1）。别的输入仍要 state 3。
        // state 4 还必须收 PointerUp：`0x4024B0` OnLButtonUp 只在 `this[13]==4` 时动作 →
        // 确认（→5）或取消（→3）。真实窗口的按下/松开是两条独立消息（docs/164）。
        let pointer_follow = self.manager == MapButtonState::Pressed
            && matches!(
                event,
                rt_gfx::input::InputEvent::PointerMove { .. }
                    | rt_gfx::input::InputEvent::PointerUp { .. }
            );
        if self.phase != MapPhase::Armed
            || (self.manager != MapButtonState::Armed && !pointer_follow)
        {
            return MapOutcome::None;
        }
        // 用全名 `InputEvent::*`（不 `use ... as E`）：`tests/behavior_evidence.rs`
        // 的扫描器按 `InputEvent::<Name>` 字面量找键鼠消费者。
        match event {
            rt_gfx::input::InputEvent::PointerMove { x, y } => self.pointer_move(x, y),
            // 真窗口左键按下（`WM_LBUTTONDOWN` → `0x4023F0`）：仅 state 3 → 4（Pressed），
            // 不确认、不改相位；`flags & 0x40` 可在此刻播点击音。
            rt_gfx::input::InputEvent::PointerDown { x, y } => self.pointer_down(x, y),
            // 真窗口左键松开（`WM_LBUTTONUP` → `0x4024B0`）：仅 state 4；命中==焦点且可用 →
            // state 5（Released；下一帧 tick 5→6→phase 3），否则回 3 取消。
            // `Click` 在真窗口路径由 AdvScene 地图闸门丢弃（同一次物理点击另有 PointerDown/Up），
            // 这里保留给直接调用 `MapScene::handle(Click)` 的旧测试/兼容入口（=down+up+poll）。
            rt_gfx::input::InputEvent::PointerUp { x, y } => self.pointer_up(x, y),
            rt_gfx::input::InputEvent::PointerLeave => {
                // 原版：光标出客户区 → `0x401F00` 原样返回 `this[14]`（焦点不变）。
                self.hover = None;
                self.pointer = None;
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Click { x, y } => {
                // 宿主 `InputEvent::Click` 是「按下 + 在原点松开」的合并事件。原版完整链路：
                // `0x4023F0`（按下：state 3→4，&0x40 且命中焦点播点击音）→ `0x4024B0`（松开：
                // 命中==焦点且可用 → state 5，&0x40 时不重复播 → 下一次 `sub_401CD0` 5→6 →
                // `0x410CA0` 的 `state==6 && sub_401DF0()!=-1` → phase 3 淡出）。
                let _ = self.pointer_down(x, y);
                let _ = self.pointer_up(x, y);
                self.poll_manager();
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Confirm => {
                // `sub_4029F0`：只收 state 3；焦点有效且非 &4 → 非 &0x80 播点击音，state=5。
                if let Some(i) = self.focus {
                    if self.is_enabled(i) {
                        if !self.button_sfx_muted(i) {
                            self.sounds.push(MapSound::Confirm);
                        }
                        self.manager = MapButtonState::Released;
                        // 下一次 Update 的 `sub_401CD0`（5→6）与 `0x410CA0` 判定在本调用内合帧完成
                        // （与 M4 的 Confirm 时序一致：只差 0 帧；外部指针路径仍逐帧走 tick）。
                        self.poll_manager();
                        return self.outcome.clone();
                    }
                }
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Cancel => {
                unreachable!("Cancel 已在状态机门槛处处理")
            }
            rt_gfx::input::InputEvent::Down | rt_gfx::input::InputEvent::Right => {
                self.move_focus(true);
                self.keyboard_hover_sound();
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Up | rt_gfx::input::InputEvent::Left => {
                self.move_focus(false);
                self.keyboard_hover_sound();
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Tab => self.handle_tab(false),
            rt_gfx::input::InputEvent::BackTab => self.handle_tab(true),
            _ => MapOutcome::None,
        }
    }

    /// `PointerMove`：命中可交互按钮 → 焦点（`this[14]`）；空白/禁用/空槽 → 焦点 = -1。
    /// 焦点一变，三行 COM / 说话人 / 脸 / 按钮图都随之切换（`0x4115F0`）。
    pub fn pointer_move(&mut self, x: f32, y: f32) -> MapOutcome {
        // 位置始终记下：原版每帧 `GetCursorPos` 轮询；淡入期间移动鼠标也要在可交互后生效。
        self.pointer = Some((x, y));
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        if self.phase != MapPhase::Armed
            || !matches!(self.manager, MapButtonState::Armed | MapButtonState::Pressed)
        {
            return MapOutcome::None;
        }
        self.poll_hover_from_pointer();
        MapOutcome::None
    }

    /// 原版 `0x4023F0`（OnLButtonDown）：仅 `this[13]==3`；置 4；若已有焦点则 `SetCapture`；
    /// 且 `flags & 0x40`、当前命中仍等于焦点、未 &0x80 静音 → `sub_4022DB0(1)` 播点击音。
    /// 注意 `0x410CA0` 进淡出的判据是状态 6，所以 `&0x40` 在 map **不会** mouse-down 立即确认。
    pub fn pointer_down(&mut self, x: f32, y: f32) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        if self.phase != MapPhase::Armed || self.manager != MapButtonState::Armed {
            return MapOutcome::None;
        }
        self.pointer = Some((x, y));
        // 原版在鼠标消息之前/每帧轮询都会刷新 this[14]；按下瞬间以当前位置为准。
        self.poll_hover_from_pointer();
        self.manager = MapButtonState::Pressed;
        if let Some(i) = self.focus {
            if self.hit_button(x, y) == Some(i)
                && self.is_enabled(i)
                && self.button_plays_click_on_down(i)
                && !self.button_sfx_muted(i)
            {
                self.sounds.push(MapSound::Confirm);
            }
        }
        MapOutcome::None
    }

    /// 原版 `0x4024B0`（OnLButtonUp）：仅 `this[13]==4`；松开时重新命中：
    /// * 焦点 = -1 / 命中 != 焦点 / 不可用 → `this[13]=3`（取消，拖出不确认）；
    /// * 否则 `flags & 0x40`（已按下时播过）或 `&0x80` 静音时不播，否则 `sub_4022DB0(1)`；
    ///   置 `this[13]=5`（下一次轮询 `sub_401CD0` 5→6，再进淡出）。
    pub fn pointer_up(&mut self, x: f32, y: f32) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        if self.phase != MapPhase::Armed || self.manager != MapButtonState::Pressed {
            return MapOutcome::None;
        }
        self.pointer = Some((x, y));
        let Some(i) = self.focus else {
            self.manager = MapButtonState::Armed;
            return MapOutcome::None;
        };
        if self.hit_button(x, y) != Some(i) || !self.is_enabled(i) {
            // 原版拖出取消：`this[13] = 3; return -1`。
            self.manager = MapButtonState::Armed;
            return MapOutcome::None;
        }
        if !self.button_plays_click_on_down(i) && !self.button_sfx_muted(i) {
            self.sounds.push(MapSound::Confirm);
        }
        self.manager = MapButtonState::Released;
        MapOutcome::None
    }

    /// `0x4110C0` 的 `v2 <= 3` 分支 + `0x410CA0` phase0 的重载语义：
    /// `block = 结果`；`phase = 0`（下一帧重建按钮管理器/重筛行/重放小人/PLACE/文字）；
    /// 焦点回到 -1（新按钮管理器的 `this[14]` 本来就是 -1）。
    ///
    /// 28B 状态：原版换块时不写存档态（只在 `>=4` 选事件时写 `v13[3]=block`）——
    /// 这里只同步**场景副本**的 `state28[3]`，供 `state28()` / 调试观察；
    /// 真正写给 driver 的是选择事件时的 `MapOutcome::Selected{block}`。
    pub fn switch_block(&mut self, block: u32) {
        if block == self.block || self.table.block(block).is_none() {
            return;
        }
        // 直接换块（测试/调试入口）：相当于 `sub_4110C0` + 重建，随后照原版从淡入起步。
        self.apply_block(block);
        self.phase = MapPhase::FadeIn;
        self.fade_elapsed_ms = 0;
        self.pending = None;
        self.manager = MapButtonState::Idle;
        self.bgm_fade_wait_ms = None;
    }

    /// 真正改块并重建派生数据（`sub_410CA0` phase 0 / `sub_4110C0` 的 `v2 <= 3` 分支）；不动相位。
    fn apply_block(&mut self, block: u32) {
        if block == self.block || self.table.block(block).is_none() {
            return;
        }
        self.block = block;
        self.state28[3] = block;
        self.rows = self
            .tbi
            .active_rows(block, self.clock.minute_of_day(), &self.flags);
        self.focus = None;
        self.hover = None;
        // 换块重建按钮管理器（sub_410CA0 phase 0 新建 0x88 字节对象）：状态回到 1、焦点 -1。
        self.manager = MapButtonState::Idle;
        // 强制文字层重画（换块后即使 COM 文本碰巧相同也要重画）。
        self.text_key = None;
        // docs/170：新块的 Armed 空闲期重新预取剩余块（已上传的句柄保留在 textures）。
        self.cancel_prefetch();
    }

    fn select(&mut self, i: usize) -> MapOutcome {
        let Some(row) = i.checked_sub(4).and_then(|r| self.rows.get(r)).and_then(|r| r.as_ref())
        else {
            return MapOutcome::None;
        };
        // 结果 >= 4：`0x410CA0` 置 phase 3 + `0x411250(this, 2, 100, 0, 0)`；
        // `MapOutcome::Selected` 在淡出完成后的 phase 4（`sub_4110C0`）才给出。
        self.begin_fade_out(MapPending::Event {
            script_id: row.id,
            block: self.block,
            event: (i - 4) as u32,
        });
        MapOutcome::None
    }

    // ── 小人解析（0x411E80） ─────────────────────────────────────────────

    /// `0x40FF90` 878-885（伪 C 12814-12828，机器码 `0x4104F6..0x410570`）：
    /// `CHARxx` 字符串首字符是 `'0'..'9'` → `atoi`；否则取 **0x1CC 快照**
    /// `+328+4*slot` 的 dword 低字节（= `w004..w009` 低字节，见 [`MapSnapshot`]）。
    ///
    /// 真实 tbi 里非数字的 CHAR 只有 `W02..W06`（126 处），且恒等于槽号；
    /// 原版并不解析这个 `W`——只按「首字符不是数字」走快照回落。
    fn resolved_chars(row: &EventRow, fallback: &[u8; 6]) -> [u8; 6] {
        let mut out = [0u8; 6];
        for (slot, c) in row.chars.iter().enumerate() {
            let Some(s) = c.as_deref().map(str::trim) else { continue };
            if s.is_empty() {
                continue;
            }
            let first = s.as_bytes()[0];
            if first.is_ascii_digit() {
                out[slot] = table::parse_i64(s).unwrap_or(0).clamp(0, 255) as u8;
            } else {
                // 非数字（`W02`..`W06`，或任何非数字串）：`*v38` = 快照 dword 低字节。
                out[slot] = fallback[slot];
            }
        }
        out
    }

    /// 某事件行（`row_index`）的小人列表：`[(CHARA 资源名, x, y, slot)]`。
    /// 对照 `0x411E80` 13885-14051：
    /// * `v7` = 该行 6 个 CHAR 字节里非 0 的个数；`v7 == 0` → 该行没有小人；
    /// * 坐标串键 = `1004 + 100*v7 + row`（`BLOCKn` 段）；按绘制的顺序每只取两个数；
    /// * 槽 `i` 的值 `v`：`4` → 固定键 `"0_0"`；否则 `"{i+1}_{v}"`；查 `[CHARA]` 得图名；
    ///   查不到 / 图头缺失 → 跳过（原版 `OpenGObj` 失败返回错误码）；
    /// * `CGMan::Move(obj, x, y, 1)` → 用坐标表的绝对坐标；表里写 `0`（如 BLOCK1 的
    ///   `1204=0,0,0,0`）就照原版放在 (0,0)。
    pub fn characters_for_row(&self, row_index: usize) -> Vec<(String, i32, i32, usize)> {
        let Some(def) = self.block_def() else { return Vec::new() };
        let Some(Some(row)) = self.rows.get(row_index) else { return Vec::new() };
        let vals = Self::resolved_chars(row, &self.char_fallback);
        let v7 = vals.iter().filter(|&&v| v != 0).count();
        if v7 == 0 {
            return Vec::new();
        }
        let key = 1004 + 100 * v7 as u32 + row_index as u32;
        let Some(coords) = def.chara_coords.get(&key) else { return Vec::new() };
        let mut out = Vec::new();
        let mut k = 0usize;
        for (slot, &v) in vals.iter().enumerate() {
            if v == 0 {
                continue;
            }
            let ck = if v == 4 {
                "0_0".to_string()
            } else {
                format!("{}_{}", slot + 1, v)
            };
            let Some(res) = self.table.chara.get(&ck) else {
                k += 1; // 原版 GetStrFromKey 失败 → 该槽不画，但坐标指针已消费?
                continue;
            };
            // 原版：只有 OpenGObj 成功才 Move（消费下一对坐标）。
            let Some(&x) = coords.get(2 * k) else { k += 1; continue };
            let Some(&y) = coords.get(2 * k + 1) else { k += 1; continue };
            if self.rects.contains_key(&res.to_ascii_lowercase()) {
                out.push((res.clone(), x, y, slot));
            }
            k += 1;
        }
        out
    }

    // ── 精灵计划（无 GPU） ───────────────────────────────────────────────

    /// 当前帧的精灵计划：底图 → 窗口/PLACE/脸/数字/小人/按钮按**图像头 priority 升序**（稳定排序）。
    ///
    /// 文字层（三行 COM + 说话人）不在计划里 —— 它是一张整屏文字画布，由
    /// [`Self::gpu_sprites`] 在贴图之后压上。
    pub fn sprites(&self) -> Vec<MapSprite> {
        let mut out: Vec<MapSprite> = Vec::new();
        // 淡变相位下整个计划都带同一个 alpha（原版每个对象同一 ms 的 SetEffect；Armed = 255）。
        let alpha = self.fade_alpha();
        let mut push = |name: &str, role: MapRole, out: &mut Vec<MapSprite>| {
            let Some(r) = self.rects.get(&name.to_ascii_lowercase()) else {
                return;
            };
            out.push(MapSprite {
                resource: name.to_owned(),
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                priority: r.priority,
                additive: r.additive,
                alpha,
                role,
            });
        };
        // 1) 底图：MAP:BASE + BLOCK:BASE0 + BLOCK:BASE1（0x40ED80 / 0x401440 的 OpenGObj 组）。
        push(&self.table.map_base, MapRole::Base, &mut out);
        if let Some(def) = self.block_def() {
            for name in &def.bases {
                push(name, MapRole::Base, &mut out);
            }
        }
        // 2) 窗口：TALK/FACE/PLACE/TIME_WIN + SEMICOLON。
        let w = &self.table.windows;
        for name in [
            w.talk_win.as_str(),
            w.face_win.as_str(),
            w.place_win.as_str(),
            w.time_win.as_str(),
            w.semicolon.as_str(),
        ] {
            push(name, MapRole::Window, &mut out);
        }
        // 3) PLACE 地名标题图（0x411970，按 BLOCKNO 取 Bg.tbl[PLACE]）。
        if let Some(name) = self.place_tbl.resolve(self.block) {
            let name = name.to_owned();
            push(&name, MapRole::Place, &mut out);
        }
        // 4) 时钟数字：Pat0..9（坐标来自 sub_411AC0/0x411BB0，不是图头 pos）。
        for g in table::clock_glyphs(self.clock, w) {
            let Some(r) = self.rects.get(&g.resource.to_ascii_lowercase()) else {
                continue;
            };
            out.push(MapSprite {
                resource: g.resource.clone(),
                x: g.x,
                y: g.y,
                w: r.w,
                h: r.h,
                priority: r.priority,
                additive: r.additive,
                alpha,
                role: MapRole::Clock(g.field),
            });
        }
        // 5) MINIFACE 脸（0x411480；画在 FACE_WIN 上，图头位置 (18,343)）。
        if let Some(name) = self.face_tbl.resolve(self.displayed_face()) {
            let name = name.to_owned();
            push(&name, MapRole::Face, &mut out);
        }
        // 6) 角色小人（0x411E80）：所有有效行的所有非空 CHAR 都画。
        for row in 0..self.rows.len() {
            for (res, x, y, slot) in self.characters_for_row(row) {
                let Some(r) = self.rects.get(&res.to_ascii_lowercase()) else { continue };
                out.push(MapSprite {
                    resource: res,
                    x,
                    y,
                    w: r.w,
                    h: r.h,
                    priority: r.priority,
                    additive: r.additive,
                    alpha,
                    role: MapRole::Character { row, slot },
                });
            }
        }
        // 7) 按钮：0x402130 的「同帧多图」——focused 时 1xx + 2xx (+4xx if &2)，
        //    非 focused 时 1xx (+4xx if &8)，禁用时 3xx (+4xx if &8)。
        if let Some(def) = self.block_def() {
            for (i, b) in def.buttons.iter().enumerate() {
                let is_event_slot = i >= 4 && (i - 4) < self.rows.len();
                let empty_row = is_event_slot && self.rows[i - 4].is_none();
                // 0x410CA0 13226-13231：空行会把 flags[4+row] 整个改写成 4。
                let disabled = b.is_disabled_by_flag() || empty_row;
                let focused = self.focus == Some(i) && !disabled;
                for name in b.visible_sprites(focused, disabled, empty_row) {
                    push(name, MapRole::Button(i), &mut out);
                }
            }
        }
        // 层序：图像头 priority 升序（小 = 先画 = 在下）。稳定排序保留同优先级的插入序。
        out.sort_by_key(|s| s.priority);
        out
    }

    // ── GPU 层 ──────────────────────────────────────────────────────────

    fn upload_if_needed(
        &mut self,
        assets: Option<&Assets>,
        sink: &mut dyn MapTextureSink,
        name: &str,
    ) -> Option<TextureId> {
        let key = name.to_ascii_lowercase();
        if let Some(id) = self.textures.get(&key) {
            return Some(*id);
        }
        let assets = assets?;
        let opts = map_decode_options();
        // docs/166 §2：改走 `tex_cache` 的进程级「已解码贴图 LRU」（键 = 小写名 + 非默认 DecodeOptions
        // 后缀；Rgb565 恰是 fmt-image 当前默认 → 键就是小写名，与其它模块共享同一份解码结果）。
        // 同一张图再次进地图/再切回旧块时**零读盘、零解码**（旧实现每次换块都
        // `read_path → decode_map_surface` 重解一遍 BASE1/按钮图/PLACE/CHARA）。
        let coded = match crate::tex_cache::decode_image_detailed(assets, name, opts) {
            Ok(c) => c,
            Err(e) => {
                // 旧实现 `.ok()?` 把解码失败静默跳过（PMBASE.TBM 就是这样整层消失的）。
                eprintln!("  [地图] 贴图 {name} 读不到/解码失败：{}", e.message());
                return None;
            }
        };
        // GPU 侧：`Renderer::upload_cached(key, surface)` 走常驻 LRU（docs/160/163）——同一 key
        // 已常驻时只 refs+1、不重新上传；场景照旧在 `drain_textures()` → `free_texture` 释放
        // 自己那一份引用（减到 1 时贴图仍常驻，下次切回该块只剩一次 map 查找）。
        let gpu_key = crate::tex_cache::gpu_cache_key(name, opts);
        let id = sink.map_upload_named(&gpu_key, &coded.surface);
        self.textures.insert(key, id);
        Some(id)
    }

    /// 这一帧该画的 GPU 精灵：贴图按需上传，文字画布在最后（Armed 才画，见 [`Self::text_visible`]）。
    /// `font` 为 `None` 时只画贴图（与 ADV 的文字层降级同一语义）。
    pub fn gpu_sprites(
        &mut self,
        assets: Option<&Assets>,
        renderer: &mut Renderer,
        font: Option<&fmt_font::SystemFont>,
    ) -> Vec<SpriteDraw> {
        self.gpu_sprites_with(assets, renderer, font)
    }

    /// [`Self::gpu_sprites`] 的通用版：上传去向是 trait（真实调用传 [`Renderer`]；无 GPU 测试传记录型 sink）。
    pub fn gpu_sprites_with(
        &mut self,
        assets: Option<&Assets>,
        sink: &mut dyn MapTextureSink,
        font: Option<&fmt_font::SystemFont>,
    ) -> Vec<SpriteDraw> {
        let plan = self.sprites();
        let mut out = Vec::with_capacity(plan.len() + 1);
        for s in &plan {
            let Some(id) = self.upload_if_needed(assets, sink, &s.resource) else {
                continue;
            };
            out.push(SpriteDraw {
                size: Some((s.w as f32, s.h as f32)),
                additive: s.additive,
                alpha: s.alpha,
                ..SpriteDraw::new(id, s.x as f32, s.y as f32)
            });
        }
        // 文字层：三行 COM @ (144,384/408/432) + 说话人 @ (172,349)（ADV 版式）。
        // 原版 0x4115F0：无选中（-1）→ 当前块块级说明；悬停换块按钮 → 那块说明。
        // 0x411250：这一组索引 3..7（说话人/COM）是 `Show(0)` → 淡入/淡出期间不画，只有 Armed 画。
        if let Some(font) = font.filter(|_| self.text_visible()) {
            let (com, speaker) = self.displayed_text();
            let key = TextKey { lines: com, speaker };
            let mut canvas = Canvas::new(640, 480);
            let mut lines: Vec<fmt_font::layout::Line> = Vec::new();
            for com in &key.lines {
                lines.extend(fmt_font::layout::wrap(com, fmt_font::layout::LINE_BYTES));
            }
            fmt_font::render::draw_lines(
                &mut canvas,
                font,
                &lines,
                (fmt_font::layout::BODY_X as i32, fmt_font::layout::BODY_Y as i32),
                fmt_font::layout::BODY_LINE_HEIGHT as i32,
                1,
                1.0,
            );
            if !key.speaker.is_empty() {
                let name_lines = fmt_font::layout::wrap(&key.speaker, fmt_font::layout::LINE_BYTES);
                fmt_font::render::draw_lines(
                    &mut canvas,
                    font,
                    &name_lines,
                    (fmt_font::layout::NAME_X as i32, fmt_font::layout::NAME_Y as i32),
                    fmt_font::layout::BODY_LINE_HEIGHT as i32,
                    1,
                    1.0,
                );
            }
            if self.text_key.as_ref() != Some(&key) || self.text_tex.is_none() {
                let surface = fmt_image::Surface {
                    width: canvas.width,
                    height: canvas.height,
                    pixels: unpremultiply(canvas.pixels),
                };
                match self.text_tex {
                    Some(id) => {
                        let _ = sink.map_update(id, &surface);
                    }
                    None => {
                        self.text_tex = Some(sink.map_upload(&surface));
                    }
                }
                self.text_key = Some(key);
            }
            if let Some(id) = self.text_tex {
                out.push(SpriteDraw::new(id, 0.0, 0.0));
            }
        }
        // docs/170：本帧可见列表已定 → 末尾推进一步预取（每帧最多上传 1 张；返回的 `out`
        // 不包含它）。只暖 `tex_cache` / GPU 常驻 LRU 并把句柄记入 `textures`。
        let _ = self.prefetch_upload_step(assets, sink);
        out
    }

    /// 交出持有的全部 GPU 贴图句柄（出栈/关窗时由宿主释放）。
    pub fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out: Vec<TextureId> = self.textures.values().copied().collect();
        self.textures.clear();
        if let Some(id) = self.text_tex.take() {
            out.push(id);
        }
        self.text_key = None;
        // docs/170：释放 GPU 贴图（release_gpu / 退场 / gc）→ 丢弃预取状态，不再自动重暖。
        self.prefetch = MapPrefetch::Done;
        out
    }

    /// 没有真资产时的最小状态机测试构造：`map.tbl` 与 tbi 由合成字节生成。
    #[cfg(test)]
    pub fn for_test(table: MapTable, tbi: TbiTable, block: u32) -> Self {
        let clock = GameClock { day: 1, hour: 0, minute: 0 };
        let rows = tbi.active_rows(block, clock.minute_of_day(), &[0u8; 256]);
        Self {
            table,
            tbi: Arc::new(tbi),
            block,
            clock,
            asset_set: MapAssetSet::Tex32,
            state28: [1, 1, 1, block, 0, 0, 0],
            flags: [0u8; 256],
            char_fallback: [0u8; 6],
            rows,
            focus: None,
            hover: None,
            outcome: MapOutcome::None,
            phase: MapPhase::FadeIn,
            fade_elapsed_ms: 0,
            pending: None,
            manager: MapButtonState::Idle,
            pointer: None,
            sounds: Vec::new(),
            esc_latched: false,
            skip_transitions: false,
            bgm_id: 0,
            bgm_file: None,
            bgm_muted: false,
            bgm_init_pending: false,
            esc_bgm_muted: false,
            in_menu: false,
            bgm_playing: false,
            bgm_fade_wait_ms: None,
            bgm_ops: Vec::new(),
            face_tbl: FaceTable::default(),
            place_tbl: PlaceTable::default(),
            speakers: None,
            rects: BTreeMap::new(),
            hit_masks: BTreeMap::new(),
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
            // 合成场景没有图头：没有可预取的贴图（needs_tick 不被预取项拉起）。
            prefetch: MapPrefetch::Done,
        }
    }
}

/// 地图贴图上传的去向：真实路径是 [`Renderer`]；测试可注入记录型 sink，
/// 在无 GPU 的情况下走完 `gpu_sprites` 的「解码 → 上传 → SpriteDraw」全程。
pub trait MapTextureSink {
    /// 具名静态贴图（地图底图/按钮/PLACE/数字/脸/小人）：真实 `Renderer` 走
    /// [`Renderer::upload_cached`]（GPU 常驻 LRU + 引用计数，docs/160/163）；`key` 是
    /// `tex_cache::gpu_cache_key(name, options)`。测试 sink 可据此记录命中的 key。
    fn map_upload_named(&mut self, key: &str, surface: &fmt_image::Surface) -> TextureId;
    /// 地图私有贴图（文字画布，每个 `MapScene` 独占并 `map_update` 原地更新）→ 直接 `upload`，
    /// 不进常驻缓存（避免不同地图的文字画布共用同一 key）。
    fn map_upload(&mut self, surface: &fmt_image::Surface) -> TextureId;
    fn map_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool;
}

impl MapTextureSink for Renderer {
    fn map_upload_named(&mut self, key: &str, surface: &fmt_image::Surface) -> TextureId {
        self.upload_cached(key, surface)
    }
    fn map_upload(&mut self, surface: &fmt_image::Surface) -> TextureId {
        self.upload(surface)
    }
    fn map_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool {
        self.update_texture(id, surface)
    }
}

/// 地图贴图的解码选项：TBM 16bpp 按原版 `D3DFMT_R5G6B5`（无 alpha）。
/// 当前 `fmt-image` 的默认 `Tbm16Layout` 就是 Rgb565（docs/154/155），所以 `DecodeOptions::default()`
/// 与此相等 → `tex_cache` 的键不带后缀、与其它模块同名图共享；显式写出以防默认再变。
fn map_decode_options() -> fmt_image::DecodeOptions {
    fmt_image::DecodeOptions {
        tbm16: fmt_image::Tbm16Layout::Rgb565,
    }
}

/// 地图图片解码：TBM 16bpp 按原版 `D3DFMT_R5G6B5` 解（`Tbm16Layout::Rgb565`，无 alpha）。
///
/// 旧的 `A1R5G5B5`（把 bit15 当 alpha）会把 `PMBASE.TBM`（640×480，`colorBits=16`）
/// 的 **305303 / 307200 个像素**解成 alpha=0，红网格/星云整层被透明掉（docs/147 §1）。
/// `fmt-image` 默认已改 `tbm16-rgb565`（docs/154），地图仍显式指定，避免其它调用方改选项牵连。
/// 其它 T32/TBM24/4444/1555 资源不受 `tbm16` 选项影响。
pub(crate) fn decode_map_surface(bytes: &[u8]) -> Result<fmt_image::Surface, String> {
    // 原版 D3DFMT_R5G6B5（docs/154）：R=15..11、G=10..5、B=4..0，无 alpha。
    // 真实图 bit5 恒 0，Rgb555 与 Rgb565 对多数像素同值；以原版格式 Rgb565 为准。
    fmt_image::Surface::decode_with(bytes, map_decode_options()).map_err(|e| e.to_string())
}

/// 读地图表：`ga_base.tbl[TEX32/TEX16].MAP` 指向的 `Map.tbl` / `Map16.tbl` 在容器里的文件名。
fn read_map_table(assets: &Assets, set: MapAssetSet) -> Result<Vec<u8>, String> {
    let mut last = String::new();
    for name in set.map_table_names() {
        match assets.read_path(name) {
            Ok(b) => return Ok(b),
            Err(e) => last = format!("{name}: {e}"),
        }
    }
    Err(format!("读不到 {} 地图表（{last}）", set.label()))
}

/// `fmt_font::Canvas` 画出来的是**预乘 alpha**，`rt-gfx` 用直通混合 —— 上传前反预乘
/// （与 `modes/adv/mod.rs::unpremultiply` 同一实现；那边是私有函数）。
fn unpremultiply(mut pixels: Vec<u8>) -> Vec<u8> {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255) / u32::from(a)).min(255) as u8;
            }
        }
    }
    pixels
}


#[cfg(test)]
mod tests {
    use super::*;

    fn open_assets() -> Option<Assets> {
        match Assets::open_default() {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("跳过真资产测试：{e}");
                return None;
            }
        }
    }

    /// 打开真资产、真实 `state28`：`{1,1,1,0,0,0,0}`（新游戏初值，docs/81 §5.11）。
    fn real_scene(clock: GameClock, flags: &[u8; 256]) -> Option<MapScene> {
        let assets = open_assets()?;
        match MapScene::open(&assets, [1, 1, 1, 0, 0, 0, 0], clock, flags) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("跳过：{e}");
                None
            }
        }
    }

    fn buttons_of(plan: &[MapSprite], i: usize) -> Vec<&MapSprite> {
        plan.iter().filter(|s| s.role == MapRole::Button(i)).collect()
    }
    fn button_res(plan: &[MapSprite], i: usize) -> Vec<&str> {
        buttons_of(plan, i).into_iter().map(|s| s.resource.as_str()).collect()
    }

    /// 无 GPU 的贴图上传去向：记录每次 upload 的像素（句柄 = 上传序号；`update_texture` 只计数）。
    #[derive(Default)]
    struct FakeSink {
        uploads: Vec<fmt_image::Surface>,
        updates: usize,
        /// 具名贴图上传时用的 GPU 缓存 key（`tex_cache::gpu_cache_key`；docs/166 §2）。
        named_keys: Vec<String>,
    }
    impl MapTextureSink for FakeSink {
        fn map_upload_named(&mut self, key: &str, surface: &fmt_image::Surface) -> TextureId {
            self.named_keys.push(key.to_owned());
            self.map_upload(surface)
        }
        fn map_upload(&mut self, surface: &fmt_image::Surface) -> TextureId {
            let id = TextureId(self.uploads.len() as u32);
            self.uploads.push(surface.clone());
            id
        }
        fn map_update(&mut self, _id: TextureId, _surface: &fmt_image::Surface) -> bool {
            self.updates += 1;
            true
        }
    }
    /// docs/147（M4）：`MapScene::open` / `switch_block` 之后是原版 `0x411250(1, 100ms)` 淡入相位
    /// （`phase=FadeIn`），`handle` 在 Armed 前不收输入。旧 M2 测试默认「open 即 Armed」，
    /// 这里按原版 `sub_6208E910` 的 dt 上限 17ms 逐帧推进到 **按钮管理器状态 3 / `is_ready()`**
    /// （M5：淡入完成只到 phase 2 + 状态 2，还要下一次 tick 的 `sub_401CD0` 才 3），
    /// 或淡出把结果派发出来为止。
    /// 返回淡出派发出来的结论（`Selected`）或 `None`（已 Armed / 仍在屏）。
    fn run_fades(m: &mut MapScene) -> MapOutcome {
        for _ in 0..512 {
            let out = m.outcome().clone();
            if out != MapOutcome::None {
                return out;
            }
            if m.is_ready() {
                return MapOutcome::None;
            }
            let _ = m.tick_ms(MAP_FADE_DT_CAP_MS);
        }
        panic!("淡变相位没有收敛：phase={:?} elapsed={}", m.phase(), m.fade_elapsed_ms());
    }

    /// docs/166 §2：切块/进场各步的 debug 耗时（无 GPU：`FakeSink` 的 upload 只记 surface 拷贝，
    /// 不含真实 GPU 上传时间；`tex_cache::clear()` 后第一次访问各块 = 冷缓存，第二轮 = 热缓存）。
    /// 跑法：`cargo test -p desktop --bin desktop --offline bench_map_switch_phase_costs -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_map_switch_phase_costs() {
        use std::time::Instant;
        let Some(assets) = open_assets() else { return };
        let clock = GameClock { day: 2, hour: 12, minute: 0 };
        let state28 = [1u32, 1, 1, 0, 0, 0, 0];
        let flags = [0u8; 256];
        crate::tex_cache::clear();
        let t0 = Instant::now();
        let mut m = MapScene::open(&assets, state28, clock, &flags).expect("open");
        let open_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("[bench] open profile (1st, cold): {:?}", last_open_profile());
        let mut sink = FakeSink::default();
        let (mut tick_sum, mut draw_sum, mut frames) = (0.0f64, 0.0f64, 0u32);
        while !m.is_ready() {
            let t = Instant::now();
            let _ = m.tick_ms(17);
            tick_sum += t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            draw_sum += t.elapsed().as_secs_f64() * 1000.0;
            frames += 1;
        }
        println!(
            "[bench] open {open_ms:.2}ms | entry fade frames {frames} tick {tick_sum:.2}ms draw {draw_sum:.2}ms uploads {} cache {:?}",
            sink.uploads.len(),
            crate::tex_cache::stats()
        );
        for (vi, &target) in [1u32, 2, 3, 0, 1, 2, 3, 0].iter().enumerate() {
            // docs/164：必须点在不透明像素上（图头几何中心可能是透明边）
            let (x, y) = button_center(&m, target as usize);
            let t = Instant::now();
            let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x, y });
            let _ = m.handle(rt_gfx::input::InputEvent::Click { x, y });
            let click_ms = t.elapsed().as_secs_f64() * 1000.0;
            let (mut max_tick, mut max_draw, mut sum_tick, mut sum_draw, mut uploads, mut n) =
                (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0usize, 0u32);
            let mut first_draw = 0.0f64;
            loop {
                let before = sink.uploads.len();
                let t = Instant::now();
                let _ = m.tick_ms(17);
                let d_tick = t.elapsed().as_secs_f64() * 1000.0;
                let t = Instant::now();
                let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
                let d_draw = t.elapsed().as_secs_f64() * 1000.0;
                uploads += sink.uploads.len() - before;
                if n == 0 {
                    first_draw = d_draw;
                }
                max_tick = max_tick.max(d_tick);
                max_draw = max_draw.max(d_draw);
                sum_tick += d_tick;
                sum_draw += d_draw;
                n += 1;
                if m.is_ready() || n > 200 {
                    break;
                }
            }
            println!(
                "[bench] visit {vi} -> BLOCK{}: click {click_ms:.2}ms | frames {n} | tick max {max_tick:.2} sum {sum_tick:.2} | draw max {max_draw:.2} sum {sum_draw:.2} first-draw {first_draw:.2} | uploads {uploads} | block={} tex={} cache {:?}",
                target + 1, m.block(), m.textures.len(), crate::tex_cache::stats()
            );
        }
        // 重新进地图（原版选完事件 → ADV → `\Exit(1)` 再进 map）：新 `MapScene`，`self.textures` 为空；
        // 只有 tex_cache（CPU 解码 LRU）/ GPU 常驻缓存命中才能省掉重解/重传。选最近访问过的 BLOCK4。
        // docs/170：76 张「会被画出/上传」的 map 贴图总解码字节（RGBA8 pixels.len 之和）+ 仅建掩码
        // 而被解码的其它 rects 名字（不上传）。
        let drawn_tex_bytes: usize = m
            .textures
            .keys()
            .filter_map(|k| crate::tex_cache::peek(k))
            .map(|c| c.surface.pixels.len())
            .sum();
        let mask_only_names = m.rects.keys().filter(|k| !m.textures.contains_key(*k)).count();
        println!(
            "[bench] drawn map textures {} → decoded bytes {drawn_tex_bytes} ({:.2} MiB) | rects {} = textures {} + mask-only/unused {} | cache {:?}",
            m.textures.len(),
            drawn_tex_bytes as f64 / 1024.0 / 1024.0,
            m.rects.len(),
            m.textures.len(),
            mask_only_names,
            crate::tex_cache::stats()
        );
        drop(m);
        let t0 = Instant::now();
        let mut m2 = MapScene::open(&assets, [1u32, 1, 1, 3, 0, 0, 0], clock, &flags).expect("re-open");
        let reopen_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("[bench] open profile (re-open): {:?}", last_open_profile());
        let mut sink2 = FakeSink::default();
        let (mut dsum, mut n2) = (0.0f64, 0u32);
        while !m2.is_ready() {
            let _ = m2.tick_ms(17);
            let t = Instant::now();
            let _ = m2.gpu_sprites_with(Some(&assets), &mut sink2, None);
            dsum += t.elapsed().as_secs_f64() * 1000.0;
            n2 += 1;
        }
        println!(
            "[bench] re-open BLOCK4: open {reopen_ms:.2}ms | fade frames {n2} draw sum {dsum:.2}ms uploads {} cache {:?}",
            sink2.uploads.len(),
            crate::tex_cache::stats()
        );
    }

    /// docs/170 基准（`#[ignore]`，debug profile，无 GPU：`FakeSink::map_upload` 只 `surface.clone()`
    /// 进 `Vec` 模拟上传，不含 wgpu/D3D 纹理创建+拷贝+交换链；机器上有并行构建/测试 → 看量级/比值）：
    ///
    /// 1. **冷 open**（清空进程级地图静态缓存 + `tex_cache::clear()`）与 **热 open**（同进程再次
    ///    `MapScene::open`）分段耗时；`open` 实际 `need()` 登记 150 个名字、上传 76 张。
    /// 2. 进场淡入 7 帧 draw → Armed+Armed 空闲：**逐帧预取**（每帧 `prefetch_cpu_step` 解 1 张
    ///    + `gpu_sprites_with` 上传 1 张）直到 `prefetch_pending()==false`；每帧核对
    ///    `sprites()` 与预取前逐项相同（预取不改可见帧）。
    /// 3. 预取完 → 点换块按钮 BLOCK2/3/4/1/2/3/4/1：首次切块 draw max/sum、uploads、帧数；
    ///    切块后新一轮预取（剩余 0 张 → 立即 Done）。
    ///
    /// 跑法：`cargo test -p desktop --bin desktop --offline bench_map_prefetch_costs -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_map_prefetch_costs() {
        use std::time::Instant;
        let Some(assets) = open_assets() else { return };
        let clock = GameClock { day: 2, hour: 12, minute: 0 };
        let state28 = [1u32, 1, 1, 0, 0, 0, 0];
        let flags = [0u8; 256];
        // ── 1) 冷 open（清进程级图头/表缓存 + CPU 解码缓存） ──
        clear_map_static_caches();
        crate::tex_cache::clear();
        let t0 = Instant::now();
        let mut m = MapScene::open(&assets, state28, clock, &flags).expect("open");
        let cold_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!("[bench-prefetch] cold open {cold_ms:.2}ms | {:?}", last_open_profile());
        // 热 open：立刻再开一次（同一进程、不清缓存）。
        let t0 = Instant::now();
        let warm = MapScene::open(&assets, state28, clock, &flags).expect("warm open");
        let warm_ms = t0.elapsed().as_secs_f64() * 1000.0;
        println!(
            "[bench-prefetch] warm open {warm_ms:.2}ms | {:?} | rects {} hit_masks {}",
            last_open_profile(),
            warm.rects.len(),
            warm.hit_masks.len()
        );
        drop(warm);

        // ── 2) 进场淡入 → Armed+Armed（7 帧，预取未开始） ──
        let mut sink = FakeSink::default();
        let (mut entry_draw, mut entry_frames) = (0.0f64, 0u32);
        while !m.is_ready() {
            let _ = m.tick_ms(17);
            let t = Instant::now();
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            entry_draw += t.elapsed().as_secs_f64() * 1000.0;
            entry_frames += 1;
        }
        println!(
            "[bench-prefetch] entry fade: frames {entry_frames} draw sum {entry_draw:.2}ms uploads {} | textures {} | needs_tick {} prefetch_pending {}",
            sink.uploads.len(),
            m.textures.len(),
            m.needs_tick(),
            m.prefetch_pending()
        );
        assert!(m.needs_tick(), "Armed+Armed 空闲但预取未做 → needs_tick 必须为 true 保活帧循环");
        let plan_before = m.sprites();
        // ── 3) 逐帧预取：每帧 tick 里 prefetch_cpu_step 解 1 张 + draw 上传 1 张 ──
        let (mut pf_frames, mut pf_cpu_sum, mut pf_cpu_max, mut pf_draw_sum, mut pf_draw_max) =
            (0u32, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let (mut pf_uploads, mut pf_visible_changed) = (0usize, 0u32);
        let mut guard = 0u32;
        while m.prefetch_pending() && guard < 5000 {
            let t = Instant::now();
            let _ = m.prefetch_cpu_step(Some(&assets));
            let d_cpu = t.elapsed().as_secs_f64() * 1000.0;
            pf_cpu_sum += d_cpu;
            pf_cpu_max = pf_cpu_max.max(d_cpu);
            let before = sink.uploads.len();
            let t = Instant::now();
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            let d_draw = t.elapsed().as_secs_f64() * 1000.0;
            pf_draw_sum += d_draw;
            pf_draw_max = pf_draw_max.max(d_draw);
            pf_uploads += sink.uploads.len() - before;
            pf_frames += 1;
            guard += 1;
            if m.sprites() != plan_before {
                pf_visible_changed += 1;
            }
        }
        let (map_tex_names, map_tex_bytes): (usize, usize) = m
            .textures
            .keys()
            .filter_map(|k| crate::tex_cache::peek(k))
            .fold((0usize, 0usize), |(n, b), c| (n + 1, b + c.surface.pixels.len()));
        println!(
            "[bench-prefetch] prefetch: frames {pf_frames} | cpu-step sum {pf_cpu_sum:.2} max {pf_cpu_max:.2}ms | draw sum {pf_draw_sum:.2} max {pf_draw_max:.2}ms | uploads {pf_uploads} | textures {} / rects {} | visible changed frames {pf_visible_changed} | needs_tick {} pending {} | cache {:?} | all-rect textures {map_tex_names} bytes {map_tex_bytes}",
            m.textures.len(),
            m.rects.len(),
            m.needs_tick(),
            m.prefetch_pending(),
            crate::tex_cache::stats()
        );
        assert!(!m.needs_tick(), "预取完 → needs_tick 必须转 false（不常驻帧循环）");
        assert_eq!(pf_visible_changed, 0, "预取不得改变当前可见 sprites");
        // ── 4) 预取完 → 点块按钮：切块 draw 时间 / 上传数 / 帧数 ──
        for (vi, &target) in [1u32, 2, 3, 0, 1, 2, 3, 0].iter().enumerate() {
            let (x, y) = button_center(&m, target as usize);
            let t = Instant::now();
            let _ = m.handle(rt_gfx::input::InputEvent::PointerDown { x, y });
            let _ = m.handle(rt_gfx::input::InputEvent::PointerUp { x, y });
            let _ = m.handle(rt_gfx::input::InputEvent::Click { x, y });
            let click_ms = t.elapsed().as_secs_f64() * 1000.0;
            let (mut max_draw, mut sum_draw, mut first_draw, mut uploads, mut n) =
                (0.0f64, 0.0f64, 0.0f64, 0usize, 0u32);
            loop {
                let before = sink.uploads.len();
                let _ = m.tick_ms(17);
                let t = Instant::now();
                let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
                let d = t.elapsed().as_secs_f64() * 1000.0;
                if n == 0 {
                    first_draw = d;
                }
                max_draw = max_draw.max(d);
                sum_draw += d;
                uploads += sink.uploads.len() - before;
                n += 1;
                if m.is_ready() || n > 200 {
                    break;
                }
            }
            // 切块后：新一轮预取（剩余名字；已全在 textures → 第一帧即 Done）。
            let (mut pframes, mut pcpu, mut puploads) = (0u32, 0.0f64, 0usize);
            while m.prefetch_pending() && pframes < 5000 {
                let t = Instant::now();
                let _ = m.prefetch_cpu_step(Some(&assets));
                pcpu += t.elapsed().as_secs_f64() * 1000.0;
                let before = sink.uploads.len();
                let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
                puploads += sink.uploads.len() - before;
                pframes += 1;
            }
            println!(
                "[bench-prefetch] visit {vi} -> BLOCK{}: click {click_ms:.2}ms | frames {n} | draw max {max_draw:.2} sum {sum_draw:.2} first-draw {first_draw:.2} | uploads {uploads} | block={} tex={} | post-switch prefetch frames {pframes} cpu {pcpu:.2}ms uploads {puploads} | ready {} needs_tick {} cache {:?}",
                target + 1,
                m.block(),
                m.textures.len(),
                m.is_ready(),
                m.needs_tick(),
                crate::tex_cache::stats()
            );
        }
    }

    /// ★ 0x1CC 快照 → `CHARxx = Wxx` 回落（`sub_40FF90`，伪 C 12814-12828）：
    /// 真 tbi_07 / BLOCK3 / 15:30 的 5 行（attempt2，`OFF_01=0` 通过）的 CHAR 恰为
    /// `W02..W06`；`Wxx` 只在 CHAR 槽号处生效——原版取快照 +328+4*slot 的 dword
    /// 低字节（= `w004..w009`），真实 ga08 存档 `record+0x146` 的 w004..w009 低字节
    /// 就是 `[9,2,2,2,2,2]`。数字 CHAR（tbi_01）完全不看快照。
    #[test]
    fn real_map_wxx_chars_fall_back_to_snapshot_w004_w009_and_numeric_chars_stay() {
        let Some(assets) = open_assets() else { return };
        let clock = GameClock { day: 1, hour: 15, minute: 30 };
        let state28 = [7, 1, 1, 2, 0, 0, 0]; // tbi_07 / state[3]=2 → BLOCK3
        let flags = [0u8; 256];
        let Ok(plain) = MapScene::open(&assets, state28, clock, &flags) else {
            eprintln!("跳过：真资产打不开");
            return;
        };
        assert_eq!(plain.char_fallback(), [0; 6], "默认 open 没有快照 → 回落全 0");
        assert_eq!(
            plain.rows().iter().filter(|r| r.is_some()).count(),
            6,
            "tbi_07 BLOCK3 15:30 应有 6 个有效行（3_0_0001 + 5 个 attempt2：3_1_0002..3_5_0002）"
        );
        for row in 0..6 {
            assert!(
                plain.characters_for_row(row).is_empty(),
                "无快照→Wxx 回落 0→该行不画小人（row {row}）"
            );
        }
        // 真实 ga08 存档 record+0x146 = (9,2,2,2,2,2,41,2,1,2) 的 w004..w009 低字节。
        let snap = MapSnapshot { char_slots: [9, 2, 2, 2, 2, 2], ..MapSnapshot::default() };
        let Ok(m) = MapScene::open_snapshot(&assets, state28, clock, &flags, snap) else {
            eprintln!("跳过：真资产打不开");
            return;
        };
        assert_eq!(m.char_fallback(), [9, 2, 2, 2, 2, 2]);
        // row0 = 3_0_0001（CHAR 全 0）不画；row1..5 = 3_1_0002..3_5_0002，CHAR02..06=W02..W06。
        assert!(m.characters_for_row(0).is_empty(), "CHAR 全 0 的行不看快照、不画小人");
        // slot 值 2 → `"{slot+1}_2"` → pmchr{slot+1}_0.t32；行内非空 CHAR 数=1 → 坐标键 1104+row。
        let expect = [
            (1usize, "pmchr2_0.t32", 245, 101, 1usize),
            (2, "pmchr3_0.t32", 295, 109, 2),
            (3, "pmchr4_0.t32", 348, 115, 3),
            (4, "pmchr5_0.t32", 193, 157, 4),
            (5, "pmchr6_0.t32", 244, 169, 5),
        ];
        for (row, res, x, y, slot) in expect {
            let got = m.characters_for_row(row);
            let want = vec![(res.to_string(), x, y, slot)];
            assert_eq!(
                got, want,
                "tbi_07 BLOCK3 row{row}：W0{} 回落 w00{} = 2 → {res}",
                slot + 1,
                slot + 4
            );
        }
        // 数字 CHAR 不受快照回落影响（CHARxx 首字符为数字 → atoi，原版分支）。
        let numeric_state = [1, 1, 1, 0, 0, 0, 0];
        let c13 = GameClock { day: 2, hour: 13, minute: 7 };
        let Ok(a) = MapScene::open(&assets, numeric_state, c13, &flags) else { return };
        let Ok(b) = MapScene::open_snapshot(&assets, numeric_state, c13, &flags, snap) else { return };
        let mut compared = 0usize;
        for row in 0..a.rows().len() {
            let ca = a.characters_for_row(row);
            if !ca.is_empty() {
                compared += 1;
                assert_eq!(
                    ca,
                    b.characters_for_row(row),
                    "tbi_01 数字 CHAR 的行不应受快照影响（row {row}）"
                );
            }
        }
        assert!(
            compared >= 1,
            "tbi_01 BLOCK1 13:07 应至少有一行数字 CHAR 画出小人（compared={compared}）"
        );
    }

    #[test]
    fn real_map_open_initial_state_has_expected_plan() {
        let mut flags = [0u8; 256];
        flags[204 / 8] &= !(1 << (204 % 8));
        let Some(m) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &flags) else {
            return;
        };
        assert_eq!(m.tbi_no(), 1);
        assert_eq!(m.block(), 0);
        assert_eq!(m.rows().len(), 3);
        assert!(m.rows().iter().all(|r| r.is_some()), "tbi_01 的 3 行 TIME 都是 00:00..23:59");
        // ★ M2 更正（原版 0x40FB60 ctor / 0x410CA0 phase0）：`this[4968] = -1`（无选中）→
        // 初始**没有**焦点；三行 COM 显示当前块（BLOCK1）的**块级说明**（0x4115F0 a3>=BTNMAX）。
        // M1 曾把初始焦点设成第一条有效事件 4（原版没有这个行为）。
        assert_eq!(m.focus(), None, "初始焦点 = 原版 -1（无选中）");
        assert!(m.focus_row().is_none());
        let (com, speaker) = m.displayed_text();
        assert_eq!(com, ["【A区】", "除了艾尔西欧鲁司令室所在的舰桥外，", "还有银河展望公园等设施。"]);
        assert_eq!(speaker, "", "BLOCK1 没有 SPEAKER 键 → 块级说明无说话人");
        assert_eq!(m.displayed_face(), 0, "BLOCK1 没有 FACE 键 → 无 MINIFACE");
        assert_eq!(m.face_resource(), None);

        let plan = m.sprites();
        // 底图：PMBASE.TBM + pmflr00.t32 + PMPBASE0.T32
        let bases: Vec<&str> = plan
            .iter()
            .filter(|s| s.role == MapRole::Base)
            .map(|s| s.resource.as_str())
            .collect();
        assert_eq!(bases.len(), 3, "MAP:BASE + BLOCK:BASE0 + BLOCK:BASE1：{bases:?}");
        for b in ["PMBASE.TBM", "pmflr00.t32", "PMPBASE0.T32"] {
            assert!(bases.contains(&b), "缺底图 {b}：{bases:?}");
        }
        // 窗口 5 个都在
        for win in ["Pawwin.t32", "Pafwin.t32", "Papwin.t32", "Patwin.t32", "Patsc.t32"] {
            assert!(plan.iter().any(|s| s.role == MapRole::Window && s.resource == win), "缺窗口 {win}");
        }
        // ★ M2 新增：PLACE 地名标题图（0x411970 → Bg.tbl[PLACE] "000" → Pap000i.t32）
        let place: Vec<&MapSprite> = plan.iter().filter(|s| s.role == MapRole::Place).collect();
        assert_eq!(place.len(), 1, "应有一张 PLACE 图：{place:?}");
        assert_eq!(place[0].resource, "Pap000i.t32");
        assert_eq!((place[0].x, place[0].y, place[0].w, place[0].h), (39, 20, 177, 15));
        assert_eq!(place[0].priority, 4369);
        // 时钟数字（sub_411BB0）：day=2 一位 → 只画 1 个 Pat2@15；hour=13 → Pat1@55 + Pat3@66；
        // minute=07 → Pat0@95 + Pat7@106。共 5 个图元（day/hour 不补前导零，minute 恒两位）。
        let clock: Vec<(u8, i32, i32, &str)> = plan
            .iter()
            .filter_map(|s| match s.role {
                MapRole::Clock(f) => Some((f, s.x, s.y, s.resource.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(clock.len(), 5, "{clock:?}");
        assert_eq!(clock[0], (0, 15, 40, "Pat2.t32"));
        assert_eq!(clock[1], (1, 55, 58, "Pat1.t32"));
        assert_eq!(clock[2], (1, 66, 58, "Pat3.t32"));
        assert_eq!(clock[3], (2, 95, 58, "Pat0.t32"));
        assert_eq!(clock[4], (2, 106, 58, "Pat7.t32"));
        // 按钮：BLOCK1 BTNMAX=8；每个按钮至少有一张图（0x402130 的可见性分支）。
        let mut buttons: Vec<usize> = plan
            .iter()
            .filter_map(|s| match s.role {
                MapRole::Button(i) => Some(i),
                _ => None,
            })
            .collect();
        buttons.sort_unstable();
        buttons.dedup();
        assert_eq!(buttons, vec![0, 1, 2, 3, 4, 5, 6, 7], "BLOCK1 BTNMAX=8 全部进计划（层序按 priority）");
        // ★ M2 更正（0x402130）：
        // * 按钮 0（当前块，flags 0x4 禁用）→ 300+i = pmfbt00l.t32（M1 曾画 1xx 蓝色）；
        // * 按钮 1..3（换块按钮，flags 0x10920/0x20620/0x30a20，未选中）→ 1xx（4xx 不存在）；
        // * 按钮 4..6（事件按钮，flags 0x12；**初始无焦点**）→ 仅 1xx 常态图（2xx 只在 focused 时画）；
        // * 按钮 7（静态槽，flags 0x4）→ 3xx = PMPB0_90.T32。
        assert_eq!(button_res(&plan, 0), vec!["pmfbt00l.t32"], "当前块指示 = 3xx 锁定图");
        assert_eq!(button_res(&plan, 1), vec!["pmfbt01.t32"]);
        assert_eq!(button_res(&plan, 2), vec!["pmfbt02.t32"]);
        assert_eq!(button_res(&plan, 3), vec!["pmfbt03.t32"]);
        assert_eq!(button_res(&plan, 4), vec!["PMPB0_04L.t32"]);
        assert_eq!(button_res(&plan, 5), vec!["PMPB0_05L.t32"]);
        assert_eq!(button_res(&plan, 6), vec!["PMPB0_06L.T32"]);
        assert_eq!(button_res(&plan, 7), vec!["PMPB0_90.T32"], "静态/空槽按钮用 3xx 图");
        assert!(!m.is_enabled(7));
        assert!(!m.is_enabled(0), "当前块按钮 flags&4 → 不可交互");
        // ★ M2 更正（0x402670/0x4026E0）：焦点环 = **全部未 &4 的按钮**，含 0..3 换块按钮。
        assert_eq!(m.enabled_buttons(), vec![1, 2, 3, 4, 5, 6], "换块按钮 1..3 + 事件按钮 4..6");
        // ★ M2 新增：CHARA 小人（0x411E80）——tbi_01 三行全有非零 CHAR：
        // row0 [0,0,0,0,1,1] → v7=2 → 1204="0,0,0,0" → pmchr5_1/pmchr6_1 @(0,0)；
        // row1 [0,1,1,1,0,0] → v7=3 → 1305="0,0,0,0,0,0" → pmchr2_1/pmchr3_1/pmchr4_1 @(0,0)；
        // row2 [0,2,2,2,2,2] → v7=5 → 1506 → 5 个真实坐标。
        let chars: Vec<&MapSprite> = plan.iter().filter(|s| matches!(s.role, MapRole::Character { .. })).collect();
        assert_eq!(chars.len(), 2 + 3 + 5, "0x411E80 给所有有效行的小人都建对象：{chars:?}");
        let row2: Vec<(String, i32, i32)> = chars
            .iter()
            .filter_map(|s| match s.role {
                MapRole::Character { row: 2, .. } => Some((s.resource.clone(), s.x, s.y)),
                _ => None,
            })
            .collect();
        assert_eq!(
            row2,
            vec![
                // [CHARA] 2_2 → pmchr2_0.t32（值 2 对应 pmchrN_0）；3_2/4_2/5_2/6_2 同理。
                ("pmchr2_0.t32".to_string(), 347, 159),
                ("pmchr3_0.t32".to_string(), 391, 165),
                ("pmchr4_0.t32".to_string(), 403, 208),
                ("pmchr5_0.t32".to_string(), 360, 225),
                ("pmchr6_0.t32".to_string(), 320, 197),
            ],
            "row2 的 5 只小人坐标来自 BLOCK1:1506"
        );
        for c in &chars {
            assert_eq!((c.w, c.h), (32, 32));
            assert_eq!(c.priority, 512, "pmchr 图头 priority");
        }
        let r0: Vec<&str> = chars
            .iter()
            .filter(|s| matches!(s.role, MapRole::Character { row: 0, .. }))
            .map(|s| s.resource.as_str())
            .collect();
        assert_eq!(r0, vec!["pmchr5_1.t32", "pmchr6_1.t32"], "CHAR05/06=1 → CHARA 5_1/6_1");
        let r1: Vec<&str> = chars
            .iter()
            .filter(|s| matches!(s.role, MapRole::Character { row: 1, .. }))
            .map(|s| s.resource.as_str())
            .collect();
        assert_eq!(r1, vec!["pmchr2_1.t32", "pmchr3_1.t32", "pmchr4_1.t32"]);
        // 层序：priority 非降
        let pr: Vec<u32> = plan.iter().map(|s| s.priority).collect();
        assert!(pr.windows(2).all(|w| w[0] <= w[1]), "计划必须按 priority 升序：{pr:?}");
        // 每个精灵都有合法尺寸
        assert!(plan.iter().all(|s| s.w > 0 && s.h > 0));
        // 用户 23:41 截图里的三样东西**不属于 map 的数据**：
        // 「半透明宽文字窗」= ADV `SEL_WIN1`（paswin1.t32，406×116 @(117,144)）；「粉发大立绘」= ADV 立绘
        // （Face.tbl[FACE]）；「Auto/▲/✕」= ADV ui_buttons。map 计划里不许出现它们。
        for s in &plan {
            let low = s.resource.to_ascii_lowercase();
            assert!(!low.starts_with("paswin") && !low.starts_with("pjf") && !low.starts_with("pebtn"), "ADV 图层混进 map 计划：{}", s.resource);
            assert!(
                s.role == MapRole::Base || !(s.w >= 300 && s.h >= 300),
                "map 的非底图对象里没有整屏立绘级的大图：{} {}x{}",
                s.resource,
                s.w,
                s.h
            );
        }
    }

    /// 源码护栏：`AdvScene::sprites()` 里 map 在屏的分支必须是**互斥的 else-if**，
    /// 且该分支内只调 `map.gpu_sprites`（不调 `build_sprites`）——防止旧 ADV 图层
    /// （立绘 / SEL_WIN1 / Auto 按钮）再次叠在 map 上（docs/141 §根因）。
    #[test]
    fn adv_sprites_map_branch_is_exclusive_and_never_calls_build_sprites() {
        let src = include_str!("../adv/mod.rs");
        let map_branch = src
            .find("} else if self.map.is_some() {")
            .expect("AdvScene::sprites() 必须有 map 在屏的 else-if 分支");
        let build = src
            .find("let mut sprites = self.build_sprites(renderer);")
            .expect("AdvScene::sprites() 的 else 分支必须调用 build_sprites");
        assert!(map_branch < build, "map 分支必须在 build_sprites 的 else 之前");
        let seg = &src[map_branch..build];
        assert!(seg.contains("map.gpu_sprites"), "map 分支必须调 map.gpu_sprites");
        assert!(!seg.contains("build_sprites"), "map 分支不得调 build_sprites（ADV 层会叠上来）");
        assert!(seg.contains("self.menu.sprites()"), "map 分支只额外叠暂停菜单");
    }

    #[test]
    fn real_map_pointer_move_click_switches_focus_and_commits() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        // docs/147（M4）：open 后是 100ms 淡入（0x411250(1,100)）→ 旧 M2 测试「open 即可交互」需先推到 Armed。
        run_fades(&mut m);
        // 悬停第 2 个事件按钮（i=5 → row 1：梅尔优… 牌）：三行 COM 切换
        // docs/164：用按钮不透明像素（图头矩形几何中心可能在 alpha 透明边 → 原版命不中）。
        let (x, y) = button_center(&m, 5);
        assert_eq!(m.handle(rt_gfx::input::InputEvent::PointerMove { x, y }), MapOutcome::None);
        assert_eq!(m.focus(), Some(5));
        assert_eq!(m.focus_row().unwrap().com[0], "梅尔优：心情很好！");
        assert_eq!(m.focus_row().unwrap().com[1], "兰花：心情很好！");
        assert_eq!(m.focus_row().unwrap().com[2], "薄荷：心情很好！");
        // ★ M2 更正（0x402130 focused 分支）：按钮 4 回到**只有** 1xx 常态图；
        // 按钮 5 现在是 1xx + 2xx（悬停图叠在常态图上）+ 4xx（flags 0x12 的 &2 → op 卡）。
        let plan2 = m.sprites();
        assert_eq!(button_res(&plan2, 4), vec!["PMPB0_04L.t32"]);
        assert_eq!(button_res(&plan2, 5), vec!["PMPB0_05L.t32", "PMPB0_05f.t32", "PMPOP05.t32"]);
        // 4xx 卡在后（priority 4608 > 窗口 4368）。
        assert_eq!(button_res(&plan2, 5).last().copied(), Some("PMPOP05.t32"));
        // ★ M2 新增：focused 的事件行 FACE → MINIFACE（0x411480）。
        // 实测 tbi_01 只有 row0（1_0_0001）有 FACE=22（→ "022" → paf02_02.t32）；
        // row1/row2 没有 FACE 键 → 0 → 不画脸（原版 0x411480(0) 关闭 MINIFACE）。
        assert!(!plan2.iter().any(|s| s.role == MapRole::Face), "row1 无 FACE 键 → 无 MINIFACE");
        // 点按钮 6（row 2）：选中 → 进入 100ms 淡出；淡出完成（phase 4）→ Selected
        // {script_id=ID(1_2_0001)=1, block=0, event=2}。
        // docs/147（M4）：旧 M1/M2 断言是「点击即回 Selected」；原版 0x410CA0 phase 2 命中后
        // 只置 phase 3 + `0x411250(this,2,100,0,0)`，`sub_4110C0` 在 18501 → phase 4 的下一帧才写请求。
        let (x6, y6) = button_center(&m, 6);
        let out = m.handle(rt_gfx::input::InputEvent::Click { x: x6, y: y6 });
        assert_eq!(out, MapOutcome::None, "点击只进入淡出相位，不立即给结论");
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert_eq!(m.focus(), Some(6));
        // 选中后状态锁定：再点别的不会改（原版 phase 3 淡出中；target 已定）
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Click { x: 0.0, y: 0.0 }), MapOutcome::None);
        assert_eq!(m.focus(), Some(6));
        assert_eq!(run_fades(&mut m), MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
    }

    #[test]
    fn real_map_keyboard_focus_enter_escape_and_tab() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m); // docs/147（M4）：先过 100ms 淡入到 Armed
        // ★ M2 更正：初始 None（原版 -1）。0x4026E0 从 -1 起 next 先试 0：0 是当前块（&4）→
        // 跳过 → 1（换块按钮 BLOCK2）。焦点环含 0..3 换块按钮。
        assert_eq!(m.focus(), None);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(1), "next：从 -1 起 → 0 禁用 → 1");
        let _ = m.handle(rt_gfx::input::InputEvent::Right);
        assert_eq!(m.focus(), Some(2));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(3));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(4), "换块按钮之后是第一条事件按钮");
        let _ = m.handle(rt_gfx::input::InputEvent::Left);
        assert_eq!(m.focus(), Some(3), "Left 反向");
        let _ = m.handle(rt_gfx::input::InputEvent::Right);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(5));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(6));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(1), "循环：7/0 是 &4 静态槽 → 回到 1");
        // Tab 正向 / Shift+Tab 反向（0x410AF0 case 9）。
        let _ = m.handle_tab(false);
        assert_eq!(m.focus(), Some(2), "Tab 正向");
        let _ = m.handle_tab(true);
        assert_eq!(m.focus(), Some(1), "Shift+Tab 反向");
        let _ = m.handle_tab(true);
        assert_eq!(m.focus(), Some(6), "反向越过 0、7（都禁用）到 6");
        // Enter 确认 → 选中按钮 6 的事件（tbi_01 的 1_2_0001 ID=1）
        let out = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(out, MapOutcome::None, "docs/147（M4）：Enter 先进入 100ms 淡出");
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert_eq!(run_fades(&mut m), MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
        // Esc：另开一局，Cancel → Menu；clear_outcome 后菜单已消费，可再次 Cancel。
        let Some(mut m2) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m2); // docs/147（M4）：先过淡入到 Armed（原版淡入期间 Esc 不吃）
        assert_eq!(m2.handle(rt_gfx::input::InputEvent::Cancel), MapOutcome::Menu);
        assert_eq!(m2.outcome(), &MapOutcome::Menu);
        // 菜单关闭（宿主调 clear_outcome）后地图仍在、状态不坏、焦点不丢（原版 0x412470 恢复旧 phase）。
        let _ = m2.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m2.focus(), None, "已决策时输入原样回 Menu、不改状态");
        m2.clear_outcome();
        assert_eq!(m2.outcome(), &MapOutcome::None);
        let _ = m2.handle_tab(false);
        assert_eq!(m2.focus(), Some(1), "菜单往返后 Tab 焦点照常");
        // 焦点在换块按钮 1 → Enter 换到 BLOCK2（state[3] 同步、行/底图/标题图/说明全换）。
        let out = m2.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(out, MapOutcome::None, "换块不是 Selected");
        // docs/147（M4）：换块走 100ms 淡出 → phase 4 派发（block=1）→ 100ms 淡入 → Armed。
        // 旧 M2 断言是「Confirm 返回时 block 已换」；这里先把淡变跑完再查新块。
        assert_eq!(m2.phase(), MapPhase::FadeOut);
        assert_eq!(run_fades(&mut m2), MapOutcome::None, "换块只有淡出→换块→淡入，不产生 Selected");
        assert_eq!(m2.block(), 1);
        assert_eq!(m2.state28()[3], 1);
        assert_eq!(m2.rows().len(), 4);
        assert_eq!(m2.focus(), None, "换块后重建按钮管理器 → 焦点 -1");
        assert_eq!(m2.place_resource(), Some("Pap001i.t32"));
        assert_eq!(m2.displayed_text().0, m2.table().block(1).unwrap().com.clone());
        assert!(m2.sprites().iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE1.T32"));
        assert!(!m2.sprites().iter().any(|s| s.resource == "PMPBASE0.T32"));
    }

    #[test]
    fn real_map_disabled_or_empty_slots_do_not_take_focus_or_click() {
        // tbi_02 + state[3]=1（BLOCK2，4 行）+ 12:00 + 无 flag：
        // 行 0/3 有效（ID 206/209），行 1/2 空槽（2_1_0002 等不满足 ON/OFF/TIME）。
        let Some(assets) = open_assets() else { return };
        let mut state = [2u32, 1, 1, 1, 0, 0, 0];
        let clock = GameClock { day: 0, hour: 12, minute: 0 };
        let mut m = match MapScene::open(&assets, state, clock, &[0u8; 256]) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("跳过：{e}");
                return;
            }
        };
        run_fades(&mut m); // docs/147（M4）：open 后先过 100ms 淡入到 Armed 才收键盘
        assert_eq!(m.block(), 1);
        assert_eq!(m.tbi_no(), 2);
        assert_eq!(m.rows().len(), 4);
        assert!(m.rows()[0].is_some());
        assert!(m.rows()[1].is_none(), "行 1 空槽");
        assert!(m.rows()[2].is_none(), "行 2 空槽");
        assert!(m.rows()[3].is_some());
        // ★ M2 更正：初始无焦点（原版 -1）。
        assert_eq!(m.focus(), None);
        // 键盘环 = 未 &4 且非空槽：按钮 0、2、3（换块；1 是当前块 &4）+ 事件 4、7（5/6 空槽）。
        assert_eq!(m.enabled_buttons(), vec![0, 2, 3, 4, 7]);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(0), "next：-1 → 0（BLOCK2 里按钮 0 是 BLOCK1 的换块按钮，0x520 可用）");
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(2));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(3));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(4));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(7), "空槽 5/6 被跳过");
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(0));
        let _ = m.handle(rt_gfx::input::InputEvent::Up);
        assert_eq!(m.focus(), Some(7), "反向从 0 → 7");
        // 空槽按钮 5/6 显示 3xx 锁定图；且**不能**被悬停（原版 0x401CD0 拒绝 flags&4）。
        // M1 曾断言 hover()==Some(5)（未过 flags 过滤）——按原版更正为 None 且焦点不变。
        let plan = m.sprites();
        let b5 = plan.iter().find(|s| s.role == MapRole::Button(5)).expect("空槽按钮仍画 3xx");
        assert_eq!(b5.resource, "PMPB1_09.t32");
        let b6 = plan.iter().find(|s| s.role == MapRole::Button(6)).expect("空槽按钮 6 有 3xx");
        assert_eq!(b6.resource, "PMPB1_10.t32");
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m.hover(), None, "空槽不可悬停（0x401CD0 跳过 flags&4）");
        assert_eq!(m.focus(), None, "悬停空槽 → 原版 0x401CD0 v2==-1 → this[14]=-1（焦点清空）");
        assert_eq!(
            m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 }),
            MapOutcome::None,
            "点空槽不选中"
        );
        assert_eq!(m.focus(), None, "点空槽不改焦点（仍是 -1）");
        // 按钮 1（当前块，flags 0x4，画 301=pmfbt01l.t32）同样不可点：
        let b1 = plan.iter().find(|s| s.role == MapRole::Button(1)).unwrap();
        assert_eq!(b1.resource, "pmfbt01l.t32", "当前块指示 = 3xx");
        let (x1, y1) = (b1.x as f32 + b1.w as f32 / 2.0, b1.y as f32 + b1.h as f32 / 2.0);
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Click { x: x1, y: y1 }), MapOutcome::None);
        assert_eq!(m.block(), 1, "点当前块按钮不换块");
        // ★ M2：按钮 0 在 BLOCK2 是可用的换块按钮（flags 0x520）→ 点它切回 BLOCK1（原版 0x4110C0 <=3）。
        // M1 曾断言“点按钮 0 不换块”（那时块按钮一律不响应）。
        let b0 = plan.iter().find(|s| s.role == MapRole::Button(0)).unwrap();
        assert_eq!(b0.resource, "pmfbt00.t32");
        // docs/164：图头几何中心落在 alpha 透明边 → 原版不命中；取 100+i 的不透明像素中心。
        let (x0, y0) = button_center(&m, 0);
        assert_eq!(m.hit_button(x0, y0), Some(0));
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Click { x: x0, y: y0 }), MapOutcome::None);
        // docs/147（M4）：点击换块先进入 100ms 淡出，phase 4 派发才真的 apply_block；旧 M2 断言
        // 是「Click 返回时 block 已换」，这里先把淡出→换块→淡入跑完再查。
        assert_eq!(run_fades(&mut m), MapOutcome::None, "换块：淡出→派发→淡入，不产生 Selected");
        assert_eq!(m.block(), 0, "点换块按钮 0 → 回到 BLOCK1（state[3]=0）");
        assert_eq!(m.state28()[3], 0);
        assert_eq!(m.tbi_no(), 2, "tbi 表不变（仍是 tbi_02）");
        assert_eq!(m.rows().len(), 3, "BLOCK1 的 3 行（tbi_02 的 1_x 全空）");
        // tbi_02 的 BLOCK1 三行 TIME=12:00..13:20 + OFF_01=204/205/206；flags 全 0 → 三行都有效。
        assert_eq!(m.rows().iter().filter(|r| r.is_some()).count(), 3, "tbi_02 BLOCK1 在 12:00/零 flag 下三行有效");
        assert!(m.sprites().iter().any(|s| s.role == MapRole::Place && s.resource == "Pap000i.t32"));
        assert!(m.sprites().iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE0.T32"));
        // 换块后 tbi_02 的 BLOCK1 三行都有效 → 换块按钮 1..3 + 事件按钮 4..6 都可交互。
        assert_eq!(m.enabled_buttons(), vec![1, 2, 3, 4, 5, 6]);
        let plan0 = m.sprites();
        assert_eq!(button_res(&plan0, 4), vec!["PMPB0_04L.t32"], "换块后按钮图集换成 BLOCK1 的 PMPB0_*");
        // 回到 BLOCK2（从 fresh open）确认 Selected 的 block 字段。
        let mut m = MapScene::open(&assets, state, clock, &[0u8; 256]).expect("BLOCK2 应能打开");
        run_fades(&mut m); // docs/147（M4）
        let _ = m.handle(rt_gfx::input::InputEvent::Down); // 0
        let _ = m.handle(rt_gfx::input::InputEvent::Up); // 7（反向）
        assert_eq!(m.focus(), Some(7));
        let _ = m.handle_tab(false); // 7 → 0
        assert_eq!(m.focus(), Some(0));
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Confirm), MapOutcome::None);
        assert_eq!(run_fades(&mut m), MapOutcome::None, "docs/147（M4）：换块淡出→派发→淡入后 block=0");
        assert_eq!(m.block(), 0);
        // 重新打开 BLOCK2，直接键盘到 7，Enter → ID 209 / block 1 / event 3
        let mut m = MapScene::open(&assets, state, clock, &[0u8; 256]).expect("BLOCK2 应能打开");
        run_fades(&mut m); // docs/147（M4）
        m.switch_block(2);
        m.switch_block(1);
        run_fades(&mut m); // docs/147（M4）：switch_block 直接换块也会从淡入起步（=重建后的 phase 1）
        assert_eq!(m.block(), 1);
        for _ in 0..5 {
            let _ = m.handle(rt_gfx::input::InputEvent::Down); // 0,2,3,4,7
        }
        assert_eq!(m.focus(), Some(7));
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Confirm), MapOutcome::None);
        // docs/147（M4）：确认后 100ms 淡出，phase 4 的 `sub_4110C0` 才交出 Selected。
        assert_eq!(
            run_fades(&mut m),
            MapOutcome::Selected { script_id: 209, block: 1, event: 3 }
        );
        // 另一个块的默认选择：state[3]=3（BLOCK4，8 行）12:00 → 行 0,2,3,4,7 有效
        state[3] = 3;
        let m = MapScene::open(&assets, state, clock, &[0u8; 256]).expect("BLOCK4 应能打开");
        assert_eq!(m.rows().len(), 8);
        let active: Vec<usize> = m.rows().iter().enumerate().filter_map(|(i, r)| r.as_ref().map(|_| i)).collect();
        assert_eq!(active, vec![0, 2, 3, 4, 7]);
        let enabled = m.enabled_buttons();
        // ★ M2：换块按钮 0、1、2（3 是当前块 &4）也在环里。
        assert_eq!(enabled, vec![0, 1, 2, 4, 6, 7, 8, 11]);
    }

    #[test]
    fn real_map_m2_hover_block_button_shows_that_blocks_text_and_no_face() {
        let Some(mut m) = real_scene(GameClock { day: 1, hour: 9, minute: 30 }, &[0u8; 256]) else { return };
        run_fades(&mut m); // docs/147（M4）：先过 100ms 淡入到 Armed 才轮询鼠标
        let plan = m.sprites();
        // 悬停换块按钮 1（BLOCK2）：COM 显示 BLOCK2 的块级说明；FACE/SPEAKER 来自 BLOCK2（实测都没有 → 无脸）。
        // docs/164：悬停点必须在 pmfbt01.t32 的不透明像素上（图头几何中心是透明边）。
        let (x, y) = button_center(&m, 1);
        assert_eq!(m.handle(rt_gfx::input::InputEvent::PointerMove { x, y }), MapOutcome::None);
        assert_eq!(m.focus(), Some(1));
        let (com, speaker) = m.displayed_text();
        let expect = m.table().block(1).unwrap().com.clone();
        assert_eq!(com, expect);
        assert_eq!(com[0], "【B区】");
        assert_eq!(speaker, "");
        assert_eq!(m.displayed_face(), 0);
        let plan2 = m.sprites();
        assert!(!plan2.iter().any(|s| s.role == MapRole::Face), "块级说明无 FACE → 不画 MINIFACE");
        // 悬停的按钮 1：1xx + 2xx（pmfbt01f.t32 存在；4xx 没有）。
        assert_eq!(button_res(&plan2, 1), vec!["pmfbt01.t32", "pmfbt01f.t32"]);
        // 此时 block 还没变（只是 hover）。
        assert_eq!(m.block(), 0);
        assert!(plan2.iter().any(|s| s.role == MapRole::Place && s.resource == "Pap000i.t32"));
        // 悬停事件按钮 4 → 回 tbi_01 row0 的 COM，FACE=22 → paf02_02.t32。
        // 注意：按钮 4 的 1xx/2xx 图大部分被叠在上面的按钮 5/6 盖住（priority 276/283 > 278/279），
        // 原版 PtCanClick 命中的是**最上层可见图元**；取按钮 4 未被遮住的窄条 (262,150)。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: 262.0, y: 150.0 });
        assert_eq!(m.focus(), Some(4), "按钮 4 只在 x≈252..272 的窄条露出（5/6 盖住其余部分）");
        let plan3 = m.sprites();
        assert_eq!(button_res(&plan3, 4), vec!["PMPB0_04L.t32", "PMPB0_04f.t32", "PMPOP04.t32"]);
        let face = plan3.iter().find(|s| s.role == MapRole::Face).expect("row0 FACE=22 → MINIFACE");
        assert_eq!(face.resource, "paf02_02.t32");
        assert_eq!((face.x, face.y, face.w, face.h, face.priority), (18, 343, 102, 120, 4368));
        // 焦点移到按钮 5 → 它的 MINIFACE 也是 022（同图，0x411480 的缓存键一致）。
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m.focus(), Some(5));
        let plan4 = m.sprites();
        assert_eq!(button_res(&plan4, 5), vec!["PMPB0_05L.t32", "PMPB0_05f.t32", "PMPOP05.t32"]);
        assert!(!plan4.iter().any(|s| s.role == MapRole::Face), "row1 无 FACE → 无 MINIFACE");
        // 空白区 → 焦点 -1 → 回当前块块级说明、无脸、4xx 消失。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: 5.0, y: 470.0 });
        assert_eq!(m.focus(), None);
        assert_eq!(m.displayed_text().0, m.table().block(0).unwrap().com.clone());
        let plan5 = m.sprites();
        assert!(!plan5.iter().any(|s| s.role == MapRole::Face));
        assert!(!plan5.iter().any(|s| s.resource.starts_with("PMPOP")));
        assert_eq!(button_res(&plan5, 5), vec!["PMPB0_05L.t32"]);
    }

    #[test]
    fn real_map_m2_block_switch_by_click_reloads_base_place_buttons_rows_and_chars() {
        // tbi_02、state[3]=1（BLOCK2）在 12:00：行 0/3 有效（ID 206/209）。
        let Some(assets) = open_assets() else { return };
        let clock = GameClock { day: 0, hour: 12, minute: 0 };
        let mut m = MapScene::open(&assets, [2, 1, 1, 1, 0, 0, 0], clock, &[0u8; 256]).expect("BLOCK2 应能打开");
        run_fades(&mut m); // docs/147（M4）：先过 100ms 淡入到 Armed
        let plan = m.sprites();
        // 初始：BLOCK2 的底图/标题/说明；按钮 1 是当前块（3xx），按钮 0 是换块（1xx）。
        assert!(plan.iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE1.T32"));
        assert!(plan.iter().any(|s| s.role == MapRole::Place && s.resource == "Pap001i.t32"));
        assert_eq!(button_res(&plan, 1), vec!["pmfbt01l.t32"]);
        assert_eq!(button_res(&plan, 0), vec!["pmfbt00.t32"]);
        assert_eq!(m.displayed_text().0, m.table().block(1).unwrap().com.clone());
        // tbi_02 的 BLOCK2 行带 Wxx（0x1CC 快照）→ 未接快照，不能解析成具体人物 → 没有小人。
        assert!(!plan.iter().any(|s| matches!(s.role, MapRole::Character { .. })));
        // 点换块按钮 2（BLOCK3）：block → 2；state[3]=2；底图/标题/说明/按钮/行数全换。
        // docs/164：点 pmfbt02.t32 的不透明像素（图头几何中心在透明边 → 原版不命中）。
        let (x2, y2) = button_center(&m, 2);
        assert_eq!(m.hit_button(x2, y2), Some(2));
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Click { x: x2, y: y2 }), MapOutcome::None);
        // docs/147（M4）：换块先 100ms 淡出 → phase 4 派发（apply_block）→ 新块 100ms 淡入。
        assert_eq!(run_fades(&mut m), MapOutcome::None);
        assert_eq!(m.block(), 2);
        assert_eq!(m.state28()[3], 2);
        assert_eq!(m.focus(), None);
        let plan = m.sprites();
        assert!(plan.iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE2.T32"));
        assert!(!plan.iter().any(|s| s.resource == "PMPBASE1.T32"), "旧块底图不再画");
        assert!(plan.iter().any(|s| s.role == MapRole::Place && s.resource == "Pap002i.t32"));
        assert!(!plan.iter().any(|s| s.resource == "Pap001i.t32"));
        assert_eq!(m.displayed_text().0, m.table().block(2).unwrap().com.clone());
        assert_eq!(m.rows().len(), 6);
        // BLOCK3 BTNMAX=13：按钮 2 现在是当前块（3xx），按钮 0、1 是换块（1xx）。
        assert_eq!(button_res(&plan, 2), vec!["pmfbt02l.t32"]);
        assert_eq!(button_res(&plan, 0), vec!["pmfbt00.t32"]);
        assert_eq!(button_res(&plan, 1), vec!["pmfbt01.t32"]);
        assert_eq!(plan.iter().filter(|s| matches!(s.role, MapRole::Button(_))).count(), 13, "BLOCK3 BTNMAX=13 全部有图");
        // 事件按钮用 BLOCK3 的图（104..）而不是 BLOCK2 的（例：button 4 → PMPB2_* 前缀）。
        let b4r = button_res(&plan, 4);
        assert_eq!(b4r.len(), 1);
        assert!(!b4r[0].starts_with("PMPB1_"), "换的是 BLOCK3 的按钮图集：{b4r:?}");
        // Enter 不换块：焦点 None → next 从 0 起（BLOCK3 的按钮 0 可用）→ 0；再 next → 1；Enter → block 1。
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(0));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(1));
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Confirm), MapOutcome::None);
        assert_eq!(run_fades(&mut m), MapOutcome::None); // docs/147（M4）：换块淡出→派发→淡入
        assert_eq!(m.block(), 1, "Enter 在换块按钮上 → 切到 BLOCK2");
        assert!(m.sprites().iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE1.T32"));
        // BLOCK4（state[3]=3，tbi_02 12:00）：行 0,2,3,4,7 有效 → 事件按钮 4,6,7,8,11 可用，且有 4xx 卡。
        let mut m4 = MapScene::open(&assets, [2, 1, 1, 3, 0, 0, 0], clock, &[0u8; 256]).expect("BLOCK4 应能打开");
        run_fades(&mut m4); // docs/147（M4）：先过淡入到 Armed
        assert!(m4.sprites().iter().any(|s| s.role == MapRole::Place && s.resource == "Pap003i.t32"));
        assert!(m4.sprites().iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE3.T32"));
        // docs/164：悬停点取按钮 4 的不透明像素（事件按钮图有透明边）。
        let (xe, ye) = button_center(&m4, 4);
        let _ = m4.handle(rt_gfx::input::InputEvent::PointerMove { x: xe, y: ye });
        assert_eq!(m4.focus(), Some(4));
        let p4f = m4.sprites();
        assert!(button_res(&p4f, 4).iter().any(|r| r.to_ascii_uppercase().starts_with("PMPOP")), "focused 的 events 有 4xx op 卡：{:?}", button_res(&p4f, 4));
        assert!(p4f.iter().any(|s| s.role == MapRole::Face), "BLOCK4 行带 FACE → MINIFACE");
    }

    /// ★ docs/143：底图/窗口/小人的真实图头 `priority` + `status & 2`（加法混合）。
    ///
    /// 原版 `0x401440`（伪 C 179-380）对 `BLOCKn:BASEMAX` 的 `BASE0..BASE{n}` **全部无条件**
    /// `OpenGObj`（`this+88` 数组），`0x4020D0`（695-711）对全部底图 `CGMan::Show(cman, obj, a2)`
    /// → 「BASE0 还是 BASE1 / 什么条件画」的答案是：**两张都画，无 block/时间/flag 条件**。
    /// 真图头：`PMBASE.TBM` prio 256、`PMPBASE0..3` 272、`pmflr00.t32` **800**（不是背景层！它是
    /// (396,12) 234×120 的楼层小图，压在 CHARA 512 之上）、Block 按钮 801/802/803、事件按钮
    /// 274..312、窗口 4352..4385、PLACE 4369、4xx op 卡 4608。
    /// 另外 21 张 `PMPB*_..f.t32` 悬停图的 `status=01000502` → `flags & 2` ⇒ 原版 `CGObj::Render`
    /// 走加法混合（`D3DRS_DESTBLEND = ONE`）；M2 的 `gpu_sprites` 没传 `additive`，这里钉住修复。
    #[test]
    fn real_map_m3_base_layers_priorities_and_additive_hover_follow_headers() {
        let Some(mut m) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &[0u8; 256]) else {
            return;
        };
        run_fades(&mut m); // docs/147（M4）：先过 100ms 淡入到 Armed（hover 只在 phase 2 轮询）
        assert_eq!(m.asset_set(), MapAssetSet::Tex32, "两套都在 → 默认 TEX32（与全局资源索引一致）");
        let plan = m.sprites();
        // 1) 三张底图与真图头逐字段一致（顺序 = priority 升序）。
        let bases: Vec<(&str, u32, i32, i32, i32, i32)> = plan
            .iter()
            .filter(|s| s.role == MapRole::Base)
            .map(|s| (s.resource.as_str(), s.priority, s.x, s.y, s.w, s.h))
            .collect();
        assert_eq!(
            bases,
            vec![
                ("PMBASE.TBM", 256, 0, 0, 640, 480),
                ("PMPBASE0.T32", 272, 103, 134, 434, 156),
                ("pmflr00.t32", 800, 396, 12, 234, 120),
            ],
            "底图 = MAP:BASE + BLOCK1:BASE0(pmflr00) + BLOCK1:BASE1(PMPBASE0)，全是真图头坐标/优先级"
        );
        // 2) 全表 priority 非降（稳定排序）。
        assert!(
            plan.windows(2).all(|w| w[0].priority <= w[1].priority),
            "sprites() 必须按图头 priority 升序：{:?}",
            plan.iter().map(|s| (s.resource.as_str(), s.priority)).collect::<Vec<_>>()
        );
        let at = |res: &str| plan.iter().position(|s| s.resource == res).unwrap_or_else(|| panic!("计划里缺 {res}"));
        let first_char = plan.iter().position(|s| matches!(s.role, MapRole::Character { .. })).expect("block1 有 CHARA 小人");
        assert!(at("PMBASE.TBM") < at("PMPBASE0.T32"), "PMBASE(256) 在舰体轮廓(272)之下");
        assert!(at("PMPBASE0.T32") < first_char, "舰体轮廓(272) 在 CHARA(512) 之下");
        assert!(first_char < at("pmflr00.t32"), "CHARA(512) 在楼层小图(800) 之下 —— pmflr00 不是底层地板图");
        assert!(at("pmflr00.t32") < at("pmfbt01.t32"), "楼层小图(800) 在 Block 按钮(801 常态/802 当前/803 悬停) 之下");
        assert!(at("pmfbt01.t32") < at("Pap000i.t32"), "Block 按钮(801..803) 在 PLACE 标题图(4369) 之下");
        assert_eq!(m.focus(), None);
        // 3) 窗口 / PLACE / 时钟数字 / 当前块按钮的真图头 priority。
        for (res, prio) in [
            ("Pafwin.t32", 4352u32),
            ("Pawwin.t32", 4368),
            ("Papwin.t32", 4368),
            ("Patwin.t32", 4384),
            ("Patsc.t32", 4385),
            ("Pap000i.t32", 4369),
            ("Pat2.t32", 4385),
            ("pmfbt00l.t32", 802),
            ("pmfbt01.t32", 801),
        ]
        {
            let s = plan.iter().find(|s| s.resource == res).unwrap_or_else(|| panic!("计划里缺 {res}"));
            assert_eq!(s.priority, prio, "{res} 的图头 priority");
        }
        assert_eq!(button_res(&plan, 0), vec!["pmfbt00l.t32"], "当前块按钮: 3xx 锁定态(802)");
        assert_eq!(button_res(&plan, 1), vec!["pmfbt01.t32"], "换块按钮: 1xx(801)");
        // 4) 悬停按钮 5：1xx(275, alpha) + 2xx(276, additive) + 4xx POP(4608, alpha)。
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m.focus(), Some(5));
        let hovered = m.sprites();
        let b5s: Vec<&MapSprite> = buttons_of(&hovered, 5);
        assert_eq!(
            b5s.iter().map(|s| (s.resource.as_str(), s.priority, s.additive)).collect::<Vec<_>>(),
            vec![
                ("PMPB0_05L.t32", 275, false),
                ("PMPB0_05f.t32", 276, true),
                ("PMPOP05.t32", 4608, false),
            ],
            "focused 事件按钮 = 100+i(常态,275) + 200+i(悬停,276,加法混合) + 400+i(op 卡,4608)"
        );
        assert!(hovered.windows(2).all(|w| w[0].priority <= w[1].priority), "悬停后仍按 priority 升序");
        // 5) 全图只有 `*f` 悬停图是加法混合（真数据：21 张，全部 status & 2）。
        for s in &hovered {
            let low = s.resource.to_ascii_lowercase();
            let stem = low.strip_suffix(".t32").unwrap_or(&low);
            let is_hover_face = stem.ends_with('f') && stem.starts_with("pmpb");
            assert_eq!(s.additive, is_hover_face, "{} 的 additive", s.resource);
        }
    }

    /// ★ docs/143：TEX16（16-bit 日文套）与 TEX32 同结构。`ga_base.tbl` 的 `[TEX16]`：
    /// `MAP=Map16.tbl / BG=Bg16.tbl / FACE=Face16.tbl`；真资产在 `gadat042.pak`
    /// （`cMBASE.TBM`、`cmfbt*.t32`、`cMPB*.t32`、`cap000i.t32` …，magic `4444`/`1555`/TBM16）。
    /// 这一条钉住：同一套 `MapScene` 走 `MapAssetSet::Tex16` 能算出与 TEX32 完全同布局的计划，
    /// 且每张图都能被 `fmt_image::Surface::decode` 解出来（用户截图那套素材）。
    #[test]
    fn real_map_m3_tex16_tables_and_images_decode_with_same_scene_layout() {
        let Some(assets) = open_assets() else { return };
        let Ok(mut m16) = MapScene::open_with(
            &assets,
            MapAssetSet::Tex16,
            [1, 1, 1, 0, 0, 0, 0],
            GameClock { day: 2, hour: 13, minute: 7 },
            &[0u8; 256],
        ) else {
            eprintln!("跳过：这个数据目录没有完整的 TEX16 一套（Map16/Bg16/Face16 表或 c* 图缺失）");
            return;
        };
        assert_eq!(m16.asset_set(), MapAssetSet::Tex16);
        run_fades(&mut m16); // docs/147（M4）：先过 100ms 淡入到 Armed
        let Some(m32) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &[0u8; 256]) else { return };
        let p32 = m32.sprites();
        let p16 = m16.sprites();
        assert_eq!(p16.len(), p32.len(), "TEX16 与 TEX32 的计划对象数相同");
        for (a, b) in p32.iter().zip(p16.iter()) {
            assert_eq!(
                (a.w, a.h, a.priority, a.role, a.additive),
                (b.w, b.h, b.priority, b.role, b.additive),
                "16-bit 与 32-bit 的尺寸/层级/混合模式必须一致：{} vs {}（位置可以有 16-bit 素材自身的 ±px 差）",
                a.resource, b.resource
            );
            assert_ne!(a.resource, b.resource, "TEX16 应是 c* 另一套资源名");
        }
        // 真图头：16-bit 素材的 pos 与 32-bit 有 ±1~2px 的差异（例：cMPBASE0 是 (102,134)，
        // 32-bit PMPBASE0 是 (103,134)）—— 位置以后端表格/图头为准，不能硬套 32-bit 坐标。
        let b16 = p16.iter().find(|s| s.role == MapRole::Base && s.resource == "cMPBASE0.T32").expect("cMPBASE0");
        assert_eq!(b16.priority, 272);
        let res: Vec<&str> = p16.iter().map(|s| s.resource.as_str()).collect();
        for r in [
            "cMBASE.TBM", "cmflr00.t32", "cMPBASE0.T32", "cawwin.t32", "cafwin.t32", "capwin.t32", "catwin.t32",
            "catsc.t32", "cap000i.t32", "cat2.t32", "cat1.t32", "cat0.t32", "cat7.t32", "cMPB0_05L.t32",
        ] {
            assert!(res.contains(&r), "TEX16 计划缺 {r}: {res:?}");
        }
        // 16-bit 每张图都由现有 fmt_image 解出来（4444=ARGB4444 / 1555=ARGB1555 / TBM colorBits=16）。
        for s in &p16 {
            let bytes = assets.read_path(&s.resource).unwrap_or_else(|e| panic!("读不到 {}：{e}", s.resource));
            let surf = fmt_image::Surface::decode(&bytes).unwrap_or_else(|e| panic!("{} 解码失败：{e}", s.resource));
            assert_eq!((surf.width as i32, surf.height as i32), (s.w, s.h), "{} 解码尺寸 = 图头尺寸", s.resource);
        }
        // 16-bit 套里悬停图同样是加法混合（cMPB0_05f.t32 status=01000D02）。
        let (x5, y5) = button_center(&m16, 5);
        let _ = m16.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let hovered = m16.sprites();
        let f = hovered
            .iter()
            .find(|s| s.role == MapRole::Button(5) && s.resource == "cMPB0_05f.t32")
            .expect("16-bit 悬停图 cMPB0_05f.t32 必须在焦点 5 的计划里");
        assert!(f.additive, "cMPB0_05f.t32 status=01000D02 → additive");
        let pop = hovered.iter().find(|s| s.resource == "cMPOP05.t32").expect("16-bit op 卡 cMPOP05.t32");
        assert_eq!(pop.priority, 4608);
        assert!(!pop.additive, "cMPOP05 status=01000C00 → 普通 alpha");
    }

    /// ★ docs/147 §1（用户 18:3x 截图：我方少红色网格）：根因不在层序/漏画，而在 TBM16 解码布局。
    ///
    /// `PMBASE.TBM`（`MAP:BASE`，640×480，`TBM ` + `colorBits=16`，prio 256）是红网格 + 星云 + 星野底图。
    /// 旧布局 `tbm16-a1r5g5b5`（bit15 当 alpha）→ 本图 **305303/307200 个像素 alpha=0** →
    /// 旧 `upload_if_needed` 用默认 decode 把它几乎整层透明掉，只剩 `PMPBASE0.T32` 的暗星野
    /// （它本身 prio 272 叠在 256 上）。原版格式是 `Rgb565`（D3DFMT_R5G6B5，无 alpha）；M5 跟随
    /// fmt-image 默认改 `Rgb565`，旧 bug 的对照改为显式 `with_tbm16(A1R5G5B5)`。
    #[test]
    fn real_map_m4_pmbase_tbm_decodes_as_rgb555_opaque_and_is_the_first_gpu_sprite() {
        let Some(assets) = open_assets() else { return };
        let bytes = match assets.read_path("PMBASE.TBM") {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过：读不到 PMBASE.TBM（{e}）");
                return;
            }
        };
        // 1) 真图头：TBM 16bpp，640×480。
        assert_eq!(&bytes[..4], b"TBM ");
        let bits = u32::from_le_bytes([bytes[0x20], bytes[0x21], bytes[0x22], bytes[0x23]]);
        assert_eq!(bits, 16, "PMBASE.TBM colorBits");
        // 2) 显式 A1R5G5B5 复现旧 bug（M5 更正：fmt-image 默认已改为原版 Rgb565，不能再拿默认当旧布局）：
        //    绝大多数像素 alpha=0。
        let old = fmt_image::Surface::decode_with(
            &bytes,
            fmt_image::DecodeOptions::with_tbm16(fmt_image::Tbm16Layout::A1R5G5B5),
        )
        .expect("A1R5G5B5 也能解出尺寸");
        assert_eq!((old.width, old.height), (640, 480));
        let old_transparent = old.pixels.chunks_exact(4).filter(|p| p[3] == 0).count();
        assert_eq!(old_transparent, 305_303, "A1R5G5B5 把 R 最高位当 alpha → 305303/307200 透明（旧 bug 的真数据）");
        // 3) 地图用原版 Rgb565 解：全不透明 + 红网格像素在（R 明显高于 G/B）。
        let surf = decode_map_surface(&bytes).expect("Rgb565 解码 PMBASE.TBM");
        assert_eq!((surf.width, surf.height), (640, 480));
        assert_eq!(surf.pixels.len(), 640 * 480 * 4);
        assert_eq!(surf.pixels.chunks_exact(4).filter(|p| p[3] != 0xff).count(), 0, "TBM16 无 alpha 通道 → 全不透明");
        let is_red = |p: &[u8]| p[0] as i32 > p[1] as i32 + 30 && p[0] as i32 > p[2] as i32 + 30 && p[0] > 60;
        let red = surf.pixels.chunks_exact(4).filter(|p| is_red(p)).count();
        assert!(red > 5_000, "红网格像素数 {red}（应为上万）");
        assert_eq!(red, 11_466, "PMBASE.TBM 按 Rgb565 解出的红网格像素数（bit5 恒 0 → 与 Rgb555 同值）");
        // 4) 图元计划：首项 = MAP:BASE（PMBASE.TBM，Base，prio 256，0,0,640×480），且 prio 256 只有这一层。
        let Some(mut m) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &[0u8; 256]) else { return };
        let plan = m.sprites();
        let first = &plan[0];
        assert_eq!(
            (first.resource.as_str(), first.role, first.priority, first.x, first.y, first.w, first.h),
            ("PMBASE.TBM", MapRole::Base, 256, 0, 0, 640, 480),
            "PMBASE.TBM 计划首项（prio 最小）"
        );
        assert_eq!(plan.iter().filter(|s| s.role == MapRole::Base && s.priority == 256).count(), 1);
        assert_eq!(first.alpha, 0, "open 即淡入第 0ms → alpha 0（旧 bug 之外，淡变也让它此刻透明）");
        // 5) 无 GPU 走完 gpu_sprites：记录型 sink 收到的第一张上传就是 640×480 全不透明红网格。
        run_fades(&mut m);
        let mut sink = FakeSink::default();
        let draws = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        assert_eq!(draws.len(), plan.len(), "计划里每张贴图都解码/上传成功（解码失败不再是静默 .ok()? 跳过）");
        assert_eq!(sink.uploads.len(), draws.len());
        assert_eq!(draws[0].texture, TextureId(0), "gpu_sprites 输出首个 = 首次上传的贴图（PMBASE.TBM）");
        assert_eq!(
            (draws[0].x, draws[0].y, draws[0].size, draws[0].alpha, draws[0].additive),
            (0.0, 0.0, Some((640.0, 480.0)), 255, false),
            "首个 SpriteDraw：全屏、Armed 不透明、非加法"
        );
        let up0 = &sink.uploads[0];
        assert_eq!((up0.width, up0.height), (640, 480));
        assert_eq!(up0.pixels, surf.pixels, "上传到 sink 的像素 == Rgb565 解码结果（旧实现是 A1R5G5B5）");
        assert!(up0.pixels.chunks_exact(4).all(|p| p[3] == 255), "上传的 PMBASE 全不透明");
        assert!(up0.pixels.chunks_exact(4).filter(|p| is_red(p)).count() > 5_000, "上传的 PMBASE 含红网格像素");
        // 第二层（PMPBASE0.T32，prio 272）紧随其后；chara/窗口/按钮都是后续句柄。
        assert_eq!(draws[1].texture, TextureId(1));
        assert_eq!((draws[1].x, draws[1].y, draws[1].size), (103.0, 134.0, Some((434.0, 156.0))));
    }

    /// ★ docs/147 §2：淡变相位时间线（全部按机器码）。
    ///
    /// * `sub_4121F0(100)` → 100ms；`sub_6208E910`：`dt=0` 不推进，单帧 `dt` 钳 17ms；
    /// * 淡入 `0x411250(this,1,100,0,0)`：alpha = `elapsed*255/100`，到 100ms 的 18501 → `sub_411060`
    ///   phase 1→2 → Armed（按钮管理器 1→2，下一次轮询 2→3 才收焦点/确认）；
    /// * 淡出 `0x411250(this,2,100,0,0)`：alpha = `255 + elapsed*(0-255)/100`，100ms → phase 4；
    ///   下一帧 `sub_4110C0`：事件 → `Selected`；块按钮 ≤3 → 换块 + 重建 + 再淡入；
    /// * 淡入/淡出期间 `handle` 全吃（返回 None、不改焦点/不选中）；文字层只在 Armed 画。
    #[test]
    fn real_map_m4_fade_phase_timeline_alpha_and_input_gate() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        // ── 起点：FadeIn 0ms，alpha 0，非 Armed ──
        assert_eq!(m.phase(), MapPhase::FadeIn);
        assert_eq!(m.fade_elapsed_ms(), 0);
        assert_eq!(m.fade_alpha(), 0);
        assert!(!m.is_ready());
        assert!(!m.text_visible(), "淡入期间文字层（COM/说话人）Show(0) 不画");
        let plan = m.sprites();
        assert!(plan.iter().all(|s| s.alpha == 0), "第 0ms：所有对象 alpha=0");
        // docs/164：不透明像素（淡入期输入被相位闸门吞掉，与像素无关）
        let (x6, y6) = button_center(&m, 6);
        // ── 淡入期间：鼠标/点击/确认/方向/Tab/BackTab 全部无效 ──
        // M5 按原版更正：Esc（Cancel）不再被忽略 —— `0x410AF0` case 27 在淡入期只写
        // `this+4416=1`，Armed 后第一帧立刻弹菜单（旧 M4 这里曾断言 Cancel 也被吃掉）。
        // 该路径由 `real_map_m5_esc_latch_during_fade_in_is_consumed_on_first_armed_frame` 专测；
        // 本测试不再按 Cancel，否则后续 Armed 帧会被 4416 直接带进 Menu。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x6, y: y6 });
        let _ = m.handle(rt_gfx::input::InputEvent::Confirm);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        let _ = m.handle(rt_gfx::input::InputEvent::BackTab);
        assert_eq!(m.focus(), None, "淡入期间不选焦点（按钮管理器 this[13] 还不是 3）");
        assert_eq!(m.hover(), None);
        assert_eq!(m.phase(), MapPhase::FadeIn, "淡入期间点击/确认不会进入淡出");
        assert_eq!(m.outcome(), &MapOutcome::None);
        // ── dt=0 不推进；单帧上限 17ms；elapsed 17/34/51/68/85 都仍 FadeIn ──
        let _ = m.tick_ms(0);
        assert_eq!(m.fade_elapsed_ms(), 0, "dt=0 不推进（sub_6208E910 开头 if (!a2) return 0）");
        let expect_alpha = [43u8, 86, 130, 173, 216];
        for (i, want) in expect_alpha.iter().enumerate() {
            let _ = m.tick_ms(1_000); // 给 1000ms 也只走 17ms（if (a2>=17) a2=17）
            assert_eq!(m.fade_elapsed_ms(), 17 * (i as u32 + 1));
            assert_eq!(m.phase(), MapPhase::FadeIn, "85ms 还没到 100ms → 仍不可交互");
            assert_eq!(m.fade_alpha(), *want, "淡入 alpha = elapsed*255/100（整数除法）");
            assert!(m.sprites().iter().all(|s| s.alpha == *want), "计划里每张图都带当前 alpha");
            let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
            assert_eq!(m.focus(), None, "第 {}ms 仍不收输入", 17 * (i + 1));
        }
        // ── 第 6 个 tick：elapsed=100 → Armed（18501 哨兵完成 sub_411060 phase 1→2）──
        let _ = m.tick_ms(17);
        assert_eq!(m.fade_elapsed_ms(), 100);
        assert_eq!(m.phase(), MapPhase::Armed);
        // M5 按原版更正：18501 → `sub_411060` 只到 phase 2 + `sub_401CB0` 把按钮管理器 1→2；
        // 第一次 `sub_401CD0` 轮询（下一帧 Update，即使 dt=0）才 2→3 变成可交互。
        assert_eq!(m.manager_state(), MapButtonState::Ready);
        assert!(!m.is_ready(), "phase 2 第一拍管理器还是 2 → handle 仍不收输入");
        let _ = m.tick_ms(0);
        assert_eq!(m.manager_state(), MapButtonState::Armed);
        assert!(m.is_ready(), "下一次轮询（sub_401CD0 case 2）后管理器 3 → Armed");
        assert_eq!(m.fade_alpha(), 255);
        assert!(m.text_visible(), "Armed：sub_410BE0(this,1) 显示全部（含文字层）");
        assert!(m.sprites().iter().all(|s| s.alpha == 255));
        // ── Armed 后 Tab / BackTab 真事件生效（原版 0x410AF0 case 9）──
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        assert_eq!(m.focus(), Some(1), "Tab：-1 → 0(&4 当前块跳过) → 1");
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        assert_eq!(m.focus(), Some(2));
        let _ = m.handle(rt_gfx::input::InputEvent::BackTab);
        assert_eq!(m.focus(), Some(1), "BackTab（Shift+Tab）：上一个 → 1");
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
        assert_eq!(m.focus(), Some(6));
        // ── 确认事件 → FadeOut：0ms 仍 255；隐文字层；输入不响应 ──
        let out = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(out, MapOutcome::None);
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert_eq!(m.fade_elapsed_ms(), 0);
        assert_eq!(m.fade_alpha(), 255, "淡出第 0ms：from = 基 alpha 255（全不透明）");
        assert!(!m.text_visible(), "0x411250 一进来就 Show(0) 文字层 → 淡出中不画 COM/说话人");
        assert_eq!(
            m.sprites().iter().filter(|s| s.role == MapRole::Button(6)).count(),
            3,
            "淡出中按钮仍按当前态（focused 6：1xx+2xx+4xx）在计划里，只带 alpha 212 之类"
        );
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: 0.0, y: 0.0 });
        let _ = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(m.focus(), Some(6), "淡出期间不再接收输入（不改焦点）");
        assert_eq!(m.phase(), MapPhase::FadeOut);
        // ── 淡出 17..85ms：alpha 212,169,125,82,39；到 100ms → Dispatch（phase 4）──
        let expect_out = [212u8, 169, 125, 82, 39];
        for (i, want) in expect_out.iter().enumerate() {
            let _ = m.tick_ms(17);
            assert_eq!(m.fade_elapsed_ms(), 17 * (i as u32 + 1));
            assert_eq!(m.phase(), MapPhase::FadeOut);
            assert_eq!(m.fade_alpha(), *want, "淡出 alpha = 255 + elapsed*(0-255)/100（向 0 截断）");
        }
        let out = m.tick_ms(17);
        assert_eq!(out, MapOutcome::None, "淡出完成的这一帧只是 18501 → phase 3→4，不给结论");
        assert_eq!(m.phase(), MapPhase::Dispatch);
        assert_eq!(m.fade_elapsed_ms(), 100);
        assert!(!m.is_ready(), "Dispatch 期间仍不收输入（原版 phase 4 只等下一帧 sub_4110C0）");
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        assert_eq!(m.focus(), Some(6));
        // ── 下一帧 sub_4110C0：事件 → Selected ──
        let out = m.tick_ms(17);
        assert_eq!(out, MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
        assert_eq!(m.phase(), MapPhase::Armed);
        assert_eq!(m.outcome(), &MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
        assert_eq!(m.pending(), None);

        // ── 换块：FadeOut 100ms → Dispatch/sub_4110C0(<=3 → block=结果) → FadeIn 100ms → Armed ──
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(1), "按钮 1 = BLOCK2 换块");
        let _ = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert_eq!(m.block(), 0, "淡出完成前还是旧块");
        assert_eq!(m.pending(), Some(MapPending::Block(1)));
        for _ in 0..6 {
            let _ = m.tick_ms(17);
        }
        assert_eq!(m.phase(), MapPhase::Dispatch);
        assert_eq!(m.block(), 0, "phase 4 还没派发");
        let out = m.tick_ms(17);
        assert_eq!(out, MapOutcome::None);
        assert_eq!(m.phase(), MapPhase::FadeIn, "换块后重建 = 再次淡入（不是瞬时出现）");
        assert_eq!(m.block(), 1, "sub_4110C0：结果 <= 3 → block = 结果");
        assert_eq!(m.state28()[3], 1);
        assert_eq!(m.fade_elapsed_ms(), 0);
        assert_eq!(m.fade_alpha(), 0);
        assert_eq!(m.focus(), None);
        assert!(!m.text_visible());
        let p = m.sprites();
        assert!(p.iter().any(|s| s.role == MapRole::Base && s.resource == "PMPBASE1.T32" && s.alpha == 0));
        assert!(p.iter().all(|s| s.alpha == 0), "新块第 0ms：全部透明");
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), None, "换块后的淡入期间同样不吃输入");
        run_fades(&mut m);
        assert!(m.is_ready());
        assert_eq!(m.phase(), MapPhase::Armed);
        assert!(m.text_visible());
        assert!(m.sprites().iter().all(|s| s.alpha == 255));
        // ── Esc：原版 sub_412290 直接开菜单（没有淡出；docs/147 更正 lead 的「Esc 前淡出」）──
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Cancel), MapOutcome::Menu);
        assert_eq!(m.phase(), MapPhase::Armed, "Esc 不改地图子相位、不播淡出");
        let _ = m.tick_ms(1000);
        assert_eq!(m.phase(), MapPhase::Armed);
        m.clear_outcome();
        assert!(m.is_ready(), "菜单关闭（clear_outcome）后直接回到 Armed：不重播淡入/不丢焦点");
    }

    // ── M5：按钮 flags / 按下态 / 系统音 / Esc 锁存 / 4417 / 1ms 过渡 / CHARA 32×32 ─────────

    /// docs/143 §7.4 + docs/147 §7：4 块真实按钮 flags 全量扫描。
    ///
    /// * 真实取值集合恰为 `{0x4, 0x12, 0x520, 0x10920, 0x20620, 0x30a20}`；
    /// * 没有任何按钮设 `&1` / `&0x40` / `&0x80` / `&8` / `0x80000000` → 真实路径走
    ///   `PtCanClick`（我方近似）、不静音、点击音都在松开时播、没有隐藏按钮；
    /// * 换块按钮 0..3：当前块那个 = `&4`；其余三个 `&0x20` + 高 16 位 == 按钮下标（目标块号）
    ///   + `0x100..0x800` 吸附象限码按目标块固定为 `0x500/0x900/0x600/0xa00`；
    /// * 非换块可用按钮全部 `0x12 = 0x10|0x2`（禁用/空槽 = `&4`）。
    #[test]
    fn real_map_m5_button_flags_scan_and_target_block_hi16() {
        let Some(assets) = open_assets() else { return };
        let Ok(bytes) = assets.read_path("Map.tbl") else {
            eprintln!("跳过：读不到 Map.tbl");
            return;
        };
        let table = MapTable::parse(&bytes).expect("Map.tbl 解析");
        let mut seen = std::collections::BTreeSet::new();
        let mut enabled_block = 0usize;
        let mut enabled_event = 0usize;
        for def in &table.blocks {
            assert_eq!(def.buttons.len(), def.btn_max as usize);
            for (i, b) in def.buttons.iter().enumerate() {
                seen.insert(b.flags);
                assert_eq!(
                    b.flags & (0x1 | 0x8 | 0x40 | 0x80 | 0x8000_0000),
                    0,
                    "BLOCK{} btn{i} flags={:#x}：真实数据不设 &1/&8/&40/&80/隐藏位",
                    def.block_no + 1,
                    b.flags
                );
                assert!(!b.rect_hit_by_flag());
                assert!(!b.is_sfx_muted_by_flag());
                assert!(!b.plays_click_on_mouse_down());
                assert!(!b.is_hidden_by_flag());
                if i < 4 {
                    if b.is_disabled_by_flag() {
                        assert_eq!(b.flags, 4, "BLOCK{} 当前块按钮应只是 &4", def.block_no + 1);
                        assert_eq!(def.block_no as usize, i, "当前块按钮下标 == BLOCKNO");
                    } else {
                        enabled_block += 1;
                        assert_eq!(b.target_block_hi16(), i as u32, "换块按钮高 16 位 == 目标块号 == 下标");
                        assert_eq!(b.flags & 0x20, 0x20, "换块按钮带 &0x20（原版无消费者）");
                        let want_snap = [0x500u32, 0x900, 0x600, 0xa00][i];
                        assert_eq!(b.flags & 0xf00, want_snap, "目标块 i 的光标吸附象限码");
                    }
                } else if b.is_disabled_by_flag() {
                    assert_eq!(b.flags, 4, "空槽/静态禁用按钮 = &4");
                } else {
                    enabled_event += 1;
                    assert_eq!(b.flags, 0x12, "可用非换块按钮 = 0x10|0x2");
                }
            }
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            vec![0x4, 0x12, 0x520, 0x10920, 0x20620, 0x30a20],
            "4 块真实按钮 flags 的全部取值"
        );
        assert_eq!(enabled_block, 12, "4 块 × 每块 3 个其它换块按钮");
        assert_eq!(enabled_event, 21, "可用非换块（事件/功能）按钮总数");
    }

    /// M5：`MapButton::visible_sprites` 四层显隐 + flags 判据（合成 flags 钉死原版 `sub_402130`）：
    /// `&2` 悬停画 4xx；`&8` 非悬停/禁用画 4xx；`&0x10` 禁用仍保留 1xx；`&0x80000000` 全隐藏；
    /// 空槽按 `0x410CA0` 把 flags 整个覆盖成 4（清掉 0x10/8）；3xx 是禁用 b 层，不是按下态。
    #[test]
    fn map_button_m5_visible_sprites_and_flag_predicates_match_show_slot() {
        let btn = |flags: u32| MapButton {
            flags,
            sprites: [
                Some("n.t32".to_string()),
                Some("f.t32".to_string()),
                Some("b.t32".to_string()),
                Some("o.t32".to_string()),
            ],
            extra: None,
        };
        assert_eq!(btn(0).visible_sprites(false, false, false), vec!["n.t32"]);
        assert_eq!(btn(0).visible_sprites(true, false, false), vec!["n.t32", "f.t32"]);
        assert_eq!(btn(0x12).visible_sprites(false, false, false), vec!["n.t32"]);
        assert_eq!(
            btn(0x12).visible_sprites(true, false, false),
            vec!["n.t32", "f.t32", "o.t32"],
            "&2：悬停/focused 才画 400+i"
        );
        assert_eq!(btn(0x08).visible_sprites(false, false, false), vec!["n.t32", "o.t32"], "&8：非悬停画 400+i");
        assert_eq!(btn(0x08).visible_sprites(true, false, false), vec!["n.t32", "f.t32"], "focused 时 &8 不画 4xx（只看 &2）");
        assert_eq!(btn(0x0a).visible_sprites(true, false, false), vec!["n.t32", "f.t32", "o.t32"], "focused 时 &2 画 4xx");
        assert_eq!(btn(0x04).visible_sprites(false, true, false), vec!["b.t32"], "&4 禁用：只画 3xx");
        assert_eq!(
            btn(0x14).visible_sprites(false, true, false),
            vec!["n.t32", "b.t32"],
            "&0x10：禁用但保留 100+i 常态图（0x4021CE）"
        );
        assert_eq!(
            btn(0x1c).visible_sprites(false, true, false),
            vec!["n.t32", "b.t32", "o.t32"],
            "禁用：100+i(&0x10) + 300+i + 400+i(&8), 不画 200+i"
        );
        assert_eq!(btn(0x1f).visible_sprites(false, true, true), vec!["b.t32"], "空槽：flags 被覆盖为 4");
        assert_eq!(btn(0x8000_0012).visible_sprites(true, false, false), Vec::<&str>::new(), "隐藏位：四层全不画");
        // 判据本身
        let b = btn(0x0001_0920);
        assert!(!b.rect_hit_by_flag());
        assert!(!b.is_disabled_by_flag());
        assert!(!b.is_hidden_by_flag());
        assert!(!b.is_sfx_muted_by_flag());
        assert!(!b.plays_click_on_mouse_down());
        assert!(!b.keeps_normal_when_disabled());
        assert_eq!(b.target_block_hi16(), 1);
        assert!(btn(1).rect_hit_by_flag());
        assert!(btn(0x40).plays_click_on_mouse_down());
        assert!(btn(0x80).is_sfx_muted_by_flag());
        assert!(btn(0x10).keeps_normal_when_disabled());
        assert!(btn(0x8000_0000).is_hidden_by_flag());
    }

    fn button_center(m: &MapScene, i: usize) -> (f32, f32) {
        let plan = m.sprites();
        let s = plan
            .iter()
            .find(|s| s.role == MapRole::Button(i))
            .unwrap_or_else(|| panic!("按钮 {i} 不在计划里"));
        let (cx, cy) = (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0);
        // docs/166：精确命中（alpha mask，impl-map-exact-click）上线后，按钮矩形中心可能是
        // 透明像素 → 不再命中。这里优先用中心，否则在矩形内扫描一个 `hit_button` 真正命中的点
        // （测试只关心「点到按钮 i」；命中语义本身由 hit_button 的专测负责）。
        if m.hit_button(cx, cy) == Some(i) {
            return (cx, cy);
        }
        let mut y = s.y as f32 + 1.0;
        while y < (s.y + s.h) as f32 - 1.0 {
            let mut x = s.x as f32 + 1.0;
            while x < (s.x + s.w) as f32 - 1.0 {
                if m.hit_button(x, y) == Some(i) {
                    return (x, y);
                }
                x += 1.0;
            }
            y += 1.0;
        }
        (cx, cy)
    }

    /// M5：按钮管理器 4/5/6 中间态（`0x4023F0/4024B0/4029F0/401CD0/410CA0`）：
    /// 按下 → Pressed(4)，焦点跟随鼠标（拖到别的按钮就改焦点并播悬停音）；拖到空白松开取消
    /// （回 Armed、不播点击音）；在另一个按钮上松开 → Released(5) 播点击音 → 下一帧轮询 5→6 →
    /// phase 3 淡出。pressed 没有专属贴图：仍是 focused 的 `1xx+2xx+4xx`。
    #[test]
    fn real_map_m5_pressed_state_follows_mouse_drag_cancel_and_system_sounds() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        assert!(m.is_ready());
        assert!(m.drain_sounds().is_empty());
        let (x5, y5) = button_center(&m, 5);
        let (x6, y6) = button_center(&m, 6);
        // pointer hover：只有焦点变化才播 hover（sub_401CD0）。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m.focus(), Some(5));
        assert_eq!(m.drain_sounds(), vec![MapSound::Hover]);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert!(m.drain_sounds().is_empty(), "同一按钮重复 PointerMove 不播第二次");
        // 按下：state 4；flags 0x12 无 &0x40 → 按下不播点击音，也不进淡出。
        let _ = m.pointer_down(x5, y5);
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        assert_eq!(m.phase(), MapPhase::Armed);
        assert!(m.drain_sounds().is_empty(), "无 &0x40：鼠标按下时没有点击音");
        let pressed: Vec<String> = m
            .sprites()
            .into_iter()
            .filter(|s| s.role == MapRole::Button(5))
            .map(|s| s.resource)
            .collect();
        assert_eq!(
            pressed,
            vec!["PMPB0_05L.t32", "PMPB0_05f.t32", "PMPOP05.t32"],
            "pressed(4) 没有专属图：仍是 focused 的 1xx+2xx+4xx（3xx 是禁用 b 层，不是按下图）"
        );
        // 按住拖出到空白 → 焦点跟随为 None；松开 → 取消回 3，不确认不播点击音。
        let _ = m.pointer_move(5.0, 5.0);
        assert_eq!(m.focus(), None, "state 4 仍轮询 sub_401F00 → 焦点跟随鼠标");
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        assert!(m.drain_sounds().is_empty(), "拖到空白只丢焦点，不播音");
        let _ = m.pointer_up(5.0, 5.0);
        assert_eq!(m.manager_state(), MapButtonState::Armed, "拖出松开：state 4→3 取消");
        assert_eq!(m.phase(), MapPhase::Armed);
        assert_eq!(m.outcome(), &MapOutcome::None);
        assert!(m.drain_sounds().is_empty());
        // 按下 5 → 按住拖到 6 → 在 6 上松开：命中==焦点 → 确认的是 6。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let _ = m.drain_sounds();
        let _ = m.pointer_down(x5, y5);
        assert_eq!(m.focus(), Some(5));
        // 通过 `handle(PointerMove)` 也必须在 Pressed(4) 下生效（原版状态 4 仍轮询 sub_401F00）。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
        assert_eq!(m.focus(), Some(6), "按住拖动焦点跟随到 6");
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        assert_eq!(m.drain_sounds(), vec![MapSound::Hover], "拖到新按钮播悬停音");
        let _ = m.pointer_up(x6, y6);
        assert_eq!(m.manager_state(), MapButtonState::Released);
        assert_eq!(m.phase(), MapPhase::Armed, "松开只置 5；phase 3 要等下一帧轮询到 6");
        assert_eq!(m.drain_sounds(), vec![MapSound::Confirm], "松开播点击音 ses_0003");
        let out = m.tick_ms(0);
        assert_eq!(out, MapOutcome::None);
        assert_eq!(m.manager_state(), MapButtonState::Clicked, "sub_401CD0 case 5 → 6");
        assert_eq!(m.phase(), MapPhase::FadeOut, "state==6 && sub_401DF0!=-1 → phase 3");
        assert_eq!(
            run_fades(&mut m),
            MapOutcome::Selected { script_id: 1, block: 0, event: 2 },
            "拖到 6 松开 → 选中的是按钮 6（row 2）"
        );
    }

    /// M5：`&0x40`（点击音改在按下时播；**不是** map 的 mouse-down 确认）与 `&0x80`（静音）。
    #[test]
    fn real_map_m5_flags_0x40_and_0x80_sound_only() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        let (x5, y5) = button_center(&m, 5);
        m.table.blocks[0].buttons[5].flags |= 0x40;
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let _ = m.drain_sounds();
        let _ = m.pointer_down(x5, y5);
        assert_eq!(m.drain_sounds(), vec![MapSound::Confirm], "&0x40：按下命中焦点 → 播点击音");
        assert_eq!(m.phase(), MapPhase::Armed, "0x410CA0 要求 state==6 → &0x40 不会 mouse-down 立即确认");
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        let _ = m.pointer_up(x5, y5);
        assert!(m.drain_sounds().is_empty(), "&0x40：松开不再重复播点击音");
        assert_eq!(m.manager_state(), MapButtonState::Released);
        let _ = m.tick_ms(0);
        assert_eq!(m.manager_state(), MapButtonState::Clicked);
        assert_eq!(m.phase(), MapPhase::FadeOut, "松开后下一帧轮询照样进淡出");

        // &0x80：悬停与点击系统音全部抑制，但交互/淡出不受影响。
        let Some(mut m2) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m2);
        m2.table.blocks[0].buttons[5].flags |= 0x80;
        m2.table.blocks[0].buttons[6].flags |= 0x80;
        let (x5, y5) = button_center(&m2, 5);
        let (x6, y6) = button_center(&m2, 6);
        let _ = m2.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m2.focus(), Some(5));
        assert!(m2.drain_sounds().is_empty(), "&0x80：悬停到静音按钮不播 hover");
        let _ = m2.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
        assert_eq!(m2.focus(), Some(6));
        assert!(m2.drain_sounds().is_empty());
        let _ = m2.pointer_down(x6, y6);
        let _ = m2.pointer_up(x6, y6);
        assert!(m2.drain_sounds().is_empty(), "&0x80：点击也不播点击音");
        assert_eq!(m2.manager_state(), MapButtonState::Released);
        let _ = m2.tick_ms(0);
        assert_eq!(m2.manager_state(), MapButtonState::Clicked);
        assert_eq!(m2.phase(), MapPhase::FadeOut, "静音只抑制声音，不阻止确认");
    }

    /// M5：键盘导航（Tab/方向）→ `sub_402750` 对有效焦点也播 hover；Enter → `sub_4029F0` 播点击音。
    #[test]
    fn real_map_m5_keyboard_nav_and_confirm_system_sounds() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        let _ = m.drain_sounds();
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        assert_eq!(m.focus(), Some(1));
        assert_eq!(m.drain_sounds(), vec![MapSound::Hover], "Tab/方向换到有效焦点 → sub_402750 悬停音");
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        assert_eq!(m.focus(), Some(2));
        assert_eq!(m.drain_sounds(), vec![MapSound::Hover]);
        let _ = m.handle(rt_gfx::input::InputEvent::BackTab);
        assert_eq!(m.focus(), Some(1));
        assert_eq!(m.drain_sounds(), vec![MapSound::Hover]);
        // Enter 在换块按钮上：state 3→5，播点击音；同一调用内的轮询 5→6 → phase 3。
        let _ = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(m.drain_sounds(), vec![MapSound::Confirm], "Enter 确认播点击音 ses_0003");
        assert_eq!(m.manager_state(), MapButtonState::Clicked);
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert_eq!(m.pending(), Some(MapPending::Block(1)));
        assert_eq!(run_fades(&mut m), MapOutcome::None);
        assert_eq!(m.block(), 1, "键盘 Enter 在换块按钮上照常换块");
        assert!(m.is_ready());
    }

    /// M5：`this+4416` Esc 锁存（按 `0x410AF0` case 27 / `0x410CA0` phase 2 消费）。
    ///
    /// * 淡入期间 Esc：`handle` 只置 `esc_latched`，不改 outcome/相位；淡入完成那个 tick 仍不弹，
    ///   下一帧（phase 2 第一个 Update）先看到 4416 → `MapOutcome::Menu`，不重播淡入；
    /// * 淡出期间 Esc（换块）：锁存跨过换块重建，新块淡入完成后同样弹菜单（原版 4416 只在
    ///   `sub_412290`/构造函数清 0）。
    #[test]
    fn real_map_m5_esc_latch_during_fade_in_is_consumed_on_first_armed_frame() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        assert_eq!(m.phase(), MapPhase::FadeIn);
        let _ = m.handle(rt_gfx::input::InputEvent::Cancel);
        assert_eq!(m.outcome(), &MapOutcome::None, "淡入期 Esc 不立刻开菜单");
        assert!(m.esc_latched(), "0x410AF0 case 27：this+4416 = 1");
        assert_eq!(m.phase(), MapPhase::FadeIn);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), None, "淡入期间方向键仍无效");
        for _ in 0..5 {
            let _ = m.tick_ms(17);
        }
        assert_eq!(m.fade_elapsed_ms(), 85);
        assert_eq!(m.outcome(), &MapOutcome::None);
        let _ = m.tick_ms(17);
        assert_eq!(m.phase(), MapPhase::Armed);
        assert_eq!(m.manager_state(), MapButtonState::Ready, "18501 只到 phase 2 + 管理器 2");
        assert_eq!(m.outcome(), &MapOutcome::None, "这一帧只是淡入完成，尚未跑 phase 2 的 4416 判断");
        assert!(m.esc_latched());
        // phase 2 第一个 Update（dt=0 也会跑 410CA0）：4416 → sub_412290 开菜单，不 poll 2→3。
        let out = m.tick_ms(0);
        assert_eq!(out, MapOutcome::Menu, "淡入后第一帧立刻弹菜单（不重播淡入）");
        assert_eq!(m.phase(), MapPhase::Armed);
        assert!(!m.esc_latched(), "sub_412290 清 4416");
        assert_eq!(m.fade_elapsed_ms(), 100, "淡入进度保留");
        assert_eq!(m.fade_alpha(), 255);
        m.clear_outcome();
        let _ = m.tick_ms(0);
        assert_eq!(m.manager_state(), MapButtonState::Armed, "菜单关闭后管理器 2→3 恢复可交互");
        assert!(m.is_ready());

        // 淡出期间 Esc（点换块按钮 1）→ 锁存；换块淡入完成后开菜单。
        let (x1, y1) = button_center(&m, 1);
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x1, y: y1 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        let _ = m.handle(rt_gfx::input::InputEvent::Cancel);
        assert_eq!(m.outcome(), &MapOutcome::None, "淡出期 Esc 只锁存，不打断淡出");
        assert!(m.esc_latched());
        assert_eq!(run_fades(&mut m), MapOutcome::Menu, "换块淡入完成后第一帧消费锁存");
        assert_eq!(m.block(), 1, "锁存不阻止换块派发");
        assert_eq!(m.fade_alpha(), 255);
        m.clear_outcome();
        let _ = m.tick_ms(0);
        assert!(m.is_ready(), "菜单关闭后新块直接 Armed");
    }

    /// M5：`this+4417` 的真实语义**不是 auto**，而是「选事件时正在播的 BGM 做 200ms 淡出，
    /// phase 4 等 `0x4741`（淡出完成消息）再派发」（`0x410D89..0x410DB5` + `0x410A90`）。
    ///
    /// 我方 map 未接 BGM 播放器 → `bgm_playing=false` 时立即派发（旧行为不变）；
    /// 用 `set_bgm_playing(true)` 钉住就绪的等价状态：事件要等 200ms，换块不等。
    #[test]
    fn real_map_m5_4417_waits_for_event_bgm_fade_but_not_block_switch() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        m.set_bgm_playing(true);
        // 换块按钮 1：无 4417 等待。
        let (x1, y1) = button_center(&m, 1);
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x1, y: y1 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(!m.bgm_fade_pending(), "换块（结果 <4）不设 4417、不淡出 BGM");
        for _ in 0..6 {
            let _ = m.tick_ms(17);
        }
        assert_eq!(m.phase(), MapPhase::Dispatch);
        let _ = m.tick_ms(17);
        assert_eq!(m.block(), 1);
        run_fades(&mut m);
        assert!(m.is_ready());
        // 选事件按钮：BGM 在播 → begin_fade_out 设 4417；淡出 100ms 后进入 Dispatch 但暂不派发。
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let row = m.focus_row().expect("事件行").clone();
        let row_index = m.focus().unwrap() - 4;
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(m.bgm_fade_pending(), "事件（结果>=4）且 BGM 在播 → this+4417 = 1");
        assert_eq!(
            m.drain_bgm_ops(),
            vec![MapBgmOp::FadeOut { ms: 200 }],
            "begin_fade_out 同一次调用里排 SetFadeOut(200)（与 SetEffect(2) 同时发出）"
        );
        // ★ docs/166：`0x410D95` 的 `SetFadeOut(sub_4121F0(200))` 与 `0x411250(effect=2,100ms)`
        // 在**同一次 Update**（进 phase 3）里发出 → 4417 的 200ms 计时从 `begin_fade_out` 起
        // 与画面淡出**并行**，不是进了 Dispatch 才开始扣。旧实现/旧测试按串行 100+200ms 写。
        for k in 0..5 {
            let _ = m.tick_ms(17);
            assert_eq!(m.phase(), MapPhase::FadeOut, "第 {} 个 17ms 画面淡出未到 100ms", k + 1);
            assert!(m.bgm_fade_pending(), "BGM 淡出（200ms）比画面淡出慢，此刻仍在计时");
        }
        let _ = m.tick_ms(17);
        assert_eq!(m.phase(), MapPhase::Dispatch, "第 6 个 17ms：画面淡出到 100ms → phase 4");
        assert_eq!(m.outcome(), &MapOutcome::None, "进入 phase 4 但 4417 仍置位 → 不派发");
        assert!(m.bgm_fade_pending(), "已过 102ms，BGM 的 200ms 淡出还剩 98ms");
        // Dispatch 里继续扣：剩 81,64,47,30,13（5 个 tick 仍在等）。
        for k in 0..5 {
            let out = m.tick_ms(17);
            assert_eq!(out, MapOutcome::None, "Dispatch 第 {} 个 17ms 仍在等 BGM 淡完", k + 1);
            assert_eq!(m.phase(), MapPhase::Dispatch);
            assert!(m.bgm_fade_pending());
        }
        assert!(m.drain_bgm_ops().is_empty(), "200ms 未到点前不提前 Stop");
        let out = m.tick_ms(17);
        assert!(!m.bgm_fade_pending(), "总第 12 个 tick = 204ms ≥ 200ms → 0x4741 清 4417");
        assert_eq!(m.drain_bgm_ops(), vec![MapBgmOp::Stop], "0x4741：StopWave + CloseWave");
        assert_eq!(
            out,
            MapOutcome::Selected { script_id: row.id, block: 1, event: row_index as u32 },
            "4417 清零后的同一 tick 的 phase 4 分支 sub_4110C0 派发（与无 BGM 时同一时机）"
        );
    }

    /// M5：`*(game+776)+8 == 0`（GAS1 `unknown_00[2]==0`，`skip_transitions`）→ `sub_4121F0`
    /// 返回 1ms：淡入/淡出各 1 tick 完成，BGM 淡出（200→1ms）也只等 1 tick。
    #[test]
    fn real_map_m5_skip_transitions_uses_one_ms_fade_and_bgm_wait() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        m.set_skip_transitions(true);
        assert!(m.skip_transitions());
        assert_eq!(m.fade_duration_ms(), 1, "sub_4121F0(100) → 1");
        let _ = m.tick_ms(0);
        assert_eq!(m.phase(), MapPhase::FadeIn, "dt=0 仍不推进");
        let _ = m.tick_ms(17);
        assert_eq!(m.fade_elapsed_ms(), 1);
        assert_eq!(m.fade_alpha(), 255);
        assert_eq!(m.phase(), MapPhase::Armed);
        assert_eq!(m.manager_state(), MapButtonState::Ready);
        let _ = m.tick_ms(0);
        assert_eq!(m.manager_state(), MapButtonState::Armed);
        assert!(m.is_ready());

        // 事件 + BGM 在播：画面淡出 1ms、BGM 淡出 1ms（sub_4121F0(200)→1）同一次 Update 发出
        // → 同一个 17ms tick 里两条计时一起到点（4417 在 FadeOut 阶段清 0 + 排 Stop）。
        m.set_bgm_playing(true);
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let row = m.focus_row().expect("事件行").clone();
        let row_index = m.focus().unwrap() - 4;
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(m.bgm_fade_pending());
        assert_eq!(m.drain_bgm_ops(), vec![MapBgmOp::FadeOut { ms: 1 }], "begin_fade_out 排的 SetFadeOut(sub_4121F0(200)=1)");
        let _ = m.tick_ms(17);
        assert_eq!(m.fade_elapsed_ms(), 1);
        assert_eq!(m.phase(), MapPhase::Dispatch, "1ms 淡出 → 1 tick 到 phase 4");
        assert!(!m.bgm_fade_pending(), "1ms BGM 淡出与画面淡出并行 → 同一 tick 清 4417");
        assert_eq!(m.drain_bgm_ops(), vec![MapBgmOp::Stop], "到点即 0x4741 的 Stop+Close");
        let out = m.tick_ms(17);
        assert_eq!(out, MapOutcome::Selected { script_id: row.id, block: 0, event: row_index as u32 });
    }

    /// M5：`sub_401F00` 的 `&1` 矩形前缀判据：连续 `&1` 按钮先用 `200+i` 图头矩形（`sub_402070`），
    /// 命中即返回（先于 `PtCanClick` 的最上层可见图元）。真实数据没有 `&1`，这里给 BLOCK1
    /// 按钮 0..4 置 `&1`：找按钮 4 的 `200+i` 矩形内被上层按钮 5/6 覆盖的点 → 旧近似命中 5/6，
    /// 置 `&1` 后命中的是 4。
    #[test]
    fn real_map_m5_flag_1_rect_prefix_wins_over_pt_can_click_approximation() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        let name = m.table.blocks[0].buttons[4]
            .rect_hit_sprite()
            .expect("真实 BLOCK1 btn4 有 200+i 悬停图")
            .to_owned();
        let r = *m.rects.get(&name.to_ascii_lowercase()).expect("200+i 图头已加载");
        let mut found = None;
        'scan: for yy in r.y..(r.y + r.h) {
            for xx in r.x..(r.x + r.w) {
                let (x, y) = (xx as f32 + 0.5, yy as f32 + 0.5);
                if let Some(j) = m.hit_button(x, y) {
                    if j != 4 {
                        found = Some((x, y, j));
                        break 'scan;
                    }
                }
            }
        }
        let (x, y, before) = found.expect("按钮 4 的 200+i 矩形必须有一部分被上层按钮 5/6 覆盖");
        assert!(before >= 5, "旧 PtCanClick 近似在该点先命中更高 priority 的按钮 {before}");
        for i in 0..=4 {
            m.table.blocks[0].buttons[i].flags |= 1;
        }
        assert_eq!(m.hit_button(x, y), Some(4), "&1 矩形前缀命中 200+i 矩形 → 返回 4（先命中者胜）");
    }

    /// M5 §7：右图 3 个约 44×44 的小人脸源码核对：`0x411E80` 只从 `Map.tbl [CHARA]` 每槽取
    /// **一张** `pmchrN_M.t32`，**全是原生 32×32 T32**，没有第二层表情图 / 没有 SetScale。
    /// （`[CHARA]` 19 条；`pmchr1_1/1_0/1_2` 三个在容器里缺失 → OpenGObj 失败不画；其余 16 张 32×32。）
    #[test]
    fn real_map_m5_chara_images_are_native_32x32_from_chara_table_only() {
        let Some(assets) = open_assets() else { return };
        let bytes = assets.read_path("Map.tbl").expect("Map.tbl");
        let table = MapTable::parse(&bytes).expect("Map.tbl 解析");
        assert_eq!(table.chara.len(), 19, "[CHARA] 条数（0_0 + 18 个槽_表情）");
        let mut present = 0usize;
        let mut missing = Vec::new();
        for (key, name) in &table.chara {
            match assets.read_path(name) {
                Ok(img) => {
                    let s = fmt_image::Surface::decode(&img).unwrap_or_else(|e| panic!("{name} 解码失败：{e}"));
                    assert_eq!((s.width, s.height), (32, 32), "[CHARA] {key} → {name} 原图尺寸");
                    assert!(&img[..4] == b"T32 ", "{name} 是 T32");
                    present += 1;
                }
                Err(_) => missing.push(name.as_str()),
            }
        }
        missing.sort_unstable();
        assert_eq!(missing, vec!["pmchr1_0.t32", "pmchr1_1.t32", "pmchr1_2.t32"], "容器里缺失的 CHARA 图（原版 OpenGObj 失败不画）");
        assert_eq!(present, 16, "实际存在 16 张 32×32 CHARA 图");
        // 真实地图的 Character 精灵（若有）宽高必须就是 32×32，没有额外缩放/表情叠图。
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        let plan = m.sprites();
        for s in plan.iter().filter(|s| matches!(s.role, MapRole::Character { .. })) {
            assert_eq!((s.w, s.h), (32, 32), "Character 精灵 {} 必须原生 32×32（无缩放）", s.resource);
        }
    }

    // ── M5 收尾（docs/156）：地图 BGM（w010 → adv_sound.tbl ADV_BGM）+ 4417 + 菜单返回 ──

    // ── docs/166：卡暗屏 / 闪亮 / 跳帧 的纯状态机回归（不依赖宿主 busy） ─────────────

    /// ★ docs/166 §1：`needs_tick()` 是宿主 `busy()` 的地图判据 —— 只在「还有 dt 驱动的事
    /// 没做完」时为真：FadeIn/FadeOut/Dispatch、管理器 Ready/Released/Clicked、4417 等待、
    /// 4416 锁存。静止在 Armed+Armed 才 false（可以睡眠）。
    #[test]
    fn map_needs_tick_true_through_fade_manager_wait_and_esc_latch_only_false_when_interactive() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        assert_eq!(m.phase(), MapPhase::FadeIn);
        assert!(m.needs_tick(), "FadeIn：淡入只能在 tick_ms 里推进");
        for i in 0..6 {
            let _ = m.tick_ms(17);
            if i < 5 {
                assert_eq!(m.phase(), MapPhase::FadeIn);
                assert!(m.needs_tick(), "FadeIn 第 {} 帧仍需 tick", i + 1);
            }
        }
        assert_eq!(m.phase(), MapPhase::Armed);
        assert_eq!(m.manager_state(), MapButtonState::Ready);
        assert!(m.needs_tick(), "Armed 但管理器 Ready：2→3 的 sub_401CD0 轮询只在 tick_ms 里 → 仍需 tick（否则第一下点击被吞）");
        let _ = m.tick_ms(17);
        assert_eq!(m.manager_state(), MapButtonState::Armed);
        // docs/170：Armed+Armed 空闲但预取未完成（Idle/Active）→ 仍需帧保活预取；
        // 预取完（Done）才回到「静止交互态允许睡眠」。
        assert!(m.needs_tick(), "Armed+Armed 但预取未做 → needs_tick 必须为 true 保活预取帧");
        assert!(m.prefetch_pending());
        let _ = m.prefetch_cpu_step(None); // 测试开关：无 assets → 直接 Done（真实宿主有 assets 会逐帧解码）
        assert!(!m.prefetch_pending());
        assert!(!m.needs_tick(), "Armed+Armed+无等待+无锁存+预取完成 → 静止交互态，允许宿主睡眠");
        // 按下（Pressed）：原版每帧轮询 sub_401F00 → 仍需 tick。
        let (x1, y1) = button_center(&m, 1);
        let _ = m.pointer_move(x1, y1);
        assert_eq!(m.focus(), Some(1));
        assert!(!m.needs_tick(), "PointerMove 走事件路径，已处理完焦点，不需要额外 tick");
        let _ = m.pointer_down(x1, y1);
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        assert!(m.needs_tick(), "Pressed：按住期间仍需逐帧轮询");
        let _ = m.pointer_up(x1, y1);
        assert_eq!(m.manager_state(), MapButtonState::Released);
        assert!(m.needs_tick(), "Released：5→6 只在 tick_ms 的 poll_manager");
        let _ = m.tick_ms(17);
        assert_eq!(m.phase(), MapPhase::FadeOut, "tick 把 Released→Clicked→begin_fade_out");
        assert!(m.needs_tick(), "FadeOut：淡出只能在 tick_ms 里推进");
        // 淡入期按 Esc 锁存 → 进入 Armed 后还要一次 tick 才能消费 → needs_tick 保持 true。
        let Some(mut e) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        let _ = e.handle(rt_gfx::input::InputEvent::Cancel);
        assert!(e.esc_latched(), "淡入期 Cancel → 只锁存");
        for _ in 0..5 {
            let _ = e.tick_ms(17);
        }
        assert_eq!(e.fade_elapsed_ms(), 85);
        assert_eq!(e.outcome(), &MapOutcome::None);
        let _ = e.tick_ms(17); // 第 6 个 tick：elapsed=100 → Armed + Ready；lock 还在
        assert_eq!(e.phase(), MapPhase::Armed);
        assert_eq!(e.manager_state(), MapButtonState::Ready);
        assert_eq!(e.outcome(), &MapOutcome::None, "锁存要等 Armed 后的第一帧 tick_ms 才变成 Menu");
        assert!(e.needs_tick(), "Armed + esc_latched → 仍需要 tick");
        let out = e.tick_ms(0);
        assert_eq!(out, MapOutcome::Menu);
        e.clear_outcome();
        let _ = e.tick_ms(0);
        assert_eq!(e.manager_state(), MapButtonState::Armed);
        assert!(e.prefetch_pending(), "回地图 Armed 后 docs/170 空闲预取重新待做");
        let _ = e.prefetch_cpu_step(None); // 测试开关：无 assets → Done
        assert!(!e.needs_tick());
    }

    /// ★ docs/166 §1：`Dispatch`（原版 phase 4，淡出已完成）的对象 alpha 必须是 **0**：
    /// `sub_6208E910` 到点后 `+0x46 = to = 0`；`0x411060` phase 3→4 只改子相位。旧实现给
    /// `Dispatch` 返回 255（`Armed|Dispatch => base`）→ 每次换块/选事件都「淡到黑 → 整屏亮一下
    /// → 再黑/再淡入」；有 BGM 时这段回弹亮度持续 200ms。本测试钉住：淡出完成后每一帧
    /// `fade_alpha()==0` 且 `sprites()` 全部 alpha=0，直到 dispatch。
    #[test]
    fn map_dispatch_alpha_is_zero_and_sprites_never_pop_back_to_opaque_after_fade_out() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        assert!(m.is_ready());
        m.set_bgm_playing(true);
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        let mut alphas = vec![m.fade_alpha()];
        let mut sprites_all_zero_at_dispatch = false;
        for _ in 0..11 {
            let out = m.tick_ms(17);
            assert_eq!(out, MapOutcome::None, "BGM 淡出 200ms 并行计时，前 11 帧不派发");
            alphas.push(m.fade_alpha());
            if m.phase() == MapPhase::Dispatch {
                let plan = m.sprites();
                assert!(!plan.is_empty(), "Dispatch 帧计划非空（对象都在，只是 alpha=0）");
                assert!(
                    plan.iter().all(|s| s.alpha == 0),
                    "Dispatch 帧（等 BGM 淡出的 {} 个 17ms）所有对象 alpha=0，不许画成 255",
                    alphas.len()
                );
                sprites_all_zero_at_dispatch = true;
                assert!(!m.text_visible(), "Dispatch 期间文字层仍隐藏");
            }
        }
        assert!(
            sprites_all_zero_at_dispatch,
            "必须经过 Dispatch 帧（BGM 200ms 比画面 100ms 长）"
        );
        assert_eq!(
            alphas,
            vec![255u8, 212, 169, 125, 82, 39, 0, 0, 0, 0, 0, 0],
            "淡出 255→…→39→Dispatch 0×6；回弹 255 是旧 bug"
        );
        // 12 帧后到点 → Selected。
        let out = m.tick_ms(17);
        assert!(matches!(out, MapOutcome::Selected { .. }));
    }

    /// ★ docs/166 §2：地图贴图解码接入 `tex_cache`（按 DecodeOptions 分键）：
    /// * `map_decode_options()` == `fmt_image::DecodeOptions::default()`（当前默认 Rgb565）→
    ///   `gpu_cache_key` 就是小写资源名（不带 `#tbm16=` 后缀）→ 与其它模块同名图共享同一份
    ///   解码结果 / GPU 常驻条目；
    /// * `gpu_sprites_with` 的具名贴图走 `map_upload_named(key)`（真实 Renderer →
    ///   `upload_cached(key)`，测试 FakeSink 记录 key）；文字画布仍走独占 `map_upload`；
    /// * 同一张图第二次 `decode_image_detailed` 返回同一 `Arc`（缓存命中，零解码）；
    ///   像素与 `decode_map_surface` 逐字节一致（Rgb565 解码未被缓存替换改变）。
    #[test]
    fn map_textures_go_through_tex_cache_with_default_gpu_key_and_keep_pixels() {
        use std::sync::Arc;
        let Some(assets) = open_assets() else { return };
        let opts = map_decode_options();
        assert_eq!(opts, fmt_image::DecodeOptions::default(), "地图 Rgb565 == 当前 fmt-image 默认");
        assert_eq!(
            crate::tex_cache::gpu_cache_key("PMPBASE1.T32", opts),
            "pmpbase1.t32",
            "默认选项 → GPU 缓存 key 是小写名，无 #tbm16= 后缀"
        );
        assert_ne!(
            crate::tex_cache::gpu_cache_key("PMBASE.TBM", fmt_image::DecodeOptions::with_tbm16(fmt_image::Tbm16Layout::A1R5G5B5)),
            crate::tex_cache::gpu_cache_key("PMBASE.TBM", opts),
            "不同 DecodeOptions 必须分键（不会串像素）"
        );
        // 缓存命中：同一张图第二次拿到同一个 Arc（不是重新解码的新 Surface）。
        let a = crate::tex_cache::decode_image_detailed(&assets, "PMPBASE1.T32", opts).expect("decode PMPBASE1");
        let b = crate::tex_cache::decode_image_detailed(&assets, "PMPBASE1.T32", opts).expect("decode PMPBASE1 again");
        assert!(Arc::ptr_eq(&a, &b), "第二次解码必须命中进程级 tex_cache（同一 Arc）");
        let want = decode_map_surface(&assets.read_path("PMPBASE1.T32").unwrap()).unwrap();
        assert_eq!(a.surface.pixels, want.pixels, "经缓存解出的像素与 decode_map_surface 逐字节一致");
        assert_eq!((a.width, a.height), (want.width, want.height));
        // gpu_sprites_with：具名贴图走 map_upload_named（key = gpu_cache_key）；文字画布（font=None 不画）
        // → named_keys 不含文字画布；FakeSink 的 map_upload 仍按上传次序发 TextureId。
        let Some(mut m) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &[0u8; 256]) else { return };
        run_fades(&mut m);
        let mut sink = FakeSink::default();
        let plan = m.sprites();
        let draws = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        assert_eq!(draws.len(), plan.len(), "文字画布不画时 draws == 贴图计划");
        assert_eq!(sink.named_keys.len(), plan.len(), "每张具名贴图都经 map_upload_named");
        assert!(sink.named_keys.iter().all(|k| !k.contains('#')), "全部是默认选项 key：{}.", sink.named_keys.join(","));
        assert_eq!(sink.named_keys[0], "pmbase.tbm", "第一张是 MAP:BASE（PMBASE.TBM）");
        assert!(sink.named_keys.iter().any(|k| k == "pmpbase0.t32"));
        // 第二帧（同场景）：全部命中 self.textures → 不再请求上传/解码。
        let draws2 = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        assert_eq!(draws2.len(), plan.len());
        assert_eq!(sink.named_keys.len(), plan.len(), "同场景第二帧零上传（textures 表命中）");
    }

    /// 真资产 + 指定 `w010`（快照 +352）打开地图（新游戏 28B：`[1,1,1,0,0,0,0]`）。
    fn real_scene_with_bgm(clock: GameClock, bgm_id: u16) -> Option<MapScene> {
        let assets = open_assets()?;
        let snapshot = MapSnapshot {
            char_slots: [0u8; 6],
            bgm_id,
        };
        match MapScene::open_snapshot(&assets, [1, 1, 1, 0, 0, 0, 0], clock, &[0u8; 256], snapshot) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("跳过：{e}");
                None
            }
        }
    }

    /// ★ docs/156（原版 `0x40ED80` 12000 区 / 0x40EF3A..0x40EF70）：地图 BGM 曲目 =
    /// 0x1CC 快照 +352 = VM `w010`（低 16 位）→ `adv_sound.tbl [ADV_BGM]` ordinal key →
    /// 文件名（this+4418）。真实数据：41 → `BGM_A20.wav`（0220.scn 末尾 `w010 = 41`）；
    /// 26 → `BGM_A07.wav`（1040/1048 等 `w010 = 026`）。`!config[6]` 才起播。
    #[test]
    fn real_map_bgm_w010_resolves_adv_bgm_table_and_init_play_action() {
        let Some(mut m) = real_scene_with_bgm(GameClock { day: 2, hour: 12, minute: 0 }, 41) else { return };
        assert_eq!(m.bgm_id(), 41, "快照 +352（w010）低 16 位 → ADV_BGM key");
        assert_eq!(m.bgm_file(), Some("BGM_A20.wav"), "ADV_BGM[41] = BGM_A20.wav（真表）");
        assert!(!m.bgm_playing(), "open 本身不播：bgm_playing 是宿主回写的真实通道状态");
        assert!(m.drain_bgm_ops().is_empty(), "open 不直接排 op（宿主先设 skip/mute 再 begin_initial_bgm）");
        m.set_bgm_muted(false);
        m.begin_initial_bgm();
        assert_eq!(
            m.drain_bgm_ops(),
            vec![MapBgmOp::Play { id: 41, file: "BGM_A20.wav".into(), fade_out_ms: 200 }],
            "config[6]==0 → 0x40ED80 起播：loop、无淡入、后续 SetFadeOut(200ms)"
        );
        m.begin_initial_bgm();
        assert!(m.drain_bgm_ops().is_empty(), "Init 起播只一次（原版 this+4678 缓存）");

        let Some(m26) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 26) else { return };
        assert_eq!(m26.bgm_id(), 26, "w010 = 026（atoi 26）");
        assert_eq!(m26.bgm_file(), Some("BGM_A07.wav"), "ADV_BGM[26] = BGM_A07.wav（真表）");

        // id 0 / 表外 id → 不播（原版 GetStrFromIdx 失败 → this+4418 空串）
        let Some(mut m0) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 0) else { return };
        assert_eq!(m0.bgm_file(), None);
        m0.begin_initial_bgm();
        assert!(m0.drain_bgm_ops().is_empty());
        let Some(mut m9) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 9999) else { return };
        assert_eq!(m9.bgm_file(), None, "ADV_BGM 没有 9999 → 无曲目");
        m9.begin_initial_bgm();
        assert!(m9.drain_bgm_ops().is_empty());

        // config[6]!=0（BGM 静音）：Init 不播，但 this+4418 路径仍写进 bgm_file（供 sub_412470 重播）
        let Some(mut mm) = real_scene_with_bgm(GameClock { day: 2, hour: 12, minute: 0 }, 41) else { return };
        mm.set_bgm_muted(true);
        mm.begin_initial_bgm();
        assert!(mm.drain_bgm_ops().is_empty(), "config[6]!=0 → 0x40ED80 不起播");
        assert_eq!(mm.bgm_file(), Some("BGM_A20.wav"), "路径仍被解析/保留");

        // 关闭过渡（config[2]==0，skip_transitions）：sub_4121F0(200) → 1ms
        let Some(mut ms) = real_scene_with_bgm(GameClock { day: 2, hour: 12, minute: 0 }, 41) else { return };
        ms.set_skip_transitions(true);
        ms.begin_initial_bgm();
        assert_eq!(
            ms.drain_bgm_ops(),
            vec![MapBgmOp::Play { id: 41, file: "BGM_A20.wav".into(), fade_out_ms: 1 }]
        );
    }

    /// ★ docs/156：4417 只在**真实** `bgm_playing`（宿主回写 `ChannelSet::is_bgm_playing`）为真时
    /// 置位；换块不置位不排 op；选事件 → FadeOut{200}；宿主开始淡出（IsPlaying 先变 false）
    /// **不取消** 200ms 等待；到点后才排 `Stop`（0x4741 → sub_403490 + sub_4034B0）。
    #[test]
    fn real_map_bgm_4417_waits_200ms_only_while_real_playing_then_emits_fadeout_and_stop() {
        let Some(mut m) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 41) else { return };
        m.begin_initial_bgm();
        assert_eq!(m.drain_bgm_ops().len(), 1, "Init 的 Play op");
        m.set_bgm_playing(true); // 宿主已把 Play 落到 ChannelSet 后的真实回写
        run_fades(&mut m);
        assert!(m.is_ready());

        // 换块（按钮 1）：结果 <4 → 不设 4417、不碰 BGM
        let (x1, y1) = button_center(&m, 1);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x1, y: y1 });
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x1, y: y1 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(!m.bgm_fade_pending(), "换块不设 4417");
        assert!(m.drain_bgm_ops().is_empty(), "换块不 SetFadeOut/不停止 BGM");
        assert!(m.bgm_playing());
        for _ in 0..6 {
            let _ = m.tick_ms(17);
        }
        assert_eq!(m.phase(), MapPhase::Dispatch);
        let _ = m.tick_ms(17);
        assert_eq!(m.block(), 1, "换到 BLOCK2");
        assert!(m.bgm_playing(), "换块后 BGM 仍在播（0x4110C0 不触碰 this+16）");
        run_fades(&mut m);
        assert!(m.is_ready());

        // 选事件（BLOCK2 的按钮 5）
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let row = m.focus_row().expect("事件行").clone();
        let row_index = m.focus().unwrap() - 4;
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(m.bgm_fade_pending(), "事件且 BGM 在播 → 4417 = 1");
        assert_eq!(m.drain_bgm_ops(), vec![MapBgmOp::FadeOut { ms: 200 }], "sub_403540(B, sub_4121F0(200))");
        // 宿主执行 FadeOut（stop_bgm → 槽取走）后真实 is_bgm_playing=false：
        // 但 4417 的等待只由 0x4741 到达（200ms）清 0，不许被 IsPlaying=false 清掉。
        m.set_bgm_playing(false);
        assert!(m.bgm_fade_pending(), "IsPlaying=false 不取消 0x4741 的 200ms 等待");
        // ★ docs/166：4417 的 200ms 从 begin_fade_out 起与 100ms 画面淡出并行计时。
        for _ in 0..5 {
            let _ = m.tick_ms(17);
            assert_eq!(m.phase(), MapPhase::FadeOut, "画面淡出 100ms 未到（BGM 淡出不计入画面时长）");
            assert!(m.bgm_fade_pending());
        }
        let _ = m.tick_ms(17);
        assert_eq!(m.phase(), MapPhase::Dispatch);
        assert_eq!(m.outcome(), &MapOutcome::None, "phase 4 但 4417 仍置位 → 不派发");
        assert!(m.bgm_fade_pending());
        for k in 0..5 {
            let out = m.tick_ms(17);
            assert_eq!(out, MapOutcome::None, "Dispatch 第 {} 个 17ms 仍在等 BGM 淡完", k + 1);
            assert!(m.bgm_fade_pending());
        }
        assert!(m.drain_bgm_ops().is_empty(), "200ms 未到点前不提前 Stop");
        let out = m.tick_ms(17);
        assert!(!m.bgm_fade_pending(), "第 12 个 tick 到 204ms ≥ 200ms → 0x4741 清 4417");
        assert_eq!(
            out,
            MapOutcome::Selected { script_id: row.id, block: 1, event: row_index as u32 }
        );
        assert_eq!(m.drain_bgm_ops(), vec![MapBgmOp::Stop], "0x4741：StopWave + CloseWave");
        assert!(!m.bgm_playing());
    }

    /// ★ docs/156：没有 BGM（无 w010 曲目 / 静音未播）→ `bgm_playing=false` → **旧行为**：
    /// 选事件不设 4417、不排 BGM op，淡出完成后的下一 tick 立即派发。
    #[test]
    fn real_map_without_bgm_keeps_4417_immediate_dispatch() {
        let Some(mut m) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 0) else { return };
        m.begin_initial_bgm();
        assert!(m.drain_bgm_ops().is_empty());
        assert!(!m.bgm_playing());
        run_fades(&mut m);
        assert!(m.is_ready());
        let (x5, y5) = button_center(&m, 5);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        let row = m.focus_row().expect("事件行").clone();
        let row_index = m.focus().unwrap() - 4;
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 });
        assert_eq!(m.phase(), MapPhase::FadeOut);
        assert!(!m.bgm_fade_pending(), "无 BGM → 4417 不置位（旧行为）");
        assert!(m.drain_bgm_ops().is_empty());
        for _ in 0..6 {
            let _ = m.tick_ms(17);
        }
        assert_eq!(m.phase(), MapPhase::Dispatch);
        let out = m.tick_ms(17);
        assert_eq!(
            out,
            MapOutcome::Selected { script_id: row.id, block: 0, event: row_index as u32 },
            "无 4417 → 下一 tick 立即派发，不额外等 200ms"
        );
        assert!(m.drain_bgm_ops().is_empty(), "无 BGM 不发 FadeOut/Stop");
    }

    /// ★ docs/156（原版 `sub_412290` / `sub_412470` 反汇编）：
    /// * Esc **不停/不淡出** BGM（0x412290..0x41246F 无 sub_4034xx 调用；暂停菜单无 BGM）；
    /// * Esc 时 `4417 = config[6] != 0`（当时是否静音）；
    /// * 菜单返回只在 `4417==1 && config[6]==0`（静音→菜单里取消静音）时重开 BGM。
    #[test]
    fn real_map_bgm_esc_keeps_playing_and_menu_return_reopens_only_muted_to_unmuted() {
        let Some(mut m) = real_scene_with_bgm(GameClock { day: 2, hour: 12, minute: 0 }, 41) else { return };
        m.begin_initial_bgm();
        let _ = m.drain_bgm_ops();
        m.set_bgm_playing(true);
        run_fades(&mut m);
        assert!(m.is_ready());

        // (1) 播放中 Esc：4417 = 0；BGM 不停、不淡出
        m.on_menu_open(false);
        assert!(m.in_menu(), "主相位挂起（原版 4396=3）");
        assert!(m.bgm_playing(), "Esc 不触碰 this+16 → BGM 继续播");
        assert!(m.drain_bgm_ops().is_empty(), "Esc 不排 FadeOut/Stop");
        assert!(!m.on_menu_return(false), "4417=0 → 不重开（本来就没停）");
        assert!(!m.in_menu());
        assert!(m.drain_bgm_ops().is_empty());
        assert!(m.bgm_playing(), "返回后仍在播");

        // (2) 播放中 Esc → 菜单里静音（config[6]=1）→ 返回：不重开（4417=0）
        m.on_menu_open(false);
        assert!(!m.on_menu_return(true));
        assert!(m.drain_bgm_ops().is_empty());
        m.set_bgm_playing(false); // 宿主静音时 sub_4035A0 关闭 wave

        // (3) 静音中 Esc（4417=1）→ 仍静音返回（config[6]!=0）：不重开
        m.on_menu_open(true);
        assert!(!m.on_menu_return(true));
        assert!(m.drain_bgm_ops().is_empty());

        // (4) 静音中 Esc（4417=1）→ 菜单里取消静音（config[6]=0）→ 返回：
        //     sub_4033B0(this+16, this+4418) + sub_403420(B, 1, 0, 0) 重开
        m.on_menu_open(true);
        assert!(m.on_menu_return(false), "4417==1 && config[6]==0 → 重开 BGM");
        assert_eq!(
            m.drain_bgm_ops(),
            vec![MapBgmOp::Play { id: 41, file: "BGM_A20.wav".into(), fade_out_ms: 200 }],
            "用 this+4418 的路径（ADV_BGM[41]）重开，不是重读 w010"
        );
        assert!(!m.on_menu_return(false), "返回只生效一次");
        assert!(m.drain_bgm_ops().is_empty());

        // (5) Init 时就是静音（从未播过）：this+4418 路径仍在 → 同样可被 sub_412470 重播
        let Some(mut m2) = real_scene_with_bgm(GameClock { day: 2, hour: 12, minute: 0 }, 41) else { return };
        m2.set_bgm_muted(true);
        m2.begin_initial_bgm();
        assert!(m2.drain_bgm_ops().is_empty(), "静音 → Init 不播");
        m2.on_menu_open(true);
        assert!(m2.on_menu_return(false));
        assert_eq!(
            m2.drain_bgm_ops(),
            vec![MapBgmOp::Play { id: 41, file: "BGM_A20.wav".into(), fade_out_ms: 200 }]
        );

        // (6) 没有曲目（w010=0）：即使 latch 了也不会重播
        let Some(mut m3) = real_scene_with_bgm(GameClock { day: 0, hour: 12, minute: 0 }, 0) else { return };
        m3.on_menu_open(true);
        assert!(!m3.on_menu_return(false));
        assert!(m3.drain_bgm_ops().is_empty());
    }

    // ── docs/164：PtCanClick 精确语义（对象 flags + 1-bit alpha 掩码 + 逆序遍历）────────────────

    fn hit_rect(
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        priority: u32,
        clickable: bool,
        alpha_hit: bool,
        pass_through: bool,
    ) -> ImageRect {
        ImageRect { x, y, w, h, priority, additive: false, clickable, alpha_hit, pass_through }
    }

    /// 造一张 `w×h` 的 `Surface`：只有 `opaque` 列出的像素 alpha=255，其余 alpha=0。
    fn hit_mask(w: u32, h: u32, opaque: &[(u32, u32)]) -> AlphaMask {
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        for &(x, y) in opaque {
            pixels[((y * w + x) * 4 + 3) as usize] = 255;
        }
        AlphaMask::from_surface(&fmt_image::Surface { width: w, height: h, pixels })
    }

    fn hit_button_with(sprite: &str) -> MapButton {
        MapButton { flags: 0x12, sprites: [Some(sprite.to_string()), None, None, None], extra: None }
    }

    /// 合成 `MapScene`（无资产）：`map_base` / `time_win` / `semicolon` 对应 sprites() 里的
    /// Base / Window 对象，按钮 0..n 只画各自的 `100+i`（slot 0）常态图。
    fn synthetic_hit_scene(
        buttons: Vec<MapButton>,
        map_base: &str,
        time_win: &str,
        semicolon: &str,
    ) -> MapScene {
        let table = MapTable {
            map_path: String::new(),
            map_base: map_base.to_string(),
            windows: table::MapWindows {
                path: String::new(),
                talk_win: String::new(),
                face_win: String::new(),
                place_win: String::new(),
                time_win: time_win.to_string(),
                semicolon: semicolon.to_string(),
                digits: Default::default(),
            },
            chara: BTreeMap::new(),
            blocks: vec![BlockDef {
                section_no: 1,
                block_no: 0,
                base_max: 0,
                bases: Vec::new(),
                btn_max: buttons.len() as u32,
                path: String::new(),
                buttons,
                com: Default::default(),
                face: 0,
                speaker: 0,
                chara_coords: BTreeMap::new(),
            }],
        };
        let tbi = TbiTable { tbi_no: 1, rows: BTreeMap::new() };
        let mut m = MapScene::for_test(table, tbi, 0);
        m.phase = MapPhase::Armed;
        m.manager = MapButtonState::Armed;
        m
    }

    /// 合成 37×3 的 alpha 掩码（37 跨 32 位字边界）：任意非零 alpha（含半透明 1/200）都算不透明，
    /// 行主序 `x + y*width`；越界查询必须返回透明而不是 panic。
    #[test]
    fn alpha_mask_bitset_is_row_major_and_any_nonzero_alpha_is_opaque() {
        let (w, h) = (37u32, 3u32);
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let mut set = |x: u32, y: u32, a: u8| {
            pixels[((y * w + x) * 4 + 3) as usize] = a;
        };
        set(0, 0, 255);
        set(31, 0, 1); // 半透明 1（原版 loader `if (alpha_byte)` → 不透明）
        set(32, 0, 255); // 跨 32 位字边界
        set(36, 2, 200); // 最后一行最后一列（半透明）
        let m = AlphaMask::from_surface(&fmt_image::Surface { width: w, height: h, pixels });
        assert_eq!((m.width, m.height), (w, h));
        for &(x, y) in &[(0, 0), (31, 0), (32, 0), (36, 2)] {
            assert!(m.opaque(x, y), "({x},{y}) 应不透明");
        }
        for &(x, y) in &[(1, 0), (30, 0), (33, 0), (0, 1), (36, 0), (35, 2)] {
            assert!(!m.opaque(x, y), "({x},{y}) 应透明");
        }
        for &(x, y) in &[(-1, 0), (0, -1), (37, 0), (0, 3), (i32::MIN, i32::MAX)] {
            assert!(!m.opaque(x, y), "越界 ({x},{y}) 必须透明且不 panic");
        }
    }

    /// 合成对象计划：PtCanClick 的 0x100/0x400/0x800 语义 + 逆序 priority + 透明穿透 + 不透明阻挡。
    /// 独立于真资产验证四个判据：
    /// * 可点击 + 0x400：透明像素不命中 → 继续向下找更低的按钮；不透明像素命中并返回 100+i 对应的下标；
    /// * 不可点击 + 0x400：不透明像素 → 返回 1 → 整体 NULL（挡住下方按钮）；透明像素 → 继续向下；
    /// * 不可点击 + 0x800：整图跳过（像素无关）；
    /// * 只命中一个坏对象（300+i 槽）→ 反查失败 → None，不会确认该按钮。
    #[test]
    fn synthetic_pt_can_click_uses_alpha_mask_blocker_and_passthrough_flags() {
        // 按钮 0 在上（priority 100），只在 (1,1) 不透明；按钮 1 在下（priority 90），在 (3,3)/(7,7) 不透明。
        let buttons = vec![hit_button_with("btn0.t32"), hit_button_with("btn1.t32")];
        let mut m = synthetic_hit_scene(buttons, "base.tbm", "wall.t32", "glass.t32");
        // 最底层的不透明不可点击 Base（0x01000000：无 0x100/0x400/0x800）——
        // 它是「矩形阻挡」：既不是可点击命中，也不会穿透。
        m.rects.insert("base.tbm".into(), hit_rect(0, 0, 20, 20, 50, false, false, false));
        // 上层阻挡墙（priority 150 > 按钮）：不可点击、0x400 alpha 掩码、非穿透，只在 (7,7) 不透明。
        m.rects.insert("wall.t32".into(), hit_rect(5, 5, 10, 10, 150, false, true, false));
        m.hit_masks.insert("wall.t32".into(), hit_mask(10, 10, &[(2, 2)]));
        // 穿透玻璃（priority 160，最高）：不可点击 + 0x800 → 整图跳过，绝不能挡按钮。
        m.rects.insert("glass.t32".into(), hit_rect(0, 0, 20, 20, 160, false, false, true));
        m.rects.insert("btn0.t32".into(), hit_rect(0, 0, 20, 20, 100, true, true, false));
        m.hit_masks.insert("btn0.t32".into(), hit_mask(20, 20, &[(1, 1)]));
        m.rects.insert("btn1.t32".into(), hit_rect(0, 0, 20, 20, 90, true, true, false));
        m.hit_masks.insert("btn1.t32".into(), hit_mask(20, 20, &[(3, 3), (7, 7)]));
        let hit = |m: &MapScene, x: i32, y: i32| m.hit_button(x as f32 + 0.5, y as f32 + 0.5);
        assert_eq!(hit(&m, 1, 1), Some(0), "按钮 0 自己的不透明像素 → 命中 0（穿透玻璃不挡）");
        assert_eq!(hit(&m, 3, 3), Some(1), "按钮 0 在 (3,3) 透明 → 落到下面按钮 1 的不透明像素 → 命中 1（旧矩形近似会命中 0）");
        assert_eq!(hit(&m, 7, 7), None, "阻挡墙 wall 在 (7,7) 不透明且不可点击 → PtCanClick 返回 1 → 整体 NULL（不能落到按钮 1）");
        assert_eq!(hit(&m, 8, 8), None, "所有可点击图都透明；Base 不透明且不可点击非穿透 → 阻挡 → None");
        assert_eq!(hit(&m, 30, 30), None, "所有对象矩形之外 → -1");
        // 只画 300+i（slot 2）的禁用按钮：可点击+不透明也**不**参与反查（this[19] 不在 17/18/20 里）。
        let mut b0 = hit_button_with("unused.t32");
        b0.flags = 0x4;
        b0.sprites = [None, None, Some("lock.t32".to_string()), None];
        let mut m2 = synthetic_hit_scene(vec![b0], "", "", "");
        m2.rects.insert("lock.t32".into(), hit_rect(0, 0, 10, 10, 100, true, true, false));
        m2.hit_masks.insert("lock.t32".into(), hit_mask(10, 10, &[(2, 2)]));
        assert_eq!(m2.hit_button(2.5, 2.5), None, "300+i 不在 sub_401F00 的 100/200/400 反查表里 → 不确认");
        assert_eq!(m2.sprites().iter().filter(|s| s.role == MapRole::Button(0)).count(), 1, "禁用按钮画的是 300+i");
        // 同 priority：稳定排序 = 插入序 → 逆序遍历时后插入的按钮 1 先被测试（CGMan 节点 +0x2C 升序逆序）。
        let mut b0 = hit_button_with("tie0.t32");
        b0.flags = 0x12;
        let mut b1 = hit_button_with("tie1.t32");
        b1.flags = 0x12;
        let mut m3 = synthetic_hit_scene(vec![b0, b1], "", "", "");
        for n in ["tie0.t32", "tie1.t32"] {
            m3.rects.insert(n.into(), hit_rect(0, 0, 10, 10, 100, true, false, false));
        }
        assert_eq!(m3.hit_button(5.5, 5.5), Some(1), "同 priority 后插入的按钮 1 在逆序里先测 → 1 胜（同 priority 取下标大者）");
    }

    /// 真数据（docs/164）：`.t32` 头 `status & 0xD02` → 对象 flags；loader/掩码规则落到 ImageRect/命中缓存。
    #[test]
    fn real_map_pt_can_click_header_flags_map_to_hit_semantics() {
        let Some(assets) = open_assets() else { return };
        let Ok(m) = MapScene::open(
            &assets,
            [1, 1, 1, 0, 0, 0, 0],
            GameClock { day: 1, hour: 12, minute: 0 },
            &[0u8; 256],
        ) else {
            return;
        };
        let status = |name: &str| -> u32 {
            let b = assets.read_path(name).unwrap_or_else(|e| panic!("读不到 {name}：{e}"));
            fmt_image::Header::parse(&b).unwrap_or_else(|e| panic!("{name} 头解析失败：{e}")).status
        };
        let r = |name: &str| -> &ImageRect {
            m.rects.get(&name.to_ascii_lowercase()).unwrap_or_else(|| panic!("{name} 没进 rects"))
        };
        // 换块按钮 0..3 的 100/200/300 三张：status 01000D00 → 0x100|0x400|0x800。
        for n in ["pmfbt00.t32", "pmfbt00f.t32", "pmfbt00l.t32", "pmfbt01.t32", "pmfbt01f.t32", "pmfbt01l.t32", "pmfbt03.t32"] {
            assert_eq!(status(n), 0x0100_0d00, "{n} 头 status");
            let q = r(n);
            assert!(q.clickable && q.alpha_hit && q.pass_through, "{n}: 0x100|0x400|0x800 全置位");
            assert!(m.hit_masks.contains_key(&n.to_ascii_lowercase()), "{n}: 0x400 且可点击 → 必须有掩码");
        }
        // 事件按钮（BLOCK1 btn4）：常态 100+i = 0x01000500（可点击+掩码，无穿透）；
        // 悬停 200+i = 0x01000502（另带加法混合 bit1）；锁定 300+i = 0x01000800（只穿透、不可点击）。
        assert_eq!(status("PMPB0_04L.t32"), 0x0100_0500);
        assert_eq!(status("PMPB0_04f.t32"), 0x0100_0502);
        assert_eq!(status("PMPB0_04.T32"), 0x0100_0800);
        for n in ["PMPB0_04L.t32", "PMPB0_04f.t32"] {
            let q = r(n);
            assert!(q.clickable && q.alpha_hit && !q.pass_through, "{n}: 0x500/0x502 → 可点击 + alpha 掩码");
            assert!(m.hit_masks.contains_key(&n.to_ascii_lowercase()), "{n} 要建掩码");
        }
        let lock = r("PMPB0_04.T32");
        assert!(!lock.clickable && lock.pass_through, "300+i 锁定图只带 0x800 → 穿透");
        assert!(!m.hit_masks.contains_key("pmpb0_04.t32"), "不可点击且穿透 → 第一行就返回 0，不建掩码");
        // 400+i（PMPOP）0x01000800 / 0x03000C00 → 都不可点击（有 0x800 穿透）→ 不参与命中、不建掩码。
        assert_eq!(status("PMPOP04.t32"), 0x0100_0800);
        assert_eq!(status("PMPOP05.t32"), 0x0300_0c00);
        for n in ["PMPOP04.t32", "PMPOP05.t32"] {
            assert!(!r(n).clickable && r(n).pass_through, "{n} 不可点击且穿透");
            assert!(!m.hit_masks.contains_key(&n.to_ascii_lowercase()), "{n} 不建掩码（原版先按 0x100/0x800 返回 0）");
        }
        // 窗口/楼层图 01000C00（0x400|0x800，不可点击）→ 穿透，同样不建掩码。
        assert_eq!(status("pmflr00.t32"), 0x0100_0c00);
        assert!(!r("pmflr00.t32").clickable && r("pmflr00.t32").pass_through);
        assert!(!m.hit_masks.contains_key("pmflr00.t32"));
        // 底图 PMBASE.TBM 01000000：无 0x100/0x400/0x800 → 矩形阻挡（不透明、不可点击、非穿透）。
        let base = r("PMBASE.TBM");
        assert!(!base.clickable && !base.alpha_hit && !base.pass_through, "TBM 底图是阻挡对象（CGTbmObj 从不查掩码）");
        // 小人 pmchr* 0x00203C01 / 0x00001C00 → 0x800 置位且 0x100 未置位 → **不可点击且穿透**：
        // 不挡按钮，也不建掩码（PtCanClick 第一行就返回 0）。
        let chr = r("pmchr5_1.t32").clone();
        assert!(chr.alpha_hit && !chr.clickable && chr.pass_through, "pmchr* 0x3C01 → 0x400|0x800：不可点击且穿透");
        assert!(!m.hit_masks.contains_key("pmchr5_1.t32"), "不可点击且穿透 → 不建掩码");
        // 地名图 Pap000i 03000400 → 只带 0x400：不可点击、非穿透 → 不透明像素阻挡下方对象（需掩码）。
        let place = r("Pap000i.t32").clone();
        assert!(place.alpha_hit && !place.clickable && !place.pass_through, "Pap000i.t32 是带掩码的阻挡对象");
        assert!(m.hit_masks.contains_key("pap000i.t32"), "不可点击非穿透且 0x400 → 必须建掩码");
    }

    /// 真数据（docs/164）：BLOCK1 的换块按钮 1（`pmfbt01.t32` 88×70 @ (394,62)，status 01000D00）
    /// 图头矩形内既有透明像素也有不透明像素：
    /// * 透明像素（alpha=0）→ `hit_button` 不命中（旧「图头矩形 + priority」近似会命中 1）；
    /// * 不透明像素（含半透明 alpha 1..254，原版 loader `alpha_byte != 0`）→ 命中按钮 1。
    /// 同时逐像素核对运行期掩码 == 解码后 alpha != 0。
    #[test]
    fn real_map_pt_can_click_block_button_hits_only_opaque_pixels() {
        let Some(assets) = open_assets() else { return };
        let Ok(mut m) = MapScene::open(
            &assets,
            [1, 1, 1, 0, 0, 0, 0],
            GameClock { day: 1, hour: 12, minute: 0 },
            &[0u8; 256],
        ) else {
            return;
        };
        run_fades(&mut m);
        assert!(m.is_ready());
        let name = "pmfbt01.t32";
        let key = name.to_ascii_lowercase();
        let rec = *m.rects.get(&key).expect("pmfbt01.t32 图头");
        assert_eq!((rec.x, rec.y, rec.w, rec.h, rec.priority), (394, 62, 88, 70, 801));
        let bytes = assets.read_path(name).expect("pmfbt01.t32 可读");
        let surf = fmt_image::Surface::decode(&bytes).expect("pmfbt01.t32 解码");
        let mask = m.hit_masks.get(&key).expect("status 0x400 → 掩码已建").clone();
        assert_eq!((mask.width, mask.height), (surf.width, surf.height));
        let (mut transparent, mut opaque) = (None, None);
        let (mut n_zero, mut n_semi, mut n_full) = (0usize, 0usize, 0usize);
        for y in 0..surf.height {
            for x in 0..surf.width {
                let a = surf.pixels[((y * surf.width + x) * 4 + 3) as usize];
                // 掩码 = 「alpha 字节非零」，半透明同样算不透明（不是 >=128 阈值）
                assert_eq!(mask.opaque(x as i32, y as i32), a != 0, "掩码与源 alpha 在 ({x},{y}) 不一致");
                if a == 0 {
                    n_zero += 1;
                    if transparent.is_none() {
                        transparent = Some((rec.x + x as i32, rec.y + y as i32));
                    }
                } else {
                    if a < 255 {
                        n_semi += 1;
                    } else {
                        n_full += 1;
                    }
                    if opaque.is_none() {
                        opaque = Some((rec.x + x as i32, rec.y + y as i32));
                    }
                }
            }
        }
        let (tx, ty) = transparent.expect("pmfbt01.t32 必须有透明边");
        let (ox, oy) = opaque.expect("pmfbt01.t32 必须有不透明像素");
        assert!(n_zero > 0 && n_semi > 0 && n_full > 0, "真实按钮图透明/半透明/不透明像素都存在：{n_zero}/{n_semi}/{n_full}");
        // 两点都在图头矩形内 → 旧的「矩形 + priority」近似对两者都会返回 Some(1)。
        for (x, y) in [(tx, ty), (ox, oy)] {
            assert!(x >= rec.x && x < rec.x + rec.w && y >= rec.y && y < rec.y + rec.h);
        }
        assert_eq!(
            m.hit_button(tx as f32 + 0.5, ty as f32 + 0.5),
            None,
            "透明像素 ({tx},{ty}) 在图头矩形内但不得命中按钮 1（原版 alpha 掩码返回 0 穿透；旧矩形近似会命中）"
        );
        assert_eq!(
            m.hit_button(ox as f32 + 0.5, oy as f32 + 0.5),
            Some(1),
            "不透明像素 ({ox},{oy}) 命中按钮 1（pmfbt01.t32 是按钮 1 的 100+i 常态图）"
        );
        // 矩形外（按钮 1 正上方 1px）→ None，证明不是整块永久命中。
        assert_eq!(m.hit_button(rec.x as f32 + 0.5, rec.y as f32 - 0.5), None);
    }

    // ── docs/170：进图图头/表缓存 与 Armed 空闲逐帧预取 ─────────────────────────────

    /// docs/170：进程级图头/掩码/表缓存 —— 冷 open 登记 150 个名字（其中 58 张解码建掩码），
    /// 同进程第二次 open 150 个图头全部命中（零 read_path、零掩码解码），rects / hit_masks /
    /// 表逐项相同（缓存只复用只读静态数据，不改任何可见/命中结果）。
    #[test]
    fn real_map_open_caches_headers_masks_and_tables_across_scenes() {
        let Some(assets) = open_assets() else { return };
        clear_map_static_caches();
        let clock = GameClock { day: 2, hour: 12, minute: 0 };
        let state28 = [1u32, 1, 1, 0, 0, 0, 0];
        let flags = [0u8; 256];
        let a = MapScene::open(&assets, state28, clock, &flags).expect("cold open");
        let p1 = last_open_profile().expect("profile after cold open");
        let b = MapScene::open(&assets, state28, clock, &flags).expect("warm open");
        let p2 = last_open_profile().expect("profile after warm open");
        println!("[open-cache] first {p1:?} / second {p2:?}");
        // 全量 cargo test 并行跑时别的测试可能在 clear 与本 open 之间预热了缓存 → 第一次只断言
        // 「150 个不同图头名 = 读盘未命中 + 缓存命中」（冷数字 150/58/3 见 ignored bench）。
        assert_eq!(
            p1.header_reads + p1.header_cache_hits,
            150,
            "open 处理 150 个不同图头名（读盘未命中 + 缓存命中）"
        );
        // 紧接着的第二次 open（本测试内不再 clear）必命中全部 150 个。
        assert_eq!(p2.header_reads, 0, "热 open 不再 read_path 任何图头");
        assert_eq!(p2.header_cache_hits, 150, "热 open 150 个图头全部命中进程级缓存");
        assert_eq!(p2.mask_decodes, 0, "热 open 不再解码任何掩码");
        assert_eq!(p2.missing_reads, 0, "缺失的可选图也按原结果缓存（不再重复容器查找）");
        assert_eq!(a.rects, b.rects, "缓存不改变任何 ImageRect（位置/尺寸/priority/flags 逐项相同）");
        assert_eq!(a.hit_masks, b.hit_masks, "缓存不改变任何命中掩码（逐 bit 相同）");
        assert_eq!(a.table, b.table);
        assert!(Arc::ptr_eq(&a.tbi, &b.tbi), "热 open 复用同一份 Arc<TbiTable>（零解析）");
        assert_eq!(a.tbi, b.tbi);
        assert_eq!(a.place_tbl, b.place_tbl);
        assert_eq!(a.face_tbl, b.face_tbl);
        assert!(a.speakers.is_some());
        assert!(
            Arc::ptr_eq(a.speakers.as_ref().unwrap(), b.speakers.as_ref().unwrap()),
            "SPEAKER 表缓存复用同一 Arc"
        );
        assert_eq!(a.rows, b.rows);
        // BGM 表缓存（ADV_BGM：41 → BGM_A20.wav）与 id=0 早退不变。
        assert_eq!(resolve_map_bgm_file(&assets, 0), None);
        let bgm1 = resolve_map_bgm_file(&assets, 41);
        let bgm2 = resolve_map_bgm_file(&assets, 41);
        assert_eq!(bgm1.as_deref(), Some("BGM_A20.wav"), "adv_sound.tbl ADV_BGM[41]");
        assert_eq!(bgm1, bgm2);
    }

    /// docs/170：Armed 空闲逐帧预取 —— 每帧最多 CPU 解码 1 张 + 上传 1 张；预取不改当前
    /// `sprites()`；预取中 `needs_tick()==true`；预取完 `needs_tick()==false`、evictions==0；
    /// 预取后首次切块 BLOCK2：0 上传（全部命中 `textures`）。
    #[test]
    fn real_map_idle_prefetch_warms_all_blocks_without_changing_visible_sprites_then_stops() {
        let Some(assets) = open_assets() else { return };
        crate::tex_cache::clear(); // 只看 CPU 解码缓存；图头缓存命中与否不影响本测试语义
        let clock = GameClock { day: 2, hour: 12, minute: 0 };
        let state28 = [1u32, 1, 1, 0, 0, 0, 0];
        let flags = [0u8; 256];
        let Ok(mut m) = MapScene::open(&assets, state28, clock, &flags) else { return };
        let mut sink = FakeSink::default();
        while !m.is_ready() {
            let _ = m.tick_ms(17);
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        }
        assert!(m.prefetch_pending(), "进场淡入完成（Armed+Armed）后：预取还没做 → pending");
        assert!(m.needs_tick(), "docs/170：预取未完 → needs_tick true（宿主 busy 保活帧循环）");
        let plan_before = m.sprites();
        assert_eq!(m.texture_count(), 30, "进场淡入只上传了当前块计划里的 30 张");
        let uploads_before_prefetch = sink.uploads.len();
        // 全局 CPU 解码缓存与并行测试共享（它们也在解码上百张图）；临时放开上限，让
        // 「evictions==0」只反映本测试的预取（结束时恢复默认 256 条 / 64 MiB）。
        crate::tex_cache::set_limits(100_000, 1 << 30);
        let evictions_before_prefetch = crate::tex_cache::stats().evictions;
        let mut frames = 0u32;
        while m.prefetch_pending() && frames < 5000 {
            let cpu = m.prefetch_cpu_step(Some(&assets));
            assert!(cpu, "预取帧 {frames}：还应有 1 张可解码（每帧最多 1 张）");
            let before = sink.uploads.len();
            let drawn = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            let up = sink.uploads.len() - before;
            assert!(up <= 1, "预取帧 {frames}：每绘制帧最多上传 1 张（实际 {up}）");
            assert_eq!(drawn.len(), plan_before.len(), "预取帧 {frames}：可见精灵数不变");
            assert_eq!(m.sprites(), plan_before, "预取帧 {frames}：可见精灵计划完全不变（不改画面/时序/alpha）");
            frames += 1;
        }
        assert!(!m.prefetch_pending(), "预取应收敛到 Done");
        assert!(!m.needs_tick(), "预取完 → needs_tick false（预取完即停，不常驻帧循环）");
        assert!(frames > 0 && frames < 5000);
        assert_eq!(
            m.texture_count(),
            m.rects.len(),
            "预取完：rects 里所有存在的图（{} 个）都有句柄",
            m.rects.len()
        );
        assert_eq!(
            sink.uploads.len(),
            uploads_before_prefetch + frames as usize,
            "预取每帧恰好上传 1 张"
        );
        let stats = crate::tex_cache::stats();
        assert_eq!(
            stats.evictions - evictions_before_prefetch,
            0,
            "（上限放开后）预取整图 + 掩码图不淘汰任何条目：{stats:?}"
        );
        // 默认 256 条 / 64 MiB 下同一预取也不淘汰：147 个名字 ≈ 10.7 MiB（ignored bench evictions=0）。
        crate::tex_cache::set_limits(
            crate::tex_cache::DEFAULT_MAX_ENTRIES,
            crate::tex_cache::DEFAULT_MAX_BYTES,
        );
        // 预取后首次切块 BLOCK2：0 上传、句柄表原样不变（全部已预取）。
        let textures_before_switch = m.textures.clone();
        let uploads_before_switch = sink.uploads.len();
        let (x, y) = button_center(&m, 1);
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x, y });
        assert_eq!(m.phase(), MapPhase::FadeOut, "点击立即进入淡出");
        let mut n = 0u32;
        while !m.is_ready() && n < 100 {
            let _ = m.tick_ms(17);
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            n += 1;
        }
        assert!(m.is_ready(), "切块完成");
        assert_eq!(m.block(), 1);
        assert_eq!(sink.uploads.len(), uploads_before_switch, "预取后切块 BLOCK2：0 上传（全部命中 textures）");
        assert_eq!(m.textures, textures_before_switch, "切块全程没有新建任何句柄（零上传）");
        // 新块 Armed+Armed：apply_block 已把预取重置 Idle，但所有名字都已有句柄 → 一步即 Done。
        assert!(m.prefetch_pending(), "apply_block 后新一轮预取待做（Idle）");
        let _ = m.prefetch_cpu_step(Some(&assets));
        assert!(!m.prefetch_pending(), "队列为空 → 立即 Done");
        assert!(!m.needs_tick(), "Done 后允许睡眠");
        assert_eq!(sink.uploads.len(), uploads_before_switch);
    }

    /// docs/170：预取中按住/点击立即停（不延迟输入）；Esc 菜单丢弃预取；`drain_textures`
    /// （release_gpu / 退场）清空句柄并把预取置 Done（之后只按需同步上传，不再后台重暖）。
    #[test]
    fn real_map_prefetch_stops_on_click_menu_and_release_gpu() {
        let Some(assets) = open_assets() else { return };
        let clock = GameClock { day: 2, hour: 12, minute: 0 };
        let flags = [0u8; 256];
        let Ok(mut m) = MapScene::open(&assets, [1u32, 1, 1, 0, 0, 0, 0], clock, &flags) else { return };
        let mut sink = FakeSink::default();
        while !m.is_ready() {
            let _ = m.tick_ms(17);
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        }
        // 先跑 3 帧预取。
        for _ in 0..3 {
            assert!(m.prefetch_cpu_step(Some(&assets)), "预取帧应解码 1 张");
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        }
        let tex_after_3 = m.texture_count();
        assert!(tex_after_3 > 30 && m.prefetch_pending(), "3 帧后部分预取、仍未完");
        // 按住鼠标（Pressed）：预取门关闭 —— 不抢输入、不推进 CPU 预取 / 上传。
        let (x, y) = button_center(&m, 1);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x, y });
        // 悬停换焦点会把按钮 1 的悬停图按需上传（正常绘制，不是预取）→ 先画一帧让 plan 稳定。
        let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        let tex_hover = m.texture_count();
        let _ = m.handle(rt_gfx::input::InputEvent::PointerDown { x, y });
        assert_eq!(m.manager_state(), MapButtonState::Pressed);
        assert!(!m.prefetch_cpu_step(Some(&assets)), "Pressed 期间不预取");
        let before = sink.uploads.len();
        let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        assert_eq!(m.texture_count(), tex_hover, "Pressed 期间不上传预取图");
        assert_eq!(sink.uploads.len(), before, "Pressed 期间 plan 内贴图已齐 → 0 上传");
        // 松开并确认 → 立即进入淡出（点击不等待预取）；预取被丢弃（Idle），淡出中不推进。
        let _ = m.handle(rt_gfx::input::InputEvent::PointerUp { x, y });
        assert_eq!(m.manager_state(), MapButtonState::Released);
        let _ = m.tick_ms(0); // 下一次轮询：Released → Clicked → begin_fade_out（不推进淡出毫秒）
        assert_eq!(m.phase(), MapPhase::FadeOut, "点击立即进入淡出，不等预取");
        assert_eq!(m.pending(), Some(MapPending::Block(1)));
        assert!(m.prefetch_pending(), "淡出中预取重置为 Idle（等新块 Armed 后重新开始）");
        assert!(!m.prefetch_cpu_step(Some(&assets)), "FadeOut 期间不预取解码");
        // 推进到新块 Armed+Armed（不跑 CPU 预取 → 新块里尚未预取的图在这次淡入里按需上传）。
        let mut n = 0u32;
        while !m.is_ready() && n < 100 {
            let _ = m.tick_ms(17);
            let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
            n += 1;
        }
        assert!(m.is_ready());
        assert_eq!(m.block(), 1);
        assert!(m.prefetch_pending(), "新块 Armed 后预取重新待做");
        // Esc（Cancel）→ outcome Menu；宿主 on_menu_open 丢弃预取（Idle，不进行中）。
        let out = m.handle(rt_gfx::input::InputEvent::Cancel);
        assert_eq!(out, MapOutcome::Menu);
        m.on_menu_open(false);
        assert!(m.prefetch_pending(), "菜单打开：预取状态回到 Idle（已上传句柄保留）");
        m.clear_outcome();
        let _ = m.on_menu_return(false);
        // 菜单返回后预取 1 帧 → drain_textures（release_gpu）：清空句柄并置 Done。
        assert!(m.prefetch_cpu_step(Some(&assets)));
        let _ = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        let ids = m.drain_textures();
        assert!(!ids.is_empty());
        assert_eq!(m.texture_count(), 0, "drain_textures 清空 textures");
        assert!(!m.prefetch_pending(), "release_gpu 后预取状态丢弃（Done）");
        assert!(!m.needs_tick(), "release_gpu 后 Armed+Armed 不再因预取保活");
        // 释放后再次绘制：按需同步重传当前块（仍工作），但不会重新启动后台预取。
        let before = sink.uploads.len();
        let plan_len = m.sprites().len();
        let drawn = m.gpu_sprites_with(Some(&assets), &mut sink, None);
        assert_eq!(drawn.len(), plan_len, "release_gpu 后首次重新绘制按需上传当前块");
        assert!(sink.uploads.len() > before, "按需重传发生");
        assert!(!m.needs_tick(), "按需重传后仍不自动预取（Done）");
        assert!(!m.prefetch_pending(), "Done 保持");
    }
}
