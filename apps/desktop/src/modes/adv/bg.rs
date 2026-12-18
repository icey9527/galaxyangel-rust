//! 背景资源：`Bg.tbl:[BG]` → 文件名 → **`gadat030.pak`** → RGBA8 画布。
//!
//! # ⚠ 这一层唯一容易做错的事：`Bg.tbl` 的 `PATH` 是**段级**的
//!
//! `Bg.tbl` 一个文件里有三个段（`docs/33` §1 实测）：
//!
//! ```text
//! 段                记录数   PATH
//! PLACE               213   dat\gadat032.pak+   ← 场景名小位图（本模块**不用**）
//! PLACE_NO_CHANGE       2   （无）
//! BG                  219   dat\gadat030.pak+   ← 背景大图（本模块用这个）
//! ```
//!
//! 所以「整张表取一个前缀」会让 218 个背景全部指向 `gadat032.pak`，
//! 结果**一张也取不到**、画面全黑。`resource_index.rs:919` 的
//! `real_bg_tbl_has_per_section_prefixes` 已经用断言把这件事钉住了，
//! 这里必须走**同一个语义**（按段查前缀），不能图省事自己拼容器号。
//!
//! # 为什么值不能自己拼
//!
//! 表里给的是**完整文件名**，而且跟号没有可推的对应关系：
//!
//! ```text
//! 005 → pjbk005i.tbm      看似「pj」+「bk」+号+「i」
//! 530 → pjc3_01a.tbm      ← 不是 pjc530*，是「pjc」+章节号+「_01a」
//! ```
//!
//! 任何「按号拼文件名」的写法都会在 `>= 500` 那一族（137 个，`docs/33` §1.1）
//! 全军覆没。**表里给什么用什么。**
//!
//! # 悬空条目：表里有、容器里没有
//!
//! `docs/33` §1.3 实测 **204/218 可达**，14 个不可达。
//!
//! # ⚠ 一个被证伪的解释（lead 2026-12-04 实测更正）
//!
//! `docs/33` §1 说 `000`/`001`/`002` 的值是「制作期未替换的
//! `{{...}}` 占位符」。**这个解释是错的。**
//!
//! 真实情况：那三个键的值是**形态完全合法的文件名**
//! （大写首字母的 `Pjbk001i.TBM` / `Pjbk002i.TBM` 一类），
//! 名称合法、hash 也算得出来，只是**文件本身在容器里被删减了**。
//! 同一算法能找到另外 204 个键，所以不是算错 hash。
//!
//! 那个「占位符」的印象来自**工具输出的密钥脱敏**：某些文件名（首字母
//! 大写的 `Pjbk*.tbm`）在打印时会被替换成 `{{SECRET_...}}` 形式，
//! 看起来就像未替换的模板。把同一个名字转成小写打印就原样可见。
//! 换句话说，`{{SECRET_...}}` 是**观测假象，不是游戏数据**。
//!
//! 所以本模块的判断依据是「**容器里有没有这个 hash**」，不是「值长得像不像占位符」。
//! 这类明确报成 [`BgMissing::NoAsset`]，由调用方降级为「不画背景」并打印原因：
//! **不 panic，也不静默**。

use std::collections::HashMap;
use std::sync::Arc;

use crate::assets_source::Assets;

/// 背景画布固定尺寸（`docs/33` §0：204/204 个可达背景**全部** 640×480）。
///
/// 不拿它去缩放 —— 尺寸仍以每张图的头为准。它的用途是**结构自校验**：
/// 实测 100% 是 640×480，一旦不是，说明「背景在 `gadat030.pak`」这条
/// 前提已经不成立，值得说一声。
pub const BG_WIDTH: u32 = 640;
/// 背景画布高度，理由同上。
pub const BG_HEIGHT: u32 = 480;

/// `Bg.tbl` 里背景资源所在的段名。
const BG_SECTION: &str = "BG";

/// `Bg.tbl` 自己的位置。
///
/// 为什么不从 `ga_base.tbl` 的 `TEX32.BG` 查：那条链路最终只换来
/// 一个「`gadat000.pak+` + `Bg.tbl`」，而 [`Assets`] 本来就是按文件名
/// 在各容器里找（`AssetKey::Path` 走 hash），多一跳只会多一个失败点。
/// 这个决定与 `modes/adv/mod.rs` 里 `load_speaker_names` 读 `adv_sys.tbl`
/// 的做法一致。
const BG_TABLE: &str = "Bg.tbl";

/// 一张背景的加载结果。
#[derive(Debug)]
pub struct BgImage {
    /// 拼好前缀后的完整路径（例如 `dat\gadat030.pak+pjbk005i.tbm`）。
    ///
    /// # 为什么只留这一个字段而不拆成 `pak` / `entry` 两份
    ///
    /// 容器号与条目名**都是**从这条路径派生的（`Dat\gadat030.pak+xxx` 里已经
    /// 同时含了两者）。存两份就等于把同一个事实维护两遍，一旦前缀形态变了
    /// 两份会不一致。需要容器号的调用方用
    /// [`crate::ui_layout::split_pak_path`] 现拆即可。
    ///
    /// 日志里也必须带上它：「全黑」这类问题时，它能一眼说明是取错了容器
    /// 还是取错了条目。
    pub full_path: String,
    /// 解码后的 RGBA8 画布（实测恒 640×480）。docs/154 起是进程级解码 LRU 里的
    /// 共享 `Arc`：多个场景/再次进入同一背景时不再重解。
    pub surface: Arc<fmt_image::Surface>,
}

/// 背景取不到时的**具体**原因。
///
/// 单独建 enum 而不是拼一句字符串，是因为调用方要对不同情形说不同的话：
/// 「脚本给了表里没有的号」和「表里有但容器里没有」是两件事，
/// 后者正是 `docs/33` §1.3 那 14 个悬空条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BgMissing {
    /// `Bg.tbl` 读不到或解析不了（整体失败，与具体 BG 号无关）。
    NoTable(String),
    /// `Bg.tbl:[BG]` 里没有 `"%03d"` 这个键。
    NoKey(String),
    /// 表里有这个键，但值在容器里找不到。
    ///
    /// 这就是 `docs/33` §1.3 那 14 个「制作期删减的残留键」。
    /// 典型是 `000`/`001`/`002`：值本身是**合法文件名**（不是未替换的
    /// 占位符 —— 那个印象来自工具输出的密钥脱敏，见模块文档），
    /// 只是文件在容器里被删减了。
    NoAsset {
        /// 表里的值（可能是占位符）
        name: String,
        /// 拼好的完整路径
        full_path: String,
    },
    /// 找到了、但解码失败（真错误，不是缺失）。
    Decode(String),
}

impl BgMissing {
    /// 是否属于「数据里本来就没有」这一类（可以安静降级）。
    ///
    /// 区分它是有意义的：`NoAsset` / `NoKey` 是数据现状，按原版语义
    /// 就该画不出背景；`NoTable` / `Decode` 是本实现的链路出了问题，
    /// 需要让人看见。
    ///
    /// 注：若 `bg_id == 0`，原版 `sub_424070`（`if (v8 && !v7) return 1090388481;`）
    /// 连错误都不算；调用方可用 [`is_silent_skip`] 跳过缺失日志。
    pub fn is_expected_absence(&self) -> bool {
        matches!(self, Self::NoAsset { .. } | Self::NoKey(_))
    }
}

/// F3：`bg_id == 0` 且为预期缺失时静默跳过，不打缺失日志。
///
/// 原版 `sub_424070`（`GA_chs_window.c:27905`）：`if (v8 && !v7) return 1090388481;`
/// —— 只有 `bg_id != 0` 且打不开资源时才算错；`bg_id == 0` 直接静默跳过。
#[allow(dead_code, reason = "Step 3 Batch 2 F3 接线前预留")]
pub fn is_silent_skip(bg_id: u32, err: &BgMissing) -> bool {
    bg_id == 0 && err.is_expected_absence()
}

impl std::fmt::Display for BgMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTable(m) => write!(f, "读不到 Bg.tbl：{m}"),
            Self::NoKey(k) => write!(f, "Bg.tbl:[BG] 里没有键 {k}"),
            Self::NoAsset { name, full_path } => {
                write!(f, "表里有 {full_path}，但容器里找不到 {name}")
            }
            Self::Decode(m) => write!(f, "背景解码失败：{m}"),
        }
    }
}

/// 解析好的 `Bg.tbl`：**BG 段**的前缀 + 号 → 文件名。
///
/// 只保留 `BG` 段。`PLACE` / `PLACE_NO_CHANGE` 是场景名条，不在本模块职责内
/// （`docs/33` §2.2 ④ 有它们的处理流程，属另一个任务）。
pub struct BgTable {
    /// `BG` 段的 `PATH` 值，例如 `dat\gadat030.pak+`
    prefix: String,
    /// 3 位十进制键 → 文件名（表里给什么就是什么）
    by_key: HashMap<String, String>,
}

impl BgTable {
    /// 从 `Bg.tbl` 的原始字节解析。
    pub fn parse(data: &[u8]) -> Result<Self, BgMissing> {
        let tbl = fmt_tbl::Iidx::parse(data)
            .map_err(|e| BgMissing::NoTable(format!("IIDX 解析失败：{e}")))?;

        // ⚠ 前缀必须**按段**取。整表取一个会把背景指到 gadat032（见模块文档）
        let prefix = tbl
            .entries_in(BG_SECTION)
            .find(|e| e.name == Some("PATH"))
            .map(|e| e.value_latin1())
            .ok_or_else(|| {
                BgMissing::NoTable("BG 段没有 PATH（前缀是段级的，缺了就无法定位容器）".into())
            })?;

        let mut by_key = HashMap::new();
        for e in tbl.entries_in(BG_SECTION) {
            // 键是 "000".."706" 这种 3 位十进制；`PATH` 不是数字键，跳过。
            // 用 `name` 而不是把 `key` 哈希反解：`fmt-tbl` 已经给了名字。
            let Some(name) = e.name else { continue };
            if name == "PATH" {
                continue;
            }
            by_key.insert(name.to_string(), e.value_latin1());
        }

        if by_key.is_empty() {
            return Err(BgMissing::NoTable("BG 段一条数字键都没有".into()));
        }
        Ok(Self { prefix, by_key })
    }

    /// 段前缀（`dat\gadat030.pak+`）。测试与诊断用。
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// 数字键总数（实测 218）。
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// 是否没有任何数字键。
    ///
    /// 存在的理由是配 [`Self::len`]（clippy 的 `len_without_is_empty`）；
    /// 解析阶段已经保证非空，所以运行期它恒为 `false`。
    #[allow(dead_code, reason = "与 len 配对；解析阶段已保证非空")]
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    /// BG 号 → 表里的值。
    ///
    /// # 为什么要 `%03d` 补零
    ///
    /// 脚本里 `\SceneChg` 的第 2 参**不保证补零**（`docs/33` §1.2：
    /// 1306 次里 619 次写成 `5` / `11` / `28`），而表里的键一律 3 位补零。
    /// 原版是 `wsprintfA(key, "%03d", bgId)` 再查（代码 `0x4240C6`），
    /// 移植必须复刻这一步。
    ///
    /// 超过 3 位时 `{:03}` 不会截断（`1000` → `"1000"`），查不到就正常降级 ——
    /// 这与原版 `wsprintfA` 的行为一致，不是本实现的妥协。
    pub fn lookup(&self, bg_id: u32) -> Option<&str> {
        self.by_key.get(&format!("{bg_id:03}")).map(|s| s.as_str())
    }

    /// 表里的值 → 完整路径（前缀 + 文件名）。
    pub fn full_path(&self, name: &str) -> String {
        format!("{}{}", self.prefix, name)
    }
}

/// 按 BG 号取一张背景。
///
/// 成功返回 [`BgImage`]；失败返回具体原因，**绝不 panic**。
///
/// # 为什么「缺失」也用 `Err` 表达
///
/// 一开始想过「缺失返回 `Ok(None)`、只有真错误才 `Err`」，但那样调用方
/// 就拿不到**为什么**缺失 —— 而 `docs/33` §1.3 的 14 个悬空条目里，
/// `000` 是开场就可能遇到的号，玩家看到黑屏时必须有人能说清是
/// 「资源本来就没有」还是「我们链路坏了」。
///
/// 折中办法是 [`BgMissing::is_expected_absence`]：调用方用它区分
/// 「安静降级」与「要让人看见的问题」。
pub fn load_bg(assets: &Assets, table: &BgTable, bg_id: u32) -> Result<BgImage, BgMissing> {
    // 整个「取图 + 解码」在进程级缓存的同一把锁内（docs/154）；测试可注入独立缓存。
    crate::tex_cache::with_cache(|cache| load_bg_in(cache, assets, table, bg_id))
}

/// [`load_bg`] 的缓存注入版（测试用独立缓存数 miss/hit；生产走进程级单例）。
fn load_bg_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    table: &BgTable,
    bg_id: u32,
) -> Result<BgImage, BgMissing> {
    let key = format!("{bg_id:03}");
    let Some(name) = table.lookup(bg_id) else {
        return Err(BgMissing::NoKey(key));
    };
    let full_path = table.full_path(name);

    // 空值（表里给了空串）也当缺失：拼出来的路径就是个裸前缀，必然取不到
    if name.is_empty() {
        return Err(BgMissing::NoAsset {
            name: name.to_string(),
            full_path,
        });
    }

    // docs/154：解码走进程级 LRU。命中时不再 read_path / Header::parse / decode。
    // docs/155：解码选项用 `DecodeOptions::default()`，即原版 D3DFMT_R5G6B5
    // （TBM16 无 alpha，bit15 是 R 最高位）。这是默认选项，tex_cache 键不带后缀。
    let image = match crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    ) {
        Ok(image) => image,
        // 表里有、容器里没有 —— 就是那 14 个悬空条目
        Err(crate::tex_cache::DecodeFailure::Read(_)) => {
            return Err(BgMissing::NoAsset {
                name: name.to_string(),
                full_path,
            });
        }
        Err(crate::tex_cache::DecodeFailure::Header(e))
        | Err(crate::tex_cache::DecodeFailure::Pixels(e)) => {
            return Err(BgMissing::Decode(e));
        }
    };

    // 拆一遍容器路径只为**校验前缀形态自洽**：拆不出来说明 BG 段的 PATH
    // 不是容器形态（例如被改成了纯目录），那是表的问题，要说出来。
    if crate::ui_layout::split_pak_path(&full_path).is_none() {
        return Err(BgMissing::NoTable(format!(
            "BG 段的 PATH 拼不出容器路径：{full_path}"
        )));
    }

    let surface = Arc::clone(&image.surface);

    // 结构自校验：实测 204/204 可达背景全是 640×480。不是的话说明
    // 「背景在 gadat030」这条前提出了问题，必须说出来而不是硬画。
    if surface.width != BG_WIDTH || surface.height != BG_HEIGHT {
        eprintln!(
            "  ⚠ 背景 {full_path} 尺寸是 {}×{}，实测预期 {BG_WIDTH}×{BG_HEIGHT}",
            surface.width, surface.height
        );
    }

    Ok(BgImage { full_path, surface })
}

/// 背景的解码选项：`DecodeOptions::default()`（docs/155）。
///
/// 原版 `sub_6209B010` 对 `colorBits == 16` 选 `D3DFMT_R5G6B5`（23），
/// `sub_6209B240` 原样上传 16 位字；所以 TBM16 只有 R5G6B5 一种正确布局，
/// **没有 alpha**（bit15 是 R 最高位，bit5 是 G 的第 6 位）。`fmt-image` 自
/// docs/155 起默认就是 `Tbm16Layout::Rgb565`，与旧默认 `A1R5G5B5` 相反：
///
/// | 布局 | `pjbk005i` 不透明像素 | 观感 |
/// |---|---|---|
/// | `A1R5G5B5`（已废除的旧默认） | 36.1% | 大面积透明、蓝色通道错位 |
/// | `Rgb565`（现在的默认，原版真实格式） | 100% | 正常的蓝白舰桥 |
///
/// 历史：docs/155 之前，默认是 A1，`bg.rs` 显式传过按位统计拟合的
/// `Tbm16Layout::Rgb555` 来绕开 alpha 误判；docs/155 证明原版是 R5G6B5
/// （真实数据 bit5 恒 0，Rgb555 与 Rgb565 只差 G 的位扩展 ≤4/255），
/// 所以不再保留显式选项。这样 `tex_cache` 的键是默认形态（不带
/// `#tbm16=…` 后缀），与 `title` / `portrait` 等其余默认调用方共享同一个缓存项。
///
/// 这条注释留在解码调用点旁边，提醒后来者：背景能正确显示**依赖**
/// 默认布局是 `Rgb565`；若有人把默认 feature 改回去，背景会再次发黄绿。
///
/// （旧入口 `decode_bg_options()` 已删除，调用点直接写
/// `fmt_image::DecodeOptions::default()`，见 `load_bg_in`。）

/// 读 `Bg.tbl` 并解析。
///
/// 失败返回 `None` 而不是让整个 `--adv` 起不来：背景是**可选**表现层，
/// 缺它顶多黑屏（旧行为），不该连台词都看不了。这与
/// `modes/adv/mod.rs::load_speaker_names` 的降级策略一致。
pub fn load_table(assets: &Assets) -> Option<BgTable> {
    let bytes = match assets.read_path(BG_TABLE) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 {BG_TABLE}（将不显示背景）：{e}");
            return None;
        }
    };
    match BgTable::parse(&bytes) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("{BG_TABLE} 解析失败（将不显示背景）：{e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真数据：`Bg.tbl` 能解析，且 **BG 段前缀是 gadat030**（不是 gadat032）。
    ///
    /// 这条是「画面全黑」那个 bug 的回归测试：整表取前缀会拿到
    /// `PLACE` 段的 `gadat032`，218 张背景一张都取不到。
    #[test]
    fn real_bg_table_uses_the_bg_section_prefix() {
        let Some(t) = real_table() else { return };
        assert_eq!(
            t.prefix(),
            "dat\\gadat030.pak+",
            "背景前缀必须是 gadat030（PLACE 段才是 gadat032）"
        );
        assert_ne!(
            crate::ui_layout::split_pak_path(t.prefix()).map(|(p, _)| p),
            Some(32),
            "绝不能落到 gadat032"
        );
        // 实测 218 个数字键（BG 段 219 条记录 = 218 数字键 + 1 个 PATH）
        assert_eq!(t.len(), 218, "BG 段应有 218 个数字键");
    }

    /// `docs/33` 与 lead 实测的 6 个号：号 → 文件名 → 完整路径 → 容器命中。
    ///
    /// 这张表是本任务验收的核心数据，逐个断言，**不抽样**。
    ///
    /// # 两个大小必须分清
    ///
    /// `docs/33`/lead 给的「压缩大小」是**存储**字节数（`Entry::size`，
    /// `Z0` 块含 10 字节头）。`Assets::read_path` 返回的是**解压后**字节，
    /// 两者不是一个量级（实测 `pjbk005i` 是 226,999 存储 → 614,560 解压）。
    /// 断言分开写，免得把「读到了」误当成「大小对上了」。
    #[test]
    fn real_six_bg_ids_resolve_into_gadat030() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (BG 号, 表里的值, 容器内下标, 存储大小, 解压后大小)
        let cases: [(u32, &str, u32, u32, u32); 6] = [
            (5, "pjbk005i.tbm", 43, 226_999, 614_560),
            (66, "pjbk066i.tbm", 80, 248_022, 614_560),
            (530, "pjc3_01a.tbm", 2, 502_448, 921_760),
            (560, "pjc4_01a.tbm", 7, 562_280, 921_760),
            (620, "pjc6_01a.tbm", 16, 512_506, 921_760),
            (10, "pjbk010i.tbm", 27, 251_163, 614_560),
        ];

        let arch = fmt_hub::HubArchive::open(&fmt_hub::data_dir(), 30)
            .expect("gadat030.pak 应能打开（背景全在这一个包里）");

        for (id, want_name, want_index, want_stored, want_decomp) in cases {
            let name = t.lookup(id).unwrap_or_else(|| panic!("BG {id} 应能查到"));
            assert_eq!(name, want_name, "BG {id} 的文件名（表里给什么用什么）");

            let full = t.full_path(name);
            assert_eq!(
                full,
                format!("dat\\gadat030.pak+{want_name}"),
                "BG {id} 的完整路径"
            );

            // ① 完整路径拆出来的容器必须是 30，不能是 32（PLACE 段的前缀）
            let (pak, entry) = crate::ui_layout::split_pak_path(&full).expect("应能拆出容器");
            assert_eq!(pak, 30, "BG {id} 的容器号必须是 gadat030");
            assert_eq!(entry, want_name, "BG {id} 的条目名");

            // ② 容器内下标 + 存储大小（直接读索引，不经过解压）
            let hash = nametable::filehash(name);
            let rec = arch
                .find_by_hash(hash)
                .unwrap_or_else(|| panic!("BG {id}（{name}）应在 gadat030 里"));
            let index = arch
                .entries()
                .iter()
                .position(|e| e.hash == rec.hash)
                .expect("下标应可定位");
            assert_eq!(index as u32, want_index, "BG {id}（{name}）的容器内下标");
            assert_eq!(rec.size, want_stored, "BG {id}（{name}）的存储（压缩）大小");

            // ③ 真的读得出来，且解压后大小对
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("BG {id}（{name}）应能从容器读到：{e}"));
            assert_eq!(
                bytes.len() as u32,
                want_decomp,
                "BG {id}（{name}）的解压后大小"
            );

            // ④ 端到端：load_bg 走通，且指向同一条完整路径
            let img = load_bg(&assets, &t, id).unwrap_or_else(|e| panic!("BG {id} 应能加载：{e}"));
            assert_eq!(img.full_path, full);
        }
    }

    /// **悬空条目 `BG 000`**：表里有、容器里没有。
    ///
    /// 必须**降级而不是 panic**：`load_bg` 报 `NoAsset`，
    /// `is_expected_absence()` 为真 ⇒ 调用方安静少画一张背景。
    ///
    /// # 实测澄清（与本任务书的表述有出入，以此为准）
    ///
    /// 我按**原始字节**读了 `Bg.tbl:[BG]` 的这几个键，值不是「未替换的
    /// `{{…}}` 占位符」，而是**形态完全合法的文件名**：
    ///
    /// ```text
    /// 000 = Pjbk001i.tbm   （hex 50 6a 62 6b 30 30 31 69 2e 74 62 6d）
    /// 001 = Pjbk001i.tbm
    /// 002 = Pjbk002i.tbm
    /// 003 = Pjbk001i.tbm
    /// ```
    ///
    /// 它们在全部 **42 个容器 / 22,930 个唯一 hash** 里都不存在
    /// （同一个 `filehash` 算法能找到另外 204 个键，所以不是算法问题）。
    /// 结论与 `docs/33` §1.3 一致（**资源确实没有**），只是原因不是
    /// 「占位符没替换」，而是「名字合法但文件被删减了」。
    /// 这里不写死字面量，只断言**结构 + 缺失**，这样文档与代码不会脱钩。
    #[test]
    fn real_dangling_bg_000_degrades_without_panic() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // 表里确实有这个键，且值是「看起来正常的 .tbm 文件名」
        let raw = t.lookup(0).expect("BG 000 在表里存在");
        assert!(
            raw.to_ascii_lowercase().ends_with(".tbm"),
            "000 的值应是 .tbm 形态（实测 Pjbk001i.tbm），实际 {raw:?}"
        );
        assert!(
            !raw.is_empty() && raw.len() <= 32,
            "值应是短文件名而不是错误数据，实际 {raw:?}"
        );

        // 降级：明确报「表里有、容器里没有」，不是 panic
        match load_bg(&assets, &t, 0) {
            Err(e @ BgMissing::NoAsset { .. }) => {
                assert!(e.is_expected_absence(), "这是数据现状，应可安静降级");
                let msg = e.to_string();
                assert!(
                    msg.starts_with("表里有 dat\\gadat030.pak+"),
                    "报错要说清取的是哪个包里的哪一条，实际 {msg:?}"
                );
                assert!(
                    msg.contains("容器里找不到"),
                    "报错要区分「找不到」与「解码失败」，实际 {msg:?}"
                );
            }
            other => panic!("BG 000 应是 NoAsset，实际 {other:?}"),
        }

        // 同族 001 / 002 / 003 一并钉住（实测它们指向 Pjbk001i/Pjbk002i）
        for id in [1u32, 2, 3] {
            let raw = t.lookup(id).expect("这些键在表里存在");
            assert!(
                raw.to_ascii_lowercase().ends_with(".tbm"),
                "{id} 的值应是 .tbm 形态，实际 {raw:?}"
            );
            let got = load_bg(&assets, &t, id).expect_err("容器里没有，必须报缺");
            assert!(
                got.is_expected_absence(),
                "BG {id} 应是可降级的缺失，实际 {got:?}"
            );
        }
    }

    /// 表里没有的号（例如 4 位数）→ `NoKey`，不是 panic。
    #[test]
    fn unknown_bg_id_is_a_reported_miss() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        match load_bg(&assets, &t, 9999) {
            Err(e @ BgMissing::NoKey(_)) => {
                assert_eq!(e.to_string(), "Bg.tbl:[BG] 里没有键 9999");
                assert!(e.is_expected_absence(), "脚本给了不存在的号，也属可降级");
            }
            other => panic!("应是 NoKey，实际 {other:?}"),
        }
    }

    /// `%03d` 补零：`5` 与 `005` 必须查到同一条（脚本两种写法都有）。
    #[test]
    fn lookup_pads_to_three_digits() {
        let Some(t) = real_table() else { return };
        // 短形式与补零形式指同一个值
        assert_eq!(t.lookup(5), Some("pjbk005i.tbm"));
        assert_eq!(t.lookup(66), Some("pjbk066i.tbm"));
        // 三位的号不能被 {:03} 改坏
        assert_eq!(t.lookup(530), Some("pjc3_01a.tbm"));
        // 表里没有的号是 None，不是 panic
        assert_eq!(t.lookup(9999), None);
    }

    /// 实际加载一张背景：解码成 640×480 的 RGBA8，且**不透明**。
    ///
    /// 背景走 `DecodeOptions::default()`（docs/155 起 = 原版 D3DFMT_R5G6B5，
    /// 全不透明）；旧的 `A1R5G5B5` 默认会把 bit15 当 alpha，`pjbk005i` 只有
    /// 36.1% 不透明。这里额外拿 `Surface::decode`（默认路径）逐像素对照，
    /// 钉住「bg 不再传 Rgb555 显式选项、与默认解码完全同一份像素」。
    #[test]
    fn real_background_decodes_to_a_full_640x480_opaque_canvas() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let img = load_bg(&assets, &t, 5).expect("BG 5 应能加载");
        assert_eq!(img.full_path, "dat\\gadat030.pak+pjbk005i.tbm");
        assert_eq!(img.surface.width, BG_WIDTH);
        assert_eq!(img.surface.height, BG_HEIGHT);
        assert_eq!(
            img.surface.pixels.len(),
            (BG_WIDTH * BG_HEIGHT * 4) as usize
        );

        let opaque = img
            .surface
            .pixels
            .chunks_exact(4)
            .filter(|p| p[3] == 255)
            .count();
        let total = (BG_WIDTH * BG_HEIGHT) as usize;
        assert_eq!(
            opaque, total,
            "默认 Rgb565 解码下背景应 100% 不透明，实际 {opaque}/{total}"
        );
        // docs/155：bg 直接走默认选项，像素必须与 `Surface::decode` 默认路径逐字节一致
        // （不再是旧的显式 Rgb555 解码，也不再是更早的 A1）。
        let raw = assets
            .read_path("pjbk005i.tbm")
            .expect("容器里应有 pjbk005i.tbm 原始字节");
        let want = fmt_image::Surface::decode(&raw).expect("默认布局解码背景");
        assert_eq!(
            img.surface.pixels, want.pixels,
            "load_bg 的像素必须等于默认 Rgb565 解码（docs/155）"
        );

        // 不是纯黑的空图（否则「显示背景」等于没做）
        let non_black = img
            .surface
            .pixels
            .chunks_exact(4)
            .filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8)
            .count();
        assert!(
            non_black > total / 10,
            "背景应有实际画面内容，非黑像素只有 {non_black}/{total}"
        );
    }

    /// 事件 CG 那一族（`>= 500`）同样能加载 —— 它们的文件名形态与
    /// `pjbk*` 完全不同（`pjc3_01a` 这种带章节号的），最容易写成「按号拼」而全灭。
    #[test]
    fn real_event_cg_family_loads_too() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        for id in [530u32, 560, 620] {
            let img = load_bg(&assets, &t, id).expect("事件 CG 应能加载");
            assert_eq!(img.surface.width, BG_WIDTH);
            assert_eq!(img.surface.height, BG_HEIGHT);
            let (_, entry) = crate::ui_layout::split_pak_path(&img.full_path).expect("应能拆");
            assert!(
                entry.starts_with("pjc"),
                ">=500 的号在实测里全是 pjc*（`docs/33` §1.1 137/137），实际 {entry}"
            );
        }
    }

    // ------------------------------------------------------------ 辅助

    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    fn real_table() -> Option<BgTable> {
        let a = real_assets()?;
        a.read_path(BG_TABLE)
            .ok()
            .and_then(|b| BgTable::parse(&b).ok())
    }

    /// docs/154：同一背景第二次 `load_bg_in` 命中解码 LRU（同一 `Arc`、miss 不增）。
    /// docs/155：选项是默认 Rgb565（原版 R5G6B5），缓存键为无后缀的小写贴图名，
    /// 与 `decode_image`（默认选项）共用同一个缓存项。
    #[test]
    fn real_second_load_bg_hits_decode_cache_with_default_pixels() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = load_bg_in(&mut cache, &assets, &t, 5).expect("BG 5");
        let s1 = cache.stats();
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        let b = load_bg_in(&mut cache, &assets, &t, 5).expect("BG 5 again");
        let s2 = cache.stats();
        assert!(
            Arc::ptr_eq(&a.surface, &b.surface),
            "第二次同一背景必须命中缓存（同一个 Arc，不再 read+Header::parse+decode）"
        );
        assert_eq!(s2.misses, s1.misses, "第二次不得再 miss");
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!(s2.entries, 1);
        assert_eq!((a.surface.width, a.surface.height), (BG_WIDTH, BG_HEIGHT));
        let opaque = a
            .surface
            .pixels
            .chunks_exact(4)
            .filter(|p| p[3] == 255)
            .count();
        assert_eq!(
            opaque,
            (BG_WIDTH * BG_HEIGHT) as usize,
            "默认 Rgb565 解码下缓存像素应 100% 不透明"
        );
        // 默认选项不带 `#tbm16=` 后缀：用默认选项直接查同一缓存必须命中同一个 Arc。
        let raw = assets.read_path("pjbk005i.tbm").expect("raw");
        let want = fmt_image::Surface::decode(&raw).expect("default decode");
        assert_eq!(
            a.surface.pixels, want.pixels,
            "缓存里的像素必须等于默认 Rgb565 解码（docs/155）"
        );
        let via_default = crate::tex_cache::decode_image_into_detailed(
            &mut cache,
            &assets,
            "PJBK005I.TBM",
            fmt_image::DecodeOptions::default(),
        )
        .expect("默认选项查缓存");
        assert!(
            Arc::ptr_eq(&a.surface, &via_default.surface),
            "bg 的默认选项必须与 tex_cache 默认键共用同一项（无选项后缀）"
        );
        assert_eq!((cache.stats().misses, cache.stats().entries), (1, 1));
    }
}
