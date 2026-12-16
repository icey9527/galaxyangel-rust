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
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use fmt_movie::{AudioInfo, AudioState, MovieError, MoviePlayer};
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;
use crate::audio::movie::{movie_gain_from_bgm, MovieAudioOutput};
use crate::audio::{runtime_gain, AudioChannel};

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
    let tbl = fmt_tbl::Iidx::parse(&bytes).map_err(|e| format!("解析 {table_entry} 失败：{e}"))?;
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
    let tbl = fmt_tbl::Iidx::parse(&bytes).map_err(|e| format!("解析 {entry} 失败：{e}"))?;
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
    /// 影片音轨输出（docs/119）：第一次 `tick` 拿到 MP2 帧头给的采样率后才起线程。
    /// `None` = 音轨还没开始 / 没有音轨 / 已停止（静音）。
    audio: Option<MovieAudioOutput>,
}

impl MovieLayer {
    /// 打开一条影片文件。文件打不开保留路径上下文（与原 `MovieScene::open` 同一句报错）。
    ///
    /// 这里**不**打开音频设备：采样率/声道数要等 `MoviePlayer::tick` 解出第一帧 MP2 才知道；
    /// 也避免「影片打不开却先占了声卡」。
    pub(crate) fn open(path: &std::path::Path) -> Result<Self, String> {
        let player = MoviePlayer::open(path).map_err(|e| match e {
            MovieError::Io(io) => format!("打不开 {}（{io}）", path.display()),
            other => other.to_string(),
        })?;
        Ok(Self {
            player,
            texture: None,
            audio: None,
        })
    }

    /// 内层播放器（只读访问器）。
    pub(crate) fn player(&self) -> &MoviePlayer {
        &self.player
    }

    /// 推进时间轴（见 `MoviePlayer::tick`），并把按音频时钟新解出的 PCM 推给输出。
    ///
    /// 起播：`player.audio_info()` 第一次有值时 `MovieAudioOutput::start`（起 `movie-audio`
    /// 线程，音量按 `Gas1` 的 BGM 音量查原版表；设备打不开则打印一行静音继续）。
    /// 停止：`player.is_finished()`（整条流自然播完 / 解码失败）→ `stop_audio()`；Esc 跳过走
    /// [`Self::request_skip`]；释放走 `Drop`。三条路径都调 `MovieAudioOutput::stop`。
    /// 自然播完时，先把这一拍取出的 PCM 推给输出，再用
    /// [`MoviePlayer::finish_if_audio_drained`] 在**同一拍**收尾，避免多等一帧。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        self.player.tick(delta_ms);
        self.pump_audio();
        // pump_audio 已把这一拍的 pending 取走：若视频 END + 音频 END + 尾奏 PCM 已取空，
        // 这一拍即可自然 finished（原版整条流 EC_COMPLETE 的同一时刻）。
        self.player.finish_if_audio_drained();
        if self.player.is_finished() {
            self.stop_audio();
        }
    }

    /// 把播放器本轮新解出的交错 i16 PCM 推入音轨输出队列（不阻塞、不碰设备）。
    fn pump_audio(&mut self) {
        if self.player.is_finished() || self.player.audio_state() == AudioState::Failed {
            self.stop_audio();
            return;
        }
        let Some(info) = self.player.audio_info() else {
            return; // 没有音轨 / 音轨首帧还没解出来
        };
        if self.audio.is_none() {
            // 原版 `sub_4132C0`：播前拿配置块 BGM 音量 → `sub_40C610` → `CDShow::Play(..., -attenuation)`
            // → `IBasicAudio::put_Volume`。只读一次 BGM 档位；不读静音标志（影片路径原版没读）。
            let gain = movie_gain_from_bgm(runtime_gain(AudioChannel::Bgm));
            self.audio = Some(MovieAudioOutput::start(info, gain));
        }
        let pcm = self.player.take_audio_pcm();
        if let Some(out) = self.audio.as_mut() {
            if !pcm.is_empty() {
                out.push_interleaved(&pcm);
            }
        }
    }

    /// 立刻停掉音轨输出（幂等）并丢掉播放器里还没取走的 PCM。
    fn stop_audio(&mut self) {
        if let Some(mut out) = self.audio.take() {
            out.stop(); // AtomicBool stop + 清队列 + waveOutReset + join 线程
        }
        let _ = self.player.take_audio_pcm();
    }

    /// 音轨参数（MP2 帧头；`tick` 之后才有值）。诊断/测试用。
    #[allow(dead_code, reason = "诊断/测试读取")]
    pub(crate) fn audio_info(&self) -> Option<AudioInfo> {
        self.player.audio_info()
    }

    /// 音轨状态（Ready/Playing/Finished/Skipped/Failed/Silent）。诊断/测试用。
    #[allow(dead_code, reason = "诊断/测试读取")]
    pub(crate) fn audio_state(&self) -> AudioState {
        self.player.audio_state()
    }

    /// 音轨输出线程是否还活着（已起播且未停止）。测试用。
    #[allow(dead_code, reason = "测试读取")]
    pub(crate) fn audio_output_active(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| !a.is_stopped())
    }

    /// 音轨输出「已停止」标志的共享句柄（测试用：验证 Drop 后标志被置位）。
    #[allow(dead_code, reason = "测试读取")]
    pub(crate) fn audio_stop_flag(&self) -> Option<Arc<AtomicBool>> {
        self.audio.as_ref().map(|a| a.stop_flag())
    }

    /// 当前音轨输出使用的正增益（起播时由 `Gas1` BGM 档位查表得出）。测试用。
    #[allow(dead_code, reason = "测试读取")]
    pub(crate) fn audio_gain(&self) -> Option<i32> {
        self.audio.as_ref().map(|a| a.gain())
    }

    /// Esc 跳过（`sub_413400`）。立即结束并**立刻停**音轨输出。
    pub(crate) fn request_skip(&mut self) {
        self.player.request_skip();
        self.stop_audio();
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

impl Drop for MovieLayer {
    /// 释放（播完被 `retire_movie_if_finished` 丢掉 / 宿主关窗 / 出错回退）：
    /// 音轨输出立刻停（同一入口 `MovieAudioOutput::stop`），不依赖调用方记得先 `request_skip`。
    fn drop(&mut self) {
        self.stop_audio();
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
    pub(crate) fn open(
        movie_id: i64,
        assets: Option<&Assets>,
        skippable: bool,
    ) -> Result<Self, String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    /// 真实数据路径（与 `fmt-movie/tests/real_movie.rs` 同约定：`GA_DAT_DIR` / 默认 `D:\ga\Dat`；
    /// 缺数据时跳过）。不写死具体文件名字面量：用 `gadat{num}.pak` 拼出来。
    fn pak(num: u32) -> Option<PathBuf> {
        let dir = std::env::var_os("GA_DAT_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"D:\ga\Dat"));
        let p = dir.join(format!("gadat{num}.pak"));
        p.is_file().then_some(p)
    }

    /// ① 现成影片文件（4.85 s）经 `MovieLayer`：open 不开设备；第一次 tick 拿到 MP2 帧头
    /// 的采样率后才起音轨输出；Esc 跳过 → 输出立刻停（AtomicBool 标志 + 线程回收）。
    #[test]
    fn movie_layer_audio_starts_on_first_tick_and_stops_immediately_on_skip() {
        let Some(path) = pak(100) else {
            return;
        };
        let mut layer = MovieLayer::open(&path).expect("gadat100 必须能打开");
        assert_eq!(
            layer.audio_state(),
            AudioState::Ready,
            "open 后音轨就绪但未起播"
        );
        assert!(
            !layer.audio_output_active(),
            "open 不打开音频输出（等采样率/声道数）"
        );

        layer.tick(1);
        assert_eq!(
            layer.audio_info(),
            Some(AudioInfo {
                sample_rate: 44100,
                channels: 2
            }),
            "采样率/声道数来自 MP2 帧头（与 ffprobe 一致）"
        );
        assert_eq!(
            layer.audio_state(),
            AudioState::Playing,
            "第一次 tick 后开始按墙钟出 PCM"
        );
        assert!(
            layer.audio_output_active(),
            "第一次 tick 后音频输出线程已起播"
        );
        let flag = layer.audio_stop_flag().expect("已有音频输出");
        assert!(!flag.load(Ordering::SeqCst), "起播后停止标志为假");

        layer.tick(500);
        assert!(!layer.is_finished());
        assert!(layer.audio_output_active(), "播放中输出线程仍活着");
        assert!(!flag.load(Ordering::SeqCst));

        // Esc 跳过（原版 sub_413400）：与播放器的 request_skip 同一入口 → 音轨立刻停。
        layer.request_skip();
        assert!(layer.is_finished());
        assert_eq!(layer.audio_state(), AudioState::Skipped);
        assert!(
            !layer.audio_output_active(),
            "跳过后输出线程已停（已 join）"
        );
        assert!(
            flag.load(Ordering::SeqCst),
            "停止标志已置位（AtomicBool stop）"
        );
        // 跳过后再 tick 不得重新起播。
        layer.tick(100);
        assert!(!layer.audio_output_active());
        assert_eq!(layer.audio_state(), AudioState::Skipped);
    }

    /// ② 自然播完（4.85 s 影片走完 146 帧 + 13 ms 音频尾奏）：视频到末帧后保持最后一帧，
    /// `is_finished()` 那一拍（整条流结束）才停音轨输出。
    #[test]
    fn movie_layer_audio_stops_when_movie_finishes_naturally() {
        let Some(path) = pak(100) else {
            return;
        };
        let mut layer = MovieLayer::open(&path).expect("gadat100");
        layer.tick(4800);
        assert!(
            !layer.is_finished(),
            "4.8 s 未到 146/29.97=4.87 s，还没播完"
        );
        assert!(layer.audio_output_active(), "播放中输出线程活着");
        let flag = layer.audio_stop_flag().expect("已有音频输出");
        assert!(!flag.load(Ordering::SeqCst));
        // 4.875 s：视频已到末帧（146/29.97=4.8715 s），但音轨总长 4.8849 s，尾奏还没完。
        layer.tick(75);
        assert!(
            !layer.is_finished(),
            "视频到末帧后必须停在最后一帧等音频尾奏（docs/121）"
        );
        assert_eq!(layer.player().current_index(), 145, "尾奏期间保持最后一帧");
        assert_eq!(
            layer.audio_state(),
            AudioState::Playing,
            "尾奏期间音轨仍 Playing"
        );
        assert!(layer.audio_output_active(), "尾奏期间输出线程不得提前停");
        assert!(!flag.load(Ordering::SeqCst));
        // 4.885 s：音频时钟到 215424 采样帧（音轨总长）→ 整条流结束。
        layer.tick(10);
        assert!(layer.is_finished());
        assert_eq!(
            layer.audio_state(),
            AudioState::Finished,
            "自然结束 → Finished"
        );
        assert!(
            !layer.audio_output_active(),
            "结束后输出线程已停（已 join）"
        );
        assert!(flag.load(Ordering::SeqCst), "结束后停止标志已置位");
        layer.tick(100);
        assert!(!layer.audio_output_active(), "结束后再 tick 不得起播");
    }

    /// ③ 释放（`Drop`）：`retire_movie_if_finished` / 宿主关窗丢掉 `MovieLayer` 时必须停音轨，
    /// 不依赖调用方先显式 `request_skip`（共享的停止标志在 drop 后立刻变真）。
    #[test]
    fn movie_layer_drop_stops_audio_output() {
        let Some(path) = pak(100) else {
            return;
        };
        let mut layer = MovieLayer::open(&path).expect("gadat100");
        layer.tick(200);
        assert!(layer.audio_output_active());
        let flag = layer.audio_stop_flag().expect("已有音频输出");
        assert!(!flag.load(Ordering::SeqCst));
        drop(layer);
        assert!(
            flag.load(Ordering::SeqCst),
            "Drop 必须把音轨停止标志置位（并 join 线程）"
        );
    }

    /// ④ 没有音轨的影片（只取前 12 字节 pack 头 + program end 组成的最小 PS）：必须静音降级：
    /// 不起音频线程、不 panic、不把影片卡住。open 直接报「没有解码出任何帧」→ 也可当静音。
    #[test]
    fn movie_layer_without_audio_degrades_to_silence() {
        let mut ps = vec![0u8; 12];
        ps[..4].copy_from_slice(&[0, 0, 1, 0xBA]);
        ps[4] = 0x21;
        ps.extend_from_slice(&[0, 0, 1, 0xB9]);
        let path = std::env::temp_dir().join("ga_movie_layer_no_audio_4c1e.pak");
        std::fs::write(&path, &ps).unwrap();
        let mut layer = MovieLayer::open(&path).expect("首扇区是合法 MPEG-1 pack 头，应能打开");
        assert_eq!(
            layer.audio_state(),
            AudioState::Ready,
            "音轨文件句柄打开成功（还没 tick）"
        );
        layer.tick(1);
        assert!(
            !layer.audio_output_active(),
            "没有可解码音轨帧 → 不启动音频输出"
        );
        assert!(
            layer.is_finished(),
            "没有任何视频帧 → 影片降级结束，不卡住宿主"
        );
        assert!(
            layer.audio_info().is_none(),
            "没有 MP2 帧头 → 不知道采样率，保持静音"
        );
        let _ = std::fs::remove_file(&path);
    }

    /// ⑤ `MovieLayer` 起播音轨时的 gain 来自 `Gas1` 的 BGM 音量（`volume_a`），按原版
    /// `sub_40C610` 表映射；不改 `unknown_18` 静音标志（影片路径原版未读）。
    #[test]
    fn movie_layer_audio_gain_comes_from_gas_bgm_volume_table() {
        let Some(path) = pak(100) else {
            return;
        };
        let _guard = crate::audio::TEST_AUDIO_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        struct RestoreGuard;
        impl Drop for RestoreGuard {
            fn drop(&mut self) {
                crate::audio::apply_gas_settings(&fmt_save::GasSettings::default());
            }
        }
        let _restore = RestoreGuard;

        // 默认 Gas1 BGM=700 → 满音量（增益 0）。
        crate::audio::apply_gas_settings(&fmt_save::GasSettings::default());
        let mut default_layer = MovieLayer::open(&path).expect("gadat100");
        default_layer.tick(1);
        assert_eq!(
            default_layer.audio_gain(),
            Some(0),
            "volume_a=700 → put_Volume(0)"
        );

        // 最低档 BGM=4700（且 unknown_18=1 模拟“静音标志”）：影片路径仍只按左表处理。
        crate::audio::apply_gas_settings(&fmt_save::GasSettings {
            volume_a: 4700,
            unknown_18: 1,
            ..fmt_save::GasSettings::default()
        });
        let mut low_layer = MovieLayer::open(&path).expect("gadat100");
        low_layer.tick(1);
        assert_eq!(
            low_layer.audio_gain(),
            Some(4700),
            "volume_a=4700 → put_Volume(-4700)"
        );
        assert!(
            (crate::audio::gain::gain_to_amplitude(4700) - 10f32.powf(-2.35)).abs() < 1e-6,
            "4700 厘贝 = -47 dB"
        );

        // 中间档 1389 → 表值 689（不是 1389）。
        crate::audio::apply_gas_settings(&fmt_save::GasSettings {
            volume_a: 1389,
            ..fmt_save::GasSettings::default()
        });
        let mut mid_layer = MovieLayer::open(&path).expect("gadat100");
        mid_layer.tick(1);
        assert_eq!(mid_layer.audio_gain(), Some(689));
    }
}
