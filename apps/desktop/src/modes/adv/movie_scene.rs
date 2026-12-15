//! `\Movie(n)` 的全屏 MPEG-1 影片（`gadat1xx.pak`）—— 独立场景语义。
//!
//! # 原版是什么（见 `docs/110-影片播放与MPEG解码.md`）
//!
//! | 项 | 原版 | 本移植 |
//! |---|---|---|
//! | `\Movie(n)` 参数 | `MOVIE` 表序号（不是文件名） | `ga_base.tbl [BASE] MOVIE` → `dat\gadat000.pak+movie.tbl` 的 `MOVIE` 段；`id=n` 的值是 `gadat1NN.pak`，`PATH="dat\"` |
//! | 播放器 | `CDShow`（DirectShow MPEG-I Splitter → MPEG Video/Audio Decoder → Video Renderer） | `fmt-movie`（纯 Rust `oxideav-mpeg12video` 编进二进制） |
//! | 跳过键 | **只有 ESC（VK 27）**（`sub_413400` @ `0x413400`：`a2==27` → `CDShow::Abort`，状态置 5） | 本层把 `InputEvent::Cancel`（Esc 短按）转成 `request_skip()`，其余输入吞掉 |
//! | Ctrl | 原版 `\Movie` **不受 Ctrl 加速**（只认 ESC） | 不计 Ctrl；按住 Ctrl 也不会跳过 |
//! | 音频 | DirectShow MPEG Audio Decoder → Default DirectSound Device | **未实现**：音频 PES 计数后丢弃（报告里写明） |
//! | 播完 | 播放器状态置 5 → ADV 的 deferred 继续 | `is_finished()` → `tick()` 里 `retire_movie()` + `advance()` |
//!
//! # 层序 / 冻结（照 `eyecatch_scene.rs` 的形状）
//!
//! * **全屏替换**：`AdvScene::sprites` 在 `movie.is_some()` 时只返回影片四边形（+ 黑底信箱）
//!   再 `push_cursor`（指针永远最后）。**不**调 `build_sprites`：不叠 ADV 背景、对白、
//!   立绘、`\gFade` 遮罩、章节卡、参数窗。
//! * **ADV 整帧冻结**：`AdvScene::tick` 最前面判 `movie.is_some()`：只推进影片；`advance()` 开头
//!   的闸门也包含 `movie.is_some()`（驱动不会被再取指）；`busy()` 返回 true（保活帧循环）。
//! * **按帧率推进**：`tick(dt_ms)` 累加 `elapsed_ms`，`target = floor(elapsed * fps)`，只在
//!   `target > current_index` 时才解下一帧（**不是**每渲染帧一帧）。`dt` 来自宿主墙钟，
//!   慢机器上跳帧但时间轴正确。
//! * **失败回退**：`MovieScene::open` 任何一步失败（表读不到 / 序号不存在 / 文件打不开 /
//!   首扇区无法识别）→ `AdvScene::start_movie` 打印跳过日志并置 `resume_after_skip`，
//!   与旧行为完全一致；播放中解码出错 → 标记 `finished` + 记录 `decode_error`，下一拍
//!   按「播完」路径回 ADV，**不会卡死**。
//!
//! # 任务取舍（与机器码的已知差异）
//!
//! `docs/81` §5.30 的汇编证明：原版 `\Movie` 的三态状态机全返回 0，ADV 的
//! `CGMan::UpdateObjects` 照常被调 —— 即原版 ADV **不冻结**，影片是另一个模块
//! （`CDShow`）在渲染。本任务书明确要求「期间 ADV 整帧冻结（照 eyecatch_scene.rs 的形状）」，
//! 这里照任务书实现；差异记在 docs/110「与原版的已知差异」。

use std::fs::File;
use std::io::BufReader;

use fmt_image::Surface;
use fmt_movie::MovieDecoder;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;

/// 游戏坐标画布（640×480 体系）。
pub(crate) const SCREEN_W: f32 = 640.0;
pub(crate) const SCREEN_H: f32 = 480.0;

/// 一张在全屏播放的影片。
pub(crate) struct MovieScene {
    /// `\Movie(n)` 的参数（`MOVIE` 表序号）。
    n: i64,
    /// 表里查出来的相对文件（`PATH` + 文件名，如 `dat\gadat102.pak`），日志用。
    entry: String,
    /// 流式解码器（`BufReader<File>`，只在 `tick()` 里拉帧，不预先整部解完）。
    decoder: MovieDecoder<BufReader<File>>,
    /// 最近一次解出的当前帧（RGBA8，直接作为上传源）。
    surface: Option<Surface>,
    /// 当前显示的帧序号（展示顺序，从 0 开始）。
    current_index: u64,
    /// 已经解码并被时间轴消费过的帧数（= current_index + 1，在首帧之后）。
    decoded_frames: u64,
    /// 解到 EOF 才知道的总帧数。
    total_frames: Option<u64>,
    /// 影片开播以来累加的墙钟毫秒。
    elapsed_ms: f64,
    /// 帧率（第一帧解出后由 `MovieDecoder::info()` 给出）。
    fps_num: u32,
    fps_den: u32,
    /// 已播完 / 失败终止。`tick()` 不再做事。
    finished: bool,
    /// 已对解码器调用过 EOF 之后返回 `None`，不再拉帧。
    eof: bool,
    /// 播放中不可恢复的错误（只用于日志）。
    decode_error: Option<String>,
    /// 已上传的 GPU 贴图。
    texture: Option<TextureId>,
    /// 当前帧还没上传/更新。
    dirty: bool,
    /// 用户按 Esc 请求跳过（原版 `sub_413400` 只认 VK_ESCAPE）。
    skip_requested: bool,
    /// Ctrl 是否按住（只记账，对 \Movie 无加速；诊断/测试用）。
    ctrl_held: bool,
}

impl MovieScene {
    /// 解析 `\Movie(n)` → 容器表 → 磁盘文件，并打开解码器。
    ///
    /// 资源链路（没有写死的文件名）：
    /// `Assets::resource_index()`（读 `ga_base.tbl`）→ `BASE/MOVIE`
    /// → `dat\gadat000.pak+movie.tbl` → `fmt_tbl::Iidx` 的 `MOVIE` 段 →
    /// `PATH="dat\"` + `id=n` 的值（`gadat1NN.pak`）。
    ///
    /// 返回值里的 `entry` 是 `PATH` + 文件名（`dat\gadat1NN.pak`），用于日志。
    pub(crate) fn open(n: i64, assets: Option<&Assets>) -> Result<Self, String> {
        let (entry, path) = resolve_movie_file(assets, n)?;
        let file = File::open(&path)
            .map_err(|e| format!("打不开 {}（{e}）", path.display()))?;
        let reader = BufReader::with_capacity(256 * 1024, file);
        let decoder = MovieDecoder::new(reader).map_err(|e| e.to_string())?;
        Ok(Self {
            n,
            entry,
            decoder,
            surface: None,
            current_index: 0,
            decoded_frames: 0,
            total_frames: None,
            elapsed_ms: 0.0,
            fps_num: 0,
            fps_den: 0,
            finished: false,
            eof: false,
            decode_error: None,
            texture: None,
            dirty: false,
            skip_requested: false,
            ctrl_held: false,
        })
    }

    /// `\Movie(n)` 的序号（日志/测试用）。
    pub(crate) fn movie_number(&self) -> i64 {
        self.n
    }

    /// 表里查出来的相对路径（`dat\gadat1NN.pak`，测试/日志用）。
    pub(crate) fn entry(&self) -> &str {
        &self.entry
    }

    /// 是否已结束（播完 / 解码失败 / Esc 跳过）。
    pub(crate) fn is_finished(&self) -> bool {
        self.finished
    }

    /// 当前显示的帧序号（测试用）。
    pub(crate) fn current_index(&self) -> u64 {
        self.current_index
    }

    /// 已解出的总帧数；`None` = 还没到 EOF（测试用）。
    pub(crate) fn total_frames(&self) -> Option<u64> {
        self.total_frames
    }

    /// 头文件给出的帧率 `(分子, 分母)`；首帧之前是 `(0, 0)`。
    pub(crate) fn fps(&self) -> (u32, u32) {
        (self.fps_num, self.fps_den)
    }

    /// 当前帧尺寸（首帧之前 `None`）。
    pub(crate) fn frame_size(&self) -> Option<(u32, u32)> {
        self.surface.as_ref().map(|s| (s.width, s.height))
    }

    /// 播放中遇到的解码错误（若已降级结束）。
    pub(crate) fn decode_error(&self) -> Option<&str> {
        self.decode_error.as_deref()
    }

    /// Esc 请求跳过（`sub_413400` 只认 VK 27）。立即结束。
    pub(crate) fn request_skip(&mut self) {
        self.skip_requested = true;
        self.finished = true;
    }

    /// 是否收到过跳过请求。
    pub(crate) fn skip_requested(&self) -> bool {
        self.skip_requested
    }

    /// 记下 Ctrl 是否按住。**不影响**播放速度：原版 `\Movie` 只认 ESC。
    pub(crate) fn set_ctrl_held(&mut self, held: bool) {
        self.ctrl_held = held;
    }

    /// 当前 Ctrl 记账（测试用）。
    pub(crate) fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    /// 是否已经有一帧可画。
    pub(crate) fn has_frame(&self) -> bool {
        self.surface.is_some()
    }

    /// 推进影片时间轴：`elapsed_ms += dt_ms`；按帧率取整决定要显示第几帧。
    ///
    /// 只在 `target > current_index` 时才向解码器要帧；一帧解出后立即替换 `surface`，
    /// 下一次 `sprites()` 再上传。`dt` 为 0 不会多解帧。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        if self.finished {
            return;
        }
        // 起播：先把第 0 帧解出来（同时拿到 fps/宽高）。
        if self.surface.is_none() && !self.pull() {
            self.finish_with_error_if_any();
            return;
        }
        if self.fps_den == 0 || self.fps_num == 0 {
            // 畸形数据（fps 为 0）：不许把 ADV 永久冻住。
            self.decode_error = Some(format!("畸形帧率 {}/{}", self.fps_num, self.fps_den));
            self.finished = true;
            return;
        }
        self.elapsed_ms += f64::from(delta_ms);
        let fps = f64::from(self.fps_num) / f64::from(self.fps_den);
        let target = (self.elapsed_ms * fps / 1000.0).floor() as u64;
        while self.current_index < target {
            if self.total_frames.is_some() {
                break;
            }
            if !self.pull() {
                // EOF：最后一帧的展示时长还没走完的话继续显示它
                self.total_frames = Some(self.current_index + 1);
                break;
            }
        }
        if let Some(total) = self.total_frames {
            if target >= total {
                self.finished = true;
            }
        }
    }

    /// 向解码器要下一帧。`false` = EOF 或出错（错误记在 `decode_error`）。
    fn pull(&mut self) -> bool {
        if self.eof {
            return false;
        }
        match self.decoder.next_frame() {
            Ok(Some(frame)) => {
                if let Some(info) = self.decoder.info() {
                    self.fps_num = info.fps_num;
                    self.fps_den = info.fps_den;
                }
                self.current_index = frame.index;
                self.decoded_frames = frame.index + 1;
                self.surface = Some(Surface {
                    width: frame.width,
                    height: frame.height,
                    pixels: frame.rgba,
                });
                self.dirty = true;
                true
            }
            Ok(None) => {
                self.eof = true;
                false
            }
            Err(e) => {
                self.eof = true;
                self.decode_error = Some(e.to_string());
                false
            }
        }
    }

    /// `pull()` 返回 false 时收尾：出过错就标记 finished；正常结束留给 `tick` 的
    /// `total_frames` 判断（首帧都解不出时也直接 finished，避免空转）。
    fn finish_with_error_if_any(&mut self) {
        if self.decode_error.is_some() {
            self.finished = true;
        } else if self.surface.is_none() {
            // 一帧都没解出来（空流）：直接结束，回 ADV。
            self.decode_error = Some("没有解码出任何帧".to_owned());
            self.finished = true;
        }
    }

    /// 这一帧要画的精灵：**只有影片本身**（+ 非 4:3 时的黑底信箱）。
    ///
    /// 贴图上传走 `rt_gfx::Renderer::upload/update_texture`（与 `portrait.rs` /
    /// `chapter_card.rs` 同一个入口：`fmt_image::Surface` RGBA8 → `TextureId`）。
    pub(crate) fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        let Some(surface) = self.surface.as_ref() else {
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

        if self.texture.is_none() {
            let id = renderer.upload(surface);
            self.texture = Some(id);
            self.dirty = false;
        } else if self.dirty {
            let id = self.texture.expect("刚判过 is_none");
            if !renderer.update_texture(id, surface) {
                // 尺寸变了（理论上不会，stream 尺寸固定）：换新贴图。
                renderer.free_texture(id);
                let new_id = renderer.upload(surface);
                self.texture = Some(new_id);
            }
            self.dirty = false;
        }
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

    /// 交出 GPU 贴图句柄（播完 / 关窗时由 `AdvScene` 释放）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        self.texture.take().into_iter().collect()
    }
}

/// 把 `\Movie(n)` 解析成（日志用的相对路径，磁盘绝对路径）。
///
/// * `n` 是 `MOVIE` 表里的**序号（id）**，不是数组下标第 n 条（表有缺口 12/13/25）。
/// * 表本身来自 `ga_base.tbl` 的 `BASE/MOVIE`（`assets.resource_index().movie_table()`），
///   代码里没有 `movie.tbl`/`gadat100.pak` 这类字面量。
/// * 表值 `PATH="dat\"` 是相对游戏根目录的目录；本工程的 `Assets::dir()` 就是
///   那个 `dat` 目录（`GA_DAT_DIR` 覆盖），所以磁盘路径 = `assets.dir().join(文件名)`。
pub(crate) fn resolve_movie_file(
    assets: Option<&Assets>,
    n: i64,
) -> Result<(String, std::path::PathBuf), String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 没有资源目录时跳过（与仓里其它 real_* 同约定）。
    fn assets() -> Option<Assets> {
        Assets::open_default().ok()
    }

    /// ① 真实表：`MOVIE` 表的 `id → 文件名` 映射（含缺口）。
    ///
    /// 钉住的决策：`\Movie(n)` 的 `n` 直接是 `MOVIE` 表 id；缺口 12/13/25 必须查不到
    /// 而不是错位到别的影片。
    #[test]
    fn real_movie_table_maps_ids_and_reports_gaps() {
        let Some(assets) = assets() else {
            return;
        };
        let (e0, p0) = resolve_movie_file(Some(&assets), 0).expect("id 0 必须存在");
        assert_eq!(e0, "dat\\gadat100.pak", "id 0 是 gadat100.pak（PATH + 值）");
        assert!(p0.is_file(), "解析出来的磁盘路径必须存在：{}", p0.display());
        let (e1, _) = resolve_movie_file(Some(&assets), 1).unwrap();
        assert_eq!(e1, "dat\\gadat101.pak");
        let (e2, _) = resolve_movie_file(Some(&assets), 2).unwrap();
        assert_eq!(e2, "dat\\gadat102.pak", "0110.scn 开场的 \\movie(2) 是 gadat102");
        let (e11, _) = resolve_movie_file(Some(&assets), 11).unwrap();
        assert_eq!(e11, "dat\\gadat111.pak");
        let (e14, _) = resolve_movie_file(Some(&assets), 14).unwrap();
        assert_eq!(e14, "dat\\gadat114.pak", "id 11 之后的下一条是 14（12/13 是缺口）");
        let (e32, _) = resolve_movie_file(Some(&assets), 32).unwrap();
        assert_eq!(e32, "dat\\gadat132.pak");
        for gap in [12i64, 13, 25, 33, -1] {
            assert!(
                resolve_movie_file(Some(&assets), gap).is_err(),
                "序号 {gap} 不在表里，必须报错（回退到跳过），不许错位"
            );
        }
        assert!(
            resolve_movie_file(None, 1).is_err(),
            "没有资源入口时必须报错（回退到跳过）"
        );
    }

    /// ② 开一部真影片（gadat100：最短的 146 帧）并把它播完。
    ///
    /// 钉住的决策：
    /// * 首帧尺寸来自解码器（640×480），不是代码里的常量；
    /// * 帧按 `dt` 累积推进：`tick(1)` × 9 之后仍停在第 0 帧（**不是**每 tick 一帧）；
    /// * 一次给足 `dt` 会按帧率追到对应帧；
    /// * 到 EOF 后继续显示最后一帧，直到 `elapsed >= total / fps` 才 `finished`；
    /// * Ctrl 记账不影响时间轴（原版 \Movie 不认 Ctrl）。
    #[test]
    fn real_gadat100_plays_by_frame_rate_and_finishes_at_duration() {
        let Some(assets) = assets() else {
            return;
        };
        let mut movie = MovieScene::open(0, Some(&assets)).expect("gadat100 必须能打开");
        assert_eq!(movie.entry(), "dat\\gadat100.pak");
        assert!(!movie.has_frame(), "open 不预解码");
        // 首帧：tick(1)
        movie.tick(1);
        assert_eq!(movie.frame_size(), Some((640, 480)), "首帧尺寸来自 sequence header");
        assert_eq!(movie.fps(), (30000, 1001), "帧率来自 sequence header");
        assert_eq!(movie.current_index(), 0);
        assert!(!movie.is_finished(), "4.85 s 的影片不可能 1 ms 就完");
        // 再走 9 ms：累计 10 ms ⇒ floor(0.010 * 29.97) = 0，仍停在第 0 帧。
        for _ in 0..9 {
            movie.tick(1);
        }
        assert_eq!(movie.current_index(), 0, "tick(1)×10 不能解码出 10 帧（不是每帧一帧）");
        // 再给 1000 ms ⇒ 累计 1010 ms ⇒ target=floor(1.010*29.97)=30
        movie.tick(1000);
        assert_eq!(movie.current_index(), 30, "dt 累积到 1.01 s 应显示第 30 帧（1010ms×30000/1001/1000）");
        // Ctrl 记账不改变节奏
        movie.set_ctrl_held(true);
        movie.tick(1000);
        assert_eq!(movie.current_index(), 60, "Ctrl 不加速 \\Movie（累计 2.01 s → 第 60 帧）");
        assert!(movie.ctrl_held());
        movie.set_ctrl_held(false);
        // 一把播完：给 10 秒 ⇒ 追到 EOF（146 帧）
        movie.tick(10_000);
        assert_eq!(movie.total_frames(), Some(146), "gadat100 一共 146 帧（ffprobe -count_frames 同值）");
        assert_eq!(movie.current_index(), 145, "EOF 后停在最后一帧");
        assert!(movie.is_finished(), "elapsed(11.01s) >= 146/29.97=4.87s ⇒ 已结束");
        // 结束后再 tick 什么都不动
        movie.tick(1000);
        assert_eq!(movie.current_index(), 145);
    }

    /// ③ 中途（未到总时长）不能提前结束；Esc 可立即跳过。
    #[test]
    fn real_gadat100_not_finished_before_the_last_frame_duration_and_esc_skips() {
        let Some(assets) = assets() else {
            return;
        };
        let mut movie = MovieScene::open(0, Some(&assets)).expect("gadat100");
        // 4.8 s < 146/29.97=4.871 s ⇒ 不应结束（仍显示最后一帧）
        movie.tick(4_800);
        assert_eq!(
            movie.current_index(),
            143,
            "4.8 s → target=floor(4.8×30000/1001)=143；还没到 EOF（146 帧）"
        );
        assert_eq!(movie.total_frames(), None, "还没拉到 EOF，总帧数未知");
        assert!(!movie.is_finished(), "4.8 s 还没播满整段，不能提前回 ADV");
        // Esc（原版 sub_413400 只认 VK 27）立刻结束，且标记 skip_requested。
        movie.request_skip();
        assert!(movie.is_finished());
        assert!(movie.skip_requested());
        // 另一路：按帧率播到 4.90 s 自己结束
        let mut movie = MovieScene::open(0, Some(&assets)).expect("gadat100");
        movie.tick(4_900);
        assert!(movie.is_finished(), "4.9 s > 4.871 s ⇒ 自动结束");
    }

    /// ④ 打不开的影片必须返回 Err（调用方回退到旧行为），不许 panic。
    #[test]
    fn missing_or_gap_movie_falls_back_with_error() {
        let Some(assets) = assets() else {
            return;
        };
        for n in [12i64, 13, 25, 33, 99, -5] {
            assert!(
                MovieScene::open(n, Some(&assets)).is_err(),
                "\\Movie({n}) 没有对应文件时必须返回 Err（跳过回退），不是 panic"
            );
        }
        assert!(MovieScene::open(1, None).is_err(), "无资源入口必须 Err");
    }
}
