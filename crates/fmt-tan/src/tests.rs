//! `fmt-tan` 的自测：格式解析（合成字节）+ 播放器时间轴（纯内存）。
//!
//! 真实 `pacsr.tan` 字节的验证在 `apps/desktop/src/modes/adv/page_cursor.rs` 的
//! 测试里（那边有 `Assets` 能按名字找到容器条目）。这里用**手工拼出来的**
//! TAN 字节，是为了让「解析规则」这件事不依赖任何容器与资源目录。

use super::*;

/// 手工拼一个 `TAN ` 文件：1 条时间轴 + `steps` 条目 + `frame_count` 帧。
///
/// 帧体故意用各不相同的短字节，方便断言「第 i 帧切出来的就是第 i 段」。
fn build_tan(steps: &[(u32, u32)], frame_count: usize, flags: u32, priority: u32) -> Vec<u8> {
    let n_tl = 1usize;
    let seq_off = HEADER_LEN + 4 * n_tl + 4 * frame_count;
    let seq_len = TIMELINE_ENTRY0 + 8 * steps.len();
    let mut frame_offsets = Vec::new();
    let mut at = seq_off + seq_len;
    for i in 0..frame_count {
        frame_offsets.push(at as u32);
        at += 8 + i; // 帧体长度各不相同，能抓出「切错了段」
    }

    let mut out = Vec::with_capacity(at);
    out.extend_from_slice(b"TAN ");
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&(n_tl as u32).to_le_bytes());
    out.extend_from_slice(&(frame_count as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // currentSeqIndex
    out.extend_from_slice(&priority.to_le_bytes());
    out.extend_from_slice(&(-7i32).to_le_bytes()); // posX
    out.extend_from_slice(&(460i32).to_le_bytes()); // posY
    out.extend_from_slice(&15u32.to_le_bytes()); // W
    out.extend_from_slice(&7u32.to_le_bytes()); // H
    out.extend_from_slice(&(seq_off as u32).to_le_bytes()); // seqOffset[0]
    for off in &frame_offsets {
        out.extend_from_slice(&off.to_le_bytes());
    }
    // 序列块
    out.extend_from_slice(&(steps.len() as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    for &(frame, dur) in steps {
        out.extend_from_slice(&frame.to_le_bytes());
        out.extend_from_slice(&dur.to_le_bytes());
    }
    // 帧体（下标 i 的帧长 8+i 字节，内容全 = i）
    for i in 0..frame_count {
        let len = 8 + i;
        out.extend(std::iter::repeat(i as u8).take(len));
    }
    assert_eq!(out.len(), at);
    out
}

/// `pacsr.tan` 的时间轴形状（`docs/57` §3.2）：首帧等 150，其余 15 项各 50。
fn pacsr_shape() -> Vec<(u32, u32)> {
    let mut steps = vec![(0u32, 150u32)];
    for f in [1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1] {
        steps.push((f, 50));
    }
    steps
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

/// 头部与两张偏移表都按 `docs/57` §6.1 读出来。
#[test]
fn parses_header_tables_and_frame_slices() {
    let steps = pacsr_shape();
    let bytes = build_tan(&steps, 10, 0x0102_0D02, 0x1910);
    let tan = Tan::parse(&bytes).expect("合成 TAN 应当能解析");

    assert_eq!(tan.flags, 0x0102_0D02);
    assert_eq!(tan.priority, 0x1910);
    assert_eq!(tan.pos, (-7, 460));
    assert_eq!(tan.size, (15, 7));
    assert_eq!(tan.steps.len(), 16);
    assert_eq!(
        tan.steps,
        steps
            .iter()
            .map(|&(f, d)| (f as usize, d))
            .collect::<Vec<_>>()
    );
    assert_eq!(tan.frames.len(), 10);
    for (i, body) in tan.frames.iter().enumerate() {
        assert_eq!(body.len(), 8 + i, "第 {i} 帧的长度不对");
        assert!(body.iter().all(|&b| b == i as u8), "第 {i} 帧切到了别的段");
    }
}

/// 一个循环 = 首帧等待 + 全部条目时长；`pacsr.tan` 形状是 900 ms。
#[test]
fn cycle_is_initial_wait_plus_all_steps() {
    let bytes = build_tan(&pacsr_shape(), 10, 0x0102_0D02, 0x1910);
    let tan = Tan::parse(&bytes).expect("应当能解析");
    assert_eq!(tan.initial_wait_ms(), 150);
    assert_eq!(tan.steps.iter().map(|&(_, d)| d).sum::<u32>(), 900);
    assert_eq!(tan.cycle_ms(), 900);
}

/// 帧号序列就是**文件里写的往复序列**（本 crate 不自己算 `frame ± 1`）。
#[test]
fn frame_numbers_are_the_stored_ping_pong_sequence() {
    let bytes = build_tan(&pacsr_shape(), 10, 0, 0);
    let tan = Tan::parse(&bytes).expect("应当能解析");
    let seq: Vec<usize> = tan.frame_numbers().collect();
    assert_eq!(
        seq,
        vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1],
        "条目 0 是首帧前等待（帧号 0），其后才是 1..8..1 的往复"
    );
}

/// 各种坏数据都返回错误、不 panic。
#[test]
fn rejects_broken_input_without_panicking() {
    assert!(matches!(Tan::parse(b"TAN "), Err(TanError::TooShort { .. })));
    let mut bytes = build_tan(&pacsr_shape(), 10, 0, 0);
    bytes[0..4].copy_from_slice(b"NOPE");
    assert!(matches!(Tan::parse(&bytes), Err(TanError::BadMagic(_))));

    // 帧数 1 ⇒ 不是动画
    let bytes = build_tan(&[(0, 150)], 1, 0, 0);
    assert!(matches!(
        Tan::parse(&bytes),
        Err(TanError::NotAnAnimation { frames: 1 })
    ));

    // 截断
    let bytes = build_tan(&pacsr_shape(), 10, 0, 0);
    assert!(matches!(
        Tan::parse(&bytes[..20]),
        Err(TanError::TooShort { .. })
    ));

    // 帧偏移表指向文件外（表在 `0x28 + 4*seqCount` 处，这里 seqCount = 1）
    let mut bytes = build_tan(&pacsr_shape(), 10, 0, 0);
    let bad = (bytes.len() as u32 + 4096).to_le_bytes();
    bytes[HEADER_LEN + 4..HEADER_LEN + 8].copy_from_slice(&bad);
    assert!(matches!(
        Tan::parse(&bytes),
        Err(TanError::BadFrameRange { .. })
    ));
}

// ---------------------------------------------------------------------------
// 单帧 .tan（docs/169）：原版 CGTanObj 对 frameCount == 1 照样画 frames[0]
// ---------------------------------------------------------------------------

/// 单帧 `.tan`：`parse_any` 接受并把唯一一帧切出来；`parse` 仍按「动画解析器」
/// 语义拒绝（旧标题/ADV 调用方靠它区分「该走 TanAnim」还是「静态单帧」）。
#[test]
fn parse_any_accepts_single_frame_tan_while_parse_still_rejects_it() {
    let bytes = build_tan(&[(0, 1000)], 1, 0x0102_0D00, 0xA130);
    let tan = Tan::parse_any(&bytes).expect("单帧 .tan 必须能被 parse_any 解析");
    assert_eq!(tan.flags, 0x0102_0D00);
    assert_eq!(tan.priority, 0xA130, "单帧照样有 TAN 头 +0x14 priority");
    assert_eq!(tan.pos, (-7, 460));
    assert_eq!(tan.size, (15, 7));
    assert!(tan.is_single_frame());
    assert_eq!(tan.frames.len(), 1);
    // build_tan 第 0 帧的帧体是 8 个 0x00；切出来的片必须正好是那一段（下标即帧号）。
    assert_eq!(tan.frames[0], &[0u8; 8]);
    // 单帧也有时间轴（真数据 pxbtn01.tan = [(0, 1000)]），不换帧。
    assert_eq!(tan.steps, vec![(0usize, 1000u32)]);
    assert_eq!(tan.initial_wait_ms(), 1000);
    assert_eq!(tan.cycle_ms(), 1000);
    assert_eq!(tan.frame_numbers().collect::<Vec<_>>(), vec![0usize]);

    assert!(matches!(
        Tan::parse(&bytes),
        Err(TanError::NotAnAnimation { frames: 1 })
    ));
}

/// 0 帧的 `.tan` 不是图，`parse_any` 也拒绝（错误与旧 `parse` 一致）。
#[test]
fn parse_any_still_rejects_zero_frame_tan() {
    let bytes = build_tan(&[(0, 1000)], 0, 0, 0);
    assert!(matches!(
        Tan::parse_any(&bytes),
        Err(TanError::NotAnAnimation { frames: 0 })
    ));
    assert!(matches!(
        Tan::parse(&bytes),
        Err(TanError::NotAnAnimation { frames: 0 })
    ));
}

/// 多帧上 `parse_any` 与 `parse` 逐字段相同（旧调用方换用 parse_any 不会改变任何东西）。
#[test]
fn parse_any_equals_parse_for_multi_frame_tan() {
    let bytes = build_tan(&pacsr_shape(), 10, 0x0102_0D02, 0x1910);
    let a = Tan::parse(&bytes).expect("多帧动画");
    let b = Tan::parse_any(&bytes).expect("多帧动画（parse_any）");
    assert_eq!(a, b);
    assert!(!a.is_single_frame());
}

/// 单帧 `.tan` 建出的 `TanAnim` 永远停在同一帧（`frames.len() <= 1` 不推进）。
#[test]
fn single_frame_tan_anim_stays_on_frame_zero() {
    let bytes = build_tan(&[(0, 1000)], 1, 0, 0);
    let tan = Tan::parse_any(&bytes).expect("单帧");
    let mut anim = TanAnim::new(vec![42usize], tan.steps.clone()).expect("单帧也能建播放器");
    for _ in 0..100 {
        anim.advance(16);
    }
    assert_eq!(anim.current_frame_index(), Some(0));
    assert_eq!(anim.current_frame(), Some(&42));
    assert_eq!(anim.step_idx(), 0);
}

// ---------------------------------------------------------------------------
// 播放器
// ---------------------------------------------------------------------------

/// 用「帧号本身」当帧内容，这样 `current_frame()` 直接报出帧号。
fn shaped_anim(frame_count: usize) -> TanAnim<usize> {
    let steps = pacsr_shape()
        .into_iter()
        .map(|(f, d)| (f as usize, d))
        .collect();
    TanAnim::new((0..frame_count).collect(), steps).expect("非空时间轴应当能建播放器")
}

/// **900 ms 走完一次 1→8→1 的完整往复**：逐 50 ms 喂，逐帧断言。
///
/// 期望序列（共 18 个采样点 = 900 ms / 50 ms）：
/// `0,0,0,` 然后 `1..8` 再 `7..1`。
///
/// 头三次是首帧前等待（150 ms）：`remaining` 从 150 减到 0 时**还不换帧**
/// （原版 `jns` 是「非负就跳走」，严格负数才换），所以 150 ms 这一段
/// 在 50 ms 的采样粒度上正好占 3 个点、第 4 个点（200 ms）才换到帧 1。
#[test]
fn ninety_degrees_of_blink_runs_one_full_ping_pong() {
    let mut anim = shaped_anim(10);
    assert_eq!(anim.current_frame_index(), Some(0), "起手停在条目 0");

    let mut seen = Vec::new();
    for _ in 0..18 {
        anim.advance(50);
        seen.push(anim.current_frame_index().expect("时间轴不该失效"));
    }

    assert_eq!(
        seen,
        vec![0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1],
        "900 ms 内必须走完 1..8..1 的往复"
    );
    // 循环是闭合的：再喂一拍就回到条目 0（首帧前等待）
    anim.advance(50);
    assert_eq!(anim.current_frame_index(), Some(0), "循环应当回到开头");
}

/// `dt_ms == 0` 不换帧（静止保护）。
#[test]
fn zero_delta_never_switches_frames() {
    let mut anim = shaped_anim(10);
    for _ in 0..100 {
        anim.advance(0);
    }
    assert_eq!(anim.current_frame_index(), Some(0));
    assert_eq!(anim.step_idx(), 0);
    assert_eq!(anim.remaining_ms(), 150, "零时间流逝不该消耗倒计时");
}

/// 掉帧：一次喂 900 ms **只换一格**（原版一次判断、负数夹 0，不追赶）。
///
/// 旧实现是 while 追赶版（900 ms 直接落到条目 15），与 `sub_6209A290`
/// 的单次判断不符；`docs/290` 移植核对时按 feat 分支的语义修正。
#[test]
fn a_long_delta_advances_only_one_step_and_clamps_to_zero() {
    let mut anim = shaped_anim(10);
    anim.advance(900);
    // remaining 150-900=-750 <0 ⇒ 只进到条目 1；-750+50 仍负 ⇒ 夹 0
    assert_eq!(anim.current_frame_index(), Some(1));
    assert_eq!(anim.step_idx(), 1);
    assert_eq!(anim.remaining_ms(), 0);
    // 下一次推进从 0 继续：减成负数再进一格
    anim.advance(1);
    assert_eq!(anim.step_idx(), 2);
    assert_eq!(anim.remaining_ms(), 49);
}

/// flags bit19 = 1：播完停在末格，不回卷（`docs/57` §3.3）。
#[test]
fn stop_at_end_bit19_parks_on_the_last_step() {
    let steps = vec![(0usize, 10u32), (1usize, 10u32), (2usize, 10u32)];
    let mut anim =
        TanAnim::with_flags(vec![0usize, 1, 2], steps, 0x8_0000).expect("应当能建播放器");
    anim.advance(11);
    assert_eq!(anim.step_idx(), 1);
    anim.advance(11);
    assert_eq!(anim.step_idx(), 2);
    assert!(!anim.finished());
    anim.advance(11);
    assert!(anim.finished(), "越过末格应停播");
    assert_eq!(anim.step_idx(), 2, "停在末格，不回卷");
    assert_eq!(anim.current_frame_index(), Some(2));
    anim.advance(1000);
    assert_eq!(anim.step_idx(), 2, "停播后不再推进");
}

/// 单帧 + bit19：必须能走到 finished（GPT 审计 2026-12-29）。
#[test]
fn single_frame_stop_at_end_finishes() {
    let mut anim =
        TanAnim::with_flags(vec![7usize], vec![(0usize, 50u32)], 0x8_0000).expect("播放器");
    anim.advance(51);
    assert!(anim.finished());
    assert_eq!(anim.current_frame_index(), Some(0));
}

/// 时长为 0 的条目：单步推进 + 夹 0，不会死循环、不会一次跳多格。
#[test]
fn zero_duration_step_does_not_hang() {
    let steps = vec![(0usize, 0u32), (1usize, 0u32), (2usize, 50u32)];
    let mut anim = TanAnim::new(vec![0usize, 1, 2], steps).expect("应当能建播放器");
    anim.advance(5);
    assert_eq!(anim.step_idx(), 1, "每次调用最多换一格");
    assert_eq!(anim.remaining_ms(), 0);
    assert!(anim.current_frame_index().is_some());
}

/// 单帧动画不推进：`frames.len() <= 1` 直接返回（迁移前后必须一致）。
#[test]
fn single_frame_anim_never_advances() {
    let steps = vec![(0usize, 50u32), (0usize, 50u32)];
    let mut anim = TanAnim::new(vec![7usize], steps).expect("应当能建播放器");
    anim.advance(1000);
    assert_eq!(anim.step_idx(), 0);
    assert_eq!(anim.current_frame_index(), Some(0));
}

/// 空帧表 / 空时间轴建不出播放器。
#[test]
fn empty_inputs_give_no_player() {
    assert!(TanAnim::<usize>::new(Vec::new(), vec![(0, 50)]).is_none());
    assert!(TanAnim::<usize>::new(vec![0], Vec::new()).is_none());
}
