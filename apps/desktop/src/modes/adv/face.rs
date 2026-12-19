//! 说话人小头像：`Face.tbl:MINIFACE` → 文件名 → **`gadat031.pak`** → RGBA8。
//!
//! # 这个模块补的是「最后一段」
//!
//! `adv_driver` 早就会在遇到 `\Face(a,b,c,d)` 时把 `a` 存进
//! [`crate::adv_driver::AdvState::face_id`]，但 `modes/adv` 只打印过它，
//! 没有绘制路径 —— 所以画面上的 `FACE_WIN` 一直是个**空框**。
//! 本模块负责「号 → 文件名 → 容器 → 画布」这一段，[`crate::modes::adv`]
//! 负责「画在哪一层、什么时候重载」。
//!
//! # 为什么是 MINIFACE，不是 FACE
//!
//! `Face.tbl` 有两个段，**两个段都指向同一个 `gadat031.pak`**
//! （实测两段的 `PATH` 值逐字节相同，都是 `dat\gadat031.pak+`，
//! 所以这里没有背景那张表「段级前缀不同」的陷阱 —— 对比
//! [`super::bg`] 模块文档里 `PLACE`/`BG` 前缀不同导致全黑的那个坑）：
//!
//! | 段 | 记录数 | 数字键 | 实测尺寸 | 用途 |
//! |---|---|---|---|---|
//! | `FACE` | 287 | 286 | **各不相同**，W 207–475 / H 347–480 | 大立绘，画在**框外** |
//! | `MINIFACE` | 304 | 303 | **282/282 可达样本恒 102×120** | 说话人小头像，画在 `FACE_WIN` 里 |
//!
//! `FACE_WIN` 的框只有 **108×124**（`pafwin.t32`，位置 `15,341`）。
//! 大立绘（386×475 那批）**塞不进去**，所以框里该放的是 `MINIFACE`。
//! `\Face` 的 **arg1 就是 MINIFACE 号**（`docs/33` §3.3 的代码证据：
//! `sub_426E40(adv->arg1_532)`，注释写明是「小头像」），本模块只用 arg1。
//!
//! # ⚠ `000` 是「不显示」，不是「表里没有」
//!
//! `docs/33` §3.3 实测：`\Face` 的 arg1 有 411 次落空，**全是 `000`**，
//! 而 `MINIFACE` 段的键**从 `001` 起**（本模块的测试把这条钉住了：
//! `lookup(0)` 恒为 `None`）。所以 `000` 的语义是「这一屏没有头像」，
//! 调用方应当**安静地不画**，不能报错、不能画个占位图。
//! 这个判断放在 [`is_visible_id`] 里，而不是让调用方自己写 `!= 0`，
//! 免得以后有人把「0 查不到」误当成数据损坏。
//!
//! # 悬空条目：表里有、容器里没有
//!
//! 实测 **282/303 可达**（21 个不可达，见测试
//! `real_all_reachable_minifaces_are_102x120`）。任务书点名的
//! `667 → paf21_02.t32` 就在其中。
//!
//! 这些条目和 [`super::bg`] 里那 14 个是同一类：**表里有键、值是形态合法的
//! 文件名、容器里没有这条 hash**。判断依据只看「**容器里有没有这个 hash**」，
//! 不看打印出来的字符串长什么样 —— 某些文件名在工具输出里会被密钥脱敏成
//! `{{SECRET_...}}` 形式，那是**观测假象，不是游戏数据**（`bg.rs` 模块文档
//! 记了这件事被误读成「未替换占位符」的经过）。本模块的名字全是小写
//! `pafNN_MM.t32`，不受脱敏影响，但这条判断纪律照样适用。
//!
//! 这类明确报成 [`FaceMissing::NoAsset`]，调用方降级为「不画头像」并打印原因：
//! **不 panic，也不静默**。
//!
//! # 格式：`T32 ` 是 32bpp，**不需要** `Tbm16Layout` 那套处理
//!
//! `Tbm16Layout`（`Rgb565`/`Rgb555`/`A1R5G5B5`/`X1R5G5B5`）只对 **`TBM ` 16bpp**
//! 有意义：原版加载器对 `colorBits == 16` 请求的是 `D3DFMT_R5G6B5`，`fmt-image`
//! 自 docs/155 起默认 `Rgb565`；[`super::bg`] 自 docs/165 起也走
//! `DecodeOptions::default()`（不再显式 `Rgb555`，`Rgb555` 仅留作显式对照；
//! 旧注释说「`bg` 里有一段 `with_tbm16(Rgb555)`」已过时）。`MINIFACE` 完全不同：
//!
//! * magic **282/282 全是 `T32 `**（32bpp `BGRA8888`，测试
//!   `real_all_reachable_minifaces_are_102x120` 逐条断言）；
//! * `T32 ` 的 alpha 是**独立的第 4 字节**，跟 bit15 没有关系，
//!   所以 `fmt-image` 的默认解码路径就是对的，**不需要也不应该**指定
//!   `Tbm16Layout`（那个选项只在 `colorBits == 16` 的 TBM 上生效，
//!   对 `T32 ` 是死参数）。
//!
//! # alpha 是**直通**（非预乘），所以**不能** `unpremultiply`
//!
//! 实测半透明像素里存在 `max(R,G,B) > A` 的样本
//! （如 `paf04_15.t32` 有 2007 个 `(147,201,242,95)` 这种），
//! 预乘表示要求所有通道 `<= alpha`，所以这**证明不是预乘**。
//! `rt-gfx` 的 sprite 管线用 `SrcAlpha/OneMinusSrcAlpha`（直通公式），
//! 正好对得上：贴图原样上传即可。
//! 这与字体层必须 `unpremultiply`（`fmt-font` 出的是预乘像素）是两件相反的事，
//! 别把那边的手法套过来 —— 套了会让半透明边缘变亮。
//!
//! # 画在哪：`FACE_WIN` 矩形 + 居中
//!
//! `FACE_WIN` = `15,341,108,124`（[`crate::ui_layout::EXPECTED_RECTS`]）。
//! 头像 102×120 居中 → 偏移 `((108-102)/2, (124-120)/2)` = **`(+3, +2)`**，
//! 落在 `(18,343)`。
//!
//! 这个数不是算出来的而已：**282/282 张 MINIFACE 的 T32 头里 `pos` 就是
//! `(18,343)`**（测试里逐条比对），即游戏自己存的位置与「框内居中」完全一致。
//! 本模块用「居中」来算位置（对任何尺寸都成立、也不会被坏头带偏），
//! 那位头字段则当**交叉验证**用：两者一旦不一致，就是数据或假设出了问题。
//!
//! # 层序：头像在**框之上**
//!
//! MINIFACE 的 T32 头 `priority` 是 **4368**，`FACE_WIN`（`pafwin.t32`）是
//! **4352** —— 数值大 = 后画 = 在上。所以头像必须画在
//! **UI 窗口之后**（`pafwin.t32` 内部还有一层 alpha≈204 的玻璃底色，
//! 头像压在它下面会被整体压暗 20%）。
//! 4368 也正好等于 `TALK_WIN`，与「小头像和对话框同一层」的直觉一致。

use std::collections::HashMap;
use std::sync::Arc;

use crate::assets_source::Assets;

/// MINIFACE 画布宽度（实测 282/282 可达样本恒 102）。
pub const MINIFACE_WIDTH: u32 = 102;
/// MINIFACE 画布高度（实测 282/282 可达样本恒 120）。
pub const MINIFACE_HEIGHT: u32 = 120;

/// `Face.tbl` 里小头像所在的段名。
const MINIFACE_SECTION: &str = "MINIFACE";
/// `Face.tbl` 里大立绘所在的段名。
///
/// 本模块**不画**它（386×475 塞不进 108×124，见模块文档），但照样解析出来：
/// 下一个任务（框外立绘）要用同一张表的同一份解析结果，
/// 那时改的是调用方，不是这里。
const FACE_SECTION: &str = "FACE";

/// `FACE_WIN` 在 [`crate::ui_layout::EXPECTED_RECTS`] 里的键。
const FACE_WIN_KEY: &str = "FACE_WIN";

/// `Face.tbl` 自己的位置。
///
/// 与 [`super::bg`] 里读 `Bg.tbl` 的做法一致：不先查 `ga_base.tbl`
/// 的 `TEX32.*` 再跳一次。那条链路最终只换来一个「容器号 + 条目名」，
/// 而 [`Assets`] 本来就是按文件名在各容器里找（`AssetKey::Path` 走 hash），
/// 多一跳只多一个失败点。
const FACE_TABLE: &str = "Face.tbl";

/// 缓存上限（按脸数）。
///
/// 一张 MINIFACE 解码后是 102×120×4 = 48,960 字节。
/// 同屏永远只有一张头像，所以常用集合极小；给 8 是留出
/// 「A/B 两人来回对话」的余量（8 × 49 KB ≈ 383 KB）。
/// 超过就整表清空 —— 简单、有界、不会像无上限 `HashMap` 那样
/// 走完一整条剧情线后把 282 张全留在内存里。
const CACHE_LIMIT: usize = 8;

/// 一张小头像的加载结果。
#[derive(Debug, Clone)]
pub struct MinifaceImage {
    /// 拼好前缀后的完整路径（例如 `dat\gadat031.pak+paf01_01.t32`）。
    ///
    /// 与 [`super::bg::BgImage::full_path`] 同样的理由：容器号与条目名
    /// 都从这条路径派生（`gadat031.pak+xxx` 已同时含两者），存两份会不一致。
    /// 日志里也必须带上它 —— 「头像没显示」时，它能一眼说明是
    /// 取错了容器还是取错了条目。
    pub full_path: String,
    /// 解码后的 RGBA8 画布（实测 102×120，直通 alpha）。
    /// docs/154 起是进程级解码 LRU 里共享的 `Arc`（`Clone` 不再拷 49 KB 像素）。
    pub surface: Arc<fmt_image::Surface>,
    /// T32 头自带的绘制坐标 `(pos_x, pos_y)`（F1：优先使用头内坐标，居中仅作 fallback）。
    pub pos: Option<(i32, i32)>,
}

impl MinifaceImage {
    /// 优先返回 T32 头的 `pos`，拿不到时回退到 `FACE_WIN` 内居中计算。
    #[allow(dead_code, reason = "Step 3 Batch 2 F1 接线前预留")]
    pub fn resolved_position(&self) -> Option<(f32, f32)> {
        self.pos
            .map(|(x, y)| (x as f32, y as f32))
            .or_else(|| draw_position((self.surface.width, self.surface.height)))
    }
}

/// 头像取不到时的**具体**原因。
///
/// 单独建 enum 而不是拼字符串，是因为调用方要对不同情形说不同的话：
/// 「`\Face(000)` 表示不显示」「脚本给了表里没有的号」「表里有但容器里没有」
/// 是三件事，混成一句会让排查的人无从下手。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FaceMissing {
    /// `Face.tbl` 读不到或解析不了（整体失败，与具体号无关）。
    NoTable(String),
    /// `Face.tbl:[MINIFACE]` 里没有 `"%03d"` 这个键。
    ///
    /// 注意 `000` 也走这一条 —— 但它**不是错误**，是「不显示」的合法编码。
    /// 正因如此，调用方在调 [`load_miniface`] 之前必须先用
    /// [`is_visible_id`] 把 `0` 拦掉；直接拿 `0` 来查是本模块文档里
    /// 反复强调的那个误用。
    NoKey(String),
    /// 表里有这个键，但值在容器里找不到。
    ///
    /// 实测 21/303 条（含任务书点名的 `667 → paf21_02.t32`）。
    /// 值本身是**合法文件名**，只是文件在容器里被删减了 ——
    /// 与 `bg.rs` 那 14 个同源，判断依据是 hash 不在容器里，
    /// 不是「值长得像不像占位符」。
    NoAsset {
        /// 表里的值
        name: String,
        /// 拼好的完整路径
        full_path: String,
    },
    /// 找到了、但解码失败（真错误，不是缺失）。
    Decode(String),
}

impl FaceMissing {
    /// 是否属于「数据里本来就没有 / 就是不该显示」这一类（可以安静降级）。
    ///
    /// 区分它是有意义的：`NoAsset` / `NoKey` 是数据现状，按原版语义
    /// 就该画不出头像；`NoTable` / `Decode` 是本实现的链路出了问题，
    /// 需要让人看见。
    pub fn is_expected_absence(&self) -> bool {
        matches!(self, Self::NoAsset { .. } | Self::NoKey(_))
    }
}

impl std::fmt::Display for FaceMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTable(m) => write!(f, "读不到 Face.tbl：{m}"),
            Self::NoKey(k) => write!(f, "Face.tbl:[MINIFACE] 里没有键 {k}"),
            Self::NoAsset { name, full_path } => {
                write!(f, "表里有 {full_path}，但容器里找不到 {name}")
            }
            Self::Decode(m) => write!(f, "头像解码失败：{m}"),
        }
    }
}

/// 解析好的 `Face.tbl`：**两段各自的**数字键 → 文件名。
///
/// # 为什么把 `FACE` 段也解析出来
///
/// 两段共用同一个 `PATH`（本表**不是**段级前缀不同的那种，见模块文档），
/// 解析它的成本是「多遍历一遍已解析好的记录」；而下一个任务（框外大立绘）
/// 需要的正是这份映射。留一个空壳接口、等那时再改解析代码，
/// 等于让同一份字节被解析两遍、两处可能对不上。
///
/// # 为什么 `prefix` 只有一个
///
/// 因为实测两段的 `PATH` **逐字节相同**（都是 `dat\gadat031.pak+`）。
/// 这里在 `parse` 里显式校验「两段的 PATH 必须一致」：如果不一致，
/// 说明这张表的形态变了，那时得改成段级前缀 —— **宁可报错也不猜**
/// （`bg.rs` 就是因为整表取一个前缀，让 218 张背景全指向了错的容器）。
pub struct FaceTable {
    /// 两段共用的 `PATH` 值，例如 `dat\gadat031.pak+`
    prefix: String,
    /// MINIFACE：3 位十进制键 → 文件名（表里给什么就是什么）
    miniface: HashMap<String, String>,
    /// FACE：同上。本模块不画，但下一个任务要用。
    face: HashMap<String, String>,
}

impl FaceTable {
    /// 从 `Face.tbl` 的原始字节解析。
    pub fn parse(data: &[u8]) -> Result<Self, FaceMissing> {
        let tbl = fmt_tbl::Iidx::parse(data)
            .map_err(|e| FaceMissing::NoTable(format!("IIDX 解析失败：{e}")))?;

        let mini_prefix = section_prefix(&tbl, MINIFACE_SECTION)?;
        let face_prefix = section_prefix(&tbl, FACE_SECTION)?;
        // 实测两段相同；不同就意味着这张表的形态变了，必须让人知道，
        // 不能悄悄退化成「整表一个前缀」（那正是 bg 全黑的原因）。
        if mini_prefix != face_prefix {
            return Err(FaceMissing::NoTable(format!(
                "MINIFACE 与 FACE 段的 PATH 不一致（{mini_prefix:?} vs {face_prefix:?}），\
                 本实现按「两段共用 gadat031」设计，需要改成段级前缀"
            )));
        }

        let miniface = numeric_entries(&tbl, MINIFACE_SECTION);
        if miniface.is_empty() {
            return Err(FaceMissing::NoTable("MINIFACE 段一条数字键都没有".into()));
        }
        let face = numeric_entries(&tbl, FACE_SECTION);

        Ok(Self {
            prefix: mini_prefix,
            miniface,
            face,
        })
    }

    /// 段前缀（`dat\gadat031.pak+`）。测试与诊断用。
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// MINIFACE 数字键总数（实测 303）。
    pub fn miniface_len(&self) -> usize {
        self.miniface.len()
    }

    /// FACE 数字键总数（实测 286）。
    ///
    /// 存在的理由是给「两段共用前缀」这条断言一个可观测的量，
    /// 以及给下一个任务（框外大立绘）留出入口。
    pub fn face_len(&self) -> usize {
        self.face.len()
    }

    /// 表里**实际存在**的 MINIFACE 号，升序。
    ///
    /// # 为什么需要它
    ///
    /// 键是**稀疏**的：`001..014`、`021..030`、…… 中间有整段空档
    /// （实测最小 `001`、最大 `751`，但只有 303 个）。所以
    /// 「从 1 往上递增直到 `lookup` 返回 `None`」这种写法会在第一个空档
    /// （`015`）就提前停下，只测到 14 条而**看起来**通过了 ——
    /// 那是最坏的一种测试：它绿着，但覆盖数是错的。
    ///
    /// 这里把键集本身交出去，全量测试按真实键遍历。
    #[allow(dead_code, reason = "全量测试按真实键集遍历要用；运行期不需要枚举")]
    pub fn miniface_ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self
            .miniface
            .keys()
            .filter_map(|k| k.parse::<u32>().ok())
            .collect();
        ids.sort_unstable();
        ids
    }

    /// MINIFACE 号 → 表里的值。
    ///
    /// # 为什么要 `%03d` 补零
    ///
    /// `\Face` 的实参在脚本里是 `\Face(001,...)` 这种**带前导零**的写法，
    /// `rt-vm` 解析后变成 `u32` 的 `1`。表里的键一律 3 位补零，
    /// 所以查表必须按 `"%03d"` 补回去（原版也是 `wsprintfA(key,"%03d",...)`）。
    ///
    /// 超过 3 位时 `{:03}` 不截断（`1000` → `"1000"`），查不到就正常降级。
    pub fn lookup(&self, face_id: u32) -> Option<&str> {
        self.miniface
            .get(&format!("{face_id:03}"))
            .map(|s| s.as_str())
    }

    /// FACE 号 → 表里的值（大立绘，本模块不画）。
    ///
    /// 与 [`Self::lookup`] 同一套补零规则；`face_len()` 是它的伴生量。
    #[allow(
        dead_code,
        reason = "大立绘是下一个任务；解析已经做了，接口先摆出来，免得两处各解析一遍"
    )]
    pub fn lookup_face(&self, face_id: u32) -> Option<&str> {
        self.face.get(&format!("{face_id:03}")).map(|s| s.as_str())
    }

    /// 表里的值 → 完整路径（前缀 + 文件名）。
    pub fn full_path(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }
}

/// 取某一段的 `PATH` 值。
fn section_prefix(tbl: &fmt_tbl::Iidx<'_>, section: &str) -> Result<String, FaceMissing> {
    tbl.entries_in(section)
        .find(|e| e.name == Some("PATH"))
        .map(|e| e.value_latin1())
        .ok_or_else(|| {
            FaceMissing::NoTable(format!("{section} 段没有 PATH（没有它就无法定位容器）"))
        })
}

/// 取某一段里所有「数字键 → 值」，跳过 `PATH`。
///
/// 用 `Entry::name` 而不是把 `key` 哈希反解：`fmt-tbl` 已经把名字给我了。
fn numeric_entries(tbl: &fmt_tbl::Iidx<'_>, section: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for e in tbl.entries_in(section) {
        let Some(name) = e.name else { continue };
        if name == "PATH" {
            continue;
        }
        out.insert(name.to_string(), e.value_latin1());
    }
    out
}

/// `\Face` 的 arg1 是否表示「要显示一张头像」。
///
/// # 为什么单独一个函数
///
/// `0` 不是错误，是**合法的「不显示」**（`MINIFACE` 的键从 `001` 起）。
/// 这条语义如果散落在各调用点的 `!= 0` 里，迟早有一处漏写，
/// 表现是「控制台刷一堆「表里没有键 000」」—— 看起来像数据坏了，
/// 其实是正常的一屏。收在这里，测试也只需要钉一个地方。
pub fn is_visible_id(face_id: u32) -> bool {
    face_id != 0
}

/// 头像在屏幕上的左上角位置（`FACE_WIN` 内居中）。
///
/// # 参数是「实际画布尺寸」而不是常量
///
/// 常量 [`MINIFACE_WIDTH`] / [`MINIFACE_HEIGHT`] 只用来做自校验。
/// 位置按**真实解码出来的尺寸**算，这样万一将来混进一张别的尺寸，
/// 它仍然落在框内居中，而不是按 102×120 算完再溢出。
///
/// 返回 `None` 表示 `FACE_WIN` 不在 [`crate::ui_layout::EXPECTED_RECTS`] 里 ——
/// 那时候没有可信的框位置，调用方应当**不画**而不是按 0,0 画到左上角。
pub fn draw_position(image_size: (u32, u32)) -> Option<(f32, f32)> {
    let (win_x, win_y, win_w, win_h) = crate::ui_layout::expected_rect(FACE_WIN_KEY)?;
    let (img_w, img_h) = (image_size.0 as i32, image_size.1 as i32);
    // 102→108 得 3，120→124 得 2（整数除法，余数留在右侧/下侧）
    let dx = (win_w as i32 - img_w) / 2;
    let dy = (win_h as i32 - img_h) / 2;
    Some(((win_x + dx) as f32, (win_y + dy) as f32))
}

/// 按 MINIFACE 号取一张小头像。
///
/// 成功返回 [`MinifaceImage`]；失败返回具体原因，**绝不 panic**。
///
/// # 调用前必须先过 [`is_visible_id`]
///
/// `0` 会走到 [`FaceMissing::NoKey`]，而那不是错误。本函数不去特判 `0`，
/// 是为了让「表里到底有没有 000」这件事保持**只有一个事实来源**：
/// 表的键集。测试里断言 `lookup(0) == None`，就是这条。
pub fn load_miniface(
    assets: &Assets,
    table: &FaceTable,
    face_id: u32,
) -> Result<MinifaceImage, FaceMissing> {
    // 整个「取图 + 解码」在进程级缓存的同一把锁内（docs/154）；测试可注入独立缓存。
    crate::tex_cache::with_cache(|cache| load_miniface_in(cache, assets, table, face_id))
}

/// [`load_miniface`] 的缓存注入版（测试用独立缓存数 miss/hit；生产走进程级单例）。
fn load_miniface_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    table: &FaceTable,
    face_id: u32,
) -> Result<MinifaceImage, FaceMissing> {
    let key = format!("{face_id:03}");
    let Some(name) = table.lookup(face_id) else {
        return Err(FaceMissing::NoKey(key));
    };
    let full_path = table.full_path(name);

    // 空值（含实测里 731/732/733 那三条只剩 ".t32" 的残缺值）当缺失：
    // 拼出来的路径必然取不到，提前报 NoAsset 比让它去容器里撞一次更清楚。
    if name.is_empty() || name.starts_with('.') {
        return Err(FaceMissing::NoAsset {
            name: name.to_string(),
            full_path,
        });
    }

    // docs/154：解码走进程级 LRU；命中时不再 read_path / Header::parse / decode。
    let image = match crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        name,
        fmt_image::DecodeOptions::default(),
    ) {
        Ok(image) => image,
        // 表里有、容器里没有 —— 实测 21 条（含 667）
        Err(crate::tex_cache::DecodeFailure::Read(_)) => {
            return Err(FaceMissing::NoAsset {
                name: name.to_string(),
                full_path,
            });
        }
        Err(crate::tex_cache::DecodeFailure::Header(e))
        | Err(crate::tex_cache::DecodeFailure::Pixels(e)) => {
            return Err(FaceMissing::Decode(e));
        }
    };

    // 拆一遍容器路径只为**校验前缀形态自洽**：拆不出来说明 MINIFACE 段的
    // PATH 不是容器形态（例如被改成了纯目录），那是表的问题，要说出来。
    if crate::ui_layout::split_pak_path(&full_path).is_none() {
        return Err(FaceMissing::NoTable(format!(
            "MINIFACE 段的 PATH 拼不出容器路径：{full_path}"
        )));
    }

    let pos = Some(image.origin);
    let surface = Arc::clone(&image.surface);

    // 结构自校验：实测 282/282 可达样本全是 T32 + 102×120。
    // 不是的话说明「小头像在 gadat031、恒 102×120」这条前提出了问题，
    // 必须说出来而不是硬画（硬画会把框撑破，且看不出是哪本书）。
    if surface.width != MINIFACE_WIDTH || surface.height != MINIFACE_HEIGHT {
        eprintln!(
            "  ⚠ 头像 {full_path} 尺寸是 {}×{}，实测预期 {MINIFACE_WIDTH}×{MINIFACE_HEIGHT}",
            surface.width, surface.height
        );
    }

    Ok(MinifaceImage {
        full_path,
        surface,
        pos,
    })
}

/// 头像层这一帧需要做什么（[`FaceLayer::observe`] 的返回值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceAction {
    /// 请求没变 —— 什么都不用做，沿用上一帧的贴图。
    Idle,
    /// 请求变成了「不显示」（`\Face(000)` 或本屏没写 `\Face`）。
    ///
    /// 调用方**必须**让框回到空框。这一支是踩坑后加的，见
    /// [`FaceLayer`] 的文档。
    Hide,
    /// 请求变成了新号 —— 去加载它。
    ///
    /// 加载失败时调用方不要置 `showing`（那是 [`FaceLayer::loaded`] 的事），
    /// 状态机会保持在「不画」上，不会把旧脸留在框里。
    Load(u32),
}

/// 头像层的显示状态机：**纯数据**，不碰 GPU、不碰资源，所以可以直接单测。
///
/// # 为什么单独把它拎出来
///
/// 「该显示谁」和「手上有没有贴图」是两个问题，混在一起就会出这个 bug：
///
/// > `\Face(001)` 显示了某人 → 下一句 `\Face(000)` 表示不显示 →
/// > 第一版代码把「请求」记成 `None` 就 `return` 了，但手上那张贴图
/// > 还在，最后的「有贴图就画」照样把它画出来 ——
/// > **框里挂着上一个说话人的脸**。
///
/// 修法不是「在 `return` 前顺手清一下贴图」：清掉句柄会让「隐藏→再显示」重新上传，
/// 而且把「该不该画」和「手上有没有贴图」混成同一个问题。
/// （旧注释写「`rt-gfx` 没有回收 API / `update_texture` 原地覆盖」是 docs/160/163
/// 之前的实现；现已改走 `upload_cached` / `free_texture`，拆分两件事的结论不变。）
///
/// 所以拆成两件事，各由一个字段回答：
///
/// | 字段 | 回答的问题 | 谁来写 |
/// |---|---|---|
/// | [`Self::requested`] | 驱动这一帧**要求**我显示谁？（`0` 已折成 `None`） | [`Self::observe`] |
/// | [`Self::showing`] | 我**实际画出来**的是谁？（加载成功才算） | [`Self::loaded`] |
///
/// 是否 push 精灵**只看 [`Self::showing`]**（[`Self::drawable`]）。
/// 贴图句柄留在调用方，跨「隐藏→再显示」保留供复用。
///
/// 这条路径在真实脚本里**极难复现**（`\Face(000)` 全库 495 次，但要
/// 恰好接在一个非零 `\Face` 后面、且要靠回车一步步走到那一句），
/// 所以判断逻辑必须能被单元测试钉住，而不是靠看画面。
#[derive(Debug, Default, Clone, Copy)]
pub struct FaceLayer {
    /// 上一次处理过的请求（`0` 已折成 `None`）
    requested: Option<u32>,
    /// 当前实际画出的是谁
    showing: Option<u32>,
}

impl FaceLayer {
    /// 全新的一层（什么都没显示）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 喂进驱动这一帧的 `face_id`，返回该做什么。
    ///
    /// `0` 与 `None` 在这里被折成同一个值：两者语义都是「不显示」，
    /// 折过之后「本屏没写 `\Face`」与「写了 `\Face(000)`」不会再因为
    /// `Some(0) != None` 而反复触发加载分支。
    pub fn observe(&mut self, driver_face_id: Option<u32>) -> FaceAction {
        let want = driver_face_id.filter(|id| is_visible_id(*id));
        if want == self.requested {
            return FaceAction::Idle;
        }
        self.requested = want;
        // 请求变了 ⇒ 框里那张与请求不再匹配，在拿到新的之前不该继续显示旧的。
        // **无论后面走哪条分支，这一步都必须先做**（就是上面文档说的那个 bug）。
        self.showing = None;
        match want {
            None => FaceAction::Hide,
            Some(id) => FaceAction::Load(id),
        }
    }

    /// 加载（并上传）成功：从现在起画这一张。
    ///
    /// 只由**成功**路径调用。加载失败时不调用，`showing` 保持 `None`，
    /// 于是框是空的、旧脸不会残留。
    pub fn loaded(&mut self, id: u32) {
        self.showing = Some(id);
    }

    /// 当前是否该画；`Some(id)` = 画这一张。
    pub fn drawable(&self) -> Option<u32> {
        self.showing
    }

    /// 当前记录的请求（诊断/测试用）。
    ///
    /// 运行期不需要它，但它是「`0` 与 `None` 折叠成同一状态」这条语义的
    /// **可观测面**：没有它，测试只能从 `drawable()` 间接推断请求值。
    #[allow(dead_code, reason = "诊断与测试用；运行期只看 drawable()")]
    pub fn requested(&self) -> Option<u32> {
        self.requested
    }
}

/// 解码结果缓存：**号 → 加载结果**。
///
/// # 为什么缓存的是「解码结果」而不只是「表」
///
/// 表本身由调用方解析一次就够了（[`load_table`]），本缓存的真正价值在
/// 「同一张脸在连续几屏里反复出现」时不再走一遍
/// 「查容器 → 解压 → 解 T32 分块」。一次解码是 4.9 万像素的拷贝，
/// 一屏一次不算贵，但打字机每帧都会问一次「该显示什么」，
/// 无缓存就等于每帧解一遍。
///
/// # 缓存失败结果吗
///
/// 缓存。悬空条目（21 个）每次重查一遍容器只是白白扫 511 条索引；
/// 而且调用方拿到的是同一个 `Err`，日志可以自己决定打几次。
pub struct MinifaceCache {
    by_id: HashMap<u32, Result<MinifaceImage, FaceMissing>>,
}

impl MinifaceCache {
    /// 空缓存。
    pub fn new() -> Self {
        Self {
            by_id: HashMap::new(),
        }
    }

    /// 已经缓存了几个号。
    #[allow(
        dead_code,
        reason = "运行期不需要这个数；测试用它验证「同一个号不重复缓存」"
    )]
    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    /// 是否一个都还没缓存。
    ///
    /// 配 [`Self::len`] 用（clippy 的 `len_without_is_empty`）。
    #[allow(dead_code, reason = "与 len 配对；同上，测试用")]
    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// 取（必要时加载并缓存）。
    pub fn get_or_load(
        &mut self,
        assets: &Assets,
        table: &FaceTable,
        face_id: u32,
    ) -> &Result<MinifaceImage, FaceMissing> {
        // 先按上限清空再插入：借用检查上这比「插完再淘汰」简单，
        // 语义上也够（同屏只有一张头像，清空的代价是下一次重解一张）。
        if !self.by_id.contains_key(&face_id) && self.by_id.len() >= CACHE_LIMIT {
            self.by_id.clear();
        }
        self.by_id
            .entry(face_id)
            .or_insert_with(|| load_miniface(assets, table, face_id))
    }
}

impl Default for MinifaceCache {
    fn default() -> Self {
        Self::new()
    }
}

/// 读 `Face.tbl` 并解析。
///
/// 失败返回 `None` 而不是让整个 `--adv` 起不来：头像是**可选**表现层，
/// 缺它顶多回到旧的「空框」（玩家照样能读台词），不该连台词也看不了。
/// 这与 `modes/adv/mod.rs::load_speaker_names`、[`super::bg::load_table`]
/// 的降级策略一致。
pub fn load_table(assets: &Assets) -> Option<FaceTable> {
    let bytes = match assets.read_path(FACE_TABLE) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 {FACE_TABLE}（将不显示头像）：{e}");
            return None;
        }
    };
    match FaceTable::parse(&bytes) {
        Ok(t) => Some(t),
        Err(e) => {
            eprintln!("{FACE_TABLE} 解析失败（将不显示头像）：{e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 真数据：`Face.tbl` 能解析，两段共用 `gadat031` 前缀，键数对得上。
    ///
    /// 「两段 PATH 相同」这条是本表的**结构前提**（模块文档），
    /// 也是 `FaceTable::parse` 里那道显式校验的依据，
    /// 所以先单独钉住它，再谈具体条目。
    #[test]
    fn real_face_table_uses_gadat031_for_both_sections() {
        let Some(t) = real_table() else { return };
        assert_eq!(
            t.prefix(),
            "dat\\gadat031.pak+",
            "两段共用的前缀必须是 gadat031（大立绘与小头像在同一个包里）"
        );
        // 实测：MINIFACE 段 304 条记录 = 303 数字键 + 1 个 PATH
        assert_eq!(t.miniface_len(), 303, "MINIFACE 段应有 303 个数字键");
        // 实测：FACE 段 287 条记录 = 286 数字键 + 1 个 PATH
        assert_eq!(t.face_len(), 286, "FACE 段应有 286 个数字键");
    }

    /// **`000` 不是键**：`\Face` 的 arg1 = 0 表示「不显示」。
    ///
    /// 这条是「空框是正常的」这个结论的数据依据。如果哪天表里出现 `000`，
    /// 说明原版语义不是这样，注释和调用方都得改 —— 所以它不是琐碎断言。
    #[test]
    fn zero_is_not_a_key_because_it_means_do_not_display() {
        let Some(t) = real_table() else { return };
        assert_eq!(t.lookup(0), None, "MINIFACE 的键从 001 起，没有 000");
        assert_eq!(t.lookup_face(0), None, "FACE 的键也从 001 起");
        // 001 是最小的键，且补零规则查得到
        assert_eq!(t.lookup(1), Some("paf01_01.t32"));

        // 语义层：0 / None 都是「不画」，1 起才是「画」
        assert!(!is_visible_id(0), "000 = 不显示，不是错误");
        assert!(is_visible_id(1), "001 是最小的真实头像号");
    }

    /// 5 个 MINIFACE 号端到端：号 → 文件名 → 容器命中 → 尺寸。
    ///
    /// 这张表是本任务验收的核心数据，逐个断言，**不抽样**。
    ///
    /// # 两个大小必须分清
    ///
    /// 「存储大小」是容器索引里的字节数（`Z0` 块，含 10 字节头），
    /// [`Assets::read_path`] 返回的是**解压后**字节。实测 `paf01_01` 是
    /// 21,751 存储 → 44,596 解压，两者不是一个量级；断言分开写，
    /// 免得把「读到了」误当成「大小对上了」。
    #[test]
    fn real_five_miniface_ids_resolve_into_gadat031() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // (MINIFACE 号, 表里的值, 容器内下标, 存储大小, 解压后大小)
        let cases: [(u32, &str, u32, u32, u32); 5] = [
            (1, "paf01_01.t32", 1, 21_751, 44_596),
            (2, "paf01_02.t32", 5, 23_943, 46_452),
            (101, "paf04_01.t32", 20, 25_282, 46_452),
            (200, "paf06_02.t32", 77, 27_637, 46_452),
            (110, "paf04_15.t32", 141, 28_937, 46_452),
        ];

        let arch = fmt_hub::HubArchive::open(&fmt_hub::data_dir(), 31)
            .expect("gadat031.pak 应能打开（两张脸都在这一个包里）");

        for (id, want_name, want_index, want_stored, want_decomp) in cases {
            let name = t
                .lookup(id)
                .unwrap_or_else(|| panic!("MINIFACE {id} 应能查到"));
            assert_eq!(
                name, want_name,
                "MINIFACE {id} 的文件名（表里给什么用什么）"
            );

            let full = t.full_path(name);
            assert_eq!(
                full,
                format!("dat\\gadat031.pak+{want_name}"),
                "MINIFACE {id} 的完整路径"
            );

            // ① 路径拆出来的容器必须是 31
            let (pak, entry) = crate::ui_layout::split_pak_path(&full).expect("应能拆出容器");
            assert_eq!(pak, 31, "MINIFACE {id} 的容器号必须是 gadat031");
            assert_eq!(entry, want_name, "MINIFACE {id} 的条目名");

            // ② 容器内下标 + 存储大小（直接读索引，不经过解压）
            let hash = nametable::filehash(name);
            let rec = arch
                .find_by_hash(hash)
                .unwrap_or_else(|| panic!("MINIFACE {id}（{name}）应在 gadat031 里"));
            let index = arch
                .entries()
                .iter()
                .position(|e| e.hash == rec.hash)
                .expect("下标应可定位");
            assert_eq!(
                index as u32, want_index,
                "MINIFACE {id}（{name}）的容器内下标"
            );
            assert_eq!(
                rec.size, want_stored,
                "MINIFACE {id}（{name}）的存储（压缩）大小"
            );

            // ③ 真的读得出来，且解压后大小对
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("MINIFACE {id}（{name}）应能从容器读到：{e}"));
            assert_eq!(
                bytes.len() as u32,
                want_decomp,
                "MINIFACE {id}（{name}）的解压后大小"
            );

            // ④ 端到端：load_miniface 走通，尺寸与路径都对
            let img = load_miniface(&assets, &t, id)
                .unwrap_or_else(|e| panic!("MINIFACE {id} 应能加载：{e}"));
            assert_eq!(img.full_path, full);
            assert_eq!(img.surface.width, MINIFACE_WIDTH, "MINIFACE {id} 的宽");
            assert_eq!(img.surface.height, MINIFACE_HEIGHT, "MINIFACE {id} 的高");
            assert_eq!(
                img.surface.pixels.len(),
                (MINIFACE_WIDTH * MINIFACE_HEIGHT * 4) as usize,
                "MINIFACE {id} 的 RGBA8 字节数"
            );
        }
    }

    /// **悬空条目 `667 → paf21_02.t32`**：表里有、容器里没有。
    ///
    /// 必须**降级而不是 panic**：报 `NoAsset`，`is_expected_absence()` 为真
    /// ⇒ 调用方安静不画头像，这一屏照旧出字。
    ///
    /// 同族一并钉住：实测 303 个键里 **21 个**在全部 42 个容器里都找不到
    /// （不只是 gadat031）。任务书只点名了 667，这里按实测把另外几个
    /// 形态不同的也带上：
    ///
    /// * `108 → paf04_12.t32` —— 普通悬空；
    /// * `731 → ".t32"` —— 值只剩扩展名（**残缺值**，走 `starts_with('.')` 那条）；
    /// * `740` 与 `741` 同指 `paf74_01.t32` —— 表里就是重复的，也悬空。
    ///
    /// 断言**不写死日后的实现细节**（不要求具体是哪个分支命中、
    /// 不要求报错文案逐字一致），只钉「可降级 + 能读懂 + 不 panic」。
    #[test]
    fn real_dangling_miniface_667_degrades_without_panic() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        // 表里确实有这个键，值是形态正常的 .t32 文件名
        let raw = t.lookup(667).expect("MINIFACE 667 在表里存在");
        assert_eq!(raw, "paf21_02.t32", "667 的表里的值（任务书给的实测值）");
        assert!(raw.ends_with(".t32"), "值应是 .t32 形态，实际 {raw:?}");

        // 降级：明确报「表里有、容器里没有」，不是 panic
        match load_miniface(&assets, &t, 667) {
            Err(e @ FaceMissing::NoAsset { .. }) => {
                assert!(e.is_expected_absence(), "这是数据现状，应可安静降级");
                let msg = e.to_string();
                assert!(
                    msg.starts_with("表里有 dat\\gadat031.pak+"),
                    "报错要说清取的是哪个包里的哪一条，实际 {msg:?}"
                );
                assert!(
                    msg.contains("容器里找不到"),
                    "报错要区分「找不到」与「解码失败」，实际 {msg:?}"
                );
            }
            other => panic!("MINIFACE 667 应是 NoAsset，实际 {other:?}"),
        }

        // 同族（形态各异的悬空条目）一并降级
        for id in [108u32, 731, 740, 741] {
            let raw = t.lookup(id).expect("这些键在表里存在");
            assert!(
                !raw.is_empty(),
                "{id} 的值不应是空串（实测 731 是 \".t32\"）"
            );
            let got = load_miniface(&assets, &t, id).expect_err("容器里没有，必须报缺（{id}）");
            assert!(
                got.is_expected_absence(),
                "MINIFACE {id} 应是可降级的缺失，实际 {got:?}"
            );
            // 消息非空：降级不等于静默
            assert!(!got.to_string().is_empty());
        }
    }

    /// 表里没有的号（例如 4 位数、或 000）→ `NoKey`，不是 panic。
    ///
    /// `000` 走这条**是对的**：调用方的正确做法是先过 [`is_visible_id`]
    /// 再加载。这里同时钉住「万一有人漏了那一步，拿到的也只是可降级的 Err」。
    #[test]
    fn unknown_face_id_is_a_reported_miss() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        for id in [0u32, 999, 1000, u32::MAX] {
            match load_miniface(&assets, &t, id) {
                Err(e @ FaceMissing::NoKey(_)) => {
                    assert!(
                        e.is_expected_absence(),
                        "{id} 查不到也属可降级（0 更是「不显示」的正常编码）"
                    );
                    assert_eq!(
                        e.to_string(),
                        format!("Face.tbl:[MINIFACE] 里没有键 {id:03}")
                    );
                }
                other => panic!("MINIFACE {id} 应是 NoKey，实际 {other:?}"),
            }
        }
    }

    /// **全量**：282 个可达样本，逐个断言「T32 + 102×120 + pos=(18,343)」。
    ///
    /// # 这条测试为什么值钱
    ///
    /// 1. 它把「框里该放 MINIFACE，且恒 102×120」从**两个样本**升级成
    ///    **全部可达样本**，`draw_position` 的 `(+3,+2)` 才有了依据；
    /// 2. 它同时把「T32 是 32bpp、不走 TBM16 的 `Tbm16Layout` 分支（默认 `Rgb565`）」钉住：
    ///    magic 逐条断言是 `T32 `；
    /// 3. 它把 `pos == FACE_WIN + 居中偏移` 这条**交叉验证**钉住：
    ///    游戏自己存的位置与「框内居中」在 282/282 上完全一致，
    ///    以后谁改其中一边，这条会立刻红。
    ///
    /// 顺带把「21 个悬空」也数出来（303 - 282），
    /// 免得将来有人把可达数当成 303 而怀疑实现漏了一条。
    #[test]
    fn real_all_reachable_minifaces_are_102x120() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let (win_x, win_y, win_w, win_h) =
            crate::ui_layout::expected_rect(FACE_WIN_KEY).expect("FACE_WIN 应有序号矩形");
        // FACE_WIN 108×124 + 居中 102×120 → (18,343)
        let want_pos = (
            win_x + (win_w as i32 - MINIFACE_WIDTH as i32) / 2,
            win_y + (win_h as i32 - MINIFACE_HEIGHT as i32) / 2,
        );
        assert_eq!(want_pos, (18, 343), "FACE_WIN(15,341,108,124) 居中 102×120");

        let mut reachable = 0usize;
        let mut missing = 0usize;
        // 按**真实键集**遍历（键是稀疏的：001..014、021..……，
        // 「从 1 递增到查不到」会在 015 提前停下 —— 那会让这条测试假绿）
        let ids = t.miniface_ids();
        assert_eq!(ids.len(), 303, "MINIFACE 键数");
        assert_eq!(ids[0], 1, "最小键");
        assert_eq!(*ids.last().expect("非空"), 751, "最大键");
        for id in ids {
            match load_miniface(&assets, &t, id) {
                Ok(img) => {
                    reachable += 1;
                    assert_eq!(
                        (img.surface.width, img.surface.height),
                        (MINIFACE_WIDTH, MINIFACE_HEIGHT),
                        "MINIFACE {id}（{}）尺寸应恒 102×120",
                        img.full_path
                    );
                    // 头部 pos 交叉验证：用 T32 头重新解析一次（不经过 Surface）
                    let name = t.lookup(id).expect("刚查过");
                    let bytes = assets.read_path(name).expect("刚解码成功过");
                    let hdr = fmt_image::Header::parse(&bytes).expect("头应能解析");
                    assert_eq!(
                        hdr.kind.label(),
                        "T32",
                        "MINIFACE {id} 必须是 T32（32bpp，不走 TBM16 布局）"
                    );
                    assert_eq!(
                        (hdr.pos_x, hdr.pos_y),
                        want_pos,
                        "MINIFACE {id} 头里的 pos 应等于 FACE_WIN 内居中位置"
                    );
                    assert_eq!(hdr.priority, 4368, "MINIFACE {id} 的 priority");
                    assert_eq!(hdr.parts, 1, "MINIFACE {id} 应只有 1 个分块");
                }
                Err(e) => {
                    assert!(
                        e.is_expected_absence(),
                        "MINIFACE {id} 只能是「数据里没有」，实际 {e:?}"
                    );
                    missing += 1;
                }
            }
        }

        assert_eq!(reachable, 282, "实测 282 个可达 MINIFACE");
        assert_eq!(missing, 21, "实测 21 个悬空 MINIFACE");
        assert_eq!(
            reachable + missing,
            t.miniface_len(),
            "可达 + 悬空 必须等于键总数"
        );
    }

    /// 实际解码一张：102×120、直通 alpha（**不是预乘**，所以不能 unpremultiply）。
    ///
    /// # 这两条断言分别防什么
    ///
    /// * 「有透明也有不透明像素」—— 防「解出来是一张纯色/全透明图」
    ///   （例如位深或通道序搞错，画面上是空白或大面积色块）；
    /// * 「存在 channel > alpha 的像素」—— 证明**不是预乘**。
    ///   预乘的数学前提是所有通道 `<= alpha`；一旦这里断言失败，
    ///   说明数据换成了预乘，那时**要加** `unpremultiply`（与字体层相反）。
    ///   这条是把「不能套用字体层那套」这句话变成可检验的。
    #[test]
    fn real_miniface_decodes_with_straight_alpha() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let img = load_miniface(&assets, &t, 1).expect("MINIFACE 1 应能加载");
        assert_eq!(img.full_path, "dat\\gadat031.pak+paf01_01.t32");
        assert_eq!(img.surface.width, MINIFACE_WIDTH);
        assert_eq!(img.surface.height, MINIFACE_HEIGHT);

        let px = &img.surface.pixels;
        let total = (MINIFACE_WIDTH * MINIFACE_HEIGHT) as usize;
        let opaque = px.chunks_exact(4).filter(|p| p[3] == 255).count();
        let transparent = px.chunks_exact(4).filter(|p| p[3] == 0).count();
        assert!(
            opaque > total / 2,
            "头像主体应大面积不透明，实测只有 {opaque}/{total}"
        );
        assert!(
            transparent > 0,
            "头像四角应是透明（否则不是「贴在框里的脸」而是整块矩形）"
        );

        // 直通 alpha 的判据：至少一个半透明像素的通道超过 alpha
        let over = px
            .chunks_exact(4)
            .filter(|p| 0 < p[3] && p[3] < 255)
            .filter(|p| p[0].max(p[1]).max(p[2]) > p[3])
            .count();
        assert!(
            over > 0,
            "直通 alpha 的半透明像素里应有 channel > alpha 的情形（预乘不可能出现）"
        );

        // 不是纯黑空图（否则「显示头像」等于没做）
        let non_black = px
            .chunks_exact(4)
            .filter(|p| p[3] > 0 && (p[0] > 8 || p[1] > 8 || p[2] > 8))
            .count();
        assert!(
            non_black > total / 2,
            "头像应有实际画面内容，非黑不透明像素只有 {non_black}/{total}"
        );
    }

    /// **`\Face(000)` 接在一个非零 `\Face` 后面：必须真的不画了。**
    ///
    /// # 这条测的是踩过的坑
    ///
    /// 第一版实现里，`\Face(001)` 显示某人之后再来 `\Face(000)`，
    /// 请求虽然被记成「不显示」，但**手上那张贴图还在**，
    /// 于是最后的「有贴图就画」把上一个人的脸又画了一遍 ——
    /// 玩家看到的是「明明已经不显示了，框里还挂着刚才那个人」。
    ///
    /// 这个 bug 在真实脚本里几乎不可能靠手点复现（`\Face(000)` 全库 495 次，
    /// 但要恰好接在非零 `\Face` 后面、且要靠回车一步步走到那一句），
    /// 所以把状态机做成纯数据、在这里逐步驱动它。
    #[test]
    fn face_layer_hides_when_zero_arrives_after_a_face() {
        let mut layer = FaceLayer::new();
        assert_eq!(layer.drawable(), None, "起手不该画任何东西");

        // ① 脚本给了 001 → 要求加载
        assert_eq!(layer.observe(Some(1)), FaceAction::Load(1));
        // 加载成功前**不该**画（否则会画上一张旧图，或画一张还没上传的）
        assert_eq!(layer.drawable(), None, "加载成功前不应进入可画状态");
        layer.loaded(1);
        assert_eq!(layer.drawable(), Some(1), "加载成功后应画 001");

        // ② 同一屏再来一次同样的请求 → 什么都不做（不能每帧重载）
        assert_eq!(layer.observe(Some(1)), FaceAction::Idle);
        assert_eq!(layer.drawable(), Some(1), "Idle 不该影响正在显示的内容");

        // ③ `\Face(000)` → 必须隐掉，而且**立刻**就不能再画了
        assert_eq!(layer.observe(Some(0)), FaceAction::Hide);
        assert_eq!(
            layer.drawable(),
            None,
            "★ 这是那个 bug 的回归点：\\Face(000) 之后不能再画上一个人的脸"
        );
        // `Some(0)` 与 `None` 折成同一个值，所以再来一次 `None` 是 Idle
        assert_eq!(
            layer.observe(None),
            FaceAction::Idle,
            "0 与 None 应折叠成同一状态"
        );
        assert_eq!(layer.drawable(), None);

        // ④ 再显示同一个人 → 要重新加载（贴图可复用，但状态机要重新走一遍）
        assert_eq!(layer.observe(Some(1)), FaceAction::Load(1));
        assert_eq!(layer.drawable(), None, "重新显示也要等加载成功");
        layer.loaded(1);
        assert_eq!(layer.drawable(), Some(1));

        // ⑤ 换人：直接 `Load` 新的
        assert_eq!(layer.observe(Some(2)), FaceAction::Load(2));
        assert_eq!(layer.drawable(), None, "换人期间不该继续画旧脸");
        layer.loaded(2);
        assert_eq!(layer.drawable(), Some(2));
    }

    /// **加载失败（悬空号）→ 不画，也不把上一张脸留着。**
    ///
    /// 这是与上一条并列的另一半：`\Face(667)`（表里有、容器里没有）
    /// 应当安静降级成「这一屏没头像」，而不是「继续画上一个人」。
    #[test]
    fn face_layer_stays_empty_when_the_new_face_fails_to_load() {
        let mut layer = FaceLayer::new();
        layer.observe(Some(1));
        layer.loaded(1);
        assert_eq!(layer.drawable(), Some(1));

        // 切到一个加载会失败的号：`observe` 返回 `Load`，但失败后**不调**
        // `loaded`（真实代码里就是 `Err` 分支不调它）
        assert_eq!(layer.observe(Some(667)), FaceAction::Load(667));
        assert_eq!(
            layer.drawable(),
            None,
            "★ 加载失败时不能把上一个人的脸继续画在框里"
        );

        // 再切到「不显示」：依然是空
        assert_eq!(layer.observe(Some(0)), FaceAction::Hide);
        assert_eq!(layer.drawable(), None);
    }

    /// `0` 与 `None` 等价：脚本写 `\Face(000)` 和整屏不写 `\Face`
    /// 在画面上必须是同一个结果（空框）。
    ///
    /// 两者若不等价，会出现「`Some(0) != None` 导致每帧都进加载分支」
    /// 或者「`\Face(000)` 被当成『没写过 `\Face`』从而保留上一张脸」。
    #[test]
    fn face_layer_treats_zero_and_none_identically() {
        // 从 None 起手，来一个 Some(0)：状态没变，不该有动作
        let mut a = FaceLayer::new();
        assert_eq!(a.observe(None), FaceAction::Idle);
        assert_eq!(a.observe(Some(0)), FaceAction::Idle);

        // 反过来：从 Some(0) 起手（模拟驱动里正好存着 0），来一个 None
        let mut b = FaceLayer::new();
        assert_eq!(b.observe(Some(0)), FaceAction::Idle);
        assert_eq!(b.observe(None), FaceAction::Idle);

        // 两者对外都不可画
        assert_eq!(a.drawable(), None);
        assert_eq!(b.drawable(), None);
        assert_eq!(a.requested(), None);
        assert_eq!(b.requested(), None);
    }

    /// 居中位置：102×120 进 108×124 → `(18,343)`，即偏移 `(+3,+2)`。
    ///
    /// 这条是纯函数断言（不碰资源），所以在没有资源目录的机器上也跑。
    #[test]
    fn draw_position_centers_a_miniface_inside_face_win() {
        let (x, y) = draw_position((MINIFACE_WIDTH, MINIFACE_HEIGHT))
            .expect("FACE_WIN 应在 EXPECTED_RECTS 里");
        // FACE_WIN = (15,341)
        assert_eq!((x, y), (18.0, 343.0), "102×120 居中进 108×124 → (+3,+2)");

        // 尺寸变化时仍然居中（不按常量硬算）
        let (x2, y2) = draw_position((100, 120)).expect("同上");
        assert_eq!((x2, y2), (19.0, 343.0), "宽少 2 → 左右各多留 1");

        // 大立绘那种尺寸本来就不该塞进框里：这里只要求「仍然给出居中位置」
        // 而不是 panic —— 是否画由调用方按 MINIFACE 段决定。
        assert!(draw_position((386, 475)).is_some());
    }

    /// 缓存：同一个号只加载一次，超过上限会被清空（有界）。
    ///
    /// 「不重复加载」这一条用**失败结果**来观测最简单：悬空号 667
    /// 每次重查都要扫一遍容器；缓存后 `len()` 不再增长。
    #[test]
    fn cache_is_bounded_and_reuses_entries() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };

        let mut cache = MinifaceCache::new();
        assert!(cache.is_empty(), "新缓存应为空");
        assert!(cache.get_or_load(&assets, &t, 1).is_ok());
        assert_eq!(cache.len(), 1, "加载一个号后应缓存 1 条");
        // 同一个号再来一次：不新增
        assert!(cache.get_or_load(&assets, &t, 1).is_ok());
        assert_eq!(cache.len(), 1, "同一个号不应重复缓存");

        // 失败结果也缓存（悬空号不反复扫容器）
        assert!(cache.get_or_load(&assets, &t, 667).is_err());
        assert_eq!(cache.len(), 2, "失败结果也应进缓存");

        // 超过上限 → 整表清空后只剩刚插的那条（有界，不是无上限增长）
        for id in [2u32, 3, 4, 5, 6, 7, 8, 9, 10] {
            cache.get_or_load(&assets, &t, id);
        }
        assert!(
            cache.len() <= CACHE_LIMIT,
            "缓存不应超过 {CACHE_LIMIT} 条，实际 {}",
            cache.len()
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

    fn real_table() -> Option<FaceTable> {
        let a = real_assets()?;
        a.read_path(FACE_TABLE)
            .ok()
            .and_then(|b| FaceTable::parse(&b).ok())
    }

    /// docs/154：同一张小头像第二次 `load_miniface_in` 命中解码 LRU（同一 `Arc`、miss 不增）。
    #[test]
    fn real_second_load_miniface_hits_decode_cache() {
        let Some(t) = real_table() else { return };
        let Some(assets) = real_assets() else { return };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = load_miniface_in(&mut cache, &assets, &t, 1).expect("MINIFACE 1");
        let s1 = cache.stats();
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        let b = load_miniface_in(&mut cache, &assets, &t, 1).expect("MINIFACE 1 again");
        let s2 = cache.stats();
        assert!(
            Arc::ptr_eq(&a.surface, &b.surface),
            "第二次同一张 MINIFACE 必须命中缓存（同一个 Arc，不再 read+decode）"
        );
        assert_eq!(s2.misses, s1.misses, "第二次不得再 miss");
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!((a.surface.width, a.surface.height), (MINIFACE_WIDTH, MINIFACE_HEIGHT));
        assert_eq!(a.pos, b.pos, "头内坐标（origin）也必须原样来自缓存项");
        assert_eq!(a.full_path, b.full_path);
    }
}
