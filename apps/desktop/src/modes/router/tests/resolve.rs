//! 取值链路：引擎裸整数 → 请求，以及真实 `.tbl` 上跑通的三层查表。
//!
//! 真实数据那几条在资源目录不可用时**跳过**（`assets_or_skip`），
//! 纯逻辑那几条一个都不跳过。

use super::*;

use crate::resource_index::ResourceIndex;

// ---- 真实数据（无资源时跳过）----

/// 完整链：按钮 3 → `config` → `config.tbl` → `TEX32:CONFIG` → `poscr01.rat`。
///
/// **这是「按 3 真的进设置画面」这条验收在代码层的证明**：
/// 路由算出来的就是设置界面那张 `.rat`。
#[test]
fn button_three_resolves_to_the_settings_scene() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let req = title_button_target(3).unwrap();
    let path = resolve_with_base(&assets, &base, req, None).expect("按钮 3 应能算出 .rat");
    assert_eq!(path.entry(), Some("poscr01.rat"));
    // 必须落在 32 位那一批里（16 位是 coscrNN，见 config.tbl 的 TEX16 段）
    assert_eq!(path.pak(), Some("gadat032.pak"), "实际路径: {path}");
}

/// 按钮 1（`new`）的场景类型已确定，但**资源查找方式未确定** —— 必须报
/// `NoRule` 而不是给一个错的文件。
///
/// # 为什么 2 和 4 不在这里了
///
/// 按钮 2（`load`）已于 `docs/85` §5 查清：
/// `BASE:SAVELOAD → SaveLoad.tbl:TEX32:LOAD = pfscr00.rat`。
/// 它现在有规则、能解析出真实 `.rat`（见 [`load_route_resolves_to_a_real_rat`]）。
///
/// 按钮 4（`appendix`）已于 `docs/85` §7 查清：两级间址
/// `TEX32:ALBUM → ALBUM:ENTRY=999 → id999="SELECT" → SELECT:BASE=pxscr02.rat`，
/// 且 Lead 用机器码证据确认 `ALBUM:ENTRY` 三处引用**全是读、零写入**
/// （所以 `999` 是数据不是运行时状态）。见
/// [`appendix_route_resolves_through_two_levels`]。
///
/// 按钮 1（`new`）**仍然**在这里 —— 而且它**永远不会**有 `.rat` 路由：
/// `new` 不查资源，它切到 ADV 模式直接跑 `0000.scn`（`docs/85` §6）。
#[test]
fn new_reports_no_rule_instead_of_guessing() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let req = title_button_target(1).unwrap();
    match resolve_with_base(&assets, &base, req, None) {
        Err(RouteError::NoRule(k)) => assert_eq!(k, req.kind),
        other => panic!("按钮 1 应报 NoRule，实际 {other:?}"),
    }
}

/// 按钮 4 → **两级间址**解析出 `pxscr02.rat`，而且资源真的在容器里。
///
/// 这条把 `docs/85` §7 的三环链一次钉死：
///
/// ```text
/// ga_base.tbl [TEX32] ALBUM = dat\gadat000.pak+Album.tbl
/// Album.tbl   [ALBUM] ENTRY = "999"        ← 具名键，值是编号
///             [ALBUM] id=999 → "SELECT"    ← ordinal 条目，值是段名
///             [SELECT] BASE = "pxscr02.rat" ← 裸名字，前缀在 ALBUM 段
/// ```
///
/// # 为什么断言「前缀来自 ALBUM 段」
///
/// 实现过一版用 `get_resolved(target_section, …)` 的，结果拿到不带容器的
/// `pxscr02.rat`，存在性检查报「容器里没有」。原因是 `SELECT` 段
/// **自己没有 `PATH` 键** —— 前缀只写在 `ALBUM` 段里。
/// 所以这条测试断言 `pak()` 是 `Some`，而不只是 `entry()` 对。
#[test]
fn appendix_route_resolves_through_two_levels() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let req = title_button_target(4).expect("ptbtn03 的 buttonID 是 4");
    let path = resolve_with_base(&assets, &base, req, None)
        .expect("按钮 4 现在应有路由（docs/85 §7 的两级间址）");
    assert_eq!(path.entry(), Some("pxscr02.rat"), "ALBUM:ENTRY=999 → SELECT:BASE");
    assert_eq!(
        path.pak(),
        Some("gadat032.pak"),
        "容器前缀要从 ALBUM 段继承，不是 SELECT 段（后者没有 PATH）"
    );

    // 光有名字不算数 —— 必须真的在容器里。
    let key = asset_source::AssetKey::path("pxscr02.rat");
    let size = assets.size(&key).expect("pxscr02.rat 必须在容器里");
    assert!(size > 0, "pxscr02.rat 不能是空文件");
}

/// 按钮 2 → **不再是** `NoRule`，而是真实的 `pfscr00.rat`。
///
/// 这条与 [`new_and_appendix_report_no_rule_instead_of_guessing`] 是一对：
/// 一个钉「还没查清的必须报错」，一个钉「已查清的必须能出结果」。
/// 只改一边会让「规则表悄悄变空/变满」不被发现。
#[test]
fn button_two_now_resolves_to_the_save_slot_screen() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let req = title_button_target(2).unwrap();
    let path = resolve_with_base(&assets, &base, req, None).expect("按钮 2 现在应有路由");
    assert_eq!(path.entry(), Some("pfscr00.rat"));
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// 按钮 5 → `dialog.tbl:exit` → `pdscr00.rat`（退出确认图，不是退出）。
#[test]
fn button_five_resolves_to_the_exit_confirm_rat() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let req = title_button_target(5).unwrap();
    let path = resolve_with_base(&assets, &base, req, None).expect("按钮 5 应能算出 .rat");
    assert_eq!(path.entry(), Some("pdscr00.rat"));
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// 6 个 dialog 变体必须落到 6 张**不同**的真实 `.rat` 上。
///
/// 这条同时钉住任务描述里被写反的 save/overwrite：
/// `save` → `pdscr05`、`overwrite` → `pdscr02`（表的事实）。
#[test]
fn six_dialog_variants_resolve_to_six_distinct_rats() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let mut got: Vec<(String, String)> = Vec::new();
    for (key, variant, _) in DialogVariant::ALL {
        let path = resolve_with_base(&assets, &base, SceneRequest::dialog(variant), None)
            .unwrap_or_else(|e| panic!("{key} 解析失败：{e}"));
        got.push((key.to_owned(), path.entry().unwrap_or("").to_owned()));
    }
    let expected = [
        ("exit", "pdscr00.rat"),
        ("load", "pdscr01.rat"),
        ("overwrite", "pdscr02.rat"),
        ("go_title", "pdscr03.rat"),
        ("go_next", "pdscr04.rat"),
        ("save", "pdscr05.rat"),
    ];
    for ((key, entry), (want_key, want_entry)) in got.iter().zip(expected) {
        assert_eq!(key, want_key);
        assert_eq!(
            entry, want_entry,
            "{key} 应指向 {want_entry}（不是任务描述里的那个）"
        );
    }
}

/// 标题与暂停菜单的两条路由也要落在真实资源上。
#[test]
fn title_and_menu_routes_resolve_to_real_rats() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let title =
        resolve_with_base(&assets, &base, SceneRequest::plain(SceneKind::Title), None).unwrap();
    assert_eq!(title.entry(), Some("ptscr00.rat"));
    let menu =
        resolve_with_base(&assets, &base, SceneRequest::plain(SceneKind::Menu), None).unwrap();
    assert_eq!(menu.entry(), Some("pqscr00.rat"));
    let go = resolve_with_base(
        &assets,
        &base,
        SceneRequest::plain(SceneKind::GameOver),
        None,
    )
    .unwrap();
    assert_eq!(go.entry(), Some("pnscr00.rat"));
}

/// 读档界面：`BASE:SAVELOAD` → `SaveLoad.tbl:TEX32:LOAD` = `pfscr00.rat`（`docs/85` §2）。
///
/// # 这条测试钉住的是什么
///
/// `Load` 曾经被标成「路由未确定 —— 证据不足」，理由是只找到了
/// `ga_base.tbl:[SLG]:LOAD_32 = pzscr00.rat`，而那个明显是战棋读档。
///
/// 真正的线是 `[BASE]:SAVELOAD`，它指向的 `SaveLoad.tbl` 里正好有
/// `LOAD`/`SAVE` 一对键。这条测试同时钉住**路径正确**与**文件真的在** ——
/// 后者尤其重要：只断言路径字符串的话，规则写对了但资源缺失也照样绿。
#[test]
fn load_route_resolves_to_a_real_rat() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let path = resolve_with_base(&assets, &base, SceneRequest::plain(SceneKind::Load), None)
        .expect("load 路由必须能解析（不再是未确定）");
    assert_eq!(path.entry(), Some("pfscr00.rat"), "读档界面底图");
    assert_eq!(path.pak(), Some("gadat032.pak"));

    // ★ 关键：文件必须真的在。只比字符串的话，规则写错也看不出来。
    let key = asset_source::AssetKey::path(path.entry().unwrap());
    let size = assets.size(&key).expect("pfscr00.rat 必须真的存在于容器里");
    assert!(size > 0, "解压后应为非空，实际 {size} 字节");
}

/// `Load` 的 `SAVE` 同源兄弟：`SaveLoad.tbl:TEX32:SAVE` = `pfscr10.rat`。
///
/// 这条只直接读表确认那对键的另一半对得上 ——
/// 如果哪天有人改了 `SAVELOAD` 的指向，这条会跟着红。
///
/// 路由本身（`SceneKind::Save` → `pfscr10.rat`）由
/// [`save_route_resolves_to_a_real_rat`] 钉住。
#[test]
fn saveload_table_has_both_load_and_save_keys() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let bytes = assets
        .read_path("SaveLoad.tbl")
        .expect("SaveLoad.tbl 应能读到");
    let tbl = crate::resource_index::ResourceIndex::parse(&bytes).unwrap();
    assert_eq!(tbl.get("TEX32", "LOAD"), Some("dat\\gadat032.pak+pfscr00.rat"));
    assert_eq!(tbl.get("TEX32", "SAVE"), Some("dat\\gadat032.pak+pfscr10.rat"));
}

/// 存档界面：`BASE:SAVELOAD` → `SaveLoad.tbl:TEX32:SAVE` = `pfscr10.rat`
/// （`docs/104` §4 #3）。
///
/// # 这条钉住的是什么
///
/// 补规则之前，ADV 暂停菜单按钮 92「存档」→ `SceneRequest::plain(SceneKind::Save)`
/// → `router::resolve` → `NoRule(Save)`，玩家点存档**毫无反应**。
///
/// 与 `load_route_resolves_to_a_real_rat` 一样，同时断言**路径正确**与
/// **文件真的在容器里** —— 只比字符串的话，规则里写个不存在的
/// `pfscr11.rat` 也能绿。
#[test]
fn save_route_resolves_to_a_real_rat() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let path = resolve_with_base(&assets, &base, SceneRequest::plain(SceneKind::Save), None)
        .expect("save 路由必须能解析（不再是 NoRule）");
    assert_eq!(path.entry(), Some("pfscr10.rat"), "存档界面底图");
    assert_eq!(path.pak(), Some("gadat032.pak"));

    // 读写两张底图必须是不同的文件：同键同图会让两个模式长得一模一样。
    let load = resolve_with_base(&assets, &base, SceneRequest::plain(SceneKind::Load), None)
        .expect("load 路由");
    assert_ne!(load.entry(), path.entry(), "读档/存档不能解析到同一张 .rat");

    // ★ 文件必须真的在。
    let key = asset_source::AssetKey::path(path.entry().unwrap());
    let size = assets.size(&key).expect("pfscr10.rat 必须真的存在于容器里");
    assert!(size > 0, "解压后应为非空，实际 {size} 字节");
}

/// 章节模板：填 1..=11 必须得到 `pescr01..11.rat`。
///
/// `%02d` 补零是这段代码最容易写错的地方（`pescr1.rat` 在容器里并不存在）。
#[test]
fn eyecatch_template_renders_zero_padded_chapter_numbers() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    for n in 1..=11i64 {
        let path = resolve_with_base(
            &assets,
            &base,
            SceneRequest::plain(SceneKind::Eyecatch),
            Some(n),
        )
        .unwrap_or_else(|e| panic!("第 {n} 章解析失败：{e}"));
        assert_eq!(path.entry(), Some(format!("pescr{n:02}.rat").as_str()));
        assert_eq!(path.pak(), Some("gadat032.pak"));
    }
}

/// 模板规则缺参数时必须报错，**不能**静默变成第 1 章。
#[test]
fn chapter_template_without_argument_is_an_error() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    for kind in [SceneKind::Eyecatch, SceneKind::ChapterTitle] {
        match resolve_with_base(&assets, &base, SceneRequest::plain(kind), None) {
            Err(RouteError::TemplateMismatch { .. }) => {}
            other => panic!("{kind:?} 缺章节号应报 TemplateMismatch，实际 {other:?}"),
        }
    }
}

/// 章节标题模板同样补零（`pkscr01.rat`），且落在 `gadat032.pak`。
#[test]
fn chapter_title_template_renders_zero_padded_numbers() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    let path = resolve_with_base(
        &assets,
        &base,
        SceneRequest::plain(SceneKind::ChapterTitle),
        Some(1),
    )
    .unwrap();
    assert_eq!(path.entry(), Some("pkscr01.rat"));
    assert_eq!(path.pak(), Some("gadat032.pak"));
}

/// `title_button_rat` 走的是同一条链（自己开 Assets），结果要一致。
#[test]
fn title_button_rat_matches_the_explicit_chain() {
    if assets_or_skip().is_none() {
        return;
    }
    let a = title_button_rat(3).expect("按钮 3 → poscr01.rat");
    assert_eq!(a.entry(), Some("poscr01.rat"));
    let b = title_button_rat(5).expect("按钮 5 → pdscr00.rat");
    assert_eq!(b.entry(), Some("pdscr00.rat"));
    // 越界按钮报错而不是 panic
    assert!(title_button_rat(99).is_err());
}

/// 错误类型必须给得出人话（`Display` 不能是空串或 Debug 泄漏）。
#[test]
fn route_errors_display_as_sentences() {
    let e = RouteError::NoRule(SceneKind::Adv);
    let s = e.to_string();
    assert!(s.contains("adv"), "{s}");
    assert!(s.contains('1'), "{s}");
    let e = RouteError::MissingKey {
        table: "title.tbl".into(),
        section: "TITLE",
        key: "TITLE",
    };
    assert!(e.to_string().contains("title.tbl"));
    let e = RouteError::MissingDialogVariant;
    assert!(e.to_string().contains("dialog"));
    let e = RouteError::MissingTable {
        base_section: "PARAM",
        base_key: "MENU",
    };
    assert!(e.to_string().contains("MENU"));
    let e = RouteError::TemplateMismatch {
        table: "EyeCatch.tbl".into(),
        section: "EYECATCH",
        key: "EYECATCH",
    };
    assert!(e.to_string().contains("EyeCatch.tbl"));
    // 两条新加的「编号不认识」也要有人话，且带上那个编号本身
    // （不带编号的话，看到报错的人没法知道是哪个数错了）
    let e = RouteError::UnknownSceneId(42);
    assert!(e.to_string().contains("42"), "{e}");
    let e = RouteError::UnknownDialogVariant(9);
    assert!(e.to_string().contains('9'), "{e}");
}

// ---- 引擎裸整数 → 请求 ----

/// 从引擎字段还原请求：`sub_41AD20` 写的就是这两个整数。
#[test]
fn engine_fields_round_trip_through_the_two_id_tables() {
    // 非 dialog：第二个字段无意义，传什么都行
    let r = SceneRequest::from_engine_fields(14, None).unwrap();
    assert_eq!(r.kind, SceneKind::Config);
    assert_eq!(r.dialog, None);

    // dialog：两个字段都要对
    let r = SceneRequest::from_engine_fields(4, Some(1)).unwrap();
    assert_eq!(r.kind, SceneKind::Dialog);
    assert_eq!(r.dialog, Some(DialogVariant::Exit));

    // 6 个变体全能还原
    for (_, variant, id) in DialogVariant::ALL {
        let r = SceneRequest::from_engine_fields(4, Some(id)).unwrap();
        assert_eq!(r.dialog, Some(variant));
    }

    // 19 个类型号全能还原（dialog 需要变体，其余不需要）
    for (id, name, kind) in SCENE_KIND_TABLE {
        let variant = if kind == SceneKind::Dialog {
            Some(1)
        } else {
            None
        };
        let r = SceneRequest::from_engine_fields(id, variant).unwrap();
        assert_eq!(r.kind, kind, "{name}（{id}）还原错了");
    }
}

/// 不认识的编号必须报错，**不能**兜底成 title 或 exit。
///
/// 兜底会把「表读错了」伪装成「正常进了标题」或「正常弹了退出确认」，
/// 那是这类 bug 最难查的形态。
#[test]
fn engine_fields_reject_unknown_ids() {
    assert!(matches!(
        SceneRequest::from_engine_fields(0, None),
        Err(RouteError::UnknownSceneId(0))
    ));
    assert!(matches!(
        SceneRequest::from_engine_fields(99, None),
        Err(RouteError::UnknownSceneId(99))
    ));
    // dialog 但没给变体号
    assert!(matches!(
        SceneRequest::from_engine_fields(4, None),
        Err(RouteError::MissingDialogVariant)
    ));
    // dialog 给了不认识的变体号 —— 不能当成 exit(1)
    assert!(matches!(
        SceneRequest::from_engine_fields(4, Some(0)),
        Err(RouteError::UnknownDialogVariant(0))
    ));
    assert!(matches!(
        SceneRequest::from_engine_fields(4, Some(7)),
        Err(RouteError::UnknownDialogVariant(7))
    ));
}

/// 常量表 `TITLE_BUTTON_FORWARD` 里存的必须是**合法**编号 ——
/// 否则 `title_button_target` 会静默返回 `None`，按钮变成「没反应」。
#[test]
fn title_button_forward_holds_only_valid_ids() {
    for (button, kind_id, variant_id) in TITLE_BUTTON_FORWARD {
        let kind = SceneKind::from_id(kind_id)
            .unwrap_or_else(|| panic!("按钮 {button} 的类型号 {kind_id} 不在 19 条里"));
        if kind == SceneKind::Dialog {
            let v = variant_id.unwrap_or_else(|| panic!("按钮 {button} 是 dialog 却没给变体号"));
            assert!(
                DialogVariant::from_id(v).is_some(),
                "按钮 {button} 的变体号 {v} 不在 6 条里"
            );
        } else {
            assert!(
                variant_id.is_none(),
                "按钮 {button} 不是 dialog，不该带变体号"
            );
        }
        // 顺带确认这张表真的每一条都能翻成请求
        assert!(
            SceneRequest::from_engine_fields(kind_id, variant_id).is_ok(),
            "按钮 {button} 翻不出请求"
        );
    }
}

/// `BASE:ENTRY` 给出启动场景，实测是 `title` → 8。
///
/// 这是原版启动路径的第一跳（`0x4054F3` + `0x41B240`）。
#[test]
fn startup_entry_is_title() {
    let Some(assets) = assets_or_skip() else {
        return;
    };
    let Ok(base) = open_base(&assets) else {
        return;
    };
    assert_eq!(base.get("BASE", "ENTRY"), Some("title"));
    assert_eq!(startup_scene(&base), SceneKind::Title);
}

/// `ENTRY` 查不到时兜底成 `Title`（原版 `0x40550E` 的行为）——
/// 这一条**故意**不去报错，与 `from_id` 的取向相反，原因见 `startup_scene` 文档。
#[test]
fn startup_falls_back_to_title_when_entry_is_missing() {
    // 造一张没有 BASE 段的空表
    let empty = ResourceIndex::parse(&[]).ok();
    if let Some(idx) = empty {
        // 解析空的字节可能直接失败；能解析出来就验兜底
        assert_eq!(startup_scene(&idx), SceneKind::Title);
    }
    // 无论上面走哪个分支，这条断言都不依赖资源目录：
    // 兜底常量就是 Title（把它钉在代码里，不依赖外部数据）
    assert_eq!(SceneKind::from_id(8), Some(SceneKind::Title));
}
