//! 资源硬编码审计 —— 用户原话：**「资源必须还用原来那些只是更换启动器」**。
//!
//! # 这个文件为什么存在
//!
//! 「只换主程序、资源一个字节都不动」这条要求，落到代码上是一条硬约束：
//! **资源名必须来自游戏自己的表**（`ga_base.tbl` → `Adv.tbl` / `title.tbl` / …），
//! 而不该出现在 `.rs` 的字符串字面量里。
//!
//! 写死的名字会在三种情况下**静默用错图**：
//!
//! * **换语言版**：`TEX32` / `TEX16` 两套表并行（`docs/11` §2），日文版与其它版本的
//!   资源名不一定一致；
//! * **换贴图包**：mod 把 `pawwin.t32` 换成高分辨率版本，程序却还在按旧名字找；
//! * **表里那条记录本身改了名**：`map.tbl` 里就写作 `Pawwin.t32`（首字母大写），
//!   而 `Adv.tbl` 里是 `pawwin.t32`（`docs/11` §6.3）—— 写死哪一个都会在另一条路上错。
//!
//! 而「静默」是这里最坏的属性：出错时画面只是**换了一张图**或**一片空白**，
//! 没有崩溃、没有日志，没人会想到根因是「资源名写错了」。所以要靠机械检查。
//!
//! # 为什么不做成「一加就红」的暴躁测试
//!
//! 一个只会喊红的测试，下场一定是被人加 `#[ignore]` 或者干脆删掉 ——
//! 那时候连「有人在盯着」这个信号都没了，比没有测试更糟。
//!
//! 而且**并非所有带扩展名的字面量都是资源硬编码**：
//!
//! * `"Bg.tbl"` 是**表名**。表名本身就是入口约定（`ga_base.tbl` 是启动入口，
//!   没有「谁指向它」），写死它不违反任何东西；
//! * `"{name}.scn"` 是**模板**，`name` 来自命令行或表，模板本身不是资源身份；
//! * `".t32"` 是**后缀判断**，作用在运行期字符串上，不是「我要读这个文件」。
//!
//! 把这三类也判红，等于逼人删掉正确的代码。
//!
//! 所以规则是：**可以加，但必须写清两件事** ——
//!
//! 1. [`AllowEntry::source`]：这个资源的**正确来源**是什么（哪张表的哪个段:键）。
//!    有表可读就必须写出来；确实没有表可读（演示默认值、用户输入）就写清为什么。
//! 2. [`AllowEntry::reason`]：为什么现在写死它**不会**让人用错资源。
//!
//! 台账之外的字面量 ⇒ 红；登记了但两个字段敷衍 ⇒ 红（[`allowlist_entries_explain_themselves`]）；
//! 登记了但代码里已经找不到 ⇒ 也红（[`allowlist_has_no_stale_entries`]，提示把台账那行删掉）。
//!
//! # 四条测试分别在管什么
//!
//! | 测试 | 管什么 |
//! |---|---|
//! | [`no_unapproved_resource_literals`] | 生产代码里每个资源字面量都在台账里 |
//! | [`allowlist_entries_explain_themselves`] | 台账每一条都写了来源与理由，不能敷衍 |
//! | [`allowlist_has_no_stale_entries`] | 台账里没有「代码已经不用了」的死条目 |
//! | [`declared_kind_matches_the_scanner`] | 台账写的分类与字面量形状一致（防止把债标成「表名」蒙混） |
//! | [`hardcoded_names_name_their_table`] | 标成硬编码的，必须点名「哪张表本来就有它」 |
//! | [`scan_is_not_blind`] | 扫描本身没瞎（文件数/命中数下界 + 测试代码真的被排除了） |
//! | [`lexer_sees_code_but_not_comments`] | 词法器本身的行为被钉住 |
//! | [`print_audit_report`] | 打印人类可读的汇总（`-- --nocapture` 可见） |
//!
//! # 扫描范围
//!
//! * `apps/desktop/src/**/*.rs`
//! * `crates/*/src/**/*.rs`
//!
//! **不含**：`tests/`、`benches/`、`examples/`、以 `tests.rs` / `testdata.rs` /
//! `*_tests.rs` 命名的文件，以及 `#[cfg(test)]` 区域内部。
//!
//! 测试代码里写死资源名是**对的**（断言就该写具体值），审它没有意义，
//! 而且会让台账被几百条测试数据淹没。这条排除规则本身由
//! [`scan_is_not_blind`] 守着 —— 否则「扫描器坏了什么都不报」和「代码干净」
//! 在输出上完全一样，那才是最危险的失败模式。
//!
//! # 已知限制
//!
//! 这是**静态**检查：它保证「字面量有登记、有理由」，不保证运行期真的读了表。
//! 运行期那一层由 `cargo test -p desktop` 里那些带真实容器数据的测试负责
//! （数据目录不存在时它们自动跳过）。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// 台账
// ---------------------------------------------------------------------------

/// 一个资源字面量的分类。**由字面量形状机械决定**，不是人工判断。
///
/// 之所以要机械决定：如果分类靠人填，把一条 `pasbar.t32` 标成 `Table` 就能
/// 绕过 [`hardcoded_names_name_their_table`]。所以 [`declared_kind_matches_the_scanner`]
/// 会把台账里的分类和扫描器的分类逐条比对。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// **表名**：`Bg.tbl` / `ga_base.tbl` / `Adv.tbl` …
    ///
    /// 表名是入口约定，没有「哪张表指向表名自己」，所以它写死是**合理的**。
    Table,
    /// **模板**：含占位符（`{n}.scn` / `gadat{id:03}.pak` / `{name}.wav`）。
    ///
    /// 占位符的值来自表或命令行，模板本身不是资源身份。
    Template,
    /// **纯扩展名**：`".scn"` / `".t32"` / `".wav"` / `".pak"`。
    ///
    /// 用在 `ends_with` / `strip_suffix` 这类**后缀判断**上，作用对象是运行期字符串。
    Extension,
    /// **硬编码资源名**：一个不带占位符的真实文件名（`pasbar.t32`）。
    ///
    /// 这一类的每一条都必须点名「哪张表本来就有它」——
    /// 见 [`hardcoded_names_name_their_table`]。
    Hardcoded,
}

impl Kind {
    /// 报告里用的短标签。
    const fn tag(self) -> &'static str {
        match self {
            Self::Table => "表名",
            Self::Template => "模板",
            Self::Extension => "扩展名",
            Self::Hardcoded => "硬编码",
        }
    }
}

/// 台账里的一条。
#[derive(Debug, Clone, Copy)]
pub struct AllowEntry {
    /// 字面量正文（**不含引号**，与扫描结果逐字比对）。
    ///
    /// 为什么按正文而不是「文件:行号」登记：行号每次改动都会漂，
    /// 同一个字面量也可能出现在多个文件里（`ga_base.tbl` 有 5 处）。
    /// 按正文登记只关心「这个名字为什么可以写死」这一件事。
    pub literal: &'static str,
    /// 机械分类，与扫描器算出来的必须一致。
    pub kind: Kind,
    /// **正确来源**：哪张表的哪个段:键给出这个名字。
    ///
    /// 确实没有表可读时，写清为什么（例如「用户在命令行给的名字」）。
    /// 唯一允许的例外见 [`LEGITIMATE_NON_TABLE_DEFAULTS`]。
    pub source: &'static str,
    /// 为什么这个写死**不会**让人用错资源。
    pub reason: &'static str,
}

/// 台账。**新增一条要写清 [`AllowEntry::source`] 和 [`AllowEntry::reason`]。**
///
/// 排序：先按分类（表名 → 模板 → 扩展名 → 硬编码），再按字面量字典序 ——
/// 硬编码排在最后，因为它们是要被消灭的那一类，放在最显眼的位置。
pub const ALLOWED: &[AllowEntry] = &[
    // ---- 表名：入口约定，没有「谁指向表名自己」 ----
    AllowEntry {
        literal: "ga_base.tbl",
        kind: Kind::Table,
        source: "自身：启动入口表，由 `Assets::read_path` 按名字直接打开（docs/11 §2）",
        reason: "它是**所有**表的根：`TEX32`/`BASE`/`PARAM` 段都在这张表里，所以不存在\
                 「另一张表告诉程序它叫什么」。游戏目录里它的名字就是 `ga_base.tbl`，\
                 换资源包也不会改名 —— 改了程序就没有入口了。",
    },
    AllowEntry {
        literal: "Adv.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.ADV → `dat\\gadat000.pak+Adv.tbl`",
        reason: "读窗口配置的第一跳。之所以不先查 `ga_base.tbl` 再跳：`Assets` 本来\
                 就按文件名哈希在全部容器里找，多一跳只多一个失败点，换不来任何\
                 准确性（`modes/adv/ui_buttons.rs` 的 `ADV_TABLE` 文档记了这个决定）。",
    },
    AllowEntry {
        literal: "Bg.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.BG → `dat\\gadat000.pak+Bg.tbl`",
        reason: "背景表名。与 `Adv.tbl` 同一个理由：表名是入口约定，`Assets` 按名字\
                 哈希即可找到，不必先绕一次 `ga_base.tbl`（`modes/adv/bg.rs` 有完整论证）。",
    },
    AllowEntry {
        literal: "Face.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.FACE → `dat\\gadat000.pak+Face.tbl`",
        reason: "立绘/小头像表名。与 `Bg.tbl` 完全同一个理由：表名是入口约定，\
                 `Assets` 按名字哈希就能在全部容器里找到它，先绕一次 `ga_base.tbl` 的\
                 `TEX32.FACE` 再多一跳只会多一个失败点，换不来任何准确性。",
    },
    AllowEntry {
        literal: "SLGF_32.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.SLGF_32 → `dat\\gadat002.pak+SLGF_32.tbl`",
        reason: "鼠标指针表名（`[Cursor]` 段在里面）。与 `Bg.tbl` / `Face.tbl` 同一条\
                 理由：表名是入口约定，`Assets` 按名字哈希就能找到它。\
                 **10 张指针图的文件名一个都没有写死** —— 全在运行期从这张表的\
                 `Cursor` 段 `id=10..=19` 读（`modes/adv/cursor.rs` 有断言钉住这条）。\
                 这里被扫到的只是「哪张表」，不是「哪张图」。",
    },
    AllowEntry {
        literal: "adv_rat.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.RAT → `dat\\gadat000.pak+adv_rat.tbl`",
        reason: "`.rat` 叠加层表名（实测 386 条记录）。同 `Bg.tbl` 的理由：\
                 表名本身没有「谁指向它」这一说，`Assets` 按文件名哈希即可定位，\
                 多绕 `ga_base.tbl` 的 `TEX32.RAT` 一跳只会多一个失败点。",
    },
    AllowEntry {
        literal: "adv_sys.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 BASE.ADV_SYS → `dat\\gadat000.pak+adv_sys.tbl`",
        reason: "说话人名表。`modes/adv/mod.rs` 的 `load_speaker_names` 文档写明了\
                 为什么直接按名字读：多一跳只多一个「表读不到就整条路断」的失败点。",
    },
    AllowEntry {
        literal: "adv_sound.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 BASE.ADV_SND → `dat\\gadat000.pak+adv_sound.tbl`",
        reason: "音效/语音资源表名。同 `adv_sys.tbl`：表名是入口约定，`Assets` 按名字\
                 哈希在全部容器里找就够，不必先绕 `ga_base.tbl` 的 `BASE.ADV_SND` ——\
                 多一跳只多一个「表读不到就整条音频路断」的失败点。",
    },
    AllowEntry {
        literal: "map.tbl",
        kind: Kind::Table,
        source: "ga_base.tbl 的 TEX32.MAP → `dat\\gadat000.pak+Map.tbl`",
        reason: "`TIME_WIN` / `SEMICOLON` 两个窗口键**只**在 `map.tbl` 里（`docs/11` §5），\
                 所以 `ui_layout` 必须单独读它，不能只读 `Adv.tbl`。表名本身没有可查的表。",
    },
    // ---- 模板：占位符的值来自表或命令行 ----
    AllowEntry {
        literal: "{n}.scn",
        kind: Kind::Template,
        source: "脚本名：用户在命令行给（`--script 7080`），这里只补扩展名",
        reason: "容器的键带扩展名，用户不会记得写。模板里的 `n` 是**用户输入**，\
                 不是代码里选的资源，所以没有任何表能给出它。",
    },
    AllowEntry {
        literal: "{name}.scn",
        kind: Kind::Template,
        source: "`--script` 的参数补扩展名；`name` 是用户在命令行给的脚本名",
        reason: "与 `{n}.scn` 是同一处逻辑的两条分支（一条拼容器键、一条算容器 hash）。\
                 `name` 完全来自用户输入，没有任何表会给出它 —— 表里的脚本是按 hash 存的。",
    },
    AllowEntry {
        literal: "{name}.wav",
        kind: Kind::Template,
        source: "`BASE.VOICE` 表里存的是**裸名**（`gae01002`），容器键带 `.wav`",
        reason: "脚本里的语音名是裸名（实测 `gae01002`），而容器键是 `gae01002.wav`。\
                 补扩展名是「把表里的写法换算成容器里的写法」，不是选资源。",
    },
    AllowEntry {
        literal: "gadat{id:03}.pak",
        kind: Kind::Template,
        source: "容器命名规则：编号 3 位补零（`fmt-hub` 的 `HubArchive::open`）",
        reason: "容器号是运行期从表里读出来的（`PATH` 的 `dat\\gadat032.pak+` 前缀），\
                 模板只负责把编号排版成文件名。200 个容器不可能逐个登记。",
    },
    AllowEntry {
        literal: "gadat{p:03}.pak",
        kind: Kind::Template,
        source: "纯展示：`headless` 打印容器号用的 `{:03}` 排版，编号来自已解析的表值",
        reason: "同上一条：值来自表里 `PATH` 前缀解析出的容器号，模板只负责排版。\
                 它甚至不参与资源读取 —— 只出现在报告行里，所以更谈不上用错资源。",
    },
    AllowEntry {
        literal: "ga{:02}.sav",
        kind: Kind::Template,
        source: "ga_base.tbl 的 BASE.SAVEDATA → `save\\ga%02d.sav`",
        reason: "存档槽 → 文件名的换算，`fmt-save::save_file_name` 一处处理\
                 （槽号 `1..=11` 直接对应 `ga01..ga11`，**不做偏移**；设置档用\
                 `settings_file_name()` = 槽 0 = `ga00.sav`）。槽号是运行期数据。",
    },
    // ---- 扩展名：后缀判断，不是「要读这个文件」 ----
    AllowEntry {
        literal: ".scn",
        kind: Kind::Extension,
        source: "格式约定：脚本容器的键以 `.scn` 结尾（`docs/07`）",
        reason: "三处都是 `ends_with(\".scn\")` 形式的后缀判断：用户输入的脚本名带不带\
                 扩展名都该认。作用对象是运行期字符串，不是资源身份。",
    },
    AllowEntry {
        literal: ".t32",
        kind: Kind::Extension,
        source: "格式约定：T32 贴图的键以 `.t32` 结尾（`docs/11`）",
        reason: "`ui_buttons::is_t32_name` 用扩展名把 `.tan`（未实现的特效参数）\
                 分流成「已知不实现」，而不是混进 missing 当坏文件。纯后缀判断。",
    },
    AllowEntry {
        literal: ".tan",
        kind: Kind::Extension,
        source: "格式约定：多帧 TAN 动画的键以 `.tan` 结尾（`docs/57` §6）",
        reason: "`title::load::load_tan_anim`、`adv::page_cursor::load_one` 与\
                 `adv::auto_layer::load_one` 都用\
                 `ends_with(\".tan\")` 判断「这个名字该不该走 TAN 解析器」。\
                 作用对象是 `Adv.tbl` / `.rat` 给的运行期字符串，不是资源身份 ——\
                 具体是哪一张（`pacsr.tan` / `patcsr.tan` / `pabtn03l.tan` / `pabtn13l.tan`）\
                 仍然只由表决定。",
    },
    AllowEntry {
        literal: ".wav",
        kind: Kind::Extension,
        source: "格式约定：音频容器的键以 `.wav` 结尾",
        reason: "与 `{name}.wav` 同一处的幂等判断：名字已经带 `.wav` 就不再补一遍。",
    },
    AllowEntry {
        literal: ".prm",
        kind: Kind::Extension,
        source: "格式约定：全屏实色图元（`CPRMObj`）的键以 `.prm` 结尾（`docs/98` §3）",
        reason: "全仓**只有一处**：`modes::collect_prms` 用 `ends_with(\".prm\")`\
                 把「该不该走 `fmt-prm` 解析器」分流出来（`title::load` /\
                 `minimal` / `adv::menu` 三处都调它，不再各写一份）。\
                 作用对象是 `.rat` 对象表给的运行期字符串，不是资源身份 ——\
                 具体是哪一张（`pqeff00.prm` / `pteff01.prm` / `poeff09.prm` …）\
                 仍然只由 `.rat` 的 `collect_textures` 决定。",
    },
    AllowEntry {
        literal: ".pak",
        kind: Kind::Extension,
        source: "格式约定：容器文件名是 `gadat{编号:03}.pak`",
        reason: "`resource_index` 里对**运行期路径字符串**做 `strip_suffix(\".pak\")`\
                 取容器编号，不涉及任何具体容器的名字。",
    },
    // ---- 硬编码资源名：都要还，但先登记 ----
    AllowEntry {
        literal: "7080.scn",
        kind: Kind::Hardcoded,
        source: "（无表）`--adv` 没给 `--script` 时的**演示默认脚本**；\
                 它不是游戏路径，`BASE.ENTRY` 指向的是 title 场景而不是某个脚本",
        reason: "这是开发者为了「不加参数也能看到四层 UI」挑的样本脚本，不是玩家会走到的\
                 路径。原版没有「默认脚本」这个概念 —— 它的入口是 title 场景。\
                 所以没有任何表会给出这个名字，写死在这里是**诚实的**。\
                 同时旁边还写着它的容器 hash `0x4109_8DED` 作为名字表缺失时的后备。",
    },
    AllowEntry {
        literal: "paswin1.t32",
        kind: Kind::Hardcoded,
        source: "Adv.tbl 的 ADV.SEL_WIN1 记录（`dat\\gadat032.pak+paswin1.t32`）",
        reason: "**【债，新发现】**`choice.rs` 的 `ChoiceWindow::resource()` 直接返回\
                 文件名，而 `SEL_WIN1` 是 `Adv.tbl` 里的一条真记录、`ui_layout` 也已经\
                 在读同一张表。同一份数据有两个来源，表改了这里不会跟着改。\
                 与 `SEL_BAR1/2` 是**同一类**债，只是之前没人发现。",
    },
    AllowEntry {
        literal: "paswin2.t32",
        kind: Kind::Hardcoded,
        source: "Adv.tbl 的 ADV.SEL_WIN2 记录（`dat\\gadat032.pak+paswin2.t32`）",
        reason: "**【债，新发现】**同 [`SEL_WIN1` 那条] —— 4~5 个选项时用的宽版选项框。",
    },
    AllowEntry {
        literal: "pasbar.t32",
        kind: Kind::Hardcoded,
        source: "Adv.tbl 的 ADV.SEL_BAR1 记录（`dat\\gadat032.pak+pasbar.t32`）",
        reason: "**【已知债】**`SEL_BAR1_RESOURCE` 常量。`choice.rs` 自己的文档就写着\
                 「这是兜底默认值，正常路径应该从 `Adv.tbl` 读」，并且点名\
                 `adv_table_audit.rs` 盯着它（那条审计因此把 `SEL_BAR1` 标成 `Loaded`\
                 而不是 `Implemented`）。",
    },
    AllowEntry {
        literal: "pasel.t32",
        kind: Kind::Hardcoded,
        source: "Adv.tbl 的 ADV.SEL_BAR2 记录（`dat\\gadat032.pak+pasel.t32`）",
        reason: "**【已知债】**`SEL_BAR2_RESOURCE`，同 `SEL_BAR1`。",
    },
    AllowEntry {
        literal: "pawwin.t32",
        kind: Kind::Hardcoded,
        source: "Adv.tbl 的 ADV.TALK_WIN 记录（`dat\\gadat032.pak+pawwin.t32`）",
        reason: "**【债，新发现】**`modes::TALK_WIN` 常量。`ui_layout` 已经从 `Adv.tbl`\
                 的 `ADV.TALK_WIN` 读出了同一个名字，这里又写死一遍。\
                 更值得注意的是 `map.tbl` 里写作 `Pawwin.t32`（首字母大写，\
                 同一文件）—— 写死小写这份，等于替表做了「哪张表优先」的决定。",
    },
    AllowEntry {
        literal: "ptscr00.rat",
        kind: Kind::Hardcoded,
        source: "title.tbl 的 TITLE.TITLE 记录（`dat\\gadat032.pak+ptscr00.rat`）",
        reason: "**【债，新发现】**`title::DEFAULT_SCENE`。`router::resolve(SceneKind::Title)`\
                 **已经能**从 `title.tbl` 算出这条完整路径（`routing` 的实测表里就写着它），\
                 所以这条债是可直接还的：把常量换成 `router::resolve` 的结果即可。",
    },
    AllowEntry {
        literal: "title.wav",
        kind: Kind::Hardcoded,
        source: "title.tbl 的 TITLE.BGM 记录（`dat\\gadat010.pak+title.wav`）",
        reason: "**【债，新发现】**`title::TITLE_BGM`。`resource_index::title_table()`\
                 已经把 `title.tbl` 交到手上，读一个 `BGM` 键就能拿到，\
                 现在却写死 —— 换 BGM 的 mod 会失效。",
    },
    // ── 2026-12：`playable` 实现「跨文件跳转」时新增的 3 处 ──
    //
    // 三处都是**结构**，不是具体资源名，所以写死是对的：
    // 原版引擎本身就是这么干的（`id-tbl` 代理在机器码里找到同一批串常量）。
    AllowEntry {
        literal: "{file}.scn",
        kind: Kind::Template,
        source: "引擎拼脚本名的模板。机器码 `0x41F0A0` 里 `push 0x4E3044`（`\"->\"`）\
                 做 `strstr`，`push 4` 做 `strncpy` 取 4 字符，再拼 `0x4E303C`（`\".scn\"`）。\
                 见 `docs/62` §P1。",
        reason: "这是**文件扩展名模板**，不是具体剧本名。真正的文件名来自 `id.tbl` 的 \
                 `FILENAME` 键，由 `scenario::ScenarioTable::by_code()` 查表得到 —— \
                 调用点传进来的是 `file` 变量，不是字面量。\
                 写死模板不会让人用错资源：`.scn` 是格式固定的后缀。",
    },
    AllowEntry {
        literal: ".SCN",
        kind: Kind::Extension,
        source: "跨文件跳转时把 `->` 目标大小写归一化用的比较后缀。\
                 `docs/62` §P1 记录引擎用 `_strnicmp`（大小写不敏感）比较，\
                 所以这里需要一份大写形式。",
        reason: "**扩展名**，不是资源名。它只参与「这个字符串是不是以 .scn 结尾」的判定，\
                 不用于定位文件。永远不会因为写死它而打开错误的资源。",
    },
    AllowEntry {
        literal: "id.tbl",
        kind: Kind::Table,
        source: "`docs/62` §Q1：剧本号 → 文件名的映射表。\
                 机器码在 `sub_41C250` 里用 `SCE_ID` 取表、`ID_%04d` 拼段名、\
                 `CODE`/`FILENAME` 取键（`0x41C301`/`0x41C35A`/`0x41C380`）。",
        reason: "**表名本身**，不是表里的内容。表名是引擎约定的一部分（原版也是硬编码字符串常量），\
                 它的内容（800 条 CODE→FILENAME）全部从表里读，一条都没写死。\
                 若要支持变种引擎，改的是这一个常量，不是散落各处的文件名。",
    },
];

/// 允许 `source` 里**不点表名**的硬编码条目。
///
/// 白名单只有一条：`--adv` 的演示默认脚本。判据是「原版有没有这个概念」——
/// 原版入口是 title 场景，没有「默认脚本」，所以没有表会给它名字。
const LEGITIMATE_NON_TABLE_DEFAULTS: &[&str] = &["7080.scn"];

// ---------------------------------------------------------------------------
// 扫描器
// ---------------------------------------------------------------------------

/// 会被当作「资源文件名」的扩展名（**含点**）。
///
/// 这张表决定扫描灵敏度。加进来只会多报（多报由台账消化），
/// 漏掉则会让检查静默失效 —— 所以宁可长一点。
const RESOURCE_EXTS: &[&str] = &[
    ".t32", ".tbm", ".rat", ".tan", ".tbl", ".scn", ".wav", ".ogg", ".idx", ".pak", ".sav", ".prm",
];

/// 一个「像资源名」的字符串允许出现的字符。
///
/// 这个字符集是用来排除**散文**的：`"容器里找不到 {}；标题 BGM 在 gadat010.pak…"`
/// 这类提示文本里也有 `.pak`，但它含空格、逗号、中文，不该被当成资源字面量。
/// 同时它必须能容纳真实写法：`dat\gadat032.pak+ptscr00.rat`（反斜杠与 `+`）、
/// `ga%02d.sav`（`%`）、`gadat{id:03}.pak`（花括号与冒号）。
const LITERAL_CHARSET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ\
abcdefghijklmnopqrstuvwxyz\
0123456789\
_-./\\+{}%#*?:$";

/// 一个字符串字面量里疑似资源名的一段。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Found {
    /// 字面量正文（已 trim）
    literal: String,
    /// 机械分类
    kind: Kind,
}

/// 把一段字面量正文分类。**返回 `None` 表示「不是资源名」**（散文、格式串、魔法值）。
fn classify(body: &str) -> Option<Found> {
    let b = body.trim();
    // 散文：含空白（`发现 {} 个窗口`、`读不到 Bg.tbl（…）`）
    if b.is_empty() || b.chars().any(char::is_whitespace) {
        return None;
    }
    // 散文：含标点/中文（`容器里找不到 {}；…`）
    if !b.chars().all(|c| LITERAL_CHARSET.contains(c)) {
        return None;
    }
    let lower = b.to_ascii_lowercase();
    let ext = RESOURCE_EXTS.iter().find(|e| lower.ends_with(**e))?;
    let stem = &b[..b.len() - ext.len()];
    let kind = if stem.is_empty() {
        Kind::Extension
    } else if stem.chars().any(|c| matches!(c, '{' | '}' | '%' | '*')) {
        Kind::Template
    } else if *ext == ".tbl" {
        Kind::Table
    } else {
        Kind::Hardcoded
    };
    Some(Found {
        literal: b.to_owned(),
        kind,
    })
}

/// 词法器结果：一张「哪些字节是代码」的掩码 + 所有字符串字面量。
///
/// 为什么要有掩码：`#[cfg(test)]` 区域和花括号匹配必须在**注释与字符串之外**
/// 做，否则 `/// `"Z0"` + 10 字节头` 这种文档注释里的引号会把区域算飞。
/// 掩码与源码**等长同下标**，所以两种信息可以直接对齐。
struct Lexed {
    /// 与源码等长；`b' '` 表示该字节在注释或字符串正文里
    masked: Vec<u8>,
    /// `(字面量正文起点的字节偏移, 正文原文)`
    strings: Vec<(usize, String)>,
}

/// 手写词法器（**不引正则**：本工作区离线构建，`desktop` 也没有 regex 依赖）。
///
/// 认这些 Rust 语法：`//` 行注释、可嵌套的 `/* */` 块注释、
/// `"…"` 普通串（含 `\\` 转义）、`r"…"` / `r#"…"#` 原始串、
/// `b"…"` / `br#"…"#` 字节串、字符字面量 `'a'` / `'\n'` / `'"'` 与生命周期 `'a`。
///
/// 字符字面量必须单独处理：`'"'` 里面的双引号如果被当成串开头，
/// 后面整段代码都会被误判成字符串。而生命周期 `'a` 没有闭合引号，
/// 不能当字符字面量吞掉 —— 判据是「`'` 后面隔一个字符是不是 `'`」。
fn lex(src: &str) -> Lexed {
    let b = src.as_bytes();
    let n = b.len();
    let mut masked = b.to_vec();
    let mut strings = Vec::new();
    let mut i = 0;

    // 把 [from, to) 区间涂成空白
    let blank = |masked: &mut Vec<u8>, from: usize, to: usize| {
        for byte in masked.iter_mut().take(to.min(n)).skip(from) {
            *byte = b' ';
        }
    };

    while i < n {
        // ---- 行注释 ----
        if b[i] == b'/' && i + 1 < n && b[i + 1] == b'/' {
            let start = i;
            while i < n && b[i] != b'\n' {
                i += 1;
            }
            blank(&mut masked, start, i);
            continue;
        }
        // ---- 块注释（Rust 允许嵌套）----
        if b[i] == b'/' && i + 1 < n && b[i + 1] == b'*' {
            let start = i;
            let mut depth = 0usize;
            while i < n {
                if i + 1 < n && b[i] == b'/' && b[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < n && b[i] == b'*' && b[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            blank(&mut masked, start, i);
            continue;
        }
        // ---- 字符字面量 / 生命周期 ----
        if b[i] == b'\'' {
            if i + 1 < n && b[i + 1] == b'\\' {
                // '\'' / '\n' / '\u{..}'：跳过转义后找闭合引号
                let start = i;
                i += 2;
                while i < n && b[i] != b'\'' {
                    i += 1;
                }
                i = (i + 1).min(n);
                blank(&mut masked, start + 1, i.saturating_sub(1));
                continue;
            }
            if i + 2 < n && b[i + 2] == b'\'' {
                // 'a' / '"' / '{'
                blank(&mut masked, i + 1, i + 2);
                i += 3;
                continue;
            }
            // 生命周期 `'a`：原样跳过这个引号
            i += 1;
            continue;
        }
        // ---- 字符串字面量 ----
        if let Some((body_start, body_end, next)) = string_at(b, i) {
            strings.push((body_start, src[body_start..body_end].to_owned()));
            blank(&mut masked, body_start, body_end);
            i = next;
            continue;
        }
        i += 1;
    }

    Lexed { masked, strings }
}

/// 若 `i` 处是一个字符串字面量的开头，返回 `(正文起点, 正文终点, 结尾之后的位置)`。
fn string_at(b: &[u8], i: usize) -> Option<(usize, usize, usize)> {
    let n = b.len();
    // 前缀识别：``、`b`、`r`、`br`。
    // 返回值里 `j` 一律指向**开引号本身**的位置。
    let (raw, mut j) = match (b[i], b.get(i + 1).copied()) {
        (b'"', _) => (false, i),
        (b'r', Some(b'"')) | (b'r', Some(b'#')) => (true, i + 1),
        (b'b', Some(b'"')) => (false, i + 1),
        (b'b', Some(b'r')) => (true, i + 2),
        _ => return None,
    };
    // `r` 前面若是标识符字符，说明这是变量名而不是原始串前缀
    if raw && i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_') {
        return None;
    }
    if raw {
        // r#"…"# / r##"…"## ：数井号
        let mut hashes = 0usize;
        while j < n && b[j] == b'#' {
            hashes += 1;
            j += 1;
        }
        if j >= n || b[j] != b'"' {
            return None;
        }
        j += 1;
        let body_start = j;
        while j < n {
            if b[j] == b'"' {
                let mut k = j + 1;
                let mut seen = 0usize;
                while k < n && b[k] == b'#' && seen < hashes {
                    seen += 1;
                    k += 1;
                }
                if seen == hashes {
                    return Some((body_start, j, k));
                }
            }
            j += 1;
        }
        return None;
    }
    if j >= n || b[j] != b'"' {
        return None;
    }
    j += 1;
    let body_start = j;
    while j < n {
        match b[j] {
            b'\\' => j += 2,
            b'"' => return Some((body_start, j, j + 1)),
            _ => j += 1,
        }
    }
    None
}

/// 找出所有 `#[cfg(test)]` 覆盖的字节区间。
///
/// 两种形态都覆盖：`#[cfg(test)] mod tests { … }`（取到配对花括号）与
/// `#[cfg(test)] mod tests;`（取到分号）。
fn cfg_test_regions(masked: &[u8]) -> Vec<(usize, usize)> {
    const PAT: &[u8] = b"#[cfg(test)]";
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i + PAT.len() <= masked.len() {
        let Some(off) = find(&masked[i..], PAT) else {
            break;
        };
        let start = i + off;
        let mut j = start + PAT.len();
        let mut end = masked.len();
        while j < masked.len() {
            match masked[j] {
                b';' => {
                    end = j + 1;
                    break;
                }
                b'{' => {
                    end = matching_brace(masked, j);
                    break;
                }
                _ => j += 1,
            }
        }
        out.push((start, end));
        // 保证前进（end 可能等于 start，例如属性后面什么都没有）
        i = (end).max(start + 1);
    }
    out
}

/// 在 `haystack` 里找 `needle` 的第一次出现。
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| &haystack[i..i + needle.len()] == needle)
}

/// 从 `open`（一个 `{`）出发，返回配对 `}` **之后**的位置。
fn matching_brace(masked: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < masked.len() {
        match masked[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    masked.len()
}

/// 扫描范围内的一次命中。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    /// 相对仓库根的路径（`crates/...` / `apps/desktop/src/...`）
    file: String,
    /// 行号（1-based）
    line: usize,
    /// 字面量正文
    literal: String,
    /// 机械分类
    kind: Kind,
}

/// 一次完整扫描的结果。
struct Scan {
    /// 参与扫描的 `.rs` 文件数
    files: usize,
    /// 生产代码里的资源字面量（按 `file`/`line` 排好序）
    hits: Vec<Hit>,
}

/// 仓库根：`apps/desktop` 往上两级。
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR 应当是 <root>/apps/desktop")
        .to_path_buf()
}

/// 递归收集 `dir` 下的 `.rs`。
fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// 扫描范围：`apps/desktop/src` + `crates/*/src`。
fn source_files() -> Vec<PathBuf> {
    let root = repo_root();
    let mut out = Vec::new();
    collect_rs(&root.join("apps/desktop/src"), &mut out);
    if let Ok(rd) = std::fs::read_dir(root.join("crates")) {
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            collect_rs(&dir.join("src"), &mut out);
        }
    }
    out.sort();
    out
}

/// 按**文件名约定**判定「整个文件都是测试代码」。
fn is_test_only(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name == "tests.rs" || name == "testdata.rs" || name.ends_with("_tests.rs") {
        return true;
    }
    path.components()
        .any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("tests"))
}

/// 跑一次扫描。
fn scan() -> Scan {
    let root = repo_root();
    let files = source_files();
    let mut hits = Vec::new();
    for path in &files {
        let Ok(src) = std::fs::read_to_string(path) else {
            continue;
        };
        let lexed = lex(&src);
        // 整个文件都是测试的，直接跳过（测试里写死资源名是对的）
        if is_test_only(path) {
            continue;
        }
        let regions = cfg_test_regions(&lexed.masked);
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        for (offset, body) in &lexed.strings {
            if regions.iter().any(|&(a, z)| a <= *offset && *offset < z) {
                continue;
            }
            let Some(found) = classify(body) else {
                continue;
            };
            let line = src.as_bytes()[..*offset]
                .iter()
                .filter(|&&c| c == b'\n')
                .count()
                + 1;
            hits.push(Hit {
                file: rel.clone(),
                line,
                literal: found.literal,
                kind: found.kind,
            });
        }
    }
    hits.sort();
    Scan {
        files: files.len(),
        hits,
    }
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

/// 词法器必须做到：注释里的东西看不见，代码里的字面量看得见。
///
/// 这个测试用**内联片段**（不是读真实文件），所以它测的是词法器本身，
/// 不受仓库内容变化影响。踩过的坑：第一版用「引号配对」扫串，
/// 被 `crates/fmt-hub/src/archive.rs` 里含 `\"` 的串和文档注释里的反引号带偏，
/// 报出了一堆跨行假串。
#[test]
fn lexer_sees_code_but_not_comments() {
    let src = concat!(
        "// \"commented.t32\" 不算数\n",
        "/// \"doc.t32\" 也不算数\n",
        "//! \"inner_doc.t32\" 也不算数\n",
        "/* \"block.t32\" /* 嵌套的 \"nested.t32\" */ 还在注释里 */\n",
        "const A: &str = \"real.t32\";\n",
        "const B: &str = \"escaped\\\"quote.t32\";\n",
        "const C: char = '\"';\n",
        "const D: char = '\\'';\n",
        "const E: &str = r\"raw.t32\";\n",
        "const F: &str = r#\"raw_hash.t32\"#;\n",
        "const G: &str = b\"bytes.t32\";\n",
        "fn lifetime<'a>(x: &'a str) -> &'a str { x }\n",
    );
    let lexed = lex(src);
    let literals: Vec<&str> = lexed
        .strings
        .iter()
        .map(|(_, b)| b.as_str())
        .collect();
    for wanted in [
        "real.t32",
        "escaped\\\"quote.t32",
        "raw.t32",
        "raw_hash.t32",
        "bytes.t32",
    ] {
        assert!(
            literals.contains(&wanted),
            "词法器漏了字面量 {wanted:?}；实际找到 {literals:?}"
        );
    }
    for unwanted in ["commented.t32", "doc.t32", "inner_doc.t32", "block.t32", "nested.t32"] {
        assert!(
            !literals.contains(&unwanted),
            "词法器把注释里的 {unwanted:?} 当成了字面量；实际找到 {literals:?}"
        );
    }
    // 转义引号不能把串截断：`escaped\"quote.t32` 必须是一个完整的串
    assert!(
        literals.iter().any(|b| b.ends_with("quote.t32")),
        "含转义引号的串被截断了：{literals:?}"
    );
}

/// **主闸门**：生产代码里的每个资源字面量都必须在台账里。
///
/// # 红了该怎么办
///
/// 先判断你新加的字符串是哪一类：
///
/// * 表名 / 模板 / 扩展名 ⇒ 在 [`ALLOWED`] 里加一条，`kind` 照实填；
/// * 真实文件名（`xxx.t32` 这种）⇒ **先别加**。先问「哪张表本来有它」：
///   * 有 ⇒ 那是硬编码债，要么改成读表，要么照着已有条目写清 `source` + `reason`；
///   * 没有（演示默认值、用户输入）⇒ 加进 [`LEGITIMATE_NON_TABLE_DEFAULTS`] 并说明。
///
/// 注意：**测试代码不受这条约束** —— `#[cfg(test)]` 里和 `tests.rs` 里写死资源名
/// 是应该的（断言就该写具体值）。
#[test]
fn no_unapproved_resource_literals() {
    let scan = scan();
    let known: BTreeSet<&str> = ALLOWED.iter().map(|e| e.literal).collect();

    let unapproved: Vec<&Hit> = scan
        .hits
        .iter()
        .filter(|h| !known.contains(h.literal.as_str()))
        .collect();

    assert!(
        unapproved.is_empty(),
        "发现 {} 处**未登记**的资源字面量（共扫描 {} 个文件、{} 处字面量）：\n\n{}\n\
         \n\
         用户的要求是「资源必须还用原来那些只是更换启动器」——\n\
         资源名写死在代码里，换语言版 / 换资源包 / 表里改了名，程序就会**静默用错图**。\n\
         \n\
         但这不是要你把那行删掉才算完。先判断它是哪一类：\n\
         \n\
         * 表名（`Bg.tbl`）/ 模板（`{{n}}.scn`）/ 扩展名（`.t32`）\n\
         \x20   ⇒ 这类写死**是对的**，登记进台账就行。\n\
         * 真实文件名（`pasbar.t32` 这种）\n\
         \x20   ⇒ 有表可读的话那就是债：要么改成读表，要么登记时点名是哪张表的哪条记录。\n\
         \n\
         登记位置：`apps/desktop/tests/no_hardcoded_resources.rs` 的 `ALLOWED`，\n\
         格式：\n\
         \n\
         ```text\n\
         AllowEntry {{\n\
         \x20   literal: \"你的字面量\",\n\
         \x20   kind: Kind::Table,   // Table / Template / Extension / Hardcoded\n\
         \x20   source: \"它来自哪张表的哪个段:键；确实没有表就写清为什么\",\n\
         \x20   reason: \"为什么写死它不会让人用错资源\",\n\
         }}\n\
         ```\n\
         \n\
         只写 `source` 不写 `reason`（或者反过来）会被\n\
         `allowlist_entries_explain_themselves` 拦下 —— 敷衍是不行的。",
        unapproved.len(),
        scan.files,
        scan.hits.len(),
        unapproved
            .iter()
            .map(|h| format!("  {}:{}  \"{}\"（{}）", h.file, h.line, h.literal, h.kind.tag()))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// 台账每条都必须回答两个问题：**从哪来**、**为什么不是债**。
///
/// 这是「可以加，但必须写理由」那条规则的执行机构。没有它，
/// `ALLOWED` 会退化成一张「加了就绿」的名单，和 `#[allow(dead_code)]` 一样没用。
#[test]
fn allowlist_entries_explain_themselves() {
    /// 理由下限（字符数，不是字节数 —— 中文一个字算一个）
    const MIN_REASON: usize = 40;
    /// 来源下限。可以短（`ga_base.tbl 的 TEX32.ADV`），但不能空。
    const MIN_SOURCE: usize = 8;
    /// 一眼就知道是敷衍的写法
    const FILLER: &[&str] = &[
        "TODO", "todo", "待补", "暂缺", "略", "无", "不知道", "", "?", "？", "—",
    ];

    let mut problems = Vec::new();
    for e in ALLOWED {
        let reason_len = e.reason.chars().count();
        if reason_len < MIN_REASON {
            problems.push(format!(
                "`{}` 的理由只有 {reason_len} 个字（下限 {MIN_REASON}）：{:?}",
                e.literal, e.reason
            ));
        }
        if FILLER.contains(&e.reason.trim()) || FILLER.contains(&e.source.trim()) {
            problems.push(format!("`{}` 的来源或理由是一句敷衍（{:?} / {:?}）", e.literal, e.source, e.reason));
        }
        if e.source.trim().chars().count() < MIN_SOURCE {
            problems.push(format!(
                "`{}` 的来源只有 {:?} —— 写清「哪张表的哪个段:键」，\
                 或者写清「确实没有表，因为……」。",
                e.literal, e.source
            ));
        }
        if e.reason.contains("TODO") || e.reason.contains("待补") {
            problems.push(format!("`{}` 的理由里还留着 TODO", e.literal));
        }
    }
    assert!(
        problems.is_empty(),
        "台账有 {} 条没把话说清楚：\n\n{}\n\n\
         `ALLOWED` 不是 `#[allow]` —— 每一条都要能让后来人判断「这条还成不成立」。\n\
         来源（哪张表的哪个段:键）+ 理由（为什么写死不会用错资源），两个都要有。",
        problems.len(),
        problems.join("\n")
    );
}

/// 台账里不许有**死条目**：代码里已经找不到这个字面量了。
///
/// # 为什么这条重要
///
/// 还债（把 `pasbar.t32` 改成读 `Adv.tbl`）之后，台账那行不会自己消失。
/// 留在那里就成了「历史上曾经写过」的假记录 —— 下一个人会以为代码还在硬编码，
/// 或者反过来以为台账可信。
#[test]
fn allowlist_has_no_stale_entries() {
    let scan = scan();
    let found: BTreeSet<&str> = scan.hits.iter().map(|h| h.literal.as_str()).collect();

    let stale: Vec<&AllowEntry> = ALLOWED
        .iter()
        .filter(|e| !found.contains(e.literal))
        .collect();

    assert!(
        stale.is_empty(),
        "台账里有 {} 条**已经用不上**的条目（生产代码里找不到这个字面量）：\n\n{}\n\n\
         常见原因，按处理方式分：\n\
         \n\
         * **债还了**（最常见，也是好消息）：把台账里那一行删掉。\n\
         \x20   如果它出现在 `docs/AUDIT-*.md` 的债清单里，那里也一起删。\n\
         * **改成了模板**（`pasbar.t32` → `{{name}}.t32`）：把条目换成模板那条。\n\
         * **只是挪进了测试代码**：那它本来就不该在台账里（测试不受审计）。\n\
         \n\
         台账必须和代码对得上，否则它既不能证明「现在是干净的」，\n\
         也不能证明「以前是什么样」。",
        stale.len(),
        stale
            .iter()
            .map(|e| format!(
                "  \"{}\"（{}，登记时说的来源：{}）",
                e.literal,
                e.kind.tag(),
                e.source
            ))
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// 台账写的分类必须和扫描器机械算出来的一致。
///
/// 防的是「把一条债标成 `Table` 蒙混过关」：分类由字面量形状决定，
/// 不带占位符、不是 `.tbl`、不是纯扩展名的，**只能**是 `Hardcoded`。
#[test]
fn declared_kind_matches_the_scanner() {
    let mut problems = Vec::new();
    for e in ALLOWED {
        match classify(e.literal) {
            None => problems.push(format!(
                "`{}` 按扫描规则根本不是资源字面量 —— 它不会被扫描到，\
                 所以也不该进台账（会被 `allowlist_has_no_stale_entries` 判成死角）。",
                e.literal
            )),
            Some(found) if found.kind != e.kind => problems.push(format!(
                "`{}` 台账写的是 {:?}，但按字面量形状算出来是 {:?}。\n\
                 \x20 分类是机械决定的（.{:?} 结尾、有无占位符），不能按主观愿望填。",
                e.literal, e.kind, found.kind, found.kind
            )),
            Some(_) => {}
        }
    }
    assert!(
        problems.is_empty(),
        "台账分类与扫描器不一致：\n\n{}",
        problems.join("\n")
    );
}

/// 标成 `Hardcoded` 的条目，必须点名「哪张表本来就有它」。
///
/// 这条把「债」从一句感慨变成可查的事实：`source` 里出现 `.tbl` 就说明
/// 表里真有这个名字，还债是**可执行**的；确实没有表可读的（演示默认值），
/// 必须显式进 [`LEGITIMATE_NON_TABLE_DEFAULTS`]，不能靠写一句含糊话绕过去。
#[test]
fn hardcoded_names_name_their_table() {
    let mut problems = Vec::new();
    for e in ALLOWED.iter().filter(|e| e.kind == Kind::Hardcoded) {
        if LEGITIMATE_NON_TABLE_DEFAULTS.contains(&e.literal) {
            continue;
        }
        if !e.source.contains(".tbl") {
            problems.push(format!(
                "`{}` 标成硬编码，但来源 {:?} 里没点出任何 `.tbl`。\n\
                 \x20 要么写上「Adv.tbl 的 ADV.SEL_WIN1」这样能直接去查的位置，\n\
                 \x20 要么承认它确实无表可读，加进 LEGITIMATE_NON_TABLE_DEFAULTS 并说明理由。",
                e.literal, e.source
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "有 {} 条硬编码没说清楚该由哪张表取代它：\n\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// 扫描器本身没有瞎。
///
/// # 为什么必须有这条
///
/// 这个文件里其他测试都是「发现问题就红」。如果扫描器某天坏了 ——
/// 目录找不到、词法器吞掉了全部字面量、`#[cfg(test)]` 区间算飞导致整份文件
/// 被跳过 —— 那些测试会**全部变绿**。绿得毫无意义，而且没人会注意到。
///
/// 所以这里钉三件事：
/// 1. 扫描面足够宽（文件数下界）；
/// 2. 真找到了东西（命中数下界），且目录两侧都有覆盖（`crates/` 与 `apps/`）；
/// 3. 测试代码**确实**被排除了（拿一个已知只在测试里出现的名字反证）。
#[test]
fn scan_is_not_blind() {
    let scan = scan();
    assert!(
        scan.files >= 100,
        "只扫到 {} 个文件 —— 扫描根目录大概找错了（期望 >= 100）。\n\
         扫描范围是 `apps/desktop/src` + `crates/*/src`。",
        scan.files
    );
    assert!(
        scan.hits.len() >= 25,
        "只找到 {} 处资源字面量（期望 >= 25）—— 词法器或分类逻辑可能坏了。\n\
         一个什么都没找到的审计看起来和「代码很干净」一模一样，这是最危险的失败模式。",
        scan.hits.len()
    );
    assert!(
        scan.hits.iter().any(|h| h.file.starts_with("crates/")),
        "命中里没有一条来自 `crates/`：跨 crate 的目录扫描没生效"
    );
    assert!(
        scan.hits.iter().any(|h| h.file.starts_with("apps/")),
        "命中里没有一条来自 `apps/`：桌面壳自己没被扫到"
    );

    // 反证：`crates/fmt-save` 的测试里写了 `ga00.sav`（测试代码），
    // 它**不能**出现在生产命中里 —— 否则说明 `#[cfg(test)]` 排除失效。
    assert!(
        !scan.hits.iter().any(|h| h.literal == "ga00.sav"),
        "`ga00.sav` 只出现在 `#[cfg(test)]` 里，却出现在了生产命中中：\
         `#[cfg(test)]` 区域排除失效。"
    );
    // 反证：`crates/fmt-rat/src/tests.rs` 整个文件都是测试，
    // 它里面的字面量也不该进生产命中。
    assert!(
        !scan.hits.iter().any(|h| h.file.ends_with("/tests.rs")),
        "命中里出现了 `tests.rs` 的文件：测试文件的排除失效。"
    );
}

/// 打印审计汇总（`cargo test -- --nocapture` 可见）。
#[test]
fn print_audit_report() {
    let scan = scan();
    let debts: Vec<&AllowEntry> = ALLOWED
        .iter()
        .filter(|e| e.kind == Kind::Hardcoded)
        .collect();
    let real_debts: usize = debts
        .iter()
        .filter(|e| !LEGITIMATE_NON_TABLE_DEFAULTS.contains(&e.literal))
        .count();

    println!("\n=== 资源字面量硬编码审计 ===");
    println!(
        "扫描 {} 个文件，生产代码里 {} 处资源字面量，台账 {} 条",
        scan.files,
        scan.hits.len(),
        ALLOWED.len()
    );
    for kind in [Kind::Table, Kind::Template, Kind::Extension, Kind::Hardcoded] {
        let n = ALLOWED.iter().filter(|e| e.kind == kind).count();
        println!("  {:<6} {:>2} 条", kind.tag(), n);
    }

    println!("\n--- 硬编码资源名（{} 条系真债）---", real_debts);
    for e in &debts {
        let mark = if LEGITIMATE_NON_TABLE_DEFAULTS.contains(&e.literal) {
            "○"
        } else {
            "●"
        };
        println!("  {mark} {:<14} ← {}", e.literal, e.source);
    }
    if real_debts > 0 {
        println!(
            "\n  ● = 有表可读却写死。还债方式见各自台账条目的 `reason`；\
             还完记得删掉台账那一行，否则 `allowlist_has_no_stale_entries` 会红。"
        );
    }

    println!("\n--- 生产命中的分布（前 40 条）---");
    for h in scan.hits.iter().take(40) {
        println!("  {}:{}  \"{}\"", h.file, h.line, h.literal);
    }
    if scan.hits.len() > 40 {
        println!("  …… 其余 {} 条略", scan.hits.len() - 40);
    }
}
