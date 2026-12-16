//! 真影片测试（只解码，不开窗、不进游戏、不调 ffmpeg）。
//!
//! 数据目录：`GA_DAT_DIR`，默认 `D:\ga\Dat`。没有数据时整条跳过（与仓里
//! 其它 real_* 测试同约定；CI 没数据不是失败）。
//!
//! 对照数字（离线 `ffprobe -count_frames` 测得，仅作核对基准）：
//!
//! | 文件 | 首扇区 | 帧率 | ffprobe 帧数 | 本解码器帧数 |
//! |---|---|---|---:|---:|
//! | gadat100.pak | 伪装（CamouflageFile XOR） | 30000/1001 | 146 | 146 |
//! | gadat110.pak | A（明文） | 24/1 | 493 | 492（首张 I 帧 oxideav 报 ShortHeader，conceal 下 skipped=1） |
//! | gadat102.pak | 伪装（CamouflageFile XOR） | 24/1 | 1966 | 1966（本轮补回首个 GOP 12 帧） |
//!
//! 前三行的 ffprobe 帧数是把 `.pak` 按原版 `CamouflageFile` 解开后测的（`_tmp` 里的 cam*.mpg）；
//! 不揭开旧“C 类”首扇区直接量只有 1954 帧，缺的正是被伪装包住的首个 GOP。
//!
//! 110 的少 1 帧已定位：ffmpeg 解码该 ES 的第 0 帧自身报 `Warning MVs not available`；
//! oxideav 对首张 I 帧报 `ShortHeader` 后 conceal 跳过；返回首帧的 Y 均值 170.31
//! 与 ffmpeg 第 1 帧（tref=1）的 170.3 一致。见 docs/110。

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::time::Instant;

use fmt_movie::{mean_luma_rgba, MovieDecoder, MovieError};

fn dat_dir() -> PathBuf {
    std::env::var_os("GA_DAT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\ga\Dat"))
}

fn open_movie(num: u32) -> Option<MovieDecoder<BufReader<File>>> {
    let path = dat_dir().join(format!("gadat{num}.pak"));
    if !path.is_file() {
        return None;
    }
    let f = File::open(&path).unwrap_or_else(|e| panic!("打开 {} 失败：{e}", path.display()));
    match MovieDecoder::new(BufReader::with_capacity(256 * 1024, f)) {
        Ok(d) => Some(d),
        Err(e) => panic!("{} 应能作为 MPEG-PS 打开：{e}", path.display()),
    }
}

/// A 类（明文首扇区）gadat110：第一帧几何 / 帧率 / 非全黑。
#[test]
fn real_gadat110_first_frame_geometry_fps_and_luma() {
    let Some(mut dec) = open_movie(110) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let t0 = Instant::now();
    let frame = dec
        .next_frame()
        .expect("gadat110 第一帧应能解码")
        .expect("gadat110 至少有一帧");
    eprintln!("first frame in {:?}", t0.elapsed());
    // ffprobe: width=640 height=480；解码器给的几何必须与之一致（不是代码常量）。
    assert_eq!(
        (frame.width, frame.height),
        (640, 480),
        "gadat110 第一帧尺寸必须与 ffprobe 一致"
    );
    assert_eq!(frame.rgba.len(), 640 * 480 * 4, "RGBA 长度 = w*h*4");
    assert!(
        frame.rgba.chunks_exact(4).all(|p| p[3] == 255),
        "每像素 alpha 必须是不透明 255"
    );
    let mean = mean_luma_rgba(&frame.rgba);
    eprintln!("gadat110 first frame mean RGB = {mean:.2}");
    assert!(
        mean > 20.0,
        "第一帧不能全黑/全零（实测约 180.65，ffmpeg 第 1 帧 RGB 均值 179.77）：{mean}"
    );
    let info = dec.info().expect("解出首帧后 info 必须可用");
    assert_eq!((info.width, info.height), (640, 480));
    assert_eq!(
        (info.fps_num, info.fps_den),
        (24, 1),
        "gadat110 帧率必须来自 sequence header（ffprobe avg_frame_rate=24/1）"
    );
    assert!((info.fps() - 24.0).abs() < 1e-9);
    assert!((info.frame_ms() - 41.6667).abs() < 0.01);
    let stats = dec.stats();
    assert_eq!(
        stats.video_packets, 6100,
        "gadat110 共 6100 个视频 PES 包被喂给解码器"
    );
    assert_eq!(
        stats.audio_packets, 488,
        "488 个音频 PES 包被跳过（音频解码未做，见 docs/110）"
    );
}

/// 伪装 `.pak`（原版 `CamouflageFile` XOR 前 1024 字节）：`0110.scn` 开场 `\movie(2)` → gadat102。
///
/// 解开后首个 GOP 的第一帧是纯黑（淡入起点），到第 12 帧（索引 12）亮度才上来；
/// 旧实现把伪装首扇区整个丢掉，所以“第一帧”其实是这里的第 12 帧（旧实测 34.58）。
#[test]
fn real_gadat102_decamouflaged_first_gop_geometry_fps_and_fade_in() {
    let Some(mut dec) = open_movie(102) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let mut lumas = Vec::new();
    for i in 0..13 {
        let frame = dec
            .next_frame()
            .expect("gadat102 前 13 帧应能解码")
            .expect("gadat102 至少 13 帧");
        assert_eq!(frame.index, i, "显示序号从 0 连续");
        assert_eq!(
            (frame.width, frame.height),
            (640, 480),
            "gadat102 帧尺寸必须与 ffprobe 一致"
        );
        assert_eq!(frame.rgba.len(), 640 * 480 * 4);
        lumas.push(mean_luma_rgba(&frame.rgba));
    }
    eprintln!("gadat102 first 13 mean RGB = {lumas:.2?}");
    assert!(
        lumas[0] < 1.0,
        "解开伪装后第一帧是黑场淡入起点（ffmpeg RGB 均值 0）：{:.2}",
        lumas[0]
    );
    assert!(
        lumas[12] > 20.0,
        "第 12 帧（索引 12）已淡入到非黑（旧首帧实测约 34.58）：{:.2}",
        lumas[12]
    );
    assert!(
        lumas.iter().all(|w| lumas[0] <= *w + 1e-6),
        "淡入亮度必须单调不减：{lumas:.2?}"
    );
    let info = dec.info().expect("info");
    assert_eq!((info.width, info.height), (640, 480));
    assert_eq!(
        (info.fps_num, info.fps_den),
        (24, 1),
        "gadat102 帧率 24/1（ffprobe 同）"
    );
    assert_eq!(dec.stats().discarded_bytes, 0, "解开伪装后不应靠丢字节对齐");
}

/// 伪装 `.pak` gadat100：完整解码 146 帧 = ffprobe 帧数；像素非全黑。
#[test]
fn real_gadat100_full_decode_is_146_frames_and_pixels_are_not_black() {
    let Some(mut dec) = open_movie(100) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let t0 = Instant::now();
    let mut frames = 0u64;
    let mut first_mean = 0.0;
    let mut last_mean = 0.0;
    let mut all_lens_ok = true;
    let mut all_alpha_ok = true;
    loop {
        match dec.next_frame() {
            Ok(Some(f)) => {
                all_lens_ok &= f.rgba.len() == 640 * 480 * 4;
                all_alpha_ok &= f.rgba.chunks_exact(4).all(|p| p[3] == 255);
                let m = mean_luma_rgba(&f.rgba);
                if frames == 0 {
                    first_mean = m;
                }
                last_mean = m;
                assert_eq!(f.index, frames, "帧序号必须从 0 连续递增");
                frames += 1;
            }
            Ok(None) => break,
            Err(MovieError::Decode(e)) => panic!("gadat100 解码失败（第 {frames} 帧后）：{e}"),
            Err(e) => panic!("gadat100 读取失败：{e}"),
        }
    }
    let elapsed = t0.elapsed();
    eprintln!("gadat100: {frames} frames in {elapsed:?}");
    assert_eq!(
        frames, 146,
        "gadat100 必须解出 146 帧（ffprobe -count_frames = 146）"
    );
    assert!(all_lens_ok, "每帧 RGBA 长度都得是 640*480*4");
    assert!(all_alpha_ok, "每帧 alpha 全 255");
    assert!(
        (first_mean - 255.0).abs() < 2.0,
        "gadat100 第一帧是白场淡入（ffmpeg RGB 均值 255.0）：{first_mean}"
    );
    assert!(
        last_mean > 100.0,
        "最后一帧不是黑帧（ffprobe 上它接近白）：{last_mean}"
    );
    let info = dec.info().expect("info");
    assert_eq!((info.width, info.height), (640, 480));
    assert_eq!(
        (info.fps_num, info.fps_den),
        (30000, 1001),
        "gadat100 帧率 29.97（ffprobe avg 30000/1001）"
    );
    let stats = dec.stats();
    assert_eq!(stats.video_packets, 235);
    assert_eq!(stats.audio_packets, 58);
    assert_eq!(stats.concealed, 0, "真实数据不应走 conceal");
    assert_eq!(stats.skipped, 0);
}

/// `#[ignore]` 的性能测量（release 下跑）：`cargo test -p fmt-movie --release -- --ignored --nocapture`
///
/// 预算判断：一帧解码耗时远小于 1/24 s 才适合在线播放（release 实测 gadat102 全片
/// 1966 帧约 23 s ≈ 11.7 ms/帧）。
#[test]
#[ignore = "耗时测量；--release 下手工跑"]
fn measure_full_decode_speed_of_gadat102() {
    let Some(mut dec) = open_movie(102) else {
        eprintln!("跳过：没有 {}", dat_dir().display());
        return;
    };
    let t0 = Instant::now();
    let mut n = 0u64;
    let mut first_frame_time = None;
    loop {
        match dec.next_frame() {
            Ok(Some(_)) => {
                if first_frame_time.is_none() {
                    first_frame_time = Some(t0.elapsed());
                }
                n += 1;
            }
            Ok(None) => break,
            Err(e) => panic!("gadat102 decode error after {n}: {e}"),
        }
    }
    let el = t0.elapsed();
    eprintln!(
        "gadat102: {n} frames, first={first_frame_time:?}, total={el:?}, avg={:.1} ms/frame, stats={:?}",
        el.as_secs_f64() * 1000.0 / n as f64,
        dec.stats()
    );
    assert_eq!(
        n, 1966,
        "gadat102 必须解出 1966 帧（CamouflageFile 解开后的 ffprobe = 1966）"
    );
}
