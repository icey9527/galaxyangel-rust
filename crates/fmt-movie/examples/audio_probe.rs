//! 离线音频探针：解一部真实影片的音轨并打印统计（不进游戏、不依赖 ffmpeg）。
//!
//! ```text
//! cargo run -p fmt-movie --example audio_probe -- [--wav out.wav] <gadat1xx.pak>...
//! ```
//!
//! `--wav` 把解出的交错 i16 PCM 写成 RIFF/WAVE（仅离线核对：给 ffprobe/ffmpeg 对账用）。

use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::time::Instant;

use fmt_movie::MovieAudioDecoder;

fn write_wav(path: &str, rate: u32, channels: u16, pcm: &[i16]) -> std::io::Result<()> {
    let data_len = (pcm.len() * 2) as u32;
    let mut w = BufWriter::new(File::create(path)?);
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_len).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&channels.to_le_bytes())?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * u32::from(channels) * 2).to_le_bytes())?;
    w.write_all(&(channels * 2).to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;
    for s in pcm {
        w.write_all(&s.to_le_bytes())?;
    }
    w.flush()
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut wav: Option<String> = None;
    if args.first().map(String::as_str) == Some("--wav") && args.len() >= 2 {
        wav = Some(args[1].clone());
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
        let mut dec = match MovieAudioDecoder::new(BufReader::with_capacity(256 * 1024, f)) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("new {path}: {e}");
                continue;
            }
        };
        let mut pcm: Vec<i16> = Vec::new();
        let mut frames = 0u64;
        let mut info = None;
        loop {
            match dec.next_frame() {
                Ok(Some(fr)) => {
                    if info.is_none() {
                        info = Some((fr.sample_rate, fr.channels, fr.frames));
                    }
                    pcm.extend_from_slice(&fr.pcm);
                    frames += 1;
                }
                Ok(None) => break,
                Err(e) => {
                    println!("  ERROR after {frames} frames: {e}");
                    break;
                }
            }
        }
        let (rate, channels) = info.map(|(r, c, _)| (r, c)).unwrap_or((0, 0));
        let n = pcm.len();
        let mut peak = 0i32;
        let mut sum: f64 = 0.0;
        let mut sum_sq: f64 = 0.0;
        let mut nonzero = 0u64;
        let mut max_diff_adjacent = 0i32;
        for (i, &s) in pcm.iter().enumerate() {
            let v = i32::from(s);
            peak = peak.max(v.abs());
            sum += f64::from(s);
            sum_sq += f64::from(s) * f64::from(s);
            if s != 0 {
                nonzero += 1;
            }
            if i > 0 {
                max_diff_adjacent = max_diff_adjacent.max((v - i32::from(pcm[i - 1])).abs());
            }
        }
        let mean = if n > 0 { sum / n as f64 } else { 0.0 };
        let rms = if n > 0 { (sum_sq / n as f64).sqrt() } else { 0.0 };
        let dur = if rate > 0 {
            frames as f64 * info.map(|(_, _, f)| f).unwrap_or(0) as f64 / f64::from(rate)
        } else {
            0.0
        };
        println!(
            "{path}: frames={frames} rate={rate} channels={channels} samples={n} duration_s={dur:.4} peak={peak} mean={mean:.2} rms={rms:.2} nonzero={nonzero}/{n} max_adj_diff={max_diff_adjacent} stats={:?} elapsed={:?}",
            dec.stats(),
            t0.elapsed()
        );
        if let Some(out) = &wav {
            if let Err(e) = write_wav(out, rate, channels, &pcm) {
                eprintln!("write {out}: {e}");
            } else {
                println!("  wrote {out}");
            }
        }
    }
}
