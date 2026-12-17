//! 舰内游走（`map`，director type 5）M1：纯状态机 + 可测的精灵计划 + 可选的 GPU 层。
//!
//! 原版入口/状态机见 docs/136 §B（`sub_40E9C0` ctor / `0x40ED80` 建窗 /
//! `0x410660` 读 tbi / `0x410CA0` 状态机 / `0x4110C0` 点选 / `0x411AC0` 时钟 /
//! `0x410AF0` 输入）。本文件是它们的最小可玩等价物：
//!
//! * [`MapScene::open`]：只读真资产（`map.tbl` + `tbi_%02d.tbl` + `adv_sys.tbl` + 图像头），
//!   **不需要 GPU**；解析失败返回 `Err(原因)`，由调用方（`AdvScene::start_map`）记日志并
//!   退回 ADV 旧行为（绝不卡死）。
//! * [`MapScene::sprites`]：纯数据精灵计划（资源名 + 坐标 + 尺寸 + 层序优先级）——
//!   测试不需要 Renderer。
//! * [`MapScene::gpu_sprites`]：把计划里的贴图按需解码上传，并把三行 COM / 说话人
//!   画进一张 640×480 文字画布（字体由调用方借给，`MapScene` 不持有 `SystemFont`）。
//! * [`MapScene::handle`] / [`MapScene::handle_tab`]：焦点、悬停、确认、Esc。
//!
//! # M1 的明确边界（docs/137）
//! * 只画当前 `state[3]` 这一块；不切块（`0..3` 的返回不处理，原版 `0x4110C0` 的 `<=3` 分支）；
//! * 不画角色小人 / 表情 / 脸（`CHARA`、`CHARxx` 只解析）；
//! * 按钮只有 常态(`1xx`)/悬停(`2xx`) + 静态/空槽回落 `3xx`；`4xx`（`op`）不画；
//! * 无淡入淡出时序（原版 `0x411250` + `18501` 两段式）；地图在 `\Exit(1)` 后立即可交互；
//! * `P_xx` 谓词失败关闭；0x1CC 快照/存档恢复不做。

pub mod table;

use std::collections::BTreeMap;

use fmt_font::render::Canvas;
use rt_gfx::{Renderer, SpriteDraw, TextureId};

use crate::assets_source::Assets;

pub use table::{BlockDef, EventRow, GameClock, MapButton, MapTable, TbiTable};

/// 一次输入后地图给出的「下一步请求」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MapOutcome {
    /// 地图继续在屏。
    None,
    /// Esc：请宿主打开暂停菜单（原版 `0x412290` 写 `{16,3,1,7}`）。
    Menu,
    /// 选中一条有效事件：宿主应写 28B 状态并请求 ADV `{1,1,1,0}`。
    Selected {
        /// tbi 的 `ID` → `id.tbl` 的 `ID_%04d`。
        script_id: u32,
        /// 当前块（0..3，= state[3]）。
        block: u32,
        /// 事件号 = 块内行号（0..N-1；原版 `state[5]`）。
        event: u32,
    },
}

/// 精灵的语义角色（测试/诊断用；层序只看 [`MapSprite::priority`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapRole {
    Base,
    Window,
    Button(usize),
    Clock(u8),
}

/// 计划里的一个精灵（还没有 TextureId）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapSprite {
    pub resource: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// 图像头 `+0x08`（`CGObj` 的绘制优先级；数值小先画）。
    pub priority: u32,
    pub role: MapRole,
}

/// 图像头里对排布有用的字段（`T32/TBM` 头 `+0x08` priority、`+0x0C/+0x10` pos）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ImageRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    priority: u32,
}

/// 图表里可画的一个按钮矩形（命中测试用）。
#[derive(Debug, Clone, Copy)]
struct HitRect {
    index: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    priority: u32,
}

/// 地图场景（M1）。
pub struct MapScene {
    table: MapTable,
    tbi: TbiTable,
    block: u32,
    clock: GameClock,
    state28: [u32; 7],
    rows: Vec<Option<EventRow>>,
    /// 焦点按钮下标（0..BTNMAX-1）；只可能是有效事件按钮（4+row）。
    focus: Option<usize>,
    /// 鼠标当前悬停的按钮（命中测试结果，诊断用）。
    hover: Option<usize>,
    outcome: MapOutcome,
    /// 所有已读过头的资源（键 = 小写资源名）。
    rects: BTreeMap<String, ImageRect>,
    /// 已上传的贴图句柄（键 = 小写资源名）。
    textures: BTreeMap<String, TextureId>,
    /// 文字画布贴图（一次一张；焦点变化时 `update_texture`）。
    text_tex: Option<TextureId>,
    text_key: Option<TextKey>,
}

/// 三行 COM + 说话人（文字层是否需要重画的判据）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct TextKey {
    lines: [String; 3],
    speaker: String,
}

impl MapScene {
    /// 从真资产构造。`state28` 是原版 `[save+0x90]` 的 28B（`SaveMirror::head28`），
    /// `clock` 是共享时钟（`AdvDriver::clock`），`flags` 是 `export_save_flags()` 的 256 B 位图。
    ///
    /// `state28[0]` → `tbi_%02d.tbl`；`state28[3]` → 块（取 `map.tbl` 的 `BLOCKNO` 匹配）。
    pub fn open(
        assets: &Assets,
        state28: [u32; 7],
        clock: GameClock,
        flags: &[u8; 256],
    ) -> Result<Self, String> {
        let raw = read_map_table(assets)?;
        let table = MapTable::parse(&raw)?;
        let tbi_no = state28[0];
        let tbi_name = TbiTable::file_name(tbi_no);
        let tbi_raw = assets
            .read_path(&tbi_name)
            .map_err(|e| format!("读不到 {tbi_name}（state[0]={tbi_no}）：{e}"))?;
        let speakers = assets
            .read_path("adv_sys.tbl")
            .ok()
            .and_then(|b| crate::speakers::SpeakerNames::parse(&b).ok());
        let tbi = TbiTable::parse(tbi_no, &tbi_raw, speakers.as_ref())?;

        let block = state28[3];
        let block_def = table
            .block(block)
            .ok_or_else(|| format!("map.tbl 没有 BLOCKNO={block} 的块（state[3] 只应 0..3）"))?
            .clone();
        if block_def.base0().is_none() {
            return Err(format!("BLOCK{} 没有 BASE0（底图缺失）", block + 1));
        }

        // 读所有可能用到的图像头（纯数据、无 GPU）。缺一张可选图就跳过，底图缺失则报错。
        let mut rects = BTreeMap::new();
        let need = |name: &str, rects: &mut BTreeMap<String, ImageRect>| -> Result<(), String> {
            if name.is_empty() {
                return Ok(());
            }
            let key = name.to_ascii_lowercase();
            if rects.contains_key(&key) {
                return Ok(());
            }
            let bytes = assets
                .read_path(name)
                .map_err(|e| format!("读不到资源 {name}：{e}"))?;
            let h = fmt_image::Header::parse(&bytes)
                .map_err(|e| format!("资源 {name} 头解析失败：{e}"))?;
            rects.insert(
                key,
                ImageRect {
                    x: h.pos_x,
                    y: h.pos_y,
                    w: h.width as i32,
                    h: h.height as i32,
                    priority: h.priority,
                },
            );
            Ok(())
        };
        // 底图：MAP:BASE + BLOCK:BASE0/BASE1 —— 缺一张底图 = 打开失败。
        need(&table.map_base, &mut rects)?;
        for name in &block_def.bases {
            need(name, &mut rects)?;
        }
        // 窗口与数字：可选（缺了只是不画；时间数字缺失会由 `sprites` 跳过）。
        let mut optional = vec![
            table.windows.talk_win.clone(),
            table.windows.face_win.clone(),
            table.windows.place_win.clone(),
            table.windows.time_win.clone(),
            table.windows.semicolon.clone(),        ];
        optional.extend(table.windows.digits.iter().cloned());
        for name in &block_def.buttons {
            for n in name.sprites.iter().flatten() {
                optional.push(n.clone());
            }
        }
        for name in optional {
            let _ = need(&name, &mut rects);
        }

        let rows = tbi.active_rows(block, clock.minute_of_day(), flags);
        // M1：初始焦点放在第一条有效事件上（原版首帧无 hover 时三行 COM 为空；
        // 这里自动选中第一条有效行，键盘一按就能确认 —— docs/137 记录该差异）。
        let focus = rows
            .iter()
            .enumerate()
            .find(|(i, r)| r.is_some() && !block_def.buttons.get(4 + i).is_some_and(MapButton::is_disabled_by_flag))
            .map(|(i, _)| 4 + i);
        Ok(Self {
            table,
            tbi,
            block,
            clock,
            state28,
            rows,
            focus,
            hover: None,
            outcome: MapOutcome::None,
            rects,
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
        })
    }

    // ── 只读状态（测试/日志） ────────────────────────────────────────────

    pub fn table(&self) -> &MapTable {
        &self.table
    }
    pub fn block(&self) -> u32 {
        self.block
    }
    pub fn block_def(&self) -> Option<&BlockDef> {
        self.table.block(self.block)
    }
    pub fn tbi(&self) -> &TbiTable {
        &self.tbi
    }
    pub fn tbi_no(&self) -> u32 {
        self.tbi.tbi_no
    }
    pub fn clock(&self) -> GameClock {
        self.clock
    }
    pub fn state28(&self) -> [u32; 7] {
        self.state28
    }
    /// 当前块每行筛出的有效事件（`None` = 空槽/禁用）。
    pub fn rows(&self) -> &[Option<EventRow>] {
        &self.rows
    }
    /// 焦点按钮下标（0..BTNMAX-1）。
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }
    pub fn hover(&self) -> Option<usize> {
        self.hover
    }
    pub fn outcome(&self) -> &MapOutcome {
        &self.outcome
    }
    /// 宿主已消费掉本层给的结论（例如 Esc 的 [`MapOutcome::Menu`] 已落到暂停菜单上）：
    /// 回到可继续交互的状态。原版菜单是压栈，关闭后地图的状态机照旧跑（`0x412290`）。
    pub fn clear_outcome(&mut self) {
        self.outcome = MapOutcome::None;
    }
    /// 当前焦点对应的事件行（没有焦点 / 空槽 → `None`）。
    pub fn focus_row(&self) -> Option<&EventRow> {
        let i = self.focus?;
        self.rows.get(i.checked_sub(4)?)?.as_ref()
    }

    /// 按钮 `i` 是否可交互：只有 `4..4+N` 的事件按钮，且该行有有效事件、按钮未被 `&4` 禁用。
    pub fn is_enabled(&self, i: usize) -> bool {
        if i < 4 {
            return false;
        }
        let Some(row) = self.rows.get(i - 4) else {
            return false;
        };
        if row.is_none() {
            return false;
        }
        let Some(b) = self.block_def().and_then(|d| d.buttons.get(i)) else {
            return false;
        };
        !b.is_disabled_by_flag()
    }

    fn enabled_buttons(&self) -> Vec<usize> {
        let btn_max = self.block_def().map_or(0, |b| b.buttons.len());
        (0..btn_max).filter(|&i| self.is_enabled(i)).collect()
    }

    /// 键盘 Tab / Shift+Tab（`0x410AF0`）：在有效事件按钮之间循环。
    ///
    /// ⚠ `rt-gfx::InputEvent` 目前没有 Tab 变体（按键映射只列了 10 个键，见
    /// `crates/rt-gfx/src/input.rs:575-606`），本层先提供语义入口供状态机测试；
    /// 真窗口的 Tab 接线要在 `rt-gfx`（本轮写作用域之外）补。
    pub fn handle_tab(&mut self, backwards: bool) -> MapOutcome {
        self.move_focus(!backwards);
        MapOutcome::None
    }

    fn move_focus(&mut self, forward: bool) {
        let enabled = self.enabled_buttons();
        if enabled.is_empty() {
            self.focus = None;
            return;
        }
        let pos = self
            .focus
            .and_then(|f| enabled.iter().position(|&e| e == f));
        let next = match (pos, forward) {
            (Some(p), true) => (p + 1) % enabled.len(),
            (Some(p), false) => (p + enabled.len() - 1) % enabled.len(),
            (None, true) => 0,
            (None, false) => enabled.len() - 1,
        };
        self.focus = Some(enabled[next]);
    }

    /// 命中测试：返回包含 `(x,y)` 的按钮里层序最高（priority 最大，同值后者）的那个。
    pub fn hit_button(&self, x: f32, y: f32) -> Option<usize> {
        let mut best: Option<(u32, usize)> = None;
        for h in self.button_hit_rects() {
            if x >= h.x && x < h.x + h.w && y >= h.y && y < h.y + h.h {
                if best.is_none_or(|(p, _)| h.priority >= p) {
                    best = Some((h.priority, h.index));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    fn button_hit_rects(&self) -> Vec<HitRect> {
        let mut out = Vec::new();
        let Some(def) = self.block_def() else { return out };
        for (i, b) in def.buttons.iter().enumerate() {
            let Some(name) = self.button_sprite_name(i, b) else {
                continue;
            };
            let Some(r) = self.rects.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            out.push(HitRect {
                index: i,
                x: r.x as f32,
                y: r.y as f32,
                w: r.w as f32,
                h: r.h as f32,
                priority: r.priority,
            });
        }
        out
    }

    fn button_sprite_name(&self, i: usize, b: &MapButton) -> Option<String> {
        if i >= 4 {
            let row = i - 4;
            let is_event_slot = row < self.rows.len();
            if is_event_slot {
                if self.is_enabled(i) {
                    let name = if self.focus == Some(i) {
                        b.hover_sprite()
                    } else {
                        b.idle_sprite()
                    };
                    return name.map(str::to_owned);
                }
                // 空槽/禁用：画 `3xx`（锁定/禁用图），没有就画常态。
                return b.sprites[2]
                    .clone()
                    .or_else(|| b.idle_sprite().map(str::to_owned));
            }
        }
        b.idle_sprite().map(str::to_owned)
    }

    // ── 输入 ────────────────────────────────────────────────────────────

    /// 处理一条语义输入，返回地图的结论（`None` = 继续）。
    pub fn handle(&mut self, event: rt_gfx::input::InputEvent) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        // 用全名 `InputEvent::*`（不 `use ... as E`）：`tests/behavior_evidence.rs`
        // 的扫描器按 `InputEvent::<Name>` 字面量找键鼠消费者，别名会扫不到
        // （见 docs/137 §台账待登记）。
        match event {
            rt_gfx::input::InputEvent::PointerMove { x, y } => self.pointer_move(x, y),
            rt_gfx::input::InputEvent::PointerLeave => {
                self.hover = None;
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Click { x, y } => {
                if let Some(i) = self.hit_button(x, y) {
                    self.hover = Some(i);
                    if i < 4 {
                        // M1：块切换按钮（原版结果 <= 3 → 换块）不做；点了也不改状态。
                        return MapOutcome::None;
                    }
                    if self.is_enabled(i) {
                        // 原版鼠标悬停即焦点（`0x401CD0` 管悬停/按下/确认）。
                        self.focus = Some(i);
                        return self.select(i);
                    }
                }
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Confirm => {
                if let Some(i) = self.focus {
                    if self.is_enabled(i) {
                        return self.select(i);
                    }
                }
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Cancel => {
                self.outcome = MapOutcome::Menu;
                return self.outcome.clone();
            }
            rt_gfx::input::InputEvent::Down | rt_gfx::input::InputEvent::Right => {
                self.move_focus(true);
                MapOutcome::None
            }
            rt_gfx::input::InputEvent::Up | rt_gfx::input::InputEvent::Left => {
                self.move_focus(false);
                MapOutcome::None
            }
            _ => MapOutcome::None,
        }
    }

    /// `PointerMove`：命中有效事件按钮 → 焦点（悬停图 + 三行 COM 随之切换）。
    /// 命中禁用/空槽或空白处 → 焦点保持不变（不把已有说明清空）。
    pub fn pointer_move(&mut self, x: f32, y: f32) -> MapOutcome {
        if self.outcome != MapOutcome::None {
            return self.outcome.clone();
        }
        self.hover = self.hit_button(x, y);
        if let Some(i) = self.hover {
            if self.is_enabled(i) {
                self.focus = Some(i);
            }
        }
        MapOutcome::None
    }

    fn select(&mut self, i: usize) -> MapOutcome {
        let Some(row) = i.checked_sub(4).and_then(|r| self.rows.get(r)).and_then(|r| r.as_ref()) else {
            return MapOutcome::None;
        };
        self.outcome = MapOutcome::Selected {
            script_id: row.id,
            block: self.block,
            event: (i - 4) as u32,
        };
        self.outcome.clone()
    }

    // ── 精灵计划（无 GPU） ───────────────────────────────────────────────

    /// 当前帧的精灵计划：底图 → 窗口/数字/按钮按**图像头 priority 升序**（稳定排序）。
    ///
    /// 文字层（三行 COM + 说话人）不在计划里 —— 它是一张整屏文字画布，由
    /// [`Self::gpu_sprites`] 在贴图之后压上。
    pub fn sprites(&self) -> Vec<MapSprite> {
        let mut out: Vec<MapSprite> = Vec::new();
        let push = |name: &str, role: MapRole, out: &mut Vec<MapSprite>| {
            let Some(r) = self.rects.get(&name.to_ascii_lowercase()) else {
                return;
            };
            out.push(MapSprite {
                resource: name.to_owned(),
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                priority: r.priority,
                role,
            });
        };
        // 1) 底图：MAP:BASE + BLOCK:BASE0 + BLOCK:BASE1（原版 0x40ED80 / 0x401440 的 OpenGObj 组）。
        push(&self.table.map_base, MapRole::Base, &mut out);
        if let Some(def) = self.block_def() {
            for name in &def.bases {
                push(name, MapRole::Base, &mut out);
            }
        }
        // 2) 窗口：TALK/FACE/PLACE/TIME_WIN + SEMICOLON。
        let w = &self.table.windows;
        for name in [
            w.talk_win.as_str(),
            w.face_win.as_str(),
            w.place_win.as_str(),
            w.time_win.as_str(),
            w.semicolon.as_str(),
        ] {
            push(name, MapRole::Window, &mut out);
        }
        // 3) 时钟数字：Pat0..9（坐标来自 sub_411AC0/0x411BB0，不是图头 pos）。
        for g in table::clock_glyphs(self.clock, w) {
            let Some(r) = self.rects.get(&g.resource.to_ascii_lowercase()) else {
                continue;
            };
            out.push(MapSprite {
                resource: g.resource.clone(),
                x: g.x,
                y: g.y,
                w: r.w,
                h: r.h,
                priority: r.priority,
                role: MapRole::Clock(g.field),
            });
        }
        // 4) 按钮（BTNMAX 个；常态/悬停/空槽回落见 `button_sprite_name`）。
        if let Some(def) = self.block_def() {
            for (i, b) in def.buttons.iter().enumerate() {
                if let Some(name) = self.button_sprite_name(i, b) {
                    push(&name, MapRole::Button(i), &mut out);
                }
            }
        }
        // 层序：图像头 priority 升序（小 = 先画 = 在下）。稳定排序保留同优先级的插入序。
        out.sort_by_key(|s| s.priority);
        out
    }

    // ── GPU 层 ──────────────────────────────────────────────────────────

    fn upload_if_needed(
        &mut self,
        assets: Option<&Assets>,
        renderer: &mut Renderer,
        name: &str,
    ) -> Option<TextureId> {
        let key = name.to_ascii_lowercase();
        if let Some(id) = self.textures.get(&key) {
            return Some(*id);
        }
        let assets = assets?;
        let bytes = assets.read_path(name).ok()?;
        let surface = fmt_image::Surface::decode(&bytes).ok()?;
        let id = renderer.upload(&surface);
        self.textures.insert(key, id);
        Some(id)
    }

    /// 这一帧该画的 GPU 精灵：贴图按需上传，文字画布在最后。
    /// `font` 为 `None` 时只画贴图（与 ADV 的文字层降级同一语义）。
    pub fn gpu_sprites(
        &mut self,
        assets: Option<&Assets>,
        renderer: &mut Renderer,
        font: Option<&fmt_font::SystemFont>,
    ) -> Vec<SpriteDraw> {
        let plan = self.sprites();
        let mut out = Vec::with_capacity(plan.len() + 1);
        for s in &plan {
            let Some(id) = self.upload_if_needed(assets, renderer, &s.resource) else {
                continue;
            };
            out.push(SpriteDraw {
                size: Some((s.w as f32, s.h as f32)),
                ..SpriteDraw::new(id, s.x as f32, s.y as f32)
            });
        }
        // 文字层：三行 COM @ (144,384/408/432) + 说话人 @ (172,349)（ADV 版式）。
        if let (Some(font), Some(row)) = (font, self.focus_row()) {
            let key = TextKey {
                lines: row.com.clone(),
                speaker: row.speaker_name.clone(),
            };
            let mut canvas = Canvas::new(640, 480);
            let mut lines: Vec<fmt_font::layout::Line> = Vec::new();
            for com in &key.lines {
                lines.extend(fmt_font::layout::wrap(com, fmt_font::layout::LINE_BYTES));
            }
            fmt_font::render::draw_lines(
                &mut canvas,
                font,
                &lines,
                (fmt_font::layout::BODY_X as i32, fmt_font::layout::BODY_Y as i32),
                fmt_font::layout::BODY_LINE_HEIGHT as i32,
                1,
                1.0,
            );
            if !key.speaker.is_empty() {
                let name_lines = fmt_font::layout::wrap(&key.speaker, fmt_font::layout::LINE_BYTES);
                fmt_font::render::draw_lines(
                    &mut canvas,
                    font,
                    &name_lines,
                    (fmt_font::layout::NAME_X as i32, fmt_font::layout::NAME_Y as i32),
                    fmt_font::layout::BODY_LINE_HEIGHT as i32,
                    1,
                    1.0,
                );
            }
            if self.text_key.as_ref() != Some(&key) || self.text_tex.is_none() {
                let surface = fmt_image::Surface {
                    width: canvas.width,
                    height: canvas.height,
                    pixels: unpremultiply(canvas.pixels),
                };
                match self.text_tex {
                    Some(id) => {
                        let _ = renderer.update_texture(id, &surface);
                    }
                    None => {
                        self.text_tex = Some(renderer.upload(&surface));
                    }
                }
                self.text_key = Some(key);
            }
            if let Some(id) = self.text_tex {
                out.push(SpriteDraw::new(id, 0.0, 0.0));
            }
        }
        out
    }

    /// 交出持有的全部 GPU 贴图句柄（出栈/关窗时由宿主释放）。
    pub fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out: Vec<TextureId> = self.textures.values().copied().collect();
        self.textures.clear();
        if let Some(id) = self.text_tex.take() {
            out.push(id);
        }
        self.text_key = None;
        out
    }

    /// 没有真资产时的最小状态机测试构造：`map.tbl` 与 tbi 由合成字节生成。
    ///
    /// 只用于不依赖真数据的表驱动测试（例如跨零点过滤已经另测）。
    #[cfg(test)]
    pub fn for_test(table: MapTable, tbi: TbiTable, block: u32) -> Self {
        let clock = GameClock { day: 1, hour: 0, minute: 0 };
        let rows = tbi.active_rows(block, clock.minute_of_day(), &[0u8; 256]);
        let focus = rows.iter().position(|r| r.is_some()).map(|i| 4 + i);
        Self {
            table,
            tbi,
            block,
            clock,
            state28: [1, 1, 1, block, 0, 0, 0],
            rows,
            focus,
            hover: None,
            outcome: MapOutcome::None,
            rects: BTreeMap::new(),
            textures: BTreeMap::new(),
            text_tex: None,
            text_key: None,
        }
    }
}

/// 读 `map.tbl`：`ga_base.tbl[TEX32].MAP` 在容器里的文件名。大小写两种写法都试。
fn read_map_table(assets: &Assets) -> Result<Vec<u8>, String> {
    assets
        .read_path("map.tbl")
        .or_else(|_| assets.read_path("Map.tbl"))
        .map_err(|e| format!("读不到 map.tbl：{e}"))
}

/// `fmt_font::Canvas` 画出来的是**预乘 alpha**，`rt-gfx` 用直通混合 —— 上传前反预乘
/// （与 `modes/adv/mod.rs::unpremultiply` 同一实现；那边是私有函数）。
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

#[cfg(test)]
mod tests {
    use super::*;

    fn open_assets() -> Option<Assets> {
        match Assets::open_default() {
            Ok(a) => Some(a),
            Err(e) => {
                eprintln!("跳过真资产测试：{e}");
                return None;
            }
        }
    }

    /// 打开真资产、真实 `state28`：`{1,1,1,0,0,0,0}`（新游戏初值，docs/81 §5.11）。
    fn real_scene(clock: GameClock, flags: &[u8; 256]) -> Option<MapScene> {
        let assets = open_assets()?;
        match MapScene::open(&assets, [1, 1, 1, 0, 0, 0, 0], clock, flags) {
            Ok(m) => Some(m),
            Err(e) => {
                eprintln!("跳过：{e}");
                None
            }
        }
    }

    #[test]
    fn real_map_open_initial_state_has_expected_plan() {
        let mut flags = [0u8; 256];
        flags[204 / 8] &= !(1 << (204 % 8));
        let Some(m) = real_scene(GameClock { day: 2, hour: 13, minute: 7 }, &flags) else {
            return;
        };
        assert_eq!(m.tbi_no(), 1);
        assert_eq!(m.block(), 0);
        assert_eq!(m.rows().len(), 3);
        assert!(m.rows().iter().all(|r| r.is_some()), "tbi_01 的 3 行 TIME 都是 00:00..23:59");
        assert_eq!(m.focus(), Some(4), "初始焦点 = 第一条有效事件按钮 (4+0)");
        let row = m.focus_row().expect("焦点行");
        assert_eq!(row.id, 1);
        assert_eq!(row.com[0], "佛特：心情很好！");

        let plan = m.sprites();
        // 底图：PMBASE.TBM + pmflr00.t32 + PMPBASE0.T32
        let bases: Vec<&str> = plan
            .iter()
            .filter(|s| s.role == MapRole::Base)
            .map(|s| s.resource.as_str())
            .collect();
        assert_eq!(bases.len(), 3, "MAP:BASE + BLOCK:BASE0 + BLOCK:BASE1：{bases:?}");
        for b in ["PMBASE.TBM", "pmflr00.t32", "PMPBASE0.T32"] {
            assert!(bases.contains(&b), "缺底图 {b}：{bases:?}");
        }
        // 窗口 5 个都在
        for win in ["Pawwin.t32", "Pafwin.t32", "Papwin.t32", "Patwin.t32", "Patsc.t32"] {
            assert!(plan.iter().any(|s| s.role == MapRole::Window && s.resource == win), "缺窗口 {win}");
        }
        // 时钟数字（sub_411BB0）：day=2 一位 → 只画 1 个 Pat2@15；hour=13 → Pat1@55 + Pat3@66；
        // minute=07 → Pat0@95 + Pat7@106。共 5 个图元（day/hour 不补前导零，minute 恒两位）。
        let clock: Vec<(u8, i32, i32, &str)> = plan
            .iter()
            .filter_map(|s| match s.role {
                MapRole::Clock(f) => Some((f, s.x, s.y, s.resource.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(clock.len(), 5, "{clock:?}");
        assert_eq!(clock[0], (0, 15, 40, "Pat2.t32"));
        assert_eq!(clock[1], (1, 55, 58, "Pat1.t32"));
        assert_eq!(clock[2], (1, 66, 58, "Pat3.t32"));
        assert_eq!(clock[3], (2, 95, 58, "Pat0.t32"));
        assert_eq!(clock[4], (2, 106, 58, "Pat7.t32"));
        // 按钮：BTNMAX=8 个都有图；
        let mut buttons: Vec<usize> = plan
            .iter()
            .filter_map(|s| match s.role {
                MapRole::Button(i) => Some(i),
                _ => None,
            })
            .collect();
        buttons.sort_unstable();
        assert_eq!(buttons, vec![0, 1, 2, 3, 4, 5, 6, 7], "BLOCK1 BTNMAX=8 全部进计划（层序按 priority）");
        // 焦点在 4 → 悬停图 PMPB0_04f.t32；非焦点的有效按钮 5、6 用常态图
        let by_idx = |i: usize| {
            plan.iter()
                .find(|s| s.role == MapRole::Button(i))
                .unwrap_or_else(|| panic!("按钮 {i} 不在计划里"))
        };
        assert_eq!(by_idx(4).resource, "PMPB0_04f.t32", "焦点按钮用悬停图");
        assert_eq!(by_idx(5).resource, "PMPB0_05L.t32", "非焦点有效按钮用 1xx");
        // 空槽/静态 7：没有 107 → 回落 307（PMPB0_90.T32）；它不是事件槽（N=3 → 4..6），不可聚焦。
        assert_eq!(by_idx(7).resource, "PMPB0_90.T32", "静态/空槽按钮用 3xx 图");
        assert!(!m.is_enabled(7));
        assert_eq!(m.enabled_buttons(), vec![4, 5, 6], "只有 3 个事件按钮可聚焦");
        // 层序：priority 非降
        let pr: Vec<u32> = plan.iter().map(|s| s.priority).collect();
        assert!(pr.windows(2).all(|w| w[0] <= w[1]), "计划必须按 priority 升序：{pr:?}");
        // 每个精灵都有合法尺寸
        assert!(plan.iter().all(|s| s.w > 0 && s.h > 0));
    }

    #[test]
    fn real_map_pointer_move_click_switches_focus_and_commits() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        let plan = m.sprites();
        let center = |i: usize| -> (f32, f32) {
            let s = plan.iter().find(|s| s.role == MapRole::Button(i)).unwrap();
            (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0)
        };
        // 悬停第 2 个事件按钮（i=5 → row 1：梅尔优… 牌）：三行 COM 切换
        let (x, y) = center(5);
        assert_eq!(m.handle(rt_gfx::input::InputEvent::PointerMove { x, y }), MapOutcome::None);
        assert_eq!(m.focus(), Some(5));
        assert_eq!(m.focus_row().unwrap().com[0], "梅尔优：心情很好！");
        assert_eq!(m.focus_row().unwrap().com[1], "兰花：心情很好！");
        assert_eq!(m.focus_row().unwrap().com[2], "薄荷：心情很好！");
        // 计划里按钮 4 回到常态、按钮 5 换悬停图
        let plan2 = m.sprites();
        assert_eq!(plan2.iter().find(|s| s.role == MapRole::Button(4)).unwrap().resource, "PMPB0_04L.t32");
        assert_eq!(plan2.iter().find(|s| s.role == MapRole::Button(5)).unwrap().resource, "PMPB0_05f.t32");
        // 点按钮 6（row 2）：选中 → Selected{script_id=ID(1_2_0001)=1, block=0, event=2}
        let (x6, y6) = center(6);
        let out = m.handle(rt_gfx::input::InputEvent::Click { x: x6, y: y6 });
        assert_eq!(out, MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
        assert_eq!(m.focus(), Some(6));
        // 选中后状态锁定：再点别的不会改（原版 phase 进入淡出）
        assert_eq!(m.handle(rt_gfx::input::InputEvent::Click { x: 0.0, y: 0.0 }), out);
    }

    #[test]
    fn real_map_keyboard_focus_enter_escape_and_tab() {
        let Some(mut m) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        assert_eq!(m.focus(), Some(4));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(5));
        let _ = m.handle(rt_gfx::input::InputEvent::Right);
        assert_eq!(m.focus(), Some(6));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(4), "循环回到第一个有效按钮（按钮 7 空槽不可聚焦）");
        let _ = m.handle(rt_gfx::input::InputEvent::Up);
        assert_eq!(m.focus(), Some(6), "反向循环");
        let _ = m.handle_tab(false);
        assert_eq!(m.focus(), Some(4), "Tab 正向");
        let _ = m.handle_tab(true);
        assert_eq!(m.focus(), Some(6), "Shift+Tab 反向");
        // Enter 确认 → 选中按钮 6 的事件（tbi_01 的 1_2_0001 ID=1）
        let out = m.handle(rt_gfx::input::InputEvent::Confirm);
        assert_eq!(out, MapOutcome::Selected { script_id: 1, block: 0, event: 2 });
        // Esc：另开一局，Cancel → Menu
        let Some(mut m2) = real_scene(GameClock { day: 0, hour: 12, minute: 0 }, &[0u8; 256]) else { return };
        assert_eq!(m2.handle(rt_gfx::input::InputEvent::Cancel), MapOutcome::Menu);
        assert_eq!(m2.outcome(), &MapOutcome::Menu);
    }

    #[test]
    fn real_map_disabled_or_empty_slots_do_not_take_focus_or_click() {
        // tbi_02 + state[3]=1（BLOCK2，4 行）+ 12:00 + 无 flag：
        // 行 0/3 有效（ID 206/209），行 1/2 空槽（2_1_0002 等不满足 ON/OFF/TIME）。
        let Some(assets) = open_assets() else { return };
        let mut state = [2u32, 1, 1, 1, 0, 0, 0];
        let clock = GameClock { day: 0, hour: 12, minute: 0 };
        let mut m = match MapScene::open(&assets, state, clock, &[0u8; 256]) {
            Ok(m) => m,
            Err(e) => {
                eprintln!("跳过：{e}");
                return;
            }
        };
        assert_eq!(m.block(), 1);
        assert_eq!(m.tbi_no(), 2);
        assert_eq!(m.rows().len(), 4);
        assert!(m.rows()[0].is_some());
        assert!(m.rows()[1].is_none(), "行 1 空槽");
        assert!(m.rows()[2].is_none(), "行 2 空槽");
        assert!(m.rows()[3].is_some());
        assert_eq!(m.focus(), Some(4));
        // 键盘只在有效按钮 [4,7] 间循环
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(7));
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(4));
        // 空槽按钮 5/6 显示 3xx 锁定图，且悬停/点击都不改焦点、不选中
        let plan = m.sprites();
        let b5 = plan.iter().find(|s| s.role == MapRole::Button(5)).expect("空槽按钮仍画 3xx");
        assert_eq!(b5.resource, "PMPB1_09.t32");
        let b6 = plan.iter().find(|s| s.role == MapRole::Button(6)).expect("空槽按钮 6 有 3xx");
        assert_eq!(b6.resource, "PMPB1_10.t32");
        let (x5, y5) = (b5.x as f32 + b5.w as f32 / 2.0, b5.y as f32 + b5.h as f32 / 2.0);
        let _ = m.handle(rt_gfx::input::InputEvent::PointerMove { x: x5, y: y5 });
        assert_eq!(m.hover(), Some(5));
        assert_eq!(m.focus(), Some(4), "悬停空槽不改焦点");
        assert_eq!(
            m.handle(rt_gfx::input::InputEvent::Click { x: x5, y: y5 }),
            MapOutcome::None,
            "点空槽不选中"
        );
        // 点块切换按钮（按钮 0，flags 0x04 静态导航）→ M1 不换块
        let b0 = plan.iter().find(|s| s.role == MapRole::Button(0)).unwrap();
        let (x0, y0) = (b0.x as f32 + b0.w as f32 / 2.0, b0.y as f32 + b0.h as f32 / 2.0);
        assert_eq!(
            m.handle(rt_gfx::input::InputEvent::Click { x: x0, y: y0 }),
            MapOutcome::None
        );
        assert_eq!(m.block(), 1);
        // 焦点选到第二个有效按钮 7，Enter → ID 209 / block 1 / event 3
        let _ = m.handle(rt_gfx::input::InputEvent::Down);
        assert_eq!(m.focus(), Some(7));
        assert_eq!(
            m.handle(rt_gfx::input::InputEvent::Confirm),
            MapOutcome::Selected { script_id: 209, block: 1, event: 3 }
        );
        // 另一个块的默认选择：state[3]=3（BLOCK4，8 行）12:00 → 行 0,2,3,4,7 有效
        state[3] = 3;
        let m = MapScene::open(&assets, state, clock, &[0u8; 256]).expect("BLOCK4 应能打开");
        assert_eq!(m.rows().len(), 8);
        let active: Vec<usize> = m.rows().iter().enumerate().filter_map(|(i, r)| r.as_ref().map(|_| i)).collect();
        assert_eq!(active, vec![0, 2, 3, 4, 7]);
        let enabled = m.enabled_buttons();
        assert_eq!(enabled, vec![4, 6, 7, 8, 11]);
    }
}
