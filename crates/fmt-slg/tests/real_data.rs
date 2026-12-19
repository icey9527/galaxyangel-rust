//! 真实数据 golden 测试：直接读 `D:\ga\Dat`（**只读**，不落盘任何解包文件）。
//!
//! 期望值来自 `docs/171` 与 `_tmp/survey-battle-mode/` 的 dump，但测试输入只走
//! `fmt-hub` 容器读取（不读 `_tmp`）。没有真实数据的机器上整组跳过。

use std::collections::BTreeSet;

use fmt_hub::{data_dir, HubArchive};
use fmt_slg::{
    Faction, SlgTable, SlgTables, StageTable, UnitIndex, MAP_SECTIONS, RESULT_COLS, RESULT_ROWS,
};

/// 打开的只读容器集合（按需解压，不写磁盘）。
struct Dat {
    archives: Vec<HubArchive>,
}

impl Dat {
    fn open() -> Option<Self> {
        let dir = data_dir();
        if !dir.join("gadat000.pak").is_file() {
            return None;
        }
        let mut archives = Vec::new();
        // 真 IPF 容器只有 0/1/2/10/11/12/20/30/31/32/41/42；其余编号直接返回 Err。
        for id in 0..=42u32 {
            if let Ok(a) = HubArchive::open_lazy(&dir, id) {
                archives.push(a);
            }
        }
        if archives.is_empty() {
            return None;
        }
        Some(Self { archives })
    }

    /// 按小写文件名的 IIDX hash 在全部容器里查条目并读出已解压字节。
    fn load(&self, name: &str) -> Option<Vec<u8>> {
        let hash = fmt_tbl::iidx_hash(&name.to_ascii_lowercase());
        for a in &self.archives {
            if let Some(e) = a.find_by_hash(hash) {
                if let Ok(bytes) = a.read_all(e) {
                    return Some(bytes);
                }
            }
        }
        None
    }

    fn must(&self, name: &str) -> Vec<u8> {
        self.load(name)
            .unwrap_or_else(|| panic!("真实容器里读不到 {name}"))
    }
}

/// 读真实字节 → 确认 `fmt-tbl` 自己能解析 → 用 `fmt-slg` 按文件名分派解析。
fn parse_checked(dat: &Dat, name: &str) -> SlgTable {
    let bytes = dat.must(name);
    assert_eq!(&bytes[..4], b"IIDX", "{name} 应以 IIDX 开头");
    fmt_tbl::Iidx::parse(&bytes).unwrap_or_else(|e| panic!("fmt-tbl 解析 {name} 失败: {e}"));
    SlgTable::parse(name, &bytes).unwrap_or_else(|e| panic!("fmt-slg 解析 {name} 失败: {e}"))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4 * b.abs().max(1.0)
}

// ---------------------------------------------------------------- 22 张关卡表的 golden

struct MapExpect {
    name: &'static str,
    title: &'static str,
    records: usize,
    scenes: usize,
    aw: usize,
    ef: usize,
    mf: usize,
    mo: usize,
    lf: usize,
}

const MAPS: [MapExpect; 22] = [
    MapExpect {
        name: "mp01_1_1.tbl",
        title: "ST0111",
        records: 502,
        scenes: 82,
        aw: 6,
        ef: 13,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp01_2_1.tbl",
        title: "ST0121",
        records: 531,
        scenes: 77,
        aw: 9,
        ef: 12,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp02_1_1.tbl",
        title: "ST0211",
        records: 378,
        scenes: 77,
        aw: 5,
        ef: 7,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp02_2_1.tbl",
        title: "ST0221",
        records: 429,
        scenes: 77,
        aw: 6,
        ef: 9,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp03_1_1.tbl",
        title: "ST0311",
        records: 276,
        scenes: 77,
        aw: 3,
        ef: 2,
        mf: 0,
        mo: 1,
        lf: 0,
    },
    MapExpect {
        name: "mp03_2_1.tbl",
        title: "ST0321",
        records: 485,
        scenes: 82,
        aw: 6,
        ef: 12,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp04_1_1.tbl",
        title: "ST0411",
        records: 529,
        scenes: 92,
        aw: 6,
        ef: 9,
        mf: 5,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp04_1_2.tbl",
        title: "ST0412",
        records: 529,
        scenes: 92,
        aw: 6,
        ef: 9,
        mf: 5,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp04_2_1.tbl",
        title: "ST0421",
        records: 463,
        scenes: 77,
        aw: 6,
        ef: 11,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp05_1_1.tbl",
        title: "ST0511",
        records: 694,
        scenes: 87,
        aw: 6,
        ef: 9,
        mf: 0,
        mo: 15,
        lf: 0,
    },
    MapExpect {
        name: "mp05_2_1.tbl",
        title: "ST0521",
        records: 621,
        scenes: 82,
        aw: 6,
        ef: 20,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp06_1_1.tbl",
        title: "ST0611",
        records: 633,
        scenes: 77,
        aw: 9,
        ef: 18,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp06_1_2.tbl",
        title: "ST0612",
        records: 786,
        scenes: 77,
        aw: 12,
        ef: 24,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp07_1_1.tbl",
        title: "ST0711",
        records: 762,
        scenes: 87,
        aw: 10,
        ef: 18,
        mf: 5,
        mo: 1,
        lf: 0,
    },
    MapExpect {
        name: "mp08_1_1.tbl",
        title: "ST0811",
        records: 619,
        scenes: 97,
        aw: 8,
        ef: 17,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp08_2_1.tbl",
        title: "ST0821",
        records: 551,
        scenes: 97,
        aw: 6,
        ef: 15,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp09_1_1.tbl",
        title: "ST0911",
        records: 536,
        scenes: 82,
        aw: 6,
        ef: 15,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp09_1_2.tbl",
        title: "ST0912",
        records: 480,
        scenes: 77,
        aw: 6,
        ef: 12,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp09_2_2.tbl",
        title: "ST0922",
        records: 463,
        scenes: 77,
        aw: 6,
        ef: 11,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp10_1_1.tbl",
        title: "ST1011",
        records: 602,
        scenes: 97,
        aw: 6,
        ef: 18,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp10_2_1.tbl",
        title: "ST1021",
        records: 381,
        scenes: 97,
        aw: 6,
        ef: 5,
        mf: 0,
        mo: 0,
        lf: 0,
    },
    MapExpect {
        name: "mp11_1_1.tbl",
        title: "ST1111",
        records: 811,
        scenes: 102,
        aw: 10,
        ef: 26,
        mf: 0,
        mo: 0,
        lf: 0,
    },
];

#[test]
fn all_22_maps_match_golden_counts() {
    let Some(dat) = Dat::open() else { return };

    let (mut tot_aw, mut tot_ef, mut tot_mf, mut tot_mo, mut tot_lf) = (0, 0, 0, 0, 0);
    for m in &MAPS {
        let bytes = dat.must(m.name);
        assert_eq!(&bytes[..4], b"IIDX", "{} 应是 IIDX", m.name);
        let iidx = fmt_tbl::Iidx::parse(&bytes)
            .unwrap_or_else(|e| panic!("fmt-tbl 解析 {} 失败: {e}", m.name));
        let mut secs = iidx.sections();
        secs.sort_unstable();
        let mut want_secs = MAP_SECTIONS;
        want_secs.sort_unstable();
        assert_eq!(secs, want_secs, "{} 段名集合", m.name);
        let t = StageTable::parse(&bytes)
            .unwrap_or_else(|e| panic!("fmt-slg 解析 {} 失败: {e}", m.name));

        assert_eq!(t.stage.title, m.title, "{} STAGE #1", m.name);
        let c = t.counts();
        assert_eq!(
            (c.aw, c.ef, c.mf, c.mo, c.lf),
            (m.aw, m.ef, m.mf, m.mo, m.lf),
            "{} 各阵营槽数",
            m.name
        );
        assert_eq!(c.total(), m.aw + m.ef + m.mf + m.mo + m.lf);
        assert_eq!(c.combat_total(), m.aw + m.ef + m.mf + m.mo);
        assert_eq!(t.scenes.len(), m.scenes, "{} SCENE 条数", m.name);
        assert_eq!(t.raw.len(), m.records, "{} 记录总数", m.name);
        // 记录数 = STAGE 97 + SCENE + 17 条/单位
        assert_eq!(
            t.raw.len(),
            97 + m.scenes + 17 * (m.aw + m.ef + m.mf + m.mo + m.lf),
            "{} 记录数分解",
            m.name
        );

        // 7 段全部存在（上面已核对段名集合；MF/MO/LF 在多数表是空段，段表里有、raw 里自然没有记录）
        let stage_records = t.raw.iter().filter(|e| e.section == "STAGE").count();
        assert_eq!(stage_records, 97, "{} STAGE 记录数", m.name);

        // STAGE 的类型化计数与单位段实际槽数一致（docs/171 §2.4 的 B 级结论，22/22 张成立）
        assert_eq!(t.stage.aw_count, m.aw as i32, "{} #5=AW 数", m.name);
        assert_eq!(t.stage.ef_count, m.ef as i32, "{} #6=EF 数", m.name);
        assert_eq!(t.stage.mf_count, m.mf as i32, "{} #7=MF 数", m.name);
        assert_eq!(t.stage.mo_count, m.mo as i32, "{} #9=MO 数", m.name);
        assert_eq!(t.stage.num_8, 0, "{} #8 真数据恒 0", m.name);

        // 条件文本：每关都有胜利/失败文本；#37（时间耗尽）仅 mp06_1_2 为空
        assert!(!t.stage.win_texts[0].is_empty(), "{} #30 胜利文本", m.name);
        assert!(!t.stage.lose_texts[0].is_empty(), "{} #36 失败文本", m.name);
        if m.name == "mp06_1_2.tbl" {
            assert_eq!(t.stage.lose_texts[1], "", "mp06_1_2 没有时间耗尽文本");
        } else {
            assert_eq!(t.stage.lose_texts[1], "·时间耗尽", "{} #37", m.name);
        }

        // 每个单位组恰好 17 条（+0..+16），键连续、基址 100+20*n
        for faction in Faction::ALL {
            for (i, u) in t.units(faction).iter().enumerate() {
                assert_eq!(u.slot, i as u32, "{} {}[{}] 槽号", m.name, faction, i);
                assert_eq!(u.base_key, 100 + 20 * i as u32);
                assert_eq!(u.raw.len(), 17, "{} {}[{}] raw 条数", m.name, faction, i);
                for off in 0..17u32 {
                    let e = u
                        .entry(off)
                        .unwrap_or_else(|| panic!("{} {}[{}] 缺 +{off}", m.name, faction, i));
                    assert_eq!(e.key, u.base_key + off);
                    assert!(e.name.is_none(), "单位记录应为 ordinal");
                }
                assert!(
                    !u.unit_id.is_empty(),
                    "{} {}[{}] unit_id",
                    m.name,
                    faction,
                    i
                );
                assert!(
                    !u.unit_type.is_empty(),
                    "{} {}[{}] unit_type",
                    m.name,
                    faction,
                    i
                );
                assert!(
                    u.unit_type.starts_with("UN"),
                    "{} {}[{}] unit_type={}",
                    m.name,
                    faction,
                    i,
                    u.unit_type
                );
                assert!(
                    u.pilot_id.starts_with("PI"),
                    "{} {}[{}] pilot_id={}",
                    m.name,
                    faction,
                    i,
                    u.pilot_id
                );
                assert!(!u.display_name.is_empty());
                assert!(u.matrix.iter().all(|v| v.is_finite()));
                assert!(u.vec2.iter().all(|v| v.is_finite()));
                assert!(
                    !u.action.is_empty(),
                    "{} {}[{}] 指令文本",
                    m.name,
                    faction,
                    i
                );
            }
        }

        tot_aw += c.aw;
        tot_ef += c.ef;
        tot_mf += c.mf;
        tot_mo += c.mo;
        tot_lf += c.lf;
    }

    // docs/171 §2.4：全 22 关 AW150 / EF292 / MO17 / MF15 / LF0 = 474 非 LF 出生槽
    assert_eq!(
        (tot_aw, tot_ef, tot_mf, tot_mo, tot_lf),
        (150, 292, 15, 17, 0),
        "22 关合计出生槽"
    );
    assert_eq!(tot_aw + tot_ef + tot_mf + tot_mo, 474);
}

#[test]
fn mp01_1_1_golden_details() {
    let Some(dat) = Dat::open() else { return };
    let bytes = dat.must("mp01_1_1.tbl");
    let t = StageTable::parse(&bytes).expect("mp01_1_1 应可解析");

    // ---- STAGE
    let s = &t.stage;
    assert_eq!(s.title, "ST0111");
    assert_eq!((s.num_2, s.num_3), (32, 32));
    assert_eq!(
        (s.aw_count, s.ef_count, s.mf_count, s.num_8, s.mo_count),
        (6, 13, 0, 0, 0)
    );
    assert_eq!(s.boss_model, "MU103");
    assert_eq!(s.boss_pos, [125.0, -16.0, 523.0]);
    assert_eq!((s.param_20, s.param_21), (15, 50));
    assert_eq!(
        s.switches_25_29,
        [Some(false), Some(false), Some(false), None, Some(false)]
    );
    assert_eq!(s.switch(25), Some(false));
    assert_eq!(s.switch(28), None);
    assert_eq!(s.switch(30), None);
    assert_eq!(s.win_texts, ["·全歼敌军舰队", "", "", "", "", ""]);
    assert_eq!(s.lose_texts, ["·塔克特舰被破坏", "·时间耗尽", ""]);
    assert_eq!(
        s.condition_texts(),
        vec!["·全歼敌军舰队", "·塔克特舰被破坏", "·时间耗尽"]
    );
    assert_eq!(s.pilot_tables, ["PA_0111.tbl", "PE_0111.tbl", "", "", ""]);
    assert_eq!(s.unit_indices, ["Unit_AW1.idx", "Unit_EF1.idx", "", "", ""]);
    assert_eq!(s.weapon_table, "Wepon1.idx");
    assert_eq!(
        (s.mox_77.as_str(), s.mox_78.as_str()),
        ("ob41.mox", "ob01.mox")
    );
    assert_eq!(
        (s.x_80.as_str(), s.x_81.as_str(), s.x_82.as_str()),
        ("hk01_1_1.x", "NULL", "NULL")
    );
    assert_eq!(
        (
            s.dm_table.as_str(),
            s.dm_face_32.as_str(),
            s.dm_face_16.as_str()
        ),
        ("dm01_1_1.tbl", "dmface32.tbl", "dmface16.tbl")
    );
    assert_eq!(s.au_x, "au01_1_1.x");
    assert_eq!(s.num_92, 64);
    assert_eq!(s.bgm, "BGM_S02.wav");
    assert_eq!(
        (s.se_94.as_str(), s.se_95.as_str()),
        ("SLGSE_riper_", "SLGSE_supply_")
    );
    let want_floats = [
        0.4f32, 0.5, 0.005, 0.015, 0.1, 0.5, 10.0, 0.5, 0.3, 0.5, 0.5,
    ];
    for (got, want) in s.float_params_100_110.iter().zip(want_floats) {
        assert!(close(*got, want), "浮点参数 {got} != {want}");
    }
    assert_eq!(
        s.effects_120_122,
        ["EffectsA.tbl", "EffectsB.tbl", "EffectsC.tbl"]
    );
    assert_eq!(s.db_123_125, ["dbA0111.tbl", "dbB0111.tbl", "dbC0111.tbl"]);

    // 条件块 #200..#230 的 31 个键全部保留在 raw 里，取值器按原键取得到
    for k in 200..=230u32 {
        assert!(t.get_raw("STAGE", k).is_some(), "STAGE #{k} 必须保留");
    }
    assert_eq!(t.value("STAGE", 200).as_deref(), Some("ON"));
    assert_eq!(t.value("STAGE", 220).as_deref(), Some("ON"));
    assert_eq!(t.value("STAGE", 221).as_deref(), Some("AND"));
    assert_eq!(t.value("STAGE", 222).as_deref(), Some("MU103"));
    assert_eq!(t.value("STAGE", 230).as_deref(), Some("0"));
    // 真数据里不存在的键不会被伪造
    assert!(t.get_raw("STAGE", 4).is_none());
    assert!(t.get_raw("STAGE", 28).is_none());
    assert!(t.get_raw("STAGE", 231).is_none());
    // 段内同名键互不串味（SCENE 也有 #1/#10 等）
    assert_eq!(t.value("SCENE", 1).as_deref(), Some("aa01_1_1.x"));
    assert_eq!(t.value("SCENE", 10).as_deref(), Some("Light1"));

    // ---- SCENE
    assert_eq!(t.scenes.len(), 82);
    assert_eq!(
        t.scenes.iter().find(|e| e.key == 1).unwrap().value,
        "aa01_1_1.x"
    );
    assert!(t.scenes.iter().any(|e| e.key == 10 && e.value == "Light1"));

    // ---- 单位
    let c = t.counts();
    assert_eq!((c.aw, c.ef, c.mf, c.mo, c.lf), (6, 13, 0, 0, 0));
    assert_eq!(
        t.aw_units
            .iter()
            .map(|u| u.unit_id.as_str())
            .collect::<Vec<_>>(),
        ["MU100", "MU101", "MU102", "MU103", "MU104", "MU105"]
    );
    assert_eq!(
        t.ef_units
            .iter()
            .map(|u| u.unit_id.as_str())
            .collect::<Vec<_>>(),
        [
            "MU201", "MU202", "MU203", "MU204", "MU205", "MU206", "MU207", "MU208", "MU209",
            "MU210", "MU211", "MU212", "MU213"
        ]
    );
    assert!(t.mf_units.is_empty() && t.mo_units.is_empty() && t.lf_units.is_empty());
    assert_eq!(t.units(Faction::Aw).len(), 6);
    assert_eq!(t.units(Faction::Ef).len(), 13);

    // 我方第 1 个：MU100 / UN1001 / PI1001 / GA001
    let a0 = &t.aw_units[0];
    assert_eq!(a0.base_key, 100);
    assert_eq!(a0.slot, 0);
    assert_eq!(a0.unit_id, "MU100");
    assert_eq!(a0.unit_type, "UN1001");
    assert_eq!(a0.pilot_id, "PI1001");
    assert_eq!(a0.status, "NULL");
    assert_eq!(a0.display_name, "GA001");
    let m0 = [
        0.618409f32,
        0.0,
        -0.785857,
        0.0,
        0.0,
        1.0,
        0.0,
        0.0,
        0.785857,
        0.0,
        0.618409,
        0.0,
        -21800.0,
        -500.0,
        -26000.0,
        1.0,
    ];
    for (got, want) in a0.matrix.iter().zip(m0) {
        assert!(close(*got, want), "AW[0] matrix {got} != {want}");
    }
    assert_eq!(a0.vec2, [0.0, -1.0]);
    assert_eq!(a0.ints_7_9, [0, 0, 0]);
    assert!(a0.on_off_110, "AW[0] #110 = ON");
    assert_eq!(a0.action, "待机");
    assert_eq!(a0.target_id, "0");
    assert_eq!(a0.int_113, 0);
    assert_eq!(a0.flags_114, [1, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(a0.value_115, 0);
    assert!(!a0.on_off_116, "AW[0] #116 = OFF");
    assert_eq!(a0.raw.len(), 17);
    assert_eq!(a0.entry(0).unwrap().text(), "MU100");
    assert_eq!(a0.entry(14).unwrap().text(), "1,0,0,0,0,0,0,0");
    assert_eq!(a0.entry(16).unwrap().text(), "OFF");
    assert_eq!(a0.text(101).as_deref(), Some("UN1001"));

    // 我方第 4 个（MU103）带 flags 第 4 位 = 2，是 #10 指向的旗舰模型
    assert_eq!(t.aw_units[3].unit_id, "MU103");
    assert_eq!(t.aw_units[3].pilot_id, "PI1000");
    assert_eq!(t.aw_units[3].flags_114, [1, 0, 0, 2, 0, 0, 0, 0]);

    // 敌方第 1 个：MU201 / UN2107 / PI2001 / ENEMY01
    let e0 = &t.ef_units[0];
    assert_eq!(e0.base_key, 100);
    assert_eq!(e0.unit_id, "MU201");
    assert_eq!(e0.unit_type, "UN2107");
    assert_eq!(e0.pilot_id, "PI2001");
    assert_eq!(e0.display_name, "ENEMY01");
    assert!(close(e0.matrix[0], -0.621148));
    assert!(close(e0.matrix[12], -14000.0));
    assert!(close(e0.matrix[13], -1500.0));
    assert!(close(e0.matrix[14], -17800.0));
    assert!(close(e0.matrix[15], 1.0));
    assert_eq!(e0.vec2, [0.0, -1.0]);
    assert!(!e0.on_off_110, "EF[0] #110 = OFF");
    assert_eq!(e0.action, "攻击");
    assert_eq!(e0.target_id, "MU100");
    assert_eq!(e0.flags_114, [1, 1, 0, 0, 0, 0, 0, 0]);
    assert_eq!(e0.value_115, 500);
    assert!(e0.on_off_116, "EF[0] #116 = ON");

    // 敌方第 13 个（base 340）存在且取值正确
    let e12 = &t.ef_units[12];
    assert_eq!(e12.base_key, 340);
    assert_eq!(e12.unit_id, "MU213");
    assert_eq!(e12.unit_type, "UN2110");
    assert_eq!(e12.pilot_id, "PI2003");
    assert_eq!(e12.display_name, "ENEMY13");
    assert_eq!(e12.action, "待机");
    assert_eq!(e12.value_115, 300);
}

#[test]
fn mp03_1_1_movement_orders_and_mo_unit() {
    let Some(dat) = Dat::open() else { return };
    let t = StageTable::parse(&dat.must("mp03_1_1.tbl")).expect("mp03_1_1 应可解析");
    let c = t.counts();
    assert_eq!((c.aw, c.ef, c.mf, c.mo, c.lf), (3, 2, 0, 1, 0));
    assert_eq!(t.stage.title, "ST0311");
    assert_eq!(t.stage.win_texts[0], "·敌军战斗机被击退");
    assert_eq!(
        t.stage.switches_25_29,
        [Some(false), Some(true), Some(true), None, Some(false)]
    );
    assert_eq!(
        t.stage.pilot_tables,
        ["PA_0311.tbl", "PE_0311.tbl", "", "", "PO_0311.tbl"]
    );
    assert_eq!(
        t.stage.unit_indices,
        ["Unit_AW1.idx", "Unit_EF1.idx", "", "", "Unit_MO1.idx"]
    );
    assert_eq!(t.stage.param_20, 15);
    assert_eq!(t.stage.param_21, 50);
    assert_eq!(t.value("STAGE", 230).as_deref(), Some("1"));

    // 我方第 1 个是「移动 9000 3000」：指令文本在 +11，两个坐标分量在 +12/+13
    let a0 = &t.aw_units[0];
    assert_eq!(a0.unit_id, "MU100");
    assert_eq!(a0.unit_type, "UN1000");
    assert_eq!(a0.pilot_id, "PI1000");
    assert_eq!(a0.display_name, "Elsior");
    assert_eq!(a0.action, "移动");
    assert_eq!(a0.target_id, "9000");
    assert_eq!(a0.int_113, 3000);
    assert_eq!(a0.flags_114, [0, 0, 0, 2, 0, 0, 0, 0]);
    assert!(a0.on_off_110);
    assert!(!a0.on_off_116);
    assert_eq!(a0.raw.len(), 17);

    // 我方第 2 个是「攻击 MU201」
    let a1 = &t.aw_units[1];
    assert_eq!(a1.unit_id, "MU101");
    assert_eq!(a1.action, "攻击");
    assert_eq!(a1.target_id, "MU201");
    assert_eq!(a1.int_113, 0);

    // 敌方第 1 个「攻击 MU101」
    let e0 = &t.ef_units[0];
    assert_eq!(e0.unit_id, "MU201");
    assert_eq!(e0.unit_type, "UN2111");
    assert_eq!(e0.pilot_id, "PI2103");
    assert_eq!(e0.display_name, "ENEMY01");
    assert_eq!(e0.action, "攻击");
    assert_eq!(e0.target_id, "MU101");
    assert_eq!(e0.flags_114, [1, 0, 0, 1, 0, 0, 0, 0]);
    assert_eq!(e0.value_115, 1000);
    assert!(!e0.on_off_110);
    assert!(e0.on_off_116);

    // 唯一的 MO 单位：UN8000 / PI8000 / OBJECT01，待机，#116=ON
    let mo0 = &t.mo_units[0];
    assert_eq!(mo0.base_key, 100);
    assert_eq!(mo0.unit_id, "MU800");
    assert_eq!(mo0.unit_type, "UN8000");
    assert_eq!(mo0.pilot_id, "PI8000");
    assert_eq!(mo0.display_name, "OBJECT01");
    assert_eq!(mo0.matrix[0], -1.0);
    assert_eq!(mo0.matrix[5], 1.0);
    assert_eq!(mo0.matrix[10], -1.0);
    assert_eq!(mo0.matrix[15], 1.0);
    assert_eq!(mo0.action, "待机");
    assert_eq!(mo0.target_id, "0");
    assert_eq!(mo0.flags_114, [0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(mo0.value_115, 0);
    assert!(!mo0.on_off_110);
    assert!(mo0.on_off_116);

    // mp05_1_1：15 个 MO 物件（UN8002..UN8004），#9=15
    let t5 = StageTable::parse(&dat.must("mp05_1_1.tbl")).expect("mp05_1_1 应可解析");
    let c5 = t5.counts();
    assert_eq!((c5.aw, c5.ef, c5.mf, c5.mo, c5.lf), (6, 9, 0, 15, 0));
    assert_eq!(t5.stage.mo_count, 15);
    assert_eq!(t5.stage.pilot_tables[4], "PO_0511.tbl");
    assert_eq!(t5.stage.unit_indices[4], "Unit_MO1.idx");
    assert_eq!(t5.mo_units.len(), 15);
    assert_eq!(t5.mo_units[0].unit_type, "UN8002");
    assert_eq!(t5.mo_units[14].unit_id, "MU815");
    assert_eq!(t5.mo_units[14].base_key, 380);
    assert_eq!(t5.mo_units[14].unit_type, "UN8004");
}

// ---------------------------------------------------------------- Unit_*.idx

const UNIT_TABLES: [(&str, usize, usize); 6] = [
    ("Unit_AW1.idx", 12, 2616),
    ("Unit_AW2.idx", 12, 2616),
    ("Unit_AW3.idx", 12, 2616),
    ("Unit_EF1.idx", 13, 3006),
    ("Unit_MO1.idx", 5, 490),
    ("Unit_MF1.idx", 3, 381),
];

#[test]
fn unit_index_tables_golden() {
    let Some(dat) = Dat::open() else { return };
    let mut total_units = 0usize;
    let mut total_records = 0usize;
    let mut weapon_slots = 0usize;
    let mut weapon_codes: BTreeSet<String> = BTreeSet::new();
    let mut indexes = Vec::new();

    for (name, want_units, want_records) in UNIT_TABLES {
        let bytes = dat.must(name);
        fmt_tbl::Iidx::parse(&bytes).unwrap_or_else(|e| panic!("fmt-tbl 解析 {name} 失败: {e}"));
        let defs =
            UnitIndex::parse(&bytes).unwrap_or_else(|e| panic!("fmt-slg 解析 {name} 失败: {e}"));
        assert_eq!(defs.len(), want_units, "{name} 段/单位数");
        let idx = UnitIndex::from_bytes(&bytes).expect("UnitIndex::from_bytes");
        assert_eq!(idx.units, defs);
        assert_eq!(idx.record_count(), want_records, "{name} 记录数");
        for u in &defs {
            assert_eq!(u.code, u.id, "{name} 段名与 #1");
            assert_eq!(u.code.len(), 6, "{name} 段名长度");
            assert!(u.code.starts_with("UN"), "{name} 段名 {}", u.code);
            assert!(!u.name.is_empty(), "{name} {u:?} 名字");
            assert!(
                !u.series.is_empty() && u.series.starts_with("SI"),
                "{name} {} #3",
                u.code
            );
            assert!(
                !u.class_code.is_empty() && u.class_code.starts_with("CL"),
                "{name} {} #4",
                u.code
            );
            assert!(!u.role.is_empty());
            assert!(u.color_15.iter().all(|c| (0..=255).contains(c)));
            // 每单位 3 个 .mox（57 个单位全部成立）
            for (i, mox) in u.mox.iter().enumerate() {
                assert!(mox.ends_with(".mox"), "{name} {} mox[{i}]={mox}", u.code);
                assert_ne!(mox, "NULL", "{name} {} mox[{i}] 不应为 NULL", u.code);
            }
            // 名字/turret 等字段也在 raw 里可按键取（如 #100 数值）
            assert!(u.raw_entry(1).is_some());
            assert!(
                u.raw_entry(100).and_then(|e| e.parse_i32()).is_some(),
                "{name} {} #100 应为整数",
                u.code
            );
            for w in &u.weapons {
                assert!(
                    w.starts_with("WE") && w.len() == 5,
                    "{name} {} 武器号 {w}",
                    u.code
                );
                weapon_slots += 1;
                weapon_codes.insert(w.clone());
            }
        }
        total_units += defs.len();
        total_records += want_records;
        indexes.push((name, idx));
    }
    assert_eq!(total_units, 57);
    assert_eq!(total_records, 11725);

    // 引用完整性：57 个单位的 364 个武器槽引用了 92 个不同 WE###，全部能在 Wepon1.idx 找到
    assert_eq!(weapon_slots, 364);
    assert_eq!(weapon_codes.len(), 92);
    let weapons = SlgTable::parse("Wepon1.idx", &dat.must("Wepon1.idx")).expect("Wepon1.idx");
    let SlgTable::Weapon(weapon_table) = weapons else {
        panic!("Wepon1.idx 应分派为 Weapon");
    };
    for w in &weapon_codes {
        assert!(
            weapon_table.get(w).is_some(),
            "Unit_*.idx 引用的 {w} 在 Wepon1.idx 里找不到"
        );
    }

    // ---- 具体样例：Unit_AW1.idx 的 UN1000
    let (_, aw1) = &indexes[0];
    assert_eq!(
        aw1.units
            .iter()
            .map(|u| u.code.as_str())
            .collect::<Vec<_>>(),
        [
            "UN1000", "UN1001", "UN1002", "UN1003", "UN1004", "UN1005", "UN1500", "UN1510",
            "UN1520", "UN1530", "UN1540", "UN1f00"
        ]
    );
    let u = aw1.get("UN1000").expect("UN1000");
    assert_eq!(u.id, "UN1000");
    assert_eq!(u.name, "艾尔西欧鲁");
    assert_eq!(u.series, "SI11");
    assert_eq!(u.class_code, "CL01");
    assert_eq!(u.role, "挖掘用航母");
    assert_eq!((u.field_10, u.field_11), (780, 240));
    assert_eq!(u.color_15, [255, 255, 64]);
    assert_eq!(u.mox, ["ou01A.mox", "ou01B.mox", "ou01C.mox"]);
    assert_eq!(
        u.weapons,
        ["WE001", "WE002", "WE003", "WE004", "WE004", "WE004", "WE004", "WE004", "WE004"]
    );
    assert_eq!(u.raw.len(), 236);
    assert_eq!(u.raw_entry(1).unwrap().text(), "UN1000");
    assert_eq!(u.raw_entry(2).unwrap().text(), "艾尔西欧鲁");
    assert_eq!(u.raw_entry(932).unwrap().text(), "ON");
    assert_eq!(u.i32(100), Some(80000));
    assert_eq!(u.i32(102), Some(80000));
    assert_eq!(u.i32(104), Some(1500));
    assert_eq!(u.i32(110), Some(10));
    assert_eq!(u.u32(120), Some(0x0000_0397));
    assert_eq!(u.f32(132), Some(0.10));
    assert_eq!(u.text(150).as_deref(), Some("pgmuinf0.t32"));
    assert_eq!(u.text(300).as_deref(), Some("ou01_Turret_01"));
    assert_eq!(u.text(308).as_deref(), Some("WE001"));
    assert_eq!(u.on_off(305), Some(false));
    assert_eq!(u.on_off(345), Some(true));
    assert_eq!(u.raw_entry(1000), None);

    // ---- 其余表的首个单位
    let (_, ef1) = &indexes[3];
    assert_eq!(ef1.len(), 13);
    let e = ef1.get("UN2101").expect("UN2101");
    assert_eq!(e.name, "艾欧尼亚旗舰塞尔");
    assert_eq!(
        (e.series.as_str(), e.class_code.as_str(), e.role.as_str()),
        ("SI20", "CL11", "旗舰")
    );
    assert_eq!((e.field_10, e.field_11), (800, 300));
    assert_eq!(e.mox, ["ou30A.mox", "ou30B.mox", "ou30C.mox"]);
    assert_eq!(e.weapons.len(), 16);
    assert_eq!(e.weapons[0], "WE610");

    let (_, mo1) = &indexes[4];
    assert_eq!(
        mo1.units
            .iter()
            .map(|u| u.code.as_str())
            .collect::<Vec<_>>(),
        ["UN8000", "UN8001", "UN8002", "UN8003", "UN8004"]
    );
    let mo = mo1.get("UN8000").expect("UN8000");
    assert_eq!(mo.name, "巨大陨石");
    assert_eq!(mo.mox, ["ob83A.mox", "ob83B.mox", "ob83C.mox"]);
    assert!(mo.weapons.is_empty(), "MO 单位没有武器槽");
    assert!(mo1.units.iter().all(|u| u.weapons.is_empty()));

    let (_, mf1) = &indexes[5];
    assert_eq!(
        mf1.units
            .iter()
            .map(|u| u.code.as_str())
            .collect::<Vec<_>>(),
        ["UN3000", "UN3001", "UN3003"]
    );
    assert_eq!(mf1.get("UN3000").unwrap().name, "客船");
    assert!(mf1.units.iter().all(|u| u.weapons.is_empty()));

    // AW2/AW3 与 AW1 段名相同，但 AW3 的 UN1000 模型不同（ou11A/B/C）
    let (_, aw2) = &indexes[1];
    let (_, aw3) = &indexes[2];
    assert_eq!(
        aw2.get("UN1000").unwrap().mox,
        ["ou01A.mox", "ou01B.mox", "ou01C.mox"]
    );
    assert_eq!(
        aw3.get("UN1000").unwrap().mox,
        ["ou11A.mox", "ou11B.mox", "ou11C.mox"]
    );
    assert_eq!(aw3.get("UN1000").unwrap().name, "艾尔西欧鲁");
    // 三张 AW 表记录数相同但内容不必相同（只断言段数/键结构）
    assert_eq!(aw2.record_count(), 2616);
    assert_eq!(aw3.record_count(), 2616);
}

// ---------------------------------------------------------------- Wepon1.idx

#[test]
fn weapon_table_golden() {
    let Some(dat) = Dat::open() else { return };
    let bytes = dat.must("Wepon1.idx");
    let parsed = SlgTable::parse("Wepon1.idx", &bytes).expect("Wepon1.idx 应可解析");
    let SlgTable::Weapon(t) = parsed else {
        panic!("Wepon1.idx 应分派为 Weapon");
    };
    assert_eq!(t.weapons.len(), 92, "92 个 WE### 段");
    assert_eq!(t.record_count(), 4524, "Wepon1.idx 原始记录数");
    assert_eq!(t.weapons.iter().map(|w| w.raw.len()).sum::<usize>(), 4524);
    let codes: BTreeSet<&str> = t.weapons.iter().map(|w| w.code.as_str()).collect();
    assert_eq!(codes.len(), 92);
    assert!(t
        .weapons
        .iter()
        .all(|w| w.section == w.code && w.code.len() == 5 && w.code.starts_with("WE")));

    // 每把武器都有 14 个可解析成 f32 的字段
    for w in t.iter() {
        assert_eq!(w.fields.len(), 14);
        for i in 0..14 {
            assert!(
                w.field_f32(i).is_some(),
                "{} 字段 {i} = {:?} 应可解析为 f32",
                w.code,
                w.field(i)
            );
        }
        assert!(!w.name.is_empty(), "{} #3 名称", w.code);
        assert_eq!(w.raw_entry(1).unwrap().text(), w.code);
        assert!(w.raw_entry(10).is_some() && w.raw_entry(23).is_some());
    }

    // ---- WE001 光束炮 BS1F
    let w = t.get("WE001").expect("WE001");
    assert_eq!(w.section, "WE001");
    assert_eq!(w.code, "WE001");
    assert_eq!(w.type_code, "BS1F");
    assert_eq!(w.name, "光束炮");
    assert_eq!(w.mox, ["NULL", "NULL", "NULL"]);
    assert_eq!(w.category, "WC04");
    assert_eq!(w.se_fire, "SLGSE_fire20_");
    assert_eq!(w.se_hit, "SLGSE_hit01_");
    let want = [
        "5", "4000", "1000", "4.00", "400", "0.75", "5", "1000", "0", "8", "0", "0", "0", "1",
    ];
    assert!(
        w.fields.iter().map(String::as_str).eq(want),
        "WE001 14 字段"
    );
    assert_eq!(w.rgb_24, [136, 255, 240]);
    assert_eq!(w.field(0), Some("5"));
    assert_eq!(w.field(13), Some("1"));
    assert_eq!(w.field(14), None);
    assert_eq!(w.field_i32(0), Some(5));
    assert_eq!(w.field_i32(3), None, "4.00 不是 i32 语法");
    assert_eq!(w.field_f32(3), Some(4.0));
    assert_eq!(w.field_f32(5), Some(0.75));
    assert_eq!(w.field_f32(6), Some(5.0));
    assert_eq!(w.raw.len(), 51);
    assert_eq!(w.text(30).as_deref(), Some("1"));
    assert_eq!(
        w.text(50).as_deref(),
        Some("SLG_EFFECT_MUZZLE_LargeLaser000")
    );
    assert_eq!(w.text(51).as_deref(), Some("ON"));
    assert_eq!(w.text(100).as_deref(), Some("CL11"));
    assert_eq!(w.text(101).as_deref(), Some("CL12"));
    assert_eq!(w.i32(199), Some(1));
    assert_eq!(w.text(206).as_deref(), Some("oe461A.mox"));
    assert_eq!(
        w.text(213).as_deref(),
        Some(""),
        "#213 是空串记录，仍应存在"
    );
    assert!(w.raw_entry(213).is_some());
    assert!(w.raw_entry(214).is_none());

    // ---- WE104 必杀技 SA1F
    let w = t.get("WE104").expect("WE104");
    assert_eq!(w.type_code, "SA1F");
    assert_eq!(w.name, "必杀技");
    let want = [
        "85", "64000", "1500", "999999", "30000", "1.00", "1000", "0", "0", "5", "64000", "800",
        "0", "0",
    ];
    assert!(
        w.fields.iter().map(String::as_str).eq(want),
        "WE104 14 字段"
    );
    assert_eq!(w.rgb_24, [128, 16, 255]);
    assert_eq!(w.field_i32(3), Some(999999));
    assert_eq!(w.field_f32(5), Some(1.0));
    assert_eq!(w.raw.len(), 37, "WE104 段记录数");
    assert_eq!(w.text(50).as_deref(), Some("NULL"));
    assert_eq!(w.text(52).as_deref(), Some("SLG_EFFECT_HIT_SmallBeam000"));
    assert_eq!(w.text(102).as_deref(), Some("CL13"));
    assert!(w.raw_entry(102).is_some());
    assert!(w.raw_entry(199).is_none(), "WE104 没有 #199");

    // ---- WE002 反舰导弹 MS1F
    let w = t.get("WE002").expect("WE002");
    assert_eq!(w.type_code, "MS1F");
    assert_eq!(w.name, "反舰导弹");
    let want = [
        "35", "6000", "3000", "30", "2500", "0.75", "1", "300", "20", "30", "1", "1", "1", "1",
    ];
    assert!(
        w.fields.iter().map(String::as_str).eq(want),
        "WE002 14 字段"
    );
    assert_eq!(w.mox, ["oe402A.mox", "oe402B.mox", "oe402C.mox"]);
    assert_eq!(w.rgb_24, [189, 231, 251]);
    assert_eq!(w.raw.len(), 60);
    assert_eq!(w.text(213).as_deref(), Some("SLGSE_flying06_"));
}

// ---------------------------------------------------------------- 机师表

#[test]
fn pilot_tables_all_referenced_exist_and_known_names_decode() {
    let Some(dat) = Dat::open() else { return };

    // 22 张表的 STAGE #50..#54 引用：PA/PE/PN/PO 四族全部 46 张
    let mut refs: BTreeSet<String> = BTreeSet::new();
    for m in &MAPS {
        let t = StageTable::parse(&dat.must(m.name)).unwrap();
        for name in t.stage.pilot_tables.iter().filter(|s| !s.is_empty()) {
            refs.insert(name.clone());
        }
    }
    assert_eq!(refs.len(), 45, "22 关引用的机师表去重数");
    let count_prefix = |p: &str| refs.iter().filter(|n| n.starts_with(p)).count();
    assert_eq!(count_prefix("PA_"), 19);
    assert_eq!(count_prefix("PE_"), 21);
    assert_eq!(count_prefix("PN_"), 2);
    assert_eq!(count_prefix("PO_"), 3);

    for name in &refs {
        let bytes = dat.must(name);
        fmt_tbl::Iidx::parse(&bytes).unwrap_or_else(|e| panic!("fmt-tbl 解析 {name} 失败: {e}"));
        let table = SlgTable::parse(name, &bytes)
            .unwrap_or_else(|e| panic!("fmt-slg 解析 {name} 失败: {e}"));
        assert!(matches!(table, SlgTable::Pilot(_)), "{name} 应分派为 Pilot");
        let SlgTable::Pilot(t) = table else {
            unreachable!()
        };
        assert!(!t.is_empty(), "{name} 至少 1 个机师");
        for p in t.iter() {
            assert!(
                p.code.starts_with("PI"),
                "{name} 段名 {} 应为 PI####",
                p.code
            );
            assert_eq!(p.code, p.id, "{name} 段名与 #1");
            assert!(!p.name.is_empty(), "{name} {} #2 名字", p.code);
            assert!(p.raw.len() > 2);
        }
    }

    // ---- 代表表：PA_0111（5 个）
    let pa = SlgTable::parse("PA_0111.tbl", &dat.must("PA_0111.tbl")).unwrap();
    let SlgTable::Pilot(pa) = pa else {
        panic!("PA_0111 应为 Pilot")
    };
    assert_eq!(pa.len(), 5);
    assert_eq!(
        pa.pilots
            .iter()
            .map(|p| p.code.as_str())
            .collect::<Vec<_>>(),
        ["PI1000", "PI1001", "PI1002", "PI1004", "PI1500"]
    );
    assert_eq!(pa.get("PI1000").unwrap().name, "塔克特·麦雅兹");
    assert_eq!(pa.get("PI1001").unwrap().name, "梅尔优·樱叶");
    assert_eq!(pa.get("PI1002").unwrap().name, "兰花·弗兰波瓦兹");
    assert_eq!(pa.get("PI1004").unwrap().name, "佛特·修特伦");
    assert_eq!(pa.get("PI1500").unwrap().name, "皇国军普通舰长");
    assert_eq!(pa.find_by_name("梅尔优·樱叶").unwrap().code, "PI1001");
    assert_eq!(pa.get("PI1000").unwrap().text(1).as_deref(), Some("PI1000"));
    assert_eq!(
        pa.get("PI1000").unwrap().text(2).as_deref(),
        Some("塔克特·麦雅兹")
    );
    assert_eq!(pa.get("PI1001").unwrap().f32(3), Some(0.70));
    assert_eq!(pa.get("PI1001").unwrap().i32(4), Some(100));
    assert!(
        pa.get("PI1000").unwrap().raw.len() > 100,
        "PA 表每段 300+ 条，raw 必须保留"
    );

    // ---- PE_0111（2 个）
    let pe = SlgTable::parse("PE_0111.tbl", &dat.must("PE_0111.tbl")).unwrap();
    let SlgTable::Pilot(pe) = pe else {
        panic!("PE_0111 应为 Pilot")
    };
    assert_eq!(pe.len(), 2);
    assert_eq!(pe.get("PI2001").unwrap().name, "机械脑（1-1）");
    assert_eq!(pe.get("PI2003").unwrap().name, "机械脑（增援1-1）");

    // ---- PN_0411（2 个）
    let pn = SlgTable::parse("PN_0411.tbl", &dat.must("PN_0411.tbl")).unwrap();
    let SlgTable::Pilot(pn) = pn else {
        panic!("PN_0411 应为 Pilot")
    };
    assert_eq!(pn.len(), 2);
    assert_eq!(pn.get("PI3002").unwrap().name, "文森特");
    assert_eq!(pn.get("PI3003").unwrap().name, "商船船长");

    // ---- PO_0311（1 个）
    let po = SlgTable::parse("PO_0311.tbl", &dat.must("PO_0311.tbl")).unwrap();
    let SlgTable::Pilot(po) = po else {
        panic!("PO_0311 应为 Pilot")
    };
    assert_eq!(po.len(), 1);
    assert_eq!(po.get("PI8000").unwrap().name, "星际都市市长");
}

// ---------------------------------------------------------------- SPAPARAM.tbl

#[test]
fn spaparam_golden() {
    let Some(dat) = Dat::open() else { return };
    let bytes = dat.must("SPAPARAM.tbl");
    let parsed = SlgTable::parse("SPAPARAM.tbl", &bytes).expect("SPAPARAM.tbl 应可解析");
    let SlgTable::SpaParam(t) = parsed else {
        panic!("SPAPARAM 应分派为 SpaParam")
    };

    // 真数据：198 条记录 = PARAMS 189 + SLGParamsForXBox 9（不是 docs/171 写的各 99）
    assert_eq!(t.raw.len(), 198, "SPAPARAM 总记录数");
    assert_eq!(t.params.len(), 189, "PARAMS 键数");
    assert_eq!(t.xbox.len(), 9, "SLGParamsForXBox 键数");
    assert_eq!(t.record_count(), 198);
    assert_eq!(t.raw.iter().filter(|e| e.section == "PARAMS").count(), 189);
    assert_eq!(
        t.raw
            .iter()
            .filter(|e| e.section == "SLGParamsForXBox")
            .count(),
        9
    );
    assert_eq!(
        t.xbox.keys().copied().collect::<Vec<_>>(),
        [100, 101, 102, 103, 110, 111, 112, 120, 121]
    );
    assert!(
        t.params.len() + t.xbox.len() == t.raw.len(),
        "两段键不重复计数"
    );
    assert_eq!(*t.params.keys().next().unwrap(), 100);
    assert_eq!(*t.params.keys().last().unwrap(), 980);

    // 已知键值（docs/171 §2.2 + SPAPARAM dump）
    assert_eq!(t.get(100), Some("4000"));
    assert_eq!(t.get(101), Some("1000"));
    assert_eq!(t.get(102), Some("1"));
    assert_eq!(t.get(103), Some("5"));
    assert_eq!(t.get(104), Some("0x104"));
    assert_eq!(t.get_i32(104), Some(0x104), "#104=0x104 → 260");
    assert_eq!(t.get(105), Some("SLG_EFFECT_SPATTACK_GA001_000"));
    assert_eq!(t.get(110), Some("1200"));
    assert_eq!(t.get(111), Some("SLG_EFFECT_HIT_LargeBeam000"));
    assert_eq!(t.get(200), Some("ou07A.mox"));
    assert_eq!(t.get(201), Some("ou07B.mox"));
    assert_eq!(t.get(202), Some("ou07C.mox"));
    assert_eq!(t.get(210), Some("4000"));
    assert_eq!(t.get(211), Some("1000"));
    assert_eq!(t.get(212), Some("15"));
    assert_eq!(t.get(213), Some("800"));
    assert_eq!(t.get(214), Some("SLG_EFFECT_MUZZLE_SmallLaser000"));
    assert_eq!(t.get(215), Some("SLG_EFFECT_SPATTACK_GA002_000"));
    assert_eq!(t.get(216), Some("SLGSE_sparts021_"));
    assert_eq!(t.get(217), Some("SLGSE_sparts022_"));
    assert_eq!(t.get(218), Some("SLG_EFFECT_MUZZLE_SmallLaser000"));
    assert_eq!(t.get(220), Some("ou03_Claw_01"));
    assert_eq!(t.get(221), Some("ou03_Claw_02"));
    assert_eq!(t.get(230), Some("SLGSE_sparts022_"));
    assert_eq!(t.get(231), Some("SLG_EFFECT_HIT_LargeBeam000"));
    assert_eq!(t.get(240), Some("oe522A01.mox"));
    assert_eq!(t.get(241), Some("oe522B01.mox"));
    assert_eq!(t.get(242), Some("oe522C01.mox"));
    assert_eq!(t.get(250), Some("20000"));
    assert_eq!(t.get_i32(100), Some(4000));
    assert_eq!(t.get_u32(104), Some(260));
    assert_eq!(t.get_f32(100), Some(4000.0));

    // Xbox 段与 PC 段同名键不同值
    assert_eq!(t.get_xbox(100), Some("10000"));
    assert_eq!(t.get_xbox(101), Some("100"));
    assert_eq!(t.get_xbox(102), Some("100"));
    assert_eq!(t.get_xbox(103), Some("200"));
    assert_eq!(t.get_xbox(110), Some("100"));
    assert_eq!(t.get_xbox(111), Some("100"));
    assert_eq!(t.get_xbox(112), Some("100"));
    assert_eq!(t.get_xbox(120), Some("500"));
    assert_eq!(t.get_xbox(121), Some("250"));
    assert_eq!(t.get_xbox_i32(100), Some(10000));
    assert_eq!(t.get_xbox_i32(102), Some(100));
    assert_eq!(t.get_xbox(104), None);
    assert_eq!(t.get_xbox_i32(102).map(|v| v == 100), Some(true));

    // 原始记录仍按两段可取
    assert_eq!(t.raw_entry("PARAMS", 100).unwrap().text(), "4000");
    assert_eq!(
        t.raw_entry("SLGParamsForXBox", 100).unwrap().text(),
        "10000"
    );
    assert_eq!(t.raw_entry("PARAMS", 105).unwrap().section, "PARAMS");
    assert_eq!(t.raw_entry("PARAMS", 104).unwrap().value, b"0x104".to_vec());
    assert!(t.raw_entry("PARAMS", 99).is_none());
    assert!(t.raw_entry("SLGParamsForXBox", 104).is_none());
}

// ---------------------------------------------------------------- Result.tbl

#[test]
fn result_table_golden() {
    let Some(dat) = Dat::open() else { return };
    let bytes = dat.must("Result.tbl");
    let parsed = SlgTable::parse("Result.tbl", &bytes).expect("Result.tbl 应可解析");
    let SlgTable::Result(t) = parsed else {
        panic!("Result.tbl 应分派为 Result")
    };

    assert_eq!(t.raw.len(), 14, "Result.tbl 14 条记录");
    assert_eq!(RESULT_ROWS, 7);
    assert_eq!(RESULT_COLS, 6);
    assert_eq!(t.cells.len(), 7);

    // 7 行 × 6 列：x 列固定，y 每行 +32；第 0 行 y=125，第 6 行 y=317
    let xs = [207, 260, 330, 400, 489, 542];
    for row in 0..7usize {
        let y = 125 + 32 * row as i32;
        for col in 0..6usize {
            assert_eq!(t.cells[row][col], (xs[col], y), "cells[{row}][{col}]");
            assert_eq!(t.cell(row, col), Some((xs[col], y)));
        }
    }
    assert_eq!(
        t.cells[0],
        [
            (207, 125),
            (260, 125),
            (330, 125),
            (400, 125),
            (489, 125),
            (542, 125)
        ]
    );
    assert_eq!(
        t.cells[4],
        [
            (207, 253),
            (260, 253),
            (330, 253),
            (400, 253),
            (489, 253),
            (542, 253)
        ]
    );
    assert_eq!(
        t.cells[6],
        [
            (207, 317),
            (260, 317),
            (330, 317),
            (400, 317),
            (489, 317),
            (542, 317)
        ]
    );
    assert_eq!(t.cell(7, 0), None);
    assert_eq!(t.cell(0, 6), None);

    // TOTAL 行 y=368
    assert_eq!(
        t.total,
        [
            (207, 368),
            (260, 368),
            (330, 368),
            (400, 368),
            (489, 368),
            (542, 368)
        ]
    );
    assert_eq!(t.num_r, "ppnumr%1d.t32");
    assert_eq!(t.num_s, "ppnums%1d.t32");
    assert_eq!(t.num_y, "ppnumy%1d.t32");
    assert_eq!(t.hyphen, "pphyp.t32");
    assert_eq!(t.path, "dat\\gadat032.pak+");
    assert_eq!(t.result_rat, "ppscr00.rat");

    // raw：7 条 ordinal + 7 条 named
    assert_eq!(t.raw.iter().filter(|e| e.name.is_none()).count(), 7);
    assert_eq!(t.raw.iter().filter(|e| e.name.is_some()).count(), 7);
    assert_eq!(
        t.raw_named("TOTAL").unwrap().text(),
        "{207,368}{260,368}{330,368}{400,368}{489,368}{542,368}"
    );
    assert_eq!(t.raw_named("NUM_R").unwrap().text(), "ppnumr%1d.t32");
    assert_eq!(t.raw_named("HYPHEN").unwrap().text(), "pphyp.t32");
    assert_eq!(t.raw_named("PATH").unwrap().text(), "dat\\gadat032.pak+");
    assert_eq!(t.raw_named("RESULT").unwrap().text(), "ppscr00.rat");
    assert!(t.raw_named("NOPE").is_none());
    assert_eq!(
        t.raw
            .iter()
            .find(|e| e.section == "RESULT" && e.name.is_none() && e.key == 0)
            .unwrap()
            .text(),
        "{207,125}{260,125}{330,125}{400,125}{489,125}{542,125}"
    );
}

// ---------------------------------------------------------------- SLG_SE / SESm2Nm / EFSm2Nm

#[test]
fn slg_se_golden() {
    let Some(dat) = Dat::open() else { return };
    let bytes = dat.must("SLG_SE.tbl");
    let parsed = SlgTable::parse("SLG_SE.tbl", &bytes).expect("SLG_SE.tbl 应可解析");
    let SlgTable::SlgSe(t) = parsed else {
        panic!("SLG_SE 应分派为 SlgSe")
    };

    assert_eq!(t.raw.len(), 518, "SLG_SE 518 条记录");
    assert_eq!(t.groups.len(), 64, "64 组 × 8 键 = 512 ordinal");
    assert_eq!(t.groups.iter().map(|g| g.raw.len()).sum::<usize>(), 512);
    assert_eq!(t.settings.len(), 6, "6 条 named 设置");
    assert_eq!(t.raw.iter().filter(|e| e.name.is_none()).count(), 512);
    assert_eq!(t.raw.iter().filter(|e| e.name.is_some()).count(), 6);
    assert!(t.groups.iter().all(|g| g.raw.len() == 8));
    for (i, g) in t.groups.iter().enumerate() {
        assert_eq!(g.index, i as u32);
        assert_eq!(g.base_key, i as u32 * 10);
        for off in 0..8u32 {
            assert_eq!(g.entry(off).unwrap().key, g.base_key + off);
        }
        assert!(!g.file.is_empty());
        assert!(g.file.ends_with(".wav"), "组 {i} 文件 {}", g.file);
    }

    // 第 0 组：ses_0201.wav, 3,0,0,0,0,0,0
    let g0 = t.get(0).expect("组 0");
    assert_eq!(g0.base_key, 0);
    assert_eq!(g0.file, "ses_0201.wav");
    assert_eq!(g0.fields, ["3", "0", "0", "0", "0", "0", "0"]);
    assert_eq!(g0.field(0), Some("3"));
    assert_eq!(g0.field_i32(0), Some(3));
    assert_eq!(g0.field_i32(1), Some(0));
    // 第 1 组：ses_0202.wav, 1,0,...（dump 里 #11=1）
    let g1 = t.get(1).expect("组 1");
    assert_eq!(g1.base_key, 10);
    assert_eq!(g1.file, "ses_0202.wav");
    assert_eq!(g1.fields, ["1", "0", "0", "0", "0", "0", "0"]);
    // 第 2 组：ses_0203.wav
    assert_eq!(t.get(2).unwrap().file, "ses_0203.wav");
    // 最后两组：#620..#627 = seb_0101.wav；#630..#637 = seb_0102.wav
    let gl = t.get(63).expect("组 63");
    assert_eq!(gl.base_key, 630);
    assert_eq!(gl.file, "seb_0102.wav");
    assert_eq!(gl.fields, ["1", "360", "360", "0", "800", "1200", "0.1"]);
    assert_eq!(gl.field_i32(1), Some(360));
    assert_eq!(gl.field_f32(6), Some(0.1));
    let gp = t.get(62).expect("组 62");
    assert_eq!(gp.base_key, 620);
    assert_eq!(gp.file, "seb_0101.wav");
    assert_eq!(gp.fields, ["1", "360", "360", "0", "800", "1200", "0.1"]);
    // 组 60/61（#600..#617）：seb_0605 / seb_0606
    assert_eq!(t.get(60).unwrap().file, "seb_0605.wav");
    assert_eq!(t.get(61).unwrap().file, "seb_0606.wav");
    assert!(t.get(64).is_none());

    // named 全局设置
    assert_eq!(t.setting("Path"), Some("Dat\\gadat012.pak+"));
    assert_eq!(t.setting("Distance"), Some("1.0"));
    assert_eq!(t.setting("Num"), Some("64"));
    assert_eq!(t.setting("Rolloff"), Some("4.0"));
    assert_eq!(t.setting("Doppler"), Some("2.5"));
    assert_eq!(t.setting("VOICE"), Some("65"));
    assert_eq!(t.setting_i32("Num"), Some(64));
    assert_eq!(t.setting_i32("VOICE"), Some(65));
    assert_eq!(t.setting_f32("Distance"), Some(1.0));
    assert_eq!(t.setting_f32("Doppler"), Some(2.5));
    assert_eq!(t.setting("NOPE"), None);
}

#[test]
fn symbol_tables_golden() {
    let Some(dat) = Dat::open() else { return };

    // ---- SESm2Nm.tbl：64 个符号 → 0..63
    let bytes = dat.must("SESm2Nm.tbl");
    let parsed = SlgTable::parse("SESm2Nm.tbl", &bytes).expect("SESm2Nm.tbl 应可解析");
    let SlgTable::Symbols(se) = parsed else {
        panic!("SESm2Nm 应分派为 Symbols")
    };
    assert_eq!(se.section, "SE_Symbol2Number");
    assert_eq!(se.len(), 64);
    assert_eq!(se.raw.len(), 64);
    assert!(se.raw.iter().all(|e| e.name.is_some()), "全部是 named");
    assert_eq!(se.get("SLGSE_focus_"), Some(0));
    assert_eq!(se.get("SLGSE_cancel_"), Some(1));
    assert_eq!(se.get("SLGSE_click_"), Some(2));
    assert_eq!(se.get("SLGSE_rmenu_"), Some(3));
    assert_eq!(se.get("SLGSE_emergencycall_"), Some(4));
    assert_eq!(se.get("SLGSE_call_"), Some(5));
    assert_eq!(se.get("SLGSE_warpout_"), Some(6));
    assert_eq!(se.get("SLGSE_warpin_"), Some(7));
    assert_eq!(se.get("SLGSE_spiritmax_"), Some(8));
    assert_eq!(se.get("SLGSE_destruction01_"), Some(9));
    assert_eq!(se.get("SLGSE_riper_"), Some(17));
    assert_eq!(se.get("SLGSE_supply_"), Some(18));
    assert_eq!(se.get("SLGSE_sparts011_"), Some(19));
    assert_eq!(se.get("SLGSE_sparts021_"), Some(20));
    assert_eq!(se.get("SLGSE_sparts051_"), Some(26));
    assert_eq!(se.get("SLGSE_flying01_"), Some(27));
    assert_eq!(se.get("SLGSE_flying08_"), Some(34));
    assert_eq!(se.get("SLGSE_fire01_"), Some(35));
    assert_eq!(se.get("SLGSE_fire20_"), Some(54));
    assert_eq!(se.get("SLGSE_hit06_"), Some(61));
    assert_eq!(se.get("SLGSE_turret01_"), Some(62));
    assert_eq!(se.get("SLGSE_turret02_"), Some(63));
    assert_eq!(se.get("NOPE"), None);
    assert_eq!(se.symbols_for(17), vec!["SLGSE_riper_"]);
    assert_eq!(
        se.map.values().copied().collect::<BTreeSet<_>>().len(),
        64,
        "编号 0..63 互不相同"
    );

    // ---- EFSm2Nm.tbl：320 个符号 → 编号（非连续，最大 820+）
    let bytes = dat.must("EFSm2Nm.tbl");
    let parsed = SlgTable::parse("EFSm2Nm.tbl", &bytes).expect("EFSm2Nm.tbl 应可解析");
    let SlgTable::Symbols(ef) = parsed else {
        panic!("EFSm2Nm 应分派为 Symbols")
    };
    assert_eq!(ef.section, "EFFECT_Symbol2Number");
    assert_eq!(ef.len(), 320);
    assert_eq!(ef.raw.len(), 320);
    assert!(ef.raw.iter().all(|e| e.name.is_some()), "全部是 named");
    assert_eq!(ef.get("SLG_EFFECT_DESTROY_MiddleExplosion006"), Some(316));
    assert_eq!(ef.get("SLG_EFFECT_DESTROY_MiddleExplosion007"), Some(317));
    assert_eq!(ef.get("SLG_EFFECT_DESTROY_MiddleExplosion008"), Some(318));
    assert_eq!(ef.get("SLG_EFFECT_DESTROY_MiddleExplosion009"), Some(319));
    assert_eq!(ef.get("SLG_EFFECT_THRUSTER_LargeMissile000"), Some(240));
    assert_eq!(ef.get("SLG_EFFECT_THRUSTER_LargeObject000"), Some(200));
    assert_eq!(ef.get("SLG_EFFECT_Barriar_000"), Some(820));
    assert_eq!(ef.get("SLG_EFFECT_HIT_LargeBeam000"), Some(0));
    assert_eq!(ef.get("SLG_EFFECT_MUZZLE_LargeBeam000"), Some(101));
    assert_eq!(ef.get("SLG_EFFECT_SPATTACK_Ready000"), Some(500));
    assert_eq!(ef.get("SLG_EFFECT_DESTROY_MinimumExplosion000"), Some(330));
    assert_eq!(ef.get("SLG_EFFECT_Recovery_000"), Some(650));
    assert_eq!(
        ef.get("SLG_EFFECT_DESTROY_LargeExplosion000"),
        Some(ef.get("SLG_EFFECT_DESTROY_LargeExplosion000").unwrap())
    );
    assert!(ef.get("SLG_EFFECT_DESTROY_LargeExplosion000").is_some());
    assert_eq!(ef.get("NOPE"), None);
    assert_eq!(*ef.map.values().max().unwrap() >= 820, true);
}

// ---------------------------------------------------------------- SLGF_32/16 / RMenu32

#[test]
fn ui_name_tables_golden() {
    let Some(dat) = Dat::open() else { return };

    // 14 段、各段记录数（SLGF_32 与 SLGF_16 相同）
    let slgf_counts: [(&str, usize); 14] = [
        ("Paths", 12),
        ("UnitStatus", 14),
        ("TimeFont", 13),
        ("ShortCut", 64),
        ("MachineInfo", 46),
        ("Cursor", 11),
        ("Font", 11),
        ("MapInfo", 9),
        ("Message", 5),
        ("Console", 27),
        ("SLGTexture", 3),
        ("RMenu", 53),
        ("Radar", 8),
        ("BossMarker", 6),
    ];
    for name in ["SLGF_32.tbl", "SLGF_16.tbl"] {
        let bytes = dat.must(name);
        let parsed = SlgTable::parse(name, &bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let SlgTable::Ui(t) = parsed else {
            panic!("{name} 应分派为 Ui")
        };
        assert_eq!(t.sections.len(), 14, "{name} 段数");
        assert_eq!(t.record_count(), 282, "{name} 记录数");
        let mut names: Vec<&str> = t.section_names();
        names.sort_unstable();
        let mut want_names: Vec<&str> = slgf_counts.iter().map(|(n, _)| *n).collect();
        want_names.sort_unstable();
        assert_eq!(names, want_names, "{name} 段名集合");
        for (sec, n) in slgf_counts {
            assert_eq!(t.count(sec), n, "{name} [{sec}] 记录数");
            assert!(t.section(sec).is_some(), "{name} 缺段 {sec}");
        }
        // 每个 ordinal 记录都能从 raw 取回（个别槽位是空串，属正常）
        for sec in &t.sections {
            for k in sec.entries.keys() {
                assert!(
                    sec.raw_entry(*k).is_some(),
                    "{name} [{}] #{k} raw",
                    sec.name
                );
            }
        }
    }
    let bytes32 = dat.must("SLGF_32.tbl");
    let SlgTable::Ui(t32) = SlgTable::parse("SLGF_32.tbl", &bytes32).unwrap() else {
        unreachable!()
    };
    assert_eq!(t32.get("Paths", 10), Some("Dat\\gadat020.pak+"));
    assert_eq!(t32.get("Paths", 11), Some("Dat\\gadat032.pak+"));
    assert_eq!(t32.get("Paths", 20), Some("Dat\\gadat002.pak+"));
    assert_eq!(t32.get("UnitStatus", 1), Some("Dat\\gadat032.pak+"));
    assert_eq!(t32.get("UnitStatus", 10), Some("pguawin.t32"));
    assert_eq!(t32.get("Font", 2), Some("pgnum0.t32"));
    assert_eq!(t32.get("Font", 11), Some("pgnum9.t32"));
    assert_eq!(t32.get("Console", 2), Some("pgcbase.t32"));
    assert_eq!(t32.get("SLGTexture", 1), Some("Dat\\gadat020.pak+"));
    assert_eq!(t32.get("SLGTexture", 2), Some("beamS.bmp"));
    assert_eq!(t32.get("SLGTexture", 3), Some("beamL.bmp"));
    assert_eq!(t32.get("RMenu", 2), Some("Dat\\gadat002.pak+RMenu32.tbl"));
    assert_eq!(t32.get("RMenu", 5), Some("prwin00.t32"));
    assert_eq!(t32.get("BossMarker", 2), Some("pgmbos1.t32"));
    assert_eq!(t32.get("BossMarker", 3), Some("pgmbos0.t32"));
    assert_eq!(t32.get("Paths", 999), None);
    assert_eq!(t32.get("NOPE", 1), None);

    // SLGF_16 与 SLGF_32 段/键结构相同（值风格不同），计数一致
    let bytes16 = dat.must("SLGF_16.tbl");
    let SlgTable::Ui(t16) = SlgTable::parse("SLGF_16.tbl", &bytes16).unwrap() else {
        unreachable!()
    };
    assert_eq!(t16.record_count(), t32.record_count());
    for (a, b) in t16.sections.iter().zip(t32.sections.iter()) {
        assert_eq!(a.name, b.name);
        assert_eq!(
            a.entries.keys().collect::<Vec<_>>(),
            b.entries.keys().collect::<Vec<_>>()
        );
    }

    // ---- RMenu32.tbl：4 段（Info 26, AutoAct 26, RMenu 106, CommandForAll 56）
    let bytes = dat.must("RMenu32.tbl");
    let parsed = SlgTable::parse("RMenu32.tbl", &bytes).expect("RMenu32.tbl 应可解析");
    let SlgTable::Ui(t) = parsed else {
        panic!("RMenu32 应分派为 Ui")
    };
    assert_eq!(t.sections.len(), 4);
    assert_eq!(t.record_count(), 214);
    let mut names = t.section_names();
    names.sort_unstable();
    assert_eq!(names, ["AutoAct", "CommandForAll", "Info", "RMenu"]);
    assert_eq!(t.count("Info"), 26);
    assert_eq!(t.count("AutoAct"), 26);
    assert_eq!(t.count("RMenu"), 106);
    assert_eq!(t.count("CommandForAll"), 56);
    assert_eq!(t.get("Info", 1), Some("Dat\\gadat032.pak+"));
    assert_eq!(t.get("Info", 2), Some("prwin00.t32"));
    assert_eq!(t.get("Info", 3), Some("prwin01.t32"));
    assert_eq!(t.get("Info", 5), Some("2"));
    assert_eq!(t.get("AutoAct", 5), Some("2"));
    assert_eq!(t.get("RMenu", 5), Some("10"));
    assert_eq!(t.get("CommandForAll", 5), Some("5"));
    assert_eq!(t.get("Info", 999), None);
}

// ---------------------------------------------------------------- 集合入口 + 损坏输入

#[test]
fn slg_tables_collection_loads_all_and_dumps_summary() {
    let Some(dat) = Dat::open() else { return };
    let mut tables = SlgTables::new();

    for m in &MAPS {
        let t = parse_checked(&dat, m.name);
        assert!(matches!(t, SlgTable::Map(_)), "{}", m.name);
        tables.insert_table(m.name, t);
    }
    for (name, _, _) in UNIT_TABLES {
        let t = parse_checked(&dat, name);
        assert!(matches!(t, SlgTable::Unit(_)), "{name}");
        tables.insert_table(name, t);
    }
    let t = parse_checked(&dat, "Wepon1.idx");
    assert!(matches!(t, SlgTable::Weapon(_)));
    tables.insert_table("Wepon1.idx", t);

    // 从 22 张关卡表的 #50..#54 收集全部机师表引用
    let pilot_refs: BTreeSet<String> = MAPS
        .iter()
        .flat_map(|m| tables.map(m.name).unwrap().stage.pilot_tables.iter())
        .filter(|s| !s.is_empty())
        .cloned()
        .collect();
    assert_eq!(pilot_refs.len(), 45);
    for name in &pilot_refs {
        let t = parse_checked(&dat, name);
        assert!(matches!(t, SlgTable::Pilot(_)), "{name}");
        tables.insert_table(name, t);
    }

    for (name, kind) in [
        ("SPAPARAM.tbl", "SpaParam"),
        ("Result.tbl", "Result"),
        ("SLG_SE.tbl", "SlgSe"),
        ("SESm2Nm.tbl", "Symbols"),
        ("EFSm2Nm.tbl", "Symbols"),
        ("SLGF_32.tbl", "Ui"),
        ("SLGF_16.tbl", "Ui"),
        ("RMenu32.tbl", "Ui"),
    ] {
        let t = parse_checked(&dat, name);
        assert_eq!(t.kind(), kind, "{name}");
        tables.insert_table(name, t);
    }

    assert_eq!(tables.len(), 22 + 6 + 1 + 45 + 8, "集合总表数");
    assert_eq!(tables.len(), 82);
    assert_eq!(tables.names().len(), 82);
    assert_eq!(tables.iter().count(), 82);
    assert_eq!(
        tables.record_count(),
        tables.iter().map(|(_, t)| t.record_count()).sum::<usize>()
    );
    assert!(
        tables.record_count() > 30_000,
        "记录总数应包含所有 83 张表: {}",
        tables.record_count()
    );

    // 类型化访问器
    assert_eq!(tables.map("MP01_1_1.TBL").unwrap().stage.title, "ST0111");
    assert_eq!(tables.unit_index("Unit_AW1.idx").unwrap().len(), 12);
    assert_eq!(tables.weapon_table("Wepon1.idx").unwrap().len(), 92);
    assert_eq!(
        tables
            .pilot_table("PA_0111.tbl")
            .unwrap()
            .get("PI1000")
            .unwrap()
            .name,
        "塔克特·麦雅兹"
    );
    assert_eq!(tables.spaparam("SPAPARAM.tbl").unwrap().params.len(), 189);
    assert_eq!(
        tables.result_table("Result.tbl").unwrap().cells[6][5],
        (542, 317)
    );
    assert_eq!(tables.slg_se("SLG_SE.tbl").unwrap().groups.len(), 64);
    assert_eq!(tables.symbols("EFSm2Nm.tbl").unwrap().len(), 320);
    assert_eq!(tables.ui("RMenu32.tbl").unwrap().count("Info"), 26);
    // 用路径形式也能查到（规范化去前缀）
    assert!(tables.get("dat\\gadat002.pak+mp01_1_1.tbl").is_some());
    assert!(tables.get("dat\\gadat000.pak+Result.tbl").is_some());
    assert!(tables.map("Wepon1.idx").is_none(), "类型不符返回 None");
    assert!(
        tables.get("MP06_1_11.TBL").is_none(),
        "缺失的 mp06_1_11 不伪造"
    );

    // dump_summary：头部计数 + 每张表一行 + 明细里包含关键 golden 值
    let dump = tables.dump_summary();
    assert!(
        dump.starts_with("SlgTables { tables=82, records="),
        "{}",
        &dump[..dump.len().min(80)]
    );
    assert!(dump.contains(
        "mp01_1_1.tbl: [Map] records=502 title=\"ST0111\" AW=6 EF=13 MF=0 MO=0 LF=0 scenes=82"
    ));
    assert!(dump.contains("wepon1.idx: [Weapon] records=4524 weapons=92"));
    assert!(dump.contains("unit_aw1.idx: [Unit] records=2616 units=12"));
    assert!(dump.contains("result.tbl: [Result] records=14"));
    assert!(dump.contains("spaparam.tbl: [SpaParam] records=198 PARAMS=189 SLGParamsForXBox=9"));
    assert!(dump.contains("slg_se.tbl: [SlgSe] records=518 groups=64 settings=6"));
    assert!(dump.contains(
        "efsm2nm.tbl: [Symbols] records=320 section=\"EFFECT_Symbol2Number\" symbols=320"
    ));
    assert!(dump.contains("slgf_32.tbl: [Ui] records=282 sections=14"));
    assert!(dump.contains("rmenu32.tbl: [Ui] records=214 sections=4"));
    assert!(dump.contains("全歼敌军舰队"));
    assert!(dump.contains("塔克特·麦雅兹"));
    assert!(dump.contains("ppscr00.rat"));
    assert_eq!(dump, tables.to_string());

    // 再插一次同名表不增加表数
    tables.insert_table("Result.tbl", parse_checked(&dat, "Result.tbl"));
    assert_eq!(tables.len(), 82);
}

#[test]
fn malformed_inputs_and_truncations_never_panic() {
    // 无真实数据也能跑的损坏输入用例
    for name in [
        "mp01_1_1.tbl",
        "Unit_AW1.idx",
        "Wepon1.idx",
        "PA_0111.tbl",
        "SPAPARAM.tbl",
        "Result.tbl",
        "SLG_SE.tbl",
        "SESm2Nm.tbl",
        "EFSm2Nm.tbl",
        "SLGF_32.tbl",
        "RMenu32.tbl",
    ] {
        assert!(SlgTable::parse(name, &[]).is_err(), "{name} empty");
        assert!(SlgTable::parse(name, b"IIDX").is_err(), "{name} short");
        assert!(
            SlgTable::parse(name, b"IIDX\x01\x00\x00\x00").is_err(),
            "{name} truncated header"
        );
        let mut bad = b"IIDX".to_vec();
        bad.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        bad.extend_from_slice(&[0u8; 64]);
        assert!(SlgTable::parse(name, &bad).is_err(), "{name} huge nsec");
    }

    let Some(dat) = Dat::open() else { return };
    for name in [
        "mp01_1_1.tbl",
        "mp03_1_1.tbl",
        "Unit_AW1.idx",
        "Wepon1.idx",
        "PA_0111.tbl",
        "SPAPARAM.tbl",
        "Result.tbl",
        "SLG_SE.tbl",
        "SESm2Nm.tbl",
        "EFSm2Nm.tbl",
        "SLGF_32.tbl",
        "RMenu32.tbl",
    ] {
        let bytes = dat.must(name);
        // 采样截断 + 末尾 64 个逐字节截断：要么 Err，要么（极少数恰好在池尾空串处）Ok，但绝不能 panic
        let mut cuts: Vec<usize> = (0..bytes.len())
            .step_by((bytes.len() / 160).max(1))
            .collect();
        cuts.extend(bytes.len().saturating_sub(64)..bytes.len());
        cuts.sort_unstable();
        cuts.dedup();
        for cut in cuts {
            let _ = SlgTable::parse(name, &bytes[..cut]);
            let _ = SlgTable::parse(name, &bytes[cut..]);
        }
        // 尾部追加垃圾字节不改变解析结果（IIDX 由池长字段定界）
        let mut longer = bytes.clone();
        longer.extend_from_slice(&[0xAA; 16]);
        assert!(
            SlgTable::parse(name, &longer).is_ok(),
            "{name} + trailing garbage 应仍可解析: {:?}",
            SlgTable::parse(name, &longer).err()
        );

        // 破坏魔数：必须报 Iidx 错
        let mut bad = bytes.clone();
        bad[0] = b'X';
        assert!(
            matches!(SlgTable::parse(name, &bad), Err(fmt_slg::SlgError::Iidx(_))),
            "{name} bad magic"
        );
    }
}
