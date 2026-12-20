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
//! **已知边界（不是 1:1）**：
//! - 机师 `#14` 成长/军衔合并（`sub_44B2B0` 用隐藏数组把基值 `*0.5` 合并）未接入，
//!   `attack/defense` 取 PA/PE 原始基础值 `#13/#11` —— 伤害系数为未成长近似。
//! - 射界角 `Q+320`、目标提前量、光束飞行/命中时刻、连射/冷却、槽 1 尚未接入；
//!   命中在通过距离门控后立即结算（`sub_457CA0` 的实际结算在光束抵达目标帧）。
//! - `sub_451E30` 没有 SP≥100 或燃料足的开火门槛（SP≤100 仍开火：SP→0、倍率保持；
//!   燃料减法钳 0）；第一版用 `beam_shots==0` 单发上限、只扣首笔燃料 800 都是切片限制，
//!   不是原版规则（完整一发还应由 `sub_4520C0` 在持续结束时再扣 800 → 应收 1600）。
//! - `sub_457CA0` 扣血前的三标志位门控（`ctx+8852`、目标 `+1440 & 0x20`、目标 `+1180`）
//!   与写最后攻击者句柄（`tgt+1512/1516`）未接入。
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
    /// `Q+760` ← `#280`（真值 3000；第一版只保存）。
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
}

impl PilotCombat {
    /// 从真实机师段读原始基础值；缺键 → `None`（该单位不进入真实切片）。
    pub(crate) fn from_pilot(p: &PilotDef) -> Option<Self> {
        Some(Self {
            // PE 表 #4 是 "0.00"（带小数点）：原版 CIdxRead::GetIntFromIdx 按 atoi 取 0，
            // fmt-slg 的严格 i32() 会拒绝，故按 f32 读再截断（PA 的 "100" 同样得 100）。
            initial_sp: p.f32(4)? as i64,
            sp_max_ratio: p.f32(3)?,
            attack: p.f32(13)?,
            defense: p.f32(11)?,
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
    /// `unit+948` = UN `#133` 防壁/装甲整数。
    pub armor: i64,
    /// 0x1002 已开火次数（第一版：开火消耗 SP 后未接回充，通常只开火 1 次）。
    pub beam_shots: u32,
}

impl CombatStats {
    pub(crate) fn new(pilot: &PilotCombat, armor: i64) -> Self {
        Self {
            sp: pilot.initial_sp,
            sp_max_ratio: pilot.sp_max_ratio,
            sp_ratio: PilotCombat::sp_ratio(pilot.initial_sp, pilot.sp_max_ratio),
            attack: pilot.attack,
            defense: pilot.defense,
            armor,
            beam_shots: 0,
        }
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
    /// 第一版尚未接入 `Q+320` 射界角与目标提前量。
    pub(crate) fn in_beam_range(&self, distance: f32, params: &SpaCombatParams) -> bool {
        let d = distance as f64;
        d > params.min_range && d < params.max_range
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
        };
        CombatStats::new(&p, armor)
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
        // 槽 0 基数 20000；att=(1.0+1)*20000*0.70f32；tgt armor=0 → 0
        // 关键：0.70 在游戏里是 f32 (0.699999988...)，double 乘积 27999.99952…，
        // (__int64) 截断后 = 27999（不是 28000）。
        let att = stats(100, 0.4, 0.70, 0.5, 100);
        let tgt = stats(0, 0.0, 0.2, 0.2, 0);
        let raw = beam_damage_raw(&att, &tgt, 20000.0);
        assert!(raw > 27999.9 && raw < 28000.0, "raw={raw}");
        assert_eq!(apply_beam_damage(30000, raw), (2001, 27999, false));
    }

    #[test]
    fn damage_formula_slot1_and_target_terms() {
        // 槽 1 基数 50000：att=2*50000*0.70f32=69999.9988…；tgt=(0+1)*0.2f32*100≈20.0000003
        let att = stats(100, 0.4, 0.70, 0.5, 100);
        let tgt = stats(0, 0.0, 0.2, 0.2, 100);
        let raw = beam_damage_raw(&att, &tgt, 50000.0);
        assert!(raw > 69979.9 && raw < 69980.0, "raw={raw}");
        assert_eq!(apply_beam_damage(100000, raw), (30021, 69979, false));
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
