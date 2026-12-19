//! SLG 原版 HUD（`SLGF_32.tbl`）首帧确定项的真实 T32 资源加载（docs/185 §2）。
//!
//! 本模块只负责**只读加载 + 解码**：把文档已确证的首帧元素从 `gadat032` 读出为 RGBA `Surface`，
//! 并保留 T32 头里的首帧坐标/尺寸/priority；绘制在 `render.rs::build_real_hud`（CPU 预乘 alpha
//! blit 到透明 Canvas，沿用单张 640×480 叠层贴图的既有上传路径）。
//!
//! **已接（docs/185 §2.7 的 1–5 确定项）**：`Console` 的 `pgcbase/pgcbt01..07/pgcpad0/pgcpad1`、
//! `TimeFont` 的 `pgtbase + pgtime0..9`、`ShortCut` 的 `pgubar0..5 + pgubt1..6_0`。
//! **未接**：`pgcbt00` 动态显隐、所有 `f/B/L` 焦点/禁用变体、`pgusel/pguem`、`pgured/pgumax`
//! （50 帧 .rat）、`pgsrc30.rat` 源模式切换、雷达 `pgrbase` 滑入/按钮、消息窗 `pgwin/pgfwin`
//! 与文本、动态 UnitStatus（`pguawin/pguaset/pguact` + PrimeObj HP 条）、BossMarker、整屏
//! `pubase.tbm`（MachineInfo）/`pibase.t32`（MapInfo）页、鼠标指针。**不是完整原版 HUD**。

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
    /// `pgcbase` + `pgcbt01..07` + `pgcpad0/1`（静息可见态；f/B/L 变体未加载）。
    pub console: Vec<HudTex>,
    pub time_base: Option<HudTex>,
    /// `pgtime0..9`（数字 0..9；缺项为 None）。
    pub digits: Vec<Option<HudTex>>,
    /// `pgubar0..5`（左列 6 槽底条）。
    pub bars: Vec<HudTex>,
    /// `pgubt1_0..pgubt6_0`（每槽基础图标）。
    pub icons: Vec<HudTex>,
    pub warnings: Vec<String>,
    pub info: String,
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
        }

        let info = format!(
            "真实 HUD（SLGF_32 首帧确定项，docs/185 §2.7 的 1–5）已载入：控制台 {} 张（pgcbase/pgcbt01..07/pgcpad0/1）+ pgtbase {} + pgtime {} 张 + 快捷槽条 {} + 图标 {}；未接 f/B/L 态、pgcbt00、pgusel/pguem、pgured/pgumax(.rat)、pgsrc30.rat、雷达/消息窗/动态 UnitStatus/按钮点击/整屏 pubase/pibase（不是完整原版 HUD）",
            console.len(),
            usize::from(time_base.is_some()),
            digits.iter().filter(|d| d.is_some()).count(),
            bars.len(),
            icons.len()
        );

        Ok(Self {
            console,
            time_base,
            digits,
            bars,
            icons,
            warnings,
            info,
        })
    }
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
        let icon = &hud.icons[0];
        assert_eq!((icon.x, icon.y, icon.surface.width, icon.surface.height), (16, 291, 26, 26));
        assert_eq!((hud.bars[0].x, hud.bars[0].y), (1, 291));
        // 时间数字 13×20，头内 pos=(0,0)，由 render 放到 7 个槽位。
        let d0 = hud.digits[0].as_ref().expect("pgtime0");
        assert_eq!((d0.surface.width, d0.surface.height), (13, 20));
        assert!(hud.warnings.is_empty(), "warnings={:?}", hud.warnings);
    }
}
