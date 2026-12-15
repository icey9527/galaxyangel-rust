//! 离线探针：直接喂纯 ES（ffmpeg 抽出的 .m2v）给 oxideav，用来和 PS 解复用路径对照。
//! `cargo run -p fmt-movie --example es_probe -- [--no-conceal] [--max N] file.m2v...`

use std::fs;
use std::time::Instant;

use oxideav_mpeg12video::SequenceDecoder;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut conceal = true;
    let mut max = u64::MAX;
    while let Some(a) = args.first().cloned() {
        if a == "--no-conceal" {
            conceal = false;
            args.remove(0);
        } else if a == "--max" {
            if let Some(n) = args.get(1).and_then(|s| s.parse().ok()) {
                max = n;
            }
            args.drain(..2);
        } else {
            break;
        }
    }
    for path in &args {
        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                println!("{path}: read error {e}");
                continue;
            }
        };
        let t0 = Instant::now();
        let mut dec = if conceal {
            SequenceDecoder::with_concealment()
        } else {
            SequenceDecoder::new()
        };
        dec.push(&data);
        dec.finish();
        let mut n = 0u64;
        let mut err = None;
        loop {
            if n >= max {
                break;
            }
            match dec.next_frame() {
                Ok(Some(f)) => {
                    if n == 0 {
                        let w = f.frame.width;
                        let h = f.frame.height;
                        let y = f.frame.y.packed_rect(w, h);
                        let mean = y.iter().map(|&v| v as f64).sum::<f64>() / y.len().max(1) as f64;
                        println!("  first: {w}x{h} y_mean={mean:.2} tref={} type={:?}", f.temporal_reference, f.picture_coding_type);
                    }
                    n += 1;
                }
                Ok(None) => break,
                Err(e) => {
                    err = Some(format!("{e:?}"));
                    break;
                }
            }
        }
        println!(
            "{path}: frames={n} info={:?} concealed={} skipped={} err={:?} elapsed_s={:.2}",
            dec.frame_rate(),
            dec.concealed(),
            dec.skipped(),
            err,
            t0.elapsed().as_secs_f64()
        );
    }
}
