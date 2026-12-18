//! 贴图名 → 下标 + 尺寸的查表。
//!
//! # 为什么需要这张表，而不是让 `plan_frame` 直接收 `&[String]`
//!
//! `SceneQuad::texture` 是**下标**（同一张贴图被多个对象引用时只上传一次），
//! 而算四边形还必须知道**贴图宽高** —— 否则「600 宽 × 108%」算不出来。
//! 这两件事必须一致（下标和尺寸对应同一张图），所以合成一张表比传两个平行数组可靠：
//! 平行数组一旦错位，画出来的东西会「尺寸是对的、内容不是」，极难查。
//!
//! # priority（`docs/152`）
//!
//! 除了尺寸，表里还给每一行带一个**可选的** `priority`（T32/TBM 头 `+0x08`）。
//! 原版 `CGTexObj::Load` 把它原样写进子对象的 `+0x0C`，而 `CGRatObj::Render`
//! 按子 `CGMan` 的红黑树**中序**（= priority 升序）画，所以这就是同一张 .rat 里
//! 子对象的绘制次序主键（`docs/37` §4、`docs/149` §2、`docs/152`）。
//!
//! 用 [`TextureTable::insert_with_priority`] 登记；老的 [`TextureTable::insert`]
//! 仍然只登记尺寸，priority 记为「未提供」—— 排序时按 0 处理，全部未提供
//! 就退化为 `.rat` 对象数组序（不会因为漏填把画面顺序打乱）。
//!
//! # 名字的大小写
//!
//! 真实对象名大小写混用（`ptbase.tbm` / `pfeff00.PRM` / `Chbase06b.t32`），
//! 而容器侧的 `nametable::filehash` 对**小写**名字取哈希。
//! 所以本表用 **ASCII 小写**做键、**保留首次插入时的原始拼写**作为展示名。
//! 这既让 `ptbtn00.t32` 与 `PTBTN00.T32` 命中同一条，
//! 又不会在日志/画面上凭空把名字改成小写。

use std::collections::BTreeMap;

/// 「贴图名 → 下标 + 尺寸」的表，由调用方在渲染前填好。
///
/// 典型填法（`fmt-hub` 取载荷 + `fmt-image` 取头，本 crate 不依赖它们）：
///
/// ```no_run
/// # fn load(_: &str) -> Vec<u8> { Vec::new() }
/// # fn names_of(_: &fmt_rat::Rat) -> Vec<String> { Vec::new() }
/// # let rat = fmt_rat::Rat::parse(&load("ptscr00.rat")).unwrap();
/// use rt_rat_scene::TextureTable;
///
/// let mut table = TextureTable::new();
/// for name in names_of(&rat) {
///     // .prm / .tan 不是贴图，Header::parse 会失败 —— 照实让它缺失即可
///     if let Ok(hdr) = fmt_image::Header::parse(&load(&name)) {
///         table.insert(&name, hdr.width, hdr.height);
///     }
/// }
/// # let _ = table;
/// ```
///
/// 没插进去的名字在 [`plan_frame`](crate::plan_frame) 里会被当成
/// 「尺寸未知」处理（面积 0、`visible == false`），**不会 panic 也不会静默跳过**。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextureTable {
    /// 按下标存的原始拼写（`index` 的值就是这里的下标）。
    order: Vec<String>,
    /// 小写名 → `order` 的下标。
    index: BTreeMap<String, usize>,
    /// 与 `order` 同下标：贴图宽高。
    sizes: Vec<(u32, u32)>,
    /// 与 `order` 同下标：贴图头 `+0x08` 的 `priority`（原版 GObj `+0x0C` 排序主键）。
    ///
    /// `None` = 调用方没提供（用 [`TextureTable::insert`] 登记的老路径）——
    /// 排序时按 0 处理；全表都是 `None`/0 时顺序 = 对象数组序。
    priorities: Vec<Option<u32>>,
}

impl TextureTable {
    /// 空表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 空表，但预留 `n` 条的容量（一次填满整张 `.rat` 时省掉几次 realloc）。
    pub fn with_capacity(n: usize) -> Self {
        Self {
            order: Vec::with_capacity(n),
            index: BTreeMap::new(),
            sizes: Vec::with_capacity(n),
            priorities: Vec::with_capacity(n),
        }
    }

    /// 登记一张贴图，返回它的下标（同名重复登记时返回**已有**下标并更新尺寸）。
    ///
    /// 重复登记更新尺寸而不是报错：调用方可能先用 `(0, 0)` 占位、
    /// 之后才真正解码出宽高。用「后来者覆盖」比「第一次赢」更不容易留下错尺寸。
    pub fn insert(&mut self, name: &str, width: u32, height: u32) -> usize {
        let key = name.to_ascii_lowercase();
        if let Some(&i) = self.index.get(&key) {
            self.sizes[i] = (width, height);
            return i;
        }
        let i = self.order.len();
        self.order.push(name.to_string());
        self.sizes.push((width, height));
        self.priorities.push(None);
        self.index.insert(key, i);
        i
    }

    /// 登记一张贴图**连同它的头 priority**（T32/TBM 头 `+0x08`），返回下标。
    ///
    /// 同名重复登记时同时更新尺寸与 priority（与 [`TextureTable::insert`] 的
    /// 「后来者覆盖」一致）；先 [`insert`](TextureTable::insert) 占位、之后才拿到
    /// 头的调用方可以再用这里补上。`priority == 0` 是合法值（原版照抄头字段），
    /// 不是「未知」。
    pub fn insert_with_priority(&mut self, name: &str, width: u32, height: u32, priority: u32) -> usize {
        let i = self.insert(name, width, height);
        self.priorities[i] = Some(priority);
        i
    }

    /// 按名字（忽略大小写）查头 priority；没登记或没提供 priority → `None`。
    pub fn priority_of(&self, name: &str) -> Option<u32> {
        self.get(name).and_then(|i| self.priorities[i])
    }

    /// 按下标查头 priority（越界 / 未提供 → `None`）。
    pub fn priority(&self, index: usize) -> Option<u32> {
        self.priorities.get(index).copied().flatten()
    }

    /// 按名字（忽略大小写）查下标。
    pub fn get(&self, name: &str) -> Option<usize> {
        self.index.get(&name.to_ascii_lowercase()).copied()
    }

    /// 按名字查尺寸；名字不在表里返回 `None`。
    pub fn size_of(&self, name: &str) -> Option<(u32, u32)> {
        self.get(name).map(|i| self.sizes[i])
    }

    /// 按下标查尺寸（下标越界返回 `None`）。
    pub fn size(&self, index: usize) -> Option<(u32, u32)> {
        self.sizes.get(index).copied()
    }

    /// 按下标查原始拼写的名字。
    pub fn name(&self, index: usize) -> Option<&str> {
        self.order.get(index).map(String::as_str)
    }

    /// 已登记的张数。
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// 是否一张都没登记。
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// 全部名字（原始拼写，按首次插入顺序）。
    pub fn names(&self) -> &[String] {
        &self.order
    }

    /// 尺寸未知（宽或高为 0）的贴图个数。
    ///
    /// 调试用：这个数不为 0 通常说明「`fmt-image` 没认出某个条目」
    /// （`.prm`/`.tan` 被当成贴图传进来了），那一部分对象就画不出来。
    pub fn unknown_size_count(&self) -> usize {
        self.sizes
            .iter()
            .filter(|(w, h)| *w == 0 || *h == 0)
            .count()
    }
}

#[cfg(test)]
mod table_tests {
    use super::TextureTable;

    #[test]
    fn insert_returns_stable_indices_in_insertion_order() {
        let mut t = TextureTable::new();
        assert_eq!(t.insert("ptbase.tbm", 640, 480), 0);
        assert_eq!(t.insert("ptbtn00.t32", 182, 30), 1);
        assert_eq!(t.insert("ptbtn01.t32", 182, 30), 2);
        assert_eq!(t.len(), 3);
        assert_eq!(t.names(), ["ptbase.tbm", "ptbtn00.t32", "ptbtn01.t32"]);
    }

    #[test]
    fn lookup_is_case_insensitive_but_spelling_is_preserved() {
        let mut t = TextureTable::new();
        let i = t.insert("Chbase06b.t32", 64, 64);
        // 命中是同一条
        assert_eq!(t.get("chbase06b.t32"), Some(i));
        assert_eq!(t.get("CHBASE06B.T32"), Some(i));
        // 但名字没有被改写成小写
        assert_eq!(t.name(i), Some("Chbase06b.t32"));
    }

    #[test]
    fn duplicate_insert_updates_size_without_adding_a_row() {
        let mut t = TextureTable::new();
        let a = t.insert("pteff03.t32", 0, 0);
        let b = t.insert("pteff03.t32", 600, 132);
        assert_eq!(a, b, "同名必须复用同一行");
        assert_eq!(t.len(), 1);
        assert_eq!(t.size(a), Some((600, 132)), "后来者覆盖占位尺寸");
        assert_eq!(t.unknown_size_count(), 0);
    }

    #[test]
    fn missing_names_and_out_of_range_indices_are_none() {
        let mut t = TextureTable::new();
        t.insert("ptbase.tbm", 640, 480);
        assert_eq!(t.get("nope.t32"), None);
        assert_eq!(t.size_of("nope.t32"), None);
        assert_eq!(t.size(1), None);
        assert_eq!(t.name(9), None);
        assert!(!t.is_empty());
    }

    #[test]
    fn unknown_size_count_flags_the_prm_entries() {
        // .prm / .tan 不是贴图：调用方喂不进尺寸，这里如实暴露这种状态
        let mut t = TextureTable::new();
        t.insert("ptbase.tbm", 640, 480);
        t.insert("pteff01.prm", 0, 0);
        t.insert("pteff02.prm", 0, 0);
        assert_eq!(t.len(), 3);
        assert_eq!(t.unknown_size_count(), 2);
    }

    #[test]
    fn priority_is_optional_and_travels_with_the_name() {
        // `insert` 只登记尺寸：priority 未知（None），不是「priority = 0 的已知值」。 
        let mut t = TextureTable::new();
        let a = t.insert("ptbase.tbm", 640, 480);
        assert_eq!(t.priority_of("ptbase.tbm"), None);
        assert_eq!(t.priority(a), None);

        // `insert_with_priority` 登记头 +0x08；大小写不敏感，原始拼写保留。
        let b = t.insert_with_priority("ptbtn00.t32", 182, 30, 0x8201);
        assert_eq!(t.priority_of("ptbtn00.t32"), Some(0x8201));
        assert_eq!(t.priority_of("PTBTN00.T32"), Some(0x8201));
        assert_eq!(t.priority(b), Some(0x8201));
        assert_eq!(t.name(b), Some("ptbtn00.t32"));

        // priority = 0 是真实的头值（不是未知）：显式登记后查得到 Some(0)。
        let c = t.insert_with_priority("pzero.t32", 8, 8, 0);
        assert_eq!(t.priority(c), Some(0));

        // 同名再登记：尺寸与 priority 都更新，不新增行。
        let again = t.insert_with_priority("ptbtn00.t32", 184, 31, 0x8202);
        assert_eq!(again, b);
        assert_eq!(t.len(), 3);
        assert_eq!(t.size(b), Some((184, 31)));
        assert_eq!(t.priority(b), Some(0x8202));

        // 之后再来一次只登记尺寸的 `insert`：尺寸更新，已登记的 priority 不被抹掉。
        assert_eq!(t.insert("ptbtn00.t32", 186, 32), b);
        assert_eq!(t.priority(b), Some(0x8202));

        // 越界下标 / 不存在名字 → None。
        assert_eq!(t.priority(9), None);
        assert_eq!(t.priority_of("nope.t32"), None);
    }
}
