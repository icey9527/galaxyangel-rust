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
//! # 画什么（docs/145：FACE + BAR 已接线）
//!
//! * **BASE**：`psscr00.rat`（底图 + 5 个空面板 + 按钮 170），`SetEffect(1)` 入场。
//! * **BASE2**：`psscr01.rat`（`pseff01.prm` 黑幕），`SetEffect(1)` 入场。
//! * **FACE**：每角色一张 `param.tbl [PARAM] FACE` 模板渲染的 `.rat`
//!   （`Psf%02d_%02d.rat`，第二参 = `record+0x00`（`w027` 最近评价）+ 2，不是每档都画）；
//!   `OpenGObj(...,1)` ⇒ `RatScene::new` 自带的 `SetEffect(1)`，随窗推进到 `fade_in`
//!   （=23）静止；`0x48AB/170` 退场时 `sub_414170` 对每个 FACE 调 `SetEffect(2,0)` ⇒
//!   和 BASE 一起淡出（`start_fade_out`）。
//! * **BAR**：每角色 `n = clamp((11*record+16 − 1) / max(1, record+20), 0, 10)` 颗
//!   `pspmb%d_%d.t32`（7×6，坐标取 T32 头 `posX/posY`）；`OpenGObj(...,0)` 初始隐藏，
//!   等 BASE 入场完成（`flags |= 1`）才 `sub_414090(this,1)`：第 `k` 颗
//!   `SetEffect(1, 50*(k+1))`（每角色重新从 50 起）。**`50*(k+1)` 是淡入时长、不是延时**
//!   （`CGMan::SetEffect` 对 `CGTexObj` 走 `0x1000000` 模式，把 `k1` 当时长传给
//!   `CGTexObj::SetEffect` `0x6208E2C0`；每帧 `sub_6208E910` 用 `min(dt,17)` 线性推进
//!   起始 α=0 → 对象自身 α；见 `docs/145` §2）。退场时 `sub_414090(this,0)` 给每颗
//!   `SetEffect(2, 50)`（固定 50 ms 淡出）。
//! * **输入**：左键点中 `psscr00.rat` 的按钮 170（`RatButtonManager` 命中）→ 淡出；
//!   入场完成（`flags |= 1`）后 Esc → 淡出；入场未完成时 Esc 无效；Ctrl 只在入场段前加速。
//! * **不接**独立 `SceneKind::Param` 的 router（同 `modes/param.rs`，本轮不动）。
//!
//! # 资源名从哪来
//!
//! 全部来自 `ga_base.tbl [TEX32] PARAM` → `param.tbl [PARAM]` 的 `PATH+BASE/BASE2`
//! （与 `modes/param.rs` 的 `resolve_param_layers` 同一张表、同一条链）。
//! **本文件的生产代码里没有 `.rat` / `.t32` 文件名字面量** —— 有测试钉着。

use rt_gfx::{Renderer, SpriteDraw, TextureId};
use rt_rat_scene::FocusChange;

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
    pub(crate) fn face_name(&self, i: usize, record0: i32) -> Option<String> {
        let value = *self.params.get(i)?;
        render_template(&self.face_template, &[i64::from(value), i64::from(record0) + 2])
    }

    /// 原版 BAR 文件名：`wsprintfA(buf, BAR, PARAM#i, k)`。
    ///
    /// `k` 是 `0..bar_count(record16, record20)`。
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

// ---------------------------------------------------------------------------
// 角色记录 → FACE / BAR 计划（纯数据，不碰 GPU）
// ---------------------------------------------------------------------------

/// 一条 48 字节角色记录里参数窗读的三个字段（`+0x00` / `+0x10` / `+0x14`，小端 i32）。
///
/// 对应 `SaveMirror::trailer_records[g]`（`w027` / `w032` / `w031`，见 `docs/144` §2.1）：
///
/// | 偏移 | 变量 | 含义 | 落点 |
/// |---:|---|---|---|
/// | `+0x00` | `w027` | 最近评价 `-2..=+2`（LEVEL 五档） | FACE 第二参 = 值 + 2 |
/// | `+0x10` | `w032` | 信赖累计值 | BAR 分子 `11*trust - 1` |
/// | `+0x14` | `w031` | 量表上限（60 / 80） | BAR 分母 `max(1, trust_max)` |
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct RecordFields {
    /// `record+0x00` = `w027`：最近评价 `-2..=+2`。
    pub recent: i32,
    /// `record+0x10` = `w032`：信赖累计值。
    pub trust: i32,
    /// `record+0x14` = `w031`：量表上限 60 / 80。
    pub trust_max: i32,
}

impl RecordFields {
    /// 从一条 48 字节记录解出三个字段（只读 `+0` / `+0x10` / `+0x14`）。
    pub(crate) fn from_record(rec: &[u8; 48]) -> Self {
        let get = |o: usize| i32::from_le_bytes([rec[o], rec[o + 1], rec[o + 2], rec[o + 3]]);
        Self {
            recent: get(0),
            trust: get(16),
            trust_max: get(20),
        }
    }
}

/// FACE 计划：第 `char_index` 个角色的一张表情 `.rat`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FacePlan {
    /// 由 `param.tbl [PARAM] FACE` 模板渲染出的容器条目名。
    pub name: String,
    /// 角色下标（`0..5`，= 记录组号 = `PARAM#i` 的序号）。
    pub char_index: usize,
    /// `record+0x00` 的原始值（-2..=+2）。
    pub recent: i32,
}

/// BAR 计划：第 `char_index` 个角色的第 `k` 颗柱状块 `t32`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BarPlan {
    /// 由 `param.tbl [PARAM] BAR` 模板渲染出的容器条目名。
    pub name: String,
    /// 角色下标（`0..5`）。
    pub char_index: usize,
    /// 这一角色里的第几颗（`0..n`）。
    pub k: u32,
    /// `sub_414090(this, 1)` 给第 `k` 颗的 `SetEffect(1, v6)` 里的 `v6 = 50*(k+1)`
    /// （每个角色重新从 50 起）。`CGTexObj::SetEffect` 把它当**淡入时长**（不是延时）。
    pub fade_in_ms: u32,
}

/// `build_plan` 的产物：Init 要打开的全部 FACE / BAR（顺序 = 原版 `OpenGObj` 加入顺序）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct ParamPlan {
    /// 每角色至多一张（按角色顺序）。
    pub faces: Vec<FacePlan>,
    /// 按角色顺序、角色内按 `k` 升序。
    pub bars: Vec<BarPlan>,
}

/// 纯函数：把 48 字节记录快照变成参数窗的 FACE / BAR 计划（原版 Init `0x413680` 的角色循环）。
///
/// 原版循环上界是记录条数（`(*(v26+736)-*(v26+732))/48`）；每条记录先
/// `wsprintfA(FACE, GetIntFromIdx(param,i), record+0+2)` 再 `OpenGObj`，失败
/// （`PARAM#5` 不存在）就 `break` 出循环但整窗仍成功 —— 结果就是 5 个角色。
/// 这里用 `face_name(i, recent)` 返回 `None` 表达同一件事：`i >= params.len()` 即停。
///
/// 每个角色 `n = ParamTable::bar_count(trust, trust_max)`，逐颗 `bar_name(i, k)`。
/// `records` 是 `SaveMirror::trailer_records`（6 条），只消费前 5 条。
pub(crate) fn build_plan(table: &ParamTable, records: &[[u8; 48]]) -> ParamPlan {
    let mut plan = ParamPlan::default();
    for (i, rec) in records.iter().enumerate() {
        let fields = RecordFields::from_record(rec);
        let Some(face_name) = table.face_name(i, fields.recent) else {
            // 原版 `OpenGObj(FACE)` 失败 → `goto LABEL_84`（整个 Init 仍算成功）。
            break;
        };
        plan.faces.push(FacePlan {
            name: face_name,
            char_index: i,
            recent: fields.recent,
        });
        let n = ParamTable::bar_count(fields.trust, fields.trust_max);
        for k in 0..n {
            let Some(name) = table.bar_name(i, k) else {
                break;
            };
            plan.bars.push(BarPlan {
                name,
                char_index: i,
                k,
                // `sub_414090`：每角色 `v6 = 50`，每颗 `SetEffect(1, v6)` 后 `v6 += 50`。
                fade_in_ms: 50 * (k + 1),
            });
        }
    }
    plan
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

// ---------------------------------------------------------------------------
// BAR：裸 CGTexObj 的 SetEffect(1)/(2) 子集（线性淡入 / 淡出）
// ---------------------------------------------------------------------------

/// 原版 `CGTexObj` 的「对象自身 α」（`HIBYTE(obj+0x78)`，`CGMan::SetEffect` 的
/// effect 1/2 用它当终点 / 起点）。T32 头没有独立的 diffuse 字段（`docs/03` §3.2），
/// 柱块是 alpha 贴图原样不透明绘制 ⇒ 255。
const BAR_FULL_ALPHA: u8 = 255;

/// 原版 `sub_6208E910`（`0x6208E910`）每帧推进 effect 的步长上限：
/// `v4 = a2; if (a2 >= 17) v4 = 17;`（正常 60fps 的 16ms 不受影响）。
const BAR_MAX_STEP_MS: u32 = 17;

/// 退场时 `sub_414090(this, 0)` 给每颗 BAR 的 `SetEffect(2, 50)` 的固定时长（ms）。
const BAR_FADE_OUT_MS: u32 = 50;

/// BAR 当前的 effect（只实现 `CGTexObj` 在参数窗里实际用到的 1 / 2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarEffect {
    /// 没有 effect（初始 `OpenGObj(...,0)` → `Show(0)` → `SetEffect(0)`；或已走到终点）。
    None,
    /// `SetEffect(1, v6)`：α 从 0 → 自身 α 的**线性淡入**，时长 `max(1, v6)` ms
    /// （`v6 = 50*(k+1)` 不是延时，见 `docs/145` §2）。
    FadeIn,
    /// `SetEffect(2, 50)`：α 从自身 α → 0 的**线性淡出**，固定 50 ms。
    FadeOut,
}

/// 参数窗里的一颗 BAR（`pspmb%d_%d.t32`，7×6）：GPU 贴图 + `CGTexObj` 的 effect 状态。
///
/// 状态机照 `CGTexObj::SetEffect`（`0x6208E2C0`）与 `sub_6208E910` 的 effect 1/2 子集：
/// * `OpenGObj(...,0)` → 隐藏（`obj+8 & 1`），自身 α 未动；
/// * `SetEffect(1, v6)` → 起始 α 0、目标 α 自身 α、`elapsed=0`、`duration=max(1,v6)`、清隐藏位；
/// * `SetEffect(2, 50)` → 起始 α 自身 α、目标 α 0、`elapsed=0`、`duration=50`、清隐藏位；
/// * 每帧 `elapsed += min(dt, 17)`（钳到 `duration`），α 线性插值；到终点 effect 结束，
///   `FadeOut` 到终点即回隐藏位（`Show(0)`）。
pub(crate) struct BarTile {
    /// 容器条目名（诊断/测试）。
    #[allow(dead_code, reason = "BAR 诊断字段：测试/排障读，运行时只用来建句柄")]
    name: String,
    /// 角色下标（`0..5`）。
    #[allow(dead_code, reason = "BAR 诊断字段：测试读")]
    char_index: usize,
    /// 这一角色里的第几颗。
    #[allow(dead_code, reason = "BAR 诊断字段：测试读")]
    k: u32,
    /// T32 头 `+0x0C / +0x10` 的 `(posX, posY)` —— 位置直接取 T32 头，不另硬编。
    pos: (i32, i32),
    /// T32 头 `+0x14 / +0x18` 的 `(W, H)`（实测 7×6）。
    #[allow(dead_code, reason = "BAR 诊断字段：测试读（绘制尺寸由贴图自身给出）")]
    size: (u32, u32),
    /// GPU 句柄（`drain_textures` 取走；`None` = 已交出）。
    texture: Option<TextureId>,
    /// 是否被隐藏（原版 `obj+8 & 1`）：初始 `Show(0)` ⇒ 隐藏；`FadeOut` 到 α=0 也回隐藏。
    hidden: bool,
    /// 当前 effect。
    effect: BarEffect,
    /// 起始 α（原版 `obj+0x44`）。
    start_alpha: u8,
    /// 目标 α（原版 `obj+0x45`）。
    end_alpha: u8,
    /// 当前 α（原版 `obj+0x4C` 的高字节；写进 `SpriteDraw::alpha`）。
    alpha: u8,
    /// 已用时间（原版 `obj+0x3C`；每帧最多 +17 ms）。
    elapsed_ms: u32,
    /// 时长（原版 `obj+0x40`，`max(1, k1)`）。
    duration_ms: u32,
    /// 入场的 `SetEffect(1, v6)` 的 `v6 = 50*(k+1)` ms（每角色重置）。
    fade_in_ms: u32,
}

impl BarTile {
    /// 刚 `OpenGObj(...,0)` 的样子：隐藏、无 effect、α = 自身 α。
    fn new(plan: &BarPlan, pos: (i32, i32), size: (u32, u32), texture: TextureId) -> Self {
        Self {
            name: plan.name.clone(),
            char_index: plan.char_index,
            k: plan.k,
            pos,
            size,
            texture: Some(texture),
            hidden: true,
            effect: BarEffect::None,
            start_alpha: BAR_FULL_ALPHA,
            end_alpha: BAR_FULL_ALPHA,
            alpha: BAR_FULL_ALPHA,
            elapsed_ms: 0,
            duration_ms: 1,
            fade_in_ms: plan.fade_in_ms,
        }
    }

    /// `CGMan::SetEffect(cman, bar, 1, v6)`: `sub_414090(this, 1)` 在 Armed 那一刻调。
    fn start_fade_in(&mut self) {
        self.effect = BarEffect::FadeIn;
        self.hidden = false;
        self.start_alpha = 0;
        self.end_alpha = BAR_FULL_ALPHA;
        self.alpha = 0;
        self.elapsed_ms = 0;
        self.duration_ms = self.fade_in_ms.max(1);
    }

    /// `CGMan::SetEffect(cman, bar, 2, 50)`: 退场时 `sub_414090(this, 0)` 对**每颗**都调
    /// （即使还在入场段 / 从未显示 —— 原版 `SetEffect(2)` 也会清隐藏位）。
    fn start_fade_out(&mut self) {
        self.effect = BarEffect::FadeOut;
        self.hidden = false;
        self.start_alpha = BAR_FULL_ALPHA;
        self.end_alpha = 0;
        self.alpha = BAR_FULL_ALPHA;
        self.elapsed_ms = 0;
        self.duration_ms = BAR_FADE_OUT_MS.max(1);
    }

    /// 一帧：`sub_6208E910` 的 `0x1000000` 分支（线性 α 插值）。
    fn advance(&mut self, delta_ms: u32) {
        if self.hidden || self.effect == BarEffect::None {
            return;
        }
        let step = delta_ms.min(BAR_MAX_STEP_MS);
        self.elapsed_ms = self.elapsed_ms.saturating_add(step).min(self.duration_ms);
        // 原版是整数线性插值：`start + elapsed * (end - start) / duration`（C 向零截断）。
        let span = i64::from(self.end_alpha) - i64::from(self.start_alpha);
        let a = i64::from(self.start_alpha)
            + i64::from(self.elapsed_ms) * span / i64::from(self.duration_ms);
        self.alpha = a.clamp(0, 255) as u8;
        if self.elapsed_ms >= self.duration_ms {
            self.alpha = self.end_alpha;
            self.effect = BarEffect::None;
            // 终点 α == 0 ⇒ 原版 `CGTexObj` 置隐藏位（`Show(0)`）；淡入终点 = 自身 α 保持可见。
            if self.end_alpha == 0 {
                self.hidden = true;
            }
        }
    }

    /// 这一帧的这个柱块（隐藏 / 没贴图 ⇒ 不产出）。
    fn sprite(&self) -> Option<SpriteDraw> {
        if self.hidden {
            return None;
        }
        let texture = self.texture?;
        Some(
            SpriteDraw::new(texture, self.pos.0 as f32, self.pos.1 as f32)
                .with_alpha(self.alpha),
        )
    }
}

/// 读 T32 头 + 解码 + 上传：把一条 [`BarPlan`] 变成一颗 [`BarTile`]。
fn load_bar(assets: &Assets, renderer: &mut Renderer, plan: &BarPlan) -> Result<BarTile, String> {
    // docs/154：50 颗 pspmb 小图走进程级解码 LRU（重开参数窗不再重解）；错误文案不变。
    let image = crate::tex_cache::with_cache(|cache| decode_bar_in(cache, assets, plan))?;
    // docs/163：静态小贴图（默认解码选项）走常驻 GPU 缓存；每颗 BarTile 记自己这 1 份引用，
    // 由 `ParamWindow::drain_textures` 的 `bar.texture.take()` 恰好释放一次。
    let key = crate::tex_cache::gpu_cache_key(&plan.name, fmt_image::DecodeOptions::default());
    let id = renderer.upload_cached(&key, &image.surface);
    Ok(BarTile::new(
        plan,
        image.origin,
        (image.width, image.height),
        id,
    ))
}

/// [`load_bar`] 的纯解码一半（不碰 GPU；测试可注入独立缓存数 miss/hit）。
fn decode_bar_in(
    cache: &mut crate::tex_cache::DecodedTextureCache,
    assets: &Assets,
    plan: &BarPlan,
) -> Result<std::sync::Arc<crate::tex_cache::CachedImage>, String> {
    let image = crate::tex_cache::decode_image_into_detailed(
        cache,
        assets,
        &plan.name,
        fmt_image::DecodeOptions::default(),
    )
    .map_err(|e| match e {
        crate::tex_cache::DecodeFailure::Read(cause) => {
            format!("读不到 {}：{cause}", plan.name)
        }
        crate::tex_cache::DecodeFailure::Header(cause) => {
            format!("{} 头解析失败：{cause}", plan.name)
        }
        crate::tex_cache::DecodeFailure::Pixels(cause) => {
            format!("{} 像素解码失败：{cause}", plan.name)
        }
    })?;
    if (image.width, image.height) != (image.surface.width, image.surface.height) {
        return Err(format!(
            "{} 头的尺寸 {}×{} 与解码像素 {}×{} 不一致",
            plan.name, image.width, image.height, image.surface.width, image.surface.height
        ));
    }
    Ok(image)
}

/// 一个在屏的参数窗覆盖层。
pub(crate) struct ParamWindow {
    /// `BASE` / `BASE2` 的容器条目名（顺序固定：先 BASE 后 BASE2）。
    entries: [String; 2],
    /// 两层的 `.rat` 描述表（时长在没 GPU 的帧里也要算得出来）。
    rats: [fmt_rat::Rat; 2],
    /// 已装上的两层。`None` = 还没到绘制帧 / 装入失败。
    scenes: [Option<RatScene>; 2],
    /// FACE / BAR 的纯计划（`start_param_win` 用记录快照 `build_plan` 得到；可为空）。
    plan: ParamPlan,
    /// 已装上的 FACE，与 `plan.faces` 同下标（`None` = 这张装不上，跳过）。
    faces: Vec<Option<RatScene>>,
    /// 已装上的 BAR（装不上的块记录日志后跳过）。
    bars: Vec<BarTile>,
    /// FACE / BAR 是否已经尝试装载（只做一次）。
    details_loaded: bool,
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
            plan: ParamPlan::default(),
            faces: Vec::new(),
            bars: Vec::new(),
            details_loaded: false,
            phase: Phase::Entering,
            frames_without_scene: 0,
        }
    }

    /// 挂上角色记录算出的 FACE / BAR 计划（`start_param_win` 用）。
    pub(crate) fn with_plan(mut self, plan: ParamPlan) -> Self {
        self.plan = plan;
        self
    }

    /// 计划里的 FACE 数（诊断/日志/测试）。
    pub(crate) fn face_count(&self) -> usize {
        self.plan.faces.len()
    }

    /// 计划里的 BAR 数（诊断/日志/测试）。
    pub(crate) fn bar_count_planned(&self) -> usize {
        self.plan.bars.len()
    }

    /// 计划本身（测试用）。
    #[cfg(test)]
    pub(crate) fn plan(&self) -> &ParamPlan {
        &self.plan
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
        // FACE 随窗一起 `SetEffect(1)`（`OpenGObj(...,1)`）：推进到 `fade_in` 静止。
        for face in self.faces.iter_mut().flatten() {
            face.advance(delta);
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
                    // `sub_414090(this, 1)`：**每角色** `v6=50`，第 k 颗 `SetEffect(1, v6)`，
                    // 然后 `v6 += 50`（下一个角色重新从 50 起 —— `fade_in_ms` 已按此算好）。
                    // 这一帧只「签发」，BAR 从下一帧开始推进（原版是消息驱动的同帧边界）。
                    for bar in self.bars.iter_mut() {
                        bar.start_fade_in();
                    }
                }
            }
            Phase::Armed => {
                for bar in self.bars.iter_mut() {
                    bar.advance(delta);
                }
            }
            Phase::Leaving => {
                for bar in self.bars.iter_mut() {
                    bar.advance(delta);
                }
                // `Show(0)`（`0x62094BD4`）后 `0x4845` 再来一次，这次 `IsShow` 为假
                // ⇒ `req+8 = 5` ⇒ 节点出栈。以 BASE 的隐藏为准（原版就是这个 GObj）。
                if self.scenes[0].as_ref().is_none_or(RatScene::is_hidden) {
                    self.phase = Phase::Finished;
                }
            }
            Phase::Finished => {}
        }
    }

    /// `SetEffect(2)`：BASE / BASE2 / FACE 一起进淡出段，BAR 各自 `SetEffect(2, 50)`
    /// （`0x414170` 的 0x48AB/170 分支：`sub_414090(this,0)` + 对 `[this+16]` 每张 FACE
    /// `SetEffect(2,0)` + 对 BASE/BASE2 `SetEffect(2,0)`）。
    fn begin_leave(&mut self) {
        if matches!(self.phase, Phase::Leaving | Phase::Finished) {
            return;
        }
        for scene in self.scenes.iter_mut().flatten() {
            scene.start_fade_out();
        }
        // `sub_414170` 的 FACE 循环：`*(record+0)` 即 `OpenGObj(FACE, 1)` 的句柄 → `SetEffect(2,0)`。
        for face in self.faces.iter_mut().flatten() {
            face.start_fade_out();
        }
        // `sub_414090(this, 0)`：每颗 `SetEffect(2, 50)`（固定 50 ms，v6 不再累加）。
        for bar in self.bars.iter_mut() {
            bar.start_fade_out();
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
    /// ★ docs/168 更正：**只在 `Armed` 后有效**（入场/淡出期点不到）。
    /// `sub_414170` 的 `0x48AB/170` 分支自身确实没有 `flags & 1` 门槛，但
    /// `.rat` 的按钮管理器在 `SetEffect(1)` 里被 `sub_62092F60(btnmgr, 0)` 停用
    /// （`0x62094848`：KillFocus + 清激活位），要等 `Update` 把 tick 追平 `fade_in`
    /// 才 `0x62094D16 push 1; call 0x62092F60(btnmgr, 1)` 解禁（docs/133 §2）。
    /// 入场期按钮根本不产生焦点/提交 ⇒ 不会发 `0x48AB`；`SetEffect(2)` 又立刻停用。
    /// 旧测试 `clicking_close_during_entry_still_leaves` 是按「无门槛」字面推的，已按此更正。
    pub(crate) fn click(&mut self, x: f32, y: f32) -> bool {
        if self.phase != Phase::Armed {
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

    /// 鼠标悬停（原版 `CGMan::OnMouseMove` → `CGRatBtnMgr::OnMouseMove 0x62093E10`）。
    ///
    /// 命中可聚焦按钮 → `SetFocus`：`bit1 (Focus)` 置位、切到变体贴图
    /// `"%sf%s"`（`psscr00.rat` 的按钮 170 `psbtn00.t32` → 容器里真有
    /// `psbtn00f.t32`，粉红高亮「关闭」），并在 `flags & 0x1000` 时发悬停音
    /// （`0x484A(0,0)`，调用方按 [`Self::button_notify_flags`] 判）。
    /// 移到空白/别的按钮 → `KillFocus` 回常态。
    ///
    /// 只在 `Armed` 生效：入场 `SetEffect(1)` / 退场 `SetEffect(2)` 都把管理器停用
    /// （`sub_62092F60(btnmgr, 0)`；docs/133 §2），与原版「解禁时不重测静止指针」一致。
    /// 命中几何与 [`Self::click`] / [`Self::sprites`] 是同一份 `RatScene` 帧计划。
    pub(crate) fn pointer_move(&mut self, x: f32, y: f32) -> FocusChange {
        if self.phase != Phase::Armed {
            return FocusChange::None;
        }
        let Some(base) = self.scenes[0].as_mut() else {
            return FocusChange::None;
        };
        base.hover_button_at(x, y)
    }

    /// `InputEvent::PointerLeave`：指针离开窗口 → `KillFocus`（清焦点、`%sf` 回常态）。
    pub(crate) fn pointer_leave(&mut self) {
        if let Some(base) = self.scenes[0].as_mut() {
            base.clear_button_focus();
        }
    }

    /// 当前持有焦点的按钮 id（诊断/测试）。
    #[cfg(test)]
    pub(crate) fn focused_button(&self) -> Option<i32> {
        self.scenes[0].as_ref().and_then(RatScene::focused_button)
    }

    /// 按钮的 `notify_flags`（`obj.state & 0x7000`）：`0x1000` 悬停音、`0x2000` 点击音。
    pub(crate) fn button_notify_flags(&self, button_id: i32) -> u32 {
        self.scenes[0]
            .as_ref()
            .and_then(|s| s.button_manager().button(button_id))
            .map(|e| e.notify_flags)
            .unwrap_or(0)
    }

    /// 把两层 `.rat` 的贴图传上 GPU 并建出 [`RatScene`]，随后装 FACE / BAR（第一帧绘制时调一次）。
    ///
    /// BASE 装不上就放弃整个窗（不冻脚本）；BASE2 装不上只是少一层黑幕。
    /// FACE 某张装不上只跳过这张脸；BAR 某颗装不上只跳过这颗（都记日志，不冻 ADV）。
    pub(crate) fn ensure_loaded(&mut self, assets: Option<&Assets>, renderer: &mut Renderer) {
        if self.phase == Phase::Finished {
            return;
        }
        if self.scenes[0].is_some() && self.scenes[1].is_some() && self.details_loaded {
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
        if self.scenes[0].is_some() && !self.details_loaded {
            self.details_loaded = true;
            self.load_details(assets, renderer);
        }
    }

    /// 装 FACE（`OpenGObj(...,1)` = `RatScene::new` 的 `SetEffect(1)`）与 BAR
    /// （`OpenGObj(...,0)` = 初始隐藏，等 Armed 才淡入）。
    fn load_details(&mut self, assets: &Assets, renderer: &mut Renderer) {
        for plan in &self.plan.faces {
            let loaded = assets
                .read_path(&plan.name)
                .map_err(|e| format!("读不到：{e}"))
                .and_then(|raw| fmt_rat::Rat::parse(&raw).map_err(|e| format!("解析失败：{e}")))
                .and_then(|rat| rat_layer::scene_from_rat(rat, assets, renderer, &plan.name));
            match loaded {
                Ok(scene) => self.faces.push(Some(scene)),
                Err(why) => {
                    eprintln!("[参数窗] FACE {} 装不上（{why}），跳过这张脸", plan.name);
                    self.faces.push(None);
                }
            }
        }
        for plan in &self.plan.bars {
            match load_bar(assets, renderer, plan) {
                Ok(bar) => self.bars.push(bar),
                Err(why) => eprintln!("[参数窗] BAR {} 装不上（{why}），跳过这颗", plan.name),
            }
        }
    }

    /// 这一帧要画的精灵：原版同一个 `CGMan` 的红黑树按 priority 升序 ——
    /// BASE（`psscr00.rat` 49426）→ BASE2（`psscr01.rat` 的 `pseff01.prm` 49745）→
    /// FACE / BAR（`SetPriority(0x20000)` = 131072；同优先级按 `OpenGObj` 加入顺序：
    /// Init 先 5 张 FACE 再逐角色 BAR）。调用方负责把它们 push 在 ADV 层之上、指针之下。
    ///
    /// ★ BASE 内部（同一个 CGRatObj 的子 CGMan）按子对象自己的资源头 priority 升序：
    /// `psbase(0xC000) → pseff04(0xC001) → pseff03/05(0xC002) → pseff06(0xC004) →
    /// pseff02(0xC008) → pseff00(0xC010) → psfbase2..6(0xC100) → psbtn00(0xC111)`
    /// （`docs/149` 的实测；`docs/152` 把排序做进了共享层 `plan_frame_dual_with_prm` +
    /// `RatScene::sprites()`，本窗不再有局部重排 —— `docs/149` 时的本地 workaround 已删）。
    /// `scene.sprites()` 直接就是头 priority 序。
    /// FACE / BAR 在 BASE 之后 —— 与 Init 的 `SetPriority(0x20000)` 一致（名条/条框能露出
    /// 是因为 FACE 贴图顶边是透明缺口，不是靠改层序）。
    pub(crate) fn sprites(&self) -> Vec<SpriteDraw> {
        let mut out = Vec::new();
        for scene in &self.scenes {
            let Some(scene) = scene.as_ref() else {
                continue;
            };
            out.extend(scene.sprites());
        }
        for face in self.faces.iter().flatten() {
            out.extend(face.sprites());
        }
        for bar in &self.bars {
            if let Some(sprite) = bar.sprite() {
                out.push(sprite);
            }
        }
        out
    }

    /// 交出持有的全部 GPU 贴图（出栈 / 关窗时调）。
    pub(crate) fn drain_textures(&mut self) -> Vec<TextureId> {
        let mut out = Vec::new();
        for scene in self.scenes.iter_mut().flatten() {
            out.extend(scene.drain_textures());
        }
        for face in self.faces.iter_mut().flatten() {
            out.extend(face.drain_textures());
        }
        for bar in self.bars.iter_mut() {
            if let Some(id) = bar.texture.take() {
                out.push(id);
            }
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

    /// 测试用（docs/168）：给已经装好 `rats` 的参数窗挂上**真 BASE** 的无 GPU `RatScene`
    /// —— 几何 / priority / 按钮变体全来自真容器，只是贴图句柄是假 `TextureId`（不上传）。
    ///
    /// 与生产 `ensure_loaded → scene_from_rat` 同一条数据链；供
    /// `mod param_win_overlay_tests` 的 e2e 把窗推进到 Armed、悬停、点击。
    #[cfg(test)]
    pub(crate) fn attach_gpu_free_base_for_test(&mut self, assets: &Assets) {
        let rat = self.rats[0].clone();
        let names = rt_rat_scene::collect_textures(&rat);
        let mut table = rt_rat_scene::TextureTable::with_capacity(names.len());
        for name in &names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "prm" || ext == "tan" {
                table.insert(name, 0, 0);
                continue;
            }
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 必须能从容器读出：{e}"));
            let h = fmt_image::Header::parse(&bytes)
                .unwrap_or_else(|e| panic!("{name} 的贴图头必须能解析：{e}"));
            table.insert_with_priority(name, h.width, h.height, h.priority);
        }
        let (prm, _) = crate::modes::collect_prms(assets, &names);
        let mut scene =
            rat_layer::scene_like_gpu_without_upload(rat, table, prm, &self.entries[0]);
        scene.attach_real_button_variants_for_test(assets);
        self.scenes[0] = Some(scene);
    }

    /// 测试用：挂上 FACE / BAR 计划 + 无 GPU 的 FACE 场景 + BAR 块（不碰 GPU）。
    ///
    /// `faces` / `bars` 的长度必须与 `plan` 一致（装不上的脸用 `None`）。
    #[cfg(test)]
    pub(crate) fn for_test_with_plan(
        entries: [String; 2],
        rats: [fmt_rat::Rat; 2],
        plan: ParamPlan,
        faces: Vec<Option<RatScene>>,
        bars: Vec<BarTile>,
    ) -> Self {
        let mut win = Self::for_test(entries, rats).with_plan(plan);
        win.faces = faces;
        win.bars = bars;
        win.details_loaded = true;
        win
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rt_rat_scene::TextureTable;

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

    /// ⑦ ★ docs/168 更正：**入场没完时点到按钮 170 不会退场**，入场完成（Armed）后才会。
    ///
    /// 旧测试只看了 `0x414170` 的 `0x48AB/170` 分支没有 `test al,1`，就断言入场期也能点；
    /// 但 `0x48AB` 是 `CGRatBtnMgr` 提交的，而 `SetEffect(1)` 里 `sub_62092F60(btnmgr, 0)`
    /// 把管理器停用了（KillFocus + 清激活位），等 `Update` 把 tick 追平 `fade_in` 才
    /// `0x62094D16 push 1; call 0x62092F60(btnmgr,1)` 解禁（docs/133 §2、docs/117）。
    /// 所以真实路径下入场期既不会 SetFocus（`%sf`）也不会发 0x48AB。
    /// 变异点：去掉 `ParamWindow::click` 的 `phase != Armed` 闸门 ⇒ 本测试变红。
    #[test]
    fn clicking_close_during_entry_is_ignored_until_armed() {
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
        assert!(
            !win.click(hx, hy),
            "入场期按钮管理器被 SetEffect(1) 停用 ⇒ 不会提交 0x48AB/170"
        );
        assert_eq!(win.phase(), Phase::Entering, "入场期点关闭按钮无效");
        assert!(!win.press_escape(), "入场期 Esc 同样无效（flags & 1 未置位）");
        // 推进到 fade_in 静止（Armed，管理器解禁）；同一个点再点就能退场。
        advance_until_armed(&mut win);
        let committed = win.click(hx, hy);
        assert!(committed, "Armed 之后点中按钮 170 → 0x48AB/170 → 0x414170 淡出");
        assert_eq!(win.phase(), Phase::Leaving);
    }

    /// 真 `psscr00.rat` 的静帧 `ParamWindow`（无 GPU 句柄、但带真实按钮变体表）。
    ///
    /// `scene_like_gpu_without_upload` 给贴图槽假句柄；`attach_real_button_variants_for_test`
    /// 按与 `scene_from_rat` 同一条「base 名派生 f/l/b → 查容器」规则把 `psbtn00f.t32`
    /// 装进变体表。返回 `(window, psbtn00 常态贴图 id, psbtn00f 焦点变体 id)`。
    fn real_rest_window_with_close_button(assets: &Assets) -> (ParamWindow, TextureId, TextureId) {
        let (rat, mut scene, _names) = real_base_scene(assets);
        scene.attach_real_button_variants_for_test(assets);
        advance_base_to_rest(&mut scene);
        let focus_id = scene
            .variant_texture_for_test("psbtn00.t32", 'f')
            .expect("容器里必须有 psbtn00f.t32（%sf 焦点高亮，docs/168）");
        // 常态贴图 id 不靠排序位置猜（priority/稳定序都可能有并行改动）：直接在
        // 同一个无 GPU `RatScene` 上悬停一次，看哪张旧贴图被 `%sf` 替换掉。
        let before_ids: Vec<TextureId> = scene.sprites().iter().map(|s| s.texture).collect();
        assert_eq!(
            scene.hover_button_at(321.0, 436.0).entered(),
            Some(BUTTON_CLOSE),
            "Armed 静帧上悬停 (321,436) 必须命中按钮 170"
        );
        let hover_ids: Vec<TextureId> = scene.sprites().iter().map(|s| s.texture).collect();
        assert!(hover_ids.contains(&focus_id), "悬停后必须画 %sf 变体");
        let replaced: Vec<TextureId> = before_ids
            .iter()
            .copied()
            .filter(|id| !hover_ids.contains(id))
            .collect();
        assert_eq!(
            replaced.len(),
            1,
            "悬停只许替换按钮 170 的那一张 quad（其余 sprite 不变），实际被替换：{replaced:?}"
        );
        let normal_id = replaced[0];
        assert_ne!(normal_id, focus_id);
        scene.clear_button_focus();
        assert_eq!(
            scene.sprites().iter().filter(|s| s.texture == normal_id).count(),
            1,
            "KillFocus 后常态贴图回到原处"
        );
        let mut win = ParamWindow::for_test(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
        );
        win.scenes[0] = Some(scene);
        advance_until_armed(&mut win);
        (win, normal_id, focus_id)
    }

    /// ★ docs/168：返回按钮 170 的**选择态**——悬停命中 → `SetFocus` → `%sf`：`psbtn00f.t32`
    /// （140×38，粉红高亮「关闭」）；移开 / 指针离开 / Esc / 点击退场都 KillFocus 回常态。
    ///
    /// 真 `psscr00.rat` + 真容器变体 + 无 GPU 句柄（`scene_like_gpu_without_upload`）。
    /// 变异点：若 `pointer_move` 不调 `hover_button_at`（或 `sprites()` 不看
    /// `buttons.visual_for`），焦点贴图不会出现在 sprite 列表里 ⇒ 红。
    #[test]
    fn real_close_button_hover_shows_psbtn00f_and_leave_restores_normal() {
        let Ok(assets) = Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        let (mut win, normal_id, focus_id) = real_rest_window_with_close_button(&assets);
        // 静止帧：按钮四边形 = T32 头 pt=(251,417) + 140×38 → 中心 (321,436)。
        // 先确认绘制里只有常态、没有焦点变体。
        let before = win.sprites();
        assert!(
            before.iter().any(|s| s.texture == normal_id),
            "Armed 静帧必须画 psbtn00.t32 常态（蓝色「关闭」）"
        );
        assert!(
            !before.iter().any(|s| s.texture == focus_id),
            "没有悬停时不许画 %sf 变体"
        );
        assert_eq!(win.focused_button(), None, "静帧没有焦点按钮");

        // 真实按钮的 notify_flags：state=0x3002 & 0x7000 = 0x3000（悬停音 0x1000 + 点击音 0x2000）。
        assert_eq!(win.button_notify_flags(BUTTON_CLOSE), 0x3000);

        // ① 悬停到按钮中心 → SetFocus(170)
        let change = win.pointer_move(321.0, 436.0);
        assert_eq!(change.entered(), Some(BUTTON_CLOSE), "命中 170 必须报告新焦点");
        assert_eq!(win.focused_button(), Some(BUTTON_CLOSE));
        let hovered = win.sprites();
        let focus = hovered
            .iter()
            .find(|s| s.texture == focus_id)
            .expect("悬停必须切换到 psbtn00f.t32（%sf）");
        assert_eq!(
            focus.size,
            Some((140.0, 38.0)),
            "变体与常态同尺寸：140×38（T32 头 w/h）"
        );
        assert!(
            !hovered.iter().any(|s| s.texture == normal_id),
            "焦点态不许同时画常态（SetFocus 的 switch 是替换，不是叠加）"
        );
        // 悬停同一按钮不重复报告（避免悬停音连发，原版 OnMouseMove 命中已聚焦即返回）。
        assert_eq!(win.pointer_move(321.0, 436.0), FocusChange::None);

        // ② 移到空白 → KillFocus → 回常态
        win.pointer_move(10.0, 10.0);
        assert_eq!(win.focused_button(), None, "移到空白必须清焦点");
        let left = win.sprites();
        assert!(left.iter().any(|s| s.texture == normal_id), "离开后恢复常态贴图");
        assert!(!left.iter().any(|s| s.texture == focus_id), "离开后不再画 %sf");

        // ③ 再次悬停 → 焦点；PointerLeave → 回常态
        assert_eq!(win.pointer_move(321.0, 436.0).entered(), Some(BUTTON_CLOSE));
        assert!(win.sprites().iter().any(|s| s.texture == focus_id));
        win.pointer_leave();
        assert_eq!(win.focused_button(), None, "PointerLeave 必须 KillFocus");
        let after_leave = win.sprites();
        assert!(after_leave.iter().any(|s| s.texture == normal_id));
        assert!(!after_leave.iter().any(|s| s.texture == focus_id));
    }

    /// ★ docs/168：入场 / 淡出期悬停无效；点击后退场（`SetEffect(2)` → KillFocus）立即回常态；
    /// `Leaving`/`Finished` 期间悬停/点击都不再产生焦点或二次退场。
    #[test]
    fn close_button_hover_is_ignored_entering_and_cleared_while_leaving() {
        let Ok(assets) = Assets::open_default() else {
            eprintln!("跳过：没有资源目录");
            return;
        };
        // 先装到 Entering（不推进到 Armed）：手工构造与 `real_rest_window_with_close_button`
        // 相同素材，但还没 tick 过。
        let (rat, mut scene, _names) = real_base_scene(&assets);
        scene.attach_real_button_variants_for_test(&assets);
        let focus_id = scene
            .variant_texture_for_test("psbtn00.t32", 'f')
            .expect("psbtn00f.t32 必须可装");
        let mut win = ParamWindow::for_test(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
        );
        win.scenes[0] = Some(scene);
        assert_eq!(win.phase(), Phase::Entering);
        // ① Entering：按钮管理器停用（SetEffect(1) 的 sub_62092F60(btnmgr,0)）
        assert_eq!(win.pointer_move(321.0, 436.0), FocusChange::None);
        assert_eq!(win.focused_button(), None);
        assert!(!win.sprites().iter().any(|s| s.texture == focus_id));
        assert!(!win.click(321.0, 436.0), "入场期点击不提交（管理器未解禁）");
        assert_eq!(win.phase(), Phase::Entering);

        // ② fade_in 到点（Armed）：manager 解禁；静止指针不会自动高亮（需再移动）
        advance_until_armed(&mut win);
        assert_eq!(win.focused_button(), None, "解禁不重测静止指针（原版 sub_620932A0 不做命中）");
        let before: Vec<TextureId> = win.sprites().iter().map(|s| s.texture).collect();
        assert_eq!(win.pointer_move(321.0, 436.0).entered(), Some(BUTTON_CLOSE));
        let hovered = win.sprites();
        assert!(hovered.iter().any(|s| s.texture == focus_id));
        // 常态贴图 = 被 `%sf` 替换掉的那一张（不按排序位置猜）
        let hover_ids: Vec<TextureId> = hovered.iter().map(|s| s.texture).collect();
        let replaced: Vec<TextureId> = before
            .iter()
            .copied()
            .filter(|id| !hover_ids.contains(id))
            .collect();
        assert_eq!(replaced.len(), 1, "悬停只替换按钮 170 的那张 quad");
        let normal_id = replaced[0];
        assert_ne!(normal_id, focus_id);

        // ③ 点击（命中）→ Leaving：SetEffect(2) → KillFocus，立即回常态；淡出期间悬停/再点无效
        assert!(win.click(321.0, 436.0), "Armed 后点中 170 → 0x414170 退场");
        assert_eq!(win.phase(), Phase::Leaving);
        assert_eq!(win.focused_button(), None, "SetEffect(2) 的 KillFocus 必须清焦点");
        let fading = win.sprites();
        assert!(
            fading.iter().any(|s| s.texture == normal_id),
            "淡出期间按钮回到常态贴图（与其余层一起淡出）"
        );
        assert!(!fading.iter().any(|s| s.texture == focus_id));
        assert_eq!(win.pointer_move(321.0, 436.0), FocusChange::None, "淡出期不再悬停");
        assert!(!win.click(321.0, 436.0), "淡出期不能二次触发退场");
        win.pointer_leave();
        assert_eq!(win.focused_button(), None);

        // ④ 淡出到 Show(0) → Finished
        for _ in 0..10_000 {
            if win.phase() == Phase::Finished {
                break;
            }
            win.tick(16, false);
        }
        assert_eq!(win.phase(), Phase::Finished, "淡出必须能走到 Finished（出栈）");
        assert_eq!(win.pointer_move(321.0, 436.0), FocusChange::None);
        assert!(!win.click(321.0, 436.0));
        assert_eq!(win.focused_button(), None);
        assert!(win.sprites().is_empty(), "Finished 后不再产出 sprite");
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

    // ======================================================================
    // docs/145：FACE / BAR 计划（纯数据）+ 真资产 + 状态机 + 层序 + 回收
    // ======================================================================

    /// 与真 `param.tbl` 同形的无 IO 表（纯逻辑测试用；真表另由 `resolve_param_table` 测）。
    fn synth_table() -> ParamTable {
        ParamTable {
            path: String::new(),
            base: "base.rat".to_owned(),
            base2: "base2.rat".to_owned(),
            face_template: "Psf%02d_%02d.rat".to_owned(),
            bar_template: "pspmb%d_%d.t32".to_owned(),
            params: vec![2, 3, 4, 5, 6],
        }
    }

    /// 造一条 48B 记录：只填参数窗读的三个字段（`+0` / `+0x10` / `+0x14`）。
    fn rec(recent: i32, trust: i32, trust_max: i32) -> [u8; 48] {
        let mut r = [0u8; 48];
        r[0..4].copy_from_slice(&recent.to_le_bytes());
        r[16..20].copy_from_slice(&trust.to_le_bytes());
        r[20..24].copy_from_slice(&trust_max.to_le_bytes());
        r
    }

    /// 合成一张「像 GPU 路径那样」有假句柄的 `.rat` 场景（`names.len()` 个对象 → 句柄 1000+i）。
    fn scene_like_gpu(rat: fmt_rat::Rat, w: u32, h: u32) -> RatScene {
        let names: Vec<String> = rt_rat_scene::collect_textures(&rat);
        let mut table = TextureTable::new();
        for n in &names {
            table.insert(n, w, h);
        }
        rat_layer::scene_like_gpu_without_upload(
            rat,
            table,
            rt_rat_scene::PrmTable::new(),
            "test",
        )
    }

    /// 按真容器给一张 `.rat` 填尺寸表（与 `scene_from_rat` 的 `load_texture` 同一前一半）。
    fn real_texture_table(rat: &fmt_rat::Rat, assets: &Assets) -> TextureTable {
        let names = rt_rat_scene::collect_textures(rat);
        let mut table = TextureTable::with_capacity(names.len());
        for name in &names {
            let ext = name
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "prm" || ext == "tan" {
                table.insert(name, 0, 0);
                continue;
            }
            let bytes = assets
                .read_path(name)
                .unwrap_or_else(|e| panic!("{name} 必须能从容器读出：{e}"));
            let h = fmt_image::Header::parse(&bytes)
                .unwrap_or_else(|e| panic!("{name} 的贴图头必须能解析：{e}"));
            // `docs/152`：与生产 `scene_from_rat` 同形，连同贴图头 priority 一起登记 ——
            // 共享层 `plan_frame_dual_with_prm` 就是按它把 BASE 子对象排成原版树序。
            table.insert_with_priority(name, h.width, h.height, h.priority);
        }
        table
    }

    /// 无 GPU 的 FACE 场景（空尺寸表：没有四边形，只推进时间轴）。
    fn fake_faces(plan: &ParamPlan) -> Vec<Option<RatScene>> {
        plan.faces
            .iter()
            .map(|_| {
                Some(rat_layer::scene_without_gpu(
                    synth(60, 140, 23, 55),
                    "face",
                ))
            })
            .collect()
    }

    /// 无 GPU 的 BAR 句柄（假 `TextureId` 从 7000 起）。
    fn fake_bars(plan: &ParamPlan) -> Vec<BarTile> {
        plan.bars
            .iter()
            .enumerate()
            .map(|(j, b)| {
                BarTile::new(
                    b,
                    (302 + 7 * b.k as i32, 335),
                    (7, 6),
                    TextureId(7000 + j as u32),
                )
            })
            .collect()
    }

    fn window_with_plan(plan: ParamPlan) -> ParamWindow {
        let rat = synth(60, 140, 23, 55);
        let faces = fake_faces(&plan);
        let bars = fake_bars(&plan);
        ParamWindow::for_test_with_plan(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
            plan,
            faces,
            bars,
        )
    }

    /// ① `RecordFields`：`+0x00` / `+0x10` / `+0x14` 三个小端 i32，别处的垃圾字节不许读。
    #[test]
    fn record_fields_read_offsets_0_16_20_as_signed_i32() {
        let mut raw = [0u8; 48];
        raw[0..4].copy_from_slice(&(-2i32).to_le_bytes());
        raw[16..20].copy_from_slice(&55i32.to_le_bytes());
        raw[20..24].copy_from_slice(&80i32.to_le_bytes());
        raw[4..16].fill(0x7F);
        raw[24..48].fill(0x55);
        let f = RecordFields::from_record(&raw);
        assert_eq!(
            f,
            RecordFields {
                recent: -2,
                trust: 55,
                trust_max: 80
            }
        );
        // 全 0 记录 → 全 0 字段
        assert_eq!(
            RecordFields::from_record(&[0u8; 48]),
            RecordFields::default()
        );
    }

    /// ② 初始存档（`IDS0001` 初值）：w027=0 / w031=60 / w032=6,4,5,4,2
    /// → 5 张 `_02` 表情 + **只有角色 0 的 1 颗** BAR（`pspmb2_0.t32`，时长 50ms）。
    /// 第 6 条记录是 0 也不得变成第 6 个角色（`PARAM#5` 不存在 ⇒ 截断到 5）。
    #[test]
    fn build_plan_initial_records_give_five_faces_and_one_bar() {
        let table = synth_table();
        let mut records = [[0u8; 48]; 6];
        for (i, trust) in [6, 4, 5, 4, 2].into_iter().enumerate() {
            records[i] = rec(0, trust, 60);
        }
        let plan = build_plan(&table, &records);
        assert_eq!(plan.faces.len(), 5, "只取 5 个角色（不查 PARAM#5）");
        assert_eq!(
            plan.faces.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
            vec![
                "Psf02_02.rat",
                "Psf03_02.rat",
                "Psf04_02.rat",
                "Psf05_02.rat",
                "Psf06_02.rat"
            ]
        );
        assert_eq!(
            plan.faces.iter().map(|f| f.char_index).collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4]
        );
        assert!(plan.faces.iter().all(|f| f.recent == 0));
        assert_eq!(plan.bars.len(), 1, "初值柱数 = 1,0,0,0,0");
        assert_eq!(
            plan.bars[0],
            BarPlan {
                name: "pspmb2_0.t32".to_owned(),
                char_index: 0,
                k: 0,
                fade_in_ms: 50
            }
        );
    }

    /// ③ FACE 第二参 = `record+0 + 2`：五档 `-2..=+2` → `_00 .. _04`（逐角色逐档）。
    #[test]
    fn build_plan_face_suffix_covers_all_five_levels() {
        let table = synth_table();
        for recent in -2..=2i32 {
            let records: Vec<[u8; 48]> = (0..5).map(|_| rec(recent, 0, 60)).collect();
            let plan = build_plan(&table, &records);
            let want: Vec<String> = (0..5)
                .map(|i| format!("Psf{:02}_{:02}.rat", 2 + i, recent + 2))
                .collect();
            assert_eq!(
                plan.faces.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
                want,
                "recent={recent}"
            );
            assert!(plan.faces.iter().all(|f| f.recent == recent));
            assert!(plan.bars.is_empty(), "trust=0/max=60 → 0 颗");
        }
    }

    /// ④ 柱数公式（`0x413Fxx`）的边界：0 上限 / 负分子 / 上限 10 / 小上限 / 向零截断。
    #[test]
    fn bar_count_formula_zero_negative_and_cap_edges() {
        // 到顶 / 超顶 → 10
        for (t, m) in [
            (55, 60),
            (80, 80),
            (100, 60),
            (1, 1),
            (1, 0),
            (5, 0),
            (1, -5),
            (1, -999),
            (1000, 80),
        ] {
            assert_eq!(
                ParamTable::bar_count(t, m),
                10,
                "trust={t} max={m} 必须截到 10"
            );
        }
        // 0 / 负分子 → 0
        for (t, m) in [
            (0, 60),
            (4, 60),
            (7, 80),
            (0, 0),
            (0, -5),
            (-10, 60),
            (-1, 1),
            (-10, -999),
        ] {
            assert_eq!(
                ParamTable::bar_count(t, m),
                0,
                "trust={t} max={m} 必须截到 0"
            );
        }
        // 中间值（C 向零截断）
        assert_eq!(ParamTable::bar_count(6, 60), 1, "65/60");
        assert_eq!(ParamTable::bar_count(6, 80), 0, "65/80=0");
        assert_eq!(ParamTable::bar_count(8, 80), 1, "87/80=1");
        assert_eq!(ParamTable::bar_count(10, 100), 1, "109/100=1");
        assert_eq!(ParamTable::bar_count(55, 80), 7, "604/80=7");
        assert_eq!(ParamTable::bar_count(5, 3), 10, "54/3=18 → 10");
    }

    /// ⑤ `sub_414090(this,1)` 的 `v6`：每角色内 `50*(k+1)`、**每角色重置**；
    /// n=0 的角色不产生 BAR；n 截到 10；第 6 条记录不产生第 6 个角色。
    #[test]
    fn build_plan_fade_in_ms_is_50_ms_steps_reset_per_character() {
        let table = synth_table();
        let records: Vec<[u8; 48]> = vec![
            rec(0, 55, 60), // 角色 0：10 颗
            rec(0, 80, 80), // 角色 1：10 颗（另一量表上限 80 也到顶）
            rec(0, 4, 60),  // 角色 2：0 颗
            rec(0, 6, 60),  // 角色 3：1 颗
            rec(0, 0, 60),  // 角色 4：0 颗
        ];
        let plan = build_plan(&table, &records);
        assert_eq!(plan.bars.len(), 21);
        let c0: Vec<&BarPlan> = plan.bars.iter().filter(|b| b.char_index == 0).collect();
        assert_eq!(
            c0.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(),
            vec![
                "pspmb2_0.t32",
                "pspmb2_1.t32",
                "pspmb2_2.t32",
                "pspmb2_3.t32",
                "pspmb2_4.t32",
                "pspmb2_5.t32",
                "pspmb2_6.t32",
                "pspmb2_7.t32",
                "pspmb2_8.t32",
                "pspmb2_9.t32"
            ]
        );
        assert_eq!(
            c0.iter().map(|b| b.fade_in_ms).collect::<Vec<_>>(),
            vec![50, 100, 150, 200, 250, 300, 350, 400, 450, 500],
            "不是全局累加；每角色重置到 50"
        );
        let c1: Vec<&BarPlan> = plan.bars.iter().filter(|b| b.char_index == 1).collect();
        assert_eq!(c1.len(), 10);
        assert_eq!(c1[0].name, "pspmb3_0.t32");
        assert_eq!(
            c1.iter().map(|b| b.fade_in_ms).next(),
            Some(50),
            "角色 1 的 v6 重新从 50 起"
        );
        assert_eq!(c1[9].name, "pspmb3_9.t32");
        let c3: Vec<&BarPlan> = plan.bars.iter().filter(|b| b.char_index == 3).collect();
        assert_eq!(c3.len(), 1);
        assert_eq!(c3[0].name, "pspmb5_0.t32");
        assert_eq!(c3[0].fade_in_ms, 50);
        assert!(
            plan.bars.iter().all(|b| b.char_index != 2 && b.char_index != 4),
            "n=0 的角色不产生 BAR"
        );
        // n 截到 10（trust 超顶时也不产生 k=10）。
        let capped = build_plan(&table, &[rec(0, 1000, 60)]);
        assert_eq!(capped.bars.len(), 10);
        assert!(capped.bars.iter().all(|b| b.k < 10));
        // 第 6 条记录：`face_name(5, ..)` → None ⇒ break（仍 5 个角色）。
        let mut six: Vec<[u8; 48]> = records.clone();
        six.push(rec(0, 55, 60));
        let plan6 = build_plan(&table, &six);
        assert_eq!(plan6.faces.len(), 5, "PARAM 只有 5 条：第 6 条记录不产生角色");
        assert_eq!(plan6.bars.len(), 21);
    }

    /// ⑥ 真容器：25 张 FACE（5 角色 × 5 档）全部可读可解析；贴图 225×177；
    /// 静止帧（`effect_tick = fade_in = 23`）位置 = `docs/144` §2.2 的五个 pt。
    #[test]
    fn real_face_assets_25_are_readable_and_land_on_the_documented_rest_positions() {
        let Ok(assets) = Assets::open_default() else {
            return; // 没有真容器（CI）：与其它 real_* 同约定
        };
        let table = resolve_param_table(&assets).expect("param.tbl");
        let want_rest = [
            (206i32, 148i32),
            (15, 35),
            (15, 261),
            (398, 35),
            (398, 261),
        ];
        let mut count = 0;
        for i in 0..5 {
            for recent in -2..=2i32 {
                let name = table.face_name(i, recent).expect("FACE 名");
                let raw = assets
                    .read_path(&name)
                    .unwrap_or_else(|e| panic!("{name} 必须能从容器读出：{e}"));
                let rat = fmt_rat::Rat::parse(&raw)
                    .unwrap_or_else(|e| panic!("{name} 必须能解析：{e}"));
                assert_eq!(rat.fps, 60, "{name}");
                assert_eq!((rat.fade_in, rat.fade_out), (23, 55), "{name}");
                let texs = rt_rat_scene::collect_textures(&rat);
                assert_eq!(texs.len(), 1, "{name} 只有一个对象/贴图：{texs:?}");
                let bytes = assets
                    .read_path(&texs[0])
                    .unwrap_or_else(|e| panic!("{}：{e}", texs[0]));
                let header = fmt_image::Header::parse(&bytes).expect("FACE 贴图头");
                assert_eq!(
                    (header.width, header.height),
                    (225, 177),
                    "{name} / {}",
                    texs[0]
                );
                let mut size_table = TextureTable::new();
                size_table.insert(&texs[0], header.width, header.height);
                let at_rest = u32::from(rat.fade_in);
                let plan = rt_rat_scene::plan_frame_dual_with_prm(
                    &rat,
                    at_rest,
                    at_rest,
                    &size_table,
                    &rt_rat_scene::PrmTable::new(),
                );
                let vis: Vec<_> = plan.visible_quads().collect();
                assert_eq!(vis.len(), 1, "{name} 静止帧只有一个可见对象");
                assert_eq!(
                    (vis[0].dest.x, vis[0].dest.y),
                    want_rest[i],
                    "{name}（角色 {i} / 档 {recent}）静止帧位置必须来自 .rat 关键帧"
                );
                assert_eq!(
                    (vis[0].dest.w, vis[0].dest.h),
                    (225, 177),
                    "{name} 静止帧 100% 展开"
                );
                assert_eq!(vis[0].alpha, 255, "{name} 静止帧不透明");
                count += 1;
            }
        }
        assert_eq!(count, 25, "5 角色 × 5 档 = 25 张 FACE 全部可读可解析");
    }

    /// ⑦ 真容器：50 块 BAR（`pspmb2_0..pspmb6_9`）全部可读、解码为 7×6；
    /// `posX = 起点 + 7k`、`posY` 固定（值取自 T32 头 `+0x0C/+0x10`，逐块断言）。
    #[test]
    fn real_bar_assets_50_are_readable_with_t32_header_coordinates() {
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let table = resolve_param_table(&assets).expect("param.tbl");
        let origin = [
            (302i32, 335i32),
            (111, 222),
            (111, 448),
            (494, 222),
            (494, 448),
        ];
        let mut count = 0;
        for i in 0..5 {
            for k in 0..10u32 {
                let name = table.bar_name(i, k).expect("BAR 名");
                assert_eq!(name, format!("pspmb{}_{}.t32", 2 + i, k), "BAR 名");
                let raw = assets
                    .read_path(&name)
                    .unwrap_or_else(|e| panic!("{name} 必须能从容器读出：{e}"));
                let header = fmt_image::Header::parse(&raw)
                    .unwrap_or_else(|e| panic!("{name} 头解析失败：{e}"));
                assert_eq!((header.width, header.height), (7, 6), "{name} 7×6");
                assert_eq!(
                    header.pos_x,
                    origin[i].0 + 7 * k as i32,
                    "{name} posX = 起点 + 7k"
                );
                assert_eq!(header.pos_y, origin[i].1, "{name} posY 固定");
                assert!(!header.is_additive(), "{name} 普通 alpha 混合");
                let surface = fmt_image::Surface::decode(&raw)
                    .unwrap_or_else(|e| panic!("{name} 像素解码失败：{e}"));
                assert_eq!((surface.width, surface.height), (7, 6));
                assert_eq!(surface.pixels.len(), 7 * 6 * 4);
                assert!(
                    surface.pixels.chunks_exact(4).any(|p| p[3] != 0),
                    "{name} 至少有非零 alpha 像素"
                );
                // 生产构造 `BarTile::new` 的坐标/尺寸就取 T32 头（不是写死）。
                let plan = BarPlan {
                    name: name.clone(),
                    char_index: i,
                    k,
                    fade_in_ms: 50 * (k + 1),
                };
                let tile = BarTile::new(
                    &plan,
                    (header.pos_x, header.pos_y),
                    (header.width, header.height),
                    TextureId(1),
                );
                assert_eq!(tile.pos, (origin[i].0 + 7 * k as i32, origin[i].1));
                assert_eq!(tile.size, (7, 6));
                assert_eq!((tile.char_index, tile.k), (i, k));
                assert!(tile.hidden, "OpenGObj(...,0)：初始隐藏");
                assert_eq!(tile.fade_in_ms, 50 * (k + 1));
                count += 1;
            }
        }
        assert_eq!(count, 50, "5 角色 × 10 颗 = 50 块 BAR 全部可读可解析");
    }

    /// ⑧ 入场：BASE 没到 `fade_in` 之前 BAR 全隐藏；`Armed` 那一帧 `sub_414090(this,1)`
    /// 给每颗签发 `SetEffect(1, 50*(k+1))`（是**淡入时长**不是延时：所有颗同帧开始有 α），
    /// 每帧最多 +17ms、整数线性插值到 255；k=9 的 500ms 最慢，第 32 帧（512ms）全部完成。
    #[test]
    fn bars_stay_hidden_entering_then_fade_in_over_50ms_steps_after_armed() {
        let table = synth_table();
        let records = vec![rec(0, 55, 60), rec(0, 6, 60), rec(0, 4, 60)];
        let plan = build_plan(&table, &records);
        assert_eq!(plan.bars.len(), 11, "角色 0 十颗 + 角色 1 一颗");
        let mut win = window_with_plan(plan);

        // 入场段：一个四边形都不产出 BAR（句柄 7000..），内部全部 hidden。
        for _ in 0..5 {
            win.tick(16, false);
            assert_eq!(win.phase(), Phase::Entering);
            assert!(win.bars.iter().all(|b| b.hidden), "Entering 期间 BAR 必须隐藏");
            assert!(
                win.sprites().iter().all(|s| s.texture.0 < 7000),
                "Entering 期间 sprites() 不得含 BAR"
            );
        }
        advance_until_armed(&mut win);
        assert_eq!(win.phase(), Phase::Armed);
        // ★ Armed 的那一帧：11 颗都已签发 SetEffect(1)（未隐藏、elapsed=0、α=0）。
        assert!(
            win.bars
                .iter()
                .all(|b| !b.hidden && b.effect == BarEffect::FadeIn && b.elapsed_ms == 0),
            "0x414090(this,1) 对每颗都签发 SetEffect(1, 50*(k+1))"
        );
        assert_eq!(win.bars[0].duration_ms, 50, "k=0 → 50ms");
        assert_eq!(win.bars[9].duration_ms, 500, "k=9 → 50*(9+1)=500ms");
        assert_eq!(win.bars[10].duration_ms, 50, "角色 1 的 k=0 重置为 50ms");
        assert!(win.bars.iter().all(|b| b.alpha == 0));

        win.tick(16, false); // 第 1 帧：每颗都已开始（若 50*(k+1) 是延时，k=1..9 仍是 0）
        assert_eq!(win.bars[0].elapsed_ms, 16);
        assert_eq!(win.bars[0].alpha, 81, "16*255/50 = 81（整数截断）");
        assert_eq!(win.bars[1].alpha, 40, "16*255/100 = 40");
        assert_eq!(win.bars[9].alpha, 8, "16*255/500 = 8");
        assert!(win.bars.iter().all(|b| b.alpha > 0), "每颗同一帧都在淡入");

        for _ in 0..3 {
            win.tick(16, false); // 共 4 帧 = 64ms
        }
        assert_eq!(win.bars[0].elapsed_ms, 50, "elapsed 钳到 duration");
        assert_eq!(win.bars[0].alpha, 255);
        assert_eq!(win.bars[0].effect, BarEffect::None, "k=0 的淡入完成（α=255 保持可见）");
        assert!(!win.bars[0].hidden);
        assert_eq!(win.bars[1].alpha, 163, "64*255/100 = 163");
        assert_eq!(win.bars[9].alpha, 32, "64*255/500 = 32");

        let mut frames = 4u32;
        while win.bars.iter().any(|b| b.effect != BarEffect::None) {
            win.tick(16, false);
            frames += 1;
            assert!(frames < 200, "BAR 淡入必须能结束");
        }
        assert_eq!(frames, 32, "最慢的 k=9：500ms / 16ms = 32 帧（512ms）");
        assert!(win.bars.iter().all(|b| b.alpha == 255 && !b.hidden));
        assert_eq!(win.phase(), Phase::Armed, "BAR 演完不进 Leaving（等输入）");
        // 单次超过 17ms 的步长被钳（原版 `if (a2 >= 17) v4 = 17`）：不会一帧跳到终点。
        let mut w2 = window_with_plan(build_plan(&table, &records));
        advance_until_armed(&mut w2);
        w2.tick(1000, false);
        assert_eq!(w2.bars[0].elapsed_ms, 17, "步长钳 17ms");
        assert_eq!(w2.bars[0].alpha, (17u32 * 255 / 50) as u8);
    }

    /// ⑨ 退场（Esc / 170）：BAR 全部 `SetEffect(2, 50)`（固定 50ms，不再 50*(k+1)）；
    /// FACE 与 BASE 一起 `SetEffect(2,0)`（原版 `sub_414170` 的 FACE 循环）；BASE 的
    /// 512ms 淡出结束才出栈。
    #[test]
    fn escape_fades_face_and_base_512ms_and_every_bar_over_fixed_50ms() {
        let table = synth_table();
        let records = vec![rec(0, 55, 60), rec(0, 6, 60)];
        let mut win = window_with_plan(build_plan(&table, &records));
        advance_until_armed(&mut win);
        for _ in 0..40 {
            win.tick(16, false);
        }
        assert!(win.bars.iter().all(|b| b.alpha == 255 && b.effect == BarEffect::None));
        assert!(win.press_escape());
        assert_eq!(win.phase(), Phase::Leaving);
        assert!(
            win.bars
                .iter()
                .all(|b| b.effect == BarEffect::FadeOut && b.alpha == 255 && b.duration_ms == 50),
            "sub_414090(this,0)：每颗 SetEffect(2, 50)"
        );
        assert_eq!(
            win.faces[0].as_ref().unwrap().effect_tick(),
            win.scenes[0].as_ref().unwrap().effect_tick(),
            "FACE 与 BASE 同一时刻开始淡出（都是 SetEffect(2, 0)）"
        );
        assert!(!win.faces[0].as_ref().unwrap().is_hidden());

        win.tick(16, false);
        assert_eq!(win.bars[0].alpha, 174, "255 - 16*255/50 = 174");
        assert_eq!(win.bars[9].alpha, 174, "退场固定 50ms，不再 50*(k+1)");
        for _ in 0..3 {
            win.tick(16, false); // 共 4 帧 = 64ms ≥ 50ms
        }
        assert!(win.bars.iter().all(|b| b.hidden && b.effect == BarEffect::None));
        assert!(
            win.sprites().iter().all(|s| !(7000..7011).contains(&s.texture.0)),
            "BAR 淡出结束（Show(0)）后不再产出精灵"
        );
        assert_eq!(win.phase(), Phase::Leaving, "BASE/FACE 还在淡出（远未到 512ms）");
        assert!(!win.faces[0].as_ref().unwrap().is_hidden());

        let mut frames = 4u32;
        while !win.is_finished() {
            win.tick(16, false);
            frames += 1;
            assert!(frames < 200, "淡出必须能结束");
        }
        // 32 帧让播放头走到 fade_out=55；`Show(0)` 是下一次 Update 开头
        // `loc_62094BD4`（`effect_tick == end`）才置的 ⇒ 第 33 帧才 Finished。
        assert_eq!(frames, 33, "BASE/FACE 淡出 = 32 帧到 fade_out + 1 帧 Show(0)");
        assert!(win.faces.iter().all(|f| f.as_ref().is_some_and(RatScene::is_hidden)));
    }

    /// ⑩ 入场没完就点 170（`0x48AB` 没有 `flags & 1` 门槛）：`sub_414090(this,0)` 仍对
    /// **每颗** BAR 调 `SetEffect(2, 50)`（原版连没显示过的也清隐藏位再 50ms 淡出）；
    /// FACE / BASE 同样进 `SetEffect(2)`。
    #[test]
    fn close_during_entry_still_fades_bars_out_over_50ms() {
        let table = synth_table();
        let records = vec![rec(0, 55, 60)];
        let mut win = window_with_plan(build_plan(&table, &records));
        assert_eq!(win.phase(), Phase::Entering);
        assert!(win.bars.iter().all(|b| b.hidden));
        win.begin_leave(); // = 0x414170 的 0x48AB/170 分支（click() 命中 170 也走这里）
        assert_eq!(win.phase(), Phase::Leaving);
        assert!(
            win.bars
                .iter()
                .all(|b| b.effect == BarEffect::FadeOut && !b.hidden && b.alpha == 255),
            "SetEffect(2, 50) 也清隐藏位（原版 CGTexObj::SetEffect 0x6208E821 `and al,0xFE`）"
        );
        assert_eq!(
            win.faces[0].as_ref().unwrap().effect_tick(),
            u32::from(win.rats[0].fade_in),
            "FACE 从 fade_in 开始 SetEffect(2)"
        );
        win.tick(16, false);
        assert_eq!(win.bars[0].alpha, 174);
        for _ in 0..3 {
            win.tick(16, false);
        }
        assert!(win.bars.iter().all(|b| b.hidden), "50ms 后 BAR 全部隐藏");
    }

    /// ⑪ 层序（原版同 CGMan 红黑树 priority 升序）：BASE（49426）→ BASE2（黑幕 49745）
    /// → FACE / BAR（`SetPriority(0x20000)` = 131072，同优先级按加入顺序：先 5 张 FACE 再 BAR）。
    #[test]
    fn sprites_are_ordered_base_base2_faces_then_bars() {
        let base_rat = crate::modes::minimal::synthetic_rat(&["b0.tbm", "b1.tbm"], 140, 23, 55);
        let base2_rat =
            crate::modes::minimal::synthetic_rat(&["e0.tbm", "e1.tbm", "e2.tbm"], 140, 23, 55);
        let face_rat = crate::modes::minimal::synthetic_rat(
            &["f0.tbm", "f1.tbm", "f2.tbm", "f3.tbm"],
            140,
            23,
            55,
        );
        let plan = ParamPlan {
            faces: (0..2)
                .map(|i| FacePlan {
                    name: format!("face{i}"),
                    char_index: i,
                    recent: 0,
                })
                .collect(),
            bars: vec![
                BarPlan {
                    name: "bar0".to_owned(),
                    char_index: 0,
                    k: 0,
                    fade_in_ms: 50,
                },
                BarPlan {
                    name: "bar1".to_owned(),
                    char_index: 0,
                    k: 1,
                    fade_in_ms: 100,
                },
            ],
        };
        let bars = fake_bars(&plan);
        let rat = synth(60, 140, 23, 55);
        let mut win = ParamWindow::for_test_with_plan(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
            plan,
            vec![
                Some(scene_like_gpu(face_rat.clone(), 10, 10)),
                Some(scene_like_gpu(face_rat.clone(), 10, 10)),
            ],
            bars,
        );
        win.scenes = [
            Some(scene_like_gpu(base_rat.clone(), 10, 10)),
            Some(scene_like_gpu(base2_rat.clone(), 10, 10)),
        ];
        advance_until_armed(&mut win);
        let sprites = win.sprites();
        // 合成 `.rat` 的对象 i 在 x = i*100：对象数即层「指纹」。
        let xs: Vec<f32> = sprites.iter().map(|s| s.x).collect();
        assert_eq!(
            xs,
            vec![
                0.0, 100.0, // BASE（2 个对象）
                0.0, 100.0, 200.0, // BASE2（3 个对象）
                0.0, 100.0, 200.0, 300.0, // FACE #0（4 个对象）
                0.0, 100.0, 200.0, 300.0, // FACE #1（4 个对象）
                302.0, 309.0, // BAR（T32 头坐标；最顶）
            ],
            "层序必须是 BASE → BASE2 → FACE → BAR"
        );
        assert_eq!(sprites.len(), 15);
        assert_eq!(sprites[13].texture, TextureId(7000));
        assert_eq!(sprites[14].texture, TextureId(7001));
        assert_eq!((sprites[13].y, sprites[14].y), (335.0, 335.0));
        assert_eq!(sprites[13].alpha, 0, "Armed 那一帧刚签发 SetEffect(1) ⇒ α=0");
        // 下一帧 BAR 才有 α；FACE / BASE / BASE2 照常在前。
        win.tick(16, false);
        let sprites = win.sprites();
        assert_eq!(sprites.len(), 15);
        assert_eq!(sprites[13].alpha, 81);
        assert_eq!(sprites[14].alpha, 40);
    }

    /// ⑫ 回收：`drain_textures` 返回 BASE + BASE2 + 每张 FACE + 每颗 BAR 的全部句柄
    /// （恰好一次，第二次为空；之后不再产出任何精灵）。
    #[test]
    fn drain_textures_returns_every_scene_face_and_bar_handle_once() {
        let b = crate::modes::minimal::synthetic_rat(&["b0.tbm", "b1.tbm"], 140, 23, 55);
        let e = crate::modes::minimal::synthetic_rat(&["e0.tbm", "e1.tbm", "e2.tbm"], 140, 23, 55);
        let f = crate::modes::minimal::synthetic_rat(
            &["f0.tbm", "f1.tbm", "f2.tbm", "f3.tbm"],
            140,
            23,
            55,
        );
        let plan = ParamPlan {
            faces: (0..2)
                .map(|i| FacePlan {
                    name: format!("face{i}"),
                    char_index: i,
                    recent: 0,
                })
                .collect(),
            bars: vec![
                BarPlan {
                    name: "bar0".to_owned(),
                    char_index: 0,
                    k: 0,
                    fade_in_ms: 50,
                },
                BarPlan {
                    name: "bar1".to_owned(),
                    char_index: 0,
                    k: 1,
                    fade_in_ms: 100,
                },
            ],
        };
        let bars = fake_bars(&plan);
        let rat = synth(60, 140, 23, 55);
        let mut win = ParamWindow::for_test_with_plan(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
            plan,
            vec![
                Some(scene_like_gpu(f.clone(), 10, 10)),
                Some(scene_like_gpu(f.clone(), 10, 10)),
            ],
            bars,
        );
        win.scenes = [
            Some(scene_like_gpu(b.clone(), 10, 10)),
            Some(scene_like_gpu(e.clone(), 10, 10)),
        ];
        advance_until_armed(&mut win);
        assert!(!win.sprites().is_empty());
        let ids = win.drain_textures();
        assert_eq!(ids.len(), 2 + 3 + 4 + 4 + 2, "BASE(2)+BASE2(3)+FACE(4+4)+BAR(2)");
        let flat: Vec<u32> = ids.iter().map(|t| t.0).collect();
        assert!(flat.contains(&7000) && flat.contains(&7001), "两颗 BAR 的句柄必须交回");
        assert_eq!(flat.iter().filter(|&&x| x == 7000).count(), 1);
        assert_eq!(flat.iter().filter(|&&x| x == 7001).count(), 1);
        assert_eq!(flat.iter().filter(|&&x| (1000..1004).contains(&x)).count(), 2 + 3 + 4 + 4);
        assert!(win.drain_textures().is_empty(), "第二次 drain 为空（幂等、不重复释放）");
        assert!(win.sprites().is_empty(), "句柄交出后不再产出任何精灵");
    }

    /// ⑬ 真数据形状的句柄数：初始记录（1,0,0,0,0 颗）→
    /// `drain_textures` 的句柄数 = BASE 贴图数 + BASE2 贴图数 + 5×(每张 FACE 的 1 张) + 1 颗 BAR。
    /// （生产 `scene_from_rat` 还给 BASE 的按钮 170 装了 `%sf/%sl/%sb` 变体，会再多个变体句柄。）
    #[test]
    fn real_initial_snapshot_drain_count_is_base_plus_base2_plus_five_faces_plus_one_bar() {
        let Ok(assets) = Assets::open_default() else {
            return;
        };
        let table = resolve_param_table(&assets).expect("param.tbl");
        let base = fmt_rat::Rat::parse(&assets.read_path(&table.base).expect("BASE"))
            .expect("BASE 解析");
        let base2 = fmt_rat::Rat::parse(&assets.read_path(&table.base2).expect("BASE2"))
            .expect("BASE2 解析");
        // 句柄数 = 像素来源里真正是贴图的那些（`.prm` / `.tan` 没有句柄，`ids` 里是 `None`）。
        let texture_handles = |rat: &fmt_rat::Rat| -> usize {
            rt_rat_scene::collect_textures(rat)
                .iter()
                .filter(|n| {
                    let ext = n
                        .rsplit_once('.')
                        .map(|(_, e)| e.to_ascii_lowercase())
                        .unwrap_or_default();
                    ext != "prm" && ext != "tan"
                })
                .count()
        };
        let base_tex = texture_handles(&base);
        let base2_tex = texture_handles(&base2);
        let mut records = [[0u8; 48]; 6];
        for (i, trust) in [6, 4, 5, 4, 2].into_iter().enumerate() {
            records[i] = rec(0, trust, 60);
        }
        let plan = build_plan(&table, &records);
        assert_eq!(plan.faces.len(), 5);
        assert_eq!(plan.bars.len(), 1, "初值 1,0,0,0,0");
        let want = base_tex + base2_tex + plan.faces.len() + plan.bars.len();
        println!(
            "[docs/145] 初始快照句柄数：BASE {} + BASE2 {} + FACE {} + BAR {} = {}",
            base_tex,
            base2_tex,
            plan.faces.len(),
            plan.bars.len(),
            want
        );
        // 与生产装载同形（无 GPU）：真 `.rat` + 真尺寸表 + 真 PrmTable，假句柄（1000+i/场景）。
        let to_scene = |rat: &fmt_rat::Rat| -> RatScene {
            let names = rt_rat_scene::collect_textures(rat);
            let size_table = real_texture_table(rat, &assets);
            let (prm, _) = crate::modes::collect_prms(&assets, &names);
            rat_layer::scene_like_gpu_without_upload(rat.clone(), size_table, prm, "real")
        };
        let rat = synth(60, 140, 23, 55);
        let mut faces = Vec::new();
        for f in &plan.faces {
            let raw = assets.read_path(&f.name).expect("FACE");
            let r = fmt_rat::Rat::parse(&raw).expect("FACE 解析");
            faces.push(Some(to_scene(&r)));
        }
        let bars: Vec<BarTile> = plan
            .bars
            .iter()
            .enumerate()
            .map(|(j, b)| BarTile::new(b, (302, 335), (7, 6), TextureId(7000 + j as u32)))
            .collect();
        let mut win = ParamWindow::for_test_with_plan(
            ["base.rat".to_owned(), "base2.rat".to_owned()],
            [rat.clone(), rat],
            plan,
            faces,
            bars,
        );
        win.scenes = [Some(to_scene(&base)), Some(to_scene(&base2))];
        let ids: Vec<TextureId> = win
            .scenes
            .iter_mut()
            .flatten()
            .flat_map(|s| s.drain_textures())
            .chain(win.faces.iter_mut().flatten().flat_map(|f| f.drain_textures()))
            .chain(win.bars.iter_mut().filter_map(|b| b.texture.take()))
            .collect();
        assert_eq!(ids.len(), want, "初始快照：两层 + 5 FACE + 1 BAR 的句柄数");
        assert_eq!(ids.iter().filter(|t| t.0 == 7000).count(), 1);
        assert!(win.drain_textures().is_empty(), "上面已手动取完；窗口里不应再有句柄");
    }

    // ======================================================================
    // docs/149：BASE 子对象按贴图头 priority（原版子 CGMan 树序），不是 .rat 数组序
    // ======================================================================

    /// 真 `psscr00.rat` → (Rat, 无 GPU 的假句柄 RatScene（句柄 = 1000 + collect_textures 下标）, 名字表)。
    fn real_base_scene(assets: &Assets) -> (fmt_rat::Rat, RatScene, Vec<String>) {
        let table = resolve_param_table(assets).expect("param.tbl");
        let raw = assets.read_path(&table.base).expect("BASE 可读");
        let rat = fmt_rat::Rat::parse(&raw).expect("BASE 可解析");
        let names = rt_rat_scene::collect_textures(&rat);
        let sizes = real_texture_table(&rat, assets);
        let (prm, _) = crate::modes::collect_prms(assets, &names);
        let scene =
            rat_layer::scene_like_gpu_without_upload(rat.clone(), sizes, prm, &table.base);
        (rat, scene, names)
    }

    /// 把无 GPU 的 `RatScene` 推到静止帧（`effect_tick = fade_in = 23`，`loop_tick = 23`）。
    fn advance_base_to_rest(scene: &mut RatScene) {
        for _ in 0..200 {
            if scene.is_frozen() {
                break;
            }
            scene.advance(16);
        }
        assert!(scene.is_frozen(), "BASE 必须在 fade_in 冻结");
        assert_eq!(scene.effect_tick(), 23, "psscr00 的 fade_in = 23");
        assert_eq!(scene.loop_tick(), scene.effect_tick(), "同一帧起跑，loop 播放头同样是 23");
    }

    /// ① 真 `psscr00.rat` 在静止帧（t=23）的 20 个可见 sprite，按数组序是
    /// `…psbtn00(关闭) → pseff00 → pseff02(鲸之报) → pseff03(顶遮罩) → … → pseff05(底遮罩)…`
    /// —— 标题、关闭按钮、五个面板都被后画的暗色遮罩盖住（18:10 release 截图）。
    /// 共享层 `RatScene::sprites()`（= `plan_frame_dual_with_prm` 按资源头 priority 稳定排序）
    /// 必须直接给出贴图头 priority 升序：
    /// `psbase → pseff04 → pseff03 → pseff05 → pseff06×8 → pseff02 → pseff00
    /// → psfbase2..6 → psbtn00`（20 个），且不增不减。
    ///
    /// `docs/152`：`docs/149` 时排序是 `param_win.rs` 本地的 `order_base_sprites` workaround，
    /// 现已移进共享层（`TextureTable` 带 priority + `plan_frame_dual_with_prm` 排序），
    /// 本测试改为对**共享路径的 `scene.sprites()`** 做同样的独立断言；闭包形态
    /// `plan_quads_dual_with_prm` 仍是数组序，用它复现旧 bug 指纹。
    #[test]
    fn real_psscr00_children_follow_texture_header_priority_not_array_order() {
        let Ok(assets) = Assets::open_default() else {
            eprintln!("[docs/149] 没有真资产，跳过");
            return;
        };
        let (rat, mut scene, names) = real_base_scene(&assets);
        advance_base_to_rest(&mut scene);
        let id_of = |name: &str| -> u32 {
            let idx = names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
                .unwrap_or_else(|| panic!("{name} 必须在 collect_textures 里"));
            1000 + idx as u32
        };
        let header_prio = |name: &str| -> u32 {
            let raw = assets.read_path(name).expect("贴图可读");
            fmt_image::Header::parse(&raw).expect("贴图头可解析").priority
        };
        // 头 priority 就是原版子 CGMan 的排序键（CGTexObj::Load：obj+0x0C = 头 dword[2]）。
        assert_eq!(header_prio("psbase.tbm"), 0xC000);
        assert_eq!(header_prio("pseff04.tbm"), 0xC001);
        assert_eq!(header_prio("pseff03.t32"), 0xC002);
        assert_eq!(header_prio("pseff05.t32"), 0xC002);
        assert_eq!(header_prio("pseff06.t32"), 0xC004);
        assert_eq!(header_prio("pseff02.t32"), 0xC008);
        assert_eq!(header_prio("pseff00.tbm"), 0xC010);
        assert_eq!(header_prio("psfbase3.t32"), 0xC100);
        assert_eq!(header_prio("psbtn00.t32"), 0xC111);

        // 数组序（闭包形态 `plan_quads_dual_with_prm` 不知道 priority ⇒ 不排序）：
        // 关闭按钮/标题在遮罩 pseff03/pseff05 之前 → 被盖（旧 bug 指纹）。
        let table_for_order = real_texture_table(&rat, &assets);
        let (prm_for_order, _) = crate::modes::collect_prms(&assets, &names);
        let names_for_order = rt_rat_scene::collect_textures(&rat);
        let array_quads = rt_rat_scene::plan_quads_dual_with_prm(
            &rat,
            scene.effect_tick(),
            scene.loop_tick(),
            |n| table_for_order.size_of(n),
            |n| prm_for_order.get(n),
        );
        let raw_ids: Vec<u32> = array_quads
            .iter()
            .filter(|q| q.visible)
            .map(|q| {
                let name = &names_for_order[q.texture];
                1000 + names
                    .iter()
                    .position(|n| n.eq_ignore_ascii_case(name))
                    .expect("数组序的名字在 names 里")
                    as u32
            })
            .collect();
        assert_eq!(raw_ids.len(), 20, "数组序下同样 20 个可见对象");
        let raw_pos = |id: u32| raw_ids.iter().position(|&x| x == id).expect("在数组序里");
        assert!(
            raw_pos(id_of("psbtn00.t32")) < raw_pos(id_of("pseff05.t32")),
            "数组序：关闭按钮 obj6 在 pseff05 obj12 之前（被底遮罩盖住）"
        );
        assert!(
            raw_pos(id_of("pseff02.t32")) < raw_pos(id_of("pseff03.t32")),
            "数组序：标题 obj9 在 pseff03 obj10 之前（被顶遮罩盖住）"
        );

        // 共享层输出（不再有本地重排）：`RatScene::sprites()` 直接就是贴图头 priority 升序。
        assert_eq!(rat.num_objects(), 32, "psscr00 的 32 个对象全部是 T32/TBM");
        let ordered = scene.sprites();
        let got: Vec<String> = ordered
            .iter()
            .map(|s| {
                names[(s.texture.0 - 1000) as usize]
                    .rsplit_once('.')
                    .map(|(stem, _)| stem.to_ascii_lowercase())
                    .expect("有扩展名")
            })
            .collect();
        let mut want: Vec<String> = vec!["psbase".into(), "pseff04".into()];
        want.push("pseff03".into());
        want.push("pseff05".into());
        for _ in 0..8 {
            want.push("pseff06".into()); // obj14..18 + obj29..31（loop_tick=23 时 α=0xC8）
        }
        want.push("pseff02".into());
        want.push("pseff00".into());
        for i in 2..=6 {
            want.push(format!("psfbase{i}"));
        }
        want.push("psbtn00".into());
        assert_eq!(want.len(), 20, "静止帧可见 sprite 数");
        assert_eq!(got, want, "BASE 子对象必须按贴图头 priority 升序（同值稳定保持数组序）");
        assert_eq!(ordered.len(), raw_ids.len(), "排序不增不减");
        let mut sorted_ids: Vec<u32> = raw_ids.clone();
        sorted_ids.sort_unstable();
        let mut got_ids: Vec<u32> = ordered.iter().map(|s| s.texture.0).collect();
        got_ids.sort_unstable();
        assert_eq!(got_ids, sorted_ids, "同一批句柄，只改次序");
        // 重排后：标题/关闭按钮/五个面板都排在暗色遮罩之后。
        let pos = |name: &str| {
            ordered
                .iter()
                .position(|s| s.texture.0 == id_of(name))
                .unwrap_or_else(|| panic!("{name} 必须可见"))
        };
        for name in [
            "pseff02.t32",
            "psbtn00.t32",
            "psfbase2.t32",
            "psfbase3.t32",
            "psfbase4.t32",
            "psfbase5.t32",
            "psfbase6.t32",
        ] {
            assert!(
                pos(name) > pos("pseff03.t32") && pos(name) > pos("pseff05.t32"),
                "{name} 必须画在顶/底暗色遮罩之后"
            );
        }
        assert_eq!(pos("psbtn00.t32"), ordered.len() - 1, "关闭按钮必须在最上层");
        assert_eq!(pos("psbase.tbm"), 0, "底图必须最先画");
    }

    /// ② `ParamWindow::sprites()`：BASE 段用重排后的次序；FACE / BAR 仍在 BASE 之后
    /// （原版整个 BASE 一个 CGRatObj、priority 49426；FACE/BAR 是 0x20000）。
    #[test]
    fn param_window_sprites_use_priority_ordered_base_then_faces_then_bars() {
        let Ok(assets) = Assets::open_default() else {
            eprintln!("[docs/149] 没有真资产，跳过");
            return;
        };
        let table = resolve_param_table(&assets).expect("param.tbl");
        let (base_rat, mut base_scene, names) = real_base_scene(&assets);
        advance_base_to_rest(&mut base_scene);
        // 共享层已按资源头 priority 排好（`docs/152`）：直接取 `RatScene::sprites()`。
        let ordered_base: Vec<u32> = base_scene.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(ordered_base.len(), 20);
        let title_id = 1000
            + names
                .iter()
                .position(|n| n.eq_ignore_ascii_case("pseff02.t32"))
                .expect("标题贴图") as u32;
        assert!(ordered_base.contains(&title_id), "重排后标题在 BASE 段内且可见");

        // 一张真 FACE（`Psf03_02.rat`：兰花）/ 无 GPU 假句柄（它自己的句柄也从 1000 起，不影响比较）。
        let face_name = format!("Psf{:02}_{:02}.rat", table.params[1], 2);
        let face_raw = assets.read_path(&face_name).expect("FACE 可读");
        let face_rat = fmt_rat::Rat::parse(&face_raw).expect("FACE 可解析");
        let face_sizes = real_texture_table(&face_rat, &assets);
        let mut face_scene = rat_layer::scene_like_gpu_without_upload(
            face_rat,
            face_sizes,
            rt_rat_scene::PrmTable::new(),
            &face_name,
        );
        advance_base_to_rest(&mut face_scene);
        let face_ids: Vec<u32> = face_scene.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(face_ids.len(), 1, "FACE 在 fade_in=23 静止帧有 1 个 225×177 的 sprite");

        let mut win = ParamWindow::new(
            [table.base.clone(), table.base2.clone()],
            [base_rat.clone(), base_rat.clone()],
        );
        win.scenes = [Some(base_scene), None];
        win.details_loaded = true;
        win.faces = vec![Some(face_scene)];
        let plan = build_plan(&table, &[rec(0, 55, 60)]);
        assert_eq!(plan.bars.len(), 10, "角色 0 十颗");
        win.bars = plan
            .bars
            .iter()
            .enumerate()
            .map(|(j, b)| {
                let mut tile = BarTile::new(b, (row_x(j), 335), (7, 6), TextureId(7000 + j as u32));
                // Armed 那一帧 `sub_414090(this,1)` 已签发 SetEffect(1)：清隐藏位才产出 sprite。
                tile.start_fade_in();
                tile
            })
            .collect();

        let full: Vec<u32> = win.sprites().iter().map(|s| s.texture.0).collect();
        let base_len = ordered_base.len();
        assert_eq!(&full[..base_len], ordered_base.as_slice(), "BASE 段 = 头 priority 升序");
        assert_eq!(
            &full[base_len..base_len + face_ids.len()],
            face_ids.as_slice(),
            "FACE 紧接在整个 BASE 之后（同一 priority 0x20000 组里先 FACE）"
        );
        let bar_start = base_len + face_ids.len();
        assert!(
            full[bar_start..].iter().all(|&id| (7000..7010).contains(&id)),
            "BAR 句柄 7000..7009 排在最后"
        );
        assert_eq!(full.len(), base_len + face_ids.len() + 10, "BASE + FACE + 10 BAR");
        // 标题在 BASE 段里、且在暗色遮罩之后；FACE 不改变 BASE 段的相对次序。
        let title_pos = full.iter().position(|&id| id == title_id).expect("标题可见");
        assert!(title_pos < base_len, "标题在 BASE 段内");
    }

    fn row_x(k: usize) -> i32 {
        302 + 7 * k as i32
    }

    /// ③ 兜底（`docs/152` 取代 `docs/149` 的本地 workaround 测试）：
    /// 表里**没登记 priority**（旧 `TextureTable::insert` 填法）或头 priority **全 0** 时，
    /// 共享层 `RatScene::sprites()` 严格退回 `.rat` 对象数组序；登记了真实头 priority 后
    /// 同一张 `.rat` 改按 priority 升序（与数组序相反）——同一条共享路径，不猜、不跳着排。
    #[test]
    fn shared_priority_sort_falls_back_to_array_order_when_headers_have_no_priority() {
        let Ok(assets) = Assets::open_default() else {
            eprintln!("[docs/152] 没有真资产，跳过");
            return;
        };
        // 三个真实贴图、故意按「priority 倒序」放进 .rat：数组序 ≠ 头 priority 序。
        // 实测：psbtn00=0xC111 > pseff02=0xC008 > psbase=0xC000。
        let synthetic = crate::modes::minimal::synthetic_rat(
            &["psbtn00.t32", "pseff02.t32", "psbase.tbm"],
            10,
            2,
            4,
        );
        let header = |name: &str| -> fmt_image::Header {
            let raw = assets.read_path(name).expect("贴图可读");
            fmt_image::Header::parse(&raw).expect("贴图头可解析")
        };
        let h0 = header("psbtn00.t32");
        let h1 = header("pseff02.t32");
        let h2 = header("psbase.tbm");
        assert!(
            h0.priority > h1.priority && h1.priority > h2.priority,
            "前提：数组序 = 头 priority 降序（{:#X} > {:#X} > {:#X}）",
            h0.priority,
            h1.priority,
            h2.priority
        );

        // (a) 旧填法：只 `insert` 尺寸，不登记 priority（= 未知 → 0）⇒ 数组序。
        let mut unknown = TextureTable::new();
        unknown.insert("psbtn00.t32", h0.width, h0.height);
        unknown.insert("pseff02.t32", h1.width, h1.height);
        unknown.insert("psbase.tbm", h2.width, h2.height);
        let mut scene_unknown = rat_layer::scene_like_gpu_without_upload(
            synthetic.clone(),
            unknown,
            rt_rat_scene::PrmTable::new(),
            "synthetic",
        );
        advance_synthetic_to_rest(&mut scene_unknown);
        let got_unknown: Vec<u32> = scene_unknown.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(
            got_unknown,
            vec![1000, 1001, 1002],
            "未登记 priority ⇒ 按 0 ⇒ 对象数组序（句柄 1000+i 与 collect_textures 同下标）"
        );

        // (b) 头 priority 全 0（合法头值，不是未知）⇒ 同值 tie ⇒ 也退回数组序。
        let mut zeros = TextureTable::new();
        zeros.insert_with_priority("psbtn00.t32", h0.width, h0.height, 0);
        zeros.insert_with_priority("pseff02.t32", h1.width, h1.height, 0);
        zeros.insert_with_priority("psbase.tbm", h2.width, h2.height, 0);
        let mut scene_zeros = rat_layer::scene_like_gpu_without_upload(
            synthetic.clone(),
            zeros,
            rt_rat_scene::PrmTable::new(),
            "synthetic",
        );
        advance_synthetic_to_rest(&mut scene_zeros);
        let got_zeros: Vec<u32> = scene_zeros.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(got_zeros, vec![1000, 1001, 1002], "头 priority 全 0 ⇒ 同值 tie ⇒ 数组序");

        // (c) 登记真实头 priority ⇒ 升序（数组序的反序）。
        let mut real = TextureTable::new();
        real.insert_with_priority("psbtn00.t32", h0.width, h0.height, h0.priority);
        real.insert_with_priority("pseff02.t32", h1.width, h1.height, h1.priority);
        real.insert_with_priority("psbase.tbm", h2.width, h2.height, h2.priority);
        let mut scene_real = rat_layer::scene_like_gpu_without_upload(
            synthetic.clone(),
            real,
            rt_rat_scene::PrmTable::new(),
            "synthetic",
        );
        advance_synthetic_to_rest(&mut scene_real);
        let got_real: Vec<u32> = scene_real.sprites().iter().map(|s| s.texture.0).collect();
        assert_eq!(
            got_real,
            vec![1002, 1001, 1000],
            "psbase(0xC000,obj2) → pseff02(0xC008,obj1) → psbtn00(0xC111,obj0)：头 priority 升序"
        );
    }

    /// 把无 GPU 的合成 `RatScene` 推到淡入冻结（`synthetic_rat` 的 fade_in=2）。
    fn advance_synthetic_to_rest(scene: &mut RatScene) {
        for _ in 0..200 {
            if scene.is_frozen() {
                return;
            }
            scene.advance(16);
        }
        panic!("合成 RatScene 必须在 fade_in 冻结");
    }

    /// ④ 结构守卫（`docs/152`）：参数窗**不再**持有 BASE 子对象 priority 表 / 本地重排
    /// workaround —— `ParamWindow::sprites()` 直接调用共享 `RatScene::sprites()`（已按资源头
    /// priority 排序）。重新引入局部 workaround ⇒ 本测试红。
    #[test]
    fn param_window_sprites_delegate_to_shared_rat_scene_without_a_local_reorder() {
        let src = include_str!("param_win.rs");
        // 只切到 `mod tests` 之前（生产段里还有 `#[cfg(test)] pub(crate) fn plan()` 这类小项，
        // 按 `#[cfg(test)]` 切会把 ensure_loaded/sprites 也切掉 —— 那会让本守卫变成假绿）。
        let production = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("有生产段");
        assert!(
            !production.contains("base_order"),
            "ParamWindow 不得再有本地 BASE priority 表（workaround 已移除，docs/152）"
        );
        assert!(
            !production.contains("order_base_sprites") && !production.contains("BaseLayerOrder"),
            "不得再有 order_base_sprites / BaseLayerOrder 局部重排（排序在共享层）"
        );
        assert!(
            production.contains("out.extend(scene.sprites());"),
            "sprites() 必须直接委托共享 RatScene::sprites()（它按资源头 priority 排序）"
        );
    }

    /// docs/154：50 颗 BAR 小图（`pspmb%d_%d.t32`，7×6）的纯解码一半走解码 LRU。
    /// 注入独立缓存验证：同一颗第二次命中同一 `Arc`、miss 不增；origin/尺寸仍取自头。
    #[test]
    fn real_bar_decode_hits_tex_cache_and_keeps_origin_size() {
        let Ok(assets) = Assets::open_default() else { return };
        let table = resolve_param_table(&assets).expect("param.tbl");
        let name = table.bar_name(0, 0).expect("BAR 名");
        let plan = BarPlan {
            name: name.clone(),
            char_index: 0,
            k: 0,
            fade_in_ms: 50,
        };
        let mut cache = crate::tex_cache::DecodedTextureCache::with_defaults();
        let a = decode_bar_in(&mut cache, &assets, &plan).expect("BAR 应能解码");
        let s1 = cache.stats();
        assert_eq!((s1.misses, s1.hits, s1.entries), (1, 0, 1), "首次必须真解码一次");
        let b = decode_bar_in(&mut cache, &assets, &plan).expect("BAR again");
        let s2 = cache.stats();
        assert!(
            std::sync::Arc::ptr_eq(&a, &b),
            "{name} 第二次必须命中缓存（同一个 Arc，不再 read+decode）"
        );
        assert_eq!(s2.misses, s1.misses, "第二次不得再 miss");
        assert_eq!(s2.hits, s1.hits + 1);
        assert_eq!((a.width, a.height), (7, 6), "pspmb 小图 7×6");
        assert_eq!(a.origin, (302, 335), "origin 仍来自 T32 头 +0x0C/+0x10（首颗）");
        assert_eq!((a.width, a.height), (a.surface.width, a.surface.height));
        assert!(
            a.surface.pixels.chunks_exact(4).any(|p| p[3] != 0),
            "解码出的像素应有非零 alpha"
        );
    }
}
