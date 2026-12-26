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
//! * `479B50`：外层门（docs/277 §1.1；活目标恒过，死目标仅 0x1001/0x1005/special 过）→ 射程门 `300<=dist(turretPos,targetPos)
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
//! * `479B50` 外层门（docs/277 §1.1，asm `0x479B7E..0x479BAF`）：`target+1192<=0`（活着）**或**
//!   `owner_type∈{0x1001,0x1005}` **或** `weapon+64==ctx+24` 才进开火体；否则 `ret`。
//!   Rust 的 `target_1192_positive` 实传 `units[target].alive`（true = 活着 = 原版 `1192<=0`）。
//!   → 活着谁都能打；死了才只有 0x1001/0x1005 或 special_weapon64 进得去。未通过时计入 `rejected_outer`。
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

// ---------------------------------------------------------------------------
// docs/245 §5.1 A：武器参数化（`WeaponProfile`）与 MU201 槽0 真实武器 WE670
// ---------------------------------------------------------------------------
//
// 真值来源：`Wepon1.idx` 段 `WE670`（38 条记录）、`Unit_EF1.idx` UN2107 `#300..`（槽0）、
// 真骨架 `ou36A_frame.x`（docs/245 §1.3/§2.5/§4.3）。`WE200_*` 常量组**一个都不改**：
// 它们仍然描述 WE200，而 `WeaponProfile` 是同一批字段的“可换装”版本。
//
// WE670 与 WE200 的实质差异（docs/245 §2.5）：
//   `+64` 类型字 0x200→**0x670**；管数 2→**3**；`+52` 错峰 0.1→**0**（三管同帧齐发）；
//   `+152` 容差 4°→**3°**；`+156` 散布 2°→**3°**；射程 [300,3500]→**[1000,4000]**；
//   `+168` 冷却 0.15→**2.0s**；`+172` 威力 300→**500**；`+184` 弹速 2000→**1500**；
//   `+216` 提前上界 3→**8s**；`+148` mask 0x1C→**0x0F**；
//   提前量分支**相同**（`+188=0` 且 `+184=1500≥1e-4` → 同一段 10 次二分）。

/// 一把普通武器的真实表参数（`weapon+64/+56/+52/+168/+172/+180/+184/+216/+152/+156/+160/+164/+148/+188`）。
///
/// **不是** 1:1 的武器对象：只包含火控/弹道/伤害子集用到的字段（docs/230/232/245 已取证的那部分）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WeaponProfile {
    /// `weapon+64` 类型字（WE200=0x0200、WE670=0x0670；只用于事件 `E+0` 与日志）。
    pub code: u16,
    /// `weapon+56` 管数。
    pub barrel_count: usize,
    /// `weapon+52` 逐管错峰秒（0 = 同帧齐发）。
    pub stagger: f32,
    /// `weapon+168` 成功发弹后的冷却秒。
    pub cooldown: f32,
    /// `weapon+172` 威力（4751E0 的 `W+172`）。
    pub power: f32,
    /// `weapon+180` 每发燃料。
    pub fuel_cost: i64,
    /// `weapon+184` 弹速（世界单位/秒）。
    pub bullet_speed: f32,
    /// `weapon+216` 提前量二分上界（秒）。
    pub lead_max: f32,
    /// `weapon+152` 瞄准容差（rad）。
    pub tolerance_rad: f32,
    /// `weapon+156` 散布半角（rad）。
    pub spread_rad: f32,
    /// `weapon+160` 最大射程。
    pub max_range: f32,
    /// `weapon+164` 最小射程。
    pub min_range: f32,
    /// `weapon+148` 兵种掩码。
    pub class_mask: u32,
    /// `weapon+188` 最大转向角速率（决定 479090 的瞄准分支：`>=1e-4` 走非提前量分支）。
    /// **注意与 `+24` 不是同一字段**，见 [`Self::turret_yaw_rate`]。
    pub turn_rate: f32,
    /// `weapon+24`（= `#301 × 0.017453292`）479560 的**两轴共同角速率上限**（rad/s）。
    /// ASM 0x004798F6 与 0x00479990 两处都是 `dt × [ebx+0x18]`（即 `+24`），故水平/垂直同速率。
    /// `|+24| <= 1e-4` → 479560 立刻 return（不转炮塔；MU101 四槽即此情形）。
    pub turret_rate: f32,
    /// `weapon+28`（= `#302 × 0.017453292`）**水平轴限位**（rad，绝对值比较；ASM
    /// 0x004799AF..0x004799BE：`|+16 + Δyaw| > |+28|` → 本帧不提交水平轴）。
    pub turret_yaw_limit: f32,
    /// `weapon+32`（= `#304 × 0.017453292`）**垂直轴上限**（rad；0x00479A59 `fcom [ebx+0x20]`）。
    pub turret_pitch_hi: f32,
    /// `weapon+36`（= `#303 × 0.017453292` 取负）**垂直轴下限**（rad；0x00479A67 `fcom [ebx+0x24]`）。
    /// 窗口 = `[+36, +32]`。
    pub turret_pitch_lo: f32,
    /// `weapon+188>1e-4` 的等价物（导弹类武器为 true → 走非提前量分支）。
    pub missile_like: bool,
    /// `#50` 枪口 CEffect 符号（WE670 的 `+260`；WE200 同字段的真值见 docs/231）。
    pub muzzle_ceffect: &'static str,
    /// `#8` 开火 SE 符号（WE670 的 `+68`）。
    pub fire_se: &'static str,
    /// `#52` 命中 CEffect 符号（WE670 的 `+264`，事件 `E+148` 的来源）。
    pub hit_ceffect: &'static str,
    /// `#9` 命中 SE 符号（WE670 的 `+72`，事件 `E+152` 的来源）。
    pub hit_se: &'static str,
}

/// MU201 槽0 真实武器 `WE670`（`电磁轨道炮`）：3 管 / 无错峰 / 冷却 2.0s / 威力 500 /
/// 燃料 5/发 / 弹速 1500 / 提前量上界 8s / 容差 3° / 散布 3° / 射程 [1000,4000] /
/// mask 0x0F（CL11|CL12|CL02|CL01）/ `+188=0` → 普通弹道（非导弹）。
pub(crate) const WE670: WeaponProfile = WeaponProfile {
    code: 0x0670,
    barrel_count: 3,
    stagger: 0.0,
    cooldown: 2.0,
    power: 500.0,
    fuel_cost: 5,
    bullet_speed: 1500.0,
    lead_max: 8.0,
    tolerance_rad: 0.052_359_88,
    spread_rad: 0.052_359_88,
    max_range: 4000.0,
    min_range: 1000.0,
    class_mask: 0x0F,
    turn_rate: 0.0,
    // UN2107 槽0 `#301..#304 = 45,165,60,10`（度）× 0.017453292（docs/245 §1.2；「#301→+24」沿用
    // docs/236 对 MU101 已验证的同一映射，仍是 docs/245 §7.1 的未闭合项）。按 ASM 实测语义：
    // `+24=45°`（**两轴共同**角速率）、`+28=165°`（水平限位）、`+32=60°`/`+36=−10°`（垂直窗口）。
    turret_rate: 0.785_398_16,
    turret_yaw_limit: 2.879_793_3,
    turret_pitch_hi: 1.047_197_6,
    turret_pitch_lo: -0.174_532_93,
    missile_like: false,
    muzzle_ceffect: WE670_MUZZLE_CEFFECT,
    fire_se: WE670_FIRE_SE_SYMBOL,
    hit_ceffect: WE670_HIT_CEFFECT,
    hit_se: WE670_HIT_SE_SYMBOL,
};
/// MU201（UN2107）真实骨架文件（`ou36A.mox [Mesh] #Frame`）。
pub(crate) const WE670_UNIT_SKELETON: &str = "ou36A_frame.x";
/// 槽0 炮塔帧名（真实骨架 `ou36A_frame.x`）。
pub(crate) const WE670_TURRET_FRAME: &str = "ou36_Turret_01";
/// 槽0 三根炮管的 muzzle 帧名（按管号 0/1/2；UN2107 `#310+0..` 表值）。
pub(crate) const WE670_MUZZLE_FRAMES: [&str; 3] = ["muzzle01_1", "muzzle01_2", "muzzle01_3"];
/// WE670 `#8` 开火 SE 符号名（`SLGSE_fire02_` → SE#36 → `seb_0502.wav`）。
pub(crate) const WE670_FIRE_SE_SYMBOL: &str = "SLGSE_fire02_";
/// WE670 `#9` 命中 SE 符号名（`SLGSE_hit05_` → SE#60 → `seb_0605.wav`；与 WE200 同一 SE 编号）。
pub(crate) const WE670_HIT_SE_SYMBOL: &str = "SLGSE_hit05_";
/// WE670 `#50` 枪口 CEffect 符号名（`EFSm2Nm` #101 → `EffectsA` #101 → `oe101A.tbl` 6 段 0.466s）。
pub(crate) const WE670_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_LargeBeam000";
/// WE670 `#52` 命中 CEffect 符号名（`EFSm2Nm` #70 → `EffectsA` #70 → `oe070A.tbl` 3 段 1.31s）。
pub(crate) const WE670_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_LargeShell000";
/// MU101（UN1002）`#40` 击毁主 FX 符号（`EFSm2Nm` #338 → `oe338A.tbl` 1 段 1.0s）。
pub(crate) const MU101_DESTROY_CEFFECT: &str = "SLG_EFFECT_DESTROY_MinimumExplosion008";

// ---------------------------------------------------------------------------
// docs/271 §1.1/§1.2/§1.3/§1.4/§4.3/§7.1：AW 真实武器 **WE100**（独立垂直切片）
// ---------------------------------------------------------------------------
//
// 真值来源：`Wepon1.idx` WE100、`Unit_AW1.idx` UN1001 槽0、`ou02A_frame.x`（docs/271 只读
// 侦察）。本 profile **只供独立火控/实弹单测**；没有接默认局、没有改 `M1_REAL_AW_WEAPONS`。
//
// **未证项**：docs/271 §1.1 的 `weapon+64` 类型字 0x0100 只是由 `WE###→0x0###` 命名规律推出，
// 没有运行时打印确认（§7.2 明确要求不要把推断当已证事实）。这里为填事件 `E+0` 暂用该推断值，
// 单测**不把 0x0100 当表值断言**；接默认局前必须先从真实武器对象打印确认。

/// UN1001（MU100）槽0（`Unit_AW1.idx` #190=6，槽0 = WE100）。
pub(crate) const WE100_SLOT: usize = 0;
/// `weapon+64` 暂用推断值 0x0100（**未运行时确认**；见上方说明）。
pub(crate) const WE100_TYPE_CODE: u16 = 0x0100;
/// `weapon+56` 管数 = 2（UN1001 槽0 #309=2）。
pub(crate) const WE100_BARREL_COUNT: usize = 2;
/// `weapon+52` 逐管错峰秒 = UN1001 槽0 `#306=100 × 0.001` = 0.10s。
pub(crate) const WE100_STAGGER: f32 = 0.10;
/// `weapon+168` 成功发弹后的冷却秒 = `Wepon1.idx` WE100 `#13=0.20`。
pub(crate) const WE100_COOLDOWN: f32 = 0.20;
/// `weapon+172` 威力 = WE100 `#14=150`。
pub(crate) const WE100_POWER: f32 = 150.0;
/// `weapon+180` 每发燃料 = WE100 `#16=1`。
pub(crate) const WE100_FUEL_COST: i64 = 1;
/// `weapon+184` 弹速 = WE100 `#17=2500`。
pub(crate) const WE100_BULLET_SPEED: f32 = 2500.0;
/// `weapon+216` 提前量上界/寿命 = WE100 `#19=3` 秒。
pub(crate) const WE100_LEAD_MAX: f32 = 3.0;
/// `weapon+152` 瞄准容差 = WE100 `#10=4°`。
pub(crate) const WE100_AIM_TOLERANCE_RAD: f32 = 0.069_813_17;
/// `weapon+156` 散布半角 = WE100 `#30=1°`。
pub(crate) const WE100_SPREAD_HALF_RAD: f32 = 0.017_453_292;
/// `weapon+160` 最大射程 = WE100 `#11=2000`。
pub(crate) const WE100_MAX_RANGE: f32 = 2000.0;
/// `weapon+164` 最小射程 = WE100 `#12=500`。
pub(crate) const WE100_MIN_RANGE: f32 = 500.0;
/// `weapon+148` 兵种掩码 = WE100 `#100..#102 = CL11/CL12/CL13` → 4|8|16 = 0x1C。
pub(crate) const WE100_CLASS_MASK: u32 = 0x1C;
/// UN1001 槽0 `#301..#304 = 0,0,0,0` → `weapon+24=0`（479560 立即返回，不转炮塔）。
pub(crate) const WE100_TURRET_RATE: f32 = 0.0;
/// MU100（UN1001）真实骨架（`ou02A.mox [Mesh] #Frame` = `ou02A_frame.x`）。
pub(crate) const WE100_UNIT_SKELETON: &str = "ou02A_frame.x";
/// UN1001 槽0 炮塔帧名（真实骨架 `ou02A_frame.x`）。
pub(crate) const WE100_TURRET_FRAME: &str = "ou02_Turret_01";
/// UN1001 槽0 两根炮管的 muzzle 帧名（按管号 0/1）。
pub(crate) const WE100_MUZZLE_FRAMES: [&str; 2] = ["muzzle01_1", "muzzle01_2"];
/// WE100 `#50` 枪口 CEffect 符号（docs/271 §1.4；与 WE200 逐字相同）。
pub(crate) const WE100_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_SmallShell000";
/// WE100 `#52` 命中 CEffect 符号（docs/271 §1.4；与 WE200 逐字相同）。
pub(crate) const WE100_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_SmallShell000";
/// WE100 `#8` 开火 SE 符号（docs/271 §1.4；`EF WE673` 同串见 docs/245 §1.4）。
pub(crate) const WE100_FIRE_SE_SYMBOL: &str = "SLGSE_fire03_";
/// WE100 `#9` 命中 SE 符号（docs/271 §1.4；`EF WE673` 同串见 docs/245 §1.4）。
pub(crate) const WE100_HIT_SE_SYMBOL: &str = "SLGSE_hit06_";

/// UN1001（MU100）槽0 真实武器 **WE100 火神炮**：2 管 / 错峰 0.10s / 冷却 0.20s / 威力 150 /
/// 燃料 1/发 / 弹速 2500 / 提前量上界 3s / 容差 4° / 散布 1° / 射程 [500,2000] / mask 0x1C /
/// `+188=0` 普通高速弹（不是 0x1002 光束、不是导弹）。
///
/// 仅用于独立垂直切片：`ProfileFireControl` + `WeaponShots` 的纯模块路径，不接默认局。
pub(crate) const WE100: WeaponProfile = WeaponProfile {
    code: WE100_TYPE_CODE,
    barrel_count: WE100_BARREL_COUNT,
    stagger: WE100_STAGGER,
    cooldown: WE100_COOLDOWN,
    power: WE100_POWER,
    fuel_cost: WE100_FUEL_COST,
    bullet_speed: WE100_BULLET_SPEED,
    lead_max: WE100_LEAD_MAX,
    tolerance_rad: WE100_AIM_TOLERANCE_RAD,
    spread_rad: WE100_SPREAD_HALF_RAD,
    max_range: WE100_MAX_RANGE,
    min_range: WE100_MIN_RANGE,
    class_mask: WE100_CLASS_MASK,
    turn_rate: 0.0,
    turret_rate: WE100_TURRET_RATE,
    turret_yaw_limit: 0.0,
    turret_pitch_hi: 0.0,
    turret_pitch_lo: 0.0,
    missile_like: false,
    muzzle_ceffect: WE100_MUZZLE_CEFFECT,
    fire_se: WE100_FIRE_SE_SYMBOL,
    hit_ceffect: WE100_HIT_CEFFECT,
    hit_se: WE100_HIT_SE_SYMBOL,
};

// ---------------------------------------------------------------------------
// docs/271 §1.1/§1.2/§1.3/§1.4/§3.1/§3.3：AW 真实武器 **WE810**（独立垂直切片）
// ---------------------------------------------------------------------------
//
// 真值来源：`Wepon1.idx` WE810、`Unit_AW1.idx` UN1530 槽0、`ou17A_frame.x`（docs/271 只读
// 侦察）。本 profile **只供独立火控/实弹单测**；没有接默认局、没有改 `M1_REAL_AW_WEAPONS`。
//
// **未证项**：docs/271 §1.1 的 `weapon+64` 类型字 0x0810 只是由 `WE###→0x0###` 命名规律推出，
// 没有运行时打印确认（§7.2 明确要求不要把推断当已证事实）。这里为填事件 `E+0` 暂用该推断值，
// 单测**不把 0x0810 当表值断言**；接默认局前必须先从真实武器对象打印确认。
//
// **RNG 非确定（与 WE100 的关键差别）**：PI1000 的 `v17 = A+968 + A+960 + A+564 = 0 + 0.20 + 0
// = 0.20 < 1.0`（docs/271 §3.3），`E+68/E+72` 由 `478A80` 的随机阈值决定，**不是常量 1**。
// 本切片沿用 `ProfileFireControl` 的既定政策（docs/245 §3.4）：`rng_flags_certain=false` 时仍按
// `E+68=E+72=1` 发弹，并在候选上置 `rng_substituted=true`。因此 **1/1 分支的 375/发是“确定性
// 替代”分支的标称值，不是原版必然**；若原版最终 `E+68=0`，同一公式 ×0.1 → 37/发。
//
// WE810 是 `GS1F` 普通高速弹（`+188=0`、`+184=1500`、3 管、冷却 2s、威力 500、射程
// [1000,4000]；WE670 是 `GS1E`，同走普通弹链但类型串不同），但：`+148` 掩码是 0x1C（不是
// WE670 的 0x0F）、`+64` 类型字推断为 0x0810（不是 0x0670）、`v17=0.20` 非确定（WE670/PI2001
// 是 0.05）。**它不是 0x1002 光束**：枪口 CEffect 名带 `LargeBeam` 只是视觉资产名
// （docs/271 §1.4/§5）。

/// UN1530（MU103）槽0（`Unit_AW1.idx` #190=6，槽0 = WE810）。
pub(crate) const WE810_SLOT: usize = 0;
/// `weapon+64` 暂用推断值 0x0810（**未运行时确认**；见上方说明）。
pub(crate) const WE810_TYPE_CODE: u16 = 0x0810;
/// `weapon+56` 管数 = 3（UN1530 槽0 `muzzle01_1/2/3`）。
pub(crate) const WE810_BARREL_COUNT: usize = 3;
/// `weapon+52` 逐管错峰秒 = UN1530 槽0 `#306=0` → 三管同帧齐射。
pub(crate) const WE810_STAGGER: f32 = 0.0;
/// `weapon+168` 成功发弹后的冷却秒 = `Wepon1.idx` WE810 `#13=2`。
pub(crate) const WE810_COOLDOWN: f32 = 2.0;
/// `weapon+172` 威力 = WE810 `#14=500`。
pub(crate) const WE810_POWER: f32 = 500.0;
/// `weapon+180` 每发燃料 = WE810 `#16=5`。
pub(crate) const WE810_FUEL_COST: i64 = 5;
/// `weapon+184` 弹速 = WE810 `#17=1500`。
pub(crate) const WE810_BULLET_SPEED: f32 = 1500.0;
/// `weapon+216` 提前量上界/寿命 = WE810 `#19=8` 秒。
pub(crate) const WE810_LEAD_MAX: f32 = 8.0;
/// `weapon+152` 瞄准容差 = WE810 `#10=3°`。
pub(crate) const WE810_AIM_TOLERANCE_RAD: f32 = 0.052_359_88;
/// `weapon+156` 散布半角 = WE810 `#30=3°`。
pub(crate) const WE810_SPREAD_HALF_RAD: f32 = 0.052_359_88;
/// `weapon+160` 最大射程 = WE810 `#11=4000`。
pub(crate) const WE810_MAX_RANGE: f32 = 4000.0;
/// `weapon+164` 最小射程 = WE810 `#12=1000`。
pub(crate) const WE810_MIN_RANGE: f32 = 1000.0;
/// `weapon+148` 兵种掩码 = WE810 `#100..#102 = CL11/CL12/CL13` → 4|8|16 = 0x1C。
pub(crate) const WE810_CLASS_MASK: u32 = 0x1C;
/// UN1530 槽0 `#301=45` → `weapon+24 = 45° × 0.017453292 = 0.78539816 rad/s`（479560 两轴共同速率）。
pub(crate) const WE810_TURRET_RATE: f32 = 0.785_398_16;
/// UN1530 槽0 `#302=165` → `weapon+28 = 165°`（479560 水平轴绝对限位）。
pub(crate) const WE810_TURRET_YAW_LIMIT: f32 = 2.879_793_3;
/// UN1530 槽0 `#304=60` → `weapon+32 = 60°`（479560 垂直轴上限）。
pub(crate) const WE810_TURRET_PITCH_HI: f32 = 1.047_197_6;
/// UN1530 槽0 `#303=10` → `weapon+36 = −10°`（479560 垂直轴下限）。
pub(crate) const WE810_TURRET_PITCH_LO: f32 = -0.174_532_93;
/// MU103（UN1530）真实骨架（`ou17A.mox [Mesh] #Frame` = `ou17A_frame.x`，docs/271 §1.3）。
pub(crate) const WE810_UNIT_SKELETON: &str = "ou17A_frame.x";
/// UN1530 槽0 炮塔帧名（docs/271 §1.2 表值；§1.3 在 `ou17A_frame.x` 字节里 `ASCII_FOUND`）。
pub(crate) const WE810_TURRET_FRAME: &str = "ou17_Turret_01";
/// UN1530 槽0 三根炮管的 muzzle 帧名（docs/271 §1.2 表值 `muzzle01_1/2/3`；§1.3 `ASCII_FOUND`）。
pub(crate) const WE810_MUZZLE_FRAMES: [&str; 3] = ["muzzle01_1", "muzzle01_2", "muzzle01_3"];
/// WE810 `#50` 枪口 CEffect 符号（docs/271 §1.4；与 WE670 的 `#50` 逐字相同，见 docs/245 §4.1）。
pub(crate) const WE810_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_LargeBeam000";
/// WE810 `#52` 命中 CEffect 符号（docs/271 §1.4；与 WE670 的 `#52` 逐字相同，见 docs/245 §4.1）。
pub(crate) const WE810_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_LargeShell000";
/// WE810 `#8` 开火 SE 符号（docs/271 §1.4；与 WE670 的 `#8` 逐字相同，见 docs/245 §4.2）。
pub(crate) const WE810_FIRE_SE_SYMBOL: &str = "SLGSE_fire02_";
/// WE810 `#9` 命中 SE 符号（docs/271 §1.4；与 WE670/WE200 的命中 SE 同名，见 docs/245 §4.2）。
pub(crate) const WE810_HIT_SE_SYMBOL: &str = "SLGSE_hit05_";

/// UN1530（MU103）槽0 真实武器 **WE810 电磁轨道炮**：3 管 / 无错峰（同帧齐射）/ 冷却 2.0s /
/// 威力 500 / 燃料 5/发 / 弹速 1500 / 提前量上界 8s / 容差 3° / 散布 3° / 射程 [1000,4000] /
/// mask 0x1C（CL11|CL12|CL13）/ `+188=0` 普通高速弹（**不是 0x1002 光束、不是导弹**）/
/// 炮塔 `+24=45°/s`、水平限位 165°、垂直窗口 [−10°, +60°]（479560 会真的转）。
///
/// 仅用于独立垂直切片：`ProfileFireControl` + `WeaponShots` 的纯模块路径，不接默认局。
pub(crate) const WE810: WeaponProfile = WeaponProfile {
    code: WE810_TYPE_CODE,
    barrel_count: WE810_BARREL_COUNT,
    stagger: WE810_STAGGER,
    cooldown: WE810_COOLDOWN,
    power: WE810_POWER,
    fuel_cost: WE810_FUEL_COST,
    bullet_speed: WE810_BULLET_SPEED,
    lead_max: WE810_LEAD_MAX,
    tolerance_rad: WE810_AIM_TOLERANCE_RAD,
    spread_rad: WE810_SPREAD_HALF_RAD,
    max_range: WE810_MAX_RANGE,
    min_range: WE810_MIN_RANGE,
    class_mask: WE810_CLASS_MASK,
    turn_rate: 0.0,
    turret_rate: WE810_TURRET_RATE,
    turret_yaw_limit: WE810_TURRET_YAW_LIMIT,
    turret_pitch_hi: WE810_TURRET_PITCH_HI,
    turret_pitch_lo: WE810_TURRET_PITCH_LO,
    missile_like: false,
    muzzle_ceffect: WE810_MUZZLE_CEFFECT,
    fire_se: WE810_FIRE_SE_SYMBOL,
    hit_ceffect: WE810_HIT_CEFFECT,
    hit_se: WE810_HIT_SE_SYMBOL,
};

// ---------------------------------------------------------------------------
// docs/271 §1.1/§1.2/§1.3/§1.4/§2.2/§3.1–§3.4：AW 真实武器 **WE400**（独立垂直切片）
// ---------------------------------------------------------------------------
//
// 真值来源：`Wepon1.idx` WE400、`Unit_AW1.idx` UN1004 槽0、`ou05A_frame.x`（docs/271 只读
// 侦察；Round120 又用 `_tmp/round120_we400_probe.py` 只读复核了表值）。本 profile **只供独立
// 火控/即时命中单测**；没有接默认局、没有改 `M1_REAL_AW_WEAPONS`。
//
// **未证项**：`weapon+64` 类型字 0x0400 只是由 `WE###→0x0###` 命名规律推出，没有运行时打印
// 确认（docs/271 §1.1/§7.2）。这里为填事件 `E+0` 暂用该推断值，单测**不把它当真值断言**。
//
// **WE400 不是 0x1002 光束**：它是普通武器链的零弹速 CShot（`+184=0`、`+188=0`）。
// `4748C0` P L80248–80249 / L80350–80356：`CShot+448=0`、`CShot+452=0`，并把 `E+128`
// （`max_range × dirSpread`）复制到 `CShot+488..496`；`4751E0` P L81236–81248 的零速支用
// `sub_431650(CShot+500, CShot+500+CShot+488, target+88, target+88[+48]×0.5)` 做**有限线段-
// 球**判交，命中后仅首次（`CShot+528==0`）按 `4751E0` 结算。没有 0x1002 的 SP/持续窗口。
//
// **伤害 2000 vs 2400**：`power` 只是公式的 `W+172=2000`。PI1004 零成长
// `v17=A+968+A+960+A+564=0+0.10+1.0=1.10≥1.0` → `E+68=E+72=1` 确定；对 MU201
// `(2.0×2000×0.40)×(0.50+1.0)×1.0 = 2400`。测试走同一 `raw_4751e0_with`，不写死常量当公式。

/// UN1004（MU102）槽0（`Unit_AW1.idx` #190=6，槽0 = WE400）。
pub(crate) const WE400_SLOT: usize = 0;
/// `weapon+64` 暂用推断值 0x0400（**未运行时确认**；见上方说明）。
pub(crate) const WE400_TYPE_CODE: u16 = 0x0400;
/// `weapon+56` 管数 = 1（UN1004 槽0 #309=1）。
pub(crate) const WE400_BARREL_COUNT: usize = 1;
/// `weapon+52` 逐管错峰秒 = UN1004 槽0 `#306=0`。
pub(crate) const WE400_STAGGER: f32 = 0.0;
/// `weapon+168` 成功发弹后的冷却秒 = `Wepon1.idx` WE400 `#13=3`。
pub(crate) const WE400_COOLDOWN: f32 = 3.0;
/// `weapon+172` 威力 = WE400 `#14=2000`（公式输入；PI1004 对 MU201 标称 2400）。
pub(crate) const WE400_POWER: f32 = 2000.0;
/// `weapon+180` 每发燃料 = WE400 `#16=50`。
pub(crate) const WE400_FUEL_COST: i64 = 50;
/// `weapon+184` 弹速 = WE400 `#17=0`（零弹速 → 4751E0 即时线段命中支）。
pub(crate) const WE400_BULLET_SPEED: f32 = 0.0;
/// `weapon+216` 提前量上界/寿命 = WE400 `#19=1.0` 秒。
pub(crate) const WE400_LEAD_MAX: f32 = 1.0;
/// `weapon+152` 瞄准容差 = WE400 `#10=2°`。
pub(crate) const WE400_AIM_TOLERANCE_RAD: f32 = 0.034_906_585;
/// `weapon+156` 散布半角 = WE400 `#30=1°`。
pub(crate) const WE400_SPREAD_HALF_RAD: f32 = 0.017_453_292;
/// `weapon+160` 最大射程 = WE400 `#11=5000`。
pub(crate) const WE400_MAX_RANGE: f32 = 5000.0;
/// `weapon+164` 最小射程 = WE400 `#12=3500`。
pub(crate) const WE400_MIN_RANGE: f32 = 3500.0;
/// `weapon+148` 兵种掩码 = WE400 `#100/#101 = CL11/CL12` → 4|8 = 0x0C。
pub(crate) const WE400_CLASS_MASK: u32 = 0x0C;
/// UN1004 槽0 `#301..#304 = 0,0,0,0` → `weapon+24=0`（479560 立即返回，不转炮塔）。
pub(crate) const WE400_TURRET_RATE: f32 = 0.0;
/// MU102（UN1004）真实骨架（`ou05A.mox [Mesh] #Frame` = `ou05A_frame.x`）。
pub(crate) const WE400_UNIT_SKELETON: &str = "ou05A_frame.x";
/// UN1004 槽0 炮塔帧名（docs/271 §1.2/§1.3）。
pub(crate) const WE400_TURRET_FRAME: &str = "ou05_Turret_01";
/// UN1004 槽0 单管 muzzle 帧名（`muzzle01_1`）。
pub(crate) const WE400_MUZZLE_FRAMES: [&str; 1] = ["muzzle01_1"];
/// WE400 `#50` 枪口 CEffect 符号（docs/271 §1.4；本轮只读复核）。
pub(crate) const WE400_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_SmallLaser000";
/// WE400 `#52` 命中 CEffect 符号（docs/271 §1.4；本轮只读复核）。
pub(crate) const WE400_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_SmallBeam000";
/// WE400 `#8` 开火 SE 符号（docs/271 §1.4；本轮只读复核）。
pub(crate) const WE400_FIRE_SE_SYMBOL: &str = "SLGSE_fire19_";
/// WE400 `#9` 命中 SE 符号（docs/271 §1.4；本轮只读复核）。
pub(crate) const WE400_HIT_SE_SYMBOL: &str = "SLGSE_hit01_";

/// UN1004（MU102）槽0 真实武器 **WE400 大口径光束炮**：单管 / 无错峰 / 冷却 3.0s / 威力 2000 /
/// 燃料 50/发 / 弹速 0（零速即时线段命中）/ 提前量上界 1.0s / 容差 2° / 散布 1° /
/// 射程 [3500,5000] / mask 0x0C / 炮塔不转（`+24=0`）/ `+188=0`。
///
/// 仅用于独立垂直切片：`ProfileFireControl` + `WeaponShots` 的零速支，不接默认局。
pub(crate) const WE400: WeaponProfile = WeaponProfile {
    code: WE400_TYPE_CODE,
    barrel_count: WE400_BARREL_COUNT,
    stagger: WE400_STAGGER,
    cooldown: WE400_COOLDOWN,
    power: WE400_POWER,
    fuel_cost: WE400_FUEL_COST,
    bullet_speed: WE400_BULLET_SPEED,
    lead_max: WE400_LEAD_MAX,
    tolerance_rad: WE400_AIM_TOLERANCE_RAD,
    spread_rad: WE400_SPREAD_HALF_RAD,
    max_range: WE400_MAX_RANGE,
    min_range: WE400_MIN_RANGE,
    class_mask: WE400_CLASS_MASK,
    turn_rate: 0.0,
    turret_rate: WE400_TURRET_RATE,
    turret_yaw_limit: 0.0,
    turret_pitch_hi: 0.0,
    turret_pitch_lo: 0.0,
    missile_like: false,
    muzzle_ceffect: WE400_MUZZLE_CEFFECT,
    fire_se: WE400_FIRE_SE_SYMBOL,
    hit_ceffect: WE400_HIT_CEFFECT,
    hit_se: WE400_HIT_SE_SYMBOL,
};

// ---------------------------------------------------------------------------
// docs/271 §1.1/§1.2/§1.3/§1.4/§2.2/§3.1–§3.3 / docs/275：WE821「反舰导弹」独立垂直切片
// ---------------------------------------------------------------------------
//
// WE821 是 `Wepon1.idx` 普通武器链里的**制导导弹**（`MS2F`，非 `0x1002`）。真值来自 docs/271；
// Round121 用 `_tmp/round121_we821_probe.py` 只读直读 `Wepon1.idx` WE821 与 `Unit_AW1.idx`
// UN1520 槽0 复核（`_tmp/round121_we821_probe.log`）。
//
// **未证项**：`weapon+64` 类型字 0x0821 仅由 `WE### → 0x0###` 命名规律推断，没有运行时打印；
// 本 profile 暂填该值以驱动事件 `E+0`，单测不把它当已证表值（只验 profile 透传）。
// `v17 = A+968(0) + A+960(.10) + A+564(0) = 0.10 < 1.0` → PI1500 的 `E+68/E+72` 非确定；
// 本切片沿用 `ProfileFireControl` 既有政策：显式 `rng_substituted=true` 的 1/1 确定性替代分支
// （标称 3150/发），**不声称原版必然 1/1**。槽0 OFF；不接默认局、不改 `M1_REAL_AW_WEAPONS`。

/// UN1520（MU104/MU105）的槽0（`Unit_AW1.idx #190=7`；槽0 = WE821）。
pub(crate) const WE821_SLOT: usize = 0;
/// `weapon+64` 暂用推断值 0x0821（**未运行时确认**；仅透传/日志）。
pub(crate) const WE821_TYPE_CODE: u16 = 0x0821;
/// `weapon+56` 管数 = UN1520 槽0 `#309=2`。
pub(crate) const WE821_BARREL_COUNT: usize = 2;
/// `weapon+52` 逐管错峰 = UN1520 槽0 `#306=330 × 0.001` = 0.33s。
pub(crate) const WE821_STAGGER: f32 = 0.33;
/// `weapon+168` 冷却 = `Wepon1.idx` WE821 `#13=5` s。
pub(crate) const WE821_COOLDOWN: f32 = 5.0;
/// `weapon+172` 表值威力 = WE821 `#14=3000`。
pub(crate) const WE821_POWER: f32 = 3000.0;
/// `weapon+180` 每发燃料 = WE821 `#16=1`。
pub(crate) const WE821_FUEL_COST: i64 = 1;
/// `weapon+184` 弹速（初速）= WE821 `#17=300`。
pub(crate) const WE821_BULLET_SPEED: f32 = 300.0;
/// `weapon+216` 寿命 = WE821 `#19=20` s（导弹**不**用它做提前量）。
pub(crate) const WE821_LEAD_MAX: f32 = 20.0;
/// `weapon+152` 瞄准容差 = WE821 `#10=30°` ≈ 0.5235988 rad。
pub(crate) const WE821_AIM_TOLERANCE_RAD: f32 = 0.523_598_8;
/// `weapon+156` 散布半角 = WE821 `#30=0°`（仍消耗两次 RNG 索引）。
pub(crate) const WE821_SPREAD_HALF_RAD: f32 = 0.0;
/// `weapon+160` 最大射程 = WE821 `#11=4000`（仅候选门；CShot 不走 range 失效）。
pub(crate) const WE821_MAX_RANGE: f32 = 4000.0;
/// `weapon+164` 最小射程 = WE821 `#12=2000`。
pub(crate) const WE821_MIN_RANGE: f32 = 2000.0;
/// `weapon+148` 兵种掩码 = `#100/#101 = CL11/CL12` → 4|8 = 0x0C。
pub(crate) const WE821_CLASS_MASK: u32 = 0x0C;
/// `weapon+188` 最大转向角速率 = WE821 `#18=20°/s` ≈ 0.34906585 rad/s。
/// `>1e-4` → 479090 非提前量直瞄 `aim=target.pos`；也是弹体制导角速率上限。
pub(crate) const WE821_TURN_RATE: f32 = 0.349_065_85;
/// UN1520 槽0 `#301..#304=0,0,0,0` → `weapon+24=0`（479560 立即返回，炮塔不转）。
pub(crate) const WE821_TURRET_RATE: f32 = 0.0;
/// UN1520 真实骨架文件（`ou22A.mox [Mesh] #Frame = ou22A_frame.x`）。
pub(crate) const WE821_UNIT_SKELETON: &str = "ou22A_frame.x";
/// UN1520 槽0 炮塔帧名（`#300`）。
pub(crate) const WE821_TURRET_FRAME: &str = "ou22_Turret_01";
/// UN1520 槽0 两根炮管 muzzle 帧名（`#310/#311`）。
pub(crate) const WE821_MUZZLE_FRAMES: [&str; 2] = ["muzzle01_1", "muzzle01_2"];
/// WE821 `#50` 枪口 CEffect 符号。
pub(crate) const WE821_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_LargeBeam001";
/// WE821 `#52` 命中 CEffect 符号。
pub(crate) const WE821_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_LargeExplosion000";
/// WE821 `#8` 开火 SE 符号。
pub(crate) const WE821_FIRE_SE_SYMBOL: &str = "SLGSE_fire14_";
/// WE821 `#9` 命中 SE 符号（与 WE202/WE672 同串 `SLGSE_hit03_`）。
pub(crate) const WE821_HIT_SE_SYMBOL: &str = "SLGSE_hit03_";

/// UN1520（MU104/MU105）槽0 真实武器 **WE821 反舰导弹**：2 管 / 错峰 0.33s / 冷却 5.0s /
/// 威力 3000 / 燃料 1/发 / 初速 300 / 寿命 20s / 容差 30° / 散布 0° / 射程 [2000,4000] /
/// mask 0x0C / 弹体转向 20°/s / 炮塔不转（`+24=0`）/ `+188>1e-4` 制导直瞄。
///
/// 仅用于独立垂直切片：`ProfileFireControl` + `We821Missiles` 的纯模块路径，不接默认局。
pub(crate) const WE821: WeaponProfile = WeaponProfile {
    code: WE821_TYPE_CODE,
    barrel_count: WE821_BARREL_COUNT,
    stagger: WE821_STAGGER,
    cooldown: WE821_COOLDOWN,
    power: WE821_POWER,
    fuel_cost: WE821_FUEL_COST,
    bullet_speed: WE821_BULLET_SPEED,
    lead_max: WE821_LEAD_MAX,
    tolerance_rad: WE821_AIM_TOLERANCE_RAD,
    spread_rad: WE821_SPREAD_HALF_RAD,
    max_range: WE821_MAX_RANGE,
    min_range: WE821_MIN_RANGE,
    class_mask: WE821_CLASS_MASK,
    turn_rate: WE821_TURN_RATE,
    turret_rate: WE821_TURRET_RATE,
    turret_yaw_limit: 0.0,
    turret_pitch_hi: 0.0,
    turret_pitch_lo: 0.0,
    missile_like: true,
    muzzle_ceffect: WE821_MUZZLE_CEFFECT,
    fire_se: WE821_FIRE_SE_SYMBOL,
    hit_ceffect: WE821_HIT_CEFFECT,
    hit_se: WE821_HIT_SE_SYMBOL,
};

// ---------------------------------------------------------------------------
// docs/248：MU201 槽3 真实武器 **WE672**（`反舰导弹`）真值 —— **只做常量 + 只读 gate，不接火控**
// ---------------------------------------------------------------------------
//
// 真值来源：`Wepon1.idx` 段 `WE672`（61 条记录）与 `Unit_EF1.idx` UN2107 槽3（`#360..#371`），
// 均由 `_tmp/we672_probe.py`（`tools/iidx_dump.py` 只读流式）逐键 dump 核对，**没有一条是猜的**。
//
// ## 为什么**不**把槽3 接进火控（这是结论，不是「未完成」）
//
// 1. **class gate 恒拒**：WE672 `#100/#101/#102 = CL11/CL12/CL01`。按 `sub_448990`
//    L51511-51541 的位落点（`sub_431CB0` 用 `sscanf("%x")` 解析 `CLxx` 的两位十六进制）：
//    `CL11 -> 0x11 = 17 -> |= 4`、`CL12 -> 0x12 = 18 -> |= 8`、`CL01 -> 0x01 = 1 -> |= 1`
//    => `weapon+148 = 4|8|1 = 0x0D`。MU101 = `CL02` -> 选择表索引 2 -> 位值 **2**
//    => `2 & 0x0D == 0` => `479090` 的第 4 道门 `(v44[target+436] & weapon+148) != 0`
//    **恒假** -> 永不出候选。**槽0 WE670 的 mask 是 0x0F（含 CL02）才通过**。
// 2. **炮塔不转**：UN2107 槽3 `#301..#304 = 0,0,0,0` => `weapon+24 = 0` => `479560` 入口
//    `fabs(+24) <= 1e-4` 立即 return（同 MU101 四槽）。只有槽0/1 是 `45,165,60,10`。
//
// 因此「为了让它打 MU101 而改 mask / 改 #301」= 伪造真值，**禁止**。本文件只提供真值常量与
// 只读 gate 查询（[`we672_class_gate`]），供 HUD/日志与单测**机器证明**这条拒发路径。
//
// ## 勘误 docs/245 §1.4
//
// docs/245 §1.4 的 WE672 列写 `mask = 0x07(CL11/12/01)` 并据此断言「四把全部能打 MU101 ✓」。
// 两处都错：正确 mask 是 **`0x0D`**（`0x07` 与它自己列的 `CL11/CL12/CL01` 也不自洽），
// 而 `CL02` 位值 2 与 `0x0D` 无交集 => **WE672 打不了 MU101**。docs/248 已记录该勘误。
//
// WE672 还是**导弹**（不是普通弹道）：`#18 = 20`（>1e-4 => `479090` 走**非提前量分支**）、
// `#4/#5/#6 = oe412A/B/C.mox`（有弹体模型）、`#199 = 1`（二级数组 1 项）、
// `#211 = oe412_nozzle_01`、`#213 = SLGSE_flying07_`、`#35/#36/#37 = 600/300/100`（加减速块）。

/// MU201（UN2107）六个武器槽里**槽3**的槽号（UN2107 `#190=6`；槽步长 20）。
pub(crate) const WE672_SLOT: usize = 3;
/// WE672 `#1` -> `weapon+64` 类型字（`0x672`；WE670 是 `0x670`）。
pub(crate) const WE672_TYPE_CODE: u16 = 0x0672;
/// UN2107 槽3 `#369` -> `weapon+56` 管数 = **2**（`muzzle04_1` / `muzzle04_2`）。
pub(crate) const WE672_BARREL_COUNT: usize = 2;
/// UN2107 槽3 `#366` -> `+52`（`#366 × 0.001`）；槽3 真值 0 => 两管同帧齐发。
pub(crate) const WE672_FIRE_INTERVAL: f32 = 0.0;
/// WE672 `#13` -> `weapon+168` 成功发弹后冷却 = **30 s**（真值；WE670 是 2.0）。
pub(crate) const WE672_COOLDOWN_AFTER_FIRE: f32 = 30.0;
/// WE672 `#14` -> `weapon+172` 威力 = **3000**。
pub(crate) const WE672_POWER: f32 = 3000.0;
/// WE672 `#16` -> `weapon+180` 每发燃料 = **1**。
pub(crate) const WE672_FUEL_COST: i64 = 1;
/// WE672 `#17` -> `weapon+184` 弹速 = **300**（世界单位/秒）。
pub(crate) const WE672_BULLET_SPEED: f32 = 300.0;
/// WE672 `#19` -> `weapon+216` 提前量/寿命上界 = **20 s**。
pub(crate) const WE672_LEAD_MAX: f32 = 20.0;
/// WE672 `#10` -> `weapon+152` 瞄准容差 = **50°** = `0.87266463` rad。
pub(crate) const WE672_AIM_TOLERANCE_RAD: f32 = 0.872_664_6;
/// WE672 `#10`（度，日志/测试用）。
pub(crate) const WE672_AIM_TOLERANCE_DEG: f32 = 50.0;
/// WE672 `#30` -> `weapon+156` 散布半角 = **0°**（仍消耗两次 RNG，与 WE670 的 3° 不同）。
pub(crate) const WE672_SPREAD_HALF_RAD: f32 = 0.0;
/// WE672 `#12` -> `weapon+164` 最小射程 = **2500**。
pub(crate) const WE672_MIN_RANGE: f32 = 2500.0;
/// WE672 `#11` -> `weapon+160` 最大射程 = **5000**。
pub(crate) const WE672_MAX_RANGE: f32 = 5000.0;
/// WE672 `#100..#102 = CL11/CL12/CL01` -> `weapon+148` 兵种掩码。
///
/// 按 `sub_431CB0`（`sscanf("%x")`：`CL11->17->4`、`CL12->18->8`、`CL01->1->1`）=> **`0x0D`**。
/// **不含 CL02**（MU101 的类码）=> gate 恒拒，见上方注释与 [`we672_class_gate`]。
pub(crate) const WE672_CLASS_MASK: u32 = 0x0D;
/// WE672 `#18` -> `weapon+188` 最大转向角速率 = **20°/s** = `0.34906585` rad/s。
///
/// `> 1e-4` => `479090` 走**非提前量分支**（`aim = target.pos`），与 WE202 同类；**不是**普通弹道。
pub(crate) const WE672_TURN_RATE: f32 = 0.349_065_9;
/// `weapon+188 > 1e-4` 等价物：WE672 是导弹（true）。
pub(crate) const WE672_MISSILE_LIKE: bool = true;
/// UN2107 槽3 `#361..#364 = 0,0,0,0` -> `weapon+24/+28/+32/+36` 全 0。
///
/// `479560` 入口 `fabs(+24) <= 1e-4` => **立即 return**（槽3 炮塔永不转；槽0 是 45°/s）。
pub(crate) const WE672_TURRET_RATE: f32 = 0.0;
/// `#302` -> `+28`（槽3 为 0 => 无限位）。
pub(crate) const WE672_TURRET_YAW_LIMIT: f32 = 0.0;
/// `#304` -> `+32`（槽3 为 0）。
pub(crate) const WE672_TURRET_PITCH_HI: f32 = 0.0;
/// `#303` -> `+36` 取负（槽3 为 0）。
pub(crate) const WE672_TURRET_PITCH_LO: f32 = 0.0;
/// `#305` = `OFF` -> `weapon+40 = 0`（与 docs/245 §2.6 的 `4847C0` OFF 路径一致；
/// **不是** `478690` 的 ON 自动索敌路）。本子集不接该路径，仅记录真值。
pub(crate) const WE672_WEAPON_40: u32 = 0;
/// UN2107 槽3 `#360` 炮塔帧名（真实骨架 `ou36A_frame.x`）。
///
/// 世界枢轴 `(0,0,0)`，与槽0 的 `ou36_Turret_01` `(0,12.3000,126.2154)` **不同**。
pub(crate) const WE672_TURRET_FRAME: &str = "ou36_Turret_04";
/// UN2107 槽3 `#370/#371` 两根炮管的 muzzle 帧名。
///
/// 真实骨架实测局部位置 `(-31.30296,-8.45,24.24221)` / `(31.30300,-8.45,24.24221)`，
/// `fwd=(0,0,1)`、`up=(0,1,0)`。
pub(crate) const WE672_MUZZLE_FRAMES: [&str; 2] = ["muzzle04_1", "muzzle04_2"];
/// WE672 `#2` 类型码字符串（`MS` 段 = 导弹类）。
pub(crate) const WE672_TYPE_CODE_STR: &str = "MS2E";
/// WE672 `#3` 名称（GBK `b7 b4 bd a2 b5 bc b5 af`）。
pub(crate) const WE672_NAME: &str = "反舰导弹";
/// WE672 `#7` 类别码。
pub(crate) const WE672_CATEGORY: &str = "WC02";
/// WE672 `#4/#5/#6` 弹体模型（A/B/C 三套；**有弹体**，与 WE670 的 `NULL` 不同）。
pub(crate) const WE672_BODY_MODELS: [&str; 3] = ["oe412A.mox", "oe412B.mox", "oe412C.mox"];
/// WE672 `#8` 开火 SE 符号（`SE#48` -> `seb_0514.wav`，`#1=1`；与 WE670 的 fire02 不同）。
pub(crate) const WE672_FIRE_SE_SYMBOL: &str = "SLGSE_fire14_";
/// WE672 `#9` 命中 SE 符号（`SE#58` -> `seb_0603.wav`，`#1=2`；与 WE202 命中**同一个** SE id）。
pub(crate) const WE672_HIT_SE_SYMBOL: &str = "SLGSE_hit03_";
/// WE672 `#213` 飞行 SE 符号（`SE#33` -> `seb_0307.wav`，`#1=2`；导弹专属，WE670 没有）。
pub(crate) const WE672_FLYING_SE_SYMBOL: &str = "SLGSE_flying07_";
/// WE672 `#211` 弹体 nozzle 帧名（导弹喷口帧）。
pub(crate) const WE672_NOZZLE_FRAME: &str = "oe412_nozzle_01";
/// WE672 `#50` 枪口 CEffect 符号（`EFSm2Nm` **#102** -> `EffectsA` #102 -> `oe102A.tbl` 2 段）。
///
/// 与 WE670 的 `LargeBeam000`(#101/oe101A) **不是同一张表**。
pub(crate) const WE672_MUZZLE_CEFFECT: &str = "SLG_EFFECT_MUZZLE_LargeBeam001";
/// WE672 `#52` 命中 CEffect 符号（`EFSm2Nm` **#40** -> `EffectsA` #40 -> `oe040A.tbl` 4 段）。
///
/// 与 WE670 的 `HIT_LargeShell000`(#70/oe070A) **不是同一张表**。
pub(crate) const WE672_HIT_CEFFECT: &str = "SLG_EFFECT_HIT_LargeExplosion000";
/// WE672 `#199` 二级数组项数 = 1（导弹 CShot 二级项；WE670 缺该键 = 0）。
pub(crate) const WE672_SECONDARY_COUNT: i32 = 1;
/// WE672 `#35/#36/#37` -> `+196/+200/+204`（导弹加减速块）。
pub(crate) const WE672_SPEED_MAX: f32 = 600.0;
pub(crate) const WE672_SPEED_MIN: f32 = 300.0;
pub(crate) const WE672_ACCEL: f32 = 100.0;
/// WE672 `#38/#39`（0.25/0.75，`×π` 后进 `+208/+212`）。
pub(crate) const WE672_ANGLE_LIMIT_PI: f32 = 0.25;
pub(crate) const WE672_ANGLE_LIMIT2_PI: f32 = 0.75;

/// WE672 的只读 [`WeaponProfile`]（**仅供真值核对/单测/HUD 文案**）。
///
/// 本子集**不**用它驱动火控：不接的理由见本段顶部注释（class gate 恒拒 + 炮塔速率 0）。
/// 若将来真要接，必须先推翻上面两条真值之一 —— 那是取证问题，不是实现问题。
pub(crate) const WE672: WeaponProfile = WeaponProfile {
    code: WE672_TYPE_CODE,
    barrel_count: WE672_BARREL_COUNT,
    stagger: WE672_FIRE_INTERVAL,
    cooldown: WE672_COOLDOWN_AFTER_FIRE,
    power: WE672_POWER,
    fuel_cost: WE672_FUEL_COST,
    bullet_speed: WE672_BULLET_SPEED,
    lead_max: WE672_LEAD_MAX,
    tolerance_rad: WE672_AIM_TOLERANCE_RAD,
    spread_rad: WE672_SPREAD_HALF_RAD,
    max_range: WE672_MAX_RANGE,
    min_range: WE672_MIN_RANGE,
    class_mask: WE672_CLASS_MASK,
    turn_rate: WE672_TURN_RATE,
    turret_rate: WE672_TURRET_RATE,
    turret_yaw_limit: WE672_TURRET_YAW_LIMIT,
    turret_pitch_hi: WE672_TURRET_PITCH_HI,
    turret_pitch_lo: WE672_TURRET_PITCH_LO,
    missile_like: WE672_MISSILE_LIKE,
    muzzle_ceffect: WE672_MUZZLE_CEFFECT,
    fire_se: WE672_FIRE_SE_SYMBOL,
    hit_ceffect: WE672_HIT_CEFFECT,
    hit_se: WE672_HIT_SE_SYMBOL,
};

/// WE672 对给定目标类码的 class_gate 只读结果 `(选择表索引, 位值, 掩码, 是否通过)`。
///
/// 这就是 `479090` 第 4 道门 `(v44[target+436] & weapon+148) != 0` 的可执行形式：
/// MU101（`CL02`）=> `(2, 2, 0x0D, false)` => **恒拒**（真表结论，不是实现缺陷）。
/// 类码不在映射表 => `None`（不猜索引）。
pub(crate) fn we672_class_gate(class_code: &str) -> Option<(u16, u32, u32, bool)> {
    let sel = class_selector_for_code(class_code)?;
    let bit = class_selector_bit(sel);
    Some((sel, bit, WE672_CLASS_MASK, (bit & WE672_CLASS_MASK) != 0))
}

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
        // docs/245 §1.2：WE670 `#100..#103` = CL11/CL12/CL02/CL01 → `weapon+148 = 0x0F`。
        // MU101 = `CL02` → 选择表索引 2 → 位值 2（`CLASS_SELECTOR_TABLE[2] = 2`）；
        // CL01 → 索引 1 → 位值 1。二者对 WE200 的 mask 0x1C 仍是 0（不改变旧行为）。
        1 => Some(1),
        2 => Some(2),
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

/// `479560` 两轴累积角的行主序旋转矩阵（行向量约定 `p' = p·R`；docs/247）。
///
/// 与 [`slew_turret_479560`] 的位姿旋转**逐条同构**：先绕 up `(0,1,0)` 转 `yaw`，再绕
/// 「yaw 之后的局部 right」转 `pitch`。后者可合并为 `Ry · Rx`（`Rx` 用未旋转的 right `(1,0,0)`）：
/// 绕 `R1(a)` 转 θ 等于 `R1 ∘ Rot(a,θ) ∘ R1⁻¹`，故 `T = R1 ∘ Rx` → 行向量下 `M = Ry · Rx`。
///
/// 该矩阵用于**预览画面里真实炮塔子网格的节点覆盖**：`ou36_Turret_01` 的骨架局部旋转是单位阵，
/// 因此它的局部 up/right 就是单位基的 +Y/+X，可直接在这个矩阵里用（docs/247 §2 探针实测）。
pub(crate) fn turret_rotation_matrix(yaw: f32, pitch: f32) -> [f32; 16] {
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let (cp, sp) = (pitch.cos(), pitch.sin());
    // 绕 +Y 转 yaw：e0→(cy,0,-sy)、e2→(sy,0,cy)（与 rotate_about_axis 的 Rodrigues 同号）。
    let ry = [
        cy, 0.0, -sy, 0.0, 0.0, 1.0, 0.0, 0.0, sy, 0.0, cy, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    // 绕 +X 转 pitch（抬头为正）：e1→(0,cp,sp)、e2→(0,-sp,cp)。
    let rx = [
        1.0, 0.0, 0.0, 0.0, 0.0, cp, sp, 0.0, 0.0, -sp, cp, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    mat4_mul(&ry, &rx)
}

/// 绕枢轴 `pivot` 施加旋转 `rot` 的行主序矩阵（行向量）：`p' = (p − pivot)·rot + pivot`。
///
/// 展开成单个 4×4 后可直接左乘（行向量约定下「先绕枢轴转、再乘父矩阵」写成 `M · 父矩阵`），
/// 平移分量 = `pivot − pivot·rot`。`rot` 为纯旋转时长度/夹角全部保持（刚体）。
pub(crate) fn mat4_rotate_about(rot: &[f32; 16], pivot: [f32; 3]) -> [f32; 16] {
    let mut m = *rot;
    // pivot − pivot·rot（只用 3×3 部分；rot 的第 3 行为 0,0,0,1）。
    for c in 0..3 {
        let moved = pivot[0] * rot[c] + pivot[1] * rot[4 + c] + pivot[2] * rot[8 + c];
        m[12 + c] = pivot[c] - moved;
    }
    m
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
// 479560 炮塔/枪口转向（docs/245 §1.2 / ASM 0x00479560..0x00479B49）
// ---------------------------------------------------------------------------
//
// 为什么必须有这一段：MU201 出生帧 `ou36A_frame.x` 的炮塔基向量是**机体朝前**(0,0,1)，
// 而 MU101 从后方接近 → 479B50 的角度门 `θ=acos(dot(muzzle_fwd, dirRaw))` 实测
// **155°**，永远打不中；而 WE670 槽0 的 `#301=45`（`weapon+24=0.78539816`）**不是 0**，
// 所以原版 `479560` 会真的转炮塔。MU101 四槽 `#301..304=0` → `|+24|<=1e-4` 立刻
// return（既有 WE200/WE202 行为**一行未改**）。
//
// **已从 ASM 读出并照抄的语义**（`sub_479560`）：
//   * 入口 `fabs(weapon+24) <= 1e-4` → return（不转、不写 `+224`）。
//   * 两轴累积角字段：`weapon+16`（yaw 累积）、`weapon+20`（pitch 累积）。
//   * 两轴速率上限：`weapon+24`（`#301×0.017453292`）、`weapon+28`（`#302×0.017453292`）。
//   * 每轴增量上限 = `dt × 轴速率`（ASM 0x004798F6 `fld dt; fmul [ebx+0x18]` /
//     0x00479A52 `fld dt×…; fadd [ebx+0x14]`）；超出则截断到上限并置「本帧到限」标志。
//   * 两轴限位比较：`+32`（0x00479A59 `fcom [ebx+0x20]`）与 `+36`
//     （0x00479A67 `fcom [ebx+0x24]`）；累积角 + 增量越界 → 该轴不推进。
//   * 累积角更新后**重建炮塔/枪口世界矩阵并写回帧系统**（0x00479A83 `0x4a3d3f` 建旋转，
//     0x00479AC2..0x00479AFD 对该武器 `+60` 的每根 muzzle 帧做 `帧矩阵 × 旋转` 后
//     `SetFrameWorldMatrix`）。因此 `479B50` 随后读到的是**已转向**的枪口基向量。
//
// **未逐指令复刻**（如实标注，不假装 1:1）：
//   1. 原版用 `0x4a2cd3`（矩阵求逆/局部化）+ `0x495c20` 求两轴夹角；本子集用等价的
//      「把 `aim−turretPos` 投到炮塔局部基再 atan2」求同样的两个角。
//   2. 原版把结果写回 Iks3D 的帧系统（`SetFrameWorldMatrix`，`weapon+224` 等）；本子集
//      直接改写本 tick 用的 `FramePose`（对 `479B50` 可观测等价，但不改真实 3D 帧系统 →
//      画面里舰体/炮塔网格不会真的转，这一点写进文档限制）。
//   3. 原版的「本帧到限」标志（`esp+0x6c/0x68`）只用于跳过后续轴限位检查；本子集不建模
//      该标志的副作用（不影响射击判定）。

/// `479560` 一转的结果（诊断/日志；`turned=false` 等价于原版立刻 return）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TurretSlew {
    /// 提交后的 yaw 累积角（`weapon+16`）与本 tick 增量。
    pub yaw_accum: f32,
    pub yaw_delta: f32,
    /// 提交后的 pitch 累积角（`weapon+20`）与本 tick 增量。
    pub pitch_accum: f32,
    pub pitch_delta: f32,
    /// 是否真的转动了（`|+24|<=1e-4` → false）。
    pub turned: bool,
    /// 该轴本帧增量被角速率上限截断（原版「到限」标志的可观测部分）。
    pub yaw_rate_limited: bool,
    pub pitch_rate_limited: bool,
    /// 该轴被限位挡住：yaw 用 `|+28|` 绝对值；pitch 用窗口 `[+36, +32]`。
    pub yaw_limit_blocked: bool,
    pub pitch_limit_blocked: bool,
}

/// `479560`（炮塔/枪口转向）子集：把 `turret`/`muzzles`（**本 tick 的原始骨架帧位姿**）按两轴
/// 累积角 `yaw_accum/pitch_accum` 转向 `aim`，并把新的累积角写回。
///
/// ASM 实测语义（`sub_479560`，0x00479560..0x00479B49）：
/// 1. `fabs(+24) <= 1e-4` → **立即 return**（不转、不写 `+224`）。MU101 四槽走此路径 →
///    既有 WE200/WE202 行为**一位都不变**。
/// 2. 两轴增量 `Δ = clamp(期望角 − 累积角, ±|+24|·dt)`；ASM 0x004798F6 / 0x00479990 两处
///    **都**用 `dt × [ebx+0x18]`（`+24`）→ 水平与垂直同一速率。
/// 3. **先提交水平轴**：`|+16 + Δyaw| <= |+28|` 才写 `+16` 并重建/写回帧矩阵。
/// 4. **再提交垂直轴**：`+36 <= (+20 + Δpitch) <= +32` 才写 `+20` 并重建/写回；
///    越窗直接到函数尾（水平轴已生效）。
///
/// **关键点（累积而非增量）**：原版把结果写回 Iks3D 帧系统，所以下一帧读到的已经是转过炮塔的
/// 矩阵；本子集每 tick 拿到的是**未旋转**的骨架帧位姿，因此必须把**累积角整体**作用到输入
/// 位姿上（等价于「持久化旋转」），否则每帧只转 1 帧的增量、永远打不到目标。
///
/// **未逐指令复刻**（如实标注）：原版用 `0x4a2cd3`（矩阵求逆）+ `0x495c20` 求两轴夹角；本子集
/// 用等价的「把 `aim − turretPos` 投到炮塔局部基再 `atan2`」。原版写回帧系统（`SetFrameWorldMatrix`）
/// 会让画面里炮塔网格真转；本子集只改本 tick 的 `FramePose`（对 `479B50` 可观测等价，
/// 但 3D 画面里舰体/炮塔网格**不会**真转 —— 列入文档限制）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn slew_turret_479560(
    turret: &mut FramePose,
    muzzles: &mut [FramePose],
    aim: [f32; 3],
    rate: f32,
    yaw_limit: f32,
    pitch_hi: f32,
    pitch_lo: f32,
    yaw_accum: &mut f32,
    pitch_accum: &mut f32,
    dt: f32,
) -> TurretSlew {
    let mut out = TurretSlew {
        yaw_accum: *yaw_accum,
        pitch_accum: *pitch_accum,
        ..TurretSlew::default()
    };
    if rate.abs() <= 1e-4 {
        return out;
    }
    if !(dt.is_finite() && dt > 0.0) {
        return out;
    }
    let to = sub3(aim, turret.pos);
    if len3(to) <= 1e-6 {
        return out;
    }
    let dir = normalize3(to);
    // 输入位姿是**未旋转**的骨架帧基（行主序行向量约定：forward=M[8..10]、up=M[4..6]）。
    let fwd0 = normalize3(turret.forward);
    let up0 = normalize3(turret.up);
    let right0 = normalize3(cross3(up0, fwd0));
    let lx = dot3(dir, right0);
    let ly = dot3(dir, up0);
    let lz = dot3(dir, fwd0);
    // 期望角（相对未旋转基）：yaw 绕 up（右旋为正）、pitch 绕 right（抬头为正）。
    let want_yaw = lx.atan2(lz);
    let want_pitch = (-ly).atan2((lx * lx + lz * lz).sqrt());

    let cap = (rate * dt).abs();
    let mut d_yaw = want_yaw - *yaw_accum;
    if d_yaw.abs() > cap {
        d_yaw = cap.copysign(d_yaw);
        out.yaw_rate_limited = true;
    }
    let mut d_pitch = want_pitch - *pitch_accum;
    if d_pitch.abs() > cap {
        d_pitch = cap.copysign(d_pitch);
        out.pitch_rate_limited = true;
    }

    // 步骤 3：先提交水平轴（绝对值限位 `+28`）。
    let new_yaw = *yaw_accum + d_yaw;
    if yaw_limit.abs() > 1e-4 && new_yaw.abs() > yaw_limit.abs() {
        out.yaw_limit_blocked = true;
    } else {
        *yaw_accum = new_yaw;
        out.yaw_delta = d_yaw;
        out.turned = true;
    }

    // 步骤 4：再提交垂直轴（窗口 `[+36, +32]`）。
    let new_pitch = *pitch_accum + d_pitch;
    let no_window = pitch_hi.abs() <= 1e-4 && pitch_lo.abs() <= 1e-4;
    if no_window || (new_pitch <= pitch_hi.max(pitch_lo) && new_pitch >= pitch_lo.min(pitch_hi)) {
        *pitch_accum = new_pitch;
        out.pitch_delta = d_pitch;
        out.turned = true;
    } else {
        out.pitch_limit_blocked = true;
    }
    out.yaw_accum = *yaw_accum;
    out.pitch_accum = *pitch_accum;

    if !out.turned {
        return out;
    }
    // 把**累积角整体**作用到输入位姿（等价于持久化旋转）：先 yaw 绕 up0，再 pitch 绕旋转后的 right。
    let pivot = turret.pos;
    let yaw_now = *yaw_accum;
    let pitch_now = *pitch_accum;
    turret.forward = normalize3(rotate_about_axis(fwd0, up0, yaw_now));
    turret.up = normalize3(rotate_about_axis(up0, up0, yaw_now));
    let r1 = normalize3(cross3(turret.up, turret.forward));
    turret.forward = normalize3(rotate_about_axis(turret.forward, r1, pitch_now));
    turret.up = normalize3(rotate_about_axis(turret.up, r1, pitch_now));
    for m in muzzles.iter_mut() {
        let rel = sub3(m.pos, pivot);
        let r = rotate_about_axis(rel, up0, yaw_now);
        let r = rotate_about_axis(r, r1, pitch_now);
        m.pos = [pivot[0] + r[0], pivot[1] + r[1], pivot[2] + r[2]];
        let f = rotate_about_axis(m.forward, up0, yaw_now);
        m.forward = normalize3(rotate_about_axis(f, r1, pitch_now));
        let u = rotate_about_axis(m.up, up0, yaw_now);
        m.up = normalize3(rotate_about_axis(u, r1, pitch_now));
    }
    out
}

// ---------------------------------------------------------------------------
// 输入 / 输出 / 状态
// ---------------------------------------------------------------------------

// ---- docs/277 §1.3：`owner_type`（= `unit+432`，479B50 真正读的字）真值 ----
// 它是 pilot id 的数字（`AW_UNIT #102` 的 `"PI1001"` → `sub_431CB0` 去前 2 字符 `%x` → 0x1001），
// **不是** UN 类型码（`unit+430`）。逐单位真值（docs/277 §1.3 表）：
//   MU100=PI1001→0x1001、MU101=PI1002→0x1002、MU102=PI1004→0x1004、
//   MU103=PI1000→0x1000、MU104/MU105=PI1500→0x1500、MU201=PI2001→0x2001。
// 生产路径实际用到的是 MU101（WE200/WE202 owner）与 MU201（WE670 owner）；其余单位只在切片单测夹具里。

/// MU101（UN1002 / PI1002）的 `owner_type` = `unit+432` = 0x1002（不是 0x1000）。
pub(crate) const OWNER_TYPE_MU101: u16 = 0x1002;
/// docs/277 §1.3 / docs/279：MU100（UN1001 / PI1001）的 `owner_type` = `unit+432` = **0x1001**。
/// 它在 479B50 外层门里同时是“对死目标也放行”的豁免码（原版 `cmp ax,0x1001 / je 开火体`）。
pub(crate) const OWNER_TYPE_MU100: u16 = 0x1001;
/// docs/277 §1.3 / docs/280：MU102（UN1004 / PI1004）的 `owner_type` = `unit+432` = **0x1004**
/// （不是 UN 类型码 0x1004 的巧合：PI1004 去前缀 `%x` 也是 0x1004；不属 0x1001/0x1005 豁免）。
pub(crate) const OWNER_TYPE_MU102: u16 = 0x1004;
/// docs/277 §1.3 / docs/281：MU103（UN1530 / PI1000）的 `owner_type` = `unit+432` = **0x1000**
/// （pilot id 数字，不是 UN 类型码 0x1530；不属 0x1001/0x1005 死目标豁免，活目标照常放行）。
pub(crate) const OWNER_TYPE_MU103: u16 = 0x1000;
/// docs/277 §1.3 / docs/282：MU104/MU105（UN1520 / PI1500）的 `owner_type` = `unit+432` = **0x1500**
/// （pilot id 数字，不是 UN 类型码 0x1520；不属 0x1001/0x1005 死目标豁免，活目标照常放行）。
pub(crate) const OWNER_TYPE_MU104: u16 = 0x1500;
/// docs/283：MU105 与 MU104 同型（UN1520 / PI1500）→ `owner_type` 同为 **0x1500**（别名单列只为语义清晰；
/// 不新增数值、不改变 MU104 路径）。
pub(crate) const OWNER_TYPE_MU105: u16 = OWNER_TYPE_MU104;
/// MU201（UN2107 / PI2001）的 `owner_type` = `unit+432` = 0x2001（不是 0x2107 / 0x2000）。
pub(crate) const OWNER_TYPE_MU201: u16 = 0x2001;
/// `479B50` 外层门：目标已死时仍放行的 `owner_type` 豁免码之一（原版 `cmp ax,0x1001`）。
/// 注意它同时是 MU100 的 `owner_type`（PI1001）——原版对 0x1001 是**放行**，不是拒绝。
pub(crate) const OUTER_GATE_DEAD_TARGET_EXEMPT_1001: u16 = 0x1001;
/// `479B50` 外层门：目标已死时仍放行的 `owner_type` 豁免码之一（原版 `cmp ax,0x1005`）。
pub(crate) const OUTER_GATE_DEAD_TARGET_EXEMPT_1005: u16 = 0x1005;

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
    /// Rust 侧实传 `units[target].alive`：**true = 活着** = 原版 `target+1192 <= 0.0`
    /// （479B50 外层门第一支；docs/277 §1.1，asm 0x479B7E..0x479B8F）。
    /// 字段名里的 `positive` 指原版 `+1192` 死亡计时字段为正（已死），不是“活着”的符号；
    /// 极性以本注释与 `outer_ok` 为准：true → 外层门直接放行。
    pub target_1192_positive: bool,
}

/// `478A80` else 分支未建模时的拒发原因（PI1002 不会触发：v17=1.30≥1.0 必走 else）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FireReject {
    /// `unit+548 < weapon+180`：燃料不足，原版清理并 return（不写冷却/不生成弹）。
    InsufficientFuel,
    /// docs/258：默认局 WE670 的**火控门**（`ProfileTickInputs.fire_gate_closed`）——
    /// 目标尚未进入可命中几何，本 tick 不提交发弹（不扣燃料、不写冷却、不生成弹体）；
    /// 预热/冷却/瞄准/转塔照常。所有既有调用点 `fire_gate_closed=false` → 不出现。
    FireGate,
    /// `478A80` 的 RNG 分支需要原版随机表而本子集未建模（v17<1.0 的 owner 才会到）。
    RngBranchUnmodeled,
}

impl FireReject {
    pub(crate) fn label(self) -> &'static str {
        match self {
            FireReject::InsufficientFuel => "fuel",
            FireReject::FireGate => "fire-gate",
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
    /// `owner_type` = `unit+432` = pilot id 数字（docs/277 §1.3：MU101 = PI1002 → 0x1002）。
    /// 不是 UN 类型码；0x1001/0x1005 是外层门对**死目标**的豁免码，不是拒绝名单。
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
    /// 外层门未通过：目标已死（原版 `target+1192>0`；Rust `target_1192_positive=false`）**且** `owner_type∉{0x1001,0x1005}` **且** `weapon+64 != ctx+24`（docs/277 §1.1）。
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
    /// docs/245 §3.4：`v17 < 1.0` 时 `E+68/E+72` 依赖原版 `ctx+504/+508` 随机表（未复刻）→
    /// 本候选的 `e68/e72` 是**确定性替代**（取 94.9% 的 else 分支 `1/1`）。日志必须打出来。
    /// WE200（PI1002 `v17=1.30`）/WE202 恒 false（它们的 `E+68/E+72=1` 是数学必然）。
    pub rng_substituted: bool,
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

        // ---- 479B50 外层门（docs/277 §1.1，asm 0x479B7E..0x479BAF）----
        // 原版：`target+1192 <= 0`（活着）→ 开火体；否则 `owner+432 ∈ {0x1001,0x1005}` → 开火体；
        // 否则 `weapon+64 == ctx+24` → 开火体；否则 ret。
        // Rust 的 `target_1192_positive` 实传 `units[target].alive`（true = 活着）。
        // → 活着谁都能打；死了才只有 0x1001/0x1005 或 special_weapon64 进得去（豁免名单，不是拒绝名单）。
        let outer_ok = inp.target.target_1192_positive
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1001
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1005
            || inp.special_weapon64;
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
            rng_substituted: false,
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
    /// docs/245：第 3 根管的 would_fire 计数（WE670 3 管；WE200/WE202 恒 0，旧字段逐位不变）。
    pub would_fire_barrel_2: u64,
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
        self.record_parts(tick.reloaded, tick.reload_block, &tick.candidates, state, frame);
    }

    /// [`Self::record`] 的“零件”版本（docs/245：`ProfileFireControl` 的 tick 结果不含 WE200 专用
    /// 字段 `timers_after: [f32;2]`，但门/候选计数语义完全一致）。**WE200 走 `record` → 本函数**，
    /// 计数规则逐字不变。
    pub(crate) fn record_parts(
        &mut self,
        reloaded: bool,
        reload_block: Option<ReloadBlock>,
        candidates: &[BarrelCandidate],
        state: u8,
        frame: u64,
    ) {
        self.driven_ticks += 1;
        match state {
            1 => self.state1_ticks += 1,
            2 => self.state2_ticks += 1,
            _ => {}
        }
        if reloaded {
            self.reloads += 1;
        }
        match reload_block {
            Some(ReloadBlock::Paused) => self.paused_ticks += 1,
            Some(ReloadBlock::Preheat) => self.preheat_blocked_ticks += 1,
            Some(ReloadBlock::Cooldown) => self.cooldown_blocked_gates += 1,
            Some(ReloadBlock::ClassMask) => self.class_blocked_gates += 1,
            Some(ReloadBlock::BarrelCount) => self.barrel_blocked_gates += 1,
            None => {}
        }
        for c in candidates {
            if self.first_attempt_frame.is_none() {
                self.first_attempt_frame = Some(frame);
            }
            self.candidate_attempts += 1;
            if c.would_fire {
                self.would_fire += 1;
                match c.barrel {
                    0 => self.would_fire_barrel[0] += 1,
                    1 => self.would_fire_barrel[1] += 1,
                    // docs/245：WE670 第 3 根管（WE200/WE202 永不产生 barrel=2）。
                    _ => self.would_fire_barrel_2 += 1,
                }
                if c.fired {
                    self.shots_spawned += 1;
                    self.ammo_fuel_spent += (c.fuel_before - c.fuel_after).max(0);
                } else {
                    match c.fire_reject {
                        Some(FireReject::InsufficientFuel) => self.rejected_fuel += 1,
                        // docs/258：默认局火控门拒发（preview/既有路线 `fire_gate_closed=false` 不出现）。
                        Some(FireReject::FireGate) => {}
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
// docs/245 §5.1 A：**参数化**普通武器火控（WE670 用；WE200/WE202 既有实现一字不改）
// ---------------------------------------------------------------------------
//
// 为什么另起一个类型而不是把 `WeaponFireControl` 改成 `Vec<f32>` 计时表：
// `WeaponFireControl` 的字段/日志/单测是 WE200 62 条断言的基线，改它的存储形态等于把
// 「WE200 逐字不变」这条硬约束交给运气。这里把 docs/245 已经证明**同构**的那条链
// （478690 冷却递减 → 479090 提前量二分/预热门/冷却门/掩码门/管数门/重装 → 计时环 →
// 479B50 外层门/射程门/角度门 → 478A80 燃料门/扣燃料/写冷却）用 `WeaponProfile`
// 参数化重写一遍，语义逐条对应 WE200 的实现，唯一差异就是**参数来自 profile**、
// **管数是变长**（WE670 = 3）、**muzzle 帧表是变长**。
//
// 与 WE200 的字段级对应：
//   `profile.stagger`→`+52`、`profile.cooldown`→`+168`、`profile.power`→`+172`、
//   `profile.fuel_cost`→`+180`、`profile.bullet_speed`→`+184`、`profile.lead_max`→`+216`、
//   `profile.tolerance_rad`→`+152`、`profile.spread_rad`→`+156`、
//   `profile.max_range/min_range`→`+160/+164`、`profile.class_mask`→`+148`。
//
// **E+68/E+72 的非确定性**（docs/245 §3.4）：PI2001 的 `v17 = A+968 + A+960 + A+564 = 0.05`，
// 首抽阈值 `(byte+1)/256`，`0.05 < 阈值` 当 `byte+1 > 12.8` → **243/256 ≈ 94.9% 得 E+68=E+72=1
// （345/发）**，约 5.1% 进第二抽（`A+984` 未取证）可能得 `E+68=0`（34/发）。本子集不复刻原版
// `ctx+504/+508` 随机表，因此**显式标注为确定性替代**：`rng_flags_certain=false` 时仍按
// `E+68=E+72=1` 发弹，并在候选上置 `rng_substituted=true`（日志必须打出这一行，**不许假装是 1**）。

/// `ProfileFireControl::tick` 的输入（与 [`WeaponTickInputs`] 同语义，但 muzzle 帧表是变长：
/// WE670 = 3 管）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProfileTickInputs {
    /// 炮塔帧（WE670：`ou36_Turret_01`）世界姿态。
    pub turret: FramePose,
    /// 每根炮管的 muzzle 帧世界姿态（按管号 0..barrel_count）。
    pub muzzles: Vec<FramePose>,
    pub target: WeaponTarget,
    /// `owner_type` = `unit+432` = pilot id 数字（docs/277 §1.3：MU201 = PI2001 → 0x2001）。
    /// 0x1001/0x1005 是外层门对**死目标**的豁免码，不是拒绝名单。
    pub owner_type: u16,
    pub paused_448: bool,
    pub paused_452: bool,
    /// `weapon+64 == ctx+24`（WE670：0x670 != 0x104 → false）。
    pub special_weapon64: bool,
    /// `unit+548` 当前燃料。
    pub fuel: i64,
    /// docs/258：默认局 WE670 的**火控门**输入（默认局 `fire_gate=true` 时由 scene 填）。
    /// 门关 → 478A80 的发弹提交被拒（`FireReject::FireGate`：不扣燃料、不写冷却、不生成弹体）；
    /// 入口冷却递减 / 479090 瞄准 / 479560 转塔 / 预热门 / 479B50 候选求值**照常**（与原版同拍）。
    /// 所有既有调用点恒 `false` → preview 逐字不变。
    pub fire_gate_closed: bool,
    /// `478A80` 首抽门用的 `v17 = A+968 + A+960 + A+564`（PI2001 = 0.05）。
    pub owner_rng_threshold_sum: f32,
}

/// `ProfileFireControl::tick` 的结果。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProfileTick {
    pub slot: usize,
    pub aim: [f32; 3],
    pub lead_time: f32,
    pub cooldown_before_decay: f32,
    pub cooldown_after_decay: f32,
    pub cooldown_after: f32,
    pub preheat_after: f32,
    pub preheat_gate_ready: bool,
    pub reloaded: bool,
    pub reload_block: Option<ReloadBlock>,
    /// 每管计时（长度 = `profile.barrel_count`）。
    pub timers_after: Vec<f32>,
    pub candidates: Vec<BarrelCandidate>,
    pub fuel_before: i64,
    pub fuel_after: i64,
    pub ammo_fuel_spent: i64,
    /// `v17 < 1.0` → 本武器的 `E+68/E+72` 依赖原版 RNG（docs/245 §3.4）。
    /// true 时所有候选的 `e68/e72` 是**确定性替代**（94.9% 的 else 分支）。
    pub rng_nondeterministic: bool,
    /// 本 tick 479560 炮塔转向结果（`+24==0` 的武器恒 `turned=false` 且两轴增量 0）。
    pub slew: TurretSlew,
    /// 转向后的炮塔 pose（`479B50` 实际用的那个；`turned=false` 时 = 输入值）。
    pub turret_after: FramePose,
    /// 转向后的各管 muzzle pose（长度 = `profile.barrel_count`）。
    pub muzzles_after: Vec<FramePose>,
}

/// 参数化普通武器火控状态（`weapon+324/+384/+388/+372` + 本次装备的 [`WeaponProfile`]）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProfileFireControl {
    pub slot: usize,
    pub profile: WeaponProfile,
    /// `weapon+324` 冷却。
    pub cooldown: f32,
    /// `weapon+384` 预热累计。
    pub preheat: f32,
    /// `weapon+388[i]` 每管计时（长度 = `profile.barrel_count`，初值 95000.0）。
    pub timers: Vec<f32>,
    /// `weapon+372..380` 最近一次 479090 写入的瞄准点。
    pub aim: [f32; 3],
    /// 确定性替代 RNG 的 12-bit 索引（原版 `ctx+508`；非原版序列）。
    pub rng_index: u16,
    /// 已求值候选数（诊断；非原版计数）。
    pub candidates_seen: u64,
    /// `479560` 两轴累积角：`weapon+16`（水平/yaw）与 `weapon+20`（垂直/pitch）。
    /// 仅当 `profile.turret_yaw_rate`/`turret_pitch_rate` 非零时被使用（WE670 槽0：45°/165°）。
    pub yaw_accum: f32,
    pub pitch_accum: f32,
    /// 本 tick 479560 是否真正转动了炮塔（诊断/日志用；`+24==0` 的武器恒 false）。
    pub turret_turned: bool,
}

impl ProfileFireControl {
    /// 按 profile 构造（`+324=0`、`+384=0`、`+388[i]=95000.0`）。
    pub(crate) fn from_profile(slot: usize, profile: WeaponProfile) -> Self {
        let n = profile.barrel_count;
        Self {
            slot,
            profile,
            cooldown: 0.0,
            preheat: 0.0,
            timers: vec![WE200_TIMER_IDLE; n],
            aim: [0.0; 3],
            rng_index: 0,
            candidates_seen: 0,
            yaw_accum: 0.0,
            pitch_accum: 0.0,
            turret_turned: false,
        }
    }

    pub(crate) fn class_passes(&self, selector: u16) -> bool {
        (class_selector_bit(selector) & self.profile.class_mask) != 0
    }

    /// `479560` 累积水平角（`weapon+16`；弧度，绕 up 右旋为正）——docs/247 只读访问器。
    ///
    /// 与 [`Self::turret_pitch_rad`] 一起构成「画面里炮塔该转到哪」的唯一真值来源：本子集的
    /// 火控已经把该角**整体**作用到本 tick 的 muzzle 位姿（`slew_turret_479560` 末尾），
    /// 所以 FX 锚点/射击判定早就用的是转向后位置；这两个访问器供**渲染层**把同样的角施加到
    /// 真实炮塔子网格上（此前 3D 画面里炮塔网格恒为未旋转姿态）。
    pub(crate) fn turret_yaw_rad(&self) -> f32 {
        self.yaw_accum
    }

    /// `479560` 累积垂直角（`weapon+20`；弧度，抬头为正）——docs/247 只读访问器。
    pub(crate) fn turret_pitch_rad(&self) -> f32 {
        self.pitch_accum
    }

    /// 本帧炮塔旋转矩阵（`Ry(yaw)·Rx(pitch)`，行主序/行向量；docs/247）。两轴恒为 0（`+24==0`
    /// 的武器，如 MU101 的 WE200/WE202 四槽）时返回单位阵 → 渲染层走「不做覆盖」的原路径。
    pub(crate) fn turret_rotation(&self) -> [f32; 16] {
        turret_rotation_matrix(self.yaw_accum, self.pitch_accum)
    }

    /// 炮塔是否真的需要画面覆盖（两轴都接近 0 → false；`+24==0` 的武器恒 false）。
    pub(crate) fn turret_pose_visible(&self) -> bool {
        self.yaw_accum.abs() > 1e-5 || self.pitch_accum.abs() > 1e-5
    }

    /// 每 tick 合并模型（与 [`WeaponFireControl::tick`] 逐条同构；参数全部来自 profile）：
    /// 478690 入口冷却递减 → 479090 提前量（`+188=0 && +184≥1e-4` → 10 次二分）→ 479560
    /// （`+24=0` 立即返回，WE670 槽0 表值 `#301=45°` 的落点未闭合，本子集不转炮塔）→
    /// 预热门 → 冷却/掩码/管数门 → `timer[i] = i·stagger` → 计时环 → 479B50 → 478A80。
    pub(crate) fn tick(&mut self, inp: &ProfileTickInputs, dt: f32) -> ProfileTick {
        let cooldown_before_decay = self.cooldown;
        self.cooldown = WeaponFireControl::decay_cooldown(self.cooldown, dt);
        let cooldown_after_decay = self.cooldown;

        // 479090 瞄准点（P L83179–83212）：`+188>eps || +184<eps` 进非二分分支。
        //   `+184≥eps`（导弹/极慢弹）→ aim = target.pos；
        //   `+184<eps`（WE400 零弹速）→ aim = target.pos + (+216×0.5×target.speed)×target.forward。
        // 只有 `+188≤eps && +184≥eps`（WE670/WE100/WE810 普通高速弹）才走 10 次二分。
        // 旧实现对零弹速错误地进入 solve_lead_aim(speed=0)；这里按伪 C 显式补零速支，
        // 既有高速弹 profile 的条件与结果逐位不变。
        let (aim, lead_time) = if self.profile.missile_like
            || self.profile.turn_rate > WE200_EPS
            || self.profile.bullet_speed < WE200_EPS
        {
            if self.profile.bullet_speed >= WE200_EPS {
                // 非提前量分支（WE202/WV 类）：按 target.pos 直瞄并记录。
                (inp.target.pos, 0.0)
            } else {
                // 零速支简单提前（P L83201–83210）：v13 = +216×0.5×target.speed。
                let lead = self.profile.lead_max * 0.5 * inp.target.speed;
                (
                    [
                        inp.target.pos[0] + inp.target.forward[0] * lead,
                        inp.target.pos[1] + inp.target.forward[1] * lead,
                        inp.target.pos[2] + inp.target.forward[2] * lead,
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
                self.profile.bullet_speed,
                self.profile.lead_max,
            )
        };
        self.aim = aim;

        // ---- 479560 炮塔/枪口转向（docs/245）----
        // MU101 四槽 `+24=0` → `slew_turret_479560` 立即返回、**pose 一位都不改**（旧路线零侵入）；
        // WE670 槽0 `+24=45°` → 按 45°/s（yaw）/165°/s（pitch）转向 aim，限位 ±60°/±10°。
        let mut turret = inp.turret;
        let mut muzzles: Vec<FramePose> = inp.muzzles.clone();
        let slew = slew_turret_479560(
            &mut turret,
            &mut muzzles,
            aim,
            self.profile.turret_rate,
            self.profile.turret_yaw_limit,
            self.profile.turret_pitch_hi,
            self.profile.turret_pitch_lo,
            &mut self.yaw_accum,
            &mut self.pitch_accum,
            dt,
        );
        self.turret_turned = slew.turned;
        // 用转向后的 pose 求候选（原版 479560 写在帧系统里，479B50 随后读到的就是转向后的矩阵）。
        let inp_turned = ProfileTickInputs {
            turret,
            muzzles,
            ..inp.clone()
        };
        let inp = &inp_turned;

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
                } else if self.profile.barrel_count == 0 {
                    reload_block = Some(ReloadBlock::BarrelCount);
                } else {
                    // `timer[i] = (stagger >= 1e-4) ? i·stagger : 0`；WE670 `+52=0` → 三管同帧齐装。
                    for i in 0..self.profile.barrel_count {
                        self.timers[i] = if self.profile.stagger >= WE200_EPS {
                            (i as f32) * self.profile.stagger
                        } else {
                            0.0
                        };
                    }
                    reloaded = true;
                }
            }
        }

        let mut candidates: Vec<BarrelCandidate> = Vec::new();
        let fuel_before = inp.fuel;
        let mut fuel = inp.fuel;
        let mut ammo_fuel_spent: i64 = 0;
        for i in 0..self.profile.barrel_count {
            if self.timers[i] < WE200_TIMER_DECREMENT_LIMIT {
                self.timers[i] -= dt;
            }
            if self.timers[i] < WE200_EPS {
                // 先写哨兵 95000.0（ASM 0x0047952E），再调 479B50。
                self.timers[i] = WE200_TIMER_IDLE;
                let mut cand = self.evaluate_candidate(inp, i, cooldown_after_decay);
                cand.fuel_before = fuel;
                cand.fuel_after = fuel;
                if cand.would_fire {
                    if fuel < self.profile.fuel_cost {
                        cand.fire_reject = Some(FireReject::InsufficientFuel);
                    } else if inp.fire_gate_closed {
                        // docs/258：火控门关 → 不提交 478A80 的发弹（不扣燃料/不写冷却/不生成弹体）。
                        cand.fire_reject = Some(FireReject::FireGate);
                    } else {
                        // 478A80：扣 `+180` 燃料、写 `+324=+168` 冷却、生成弹体。
                        fuel -= self.profile.fuel_cost;
                        ammo_fuel_spent += self.profile.fuel_cost;
                        cand.fired = true;
                        self.cooldown = self.profile.cooldown;
                    }
                    cand.fuel_after = fuel;
                }
                candidates.push(cand);
            }
        }

        let rng_nondeterministic = inp.owner_rng_threshold_sum < 1.0;
        ProfileTick {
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
            timers_after: self.timers.clone(),
            candidates,
            fuel_before,
            fuel_after: fuel,
            ammo_fuel_spent,
            rng_nondeterministic,
            slew,
            turret_after: inp.turret,
            muzzles_after: inp.muzzles.clone(),
        }
    }

    /// 479B50 一次候选（第 `barrel` 管）；与 WE200 同序：外层门 → 射程门（**炮塔帧**到目标）→
    /// 角度门（**该管 muzzle 帧**前向与 `normalize(aim−muzzlePos)` 的夹角度 ≤ `+152`）。
    fn evaluate_candidate(
        &mut self,
        inp: &ProfileTickInputs,
        barrel: usize,
        cooldown_at_eval: f32,
    ) -> BarrelCandidate {
        let muzzle = inp
            .muzzles
            .get(barrel)
            .copied()
            .or_else(|| inp.muzzles.first().copied())
            .unwrap_or(FramePose { pos: inp.turret.pos, forward: inp.turret.forward, up: inp.turret.up });
        let range = dist3(inp.turret.pos, inp.target.pos);
        let dir_raw = normalize3(sub3(self.aim, muzzle.pos));
        let dot = dot3(muzzle.forward, dir_raw);
        let theta_rad = dot.clamp(-1.0, 1.0).acos();

        // 散布：原版 `479B50` 仍消耗两次 `ctx+508` 自增 + `ctx+504[byte]`；WE670 `+156=3°`。
        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        self.rng_index = (self.rng_index.wrapping_add(1)) & 0x0FFF;
        let byte = WeaponFireControl::substitute_rng_byte(self.rng_index);
        let s = WeaponFireControl::spread_angle_for_byte(byte, self.profile.spread_rad);
        let d1 = rotate_about_axis(dir_raw, muzzle.up, s);
        let right = normalize3(cross3(d1, muzzle.up));
        let fire_dir = normalize3(rotate_about_axis(d1, right, s));

        // 478A80 首抽门：v17 = A+968 + A+960 + A+564。v17 ≥ 1.0 → 必然 else（E+68=E+72=1）。
        let rng_flags_certain = inp.owner_rng_threshold_sum >= 1.0;
        let (e68, e72) = (1, 1);

        // ---- 479B50 外层门（docs/277 §1.1，asm 0x479B7E..0x479BAF）----
        // 活着（Rust `target_1192_positive=true` = 原版 `1192<=0`）→ 放行；
        // 死了才只有 owner_type ∈ {0x1001,0x1005} 或 special_weapon64 进得去。
        let outer_ok = inp.target.target_1192_positive
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1001
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1005
            || inp.special_weapon64;
        let range_ok = range <= self.profile.max_range && range >= self.profile.min_range;
        let angle_ok = theta_rad <= self.profile.tolerance_rad;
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
            tolerance_rad: self.profile.tolerance_rad,
            tolerance_deg: self.profile.tolerance_rad * 180.0 / PI,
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
            rng_substituted: !rng_flags_certain,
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

        // ---- 479B50 外层门（docs/277 §1.1，asm 0x479B7E..0x479BAF）----
        // 活着（Rust `target_1192_positive=true` = 原版 `1192<=0`）→ 放行；
        // 死了才只有 owner_type ∈ {0x1001,0x1005} 或 special_weapon64 进得去。
        let outer_ok = inp.target.target_1192_positive
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1001
            || inp.owner_type == OUTER_GATE_DEAD_TARGET_EXEMPT_1005
            || inp.special_weapon64;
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
            rng_substituted: false,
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

    /// WE670 的直线夹具输入（炮塔/3 管都在原点朝 +Z、上 +Y；目标在 `target_pos`）。
    fn we670_inputs(target_pos: [f32; 3], speed: f32) -> ProfileTickInputs {
        ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]); 3],
            target: WeaponTarget {
                pos: target_pos,
                speed,
                forward: [1.0, 0.0, 0.0],
                class_selector: 2, // CL02（MU101 真值）
                target_1192_positive: true,
            },
            owner_type: OWNER_TYPE_MU201, // docs/277 §1.3：MU201 = PI2001 → 0x2001（不是 0x2107）
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel: 30000,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 0.05, // PI2001 真值 v17
        }
    }

    /// docs/245：WE670 profile 逐字段等于真实 `Wepon1.idx` 表值（不是"看起来差不多"）。
    #[test]
    fn we670_profile_matches_real_table() {
        assert_eq!(WE670.code, 0x0670, "#1 类型字");
        assert_eq!(WE670.barrel_count, 3, "#309 管数");
        assert_eq!(WE670.stagger, 0.0, "#306→+52=0 → 三管同帧齐射");
        assert_eq!(WE670.cooldown, 2.0, "#13 冷却");
        assert_eq!(WE670.power, 500.0, "#14 威力");
        assert_eq!(WE670.fuel_cost, 5, "#16 每发燃料");
        assert_eq!(WE670.bullet_speed, 1500.0, "#17 弹速");
        assert_eq!(WE670.lead_max, 8.0, "#19 提前量上界");
        assert!((WE670.tolerance_rad.to_degrees() - 3.0).abs() < 1e-4, "#10 容差 3°");
        assert!((WE670.spread_rad.to_degrees() - 3.0).abs() < 1e-4, "#30 散布 3°");
        assert_eq!(WE670.min_range, 1000.0, "#12 最小射程");
        assert_eq!(WE670.max_range, 4000.0, "#11 最大射程");
        assert_eq!(WE670.class_mask, 0x0F, "#100..#103 = CL11/12/02/01 → 0x0F");
        assert_eq!(WE670.turn_rate, 0.0, "#18=0 普通弹道（非导弹分支）");
        assert!(!WE670.missile_like);
        // #301..#304 = 45/165/60/10（度）× 0.017453292
        assert!((WE670.turret_rate - 45.0_f32.to_radians()).abs() < 1e-5, "#301→+24 两轴速率");
        assert!((WE670.turret_yaw_limit - 165.0_f32.to_radians()).abs() < 1e-5, "#302→+28 水平限位");
        assert!((WE670.turret_pitch_hi - 60.0_f32.to_radians()).abs() < 1e-5, "#304→+32 垂直上限");
        assert!((WE670.turret_pitch_lo + 10.0_f32.to_radians()).abs() < 1e-5, "#303→+36 垂直下限");
    }

    /// docs/245：MU101 的 `CL02` 必须在 WE670 掩码内；且不得混进 WE200 的 0x1C（旧行为不变）。
    #[test]
    fn we670_class_mask_accepts_mu101_cl02() {
        assert_eq!(class_selector_for_code("CL02"), Some(2), "CL02 → 选择表索引 2");
        assert_eq!(class_selector_bit(2), 2, "索引 2 → 位值 2");
        assert_ne!(class_selector_bit(2) & WE670.class_mask, 0, "2 & 0x0F 必须非 0");
        assert_eq!(class_selector_bit(2) & WE200_CLASS_MASK, 0, "CL02 不在 WE200 掩码里");
    }

    /// docs/245：**速率 0 → `479560` 立即 return，pose 一位都不改**（旧路线零侵入的核证）。
    #[test]
    fn slew_returns_untouched_when_rate_is_zero() {
        let mut turret = pose([1.0, 2.0, 3.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let mut muzzles = vec![pose([1.0, 3.0, 4.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])];
        let before = (turret, muzzles.clone());
        let mut yaw = 0.0_f32;
        let mut pitch = 0.0_f32;
        let r = slew_turret_479560(
            &mut turret,
            &mut muzzles,
            [100.0, 2.0, 3.0],
            0.0,
            165.0_f32.to_radians(),
            60.0_f32.to_radians(),
            -10.0_f32.to_radians(),
            &mut yaw,
            &mut pitch,
            1.0 / 60.0,
        );
        assert!(!r.turned, "速率 0 → 不转");
        assert_eq!((turret, muzzles), before, "速率 0 时 pose 必须一位都不改");
        assert_eq!((yaw, pitch), (0.0, 0.0));
    }

    /// docs/245：`+24=45°/s` → 首帧只转 `45°/s × dt`，累积足够帧后指向目标（整体旋转）。
    #[test]
    fn slew_rate_limits_first_frame_and_accumulates() {
        let mut turret = pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let mut muzzles = vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])];
        let mut yaw = 0.0_f32;
        let mut pitch = 0.0_f32;
        let dt = 1.0 / 60.0;
        let r = slew_turret_479560(
            &mut turret,
            &mut muzzles,
            [100.0, 0.0, 0.0],
            WE670.turret_rate,
            WE670.turret_yaw_limit,
            WE670.turret_pitch_hi,
            WE670.turret_pitch_lo,
            &mut yaw,
            &mut pitch,
            dt,
        );
        assert!(r.turned);
        assert!(r.yaw_rate_limited, "首帧 90° 需求 > 45°/s×dt → 必须被速率截断");
        let cap = WE670.turret_rate * dt;
        assert!((yaw - cap).abs() < 1e-5, "首帧只转 {cap}，实际 {yaw}");
        for _ in 0..200 {
            let mut t2 = pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
            let mut m2 = vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])];
            slew_turret_479560(
                &mut t2,
                &mut m2,
                [100.0, 0.0, 0.0],
                WE670.turret_rate,
                WE670.turret_yaw_limit,
                WE670.turret_pitch_hi,
                WE670.turret_pitch_lo,
                &mut yaw,
                &mut pitch,
                dt,
            );
        }
        assert!(
            (yaw - std::f32::consts::FRAC_PI_2).abs() < 0.02,
            "累积 201 帧后应≈ +90°，实际 {}°",
            yaw.to_degrees()
        );
        // 累积角**整体**应用：这一帧用未旋转基算出，但结果必须指向 +X。
        let mut t3 = pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let mut m3 = vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])];
        slew_turret_479560(
            &mut t3,
            &mut m3,
            [100.0, 0.0, 0.0],
            WE670.turret_rate,
            WE670.turret_yaw_limit,
            WE670.turret_pitch_hi,
            WE670.turret_pitch_lo,
            &mut yaw,
            &mut pitch,
            dt,
        );
        assert!(t3.forward[0] > 0.99, "转向后 forward 应≈ +X，实际 {t3:?}");
        assert!(m3[0].forward[0] > 0.99, "枪口方向必须跟着转，实际 {m3:?}");
    }

    /// docs/245：垂直轴是**窗口** `[+36, +32]` —— 越窗不提交该轴，且**不回滚**已提交的水平轴。
    #[test]
    fn slew_pitch_window_blocks_without_rolling_back_yaw() {
        let mut turret = pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let mut muzzles = vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])];
        let mut yaw = 0.0_f32;
        let mut pitch = 0.0_f32;
        // `dt=2.0` → 速率允许 45°/s×2.0 = 90°（足够走到 90°），所以下方目标能被"走到"，
        // 此时越窗纯由**限位窗口**决定（若 dt 太小则先被速率截断到窗口内，测不出限位）。
        let r = slew_turret_479560(
            &mut turret,
            &mut muzzles,
            [0.0, -100.0, 0.001],
            WE670.turret_rate,
            WE670.turret_yaw_limit,
            WE670.turret_pitch_hi,
            WE670.turret_pitch_lo,
            &mut yaw,
            &mut pitch,
            2.0,
        );
        assert!(r.pitch_limit_blocked, "目标在正下方需 90°，超出窗口 [−10°,+60°] → pitch 必须被挡");
        assert!(pitch.abs() < 1e-6, "被挡的 pitch 不得累积，实际 {pitch}");
        assert!(
            r.yaw_accum.abs() < std::f32::consts::FRAC_PI_2,
            "yaw 不应被 pitch 失败连带回滚"
        );
    }

    /// docs/245：WE670 走**普通弹道**提前量分支（10 次二分），不是导弹分支；
    /// 且 MU101 移动时瞄准点必须前置。
    #[test]
    fn we670_uses_lead_bisection_not_missile_branch() {
        let mut fc = ProfileFireControl::from_profile(0, WE670);
        let inputs = we670_inputs([0.0, 0.0, 3000.0], 400.0);
        let t = fc.tick(&inputs, 1.0 / 60.0);
        assert!(t.lead_time > 0.0, "必须走提前量分支，实际 lead_time={}", t.lead_time);
        assert!(t.aim[0] > 1.0, "瞄准点必须沿前进方向前置（aim.x={}）", t.aim[0]);
        assert!(
            t.aim[0] < 400.0 * t.lead_time + 1e-3,
            "前置量不得超过 speed×lead_time"
        );
    }

    /// docs/245 §3.4：PI2001 `v17 = 0.05 < 1.0` → `E+68/E+72` 非确定；必须标 `rng_substituted`。
    #[test]
    fn we670_rng_flags_not_certain_for_pi2001() {
        let mut fc = ProfileFireControl::from_profile(0, WE670);
        let inputs = we670_inputs([0.0, 0.0, 2000.0], 0.0);
        let mut t = fc.tick(&inputs, 1.0 / 60.0);
        for _ in 0..40 {
            if !t.candidates.is_empty() {
                break;
            }
            t = fc.tick(&inputs, 1.0 / 60.0);
        }
        assert!(!t.candidates.is_empty(), "40 帧内应产生候选（预热 0.1s + 计时表）");
        assert!(t.rng_nondeterministic, "v17=0.05 < 1.0 → 必须标非确定");
        for c in &t.candidates {
            assert!(!c.rng_flags_certain, "不得声称 E+68/E+72 确定");
            assert!(c.rng_substituted, "必须是确定性替代并标记出来");
            assert_eq!((c.e68, c.e72), (1, 1), "替代取 94.9% 的 else 分支");
        }
    }

    /// docs/245：3 管**同帧**齐射（`+52=0`）、每管扣 5 燃料、成功后冷却 **2.0s**。
    #[test]
    fn we670_fires_three_barrels_same_frame_and_cools_down_2s() {
        let mut fc = ProfileFireControl::from_profile(0, WE670);
        let inputs = we670_inputs([0.0, 0.0, 2000.0], 0.0);
        let mut fired_barrels: Vec<usize> = Vec::new();
        let mut cool = 0.0_f32;
        let mut fuel_used = 0i64;
        for _ in 0..120 {
            let t = fc.tick(&inputs, 1.0 / 60.0);
            let fired: Vec<&BarrelCandidate> = t.candidates.iter().filter(|c| c.fired).collect();
            if !fired.is_empty() {
                for c in &fired {
                    fired_barrels.push(c.barrel);
                    fuel_used += c.fuel_before - c.fuel_after;
                }
                cool = t.cooldown_after;
                break;
            }
        }
        assert_eq!(fired_barrels, vec![0, 1, 2], "三管必须**同帧**齐发（+52=0）");
        assert_eq!(fuel_used, 15, "3 管 × 5 燃料 = 15");
        assert!((cool - 2.0).abs() < 1e-5, "成功齐射后冷却 2.0s，实际 {cool}");
        let inputs2 = ProfileTickInputs { fuel: 29985, ..we670_inputs([0.0, 0.0, 2000.0], 0.0) };
        for _ in 0..60 {
            let t = fc.tick(&inputs2, 1.0 / 60.0);
            assert!(!t.candidates.iter().any(|c| c.fired), "冷却 2.0s 内不得再发弹");
        }
    }

    /// docs/245：真实起手距离 19043.37 > `max_range=4000` → **一开始不能开火**（射程门拒）。
    #[test]
    fn we670_out_of_range_at_19043_refuses_to_fire() {
        let mut fc = ProfileFireControl::from_profile(0, WE670);
        let inputs = we670_inputs([0.0, 0.0, 19043.37], 0.0);
        let mut saw_candidate = false;
        for _ in 0..60 {
            let t = fc.tick(&inputs, 1.0 / 60.0);
            for c in &t.candidates {
                saw_candidate = true;
                assert!(!c.would_fire, "19043 > 4000 绝不能 would_fire");
                assert!(!c.fired);
                assert_eq!(c.reject, Some(RejectReason::Range), "必须是射程门拒");
            }
        }
        assert!(saw_candidate, "60 帧内应至少求值到候选（预热 0.1s）");
    }

    /// docs/277 §1.1：`ProfileFireControl`（WE670 / MU201）外层门极性同原版 479B50。
    /// 活目标任何 owner_type 都放行；死目标只有 0x1001/0x1005/special 放行，普通 owner 被拒。
    #[test]
    fn we670_outer_gate_polarity_matches_original_479b50() {
        // 夹具真值：WE670 owner = MU201 = PI2001 → unit+432 = 0x2001（不是 UN 码 0x2107）。
        let base = we670_inputs([0.0, 0.0, 2000.0], 0.0);
        assert_eq!(base.owner_type, 0x2001, "docs/277 §1.3：MU201 = PI2001 → 0x2001");
        // 活目标：任意 owner_type（含 0x1001/0x1005）+ 任意 special → 过外层门并 would_fire。
        for owner_type in [OWNER_TYPE_MU201, 0x1001, 0x1005, OWNER_TYPE_MU101, 0xFFFF] {
            for special in [false, true] {
                let mut fc = ProfileFireControl::from_profile(0, WE670);
                fc.preheat = 0.099;
                let mut inp = we670_inputs([0.0, 0.0, 2000.0], 0.0);
                inp.owner_type = owner_type;
                inp.special_weapon64 = special;
                assert!(inp.target.target_1192_positive, "夹具：目标活着");
                let t = fc.tick(&inp, DT);
                assert!(!t.candidates.is_empty(), "owner={owner_type:#06x} special={special}");
                assert!(
                    t.candidates.iter().all(|c| c.reject == None && c.would_fire),
                    "活目标 + owner={owner_type:#06x} special={special} 应过外层门"
                );
            }
        }
        // 死目标：普通 owner_type → OuterGate；0x1001 / 0x1005 / special → 放行（射程内 → would_fire）。
        for (owner_type, special, expect_pass) in [
            (OWNER_TYPE_MU201, false, false),
            (OWNER_TYPE_MU101, false, false),
            (0x1000, false, false),
            (0x1001, false, true),
            (0x1005, false, true),
            (OWNER_TYPE_MU201, true, true),
        ] {
            let mut fc = ProfileFireControl::from_profile(0, WE670);
            fc.preheat = 0.099;
            let mut inp = we670_inputs([0.0, 0.0, 2000.0], 0.0);
            inp.target.target_1192_positive = false;
            inp.owner_type = owner_type;
            inp.special_weapon64 = special;
            let t = fc.tick(&inp, DT);
            assert!(!t.candidates.is_empty(), "owner={owner_type:#06x} special={special}");
            for c in &t.candidates {
                if expect_pass {
                    assert_eq!(
                        c.reject, None,
                        "死目标 + owner={owner_type:#06x} special={special} 应过外层门"
                    );
                    assert!(c.would_fire);
                } else {
                    assert_eq!(
                        c.reject,
                        Some(RejectReason::OuterGate),
                        "死目标 + 普通 owner={owner_type:#06x} 必须被外层门拒"
                    );
                    assert!(!c.would_fire);
                }
            }
        }
    }

    /// docs/245：`4751E0` 对 MU101（PI1002 受方）必须是 **345**。
    #[test]
    fn we670_damage_vs_mu101_is_345() {
        use super::super::weapon_shot::{
            damage_4751e0_int, raw_4751e0_with, v53_coeff, We200SourceCoeffs, We200TargetCoeffs,
        };
        let src = We200SourceCoeffs {
            sp_ratio_a564: 0.0, // PI2001 #4
            a960: 0.05,         // 机师 #5
            a964: 0.50,         // 机师 #6
            a968: 0.0,          // 机师 #7
            attack_a988: 0.50,  // 机师 #13
        };
        let tgt = We200TargetCoeffs {
            sp_ratio_t564: 1.0, // PI1002
            armor_t948: 100,
            defense_t980: 0.10,
            t952: 1.0,
        };
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → 恒 1.0");
        let raw = raw_4751e0_with(1, 1, WE670.power, &src, &tgt, v53);
        assert!((raw - 345.0).abs() < 1e-3, "raw 应 = 345.000，实际 {raw}");
        assert_eq!(damage_4751e0_int(raw), 345, "整数化后 = 345");
    }

    /// docs/245：`E+68 == 0` → `raw *= 0.1` → **34**/发（不是 345）。
    #[test]
    fn we670_damage_with_e68_zero_is_34() {
        use super::super::weapon_shot::{
            damage_4751e0_int, raw_4751e0_with, v53_coeff, We200SourceCoeffs, We200TargetCoeffs,
        };
        let src = We200SourceCoeffs {
            sp_ratio_a564: 0.0,
            a960: 0.05,
            a964: 0.50,
            a968: 0.0,
            attack_a988: 0.50,
        };
        let tgt = We200TargetCoeffs {
            sp_ratio_t564: 1.0,
            armor_t948: 100,
            defense_t980: 0.10,
            t952: 1.0,
        };
        let v53 = v53_coeff(1.0, tgt.t952, None).unwrap();
        let raw = raw_4751e0_with(0, 1, WE670.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw), 34, "E+68=0 → raw×0.1 → 34");
    }

    /// docs/245：MU101 HP 5000 / 345 = **15 发**击毁（14 发余 170）。
    #[test]
    fn we670_kill_count_vs_mu101_is_15() {
        let (hp, dmg) = (5000i64, 345i64);
        assert_eq!((hp + dmg - 1) / dmg, 15, "ceil(5000/345) = 15");
        assert_eq!(dmg * 14, 4830);
        assert!(hp - dmg * 14 > 0, "14 发后仍有余血 170");
        assert!(hp - dmg * 15 <= 0, "15 发归零");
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
            owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002（不是 0x1000）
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

    /// docs/277 §1.3/§1.1：owner_type 常量与 479B50 豁免码真值（pilot id 数字，不是 UN 类型码）。
    #[test]
    fn owner_type_constants_match_docs277_truth() {
        assert_eq!(OWNER_TYPE_MU101, 0x1002, "MU101 = PI1002 → unit+432 = 0x1002（不是 0x1000）");
        assert_eq!(OWNER_TYPE_MU201, 0x2001, "MU201 = PI2001 → unit+432 = 0x2001（不是 0x2107/0x2000）");
        assert_eq!(OUTER_GATE_DEAD_TARGET_EXEMPT_1001, 0x1001, "原版 cmp ax,0x1001 → 死目标豁免");
        assert_eq!(OUTER_GATE_DEAD_TARGET_EXEMPT_1005, 0x1005, "原版 cmp ax,0x1005 → 死目标豁免");
        // 夹具真值：WE670 owner = MU201；WE200 owner = MU101。
        assert_eq!(we670_inputs([0.0, 0.0, 2000.0], 0.0).owner_type, 0x2001);
        assert_eq!(straight_inputs([0.0, 0.0, 1000.0]).owner_type, 0x1002);
    }

    /// docs/277 §1.1（原版 asm `0x479B7E..0x479BAF`）：`target+1192<=0`（活着）**或**
    /// `owner_type∈{0x1001,0x1005}` **或** `weapon+64==ctx+24` → 开火体；否则 ret。
    /// 本测试钉“死目标”一侧的豁免：死目标 + 0x1001 / 0x1005 / special_weapon64 都过外层门。
    /// （旧版把这三者钉成 `OuterGate`，是 docs/230 的反极性误读；docs/277 §1.1 已更正。）
    #[test]
    fn outer_gate_dead_target_exempts_owner_0x1001_0x1005_and_special() {
        for (owner_type, special) in [
            (OUTER_GATE_DEAD_TARGET_EXEMPT_1001, false),
            (OUTER_GATE_DEAD_TARGET_EXEMPT_1005, false),
            (OWNER_TYPE_MU101, true),
        ] {
            let mut fc = WeaponFireControl::we200();
            fc.preheat = 0.099;
            let mut inp = straight_inputs([0.0, 0.0, 100.0]); // 射程外（WE200 [300,3500]）
            inp.target.target_1192_positive = false; // 目标已死
            inp.owner_type = owner_type;
            inp.special_weapon64 = special;
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates.len(), 1);
            assert_eq!(
                t.candidates[0].reject,
                Some(RejectReason::Range),
                "死目标 + owner_type={owner_type:#06x} special={special} 应过外层门（放行），停在射程门"
            );
            assert!(!t.candidates[0].would_fire);
            assert_eq!(fc.cooldown, 0.0, "射程门拒不得写冷却");
        }
    }

    /// docs/277 §1.1：原版对**活着**目标（`target+1192<=0`；Rust `target_1192_positive=true`）
    /// 不设 owner_type 门 —— 活着谁都能打。任意 owner_type（含 0x1001/0x1005）与
    /// special_weapon64 在活目标下都过外层门 → 射程内/角度对齐时直接 would_fire。
    #[test]
    fn outer_gate_alive_target_passes_for_any_owner_type() {
        for owner_type in [
            0x1001u16, 0x1005, OWNER_TYPE_MU101, 0x1000, 0x1004, 0x1500, OWNER_TYPE_MU201, 0xFFFF,
        ] {
            for special in [false, true] {
                let mut fc = WeaponFireControl::we200();
                fc.preheat = 0.099;
                let mut inp = straight_inputs([0.0, 0.0, 1000.0]);
                inp.owner_type = owner_type;
                inp.special_weapon64 = special;
                assert!(inp.target.target_1192_positive, "夹具：目标活着");
                let t = fc.tick(&inp, DT);
                assert_eq!(t.candidates.len(), 1);
                assert_eq!(
                    t.candidates[0].reject, None,
                    "活目标 + owner_type={owner_type:#06x} special={special} 不得被外层门拒"
                );
                assert!(t.candidates[0].would_fire, "活目标应过外层门并 would_fire");
            }
        }
    }

    /// docs/277 §1.1：死目标（`target_1192_positive=false` = 原版 `target+1192>0`）+
    /// 非豁免 owner_type（不是 0x1001/0x1005）且 special_weapon64=false → 外层门拒
    /// `RejectReason::OuterGate`（先于射程门），候选照常计数、不写冷却。
    #[test]
    fn outer_gate_dead_target_with_ordinary_owner_type_is_rejected() {
        for owner_type in [OWNER_TYPE_MU101, 0x1000, 0x1004, 0x1500, OWNER_TYPE_MU201, 0xFFFF] {
            let mut fc = WeaponFireControl::we200();
            fc.preheat = 0.099;
            let mut inp = straight_inputs([0.0, 0.0, 1000.0]); // 射程内 + 角度对齐：只可能被外层门拒
            inp.target.target_1192_positive = false;
            inp.owner_type = owner_type;
            assert!(!inp.special_weapon64);
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates.len(), 1, "owner_type={owner_type:#06x}");
            assert_eq!(
                t.candidates[0].reject,
                Some(RejectReason::OuterGate),
                "死目标 + 普通 owner_type={owner_type:#06x} 必须被外层门拒"
            );
            assert!(!t.candidates[0].would_fire, "owner_type={owner_type:#06x}");
            assert_eq!(fc.cooldown, 0.0, "外层门拒不得写冷却");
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
            owner_type: OWNER_TYPE_MU101, // docs/277 §1.3：MU101 = PI1002 → 0x1002（不是 0x1000）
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

    /// docs/277 §1.1/§1.3：`We202FireControl`（MU101 槽3）外层门极性同原版 479B50；
    /// 夹具 owner 真值 = MU101 = PI1002 → unit+432 = 0x1002（不是 0x1000）。
    #[test]
    fn we202_outer_gate_polarity_matches_original_479b50() {
        let base = straight_inputs([0.0, 0.0, 3000.0]);
        assert_eq!(base.owner_type, 0x1002, "docs/277 §1.3：MU101 = PI1002 → 0x1002");
        // 活目标：任意 owner_type（含 0x1001/0x1005）+ 任意 special → 过外层门并 would_fire。
        for owner_type in [OWNER_TYPE_MU101, 0x1001, 0x1005, OWNER_TYPE_MU201, 0xFFFF] {
            for special in [false, true] {
                let mut fc = We202FireControl::we202();
                fc.preheat = 0.099;
                let mut inp = straight_inputs([0.0, 0.0, 3000.0]);
                inp.owner_type = owner_type;
                inp.special_weapon64 = special;
                assert!(inp.target.target_1192_positive, "夹具：目标活着");
                let t = fc.tick(&inp, DT);
                assert_eq!(t.candidates.len(), 1);
                assert_eq!(
                    t.candidates[0].reject, None,
                    "活目标 + owner={owner_type:#06x} special={special} 不得被外层门拒"
                );
                assert!(t.candidates[0].would_fire);
            }
        }
        // 死目标：普通 owner_type → OuterGate；0x1001 / 0x1005 / special → 放行（射程内 → would_fire）。
        for (owner_type, special, expect_pass) in [
            (OWNER_TYPE_MU101, false, false),
            (0x1000, false, false),
            (OWNER_TYPE_MU201, false, false),
            (0x1001, false, true),
            (0x1005, false, true),
            (OWNER_TYPE_MU101, true, true),
        ] {
            let mut fc = We202FireControl::we202();
            fc.preheat = 0.099;
            let mut inp = straight_inputs([0.0, 0.0, 3000.0]);
            inp.target.target_1192_positive = false;
            inp.owner_type = owner_type;
            inp.special_weapon64 = special;
            let t = fc.tick(&inp, DT);
            assert_eq!(t.candidates.len(), 1);
            if expect_pass {
                assert_eq!(
                    t.candidates[0].reject, None,
                    "死目标 + owner={owner_type:#06x} special={special} 应过外层门"
                );
                assert!(t.candidates[0].would_fire);
            } else {
                assert_eq!(
                    t.candidates[0].reject,
                    Some(RejectReason::OuterGate),
                    "死目标 + 普通 owner={owner_type:#06x} 必须被外层门拒"
                );
                assert!(!t.candidates[0].would_fire);
            }
        }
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

    // -----------------------------------------------------------------------
    // docs/248：MU201 槽3 WE672 真值（**只读常量 + gate 证明**；不接火控）
    // -----------------------------------------------------------------------

    /// docs/248：WE672 profile 逐字段等于真实 `Wepon1.idx` 表值（**没有一条是猜的**）。
    ///
    /// 每个断言都带来源键号，便于日后复核；任何一条改动都必须先推翻真表。
    #[test]
    fn we672_profile_matches_real_table() {
        assert_eq!(WE672.code, 0x0672, "#1 类型字（WE670 是 0x0670）");
        assert_eq!(WE672_TYPE_CODE_STR, "MS2E", "#2 类型码（MS = 导弹类）");
        assert_eq!(WE672_NAME, "反舰导弹", "#3 名称");
        assert_eq!(WE672_CATEGORY, "WC02", "#7 类别码");
        assert_eq!(WE672.barrel_count, 2, "#309 管数（槽3 = 2）");
        assert_eq!(WE672.stagger, 0.0, "槽3 #366=0 → 两管同帧齐发");
        assert_eq!(WE672.cooldown, 30.0, "#13 冷却 30s");
        assert_eq!(WE672.power, 3000.0, "#14 威力 3000");
        assert_eq!(WE672.fuel_cost, 1, "#16 每发燃料 1");
        assert_eq!(WE672.bullet_speed, 300.0, "#17 弹速 300");
        assert_eq!(WE672.lead_max, 20.0, "#19 提前量/寿命上界 20s");
        assert!(
            (WE672.tolerance_rad.to_degrees() - 50.0).abs() < 1e-3,
            "#10 容差 50°，实际 {}",
            WE672.tolerance_rad.to_degrees()
        );
        assert_eq!(WE672.spread_rad, 0.0, "#30 散布 0°（与 WE670 的 3° 不同）");
        assert_eq!(WE672.min_range, 2500.0, "#12 最小射程 2500");
        assert_eq!(WE672.max_range, 5000.0, "#11 最大射程 5000");
        // ⚠ 关键真值：mask = 4|8|1 = 0x0D（**不是** docs/245 §1.4 写的 0x07）
        assert_eq!(WE672.class_mask, 0x0D, "#100..#102 = CL11/CL12/CL01 → 0x0D");
        assert_ne!(WE672.class_mask, 0x07, "docs/245 §1.4 的 0x07 是错的（勘误见 docs/248）");
        // 导弹，不是普通弹道。
        assert!((WE672.turn_rate - 20.0_f32.to_radians()).abs() < 1e-5, "#18 转向 20°/s");
        assert!(WE672.missile_like, "#18 > 1e-4 → 走非提前量分支（导弹）");
        assert_ne!(WE672.missile_like, WE670.missile_like, "WE672 与 WE670 的分支不同");
        // 槽3 #301..#304 全 0 → 479560 入口即 return。
        assert_eq!(WE672.turret_rate, 0.0, "槽3 #301=0 → 479560 立即 return");
        assert_eq!(WE672.turret_yaw_limit, 0.0, "槽3 #302=0");
        assert_eq!(WE672.turret_pitch_hi, 0.0, "槽3 #304=0");
        assert_eq!(WE672.turret_pitch_lo, 0.0, "槽3 #303=0");
        assert_eq!(WE672_TURRET_FRAME, "ou36_Turret_04", "#360 炮塔帧");
        assert_eq!(WE672_MUZZLE_FRAMES, ["muzzle04_1", "muzzle04_2"], "#370/#371 muzzle 帧");
        assert_eq!(WE672_WEAPON_40, 0, "#305=OFF → +40=0（4847C0 路径）");
        assert_eq!(WE672_SLOT, 3, "槽号 3");
    }

    /// docs/248：`sub_431CB0` 的 `sscanf("%x")` 解析值 → `|=` 位落点，逐类码钉死。
    ///
    /// 这是 WE672 mask 的唯一合法推导路径（照 `sub_448990` L51511-51541 的 switch）：
    /// `CL11→0x11=17→4`、`CL12→0x12=18→8`、`CL01→0x01=1→1`。
    #[test]
    fn we672_class_mask_is_derived_from_sub_431cb0_hex_parse() {
        // CLxx 的两位十六进制解析（sub_431CB0：sscanf("%x", 去掉前两字符)）。
        let parse = |code: &str| u16::from_str_radix(&code[2..], 16).expect("CLxx 必须是十六进制");
        assert_eq!(parse("CL11"), 0x11, "CL11 → 0x11 = 17");
        assert_eq!(parse("CL12"), 0x12, "CL12 → 0x12 = 18");
        assert_eq!(parse("CL01"), 0x01, "CL01 → 0x01 = 1");
        assert_eq!(parse("CL02"), 0x02, "CL02 → 0x02 = 2（MU101）");
        // switch 落点（case 1/2/17/18/19）。
        let bit_of = |v: u16| match v {
            1 => 1u32,
            2 => 2,
            17 => 4,
            18 => 8,
            19 => 16,
            _ => 0,
        };
        let mask = bit_of(parse("CL11")) | bit_of(parse("CL12")) | bit_of(parse("CL01"));
        assert_eq!(mask, 0x0D, "4|8|1 = 0x0D");
        assert_eq!(mask, WE672_CLASS_MASK, "常量必须等于按真表推导出的 mask");
        // 与选择表索引/位值的一致性（class_selector_for_code 是另一条独立映射）。
        assert_eq!(class_selector_for_code("CL11"), Some(17));
        assert_eq!(class_selector_for_code("CL12"), Some(18));
        assert_eq!(class_selector_for_code("CL01"), Some(1));
        assert_eq!(class_selector_bit(17), 4);
        assert_eq!(class_selector_bit(18), 8);
        assert_eq!(class_selector_bit(1), 1);
    }

    /// docs/248：**MU101（CL02）被 WE672 的 class gate 拒绝** —— 机器证明，不是文字结论。
    ///
    /// 这就是槽3 不接火控的**唯一**原因：`479090` 第 4 道门恒假 → 永不出候选 → 接了也恒 0 发。
    #[test]
    fn we672_class_gate_rejects_mu101_cl02() {
        let (sel, bit, mask, pass) = we672_class_gate("CL02").expect("CL02 在映射表里");
        assert_eq!(sel, 2, "MU101 CL02 → 选择表索引 2");
        assert_eq!(bit, 2, "索引 2 → 位值 2");
        assert_eq!(mask, 0x0D, "WE672 mask");
        assert_eq!(bit & mask, 0, "2 & 0x0D 必须为 0 → 门恒假");
        assert!(!pass, "WE672 打不了 MU101（真表结论）");
        // 对照：WE670 的 0x0F 含 CL02 位 → 通过（这才是槽0 能还击的原因）。
        assert_ne!(class_selector_bit(2) & WE670.class_mask, 0, "WE670 0x0F 含 CL02");
        // 对照：WE672 能打的三个类（CL11/CL12/CL01）都要通过自证。
        for (code, want_bit) in [("CL11", 4u32), ("CL12", 8), ("CL01", 1)] {
            let (_, b, m, p) = we672_class_gate(code).expect("映射存在");
            assert_eq!(b, want_bit, "{code} 位值");
            assert_eq!(b & m, want_bit, "{code} 在 mask 内");
            assert!(p, "{code} 必须通过 WE672 gate");
        }
        // 不在映射表的类码不猜索引。
        assert_eq!(we672_class_gate("CL99"), None);
    }

    /// docs/248：WE672 若**假设**允许打 MU101，`4751E0` 的实算伤害 —— 明确标为**不可达假设值**。
    ///
    /// 用与 WE670 同一份 `raw_4751e0_with`（**不写死**）：攻方系数同 PI2001、受方同 PI1002，
    /// 只把 `W+172` 换成 WE672 的 3000 → `((0+1)×3000×0.50 − 20) × 1.5 = 2220`。
    ///
    /// **这个值永远不会出现**：class gate 在 479090 第 4 道门就把 MU101 拒了。
    /// 测试只证明「公式与参数对得上」，不证明「能打」。
    #[test]
    fn we672_hypothetical_damage_vs_mu101_is_2220_but_unreachable() {
        use super::super::weapon_shot::{
            damage_4751e0_int, raw_4751e0_with, v53_coeff, We200SourceCoeffs, We200TargetCoeffs,
        };
        // 先自证前提：gate 是拒的（否则这个「假设值」就没有「假设」二字的意义）。
        let (_, _, _, pass) = we672_class_gate("CL02").unwrap();
        assert!(!pass, "2220 之所以叫假设值，就是因为 gate 拒");

        let src = We200SourceCoeffs {
            sp_ratio_a564: 0.0, // PI2001 #4
            a960: 0.05,         // 机师 #5
            a964: 0.50,         // 机师 #6
            a968: 0.0,          // 机师 #7
            attack_a988: 0.50,  // 机师 #13
        };
        let tgt = We200TargetCoeffs {
            sp_ratio_t564: 1.0, // PI1002
            armor_t948: 100,
            defense_t980: 0.10,
            t952: 1.0,
        };
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → 恒 1.0");
        let raw = raw_4751e0_with(1, 1, WE672.power, &src, &tgt, v53);
        // ((0+1)*3000*0.50 - (1+1)*100*0.10) * (0.50+1) * 1.0 = (1500-20)*1.5 = 2220
        assert!((raw - 2220.0).abs() < 1e-2, "raw 应 = 2220.00，实际 {raw}");
        assert_eq!(damage_4751e0_int(raw), 2220, "整数化 = 2220");
        // 同一公式对 WE670 仍是 345（证明换的只是 W+172，不是公式）。
        let raw670 = raw_4751e0_with(1, 1, WE670.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw670), 345, "WE670 仍 345");
        // 若 MU101 真能挨这 2220：5000/2220 → 3 发（2 发 4440，余 560）。同样是**不可达**推演。
        assert_eq!((5000i64 + 2219) / 2220, 3, "ceil(5000/2220)=3（不可达推演）");
    }

    /// docs/248：槽3 `+24 = 0` → `slew_turret_479560` **立即 return、pose 一位都不改**。
    ///
    /// 与 MU101 四槽同一路径；这也是「多炮塔子树基础设施不落」的依据（覆盖永不可达）。
    #[test]
    fn we672_turret_slew_is_noop_because_rate_is_zero() {
        assert_eq!(WE672.turret_rate, 0.0, "槽3 #301=0");
        let mut turret = pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
        let mut muzzles = vec![
            pose([-31.302_96, -8.45, 24.242_21], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            pose([31.303, -8.45, 24.242_21], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ];
        let before = (turret, muzzles.clone());
        let mut yaw = 0.0_f32;
        let mut pitch = 0.0_f32;
        // 即使目标在正后方（需要 180° 转向），速率 0 也一动不动。
        let r = slew_turret_479560(
            &mut turret,
            &mut muzzles,
            [0.0, 0.0, -5000.0],
            WE672.turret_rate,
            WE672.turret_yaw_limit,
            WE672.turret_pitch_hi,
            WE672.turret_pitch_lo,
            &mut yaw,
            &mut pitch,
            1.0 / 60.0,
        );
        assert!(!r.turned, "速率 0 → turned=false");
        assert_eq!((turret, muzzles), before, "速率 0 时 pose 必须一位都不改");
        assert_eq!((yaw, pitch), (0.0, 0.0), "累积角恒 0");
    }

    /// docs/248：WE672 的 CEffect / SE 符号必须逐字等于真表，且**与 WE670 不同表**。
    #[test]
    fn we672_symbols_are_real_table_values_and_differ_from_we670() {
        assert_eq!(WE672_MUZZLE_CEFFECT, "SLG_EFFECT_MUZZLE_LargeBeam001", "#50");
        assert_eq!(WE672_HIT_CEFFECT, "SLG_EFFECT_HIT_LargeExplosion000", "#52");
        assert_eq!(WE672_FIRE_SE_SYMBOL, "SLGSE_fire14_", "#8 → SE#48 seb_0514.wav");
        assert_eq!(WE672_HIT_SE_SYMBOL, "SLGSE_hit03_", "#9 → SE#58 seb_0603.wav");
        assert_eq!(WE672_FLYING_SE_SYMBOL, "SLGSE_flying07_", "#213 → SE#33 seb_0307.wav");
        assert_eq!(WE672_NOZZLE_FRAME, "oe412_nozzle_01", "#211 nozzle 帧");
        assert_eq!(WE672_SECONDARY_COUNT, 1, "#199 二级数组 1 项");
        assert_eq!(WE672_BODY_MODELS, ["oe412A.mox", "oe412B.mox", "oe412C.mox"], "#4/#5/#6");
        // 与 WE670 **不是**同一张 FX 表（照抄 WE670 的符号会是 bug）。
        assert_ne!(WE672_MUZZLE_CEFFECT, WE670_MUZZLE_CEFFECT, "枪口表不同");
        assert_ne!(WE672_HIT_CEFFECT, WE670_HIT_CEFFECT, "命中表不同");
        assert_ne!(WE672_FIRE_SE_SYMBOL, WE670_FIRE_SE_SYMBOL, "开火 SE 不同");
        // 命中 SE 与 WE202 同一个 id 是**真值**，不是复制错误（两者 #9 都是 hit03）。
        assert_eq!(WE672_HIT_SE_SYMBOL, "SLGSE_hit03_");
    }

    /// docs/248：槽3 不参与火控 → `ProfileFireControl::from_profile(3, WE672)` 即使跑起来也
    /// 只会在 class gate 上被拒（**不是**「能发弹只是我们不接」）。
    ///
    /// 这条测试把「不接」的理由从文字变成可执行判据：用真实 profile 驱动 60 帧，
    /// 断言 `would_fire == 0`、`shots == 0`，且每个候选的 `reload_block == ClassMask`。
    #[test]
    fn we672_profile_would_be_class_blocked_even_if_driven() {
        let mut fc = ProfileFireControl::from_profile(WE672_SLOT, WE672);
        assert_eq!(fc.timers.len(), 2, "槽3 = 2 管");
        let inp = ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![
                pose([-31.302_96, -8.45, 24.242_21], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([31.303, -8.45, 24.242_21], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ],
            // MU101 在 3000 距离（在 WE672 的 [2500,5000] 射程内；**排除了射程门干扰**）。
            target: WeaponTarget {
                pos: [0.0, 0.0, 3000.0],
                speed: 0.0,
                forward: [1.0, 0.0, 0.0],
                class_selector: 2, // CL02（MU101 真值）
                target_1192_positive: true,
            },
            owner_type: OWNER_TYPE_MU201, // docs/277 §1.3：MU201 = PI2001 → 0x2001（不是 0x2107）
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel: 30000,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 0.05, // PI2001 v17
        };
        let mut class_blocked = 0u64;
        let mut candidates = 0usize;
        let mut fired = 0usize;
        for _ in 0..60 {
            let t = fc.tick(&inp, 1.0 / 60.0);
            if t.reload_block == Some(ReloadBlock::ClassMask) {
                class_blocked += 1;
            }
            candidates += t.candidates.len();
            fired += t.candidates.iter().filter(|c| c.fired).count();
        }
        assert!(class_blocked > 0, "必须观察到 ClassMask 阻塞（证明 gate 真的在拦）");
        assert_eq!(candidates, 0, "class gate 恒拒 → 永不出候选（射程内也一样）");
        assert_eq!(fired, 0, "永不发弹");
        // 反向对照：同一输入下 WE670（mask 0x0F）能通过 gate。
        assert!(ProfileFireControl::from_profile(0, WE670).class_passes(2), "WE670 通过 CL02");
        assert!(!fc.class_passes(2), "WE672 不通过 CL02");
    }

}

// ---------------------------------------------------------------------------
// docs/271：WE100 独立垂直切片（纯火控/实弹 + 真资产单测；不接默认局）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod we100_tests {
    use super::*;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// WE100 直线夹具：炮塔在原点朝 +Z；两枪口在局部 x=±8.7（夹具用 y=z=0，方向 +Z）；
    /// 目标 MU201 类码 CL11→选择表 17→位值 4，静止于 `target_pos`。
    fn we100_inputs(target_pos: [f32; 3], fuel: i64) -> ProfileTickInputs {
        ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![
                pose([-8.7, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([8.7, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ],
            target: WeaponTarget {
                pos: target_pos,
                speed: 0.0,
                forward: [1.0, 0.0, 0.0],
                class_selector: 17, // CL11（MU201 真值）→ 4，与 WE100 mask 0x1C 相交
                target_1192_positive: true,
            },
            // docs/277 §1.3：MU100 = PI1001 → unit+432 = 0x1001（不是 0x1000）。
            // 0x1001 是 479B50 外层门对**死目标**的豁免码（原版放行），不是拒绝名单。
            owner_type: 0x1001,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 1.50, // PI1001：a968 0 + a960 0.50 + A+564 1.0
        }
    }

    /// PI1001（MU100）攻击系数 / MU201 受方系数（docs/271 §3.3；零成长新档真值）。
    fn we100_mu201_coeffs() -> (
        super::super::weapon_shot::We200SourceCoeffs,
        super::super::weapon_shot::We200TargetCoeffs,
    ) {
        use super::super::weapon_shot::{We200SourceCoeffs, We200TargetCoeffs};
        (
            We200SourceCoeffs {
                sp_ratio_a564: 1.0, // PI1001 #4=100 → SP ratio 1.0
                a960: 0.50,         // PI1001 #5
                a964: 1.00,         // PI1001 #6（原值，不合并）
                a968: 0.0,          // PI1001 #7
                attack_a988: 0.25,  // PI1001 #13=0.50 × #6=0.50（零成长）
            },
            We200TargetCoeffs {
                sp_ratio_t564: 0.0, // MU201/PI2001 #4=0
                armor_t948: 0,      // MU201 #133=0
                defense_t980: 0.0,  // PI2001 #11=0
                t952: 1.0,          // MU201 #134=1.00
            },
        )
    }

    /// docs/271 §1.1/§1.2/§1.3/§1.4：WE100 profile 逐字段等于真实表值。
    ///
    /// `code=0x0100` 是 docs/271 §7.2 的未证推断，**故意不在此真值断言里**。
    #[test]
    fn we100_profile_matches_real_table() {
        assert_eq!(
            we100_inputs([0.0, 0.0, 1000.0], 1000).owner_type,
            0x1001,
            "docs/277 §1.3：MU100 = PI1001 → unit+432 = 0x1001（不是 0x1000）"
        );
        assert_eq!(WE100_SLOT, 0, "UN1001 槽0");
        assert_eq!(WE100.barrel_count, 2, "UN1001 槽0 #309=2 管");
        assert_eq!(WE100.stagger, 0.10, "UN1001 槽0 #306=100 → +52=0.10s 错峰");
        assert_eq!(WE100.cooldown, 0.20, "WE100 #13 冷却 0.20s");
        assert_eq!(WE100.power, 150.0, "WE100 #14 威力 150");
        assert_eq!(WE100.fuel_cost, 1, "WE100 #16 每发燃料 1");
        assert_eq!(WE100.bullet_speed, 2500.0, "WE100 #17 弹速 2500");
        assert_eq!(WE100.lead_max, 3.0, "WE100 #19 上界 3s");
        assert!((WE100.tolerance_rad.to_degrees() - 4.0).abs() < 1e-4, "WE100 #10 容差 4°");
        assert!((WE100.spread_rad.to_degrees() - 1.0).abs() < 1e-4, "WE100 #30 散布 1°");
        assert_eq!(WE100.min_range, 500.0, "WE100 #12 最小射程 500");
        assert_eq!(WE100.max_range, 2000.0, "WE100 #11 最大射程 2000");
        assert_eq!(WE100.class_mask, 0x1C, "WE100 #100..#102=CL11/12/13 → 0x1C");
        assert_eq!(WE100.turn_rate, 0.0, "WE100 #18=0 → 普通高速弹");
        assert!(!WE100.missile_like, "WE100 不是导弹分支");
        assert_eq!(WE100.turret_rate, 0.0, "UN1001 槽0 #301=0 → 479560 立即返回");
        assert_eq!(
            (WE100.turret_yaw_limit, WE100.turret_pitch_hi, WE100.turret_pitch_lo),
            (0.0, 0.0, 0.0),
            "UN1001 槽0 #302..#304 全 0"
        );
        assert_eq!(WE100_UNIT_SKELETON, "ou02A_frame.x", "UN1001 #20 骨架");
        assert_eq!(WE100_TURRET_FRAME, "ou02_Turret_01", "UN1001 槽0 炮塔帧");
        assert_eq!(WE100_MUZZLE_FRAMES, ["muzzle01_1", "muzzle01_2"], "UN1001 槽0 两管帧");

        assert_eq!(WE100.muzzle_ceffect, "SLG_EFFECT_MUZZLE_SmallShell000", "WE100 #50");
        assert_eq!(WE100.hit_ceffect, "SLG_EFFECT_HIT_SmallShell000", "WE100 #52");
        assert_eq!(WE100.fire_se, "SLGSE_fire03_", "WE100 #8");
        assert_eq!(WE100.hit_se, "SLGSE_hit06_", "WE100 #9");
        assert_eq!(WE100.muzzle_ceffect, WE100_MUZZLE_CEFFECT);
        assert_eq!(WE100.hit_ceffect, WE100_HIT_CEFFECT);
        assert_eq!(WE100.fire_se, WE100_FIRE_SE_SYMBOL);
        assert_eq!(WE100.hit_se, WE100_HIT_SE_SYMBOL);
        // docs/271 §1.4：两个 CEffect 与 WE200 逐字相同；命中 SE 是 WE100 自己的 hit06（不是 WE200 hit05）。
        assert_eq!(WE100_MUZZLE_CEFFECT, "SLG_EFFECT_MUZZLE_SmallShell000");
        assert_eq!(WE100.hit_ceffect, super::super::weapon_shot::WE200_EVENT_HIT_CEFFECT);
        assert_ne!(WE100.hit_se, super::super::weapon_shot::WE200_EVENT_HIT_SE);
    }

    /// docs/271 §1.3：真资产 `ou02A_frame.x` 必须能解析并含 `ou02_Turret_01` / `muzzle01_1,2`。
    #[test]
    fn real_ou02a_frame_x_has_we100_turret_and_two_muzzles() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let bytes = match assets.read_path(WE100_UNIT_SKELETON) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过真资产测试：读不到 {WE100_UNIT_SKELETON}：{e}");
                return;
            }
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou02A_frame.x 应能被 fmt-x 解析");
        let names: Vec<&str> = sk.names().collect();
        for required in [WE100_TURRET_FRAME, WE100_MUZZLE_FRAMES[0], WE100_MUZZLE_FRAMES[1]] {
            assert!(names.iter().any(|n| *n == required), "缺少帧 {required}：{names:?}");
        }
        let t = frame_pose(&sk.get(WE100_TURRET_FRAME).unwrap());
        let m1 = frame_pose(&sk.get(WE100_MUZZLE_FRAMES[0]).unwrap());
        let m2 = frame_pose(&sk.get(WE100_MUZZLE_FRAMES[1]).unwrap());
        // 实解真资产的局部帧矩阵（fmt-x 行向量约定）：炮塔 (0,-9.000006,4.76)；两枪口
        // (+8.690002,-9.000006,4.76) / (-8.710001,-9.000006,4.76) —— 相对炮塔 z=0、x≈±8.7。
        assert!(t.pos[0].abs() < 1e-4, "turret x={}", t.pos[0]);
        assert!((t.pos[1] + 9.0).abs() < 0.02, "turret y={}", t.pos[1]);
        assert!((t.pos[2] - 4.76).abs() < 0.02, "turret z={}", t.pos[2]);
        assert_eq!((t.forward, t.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
        for (name, m, expect_x) in [
            (WE100_MUZZLE_FRAMES[0], m1, 8.7_f32),
            (WE100_MUZZLE_FRAMES[1], m2, -8.7_f32),
        ] {
            assert!((m.pos[0] - expect_x).abs() < 0.02, "{name} x={}", m.pos[0]);
            assert!((m.pos[1] - t.pos[1]).abs() < 1e-4, "{name} y 应随炮塔：{:?}", m.pos);
            assert!((m.pos[2] - t.pos[2]).abs() < 1e-4, "{name} 相对炮塔 z=0：{:?}", m.pos);
            assert_eq!((m.forward, m.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), "{name} 无自带偏转");
        }
        assert!(m1.pos[0] > 0.0 && m2.pos[0] < 0.0, "两枪口分居炮塔两侧");
        eprintln!("[WE100-REAL-ASSET] turret={t:?} m1={m1:?} m2={m2:?}");
    }

    /// docs/271 §1.1/§1.2：WE100 两管错峰 0.10s、每发冷却写 0.20s、每管扣 1 燃料。
    ///
    /// 采用 1ms 步长量测；`479090` 在同一 tick 重装后立刻 `timer -= dt`，所以第二管实际
    /// 比第一管晚 `0.10s − dt`（99ms）——这是既有 tick 语义，不是把 0.10 改小。
    #[test]
    fn we100_two_barrels_are_staggered_0_10s_and_cooldown_0_20s() {
        let dt = 0.001_f32;
        let inputs = we100_inputs([0.0, 0.0, 1000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let mut fired: Vec<(usize, f32)> = Vec::new();
        let mut fuel_spent = 0i64;
        let mut elapsed = 0.0_f32;
        for _ in 0..650 {
            let t = fc.tick(&inputs, dt);
            elapsed += dt;
            assert!(!t.rng_nondeterministic, "PI1001 v17=1.50≥1.0 → E+68/E+72 确定");
            for c in t.candidates.iter().filter(|c| c.fired) {
                assert_eq!((c.e68, c.e72), (1, 1), "PI1001 必为 1/1");
                assert!(c.rng_flags_certain && !c.rng_substituted, "不得标成 RNG 替代");
                assert!((t.cooldown_after - WE100_COOLDOWN).abs() < 1e-6, "每次成功发弹写 0.20s 冷却");
                fired.push((c.barrel, elapsed));
                fuel_spent += c.fuel_before - c.fuel_after;
            }
        }
        assert!(fired.len() >= 3, "0.65s 内应至少观察到 0/1 两管 + 下一轮首管，实际 {fired:?}");
        assert_eq!(fired[0].0, 0, "重装后第一管先到");
        assert_eq!(fired[1].0, 1, "第二管错峰后到");
        let stagger_obs = fired[1].1 - fired[0].1;
        assert!(
            ((stagger_obs + dt) - WE100_STAGGER).abs() < 0.002,
            "实测错峰 {stagger_obs}s + dt 应≈0.10s"
        );
        let cooldown_obs = fired[2].1 - fired[1].1;
        assert!(
            cooldown_obs + 1e-4 >= WE100_COOLDOWN && cooldown_obs <= WE100_COOLDOWN + 0.11,
            "第二管成功后到下一轮首管实测 {cooldown_obs}s：不得早于 0.20s 冷却（上界含 0.1s 预热节拍）"
        );
        assert!(fuel_spent >= 3, "每次成功发弹燃料扣减必须真实计入，实际 {fuel_spent}");
        eprintln!(
            "[WE100-FIRE] first6={:?} stagger_obs={stagger_obs}s cooldown_gap_obs={cooldown_obs}s fuel_spent={fuel_spent}",
            &fired[..fired.len().min(6)]
        );
    }

    /// docs/271 §1.1：WE100 射程门 `[500,2000]` 含端点；界外必须 Range 拒、不得发弹/扣燃料。
    #[test]
    fn we100_range_gate_is_inclusive_500_to_2000() {
        for (distance, expect_fire) in [(499.0_f32, false), (500.0, true), (2000.0, true), (2001.0, false)] {
            let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
            let inputs = we100_inputs([0.0, 0.0, distance], 100);
            let mut saw = false;
            for _ in 0..20 {
                let t = fc.tick(&inputs, 1.0 / 60.0);
                if let Some(c) = t.candidates.first() {
                    saw = true;
                    if expect_fire {
                        assert!(c.would_fire && c.fired, "distance={distance} 应通过射程门并实发");
                        assert_eq!(c.reject, None, "distance={distance}");
                        assert_eq!(t.ammo_fuel_spent, 1, "WE100 每发燃料 1");
                    } else {
                        assert!(!c.would_fire && !c.fired, "distance={distance} 不得发弹");
                        assert_eq!(c.reject, Some(RejectReason::Range), "distance={distance} 必须射程门拒");
                        assert_eq!(t.ammo_fuel_spent, 0, "射程拒不得扣燃料");
                    }
                    break;
                }
            }
            assert!(saw, "distance={distance} 20 帧内应产生候选");
        }
    }

    /// docs/277 §1.3/§1.1：MU100（UN1001）的 `owner_type` = `unit+432` = PI1001 → **0x1001**
    /// （pilot id 数字，不是 UN 类型码；旧夹具误填 0x1000）。外层门按原版 479B50：
    /// 活目标任何 owner 都放行；死目标 + 0x1001 属豁免（asm `cmp ax,0x1001 / je 开火体`）也放行；
    /// 死目标 + 普通 owner_type 才拒。
    #[test]
    fn we100_mu100_owner_type_is_0x1001_and_outer_gate_matches_original() {
        let alive = we100_inputs([0.0, 0.0, 1000.0], 1000);
        assert_eq!(alive.owner_type, 0x1001, "MU100 = PI1001 → unit+432 = 0x1001（不是 0x1000）");
        // 活目标：真值 0x1001 下照常过外层门并实发。
        let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let mut fired = false;
        for _ in 0..20 {
            let t = fc.tick(&alive, 1.0 / 60.0);
            if let Some(c) = t.candidates.first() {
                assert_eq!(c.reject, None, "活目标 + MU100(0x1001) 不得被外层门拒");
                assert!(c.would_fire && c.fired, "活目标 + MU100(0x1001) 应过外层门并实发");
                fired = true;
                break;
            }
        }
        assert!(fired, "20 帧内应产生候选");
        // 死目标 + 0x1001：原版外层门豁免 → 仍放行、实发。
        let mut dead_exempt = alive;
        dead_exempt.target.target_1192_positive = false;
        let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let mut fired = false;
        for _ in 0..20 {
            let t = fc.tick(&dead_exempt, 1.0 / 60.0);
            if let Some(c) = t.candidates.first() {
                assert_eq!(c.reject, None, "死目标 + owner_type=0x1001 是豁免，不是拒绝");
                assert!(c.would_fire && c.fired, "死目标 + 0x1001 应过外层门并实发");
                fired = true;
                break;
            }
        }
        assert!(fired, "死目标 + 0x1001 应过外层门");
        // 死目标 + 普通 owner_type（MU101=0x1002）→ 外层门拒。
        let mut dead_ordinary = dead_exempt;
        dead_ordinary.owner_type = OWNER_TYPE_MU101;
        let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let mut saw = false;
        for _ in 0..20 {
            let t = fc.tick(&dead_ordinary, 1.0 / 60.0);
            if let Some(c) = t.candidates.first() {
                assert_eq!(c.reject, Some(RejectReason::OuterGate), "死目标 + 普通 owner_type 必须被拒");
                assert!(!c.would_fire && !c.fired);
                saw = true;
                break;
            }
        }
        assert!(saw, "20 帧内应产生候选");
    }

    /// docs/271 §3.2/§3.3：PI1001 对 MU201 的 `4751E0` 真 f32 路径，标称 `raw=150 → dmg=150`。
    #[test]
    fn we100_damage_vs_mu201_is_150_per_shot() {
        use super::super::weapon_shot::{damage_4751e0_int, raw_4751e0_with, v53_coeff};
        let (src, tgt) = we100_mu201_coeffs();
        assert_eq!(src.a968 + src.a960 + src.sp_ratio_a564, 1.50, "PI1001 v17=1.50≥1.0 → 必 1/1");
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → v53 恒 1.0");
        let raw = raw_4751e0_with(1, 1, WE100.power, &src, &tgt, v53);
        assert!((raw - 150.0).abs() < 1e-4, "raw 应=150.0000，实际 {raw}");
        assert_eq!(damage_4751e0_int(raw), 150, "整数化后 = 150/发");
        // 反向对照：若 E+68=0，同一路径 ×0.1 → 15；WE100 的 v17 保证不会走该支。
        let discounted = raw_4751e0_with(0, 1, WE100.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(discounted), 15, "E+68=0 折价支仍由同一公式给出 15");
    }

    /// docs/271 §4.3/§7.1：独立垂直切片 —— `ProfileFireControl` 发弹 → `WeaponShots` 生成真实
    /// profile 事件 → 飞行/线段-球命中 → `4751E0` 扣 MU201 HP；两发各 150、合计 300。
    ///
    /// 这是纯模块夹具：MU201 球用真实包围半径 166.476（docs/265 §1.4）但中心沿夹具直线放到
    /// `(0,0,1000)`，不是真机/默认局，也不冒充实弹碰撞的逐项取证。
    #[test]
    fn we100_profile_fire_to_mu201_hits_for_150_each() {
        use super::super::weapon_shot::{
            DamageGate, ShotTargetState, TargetSphere, WeaponShots, WE200_EVENT_HIT_CEFFECT,
            WE200_EVENT_HIT_SE,
        };
        let (src, tgt) = we100_mu201_coeffs();
        let dt = 1.0 / 60.0;
        let inputs = we100_inputs([0.0, 0.0, 1000.0], 100);
        let mut fc = ProfileFireControl::from_profile(WE100_SLOT, WE100);
        let mut shots = WeaponShots::default();
        let mut frame = 0u64;
        let mut fuel_spent = 0i64;
        let mut barrels = Vec::new();
        // 只驱动到两管各发一发（不在命中前继续开第三发，便于把 2×150 的账钉死）。
        while shots.spawned < 2 {
            frame += 1;
            assert!(frame < 40, "40 帧内两管都应发出");
            let tick = fc.tick(&inputs, dt);
            assert!(!tick.rng_nondeterministic, "WE100/PI1001 的 RNG 双标志确定");
            fuel_spent += tick.ammo_fuel_spent;
            for c in tick.candidates.iter().filter(|c| c.fired) {
                let id = shots
                    .spawn_from_profile_candidate(c, frame, &WE100, &src, &tgt, c.barrel as u16)
                    .expect("fired 候选必须生成弹体");
                assert_eq!(id, shots.spawned - 1, "弹体 id 连续");
                barrels.push(c.barrel);
            }
        }
        assert_eq!(barrels, vec![0, 1], "两管按 0/1 顺序各发一发");
        assert_eq!(fuel_spent, 2, "两发 × 1 燃料");
        assert_eq!(shots.spawned, 2);
        for shot in &shots.shots {
            let e = &shot.event;
            assert_eq!(e.hit_ceffect, WE100_HIT_CEFFECT, "WE100 用 SmallShell 命中 CEffect");
            assert_eq!(e.hit_ceffect, WE200_EVENT_HIT_CEFFECT, "与 WE200 同款 SmallShell");
            assert_eq!(e.hit_se, WE100_HIT_SE_SYMBOL, "WE100 自己的 #9");
            assert_eq!(e.hit_se, "SLGSE_hit06_");
            assert_ne!(e.hit_se, WE200_EVENT_HIT_SE, "不得沿用 WE670/WE200 的 hit05");
            assert_eq!(e.power, 150.0);
            assert_eq!(e.fuel_cost, 1);
            assert_eq!(e.speed, 2500.0);
            assert_eq!(e.max_age, 3.0);
            assert_eq!(e.range, 2000.0);
            assert_eq!(e.class_mask, 0x1C);
            assert_eq!((e.e68, e.e72), (1, 1), "PI1001 必为 1/1");
            assert_eq!((shot.speed, shot.range, shot.max_age), (2500.0, 2000.0, 3.0));
        }

        let mut target = ShotTargetState {
            alive: true,
            sphere: TargetSphere { center: [0.0, 0.0, 1000.0], radius: 166.476 },
            hp: 30000,
            max_hp: 30000,
        };
        let gate = DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 };
        for _ in 0..120 {
            frame += 1;
            shots.advance(dt, frame, 1, &mut target, &gate, None);
            if shots.hits == 2 {
                break;
            }
        }
        assert_eq!(shots.hits, 2, "两发都应命中 MU201 夹具包围球");
        assert_eq!(shots.hits_hp_applied, 2, "扣血门打开，两次都实扣");
        assert_eq!(shots.hit_formula_damage_total, 300, "公式伤害 2×150");
        assert_eq!(shots.hit_damage_total, 300, "HP 实扣 2×150");
        assert_eq!(target.hp, 29700, "MU201 30000→29700");
        for (i, hit) in shots.hit_log.iter().enumerate() {
            assert!((hit.raw - 150.0).abs() < 1e-4, "hit[{i}] raw={}", hit.raw);
            assert_eq!(hit.dmg, 150, "hit[{i}] dmg");
            assert!(hit.hp_applied && hit.gate_open, "hit[{i}] 必须真实扣血");
            assert_eq!(hit.hp_before - hit.hp_after, 150, "hit[{i}] HP 差");
            assert_eq!(hit.power, 150.0, "hit[{i}] 用的是 WE100 W+172");
            assert_eq!((hit.e68, hit.e72), (1, 1));
        }
        assert_eq!(target.hp, 30000 - 2 * 150, "总账 = 300");
        eprintln!(
            "[WE100-HIT] spawned={} hits={} formula_total={} hp_applied_total={} mu201_hp={} raws={:?}",
            shots.spawned,
            shots.hits,
            shots.hit_formula_damage_total,
            shots.hit_damage_total,
            target.hp,
            shots.hit_log.iter().map(|h| h.raw).collect::<Vec<_>>()
        );
    }

    /// 参数化回归：`from_profile_candidate` 取的是传入 profile 的命中 FX，不是固定 WE670。
    #[test]
    fn profile_hit_fx_is_per_profile_we670_keeps_its_own_symbols() {
        use super::super::weapon_shot::WeaponShots;
        let (src, tgt) = we100_mu201_coeffs();
        let mut fc = ProfileFireControl::from_profile(0, WE670);
        let mut inputs = we100_inputs([0.0, 0.0, 2000.0], 30000);
        inputs.muzzles = vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]); 3];
        inputs.target.class_selector = 2; // CL02（WE670 打 MU101）
        inputs.owner_type = OWNER_TYPE_MU201; // docs/277 §1.3：MU201 = PI2001 → 0x2001
        inputs.owner_rng_threshold_sum = 0.05; // PI2001
        let mut shots = WeaponShots::default();
        for frame in 1..=40u64 {
            let t = fc.tick(&inputs, 1.0 / 60.0);
            for c in t.candidates.iter().filter(|c| c.fired) {
                shots.spawn_from_profile_candidate(c, frame, &WE670, &src, &tgt, c.barrel as u16);
            }
            if shots.spawned > 0 {
                break;
            }
        }
        assert!(!shots.shots.is_empty(), "WE670 夹具应实发");
        let e = &shots.shots[0].event;
        assert_eq!(e.hit_ceffect, WE670_HIT_CEFFECT, "WE670 仍用 LargeShell");
        assert_eq!(e.hit_se, WE670_HIT_SE_SYMBOL, "WE670 仍用 hit05");
        assert_eq!(e.hit_ceffect, "SLG_EFFECT_HIT_LargeShell000");
        assert_eq!(e.hit_se, "SLGSE_hit05_");
        assert_eq!(e.power, WE670.power, "WE670 仍 500");
        assert_ne!(e.hit_ceffect, WE100_HIT_CEFFECT, "不能把 WE100 的 SmallShell 带给 WE670");
        assert_ne!(e.hit_se, WE100_HIT_SE_SYMBOL, "WE670 hit05 ≠ WE100 hit06");
    }
}

// ---------------------------------------------------------------------------
// docs/271：WE810 独立垂直切片（纯火控/实弹 + 真资产单测；不接默认局）
// ---------------------------------------------------------------------------
//
// 证据边界（先读再改）：
//   * 参数全部来自 docs/271 §1.1（Wepon1.idx WE810）/§1.2（UN1530 槽0）——没有新造或调整数值。
//   * `code=0x0810` 是 docs/271 §7.2 的未证推断，单测**不断言它的真值**（只验 profile→event 透传）。
//   * PI1000 的 `v17=0.20<1.0` → `E+68/E+72` 非确定。本切片**只**断言现有确定性替代政策下的
//     1/1 分支（375/发）以及候选上的 `rng_substituted=true`；不声称原版必然 1/1。
//   * 炮塔转向复用既有 `slew_turret_479560`（docs/245/247 的已标注近似），本轮没有新写转向。
//   * 夹具的炮塔/枪口/目标球心是**直线夹具几何**，不是从实机世界矩阵取的姿态；真资产只验
//     `ou17A_frame.x` 可解析 + 帧名存在 + 局部矩阵（见 real_ou17a_frame_x_has_we810_turret_and_three_muzzles）。

#[cfg(test)]
mod we810_tests {
    use super::*;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// WE810 直线夹具：炮塔在原点朝 +Z；三枪口是**夹具几何**（局部 x=−10/0/+10、y=z=0、
    /// 方向 +Z；docs/271 没有给出 UN1530 muzzle 的局部矩阵数值，所以这里不冒充真资产姿态）；
    /// 目标 MU201 类码 CL11→选择表 17→位值 4，静止于 `target_pos`。
    fn we810_inputs(target_pos: [f32; 3], fuel: i64) -> ProfileTickInputs {
        ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![
                pose([-10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([10.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ],
            target: WeaponTarget {
                pos: target_pos,
                speed: 0.0,
                forward: [1.0, 0.0, 0.0],
                class_selector: 17, // CL11（MU201 真值）→ 4，与 WE810 mask 0x1C 相交
                target_1192_positive: true,
            },
            // docs/277 §1.3：MU103（UN1530）的 pilot 是 PI1000 → owner_type = unit+432 = 0x1000。
            // （旧注释“UN1530 完整类型字未取证”已被 docs/277 真表补全；数值 0x1000 正确。）
            owner_type: 0x1000,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 0.20, // PI1000：a968 0 + a960 0.20 + A+564 0
        }
    }

    /// PI1000（MU103）攻击系数 / MU201 受方系数（docs/271 §3.3；零成长新档真值）。
    fn we810_mu201_coeffs() -> (
        super::super::weapon_shot::We200SourceCoeffs,
        super::super::weapon_shot::We200TargetCoeffs,
    ) {
        use super::super::weapon_shot::{We200SourceCoeffs, We200TargetCoeffs};
        (
            We200SourceCoeffs {
                sp_ratio_a564: 0.0, // PI1000 #4=0 → SP ratio 0
                a960: 0.20,         // PI1000 #5
                a964: 0.50,         // PI1000 #6（原值，不合并）
                a968: 0.0,          // PI1000 #7
                attack_a988: 0.50,  // PI1000 #13=0.50；#14=0 → 不合并（docs/271 §3.3）
            },
            We200TargetCoeffs {
                sp_ratio_t564: 0.0, // MU201/PI2001 #4=0
                armor_t948: 0,      // MU201 #133=0
                defense_t980: 0.0,  // PI2001 #11=0
                t952: 1.0,          // MU201 #134=1.00
            },
        )
    }

    /// docs/271 §1.1/§1.2/§1.3/§1.4：WE810 profile 逐字段等于真实表值。
    ///
    /// `code=0x0810` 是 docs/271 §7.2 的未证推断，**故意不在此真值断言里**。
    #[test]
    fn we810_profile_matches_real_table() {
        assert_eq!(
            we810_inputs([0.0, 0.0, 2000.0], 1000).owner_type,
            0x1000,
            "docs/277 §1.3：MU103 = PI1000 → unit+432 = 0x1000"
        );
        assert_eq!(WE810_SLOT, 0, "UN1530 槽0");
        assert_eq!(WE810.barrel_count, 3, "UN1530 槽0 三管（muzzle01_1/2/3）");
        assert_eq!(WE810.stagger, 0.0, "UN1530 槽0 #306=0 → 三管同帧齐射（不是错峰）");
        assert_eq!(WE810.cooldown, 2.0, "WE810 #13 冷却 2s");
        assert_eq!(WE810.power, 500.0, "WE810 #14 威力 500");
        assert_eq!(WE810.fuel_cost, 5, "WE810 #16 每发燃料 5");
        assert_eq!(WE810.bullet_speed, 1500.0, "WE810 #17 弹速 1500");
        assert_eq!(WE810.lead_max, 8.0, "WE810 #19 提前量上界/寿命 8s");
        assert!((WE810.tolerance_rad.to_degrees() - 3.0).abs() < 1e-4, "WE810 #10 容差 3°");
        assert!((WE810.spread_rad.to_degrees() - 3.0).abs() < 1e-4, "WE810 #30 散布 3°");
        assert_eq!(WE810.min_range, 1000.0, "WE810 #12 最小射程 1000");
        assert_eq!(WE810.max_range, 4000.0, "WE810 #11 最大射程 4000");
        assert_eq!(WE810.class_mask, 0x1C, "WE810 #100..#102=CL11/12/13 → 0x1C");
        assert_eq!(WE810.turn_rate, 0.0, "WE810 #18=0 → 普通高速弹（非导弹）");
        assert!(!WE810.missile_like, "WE810 不是导弹分支");
        // 兵种门：MU201 的 CL11 位值 4 必须落在 0x1C 里；CL02 不在（WE810 与 WE670 的 mask 不同）。
        assert_eq!(class_selector_bit(17) & WE810.class_mask, 4, "CL11 → 4 ∈ 0x1C");
        assert_eq!(class_selector_bit(2) & WE810.class_mask, 0, "CL02 不在 WE810 掩码内");

        // UN1530 槽0 #301..#304 = 45,165,60,10（度）× 0.017453292（docs/271 §1.2/§3.1）。
        assert!((WE810.turret_rate - 45.0_f32.to_radians()).abs() < 1e-5, "#301=45° → +24 两轴共同速率");
        assert!((WE810.turret_yaw_limit - 165.0_f32.to_radians()).abs() < 1e-5, "#302=165° → +28 水平限位");
        assert!((WE810.turret_pitch_hi - 60.0_f32.to_radians()).abs() < 1e-5, "#304=60° → +32 垂直上限");
        assert!((WE810.turret_pitch_lo + 10.0_f32.to_radians()).abs() < 1e-5, "#303=10° → +36 垂直下限（取负）");
        assert!(WE810.turret_rate > 1e-4, "UN1530 槽0 炮塔会转（479560 不立即返回）");

        assert_eq!(WE810_UNIT_SKELETON, "ou17A_frame.x", "UN1530 #20 骨架");
        assert_eq!(WE810_TURRET_FRAME, "ou17_Turret_01", "UN1530 槽0 炮塔帧");
        assert_eq!(
            WE810_MUZZLE_FRAMES,
            ["muzzle01_1", "muzzle01_2", "muzzle01_3"],
            "UN1530 槽0 三管 muzzle 帧"
        );

        assert_eq!(WE810.muzzle_ceffect, "SLG_EFFECT_MUZZLE_LargeBeam000", "WE810 #50");
        assert_eq!(WE810.hit_ceffect, "SLG_EFFECT_HIT_LargeShell000", "WE810 #52");
        assert_eq!(WE810.fire_se, "SLGSE_fire02_", "WE810 #8");
        assert_eq!(WE810.hit_se, "SLGSE_hit05_", "WE810 #9");
        assert_eq!(WE810.muzzle_ceffect, WE810_MUZZLE_CEFFECT);
        assert_eq!(WE810.hit_ceffect, WE810_HIT_CEFFECT);
        assert_eq!(WE810.fire_se, WE810_FIRE_SE_SYMBOL);
        assert_eq!(WE810.hit_se, WE810_HIT_SE_SYMBOL);
        // docs/271 §1.4 的表值：WE810 四串与 docs/245 §4 的 WE670 四串逐字相同（符号级事实；
        // 本轮没有重跑 SE/EffectsA 到编号的映射，不据此声称资产编号已复核）。
        assert_eq!(WE810.muzzle_ceffect, WE670_MUZZLE_CEFFECT);
        assert_eq!(WE810.hit_ceffect, WE670_HIT_CEFFECT);
        assert_eq!(WE810.fire_se, WE670_FIRE_SE_SYMBOL);
        assert_eq!(WE810.hit_se, WE670_HIT_SE_SYMBOL);
        // 与 WE100/WE200 的 SmallShell 命中 CEffect 不同；别把 WE810 当 0x1002 的 SmallBeam。
        assert_ne!(WE810.hit_ceffect, WE100_HIT_CEFFECT);
        assert_ne!(WE810.hit_ceffect, "SLG_EFFECT_HIT_SmallBeam000");
    }

    /// docs/271 §1.3：真资产 `ou17A_frame.x` 必须能解析并含 `ou17_Turret_01` / `muzzle01_1/2/3`。
    ///
    /// docs/271 只做了 `ASCII_FOUND`（名字存在），没有逐项 dump UN1530 的帧层级/世界矩阵。本轮用
    /// `SkeletonFrames::from_x_bytes` 实解后观察到：`ou17_Turret_01 = (0,12.3,126.21545)`，
    /// 三根 muzzle 的世界位置 = `(0,18.089321,140.23094)` / `(-2.35,19.149998,135.07567)` /
    /// `(2.399999,19.149998,135.07567)`，forward `(0,0,1)`、up `(0,1,0)` —— 与 docs/245 §4.3 的
    /// `ou36A_frame.x`（WE670）同值。这里把实解值钉住（容差 0.02），并保留打印。
    #[test]
    fn real_ou17a_frame_x_has_we810_turret_and_three_muzzles() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let bytes = match assets.read_path(WE810_UNIT_SKELETON) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过真资产测试：读不到 {WE810_UNIT_SKELETON}：{e}");
                return;
            }
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou17A_frame.x 应能被 fmt-x 解析");
        let names: Vec<&str> = sk.names().collect();
        for required in [
            WE810_TURRET_FRAME,
            WE810_MUZZLE_FRAMES[0],
            WE810_MUZZLE_FRAMES[1],
            WE810_MUZZLE_FRAMES[2],
        ] {
            assert!(names.iter().any(|n| *n == required), "缺少帧 {required}：{names:?}");
        }
        let t = frame_pose(&sk.get(WE810_TURRET_FRAME).unwrap());
        // 既有仓内取证（crates/fmt-x/tests/real_data.rs `real_units_place_cannon_submeshes...`）：
        // ou17_Turret_01 局部位置 ≈ (0, 12.3, 126.22)。这里只做与仓内已钉真值的一致性检查。
        assert!(t.pos[0].abs() < 0.05, "ou17_Turret_01 x={}", t.pos[0]);
        assert!((t.pos[1] - 12.3).abs() < 0.05, "ou17_Turret_01 y={}", t.pos[1]);
        assert!((t.pos[2] - 126.22).abs() < 0.05, "ou17_Turret_01 z={}", t.pos[2]);
        assert_eq!((t.forward, t.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]));
        let ms: Vec<FramePose> = WE810_MUZZLE_FRAMES
            .iter()
            .map(|n| frame_pose(&sk.get(n).unwrap()))
            .collect();
        // 本轮 fmt-x 实解值（与 docs/245 §4.3 的 ou36A 三 muzzle 同值）。
        for (name, m, expect) in [
            (WE810_MUZZLE_FRAMES[0], &ms[0], [0.0_f32, 18.08932, 140.23094]),
            (WE810_MUZZLE_FRAMES[1], &ms[1], [-2.35, 19.15, 135.07567]),
            (WE810_MUZZLE_FRAMES[2], &ms[2], [2.40, 19.15, 135.07567]),
        ] {
            for k in 0..3 {
                assert!(
                    (m.pos[k] - expect[k]).abs() < 0.02,
                    "{name} pos[{k}]={} 期望≈{}",
                    m.pos[k],
                    expect[k]
                );
            }
            assert_eq!((m.forward, m.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), "{name} 无自带偏转");
        }
        eprintln!("[WE810-REAL-ASSET] turret={t:?} muzzles={ms:?} frames={}", names.len());
    }

    /// docs/271 §1.1/§1.2/§3.3：WE810 三管**无错峰**（同帧齐射）、每发冷却写 2.0s、每发扣 5 燃料；
    /// PI1000 `v17=0.20<1.0` → 候选必须标 `rng_substituted`，1/1 只是确定性替代。
    ///
    /// 1ms 步长：第 0.1s 预热满 → 三管同 tick 齐射（`#306=0` → timer 全 0）；下一轮不得早于 2.0s。
    #[test]
    fn we810_three_barrels_fire_same_tick_and_cooldown_is_2s() {
        let dt = 0.001_f32;
        let inputs = we810_inputs([0.0, 0.0, 2000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
        let mut fired: Vec<(usize, f32)> = Vec::new();
        let mut fuel_spent = 0i64;
        let mut elapsed = 0.0_f32;
        for _ in 0..2300 {
            let t = fc.tick(&inputs, dt);
            elapsed += dt;
            assert!(t.rng_nondeterministic, "PI1000 v17=0.20<1.0 → 必须标 RNG 非确定");
            for c in t.candidates.iter().filter(|c| c.fired) {
                assert_eq!((c.e68, c.e72), (1, 1), "现有确定性替代取 1/1 分支");
                assert!(!c.rng_flags_certain, "不得声称 PI1000 的 E+68/E+72 确定");
                assert!(c.rng_substituted, "必须显式标 rng_substituted（不是原版必然 1/1）");
                assert!((t.cooldown_after - WE810_COOLDOWN).abs() < 1e-6, "每次成功发弹写 2.0s 冷却");
                fired.push((c.barrel, elapsed));
                fuel_spent += c.fuel_before - c.fuel_after;
            }
        }
        assert!(fired.len() >= 6, "2.3s 内应至少看到两轮三管齐射，实际 {fired:?}");
        assert!((fired[0].1 - 0.1).abs() < 0.002, "首轮在预热满 0.1s 时齐射，实际 {}", fired[0].1);
        for (salvo_idx, salvo) in fired.chunks(3).take(2).enumerate() {
            assert_eq!(
                salvo.iter().map(|x| x.0).collect::<Vec<_>>(),
                vec![0, 1, 2],
                "第 {salvo_idx} 轮必须三管同 tick、按 0/1/2 齐射"
            );
            let t0 = salvo[0].1;
            for (barrel, tt) in salvo {
                assert_eq!(*tt, t0, "第 {salvo_idx} 轮 barrel {barrel} 必须与 0 管同 tick（stagger=0）");
            }
        }
        let cooldown_obs = fired[3].1 - fired[0].1;
        assert!(
            cooldown_obs + 1e-4 >= WE810_COOLDOWN && cooldown_obs <= WE810_COOLDOWN + 0.11,
            "一轮齐射成功后到下一轮实测 {cooldown_obs}s：不得早于 2.0s 冷却（上界含 0.1s 预热节拍）"
        );
        assert_eq!(fuel_spent, fired.len() as i64 * 5, "每发 5 燃料，共 {} 发", fired.len());
        eprintln!(
            "[WE810-FIRE] first9={:?} cooldown_gap_obs={cooldown_obs}s fuel_spent={fuel_spent}",
            &fired[..fired.len().min(9)]
        );
    }

    /// docs/271 §1.1：WE810 射程门 `[1000,4000]` 含端点；界外必须 Range 拒、不得发弹/扣燃料。
    #[test]
    fn we810_range_gate_is_inclusive_1000_to_4000() {
        for (distance, expect_fire) in [
            (999.0_f32, false),
            (1000.0, true),
            (4000.0, true),
            (4001.0, false),
        ] {
            let mut fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
            let inputs = we810_inputs([0.0, 0.0, distance], 100);
            let mut saw = false;
            for _ in 0..20 {
                let t = fc.tick(&inputs, 1.0 / 60.0);
                if !t.candidates.is_empty() {
                    saw = true;
                    assert_eq!(t.candidates.len(), 3, "distance={distance} 三管同 tick 产生候选");
                    if expect_fire {
                        for c in &t.candidates {
                            assert!(c.would_fire && c.fired, "distance={distance} 应通过射程门并实发");
                            assert_eq!(c.reject, None, "distance={distance}");
                        }
                        assert_eq!(t.ammo_fuel_spent, 15, "三管 × 5 燃料");
                    } else {
                        for c in &t.candidates {
                            assert!(!c.would_fire && !c.fired, "distance={distance} 不得发弹");
                            assert_eq!(c.reject, Some(RejectReason::Range), "distance={distance} 必须射程门拒");
                        }
                        assert_eq!(t.ammo_fuel_spent, 0, "射程拒不得扣燃料");
                    }
                    break;
                }
            }
            assert!(saw, "distance={distance} 20 帧内应产生候选");
        }
    }

    /// docs/271 §3.2/§3.3：PI1000→MU201 的 `4751E0` 真 f32 路径。
    ///
    /// `v17 = 0 + 0.20 + 0 = 0.20 < 1.0` → `E+68/E+72` 非确定。**只断言 1/1 分支** raw=375
    /// （现有 `rng_substituted` 政策实际走的替代分支）；并列出其它分支说明 375 不是原版必然。
    #[test]
    fn we810_damage_vs_mu201_substituted_1_1_branch_is_375() {
        use super::super::weapon_shot::{damage_4751e0_int, raw_4751e0_with, v53_coeff};
        let (src, tgt) = we810_mu201_coeffs();
        let v17 = src.a968 + src.a960 + src.sp_ratio_a564;
        assert!((v17 - 0.20).abs() < 1e-6, "PI1000 v17=0.20，实际 {v17}");
        assert!(v17 < 1.0, "v17<1.0 → E+68/E+72 非确定，不得写成固定 1");
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → v53 恒 1.0");

        // 现有确定性替代政策取 1/1 分支：((0+1)*500*0.50 − 0) * (0.50+1) * 1.0 = 375。
        let raw_11 = raw_4751e0_with(1, 1, WE810.power, &src, &tgt, v53);
        assert!((raw_11 - 375.0).abs() < 1e-3, "1/1 分支 raw 应=375，实际 {raw_11}");
        assert_eq!(damage_4751e0_int(raw_11), 375, "1/1 分支 dmg=375（确定性替代路径）");

        // 反向对照（同一公式，不是另一条路径）：说明 375 只属于 1/1 分支。
        // E+68=0 → ×0.1 → 37.5 → 截断 37；E+72=0 → A+964 不计 → 250；两者都 0 → 25。
        let raw_01 = raw_4751e0_with(0, 1, WE810.power, &src, &tgt, v53);
        assert!((raw_01 - 37.5).abs() < 1e-3, "E+68=0 折价支 raw=37.5，实际 {raw_01}");
        assert_eq!(damage_4751e0_int(raw_01), 37, "E+68=0 支 dmg=37");
        let raw_10 = raw_4751e0_with(1, 0, WE810.power, &src, &tgt, v53);
        assert!((raw_10 - 250.0).abs() < 1e-3, "E+72=0 支 raw=250，实际 {raw_10}");
        assert_eq!(damage_4751e0_int(raw_10), 250);
        let raw_00 = raw_4751e0_with(0, 0, WE810.power, &src, &tgt, v53);
        assert!((raw_00 - 25.0).abs() < 1e-3, "0/0 支 raw=25，实际 {raw_00}");
        assert_eq!(damage_4751e0_int(raw_00), 25);
    }

    /// docs/271 §4.1：独立垂直切片 —— `ProfileFireControl` 三管齐射 → `WeaponShots` 生成真实
    /// profile 事件 → 飞行/线段-球命中 → `4751E0` 扣 MU201 HP；三发各 375（**1/1 替代分支**）、
    /// 合计 1125。
    ///
    /// 这是纯模块夹具：MU201 球用真实包围半径 166.476（docs/265 §1.4）但中心沿夹具直线放到
    /// `(0,0,1000)`；三枪口是夹具几何。**375 是 `rng_substituted=true` 的确定性替代分支**，
    /// 不是原版随机序列的必然结果。
    #[test]
    fn we810_profile_fire_to_mu201_hits_for_375_each_substituted() {
        use super::super::weapon_shot::{
            DamageGate, ShotTargetState, TargetSphere, WeaponShots, WE200_EVENT_HIT_CEFFECT,
        };
        let (src, tgt) = we810_mu201_coeffs();
        let dt = 1.0 / 60.0;
        let inputs = we810_inputs([0.0, 0.0, 1000.0], 100);
        let mut fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
        let mut shots = WeaponShots::default();
        let mut frame = 0u64;
        let mut fuel_spent = 0i64;
        let mut barrels = Vec::new();
        while shots.spawned < 3 {
            frame += 1;
            assert!(frame < 40, "40 帧内三管都应发出");
            let tick = fc.tick(&inputs, dt);
            assert!(tick.rng_nondeterministic, "WE810/PI1000 v17=0.20 → RNG 非确定");
            fuel_spent += tick.ammo_fuel_spent;
            for c in tick.candidates.iter().filter(|c| c.fired) {
                assert!(!c.rng_flags_certain, "不得声称 PI1000 的 E+68/E+72 确定");
                assert!(c.rng_substituted, "必须显式标 rng_substituted");
                assert_eq!((c.e68, c.e72), (1, 1), "替代取 1/1 分支");
                let id = shots
                    .spawn_from_profile_candidate(c, frame, &WE810, &src, &tgt, c.barrel as u16)
                    .expect("fired 候选必须生成弹体");
                assert_eq!(id, shots.spawned - 1, "弹体 id 连续");
                barrels.push(c.barrel);
            }
        }
        assert_eq!(barrels, vec![0, 1, 2], "三管按 0/1/2 同帧各发一发");
        assert_eq!(fuel_spent, 15, "三发 × 5 燃料");
        assert_eq!(shots.spawned, 3);
        for shot in &shots.shots {
            let e = &shot.event;
            assert_eq!(e.weapon_type, WE810_TYPE_CODE, "E+0 取 profile.code（0x0810 是未证推断，仅验透传）");
            assert_ne!(e.weapon_type, WE670.code, "不得把 WE670 的 0x0670 写给 WE810");
            assert_eq!(e.class_mask, 0x1C, "WE810 #100..#102");
            assert_eq!(e.power, 500.0, "WE810 #14");
            assert_eq!(e.fuel_cost, 5, "WE810 #16");
            assert_eq!(e.speed, 1500.0, "WE810 #17");
            assert_eq!(e.max_age, 8.0, "WE810 #19");
            assert_eq!(e.range, 4000.0, "WE810 #11");
            assert_eq!(e.hit_ceffect, WE810_HIT_CEFFECT, "WE810 #52 LargeShell");
            assert_eq!(e.hit_se, WE810_HIT_SE_SYMBOL, "WE810 #9 hit05");
            assert_ne!(e.hit_ceffect, WE200_EVENT_HIT_CEFFECT, "不得沿用 WE200/WE100 的 SmallShell");
            assert_eq!((e.e68, e.e72), (1, 1), "事件带的是确定性替代分支 1/1");
            assert_eq!((shot.speed, shot.range, shot.max_age), (1500.0, 4000.0, 8.0));
        }

        let mut target = ShotTargetState {
            alive: true,
            sphere: TargetSphere { center: [0.0, 0.0, 1000.0], radius: 166.476 },
            hp: 30000,
            max_hp: 30000,
        };
        let gate = DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 };
        for _ in 0..120 {
            frame += 1;
            shots.advance(dt, frame, 1, &mut target, &gate, None);
            if shots.hits == 3 {
                break;
            }
        }
        assert_eq!(shots.hits, 3, "三发都应命中 MU201 夹具包围球");
        assert_eq!(shots.hits_hp_applied, 3, "扣血门打开，三次都实扣");
        assert_eq!(shots.hit_formula_damage_total, 1125, "公式伤害 3×375（1/1 替代分支）");
        assert_eq!(shots.hit_damage_total, 1125, "HP 实扣 3×375");
        assert_eq!(target.hp, 30000 - 1125, "MU201 30000→28875");
        for (i, hit) in shots.hit_log.iter().enumerate() {
            assert!((hit.raw - 375.0).abs() < 1e-3, "hit[{i}] raw={}（1/1 替代分支）", hit.raw);
            assert_eq!(hit.dmg, 375, "hit[{i}] dmg");
            assert!(hit.hp_applied && hit.gate_open, "hit[{i}] 必须真实扣血");
            assert_eq!(hit.hp_before - hit.hp_after, 375, "hit[{i}] HP 差");
            assert_eq!(hit.power, 500.0, "hit[{i}] 用的是 WE810 W+172");
            assert_eq!((hit.e68, hit.e72), (1, 1), "hit[{i}] 1/1 替代分支");
        }
        eprintln!(
            "[WE810-HIT] spawned={} hits={} formula_total={} hp_applied_total={} mu201_hp={} raws={:?} (rng_substituted=true; 1/1 branch only)",
            shots.spawned,
            shots.hits,
            shots.hit_formula_damage_total,
            shots.hit_damage_total,
            target.hp,
            shots.hit_log.iter().map(|h| h.raw).collect::<Vec<_>>()
        );
    }

    /// docs/271 §1.2/§3.1：UN1530 槽0 炮塔会转 —— `#301=45°/s` 两轴同速率，目标偏航 40° 时
    /// 先被角度门拒（`RejectReason::Angle`），累积到 3° 容差内才三管齐射。
    ///
    /// 复用既有 `slew_turret_479560`（docs/245/247 的已标注近似）；本测试只证明 WE810 profile 的
    /// 炮塔字段接到了这条既有路径上，不声称 1:1 复刻原版帧系统。
    #[test]
    fn we810_turret_slews_at_45deg_per_s_then_fires_when_aligned() {
        let dt = 1.0 / 60.0;
        let mut inputs = we810_inputs([0.0, 0.0, 2000.0], 100);
        let yaw_deg = 40.0_f32;
        let (sy, cy) = yaw_deg.to_radians().sin_cos();
        inputs.target.pos = [2000.0 * sy, 0.0, 2000.0 * cy];
        let mut fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
        let mut first_candidate_frame: Option<u32> = None;
        let mut first_fire_frame: Option<u32> = None;
        let mut saw_angle_reject = false;
        let mut fired_barrels: Vec<usize> = Vec::new();
        let mut yaw_at_first_fire = 0.0_f32;
        for frame in 1..=90u32 {
            let t = fc.tick(&inputs, dt);
            if frame == 1 {
                assert!(t.slew.turned, "WE810 turret_rate=45°/s → 479560 真的转");
                assert!(t.slew.yaw_rate_limited, "首帧 40° 需求 > 45°/s×dt → 必须被速率截断");
                assert!(
                    (t.slew.yaw_delta.to_degrees() - 45.0 * dt).abs() < 1e-3,
                    "首帧 yaw 增量应 = 45°/s×dt = 0.75°，实际 {}°",
                    t.slew.yaw_delta.to_degrees()
                );
                assert_eq!(t.slew.pitch_delta, 0.0, "水平面目标 → pitch 增量 0");
            }
            if let Some(c) = t.candidates.first() {
                if first_candidate_frame.is_none() {
                    first_candidate_frame = Some(frame);
                }
                if c.would_fire {
                    if first_fire_frame.is_none() {
                        first_fire_frame = Some(frame);
                        yaw_at_first_fire = fc.turret_yaw_rad();
                        fired_barrels = t.candidates.iter().filter(|c| c.fired).map(|c| c.barrel).collect();
                    }
                } else {
                    assert_eq!(
                        c.reject,
                        Some(RejectReason::Angle),
                        "转向未到位前只能被角度门拒（距离 2000 在 [1000,4000] 内）"
                    );
                    assert!(c.theta_deg > 3.0, "未到位 theta 必须 > 3°，实际 {}", c.theta_deg);
                    saw_angle_reject = true;
                }
            }
        }
        assert!(saw_angle_reject, "初始未对准（40°）必须出现角度门拒");
        let first_cand = first_candidate_frame.expect("预热满 0.1s 后应产生候选");
        assert!(first_cand == 6 || first_cand == 7, "dt=1/60 预热 0.1s → 首候选在第 6~7 帧，实际 {first_cand}");
        let ff = first_fire_frame.expect("90 帧内应转到位并三管齐射");
        // 40° / 45°·s⁻¹ = 0.8889s = 53.33 帧；候选节拍 0.1s（6 帧）→ 从首候选起第 9 个候选开火。
        assert_eq!(ff, first_cand + 48, "首轮实发应在首候选后 8 个 0.1s 节拍（转到位后的第一个候选）");
        assert_eq!(fired_barrels, vec![0, 1, 2], "转到位后三管同帧齐射");
        assert!(
            (yaw_at_first_fire.to_degrees() - 40.0).abs() < 0.05,
            "开火时 yaw≈40°，实际 {}°",
            yaw_at_first_fire.to_degrees()
        );
        assert_eq!(fc.turret_pitch_rad(), 0.0, "目标在水平面 → pitch 保持 0");
        eprintln!(
            "[WE810-SLEW] first_cand={first_cand} first_fire={ff} yaw_at_fire={}°",
            yaw_at_first_fire.to_degrees()
        );
    }

    /// docs/271 §1.4/§4.3：`from_profile_candidate` 的事件字段来自传入的 WE810 profile。
    ///
    /// 注意 WE810 的四个 FX 符号与 WE670 逐字相同（docs/271 §1.4 表 + docs/245 §4），所以这里
    /// 不能用“符号不同”来证明参数化；改用 **mask 0x1C vs 0x0F、code 0x0810 vs 0x0670、命中
    /// CEffect 不是 WE200 的 SmallShell** 来证明事件没有写死 WE670/WE200 的字段。
    #[test]
    fn we810_event_carries_we810_profile_fields_and_symbols() {
        use super::super::weapon_shot::{We200Event, WE200_EVENT_HIT_CEFFECT, WE200_EVENT_HIT_SE};
        let (src, tgt) = we810_mu201_coeffs();
        let inputs = we810_inputs([0.0, 0.0, 2000.0], 100);
        let mut fc = ProfileFireControl::from_profile(WE810_SLOT, WE810);
        let mut fired = Vec::new();
        for _ in 0..20 {
            let t = fc.tick(&inputs, 1.0 / 60.0);
            fired = t.candidates.into_iter().filter(|c| c.fired).collect();
            if !fired.is_empty() {
                break;
            }
        }
        assert_eq!(fired.len(), 3, "一轮三管齐射");
        let e = We200Event::from_profile_candidate(&fired[0], &WE810, &src, &tgt, 0)
            .expect("fired 候选必须能构造事件");
        assert_eq!(e.weapon_type, WE810_TYPE_CODE, "E+0 取 WE810.code（0x0810 未证，只验透传）");
        assert_ne!(e.weapon_type, WE670.code, "不得把 WE670 的 0x0670 写给 WE810");
        assert_eq!(e.class_mask, 0x1C, "E+4 取 WE810 #100..#102");
        assert_ne!(e.class_mask, WE670.class_mask, "WE810 mask 0x1C ≠ WE670 0x0F");
        assert_eq!(e.power, 500.0);
        assert_eq!(e.fuel_cost, 5);
        assert_eq!(e.speed, 1500.0);
        assert_eq!(e.max_age, 8.0);
        assert_eq!(e.range, 4000.0);
        assert_eq!(e.hit_ceffect, WE810_HIT_CEFFECT);
        assert_eq!(e.hit_se, WE810_HIT_SE_SYMBOL);
        // 符号级：WE810 的命中 CEffect/SE 与 WE670 同名（docs/271 §1.4 表值，docs/245 §4 已查编号）。
        assert_eq!(e.hit_ceffect, WE670_HIT_CEFFECT);
        assert_eq!(e.hit_se, WE670_HIT_SE_SYMBOL);
        // 但命中 CEffect 不是 WE200/WE100 的 SmallShell；WE810 也不是 0x1002 的 SmallBeam。
        assert_ne!(e.hit_ceffect, WE200_EVENT_HIT_CEFFECT);
        assert_ne!(e.hit_ceffect, "SLG_EFFECT_HIT_SmallBeam000");
        // WE810 的命中 SE 与 WE200/WE670 同为 SLGSE_hit05_（docs/271 §1.4 注）；这里只断言符号串。
        assert_eq!(e.hit_se, WE200_EVENT_HIT_SE);
        assert_eq!((e.e68, e.e72), (1, 1), "候选带的是确定性替代 1/1 分支");
    }
}

// ---------------------------------------------------------------------------
// docs/274：WE400 独立垂直切片（零弹速即时命中；纯火控/几何 + 真资产单测；不接默认局）
// ---------------------------------------------------------------------------
//
// 证据边界（先读再改）：
//   * 参数全部来自 docs/271 §1.1（Wepon1.idx WE400）/§1.2（UN1004 槽0）/§1.3/§1.4；
//     Round120 用 `_tmp/round120_we400_probe.py` 只读复核，未调任何数值。
//   * `code=0x0400` 是 docs/271 §7.2 的未证推断，单测**不断言它的真值**（只验 profile→event 透传）。
//   * PI1004 `v17=1.10≥1.0` → E+68/E+72 必为 1/1；对 MU201 零成长标称 raw=2400（威力表值 2000）。
//   * 零速命中：`zero_speed_cshot_hit` 只做 `sub_431650` 线段-球几何（有效半径 = 目标半径×0.5）；
//     `WeaponShots::advance` 的零速支走同一 4751E0 伤害公式，命中后只结算一次。
//   * 夹具的炮塔/枪口/目标球心是直线夹具几何；真资产只验 `ou05A_frame.x` 可解析 + 帧名/局部矩阵。

#[cfg(test)]
mod we400_tests {
    use super::*;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// WE400 直线夹具：炮塔/单管 muzzle 在原点朝 +Z；目标 MU201 类码 CL11→位值 4，
    /// 静止于 `target_pos`。`owner_rng_threshold_sum=1.10` 是 PI1004 的真值
    /// （A+968=0 + A+960=0.10 + A+564=1.0）。
    fn we400_inputs(target_pos: [f32; 3], fuel: i64) -> ProfileTickInputs {
        ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])],
            target: WeaponTarget {
                pos: target_pos,
                speed: 0.0,
                forward: [1.0, 0.0, 0.0],
                class_selector: 17, // CL11（MU201 真值）→ 位值 4，与 WE400 mask 0x0C 相交
                target_1192_positive: true,
            },
            // docs/277 §1.3：MU102（UN1004）的 pilot 是 PI1004 → owner_type = unit+432 = 0x1004（不是 0x1000）。
            owner_type: 0x1004,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 1.10, // PI1004：a968 0 + a960 0.10 + A+564 1.0
        }
    }

    /// PI1004（MU102）攻击系数 / MU201 受方系数（docs/271 §3.3；零成长新档真值）。
    fn we400_mu201_coeffs() -> (
        super::super::weapon_shot::We200SourceCoeffs,
        super::super::weapon_shot::We200TargetCoeffs,
    ) {
        use super::super::weapon_shot::{We200SourceCoeffs, We200TargetCoeffs};
        (
            We200SourceCoeffs {
                sp_ratio_a564: 1.0, // PI1004 #4=100 → SP ratio 1.0
                a960: 0.10,         // PI1004 #5
                a964: 0.50,         // PI1004 #6（原值，不合并）
                a968: 0.0,          // PI1004 #7
                attack_a988: 0.40,  // PI1004 #13=0.80 × #6=0.50（零成长）
            },
            We200TargetCoeffs {
                sp_ratio_t564: 0.0, // MU201/PI2001 #4=0
                armor_t948: 0,      // MU201 #133=0
                defense_t980: 0.0,  // PI2001 #11=0
                t952: 1.0,          // MU201 #134=1.00
            },
        )
    }

    /// docs/271 §1.1/§1.2/§1.3/§1.4：WE400 profile 逐字段等于真实表值。
    ///
    /// `code=0x0400` 是未证推断，**故意不在此真值断言里**；只验 profile 的 `code` 字段就是
    /// 那个暂用常量，真值边界见 docs/274。
    #[test]
    fn we400_profile_matches_real_table() {
        assert_eq!(
            we400_inputs([0.0, 0.0, 4000.0], 1000).owner_type,
            0x1004,
            "docs/277 §1.3：MU102 = PI1004 → unit+432 = 0x1004（不是 0x1000）"
        );
        assert_eq!(WE400_SLOT, 0, "UN1004 槽0");
        assert_eq!(WE400.barrel_count, 1, "UN1004 槽0 #309=1 管");
        assert_eq!(WE400.stagger, 0.0, "UN1004 槽0 #306=0（单管无错峰）");
        assert_eq!(WE400.cooldown, 3.0, "WE400 #13 冷却 3s");
        assert_eq!(WE400.power, 2000.0, "WE400 #14 威力 2000（公式输入，不是最终伤害）");
        assert_eq!(WE400.fuel_cost, 50, "WE400 #16 每发燃料 50");
        assert_eq!(WE400.bullet_speed, 0.0, "WE400 #17 弹速 0 → 零弹速支");
        assert_eq!(WE400.lead_max, 1.0, "WE400 #19 上界/寿命 1.0s");
        assert!((WE400.tolerance_rad.to_degrees() - 2.0).abs() < 1e-4, "WE400 #10 容差 2°");
        assert!((WE400.spread_rad.to_degrees() - 1.0).abs() < 1e-4, "WE400 #30 散布 1°");
        assert_eq!(WE400.min_range, 3500.0, "WE400 #12 最小射程 3500");
        assert_eq!(WE400.max_range, 5000.0, "WE400 #11 最大射程 5000");
        assert_eq!(WE400.class_mask, 0x0C, "WE400 #100/#101=CL11/CL12 → 0x0C");
        assert_eq!(class_selector_bit(17) & WE400.class_mask, 4, "CL11 → 4 ∈ 0x0C");
        assert_eq!(class_selector_bit(18) & WE400.class_mask, 8, "CL12 → 8 ∈ 0x0C");
        assert_eq!(class_selector_bit(2) & WE400.class_mask, 0, "CL02 不在 WE400 掩码内");
        assert_eq!(WE400.turn_rate, 0.0, "WE400 #18=0（不是导弹转向）");
        assert!(!WE400.missile_like, "WE400 不是导弹分支");
        assert_eq!(WE400.turret_rate, 0.0, "UN1004 槽0 #301=0 → 479560 立即返回");
        assert_eq!(
            (WE400.turret_yaw_limit, WE400.turret_pitch_hi, WE400.turret_pitch_lo),
            (0.0, 0.0, 0.0),
            "UN1004 槽0 #302..#304 全 0"
        );
        assert_eq!(WE400_UNIT_SKELETON, "ou05A_frame.x", "UN1004 #20 骨架");
        assert_eq!(WE400_TURRET_FRAME, "ou05_Turret_01", "UN1004 槽0 炮塔帧");
        assert_eq!(WE400_MUZZLE_FRAMES, ["muzzle01_1"], "UN1004 槽0 单管 muzzle 帧");

        assert_eq!(WE400.muzzle_ceffect, "SLG_EFFECT_MUZZLE_SmallLaser000", "WE400 #50");
        assert_eq!(WE400.hit_ceffect, "SLG_EFFECT_HIT_SmallBeam000", "WE400 #52");
        assert_eq!(WE400.fire_se, "SLGSE_fire19_", "WE400 #8");
        assert_eq!(WE400.hit_se, "SLGSE_hit01_", "WE400 #9");
        assert_eq!(WE400.muzzle_ceffect, WE400_MUZZLE_CEFFECT);
        assert_eq!(WE400.hit_ceffect, WE400_HIT_CEFFECT);
        assert_eq!(WE400.fire_se, WE400_FIRE_SE_SYMBOL);
        assert_eq!(WE400.hit_se, WE400_HIT_SE_SYMBOL);
        // 不能沿用 WE200/WE100 的 SmallShell/hit05；WE400 是 SmallBeam/hit01（符号级真值）。
        assert_ne!(WE400.hit_ceffect, super::super::weapon_shot::WE200_EVENT_HIT_CEFFECT);
        assert_ne!(WE400.hit_se, super::super::weapon_shot::WE200_EVENT_HIT_SE);
        assert_eq!(WE400.code, WE400_TYPE_CODE, "暂用未证推断码，仅透传；不是表值断言");
    }

    /// docs/271 §1.3：真资产 `ou05A_frame.x` 必须能解析并含 `ou05_Turret_01` / `muzzle01_1`。
    ///
    /// docs/271 只做了 ASCII_FOUND；本轮 fmt-x 实解并打印局部矩阵（位置数值先观察，见 docs/274）。
    #[test]
    fn real_ou05a_frame_x_has_we400_turret_and_muzzle() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let bytes = match assets.read_path(WE400_UNIT_SKELETON) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过真资产测试：读不到 {WE400_UNIT_SKELETON}：{e}");
                return;
            }
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou05A_frame.x 应能被 fmt-x 解析");
        let names: Vec<&str> = sk.names().collect();
        for required in [WE400_TURRET_FRAME, WE400_MUZZLE_FRAMES[0]] {
            assert!(names.iter().any(|n| *n == required), "缺少帧 {required}：{names:?}");
        }
        let t = frame_pose(&sk.get(WE400_TURRET_FRAME).unwrap());
        let m = frame_pose(&sk.get(WE400_MUZZLE_FRAMES[0]).unwrap());
        // Round120 fmt-x 实解：炮塔与单管 muzzle 局部位置同为 (0,-5.874999,24.049988)。
        assert!(t.pos[0].abs() < 1e-4, "turret x={}", t.pos[0]);
        assert!((t.pos[1] + 5.875).abs() < 0.02, "turret y={}", t.pos[1]);
        assert!((t.pos[2] - 24.05).abs() < 0.02, "turret z={}", t.pos[2]);
        assert!(m.pos[0].abs() < 1e-4, "muzzle x={}", m.pos[0]);
        assert!((m.pos[1] - t.pos[1]).abs() < 1e-4, "muzzle y 应随炮塔：{:?}", m.pos);
        assert!((m.pos[2] - t.pos[2]).abs() < 1e-4, "muzzle 与炮塔局部位置一致：{:?}", m.pos);
        assert_eq!((t.forward, t.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), "炮塔局部前向/上向");
        assert_eq!((m.forward, m.up), ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]), "muzzle 无自带偏转");
        eprintln!("[WE400-REAL-ASSET] turret={t:?} muzzle={m:?} frames={}", names.len());
    }

    /// docs/271 §2.2 / P L83191–83210：WE400 `+184=0` 走零速简单提前，不进 `solve_lead_aim`。
    /// `aim = target.pos + (+216×0.5×target.speed)×target.forward`；本夹具：
    /// `[0,0,4000] + (1.0×0.5×200)×[1,0,0] = [100,0,4000]`，`lead_time` 不适用取 0。
    #[test]
    fn we400_zero_speed_aim_uses_simple_lead_not_bisection() {
        let mut inputs = we400_inputs([0.0, 0.0, 4000.0], 1000);
        inputs.target.speed = 200.0;
        inputs.target.forward = [1.0, 0.0, 0.0];
        let mut fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
        let t = fc.tick(&inputs, 1.0 / 60.0);
        assert!((t.aim[0] - 100.0).abs() < 1e-3, "零速简单提前 x 应=100，实际 {:?}", t.aim);
        assert_eq!(t.aim[1], 0.0);
        assert_eq!(t.aim[2], 4000.0, "提前只加在 target.forward 方向，不是目标位置");
        assert_ne!(t.aim, inputs.target.pos, "必须不是直瞄 target.pos");
        assert_eq!(t.lead_time, 0.0, "零速支不是二分求解，无迭代提前时间");
        assert_eq!(fc.aim, t.aim, "fc.aim 与返回值一致");
    }

    /// docs/271 §3.4 / P L81236–81248：零速即时命中的几何本体。
    ///
    /// 目标真实半径 200（夹具）→ 原版 `a4=target+48×0.5=100`：
    /// * 轴线穿过球心 → 命中，进入点在 `z=900`（`t=0.18`，段长 5000）；
    /// * 横向偏移 150：整球会命中但半半径不命中 → 钉住 `×0.5`；
    /// * 末端外 90 / 110：90 在端点进入半半径、110 不命中 → 钉住“有限线段”而非无限直线；
    /// * 起点后方 → 不命中（线段不外推）。
    #[test]
    fn we400_zero_speed_hit_geometry_uses_half_radius_and_finite_segment() {
        use super::super::weapon_shot::{zero_speed_cshot_hit, TargetSphere};
        let dir = [0.0, 0.0, 5000.0];
        let center = TargetSphere { center: [0.0, 0.0, 1000.0], radius: 200.0 };
        let hit = zero_speed_cshot_hit([0.0; 3], dir, &center).expect("轴线应命中半半径球");
        assert!((hit.t - 0.18).abs() < 1e-5, "进入参数 t=900/5000=0.18，实际 {}", hit.t);
        assert!((hit.pos[2] - 900.0).abs() < 1e-2, "进入点 z≈900，实际 {:?}", hit.pos);
        assert!(hit.closest_distance < 1e-3, "轴线过球心，最近距离≈0");

        let full_only = TargetSphere { center: [0.0, 150.0, 1000.0], radius: 200.0 };
        assert!(
            zero_speed_cshot_hit([0.0; 3], dir, &full_only).is_none(),
            "横向 150 落在整球 R=200 内、但超出原版半半径 R/2=100，必须不命中"
        );
        let just_inside = TargetSphere { center: [0.0, 99.9, 1000.0], radius: 200.0 };
        assert!(zero_speed_cshot_hit([0.0; 3], dir, &just_inside).is_some(), "99.9<100 应命中");
        let just_outside = TargetSphere { center: [0.0, 100.1, 1000.0], radius: 200.0 };
        assert!(zero_speed_cshot_hit([0.0; 3], dir, &just_outside).is_none(), "100.1>100 不命中");

        let end_inside = TargetSphere { center: [0.0, 0.0, 5090.0], radius: 200.0 };
        let near_end = zero_speed_cshot_hit([0.0; 3], dir, &end_inside).expect("线段末端距球心 90<100 应命中");
        assert!((near_end.t - 0.998).abs() < 1e-4, "球心 5090、半半径 100 → 进入点 4990 → t=0.998，实际 {}", near_end.t);
        let touches_at_end = TargetSphere { center: [0.0, 0.0, 5100.0], radius: 200.0 };
        let at_end = zero_speed_cshot_hit([0.0; 3], dir, &touches_at_end).expect("球面恰在 b 端点接触应命中");
        assert!((at_end.t - 1.0).abs() < 1e-4, "只在 b 端点接触，t 必须=1，实际 {}", at_end.t);
        assert!((at_end.pos[2] - 5000.0).abs() < 1e-2, "命中点=线段终点 b，实际 {:?}", at_end.pos);
        let beyond_end = TargetSphere { center: [0.0, 0.0, 5101.0], radius: 200.0 };
        assert!(
            zero_speed_cshot_hit([0.0; 3], dir, &beyond_end).is_none(),
            "球心在终点外 101>100，无限直线会命中但有限线段不得命中"
        );
        let behind = TargetSphere { center: [0.0, 0.0, -150.0], radius: 200.0 };
        assert!(zero_speed_cshot_hit([0.0; 3], dir, &behind).is_none(), "起点后方不命中");
    }

    /// docs/271 §3.2/§3.3：PI1004→MU201 的 `4751E0` 真 f32 路径。
    ///
    /// 表值威力 2000；`v17=1.10≥1.0` → E+68=E+72=1 确定；
    /// `raw=((1+1)×2000×0.40)×((1?0.50:0)+1)×1.0 = 2400` → dmg 2400。
    #[test]
    fn we400_damage_vs_mu201_is_2400_from_power_2000() {
        use super::super::weapon_shot::{damage_4751e0_int, raw_4751e0_with, v53_coeff};
        let (src, tgt) = we400_mu201_coeffs();
        let v17 = src.a968 + src.a960 + src.sp_ratio_a564;
        assert!((v17 - 1.10).abs() < 1e-6, "PI1004 v17=1.10，实际 {v17}");
        assert!(v17 >= 1.0, "v17≥1.0 → E+68/E+72 必为 1/1（不是替代、不是随机）");
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → v53 恒 1.0");
        let raw = raw_4751e0_with(1, 1, WE400.power, &src, &tgt, v53);
        assert!((raw - 2400.0).abs() < 1e-3, "raw 应≈2400，实际 {raw}");
        assert_eq!(damage_4751e0_int(raw), 2400, "零成长标称 dmg=2400/发");
        assert_eq!(WE400.power, 2000.0, "表值威力仍是 2000；2400 来自同一公式的系数乘区");
        // 反向对照（同一公式，不是另一条路径）：E+68=0 → ×0.1 → 240；E+72=0 → 不计 A+964 → 1600。
        let raw_01 = raw_4751e0_with(0, 1, WE400.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_01), 240, "E+68=0 折价支 dmg=240");
        let raw_10 = raw_4751e0_with(1, 0, WE400.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_10), 1600, "E+72=0 支 dmg=1600");
        let raw_00 = raw_4751e0_with(0, 0, WE400.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_00), 160, "0/0 支 dmg=160");
    }

    /// docs/271 §4.2/§3.4 + docs/274：独立垂直切片 —— `ProfileFireControl` 单管实发 →
    /// `WeaponShots::spawn_from_profile_candidate` 生成零速事件 → 下一 tick 即时线段-球命中 →
    /// 同一 `4751E0` 结算；一发 raw=2400、HP 30000→27600；再次 advance 不重复扣血。
    ///
    /// 纯模块夹具：目标用真实 MU201 包围半径 166.476，但球心放在实际散布方向的 4000 处
    /// （保证确定性散布后的零速射线穿过球心）；不是实机世界矩阵/默认局。
    #[test]
    fn we400_profile_fire_to_mu201_hits_immediately_for_2400_once() {
        use super::super::weapon_shot::{
            DamageGate, ShotEnd, ShotTargetState, TargetSphere, WeaponShots,
            WE200_EVENT_HIT_CEFFECT, WE200_EVENT_HIT_SE,
        };
        let (src, tgt) = we400_mu201_coeffs();
        let dt = 1.0 / 60.0;
        let inputs = we400_inputs([0.0, 0.0, 4000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
        let mut shots = WeaponShots::default();
        let mut frame = 0u64;
        let mut fuel_spent = 0i64;
        while shots.spawned < 1 {
            frame += 1;
            assert!(frame < 40, "40 帧内应完成预热并实发");
            let tick = fc.tick(&inputs, dt);
            assert!(!tick.rng_nondeterministic, "PI1004 v17=1.10≥1.0 → E+68/E+72 确定");
            fuel_spent += tick.ammo_fuel_spent;
            for c in tick.candidates.iter().filter(|c| c.fired) {
                assert_eq!(c.barrel, 0, "WE400 单管，只有 barrel 0");
                assert_eq!((c.e68, c.e72), (1, 1), "PI1004 必为 1/1");
                assert!(c.rng_flags_certain && !c.rng_substituted, "不得标成 RNG 替代");
                assert!((tick.cooldown_after - 3.0).abs() < 1e-6, "每次成功发弹写 3.0s 冷却");
                let id = shots
                    .spawn_from_profile_candidate(c, frame, &WE400, &src, &tgt, c.barrel as u16)
                    .expect("fired 候选必须生成弹体");
                assert_eq!(id, shots.spawned - 1, "弹体 id 连续");
            }
        }
        assert_eq!(fuel_spent, 50, "一发扣 50 燃料");
        assert_eq!(shots.spawned, 1);
        let shot = &shots.shots[0];
        let e = &shot.event;
        assert_eq!(e.weapon_type, WE400_TYPE_CODE, "E+0 取 WE400.code（0x0400 未证，仅验透传）");
        assert_eq!(e.class_mask, 0x0C, "E+4 = WE400 #100/#101");
        assert_eq!(e.power, 2000.0, "E+8 = WE400 表值威力 2000");
        assert_eq!(e.fuel_cost, 50, "E+16 = WE400 #16");
        assert_eq!(e.speed, 0.0, "E+20 = WE400 #17 零弹速");
        assert_eq!(e.max_age, 1.0, "E+48 = WE400 #19");
        assert_eq!(e.range, 5000.0, "E+136 = WE400 #11");
        assert_eq!(e.range_dir.len(), 3);
        assert_eq!(e.hit_ceffect, WE400_HIT_CEFFECT, "WE400 #52 SmallBeam");
        assert_eq!(e.hit_ceffect, "SLG_EFFECT_HIT_SmallBeam000");
        assert_eq!(e.hit_se, WE400_HIT_SE_SYMBOL, "WE400 #9 hit01");
        assert_eq!(e.hit_se, "SLGSE_hit01_");
        assert_ne!(e.hit_ceffect, WE200_EVENT_HIT_CEFFECT, "不得沿用 WE200/WE100 的 SmallShell");
        assert_ne!(e.hit_se, WE200_EVENT_HIT_SE, "不得沿用 WE670/WE200 的 hit05");
        assert_eq!((shot.speed, shot.range, shot.max_age), (0.0, 5000.0, 1.0));
        assert_eq!(shot.end, ShotEnd::Active, "刚生成 age=0，等待下一 tick 的零速命中判定");

        // 让真实 MU201 半径球心落在确定性散布后的零速射线上（纯模块夹具几何）。
        let d = e.dir;
        let mut target = ShotTargetState {
            alive: true,
            sphere: TargetSphere {
                center: [d[0] * 4000.0, d[1] * 4000.0, d[2] * 4000.0],
                radius: 166.476,
            },
            hp: 30000,
            max_hp: 30000,
        };
        let gate = DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 };
        let hit_frame = frame + 1;
        let new_hits = shots.advance(dt, hit_frame, 1, &mut target, &gate, None);
        assert_eq!(new_hits.len(), 1, "零弹速下一 tick 即命中一次，无需飞行");
        assert_eq!(shots.hits, 1);
        assert_eq!(shots.hits_hp_applied, 1, "扣血门打开，实扣");
        assert_eq!(shots.hit_formula_damage_total, 2400, "公式伤害 2400");
        assert_eq!(shots.hit_damage_total, 2400, "HP 实扣 2400");
        assert_eq!(target.hp, 27600, "MU201 30000→27600");
        assert!(target.alive, "未击毁");
        assert_eq!(shots.expired_range, 0, "零速即时命中，不应计 Range 失效");
        let hit = shots.hit_log[0].clone();
        assert!((hit.raw - 2400.0).abs() < 1e-3, "hit raw={}", hit.raw);
        assert_eq!(hit.dmg, 2400, "hit dmg=2400（不是表值 2000）");
        assert_eq!((hit.e68, hit.e72), (1, 1), "确定 1/1");
        assert_eq!(hit.speed, 0.0, "零弹速");
        assert_eq!(hit.traveled, 0.0, "无飞行距离");
        assert_eq!(hit.hit_frame, hit_frame);
        assert_eq!(hit.age, dt, "命中时 age=dt（生成当 tick age=0）");
        assert_eq!(hit.hp_before, 30000);
        assert_eq!(hit.hp_after, 27600);
        assert!(hit.gate_open && hit.hp_applied && !hit.killed);
        let after_hit = &shots.shots[0];
        assert_eq!(after_hit.end, ShotEnd::Hit, "首次命中后不再参与后续结算");
        assert!(!after_hit.active);
        assert_eq!(after_hit.pos, [0.0; 3], "CShot+500 不移动到命中点");
        assert_eq!(after_hit.traveled, 0.0);

        // 再推进：已命中弹体 inactive；原版由 +528=1 锁住，不会二次扣血。
        let again = shots.advance(dt, hit_frame + 1, 1, &mut target, &gate, None);
        assert!(again.is_empty(), "不得重复命中");
        assert_eq!(shots.hits, 1);
        assert_eq!(target.hp, 27600, "HP 不得二次扣减");
        eprintln!(
            "[WE400-HIT] spawned={} hits={} formula_total={} hp_applied_total={} mu201_hp={} raw={} dmg={} age={}",
            shots.spawned,
            shots.hits,
            shots.hit_formula_damage_total,
            shots.hit_damage_total,
            target.hp,
            hit.raw,
            hit.dmg,
            hit.age
        );
    }

    /// docs/271 §3.4：零速支**未命中**时不得扣血/生成 hit 记录；CShot 原地保留（不位移、
    /// `traveled` 恒 0），到 `+84=E+48=1.0s` 寿命才失效（`ShotEnd::MaxAge`，不是 Range）。
    #[test]
    fn we400_zero_speed_miss_retains_shot_then_expires_at_1s() {
        use super::super::weapon_shot::{
            DamageGate, ShotEnd, ShotTargetState, TargetSphere, WeaponShots,
        };
        let (src, tgt) = we400_mu201_coeffs();
        let dt = 1.0 / 60.0;
        let inputs = we400_inputs([0.0, 0.0, 4000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
        let mut shots = WeaponShots::default();
        let mut frame = 0u64;
        while shots.spawned < 1 {
            frame += 1;
            assert!(frame < 40, "40 帧内应实发");
            let tick = fc.tick(&inputs, dt);
            for c in tick.candidates.iter().filter(|c| c.fired) {
                shots.spawn_from_profile_candidate(c, frame, &WE400, &src, &tgt, 0);
            }
        }
        let d = shots.shots[0].event.dir;
        // 横向偏 1000（>> 半半径 83.238）：零速射线必定未命中；目标 HP 不得变化。
        let mut target = ShotTargetState {
            alive: true,
            sphere: TargetSphere {
                center: [d[0] * 4000.0 + 1000.0, d[1] * 4000.0, d[2] * 4000.0],
                radius: 166.476,
            },
            hp: 30000,
            max_hp: 30000,
        };
        let gate = DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 };
        let mut ticks = 0u32;
        for _ in 0..90 {
            ticks += 1;
            let new_hits = shots.advance(dt, frame + u64::from(ticks), 1, &mut target, &gate, None);
            assert!(new_hits.is_empty(), "未命中不得产生 hit 记录");
            if !shots.shots[0].active {
                break;
            }
        }
        assert_eq!(shots.hits, 0, "未命中：hits=0");
        assert_eq!(shots.hits_hp_applied, 0);
        assert_eq!(shots.hit_formula_damage_total, 0);
        assert_eq!(shots.hit_damage_total, 0);
        assert_eq!(target.hp, 30000, "未命中不得扣血");
        assert_eq!(shots.expired_range, 0, "零速支不按累计飞行距离失效");
        assert_eq!(shots.expired_max_age, 1, "只按 1.0s 寿命失效一次");
        let shot = &shots.shots[0];
        assert_eq!(shot.end, ShotEnd::MaxAge);
        assert!(!shot.active);
        assert_eq!(shot.pos, [0.0; 3], "未命中仍停在 muzzle");
        assert_eq!(shot.traveled, 0.0);
        assert!(ticks >= 59 && ticks <= 62, "1.0s / dt(1/60) ≈ 60 tick，实际 {ticks}");
        assert!((shot.age - 1.0).abs() < 0.02, "失效时 age≈1.0，实际 {}", shot.age);
        eprintln!(
            "[WE400-MISS] hits={} expired_max_age={} ticks={} age={} end={:?} hp={}",
            shots.hits, shots.expired_max_age, ticks, shot.age, shot.end, target.hp
        );
    }

    /// docs/271 §1.1：WE400 射程门 `[3500,5000]` 含端点；界外必须 Range 拒、不得发弹/扣燃料。
    #[test]
    fn we400_range_gate_is_inclusive_3500_to_5000() {
        for (distance, expect_fire) in [
            (3499.0_f32, false),
            (3500.0, true),
            (5000.0, true),
            (5001.0, false),
        ] {
            let mut fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
            let inputs = we400_inputs([0.0, 0.0, distance], 100);
            let mut saw = false;
            for _ in 0..20 {
                let t = fc.tick(&inputs, 1.0 / 60.0);
                if let Some(c) = t.candidates.first() {
                    saw = true;
                    assert_eq!(t.candidates.len(), 1, "WE400 单管，每候选节拍只有 barrel 0");
                    if expect_fire {
                        assert!(c.would_fire && c.fired, "distance={distance} 应通过射程门并实发");
                        assert_eq!(c.reject, None, "distance={distance}");
                        assert_eq!(t.ammo_fuel_spent, 50, "WE400 每发燃料 50");
                        assert_eq!(t.fuel_after, 50, "燃料 100→50");
                    } else {
                        assert!(!c.would_fire && !c.fired, "distance={distance} 不得发弹");
                        assert_eq!(c.reject, Some(RejectReason::Range), "distance={distance} 必须射程门拒");
                        assert_eq!(t.ammo_fuel_spent, 0, "射程拒不得扣燃料");
                        assert_eq!(t.fuel_after, 100, "射程拒燃料不变");
                    }
                    break;
                }
            }
            assert!(saw, "distance={distance} 20 帧内应产生候选");
        }
    }

    /// docs/271 §1.1/§3.1：WE400 单管、冷却 3s、每发扣 50 燃料；PI1004 的 RNG 双标志确定 1/1。
    ///
    /// 1ms 步长：0.1s 预热满 → 单管发；下次不得早于 3.0s 冷却（含 0.1s 预热节拍上界）。
    #[test]
    fn we400_cooldown_is_3s_single_barrel() {
        let dt = 0.001_f32;
        let inputs = we400_inputs([0.0, 0.0, 4000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE400_SLOT, WE400);
        let mut fired: Vec<(usize, f32)> = Vec::new();
        let mut fuel_spent = 0i64;
        let mut elapsed = 0.0_f32;
        for _ in 0..3300 {
            let t = fc.tick(&inputs, dt);
            elapsed += dt;
            assert!(!t.rng_nondeterministic, "PI1004 v17=1.10≥1.0 → RNG 双标志确定");
            for c in t.candidates.iter().filter(|c| c.fired) {
                assert_eq!(c.barrel, 0, "WE400 单管");
                assert_eq!((c.e68, c.e72), (1, 1), "PI1004 必为 1/1");
                assert!(c.rng_flags_certain && !c.rng_substituted, "不得标成 RNG 替代");
                assert!((t.cooldown_after - WE400_COOLDOWN).abs() < 1e-6, "每次成功发弹写 3.0s 冷却");
                fired.push((c.barrel, elapsed));
                fuel_spent += c.fuel_before - c.fuel_after;
            }
        }
        assert!(fired.len() >= 2, "3.3s 内应至少看到两发，实际 {fired:?}");
        assert!((fired[0].1 - 0.1).abs() < 0.002, "首发在预热满 0.1s，实际 {}", fired[0].1);
        let cooldown_obs = fired[1].1 - fired[0].1;
        assert!(
            cooldown_obs + 1e-4 >= WE400_COOLDOWN && cooldown_obs <= WE400_COOLDOWN + 0.11,
            "首发成功后到下一发实测 {cooldown_obs}s：不得早于 3.0s 冷却（上界含 0.1s 预热节拍）"
        );
        assert_eq!(fuel_spent, fired.len() as i64 * 50, "每发 50 燃料，共 {} 发", fired.len());
        assert!(fuel_spent >= 100, "至少两发 × 50 燃料");
        eprintln!(
            "[WE400-FIRE] fired={:?} cooldown_gap_obs={cooldown_obs}s fuel_spent={fuel_spent}",
            &fired[..fired.len().min(4)]
        );
    }
}

#[cfg(test)]
mod we821_tests {
    use super::*;

    fn pose(pos: [f32; 3], forward: [f32; 3], up: [f32; 3]) -> FramePose {
        FramePose { pos, forward, up }
    }

    /// WE821 / UN1520 槽0 直线夹具：炮塔与两根 muzzle 都在原点朝 +Z；目标 MU201 类码 CL11
    /// （选择表 17 → 位值 4，与 WE821 mask 0x0C 相交）。`owner_rng_threshold_sum=0.10` 是
    /// PI1500 真值（A+968=0 + A+960=0.10 + A+564=0）→ v17<1.0，RNG 双标志非确定。
    fn we821_inputs(target_pos: [f32; 3], fuel: i64) -> ProfileTickInputs {
        ProfileTickInputs {
            turret: pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            muzzles: vec![
                pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
                pose([0.0; 3], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
            ],
            target: WeaponTarget {
                pos: target_pos,
                speed: 0.0,
                forward: [1.0, 0.0, 0.0],
                class_selector: 17, // MU201 CL11 → 位值 4
                target_1192_positive: true,
            },
            // docs/277 §1.3：MU104/MU105（UN1520）的 pilot 是 PI1500 → owner_type = unit+432 = 0x1500。
            owner_type: 0x1500,
            paused_448: false,
            paused_452: false,
            special_weapon64: false,
            fuel,
            fire_gate_closed: false,
            owner_rng_threshold_sum: 0.10, // PI1500：a968 0 + a960 .10 + A+564 0
        }
    }

    /// PI1500（MU104/MU105）攻击系数 / MU201 受方系数（docs/271 §3.3；零成长新档真值）。
    fn pi1500_mu201_coeffs() -> (
        super::super::weapon_shot::We200SourceCoeffs,
        super::super::weapon_shot::We200TargetCoeffs,
    ) {
        use super::super::weapon_shot::{We200SourceCoeffs, We200TargetCoeffs};
        (
            We200SourceCoeffs {
                sp_ratio_a564: 0.0, // PI1500 #4=0 → SP 倍率 0
                a960: 0.10,         // PI1500 #5
                a964: 0.50,         // PI1500 #6（原值，不合并）
                a968: 0.0,          // PI1500 #7
                attack_a988: 0.70,  // PI1500 #13=0.70；#14=0 → 不合并
            },
            We200TargetCoeffs {
                sp_ratio_t564: 0.0,
                armor_t948: 0,
                defense_t980: 0.0,
                t952: 1.0,
            },
        )
    }

    /// docs/271 §1.1/§1.2/§1.3/§1.4/§3.1：WE821 profile 逐字段等于表值。
    ///
    /// `code=0x0821` 是未证推断，**不是表值断言**；只验 profile.code 透传的是该暂用常量。
    #[test]
    fn we821_profile_matches_real_table() {
        assert_eq!(
            we821_inputs([0.0, 0.0, 3000.0], 1000).owner_type,
            0x1500,
            "docs/277 §1.3：MU104/MU105 = PI1500 → unit+432 = 0x1500（不是 0x1000）"
        );
        assert_eq!(WE821_SLOT, 0, "UN1520 槽0");
        assert_eq!(WE821.barrel_count, 2, "UN1520 槽0 #309=2 管");
        assert_eq!(WE821.stagger, 0.33, "UN1520 槽0 #306=330 → 0.33s 错峰");
        assert_eq!(WE821.cooldown, 5.0, "WE821 #13 冷却 5s");
        assert_eq!(WE821.power, 3000.0, "WE821 #14 表值威力 3000（不是最终伤害）");
        assert_eq!(WE821.fuel_cost, 1, "WE821 #16 每发燃料 1");
        assert_eq!(WE821.bullet_speed, 300.0, "WE821 #17 弹速/初速 300");
        assert_eq!(WE821.lead_max, 20.0, "WE821 #19 寿命 20s");
        assert!((WE821.tolerance_rad.to_degrees() - 30.0).abs() < 1e-4, "WE821 #10 容差 30°");
        assert_eq!(WE821.spread_rad, 0.0, "WE821 #30 散布半角 0°");
        assert_eq!(WE821.min_range, 2000.0, "WE821 #12 最小射程 2000");
        assert_eq!(WE821.max_range, 4000.0, "WE821 #11 最大射程 4000");
        assert_eq!(WE821.class_mask, 0x0C, "WE821 #100/#101=CL11/CL12 → 0x0C");
        assert_eq!(class_selector_bit(17) & WE821.class_mask, 4, "CL11 → 4 ∈ 0x0C");
        assert_eq!(class_selector_bit(18) & WE821.class_mask, 8, "CL12 → 8 ∈ 0x0C");
        assert_eq!(class_selector_bit(2) & WE821.class_mask, 0, "CL02 不在 WE821 掩码内");
        assert!((WE821.turn_rate.to_degrees() - 20.0).abs() < 1e-4, "WE821 #18 弹体转向 20°/s");
        assert!(WE821.missile_like, "WE821 是制导导弹（+188>1e-4）");
        assert_eq!(WE821.turret_rate, 0.0, "UN1520 槽0 #301=0 → 479560 立即返回（不是弹体转向）");
        assert_eq!(
            (WE821.turret_yaw_limit, WE821.turret_pitch_hi, WE821.turret_pitch_lo),
            (0.0, 0.0, 0.0),
            "UN1520 槽0 #302..#304 全 0"
        );
        assert_eq!(WE821_UNIT_SKELETON, "ou22A_frame.x", "UN1520 #20 骨架");
        assert_eq!(WE821_TURRET_FRAME, "ou22_Turret_01", "UN1520 槽0 炮塔帧");
        assert_eq!(WE821_MUZZLE_FRAMES, ["muzzle01_1", "muzzle01_2"], "UN1520 槽0 两管 muzzle");

        assert_eq!(WE821.muzzle_ceffect, "SLG_EFFECT_MUZZLE_LargeBeam001", "WE821 #50");
        assert_eq!(WE821.hit_ceffect, "SLG_EFFECT_HIT_LargeExplosion000", "WE821 #52");
        assert_eq!(WE821.fire_se, "SLGSE_fire14_", "WE821 #8");
        assert_eq!(WE821.hit_se, "SLGSE_hit03_", "WE821 #9");
        assert_eq!(WE821.muzzle_ceffect, WE821_MUZZLE_CEFFECT);
        assert_eq!(WE821.hit_ceffect, WE821_HIT_CEFFECT);
        assert_eq!(WE821.fire_se, WE821_FIRE_SE_SYMBOL);
        assert_eq!(WE821.hit_se, WE821_HIT_SE_SYMBOL);
        // 不能沿用 WE200/WE202 的 MiddleExplosion / SmallShell 等。
        assert_ne!(WE821.hit_ceffect, super::super::weapon_shot::WE202_EVENT_HIT_CEFFECT);
        assert_ne!(WE821.muzzle_ceffect, "SLG_EFFECT_MUZZLE_LargeBeam002");
        assert_eq!(WE821.code, WE821_TYPE_CODE, "未证推断码仅透传，不是表值断言");
    }

    /// docs/271 §1.3：真资产 `ou22A_frame.x` 经 fmt-x 实解，必须含 `ou22_Turret_01` / 两 muzzle。
    /// docs/271 只做 ASCII_FOUND；本轮实解局部矩阵并打印（数值结论见 docs/275）。
    #[test]
    fn real_ou22a_frame_x_has_we821_turret_and_two_muzzles() {
        let Ok(assets) = crate::assets_source::Assets::open_default() else {
            eprintln!("跳过真资产测试：Assets::open_default 不可用");
            return;
        };
        let bytes = match assets.read_path(WE821_UNIT_SKELETON) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("跳过真资产测试：读不到 {WE821_UNIT_SKELETON}：{e}");
                return;
            }
        };
        let sk = SkeletonFrames::from_x_bytes(&bytes).expect("ou22A_frame.x 应能被 fmt-x 解析");
        let names: Vec<&str> = sk.names().collect();
        for required in [WE821_TURRET_FRAME, WE821_MUZZLE_FRAMES[0], WE821_MUZZLE_FRAMES[1]] {
            assert!(names.iter().any(|n| *n == required), "缺少帧 {required}：{names:?}");
        }
        let t = frame_pose(&sk.get(WE821_TURRET_FRAME).unwrap());
        let m1 = frame_pose(&sk.get(WE821_MUZZLE_FRAMES[0]).unwrap());
        let m2 = frame_pose(&sk.get(WE821_MUZZLE_FRAMES[1]).unwrap());
        for (label, p) in [("turret", t), ("muzzle1", m1), ("muzzle2", m2)] {
            assert!(p.pos.iter().all(|v| v.is_finite()), "{label} pos 非有限：{:?}", p.pos);
            assert!(p.forward.iter().all(|v| v.is_finite()), "{label} forward 非有限");
            assert!(p.up.iter().all(|v| v.is_finite()), "{label} up 非有限");
        }
        let close = |a: [f32; 3], b: [f32; 3], tol: f32| {
            a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() <= tol)
        };
        // Round121 fmt-x 实解（_tmp/round121_we821_targeted.log）：炮塔在原点；两 muzzle 不同姿态：
        // muzzle1 前向 +Z；muzzle2 位于 (0,-54.5,79.79379)、前向带俯仰 (0,-0.315649,0.948876)。
        assert!(close(t.pos, [0.0, 0.0, 0.0], 0.02), "turret pos={:?}", t.pos);
        assert!(close(t.forward, [0.0, 0.0, 1.0], 1e-4), "turret forward={:?}", t.forward);
        assert!(close(t.up, [0.0, 1.0, 0.0], 1e-4), "turret up={:?}", t.up);
        assert!(close(m1.pos, [0.0, -6.75, 179.4185], 0.02), "muzzle1 pos={:?}", m1.pos);
        assert!(close(m1.forward, [0.0, 0.0, 1.0], 1e-4), "muzzle1 forward={:?}", m1.forward);
        assert!(close(m1.up, [0.0, 1.0, 0.0], 1e-4), "muzzle1 up={:?}", m1.up);
        assert!(close(m2.pos, [0.0, -54.5, 79.79379], 0.02), "muzzle2 pos={:?}", m2.pos);
        assert!(close(m2.forward, [0.0, -0.315649, 0.948876], 5e-4), "muzzle2 forward={:?}", m2.forward);
        assert!(close(m2.up, [0.0, 0.948876, 0.315649], 5e-4), "muzzle2 up={:?}", m2.up);
        assert!((m1.pos[1] - m2.pos[1]).abs() > 1.0, "两 muzzle 是不同命名帧（位置不同）");
        eprintln!(
            "[WE821-REAL-ASSET] frames={} turret={t:?} muzzle1={m1:?} muzzle2={m2:?}",
            names.len()
        );
    }

    /// docs/271 §2.2：`+188=20°/s>1e-4` 且 `+184=300≥1e-4` → 479090 非提前量直瞄 `target.pos`；
    /// 即便目标运动/有 forward，也不调用 10 次二分、不把 216×0.5×speed 加到 aim 上。
    #[test]
    fn we821_aim_is_direct_target_pos_not_lead_or_zero_speed() {
        let mut inputs = we821_inputs([0.0, 0.0, 4000.0], 1000);
        inputs.target.speed = 200.0;
        inputs.target.forward = [1.0, 0.0, 0.0];
        let mut fc = ProfileFireControl::from_profile(WE821_SLOT, WE821);
        let t = fc.tick(&inputs, 1.0 / 60.0);
        assert_eq!(t.aim, inputs.target.pos, "导弹直瞄 target.pos，不加提前量");
        assert_eq!(t.lead_time, 0.0, "非二分分支，无迭代提前时间");
        assert_eq!(fc.aim, t.aim);
    }

    /// docs/271 §1.1/§3.1 + docs/275：两管错峰 0.33s、冷却 5.0s、每发燃料 1；PI1500 `v17=0.10`
    /// → 每个候选必须明确标 `rng_substituted=true` / `rng_flags_certain=false`；1/1 只是替代分支。
    /// 1ms 步长：错峰观测含 1 tick 相位（与 WE100/WE400 同一测量口径：obs+dt≈配置值）。
    #[test]
    fn we821_two_barrels_stagger_0_33s_and_cooldown_is_5s_substituted() {
        let dt = 0.001_f32;
        let inputs = we821_inputs([0.0, 0.0, 4000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE821_SLOT, WE821);
        let mut fired: Vec<(usize, f32)> = Vec::new();
        let mut fuel_spent = 0i64;
        let mut elapsed = 0.0_f32;
        for _ in 0..6600 {
            let t = fc.tick(&inputs, dt);
            elapsed += dt;
            assert!(t.rng_nondeterministic, "PI1500 v17=0.10<1.0 → RNG 双标志非确定");
            for c in t.candidates.iter().filter(|c| c.fired) {
                assert_eq!((c.e68, c.e72), (1, 1), "当前确定性替代分支取 1/1");
                assert!(!c.rng_flags_certain && c.rng_substituted, "必须显式标为替代，不能声称确定");
                assert!((t.cooldown_after - WE821_COOLDOWN).abs() < 1e-6, "每次成功发弹写 5.0s 冷却");
                assert_eq!(c.fuel_before - c.fuel_after, 1, "每发扣 1 燃料");
                fired.push((c.barrel, elapsed));
                fuel_spent += t.ammo_fuel_spent;
            }
        }
        assert!(fired.len() >= 4, "6.6s 内至少两轮四发，实际 {fired:?}");
        assert_eq!(
            fired.iter().take(4).map(|x| x.0).collect::<Vec<_>>(),
            vec![0, 1, 0, 1],
            "两管按 barrel 0→1 错峰，下一轮再 0→1"
        );
        assert!((fired[0].1 - 0.1).abs() < 0.002, "预热满 0.1s 首管发，实际 {}", fired[0].1);
        let stagger_obs = fired[1].1 - fired[0].1;
        assert!(
            (stagger_obs + dt - WE821_STAGGER).abs() < 0.002,
            "错峰实测 {stagger_obs}s（+dt 相位）应≈0.33s"
        );
        assert!(stagger_obs < WE821_STAGGER, "定时器 1ms 步进实测略短于连续配置，仍按上界钉住");
        let second_cycle_gap = fired[2].1 - fired[1].1;
        assert!(
            second_cycle_gap + 1e-4 >= WE821_COOLDOWN && second_cycle_gap <= WE821_COOLDOWN + 0.11,
            "第二管成功后到下一轮首管实测 {second_cycle_gap}s：≥5.0s 冷却（上界含 0.1s 预热节拍）"
        );
        assert_eq!(fuel_spent, fired.len() as i64, "每发 1 燃料，共 {} 发", fired.len());
        eprintln!(
            "[WE821-FIRE] fired={:?} stagger_obs={stagger_obs}s second_cycle_gap={second_cycle_gap}s fuel_spent={fuel_spent} rng_substituted=true",
            &fired[..fired.len().min(4)]
        );
    }

    /// docs/271 §1.1：射程门 `[2000,4000]` 含端点；界外必须 Range 拒，不扣燃料。
    #[test]
    fn we821_range_gate_is_inclusive_2000_to_4000() {
        for (distance, expect_fire) in [
            (1999.9_f32, false),
            (2000.0, true),
            (4000.0, true),
            (4000.1, false),
        ] {
            let mut fc = ProfileFireControl::from_profile(WE821_SLOT, WE821);
            fc.preheat = 0.099; // 首帧预热到点 → 当帧重装并让 barrel0 到期
            let inputs = we821_inputs([0.0, 0.0, distance], 100);
            let t = fc.tick(&inputs, 1.0 / 60.0);
            let c = t.candidates.first().expect("首帧应产生 barrel0 候选");
            if expect_fire {
                assert!(c.would_fire && c.fired, "distance={distance} 应过射程门并实发");
                assert_eq!(c.reject, None, "distance={distance}");
                assert_eq!(t.ammo_fuel_spent, 1, "每发燃料 1");
                assert_eq!(t.fuel_after, 99, "燃料 100→99");
            } else {
                assert!(!c.would_fire && !c.fired, "distance={distance} 不得发弹");
                assert_eq!(c.reject, Some(RejectReason::Range), "distance={distance} 必须射程门拒");
                assert_eq!(t.ammo_fuel_spent, 0, "射程拒不得扣燃料");
                assert_eq!(t.fuel_after, 100, "射程拒燃料不变");
            }
        }
    }

    /// docs/271 §3.2/§3.3：PI1500→MU201 的 4751E0 真 f32 路径。
    ///
    /// 表值威力 3000；`v17=0.10<1.0` → RNG 非确定。**只把 1/1 当既有政策的确定性替代分支**：
    /// `(1×3000×0.70)×(0.50+1)×1.0=3150`；同式反向对照 0/1→315、1/0→2100、0/0→210。
    /// 不声称 3150 是原版必然，也不把 3000/3150 混为同一个数。
    #[test]
    fn we821_damage_vs_mu201_substituted_1_1_branch_is_3150() {
        use super::super::weapon_shot::{damage_4751e0_int, raw_4751e0_with, v53_coeff};
        let (src, tgt) = pi1500_mu201_coeffs();
        let v17 = src.a968 + src.a960 + src.sp_ratio_a564;
        assert!((v17 - 0.10).abs() < 1e-6, "PI1500 v17=0.10，实际 {v17}");
        assert!(v17 < 1.0, "v17<1.0 → E+68/E+72 非确定，不得当确定 1/1");
        let v53 = v53_coeff(1.0, tgt.t952, None).expect("T+952=1.0 → v53 恒 1.0");
        let raw = raw_4751e0_with(1, 1, WE821.power, &src, &tgt, v53);
        assert!((raw - 3150.0).abs() < 1e-3, "1/1 替代分支 raw 应≈3150，实际 {raw}");
        assert_eq!(damage_4751e0_int(raw), 3150, "1/1 替代分支 dmg=3150/发");
        assert_eq!(WE821.power, 3000.0, "表值威力仍是 3000；3150 来自同一公式的系数乘区");
        let raw_01 = raw_4751e0_with(0, 1, WE821.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_01), 315, "E+68=0 折价支 dmg=315");
        let raw_10 = raw_4751e0_with(1, 0, WE821.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_10), 2100, "E+72=0 不计 A+964 支 dmg=2100");
        let raw_00 = raw_4751e0_with(0, 0, WE821.power, &src, &tgt, v53);
        assert_eq!(damage_4751e0_int(raw_00), 210, "0/0 支 dmg=210（3150 不是必然）");
        eprintln!(
            "[WE821-DMG] v17={v17} raw(1/1)={raw} dmg(1/1)=3150 dmg(0/1)=315 dmg(1/0)=2100 dmg(0/0)=210"
        );
    }

    /// docs/271 §4.2 + docs/275：完整纯模块垂直切片 —— `ProfileFireControl(WE821)` 两管错峰实发
    /// → `We821Missiles::spawn_from_candidate`（事件取 WE821 profile）→ 制导飞行 → 线段-球命中
    /// → 同一 4751E0 公式。PI1500 的 1/1 是显式替代分支：每发 3150，两发实扣 6300，
    /// MU201 HP 30000→23700；不重复扣血。
    ///
    /// 纯模块夹具：MU201 真实包围半径 166.476，球心在 [0,0,4000] 的弹道直线上；不是实机世界矩阵。
    #[test]
    fn we821_profile_fire_to_mu201_hits_for_3150_each_substituted() {
        use super::super::weapon_shot::{
            DamageGate, ShotEnd, ShotTargetState, TargetSphere, We821Missiles,
            WE821_INITIAL_SPEED,
        };
        let (src, tgt) = pi1500_mu201_coeffs();
        let dt = 1.0 / 60.0;
        // 目标放在最小射程端点 2000：两枚导弹在 5s 冷却后的第二波之前命中，
        // 让本测试只观察同一轮的两管（barrel 0→1），不混入第二波。
        let inputs = we821_inputs([0.0, 0.0, 2000.0], 1000);
        let mut fc = ProfileFireControl::from_profile(WE821_SLOT, WE821);
        fc.preheat = 0.099; // 首帧预热到点，便于 1200 帧窗口内跑完整弹道
        let mut sys = We821Missiles::default();
        let tp = [0.0, 0.0, 2000.0];
        let rot_id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut target = ShotTargetState {
            alive: true,
            sphere: TargetSphere { center: tp, radius: 166.476 },
            hp: 30000,
            max_hp: 30000,
        };
        let gate = DamageGate { ctx_8852: 0, target_1440: 0x20, target_1180: 0 };
        let mut spawned_barrels: Vec<usize> = Vec::new();
        let mut spawned_frames: Vec<u64> = Vec::new();
        let mut fuel_spent = 0i64;
        let mut hit_events = 0usize;
        for frame in 1..=1200u64 {
            // 先推进旧弹，再跑火控/生成新弹：新弹 age=0 当 tick 不前进（同 scene 顺序）。
            let hits = sys.advance(dt, frame, 1, &mut target, tp, rot_id, &gate, None);
            hit_events += hits.len();
            let tick = fc.tick(&inputs, dt);
            assert!(tick.rng_nondeterministic, "PI1500 v17=0.10<1.0：全程必须标 RNG 非确定");
            fuel_spent += tick.ammo_fuel_spent;
            for c in tick.candidates.iter().filter(|c| c.fired) {
                assert_eq!((c.e68, c.e72), (1, 1), "仅验证显式替代分支的 1/1");
                assert!(!c.rng_flags_certain && c.rng_substituted, "必须标为替代");
                assert!((tick.cooldown_after - 5.0).abs() < 1e-6, "成功发弹写 5s 冷却");
                let id = sys
                    .spawn_from_candidate(c, frame, &src, &tgt, c.barrel as u16, 166.476)
                    .expect("fired 候选必须生成 WE821 导弹");
                assert_eq!(id, sys.spawned - 1, "弹体 id 连续");
                spawned_barrels.push(c.barrel);
                spawned_frames.push(frame);
            }
            if sys.hits >= 2 {
                break;
            }
        }
        assert_eq!(sys.spawned, 2, "两管各一发");
        assert_eq!(spawned_barrels, vec![0, 1], "按 barrel 0→1 错峰实发");
        assert_eq!(hit_events, 2, "两发各命中一次");
        assert_eq!(sys.hits, 2);
        assert_eq!(sys.hits_hp_applied, 2);
        assert_eq!(sys.hits_gate_closed, 0);
        assert_eq!(fuel_spent, 2, "两发共扣 2 燃料（每发 1）");
        assert_eq!(sys.hit_formula_damage_total, 6300, "2×3150 公式伤害");
        assert_eq!(sys.hit_damage_total, 6300, "HP 实扣 6300");
        assert_eq!(target.hp, 23700, "MU201 30000→23700");
        assert!(target.alive, "两发未击毁");
        assert_eq!(sys.expired_max_age, 0);
        assert_eq!(sys.expired_target_dead, 0);
        assert!(sys.missiles.iter().all(|m| !m.active && m.end == ShotEnd::Hit), "两弹均以 Hit 结束");
        let h0 = sys.hit_log[0].clone();
        let h1 = sys.hit_log[1].clone();
        assert_eq!((h0.hp_before, h0.hp_after), (30000, 26850));
        assert_eq!((h1.hp_before, h1.hp_after), (26850, 23700));
        for (i, h) in [&h0, &h1].iter().enumerate() {
            assert_eq!(h.dmg, 3150, "hit[{i}] 1/1 替代分支 dmg=3150");
            assert!((h.raw - 3150.0).abs() < 1e-3, "hit[{i}] raw={}", h.raw);
            assert_eq!((h.e68, h.e72), (1, 1), "hit[{i}] 替代分支 1/1");
            assert_eq!(h.power, 3000.0, "hit[{i}] 公式输入仍是表值 3000");
            assert!(h.hp_applied && h.gate_open && !h.killed, "hit[{i}]");
            assert!(h.age < WE821.lead_max, "hit[{i}] 命中前于 20s 寿命：age={}", h.age);
            assert!(h.speed >= 300.0 - 1e-4 && h.speed <= 600.0 + 1e-4, "hit[{i}] speed={}", h.speed);
        }
        for (i, m) in sys.missiles.iter().enumerate() {
            assert!(m.speed > 0.0, "missile[{i}] 已推进");
            assert_eq!(m.spawn_pos, [0.0; 3], "missile[{i}] 出生在 muzzlePos");
            assert_eq!(m.event.weapon_type, WE821_TYPE_CODE, "missile[{i}] E+0 透传未证推断码");
            assert_eq!(m.event.class_mask, 0x0C, "missile[{i}] E+4 = mask");
            assert_eq!(m.event.power, 3000.0, "missile[{i}] E+8 = WE821 #14");
            assert_eq!(m.event.fuel_cost, 1, "missile[{i}] E+16");
            assert_eq!(m.event.speed, WE821_INITIAL_SPEED, "missile[{i}] E+20 = 300 初速");
            assert_eq!(m.event.max_age, 20.0, "missile[{i}] E+48 = 20s 寿命");
            assert_eq!(m.event.range, 4000.0, "missile[{i}] E+136 = max range");
            assert_eq!(m.event.hit_ceffect, "SLG_EFFECT_HIT_LargeExplosion000");
            assert_eq!(m.event.hit_se, "SLGSE_hit03_");
            assert_eq!(m.dir, we202_norm_public(m.dir), "missile[{i}] dir 保持单位向量");
        }
        // 命中后再推进：不得二次扣血。
        let again = sys.advance(dt, 1201, 1, &mut target, tp, rot_id, &gate, None);
        assert!(again.is_empty());
        assert_eq!(sys.hits, 2);
        assert_eq!(target.hp, 23700);
        eprintln!(
            "[WE821-HIT] spawned={} hits={} hp_applied={} formula_total={} hp_total={} mu201_hp={} raws=[{},{}] dmg=[{},{}] spawned_frames={:?} hit_ages=[{},{}] speed_at_hit=[{},{}] rng_substituted=true",
            sys.spawned,
            sys.hits,
            sys.hits_hp_applied,
            sys.hit_formula_damage_total,
            sys.hit_damage_total,
            target.hp,
            h0.raw,
            h1.raw,
            h0.dmg,
            h1.dmg,
            spawned_frames,
            h0.age,
            h1.age,
            h0.speed,
            h1.speed
        );
    }

    fn we202_norm_public(v: [f32; 3]) -> [f32; 3] {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if l > 1e-20 { [v[0] / l, v[1] / l, v[2] / l] } else { v }
    }
}
