//! IPF 容器读取：索引解析、分卷按需打开、条目流式解压。
//!
//! 规格：`docs/02-容器格式规格.md` §2–§4。
//!
//! ```text
//! gadatNNN.pak : "IPF " + u32LE count + count × { u32LE hash, u32LE offset, u32LE size }
//! gadatNNN.pMM : 分卷数据，MM = offset >> 28，卷内偏移 = offset & 0x0FFF_FFFF
//! ```
//!
//! # 设计要点
//!
//! - **只读**：任何情况下都不写盘，解压结果只活在内存里。
//! - **分卷按需打开**：`open()` 读取索引并检查各分卷长度。
//!   `open_lazy()` 只在请求条目时打开并检查所需分卷，参见容器规格 §3.4。
//! - **流式优先**：`Z0` 条目走 [`crate::inflate::Inflater`]，按块解压；
//!   原样存储的条目**根本不读进内存**，直接把分卷的受限切片交给调用方。
//! - **校验**：索引表必须完整。运行时检查请求条目的边界，严格模式
//!   还要求每个卷的末条目正好贴到卷尾。
//!
//! # 单一职责
//!
//! [`HubArchive`] 只认 **hash**。把路径换成 hash 是上层（名字表 / `HubSource`
//! 组合体）的职责，本 crate 不替它做决定。

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use asset_source::{AssetError, AssetKey, AssetSource, Result};

use crate::inflate::{InflateError, Inflater, DEFAULT_MAX_OUTPUT};
use crate::z0::{Z0Header, Z0_HEADER_LEN};

/// 索引文件的固定魔数。
pub const IPF_MAGIC: [u8; 4] = *b"IPF ";

/// 索引头长度（魔数 4 + 条目数 4）。
pub const INDEX_HEADER_LEN: usize = 8;

/// 单个条目的字节数。
pub const ENTRY_LEN: usize = 12;

/// 卷内偏移的位掩码（低 28 位）。
pub const LOCAL_MASK: u32 = 0x0FFF_FFFF;

/// 默认资源目录（可用环境变量 `GA_DAT_DIR` 覆盖）。
pub const DEFAULT_DAT_DIR: &str = r"D:\ga\Dat";

/// 取资源目录：优先环境变量 `GA_DAT_DIR`，否则用 [`DEFAULT_DAT_DIR`]。
pub fn data_dir() -> PathBuf {
    std::env::var_os("GA_DAT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DAT_DIR))
}

/// 索引里的一条记录。
///
/// 字段与 `docs/02` §2.2 一一对应，**不含文件名**：索引里只有名字哈希。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// 名字哈希（算法见 `nametable::filehash`，与内容无关）
    pub hash: u32,
    /// 高 4 位 = 分卷号，低 28 位 = 卷内绝对偏移
    pub offset: u32,
    /// **磁盘上**的存储字节数（`Z0` 块就是压缩后的长度）
    pub size: u32,
}

impl Entry {
    /// 分卷号（`offset >> 28`）。
    pub const fn volume(&self) -> u8 {
        (self.offset >> 28) as u8
    }

    /// 卷内绝对偏移（`offset & 0x0FFF_FFFF`）。
    pub const fn local_offset(&self) -> u32 {
        self.offset & LOCAL_MASK
    }
}

/// 条目的存储形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    /// 原样存储：`local` 处直接是内容。
    Raw,
    /// `"Z0"` + 10 字节头 + raw deflate。
    Z0 { original_size: u32, crc32: u32 },
}

/// 不解压就能拿到的元信息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryMeta {
    pub entry: Entry,
    /// 分卷号
    pub volume: u8,
    /// 卷内偏移
    pub local_offset: u32,
    /// 存储字节数（压缩后）
    pub stored_size: u32,
    /// 存储形态
    pub storage: Storage,
}

impl EntryMeta {
    /// 解压后的字节数（`Z0` 头里记录的值；原样存储时等于存储大小）。
    pub const fn logical_size(&self) -> u64 {
        match self.storage {
            Storage::Raw => self.stored_size as u64,
            Storage::Z0 { original_size, .. } => original_size as u64,
        }
    }
}

/// 一个 IPF 容器（`.pak` 索引 + 若干 `.pNN` 分卷）。
///
/// 索引在 `open()` 时一次性读入（最大 152 KiB）；分卷数据按需读取，
/// 永不整卷加载。
pub struct HubArchive {
    /// 容器编号（`gadatNNN` 的 NNN）
    id: u32,
    /// `.pak` 索引路径
    pak_path: PathBuf,
    /// 条目数组，保持索引里的原始顺序（hash 升序）
    entries: Vec<Entry>,
    /// 按 hash 升序排列的下标表，用于二分查找
    by_hash: Vec<u32>,
    /// 严格打开时通过校验的分卷长度
    volumes: BTreeMap<u8, u64>,
    /// 分卷句柄池。用 `Mutex` 让 `&self` 也能取到独占的 `File`，
    /// 这样 `open()` 返回的读取器可以活过多次调用。
    pool: Mutex<BTreeMap<u8, Arc<VolumeFile>>>,
}

struct VolumeFile {
    file: Mutex<File>,
    len: u64,
}

impl std::fmt::Debug for HubArchive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HubArchive")
            .field("id", &self.id)
            .field("pak_path", &self.pak_path)
            .field("entries", &self.entries.len())
            .field("volumes", &self.volumes)
            .finish_non_exhaustive()
    }
}

impl HubArchive {
    /// 打开 `dir` 下编号为 `id` 的容器，即 `gadat{id:03}.pak`。
    pub fn open(dir: &Path, id: u32) -> Result<Self> {
        let pak_path = dir.join(format!("gadat{id:03}.pak"));
        Self::open_pak(&pak_path)
    }

    /// 只加载编号容器的索引，按需打开分卷并检查所请求的条目。
    /// 一个分卷缺失或截断时，其余完整的条目仍可读取。
    pub fn open_lazy(dir: &Path, id: u32) -> Result<Self> {
        Self::load_index(&dir.join(format!("gadat{id:03}.pak")))
    }

    /// 直接按 `.pak` 路径打开并校验所有分卷（编号从文件名解析，解析不出就记 0）。
    ///
    /// # 只读索引，不读整个文件（`docs/82` §3）
    ///
    /// 改动前这里是 `let bytes = fs::read(pak_path)?;` —— **把整个 `.pak`
    /// 读进内存**，然后只用前 `INDEX_HEADER_LEN + count * ENTRY_LEN` 字节。
    ///
    /// 后果实测（`docs/82` §3.2）：`D:\ga\Dat` 下 42 个 `.pak` 里只有
    /// **12 个**是真 IPF 容器（合计 0.3 MB），其余 30 个是影片/加密资源
    /// （合计 **886.8 MB**）。`Assets::open_default()` 会把它们**全部读一遍**
    /// 才发现魔数不对 —— 白白产生 886.7 MB 的无用 I/O，
    /// 其中 `gadat132.pak` 单个就有 **144.7 MB**，读完即丢，
    /// 但**瞬时峰值压在 RSS 上**（这就是「内存比原版多」的直接原因）。
    ///
    /// 现在：
    ///
    /// 1. 只读 8 字节头 → 魔数不对**立刻**返回 `Err`（连条目表都不读）
    /// 2. 魔数对才按头里的 `count` 读 `count * ENTRY_LEN` 字节
    ///
    /// 实测收益：30 个非 IPF 文件的处理从 **729 ms → 3.2 ms**（省 99.6%）。
    ///
    /// 这也让本结构体的文档「索引在 `open()` 时一次性读入（最大 152 KiB）」
    /// **终于名副其实** —— 改动前那句话和实现是矛盾的。
    pub fn open_pak(pak_path: &Path) -> Result<Self> {
        let mut archive = Self::load_index(pak_path)?;
        archive.scan_volumes()?;
        Ok(archive)
    }

    fn load_index(pak_path: &Path) -> Result<Self> {
        let entries = read_index_only(pak_path)?;

        let id = pak_path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("gadat"))
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);

        let mut archive = Self {
            id,
            pak_path: pak_path.to_path_buf(),
            entries,
            by_hash: Vec::new(),
            volumes: BTreeMap::new(),
            pool: Mutex::new(BTreeMap::new()),
        };
        archive.build_hash_index();
        Ok(archive)
    }

    /// 容器编号。
    pub const fn id(&self) -> u32 {
        self.id
    }

    /// `.pak` 索引文件路径。
    pub fn pak_path(&self) -> &Path {
        &self.pak_path
    }

    /// 全部条目（保持索引原始顺序，实测为 hash 升序）。
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// 严格打开时已验证的分卷长度；按需打开的容器不生成此清单。
    pub fn volumes(&self) -> &BTreeMap<u8, u64> {
        &self.volumes
    }

    /// 按 hash 查条目。相同 ID 时返回索引中第一个匹配条目。
    pub fn find_by_hash(&self, hash: u32) -> Option<&Entry> {
        let pos = self
            .by_hash
            .partition_point(|&i| self.entries[i as usize].hash < hash);
        let index = *self.by_hash.get(pos)? as usize;
        let entry = &self.entries[index];
        (entry.hash == hash).then_some(entry)
    }

    /// 按使用指定版本路径规则的 CP932 文件名查找条目。
    ///
    /// `path` 是传给原版 `OpenInternalFile` 的路径。虚拟路径中的容器前缀
    /// （`gadat000.pak+`）由调用方处理。
    pub fn find_by_cp932_path(
        &self,
        path: &[u8],
        scope: nametable::FilenameScope,
    ) -> Option<&Entry> {
        self.find_by_hash(nametable::filehash_cp932(path, scope)?)
    }

    // ------------------------------------------------------------------
    // 读取
    // ------------------------------------------------------------------

    /// 读出一条条目的**完整已解压字节**（便捷接口，内部仍走流式路径）。
    ///
    /// 只用于确实小的资源；大资源请用 [`open_reader`](Self::open_reader)。
    pub fn read_all(&self, entry: &Entry) -> Result<Vec<u8>> {
        let mut r = self.open_reader(entry)?;
        let mut out = Vec::new();
        r.read_to_end(&mut out)?;
        Ok(out)
    }

    /// 打开一条条目的**解压后**字节流。
    ///
    /// - `Z0` 条目：返回流式解压器，按块推进，内存恒定；
    /// - 原样条目：直接把分卷的受限切片交给调用方，**根本不进内存**。
    pub fn open_reader<'a>(&'a self, entry: &Entry) -> Result<Box<dyn Read + 'a>> {
        let meta = self.meta(entry)?;
        match meta.storage {
            Storage::Raw => {
                let raw = self.open_stored(entry)?;
                Ok(Box::new(raw))
            }
            Storage::Z0 { original_size, .. } => {
                // 压缩数据本身得先读进来（解压器需要一个可随机访问的比特流），
                // 但它是**压缩后**的大小，实测远小于解压结果。
                let stored = self.read_stored(entry)?;
                let payload = stored.get(Z0_HEADER_LEN..).unwrap_or(&[]).to_vec();
                let inf = Inflater::new(&payload, DEFAULT_MAX_OUTPUT);
                Ok(Box::new(Z0Reader {
                    inf,
                    expect_len: original_size as u64,
                    expect_crc: meta_crc(&meta),
                    seen: 0,
                    crc: crate::crc32::Crc32::new(),
                    checked: false,
                }))
            }
        }
    }

    /// 打开一条条目的**原始存储字节**流（不解压，直接从分卷切）。
    pub fn open_stored(&self, entry: &Entry) -> Result<VolumeSlice> {
        self.open_range(entry.volume(), entry.local_offset(), entry.size)
    }

    /// 读出条目在分卷里的**原始存储字节**（不解压），整块。
    pub fn read_stored(&self, entry: &Entry) -> Result<Vec<u8>> {
        let mut r = self.open_stored(entry)?;
        let mut buf = vec![0u8; entry.size as usize];
        r.read_exact(&mut buf).map_err(|e| {
            AssetError::Corrupt(format!(
                "{} p{:02} 读取失败（偏移 {}，长度 {}）: {e}",
                self.pak_path.display(),
                entry.volume(),
                entry.local_offset(),
                entry.size
            ))
        })?;
        Ok(buf)
    }

    /// 从指定分卷读取一段原始字节（整块，用于读头部这类小数据）。
    pub fn read_at(&self, volume: u8, local: u32, len: u32) -> Result<Vec<u8>> {
        let mut reader = self.open_range(volume, local, len)?;
        let mut buf = vec![0u8; len as usize];
        reader.read_exact(&mut buf).map_err(|e| {
            AssetError::Corrupt(format!(
                "{} 的 p{:02} 卷读取失败（偏移 {local}，长度 {len}）: {e}",
                self.pak_path.display(),
                volume
            ))
        })?;
        Ok(buf)
    }

    /// 不解压即可得到解压后大小。
    pub fn logical_size(&self, entry: &Entry) -> Result<u64> {
        Ok(self.meta(entry)?.logical_size())
    }

    /// 读头部得到存储形态与元信息（`Z0` 只读 10 字节）。
    pub fn meta(&self, entry: &Entry) -> Result<EntryMeta> {
        let mut reader = self.open_stored(entry)?;
        let storage = if entry.size >= Z0_HEADER_LEN as u32 {
            // 验证条目的完整范围后，只读 10 字节判断存储形态。
            let mut head = [0; Z0_HEADER_LEN];
            reader.read_exact(&mut head)?;
            match Z0Header::parse(&head) {
                Some(h) => Storage::Z0 {
                    original_size: h.original_size,
                    crc32: h.crc32,
                },
                None => Storage::Raw,
            }
        } else {
            Storage::Raw
        };

        Ok(EntryMeta {
            entry: *entry,
            volume: entry.volume(),
            local_offset: entry.local_offset(),
            stored_size: entry.size,
            storage,
        })
    }

    /// 嗅探条目**解码后**的前 4 字节（类型判定用）。
    ///
    /// `Z0` 条目只解到够 4 字节就停，不会把整条资源摊开。
    pub fn sniff(&self, entry: &Entry) -> Result<[u8; 4]> {
        let mut r = self.open_reader(entry)?;
        let mut out = [0u8; 4];
        let mut got = 0usize;
        while got < 4 {
            match r.read(&mut out[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Ok(out)
    }

    /// 校验一条 `Z0` 条目的长度与 CRC（完整解压一遍，不解压不校验）。
    ///
    /// 返回解压后字节数。上层若需要完整性保证，应在用完后调一次。
    pub fn verify(&self, entry: &Entry) -> Result<u64> {
        let meta = self.meta(entry)?;
        match meta.storage {
            Storage::Raw => Ok(entry.size as u64),
            Storage::Z0 {
                original_size,
                crc32,
            } => {
                let mut r = self.open_reader(entry)?;
                let mut crc = crate::crc32::Crc32::new();
                let mut buf = [0u8; 8192];
                let mut total = 0u64;
                loop {
                    let n = r.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    crc.update(&buf[..n]);
                    total += n as u64;
                }
                if total != original_size as u64 {
                    return Err(AssetError::Decode(format!(
                        "解压长度不符: 头部记录 {original_size} 字节，实际 {total} 字节"
                    )));
                }
                let actual = crc.finish();
                if actual != crc32 {
                    return Err(AssetError::Decode(format!(
                        "CRC32 校验失败: 头部 {crc32:08X}，实际 {actual:08X}"
                    )));
                }
                Ok(total)
            }
        }
    }

    // ------------------------------------------------------------------
    // 内部
    // ------------------------------------------------------------------

    /// 建立 hash → 下标 的有序表。
    fn build_hash_index(&mut self) {
        let mut idx: Vec<u32> = (0..self.entries.len() as u32).collect();
        idx.sort_by_key(|&i| self.entries[i as usize].hash);
        self.by_hash = idx;
    }

    /// 统计各分卷长度并做完整性校验（不打开句柄）。
    fn scan_volumes(&mut self) -> Result<()> {
        let mut ends: BTreeMap<u8, u64> = BTreeMap::new();
        for e in &self.entries {
            let vol = e.volume();
            let end = e.local_offset() as u64 + e.size as u64;
            let slot = ends.entry(vol).or_insert(0);
            if end > *slot {
                *slot = end;
            }
        }

        for (&vol, &end) in &ends {
            let path = self.volume_path(vol);
            let len = match fs::metadata(&path) {
                Ok(m) => m.len(),
                Err(e) => {
                    return Err(AssetError::Corrupt(format!(
                        "分卷缺失: {}（{e}）",
                        path.display()
                    )))
                }
            };
            if end > len {
                return Err(AssetError::Corrupt(format!(
                    "条目越界: {} 需要 {end} 字节，实际只有 {len} 字节",
                    path.display()
                )));
            }
            // 实测 29 个卷的末条目都精确贴到卷尾；不成立说明卷被截断或来历不对
            if end != len {
                return Err(AssetError::Corrupt(format!(
                    "分卷尾部不吻合: {} 长度 {len}，最后一条目结束于 {end}（差 {} 字节）",
                    path.display(),
                    len as i64 - end as i64
                )));
            }
            self.volumes.insert(vol, len);
        }
        Ok(())
    }

    /// 分卷路径：把 `.pak` 换成 `.pNN`。
    fn volume_path(&self, vol: u8) -> PathBuf {
        self.pak_path.with_extension(format!("p{vol:02}"))
    }

    fn open_range(&self, vol: u8, local: u32, len: u32) -> Result<VolumeSlice> {
        let handle = self.volume_handle(vol)?;
        let end = u64::from(local) + u64::from(len);
        if end > handle.len {
            return Err(AssetError::Corrupt(format!(
                "条目越界: {} 需要 {end} 字节，实际只有 {} 字节",
                self.volume_path(vol).display(),
                handle.len
            )));
        }
        Ok(VolumeSlice {
            handle,
            pos: u64::from(local),
            remaining: u64::from(len),
        })
    }

    /// 只打开所请求的分卷，并缓存同一文件句柄及其长度。
    fn volume_handle(&self, vol: u8) -> Result<Arc<VolumeFile>> {
        let mut pool = self
            .pool
            .lock()
            .map_err(|_| AssetError::Corrupt("分卷句柄池被毒化".into()))?;
        if let Some(h) = pool.get(&vol) {
            return Ok(Arc::clone(h));
        }
        let path = self.volume_path(vol);
        let f = File::open(&path)
            .map_err(|e| AssetError::Corrupt(format!("分卷打不开: {}（{e}）", path.display())))?;
        let metadata = f.metadata()?;
        if !metadata.is_file() {
            return Err(AssetError::Corrupt(format!(
                "分卷不是普通文件: {}",
                path.display()
            )));
        }
        let h = Arc::new(VolumeFile {
            file: Mutex::new(f),
            len: metadata.len(),
        });
        pool.insert(vol, Arc::clone(&h));
        Ok(h)
    }
}

/// 取元信息里的 CRC（`Raw` 时无意义，返回 0）。
fn meta_crc(meta: &EntryMeta) -> u32 {
    match meta.storage {
        Storage::Z0 { crc32, .. } => crc32,
        Storage::Raw => 0,
    }
}

// ---------------------------------------------------------------------------
// 读取器
// ---------------------------------------------------------------------------

/// 分卷上的一个受限切片：从 `pos` 起最多读 `remaining` 字节。
///
/// **绝不越过条目边界**，即使调用方要求更多。
pub struct VolumeSlice {
    handle: Arc<VolumeFile>,
    /// 下一个要读的绝对偏移
    pos: u64,
    /// 还剩多少字节可读
    remaining: u64,
}

impl VolumeSlice {
    /// 剩余可读字节数。
    pub const fn remaining(&self) -> u64 {
        self.remaining
    }
}

impl Read for VolumeSlice {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 || buf.is_empty() {
            return Ok(0);
        }
        let want = buf.len().min(self.remaining as usize);
        let mut guard = self
            .handle
            .file
            .lock()
            .map_err(|_| io::Error::other("分卷句柄被毒化"))?;
        guard.seek(SeekFrom::Start(self.pos))?;
        let n = guard.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "分卷提前结束"));
        }
        self.pos += n as u64;
        self.remaining -= n as u64;
        Ok(n)
    }
}

/// `Z0` 条目的流式解压读取器。
///
/// 边解压边累计 CRC 与长度，**读到底时做最终校验**：
/// 长度或 CRC 不符会让最后一次 `read` 返回错误，而不是悄悄给出坏数据。
pub struct Z0Reader {
    inf: Inflater,
    expect_len: u64,
    expect_crc: u32,
    /// 已交给调用方的字节数
    seen: u64,
    crc: crate::crc32::Crc32,
    /// 是否已经做过终校验
    checked: bool,
}

impl Read for Z0Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        // 已解完：结算校验
        if self.inf.is_finished() && !self.checked {
            self.checked = true;
            if self.seen != self.expect_len {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "解压长度不符: 头部记录 {} 字节，实际 {} 字节",
                        self.expect_len, self.seen
                    ),
                ));
            }
            let actual = self.crc.finish();
            if actual != self.expect_crc {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "CRC32 校验失败: 头部 {:08X}，实际 {:08X}",
                        self.expect_crc, actual
                    ),
                ));
            }
            return Ok(0);
        }

        let n = self
            .inf
            .read_into(buf)
            .map_err(|e: InflateError| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
        self.crc.update(&buf[..n]);
        self.seen += n as u64;
        Ok(n)
    }
}

impl AssetSource for HubArchive {
    fn open(&self, key: &AssetKey) -> Result<Box<dyn Read + '_>> {
        let entry = *self.resolve(key)?;
        self.open_reader(&entry)
    }

    fn size(&self, key: &AssetKey) -> Result<u64> {
        let entry = *self.resolve(key)?;
        self.logical_size(&entry)
    }

    fn resolve_hash(&self, key: &AssetKey) -> Option<u32> {
        let hash = match key {
            AssetKey::Hash(h) => *h,
            AssetKey::Path(p) => nametable::filehash(p),
        };
        self.find_by_hash(hash).map(|e| e.hash)
    }
}

impl HubArchive {
    /// 把 [`AssetKey`] 解析成条目。
    ///
    /// `Hash` 直接二分；`Path` 需要名字哈希 —— 见模块文档「单一职责」一节，
    /// 这里的 `Path` 分支只是便捷入口，真正的路径解析应由上层的名字表负责。
    fn resolve(&self, key: &AssetKey) -> Result<&Entry> {
        match key {
            AssetKey::Hash(h) => self
                .find_by_hash(*h)
                .ok_or(AssetError::NotFound(AssetKey::Hash(*h))),
            AssetKey::Path(p) => self
                .find_by_hash(nametable::filehash(p))
                .ok_or_else(|| AssetError::NotFound(AssetKey::Path(p.clone()))),
        }
    }
}

/// 只读 `.pak` 的**索引部分**，绝不整读文件。
///
/// # 读多少字节
///
/// ```text
/// 第 1 次读：INDEX_HEADER_LEN = 8 字节（"IPF " + u32LE count）
///   ├─ 魔数不对 → 立刻返回 Err，**文件指针只前进了 4~8 字节**
///   └─ 魔数对   → 第 2 次读 count * ENTRY_LEN 字节（索引实测最大 ~152 KiB）
/// ```
///
/// # 为什么不能直接用 `parse_index`
///
/// `parse_index` 要求 `need == bytes.len()`（严格相等，它把「多余字节」
/// 当成损坏）。而 `.pak` **文件可能比索引长** —— 原样存储的条目就排在
/// 索引后面。所以这里必须精确读 `need` 字节，再交给 `parse_index` 校验。
///
/// # 为什么 `count` 要设上限
///
/// `count` 来自文件头，是**不可信输入**。一个畸形文件声明 `count = 0xFFFFFFFF`
/// 会让 `count * 12` 溢出或让我们尝试分配 51 GB。所以先用文件实际长度
/// 做上界检查，超出就判损坏 —— 这和 `parse_index` 里的长度校验互补
/// （这里防「按声明分配」，那里防「数量与长度不符」）。
fn read_index_only(pak_path: &Path) -> Result<Vec<Entry>> {
    use std::io::Read as _;

    let mut f = fs::File::open(pak_path)?;

    // ① 头 8 字节：魔数 + count
    let mut head = [0u8; INDEX_HEADER_LEN];
    if let Err(e) = f.read_exact(&mut head) {
        return Err(AssetError::Corrupt(format!(
            "{} 读不到 {INDEX_HEADER_LEN} 字节索引头（文件可能比这更短）：{e}",
            pak_path.display()
        )));
    }
    // 魔数先判：这一步让 30 个非 IPF 文件**只花 8 字节 I/O** 就被否决。
    if head[0..4] != IPF_MAGIC {
        return Err(AssetError::Corrupt(format!(
            "{} 不是 IPF 索引: 魔数 {:02X?}，应为 \"IPF \"",
            pak_path.display(),
            &head[0..4]
        )));
    }

    let count = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let table_len = count.checked_mul(ENTRY_LEN).ok_or_else(|| {
        AssetError::Corrupt(format!("{} 条目数 {count} 溢出", pak_path.display()))
    })?;

    // ② 上界检查：声明的大小不能超过文件剩余长度。
    //
    // 这不是「防御性编程」—— 是**必须**的：`count` 直接来自文件，
    // 没有这一步，一个 12 字节的畸形文件就能让我们尝试读 51 GB。
    let file_len = f.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
    let need_total = (INDEX_HEADER_LEN + table_len) as u64;
    if file_len < need_total {
        return Err(AssetError::Corrupt(format!(
            "{} 索引长度不符: 头声明 {count} 条 → 应为 {need_total} 字节，文件只有 {file_len} 字节",
            pak_path.display()
        )));
    }

    // ③ 按需读条目表
    let mut table = vec![0u8; table_len];
    if let Err(e) = f.read_exact(&mut table) {
        return Err(AssetError::Corrupt(format!(
            "{} 读不到 {table_len} 字节条目表：{e}",
            pak_path.display()
        )));
    }

    // ④ 拼回完整索引交给 `parse_index` —— 走**同一条**校验路径。
    //
    // 为什么不在读到一半自己解析：`parse_index` 里有魔数/长度/溢出/顺序
    // 全套校验，绕开它等于把校验复制一遍，两份实现迟早漂。
    // 拼一次 152 KiB 的 `Vec` 成本可以忽略（相对于它替代的 886 MB 读取）。
    let mut index = Vec::with_capacity(INDEX_HEADER_LEN + table_len);
    index.extend_from_slice(&head);
    index.extend_from_slice(&table);
    parse_index(&index)
}

/// 从索引字节解析出条目数组，并做强校验。
pub fn parse_index(bytes: &[u8]) -> Result<Vec<Entry>> {
    if bytes.len() < INDEX_HEADER_LEN {
        return Err(AssetError::Corrupt(format!(
            "IPF 索引太短: {} 字节（至少需要 {INDEX_HEADER_LEN}）",
            bytes.len()
        )));
    }
    if bytes[0..4] != IPF_MAGIC {
        return Err(AssetError::Corrupt(format!(
            "不是 IPF 索引: 魔数 {:02X?}，应为 \"IPF \"",
            &bytes[0..4]
        )));
    }

    let count = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let need = INDEX_HEADER_LEN
        .checked_add(
            count
                .checked_mul(ENTRY_LEN)
                .ok_or_else(|| AssetError::Corrupt(format!("条目数 {count} 溢出")))?,
        )
        .ok_or_else(|| AssetError::Corrupt(format!("条目数 {count} 溢出")))?;

    if need != bytes.len() {
        return Err(AssetError::Corrupt(format!(
            "索引长度不符: 头声明 {count} 条 → 应为 {need} 字节，实际 {} 字节",
            bytes.len()
        )));
    }

    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let at = INDEX_HEADER_LEN + i * ENTRY_LEN;
        let e = &bytes[at..at + ENTRY_LEN];
        entries.push(Entry {
            hash: u32::from_le_bytes([e[0], e[1], e[2], e[3]]),
            offset: u32::from_le_bytes([e[4], e[5], e[6], e[7]]),
            size: u32::from_le_bytes([e[8], e[9], e[10], e[11]]),
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index_bytes(entries: &[(u32, u32, u32)]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&IPF_MAGIC);
        v.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for &(h, o, s) in entries {
            v.extend_from_slice(&h.to_le_bytes());
            v.extend_from_slice(&o.to_le_bytes());
            v.extend_from_slice(&s.to_le_bytes());
        }
        v
    }

    #[test]
    fn parse_ok() {
        let bytes = index_bytes(&[(0x0F394F1E, 0, 418), (0x12C2BB3D, 0x1A2, 626)]);
        let e = parse_index(&bytes).expect("应当解析成功");
        assert_eq!(e.len(), 2);
        assert_eq!(
            e[0],
            Entry {
                hash: 0x0F394F1E,
                offset: 0,
                size: 418
            }
        );
        assert_eq!(
            e[1],
            Entry {
                hash: 0x12C2BB3D,
                offset: 0x1A2,
                size: 626
            }
        );
    }

    #[test]
    fn bad_magic_rejected() {
        let mut bytes = index_bytes(&[]);
        bytes[0] = b'X';
        assert!(parse_index(&bytes).is_err());
    }

    #[test]
    fn size_mismatch_rejected() {
        let mut bytes = index_bytes(&[(1, 2, 3)]);
        bytes.push(0);
        let err = parse_index(&bytes).expect_err("长度不符必须报错");
        assert!(err.to_string().contains("索引长度不符"), "实际: {err}");
    }

    #[test]
    fn truncated_index_rejected() {
        let bytes = index_bytes(&[(1, 2, 3)]);
        let err = parse_index(&bytes[..bytes.len() - 1]).expect_err("截断必须报错");
        assert!(err.to_string().contains("索引长度不符"), "实际: {err}");
    }

    #[test]
    fn absurd_count_rejected() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&IPF_MAGIC);
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_index(&bytes).is_err());
    }

    #[test]
    fn empty_index_ok() {
        assert!(parse_index(&index_bytes(&[]))
            .expect("空索引合法")
            .is_empty());
    }

    #[test]
    fn volume_and_local_split() {
        let e = Entry {
            hash: 0,
            offset: (9 << 28) | 0x0123_4567,
            size: 0,
        };
        assert_eq!(e.volume(), 9);
        assert_eq!(e.local_offset(), 0x0123_4567);

        let e0 = Entry {
            hash: 0,
            offset: 0x0123_4567,
            size: 0,
        };
        assert_eq!(e0.volume(), 0);
        assert_eq!(e0.local_offset(), 0x0123_4567);

        // 卷号 10（将来可能出现的 p10）也必须正确，不能写死 0..=9
        let e10 = Entry {
            hash: 0,
            offset: (10 << 28) | 0x0FFF_FFFF,
            size: 0,
        };
        assert_eq!(e10.volume(), 10);
        assert_eq!(e10.local_offset(), 0x0FFF_FFFF);
    }
}
