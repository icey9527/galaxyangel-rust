//! 真实数据回归：直接从 `D:\ga\Dat` 取 RAT 与贴图载荷（**只读**，不落任何解包文件）。
//!
//! 目录不存在时整组测试跳过（无数据机器上 `cargo test --offline` 仍然全绿），
//! 风格与 `fmt-rat` / `fmt-image` 的 `tests/real_data.rs` 一致。
//!
//! 这里的锚点是 `crates/fmt-rat/tests/real_data.rs` 的
//! `ptscr00_menu_is_fully_visible_at_tick_59`：那一组 alpha 时序是**已验收过的期望值**，
//! 本层必须一条不差地复现它 —— 若本层自己算一遍采样却得出别的数，
//! 说明「合成层」和「格式层」对同一条数据有两种理解，那是必须先修掉的分歧。

use std::path::PathBuf;

use fmt_hub::{data_dir, HubArchive};
use rt_rat_scene::{
    collect_textures, plan_frame, plan_frame_with_prm, plan_quads, PrmTable, Rect, SolidFill,
    TextureTable,
};

/// `.rat` 只出现在这两个容器里（`docs/28` §2）；本测试只读 32 位版。
const RAT_PAK: u32 = 32;

/// 真实资源目录；不存在就跳过。
fn dat_dir() -> Option<PathBuf> {
    let dir = data_dir();
    if dir.join("gadat032.pak").is_file() {
        Some(dir)
    } else {
        None
    }
}

/// 按文件名从容器里取一条载荷（容器 hash 是小写文件名的 `filehash`）。
fn load(arch: &HubArchive, name: &str) -> Option<Vec<u8>> {
    let h = nametable::filehash(&name.to_ascii_lowercase());
    let e = arch.find_by_hash(h)?;
    arch.read_all(e).ok()
}

/// 取一张 RAT 并解析。
fn rat(arch: &HubArchive, name: &str) -> Option<fmt_rat::Rat> {
    fmt_rat::Rat::parse(&load(arch, name)?).ok()
}

/// 按 `collect_textures` 的名字逐个查真实贴图头，填出 `TextureTable`（宽高 + priority）。
///
/// 查不到名字的（`.prm` / `.tan` 特效参数）**故意不插入**：
/// 它们本来就不是贴图，硬塞一个 (0,0) 会掩盖「调用方该跳过它」这件事。
///
/// `docs/152`：这里用 `insert_with_priority` 把贴图头 `+0x08` 一并登记 ——
/// 那正是原版 `CGTexObj::Load` 写进子对象 `CGObj+0x0C` 的排序主键。
/// 只登记尺寸（旧的 `insert`）时 priority 视为未提供（0），`plan_frame*` 会退回对象数组序。
fn build_table(arch: &HubArchive, rat: &fmt_rat::Rat) -> TextureTable {
    let mut table = TextureTable::new();
    for name in collect_textures(rat) {
        let Some(payload) = load(arch, &name) else {
            continue;
        };
        let Ok(hdr) = fmt_image::Header::parse(&payload) else {
            continue; // .prm / .tan 不是贴图
        };
        table.insert_with_priority(&name, hdr.width, hdr.height, hdr.priority);
    }
    table
}

/// 只登记尺寸、**不登记 priority** 的旧填法（验证「未提供 priority ⇒ 数组序」的兼容路径）。
fn build_table_without_priority(arch: &HubArchive, rat: &fmt_rat::Rat) -> TextureTable {
    let mut table = TextureTable::new();
    for name in collect_textures(rat) {
        let Some(payload) = load(arch, &name) else {
            continue;
        };
        let Ok(hdr) = fmt_image::Header::parse(&payload) else {
            continue;
        };
        table.insert(&name, hdr.width, hdr.height);
    }
    table
}

/// 按 `collect_textures` 的名字逐个查真实 `.prm`，填出 [`PrmTable`]。
///
/// 非 `.prm` 的名字**故意不问**：`.prm` 表只回答「这一条是实色图元、几何多大、
/// 加不加法混合」，把 `.t32` 也塞进来只会让「谁该画成实色」变模糊。
fn build_prm_table(arch: &HubArchive, rat: &fmt_rat::Rat) -> PrmTable {
    let mut prms = PrmTable::new();
    for name in collect_textures(rat) {
        if !name.to_ascii_lowercase().ends_with(".prm") {
            continue;
        }
        let Some(payload) = load(arch, &name) else {
            continue;
        };
        let Ok(prm) = fmt_prm::parse(&payload) else {
            continue;
        };
        prms.insert(&name, &prm);
    }
    prms
}

// ---------------------------------------------------------------- 1. 标题菜单：alpha 时序

/// **本任务最重要的一条**：合成层必须复现 `fmt-rat` 已验收的按钮淡入时序。
///
/// 期望值逐字取自 `crates/fmt-rat/tests/real_data.rs`
/// `ptscr00_menu_is_fully_visible_at_tick_59`：
///
/// ```text
/// t=0  → [0, 0, 0, 0, 0]
/// t=25 → [0, 0, 0, 0, 0]
/// t=40 → [0, 0, 0, 0, 0]
/// t=50 → [232, 185, 139, 93, 46]
/// t=51 → [255, 209, 162, 116, 70]
/// t=56 → [255, 255, 255, 232, 185]
/// t=58 → [255, 255, 255, 255, 232]
/// t=59 → [255, 255, 255, 255, 255]
/// t=65 → [162, 255, 255, 255, 255]
/// ```
#[test]
fn ptscr00_button_alpha_timeline_matches_fmt_rat() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").expect("ptscr00.rat 必须在 gadat032 里");
    let table = build_table(&arch, &rat);

    // 按钮在对象表里的下标（buttonID != -1），顺序必须与 fmt-rat 一致
    let buttons: Vec<usize> = rat
        .objects()
        .iter()
        .enumerate()
        .filter(|(_, o)| o.button_id != -1)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(buttons, [3, 4, 5, 6, 7], "5 个按钮是 obj3..obj7");

    // 从**合成层的输出**里读 alpha：不直接调 rat.sample，
    // 这样才能证明「合成层确实把 key.diffuse 的正确字节搬到了 SceneQuad.alpha」
    let alpha_at = |t: u32| -> Vec<u8> {
        let plan = plan_frame(&rat, t, &table);
        buttons
            .iter()
            .map(|&obj| {
                let q = plan
                    .quads
                    .iter()
                    .find(|q| q.source_object == obj)
                    .unwrap_or_else(|| panic!("t={t} 时 obj{obj} 没有 quad"));
                q.alpha
            })
            .collect()
    };

    assert_eq!(alpha_at(0), vec![0, 0, 0, 0, 0], "t=0 五个按钮全不可见");
    assert_eq!(alpha_at(25), vec![0, 0, 0, 0, 0], "t=25 仍全不可见");
    assert_eq!(alpha_at(40), vec![0, 0, 0, 0, 0], "t=40 是 btn1 的淡入起点");
    assert_eq!(
        alpha_at(50),
        vec![232, 185, 139, 93, 46],
        "t=50 五个都在各自插值段里 —— 错峰淡入"
    );
    assert_eq!(alpha_at(51), vec![255, 209, 162, 116, 70], "btn1 到顶");
    assert_eq!(alpha_at(56), vec![255, 255, 255, 232, 185], "前三个到顶");
    assert_eq!(alpha_at(58), vec![255, 255, 255, 255, 232], "第四个到顶");
    assert_eq!(alpha_at(59), vec![255; 5], "t=59 五个按钮全部不透明");
    assert_eq!(
        alpha_at(65),
        vec![162, 255, 255, 255, 255],
        "t=65 btn1 已在 61→72 之间淡出，其余仍满"
    );
}

// ---------------------------------------------------------------- 2. 标题菜单：几何

/// 底图满屏、按钮水平居中的几何关系 —— 与 `docs/28` §5.2 的几何证明一致。
///
/// 这一条同时把「`pt` 是左上角」和「`dest.w = 贴图宽 × stretch%`」一起钉住：
/// 若 `pt` 被当成中心点用，`x + w/2 == 320` 立刻不成立。
#[test]
fn ptscr00_geometry_is_top_left_anchored_and_horizontally_centred() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);

    // 满屏那一帧（按钮都出来了，便于同时验底图与按钮）
    let plan = plan_frame(&rat, 59, &table);

    // 底图 ptbase.tbm：640×480、左上角 (0,0)、满 alpha
    let base = plan
        .quads
        .iter()
        .find(|q| q.source_object == 0)
        .expect("obj0 的 quad");
    assert_eq!(base.dest, Rect::new(0, 0, 640, 480), "底图必须正好铺满");
    assert_eq!(base.alpha, 255);
    assert!(base.visible);

    // 五个按钮：pt_x = 229，182 宽 → 中心 320
    for &obj in &[3usize, 4, 5, 6, 7] {
        let q = plan.quads.iter().find(|q| q.source_object == obj).unwrap();
        assert_eq!(q.dest.x, 229, "按钮 pt_x");
        assert_eq!(q.dest.w, 182, "按钮宽（stretch=100）");
        assert_eq!(q.dest.h, 30, "按钮高（stretch=100）");
        assert_eq!(
            q.dest.x + q.dest.w as i32 / 2,
            320,
            "水平居中 —— 若把 pt 当中心，这里会是 229"
        );
        // y 每行 38 像素
        let expected_y = 255 + 38 * (obj as i32 - 3);
        assert_eq!(q.dest.y, expected_y, "obj{obj} 的 pt_y");
    }
}

/// 装饰条 `pteff03.t32` 是 **600×132 但 center=(320,240)** —— 全项目最经典的
/// 「center 不是 w/2」样本。本层必须完全无视 center。
#[test]
fn ptscr00_decoration_uses_texture_size_not_center() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);

    let eff = &rat.objects()[1];
    assert_eq!(eff.name, "pteff03.t32");
    assert_eq!(
        (eff.center_x, eff.center_y),
        (320, 240),
        "手写的旋转中心，不是 (300, 66)"
    );

    // `Iks2DGrp.c:19516` + `sub_6208EF80`: `SetScale` 以 `(center_x, center_y)` 为缩放中心，
    // 所以首帧 stretch=(108,108) 时 x = 17 + 320*(100-108)/100 = -8, y = 88 + 240*(100-108)/100 = 69。
    let plan = plan_frame(&rat, 0, &table);
    let q = plan.quads.iter().find(|q| q.source_object == 1).unwrap();
    assert_eq!(q.dest.x, -8, "pt_x + center_x * (100 - 108) / 100");
    assert_eq!(q.dest.y, 69, "pt_y + center_y * (100 - 108) / 100");
    assert_eq!(q.dest.w, 648, "600 × 108% = 648");
    assert_eq!(q.dest.h, 142, "132 × 108% = 142.56 → 142");
    // 仍不是按 center 居中摆放（320 - 324 = -4），而是按 D3DXMatrixTransformation 缩放中心偏移
    assert_ne!(q.dest.x, 320 - q.dest.w as i32 / 2, "不是按 center 居中的");
    // t=25 起 stretch 回到 100%，尺寸就是贴图原尺寸
    let plan25 = plan_frame(&rat, 25, &table);
    let q25 = plan25.quads.iter().find(|q| q.source_object == 1).unwrap();
    assert_eq!((q25.dest.w, q25.dest.h), (600, 132), "100% 回到原尺寸");
}

/// `ptscr00` 引用的 9 个对象里，两个 `.prm` 不是贴图 —— 它们必须**留在 quad 列表里
/// 但不可见**，而不是被静默丢掉。
#[test]
fn ptscr00_prm_objects_stay_listed_but_invisible() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);

    // 不传 `.prm` 表（`plan_frame`）：两个 `.prm` 只是不可见占位。没有 `.prm`
    // 表就不知道它们的 aux priority ⇒ 按 0 ⇒ 它们排在最前，但 `visible == false` 不提交。
    let plan = plan_frame(&rat, 59, &table);
    assert_eq!(plan.textures.len(), 9, "9 个对象 9 个不同贴图名");
    assert_eq!(plan.quads.len(), 9, "不能因为画不出来就少一条");
    assert_eq!(
        plan.quads[..2].iter().map(|q| q.source_object).collect::<Vec<_>>(),
        vec![2, 8],
        "没有 .prm 表 ⇒ aux 无从得知（按 0）⇒ 两个不可见占位排在最前；不影响画面"
    );

    for (i, obj) in rat.objects().iter().enumerate() {
        if obj.extension().as_deref() != Some("prm") {
            continue;
        }
        let q = plan.quads.iter().find(|q| q.source_object == i).unwrap();
        assert!(!q.visible, "{} 是特效参数，画不出来", obj.name);
        assert!(q.dest.is_empty(), "拿不到尺寸 → 面积 0");
        // 位置仍是关键帧给的，不是被清零 —— 调试时能看出它本该在哪儿
        let key = rat.sample(i, 59).unwrap();
        assert_eq!((q.dest.x, q.dest.y), (key.pt_x, key.pt_y));
    }

    // 那张表里那两个 .prm 确实没有尺寸（不是被误当成 0×0 的图）
    assert_eq!(table.unknown_size_count(), 0, "未知尺寸的根本没被插进表");
    assert_eq!(table.len(), 7, "9 个名字里 7 个是贴图");
}

// ---------------------------------------------------------------- 3. 顺序

/// 绘制顺序 = 子对象**资源头 priority** 升序（`docs/152`），不是对象数组序。
///
/// 旧版本叫 `ptscr00_quads_come_out_in_object_array_order`，断言 `0..9` 的数组序；
/// 那样会把 `pteff01.prm`(aux 0x8200) / `pteff02.prm`(0x8201) 排在 0x8110 的五个按钮
/// **之前**画 —— 两个字幕/白光层的 priority 高于按钮，原版会盖在按钮上。
/// 现按 `(资源头 priority, source_object)` 改写期望（不删断言）。
#[test]
fn ptscr00_quads_follow_resource_header_priority() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);
    let prms = build_prm_table(&arch, &rat);

    // 必须带 `.prm` 表：两个 `.prm` 的 priority 来自它们自己的文件头（aux），
    // 不传表时它们只是「尺寸未知的不可见占位」，priority 也无从得知（按 0）。
    let plan = plan_frame_with_prm(&rat, 59, &table, &prms);
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    // 实测头：ptbase 0x8000 / pteff03 0x8108 / ptbtn00..04 0x8110（同值 tie 按数组序）
    // / pteff01.prm aux 0x8200 / pteff02.prm aux 0x8201。
    assert_eq!(
        order,
        vec![0, 1, 3, 4, 5, 6, 7, 2, 8],
        "按资源头 priority 升序；同值 tie 保持对象数组序"
    );
    assert_eq!(
        plan.textures,
        collect_textures(&rat),
        "名字表/quad.texture 下标仍是 collect_textures 的数组序（只重排 quads）"
    );

    // 装饰条（obj1，0x8108）在底图（obj0，0x8000）之后 → 仍会盖在底图上。
    assert_eq!(rat.objects()[0].name, "ptbase.tbm", "先画底图");
    assert_eq!(rat.objects()[1].name, "pteff03.t32", "后画装饰条（priority 更高）");
    assert_eq!(table.priority_of("ptbase.tbm"), Some(0x8000));
    assert_eq!(table.priority_of("pteff03.t32"), Some(0x8108));
    assert_eq!(table.priority_of("ptbtn00.t32"), Some(0x8110));
    assert_eq!(prms.priority_of("pteff01.prm"), Some(0x8200));
    assert_eq!(prms.priority_of("pteff02.prm"), Some(0x8201));
}

/// 兼容路径：表里没登记任何 priority（旧 `insert` 填法）⇒ 全部按 0 ⇒ 对象数组序。
///
/// 这条钉住「未知 priority 不改变旧调用方行为」：`plan_frame` 不因为表里没有
/// priority 就把对象打乱，而是严格保持 `0..n` 的数组序（`docs/152`）。
#[test]
fn ptscr00_table_without_priorities_still_falls_back_to_object_array_order() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table_without_priority(&arch, &rat);
    assert_eq!(table.priority_of("ptbase.tbm"), None, "旧填法不登记 priority");
    let plan = plan_frame(&rat, 59, &table);
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    assert_eq!(order, (0..9).collect::<Vec<_>>(), "未登记 priority ⇒ 按 0 ⇒ 数组序");
}

// ---------------------------------------------------------------- 4. 缩放压扁

/// `pqscr00` 的按钮展开/收缩动画：`stretchY = 0` 必须算出**面积 0**
/// 而不是被 `max(1, ..)` 兜成 1 像素。
#[test]
fn pqscr00_flattening_produces_zero_height_quads() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "pqscr00.rat").unwrap();
    let table = build_table(&arch, &rat);

    // t=0：pqbase.t32 的 stretch=(150, 0)
    let plan0 = plan_frame(&rat, 0, &table);
    let base = plan0.quads.iter().find(|q| q.source_object == 1).unwrap();
    assert_eq!(base.dest.h, 0, "stretchY=0 → 高 0（不是 1）");
    assert!(!base.visible, "面积 0 就不该提交顶点");
    // 但 stretchX=150 是有效的：宽照算
    let (qw, _) = table.size_of("pqbase.t32").expect("pqbase.t32 有尺寸");
    assert_eq!(base.dest.w, qw * 150 / 100, "宽仍是 150%");

    // t=10：stretch=(100,100) 完全展开 → 回到贴图原尺寸
    let (qw, qh) = table.size_of("pqbase.t32").expect("pqbase.t32 有尺寸");
    let plan10 = plan_frame(&rat, 10, &table);
    let base10 = plan10.quads.iter().find(|q| q.source_object == 1).unwrap();
    assert_eq!((base10.dest.w, base10.dest.h), (qw, qh), "100% 回到原尺寸");
    assert!(base10.visible);
    assert_eq!(base10.alpha, 255);
}

// ---------------------------------------------------------------- 5. lMaster

/// `pkscr01` 的 10 个对象只有 4 个真实贴图：副本靠 `lMaster` 复用真身的像素。
#[test]
fn pkscr01_master_copies_collapse_to_four_textures() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "pkscr01.rat").unwrap();

    let names = collect_textures(&rat);
    assert_eq!(
        names,
        ["pkbase00.tbm", "pkeff00.prm", "pkchap01.tbm", "pkttl01.tbm"],
        "4 个 pkchap01 副本 + 4 个 pkttl01 副本必须合并"
    );
    assert_eq!(rat.num_objects(), 10, "对象还是 10 个");

    let table = build_table(&arch, &rat);
    let plan = plan_frame(&rat, 25, &table);
    assert_eq!(plan.quads.len(), 10, "每个对象一条 quad");
    assert_eq!(plan.textures, names, "贴图表与 collect_textures 一致");

    // 4 个 pkchap01 副本指向同一个贴图下标
    let chap_slot = plan
        .textures
        .iter()
        .position(|n| n == "pkchap01.tbm")
        .unwrap();
    let chap_quads: Vec<&rt_rat_scene::SceneQuad> = plan
        .quads
        .iter()
        .filter(|q| q.texture == chap_slot)
        .collect();
    assert_eq!(chap_quads.len(), 4, "真身 + 3 副本共用一张纹理");
    // 但各有各的位置（关键帧不共享）
    let xs: Vec<i32> = chap_quads.iter().map(|q| q.dest.x).collect();
    assert_eq!(xs.len(), 4);
}

// ---------------------------------------------------------------- 6. 等价性：plan_quads vs plan_frame

/// `plan_frame` = 「先收集名字、查表算几何（`plan_quads`），再按表里登记的
/// priority 稳定排序」（`docs/152`）。几何必须逐字段一致，差别只在次序。
#[test]
fn plan_frame_and_plan_quads_agree_on_real_data() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);
    let prms = build_prm_table(&arch, &rat);

    for t in [0u32, 25, 50, 59, 65] {
        let via_frame = plan_frame(&rat, t, &table);
        let via_quads = plan_quads(&rat, t, |name| table.size_of(name));
        // 闭包形态没有 priority → 数组序；plan_frame 按 (头 priority, 数组下标) 重排。
        let mut expected = via_quads.clone();
        expected.sort_by_key(|q| {
            let name = &via_frame.textures[q.texture];
            let prio = if q.solid.is_some() {
                prms.priority_of(name)
            } else {
                table.priority_of(name)
            };
            (prio.unwrap_or(0), q.source_object)
        });
        assert_eq!(
            via_frame.quads, expected,
            "t={t}：同一批几何，只按 priority 稳定重排（文本/按钮可见性与字段逐项一致）"
        );
        // 去掉次序后两者是同一个多重集（不增不减、字段一致）。
        let mut a = via_frame.quads.clone();
        let mut b = via_quads.clone();
        a.sort_by_key(|q| q.source_object);
        b.sort_by_key(|q| q.source_object);
        assert_eq!(a, b, "t={t}：按 source_object 归位后逐字段相同");
    }
}

/// 贴图尺寸必须来自真实贴图头，而不是被算成 `w/2` 之类。
/// 这条把 jest 一下「`dest.w` 与 `fmt-image` 的头宽高 × stretch 完全吻合」。
#[test]
fn quad_widths_are_really_texture_widths_times_stretch() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").unwrap();
    let table = build_table(&arch, &rat);

    let plan = plan_frame(&rat, 59, &table);
    for q in &plan.quads {
        if !q.visible {
            continue; // .prm 没有尺寸
        }
        let obj = &rat.objects()[q.source_object];
        let key = rat.sample(q.source_object, 59).unwrap();
        let (tw, th) = table.size_of(&obj.name).unwrap();
        let expect = Rect::new(
            key.pt_x,
            key.pt_y,
            rt_rat_scene::scaled_side(tw, key.stretch_x),
            rt_rat_scene::scaled_side(th, key.stretch_y),
        );
        assert_eq!(q.dest, expect, "{} 的目标矩形", obj.name);
    }
}

// ---------------------------------------------------------------- 7. `.prm` 实色图元

/// **CONFIG 的黑底板**：`poeff09.prm` 是 `poscr01.rat` 的 **obj0**，aux=0xA000，
/// 而 `pobase.tbm` 头=0xA001 ⇒ 它最先画（最底层），面板画在它上面（`docs/152`）。
///
/// 这条同时钉住三件事：
/// 1. `.prm` 不再是 0 面积/不可见 —— 它产出一个 **640×480 的实色四边形**；
/// 2. 颜色来自 `.rat` 关键帧（`FF000000` = 常亮不透明黑），不是 `.prm` 的静态色；
/// 3. 次序按 `(资源头 priority, 数组下标)`：obj0（0xA000）仍最底；obj35 的退场
///    黑幕 `poeff00.prm`（aux 0xA150，全表最大）**最后画 = 在最上层**。数组序里它
///    排在 obj36..43 的 0xA120 光效之前 —— 旧注释「obj36..43 盖在退场黑幕之上」
///    是数组序时代的错误结论，按原版 priority 它们是盖在黑幕**下面**的。
#[test]
fn poscr01_config_black_backplate_is_obj0() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "poscr01.rat").expect("poscr01.rat 必须在 gadat032 里");
    let table = build_table(&arch, &rat);
    let prms = build_prm_table(&arch, &rat);

    assert_eq!(rat.objects()[0].name, "poeff09.prm", "obj0 就是那张黑底板");
    assert_eq!(prms.priority_of("poeff09.prm"), Some(0xA000), "黑底板 aux（=CGObj+0x0C）");
    assert_eq!(prms.priority_of("poeff00.prm"), Some(0xA150), "退场黑幕 aux 全表最大");
    // 两张 .prm：obj0 的常亮黑底板 + obj35 的退场全屏黑幕（t=28..52 才淡起来）
    assert_eq!(prms.len(), 2);
    assert!(prms.get("poeff09.prm").is_some());
    assert!(prms.get("poeff00.prm").is_some());

    let plan = plan_frame_with_prm(&rat, rat.rest_tick(), &table, &prms);
    let q = &plan.quads[0];
    assert_eq!(q.source_object, 0, "第一条 quad 就是 obj0");
    assert_eq!(q.dest, Rect::new(0, 0, 640, 480), "几何来自 .prm 文件的顶点");
    assert_eq!(q.argb(), 0xFF00_0000, "关键帧 diffuse = FF000000");
    assert_eq!(q.solid, Some(SolidFill { additive: false }));
    assert!(q.visible, "常亮不透明黑 → 必须画");

    // obj1 的面板（0xA001）紧跟在黑底板（0xA000）之后 → 它是画在黑底之上的
    let panel = plan
        .quads
        .iter()
        .position(|q| q.source_object == 1)
        .expect("obj1 的 quad");
    assert_eq!(panel, 1, "pobase.tbm 是黑底板之后的下一条（0xA001）");
    let panel = &plan.quads[panel];
    assert_eq!(panel.solid, None, "pobase.tbm 是普通贴图");
    assert_eq!(rat.objects()[1].name, "pobase.tbm");

    // obj35 的 poeff00.prm 是**退场黑幕**：静止段（t<=28）全透明，t=39 半黑、t=52 全黑。
    // 它的 priority 0xA150 是全表最大 → 一旦不透明就**画在最上层**盖住整个 CONFIG
    // 画面，正是「离开界面」的全屏黑幕想要的（数组序会把它排在 obj36..43 光效之前）。
    let fade = |t: u32| {
        plan_frame_with_prm(&rat, t, &table, &prms)
            .quads
            .iter()
            .find(|q| q.source_object == 35)
            .copied()
            .expect("obj35 的 quad")
    };
    assert_eq!(fade(rat.rest_tick()).argb(), 0x0000_0000, "静止段全透明");
    assert!(!fade(rat.rest_tick()).visible);
    assert_eq!(fade(39).argb(), 0xB200_0000, "t=39 淡到 70% 黑");
    assert_eq!(fade(52).argb(), 0xFF00_0000, "t=52 全黑 → 可以切场");
    assert!(fade(52).visible);
    // 顺序：0xA000 黑底板(obj0) → 0xA001 面板(obj1) → 0xA110 按钮(obj2..=34)
    // → 0xA120 光效/装饰(obj36..=43) → 0xA150 退场黑幕(obj35 poeff00.prm，全表最大)。
    let expected: Vec<usize> = [0usize, 1]
        .into_iter()
        .chain(2..=34)
        .chain(36..=43)
        .chain([35])
        .collect();
    let order: Vec<usize> = plan.quads.iter().map(|q| q.source_object).collect();
    assert_eq!(order, expected, "按 (资源头 priority, 数组下标) 升序");
    assert_eq!(
        order.last().copied(),
        Some(35),
        "退场黑幕（obj35 poeff00.prm，aux 0xA150）最后画 → 在最上层"
    );
}

/// **TITLE 的加法白光**：`pteff01.prm` 带 `state & 0x2`（`DESTBLEND = ONE`），
/// 且这个 t 的颜色是 `FFFFFFFF`。加法位必须一路传到四边形上。
#[test]
fn ptscr00_pteff01_is_an_additive_white_flash() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "ptscr00.rat").expect("ptscr00.rat 必须在 gadat032 里");
    let table = build_table(&arch, &rat);
    let prms = build_prm_table(&arch, &rat);

    let idx = rat
        .object_index("pteff01.prm")
        .expect("ptscr00 引用了 pteff01.prm");
    let plan = plan_frame_with_prm(&rat, 0, &table, &prms);
    let q = plan
        .quads
        .iter()
        .find(|q| q.source_object == idx)
        .expect("pteff01.prm 的 quad");
    assert_eq!(q.dest, Rect::new(0, 0, 640, 480));
    assert_eq!(q.argb(), 0xFFFF_FFFF, "t=0 的关键帧是 FFFFFFFF");
    assert_eq!(
        q.solid,
        Some(SolidFill { additive: true }),
        "state & 0x2 → 加法混合（漏掉它会把这张白光画成黑块）"
    );
    assert!(q.visible);

    // 不传 .prm 表时**退回旧行为**（不可见占位）—— 这是「既有调用点不用改」的证据
    let legacy = plan_frame(&rat, 0, &table);
    let lq = legacy
        .quads
        .iter()
        .find(|q| q.source_object == idx)
        .unwrap();
    assert_eq!(lq.solid, None);
    assert!(!lq.visible);
    assert!(lq.dest.is_empty());
}

/// **MENU 的压暗遮罩**：`0x00 → 0x7F → 0x1F → 0x00` 全部来自 `.rat` 关键帧。
///
/// `docs/95` §1.3 已实证：入场 `0..11` 帧里 `pqeff00.prm` 的 `diffuse` 由
/// `0x00000000` 渐黑至 `0x7F000000`，退场再淡回 0。这条把「渐变编码在关键帧里」
/// 钉在**合成层的输出**上（而不是直接读 `fmt-rat` 的采样），
/// 顺手挡住「以为 `SetEffect`/`.prm` 里带 alpha」的误读。
#[test]
fn pqscr00_mask_alpha_comes_from_rat_keyframes() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();
    let rat = rat(&arch, "pqscr00.rat").expect("pqscr00.rat 必须在 gadat032 里");
    let table = build_table(&arch, &rat);
    let prms = build_prm_table(&arch, &rat);

    assert_eq!(rat.objects()[0].name, "pqeff00.prm");
    let mask = |t: u32| {
        plan_frame_with_prm(&rat, t, &table, &prms)
            .quads
            .iter()
            .find(|q| q.source_object == 0)
            .copied()
            .expect("obj0 的遮罩 quad")
    };

    assert_eq!(mask(0).argb(), 0x0000_0000, "t=0 全透明黑");
    assert!(!mask(0).visible, "alpha == 0 不画");
    assert_eq!(mask(6).argb(), 0x7F00_0000, "t=6 淡到 50% 黑");
    assert!(mask(6).visible);
    assert_eq!(mask(13).argb(), 0x7F00_0000, "t=13 保持 50%");
    assert_eq!(mask(18).argb(), 0x1F00_0000, "t=18 已开始淡出");
    assert_eq!(mask(22).argb(), 0x0000_0000, "t=22 完全淡出");
    assert!(!mask(22).visible);

    // 全程几何不变：遮罩不缩放、不移动（`state`/alpha 与几何是正交的两件事）
    for t in [0u32, 6, 13, 18, 22] {
        assert_eq!(mask(t).dest, Rect::new(0, 0, 640, 480), "t={t}");
        assert_eq!(mask(t).solid, Some(SolidFill { additive: false }));
    }
}

/// 真实数据里「每一个 `.prm` 对象都产出一条实色四边形，且没有别的对象被误判成实色」。
///
/// 这是「不再整个丢掉 `.prm`」在全量样本上的判据：少一条就意味着某个界面的
/// 遮罩/底板凭空消失，多一条则意味着某张普通贴图被画成了纯色块。
#[test]
fn every_prm_object_yields_a_solid_quad_and_nothing_else_does() {
    let Some(dir) = dat_dir() else { return };
    let arch = HubArchive::open(&dir, RAT_PAK).unwrap();

    for name in [
        "ptscr00.rat",  // TITLE：底色 + 加法白光
        "pqscr00.rat",  // MENU：压暗遮罩
        "poscr01.rat",  // CONFIG：黑底板
        "pkscr01.rat",  // 章节标题：pkeff00.prm
        "pxscr00.rat",  // ALBUM：底栏
        "pxscr01.rat",  // ALBUM：pxeff00.prm 遮罩
    ] {
        let rat = rat(&arch, name).unwrap_or_else(|| panic!("{name} 必须能解析"));
        let table = build_table(&arch, &rat);
        let prms = build_prm_table(&arch, &rat);
        let plan = plan_frame_with_prm(&rat, rat.rest_tick(), &table, &prms);

        let prm_objects: Vec<usize> = rat
            .objects()
            .iter()
            .enumerate()
            .filter(|(_, o)| o.extension().as_deref() == Some("prm"))
            .map(|(i, _)| i)
            .collect();
        let solid_objects: Vec<usize> = plan
            .quads
            .iter()
            .filter(|q| q.solid.is_some())
            .map(|q| q.source_object)
            .collect();
        assert_eq!(
            solid_objects, prm_objects,
            "{name}：实色四边形的集合必须正好等于 .prm 对象的集合"
        );

        for q in plan.quads.iter().filter(|q| q.solid.is_some()) {
            assert_eq!(
                q.dest,
                Rect::new(0, 0, 640, 480),
                "{name} 的 {} 是全屏图元",
                rat.objects()[q.source_object].name
            );
        }
    }
}
