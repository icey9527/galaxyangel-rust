//! SLG 场景的 HUD 状态机、控制台点击分派与快捷槽只读访问器。
//!
//! 从 `scene.rs` 末尾拆出（docs/289）：作为 `scene` 的子模块，保留对 `SlgScene`
//! 私有字段与内部方法的直接访问，同时避免改动 `scene.rs` 前部 13 条
//! `behavior_evidence.rs` 输入取证行号。

use super::{
    hud_bar_collapsed_at, hud_bar_expanded_at, hud_cam_button_at, HudConsoleMode, SlgScene,
    HUD_COLLAPSE_FADE_MS, HUD_COLLAPSE_SWITCH_MS, HUD_FADE_DURATION_MS,
};

impl SlgScene {
    /// 真实 HUD 开场淡入系数 0..=1（`pgcbase`/`pgcbt01` 专用；docs/195）。
    pub(crate) fn hud_fade_alpha(&self) -> f32 {
        (self.hud_fade_elapsed_ms / HUD_FADE_DURATION_MS).clamp(0.0, 1.0)
    }

    /// docs/204：推进控制台折叠/展开状态机（`SetEffect` 淡出 200ms + 0.25s 后换底条；展开淡入 200ms）。
    pub(super) fn advance_hud_console(&mut self, dt: f32) {
        let ms = if dt.is_finite() && dt > 0.0 { dt * 1000.0 } else { 0.0 };
        match self.hud_console_mode {
            HudConsoleMode::Open | HudConsoleMode::Collapsed => {}
            HudConsoleMode::Collapsing { elapsed_ms } => {
                let next = elapsed_ms + ms;
                if next >= HUD_COLLAPSE_SWITCH_MS {
                    self.hud_console_mode = HudConsoleMode::Collapsed;
                } else {
                    self.hud_console_mode = HudConsoleMode::Collapsing { elapsed_ms: next };
                }
            }
            HudConsoleMode::Expanding { elapsed_ms } => {
                // 原版 SetEffect(1,200)：每 tick elapsed += min(dt_ms,17)。
                let next = elapsed_ms + ms.min(17.0);
                if next >= HUD_COLLAPSE_FADE_MS {
                    self.hud_console_mode = HudConsoleMode::Open;
                } else {
                    self.hud_console_mode = HudConsoleMode::Expanding { elapsed_ms: next };
                }
            }
        }
    }

    pub(in crate::modes::slg) fn hud_console_mode(&self) -> HudConsoleMode {
        self.hud_console_mode
    }

    /// docs/289：推进雷达滑入/淡入/淡出/滑出状态机（秒制 dt）。
    pub(super) fn advance_hud_radar(&mut self, dt: f32) {
        self.hud_radar.advance(dt);
    }

    pub(in crate::modes::slg) fn hud_radar(&self) -> crate::modes::slg::hud::HudRadarState {
        self.hud_radar
    }

    /// 组装 `sub_46BC20` / `sub_46CA90` 雷达实时绘制输入（存活单位上限 127）。
    pub(in crate::modes::slg) fn radar_overlay_input(&self) -> crate::modes::slg::hud::RadarOverlayInput {
        use crate::modes::slg::hud::{RadarOverlayInput, RadarUnitMarker, RADAR_MAX_UNITS};
        let (camera_yaw, camera_pitch, camera_dist, camera_target) = self
            .real3d
            .as_ref()
            .map(|r| r.camera_pose())
            .unwrap_or((0.0, std::f32::consts::FRAC_PI_2, 10_000.0, [0.0, 0.0, 0.0]));
        let mut max_abs_x = 10_000.0_f32;
        let mut max_abs_z = 10_000.0_f32;
        let mut markers = Vec::new();
        let selected = self.selected_unit_idx();
        for (idx, u) in self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.alive)
            .take(RADAR_MAX_UNITS)
        {
            max_abs_x = max_abs_x.max(u.pos[0].abs());
            max_abs_z = max_abs_z.max(u.pos[2].abs());
            markers.push(RadarUnitMarker {
                pos: u.pos,
                matrix: u.matrix,
                type_hi: if u.is_aw() { 0x40 } else { 0x50 },
                subtype: 0,
                // docs/290：真选择柄（默认 None → 全 false，与旧硬编码逐字一致）。
                selected: selected == Some(idx),
            });
        }
        let time_s = (self.hud_rat_elapsed_ms * 0.001).max(0.0);
        let sweep_y = (time_s * 0.5).rem_euclid(2.0) - 1.0;
        RadarOverlayInput {
            camera_yaw,
            camera_pitch,
            camera_target,
            camera_dist,
            map_half_w: max_abs_x,
            map_half_h: max_abs_z,
            sweep_y,
            time_s,
            markers,
        }
    }

    /// docs/289：雷达按钮点击（`pgrbtn0`/`1` 展开收起，`pgrbtn2` 切模式；区域 y=43..169 与控制台 y=433..480 不重叠）。
    pub(super) fn hud_radar_click(&mut self, x: f32, y: f32) -> bool {
        use crate::modes::slg::hud::{
            radar_btn0_at, radar_btn1_at, radar_btn2_at, HudRadarPhase,
        };
        match self.hud_radar.phase {
            HudRadarPhase::Collapsed if radar_btn0_at(x, y) => {
                self.hud_radar.toggle_panel();
                let line = format!(
                    "[HUD-雷达] 点击 pgrbtn0（{x:.1},{y:.1}）→ sub_46B530 滑入（x: 640→517，200ms）"
                );
                self.push_log(line.clone());
                println!("[SLG] {line}");
                true
            }
            HudRadarPhase::Open if radar_btn1_at(x, y) => {
                let fade_fn = if self.hud_radar.alt_mode {
                    "sub_46BB60"
                } else {
                    "sub_46BA70"
                };
                self.hud_radar.toggle_panel();
                let line = format!(
                    "[HUD-雷达] 点击 pgrbtn1（{x:.1},{y:.1}）→ {fade_fn} 淡出 200ms 后 sub_46B720 滑出（x: 517→640）"
                );
                self.push_log(line.clone());
                println!("[SLG] {line}");
                true
            }
            HudRadarPhase::Open if radar_btn2_at(x, y) => {
                if self.hud_radar.toggle_mode() {
                    let line = format!(
                        "[HUD-雷达] 点击 pgrbtn2（{x:.1},{y:.1}）→ sub_46B890 交叉淡变 200ms，alt_mode={}",
                        self.hud_radar.alt_mode
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// docs/208：HUD `.rat` 当前 tick（fps=60；pgured/pgumax 都 60fps、frame=50）。
    pub(in crate::modes::slg) fn hud_rat_tick(&self) -> u32 {
        (self.hud_rat_elapsed_ms * 0.06).max(0.0) as u32
    }

    /// 控制台非底条项（pgcbase、pgcbt02..07、pgcpad0/1）的淡入/淡出系数 0..=1；底条单独处理。
    pub(in crate::modes::slg) fn hud_console_items_alpha(&self) -> f32 {
        match self.hud_console_mode {
            HudConsoleMode::Collapsing { elapsed_ms } => {
                (1.0 - elapsed_ms / HUD_COLLAPSE_FADE_MS).clamp(0.0, 1.0)
            }
            HudConsoleMode::Expanding { elapsed_ms } => {
                (elapsed_ms / HUD_COLLAPSE_FADE_MS).clamp(0.0, 1.0)
            }
            HudConsoleMode::Open | HudConsoleMode::Collapsed => 1.0,
        }
    }

    /// docs/204：底条 `pgcbt01/01f`（展开）与 `pgcbt00/00f`（折叠）的点击处理。
    /// 返回 true 表示本次 Click 被 HUD 底条消费（不进入 M1 开打）。淡出计时中（Collapsing）
    /// 全函数早退（原版 `+1228>0` 时跳过输入处理）：底条区域点击被吞掉但不重复触发。
    pub(super) fn hud_console_click(&mut self, x: f32, y: f32) -> bool {
        if self.hud_radar_click(x, y) {
            return true;
        }
        match self.hud_console_mode {
            HudConsoleMode::Open | HudConsoleMode::Expanding { .. } => {
                if hud_bar_expanded_at(x, y) {
                    self.hud_console_mode = HudConsoleMode::Collapsing { elapsed_ms: 0.0 };
                    let line = format!(
                        "[HUD-折叠] 点击展开底条 pgcbt01（{x:.1},{y:.1}）→ 控制台淡出 200ms，0.25s 后 CloseGObj 并换折叠底条 pgcbt00（sub_45B290 L63940/L63621）"
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    return true;
                }
                if hud_cam_button_at(x, y) {
                    // docs/206：sub_45B290 L64330-64350：pgcbt02/02f 悬停命中且 +1180（按下本帧）&& !+1192
                    // → 清 ctx+2352/+2356、清 +1180、调 sub_42DA20(ctx,0)（翻 ctx+7816 相机 + 换 ctx+10552）。
                    // 本实现：同一 Click 先被 HUD 消费，不开打；相机切换复用 C 键路径（SlgReal3d::toggle_camera）。
                    let line = format!(
                        "[HUD-按钮] 点击 pgcbt02（{x:.1},{y:.1}）→ sub_42DA20(ctx,0)：cam1↔cam2（清 ctx+2352/2356、+1180；sub_45B290 L64348）"
                    );
                    self.push_log(line.clone());
                    println!("[SLG] {line}");
                    self.toggle_camera("HUD pgcbt02 点击");
                    return true;
                }
                false
            }
            HudConsoleMode::Collapsed => {
                if !hud_bar_collapsed_at(x, y) {
                    return false;
                }
                self.hud_console_mode = HudConsoleMode::Expanding { elapsed_ms: 0.0 };
                let line = format!(
                    "[HUD-折叠] 点击折叠底条 pgcbt00（{x:.1},{y:.1}）→ 重开 pgcbase 等并淡入 200ms，底条换回 pgcbt01（sub_45B290 L64002/L64148）"
                );
                self.push_log(line.clone());
                println!("[SLG] {line}");
                true
            }
            HudConsoleMode::Collapsing { .. } => {
                // 原版 +1228 计时中不处理任何按钮输入（直接 goto LABEL_461）；底条区域点击被 HUD 吞掉。
                // 控制台矩形（pgcbase 206×47@(217,433)）内的按钮点击同样吞掉，不当作开打。
                let console_rect = x >= 217.0 && x < 423.0 && y >= 433.0 && y < 480.0;
                hud_bar_expanded_at(x, y) || hud_bar_collapsed_at(x, y) || console_rect
            }
        }
    }

    /// HUD 左列快捷槽可用 AW 槽数（docs/185 §2.3：6 槽；有单位的槽才亮图标；这里按 AW 单位数截到 6）。
    pub(in crate::modes::slg) fn aw_slot_count(&self) -> usize {
        self.units.iter().filter(|u| u.is_aw()).count().min(6)
    }

    /// 左列快捷槽 0..5 对应 AW 单位的 `(当前燃料, 最大燃料)`（docs/197：HUD `pguem1/2` 条件用）。
    /// 与 `aw_slot_count` 同一顺序（`units` 中前 6 个 AW，含阵亡单位，保持与现有槽图标一致）。
    pub(in crate::modes::slg) fn aw_slot_fuels(&self) -> Vec<(i64, i64)> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| (u.fuel, u.max_fuel))
            .collect()
    }

    /// 左列快捷槽 0..5 对应 AW 单位的 `(当前 HP, 最大 HP)`（docs/202：HUD 图标 HP 三态 `_0/_1/_2/_2B`）。
    pub(in crate::modes::slg) fn aw_slot_hps(&self) -> Vec<(i64, i64)> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| (u.hp, u.max_hp))
            .collect()
    }

    /// docs/205：左列 6 槽 PrimeObj 细条输入（前 6 个 AW 的当前/光环 HP、燃料、SP）。
    pub(in crate::modes::slg) fn aw_slot_bars(&self) -> Vec<crate::modes::slg::hud::SlotBarInput> {
        self.units
            .iter()
            .filter(|u| u.is_aw())
            .take(6)
            .map(|u| crate::modes::slg::hud::SlotBarInput {
                hp: u.hp,
                max_hp: u.max_hp,
                halo_hp: u.halo_hp,
                fuel: u.fuel,
                max_fuel: u.max_fuel,
                halo_fuel: u.halo_fuel,
                sp: u.sp,
                halo_sp: u.halo_sp,
            })
            .collect()
    }

    /// HUD 槽悬停光标 `pgusel` 的冻结门控（原版 `sub_46FBC0` L76866-76 的 `!ctx[8856]`）：
    /// 本实现中 `ctx+8856` 对应 M1 的「已判定 code（收尾中）或已 finished」冻结；等待指令不算冻结。
    pub(in crate::modes::slg) fn hud_slots_frozen(&self) -> bool {
        self.last_code.is_some() || self.finished
    }

    /// docs/288：控制台缩放按钮 `pgcbt04B`（拉近禁用）/ `pgcbt05B`（拉远禁用）状态。
    /// docs/290：有选中单位时 R 取其真实模型包围球半径（`debug_unit_bounding_sphere`，
    /// 真实顶点×世界矩阵的近似，非原版边界球字段逐值）；无选中/无 3D 实例时传 `None`
    /// 使用原版回退半径 `40.0`。
    pub(in crate::modes::slg) fn hud_zoom_disabled(&self) -> (bool, bool) {
        let Some(r3d) = self.real3d.as_ref() else {
            return (false, false);
        };
        let (_, _, dist, _) = r3d.camera_pose();
        let is_cam2 = r3d.camera_is_cam2();
        // `debug_unit_bounding_sphere` 仅 slg-real 编译；发布配置无 R 真值 → 回退 40.0。
        #[cfg(feature = "slg-real")]
        let radius = self
            .selected_unit_idx()
            .and_then(|i| r3d.debug_unit_bounding_sphere(&self.units[i].mu_id))
            .map(|sb| sb.radius);
        #[cfg(not(feature = "slg-real"))]
        let radius: Option<f32> = None;
        crate::modes::slg::hud::zoom_disabled_flags(dist, is_cam2, radius)
    }

    /// docs/290：数字键 `0..5` 选 AW 槽（docs/185 §4 `sub_44E860(0..5)`：查
    /// `ctx+12184+8*n` 令牌表选中该槽单位）。槽序与 `aw_slot_*` 一致（`units`
    /// 中前 6 个 AW）。保守口径（原版令牌表失效语义未取证）：空槽/阵亡槽/已判定
    /// 冻结（`hud_slots_frozen`，对应 `ctx+8856` 门控）时不改现有选择；只写
    /// `selected_unit`，不下令、不开打、不对焦（`sub_434540` 未接）。
    pub(super) fn select_aw_slot(&mut self, slot: u16) {
        if self.hud_slots_frozen() {
            return;
        }
        let Some(idx) = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.is_aw())
            .nth(slot as usize)
            .map(|(i, _)| i)
        else {
            return;
        };
        if !self.units[idx].alive {
            return;
        }
        self.selected_unit = Some(idx);
        let u = &self.units[idx];
        let line = format!(
            "[HUD-选择] 数字键 {slot} → 选中 AW 槽 {slot} {} {}（sub_44E860；只选不下令/不对焦）",
            u.mu_id, u.name
        );
        self.push_log(line.clone());
        println!("[SLG] {line}");
    }

    /// docs/290：当前有效选择柄（`units` 下标）。选中单位阵亡/越界即视为无选择
    /// （不回写字段，雷达/缩放/UnitStatus 统一走此校验，避免死单位闪烁）。
    pub(in crate::modes::slg) fn selected_unit_idx(&self) -> Option<usize> {
        self.selected_unit
            .filter(|&i| self.units.get(i).is_some_and(|u| u.alive && u.is_aw()))
    }

    /// docs/290：UnitStatus 数据源（选中单位的真字段快照；渲染 `pguawin/pguaset/
    /// pguact` 未接，本函数只供后续接线与单测，不造假画面）。
    /// 返回 `(mu_id, name, hp, max_hp, fuel, max_fuel, sp, order)`。
    pub(in crate::modes::slg) fn selected_unit_status(
        &self,
    ) -> Option<(&str, &str, i64, i64, i64, i64, i64, u8)> {
        let u = &self.units[self.selected_unit_idx()?];
        Some((
            &u.mu_id, &u.name, u.hp, u.max_hp, u.fuel, u.max_fuel, u.sp, u.order,
        ))
    }

    /// docs/290：`pgcpad0B` 平移手柄禁用谓词的本实现入口。原版条件（docs/203 §3，
    /// L63766）`S && !ctx[8872]`，`S`=选柄有效且 `∀(+80>0 目标: +1408==0)`；
    /// `ctx+8872` 与目标 `+1408` 语义均未取证 → 两入参恒以「未知」传入，
    /// 谓词恒 false、贴图不加载不显示（诚实默认关，见 `hud::pad0_disabled`）。
    pub(in crate::modes::slg) fn hud_pad0_disabled(&self) -> bool {
        crate::modes::slg::hud::pad0_disabled(self.selected_unit_idx().is_some(), None, None)
    }
}
