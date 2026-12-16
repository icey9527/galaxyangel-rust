//! `\Movie(n)` 的全屏 MPEG-1 影片（`gadat1xx.pak`）—— 独立场景语义。
//!
//! # 原版是什么（见 `docs/110-影片播放与MPEG解码.md`、`docs/113`）
//!
//! | 项 | 原版 | 本移植 |
//! |---|---|---|
//! | `\Movie(n)` 参数 | `MOVIE` 表序号（不是文件名） | `ga_base.tbl [BASE] MOVIE` → `dat\gadat000.pak+movie.tbl` 的 `MOVIE` 段；`id=n` 的值是 `gadat1NN.pak`，`PATH="dat\"` |
//! | 播放器 | `CDShow`（DirectShow MPEG-I Splitter → MPEG Video/Audio Decoder → Video Renderer） | `fmt-movie`（纯 Rust `oxideav-mpeg12video` 编进二进制） |
//! | 跳过键 | **ESC（VK 27）或左键按下**，同一个 skippable 门 `this+0x170`（= `HIWORD(req[3]) != 0`）：`vtable[13]` OnKeyDown `0x413400`（`a2==27`）与 `vtable[16]` OnLButtonDown `0x413450` 都先判 `[+0x170]`，再 `CDShow::Abort` + `Pause(0)` + 状态置 5（docs/124 更正 docs/113） | 本层把 `InputEvent::Cancel`（Esc 短按）与 `InputEvent::Click`（左键）转成 `request_skip()`（前提 `skippable()`），其余输入吞掉 |
//! | Ctrl | 原版 `\Movie` **不受 Ctrl 加速**（`0x413400` / `0x413450` 只认 Esc / 左键） | 不计 Ctrl；按住 Ctrl 也不会跳过 |
//! | 音频 | DirectShow MPEG Audio Decoder → Default DirectSound Device | MP2 解码已实现：`fmt-movie` 的 `MovieAudioDecoder`（纯 Rust `oxideav-mp2`）+ `MoviePlayer` 音频时钟；由 `MovieLayer` 接到 `audio::movie::MovieAudioOutput`（降混单声道 → waveOut；无设备/非 Windows 静音降级）。见 docs/119 |
//! | 播完 | 播放器状态置 5 → ADV 的 deferred 继续 | `is_finished()` → `tick()` 里 `retire_movie()` + `advance()` |
//!
//! # 解码 / 时序是公共的（`fmt_movie::MoviePlayer`）
//!
//! 标题 director 的 `LOGO_MOVIE(n)`（`0x41A9F3` 写 `{9,2,1,0x10000|LOGO_MOVIE}`）与
//! 鉴赏的 Movie 条目（`0x407E6B` 写 `{9,2,0x10000|movie_id}`）在原版里是**同一个**
//! `type 9` director（ctor `0x412E30` / init `0x412FC0`）。所以「解码 + 按 dt/帧率推进 +
//! Esc 跳过 + 失败不卡死」只有一份实现 `fmt_movie::MoviePlayer`；本文件只负责
//! 资源定位（`resolve_movie_file`）与 GPU 贴图上传 / 精灵拼装。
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

use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;
pub(crate) use crate::modes::title::movie::resolve_movie_file;
use crate::modes::title::movie::MovieLayer;

/// 一张在全屏播放的影片。
pub(crate) struct MovieScene {
    /// `\Movie(n)` 的参数（`MOVIE` 表序号）。
    n: i64,
    /// 表里查出来的相对文件（`PATH` + 文件名，如 `dat\gadat102.pak`），日志用。
    entry: String,
    /// 公共的影片层（解码时序 + GPU 贴图），与标题 LOGO / 鉴赏 Movie 共用。
    layer: MovieLayer,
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
        let layer = MovieLayer::open(&path)?;
        Ok(Self {
            n,
            entry,
            layer,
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
        self.layer.is_finished()
    }

    /// 当前显示的帧序号（测试用）。
    pub(crate) fn current_index(&self) -> u64 {
        self.layer.player().current_index()
    }

    /// 已解出的总帧数；`None` = 还没到 EOF（测试用）。
    pub(crate) fn total_frames(&self) -> Option<u64> {
        self.layer.player().total_frames()
    }

    /// 头文件给出的帧率 `(分子, 分母)`；首帧之前是 `(0, 0)`。
    pub(crate) fn fps(&self) -> (u32, u32) {
        self.layer.player().fps()
    }

    /// 当前帧尺寸（首帧之前 `None`）。
    pub(crate) fn frame_size(&self) -> Option<(u32, u32)> {
        self.layer.player().frame_size()
    }

    /// 播放中遇到的解码错误（若已降级结束）。
    pub(crate) fn decode_error(&self) -> Option<&str> {
        self.layer.player().decode_error()
    }

    /// 是否允许跳过：原版 `this+0x170` = `HIWORD(req[3]) != 0`（`sub_412FC0` @ `0x412FE5..0x412FF1`）。
    ///
    /// `\movie(n)` 的请求恒为 `{9,2,1,n|0x10000}`（`0x429EEB..0x429EFD`，
    /// docs/110/113）⇒ 高 16 位 = 1 ⇒ **恒可跳过**；Esc 与左键共用这一个门。
    pub(crate) fn skippable(&self) -> bool {
        true
    }

    /// Esc（`sub_413400`，VK 27）或左键（`sub_413450`，vtable[16] OnLButtonDown）
    /// 请求跳过 —— 两者是同一个 skippable 门 + 同一套 `Abort`/状态 5。立即结束。
    pub(crate) fn request_skip(&mut self) {
        self.layer.request_skip();
    }

    /// 是否收到过跳过请求（Esc 或左键）。
    pub(crate) fn skip_requested(&self) -> bool {
        self.layer.player().skip_requested()
    }

    /// 记下 Ctrl 是否按住。**不影响**播放速度：原版 `\Movie` 不认 Ctrl。
    pub(crate) fn set_ctrl_held(&mut self, held: bool) {
        self.ctrl_held = held;
    }

    /// 当前 Ctrl 记账（测试用）。
    pub(crate) fn ctrl_held(&self) -> bool {
        self.ctrl_held
    }

    /// 是否已经有一帧可画。
    pub(crate) fn has_frame(&self) -> bool {
        self.layer.player().has_frame()
    }

    /// 推进影片时间轴：`elapsed_ms += dt_ms`；按帧率取整决定要显示第几帧。
    ///
    /// 只在 `target > current_index` 时才向解码器要帧；一帧解出后立即替换 `surface`，
    /// 下一次 `sprites()` 再上传。`dt` 为 0 不会多解帧。
    pub(crate) fn tick(&mut self, delta_ms: u32) {
        self.layer.tick(delta_ms);
    }

    /// 这一帧要画的精灵：**只有影片本身**（+ 非 4:3 时的黑底信箱）。
    ///
    /// 贴图上传走 `rt_gfx::Renderer::upload/update_texture`（与 `portrait.rs` /
    /// `chapter_card.rs` 同一个入口：`fmt_image::Surface` RGBA8 → `TextureId`）。
    pub(crate) fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.layer.sprites(renderer)
    }

    /// 交出 GPU 贴图句柄（播完 / 关窗时由 `AdvScene` 释放）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        self.layer.drain_textures()
    }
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
        assert_eq!(
            e2, "dat\\gadat102.pak",
            "0110.scn 开场的 \\movie(2) 是 gadat102"
        );
        let (e11, _) = resolve_movie_file(Some(&assets), 11).unwrap();
        assert_eq!(e11, "dat\\gadat111.pak");
        let (e14, _) = resolve_movie_file(Some(&assets), 14).unwrap();
        assert_eq!(
            e14, "dat\\gadat114.pak",
            "id 11 之后的下一条是 14（12/13 是缺口）"
        );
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
    /// * 到 EOF 后继续显示最后一帧；整条流（视频末帧 + 音频尾奏，docs/121）走完才 `finished`；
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
        assert_eq!(
            movie.frame_size(),
            Some((640, 480)),
            "首帧尺寸来自 sequence header"
        );
        assert_eq!(movie.fps(), (30000, 1001), "帧率来自 sequence header");
        assert_eq!(movie.current_index(), 0);
        assert!(!movie.is_finished(), "4.85 s 的影片不可能 1 ms 就完");
        // 再走 9 ms：累计 10 ms ⇒ floor(0.010 * 29.97) = 0，仍停在第 0 帧。
        for _ in 0..9 {
            movie.tick(1);
        }
        assert_eq!(
            movie.current_index(),
            0,
            "tick(1)×10 不能解码出 10 帧（不是每帧一帧）"
        );
        // 再给 1000 ms ⇒ 累计 1010 ms ⇒ target=floor(1.010*29.97)=30
        movie.tick(1000);
        assert_eq!(
            movie.current_index(),
            30,
            "dt 累积到 1.01 s 应显示第 30 帧（1010ms×30000/1001/1000）"
        );
        // Ctrl 记账不改变节奏
        movie.set_ctrl_held(true);
        movie.tick(1000);
        assert_eq!(
            movie.current_index(),
            60,
            "Ctrl 不加速 \\Movie（累计 2.01 s → 第 60 帧）"
        );
        assert!(movie.ctrl_held());
        movie.set_ctrl_held(false);
        // 一把播完：给 10 秒 ⇒ 追到 EOF（146 帧）；MovieLayer 先把尾奏 PCM 全部取走，
        // 再确认音频总长也走完 → 同一拍 finished（原版等整条流 EC_COMPLETE）。
        movie.tick(10_000);
        assert_eq!(
            movie.total_frames(),
            Some(146),
            "gadat100 一共 146 帧（ffprobe -count_frames 同值）"
        );
        assert_eq!(movie.current_index(), 145, "EOF 后停在最后一帧");
        assert!(
            movie.is_finished(),
            "elapsed(11.01s) ≥ max(146/29.97, 音轨 4.884898s) 且尾奏 PCM 已取走 ⇒ 已结束"
        );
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
        // 另一路：按帧率播到 4.90 s 自己结束（> 音轨总长 4.884898 s）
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
