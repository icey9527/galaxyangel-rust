//! SLG 结算画面（director type 3，`slg_result`）的 **M1 最小真实数据接入**（docs/175 §0/§4/§9、docs/176）。
//!
//! 原版 ctor `0x418E40`（0x24B）/ Init `0x418F40` / Update `0x4127F0` / Render `0x413620` /
//! OnKeyDown `0x419F20` / OnMsg `0x419E20`：读 `P+0xCC98` 的 196B 结果块（SoA）+ `P+0x2DC` 的
//! 6×48B 记录 + `P+0x27C` 的 92B blob，按 `Result.tbl` 的 7 行×6 列坐标画 `ppscr00.rat` 底与数字。
//! ESC / 按钮 350 → 退场（主 rat `SetEffect(2)`）→ 请求 type 1 回 ADV。
//!
//! # M1 做了什么（真实数据，非样例）
//!
//! * **结果数字**：`start()` 把三份真实输入投影成 8×6 最终显示串（[`project_cells`]）：
//!   `col0..3 = arrC/arrD/arrE/arrF[i]`（击坠数/战斗评价/额外得分/得分）；
//!   `col4/col5 = records[i-1].dword11 / dword10`（仅行 1..=5；行 0、6 恒 0）；
//!   `arrA[i]==0` → 整行画短横线（`sub_419480`）；每列位宽 2/6/6/6/3/7 + `min(v, 10^n−1)` 钳位；
//!   TOTAL c0..c3 = ΣarrC..F（7 行，含 `arrA==0` 的行——原版 `sub_419B10` 不看 `arrA`），
//!   c4 = `blob.dword21`（`P+720`）+ Σ`records[0..5].dword11`，
//!   c5 = `blob.dword19`（`P+712`）+ Σ`records[0..5].dword10`（只用前 5 条，第 6 条原版不读）。
//! * **坐标**：`Result.tbl`（`fmt_slg::ResultTable`）的 `cells[7][6]` 与 `total[6]` 原样使用。
//! * **底图**：`Result.tbl` 的 `RESULT` 键（`ppscr00.rat`）真实解析，贴图名 / `.prm` 来自 `.rat` 本身；
//!   `rt_rat_scene::plan_frame_dual_with_prm` 按资源头 priority 升序出四边形（与 `adv::rat_layer`
//!   同一套合成层），`.prm` 走 `SpriteDraw::solid`（含加法混合位）。
//! * **数字**：`Result.tbl` 的 `NUM_S` 模板（`ppnums%1d.t32`，真实 8×15 白色数字）+ `HYPHEN`
//!   （`pphyp.t32`，8×15 白色短横线）逐字符一个 sprite；从右向左对齐（前导空格 = 原版不建对象）。
//! * **时间轴**：`.rat` 的 `fade_in`（69）/`fade_out`（118）双播放头最小等价：入场淡入到 `fade_in`
//!   冻结；退场（ESC / 任意点击 → 原版 ESC 或按钮 350）从 `fade_in` 走到 `fade_out` 后隐藏；
//!   退场期间 `busy()==true`，走完 `is_done()==true`、`busy()==false`。
//! * **提示**：底部一条 `SLG M1 结算占位 · slg_result` + `ESC / 点击：返回`（系统字体光栅化；
//!   字体缺失时安静跳过，不影响数字）。
//!
//! # M1 占位 / 未做（**不是 1:1**）
//!
//! * 原版 `NUM_R`（红，`ppnumr`）/`NUM_Y`（黄，`ppnumy`）三套字型按 `style` 选择：M1 全部用
//!   **NUM_S 白**（= `arrB` 全 0 时原版 style 0 的结果；`SlgScene` 的 M1 回写正是如此）。
//!   `arrB[i]==arrA[i]` 的 style 2（黄，且该行 `arrD..arrF` 清零、不计入总分）**没有实现**；
//!   本模块不读 `soa.arr_b`（M1 占位，`SlgScene` 置 0）。
//! * 原版数字对象在 `CGMan` 里随主 rat 淡入；M1 数字层在入场期即不透明显示，退场开始时立即隐藏
//!   （隐藏行对象同 `sub_419CC0`），不逐位做淡入淡出。
//! * 原版 ESC 需「已显示过」（`this[5]&1`）且按钮 350 有命中区域；M1 简化为任意时刻 ESC / 任意点击。
//! * 未接：按钮 350 的 `ppbtnf.t32` 焦点态、按 350 的 SE（`PlaySysSE`）、`app+8 = 3` 的 stage 写入
//!   （由宿主负责）、`\Exit` 回 ADV 的请求（由宿主 `is_done()` 后交回）。
//! * `.tan` 对象：`ppscr00.rat` 真数据没有；若别的 `.rat` 带 `.tan`，`start()` 直接 `Err`（不画错）。
//! * 3D 太空战 / 真机截图验收不在本文件范围（M1 无游戏进程）。

use std::collections::BTreeMap;
use std::sync::Arc;

use fmt_slg::ResultTable;
use rt_gfx::input::InputEvent;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;
use crate::modes::slg::SlgResultSoa;
use crate::tex_cache::CachedImage;

/// 类别行数（艾尔西欧鲁 / 幸运星 / 功夫战机 / 戏法大师 / 快感扳机 / 收获者 / 其他）。
pub(crate) const DATA_ROWS: usize = 7;
/// 列数（击坠数 / 战斗评价 / 额外得分 / 得分 / 累积击坠 / 累计得分）。
pub(crate) const COLS: usize = 6;
/// `display_cells()` 行数 = 7 数据行 + TOTAL。
pub(crate) const DISPLAY_ROWS: usize = 8;
/// 每列位宽（docs/175 §0/§4：`sub_4194E0` 的 2/6/6/6/3/7）。
pub(crate) const COL_WIDTHS: [usize; COLS] = [2, 6, 6, 6, 3, 7];
/// 每列上限 `10^n − 1`（`sub_4194E0` 20222-20256 的钳位）。
pub(crate) const COL_LIMITS: [i64; COLS] = [99, 999_999, 999_999, 999_999, 999, 9_999_999];
/// 空行 / 负值 / 禁用行的占位串（屏幕上是 `pphyp.t32`，每列最右一格一个）。
pub(crate) const HYPHEN: &str = "-";

/// M1 提示文字层的两行（底部左侧；不遮 `Result.tbl` 的 y=125..383 数字区）。
const HINT_LINE_1: &str = "SLG M1 结算占位 · slg_result";
const HINT_LINE_2: &str = "ESC / 点击：返回";
const HINT_W: u32 = 640;
const HINT_H: u32 = 56;
const HINT_Y: f32 = 422.0;
/// 提示层 GPU 缓存 key（`@` 前缀不会撞真实贴图名）。
const HINT_KEY: &str = "@slg-result-m1-hint";

/// 从结果块 / 记录 / blob 的字节里取第 `j` 个 little-endian dword。
fn le_dword(bytes: &[u8], j: usize) -> u32 {
    let o = j * 4;
    u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]])
}

/// 单个单元格的最终显示串（`sub_4193A0` / `sub_4194E0` 的数值部分）。
///
/// 原版值按 **有符号 32 位**处理：`< 0` → 画短横线（`sub_4193A0` 19997-19998、
/// TOTAL 的「不钳下界」同义）；否则钳到 `10^n − 1`，再右对齐到列宽（前导空格）。
fn format_cell(col: usize, raw: u32) -> String {
    let v = raw as i32;
    if v < 0 {
        return HYPHEN.to_string();
    }
    let clamped = i64::from(v).min(COL_LIMITS[col]) as u32;
    format!("{:>width$}", clamped, width = COL_WIDTHS[col])
}

/// 把三份真实输入投影成 8×6 的最终显示串 —— `display_cells()` / `summary()` / `sprites()`
/// 的**唯一真源**（同一份数据既用于断言也用于绘制）。
///
/// * 行 `i`（0..7）：`count` 之外或 `arrA[i]==0` → 整行 [`HYPHEN`]；否则
///   `[arrC[i], arrD[i], arrE[i], arrF[i], rec11, rec10]`。
/// * 累积两列只对行 1..=5 取 `records[i-1]` 的 dword11 / dword10（`sub_419B10` 第二循环
///   `min(count,5)`；真档第 6 条恒 0 且原版不读）。行 0、6 恒 0。
/// * TOTAL 行（下标 [`DATA_ROWS`]）：c0..c3 = 7 行 `arrC..F` 的 32 位回绕和；
///   c4 = `blob.dword21` + Σ`records[0..5].dword11`；c5 = `blob.dword19` + Σ`records[0..5].dword10`。
///   TOTAL 不看 `arrA`；值为负（按 i32）画短横线。
pub(crate) fn project_cells(
    soa: &SlgResultSoa,
    records: &[[u8; 48]; 6],
    blob: &[u8; 92],
) -> [[String; COLS]; DISPLAY_ROWS] {
    let mut out: [[String; COLS]; DISPLAY_ROWS] =
        std::array::from_fn(|_| std::array::from_fn(|_| HYPHEN.to_string()));

    for i in 0..DATA_ROWS {
        // `v49[0]` 之外的行原版不建对象；本 API 行数固定 8，保持「-」占位。
        if (i as u32) >= soa.count {
            continue;
        }
        // `P+0xCC98 + 4 + 4i` = arrA[i]：为 0 → 六列全「-」（`sub_4194E0` else 分支）。
        if soa.arr_a[i] == 0 {
            continue;
        }
        let mut vals = [0u32; COLS];
        vals[0] = soa.arr_c[i];
        vals[1] = soa.arr_d[i];
        vals[2] = soa.arr_e[i];
        vals[3] = soa.arr_f[i];
        if (1..=5).contains(&i) {
            vals[4] = le_dword(&records[i - 1], 11);
            vals[5] = le_dword(&records[i - 1], 10);
        }
        for col in 0..COLS {
            out[i][col] = format_cell(col, vals[col]);
        }
    }

    // TOTAL（`sub_419B10` 的合计槽 + `sub_4194E0` 20217-20256）：
    // 行 2 这类 arrA==0 的禁用行**仍**计入 Σ（419B10 不读 arrA），与 `B[7n+1..4]` 同义。
    let mut total = [0u32; COLS];
    for i in 0..DATA_ROWS {
        total[0] = total[0].wrapping_add(soa.arr_c[i]);
        total[1] = total[1].wrapping_add(soa.arr_d[i]);
        total[2] = total[2].wrapping_add(soa.arr_e[i]);
        total[3] = total[3].wrapping_add(soa.arr_f[i]);
    }
    // `a1[54]` = P+720（blob dword21）+ Σ B_i；`a1[55]` = P+712（blob dword19）+ Σ A_i。
    let mut kills = le_dword(blob, 21);
    let mut score = le_dword(blob, 19);
    for rec in records.iter().take(5) {
        kills = kills.wrapping_add(le_dword(rec, 11));
        score = score.wrapping_add(le_dword(rec, 10));
    }
    total[4] = kills;
    total[5] = score;
    for col in 0..COLS {
        // TOTAL 的样式 = `a1[49] = 0`（白，与 NUM_S 同套）；负值画「-」。
        out[DATA_ROWS][col] = format_cell(col, total[col]);
    }
    out
}

/// 数字层要画的一个字形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// `ppnums{d}.t32`（NUM_S，白）。
    Digit(u8),
    /// `pphyp.t32`（短横线，白）。
    Hyphen,
}

/// 一个已定位的字形（游戏坐标 640×480，左上角；逐字符 8×15）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlacedGlyph {
    pub x: i32,
    pub y: i32,
    pub glyph: Glyph,
    pub row: usize,
    pub col: usize,
}

/// 把最终显示串摆回 `Result.tbl` 的真实坐标（`sub_4194E0` / `sub_4193A0` / `sub_419480`）。
///
/// * 数值：宽度 = 列位宽（[`COL_WIDTHS`]）的右对齐串；第 `k` 个字符（0 起，从左数）落
///   `x + k * digit_w`（原版从右向左取余数，等价于右对齐），空格不建对象。
/// * 短横线：只画在该列**最右一格** `x + (width−1) * digit_w`（`sub_419480` 的 `a3−1`）。
/// * TOTAL 行坐标取 `Result.tbl` 的 `TOTAL`；其余行取 `cells[row][col]`。
pub(crate) fn glyph_layout(
    table: &ResultTable,
    cells: &[[String; COLS]; DISPLAY_ROWS],
    digit_w: i32,
) -> Vec<PlacedGlyph> {
    let w = digit_w.max(1);
    let mut out = Vec::new();
    for row in 0..DISPLAY_ROWS {
        for col in 0..COLS {
            let (x, y) = if row < DATA_ROWS {
                table.cells[row][col]
            } else {
                table.total[col]
            };
            let text = &cells[row][col];
            if text == HYPHEN {
                out.push(PlacedGlyph {
                    x: x + (COL_WIDTHS[col] as i32 - 1) * w,
                    y,
                    glyph: Glyph::Hyphen,
                    row,
                    col,
                });
                continue;
            }
            for (k, ch) in text.chars().enumerate() {
                if let Some(d) = ch.to_digit(10) {
                    out.push(PlacedGlyph {
                        x: x + k as i32 * w,
                        y,
                        glyph: Glyph::Digit(d as u8),
                        row,
                        col,
                    });
                }
            }
        }
    }
    out
}

/// `Result.tbl` 的数字贴图模板（真数据 `ppnums%1d.t32`）→ 某一位的文件名。
fn digit_texture_name(template: &str, digit: u8) -> Result<String, String> {
    if template.contains("%1d") {
        Ok(template.replace("%1d", &digit.to_string()))
    } else {
        Err(format!(
            "Result.tbl 的数字贴图名模板缺少 %1d（占位符）：{template:?}"
        ))
    }
}

/// 反预乘（与 `adv/mod.rs` 的 `unpremultiply` 同一规则，逐字对齐）：`fmt_font::Canvas`
/// 出预乘 alpha，`rt-gfx` 的 sprite 管线用直通 alpha；不做这步边缘字会平方衰减。
fn unpremultiply(mut pixels: Vec<u8>) -> Vec<u8> {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        if a == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        } else if a != 255 {
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * 255) / u32::from(a)).min(255) as u8;
            }
        }
    }
    pixels
}

/// M1 占位提示文字层：系统字体光栅化成一张 640×56 的透明画布（`fmt_font`，与 ADV 文字同源）。
/// 系统里找不到字体 → `None`（只少一行说明，不影响真实数字）。
fn render_hint_surface() -> Option<fmt_image::Surface> {
    let path = fmt_font::font::find_heiti()?;
    let font = fmt_font::SystemFont::load(&path, fmt_font::BODY_CELL_HEIGHT).ok()?;
    let mut canvas = fmt_font::render::Canvas::new(HINT_W, HINT_H);
    for (row, text) in [HINT_LINE_1, HINT_LINE_2].iter().enumerate() {
        let mut x = 12i32;
        let y = 2 + row as i32 * 26;
        for ch in text.chars() {
            if let Some(bmp) = font.rasterize_supersampled(ch, 1) {
                canvas.draw_glyph(&bmp, x, y, [255, 255, 255], 1.0);
            }
            x += font.advance(ch).round() as i32;
        }
    }
    Some(fmt_image::Surface {
        width: canvas.width,
        height: canvas.height,
        pixels: unpremultiply(canvas.pixels),
    })
}

/// 时间轴阶段（`CGRatObj` 双播放头 + `SetEffect(1)/(2)` 的最小等价物）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// `SetEffect(1)`：effect 播放头 0 → `fade_in`，到线冻结（`RatScene::is_frozen`）。
    FadingIn,
    /// 停在 `fade_in` 静止帧等输入（`busy()==false`、`is_done()==false`）。
    Resting,
    /// `SetEffect(2)`：effect 播放头从 `fade_in` → `fade_out`（`busy()==true`）。
    Hiding,
    /// 已走到 `fade_out` → `Show(0)` 隐藏（`is_done()==true`、`busy()==false`，粘性）。
    Hidden,
}

/// 释放 GPU 句柄的后端抽象（风格同 `adv/mod.rs` 的 `TextTexBackend`）：
/// 生产传 `&mut Renderer`；无 GPU 测试传假后端，验证「每个句柄恰好释放一次、重复调用幂等」。
trait GpuRelease {
    fn free_texture(&mut self, id: TextureId);
}

impl GpuRelease for Renderer {
    fn free_texture(&mut self, id: TextureId) {
        Renderer::free_texture(self, id);
    }
}

/// `slg_result`（director type 3）的 M1 结算画面。
pub(crate) struct SlgResultScene {
    /// 真实 `Result.tbl`（7×6 坐标 + TOTAL + 贴图名模板）。
    table: ResultTable,
    /// 真实 `ppscr00.rat`（`.rat` 头：priority=53761、fps=60、frame=240、fade_in=69、fade_out=118）。
    rat: fmt_rat::Rat,
    /// `Result.tbl` 的 `RESULT` 键里的文件名（日志用）。
    rat_entry: String,
    /// `.rat` 的贴图（小写名 → 已解码像素；解码在 `start()`，上传在首次 `sprites()`）。
    rat_images: BTreeMap<String, Arc<CachedImage>>,
    /// `rt_rat_scene::collect_textures(&rat)` 的顺序（= `ScenePlan::textures` 下标）。
    rat_names: Vec<String>,
    /// 贴图尺寸 + 资源头 priority（T32/TBM `+0x08`；`.prm` 的 priority 在 `prms` 里）。
    textures: rt_rat_scene::TextureTable,
    /// `.prm`（`ppeff04.prm` / `ppeff03.prm`）几何 + 混合位 + 文件头 aux（priority）。
    prms: rt_rat_scene::PrmTable,
    /// NUM_S 白色数字 0..=9 的真实像素（`ppnums0.t32` … `ppnums9.t32`，各 8×15）。
    digit_images: Vec<Arc<CachedImage>>,
    /// 与 `digit_images` 同下标的真实文件名（GPU 缓存 key 用）。
    digit_names: Vec<String>,
    /// `HYPHEN`（`pphyp.t32`，8×15）。
    hyphen_image: Arc<CachedImage>,
    hyphen_name: String,
    /// 数字宽度（= 真实数字贴图宽，8）。
    digit_w: i32,
    /// 8×6 最终显示串（[`project_cells`] 的结果；`summary/display_cells/sprites` 共用）。
    cells: [[String; COLS]; DISPLAY_ROWS],
    /// M1 提示文字层像素（`None` = 系统字体不可用）。
    hint: Option<fmt_image::Surface>,
    // —— `.rat` 双播放头（最小等价物）——
    effect_tick: u32,
    loop_tick: u32,
    remainder_ms: f32,
    phase: Phase,
    // —— GPU 句柄（首次 `sprites()` 上传并缓存；`release_gpu()` 释放）——
    gpu_ready: bool,
    rat_ids: Vec<Option<TextureId>>,
    digit_ids: Vec<Option<TextureId>>,
    hyphen_id: Option<TextureId>,
    hint_id: Option<TextureId>,
}

impl SlgResultScene {
    /// 读真实 `Result.tbl` → `ppscr00.rat` → `.rat` 引用的贴图 / `.prm` → `NUM_S` 数字 / `HYPHEN`，
    /// 并把 `soa` / `records` / `blob` 投影成 8×6 显示串（docs/175 §4；docs/176 §2.8）。
    ///
    /// * `soa`：`P+0xCC98` 的 196B 结果块（`count=7` + `arrA..arrF` 各 8 dword）。
    /// * `records`：`SaveMirror.trailer_records`（`P+0x2DC` 6×48B；`dword j = u32 LE @ j*4`）。
    /// * `blob`：`SaveMirror.blob`（`P+0x27C` 92B；`dword21 = P+720` 累积击坠、`dword19 = P+712` 累计得分）。
    ///
    /// 任何资源读不到 / 解析失败 / 数字模板坏 → `Err(中文)`（不 panic；宿主可退回旧行为）。
    pub fn start(
        assets: &Assets,
        soa: &SlgResultSoa,
        records: &[[u8; 48]; 6],
        blob: &[u8; 92],
    ) -> Result<Self, String> {
        let tbl_bytes = assets
            .read_path("Result.tbl")
            .map_err(|e| format!("读不到 Result.tbl：{e}"))?;
        let table = fmt_slg::ResultTable::parse(&tbl_bytes)
            .map_err(|e| format!("Result.tbl 解析失败：{e}"))?;

        let rat_entry = table.result_rat.clone();
        if rat_entry.trim().is_empty() {
            return Err("Result.tbl 的 RESULT 键为空，不知道结算底图是哪张 .rat".to_string());
        }
        let rat_bytes = assets
            .read_path(&rat_entry)
            .map_err(|e| format!("读不到结算底图 {rat_entry}：{e}"))?;
        let rat = fmt_rat::Rat::parse(&rat_bytes)
            .map_err(|e| format!("结算底图 {rat_entry} 解析失败：{e}"))?;

        let rat_names = rt_rat_scene::collect_textures(&rat);
        let mut textures = rt_rat_scene::TextureTable::with_capacity(rat_names.len());
        let mut prms = rt_rat_scene::PrmTable::new();
        let mut rat_images: BTreeMap<String, Arc<CachedImage>> = BTreeMap::new();
        for name in &rat_names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            match ext.as_str() {
                "prm" => {
                    let bytes = assets
                        .read_path(name)
                        .map_err(|e| format!("读不到 .prm 图元 {name}：{e}"))?;
                    let prm = fmt_prm::parse(&bytes)
                        .map_err(|e| format!(".prm 图元 {name} 解析失败：{e}"))?;
                    // 原版 `CPRMObj::Open`：文件头 +0x08 写进子对象 priority（与贴图头同一排序主键）。
                    if !prms.insert(name, &prm) {
                        return Err(format!(
                            ".prm 图元 {name} 不是可绘制的三角带（空顶点/零面积），M1 无法按原版画它"
                        ));
                    }
                    // `.prm` 没有贴图尺寸：占位登记（几何走 PrmTable；priority 由 prms 表给）。
                    textures.insert(name, 0, 0);
                }
                "tan" => {
                    // `ppscr00.rat` 真数据没有 `.tan`；M1 不接 `.tan` 帧时间轴，宁可失败也不画错。
                    return Err(format!(
                        "结算底图 {rat_entry} 含 .tan 对象 {name}：M1 slg_result 未接 .tan 时间轴"
                    ));
                }
                _ => {
                    let img = crate::tex_cache::decode_image(assets, name)
                        .map_err(|e| format!("贴图 {name} 读取/解码失败：{e}"))?;
                    if img.width == 0 || img.height == 0 {
                        return Err(format!("贴图 {name} 尺寸为 0"));
                    }
                    // 头 `+0x08` priority（CGTexObj::Load → CGObj+0x0C）。
                    textures.insert_with_priority(name, img.width, img.height, img.priority);
                    rat_images.insert(name.to_ascii_lowercase(), img);
                }
            }
        }

        // 数字字型：M1 统一 NUM_S（白）+ HYPHEN（白短横）。
        // NUM_R（红）/ NUM_Y（黄）在 M1 占位里不用（原版 style 0/1/2 → S/R/Y；SlgScene 置 arrB=0 → 全 style 0）。
        let mut digit_images: Vec<Arc<CachedImage>> = Vec::with_capacity(10);
        let mut digit_names: Vec<String> = Vec::with_capacity(10);
        for d in 0..=9u8 {
            let name = digit_texture_name(&table.num_s, d)?;
            let img = crate::tex_cache::decode_image(assets, &name)
                .map_err(|e| format!("数字贴图 {name} 读取/解码失败：{e}"))?;
            if img.width == 0 || img.height == 0 {
                return Err(format!("数字贴图 {name} 尺寸为 0"));
            }
            digit_names.push(name);
            digit_images.push(img);
        }
        let hyphen_name = table.hyphen.clone();
        if hyphen_name.trim().is_empty() {
            return Err("Result.tbl 的 HYPHEN 键为空".to_string());
        }
        let hyphen_image = crate::tex_cache::decode_image(assets, &hyphen_name)
            .map_err(|e| format!("短横线贴图 {hyphen_name} 读取/解码失败：{e}"))?;
        if hyphen_image.width == 0 || hyphen_image.height == 0 {
            return Err(format!("短横线贴图 {hyphen_name} 尺寸为 0"));
        }
        let digit_w = i32::try_from(digit_images[0].width).unwrap_or(8);

        let cells = project_cells(soa, records, blob);
        let hint = render_hint_surface();

        Ok(Self {
            table,
            rat,
            rat_entry,
            rat_images,
            rat_names,
            textures,
            prms,
            digit_images,
            digit_names,
            hyphen_image,
            hyphen_name,
            digit_w,
            cells,
            hint,
            effect_tick: 0,
            loop_tick: 0,
            remainder_ms: 0.0,
            phase: Phase::FadingIn,
            gpu_ready: false,
            rat_ids: Vec::new(),
            digit_ids: Vec::new(),
            hyphen_id: None,
            hint_id: None,
        })
    }

    /// 推进毫秒累加器与 `.rat` 双播放头（`CGRatObj::Update` 的最小等价物）。
    ///
    /// * 入场：`effect_tick` 0 → `fade_in`（69）停住（`Phase::Resting`）；期间不 busy。
    /// * 退场：`effect_tick` 从 `fade_in` → `fade_out`（118）→ `Phase::Hidden`（`is_done()`）。
    /// * 单次最多推进 3 tick（`adv::rat_layer::MAX_TICKS_PER_UPDATE` 同值），余数留到下一拍；
    ///   循环播放头 `loop_tick` 每拍按 `frame` 取模（ppscr00 的对象都是非循环 `state&8==0`，
    ///   实际只吃 `effect_tick`）。
    pub fn tick(&mut self, dt: f32) {
        if self.phase == Phase::Hidden {
            return;
        }
        let per_frame = self.rat.millis_per_frame().filter(|&v| v > 0).unwrap_or(16);
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.remainder_ms += dt * 1000.0;
        let raw_ticks = (self.remainder_ms / per_frame as f32).floor();
        if raw_ticks < 1.0 {
            return;
        }
        let ticks = raw_ticks.min(3.0) as u32;
        self.remainder_ms -= ticks as f32 * per_frame as f32;
        if self.remainder_ms < 0.0 {
            self.remainder_ms = 0.0;
        }
        self.advance_ticks(ticks);
    }

    fn advance_ticks(&mut self, ticks: u32) {
        if self.phase == Phase::Hidden || ticks == 0 {
            return;
        }
        let frame = self.rat.frame;
        if frame > 0 {
            self.loop_tick = (self.loop_tick % frame).saturating_add(ticks) % frame;
        }
        match self.phase {
            Phase::FadingIn => {
                let rest = self.rat.rest_tick();
                self.effect_tick = self.effect_tick.saturating_add(ticks).min(rest);
                if self.effect_tick >= rest {
                    self.phase = Phase::Resting;
                }
            }
            Phase::Resting => {}
            Phase::Hiding => {
                let end = self.rat.end_tick();
                self.effect_tick = self.effect_tick.saturating_add(ticks).min(end);
                if self.effect_tick >= end {
                    self.phase = Phase::Hidden;
                }
            }
            Phase::Hidden => {}
        }
    }

    /// 退场动画中（`busy()==true`）→ 宿主保活帧循环；等输入（入场/静止）与已完成都 `false`。
    pub fn busy(&self) -> bool {
        self.phase == Phase::Hiding
    }

    /// 输入（M1 简化）：`Cancel`（ESC）或任意 `Click` → 开始退场；其余事件全部忽略。
    /// 退场中 / 已完成再收到事件也只是忽略（不重复启动、不逆向）。
    pub fn handle(&mut self, event: InputEvent) {
        match event {
            InputEvent::Cancel | InputEvent::Click { .. } => self.begin_exit(),
            _ => {}
        }
    }

    /// `SetEffect(2)`（`sub_620947B0` e==2）：播放头 = `fade_in`，从静止帧起走淡出段；
    /// 累加器清零；进入 `Hiding`（此时起行对象隐藏 = 原版 `sub_419CC0`，数字层不再画）。
    fn begin_exit(&mut self) {
        if self.phase != Phase::FadingIn && self.phase != Phase::Resting {
            return;
        }
        self.effect_tick = self.rat.rest_tick();
        self.remainder_ms = 0.0;
        self.phase = Phase::Hiding;
    }

    /// 退场完成（走到 `fade_out` / 隐藏）。粘性：一旦 true 直到场景被丢弃；宿主据此交回 ADV。
    pub fn is_done(&self) -> bool {
        self.phase == Phase::Hidden
    }

    /// 首次调用时上传并缓存全部贴图（`.rat` 贴图 + NUM_S 十张 + HYPHEN + 提示层），之后只出四边形。
    ///
    /// 顺序（自底向上）：`.rat` 的可见四边形（`plan_frame_dual_with_prm` 已按资源头 priority 升序；
    /// `.prm` → `SpriteDraw::solid`）→ 数字层（`glyph_layout` 的逐字形 sprite）→ M1 提示层。
    /// 退场开始后数字层 / 提示层不画（原版隐藏行对象）；`Hidden` 后返回空表。
    pub fn sprites(&mut self, renderer: &mut Renderer) -> Vec<SpriteDraw> {
        self.ensure_gpu(renderer);
        let mut out: Vec<SpriteDraw> = Vec::new();
        if self.phase == Phase::Hidden {
            return out;
        }

        // ① 真 `ppscr00.rat` 底图（含 `.prm` 实色图元；按资源头 priority 排序）。
        let plan = rt_rat_scene::plan_frame_dual_with_prm(
            &self.rat,
            self.effect_tick,
            self.loop_tick,
            &self.textures,
            &self.prms,
        );
        for quad in plan.visible_quads() {
            if let Some(fill) = quad.solid {
                let [_, r, g, b] = quad.argb().to_be_bytes();
                out.push(
                    SpriteDraw::solid(
                        quad.dest.x as f32,
                        quad.dest.y as f32,
                        (quad.dest.w as f32, quad.dest.h as f32),
                        [r, g, b, quad.alpha],
                    )
                    .with_additive(fill.additive),
                );
                continue;
            }
            let Some(Some(id)) = self.rat_ids.get(quad.texture) else {
                continue;
            };
            let additive = self
                .rat_names
                .get(quad.texture)
                .and_then(|n| self.rat_images.get(&n.to_ascii_lowercase()))
                .map(|img| img.additive)
                .unwrap_or(false);
            out.push(SpriteDraw {
                size: Some((quad.dest.w as f32, quad.dest.h as f32)),
                ..SpriteDraw::new(*id, quad.dest.x as f32, quad.dest.y as f32)
                    .with_alpha(quad.alpha)
                    .with_additive(additive)
            });
        }

        // ② 数字层 + ③ 提示层：退场开始（Hiding）起不再画（行对象隐藏，同 `sub_419CC0`）。
        if self.phase != Phase::Hiding {
            for g in glyph_layout(&self.table, &self.cells, self.digit_w) {
                let id = match g.glyph {
                    Glyph::Digit(d) => self.digit_ids.get(d as usize).copied().flatten(),
                    Glyph::Hyphen => self.hyphen_id,
                };
                if let Some(id) = id {
                    out.push(SpriteDraw::new(id, g.x as f32, g.y as f32));
                }
            }
            if let Some(id) = self.hint_id {
                out.push(SpriteDraw::new(id, 0.0, HINT_Y));
            }
        }
        out
    }

    /// 首次 `sprites()`：把已解码的真实像素上传进 `Renderer` 的常驻缓存并记下句柄。
    fn ensure_gpu(&mut self, renderer: &mut Renderer) {
        if self.gpu_ready {
            return;
        }
        let mut rat_ids: Vec<Option<TextureId>> = Vec::with_capacity(self.rat_names.len());
        for name in &self.rat_names {
            let id = self
                .rat_images
                .get(&name.to_ascii_lowercase())
                .map(|img| {
                    let key = crate::tex_cache::gpu_cache_key(
                        name,
                        fmt_image::DecodeOptions::default(),
                    );
                    renderer.upload_cached(&key, img.surface.as_ref())
                });
            rat_ids.push(id);
        }
        self.rat_ids = rat_ids;

        let mut digit_ids: Vec<Option<TextureId>> = Vec::with_capacity(self.digit_images.len());
        for (name, img) in self.digit_names.iter().zip(self.digit_images.iter()) {
            let key =
                crate::tex_cache::gpu_cache_key(name, fmt_image::DecodeOptions::default());
            digit_ids.push(Some(renderer.upload_cached(&key, img.surface.as_ref())));
        }
        self.digit_ids = digit_ids;

        let hkey = crate::tex_cache::gpu_cache_key(
            &self.hyphen_name,
            fmt_image::DecodeOptions::default(),
        );
        self.hyphen_id = Some(renderer.upload_cached(&hkey, self.hyphen_image.surface.as_ref()));

        if let Some(surface) = self.hint.as_ref() {
            self.hint_id = Some(renderer.upload_cached(HINT_KEY, surface));
        }
        self.gpu_ready = true;
    }

    /// 释放本场景持有的全部 GPU 句柄（每个句柄恰好 `free_texture` 一次；重复调用安全）。
    /// 没上传过（从未 `sprites()`）时是空操作。释放后若再有人调 `sprites()` 会重新上传。
    pub fn release_gpu(&mut self, renderer: &mut Renderer) {
        self.release_with(renderer);
    }

    fn release_with<B: GpuRelease>(&mut self, backend: &mut B) {
        for id in self.rat_ids.drain(..).flatten() {
            backend.free_texture(id);
        }
        for id in self.digit_ids.drain(..).flatten() {
            backend.free_texture(id);
        }
        if let Some(id) = self.hyphen_id.take() {
            backend.free_texture(id);
        }
        if let Some(id) = self.hint_id.take() {
            backend.free_texture(id);
        }
        self.gpu_ready = false;
    }

    /// 多行摘要：标题 + M1 占位/真实资源说明 + 7 数据行 + TOTAL（每行 6 列最终显示串）。
    pub fn summary(&self) -> String {
        let mut s = String::new();
        s.push_str("SLG M1 结算占位 · slg_result（M1 占位，非 1:1）\n");
        s.push_str(&format!(
            "真实数据：Result.tbl + {}（priority={} fps={} frame={} fade_in={} fade_out={} objects={}）+ {}×10 + {}\n",
            self.rat_entry,
            self.rat.priority,
            self.rat.fps,
            self.rat.frame,
            self.rat.fade_in,
            self.rat.fade_out,
            self.rat.num_objects(),
            self.digit_names.first().map(String::as_str).unwrap_or("ppnums%1d.t32"),
            self.hyphen_name,
        ));
        s.push_str(
            "显示规则：列宽 2/6/6/6/3/7，min(v,10^n-1)，arrA==0 整行 -，负值 -；M1 全部数字用 NUM_S 白（NUM_R 红/NUM_Y 黄与 arrB style 未接）；TOTAL c4=blob[21]+Σrecords[0..5].dword11，c5=blob[19]+Σrecords[0..5].dword10\n",
        );
        for (i, row) in self.cells.iter().enumerate() {
            let label = if i < DATA_ROWS {
                format!("行{i}")
            } else {
                "TOTAL".to_string()
            };
            let mut line = format!("{label:<5}");
            for col in 0..COLS {
                let w = COL_WIDTHS[col].max(row[col].chars().count());
                line.push_str(&format!(" | {:>w$}", row[col], w = w));
            }
            s.push_str(&line);
            s.push('\n');
        }
        s
    }

    /// 8 行（7 数据行 + TOTAL）×6 列最终显示字符串（与 `sprites()` 屏幕内容同一份数据）。
    ///
    /// 数值右对齐到列位宽（前导空格）；禁用行 / 负值 / 不存在的行是单个 [`HYPHEN`]。
    pub fn display_cells(&self) -> [[String; COLS]; DISPLAY_ROWS] {
        self.cells.clone()
    }
}

#[cfg(test)]
mod tests {
//! `slg_result` M1 的无 GPU 测试（真数据测试在缺 `D:\ga\Dat` 时跳过）。
//!
//! 覆盖：显示语义（列宽/钳位/arrA==0 整行「-」/负值/短 count）、TOTAL 公式（blob + Σrecords）、
//! 真 `Result.tbl`+`ppscr00.rat` 启动与资源、字形摆放坐标、ESC/点击退场（真实 fade_out=118）、
//! 缺资源 → `Err` 不 panic、`release_gpu` 幂等（假后端，不需要 GPU）。

use super::*;

// ---------------------------------------------------------------------------
// 合成输入 / 期望值
// ---------------------------------------------------------------------------

fn row(v: [&str; 6]) -> [String; 6] {
    v.map(str::to_string)
}

fn synthetic_soa() -> SlgResultSoa {
    SlgResultSoa {
        count: 7,
        arr_a: [1, 2, 0, 3, 1, 1, 1, 0],
        // M1 不读 arrB（SlgScene 置 0 → 原版 style 全 0 → 白 NUM_S）。
        arr_b: [0; 8],
        arr_c: [12, 5, 99, 40, 0, 3, 7, 0],
        arr_d: [12345, 0, 5, 999_999, 1_000_000, 42, 800_000, 0],
        arr_e: [0, 100, 7, 0, 123_456, 0, 5, 0],
        arr_f: [12345, 100, 12, 999_999, 1_123_456, 42, 800_005, 0],
    }
}

fn set_dword(buf: &mut [u8], j: usize, v: u32) {
    buf[j * 4..j * 4 + 4].copy_from_slice(&v.to_le_bytes());
}

fn synthetic_records() -> [[u8; 48]; 6] {
    let mut recs = [[0u8; 48]; 6];
    let d10 = [100_000u32, 200_000, 300_000, 400_000, 500_000, 9_999_999];
    let d11 = [10u32, 20, 30, 40, 50, 999];
    for i in 0..6 {
        set_dword(&mut recs[i], 9, 77_777); // dword9（本场得分）：结果画面不读
        set_dword(&mut recs[i], 10, d10[i]);
        set_dword(&mut recs[i], 11, d11[i]);
    }
    recs
}

fn synthetic_blob() -> [u8; 92] {
    let mut blob = [0u8; 92];
    set_dword(&mut blob, 19, 7000); // P+712 累计得分（TOTAL c5 的基数）
    set_dword(&mut blob, 20, 123_456); // 结果不读
    set_dword(&mut blob, 21, 7); // P+720 累积击坠（TOTAL c4 的基数）
    set_dword(&mut blob, 22, 654_321); // 结果不读
    blob
}

/// `synthetic_soa/records/blob` 的预期 8×6 显示串（手算见各断言注释）。
fn expected_cells() -> [[String; 6]; 8] {
    [
        // 行0（艾尔西欧鲁）：arrC=12 arrD=12345 arrE=0 arrF=12345；行 0 累积两列恒 0
        row(["12", " 12345", "     0", " 12345", "  0", "      0"]),
        // 行1：arrC=5 arrD=0 arrE=100 arrF=100；records[0] d11=10 d10=100000
        row([" 5", "     0", "   100", "   100", " 10", " 100000"]),
        // 行2：arrA[2]==0 → 整行「-」（它的 arrC..F 仍进 TOTAL，因为 419B10 不看 arrA）
        row(["-", "-", "-", "-", "-", "-"]),
        // 行3：arrC=40 arrD=999999 arrE=0 arrF=999999；records[2] d11=30 d10=300000
        row(["40", "999999", "     0", "999999", " 30", " 300000"]),
        // 行4：arrD=1000000→钳 999999；arrE=123456；arrF=1123456→钳 999999；records[3] 40/400000
        row([" 0", "999999", "123456", "999999", " 40", " 400000"]),
        // 行5：arrC=3 arrD=42 arrE=0 arrF=42；records[4] d11=50 d10=500000
        row([" 3", "    42", "     0", "    42", " 50", " 500000"]),
        // 行6（其他）：累积两列恒 0
        row([" 7", "800000", "     5", "800005", "  0", "      0"]),
        // TOTAL：c0=ΣarrC=276→钳 99；c1=ΣarrD=2812391→钳 999999；c2=ΣarrE=123568；
        // c3=ΣarrF=2935959→钳 999999；c4=blob[21]7+Σd11(0..5)=150→157；
        // c5=blob[19]7000+Σd10(0..5)=1500000→1507000（records[5] 的 999/9999999 不读）
        row(["99", "999999", "123568", "999999", "157", "1507000"]),
    ]
}

/// 与真 `Result.tbl` 同值的夹具（docs/176 §2.8；只含坐标/名字，不含任何结果数字）。
fn fixture_result_table() -> ResultTable {
    let xs = [207, 260, 330, 400, 489, 542];
    let ys = [125, 157, 189, 221, 253, 285, 317];
    let mut cells = [[(0i32, 0i32); COLS]; DATA_ROWS];
    for r in 0..DATA_ROWS {
        for c in 0..COLS {
            cells[r][c] = (xs[c], ys[r]);
        }
    }
    let mut total = [(0i32, 0i32); COLS];
    for c in 0..COLS {
        total[c] = (xs[c], 368);
    }
    ResultTable {
        cells,
        total,
        num_r: "ppnumr%1d.t32".to_string(),
        num_s: "ppnums%1d.t32".to_string(),
        num_y: "ppnumy%1d.t32".to_string(),
        hyphen: "pphyp.t32".to_string(),
        path: "dat\\gadat032.pak+".to_string(),
        result_rat: "ppscr00.rat".to_string(),
        raw: Vec::new(),
    }
}

fn real_assets() -> Option<Assets> {
    Assets::open_default().ok()
}

fn scene_for_tests(assets: &Assets) -> SlgResultScene {
    SlgResultScene::start(
        assets,
        &synthetic_soa(),
        &synthetic_records(),
        &synthetic_blob(),
    )
    .expect("真实 Result.tbl / ppscr00.rat 启动应成功")
}

// ---------------------------------------------------------------------------
// 1. 显示语义
// ---------------------------------------------------------------------------

#[test]
fn display_cells_match_documented_column_semantics() {
    let cells = project_cells(
        &synthetic_soa(),
        &synthetic_records(),
        &synthetic_blob(),
    );
    assert_eq!(cells, expected_cells());

    // 逐条钉住文档语义（失败时直接指出哪一条）：
    // 位宽 2/6/6/6/3/7：右对齐，前导空格。
    assert_eq!(cells[1][0], " 5");
    assert_eq!(cells[3][0], "40");
    assert_eq!(cells[1][1], "     0");
    assert_eq!(cells[5][1], "    42");
    assert_eq!(cells[3][4], " 30");
    assert_eq!(cells[3][5], " 300000");
    // 钳位 min(v, 10^n − 1)。
    assert_eq!(cells[3][1], "999999"); // 999999 原样
    assert_eq!(cells[4][1], "999999"); // 1000000 → 999999
    assert_eq!(cells[4][3], "999999"); // 1123456 → 999999
    // arrA[i]==0 → 整行 6 列短横线（不是 0）。
    assert_eq!(cells[2], row(["-", "-", "-", "-", "-", "-"]));
    // 行 0 / 行 6 的累积两列恒 0（不读 records）。
    assert_eq!((cells[0][4].as_str(), cells[0][5].as_str()), ("  0", "      0"));
    assert_eq!((cells[6][4].as_str(), cells[6][5].as_str()), ("  0", "      0"));
    // 行 1..=5 的累积两列来自 records[i-1].dword11 / dword10（不是 records[i]）。
    assert_eq!((cells[1][4].as_str(), cells[1][5].as_str()), (" 10", " 100000"));
    assert_eq!((cells[5][4].as_str(), cells[5][5].as_str()), (" 50", " 500000"));
    // 行 4 的 arrE=123456 不被钳（6 位上限内的真实 6 位数）。
    assert_eq!(cells[4][2], "123456");
}

#[test]
fn totals_add_save_accumulators_to_summed_scores() {
    // 只留 TOTAL 相关：arrC..F 全 0（arrA 全 1），得分累加只看 blob + records。
    let mut soa = SlgResultSoa::default();
    soa.count = 7;
    soa.arr_a = [1; 8];
    let mut recs = [[0u8; 48]; 6];
    for i in 0..6 {
        // 前 5 条：dword11 = 10..=50，dword10 = 1000..=5000；第 6 条是哨兵（原版不读）。
        set_dword(&mut recs[i], 11, (i as u32 + 1) * 10);
        set_dword(&mut recs[i], 10, (i as u32 + 1) * 1000);
    }
    let mut blob = [0u8; 92];
    set_dword(&mut blob, 19, 7000); // P+712
    set_dword(&mut blob, 20, 999_999); // P+716：结果不读
    set_dword(&mut blob, 21, 70); // P+720
    set_dword(&mut blob, 22, 888_888); // P+724：结果不读

    let cells = project_cells(&soa, &recs, &blob);
    // c4 = 70 + (10+20+30+40+50) = 220（不含 records[5] 的 60）。
    assert_eq!(cells[7][4], "220");
    // c5 = 7000 + (1000+2000+3000+4000+5000) = 22000（不含 records[5] 的 6000）。
    assert_eq!(cells[7][5], "  22000");
    // 行 5 取 records[4]；行 6 恒 0。
    assert_eq!((cells[5][4].as_str(), cells[5][5].as_str()), (" 50", "   5000"));
    assert_eq!((cells[6][4].as_str(), cells[6][5].as_str()), ("  0", "      0"));

    // 去掉 blob 的两个基数 → 只剩 Σrecords：证明两者都进了公式（不是只有 Σ 或只有 blob）。
    let mut zero_blob = [0u8; 92];
    let without = project_cells(&soa, &recs, &zero_blob);
    assert_eq!(without[7][4], "150");
    assert_eq!(without[7][5], "  15000");
    // 把 blob 只给 dword21/dword19：单看基数。
    set_dword(&mut zero_blob, 21, 5);
    set_dword(&mut zero_blob, 19, 900_000);
    let base_only = project_cells(&soa, &recs, &zero_blob);
    assert_eq!(base_only[7][4], "155");
    assert_eq!(base_only[7][5], " 915000");
    // TOTAL c0..c3 = ΣarrC..F（本输入全 0）。
    for col in 0..4 {
        assert_eq!(cells[7][col], format!("{:>width$}", 0, width = COL_WIDTHS[col]));
    }

    // 对照 docs/175 §0 的真档量级样例：blob[19]=13764, blob[21]=2，records 为 ga08 真值。
    let ga08_d11 = [28u32, 20, 64, 19, 7, 0];
    let ga08_d10 = [387_606u32, 321_746, 927_402, 301_000, 108_024, 0];
    let mut ga08 = [[0u8; 48]; 6];
    for i in 0..6 {
        set_dword(&mut ga08[i], 11, ga08_d11[i]);
        set_dword(&mut ga08[i], 10, ga08_d10[i]);
    }
    let mut ga_blob = [0u8; 92];
    set_dword(&mut ga_blob, 19, 13764);
    set_dword(&mut ga_blob, 21, 2);
    let ga_cells = project_cells(&soa, &ga08, &ga_blob);
    // 2 + 28+20+64+19+7 = 140；13764 + 387606+321746+927402+301000+108024 = 2,059,542。
    assert_eq!(ga_cells[7][4], "140");
    assert_eq!(ga_cells[7][5], "2059542");
}

#[test]
fn negative_values_and_rows_beyond_count_display_as_hyphen() {
    let mut soa = SlgResultSoa::default();
    soa.count = 3; // 只有行 0..2 存在
    soa.arr_a = [1; 8];
    soa.arr_c = [1, 2, 3, 4, 5, 6, 7, 0];
    // arrD[0] = 0xFFFFFFFF：按 i32 是 −1 → 画「-」；仍按 32 位回绕计入 Σ。
    soa.arr_d = [u32::MAX, 0, 0, 0, 0, 0, 0, 0];
    let recs = [[0u8; 48]; 6];
    let blob = [0u8; 92];
    let cells = project_cells(&soa, &recs, &blob);

    assert_eq!(cells[0][1], "-", "负值 → 短横线（sub_4193A0 19997）");
    assert_eq!(cells[0][0], " 1");
    // count=3 → 行 3..6 原版不建对象；固定 8 行 API 里保持「-」占位。
    for i in 3..DATA_ROWS {
        assert_eq!(cells[i], row(["-", "-", "-", "-", "-", "-"]), "行 {i} 越界 count");
    }
    // TOTAL 仍按 7 行的 arrC 求和（419B10 不读 count / arrA）：1+..+7 = 28。
    assert_eq!(cells[7][0], "28");
    // TOTAL c1 = 0xFFFFFFFF（i32 −1）→ 负值也画「-」（TOTAL 不钳下界）。
    assert_eq!(cells[7][1], "-");

    // count=0：7 行全「-」，TOTAL 仍然按 7 行 Σ 计算。
    soa.count = 0;
    let none = project_cells(&soa, &recs, &blob);
    for i in 0..DATA_ROWS {
        assert_eq!(none[i], row(["-", "-", "-", "-", "-", "-"]));
    }
    assert_eq!(none[7][0], "28");
}

// ---------------------------------------------------------------------------
// 2. 字形摆放（真实 Result.tbl 坐标语义）
// ---------------------------------------------------------------------------

fn placed(cells_arr: &[[String; COLS]; DISPLAY_ROWS], row: usize, col: usize) -> Vec<(i32, i32, Glyph)> {
    let table = fixture_result_table();
    glyph_layout(&table, cells_arr, 8)
        .into_iter()
        .filter(|g| g.row == row && g.col == col)
        .map(|g| (g.x, g.y, g.glyph))
        .collect()
}

#[test]
fn glyph_layout_follows_result_tbl_coordinates_and_right_aligns() {
    let cells = project_cells(&synthetic_soa(), &synthetic_records(), &synthetic_blob());

    // 行 3 列 0 = "40"：cells[3][0] = (207,221)，2 位从 x=207 起，8px 一格。
    assert_eq!(
        placed(&cells, 3, 0),
        vec![(207, 221, Glyph::Digit(4)), (215, 221, Glyph::Digit(0))]
    );
    // 行 5 列 0 = " 3"：右对齐 → 只有最右一格 x=207+8=215（前导空格不建对象）。
    assert_eq!(placed(&cells, 5, 0), vec![(215, 285, Glyph::Digit(3))]);
    // 行 1 列 5 = " 100000"：前导空格空出 x=542，6 个数字落 550..590。
    let c15 = placed(&cells, 1, 5);
    assert_eq!(c15.len(), 6);
    assert_eq!(c15[0], (550, 157, Glyph::Digit(1)));
    assert_eq!(c15[5], (590, 157, Glyph::Digit(0)));

    // 行 2 整行「-」：每列只画一个 Hyphen，落该列最右一格 x + (width−1)*8。
    for col in 0..COLS {
        let xs = [207, 260, 330, 400, 489, 542][col];
        assert_eq!(
            placed(&cells, 2, col),
            vec![(xs + (COL_WIDTHS[col] as i32 - 1) * 8, 189, Glyph::Hyphen)],
            "行2 列{col} 的短横线位置"
        );
    }

    // 行 4 列 1 = "999999"（钳位后）→ 6 个数字从 (260,253) 起，最右 300。
    let c41 = placed(&cells, 4, 1);
    assert_eq!(c41.len(), 6);
    assert_eq!(c41.first().copied(), Some((260, 253, Glyph::Digit(9))));
    assert_eq!(c41.last().copied(), Some((300, 253, Glyph::Digit(9))));

    // TOTAL 行坐标 = Result.tbl 的 TOTAL（y=368）：c5 "1507000" 7 位从 542 到 590。
    let t5 = placed(&cells, 7, 5);
    assert_eq!(t5.len(), 7);
    assert_eq!(t5.first().copied(), Some((542, 368, Glyph::Digit(1))));
    assert_eq!(t5.last().copied(), Some((590, 368, Glyph::Digit(0))));
    // TOTAL c4 "157" 3 位靠右：x=489+0..=505 起？位宽 3、值 3 位 → 从 489 起。
    assert_eq!(
        placed(&cells, 7, 4),
        vec![
            (489, 368, Glyph::Digit(1)),
            (497, 368, Glyph::Digit(5)),
            (505, 368, Glyph::Digit(7)),
        ]
    );

    // 全表字形数 = 每个非空格数字字符 + 每个「-」单元一个。
    let mut expected = 0usize;
    for i in 0..DATA_ROWS {
        if cells[i][0] == HYPHEN {
            expected += COLS;
        } else {
            for col in 0..COLS {
                expected += cells[i][col].chars().filter(|c| c.is_ascii_digit()).count();
            }
        }
    }
    for col in 0..COLS {
        expected += cells[7][col].chars().filter(|c| c.is_ascii_digit()).count();
    }
    let total_glyphs = glyph_layout(&fixture_result_table(), &cells, 8).len();
    assert_eq!(total_glyphs, expected);
    assert!(total_glyphs > 0);
}

#[test]
fn digit_texture_names_follow_result_tbl_template() {
    let tmpl = "ppnums%1d.t32";
    assert_eq!(digit_texture_name(tmpl, 0).unwrap(), "ppnums0.t32");
    assert_eq!(digit_texture_name(tmpl, 7).unwrap(), "ppnums7.t32");
    assert_eq!(digit_texture_name("ppnumr%1d.t32", 3).unwrap(), "ppnumr3.t32");
    assert!(digit_texture_name("ppnums.t32", 1).is_err(), "缺 %1d → Err 而不是猜名字");

    // 真 Result.tbl 的三套模板形态。
    let table = fixture_result_table();
    assert_eq!(digit_texture_name(&table.num_r, 9).unwrap(), "ppnumr9.t32");
    assert_eq!(digit_texture_name(&table.num_s, 9).unwrap(), "ppnums9.t32");
    assert_eq!(digit_texture_name(&table.num_y, 9).unwrap(), "ppnumy9.t32");
}

// ---------------------------------------------------------------------------
// 3. 真数据启动
// ---------------------------------------------------------------------------

#[test]
fn start_with_real_tables_succeeds_and_reports_placeholder() {
    let Some(assets) = real_assets() else {
        eprintln!("跳过：无真实数据（D:\\ga\\Dat / GA_DAT_DIR）");
        return;
    };
    let soa = synthetic_soa();
    let records = synthetic_records();
    let blob = synthetic_blob();
    let scene = SlgResultScene::start(&assets, &soa, &records, &blob)
        .unwrap_or_else(|e| panic!("真实 Result.tbl / ppscr00.rat 启动失败：{e}"));

    // —— 摘要：M1 占位标注 + 真实数字 ——
    let summary = scene.summary();
    assert!(summary.contains("SLG M1 结算占位"), "summary 必须标注 M1 占位：\n{summary}");
    assert!(summary.contains("非 1:1"), "summary 必须说明非 1:1：\n{summary}");
    assert!(summary.contains("123568"), "summary 缺真实 TOTAL c2：\n{summary}");
    assert!(summary.contains("1507000"), "summary 缺真实 TOTAL c5：\n{summary}");
    assert!(summary.contains("999999"), "summary 缺真实钳位值：\n{summary}");
    assert!(summary.contains("TOTAL"), "summary 缺 TOTAL 行：\n{summary}");
    assert_eq!(summary.lines().count(), 1 + 2 + 8, "标题 + 两行说明 + 7 数据行 + TOTAL：\n{summary}");

    // —— 显示串 = 与纯函数一致的 8×6 ——
    assert_eq!(scene.display_cells(), expected_cells());
    assert_eq!(scene.display_cells(), project_cells(&soa, &records, &blob));

    // —— 真实 Result.tbl 坐标（docs/176 §2.8）——
    assert_eq!(
        scene.table.cells[0],
        [(207, 125), (260, 125), (330, 125), (400, 125), (489, 125), (542, 125)]
    );
    assert_eq!(
        scene.table.cells[6],
        [(207, 317), (260, 317), (330, 317), (400, 317), (489, 317), (542, 317)]
    );
    assert_eq!(
        scene.table.total,
        [(207, 368), (260, 368), (330, 368), (400, 368), (489, 368), (542, 368)]
    );
    assert_eq!(scene.table.result_rat, "ppscr00.rat");
    assert_eq!(scene.table.num_s, "ppnums%1d.t32");
    assert_eq!(scene.table.hyphen, "pphyp.t32");
    assert_eq!(scene.table.num_r, "ppnumr%1d.t32");
    assert_eq!(scene.table.num_y, "ppnumy%1d.t32");
    assert_eq!(scene.table.path, "dat\\gadat032.pak+");

    // —— 真实 ppscr00.rat 头（probe：fps=60 frame=240 fade_in=69 fade_out=118 priority=53761）——
    assert_eq!(scene.rat_entry, "ppscr00.rat");
    assert_eq!(scene.rat.num_objects(), 7);
    assert_eq!(scene.rat.fps, 60);
    assert_eq!(scene.rat.frame, 240);
    assert_eq!(scene.rat.fade_in, 69);
    assert_eq!(scene.rat.fade_out, 118);
    assert_eq!(scene.rat.priority, 53761);

    // —— 真实贴图都已解码（数值来自容器，不是写死的样例）——
    assert_eq!(scene.rat_names.len(), 7);
    for name in ["ppbase.tbm", "ppbtn.t32", "ppwin0.t32", "ppeff00.tbm", "ppeff01.tbm"] {
        let img = scene
            .rat_images
            .get(name)
            .unwrap_or_else(|| panic!(" .rat 贴图 {name} 没有解码入口"));
        assert!(img.width > 0 && img.height > 0, "{name} 尺寸");
    }
    assert_eq!(
        (scene.rat_images["ppbase.tbm"].width, scene.rat_images["ppbase.tbm"].height),
        (640, 480)
    );
    assert_eq!(
        (scene.rat_images["ppwin0.t32"].width, scene.rat_images["ppwin0.t32"].height),
        (619, 409)
    );
    assert_eq!(
        (scene.rat_images["ppbtn.t32"].width, scene.rat_images["ppbtn.t32"].height),
        (120, 36)
    );
    // 两张 .prm（ppeff04 / ppeff03）进入 PrmTable（几何 + 混合位 + priority）。
    assert_eq!(scene.prms.len(), 2);
    assert!(scene.prms.get("ppeff04.prm").is_some());
    assert!(scene.prms.get("ppeff03.prm").is_some());

    // NUM_S 数字 10 张真实 8×15；HYPHEN 8×15。
    assert_eq!(scene.digit_images.len(), 10);
    assert_eq!(scene.digit_names.len(), 10);
    for (d, img) in scene.digit_images.iter().enumerate() {
        assert_eq!((img.width, img.height), (8, 15), "ppnums{d}.t32 尺寸");
        assert_eq!(scene.digit_names[d], format!("ppnums{d}.t32"));
    }
    assert_eq!((scene.hyphen_image.width, scene.hyphen_image.height), (8, 15));
    assert_eq!(scene.hyphen_name, "pphyp.t32");
    assert_eq!(scene.digit_w, 8);

    // —— 无 GPU 的真实合成校验：用同一份 TextureTable / PrmTable 在静止帧（t=69）出四边形 ——
    // 与 ppscr00.frame70 的 composite 一致：ppbase(640×480) → ppwin0(619×409 @6,19) → ppbtn(120×36 @498,423)；
    // 四张 ppeff 在 t=70 的 alpha 全为 0（不可见）。
    let plan = rt_rat_scene::plan_frame_dual_with_prm(
        &scene.rat,
        scene.rat.rest_tick(),
        70,
        &scene.textures,
        &scene.prms,
    );
    let visible: Vec<(&str, (i32, i32, u32, u32))> = plan
        .visible_quads()
        .map(|q| {
            (
                plan.textures[q.texture].as_str(),
                (q.dest.x, q.dest.y, q.dest.w, q.dest.h),
            )
        })
        .collect();
    assert_eq!(
        visible,
        vec![
            ("ppbase.tbm", (0, 0, 640, 480)),
            ("ppwin0.t32", (6, 19, 619, 409)),
            ("ppbtn.t32", (498, 423, 120, 36)),
        ],
        "静止帧可见对象/位置/尺寸（priority 升序，ppscr00.frame70）"
    );

    // —— 初始时间轴 & 淡入 ——
    assert!(!scene.busy(), "等输入时 busy 必须 false");
    assert!(!scene.is_done(), "未退场 is_done 必须 false");
    assert_eq!(scene.effect_tick, 0);

    let mut fading = SlgResultScene::start(&assets, &soa, &records, &blob).expect("再建一次");
    let mut calls = 0;
    while fading.phase != Phase::Resting && calls < 400 {
        fading.tick(1.0 / 60.0);
        calls += 1;
    }
    assert_eq!(fading.phase, Phase::Resting, "入场应走到 fade_in 冻结");
    assert_eq!(fading.effect_tick, 69, "静止帧 = fade_in=69");
    assert!(!fading.busy() && !fading.is_done(), "静止冻结不是 busy/done");
    // 冻结后再 tick 不越过 fade_in（与原版 effect 播放头冻结一致）。
    for _ in 0..30 {
        fading.tick(1.0 / 60.0);
    }
    assert_eq!(fading.effect_tick, 69);
    assert_eq!(fading.phase, Phase::Resting);
}

#[test]
fn start_with_missing_assets_returns_err_not_panic() {
    // 合法但 0 条目的 IPF 容器：Assets 能打开，任何 read_path 都失败 → start 必须 Err（中文）不 panic。
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/test_tmp")
        .join(format!(
            "slg_result_empty_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("建临时目录");
    let mut ipf = Vec::from(*b"IPF ");
    ipf.extend_from_slice(&0u32.to_le_bytes());
    std::fs::write(dir.join("gadat000.pak"), &ipf).expect("写空 IPF");

    let assets = crate::assets_source::Assets::open_dir(&dir).expect("空 IPF 应可打开");
    let err = SlgResultScene::start(
        &assets,
        &synthetic_soa(),
        &synthetic_records(),
        &synthetic_blob(),
    )
    .err()
    .expect("空容器里没有 Result.tbl，start 必须返回 Err");
    assert!(err.contains("Result.tbl"), "错误信息应指出 Result.tbl：{err}");
    assert!(!err.is_empty());

    // 不存在的数据目录：Assets 构造失败（Err），不会 panic。
    let missing = crate::assets_source::Assets::open_dir(&dir.join("does_not_exist"));
    assert!(missing.is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------
// 4. 输入 / 退场
// ---------------------------------------------------------------------------

#[test]
fn esc_or_click_exits_after_fade_and_other_events_ignored() {
    let Some(assets) = real_assets() else {
        eprintln!("跳过：无真实数据（D:\\ga\\Dat / GA_DAT_DIR）");
        return;
    };

    // ① 未按前：busy=false / is_done=false；其它事件一律忽略。
    let mut scene = scene_for_tests(&assets);
    assert!(!scene.busy() && !scene.is_done());
    for ev in [
        InputEvent::Confirm,
        InputEvent::PointerCancel,
        InputEvent::PointerMove { x: 320.0, y: 240.0 },
        InputEvent::PointerDown { x: 320.0, y: 240.0 },
        InputEvent::PointerUp { x: 320.0, y: 240.0 },
        InputEvent::Wheel { delta: 1 },
        InputEvent::ToggleUi,
        InputEvent::ToggleAuto,
        InputEvent::Quit,
        InputEvent::Up,
        InputEvent::PointerLeave,
        InputEvent::BacklogPrev,
        InputEvent::SkipHeld(true),
    ] {
        scene.handle(ev);
    }
    assert!(!scene.busy(), "其它事件不得触发退场");
    assert!(!scene.is_done());
    for _ in 0..10 {
        scene.tick(1.0 / 60.0);
    }
    assert!(!scene.busy() && !scene.is_done(), "入场/停留期间不 busy");

    // ② ESC → 退场：busy=true；淡出走真实 rat 的 fade_in(69)→fade_out(118)，约 49 tick。
    scene.handle(InputEvent::Cancel);
    assert!(scene.busy(), "按 ESC 后退场中 busy 必须 true");
    assert!(!scene.is_done(), "刚按 ESC 不得立刻 done（要播完淡出）");
    scene.tick(1.0 / 60.0);
    assert!(scene.busy() && !scene.is_done(), "淡出第一拍不应结束");

    // 退场中途再点击 / 再按 ESC：忽略（不重启、不打断、不 panic）。
    let mid_tick = scene.effect_tick;
    scene.handle(InputEvent::Click { x: 10.0, y: 10.0 });
    scene.handle(InputEvent::Cancel);
    scene.handle(InputEvent::Confirm);
    assert!(scene.busy());
    assert!(scene.effect_tick >= mid_tick);

    let mut guard = 0;
    while !scene.is_done() && guard < 600 {
        scene.tick(1.0 / 60.0);
        guard += 1;
    }
    assert!(scene.is_done(), "应在 600 拍内退场完成（实际 {guard}）");
    assert!(!scene.busy(), "退场完成后 busy 必须回到 false");
    assert_eq!(scene.effect_tick, 118, "退场终点 = .rat fade_out=118");
    assert_eq!(scene.phase, Phase::Hidden);
    assert!(guard <= 120, "49 tick 的淡出应在约 1 秒内走完，实际 {guard} 拍");

    // 粘性：完成后 tick / handle 都不改变 is_done、不 panic。
    scene.tick(1.0);
    scene.handle(InputEvent::Cancel);
    scene.handle(InputEvent::Click { x: 320.0, y: 240.0 });
    assert!(scene.is_done() && !scene.busy());
    assert_eq!(scene.effect_tick, 118);

    // ③ Click 同样触发退场（任意点击，M1 简化；原版是按钮 350 命中）。
    let mut clicked = scene_for_tests(&assets);
    clicked.handle(InputEvent::Click { x: 320.0, y: 240.0 });
    assert!(clicked.busy() && !clicked.is_done());
    let mut guard = 0;
    while !clicked.is_done() && guard < 600 {
        clicked.tick(1.0 / 60.0);
        guard += 1;
    }
    assert!(clicked.is_done(), "Click 路径也必须退场完成");
    assert!(!clicked.busy());

    // ④ 入场没走完就按 ESC：SetEffect(2) 把播放头放到 fade_in 再走淡出，同样能完成。
    let mut early = scene_for_tests(&assets);
    early.tick(1.0 / 60.0);
    assert_eq!(early.phase, Phase::FadingIn, "只推了一拍，还在入场");
    early.handle(InputEvent::Cancel);
    assert!(early.busy());
    assert_eq!(early.effect_tick, 69, "SetEffect(2) 播放头 = fade_in");
    let mut guard = 0;
    while !early.is_done() && guard < 600 {
        early.tick(1.0 / 60.0);
        guard += 1;
    }
    assert!(early.is_done() && !early.busy());
}

// ---------------------------------------------------------------------------
// 5. GPU 释放（假后端，无需真实 Renderer）
// ---------------------------------------------------------------------------

struct FakeGpu {
    freed: Vec<TextureId>,
}

impl GpuRelease for FakeGpu {
    fn free_texture(&mut self, id: TextureId) {
        self.freed.push(id);
    }
}

#[test]
fn release_gpu_is_idempotent_without_gpu() {
    // 没有真实数据时跳过（scene 的构造需要真实 Result.tbl/ppscr00.rat）。
    let Some(assets) = real_assets() else {
        eprintln!("跳过：无真实数据（D:\\ga\\Dat / GA_DAT_DIR）");
        return;
    };
    let mut scene = scene_for_tests(&assets);
    let mut fake = FakeGpu { freed: Vec::new() };

    // 还没上传过（从未 sprites）→ 第一次 release 是空操作。
    scene.release_with(&mut fake);
    assert!(fake.freed.is_empty(), "没上传过不应释放任何句柄");
    assert!(!scene.gpu_ready);

    // 模拟首次 sprites() 上传后的句柄表（无 GPU；只验证释放循环与幂等）。
    scene.gpu_ready = true;
    scene.rat_ids = vec![Some(TextureId(1)), None, Some(TextureId(2))];
    scene.digit_ids = vec![Some(TextureId(10)), None, Some(TextureId(12))];
    scene.hyphen_id = Some(TextureId(20));
    scene.hint_id = Some(TextureId(30));

    scene.release_with(&mut fake);
    assert_eq!(
        fake.freed,
        vec![
            TextureId(1),
            TextureId(2),
            TextureId(10),
            TextureId(12),
            TextureId(20),
            TextureId(30),
        ],
        "每个已上传句柄恰好释放一次，None 跳过"
    );
    assert!(!scene.gpu_ready);
    assert!(scene.rat_ids.is_empty());
    assert!(scene.digit_ids.is_empty());
    assert!(scene.hyphen_id.is_none());
    assert!(scene.hint_id.is_none());

    // 幂等：第二次 release 不再释放任何东西（不 panic、不重复 free）。
    scene.release_with(&mut fake);
    assert_eq!(fake.freed.len(), 6, "重复 release 不得重复释放");
    assert!(!scene.gpu_ready);

    // 释放后帧/输入状态不被破坏。
    assert!(!scene.busy() && !scene.is_done());
    assert_eq!(scene.display_cells(), expected_cells());
}

}
