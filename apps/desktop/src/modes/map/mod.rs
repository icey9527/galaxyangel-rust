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
//! * 省略/近似：Esc 菜单前原版**没有**淡出（`sub_412290` 直接开菜单），我方同样直接 `Menu`；
//!   淡入期间原版 Esc 会置 `+4416` 并在 Armed 后立刻开菜单，我方直接忽略（近似）；
//!   按钮管理器 `sub_402AE0` 对各按钮状态图的逐对象 SetEffect 细节未逐位还原 → 统一用全局淡变 alpha。
//! * PMBASE.TBM 是 `TBM ` colorBits=16：`fmt_image::Surface::decode` 的默认布局是 `A1R5G5B5`
//!   （bit15 当 alpha → 本图 305303/307200 像素 alpha=0），**红网格/星云全被透明掉**。原版实测布局
//!   是 `R5G5B5`（无 alpha，见 `crates/fmt-image/src/pixels.rs` 的 `Tbm16Layout::Rgb555` 文档）→ 地图解图
//!   显式 `decode_with(DecodeOptions { tbm16: Tbm16Layout::Rgb555 })`。
//!
//! # 仍未做（docs/147 §未做）
//! * `0x1CC` 快照：`CHARxx` 的 `Wxx` 值无法解析（M3）→ 只画纯数字 CHAR（tbi_01）；
//! * `P_xx`：`sub_40FE80` 格式已读清，但实测 10 张 tbi 表都没有 `P_xx` 键（失败关闭保留）；
//! * 按钮 `&1` 矩形判据 / `&0x40` mouse-down 确认 / `&0x80` 静音 / 按下态 4..6 中间态 / 点击音未做。

pub mod table;

use std::collections::BTreeMap;

use fmt_font::render::Canvas;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;
use crate::speakers::SpeakerNames;

pub use table::{BlockDef, EventRow, FaceTable, GameClock, MapButton, MapTable, PlaceTable, TbiTable};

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

/// 原版 `sub_4121F0(100)`：淡变 100ms（配置项 `*(game+776)+8 == 0` 时退化为 1ms；我方无该开关 → 100）。
pub const MAP_FADE_MS: u32 = 100;
/// 原版 `sub_6208E910`：`if (a2 >= 17) a2 = 17` —— 单帧 dt 上限 17ms（≥ `ceil(100/17)=6` 帧完成）。
pub const MAP_FADE_DT_CAP_MS: u32 = 17;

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
}

/// 图表里可画的一个按钮矩形（命中测试用）。
#[derive(Debug, Clone, Copy)]
struct HitRect {
    index: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    priority: u32,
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
}

/// 地图场景（M2）。
pub struct MapScene {
    table: MapTable,
    tbi: TbiTable,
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
    face_tbl: FaceTable,
    place_tbl: PlaceTable,
    speakers: Option<SpeakerNames>,
    /// 所有已读过头的资源（键 = 小写资源名）——**含全部 4 块的**，换块不需要重读。
    rects: BTreeMap<String, ImageRect>,
    /// 已上传的贴图句柄（键 = 小写资源名）。
    textures: BTreeMap<String, TextureId>,
    /// 文字画布贴图（一次一张；焦点/块变化时 `update_texture`）。
    text_tex: Option<TextureId>,
    text_key: Option<TextKey>,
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
        let raw = read_map_table(assets, asset_set)?;
        let table = MapTable::parse(&raw)?;
        let tbi_no = state28[0];
        let tbi_name = TbiTable::file_name(tbi_no);
        let tbi_raw = assets
            .read_path(&tbi_name)
            .map_err(|e| format!("读不到 {tbi_name}（state[0]={tbi_no}）：{e}"))?;
        let speakers = assets
            .read_path("adv_sys.tbl")
            .ok()
            .and_then(|b| SpeakerNames::parse(&b).ok());
        let tbi = TbiTable::parse(tbi_no, &tbi_raw, speakers.as_ref())?;
        // `0x40ED80` 的 5 张表：map.tbl(+0) / Face.tbl(+28) / Bg.tbl(+56) / Adv.tbl(+84) /
        // adv_sys.tbl(+112)。地图用到的只有 Face.tbl[MINIFACE] 与 Bg.tbl[PLACE]（都可选）。
        let face_tbl = assets
            .read_path(asset_set.face_table_name())
            .or_else(|_| {
                if asset_set == MapAssetSet::Tex32 {
                    assets.read_path("face.tbl")
                } else {
                    Err(String::from("no lower-case TEX16 face table"))
                }
            })
            .ok()
            .and_then(|b| FaceTable::parse(&b).ok())
            .unwrap_or_default();
        let place_tbl = assets
            .read_path(asset_set.place_table_name())
            .or_else(|_| {
                if asset_set == MapAssetSet::Tex32 {
                    assets.read_path("bg.tbl")
                } else {
                    Err(String::from("no lower-case TEX16 bg table"))
                }
            })
            .ok()
            .and_then(|b| PlaceTable::parse(&b).ok())
            .unwrap_or_default();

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
        let mut need = |name: &str,
                        rects: &mut BTreeMap<String, ImageRect>,
                        required: bool|
         -> Result<(), String> {
            if name.is_empty() {
                return Ok(());
            }
            let key = name.to_ascii_lowercase();
            if rects.contains_key(&key) {
                return Ok(());
            }
            let bytes = match assets.read_path(name) {
                Ok(b) => b,
                Err(e) => {
                    return if required {
                        Err(format!("读不到资源 {name}：{e}"))
                    } else {
                        Ok(())
                    };
                }
            };
            let h = fmt_image::Header::parse(&bytes)
                .map_err(|e| format!("资源 {name} 头解析失败：{e}"))?;
            rects.insert(
                key,
                ImageRect {
                    x: h.pos_x,
                    y: h.pos_y,
                    w: h.width as i32,
                    h: h.height as i32,
                    priority: h.priority,
                    additive: h.status & 0x02 != 0,
                },
            );
            Ok(())
        };
        need(&table.map_base, &mut rects, true)?;
        for (bi, def) in table.blocks.iter().enumerate() {
            let is_current = def.block_no == block;
            for name in &def.bases {
                need(name, &mut rects, is_current)?;
            }
            // 可选：窗口、数字、按钮（含 3xx/4xx）、块级说明的 FACE（实测无）。
            for name in &def.buttons {
                for n in name.sprites.iter().flatten() {
                    need(n, &mut rects, false)?;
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
            need(name, &mut rects, false)?;
        }
        for name in &w.digits {
            need(name, &mut rects, false)?;
        }
        // PLACE（4 块的地名标题图）与所有 MINIFACE（tbi 里出现过的 FACE + 块级 FACE）。
        for b in 0..=3u32 {
            if let Some(name) = place_tbl.resolve(b) {
                let name = name.to_owned();
                need(&name, &mut rects, false)?;
            }
        }
        let mut faces: Vec<u32> = table.blocks.iter().map(|b| b.face).collect();
        faces.extend(tbi.rows.values().map(|r| r.face));
        faces.sort_unstable();
        faces.dedup();
        for f in faces {
            if let Some(name) = face_tbl.resolve(f) {
                let name = name.to_owned();
                need(&name, &mut rects, false)?;
            }
        }
        // CHARA 小人（32×32）：pmchr1_* 在容器里缺失（表里有映射但没有文件）→ 跳过。
        for name in table.chara.values() {
            need(name, &mut rects, false)?;
        }

        let rows = tbi.active_rows(block, clock.minute_of_day(), flags);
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
            face_tbl,
            place_tbl,
            speakers,
            rects,
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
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
    /// Armed（phase 2 且无未消费结论）才接受输入与选择。
    pub fn is_ready(&self) -> bool {
        self.phase == MapPhase::Armed && self.outcome == MapOutcome::None
    }
    /// 当前所有淡变对象的 alpha（原版 `sub_6208E910`：`from + elapsed*(to-from)/duration`）。
    /// from/to 以对象基础 alpha 255 计（地图图片资源 `*+0x78` 高字节都是 255）：
    /// * 淡入（effect 1）：`0 → 255`，`elapsed*255/100`；
    /// * 淡出（effect 2）：`255 → 0`，`255 + elapsed*(0-255)/100`（C 的整数除法向 0 截断）；
    /// * Armed / Dispatch：255（Armed 已满；Dispatch 是淡出结束的下一帧，已全透明，但此时不再渲染）。
    pub fn fade_alpha(&self) -> u8 {
        let base: i32 = 255;
        let e = self.fade_elapsed_ms.min(MAP_FADE_MS) as i32;
        let d = MAP_FADE_MS as i32;
        let a = match self.phase {
            MapPhase::FadeIn => e * base / d,
            MapPhase::FadeOut => base + e * (0 - base) / d,
            MapPhase::Armed | MapPhase::Dispatch => base,
        };
        a.clamp(0, 255) as u8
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
    /// 推进淡变相位（每帧调用；`dt_ms` = 宿主 `dt * 1000` 截断，原版
    /// `CGMan::UpdateObjects(cman, (__int64)(dt*1000.0))`）。返回这一帧要交给宿主的结论：
    ///
    /// * `FadeIn`：`elapsed += min(dt,17)`；到 100ms 的同一 tick → `Armed`
    ///   （对应哨兵 `PMBASE.TBM` 的 `18501` → `sub_411060` phase 1→2）；
    /// * `Armed`：无动作；
    /// * `FadeOut`：`elapsed += min(dt,17)`；到 100ms → `Dispatch`（原版 phase 3→4）；
    /// * `Dispatch`：下一 tick 执行 `sub_4110C0`：换块 → `FadeIn(0)`；事件 → `outcome=Selected`。
    ///
    /// `dt_ms == 0` 不推进（原版 `sub_6208E910` 开头 `if (!a2) return 0`）；
    /// 单帧上限 17ms 也是原版（`if (a2>=17) v4=17`）—— 120Hz 以上/卡顿都不能让 100ms 少于 6 帧。
    pub fn tick_ms(&mut self, dt_ms: u32) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        if self.phase == MapPhase::Dispatch {
            self.dispatch_pending();
            return self.outcome.clone();
        }
        if dt_ms == 0 || self.phase == MapPhase::Armed {
            return MapOutcome::None;
        }
        let step = dt_ms.min(MAP_FADE_DT_CAP_MS);
        self.fade_elapsed_ms = (self.fade_elapsed_ms + step).min(MAP_FADE_MS);
        if self.fade_elapsed_ms >= MAP_FADE_MS {
            self.phase = match self.phase {
                MapPhase::FadeIn => MapPhase::Armed,
                MapPhase::FadeOut => MapPhase::Dispatch,
                other => other,
            };
        }
        self.outcome.clone()
    }

    /// 淡出完成后下一帧的 `sub_4110C0`（phase 4 且 `this+4417 == 0` 时调用）。
    fn dispatch_pending(&mut self) {
        match self.pending.take() {
            Some(MapPending::Block(b)) => {
                self.apply_block(b);
                // `sub_4110C0` 置子相位 0 → 下一次 Update 重建 → `phase=1` + `0x411250(1, 100)`。
                self.phase = MapPhase::FadeIn;
                self.fade_elapsed_ms = 0;
            }
            Some(MapPending::Event {
                script_id,
                block,
                event,
            }) => {
                self.phase = MapPhase::Armed;
                self.outcome = MapOutcome::Selected {
                    script_id,
                    block,
                    event,
                };
            }
            None => {
                self.phase = MapPhase::Armed;
            }
        }
    }

    /// 进入 100ms 淡出（`0x4110CA0` phase 2 的确认分支：置 `subphase=3` + `0x411250(this,2,100,0,0)`）。
    fn begin_fade_out(&mut self, pending: MapPending) {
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
        if b.is_disabled_by_flag() {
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
        if self.outcome != MapOutcome::None || self.phase != MapPhase::Armed {
            return MapOutcome::None;
        }
        self.move_focus(!backwards);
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

    /// 命中测试：返回包含 `(x,y)` 的**可交互**按钮里层序最高（priority 最大，同值后者）的那个。
    ///
    /// 原版 `0x401F00` 跳过 `flags & 4` 的按钮；由 `CGMan::PtCanClick`（可见图元）或
    /// `0x402070`（`200+i` 的矩形）裁决。这里用 `200+i`（没有则 `100+i`）图头的矩形近似。
    pub fn hit_button(&self, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<(u32, usize)> = None;
        for h in self.button_hit_rects() {
            if x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h {
                if best.is_none_or(|(p, _)| h.priority >= p) {
                    best = Some((h.priority, h.index));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    fn button_hit_rects(&self) -> Vec<HitRect> {
        let mut out = Vec::new();
        let Some(def) = self.block_def() else { return out };
        for (i, b) in def.buttons.iter().enumerate() {
            if !self.is_enabled(i) {
                continue;
            }
            // `0x401DB0` 读的是 `this[18]`（200+i 悬停图）的矩形。
            let Some(name) = b.hover_sprite() else { continue };
            let Some(r) = self.rects.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            out.push(HitRect {
                index: i,
                x: r.x as f32,
                y: r.y as f32,
                w: r.w as f32,
                h: r.h as f32,
                priority: r.priority,
            });
        }
        out
    }

    // ── 输入 ────────────────────────────────────────────────────────────

    /// 处理一条语义输入，返回地图的结论（`None` = 继续）。
    pub fn handle(&mut self, event: rt_gfx::input::InputEvent) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        // 原版：鼠标只在 `0x410CA0` phase 2 里经 `sub_401CD0` 轮询；Tab/方向/Enter 由按钮管理器
        // 处理，而 `sub_402670/4026E0/4029F0` 全部要求 `this[13]==3` —— 淡入期间管理器还是 1（2 在
        // `sub_411060` 淡入完成的 18501 里才设），淡出期间是 5/6 → 都不动焦点/不确认。
        if self.phase != MapPhase::Armed {
            return MapOutcome::None;
        }
        // 用全名 `InputEvent::*`（不 `use ... as E`）：`tests/behavior_evidence.rs`
        // 的扫描器按 `InputEvent::<Name>` 字面量找键鼠消费者。
        match event {
            rt_gfx::input::InputEvent::PointerMove { x, y } => self.pointer_move(x, y),
            rt_gfx::input::InputEvent::PointerLeave => {
                // 原版：光标出客户区 → `0x401F00` 原样返回 `this[14]`（焦点不变）。
                self.hover = None;
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Click { x, y } => {
                if let Some(i) = self.hit_button(x, y) {
                    self.hover = Some(i);
                    self.focus = Some(i);
                    if i < 4 {
                        // `sub_4024B0` 状态 4→5 → `0x410CA0`：phase=3、开始 100ms 淡出。
                        // 淡出完成（phase 4）后的 `0x4110C0` 才换块并重新淡入。
                        self.begin_fade_out(MapPending::Block(i as u32));
                        return MapOutcome::None;
                    }
                    if self.is_enabled(i) {
                        return self.select(i);
                    }
                }
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Confirm => {
                if let Some(i) = self.focus {
                    if i < 4 {
                        // `0x4029F0` → 状态 5 → `0x401CD0` → 状态 6 → 置 phase 3 + 100ms 淡出。
                        self.begin_fade_out(MapPending::Block(i as u32));
                        return MapOutcome::None;
                    }
                    if self.is_enabled(i) {
                        return self.select(i);
                    }
                }
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Cancel => {
                self.outcome = MapOutcome::Menu;
                return self.outcome.clone();
            }
            rt_gfx::input::InputEvent::Down | rt_gfx::input::InputEvent::Right => {
                self.move_focus(true);
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Up | rt_gfx::input::InputEvent::Left => {
                self.move_focus(false);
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
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        if self.phase != MapPhase::Armed {
            return MapOutcome::None;
        }
        self.hover = self.hit_button(x, y);
        self.focus = self.hover;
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
        // 强制文字层重画（换块后即使 COM 文本碰巧相同也要重画）。
        self.text_key = None;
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
                for name in b.visible_sprites(focused, disabled) {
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
        let bytes = match assets.read_path(name) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("  [地图] 贴图 {name} 读不到：{e}");
                return None;
            }
        };
        let surface = match decode_map_surface(&bytes) {
            Ok(s) => s,
            Err(e) => {
                // 旧实现 `.ok()?` 把解码失败静默跳过（PMBASE.TBM 就是这样整层消失的）。
                eprintln!("  [地图] 贴图 {name} 解码失败：{e}");
                return None;
            }
        };
        let id = sink.map_upload(&surface);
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
        out
    }

    /// 没有真资产时的最小状态机测试构造：`map.tbl` 与 tbi 由合成字节生成。
    #[cfg(test)]
    pub fn for_test(table: MapTable, tbi: TbiTable, block: u32) -> Self {
        let clock = GameClock { day: 1, hour: 0, minute: 0 };
        let rows = tbi.active_rows(block, clock.minute_of_day(), &[0u8; 256]);
        Self {
            table,
            tbi,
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
            face_tbl: FaceTable::default(),
            place_tbl: PlaceTable::default(),
            speakers: None,
            rects: BTreeMap::new(),
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
        }
    }
}

/// 地图贴图上传的去向：真实路径是 [`Renderer`]；测试可注入记录型 sink，
/// 在无 GPU 的情况下走完 `gpu_sprites` 的「解码 → 上传 → SpriteDraw」全程。
pub trait MapTextureSink {
    fn map_upload(&mut self, surface: &fmt_image::Surface) -> TextureId;
    fn map_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool;
}

impl MapTextureSink for Renderer {
    fn map_upload(&mut self, surface: &fmt_image::Surface) -> TextureId {
        self.upload(surface)
    }
    fn map_update(&mut self, id: TextureId, surface: &fmt_image::Surface) -> bool {
        self.update_texture(id, surface)
    }
}

/// 地图图片解码：TBM 16bpp 必须用实测布局 `R5G5B5`（无 alpha）。
///
/// `fmt_image::Surface::decode` 的编译期默认特征仍是 `tbm16-a1r5g5b5`（把 bit15 当 alpha）：
/// `PMBASE.TBM`（640×480，`colorBits=16`）按默认解开 → **305303 / 307200 个像素 alpha=0**，
/// 红网格/星云整层被透明掉（用户 18:3x 截图：我方只剩暗星野）。见 docs/147 §1。
/// 其它 T32/TBM24/4444/1555 资源不受 `tbm16` 选项影响。
pub(crate) fn decode_map_surface(bytes: &[u8]) -> Result<fmt_image::Surface, String> {
    fmt_image::Surface::decode_with(
        bytes,
        fmt_image::DecodeOptions {
            tbm16: fmt_image::Tbm16Layout::Rgb555,
        },
    )
    .map_err(|e| e.to_string())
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
    }
    impl MapTextureSink for FakeSink {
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
    /// 这里按原版 `sub_6208E910` 的 dt 上限 17ms 逐帧推进到 Armed（或淡出把结果派发出来为止）。
    /// 返回淡出派发出来的结论（`Selected`）或 `None`（已 Armed / 仍在屏）。
    fn run_fades(m: &mut MapScene) -> MapOutcome {
        for _ in 0..512 {
            let out = m.outcome().clone();
            if out != MapOutcome::None {
                return out;
            }
            if m.phase() == MapPhase::Armed {
                return MapOutcome::None;
            }
            let _ = m.tick_ms(MAP_FADE_DT_CAP_MS);
        }
        panic!("淡变相位没有收敛：phase={:?} elapsed={}", m.phase(), m.fade_elapsed_ms());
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
        let snap = MapSnapshot { char_slots: [9, 2, 2, 2, 2, 2] };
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
        let plan = m.sprites();
        let center = |i: usize| -> (f32, f32) {
            let s = plan.iter().find(|s| s.role == MapRole::Button(i)).unwrap();
            (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)
        };
        // 悬停第 2 个事件按钮（i=5 → row 1：梅尔优… 牌）：三行 COM 切换
        let (x, y) = center(5);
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
        let (x6, y6) = center(6);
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
        let (x0, y0) = (b0.x as f32 + b0.w as f32 / 2.0, b0.y as f32 + b0.h as f32 / 2.0);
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
        let b1 = plan.iter().find(|s| s.role == MapRole::Button(1)).unwrap();
        let (x, y) = (b1.x as f32 + b1.w as f32 / 2.0, b1.y as f32 + b1.h as f32 / 2.0);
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
        let b5 = plan3.iter().find(|s| s.role == MapRole::Button(5)).unwrap();
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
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
        let b2 = plan.iter().find(|s| s.role == MapRole::Button(2)).unwrap();
        let (x2, y2) = (b2.x as f32 + b2.w as f32 / 2.0, b2.y as f32 + b2.h as f32 / 2.0);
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
        let p4 = m4.sprites();
        let b_ev = p4.iter().find(|s| s.role == MapRole::Button(4)).unwrap();
        let (xe, ye) = (b_ev.x as f32 + b_ev.w as f32 / 2.0, b_ev.y as f32 + b_ev.h as f32 / 2.0);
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
        let b5 = buttons_of(&plan, 5)[0];
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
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
        let b5 = buttons_of(&p16, 5)[0];
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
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
    /// `fmt_image::Surface::decode` 的编译期默认特征是 `tbm16-a1r5g5b5`（bit15 当 alpha）→ 本图
    /// **305303/307200 个像素 alpha=0** → 旧 `upload_if_needed` 用默认 decode 把它几乎整层透明掉，
    /// 只剩 `PMPBASE0.T32` 的暗星野（它本身 prio 272 叠在 256 上）。实测布局是 `Rgb555`（无 alpha）：
    /// 解出全不透明、红网格可见。地图的 `decode_map_surface` 显式用 `Rgb555`。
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
        // 2) 默认布局（A1R5G5B5）复现旧 bug：绝大多数像素 alpha=0。
        let old = fmt_image::Surface::decode(&bytes).expect("默认布局也能解出尺寸");
        assert_eq!((old.width, old.height), (640, 480));
        let old_transparent = old.pixels.chunks_exact(4).filter(|p| p[3] == 0).count();
        assert_eq!(old_transparent, 305_303, "A1R5G5B5 把 R 最高位当 alpha → 305303/307200 透明（旧 bug 的真数据）");
        // 3) 地图用 Rgb555 解：全不透明 + 红网格像素在（R 明显高于 G/B）。
        let surf = decode_map_surface(&bytes).expect("Rgb555 解码 PMBASE.TBM");
        assert_eq!((surf.width, surf.height), (640, 480));
        assert_eq!(surf.pixels.len(), 640 * 480 * 4);
        assert_eq!(surf.pixels.chunks_exact(4).filter(|p| p[3] != 0xff).count(), 0, "TBM16 无 alpha 通道 → 全不透明");
        let is_red = |p: &[u8]| p[0] as i32 > p[1] as i32 + 30 && p[0] as i32 > p[2] as i32 + 30 && p[0] > 60;
        let red = surf.pixels.chunks_exact(4).filter(|p| is_red(p)).count();
        assert!(red > 5_000, "红网格像素数 {red}（应为上万）");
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
        assert_eq!(up0.pixels, surf.pixels, "上传到 sink 的像素 == Rgb555 解码结果（旧实现是 A1R5G5B5）");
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
        let b6 = plan.iter().find(|s| s.role == MapRole::Button(6)).unwrap();
        let (x6, y6) = (b6.x as f32 + b6.w as f32 / 2.0, b6.y as f32 + b6.h as f32 / 2.0);
        // ── 淡入期间：鼠标/点击/确认/方向/Tab/BackTab/Cancel/Esc 全部无效 ──
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x6, y: y6 });
        let _ = m.handle(rt_gfx::input::InputEvent::Click { x: x6, y: y6 });
        let _ = m.handle(rt_gfx::input::InputEvent::Confirm);
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        let _ = m.handle(rt_gfx::input::InputEvent::Tab);
        let _ = m.handle(rt_gfx::input::InputEvent::BackTab);
        let _ = m.handle(rt_gfx::input::InputEvent::Cancel);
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
        assert!(m.is_ready());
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
}
