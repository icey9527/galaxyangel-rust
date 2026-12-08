//! IPF 容器格式（只读）：索引 + 分卷 + `Z0` 解压。
//!
//! 规格来源：`docs/02-容器格式规格.md`，仲裁见 `docs/06-规格仲裁与整合.md`。
//!
//! # 结构
//!
//! ```text
//! gadatNNN.pak :  "IPF "(4) + u32LE count(4) + count × { hash, offset, size }（各 u32LE）
//! gadatNNN.pMM :  分卷数据，MM = offset >> 28
//! ```
//!
//! 卷内偏移 = `offset & 0x0FFF_FFFF`。
//!
//! # 压缩
//!
//! 条目可能以 `"Z0"` 开头，表示 raw deflate：
//!
//! ```text
//! "Z0"(2) + u32BE 原始大小(4) + u32BE CRC32(4) + raw deflate 数据
//! ```
//!
//! ⚠ 头部字段划分有两种等价说法（见 docs/06 §1 裁决 2），解压后必须用
//! **实际长度**校验，不盲信头部 —— 见 [`z0::decode_block`]。
//!
//! # 硬约束
//!
//! 原始 `*.pak` / `*.p00..pNN` **只读**，解压全在内存里完成，任何情况下
//! 都不向磁盘写散文件。
//!
//! # 流式设计
//!
//! 大资源（音频单个可达数 MB）**不整块进内存**：
//!
//! | 入口 | 用途 | 内存 |
//! |---|---|---|
//! | [`HubArchive::open_reader`] | 首选，返回 `Box<dyn Read>` | 恒定（32 KiB 窗口） |
//! | [`HubArchive::sniff`] | 只看前 4 字节 | 恒定 |
//! | [`HubArchive::verify`] | 完整解压一遍做 CRC 校验 | 恒定 |
//! | [`HubArchive::read_all`] | 整块（仅限小资源） | 全部 |
//!
//! 原样存储的条目**根本不进内存**：[`HubArchive::open_stored`] 直接返回
//! 分卷上的受限切片。
//!
//! # 快速上手
//!
//! ```no_run
//! use std::io::Read;
//! use fmt_hub::{data_dir, HubArchive};
//!
//! let archive = HubArchive::open(&data_dir(), 0)?;
//! for entry in archive.entries() {
//!     // 流式读，不会整条进内存
//!     let mut r = archive.open_reader(entry)?;
//!     let mut head = [0u8; 4];
//!     r.read_exact(&mut head)?;
//!     println!("{:08X} → {:?}", entry.hash, head);
//! }
//! # Ok::<(), asset_source::AssetError>(())
//! ```

pub use nametable::FilenameScope;

pub mod archive;
pub mod config;
pub mod crc32;
pub mod inflate;
pub mod z0;

pub use archive::{
    data_dir, parse_index, Entry, EntryMeta, HubArchive, Storage, VolumeSlice, Z0Reader,
    DEFAULT_DAT_DIR, ENTRY_LEN, INDEX_HEADER_LEN, IPF_MAGIC, LOCAL_MASK,
};
pub use crc32::{crc32, Crc32};
pub use inflate::{
    inflate, inflate_prefix, inflate_raw, inflate_to_writer, InflateError, Inflater,
    DEFAULT_MAX_OUTPUT, WINDOW_SIZE,
};
pub use z0::{decode_block, is_z0, Z0BlockReader, Z0Header, Z0_HEADER_LEN, Z0_MAGIC};

/// 一组常用类型的前置导入。
pub mod prelude {
    pub use crate::{data_dir, Entry, HubArchive, Storage};
    pub use asset_source::{AssetError, AssetKey, AssetSource};
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::path::PathBuf;

    /// 真实资源目录（不存在就跳过依赖它的测试，而不是失败）。
    fn dat_dir() -> Option<PathBuf> {
        let dir = data_dir();
        if dir.join("gadat000.pak").is_file() {
            Some(dir)
        } else {
            None
        }
    }

    /// 流式读取整个条目（分块），同时做长度校验。
    fn read_streaming(archive: &HubArchive, entry: &Entry, chunk: usize) -> Vec<u8> {
        let mut r = archive.open_reader(entry).expect("open_reader 失败");
        let mut out = Vec::new();
        let mut buf = vec![0u8; chunk];
        loop {
            let n = r.read(&mut buf).expect("流式读取失败");
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n]);
        }
        out
    }

    // ------------------------------------------------------------------
    // 验收 2：gadat000.pak 全部 33 条
    // ------------------------------------------------------------------

    #[test]
    fn gadat000_all_33_entries() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");

        assert_eq!(archive.entries().len(), 33, "gadat000 应有 33 条");

        let mut z0_count = 0;
        let mut raw_count = 0;
        let mut total = 0u64;

        for (i, entry) in archive.entries().iter().enumerate() {
            let meta = archive.meta(entry).expect("读元信息失败");
            let bytes = read_streaming(&archive, entry, 512);

            assert_eq!(bytes.len() as u64, meta.logical_size(), "第 {i} 条长度不符");
            match meta.storage {
                Storage::Z0 { .. } => z0_count += 1,
                Storage::Raw => raw_count += 1,
            }
            // 顺带把 CRC 也验一遍
            archive
                .verify(entry)
                .unwrap_or_else(|e| panic!("第 {i} 条校验失败: {e}"));
            total += bytes.len() as u64;
        }

        // docs/02 §4.1 实测：gadat000 = 29 个 Z0 + 4 条原样
        assert_eq!(z0_count, 29, "Z0 条目数应为 29");
        assert_eq!(raw_count, 4, "原样条目数应为 4");
        println!("gadat000: 33 条，解压共 {total} 字节（Z0={z0_count}, raw={raw_count}）");
    }

    // ------------------------------------------------------------------
    // 验收 3：gadat010.pak 的 43 条
    // ------------------------------------------------------------------

    #[test]
    fn gadat010_all_43_entries() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 10).expect("打开 gadat010 失败");

        assert_eq!(archive.entries().len(), 43, "gadat010 应有 43 条");
        // 这个容器横跨两个分卷，正好验证「分卷按需打开」
        assert_eq!(archive.volumes().len(), 2, "gadat010 应有 2 个分卷");
        assert!(archive.volumes().contains_key(&0));
        assert!(archive.volumes().contains_key(&1));

        for (i, entry) in archive.entries().iter().enumerate() {
            let mut r = archive.open_reader(entry).expect("open_reader 失败");
            let mut head = [0u8; 4];
            r.read_exact(&mut head).expect("读头失败");
            assert_eq!(&head, b"RIFF", "第 {i} 条应是 RIFF 波形");
        }
    }

    // ------------------------------------------------------------------
    // 验收：流式 —— 只读前 N 字节，不解压全部
    // ------------------------------------------------------------------

    /// 只读前 N 字节，证明不需要整条解压。
    #[test]
    fn streaming_reads_only_prefix() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");

        for entry in archive.entries() {
            let mut r = archive.open_reader(entry).expect("open_reader 失败");
            let mut head = [0u8; 4];
            let n = r.read(&mut head).expect("读前缀失败");
            assert_eq!(n, 4);
            // gadat000 全是 IIDX
            assert_eq!(&head, b"IIDX");
            // 丢掉读取器 —— 从未解压过整条资源
            drop(r);
        }
    }

    /// 分块大小不影响结果：1 字节、7 字节、整块必须一致。
    #[test]
    fn streaming_chunk_size_does_not_matter() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");

        for entry in archive.entries().iter().take(10) {
            let whole = read_streaming(&archive, entry, 1 << 20);
            for chunk in [1usize, 7, 1024] {
                let got = read_streaming(&archive, entry, chunk);
                assert_eq!(
                    got, whole,
                    "hash {:08X} 在 chunk={chunk} 时结果不一致",
                    entry.hash
                );
            }
        }
    }

    /// 原样存储的条目：`open_stored` 直接切分卷，不复制整条数据。
    #[test]
    fn raw_entries_are_sliced_not_buffered() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 10).expect("打开 gadat010 失败");

        let any = archive.entries()[0];
        assert!(matches!(
            archive.meta(&any).map(|m| m.storage),
            Ok(Storage::Raw)
        ));

        let mut slice = archive.open_stored(&any).expect("open_stored 失败");
        assert_eq!(slice.remaining(), any.size as u64);

        // 只读 4 字节，剩余量应当相应减少
        let mut head = [0u8; 4];
        slice.read_exact(&mut head).expect("读失败");
        assert_eq!(&head, b"RIFF");
        assert_eq!(slice.remaining(), any.size as u64 - 4);
    }

    /// `VolumeSlice` 绝不读过条目边界。
    #[test]
    fn volume_slice_never_overruns_entry() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 10).expect("打开 gadat010 失败");
        let entry = archive.entries()[0];

        let mut slice = archive.open_stored(&entry).expect("open_stored 失败");
        // 试图读远超条目大小的数据
        let mut big = vec![0u8; entry.size as usize + 1000];
        let n = slice.read(&mut big).expect("读失败");
        assert_eq!(n, entry.size as usize, "不应读到条目边界之外");
        assert_eq!(slice.remaining(), 0);
        // 再读应当返回 0（EOF），而不是继续读分卷
        assert_eq!(slice.read(&mut big).expect("读失败"), 0);
    }

    // ------------------------------------------------------------------
    // 验收 4：改坏一个字节后 CRC32 必须报错
    // ------------------------------------------------------------------

    #[test]
    fn corrupted_byte_fails_crc_on_real_data() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");

        let entry = archive
            .entries()
            .iter()
            .find(|e| matches!(archive.meta(e).map(|m| m.storage), Ok(Storage::Z0 { .. })))
            .copied()
            .expect("gadat000 里应当有 Z0 条目");

        // 原样可解
        let good = archive.read_all(&entry).expect("完好数据应当解压成功");
        assert!(!good.is_empty());

        let mut stored = archive.read_stored(&entry).expect("读原始存储字节失败");
        assert!(stored.len() > Z0_HEADER_LEN + 16, "样本太短，不足以改坏");
        let mid = Z0_HEADER_LEN + (stored.len() - Z0_HEADER_LEN) / 2;
        stored[mid] ^= 0xFF;

        let err = decode_block(&stored).expect_err("改坏一个字节后必须报错");
        let msg = err.to_string();
        assert!(
            msg.contains("CRC32") || msg.contains("解压") || msg.contains("长度不符"),
            "错误应当指明 CRC/解压/长度，实际: {msg}"
        );
    }

    /// 改坏真实分卷里 Z0 头的 CRC 字段也要被抓到（证明不盲信头部）。
    #[test]
    fn corrupted_header_on_real_data() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");
        let entry = archive
            .entries()
            .iter()
            .find(|e| matches!(archive.meta(e).map(|m| m.storage), Ok(Storage::Z0 { .. })))
            .copied()
            .expect("应当有 Z0 条目");

        let mut stored = archive.read_stored(&entry).expect("读原始字节失败");
        stored[6] ^= 0xFF; // 改坏头部 CRC 的最高字节
        let err = decode_block(&stored).expect_err("头部 CRC 被改坏必须报错");
        assert!(err.to_string().contains("CRC32"), "实际: {err}");
    }

    // ------------------------------------------------------------------
    // 全库一致性（重，手动跑）
    // ------------------------------------------------------------------

    /// 遍历所有 IPF 容器，逐条流式解压并校验 CRC（22930 条全覆盖）。
    ///
    /// 用 `cargo test --offline --release -p fmt-hub -- --ignored full_library` 手动运行。
    #[test]
    #[ignore = "全库 22930 条，耗时较长，手动运行"]
    fn full_library_all_entries_verify() {
        let Some(dir) = dat_dir() else { return };

        let ids = [0u32, 1, 2, 10, 11, 12, 20, 30, 31, 32, 41, 42];
        let mut entries = 0usize;
        let mut z0 = 0usize;
        let mut raw = 0usize;
        let mut decoded = 0u64;

        for id in ids {
            let archive =
                HubArchive::open(&dir, id).unwrap_or_else(|e| panic!("打开 {id} 失败: {e}"));
            for entry in archive.entries() {
                let meta = archive.meta(entry).expect("元信息失败");
                // 流式读，内存恒定
                let got = read_streaming(&archive, entry, 64 * 1024);
                assert_eq!(
                    got.len() as u64,
                    meta.logical_size(),
                    "{id}/{:08X} 长度不符",
                    entry.hash
                );
                archive
                    .verify(entry)
                    .unwrap_or_else(|e| panic!("{id}/{:08X} 校验失败: {e}", entry.hash));
                match meta.storage {
                    Storage::Z0 { .. } => z0 += 1,
                    Storage::Raw => raw += 1,
                }
                decoded += got.len() as u64;
                entries += 1;
            }
        }

        println!("全库: {entries} 条（Z0={z0}, raw={raw}），解压共 {decoded} 字节");
        assert_eq!(entries, 22930, "全库条目数应为 22930");
        assert_eq!(z0, 7200, "Z0 条目数应为 7200");
        assert_eq!(raw, 15730, "原样条目数应为 15730");
    }

    // ------------------------------------------------------------------
    // 容器结构校验
    // ------------------------------------------------------------------

    #[test]
    fn index_size_is_exact_for_all_real_paks() {
        let Some(dir) = dat_dir() else { return };
        for id in [0u32, 1, 2, 10, 11, 12, 20, 30, 31, 32, 41, 42] {
            let pak = dir.join(format!("gadat{id:03}.pak"));
            let bytes = std::fs::read(&pak).expect("读索引失败");
            let entries = parse_index(&bytes).unwrap_or_else(|e| panic!("{}: {e}", pak.display()));
            assert_eq!(
                INDEX_HEADER_LEN + ENTRY_LEN * entries.len(),
                bytes.len(),
                "{} 的索引长度应当精确吻合",
                pak.display()
            );
        }
    }

    #[test]
    fn volumes_end_exactly_at_file_length() {
        let Some(dir) = dat_dir() else { return };
        for id in [0u32, 1, 2, 10, 12] {
            let archive = HubArchive::open(&dir, id).unwrap_or_else(|e| panic!("打开 {id}: {e}"));
            for (&vol, &len) in archive.volumes() {
                let end = archive
                    .entries()
                    .iter()
                    .filter(|e| e.volume() == vol)
                    .map(|e| e.local_offset() as u64 + e.size as u64)
                    .max()
                    .unwrap_or(0);
                assert_eq!(end, len, "gadat{id:03} p{vol:02} 末条目未贴到卷尾");
            }
        }
    }

    #[test]
    fn hashes_are_sorted_and_unique() {
        let Some(dir) = dat_dir() else { return };
        for id in [0u32, 1, 2, 10, 11, 12] {
            let archive = HubArchive::open(&dir, id).unwrap_or_else(|e| panic!("打开 {id}: {e}"));
            let hashes: Vec<u32> = archive.entries().iter().map(|e| e.hash).collect();
            let mut sorted = hashes.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(hashes, sorted, "gadat{id:03} 的 hash 应升序且无重复");
        }
    }

    #[test]
    fn hash_lookup_finds_every_entry() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");
        for entry in archive.entries() {
            let found = archive.find_by_hash(entry.hash).expect("二分查找应当命中");
            assert_eq!(found, entry);
        }
        assert!(
            archive.find_by_hash(0xFFFF_FFFF).is_none(),
            "不存在的 hash 应当返回 None"
        );
    }

    /// `logical_size()` 只读 10 字节头部即可，不需要解压。
    #[test]
    fn logical_size_reads_only_header() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");
        for entry in archive.entries() {
            let meta = archive.meta(entry).expect("元信息失败");
            assert_eq!(meta.logical_size(), archive.logical_size(entry).unwrap());
            match meta.storage {
                Storage::Z0 { original_size, .. } => {
                    assert_eq!(meta.logical_size(), original_size as u64);
                }
                Storage::Raw => assert_eq!(meta.logical_size(), entry.size as u64),
            }
        }
    }

    #[test]
    fn sniff_detects_iidx() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");
        let mut iidx = 0;
        for entry in archive.entries() {
            let magic = archive.sniff(entry).expect("嗅探失败");
            if &magic == b"IIDX" {
                iidx += 1;
            }
        }
        // docs/02 §4.4：gadat000 的条目全是 IIDX
        assert_eq!(iidx, 33, "gadat000 应当全部是 IIDX");
    }

    /// `AssetSource` 实现（流式接口）。
    #[test]
    fn asset_source_streaming_impl() {
        use asset_source::{AssetKey, AssetSource};

        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 0).expect("打开 gadat000 失败");

        let entry = archive.entries()[0];
        let key = AssetKey::hash(entry.hash);

        assert!(archive.contains(&key));
        let size = archive.size(&key).expect("size 应当可读");
        assert!(size > 0);

        // 流式读
        let mut r = archive.open(&key).expect("open 应当成功");
        let mut buf = Vec::new();
        r.read_to_end(&mut buf).expect("读应当成功");
        assert_eq!(buf.len() as u64, size);

        // read_small 也应当能用
        let small = archive.read_small(&key, 1 << 20).expect("read_small");
        assert_eq!(small, buf);

        // read_into
        let mut dst = vec![0u8; buf.len()];
        let n = archive.read_into(&key, &mut dst).expect("read_into");
        assert_eq!(n, buf.len());
        assert_eq!(dst, buf);

        assert_eq!(AssetSource::resolve_hash(&archive, &key), Some(entry.hash));

        // 不存在的 hash
        let missing = AssetKey::hash(0xFFFF_FFFF);
        assert!(!archive.contains(&missing));
        assert!(archive.open(&missing).is_err());
    }

    /// 建一个工作区内的临时目录。
    ///
    /// **不用 `std::env::temp_dir()`**：本机该路径会返回 8.3 短名
    /// `C:\Users\ADMINI~1\...`，从 Rust 里在该路径下建子目录会被系统拒绝
    /// （`Os { code: 5, PermissionDenied }`），导致测试假失败。
    /// 放在 `target/test-tmp/` 下既稳定，也符合「只在工作区内写文件」的约束，
    /// 且 `target/` 已在 `.gitignore` 中。
    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp");
        let dir = base.join(format!("{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建临时目录");
        dir
    }

    /// 分卷缺失时打开容器必须报 `Corrupt`。
    #[test]
    fn missing_volume_is_detected_on_open() {
        let Some(dir) = dat_dir() else { return };
        let tmp = scratch_dir("missing_vol");
        std::fs::copy(dir.join("gadat000.pak"), tmp.join("gadat000.pak")).expect("拷索引");

        let err = HubArchive::open(&tmp, 0).expect_err("缺分卷应当打开失败");
        assert!(err.to_string().contains("分卷"), "实际: {err}");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 截断的分卷必须被抓到。
    #[test]
    fn truncated_volume_is_detected() {
        let Some(dir) = dat_dir() else { return };
        let tmp = scratch_dir("trunc_vol");
        std::fs::copy(dir.join("gadat000.pak"), tmp.join("gadat000.pak")).expect("拷索引");
        let vol = std::fs::read(dir.join("gadat000.p00")).expect("读分卷");
        std::fs::write(tmp.join("gadat000.p00"), &vol[..vol.len() / 2]).expect("写截断分卷");

        let err = HubArchive::open(&tmp, 0).expect_err("截断分卷应当打开失败");
        assert!(
            err.to_string().contains("分卷") || err.to_string().contains("越界"),
            "实际: {err}"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// `Z0` 头记录的长度/CRC 必须与真实解压结果一致。
    #[test]
    fn z0_header_matches_actual_crc() {
        let Some(dir) = dat_dir() else { return };
        let archive = HubArchive::open(&dir, 2).expect("打开 gadat002 失败");
        let mut checked = 0;
        for entry in archive.entries().iter().take(64) {
            let stored = archive.read_stored(entry).expect("读原始字节");
            let header = Z0Header::parse(&stored).expect("应当是 Z0 块");
            let bytes = archive.read_all(entry).expect("解压失败");
            assert_eq!(bytes.len(), header.original_size as usize);
            assert_eq!(crc32(&bytes), header.crc32);
            checked += 1;
        }
        assert_eq!(checked, 64);
    }
}
