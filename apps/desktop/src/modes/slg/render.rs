//! SLG M1 **占位 HUD/画面**（640×480，非 1:1）。
//!
//! 2026-12-20（docs/184 → docs/187）：真实 3D 背景已接进 `SlgScene`——[`build_overlay`]
//! 在真实 3D 上叠加 **`SLGF_32` 真实 HUD 首帧确定项第一版**（`build_real_hud`：控制台
//! `pgcbase/pgcbt01..07/pgcpad0/1` + 右上 `pgtbase`/7 槽 `pgtime` + 左列 `pgubar/pgubt`，
//! CPU 预乘 blit 到透明 Canvas；左上角仅留一小块 M1 占位规则护栏标签）；真实 HUD 资源
//! 加载失败时才回退旧的紧凑 M1 占位护栏条。f/B/L 态、按钮点击、雷达（默认隐藏、点击展开）、
//! pgured/pgumax(.rat) 已接；未接元素（pgcpad0B、消息窗、动态 UnitStatus 等）见 `hud.rs`
//! 顶部——**仍不是完整原版 HUD**。
//! [`build`] 仍是无 GPU 测试 sink 与 3D 不可用时的旧实色占位画面（深色底 + 两块面板 +
//! 完整调试列表 + 文字 + HP 条），单元测试基线不变。
//! 文字用 `fmt-font` 的系统黑体（与 ADV/标题的占位文字层同源）；无字体时仍画色块/HP 条。
//! 所有文字都标 `M1 开发占位`，不冒充原版 UI。

use fmt_font::render::Canvas;
use fmt_font::SystemFont;

use super::scene::{order_label, SlgScene, ORDER_ATTACK};

const W: u32 = 640;
const H: u32 = 480;

const BG: [u8; 4] = [10, 14, 24, 255];
const TITLE_BG: [u8; 4] = [22, 38, 68, 255];
const TITLE_UNDERLINE: [u8; 4] = [70, 110, 170, 255];
const DIVIDER: [u8; 4] = [45, 62, 96, 255];
const LEFT_PANEL: [u8; 4] = [14, 20, 36, 255];
const RIGHT_PANEL: [u8; 4] = [15, 19, 33, 255];
const BAR_BG: [u8; 4] = [42, 48, 64, 255];
const BAR_AW: [u8; 4] = [80, 220, 125, 255];
const BAR_EF: [u8; 4] = [220, 110, 90, 255];

const C_TITLE: [u8; 3] = [255, 220, 90];
const C_CYAN: [u8; 3] = [120, 205, 255];
const C_TEXT: [u8; 3] = [190, 205, 225];
const C_DIM: [u8; 3] = [130, 145, 170];
const C_AW: [u8; 3] = [155, 240, 175];
const C_EF: [u8; 3] = [255, 175, 145];
const C_DEAD: [u8; 3] = [165, 100, 105];
const C_AIMED: [u8; 3] = [255, 215, 95];
const C_HINT: [u8; 3] = [255, 232, 130];
/// docs/245：预览 HUD 的 MU101 低血/被击毁提示色（红；复用 docs/208 pgured 思路但不闪）。
const C_BAD: [u8; 3] = [255, 120, 120];

fn fill_rect(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, rgba: [u8; 4]) {
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(c.width as i32);
    let y1 = (y + h).min(c.height as i32);
    for yy in y0..y1 {
        for xx in x0..x1 {
            let at = ((yy as u32 * c.width + xx as u32) * 4) as usize;
            if at + 4 <= c.pixels.len() {
                c.pixels[at..at + 4].copy_from_slice(&rgba);
            }
        }
    }
}

fn blend_px(c: &mut Canvas, x: i32, y: i32, rgb: u32, alpha: u32) {
    if alpha == 0 || x < 0 || y < 0 || x >= c.width as i32 || y >= c.height as i32 {
        return;
    }
    let sa = alpha.min(255);
    let inv = 255 - sa;
    let di = ((y as u32 * c.width + x as u32) * 4) as usize;
    if di + 4 > c.pixels.len() {
        return;
    }
    let sr = (rgb >> 16) & 0xFF;
    let sg = (rgb >> 8) & 0xFF;
    let sb = rgb & 0xFF;
    c.pixels[di] = ((sr * sa + 127) / 255 + (u32::from(c.pixels[di]) * inv + 127) / 255).min(255) as u8;
    c.pixels[di + 1] = ((sg * sa + 127) / 255 + (u32::from(c.pixels[di + 1]) * inv + 127) / 255).min(255) as u8;
    c.pixels[di + 2] = ((sb * sa + 127) / 255 + (u32::from(c.pixels[di + 2]) * inv + 127) / 255).min(255) as u8;
    c.pixels[di + 3] = (sa + (u32::from(c.pixels[di + 3]) * inv + 127) / 255).min(255) as u8;
}

fn draw_line_alpha(c: &mut Canvas, p0: (f32, f32), p1: (f32, f32), rgb: u32, alpha: u32) {
    if alpha == 0 {
        return;
    }
    let mut x0 = p0.0.round() as i32;
    let mut y0 = p0.1.round() as i32;
    let x1 = p1.0.round() as i32;
    let y1 = p1.1.round() as i32;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        blend_px(c, x0, y0, rgb, alpha);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

/// 绘制 `sub_46BC20`（3D 圆环、坐标轴与单位标记）及 `sub_46CA90`（2D 俯视外框、扫描线与 3×3 单位点）。
/// 仅在 `radar.visible == true` 且非 `Collapsed` / 滑入滑出态时调用。
fn draw_radar_overlay(
    c: &mut Canvas,
    radar: &super::hud::HudRadarState,
    input: &super::hud::RadarOverlayInput,
) {
    use super::hud::{
        radar_2d_faction_rgb, radar_2d_project_to_panel, radar_2d_sweep_line, radar_axes_3d,
        radar_blink_alpha, radar_clamp_marker_size, radar_faction_rgb, radar_in_3d_range,
        radar_marker_triangle_local, radar_project_3d_view, radar_project_to_panel,
        radar_range_from_camera_dist, radar_ring_outline_points_3d, radar_transform_vec3_3x3,
        radar_unfold_scale, HudRadarPhase, RADAR_AXIS_RGB, RADAR_GRID_RADIUS_X, RADAR_GRID_RGB,
    };
    let steady = matches!(radar.phase, HudRadarPhase::Open);
    if radar.ring_alpha > 0.0 {
        let (sx, sy) = radar_unfold_scale(radar.ring_alpha, steady);
        let a_ring = (radar.ring_alpha * 160.0).round() as u32;
        let a_axis = (radar.ring_alpha * 192.0).round() as u32;
        let pts = radar_ring_outline_points_3d(sx, sy, input.camera_pitch);
        for w in pts.windows(2) {
            draw_line_alpha(c, w[0], w[1], RADAR_GRID_RGB, a_ring);
        }
        // 注：原版 sub_46BC20 无半半径内环（构造 sub_46A860 只预计算半径 100 的三正交
        // 大圆 + XZ 三角扇填充盘）；旧自创内环已删。大圆其余两面与填充盘尚未接，见 docs/290。
        // 三维世界坐标轴 X/Y/Z（sub_46BC20 L74267–74302，随 yaw/pitch 旋转投影）
        for (p0, p1) in radar_axes_3d(sx, sy, input.camera_yaw, input.camera_pitch) {
            draw_line_alpha(c, p0, p1, RADAR_AXIS_RGB, a_axis);
        }
        let range = radar_range_from_camera_dist(input.camera_dist).max(1.0);
        // 3D 雷达同样绘制水平扫描线（sub_46BC20 L74337–74361）
        let (sw0, sw1) = radar_2d_sweep_line(sx, sy, input.sweep_y);
        draw_line_alpha(c, sw0, sw1, 0x00_80FF, (radar.ring_alpha * 96.0).round() as u32);
        for m in &input.markers {
            let Some(rgb) = radar_faction_rgb(m.type_hi, m.subtype) else {
                continue;
            };
            let dx = m.pos[0] - input.camera_target[0];
            let dy = m.pos[1] - input.camera_target[1];
            let dz = m.pos[2] - input.camera_target[2];
            if !radar_in_3d_range(dx, dy, dz, range) {
                continue;
            }
            let (rx, ry) =
                radar_project_3d_view(dx, dy, dz, input.camera_yaw, input.camera_pitch);
            // sub_46BC20 L74536/L74561：单位三角与中心点 X 半径均使用 74.0（68.0 仅用于 L74321 线段缓冲）
            let (px, py) = radar_project_to_panel(rx / range, ry / range, sx, sy, RADAR_GRID_RADIUS_X);
            let blink = if m.selected { radar_blink_alpha(input.time_s) } else { 1.0 };
            let a_unit = (radar.ring_alpha * blink * 255.0).round() as u32;
            let (mw, md) = radar_clamp_marker_size(m.bbox_dx, m.bbox_dz);
            let tri = radar_marker_triangle_local(mw, md);
            let mut tv = [(0.0_f32, 0.0_f32); 3];
            for (i, v) in tri.iter().enumerate() {
                let rv = radar_transform_vec3_3x3(*v, &m.matrix);
                let (vx, vy) = radar_project_3d_view(
                    dx + rv[0],
                    dy + rv[1],
                    dz + rv[2],
                    input.camera_yaw,
                    input.camera_pitch,
                );
                tv[i] = radar_project_to_panel(vx / range, vy / range, sx, sy, RADAR_GRID_RADIUS_X);
            }
            draw_line_alpha(c, tv[0], tv[1], rgb, a_unit);
            draw_line_alpha(c, tv[1], tv[2], rgb, a_unit);
            draw_line_alpha(c, tv[2], tv[0], rgb, a_unit);
            // sub_46BC20 L74580–74585：中心点标记（D3DPT_POINTLIST）
            blend_px(c, px.round() as i32, py.round() as i32, rgb, a_unit);
        }
    }
    if radar.alt_alpha > 0.0 {
        let (sx, sy) = radar_unfold_scale(radar.alt_alpha, steady);
        let a_2d = (radar.alt_alpha * 192.0).round() as u32;
        let tl = radar_2d_project_to_panel(-1.0, 1.0, 2.0, 2.0, sx, sy);
        let tr = radar_2d_project_to_panel(1.0, 1.0, 2.0, 2.0, sx, sy);
        let br = radar_2d_project_to_panel(1.0, -1.0, 2.0, 2.0, sx, sy);
        let bl = radar_2d_project_to_panel(-1.0, -1.0, 2.0, 2.0, sx, sy);
        draw_line_alpha(c, tl, tr, RADAR_GRID_RGB, a_2d);
        draw_line_alpha(c, tr, br, RADAR_GRID_RGB, a_2d);
        draw_line_alpha(c, br, bl, RADAR_GRID_RGB, a_2d);
        draw_line_alpha(c, bl, tl, RADAR_GRID_RGB, a_2d);
        let (sw0, sw1) = radar_2d_sweep_line(sx, sy, input.sweep_y);
        draw_line_alpha(c, sw0, sw1, 0x00_80FF, (radar.alt_alpha * 128.0).round() as u32);
        let map_w = (input.map_half_w * 2.0).max(1.0);
        let map_h = (input.map_half_h * 2.0).max(1.0);
        for m in &input.markers {
            let Some(rgb) = radar_2d_faction_rgb(m.type_hi, m.subtype, false) else {
                continue;
            };
            let (px, py) = radar_2d_project_to_panel(m.pos[0], m.pos[2], map_w, map_h, sx, sy);
            let blink = if m.selected { radar_blink_alpha(input.time_s) } else { 1.0 };
            let a_unit = (radar.alt_alpha * blink * 255.0).round() as u32;
            let cx = px.round() as i32;
            let cy = py.round() as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    blend_px(c, cx + dx, cy + dy, rgb, a_unit);
                }
            }
        }
    }
}

fn text_width(font: &SystemFont, text: &str) -> i32 {
    text.chars()
        .map(|ch| font.advance(ch).round().max(1.0) as i32)
        .sum()
}

/// 画一行文字（超宽按像素截断，不越界）。返回结束的 x。
fn draw_text(
    canvas: &mut Canvas,
    font: &SystemFont,
    x: i32,
    y: i32,
    text: &str,
    color: [u8; 3],
    max_w: i32,
) -> i32 {
    let mut cx = x;
    for ch in text.chars() {
        let adv = font.advance(ch).round().max(1.0) as i32;
        if max_w > 0 && cx - x + adv > max_w {
            break;
        }
        if let Some(bmp) = font.rasterize_supersampled(ch, 1) {
            canvas.draw_glyph(&bmp, cx, y, color, 1.0);
        }
        cx += adv;
    }
    cx
}

fn draw_right(canvas: &mut Canvas, font: &SystemFont, right: i32, y: i32, text: &str, color: [u8; 3]) {
    let w = text_width(font, text);
    draw_text(canvas, font, right - w, y, text, color, 0);
}

fn fmt_mmss(secs: f32) -> String {
    let s = secs.max(0.0).ceil() as i64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// 紧凑单行排版（9 个 AW 的 mp01_2_1）用的单字命令标签。
fn order_char(order: u8) -> &'static str {
    match order {
        1 => "待",
        2 => "移",
        3 => "攻",
        4 => "必",
        5 => "护",
        6 => "补",
        7 => "修",
        _ => "?",
    }
}

/// `fmt-font` 的 `Canvas` 是预乘 alpha，`rt-gfx` 用直通混合 —— 上传前反预乘
/// （与 `modes/adv/mod.rs::unpremultiply`、`modes/title/state.rs::unpremultiply_alpha` 同一条换算；
/// 那两处是各模块私有函数，这里抄一份保持 slg 模块自包含）。
pub(super) fn unpremultiply(mut pixels: Vec<u8>) -> Vec<u8> {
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

/// 叠加在真实 3D 上的 M1 占位 HUD 用的预乘颜色（`fmt-font::Canvas` 是预乘 alpha）。
fn premul(rgb: [u8; 3], a: u8) -> [u8; 4] {
    let f = |v: u8| ((u32::from(v) * u32::from(a)) / 255) as u8;
    [f(rgb[0]), f(rgb[1]), f(rgb[2]), a]
}

/// 真实 3D 背景上的紧凑 M1 占位护栏 HUD（docs/184）。
/// 透明背景 + 顶栏/两条信息行 + 底部提示条；不画旧 2D 占位的大面板/单位列表，
/// 让真实 3D 舰船可见。文字仍明确标 M1 占位、非 1:1；`build` 的旧占位画面保留给
/// 无 GPU 的测试 sink 与 3D 不可用时的回退。
pub(super) fn build_overlay(
    scene: &SlgScene,
    hud: Option<&super::hud::SlgHud>,
    font_body: Option<&SystemFont>,
    font_title: Option<&SystemFont>,
) -> Canvas {
    if let Some(hud) = hud {
        return build_real_hud(scene, hud, font_body);
    }
    let mut c = Canvas::filled(W, H, [0, 0, 0, 0]);
    let (aw_alive, ef_alive) = scene.living();
    // ---- 顶栏（不透明）----
    fill_rect(&mut c, 0, 0, W as i32, 26, TITLE_BG);
    fill_rect(&mut c, 0, 26, W as i32, 1, TITLE_UNDERLINE);
    let table_stem = scene.table_name().trim_end_matches(".tbl");
    let title = format!("SLG M1 占位 · {table_stem} · 真实 3D 背景");
    if let Some(ft) = font_title {
        draw_text(&mut c, ft, 8, 1, &title, C_TITLE, 460);
    }
    // 信息行（y27..62）半透明深色条，亮色文字在 3D 上可读。
    fill_rect(&mut c, 0, 27, W as i32, 35, premul([10, 14, 24], 176));
    if let Some(fb) = font_body {
        draw_right(&mut c, fb, 632, 6, "HUD 占位 · 非 1:1", C_DIM);
        let left1 = format!(
            "剩余 {:.0}s / {:.0}s   dt={:.4}s（16帧均值, 钳{:.2}）",
            scene.timer_remaining().ceil(),
            scene.initial_timer_seconds(),
            scene.smooth_dt_seconds(),
            0.16
        );
        draw_text(&mut c, fb, 8, 31, &left1, C_TEXT, 400);
        draw_right(
            &mut c,
            fb,
            632,
            31,
            &format!("AW {aw_alive}/{}  EF {ef_alive}/{}", scene.aw_total(), scene.ef_total()),
            C_CYAN,
        );
        let code = scene.last_code();
        let left2 = if scene.awaiting_order() {
            "等待指令（未开打）  f=0".to_string()
        } else {
            match code {
                Some(code) => format!(
                    "code={code} {}  f={}",
                    if code <= 5 { "（胜）" } else { "（负）" },
                    scene.frame_count()
                ),
                None => format!("code=-- 进行中  f={}", scene.frame_count()),
            }
        };
        draw_text(&mut c, fb, 8, 46, &left2, if code.is_some() { C_AIMED } else { C_TEXT }, 300);
        let right2 = if !scene.busy() {
            "已收尾 → outcome 待取".to_string()
        } else if scene.awaiting_order() {
            "冻结在 frame 0，等第一条指令".to_string()
        } else if code.is_some() {
            format!("收尾 {:.2}/0.60s（ctx+428）", scene.finish_elapsed_seconds())
        } else {
            format!(
                "击毁 EF {} · 损失 AW {}",
                scene.ef_total() - ef_alive,
                scene.aw_total() - aw_alive
            )
        };
        draw_right(&mut c, fb, 632, 46, &right2, C_DIM);
    }
    fill_rect(&mut c, 0, 62, W as i32, 1, DIVIDER);
    // ---- 底部提示条（y446..480，半透明深色）----
    fill_rect(&mut c, 0, 446, W as i32, 34, premul([10, 14, 24], 205));
    if let Some(fb) = font_body {
        if scene.awaiting_order() {
            draw_text(&mut c, fb, 8, 446, "Enter / 左键：全军攻击并开打（M1 占位规则）", C_HINT, 430);
            draw_text(&mut c, fb, 8, 462, "Esc：不下令开打（看失败占位）", C_DIM, 300);
        } else {
            draw_text(&mut c, fb, 8, 446, "Enter / 左键：全军攻击（M1 占位规则）", C_HINT, 430);
            draw_text(&mut c, fb, 8, 462, "M1 占位：命中100% · 0.5s/发 · 非 1:1", C_DIM, 360);
        }
        draw_right(&mut c, fb, 632, 462, "3D: 真实模型 · au 帧 · Light 方向", C_DIM);
    }
    c
}

/// 把一张已解码的 T32（直通 RGBA）按预乘 alpha 叠到透明 Canvas（Canvas 是预乘 RGBA）。
/// 说明：原版 `CGObj::Render` 用 D3D 直通混合（SRC_ALPHA/INVSRCALPHA）；这里先在 CPU 预乘，
/// 再经既有 `unpremultiply → GPU 直通混合` 路径合成到真实 3D 之上，与旧 overlay 相同口径。
fn blit_hud_tex(c: &mut Canvas, tex: &super::hud::HudTex, x: i32, y: i32, alpha_num: u32) {
    let sw = tex.surface.width as i32;
    let sh = tex.surface.height as i32;
    let cw = c.width as i32;
    let ch = c.height as i32;
    for sy in 0..sh {
        let yy = y + sy;
        if yy < 0 || yy >= ch {
            continue;
        }
        for sx in 0..sw {
            let xx = x + sx;
            if xx < 0 || xx >= cw {
                continue;
            }
            let si = ((sy as u32 * tex.surface.width + sx as u32) * 4) as usize;
            let Some(px) = tex.surface.pixels.get(si..si + 4) else {
                continue;
            };
            // docs/195：pgcbase/pgcbt01 开场淡入按 0..=255 的 alpha_num 缩放源 alpha；
            // alpha_num=255 时与原 blit 完全相同（满 alpha 后逐字节不变）。
            let sa = if alpha_num >= 255 {
                u32::from(px[3])
            } else {
                (u32::from(px[3]) * alpha_num + 127) / 255
            };
            if sa == 0 {
                continue;
            }
            let di = ((yy as u32 * c.width + xx as u32) * 4) as usize;
            let inv = 255 - sa;
            let da = u32::from(c.pixels[di + 3]);
            for k in 0..3 {
                let src = (u32::from(px[k]) * sa + 127) / 255;
                let dst = (u32::from(c.pixels[di + k]) * inv + 127) / 255;
                c.pixels[di + k] = (src + dst).min(255) as u8;
            }
            c.pixels[di + 3] = (sa + (da * inv + 127) / 255).min(255) as u8;
        }
    }
}

/// docs/208：把真实 `.rat` 的一帧（`rt-rat-scene::ScenePlan` 的四边形：已按关键帧插值的
/// pt/stretch/alpha）缩放到目标矩形并 alpha 混合到 HUD 画布。用于 `pgured/pgumax`
/// 实心方块闪烁；采样为最近邻（纹理是纯色，视觉与线性一致），混合公式同 `blit_hud_tex`。
fn blit_rat_quad(c: &mut Canvas, rat: &super::hud::HudRat, q: &rt_rat_scene::SceneQuad) {
    if !q.visible || q.alpha == 0 {
        return;
    }
    let dest = q.dest;
    if dest.w == 0 || dest.h == 0 {
        return;
    }
    let sw = rat.surface.width as i64;
    let sh = rat.surface.height as i64;
    if sw <= 0 || sh <= 0 {
        return;
    }
    let dw = dest.w as i64;
    let dh = dest.h as i64;
    let cw = c.width as i32;
    let ch = c.height as i32;
    let tr = (q.tint >> 16) & 0xFF;
    let tg = (q.tint >> 8) & 0xFF;
    let tb = q.tint & 0xFF;
    for dy in 0..dh {
        let yy = dest.y + dy as i32;
        if yy < 0 || yy >= ch {
            continue;
        }
        let sy = ((dy * sh) / dh).min(sh - 1);
        for dx in 0..dw {
            let xx = dest.x + dx as i32;
            if xx < 0 || xx >= cw {
                continue;
            }
            let sx = ((dx * sw) / dw).min(sw - 1);
            let si = ((sy * sw + sx) * 4) as usize;
            let Some(px) = rat.surface.pixels.get(si..si + 4) else {
                continue;
            };
            let sa = (u32::from(px[3]) * u32::from(q.alpha) + 127) / 255;
            if sa == 0 {
                continue;
            }
            let di = ((yy as u32 * c.width + xx as u32) * 4) as usize;
            let inv = 255 - sa;
            let src = [
                (u32::from(px[0]) * tr + 127) / 255,
                (u32::from(px[1]) * tg + 127) / 255,
                (u32::from(px[2]) * tb + 127) / 255,
            ];
            for k in 0..3 {
                let s = (src[k] * sa + 127) / 255;
                let d = (u32::from(c.pixels[di + k]) * inv + 127) / 255;
                c.pixels[di + k] = (s + d).min(255) as u8;
            }
            let da = u32::from(c.pixels[di + 3]);
            c.pixels[di + 3] = (sa + (da * inv + 127) / 255).min(255) as u8;
        }
    }
}

/// 真实 HUD 第一版（docs/185 §2.7 的 1–5 确定项；docs/187）：
/// 透明底，按 T32 头 priority 升序 CPU blit 原版 `SLGF_32` 贴图——控制台
/// `pgcbase/pgcbt01..07/pgcpad0/1`、右上 `pgtbase` + 7 槽 `pgtime`（剩余时间 000:00.00）、
/// 左列 `pgubar0..5` + `pgubt1..6_0`（有 AW 单位的槽），并叠加 f/B/L 态、按钮点击状态、
/// 雷达（`visible` 时）与 pgured/pgumax(.rat)；未接消息窗/UnitStatus 等（见 hud.rs 顶部）。
/// 左上角仅保留一个半透明 **M1 占位规则护栏小标签**（明确「M1 占位规则 · 真实 HUD 首帧部分 · 非 1:1」
/// + AW/EF 存活数 + Enter/Esc 提示）；不是原版 HUD 元素，真实 HUD 齐备且 M2 规则接管后删除。
pub(super) fn build_real_hud(scene: &SlgScene, hud: &super::hud::SlgHud, font_body: Option<&SystemFont>) -> Canvas {
    let mut c = Canvas::filled(W, H, [0, 0, 0, 0]);
    let mut layers: Vec<(u32, u32, i32, i32, &super::hud::HudTex)> = Vec::new();
    let mut seq = 0u32;
    // docs/190：真实 HUD 焦点态（f）/手柄按下态（L）。鼠标位置来自 SlgScene::hud_mouse（内容坐标），
    // 拖动中的手柄由 cam_drag_pad 决定；f/L 都是 SLGF_32 真实 T32（不是缩放/自绘），替换静息态绘制。
    let mouse = scene.hud_mouse();
    let pad_drag = scene.cam_drag_pad();
    let hit = |t: &super::hud::HudTex| -> bool {
        mouse.is_some_and(|[mx, my]| {
            let w = t.surface.width as f32;
            let h = t.surface.height as f32;
            mx >= t.x as f32 && mx < t.x as f32 + w && my >= t.y as f32 && my < t.y as f32 + h
        })
    };
    let state_tex = |base: &super::hud::HudTex, suffix: &str| -> Option<&super::hud::HudTex> {
        let stem = base.name.strip_suffix(".t32").unwrap_or(&base.name);
        let want = format!("{stem}{suffix}.t32");
        hud.hover
            .iter()
            .chain(hud.pad_pressed.iter())
            .chain(hud.disabled.iter())
            .chain(hud.bar_expanded_f.iter())
            .chain(hud.bar_collapsed_f.iter())
            .chain(hud.icons_mid_f.iter())
            .chain(hud.icons_low_f.iter())
            .find(|t| t.name == want)
    };
    // docs/204：底部细条点击折叠（sub_45B290）：
    // - Collapsed：仅绘制 pgcbt00 / 悬停 pgcbt00f；pgcbase、pgcbt01..07、pgcpad0/1 全部不画/不命中。
    // - Collapsing：底条仍 pgcbt01/01f 全亮，其余控制台项按 200ms 淡出（alpha 在下方 blit 处乘）。
    // - Expanding：底条已换回 pgcbt01/01f 全亮，其余项按 200ms 淡入。
    let console_mode = scene.hud_console_mode();
    if console_mode == super::scene::HudConsoleMode::Collapsed {
        if let Some(base) = hud.bar_collapsed.as_ref() {
            let chosen = if hit(base) { hud.bar_collapsed_f.as_ref().unwrap_or(base) } else { base };
            layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
            seq += 1;
        }
    } else {
        let (zoom_in_disabled, zoom_out_disabled) = scene.hud_zoom_disabled();
        for t in &hud.console {
            let stem = t.name.strip_suffix(".t32").unwrap_or(&t.name);
            let is_disabled =
                (stem == "pgcbt04" && zoom_in_disabled) || (stem == "pgcbt05" && zoom_out_disabled);
            let pressed = (stem == "pgcpad1" && pad_drag == Some(true)) || (stem == "pgcpad0" && pad_drag == Some(false));
            let chosen = if is_disabled {
                state_tex(t, "B").unwrap_or(t)
            } else if pressed {
                state_tex(t, "L").unwrap_or(t)
            } else if hit(t) {
                state_tex(t, "f").unwrap_or(t)
            } else {
                t
            };
            layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
            seq += 1;
        }
    }
    if let Some(t) = &hud.time_base {
        layers.push((t.priority, seq, t.x, t.y, t));
        seq += 1;
    }
    // docs/289：雷达 `[Radar]` 贴图（pgrbase/pgrbtn0..2(f)）。默认 `visible=false`（对应 `sub_46A860` `a4=0`），
    // 不影响既有 10 条 `slg_hud_selftest` 哈希；激活后按 `HudRadarPhase` 绘制滑入/滑出/按钮悬停。
    let radar = scene.hud_radar();
    let radar_panel_alpha = (radar.panel_alpha() * 255.0).round() as u32;
    if radar.visible {
        use super::hud::HudRadarPhase;
        match radar.phase {
            HudRadarPhase::Collapsed => {
                if let Some(b0) = hud.radar_btn0.as_ref() {
                    let chosen = if hit(b0) { hud.radar_btn0_f.as_ref().unwrap_or(b0) } else { b0 };
                    layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
                    seq += 1;
                }
            }
            HudRadarPhase::SlidingIn { .. } => {
                if let (Some(base), Some(px)) = (hud.radar_base.as_ref(), radar.panel_x()) {
                    layers.push((base.priority, seq, px, base.y, base));
                    seq += 1;
                }
                if let Some(b0) = hud.radar_btn0.as_ref() {
                    layers.push((b0.priority, seq, b0.x, b0.y, b0));
                    seq += 1;
                }
            }
            HudRadarPhase::FadingIn { .. }
            | HudRadarPhase::Open
            | HudRadarPhase::SwitchingMode { .. }
            | HudRadarPhase::FadingOut { .. } => {
                if let Some(base) = hud.radar_base.as_ref() {
                    layers.push((base.priority, seq, base.x, base.y, base));
                    seq += 1;
                }
                if let Some(b1) = hud.radar_btn1.as_ref() {
                    let chosen = if hit(b1) { hud.radar_btn1_f.as_ref().unwrap_or(b1) } else { b1 };
                    layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
                    seq += 1;
                }
                if let Some(b2) = hud.radar_btn2.as_ref() {
                    let chosen = if hit(b2) { hud.radar_btn2_f.as_ref().unwrap_or(b2) } else { b2 };
                    layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
                    seq += 1;
                }
            }
            HudRadarPhase::SlidingOut { .. } => {
                if let (Some(base), Some(px)) = (hud.radar_base.as_ref(), radar.panel_x()) {
                    layers.push((base.priority, seq, px, base.y, base));
                    seq += 1;
                }
                if let Some(b1) = hud.radar_btn1.as_ref() {
                    layers.push((b1.priority, seq, b1.x, b1.y, b1));
                    seq += 1;
                }
            }
        }
    }
    let aw_slots = scene.aw_slot_count();
    for i in 0..hud.bars.len().min(aw_slots) {
        let t = &hud.bars[i];
        layers.push((t.priority, seq, t.x, t.y, t));
        seq += 1;
    }
    // docs/202：ShortCut 每槽图标按单位 HP 比例三态（sub_46E940 L76251-76461）：
    // r>0.5→_0；0.25<r≤0.5→_1（中血）；r≤0.25→_2（低血）；解析失败/最大HP≤0→_2B（失效）。
    // 悬停占用槽时对应 `_0f/_1f/_2f`（_2B 无 f）。pgured/pgumax .rat 与 PrimeObj 细血条仍后置。
    let slot_hps = scene.aw_slot_hps();
    for i in 0..hud.icons.len().min(aw_slots) {
        let state = slot_hps.get(i).map(|&(hp, max_hp)| super::hud::hp_icon_state(hp, max_hp)).unwrap_or(3);
        let base = match state {
            0 => hud.icons.get(i),
            1 => hud.icons_mid.get(i),
            2 => hud.icons_low.get(i),
            _ => hud.icons_broken.get(i),
        };
        let Some(t) = base else { continue };
        let chosen = if hit(&hud.icons[i]) { state_tex(t, "f").unwrap_or(t) } else { t };
        layers.push((chosen.priority, seq, chosen.x, chosen.y, chosen));
        seq += 1;
    }
    // docs/198：占用槽悬停光标 `pgusel`（ShortCut #7，10×18 @(42,295) prio33024）。
    // 原版 `sub_46E940`→`sub_46FBC0` L76837-90：仅占用槽（state!=6）、悬停命中且 `!ctx[8856]`
    // （本实现映射为 `hud_slots_frozen()` = 已判定 code 或 finished）才显示；绝对 Move 到 (42,295+30i)。
    if !scene.hud_slots_frozen() {
        if let Some(sel) = hud.pgusel.as_ref() {
            for i in 0..hud.icons.len().min(aw_slots) {
                if hit(&hud.icons[i]) {
                    let y = sel.y + 30 * i as i32;
                    layers.push((sel.priority, seq, sel.x, y, sel));
                    seq += 1;
                    break;
                }
            }
        }
    }
    // docs/197：ShortCut 每槽低燃料警告 pguem1/pguem2（ShortCut #5/#6 真 T32，9×9 @(34,309) prio33280；
    // 原版 `Move(...,0,30*i,2)` 相对偏移到槽 i）。条件 q=unit+548/+544：q<1e-4→em2、q<0.25→em1、否则隐。
    for (i, (fuel, max_fuel)) in scene.aw_slot_fuels().into_iter().enumerate() {
        let Some(level) = super::hud::fuel_warning_level(fuel, max_fuel) else {
            continue;
        };
        let t = if level == 2 { hud.em2.as_ref() } else { hud.em1.as_ref() };
        if let Some(t) = t {
            let y = t.y + 30 * i as i32;
            layers.push((t.priority, seq, t.x, y, t));
            seq += 1;
        }
    }
    // 时间数字：7 槽 x 来自 docs/185 §2.2 静态表，y=13；priority 头内 32784。
    const TIME_X: [i32; 7] = [529, 541, 553, 574, 586, 606, 618];
    let digits = super::hud::time_digits_for(scene.timer_remaining());
    for (slot, x) in TIME_X.iter().enumerate() {
        if let Some(t) = hud.digits.get(digits[slot]).and_then(|d| d.as_ref()) {
            layers.push((t.priority, 1000 + slot as u32, *x, 13, t));
        }
    }
    layers.sort_by_key(|(prio, ord, _, _, _)| (*prio, *ord));
    // docs/208：ShortCut `.rat` 闪烁层。条件来自 sub_46E940 L76262-76335：
    // - pgured{i}（红 30×30 prio33121）：槽 i HP/maxHP ≤0.25 时 Show(1)（低血红闪）；
    // - pgumax{i}（绿 22×22 prio33153）：槽 i>0 且 SP≥100 时 Show(1)（满 SP 绿闪）。
    // 播放时钟 scene.hud_rat_tick()（60fps、50 tick 循环）；每帧按真 rat 关键帧插值出错。
    let slot_bars = scene.aw_slot_bars();
    let rat_tick = scene.hud_rat_tick();
    let mut rat_layers: Vec<(u32, usize, &super::hud::HudRat, rt_rat_scene::SceneQuad)> = Vec::new();
    for (slot, u) in slot_bars.iter().enumerate().take(aw_slots) {
        let (show_red, show_green) = super::hud::rat_visibility(slot, u.hp, u.max_hp, u.sp);
        if show_red {
            if let Some(Some(rat)) = hud.rats_red.get(slot) {
                if let Some(q) = rat.plan_quad(rat_tick) {
                    rat_layers.push((rat.rat.priority, slot, rat, q));
                }
            }
        }
        if show_green {
            if let Some(Some(rat)) = hud.rats_green.get(slot) {
                if let Some(q) = rat.plan_quad(rat_tick) {
                    rat_layers.push((rat.rat.priority, 10 + slot, rat, q));
                }
            }
        }
    }
    rat_layers.sort_by_key(|(prio, ord, _, _)| (*prio, *ord));
    let hud_fade = scene.hud_fade_alpha();
    let mut rat_idx = 0usize;
    for (_, _, x, y, t) in layers {
        // 原版 sub_459480 只给控制台底图 pgcbase 与底部细条 pgcbt01 置 SetEffect(1,200ms)。
        let alpha_num = if t.name == "pgrbase.t32" {
            radar_panel_alpha
        } else {
            match console_mode {
            super::scene::HudConsoleMode::Collapsed => 255,
            super::scene::HudConsoleMode::Collapsing { .. } | super::scene::HudConsoleMode::Expanding { .. } => {
                // docs/204：只淡出/淡入控制台项 pgcbase、pgcbt02..07(f)、pgcpad0/1(f/L)；
                // 底条 pgcbt01/00(f) 不参与（全亮）；时间/左列图标/pguem/pgusel 等非控制台层不受影响。
                let is_console_item = t.name.starts_with("pgcbase")
                    || t.name.starts_with("pgcpad")
                    || (t.name.starts_with("pgcbt") && !t.name.starts_with("pgcbt01") && !t.name.starts_with("pgcbt00"));
                if is_console_item {
                    (scene.hud_console_items_alpha() * 255.0).round() as u32
                } else {
                    255
                }
            }
            super::scene::HudConsoleMode::Open => {
                if t.name.starts_with("pgcbase") || t.name.starts_with("pgcbt01") {
                    (hud_fade * 255.0).round() as u32
                } else {
                    255
                }
            }
        }
        };
        // 在第一个 priority 大于 rat priority 的 T32 层之前画 rat（原版同一 CGMan 按 priority 排序：
        // 红 33121/绿 33153 在图标 33024/33026 之上、pguem 33280 之下）。
        while rat_idx < rat_layers.len() && rat_layers[rat_idx].0 < t.priority {
            let (_, _, rat, q) = &rat_layers[rat_idx];
            blit_rat_quad(&mut c, rat, q);
            rat_idx += 1;
        }
        blit_hud_tex(&mut c, t, x, y, alpha_num);
    }
    while rat_idx < rat_layers.len() {
        let (_, _, rat, q) = &rat_layers[rat_idx];
        blit_rat_quad(&mut c, rat, q);
        rat_idx += 1;
    }

    // docs/289：雷达线框叠加层（sub_46BC20 3D 圆环与坐标轴 / sub_46CA90 2D 俯视框）。
    // 默认 `radar.visible == false`，不影响既有 10 条 `slg_hud_selftest` PNG 哈希。
    if radar.visible
        && matches!(
            radar.phase,
            super::hud::HudRadarPhase::FadingIn { .. }
                | super::hud::HudRadarPhase::Open
                | super::hud::HudRadarPhase::SwitchingMode { .. }
                | super::hud::HudRadarPhase::FadingOut { .. }
        )
    {
        let radar_input = scene.radar_overlay_input();
        draw_radar_overlay(&mut c, &radar, &radar_input);
    }

    // docs/205：ShortCut 左列 PrimeObj 细条（sub_46FBC0 L76650-76831；不是 T32）。
    // 每槽 6 根 2px 实心竖条：红 prio33025（当前燃料/光环燃料/光环SP）先画，黄 prio33026
    // （当前HP/光环HP/当前SP）后画盖在上面；槽 i 底边 Y=312+30i，高 20×比例；槽0不画第3根。
    for (slot, u) in slot_bars.iter().enumerate().take(aw_slots) {
        let (yellow, red) = super::hud::prime_bars_for_slot(slot, u);
        for b in &red {
            fill_rect(&mut c, b.x, b.top, 2, b.bottom - b.top, [255, 0, 0, 255]);
        }
        for b in &yellow {
            fill_rect(&mut c, b.x, b.top, 2, b.bottom - b.top, [255, 255, 0, 255]);
        }
    }

    // ---- M1 占位规则护栏小标签（非原版 HUD）----
    // docs/241：玩家真实战斗预览（M 键 / `--slg-preview` / m2key；preview_demo_enabled）时，
    // 复用本护栏的样式/位置改为干净、诚实的预览提示（“真实战斗预览/单舰子集/非原版完整战斗/
    // 不结算原版胜负”），**不**显示任何 `[SLG-DEMO]` debug 横幅或动态 debug 行（下方
    // `debug_m2approach_hud_line()` 对 preview 返回 None）。未按 M 的默认局与旧调试路线
    // （preview=false）继续走原分支，像素/文本逐字节不变。
    if scene.preview_demo_enabled() {
        // docs/251（**仅** `--cam-script m2realjudge`）：复用本预览面板的样式/几何，但文案按“真实判定”
        // 改写（本路线**会**结算：code/win/outcome 都是真的）。`real_judge=false`（预览/旧路线）
        // 走下面原有的字符串 → 预览像素逐字节不变。
        let real_judge = scene.real_judge_demo_enabled();
        // docs/247：预览 HUD 9 行（标题/口径/状态/MU101 HP/WE670 累计/武器规格×2/炮塔角度/按键）。
        // 真机踩坑：docs/245 首版的副行与规格行实测 628px / 971px，被 `draw_text` 的 max_w 像素截断
        // 成半句（“非原版/未接”之类的诚实口径会被切掉）。现在每行都用 `simhei 15px` 实测宽度
        // （`PIL ImageFont.getlength`）控制在 ≤470px，仍落在 512px 面板内、不遮右侧时间；
        // docs/248：新增第 10 行（槽3 WE672 真实状态，实测 447px），行距 16、10 行（y=4..163）
        // → 面板高 164（y=2..166），仍不占旧 debug 横幅的 y=58..174 区域（预览路线本就不画旧横幅），
        // 也不遮 640×480 画布底部的坐标条（y≥446）。
        fill_rect(&mut c, 2, 2, 512, 164, premul([10, 14, 24], 185));
        if let Some(fb) = font_body {
            draw_text(
                &mut c,
                fb,
                6,
                4,
                if real_judge {
                    "真实战斗 + 真实判定 · 非原版完整战斗 · 单舰子集"
                } else {
                    "真实战斗预览 · 非原版完整战斗 · 单舰子集"
                },
                C_HINT,
                470,
            );
            draw_text(
                &mut c,
                fb,
                6,
                20,
                if real_judge {
                    // docs/252：`m2realjudgeloss` 的占位伤害被显式调试压制 → 口径行必须如实改写
                    // （仍然只影响这条新路线；`m2realjudge` 不带该开关时字符串逐字节不变）。
                    if scene.placeholder_damage_suppressed() {
                        "MU101↔MU201 真实子集 ｜ 占位伤害已压制（调试）｜ judge 不冻结"
                    } else {
                        "MU101↔MU201 真实子集 ｜ 其余 17 单位 M1 占位 ｜ judge 不冻结"
                    }
                } else {
                    "MU101 对 MU201 ｜ WE200+WE202 → MU201 ｜ WE670 → MU101"
                },
                C_DIM,
                // docs/251：real_judge 那行实测 472 px，`470` 会把结尾「结」截掉 → 给 500。
                // 面板 512 宽、x=6 起画，500 仍安全（不遮右上时间）。
                500,
            );
            let u201 = scene.unit("MU201").map(|u| (u.hp, u.max_hp)).unwrap_or((0, 0));
            // 状态行：预览结束/等待/进行中。**不显示** code/胜/负/outcome（预览不结算原版胜负）。
            // docs/251：`m2realjudge` 相反 —— 它就是来结算的，状态行显示真实 code/win/outcome。
            let status = if real_judge {
                match (scene.last_code(), scene.win_bit()) {
                    (Some(code), Some(win)) => format!(
                        "判定 code={code} {} · 收尾 {:.2}/0.60s · 胜位 ctx+12684={}",
                        if win { "（胜）" } else { "（负）" },
                        scene.finish_elapsed_seconds(),
                        if win { 1 } else { 0 }
                    ),
                    _ => format!(
                        "真实判定中 f={} · 计时剩 {:.1}s · EF 存活 {}/{}",
                        scene.frame_count(),
                        scene.timer_remaining(),
                        scene.living().1,
                        scene.ef_total()
                    ),
                }
            } else if scene.preview_finished() {
                // docs/245：结束文案按**真实结果**分叉（谁先死就写谁，不预设）。
                match scene.preview_mu101_destroyed() {
                    Some(true) => "预览结束：MU101 被击毁（不结算原版胜负）".to_owned(),
                    _ => "预览结束：MU201 被击毁（不结算原版胜负）".to_owned(),
                }
            } else if scene.awaiting_order() {
                "等待指令 · Enter/左键 开始预览".to_owned()
            } else {
                format!("预览中 f={} · MU201 HP {}/{}", scene.frame_count(), u201.0, u201.1)
            };
            draw_text(&mut c, fb, 6, 36, &status, C_TEXT, 470);
            // docs/245：MU101 HP 行 + 最近一次 WE670 命中反馈（真实数值，不是编的 −345 常量）。
            if let Some((hp, max_hp, fired, hits, last_dmg, last_frame, killed)) =
                scene.preview_we670_hud()
            {
                let line = match (last_dmg, last_frame, killed) {
                    (Some(d), Some(fr), _) => {
                        format!("MU101 HP {hp}/{max_hp} ← WE670 −{d}（f={fr}）")
                    }
                    _ => format!("MU101 HP {hp}/{max_hp}（未被 WE670 命中）"),
                };
                // MU101 低血/被击毁 → 变红（docs/208 pgured 低血红闪思路的简化：不闪，只换色）。
                let color = if killed || hp * 4 <= max_hp.max(1) {
                    C_BAD
                } else {
                    C_TEXT
                };
                draw_text(&mut c, fb, 6, 52, &line, color, 470);
                draw_text(
                    &mut c,
                    fb,
                    6,
                    68,
                    &format!("WE670：发弹 {fired} · 命中 {hits} · 345/发（15 发击毁 MU101）"),
                    C_DIM,
                    470,
                );
            }
            // docs/245/246：MU201 槽0 WE670 真实规格行（射程/容差/散布/冷却/管数 全来自真表）。
            // 拆成两行（规格真值 + 射程/角度/子集边界），避免单行 971px 被截断成半句。
            let spec = scene
                .preview_we670_spec_line()
                .unwrap_or_else(|| "MU201 槽0 WE670：不适用".to_owned());
            let mut spec_lines = spec.split('\n');
            if let Some(l1) = spec_lines.next() {
                draw_text(&mut c, fb, 6, 84, l1, C_HINT, 470);
            }
            if let Some(l2) = spec_lines.next() {
                draw_text(&mut c, fb, 6, 100, l2, C_DIM, 470);
            }
            // docs/247：炮塔转向角度行（`479560` 累积角的真实数值；非预览/未启用 → 不画）。
            if let Some(turret) = scene.preview_turret_pose_line() {
                draw_text(&mut c, fb, 6, 116, &turret, C_HINT, 470);
            }
            // docs/248：槽3 WE672 的**真实状态行**。它**永远**是「不参与」，因为真表的
            // `weapon+148 = 0x0D` 不含 MU101 的 `CL02`（`479090` 第 4 道门恒假）。
            // 这一行是**诚实口径**，不是"未完成"——不许写成"还击"/"待接"。
            if let Some(slot3) = scene.preview_we672_slot_line() {
                draw_text(&mut c, fb, 6, 132, &slot3, C_DIM, 470);
            }
            let hint = if scene.preview_finished() {
                if real_judge {
                    "观战结束 · judge 接管（不恢复快照/不回 M1）"
                } else {
                    "按 Backspace 或 Enter 返回 M1 等待 · 不回写剧情"
                }
            } else if real_judge {
                "真实战斗→真实判定→真结算（debug 路线；Backspace 无效）"
            } else if scene.awaiting_order() {
                "按 Backspace 取消并返回 M1 等待"
            } else {
                "按 Backspace 结束预览并返回 M1 等待"
            };
            draw_text(&mut c, fb, 6, 148, hint, C_HINT, 470);
        }
    } else {
        fill_rect(&mut c, 2, 2, 410, 54, premul([10, 14, 24], 185));
        if let Some(fb) = font_body {
            draw_text(&mut c, fb, 6, 4, "M1 占位规则 · 真实 HUD 首帧部分 · 非 1:1", C_DIM, 400);
            let (aw_alive, ef_alive) = scene.living();
            let code = scene.last_code();
            let status = if scene.awaiting_order() {
                "等待指令".to_owned()
            } else if let Some(code) = code {
                format!("code={code} {}", if code <= 5 { "（胜）" } else { "（负）" })
            } else {
                format!("进行中 f={}", scene.frame_count())
            };
            draw_text(
                &mut c,
                fb,
                6,
                22,
                &format!(
                    "AW {aw_alive}/{}  EF {ef_alive}/{}  {status}",
                    scene.aw_total(),
                    scene.ef_total()
                ),
                C_TEXT,
                400,
            );
            let hint = if scene.awaiting_order() {
                "Enter/左键 全军攻击开打 · Esc 不下令（M1 占位）"
            } else {
                "Enter/左键 全军攻击（M1 占位规则）"
            };
            draw_text(&mut c, fb, 6, 38, hint, C_HINT, 400);
        }
    }
    // docs/227/230（仅 debug-tools `--cam-script m2approach`）：画面横幅。未启用该脚本时
    // `debug_m2approach_hud_line()` 恒 None → 这里一像素都不画（默认局 HUD 逐字节不变）。
    // docs/230：WE200 普通武器火控**只出日志候选**；画面里的光束是既有 0x1002 特殊束 debug bridge，
    // 不是 WE200 机关炮 —— 横幅与日志必须分别标注（两套同时显示）。
    #[cfg(feature = "debug-tools")]
    if let Some(line) = scene.debug_m2approach_hud_line() {
        if scene.m2gunfight_demo_enabled() {
            if scene.m2heavy_demo_enabled() {
                // docs/237（仅 debug `--cam-script m2heavy`）：独立 6 行 debug 横幅 + 1 行动态状态
                // （旧 m2gunfight / m2approach 分支像素逐字节不变）。面板 58..174，仍在真实 HUD 安全区。
                fill_rect(&mut c, 0, 58, W as i32, 116, premul([10, 14, 24], 215));
                if let Some(fb) = font_body {
                    const HEAVY_BANNER: [&str; 6] = [
                        "[SLG-DEMO] m2heavy：WE200槽0机关炮 + WE202槽3中型导弹（debug非默认/非1:1）",
                        "无0x1002桥(oe130/oe521恒0)；省略避碰/自动索敌/真实CShot几何；线段-包围球近似",
                        "WE202: 1管 cooldown20s fuel1 power4000 speed250 tol10° range2000..4000 +52=0",
                        "WE202: 4751E0 f32 4200伤害/发；直击仅一次无AOE/近炸；寿命30s；制导仅前20s",
                        "WE202: 转向45°/s 加速±250/s 速度[250,800]；归巢=target.pos+目标3x3×固定偏移",
                        "FX: oe103A01枪口0.133s / oe050A命中2.41s；SE fire15/hit03/flying07(发射近似)",
                    ];
                    for (i, text) in HEAVY_BANNER.iter().enumerate() {
                        draw_text(
                            &mut c,
                            fb,
                            4,
                            58 + 16 * i as i32,
                            text,
                            if i == 0 { C_HINT } else { C_DIM },
                            632,
                        );
                    }
                    draw_text(&mut c, fb, 4, 58 + 16 * 6, &format!("MU101→MU201 {line}"), C_TEXT, 632);
                }
            } else {
            // docs/234（仅 debug `--cam-script m2gunfight`）：独立 6 行 debug 横幅（旧 m2approach 像素不变）。
            // 每行按 SystemFont::advance().round() 实宽核对 ≤632px（draw_text 逐字取整）。
            fill_rect(&mut c, 0, 58, W as i32, 100, premul([10, 14, 24], 215));
            if let Some(fb) = font_body {
                const GUNFIGHT_BANNER: [&str; 5] = [
                    "[SLG-DEMO] m2gunfight：真实移动子集+WE200普通机关炮实弹子集",
                    "debug注入任务；非默认局/非完整1:1；无0x1002桥(无oe130/oe521)",
                    "省略47CBA0避碰/433440路径/完整478690自动索敌/CShot(OcShot)几何；包围球近似",
                    "WE200槽0：would_fire→扣5燃料/0.15s冷却→弹速2000/射程3500→4751E0 315伤害/发",
                    "真实CEffect+SE(oe150A/oe080A01..03;SE38/60)；回转:2≥4000→0减速转向→1→<800→2",
                ];
                for (i, text) in GUNFIGHT_BANNER.iter().enumerate() {
                    draw_text(&mut c, fb, 4, 58 + 16 * i as i32, text, if i == 0 { C_HINT } else { C_DIM }, 632);
                }
                draw_text(
                    &mut c,
                    fb,
                    4,
                    138,
                    &format!("MU101→MU201 {line}"),
                    C_TEXT,
                    632,
                );
            }
            }
        } else {
        fill_rect(&mut c, 0, 58, W as i32, 84, premul([10, 14, 24], 215));
        if let Some(fb) = font_body {
            draw_text(
                &mut c,
                fb,
                4,
                58,
                "[SLG-DEMO] m2approach 单舰无避碰真实移动子集（debug注入任务；非默认局/非完整1:1）",
                C_HINT,
                632,
            );
            draw_text(
                &mut c,
                fb,
                4,
                74,
                "WE200=实弹：扣5燃料→包围球近似命中→4751E0伤害315；CEffect+SE真实（docs/233）",
                C_DIM,
                632,
            );
            draw_text(
                &mut c,
                fb,
                4,
                90,
                "CEffect：oe150A01/oe080A01..03（A03单billboard近似）；SE=SE38/SE60；光束=0x1002",
                C_DIM,
                632,
            );
            draw_text(
                &mut c,
                fb,
                4,
                106,
                "省略47CBA0避碰/433440路径/47C9E0滚转/喊话；WE200固定目标子集仅状态1/2驱动",
                C_DIM,
                632,
            );
            draw_text(
                &mut c,
                fb,
                4,
                122,
                &format!("MU101→MU201 {line}"),
                C_TEXT,
                632,
            );
        }
        }
    }
    c
}

/// 构建当前状态的 640×480 占位画布（纯软件光栅，不碰 GPU）。
/// 这是 M1 旧占位画面（实色底 + 两个面板 + 完整调试列表）：无 3D 的测试 sink 与
/// 真实 3D 不可用时的回退都用它。
pub(super) fn build(
    scene: &SlgScene,
    font_body: Option<&SystemFont>,
    font_title: Option<&SystemFont>,
) -> Canvas {
    let mut c = Canvas::filled(W, H, BG);
    let (aw_alive, ef_alive) = scene.living();

    // ---- 顶栏 ----
    fill_rect(&mut c, 0, 0, W as i32, 26, TITLE_BG);
    fill_rect(&mut c, 0, 26, W as i32, 1, TITLE_UNDERLINE);
    let table_stem = scene.table_name().trim_end_matches(".tbl");
    let title = format!("SLG M1 开发占位 · {table_stem}");
    if let Some(ft) = font_title {
        draw_text(&mut c, ft, 8, 1, &title, C_TITLE, 600);
    }

    // ---- 信息行（正文 15px） ----
    if let Some(fb) = font_body {
        draw_right(&mut c, fb, 632, 6, "2D 占位 · 非 1:1", C_DIM);

        let left1 = format!(
            "剩余 {:.0}s / {:.0}s   dt={:.4}s（16帧均值, 钳{:.2}）",
            scene.timer_remaining().ceil(),
            scene.initial_timer_seconds(),
            scene.smooth_dt_seconds(),
            0.16
        );
        draw_text(&mut c, fb, 8, 31, &left1, C_TEXT, 400);
        draw_right(
            &mut c,
            fb,
            632,
            31,
            &format!("AW {aw_alive}/{}  EF {ef_alive}/{}", scene.aw_total(), scene.ef_total()),
            C_CYAN,
        );

        let code = scene.last_code();
        let left2 = if scene.awaiting_order() {
            "等待指令（未开打）  f=0".to_string()
        } else { match code {
            Some(code) => format!(
                "code={code} {}  f={}",
                if code <= 5 { "（胜）" } else { "（负）" },
                scene.frame_count()
            ),
            None => format!("code=-- 进行中  f={}", scene.frame_count()),
        } };
        draw_text(&mut c, fb, 8, 46, &left2, if code.is_some() { C_AIMED } else { C_TEXT }, 300);
        let right2 = if !scene.busy() {
            "已收尾 → outcome 待取".to_string()
        } else if scene.awaiting_order() {
            "冻结在 frame 0，等玩家第一条指令".to_string()
        } else if code.is_some() {
            format!("收尾 {:.2}/0.60s（ctx+428）", scene.finish_elapsed_seconds())
        } else {
            format!(
                "击毁 EF {} · 损失 AW {}",
                scene.ef_total() - ef_alive,
                scene.aw_total() - aw_alive
            )
        };
        draw_right(&mut c, fb, 632, 46, &right2, C_DIM);
    }
    fill_rect(&mut c, 0, 62, W as i32, 1, DIVIDER);

    // ---- 面板底 ----
    fill_rect(&mut c, 4, 66, 310, 408, LEFT_PANEL);
    fill_rect(&mut c, 320, 66, 316, 408, RIGHT_PANEL);

    // ---- 左：我方 AW（6） ----
    let aw_units: Vec<_> = scene.units().iter().filter(|u| u.is_aw()).collect();
    if let Some(fb) = font_body {
        draw_text(
            &mut c,
            fb,
            8,
            68,
            &format!("我方 AW {}/{}（真数据 MU/UN/名/HP）", aw_alive, scene.aw_total()),
            C_CYAN,
            300,
        );
        if aw_units.len() > 6 {
            // mp01_2_1 有 9 个 AW：左侧 212px 高度只够单行紧凑显示（MU 名 HP 命令→目标），
            // 不画 HP 条/武器行；这是占位排版，不是原版 HUD。
            let mut y = 86;
            for u in &aw_units {
                let name_color = if u.alive { C_AW } else { C_DEAD };
                let line = if u.alive {
                    let suffix = if u.order == ORDER_ATTACK && u.target_mu.is_some() {
                        format!("→{}", u.target_mu.as_deref().unwrap_or("—"))
                    } else {
                        String::new()
                    };
                    format!(
                        "{} {} {}/{} {}{}",
                        u.mu_id,
                        u.name,
                        u.hp.max(0),
                        u.max_hp,
                        order_char(u.order),
                        suffix
                    )
                } else {
                    format!("{} {} 阵亡 0/{}", u.mu_id, u.name, u.max_hp)
                };
                draw_text(&mut c, fb, 8, y, &line, name_color, 294);
                y += 23;
            }
        } else {
            let mut y = 86;
            for u in &aw_units {
                let name_color = if u.alive { C_AW } else { C_DEAD };
                let line1 = format!("{} {}", u.mu_id, u.name);
                draw_text(&mut c, fb, 8, y, &line1, name_color, 200);
                let hp_text = format!("{}/{}", u.hp.max(0), u.max_hp);
                draw_right(&mut c, fb, 302, y, &hp_text, name_color);

                let target = u.target_mu.as_deref().unwrap_or("—");
                let wpn = match &u.primary_weapon {
                    Some(w) => format!("{} {}发", w.code, u.shots_to_kill),
                    None => format!("无武器 {}发", u.shots_to_kill),
                };
                let line2 = if u.alive {
                    format!(
                        "{} 命{}({})→{}  {}",
                        u.un_type,
                        order_label(u.order),
                        u.order,
                        target,
                        wpn
                    )
                } else {
                    format!("{} 阵亡（HP 0） 初始{}", u.un_type, u.initial_order_text)
                };
                draw_text(&mut c, fb, 8, y + 15, &line2, C_TEXT, 294);

                // HP 条（块底部 3px）：占位，非原版 HUD。
                fill_rect(&mut c, 8, y + 31, 294, 3, BAR_BG);
                let fill = (294.0 * u.hp_fraction()).round() as i32;
                if fill > 0 {
                    fill_rect(&mut c, 8, y + 31, fill, 3, BAR_AW);
                }
                y += 35;
            }
        }

        // ---- 最近事件/日志 ----
        draw_text(&mut c, fb, 8, 298, "最近事件（M1 占位日志）", C_CYAN, 300);
        let logs = scene.logs();
        let mut ly = 316;
        for line in logs.iter().rev().take(7).collect::<Vec<_>>().into_iter().rev() {
            draw_text(&mut c, fb, 8, ly, line, C_DIM, 298);
            ly += 17;
        }

        if scene.awaiting_order() {
            draw_text(&mut c, fb, 8, 446, "Enter / 左键：全军攻击并开打（M1 占位）", C_HINT, 298);
            draw_text(&mut c, fb, 8, 462, "Esc：不下令开打（看失败占位）", C_DIM, 298);
        } else {
            draw_text(&mut c, fb, 8, 446, "Enter / 左键：全军攻击（M1 占位）", C_HINT, 298);
            draw_text(&mut c, fb, 8, 462, "M1 开发占位 · 非 1:1", C_DIM, 298);
        }
    }

    // ---- 右：敌方 EF（13 / 12） ----
    let ef_units: Vec<_> = scene.units().iter().filter(|u| !u.is_aw()).collect();
    let aimed: Vec<bool> = ef_units
        .iter()
        .map(|e| {
            scene.units().iter().any(|a| {
                a.alive
                    && a.is_aw()
                    && a.order == ORDER_ATTACK
                    && a.target_mu.as_deref() == Some(e.mu_id.as_str())
            })
        })
        .collect();
    if let Some(fb) = font_body {
        draw_text(
            &mut c,
            fb,
            324,
            68,
            &format!("敌方 EF {}/{}（●=被瞄准 ○=未）", ef_alive, scene.ef_total()),
            C_CYAN,
            308,
        );
        let mut y = 88;
        for (u, is_aimed) in ef_units.iter().zip(aimed.iter()) {
            let name_color = if u.alive { C_EF } else { C_DEAD };
            let line1 = format!("{} {}", u.mu_id, u.name);
            draw_text(&mut c, fb, 324, y, &line1, name_color, 210);
            let hp_text = if u.alive {
                format!("{}/{}", u.hp.max(0), u.max_hp)
            } else {
                "阵亡".to_string()
            };
            draw_right(&mut c, fb, 632, y, &hp_text, name_color);

            let target = u.target_mu.as_deref().unwrap_or("—");
            let aim_text = if *is_aimed { "●被瞄准" } else { "○未瞄准" };
            let aim_color = if *is_aimed && u.alive { C_AIMED } else { C_DIM };
            let prefix = format!("命 {}({})→{}  ", order_label(u.order), u.order, target);
            let prefix_w = draw_text(&mut c, fb, 336, y + 13, &prefix, if u.alive { C_TEXT } else { C_DIM }, 170);
            draw_text(&mut c, fb, prefix_w, y + 13, aim_text, aim_color, 140);
            // 细 HP 条（占位底纹）
            fill_rect(&mut c, 324, y + 25, 308, 2, BAR_BG);
            let fill = (308.0 * u.hp_fraction()).round() as i32;
            if fill > 0 {
                fill_rect(&mut c, 324, y + 25, fill, 2, BAR_EF);
            }
            y += 28;
        }
        draw_text(&mut c, fb, 324, 456, "M1占位：命中100% · 0.5s/发 · 非1:1", C_DIM, 308);
    }

    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::slg::hud::{HudRadarPhase, HudRadarState, RadarOverlayInput, RadarUnitMarker};

    fn sample_radar_input(camera_pitch: f32) -> RadarOverlayInput {
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        RadarOverlayInput {
            camera_yaw: 0.0,
            camera_pitch,
            camera_target: [0.0, 0.0, 0.0],
            camera_dist: 10_000.0,
            map_half_w: 10_000.0,
            map_half_h: 10_000.0,
            sweep_y: 0.0,
            time_s: 0.5,
            markers: vec![
                RadarUnitMarker {
                    pos: [2_000.0, 0.0, 3_000.0],
                    matrix: identity,
                    type_hi: 0x40,
                    subtype: 0x1002,
                    selected: false,
                    bbox_dx: 250.0,
                    bbox_dz: 250.0,
                },
                RadarUnitMarker {
                    pos: [-3_000.0, 500.0, -2_000.0],
                    matrix: identity,
                    type_hi: 0x50,
                    subtype: 0x2107,
                    selected: false,
                    bbox_dx: 250.0,
                    bbox_dz: 250.0,
                },
            ],
        }
    }

    fn count_nonzero_alpha(c: &Canvas) -> usize {
        c.pixels.chunks_exact(4).filter(|px| px[3] > 0).count()
    }

    fn nonzero_alpha_y_bounds(c: &Canvas) -> Option<(u32, u32)> {
        let mut min_y = u32::MAX;
        let mut max_y = 0u32;
        for y in 0..c.height {
            for x in 0..c.width {
                let a = c.pixels[((y * c.width + x) * 4 + 3) as usize];
                if a > 0 {
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        if min_y <= max_y { Some((min_y, max_y)) } else { None }
    }

    #[test]
    fn draw_radar_overlay_hidden_or_zero_alpha_draws_nothing() {
        let mut c = Canvas::filled(W, H, [0, 0, 0, 0]);
        let radar = HudRadarState::default();
        draw_radar_overlay(&mut c, &radar, &sample_radar_input(std::f32::consts::FRAC_PI_2));
        assert_eq!(count_nonzero_alpha(&c), 0);
    }

    /// visible=true 展开态确定性基线（审计 P1-3：此前只有默认隐藏的 10 条整帧 PNG 哈希，
    /// 展开态无基线）。固定输入 → FNV-1a 64 全画布哈希 + 非零像素数钉死；改绘制（删自创
    /// 内环、接真 subtype/bbox 等）必须有意识地重钉并在提交说明里写清原因。
    /// 整帧 PNG 基线仍需真机数据在本地跑 check_slg_hud.py 新增用例，不在此编造哈希。
    #[test]
    fn draw_radar_overlay_visible_open_state_baseline() {
        fn fnv1a64(bytes: &[u8]) -> u64 {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for &b in bytes {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
            h
        }
        // 含舰船标记（0x48/UN1520 绿色）+ 战机（0x40/UN1002 青）+ EF（0x50/UN2107 红），
        // bbox 取不同长宽比，钉住真 subtype/type_hi/bbox 的绘制结果。
        let mut input = sample_radar_input(0.6);
        input.markers.push(RadarUnitMarker {
            pos: [1_000.0, -500.0, -4_000.0],
            matrix: input.markers[0].matrix,
            type_hi: 0x48,
            subtype: 0x1520,
            selected: false,
            bbox_dx: 600.0,
            bbox_dz: 150.0,
        });
        input.markers[0].bbox_dx = 100.0;
        input.markers[0].bbox_dz = 400.0;
        let mut got = Vec::new();
        for (alt_mode, ring_alpha, alt_alpha) in [(false, 1.0, 0.0), (true, 0.0, 1.0)] {
            let radar = HudRadarState {
                visible: true,
                phase: HudRadarPhase::Open,
                alt_mode,
                ring_alpha,
                alt_alpha,
            };
            let mut c = Canvas::filled(W, H, [0, 0, 0, 0]);
            draw_radar_overlay(&mut c, &radar, &input);
            got.push((fnv1a64(&c.pixels), count_nonzero_alpha(&c)));
            // 绘制只落在雷达面板区（x>=500,y<=180），不污染整屏
            for y in 0..c.height {
                for x in 0..c.width {
                    if c.pixels[((y * c.width + x) * 4 + 3) as usize] > 0 {
                        assert!(x >= 500 && y <= 180, "雷达像素越界 ({x},{y})");
                    }
                }
            }
        }
        // [3D 圆环态, 2D 圆点态]；漂移时确认是有意改绘制后再重钉。
        assert_eq!(
            got,
            vec![(0xcb26_3c5c_3872_b0d0, 531), (0x79b3_58c9_b659_2999, 546)]
        );
    }

    #[test]
    fn draw_radar_overlay_3d_and_2d_modes_render_pixels_and_pitch_tilts_ring() {
        let input_top = sample_radar_input(std::f32::consts::FRAC_PI_2);
        let input_flat = sample_radar_input(0.0);

        let radar_3d = HudRadarState {
            visible: true,
            phase: HudRadarPhase::Open,
            alt_mode: false,
            ring_alpha: 1.0,
            alt_alpha: 0.0,
        };
        let mut c_top = Canvas::filled(W, H, [0, 0, 0, 0]);
        draw_radar_overlay(&mut c_top, &radar_3d, &input_top);
        let top_px = count_nonzero_alpha(&c_top);
        assert!(top_px > 100, "3D 雷达展开态应绘制圆环/坐标轴/单位三角");
        let (top_min_y, top_max_y) = nonzero_alpha_y_bounds(&c_top).unwrap();

        let mut c_flat = Canvas::filled(W, H, [0, 0, 0, 0]);
        draw_radar_overlay(&mut c_flat, &radar_3d, &input_flat);
        let flat_px = count_nonzero_alpha(&c_flat);
        let (flat_min_y, flat_max_y) = nonzero_alpha_y_bounds(&c_flat).unwrap();
        // pitch=0 时 XZ 圆环压扁为水平线，但 3D Y 轴竖直展开至与正俯视 Z 轴相同的垂直边界
        assert_eq!((flat_min_y, flat_max_y), (top_min_y, top_max_y));
        assert!(
            flat_px < top_px,
            "pitch=0 时 XZ 圆环压扁，像素总数 ({flat_px}) 应小于正俯视 ({top_px})"
        );

        let radar_2d = HudRadarState {
            visible: true,
            phase: HudRadarPhase::Open,
            alt_mode: true,
            ring_alpha: 0.0,
            alt_alpha: 1.0,
        };
        let mut c_2d = Canvas::filled(W, H, [0, 0, 0, 0]);
        draw_radar_overlay(&mut c_2d, &radar_2d, &input_top);
        assert!(count_nonzero_alpha(&c_2d) > 100, "2D 小地图展开态应绘制边框/扫描线/单位标记");
    }
}
