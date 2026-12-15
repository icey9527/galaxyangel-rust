//! `\ParamWin`（`sub_428FF0` @ `0x428FF0`）压栈的参数窗覆盖层（场景类型 10）。
//!
//! # 原版是什么（逐条机器码，详见 `docs/108-ParamWin参数窗覆盖层.md`）
//!
//! `\ParamWin`（码 19，无参）**不是**「独立 `param` 场景的入口」也不是换场景：
//!
//! ```text
//! sub_428FF0 @ 0x428FF0（ADV 子状态机，adv+0x134 三档，与 \Chapter 的 sub_429070 同形）
//!   0x428FF3  mov eax,[esi+0x134] / sub 0 / je 0x429017    ; == 0 才发
//!   0x429019  push 0 / call 0x425370                        ; FontClear(0) → 0x42537A 清锁存位
//!   0x429026  call 0x423FF0(0xa)                            ; adv+0x130 = 10
//!   0x429045  [game+0x31c..] = {10, 2, 1, 0}                ; type=10 sub=2 stage=1 payload=0
//!   0x42905C  [esi+0x134] = 1
//!   0x429004  call 0x423FD0                                 ; == 2 时只释放（不重发）
//! ```
//!
//! 消费链：
//!
//! ```text
//! sub_404B20 @ 0x404B20（导演帧）
//!   if ([game+0x31c] != 0) { 快照 4 个 dword → 清空 → sub_405C70(game, tmp) }
//! sub_405C70 case 10 → sub_403140(0x20) + ctor 0x413510（vtable 0x4D3FD8）
//!   a2[1] == 2 ⇒ 压栈（不销毁旧场景）—— 和 \Chapter 的 sub=2 同一条路径；
//!                 只有 a2[1] == 1 才 for(每个旧节点) vtable[0](node, 1) 清场
//! sub_404B20 每帧只调栈顶节点的 [3] Update ⇒ 参数窗在屏期间 ADV 整帧冻结
//! ```
//!
//! ⇒ **类型 10 与独立 `param` 场景是同一个类**（`0x413510`，32 B）：
//! 独立入口用的是 `sub_4050A0` 的别的请求，而 `\ParamWin` 请求 `sub = 2`。
//! `sub` 字段不选类，只决定「压栈还是清场」。
//!
//! # Init `0x413680` 画什么
//!
//! `ga_base.tbl [TEX32] PARAM` → `param.tbl`；`[PARAM]` 段：
//!
//! | 键 | 值（容器里实测的字节） | 用途 |
//! |---|---|---|
//! | `PATH` | `dat\gadat032.pak+` | 容器前缀 |
//! | `BASE` | `psscr00.rat` | 第一层：整屏 640×480 面板 + 32 个对象（含按钮 170） |
//! | `BASE2` | `psscr01.rat` | 第二层：`pseff01.prm` 全屏黑幕（t=0 FF → t=7 00 → t=54 FF） |
//! | `FACE` | `Psf%02d_%02d.rat` | 每角色一个嵌套 `.rat`（`GetIntFromIdx(i)` 作第 1 参，`record+0 + 2` 作第 2 参） |
//! | `BAR` | 14 字节 ASCII：`70 73 70 6d 62 25 64 5f 25 64 2e 74 33 32`（`%d` 两次） | 每角色若干条贴图（第 1 参同上，第 2 参 `0..(11*record+16-1)/max(1,record+20)`，上限 10） |
//! | `PARAM#0..4` | `2 3 4 5 6` | `GetIntFromIdx(i)` 的返回值（5 个角色记录） |
//!
//! `OpenGObj(BASE/BASE2, 1)` 即 `SetEffect(1)`：`0 → fade_in(23)` tick @60fps 淡入后
//! 钳住发 `0x4845`；`OnMsg 0x414170` 收到 `0x4845 + IsShow` 真时调 `sub_414090(this,1)`
//! （给脸/条逐层 `SetEffect(1, 50*(j+1))` 并置 `flags |= 1`）。
//!
//! 关闭：`OnMsg 0x48AB / wparam == 170`（`psscr00.rat` 的按钮 170）→
//! `SetEffect(2)` 到 `fade_out(55)` → `Show(0)` → `0x4845 + !IsShow` → `req+8 = 5` 出栈。
//! `OnKeyDown 0x414260`：**只在 `flags & 1` 置位后**响应 Esc（清位、SysSE(2)、合成一条
//! `0x48AB / 170`）。**没有超时**：原版就是无限等输入。
//!
//! # 本轮实现边界（诚实记账，不假装）
//!
//! * **画**：`BASE` + `BASE2` 两层（`RatScene` + `.prm` 实色；第二层就是黑白幕）。
//! * **输入**：左键点中 `psscr00.rat` 的按钮 170（`RatButtonManager` 命中）→ 淡出；
//!   入场完成（`flags |= 1`）后 Esc → 淡出；入场未完成时 Esc 无效；Ctrl 只在入场段前加速。
//! * **不画**：`FACE` 与 `BAR`。格式/参数已经逆清（见上表），但它们的输入是
//!   `game+0x776` 里那 5 条 48 字节**角色状态记录**（`+0` / `+16` / `+20` 三个字段）；
//!   该记录来自存档里的 632 字节槽位数据（`sub_415B00` 拷 `slot+32+588` 的 48 字节向量），
//!   本移植既没有这份状态模型，也没有「一个 CGMan 里嵌多个 `.rat` 场景」的合成器。
//!   硬造 5 条记录画脸/条就是造假 —— 所以不做，留待状态数据接线后再补。
//! * **不接**独立 `SceneKind::Param` 的 router（同 `modes/param.rs`，本轮不动）。
//!
//! # 资源名从哪来
//!
//! 全部来自 `ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]` 的 `PATH+BASE/BASE2`
//! （与 `modes/param.rs` 的 `resolve_param_layers` 同一张表、同一条链）。
//! **本文件的生产代码里没有 `.rat` / `.t32` 文件名字面量** —— 有测试钉着。

use rt_gfx::{Renderer, SpriteDraw, TextureId};

use super::rat_layer::{self, RatScene};
use crate::assets_source::Assets;
use crate::resource_index::ResourceIndex;

/// 参数窗的关闭按钮 ID（原版 `0x41418B cmp [esp+4+arg_4], 0AAh` = 170；
/// 也是 `0x414295 push 0AAh` 合成消息里的那个值）。
pub(crate) const BUTTON_CLOSE: i32 = 170;

/// 没有 GPU（或资源坏了）时最多等多少帧就放弃，避免永久冻住 ADV。
///
/// 与章节卡同一值：正常路径下第一帧 `sprites()` 就装上；只有渲染器不可用
/// 这类异常才会走到。
const MAX_ENTER_FRAMES_WITHOUT_SCENE: u32 = 120;

/// 生命周期相位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// `OpenGObj(...,1)` 的 `SetEffect(1)`：`0 → fade_in`。
    Entering,
    /// 入场完成（`0x4845 + IsShow` ⇒ `flags |= 1`），等按钮 170 / Esc。
    Armed,
    /// `SetEffect(2)`：`fade_in → fade_out`，到终点 `Show(0)`。
    Leaving,
    /// `Show(0)` ⇒ `req+8 = 5` ⇒ 节点出栈。
    Finished,
}

/// `param.tbl [PARAM]` 的解析结果（**不碰 GPU**）。
///
/// `params` 是 `PARAM#0..4` 的整数值（`GetIntFromIdx(i)` 的返回值）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParamTable {
    /// `PATH`（容器前缀，原版拼接用；`get_resolved` 已把它并进两条 `.rat`）。
    pub path: String,
    /// `BASE` 的容器条目名。
    pub base: String,
    /// `BASE2` 的容器条目名。
    pub base2: String,
    /// `FACE` 的格式串（原版 `wsprintfA(buf, FACE, GetIntFromIdx(i), record+0 + 2)`）。
    pub face_template: String,
    /// `BAR` 的格式串（原版 `wsprintfA(buf, BAR, GetIntFromIdx(i), k)`）。
    pub bar_template: String,
    /// `PARAM#i`（`i = 0..`，升序 ordinal）。
    pub params: Vec<u32>,
}

impl ParamTable {
    /// 原版 FACE 文件名：`wsprintfA(buf, FACE, PARAM#i, record+0 + 2)`。
    ///
    /// `record0` 是 48 字节角色状态记录的 `+0` 字段（原版公式 `+ 2`）。
    /// 第一参来自 `PARAM#i`（`GetIntFromIdx`）。
    #[allow(dead_code, reason = "FACE/BAR 接线前的纯函数：记录源（game+0x776）还没接，测试钉住格式")]
    pub(crate) fn face_name(&self, i: usize, record0: i32) -> Option<String> {
        let value = *self.params.get(i)?;
        render_template(&self.face_template, &[i64::from(value), i64::from(record0) + 2])
    }

    /// 原版 BAR 文件名：`wsprintfA(buf, BAR, PARAM#i, k)`。
    ///
    /// `k` 是 `0..bar_count(record16, record20)`。
    #[allow(dead_code, reason = "FACE/BAR 接线前的纯函数：记录源（game+0x776）还没接，测试钉住格式")]
    pub(crate) fn bar_name(&self, i: usize, k: u32) -> Option<String> {
        let value = *self.params.get(i)?;
        render_template(&self.bar_template, &[i64::from(value), i64::from(k)])
    }

    /// 每条角色记录画多少根条（`0x413Fxx` 的公式）：
    ///
    /// ```text
    /// den = max(1, record+20)
    /// n   = (11 * record+16 - 1) / den      // C 向零截断
    /// clamp n 到 0..=10
    /// ```
    #[allow(dead_code, reason = "FACE/BAR 接线前的纯函数：记录源（game+0x776）还没接，测试钉住公式")]
    pub(crate) fn bar_count(record16: i32, record20: i32) -> u32 {
        let den = if record20 <= 1 { 1 } else { record20 };
        let n = (11i64 * i64::from(record16) - 1) / i64::from(den);
        n.clamp(0, 10) as u32
    }
}

/// 把 `param.tbl` 的格式串按原版 `wsprintfA` 的 `%d` / `%0Nd` 语义填出来。
///
/// 原版用的就是 `wsprintfA(buf, tmpl, int, int)`（`0x413C8C` / `0x413Fxx`）：
/// `FACE` 模板实测是 `Psf%02d_%02d.rat`（两位补 0），`BAR` 模板是两个裸 `%d`。
/// 所以只支持 `%[0][width]d`（以及 `%%`）—— 不是通用 printf。
#[allow(dead_code, reason = "FACE/BAR 名字渲染：记录源还没接，当前由测试调用")]
fn render_template(template: &str, args: &[i64]) -> Option<String> {
    let mut out = String::with_capacity(template.len() + 8);
    let mut rest = template;
    let mut next = 0usize;
    while let Some(pos) = rest.find('%') {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 1..];
        if let Some(stripped) = after.strip_prefix('%') {
            out.push('%');
            rest = stripped;
        } else {
            // `%[0][width]d`
            let digits_end = after
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(after.len());
            let spec = &after[..digits_end];
            if after[digits_end..].starts_with('d') {
                let value = *args.get(next)?;
                next += 1;
                let (zero_pad, width) = if let Some(w) = spec.strip_prefix('0') {
                    (true, w.parse::<usize>().unwrap_or(0))
                } else if spec.is_empty() {
                    (false, 0)
                } else {
                    (false, spec.parse::<usize>().unwrap_or(0))
                };
                let text = value.to_string();
                if text.len() < width {
                    let pad = if zero_pad { '0' } else { ' ' };
                    for _ in 0..(width - text.len()) {
                        out.push(pad);
                    }
                }
                out.push_str(&text);
                rest = &after[digits_end + 1..];
            } else {
                // 不认识的转换：原样保留（照 wsprintf 对未知格式的宽容行为）。
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Some(out)
}

/// 解析 `ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]`。
///
/// 与 `modes/param.rs::resolve_param_layers` 同一条链（但那里是 CLI 模式，
/// 这里给 `\ParamWin` 覆盖层用；不改那个文件）。
pub(crate) fn resolve_param_table(assets: &Assets) -> Result<ParamTable, String> {
    let base_bytes = assets
        .read_path("ga_base.tbl")
        .map_err(|e| format!("读不到 ga_base.tbl：{e}"))?;
    let base =
        ResourceIndex::parse(&base_bytes).map_err(|e| format!("ga_base.tbl 解析失败：{e}"))?;
    let param_tbl = base
        .get_path("TEX32", "PARAM")
        .ok_or("ga_base.tbl 的 [TEX32] PARAM 取不到值")?;
    let param_entry = param_tbl
        .entry()
        .ok_or_else(|| format!("ga_base.tbl [TEX32] PARAM = {param_tbl} 不是「容器+条目」形态"))?;

    let tbl_bytes = assets
        .read_path(param_entry)
        .map_err(|e| format!("读不到 {param_entry}：{e}"))?;
    let tbl =
        ResourceIndex::parse(&tbl_bytes).map_err(|e| format!("{param_entry} 解析失败：{e}"))?;

    let entry_of = |key: &str| -> Result<String, String> {
        let path = tbl
            .get_resolved("PARAM", key)
            .ok_or_else(|| format!("{param_entry} 的 [PARAM] {key} 取不到值"))?;
        let entry = path
            .entry()
            .ok_or_else(|| format!("{param_entry} [PARAM] {key} = {path} 不是「容器+条目」形态"))?;
        Ok(entry.to_owned())
    };
    let path = tbl
        .get("PARAM", "PATH")
        .ok_or_else(|| format!("{param_entry} 的 [PARAM] PATH 取不到值"))?
        .to_owned();
    let face_template = tbl
        .get("PARAM", "FACE")
        .ok_or_else(|| format!("{param_entry} 的 [PARAM] FACE 取不到值"))?
        .to_owned();
    let bar_template = tbl
        .get("PARAM", "BAR")
        .ok_or_else(|| format!("{param_entry} 的 [PARAM] BAR 取不到值"))?
        .to_owned();
    let mut params = Vec::new();
    for i in 0..64u32 {
        let Some(raw) = tbl.get_by_id("PARAM", i) else {
            break;
        };
        let value = raw
            .trim()
            .parse::<u32>()
            .map_err(|e| format!("{param_entry} [PARAM] #{i} = {raw:?} 不是整数：{e}"))?;
        params.push(value);
    }
    Ok(ParamTable {
        path,
        base: entry_of("BASE")?,
        base2: entry_of("BASE2")?,
        face_template,
        bar_template,
        params,
    })
}

/// 一个在屏的参数窗覆盖层。
pub(crate) struct ParamWindow {
    /// `BASE` / `BASE2` 的容器条目名（顺序固定：先 BASE 后 BASE2）。
    entries: [String; 2],
    /// 两层的 `.rat` 描述表（时长在没 GPU 的帧里也要算得出来）。
    rats: [fmt_rat::Rat; 2],
    /// 已装上的两层。`None` = 还没到绘制帧 / 装入失败。
    scenes: [Option<RatScene>; 2],
    /// 当前相位。
    phase: Phase,
    /// 还没装上 `scenes[0]` 的帧数（见 [`MAX_ENTER_FRAMES_WITHOUT_SCENE`]）。
    frames_without_scene: u32,
}

impl ParamWindow {
    /// 用解析好的两条条目名 + `.rat` 造一个参数窗（不碰 GPU）。
    pub(crate) fn new(entries: [String; 2], rats: [fmt_rat::Rat; 2]) -> Self {
        Self {
            entries,
            rats,
            scenes: [None, None],
            phase: Phase::Entering,
            frames_without_scene: 0,
        }
    }

    /// 第一层（`BASE`）的条目名（诊断用）。
    #[allow(dead_code, reason = "诊断接口：日志/测试")]
    pub(crate) fn entry(&self) -> &str {
        &self.entries[0]
    }

    /// 第二层（`BASE2`）的条目名（诊断用）。
    #[allow(dead_code, reason = "诊断接口：测试")]
    pub(crate) fn entry2(&self) -> &str {
        &self.entries[1]
    }

    /// 当前相位（测试/诊断用）。
    #[allow(dead_code, reason = "诊断/测试接口：钉住相位机的每一档")]
    pub(crate) fn phase(&self) -> Phase {
        self.phase
    }

    /// 是否已结束（可以出栈）。
    pub(crate) fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// 是否已入场完成（原版 `flags & 1`；Esc 的前提）。
    #[allow(dead_code, reason = "诊断/测试接口：隔离出 flags & 1 语义")]
    pub(crate) fn is_armed(&self) -> bool {
        matches!(self.phase, Phase::Armed | Phase::Leaving)
    }

    /// `.rat` 每帧毫秒（`1000 / fps`）。
    fn per_frame_ms(rat: &fmt_rat::Rat) -> u32 {
        rat.millis_per_frame().unwrap_or(0)
    }

    /// 入场段时长（`fade_in` tick × 每帧毫秒，取 BASE 的时间轴；两层在真实
    /// 数据里同为 60fps / 23 / 55）。
    pub(crate) fn entry_ms(&self) -> u32 {
        u32::from(self.rats[0].fade_in).saturating_mul(Self::per_frame_ms(&self.rats[0]))
    }

    /// 淡出段时长（`SetEffect(2)` 的 `fade_in → fade_out`）。
    pub(crate) fn exit_ms(&self) -> u32 {
        self.rats[0]
            .end_tick()
            .saturating_sub(self.rats[0].rest_tick())
            .saturating_mul(Self::per_frame_ms(&self.rats[0]))
    }

    /// 推进一帧。`ctrl_held` = 原版 `0x41364C GetAsyncKeyState(17)`；
    /// 只在入场段（`!(flags & 1)`）生效。
    ///
    /// 原版 `Update 0x413630`：`ms = sub_494D2C(dt * 1000)`，然后
    /// `if (!(flags&1) && GetAsyncKeyState(17)&0x8001) ms *= 10`。
    /// 入场完成后再按住 Ctrl 不加速 —— 这里把「入场段」当作 `!(flags&1)`。
    pub(crate) fn tick(&mut self, delta_ms: u32, ctrl_held: bool) {
        if self.phase == Phase::Finished {
            return;
        }
        let delta = if ctrl_held && self.phase == Phase::Entering {
            delta_ms.saturating_mul(10)
        } else {
            delta_ms
        };
        for scene in self.scenes.iter_mut().flatten() {
            scene.advance(delta);
        }
        match self.phase {
            Phase::Entering => {
                if self.scenes[0].is_none() {
                    self.frames_without_scene = self.frames_without_scene.saturating_add(1);
                    if self.frames_without_scene > MAX_ENTER_FRAMES_WITHOUT_SCENE {
                        eprintln!(
                            "[参数窗] {} 迟迟没装上，放弃这个窗（脚本继续）",
                            self.entries[0]
                        );
                        self.phase = Phase::Finished;
                        return;
                    }
                }
                // `0x414170`：`0x4845` + `IsShow` 为真 ⇒ `sub_414090(this,1)` ⇒ `flags |= 1`。
                // `RatScene::is_frozen()` 就是播放头钳在 fade_in 的那一刻。
                if self.scenes[0].as_ref().is_some_and(RatScene::is_frozen) {
                    self.phase = Phase::Armed;
                }
            }
            Phase::Armed => {}
            Phase::Leaving => {
                // `Show(0)`（`0x62094BD4`）后 `0x4845` 再来一次，这次 `IsShow` 为假
                // ⇒ `req+8 = 5` ⇒ 节点出栈。以 BASE 的隐藏为准（原版就是这个 GObj）。
                if self.scenes[0].as_ref().is_none_or(RatScene::is_hidden) {
                    self.phase = Phase::Finished;
                }
            }
            Phase::Finished => {}
        }
    }

    /// `SetEffect(2)`：两层一起进淡出段（`0x414170` 的 0x48AB/170 分支）。
    fn begin_leave(&mut self) {
        if matches!(self.phase, Phase::Leaving | Phase::Finished) {
            return;
        }
        for scene in self.scenes.iter_mut().flatten() {
            scene.start_fade_out();
        }
        self.phase = Phase::Leaving;
    }

    /// Esc（`0x414260`）：**只有 `flags & 1`（入场完成）置位后**才响应。
    /// 返回是否真的触发。
    pub(crate) fn press_escape(&mut self) -> bool {
        if self.phase == Phase::Armed {
            self.begin_leave();
            true
        } else {
            false
        }
    }

    /// 左键点击（原版按钮管理器 → `0x48AB / wparam = 170` → `0x414170`）。
    ///
    /// `OnMsg` 的 0x48AB 分支**没有** `flags & 1` 门槛，所以入场期间点中
    /// 关闭按钮也会立刻淡出。返回是否点中并开始退场。
    pub(crate) fn click(&mut self, x: f32, y: f32) -> bool {
        if matches!(self.phase, Phase::Leaving | Phase::Finished) {
            return false;
        }
        let hit = self.scenes[0]
            .as_mut()
            .and_then(|scene| scene.click_button_at(x, y));
        if hit == Some(BUTTON_CLOSE) {
            self.begin_leave();
            true
        } else {
            false
        }
    }

    /// 把两层 `.rat` 的贴图传上 GPU 并建出 [`RatScene`]（第一帧绘制时调一次）。
    ///
    /// BASE 装不上就放弃整个窗（不冻脚本）；BASE2 装不上只是少一层黑幕。
    pub(crate) fn ensure_loaded(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) {
        if self.phase == Phase::Finished {
            return;
        }
        if self.scenes[0].is_some() && self.scenes[1].is_some() {
            return;
        }
        let Some(assets) = assets else {
            eprintln!("[参数窗] 没有资源入口，跳过 {}", self.entries[0]);
            self.phase = Phase::Finished;
            return;
        };
        for i in 0..2 {
            if self.scenes[i].is_some() {
                continue;
            }
            match rat_layer::scene_from_rat(
                self.rats[i].clone(),
                assets,
                renderer,
                &self.entries[i],
            ) {
                Ok(scene) => self.scenes[i] = Some(scene),
                Err(why) if i == 0 => {
                    eprintln!("[参数窗] {} 装不上（{why}），跳过这个窗", self.entries[0]);
                    self.phase = Phase::Finished;
                    return;
                }
                Err(why) => eprintln!("[参数窗] {} 装不上（{why}），只画 BASE", self.entries[1]),
            }
        }
    }

    /// 这一帧要画的精灵：按 `OpenGObj` 顺序（BASE → BASE2）排列，
    /// 后者盖前者。调用方负责把它们 push 在 ADV 层之上、指针之下。
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
        let mut out = Vec::new();
        for scene in self.scenes.iter().flatten() {
            out.extend(scene.sprites());
        }
        out
    }

    /// 交出持有的全部 GPU 贴图（出栈 / 关窗时调）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out = Vec::new();
        for scene in self.scenes.iter_mut().flatten() {
            out.extend(scene.drain_textures());
        }
        out
    }

    /// 不碰 GPU 的同形构造：贴图句柄为空，相位/时长照常可测。
    #[cfg(test)]
    pub(crate) fn for_test(entries: [String; 2], rats: [fmt_rat::Rat; 2]) -> Self {
        let mut win = Self::new(entries, rats);
        for i in 0..2 {
            win.scenes[i] = Some(rat_layer::scene_without_gpu(
                win.rats[i].clone(),
                &win.entries[i],
            ));
        }
        win
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth(fps: u16, frame: u32, fade_in: u16, fade_out: u16) -> fmt_rat::Rat {
        let mut rat = crate::modes::minimal::synthetic_rat(&["psbase.tbm"], frame, fade_in, fade_out);
        rat.fps = fps;
        rat
    }

    fn window_with(fps: u16, frame: u32, fade_in: u16, fade_out: u16) -> ParamWindow {
        let rat = synth(fps, frame, fade_in, fade_out);
        ParamWindow::for_test(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
        )
    }

    fn advance_until_armed(win: &mut ParamWindow) -> u32 {
        let mut frames = 0;
        while win.phase() != Phase::Armed {
            win.tick(16, false);
            frames += 1;
            assert!(frames < 10_000, "入场必须能结束");
        }
        frames
    }

    /// ① 入场没完 Esc 无效（`0x41426C test al,1 / jz` 的门槛是 `flags & 1`）。
    #[test]
    fn escape_before_armed_is_ignored() {
        let mut win = window_with(60, 140, 23, 55);
        assert_eq!(win.phase(), Phase::Entering);
        assert!(!win.press_escape(), "入场没完时 Esc 必须无效");
        assert_eq!(win.phase(), Phase::Entering);
    }

    /// ② 入场完成后 Esc → 淡出 → `Show(0)` → 结束（`0x414260` + `0x414170`）。
    #[test]
    fn escape_after_armed_fades_out_and_finishes() {
        let mut win = window_with(60, 140, 23, 55);
        advance_until_armed(&mut win);
        assert!(win.is_armed());
        assert!(win.press_escape(), "入场完成后 Esc 必须触发退场");
        assert_eq!(win.phase(), Phase::Leaving);
        let mut frames = 0;
        while !win.is_finished() {
            win.tick(16, false);
            frames += 1;
            assert!(frames < 10_000, "淡出必须能结束");
        }
        assert_eq!(win.phase(), Phase::Finished);
    }

    /// ③ 没有任何输入时**不会自己结束**（原版没有计时器/超时；无限等输入）。
    #[test]
    fn waits_for_input_forever_without_a_timeout() {
        let mut win = window_with(60, 140, 23, 55);
        advance_until_armed(&mut win);
        // 推进 100 秒：仍然停在 Armed（没有隐藏、没有自动淡出）
        for _ in 0..6_250 {
            win.tick(16, false);
        }
        assert_eq!(win.phase(), Phase::Armed, "原版参数窗没有超时，必须一直等输入");
        assert!(!win.is_finished());
    }

    /// ④ 运动用时就来自 `.rat` 文件头（改 `fade_in` / `fade_out` / `fps` 就变）。
    #[test]
    fn duration_comes_from_the_rat_not_from_constants() {
        let a = window_with(60, 140, 23, 55);
        assert_eq!(a.entry_ms(), 23 * 16, "入场 = fade_in × (1000/fps)");
        assert_eq!(a.exit_ms(), (55 - 23) * 16, "淡出 = (fade_out-fade_in) × (1000/fps)");
        let b = window_with(30, 140, 10, 40);
        assert_eq!(b.entry_ms(), 10 * 33);
        assert_eq!(b.exit_ms(), 30 * 33);
        assert_ne!(a.entry_ms(), b.entry_ms());
    }

    /// ⑤ Ctrl：入场段中 ×10，入场完成后不再加速（`0x413645..0x41365E`）。
    #[test]
    fn ctrl_boost_only_while_entering() {
        let mut fast = window_with(60, 140, 23, 55);
        let mut slow = window_with(60, 140, 23, 55);
        // 第一帧 `SetEffect(1)` 的 bit0 强制只推进 1ms（`RAT_EFFECT_FORCE_ONE_TICK`），
        // 先把这一帧吃掉，再比较加速。
        fast.tick(16, false);
        slow.tick(16, false);
        // 一帧 16ms×10 = 160ms；RatScene::advance 的单次 tick 上限是 3，
        // 但只需要证明「比不按 Ctrl 推进得多」。
        fast.tick(16, true);
        slow.tick(16, false);
        assert!(
            fast.scenes[0].as_ref().unwrap().effect_tick()
                > slow.scenes[0].as_ref().unwrap().effect_tick(),
            "入场段按住 Ctrl 必须加速"
        );
        // 入场完成后：Ctrl 不再加速（推进量只由 dt 决定）。
        let mut armed = window_with(60, 140, 23, 55);
        advance_until_armed(&mut armed);
        let before = armed.scenes[0].as_ref().unwrap().loop_tick();
        armed.tick(16, true);
        let after_ctrl = armed.scenes[0].as_ref().unwrap().loop_tick();
        let advanced_ctrl = after_ctrl.wrapping_sub(before);
        // 同样从 Armed 起步、不按 Ctrl：推进量必须一样
        let mut plain = window_with(60, 140, 23, 55);
        advance_until_armed(&mut plain);
        let b0 = plain.scenes[0].as_ref().unwrap().loop_tick();
        plain.tick(16, false);
        let b1 = plain.scenes[0].as_ref().unwrap().loop_tick();
        assert_eq!(
            advanced_ctrl,
            b1.wrapping_sub(b0),
            "入场完成后 Ctrl 不许再乘 10"
        );
    }

    /// ⑥ 按钮 170 是关闭键：命中 → Leaving；未命中不触发。
    ///
    /// 合成 `.rat` 的第二个对象挂 buttonID=170（`synthetic_rat_with_buttons`），
    /// 它的四边形中心/Rect 由 `RatButtonManager` 的通用规则算出。
    #[test]
    fn close_button_is_170_only() {
        use rt_rat_scene::TextureTable;
        let names = ["psbase.tbm", "psbtn00.t32"];
        // tags 的第二个参数是 buttonID；位置由 synthetic 的规则给出（obj1）。
        let bg = crate::modes::minimal::synthetic_rat_with_buttons(
            &names,
            &[(1, BUTTON_CLOSE, 0)],
            23,
        );
        let mut table = TextureTable::new();
        table.insert("psbase.tbm", 640, 480);
        table.insert("psbtn00.t32", 100, 40);
        let mut win = ParamWindow::new(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [bg.clone(), bg],
        );
        win.scenes[0] = Some(rat_layer::scene_with_table_without_gpu(
            win.rats[0].clone(),
            table,
            "base.rat",
        ));
        // 先让它进入 Armed（按钮命中与入场无关，但为了路径完整）。
        advance_until_armed(&mut win);
        assert!(!win.click(-5.0, -5.0), "窗外/空白处的点击不该关窗");
        assert_eq!(win.phase(), Phase::Armed);
        // 该合成 rat 的按钮在 x = 1*? 由合成规则决定；用 RatButtonManager 的命中点。
        let mut hit = None;
        'scan: for y in (0..480).step_by(8) {
            for x in (0..640).step_by(8) {
                if win.scenes[0]
                    .as_mut()
                    .is_some_and(|s| s.click_button_at(x as f32, y as f32) == Some(BUTTON_CLOSE))
                {
                    hit = Some((x as f32, y as f32));
                    break 'scan;
                }
            }
        }
        let (hx, hy) = hit.expect("合成 rat 的按钮 170 必须能被 RatButtonManager 命中");
        assert!(win.click(hx, hy), "点中按钮 170 必须开始退场（0x48AB/170）");
        assert_eq!(win.phase(), Phase::Leaving);
    }

    /// ⑦ 按钮 170 在**入场没完**时点中也会退场（`0x414170` 的 0x48AB 分支
    /// 没有 `test al,1` 门槛 —— 与 Esc 的关键区别）。
    #[test]
    fn clicking_close_during_entry_still_leaves() {
        use rt_rat_scene::TextureTable;
        let bg = crate::modes::minimal::synthetic_rat_with_buttons(
            &["psbase.tbm", "psbtn00.t32"],
            &[(1, BUTTON_CLOSE, 0)],
            23,
        );
        let mut table = TextureTable::new();
        table.insert("psbase.tbm", 640, 480);
        table.insert("psbtn00.t32", 100, 40);
        let mut win = ParamWindow::new(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [bg.clone(), bg],
        );
        win.scenes[0] = Some(rat_layer::scene_with_table_without_gpu(
            win.rats[0].clone(),
            table,
            "base.rat",
        ));
        assert_eq!(win.phase(), Phase::Entering);
        // 合成 rat 的按钮在 obj1：扫描到一个命中点
        let mut hit = None;
        'scan: for y in (0..480).step_by(8) {
            for x in (0..640).step_by(8) {
                if win.scenes[0]
                    .as_mut()
                    .is_some_and(|s| s.click_button_at(x as f32, y as f32) == Some(BUTTON_CLOSE))
                {
                    hit = Some((x as f32, y as f32));
                    break 'scan;
                }
            }
        }
        let (hx, hy) = hit.expect("必须能命中按钮 170");
        assert!(win.click(hx, hy), "入场期间点中按钮 170 也要退场");
        assert_eq!(win.phase(), Phase::Leaving, "0x48AB 分支不看 flags & 1");
    }

    /// ⑧ `bar_count` 的公式（`0x413Fxx`）：`(11*record16 - 1)/max(1,record20)`，
    /// 截断到 0..=10。
    #[test]
    fn bar_count_matches_the_original_formula() {
        assert_eq!(ParamTable::bar_count(0, 0), 0, "record16=0 ⇒ (-1)/1 截断成 0");
        assert_eq!(ParamTable::bar_count(1, 0), 10, "11*1-1=10 ⇒ 10");
        assert_eq!(ParamTable::bar_count(20, 2), 10, "109/2=54 ⇒ 截到 10");
        assert_eq!(ParamTable::bar_count(1, 3), 3, "(11-1)/3=3");
        assert_eq!(ParamTable::bar_count(5, 0), 10, "54 ⇒ 截到 10");
        assert_eq!(ParamTable::bar_count(0, 1), 0);
    }

    /// ⑨ 格式串：`%d` 按 `wsprintfA` 的语义填；`%%` 输出 `%`。
    #[test]
    fn template_rendering_follows_wsprintf_d() {
        assert_eq!(
            render_template("Psf%02d_%02d.rat", &[2, 0]).as_deref(),
            Some("Psf02_00.rat"),
            "`%02d` = 两位补 0（FACE 模板实测就是这个形状）"
        );
        assert_eq!(
            render_template("Psf%02d_%02d.rat", &[12, 3]).as_deref(),
            Some("Psf12_03.rat")
        );
        assert_eq!(render_template("a%3d", &[7]).as_deref(), Some("a  7"));
        assert_eq!(
            render_template("x%d_y%d.z", &[12, 3]).as_deref(),
            Some("x12_y3.z")
        );
        assert_eq!(render_template("100%%", &[]).as_deref(), Some("100%"));
        assert_eq!(render_template("a%d", &[]), None, "缺参数必须返回 None");
    }

    /// ⑩ 真表（有容器时）：`param.tbl [PARAM]` 的两条 `.rat` 与两条模板必须
    /// 从 `ga_base.tbl [TEX32] PARAM` 这条链上解析出来，而且和 `modes::param`
    /// 的 CLI 解析结果一致（`BASE`/`BASE2` 两条都是 `.rat`）。
    #[test]
    fn resolve_param_table_reads_real_container() {
        let Ok(assets) = Assets::open_default() else {
            return; // 没有真容器（CI）：整条跳过，与其它 real_* 同约定
        };
        let t = resolve_param_table(&assets).expect("param.tbl 必须能解析出来");
        assert!(t.base.ends_with(".rat"), "BASE 应是 .rat：{}", t.base);
        assert!(t.base2.ends_with(".rat"), "BASE2 应是 .rat：{}", t.base2);
        assert_ne!(t.base, t.base2, "BASE / BASE2 必须是两条不同的 .rat");
        assert_eq!(t.params, vec![2, 3, 4, 5, 6], "PARAM#0..4 实测是 2..6");
        assert!(t.face_template.contains("%02d"), "FACE 是两个 %02d 的模板");
        // BAR 模板是 param.tbl 里的 14 字节（70 73 70 6d 62 25 64 5f 25 64 2e 74 33 32）
        // —— 用字节钉住，避免任何文档占位符改写。
        assert_eq!(
            t.bar_template.as_bytes(),
            &[
                0x70, 0x73, 0x70, 0x6d, 0x62, 0x25, 0x64, 0x5f, 0x25, 0x64, 0x2e, 0x74, 0x33,
                0x32
            ],
            "BAR 模板必须是 param.tbl 的原始 14 字节"
        );
        // FACE / BAR 的第一参都来自 PARAM#i（2..6）。
        let face0 = t.face_name(0, 0).expect("FACE 名");
        assert!(face0.starts_with("Psf02_"), "FACE 第一参是 PARAM#0=2：{face0}");
        let bar0 = t.bar_name(0, 0).expect("BAR 名");
        // 第一参是 PARAM#0=2，第二参是 0：前缀 70 73 70 6d 62 + "2_0" + 2e 74 33 32
        let mut want0 = vec![0x70, 0x73, 0x70, 0x6d, 0x62, b'2', b'_', b'0'];
        want0.extend_from_slice(&[0x2e, 0x74, 0x33, 0x32]);
        assert_eq!(bar0.as_bytes(), want0.as_slice());
        let bar49 = t.bar_name(4, 9).expect("BAR 名");
        let mut want49 = vec![0x70, 0x73, 0x70, 0x6d, 0x62, b'6', b'_', b'9'];
        want49.extend_from_slice(&[0x2e, 0x74, 0x33, 0x32]);
        assert_eq!(bar49.as_bytes(), want49.as_slice());
    }
}
