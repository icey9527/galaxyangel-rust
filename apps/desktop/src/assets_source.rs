//! 资源访问统一入口。
//!
//! # 为什么需要这一层
//!
//! `asset-source` 定义了 [`AssetSource`] trait，`fmt-hub` 的 [`HubArchive`] 实现了它。
//! 但 `desktop` 里的代码曾经**直接调 `HubArchive::open`**，绕过 trait —— 共 6 处
//! （`assets.rs:81`、`assets.rs:95`、`ui_layout.rs:261`、`:318`、`:383`、`:465`）。
//! 那样做有两个后果：
//!
//! 1. **将来做 mod 时装不进覆盖层**。mod 的核心需求是「先查 mod 目录，没有再查原版」，
//!    这必须发生在 `AssetSource` 这一层。硬编码 `HubArchive::open` 就等于关死了这扇门。
//! 2. **测试不好替身**。想用假数据跑测试得先造一个 `HubArchive`。
//!
//! 所以这里把所有资源访问收敛成 [`Assets`]，它内部持有
//! `Vec<Box<dyn AssetSource>>`（现在只有一层：原版容器；将来可以插 mod 覆盖层）。
//!
//! # 用法
//!
//! ```no_run
//! # use crate::assets_source::Assets;
//! let a = Assets::open_default()?;
//! let script = a.read_hash(0x355D_C77C)?;          // 按 hash
//! let tex = a.read_path("pawwin.t32")?;            // 按路径
//! # Ok::<(), String>(())
//! ```
//!
//! `desktop` 是 binary crate（没有 `lib.rs`），所以文档示例用 `crate::` 路径。
//!
//! # Mod 支持（未来）
//!
//! 只需要在 [`Assets::sources`] 里**插入**一个 mod 目录实现（优先级更高），
//! 其他代码一行都不用改。约定见 `docs/23-可维护性与扩展性.md` §5。

use std::io::Read;
use std::path::{Path, PathBuf};

use asset_source::{AssetError, AssetKey, AssetSource};
use fmt_hub::HubArchive;

/// 资源访问的统一入口。
///
/// 内部是**有序的** source 链：按顺序试，第一个成功的返回。
/// 现在只有一层（原版容器），将来加 mod 时往前插即可。
pub struct Assets {
    /// 资源来源，按优先级从高到低。
    sources: Vec<Box<dyn AssetSource>>,
    /// 数据目录（用于诊断信息）。
    #[allow(dead_code, reason = "诊断接口，供未来的报错信息与 mod 路径解析使用")]
    dir: PathBuf,
}

impl Assets {
    /// 打开默认数据目录下的所有容器。
    ///
    /// 容器编号 `0..=N` 会依次尝试，打不开的跳过
    /// （原版数据不一定每个编号都存在）。
    pub fn open_default() -> Result<Self, String> {
        Self::open_dir(&fmt_hub::data_dir())
    }

    /// 打开指定目录下的容器。
    ///
    /// # 语义（不许变）
    ///
    /// 「打开 `dir` 下**所有**能打开的容器，按编号升序」。
    /// 打不开的编号（文件不存在 / 不是 IPF）**跳过，不报错**。
    /// 一个都打不开才返回 `Err`。
    ///
    /// 这是公开 API，测试和 mod 都在用；实现方式变过几轮，语义没变。
    ///
    /// # 为什么要先扫目录（`docs/82` §3.3）
    ///
    /// 改动前是 `for id in 0..=200 { HubArchive::open(dir, id) }` ——
    /// 无脑试 201 个编号。实测数据目录里只有 **42 个** `.pak`，
    /// 其中只有 **12 个**是真 IPF 容器，所以：
    ///
    /// * **159 次**打开的是一**不存在的文件** ⇒ Windows 上每次 ENOENT
    ///   路径查找固定要 **3.2 ms**（已用纯 `std::fs::File::open` 对照实验
    ///   证明是文件系统成本，与我们的代码无关）⇒ **小计 557 ms**
    /// * **30 次**打开的是**影片/加密资源**（`gadat100+`，合计 886.8 MB），
    ///   改动前 `open_pak` 会 `fs::read` 整个文件才发现魔数不对
    ///   ⇒ **小计 729 ms**、峰值 RSS 多背 144.7 MB
    ///
    /// 合计一次 `open_default()` ≈ **1.3 秒**。
    ///
    /// 现在先 `read_dir` 扫一次（约 1 ms）拿到**真实存在的编号**，
    /// 只试那些 —— 159 次 ENOENT 直接消失。
    /// 剩下的 30 个非 IPF 文件由 `open_pak` 用「只读 8 字节魔数」否决
    /// （见 [`fmt_hub::HubArchive::open_pak`] 的文档）。
    /// 分卷和条目范围按需检查，单个损坏条目不会隐藏整个容器。
    pub fn open_dir(dir: &Path) -> Result<Self, String> {
        let mut sources: Vec<Box<dyn AssetSource>> = Vec::new();
        // 编号 0 是表容器（ga_base.tbl / Adv.tbl / map.tbl 都在里面），
        // 编号 1.. 是数据容器。全部塞进同一条链，靠 hash 找。
        //
        // 只试**目录里真实存在**的编号，并且按编号升序（BTreeSet 保证）。
        // 升序很重要：同一 hash 出现在多个容器时，先打开的那个优先，
        // 顺序变了会改变解析结果。
        for id in container_numbers(dir) {
            if let Ok(arch) = HubArchive::open_lazy(dir, id) {
                sources.push(Box::new(arch));
            }
        }
        if sources.is_empty() {
            return Err(format!(
                "{} 下一个容器都打不开。用环境变量 GA_DAT_DIR 指向资源目录。",
                dir.display()
            ));
        }
        Ok(Self {
            sources,
            dir: dir.to_path_buf(),
        })
    }
}

/// 扫目录，返回**真实存在**的容器编号（升序）。
///
/// # 只认 `gadatNNN.pak`
///
/// 数据目录里同时存在两类文件：
///
/// ```text
/// gadat001.pak   ← 索引文件，**这个**才是容器入口
/// gadat001.p00   ← 分卷数据，由 .pak 内部指向，**不是**容器
/// ```
///
/// 把 `.p00` 也当成容器会得到错误编号（同一个 NNN 被打开两次），
/// 所以这里只匹配 `.pak` 后缀，且前缀严格是 `gadat` + **纯数字**。
///
/// 大小写不敏感：数据里有 `Dat\gadat010.pak` 这种大写开头的路径写法
/// （`docs/82` §3 的前缀表），文件名本身实测是小写，但 Windows 文件系统
/// 不区分大小写，所以这里也不区分。
///
/// # 为什么返回 `BTreeSet` 而不是 `Vec`
///
/// 目录遍历顺序**不保证**，而容器顺序会影响「同一 hash 谁优先」的结果。
/// 用 `BTreeSet` 既去重（理论上不该有重复，但没必要依赖这一点）
/// 又保证升序 —— 和改动前 `0..=200` 的升序行为**逐项一致**。
fn container_numbers(dir: &Path) -> std::collections::BTreeSet<u32> {
    let mut out = std::collections::BTreeSet::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if let Some(id) = parse_container_number(name) {
            out.insert(id);
        }
    }
    out
}

/// 从文件名解析容器编号：`gadat001.pak` → `Some(1)`。
///
/// 不匹配的一律 `None`（包括 `gadat001.p00`、`gadat.pak`、`gadatabc.pak`）。
///
/// 单独抽成函数是为了能被测试直接钉住 —— 这条规则出错会让整个资源链
/// 静默少一层，症状是「某个资源突然找不到」，很难反查到文件名解析上。
fn parse_container_number(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let rest = lower.strip_prefix("gadat")?;
    let digits = rest.strip_suffix(".pak")?;
    // 只认纯数字：`strip_suffix` 之后还残留 `.p00` 之类就说明不是容器。
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

impl Assets {
    /// 数据目录。
    #[allow(dead_code, reason = "诊断接口，供未来的报错信息与 mod 路径解析使用")]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// 已加载的容器层数。
    #[allow(dead_code, reason = "诊断接口；测试里已用")]
    pub fn layer_count(&self) -> usize {
        self.sources.len()
    }

    /// 按路径读一个资源的全部字节（脚本、配置等中小文件）。
    ///
    /// 会依次问每一层 source，第一个能打开就返回。
    #[allow(
        dead_code,
        reason = "统一入口的另一半；脚本目前按 hash 读，贴图迁移后启用"
    )]
    pub fn read_path(&self, path: &str) -> Result<Vec<u8>, String> {
        let key = AssetKey::Path(path.to_string());
        self.read_key(&key)
    }

    /// 按路径只读资源的**前 `max` 字节**（docs/170）。
    ///
    /// 只给「只要文件头」的调用方用（`MapScene::open` 的 `fmt_image::Header::parse`）。
    /// 仍走各 source 的 `AssetSource::open(key)` 流式读取器，只是先 `take(max)`：
    /// * `Z0` 条目：`HubArchive::open_reader` 返回流式解压器 `Z0Reader`，`Inflater::read_into`
    ///   按需只解出调用方要的字节数，**不为前缀解完整条条目**（压缩载荷本身仍由
    ///   `open_reader` 整块读入——那是压缩后大小，不是解压后的像素大小）；
    /// * 原样（`Raw`）条目：`VolumeSlice` 只从分卷读 `max` 字节。
    ///
    /// 语义：
    /// * 返回 `min(max, 资源解压后长度)` 字节；`max == 0` 返回空 `Vec`；
    /// * 找不到资源 / `open` 失败的报错文案与 [`Self::read_path`] 相同（同样的 source 链、
    ///   同样的 `last_err` 规则）；
    /// * 因为没读到底，`Z0Reader` 的终校验（长度 / CRC32）**不会**触发——损坏条目的
    ///   前缀可能仍能读出；调用方只应把它用于容忍截断的头解析，并在解析失败时回退到
    ///   [`Self::read_path`] 拿逐字一致的失败语义。
    pub fn read_path_prefix(&self, path: &str, max: usize) -> Result<Vec<u8>, String> {
        let key = AssetKey::Path(path.to_string());
        let mut last_err = None;
        for src in &self.sources {
            match src.open(&key) {
                Ok(reader) => {
                    let mut limited = reader.take(max as u64);
                    let mut buf = Vec::new();
                    if let Err(e) = limited.read_to_end(&mut buf) {
                        // 与 `read_key` 的整读失败文案一致（`{key:?}` 同型）。
                        last_err = Some(format!("读取 {key:?} 失败：{e}"));
                        continue;
                    }
                    return Ok(buf);
                }
                Err(AssetError::NotFound(_)) => continue,
                Err(e) => last_err = Some(e.to_string()),
            }
        }
        Err(last_err.unwrap_or_else(|| AssetError::NotFound(key.clone()).to_string()))
    }

    /// 按 hash 读一个资源的全部字节。
    pub fn read_hash(&self, hash: u32) -> Result<Vec<u8>, String> {
        let key = AssetKey::Hash(hash);
        self.read_key(&key)
    }

    /// 按 key 读（内部实现）。
    fn read_key(&self, key: &AssetKey) -> Result<Vec<u8>, String> {
        let mut last_err = None;
        for src in &self.sources {
            match src.open(key) {
                Ok(mut r) => {
                    let mut buf = Vec::new();
                    if let Err(e) = r.read_to_end(&mut buf) {
                        last_err = Some(format!("读取 {key:?} 失败：{e}"));
                        continue;
                    }
                    return Ok(buf);
                }
                Err(AssetError::NotFound(_)) => continue,
                Err(e) => last_err = Some(e.to_string()),
            }
        }
        Err(last_err.unwrap_or_else(|| AssetError::NotFound(key.clone()).to_string()))
    }

    /// 资源是否存在（任一层有就算有）。
    #[allow(dead_code, reason = "mod 覆盖层判定要用")]
    pub fn contains(&self, key: &AssetKey) -> bool {
        self.sources.iter().any(|s| s.contains(key))
    }

    /// 资源解压后大小（任一层能回答就行）。
    #[allow(dead_code, reason = "流式读取要在打开前分配缓冲，届时要用")]
    pub fn size(&self, key: &AssetKey) -> Option<u64> {
        self.sources.iter().find_map(|s| s.size(key).ok())
    }

    /// 读出 `ga_base.tbl` 并解析成资源索引。
    ///
    /// # 为什么走 Assets 而不是直接开容器
    ///
    /// `ga_base.tbl` 是**资源索引表本身**，将来做 mod 时它必须能被替换
    /// （mod 想加新资源就得改这张表）。所以它也必须经过 `AssetSource` 链。
    #[allow(
        dead_code,
        reason = "各模式迁移到「从表查路径」时会用；现在只有测试调用"
    )]
    pub fn resource_index(&self) -> Result<crate::resource_index::ResourceIndex, String> {
        let bytes = self.read_path("ga_base.tbl")?;
        crate::resource_index::ResourceIndex::parse(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_default_dir_or_skips() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return;
        }
        let Ok(a) = Assets::open_default() else {
            return;
        };
        assert!(a.layer_count() > 0, "至少应打开一个容器");
    }

    #[test]
    fn reads_a_known_table() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return;
        }
        let Ok(a) = Assets::open_default() else {
            return;
        };
        // ga_base.tbl 是启动入口，一定存在
        let bytes = a.read_path("ga_base.tbl").expect("ga_base.tbl 应可读");
        assert!(!bytes.is_empty(), "ga_base.tbl 不应为空");
    }

    #[test]
    fn missing_resource_is_an_error_not_a_panic() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return;
        }
        let Ok(a) = Assets::open_default() else {
            return;
        };
        assert!(a.read_path("definitely_not_here_xyz.bin").is_err());
    }

    /// 端到端：`Assets` → `ga_base.tbl` → 资源索引 → 查到真实路径。
    ///
    /// 这是「资源系统走原版索引」的最小验证。
    #[test]
    fn resource_index_is_reachable_through_assets() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return;
        }
        let Ok(a) = Assets::open_default() else {
            return;
        };
        let Ok(idx) = a.resource_index() else {
            panic!("ga_base.tbl 应能通过 Assets 读到并解析");
        };
        // 脚本容器
        let sce = idx.scenario_root().expect("BASE.SCENARIO 应存在");
        assert_eq!(sce.pak(), Some("gadat001.pak"));
        // ADV 窗口表（32 位那套）
        let adv = idx.adv_table().expect("TEX32.ADV 应存在");
        assert_eq!(adv.entry(), Some("Adv.tbl"));
        // 标题菜单表（负责人想做的菜单要用它）
        let title = idx.title_table().expect("TEX32.TITLE 应存在");
        assert_eq!(title.entry(), Some("title.tbl"));
        // 菜单表
        let menu = idx.menu_table().expect("TEX32.MENU 应存在");
        assert_eq!(menu.entry(), Some("Menu.tbl"));
    }

    // ══════════════════════════════════════════════════════════════════
    // 容器编号扫描（性能优化，见 `docs/82` §3.3）
    //
    // 这组测试钉住的是 `open_dir` 从「无脑试 0..=200」改成
    // 「先 read_dir 扫真实编号」之后的**文件名解析规则**。
    // 规则错会让整个资源链静默少一层（症状是「某资源突然找不到」），
    // 所以单独拿出来测，而不是只靠集成测试覆盖。
    // ══════════════════════════════════════════════════════════════════

    #[test]
    fn container_number_parses_only_pak() {
        // 正常形态
        assert_eq!(super::parse_container_number("gadat001.pak"), Some(1));
        assert_eq!(super::parse_container_number("gadat000.pak"), Some(0));
        assert_eq!(super::parse_container_number("gadat132.pak"), Some(132));
        // 大小写不敏感（Windows 文件系统语义）
        assert_eq!(super::parse_container_number("GADAT010.PAK"), Some(10));
        assert_eq!(super::parse_container_number("Gadat010.Pak"), Some(10));
    }

    #[test]
    fn container_number_rejects_volume_files() {
        // ⚠ 这一条最重要：`.p00` 是**分卷数据**，不是容器。
        // 把它当容器会让同一个 NNN 被打开两次，且打开的是错误内容。
        assert_eq!(super::parse_container_number("gadat001.p00"), None);
        assert_eq!(super::parse_container_number("gadat001.p01"), None);
        // 其它非容器形态
        assert_eq!(super::parse_container_number("gadat.pak"), None);
        assert_eq!(super::parse_container_number("gadatabc.pak"), None);
        assert_eq!(super::parse_container_number("gadat00x.pak"), None);
        assert_eq!(super::parse_container_number("ga_base.tbl"), None);
        assert_eq!(super::parse_container_number("Adv.tbl"), None);
        assert_eq!(super::parse_container_number("gadat001.pak.bak"), None);
        assert_eq!(super::parse_container_number("xgadat001.pak"), None);
    }

    #[test]
    fn container_numbers_on_missing_dir_is_empty() {
        // 目录不存在时不 panic，返回空集合 ——
        // 由 `open_dir` 据此报「一个容器都打不开」。
        let missing = std::path::Path::new(r"Z:\绝对不存在的目录\GA_test");
        assert!(super::container_numbers(missing).is_empty());
    }

    /// **空目录（一个 `.pak` 都没有）→ `open_dir` 必须返回 `Err`**。
    ///
    /// 这是 Lead 点名的约束 1：语义不变。改动前（试 0..=200）和
    /// 改动后（先扫目录）都必须这样。
    #[test]
    fn open_dir_with_no_containers_is_error() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test_tmp").join(format!("empty_{}_{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::create_dir_all(&dir);
        // 确保目录里真的没有 gadatNNN.pak（可能有别的测试残留，清掉）
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.starts_with("gadat") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let r = super::Assets::open_dir(&dir);
        assert!(r.is_err(), "空目录必须返回 Err（语义与改动前一致）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **目录里混有非 IPF 的 `.pak` → 跳过它们，不报错**。
    ///
    /// 这是 Lead 点名的约束 2。构造方式：往临时目录放两个文件
    /// —— 一个是假的「影片」（内容不是 IPF），一个是真的小 IPF 容器。
    /// 期望：打开成功，且只加载了那 1 个真容器。
    #[test]
    fn open_dir_skips_non_ipf_pak() {
        // 用**唯一**目录名：并行跑测试时共用一个名字会互相删文件，
        // 而且上一次失败残留的目录会让 `remove_dir_all` 报权限错。
        //
        // 故意**不用** `std::env::temp_dir()`：本机 `%TEMP%` 建目录会被
        // 拒绝访问（沙箱/ACL 限制），而 `target/` 是我们一定写得进去的地方，
        // 也符合「临时产物一律放 target/」的项目约定。
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test_tmp")
            .join(format!("mixed_{}_{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建临时目录");

        // ① 假影片：`gadat100.pak`，内容是 MPEG pack start code
        std::fs::write(dir.join("gadat100.pak"), [0x00u8, 0x00, 0x01, 0xBA, 0xFF, 0xFF])
            .expect("写假影片");

        // ② 真 IPF：`gadat000.pak`，0 条目的合法索引（8 字节）
        let mut ipf = Vec::new();
        ipf.extend_from_slice(b"IPF ");
        ipf.extend_from_slice(&0u32.to_le_bytes()); // count = 0
        std::fs::write(dir.join("gadat000.pak"), &ipf).expect("写真 IPF");

        let r = super::Assets::open_dir(&dir).expect("混有非 IPF 时仍应成功（跳过即可）");
        assert_eq!(r.layer_count(), 1, "只应加载那 1 个真 IPF 容器");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_hash_keeps_intact_entries_in_a_short_volume() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test_tmp")
            .join(format!(
                "short_volume_{}_{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
        std::fs::create_dir_all(&dir).unwrap();

        let mut index = b"IPF ".to_vec();
        for word in [2u32, 1, 0, 4, 2, 4, 4] {
            index.extend_from_slice(&word.to_le_bytes());
        }
        std::fs::write(dir.join("gadat030.pak"), index).unwrap();
        std::fs::write(dir.join("gadat030.p00"), b"dataxx").unwrap();
        std::fs::write(dir.join("gadat031.pak"), b"IPF \0\0\0\0").unwrap();

        let strict = HubArchive::open(&dir, 30);
        let assets = Assets::open_dir(&dir).unwrap();
        let intact = assets.read_hash(1);
        let truncated = assets.read_hash(2);
        let truncated_size = assets.size(&AssetKey::Hash(2));
        drop(assets);
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(strict.is_err());
        assert_eq!(intact.unwrap(), b"data");
        assert!(truncated.unwrap_err().contains("gadat030.p00"));
        assert_eq!(truncated_size, None);
    }

    /// **大非 IPF 文件必须被 8 字节否决，不能整读**。
    ///
    /// 这是本次优化的核心收益（`docs/82` §3.1）：`gadat132.pak` 有 144.7 MB，
    /// 改动前 `fs::read` 全读（实测几百 ms + 峰值 RSS 背 144.7 MB），
    /// 改动后只读 8 字节魔数就返回 `Err`。
    ///
    /// 用**真实数据**测（存在才跑）：断言 `open_pak` 失败，且耗时在微秒级 ——
    /// 若哪天有人把 `fs::read` 改回来，这条会因耗时暴涨而失败。
    #[test]
    fn large_non_ipf_pak_is_rejected_without_full_read() {
        let dir = fmt_hub::data_dir();
        let big = dir.join("gadat132.pak");
        if !big.exists() {
            // 没有真实数据的机器上跳过（不在 CI 里制造假绿）。
            return;
        }
        let size = std::fs::metadata(&big).map(|m| m.len()).unwrap_or(0);
        let t = std::time::Instant::now();
        let r = fmt_hub::HubArchive::open_pak(&big);
        let us = t.elapsed().as_secs_f64() * 1e6;
        assert!(r.is_err(), "gadat132.pak 不是 IPF，必须返回 Err");
        // 全读 144.7 MB 至少要几万微秒；只读 8 字节实测 ~20 us。
        // 阈值取 5000 us（5 ms）—— 比实测高 250 倍，只拦「整读」这种量级回归。
        assert!(
            us < 5000.0,
            "open_pak 对 {:.1} MB 的非 IPF 文件耗时 {us:.0} us，\
             疑似又整读文件了（改动后应 ~20 us）",
            size as f64 / 1024.0 / 1024.0
        );
    }

    /// docs/170：`read_path_prefix(path, max)` 必须与 `read_path` 的前 `max` 字节逐字一致；
    /// `max` 大于资源长度时返回全长；`max == 0` 返回空；缺失路径的错误文案与 `read_path` 相同。
    #[test]
    fn read_path_prefix_matches_full_read_head_and_missing_error() {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return;
        }
        let Ok(a) = Assets::open_default() else {
            return;
        };
        // map.tbl（小表）、PMBASE.TBM（16bpp 底图）、pveff00.t32（960×128）：都真实存在。
        for (name, max) in [("map.tbl", 512usize), ("PMBASE.TBM", 64), ("pveff00.t32", 37)] {
            let full = a.read_path(name).unwrap_or_else(|e| panic!("{name} 应可读：{e}"));
            let pref = a
                .read_path_prefix(name, max)
                .unwrap_or_else(|e| panic!("{name} 前缀应可读：{e}"));
            assert_eq!(pref.len(), max.min(full.len()), "{name}: 前缀长度 = min(max, 全长)");
            assert_eq!(pref, &full[..pref.len()], "{name}: 前缀必须等于 read_path 的前 max 字节");
            let whole = a
                .read_path_prefix(name, full.len() + 100)
                .unwrap_or_else(|e| panic!("{name} max>len 应返回全长：{e}"));
            assert_eq!(whole, full, "{name}: max 大于文件长 → 返回完整字节");
            assert!(a.read_path_prefix(name, 0).expect("max=0").is_empty(), "{name}: max=0 → 空");
        }
        let missing = "definitely_not_here_xyz.bin";
        let full_err = a.read_path(missing).expect_err("缺失资源 read_path 必须 Err");
        let pref_err = a.read_path_prefix(missing, 64).expect_err("缺失资源前缀也必须 Err");
        assert_eq!(pref_err, full_err, "缺失路径的报错文案必须与 read_path 逐字一致");
    }
}
