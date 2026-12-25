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

    /// docs/245 §5.1 C / docs/271 §4.3：由**参数化武器 profile**（WE670、WE100 等）的成功候选构造事件。
    ///
    /// 与 [`Self::from_candidate`] 逐字段同构，但 `E+0` / `E+4` / `E+8` / `E+16` / `E+20` /
    /// `E+48` / `E+136` / `E+148` / `E+152` 全部来自 `profile`（**不把 WE670/WE200 的 FX 写死给
    /// 其他武器**；WE100 用 `SmallShell` 的命中 CEffect 与自己的 `SLGSE_hit06_`）。
    /// `E+68`/`E+72` 仍取候选的 RNG 结果（PI2001 非确定，见 `BarrelCandidate::rng_substituted`）。
    pub(crate) fn from_profile_candidate(
        cand: &BarrelCandidate,
        profile: &super::weapon::WeaponProfile,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
    ) -> Option<Self> {
        if !cand.fired {
            return None;
        }
        let dir = cand.fire_dir;
        let range = profile.max_range;
        Some(Self {
            slot: cand.slot,
            barrel: cand.barrel,
            weapon_type: profile.code,
            class_mask: profile.class_mask,
            power: profile.power,
            fuel_cost: profile.fuel_cost,
            speed: profile.bullet_speed,
            max_age: profile.lead_max,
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
            hit_ceffect: profile.hit_ceffect,
            hit_se: profile.hit_se,
            e208: WE200_EVENT_E208,
        })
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
// docs/271 §3.4 / docs/274：WE400 零弹速 CShot 的即时线段-球（4751E0 P L81236–81248）
// ---------------------------------------------------------------------------

/// `4751E0` 零速支的阈值：`*(float*)(this+448) < 0.000099999997`（P L80895 / L81236）。
pub(crate) const WE400_ZERO_SPEED_EPS: f32 = 0.000_099_999_997;

/// `4751E0` 零弹速支的**唯一几何**（P L81236–81248）：
///
/// * 起点 `a = CShot+500`（`4748C0` P L80225 初值 = `CShot+88` muzzlePos）；
/// * 终点 `b = a + CShot+488`（`4748C0` P L80350–80356 零速时把 `E+128 = max_range × dir`
///   复制到 `CShot+488..496`；本切片事件对应 `event.range_dir`）；
/// * 球心 `target+88`（本切片 `TargetSphere.center`）；
/// * 半径 `*(float*)(target+48) × 0.5`（P L81236/L81247；本切片 `TargetSphere.radius × 0.5`，
///   即真实模型世界包围球半径的一半）。**不是**移动弹的 `radius + self_radius` 整球，
///   也没有自半径。
///
/// `sub_431650`（VA `0x00431650..0x00431A56`，P L37330–37468）对有限线段 `[a,b]` 与球求交：
/// 判别式 `<0` 返回 0；两根同侧（两端点都在球外且同侧）返回 0；否则返回 1。本函数复用
/// [`TargetSphere::segment_hit`] 的有限线段-球最近点/进入点实现，只把有效半径换成 `R×0.5`。
/// 纯几何：不含 `+528` 单次门、不结算伤害、不创建 CEffect/SE。
pub(crate) fn zero_speed_cshot_hit(
    start: [f32; 3],
    range_dir: [f32; 3],
    target: &TargetSphere,
) -> Option<SegmentHit> {
    let end = [
        start[0] + range_dir[0],
        start[1] + range_dir[1],
        start[2] + range_dir[2],
    ];
    let half_radius_sphere = TargetSphere {
        center: target.center,
        radius: (target.radius * 0.5).max(0.0),
    };
    half_radius_sphere.segment_hit(start, end, 0.0)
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

    /// docs/245 §5.1 C / docs/271 §4.3：由 **参数化武器 profile**（WE670、WE100 等）的 `fired` 候选生成弹体。
    ///
    /// 与 [`Self::spawn_from_candidate`] 的差别只有**参数来源**：`E+0` 类型字 = `profile.code`
    /// （WE670 = `0x0670`，**绝不**塞进 WE200 的 `0x0200`）、`E+8` power = `profile.power`、
    /// `E+16` fuel = `profile.fuel_cost`、`E+20` speed = `profile.bullet_speed`、
    /// `E+48` max_age = `profile.lead_max`（= `weapon+216`）、`E+136` range = `profile.max_range`、
    /// `E+148`/`E+152` = **本 profile 自己的**命中 CEffect/SE 符号名、`E+4` mask = `profile.class_mask`。
    /// **伤害公式仍然只有一份**（`raw_4751e0_with`），事件里的双方系数照传。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_from_profile_candidate(
        &mut self,
        cand: &BarrelCandidate,
        frame: u64,
        profile: &super::weapon::WeaponProfile,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
    ) -> Option<u64> {
        if !cand.fired {
            return None;
        }
        let event = We200Event::from_profile_candidate(cand, profile, src, tgt, muzzle_frame_id)?;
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
            // docs/274：WE400 零弹速 CShot（`CShot+448 < eps`）走 4751E0 P L81236–81679：
            // 不积分位置；每 tick 用 `CShot+500 → +500 + CShot+488` 的**有限线段**对
            // `目标半径×0.5` 的球判交；命中仅首次（`CShot+528==0`）结算 4751E0；未命中时
            // CShot 原地保留，直到 `+84=E+48` 的寿命（本切片 age ≥ max_age → MaxAge）。
            // 原版命中后对象可能仍存活到寿命末（仅 +528 锁伤害）；本子集在首次命中后即
            // 置 inactive（等价于不再结算，少的是视觉对象存续，不是伤害次数）。
            if self.shots[idx].speed < WE400_ZERO_SPEED_EPS {
                let (prev, dir, age_before, max_age, range_dir) = {
                    let s = &self.shots[idx];
                    (s.pos, s.dir, s.age, s.max_age, s.event.range_dir)
                };
                let age = age_before + dt;
                let hit = zero_speed_cshot_hit(prev, range_dir, &target.sphere);
                if let Some(h) = hit {
                    let (raw, dmg, hp_after, killed, v53, hp_ratio) = {
                        let e = &self.shots[idx].event;
                        let hp_ratio =
                            if target.max_hp > 0 { target.hp as f32 / target.max_hp as f32 } else { 0.0 };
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
                    let hit_record = {
                        let s = &mut self.shots[idx];
                        s.age = age;
                        s.prev_pos = prev;
                        // 原版零速支不改 CShot+500；命中点只进 +516..524/CEffect。
                        s.pos = prev;
                        s.traveled = 0.0;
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
                            speed: 0.0,
                            dir,
                            prev_pos: prev,
                            hit_pos: h.pos,
                            traveled: 0.0,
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
                // 未命中：零弹速 CShot 不位移、不累计 traveled；只推进 age，寿命到才失效。
                let mut end = ShotEnd::Active;
                if age >= max_age {
                    end = ShotEnd::MaxAge;
                }
                let shot = &mut self.shots[idx];
                shot.age = age;
                shot.prev_pos = prev;
                shot.pos = prev;
                shot.traveled = 0.0;
                if end != ShotEnd::Active {
                    shot.active = false;
                    shot.end = end;
                    if end == ShotEnd::MaxAge {
                        self.expired_max_age += 1;
                    }
                    self.end_log.push((shot.id, end));
                }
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
// docs/237（仅 debug-tools）：槽3 WE202 中型导弹弹体（CShot 748B 的 debug 近似）
// ---------------------------------------------------------------------------
//
// 真值来源 docs/236 §5.2/§5.3/§5.4/§5.5/§6：
// * 出生：pos = 真实 muzzle04_1 世界位置（E+116），初始方向 = dirSpread（= dirRaw），初速 250（E+20），
//   寿命 E+48 = weapon+216 = 30s，最大/最小速度 800/250（CShot+120/+124），加速 ±250/s（+204），
//   最大转向角速率 45°/s（CShot+452 = weapon+188 = 0.78539813），目标偏移随机点 CShot+600..608。
// * 每 tick：仅 `age < 20s (2/3×30)` 且目标存活时制导：
//     aimPoint = target.pos + targetWorld3x3 × offset_local（offset 长度 ≤ 0.5×包围球半径，确定性替代）
//     dirTo = normalize(aimPoint − pos)；angle = acos(clamp(dir·dirTo))
//     angle ≤ 135° → accel = +250；>135° → accel = −250
//     angle > dt·45°/s → 绕 normalize(dir×dirTo) 轴角旋转 dt·45°/s；否则直接对齐 dirTo
//   位置积分 `pos += dir·speed_old·dt`（455C20 用旧速度；朝向已在本 tick 制导更新）；
//   `speed_new = clamp(speed_old + accel·dt, 250, 800)`；生成当 tick age=0 不前进（与 WE200 同约定）。
// * `age ≥ 20s`：不再制导/加速（保持当前航向与速度直飞，**明确近似**：原版 4751E0 仅闭合前 20s 归巢块，
//   后续仅知由 455C20 积分；这里取“无制导、无加速度、恒速直线”最保守近似）。
// * 命中：仅对记录的唯一目标做线段(prev→new)-MU201 真实模型包围球（半径 166.4759 + 自半径 0）判交；
//   命中一次即弹死；**无 AOE/近炸/多目标**。伤害走同一 `4751E0` f32 公式：2×4000×0.35×1.5=4200。
// * 目标死亡 → TargetDead；age ≥ 30s → MaxAge（近似：原版 CShot 寿命到期销毁路径未闭合，docs/236 §8.4）。
// * 省略（明确标注，非 1:1）：wobble CShot+712..740（摆尾三角包络）、原版进程 RNG/随机表序列、748B CShot
//   布局、sub_434B60 几何碰撞；目标偏移用确定性替身 RNG（每枚导弹固定）。

pub(crate) const WE202_EVENT_WEAPON_TYPE: u16 = 0x0202;
pub(crate) const WE202_EVENT_MAX_AGE: f32 = 30.0;
pub(crate) const WE202_EVENT_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_MiddleExplosion000";
pub(crate) const WE202_EVENT_HIT_SE: &str = "SLGSE_hit03_";
/// 弹体自半径（原版 CShot 几何未取证；与 WE200 同样按 0）。
pub(crate) const WE202_SHOT_SELF_RADIUS: f32 = 0.0;
/// 制导仅前 2/3 寿命：30 × 2/3 = 20s。
pub(crate) const WE202_GUIDANCE_END_AGE: f32 = 20.0;
/// 最大转向角速率 45°/s = 0.78539813 rad/s（`weapon+188`）。
pub(crate) const WE202_TURN_ANGLE_RATE: f32 = 0.785_398_13;
/// 加速/减速 ±250/s（`weapon+204`）。
pub(crate) const WE202_SPEED_ACCEL: f32 = 250.0;
pub(crate) const WE202_SPEED_MAX: f32 = 800.0;
pub(crate) const WE202_SPEED_MIN: f32 = 250.0;
/// 初速 250（`weapon+184` / E+20）。
pub(crate) const WE202_INITIAL_SPEED: f32 = 250.0;
/// 加速/减速角阈值：angle > 0.75π(135°) 减速，否则加速（E+44 / `CShot+472`）。
pub(crate) const WE202_ACCEL_ANGLE_LIMIT: f32 = 0.75 * std::f32::consts::PI;

fn we202_dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn we202_cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn we202_norm(v: [f32; 3]) -> [f32; 3] {
    let l = we202_dot(v, v).sqrt();
    if l > 1e-20 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}
fn we202_rot_axis(v: [f32; 3], axis: [f32; 3], ang: f32) -> [f32; 3] {
    let a = we202_norm(axis);
    let c = ang.cos();
    let s = ang.sin();
    let cr = we202_cross(a, v);
    let d = we202_dot(a, v) * (1.0 - c);
    [
        v[0] * c + cr[0] * s + a[0] * d,
        v[1] * c + cr[1] * s + a[1] * d,
        v[2] * c + cr[2] * s + a[2] * d,
    ]
}

/// SplitMix64（确定性替代 RNG；**非**原版 ctx+504 随机表）。
fn we202_mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
fn we202_unit(st: &mut u64) -> f32 {
    *st = st.wrapping_add(0x9E37_79B9_7F4A_7C15);
    ((we202_mix64(*st) >> 40) as f32) / ((1u32 << 24) as f32)
}

/// 第 `shot_id` 枚导弹在目标**局部空间**的固定随机偏移（原版 CShot+600..608 的确定性替身）。
///
/// 原版：方向 = 三次 `(byte+1)/256` 组成向量归一；长度 = 半径 × `(byte+1)/512` ∈ (0, 0.5R]
/// （docs/236 §5.3）。这里用 SplitMix64(shot_id) 生成单位方向与长度因子（∈(0,0.5]），
/// 同一枚导弹每 tick/每次重跑恒定；不参与伤害/火控。返回值是目标局部坐标，瞄准点须再乘
/// 目标世界矩阵 3×3 并加 target.pos（见 [`We202Missiles::advance`]）。
pub(crate) fn we202_target_offset_local(shot_id: u64, target_radius: f32) -> [f32; 3] {
    let mut st = we202_mix64(shot_id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x575E_3230_324F_4646);
    // 单位球内均匀方向（三个均匀数 → 归一）。
    let ux = 2.0 * we202_unit(&mut st) - 1.0;
    let uy = 2.0 * we202_unit(&mut st) - 1.0;
    let uz = 2.0 * we202_unit(&mut st) - 1.0;
    let dir = we202_norm([ux, uy, uz]);
    // 长度因子 v60 ∈ (0, 0.5]：直接用 (0,1] 均匀数 × 0.5（对应原版 (byte+1)/512 的值域）。
    let k = 0.5 * (we202_unit(&mut st) + 1.0 / 256.0).min(1.0);
    let r = target_radius.max(0.0) * k;
    [dir[0] * r, dir[1] * r, dir[2] * r]
}

/// 由 WE202 成功候选构造事件快照（复用 `We200Event` 结构以走同一 `4751E0` 伤害纯函数）。
pub(crate) fn we202_event_from_candidate(
    cand: &BarrelCandidate,
    src: &We200SourceCoeffs,
    tgt: &We200TargetCoeffs,
    muzzle_frame_id: u16,
) -> Option<We200Event> {
    if !cand.fired {
        return None;
    }
    let dir = cand.fire_dir;
    Some(We200Event {
        slot: cand.slot,
        barrel: cand.barrel,
        weapon_type: WE202_EVENT_WEAPON_TYPE,
        class_mask: super::weapon::WE202_CLASS_MASK,
        power: super::weapon::WE202_POWER,
        fuel_cost: super::weapon::WE202_FUEL_COST,
        speed: super::weapon::WE202_BULLET_SPEED,
        max_age: WE202_EVENT_MAX_AGE,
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
        // E+128 = +160 maxRange × dir（WE202 的射程上限只用于火控候选门，不走 CShot+488 近炸）。
        range_dir: dir.map(|v| v * super::weapon::WE202_MAX_RANGE),
        muzzle_frame_id,
        range: super::weapon::WE202_MAX_RANGE,
        e140: 0,
        // E+144 = !owner+1156 && weapon+392 → 1（WE202 +392=1；仅记录，不回 SP）。
        e144: super::weapon::WE202_WEAPON_392,
        hit_ceffect: WE202_EVENT_HIT_CEFFECT,
        hit_se: WE202_EVENT_HIT_SE,
        e208: 0,
    })
}

/// 一枚 WE202 中型导弹（**不是**原版 748B CShot 内存对象；结构体 debug 近似）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We202Missile {
    pub id: u64,
    pub slot: usize,
    pub barrel: usize,
    pub born_frame: u64,
    pub spawn_pos: [f32; 3],
    pub prev_pos: [f32; 3],
    pub pos: [f32; 3],
    /// 当前速度方向（单位向量；每 tick 制导后更新）。
    pub dir: [f32; 3],
    /// 当前速度大小（初速 250；制导期间 ±250/s；clamp [250,800]）。
    pub speed: f32,
    /// 年龄（秒；生成当 tick = 0，之后每 tick += dt）。
    pub age: f32,
    /// 累计飞行距离（世界单位；诊断/日志）。
    pub traveled: f32,
    pub active: bool,
    pub end: ShotEnd,
    /// 目标局部空间固定随机偏移（CShot+600..608 的确定性替身；长度 ≤ 0.5R）。
    pub offset_local: [f32; 3],
    /// 本 tick/最近一次制导时的目标瞄准点（target.pos + R×offset）。
    pub aim_point: [f32; 3],
    /// 本 tick 制导前的当前方向与期望方向夹角（rad；未制导 = 0）。
    pub last_angle_rad: f32,
    /// 本 tick 写入 CShot+116 的加速度（+250 / −250 / 0）。
    pub last_accel: f32,
    /// 最近一 tick 航向实际改变角（rad；诊断，≤ dt×45°/s）。
    pub last_turn_rad: f32,
    pub guidance_ticks: u32,
    pub event: We200Event,
}

impl We202Missile {
    pub(crate) fn step_len(&self, dt: f32) -> f32 {
        self.speed * dt
    }
}

/// 一次 WE202 命中的完整记录（日志/测试/快照共用）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We202Hit {
    pub shot_id: u64,
    pub slot: usize,
    pub barrel: usize,
    pub born_frame: u64,
    pub hit_frame: u64,
    pub state: u8,
    pub age: f32,
    pub speed: f32,
    pub dir: [f32; 3],
    pub prev_pos: [f32; 3],
    pub hit_pos: [f32; 3],
    pub traveled: f32,
    pub target_center: [f32; 3],
    pub target_radius: f32,
    pub aim_point: [f32; 3],
    pub offset_local: [f32; 3],
    pub closest_distance: f32,
    pub hp_ratio: f32,
    pub v53: f32,
    pub raw: f32,
    pub dmg: i64,
    pub hp_before: i64,
    pub hp_after: i64,
    pub gate_open: bool,
    pub hp_applied: bool,
    pub killed: bool,
    pub self_radius: f32,
    pub e68: u32,
    pub e72: u32,
    pub a964: f32,
    pub attack_a988: f32,
    pub sp_ratio_a564: f32,
    pub power: f32,
}

/// WE202 弹体系统（按生成顺序保存全部导弹；active=false 的保留作轨迹/测试记录）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct We202Missiles {
    pub missiles: Vec<We202Missile>,
    pub next_id: u64,
    pub spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hits_gate_closed: u64,
    pub hit_damage_total: i64,
    pub hit_formula_damage_total: i64,
    pub expired_max_age: u64,
    pub expired_target_dead: u64,
    pub hit_log: Vec<We202Hit>,
    pub end_log: Vec<(u64, ShotEnd)>,
    /// 诊断：观测到的速度上/下界与最大单 tick 转向角（应 ≤800 / ≥250 / ≤45°/s·dt）。
    pub max_speed_seen: f32,
    pub min_speed_seen: f32,
    pub max_turn_step_rad: f32,
    /// 最后一次 `advance` 实际产生的命中（供 scene 逐 tick 取用；不参与规则）。
    pub last_hits: Vec<We202Hit>,
}

impl We202Missiles {
    /// 由 `fired` 候选生成导弹（born at 478A80 之后：age=0、pos=spawn_pos=muzzlePos、初速 250）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_from_candidate(
        &mut self,
        cand: &BarrelCandidate,
        frame: u64,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
        target_radius: f32,
    ) -> Option<u64> {
        if !cand.fired {
            return None;
        }
        let event = we202_event_from_candidate(cand, src, tgt, muzzle_frame_id)?;
        let id = self.next_id;
        let offset_local = we202_target_offset_local(id, target_radius);
        Some(self.spawn_event(event, offset_local, frame))
    }

    /// 由事件快照直接生成导弹（测试用；初速恒 250、pos=muzzlePos）。
    pub(crate) fn spawn_event(&mut self, event: We200Event, offset_local: [f32; 3], frame: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let p = event.muzzle_pos;
        let dir = we202_norm(event.dir);
        let speed = WE202_INITIAL_SPEED;
        self.missiles.push(We202Missile {
            id,
            slot: event.slot,
            barrel: event.barrel,
            born_frame: frame,
            spawn_pos: p,
            prev_pos: p,
            pos: p,
            dir,
            speed,
            age: 0.0,
            traveled: 0.0,
            active: true,
            end: ShotEnd::Active,
            offset_local,
            aim_point: [0.0; 3],
            last_angle_rad: 0.0,
            last_accel: 0.0,
            last_turn_rad: 0.0,
            guidance_ticks: 0,
            event,
        });
        self.spawned += 1;
        id
    }

    pub(crate) fn active_count(&self) -> usize {
        self.missiles.iter().filter(|m| m.active).count()
    }

    /// 目标世界矩阵 3×3 乘局部偏移：`R × v`（行主序 rows[r*4+c]；`out[r]=Σ_c R[r][c]·v[c]`）。
    fn rotate_target(rot: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
        [
            rot[0][0] * v[0] + rot[0][1] * v[1] + rot[0][2] * v[2],
            rot[1][0] * v[0] + rot[1][1] * v[1] + rot[1][2] * v[2],
            rot[2][0] * v[0] + rot[2][1] * v[1] + rot[2][2] * v[2],
        ]
    }

    /// 推进一步（每 tick 一次；**只推进调用前已存在的导弹**；本 tick 新生成的 age=0 不前进）。
    ///
    /// `target_rot` = 目标世界矩阵 3×3（行主序，`target.matrix[r*4+c]`），用于把固定局部偏移
    /// 旋到世界空间：`aimPoint = target.pos + R×offset_local`。返回本 tick 新命中列表
    /// （同时存 `last_hits`）。`state` 仅记入命中记录。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        frame: u64,
        state: u8,
        target: &mut ShotTargetState,
        target_pos: [f32; 3],
        target_rot: [[f32; 3]; 3],
        gate: &DamageGate,
        ctx_13292: Option<f32>,
    ) -> Vec<We202Hit> {
        let mut new_hits: Vec<We202Hit> = Vec::new();
        let n = self.missiles.len();
        for idx in 0..n {
            if !self.missiles[idx].active {
                continue;
            }
            if !target.alive || target.hp <= 0 {
                let m = &mut self.missiles[idx];
                m.active = false;
                m.end = ShotEnd::TargetDead;
                self.expired_target_dead += 1;
                self.end_log.push((m.id, ShotEnd::TargetDead));
                continue;
            }
            let (prev, dir_before, speed_before, age_before, traveled_before, offset_local, id, slot, barrel, born_frame) = {
                let m = &self.missiles[idx];
                (m.pos, m.dir, m.speed, m.age, m.traveled, m.offset_local, m.id, m.slot, m.barrel, m.born_frame)
            };
            let age = age_before + dt;
            let guided = age < WE202_GUIDANCE_END_AGE;
            let mut dir = dir_before;
            let mut accel = 0.0_f32;
            let mut angle = 0.0_f32;
            let mut turn_done = 0.0_f32;
            let mut aim_point = [0.0_f32; 3];
            if guided {
                let rot_off = Self::rotate_target(&target_rot, offset_local);
                aim_point = [
                    target_pos[0] + rot_off[0],
                    target_pos[1] + rot_off[1],
                    target_pos[2] + rot_off[2],
                ];
                // 原版 aimPoint = target.pos + targetWorld3x3 × offset（docs/236 §5.4 L80824–80832）。
                let to_aim = [aim_point[0] - prev[0], aim_point[1] - prev[1], aim_point[2] - prev[2]];
                let dir_to = we202_norm(to_aim);
                angle = we202_dot(dir, dir_to).clamp(-1.0, 1.0).acos();
                accel = if angle > WE202_ACCEL_ANGLE_LIMIT {
                    -WE202_SPEED_ACCEL
                } else {
                    WE202_SPEED_ACCEL
                };
                let max_step = dt * WE202_TURN_ANGLE_RATE;
                let new_dir = if angle > max_step {
                    let axis = we202_cross(dir, dir_to);
                    let al = we202_dot(axis, axis).sqrt();
                    if al > 1e-12 {
                        we202_norm(we202_rot_axis(dir, axis, max_step))
                    } else {
                        dir_to
                    }
                } else {
                    dir_to
                };
                turn_done = we202_dot(dir, new_dir).clamp(-1.0, 1.0).acos();
                dir = new_dir;
            }
            // 位置积分：用本 tick 制导后的方向 × 旧速度（455C20 保存旧速度积分）。
            let step = speed_before * dt;
            let new_pos = [prev[0] + dir[0] * step, prev[1] + dir[1] * step, prev[2] + dir[2] * step];
            // 命中：线段 prev→new 对唯一目标真实包围球（半径 + 自半径 0）。
            let hit = target.sphere.segment_hit(prev, new_pos, WE202_SHOT_SELF_RADIUS);
            if let Some(h) = hit {
                let (raw, dmg, hp_after, killed, v53, hp_ratio) = {
                    let e = &self.missiles[idx].event;
                    let hp_ratio = if target.max_hp > 0 { target.hp as f32 / target.max_hp as f32 } else { 0.0 };
                    let v53 = v53_coeff(hp_ratio, e.t952, ctx_13292).unwrap_or(1.0);
                    let raw = damage_4751e0_raw(e, v53);
                    let dmg = damage_4751e0_int(raw);
                    let gate_open = gate.open();
                    let hp_after = if gate_open && target.hp > 0 {
                        if target.hp > dmg { target.hp - dmg } else { 0 }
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
                let rec = {
                    let m = &mut self.missiles[idx];
                    m.age = age;
                    m.prev_pos = prev;
                    m.pos = h.pos;
                    m.dir = dir;
                    m.speed = speed_before;
                    m.traveled = traveled;
                    m.aim_point = aim_point;
                    m.last_angle_rad = angle;
                    m.last_accel = accel;
                    m.last_turn_rad = turn_done;
                    m.active = false;
                    m.end = ShotEnd::Hit;
                    We202Hit {
                        shot_id: m.id,
                        slot: m.slot,
                        barrel: m.barrel,
                        born_frame: m.born_frame,
                        hit_frame: frame,
                        state,
                        age,
                        speed: speed_before,
                        dir,
                        prev_pos: prev,
                        hit_pos: h.pos,
                        traveled,
                        target_center: target.sphere.center,
                        target_radius: target.sphere.radius,
                        aim_point,
                        offset_local,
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
                        self_radius: WE202_SHOT_SELF_RADIUS,
                        e68: m.event.e68,
                        e72: m.event.e72,
                        a964: m.event.a964,
                        attack_a988: m.event.attack_a988,
                        sp_ratio_a564: m.event.sp_ratio_a564,
                        power: m.event.power,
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
                self.hit_log.push(rec.clone());
                new_hits.push(rec);
                continue;
            }
            // 未命中：整步前进并更新速度。
            let traveled = traveled_before + step;
            let speed_new = (speed_before + accel * dt).clamp(WE202_SPEED_MIN, WE202_SPEED_MAX);
            let mut end = ShotEnd::Active;
            if age >= WE202_EVENT_MAX_AGE {
                end = ShotEnd::MaxAge;
            }
            let m = &mut self.missiles[idx];
            m.age = age;
            m.prev_pos = prev;
            m.pos = new_pos;
            m.dir = dir;
            m.speed = speed_new;
            m.traveled = traveled;
            m.aim_point = aim_point;
            m.last_angle_rad = angle;
            m.last_accel = accel;
            m.last_turn_rad = turn_done;
            if guided {
                m.guidance_ticks += 1;
            }
            self.max_speed_seen = self.max_speed_seen.max(speed_new);
            if self.min_speed_seen == 0.0 || speed_new < self.min_speed_seen {
                self.min_speed_seen = speed_new;
            }
            self.max_turn_step_rad = self.max_turn_step_rad.max(turn_done);
            if end != ShotEnd::Active {
                m.active = false;
                m.end = end;
                self.expired_max_age += 1;
                self.end_log.push((m.id, end));
            }
        }
        self.last_hits = new_hits.clone();
        new_hits
    }
}

// ---------------------------------------------------------------------------
// docs/271 §1.1/§2.2/§3.1–§3.3 + docs/275：WE821「反舰导弹」独立垂直切片（制导弹体）
// ---------------------------------------------------------------------------
//
// WE821 与 WE202 同属普通 `Wepon1` 链的 `MS2F` 制导导弹（`4751E0` 的 `+452>eps`、
// `age < life*2/3` 转向支），但**表值不同**，不是 WE202 换皮：
//   `#17=300` 初速、`#19=20s` 寿命、`#18=20°/s` 转向、`#35/#36/#37=600/300/100` 加减速、
//   `#38/#39=0.25/0.75`（加速/减速角阈值）、`#60..#68=0` 无 wobble 块。
// 本实现照既有 WE202 调试近似结构另建 WE821 专用最小类型，**不改** `We202Missiles`。
// 省略并明确标注：原版进程 RNG/`ctx+504/+508`、748B CShot 布局、`sub_434B60` 几何碰撞、
// wobble（WE821 表值也全 0）、二级数组挂载/渲染/飞行 SE（`#199..#213`，docs/275 §1.4）。
// 目标偏移仍用确定性替身（长度≤0.5R），不是原版随机序列。

/// WE821 `E+48` / `weapon+216` 寿命 = 20s。
pub(crate) const WE821_EVENT_MAX_AGE: f32 = 20.0;
/// 弹体自半径（原版 CShot 几何未取证；与 WE202/WE200 同按 0）。
pub(crate) const WE821_SHOT_SELF_RADIUS: f32 = 0.0;
/// 制导仅前 2/3 寿命：`20 × 0.6666667 ≈ 13.333334s`（P L80768 的 `life*0.6666667 > age`）。
pub(crate) const WE821_GUIDANCE_END_AGE: f32 = 20.0 * 0.666_666_7;
/// `weapon+188` 最大转向角速率 = 20°/s ≈ 0.34906585 rad/s（`CShot+452`）。
pub(crate) const WE821_TURN_ANGLE_RATE: f32 = 0.349_065_85;
/// `weapon+204` 加速度 = `#37=100`/s（±100）。
pub(crate) const WE821_SPEED_ACCEL: f32 = 100.0;
/// `weapon+196` 最大速度 = `#35=600`。
pub(crate) const WE821_SPEED_MAX: f32 = 600.0;
/// `weapon+200` 最小速度 = `#36=300`。
pub(crate) const WE821_SPEED_MIN: f32 = 300.0;
/// 初速 = `weapon+184` `#17=300`。
pub(crate) const WE821_INITIAL_SPEED: f32 = 300.0;
/// 加速/减速角阈值 = `0.75π`（135°）：`angle > 135°` 减速 `−100`，否则加速 `+100`。
pub(crate) const WE821_ACCEL_ANGLE_LIMIT: f32 = 0.75 * std::f32::consts::PI;
/// `#213` 二级数组里的飞行 SE 符号（仅资料；触发点/二级数组挂载未闭合，本切片不播）。
#[allow(dead_code)]
pub(crate) const WE821_EVENT_FLY_SE: &str = "SLGSE_flying07_";

/// 第 `shot_id` 枚 WE821 在目标**局部空间**的固定随机偏移（原版 CShot+600..608 的确定性替身）。
/// 与 [`we202_target_offset_local`] 同构造但用 WE821 自己的种子域；长度 ∈ (0, 0.5R]。
pub(crate) fn we821_target_offset_local(shot_id: u64, target_radius: f32) -> [f32; 3] {
    let mut st = we202_mix64(
        shot_id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5758_3231_5F4F_4646,
    );
    let ux = 2.0 * we202_unit(&mut st) - 1.0;
    let uy = 2.0 * we202_unit(&mut st) - 1.0;
    let uz = 2.0 * we202_unit(&mut st) - 1.0;
    let dir = we202_norm([ux, uy, uz]);
    let k = 0.5 * (we202_unit(&mut st) + 1.0 / 256.0).min(1.0);
    let r = target_radius.max(0.0) * k;
    [dir[0] * r, dir[1] * r, dir[2] * r]
}

/// 一枚 WE821 反舰导弹（**不是**原版 748B CShot 内存对象；结构体 debug 近似）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We821Missile {
    pub id: u64,
    pub slot: usize,
    pub barrel: usize,
    pub born_frame: u64,
    pub spawn_pos: [f32; 3],
    pub prev_pos: [f32; 3],
    pub pos: [f32; 3],
    /// 当前速度方向（单位向量；每 tick 制导后更新）。
    pub dir: [f32; 3],
    /// 当前速度大小（初速 300；制导期间 ±100/s；clamp [300,600]）。
    pub speed: f32,
    /// 年龄（秒；生成当 tick = 0，之后每 tick += dt）。
    pub age: f32,
    /// 累计飞行距离（世界单位；诊断/日志）。
    pub traveled: f32,
    pub active: bool,
    pub end: ShotEnd,
    /// 目标局部空间固定随机偏移（CShot+600..608 的确定性替身；长度 ≤ 0.5R）。
    pub offset_local: [f32; 3],
    /// 本 tick/最近一次制导时的目标瞄准点（target.pos + R×offset）。
    pub aim_point: [f32; 3],
    /// 本 tick 制导前的当前方向与期望方向夹角（rad；未制导 = 0）。
    pub last_angle_rad: f32,
    /// 本 tick 写入 CShot+116 的加速度（+100 / −100 / 0）。
    pub last_accel: f32,
    /// 最近一 tick 航向实际改变角（rad；诊断，≤ dt×20°/s）。
    pub last_turn_rad: f32,
    pub guidance_ticks: u32,
    pub event: We200Event,
}

impl We821Missile {
    pub(crate) fn step_len(&self, dt: f32) -> f32 {
        self.speed * dt
    }
}

/// 一次 WE821 命中的完整记录（日志/测试/快照共用）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We821Hit {
    pub shot_id: u64,
    pub slot: usize,
    pub barrel: usize,
    pub born_frame: u64,
    pub hit_frame: u64,
    pub state: u8,
    pub age: f32,
    pub speed: f32,
    pub dir: [f32; 3],
    pub prev_pos: [f32; 3],
    pub hit_pos: [f32; 3],
    pub traveled: f32,
    pub target_center: [f32; 3],
    pub target_radius: f32,
    pub aim_point: [f32; 3],
    pub offset_local: [f32; 3],
    pub closest_distance: f32,
    pub hp_ratio: f32,
    pub v53: f32,
    pub raw: f32,
    pub dmg: i64,
    pub hp_before: i64,
    pub hp_after: i64,
    pub gate_open: bool,
    pub hp_applied: bool,
    pub killed: bool,
    pub self_radius: f32,
    pub e68: u32,
    pub e72: u32,
    pub a964: f32,
    pub attack_a988: f32,
    pub sp_ratio_a564: f32,
    pub power: f32,
}

/// WE821 弹体系统（按生成顺序保存全部导弹；active=false 的保留作轨迹/测试记录）。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct We821Missiles {
    pub missiles: Vec<We821Missile>,
    pub next_id: u64,
    pub spawned: u64,
    pub hits: u64,
    pub hits_hp_applied: u64,
    pub hits_gate_closed: u64,
    pub hit_damage_total: i64,
    pub hit_formula_damage_total: i64,
    pub expired_max_age: u64,
    pub expired_target_dead: u64,
    pub hit_log: Vec<We821Hit>,
    pub end_log: Vec<(u64, ShotEnd)>,
    /// 诊断：观测到的速度上/下界与最大单 tick 转向角（应 ≤600 / ≥300 / ≤20°/s·dt）。
    pub max_speed_seen: f32,
    pub min_speed_seen: f32,
    pub max_turn_step_rad: f32,
    /// 最后一次 `advance` 实际产生的命中（供 scene 逐 tick 取用；不参与规则）。
    pub last_hits: Vec<We821Hit>,
}

impl We821Missiles {
    /// 由 `fired` 候选生成导弹：事件用 `from_profile_candidate(WE821)`，初速 300、pos=muzzlePos。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn spawn_from_candidate(
        &mut self,
        cand: &BarrelCandidate,
        frame: u64,
        src: &We200SourceCoeffs,
        tgt: &We200TargetCoeffs,
        muzzle_frame_id: u16,
        target_radius: f32,
    ) -> Option<u64> {
        if !cand.fired {
            return None;
        }
        let event = We200Event::from_profile_candidate(
            cand,
            &super::weapon::WE821,
            src,
            tgt,
            muzzle_frame_id,
        )?;
        let id = self.next_id;
        let offset_local = we821_target_offset_local(id, target_radius);
        Some(self.spawn_event(event, offset_local, frame))
    }

    /// 由事件快照直接生成导弹（测试用；初速恒 300、pos=muzzlePos、age=0）。
    pub(crate) fn spawn_event(&mut self, event: We200Event, offset_local: [f32; 3], frame: u64) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let p = event.muzzle_pos;
        let dir = we202_norm(event.dir);
        let speed = WE821_INITIAL_SPEED;
        self.missiles.push(We821Missile {
            id,
            slot: event.slot,
            barrel: event.barrel,
            born_frame: frame,
            spawn_pos: p,
            prev_pos: p,
            pos: p,
            dir,
            speed,
            age: 0.0,
            traveled: 0.0,
            active: true,
            end: ShotEnd::Active,
            offset_local,
            aim_point: [0.0; 3],
            last_angle_rad: 0.0,
            last_accel: 0.0,
            last_turn_rad: 0.0,
            guidance_ticks: 0,
            event,
        });
        self.spawned += 1;
        id
    }

    pub(crate) fn active_count(&self) -> usize {
        self.missiles.iter().filter(|m| m.active).count()
    }

    /// 目标世界矩阵 3×3 乘局部偏移（行主序 rows[r*4+c]；`out[r]=Σ_c R[r][c]·v[c]`）。
    fn rotate_target(rot: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
        [
            rot[0][0] * v[0] + rot[0][1] * v[1] + rot[0][2] * v[2],
            rot[1][0] * v[0] + rot[1][1] * v[1] + rot[1][2] * v[2],
            rot[2][0] * v[0] + rot[2][1] * v[1] + rot[2][2] * v[2],
        ]
    }

    /// 推进一步（每 tick 一次；调用方须先推进旧弹、再生成当 tick 新弹；新弹 age=0 不下沉）。
    ///
    /// 顺序照 WE202 既有调试近似（docs/236 §5.4）：`age<2/3 寿命` 且目标存活时制导：
    ///   aimPoint = target.pos + targetWorld3x3 × offset_local；
    ///   angle = acos(dir·dirTo)；`angle>135° → accel=−100`，否则 `+100`；
    ///   转向 ≤ dt×20°/s（先绕 dir×dirTo 轴转，差值小于一步则对齐）；
    ///   位置用转向后的方向 × **旧速度** × dt（`sub_455C20` 旧速度积分）；
    ///   未命中后 `speed_new=clamp(speed_old+accel·dt,300,600)`。
    /// 命中：仅对唯一目标做线段(prev→new)-包围球判交，命中一次即弹死；同一 `4751E0` f32 伤害。
    /// `age≥20s → MaxAge`（不按累计距离 Range 失效；射程只用于火控候选门）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn advance(
        &mut self,
        dt: f32,
        frame: u64,
        state: u8,
        target: &mut ShotTargetState,
        target_pos: [f32; 3],
        target_rot: [[f32; 3]; 3],
        gate: &DamageGate,
        ctx_13292: Option<f32>,
    ) -> Vec<We821Hit> {
        let mut new_hits: Vec<We821Hit> = Vec::new();
        let n = self.missiles.len();
        for idx in 0..n {
            if !self.missiles[idx].active {
                continue;
            }
            if !target.alive || target.hp <= 0 {
                let m = &mut self.missiles[idx];
                m.active = false;
                m.end = ShotEnd::TargetDead;
                self.expired_target_dead += 1;
                self.end_log.push((m.id, ShotEnd::TargetDead));
                continue;
            }
            let (prev, dir_before, speed_before, age_before, traveled_before, offset_local) = {
                let m = &self.missiles[idx];
                (m.pos, m.dir, m.speed, m.age, m.traveled, m.offset_local)
            };
            let age = age_before + dt;
            let guided = age < WE821_GUIDANCE_END_AGE;
            let mut dir = dir_before;
            let mut accel = 0.0_f32;
            let mut angle = 0.0_f32;
            let mut turn_done = 0.0_f32;
            let mut aim_point = [0.0_f32; 3];
            if guided {
                let rot_off = Self::rotate_target(&target_rot, offset_local);
                aim_point = [
                    target_pos[0] + rot_off[0],
                    target_pos[1] + rot_off[1],
                    target_pos[2] + rot_off[2],
                ];
                let to_aim = [aim_point[0] - prev[0], aim_point[1] - prev[1], aim_point[2] - prev[2]];
                let dir_to = we202_norm(to_aim);
                angle = we202_dot(dir, dir_to).clamp(-1.0, 1.0).acos();
                accel = if angle > WE821_ACCEL_ANGLE_LIMIT {
                    -WE821_SPEED_ACCEL
                } else {
                    WE821_SPEED_ACCEL
                };
                let max_step = dt * WE821_TURN_ANGLE_RATE;
                let new_dir = if angle > max_step {
                    let axis = we202_cross(dir, dir_to);
                    let al = we202_dot(axis, axis).sqrt();
                    if al > 1e-12 {
                        we202_norm(we202_rot_axis(dir, axis, max_step))
                    } else {
                        dir_to
                    }
                } else {
                    dir_to
                };
                turn_done = we202_dot(dir, new_dir).clamp(-1.0, 1.0).acos();
                dir = new_dir;
            }
            // 位置积分：本 tick 制导后的方向 × 旧速度（455C20 保存旧速度积分）。
            let step = speed_before * dt;
            let new_pos = [prev[0] + dir[0] * step, prev[1] + dir[1] * step, prev[2] + dir[2] * step];
            // 命中：线段 prev→new 对唯一目标真实包围球（半径 + 自半径 0）。
            let hit = target.sphere.segment_hit(prev, new_pos, WE821_SHOT_SELF_RADIUS);
            if let Some(h) = hit {
                let (raw, dmg, hp_after, killed, v53, hp_ratio) = {
                    let e = &self.missiles[idx].event;
                    let hp_ratio = if target.max_hp > 0 { target.hp as f32 / target.max_hp as f32 } else { 0.0 };
                    let v53 = v53_coeff(hp_ratio, e.t952, ctx_13292).unwrap_or(1.0);
                    let raw = damage_4751e0_raw(e, v53);
                    let dmg = damage_4751e0_int(raw);
                    let gate_open = gate.open();
                    let hp_after = if gate_open && target.hp > 0 {
                        if target.hp > dmg { target.hp - dmg } else { 0 }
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
                let rec = {
                    let m = &mut self.missiles[idx];
                    m.age = age;
                    m.prev_pos = prev;
                    m.pos = h.pos;
                    m.dir = dir;
                    m.speed = speed_before;
                    m.traveled = traveled;
                    m.aim_point = aim_point;
                    m.last_angle_rad = angle;
                    m.last_accel = accel;
                    m.last_turn_rad = turn_done;
                    m.active = false;
                    m.end = ShotEnd::Hit;
                    We821Hit {
                        shot_id: m.id,
                        slot: m.slot,
                        barrel: m.barrel,
                        born_frame: m.born_frame,
                        hit_frame: frame,
                        state,
                        age,
                        speed: speed_before,
                        dir,
                        prev_pos: prev,
                        hit_pos: h.pos,
                        traveled,
                        target_center: target.sphere.center,
                        target_radius: target.sphere.radius,
                        aim_point,
                        offset_local,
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
                        self_radius: WE821_SHOT_SELF_RADIUS,
                        e68: m.event.e68,
                        e72: m.event.e72,
                        a964: m.event.a964,
                        attack_a988: m.event.attack_a988,
                        sp_ratio_a564: m.event.sp_ratio_a564,
                        power: m.event.power,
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
                self.hit_log.push(rec.clone());
                new_hits.push(rec);
                continue;
            }
            // 未命中：整步前进并更新速度。
            let traveled = traveled_before + step;
            let speed_new = (speed_before + accel * dt).clamp(WE821_SPEED_MIN, WE821_SPEED_MAX);
            let mut end = ShotEnd::Active;
            if age >= WE821_EVENT_MAX_AGE {
                end = ShotEnd::MaxAge;
            }
            let m = &mut self.missiles[idx];
            m.age = age;
            m.prev_pos = prev;
            m.pos = new_pos;
            m.dir = dir;
            m.speed = speed_new;
            m.traveled = traveled;
            m.aim_point = aim_point;
            m.last_angle_rad = angle;
            m.last_accel = accel;
            m.last_turn_rad = turn_done;
            if guided {
                m.guidance_ticks += 1;
            }
            self.max_speed_seen = self.max_speed_seen.max(speed_new);
            if self.min_speed_seen == 0.0 || speed_new < self.min_speed_seen {
                self.min_speed_seen = speed_new;
            }
            self.max_turn_step_rad = self.max_turn_step_rad.max(turn_done);
            if end != ShotEnd::Active {
                m.active = false;
                m.end = end;
                self.expired_max_age += 1;
                self.end_log.push((m.id, end));
            }
        }
        self.last_hits = new_hits.clone();
        new_hits
    }
}

// ---------------------------------------------------------------------------
// 单测（纯模块）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modes::slg::weapon::{
        FramePose, WeaponFireControl, WeaponTarget, WeaponTickInputs, OWNER_TYPE_MU101,
    };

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
            owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002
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

#[cfg(test)]
mod we202_tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn src() -> We200SourceCoeffs {
        We200SourceCoeffs {
            sp_ratio_a564: 1.0,
            a960: 0.30,
            a964: 0.50,
            a968: 0.0,
            attack_a988: 0.35,
        }
    }
    fn tgt() -> We200TargetCoeffs {
        We200TargetCoeffs {
            sp_ratio_t564: 0.0,
            armor_t948: 0,
            defense_t980: 0.0,
            t952: 1.0,
        }
    }
    fn mk_event(pos: [f32; 3], dir: [f32; 3]) -> We200Event {
        let s = src();
        let t = tgt();
        let range = 4000.0_f32;
        We200Event {
            slot: 3,
            barrel: 0,
            weapon_type: WE202_EVENT_WEAPON_TYPE,
            class_mask: 0x04,
            power: 4000.0,
            fuel_cost: 1,
            speed: 250.0,
            max_age: WE202_EVENT_MAX_AGE,
            e68: 1,
            e72: 1,
            a984: 0.0,
            attack_a988: s.attack_a988,
            a960: s.a960,
            a964: s.a964,
            a968: s.a968,
            sp_ratio_a564: s.sp_ratio_a564,
            armor_t948: t.armor_t948,
            defense_t980: t.defense_t980,
            t952: t.t952,
            sp_ratio_t564: t.sp_ratio_t564,
            muzzle_pos: pos,
            dir,
            up: [0.0, 1.0, 0.0],
            range_dir: [dir[0] * range, dir[1] * range, dir[2] * range],
            muzzle_frame_id: 0,
            range,
            e140: 0,
            e144: 1,
            hit_ceffect: WE202_EVENT_HIT_CEFFECT,
            hit_se: WE202_EVENT_HIT_SE,
            e208: 0,
        }
    }
    fn rot_identity() -> [[f32; 3]; 3] {
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    }
    fn gate() -> DamageGate {
        DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 }
    }
    fn target_at(center: [f32; 3], radius: f32, hp: i64) -> ShotTargetState {
        ShotTargetState {
            alive: true,
            sphere: TargetSphere { center, radius },
            hp,
            max_hp: 30000,
        }
    }

    #[test]
    fn initial_speed_250_spawn_pose_and_first_step_uses_old_speed() {
        let mut sys = We202Missiles::default();
        let id = sys.spawn_event(mk_event([0.0, 0.0, 100.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 7);
        assert_eq!(id, 0);
        let m0 = &sys.missiles[0];
        assert_eq!(m0.speed, 250.0, "初速 E+20/+112 = 250");
        assert_eq!(m0.pos, [0.0, 0.0, 100.0], "发射位置=真实 muzzle 世界位置");
        assert_eq!(m0.age, 0.0);
        assert_eq!(m0.dir, [0.0, 0.0, 1.0]);
        let mut tgt = target_at([0.0, 0.0, 100000.0], 166.4759, 30000);
        let hits = sys.advance(DT, 8, 2, &mut tgt, [0.0, 0.0, 100000.0], rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        let m = &sys.missiles[0];
        assert!((m.age - DT).abs() < 1e-7);
        // 位置用旧速度 250 × dt（455C20）；加速后速度 = 250 + 250·dt。
        assert!((m.pos[2] - (100.0 + 250.0 * DT)).abs() < 1e-3, "pos.z={}", m.pos[2]);
        assert!((m.speed - (250.0 + 250.0 * DT)).abs() < 1e-3, "speed={}", m.speed);
        assert!(m.speed - 250.0 <= 250.0 * DT + 1e-4, "每 tick 加速 ≤ 250/s·dt");
        assert_eq!(m.last_accel, 250.0);
        assert_eq!(sys.spawned, 1);
        assert_eq!(sys.active_count(), 1);
    }

    #[test]
    fn accelerates_clamped_to_max_800() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let mut tgt = target_at([0.0, 0.0, 1_000_000.0], 1.0, 30000);
        let mut prev = 250.0_f32;
        for i in 0..900 {
            sys.advance(DT, i + 1, 2, &mut tgt, [0.0, 0.0, 1_000_000.0], rot_identity(), &gate(), None);
            let s = sys.missiles[0].speed;
            assert!(s <= 800.0 + 1e-4, "速度不得超过 max 800：{s}");
            assert!(s >= 250.0 - 1e-4, "速度不得低于 min 250：{s}");
            assert!(s - prev <= 250.0 * DT + 1e-3, "每 tick 加速 ≤ 250/s·dt：{}→{}", prev, s);
            prev = s;
        }
        assert!((sys.missiles[0].speed - 800.0).abs() < 1e-4, "最终应夹在 800：{}", sys.missiles[0].speed);
        assert_eq!(sys.max_speed_seen, 800.0);
        assert!(sys.missiles[0].active);
    }

    #[test]
    fn over_135deg_decelerates_and_clamps_to_min_250() {
        let mut sys = We202Missiles::default();
        // 当前方向 −Z，目标在 +Z → 夹角 180° > 135° → accel = −250。
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, -1.0]), [0.0, 0.0, 0.0], 0);
        let mut tgt = target_at([0.0, 0.0, 100000.0], 1.0, 30000);
        let hits = sys.advance(DT, 1, 2, &mut tgt, [0.0, 0.0, 100000.0], rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        let m = &sys.missiles[0];
        assert!(m.last_angle_rad > WE202_ACCEL_ANGLE_LIMIT, "angle={}", m.last_angle_rad);
        assert_eq!(m.last_accel, -250.0, ">135° 减速 −250/s");
        assert_eq!(m.speed, 250.0, "250−250·dt 被 clamp 到 250");
        assert!(m.speed >= 250.0 - 1e-6);
        assert_eq!(sys.min_speed_seen, 250.0);
    }

    #[test]
    fn turn_rate_limited_to_45deg_per_s_axis_angle() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        // 目标在 +X 远处 → 期望方向与当前方向夹角 ≈90°。
        let tp = [100000.0, 0.0, 0.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let before = sys.missiles[0].dir;
        sys.advance(DT, 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        let after = sys.missiles[0].dir;
        let turned = before[2] * after[2] + before[0] * after[0] + before[1] * after[1];
        let turned = turned.clamp(-1.0, 1.0).acos();
        let max_step = DT * 45.0_f32.to_radians();
        assert!(turned > 0.0 && turned <= max_step + 1e-5, "单 tick 转向 {turned} rad > dt×45°/s {max_step}");
        assert!(sys.missiles[0].last_angle_rad > 1.4, "期望方向夹角≈90°: {}", sys.missiles[0].last_angle_rad);
        assert!((sys.missiles[0].last_turn_rad - max_step).abs() < 1e-5, "本 tick 应刚好转满 45°/s×dt");
        assert_eq!(sys.missiles[0].last_accel, 250.0, "≤135° 加速 +250/s");
        assert!(sys.max_turn_step_rad <= max_step + 1e-5);
        // 不允许瞬时转向：转过 dt 后仍明显没有对准 +X。
        assert!(after[0] < 0.05, "不得瞬间对齐：after={after:?}");
        // 连续 30 tick 内每 tick 转向都 ≤ dt×45°/s；累计 ≤ 30×0.75°=22.5°。
        let mut total = turned;
        let mut prev = after;
        for i in 2..=30 {
            sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            let d = sys.missiles[0].dir;
            let a = (prev[0] * d[0] + prev[1] * d[1] + prev[2] * d[2]).clamp(-1.0, 1.0).acos();
            assert!(a <= max_step + 1e-5, "tick {i}: 转向 {a} 超限");
            total += a;
            prev = d;
        }
        assert!(total <= 30.0 * max_step + 1e-4, "前 30 tick 累计转向 {total} 超 45°/s 上限");
        assert!(total > 0.1, "应持续转向");
    }

    #[test]
    fn guidance_only_before_20s_then_flies_straight() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [100000.0, 0.0, 100.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let mut tick = 0u32;
        while sys.missiles[0].age < 20.0 {
            sys.advance(DT, tick as u64 + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            tick += 1;
            assert!(tick < 1300, "应到 20s");
        }
        let m = &sys.missiles[0];
        assert!(m.age >= 20.0 && m.age < 20.0 + DT + 1e-4, "age={}", m.age);
        assert!(m.guidance_ticks > 1000, "制导期间有转向: {}", m.guidance_ticks);
        assert!(m.active);
        let dir20 = m.dir;
        let speed20 = m.speed;
        for k in 0..120 {
            sys.advance(DT, tick as u64 + k + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            let m = &sys.missiles[0];
            assert_eq!(m.dir, dir20, "age≥20s 不再制导：方向必须保持不变");
            assert_eq!(m.speed, speed20, "age≥20s 保持速度直飞（明确近似）");
            assert_eq!(m.last_accel, 0.0, "age≥20s 不再加减速");
            assert_eq!(m.last_angle_rad, 0.0);
            assert_eq!(m.last_turn_rad, 0.0);
        }
        assert!(sys.hits == 0 && sys.missiles[0].active);
    }

    #[test]
    fn lifetime_30s_expires_as_max_age() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 1_000_000.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let mut ticks = 0u64;
        while sys.missiles[0].active && ticks < 5000 {
            ticks += 1;
            sys.advance(DT, ticks, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        }
        assert!(!sys.missiles[0].active, "应在 30s 失效");
        assert_eq!(sys.missiles[0].end, ShotEnd::MaxAge);
        assert!((1800..=1802).contains(&ticks), "30s / (1/60) ≈ 1800 tick（f32 累加可能在 1800 或 1801 tick 到 30s）：ticks={ticks}");
        assert!(sys.missiles[0].age >= 30.0 && sys.missiles[0].age < 30.0 + 0.05, "f32 逐 tick += 1/60 累加误差（~0.016s）age={:?} ticks={ticks} end={:?} active={}", sys.missiles[0].age, sys.missiles[0].end, sys.missiles[0].active);
        assert_eq!(sys.expired_max_age, 1);
        assert_eq!(sys.end_log, vec![(0, ShotEnd::MaxAge)]);
        assert_eq!(sys.hits, 0);
        // 失效后不再推进。
        let pos = sys.missiles[0].pos;
        sys.advance(DT, ticks + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert_eq!(sys.missiles[0].pos, pos);
    }

    #[test]
    fn segment_sphere_hits_once_and_deals_4200_as_f32_formula() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        let mut tgt = target_at(tp, 60.0, 30000);
        let mut hit_at_tick = None;
        for i in 1..=600 {
            let hits = sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            if !hits.is_empty() {
                hit_at_tick = Some(i);
                assert_eq!(hits.len(), 1, "一次只能命中一个目标");
                let h = &hits[0];
                assert_eq!(h.slot, 3);
                assert_eq!(h.barrel, 0);
                assert_eq!(h.dmg, 4200, "2×4000×0.35×1.5 = 4200 (f32)");
                assert!((h.raw - 4200.0).abs() < 1e-3, "raw={}", h.raw);
                assert!((h.v53 - 1.0).abs() < 1e-6);
                assert_eq!((h.e68, h.e72), (1, 1));
                assert_eq!((h.a964, h.attack_a988, h.power), (0.5, 0.35, 4000.0));
                assert!((h.sp_ratio_a564 - 1.0).abs() < 1e-6);
                assert_eq!(h.hp_before, 30000);
                assert_eq!(h.hp_after, 25800, "30000−4200=25800");
                assert_eq!(h.hp_applied, true);
                assert_eq!(h.killed, false);
                assert_eq!(h.gate_open, true);
                assert!(!sys.missiles[0].active);
                assert_eq!(sys.missiles[0].end, ShotEnd::Hit);
                break;
            }
        }
        let tick = hit_at_tick.expect("应命中包围球");
        assert!(tick > 60 && tick < 130, "初速 250 + 加速 250/s 飞到 540 约 1.68s（~101 tick）：tick={tick}");
        assert_eq!(sys.hits, 1);
        assert_eq!(sys.hit_log.len(), 1);
        assert_eq!(sys.hit_damage_total, 4200);
        assert_eq!(sys.hit_formula_damage_total, 4200);
        assert_eq!(tgt.hp, 25800);
        assert!(tgt.alive);
        // 再推进多 tick：命中只结算一次，不会重复扣血。
        for k in 1..=30 {
            let hits = sys.advance(DT, tick + k, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            assert!(hits.is_empty(), "命中后弹体已死，不得二次命中");
        }
        assert_eq!(sys.hits, 1);
        assert_eq!(tgt.hp, 25800);
        // 单发 4200：30000 HP 需要 8 发（7×4200=29400 → 剩 600；第 8 发截断到 0）。
        assert_eq!(30000 / 4200, 7);
    }

    #[test]
    fn damage_total_4200_per_hit_after_gate_and_hp_truncation() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        // 目标只剩 3000 HP：第 8 发类场景 → 截断到 0，hp_applied=3000，formula 仍记 4200。
        let mut tgt = target_at(tp, 60.0, 3000);
        tgt.max_hp = 30000;
        let mut hit = None;
        for i in 1..=600 {
            let hits = sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            if !hits.is_empty() {
                hit = Some(hits[0].clone());
                break;
            }
        }
        let h = hit.expect("hit");
        assert_eq!(h.dmg, 4200);
        assert_eq!(h.hp_before, 3000);
        assert_eq!(h.hp_after, 0, "HP 截断到 0，不取负");
        assert!(h.killed);
        assert!(!tgt.alive);
        assert_eq!(sys.hit_damage_total, 3000, "HP 实扣=3000");
        assert_eq!(sys.hit_formula_damage_total, 4200, "公式伤害仍计 4200");
        assert_eq!(sys.hits_hp_applied, 1);
        // 目标已死 → 新的导弹在 advance 入口直接 TargetDead，不命中/不扣血。
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 1);
        let hits2 = sys.advance(DT, 700, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert!(hits2.is_empty());
        assert_eq!(sys.expired_target_dead, 1);
        assert_eq!(sys.missiles[1].end, ShotEnd::TargetDead);
        assert_eq!(sys.hits, 1, "不重复结算");
    }

    #[test]
    fn deterministic_target_offset_inside_radius_and_world_rotated() {
        let r = 166.4759_f32;
        for id in 0..32u64 {
            let a = we202_target_offset_local(id, r);
            let b = we202_target_offset_local(id, r);
            assert_eq!(a, b, "同一枚导弹固定偏移（确定性）");
            let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            assert!(len > 0.0 && len <= 0.5 * r + 1e-3, "偏移长度 {len} 应 ∈ (0, 0.5R={}]", 0.5 * r);
            assert!(len <= r, "更必须在包围球半径 {r} 内");
        }
        assert_ne!(we202_target_offset_local(0, r), we202_target_offset_local(1, r));
        // 瞄准点 = target.pos + R×offset（目标世界矩阵 3×3；不是直接加世界偏移）。
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0], 0);
        // 绕 Y 90°：R×[1,0,0] = [0,0,−1]；target.pos=[100,0,0] → aim=(100,0,−1)。
        let rot = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let tp = [100.0, 0.0, 0.0];
        let mut tgt = target_at(tp, r, 30000);
        sys.advance(DT, 1, 2, &mut tgt, tp, rot, &gate(), None);
        let m = &sys.missiles[0];
        assert!((m.aim_point[0] - 100.0).abs() < 1e-4, "aim={:?}", m.aim_point);
        assert!(m.aim_point[1].abs() < 1e-4, "aim={:?}", m.aim_point);
        assert!((m.aim_point[2] + 1.0).abs() < 1e-4, "aim={:?}", m.aim_point);
        // 同 id/同输入重跑：轨迹逐位一致（确定性）。
        let mut sys2 = We202Missiles::default();
        sys2.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0], 0);
        let mut tgt2 = target_at(tp, r, 30000);
        sys2.advance(DT, 1, 2, &mut tgt2, tp, rot, &gate(), None);
        assert_eq!(sys.missiles[0], sys2.missiles[0]);
    }

    #[test]
    fn target_dead_at_entry_marks_target_dead_without_damage() {
        let mut sys = We202Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        let mut tgt = target_at(tp, 60.0, 0);
        tgt.alive = false;
        let hits = sys.advance(DT, 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        assert_eq!(sys.missiles[0].end, ShotEnd::TargetDead);
        assert!(!sys.missiles[0].active);
        assert_eq!(sys.expired_target_dead, 1);
        assert_eq!(sys.hits, 0);
        assert_eq!(tgt.hp, 0);
    }

    #[test]
    fn spawn_from_candidate_requires_fired_and_uses_250_and_muzzle() {
        use crate::modes::slg::weapon::{
            FramePose, WeaponFireControl, WeaponTarget, WeaponTickInputs, We202FireControl,
            OWNER_TYPE_MU101,
        };
        let mk = |fuel: i64| WeaponTickInputs {
            turret: FramePose { pos: [0.0, 0.0, 0.0], forward: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0] },
            muzzles: [
                FramePose { pos: [1.0, -7.5, 3.125], forward: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0] },
                FramePose { pos: [0.0; 3], forward: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0] },
            ],
            target: WeaponTarget {
                pos: [1.0, -7.5, 3003.125],
                speed: 0.0,
                forward: [0.0, 0.0, 1.0],
                class_selector: 17,
                target_1192_positive: true,
            },
            owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            owner_rng_threshold_sum: 1.30,
        };
        let inp = mk(10000);
        let mut fc = We202FireControl::we202();
        fc.preheat = 0.099;
        let t = fc.tick(&inp, DT);
        assert_eq!(t.candidates.len(), 1);
        let cand = &t.candidates[0];
        assert!(cand.fired);
        let mut sys = We202Missiles::default();
        let id = sys
            .spawn_from_candidate(cand, 6, &src(), &tgt(), 3, 166.4759)
            .expect("fired candidate spawns");
        assert_eq!(id, 0);
        let m = &sys.missiles[0];
        assert_eq!(m.speed, 250.0);
        assert_eq!(m.pos, [1.0, -7.5, 3.125], "出生位置 = 真实 muzzle04_1 世界位置");
        assert_eq!(m.dir, cand.dir_raw, "初始方向 = dirSpread = dirRaw（散布 0）");
        assert_eq!(m.event.weapon_type, 0x0202);
        assert_eq!(m.event.power, 4000.0);
        assert_eq!(m.event.max_age, 30.0);
        assert_eq!(m.event.hit_ceffect, "SLG_EFFECT_HIT_MiddleExplosion000");
        assert_eq!(m.event.hit_se, "SLGSE_hit03_");
        let len = (m.offset_local[0].powi(2) + m.offset_local[1].powi(2) + m.offset_local[2].powi(2)).sqrt();
        assert!(len <= 0.5 * 166.4759 + 1e-3);
        // 未 fired 候选不生成。
        let mut fc_low = We202FireControl::we202();
        fc_low.preheat = 0.099;
        let inp_low = mk(0);
        let t2 = fc_low.tick(&inp_low, DT);
        assert!(t2.candidates[0].would_fire && !t2.candidates[0].fired);
        assert!(sys.spawn_from_candidate(&t2.candidates[0], 7, &src(), &tgt(), 3, 166.4759).is_none());
        // 保留 WE200 的 WeaponFireControl 编译/初值不受影响。
        let w = WeaponFireControl::we200();
        assert_eq!(w.slot, 0);
    }
}

#[cfg(test)]
mod we821_tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// PI1500（MU104/105）—MU201 零成长新档系数（docs/271 §3.3）。
    fn src() -> We200SourceCoeffs {
        We200SourceCoeffs {
            sp_ratio_a564: 0.0,
            a960: 0.10,
            a964: 0.50,
            a968: 0.0,
            attack_a988: 0.70,
        }
    }
    fn tgt() -> We200TargetCoeffs {
        We200TargetCoeffs {
            sp_ratio_t564: 0.0,
            armor_t948: 0,
            defense_t980: 0.0,
            t952: 1.0,
        }
    }

    /// WE821 事件快照（默认 1/1 替代分支；事件字段均照 profile/表值）。
    fn mk_event_branch(pos: [f32; 3], dir: [f32; 3], e68: u32, e72: u32) -> We200Event {
        let s = src();
        let t = tgt();
        let range = 4000.0_f32;
        We200Event {
            slot: super::super::weapon::WE821_SLOT,
            barrel: 0,
            weapon_type: super::super::weapon::WE821_TYPE_CODE,
            class_mask: 0x0C,
            power: 3000.0,
            fuel_cost: 1,
            speed: 300.0,
            max_age: WE821_EVENT_MAX_AGE,
            e68,
            e72,
            a984: 0.0,
            attack_a988: s.attack_a988,
            a960: s.a960,
            a964: s.a964,
            a968: s.a968,
            sp_ratio_a564: s.sp_ratio_a564,
            armor_t948: t.armor_t948,
            defense_t980: t.defense_t980,
            t952: t.t952,
            sp_ratio_t564: t.sp_ratio_t564,
            muzzle_pos: pos,
            dir,
            up: [0.0, 1.0, 0.0],
            range_dir: [dir[0] * range, dir[1] * range, dir[2] * range],
            muzzle_frame_id: 0,
            range,
            e140: 0,
            e144: 1,
            hit_ceffect: "SLG_EFFECT_HIT_LargeExplosion000",
            hit_se: "SLGSE_hit03_",
            e208: 0,
        }
    }
    fn mk_event(pos: [f32; 3], dir: [f32; 3]) -> We200Event {
        mk_event_branch(pos, dir, 1, 1)
    }
    fn rot_identity() -> [[f32; 3]; 3] {
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    }
    fn gate() -> DamageGate {
        DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 }
    }
    fn target_at(center: [f32; 3], radius: f32, hp: i64) -> ShotTargetState {
        ShotTargetState {
            alive: true,
            sphere: TargetSphere { center, radius },
            hp,
            max_hp: 30000,
        }
    }

    /// docs/271 §1.1/§3.1：WE821 初速 300（#17），第一 tick 位置用旧速度 300、加速 +100/s；
    /// 不是 WE202 的初速 250/加速 250。
    #[test]
    fn we821_initial_speed_300_spawn_pose_and_first_step_uses_old_speed() {
        let mut sys = We821Missiles::default();
        let id = sys.spawn_event(mk_event([0.0, 0.0, 100.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 7);
        assert_eq!(id, 0);
        let m0 = &sys.missiles[0];
        assert_eq!(m0.speed, WE821_INITIAL_SPEED);
        assert_eq!(m0.speed, 300.0, "WE821 #17 初速 300（不是 WE202 250）");
        assert_eq!(m0.step_len(DT), 300.0 * DT, "步长=旧速度×dt");
        assert_eq!(m0.pos, [0.0, 0.0, 100.0], "出生位置=真实 muzzle 世界位置");
        assert_eq!(m0.age, 0.0);
        assert_eq!(m0.dir, [0.0, 0.0, 1.0]);
        let tp = [0.0, 0.0, 100000.0];
        let mut tgt = target_at(tp, 166.4759, 30000);
        let hits = sys.advance(DT, 8, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        let m = &sys.missiles[0];
        assert!((m.age - DT).abs() < 1e-7);
        assert!((m.pos[2] - (100.0 + 300.0 * DT)).abs() < 1e-3, "pos.z={}", m.pos[2]);
        assert!((m.speed - (300.0 + 100.0 * DT)).abs() < 1e-3, "speed={}", m.speed);
        assert!(m.speed - 300.0 <= 100.0 * DT + 1e-4, "每 tick 加速 ≤100/s·dt");
        assert_eq!(m.last_accel, 100.0, "直瞄前方 → angle≤135° → +100/s");
        assert_eq!(sys.spawned, 1);
        assert_eq!(sys.active_count(), 1);
        eprintln!(
            "[WE821-FLIGHT-FIRST] speed0=300 pos_z0=100 pos_z1={} speed1={} accel={}",
            m.pos[2], m.speed, m.last_accel
        );
    }

    /// docs/271 §1.1：`#35/#36/#37 = 600/300/100` → 加速夹在最大 600。
    #[test]
    fn we821_accelerates_clamped_to_max_600() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 1_000_000.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let mut prev = 300.0_f32;
        for i in 0..900 {
            sys.advance(DT, i + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            let s = sys.missiles[0].speed;
            assert!(s <= 600.0 + 1e-4, "速度不得超过 max 600：{s}");
            assert!(s >= 300.0 - 1e-4, "速度不得低于 min 300：{s}");
            assert!(s - prev <= 100.0 * DT + 1e-3, "每 tick 加速 ≤100/s·dt：{prev}→{s}");
            prev = s;
        }
        assert!((sys.missiles[0].speed - 600.0).abs() < 1e-4, "最终应夹在 600：{}", sys.missiles[0].speed);
        assert_eq!(sys.max_speed_seen, 600.0);
        assert!(sys.missiles[0].active);
    }

    /// docs/271 §1.1/§5.4：`angle>0.75π(135°)` → accel=−100/s，速度被 clamp 在最小 300。
    #[test]
    fn we821_over_135deg_decelerates_and_clamps_to_min_300() {
        let mut sys = We821Missiles::default();
        // 当前方向 −Z，目标在 +Z → 夹角 180° > 135° → accel = −100。
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, -1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 100000.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let hits = sys.advance(DT, 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        let m = &sys.missiles[0];
        assert!(m.last_angle_rad > WE821_ACCEL_ANGLE_LIMIT, "angle={}", m.last_angle_rad);
        assert_eq!(m.last_accel, -100.0, ">135° 减速 −100/s（不是 WE202 的 −250）");
        assert_eq!(m.speed, 300.0, "300−100·dt 被 clamp 到 300");
        assert!(m.speed >= 300.0 - 1e-6);
        assert_eq!(sys.min_speed_seen, 300.0);
    }

    /// docs/271 §1.1/§2.2：弹体转向率 = 20°/s（`+188`）；每 tick 转向 ≤ dt×20°/s，不得瞬转。
    #[test]
    fn we821_turn_rate_limited_to_20deg_per_s_axis_angle() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        // 目标在 +X 远处 → 期望方向与当前方向夹角 ≈90°（≤135° → 加速 +100）。
        let tp = [100000.0, 0.0, 0.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let before = sys.missiles[0].dir;
        sys.advance(DT, 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        let after = sys.missiles[0].dir;
        let dot = before[2] * after[2] + before[0] * after[0] + before[1] * after[1];
        let turned = dot.clamp(-1.0, 1.0).acos();
        let max_step = DT * 20.0_f32.to_radians();
        assert!(turned > 0.0 && turned <= max_step + 1e-5, "单 tick 转向 {turned} rad > dt×20°/s {max_step}");
        assert!(sys.missiles[0].last_angle_rad > 1.4, "期望方向夹角≈90°: {}", sys.missiles[0].last_angle_rad);
        assert!((sys.missiles[0].last_turn_rad - max_step).abs() < 1e-5, "本 tick 应刚好转满 20°/s×dt");
        assert_eq!(sys.missiles[0].last_accel, 100.0, "≤135° 加速 +100/s");
        assert!(sys.max_turn_step_rad <= max_step + 1e-5);
        assert!(after[0] < 0.02, "不得瞬间对齐：after={after:?}");
        // 连续 30 tick：每 tick 转向都 ≤ dt×20°/s；累计 ≤ 30×0.333°=10°。
        let mut total = turned;
        let mut prev = after;
        for i in 2..=30 {
            sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            let d = sys.missiles[0].dir;
            let a = (prev[0] * d[0] + prev[1] * d[1] + prev[2] * d[2]).clamp(-1.0, 1.0).acos();
            assert!(a <= max_step + 1e-5, "tick {i}: 转向 {a} 超限");
            total += a;
            prev = d;
        }
        assert!(total <= 30.0 * max_step + 1e-4, "前 30 tick 累计转向 {total} 超 20°/s 上限");
        assert!(total > 0.1, "应持续转向");
        eprintln!(
            "[WE821-TURN] first_step={turned} rad max_step={max_step} total30={total} rad (limit {})",
            30.0 * max_step
        );
    }

    /// docs/271 §3.2 + docs/236 §5.4：制导只在寿命前 2/3（20×2/3≈13.333s）；之后直飞、不加速。
    #[test]
    fn we821_guidance_only_before_13_333s_then_flies_straight() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [100000.0, 0.0, 100.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let mut tick = 0u32;
        while sys.missiles[0].age < WE821_GUIDANCE_END_AGE {
            sys.advance(DT, tick as u64 + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            tick += 1;
            assert!(tick < 900, "应到 13.333s");
        }
        let m = &sys.missiles[0];
        assert!(m.age >= WE821_GUIDANCE_END_AGE && m.age < WE821_GUIDANCE_END_AGE + DT + 1e-4, "age={}", m.age);
        assert!(WE821_GUIDANCE_END_AGE < 20.0 && WE821_GUIDANCE_END_AGE > 13.3);
        assert!(m.guidance_ticks > 700, "制导期间有转向: {}", m.guidance_ticks);
        assert!(m.active);
        let dir_at_end = m.dir;
        let speed_at_end = m.speed;
        for k in 0..120 {
            sys.advance(DT, tick as u64 + k + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            let m = &sys.missiles[0];
            assert_eq!(m.dir, dir_at_end, "age≥13.333s 不再制导：方向必须保持不变");
            assert_eq!(m.speed, speed_at_end, "age≥13.333s 保持速度直飞（明确近似）");
            assert_eq!(m.last_accel, 0.0, "age≥13.333s 不再加减速");
            assert_eq!(m.last_angle_rad, 0.0);
            assert_eq!(m.last_turn_rad, 0.0);
        }
        assert!(sys.hits == 0 && sys.missiles[0].active);
    }

    /// docs/271 §1.1：寿命 20s（不是 WE202 的 30s）；未命中到寿 → MaxAge，不按 range 失效。
    #[test]
    fn we821_lifetime_20s_expires_as_max_age() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 1_000_000.0];
        let mut tgt = target_at(tp, 1.0, 30000);
        let mut ticks = 0u64;
        while sys.missiles[0].active && ticks < 2000 {
            ticks += 1;
            sys.advance(DT, ticks, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        }
        assert!(!sys.missiles[0].active, "应在 20s 失效");
        assert_eq!(sys.missiles[0].end, ShotEnd::MaxAge);
        assert!(
            (1200..=1202).contains(&ticks),
            "20s / (1/60)=1200 tick（f32 累加可能 1200/1201/1202 到 20s）：ticks={ticks}"
        );
        assert!(
            sys.missiles[0].age >= 20.0 && sys.missiles[0].age < 20.0 + 0.05,
            "age≈20s：{} ticks={ticks}",
            sys.missiles[0].age
        );
        assert_eq!(sys.expired_max_age, 1);
        assert_eq!(sys.expired_target_dead, 0);
        assert_eq!(sys.end_log, vec![(0, ShotEnd::MaxAge)]);
        assert_eq!(sys.hits, 0, "未命中不得扣血");
        let pos = sys.missiles[0].pos;
        sys.advance(DT, ticks + 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert_eq!(sys.missiles[0].pos, pos, "失效后不再推进");
        assert_eq!(tgt.hp, 30000);
        eprintln!("[WE821-LIFETIME] ticks={ticks} age={} end=MaxAge", sys.missiles[0].age);
    }

    /// docs/271 §3.2/§3.3：WE821 命中 MU201 走同一 4751E0 f32 公式。
    /// 只验显式 RNG 替代分支 1/1：3000×0.70×1.50=3150；HP 30000→26850；命中一次即弹死。
    #[test]
    fn we821_segment_sphere_hits_once_and_deals_3150_as_f32_formula() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        let mut tgt = target_at(tp, 60.0, 30000);
        let mut hit_at_tick = None;
        for i in 1..=600 {
            let hits = sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            if !hits.is_empty() {
                hit_at_tick = Some(i);
                assert_eq!(hits.len(), 1, "一次只能命中一个目标");
                let h = &hits[0];
                assert_eq!(h.slot, 0);
                assert_eq!(h.barrel, 0);
                assert_eq!(h.dmg, 3150, "1/1 替代分支：3000×0.70×1.50=3150（f32）");
                assert!((h.raw - 3150.0).abs() < 1e-3, "raw={}", h.raw);
                assert!((h.v53 - 1.0).abs() < 1e-6);
                assert_eq!((h.e68, h.e72), (1, 1));
                assert_eq!((h.a964, h.attack_a988, h.power, h.sp_ratio_a564), (0.5, 0.70, 3000.0, 0.0));
                assert_eq!(h.hp_before, 30000);
                assert_eq!(h.hp_after, 26850, "30000−3150=26850");
                assert!(h.hp_applied && h.gate_open && !h.killed);
                assert!(!sys.missiles[0].active);
                assert_eq!(sys.missiles[0].end, ShotEnd::Hit);
                break;
            }
        }
        let tick = hit_at_tick.expect("应命中包围球");
        assert!((70..=110).contains(&tick), "初速 300 + 加速 100/s 飞到 540 约 1.45s（~87 tick）：tick={tick}");
        assert_eq!(sys.hits, 1);
        assert_eq!(sys.hit_log.len(), 1);
        assert_eq!(sys.hit_damage_total, 3150);
        assert_eq!(sys.hit_formula_damage_total, 3150);
        assert_eq!(tgt.hp, 26850);
        assert!(tgt.alive);
        // 再推进多 tick：命中只结算一次，不会重复扣血。
        for k in 1..=30 {
            let hits = sys.advance(DT, tick + k, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            assert!(hits.is_empty(), "命中后弹体已死，不得二次命中");
        }
        assert_eq!(sys.hits, 1);
        assert_eq!(tgt.hp, 26850);
        eprintln!(
            "[WE821-HIT-UNIT] tick={tick} dmg=3150 hp=30000→26850 speed={} age={} raw={}",
            sys.hit_log[0].speed, sys.hit_log[0].age, sys.hit_log[0].raw
        );
    }

    /// docs/271 §3.3：`E+68=0` 折价支必须由弹体命中路径真正消费（不是只在伤害纯函数里对吧）：
    /// 同一事件 `e68=0,e72=1` → raw×0.1 → 315；说明 3150 只在 1/1 分支成立。
    #[test]
    fn we821_hit_with_e68_zero_deals_315_branch() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event_branch([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0, 1), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        let mut tgt = target_at(tp, 60.0, 30000);
        let mut hit = None;
        for i in 1..=600 {
            let hits = sys.advance(DT, i, 2, &mut tgt, tp, rot_identity(), &gate(), None);
            if let Some(h) = hits.first() {
                hit = Some(h.clone());
                break;
            }
        }
        let h = hit.expect("应命中");
        assert_eq!((h.e68, h.e72), (0, 1));
        assert!((h.raw - 315.0).abs() < 1e-3, "raw={}", h.raw);
        assert_eq!(h.dmg, 315, "E+68=0 → ×0.1 → dmg=315");
        assert_eq!(h.hp_after, 29685, "30000−315=29685");
        assert_eq!(sys.hit_damage_total, 315);
        assert_eq!(tgt.hp, 29685);
        eprintln!("[WE821-HIT-E68=0] raw={} dmg={} hp={}", h.raw, h.dmg, tgt.hp);
    }

    /// docs/236 §5.3 / docs/271（照 WE202 的确定性替身）：目标局部偏移固定、长度≤0.5R，
    /// 瞄准点 = target.pos + targetWorld3×3×offset_local（不是直接加世界偏移）。
    #[test]
    fn we821_target_offset_is_deterministic_bounded_and_world_rotated() {
        let r = 166.4759_f32;
        for id in 0..32u64 {
            let a = we821_target_offset_local(id, r);
            let b = we821_target_offset_local(id, r);
            assert_eq!(a, b, "同一枚导弹固定偏移（确定性）");
            let len = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
            assert!(len > 0.0 && len <= 0.5 * r + 1e-3, "偏移长度 {len} 应∈(0,0.5R={}]", 0.5 * r);
            assert!(len <= r);
        }
        assert_ne!(we821_target_offset_local(0, r), we821_target_offset_local(1, r));
        // 绕 Y 90°：R×[1,0,0]=[0,0,−1]；target.pos=[100,0,0] → aim=(100,0,−1)。
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0], 0);
        let rot = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let tp = [100.0, 0.0, 0.0];
        let mut tgt = target_at(tp, r, 30000);
        sys.advance(DT, 1, 2, &mut tgt, tp, rot, &gate(), None);
        let m = &sys.missiles[0];
        assert!((m.aim_point[0] - 100.0).abs() < 1e-4, "aim={:?}", m.aim_point);
        assert!(m.aim_point[1].abs() < 1e-4, "aim={:?}", m.aim_point);
        assert!((m.aim_point[2] + 1.0).abs() < 1e-4, "aim={:?}", m.aim_point);
        // 同 id/同输入重跑：轨迹逐位一致（确定性）。
        let mut sys2 = We821Missiles::default();
        sys2.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [1.0, 0.0, 0.0], 0);
        let mut tgt2 = target_at(tp, r, 30000);
        sys2.advance(DT, 1, 2, &mut tgt2, tp, rot, &gate(), None);
        assert_eq!(sys.missiles[0], sys2.missiles[0]);
    }

    /// docs/271 §1.1/§3.1：目标在途中死亡 → 弹体 TargetDead，不结算伤害。
    #[test]
    fn we821_target_dead_marks_target_dead_without_damage() {
        let mut sys = We821Missiles::default();
        sys.spawn_event(mk_event([0.0, 0.0, 0.0], [0.0, 0.0, 1.0]), [0.0, 0.0, 0.0], 0);
        let tp = [0.0, 0.0, 600.0];
        let mut tgt = target_at(tp, 60.0, 0);
        tgt.alive = false;
        let hits = sys.advance(DT, 1, 2, &mut tgt, tp, rot_identity(), &gate(), None);
        assert!(hits.is_empty());
        assert_eq!(sys.missiles[0].end, ShotEnd::TargetDead);
        assert!(!sys.missiles[0].active);
        assert_eq!(sys.expired_target_dead, 1);
        assert_eq!(sys.hits, 0);
        assert_eq!(tgt.hp, 0);
    }
}
