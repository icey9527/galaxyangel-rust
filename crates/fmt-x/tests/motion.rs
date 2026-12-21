//! 真实 CEffect motion 关键帧（docs/223）：8 个 `*_motion_0.x` 的真实结构/数值/采样 + 合成边界。
//! 真实数据只读 `D:\ga\Dat` 的 IPF 容器（与 `real_data.rs` 同一约定，无数据时整组跳过）。

use fmt_hub::{data_dir, HubArchive};
use fmt_x::{
    extract_motion_keys, load_static_x, load_static_x_animated, parse_motion_x, parse_xof,
    sample_quat, sample_vec3, MotionAnimation, MotionFile, QuatKey, Vec3Key, XFile, XNode, XValue,
};

struct Dat {
    archives: Vec<HubArchive>,
}

impl Dat {
    fn open() -> Option<Self> {
        let dir = data_dir();
        if !dir.join("gadat000.pak").is_file() {
            return None;
        }
        let mut archives = Vec::new();
        for id in 0..=42u32 {
            if let Ok(a) = HubArchive::open_lazy(&dir, id) {
                archives.push(a);
            }
        }
        if archives.is_empty() {
            return None;
        }
        Some(Self { archives })
    }

    fn must(&self, name: &str) -> Vec<u8> {
        let hash = fmt_tbl::iidx_hash(&name.to_ascii_lowercase());
        for a in &self.archives {
            if let Some(e) = a.find_by_hash(hash) {
                if let Ok(bytes) = a.read_all(e) {
                    return bytes;
                }
            }
        }
        panic!("真实容器里读不到 {name}");
    }
}

const MOTION_FILES: [&str; 8] = [
    "oe130A01_motion_0.x",
    "oe130A02_motion_0.x",
    "oe521A01_motion_0.x",
    "oe521A02_motion_0.x",
    "oe521A03_motion_0.x",
    "oe521A04_motion_0.x",
    "oe521A05_motion_0.x",
    "oe521A06_motion_0.x",
];

fn approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn assert_vec3(got: [f32; 3], want: [f32; 3], eps: f32, what: &str) {
    for i in 0..3 {
        assert!(
            approx(got[i], want[i], eps),
            "{what}[{i}]: got {} want {} ({got:?} vs {want:?})",
            got[i],
            want[i]
        );
    }
}

fn assert_quat(got: [f32; 4], want: [f32; 4], eps: f32, what: &str) {
    // q 与 -q 等价
    let same = (0..4).all(|i| approx(got[i], want[i], eps));
    let neg = (0..4).all(|i| approx(got[i], -want[i], eps));
    assert!(same || neg, "{what}: got {got:?} want {want:?}");
}

#[test]
fn real_eight_motion_files_parse_with_exact_structure_and_key_counts() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    for name in MOTION_FILES {
        let bytes = dat.must(name);
        let m = parse_motion_x(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(m.sets.len(), 1, "{name} 应恰有 1 个 AnimationSet");
        let set = &m.sets[0];
        let stem = name.trim_end_matches("_motion_0.x");
        assert_eq!(set.name, stem, "{name} 的 AnimationSet 名 = 资源名");
        let _ = m.first_set().expect("first_set");
        // 真实 structure：1 个 AnimationSet；A01-A03 内含 3 个 Animation（不是 3 个 Set），其余 1 个。
        let (frame_names, n_keys, last_time): (&[&str], usize, f32) = match stem {
            "oe130A01" => (&["oe130U"], 31, 0.5),
            "oe130A02" => (&["oe131U"], 31, 0.5),
            "oe521A01" => (&["oe521U_00_1", "oe521U_00_2", "oe521U_00_3"], 9, 0.266),
            "oe521A02" => (&["oe521U_00_4", "oe521U_00_5", "oe521U_00_6"], 9, 0.266),
            "oe521A03" => (&["oe521U_00_7", "oe521U_00_8", "oe521U_00_9"], 9, 0.266),
            "oe521A04" => (&["oe521U_21_1"], 19, 0.6),
            "oe521A05" => (&["oe521U_21_2"], 19, 0.6),
            "oe521A06" => (&["oe521U_21_3"], 19, 0.6),
            other => panic!("unexpected {other}"),
        };
        assert_eq!(set.animations.len(), frame_names.len(), "{name}: Animation 数");
        assert!(approx(set.duration(), last_time, 1e-6), "{name}: duration {}", set.duration());
        for (ai, anim) in set.animations.iter().enumerate() {
            assert_eq!(anim.target_frame, frame_names[ai], "{name}: Ref 目标 Frame 名");
            assert!(anim.open_closed, "{name}: AnimationOptions[0]==1（open closed / 非循环）");
            assert_eq!(anim.rotation.len(), n_keys, "{name}/{} rotation key 数", anim.target_frame);
            assert_eq!(anim.scale.len(), n_keys, "{name}/{} scale key 数", anim.target_frame);
            assert_eq!(
                anim.translation.len(),
                n_keys,
                "{name}/{} translation key 数",
                anim.target_frame
            );
            // 时间：首帧 t=0（隐式），之后严格升序；末帧 = duration。
            assert_eq!(anim.rotation[0].time, 0.0);
            assert_eq!(anim.scale[0].time, 0.0);
            assert_eq!(anim.translation[0].time, 0.0);
            for w in anim.rotation.windows(2) {
                assert!(w[1].time > w[0].time, "{name}: rotation 时间须严格升序");
            }
            for w in anim.scale.windows(2) {
                assert!(w[1].time > w[0].time, "{name}: scale 时间须严格升序");
            }
            assert_eq!(anim.rotation.last().unwrap().time, last_time, "{name}: rotation 末帧时间");
            assert_eq!(anim.scale.last().unwrap().time, last_time, "{name}: scale 末帧时间");
            assert_eq!(anim.translation.last().unwrap().time, last_time, "{name}: trans 末帧时间");
            assert!(approx(anim.duration(), last_time, 1e-6));
            // 真实 key 时间序列（毫秒 → 秒）。
            let want_ms: &[u32] = if n_keys == 31 {
                &[
                    0, 16, 32, 50, 65, 83, 100, 116, 133, 150, 166, 183, 200, 216, 233, 250, 266,
                    283, 300, 316, 333, 350, 366, 383, 400, 416, 433, 450, 466, 483, 500,
                ]
            } else if n_keys == 9 {
                &[0, 32, 65, 100, 133, 166, 200, 233, 266]
            } else {
                &[0, 32, 65, 100, 133, 166, 200, 233, 266, 300, 333, 366, 400, 433, 466, 500, 533, 566, 600]
            };
            for (i, ms) in want_ms.iter().enumerate() {
                let want = *ms as f32 / 1000.0;
                assert!(approx(anim.scale[i].time, want, 1e-7), "{name}: scale time[{i}]");
                assert!(approx(anim.rotation[i].time, want, 1e-7), "{name}: rot time[{i}]");
                assert!(approx(anim.translation[i].time, want, 1e-7), "{name}: trans time[{i}]");
            }
        }
    }
}

#[test]
fn real_beam_motion_scale_rotation_and_translation_values() {
    let Some(dat) = Dat::open() else {
        return;
    };
    // ---- oe130A01（星芒）：scale 0 → 1.8 单调缓动；quat 从单位四元数转到斜置；translation 恒 0。
    let a01 = parse_motion_x(&dat.must("oe130A01_motion_0.x")).expect("oe130A01 motion");
    let anim = &a01.sets[0].animations[0];
    assert_vec3(anim.scale[0].value, [0.0, 0.0, 0.0], 1e-7, "oe130A01 scale t=0");
    assert_vec3(anim.scale[1].value, [0.193, 0.193, 0.193], 1e-3, "oe130A01 scale t=0.016");
    assert_vec3(anim.scale[15].value, [1.5, 1.5, 1.5], 1e-7, "oe130A01 scale t=0.25");
    assert_vec3(anim.scale[30].value, [1.8, 1.8, 1.8], 1e-5, "oe130A01 scale t=0.5");
    assert_quat(anim.rotation[0].quat, [1.0, 0.0, 0.0, 0.0], 1e-7, "oe130A01 rot t=0");
    assert_quat(
        anim.rotation[30].quat,
        [0.1125, 0.0, -0.7071, 0.6981],
        2e-3,
        "oe130A01 rot t=0.5",
    );
    assert_vec3(anim.translation[0].value, [0.0; 3], 1e-9, "oe130A01 trans t=0");
    assert_vec3(anim.translation[30].value, [0.0; 3], 1e-9, "oe130A01 trans t=0.5");
    // 采样：t=0 → 零缩放（不可见）；t=0.016 → 0.193；末帧后夹 1.8。
    let s0 = anim.sample(0.0);
    assert_vec3(s0.scale, [0.0; 3], 1e-7, "sample oe130A01 t=0 scale");
    assert_vec3(anim.sample(0.016).scale, [0.193; 3], 1e-3, "sample t=0.016");
    assert_vec3(anim.sample(5.0).scale, [1.8; 3], 1e-5, "末帧后夹末帧");
    assert_quat(anim.sample(-1.0).rotation, [1.0, 0.0, 0.0, 0.0], 1e-7, "负 t 回首值");

    // ---- oe130A02（束身）：scale x 0→3.0、y/z 0→1.5；quat 恒 (0.7071,0,0.7071,0)；trans 恒 (-0.01,0,0)。
    let a02 = parse_motion_x(&dat.must("oe130A02_motion_0.x")).expect("oe130A02 motion");
    let anim = &a02.sets[0].animations[0];
    assert_eq!(anim.target_frame, "oe131U");
    assert_vec3(anim.scale[0].value, [0.0; 3], 1e-7, "oe130A02 scale t=0");
    assert_vec3(anim.scale[8].value, [1.663, 0.864, 0.864], 2e-3, "oe130A02 scale t=0.133");
    assert_vec3(anim.scale[10].value, [2.0, 1.0, 1.0], 1e-6, "oe130A02 scale t=0.166");
    assert_vec3(anim.scale[30].value, [3.0, 1.5, 1.5], 1e-6, "oe130A02 scale t=0.5");
    for k in &anim.rotation {
        assert_quat(k.quat, [0.70710677, 0.0, 0.70710677, 0.0], 1e-5, "oe130A02 rot 恒定");
    }
    assert_vec3(anim.translation[0].value, [-0.01, 0.0, 0.0], 1e-7, "oe130A02 trans t=0");
    assert_vec3(anim.translation[30].value, [-0.01, 0.0, 0.0], 1e-7, "oe130A02 trans t=0.5");
    assert_vec3(anim.sample(0.166).scale, [2.0, 1.0, 1.0], 1e-5, "sample oe130A02 t=0.166");
    assert_vec3(anim.sample(9.0).scale, [3.0, 1.5, 1.5], 1e-6, "oe130A02 末帧后夹末帧");
    let _ = anim.peak_scale();
    let _ = a01.sets[0].peak_scale();
}

#[test]
fn real_hit_motions_have_three_animations_and_real_scale_curves() {
    let Some(dat) = Dat::open() else {
        return;
    };
    // A01-A03：1 个 AnimSet 含 3 个 Animation（同一时钟）；每个动画 9 keys，scale 1→2(t=0.032)→1(末)。
    for (name, frames) in [
        ("oe521A01_motion_0.x", ["oe521U_00_1", "oe521U_00_2", "oe521U_00_3"]),
        ("oe521A02_motion_0.x", ["oe521U_00_4", "oe521U_00_5", "oe521U_00_6"]),
        ("oe521A03_motion_0.x", ["oe521U_00_7", "oe521U_00_8", "oe521U_00_9"]),
    ] {
        let m = parse_motion_x(&dat.must(name)).expect(name);
        let set = &m.sets[0];
        assert_eq!(set.animations.len(), 3, "{name}: 1 AnimSet / 3 Animation");
        for (i, anim) in set.animations.iter().enumerate() {
            assert_eq!(anim.target_frame, frames[i]);
            assert_eq!(anim.scale.len(), 9);
            assert_vec3(anim.scale[0].value, [1.0, 1.0, 1.0], 1e-7, &format!("{name}[{i}] scale t=0"));
            assert_vec3(anim.scale[1].value, [2.0, 2.0, 2.0], 1e-7, &format!("{name}[{i}] scale t=32ms"));
            assert_vec3(anim.scale[4].value, [1.571, 1.571, 1.571], 2e-3, &format!("{name}[{i}] scale t=133ms"));
            assert_vec3(anim.scale[8].value, [1.0, 1.0, 1.0], 1e-6, &format!("{name}[{i}] scale 末帧"));
            assert_vec3(anim.sample(0.032).scale, [2.0; 3], 1e-6, "采样 t=0.032 = 峰值 2.0");
            assert_vec3(anim.sample(0.266).scale, [1.0; 3], 1e-6, "采样 t=0.266 = 1.0");
            assert_vec3(anim.sample(9.0).scale, [1.0; 3], 1e-6, "t_local>0.266 夹末帧");
            // 三条轨道都有（rotation 4 分量 / translation 3 分量），translation 首末不同。
            assert_eq!(anim.rotation.len(), 9);
            assert_eq!(anim.translation.len(), 9);
            assert_ne!(
                anim.translation[0].value, anim.translation[8].value,
                "{name}[{i}] translation 有位移"
            );
        }
        assert!(approx(set.duration(), 0.266, 1e-6));
        assert_eq!(set.peak_scale(), [2.0, 2.0, 2.0]);
    }
    // A02 第 1 帧（oe521U_00_4）translation：首 = [4.376,0,0]，末 = [0,0,0]（motion 摘要）。
    let a02 = parse_motion_x(&dat.must("oe521A02_motion_0.x")).expect("A02");
    let a02_set = &a02.sets[0];
    assert_eq!(a02_set.animations[0].target_frame, "oe521U_00_4");
    let t = &a02_set.animations[0].translation;
    assert_vec3(t[0].value, [4.376, 0.0, 0.0], 1e-3, "A02 frame1 trans 首");
    assert_vec3(t[8].value, [0.0, 0.0, 0.0], 1e-3, "A02 frame1 trans 末");
    // A02 第 3 帧（oe521U_00_6）translation：44.18 → 40.567（摘要首末）。
    let t3 = &a02_set.animations[2].translation;
    assert_vec3(t3[0].value, [44.18, 0.0, 0.0], 1e-3, "A02 frame3 trans 首");
    assert_vec3(t3[8].value, [40.567, 0.0, 0.0], 1e-3, "A02 frame3 trans 末");
    // A01 第 2 帧（oe521U_00_2）translation：-41.251 → -38.512（摘要首末）。
    let a01 = parse_motion_x(&dat.must("oe521A01_motion_0.x")).expect("A01");
    let ta1 = &a01.sets[0].animations[1].translation;
    assert_vec3(ta1[0].value, [-41.251, 0.0, 0.0], 1e-3, "A01 frame2 trans 首");
    assert_vec3(ta1[8].value, [-38.512, 0.0, 0.0], 1e-3, "A01 frame2 trans 末");
    // A01 第 1 帧 translation：[-11.696,-7.116,-0.268] → [0, 2.076, 0.078]。
    let ta0 = &a01.sets[0].animations[0].translation;
    assert_vec3(ta0[0].value, [-11.696, -7.116, -0.268], 1e-3, "A01 frame1 trans 首");
    assert_vec3(ta0[8].value, [0.0, 2.076, 0.078], 1e-3, "A01 frame1 trans 末");
    // A03 第 2 帧 translation：2.185 → 2.031。
    let a03 = parse_motion_x(&dat.must("oe521A03_motion_0.x")).expect("A03");
    let t = &a03.sets[0].animations[1].translation;
    assert_vec3(t[0].value, [2.185, 0.0, 0.0], 1e-3, "A03 frame2 trans 首");
    assert_vec3(t[8].value, [2.031, 0.0, 0.0], 1e-3, "A03 frame2 trans 末");

    // A04-A06：各 1 个 Animation / 19 keys / 0..0.6s；scale 递增（A04: 3.815→8.038；A05/A06: 1.704→8.038）。
    for (name, frame, s0, s_end) in [
        ("oe521A04_motion_0.x", "oe521U_21_1", [3.8151, 3.8151, 1.0], [8.0377, 8.0377, 1.0]),
        ("oe521A05_motion_0.x", "oe521U_21_2", [1.7038, 1.7038, 1.0], [8.0377, 8.0377, 1.0]),
        ("oe521A06_motion_0.x", "oe521U_21_3", [1.7038, 1.7038, 1.0], [8.0377, 8.0377, 1.0]),
    ] {
        let m = parse_motion_x(&dat.must(name)).expect(name);
        let set = &m.sets[0];
        assert_eq!(set.animations.len(), 1, "{name}: 1 AnimSet / 1 Animation");
        let anim: &MotionAnimation = &set.animations[0];
        assert_eq!(anim.target_frame, frame);
        assert_eq!(anim.scale.len(), 19);
        assert_vec3(anim.scale[0].value, s0, 2e-3, &format!("{name} scale 首帧"));
        assert_vec3(anim.scale[18].value, s_end, 2e-3, &format!("{name} scale 末帧"));
        assert_vec3(anim.sample(0.6).scale, s_end, 2e-3, &format!("{name} sample 0.6"));
        assert_vec3(anim.sample(60.0).scale, s_end, 2e-3, &format!("{name} 超末帧夹末帧"));
        assert!(approx(set.duration(), 0.6, 1e-6), "{name} duration");
        assert!(set.peak_scale()[0] > 8.0 && set.peak_scale()[2] == 1.0, "{name} peak scale");
        // 每帧都不同（真实 motion 而不是静态重复）。
        assert_ne!(anim.scale[0].value, anim.scale[5].value);
        assert_ne!(anim.translation[0].value, anim.translation[18].value);
        assert_ne!(anim.rotation[0].quat, anim.rotation[18].quat);
    }
}

#[test]
fn real_motion_t0_matches_static_frame_transform_matrices() {
    // 关键帧是 Frame 的绝对局部变换：sample(t=0).local_matrix() 必须等于静态 .x 的
    // FrameTransformMatrix（行主序），lm * p_local == p_static_baked（逐顶点）。
    let Some(dat) = Dat::open() else {
        return;
    };
    for (stem, frames) in [
        ("oe521A01", vec!["oe521U_00_1", "oe521U_00_2", "oe521U_00_3"]),
        ("oe521A02", vec!["oe521U_00_4", "oe521U_00_5", "oe521U_00_6"]),
        ("oe521A03", vec!["oe521U_00_7", "oe521U_00_8", "oe521U_00_9"]),
        ("oe521A04", vec!["oe521U_21_1"]),
        ("oe521A05", vec!["oe521U_21_2"]),
        ("oe521A06", vec!["oe521U_21_3"]),
    ] {
        let motion = parse_motion_x(&dat.must(&format!("{stem}_motion_0.x"))).expect("motion");
        let set = &motion.sets[0];
        let baked = load_static_x(&dat.must(&format!("{stem}_0.x"))).expect("static x");
        let animated = load_static_x_animated(&dat.must(&format!("{stem}_0.x"))).expect("animated x");
        assert_eq!(baked.parts.len(), animated.mesh.parts.len(), "{stem}: part 数一致");
        assert_eq!(animated.part_frames, frames, "{stem}: part→Frame 名 = motion Ref 顺序");
        for (pi, (bp, ap)) in baked.parts.iter().zip(animated.mesh.parts.iter()).enumerate() {
            assert_eq!(bp.positions.len(), ap.positions.len());
            assert_eq!(bp.indices, ap.indices);
            let anim = set
                .animation_for_frame(&animated.part_frames[pi])
                .unwrap_or_else(|| panic!("{stem}: part {pi} 的 Frame 没有 Animation"));
            let m = anim.sample(0.0).local_matrix();
            for (vi, (bpv, apv)) in bp.positions.iter().zip(ap.positions.iter()).enumerate() {
                let q = [
                    apv[0] * m[0][0] + apv[1] * m[1][0] + apv[2] * m[2][0] + m[3][0],
                    apv[0] * m[0][1] + apv[1] * m[1][1] + apv[2] * m[2][1] + m[3][1],
                    apv[0] * m[0][2] + apv[1] * m[1][2] + apv[2] * m[2][2] + m[3][2],
                ];
                assert_vec3(q, *bpv, 2e-2, &format!("{stem} part{pi} v{vi}: motion(t=0) vs 静态烘焙"));
            }
            // 局部几何顶点幅值 = ±160（所有命中段都是 ±160 的贴图 quad）。
            let local_max = ap.positions.iter().flat_map(|p| p.iter()).fold(0.0f32, |a, x| a.max(x.abs()));
            assert!((local_max - 160.0).abs() < 1e-3, "{stem}: 局部 quad 半宽 {local_max}");
        }
    }
    // 星芒/束身静态矩阵是零占位：local 几何保留 ±10.5 / ±12（不被零矩阵压扁），t=0 缩放为 0。
    let star = load_static_x_animated(&dat.must("oe130A01_0.x")).expect("oe130A01 animated");
    assert_eq!(star.part_frames, vec!["oe130U".to_string()]);
    let smax = star.mesh.parts[0].positions.iter().flat_map(|p| p.iter()).fold(0.0f32, |a, x| a.max(x.abs()));
    assert!((smax - 10.5).abs() < 1e-3, "oe130A01 local ±10.5, got {smax}");
    let m01 = parse_motion_x(&dat.must("oe130A01_motion_0.x")).expect("oe130A01 motion");
    assert_eq!(m01.sets[0].animations[0].sample(0.0).scale, [0.0, 0.0, 0.0]);
    let body = load_static_x_animated(&dat.must("oe130A02_0.x")).expect("oe130A02 animated");
    assert_eq!(body.part_frames, vec!["oe131U".to_string()]);
    let bmax = body.mesh.parts[0].positions.iter().flat_map(|p| p.iter()).fold(0.0f32, |a, x| a.max(x.abs()));
    assert!((bmax - 12.0).abs() < 1e-3, "oe130A02 local ±12, got {bmax}");
    let m02 = parse_motion_x(&dat.must("oe130A02_motion_0.x")).expect("oe130A02 motion");
    assert_eq!(m02.sets[0].animations[0].sample(0.0).scale, [0.0, 0.0, 0.0]);
}

// ---------------------------------------------------------------------------
// 合成边界（不依赖真实数据）
// ---------------------------------------------------------------------------

fn v3(times: &[f32], vals: &[[f32; 3]]) -> Vec<Vec3Key> {
    times
        .iter()
        .zip(vals.iter())
        .map(|(t, v)| Vec3Key { time: *t, value: *v })
        .collect()
}

#[test]
fn synthetic_sampling_handles_before_between_after_nan_and_infinity() {
    let keys = v3(&[0.0, 0.1, 0.2], &[[1.0, 2.0, 3.0], [3.0, 4.0, 5.0], [7.0, 10.0, -1.0]]);
    // t<=首帧：负值 / 零 / -∞ 都返回首值。
    assert_eq!(sample_vec3(&keys, -5.0), Some([1.0, 2.0, 3.0]));
    assert_eq!(sample_vec3(&keys, -0.0001), Some([1.0, 2.0, 3.0]));
    assert_eq!(sample_vec3(&keys, 0.0), Some([1.0, 2.0, 3.0]));
    assert_eq!(sample_vec3(&keys, f32::NEG_INFINITY), Some([1.0, 2.0, 3.0]));
    // NaN：安全回退首值（不 panic、不产生 NaN 输出）。
    let nan_out = sample_vec3(&keys, f32::NAN).expect("NaN 也应给出安全值");
    assert_eq!(nan_out, [1.0, 2.0, 3.0]);
    // 区间线性插值（中点 / 四分之一）。
    assert_eq!(sample_vec3(&keys, 0.05), Some([2.0, 3.0, 4.0]));
    assert_eq!(sample_vec3(&keys, 0.1), Some([3.0, 4.0, 5.0]));
    let q = sample_vec3(&keys, 0.125).unwrap();
    assert!((q[0] - 4.0).abs() < 1e-6 && (q[1] - 5.5).abs() < 1e-6 && (q[2] - 3.5).abs() < 1e-6);
    // 末帧与之后（含 +∞ / 极大）聚类末帧，不循环、不外推。
    assert_eq!(sample_vec3(&keys, 0.2), Some([7.0, 10.0, -1.0]));
    assert_eq!(sample_vec3(&keys, 0.25), Some([7.0, 10.0, -1.0]));
    assert_eq!(sample_vec3(&keys, 1e9), Some([7.0, 10.0, -1.0]));
    assert_eq!(sample_vec3(&keys, f32::INFINITY), Some([7.0, 10.0, -1.0]));
    // 空轨道 / 单键。
    assert_eq!(sample_vec3(&[], 0.1), None);
    let one = v3(&[0.5], &[[4.0, 5.0, 6.0]]);
    assert_eq!(sample_vec3(&one, -1.0), Some([4.0, 5.0, 6.0]));
    assert_eq!(sample_vec3(&one, 0.5), Some([4.0, 5.0, 6.0]));
    assert_eq!(sample_vec3(&one, 9.0), Some([4.0, 5.0, 6.0]));
}

#[test]
fn synthetic_quaternion_nlerp_is_shortest_arc_normalized_and_clamped() {
    let qk = |t: f32, q: [f32; 4]| QuatKey { time: t, quat: q };
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let keys = vec![qk(0.0, [1.0, 0.0, 0.0, 0.0]), qk(1.0, [half, 0.0, 0.0, half])];
    // 负 t / NaN → 首值。
    assert_eq!(sample_quat(&keys, -1.0), Some([1.0, 0.0, 0.0, 0.0]));
    assert_eq!(sample_quat(&keys, f32::NAN), Some([1.0, 0.0, 0.0, 0.0]));
    // 中点 nlerp：两单位四元数等权平均再归一化 = (0.92388, 0, 0, 0.38268)。
    let mid = sample_quat(&keys, 0.5).unwrap();
    assert!((mid[0] - 0.9238795).abs() < 1e-4, "w={}", mid[0]);
    assert!((mid[3] - 0.38268343).abs() < 1e-4, "z={}", mid[3]);
    assert!((mid[0] * mid[0] + mid[3] * mid[3] - 1.0).abs() < 1e-5, "归一化");
    assert!(mid[1].abs() < 1e-7 && mid[2].abs() < 1e-7);
    // 末帧 / 超末帧 → 末值，不循环。
    assert_eq!(sample_quat(&keys, 1.0), Some([half, 0.0, 0.0, half]));
    assert_eq!(sample_quat(&keys, 99.0), Some([half, 0.0, 0.0, half]));
    assert_eq!(sample_quat(&keys, f32::INFINITY), Some([half, 0.0, 0.0, half]));
    // 短弧：后键取负 → dot<0 → 翻转后插值，结果与未翻转相同（q 与 -q 同旋转）。
    let neg = vec![qk(0.0, [1.0, 0.0, 0.0, 0.0]), qk(1.0, [-half, 0.0, 0.0, -half])];
    let mid_neg = sample_quat(&neg, 0.5).unwrap();
    assert!((mid_neg[0] - mid[0]).abs() < 1e-5 && (mid_neg[3] - mid[3]).abs() < 1e-5);
    // 空轨道 → None；单键任意 t → 该键。
    assert_eq!(sample_quat(&[], 0.5), None);
    let one = vec![qk(0.3, [0.0, 1.0, 0.0, 0.0])];
    assert_eq!(sample_quat(&one, -2.0), Some([0.0, 1.0, 0.0, 0.0]));
    assert_eq!(sample_quat(&one, 2.0), Some([0.0, 1.0, 0.0, 0.0]));
}

#[test]
fn synthetic_motion_animation_sample_and_local_matrix_layout() {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let anim = MotionAnimation {
        target_frame: "f".into(),
        rotation: vec![
            QuatKey { time: 0.0, quat: [1.0, 0.0, 0.0, 0.0] },
            // 绕 Z 的 +90°（w=z=√½）。
            QuatKey { time: 1.0, quat: [half, 0.0, 0.0, half] },
        ],
        scale: v3(&[0.0, 1.0], &[[1.0, 1.0, 1.0], [2.0, 3.0, 0.5]]),
        translation: v3(&[0.0, 1.0], &[[0.0, 0.0, 0.0], [10.0, 20.0, 30.0]]),
        open_closed: true,
    };
    assert!((anim.duration() - 1.0).abs() < 1e-7);
    assert_eq!(anim.peak_scale(), [2.0, 3.0, 1.0]);
    // 默认值回退：空轨道的 sample → 单位姿势。
    let empty = MotionAnimation::default();
    assert_eq!(empty.sample(3.0), fmt_x::MotionSample::IDENTITY);
    assert_eq!(empty.duration(), 0.0);
    assert_eq!(empty.peak_scale(), [1.0, 1.0, 1.0]);
    // t<=0 → 首值：单位矩阵。
    let m0 = anim.sample(0.0).local_matrix();
    assert_eq!(
        m0,
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0]
        ],
        "t=0 单位姿势"
    );
    // t=1（90° Z 旋转 + scale[2,3,0.5] + translation[10,20,30]）：
    // R = [[0,-1,0],[1,0,0],[0,0,1]]；scale 乘在 R 的“行”上 → row0=[0,-2,0]，row1=[3,0,0]，row2=[0,0,0.5]。
    let m1 = anim.sample(1.0).local_matrix();
    let want = [
        [0.0, -2.0, 0.0, 0.0],
        [3.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 0.5, 0.0],
        [10.0, 20.0, 30.0, 1.0],
    ];
    for r in 0..4 {
        for c in 0..4 {
            assert!(
                (m1[r][c] - want[r][c]).abs() < 1e-6,
                "m1[{r}][{c}]={} want {}",
                m1[r][c],
                want[r][c]
            );
        }
    }
    // 点变换（行向量）：p=(1,0,0)：scale→(2,0,0)；R→(0,-2,0)；平移→(10,18,30)。
    let p = [1.0f32, 0.0, 0.0];
    let q = [
        p[0] * m1[0][0] + p[1] * m1[1][0] + p[2] * m1[2][0] + m1[3][0],
        p[0] * m1[0][1] + p[1] * m1[1][1] + p[2] * m1[2][1] + m1[3][1],
        p[0] * m1[0][2] + p[1] * m1[1][2] + p[2] * m1[2][2] + m1[3][2],
    ];
    assert_vec3(q, [10.0, 18.0, 30.0], 1e-5, "local_matrix 点变换");
    // t=0.5：scale 中点 [1.5,2,0.75]，translation 中点 [5,10,15]；矩阵是旋转*缩放混合后的有限值。
    let half_s = anim.sample(0.5);
    assert_vec3(half_s.scale, [1.5, 2.0, 0.75], 1e-6, "scale 中点");
    assert_vec3(half_s.translation, [5.0, 10.0, 15.0], 1e-5, "trans 中点");
    let mh = half_s.local_matrix();
    assert!(mh.iter().flatten().all(|x| x.is_finite()));
    // NaN / 超末帧安全。
    let mn = anim.sample(f32::NAN);
    assert_eq!(mn.scale, [1.0, 1.0, 1.0], "NaN → 首帧 scale");
    assert_eq!(mn.translation, [0.0, 0.0, 0.0], "NaN → 首帧 translation");
    let me = anim.sample(1e6);
    assert_eq!(me.scale, [2.0, 3.0, 0.5], "超末帧夹末帧");
    assert_eq!(me.translation, [10.0, 20.0, 30.0]);
    // 非有限 scale 在 local_matrix 里回退 1（不扩散 NaN）。
    let bad = MotionAnimation {
        scale: v3(&[0.0], &[[f32::NAN, f32::INFINITY, 2.0]]),
        ..MotionAnimation::default()
    };
    let mb = bad.sample(0.0).local_matrix();
    assert_eq!([mb[0][0], mb[1][1], mb[2][2]], [1.0, 1.0, 2.0]);
    assert!(mb.iter().flatten().all(|x| x.is_finite()));
}

// ---- 解析拒绝路径（合成为主，不依赖真实数据） ----

fn key_node(header: [u32; 4], first: Vec<f32>, rest: Vec<(u32, u32, Vec<f32>)>) -> XNode {
    let mut values = vec![XValue::IntList(header.to_vec()), XValue::FloatList(first)];
    for (t, n, vals) in rest {
        values.push(XValue::IntList(vec![t, n]));
        values.push(XValue::FloatList(vals));
    }
    XNode {
        kind: "AnimationKey".into(),
        name: None,
        values,
        children: Vec::new(),
    }
}

fn anim_set_node(children: Vec<XNode>) -> XFile {
    let anim = XNode {
        kind: "Animation".into(),
        name: None,
        values: Vec::new(),
        children: {
            let mut c = vec![XNode {
                kind: "Ref".into(),
                name: Some("F1".into()),
                values: Vec::new(),
                children: Vec::new(),
            }];
            c.extend(children);
            c
        },
    };
    XFile {
        header: b"xof 0303bin 0032".to_vec(),
        nodes: vec![XNode {
            kind: "AnimationSet".into(),
            name: Some("S".into()),
            values: Vec::new(),
            children: vec![anim],
        }],
    }
}

#[test]
fn synthetic_parser_accepts_minimal_and_rejects_malformed_keys() {
    // 最小合法：只有 rotation 两帧。
    let ok = anim_set_node(vec![key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5])])]);
    let m: MotionFile = extract_motion_keys(&ok).expect("最小合法 motion");
    assert_eq!(m.sets[0].name, "S");
    assert_eq!(m.sets[0].animations[0].target_frame, "F1");
    let a = &m.sets[0].animations[0];
    assert_eq!(a.rotation.len(), 2);
    assert_eq!(a.rotation[1].time, 0.032);
    assert!(a.scale.is_empty() && a.translation.is_empty());
    assert!(!a.open_closed, "缺 AnimationOptions 默认非 open-closed");

    // 首条目不是 IntList。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[0] = XValue::FloatList(vec![1.0, 2.0, 3.0, 4.0]);
    assert!(extract_motion_keys(&bad).is_err(), "首项非 IntList 应拒绝");
    // 头部长度 ≠ 4。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[0] = XValue::IntList(vec![0, 2, 0]);
    assert!(extract_motion_keys(&bad).is_err(), "头长度≠4 应拒绝");
    // 未知 keyType。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[0] = XValue::IntList(vec![3, 2, 0, 4]);
    assert!(extract_motion_keys(&bad).is_err(), "keyType=3 应拒绝");
    // nValuesPerKey 与 keyType 不符（rotation 必须 4）。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[0] = XValue::IntList(vec![0, 2, 0, 3]);
    assert!(extract_motion_keys(&bad).is_err(), "rotation nVals=3 应拒绝");
    // zero flag=1 不支持。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[0] = XValue::IntList(vec![0, 2, 1, 4]);
    assert!(extract_motion_keys(&bad).is_err(), "zero flag=1 应拒绝");
    // 数据项数与 nKeys 不符（缺一帧 / 多一帧）。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 3, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "nKeys=3 但只有 2 帧数据应拒绝");
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5]), (64, 4, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "nKeys=2 但多出第 3 帧应拒绝");
    // 首帧 FloatList 长度不符。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "首帧长度 3≠4 应拒绝");
    // 后续帧 FloatList 长度不符。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "后续帧长度不符应拒绝");
    // 帧内 nValues 字段不符。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 3, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "帧内 nValues=3 应拒绝");
    // 时间不严格递增：第 2 帧 time=0（与隐式首帧 0 重复）。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(0, 4, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "time=0 重复应拒绝");
    // 时间非升序（3 帧：32 然后 16）。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node(
        [0, 3, 0, 4],
        vec![1.0, 0.0, 0.0, 0.0],
        vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5]), (16, 4, vec![0.5, 0.5, 0.5, 0.5])],
    );
    assert!(extract_motion_keys(&bad).is_err(), "时间下降应拒绝");
    // 重复时间。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node(
        [0, 3, 0, 4],
        vec![1.0, 0.0, 0.0, 0.0],
        vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5]), (32, 4, vec![0.5, 0.5, 0.5, 0.5])],
    );
    assert!(extract_motion_keys(&bad).is_err(), "时间重复应拒绝");
    // 非有限值（NaN/Inf）拒绝。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, f32::NAN, 0.0, 0.0], vec![(32, 4, vec![0.5, 0.5, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "NaN 关键帧应拒绝");
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1] = key_node([0, 2, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![(32, 4, vec![0.5, f32::INFINITY, 0.5, 0.5])]);
    assert!(extract_motion_keys(&bad).is_err(), "Inf 关键帧应拒绝");
    // 缺少 [time,nValues] IntList。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[2] = XValue::FloatList(vec![32.0]);
    assert!(extract_motion_keys(&bad).is_err(), "缺 time IntList 应拒绝");
    // 缺少 FloatList。
    let mut bad = ok.clone();
    bad.nodes[0].children[0].children[1].values[3] = XValue::IntList(vec![32, 4]);
    assert!(extract_motion_keys(&bad).is_err(), "缺 FloatList 应拒绝");
    // 重复 keyType / 类型倒序：在 rotation 后再来一个 rotation，或 translation 后 rotation。
    let mut dup = anim_set_node(vec![
        key_node([0, 1, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![]),
        key_node([0, 1, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![]),
    ]);
    assert!(extract_motion_keys(&dup).is_err(), "重复 keyType 应拒绝");
    dup.nodes[0].children[0].children[1] = key_node([2, 1, 0, 3], vec![0.0, 0.0, 0.0], vec![]);
    dup.nodes[0].children[0].children[2] = key_node([0, 1, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![]);
    assert!(extract_motion_keys(&dup).is_err(), "keyType 倒序应拒绝");
    // 缺 Ref 目标 Frame。
    let mut no_ref = ok.clone();
    no_ref.nodes[0].children[0].children.retain(|c| c.kind != "Ref");
    assert!(extract_motion_keys(&no_ref).is_err(), "缺 Ref 应拒绝");
    // 没有 AnimationKey。
    let mut no_key = ok.clone();
    no_key.nodes[0].children[0].children.retain(|c| c.kind != "AnimationKey");
    assert!(extract_motion_keys(&no_key).is_err(), "缺 AnimationKey 应拒绝");
    // 没有 AnimationSet（空树 / 普通节点）。
    let empty = XFile { header: Vec::new(), nodes: Vec::new() };
    assert!(extract_motion_keys(&empty).is_err(), "空树应拒绝");
    // AnimationOptions 解析：[1,0] → open_closed；[0,0] → false。
    let mut opt = anim_set_node(vec![key_node([0, 1, 0, 4], vec![1.0, 0.0, 0.0, 0.0], vec![])]);
    let opts = |v: u32| XNode {
        kind: "AnimationOptions".into(),
        name: None,
        values: vec![XValue::IntList(vec![v, 0])],
        children: Vec::new(),
    };
    opt.nodes[0].children[0].children.push(opts(1));
    assert!(extract_motion_keys(&opt).unwrap().sets[0].animations[0].open_closed);
    opt.nodes[0].children[0].children.pop();
    opt.nodes[0].children[0].children.push(opts(0));
    assert!(!extract_motion_keys(&opt).unwrap().sets[0].animations[0].open_closed);
    // 非 binary 垃圾字节 → 解析错误（不 panic）。
    assert!(parse_motion_x(b"not an x file").is_err());
    // 合法 xof 但没有 AnimationSet → 解析错误。
    let no_set = parse_xof(b"xof 0303txt 0032\nFrame Root {\n}\n").expect("文本 xof 解析");
    assert!(extract_motion_keys(&no_set).is_err(), "无 AnimationSet 应拒绝");
}

/// docs/224：击毁二次爆炸 `oe050A01/02` 是真实 motion 文件（另两个 A 变体结构同型）；
/// `oe050A03` 是粒子图集（`[Motion] Num=0`，无 `_motion_0.x`），不在这里伪造 motion。
#[test]
fn real_oe050_kill_a01_a02_motions_parse_with_exact_curves() {
    let Some(dat) = Dat::open() else {
        eprintln!("跳过：没有真实数据目录");
        return;
    };
    for (name, frame, anims, keys, dur, peak, mid_scale) in [
        // A01：0 → 2 (@32ms) → 4 (@65ms) → 4 (@100ms)
        ("oe050A01_motion_0.x", "oe051U", 1usize, 4usize, 0.100f32, 4.0f32, 3.0909f32),
        // A02：13 keys，0 → 2 线性 (@400ms)
        ("oe050A02_motion_0.x", "oe052U", 1, 13, 0.4, 2.0, 1.0),
    ] {
        let bytes = dat.must(name);
        let m = parse_motion_x(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(m.sets.len(), 1, "{name}: 恰 1 个 AnimationSet");
        let set = &m.sets[0];
        assert_eq!(set.name, name.trim_end_matches("_motion_0.x"));
        assert_eq!(set.animations.len(), anims, "{name}: Animation 数");
        let a = &set.animations[0];
        assert_eq!(a.target_frame, frame, "{name}: Ref Frame");
        assert!(a.open_closed, "{name}: AnimationOptions=[1,0] 非循环");
        assert!(a.rotation.iter().all(|k| k.quat == [1.0, 0.0, 0.0, 0.0]), "{name}: rotation 恒单位");
        assert!(a.translation.iter().all(|k| k.value == [0.0; 3]), "{name}: translation 恒零");
        assert_eq!(a.scale.len(), keys, "{name}: scale 关键帧数");
        assert_eq!(set.animations.len(), 1);
        assert_eq!(a.rotation.len(), keys, "{name}: rotation 同 key 数");
        assert_eq!(a.translation.len(), keys, "{name}: translation 同 key 数");
        assert!(approx(a.duration(), dur, 1e-6), "{name}: duration {} ≠ {dur}", a.duration());
        assert_vec3(set.peak_scale(), [peak; 3], 1e-6, name);
        // 首帧 scale=0，末帧 scale=peak，逐帧单调不减（真实 growth 曲线，不用启发式）。
        assert_eq!(a.scale[0].time, 0.0);
        assert_eq!(a.scale[0].value, [0.0; 3]);
        assert!(approx(a.scale.last().unwrap().time, dur, 1e-6));
        assert_vec3(a.scale.last().unwrap().value, [peak; 3], 1e-6, name);
        for w in a.scale.windows(2) {
            assert!(w[1].time > w[0].time, "{name}: 时间严格升序");
            for i in 0..3 {
                assert!(w[1].value[i] >= w[0].value[i], "{name}: scale 单调上升");
            }
        }
        let s0 = a.sample(0.0);
        assert_vec3(s0.scale, [0.0; 3], 1e-6, name);
        let smid = a.sample(dur * 0.5);
        assert_vec3(smid.scale, [mid_scale; 3], 2e-3, name);
        let slast = a.sample(dur + 1.0);
        assert_vec3(slast.scale, [peak; 3], 1e-6, name);
    }
}
