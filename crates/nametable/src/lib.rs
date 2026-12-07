//! 文件名哈希表。
//!
//! 容器索引里只有 32 位哈希，没有文件名。本 crate 用 [`filehash`] 对一份
//! 文件名清单建表，实现 hash → 名字的反查。
//!
//! 规格来源：`docs/04-脚本与音频规格.md` §8，仲裁见 `docs/06-规格仲裁与整合.md` §1。
//! 实测覆盖率 **21152/22930 = 92.25%**（`tools/verify_hash.py`）。
//!
//! # 这不是游戏资源
//!
//! `list.txt` 是参考项目**自己积累**的文件名清单（38976 行），
//! 不在 `.pak` 容器里。它不改变资源格式（见章程 C1），只是给哈希配名字。
//! 缺失时必须能降级：没有名字表时，只能按 hash 访问。

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

mod cp932;

pub use cp932::{filehash_cp932, FilenameScope};

/// 文件名清单的 Unicode 哈希。原版 CP932 路径请使用 [`filehash_cp932`]。
pub fn filehash(path: &str) -> u32 {
    let mut id = FileId::default();
    for lower in path.chars().flat_map(char::to_lowercase) {
        id.push(lower as u32);
    }
    id.finish()
}

#[derive(Default)]
struct FileId {
    rolling: u32,
    sum: u32,
}

impl FileId {
    fn push(&mut self, value: u32) {
        self.sum = self.sum.wrapping_add(value);
        self.rolling = (self.rolling << 8).wrapping_add(value);
        if self.rolling & 0xFF80_0000 != 0 {
            self.rolling %= 0x00FF_F9D7;
        }
    }

    fn finish(self) -> u32 {
        self.rolling | (self.sum << 24)
    }
}

/// 名字表加载错误。
#[derive(Debug)]
pub enum NameTableError {
    Io(std::io::Error),
    /// `list.hash` 二进制格式损坏。
    Corrupt(String),
}

impl fmt::Display for NameTableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "读取名字表失败: {e}"),
            Self::Corrupt(m) => write!(f, "名字表格式损坏: {m}"),
        }
    }
}

impl std::error::Error for NameTableError {}

impl From<std::io::Error> for NameTableError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// hash ⇄ 文件名 双向表。
///
/// 大小写不敏感的路径统一用小写存储。
#[derive(Debug, Default, Clone)]
pub struct NameTable {
    by_hash: HashMap<u32, String>,
    by_name: HashMap<String, u32>,
}

impl NameTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// 从纯文本清单加载：一行一个文件名，`#` 开头为注释，空行忽略。
    ///
    /// 路径会统一转小写（引擎侧 `Filehash` 大小写不敏感）。
    pub fn load_text(path: impl AsRef<Path>) -> Result<Self, NameTableError> {
        let text = std::fs::read_to_string(path)?;
        Ok(Self::from_text(&text))
    }

    /// 从内存中的文本构建，便于测试与嵌入式使用。
    pub fn from_text(text: &str) -> Self {
        let mut t = Self::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            t.insert(line);
        }
        t
    }

    /// 从 `list.hash` 二进制格式加载。
    ///
    /// 布局：`u32 count` + `count × {u32 hash, u32 nameOffset}` + 名字区
    /// （UTF-8，NUL 结尾）。名字区起点由 `count` 推算。
    pub fn load_binary(path: impl AsRef<Path>) -> Result<Self, NameTableError> {
        let data = std::fs::read(path)?;
        Self::from_binary(&data)
    }

    pub fn from_binary(data: &[u8]) -> Result<Self, NameTableError> {
        if data.len() < 4 {
            return Err(NameTableError::Corrupt("文件过短".into()));
        }
        let count = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let table_end = 4usize
            .checked_add(
                count
                    .checked_mul(8)
                    .ok_or_else(|| NameTableError::Corrupt("count 溢出".into()))?,
            )
            .ok_or_else(|| NameTableError::Corrupt("count 溢出".into()))?;
        if table_end > data.len() {
            return Err(NameTableError::Corrupt(format!(
                "表长 {table_end} 超过文件长度 {}",
                data.len()
            )));
        }

        let mut t = Self::new();
        for i in 0..count {
            let off = 4 + i * 8;
            let hash = u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]);
            let name_off =
                u32::from_le_bytes([data[off + 4], data[off + 5], data[off + 6], data[off + 7]])
                    as usize;

            // nameOffset 相对于名字区起点
            let abs = table_end
                .checked_add(name_off)
                .ok_or_else(|| NameTableError::Corrupt("名字偏移溢出".into()))?;
            if abs >= data.len() {
                return Err(NameTableError::Corrupt(format!(
                    "名字偏移 {abs} 越界（文件长 {}）",
                    data.len()
                )));
            }
            let end = data[abs..]
                .iter()
                .position(|&b| b == 0)
                .map(|p| abs + p)
                .unwrap_or(data.len());
            let name = String::from_utf8_lossy(&data[abs..end]).to_string();
            t.by_hash.insert(hash, name.to_ascii_lowercase());
            t.by_name.insert(name.to_ascii_lowercase(), hash);
        }
        Ok(t)
    }

    fn insert(&mut self, name: &str) {
        let lower = name.to_ascii_lowercase();
        let h = filehash(&lower);
        self.by_name.insert(lower.clone(), h);
        // 哈希碰撞时保留先到的名字，不覆盖（与引擎行为一致：先注册者生效）
        self.by_hash.entry(h).or_insert(lower);
    }

    /// hash → 名字。名字表未覆盖时返回 `None`（约 7.75% 的条目）。
    pub fn name_of(&self, hash: u32) -> Option<&str> {
        self.by_hash.get(&hash).map(|s| s.as_str())
    }

    /// 名字 → hash。
    pub fn hash_of(&self, name: &str) -> Option<u32> {
        self.by_name.get(&name.to_ascii_lowercase()).copied()
    }

    /// 遍历表里**所有名字**（去重后的，全小写）。
    ///
    /// # 为什么需要它
    ///
    /// 容器索引里只有哈希、没有文件名，所以「列出容器里全部 `.scn`」这件事
    /// **只能反过来做**：从名字表出发，按后缀筛（例如 `.scn`），再逐个算
    /// `filehash` 去容器里找。
    ///
    /// 没有这个迭代器时，调用方只能去扫容器里的字节找特征串（例如 `@1(`），
    /// 那条路会命中二进制资源里的巧合、也会漏掉没有对白块的脚本 —— 实测
    /// 在 `pak 32`（贴图容器）里扫出 5 个假脚本，还得再加一个「像不像文本」
    /// 的启发式去补救。
    ///
    /// 返回顺序**不保证**（内部是哈希表）。
    pub fn iter_names(&self) -> impl Iterator<Item = &str> {
        self.by_hash.values().map(|s| s.as_str())
    }

    pub fn len(&self) -> usize {
        self.by_hash.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }

    /// 覆盖率统计：给定一批 hash，返回命中数与总数。
    ///
    /// 用于诊断「还有多少条目没有名字」。
    pub fn coverage(&self, hashes: impl IntoIterator<Item = u32>) -> (usize, usize) {
        let mut hit = 0;
        let mut total = 0;
        for h in hashes {
            total += 1;
            if self.by_hash.contains_key(&h) {
                hit += 1;
            }
        }
        (hit, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vector() {
        // docs/04 实测值
        assert_eq!(filehash("GAE01001.wav"), 0x9B61_6CCC);
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(filehash("PacSR.TAN"), filehash("pacsr.tan"));
    }

    #[test]
    fn empty_is_zero() {
        assert_eq!(filehash(""), 0);
    }

    #[test]
    fn from_text_skips_comments_and_blanks() {
        let t = NameTable::from_text("# 注释\n\npacsr.tan\nBGM_A01.wav\n");
        assert_eq!(t.len(), 2);
        assert_eq!(t.name_of(filehash("pacsr.tan")), Some("pacsr.tan"));
        assert_eq!(t.hash_of("PACSR.TAN"), Some(filehash("pacsr.tan")));
    }

    #[test]
    fn binary_roundtrip() {
        // 手工构造一个 list.hash：1 条记录，"abc.t32"
        let name = b"abc.t32";
        let mut buf = Vec::new();
        buf.extend_from_slice(&1u32.to_le_bytes()); // count
        buf.extend_from_slice(&filehash("abc.t32").to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes()); // nameOffset = 0
        buf.extend_from_slice(name);
        buf.push(0);

        let t = NameTable::from_binary(&buf).expect("解析失败");
        assert_eq!(t.len(), 1);
        assert_eq!(t.name_of(filehash("abc.t32")), Some("abc.t32"));
    }

    #[test]
    fn binary_rejects_truncated() {
        let buf = vec![5u8, 0, 0, 0]; // count=5 但没有表体
        assert!(NameTable::from_binary(&buf).is_err());
    }

    #[test]
    fn empty_table_degrades_gracefully() {
        let t = NameTable::new();
        assert_eq!(t.name_of(0x1234_5678), None);
        assert_eq!(t.hash_of("x"), None);
        assert_eq!(t.coverage([1, 2, 3]), (0, 3));
        assert_eq!(t.iter_names().count(), 0);
    }

    /// `iter_names` 是「按后缀筛文件名」（例如列出全部 `.scn`）的唯一途径。
    ///
    /// 容器索引里只有哈希没有文件名，所以枚举资源**只能**反过来做：
    /// 从名字表出发筛后缀 → 逐个 `filehash` → 去容器里找。
    /// 没有它时只能扫容器字节找特征串，那条路会命中二进制里的巧合
    /// （实测在贴图容器里扫出 5 个假脚本），见 `docs/41` §0.3。
    #[test]
    fn iter_names_enumerates_all_and_only_real_names() {
        let t = NameTable::from_text("0000.scn\n7090.scn\nBGM_A01.wav\npacsr.tan\n");
        assert_eq!(t.len(), 4);

        let mut scn: Vec<&str> = t.iter_names().filter(|n| n.ends_with(".scn")).collect();
        scn.sort_unstable();
        assert_eq!(scn, vec!["0000.scn", "7090.scn"]);

        // 迭代出来的每个名字都必须能反查回同一个哈希 —— 否则调用方
        // 「筛出名字 → filehash → 查容器」这条链会在半路断掉。
        for name in t.iter_names() {
            let h = filehash(name);
            assert_eq!(
                t.name_of(h),
                Some(name),
                "{name} 反查不到自己（哈希 {h:#010X}）"
            );
        }
    }

    /// 大小写重复登记（`list.txt` 里 `.scn` 有 638 行但只有 319 个唯一名）
    /// 只能算一条：`by_hash` 是 map，重复键天然合并。
    #[test]
    fn duplicate_case_variants_collapse() {
        let t = NameTable::from_text("7090.scn\n7090.SCN\n7090.scn\n");
        assert_eq!(t.len(), 1, "同名的不同大小写必须合并成一条");
        assert_eq!(t.iter_names().count(), 1);
    }
}
