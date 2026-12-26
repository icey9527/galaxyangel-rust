//! docs/227 §1–2：**无避碰单舰真实移动子集**（仅 `debug-tools` 的 `--cam-script m2approach` 使用）。
//!
//! 这是把原版 UN1002（MU101）机动公式**按伪 C 逐分支**落成的纯状态/纯函数模块，**不是完整 1:1 移动**：
//!
//! | 已实现（对齐伪 C 行号，`reverse/ida_pseudo/GA_chs_window.c`） | 明确省略 / 仅保留语义位 |
//! |---|---|
//! | `47A6C0` ctor：UN1002 `#110..#134` → `+876..+940`、f32 斜率/截距 `+908/+912/+916/+920`（L84507-84531） | 位图/外观/武器/机师文本等其余 ctor 字段 |
//! | `47DBB0`：ω_max、C、θ/dt 三档油门、朝向归一化、轴角旋转（L85877-86118） | `433440` 路径规划（L85979-85991）、路点队列 `+1376/+1380`、`1384..1392` 记录、`434160/4A336A` 的 4×4 全矩阵乘法（本模块只转 3×3 朝向行）、`47C9E0` 侧倾/小旋转、`47CBA0` 避碰位移（4112B）、到达判定 `4314A0`、`+328` 备用朝向矩阵分支、`+436==2/19` 滚转注入、喊话 `4844C0` |
//! | `47E0B0` 加满油门直飞（L86120-86162）/ `47E170` 刹车（L86164-86194） | 路点清空循环、`47C9E0`/`47CBA0` |
//! | `455C20` 普通分支（`+420==0`）：旧速度位移 + 端点/越界夹积分（L59950-60098） | `+420!=0` 残余冲量分支、`+360` 地形/碰撞、`+376` 爆炸冲量、外观/音效/尾迹 |
//! | `47EAA0` 宏观步的 y 夹 `[-4900,4900]` 与 `0x1000` 类燃料累计/扣油（L87532-87556） | 0.5s 自动反击、受击冲量、每武器 `478690`、矩阵同步的 4×4 细节 |
//! | `489E50` 三状态机 + 0.1s 决策节拍（L94992-95232），`task+64` 直线距离、Lead=`Tpos+2·vT·FT` | 目标句柄表（`+52/+56` 由 `valid` 代替）、`472550` 追踪/指示、`4844C0` 喊话；`target+48` 语义未证 → [`MoveTarget::flag_48`] 恒 0（状态 1→2 只走 `near=800` 条件） |
//!
//! 目标 MU201 静止：`speed=0` → Lead 恒等于 `pos`。`4847C0`/普通武器链**未实现**（调用方只做交接计数）；
//! `451E30→4520C0` 是另一条特殊束路径，本模块不调用它。坐标系/初值由调用方（au 帧世界矩阵）提供。
//!
//! 所有状态/运算用 f32（与原版字段 dword float 一致）；分支比较顺序按伪 C 原样保留（含
//! `0.33333334/0.66666669` 阈值常量与 `1e-4` 端点判定）。

/// UN1002 的浮点字段真值（docs/227 §1 `47A6C0` L84507 起；`#110..#134` → `+876..+952`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MoveSpec {
    /// `#110` → `+876` 正常档速度下界。
    pub s_min_normal: f32,
    /// `#111` → `+880`（°）：`s_min_normal` 处的角速度 ω。
    pub omega_normal_at_min_deg: f32,
    /// `#112` → `+884` 正常档速度上界。
    pub s_max_normal: f32,
    /// `#113` → `+888`（°）：`s_max_normal` 处的角速度 ω。
    pub omega_normal_at_max_deg: f32,
    /// `#114` → `+892` 备用档速度下界。
    pub s_min_spare: f32,
    /// `#115` → `+896`（°）。
    pub omega_spare_at_min_deg: f32,
    /// `#116` → `+900` 备用档速度上界。
    pub s_max_spare: f32,
    /// `#117` → `+904`（°）。
    pub omega_spare_at_max_deg: f32,
    /// `#118` → `+928`：每 1000 距离耗油。
    pub fuel_per_1000: i64,
    /// `#119` → `+924`：A（油门/减速度，每档 ±200）。
    pub accel: f32,
    /// `#130` → `+936`：far 阈值（状态 0→1 / 2→0）。
    pub far: f32,
    /// `#131` → `+940`：near 阈值（状态 1→2）。
    pub near: f32,
    /// ctor `+908` = (ωmax−ωmin)/(s_max−s_min)，f32。
    pub slope_normal: f32,
    /// ctor `+912` = ωmin − slope·s_min，f32。
    pub intercept_normal: f32,
    /// ctor `+916`。
    pub slope_spare: f32,
    /// ctor `+920`。
    pub intercept_spare: f32,
}

impl MoveSpec {
    /// `47A6C0` L84507-84531 的 UN1002 真值；斜率/截距按 ctor 的 f32 运算顺序现算。
    pub(crate) fn un1002() -> Self {
        let s_min_normal = 100.0_f32;
        let s_max_normal = 650.0_f32;
        let omega_n_min = 100.0_f32.to_radians();
        let omega_n_max = 25.0_f32.to_radians();
        // ctor: v32 = +888 - +880; v33 = +884 - +876; v34 = v32 / v33; +908 = v34;
        //       +912 = +880 - v34 * +876
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 250.0_f32;
        let s_max_spare = 400.0_f32;
        let omega_s_min = 70.0_f32.to_radians();
        let omega_s_max = 40.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 100.0,
            s_max_normal,
            omega_normal_at_max_deg: 25.0,
            s_min_spare,
            omega_spare_at_min_deg: 70.0,
            s_max_spare,
            omega_spare_at_max_deg: 40.0,
            fuel_per_1000: 15,
            accel: 200.0,
            far: 4000.0,
            near: 800.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/277 §3 / docs/279：UN1001（MU100）的真值；斜率/截距按 ctor 的 f32 运算顺序现算。
    ///
    /// 真表 `Unit_AW1.idx` `#110..#134`（`_tmp/round123_mu100_probe.log`）：
    /// `#110=80, #111=70°, #112=500, #113=10°, #114=200, #115=50°, #116=300, #117=25°,
    ///  #118=10, #119=100, #120=0x33f, #130=4000, #131=500`。
    /// 与 UN1002 的差别是**原版表值**，不是调参（`A` 只有一半、`near=500`、ω 曲线不同）。
    /// `#132/#133/#134` 不在 `MoveSpec`，本轮不动。
    pub(crate) fn un1001() -> Self {
        let s_min_normal = 80.0_f32;
        let s_max_normal = 500.0_f32;
        let omega_n_min = 70.0_f32.to_radians();
        let omega_n_max = 10.0_f32.to_radians();
        // 与 ctor 同式：slope = (ωmax−ωmin)/(s_max−s_min)；intercept = ωmin − slope·s_min。
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 200.0_f32;
        let s_max_spare = 300.0_f32;
        let omega_s_min = 50.0_f32.to_radians();
        let omega_s_max = 25.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 70.0,
            s_max_normal,
            omega_normal_at_max_deg: 10.0,
            s_min_spare,
            omega_spare_at_min_deg: 50.0,
            s_max_spare,
            omega_spare_at_max_deg: 25.0,
            fuel_per_1000: 10,
            accel: 100.0,
            far: 4000.0,
            near: 500.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/280（Round126）：UN1004（MU102）的真值；斜率/截距按 ctor 的 f32 运算顺序现算。
    ///
    /// 真表 `Unit_AW1.idx` `#110..#134`（本轮 `_tmp/round126_mu102_probe.log`，只读直读）：
    /// `#110=80, #111=60°, #112=400, #113=15°, #114=200, #115=50°, #116=320, #117=30°,
    ///  #118=20, #119=50, #120=0x33f, #130=5000, #131=1000`。
    /// 与 UN1001/UN1002 的差别是**原版表值**：`A=50`（一半）、`s_max_normal=400`、
    /// `fuel_per_1000=20`、`far=5000`、`near=1000`。`#112/#114/#116` 在本段里是普通字符串
    /// 记录（`'400'/'200'/'320'`），其余整数键是短字符串；均按表原文取值。
    /// `#132/#133/#134`（0.40 / 200 / 1.00）不在 `MoveSpec`，本轮不动。
    pub(crate) fn un1004() -> Self {
        let s_min_normal = 80.0_f32;
        let s_max_normal = 400.0_f32;
        let omega_n_min = 60.0_f32.to_radians();
        let omega_n_max = 15.0_f32.to_radians();
        // 与 ctor 同式：slope = (ωmax−ωmin)/(s_max−s_min)；intercept = ωmin − slope·s_min。
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 200.0_f32;
        let s_max_spare = 320.0_f32;
        let omega_s_min = 50.0_f32.to_radians();
        let omega_s_max = 30.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 60.0,
            s_max_normal,
            omega_normal_at_max_deg: 15.0,
            s_min_spare,
            omega_spare_at_min_deg: 50.0,
            s_max_spare,
            omega_spare_at_max_deg: 30.0,
            fuel_per_1000: 20,
            accel: 50.0,
            far: 5000.0,
            near: 1000.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/281（Round127）：UN1530（MU103）的真值；斜率/截距按 ctor 的 f32 运算顺序现算。
    ///
    /// 真表 `Unit_AW1.idx` `#110..#134`（本轮 `_tmp/round127_mu103_probe.log`，只读直读）：
    /// `#110=10, #111=5°, #112=150, #113=3°, #114=15, #115=10°, #116=130, #117=5°,
    ///  #118=10, #119=25, #120=0x00000317, #130=5000, #131=1000`。
    /// 与 UN1001/UN1002/UN1004 的差别是**原版表值**：这是巴莫尔级巡洋舰的慢速档
    /// （`A=25`、`s_max_normal=150`、spare `15..130`）。`#132/#133/#134` 不在 `MoveSpec`。
    pub(crate) fn un1530() -> Self {
        let s_min_normal = 10.0_f32;
        let s_max_normal = 150.0_f32;
        let omega_n_min = 5.0_f32.to_radians();
        let omega_n_max = 3.0_f32.to_radians();
        // 与 ctor 同式：slope = (ωmax−ωmin)/(s_max−s_min)；intercept = ωmin − slope·s_min。
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 15.0_f32;
        let s_max_spare = 130.0_f32;
        let omega_s_min = 10.0_f32.to_radians();
        let omega_s_max = 5.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 5.0,
            s_max_normal,
            omega_normal_at_max_deg: 3.0,
            s_min_spare,
            omega_spare_at_min_deg: 10.0,
            s_max_spare,
            omega_spare_at_max_deg: 5.0,
            fuel_per_1000: 10,
            accel: 25.0,
            far: 5000.0,
            near: 1000.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/282（Round128）：UN1520（MU104/MU105，斯帕德级）的真值；斜率/截距按 ctor 的 f32 运算顺序现算。
    ///
    /// 真表 `Unit_AW1.idx` `#110..#134`（本轮 `_tmp/round128_mu104_probe.log`，只读直读）：
    /// `#110=8, #111=15°, #112=240, #113=4°, #114=12, #115=14°, #116=200, #117=8°,
    ///  #118=10, #119=40, #120=0x00000317, #130=4000, #131=500, #132=0.20, #133=0, #134=1.00`。
    /// 与 UN1001/UN1002/UN1004/UN1530 都不同（`A=40`、`s_max_normal=240`、`far=4000`、`near=500`）。
    /// `#132/#133/#134`（0.20 / 0 / 1.00）不在 `MoveSpec`，本轮不动。
    pub(crate) fn un1520() -> Self {
        let s_min_normal = 8.0_f32;
        let s_max_normal = 240.0_f32;
        let omega_n_min = 15.0_f32.to_radians();
        let omega_n_max = 4.0_f32.to_radians();
        // 与 ctor 同式：slope = (ωmax−ωmin)/(s_max−s_min)；intercept = ωmin − slope·s_min。
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 12.0_f32;
        let s_max_spare = 200.0_f32;
        let omega_s_min = 14.0_f32.to_radians();
        let omega_s_max = 8.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 15.0,
            s_max_normal,
            omega_normal_at_max_deg: 4.0,
            s_min_spare,
            omega_spare_at_min_deg: 14.0,
            s_max_spare,
            omega_spare_at_max_deg: 8.0,
            fuel_per_1000: 10,
            accel: 40.0,
            far: 4000.0,
            near: 500.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/285（Round131）：UN2107（EF 巴莫尔级巡洋舰，MU201/202/204/206/208/211）的真值；
    /// 斜率/截距按 ctor 的 f32 运算顺序现算。
    ///
    /// 真表 `Unit_EF1.idx` `#110..#134`（`_tmp/_dump_unit_ef1.txt`，`[UN2107]` 段）：
    /// `#110=8, #111=12°, #112=160, #113=3°, #114=12, #115=10°, #116=140, #117=4°,
    ///  #118=10, #119=25, #120=0x00000200, #130=5000, #131=1000`。
    /// 与 AW 的 UN1001/UN1002/UN1004/UN1530/UN1520 都不同（`s_max_normal=160`、`A=25`）。
    /// `#120=0x200`（只允许 8/9/10）不进 MoveSpec；`#132/#133/#134`（0.20 / 0 / 1.00）不在 MoveSpec。
    pub(crate) fn un2107() -> Self {
        let s_min_normal = 8.0_f32;
        let s_max_normal = 160.0_f32;
        let omega_n_min = 12.0_f32.to_radians();
        let omega_n_max = 3.0_f32.to_radians();
        // 与 ctor 同式：slope = (ωmax−ωmin)/(s_max−s_min)；intercept = ωmin − slope·s_min。
        let slope_normal = (omega_n_max - omega_n_min) / (s_max_normal - s_min_normal);
        let intercept_normal = omega_n_min - slope_normal * s_min_normal;

        let s_min_spare = 12.0_f32;
        let s_max_spare = 140.0_f32;
        let omega_s_min = 10.0_f32.to_radians();
        let omega_s_max = 4.0_f32.to_radians();
        let slope_spare = (omega_s_max - omega_s_min) / (s_max_spare - s_min_spare);
        let intercept_spare = omega_s_min - slope_spare * s_min_spare;

        Self {
            s_min_normal,
            omega_normal_at_min_deg: 12.0,
            s_max_normal,
            omega_normal_at_max_deg: 3.0,
            s_min_spare,
            omega_spare_at_min_deg: 10.0,
            s_max_spare,
            omega_spare_at_max_deg: 4.0,
            fuel_per_1000: 10,
            accel: 25.0,
            far: 5000.0,
            near: 1000.0,
            slope_normal,
            intercept_normal,
            slope_spare,
            intercept_spare,
        }
    }

    /// docs/285（Round131）：UN2110（EF 斯帕德级驱逐舰，MU203/205/207/209/210/212/213）的真值。
    ///
    /// 真表 `Unit_EF1.idx` `#110..#134`（`_tmp/_dump_unit_ef1.txt`，`[UN2110]` 段）：
    /// `#110=8, #111=15°, #112=240, #113=4°, #114=12, #115=14°, #116=200, #117=8°,
    ///  #118=10, #119=40, #120=0x00000200, #130=4000, #131=500`。
    /// **与 AW 的 UN1520（斯帕德级，MU104/MU105）`#110..#131` 逐字段相同**（docs/284 §4.3）→
    /// 直接委托 `un1520()`；`#120` 掩码不同（0x200 vs 0x317）不进 MoveSpec，`#132..#134` 相同且不在 MoveSpec。
    pub(crate) fn un2110() -> Self {
        Self::un1520()
    }

    /// `(s_min, s_max)`：正常档 `+876/+884`；备用档 `+892/+900`。
    pub(crate) fn profile(&self, mode: MoveMode) -> (f32, f32) {
        match mode {
            MoveMode::Normal => (self.s_min_normal, self.s_max_normal),
            MoveMode::Spare => (self.s_min_spare, self.s_max_spare),
        }
    }

    /// `ω_max = s_old * m + b`（`47DBB0` L85953：`+908/+912` 或 `+916/+920`）。
    pub(crate) fn omega_max(&self, s_old: f32, mode: MoveMode) -> f32 {
        match mode {
            MoveMode::Normal => s_old * self.slope_normal + self.intercept_normal,
            MoveMode::Spare => s_old * self.slope_spare + self.intercept_spare,
        }
    }
}

/// `47DBB0` 的 `a4`：0=正常档（`+876/+884/+908/+912`，flags 0x10），1=备用档（`+892/+900/+916/+920`，flags 0x20）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MoveMode {
    Normal,
    Spare,
}

/// 单位运动状态（`CUnit` 的移动相关字段子集；字段偏移见 docs/227 §1）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MotionUnitState {
    /// `+88/+92/+96` 当前世界位置 P。
    pub pos: [f32; 3],
    /// `+100/+104/+108` 上一帧位置。
    pub prev_pos: [f32; 3],
    /// `+132..+192` 朝向矩阵的前三行（行向量约定；第 2 行 `+164/+168/+172` = 前向 F）。
    pub rot: [[f32; 3]; 3],
    /// `+112` 标量前进速度 s（世界单位/秒）。
    pub s: f32,
    /// `+116` 本帧油门/加速度指令 a。
    pub accel: f32,
    /// `+120` 本帧速度上界。
    pub s_max: f32,
    /// `+124` 本帧速度下界。
    pub s_min: f32,
    /// `+548` 当前燃料（整数 dword）；0 时 `0x1000` 类强制 `a=-A`（`47DBB0` L86070）。
    pub fuel: i64,
    /// `+932` 不足 1000 的累计位移。
    pub odometer: f32,
    /// `+1444` 低字节相关档位（0x10 正常 / 0x20 备用；`&0xCF` 清档后置位）。
    pub throttle_flags: u8,
    /// `+1144`（`47DBB0` 的“大角度减速”标志）。
    pub accel_mode: u8,
    /// `+1440 & 8`：本夹具恒 true（允许油门/转向）。
    pub throttle_enabled: bool,
    /// `(unit+430 & 0xF000) == 0x1000`：UN1002 为 true（燃料为 0 时强制刹车）。
    pub type_1000: bool,
    /// `+1184`：状态 2 每帧置 1。
    pub attack_run: bool,
    /// 本单位的机动真值。
    pub spec: MoveSpec,
}

impl MotionUnitState {
    /// MU101（UN1002）从 au 帧世界矩阵（行主序 16 float，平移在 rows[3][0..3]）初始化。
    /// `s=0,a=0`；待机后的速度界为 `+124=0,+120=650`（`4825E0` case0）；首个 `47DBB0` 会按档位重写。
    pub(crate) fn un1002_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        // docs/279：重构为委托 `from_world_rows_with_spec`（UN1002 行为逐字节不变）。
        Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un1002())
    }

    /// docs/279（Round125）：按给定 `spec` 从 au 帧世界矩阵初始化（UN1001/UN1002 共用）。
    ///
    /// 与旧 `un1002_from_world_rows` 逐字段同构，唯一区别是 `spec` 由调用方给。
    /// `type_1000 = ((unit+430 & 0xF000) == 0x1000)`：UN1001/UN1002 都成立（docs/277 §3）。
    /// `s_max` 取 `spec.s_max_normal`（待机后的 `+120`）。
    pub(crate) fn from_world_rows_with_spec(rows: [f32; 16], fuel: i64, spec: MoveSpec) -> Self {
        Self {
            pos: [rows[12], rows[13], rows[14]],
            prev_pos: [rows[12], rows[13], rows[14]],
            rot: [
                [rows[0], rows[1], rows[2]],
                [rows[4], rows[5], rows[6]],
                [rows[8], rows[9], rows[10]],
            ],
            s: 0.0,
            accel: 0.0,
            s_max: spec.s_max_normal,
            s_min: 0.0,
            fuel,
            odometer: 0.0,
            throttle_flags: 0,
            accel_mode: 0,
            throttle_enabled: true,
            type_1000: true,
            attack_run: false,
            spec,
        }
    }

    /// docs/279：MU100（UN1001）从 au 帧世界矩阵（`GA001`）初始化。
    pub(crate) fn un1001_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un1001())
    }

    /// docs/280：MU102（UN1004）从 au 帧世界矩阵（`GA004`）初始化。
    /// `type_1000 = ((0x1004 & 0xF000) == 0x1000)` 成立（docs/277 §3 同类判据）。
    pub(crate) fn un1004_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un1004())
    }

    /// docs/281：MU103（UN1530）从 au 帧世界矩阵（`FRIENDLY01`）初始化。
    /// `type_1000 = ((0x1530 & 0xF000) == 0x1000)` 成立。
    pub(crate) fn un1530_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un1530())
    }

    /// docs/282：MU104/MU105（UN1520）从 au 帧世界矩阵初始化。
    /// `type_1000 = ((0x1520 & 0xF000) == 0x1000)` 成立。
    pub(crate) fn un1520_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un1520())
    }

    /// docs/285（Round131）：UN2107（MU201/202/204/206/208/211）从 au 帧世界矩阵初始化。
    ///
    /// `type_1000 = ((0x2107 & 0xF000) == 0x1000)` → **false**（0x2000 类 MF）。
    /// 原版只在 0x1000 类上做「燃料 0 强制刹车」（`47DBB0` L86070）与「每 1000 位移扣油」
    /// （`47EAA0` L87534）；EF 的 UN 类型码是 0x2107 → 两个门都不进。见 `docs/285` §A。
    pub(crate) fn un2107_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        let mut u = Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un2107());
        u.type_1000 = false;
        u
    }

    /// docs/285（Round131）：UN2110（MU203/205/207/209/210/212/213）从 au 帧世界矩阵初始化。
    /// `type_1000 = ((0x2110 & 0xF000) == 0x1000)` → false（0x2000 类 MF）。
    pub(crate) fn un2110_from_world_rows(rows: [f32; 16], fuel: i64) -> Self {
        let mut u = Self::from_world_rows_with_spec(rows, fuel, MoveSpec::un2110());
        u.type_1000 = false;
        u
    }

    /// 前向 F = 朝向矩阵第 2 行（`+164/+168/+172`）。
    pub(crate) fn forward(&self) -> [f32; 3] {
        self.rot[2]
    }
}

pub(crate) fn len3(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub(crate) fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `sub_4A2A61`：v * (1/sqrt(v·v))（f32）。
pub(crate) fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let inv = 1.0_f32 / len3(v);
    [v[0] * inv, v[1] * inv, v[2] * inv]
}

/// `sub_4A466A`（轴角→四元数）+ `sub_4A4035`（四元数→行主序旋转矩阵）的等价实现：
/// 行向量约定 `v' = v · R`；轴非单位时先归一化。分量运算顺序照伪 C `sub_4A4035` L119946-119971。
pub(crate) fn rotation_rows(axis: [f32; 3], angle: f32) -> [[f32; 3]; 3] {
    let a = normalize3(axis);
    let half = angle * 0.5_f32;
    let w = half.cos();
    let sn = half.sin();
    let x = a[0] * sn;
    let y = a[1] * sn;
    let z = a[2] * sn;
    let v13 = x * 2.0_f32;
    let v16 = y * 2.0_f32;
    let v3 = z * 2.0_f32;
    let v4 = v13 * w;
    let v5 = v16 * w;
    let v6 = v3 * w;
    let v10 = v13 * x;
    let v14 = v16 * x;
    let v12 = v3 * x;
    let v11 = v16 * y;
    let v17 = v3 * y;
    let v7 = v3 * z;
    [
        [1.0 - v11 - v7, v14 + v6, v12 - v5],
        [v14 - v6, 1.0 - v10 - v7, v17 + v4],
        [v12 + v5, v17 - v4, 1.0 - v10 - v11],
    ]
}

/// 行向量乘 3×3 矩阵：`v' = v · R`。
pub(crate) fn rotate_row(v: [f32; 3], r: [[f32; 3]; 3]) -> [f32; 3] {
    [
        v[0] * r[0][0] + v[1] * r[1][0] + v[2] * r[2][0],
        v[0] * r[0][1] + v[1] * r[1][1] + v[2] * r[2][1],
        v[0] * r[0][2] + v[1] * r[1][2] + v[2] * r[2][2],
    ]
}

/// `47DBB0` 一帧的转向+油门结果（日志/测试用）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnInfo {
    /// 当前 F 与目标方向 D 的夹角 θ（弧度）。
    pub theta: f32,
    /// ω_max = s_old*m + b。
    pub omega_max: f32,
    /// C = ω_max * dt。
    pub c: f32,
    /// θdt = θ * dt。
    pub theta_dt: f32,
    /// 本帧实际旋转角（弧度，≤ θ；不会瞬间对准）。
    pub rotated: f32,
    /// 本帧最终写入 `+116` 的加速度指令。
    pub accel_cmd: f32,
}

/// `47DBB0` 转向+油门（docs/227 §1；L85877-86118）。
///
/// * `mode` = `a4`（Normal=正常 / Spare=备用）；
/// * 修改 `unit.rot/accel/s_max/s_min/throttle_flags/accel_mode`；**不写位置、不写 `s`**；
/// * 三档（按伪 C 的分支顺序）：
///   - `θdt < C/3` → `a=+A`、`+1144=0`、转 `θdt`；
///   - `C/3 ≤ θdt < C/2` → `a=+A`（`+1144` 不写）、转 `θdt`；
///   - `C/2 ≤ θdt` → `+1144=1`；若 `C ≤ θdt` 则 `a=-A`、转 `C`；否则 `a=0`、转 `θdt`；
/// * `|dt| ≤ 1e-4`：跳过 θ/油门分档（`C` 置 0、不写 `+120/+124/+116`），仍做强制刹车/旋转 0；
/// * `(unit+430&0xF000)==0x1000 && fuel==0` → 强制 `a=-A`；
/// * `θ=acos(clamp(F·D))`，轴 = normalize(F×D)（近零用伪 C 的垂直兜底），
///   旋转角 = `min(θ, 本档角)` → 经四元数→行主序矩阵逐行右乘（`+132 = +132 * R`）。
///
/// 省略（见模块头）：`433440` 路径规划会改 `target_point`；本函数直接以入参为目标点。
pub(crate) fn turn_and_throttle_47dbb0(
    unit: &mut MotionUnitState,
    target_point: [f32; 3],
    dt: f32,
    mode: MoveMode,
) -> TurnInfo {
    let spec = unit.spec;
    if !unit.throttle_enabled {
        // L85930-85936：不许油门 → 清三个指令字段并返回 1。
        unit.s_max = 0.0;
        unit.s_min = 0.0;
        unit.accel = 0.0;
        return TurnInfo {
            theta: 0.0,
            omega_max: 0.0,
            c: 0.0,
            theta_dt: 0.0,
            rotated: 0.0,
            accel_cmd: 0.0,
        };
    }
    let (m, b, s_min, s_max) = match mode {
        MoveMode::Normal => (
            spec.slope_normal,
            spec.intercept_normal,
            spec.s_min_normal,
            spec.s_max_normal,
        ),
        MoveMode::Spare => (
            spec.slope_spare,
            spec.intercept_spare,
            spec.s_min_spare,
            spec.s_max_spare,
        ),
    };
    unit.throttle_flags = (unit.throttle_flags & 0xCF)
        | match mode {
            MoveMode::Normal => 0x10,
            MoveMode::Spare => 0x20,
        };
    // L85953：v9 = s * m + b (double) → v34 = v9 * dt (float)
    let omega_max = unit.s * m + b;
    let c = omega_max * dt;
    // 当前朝向 F（+164..+172；+328!=0 的 +292..300 备用分支省略）× +132 归一化。
    let f = normalize3(unit.rot[2]);
    // D = normalize(targetPoint - P)（L86006-86017）。
    let d = normalize3([
        target_point[0] - unit.pos[0],
        target_point[1] - unit.pos[1],
        target_point[2] - unit.pos[2],
    ]);
    // L86024-86037：dot → clamp [-1,1] → acos；|θ|<1e-4 → 0。
    let mut cos_theta = dot3(f, d);
    if cos_theta < 1.0 {
        if cos_theta <= -1.0 {
            cos_theta = -1.0;
        }
    } else {
        cos_theta = 1.0;
    }
    let mut theta = cos_theta.acos();
    if theta.abs() < 0.00009999999747378752 {
        theta = 0.0;
    }
    let theta_dt = theta * dt;
    let mut rot_angle = c;
    let mut accel_cmd = unit.accel;
    if dt.abs() <= 0.00009999999747378752 {
        // L86018-86021：v34 = 0；跳过下方的 ω/油门分档。
        rot_angle = 0.0;
    } else {
        // L86039-86040：先写 +120=s_max、+124=s_min。
        unit.s_max = s_max;
        unit.s_min = s_min;
        // L86041-86068（阈值常量照伪 C：0.33333334 / 0.66666669）。
        if c * 0.33333334_f32 <= theta_dt {
            if c * 0.66666669_f32 <= theta_dt {
                if c <= theta_dt {
                    accel_cmd = -spec.accel;
                } else {
                    rot_angle = theta_dt;
                    accel_cmd = 0.0;
                }
                unit.accel_mode = 1;
            } else {
                rot_angle = theta_dt;
                accel_cmd = spec.accel;
            }
        } else {
            unit.accel_mode = 0;
            rot_angle = theta_dt;
            accel_cmd = spec.accel;
        }
    }
    // L86070-86071：0x1000 类且燃料 0 → 强制 -A。
    if unit.type_1000 && unit.fuel == 0 {
        accel_cmd = -spec.accel;
    }
    unit.accel = accel_cmd;
    // L86072-86077：sub_434160(…, F, D, rot_angle, 1, 0) → sub_4A336A(unit+132, unit+132, R)。
    let rotated = rotate_unit_towards(unit, f, d, theta, rot_angle);
    TurnInfo {
        theta,
        omega_max,
        c,
        theta_dt,
        rotated,
        accel_cmd,
    }
}

/// 把 `unit.rot` 绕 `normalize(F×D)` 旋转 `min(θ, max_angle)`。返回实际旋转角。
///
/// 数值结构对应 `sub_434160` + `sub_4A466A` + `sub_4A402F(4A4035)`：
/// 角度 = `min(θ, max_angle)`；θ 足够小（≤ max_angle）时等价于原版 `sub_433F60` 最短弧四元数。
/// F×D 近零（平行/反向）时用伪 C L39359-39367 的兜底轴；仍退化则不转（原版是单位阵拷贝）。
fn rotate_unit_towards(
    unit: &mut MotionUnitState,
    f: [f32; 3],
    d: [f32; 3],
    theta: f32,
    max_angle: f32,
) -> f32 {
    let angle = if theta > max_angle { max_angle } else { theta };
    if !(angle > 0.0) {
        return 0.0;
    }
    let mut axis = cross3(f, d);
    let mut al = len3(axis);
    if al < 0.00009999999747378752 {
        // 伪 C L39359-39367：v10=-F.y, v11=-F.z；axis=(Fx*Fy - (-Fz)*Fz, Fz*(-Fy) - Fx*Fx, Fx*(-Fz) - (-Fy)*Fy)
        let v10 = -f[1];
        let v11 = -f[2];
        axis = [
            f[0] * f[1] - v11 * f[2],
            f[2] * v10 - f[0] * f[0],
            f[0] * v11 - v10 * f[1],
        ];
        al = len3(axis);
        if al < 0.00009999999747378752 {
            return 0.0;
        }
    }
    let axis = [axis[0] / al, axis[1] / al, axis[2] / al];
    let r = rotation_rows(axis, angle);
    for row in unit.rot.iter_mut() {
        *row = rotate_row(*row, r);
    }
    angle
}

/// `47E0B0`（L86120-86162）：加满油门/直飞加速。`+124=+876, +120=+884, +116=+924`，清档位→正常，
/// 清路点（本模块无路点）、`+1080=0`（未建模）；`47C9E0/47CBA0` 省略。`+1440&8==0` → 三指令清零。
pub(crate) fn full_throttle_47e0b0(unit: &mut MotionUnitState) {
    if unit.throttle_enabled {
        let spec = unit.spec;
        unit.s_min = spec.s_min_normal;
        unit.s_max = spec.s_max_normal;
        unit.accel = spec.accel;
        unit.throttle_flags = (unit.throttle_flags & 0xCF) | 0x10;
    } else {
        unit.s_min = 0.0;
        unit.s_max = 0.0;
        unit.accel = 0.0;
    }
}

/// `47E170`（L86164-86194）：刹车。`+120=+884, +116=-+924, +124=0`，`+1444 &= ~0x30`，清路点/`+1080=0`。
/// `47C9E0/47CBA0` 省略。
pub(crate) fn brake_47e170(unit: &mut MotionUnitState) {
    let spec = unit.spec;
    unit.s_max = spec.s_max_normal;
    unit.accel = -spec.accel;
    unit.s_min = 0.0;
    unit.throttle_flags &= !0x30;
}

/// `455C20` 速度积分分支（L59992-60031），返回新的 `+112`。
///
/// 还原伪 C 的端点/越界处理（不是简单的 `clamp(s+step, s_min, s_max)`）：
/// * `s` 在 `s_max` 的 `1e-4` 内且 `step>0` → `s=s_max`（不加）；否则落入常规分支；
/// * `s` 在 `s_min` 的 `1e-4` 内且 `step<0` → `s=s_min`（不加）；
/// * 常规：`s ≤ s_max` 时若 `s < s_min`：`|step|` 不足一步 → `step=|step|` 后走 `s+step`（向 s_min 爬），
///   否则直接 `s=s_min`；若 `s ≥ s_min` → `s=s+step`（**允许一步越出 s_max**）；
/// * `s > s_max`：`|step|` 够一步回到 `≤s_max` → `step=-|step|` 后 `s+=step`；否则 `s=s_max`。
pub(crate) fn integrate_velocity_455c20(s_old: f32, step: f32, s_min: f32, s_max: f32) -> f32 {
    let mut s = s_old;
    let mut step = step;
    let mut add = true; // v13
    if (s - s_max).abs() < 0.00009999999747378752 {
        if step > 0.0 {
            // L59997-59998：+112=+120; v13=0
            s = s_max;
            add = false;
        }
        // else: goto LABEL_16（常规分支）
    } else if (s - s_min).abs() < 0.00009999999747378752 && step < 0.0 {
        // L60000-60005：+112=+124; v13=0
        s = s_min;
        add = false;
    }
    if add {
        if s <= s_max {
            if s < s_min {
                let mag = step.abs();
                if s_min <= s + mag {
                    s = s_min;
                    add = false;
                } else {
                    step = mag;
                }
            }
            if add {
                s = step + s;
            }
        } else {
            let mag = step.abs();
            if s_max < s - mag {
                step = -mag;
                if add {
                    s = step + s;
                }
            } else {
                s = s_max;
            }
        }
    }
    s
}

/// `455C20` 普通分支（`+420==0`）一帧结果。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct IntegrateInfo {
    /// 进入积分器时的旧速度 `s_old`（本帧位移用它）。
    pub old_s: f32,
    /// `step = dt * a`（积分前）。
    pub step: f32,
    /// 积分后写回 `+112` 的新速度。
    pub new_s: f32,
    /// 本帧位移长度 = `dt * s_old`（沿旧 F）。
    pub displacement: f32,
}

/// `455C20` 普通分支（L59950-60098）：
/// 1. 保存 `old_s = +112`、`step = dt*(+116)`，按 `+124/+120` 上下界积分 → 写 `+112`；
/// 2. 保存 `prev = P`；
/// 3. **`P += F * (dt * old_s)`**（用进入积分器时的旧速度，不是刚更新的 `+112`）。
///
/// 省略：`+420!=0` 残余冲量分支、`+360` 地形/碰撞、`+328` 备用朝向矩阵（`+324` 分支）、
/// `+376` 爆炸冲量、外观/音效钩子。位移乘法顺序照伪 C（`(F.x*dt)*s_old` 等）。
pub(crate) fn integrate_455c20(unit: &mut MotionUnitState, dt: f32) -> IntegrateInfo {
    let old_s = unit.s;
    let step = dt * unit.accel;
    let new_s = integrate_velocity_455c20(old_s, step, unit.s_min, unit.s_max);
    unit.s = new_s;
    let f = unit.rot[2];
    unit.prev_pos = unit.pos;
    unit.pos[0] = (f[0] * dt) * old_s + unit.pos[0];
    unit.pos[1] = (f[1] * dt) * old_s + unit.pos[1];
    unit.pos[2] = (f[2] * dt) * old_s + unit.pos[2];
    IntegrateInfo {
        old_s,
        step,
        new_s,
        displacement: old_s * dt,
    }
}

/// `47EAA0` 宏观步（docs/227 §1 末 + L87532-87556）：y 夹 `[-4900,4900]` → `455C20` 普通分支 →
/// 对 `0x1000` 类单位按本帧位移累计 `+932`，每满 1000 扣 `+928`（燃料，非负钳位）。
/// 省略的 47EAA0 部分见模块头。
pub(crate) fn advance_motion_47eaa0(unit: &mut MotionUnitState, dt: f32) -> IntegrateInfo {
    // 47EAA0：455C20 之前 y ∈ [-4900, 4900]。
    if unit.pos[1] < -4900.0 {
        unit.pos[1] = -4900.0;
    } else if unit.pos[1] > 4900.0 {
        unit.pos[1] = 4900.0;
    }
    let info = integrate_455c20(unit, dt);
    if unit.type_1000 {
        let d = ((unit.pos[2] - unit.prev_pos[2]) * (unit.pos[2] - unit.prev_pos[2])
            + (unit.pos[1] - unit.prev_pos[1]) * (unit.pos[1] - unit.prev_pos[1])
            + (unit.pos[0] - unit.prev_pos[0]) * (unit.pos[0] - unit.prev_pos[0]))
            .sqrt();
        unit.odometer += d;
        while unit.odometer >= 1000.0 {
            let cost = unit.spec.fuel_per_1000;
            unit.fuel = if unit.fuel >= cost { unit.fuel - cost } else { 0 };
            unit.odometer -= 1000.0;
        }
    }
    info
}

/// `489E50` 的任务状态（`task+60`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum TaskState {
    /// 0：接近（`47DBB0` 正常档；不调武器）。
    Approach = 0,
    /// 1：过渡/备用心跳（`47DBB0` 备用档 + `4847C0` 交接）。
    Transition = 1,
    /// 2：ATTACK-RUN（`owner+1184=1`；`47E0B0` 直飞 + `4847C0` 交接）。
    AttackRun = 2,
}

impl TaskState {
    pub(crate) fn code(self) -> u8 {
        self as u8
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            TaskState::Approach => "APPROACH",
            TaskState::Transition => "TRANSITION",
            TaskState::AttackRun => "ATTACK-RUN",
        }
    }
}

/// 任务的当前目标视图（`489E50` 的 `v8` 目标单位 + `+52/+56` 句柄是否有效）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MoveTarget {
    /// 目标当前位置（`+88..96`，au 帧世界坐标）。
    pub pos: [f32; 3],
    /// 目标速度（`+112`）；MU201 静止 → 0。
    pub speed: f32,
    /// 目标朝向 F（`+164..172`）。
    pub forward: [f32; 3],
    /// 目标句柄有效且单位存活（false → `47E170` 刹停并返回 1）。
    pub valid: bool,
    /// 原版 `target+48`（语义未证 docs/227 §4；本夹具恒 0 → 状态 1→2 只走 `dist < near 800`）。
    pub flag_48: f32,
}

impl MoveTarget {
    pub(crate) fn stationary(pos: [f32; 3], forward: [f32; 3]) -> Self {
        Self {
            pos,
            speed: 0.0,
            forward,
            valid: true,
            flag_48: 0.0,
        }
    }
}

/// `489E50` 任务对象字段子集（`task+4/+8/+12/+40..48/+60/+64`）。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MoveTask {
    /// `+8` 决策累计器（秒；只有 `>= 0.1` 才消费）。
    pub clock: f32,
    /// `+60` 状态 0/1/2。
    pub state: TaskState,
    /// `+64` 本帧计算的目标直线距离 `|Tpos − ownerPos|`（到目标当前位置，不是 Lead）。
    pub dist: f32,
    /// `+40..48` 预测点 Lead = `Tpos + 2·vT·FT`（MU201 静止 → = pos）。
    pub lead: [f32; 3],
}

impl MoveTask {
    pub(crate) fn new(lead: [f32; 3]) -> Self {
        Self {
            clock: 0.0,
            state: TaskState::Approach,
            dist: 0.0,
            lead,
        }
    }
}

/// 本帧对 owner 执行的动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TaskAction {
    /// `47DBB0(owner, task+40, dt, mode)`。
    TurnAndThrottle(MoveMode),
    /// `47E0B0(owner, dt)`。
    FullThrottle,
    /// `47E170(owner, dt)`（目标失效）。
    Brake,
}

/// `tick_489e50` 的一帧结果（供调用方做交接计数/日志/桥接）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TaskStep {
    pub action: TaskAction,
    /// `489E50` 返回 1（目标失效 → 已调 `47E170`；调用方应销毁任务/重建 idle）。
    pub done: bool,
    /// 本帧动作后原版会调 `4847C0(owner, target, dt)`（状态 1/2，含迁移当帧）。
    /// 本 debug 路线**不实现普通武器链**，只做交接点计数。
    pub handoff: bool,
    /// 本帧 0.1s 决策节拍中发生的状态迁移（迁移后的新状态）。
    pub transition: Option<TaskState>,
}

/// `489E50` 每帧（docs/227 §2；L94992-95232）：
/// 1. `task+8 += dt`；
/// 2. 目标失效 → `47E170(owner)` 并返回 1（唯一 return 1）；
/// 3. `Lead = Tpos + 2·vT·FT` 写 `task+40..48`；`task+64 = |Tpos − ownerPos|`（当前位置）；
/// 4. 每 ≥0.1s 消费一次 `clock` 做状态迁移；按迁移**前**的状态执行本帧动作（迁移当帧仍走旧状态动作）。
///
/// 状态 0：节拍内 `dist < owner+936` → 1；动作 `47DBB0(…, Normal)`；不调武器。
/// 状态 1：节拍内 `dist < owner+940 || target+48*4 > dist` → 2；动作 `47DBB0(…, Spare)` + `4847C0`。
/// 状态 2：`owner+1184=1`；节拍内 `dist >= owner+936` → 0；动作 `47E0B0` + `4847C0`。
pub(crate) fn tick_489e50(
    task: &mut MoveTask,
    owner: &mut MotionUnitState,
    target: &MoveTarget,
    dt: f32,
) -> TaskStep {
    task.clock += dt;
    if !target.valid {
        brake_47e170(owner);
        return TaskStep {
            action: TaskAction::Brake,
            done: true,
            handoff: false,
            transition: None,
        };
    }
    // L95073-95088：Lead = Tpos + 2.0 * vT * FT（分量：v10 = 2.0*FT.x; v10*vT + Tpos.x）。
    let mut lead = [0.0_f32; 3];
    for a in 0..3 {
        let scaled = (2.0_f32 * target.forward[a]) * target.speed;
        lead[a] = scaled + target.pos[a];
    }
    task.lead = lead;
    // L95089-95093：dist = |Tpos - ownerPos|（当前位置差；不是到 Lead）。
    let dx = target.pos[0] - owner.pos[0];
    let dy = target.pos[1] - owner.pos[1];
    let dz = target.pos[2] - owner.pos[2];
    task.dist = (dz * dz + dy * dy + dx * dx).sqrt();

    let mut transition = None;
    match task.state {
        TaskState::Approach => {
            if task.clock >= 0.1 {
                task.clock -= 0.1;
                if task.dist < owner.spec.far {
                    task.state = TaskState::Transition;
                    transition = Some(task.state);
                }
            }
            let _ = turn_and_throttle_47dbb0(owner, lead, dt, MoveMode::Normal);
            TaskStep {
                action: TaskAction::TurnAndThrottle(MoveMode::Normal),
                done: false,
                handoff: false,
                transition,
            }
        }
        TaskState::Transition => {
            if task.clock >= 0.1 {
                task.clock -= 0.1;
                if task.dist < owner.spec.near || target.flag_48 * 4.0 > task.dist {
                    task.state = TaskState::AttackRun;
                    transition = Some(task.state);
                }
            }
            let _ = turn_and_throttle_47dbb0(owner, lead, dt, MoveMode::Spare);
            TaskStep {
                action: TaskAction::TurnAndThrottle(MoveMode::Spare),
                done: false,
                handoff: true,
                transition,
            }
        }
        TaskState::AttackRun => {
            owner.attack_run = true;
            if task.clock >= 0.1 {
                task.clock -= 0.1;
                if task.dist >= owner.spec.far {
                    task.state = TaskState::Approach;
                    transition = Some(task.state);
                }
            }
            full_throttle_47e0b0(owner);
            TaskStep {
                action: TaskAction::FullThrottle,
                done: false,
                handoff: true,
                transition,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32, eps: f32) {
        assert!((a - b).abs() <= eps, "{a} !~ {b} (eps {eps})");
    }

    /// 朝向 +X、位于原点的 MU101 状态（测试夹具；非真实出生矩阵）。
    fn unit_face_x(fuel: i64) -> MotionUnitState {
        let mut rows = [0.0_f32; 16];
        rows[2] = -1.0;
        rows[5] = 1.0;
        rows[8] = 1.0;
        rows[15] = 1.0;
        MotionUnitState::un1002_from_world_rows(rows, fuel)
    }

    fn angle_between(a: [f32; 3], b: [f32; 3]) -> f32 {
        dot3(normalize3(a), normalize3(b)).clamp(-1.0, 1.0).acos()
    }

    // ---------------- UN1002 真值/公式 ----------------

    #[test]
    fn un1002_spec_matches_table_truth_and_f32_slopes() {
        let s = MoveSpec::un1002();
        assert_eq!((s.s_min_normal, s.s_max_normal), (100.0, 650.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (250.0, 400.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (100.0, 25.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (70.0, 40.0));
        assert_eq!(s.accel, 200.0);
        assert_eq!((s.far, s.near), (4000.0, 800.0));
        assert_eq!(s.fuel_per_1000, 15);
        // f32 现算的斜率/截距与 ctor 同式。
        let sn = (25.0_f32.to_radians() - 100.0_f32.to_radians()) / (650.0_f32 - 100.0_f32);
        let bn = 100.0_f32.to_radians() - sn * 100.0_f32;
        let ss = (40.0_f32.to_radians() - 70.0_f32.to_radians()) / (400.0_f32 - 250.0_f32);
        let bs = 70.0_f32.to_radians() - ss * 250.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点/中间值：ω(s)=s*slope+intercept。
        approx(s.omega_max(100.0, MoveMode::Normal).to_degrees(), 100.0, 2e-3);
        approx(s.omega_max(650.0, MoveMode::Normal).to_degrees(), 25.0, 2e-3);
        approx(s.omega_max(250.0, MoveMode::Spare).to_degrees(), 70.0, 2e-3);
        approx(s.omega_max(400.0, MoveMode::Spare).to_degrees(), 40.0, 2e-3);
        // 越大越慢：斜率 < 0。
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        approx(s.omega_max(100.0, MoveMode::Normal), 100.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(650.0, MoveMode::Normal), 25.0_f32.to_radians(), 2e-5);
        assert_eq!(s.profile(MoveMode::Normal), (100.0, 650.0));
        assert_eq!(s.profile(MoveMode::Spare), (250.0, 400.0));
    }

    /// docs/277 §3 / docs/279：UN1001（MU100）的 `MoveSpec` 逐字段等于真表 `#110..#134`。
    #[test]
    fn un1001_spec_matches_table_truth_and_f32_slopes() {
        let s = MoveSpec::un1001();
        assert_eq!((s.s_min_normal, s.s_max_normal), (80.0, 500.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (200.0, 300.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (70.0, 10.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (50.0, 25.0));
        assert_eq!(s.fuel_per_1000, 10);
        assert_eq!(s.accel, 100.0);
        assert_eq!((s.far, s.near), (4000.0, 500.0));
        // f32 现算的斜率/截距与 ctor 同式（按位相等）。
        let sn = (10.0_f32.to_radians() - 70.0_f32.to_radians()) / (500.0_f32 - 80.0_f32);
        let bn = 70.0_f32.to_radians() - sn * 80.0_f32;
        let ss = (25.0_f32.to_radians() - 50.0_f32.to_radians()) / (300.0_f32 - 200.0_f32);
        let bs = 50.0_f32.to_radians() - ss * 200.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点 ω：正常 80→70°/s、500→10°/s；备用 200→50°/s、300→25°/s。
        approx(s.omega_max(80.0, MoveMode::Normal).to_degrees(), 70.0, 2e-3);
        approx(s.omega_max(500.0, MoveMode::Normal).to_degrees(), 10.0, 2e-3);
        approx(s.omega_max(200.0, MoveMode::Spare).to_degrees(), 50.0, 2e-3);
        approx(s.omega_max(300.0, MoveMode::Spare).to_degrees(), 25.0, 2e-3);
        approx(s.omega_max(80.0, MoveMode::Normal), 70.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(500.0, MoveMode::Normal), 10.0_f32.to_radians(), 2e-5);
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        assert_eq!(s.profile(MoveMode::Normal), (80.0, 500.0));
        assert_eq!(s.profile(MoveMode::Spare), (200.0, 300.0));
        // 与 UN1002 不同（不是借用的替身）。
        let t = MoveSpec::un1002();
        assert_ne!(s.accel, t.accel);
        assert_ne!(s.near, t.near);
        assert_ne!(s.s_max_normal, t.s_max_normal);
        assert_ne!(s.fuel_per_1000, t.fuel_per_1000);
    }

    /// docs/279：`un1002_from_world_rows` 委托 `from_world_rows_with_spec` 后逐位不变；
    /// UN1001 初始化读同一套 au 行，但带 UN1001 的 spec（`s_max=500`、`far/near`）。
    #[test]
    fn from_world_rows_with_spec_keeps_un1002_bit_identical_and_initializes_un1001() {
        let rows = [
            -0.997564, 0.0, 0.069757, 0.0, 0.0, 1.0, 0.0, 0.0, -0.069757, 0.0, -0.997564, 0.0,
            1400.0, 0.0, -5600.0, 1.0,
        ];
        let a = MotionUnitState::un1002_from_world_rows(rows, 10000);
        let b = MotionUnitState::from_world_rows_with_spec(rows, 10000, MoveSpec::un1002());
        assert_eq!(a, b, "UN1002 委托后必须逐字段相等");
        assert_eq!(a.spec, MoveSpec::un1002());
        assert_eq!((a.pos, a.s), ([1400.0, 0.0, -5600.0], 0.0));
        assert_eq!(a.s_max, 650.0);

        let u = MotionUnitState::un1001_from_world_rows(rows, 10000);
        assert_eq!(u.pos, [1400.0, 0.0, -5600.0]);
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!(u.forward(), [-0.069757, 0.0, -0.997564]);
        assert_eq!(u.spec, MoveSpec::un1001());
        assert_eq!((u.s, u.accel, u.s_min), (0.0, 0.0, 0.0));
        assert_eq!(u.s_max, 500.0, "待机后 +120 = UN1001 s_max_normal=500");
        assert_eq!((u.spec.far, u.spec.near, u.spec.accel), (4000.0, 500.0, 100.0));
        assert!(u.throttle_enabled && u.type_1000 && !u.attack_run, "UN1001 & 0xF000 == 0x1000");
        assert_eq!(u.fuel, 10000);
    }

    /// docs/280（Round126）：UN1004（MU102）的 `MoveSpec` 逐字段等于真表 `#110..#134`
    /// （本轮只读直读 `_tmp/round126_mu102_probe.log`：80/60/400/15/200/50/320/30/20/50、far 5000、near 1000）。
    #[test]
    fn un1004_spec_matches_table_truth_and_f32_slopes() {
        let s = MoveSpec::un1004();
        assert_eq!((s.s_min_normal, s.s_max_normal), (80.0, 400.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (60.0, 15.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (200.0, 320.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (50.0, 30.0));
        assert_eq!(s.fuel_per_1000, 20);
        assert_eq!(s.accel, 50.0);
        assert_eq!((s.far, s.near), (5000.0, 1000.0));
        // f32 现算的斜率/截距与 ctor 同式（按位相等）。
        let sn = (15.0_f32.to_radians() - 60.0_f32.to_radians()) / (400.0_f32 - 80.0_f32);
        let bn = 60.0_f32.to_radians() - sn * 80.0_f32;
        let ss = (30.0_f32.to_radians() - 50.0_f32.to_radians()) / (320.0_f32 - 200.0_f32);
        let bs = 50.0_f32.to_radians() - ss * 200.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点 ω：正常 80→60°/s、400→15°/s；备用 200→50°/s、320→30°/s。
        approx(s.omega_max(80.0, MoveMode::Normal).to_degrees(), 60.0, 2e-3);
        approx(s.omega_max(400.0, MoveMode::Normal).to_degrees(), 15.0, 2e-3);
        approx(s.omega_max(200.0, MoveMode::Spare).to_degrees(), 50.0, 2e-3);
        approx(s.omega_max(320.0, MoveMode::Spare).to_degrees(), 30.0, 2e-3);
        approx(s.omega_max(80.0, MoveMode::Normal), 60.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(400.0, MoveMode::Normal), 15.0_f32.to_radians(), 2e-5);
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        assert_eq!(s.profile(MoveMode::Normal), (80.0, 400.0));
        assert_eq!(s.profile(MoveMode::Spare), (200.0, 320.0));
        // 与 UN1001/UN1002 不同（不是借用的替身）。
        let t = MoveSpec::un1001();
        let q = MoveSpec::un1002();
        assert_ne!(s.accel, t.accel);
        assert_ne!(s.far, t.far);
        assert_ne!(s.near, t.near);
        assert_ne!(s.s_max_normal, t.s_max_normal);
        assert_ne!(s.fuel_per_1000, t.fuel_per_1000);
        assert_ne!(s.s_max_spare, t.s_max_spare);
        assert_ne!(s.s_max_normal, q.s_max_normal);
        assert_ne!(s.far, q.far);
    }

    /// docs/280：`un1004_from_world_rows` 走同一个 `from_world_rows_with_spec`，带 UN1004 spec；
    /// `s_max = 400`（待机后 `+120`）、`far=5000/near=1000/A=50`、`type_1000=true`（0x1004 & 0xF000）。
    #[test]
    fn un1004_from_world_rows_initializes_un1004_spec() {
        let rows = [
            -0.5, 0.0, 0.8660254, 0.0, 0.0, 1.0, 0.0, 0.0, -0.8660254, 0.0, -0.5, 0.0,
            -2300.0, 900.0, -2600.0, 1.0,
        ];
        let u = MotionUnitState::un1004_from_world_rows(rows, 20000);
        assert_eq!(u.spec, MoveSpec::un1004());
        assert_eq!(u.pos, [-2300.0, 900.0, -2600.0], "GA004 出生平移");
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!(u.forward(), [-0.8660254, 0.0, -0.5]);
        assert_eq!((u.s, u.accel, u.s_min), (0.0, 0.0, 0.0));
        assert_eq!(u.s_max, 400.0, "待机后 +120 = UN1004 s_max_normal=400");
        assert_eq!((u.spec.far, u.spec.near, u.spec.accel), (5000.0, 1000.0, 50.0));
        assert!(u.throttle_enabled && u.type_1000 && !u.attack_run, "UN1004 & 0xF000 == 0x1000");
        assert_eq!(u.fuel, 20000, "真表 #102=20000");
    }

    /// docs/281（Round127）：UN1530（MU103）的 `MoveSpec` 逐字段等于真表 `#110..#134`
    /// （本轮只读直读 `_tmp/round127_mu103_probe.log`：10/5/150/3、15/10/130/5、10/25、far 5000、near 1000）。
    #[test]
    fn un1530_spec_matches_table_truth_and_f32_slopes() {
        let s = MoveSpec::un1530();
        assert_eq!((s.s_min_normal, s.s_max_normal), (10.0, 150.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (5.0, 3.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (15.0, 130.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (10.0, 5.0));
        assert_eq!(s.fuel_per_1000, 10);
        assert_eq!(s.accel, 25.0);
        assert_eq!((s.far, s.near), (5000.0, 1000.0));
        // f32 现算的斜率/截距与 ctor 同式（按位相等）。
        let sn = (3.0_f32.to_radians() - 5.0_f32.to_radians()) / (150.0_f32 - 10.0_f32);
        let bn = 5.0_f32.to_radians() - sn * 10.0_f32;
        let ss = (5.0_f32.to_radians() - 10.0_f32.to_radians()) / (130.0_f32 - 15.0_f32);
        let bs = 10.0_f32.to_radians() - ss * 15.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点 ω：正常 10→5°/s、150→3°/s；备用 15→10°/s、130→5°/s。
        approx(s.omega_max(10.0, MoveMode::Normal).to_degrees(), 5.0, 2e-3);
        approx(s.omega_max(150.0, MoveMode::Normal).to_degrees(), 3.0, 2e-3);
        approx(s.omega_max(15.0, MoveMode::Spare).to_degrees(), 10.0, 2e-3);
        approx(s.omega_max(130.0, MoveMode::Spare).to_degrees(), 5.0, 2e-3);
        approx(s.omega_max(10.0, MoveMode::Normal), 5.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(150.0, MoveMode::Normal), 3.0_f32.to_radians(), 2e-5);
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        assert_eq!(s.profile(MoveMode::Normal), (10.0, 150.0));
        assert_eq!(s.profile(MoveMode::Spare), (15.0, 130.0));
        // 与 UN1001/UN1002/UN1004 不同（不是借用的替身）。
        let a = MoveSpec::un1001();
        let b = MoveSpec::un1002();
        let c = MoveSpec::un1004();
        assert_ne!(s.accel, a.accel);
        assert_ne!(s.accel, b.accel);
        assert_ne!(s.accel, c.accel);
        assert_ne!(s.s_max_normal, a.s_max_normal);
        assert_ne!(s.s_max_normal, b.s_max_normal);
        assert_ne!(s.s_max_normal, c.s_max_normal);
        assert_ne!(s.s_max_spare, a.s_max_spare);
        assert_ne!(s.s_max_spare, c.s_max_spare);
        assert_ne!(s.omega_normal_at_min_deg, a.omega_normal_at_min_deg);
        assert_ne!(s.omega_normal_at_min_deg, c.omega_normal_at_min_deg);
        assert_ne!(s.fuel_per_1000, c.fuel_per_1000);
    }

    /// docs/281：`un1530_from_world_rows` 走同一个 `from_world_rows_with_spec`，带 UN1530 spec；
    /// `s_max = 150`（待机后 `+120`）、`far=5000/near=1000/A=25`、`type_1000=true`（0x1530 & 0xF000）。
    #[test]
    fn un1530_from_world_rows_initializes_un1530_spec() {
        let rows = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, -12600.0, 1.0,
        ];
        let u = MotionUnitState::un1530_from_world_rows(rows, 30000);
        assert_eq!(u.spec, MoveSpec::un1530());
        assert_eq!(u.pos, [0.0, 0.0, -12600.0], "FRIENDLY01 出生平移（docs/276：MU103=(0,0,-12600)）");
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!((u.s, u.accel, u.s_min), (0.0, 0.0, 0.0));
        assert_eq!(u.s_max, 150.0, "待机后 +120 = UN1530 s_max_normal=150");
        assert_eq!((u.spec.far, u.spec.near, u.spec.accel), (5000.0, 1000.0, 25.0));
        assert!(u.throttle_enabled && u.type_1000 && !u.attack_run, "UN1530 & 0xF000 == 0x1000");
        assert_eq!(u.fuel, 30000, "真表 #102=30000");
    }

    /// docs/282（Round128）：UN1520（MU104/MU105）的 `MoveSpec` 逐字段等于真表 `#110..#134`
    /// （本轮只读直读 `_tmp/round128_mu104_probe.log`：8/15/240/4、12/14/200/8、10/40、far 4000、near 500）。
    #[test]
    fn un1520_spec_matches_table_truth_and_f32_slopes() {
        let s = MoveSpec::un1520();
        assert_eq!((s.s_min_normal, s.s_max_normal), (8.0, 240.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (15.0, 4.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (12.0, 200.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (14.0, 8.0));
        assert_eq!(s.fuel_per_1000, 10);
        assert_eq!(s.accel, 40.0);
        assert_eq!((s.far, s.near), (4000.0, 500.0));
        // f32 现算的斜率/截距与 ctor 同式（按位相等）。
        let sn = (4.0_f32.to_radians() - 15.0_f32.to_radians()) / (240.0_f32 - 8.0_f32);
        let bn = 15.0_f32.to_radians() - sn * 8.0_f32;
        let ss = (8.0_f32.to_radians() - 14.0_f32.to_radians()) / (200.0_f32 - 12.0_f32);
        let bs = 14.0_f32.to_radians() - ss * 12.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点 ω：正常 8→15°/s、240→4°/s；备用 12→14°/s、200→8°/s。
        approx(s.omega_max(8.0, MoveMode::Normal).to_degrees(), 15.0, 2e-3);
        approx(s.omega_max(240.0, MoveMode::Normal).to_degrees(), 4.0, 2e-3);
        approx(s.omega_max(12.0, MoveMode::Spare).to_degrees(), 14.0, 2e-3);
        approx(s.omega_max(200.0, MoveMode::Spare).to_degrees(), 8.0, 2e-3);
        approx(s.omega_max(8.0, MoveMode::Normal), 15.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(240.0, MoveMode::Normal), 4.0_f32.to_radians(), 2e-5);
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        assert_eq!(s.profile(MoveMode::Normal), (8.0, 240.0));
        assert_eq!(s.profile(MoveMode::Spare), (12.0, 200.0));
        // 与 UN1001/UN1002/UN1004/UN1530 不同（不是借用的替身）。
        let a = MoveSpec::un1001();
        let b = MoveSpec::un1002();
        let c = MoveSpec::un1004();
        let d = MoveSpec::un1530();
        assert_ne!(s.accel, a.accel);
        assert_ne!(s.accel, b.accel);
        assert_ne!(s.accel, c.accel);
        assert_ne!(s.accel, d.accel);
        assert_ne!(s.s_max_normal, a.s_max_normal);
        assert_ne!(s.s_max_normal, b.s_max_normal);
        assert_ne!(s.s_max_normal, c.s_max_normal);
        assert_ne!(s.s_max_normal, d.s_max_normal);
        assert_ne!(s.s_max_spare, a.s_max_spare);
        assert_ne!(s.s_max_spare, c.s_max_spare);
        assert_ne!(s.s_max_spare, d.s_max_spare);
        assert_ne!(s.omega_normal_at_min_deg, a.omega_normal_at_min_deg);
        assert_ne!(s.omega_normal_at_min_deg, c.omega_normal_at_min_deg);
        assert_ne!(s.omega_normal_at_min_deg, d.omega_normal_at_min_deg);
        assert_ne!(s.near, d.near);
    }

    /// docs/282：`un1520_from_world_rows` 走同一个 `from_world_rows_with_spec`，带 UN1520 spec；
    /// `s_max = 240`（待机后 `+120`）、`far=4000/near=500/A=40`、`type_1000=true`（0x1520 & 0xF000）。
    #[test]
    fn un1520_from_world_rows_initializes_un1520_spec() {
        let rows = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, -12600.0, 1.0,
        ];
        let u = MotionUnitState::un1520_from_world_rows(rows, 10000);
        assert_eq!(u.spec, MoveSpec::un1520());
        assert_eq!(u.pos, [0.0, 0.0, -12600.0]);
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!((u.s, u.accel, u.s_min), (0.0, 0.0, 0.0));
        assert_eq!(u.s_max, 240.0, "待机后 +120 = UN1520 s_max_normal=240");
        assert_eq!((u.spec.far, u.spec.near, u.spec.accel), (4000.0, 500.0, 40.0));
        assert!(u.throttle_enabled && u.type_1000 && !u.attack_run, "UN1520 & 0xF000 == 0x1000");
        assert_eq!(u.fuel, 10000, "真表 #102=10000");
    }

    /// docs/285（Round131）：UN2107（MU201/202/204/206/208/211）的 `MoveSpec` 逐字段等于
    /// `Unit_EF1.idx` 真表 `#110..#134`（`_tmp/_dump_unit_ef1.txt` `[UN2107]`：
    /// 8/12°/160/3°、12/10°/140/4°、10/25、far 5000、near 1000）；
    /// UN2110 与 UN1520 的 `#110..#131` 逐字段相同 → `un2110()` 与 `un1520()` 按位相等。
    #[test]
    fn un2107_un2110_specs_match_ef1_table_truth_and_f32_slopes() {
        let s = MoveSpec::un2107();
        assert_eq!((s.s_min_normal, s.s_max_normal), (8.0, 160.0));
        assert_eq!((s.omega_normal_at_min_deg, s.omega_normal_at_max_deg), (12.0, 3.0));
        assert_eq!((s.s_min_spare, s.s_max_spare), (12.0, 140.0));
        assert_eq!((s.omega_spare_at_min_deg, s.omega_spare_at_max_deg), (10.0, 4.0));
        assert_eq!(s.fuel_per_1000, 10);
        assert_eq!(s.accel, 25.0);
        assert_eq!((s.far, s.near), (5000.0, 1000.0));
        // f32 现算的斜率/截距与 ctor 同式（按位相等）。
        let sn = (3.0_f32.to_radians() - 12.0_f32.to_radians()) / (160.0_f32 - 8.0_f32);
        let bn = 12.0_f32.to_radians() - sn * 8.0_f32;
        let ss = (4.0_f32.to_radians() - 10.0_f32.to_radians()) / (140.0_f32 - 12.0_f32);
        let bs = 10.0_f32.to_radians() - ss * 12.0_f32;
        assert_eq!(s.slope_normal.to_bits(), sn.to_bits());
        assert_eq!(s.intercept_normal.to_bits(), bn.to_bits());
        assert_eq!(s.slope_spare.to_bits(), ss.to_bits());
        assert_eq!(s.intercept_spare.to_bits(), bs.to_bits());
        // 端点 ω：正常 8→12°/s、160→3°/s；备用 12→10°/s、140→4°/s。
        approx(s.omega_max(8.0, MoveMode::Normal).to_degrees(), 12.0, 2e-3);
        approx(s.omega_max(160.0, MoveMode::Normal).to_degrees(), 3.0, 2e-3);
        approx(s.omega_max(12.0, MoveMode::Spare).to_degrees(), 10.0, 2e-3);
        approx(s.omega_max(140.0, MoveMode::Spare).to_degrees(), 4.0, 2e-3);
        approx(s.omega_max(8.0, MoveMode::Normal), 12.0_f32.to_radians(), 2e-5);
        approx(s.omega_max(160.0, MoveMode::Normal), 3.0_f32.to_radians(), 2e-5);
        assert!(s.slope_normal < 0.0 && s.slope_spare < 0.0);
        assert_eq!(s.profile(MoveMode::Normal), (8.0, 160.0));
        assert_eq!(s.profile(MoveMode::Spare), (12.0, 140.0));
        // 不是任何 AW 构造器的替身，也不是 UN2110 的替身。
        for other in [
            MoveSpec::un1001(),
            MoveSpec::un1002(),
            MoveSpec::un1004(),
            MoveSpec::un1530(),
            MoveSpec::un1520(),
            MoveSpec::un2110(),
        ] {
            assert_ne!(s, other, "UN2107 必须用自己的真表");
        }
        // UN1530 同为 A=25、far=5000、near=1000，但 s_max_normal(160 vs 150) 与 ω 曲线不同 → 两个 spec 不相等。
        assert_eq!(
            (s.accel, s.far, s.near),
            (MoveSpec::un1530().accel, MoveSpec::un1530().far, MoveSpec::un1530().near),
            "UN2107 与 UN1530 的 A/far/near 碰巧相同（真表）"
        );
        assert_ne!(s.s_max_normal, MoveSpec::un1530().s_max_normal);
        assert_ne!(s.omega_normal_at_min_deg, MoveSpec::un1530().omega_normal_at_min_deg);
        assert_ne!(s, MoveSpec::un1530());

        let e = MoveSpec::un2110();
        let a = MoveSpec::un1520();
        assert_eq!(
            (e.s_min_normal, e.s_max_normal, e.omega_normal_at_min_deg, e.omega_normal_at_max_deg),
            (8.0, 240.0, 15.0, 4.0)
        );
        assert_eq!(
            (e.s_min_spare, e.s_max_spare, e.omega_spare_at_min_deg, e.omega_spare_at_max_deg),
            (12.0, 200.0, 14.0, 8.0)
        );
        assert_eq!((e.fuel_per_1000, e.accel), (10, 40.0));
        assert_eq!((e.far, e.near), (4000.0, 500.0));
        // UN2110 与 UN1520 的 #110..#134 浮点字段逐位相同（等同委托）。
        assert_eq!(e, a, "docs/284 §4.3：UN2110 的 #110..#131 与 UN1520 逐字段相同");
        assert_eq!(e.slope_normal.to_bits(), a.slope_normal.to_bits());
        assert_eq!(e.intercept_normal.to_bits(), a.intercept_normal.to_bits());
        assert_eq!(e.slope_spare.to_bits(), a.slope_spare.to_bits());
        assert_eq!(e.intercept_spare.to_bits(), a.intercept_spare.to_bits());
        assert_ne!(e, s, "UN2110 ≠ UN2107");
    }

    /// docs/285（Round131）：`un2107_from_world_rows` / `un2110_from_world_rows` 走
    /// `from_world_rows_with_spec` 的同一套初始化，但 `type_1000=false`：
    /// 原版 `(unit+430 & 0xF000) == 0x1000`（0x2107/0x2110 → 0x2000 类 MF → false）决定
    /// 「燃料 0 强制刹车」（`47DBB0` L86070）与「位移扣油」（`47EAA0` L87534）两个门。
    #[test]
    fn un2107_un2110_from_world_rows_initialize_spec_and_type_1000_false() {
        let rows_202 = [
            -0.621148, 0.0, 0.783694, 0.0, 0.0, 1.0, 0.0, 0.0, -0.783694, 0.0, -0.621148, 0.0,
            -7600.0, -2100.0, 13000.0, 1.0,
        ];
        let u = MotionUnitState::un2107_from_world_rows(rows_202, 30000);
        assert_eq!(u.spec, MoveSpec::un2107());
        assert_eq!(u.pos, [-7600.0, -2100.0, 13000.0], "MU202 的 au 帧 ENEMY02 平移（docs/284 §1）");
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!(u.forward(), [-0.783694, 0.0, -0.621148], "F = rows[2][0..3]");
        assert_eq!((u.s, u.accel, u.s_min), (0.0, 0.0, 0.0));
        assert_eq!(u.s_max, 160.0, "待机后 +120 = UN2107 s_max_normal=160");
        assert_eq!((u.spec.far, u.spec.near, u.spec.accel), (5000.0, 1000.0, 25.0));
        assert!(u.throttle_enabled && !u.attack_run);
        assert!(!u.type_1000, "UN2107 & 0xF000 == 0x2000 → 不是 0x1000 类");
        assert_eq!((u.fuel, u.odometer, u.throttle_flags, u.accel_mode), (30000, 0.0, 0, 0));
        // 对照：同一组 rows 用 UN1520 构造 → type_1000=true（0x1520 & 0xF000 == 0x1000）。
        let aw = MotionUnitState::un1520_from_world_rows(rows_202, 30000);
        assert!(aw.type_1000);
        assert_eq!(aw.pos, u.pos);

        let rows_203 = [
            0.127065, 0.0, 0.991894, 0.0, 0.0, 1.0, 0.0, 0.0, -0.991894, 0.0, 0.127065, 0.0,
            -1300.0, 1400.0, 11200.0, 1.0,
        ];
        let v = MotionUnitState::un2110_from_world_rows(rows_203, 10000);
        assert_eq!(v.spec, MoveSpec::un2110());
        assert_eq!(v.spec, MoveSpec::un1520(), "UN2110 的 spec 与 UN1520 按位相同");
        assert_eq!(v.pos, [-1300.0, 1400.0, 11200.0], "MU203 的 au 帧 ENEMY03 平移（docs/284 §1）");
        assert_eq!(v.prev_pos, v.pos);
        assert_eq!(v.forward(), [-0.991894, 0.0, 0.127065]);
        assert_eq!((v.s, v.accel, v.s_min), (0.0, 0.0, 0.0));
        assert_eq!(v.s_max, 240.0, "待机后 +120 = UN2110 s_max_normal=240");
        assert_eq!((v.spec.far, v.spec.near, v.spec.accel), (4000.0, 500.0, 40.0));
        assert!(v.throttle_enabled && !v.attack_run);
        assert!(!v.type_1000, "UN2110 & 0xF000 == 0x2000 → 不是 0x1000 类");
        assert_eq!((v.fuel, v.odometer, v.throttle_flags, v.accel_mode), (10000, 0.0, 0, 0));
    }

    #[test]
    fn motion_state_from_world_rows_reads_pos_and_forward_row() {
        let rows = [
            -0.997564, 0.0, 0.069757, 0.0, 0.0, 1.0, 0.0, 0.0, -0.069757, 0.0, -0.997564, 0.0,
            2800.0, 600.0, -6800.0, 1.0,
        ];
        let u = MotionUnitState::un1002_from_world_rows(rows, 10000);
        assert_eq!(u.pos, [2800.0, 600.0, -6800.0]);
        assert_eq!(u.prev_pos, u.pos);
        assert_eq!(u.forward(), [-0.069757, 0.0, -0.997564], "F = rows[2][0..3] (+164..172)");
        assert_eq!((u.s, u.accel), (0.0, 0.0));
        assert_eq!((u.s_min, u.s_max), (0.0, 650.0), "待机后 +124=0,+120=650");
        assert!(u.throttle_enabled && u.type_1000 && !u.attack_run);
    }

    // ---------------- 旋转矩阵 ----------------

    #[test]
    fn rotation_rows_is_orthonormal_right_handed_row_vector_matrix() {
        let r = rotation_rows([0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
        // 行向量 (1,0,0)·R = 第 0 行 = (cos,sin,0) = (0,1,0).
        let x = rotate_row([1.0, 0.0, 0.0], r);
        let y = rotate_row([0.0, 1.0, 0.0], r);
        approx(x[0], 0.0, 1e-6);
        approx(x[1], 1.0, 1e-6);
        approx(x[2], 0.0, 1e-6);
        approx(y[0], -1.0, 1e-6);
        approx(y[1], 0.0, 1e-6);
        approx(y[2], 0.0, 1e-6);
        // 正交归一 + det=+1。
        for i in 0..3 {
            for j in 0..3 {
                let d = r[0][i] * r[0][j] + r[1][i] * r[1][j] + r[2][i] * r[2][j];
                approx(d, if i == j { 1.0 } else { 0.0 }, 1e-5);
            }
        }
        let det = r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
            - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0]);
        approx(det, 1.0, 1e-5);
        // 30° 局部旋转：F=(1,0,0) → (cos30, sin30, 0)。
        let r30 = rotation_rows([0.0, 0.0, 1.0], 30.0_f32.to_radians());
        let v = rotate_row([1.0, 0.0, 0.0], r30);
        approx(v[0], 30.0_f32.to_radians().cos(), 1e-6);
        approx(v[1], 30.0_f32.to_radians().sin(), 1e-6);
        approx(v[2], 0.0, 1e-6);
    }

    #[test]
    fn turn_rotates_toward_d_by_exact_axis_angle_and_never_snaps() {
        let mut u = unit_face_x(10000);
        let d = [0.0, 1.0, 0.0]; // 90° 左转（+Z 轴）
        let info = turn_and_throttle_47dbb0(&mut u, d, 1.0 / 60.0, MoveMode::Normal);
        // s=0 → ω=b≈1.9833 rad/s, C≈0.03306；θdt=π/2/60≈0.02618：C/2≈0.01653 ≤ θdt < C → a=0、+1144=1、转 θdt。
        assert!(info.c > info.theta_dt, "C > θdt");
        approx(info.theta, std::f32::consts::FRAC_PI_2, 1e-4);
        approx(info.rotated, info.theta_dt, 1e-7);
        approx(info.accel_cmd, 0.0, 1e-6);
        assert_eq!(u.accel, 0.0);
        assert_eq!(u.accel_mode, 1);
        assert_eq!((u.s_min, u.s_max), (100.0, 650.0));
        assert_eq!(u.throttle_flags & 0x30, 0x10);
        // F 转动了恰好 θdt，而不是瞬间对准 D。
        let f = u.forward();
        approx(len3(f), 1.0, 1e-5);
        approx(angle_between(f, d), std::f32::consts::FRAC_PI_2 - info.theta_dt, 1e-4);
        // 行主序/右手：x 朝 +y 转 → z 分量应为 sin(小角)。
        approx(f[1], info.theta_dt.sin(), 1e-5);
        approx(u.rot[1][1], info.theta_dt.cos(), 1e-5);
        // s 未变（47DBB0 不写 +112）、位置未变。
        assert_eq!(u.s, 0.0);
        assert_eq!(u.pos, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn turn_three_bands_signs_and_modes() {
        // 固定 s=500 正常档：ω=500*slope+b；C=ω/60。选 θ 命中三档。
        let spec = MoveSpec::un1002();
        let s = 500.0_f32;
        let dt = 1.0 / 60.0;
        let c = spec.omega_max(s, MoveMode::Normal) * dt;
        // 构造单位：F 朝向 (1,0,0)，D 在 xy 平面 θ 角。
        let make = |theta: f32| {
            let mut u = unit_face_x(10000);
            u.s = s;
            u.throttle_flags = 0x30;
            u.accel_mode = 9;
            let d = [theta.cos(), theta.sin(), 0.0];
            (u, d)
        };
        // 档 1：θdt < C/3 → +A、accel_mode=0、转 θdt。
        let theta = (c / 3.0) * 0.5 / dt;
        let (mut u, d) = make(theta);
        let i = turn_and_throttle_47dbb0(&mut u, d, dt, MoveMode::Normal);
        assert!(i.theta_dt < c / 3.0);
        assert_eq!(i.accel_cmd, 200.0);
        assert_eq!(u.accel_mode, 0);
        approx(i.rotated, i.theta_dt, 1e-7);
        approx(angle_between(u.forward(), d), i.theta - i.theta_dt, 1e-4);
        // 档 2：C/3 ≤ θdt < C/2 → +A、accel_mode 不写（保留 9）、转 θdt。
        let theta = c * 0.42 / dt;
        let (mut u, d) = make(theta);
        let i = turn_and_throttle_47dbb0(&mut u, d, dt, MoveMode::Normal);
        assert!(i.theta_dt >= c * 0.33333334 && i.theta_dt < c * 0.66666669);
        assert_eq!(i.accel_cmd, 200.0);
        assert_eq!(u.accel_mode, 9, "中档不写 +1144");
        approx(i.rotated, i.theta_dt, 1e-7);
        // 档 3a：C/2 ≤ θdt 且 C > θdt → a=0、accel_mode=1、转 θdt。
        let theta = c * 0.9 / dt;
        let (mut u, d) = make(theta);
        let i = turn_and_throttle_47dbb0(&mut u, d, dt, MoveMode::Normal);
        assert!(i.theta_dt >= c / 2.0 && i.theta_dt < c);
        assert_eq!(i.accel_cmd, 0.0);
        assert_eq!(u.accel_mode, 1);
        approx(i.rotated, i.theta_dt, 1e-7);
        // 档 3b：C ≤ θdt → a=-A、accel_mode=1、只转 C（角速度上限）。
        let theta = (c * 2.0) / dt;
        let (mut u, d) = make(theta);
        let i = turn_and_throttle_47dbb0(&mut u, d, dt, MoveMode::Normal);
        assert!(i.theta_dt >= c);
        assert_eq!(i.accel_cmd, -200.0);
        assert_eq!(u.accel_mode, 1);
        approx(i.rotated, c, 1e-7);
        approx(angle_between(u.forward(), d), i.theta - c, 1e-3);
        // 备用档：s=300 → ω≈300*slope_spare+intercept_spare；flags=0x20、s_min/s_max=250/400。
        let mut u = unit_face_x(10000);
        u.s = 300.0;
        u.throttle_flags = 0x30;
        let i = turn_and_throttle_47dbb0(&mut u, [0.0, 1.0, 0.0], dt, MoveMode::Spare);
        approx(i.omega_max, spec.omega_max(300.0, MoveMode::Spare), 1e-6);
        assert_eq!((u.s_min, u.s_max), (250.0, 400.0));
        assert_eq!(u.throttle_flags & 0x30, 0x20, "备用档清 0x30 后置 0x20");
        assert_eq!(u.s, 300.0, "47DBB0 不写 +112");
    }

    #[test]
    fn turn_forced_brake_when_fuel_zero_for_type_1000_only() {
        // 好对准（+A 档）但燃料 0 → 强制 -A。
        let mut u = unit_face_x(0);
        u.s = 300.0;
        let i = turn_and_throttle_47dbb0(&mut u, [1.0, 0.0, 0.0], 1.0 / 60.0, MoveMode::Normal);
        assert_eq!(i.theta, 0.0, "完全对准 → 本该 +A");
        assert_eq!(i.accel_cmd, -200.0);
        assert_eq!(u.accel, -200.0);
        // 非 0x1000 类不强制。
        let mut u = unit_face_x(0);
        u.s = 300.0;
        u.type_1000 = false;
        let i = turn_and_throttle_47dbb0(&mut u, [1.0, 0.0, 0.0], 1.0 / 60.0, MoveMode::Normal);
        assert_eq!(i.accel_cmd, 200.0, "非 0x1000 类不触发燃料强制刹车");
        // 有燃料不强制。
        let mut u = unit_face_x(1);
        u.s = 300.0;
        let i = turn_and_throttle_47dbb0(&mut u, [1.0, 0.0, 0.0], 1.0 / 60.0, MoveMode::Normal);
        assert_eq!(i.accel_cmd, 200.0);
    }

    #[test]
    fn turn_tiny_dt_skips_throttle_bands_and_does_not_rotate() {
        let mut u = unit_face_x(10000);
        u.s = 300.0;
        u.accel = 123.0;
        u.s_min = 7.0;
        u.s_max = 900.0;
        let before = u.clone();
        let i = turn_and_throttle_47dbb0(&mut u, [0.0, 1.0, 0.0], 0.00005, MoveMode::Normal);
        assert_eq!(i.rotated, 0.0);
        assert_eq!(u.rot, before.rot, "|dt|<=1e-4 不旋转");
        assert_eq!(u.s_min, 7.0, "不写 +124");
        assert_eq!(u.s_max, 900.0, "不写 +120");
        assert_eq!(u.accel, 123.0, "不写 +116");
        assert_eq!(i.accel_cmd, 123.0);
    }

    #[test]
    fn turn_throttle_disabled_clears_commands() {
        let mut u = unit_face_x(10000);
        u.s = 300.0;
        u.accel = 55.0;
        u.s_min = 100.0;
        u.s_max = 650.0;
        u.throttle_flags = 0x20;
        u.throttle_enabled = false;
        let i = turn_and_throttle_47dbb0(&mut u, [0.0, 1.0, 0.0], 1.0 / 60.0, MoveMode::Normal);
        assert_eq!((u.s_min, u.s_max, u.accel, i.accel_cmd), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(u.rot, unit_face_x(10000).rot, "不旋转");
    }

    #[test]
    fn turn_far_misaligned_reduces_angle_by_c_each_frame_and_converges() {
        // 从背面（180°）开始，每帧最多转 C；不会瞬移对正。
        let mut u = unit_face_x(10000);
        let d = [-1.0, 0.0, 0.0];
        let mut prev_angle = std::f32::consts::PI;
        for frame in 0..400 {
            let i = turn_and_throttle_47dbb0(&mut u, d, 1.0 / 60.0, MoveMode::Normal);
            let ang = angle_between(u.forward(), d);
            if frame < 10 {
                assert!(i.rotated <= i.c + 1e-6, "每帧旋转 <= C");
                assert!(ang < prev_angle || prev_angle < 0.02, "角度单调减");
            }
            approx(len3(u.forward()), 1.0, 1e-4);
            prev_angle = ang;
            if ang < 0.01 {
                break;
            }
        }
        assert!(prev_angle < 0.02, "400 帧内应基本对准：{prev_angle}");
    }

    // ---------------- 47E0B0 / 47E170 ----------------

    #[test]
    fn full_throttle_and_brake_write_exact_fields() {
        let mut u = unit_face_x(10000);
        u.s = 333.0;
        u.accel = -55.0;
        u.s_min = 1.0;
        u.s_max = 2.0;
        u.throttle_flags = 0x30;
        full_throttle_47e0b0(&mut u);
        assert_eq!((u.s_min, u.s_max, u.accel), (100.0, 650.0, 200.0));
        assert_eq!(u.throttle_flags & 0x30, 0x10);
        assert_eq!(u.s, 333.0, "E0B0 不改 +112");
        brake_47e170(&mut u);
        assert_eq!((u.s_min, u.s_max, u.accel), (0.0, 650.0, -200.0));
        assert_eq!(u.throttle_flags & 0x30, 0, "E170 清 0x30");
        // throttle 不允许：E0B0 清三指令；E170 仍写 -A/650/0（伪 C 无门控）。
        let mut u = unit_face_x(10000);
        u.throttle_enabled = false;
        u.throttle_flags = 0x30;
        full_throttle_47e0b0(&mut u);
        assert_eq!((u.s_min, u.s_max, u.accel), (0.0, 0.0, 0.0));
        brake_47e170(&mut u);
        assert_eq!((u.s_min, u.s_max, u.accel), (0.0, 650.0, -200.0));
        assert_eq!(u.throttle_flags & 0x30, 0);
    }

    // ---------------- 455C20 速度积分/位移 ----------------

    #[test]
    fn velocity_integrator_endpoint_and_overshoot_semantics() {
        let dt = 1.0 / 60.0;
        let step = dt * 200.0; // 3.3333333
        approx(step, 3.3333333, 1e-5);
        // 常规加速：s=200 → 203.333（一步可越过 s_min，也可越过 s_max）。
        let s = integrate_velocity_455c20(200.0, step, 100.0, 650.0);
        approx(s, 200.0 + step, 1e-6);
        // s 恰好 = s_max 且 step>0 → 停在 s_max。
        assert_eq!(integrate_velocity_455c20(650.0, step, 100.0, 650.0), 650.0);
        // s=649（差<1e-4? 否）→ 常规分支：一步加到 652.333（原版不夹回 s_max）。
        let s = integrate_velocity_455c20(649.0, step, 100.0, 650.0);
        approx(s, 652.333_3, 1e-3);
        assert!(s > 650.0, "原版端点内一步可越过上界");
        // 越界后下一步 step>0：s > s_max，s_max < s-mag? 650 < 649.0 否 → 直接回 s_max。
        let s2 = integrate_velocity_455c20(s, step, 100.0, 650.0);
        assert_eq!(s2, 650.0);
        // 越界后大负 step：s_max < s - |step| → step=-|step| 后 s+=step。
        let s3 = integrate_velocity_455c20(800.0, -step, 100.0, 650.0);
        approx(s3, 800.0 - step, 1e-5);
        // 越界且 |step| 够一步回到 650 以内 → s=s_max。
        let s4 = integrate_velocity_455c20(652.0, -step, 100.0, 650.0);
        assert_eq!(s4, 650.0);
        // s 恰好 = s_min 且 step<0 → 停 s_min。
        assert_eq!(integrate_velocity_455c20(100.0, -step, 100.0, 650.0), 100.0);
        // s 在 s_min 下方（s=0）且 |step| 不足到 s_min → step 取正、向 s_min 爬。
        approx(integrate_velocity_455c20(0.0, -step, 100.0, 650.0), step, 1e-6);
        approx(integrate_velocity_455c20(0.0, step, 100.0, 650.0), step, 1e-6);
        // s=98.333 < 100 且 |step|=3.333 → s+mag=101.67 >= s_min → 直接取 s_min。
        assert_eq!(integrate_velocity_455c20(98.333, step, 100.0, 650.0), 100.0);
        // s=0、s_min=0、step<0：s 在 s_min 的 1e-4 内 → 停 0（刹车不会变负）。
        assert_eq!(integrate_velocity_455c20(0.0, -step, 0.0, 650.0), 0.0);
        // 常规减速。
        approx(integrate_velocity_455c20(300.0, -step, 0.0, 650.0), 300.0 - step, 1e-6);
        // 负 step 但 s<s_min 且不在端点：仍按 |step| 向 s_min 爬（原版行为）。
        approx(integrate_velocity_455c20(50.0, -step, 100.0, 650.0), 50.0 + step, 1e-6);
    }

    #[test]
    fn velocity_climbs_from_zero_to_bounds_over_multiple_frames() {
        let mut u = unit_face_x(10000);
        full_throttle_47e0b0(&mut u); // s_min=100,s_max=650,a=+200
        u.s = 0.0;
        let dt = 1.0 / 60.0;
        let mut prev = 0.0;
        // 先 30 帧从 0 爬到 s_min=100（s 在 s_min 下方时 |step| 不足 → 取 +|step|）。
        let mut hit_min = None;
        for f in 0..190 {
            let info = integrate_455c20(&mut u, dt);
            assert!(u.s >= prev - 1e-5, "单调增 f={f}");
            prev = u.s;
            if hit_min.is_none() && (u.s - 100.0).abs() < 1e-3 {
                hit_min = Some(f);
            }
        }
        assert_eq!(hit_min, Some(29), "30 步（f=0..29）到 s_min=100");
        // 接近/到达 s_max：f32 累加可能在 `|s-s_max|<1e-4` 判定前一步越过 s_max（原版“端点内一步不夹”），
        // 随后 `s>s_max` 分支把它拉回 650；最多瞬时高出 1 个 step（=dt*a≈3.3333）。
        let mut max_s = 0.0_f32;
        for _ in 190..420 {
            integrate_455c20(&mut u, dt);
            max_s = max_s.max(u.s);
        }
        assert!(max_s <= 650.0 + dt * 200.0 + 1e-3, "瞬时最多高出一个 accel step：{max_s}");
        approx(u.s, 650.0, 1e-4);
        // 再跑若干帧：s 在 s_max 的 1e-4 内 → 保持 650。
        for _ in 0..10 {
            integrate_455c20(&mut u, dt);
            assert_eq!(u.s, 650.0);
        }
        // 全程位移 = Σ dt*s_old；无瞬移（每帧位移 <= 650*dt）。
        let disp = len3([u.pos[0], u.pos[1], u.pos[2]]);
        assert!(disp <= (650.0 + dt * 200.0) * dt * 420.0 + 1e-2);
        assert!(disp >= 100.0 * dt * 30.0, "至少以 s_min 走过 30 帧");
    }

    #[test]
    fn integrator_moves_along_old_forward_with_old_speed_and_writes_prev() {
        let mut u = unit_face_x(10000);
        full_throttle_47e0b0(&mut u); // s_min=100,s_max=650,a=+200
        u.s = 300.0;
        let dt = 1.0 / 60.0;
        let p0 = u.pos;
        let f0 = u.forward();
        let info = integrate_455c20(&mut u, dt);
        assert_eq!(u.prev_pos, p0, "prev = P（移动前）");
        // 位移用旧速度 300（而不是积分后的 303.333）。
        approx(info.old_s, 300.0, 1e-6);
        approx(info.new_s, 303.333_34, 1e-4);
        assert_eq!(u.s, info.new_s);
        let dp = [u.pos[0] - p0[0], u.pos[1] - p0[1], u.pos[2] - p0[2]];
        approx(len3(dp), 300.0 * dt, 1e-4);
        approx(len3(dp), info.displacement, 1e-4);
        for a in 0..3 {
            approx(dp[a], f0[a] * (dt * 300.0), 1e-4);
        }
        // 不沿“新 F”（本函数不做转向）。
        assert_eq!(u.forward(), f0);
    }

    #[test]
    fn fuel_deducts_per_1000_distance_and_y_clamps() {
        let mut u = unit_face_x(10000);
        full_throttle_47e0b0(&mut u);
        u.s = 600.0;
        let dt = 1.0 / 60.0;
        let fuel0 = u.fuel;
        let mut frames = 0;
        while frames < 400 && u.fuel == fuel0 {
            advance_motion_47eaa0(&mut u, dt);
            frames += 1;
        }
        assert_eq!(u.fuel, fuel0 - 15, "每满 1000 距离扣 #118=15 燃料");
        assert!(u.odometer < 1000.0 && u.odometer >= 0.0);
        // y 夹 [-4900,4900] 在积分前生效。
        let mut u = unit_face_x(10000);
        u.pos[1] = 9000.0;
        advance_motion_47eaa0(&mut u, dt);
        assert_eq!(u.pos[1], 4900.0, "y>4900 → 4900（随后按 F.y=0 不变）");
        let mut u = unit_face_x(10000);
        u.pos[1] = -9000.0;
        advance_motion_47eaa0(&mut u, dt);
        assert_eq!(u.pos[1], -4900.0);
    }

    // ---------------- 489E50 三状态机 / 0.1s 节拍 ----------------

    #[test]
    fn state_machine_clock_cadence_and_0_to_1_threshold() {
        let dt = 1.0 / 60.0;
        let mut owner = unit_face_x(10000);
        let mut target = MoveTarget::stationary([3999.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let mut task = MoveTask::new(target.pos);
        let mut transitions = Vec::new();
        for f in 0..40 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            if st.transition.is_some() {
                transitions.push((f, st.transition));
                assert_eq!(
                    st.action,
                    TaskAction::TurnAndThrottle(MoveMode::Normal),
                    "迁移当帧仍走旧状态动作"
                );
                assert!(!st.handoff, "状态0不调武器");
            }
            if f < 5 {
                assert!(st.transition.is_none(), "clock 未满 0.1s 不迁移 f={f}");
            }
        }
        // 6 帧后 clock=0.1（f32 近似：6/60 累计 0.09999999... 可能第 7 帧才 >=0.1）。找首次迁移帧。
        let (first_f, first_t) = transitions[0];
        assert_eq!(first_t, Some(TaskState::Transition));
        assert!(first_f == 5 || first_f == 6, "0.1s ≈ 6 帧（f32 累计），实际 f={first_f}");
        assert_eq!(transitions.len(), 1, "只迁移一次: {transitions:?}");
        assert_eq!(task.state, TaskState::Transition);
        // 迁移后 clock 余数 <0.1，随后每 6/7 帧一个节拍：在该帧动作仍为旧状态。
        // 再验证 dist=4000（不小于）不会迁移。
        let mut owner = unit_face_x(10000);
        let mut target = MoveTarget::stationary([4000.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let mut task = MoveTask::new(target.pos);
        for _ in 0..200 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            assert!(st.transition.is_none());
            assert_eq!(st.action, TaskAction::TurnAndThrottle(MoveMode::Normal));
        }
        assert_eq!(task.state, TaskState::Approach, "dist==4000 不小于 far → 不迁移");
        // dist 略小于 far 的同一拍：迁移。
        target.pos = [3999.0, 0.0, 0.0];
        let mut tr = None;
        for _ in 0..12 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            if st.transition.is_some() {
                tr = st.transition;
                break;
            }
        }
        assert_eq!(tr, Some(TaskState::Transition));
    }

    #[test]
    fn state_1_uses_spare_and_handoff_and_goes_to_attack_run_below_800() {
        let dt = 1.0 / 60.0;
        let mut owner = unit_face_x(10000);
        owner.s = 100.0;
        let mut target = MoveTarget::stationary([799.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let mut task = MoveTask::new(target.pos);
        task.state = TaskState::Transition;
        task.clock = 0.0;
        // 先跑一拍内不迁移的帧：动作为备用档 + 交接。
        let mut went_attack = false;
        for f in 0..30 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            assert_eq!(st.action, TaskAction::TurnAndThrottle(MoveMode::Spare));
            assert!(st.handoff, "状态1每帧 4847C0 交接");
            assert!(!st.done);
            if let Some(s) = st.transition {
                assert_eq!(s, TaskState::AttackRun);
                assert!(!went_attack);
                assert!(f == 5 || f == 6, "首个节拍在 0.1s，f={f}");
                went_attack = true;
                // 迁移当帧仍执行旧状态动作（备用 + 交接）。
                assert_eq!(st.action, TaskAction::TurnAndThrottle(MoveMode::Spare));
            }
            if went_attack {
                break;
            }
        }
        assert!(went_attack, "dist 799 < 800 → 状态1→2");
        assert_eq!(task.state, TaskState::AttackRun);
        assert_eq!((owner.s_min, owner.s_max), (250.0, 400.0), "备用档界");
        // 下一帧：状态2动作 = 47E0B0 + 交接 + owner+1184=1。
        owner.accel = 0.0;
        let st = tick_489e50(&mut task, &mut owner, &target, dt);
        assert_eq!(st.action, TaskAction::FullThrottle);
        assert!(st.handoff);
        assert!(owner.attack_run, "状态2置 owner+1184=1");
        assert_eq!((owner.s_min, owner.s_max, owner.accel), (100.0, 650.0, 200.0), "47E0B0 加满油门");
        // dist==800：不小于 → 不迁移（只有 flag_48 条件能迁移，但本夹具恒 0）。
        let mut owner2 = unit_face_x(10000);
        let mut target2 = MoveTarget::stationary([800.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let mut task2 = MoveTask::new(target2.pos);
        task2.state = TaskState::Transition;
        for _ in 0..60 {
            let st = tick_489e50(&mut task2, &mut owner2, &target2, dt);
            assert!(st.transition.is_none(), "dist==800 且 flag_48=0 → 不迁移");
        }
        assert_eq!(task2.state, TaskState::Transition);
        // flag_48>0（语义未证的保留条件）：target+48*4 > dist → 迁移。
        target2.flag_48 = 300.0;
        let mut tr = None;
        for _ in 0..12 {
            let st = tick_489e50(&mut task2, &mut owner2, &target2, dt);
            if st.transition.is_some() {
                tr = st.transition;
                break;
            }
        }
        assert_eq!(tr, Some(TaskState::AttackRun));
    }

    #[test]
    fn state_2_holds_below_far_and_returns_to_approach_at_exact_far() {
        let dt = 1.0 / 60.0;
        let mut owner = unit_face_x(10000);
        owner.s = 400.0;
        let mut target = MoveTarget::stationary([3999.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        let mut task = MoveTask::new(target.pos);
        task.state = TaskState::AttackRun;
        // dist=3999 < 4000 → 一直留在状态2（动作 E0B0 + 交接）。
        for _ in 0..60 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            assert!(st.handoff && st.action == TaskAction::FullThrottle);
            assert!(st.transition.is_none(), "dist<4000 不回状态0");
            assert_eq!(task.state, TaskState::AttackRun);
        }
        // dist==4000（>= far）→ 下一个 0.1s 节拍回状态0；迁移当帧仍执行状态2动作。
        target.pos = [4000.0, 0.0, 0.0];
        let mut tr = None;
        for f in 0..12 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            if let Some(s) = st.transition {
                assert_eq!(s, TaskState::Approach);
                assert_eq!(st.action, TaskAction::FullThrottle, "迁移当帧仍走状态2动作+交接");
                tr = Some(f);
                break;
            }
        }
        assert!(tr.is_some(), "dist==4000 >= far → 节拍内回状态0");
        assert_eq!(task.state, TaskState::Approach);
    }

    #[test]
    fn state_2_returns_to_approach_when_dist_reaches_or_exceeds_far() {
        // 状态2：直飞（F 固定、不转向）+ 47E0B0；dist >= 4000 的节拍 → 回 0。
        let dt = 1.0 / 60.0;
        let mut owner = unit_face_x(10000);
        owner.s = 650.0;
        // 让 owner 朝 +X 飞离位于原点的目标 → dist 增长。
        owner.pos = [4100.0, 0.0, 0.0];
        let target = MoveTarget::stationary([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let mut task = MoveTask::new(target.pos);
        task.state = TaskState::AttackRun;
        let f_before = owner.forward();
        let mut transitioned = None;
        for f in 0..20 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            assert!(st.handoff);
            if let Some(s) = st.transition {
                assert_eq!(s, TaskState::Approach);
                transitioned = Some(f);
                assert_eq!(st.action, TaskAction::FullThrottle, "迁移当帧仍走状态2动作+交接");
            }
            assert_eq!(owner.forward(), f_before, "47E0B0 不转向，直飞");
            if transitioned.is_some() {
                break;
            }
        }
        assert!(transitioned.is_some(), "dist>4000 在首个节拍回状态0");
        assert!(transitioned.unwrap() <= 6);
        assert_eq!(task.state, TaskState::Approach);
        // 回到状态0的下一帧：正常档 47DBB0 转向恢复。
        let st = tick_489e50(&mut task, &mut owner, &target, dt);
        assert_eq!(st.action, TaskAction::TurnAndThrottle(MoveMode::Normal));
        assert!(!st.handoff);
        assert_ne!(owner.forward(), f_before, "状态0 恢复朝目标转向");
    }

    #[test]
    fn invalid_target_brakes_and_returns_done_one() {
        let dt = 1.0 / 60.0;
        let mut owner = unit_face_x(10000);
        owner.s = 300.0;
        owner.accel = 200.0;
        owner.s_min = 100.0;
        owner.throttle_flags = 0x10;
        let mut target = MoveTarget::stationary([500.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
        target.valid = false;
        let mut task = MoveTask::new(target.pos);
        task.state = TaskState::Transition;
        task.clock = 0.5;
        let f_before = owner.forward();
        let st = tick_489e50(&mut task, &mut owner, &target, dt);
        assert!(st.done, "目标失效 → return 1");
        assert_eq!(st.action, TaskAction::Brake);
        assert!(!st.handoff);
        assert!(st.transition.is_none());
        assert_eq!((owner.s_min, owner.s_max, owner.accel), (0.0, 650.0, -200.0), "47E170");
        assert_eq!(owner.throttle_flags & 0x30, 0);
        assert_eq!(owner.forward(), f_before, "刹车不改朝向");
        assert_eq!(owner.s, 300.0, "47E170 不写 +112");
        // 随后 455C20 把速度刹到 0 并停住。
        let mut stopped_at = None;
        for f in 0..200 {
            advance_motion_47eaa0(&mut owner, dt);
            if owner.s == 0.0 {
                stopped_at = Some(f);
                break;
            }
        }
        assert!(stopped_at.is_some(), "E170 后 455C20 减速到 0");
        let p = owner.pos;
        for _ in 0..10 {
            advance_motion_47eaa0(&mut owner, dt);
            assert_eq!(owner.pos, p, "速度为 0 后不再移动");
            assert_eq!(owner.s, 0.0);
        }
    }

    // ---------------- 整段轨迹：朝目标收敛、不瞬移 ----------------

    #[test]
    fn full_mission_subset_converges_never_teleports_and_cycles_after_attack_run() {
        // 使用真实出生几何（au 帧）：MU101 GA002 → MU201 ENEMY01。
        let ga002 = [
            -0.997564, 0.0, 0.069757, 0.0, 0.0, 1.0, 0.0, 0.0, -0.069757, 0.0, -0.997564, 0.0,
            2800.0, 600.0, -6800.0, 1.0,
        ];
        let enemy01 = [
            -0.873772, 0.0, -0.486335, 0.0, 0.0, 1.0, 0.0, 0.0, 0.486335, 0.0, -0.873772, 0.0,
            -11300.0, 600.0, 6000.0, 1.0,
        ];
        let mut owner = MotionUnitState::un1002_from_world_rows(ga002, 10000);
        let target = MoveTarget::stationary([enemy01[12], enemy01[13], enemy01[14]], [enemy01[8], enemy01[9], enemy01[10]]);
        let d0 = len3([
            target.pos[0] - owner.pos[0],
            target.pos[1] - owner.pos[1],
            target.pos[2] - owner.pos[2],
        ]);
        approx(d0, 19043.37, 0.1);
        let mut task = MoveTask::new(target.pos);
        let dt = 1.0 / 60.0;
        let mut prev_pos = owner.pos;
        let mut max_step = 0.0_f32;
        let mut max_s = 0.0_f32;
        let mut first_state1 = None;
        let mut first_state2 = None;
        let mut min_dist = d0;
        let mut handoff_frames = 0u32;
        let mut state_after_attack_run = None;
        let mut second_approach = false;
        let mut state1_frames = 0;
        let mut state2_frames = 0;
        let mut prev_state = task.state;
        let max_frames = 60 * 70;
        for f in 0..max_frames {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            if st.handoff {
                handoff_frames += 1;
            }
            let _info = advance_motion_47eaa0(&mut owner, dt);
            let step = len3([
                owner.pos[0] - prev_pos[0],
                owner.pos[1] - prev_pos[1],
                owner.pos[2] - prev_pos[2],
            ]);
            max_step = max_step.max(step);
            prev_pos = owner.pos;
            max_s = max_s.max(owner.s);
            // 无瞬移：每帧位移 ≤ 本帧 s_old*dt；s_old 的瞬时值最多越过 s_max 一个 accel step
            //（455C20 端点判定的 f32 累加效应），故上界 = (650 + dt*A)*dt。
            assert!(
                step <= (650.0 + dt * 200.0) * dt + 1e-3,
                "每帧位移 <= s_max*dt + 一个 accel step 的 f32 余量（无瞬移）f={f} step={step}"
            );
            approx(len3(owner.forward()), 1.0, 2e-4);
            let dist = len3([
                target.pos[0] - owner.pos[0],
                target.pos[1] - owner.pos[1],
                target.pos[2] - owner.pos[2],
            ]);
            if f > 240 {
                min_dist = min_dist.min(dist);
            }
            if first_state1.is_none() && task.state == TaskState::Transition {
                first_state1 = Some((f, task.dist));
            }
            if first_state2.is_none() && task.state == TaskState::AttackRun {
                first_state2 = Some((f, task.dist));
            }
            if task.state != prev_state {
                if task.state == TaskState::Approach && prev_state == TaskState::AttackRun {
                    state_after_attack_run = Some((f, task.dist));
                }
                if task.state == TaskState::Approach && first_state2.is_some() {
                    second_approach = true;
                }
                prev_state = task.state;
            }
            match task.state {
                TaskState::Transition => state1_frames += 1,
                TaskState::AttackRun => state2_frames += 1,
                _ => {}
            }
            if second_approach && state_after_attack_run.is_some() && f > state_after_attack_run.unwrap().0 + 30 {
                break;
            }
        }
        let (f1, d1) = first_state1.expect("应进入状态1（dist<4000）");
        let (f2, d2) = first_state2.expect("应进入状态2（dist<800）");
        println!(
            "[move-test] d0={d0:.2} state1@f={f1}(t={:.2}s,d={d1:.2}) state2@f={f2}(t={:.2}s,d={d2:.2}) \
             2->0@f={:?} min_dist={min_dist:.2} max_s={max_s:.4} handoff_frames={handoff_frames} fuel={} odometer={:.2}",
            f1 as f32 / 60.0,
            f2 as f32 / 60.0,
            state_after_attack_run.map(|(f, d)| (f, (f as f32 / 60.0), d)),
            owner.fuel,
            owner.odometer,
        );
        assert!(d1 < 4000.0, "状态1入口距离 {d1}");
        assert!(d2 < 800.0, "状态2入口距离 {d2}");
        assert!(f1 < f2, "先 0→1 再 1→2");
        assert!(
            (f1 as f32 / 60.0) > 15.0 && (f1 as f32 / 60.0) < 40.0,
            "状态1入口时刻 {:.2}s（au 帧初距 19043）",
            f1 as f32 / 60.0
        );
        assert!(handoff_frames > 0);
        assert!(state1_frames > 0 && state2_frames > 0);
        assert!(max_s <= 650.0 + dt * 200.0 + 1e-3, "瞬时速度最多越过 s_max 一个 accel step={max_s}");
        assert!(max_s >= 650.0 - 1e-3, "达到过 s_max=650");
        assert!(min_dist < 1000.0, "攻击掠过后最近距离 {min_dist}");
        let (f3, d3) = state_after_attack_run.expect("状态2 飞离 >=4000 后应回状态0");
        assert!(d3 >= 4000.0, "2→0 入口距离 {d3}");
        assert!(second_approach, "回到状态0后继续接近（循环进场）");
        assert!(first_state1.unwrap().1 > 3900.0, "0→1 在 0.1s 节拍边界处 dist 略低于 4000");
        let _ = (f2, f3, min_dist);
        // 燃料消耗与位移一致：跑过 >19000 距离 → 至少扣 15×19=285（可能因最终掠过多扣）。
        assert!(owner.fuel <= 10000 - 15 * 19, "燃料 {}", owner.fuel);
        assert!(owner.fuel > 9000, "燃料仍充足 {}", owner.fuel);
    }

    /// docs/234：真实多轮回转单测（不依赖 bridge / WE200）：489E50 在第一次 ATTACK-RUN 飞离 ≥4000
    /// 后回到 state0，经 47DBB0 Normal 真实减速+转向再接近，至少完成两次 state2→0→1→2 循环；
    /// 全程逐帧无瞬移、速度/加速度在 UN1002 规格内、燃料只按 15/1000 里程扣。
    #[test]
    fn full_mission_multipass_reengage_cycles_are_real_and_bounded() {
        let ga002 = [
            -0.997564, 0.0, 0.069757, 0.0, 0.0, 1.0, 0.0, 0.0, -0.069757, 0.0, -0.997564, 0.0,
            2800.0, 600.0, -6800.0, 1.0,
        ];
        let enemy01 = [
            -0.873772, 0.0, -0.486335, 0.0, 0.0, 1.0, 0.0, 0.0, 0.486335, 0.0, -0.873772, 0.0,
            -11300.0, 600.0, 6000.0, 1.0,
        ];
        let mut owner = MotionUnitState::un1002_from_world_rows(ga002, 10000);
        let target = MoveTarget::stationary(
            [enemy01[12], enemy01[13], enemy01[14]],
            [enemy01[8], enemy01[9], enemy01[10]],
        );
        let mut task = MoveTask::new(target.pos);
        let dt = 1.0 / 60.0;
        let theta_deg = |u: &MotionUnitState| -> f32 {
            let to = [
                target.pos[0] - u.pos[0],
                target.pos[1] - u.pos[1],
                target.pos[2] - u.pos[2],
            ];
            let c = dot3(u.forward(), to) / (len3(u.forward()) * len3(to));
            c.clamp(-1.0, 1.0).acos().to_degrees()
        };
        let mut prev_pos = owner.pos;
        let mut prev_state = task.state;
        let mut max_step = 0.0_f32;
        let mut max_s = 0.0_f32;
        let mut blocks = 0i64;
        /// (帧, 迁移前状态, 迁移后状态, dist, s, θ°)。
        let mut transitions: Vec<(u32, TaskState, TaskState, f32, f32, f32)> = Vec::new();
        // 每两次 state2→0（回转）之间的 state0 帧数（用来证明回转不是一帧瞬移）。
        let mut state0_frames_since_reengage: Option<u32> = None;
        let mut turn_details: Vec<(u32, f32, f32)> = Vec::new(); // (state0帧数, θ入, θ出)
        let mut turn_theta_in = 0.0_f32;
        let mut state2_entries = 0u32;
        let mut reengages = 0u32;
        for f in 0..9000u32 {
            let st = tick_489e50(&mut task, &mut owner, &target, dt);
            let _ = st;
            let info = advance_motion_47eaa0(&mut owner, dt);
            if info.old_s > max_s {
                max_s = info.old_s;
            }
            let step = len3([
                owner.pos[0] - prev_pos[0],
                owner.pos[1] - prev_pos[1],
                owner.pos[2] - prev_pos[2],
            ]);
            max_step = max_step.max(step);
            assert!(
                step <= (650.0 + dt * 200.0) * dt + 1e-3,
                "f={f}: 每帧位移 {step} 超过 (650+200·dt)·dt 上界（禁止瞬移）"
            );
            prev_pos = owner.pos;
            // 由燃料差值累计里程扣费笔数（每笔 15）。
            let paid = (10000 - owner.fuel) / 15;
            if paid > blocks {
                assert_eq!(paid, blocks + 1, "f={f}: 单 tick 最多一笔 15/1000 里程油");
                assert!(owner.odometer < 1000.0, "f={f}: 扣费后 odometer 余数应回绕到 <1000：{}", owner.odometer);
                blocks = paid;
            }
            if task.state != prev_state {
                let theta = theta_deg(&owner);
                transitions.push((f, prev_state, task.state, task.dist, owner.s, theta));
                match task.state {
                    TaskState::Transition => {
                        if prev_state == TaskState::Approach {
                            if let Some(n) = state0_frames_since_reengage.take() {
                                turn_details.push((n, turn_theta_in, theta));
                            }
                        }
                    }
                    TaskState::AttackRun => {
                        state2_entries += 1;
                    }
                    TaskState::Approach => {
                        assert_eq!(prev_state, TaskState::AttackRun, "只有 state2 飞离 ≥4000 才回 state0");
                        assert!(
                            task.dist >= 4000.0,
                            "f={f}: state2→0 必须在 dist≥4000（实际 {}）",
                            task.dist
                        );
                        reengages += 1;
                        state0_frames_since_reengage = Some(0);
                        turn_theta_in = theta;
                    }
                }
                prev_state = task.state;
            }
            if let Some(n) = state0_frames_since_reengage.as_mut() {
                *n += 1;
            }
        }
        assert!(reengages >= 2, "9000 tick 内应至少真实回转 2 次（实际 {reengages}；transitions={transitions:?}）");
        assert!(state2_entries >= 3, "首轮 + 至少两轮再攻 = state2 至少进入 3 次（实际 {state2_entries}）");
        // 每次回转后都在 9000 tick 内再次进入 state1 → state2。
        for r in 0..reengages {
            let reengage_idx = transitions
                .iter()
                .enumerate()
                .filter(|(_, t)| t.1 == TaskState::AttackRun && t.2 == TaskState::Approach)
                .nth(r as usize)
                .map(|(i, _)| i)
                .expect("reengage transition");
            let after = &transitions[reengage_idx + 1..];
            let pos1 = after
                .iter()
                .position(|t| t.1 == TaskState::Approach && t.2 == TaskState::Transition)
                .unwrap_or_else(|| panic!("第 {} 次回转后应再次 state0→1：{transitions:?}", r + 1));
            let pos2 = after[pos1..]
                .iter()
                .position(|t| t.1 == TaskState::Transition && t.2 == TaskState::AttackRun)
                .unwrap_or_else(|| panic!("第 {} 次回转后再接近应再次 state1→2：{transitions:?}", r + 1));
            assert!(pos2 > 0, "再次进 state1 后才进 state2");
            assert!(after[pos1].3 < 4000.0, "再次 state0→1 的 dist 应 <4000：{}", after[pos1].3);
            assert!(after[pos1 + pos2].3 < 800.0, "再次 state1→2 的 dist 应 <800：{}", after[pos1 + pos2].3);
        }
        // state2→0 之后不是瞬移转向：state0 至少持续 150 帧，期间航向向目标真实转过 ≥60°。
        assert!(turn_details.len() >= 2, "应记录到至少两次 state0 回转：{turn_details:?}");
        for &(frames, theta_in, theta_out) in &turn_details {
            assert!(frames >= 150, "回转 state0 应持续 ≥150 帧（真实减速/转向）：{frames}");
            assert!(
                theta_in - theta_out >= 60.0,
                "回转期间航向应向目标真实转过 ≥60°：θ {theta_in}→{theta_out}"
            );
        }
        assert!(max_s <= 650.0 + dt * 200.0 + 1e-3, "max_s={max_s}");
        assert!(max_s >= 650.0 - 1e-3, "应达到 s_max=650，max_s={max_s}");
        assert!(max_step > 0.0 && max_step <= (650.0 + dt * 200.0) * dt + 1e-3, "max_step={max_step}");
        assert!(owner.fuel > 8000, "9000 tick 多轮后燃料仍应充足：fuel={}", owner.fuel);
        let used = 10000 - owner.fuel;
        assert_eq!(used % 15, 0, "纯移动只按 15/1000 扣燃料：used={used}");
        assert_eq!(used, 15 * blocks, "燃料账本 = 15×⌊里程/1000⌋");
    }

}
