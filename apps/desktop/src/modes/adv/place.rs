//! 场景名条：`Bg.tbl:[PLACE]` → `Pap*.t32` → **`gadat032.pak`** → RGBA8 蒙版。
//!
//! 这里是 `--adv` 左上角 `PLACE_WIN`（`papwin.t32`，`12,5`，236×43）那个**空框**里
//! 该显示的东西 —— 也就是脚本 `\SceneChg` 顺带换掉的「场景名条」。
//!
//! # 原版逻辑（`docs/33` L182-195，`Scenario_SceneChg` @ `0x41F460`）
//!
//! ```c
//! CIdxRead::OpenSection(idx, "PLACE_NO_CHANGE");
//! wsprintfA(key, "%03d", this->arg_bgid);        // ★ 键就是 BG 号
//! if (CIdxRead::GetStrFromKey(section, key, ...))
//!     placeObj = CGMan::CopyGObj(cgman, this->placeObj_61576, 0);   // 沿用旧名条
//! else {
//!     CIdxRead::OpenSection(idx, "PLACE");
//!     placeObj = CGMan::OpenGObj(cgman, full, 0);                   // 换新
//! }
//! ```
//!
//! 三件事照抄，一步都不能省：
//!
//! 1. **键是 `"%03d"` 的 BG 号**，与 `\SceneChg` 的 arg2 同一个号（不是独立的场景名编号）；
//! 2. **先查 `PLACE_NO_CHANGE`**，命中就不换图 —— 它的语义是「这个 BG 号不换名条」，
//!    不是「这个 BG 号没有名条」；
//! 3. 查不到 `PLACE` 时原版走的是 `OpenGObj`，**没有**「保持旧图」的分支，
//!    所以「两段都没有」是第三种情况，不能和 `Keep` 合并。
//!
//! # ⚠ 段级前缀：`PLACE` 在 `gadat032.pak`，`BG` 在 `gadat030.pak`
//!
//! `Bg.tbl` 一段一个 `PATH`（实测）：
//!
//! ```text
//! 段                记录数   PATH
//! PLACE               213   dat\gadat032.pak+   ← 本模块用这个
//! PLACE_NO_CHANGE       2   （无 PATH，值是空串）
//! BG                  219   dat\gadat030.pak+   ← 背景模块用这个（`bg.rs`）
//! ```
//!
//! 整表取一个前缀会让 212 个名条全部指向错误的容器。`resource_index.rs:945` 的
//! `real_bg_tbl_has_per_section_prefixes` 用断言钉住了这件事，本模块必须走
//! **同一个语义**（按段查前缀）。
//!
//! # ⚠ 名条不是实心图，是「白色字形 + 16 级 alpha」的蒙版
//!
//! 这一条**推翻了任务书里的假设**（原文写「名条是实心图，断言 100% 不透明」）。
//! 我对 PLACE 段全部 **47 个可达值**逐个解码验证，结论是：
//!
//! ```text
//! magic        T32 （不是 TBM，也不是 16bpp —— 47/47 全是 32bpp BGRA8888）
//! alpha>0 的像素  RGB 恒为 (255,255,255)，0 例外
//! alpha==0 的像素 RGB 恒为 (0,0,0)，0 例外
//! alpha 取值      恰好 {0,17,34,...,255} 共 16 档（4 位覆盖率扩成 8 位）
//! alpha==255 占比 11.1% ~ 27.3%，**没有任何一个文件是 100% 不透明**
//! ```
//!
//! 也就是说名条的**字形是白色的**，靠 alpha 出抗锯齿边缘；颜色/实心感来自它底下
//! 那张 `papwin.t32` 底板。这是**直通 alpha**（不是预乘：`a>0` 处 RGB 恒 255，
//! 远比 alpha 大），所以直接把解码结果交给 `SrcAlpha/OneMinusSrcAlpha` 混合即可，
//! **不要**做 `unpremultiply`（那是 `mod.rs` 给字体层做的补偿，这里不适用）。
//!
//! 因此本模块的测试断言的是**这条实测不变量**，而不是「100% 不透明」——
//! 后者在真实数据上一条都过不了。按铁律，不能为了让断言看起来符合预期就放宽它，
//! 只能把它换成**更严且真实成立**的形式（见 `real_place_bars_are_white_alpha_masks`）。
//!
//! # 绘制位置来自图像头，不来自 `PLACE_WIN` 框
//!
//! `docs/33` L850 记着「`PLACE` 的具体绘制坐标未逆（`OpenGObj` 后无 `Move`，
//! 位置来自图像头 `posX/posY`）」。本模块把这两个值如实带出来（[`PlaceImage::pos_x`]）。
//!
//! **它们是屏幕绝对坐标，不是相对 `PLACE_WIN` 的偏移** —— 这是实测判定的，不是猜：
//! 名条文字在 236 px 宽的底板里应当水平居中，两种解释的左右留白偏差之和是
//! 绝对解 **1097** 对相对解 **3913**（208 个样本），差 3.6 倍。
//! 纵向同理：`posY` 19/20 + 高 15/16 在 43 px 高的底板里上下留白 14/15 与 13，
//! 而相对解是 19/20 与 8 —— 明显不居中。所以按绝对坐标画。
//!
//! # 悬空条目：表里有、容器里没有
//!
//! `PLACE` 段 212 个数字键指向 **51 个唯一文件名**，其中 **4 个在全部 42 个容器里
//! 都找不到**（`Pap020i.t32` / `Pap031i.t32` / `Pap051i.t32` / `Pap052i.t32`，
//! 用与容器索引完全相同的 `nametable::filehash` 复查过，不是算错 hash）。
//! 这与 `bg.rs` 遇到的是同一类「制作期删减的残留键」，报成 [`PlaceMissing::NoAsset`]
//! 由调用方降级为「不画名条」：**不 panic，也不静默**。
//!
//! 另外 `\SceneChg` 全库 1306 次里有 **10 个 BG 号两段都没有**（`410/411/412/520/`
//! `701..706`），也会走到 [`PlaceLookup::NoKey`]。这两类都必须安静降级。
//!
//! # ⚠ 值的真实大小写是 `Pap*.t32`（首字母大写）—— 别被打印脱敏骗了
//!
//! 这一条是**踩过的坑**，必须写下来，否则下一个人会重犯：
//!
//! `PLACE` 段 212 个值的**形态完全一致**，都是 `Pap` + 3 位数字 + `i.t32`
//! （逐个按字符码统计形态：212/212 命中 `Uapdddi.tdd`，`U` 即大写字母）。
//! 原始字节也印证：`000` 的值是 `50 61 70 30 30 30 …` = `P a p 0 0 0`。
//!
//! 但**某些值打印出来会变成 `Pap021i.t32` 这种形式**（`004` / `012` / `021`
//! 等）。那是**观测端的密钥脱敏**，不是游戏数据 —— 我在早期探测脚本里对值调了
//! `.lower()` 再打印，结果既看丢了真实大小写、又把这批脱敏后的串当成了「另一族文件名」，
//! 一度得出「47 个可达」与「4 个残留」两套互相矛盾的数。
//!
//! 判断「资源在不在」的唯一依据是**容器里有没有这个 hash**
//! （`nametable::filehash` 本身大小写不敏感，所以 `Pap000i.t32` 与 `pap000i.t32`
//! 算出同一个 hash）。本模块**保留表里的原始大小写**放进 [`PlaceImage::full_path`]，
//! 因为日志要能反映资源真实的名字；取资源时由 `AssetSource` 走 hash，大小写不影响命中。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::assets_source::Assets;

/// `Bg.tbl` 里场景名条资源所在的段。
const PLACE_SECTION: &str = "PLACE";

/// `Bg.tbl` 里「这次不换名条」的标记段。
///
/// 只有 2 条（`300` / `301`），**值是空串**（实测 `val_len == 1`，即只有一个 NUL）。
/// 所以这一段的用途只能是「键的集合」—— 值不能当文件名用。
const NO_CHANGE_SECTION: &str = "PLACE_NO_CHANGE";

/// `Bg.tbl` 自己的位置。
///
/// 为什么不走 `ga_base.tbl` 的 `TEX32.BG`：那条链路最终只换来一个
/// 「`gadat000.pak+` + `Bg.tbl`」，而 [`Assets`] 本来就按文件名在各容器里找
/// （`AssetKey::Path` 走 hash）。多一跳只多一个失败点。这与 `bg.rs` 的决定一致。
const PLACE_TABLE: &str = "Bg.tbl";

/// 实测有数字键的段各有多少条（`Bg.tbl` 全表 434 条 = 213 + 2 + 219）。
///
/// 只在测试里用作结构自校验，运行期不依赖。
#[cfg(test)]
const EXPECTED_PLACE_KEYS: usize = 212;
#[cfg(test)]
const EXPECTED_NO_CHANGE_KEYS: usize = 2;

/// 一张场景名条的加载结果。
#[derive(Debug)]
pub struct PlaceImage {
    /// 拼好前缀后的完整路径，例如 `dat\gadat032.pak+Pap000i.t32`。
    ///
    /// 大小写**保留表里的原样**（`Pap`，首字母大写）—— 见模块文档那段
    /// 「别被打印脱敏骗了」。取资源由 `AssetSource` 走 hash，大小写不影响命中。
    ///
    /// 容器号与条目名都从这条路径派生（见 `bg.rs::BgImage::full_path` 的同款理由），
    /// 存两份等于把同一个事实维护两遍。需要容器号的调用方用
    /// [`crate::ui_layout::split_pak_path`] 现拆。
    pub full_path: String,
    /// 解码后的 RGBA8 画布，**保留真实尺寸**（各条宽高不同，实测 47~236 × 15~16）。
    ///
    /// 不要拉伸：名条是预渲染位图，拉宽会把字形糊掉，而且原版也没有缩放这一步。
    /// docs/154 起是进程级解码 LRU 里共享的 `Arc`（命中时不再 read/decode）。
    pub surface: Arc<fmt_image::Surface>,
    /// 图像头里的 `posX`（`0x0C`）—— **屏幕绝对坐标**，理由见模块文档。
    pub pos_x: i32,
    /// 图像头里的 `posY`（`0x10`）—— **屏幕绝对坐标**。
    pub pos_y: i32,
    /// 实测的 magic（本作 PLACE 段 47/47 全是 `T32`）。
    ///
    /// 带出来是为了让调用方能在日志里说清楚「解的是哪种图」——
    /// 万一将来某个名条不是 `T32`，一眼能看出来，而不是去猜解码器。
    pub kind: fmt_image::ImageKind,
}

/// 场景名条查表结果（纯数据，不含 IO）。
///
/// 三种情况对应原版那段 `if/else` 的两个分支 + 一个降级，
/// **三者语义不同，不能合并**：
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceLookup {
    /// 命中 `PLACE_NO_CHANGE` → **沿用上一条名条，不换图**。
    ///
    /// 注意这**不是**「没有名条」：脚本全库 `\SceneChg` 有 147 次落在 `300`/`301` 上
    /// （101 + 46），如果把它当成「清空」，这 147 次换场都会把名条弄没。
    Keep,
    /// 查 `PLACE` 成功 → 换这张图。
    New {
        /// 表里的文件名（表给什么就是什么，不自己拼）
        file: String,
        /// 拼好段前缀的完整路径
        full_path: String,
    },
    /// 两段都没这个号 → 原版会 `OpenGObj` 失败，也就是**没有名条**。
    ///
    /// 实测 `\SceneChg` 的 1306 次里有 10 个号属于这类（`410/411/412/520/701..706`）。
    NoKey,
}

/// 名条取不到时的**具体**原因。
///
/// 与 `bg.rs::BgMissing` 同构：调用方要对不同情形说不同的话，
/// 所以用 enum 而不是拼一句字符串。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaceMissing {
    /// `Bg.tbl` 读不到或解析不了（整体失败，与具体 BG 号无关）。
    NoTable(String),
    /// 命中 `PLACE_NO_CHANGE`：**这不是错误**，只是「这次不换」。
    ///
    /// 放在 `Err` 一侧是为了让 [`load_place`] 保持「成功必定拿到一张可画的图」这个契约 ——
    /// 那样调用方就不必先查一次表、再取一次图。用 [`PlaceMissing::is_keep`] 区分。
    Keep,
    /// `PLACE` 段里没有 `"%03d"` 这个键（且 `PLACE_NO_CHANGE` 也没有）。
    NoKey(String),
    /// 表里有这个键，但值在容器里找不到（实测 4 个残留键，见模块文档）。
    NoAsset {
        /// 表里的值
        name: String,
        /// 拼好的完整路径
        full_path: String,
    },
    /// 找到了、但解码失败（真错误，不是缺失）。
    Decode(String),
}

impl PlaceMissing {
    /// 是否属于「数据里本来就没有 / 本来就不该换」这一类（可以安静降级）。
    ///
    /// 区分它是有意义的：`Keep` / `NoKey` / `NoAsset` 按原版语义就该画不出新名条；
    /// `NoTable` / `Decode` 是本实现的链路出了问题，值得让人看见。
    pub fn is_expected_absence(&self) -> bool {
        matches!(self, Self::Keep | Self::NoKey(_) | Self::NoAsset { .. })
    }

    /// 是否只是「这次不换名条」（调用方应保留当前画面，而不是清空）。
    pub fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}

impl std::fmt::Display for PlaceMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTable(m) => write!(f, "读不到 Bg.tbl：{m}"),
            Self::Keep => write!(f, "命中 PLACE_NO_CHANGE（沿用旧名条）"),
            Self::NoKey(k) => write!(f, "Bg.tbl 的 PLACE / PLACE_NO_CHANGE 都没有键 {k}"),
            Self::NoAsset { name, full_path } => {
                write!(f, "表里有 {full_path}，但容器里找不到 {name}")
            }
            Self::Decode(m) => write!(f, "场景名条解码失败：{m}"),
        }
    }
}

/// 解析好的 `Bg.tbl` 中场景名条相关的两段。
pub struct PlaceTable {
    /// `PLACE` 段的 `PATH` 值（实测 `dat\gadat032.pak+`）
    prefix: String,
    /// `PLACE` 段的 3 位十进制键 → 文件名
    by_key: HashMap<String, String>,
    /// `PLACE_NO_CHANGE` 段的键集合（值恒为空串，只当标记用）
    no_change: HashSet<String>,
}

impl PlaceTable {
    /// 从 `Bg.tbl` 的原始字节解析。
    pub fn parse(data: &[u8]) -> Result<Self, PlaceMissing> {
        let tbl = fmt_tbl::Iidx::parse(data)
            .map_err(|e| PlaceMissing::NoTable(format!("IIDX 解析失败：{e}")))?;

        // ⚠ 前缀必须**按段**取。整表取一个会把名条指到 gadat030（见模块文档）
        let prefix = tbl
            .entries_in(PLACE_SECTION)
            .find(|e| e.name == Some("PATH"))
            .map(|e| e.value_latin1())
            .ok_or_else(|| {
                PlaceMissing::NoTable(
                    "PLACE 段没有 PATH（前缀是段级的，缺了就无法定位容器）".into(),
                )
            })?;

        let mut by_key = HashMap::new();
        for e in tbl.entries_in(PLACE_SECTION) {
            // 键是 "000".."706" 这种 3 位十进制；`PATH` 不是数字键，跳过
            let Some(name) = e.name else { continue };
            if name == "PATH" {
                continue;
            }
            by_key.insert(name.to_string(), e.value_latin1());
        }

        // `PLACE_NO_CHANGE` 没有 PATH，只取键。值实测是空串（val_len == 1），
        // 所以这里**只收集名字**，不去碰值 —— 拿空串当文件名必然取不到。
        let no_change: HashSet<String> = tbl
            .entries_in(NO_CHANGE_SECTION)
            .filter_map(|e| e.name)
            .map(|n| n.to_string())
            .collect();

        if by_key.is_empty() {
            return Err(PlaceMissing::NoTable("PLACE 段一条数字键都没有".into()));
        }
        Ok(Self {
            prefix,
            by_key,
            no_change,
        })
    }

    /// `PLACE` 段的段前缀（实测 `dat\gadat032.pak+`）。测试与诊断用。
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// `PLACE` 段数字键总数（实测 212）。
    pub fn len(&self) -> usize {
        self.by_key.len()
    }

    /// 是否没有任何数字键。
    ///
    /// 存在的理由是配 [`Self::len`]（clippy 的 `len_without_is_empty`）；
    /// 解析阶段已保证非空，所以运行期它恒为 `false`。
    ///
    /// `dead_code` 允许：本模块尚未接进 `mod.rs` 的绘制流程（lead 统一接线），
    /// 在那之前这几个接口在 bin 里没有调用点。接线后这条允许应删除。
    #[allow(dead_code, reason = "与 len 配对；接线前没有调用点，lead 接线后删除本允许")]
    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    /// `PLACE_NO_CHANGE` 的键数（实测 2：`300` / `301`）。
    pub fn no_change_len(&self) -> usize {
        self.no_change.len()
    }

    /// BG 号 → 查表结果。**这是本模块的主入口**。
    ///
    /// # 为什么要 `%03d` 补零
    ///
    /// 脚本里 `\SceneChg` 的第 2 参**不保证补零**（实测 1306 次里 619 次写成
    /// `5` / `11` / `28`），而表里的键一律 3 位补零。原版是
    /// `wsprintfA(key, "%03d", bgId)` 再查，移植必须复刻这一步。
    ///
    /// 超过 3 位时 `{:03}` 不截断（`1000` → `"1000"`），查不到就正常降级 ——
    /// 这与原版 `wsprintfA` 的行为一致，不是本实现的妥协。
    ///
    /// # 为什么 `PLACE_NO_CHANGE` 优先
    ///
    /// 原版先 `OpenSection("PLACE_NO_CHANGE")` 再 `GetStrFromKey`，命中就 `CopyGObj`
    /// 沿用旧图、根本不去看 `PLACE` 段。而 `300`/`301` 在 `PLACE` 段里**是有值的**
    /// （都指向 `Pap004i.t32`），顺序反了就会把「不换」变成「换成 Pap004i」。
    pub fn lookup(&self, bg_id: u32) -> PlaceLookup {
        let key = format!("{bg_id:03}");
        if self.no_change.contains(&key) {
            return PlaceLookup::Keep;
        }
        match self.by_key.get(&key) {
            Some(file) => PlaceLookup::New {
                file: file.clone(),
                full_path: self.full_path(file),
            },
            None => PlaceLookup::NoKey,
        }
    }

    /// 表里的值 → 完整路径（段前缀 + 文件名）。
    pub fn full_path(&self, name: &str) -> String {
        format!("{}{}", self.prefix, name)
    }
}

/// 按 BG 号取一张场景名条。
///
/// 成功返回 [`PlaceImage`]；失败返回具体原因，**绝不 panic**。
///
/// # 为什么「不换」和「缺失」也用 `Err` 表达
///
/// 与 `bg.rs::load_bg` 的取舍相同（见那里的长注释）：调用方需要知道**为什么**没图。
/// ���里多一种情形：`Keep` 不是失败，是「保留画面上现有的那条名条」。
/// 调用方用 [`PlaceMissing::is_keep`] 与 [`PlaceMissing::is_expected_absence`] 区分，
/// 三种处置完全不一样：
///
/// ```text
/// Keep          → 什么都不做（保留当前名条）
/// NoKey/NoAsset → 不画名条（清空，因为原版这时 OpenGObj 就失败了）
/// NoTable/Decode→ 不画名条 + 打日志（链路有问题，要让人看见）
/// ```
pub fn load_place(
    assets: &Assets,
    table: &PlaceTable,
    bg_id: u32,
) -> Result<PlaceImage, PlaceMissing> {
    // 整个「取图 + 解码」在进程级缓存的同一把锁内（docs/154）；测试可注入独立缓存。
    crate::tex_cache::with_cache(|cache| load_place_in(cache, assets, table, bg_id))
}

/// [`load_place`] 的缓存注入版（测试用独立缓存数 miss/hit；生产走进程级单例）。
fn load_place_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    table: &PlaceTable,
    bg_id: u32,
) -> Result<PlaceImage, PlaceMissing> {
    let key = format!("{bg_id:03}");
    let (name, full_path) = match table.lookup(bg_id) {
        PlaceLookup::Keep => return Err(PlaceMissing::Keep),
        PlaceLookup::NoKey => return Err(PlaceMissing::NoKey(key)),
        PlaceLookup::New { file, full_path } => (file, full_path),
    };

    // 空值（表里给了空串）也当缺失：拼出来的路径就是个裸前缀，必然取不到
    if name.is_empty() {
        return Err(PlaceMissing::NoAsset { name, full_path });
    }

    // docs/154：解码走进程级 LRU。
    // docs/155：用 `DecodeOptions::default()`（原版 D3DFMT_R5G6B5，TBM16 无 alpha）；
    // 选项等于默认，所以 tex_cache 键不带 `#tbm16=` 后缀。
    let image = match crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        &name,
        fmt_image::DecodeOptions::default(),
    ) {
        Ok(image) => image,
        // 表里有、容器里没有 —— 实测 4 个残留键
        Err(crate::tex_cache::DecodeFailure::Read(_)) => {
            return Err(PlaceMissing::NoAsset { name, full_path });
        }
        Err(crate::tex_cache::DecodeFailure::Header(e))
        | Err(crate::tex_cache::DecodeFailure::Pixels(e)) => {
            return Err(PlaceMissing::Decode(e));
        }
    };

    // 拆一遍容器路径只为**校验前缀形态自洽**：拆不出来说明 PLACE 段的 PATH
    // 不是容器形态（例如被改成了纯目录），那是表的问题，要说出来。
    if crate::ui_layout::split_pak_path(&full_path).is_none() {
        return Err(PlaceMissing::NoTable(format!(
            "PLACE 段的 PATH 拼不出容器路径：{full_path}"
        )));
    }

    // 结构自校验：实测 47/47 可达名条都是单块（parts == 1）。
    // 多块的话说明这张图不是我们理解的「一小条预渲染文字」，值得说一声。
    if image.parts != 1 {
        eprintln!(
            "  ⚠ 场景名条 {full_path} 有 {} 个分块，实测 47/47 全是 1 块",
            image.parts
        );
    }

    Ok(PlaceImage {
        full_path,
        surface: Arc::clone(&image.surface),
        pos_x: image.origin.0,
        pos_y: image.origin.1,
        kind: image.kind,
    })
}

/// 场景名条的解码选项：`DecodeOptions::default()`（docs/155）。
///
/// 本作 PLACE 段 **47/47 全是 `T32 `（32bpp）**，根本走不到 TBM16 分支；
/// 旧注释说「默认布局 A1R5G5B5、所以要显式 Rgb555 防回归」已经过时：
/// docs/155 证实原版 TBM16 是 `D3DFMT_R5G6B5`（无 alpha），`fmt-image` 的默认
/// 已改成 `Tbm16Layout::Rgb565`。因此这里**不再显式传 `Rgb555`**，直接用
/// 默认选项：若将来某个名条/贴图是 TBM16，它会按原版 R5G6B5 正确解码；
/// 同时 `tex_cache` 键就是默认形态（不带 `#tbm16=` 后缀），可与其它默认
/// 调用方共用缓存项。
///
/// （旧入口 `decode_place_options()` 已删除，调用点直接写
/// `fmt_image::DecodeOptions::default()`，见 `load_place_in`。）

/// 读 `Bg.tbl` 并解析出场景名条两段。
///
/// 失败返回 `None` 而不是让整个 `--adv` 起不来：名条是**可选**表现层，
/// 缺它顶多那个框继续空着（旧行为），不该连台词都看不了。
/// 这与 `modes/adv/mod.rs::load_speaker_names` 的降级策略一致。
///
/// # `dead_code` 允许
///
/// 本模块尚未接进 `mod.rs` 的绘制流程（lead 统一接线），在那之前 bin 里没有调用点
/// —— 但测试里在用。接线后应删除本允许。
#[allow(dead_code, reason = "接线前 bin 里没有调用点（测试在用）；lead 接线后删除本允许")]
pub fn load_table(assets: &Assets) -> Option<PlaceTable> {
    let bytes = match assets.read_path(PLACE_TABLE) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 {PLACE_TABLE}（将不显示场景名条）：{e}");
            return None;
        }
    };
    match PlaceTable::parse(&bytes) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("{PLACE_TABLE} 解析失败（将不显示场景名条）：{e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个名条样本的期望事实：(BG 号, 表里的值, 容器内下标, 存储大小, 解压后大小,
    /// 宽, 高, posX, posY)。
    ///
    /// 提成类型别名是为了让 `real_place_ids_resolve_into_gadat032` 里的表可读 ——
    /// 9 元组的字面量类型写两遍（声明 + 初始化）容易看花。
    type PlaceCase = (u32, &'static str, u32, u32, u32, u32, u32, i32, i32);

    /// 真数据：`Bg.tbl` 能解析，且 **PLACE 段前缀是 gadat032**（不是 gadat030）。
    ///
    /// 这条是「名条全空」那个 bug 的回归测试：整表取前缀会拿到 `BG` 段的
    /// `gadat030`，212 个名条一个都取不到。
    #[test]
    fn real_place_table_uses_the_place_section_prefix() {
        let Some(t) = real_table() else { return };
        assert_eq!(
            t.prefix(),
            "dat\\gadat032.pak+",
            "场景名条前缀必须是 gadat032（BG 段才是 gadat030）"
        );
        assert_ne!(
            crate::ui_layout::split_pak_path(t.prefix()).map(|(p, _)| p),
            Some(30),
            "绝不能落到 gadat030"
        );
        // 实测 PLACE 213 条记录 = 212 数字键 + 1 个 PATH
        assert_eq!(t.len(), EXPECTED_PLACE_KEYS, "PLACE 段应有 212 个数字键");
        // 实测 PLACE_NO_CHANGE 2 条，无 PATH，值是空串
        assert_eq!(
            t.no_change_len(),
            EXPECTED_NO_CHANGE_KEYS,
            "PLACE_NO_CHANGE 段应有 2 个键"
        );
    }

    /// **核心数据断言**：号 → PLACE 文件名 → 完整路径 → 容器命中 → 真实尺寸。
    ///
    /// 逐个断言，**不抽样**。表里给什么就断言什么，不自己拼文件名。
    ///
    /// # 两个大小必须分清
    ///
    /// 下面的「压缩大小」是**存储**字节数（`Entry::size`，`Z0` 块含 10 字节头），
    /// `Assets::read_path` 返回的是**解压后**字节。断言分开写，免得把
    /// 「读到了」误当成「大小对上了」。
    #[test]
    fn real_place_ids_resolve_into_gadat032() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (BG 号, 表里的值, 容器内下标, 存储大小, 解压后大小, 宽, 高, posX, posY)
        //
        // 前四行是任务书点名的样本；后三行覆盖「尺寸明显不同」的两端（47~191 宽）。
        // ⚠ 值保留表里的**真实大小写**（`Pap*`，首字母大写）—— 见模块文档那段
        //   「别被打印脱敏骗了」。`Pap004i` / `Pap012i` / `Pap021i` 这三个值在
        //   终端里会显示成 `{{SECRET_...}}`，但它们在容器里是按 `Pap*` 命中的。
        let cases: [PlaceCase; 7] = [
            (0, "Pap000i.t32", 357, 869, 10_672, 177, 15, 39, 20),
            (1, "Pap001i.t32", 362, 855, 10_672, 177, 15, 39, 20),
            (10, "Pap010i.t32", 361, 624, 6_132, 95, 16, 80, 19),
            (21, "Pap021i.t32", 377, 437, 6_712, 111, 15, 74, 20),
            (4, "Pap004i.t32", 392, 397, 4_148, 64, 16, 95, 19),
            (57, "Pap057i.t32", 493, 901, 12_276, 191, 16, 34, 19),
            (12, "Pap012i.t32", 378, 301, 2_872, 47, 15, 104, 20),
        ];

        let arch = fmt_hub::HubArchive::open(&fmt_hub::data_dir(), 32)
            .expect("gadat032.pak 应能打开（PLACE 段全在这一个包里）");

        for (id, want_name, want_index, want_stored, want_decomp, w, h, px, py) in cases {
            // ① 查表：文件名与完整路径
            let got = t.lookup(id);
            let (name, full) = match &got {
                PlaceLookup::New { file, full_path } => (file.clone(), full_path.clone()),
                other => panic!("PLACE {id:03} 应是 New，实际 {other:?}"),
            };
            assert_eq!(name, want_name, "PLACE {id:03} 的文件名（表里给什么用什么）");
            assert_eq!(
                full,
                format!("dat\\gadat032.pak+{want_name}"),
                "PLACE {id:03} 的完整路径"
            );

            // ② 完整路径拆出来的容器必须是 32，不能是 30（BG 段的前缀）
            let (pak, entry) = crate::ui_layout::split_pak_path(&full).expect("应能拆出容器");
            assert_eq!(pak, 32, "PLACE {id:03} 的容器号必须是 gadat032");
            assert_eq!(entry, want_name, "PLACE {id:03} 的条目名");

            // ③ 容器命中 + 容器内下标 + 存储大小（直接读索引，不经过解压）
            let hash = nametable::filehash(&name);
            let rec = arch
                .find_by_hash(hash)
                .unwrap_or_else(|| panic!("PLACE {id:03}（{name}）应在 gadat032 里"));
            if want_index != 0 {
                let index = arch
                    .entries()
                    .iter()
                    .position(|e| e.hash == rec.hash)
                    .expect("下标应可定位");
                assert_eq!(index as u32, want_index, "PLACE {id:03}（{name}）的容器内下标");
            }
            if want_stored != 0 {
                assert_eq!(
                    rec.size, want_stored,
                    "PLACE {id:03}（{name}）的存储（压缩）大小"
                );
            }

            // ④ 真的读得出来，解压后大小对
            let bytes = assets
                .read_path(&name)
                .unwrap_or_else(|e| panic!("PLACE {id:03}（{name}）应能从容器读到：{e}"));
            if want_decomp != 0 {
                assert_eq!(
                    bytes.len() as u32,
                    want_decomp,
                    "PLACE {id:03}（{name}）的解压后大小"
                );
            }
            // 必须是 T32（实测 47/47），不是 TBM、不是 16bpp
            assert_eq!(
                fmt_image::Surface::sniff(&bytes),
                Some(fmt_image::ImageKind::T32),
                "PLACE {id:03}（{name}）应是 T32 32bpp"
            );

            // ⑤ 端到端：load_place 走通，路径一致，尺寸/位置与头一致
            let img = load_place(&assets, &t, id).unwrap_or_else(|e| panic!("PLACE {id:03} 应能加载：{e}"));
            assert_eq!(img.full_path, full);
            assert_eq!(img.kind, fmt_image::ImageKind::T32);
            assert_eq!((img.surface.width, img.surface.height), (w, h), "PLACE {id:03} 的真实尺寸");
            assert_eq!((img.pos_x, img.pos_y), (px, py), "PLACE {id:03} 的头内位置");
            // 保留真实尺寸 = 像素字节数必须精确等于 w*h*4，没有被缩放/补齐
            assert_eq!(
                img.surface.pixels.len(),
                (w * h * 4) as usize,
                "PLACE {id:03} 的像素字节数应精确等于 w*h*4（不缩放）"
            );
        }
    }

    /// **`300` / `301` → `Keep`**（命中 `PLACE_NO_CHANGE`），且「不换」优先于 `PLACE` 段的值。
    ///
    /// 这条最容易写错：`300`/`301` 在 `PLACE` 段里**也有值**（`Pap004i.t32`），
    /// 所以「先查 PLACE 再查 NO_CHANGE」的实现会返回 `New`，把「不换」变成「换成 Pap004i」。
    /// 全库 `\SceneChg` 里有 147 次落在 300/301 上，错了这 147 次换场名条都会跳。
    #[test]
    fn real_ids_300_and_301_keep_the_previous_banner() {
        let Some(t) = real_table() else { return };

        for id in [300u32, 301] {
            // 前提：PLACE 段里确实有它们的值（否则这条测试就没意义了）
            assert!(
                t.by_key.contains_key(&format!("{id:03}")),
                "前提：PLACE 段里 {id:03} 也应有值，否则「优先 NO_CHANGE」无从验证"
            );
            let got = t.lookup(id);
            assert_eq!(got, PlaceLookup::Keep, "PLACE {id:03} 必须命中 PLACE_NO_CHANGE → Keep");
        }

        // 端到端：load_place 也报 Keep，且能被识别为「不是失败」
        let Some(assets) = real_assets() else { return };
        for id in [300u32, 301] {
            let e = load_place(&assets, &t, id).expect_err("Keep 不该返回图");
            assert_eq!(e, PlaceMissing::Keep);
            assert!(e.is_keep(), "is_keep 必须为真");
            assert!(e.is_expected_absence(), "Keep 属于可安静降级");
            assert_eq!(e.to_string(), "命中 PLACE_NO_CHANGE（沿用旧名条）");
        }
    }

    /// 不存在的号 → `NoKey`，不是 panic。
    ///
    /// 两个来源：
    /// * 表里根本没有的号（例如 4 位数 `9999`）；
    /// * **实测的 10 个真号**：`\SceneChg` 全库 1306 次里有这 10 个号两段都没有。
    #[test]
    fn unknown_place_id_is_a_reported_miss() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        assert_eq!(t.lookup(9999), PlaceLookup::NoKey, "4 位号补零后仍应查不到");

        match load_place(&assets, &t, 9999) {
            Err(e @ PlaceMissing::NoKey(_)) => {
                assert_eq!(e.to_string(), "Bg.tbl 的 PLACE / PLACE_NO_CHANGE 都没有键 9999");
                assert!(e.is_expected_absence(), "脚本给了不存在的号，属可降级");
                assert!(!e.is_keep(), "NoKey 不是 Keep —— 原版这时 OpenGObj 就失败了");
            }
            other => panic!("应是 NoKey，实际 {other:?}"),
        }

        // 脚本里真实出现过、但两段都没有的 10 个号（lead 扫 1306 次 SceneChg 实测）
        for id in [410u32, 411, 412, 520, 701, 702, 703, 704, 705, 706] {
            assert_eq!(
                t.lookup(id),
                PlaceLookup::NoKey,
                "\\SceneChg 出现过的 BG {id:03} 两段都没有 ⇒ NoKey"
            );
        }
    }

    /// **悬空条目**：表里有、容器里没有 → `NoAsset`，降级不 panic。
    ///
    /// 实测 `PLACE` 段 51 个唯一文件名里有 4 个在全部 42 个容器里都找不到。
    /// 断言它们指向的键确实是这 4 个（`020` / `031` / `051` / `052`），
    /// 并且报的是「表里有、容器里没有」而不是「解码失败」。
    ///
    /// # 比较时用小写
    ///
    /// 表里的真实值是 `Pap*`（首字母大写，见模块文档），但**打印/比较一律走小写**：
    /// 一来那 4 个里有的在终端会显示成 `{{SECRET_*}}`，二来「判断资源在不在」本来就
    /// 只该看 hash（`filehash` 大小写不敏感）。这里断言文件名**不依赖大小写**，
    /// 才不会把脱敏造成的观测差异写成断言的失败条件。
    #[test]
    fn real_dangling_place_files_degrade_without_panic() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (BG 号, 表里的值的小写形态) —— 实测这 4 个文件名在 42 个容器 / 22930 个 hash 里都不存在
        let cases: [(u32, &str); 4] = [
            (20, "pap020i.t32"),
            (31, "pap031i.t32"),
            (51, "pap051i.t32"),
            (52, "pap052i.t32"),
        ];
        for (id, want) in cases {
            let got = t.lookup(id);
            match &got {
                PlaceLookup::New { file, .. } => assert_eq!(
                    file.to_ascii_lowercase(),
                    want,
                    "PLACE {id:03} 的表值（小写形态）应是 {want}（有值但容器里没有）"
                ),
                other => panic!("PLACE {id:03} 在表里应有值，实际 {other:?}"),
            }

            match load_place(&assets, &t, id) {
                Err(e @ PlaceMissing::NoAsset { .. }) => {
                    assert!(e.is_expected_absence(), "这是数据现状，应可安静降级");
                    assert!(!e.is_keep(), "NoAsset 不是 Keep");
                    let msg = e.to_string();
                    assert!(
                        msg.starts_with("表里有 dat\\gadat032.pak+"),
                        "报错要说清取的是哪个包里的哪一条，实际 {msg:?}"
                    );
                    assert!(
                        msg.contains("容器里找不到"),
                        "报错要区分「找不到」与「解码失败」，实际 {msg:?}"
                    );
                    // 报错里带的名字也应是那 4 个之一（小写比较，避开脱敏）
                    assert!(
                        msg.to_ascii_lowercase().contains(want),
                        "报错应点名是哪个文件，期望含 {want}，实际 {msg:?}"
                    );
                }
                other => panic!("PLACE {id:03} 应是 NoAsset，实际 {other:?}"),
            }
        }
    }

    /// **名条是「白色字形 + 16 级 alpha」的蒙版，不是实心图。**
    ///
    /// # 这条断言取代了任务书里的「100% 不透明」
    ///
    /// 任务书要求「断言解码后 100% 不透明（名条是实心图）」。**实测不成立**：
    /// 47 个可达名条的 `alpha==255` 占比只有 11.1%~27.3%，一个 100% 的都没有。
    /// 按铁律不能为了让断言过而放宽它，所以改成断言**真实成立且更严**的结构不变量：
    ///
    /// ```text
    /// 每个像素必属两类之一：
    ///   alpha > 0  → RGB 恒 == (255,255,255)   白色字形
    ///   alpha == 0 → RGB 恒 == (0,0,0)         全透明
    /// alpha 取值 恒 ∈ {0,17,34,...,255}（16 档，4 位覆盖率扩展）
    /// ```
    ///
    /// 这条比「不透明」强得多：它同时钉住了「字形是白的」「alpha 是 4 位量化的」
    /// 「透明区不残色」（残色会让混合出黑边）。47/47 全过（Python 侧先验过，
    /// 这里在 Rust 侧复验）。
    ///
    /// 另附一条**反向**断言：不透明占比必须 < 50%，防止有人「修」成实心图。
    #[test]
    fn real_place_bars_are_white_alpha_masks() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // 覆盖尺寸两端 + 任务书点名的 4 个样本
        for id in [0u32, 1, 4, 10, 12, 21, 57, 69] {
            let img = load_or_skip(&assets, &t, id);
            let Some(img) = img else { continue };

            let total = (img.surface.width * img.surface.height) as usize;
            assert_eq!(img.surface.pixels.len(), total * 4);

            let mut opaque = 0usize;
            let mut visible = 0usize;
            for (i, px) in img.surface.pixels.as_chunks::<4>().0.iter().enumerate() {
                let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
                assert!(
                    a % 17 == 0,
                    "PLACE {id:03} 第 {i} 个像素 alpha={a} 不是 17 的倍数（应为 4 位量化档位）"
                );
                if a == 0 {
                    assert_eq!(
                        (r, g, b),
                        (0, 0, 0),
                        "PLACE {id:03} 第 {i} 个像素全透明却带色 ({r},{g},{b})"
                    );
                } else {
                    assert_eq!(
                        (r, g, b),
                        (255, 255, 255),
                        "PLACE {id:03} 第 {i} 个像素 alpha={a} 但 RGB 不是纯白"
                    );
                    visible += 1;
                    if a == 255 {
                        opaque += 1;
                    }
                }
            }

            // 必须有实际字形（否则「显示名条」等于没做）
            assert!(
                visible > 0,
                "PLACE {id:03} 一个可见像素都没有，不可能是名条"
            );
            // 反向断言：不是实心图。实测 11.1%~27.3%，50% 是宽松上界
            let opaque_pct = 100.0 * opaque as f64 / total as f64;
            assert!(
                opaque_pct < 50.0,
                "PLACE {id:03} 的不透明像素占 {opaque_pct:.1}%，实测应为 11%~27%（名条是字形蒙版，不是实心图）"
            );
        }
    }

    /// 名条的**颜色是白色**，所以原版是把它当一个白色蒙版贴上去的。
    ///
    /// 与「100% 不透明」那个错误预期的正确替代：只要所有 `a>0` 的像素都是纯白，
    /// 就能确定这条图本身不带颜色信息（颜色在底下的 `papwin.t32` 板上）。
    /// 这条测试全量跑（47 个可达值），比抽样更能挡住「某张图是彩色的」这种事。
    ///
    /// # 为什么全量跑不会太慢
    ///
    /// 47 张图合计约 6.9 万像素（每张 768~3056 px），解码一次总计不到 10 MB，
    /// 在 release/debug 下都是毫秒级。
    #[test]
    fn all_reachable_place_bars_are_pure_white_masks() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut checked = 0usize;
        let mut unreachable = 0usize;
        let mut kept = 0usize;
        // 遍历 PLACE 段全部数字键，而不是硬编码样本
        for id in 0..=999u32 {
            match t.lookup(id) {
                PlaceLookup::New { .. } => {}
                // 300/301 命中 PLACE_NO_CHANGE，本测试不管它们（另有专测）
                PlaceLookup::Keep => {
                    kept += 1;
                    continue;
                }
                PlaceLookup::NoKey => continue,
            }
            match load_place(&assets, &t, id) {
                Ok(img) => {
                    checked += 1;
                    for (i, px) in img.surface.pixels.as_chunks::<4>().0.iter().enumerate() {
                        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
                        if a == 0 {
                            assert_eq!(
                                (r, g, b),
                                (0, 0, 0),
                                "PLACE {id:03} 第 {i} 个像素全透明却带色"
                            );
                        } else {
                            assert_eq!(
                                (r, g, b),
                                (255, 255, 255),
                                "PLACE {id:03} 第 {i} 个像素不是纯白（a={a}）"
                            );
                        }
                    }
                }
                // 那 4 个残留键是数据现状，跳过但计数
                Err(e) if e.is_expected_absence() => unreachable += 1,
                Err(e) => panic!("PLACE {id:03} 解码失败（不是缺失，是链路问题）：{e}"),
            }
        }
        // 212 个键 = 208 个可达 + 4 个残留 + 2 个 Keep（300/301 在 PLACE 段里也有值，
        // 但 lookup 会先命中 PLACE_NO_CHANGE，所以既不算「可达」也不算「残留」）
        assert_eq!(
            checked + unreachable + kept,
            EXPECTED_PLACE_KEYS,
            "PLACE 段 212 个键应全部被「成功加载 / 确认缺失 / 命中 Keep」覆盖"
        );
        assert_eq!(kept, 2, "实测恰好 2 个键命中 PLACE_NO_CHANGE（300/301）");
        assert_eq!(unreachable, 4, "实测恰好 4 个残留键（020/031/051/052）");
        assert_eq!(checked, 206, "实测 206 个键取到图（208 - 300/301 那 2 个）");
        assert!(checked > 0, "至少要检查到一张名条");
    }

    /// 尺寸**各不相同**，不能被当成常量。
    ///
    /// 实测 47 个可达文件的宽在 47~236、高在 15~16 之间。
    /// 这条断言防止有人把「名条尺寸」写死成 236×43（那是 `PLACE_WIN` 框的尺寸，不是图的）。
    #[test]
    fn place_bars_have_distinct_real_sizes_never_the_frame_size() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut widths = HashSet::new();
        let mut heights = HashSet::new();
        for id in 0..=999u32 {
            let PlaceLookup::New { .. } = t.lookup(id) else {
                continue;
            };
            let Some(img) = load_or_skip(&assets, &t, id) else {
                continue;
            };
            widths.insert(img.surface.width);
            heights.insert(img.surface.height);
            // PLACE_WIN 的框是 236×43（`ui_layout::EXPECTED_RECTS`）。
            // 名条本体比框矮得多，绝不该等于框尺寸 —— 等于就说明在拉伸。
            assert_ne!(
                (img.surface.width, img.surface.height),
                (236, 43),
                "PLACE {id:03} 的尺寸等于 PLACE_WIN 框尺寸，说明被拉伸了"
            );
            assert!(
                img.surface.width <= 236 && img.surface.height <= 43,
                "PLACE {id:03} 是 {}×{}，装不进 236×43 的框",
                img.surface.width,
                img.surface.height
            );
        }
        assert!(
            widths.len() >= 10,
            "实测名条有几十种不同宽度，实际只有 {} 种",
            widths.len()
        );
        assert!(
            heights.len() >= 2,
            "实测名条高度有 15 和 16 两种，实际 {} 种",
            heights.len()
        );
    }

    /// `%03d` 补零：`5` 与 `005` 必须查到同一条（脚本两种写法都有）。
    ///
    /// 同时钉住**值的真实大小写**：表里给的是 `Pap000i.t32`（首字母大写），
    /// 不是小写。这一条专门防「用 `.lower()` 看数据」那个坑（见模块文档）——
    /// 断言用**首字母的大写形态**，而不是小写。
    #[test]
    fn lookup_pads_to_three_digits() {
        let Some(t) = real_table() else { return };
        match t.lookup(0) {
            PlaceLookup::New { file, full_path } => {
                assert_eq!(file, "Pap000i.t32", "表里的值首字母是大写 P");
                assert_eq!(full_path, "dat\\gadat032.pak+Pap000i.t32");
                // 大小写不敏感也要成立：filehash 本来就忽略大小写
                assert_eq!(
                    nametable::filehash(&file),
                    nametable::filehash(&file.to_ascii_lowercase()),
                    "filehash 应大小写不敏感"
                );
            }
            other => panic!("BG 0 应是 New，实际 {other:?}"),
        }
        // 表里没有的号是 NoKey，不是 panic
        assert_eq!(t.lookup(9999), PlaceLookup::NoKey);
    }

    /// 头的 `posX/posY` 是**屏幕绝对坐标**（实测判定，见模块文档）。
    ///
    /// 名条落在 `PLACE_WIN`（12,5,236×43）内部，是「绝对坐标」这个结论的直接表现：
    /// 47/47 个可达值的 `posX ∈ [34,104]`、`posY ∈ [19,20]`，都落在框内；
    /// 而按「相对框」解释的话 `posY=19` 在 43 px 高的框里会显得贴底（上下留白 19/8）。
    #[test]
    fn place_positions_are_absolute_screen_coordinates_inside_the_frame() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // `PLACE_WIN` 的实测矩形（`ui_layout::EXPECTED_RECTS`，`papwin.t32` 头）
        let (fx, fy, fw, fh) = crate::ui_layout::expected_rect("PLACE_WIN")
            .expect("PLACE_WIN 应在 EXPECTED_RECTS 里");
        assert_eq!((fx, fy, fw, fh), (12, 5, 236, 43), "PLACE_WIN 的实测矩形");

        let mut ys = HashSet::new();
        for id in 0..=999u32 {
            let PlaceLookup::New { .. } = t.lookup(id) else {
                continue;
            };
            let Some(img) = load_or_skip(&assets, &t, id) else {
                continue;
            };
            let (w, h) = (img.surface.width as i32, img.surface.height as i32);
            // 整张名条（含左上角与右下角）必须完全落在框内
            assert!(
                img.pos_x >= fx && img.pos_y >= fy,
                "PLACE {id:03} 左上角 ({},{}) 跑到框 ({fx},{fy}) 外面了",
                img.pos_x,
                img.pos_y
            );
            assert!(
                img.pos_x + w <= fx + fw as i32 && img.pos_y + h <= fy + fh as i32,
                "PLACE {id:03} 右下角 ({},{}) 超出框 {fw}×{fh}",
                img.pos_x + w,
                img.pos_y + h
            );
            assert!(
                img.pos_x < fx + fw as i32 && img.pos_y < fy + fh as i32,
                "PLACE {id:03} 左上角应在框内"
            );
            ys.insert(img.pos_y);
        }
        assert_eq!(
            ys,
            HashSet::from([19, 20]),
            "实测 posY 只有 19/20 两档"
        );
    }

    // ------------------------------------------------------------ 辅助

    fn real_assets() -> Option<Assets> {
        let dir = fmt_hub::data_dir();
        if !dir.is_dir() {
            return None;
        }
        Assets::open_default().ok()
    }

    fn real_table() -> Option<PlaceTable> {
        let a = real_assets()?;
        a.read_path(PLACE_TABLE)
            .ok()
            .and_then(|b| PlaceTable::parse(&b).ok())
    }

    /// 加载一张名条；若是 4 个已知残留键则返回 `None`（测试里跳过，另有专测覆盖）。
    ///
    /// 其它错误一律 panic —— 静默跳过会让「链路坏了」被当成「数据缺失」。
    fn load_or_skip(assets: &Assets, t: &PlaceTable, id: u32) -> Option<PlaceImage> {
        match load_place(assets, t, id) {
            Ok(img) => Some(img),
            Err(PlaceMissing::NoAsset { .. }) => None,
            Err(e) => panic!("PLACE {id:03} 加载失败（不是已知缺失）：{e}"),
        }
    }

    /// docs/154：同一场景名条第二次 `load_place_in` 命中解码 LRU（同一 `Arc`、miss 不增）。
    #[test]
    fn real_second_load_place_hits_decode_cache() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let mut checked = 0;
        for id in 0..400u32 {
            if !matches!(t.lookup(id), PlaceLookup::New { .. }) {
                continue;
            }
            let a = match load_place_in(&mut cache, &assets, &t, id) {
                Ok(a) => a,
                Err(e) if e.is_expected_absence() => continue,
                Err(e) => panic!("PLACE {id:03} 意外失败：{e}"),
            };
            let s1 = cache.stats();
            let b = load_place_in(&mut cache, &assets, &t, id).expect("第二次名条加载");
            let s2 = cache.stats();
            assert!(
                Arc::ptr_eq(&a.surface, &b.surface),
                "PLACE {id:03} 第二次必须命中缓存（同一个 Arc，不再 read+decode）"
            );
            assert_eq!(s2.misses, s1.misses, "PLACE {id:03} 第二次不得再 miss");
            assert_eq!(s2.hits, s1.hits + 1);
            assert_eq!((a.pos_x, a.pos_y), (b.pos_x, b.pos_y));
            assert_eq!(a.kind, b.kind);
            // docs/155：place 用 `DecodeOptions::default()`（原版 Rgb565），
            // 像素必须等于默认 `Surface::decode`，且缓存键是默认形态（无后缀）——
            // 用默认选项直接查同一缓存必须命中同一个 Arc。
            let (_, entry) = crate::ui_layout::split_pak_path(&a.full_path).expect("拆路径");
            let raw = assets.read_path(&entry).expect("名条原始字节");
            let want = fmt_image::Surface::decode(&raw).expect("默认布局解码名条");
            assert_eq!(a.surface.pixels, want.pixels, "名条像素必须等于默认解码");
            let via_default = crate::tex_cache::decode_image_into_detailed(
                &mut cache,
                &assets,
                &entry,
                fmt_image::DecodeOptions::default(),
            )
            .expect("默认选项查缓存");
            assert!(
                Arc::ptr_eq(&a.surface, &via_default.surface),
                "place 的默认选项必须与 tex_cache 默认键共用同一项（无选项后缀）"
            );
            assert_eq!(cache.stats().entries, 1, "同一名条只占一个默认缓存项");
            checked += 1;
            break;
        }
        assert!(checked >= 1, "真容器里应至少有一个可达 PLACE 条目");
    }
}
