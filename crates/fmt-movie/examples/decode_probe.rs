//! 离线探针：解一部真实影片并打印每帧统计（不进游戏、不依赖 ffmpeg）。
//!
//! ```text
//! cargo run -p fmt-movie --example decode_probe -- [--max N] <gadat1xx.pak>...
//! ```

use std::fs::File;
use std::io::BufReader;
use std::time::Instant;

use fmt_movie::{mean_luma_rgba, MovieDecoder};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut max: u64 = u64::MAX;
    if args.first().map(String::as_str) == Some("--max") {
        max = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(u64::MAX);
        args.drain(..2);
    }
    for path in &args {
        let f = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("open {path}: {e}");
                continue;
            }
        };
        let t0 = Instant::now();
        let mut dec = match MovieDecoder::new(BufReader::new(f)) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("new {path}: {e}");
                continue;
            }
        };
        let mut count = 0u64;
        let mut first_luma = 0.0;
        let mut last_luma = 0.0;
        let mut first_dims = (0u32, 0u32);
        let mut first_t: Option<f64> = None;
        loop {
            if count >= max {
                break;
            }
            match dec.next_frame() {
                Ok(Some(frame)) => {
                    let luma = mean_luma_rgba(&frame.rgba);
                    if count == 0 {
                        first_dims = (frame.width, frame.height);
                        first_luma = luma;
                        first_t = Some(t0.elapsed().as_secs_f64());
                        println!(
                            "  first frame: {}x{} index={} temporal_ref={} mean_luma={:.2} alpha_of_first={} decode_ms={:.1}",
                            frame.width, frame.height, frame.index, frame.temporal_reference, luma, frame.rgba[3],
                            t0.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                    last_luma = luma;
                    count += 1;
                }
                Ok(None) => break,
                Err(e) => {
                    println!("  ERROR after {count} frames: {e}");
                    break;
                }
            }
        }
        let el = t0.elapsed().as_secs_f64();
        println!(
            "{path}: frames={count} dims={first_dims:?} info={:?} first_luma={first_luma:.2} last_luma={last_luma:.2} stats={:?} total_s={el:.2} first_frame_s={:?}",
            dec.info(),
            dec.stats(),
            first_t
        );
    }
}
