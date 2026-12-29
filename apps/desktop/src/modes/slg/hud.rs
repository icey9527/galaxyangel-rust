//! SLG 原版 HUD（`SLGF_32.tbl`）首帧确定项的真实 T32 资源加载（docs/185 §2）。
//!
//! 本模块只负责**只读加载 + 解码**：把文档已确证的首帧元素从 `gadat032` 读出为 RGBA `Surface`，
//! 并保留 T32 头里的首帧坐标/尺寸/priority；绘制在 `render.rs::build_real_hud`（CPU 预乘 alpha
//! blit 到透明 Canvas，沿用单张 640×480 叠层贴图的既有上传路径）。
//!
//! **已接（docs/185 §2.7 的 1–5 确定项）**：`Console` 的 `pgcbase/pgcbt01..07/pgcpad0/pgcpad1`、
//! `TimeFont` 的 `pgtbase + pgtime0..9`、`ShortCut` 的 `pgubar0..5 + pgubt1..6_0`。
//! **docs/190 新增**：焦点态 `f`（`pgcbt02..07f`、`pgcpad0f/1f`、`pgubt1..6_0f`，priority 33026，
//! 尺寸比静息大 1~2px、坐标左上外扩 1px）与手柄按下/拖动常亮态 `L`（`pgcpad0L/1L`，33025）。
//! **docs/197 新增**：ShortCut 每槽燃料/EN 警告 `pguem1`/`pguem2`（ShortCut #5/#6，9×9 @(34,309) prio33280；
//! `Move(...,0,30*i,2)` 相对偏移到 6 槽；条件 `q=unit+548/+544`：`q<1e-4`→em2、`q<0.25`→em1、否则隐）。
//! **docs/198 新增**：`pgusel`（ShortCut #7，10×18 @(42,295) prio33024）——鼠标悬停占用槽时
//! 绝对 `Move` 到 `(42,295+30*i)` 显示；未占用/离出/冻结（`ctx+8856`）时隐藏。
//! **docs/202 新增**：ShortCut 图标 HP 阈值三态 `_1`（中血）/`_2`（低血）/`_2B`（解析失败/失效）
//! 与各自悬停 `_1f`/`_2f`。
//! **docs/204 新增**：Console 底部细条点击折叠态 `pgcbt00`/`pgcbt00f` 与展开态悬停 `pgcbt01f`
//! （`sub_45B290` 的 `+1176/+1228` 状态机；点击底条只折叠/展开 HUD，不是开打命令）。
//! **docs/205 新增**：PrimeObj 三色竖条（当前/光环 HP、燃料、SP；units + halo 字段 + render 实心条）。
//! **docs/206/207 新增**：控制台 `pgcbt02/02f` 相机按钮点击 → `sub_42DA20` cam1↔cam2（复用 C 键）。
//! **docs/208 新增**：`pgured0..5.rat`（低血红色闪烁方块，prio33121）与 `pgumax1..5.rat`（满 SP 绿色方块，
//! prio33153）真 `fmt_rat::Rat` + 真 T32 解码，`rt_rat_scene::plan_frame` 按关键帧插值后 alpha blit。
//! **docs/288 新增**：控制台缩放禁用态 `B`（`pgcbt04B` #27 / `pgcbt05B` #26；`sub_43D840`）。
//! **docs/289 新增**：雷达 `[Radar]` 7 张真 T32 资源（`pgrbase`/`pgrbtn0..2(f)`）与滑入/淡入/淡出/滑出状态机
//! （`sub_46A860`/`sub_46B120`/`sub_46B530`/`sub_46B720`/`sub_46B890`/`sub_46B980`/`sub_46BA10`/`sub_46BA70`/`sub_46BB60`）；
//! 默认构造态 `visible=false`（对应 `sub_46A860` 的 `a4=0` 隐藏打开）。
//! **Round 136–146 新增**：`sub_46BC20`/`sub_46CA90` 雷达纯几何/颜色数学与 `render.rs` 实时绘制接线
//! （展开缩放、量程裁剪、选中闪烁周期、阵营调色板、包围盒三角尺寸限幅、640×480 投影、127 单位上限、
//! 真实相机 target/yaw/pitch、三轴坐标）；默认 `visible=false`，点击 `pgrbtn0` 后滑入展开。
//! **未接**：手柄平移禁用态 `pgcpad0B`（缺 `ctx+8872`/目标选择柄）、`pgsrc30.rat` 源模式切换、
//! 消息窗 `pgwin/pgfwin` 与文本、动态 UnitStatus（`pguawin/pguaset/pguact` + PrimeObj HP 条）、BossMarker、
//! 整屏 `pubase.tbm`（MachineInfo）/`pibase.t32`（MapInfo）页、鼠标指针。**不是完整原版 HUD**。

use crate::assets_source::Assets;

/// 一张已解码的 HUD 贴图 + T32 头里的首帧布局（docs/185 §2：头内 pos 即首帧坐标）。
pub(super) struct HudTex {
    pub name: String,
    pub surface: fmt_image::Surface,
    /// T32 头 `0x0C/0x10`（首帧坐标，640×480 左上原点）。
    pub x: i32,
    pub y: i32,
    /// T32 头 `0x08`（值小先画；docs/185 §2 按 priority 升序）。
    pub priority: u32,
    /// T32 头 `0x04 & 0x02`（加法混合；本批静态 HUD 元素均为 false）。
    pub additive: bool,
}

pub(super) struct SlgHud {
    /// `pgcbase` + `pgcbt01..07` + `pgcpad0/1`（静息可见态）。
    pub console: Vec<HudTex>,
    /// 焦点态 `f`（docs/185 §2.1：焦点/拖动时更大、整体外扩 1px，priority 33026）：
    /// `pgcbt02f..07f`、`pgcpad0f/1f` + ShortCut `pgubt1..6_0f`。缩放禁用态 `B` 在 [`SlgHud::disabled`]；仅 `pgcpad0B` 未接（缺目标选择柄）。
    pub hover: Vec<HudTex>,
    /// 手柄按下/拖动常亮态 `L`（priority 33025，同尺寸同坐标）：`pgcpad0L`、`pgcpad1L`。
    pub pad_pressed: Vec<HudTex>,
    /// 控制台缩放禁用态 `B`（priority 33024，同尺寸同坐标）：`pgcbt04B` (#27)、`pgcbt05B` (#26)。
    /// `pgcpad0B` 依赖未接入的 `ctx+8872`/目标选择柄，暂未加载。
    pub disabled: Vec<HudTex>,
    /// docs/204：展开底条悬停 `pgcbt01f`（Console #6，204×7@(218,473) prio33026）。
    pub bar_expanded_f: Option<HudTex>,
    /// docs/204：折叠底条 `pgcbt00`（Console #3，206×8@(217,472) prio33024）与悬停 `pgcbt00f`（#4，prio33026）。
    pub bar_collapsed: Option<HudTex>,
    pub bar_collapsed_f: Option<HudTex>,
    pub time_base: Option<HudTex>,
    /// `pgtime0..9`（数字 0..9；缺项为 None）。
    pub digits: Vec<Option<HudTex>>,
    /// `pgubar0..5`（左列 6 槽底条）。
    pub bars: Vec<HudTex>,
    /// `pgubt1_0..pgubt6_0`（每槽基础图标）。
    pub icons: Vec<HudTex>,
    /// docs/202：HP 状态图标 `_1`（0.25<r≤0.5）、`_1f`；`_2`（r≤0.25）、`_2f`；`_2B`（解析失败/失效）。
    pub icons_mid: Vec<HudTex>,
    pub icons_mid_f: Vec<HudTex>,
    pub icons_low: Vec<HudTex>,
    pub icons_low_f: Vec<HudTex>,
    pub icons_broken: Vec<HudTex>,
    /// ShortCut #5/#6 `pguem1`/`pguem2`（低燃料警告，9×9 @(34,309) prio33280；docs/197）。
    pub em1: Option<HudTex>,
    pub em2: Option<HudTex>,
    /// ShortCut #7 `pgusel.t32`（占用槽悬停光标，10×18 @(42,295) prio33024；docs/198）。
    pub pgusel: Option<HudTex>,
    /// docs/208：ShortCut `.rat` 闪烁层（真 fmt_rat 解析 + 真 T32）：
    /// `pgured0..5.rat`（30×30 实心红方块，prio33121；HP 比例≤0.25 时显示，`sub_46E940` L76276-82）；
    /// `pgumax1..5.rat`（22×22 实心绿方块，prio33153；槽>0 且 SP≥100 时显示，L76317-29）。
    pub rats_red: Vec<Option<HudRat>>,
    pub rats_green: Vec<Option<HudRat>>,
    /// docs/289：`SLGF_32.tbl` `[Radar]` 7 张真 T32（`sub_46A860`）：
    /// `pgrbase` (#2, 123×127 @517,43 prio32768)、`pgrbtn0/0f` (#3/#4, 9×122 @631,43 prio33024)、
    /// `pgrbtn1/1f` (#5/#6, 8×120 @632,44 prio33024)、`pgrbtn2/2f` (#7/#8, 20×18 @609,151 prio33024)。
    pub radar_base: Option<HudTex>,
    pub radar_btn0: Option<HudTex>,
    pub radar_btn0_f: Option<HudTex>,
    pub radar_btn1: Option<HudTex>,
    pub radar_btn1_f: Option<HudTex>,
    pub radar_btn2: Option<HudTex>,
    pub radar_btn2_f: Option<HudTex>,
    pub warnings: Vec<String>,
    pub info: String,
}

/// docs/208：一张真实 `.rat` 动画（目前用于 HUD 的 pgured/pgumax：单对象、整段 50 tick、fps60）。
pub(super) struct HudRat {
    pub rat: fmt_rat::Rat,
    pub surface: fmt_image::Surface,
}

impl HudRat {
    /// 用 `rt-rat-scene::plan_frame` 按真实关键帧（alpha/stretch/pt 线性插值）算 tick 时刻的四边形。
    /// tick 对 `rat.frame` 取模循环；不可见/空对象返回 None。
    pub(super) fn plan_quad(&self, tick: u32) -> Option<rt_rat_scene::SceneQuad> {
        let obj = self.rat.objects().first()?;
        if self.rat.frame == 0 {
            return None;
        }
        let mut tt = rt_rat_scene::TextureTable::new();
        tt.insert(&obj.name, self.surface.width, self.surface.height);
        let t = tick % self.rat.frame;
        let plan = rt_rat_scene::plan_frame(&self.rat, t, &tt);
        plan.quads.into_iter().find(|q| q.visible)
    }
}

fn load_rat(assets: &Assets, table: &fmt_slg::ui::UiTable, section: &str, key: u32) -> Result<Option<HudRat>, String> {
    let Some(raw) = table.get(section, key) else {
        return Ok(None);
    };
    let name = raw.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("NULL") {
        return Ok(None);
    }
    let bytes = assets.read_path(name).map_err(|e| format!("读不到 {name}：{e}"))?;
    let rat = fmt_rat::Rat::parse(&bytes).map_err(|e| format!("{name} rat 解析失败：{e}"))?;
    let obj = rat.objects().first().ok_or_else(|| format!("{name} 没有对象"))?;
    let tex_bytes = assets.read_path(&obj.name).map_err(|e| format!("读不到 {}：{e}", obj.name))?;
    let surface = fmt_image::Surface::decode(&tex_bytes).map_err(|e| format!("{} 解码失败：{e}", obj.name))?;
    Ok(Some(HudRat { rat, surface }))
}

fn load_tex(
    assets: &Assets,
    table: &fmt_slg::ui::UiTable,
    section: &str,
    key: u32,
) -> Result<Option<HudTex>, String> {
    let Some(raw) = table.get(section, key) else {
        return Ok(None);
    };
    let name = raw.trim();
    if name.is_empty() || name.eq_ignore_ascii_case("NULL") {
        return Ok(None);
    }
    let bytes = assets.read_path(name).map_err(|e| format!("读不到 {name}：{e}"))?;
    let header = fmt_image::Header::parse(&bytes).map_err(|e| format!("{name} 头解析失败：{e}"))?;
    let surface = fmt_image::Surface::decode(&bytes).map_err(|e| format!("{name} 解码失败：{e}"))?;
    Ok(Some(HudTex {
        name: name.to_owned(),
        surface,
        x: header.pos_x,
        y: header.pos_y,
        priority: header.priority,
        additive: header.is_additive(),
    }))
}

impl SlgHud {
    pub(super) fn load_default() -> Result<Self, String> {
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        Self::load(&assets)
    }

    pub(super) fn load(assets: &Assets) -> Result<Self, String> {
        let bytes = assets
            .read_path("SLGF_32.tbl")
            .map_err(|e| format!("读不到 SLGF_32.tbl：{e}"))?;
        let table = fmt_slg::ui::UiTable::parse(&bytes).map_err(|e| format!("解析 SLGF_32.tbl 失败：{e}"))?;
        let mut warnings: Vec<String> = Vec::new();

        // Console：docs/185 §2.1 算出的段内 key；只取初始可见的静息态（a4=1）。
        let console_specs: [(u32, &str); 10] = [
            (2, "pgcbase"),
            (5, "pgcbt01"),
            (7, "pgcbt02"),
            (9, "pgcbt03"),
            (11, "pgcbt04"),
            (13, "pgcbt05"),
            (15, "pgcbt06"),
            (17, "pgcbt07"),
            (19, "pgcpad0"),
            (22, "pgcpad1"),
        ];
        let mut console = Vec::new();
        for (key, label) in console_specs {
            match load_tex(assets, &table, "Console", key) {
                Ok(Some(t)) => console.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [Console] #{key} 缺失（{label}）")),
                Err(e) => warnings.push(format!("{label}：{e}")),
            }
        }
        if console.is_empty() {
            return Err("SLGF_32 控制台贴图一张也没加载成功".to_owned());
        }
        // 焦点态 f（docs/185 §2.1 表；Console #8/#10/#12/#14/#16/#18/#20/#23）与手柄按下态 L（#21/#24）。
        // 全部是真实 T32；缺任一张只 warning 并回退静息态（不致命）。
        let mut hover: Vec<HudTex> = Vec::new();
        let hover_specs: [(u32, &str); 8] = [
            (8, "pgcbt02f"),
            (10, "pgcbt03f"),
            (12, "pgcbt04f"),
            (14, "pgcbt05f"),
            (16, "pgcbt06f"),
            (18, "pgcbt07f"),
            (20, "pgcpad0f"),
            (23, "pgcpad1f"),
        ];
        for (key, label) in hover_specs {
            match load_tex(assets, &table, "Console", key) {
                Ok(Some(t)) => hover.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [Console] #{key} 缺失（{label} 焦点态）")),
                Err(e) => warnings.push(format!("{label}：{e}")),
            }
        }
        let mut pad_pressed: Vec<HudTex> = Vec::new();
        let pressed_specs: [(u32, &str); 2] = [(21, "pgcpad0L"), (24, "pgcpad1L")];
        for (key, label) in pressed_specs {
            match load_tex(assets, &table, "Console", key) {
                Ok(Some(t)) => pad_pressed.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [Console] #{key} 缺失（{label} 按下态）")),
                Err(e) => warnings.push(format!("{label}：{e}")),
            }
        }
        // docs/288：控制台缩放禁用态 B（docs/185 §2.1 / docs/203 §3：Console #26 pgcbt05B、#27 pgcbt04B）。
        let mut disabled: Vec<HudTex> = Vec::new();
        let disabled_specs: [(u32, &str); 2] = [(27, "pgcbt04B"), (26, "pgcbt05B")];
        for (key, label) in disabled_specs {
            match load_tex(assets, &table, "Console", key) {
                Ok(Some(t)) => disabled.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [Console] #{key} 缺失（{label} 禁用态）")),
                Err(e) => warnings.push(format!("{label}：{e}")),
            }
        }
        // docs/204：底部细条两种状态的真 T32（展开悬停 pgcbt01f / 折叠 pgcbt00 + 00f）。
        let mut load_console_opt = |key: u32, label: &str| -> Option<HudTex> {
            match load_tex(assets, &table, "Console", key) {
                Ok(Some(t)) => Some(t),
                Ok(None) => {
                    warnings.push(format!("SLGF_32 [Console] #{key} 缺失（{label}）"));
                    None
                }
                Err(e) => {
                    warnings.push(format!("{label}：{e}"));
                    None
                }
            }
        };
        let bar_expanded_f = load_console_opt(6, "pgcbt01f");
        let bar_collapsed = load_console_opt(3, "pgcbt00");
        let bar_collapsed_f = load_console_opt(4, "pgcbt00f");

        // TimeFont：pgtbase #5；pgtime0..9 #10..#19（头内 pos 为 0,0，实际槽位由 render 设置）。
        let time_base = match load_tex(assets, &table, "TimeFont", 5) {
            Ok(t) => t,
            Err(e) => {
                warnings.push(format!("pgtbase：{e}"));
                None
            }
        };
        let mut digits: Vec<Option<HudTex>> = Vec::with_capacity(10);
        for d in 0..10u32 {
            match load_tex(assets, &table, "TimeFont", 10 + d) {
                Ok(t) => digits.push(t),
                Err(e) => {
                    warnings.push(format!("pgtime{d}：{e}"));
                    digits.push(None);
                }
            }
        }

        // ShortCut：pgubar{i} #(109+10i)；pgubt{i+1}_0 #(100+10i)（i=0..5）。
        let mut bars = Vec::new();
        let mut icons = Vec::new();
        let mut icons_mid: Vec<HudTex> = Vec::new();
        let mut icons_mid_f: Vec<HudTex> = Vec::new();
        let mut icons_low: Vec<HudTex> = Vec::new();
        let mut icons_low_f: Vec<HudTex> = Vec::new();
        let mut icons_broken: Vec<HudTex> = Vec::new();
        for i in 0..6u32 {
            match load_tex(assets, &table, "ShortCut", 109 + 10 * i) {
                Ok(Some(t)) => bars.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [ShortCut] #{} 缺失（pgubar{i}）", 109 + 10 * i)),
                Err(e) => warnings.push(format!("pgubar{i}：{e}")),
            }
            match load_tex(assets, &table, "ShortCut", 100 + 10 * i) {
                Ok(Some(t)) => icons.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [ShortCut] #{} 缺失（pgubt{}_0）", 100 + 10 * i, i + 1)),
                Err(e) => warnings.push(format!("pgubt{}_0：{e}", i + 1)),
            }
            // 图标焦点态 pgubt{i+1}_0f（docs/185 §2.3：#101+10i；priority 33026）。
            match load_tex(assets, &table, "ShortCut", 101 + 10 * i) {
                Ok(Some(t)) => hover.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [ShortCut] #{} 缺失（pgubt{}_0f 焦点态）", 101 + 10 * i, i + 1)),
                Err(e) => warnings.push(format!("pgubt{}_0f：{e}", i + 1)),
            }
            // docs/202：HP 状态真 T32（ShortCut 102+10i..106+10i；key 排列见 docs/185 §2.3 / slgf32_assets.tsv）。
            let mut load_variant = |key: u32, suffix: &str, dst: &mut Vec<HudTex>| match load_tex(assets, &table, "ShortCut", key) {
                Ok(Some(t)) => dst.push(t),
                Ok(None) => warnings.push(format!("SLGF_32 [ShortCut] #{key} 缺失（pgubt{}{suffix}）", i + 1)),
                Err(e) => warnings.push(format!("pgubt{}{suffix}：{e}", i + 1)),
            };
            load_variant(102 + 10 * i, "_1", &mut icons_mid);
            load_variant(103 + 10 * i, "_1f", &mut icons_mid_f);
            load_variant(104 + 10 * i, "_2", &mut icons_low);
            load_variant(105 + 10 * i, "_2f", &mut icons_low_f);
            load_variant(106 + 10 * i, "_2B", &mut icons_broken);
        }
        // ShortCut #5/#6 pguem1/pguem2（docs/185 §1.1/§2.3 资源；docs/197 条件）。
        let mut load_em = |key: u32, label: &str| -> Option<HudTex> {
            match load_tex(assets, &table, "ShortCut", key) {
                Ok(t) => t,
                Err(e) => {
                    warnings.push(format!("{label}：{e}"));
                    None
                }
            }
        };
        let em1 = load_em(5, "pguem1");
        let em2 = load_em(6, "pguem2");
        let pgusel = load_em(7, "pgusel");
        // docs/208：ShortCut .rat 闪烁层（ShortCut #108+10i=pgured0..5；#117+10(slot-1)=pgumax1..5）。
        let mut rats_red: Vec<Option<HudRat>> = Vec::new();
        for i in 0..6u32 {
            match load_rat(assets, &table, "ShortCut", 108 + 10 * i) {
                Ok(t) => rats_red.push(t),
                Err(e) => {
                    warnings.push(format!("pgured{i}：{e}"));
                    rats_red.push(None);
                }
            }
        }
        let mut rats_green: Vec<Option<HudRat>> = vec![None];
        for i in 1..6u32 {
            match load_rat(assets, &table, "ShortCut", 117 + 10 * (i - 1)) {
                Ok(t) => rats_green.push(t),
                Err(e) => {
                    warnings.push(format!("pgumax{i}：{e}"));
                    rats_green.push(None);
                }
            }
        }
        // docs/289：SLGF_32 [Radar] 7 张真 T32（docs/185 §2.4 / sub_46A860 L73451-73473）。
        let mut load_radar = |key: u32, label: &str| -> Option<HudTex> {
            match load_tex(assets, &table, "Radar", key) {
                Ok(Some(t)) => Some(t),
                Ok(None) => {
                    warnings.push(format!("SLGF_32 [Radar] #{key} 缺失（{label}）"));
                    None
                }
                Err(e) => {
                    warnings.push(format!("{label}：{e}"));
                    None
                }
            }
        };
        let radar_base = load_radar(2, "pgrbase");
        let radar_btn0 = load_radar(3, "pgrbtn0");
        let radar_btn0_f = load_radar(4, "pgrbtn0f");
        let radar_btn1 = load_radar(5, "pgrbtn1");
        let radar_btn1_f = load_radar(6, "pgrbtn1f");
        let radar_btn2 = load_radar(7, "pgrbtn2");
        let radar_btn2_f = load_radar(8, "pgrbtn2f");
        let radar_loaded = [
            &radar_base,
            &radar_btn0,
            &radar_btn0_f,
            &radar_btn1,
            &radar_btn1_f,
            &radar_btn2,
            &radar_btn2_f,
        ]
        .iter()
        .filter(|t| t.is_some())
        .count();

        let info = format!(
            "真实 HUD（SLGF_32 首帧确定项，docs/185 §2.7 的 1–5 + docs/187..208/288/289 交互/动态项）已载入：控制台 {} 张（pgcbase/pgcbt01..07/pgcpad0/1）+ pgtbase {} + pgtime {} 张 + 快捷槽条 {} + 图标 {} + 焦点 f {} 张（pgcbt02..07f/pgcpad0f/1f/pgubt1..6_0f）+ 手柄按下 L {} 张（pgcpad0L/1L）+ 缩放禁用 B {} 张（pgcbt04B/05B）+ 雷达 {} 张（pgrbase/pgrbtn0..2(f)）；已接底条折叠 pgcbt00/00f/01f、pguem/pgusel、PrimeObj 三色细条、pgured/pgumax 真 .rat 闪烁层（6+5）、pgcbt02 相机点击、雷达滑入滑出状态机与雷达圆环/单位点实时绘制 sub_46BC20/sub_46CA90；未接 pgcpad0B、pgsrc30.rat、消息窗/动态 UnitStatus、pgcbt03..07 其余按钮动作、整屏 pubase/pibase（不是完整原版 HUD）",
            console.len(),
            usize::from(time_base.is_some()),
            digits.iter().filter(|d| d.is_some()).count(),
            bars.len(),
            icons.len(),
            hover.len(),
            pad_pressed.len(),
            disabled.len(),
            radar_loaded
        );

        Ok(Self {
            console,
            hover,
            pad_pressed,
            disabled,
            bar_expanded_f,
            bar_collapsed,
            bar_collapsed_f,
            time_base,
            digits,
            bars,
            icons,
            icons_mid,
            icons_mid_f,
            icons_low,
            icons_low_f,
            icons_broken,
            em1,
            em2,
            pgusel,
            rats_red,
            rats_green,
            radar_base,
            radar_btn0,
            radar_btn0_f,
            radar_btn1,
            radar_btn1_f,
            radar_btn2,
            radar_btn2_f,
            warnings,
            info,
        })
    }
}

/// docs/288：控制台缩放按钮禁用条件（docs/203 §3 / 伪 C `sub_43D840` L44682/L64387/L64438）。
/// 返回 `(pgcbt04B 拉近禁用, pgcbt05B 拉远禁用)`：
/// - `pgcbt04B`：`(is_cam2 ? 30000.1 : 3.1 * R) > cam_dist`（`R` 无效/缺失时取原版回退 `40.0`）；
/// - `pgcbt05B`：`cam_dist > 129999.0`。
pub(super) fn zoom_disabled_flags(cam_dist: f32, is_cam2: bool, target_radius: Option<f32>) -> (bool, bool) {
    if !cam_dist.is_finite() {
        return (false, false);
    }
    let r = target_radius.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(40.0);
    let zoom_in_limit = if is_cam2 { 30000.1 } else { 3.1 * r };
    (zoom_in_limit > cam_dist, cam_dist > 129999.0)
}

// =========================================================================
// docs/289：SLG 雷达（`pgrbase` / `pgrbtn0..2`）滑入滑出状态机
// 逆向来源：`reverse/ida_pseudo/GA_chs_window.c`
//   - 构造 `sub_46A860` L73374-73547（初始 `this[148]=0`, `this[149]=1`, `a4=0` 隐藏打开）
//   - 待机 `sub_46B120` L73671-73834（点击 `pgrbtn0`/`1` 展开收起；点击 `pgrbtn2` 切模式）
//   - 滑入 `sub_46B530` L73836-73906（x = 640 - sin(π*t*2.5)*123，钳制 ≥517）
//   - 滑出 `sub_46B720` L73908-73964（x = 640 - cos(π*t*2.5)*123，钳制 ≤640）
//   - 淡入 `sub_46B980` L73966-73984 / `sub_46BA10` L73986-74002（alpha = clamp(t*5, 0, 1)）
//   - 淡出 `sub_46BA70` L74004-74040（ring）/ `sub_46BB60` L162747-162779（alt）（alpha = clamp((0.2-t)*5, 0, 1)）
//   - 模式切换交叉淡变 `sub_46B890` L162706-162745（0.2s 内交叉插值 ring/alt）
// 已实现：`sub_46BC20`（L74042–74607）与 `sub_46CA90`（L74608–74922）的叠加层绘制（Round 137–141）。
// =========================================================================

pub(super) const RADAR_SLIDE_S: f32 = 0.2;
pub(super) const RADAR_FADE_S: f32 = 0.2;
pub(super) const RADAR_BASE_OPEN_X: f32 = 517.0;
pub(super) const RADAR_BASE_CLOSED_X: f32 = 640.0;
pub(super) const RADAR_BASE_Y: i32 = 43;
pub(super) const RADAR_SLIDE_SPAN: f32 = 123.0;
const RADAR_PI: f32 = 3.141_592_7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum HudRadarPhase {
    Collapsed,
    SlidingIn { elapsed_s: f32, last_x: f32 },
    FadingIn { elapsed_s: f32 },
    Open,
    /// `sub_46B890`（L162706-162745）：点击 `pgrbtn2` 后 0.2s 交叉淡变 `ring_alpha` / `alt_alpha`。
    SwitchingMode { elapsed_s: f32 },
    FadingOut { elapsed_s: f32 },
    SlidingOut { elapsed_s: f32, last_x: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HudRadarState {
    /// 对应 `sub_46A860` 构造时 `a4=0`（隐藏）直到窗口激活进入 `sub_46B120` 才显示 `pgrbtn0`。
    /// 默认 `false` 以保持既有 10 条 `slg_hud_selftest` 全屏哈希基线不变。
    pub visible: bool,
    pub phase: HudRadarPhase,
    /// `this[149]`：构造初始 `1`（`sub_46A860` L73480）。
    pub alt_mode: bool,
    /// `this[624]`：2D 圆环淡入/淡出系数 0..=1（`sub_46B980` / `sub_46BA70`）。
    pub ring_alpha: f32,
    /// `this[628]`：alt 模式淡入系数 0..=1（`sub_46BA10`）。
    pub alt_alpha: f32,
}

impl Default for HudRadarState {
    fn default() -> Self {
        Self {
            visible: false,
            phase: HudRadarPhase::Collapsed,
            alt_mode: true,
            ring_alpha: 0.0,
            alt_alpha: 0.0,
        }
    }
}

/// `sub_46B530` L73856：`x = 640.0 - sin(3.1415927 * t * 2.5) * 123.0`（钳制 ≥517；`t > 0.2` 已结束滑入返回 517）。
pub(super) fn radar_slide_in_x(t_s: f32) -> f32 {
    if !t_s.is_finite() || t_s <= 0.0 {
        return RADAR_BASE_CLOSED_X;
    }
    let t = t_s.min(RADAR_SLIDE_S);
    let raw = RADAR_BASE_CLOSED_X - (RADAR_PI * t * 2.5).sin() * RADAR_SLIDE_SPAN;
    raw.max(RADAR_BASE_OPEN_X)
}

/// `sub_46B720` L73926：`x = 640.0 - cos(3.1415927 * t * 2.5) * 123.0`（钳制 ≤640；`t > 0.2` 已结束滑出返回 640）。
pub(super) fn radar_slide_out_x(t_s: f32) -> f32 {
    if !t_s.is_finite() || t_s <= 0.0 {
        return RADAR_BASE_OPEN_X;
    }
    let t = t_s.min(RADAR_SLIDE_S);
    let raw = RADAR_BASE_CLOSED_X - (RADAR_PI * t * 2.5).cos() * RADAR_SLIDE_SPAN;
    raw.min(RADAR_BASE_CLOSED_X)
}

/// `sub_46B980` L73972 / `sub_46BA10`：`clamp(t * 5.0, 0.0, 1.0)`。
pub(super) fn radar_fade_in_alpha(t_s: f32) -> f32 {
    if !t_s.is_finite() || t_s <= 0.0 {
        return 0.0;
    }
    (t_s * 5.0).clamp(0.0, 1.0)
}

/// `sub_46BA70` L74013：`clamp((0.2 - t) * 5.0, 0.0, 1.0)`。
pub(super) fn radar_fade_out_alpha(t_s: f32) -> f32 {
    if !t_s.is_finite() {
        return 0.0;
    }
    ((RADAR_FADE_S - t_s) * 5.0).clamp(0.0, 1.0)
}

/// `sub_46B980` L73976 / `sub_46BA70` L74017：`((u32)(alpha * 96.0) << 24) | 0xE0FF`。
pub(super) fn radar_ring_argb(alpha_scale: f32) -> u32 {
    let a = if alpha_scale.is_finite() {
        (alpha_scale.clamp(0.0, 1.0) * 96.0) as u32
    } else {
        0
    };
    (a << 24) | 0x0000_E0FF
}

/// `pgrbtn0`（9×122 @(631,43)）命中盒。
pub(super) fn radar_btn0_at(x: f32, y: f32) -> bool {
    x >= 631.0 && x < 640.0 && y >= 43.0 && y < 165.0
}

/// `pgrbtn1`（8×120 @(632,44)）命中盒。
pub(super) fn radar_btn1_at(x: f32, y: f32) -> bool {
    x >= 632.0 && x < 640.0 && y >= 44.0 && y < 164.0
}

/// `pgrbtn2`（20×18 @(609,151)）命中盒。
pub(super) fn radar_btn2_at(x: f32, y: f32) -> bool {
    x >= 609.0 && x < 629.0 && y >= 151.0 && y < 169.0
}

impl HudRadarState {
    /// 点击 `pgrbtn0`（收起态 → 滑入）或 `pgrbtn1`（展开态 → 淡出再滑出），对应 `sub_46B120` L73734-73775。
    pub(super) fn toggle_panel(&mut self) {
        self.visible = true;
        match self.phase {
            HudRadarPhase::Collapsed => {
                self.phase = HudRadarPhase::SlidingIn {
                    elapsed_s: 0.0,
                    last_x: RADAR_BASE_CLOSED_X,
                };
            }
            HudRadarPhase::Open => {
                self.phase = HudRadarPhase::FadingOut { elapsed_s: 0.0 };
            }
            // 过渡动画中忽略重复点击（原版 this[1289] 已切离 sub_46B120）。
            HudRadarPhase::SlidingIn { .. }
            | HudRadarPhase::FadingIn { .. }
            | HudRadarPhase::SwitchingMode { .. }
            | HudRadarPhase::FadingOut { .. }
            | HudRadarPhase::SlidingOut { .. } => {}
        }
    }

    /// 点击 `pgrbtn2`（仅 `Open` 待机态有效；`sub_46B120` L73784-73819 → `sub_46B890` L162706-162745）。
    pub(super) fn toggle_mode(&mut self) -> bool {
        if self.phase != HudRadarPhase::Open {
            return false;
        }
        self.alt_mode = !self.alt_mode;
        self.phase = HudRadarPhase::SwitchingMode { elapsed_s: 0.0 };
        true
    }

    pub(super) fn advance(&mut self, dt_s: f32) {
        let dt = if dt_s.is_finite() && dt_s > 0.0 { dt_s } else { 0.0 };
        if dt == 0.0 {
            return;
        }
        match self.phase {
            HudRadarPhase::Collapsed | HudRadarPhase::Open => {}
            HudRadarPhase::SlidingIn { elapsed_s, last_x } => {
                let next_t = elapsed_s + dt;
                let next_x = if last_x <= RADAR_BASE_OPEN_X {
                    RADAR_BASE_OPEN_X
                } else {
                    radar_slide_in_x(next_t)
                };
                if next_t > RADAR_SLIDE_S {
                    self.phase = HudRadarPhase::FadingIn { elapsed_s: 0.0 };
                } else {
                    self.phase = HudRadarPhase::SlidingIn {
                        elapsed_s: next_t,
                        last_x: next_x,
                    };
                }
            }
            HudRadarPhase::FadingIn { elapsed_s } => {
                let next_t = elapsed_s + dt;
                let a = radar_fade_in_alpha(next_t);
                if self.alt_mode {
                    self.alt_alpha = a;
                } else {
                    self.ring_alpha = a;
                }
                if next_t > RADAR_FADE_S {
                    if self.alt_mode {
                        self.alt_alpha = 1.0;
                    } else {
                        self.ring_alpha = 1.0;
                    }
                    self.phase = HudRadarPhase::Open;
                } else {
                    self.phase = HudRadarPhase::FadingIn { elapsed_s: next_t };
                }
            }
            HudRadarPhase::SwitchingMode { elapsed_s } => {
                // `sub_46B890` L162714-162744：alt_mode!=0 时 ring 淡出、alt 淡入；反之亦然。
                let next_t = elapsed_s + dt;
                if self.alt_mode {
                    self.ring_alpha = radar_fade_out_alpha(next_t);
                    self.alt_alpha = radar_fade_in_alpha(next_t);
                } else {
                    self.ring_alpha = radar_fade_in_alpha(next_t);
                    self.alt_alpha = radar_fade_out_alpha(next_t);
                }
                if next_t > RADAR_FADE_S {
                    if self.alt_mode {
                        self.ring_alpha = 0.0;
                        self.alt_alpha = 1.0;
                    } else {
                        self.ring_alpha = 1.0;
                        self.alt_alpha = 0.0;
                    }
                    self.phase = HudRadarPhase::Open;
                } else {
                    self.phase = HudRadarPhase::SwitchingMode { elapsed_s: next_t };
                }
            }
            HudRadarPhase::FadingOut { elapsed_s } => {
                // `sub_46B120` L73736-73739：`alt_mode` 走 `sub_46BB60`（L162747-162779），否则走 `sub_46BA70`。
                let next_t = elapsed_s + dt;
                let a = radar_fade_out_alpha(next_t);
                if self.alt_mode {
                    self.alt_alpha = a;
                } else {
                    self.ring_alpha = a;
                }
                if next_t > RADAR_FADE_S {
                    self.ring_alpha = 0.0;
                    self.alt_alpha = 0.0;
                    self.phase = HudRadarPhase::SlidingOut {
                        elapsed_s: 0.0,
                        last_x: RADAR_BASE_OPEN_X,
                    };
                } else {
                    self.phase = HudRadarPhase::FadingOut { elapsed_s: next_t };
                }
            }
            HudRadarPhase::SlidingOut { elapsed_s, last_x } => {
                let next_t = elapsed_s + dt;
                let next_x = if last_x >= RADAR_BASE_CLOSED_X {
                    RADAR_BASE_CLOSED_X
                } else {
                    radar_slide_out_x(next_t)
                };
                if next_t > RADAR_SLIDE_S {
                    self.ring_alpha = 0.0;
                    self.alt_alpha = 0.0;
                    self.phase = HudRadarPhase::Collapsed;
                } else {
                    self.phase = HudRadarPhase::SlidingOut {
                        elapsed_s: next_t,
                        last_x: next_x,
                    };
                }
            }
        }
    }

        /// 返回 `pgrbase` 当前绘制 X 坐标（`None` 表示未打开）。
    pub(super) fn panel_x(&self) -> Option<i32> {
        match self.phase {
            HudRadarPhase::Collapsed => None,
            HudRadarPhase::SlidingIn { last_x, .. } | HudRadarPhase::SlidingOut { last_x, .. } => {
                Some(last_x as i32)
            }
            HudRadarPhase::FadingIn { .. }
            | HudRadarPhase::Open
            | HudRadarPhase::SwitchingMode { .. }
            | HudRadarPhase::FadingOut { .. } => {
                Some(RADAR_BASE_OPEN_X as i32)
            }
        }
    }

    /// `pgrbase` 淡入/淡出透明度 0..=1（`SetEffect(pgrbase, 1/2, 200ms)`）。
    pub(super) fn panel_alpha(&self) -> f32 {
        match self.phase {
            HudRadarPhase::Collapsed => 0.0,
            HudRadarPhase::SlidingIn { elapsed_s, .. } => radar_fade_in_alpha(elapsed_s),
            HudRadarPhase::SlidingOut { elapsed_s, .. } => radar_fade_out_alpha(elapsed_s),
            HudRadarPhase::FadingIn { .. }
            | HudRadarPhase::Open
            | HudRadarPhase::SwitchingMode { .. }
            | HudRadarPhase::FadingOut { .. } => 1.0,
        }
    }
}

/// `sub_46BC20`（`GA_chs_window.c` L74042–74607）雷达 640×480 投影中心与缩放常量。
pub(super) const RADAR_CENTER_X: f32 = 581.0;
pub(super) const RADAR_CENTER_Y: f32 = 98.0;
pub(super) const RADAR_GRID_RADIUS_X: f32 = 74.0;
pub(super) const RADAR_UNIT_RADIUS_X: f32 = 68.0;
pub(super) const RADAR_RADIUS_Y: f32 = 59.0;
pub(super) const RADAR_RING_SEGMENTS: usize = 32;
pub(super) const RADAR_RANGE_MIN: f32 = 10_000.0;
pub(super) const RADAR_RANGE_MAX: f32 = 40_000.0;
pub(super) const RADAR_MAX_UNITS: usize = 127; // `v95 >= 0x17D`（381 顶点 / 3 顶点每单位）
/// `sub_46BC20` XZ 三角扇填充盘色（L74370 起，34 点、半径 100）；填充盘尚未接绘制，
/// 此常量先留作证据锚点（旧半半径自创内环已删，勿再拿它画内环）。
#[allow(dead_code)]
pub(super) const RADAR_RING_RGB: u32 = 0x10_0040;
pub(super) const RADAR_GRID_RGB: u32 = 0x40_00FF;
pub(super) const RADAR_AXIS_RGB: u32 = 0x00_40FF;

/// `sub_46CA90`（`GA_chs_window.c` L74608–74922）2D 俯视小地图常量。
pub(super) const RADAR_2D_CENTER_X: f32 = 578.0; // `526.0 + 52.0`
pub(super) const RADAR_2D_CENTER_Y: f32 = 98.0; // `46.0 + 52.0`
pub(super) const RADAR_2D_HALF_EXTENT: f32 = 52.0;

/// 雷达叠加层单单位输入（`sub_46BC20` / `sub_46CA90` 共用）。
#[derive(Clone, Copy, Debug)]
pub(super) struct RadarUnitMarker {
    pub pos: [f32; 3],
    pub matrix: [f32; 16],
    /// 原版 `byte[unit+12]`（对象 kind，由单位工厂 `sub_431D80` 按 UN 类型码选子类构造时写入；
    /// 见 [`radar_type_hi_from_subtype`]）。雷达按 `type_hi & 0xF0` 选色。
    pub type_hi: u8,
    /// 原版 `word[unit+430]` = UN 类型码（如 `UN1520` → `0x1520`；见 [`radar_subtype_from_un_type`]）。
    pub subtype: u16,
    pub selected: bool,
    /// 模型本地包围盒 X/Z 尺寸（原版 `CMObjMgr::GetBoundaryBox(unit+72)` 的
    /// `(max.x-min.x, max.z-min.z)`；本实现取真实模型顶点本地 AABB，取不到时回退 250×250）。
    pub bbox_dx: f32,
    pub bbox_dz: f32,
}

/// `UN####` → 原版 `word[unit+430]` 类型码（`sub_431CB0`：去前 2 字符后 `%x` 解析）。
/// 解析失败/超出 u16 返回 `None`（调用方回退 0，不造假）。
pub(super) fn radar_subtype_from_un_type(un_type: &str) -> Option<u16> {
    let hex = un_type
        .trim()
        .strip_prefix("UN")
        .or_else(|| un_type.trim().strip_prefix("un"))?;
    u16::from_str_radix(hex, 16).ok()
}

/// UN 类型码 → 原版 `byte[unit+12]` kind（单位工厂 `sub_431D80` L37732–37820 分发 +
/// 各子类构造传参，伪 C 行号见下）。这不是阵营二分：`0x1006..=0x1FFF`（如 UN1520/UN1530
/// 舰船）走 `sub_486AD0` 传 `0x48`，与 `subtype >= 0x1100` 一起在雷达上取绿色而非青色。
/// 工厂不建对象的类型码（`0x4000..=0x7FFF`、`0x9000..` 等）返回 `None`。
pub(super) fn radar_type_hi_from_subtype(subtype: u16) -> Option<u8> {
    match subtype {
        // sub_485A00（0x40，L91593）；0x1001..=0x1005 子类均先调它
        0x1000..=0x1005 => Some(0x40),
        // sub_486AD0（0x48，L92526）：0x1000 类且 > 0x1005
        0x1006..=0x1FFF => Some(0x48),
        // sub_485750（0x50，L91414）：0x2000 类敌 MF
        0x2000..=0x2FFF => Some(0x50),
        // sub_486810（0x60，L92342）/ sub_4862B0（0x70，L91988）：0x3000 类以 0x3500 分界
        0x3000..=0x34FF => Some(0x60),
        0x3500..=0x3FFF => Some(0x70),
        // sub_486560（0x80，L92165）：0x8000 类（3D 雷达链界 <=0x7F 不画，2D <=0x8F 画白点）
        0x8000..=0x8FFF => Some(0x80),
        _ => None,
    }
}

/// 雷达实时绘制输入（由 `SlgScene::radar_overlay_input` 组装，避免 `render.rs` 直读 `scene.units`）。
#[derive(Clone, Debug)]
pub(super) struct RadarOverlayInput {
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_target: [f32; 3],
    pub camera_dist: f32,
    pub map_half_w: f32,
    pub map_half_h: f32,
    pub sweep_y: f32,
    pub time_s: f32,
    pub markers: Vec<RadarUnitMarker>,
}

/// 按相机水平航向 `yaw_rad` 旋转相对 XZ 偏移，使 3D 雷达随相机朝向旋转（对应 `sub_46BC20` L74229–74242 视图矩阵变换）。
pub(super) fn radar_rotate_xz_by_yaw(dx: f32, dz: f32, yaw_rad: f32) -> (f32, f32) {
    let (s, c) = yaw_rad.sin_cos();
    (dx * c - dz * s, dx * s + dz * c)
}

/// 按相机航向 `yaw_rad` 与俯仰 `pitch_rad` 将相对世界坐标 `(dx, dy, dz)` 投影到雷达视图平面 `(vx, vy)`
/// （对应 `sub_46BC20` L74229–74242 去平移视图矩阵变换；基向量与 `docs/182 §4.1` `forward_from_ypr` 一致）。
pub(super) fn radar_project_3d_view(
    dx: f32,
    dy: f32,
    dz: f32,
    yaw_rad: f32,
    pitch_rad: f32,
) -> (f32, f32) {
    let (rx, rz) = radar_rotate_xz_by_yaw(dx, dz, yaw_rad);
    let (sp, cp) = pitch_rad.sin_cos();
    (rx, dy * cp + rz * sp)
}

/// 生成受相机俯仰倾角 `pitch_rad` 影响的 32 段 3D 雷达圆环轮廓点。
pub(super) fn radar_ring_outline_points_3d(
    sx: f32,
    sy: f32,
    pitch_rad: f32,
) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(RADAR_RING_SEGMENTS + 1);
    for i in 0..=RADAR_RING_SEGMENTS {
        let ang = (i as f32) * std::f32::consts::TAU / (RADAR_RING_SEGMENTS as f32);
        let (vx, vy) = radar_project_3d_view(ang.cos(), 0.0, ang.sin(), 0.0, pitch_rad);
        pts.push(radar_project_to_panel(vx, vy, sx, sy, RADAR_GRID_RADIUS_X));
    }
    pts
}

/// 生成受相机航向与俯仰倾角 `(yaw_rad, pitch_rad)` 旋转的三维世界坐标轴 `[X, Y, Z]`
/// （对应 `sub_46BC20` L74267–74302：`(-100..100, 0, 0)` / `(0, -100..100, 0)` / `(0, 0, -100..100)`）。
pub(super) fn radar_axes_3d(
    sx: f32,
    sy: f32,
    yaw_rad: f32,
    pitch_rad: f32,
) -> [((f32, f32), (f32, f32)); 3] {
    let proj = |x: f32, y: f32, z: f32| {
        let (vx, vy) = radar_project_3d_view(x, y, z, yaw_rad, pitch_rad);
        radar_project_to_panel(vx, vy, sx, sy, RADAR_GRID_RADIUS_X)
    };
    [
        (proj(-1.0, 0.0, 0.0), proj(1.0, 0.0, 0.0)),
        (proj(0.0, -1.0, 0.0), proj(0.0, 1.0, 0.0)),
        (proj(0.0, 0.0, -1.0), proj(0.0, 0.0, 1.0)),
    ]
}

/// `sub_46BC20` L74412–74415：3D 雷达球面探测范围判断 `sqrt(dx² + dy² + dz²) < range`。
pub(super) fn radar_in_3d_range(dx: f32, dy: f32, dz: f32, range: f32) -> bool {
    if range <= 0.0 {
        return false;
    }
    dx * dx + dy * dy + dz * dz < range * range
}

/// `sub_46BC20` L74188–74204 & `sub_46CA90` L74676–74689：两阶段 CRT 展开缩放 `(sx, sy)`。
/// 稳态（`steady=true`）固定 `(1.0, 1.0)`；过渡态先横向展开至 1，再纵向展开至 1。
pub(super) fn radar_unfold_scale(alpha: f32, steady: bool) -> (f32, f32) {
    if steady {
        return (1.0, 1.0);
    }
    let a = alpha.clamp(0.0, 1.0);
    if a < 0.5 {
        (a * 2.0, a * 0.25)
    } else {
        (1.0, (a - 0.5) * 1.75 + 0.125)
    }
}

/// `sub_46BC20` L74217–74227：雷达探测半径 = `clamp(camera_dist * 1.5, 10000, 40000)`。
pub(super) fn radar_range_from_camera_dist(camera_dist: f32) -> f32 {
    (camera_dist * 1.5).clamp(RADAR_RANGE_MIN, RADAR_RANGE_MAX)
}

/// `sub_46BC20` L74426–74439：当前选中单位的 0.75s 双斜率闪烁透明度系数 `0..=1`。
pub(super) fn radar_blink_alpha(time_s: f32) -> f32 {
    let t = time_s.rem_euclid(0.75);
    if t < 0.2 {
        (t * 5.0).clamp(0.0, 1.0)
    } else {
        (1.0 - (t - 0.2) * 1.5).clamp(0.0, 1.0)
    }
}

/// `sub_46BC20` L74442–74463：按对象类型高字节高半字节与 `subtype`（`+430`）返回 RGB。
pub(super) fn radar_faction_rgb(type_hi: u8, subtype: u16) -> Option<u32> {
    match type_hi & 0xF0 {
        0x40 if subtype >= 0x1100 => Some(0x00_FF20),
        0x40 => Some(0x00_E0FF),
        0x50 => Some(0xFF_0000),
        0x60 => Some(0xFF_C000),
        0x70 => Some(0x00_FF20),
        _ => None,
    }
}

/// `sub_46BC20` L74482–74500 / L74596–74601：单位三角标记尺寸等比限幅至 `[1000, 4000]`。
pub(super) fn radar_clamp_marker_size(bbox_dx: f32, bbox_dz: f32) -> (f32, f32) {
    let mut w = bbox_dx * 4.0;
    let mut d = bbox_dz * 4.0;
    if w > 4000.0 || d > 4000.0 {
        let s = 4000.0 / w.max(d);
        w *= s;
        d *= s;
    } else if w < 1000.0 || d < 1000.0 {
        let denom = w.max(d);
        if denom > 0.0 {
            let s = 1000.0 / denom;
            w *= s;
            d *= s;
        }
    }
    (w, d)
}

/// `sub_46BC20` L74498–74515：单位局部空间的指示三角形三顶点 `[鼻尖, 右尾, 左尾]`。
/// 输入 `(w, d)` 为 `radar_clamp_marker_size` 限幅后的尺寸（单位：世界坐标）。
pub(super) fn radar_marker_triangle_local(w: f32, d: f32) -> [[f32; 3]; 3] {
    let half_w = w * 0.5;
    let rear_z = -(d * (1.0 / 3.0));
    [
        [0.0, 0.0, d * (2.0 / 3.0)],
        [half_w, 0.0, rear_z],
        [-half_w, 0.0, rear_z],
    ]
}

/// 按行主序 4×4 矩阵的 3×3 旋转分量变换局部向量（对应 `sub_46BC20` L74517 `sub_4A2D84`）。
pub(super) fn radar_transform_vec3_3x3(v: [f32; 3], m: &[f32; 16]) -> [f32; 3] {
    [
        v[0] * m[0] + v[1] * m[4] + v[2] * m[8],
        v[0] * m[1] + v[1] * m[5] + v[2] * m[9],
        v[0] * m[2] + v[1] * m[6] + v[2] * m[10],
    ]
}

/// `sub_46BC20` L74260–74261 / L74321–74322 / L74380–74381：640×480 雷达面板像素投影。
pub(super) fn radar_project_to_panel(
    ndc_x: f32,
    ndc_y: f32,
    sx: f32,
    sy: f32,
    radius_x: f32,
) -> (f32, f32) {
    (
        RADAR_CENTER_X + ndc_x * sx * radius_x,
        RADAR_CENTER_Y - ndc_y * sy * RADAR_RADIUS_Y,
    )
}

/// 生成 32 段雷达圆环外轮廓点（单位圆，含首尾闭合，共 `RADAR_RING_SEGMENTS + 1` 点）。
pub(super) fn radar_ring_outline_points(sx: f32, sy: f32) -> Vec<(f32, f32)> {
    let mut pts = Vec::with_capacity(RADAR_RING_SEGMENTS + 1);
    for i in 0..=RADAR_RING_SEGMENTS {
        let ang = (i as f32) * std::f32::consts::TAU / (RADAR_RING_SEGMENTS as f32);
        pts.push(radar_project_to_panel(ang.cos(), ang.sin(), sx, sy, RADAR_GRID_RADIUS_X));
    }
    pts
}

/// `sub_46CA90` L74803–74824：2D 小地图阵营 RGB（与 3D 雷达 `sub_46BC20` 的青/黄/绿略有差异）。
/// `type_hi & 0xF0 == 0x80` 仅在对象旗标含 `0x100`（`special_flag`）时显示白色。
pub(super) fn radar_2d_faction_rgb(type_hi: u8, subtype: u16, special_flag: bool) -> Option<u32> {
    match type_hi & 0xF0 {
        0x40 if subtype >= 0x1100 => Some(0x00_FF40),
        0x40 => Some(0x00_80FF),
        0x50 => Some(0xFF_0000),
        0x60 => Some(0xFF_FF00),
        0x70 => Some(0x00_FF40),
        0x80 if special_flag => Some(0xFF_FFFF),
        _ => None,
    }
}

/// `sub_46CA90` L74705–74713 / L74833–74837：2D 小地图世界坐标 → 640×480 像素投影。
pub(super) fn radar_2d_project_to_panel(
    world_x: f32,
    world_z: f32,
    map_w: f32,
    map_h: f32,
    sx: f32,
    sy: f32,
) -> (f32, f32) {
    let hx = (map_w * 0.5).max(1e-3);
    let hz = (map_h * 0.5).max(1e-3);
    (
        RADAR_2D_CENTER_X + (world_x / hx) * RADAR_2D_HALF_EXTENT * sx,
        RADAR_2D_CENTER_Y - (world_z / hz) * RADAR_2D_HALF_EXTENT * sy,
    )
}

/// `sub_46CA90` L74900–74908：2D 小地图扫描线左右端点（`sweep_y` 为归一化 `this+636`）。
pub(super) fn radar_2d_sweep_line(sx: f32, sy: f32, sweep_y: f32) -> ((f32, f32), (f32, f32)) {
    let y = RADAR_2D_CENTER_Y + RADAR_2D_HALF_EXTENT * sy * sweep_y;
    let dx = RADAR_2D_HALF_EXTENT * sx;
    ((RADAR_2D_CENTER_X - dx, y), (RADAR_2D_CENTER_X + dx, y))
}

/// 每槽低燃料/EN 警告等级（docs/185 §2.3 的 `pguem1/pguem2`；子代理核对伪 C
/// `sub_46E2C0` 区段 L76242-76313）：`q = unit+548 / unit+544`（当前燃料 / 最大燃料），
/// `q < 1e-4` → em2，`q < 0.25` → em1，否则不显示。`+544<=0` 的除零情形 mp01 不存在，直接不显示。
pub(super) fn fuel_warning_level(fuel: i64, max_fuel: i64) -> Option<u8> {
    if max_fuel <= 0 || fuel < 0 {
        return None;
    }
    let q = fuel as f64 / max_fuel as f64;
    if q < 1e-4 {
        Some(2)
    } else if q < 0.25 {
        Some(1)
    } else {
        None
    }
}

/// 快捷槽图标 HP 三态（HUD 子代理核对伪 C `sub_46E940` L76251-76461）：
/// `r = unit+540 / unit+536`（当前 HP / 最大 HP；本实现 `Unit.hp / Unit.max_hp`）：
/// `r > 0.5` → 0（`_0`）；`0.25 < r ≤ 0.5` → 1（`_1` 中血）；`r ≤ 0.25` → 2（`_2` 低血）；
/// 解析失败（对象不存在/最大 HP≤0）→ 3（`_2B` 失效）。悬停时 0/1/2 分别用 `_0f/_1f/_2f`。
pub(super) fn hp_icon_state(hp: i64, max_hp: i64) -> u8 {
    if max_hp <= 0 || hp < 0 {
        return 3;
    }
    let r = hp as f64 / max_hp as f64;
    if r > 0.5 {
        0
    } else if r > 0.25 {
        1
    } else {
        2
    }
}

/// docs/209：`.rat` 闪烁层显示条件（`sub_46E940` L76262-76335），返回 `(pgured低血红闪, pgumax满SP绿闪)`：
/// - 红 `pgured{i}`：占用槽 `HP/maxHP ≤ 0.25`（按 IEEE double 除法：`max_hp<0` 或 `max_hp=0,hp>0` → ±∞，
///   `0/0` → NaN 比较为 false 不红；阵亡 `hp=0,max_hp>0` → 0≤0.25 显示。docs/213 修正 docs/209 的 max_hp=0 按 0 处理）；
/// - 绿 `pgumax{i}`：仅 `slot>0`（槽0 无 pgumax0）且 `SP ≥ 100`；
/// - `slot≥6` 一律不显示。
pub(super) fn rat_visibility(slot: usize, hp: i64, max_hp: i64, sp: i64) -> (bool, bool) {
    if slot >= 6 {
        return (false, false);
    }
    // docs/213：原版 `sub_46E940` L76266 是 double 除法 `r = hp / max_hp` 再与 0.25 比较；
    // max_hp==0 时 C 的 +inf/-inf/NaN 语义必须保留（_2B 失效槽 max_hp=0、hp>0 → +inf → 不红）。
    let ratio = if max_hp > 0 {
        hp as f64 / max_hp as f64
    } else if hp > 0 {
        f64::INFINITY
    } else if hp < 0 {
        f64::NEG_INFINITY
    } else {
        f64::NAN
    };
    (ratio <= 0.25, slot > 0 && sp >= 100)
}

/// docs/205：ShortCut 左列 PrimeObj 细条输入（原版 `sub_46FBC0` L76650-76831）：
/// 单位当前 hp/max_hp/fuel/max_fuel/sp 与三条 HUD 光环条计数 `+844/+848/+852`
/// （本实现 `Unit.halo_hp/halo_fuel/halo_sp`，初始=当前值，每 tick 向当前值按 `(diff*dt*4)` 衰减）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SlotBarInput {
    pub hp: i64,
    pub max_hp: i64,
    pub halo_hp: i64,
    pub fuel: i64,
    pub max_fuel: i64,
    pub halo_fuel: i64,
    pub sp: i64,
    pub halo_sp: i64,
}

/// 一根 2px 宽实心竖条：像素列 `x..x+2`、行 `top..bottom`（bottom 不含）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PrimeBar {
    pub x: i32,
    pub top: i32,
    pub bottom: i32,
}

/// 槽 i 的竖条底边（模板常量 y=312/342/372/402/432/462；每槽 +30，docs/205）。
pub(super) const SLOT_BAR_BOTTOMS: [i32; 6] = [312, 342, 372, 402, 432, 462];

/// 由比例 r 与槽底 Y 生成 2px 宽竖条：原版矩形 y∈[Y−20r, Y]，D3D 像素中心填充 →
/// 可见整数行 top..Y（top = ceil(Y−20r−0.5)）。r≤0 或非有限值不画。
fn prime_bar(x: i32, base_y: i32, ratio: f32) -> Option<PrimeBar> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return None;
    }
    let top = ((base_y as f32) - 20.0 * ratio - 0.5).ceil() as i32;
    if top >= base_y {
        return None;
    }
    Some(PrimeBar { x, top, bottom: base_y })
}

/// docs/205：`sub_46FBC0` L76650-76831 的每槽 6 根 PrimeObj 竖条（黄 3 + 红 3），
/// 槽 0 不画第 3 根（x=12，原版 `if (this+1496+4*i) && (v120 != 12184)` 的门控）。
/// - 黄（prio 33026，`0xFFFFFF00`）：x=2 当前 HP/maxHP；x=7 光环 hp `+844`/maxHP；x=12 当前 SP `+556`×0.01。
/// - 红（prio 33025，`0xFFFF0000`）：x=2 当前燃料/maxFuel；x=7 光环燃料 `+848`/maxFuel；x=12 光环 SP `+852`×0.01。
/// 返回 `(yellow, red)`；分母≤0 的项不画（原版比值按 0 处理）。
pub(super) fn prime_bars_for_slot(slot: usize, u: &SlotBarInput) -> (Vec<PrimeBar>, Vec<PrimeBar>) {
    if slot >= 6 {
        return (Vec::new(), Vec::new());
    }
    let base_y = SLOT_BAR_BOTTOMS[slot];
    let hp_r = if u.max_hp > 0 { u.hp as f32 / u.max_hp as f32 } else { 0.0 };
    let halo_hp_r = if u.max_hp > 0 { u.halo_hp as f32 / u.max_hp as f32 } else { 0.0 };
    let fuel_r = if u.max_fuel > 0 { u.fuel as f32 / u.max_fuel as f32 } else { 0.0 };
    let halo_fuel_r = if u.max_fuel > 0 { u.halo_fuel as f32 / u.max_fuel as f32 } else { 0.0 };
    let sp_r = u.sp as f32 * 0.01;
    let halo_sp_r = u.halo_sp as f32 * 0.01;
    let mut yellow = Vec::new();
    let mut red = Vec::new();
    if let Some(b) = prime_bar(2, base_y, hp_r) { yellow.push(b); }
    if let Some(b) = prime_bar(7, base_y, halo_hp_r) { yellow.push(b); }
    if slot > 0 {
        if let Some(b) = prime_bar(12, base_y, sp_r) { yellow.push(b); }
    }
    if let Some(b) = prime_bar(2, base_y, fuel_r) { red.push(b); }
    if let Some(b) = prime_bar(7, base_y, halo_fuel_r) { red.push(b); }
    if slot > 0 {
        if let Some(b) = prime_bar(12, base_y, halo_sp_r) { red.push(b); }
    }
    (yellow, red)
}

/// 把 M1 的剩余秒数换算成 docs/185 §2.2 的 7 个数字槽（`000:00.00` = 分分分:秒秒.厘秒厘秒）。
/// 公式：百分钟=⌊t/6000⌋、十分钟=⌊t/600⌋%10、分钟个位=⌊(t%600)/60⌋、秒十位=⌊(t%60)/10⌋、
/// 秒个位=t%10、十分位=⌊frac*10⌋、百分位=⌊(frac-十分位*0.1)*100⌋。这里用厘秒整数避免浮点误差。
pub(super) fn time_digits_for(seconds: f32) -> [usize; 7] {
    let cs = (seconds.max(0.0) as f64 * 100.0).floor() as i64;
    let cs = cs.max(0);
    let minutes = cs / 6000; // 完整分钟
    let secs = (cs / 100) % 60;
    let centis = cs % 100;
    [
        ((minutes / 100) % 10) as usize,
        ((minutes / 10) % 10) as usize,
        (minutes % 10) as usize,
        (secs / 10) as usize,
        (secs % 10) as usize,
        (centis / 10) as usize,
        (centis % 10) as usize,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_digits_formula_matches_docs_185() {
        assert_eq!(time_digits_for(900.0), [0, 1, 5, 0, 0, 0, 0]); // 015:00.00 = 15 分钟
        assert_eq!(time_digits_for(53.0 * 60.0 + 12.5), [0, 5, 3, 1, 2, 5, 0]); // 053:12.50
        // 非精确二进制小数按厘秒向下取整（与 docs/185 的 frac*10 / (frac-..)*100 公式一致）。
        let d = time_digits_for(53.0 * 60.0 + 12.46);
        assert!(d == [0, 5, 3, 1, 2, 4, 5] || d == [0, 5, 3, 1, 2, 4, 6], "d={d:?}");
    }

    #[test]
    fn real_slgf32_first_frame_textures_load() {
        let hud = SlgHud::load_default().expect("SLGF_32 首帧 HUD 资源加载");
        assert_eq!(hud.console.len(), 10, "warnings={:?}", hud.warnings);
        let base = hud.console.iter().find(|t| t.name == "pgcbase.t32").expect("pgcbase");
        assert_eq!((base.x, base.y, base.surface.width, base.surface.height, base.priority), (217, 433, 206, 47, 32768));
        assert_eq!(hud.digits.iter().filter(|d| d.is_some()).count(), 10);
        assert!(hud.time_base.as_ref().is_some_and(|t| (t.x, t.y) == (486, 13)));
        assert_eq!(hud.bars.len(), 6);
        assert_eq!(hud.icons.len(), 6);
        // docs/190：焦点 f 14 张（Console 8 + ShortCut 6）与手柄按下 L 2 张（真实 T32，无 warning）。
        assert_eq!(hud.hover.len(), 14, "warnings={:?}", hud.warnings);
        assert_eq!(hud.pad_pressed.len(), 2);
        // docs/204：底条折叠/展开 f 态真 T32（不加入 hover，保持既有静息/焦点计数）。
        let b01f = hud.bar_expanded_f.as_ref().expect("pgcbt01f");
        assert_eq!((b01f.name.as_str(), b01f.x, b01f.y, b01f.surface.width, b01f.surface.height, b01f.priority), ("pgcbt01f.t32", 218, 473, 204, 7, 33026));
        let b00 = hud.bar_collapsed.as_ref().expect("pgcbt00");
        assert_eq!((b00.name.as_str(), b00.x, b00.y, b00.surface.width, b00.surface.height, b00.priority), ("pgcbt00.t32", 217, 472, 206, 8, 33024));
        let b00f = hud.bar_collapsed_f.as_ref().expect("pgcbt00f");
        assert_eq!((b00f.name.as_str(), b00f.x, b00f.y, b00f.surface.width, b00f.surface.height, b00f.priority), ("pgcbt00f.t32", 217, 472, 206, 8, 33026));
        // docs/197：pguem1/pguem2 真实 T32（ShortCut #5/#6，9×9 @34,309 prio33280）。
        let em1 = hud.em1.as_ref().expect("pguem1");
        let em2 = hud.em2.as_ref().expect("pguem2");
        for t in [em1, em2] {
            assert_eq!((t.x, t.y, t.surface.width, t.surface.height, t.priority), (34, 309, 9, 9, 33280));
        }
        assert_eq!(hud.em1.as_ref().unwrap().name, "pguem1.t32");
        assert_eq!(hud.em2.as_ref().unwrap().name, "pguem2.t32");
        // docs/198：pgusel.t32（ShortCut #7，10×18 @42,295 prio33024）。
        let sel = hud.pgusel.as_ref().expect("pgusel");
        assert_eq!((sel.x, sel.y, sel.surface.width, sel.surface.height, sel.priority), (42, 295, 10, 18, 33024));
        assert_eq!(sel.name, "pgusel.t32");
        let b2f = hud.hover.iter().find(|t| t.name == "pgcbt02f.t32").expect("pgcbt02f");
        assert_eq!((b2f.x, b2f.y, b2f.surface.width, b2f.surface.height, b2f.priority), (221, 449, 22, 22, 33026));
        let p1f = hud.hover.iter().find(|t| t.name == "pgcpad1f.t32").expect("pgcpad1f");
        assert_eq!((p1f.x, p1f.y, p1f.surface.width, p1f.surface.height, p1f.priority), (269, 433, 39, 39, 33026));
        let p0l = hud.pad_pressed.iter().find(|t| t.name == "pgcpad0L.t32").expect("pgcpad0L");
        assert_eq!((p0l.x, p0l.y, p0l.surface.width, p0l.surface.height, p0l.priority), (333, 434, 37, 37, 33025));
        let i1f = hud.hover.iter().find(|t| t.name == "pgubt1_0f.t32").expect("pgubt1_0f");
        assert_eq!((i1f.x, i1f.y, i1f.priority), (16, 291, 33026));
        let icon = &hud.icons[0];
        assert_eq!((icon.x, icon.y, icon.surface.width, icon.surface.height), (16, 291, 26, 26));
        assert_eq!((hud.bars[0].x, hud.bars[0].y), (1, 291));
        // docs/202：HP 三态 + f + 失效 _2B 真 T32（每槽 5 张额外变体；槽0 名称/布局）。
        for v in [&hud.icons_mid, &hud.icons_mid_f, &hud.icons_low, &hud.icons_low_f, &hud.icons_broken] {
            assert_eq!(v.len(), 6, "warnings={:?}", hud.warnings);
            assert_eq!((v[0].x, v[0].y, v[0].surface.width, v[0].surface.height), (16, 291, 26, 26));
        }
        assert_eq!(hud.icons_mid[0].name, "pgubt1_1.t32");
        assert_eq!(hud.icons_mid_f[0].name, "pgubt1_1f.t32");
        assert_eq!(hud.icons_low[0].name, "pgubt1_2.t32");
        assert_eq!(hud.icons_low_f[0].name, "pgubt1_2f.t32");
        assert_eq!(hud.icons_broken[0].name, "pgubt1_2B.t32");
        assert_eq!(hud.icons_mid[0].priority, 33024);
        assert_eq!(hud.icons_mid_f[0].priority, 33026);
        // 时间数字 13×20，头内 pos=(0,0)，由 render 放到 7 个槽位。
        let d0 = hud.digits[0].as_ref().expect("pgtime0");
        assert_eq!((d0.surface.width, d0.surface.height), (13, 20));
        assert!(hud.warnings.is_empty(), "warnings={:?}", hud.warnings);
    }

    #[test]
    fn fuel_warning_thresholds_match_pguem_evidence() {
        assert_eq!(fuel_warning_level(0, 10000), Some(2), "空燃料→em2");
        assert_eq!(fuel_warning_level(1, 30000), Some(2), "1/30000≈3.33e-5 < 1e-4→em2");
        assert_eq!(fuel_warning_level(3, 30000), Some(1), "3/30000=1e-4 不 <1e-4 但 <0.25→em1");
        assert_eq!(fuel_warning_level(2499, 10000), Some(1), "0.2499<0.25→em1");
        assert_eq!(fuel_warning_level(2500, 10000), None, "0.25 边界→隐");
        assert_eq!(fuel_warning_level(10000, 10000), None, "满燃料→隐");
        assert_eq!(fuel_warning_level(8400, 10000), None, "beamtest 84%→隐");
        assert_eq!(fuel_warning_level(5, 0), None, "最大燃料 0 不显示（避免除零）");
    }

    #[test]
    fn hp_icon_state_thresholds_match_sub_46e940() {
        assert_eq!(hp_icon_state(30000, 30000), 0, "满血→_0");
        assert_eq!(hp_icon_state(15001, 30000), 0, "r>0.5→_0");
        assert_eq!(hp_icon_state(15000, 30000), 1, "r=0.5→_1（0.25<r≤0.5）");
        assert_eq!(hp_icon_state(7501, 30000), 1, "r=0.25003→_1");
        assert_eq!(hp_icon_state(7500, 30000), 2, "r=0.25→_2（r≤0.25）");
        assert_eq!(hp_icon_state(0, 30000), 2, "HP 0→_2");
        assert_eq!(hp_icon_state(100, 0), 3, "最大 HP 0→_2B");
        assert_eq!(hp_icon_state(-1, 30000), 3, "负 HP/异常→_2B");
    }

    #[test]
    fn prime_bars_follow_sub_46fbc0_geometry_and_ratios() {
        let u = SlotBarInput {
            hp: 3500,
            max_hp: 7000,
            halo_hp: 7000,
            fuel: 1000,
            max_fuel: 2000,
            halo_fuel: 2000,
            sp: 100,
            halo_sp: 100,
        };
        // 槽0 底边 312，不画第3根（x=12）。
        let (yellow, red) = prime_bars_for_slot(0, &u);
        assert_eq!(yellow, vec![
            PrimeBar { x: 2, top: 302, bottom: 312 }, // HP 50%：312-10=302
            PrimeBar { x: 7, top: 292, bottom: 312 }, // 光环HP 100%：312-20=292
        ]);
        assert_eq!(red, vec![
            PrimeBar { x: 2, top: 302, bottom: 312 }, // 燃料 50%
            PrimeBar { x: 7, top: 292, bottom: 312 }, // 光环燃料 100%
        ]);
        // 槽1 底边 342，有第3根：黄=当前 SP×0.01、红=光环 SP×0.01。
        let (yellow, red) = prime_bars_for_slot(1, &u);
        assert_eq!(yellow, vec![
            PrimeBar { x: 2, top: 332, bottom: 342 },
            PrimeBar { x: 7, top: 322, bottom: 342 },
            PrimeBar { x: 12, top: 322, bottom: 342 },
        ]);
        assert_eq!(red, vec![
            PrimeBar { x: 2, top: 332, bottom: 342 },
            PrimeBar { x: 7, top: 322, bottom: 342 },
            PrimeBar { x: 12, top: 322, bottom: 342 },
        ]);
        // 槽5 底边 462；零值不画（分母0/无单位/阵亡 HP=0）；光环可高于当前（不封顶）。
        let zero = SlotBarInput { hp: 0, max_hp: 0, halo_hp: 0, fuel: 0, max_fuel: 0, halo_fuel: 0, sp: 0, halo_sp: 0 };
        assert_eq!(prime_bars_for_slot(5, &zero), (Vec::new(), Vec::new()));
        let hi = SlotBarInput { hp: 0, max_hp: 7000, halo_hp: 14000, fuel: 0, max_fuel: 0, halo_fuel: 0, sp: 0, halo_sp: 0 };
        let (yellow, _) = prime_bars_for_slot(5, &hi);
        assert_eq!(yellow, vec![PrimeBar { x: 7, top: 422, bottom: 462 }], "光环HP 200% → 462-40=422");
        assert_eq!(prime_bars_for_slot(6, &u), (Vec::new(), Vec::new()), "超过 6 槽不画");
    }

    #[test]
    fn real_pgured_pgumax_rats_load_and_plan_from_real_keyframes() {
        let assets = Assets::open_default().expect("Assets::open_default");
        let hud = SlgHud::load(&assets).expect("SlgHud::load");
        assert_eq!(hud.rats_red.len(), 6);
        assert_eq!(hud.rats_green.len(), 6);
        assert!(hud.rats_green[0].is_none(), "槽0 无 pgumax0");
        for i in 0..6usize {
            let r = hud.rats_red[i].as_ref().unwrap_or_else(|| panic!("pgured{i} 必须从真 .rat 载入"));
            assert_eq!(r.rat.priority, 33121, "pgured{i} priority");
            assert_eq!(r.rat.frame, 50, "pgured{i} frame=50");
            assert_eq!(r.rat.fps, 60);
            assert_eq!((r.surface.width, r.surface.height), (30, 30), "pgured{i} 引用真 pgured.t32 30×30");
            assert!(r.rat.objects()[0].name.eq_ignore_ascii_case("pgured.t32"));
            assert!(r.plan_quad(0).is_none(), "t=0 alpha00 不可见");
            let q = r.plan_quad(28).expect("t=28 alphaFF 可见");
            assert_eq!(q.alpha, 255);
            assert!(q.dest.w >= 28 && q.dest.w <= 30 && q.dest.h == q.dest.w, "t28 stretch97%×30≈29: {:?}", q.dest);
            assert!(q.dest.x >= 13 && q.dest.x <= 15 && q.dest.y >= 288 + 30 * i as i32 && q.dest.y <= 290 + 30 * i as i32, "pt=(14,{})：{:?}", 289 + 30 * i, q.dest);
        }
        for i in 1..6usize {
            let r = hud.rats_green[i].as_ref().unwrap_or_else(|| panic!("pgumax{i} 必须从真 .rat 载入"));
            assert_eq!(r.rat.priority, 33153, "pgumax{i} priority");
            assert_eq!((r.surface.width, r.surface.height), (22, 22));
            assert!(r.rat.objects()[0].name.eq_ignore_ascii_case("pgumax.t32"));
            assert!(r.plan_quad(0).is_none(), "t=0 alpha00 不可见");
            let q = r.plan_quad(28).expect("t=28 alphaFF 可见");
            assert_eq!(q.alpha, 255);
            assert_eq!((q.dest.w, q.dest.h), (22, 22), "pgumax stretch100%");
            assert_eq!((q.dest.x, q.dest.y), (18, 323 + 30 * (i as i32 - 1)), "pt=(18,{})", 323 + 30 * (i - 1));
        }
    }

    #[test]
    fn rat_visibility_matches_sub_46e940_thresholds_and_slot0_rule() {
        // 红：HP/maxHP ≤ 0.25（含 0.25 边界与阵亡 0）；>0.25 不红。
        assert_eq!(rat_visibility(0, 1750, 7000, 0), (true, false), "0.25 → 红");
        assert_eq!(rat_visibility(0, 1751, 7000, 0), (false, false), "0.25014 → 不红");
        assert_eq!(rat_visibility(0, 3500, 7000, 0), (false, false), "0.5 → 不红（_1 中血）");
        assert_eq!(rat_visibility(2, 0, 12000, 0), (true, false), "阵亡 HP=0 → 红闪（原版 r=0≤0.25）");
        // docs/213 修正：max_hp=0,hp>0 → +inf → 不红（_2B 失效槽不应叠红闪）；0/0 → NaN → 不红。
        assert_eq!(rat_visibility(2, 30000, 0, 0), (false, false), "max_hp=0,hp>0 → +inf → 不红");
        assert_eq!(rat_visibility(2, 0, 0, 0), (false, false), "0/0 → NaN → 不红");
        assert_eq!(rat_visibility(3, 7000, 7000, 100), (false, true), "HP 满不红，SP=100 → 绿");
        assert_eq!(rat_visibility(1, 5000, 5000, 99), (false, false), "SP=99 → 不绿");
        assert_eq!(rat_visibility(0, 7000, 7000, 100), (false, false), "槽0 无 pgumax0 → 永不绿");
        assert_eq!(rat_visibility(6, 0, 100, 100), (false, false), "超过 6 槽不显示");
        assert_eq!(rat_visibility(1, 1000, 5000, 100), (true, true), "低血 + 满SP 可同时触发（绿盖红）");
        // docs/215：负 HP 的 C 语义（-1/100 = -0.01 ≤0.25 → 红；-1/0 = -inf ≤0.25 → 红）。
        assert_eq!(rat_visibility(3, -1, 100, 0), (true, false), "负HP/正max → 负比值≤0.25 → 红");
        assert_eq!(rat_visibility(3, -1, 0, 0), (true, false), "负HP/max=0 → -inf → 红");
        // SP 恰为 100 且槽>0 才绿；大 SP 仍绿；负 SP 不绿。
        assert_eq!(rat_visibility(5, 5000, 5000, 150), (false, true), "SP=150 → 绿");
        assert_eq!(rat_visibility(5, 5000, 5000, -1), (false, false), "SP=-1 → 不绿");
    }

    #[test]
    fn real_rat_plan_phase_locks_alpha_keyframes_and_50_tick_loop_wrap() {
        let assets = Assets::open_default().expect("Assets::open_default");
        let hud = SlgHud::load(&assets).expect("SlgHud::load");
        let red = hud.rats_red[0].as_ref().expect("pgured0");
        // pgured keys: t0/7 alpha00, t28 alphaFF, t42 alphaFF, t50 alpha00；tick 对 frame=50 取模。
        for t in 0..=7 {
            assert!(red.plan_quad(t).is_none(), "pgured t={t} 在 0..7 应 alpha0 不可见");
        }
        let q28 = red.plan_quad(28).expect("t28 可见");
        assert_eq!(q28.alpha, 255, "pgured t28 alphaFF");
        let q42 = red.plan_quad(42).expect("t42 可见");
        assert_eq!(q42.alpha, 255, "pgured t42 alphaFF");
        assert!(q42.dest.w > q28.dest.w, "stretch 97→106：t42 比 t28 更大 ({:?} vs {:?})", q42.dest, q28.dest);
        let q49 = red.plan_quad(49).expect("t49 仍在 42→50 淡出中");
        assert!(q49.alpha > 0 && q49.alpha <= 40, "t49 接近透明但非 0：alpha={}", q49.alpha);
        assert!(red.plan_quad(50).is_none(), "t50 取模回 t0 → alpha0");
        assert_eq!(red.plan_quad(56).map(|q| q.alpha), None, "t56%=6 alpha0");
        let q78 = red.plan_quad(78).expect("78%50=28 可见");
        assert_eq!(q78.alpha, 255);
        // pgumax keys: t0/7 alpha00, t28 FF, t42 FF（无 t50 key）→ t42..49 保持 FF；t50 取模回 alpha0。
        let green = hud.rats_green[1].as_ref().expect("pgumax1");
        for t in 0..=7 {
            assert!(green.plan_quad(t).is_none(), "pgumax t={t} 应 alpha0");
        }
        let g28 = green.plan_quad(28).expect("t28 可见");
        assert_eq!(g28.alpha, 255);
        let g49 = green.plan_quad(49).expect("t49 保持末键 alphaFF");
        assert_eq!(g49.alpha, 255, "pgumax t42 后无 50 键，末键保持 FF");
        assert_eq!((g49.dest.w, g49.dest.h), (22, 22), "pgumax stretch100 恒定");
        assert!(green.plan_quad(50).is_none(), "t50 回到 t0 alpha0");
    }

    #[test]
    fn zoom_disabled_flags_match_sub_43d840_thresholds() {
        // cam1 默认无效半径回退 40.0 → 阈值 3.1 * 40.0 = 124.0
        assert_eq!(zoom_disabled_flags(123.9, false, None), (true, false));
        assert_eq!(zoom_disabled_flags(124.0, false, None), (false, false));
        // cam1 传入有效目标半径 R=100 → 阈值 310.0
        assert_eq!(zoom_disabled_flags(309.9, false, Some(100.0)), (true, false));
        assert_eq!(zoom_disabled_flags(310.0, false, Some(100.0)), (false, false));
        // cam2 固定阈值 30000.1（忽略 R）
        assert_eq!(zoom_disabled_flags(30000.0, true, Some(100.0)), (true, false));
        assert_eq!(zoom_disabled_flags(30000.1, true, Some(100.0)), (false, false));
        // pgcbt05B：> 129999.0
        assert_eq!(zoom_disabled_flags(129999.0, false, None), (false, false));
        assert_eq!(zoom_disabled_flags(129999.5, false, None), (false, true));
        assert_eq!(zoom_disabled_flags(130000.0, true, None), (false, true));
        // 非有限距离不禁用
        assert_eq!(zoom_disabled_flags(f32::NAN, false, None), (false, false));
    }

    #[test]
    fn console_zoom_disabled_textures_load_from_slgf32() {
        let assets = Assets::open_default().expect("Assets::open_default");
        let hud = SlgHud::load(&assets).expect("SlgHud::load");
        assert!(hud.disabled.iter().any(|t| t.name == "pgcbt04B.t32"), "应载入 pgcbt04B.t32");
        assert!(hud.disabled.iter().any(|t| t.name == "pgcbt05B.t32"), "应载入 pgcbt05B.t32");
    }

    #[test]
    fn radar_textures_load_from_slgf32() {
        let hud = SlgHud::load_default().expect("SlgHud::load_default");
        let base = hud.radar_base.as_ref().expect("pgrbase");
        assert_eq!((base.name.as_str(), base.x, base.y, base.surface.width, base.surface.height, base.priority), ("pgrbase.t32", 517, 43, 123, 127, 32768));
        let b0 = hud.radar_btn0.as_ref().expect("pgrbtn0");
        assert_eq!((b0.name.as_str(), b0.x, b0.y, b0.surface.width, b0.surface.height, b0.priority), ("pgrbtn0.t32", 631, 43, 9, 122, 33024));
        let b0f = hud.radar_btn0_f.as_ref().expect("pgrbtn0f");
        assert_eq!((b0f.name.as_str(), b0f.x, b0f.y), ("pgrbtn0f.t32", 631, 43));
        let b1 = hud.radar_btn1.as_ref().expect("pgrbtn1");
        assert_eq!((b1.name.as_str(), b1.x, b1.y, b1.surface.width, b1.surface.height, b1.priority), ("pgrbtn1.t32", 632, 44, 8, 120, 33024));
        let b1f = hud.radar_btn1_f.as_ref().expect("pgrbtn1f");
        assert_eq!((b1f.name.as_str(), b1f.x, b1f.y), ("pgrbtn1f.t32", 632, 44));
        let b2 = hud.radar_btn2.as_ref().expect("pgrbtn2");
        assert_eq!((b2.name.as_str(), b2.x, b2.y, b2.surface.width, b2.surface.height, b2.priority), ("pgrbtn2.t32", 609, 151, 20, 18, 33024));
        let b2f = hud.radar_btn2_f.as_ref().expect("pgrbtn2f");
        assert_eq!((b2f.name.as_str(), b2f.x, b2f.y), ("pgrbtn2f.t32", 609, 151));
    }

    #[test]
    fn radar_slide_and_fade_curves_match_ida() {
        assert!((radar_slide_in_x(0.0) - 640.0).abs() < 1e-3);
        assert!((radar_slide_in_x(0.1) - (640.0 - std::f32::consts::FRAC_1_SQRT_2 * 123.0)).abs() < 0.01);
        assert!((radar_slide_in_x(0.2) - 517.0).abs() < 1e-3);
        assert!((radar_slide_in_x(0.25) - 517.0).abs() < 1e-3);

        assert!((radar_slide_out_x(0.0) - 517.0).abs() < 1e-3);
        assert!((radar_slide_out_x(0.1) - (640.0 - std::f32::consts::FRAC_1_SQRT_2 * 123.0)).abs() < 0.01);
        assert!((radar_slide_out_x(0.2) - 640.0).abs() < 1e-3);
        assert!((radar_slide_out_x(0.25) - 640.0).abs() < 1e-3);

        assert_eq!(radar_fade_in_alpha(0.0), 0.0);
        assert!((radar_fade_in_alpha(0.1) - 0.5).abs() < 1e-5);
        assert_eq!(radar_fade_in_alpha(0.2), 1.0);
        assert_eq!(radar_fade_in_alpha(0.5), 1.0);

        assert_eq!(radar_fade_out_alpha(0.0), 1.0);
        assert!((radar_fade_out_alpha(0.1) - 0.5).abs() < 1e-5);
        assert_eq!(radar_fade_out_alpha(0.2), 0.0);
        assert_eq!(radar_fade_out_alpha(0.5), 0.0);

        assert_eq!(radar_ring_argb(0.0), 0x0000_E0FF);
        assert_eq!(radar_ring_argb(1.0), 0x6000_E0FF);
    }

    #[test]
    fn radar_state_machine_full_cycle() {
        let mut r = HudRadarState::default();
        assert!(!r.visible);
        assert_eq!(r.phase, HudRadarPhase::Collapsed);
        assert!(r.alt_mode);
        assert_eq!(r.panel_x(), None);

        // Collapsed -> SlidingIn
        r.toggle_panel();
        assert!(r.visible);
        assert!(matches!(r.phase, HudRadarPhase::SlidingIn { .. }));
        assert!(!r.toggle_mode(), "过渡态不应响应 pgrbtn2");
        r.advance(0.1);
        let mid_x = r.panel_x().expect("滑入中应有 panel_x");
        assert!(mid_x > 517 && mid_x < 640, "mid_x={mid_x}");
        r.advance(0.11); // > 0.2s -> FadingIn
        assert!(matches!(r.phase, HudRadarPhase::FadingIn { .. }));
        assert_eq!(r.panel_x(), Some(517));

        // FadingIn -> Open
        r.advance(0.21);
        assert_eq!(r.phase, HudRadarPhase::Open);
        assert_eq!(r.alt_alpha, 1.0);
        assert_eq!(r.panel_alpha(), 1.0);

        // Open -> toggle mode (alt_mode: true -> false) via sub_46B890 crossfade
        assert!(r.toggle_mode());
        assert!(!r.alt_mode);
        assert!(matches!(r.phase, HudRadarPhase::SwitchingMode { .. }));
        r.advance(0.1);
        assert!((r.ring_alpha - 0.5).abs() < 1e-5);
        assert!((r.alt_alpha - 0.5).abs() < 1e-5);
        r.advance(0.11); // > 0.2s -> Open with ring=1, alt=0
        assert_eq!(r.phase, HudRadarPhase::Open);
        assert_eq!(r.ring_alpha, 1.0);
        assert_eq!(r.alt_alpha, 0.0);

        // Open -> FadingOut (sub_46BA70) -> SlidingOut -> Collapsed
        r.toggle_panel();
        assert!(matches!(r.phase, HudRadarPhase::FadingOut { .. }));
        r.advance(0.21);
        assert!(matches!(r.phase, HudRadarPhase::SlidingOut { .. }));
        assert_eq!(r.ring_alpha, 0.0);
        r.advance(0.1);
        let out_x = r.panel_x().expect("滑出中应有 panel_x");
        assert!(out_x > 517 && out_x < 640, "out_x={out_x}");
        r.advance(0.11);
        assert_eq!(r.phase, HudRadarPhase::Collapsed);
        assert_eq!(r.panel_x(), None);
    }

    #[test]
    fn radar_sub_46bc20_math_matches_ida() {
        // CRT 两阶段展开曲线（sub_46BC20 L74188-74204）
        assert_eq!(radar_unfold_scale(0.0, true), (1.0, 1.0));
        assert_eq!(radar_unfold_scale(0.25, false), (0.5, 0.0625));
        assert_eq!(radar_unfold_scale(0.5, false), (1.0, 0.125));
        assert_eq!(radar_unfold_scale(1.0, false), (1.0, 1.0));

        // 探测半径限幅（L74217-74227）
        assert_eq!(radar_range_from_camera_dist(2000.0), 10_000.0);
        assert_eq!(radar_range_from_camera_dist(12_000.0), 18_000.0);
        assert_eq!(radar_range_from_camera_dist(50_000.0), 40_000.0);

        // 选中单位 0.75s 闪烁曲线（L74426-74439）
        assert!((radar_blink_alpha(0.0) - 0.0).abs() < 1e-5);
        assert!((radar_blink_alpha(0.1) - 0.5).abs() < 1e-5);
        assert!((radar_blink_alpha(0.2) - 1.0).abs() < 1e-5);
        assert!((radar_blink_alpha(0.4) - 0.7).abs() < 1e-5);

        // 阵营调色板（L74442-74463）
        assert_eq!(radar_faction_rgb(0x40, 0x0100), Some(0x00_E0FF));
        assert_eq!(radar_faction_rgb(0x40, 0x1100), Some(0x00_FF20));
        assert_eq!(radar_faction_rgb(0x52, 0), Some(0xFF_0000));
        assert_eq!(radar_faction_rgb(0x60, 0), Some(0xFF_C000));
        assert_eq!(radar_faction_rgb(0x70, 0), Some(0x00_FF20));
        assert_eq!(radar_faction_rgb(0x10, 0), None);

        // 三角标记尺寸等比限幅（L74482-74500）
        assert_eq!(radar_clamp_marker_size(2000.0, 1000.0), (4000.0, 2000.0));
        assert_eq!(radar_clamp_marker_size(100.0, 50.0), (1000.0, 500.0));
        assert_eq!(radar_clamp_marker_size(500.0, 500.0), (2000.0, 2000.0));

        // 单位局部空间三角顶点（L74498-74515）
        let tri = radar_marker_triangle_local(1000.0, 3000.0);
        assert_eq!(tri[0], [0.0, 0.0, 2000.0]);
        assert_eq!(tri[1], [500.0, 0.0, -1000.0]);
        assert_eq!(tri[2], [-500.0, 0.0, -1000.0]);

        // 行主序 3×3 旋转（L74517 sub_4A2D84）：单位矩阵与绕 Y 轴 90°
        let id = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            10.0, 20.0, 30.0, 1.0,
        ];
        assert_eq!(radar_transform_vec3_3x3([1.0, 2.0, 3.0], &id), [1.0, 2.0, 3.0]);
        let rot_y90 = [
            0.0, 0.0, -1.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            1.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        assert_eq!(radar_transform_vec3_3x3([0.0, 0.0, 2.0], &rot_y90), [2.0, 0.0, 0.0]);

        // 32 段圆环投影（L74380-74381）
        let ring = radar_ring_outline_points(1.0, 1.0);
        assert_eq!(ring.len(), 33);
        assert!((ring[0].0 - (581.0 + 74.0)).abs() < 1e-4);
        assert!((ring[0].1 - 98.0).abs() < 1e-4);
        assert!((ring[8].0 - 581.0).abs() < 1e-4);
        assert!((ring[8].1 - (98.0 - 59.0)).abs() < 1e-4);
        assert_eq!(RADAR_MAX_UNITS, 127);

        // 3D 球面探测范围判断（L74412-74415）
        assert!(radar_in_3d_range(6000.0, 0.0, 6000.0, 10_000.0));
        assert!(!radar_in_3d_range(6000.0, 6000.0, 6000.0, 10_000.0));

        // 3D 三轴坐标投影（L74267-74302）
        let axes_top = radar_axes_3d(1.0, 1.0, 0.0, std::f32::consts::FRAC_PI_2);
        assert!((axes_top[0].0.0 - (581.0 - 74.0)).abs() < 1e-4);
        assert!((axes_top[0].1.0 - (581.0 + 74.0)).abs() < 1e-4);
        assert!((axes_top[1].0.1 - 98.0).abs() < 1e-4); // 正俯视下 Y 轴缩为中心点
        assert!((axes_top[2].1.1 - (98.0 - 59.0)).abs() < 1e-4);
        let axes_side = radar_axes_3d(1.0, 1.0, std::f32::consts::FRAC_PI_2, 0.0);
        assert!((axes_side[1].0.1 - (98.0 + 59.0)).abs() < 1e-4); // 平视下 Y 轴竖直展开
        assert!((axes_side[1].1.1 - (98.0 - 59.0)).abs() < 1e-4);
        assert!((axes_side[2].0.0 - (581.0 + 74.0)).abs() < 1e-4); // yaw=90° 时 Z 轴转到水平
        assert!(!radar_in_3d_range(0.0, 10_000.0, 0.0, 10_000.0));
        assert!(!radar_in_3d_range(0.0, 0.0, 0.0, 0.0));
    }

    #[test]
    fn radar_subtype_and_type_hi_derive_from_un_code_not_faction() {
        // word[unit+430]：UN 字符串去前缀后十六进制（sub_431CB0）
        assert_eq!(radar_subtype_from_un_type("UN1001"), Some(0x1001));
        assert_eq!(radar_subtype_from_un_type("UN1520"), Some(0x1520));
        assert_eq!(radar_subtype_from_un_type("UN2107"), Some(0x2107));
        assert_eq!(radar_subtype_from_un_type("MU101"), None);
        assert_eq!(radar_subtype_from_un_type("UNZZZZ"), None);
        // byte[unit+12]：工厂 sub_431D80 分发（舰船 UN1520/1530 不是 0x40 青色，而是 0x48+>=0x1100 绿色）
        assert_eq!(radar_type_hi_from_subtype(0x1001), Some(0x40));
        assert_eq!(radar_type_hi_from_subtype(0x1005), Some(0x40));
        assert_eq!(radar_type_hi_from_subtype(0x1006), Some(0x48));
        assert_eq!(radar_type_hi_from_subtype(0x1520), Some(0x48));
        assert_eq!(radar_type_hi_from_subtype(0x2107), Some(0x50));
        assert_eq!(radar_type_hi_from_subtype(0x34FF), Some(0x60));
        assert_eq!(radar_type_hi_from_subtype(0x3500), Some(0x70));
        assert_eq!(radar_type_hi_from_subtype(0x8000), Some(0x80));
        assert_eq!(radar_type_hi_from_subtype(0x4000), None);
        assert_eq!(radar_type_hi_from_subtype(0x0000), None);
        // 组合：默认局 AW 舰船绿、AW 战机青、EF 红
        assert_eq!(radar_faction_rgb(0x48, 0x1520), Some(0x00_FF20));
        assert_eq!(radar_faction_rgb(0x40, 0x1002), Some(0x00_E0FF));
        assert_eq!(radar_faction_rgb(0x50, 0x2107), Some(0xFF_0000));
    }

    #[test]
    fn radar_sub_46ca90_math_matches_ida() {
        // 2D 小地图阵营调色板（sub_46CA90 L74803-74824）
        assert_eq!(radar_2d_faction_rgb(0x40, 0x0100, false), Some(0x00_80FF));
        assert_eq!(radar_2d_faction_rgb(0x40, 0x1100, false), Some(0x00_FF40));
        assert_eq!(radar_2d_faction_rgb(0x50, 0, false), Some(0xFF_0000));
        assert_eq!(radar_2d_faction_rgb(0x60, 0, false), Some(0xFF_FF00));
        assert_eq!(radar_2d_faction_rgb(0x70, 0, false), Some(0x00_FF40));
        assert_eq!(radar_2d_faction_rgb(0x80, 0, false), None);
        assert_eq!(radar_2d_faction_rgb(0x80, 0, true), Some(0xFF_FFFF));

        // 2D 世界坐标投影（L74705-74713）
        assert_eq!(radar_2d_project_to_panel(0.0, 0.0, 1000.0, 1000.0, 1.0, 1.0), (578.0, 98.0));
        assert_eq!(radar_2d_project_to_panel(500.0, 500.0, 1000.0, 1000.0, 1.0, 1.0), (630.0, 46.0));
        assert_eq!(radar_2d_project_to_panel(-500.0, -500.0, 1000.0, 1000.0, 0.5, 0.5), (552.0, 124.0));

        // 扫描线端点（L74900-74908）
        assert_eq!(radar_2d_sweep_line(1.0, 1.0, -1.0), ((526.0, 46.0), (630.0, 46.0)));
        assert_eq!(radar_2d_sweep_line(1.0, 1.0, 0.0), ((526.0, 98.0), (630.0, 98.0)));

        // 相机航向旋转（3D 雷达随 yaw 旋转）
        let (rx0, rz0) = radar_rotate_xz_by_yaw(1.0, 0.0, 0.0);
        assert!((rx0 - 1.0).abs() < 1e-5 && rz0.abs() < 1e-5);
        let (rx90, rz90) = radar_rotate_xz_by_yaw(1.0, 0.0, std::f32::consts::FRAC_PI_2);
        assert!(rx90.abs() < 1e-5 && (rz90 - 1.0).abs() < 1e-5);

        // 相机俯仰倾角投影（Round 144：pitch=0 看水平，pitch=π/2 正俯视）
        let (vx_h, vy_h) = radar_project_3d_view(0.0, 5.0, 10.0, 0.0, 0.0);
        assert!(vx_h.abs() < 1e-5 && (vy_h - 5.0).abs() < 1e-5);
        let (vx_top, vy_top) = radar_project_3d_view(0.0, 5.0, 10.0, 0.0, std::f32::consts::FRAC_PI_2);
        assert!(vx_top.abs() < 1e-5 && (vy_top - 10.0).abs() < 1e-5);
        let ring_flat = radar_ring_outline_points_3d(1.0, 1.0, 0.0);
        assert!((ring_flat[8].1 - 98.0).abs() < 1e-4, "pitch=0 时圆环压扁到中心线 Y=98");
    }
}
