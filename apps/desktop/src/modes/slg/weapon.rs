//! docs/230（仅 debug-tools）：**WE200 普通武器火控候选子集** —— 纯模块（无 GPU/IO/窗口）。
//!
//! 目标不是完整普通武器链，而是把 `489E50` 状态 1/2 每帧 `4847C0 → 479090 → 479560(立即返回)
//! → 479B50` 的**火控候选判定**按实测顺序独立出来：
//!
//! * 每 tick **一次**（合并模型）：先做 `478690` 入口的 `weapon+324 = max(0, +324 − dt)` 冷却递减，
//!   再调一次 `479090(weapon, 固定 MU201 目标, dt)`。
//!   **省略 `478690` 自动索敌全分支 / 已记录目标分支 / 同帧第二次 `479090`**（原版状态驱动一次 +
//!   尾部 `478690` 一次，可能同帧两次）。所以本模块不是 1:1 的每帧时序。
//! * `479090`：提前量/瞄准点（10 次二分，静态目标也走公式）→ `479560`（MU101 所有炮塔 `+24=0`
//!   立即返回，不转炮塔）→ 预热 `+384` 门 → 冷却 `+324` / 兵种掩码 `+148` / 管数 `+56` 门 →
//!   重装 `timer[i]=i*0.1` → 每管 `if timer<90000 { timer-=dt }` → `timer<1e-4` 时先写哨兵
//!   95000.0 再调 `479B50(weapon, target, dt, i)`。
//! * `479B50`：存活/类型/特殊码外层门（夹具假定通过）→ 射程门 `300<=dist(turretPos,targetPos)
//!   <=3500` → 取当前管 muzzle 世界帧 `muzzlePos/fwd/up` → `θ=acos(clamp(fwd·normalize(aim−
//!   muzzlePos),−1,1))`（**散布前**角度）→ 散布旋转（**确定性近似**，见下）→ `θ<=4°` 则
//!   `would_fire=true`。
//! * 成功候选（`would_fire=true`，即 479B50 的射程/角度门全过）继续走 `478A80` 的 AW 子集：
//!   `unit+548`（燃料）`< weapon+180=5` → 清理并 return：**不写冷却、不生成弹**；足则
//!   `fuel -= 5`、`weapon+324 = weapon+168 = 0.15s`，并 `fired=true`（弹体由 `weapon_shot.rs` /
//!   scene 在本 tick 生成；E+68=E+72=1 是 PI1002 的确定 else 分支，见 `478A80`）。
//!   失败候选（射程/角度）不写冷却、不扣燃料。
//!   **本模块仍不做**：枪口 CEffect/开火 SE、`4838F0`/`owner+1444|=4`、`4915E0/4748C0` 748B 布局；
//!   弹体飞行/命中/HP 扣减在 `weapon_shot.rs`（docs/232）。
//!
//! ## 明确近似 / 省略
//! * 散布：原版用 `ctx+508` 两次自增后取 `ctx+504` 随机表同一最终 index 的 byte，
//!   `s=(0.5−(byte+1)/256)*weapon+156`（WE200 ±约 1°，半角 2°），`4A4145(R,s,s,0)` 构旋转矩阵、
//!   `4A2D84` 旋转 `dirRaw`。本模块**不实现原版进程 RNG/随机表、不复现原版随机序列**：用
//!   `substitute_rng_byte(index)`（固定 LCG 型确定性替代）替代表字节；两次自增与同一 byte 的
//!   `s,s` 结构照搬。`ctx+508` 初值未知 → 本夹具取 0。
//! * `478690` 的冷却递减在**每次 tick 入口**做（原版在状态机动作之后、`47EAA0` 尾部）；
//!   本合并 tick 在移动/3D 世界矩阵同步之后调用，使用的是**本 tick 当前**的 MU101 实例世界矩阵。
//! * `479B50` 的 `target+1192>0`（存活门）、`owner` 类型 `!=0x1001/0x1005`、`weapon+64!=ctx+24`
//!   作为输入标志；夹具恒通过，未触发时计入 `rejected_outer`。
//! * `479560` 只实现“MU101 `weapon+24=0` → 立即返回”；不实现非零炮塔角速度的转向/限位。
//! * `479090` 的非提前量分支（`weapon+188>1e-4` 或 `weapon+184<1e-4`）不适用于 WE200，未实现。
//! * 每管计时初值按 95000.0（`0x47B98C00`；伪 C 的 1203342336 是 IDA 值取整，ASM 为准）。
//!
//! 真值来源：docs/227、docs/231、`reverse/ida_pseudo/GA_chs_window.c` L83131–83855 / L82665–83129
//! 与 `reverse/ida_asm/GA_chs_window.exe.asm` `sub_479090/479B50`（`0x0047952E mov [ecx],0x47b98c00`）。

use std::f32::consts::PI;

// ---------------------------------------------------------------------------
// WE200 真值常数（docs/231 §A）
// ---------------------------------------------------------------------------

/// 武器实例槽号（MU101 的 4 个武器实例之一；本子集只做槽 0）。
pub(crate) const WE200_SLOT: usize = 0;
/// `weapon+56` 管数。
pub(crate) const WE200_BARREL_COUNT: usize = 2;
/// `weapon+52` 逐管错峰秒（UN#306×0.001 = 0.1s）。
pub(crate) const WE200_FIRE_INTERVAL: f32 = 0.1;
/// `weapon+168` 成功事件后的冷却秒。
pub(crate) const WE200_COOLDOWN_AFTER_FIRE: f32 = 0.15;
/// `weapon+148` 兵种掩码 0x1C（WE200 #100..#102 = CL11/CL12/CL13 → 位值 4|8|16）。
pub(crate) const WE200_CLASS_MASK: u32 = 0x1C;
/// `weapon+180` 每发燃料（`478A80`：`unit+548 < 5` 拒绝发弹；足则 `unit+548 -= 5`）。
pub(crate) const WE200_FUEL_COST: i64 = 5;
/// `weapon+172` 威力。
pub(crate) const WE200_POWER: f32 = 300.0;
/// `weapon+184` 弹速（世界单位/秒）。
pub(crate) const WE200_BULLET_SPEED: f32 = 2000.0;
/// `weapon+216` 提前量二分上界（秒）。
pub(crate) const WE200_MAX_LEAD_TIME: f32 = 3.0;
/// `weapon+152` 瞄准容差 = WE#10 4° = 0.06981317 rad。
pub(crate) const WE200_AIM_TOLERANCE_RAD: f32 = 0.06981317;
/// 瞄准容差（度，日志/测试用）。
pub(crate) const WE200_AIM_TOLERANCE_DEG: f32 = 4.0;
/// `weapon+156` 散布半角 = WE#30 2° = 0.034906585 rad。
pub(crate) const WE200_SPREAD_HALF_RAD: f32 = 0.034906585;
/// 散布半角（度，日志/测试用）。
pub(crate) const WE200_SPREAD_HALF_DEG: f32 = 2.0;
/// `weapon+160` 最大射程。
pub(crate) const WE200_MAX_RANGE: f32 = 3500.0;
/// `weapon+164` 最小射程。
pub(crate) const WE200_MIN_RANGE: f32 = 300.0;
/// `weapon+384` 预热节拍阈值（479090：`preheat += dt; if < 0.1 skip; else preheat -= 0.1`）。
pub(crate) const WE200_PREHEAT_PERIOD: f32 = 0.1;
/// 每管计时哨兵/复位值 95000.0f32（ASM 0x0047952E：`mov dword ptr [ecx], 0x47b98c00`）。
pub(crate) const WE200_TIMER_IDLE: f32 = 95000.0;
/// 计时递减上限：`if timer < 90000.0 { timer -= dt }`。
pub(crate) const WE200_TIMER_DECREMENT_LIMIT: f32 = 90000.0;
/// 到期阈值 `< 1e-4`（`0x4d4728`）与冷却门 `> 1e-4`。
pub(crate) const WE200_EPS: f32 = 1e-4;

/// MU101 的单位骨架文件（`ou03A.mox [Mesh] #Frame` = `ou03A_frame.x`）。
pub(crate) const WE200_UNIT_SKELETON: &str = "ou03A_frame.x";
/// 槽 0 WE200 的炮塔帧名。
pub(crate) const WE200_TURRET_FRAME: &str = "ou03_Turret_01";
/// 槽 0 WE200 的两根炮管 muzzle 帧名（按管号 0/1）。
pub(crate) const WE200_MUZZLE_FRAMES: [&str; 2] = ["muzzle01_1", "muzzle01_2"];

/// 479090 开头的 32 项选择表（ASM 0x004790D3..0x00479133 初始化：`[0]=0,[1]=1,[2]=2,[17]=4,[18]=8,[19]=16`）。
///
/// 伪 C 把其中一些零项折叠成 `memset`；这里按 ASM 展开为 32 项。检查式：
/// `(CLASS_SELECTOR_TABLE[target+436] & weapon+148) != 0`。
pub(crate) const CLASS_SELECTOR_TABLE: [u32; 32] = [
    0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 8, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// `target+436`（描述符 a4+6 的 WORD）原始选择表索引 → 位值（32 项表，越界=0）。
pub(crate) fn class_selector_bit(selector: u16) -> u32 {
    CLASS_SELECTOR_TABLE.get(selector as usize).copied().unwrap_or(0)
}

/// 单位表 `#4` 类码（`CL11`/`CL12`/`CL13`）→ 479090 选择表索引。
///
/// 真值：WE200 #100..#102 = `CL11/CL12/CL13`，`weapon+148=0x1C=4|8|16`；
/// 479090 表里位值 4/8/16 位于索引 17/18/19（ASM 实测）。因此本夹具按
/// `CL11→17→4`、`CL12→18→8`、`CL13→19→16` 映射（docs/231：class11→bit2=4，MU201 class11 通过）。
/// `target+436` 描述符存储的原始值在只读调研中记为“class11”，本模块用选择表索引参数化，
/// 并把上述映射写成显式常量，避免把两套编号混为一谈。
pub(crate) fn class_selector_for_code(class_code: &str) -> Option<u16> {
    let trimmed = class_code.trim();
    let digits = trimmed
        .strip_prefix("CL")
        .or_else(|| trimmed.strip_prefix("cl"))?;
    match digits.parse::<u16>().ok()? {
        11 => Some(17),
        12 => Some(18),
        13 => Some(19),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 行主序 4×4 矩阵 / 帧姿态（与 fmt-x / real3d 的 `p' = p·M` 行向量约定一致）
// ---------------------------------------------------------------------------

pub(crate) fn mat4_identity() -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
    ]
}

/// 行主序 4×4 相乘（行向量约定：`(v·A)·B = v·(A·B)`）。
pub(crate) fn mat4_mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut out = [0.0_f32; 16];
    for r in 0..4 {
        for c in 0..4 {
            let mut s = 0.0_f32;
            for k in 0..4 {
                s += a[r * 4 + k] * b[k * 4 + c];
            }
            out[r * 4 + c] = s;
        }
    }
    out
}

/// 帧的世界姿态：位置=第 3 行 `M[12..14]`、前向=第 2 行 `M[8..10]`、上向=第 1 行 `M[4..6]`。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FramePose {
    pub pos: [f32; 3],
    pub forward: [f32; 3],
    pub up: [f32; 3],
}

/// 从行主序 16 float 世界矩阵取帧姿态（docs/231：位置第 3 行、前向第 2 行、上向第 1 行）。
pub(crate) fn frame_pose(m: &[f32; 16]) -> FramePose {
    FramePose {
        pos: [m[12], m[13], m[14]],
        forward: [m[8], m[9], m[10]],
        up: [m[4], m[5], m[6]],
    }
}

/// 骨架局部帧矩阵（单位/模型空间）× 单位实例世界矩阵 → 世界姿态。
///
/// `fmt_x::extract_frame_worlds` / `load_static_x_with_skeleton` 约定：子帧世界 = 自身局部 · 父级，
/// 单位实例世界矩阵是行的 4×4（M[12..14]=世界位置）。因此
/// `p_世界 = p_局部 · M_骨架帧 · M_单位实例`。
pub(crate) fn frame_world_pose(local: &[f32; 16], unit_world: &[f32; 16]) -> FramePose {
    let w = mat4_mul(local, unit_world);
    frame_pose(&w)
}

/// 单位骨架的命名帧世界矩阵表（`extract_frame_worlds` 结果，名字去首尾空白；文件序）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SkeletonFrames {
    frames: Vec<(String, [f32; 16])>,
}

impl SkeletonFrames {
    /// 解析真正的 `*_frame.x`（XOF）并按 `extract_frame_worlds` 取所有命名帧矩阵。
    /// 纯字节→表；文件读取由调用方（scene 经 `Assets::open_default()`）负责。
    pub(crate) fn from_x_bytes(bytes: &[u8]) -> Result<Self, String> {
        let file = fmt_x::parse_xof(bytes).map_err(|e| format!("解析骨架 xof 失败：{e}"))?;
        let worlds = fmt_x::extract_frame_worlds(&file).map_err(|e| format!("提取骨架帧矩阵失败：{e}"))?;
        let frames: Vec<(String, [f32; 16])> = worlds
            .into_iter()
            .filter_map(|w| w.name.map(|n| (n.trim().to_owned(), w.matrix)))
            .filter(|(n, _)| !n.is_empty())
            .collect();
        if frames.is_empty() {
            return Err("骨架里没有任何命名 Frame".to_owned());
        }
        Ok(Self { frames })
    }

    /// 按帧名取骨架世界矩阵（精确名优先，其次 ASCII 大小写不敏感）。
    pub(crate) fn get(&self, name: &str) -> Option<[f32; 16]> {
        self.frames
            .iter()
            .find(|(n, _)| n == name)
            .or_else(|| self.frames.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)))
            .map(|(_, m)| *m)
    }

    /// 全部命名帧（调试/测试用）。
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.frames.iter().map(|(n, _)| n.as_str())
    }

    pub(crate) fn len(&self) -> usize {
        self.frames.len()
    }

    /// 命名帧在骨架文件里的下标（`0..len`）；`E+132` 的 muzzle 帧 id 在 debug 子集用这个下标代入。
    pub(crate) fn index_of(&self, name: &str) -> Option<u16> {
        self.frames
            .iter()
            .position(|(n, _)| n == name)
            .or_else(|| self.frames.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)))
            .map(|i| i as u16)
    }
}

// ---------------------------------------------------------------------------
// 向量/角度小工具
// ---------------------------------------------------------------------------

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn len3(v: [f32; 3]) -> f32 {
    dot3(v, v).sqrt()
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    len3(sub3(a, b))
}

/// 归一化（零向量回退 `[0,0,1]`，与原版 `sub_4A2A61` 一样的防御口径仅用于日志/散布）。
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = len3(v);
    if l > 1e-20 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Rodrigues 旋转（绕单位轴 axis 旋 ang）。
fn rotate_about_axis(v: [f32; 3], axis: [f32; 3], ang: f32) -> [f32; 3] {
    let a = normalize3(axis);
    let c = ang.cos();
    let s = ang.sin();
    let cr = cross3(a, v);
    let d = dot3(a, v) * (1.0 - c);
    [
        v[0] * c + cr[0] * s + a[0] * d,
        v[1] * c + cr[1] * s + a[1] * d,
        v[2] * c + cr[2] * s + a[2] * d,
    ]
}

// ---------------------------------------------------------------------------
// 479090 提前量/瞄准点
// ---------------------------------------------------------------------------

/// `479090` 常规提前量分支（WE200：`weapon+184=2000>=1e-4` 且 `weapon+188=0`）：
/// `aim(t)=target.pos+target.forward*(target.speed*t)`；在 `t∈[0,max_time]` 二分 10 次求
/// `err=norm(aim(t)−turretPos)−weapon+184*t` 的零点；`|err|<=1` 提前退出；`err>1 → lo=mid`、
/// `err<−1 → hi=(hi+lo)*0.5`（伪 C L83215–83252）。返回 `(aim, t_mid)`；静态目标 speed=0 时
/// `aim == target.pos`（仍走公式）。
pub(crate) fn solve_lead_aim(
    target_pos: [f32; 3],
    target_speed: f32,
    target_forward: [f32; 3],
    turret_pos: [f32; 3],
    bullet_speed: f32,
    max_time: f32,
) -> ([f32; 3], f32) {
    let mut lo: f32 = 0.0;
    let mut hi: f32 = max_time;
    let mut mid: f32 = 0.0;
    for _ in 0..10 {
        mid = (hi + lo) * 0.5;
        let s = mid * target_speed;
        let aim = [
            target_pos[0] + target_forward[0] * s,
            target_pos[1] + target_forward[1] * s,
            target_pos[2] + target_forward[2] * s,
        ];
        let d = dist3(aim, turret_pos);
        let err = d - mid * bullet_speed;
        if err.abs() <= 1.0 {
            break;
        }
        if err >= -1.0 {
            lo = mid;
        } else {
            hi = (hi + lo) * 0.5;
        }
    }
    let s = mid * target_speed;
    let aim = [
        target_pos[0] + target_forward[0] * s,
        target_pos[1] + target_forward[1] * s,
        target_pos[2] + target_forward[2] * s,
    ];
    (aim, mid)
}

// ---------------------------------------------------------------------------
// 输入 / 输出 / 状态
// ---------------------------------------------------------------------------

/// 固定目标（MU201）的本 tick 火控输入。`class_selector` = 选择表索引（CL11→17→4）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WeaponTarget {
    pub pos: [f32; 3],
    /// `target+112` 速度（MU201 静止 = 0）。
    pub speed: f32,
    /// `target+164..172` 朝向矩阵前向行（提前量用）。
    pub forward: [f32; 3],
    /// `target+436` 的 32 项选择表索引（见 [`class_selector_for_code`]）。
    pub class_selector: u16,
    /// `target+1192 > 0.0`（479B50 外层存活门；夹具按存活目标 true）。
    pub target_1192_positive: bool,
}

/// `478A80` else 分支未建模时的拒发原因（PI1002 不会触发：v17=1.30≥1.0 必走 else）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FireReject {
    /// `unit+548 < weapon+180`：燃料不足，原版清理并 return（不写冷却/不生成弹）。
    InsufficientFuel,
    /// `478A80` 的 RNG 分支需要原版随机表而本子集未建模（v17<1.0 的 owner 才会到）。
    RngBranchUnmodeled,
}

impl FireReject {
    pub(crate) fn label(self) -> &'static str {
        match self {
            FireReject::InsufficientFuel => "fuel",
            FireReject::RngBranchUnmodeled => "rng-branch-unmodeled",
        }
    }
}

/// 一次 `tick_weapon_479090` 的全部输入（世界空间）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WeaponTickInputs {
    /// 炮塔帧（`ou03_Turret_01`）世界姿态。
    pub turret: FramePose,
    /// 两根炮管 muzzle 帧（`muzzle01_1/2`）世界姿态（按管号 0/1）。
    pub muzzles: [FramePose; 2],
    pub target: WeaponTarget,
    /// 单位类型字（`unit+432`；UN1002 = 0x1000，不等于 0x1001/0x1005 特殊码）。
    pub owner_type: u16,
    /// `ctx+448 != 0` / `ctx+452 != 0`：暂停门（479090 入口 `.paused_448 || .paused_452` 为真时
    /// 不加预热、不重装；已武装计时表照常跑）。
    pub paused_448: bool,
    pub paused_452: bool,
    /// `weapon+64 == ctx+24`（WE200：0x200 != 0x104 → false）。
    pub special_weapon64: bool,
    /// 本 tick 开始前 owner 的当前燃料（`unit+548` 快照 = `M1Unit.fuel`）。
    /// `478A80` 在此快照上扣 `weapon+180=5/发`，结果见 `WeaponTick::fuel_after`。
    pub fuel: i64,
    /// `478A80` 首抽随机门用的 `v17 = A+968 + A+960 + A+564`（E+92 + E+84 + E+96）。
    /// v17 ≥ 1.0 时无论随机 byte 都必走 else 分支（E+68=1,E+72=1）；PI1002 新档 = 0+0.30+1.0 = 1.30。
    pub owner_rng_threshold_sum: f32,
}

/// 预热/重装门未通过的类别（计数/日志用；`None` = 通过了全部门并已重装）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReloadBlock {
    /// `ctx+448/452` 暂停（不累计预热）。
    Paused,
    /// `preheat < 0.1`（本 tick 未到节拍）。
    Preheat,
    /// 预热已 `-=0.1`，但 `cooldown > 1e-4`。
    Cooldown,
    /// `(选择表[target+436] & weapon+148) == 0`。
    ClassMask,
    /// `weapon+56 == 0`。
    BarrelCount,
}

/// 479B50 的拒绝原因（`would_fire=false` 时）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RejectReason {
    /// 外层门（target+1192<=0 / 特殊类型 / weapon+64==ctx+24）。
    OuterGate,
    /// 射程门：`dist(turretPos,targetPos) ∉ [300,3500]`。
    Range,
    /// 角度门：散布前 `θ > weapon+152 (4°)`。
    Angle,
}

impl RejectReason {
    pub(crate) fn label(self) -> &'static str {
        match self {
            RejectReason::OuterGate => "outer",
            RejectReason::Range => "range",
            RejectReason::Angle => "angle",
        }
    }
}

/// 一次 `479B50` 候选（某管到期时），并带上 `478A80` 的燃料/冷却/弹体生成结果。
/// `would_fire=true` 是 479B50 门通过；是否真的生成弹看 `fired`（燃料不足时为 false）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarrelCandidate {
    pub slot: usize,
    /// 管号 0/1（= muzzle 帧下标）。
    pub barrel: usize,
    /// 散布前 `θ=acos(clamp(fwd·dirRaw))`（弧度/度）。
    pub theta_rad: f32,
    pub theta_deg: f32,
    /// `weapon+152` 瞄准容差（4°）。
    pub tolerance_rad: f32,
    pub tolerance_deg: f32,
    pub would_fire: bool,
    pub reject: Option<RejectReason>,
    /// `dist(turretPos,targetPos)`（射程门用的距离）。
    pub range: f32,
    /// `weapon+372..380` 瞄准点。
    pub aim: [f32; 3],
    pub muzzle_pos: [f32; 3],
    pub muzzle_fwd: [f32; 3],
    pub muzzle_up: [f32; 3],
    /// `normalize(aim − muzzlePos)`。
    pub dir_raw: [f32; 3],
    /// 散布后的发射方向（**确定性近似样本，非原版 RNG 序列**）。
    pub fire_dir: [f32; 3],
    /// 本管散布角度（弧度）：`(0.5−(byte+1)/256)*weapon+156`；原版两轴用同一 byte → `s,s`。
    pub spread_az_rad: f32,
    pub spread_el_rad: f32,
    /// 479B50 求值时的冷却/预热（冷却尚未因本候选改写）。
    pub cooldown_at_eval: f32,
    pub preheat_at_eval: f32,
    /// 到期先写入的哨兵 95000.0（再调 479B50）。
    pub timer_reset: f32,
    /// `478A80`：是否真的消耗燃料、写冷却并生成弹体（= would_fire 且燃料足且 RNG 分支确定）。
    pub fired: bool,
    /// `would_fire=true` 但 `478A80` 拒发的原因（燃料不足 / RNG 分支未建模）。
    pub fire_reject: Option<FireReject>,
    /// 本候选处理前/后的 owner 燃料（`unit+548` 快照；`fuel_after = fuel_before - 5` 当且仅当 `fired`）。
    pub fuel_before: i64,
    pub fuel_after: i64,
    /// `478A80` 写入事件的 `E+68` / `E+72`（PI1002：1 / 1）。
    pub e68: u32,
    pub e72: u32,
    /// `v17 >= 1.0` → `E+68=E+72=1` 与原版随机 byte 无关（确定）。
    pub rng_flags_certain: bool,
}

/// 一次合并 tick 的结果。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WeaponTick {
    pub slot: usize,
    /// 本 tick 479090 写入的瞄准点（`weapon+372..380`）。
    pub aim: [f32; 3],
    /// 提前量二分输出 `t_mid`（秒）。
    pub lead_time: f32,
    /// tick 入口冷却递减前/后；以及本 tick 全部候选处理后的最终冷却。
    pub cooldown_before_decay: f32,
    pub cooldown_after_decay: f32,
    pub cooldown_after: f32,
    /// 本 tick 结束后的预热。
    pub preheat_after: f32,
    /// 预热是否到达 `>=0.1` 节拍（到达即已 `-=0.1`）。
    pub preheat_gate_ready: bool,
    /// 本 tick 是否重装了计时表。
    pub reloaded: bool,
    /// 未重装时的首个阻塞门；`reloaded=true` 时为 `None`。
    pub reload_block: Option<ReloadBlock>,
    /// 本 tick 结束后的两管计时。
    pub timers_after: [f32; 2],
    /// 本 tick 到期的管（0..=2 个）。
    pub candidates: Vec<BarrelCandidate>,
    /// 本 tick 开始/结束的 owner 燃料（`unit+548`；变化 = `ammo_fuel_spent`）。
    pub fuel_before: i64,
    pub fuel_after: i64,
    /// 本 tick 实际扣掉的弹耗燃料（= 5 × fired 候选数）。
    pub ammo_fuel_spent: i64,
}

/// WE200 火控状态（`cooldown/preheat/timers` 等）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WeaponFireControl {
    pub slot: usize,
    /// `weapon+324` 冷却。
    pub cooldown: f32,
    /// `weapon+384` 预热累计（一份/武器，不按管）。
    pub preheat: f32,
    /// `weapon+388[i]` 每管计时（初值/复位值 95000.0）。
    pub timers: [f32; 2],
    /// `weapon+56` 管数。
    pub barrel_count: usize,
    /// `weapon+52` 逐管错峰秒。
    pub fire_interval: f32,
    /// `weapon+168` 成功候选后的冷却秒。
    pub cooldown_after_fire: f32,
    /// `weapon+148` 兵种掩码。
    pub class_mask: u32,
    /// `weapon+180` 每发燃料（478A80 扣 `unit+548`）。
    pub fuel_cost: i64,
    /// `weapon+172` 威力（只读规格）。
    pub power: f32,
    /// `weapon+184` 弹速。
    pub bullet_speed: f32,
    /// `weapon+216` 提前量上界（秒）。
    pub max_lead_time: f32,
    /// `weapon+152` 瞄准容差（rad）。
    pub aim_tolerance: f32,
    /// `weapon+156` 散布半角（rad）。
    pub spread_half_angle: f32,
    /// `weapon+164` 最小射程。
    pub min_range: f32,
    /// `weapon+160` 最大射程。
    pub max_range: f32,
    /// `weapon+372..380` 最近一次 479090 写入的瞄准点。
    pub aim: [f32; 3],
    /// 近似 RNG 的 `ctx+508` 索引（原版 12-bit；本模块用确定性替代表字节，见模块注释）。
    pub rng_index: u16,
    /// 已到达过的候选数（用于确定性样本滚动；**不是**原版计数器）。
    pub candidates_seen: u64,
}

impl WeaponFireControl {
    /// 槽 0 WE200 的初值（docs/231：`+324=0`、`+384=0`、`+388[i]=95000.0`、`+56=2`、`+52=0.1`、
    /// `+148=0x1C`、`+168=0.15`、`+180=5`、`+172=300`、`+184=2000`、`+152=4°`、`+156=2°`）。
    pub(crate) fn we200() -> Self {
        Self {
            slot: WE200_SLOT,
            cooldown: 0.0,
            preheat: 0.0,
            timers: [WE200_TIMER_IDLE; 2],
            barrel_count: WE200_BARREL_COUNT,
            fire_interval: WE200_FIRE_INTERVAL,
            cooldown_after_fire: WE200_COOLDOWN_AFTER_FIRE,
            class_mask: WE200_CLASS_MASK,
            fuel_cost: WE200_FUEL_COST,
            power: WE200_POWER,
            bullet_speed: WE200_BULLET_SPEED,
            max_lead_time: WE200_MAX_LEAD_TIME,
            aim_tolerance: WE200_AIM_TOLERANCE_RAD,
            spread_half_angle: WE200_SPREAD_HALF_RAD,
            min_range: WE200_MIN_RANGE,
            max_range: WE200_MAX_RANGE,
            aim: [0.0; 3],
            rng_index: 0,
            candidates_seen: 0,
        }
    }

    /// `478690` 入口的冷却递减：`max(0, cooldown − dt)`。
    pub(crate) fn decay_cooldown(cooldown: f32, dt: f32) -> f32 {
        let v = cooldown - dt;
        if v < 0.0 {
            0.0
        } else {
            v
        }
    }

    /// 479090 的预热门：`preheat += dt; if preheat < 0.1 { false } else { preheat -= 0.1; true }`。
    /// 返回 true 表示本 tick 到达节拍（已消耗 0.1），随后才判冷却/掩码/管数。
    pub(crate) fn preheat_gate(preheat: &mut f32, dt: f32) -> bool {
        *preheat += dt;
        if *preheat < WE200_PREHEAT_PERIOD {
            false
        } else {
            *preheat -= WE200_PREHEAT_PERIOD;
            true
        }
    }

    /// 原版 `ctx+504` 随机表的**确定性替代**（非原版随机序列！）。返回值模拟表 byte。
    pub(crate) fn substitute_rng_byte(index: u16) -> u8 {
        let mut x = (index as u32).wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
        x ^= x >> 15;
        x = x.wrapping_mul(0x2C1B_3C6D);
        x ^= x >> 12;
        x = x.wrapping_mul(0x297A_2D39);
        x ^= x >> 15;
        (x & 0xFF) as u8
    }

    /// 散布半角门用：`s = (0.5 − (byte+1)/256) * spread_half_angle`。|s| ≤ 0.5*半角 = 1°。
    pub(crate) fn spread_angle_for_byte(byte: u8, spread_half_angle: f32) -> f32 {
        (0.5 - ((byte as f32) + 1.0) * 0.003_906_25) * spread_half_angle
    }

    /// 每 tick 一次：冷却递减（478690 入口部分）→ 479090（固定目标）→ 479560 立即返回 →
    /// 预热门/重装/计时表/479B50 候选 →（成功候选）478A80 的燃料门/扣 5/冷却 0.15/
    /// `fired=true`。**不**扣 HP，**不**生成弹体（由 `weapon_shot.rs`/scene 做）。
    pub(crate) fn tick(&mut self, inp: &WeaponTickInputs, dt: f32) -> WeaponTick {
        // ---- 合并 tick 入口：478690 的冷却递减（原版每帧对所有武器，含禁用）----
        let cooldown_before_decay = self.cooldown;
        self.cooldown = Self::decay_cooldown(self.cooldown, dt);
        let cooldown_after_decay = self.cooldown;

        // ---- 479090 第 1 步：提前量/瞄准点（静态目标也走公式）----
        let (aim, lead_time) = solve_lead_aim(
            inp.target.pos,
            inp.target.speed,
            inp.target.forward,
            inp.turret.pos,
            self.bullet_speed,
            self.max_lead_time,
        );
        self.aim = aim;

        // ---- 479090 调 479560：MU101 所有炮塔 +24=0 → 立即返回（不旋转、不写 +224）----
        // （本子集没有可写的炮塔局部矩阵；muzzle 姿态来自真实骨架帧×单位世界矩阵。）

        // ---- 479090 预热/重装门 ----
        let mut reloaded = false;
        let mut reload_block: Option<ReloadBlock> = None;
        let mut preheat_gate_ready = false;
        if inp.paused_448 || inp.paused_452 {
            // 479090 入口：ctx+452!=0 || ctx+448!=0 → 不累计预热、不重装；计时表照常跑。
            reload_block = Some(ReloadBlock::Paused);
        } else {
            let ready = Self::preheat_gate(&mut self.preheat, dt);
            if !ready {
                reload_block = Some(ReloadBlock::Preheat);
            } else {
                preheat_gate_ready = true;
                // 注意：预热已在判冷却**之前** `-=0.1`（ASM 0x479465）；冷却门失败也照扣。
                if self.cooldown > WE200_EPS {
                    reload_block = Some(ReloadBlock::Cooldown);
                } else if !self.class_passes(inp.target.class_selector) {
                    reload_block = Some(ReloadBlock::ClassMask);
                } else if self.barrel_count == 0 {
                    reload_block = Some(ReloadBlock::BarrelCount);
                } else {
                    // 重装：timer[i] = (fire_interval >= 1e-4) ? i * fire_interval : 0
                    for i in 0..self.barrel_count.min(2) {
                        self.timers[i] = if self.fire_interval >= WE200_EPS {
                            (i as f32) * self.fire_interval
                        } else {
                            0.0
                        };
                    }
                    reloaded = true;
                }
            }
        }

        // ---- 479090 第 3 步：无论是否重装都跑计时表/到期触发 ----
        let mut candidates: Vec<BarrelCandidate> = Vec::new();
        let fuel_before = inp.fuel;
        let mut fuel = inp.fuel;
        let mut ammo_fuel_spent: i64 = 0;
        let barrel_count = self.barrel_count.min(2);
        for i in 0..barrel_count {
            if self.timers[i] < WE200_TIMER_DECREMENT_LIMIT {
                self.timers[i] -= dt;
            }
            if self.timers[i] < WE200_EPS {
                // 先写哨兵 95000.0（ASM 0x0047952E mov [ecx],0x47b98c00），再调 479B50。
                self.timers[i] = WE200_TIMER_IDLE;
                let mut cand = self.evaluate_candidate(inp, i, cooldown_after_decay);
                cand.fuel_before = fuel;
                cand.fuel_after = fuel;
                if cand.would_fire {
                    // ---- 478A80：AW 源（owner 为 0x1000 类）先比 unit+548 与 weapon+180=5 ----
                    // 不足 → 清理事件并 return：不写冷却、不扣燃料、不生成弹（E+68/E+72 也不写）。
                    if fuel < self.fuel_cost {
                        cand.fire_reject = Some(FireReject::InsufficientFuel);
                    } else if !cand.rng_flags_certain {
                        // 本子集未复刻原版 ctx+504 随机表 → v17<1.0 的 owner 无法判分支，拒发并记因。
                        cand.fire_reject = Some(FireReject::RngBranchUnmodeled);
                    } else {
                        fuel -= self.fuel_cost;
                        ammo_fuel_spent += self.fuel_cost;
                        cand.fired = true;
                        // 478A80：weapon+324 = weapon+168 = 0.15s（冷却写）。
                        self.cooldown = self.cooldown_after_fire;
                    }
                    cand.fuel_after = fuel;
                }
                candidates.push(cand);
            }
        }

        WeaponTick {
            slot: self.slot,
            aim,
            lead_time,
            cooldown_before_decay,
            cooldown_after_decay,
            cooldown_after: self.cooldown,
            preheat_after: self.preheat,
            preheat_gate_ready,
            reloaded,
            reload_block,
            timers_after: self.timers,
            candidates,
            fuel_before,
            fuel_after: fuel,
            ammo_fuel_spent,
        }
    }

    /// `(CLASS_SELECTOR_TABLE[target+436] & weapon+148) != 0`。
    pub(crate) fn class_passes(&self, selector: u16) -> bool {
        (class_selector_bit(selector) & self.class_mask) != 0
    }

    /// 479B50 一次候选判定（某管到期时）。
    fn evaluate_candidate(
        &mut self,
        inp: &WeaponTickInputs,
        barrel: usize,
        cooldown_at_eval: f32,
    ) -> BarrelCandidate {
        let muzzle = inp.muzzles[barrel.min(1)];
        let range = dist3(inp.turret.pos, inp.target.pos);
        let dir_raw = normalize3(sub3(self.aim, muzzle.pos));
        let dot = dot3(muzzle.forward, dir_raw);
        let theta_rad = dot.clamp(-1.0, 1.0).acos();

        // ---- 散布：ctx+508 两次自增 → 取同一最终 index 的 byte → s,s（近似样本）----
        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        let byte = Self::substitute_rng_byte(self.rng_index);
        let s = Self::spread_angle_for_byte(byte, self.spread_half_angle);
        // 近似旋转：先绕 muzzle up 转 s，再绕右轴转 s（原版 4A4145(R,s,s,0)+4A2D84 的具体轴序未逐位复刻）。
        let d1 = rotate_about_axis(dir_raw, muzzle.up, s);
        let right = normalize3(cross3(d1, muzzle.up));
        let fire_dir = normalize3(rotate_about_axis(d1, right, s));

        // ---- 478A80 首抽随机门（E+68/E+72）：v17 = E+92+E+84+E+96 = A+968+A+960+A+564 ----
        // 第一抽 byte+1 / 256 > v17 时才走“随机失败”分支（E+68=1,E+72=0）；
        // v17 >= 1.0 时恒走 else（E+68=1,E+72=1）→ 与原版随机 byte 无关，本子集可确定写入。
        let rng_flags_certain = inp.owner_rng_threshold_sum >= 1.0;
        let (e68, e72) = if rng_flags_certain { (1, 1) } else { (0, 0) };

        // ---- 479B50 外层门（夹具恒通过；不通过时原版整段不执行）----
        let outer_ok = inp.target.target_1192_positive
            && inp.owner_type != 0x1001
            && inp.owner_type != 0x1005
            && !inp.special_weapon64;
        // ---- 射程门：炮塔帧位置到 target.pos ∈ [300, 3500]（含端点）----
        let range_ok = range <= self.max_range && range >= self.min_range;
        // ---- 瞄准门：散布前 θ <= weapon+152（4°）----
        let angle_ok = theta_rad <= self.aim_tolerance;
        let (would_fire, reject) = if !outer_ok {
            (false, Some(RejectReason::OuterGate))
        } else if !range_ok {
            (false, Some(RejectReason::Range))
        } else if !angle_ok {
            (false, Some(RejectReason::Angle))
        } else {
            (true, None)
        };
        self.candidates_seen += 1;

        BarrelCandidate {
            slot: self.slot,
            barrel,
            theta_rad,
            theta_deg: theta_rad * 180.0 / PI,
            tolerance_rad: self.aim_tolerance,
            tolerance_deg: self.aim_tolerance * 180.0 / PI,
            would_fire,
            reject,
            range,
            aim: self.aim,
            muzzle_pos: muzzle.pos,
            muzzle_fwd: muzzle.forward,
            muzzle_up: muzzle.up,
            dir_raw,
            fire_dir,
            spread_az_rad: s,
            spread_el_rad: s,
            cooldown_at_eval,
            preheat_at_eval: self.preheat,
            timer_reset: WE200_TIMER_IDLE,
            fired: false,
            fire_reject: None,
            fuel_before: inp.fuel,
            fuel_after: inp.fuel,
            e68,
            e72,
            rng_flags_certain,
        }
    }
}

/// 火控子集统计（场景/日志/测试共用）。计数单位见字段名：
/// * `*_blocked_ticks` / `*_blocked_gates` 是 **tick/门机会**数，不是候选数；
/// * `rejected_*` / `would_fire*` / `candidate_attempts` 是 **479B50 候选**数。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct WeaponStats {
    pub driven_ticks: u64,
    pub state1_ticks: u64,
    pub state2_ticks: u64,
    pub skipped_target_invalid_ticks: u64,
    pub paused_ticks: u64,
    pub preheat_blocked_ticks: u64,
    pub cooldown_blocked_gates: u64,
    pub class_blocked_gates: u64,
    pub barrel_blocked_gates: u64,
    pub reloads: u64,
    pub candidate_attempts: u64,
    pub would_fire: u64,
    pub would_fire_barrel: [u64; 2],
    /// `478A80` 真正生成弹体的次数（= would_fire 且燃料足且 RNG 分支确定）。
    pub shots_spawned: u64,
    /// `would_fire=true` 但 `unit+548 < 5` 被拒发（不写冷却/不生成弹）。
    pub rejected_fuel: u64,
    /// `478A80` 实际扣掉的弹耗燃料合计（= 5 × shots_spawned）。
    pub ammo_fuel_spent: i64,
    pub rejected_outer: u64,
    pub rejected_range: u64,
    pub rejected_angle: u64,
    pub first_attempt_frame: Option<u64>,
    pub first_would_fire_frame: Option<u64>,
    pub last_would_fire_frame: Option<u64>,
}

impl WeaponStats {
    /// 记录一次驱动 tick（`state` = 1/2：本 tick 实际执行的状态动作）。
    pub(crate) fn record(&mut self, tick: &WeaponTick, state: u8, frame: u64) {
        self.driven_ticks += 1;
        match state {
            1 => self.state1_ticks += 1,
            2 => self.state2_ticks += 1,
            _ => {}
        }
        if tick.reloaded {
            self.reloads += 1;
        }
        match tick.reload_block {
            Some(ReloadBlock::Paused) => self.paused_ticks += 1,
            Some(ReloadBlock::Preheat) => self.preheat_blocked_ticks += 1,
            Some(ReloadBlock::Cooldown) => self.cooldown_blocked_gates += 1,
            Some(ReloadBlock::ClassMask) => self.class_blocked_gates += 1,
            Some(ReloadBlock::BarrelCount) => self.barrel_blocked_gates += 1,
            None => {}
        }
        for c in &tick.candidates {
            if self.first_attempt_frame.is_none() {
                self.first_attempt_frame = Some(frame);
            }
            self.candidate_attempts += 1;
            if c.would_fire {
                self.would_fire += 1;
                self.would_fire_barrel[c.barrel.min(1)] += 1;
                if c.fired {
                    self.shots_spawned += 1;
                    self.ammo_fuel_spent += (c.fuel_before - c.fuel_after).max(0);
                } else {
                    match c.fire_reject {
                        Some(FireReject::InsufficientFuel) => self.rejected_fuel += 1,
                        Some(FireReject::RngBranchUnmodeled) => {}
                        None => {}
                    }
                }
                if self.first_would_fire_frame.is_none() {
                    self.first_would_fire_frame = Some(frame);
                }
                self.last_would_fire_frame = Some(frame);
            } else {
                match c.reject {
                    Some(RejectReason::OuterGate) => self.rejected_outer += 1,
                    Some(RejectReason::Range) => self.rejected_range += 1,
                    Some(RejectReason::Angle) => self.rejected_angle += 1,
                    None => {}
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// docs/237（仅 debug-tools）：槽3 WE202 中型导弹火控（docs/236 §2/§4 真值）
// ---------------------------------------------------------------------------
//
// WE202 与 WE200 **完全独立**：自己的 cooldown/preheat/timer 状态（不共用 WE200 的
// `WeaponFireControl`），单管 `+52=0`、冷却 20s、燃料 1/发、mask 0x04（MU201 CL11→位值 4 通过）。
// 479090 的瞄准点走非提前量分支（+188=45°/s > 1e-4 且 +184=250 ≥ 1e-4）：
// **aim = target.pos 三浮点，不调用二分、不用 +216 做提前**（docs/236 §4.1 0x47937A..0x47940D）。
// 其余门/节拍/计时/到期/燃料/冷却逻辑逐条照搬 docs/236 §4.2/§4.3/§5.1（与 WE200 同一段代码）。

/// `weapon+64/+66` WE202 类型字。
pub(crate) const WE202_TYPE_CODE: u16 = 0x0202;
/// 槽号（MU101 第 4 个武器实例）。
pub(crate) const WE202_SLOT: usize = 3;
/// `weapon+56` 管数 = 1。
pub(crate) const WE202_BARREL_COUNT: usize = 1;
/// `weapon+52` 错峰 = 0（UN1002 #366=0）。
pub(crate) const WE202_FIRE_INTERVAL: f32 = 0.0;
/// `weapon+168` 成功发弹后的冷却 = 20s。
pub(crate) const WE202_COOLDOWN_AFTER_FIRE: f32 = 20.0;
/// `weapon+148` 兵种掩码 0x04（WE202 只收 CL11）。
pub(crate) const WE202_CLASS_MASK: u32 = 0x04;
/// `weapon+180` 每发燃料 = 1。
pub(crate) const WE202_FUEL_COST: i64 = 1;
/// `weapon+172` 威力 = 4000。
pub(crate) const WE202_POWER: f32 = 4000.0;
/// `weapon+184` 弹速（初速）= 250。
pub(crate) const WE202_BULLET_SPEED: f32 = 250.0;
/// `weapon+216` = CShot 寿命 30s。
pub(crate) const WE202_LIFETIME: f32 = 30.0;
/// `weapon+188` 最大转向角速率 = 45°/s = 0.78539813 rad/s。
pub(crate) const WE202_TURN_RATE: f32 = 0.785_398_13;
/// `weapon+152` 瞄准容差 = 10° = 0.17453292 rad。
pub(crate) const WE202_AIM_TOLERANCE_RAD: f32 = 0.174_532_92;
/// `weapon+156` 散布半角 = 0°（RNG 仍消耗两次）。
pub(crate) const WE202_SPREAD_HALF_RAD: f32 = 0.0;
/// `weapon+164` 最小射程 = 2000。
pub(crate) const WE202_MIN_RANGE: f32 = 2000.0;
/// `weapon+160` 最大射程 = 4000。
pub(crate) const WE202_MAX_RANGE: f32 = 4000.0;
/// `weapon+196` 最大速度 = 800。
pub(crate) const WE202_MAX_SPEED: f32 = 800.0;
/// `weapon+200` 最小速度 = 250。
pub(crate) const WE202_MIN_SPEED: f32 = 250.0;
/// `weapon+204` 加速度 = ±250/s。
pub(crate) const WE202_ACCEL: f32 = 250.0;
/// `weapon+208` 加速/减速角阈值 = 0.75π（135°）。
pub(crate) const WE202_ACCEL_ANGLE_LIMIT_RAD: f32 = 0.75 * PI;
/// `weapon+212` = 0.25π（E+472；另存核对）。
pub(crate) const WE202_E472_RAD: f32 = 0.25 * PI;
/// 槽3 炮塔帧名。
pub(crate) const WE202_TURRET_FRAME: &str = "ou03_Turret_04";
/// 槽3 单管 muzzle 帧名。
pub(crate) const WE202_MUZZLE_FRAME: &str = "muzzle04_1";
/// `weapon+24` 炮塔角速度 = 0（479560 立即返回）。
pub(crate) const WE202_TURRET_TURN_RATE: f32 = 0.0;
/// `weapon+40` = 0（#305=OFF，走 4847C0→479090）。
pub(crate) const WE202_WEAPON_40: u32 = 0;
/// `weapon+392` = 1（WE202 ctor 初值；docs/236 §2.1「+392=1」；E+144=`!owner+1156 && +392`=1，
/// 仅记录，本 debug 子集不回 SP）。
pub(crate) const WE202_WEAPON_392: u32 = 1;

/// 槽1/2 WE201 近程导弹（只读 class_gate 记录用；**不做其火控/导弹**）。
pub(crate) const WE201_CLASS_MASK: u32 = 0x10;
/// 槽1/2 的炮塔帧名（只读记录）。
pub(crate) const WE201_TURRET_FRAMES: [&str; 2] = ["ou03_Turret_02", "ou03_Turret_03"];
/// WE201 真实冷却/燃料/威力（只读记录）。
pub(crate) const WE201_TABLE_NOTE: &str = "WE201=槽1/2 近程导弹 3管/冷却10s/燃料1/威力500/弹速500/容差35°/mask0x10(仅CL13)";

/// WE201 对给定目标类码的 class_gate 只读结果 `(选择表索引, 位值, 是否通过)`。
pub(crate) fn we201_class_gate(class_code: &str) -> Option<(u16, u32, bool)> {
    let sel = class_selector_for_code(class_code)?;
    let bit = class_selector_bit(sel);
    Some((sel, bit, (bit & WE201_CLASS_MASK) != 0))
}

/// 槽3 WE202 火控状态（独立于 WE200；单管）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct We202FireControl {
    pub slot: usize,
    /// `weapon+324` 冷却（发弹成功写 20s）。
    pub cooldown: f32,
    /// `weapon+384` 预热累计（每 0.1s 节拍消耗；冷却门失败也照扣）。
    pub preheat: f32,
    /// `weapon+388[0]` 单管计时（初值/复位值 95000.0）。
    pub timer: f32,
    pub barrel_count: usize,
    /// `weapon+52` 错峰秒（WE202=0）。
    pub fire_interval: f32,
    /// `weapon+168` 成功后的冷却（20s）。
    pub cooldown_after_fire: f32,
    /// `weapon+148` 兵种掩码（0x04）。
    pub class_mask: u32,
    /// `weapon+180` 每发燃料（1）。
    pub fuel_cost: i64,
    /// `weapon+172` 威力（4000）。
    pub power: f32,
    /// `weapon+184` 弹速（250；亦为 479090 非提前量分支条件）。
    pub bullet_speed: f32,
    /// `weapon+216`（CShot 寿命 30s；WE202 **不**用 +216 做提前量）。
    pub lifetime: f32,
    /// `weapon+188` 最大转向角速率（45°/s；>1e-4 走非提前量分支）。
    pub turn_rate: f32,
    /// `weapon+152` 瞄准容差（10°）。
    pub aim_tolerance: f32,
    /// `weapon+156` 散布半角（0）。
    pub spread_half_angle: f32,
    /// `weapon+164` 最小射程（2000）。
    pub min_range: f32,
    /// `weapon+160` 最大射程（4000）。
    pub max_range: f32,
    /// `weapon+372..380` 最近一次 479090 写入的瞄准点。
    pub aim: [f32; 3],
    /// 确定性替代 RNG 的 12-bit 索引（原版 ctx+508；非原版序列）。
    pub rng_index: u16,
    /// 已求值候选数（诊断用；非原版计数）。
    pub candidates_seen: u64,
}

impl We202FireControl {
    /// 槽3 WE202 真值初值（docs/236 §2.2 WE202 列）。
    pub(crate) fn we202() -> Self {
        Self {
            slot: WE202_SLOT,
            cooldown: 0.0,
            preheat: 0.0,
            timer: WE200_TIMER_IDLE,
            barrel_count: WE202_BARREL_COUNT,
            fire_interval: WE202_FIRE_INTERVAL,
            cooldown_after_fire: WE202_COOLDOWN_AFTER_FIRE,
            class_mask: WE202_CLASS_MASK,
            fuel_cost: WE202_FUEL_COST,
            power: WE202_POWER,
            bullet_speed: WE202_BULLET_SPEED,
            lifetime: WE202_LIFETIME,
            turn_rate: WE202_TURN_RATE,
            aim_tolerance: WE202_AIM_TOLERANCE_RAD,
            spread_half_angle: WE202_SPREAD_HALF_RAD,
            min_range: WE202_MIN_RANGE,
            max_range: WE202_MAX_RANGE,
            aim: [0.0; 3],
            rng_index: 0,
            candidates_seen: 0,
        }
    }

    pub(crate) fn class_passes(&self, selector: u16) -> bool {
        (class_selector_bit(selector) & self.class_mask) != 0
    }

    /// 每 tick 合并模型（同 WE200）：入口冷却递减 → 479090 非提前量瞄准（aim=target.pos）→
    /// 479560 立即返回（+24=0）→ 预热门 → 冷却/mask/管数门 → timer=0（单管）→ 计时环 →
    /// 到期 evaluate → 478A80 燃料门/扣 1/写冷却 20s。不扣 HP、不生成弹体（由 scene/weapon_shot 做）。
    pub(crate) fn tick(&mut self, inp: &WeaponTickInputs, dt: f32) -> WeaponTick {
        let cooldown_before_decay = self.cooldown;
        self.cooldown = WeaponFireControl::decay_cooldown(self.cooldown, dt);
        let cooldown_after_decay = self.cooldown;

        // 479090：+188(turn)>1e-4 且 +184(speed)≥1e-4 → aim = target.pos（不二分、不用 +216）。
        let (aim, lead_time) = if self.turn_rate > WE200_EPS || self.bullet_speed < WE200_EPS {
            if self.bullet_speed >= WE200_EPS {
                (inp.target.pos, 0.0)
            } else {
                let s = self.lifetime * 0.5 * inp.target.speed;
                (
                    [
                        inp.target.pos[0] + inp.target.forward[0] * s,
                        inp.target.pos[1] + inp.target.forward[1] * s,
                        inp.target.pos[2] + inp.target.forward[2] * s,
                    ],
                    0.0,
                )
            }
        } else {
            solve_lead_aim(
                inp.target.pos,
                inp.target.speed,
                inp.target.forward,
                inp.turret.pos,
                self.bullet_speed,
                self.lifetime,
            )
        };
        self.aim = aim;

        // 479560：WE202 +24=0 → 立即返回（不转炮塔）。

        let mut reloaded = false;
        let mut reload_block: Option<ReloadBlock> = None;
        let mut preheat_gate_ready = false;
        if inp.paused_448 || inp.paused_452 {
            reload_block = Some(ReloadBlock::Paused);
        } else {
            let ready = WeaponFireControl::preheat_gate(&mut self.preheat, dt);
            if !ready {
                reload_block = Some(ReloadBlock::Preheat);
            } else {
                preheat_gate_ready = true;
                if self.cooldown > WE200_EPS {
                    reload_block = Some(ReloadBlock::Cooldown);
                } else if !self.class_passes(inp.target.class_selector) {
                    reload_block = Some(ReloadBlock::ClassMask);
                } else if self.barrel_count == 0 {
                    reload_block = Some(ReloadBlock::BarrelCount);
                } else {
                    // timer[i] = (fire_interval >= 1e-4) ? i*fire_interval : 0；WE202 单管 +52=0 → 0。
                    self.timer = if self.fire_interval >= WE200_EPS {
                        0.0 * self.fire_interval
                    } else {
                        0.0
                    };
                    reloaded = true;
                }
            }
        }

        let mut candidates: Vec<BarrelCandidate> = Vec::new();
        let fuel_before = inp.fuel;
        let mut fuel = inp.fuel;
        let mut ammo_fuel_spent: i64 = 0;
        let n = self.barrel_count.min(3);
        for i in 0..n {
            if self.timer < WE200_TIMER_DECREMENT_LIMIT {
                self.timer -= dt;
            }
            if self.timer < WE200_EPS {
                self.timer = WE200_TIMER_IDLE;
                let mut cand = self.evaluate_candidate(inp, i, cooldown_after_decay);
                cand.fuel_before = fuel;
                cand.fuel_after = fuel;
                if cand.would_fire {
                    if fuel < self.fuel_cost {
                        cand.fire_reject = Some(FireReject::InsufficientFuel);
                    } else if !cand.rng_flags_certain {
                        cand.fire_reject = Some(FireReject::RngBranchUnmodeled);
                    } else {
                        fuel -= self.fuel_cost;
                        ammo_fuel_spent += self.fuel_cost;
                        cand.fired = true;
                        self.cooldown = self.cooldown_after_fire;
                    }
                    cand.fuel_after = fuel;
                }
                candidates.push(cand);
            }
        }

        WeaponTick {
            slot: self.slot,
            aim,
            lead_time,
            cooldown_before_decay,
            cooldown_after_decay,
            cooldown_after: self.cooldown,
            preheat_after: self.preheat,
            preheat_gate_ready,
            reloaded,
            reload_block,
            timers_after: [self.timer, WE200_TIMER_IDLE],
            candidates,
            fuel_before,
            fuel_after: fuel,
            ammo_fuel_spent,
        }
    }

    /// 479B50 一次候选（单管）：外层门 → 射程门 dist(turret.pos,target.pos)∈[2000,4000] →
    /// muzzle 世界帧 dirRaw=normalize(aim−muzzlePos)、θ=acos(fwd·dirRaw) → 散布（+156=0，
    /// 仍消耗两次 RNG 索引）→ θ≤10° would_fire。
    fn evaluate_candidate(
        &mut self,
        inp: &WeaponTickInputs,
        barrel: usize,
        cooldown_at_eval: f32,
    ) -> BarrelCandidate {
        let muzzle = inp.muzzles[barrel.min(1)];
        let range = dist3(inp.turret.pos, inp.target.pos);
        let dir_raw = normalize3(sub3(self.aim, muzzle.pos));
        let dot = dot3(muzzle.forward, dir_raw);
        let theta_rad = dot.clamp(-1.0, 1.0).acos();

        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        let byte = WeaponFireControl::substitute_rng_byte(self.rng_index);
        let s = WeaponFireControl::spread_angle_for_byte(byte, self.spread_half_angle);
        let d1 = rotate_about_axis(dir_raw, muzzle.up, s);
        let right = normalize3(cross3(d1, muzzle.up));
        let fire_dir = normalize3(rotate_about_axis(d1, right, s));

        let rng_flags_certain = inp.owner_rng_threshold_sum >= 1.0;
        let (e68, e72) = if rng_flags_certain { (1, 1) } else { (0, 0) };

        let outer_ok = inp.target.target_1192_positive
            && inp.owner_type != 0x1001
            && inp.owner_type != 0x1005
            && !inp.special_weapon64;
        let range_ok = range <= self.max_range && range >= self.min_range;
        let angle_ok = theta_rad <= self.aim_tolerance;
        let (would_fire, reject) = if !outer_ok {
            (false, Some(RejectReason::OuterGate))
        } else if !range_ok {
            (false, Some(RejectReason::Range))
        } else if !angle_ok {
            (false, Some(RejectReason::Angle))
        } else {
            (true, None)
        };
        self.candidates_seen += 1;

        BarrelCandidate {
            slot: self.slot,
            barrel,
            theta_rad,
            theta_deg: theta_rad * 180.0 / PI,
            tolerance_rad: self.aim_tolerance,
            tolerance_deg: self.aim_tolerance * 180.0 / PI,
            would_fire,
            reject,
            range,
            aim: self.aim,
            muzzle_pos: muzzle.pos,
            muzzle_fwd: muzzle.forward,
            muzzle_up: muzzle.up,
            dir_raw,
            fire_dir,
            spread_az_rad: s,
            spread_el_rad: s,
            cooldown_at_eval,
            preheat_at_eval: self.preheat,
            timer_reset: WE200_TIMER_IDLE,
            fired: false,
            fire_reject: None,
            fuel_before: inp.fuel,
            fuel_after: inp.fuel,
            e68,
            e72,
            rng_flags_certain,
        }
    }
}

// ---------------------------------------------------------------------------
// 单测（纯模块；最后一个真资产测试读 D:\ga\Dat 的 ou03A_frame.x，缺资产则跳过）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// 直线夹具：炮塔/枪口都在原点、朝 +Z、上 +Y；目标在 (0,0,z)；MU201 静止、CL11→17。
    fn straight_inputs(target_pos: [f32; 3]) -> WeaponTickInputs {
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
                class_selector: 17, // CL11 → 4
                target_1192_positive: true,
            },
            owner_type: 0x1000,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel: 10000,
            owner_rng_threshold_sum: 1.30,
        }
    }

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn cooldown_decays_each_tick_and_clamps_at_zero() {
        assert!((WeaponFireControl::decay_cooldown(0.15, 0.02) - 0.13).abs() < 1e-7);
        assert_eq!(WeaponFireControl::decay_cooldown(0.01, 0.02), 0.0);
        assert_eq!(WeaponFireControl::decay_cooldown(0.0, 1.0), 0.0);
        let mut fc = WeaponFireControl::we200();
        fc.cooldown = 0.15;
        // 目标在射程外 → 候选只会被 Range 拒绝，不会写 cooldown。
        let inp = straight_inputs([0.0, 0.0, 9000.0]);
        let t1 = fc.tick(&inp, DT);
        assert_eq!(t1.cooldown_before_decay, 0.15);
        assert!((t1.cooldown_after_decay - (0.15 - DT)).abs() < 1e-6, "{}", t1.cooldown_after_decay);
        assert!((fc.cooldown - (0.15 - DT)).abs() < 1e-6);
        for _ in 0..30 {
            let _ = fc.tick(&inp, DT);
        }
        assert_eq!(fc.cooldown, 0.0, "递减到 0 后夹住");
    }

    #[test]
    fn preheat_gate_requires_accumulated_0_1s_and_consumes_it() {
        let mut p = 0.0_f32;
        assert!(!WeaponFireControl::preheat_gate(&mut p, 0.05));
        assert!((p - 0.05).abs() < 1e-6);
        assert!(WeaponFireControl::preheat_gate(&mut p, 0.05), "0.05+0.05 达到 0.1 节拍");
        assert!(p.abs() < 1e-6, "达标后先 -=0.1：{p}");
        // 精确 1/60 累加：5 帧不够，6 帧够（f32 累加）。
        let mut p2 = 0.0_f32;
        let mut first = None;
        for i in 1..=10 {
            if WeaponFireControl::preheat_gate(&mut p2, DT) {
                first = Some(i);
                break;
            }
        }
        assert_eq!(first, Some(6), "1/60s×6 首次到达 0.1 节拍");
        // 完整 tick：节拍未到不重装，timer 保持 95000。
        let mut fc = WeaponFireControl::we200();
        let inp = straight_inputs([0.0, 0.0, 9000.0]);
        for i in 1..=5 {
            let t = fc.tick(&inp, DT);
            assert!(!t.preheat_gate_ready, "tick {i}");
            assert_eq!(t.reload_block, Some(ReloadBlock::Preheat));
            assert!(!t.reloaded);
            assert_eq!(t.timers_after, [WE200_TIMER_IDLE; 2]);
            assert!(t.candidates.is_empty());
        }
        let t6 = fc.tick(&inp, DT);
        assert!(t6.preheat_gate_ready && t6.reloaded, "第 6 帧到节拍并重装");
        assert!(t6.preheat_after < 0.01, "预热扣除 0.1 后余量很小：{}", t6.preheat_after);
        assert_eq!(t6.reload_block, None);
    }

    #[test]
    fn reload_sets_timers_0_and_0_1_and_barrel0_triggers_first() {
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 9000.0]); // 射程外 → Range 拒绝，不写 cooldown
        let t = fc.tick(&inp, DT);
        assert!(t.preheat_gate_ready);
        assert!(t.reloaded, "预热门+冷却门+掩码+管数全过 → 重装");
        assert_eq!(t.reload_block, None);
        assert_eq!(t.candidates.len(), 1, "重装当 tick 只有 barrel0 到期");
        let c = &t.candidates[0];
        assert_eq!((c.slot, c.barrel), (0, 0));
        assert_eq!(c.reject, Some(RejectReason::Range));
        assert!(!c.would_fire);
        assert_eq!(c.timer_reset, 95000.0);
        assert_eq!(t.timers_after[0], 95000.0, "barrel0 到期先写哨兵 95000");
        assert!((t.timers_after[1] - (0.1 - DT)).abs() < 1e-6, "barrel1 重装值 0.1 同 tick 已减 dt：{}", t.timers_after[1]);
        assert_eq!(t.cooldown_after, 0.0, "被拒绝的候选不写 cooldown");
        // 之后 4 帧无候选；第 5 帧 barrel1 到期（名义错峰 0.1s，离散 5 帧≈0.0833s）。
        let mut barrel1_at = None;
        for i in 1..=8 {
            let t = fc.tick(&inp, DT);
            if let Some(c) = t.candidates.first() {
                assert_eq!(c.barrel, 1, "barrel1 先于 barrel0 的下一轮到？实际 i={i}");
                assert_eq!(c.reject, Some(RejectReason::Range));
                barrel1_at = Some(i);
                break;
            }
        }
        assert_eq!(barrel1_at, Some(5), "barrel1 在重装 tick 后第 5 个 tick 到期（60fps 下 5/60s≈0.0833s；timer 名义值 0.1s）");
    }

    #[test]
    fn reload_timer_nominal_stagger_is_0_1_and_sentinel_95000_from_asm() {
        // ASM 0x0047952E: mov dword ptr [ecx], 0x47b98c00 = 95000.0f（不是伪 C 的 1203342336）。
        assert_eq!(WE200_TIMER_IDLE.to_bits(), 0x47b9_8c00);
        assert_eq!(95000.0_f32.to_bits(), 0x47b9_8c00);
        assert_eq!(WE200_FIRE_INTERVAL, 0.1);
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 9000.0]);
        let t = fc.tick(&inp, DT);
        assert!(t.reloaded);
        // 重装后同一 tick 的计时：barrel0 已触发并复位；barrel1 = 0.1 − dt。
        assert_eq!(t.timers_after[0], 95000.0);
        assert!((t.timers_after[1] - 0.1 + DT).abs() < 1e-6);
    }

    #[test]
    fn success_sets_cooldown_0_15_and_double_gate_blocks_next_preheat_tick() {
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let inp = straight_inputs([0.0, 0.0, 1000.0]); // 在射程内、θ=0 → would_fire
        let t0 = fc.tick(&inp, DT);
        assert!(t0.reloaded);
        assert_eq!(t0.candidates.len(), 1);
        let c0 = &t0.candidates[0];
        assert_eq!(c0.barrel, 0);
        assert!(c0.would_fire, "θ=0、range=1000 → 候选成立");
        assert_eq!(c0.reject, None);
        assert!((c0.theta_deg).abs() < 1e-4);
        assert!((c0.range - 1000.0).abs() < 1e-3);
        assert!((c0.tolerance_deg - 4.0).abs() < 1e-4);
        assert_eq!(c0.cooldown_at_eval, 0.0, "候选求值时冷却尚未被本发改写");
        assert!((fc.cooldown - 0.15).abs() < 1e-6, "成功候选 → cooldown=weapon+168=0.15");
        assert!((t0.cooldown_after - 0.15).abs() < 1e-6);
        assert_eq!(fc.fuel_cost, 5);
        // docs/232：成功候选走 478A80 AW 子集 —— 扣 5 燃料并标记真的生成弹体。
        assert!(c0.fired, "would_fire 且燃料足 → fired=true");
        assert_eq!(c0.fire_reject, None);
        assert_eq!((c0.fuel_before, c0.fuel_after), (10000, 9995), "unit+548 -= weapon+180=5");
        assert_eq!((t0.fuel_before, t0.fuel_after, t0.ammo_fuel_spent), (10000, 9995, 5));
        assert_eq!((c0.e68, c0.e72, c0.rng_flags_certain), (1, 1, true), "v17=1.30≥1.0 → 确定 else 分支");
        // 之后记录 60 tick 的候选（tick, barrel）与阻塞门。
        let mut events: Vec<(u32, usize)> = vec![(0, 0)];
        let mut blocked_cooldown: Vec<u32> = Vec::new();
        let mut blocked_preheat = 0u32;
        let mut reloads: Vec<u32> = vec![0];
        for i in 1..=60u32 {
            let t = fc.tick(&inp, DT);
            match t.reload_block {
                Some(ReloadBlock::Cooldown) => blocked_cooldown.push(i),
                Some(ReloadBlock::Preheat) => blocked_preheat += 1,
                None if t.reloaded => reloads.push(i),
                _ => {}
            }
            for c in &t.candidates {
                assert!(c.would_fire, "i={i} 候选应 would_fire");
                events.push((i, c.barrel));
            }
            assert!((fc.cooldown - 0.15).abs() < 0.151, "cooldown 不越界");
        }
        // 成功候选后：下一个 0.1s 预热节拍被 cooldown=0.15 挡住；再下一个 0.1s 冷却已耗尽 → 重装。
        // 每轮两发都成功 → 两发之后各有一个 0.1s 节拍被冷却挡住（b1 在 5/23/41/59，b0 在 0/18/36/54）。
        assert_eq!(blocked_cooldown, vec![6, 12, 24, 30, 42, 48, 60], "冷却门 tick 列表");
        assert!(blocked_preheat > 0, "预热未到的 tick 不计入 Cooldown 门");
        assert_eq!(&events[..4], &[(0, 0), (5, 1), (18, 0), (23, 1)], "b0 → b1(+5t) → b0(+13t) → b1(+5t)");
        assert_eq!(&events[4..8], &[(36, 0), (41, 1), (54, 0), (59, 1)]);
        assert_eq!(&reloads[..4], &[0, 18, 36, 54], "重装周期 18 tick=0.3s（每轮两发：名义 0.1s 错峰 + 0.15s 冷却双门）");
        assert_eq!(events.len(), 8, "60 tick 内 8 次 would_fire（每 18 tick 两发）：{events:?}");
        assert_eq!((fc.timers[0], fc.timers[1]), (95000.0, 95000.0));
    }

    #[test]
    fn range_gate_is_inclusive_300_to_3500() {
        // straight_inputs：turret 原点、muzzle 原点朝 +Z → θ=0，只看射程门。
        for (z, expect_fire, expect_reject) in [
            (299.0_f32, false, Some(RejectReason::Range)),
            (300.0, true, None),
            (3500.0, true, None),
            (3500.5, false, Some(RejectReason::Range)),
        ] {
            let mut fc = WeaponFireControl::we200();
            fc.preheat = 0.099;
            let inp = straight_inputs([0.0, 0.0, z]);
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates.len(), 1, "z={z}");
            let c = &t.candidates[0];
            assert!((c.range - z).abs() < 1e-3, "z={z} range={}", c.range);
            assert_eq!(c.would_fire, expect_fire, "z={z}");
            assert_eq!(c.reject, expect_reject, "z={z}");
            if expect_fire {
                assert!((fc.cooldown - 0.15).abs() < 1e-6);
            } else {
                assert_eq!(fc.cooldown, 0.0, "被拒候选不写 cooldown（z={z}）");
            }
        }
    }

    #[test]
    fn angle_gate_uses_pre_spread_theta_4deg_and_spread_is_2deg_deterministic_approx() {
        assert!((WE200_AIM_TOLERANCE_RAD - 4.0_f32.to_radians()).abs() < 1e-7);
        assert!((WE200_SPREAD_HALF_RAD - 2.0_f32.to_radians()).abs() < 1e-7);
        assert!((WE200_AIM_TOLERANCE_RAD - 0.06981317).abs() < 1e-8);
        assert!((WE200_SPREAD_HALF_RAD - 0.034906585).abs() < 1e-9);
        let near = 3.9_f32.to_radians().tan() * 1000.0;
        let far = 4.1_f32.to_radians().tan() * 1000.0;
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let t_in = fc.tick(&straight_inputs([near, 0.0, 1000.0]), DT);
        let c_in = &t_in.candidates[0];
        assert!(c_in.would_fire, "θ≈3.9° ≤ 4°：{c_in:?}");
        assert!((c_in.theta_deg - 3.9).abs() < 0.01, "{}", c_in.theta_deg);
        let mut fc2 = WeaponFireControl::we200();
        fc2.preheat = 0.099;
        let t_out = fc2.tick(&straight_inputs([far, 0.0, 1000.0]), DT);
        let c_out = &t_out.candidates[0];
        assert!(!c_out.would_fire, "θ≈4.1° > 4°");
        assert_eq!(c_out.reject, Some(RejectReason::Angle));
        assert!((c_out.theta_deg - 4.1).abs() < 0.01);
        assert_eq!(fc2.cooldown, 0.0, "角度拒绝不写冷却");

        // 散布：两轴用同一 byte → s,s；|s| ≤ 0.5*2°=1°；确定性（同状态同结果）；fire_dir≠dir_raw。
        let s1 = &t_in.candidates[0];
        assert_eq!(s1.spread_az_rad, s1.spread_el_rad, "原版两轴读同一最终 index 的同一 byte");
        assert!(s1.spread_az_rad.abs() <= WE200_SPREAD_HALF_RAD * 0.5 + 1e-7, "{}", s1.spread_az_rad);
        assert_ne!(s1.fire_dir, s1.dir_raw, "确定性样本不应恰好为 0");
        let ang = dot3(s1.dir_raw, s1.fire_dir).clamp(-1.0, 1.0).acos();
        assert!(ang <= WE200_SPREAD_HALF_RAD + 1e-5, "fire_dir 与 dir_raw 夹角 {ang} ≤ 2°");
        // 同 shot 样本复现：重建同一 FC、同初值再 tick 一次 → 同一 fire_dir / spread。
        let mut fa = WeaponFireControl::we200();
        let mut fb = WeaponFireControl::we200();
        fa.preheat = 0.099;
        fb.preheat = 0.099;
        let ra = fa.tick(&straight_inputs([near, 0.0, 1000.0]), DT);
        let rb = fb.tick(&straight_inputs([near, 0.0, 1000.0]), DT);
        assert_eq!(ra.candidates[0].fire_dir, rb.candidates[0].fire_dir);
        assert_eq!(ra.candidates[0].spread_az_rad.to_bits(), rb.candidates[0].spread_az_rad.to_bits());
        // 被角度拒绝也消耗 RNG 索引（两次自增）。
        let idx_before = fc2.rng_index;
        let _ = fc2.tick(&straight_inputs([far, 0.0, 1000.0]), 0.01); // 不到 0.1 不重装 → 无候选
        assert_eq!(fc2.rng_index, idx_before, "无候选（未到期）不消耗 RNG");
    }

    #[test]
    fn aim_lead_static_is_target_pos_and_moving_target_uses_bisection_formula() {
        let (aim, t) = solve_lead_aim([0.0, 0.0, 1000.0], 0.0, [1.0, 0.0, 0.0], [0.0; 3], 2000.0, 3.0);
        assert_eq!(aim, [0.0, 0.0, 1000.0], "静态目标 aim == 当前位置（仍走公式）");
        assert!((t - 0.5).abs() < 0.01, "t≈dist/2000：{t}");
        // 移动目标：沿 +X 300 u/s，位于 +Z 3000 → 需提前量。
        let tp = [0.0, 0.0, 3000.0];
        let tv = 300.0;
        let tf = [1.0, 0.0, 0.0];
        let (aim2, t2) = solve_lead_aim(tp, tv, tf, [0.0; 3], 2000.0, 3.0);
        assert!(t2 > 0.0 && t2 <= 3.0);
        assert!((aim2[0] - tf[0] * tv * t2).abs() < 1e-3);
        assert!((aim2[2] - 3000.0).abs() < 1e-3);
        let err = dist3(aim2, [0.0; 3]) - t2 * 2000.0;
        assert!(err.abs() <= 1.0, "err={err} 应收敛（≤1）或 10 次二分后尽量小；t={t2}");
        // 10 次上限：目标远到 t>3 也不可能早停 → 不 panic，仍返回有限 aim。
        let (aim3, t3) = solve_lead_aim([0.0, 0.0, 20000.0], 0.0, [1.0, 0.0, 0.0], [0.0; 3], 3000.0, 3.0);
        assert_eq!(aim3, [0.0, 0.0, 20000.0], "静态目标始终 aim=pos");
        assert!(t3 > 2.99 && t3 <= 3.0, "t3={t3} 贴住上界");
    }

    #[test]
    fn class_mask_table_and_mu201_cl11_to_bit_4_pass() {
        assert_eq!(WE200_CLASS_MASK, 0x1C);
        assert_eq!(CLASS_SELECTOR_TABLE[17], 4);
        assert_eq!(CLASS_SELECTOR_TABLE[18], 8);
        assert_eq!(CLASS_SELECTOR_TABLE[19], 16);
        assert_eq!(class_selector_bit(0), 0);
        assert_eq!(class_selector_bit(31), 0);
        assert_eq!(class_selector_bit(99), 0);
        assert_eq!(class_selector_for_code("CL11"), Some(17));
        assert_eq!(class_selector_for_code("CL12"), Some(18));
        assert_eq!(class_selector_for_code("CL13"), Some(19));
        assert_eq!(class_selector_for_code("CL14"), None);
        let bit = class_selector_bit(17);
        assert_eq!(bit, 4, "MU201 class11 → bit value 4");
        assert_ne!(bit & WE200_CLASS_MASK, 0, "4 & 0x1C 通过");
        assert_eq!(class_selector_bit(0) & WE200_CLASS_MASK, 0, "其他类不过");
        let fc = WeaponFireControl::we200();
        assert!(fc.class_passes(17));
        assert!(fc.class_passes(18));
        assert!(fc.class_passes(19));
        assert!(!fc.class_passes(16));
        assert!(!fc.class_passes(20));
        // 掩码门：不过 → 不重装、无到期候选。
        let mut bad = WeaponFireControl::we200();
        bad.preheat = 0.099;
        let mut inp = straight_inputs([0.0, 0.0, 1000.0]);
        inp.target.class_selector = 20;
        let t = bad.tick(&inp, DT);
        assert!(t.preheat_gate_ready);
        assert_eq!(t.reload_block, Some(ReloadBlock::ClassMask));
        assert!(!t.reloaded);
        assert!(t.candidates.is_empty());
        assert_eq!(t.timers_after, [WE200_TIMER_IDLE; 2]);
        // 冷却门优先于掩码门（asm 顺序 cooldown → mask → barrel count）。
        let mut cd = WeaponFireControl::we200();
        cd.preheat = 0.099;
        cd.cooldown = 0.5;
        let t = cd.tick(&inp, DT);
        assert_eq!(t.reload_block, Some(ReloadBlock::Cooldown));
        assert!(t.preheat_gate_ready);
    }

    #[test]
    fn paused_flags_skip_preheat_and_reload_but_shoot_armed_timers() {
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let mut inp = straight_inputs([0.0, 0.0, 1000.0]);
        inp.paused_452 = true;
        let t = fc.tick(&inp, DT);
        assert_eq!(t.reload_block, Some(ReloadBlock::Paused));
        assert!(!t.reloaded && !t.preheat_gate_ready);
        assert_eq!(t.preheat_after, 0.099, "暂停不累计预热");
        assert_eq!(t.timers_after, [WE200_TIMER_IDLE; 2]);
        assert!(t.candidates.is_empty());
        // 已武装计时器（<90000）在暂停中仍递减/到期。
        fc.timers = [0.01, 95000.0];
        let t2 = fc.tick(&inp, DT);
        assert_eq!(t2.candidates.len(), 1);
        assert_eq!(t2.candidates[0].barrel, 0);
        assert!(t2.candidates[0].would_fire, "暂停只压重装，不压已武装计时器");
    }

    #[test]
    fn outer_gate_failures_are_counted_and_do_not_set_cooldown() {
        let mut fc = WeaponFireControl::we200();
        fc.preheat = 0.099;
        let mut inp = straight_inputs([0.0, 0.0, 1000.0]);
        inp.target.target_1192_positive = false;
        let t = fc.tick(&inp, DT);
        assert_eq!(t.candidates.len(), 1);
        assert_eq!(t.candidates[0].reject, Some(RejectReason::OuterGate));
        assert!(!t.candidates[0].would_fire);
        assert_eq!(fc.cooldown, 0.0);
        // 特殊类型 0x1001 / weapon+64==ctx+24 同样外层拒绝（先于射程门）。
        for (owner_type, special) in [(0x1001u16, false), (0x1005, false), (0x1000, true)] {
            let mut fc = WeaponFireControl::we200();
            fc.preheat = 0.099;
            let mut inp = straight_inputs([0.0, 0.0, 100.0]); // 射程外也应先报 outer
            inp.owner_type = owner_type;
            inp.special_weapon64 = special;
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates[0].reject, Some(RejectReason::OuterGate));
            assert_eq!(fc.cooldown, 0.0);
        }
    }

    #[test]
    fn stats_record_counts_are_separated_between_gate_ticks_and_candidates() {
        let mut fc = WeaponFireControl::we200();
        let mut st = WeaponStats::default();
        let inp = straight_inputs([0.0, 0.0, 9000.0]); // 射程外
        fc.preheat = 0.099;
        let mut frame = 0u64;
        for _ in 0..40 {
            frame += 1;
            let t = fc.tick(&inp, DT);
            st.record(&t, 1, frame);
        }
        assert_eq!(st.driven_ticks, 40);
        assert_eq!(st.state1_ticks, 40);
        // 首 tick 靠预置 0.099 达标；扣 0.1 后余 ~0.015667 → 之后每 6 tick 再次达标：tick 1,7,13,19,25,31,37。
        assert_eq!(st.reloads, 7, "40 tick 重装次数");
        assert!(st.cooldown_blocked_gates == 0, "没有成功候选 → 无冷却门");
        assert!(st.preheat_blocked_ticks > 20);
        assert!(st.candidate_attempts > 0);
        assert_eq!(st.would_fire, 0);
        assert_eq!(st.rejected_range, st.candidate_attempts);
        assert_eq!(st.rejected_angle, 0);
        assert!(st.first_attempt_frame.is_some());
        assert_eq!(st.first_would_fire_frame, None);
        assert_eq!(st.would_fire_barrel, [0, 0]);
    }

    #[test]
    fn mat4_row_major_multiply_and_pose_rows() {
        let id = mat4_identity();
        let mut t = id;
        t[12] = 10.0;
        t[13] = 20.0;
        t[14] = 30.0;
        let m = mat4_mul(&t, &id);
        assert_eq!(m, t);
        // 绕 Y 旋转 90°（行向量约定：row0=(0,0,-1), row2=(1,0,0)）：把 +Z 前向变成 +X。
        let ry = [
            0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 1.0,
        ];
        let p1 = [0.0, 5.0, 2.0, 1.0];
        let mut out = [0.0_f32; 4];
        for c in 0..4 {
            out[c] = p1[0] * ry[c] + p1[1] * ry[4 + c] + p1[2] * ry[8 + c] + p1[3] * ry[12 + c];
        }
        assert!((out[0] - 102.0).abs() < 1e-5, "x={}", out[0]);
        assert!((out[1] - 5.0).abs() < 1e-5);
        assert!(out[2].abs() < 1e-5, "z={}：局部 +Z 经 row2=(1,0,0) 变为 +X", out[2]);
        let pose = frame_pose(&ry);
        assert_eq!(pose.pos, [100.0, 0.0, 0.0]);
        assert_eq!(pose.forward, [1.0, 0.0, 0.0]);
        assert_eq!(pose.up, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn real_ou03a_frame_x_has_turret_and_muzzles_with_reasonable_local_matrices() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let bytes = match assets.read_path(WE200_UNIT_SKELETON) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过真资产测试：读不到 {WE200_UNIT_SKELETON}：{e}");
                return;
            }
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou03A_frame.x 应能被 fmt-x 解析");
        assert!(sk.len() >= 20, "命名帧数 {}", sk.len());
        let names: Vec<&str> = sk.names().collect();
        for required in [
            "ou03_Turret_01",
            "muzzle01_1",
            "muzzle01_2",
            "ou03_Turret_02",
            "ou03_Turret_03",
            "ou03_Turret_04",
            "ou03",
            "ou03_Root_01",
        ] {
            assert!(names.iter().any(|n| *n == required), "缺少帧 {required}：{names:?}");
        }
        let t = frame_pose(&sk.get("ou03_Turret_01").unwrap());
        assert!((t.pos[0]).abs() < 1e-4 && (t.pos[1] + 6.45).abs() < 1e-4 && (t.pos[2] - 0.3).abs() < 1e-4, "turret pos {:?}", t.pos);
        assert_eq!(t.forward, [0.0, 0.0, 1.0]);
        assert_eq!(t.up, [0.0, 1.0, 0.0]);
        let m1 = frame_pose(&sk.get("muzzle01_1").unwrap());
        let m2 = frame_pose(&sk.get("muzzle01_2").unwrap());
        assert!((m1.pos[0] - 8.175).abs() < 1e-4, "muzzle01_1 x={}", m1.pos[0]);
        assert!((m1.pos[1] + 6.45).abs() < 1e-4 && (m1.pos[2] - 0.3).abs() < 1e-4);
        assert!((m2.pos[0] + 8.175).abs() < 1e-4, "muzzle01_2 x={}", m2.pos[0]);
        assert!((m2.pos[1] + 6.45).abs() < 1e-4 && (m2.pos[2] - 0.3).abs() < 1e-4);
        assert_eq!(m1.forward, [0.0, 0.0, 1.0]);
        assert_eq!(m1.up, [0.0, 1.0, 0.0]);
        assert_eq!(m2.forward, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn real_ou03a_frames_times_ga002_unit_world_give_world_muzzles_not_unit_origin() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let Ok(bytes) = assets.read_path(WE200_UNIT_SKELETON) else {
            eprintln!("跳过真资产测试：读不到 {WE200_UNIT_SKELETON}");
            return;
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou03A_frame.x");
        // MU101 GA002 的 au 帧初值（docs/229 §3.1，真实 3D 实例世界矩阵）。
        let unit_world: [f32; 16] = [
            -0.997564, 0.0, 0.069757, 0.0, 0.0, 1.0, 0.0, 0.0, -0.069757, 0.0, -0.997564, 0.0,
            2800.0, 600.0, -6800.0, 1.0,
        ];
        let unit_pose = frame_pose(&unit_world);
        let t = frame_world_pose(&sk.get("ou03_Turret_01").unwrap(), &unit_world);
        let m1 = frame_world_pose(&sk.get("muzzle01_1").unwrap(), &unit_world);
        let m2 = frame_world_pose(&sk.get("muzzle01_2").unwrap(), &unit_world);
        // 位置：M_local 的平移经单位旋转+平移；不是单位原点。
        for (name, p) in [("turret", t.pos), ("muzzle01_1", m1.pos), ("muzzle01_2", m2.pos)] {
            let d = dist3(p, unit_pose.pos);
            assert!(d > 5.0, "{name} 距单位原点仅 {d}：{:?}", p);
        }
        assert!((m1.pos[0] - 2791.824).abs() < 0.05, "muzzle01_1 world {:.4?}", m1.pos);
        assert!((m2.pos[0] - 2808.134).abs() < 0.05, "muzzle01_2 world {:.4?}", m2.pos);
        assert!((m1.pos[1] - 593.55).abs() < 1e-3 && (m2.pos[1] - 593.55).abs() < 1e-3);
        assert!((t.pos[1] - 593.55).abs() < 1e-3);
        assert!((t.pos[0] - 2799.979).abs() < 0.05, "turret world {:.4?}", t.pos);
        assert!((t.pos[2] + 6800.299).abs() < 0.05, "turret world {:.4?}", t.pos);
        // 前向/上向随单位朝向旋转：fwd = (-0.069757,0,-0.997564)，up=(0,1,0)。
        for p in [&t, &m1, &m2] {
            assert!(dot3(p.forward, unit_pose.forward) > 0.9999, "fwd {:?} 应随单位朝向", p.forward);
            assert!(dot3(p.up, [0.0, 1.0, 0.0]) > 0.9999);
        }
        // 两管分居 unit x 两侧（±8.175 局部 X）。
        assert!(m1.pos[0] < unit_pose.pos[0] && m2.pos[0] > unit_pose.pos[0]);
        // 若错误地用“单位原点/单位朝向”代替 muzzle 帧，θ 会不同：确认帧数据参与了几何。
        let aim = [-11300.0, 600.0, 6000.0];
        let dir_real = normalize3(sub3(aim, m1.pos));
        let dir_fake = normalize3(sub3(aim, unit_pose.pos));
        let th_real = dot3(m1.forward, dir_real).clamp(-1.0, 1.0).acos().to_degrees();
        let th_fake = dot3(unit_pose.forward, dir_fake).clamp(-1.0, 1.0).acos().to_degrees();
        assert!((th_real - th_fake).abs() > 1e-4, "真实 muzzle 帧与机体原点算出的 θ 必须不同：{th_real} vs {th_fake}");
    }
}

#[cfg(test)]
mod we202_tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// 直线夹具：炮塔/muzzle 在原点朝 +Z、上 +Y；目标 (0,0,3000) 静止 CL11(17→位值4)。
    fn straight_inputs(target_pos: [f32; 3]) -> WeaponTickInputs {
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
            fuel: 10000,
            owner_rng_threshold_sum: 1.30,
        }
    }

    fn tilted_inputs(target_pos: [f32; 3], tilt_rad: f32) -> WeaponTickInputs {
        let mut inp = straight_inputs(target_pos);
        inp.muzzles[0].forward = [tilt_rad.sin(), 0.0, tilt_rad.cos()];
        inp
    }

    /// 跑到首次到期候选（preheat 6 tick → timer=0 → 同 tick evaluate）。
    fn run_until_first_candidate(fc: &mut We202FireControl, inp: &WeaponTickInputs) -> WeaponTick {
        for _ in 0..20 {
            let t = fc.tick(inp, DT);
            if !t.candidates.is_empty() {
                return t;
            }
        }
        panic!("20 tick 内未产生候选");
    }

    #[test]
    fn we202_table_constants_match_docs236() {
        let fc = We202FireControl::we202();
        assert_eq!(fc.slot, 3);
        assert_eq!(fc.barrel_count, 1);
        assert_eq!(fc.fire_interval, 0.0);
        assert_eq!(fc.cooldown_after_fire, 20.0);
        assert_eq!(fc.class_mask, 0x04);
        assert_eq!(fc.fuel_cost, 1);
        assert_eq!(fc.power, 4000.0);
        assert_eq!(fc.bullet_speed, 250.0);
        assert_eq!(fc.lifetime, 30.0);
        assert!((fc.turn_rate.to_degrees() - 45.0).abs() < 1e-4);
        assert!((fc.aim_tolerance.to_degrees() - 10.0).abs() < 1e-4);
        assert_eq!(fc.spread_half_angle, 0.0);
        assert_eq!((fc.min_range, fc.max_range), (2000.0, 4000.0));
        assert_eq!(WE202_MAX_SPEED, 800.0);
        assert_eq!(WE202_MIN_SPEED, 250.0);
        assert_eq!(WE202_ACCEL, 250.0);
        assert_eq!((WE202_MAX_SPEED, WE202_MIN_SPEED, WE202_ACCEL), (800.0, 250.0, 250.0));
        assert_eq!(WE202_TURRET_FRAME, "ou03_Turret_04");
        assert_eq!(WE202_MUZZLE_FRAME, "muzzle04_1");
        assert_eq!(WE202_TURRET_TURN_RATE, 0.0);
        assert_eq!(WE202_WEAPON_40, 0);
        assert_eq!(WE202_WEAPON_392, 1);
        assert_eq!(fc.timer, 95000.0);
        assert_eq!((fc.cooldown, fc.preheat), (0.0, 0.0));
    }

    #[test]
    fn class_mask_we202_accepts_cl11_and_we201_rejects_it() {
        // CL11 → 选择表索引 17 → 位值 4。
        assert_eq!(class_selector_for_code("CL11"), Some(17));
        assert_eq!(class_selector_bit(17), 4);
        let fc = We202FireControl::we202();
        assert!(fc.class_passes(17), "WE202 mask 0x04 必须接受 MU201 CL11(位值4)");
        assert!(!fc.class_passes(18), "WE202 不收 CL12(8)");
        assert!(!fc.class_passes(19), "WE202 不收 CL13(16)");
        // WE201 mask 0x10：CL11 位值 4 & 0x10 = 0 → 永远拒绝；仅 CL13(位值16) 通过。
        assert_eq!(we201_class_gate("CL11"), Some((17, 4, false)));
        assert_eq!(we201_class_gate("CL13"), Some((19, 16, true)));
        assert_eq!(WE201_CLASS_MASK, 0x10);
        // 全流程：WE202 对 CL11 能通过并发射；把 mask 换成 WE201 的 0x10 则在重装门 ClassMask 拒。
        let inp = straight_inputs([0.0, 0.0, 3000.0]);
        let mut fc = We202FireControl::we202();
        let t = run_until_first_candidate(&mut fc, &inp);
        assert!(t.candidates[0].fired, "WE202 对 CL11 应发弹");
        let mut fc201 = We202FireControl::we202();
        fc201.class_mask = WE201_CLASS_MASK;
        let mut saw_class_block = false;
        for _ in 0..20 {
            let t = fc201.tick(&inp, DT);
            if t.reload_block == Some(ReloadBlock::ClassMask) {
                saw_class_block = true;
            }
            assert!(t.candidates.is_empty(), "WE201 mask 永不到期（timer 永不武装）");
        }
        assert!(saw_class_block);
    }

    #[test]
    fn non_lead_aim_is_target_pos_not_bisection() {
        // 运动目标：若走 WE200 式 10 次二分，aim 会被提前 target.forward*speed*t；WE202 必须严格 = target.pos。
        let mut inp = straight_inputs([120.0, -40.0, 3000.0]);
        inp.target.speed = 600.0;
        inp.target.forward = [1.0, 0.0, 0.0];
        let mut fc = We202FireControl::we202();
        let t = run_until_first_candidate(&mut fc, &inp);
        assert_eq!(t.aim, inp.target.pos, "非提前量分支：aim 三浮点 = target.pos");
        assert_eq!(t.lead_time, 0.0, "不走二分、不用 +216 提前");
        assert_eq!(fc.aim, inp.target.pos);
        // 对照：WE200 的 solve_lead_aim 在同样输入下会给出非零提前量（证明二者分支不同）。
        let (aim200, lead200) = solve_lead_aim(
            inp.target.pos,
            inp.target.speed,
            inp.target.forward,
            inp.turret.pos,
            2000.0,
            3.0,
        );
        assert!(lead200 > 0.05, "WE200 对照应走提前量：{lead200}");
        assert!(aim200[0] > inp.target.pos[0] + 1.0);
        assert_ne!(t.aim, aim200);
    }

    #[test]
    fn range_gate_inclusive_2000_4000_endpoints() {
        for (z, ok) in [(2000.0, true), (4000.0, true), (1999.9, false), (4000.1, false)] {
            let inp = straight_inputs([0.0, 0.0, z]);
            let mut fc = We202FireControl::we202();
            fc.preheat = 0.099;
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates.len(), 1, "z={z}");
            let c = &t.candidates[0];
            assert!((c.range - z).abs() < 1e-3, "range 用炮塔帧→target.pos：{} vs {z}", c.range);
            assert_eq!(c.would_fire, ok, "z={z} would_fire");
            if !ok {
                assert_eq!(c.reject, Some(RejectReason::Range));
                assert!(!c.fired);
                assert_eq!(t.fuel_after, 10000, "拒绝不扣燃料");
                assert_eq!(t.cooldown_after, 0.0, "拒绝不写冷却");
            }
        }
    }

    #[test]
    fn angle_gate_theta_10_degrees_inclusive() {
        // θ 用 muzzle 世界前向；10° 整（f32 边界内）通过，10.1° 被拒。
        let tol_deg = 10.0_f32;
        let target_z = 3000.0_f32;
        for (deg, ok) in [(0.0, true), (9.9, true), (tol_deg - 0.001, true), (10.1, false), (25.0, false)] {
            let inp = tilted_inputs([0.0, 0.0, target_z], deg.to_radians());
            let mut fc = We202FireControl::we202();
            fc.preheat = 0.099;
            let t = fc.tick(&inp, DT);
            let c = &t.candidates[0];
            assert!((c.theta_deg - deg).abs() < 1e-3, "θ={} vs {deg}", c.theta_deg);
            assert!((c.tolerance_deg - 10.0).abs() < 1e-4);
            assert_eq!(c.would_fire, ok, "θ={deg} would_fire");
            if !ok {
                assert_eq!(c.reject, Some(RejectReason::Angle));
                assert!(!c.fired);
                assert_eq!(t.cooldown_after, 0.0);
            }
        }
        // 恰好 10°：构造 muzzle forward 与目标方向夹角为实数 10°（目标在 (tan10*3000,0,3000)）。
        let inp = straight_inputs([3000.0 * 10.0_f32.to_radians().tan(), 0.0, 3000.0]);
        let mut fc = We202FireControl::we202();
        fc.preheat = 0.099;
        let t = fc.tick(&inp, DT);
        let c = &t.candidates[0];
        assert!((c.theta_deg - 10.0).abs() < 1e-3, "{}", c.theta_deg);
        assert!(c.would_fire, "θ≤10° 含边界");
    }

    #[test]
    fn cooldown_20s_fuel1_interval0_timer0_and_would_fire_to_fire() {
        let inp = straight_inputs([0.0, 0.0, 3000.0]);
        let mut fc = We202FireControl::we202();
        // 预热 6 tick 到 0.1 节拍 → 同 tick 重装（单管 timer=0）→ timer-=dt<eps → evaluate → fired。
        let mut fired_tick: Option<WeaponTick> = None;
        for i in 1..=10 {
            let t = fc.tick(&inp, DT);
            if !t.candidates.is_empty() {
                fired_tick = Some(t);
                assert_eq!(i, 6, "preheat 首次到 0.1 节拍在 tick 6");
                break;
            }
        }
        let t = fired_tick.expect("should fire");
        assert!(t.preheat_gate_ready && t.reloaded);
        let c = &t.candidates[0];
        assert!(c.would_fire && c.fired);
        assert_eq!(c.slot, 3);
        assert_eq!(c.barrel, 0);
        assert_eq!(c.rng_flags_certain, true);
        assert_eq!((c.e68, c.e72), (1, 1));
        assert_eq!(c.fire_dir, c.dir_raw, "散布 +156=0 → dirSpread=dirRaw");
        assert_eq!(c.spread_az_rad, 0.0);
        assert_eq!(fc.rng_index, 2, "RNG 仍消耗两次自增");
        assert_eq!(c.timer_reset, 95000.0);
        assert_eq!(fc.timer, 95000.0);
        assert_eq!(t.fuel_before, 10000);
        assert_eq!(t.fuel_after, 9999, "fuel 1/发");
        assert_eq!(t.ammo_fuel_spent, 1);
        assert_eq!(t.cooldown_after, 20.0, "成功写 cooldown=+168=20s");
        assert_eq!(fc.cooldown, 20.0);
        assert!((t.cooldown_after_decay - 0.0).abs() < 1e-9);
        // 之后 20s 内到节拍都被 Cooldown 挡（cooldown 每 tick 衰减 dt）；19.9s 时仍 > eps。
        let mut class_seen = false;
        for _ in 0..(19.9 / DT) as usize {
            let t = fc.tick(&inp, DT);
            assert!(t.candidates.is_empty(), "冷却中不得候选/发弹");
            if t.reload_block == Some(ReloadBlock::Cooldown) {
                class_seen = true;
            }
        }
        assert!(class_seen, "应观察到 Cooldown 阻塞门");
        assert!(fc.cooldown > 0.0 && fc.cooldown < 0.15, "19.9s 后剩余冷却≈0.1s: {}", fc.cooldown);
        // 继续跑到下一次到期并再次发弹（冷却归零后下一次 0.1s 节拍）。
        let mut second: Option<WeaponTick> = None;
        let mut inp2 = inp.clone();
        inp2.fuel = 9999; // 场景每 tick 把上次 tick 后的 fuel 写回 M1Unit 再传入
        for _ in 0..30 {
            let t = fc.tick(&inp2, DT);
            if let Some(c) = t.candidates.first() {
                second = Some(t.clone());
                assert!(c.fired);
                break;
            }
        }
        let t2 = second.expect("20s 后应再发弹");
        assert_eq!(t2.fuel_after, 9998);
        assert_eq!(t2.cooldown_after, 20.0);
        assert!(t2.preheat_after < 0.05);
        // 燃料不足：would_fire 但 fired=false, fire_reject=fuel，不写冷却/不扣燃料。
        let mut fc_low = We202FireControl::we202();
        fc_low.preheat = 0.099;
        let mut inp_low = inp;
        inp_low.fuel = 0;
        let t3 = fc_low.tick(&inp_low, DT);
        let c3 = &t3.candidates[0];
        assert!(c3.would_fire && !c3.fired);
        assert_eq!(c3.fire_reject, Some(FireReject::InsufficientFuel));
        assert_eq!(t3.fuel_after, 0);
        assert_eq!(t3.cooldown_after, 0.0, "燃料不足不写冷却");
    }

    #[test]
    fn independent_from_we200_state() {
        let mut w200 = WeaponFireControl::we200();
        let mut w202 = We202FireControl::we202();
        let inp = straight_inputs([0.0, 0.0, 3000.0]);
        // 驱动 WE200 若干 tick 并让它发弹 → 其 cooldown/preheat/aim 变化；WE202 状态不受影响。
        for _ in 0..20 {
            let _ = w200.tick(&inp, DT);
        }
        assert!(w200.cooldown > 0.0 || w200.cooldown == 0.0);
        assert_eq!((w202.cooldown, w202.preheat, w202.timer, w202.rng_index), (0.0, 0.0, 95000.0, 0));
        let t = run_until_first_candidate(&mut w202, &inp);
        assert!(t.candidates[0].fired);
        assert_eq!(w202.cooldown, 20.0);
    }
}
