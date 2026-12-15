//! 标题 LOGO 影片 / 鉴赏 Movie 条目的全屏影片层 —— `fmt_movie::MoviePlayer` 的 GPU 包装。
//!
//! # 原版是什么（`docs/113-标题影片与鉴赏Movie接线.md`）
//!
//! 原版有一个独立的 `type 9` director（ctor `0x412E30`，vtable `0x4D3F24`，
//! init `0x412FC0`，update `0x4132C0`，键处理 `0x413400`），它只做一件事：
//! 读 `ga_base.tbl [BASE] MOVIE` → `movie.tbl` → `PATH + id → gadat1NN.pak`
//! （`0x412F..` 的 `CIdxRead::impl_GetStrFromIdx(..., (__int16)id)`），用 `CDShow`
//! 全屏播，Esc（VK 27）`CDShow::Abort` 置状态 5，播完（消息 `18502`）置状态 5，
//! 然后弹栈回到底下的 director（标题或鉴赏）。
//!
//! 三个调用方写的是**同一个**请求四元组 `{type=9, sub=2, stage=1, state}`，
//! `state = 0x10000 | movie_id`（低 16 位 = `movie.tbl` 的 id，高 16 位 = 1 ⇒
//! `this+368` 非 0 ⇒ 允许 Esc）：
//!
//! | 调用方 | 地址 | movie_id 来源 |
//! |---|---|---|
//! | 标题 LOGO | `0x41A9F3`（`sub_41A970`）| `title.tbl [TITLE] LOGO_MOVIE`（= 0） |
//! | 鉴赏 Movie | `0x407E6B`（`Album`） | `Album.tbl` 条目的 `MOVIE` 键（= `movie.tbl` id，**直接相等**） |
//! | ADV `\Movie(n)` | `0x429E90` | 脚本参数 n（`movie.tbl` id，直接相等） |
//!
//! `sub=2`（`req[1]=2`）在 `0x405C70` 里是「**压栈**：保留旧 director，把影片
//! director 放上面」—— 所以播完/跳过后回到的是原来的标题或鉴赏，而不是重建。
//! 本模块把这个语义做成「`SceneState` 持有一个 `Option<TitleMovie>`：在屏时
//! 只画影片、只推进影片；结束就丢掉回到原状态」。
//!
//! # 为什么这里也有 `resolve_movie_file`
//!
//! 资源定位（`Assets` → `ga_base.tbl` → `BASE/MOVIE` → `movie.tbl` → `id`）与
//! GPU 包装一起放在本模块，ADV 的 `movie_scene::MovieScene` 直接复用它 ——
//! 全 crate 只有这一份 `movie.tbl` 查表。解码 / 时序在 `fmt_movie::MoviePlayer`。

use std::path::PathBuf;

use fmt_movie::{MovieError, MoviePlayer};
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;

/// 游戏坐标画布（640×480 体系）。
pub(crate) const SCREEN_W: f32 = 640.0;
/// 游戏坐标画布（640×480 体系）。
pub(crate) const SCREEN_H: f32 = 480.0;

/// 把 `\Movie(n)` / `LOGO_MOVIE(n)` / Album `MOVIE=n` 的编号解析成（日志用的相对路径，磁盘绝对路径）。
///
/// * `n` 是 `MOVIE` 表里的**序号（id）**，不是数组下标第 n 条（表有缺口 12/13/25）。
/// * 表本身来自 `ga_base.tbl` 的 `BASE/MOVIE`（`assets.resource_index().movie_table()`），
///   代码里没有 `movie.tbl`/`gadat100.pak` 这类字面量。
/// * 表值 `PATH="dat\"` 是相对游戏根目录的目录；本工程的 `Assets::dir()` 就是
///   那个 `dat` 目录（`GA_DAT_DIR` 覆盖），所以磁盘路径 = `assets.dir().join(文件名)`。
pub(crate) fn resolve_movie_file(
    assets: Option<&Assets>,
    n: i64,
) -> Result<(String, PathBuf), String> {
    let assets = assets.ok_or_else(|| "没有资源入口（Assets）".to_owned())?;
    let index = assets.resource_index()?;
    let table = index
        .movie_table()
        .ok_or_else(|| "ga_base.tbl 没有 BASE/MOVIE 项".to_owned())?;
    let table_entry = table
        .entry()
        .ok_or_else(|| format!("BASE/MOVIE 不是「容器+条目」形态：{table}"))?;
    let bytes = assets.read_path(table_entry)?;
    let tbl = fmt_tbl::Iidx::parse(&bytes)
        .map_err(|e| format!("解析 {table_entry} 失败：{e}"))?;
    let prefix = tbl.get_str("MOVIE", "PATH").unwrap_or_default();
    if n < 0 {
        return Err(format!("影片序号 {n} 非法（MOVIE 表序号非负）"));
    }
    let file = tbl
        .get_by_id_str("MOVIE", n as u32)
        .ok_or_else(|| format!("{table_entry} 的 MOVIE 段里没有序号 {n}"))?;
    let entry = format!("{prefix}{file}");
    // 表值不含子目录（实测全是 `gadat1NN.pak`）；若将来带目录，也能用相对路径 join。
    let path = assets.dir().join(file.replace('\\', "/"));
    Ok((entry, path))
}

/// 标题 director（`0x41A470`）读的两个影片编号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TitleMovieIds {
    /// `title.tbl [TITLE] LOGO_MOVIE`（实测 0）—— `0x41A65C` / `0x41A9F3` 使用。
    pub logo_movie: i64,
    /// `title.tbl [TITLE] OP_MOVIE`（实测 2）—— `0x41A66D` 写入 `this+0x2A` 后
    /// **本版二进制里无任何读者**（docs/113 A2）。
    pub op_movie: i64,
}

/// 从 `title.tbl` 读 `LOGO_MOVIE` / `OP_MOVIE`（原版 `sub_41A470` 的 `GetIntFromKey` 两次调用）。
pub(crate) fn read_title_movie_ids(assets: &Assets) -> Result<TitleMovieIds, String> {
    let index = assets.resource_index()?;
    let table = index
        .title_table()
        .ok_or_else(|| "ga_base.tbl 没有 TEX32/TITLE 项".to_owned())?;
    let entry = table
        .entry()
        .ok_or_else(|| format!("TEX32/TITLE 不是「容器+条目」形态：{table}"))?;
    let bytes = assets.read_path(entry)?;
    // `Iidx` 借用 bytes：解析与读取都在本函数里完成，只把数值带出去。
    let tbl = fmt_tbl::Iidx::parse(&bytes)
        .map_err(|e| format!("解析 {entry} 失败：{e}"))?;
    // `CIdxRead::GetIntFromKey`（`0x41A65C` / `0x41A66D`）在键不存在时返回 0；
    // 这里保持同一语义（缺键 → 0 → 仍按影片 id 0 去查 MOVIE 表）。
    let logo_movie = tbl.get_int("TITLE", "LOGO_MOVIE").unwrap_or(0);
    let op_movie = tbl.get_int("TITLE", "OP_MOVIE").unwrap_or(0);
    Ok(TitleMovieIds {
        logo_movie,
        op_movie,
    })
}

/// `fmt_movie::MoviePlayer` 的 GPU 包装：上传/更新贴图、拼全屏四边形、交出句柄。
///
/// 标题与 ADV 共用（ADV 的 `MovieScene` 外面还包着序号/路径/Ctrl 记账）。
pub(crate) struct MovieLayer {
    player: MoviePlayer,
    texture: Option<TextureId>,
}

impl MovieLayer {
    /// 打开一条影片文件。文件打不开保留路径上下文（与原 `MovieScene::open` 同一句报错）。
    pub(crate) fn open(path: &std::path::Path) -> Result<Self, String> {
        let player = MoviePlayer::open(path).map_err(|e| match e {
            MovieError::Io(io) => format!("打不开 {}（{io}）", path.display()),
            other => other.to_string(),
        })?;
        Ok(Self {
            player,
            texture: None,
        })
    }

    /// 内层播放器（只读访问器）。
    pub(crate) fn player(&self) -> &MoviePlayer {
        &self.player
    }

    /// 推进时间轴（见 `MoviePlayer::tick`）。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        self.player.tick(delta_ms);
    }

    /// Esc 跳过（`sub_413400`）。
    pub(crate) fn request_skip(&mut self) {
        self.player.request_skip();
    }

    /// 是否已结束（播完 / 解码失败 / 跳过）。
    pub(crate) fn is_finished(&self) -> bool {
        self.player.is_finished()
    }

    /// 这一帧要画的精灵：**只有影片本身**（+ 非 4:3 时的黑底信箱）。
    ///
    /// 贴图上传走 `rt_gfx::Renderer::upload/update_texture`（`fmt_image::Surface` RGBA8）。
    pub(crate) fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        let dirty = self.player.take_dirty();
        if let Some(surface) = self.player.surface() {
            if self.texture.is_none() {
                let id = renderer.upload(surface);
                self.texture = Some(id);
            } else if dirty {
                let id = self.texture.expect("刚判过 is_none");
                if !renderer.update_texture(id, surface) {
                    // 尺寸变了（理论上不会，stream 尺寸固定）：换新贴图。
                    renderer.free_texture(id);
                    let new_id = renderer.upload(surface);
                    self.texture = Some(new_id);
                }
            }
        }
        self.quads()
    }

    /// 只拼四边形（不碰 renderer）：贴图必须已经由 [`Self::sprites`] 上传过。
    pub(crate) fn quads(&self) -> Vec<SpriteDraw> {
        let Some(surface) = self.player.surface() else {
            return Vec::new();
        };
        let w = surface.width.max(1) as f32;
        let h = surface.height.max(1) as f32;
        // 等比缩放到 640×480 画布内居中（实际影片就是 640×480 ⇒ 正好铺满）。
        let scale = (SCREEN_W / w).min(SCREEN_H / h);
        let dw = w * scale;
        let dh = h * scale;
        let dx = ((SCREEN_W - dw) * 0.5).round();
        let dy = ((SCREEN_H - dh) * 0.5).round();
        let letterboxed = dx != 0.0 || dy != 0.0;
        let Some(tex) = self.texture else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2);
        if letterboxed {
            // 黑底（纯色四边形；`solid` 忽略 texture，填满 640×480 画布）
            let mut black = SpriteDraw::new(tex, 0.0, 0.0);
            black.size = Some((SCREEN_W, SCREEN_H));
            black.solid = Some([0, 0, 0, 255]);
            out.push(black);
        }
        let mut s = SpriteDraw::new(tex, dx, dy);
        s.size = Some((dw, dh));
        out.push(s);
        out
    }

    /// 交出 GPU 贴图句柄（播完 / 关窗时释放）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        self.texture.take().into_iter().collect()
    }

    /// 当前已上传的贴图（只读；诊断/释放用）。
    pub(crate) fn texture_id(&self) -> Option<TextureId> {
        self.texture
    }
}

/// 标题 / 鉴赏的「在屏影片」：编号 + 查表出来的相对路径 + 共享的 GPU 影片层。
pub(crate) struct TitleMovie {
    /// `movie.tbl` 的 id（`LOGO_MOVIE` 或 `Album.tbl` 的 `MOVIE` 值）。
    movie_id: i64,
    /// `PATH` + 文件名（`dat\gadat100.pak`），日志/测试用。
    entry: String,
    /// 共享影片层（解码时序 + 贴图）。
    layer: MovieLayer,
    /// 是否允许 Esc 跳过（原版 `req[3]` 高 16 位非 0 ⇒ `this+368` 非 0）：
    /// 标题 LOGO 与鉴赏 Movie 都传 `0x10000 | id`，所以是 `true`。
    skippable: bool,
}

impl TitleMovie {
    /// 按 `movie.tbl` id 打开（资源经 `Assets`；找不到/打不开 → `Err`，由调用方回退到「没有影片」）。
    pub(crate) fn open(movie_id: i64, assets: Option<&Assets>, skippable: bool) -> Result<Self, String> {
        let (entry, path) = resolve_movie_file(assets, movie_id)?;
        let layer = MovieLayer::open(&path)?;
        Ok(Self {
            movie_id,
            entry,
            layer,
            skippable,
        })
    }

    /// `movie.tbl` id。
    pub(crate) fn movie_id(&self) -> i64 {
        self.movie_id
    }

    /// `PATH` + 文件名（`dat\gadat100.pak`）。
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    /// 推进时间轴。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        self.layer.tick(delta_ms);
    }

    /// 是否已结束（播完 / 解码失败 / 跳过）。
    pub(crate) fn is_finished(&self) -> bool {
        self.layer.is_finished()
    }

    /// 是否允许 Esc 跳过。
    pub(crate) fn skippable(&self) -> bool {
        self.skippable
    }

    /// Esc 跳过（仅在 `skippable()` 时由调用方转进来）。
    pub(crate) fn request_skip(&mut self) {
        self.layer.request_skip();
    }

    /// 是否收到过跳过请求（测试用）。
    pub(crate) fn skip_requested(&self) -> bool {
        self.layer.player().skip_requested()
    }

    /// 当前显示帧序号（测试用）。
    pub(crate) fn current_index(&self) -> u64 {
        self.layer.player().current_index()
    }

    /// 当前帧尺寸（测试用）。
    pub(crate) fn frame_size(&self) -> Option<(u32, u32)> {
        self.layer.player().frame_size()
    }

    /// 帧率（测试用）。
    pub(crate) fn fps(&self) -> (u32, u32) {
        self.layer.player().fps()
    }

    /// 解码错误（若有）。
    pub(crate) fn decode_error(&self) -> Option<&str> {
        self.layer.player().decode_error()
    }

    /// 当前帧要画的精灵（全屏影片）。
    pub(crate) fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.layer.sprites(renderer)
    }

    /// 只拼四边形（贴图已由 `sprites(renderer)` 上传）。
    pub(crate) fn quads(&self) -> Vec<SpriteDraw> {
        self.layer.quads()
    }

    /// 交出 GPU 贴图句柄。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        self.layer.drain_textures()
    }

    /// 当前已上传的贴图（只读）。
    pub(crate) fn texture_id(&self) -> Option<TextureId> {
        self.layer.texture_id()
    }
}
