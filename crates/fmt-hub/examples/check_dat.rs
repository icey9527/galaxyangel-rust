//! 只读检查 Dat 目录中已有的 IPF 索引及其分卷。

use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fmt_hub::{HubArchive, IPF_MAGIC};

fn is_pak(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("pak"))
}

fn has_ipf_magic(path: &Path) -> io::Result<bool> {
    let mut magic = [0; IPF_MAGIC.len()];
    File::open(path)?.read_exact(&mut magic)?;
    Ok(magic == IPF_MAGIC)
}

fn check_dat(dir: &Path) -> io::Result<bool> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if is_pak(&path) {
            paths.push(path);
        }
    }
    paths.sort();

    let mut valid = 0;
    let mut skipped = 0;
    let mut failed = 0;
    for path in paths {
        let archive = match has_ipf_magic(&path) {
            Ok(false) => {
                skipped += 1;
                continue;
            }
            Ok(true) => HubArchive::open_pak(&path),
            Err(err) => Err(err.into()),
        };
        match archive {
            Ok(archive) => {
                valid += 1;
                println!(
                    "OK {}（{} 条目，{} 分卷）",
                    path.display(),
                    archive.entries().len(),
                    archive.volumes().len()
                );
            }
            Err(err) => {
                failed += 1;
                eprintln!("ERROR {}: {err}", path.display());
            }
        }
    }

    println!("IPF 检查通过 {valid}，失败 {failed}，跳过非 IPF .pak {skipped}");
    if valid == 0 && failed == 0 {
        eprintln!("{} 下没有可检查的 IPF 索引。", dir.display());
    }
    Ok(valid > 0 && failed == 0)
}

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let dir = match (args.next(), args.next()) {
        (Some(dir), None) => PathBuf::from(dir),
        _ => {
            eprintln!("用法: cargo run --offline -p fmt-hub --example check_dat -- <Dat>");
            return ExitCode::from(2);
        }
    };
    match check_dat(&dir) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(err) => {
            eprintln!("无法扫描 {}: {err}", dir.display());
            ExitCode::FAILURE
        }
    }
}
