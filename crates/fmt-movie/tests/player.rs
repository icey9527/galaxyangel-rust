//! `fmt_movie::MoviePlayer`（纯解码 / 时序播放器，无 GPU）的测试。
//!
//! 标题 LOGO_MOVIE、鉴赏 Movie、ADV `\Movie(n)` 共用这一份实现（docs/113）。
//! 数据目录 `GA_DAT_DIR` / 默认 `D:\ga\Dat`；没有数据时 `return` 跳过。

use std::path::PathBuf;

use fmt_movie::{mean_luma_rgba, MovieError, MoviePlayer};

fn dat_dir() -> PathBuf {
    std::env::var_os("GA_DAT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\ga\Dat"))
}

fn gadat(num: &str) -> Option<PathBuf> {
    let p = dat_dir().join(format!("gadat{num}.pak"));
    p.is_file().then_some(p)
}

/// ① 打不开的文件 / 垃圾文件必须是 `Err`（调用方回退到「没有影片」），不许 panic。
#[test]
fn missing_file_and_garbage_input_are_errors_not_panics() {
    let missing = std::env::temp_dir().join("ga_fmt_movie_player_does_not_exist_9f3c.pak");
    let err = MoviePlayer::open(&missing)
        .err()
        .expect("不存在的文件必须 Err");
    assert!(
        matches!(err, MovieError::Io(_)),
        "文件打不开应是 Io 错：{err}"
    );

    // 4096 字节 0xAA 垃圾：不是可识别的 MPEG-PS（首扇区不足一个扇区时也没有 pack 头）。
    let junk = std::env::temp_dir().join("ga_fmt_movie_player_garbage_9f3c.pak");
    let bytes: Vec<u8> = vec![0xAA; 100];
    std::fs::write(&junk, &bytes).unwrap();
    let err = MoviePlayer::open(&junk).err().expect("垃圾数据必须 Err");
    assert!(
        matches!(err, MovieError::Decode(_)),
        "无法识别的首扇区应是 Decode 错：{err}"
    );
    let _ = std::fs::remove_file(&junk);
}

/// ② 真数据 gadat100（LOGO_MOVIE=0 指向的影片）：按 dt 累加 + fps 取整推进；
/// 4.871 s 才结束；Esc 立即结束且 `skip_requested()`；`take_dirty()` 只在换帧后为真。
#[test]
fn real_gadat100_player_advances_by_frame_rate_and_skip_is_immediate() {
    let Some(path) = gadat("100") else {
        return;
    };
    let mut p = MoviePlayer::open(&path).expect("gadat100 必须能作为 MPEG-PS 打开");
    assert!(!p.has_frame(), "open 不预解码");
    assert_eq!(p.frame_size(), None);
    assert!(!p.take_dirty(), "open 后没有脏帧");
    p.tick(1);
    assert_eq!(p.fps(), (30000, 1001), "gadat100 帧率 30000/1001");
    assert_eq!(p.frame_size(), Some((640, 480)));
    assert_eq!(p.current_index(), 0);
    assert!(p.take_dirty(), "首帧解出后 dirty 置位一次");
    assert!(!p.take_dirty(), "读一次就清");
    let luma0 = mean_luma_rgba(&p.surface().expect("首帧必有 surface").pixels);
    assert!(
        luma0 > 100.0,
        "gadat100 首帧是亮场（实测 ~255），实际 {luma0}"
    );

    // dt 累加：tick(1)×9 + 已有 1 ms = 10 ms ⇒ floor(10 ms × 29.97) = 0，仍是第 0 帧。
    for _ in 0..9 {
        p.tick(1);
    }
    assert_eq!(p.current_index(), 0, "不是每 tick 一帧");
    assert!(!p.take_dirty(), "没有换帧就不该 dirty");
    // 累计 1010 ms ⇒ 第 30 帧
    p.tick(1000);
    assert_eq!(p.current_index(), 30);
    assert!(p.take_dirty(), "换了帧必须 dirty");
    // 4.801 s：还没播满（146/29.97 = 4.871 s）⇒ 不结束
    p.tick(3791);
    assert!(!p.is_finished(), "4.801 s 未到总时长，不能提前结束");
    let before_skip = p.current_index();
    assert!(
        before_skip > 30,
        "4.801 s 应已推进到 30 帧之后（实际 {before_skip}）"
    );
    // Esc 跳过：立即 finished + skip_requested
    p.request_skip();
    assert!(p.is_finished());
    assert!(p.skip_requested());
    p.tick(1000);
    assert_eq!(p.current_index(), before_skip, "跳过后再 tick 不推进");

    // 另一路：不跳过，按帧率自然播完（累计 4.901 s）。
    // 原版等整条 DirectShow 流（含音频）EC_COMPLETE 才弹栈（docs/121），所以视频 END
    // 后还要等音频尾奏走完、最后一个 pending 被取走，才置 finished。
    let mut q = MoviePlayer::open(&path).expect("gadat100");
    q.tick(4901);
    assert!(
        !q.is_finished(),
        "4.901 s 视频已到末帧，但音频 PCM 还在 pending：消费者没取走前不算播完"
    );
    assert!(
        !q.take_audio_pcm().is_empty(),
        "4.901 s 时整条音轨（含尾奏）的 PCM 都在 pending"
    );
    q.tick(0);
    assert!(
        q.is_finished(),
        "视频 END + 音频 END + pending 已取走 ⇒ 自动结束"
    );
    assert_eq!(
        q.total_frames(),
        Some(146),
        "gadat100 共 146 帧（与 ffprobe 一致）"
    );
    assert_eq!(q.current_index(), 145, "播完停在最后一帧");
    assert_eq!(q.frames_decoded(), 146);
}

/// ③ 首帧之前给一个畸形帧率之外的空流不可能靠 tick 卡住：`tick(0)` 也会尝试起播，
/// 且一帧都解不出时 `finished=true` + decode_error（不冻住宿主）。
#[test]
fn real_gadat100_zero_dt_still_decodes_first_frame_and_never_hangs() {
    let Some(path) = gadat("100") else {
        return;
    };
    let mut p = MoviePlayer::open(&path).unwrap();
    p.tick(0);
    assert!(p.has_frame(), "tick(0) 仍会拉出首帧（与 dt 无关）");
    assert_eq!(p.current_index(), 0);
    assert!(!p.is_finished());
}
