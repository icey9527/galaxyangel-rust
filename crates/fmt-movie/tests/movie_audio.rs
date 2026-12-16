//! 影片音轨（`fmt_movie::MovieAudioDecoder` / `MoviePlayer` 音频时钟）的真档测试。
//!
//! 只解码，不开窗、不碰声卡、不调 ffmpeg。数据目录 `GA_DAT_DIR` / 默认 `D:\ga\Dat`；
//! 没有数据时整条跳过（与 `real_movie.rs` 同一约定）。
//!
//! 离线对照数字（ffprobe 9.x / ffmpeg -c:a pcm_s16le；仅作核对基准，见 docs/119）：
//!
//! | 文件 | MP2 帧数 | 采样帧/声道 | 时长 | ffprobe 音轨时长 | 库解码坏帧 | 与视频时长差 |
//! |---|---:|---:|---:|---:|---:|---:|
//! | gadat100.pak | 187 | 215424 | 4.884898 s | 4.832644 s（ffmpeg 估计） | 109（静音顶替，ffmpeg 同位置静音） | +13.4 ms（< 1 视频帧 33.37 ms） |
//! | gadat101.pak | 3829 | 4411008 | 100.022857 s | 100.022856 s | 0 | 音轨比视频（2383 帧 @24 = 99.291667 s）长 0.731190 s |
//! | gadat102.pak | 3146 | 7248384 | 82.181224 s | 82.181222 s | 0 | 音轨比视频（1966 帧 @24 = 81.916667 s）长 0.264557 s |
//!
//! `gadat101/102` 的视频帧数是按原版 `CamouflageFile` 解开伪装首扇区后的值（docs/121）；
//! 两条轨的 first PTS 都等于音频的 0.541667 s（90000 分母下 48750），所以**不需要** PTS 偏移。

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use fmt_movie::{AudioInfo, AudioState, MovieAudioDecoder, MoviePlayer, AUDIO_LEAD_SAMPLES};

fn dat_dir() -> PathBuf {
    std::env::var_os("GA_DAT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\ga\Dat"))
}

fn pak(num: u32) -> Option<PathBuf> {
    let p = dat_dir().join(format!("gadat{num}.pak"));
    p.is_file().then_some(p)
}

fn sample_rms(pcm: &[i16]) -> f64 {
    if pcm.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = pcm.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / pcm.len() as f64).sqrt()
}

/// ① 真档 gadat100（4.85 s LOGO）：音轨参数来自 MP2 帧头；187 帧 × 1152 采样/声道；
/// 4.884898 s 与视频 146 帧 @30000/1001 = 4.871533 s 相差 13.4 ms < 1 帧（33.37 ms）。
///
/// gadat100 的音轨里有坏帧（库里没有 conceal 接口）：解码器报错时输出**等长静音帧**，
/// 不压缩时间轴 —— 实测 109 帧静音顶替，好帧仍落在 ffmpeg 的同一时间点（docs/119 §4）。
#[test]
fn real_gadat100_audio_decodes_to_pcm_and_aligns_with_video_within_one_frame() {
    let Some(path) = pak(100) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let f = File::open(&path).unwrap();
    let mut dec = MovieAudioDecoder::new(BufReader::with_capacity(64 * 1024, f)).unwrap();
    let mut frames = 0u64;
    let mut samples_per_channel = 0u64;
    let mut peak = 0i32;
    let mut non_silent_frames = 0u64;
    let mut first_non_silent = None;
    loop {
        match dec.next_frame().expect("gadat100 音轨解码不应报错") {
            Some(fr) => {
                let info = AudioInfo {
                    sample_rate: fr.sample_rate,
                    channels: fr.channels,
                };
                assert_eq!(
                    info,
                    AudioInfo {
                        sample_rate: 44100,
                        channels: 2
                    },
                    "音轨参数必须来自 MP2 帧头（44100 Hz / 立体声）"
                );
                assert_eq!(fr.frames, 1152, "MPEG-1 Layer II 每帧每声道 1152 采样");
                assert_eq!(fr.pcm.len(), 1152 * 2, "交错立体声 PCM 长度 = 1152 × 2");
                assert_eq!(fr.index, frames, "帧序号从 0 连续");
                let rms = sample_rms(&fr.pcm);
                if rms > 0.0 {
                    non_silent_frames += 1;
                    if first_non_silent.is_none() {
                        first_non_silent = Some(frames);
                    }
                }
                for &s in &fr.pcm {
                    peak = peak.max(i32::from(s).abs());
                }
                frames += 1;
                samples_per_channel += u64::from(fr.frames);
            }
            None => break,
        }
    }
    let info = dec.info().expect("解出音轨后必须有 info");
    assert_eq!((info.sample_rate, info.channels), (44100, 2));
    assert_eq!(frames, 187, "gadat100 音轨 = 187 个 MP2 帧");
    assert_eq!(
        samples_per_channel, 215_424,
        "187 × 1152 = 215424 采样/声道"
    );
    assert_eq!(dec.frames_decoded(), 187);
    let audio_s = samples_per_channel as f64 / 44100.0;
    assert!((audio_s - 4.884_898).abs() < 1e-5, "音轨时长 {audio_s}");
    let video_s: f64 = 146.0 * 1001.0 / 30000.0;
    assert!((video_s - 4.871_533).abs() < 1e-5, "视频时长 {video_s}");
    let one_frame = 1001.0 / 30000.0;
    assert!(
        (audio_s - video_s).abs() < one_frame,
        "音轨 {audio_s}s 与视频 {video_s}s 相差 {:.1} ms，应 < 1 帧 {:.1} ms",
        (audio_s - video_s).abs() * 1000.0,
        one_frame * 1000.0
    );
    let stats = dec.stats();
    assert_eq!(stats.packets, 58, "58 个音频 PES（0xC0）");
    assert_eq!(
        stats.bytes, 117_238,
        "拼出的 MP2 ES 字节数（= ffmpeg -c:a copy 的 117238）"
    );
    assert_eq!(stats.frames, 187);
    assert_eq!(
        stats.concealed, 109,
        "gadat100 的坏帧数（用静音顶替，不压缩时间轴）"
    );
    assert_eq!(stats.discarded_bytes, 1, "ES 尾部 1 个不足一帧的字节");
    assert_eq!(
        non_silent_frames, 78,
        "78 帧真解出声音（32..70 与 89..127）"
    );
    assert_eq!(
        first_non_silent,
        Some(32),
        "第一帧有声音的帧序号 = 32（ffmpeg 同一位置）"
    );
    assert!(
        peak >= 10_000 && peak <= 32_768,
        "峰值应在 i16 满幅附近：{peak}"
    );
    assert!(peak == 20_763, "实测峰值 20763（i16 量化后）：{peak}");
}

/// ② 真档 gadat101（OP1）：整条 100.022857 s 音轨逐帧解出、0 坏帧；
/// 与 ffprobe 的 stream duration 100.022856 s 相差 < 0.1 ms（= 4/44100 s 的量化）。
///
/// 注意：**音轨本身比视频长**（解开伪装后视频 2383 帧 @24 = 99.291667 s → 尾部多
/// 0.731190 s；音乐尾奏淡出到 100.022857 s）。不是解码器丢帧。
#[test]
fn real_gadat101_audio_full_decode_is_100_seconds_and_matches_ffprobe() {
    let Some(path) = pak(101) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let f = File::open(&path).unwrap();
    let mut dec = MovieAudioDecoder::new(BufReader::with_capacity(256 * 1024, f)).unwrap();
    let mut frames = 0u64;
    let mut samples_per_channel = 0u64;
    let mut peak = 0i32;
    let mut sum_sq = 0.0f64;
    let mut n = 0u64;
    loop {
        match dec.next_frame().expect("gadat101 音轨解码不应报错") {
            Some(fr) => {
                assert_eq!((fr.sample_rate, fr.channels, fr.frames), (44100, 2, 1152));
                assert_eq!(fr.pcm.len(), 1152 * 2);
                for &s in &fr.pcm {
                    peak = peak.max(i32::from(s).abs());
                    sum_sq += f64::from(s) * f64::from(s);
                    n += 1;
                }
                frames += 1;
                samples_per_channel += u64::from(fr.frames);
            }
            None => break,
        }
    }
    assert_eq!(frames, 3829, "gadat101 音轨 = 3829 个 MP2 帧（384 kbit/s）");
    assert_eq!(
        samples_per_channel, 4_411_008,
        "3829 × 1152 = 4411008 采样/声道"
    );
    assert_eq!(dec.frames_decoded(), 3829);
    let info = dec.info().unwrap();
    assert_eq!((info.sample_rate, info.channels), (44100, 2));
    let audio_s = samples_per_channel as f64 / 44100.0;
    assert!((audio_s - 100.022_857).abs() < 1e-5, "音轨时长 {audio_s}");
    // ffprobe: a:0 duration=100.022856（`ffprobe -show_entries stream=duration`）。
    assert!(
        (audio_s - 100.022_856).abs() < 1e-4,
        "与 ffprobe 音轨时长 100.022856 s 相差必须 < 0.1 ms：{audio_s}"
    );
    let video_s: f64 = 2383.0 / 24.0;
    assert!((video_s - 99.291_667).abs() < 1e-5);
    assert!(
        audio_s > video_s + 0.7,
        "gadat101 的音轨本身比视频长 0.731 s（不是丢帧/少解），音轨 {audio_s}s 视频 {video_s}s"
    );
    let stats = dec.stats();
    assert_eq!(stats.packets, 2371);
    assert_eq!(
        stats.bytes, 4_801_098,
        "MP2 ES 字节数（ffmpeg -c:a copy 同值）"
    );
    assert_eq!(stats.concealed, 0, "gadat101 的音轨没有坏帧");
    assert_eq!(stats.discarded_bytes, 0, "ES 无剩余字节");
    let rms = (sum_sq / n as f64).sqrt();
    assert!(peak >= 30_000 && peak <= 32_768, "峰值 {peak}");
    assert!(
        rms > 2_000.0 && rms < 12_000.0,
        "整体 RMS {rms:.1} 应在合理有声范围"
    );
    // 与 ffmpeg 解出的 WAV 逐样本对照（docs/119 §4）：max abs diff = 1 LSB、mean abs diff = 0.25。
    assert!((rms - 7668.43).abs() < 1.0, "实测 RMS 7668.43：{rms:.2}");
}

/// ③ `MoviePlayer` 的音频时钟：`tick` 之后「应听到的位置」= `floor(elapsed × rate / 1000)`；
/// 交给输出后端的 PCM 跑到 `clock + AUDIO_LEAD_SAMPLES`（4096 = 2 个 waveOut 2048 帧缓冲）。
#[test]
fn movie_player_audio_clock_equals_elapsed_times_rate_plus_lead_buffer() {
    let Some(path) = pak(100) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let mut p = MoviePlayer::open(&path).unwrap();
    assert_eq!(
        p.audio_state(),
        AudioState::Ready,
        "open 后音轨就绪（还没 tick）"
    );
    assert_eq!(
        p.audio_info(),
        None,
        "采样率/声道数来自 MP2 帧头，首帧之前未知"
    );
    assert_eq!(p.audio_clock_samples(), 0);
    assert_eq!(p.audio_emitted_samples(), 0);

    // tick(1)：elapsed=1 ms → clock=floor(1×44100/1000)=44；PCM 解到 44+4096=4140。
    p.tick(1);
    let info = p.audio_info().expect("首帧音频解出后必须有 audio_info");
    assert_eq!((info.sample_rate, info.channels), (44100, 2));
    assert_eq!(p.audio_state(), AudioState::Playing);
    assert_eq!(p.audio_clock_samples(), 44);
    assert_eq!(p.audio_emitted_samples(), 44 + AUDIO_LEAD_SAMPLES);
    let pcm = p.take_audio_pcm();
    assert_eq!(
        pcm.len() as u64,
        (44 + AUDIO_LEAD_SAMPLES) * 2,
        "交错立体声：i16 个数 = 采样帧 × 2 声道"
    );
    assert_eq!(p.take_audio_pcm().len(), 0, "取一次就清空");

    // tick(1009)：elapsed=1010 ms → clock=44541。
    p.tick(1009);
    assert_eq!(p.audio_clock_samples(), 44_541);
    assert_eq!(p.audio_emitted_samples(), 44_541 + AUDIO_LEAD_SAMPLES);
    let pcm = p.take_audio_pcm();
    assert_eq!(
        pcm.len() as u64,
        (44_541 + AUDIO_LEAD_SAMPLES - (44 + AUDIO_LEAD_SAMPLES)) * 2,
        "每次只取走新增的部分"
    );

    // tick(1000)：elapsed=2010 ms → clock=88641。
    p.tick(1000);
    assert_eq!(p.audio_clock_samples(), 88_641);
    assert_eq!(p.audio_emitted_samples(), 88_641 + AUDIO_LEAD_SAMPLES);
    assert_eq!(
        p.audio_total_samples(),
        None,
        "2.01 s 还没到音轨 EOF（4.88 s）"
    );
    let pcm = p.take_audio_pcm();
    assert_eq!(
        pcm.len() as u64,
        (88_641 + AUDIO_LEAD_SAMPLES - 44_541 - AUDIO_LEAD_SAMPLES) * 2
    );
    assert!(
        pcm.iter().any(|&s| s != 0),
        "2 s 左右的音轨内容必须非静音（证明拿到的是真 PCM，不是静音占位）"
    );

    // 一帧视频都不推进时（dt=0）不会多出 PCM。
    let before_emitted = p.audio_emitted_samples();
    let before_clock = p.audio_clock_samples();
    p.tick(0);
    assert_eq!(p.audio_clock_samples(), before_clock);
    assert_eq!(p.audio_emitted_samples(), before_emitted);
    assert_eq!(p.take_audio_pcm().len(), 0);

    // 常量：lead 正好是 waveOut 缓冲池的 2 个缓冲（2 × 2048 单声道帧）。
    assert_eq!(AUDIO_LEAD_SAMPLES, 2 * 2048);
}

/// ④ 音轨 EOF：解到总长封顶；影片自然播完 → `Finished`、待取 PCM 作废、之后不再出 PCM。
#[test]
fn movie_player_audio_caps_at_total_and_stops_on_natural_finish() {
    let Some(path) = pak(100) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let mut p = MoviePlayer::open(&path).unwrap();
    // 4.8 s：视频还没结束（146/29.97=4.8715 s）；音频提前量已越过音轨 EOF（4.8849 s）。
    p.tick(4800);
    assert!(!p.is_finished(), "4.8 s 视频还没播完");
    assert_eq!(p.audio_clock_samples(), 211_680, "floor(4800×44100/1000)");
    assert_eq!(
        p.audio_total_samples(),
        Some(215_424),
        "提前量把音轨解到 EOF → 总采样帧数 = 187×1152"
    );
    assert_eq!(p.audio_decoded_samples(), 215_424);
    assert_eq!(p.audio_emitted_samples(), 215_424, "封顶在音轨总长");
    assert_eq!(p.audio_state(), AudioState::Playing);
    let dur = p.audio_duration_ms().expect("audio_duration_ms");
    assert!((dur - 4884.898).abs() < 0.01, "音轨总时长 {dur} ms");
    let pcm = p.take_audio_pcm();
    assert_eq!(pcm.len(), 215_424 * 2);

    // 视频在 4871.533 ms 已到末帧；再 tick 到 4875 ms：画面停在最后一帧，
    // 音轨还在走尾奏（音频总长 4884.898 ms），**不能**提前 finished。
    p.tick(75);
    assert_eq!(p.current_index(), 145, "4.875 s 保持最后一帧");
    assert_eq!(
        p.audio_clock_samples(),
        214_987,
        "floor(4875×44100/1000) = 214987 < 215424"
    );
    assert_eq!(p.audio_state(), AudioState::Playing, "尾奏期间仍在 Playing");
    assert!(!p.is_finished(), "视频末帧到了，但尾奏尚未播完 → 不结束");
    assert!(
        p.take_audio_pcm().is_empty(),
        "音频 PCM 已全部发出，尾奏期间不重复出"
    );
    // 4884 ms 仍差 40 个采样帧（<1 ms）到音轨末尾。
    p.tick(9);
    assert_eq!(p.audio_clock_samples(), 215_384, "floor(4884×44100/1000)");
    assert!(!p.is_finished(), "4.884 s 仍 < 4.884898 s，不能提前结束");
    // 4885 ms：clock 封顶到 215424 = 音轨总长、emitted 已满、pending 为空 → 自然结束。
    p.tick(1);
    assert!(p.is_finished(), "4.885 s ≥ 音轨总长 → 整条流结束");
    assert_eq!(
        p.audio_state(),
        AudioState::Finished,
        "结束后音轨状态 = Finished"
    );
    assert_eq!(p.take_audio_pcm().len(), 0, "结束后待取 PCM 为空");
    let emitted_at_finish = p.audio_emitted_samples();
    p.tick(1000);
    assert_eq!(p.take_audio_pcm().len(), 0, "结束后再 tick 不再出 PCM");
    assert_eq!(
        p.audio_emitted_samples(),
        emitted_at_finish,
        "emitted 不再增长"
    );
    assert_eq!(p.audio_state(), AudioState::Finished);
}

/// ★ 真档 gadat101 全片：视频 2383 帧 @24 在 99.291667 s 到末帧；音频总长 100.022857 s。
/// 画面停在最后一帧、音轨继续走完 0.731190 s 尾奏，直到音频时钟到总长才 `finished`。
///
/// 全片要解 2383 帧（debug 很慢），所以 `#[ignore]`；release 手工跑：
/// `cargo test -p fmt-movie --release --test movie_audio -- --ignored --nocapture`
#[test]
#[ignore = "整片解 2383 帧较慢；release 手工跑（本任务 docs/121 已跑并留 log）"]
fn real_gadat101_player_holds_last_frame_through_audio_tail() {
    let Some(path) = pak(101) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let mut p = MoviePlayer::open(&path).unwrap();
    let mut elapsed = 0u32;
    let mut pcm_frames_taken = 0u64;
    let take = |p: &mut MoviePlayer, pcm_frames_taken: &mut u64| {
        *pcm_frames_taken += (p.take_audio_pcm().len() / 2) as u64;
    };
    // 1 s 一拍推进到 99.000 s（视频还在播）。
    while elapsed < 99_000 {
        let dt = (99_000 - elapsed).min(1000);
        p.tick(dt);
        elapsed += dt;
        take(&mut p, &mut pcm_frames_taken);
        assert!(!p.is_finished(), "视频未到末帧（{elapsed} ms）不能结束");
    }
    // 99.292 s：floor(99.292 × 24) = 2383 ≥ 总帧数 2383 → 视频已到末帧。
    p.tick(292);
    elapsed += 292;
    take(&mut p, &mut pcm_frames_taken);
    assert_eq!(
        p.total_frames(),
        Some(2383),
        "解开伪装后 gadat101 共 2383 帧"
    );
    assert_eq!(p.current_index(), 2382, "停在最后一帧（索引 2382）");
    assert_eq!(p.audio_state(), AudioState::Playing);
    assert!(!p.is_finished(), "视频到末帧后必须停在最后一帧等音频尾奏");
    assert_eq!(p.audio_total_samples(), None, "99.292 s 还没解到音轨 EOF");
    let last_surface_ptr = p.surface().unwrap().pixels.as_ptr();
    // 99.950 s：clock + 4096 首次越过音轨总长 4,411,008 → 解到 EOF（audio_total 才已知）。
    p.tick(658);
    elapsed += 658;
    take(&mut p, &mut pcm_frames_taken);
    assert_eq!(
        p.audio_total_samples(),
        Some(4_411_008),
        "3829 × 1152 采样帧"
    );
    assert_eq!(p.audio_emitted_samples(), 4_411_008, "尾奏全部发出");
    assert_eq!(p.audio_clock_samples(), 4_407_795, "floor(99950×44.1)");
    assert_eq!(p.current_index(), 2382, "尾奏期间画面不换帧");
    assert!(!p.is_finished(), "99.95 s 仍 < 100.022857 s 音轨总长");
    assert!(
        p.surface()
            .is_some_and(|s| s.pixels.as_ptr() == last_surface_ptr),
        "保持同一张末帧 surface"
    );
    // 100.022 s：floor(100022×44.1) = 4,410,970，仍差 38 个采样帧（<1 ms）。
    p.tick(72);
    elapsed += 72;
    take(&mut p, &mut pcm_frames_taken);
    assert_eq!(p.audio_clock_samples(), 4_410_970, "floor(100022×44.1)");
    assert!(
        !p.is_finished(),
        "100.022 s 仍 < 100.022857 s，不能提前结束"
    );
    assert!(
        p.take_audio_pcm().is_empty(),
        "全部 PCM 已取走，尾奏末段不重复出"
    );
    // 100.023 s：clock 封顶到总长 → 整条流（视频 + 音频尾奏）播完。
    p.tick(1);
    elapsed += 1;
    assert!(
        p.is_finished(),
        "100.023 s ≥ 音轨总长 100.022857 s → 自然结束"
    );
    assert_eq!(elapsed, 100_023);
    assert_eq!(p.audio_state(), AudioState::Finished);
    assert_eq!(p.take_audio_pcm().len(), 0, "Finished 时 pending 已为空");
    assert_eq!(
        pcm_frames_taken, 4_411_008,
        "累计取走 3829×1152 个单声道帧（尾奏一个不少）"
    );
    let emitted_at_finish = p.audio_emitted_samples();
    p.tick(1000);
    assert!(p.is_finished());
    assert_eq!(
        p.audio_emitted_samples(),
        emitted_at_finish,
        "结束后不再出 PCM"
    );
    assert_eq!(p.current_index(), 2382);
}

/// ⑤ Esc 跳过：`request_skip` 立刻置 `Skipped`、丢弃待取 PCM；之后 `tick` 不再出 PCM。
#[test]
fn movie_player_audio_skip_is_immediate_and_discards_pending_pcm() {
    let Some(path) = pak(100) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let mut p = MoviePlayer::open(&path).unwrap();
    p.tick(1000);
    assert_eq!(p.audio_state(), AudioState::Playing);
    assert!(!p.take_audio_pcm().is_empty(), "1 s 时已经有 PCM 待取走");
    p.tick(100);
    let emitted_before_skip = p.audio_emitted_samples();
    assert_eq!(
        emitted_before_skip,
        48_510 + AUDIO_LEAD_SAMPLES,
        "1.1 s 时的发出去位置 = floor(1100×44.1) + 4096 = 52606"
    );
    // 不先 take：此时 pending 里有 1.1 s 这一轮新解出的 PCM，跳过必须把它清掉。
    p.request_skip();
    assert!(p.is_finished());
    assert!(p.skip_requested());
    assert_eq!(
        p.audio_state(),
        AudioState::Skipped,
        "跳过后音轨状态 = Skipped"
    );
    assert_eq!(p.take_audio_pcm().len(), 0, "跳过时待取 PCM 立刻作废");
    let emitted_at_skip = p.audio_emitted_samples();
    p.tick(1000);
    assert_eq!(p.take_audio_pcm().len(), 0, "跳过后 tick 不再出 PCM");
    assert_eq!(p.audio_emitted_samples(), emitted_at_skip);
    assert_eq!(p.audio_state(), AudioState::Skipped);
}
