//! M2 真实战斗规则第一版：0x1002 光束武器伤害切片（docs/191）。
//!
//! 本模块只承载**已从伪 C 核实**的纯规则/数据映射，场景调度仍在 `scene.rs`：
//!
//! - 伤害：`sub_457CA0` 命中分支（伪 C 61680-61814 / 61795-61814）：
//!   `raw = (att.sp_ratio+1) * base[slot] * att.attack - (tgt.sp_ratio+1) * tgt.defense * tgt.armor`
//!   （double 计算；`raw > 0` 时 `(__int64)raw` 向零截断；HP 减去伤害，`hp <= damage` 置 0）。
//! - `base[0]=20000`（SPAPARAM `PARAMS #250` → `Q+752`）、`base[1]=50000`（`#251` → `Q+756`）。
//!   `sub_451E30` 开火只置 `unit+1852`（槽 0）→ 第一版只用槽 0。
//! - `Q` 是 `sub_440FA0` 用 `SPAPARAM.tbl` 的 `PARAMS` 段构造的 2812 B 对象：
//!   `Q+312=#210`（4000 远界）、`Q+316=#211`（1000 近界）、`Q+320=#212°→rad`、
//!   `Q+324=#213`（800 开火燃料）、`Q+760=#280`（3000，仅保存）、`Q+764=#281*0.001`（1.0s）。
//! - `att.attack` = `unit+988` = UN 块 `+76` = 机师块 `+76` = PA/PE `#13`；
//!   `tgt.defense` = `unit+980` = 机师块 `+68` = PA/PE `#11`；
//!   `tgt.armor` = `unit+948` = UN 块 `+144` = UN `#133`（`sub_448990` case 0xA）。
//! - `sp_ratio` = `unit+564`：`SP==100 ? 1.0 : SP*0.01*机师 #3`；开火消耗 100：
//!   `SP>100` 时 `SP-=100` 且按上式重算倍率；`SP<=100` 时 `SP=0` 且倍率保持（`sub_451E30`）。
//!
//! **第二轮已接：机师 `#14` 成长合并**（docs/192）：`g=#14-1`（`#14=0` 不合并）；取当前存档
//! 6×48B trailer 记录 `records[g]` 的 `dword7→a5(clamp -2..2)`、`dword1→a6(clamp 0..20)`；
//! `#11/#13` 合并 `clamp01(0.5*(base + a6*0.01f32 + TABLE_A[a5+2]))`，`TABLE_A=[-0.8,-0.4,0,0.4,0.8]`。
//! `CombatStats::new` 无存档上下文时按新档零记录（a5=a6=0）合并；真实 ADV 对局由
//! `apply_save_growth` 用 `AdvDriver::save_mirror().trailer_records` 覆盖。
//!
//! **第二轮已接**：`sub_4520C0` 开火持续窗口（`>Q+764`=1.0s）与第二笔燃料 800（docs/192）。
//! **第三轮已接（docs/193）**：`sub_457CA0` 命中门控 `this+348 > 0.05 && >= Q+760*0.001(3.0s)`
//! —— 开火当帧只记发射与预计伤害，按累计飞行时间到点命中一次（无真实光束对象/轨迹/特效）。
//! **第四轮已接（docs/199/200）**：0x1002 的槽 1（`1856→457890 启动 1888`，`>1.0s` 后置请求；
//! 每槽各自累计飞行 3.0s，槽 1 用 `Q+756`(#251=50000) 基数结算；无真实子对象/轨迹/特效）。
//!
//! **已知边界（不是 1:1）**：
//! - 射界角 `Q+320`、目标提前量、朝向未接；飞行仅计时器，无子对象生成/重索敌/轨迹/特效。
//! - 槽 1 仅计时器+真实伤害：未建真实光束子对象；目标重取沿用调用方当前最近存活敌人
//!   （近似 `sub_484A40` 重取，未复刻其独立目标句柄/换目标算法）；启动比原版约晚一帧的细节见 docs/200。
//! - SP 回充与再次开火未接（`sub_48DCF0` 每 0.1s 回充、`sub_482B70` 的 `+1400==3`→`+1160=1` 等）；
//!   `beam_shots==0` 单发上限是切片限制。`sub_451E30` 没有 SP≥100/燃料足门槛（SP≤100 仍开火：
//!   SP→0、倍率保持；燃料钳 0），两笔燃料各 800 已接。
//! - `sub_457CA0` 扣血前三标志位门控（`ctx+8852`、目标 `+1440 & 0x20`、目标 `+1180`）与写最后
//!   攻击者句柄（`tgt+1512/1516`）未接入；`tgt+540` 之外的两处累计伤害字段未接。
//! - 仅本轮核实的 `UN1002` 走本模块；其余单位仍是 M1 占位（logs 标 `[M1占位]`）。

use fmt_slg::{PilotDef, SpaParamTable};

/// SPAPARAM 里与 0x1002 光束相关的 PC 参数（`PARAMS` 段）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpaCombatParams {
    /// `Q+752` ← `#250`（槽 0 伤害基数；mp 真值 20000）。
    pub base_slot0: f32,
    /// `Q+756` ← `#251`（槽 1 伤害基数；真值 50000；第一版未使用）。
    pub base_slot1: f32,
    /// `Q+312` ← `#210`（远界；真值 4000）。
    pub max_range: f64,
    /// `Q+316` ← `#211`（近界；真值 1000）。
    pub min_range: f64,
    /// `Q+320` ← `#212`（度 → 弧度；真值 15°）。
    pub aim_angle_rad: f64,
    /// `Q+324` ← `#213`（开火燃料；真值 800）。
    pub fuel_cost: i64,
    /// `Q+760` ← `#280`（真值 3000；`sub_457CA0` 命中门控用 `Q+760*0.001` = 3.0s 最小飞行时间）。
    pub q760: f64,
    /// `Q+764` ← `#281 * 0.001`（真值 1.0s）。
    pub fire_window_sec: f64,
}

impl SpaCombatParams {
    /// 从真实 `SPAPARAM.tbl` 取 0x1002 参数。缺键/非数值 → `Err`（不静默兜底）。
    pub(crate) fn from_spaparam(t: &SpaParamTable) -> Result<Self, String> {
        let need_f32 = |key: u32| -> Result<f32, String> {
            t.get_f32(key)
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("SPAPARAM PARAMS #{key} 缺失或非数值"))
        };
        let need_i32 = |key: u32| -> Result<i32, String> {
            t.get_i32(key)
                .ok_or_else(|| format!("SPAPARAM PARAMS #{key} 缺失或非整数"))
        };
        let deg = need_f32(212)?;
        Ok(Self {
            base_slot0: need_f32(250)?,
            base_slot1: need_f32(251)?,
            max_range: need_f32(210)? as f64,
            min_range: need_f32(211)? as f64,
            aim_angle_rad: (deg as f64) * 0.017453292,
            fuel_cost: need_i32(213)? as i64,
            q760: need_f32(280)? as f64,
            fire_window_sec: (need_f32(281)? as f64) * 0.001,
        })
    }

    pub(crate) fn damage_base(&self, slot: usize) -> f32 {
        match slot {
            0 => self.base_slot0,
            1 => self.base_slot1,
            _ => 0.0,
        }
    }
}

/// 战斗机师战斗系数（PA/PE 原始基础值；成长合并未接入，见模块注释）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PilotCombat {
    /// `pilot+40` ← PA/PE `#4`（开局 SP 整数）。
    pub initial_sp: i64,
    /// `pilot+36` ← PA/PE `#3`（SP 倍率上限 f32）。
    pub sp_max_ratio: f32,
    /// `pilot+76` ← PA/PE `#13`（→ `unit+988`，攻击系数）。
    pub attack: f32,
    /// `pilot+68` ← PA/PE `#11`（→ `unit+980`，防御系数）。
    pub defense: f32,
    /// `pilot` 成长合并索引 `g = #14>0 ? #14-1 : -1`（`sub_44B2B0` 51922-51927）。
    pub growth_g: i32,
    /// PA/PE `#5` → `unit+960`（`sub_47A6C0`：`unit+960 = pilot+44`）。**不参与成长合并**
    /// （`sub_44B2B0` 51940-51945 直接 `atof`）。
    pub pilot5: f32,
    /// PA/PE `#6` → `unit+964`（`unit+964 = pilot+48`）。**不参与成长合并**。
    /// docs/232：4751E0 伤害乘区 `((E+72?A+964:0)+1)` 用的就是它；PI1002 真值 **0.50**。
    pub pilot6: f32,
    /// PA/PE `#7` → `unit+968`（`unit+968 = pilot+52`；参与成长合并）。
    pub pilot7: f32,
}

impl PilotCombat {
    /// 从真实机师段读原始基础值；缺键 → `None`（该单位不进入真实切片）。
    pub(crate) fn from_pilot(p: &PilotDef) -> Option<Self> {
        let g_raw = p.f32(14).unwrap_or(0.0) as i64;
        Some(Self {
            // PE 表 #4 是 "0.00"（带小数点）：原版 CIdxRead::GetIntFromIdx 按 atoi 取 0，
            // fmt-slg 的严格 i32() 会拒绝，故按 f32 读再截断（PA 的 "100" 同样得 100）。
            initial_sp: p.f32(4)? as i64,
            sp_max_ratio: p.f32(3)?,
            attack: p.f32(13)?,
            defense: p.f32(11)?,
            growth_g: if g_raw > 0 { (g_raw - 1) as i32 } else { -1 },
            pilot5: p.f32(5)?,
            pilot6: p.f32(6)?,
            pilot7: p.f32(7)?,
        })
    }

    /// `unit+564` 初值/重算：`SP==100 ? 1.0 : SP*0.01*#3`（f32 存储）。
    pub(crate) fn sp_ratio(sp: i64, sp_max_ratio: f32) -> f32 {
        if sp == 100 {
            1.0
        } else {
            (sp_max_ratio as f64 * (sp as f64) * 0.0099999998) as f32
        }
    }
}

/// 成长偏移表 A（`sub_44B2B0` 0x44B4E7 起的 5 项 float32；伪 C 只列了后 3 项）：
/// `a5 ∈ [-2,2]` → `[-0.8,-0.4,0.0,0.4,0.8]`。
pub(crate) const GROWTH_TABLE_A: [f64; 5] = [-0.8, -0.4, 0.0, 0.4, 0.8];

/// 读当前存档 6×48B trailer 记录中 `g` 对应的成长轴：`a5=clamp(dword7,-2,2)`、
/// `a6=clamp(dword1,0,20)`（`slg::Init` 伪 C 17887-17981；`sub_44B2B0` 51959）。
/// `g<0`（`#14=0` 不合并）或 `g>=5`（Init 只填前 5 条）→ `(0,0)`。
pub(crate) fn growth_axes(records: &[[u8; 48]; 6], g: i32) -> (i32, i32) {
    if g < 0 || g >= 5 {
        return (0, 0);
    }
    let r = &records[g as usize];
    let d1 = i32::from_le_bytes([r[4], r[5], r[6], r[7]]);
    let d7 = i32::from_le_bytes([r[28], r[29], r[30], r[31]]);
    (d7.clamp(-2, 2), d1.clamp(0, 20))
}

/// `sub_44B2B0` 对 `#7/#10/#11/#12/#13` 的成长合并：
/// `clamp01(0.5 * (base + (double)a6 * 0.01f32 + TABLE_A[a5+2]))`；NaN → 0。
pub(crate) fn merge_pilot_coeff(base: f32, a5: i32, a6: i32) -> f32 {
    let t = GROWTH_TABLE_A[(a5.clamp(-2, 2) + 2) as usize];
    let v = 0.5 * (f64::from(base) + f64::from(a6) * 0.009999999776482582 + t);
    if v.is_nan() || v < 0.0 {
        0.0
    } else if v > 1.0 {
        1.0
    } else {
        v as f32
    }
}

/// 一个单位的真实战斗数值快照（只含已核实字段）。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CombatStats {
    /// `unit+556` 当前 SP。
    pub sp: i64,
    /// `unit+560` ← 机师 `#3`。
    pub sp_max_ratio: f32,
    /// `unit+564` 当前倍率。
    pub sp_ratio: f32,
    /// `unit+988` 攻击系数。
    pub attack: f32,
    /// `unit+980` 防御系数。
    pub defense: f32,
    /// `/14` 合并前 PA/PE 原始基础值（`#13/#11`）。
    pub attack_base: f32,
    pub defense_base: f32,
    /// 成长合并索引（`-1` = 不合并）。
    pub growth_g: i32,
    /// `unit+948` = UN `#133` 防壁/装甲整数。
    pub armor: i64,
    /// `unit+960` ← 机师 `#5` 原值（不成长合并；`478A80` 的 v17 = A+968 + A+960 + A+564 用）。
    pub a960: f32,
    /// `unit+964` ← 机师 `#6` 原值（不成长合并；`4751E0` 的 `A+964` 乘区源；PI1002=0.50）。
    pub a964: f32,
    /// `unit+968` ← 机师 `#7`（成长合并后；`478A80` 的 v17 用）。
    pub a968: f32,
    /// `#7` 合并前原始值（`apply_save_growth` 重算用）。
    pub a968_base: f32,
    /// `unit+952` ← UN `#134`（`atof`，float；`sub_448990` 51271-51273；`4751E0` 的 v53 系数源）。
    /// MU201（UN2107）真值 **1.00** → v53 恒 1.0（与 `ctx+13292` 无关）。
    pub t952: f32,
    /// 0x1002 已开火次数（第一版：开火消耗 SP 后未接回充，通常只开火 1 次）。
    pub beam_shots: u32,
    /// 0x1002 开火持续阶段累计时间（`unit+1776` 的切片；`sub_4520C0` 每帧 `+= dt`）。
    pub beam_elapsed: f32,
    /// 开火持续阶段是否已越过 `Q+764` 并结算第二笔燃料（`sub_4520C0` 结束分支）。
    pub beam_window_closed: bool,
    /// 0x1002 光束飞行累计时间（切片近似 `sub_457CA0` 的 `this+348`；无真实光束对象/轨迹）。
    pub beam_flight: f32,
    /// 0x1002 槽 0 是否已到 `Q+760*0.001` 并在命中门控处结算（`sub_457CA0` 进入 `sub_458C30` 收尾）。
    pub beam_hit_done: bool,
    /// 0x1002 槽 1 请求（`unit+1856=1`；`sub_4520C0` 开火持续 >Q+764 后置位，docs/199）。
    pub beam_slot1_requested: bool,
    /// 0x1002 槽 1 已由 `sub_457890` 启动（`unit+1888=1`、`obj+348=0`、`obj+624=sub_457CA0`）。
    pub beam_slot1_started: bool,
    /// 0x1002 槽 1 光束飞行累计时间（近似槽 1 子对象 `this+348`）。
    pub beam_slot1_flight: f32,
    /// 0x1002 槽 1 是否已到 `Q+760*0.001` 并在命中门控处结算。
    pub beam_slot1_hit_done: bool,
    /// 0x1002 开火当帧锁定的目标 `mu_id`（可视光束的结束点/命中闪光位置；不参与规则）。
    pub beam_target_mu: Option<String>,
    /// 0x1002 槽 0 命中发生时的 `battle_elapsed`（命中闪光寿命计时用；`None`=未命中）。
    pub beam_hit_at: Option<f32>,
    /// 0x1002 槽 1 命中发生时的 `battle_elapsed`。
    pub beam_slot1_hit_at: Option<f32>,
    /// 仅可视（docs/224）：真实 0x1002 槽 0/1 命中把目标 `alive` 从 true 打到 false 的
    /// `battle_elapsed`。只在 `step_beam_unit` 的 `killed` 分支写入一次；不参与伤害/HP/计时/规则。
    pub kill_fx_at: Option<f32>,
    /// 上述击毁瞬间的目标 `mu_id`（目标已阵亡仍用于查 3D 实例位置播二次爆炸）。
    pub kill_fx_target_mu: Option<String>,
}

impl CombatStats {
    pub(crate) fn new(pilot: &PilotCombat, armor: i64, t952: f32) -> Self {
        // 新档/无存档上下文：records[1] 的 dword1=dword7=0 → a5=0,a6=0（tableA[0]=0.0）。
        // 真实对局由 `apply_save_growth` 用 SaveMirror 的 6×48B 记录覆盖。
        let (attack, defense) = if pilot.growth_g >= 0 {
            (
                merge_pilot_coeff(pilot.attack, 0, 0),
                merge_pilot_coeff(pilot.defense, 0, 0),
            )
        } else {
            (pilot.attack, pilot.defense)
        };
        let a968 = if pilot.growth_g >= 0 {
            merge_pilot_coeff(pilot.pilot7, 0, 0)
        } else {
            pilot.pilot7
        };
        Self {
            sp: pilot.initial_sp,
            sp_max_ratio: pilot.sp_max_ratio,
            sp_ratio: PilotCombat::sp_ratio(pilot.initial_sp, pilot.sp_max_ratio),
            attack,
            defense,
            attack_base: pilot.attack,
            defense_base: pilot.defense,
            growth_g: pilot.growth_g,
            armor,
            a960: pilot.pilot5,
            a964: pilot.pilot6,
            a968,
            a968_base: pilot.pilot7,
            t952,
            beam_shots: 0,
            beam_elapsed: 0.0,
            beam_window_closed: false,
            beam_flight: 0.0,
            beam_hit_done: false,
            beam_slot1_requested: false,
            beam_slot1_started: false,
            beam_slot1_flight: 0.0,
            beam_slot1_hit_done: false,
            beam_target_mu: None,
            beam_hit_at: None,
            beam_slot1_hit_at: None,
            kill_fx_at: None,
            kill_fx_target_mu: None,
        }
    }

    /// 用当前存档的 6×48B trailer 记录重算成长合并后的攻/防系数（`g<0` 保持基值）。
    pub(crate) fn apply_save_growth(&mut self, records: &[[u8; 48]; 6]) {
        if self.growth_g < 0 {
            return;
        }
        let (a5, a6) = growth_axes(records, self.growth_g);
        self.attack = merge_pilot_coeff(self.attack_base, a5, a6);
        self.defense = merge_pilot_coeff(self.defense_base, a5, a6);
        self.a968 = merge_pilot_coeff(self.a968_base, a5, a6);
    }

    /// `sub_451E30` 开火消耗：先扣 100 SP（`SP<=100 → 0`），`SP>100` 才重算倍率。
    pub(crate) fn consume_fire_sp(&mut self) {
        if self.sp > 100 {
            self.sp -= 100;
            self.sp_ratio = PilotCombat::sp_ratio(self.sp, self.sp_max_ratio);
        } else {
            self.sp = 0;
        }
    }

    /// 0x1002 开火门控（`sub_451E30` 距离条件 `Q+316 < d < Q+312`，严格不等）。
    /// 尚未接入 `Q+320` 射界角与目标提前量；命中时机另由 `beam_flight >= Q+760*0.001` 门控。
    pub(crate) fn in_beam_range(&self, distance: f32, params: &SpaCombatParams) -> bool {
        let d = distance as f64;
        d > params.min_range && d < params.max_range
    }

    /// 仅可视：记录「真实 0x1002 命中导致目标死亡」的击毁瞬间（一次，不覆盖已有记录）。
    /// 调用点只允许在 `step_beam_unit` 的 `killed` 分支；M1 占位击毁/debug 收尾夹具不调用。
    pub(crate) fn mark_kill_fx(&mut self, target_mu: &str, at: f32) {
        if self.kill_fx_at.is_none() && at.is_finite() {
            self.kill_fx_at = Some(at);
            self.kill_fx_target_mu = Some(target_mu.to_owned());
        }
    }
}

/// `sub_457CA0` 伤害公式（double 运算，f32 操作数先拓宽）。返回值未截断。
pub(crate) fn beam_damage_raw(
    attacker: &CombatStats,
    target: &CombatStats,
    base: f32,
) -> f64 {
    let att = (f64::from(attacker.sp_ratio) + 1.0)
        * f64::from(base)
        * f64::from(attacker.attack);
    let tgt = (f64::from(target.sp_ratio) + 1.0)
        * f64::from(target.defense)
        * (target.armor as f64);
    att - tgt
}

/// 伤害结算：`raw > 0` 取 `(__int64)raw`（向零截断）；HP 扣减与击坠判定照 `sub_457CA0`。
/// 返回 `(新 HP, 实际扣除, 是否击坠)`；`raw <= 0` 不扣血。
pub(crate) fn apply_beam_damage(hp: i64, raw: f64) -> (i64, i64, bool) {
    if !(raw > 0.0) {
        return (hp, 0, false);
    }
    let dmg = raw as i64; // 向零截断（raw>0 → floor）
    if hp > dmg {
        (hp - dmg, dmg, false)
    } else {
        (0, hp.max(0), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(sp: i64, max: f32, att: f32, def: f32, armor: i64) -> CombatStats {
        let p = PilotCombat {
            initial_sp: sp,
            sp_max_ratio: max,
            attack: att,
            defense: def,
            growth_g: 1,
            pilot5: 0.0,
            pilot6: 0.0,
            pilot7: 0.0,
        };
        CombatStats::new(&p, armor, 1.0)
    }

    #[test]
    fn sp_ratio_matches_sub_451e30_initial_formula() {
        // SP==100 → 1.0；否则 SP*0.01*#3（f32）
        assert_eq!(PilotCombat::sp_ratio(100, 0.4), 1.0);
        assert!((PilotCombat::sp_ratio(50, 0.4) - 0.2).abs() < 1e-6);
        assert_eq!(PilotCombat::sp_ratio(0, 0.4), 0.0);
    }

    #[test]
    fn consume_fire_sp_keeps_ratio_when_sp_le_100() {
        // SP==100：SP→0，倍率保持 1.0（sub_451E30 不重算）
        let mut s = stats(100, 0.4, 0.7, 0.2, 0);
        s.consume_fire_sp();
        assert_eq!(s.sp, 0);
        assert_eq!(s.sp_ratio, 1.0);
        // SP=250 → SP=150 → 重算 150*0.01*0.4=0.6
        let mut s = stats(250, 0.4, 0.7, 0.2, 0);
        s.consume_fire_sp();
        assert_eq!(s.sp, 150);
        assert!((s.sp_ratio - 0.6).abs() < 1e-6);
        // SP=150 → SP=50 → 0.2
        s.consume_fire_sp();
        assert_eq!(s.sp, 50);
        assert!((s.sp_ratio - 0.2).abs() < 1e-6);
        // SP=50 → 0，倍率保持 0.2
        s.consume_fire_sp();
        assert_eq!(s.sp, 0);
        assert!((s.sp_ratio - 0.2).abs() < 1e-6);
    }

    #[test]
    fn damage_formula_mp01_beam_example_slot0() {
        // 槽 0 基数 20000；PI1002 g=1、新档 a5=0/a6=0 → attack=0.35f32、defense=0.10f32。
        // att=(1.0+1)*20000*0.35f32=13999.99976… → 截断 13999；tgt armor=0 → 0。
        let att = stats(100, 0.4, 0.70, 0.5, 100);
        let tgt = stats(0, 0.0, 0.2, 0.2, 0);
        let raw = beam_damage_raw(&att, &tgt, 20000.0);
        assert!(raw > 13999.9 && raw < 14000.0, "raw={raw}");
        assert_eq!(apply_beam_damage(30000, raw), (16001, 13999, false));
    }

    #[test]
    fn damage_formula_slot1_and_target_terms() {
        // 槽 1 基数 50000：att=2*50000*0.35f32=34999.9994…；tgt=(0+1)*0.1f32*100≈10.0000001
        let att = stats(100, 0.4, 0.70, 0.5, 100);
        let tgt = stats(0, 0.0, 0.2, 0.2, 100);
        let raw = beam_damage_raw(&att, &tgt, 50000.0);
        assert!(raw > 34989.9 && raw < 34990.0, "raw={raw}");
        assert_eq!(apply_beam_damage(100000, raw), (65011, 34989, false));
    }

    #[test]
    fn pilot_growth_merge_matches_table_and_save_records() {
        // 新档/零记录：a5=0,a6=0 → 0.5*(base+0+0)；PI1002 #11=0.20/#13=0.70 → 0.10/0.35。
        assert_eq!(merge_pilot_coeff(0.20, 0, 0), 0.10_f32);
        assert_eq!(merge_pilot_coeff(0.70, 0, 0), 0.35_f32);
        // ga08 例（records[1] dword1=4,dword7=1）：a5=1→tableA[3]=0.4、a6=4→0.04。
        let mut rec = [[0u8; 48]; 6];
        rec[1][4..8].copy_from_slice(&4i32.to_le_bytes());
        rec[1][28..32].copy_from_slice(&1i32.to_le_bytes());
        assert_eq!(growth_axes(&rec, 1), (1, 4));
        assert!((merge_pilot_coeff(0.20, 1, 4) - 0.32).abs() < 1e-6);
        assert!((merge_pilot_coeff(0.70, 1, 4) - 0.57).abs() < 1e-6);
        // 无合并 g=-1 / 越界 g>=5 → (0,0)
        assert_eq!(growth_axes(&rec, -1), (0, 0));
        assert_eq!(growth_axes(&rec, 5), (0, 0));
        // 越界记录值被夹：dword7 clamp [-2,2]、dword1 clamp [0,20]
        rec[1][4..8].copy_from_slice(&99i32.to_le_bytes());
        rec[1][28..32].copy_from_slice(&(-9i32).to_le_bytes());
        assert_eq!(growth_axes(&rec, 1), (-2, 20));
        // clamp01 上界：base=1.0 + a6=20(0.2) + tableA 0.8 → 1.0
        assert_eq!(merge_pilot_coeff(1.0, 2, 20), 1.0);
        // CombatStats::apply_save_growth：g>=0 时用记录覆盖；g<0 保持基值。
        let p = PilotCombat {
            initial_sp: 100,
            sp_max_ratio: 0.4,
            attack: 0.70,
            defense: 0.20,
            growth_g: 1,
            pilot5: 0.0,
            pilot6: 0.0,
            pilot7: 0.0,
        };
        let mut s = CombatStats::new(&p, 0, 1.0);
        assert_eq!((s.attack, s.defense), (0.35, 0.10));
        let mut rec2 = [[0u8; 48]; 6];
        rec2[1][4..8].copy_from_slice(&4i32.to_le_bytes());
        rec2[1][28..32].copy_from_slice(&1i32.to_le_bytes());
        s.apply_save_growth(&rec2);
        assert!((s.attack - 0.57).abs() < 1e-6 && (s.defense - 0.32).abs() < 1e-6);
        let p2 = PilotCombat { growth_g: -1, ..p };
        let s2 = CombatStats::new(&p2, 0, 1.0);
        assert_eq!((s2.attack, s2.defense), (0.70, 0.20));
    }

    #[test]
    fn damage_truncates_positive_and_ignores_non_positive() {
        assert_eq!(apply_beam_damage(100, 12.99), (88, 12, false));
        assert_eq!(apply_beam_damage(100, 100.0), (0, 100, true));
        assert_eq!(apply_beam_damage(100, 250.5), (0, 100, true));
        assert_eq!(apply_beam_damage(100, 0.0), (100, 0, false));
        assert_eq!(apply_beam_damage(100, -5.0), (100, 0, false));
        assert_eq!(apply_beam_damage(100, f64::NAN), (100, 0, false));
    }

    #[test]
    fn range_gate_is_strict_open_interval() {
        let p = SpaCombatParams {
            base_slot0: 20000.0,
            base_slot1: 50000.0,
            max_range: 4000.0,
            min_range: 1000.0,
            aim_angle_rad: 15.0 * 0.017453292,
            fuel_cost: 800,
            q760: 3000.0,
            fire_window_sec: 1.0,
        };
        let s = stats(100, 0.4, 0.7, 0.2, 0);
        assert!(!s.in_beam_range(1000.0, &p));
        assert!(s.in_beam_range(1000.01, &p));
        assert!(s.in_beam_range(3999.99, &p));
        assert!(!s.in_beam_range(4000.0, &p));
    }
}
