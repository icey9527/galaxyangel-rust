//! docs/232（仅 debug-tools）：**WE200 普通机关炮 debug 实弹子集** —— 纯模块（无 GPU/IO/窗口）。
//!
//! 把已经通过 `479B50` 门、并在 `478A80` 真正消耗燃料的候选（`BarrelCandidate::fired == true`）
//! 变成结构体弹体（`We200Shot`），每 tick 按固定步长推进、做**目标真实模型包围球近似**的线段-
//! 球命中检测，命中时按 `4751E0` 的公式结算伤害（数值按伪 C/真表；扣血门见下）。
//!
//! ## 规格来源（`reverse/ida_pseudo/GA_chs_window.c`）
//! * `4748C0`（L80113–80389）：CShot 从事件 E 复制字段：`+548=E+68`、`+552=E+72`、`+556=E+80`、
//!   `+560=(E+72?E+88:0)`、`+564=E+96`、`+568=E+100`、`+572=E+104`、`+576=E+108`、`+580=E+112`、
//!   `+584=E+136`（range）、`+436=E+8`（power）、`+448=E+20`（speed）。
//! * `484B00` / `484AC0`：E+76..E+96 ← 攻击者 `+984/+988/+960/+964/+968/+564`；
//!   E+100..E+112 ← 目标 `+948/+980/+952/+564`。
//! * `4751E0`（L80975–81233）命中分支：
//!   ```text
//!   hp_ratio = T.HP / T.maxHP                       // T+540 / T+536
//!   v53 = (hp_ratio > ctx+13292) ? T+952 : 1.0       // T+952 = UN #134（float）
//!   raw = ((A+564+1)*W+172*A+988 - (T+564+1)*int(T+948)*T+980)
//!         * ((E+72 ? A+964 : 0) + 1) * v53
//!   if E+68 == 0 { raw *= 0.1 }
//!   raw = max(raw, 10.0); dmg = trunc(raw)
//!   // 扣血门： ctx+8852==0 && (T+1440 & 0x20)!=0 && T+1180==0
//!   if T+540 > dmg { T+540 -= dmg } else { T+540 = 0 }
//!   ```
//! * docs/232 真值（`PA_0111.tbl` / `Unit_AW1.idx` / `Unit_EF1.idx`）：PI1002 `#4=100`（SP→ratio=1.0）、
//!   `#5=0.30`（A+960）、**`#6=0.50`（A+964，raw 值，`sub_44B2B0` 不合并 #5/#6）**、`#7=0`（A+968）、
//!   `#13=0.70`→新档成长合并 `0.35`（A+988）；UN2107 `#100/#102=30000`、`#133=0`（T+948）、
//!   `#134=1.00`（T+952）；PI2001 `#4=0`（T+564=0）、`#11=0`（T+980=0，`#14=0` 不合并）。
//!   → MU101 对 MU201 单发：`v53=1.0`、`raw=(2*300*0.35 - 1*0*0)*1.5*1.0 = 315.0` → **dmg=315**。
//!   （docs/231 的 262 是把 A+964 误折半成 0.25 的结果，docs/232 更正。）
//!
//! ## 明确近似 / 省略（不是 1:1）
//! * **碰撞**：原版 `4751E0` 用 CShot 几何（模型边界/子弹半径）逐项求交，本模块**未逐项取证**；
//!   这里用 **MU201 真实 mox 网格顶点在实例世界矩阵下的世界 AABB → 中心 → 顶点最大距离半径**
//!   的包围球，做**每 tick 弹体线段-球**判交（弹体自半径按 0，未取证 CShot 半径）。这是 debug
//!   近似：不是原版 CShot 几何碰撞；球比真实舰体胖/偏时命中率会与实战不同（属于碰撞近似的自然结果）。
//! * **飞行**：只有位置/朝向/速度/累计飞行距离/age；没有尾迹、碰撞后 CEffect/命中 SE、枪口
//!   CEffect/开火 SE、`sub_485180` 等受击表现。CShot 的 748B 内存布局不实现。
//! * **扣血门**：`ctx+8852==0`（战斗全局，开战初始化 0，见 `65826` 附近 `+8852=1` 只在结束处写）、
//!   `T+1180==0`（单位构造 `memset`/init 0）、`(T+1440 & 0x20)!=0`：`T+1440 = unit+1440` 来自
//!   `47A6C0` 的 `*(a4+176)`；bit0x20 之后未见清除点，但 `a4+176` 的逐字节原始来源本轮未 100%
//!   闭合 → **该 bit 记为部分取证/按开战可受伤（bit=1）假设**；三项在 scene 里参数化传入并写入日志。
//! * **未做**：攻击者命中回 SP（`unit+556` 成长；E+144=1 只记录不结算）、目标 SP 变化、
//!   `unit+1104/1100` 累计伤害、`T+540` 之外的状态字段（T+836 等）、`T+1512/1516` 最后攻击者。
//! * **v53 的 `ctx+13292`** 未取证：函数要求调用方给 `Option<f32>`；当 `T+952==1.0` 时两条分支
//!   恒等 1.0，不需要该常量（本夹具 MU201 即如此）；`T+952!=1.0` 且阈值为 None 时返回 None（不猜）。

use super::weapon::{
    BarrelCandidate, WE200_CLASS_MASK, WE200_FUEL_COST, WE200_MAX_RANGE, WE200_POWER, WE200_BULLET_SPEED,
};

// ---------------------------------------------------------------------------
// 事件快照真值（`479B50` 填 284B 事件 E；`478A80` 的 AW/else 子集）
// ---------------------------------------------------------------------------

/// `E+0` WORD：武器类型码 `weapon+64`（WE200 = 0x0200）。
pub(crate) const WE200_EVENT_WEAPON_TYPE: u16 = 0x0200;
/// `E+48`：`weapon+216 = 3.0s`（479B50 写入事件的 float；本子集也用作最大寿命兜底）。
pub(crate) const WE200_EVENT_MAX_AGE: f32 = 3.0;
/// `E+148`：`weapon+264` = WE #52 命中 CEffect 资产名（**仅占位，不播**）。
pub(crate) const WE200_EVENT_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_SmallShell000";
/// `E+152`：`weapon+72` = WE #9 命中 SE 资产名（**仅占位，不播**）。
pub(crate) const WE200_EVENT_HIT_SE: &str = "SLGSE_hit05_";
/// `E+140`：`weapon+320 = 0`。
pub(crate) const WE200_EVENT_E140: u32 = 0;
/// `E+144`：`!owner+1156 && weapon+392`（WE200 +392=1、owner+1156=0 → 1；命中回 SP 本轮不结算）。
pub(crate) const WE200_EVENT_E144: u32 = 1;
/// `E+208`：AW 标记（WE200：0）。
pub(crate) const WE200_EVENT_E208: u32 = 0;
/// 本子集弹体自半径：**0.0**（原版 CShot 自身半径/模型边界未取证，按 0 处理）。
pub(crate) const WE200_SHOT_SELF_RADIUS: f32 = 0.0;

/// 攻击者系数快照（`A+564/+960/+964/+968/+988`，来自 `CombatStats`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct We200SourceCoeffs {
    /// `A+564`（SP 倍率，初始 1.0）。
    pub sp_ratio_a564: f32,
    /// `A+960`（机师 #5 原值，不合并；0.30）。
    pub a960: f32,
    /// `A+964`（机师 #6 原值，不合并；0.50）。
    pub a964: f32,
    /// `A+968`（机师 #7 成长合并后；新档 0.0）。
    pub a968: f32,
    /// `A+988`（机师 #13 成长合并后；新档 0.35）。
    pub attack_a988: f32,
}

/// 目标系数快照（`T+564/+948/+980/+952`，来自 `CombatStats`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct We200TargetCoeffs {
    /// `T+564`（SP 倍率；MU201 = 0.0）。
    pub sp_ratio_t564: f32,
    /// `T+948`（UN #133，整数装甲；MU201 = 0）。
    pub armor_t948: i64,
    /// `T+980`（机师 #11 成长合并后；MU201 = 0.0）。
    pub defense_t980: f32,
    /// `T+952`（UN #134，float；MU201 = 1.00）。
    pub t952: f32,
}

/// 一次发弹对应的 CShot/事件快照（真实字段值；句柄/对象池字段不伪造，故不收录）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We200Event {
    pub slot: usize,
    pub barrel: usize,
    /// `E+0`。
    pub weapon_type: u16,
    /// `E+4`。
    pub class_mask: u32,
    /// `E+8` = `weapon+172 = 300`。
    pub power: f32,
    /// `E+16` = `weapon+180 = 5`。
    pub fuel_cost: i64,
    /// `E+20` = `weapon+184 = 2000`。
    pub speed: f32,
    /// `E+48` = `weapon+216 = 3.0s`。
    pub max_age: f32,
    /// `E+68`（`478A80`：PI1002 → 1）。
    pub e68: u32,
    /// `E+72`（`478A80`：PI1002 → 1）。
    pub e72: u32,
    /// `E+76` = `A+984`（现有 `CombatStats` 未保存该字段；不参与 4751E0 公式，**占位 0.0**）。
    pub a984: f32,
    /// `E+80` = `A+988`。
    pub attack_a988: f32,
    /// `E+84` = `A+960`。
    pub a960: f32,
    /// `E+88` = `A+964`。
    pub a964: f32,
    /// `E+92` = `A+968`。
    pub a968: f32,
    /// `E+96` = `A+564`。
    pub sp_ratio_a564: f32,
    /// `E+100` = `T+948`。
    pub armor_t948: i64,
    /// `E+104` = `T+980`。
    pub defense_t980: f32,
    /// `E+108` = `T+952`。
    pub t952: f32,
    /// `E+112` = `T+564`。
    pub sp_ratio_t564: f32,
    /// `E+116`（原版是指向 muzzlePos 的指针）→ 本子集存值：本管 muzzle 世界位置。
    pub muzzle_pos: [f32; 3],
    /// `E+120` = 散布后方向（本子集用 `479B50` 的确定性替代散布）。
    pub dir: [f32; 3],
    /// `E+124` = muzzle up。
    pub up: [f32; 3],
    /// `E+128` = `weapon+160 * dirSpread`（3500 × 方向）。
    pub range_dir: [f32; 3],
    /// `E+132` = muzzle 帧 id（原版是 `weapon+60[gun]` 的 frame handle；本子集存**骨架命名帧下标**）。
    pub muzzle_frame_id: u16,
    /// `E+136` = `weapon+160 = 3500`。
    pub range: f32,
    /// `E+140` = `weapon+320 = 0`。
    pub e140: u32,
    /// `E+144` = `!owner+1156 && weapon+392` → 1（仅记录；不回 SP）。
    pub e144: u32,
    /// `E+148` = 命中 CEffect 资产名（占位，不播）。
    pub hit_ceffect: &'static str,
    /// `E+152` = 命中 SE 资产名（占位，不播）。
    pub hit_se: &'static str,
    /// `E+208` = 0。
    pub e208: u32,
}

impl We200Event {
    /// 由成功候选 + 双方系数快照构造事件（只允许 `fired == true`）。
    pub(crate) fn from_candidate(
        cand: &BarrelCandidate,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
    ) -> Option<Self> {
        if !cand.fired {
            return None;
        }
        let dir = cand.fire_dir;
        let range = WE200_MAX_RANGE;
        Some(Self {
            slot: cand.slot,
            barrel: cand.barrel,
            weapon_type: WE200_EVENT_WEAPON_TYPE,
            class_mask: WE200_CLASS_MASK,
            power: WE200_POWER,
            fuel_cost: WE200_FUEL_COST,
            speed: WE200_BULLET_SPEED,
            max_age: WE200_EVENT_MAX_AGE,
            e68: cand.e68,
            e72: cand.e72,
            a984: 0.0,
            attack_a988: src.attack_a988,
            a960: src.a960,
            a964: src.a964,
            a968: src.a968,
            sp_ratio_a564: src.sp_ratio_a564,
            armor_t948: tgt.armor_t948,
            defense_t980: tgt.defense_t980,
            t952: tgt.t952,
            sp_ratio_t564: tgt.sp_ratio_t564,
            muzzle_pos: cand.muzzle_pos,
            dir,
            up: cand.muzzle_up,
            range_dir: [dir[0] * range, dir[1] * range, dir[2] * range],
            muzzle_frame_id,
            range,
            e140: WE200_EVENT_E140,
            e144: WE200_EVENT_E144,
            hit_ceffect: WE200_EVENT_HIT_CEFFECT,
            hit_se: WE200_EVENT_HIT_SE,
            e208: WE200_EVENT_E208,
        })
    }

    /// `478A80` 首抽随机门的 `v17 = E+92 + E+84 + E+96`（仅日志/核对用）。
    pub(crate) fn rng_sum(&self) -> f32 {
        self.a968 + self.a960 + self.sp_ratio_a564
    }
}

// ---------------------------------------------------------------------------
// 向量 / 线段-球
// ---------------------------------------------------------------------------

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

/// 目标真实模型包围球（世界空间）：中心 = 真实网格顶点 AABB 中心；半径 = 顶点到中心最大距离。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TargetSphere {
    pub center: [f32; 3],
    pub radius: f32,
}

/// 线段 a→b 与球（center, radius + self_radius）的最近点结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SegmentHit {
    /// 线段参数 t∈[0,1] 的命中点（在球内/进入点；先按最近点，再取进入根若存在）。
    pub t: f32,
    pub pos: [f32; 3],
    /// 线段到球心的最小距离。
    pub closest_distance: f32,
}

impl TargetSphere {
    /// 线段 `[a,b]` 是否与球（半径 `self.radius + self_radius`）相交；相交时给出进入点/最近点。
    /// 纯几何：`c = a - center; d = b - a; t* = clamp(-c·d/|d|², 0, 1)`；`|c + t* d| <= R` 即命中。
    pub(crate) fn segment_hit(&self, a: [f32; 3], b: [f32; 3], self_radius: f32) -> Option<SegmentHit> {
        let r = (self.radius + self_radius).max(0.0);
        let d = sub3(b, a);
        let c = sub3(a, self.center);
        let dd = dot3(d, d);
        let t_star = if dd > 1e-20 { (-dot3(c, d) / dd).clamp(0.0, 1.0) } else { 0.0 };
        let closest = [c[0] + d[0] * t_star, c[1] + d[1] * t_star, c[2] + d[2] * t_star];
        let closest_distance = len3(closest);
        if closest_distance > r {
            return None;
        }
        // 命中点：若起点已在球内 → t=0；否则取线段与球面的较小根（进入点）。
        let t = if dot3(c, c) <= r * r {
            0.0
        } else if dd > 1e-20 {
            let bcoef = 2.0 * dot3(c, d);
            let ccoef = dot3(c, c) - r * r;
            let disc = bcoef * bcoef - 4.0 * dd * ccoef;
            if disc >= 0.0 {
                ((-bcoef - disc.sqrt()) / (2.0 * dd)).clamp(0.0, 1.0)
            } else {
                t_star
            }
        } else {
            t_star
        };
        Some(SegmentHit {
            t,
            pos: [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t],
            closest_distance,
        })
    }
}

// ---------------------------------------------------------------------------
// 4751E0 伤害（纯函数）
// ---------------------------------------------------------------------------

/// **精度说明（docs/232，ASM 核对）**：`sub_4751E0` 在 `0x475C1F..0x475CB8` 全程是 x87
/// **单精度** `fld/fmul/fadd/fsubp/fstp dword`（`0x494d2c` = 截断取整），乘完写回 dword 再与
/// `10.0f` 比较；伪 C 把 v217 标成 double 是 IDA 的推断，不是真实精度。因此本模块用 `f32`
/// 逐步求值：`600f * 0.35f = 210f`（f32 舍入）`* 1.5f = 315f` → `315`。
/// 若用 f64 会把 0.35f 的误差带进去得 314.9999946 → 错截成 314。**真机 ABI 结果是 315**。
///
/// `v53 = (hp_ratio > ctx+13292) ? T+952 : 1.0`（hp_ratio 以 f32 除法：`fild HP; fidiv maxHP`）。
///
/// * `T+952 == 1.0` → 两分支恒等 1.0，**与 `ctx+13292` 无关**（MU201 真值即此）。
/// * `T+952 != 1.0`：`ctx_13292` 必须已知（`Some`）才计算；未知返回 `None`（不猜阈值）。
pub(crate) fn v53_coeff(hp_ratio: f32, t952: f32, ctx_13292: Option<f32>) -> Option<f32> {
    if (t952 - 1.0).abs() <= 1e-6 {
        Some(1.0)
    } else {
        ctx_13292.map(|th| {
            if hp_ratio > th {
                t952
            } else {
                1.0
            }
        })
    }
}

/// `4751E0` 的 raw（未截断、未取最小 10）：`((A+564+1)*W+172*A+988 − (T+564+1)*int(T+948)*T+980)
/// * ((E+72?A+964:0)+1) * v53`；`E+68==0 → *0.1`；`max(raw, 10.0)`。
pub(crate) fn damage_4751e0_raw(e: &We200Event, v53: f32) -> f32 {
    raw_4751e0_with(
        e.e68,
        e.e72,
        e.power,
        &We200SourceCoeffs {
            sp_ratio_a564: e.sp_ratio_a564,
            a960: e.a960,
            a964: e.a964,
            a968: e.a968,
            attack_a988: e.attack_a988,
        },
        &We200TargetCoeffs {
            sp_ratio_t564: e.sp_ratio_t564,
            armor_t948: e.armor_t948,
            defense_t980: e.defense_t980,
            t952: e.t952,
        },
        v53,
    )
}

/// 公式本体（不依赖事件快照；setup 的“预期单发伤害”也用同一函数）。
pub(crate) fn raw_4751e0_with(
    e68: u32,
    e72: u32,
    power: f32,
    src: &We200SourceCoeffs,
    tgt: &We200TargetCoeffs,
    v53: f32,
) -> f32 {
    // 与 x87 单精度顺序一致：((A+564+1)*int(power)*A+988 − (T+564+1)*int(armor)*T+980) * (a964+1) * v53
    let att = (src.sp_ratio_a564 + 1.0) * power * src.attack_a988;
    let tgt_term = (tgt.sp_ratio_t564 + 1.0) * (tgt.armor_t948 as f32) * tgt.defense_t980;
    let mul = if e72 != 0 { src.a964 } else { 0.0 } + 1.0;
    let mut raw = (att - tgt_term) * mul * v53;
    if e68 == 0 {
        raw *= 0.1;
    }
    if raw < 10.0 {
        raw = 10.0;
    }
    raw
}

/// `dmg = trunc(raw)`（raw ≥ 10 为正 → `as i64` 向零截断）。
pub(crate) fn damage_4751e0_int(raw: f32) -> i64 {
    // x87 `call 0x494d2c`（截断到整数，向零）；f32 先转 f64 再截断避免任何舍入歧义。
    (raw as f64) as i64
}

/// `4751E0` 扣血门：`ctx+8852==0 && (T+1440 & 0x20)!=0 && T+1180==0`。
/// 三项来源见模块注释；在 debug 子集里由 scene 从真实初始状态参数化：
/// `ctx_8852=0`（开战）、`target_1440=0x20`（bit0x20 部分取证假设）、`target_1180=0`（构造 0）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DamageGate {
    pub ctx_8852: i32,
    pub target_1440: u32,
    pub target_1180: i32,
}

impl DamageGate {
    pub(crate) fn open(&self) -> bool {
        self.ctx_8852 == 0 && (self.target_1440 & 0x20) != 0 && self.target_1180 == 0
    }
}

/// 4751E0 的完整纯结算：命中一次 → `(raw, dmg, hp_after, killed)`。
/// `dmg` 永远按公式截断；`hp_after` 仅在扣血门打开时才减（否则保持原 HP）。
pub(crate) fn resolve_4751e0_on_hp(
    e: &We200Event,
    hp: i64,
    max_hp: i64,
    ctx_13292: Option<f32>,
    gate: &DamageGate,
) -> (f32, i64, i64, bool) {
    let hp_ratio = if max_hp > 0 { hp as f32 / max_hp as f32 } else { 0.0 };
    let v53 = v53_coeff(hp_ratio, e.t952, ctx_13292).unwrap_or(1.0);
    let raw = damage_4751e0_raw(e, v53);
    let dmg = damage_4751e0_int(raw);
    if !gate.open() || hp <= 0 {
        return (raw, dmg, hp, false);
    }
    let after = if hp > dmg { hp - dmg } else { 0 };
    (raw, dmg, after, after == 0)
}

// ---------------------------------------------------------------------------
// 弹体 / 系统
// ---------------------------------------------------------------------------

/// 弹体失效原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShotEnd {
    Active,
    /// 命中包围球（已按 4751E0 结算伤害/门）。
    Hit,
    /// 累计飞行距离达到 `E+136`（3500）。
    Range,
    /// 存活时间达到 `E+48`（3.0s）兜底（3500/2000=1.75s < 3.0s，正常先到射程）。
    MaxAge,
    /// 目标已死亡/失效。
    TargetDead,
}

impl ShotEnd {
    pub(crate) fn label(self) -> &'static str {
        match self {
            ShotEnd::Active => "active",
            ShotEnd::Hit => "hit",
            ShotEnd::Range => "range",
            ShotEnd::MaxAge => "max_age",
            ShotEnd::TargetDead => "target_dead",
        }
    }
}

/// 结构体弹体（**不是**原版 748B CShot 内存对象）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We200Shot {
    pub id: u64,
    pub slot: usize,
    pub barrel: usize,
    /// 生成帧（scene `demo.frames`）。
    pub born_frame: u64,
    pub spawn_pos: [f32; 3],
    /// 上一 tick 位置（线段起点）。
    pub prev_pos: [f32; 3],
    pub pos: [f32; 3],
    /// 单位方向（= `479B50` 散布后 `fire_dir`）。
    pub dir: [f32; 3],
    pub speed: f32,
    pub range: f32,
    pub max_age: f32,
    /// 生成后经过的秒数（每 tick += dt；生成当 tick 为 0）。
    pub age: f32,
    /// 累计飞行距离（世界单位）。
    pub traveled: f32,
    pub active: bool,
    pub end: ShotEnd,
    pub event: We200Event,
}

impl We200Shot {
    /// 每 tick 的位移步长 = speed × dt。
    pub(crate) fn step_len(&self, dt: f32) -> f32 {
        self.speed * dt
    }
}

/// 一次命中的完整记录（日志/测试/快照共用）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We200Hit {
    pub shot_id: u64,
    pub slot: usize,
    pub barrel: usize,
    pub born_frame: u64,
    pub hit_frame: u64,
    /// 命中时 scene 的武器驱动状态（1/2；非驱动 tick 的飞行命中为 0）。
    pub state: u8,
    pub age: f32,
    pub speed: f32,
    pub dir: [f32; 3],
    pub prev_pos: [f32; 3],
    pub hit_pos: [f32; 3],
    pub traveled: f32,
    pub target_center: [f32; 3],
    pub target_radius: f32,
    /// 线段到球心最小距离（≤ radius 才命中）。
    pub closest_distance: f32,
    pub hp_ratio: f32,
    pub v53: f32,
    pub raw: f32,
    pub dmg: i64,
    pub hp_before: i64,
    pub hp_after: i64,
    pub gate_open: bool,
    /// 扣血门是否真的改了 HP。
    pub hp_applied: bool,
    pub killed: bool,
    /// 弹体自身半径（0；见 `WE200_SHOT_SELF_RADIUS`）。
    pub self_radius: f32,
    /// `E+68` / `E+72`（本次命中用的乘区/打折标志）。
    pub e68: u32,
    pub e72: u32,
    /// 命中时事件里的 `A+964` / `A+988` / `A+564` / `W+172`（日志核对）。
    pub a964: f32,
    pub attack_a988: f32,
    pub sp_ratio_a564: f32,
    pub power: f32,
}

/// 目标运行时状态（HP 由 scene 的 `M1Unit.hp` 同步进来/写回；唯一 HP 源）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShotTargetState {
    pub alive: bool,
    pub sphere: TargetSphere,
    pub hp: i64,
    pub max_hp: i64,
}

/// 弹体系统（按生成顺序保存全部弹体；`active=false` 的保留作轨迹/测试记录）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WeaponShots {
    pub shots: Vec<We200Shot>,
    pub next_id: u64,
    /// 已生成弹体数（= 478A80 真正发弹次数）。
    pub spawned: u64,
    /// 命中次数（含扣血门关闭而 HP 未减的情况）。
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hits_gate_closed: u64,
    pub hit_damage_total: i64,
    /// docs/234：命中公式伤害合计 `Σ 每次命中(4751E0)的 dmg`（= `hit_log[*].dmg` 之和；扣血门关闭的命中不计）。
    /// 与 `hit_damage_total`（HP 实扣，`max(0, hp-dmg)` 截断）区分：最后一发击毁时 `dmg` 可能大于剩余 HP。
    pub hit_formula_damage_total: i64,
    pub expired_range: u64,
    pub expired_max_age: u64,
    pub expired_target_dead: u64,
    /// 命中事件流水（按发生顺序）。
    pub hit_log: Vec<We200Hit>,
    /// 每次失效（非命中）记录 `(shot_id, end)`。
    pub end_log: Vec<(u64, ShotEnd)>,
}

impl WeaponShots {
    /// 由 `fired` 候选生成弹体（born at `478A80` 之后：age=0、pos=spawn_pos=事件 E+116 muzzlePos）。
    /// 返回新弹体 id；非 `fired` / 非 `would_fire` 候选返回 None。
    pub(crate) fn spawn_from_candidate(
        &mut self,
        cand: &BarrelCandidate,
        frame: u64,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
    ) -> Option<u64> {
        if !cand.fired {
            return None;
        }
        let event = We200Event::from_candidate(cand, src, tgt, muzzle_frame_id)?;
        self.spawn_event(event, frame)
    }

    /// 由事件快照生成弹体（测试用）。
    pub(crate) fn spawn_event(&mut self, event: We200Event, frame: u64) -> Option<u64> {
        let id = self.next_id;
        self.next_id += 1;
        let speed = event.speed;
        let p = event.muzzle_pos;
        self.shots.push(We200Shot {
            id,
            slot: event.slot,
            barrel: event.barrel,
            born_frame: frame,
            spawn_pos: p,
            prev_pos: p,
            pos: p,
            dir: event.dir,
            speed,
            range: event.range,
            max_age: event.max_age,
            age: 0.0,
            traveled: 0.0,
            active: true,
            end: ShotEnd::Active,
            event,
        });
        self.spawned += 1;
        Some(id)
    }

    /// 当前仍有效的弹体数。
    pub(crate) fn active_count(&self) -> usize {
        self.shots.iter().filter(|s| s.active).count()
    }

    /// 推进一 tick：**只推进本次调用前已存在的弹体**（本 tick 新生成的 age=0 不前进；
    /// 生成在调用方随后进行 —— 与原版“武器 tick 末尾造 CShot、后续帧再更新”的切片顺序一致）。
    /// 每 tick：`age += dt; pos += dir*speed*dt`；目标死亡 → 失效；否则先判线段-包围球命中，
    /// 再判累计飞行距离 ≥ `range(3500)` / age ≥ `max_age(3.0)` 失效。
    /// 命中时按 `4751E0` 纯函数结算并把 HP 写回 `target.hp`（`target.alive=false` 当 HP→0）。
    /// `state` 仅记入命中记录（scene 的驱动状态；0=非驱动帧）。
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        frame: u64,
        state: u8,
        target: &mut ShotTargetState,
        gate: &DamageGate,
        ctx_13292: Option<f32>,
    ) -> Vec<We200Hit> {
        let mut new_hits: Vec<We200Hit> = Vec::new();
        let n = self.shots.len();
        for idx in 0..n {
            if !self.shots[idx].active {
                continue;
            }
            if !target.alive || target.hp <= 0 {
                let shot = &mut self.shots[idx];
                shot.active = false;
                shot.end = ShotEnd::TargetDead;
                self.expired_target_dead += 1;
                self.end_log.push((shot.id, ShotEnd::TargetDead));
                continue;
            }
            let (prev, dir, speed, range, max_age, age_before, traveled_before) = {
                let s = &self.shots[idx];
                (s.pos, s.dir, s.speed, s.range, s.max_age, s.age, s.traveled)
            };
            let age = age_before + dt;
            let step = speed * dt;
            let new_pos = [prev[0] + dir[0] * step, prev[1] + dir[1] * step, prev[2] + dir[2] * step];
            // 线段只取射程内部分（未到射程即可命中）。
            let remaining = (range - traveled_before).max(0.0);
            let frac = if step > 1e-12 { (remaining / step).clamp(0.0, 1.0) } else { 0.0 };
            let seg_end = [
                prev[0] + (new_pos[0] - prev[0]) * frac,
                prev[1] + (new_pos[1] - prev[1]) * frac,
                prev[2] + (new_pos[2] - prev[2]) * frac,
            ];
            let hit = target.sphere.segment_hit(prev, seg_end, WE200_SHOT_SELF_RADIUS);
            if let Some(h) = hit {
                let (raw, dmg, hp_after, killed, v53, hp_ratio) = {
                    let e = &self.shots[idx].event;
                    let hp_ratio = if target.max_hp > 0 { target.hp as f32 / target.max_hp as f32 } else { 0.0 };
                    let v53 = v53_coeff(hp_ratio, e.t952, ctx_13292).unwrap_or(1.0);
                    let raw = damage_4751e0_raw(e, v53);
                    let dmg = damage_4751e0_int(raw);
                    let gate_open = gate.open();
                    let hp_after = if gate_open && target.hp > 0 {
                        if target.hp > dmg {
                            target.hp - dmg
                        } else {
                            0
                        }
                    } else {
                        target.hp
                    };
                    let killed = gate_open && target.hp > 0 && hp_after == 0;
                    (raw, dmg, hp_after, killed, v53, hp_ratio)
                };
                let gate_open = gate.open();
                let hp_before = target.hp;
                let hp_applied = gate_open && hp_before > 0;
                target.hp = hp_after;
                if killed {
                    target.alive = false;
                }
                let traveled = traveled_before + step * h.t;
                let hit_record = {
                    let s = &mut self.shots[idx];
                    s.age = age;
                    s.prev_pos = prev;
                    s.pos = h.pos;
                    s.traveled = traveled;
                    s.active = false;
                    s.end = ShotEnd::Hit;
                    We200Hit {
                        shot_id: s.id,
                        slot: s.slot,
                        barrel: s.barrel,
                        born_frame: s.born_frame,
                        hit_frame: frame,
                        state,
                        age,
                        speed,
                        dir,
                        prev_pos: prev,
                        hit_pos: h.pos,
                        traveled,
                        target_center: target.sphere.center,
                        target_radius: target.sphere.radius,
                        closest_distance: h.closest_distance,
                        hp_ratio,
                        v53,
                        raw,
                        dmg,
                        hp_before,
                        hp_after,
                        gate_open,
                        hp_applied,
                        killed,
                        self_radius: WE200_SHOT_SELF_RADIUS,
                        e68: s.event.e68,
                        e72: s.event.e72,
                        a964: s.event.a964,
                        attack_a988: s.event.attack_a988,
                        sp_ratio_a564: s.event.sp_ratio_a564,
                        power: s.event.power,
                    }
                };
                self.hits += 1;
                if hp_applied {
                    self.hits_hp_applied += 1;
                    self.hit_damage_total += hp_before - hp_after;
                    self.hit_formula_damage_total += dmg;
                } else {
                    self.hits_gate_closed += 1;
                }
                self.hit_log.push(hit_record.clone());
                new_hits.push(hit_record);
                continue;
            }
            // 未命中：整步前进。
            let traveled = traveled_before + step;
            let mut end = ShotEnd::Active;
            if traveled >= range {
                end = ShotEnd::Range;
            } else if age >= max_age {
                end = ShotEnd::MaxAge;
            }
            let shot = &mut self.shots[idx];
            shot.age = age;
            shot.prev_pos = prev;
            shot.pos = new_pos;
            shot.traveled = traveled;
            if end != ShotEnd::Active {
                shot.active = false;
                shot.end = end;
                match end {
                    ShotEnd::Range => self.expired_range += 1,
                    ShotEnd::MaxAge => self.expired_max_age += 1,
                    _ => {}
                }
                self.end_log.push((shot.id, end));
            }
        }
        new_hits
    }
}

// ---------------------------------------------------------------------------
// 单测（纯模块）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::slg::weapon::{FramePose, WeaponFireControl, WeaponTarget, WeaponTickInputs};

    const DT: f32 = 1.0 / 60.0;

    fn real_mu101_source() -> We200SourceCoeffs {
        We200SourceCoeffs {
            sp_ratio_a564: 1.0,
            a960: 0.30,
            a964: 0.50,
            a968: 0.0,
            attack_a988: 0.35,
        }
    }
    fn real_mu201_target() -> We200TargetCoeffs {
        We200TargetCoeffs {
            sp_ratio_t564: 0.0,
            armor_t948: 0,
            defense_t980: 0.0,
            t952: 1.0,
        }
    }
    fn open_gate() -> DamageGate {
        DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 }
    }
    fn sphere_target(center: [f32; 3], radius: f32) -> ShotTargetState {
        ShotTargetState { alive: true, sphere: TargetSphere { center, radius }, hp: 30000, max_hp: 30000 }
    }

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// 直线夹具：炮塔/枪口在原点朝 +Z；目标静态（`speed=0`）。tick 后按 `fired` 候选生成弹体。
    fn straight_inputs(target_pos: [f32; 3], fuel: i64) -> WeaponTickInputs {
        WeaponTickInputs {
            turret: pose([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: [
                pose([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ],
            target: WeaponTarget {
                pos: target_pos,
                speed: 0.0,
                forward: [0.0, 0.0, 1.0],
                class_selector: 17,
                target_1192_positive: true,
            },
            owner_type: 0x1000,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            owner_rng_threshold_sum: 1.30,
        }
    }

    /// 直接由候选构造事件：让 `476` 段独立测试不依赖散布/RNG 方向时使用。
    fn event_with_dir(dir: [f32; 3], spawn: [f32; 3], range: f32) -> We200Event {
        We200Event {
            slot: 0,
            barrel: 0,
            weapon_type: WE200_EVENT_WEAPON_TYPE,
            class_mask: WE200_CLASS_MASK,
            power: WE200_POWER,
            fuel_cost: WE200_FUEL_COST,
            speed: WE200_BULLET_SPEED,
            max_age: WE200_EVENT_MAX_AGE,
            e68: 1,
            e72: 1,
            a984: 0.0,
            attack_a988: 0.35,
            a960: 0.30,
            a964: 0.50,
            a968: 0.0,
            sp_ratio_a564: 1.0,
            armor_t948: 0,
            defense_t980: 0.0,
            t952: 1.0,
            sp_ratio_t564: 0.0,
            muzzle_pos: spawn,
            dir,
            up: [0.0, 1.0, 0.0],
            range_dir: [dir[0] * range, dir[1] * range, dir[2] * range],
            muzzle_frame_id: 0,
            range,
            e140: WE200_EVENT_E140,
            e144: WE200_EVENT_E144,
            hit_ceffect: WE200_EVENT_HIT_CEFFECT,
            hit_se: WE200_EVENT_HIT_SE,
            e208: WE200_EVENT_E208,
        }
    }

    #[test]
    fn would_fire_spends_5_fuel_sets_cooldown_and_spawns_projectile_event_fields() {
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 1000.0], 10000);
        let tick = fc.tick(&inp, DT);
        let c = &tick.candidates[0];
        assert!(c.would_fire && c.fired, "θ=0/range 1000 → 真发弹");
        assert_eq!((c.fuel_before, c.fuel_after), (10000, 9995), "单位+548 -= weapon+180=5");
        assert_eq!((tick.fuel_before, tick.fuel_after, tick.ammo_fuel_spent), (10000, 9995, 5));
        assert!((fc.cooldown - 0.15).abs() < 1e-6, "weapon+324 = weapon+168 = 0.15s");
        assert_eq!((c.e68, c.e72), (1, 1), "478A80 else 分支 E+68=E+72=1");
        let mut shots = WeaponShots::default();
        let id = shots
            .spawn_from_candidate(c, 10, &real_mu101_source(), &real_mu201_target(), 7)
            .expect("fired 候选应生成弹体");
        assert_eq!(id, 0);
        assert_eq!(shots.spawned, 1);
        let s = &shots.shots[0];
        assert_eq!(s.born_frame, 10);
        assert_eq!(s.age, 0.0);
        assert_eq!(s.pos, c.muzzle_pos, "出生在 muzzlePos（世界帧）");
        assert_eq!(s.pos, s.spawn_pos);
        assert_eq!(s.dir, c.fire_dir, "方向=散布后的 fireDir");
        assert_eq!(s.speed, 2000.0);
        assert_eq!(s.range, 3500.0);
        let e = &s.event;
        assert_eq!(e.weapon_type, 0x0200);
        assert_eq!(e.class_mask, 0x1C);
        assert_eq!(e.power, 300.0);
        assert_eq!(e.fuel_cost, 5);
        assert_eq!(e.speed, 2000.0);
        assert_eq!(e.max_age, 3.0);
        assert_eq!(e.range, 3500.0);
        assert_eq!(e.range_dir, [c.fire_dir[0] * 3500.0, c.fire_dir[1] * 3500.0, c.fire_dir[2] * 3500.0]);
        assert_eq!((e.e68, e.e72, e.e144, e.e140, e.e208), (1, 1, 1, 0, 0));
        assert_eq!(e.muzzle_pos, c.muzzle_pos);
        assert_eq!(e.dir, c.fire_dir);
        assert_eq!(e.up, c.muzzle_up);
        assert_eq!(e.muzzle_frame_id, 7);
        assert_eq!(e.hit_ceffect, "SLG_EFFECT_HIT_SmallShell000");
        assert_eq!(e.hit_se, "SLGSE_hit05_");
        assert_eq!(e.attack_a988, 0.35);
        assert_eq!(e.a964, 0.50);
        assert_eq!((e.a960, e.a968, e.sp_ratio_a564), (0.30, 0.0, 1.0));
        assert_eq!((e.armor_t948, e.defense_t980, e.sp_ratio_t564, e.t952), (0, 0.0, 0.0, 1.0));
        assert!((e.rng_sum() - 1.30).abs() < 1e-6);
        // 非 fired 候选不生成弹：另建 fc 用 4 燃料（would_fire 仍 true）。
        let mut fc2 = WeaponFireControl::we200();
        fc2.preheat = 0.099;
        let t2 = fc2.tick(&straight_inputs([0.0, 0.0, 1000.0], 4), DT);
        let c2 = &t2.candidates[0];
        assert!(c2.would_fire && !c2.fired, "燃料 4<5：门过但拒发");
        assert_eq!(c2.fire_reject, Some(crate::modes::slg::weapon::FireReject::InsufficientFuel));
        assert_eq!((c2.fuel_before, c2.fuel_after, t2.ammo_fuel_spent), (4, 4, 0));
        assert_eq!(fc2.cooldown, 0.0, "燃料不足不写冷却（478A80 清理并 return）");
        assert_eq!(shots.spawn_from_candidate(c2, 11, &real_mu101_source(), &real_mu201_target(), 1), None);
        assert_eq!(shots.spawned, 1);
    }

    #[test]
    fn fuel_shortage_rejects_and_two_shots_need_ten_fuel() {
        // 9 燃料：第一发生成并扣到 4；同一 tick 第二管到期则第二发被燃料门拒（不写冷却）。
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 1000.0], 9);
        // 第 1 tick 预热已预置 0.099 → 达标并重装 timers=[0,0.1]；barrel0 同 tick 到期。
        let t = fc.tick(&inp, DT);
        assert_eq!(t.candidates.len(), 1, "重装当 tick 只 barrel0 到期");
        assert!(t.candidates[0].fired);
        assert_eq!(t.fuel_after, 4);
        // 下一 tick 传入燃烧后的真实燃料 4，并让 barrel1 到期（preheat 未到 0.1 → 不重装覆盖）。
        fc.timers[1] = 0.005;
        let inp2 = straight_inputs([0.0, 0.0, 1000.0], 4);
        let t2 = fc.tick(&inp2, DT);
        assert_eq!(t2.candidates.len(), 1);
        let c = &t2.candidates[0];
        assert_eq!(c.barrel, 1);
        assert!(c.would_fire, "479B50 门本身通过");
        assert!(!c.fired, "燃料 4<5 → 478A80 拒发");
        assert_eq!(c.fire_reject, Some(crate::modes::slg::weapon::FireReject::InsufficientFuel));
        assert_eq!((c.fuel_before, c.fuel_after), (4, 4));
        // 上一发写在 t 的 cooldown=0.15；t2 入口递减 dt → 0.13333；拒发不改写。
        assert!((t2.cooldown_after_decay - (0.15 - DT)).abs() < 1e-6);
        assert!((fc.cooldown - (0.15 - DT)).abs() < 1e-6, "拒发不写冷却：{}", fc.cooldown);
        assert_eq!(t2.ammo_fuel_spent, 0);
    }

    #[test]
    fn shot_moves_exactly_speed_times_dt_each_tick() {
        let mut shots = WeaponShots::default();
        let id = shots
            .spawn_event(event_with_dir([0.0, 0.0, 1.0], [10.0, 20.0, 30.0], 3500.0), 100)
            .unwrap();
        let mut target = sphere_target([0.0, 0.0, 1.0e7], 0.001); // 远处小球，不会命中
        let gate = open_gate();
        assert_eq!(shots.active_count(), 1);
        // 第 1 tick：born tick 之后才前进。
        let _ = shots.advance(DT, 101, 1, &mut target, &gate, None);
        let s = &shots.shots[0];
        assert_eq!(s.id, id);
        assert_eq!(s.step_len(DT), 2000.0 * DT, "步长 = speed×dt");
        assert!((s.age - DT).abs() < 1e-7, "age += dt: {}", s.age);
        let expect_step = 2000.0 * DT;
        assert!((s.pos[0] - 10.0).abs() < 1e-5 && (s.pos[1] - 20.0).abs() < 1e-5);
        assert!((s.pos[2] - (30.0 + expect_step)).abs() < 2e-3, "pos += dir*speed*dt: z={}", s.pos[2]);
        assert!((s.traveled - expect_step).abs() < 2e-3);
        for k in 2..=10u32 {
            let _ = shots.advance(DT, 101 + k as u64, 1, &mut target, &gate, None);
            let s = &shots.shots[0];
            assert!((s.age - DT * k as f32).abs() < 1e-5);
            assert!((s.pos[2] - (30.0 + expect_step * k as f32)).abs() < 0.01, "k={k} z={}", s.pos[2]);
        }
        // 同一 tick 内多条弹体都各自 age+=dt / 位移，互不影响。
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3500.0), 102);
        let _ = shots.advance(DT, 120, 2, &mut target, &gate, None);
        assert!((shots.shots[0].age - DT * 11.0).abs() < 1e-4);
        assert!((shots.shots[1].age - DT).abs() < 1e-7);
    }

    #[test]
    fn shot_expires_after_traveling_3500_and_never_moves_again() {
        let mut shots = WeaponShots::default();
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3500.0), 0).unwrap();
        let mut target = sphere_target([0.0, 0.0, 100000.0], 0.001);
        let gate = open_gate();
        let mut expired_at = None;
        for i in 1..=400u64 {
            let _ = shots.advance(DT, i, 1, &mut target, &gate, None);
            if !shots.shots[0].active && expired_at.is_none() {
                expired_at = Some(i);
            }
        }
        let s = &shots.shots[0];
        assert_eq!(s.end, ShotEnd::Range);
        assert!(!s.active);
        assert_eq!(shots.expired_range, 1);
        assert_eq!(shots.hits, 0, "没碰到球 → 0 命中");
        // 3500 / (2000/60) = 105 tick；f32 累加在 105 或 106 tick 首次 reach 3500（离散舍入，非调参）。
        assert!(
            matches!(expired_at, Some(105) | Some(106)),
            "应在 105/106 tick 到 3500：{expired_at:?}"
        );
        // 失效发生在首次累计 >=3500 的那一 tick：整步前进后才判，故最多越过一步 (2000/60≈33.33)。
        assert!(s.traveled >= 3500.0, "失效当 tick 已到/越过 3500：{}", s.traveled);
        assert!(s.traveled < 3500.0 + 40.0, "只允许一步越界：{}", s.traveled);
        assert!((s.pos[2] - s.traveled).abs() < 0.01, "pos 与累计飞行距离一致");
        let pos_at_end = s.pos;
        let traveled_at_end = s.traveled;
        let age_at_end = s.age;
        for i in 500..600u64 {
            let _ = shots.advance(DT, i, 1, &mut target, &gate, None);
        }
        assert_eq!(shots.shots[0].pos, pos_at_end, "失效后不再移动");
        assert_eq!(shots.shots[0].traveled, traveled_at_end);
        assert_eq!(shots.shots[0].age, age_at_end);
        assert_eq!(shots.expired_range, 1, "只结算一次失效");
    }

    #[test]
    fn hit_inside_sphere_resolves_damage_once_and_deactivates() {
        let mut shots = WeaponShots::default();
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3500.0), 0).unwrap();
        let mut target = sphere_target([0.0, 0.0, 1000.0], 10.0);
        let gate = open_gate();
        let mut all_hits = Vec::new();
        for i in 1..=120u64 {
            all_hits.extend(shots.advance(DT, i, 1, &mut target, &gate, None));
        }
        assert_eq!(all_hits.len(), 1, "只命中一次");
        let h = &all_hits[0];
        assert_eq!(shots.hits, 1);
        assert_eq!(shots.hits_hp_applied, 1);
        assert_eq!(shots.expired_range, 0);
        assert_eq!(shots.shots[0].end, ShotEnd::Hit);
        assert!(!shots.shots[0].active);
        // 首次命中 tick：前一步 z=33.3333*k；k=29 时 966.67 → 下一 tick 线段 [966.67, 1000.0...] 经过球
        assert_eq!(h.hit_frame, 30, "hit_frame={}", h.hit_frame);
        assert!(h.closest_distance <= 10.0 + 1e-4, "线段最近距离={} ≤ 半径10", h.closest_distance);
        assert!((h.hit_pos[2] - 990.0).abs() < 0.05, "进入点在球面 z=990 附近：{}", h.hit_pos[2]);
        assert_eq!(h.dmg, 315);
        assert!((h.raw - 315.0).abs() < 1e-3, "raw={}", h.raw);
        assert!((h.v53 - 1.0).abs() < 1e-12);
        assert_eq!((h.hp_before, h.hp_after), (30000, 29685));
        assert!(!h.killed);
        assert_eq!(target.hp, 29685);
        assert_eq!(shots.hit_damage_total, 315);
        // 之后继续 advance：不再结算、不再扣血。
        for i in 121..200u64 {
            assert!(shots.advance(DT, i, 1, &mut target, &gate, None).is_empty());
        }
        assert_eq!(target.hp, 29685);
        assert_eq!(shots.hits, 1);
    }

    #[test]
    fn segment_sphere_geometry_point_vs_segment_and_tangent_cases() {
        let s = TargetSphere { center: [0.0, 0.0, 100.0], radius: 10.0 };
        // 线段穿过球：命中；最近距离=0（穿过球心）。
        let h = s.segment_hit([0.0, 0.0, 0.0], [0.0, 0.0, 200.0], 0.0).unwrap();
        assert!(h.closest_distance < 1e-5);
        assert!((h.pos[2] - 90.0).abs() < 1e-4, "进入点 z=90：{}", h.pos[2]);
        // 端点最近（线段够不到球心正下方）：最近点在 b，距离 11 > 10 → 不命中。
        assert!(s.segment_hit([0.0, 0.0, 0.0], [0.0, 0.0, 89.0], 0.0).is_none());
        // 端点距中心正好 10 → 命中（<=）。
        let h2 = s.segment_hit([0.0, 0.0, 0.0], [0.0, 0.0, 90.0], 0.0).unwrap();
        assert!((h2.t - 1.0).abs() < 1e-6);
        // 与 Z 轴平行的线段，侧向偏移 9.9 ≤ 10：从球旁擦过 → 命中（线段最近点，不是只看端点）。
        assert!(s.segment_hit([9.9, 0.0, 0.0], [9.9, 0.0, 200.0], 0.0).is_some());
        // 侧向偏移 10.01 > 10 → 不命中。
        assert!(s.segment_hit([10.01, 0.0, 0.0], [10.01, 0.0, 200.0], 0.0).is_none());
        // 起点在球内 → t=0，位置=a。
        let h3 = s.segment_hit([0.0, 0.0, 100.0], [0.0, 0.0, 200.0], 0.0).unwrap();
        assert_eq!(h3.t, 0.0);
        assert_eq!(h3.pos, [0.0, 0.0, 100.0]);
        // 自半径：偏移 10.4；r=10.3 → 不命中；r=10.5 → 命中。
        assert!(s.segment_hit([10.4, 0.0, 0.0], [10.4, 0.0, 200.0], 0.3).is_none());
        assert!(s.segment_hit([10.4, 0.0, 0.0], [10.4, 0.0, 200.0], 0.5).is_some());
        assert_eq!(WE200_SHOT_SELF_RADIUS, 0.0);
    }

    #[test]
    fn miss_when_target_far_away_or_spread_deflects() {
        // 目标远离弹道（侧向 50 > 半径 10）：不命中，最后按射程失效。
        let mut shots = WeaponShots::default();
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3500.0), 0).unwrap();
        let mut target = sphere_target([50.0, 0.0, 1000.0], 10.0);
        let gate = open_gate();
        for i in 1..=200u64 {
            assert!(shots.advance(DT, i, 1, &mut target, &gate, None).is_empty());
        }
        assert_eq!(shots.hits, 0);
        assert_eq!(shots.shots[0].end, ShotEnd::Range);
        assert_eq!(target.hp, 30000);
        // 散布偏：真实候选的 fireDir 偏离 dirRaw（确定性替代散布 ~≤2°），目标在 1000 处半径 10：
        // 偏 1° ≈ 17.5 > 10 → 可能擦不中；用同一 FC/候选生成弹体再飞，验证由真实方向决定。
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 1000.0], 10000);
        let tick = fc.tick(&inp, DT);
        let c = &tick.candidates[0];
        let spread_deg = c.spread_az_rad.to_degrees().abs();
        assert!(spread_deg > 0.01 && spread_deg <= 1.0 + 1e-4, "真实 2° 半角的采样角 ∈(0,1°]：{spread_deg}");
        // fireDir 与 dirRaw 的实际夹角（确定性 Rodrigues 近似两轴同 s）：
        let ang = dot3(c.dir_raw, c.fire_dir).clamp(-1.0, 1.0).acos();
        assert!(ang <= 2.0_f32.to_radians() + 1e-5, "fireDir 与 dirRaw 夹角 {ang} rad ≤ 2°");
        // 射线过原点、目标中心在 dirRaw 方向 1000 处 → 最近距离 = 1000*sin(夹角)。
        let lateral = 1000.0 * ang.sin();
        let mut shots2 = WeaponShots::default();
        shots2.spawn_from_candidate(c, 0, &real_mu101_source(), &real_mu201_target(), 0).unwrap();
        let mut target2 = sphere_target([0.0, 0.0, 1000.0], 10.0);
        for i in 1..=200u64 {
            let _ = shots2.advance(DT, i, 1, &mut target2, &gate, None);
        }
        if lateral > 10.0 + 1e-3 {
            assert_eq!(shots2.hits, 0, "散布侧偏 {lateral:.2} > 球半径 10 应不中");
            assert_eq!(target2.hp, 30000);
        } else {
            // 落在球内 → 恰好命中一次；两种情况都由真实方向决定，不调整参数。
            assert_eq!(shots2.hits, 1, "侧偏 {lateral:.2} ≤ 半径 10 应命中一次");
            assert_eq!(target2.hp, 30000 - 315);
        }
    }

    #[test]
    fn damage_formula_real_pi1002_vs_un2107_is_315_after_docs231_correction() {
        // docs/232 真值：A+564=1.0(A)、A+988=0.35、A+964=0.50（PI1002 #6，不合并！）、E+68=E+72=1；
        // T+564=0、T+948=0、T+980=0、T+952=1.0 → v53=1.0；W+172=300。
        let e = event_with_dir([0.0, 0.0, 1.0], [0.0; 3], 3500.0);
        let v53 = v53_coeff(30000.0 / 30000.0, e.t952, None).unwrap();
        assert_eq!(v53, 1.0, "T+952==1.0 → v53 与 ctx+13292 无关");
        let raw = damage_4751e0_raw(&e, v53);
        assert!((raw - 315.0).abs() < 1e-3, "raw=2*300*0.35*1.5=315（不是 262）：{raw}");
        assert_eq!(damage_4751e0_int(raw), 315);
        // 若 owner 不成长（A+988=0.70）：raw=2*300*0.70*1.5=630（与 docs/231 的“不成长原始��数630”一致）。
        let mut e_raw = e.clone();
        e_raw.attack_a988 = 0.70;
        assert!((damage_4751e0_raw(&e_raw, 1.0) - 630.0).abs() < 1e-3);
        // E+68==0 → raw*=0.1（再 max 10）；E+72==0 → 乘区变 1.0（不加 A+964）。
        let mut e2 = e.clone();
        e2.e68 = 0;
        assert!((damage_4751e0_raw(&e2, 1.0) - 31.5).abs() < 1e-3, "315*0.1=31.5 > 10");
        let mut e3 = e.clone();
        e3.e68 = 0;
        e3.e72 = 0;
        // (210)*1*1*0.1 = 21 → 21
        assert!((damage_4751e0_raw(&e3, 1.0) - 21.0).abs() < 1e-3);
        // 目标防御项：(T+564+1)*int(T+948)*T+980；例如 T+564=0.2, T+948=100, T+980=0.1 → 12；210-12=198。
        let mut e4 = e.clone();
        e4.sp_ratio_t564 = 0.2;
        e4.armor_t948 = 100;
        e4.defense_t980 = 0.1;
        assert!((damage_4751e0_raw(&e4, 1.0) - (210.0 - 12.0) * 1.5).abs() < 1e-3);
    }

    #[test]
    fn damage_truncation_min10_and_v53_rules() {
        let mut e = event_with_dir([0.0, 0.0, 1.0], [0.0; 3], 3500.0);
        // 最小 10：攻击系数 0、防御 0、E+72 任意 → raw=0 → max(...,10)=10 → dmg 10。
        e.attack_a988 = 0.0;
        e.a964 = 0.0;
        let raw = damage_4751e0_raw(&e, 1.0);
        assert_eq!(raw, 10.0);
        assert_eq!(damage_4751e0_int(raw), 10);
        // 截断：raw=12.99 → 12（向零截断，不小于 10）；10.999 → 10。
        assert_eq!(damage_4751e0_int(12.99), 12);
        assert_eq!(damage_4751e0_int(10.999), 10);
        assert_eq!(damage_4751e0_int(315.999), 315);
        // v53：T+952==1.0 → 任意 hp_ratio/阈值未知都是 1.0。
        for hr in [0.0, 0.1, 0.5, 1.0] {
            assert_eq!(v53_coeff(hr, 1.0, None), Some(1.0));
            assert_eq!(v53_coeff(hr, 1.0, Some(0.3)), Some(1.0));
        }
        // T+952 != 1.0：阈值未知 → None（不猜）；阈值=0.3：hp_ratio>0.3 → T+952，否则 1.0。
        assert_eq!(v53_coeff(0.5, 0.5, None), None);
        assert_eq!(v53_coeff(0.5, 0.5, Some(0.3)), Some(0.5));
        assert_eq!(v53_coeff(0.3, 0.5, Some(0.3)), Some(1.0), "严格大于");
        assert_eq!(v53_coeff(0.1, 0.5, Some(0.3)), Some(1.0));
        // resolve_4751e0_on_hp：HP 比例只影响 v53（T+952=1.0 时恒 1.0），HP 递减按 dmg。
        let e5 = event_with_dir([0.0, 0.0, 1.0], [0.0; 3], 3500.0);
        let gate = open_gate();
        let (raw, dmg, after, killed) = resolve_4751e0_on_hp(&e5, 30000, 30000, None, &gate);
        assert_eq!((dmg, after, killed), (315, 29685, false));
        assert!((raw - 315.0).abs() < 1e-3);
        // 低 HP（hp_ratio < 阈值）时 T+952=1.0 仍然 315。
        let (_, dmg2, after2, killed2) = resolve_4751e0_on_hp(&e5, 315, 30000, Some(0.9), &gate);
        assert_eq!((dmg2, after2, killed2), (315, 0, true), "hp == dmg → 0 且击毁");
        let (_, _, after3, killed3) = resolve_4751e0_on_hp(&e5, 100, 30000, None, &gate);
        assert_eq!((after3, killed3), (0, true), "hp < dmg → 0 且击毁");
        // 扣血门关闭：dmg 仍按公式，但 HP 不变/不击杀。
        let closed = DamageGate { ctx_8852: 1, ..gate };
        let (raw4, dmg4, after4, killed4) = resolve_4751e0_on_hp(&e5, 100, 30000, None, &closed);
        assert_eq!((dmg4, after4, killed4), (315, 100, false));
        assert!((raw4 - 315.0).abs() < 1e-3);
        let closed_bit = DamageGate { target_1440: 0x00, ..gate };
        assert_eq!(resolve_4751e0_on_hp(&e5, 100, 30000, None, &closed_bit).2, 100);
        let closed_1180 = DamageGate { target_1180: 1, ..gate };
        assert_eq!(resolve_4751e0_on_hp(&e5, 100, 30000, None, &closed_1180).2, 100);
        // gate 位 0x10 不算通过（必须 0x20）。
        assert!(!(DamageGate { target_1440: 0x10, ..gate }).open());
        assert!(gate.open());
    }

    #[test]
    fn gate_closed_hit_still_deactivates_shot_but_does_not_reduce_hp() {
        let mut shots = WeaponShots::default();
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0, 0.0, 0.0], 3500.0), 0).unwrap();
        let mut target = sphere_target([0.0, 0.0, 1000.0], 10.0);
        let closed = DamageGate { ctx_8852: 0, target_1440: 0, target_1180: 0 };
        let mut hits = Vec::new();
        for i in 1..=60u64 {
            hits.extend(shots.advance(DT, i, 1, &mut target, &closed, None));
        }
        assert_eq!(hits.len(), 1);
        assert_eq!(shots.hits, 1);
        assert_eq!(shots.hits_gate_closed, 1);
        assert_eq!(shots.hits_hp_applied, 0);
        assert_eq!(shots.hit_damage_total, 0);
        assert_eq!(target.hp, 30000, "门关 → HP 不减");
        assert!(target.alive);
        assert!(!hits[0].gate_open && !hits[0].hp_applied && hits[0].dmg == 315);
        assert!(!shots.shots[0].active);
    }

    #[test]
    fn target_dead_expires_inflight_shots_without_damage() {
        let mut shots = WeaponShots::default();
        shots.spawn_event(event_with_dir([0.0, 0.0, 1.0], [0.0; 3], 3500.0), 0).unwrap();
        let mut target = sphere_target([0.0, 0.0, 1000.0], 10.0);
        target.alive = false;
        target.hp = 0;
        let gate = open_gate();
        let hits = shots.advance(DT, 1, 1, &mut target, &gate, None);
        assert!(hits.is_empty());
        assert_eq!(shots.expired_target_dead, 1);
        assert_eq!(shots.shots[0].end, ShotEnd::TargetDead);
        assert!(!shots.shots[0].active);
        assert_eq!(shots.hits, 0);
    }

    #[test]
    fn deterministic_replay_produces_bit_identical_trajectories_and_hits() {
        fn run() -> (Vec<([f32; 3], [f32; 3], f32, f32)>, u64, u64, i64) {
            let mut fc = WeaponFireControl::we200();
            fc.preheat = 0.099;
            let mut shots = WeaponShots::default();
            let mut target = ShotTargetState {
                alive: true,
                sphere: TargetSphere { center: [0.0, 0.0, 1000.0], radius: 80.0 },
                hp: 30000,
                max_hp: 30000,
            };
            let gate = open_gate();
            let src = real_mu101_source();
            let tgt = real_mu201_target();
            let mut traj = Vec::new();
            for f in 0..240u64 {
                let inp = straight_inputs([0.0, 0.0, 1000.0], 10000);
                // 先推进已存在弹体，再 tick 火控生成新弹（与 scene 顺序一致）。
                let _ = shots.advance(DT, f, 1, &mut target, &gate, None);
                let tick = fc.tick(&inp, DT);
                for c in &tick.candidates {
                    if c.fired {
                        shots.spawn_from_candidate(c, f, &src, &tgt, 0);
                    }
                }
                for s in &shots.shots {
                    traj.push((s.pos, s.dir, s.age, s.traveled));
                }
            }
            (traj, shots.spawned, shots.hits, target.hp)
        }
        let a = run();
        let b = run();
        assert_eq!(a.0.len(), b.0.len());
        assert_eq!(a.0.len(), a.0.len());
        assert!(!a.0.is_empty(), "应有弹体轨迹");
        for (i, (x, y)) in a.0.iter().zip(b.0.iter()).enumerate() {
            assert_eq!(x.0.map(f32::to_bits), y.0.map(f32::to_bits), "pos bits 不一致 @{i}");
            assert_eq!(x.1.map(f32::to_bits), y.1.map(f32::to_bits), "dir bits 不一致 @{i}");
            assert_eq!(x.2.to_bits(), y.2.to_bits(), "age bits 不一致 @{i}");
            assert_eq!(x.3.to_bits(), y.3.to_bits(), "traveled bits 不一致 @{i}");
        }
        assert_eq!(a.1, b.1, "spawned 一致");
        assert!(a.1 > 0, "240 tick 内应至少发 1 弹");
        assert_eq!(a.2, b.2, "hits 一致");
        assert_eq!(a.3, b.3, "HP 一致");
        // 一致重跑：HP 变化 = 315 × 命中数（扣血门开）。半径 80 远大于散布侧偏（≤~25）→ 必有命中。
        assert!(a.2 > 0, "目标半径 80 在 1000 处、散布 ≤2° → 应有命中：hits={}", a.2);
        assert_eq!(a.3, 30000 - 315 * a.2 as i64, "HP 递减=315×命中数");
    }
}
