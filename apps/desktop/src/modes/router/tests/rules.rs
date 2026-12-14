//! 路由规则：哪些类型有规则、规则的段/键对不对、模板参数怎么处理。

use super::*;

// ---- 路由规则 ----

/// 10 条已确定的路由，段/键必须与反编译里读的一致。
#[test]
fn rule_for_the_ten_confirmed_scenes() {
    let title = rule_for(SceneRequest::plain(SceneKind::Title)).unwrap();
    assert_eq!((title.section, title.key), ("TITLE", "TITLE"));
    assert_eq!(title.template, TemplateArg::None);

    let menu = rule_for(SceneRequest::plain(SceneKind::Menu)).unwrap();
    assert_eq!((menu.section, menu.key), ("MENU", "MENU"));

    let config = rule_for(SceneRequest::plain(SceneKind::Config)).unwrap();
    assert_eq!((config.section, config.key), ("TEX32", "CONFIG"));

    let config_v = rule_for(SceneRequest::config(
        crate::modes::title::config::Restrictions {
            voice: true,
            restricted_items: false,
        },
    ))
    .unwrap();
    assert_eq!((config_v.section, config_v.key), ("TEX32", "DISABLE_V"));

    let config_a = rule_for(SceneRequest::config(
        crate::modes::title::config::Restrictions {
            voice: false,
            restricted_items: true,
        },
    ))
    .unwrap();
    assert_eq!((config_a.section, config_a.key), ("TEX32", "DISABLE_A"));

    let config_av = rule_for(SceneRequest::config(
        crate::modes::title::config::Restrictions {
            voice: true,
            restricted_items: true,
        },
    ))
    .unwrap();
    assert_eq!((config_av.section, config_av.key), ("TEX32", "DISABLE_AV"));

    let go = rule_for(SceneRequest::plain(SceneKind::GameOver)).unwrap();
    // GAMEOVER 直接写在 ga_base 的 TEX32 段里，不套子表
    assert_eq!(go.table, None);
    assert_eq!((go.section, go.key), ("TEX32", "GAMEOVER"));

    let chapter = rule_for(SceneRequest::plain(SceneKind::ChapterTitle)).unwrap();
    assert_eq!(chapter.table, None);
    assert_eq!(chapter.template, TemplateArg::Chapter);

    let eye = rule_for(SceneRequest::plain(SceneKind::Eyecatch)).unwrap();
    assert_eq!(eye.template, TemplateArg::Chapter);
    assert_eq!(eye.key, "EYECATCH");

    // 读档（`docs/85` §2）：走 BASE:SAVELOAD 指到的 SaveLoad.tbl，
    // **不是** SLG 段那个 LOAD_32（那是战棋读档，值也不同）。
    let load = rule_for(SceneRequest::plain(SceneKind::Load)).unwrap();
    let table = load.table.expect("load 必须套 SaveLoad.tbl");
    assert_eq!(
        (table.base_section, table.base_key),
        ("BASE", "SAVELOAD"),
        "子表必须从 BASE:SAVELOAD 取"
    );
    assert_eq!((load.section, load.key), ("TEX32", "LOAD"));

    // 存档（`docs/85` §2 + `docs/104` §4 #3）：与 `Load` **同子表、同段**，
    // 只差一个键。ADV 暂停菜单按钮 92 的目标就是它。
    let save = rule_for(SceneRequest::plain(SceneKind::Save)).unwrap();
    let table = save.table.expect("save 必须套 SaveLoad.tbl");
    assert_eq!(
        (table.base_section, table.base_key),
        ("BASE", "SAVELOAD"),
        "存档与读档共用 BASE:SAVELOAD 指到的同一张子表"
    );
    assert_eq!((save.section, save.key), ("TEX32", "SAVE"));
    assert_eq!(save.template, TemplateArg::None);
    assert_eq!(save.second_level, None, "存档是一级间址，不是 Album 那种两级");
    // 一对键不能指到同一张图：`LOAD`/`SAVE` 必须是两个不同的值。
    assert_ne!(
        (load.section, load.key),
        (save.section, save.key),
        "读写两个界面不能共用同一个键"
    );

    // 鉴赏（`docs/85` §7）：两级间址。
    //
    // ```text
    // TEX32:ALBUM → Album.tbl
    // ALBUM:ENTRY = "999"        → id 999 → "SELECT"
    // SELECT:BASE = pxscr02.rat
    // ```
    let appendix = rule_for(SceneRequest::plain(SceneKind::Appendix)).unwrap();
    let table = appendix.table.expect("appendix 必须套 Album.tbl");
    assert_eq!(
        (table.base_section, table.base_key),
        ("TEX32", "ALBUM"),
        "子表必须从 TEX32:ALBUM 取"
    );
    assert_eq!(
        (appendix.section, appendix.key),
        ("ALBUM", "ENTRY"),
        "第一跳读 ALBUM:ENTRY（**不是** BASE:ENTRY —— 那是启动 director 用的）"
    );
    assert_eq!(
        appendix.second_level,
        Some(SecondLevel { key: "BASE" }),
        "第二跳在目标段里读 BASE"
    );
    // 其余 8 条都不能是两级 —— 防止有人复制粘贴时漏删
    for req in [
        SceneRequest::plain(SceneKind::Title),
        SceneRequest::plain(SceneKind::Menu),
        SceneRequest::plain(SceneKind::Config),
        SceneRequest::plain(SceneKind::GameOver),
        SceneRequest::plain(SceneKind::ChapterTitle),
        SceneRequest::plain(SceneKind::Eyecatch),
        SceneRequest::plain(SceneKind::Load),
        SceneRequest::plain(SceneKind::Save),
    ] {
        assert_eq!(
            rule_for(req).unwrap().second_level,
            None,
            "只有 appendix 是两级间址"
        );
    }
}

/// dialog 的 6 个变体各自指向 `dialog.tbl` 里自己的键，互不串台。
#[test]
fn each_dialog_variant_uses_its_own_table_key() {
    let mut seen = Vec::new();
    for (key, variant, _) in DialogVariant::ALL {
        let rule = rule_for(SceneRequest::dialog(variant)).expect("每个变体都要有规则");
        assert_eq!(rule.key, key, "{variant:?} 应读 {key}");
        assert_eq!(rule.section, "DIALOG");
        // 一定要走 dialog.tbl，不能落到 ga_base 自己
        let table = rule.table.expect("dialog 必须套 dialog.tbl");
        assert_eq!(table.base_key, "DIALOG");
        assert_eq!(table.base_section, "TEX32");
        seen.push(rule.key);
    }
    seen.sort_unstable();
    let n = seen.len();
    seen.dedup();
    assert_eq!(seen.len(), n, "6 条规则不能有两条指向同一个键");
}

/// 每条已确定的路由，它在 `ga_base.tbl` 里引用的那个 `(段, 键)`
/// **必须真的存在**，否则运行期会报 `MissingTable`。
///
/// 这条抓的是「段名凭印象填」这一类错误 —— 实际上 `CONFIG` 在
/// `[BASE]` 段而不是 `[TEX32]`，`TITLE`/`MENU`/`DIALOG`/`EYECATCH`/
/// `GAMEOVER`/`CHAPTER` 才在 `[TEX32]`。写错段名时这条会立刻红。
#[test]
fn every_rule_quotes_a_real_base_table_entry() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let cases: Vec<(&str, SceneRequest)> = vec![
        ("Title", SceneRequest::plain(SceneKind::Title)),
        ("Menu", SceneRequest::plain(SceneKind::Menu)),
        ("Config", SceneRequest::plain(SceneKind::Config)),
        ("Eyecatch", SceneRequest::plain(SceneKind::Eyecatch)),
        ("GameOver", SceneRequest::plain(SceneKind::GameOver)),
        ("Dialog", SceneRequest::dialog(DialogVariant::Exit)),
        ("Save", SceneRequest::plain(SceneKind::Save)),
    ];
    for (label, req) in cases {
        let rule = rule_for(req).unwrap();
        let Some(table) = rule.table else {
            // 不套子表的规则直接查 ga_base 自己
            assert!(
                base.get(rule.section, rule.key).is_some(),
                "{label}: ga_base.tbl 的 [{}] 段没有 {}",
                rule.section,
                rule.key
            );
            continue;
        };
        let got = base.get(table.base_section, table.base_key);
        assert!(
            got.is_some(),
            "{label}: ga_base.tbl 的 [{}] 段没有 {} —— 段名写错了？",
            table.base_section,
            table.base_key
        );
        // 拿到的必须是 .tbl 条目，不是 .rat（.rat 不需要再套一层子表）
        let v = got.unwrap();
        assert!(
            v.to_ascii_lowercase().contains(".tbl"),
            "{label}: [{}]:{} 指向 {v}，不是一张表",
            table.base_section,
            table.base_key
        );
    }
}

/// 没有变体的 dialog 请求**没有规则** —— 而不是随便挑一个变体。
#[test]
fn dialog_without_variant_has_no_rule() {
    assert!(rule_for(SceneRequest::plain(SceneKind::Dialog)).is_none());
}

/// 9 条未确定的路由必须返回 `None`，将来查清了再逐条放开。
///
/// # 数量的变化
///
/// 本来 12 条 → `Load` 查清（`docs/85` §5，`BASE:SAVELOAD → TEX32:LOAD`）→ 11 条
/// → `Appendix` 查清（`docs/85` §7，两级间址）→ 10 条
/// → `Save` 查清（`docs/104` §4 #3，`TEX32:SAVE`，与 `Load` 同表同段）→ **9 条**。
///
/// **这个数字再变小时，要同时改三处**：本测试、`rule_coverage_is_exactly_*`、
/// 以及 `rule.rs` 顶部那张表 —— 否则三者会互相矛盾。
#[test]
fn the_nine_unresolved_scenes_have_no_rule_yet() {
    for kind in [
        SceneKind::Adv,
        SceneKind::Slg,
        SceneKind::SlgResult,
        SceneKind::Map,
        SceneKind::Movie,
        SceneKind::Param,
        SceneKind::New,
        SceneKind::Ending,
        SceneKind::Test,
    ] {
        assert!(
            rule_for(SceneRequest::plain(kind)).is_none(),
            "{} 的路由尚未确定，不应有规则",
            kind.entry_name()
        );
    }
}

/// 「有规则」的集合必须正好是那 10 个，不多不少。
#[test]
fn rule_coverage_is_exactly_ten_scene_kinds() {
    let with_rules: Vec<SceneKind> = SCENE_KIND_TABLE
        .iter()
        .map(|(_, _, k)| *k)
        .filter(|k| {
            let req = if *k == SceneKind::Dialog {
                SceneRequest::dialog(DialogVariant::Exit)
            } else {
                SceneRequest::plain(*k)
            };
            rule_for(req).is_some()
        })
        .collect();
    assert_eq!(
        with_rules,
        vec![
            SceneKind::Dialog,
            SceneKind::Eyecatch,
            SceneKind::ChapterTitle,
            SceneKind::Title,
            SceneKind::Load,
            SceneKind::Save,
            SceneKind::Config,
            SceneKind::Appendix,
            SceneKind::Menu,
            SceneKind::GameOver,
        ],
        "已确定的 10 条路由（按表顺序）"
    );
}
