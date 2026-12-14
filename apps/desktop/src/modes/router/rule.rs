//! 路由规则：某个场景类型该去哪张表的哪一段哪个键取 `.rat`。
//!
//! `TableRef` 是「子表怎么找」，`TemplateArg` 是「值要不要填参数」，
//! `rule_for` 是唯一那张「类型 → 规则」的映射表。

use super::kind::SceneKind;
use super::request::SceneRequest;

/// 「某张子表怎么找」—— 先用 `ga_base.tbl` 的哪个段/键取到表路径。
///
/// 原版确实是两段跳（`sub_41A470` 先 `GetStrFromKey(TEX32, "title")` 拿到
/// `title.tbl`，再 `CIdxRead::Open` 那张表、`OpenSection("title")`）。
/// 把这一步显式建模，`title` / `title16` 的切换才是数据的而不是代码的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableRef {
    /// `ga_base.tbl` 里的段（`PARAM` / `TEX32`）
    pub base_section: &'static str,
    /// `ga_base.tbl` 里的键（`TITLE` / `DIALOG` …）
    pub base_key: &'static str,
}

/// 模板值要填的参数。
///
/// 目前只有一种：章节过场 / 章节标题的**章节号**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TemplateArg {
    /// 值是裸文件名，直接取
    None,
    /// 值是 `%02d` 模板，要填章节号
    Chapter,
}

/// 一个场景类型该去哪张表的哪一段哪个键取 `.rat`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RouteRule {
    /// 子表；`None` = 值就在 `ga_base.tbl` 自己里
    pub table: Option<TableRef>,
    /// 子表里的段名（`table` 为 `None` 时是 `ga_base.tbl` 的段名）
    pub section: &'static str,
    /// 段里的键名
    pub key: &'static str,
    /// 值要不要填模板参数
    pub template: TemplateArg,
    /// **两级间址**：`None` = 一级（`section:key` 的值就是要的资源）。
    ///
    /// # 为什么用「加字段」而不是「加 enum 变体」
    ///
    /// `RouteRule` 是结构体不是 enum，加字段只需在 `in_base`/`in_table`
    /// 两个构造函数里填 `None` —— **现有 8 条规则一行都不用改**。
    ///
    /// 加 enum 变体则要改 `rule_for` 的每个 match 分支 + `table.rs` 的
    /// resolve 逻辑，正是 `docs/01` 第 12 条警告的「改结构要扫所有消费者」。
    ///
    /// # 这个模式在引擎里是通用的
    ///
    /// `Album.tbl` 的鉴赏页全部是同构的（`docs/85` §7.1）：
    /// 六个角色页 `MILLEFEUILLE`/`RANPHA`/`MINT`/`FORTE`/`VANILLA`/`OTHER`
    /// 加上 `SELECT`/`SELECT2`，都是
    /// `ENTRY 编号 → 段名 → 该段 BASE`。
    pub second_level: Option<SecondLevel>,
}

/// 两级间址的第二跳：把第一跳得到的**编号**解析成**段名**，再去那个段里取值。
///
/// 以 `Album.tbl` 为例（`docs/85` §7.1）：
///
/// ```text
/// 1. ALBUM:ENTRY        → "999"      ← 具名键，值是编号
/// 2. get_by_id(ALBUM,999) → "SELECT"  ← ordinal 条目，值是【段名】
/// 3. SELECT:BASE        → "pxscr02.rat"
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SecondLevel {
    /// 在第二跳那个段里取哪个键（`Album.tbl` 是 `BASE`）
    pub key: &'static str,
}

impl RouteRule {
    /// 造一条「值就在 `ga_base.tbl` 里」的规则。
    const fn in_base(section: &'static str, key: &'static str, template: TemplateArg) -> Self {
        Self {
            table: None,
            section,
            key,
            template,
            second_level: None,
        }
    }

    /// 造一条「值在子表里」的规则。
    const fn in_table(
        base_section: &'static str,
        base_key: &'static str,
        section: &'static str,
        key: &'static str,
        template: TemplateArg,
    ) -> Self {
        Self {
            table: Some(TableRef {
                base_section,
                base_key,
            }),
            section,
            key,
            template,
            second_level: None,
        }
    }

    /// 加一条两级间址：第一跳的值当**编号**，取 `section` 段里 `id == 编号`
    /// 的 ordinal 条目，得到的字符串当**段名**，再读 `key`。
    ///
    /// `Album.tbl` 的鉴赏页就是这种（`docs/85` §7.1）。
    const fn with_second_level(mut self, key: &'static str) -> Self {
        self.second_level = Some(SecondLevel { key });
        self
    }
}

/// 场景请求 → 路由规则。`None` = **这条路由尚未确定**，不是「没有资源」。
///
/// # 已确定的 10 条 + `New` 的特殊性
///
/// | 类型 | 表 | 段:键 | 实测值 |
/// |---|---|---|---|
/// | `Title` | `title.tbl` | `TITLE:TITLE` | `dat\gadat032.pak+ptscr00.rat` |
/// | `Menu` | `Menu.tbl` | `MENU:MENU` | `dat\gadat032.pak+pqscr00.rat` |
/// | `Config` | `config.tbl` | `TEX32:CONFIG` | `dat\gadat032.pak+poscr01.rat` |
/// | `Dialog(v)` | `dialog.tbl` | `DIALOG:<v.key()>` | `pdscr00..05.rat` |
/// | `GameOver` | `ga_base.tbl` | `TEX32:GAMEOVER` | `dat\gadat032.pak+pnscr00.rat` |
/// | `ChapterTitle` | `ga_base.tbl` | `TEX32:CHAPTER` | `pkscr%02d.rat`（模板） |
/// | `Eyecatch` | `EyeCatch.tbl` | `EYECATCH:EYECATCH` | `pescr%02d.rat`（模板） |
/// | `Load` | `SaveLoad.tbl` | `TEX32:LOAD` | `dat\gadat032.pak+pfscr00.rat` |
/// | `Save` | `SaveLoad.tbl` | `TEX32:SAVE` | `dat\gadat032.pak+pfscr10.rat` |
/// | `Appendix` | `Album.tbl` | `ALBUM:ENTRY`（两级） | `pxscr02.rat` |
///
/// # `New` 是**唯一一个没有 `.rat` 的场景类型**
///
/// 这一点很反直觉，但证据是确定的：
///
/// 1. **`ga_base.tbl` 只有 5 个段**（`BASE`/`TEX32`/`TEX16`/`PARAM`/`SLG`），
///    62 条记录逐条看过，**没有任何一条指向「new」的 `.rat`**。
/// 2. 场景工厂 `sub_405C70` 里 case 11（`new`）与 case 1（`adv`）
///    **跳向同一段代码**（`docs/29` §3.2 实测：两处都是 `call sub_403140`
///    后 `jmp LABEL_16`），`sub_42B620` 之后走 `sub_422250`/`sub_422560`/
///    `sub_422700` —— 那是 **ADV 场景类 class B**，不是一张 `.rat`。
/// 3. `new` 的语义是「**清空进度 + 进 ADV**」：`sub_41AD20` 的 case 1 把
///    存档头清零（`0x41AF74` 那段 51628 字节的搬运），
///    然后 `sub_41C250` 用清出来的 `header[2] = 1` 去查 `id.tbl` 的 `ID_0001`。
///
/// 所以 `rule_for(New)` 返回 `None` 是**正确的**，不是缺口 ——
/// `New` 要走的不是「查 `.rat`」而是「查 `id.tbl` 拿脚本」。
/// 那条路在 [`crate::modes::adv::scenario::new_game_script`]。
///
/// 这也是本表第一次能说清「为什么某条是 `None`」而不是「还没查到」。
///
/// # 每张子表在 `ga_base.tbl` 里的段名**必须逐条实测**，不能按「看起来该在哪」
///
/// 这里踩过一次：`CONFIG` 在 `[BASE]` 段而不是 `[TEX32]`/`[PARAM]`，
/// 而 `TITLE`/`DIALOG`/`MENU`/`EYECATCH`/`GAMEOVER`/`CHAPTER` 全在 `[TEX32]`。
/// 凭印象填段名会让 7 条路由里 6 条报「拿不到子表路径」。
/// 实测来源：`ga_base.tbl` 的 62 条记录的 `section_hash` →
/// [`ResourceIndex::parse`](crate::resource_index::ResourceIndex::parse) 之后的 `sections()`，
/// 逐条对过的就是上表。
///
/// 注意 `TEX16` 那套（`title16.tbl` / `coscrNN.rat`）被
/// [`ResourceIndex::parse`](crate::resource_index::ResourceIndex::parse) 整段丢弃，
/// 所以 `get_path("TEX32", …)` 拿到的
/// 一定是 32 位版本，不会串到 16 位那批。
///
/// # 仍未确定的
///
/// `Slg` / `SlgResult` / `Map` / `Movie` / `Param` / `New` / `Ending` /
/// `Test` / `Adv`（共 9 条）。
///
/// 它们的资源**不是一张按名字查的 `.rat`**：`adv` 走脚本 + `Adv.tbl` 的窗口，
/// `movie` 走 `Movie.tbl` 的容器号，`slg`/`map` 走各自的逻辑数据。
///
/// `Save` 曾经也在这一列里，理由是「`ga_base.tbl` 的 `[SLG]` 段只有
/// `LOAD_32`，看起来是战棋读档」。`docs/85` §2 查清了真正的线：
/// `[BASE]:SAVELOAD` → `SaveLoad.tbl` 的 `TEX32` 段里 `LOAD`/`SAVE` 一对键。
/// 现在 `Load`/`Save` 走**同一个子表、同一段**，只差一个键 ——
/// 这也解释了为什么存档界面能直接复用 `title/saveload/` 的整套实现。
///
/// 剩下 9 条里 `Param` / `Ending` / `Test` / `Slg` / `SlgResult` / `Map` /
/// `Movie` 连候选都没有；`New` 是**确定没有** `.rat`（见上）。
pub(crate) fn rule_for(request: SceneRequest) -> Option<RouteRule> {
    match request.kind {
        SceneKind::Title => Some(RouteRule::in_table(
            "TEX32",
            "TITLE",
            "TITLE",
            "TITLE",
            TemplateArg::None,
        )),
        SceneKind::Menu => Some(RouteRule::in_table(
            "TEX32",
            "MENU",
            "MENU",
            "MENU",
            TemplateArg::None,
        )),
        SceneKind::Config => {
            let key = request.config.unwrap_or_default().key_for();
            Some(RouteRule::in_table(
                "BASE",
                "CONFIG",
                "TEX32",
                key,
                TemplateArg::None,
            ))
        }
        SceneKind::Dialog => {
            // 没有变体的 dialog 请求是**数据不完整**，不是「随便给一张」：
            // 6 个变体对应 6 种完全不同的确认语义，猜错就是弹错框。
            let variant = request.dialog?;
            Some(RouteRule::in_table(
                "TEX32",
                "DIALOG",
                "DIALOG",
                variant.key(),
                TemplateArg::None,
            ))
        }
        SceneKind::GameOver => Some(RouteRule::in_base("TEX32", "GAMEOVER", TemplateArg::None)),
        // 读档界面：`BASE:SAVELOAD` → `SaveLoad.tbl:TEX32:LOAD` = `pfscr00.rat`。
        //
        // # 为什么这条路之前被判成「证据不足」
        //
        // 旧注释找的是 `ga_base.tbl` 的 `[SLG]` 段里的 `LOAD_32 = pzscr00.rat`，
        // 并正确怀疑「它在 SLG 段里、且叫 LOAD_*，看起来是战棋读档」——
        // **那个怀疑是对的**，`SLG/LOAD_32` 确实不是标题菜单的读档。
        //
        // 但漏看了另一条线：`ga_base.tbl` 的 `[BASE]` 段里明明有
        // `SAVELOAD = dat\gadat000.pak+SaveLoad.tbl`，而那张表里正好有
        // `LOAD` / `SAVE` 一对键，值分别是 `pfscr00.rat` / `pfscr10.rat`。
        //
        // # 证据（`docs/85` §2，实测）
        //
        // ```text
        // ga_base.tbl  [BASE] SAVELOAD = dat\gadat000.pak+SaveLoad.tbl
        // SaveLoad.tbl [TEX32] LOAD   = dat\gadat032.pak+pfscr00.rat
        //              [TEX32] SAVE   = dat\gadat032.pak+pfscr10.rat
        // ```
        //
        // 两个 `.rat` 都实测存在于 `gadat032.pak`。
        // `--debug router load` 的「状态」行会给出解压后字节数作为活证据。
        SceneKind::Load => Some(RouteRule::in_table(
            "BASE",
            "SAVELOAD",
            "TEX32",
            "LOAD",
            TemplateArg::None,
        )),
        // 存档界面：与 `Load` **同一条子表、同一个段**，只差键 ——
        // `SaveLoad.tbl:TEX32:SAVE` = `dat\gadat032.pak+pfscr10.rat`。
        //
        // 入口是 ADV 暂停菜单按钮 92（`sub_412C00` 跳表 `92 → 13`，
        // 见 `modes::adv::menu::MENU_BUTTON_FORWARD`），
        // 目标即本场景类型 `Save`(13)。
        //
        // 在补这条规则之前，按钮 92 从 `modes/adv/menu.rs` 一路走到
        // `modes/title/mod.rs` 的 `PhaseTransition::OpenAdvOverlay`，
        // 然后倒在 `router::resolve` 的 `NoRule(Save)` 上，只打一行
        // 「[叠层] 路由解析失败」并留在 ADV —— 玩家点「存档」毫无反应。
        // 现象与原因隔了两层，所以这里把因果写在规则旁边。
        //
        // 值本身早已实测（`docs/85` §2，`saveload_table_has_both_load_and_save_keys`
        // 一直钉着这一对键），缺的只是这张映射表里的一个分支。
        SceneKind::Save => Some(RouteRule::in_table(
            "BASE",
            "SAVELOAD",
            "TEX32",
            "SAVE",
            TemplateArg::None,
        )),
        // 鉴赏（按钮 4）：**两级间址**，见 `docs/85` §7。
        //
        // ```text
        // ga_base.tbl [TEX32] ALBUM = dat\gadat000.pak+Album.tbl
        // Album.tbl   [ALBUM] ENTRY = "999"          ← 具名键，值是编号
        //             [ALBUM] id=999 → "SELECT"      ← ★ ordinal 条目，值是段名
        //             [SELECT] BASE = "pxscr02.rat"  ← 最终资源
        // ```
        //
        // # 为什么 `ENTRY` 可以当常量用
        //
        // Lead 查证：`ALBUM:ENTRY` 槽 `0x4D37F4` 有三处引用
        // （`0x40820C` / `0x4096D2` / `0x40B130`），**全部是 `GetIntFromKey` 读**，
        // 零写入。整个引擎也没有「写键」API —— 读取类名就叫 `CIdxRead`。
        //
        // ⇒ `999` 是**数据**，不是运行时状态，不会被改写。
        //
        // # ⚠ 两个不同的 ENTRY 槽，别混
        //
        // | 槽 | 段 | 用途 |
        // |---|---|---|
        // | `0x4D3654` | **BASE** | 启动 director（`"title"` → 8）|
        // | `0x4D37F4` | **ALBUM** | 鉴赏页（`999` → `SELECT`）|
        SceneKind::Appendix => Some(
            RouteRule::in_table("TEX32", "ALBUM", "ALBUM", "ENTRY", TemplateArg::None)
                .with_second_level("BASE"),
        ),
        SceneKind::ChapterTitle => {
            Some(RouteRule::in_base("TEX32", "CHAPTER", TemplateArg::Chapter))
        }
        SceneKind::Eyecatch => Some(RouteRule::in_table(
            "TEX32",
            "EYECATCH",
            "EYECATCH",
            "EYECATCH",
            TemplateArg::Chapter,
        )),
        _ => None,
    }
}
