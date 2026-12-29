//! SLG 真实 3D 背景（`SlgScene` 的 GPU 渲染接入；**不是**原版 1:1 完整画面）。
//!
//! 数据全部实时只读 `Assets`，与 `--debug 3d`（docs/181/183）同源：
//! * 单位实例 = `mp01_1_1.tbl`（19 个）或 `mp01_2_1.tbl`（21 个）的全部 AW/EF 槽；
//!   世界矩阵取 `STAGE #87`（`stage.au_x`）指向的 au 文件同名显示帧
//!   （0x0111 → `au01_1_1.x`，0x0121 → `au01_2_1.x`；`GA001`/`FRIENDLY01`/`ENEMY01`…；
//!   docs/182/183），缺失时回退 `UnitSpawn.matrix` 并记 warning。
//! * 模型 = `UnitDef.mox[0]`（A 档）→ `.mox [Mesh] #0`（LOD0）→ `fmt_x::load_static_x`
//!   （忠实三角拓扑；四边面扇形三角化）→ 每材质拆 part；贴图 `BMP 24bpp → RGBA8`。
//! * 相机 = 原版 cam1 首帧最小实现（docs/182 §6.1）：`STAGE #11=yaw,pitch,distance`；
//!   target = 焦点单位 `STAGE #10`（MU103）的 au 帧世界平移；`forward=(cos p·sin y,
//!   −sin p, cos p·cos y)`；`eye=target−d·forward`；`look_at_lh(eye,target,up)`；投影
//!   `SCENE #960=fovY,near,far`。**未含**目标偏移 0xA4 / 半径 r→d_min clamp / 盒碰撞 /
//!   平滑环 / cam2 切换 / 输入控制（M1 阶段相机固定首帧）。
//! * 灯光 = 真实 Light1/Light2 颜色 + `aa01_1_1.x` Light 帧世界矩阵第 3 行方向（docs/183 §3）。
//!
//! 失败策略：单个单位/贴图加载失败只跳过该单位/回退无贴图（记 warnings）；全部失败才
//! 返回 Err（`SlgScene` 随后保持旧 M1 占位画面）。GPU 资源在第一次 `draw` 时懒上传，
//! `release_gpu` 释放后可再次上传；测试/无 GPU 的 `sprites_with_sink` 路径完全不触碰本模块。

use std::collections::{HashMap, HashSet};

use rt_gfx::{
    Camera3d, Light3d, Mat4, Material3d, MeshDraw, MeshHandle, MeshVertex, Renderer, SpriteDraw,
    TextureId,
};

use crate::assets_source::Assets;

struct PartCpu {
    vertices: Vec<MeshVertex>,
    indices: Vec<u32>,
    material: Material3d,
    texture_key: Option<String>,
}

/// docs/247：一个单位在**本帧**的预览炮塔姿态（`479560` 累积角的画面表达）。
///
/// 只由 `preview=true` 的 EF 还击火控写入；默认局/旧 m2approach/m2gunfight/m2heavy 从不写入
/// → `turret_poses` 恒空 → `draw` 的每个 part 都用 `inst.world`（与旧实现逐字节相同）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TurretPose {
    /// `479560` 累积水平角（弧度，绕炮塔局部 up）。
    pub yaw: f32,
    /// `479560` 累积垂直角（弧度，绕炮塔局部 right）。
    pub pitch: f32,
}

impl TurretPose {
    /// 两轴都为 0 → 不需要覆盖（返回 `None`，`draw` 走旧路径）。
    ///
    /// docs/247：`weapon` 模块是 debug-tools-only（预览路线本身也只在 debug-tools 构建里存在），
    /// 所以非 debug 构建里这个函数恒 `None` —— 那时 `turret_poses` 也永远不会被写入。
    #[cfg(feature = "debug-tools")]
    fn rotation_about(&self, pivot: [f32; 3]) -> Option<rt_gfx::Mat4> {
        if self.yaw.abs() <= 1e-6 && self.pitch.abs() <= 1e-6 {
            return None;
        }
        // 炮塔帧自身局部旋转是单位阵（docs/247 探针），所以「绕局部 +Y/+X 转」在模型空间
        // 就是 `Ry(yaw)·Rx(pitch)`，枢轴是该帧的世界平移。
        let rot = super::weapon::turret_rotation_matrix(self.yaw, self.pitch);
        let m = super::weapon::mat4_rotate_about(&rot, pivot);
        Some(rt_gfx::Mat4::from_rows(m))
    }

    /// 非 debug-tools 构建：不存在预览路线，恒 `None`（`draw` 走旧路径）。
    #[cfg(not(feature = "debug-tools"))]
    fn rotation_about(&self, _pivot: [f32; 3]) -> Option<rt_gfx::Mat4> {
        None
    }
}

struct ModelCpu {
    parts: Vec<PartCpu>,
    /// 真实 motion 关键帧（仅当 `*_motion_0.x` 解析成功且每个 part 都绑定到同 Frame 的
    /// `Animation` 时 = Some；否则 None → 走既有静态首帧绘制，docs/223）。
    motion: Option<ModelMotion>,
    /// 单位/小行星模型使用的真实骨架（`.mox [Mesh] #Frame` → `*_frame.x`，docs/228）：
    /// Some(骨架文件名) 表示 parts 的局部几何已按该骨架的 Frame 世界矩阵摆放
    /// （原版 Iks3DGrp mox 加载先读 #Frame 建 Frame 层级、再把 mesh `.x` 挂到同名 Frame）。
    /// FX 模型（effect=true）不参与骨架合并 → None。
    skeleton: Option<String>,
    /// docs/247：预览炮塔转向的**节点覆盖**描述（仅 MU201 的 `ou36A.mox` 有值）。
    /// `None` = 该模型没有任何可转动的炮塔节点 → `draw` 走逐字节不变的旧路径。
    turret: Option<ModelTurret>,
}

/// docs/247：一个模型里「可被 `479560` 累积角转动」的真实炮塔节点。
///
/// 探针实测（`ou36A_frame.x` + `ou36A_0.x`）：`SCENE_ROOT → ou36_Root_01 → ou36_body →
/// ou36_Turret_01 → {ou36_cannon_1（槽0 三管共用的炮管网格）, muzzle01_1..3（无网格，仅 FX/位姿锚点）}`。
/// 因此**只有** `ou36_Turret_01` 子树里的网格 part 参与覆盖；`ou36_body`（船体）、
/// `ou36_Turret_02..06`（其余 5 槽）、`ou36_nozzle_01/02` 一律不动。
///
/// `ou36_Turret_01` 自身的局部旋转是单位阵（探针实测 row0=(1,0,0) row1=(0,1,0) row2=(0,0,1)），
/// 所以「绕炮塔局部 up/right 转」在这个模型里就等价于「绕模型 +Y/+X 转」，枢轴 = 该帧世界平移。
#[derive(Clone, Debug, PartialEq)]
struct ModelTurret {
    /// 炮塔帧在**模型空间**的枢轴（`ou36_Turret_01` 骨架世界矩阵第 3 行）。
    pivot: [f32; 3],
    /// 与 `parts` 一一对应：true = 该 part 属于炮塔子树（转动时施加旋转）。
    parts: Vec<bool>,
}

/// 一个真实 FX 模型的 motion 播放数据（`*_motion_0.x` 的 `AnimationSet`；docs/223）。
///
/// * `animations[p]` ↔ `ModelCpu.parts[p]`：素材实测每个 part 恰属一个被动画的 `Frame`
///   （`oe521A01..03`：1 个 `AnimationSet` 含 3 个 `Animation`，共用同一 `t_local` 时钟；
///   `oe130A01/02`、`oe521A04..06`：1 个 `Animation`）。
/// * `t` 的单位是**秒**（key time 毫秒 ÷ 1000；无 348 等倍率）；采样器对 t<首帧/NaN 回退首值、
///   区间线性/nlerp 插值、t>末帧夹末帧（不循环，`AnimationOptions=[1,0]`）。
struct ModelMotion {
    animations: Vec<fmt_x::MotionAnimation>,
    /// 全部 Animation 三条轨道末帧时间的最大值（秒）。
    #[allow(dead_code)]
    duration: f32,
    /// 各轴 scale 峰值（展示归一化：峰值姿势 ≈ 旧静态展示尺寸，避免双重放大）。
    peak_scale: [f32; 3],
}

impl ModelMotion {
    /// 全轴最大 scale 峰值（空/非法 → 1.0；下限 1e-3 防除零）。
    fn peak_scalar(&self) -> f32 {
        let p = self
            .peak_scale
            .iter()
            .copied()
            .filter(|x| x.is_finite())
            .fold(0.0f32, f32::max);
        if p > 1e-3 {
            p
        } else {
            1.0
        }
    }

    /// 该 model 的 motion 时长（秒）。
    fn duration(&self) -> f32 {
        self.duration
    }

    /// 第 `part` 个 part 在局部时间 `t_sec` 的 Frame 局部变换（行主序 Mat4；`p' = p * local`）。
    fn part_local_matrix(&self, part: usize, t_sec: f32) -> Option<Mat4> {
        let anim = self.animations.get(part)?;
        Some(Mat4 {
            rows: anim.sample(t_sec).local_matrix(),
        })
    }
}

struct PartGpu {
    handle: MeshHandle,
    texture_key: Option<String>,
    material: Material3d,
}

struct ModelGpu {
    parts: Vec<PartGpu>,
    /// docs/247：与 `ModelCpu.turret` 同源（`None` = 无炮塔节点 → `draw` 走旧路径）。
    turret: Option<ModelTurret>,
}

struct Instance {
    model: usize,
    world: Mat4,
    #[allow(dead_code)]
    unit_id: String,
    #[allow(dead_code)]
    display_name: String,
    /// true = 场景背景实例（小行星等；始终绘制，不受单位存活集合影响）。
    is_background: bool,
}

/// 单套相机状态（docs/182 §3：yaw +0x1A0 / pitch +0x19C / distance +0x90 / ringB target / min +0x94 / max +0x98）。
#[derive(Clone, Copy, Debug)]
struct CamRig {
    yaw: f32,
    pitch: f32,
    dist: f32,
    target: [f32; 3],
    min: f32,
    max: f32,
}

/// docs/241（仅 debug-tools）：真实 3D 相机状态快照（cam1/cam2 各自 rig + 当前 active）。
/// 玩家真实战斗预览（M 键）装载前拍下；返回 M1 等待时原样恢复并 `rebuild_camera()`（eye/target/
/// camera 都由 rig 重算）→ 不残留预览取景的 yaw/pitch/dist/target，也不覆盖用户进入前的相机输入。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Copy, Debug)]
pub(super) struct SlgCameraSnapshot {
    cam1: CamRig,
    cam2: CamRig,
    cam2_active: bool,
}

/// docs/232（仅 debug-tools）：单个真实实例的模型顶点世界 AABB 与其外接球（WE200 命中判定用）。
/// 全部来自 `ModelCpu.parts[*].vertices`（真实 `.mox` 网格经骨架摆放后的模型空间坐标）× 当前
/// 实例世界矩阵 —— 不是拍脑袋半径，也不是原版 CShot 的几何碰撞。
#[cfg(feature = "slg-real")]
#[derive(Clone, Debug)]
pub(super) struct DebugBoundingSphere {
    pub unit_id: String,
    /// 世界 AABB 最小/最大角。
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// AABB 中心（作为包围球中心）。
    pub center: [f32; 3],
    /// 球半径 = 所有世界顶点到 `center` 的最大距离（比 AABB 半对角线更紧，仍覆盖全部顶点）。
    pub radius: f32,
    /// AABB 外接球半对角线（对照；≥ radius）。
    pub aabb_half_diagonal: f32,
    pub vertex_count: usize,
    pub part_count: usize,
}

/// `--cam-script m2watch`（仅 debug-tools）观测机位的结果：3D 实例位置、机位与屏幕包围盒。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug)]
pub(super) struct M2WatchView {
    /// 调整前 3D 观察对象（MU101）的世界平移（au 帧：GA002）。
    pub watcher_before: [f32; 3],
    /// 调整后 3D 观察对象的世界平移（= MU201 世界平移 + (gap, 0, 0)）。
    pub watcher_after: [f32; 3],
    /// 3D 目标（MU201）的世界平移（au 帧：ENEMY01；不移动）。
    pub target_pos: [f32; 3],
    /// 观测机位看向的目标（两舰包围盒并集中心）。
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// 两舰世界包围盒并集的 8 个角在 640×480 逻辑屏的 NDC 范围 `[xmin, xmax, ymin, ymax]`。
    pub ndc_bounds: [f32; 4],
    /// 同上角点换算到逻辑屏（640×480）的像素包围盒 `[x0, y0, x1, y1]`。
    pub screen_bounds: [f32; 4],
    pub watcher_display: String,
    pub target_display: String,
    /// 候选 yaw 评估记录（docs/221：首选原版 cam1 的 125°；仅当 125° 不可行或比旧 yaw=0 机位更远时，
    /// 在 90/60/45° 可行候选中取所需距离最小者；日志把最终选择/NDC 与每个候选都打出来）。
    pub candidates: Vec<M2WatchCandidate>,
}

/// `m2watch` 一个候选 yaw 的评估结果（`yaw_deg` 度；`None` = 该角度不可行）。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug)]
pub(super) struct M2WatchCandidate {
    pub yaw_deg: f32,
    /// 该 yaw 下把两舰 AABB 并集 8 角放进 NDC 边距 `M2WATCH_NDC_MARGIN` 所需的最小距离
    /// （已按 cam min/max 夹紧；超出 max 或退化 = None）。
    pub dist: Option<f32>,
    /// 该候选距离下的 NDC 包围盒 `[xmin,xmax,ymin,ymax]`（不可行时为计算到的值，仅供诊断）。
    pub ndc_bounds: [f32; 4],
    /// 两舰中心投影的 NDC 间距（诊断/日志：yaw≈90° 时两舰在屏幕上上下错开而非左右并排）。
    pub center_sep_ndc: f32,
    /// 是否最终选中。
    pub chosen: bool,
}

/// `--cam-script m2approach`（仅 debug-tools；docs/227）的观测机位结果：当前双舰 AABB 并集中心、
/// 固定 yaw=125°/pitch=−16°、按 8 角点反算的视距与逻辑屏包围盒。**只是 debug 取景**，不改规则。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug)]
pub(super) struct M2ApproachView {
    /// 取景目标点（双舰世界 AABB 并集中心；追尾机位 = MU101 自身 AABB 中心）。
    pub target: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub dist: f32,
    /// 取景角点在 640×480 逻辑屏的 NDC 范围 `[xmin, xmax, ymin, ymax]`（y 向上为正）。
    pub ndc_bounds: [f32; 4],
    /// 同上换算到逻辑屏像素 `[x0, y0, x1, y1]`。
    pub screen_bounds: [f32; 4],
}

/// `--cam-script m2battle`（仅 debug-tools）观测机位：一对演示舰的 3D 布局与屏幕投影。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug)]
pub(super) struct M2BattlePairView {
    pub attacker_id: String,
    pub target_id: String,
    pub attacker_display: String,
    pub target_display: String,
    /// 调整前 3D 攻击方世界平移（au 帧 / 回退矩阵）。
    pub attacker_before: [f32; 3],
    /// 布局后的 3D 攻击方世界平移（= 目标布局点 + 屏幕左向 × gap）。
    pub attacker_after: [f32; 3],
    pub target_before: [f32; 3],
    pub target_after: [f32; 3],
    /// 640×480 逻辑屏中心（真实 view·projection；`attacker` = 光束起点，`target` = 命中点）。
    pub attacker_screen: [f32; 2],
    pub target_screen: [f32; 2],
}

/// `--cam-script m2battle` 多舰观测机位的结果（仅 debug-tools；不改规则/伤害）。
#[cfg(feature = "debug-tools")]
#[derive(Clone, Debug)]
pub(super) struct M2BattleView {
    pub pairs: Vec<M2BattlePairView>,
    /// 机位看向的目标 = 12 个演示实例世界 AABB 并集的中心。
    pub target: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// 全部演示实例各自 AABB 的 8 角（12×8=96 个）投影在 640×480 逻辑屏的 NDC 范围 `[xmin, xmax, ymin, ymax]`。
    pub ndc_bounds: [f32; 4],
    /// 同上换算到逻辑屏（640×480）的像素包围盒 `[x0, y0, x1, y1]`。
    pub screen_bounds: [f32; 4],
    /// 候选 yaw 评估记录（首选原版 cam1 首帧朝向 125°；不可行时取 90/60/45° 中所需距离最小者）。
    pub candidates: Vec<M2WatchCandidate>,
    /// 不在演示 12 实例里、但仍投影到 NDC [-1,1]² 内的其他存活单位（诊断：确认画面里没有“闲杂舰”）。
    pub other_instances_visible: Vec<String>,
    /// 宽景 CEffect 展示倍率（仅显示；见 `M2BATTLE_FX_ZOOM`）。
    pub fx_view_zoom: f32,
}

/// 太空元素种类（0x0111 的近似；**不是**原版 1:1 的 CFlare / 3D billboard 渲染）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpaceKind {
    /// `planet_01`：`ob20A.mox` 公告板，贴图 `ob20A_0.dds`（DDS），普通 alpha 混合。
    Planet,
    /// `frea_01`：CFlare 光斑，贴图 `ob60A.bmp`，加法混合（黑底透明）。
    Flare,
}

impl SpaceKind {
    /// 只有光斑是加法混合（`CFlare` 的发光图）；行星公告板是普通 alpha。
    fn additive(self) -> bool {
        matches!(self, SpaceKind::Flare)
    }
}

/// `textures` / `gpu_textures` 里两类太空贴图的 key：带前缀，绝不与模型贴图（`ob80u_0.bmp` …）撞名。
const SPACE_PLANET_KEY: &str = "space:ob20a_0.dds";
const SPACE_FLARE_KEY: &str = "space:ob60a.bmp";

/// 一个太空元素（CPU 侧）：真实世界定位点 + 真实贴图 + 来自 mox 的名义世界尺寸。
#[derive(Clone, Debug)]
struct SpaceElement {
    kind: SpaceKind,
    /// `textures` / `gpu_textures` 的 key（随 `gpu_textures` 一起在 `release_gpu` 释放）。
    texture_key: String,
    /// ao 帧世界矩阵的平移部分（真实 `ao01_1_1.x` 帧）。只取平移（两帧实测都是纯平移）。
    world_point: [f32; 3],
    /// 名义世界宽高 `(w, h)`：来自 mox `[Mesh]` 的数值 ordinal `#4/#5`
    /// （`ob20A`=5000×5000、`ob60A`=60000×30000）。**语义未证**——推断为公告板世界宽高，
    /// 没有被反汇编坐实；见 docs/179 §6 与 2026-12-20 太空元素批次。
    world_size: [f32; 2],
}

/// 世界点投影到**逻辑屏幕**后的结果（与 `Renderer` 的 3D 管线同一套 `view·projection`）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct ProjectedPoint {
    ndc_x: f32,
    /// D3D NDC 的 y：**向上**为正（屏幕 y 才向下）。
    ndc_y: f32,
    /// D3D NDC 的 z：`[0,1]`，0=近平面 1=远平面。
    ndc_z: f32,
    /// 视图空间深度 = 透视投影的 `clip.w`（>0 才在相机前方）。
    depth: f32,
    /// 逻辑屏幕坐标（左上原点、y 向下）。
    screen_x: f32,
    screen_y: f32,
}

/// 一个可见太空元素的 2D 公告板布局（逻辑坐标；用于 `SpriteDraw` 与单测）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct SpaceSpriteLayout {
    kind: SpaceKind,
    /// 左上角逻辑坐标 = 投影中心 − (w/2, h/2)。
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    additive: bool,
    /// 投影中心（逻辑坐标）。
    center: [f32; 2],
    /// 视图空间深度（clip.w）。
    depth: f32,
}

// ---------------------------------------------------------------------------
// M2 0x1002 真实 CEffect 静态特效（**非原版 1:1**；见 docs/220）
// ---------------------------------------------------------------------------
//
// 资源链（只读 `Assets`）：
//   SPAPARAM #214 `SLG_EFFECT_MUZZLE_SmallLaser000` → Effects id 130 → `oe130A.tbl`
//     → Effect0 `oe130A01.mox` → `[Mesh] #0 oe130A01_0.x`（3 张交叉 quad，21×21 世界单位）
//     + `[TextureFilename] oe130U00.bmp`（128×128 24bpp BMP，蓝白光斑）；
//   SPAPARAM #215 `SLG_EFFECT_SPATTACK_GA002_000` → Effects id 520 → `oe521A.tbl`
//     → Effect0 `oe521A01.mox` → `oe521A01_0.x`（3 张 320×320 quad，带帧矩阵）
//     + `oe521U00.bmp`（128×128 24bpp BMP，橙色爆炸）。
//
// 原版 `sub_457890`/`sub_457CA0` 给两槽各建一个 CEffect(id 130)，每帧把世界矩阵放在
// `start + (end−start)·(1−(3.0−flight)/3.0)` 的当前光束位置；满 3.0s 命中时另建 CEffect(id 520)。
//
// docs/221（本文件的第二轮增强，全部只读真实 `Assets`）：
// * 束身：`oe130A02.mox` → `oe130A02_0.x`（2 张 ±12 交叉 quad，真实贴图 `oe131U00.bmp` 64×64
//   蓝色横向光束）沿屏幕上的光束方向铺 `FX_BEAM_BODY_SEGMENTS` 段（每段局部 X 对齐光束在
//   相机屏幕平面的投影、局部 Y 为粗细），与 `oe130A01` 星芒（12 轨迹 + 头 + 枪口）叠加 → 连续亮束；
// * 命中连播：读 `oe521A.tbl` 的 `[Effect0..Effect5]`（#0 mox 名、#1 起始偏移、#2 淡入、#3 保持、
//   #4 淡出，秒），按真实表的起始/时长在命中后 1.0s 内依次放 `oe521A01..06.mox` 并按
//   `CEffect::Update` 的 alpha 公式（淡入/保持/淡出）衰减；某些 mesh 不可用则跳过并 warning。
// docs/223（第三轮增强）：同时解析并播放 8 个真实 `*_motion_0.x`（`fmt_x::parse_motion_x`）的
// rotation/scale/translation 关键帧：命中段 `t_local = age − stage.start`（秒；A01–03 的 3 个
// Animation 共用一个 `t_local`、duration 0.266s，A04–06 duration 0.600s；末帧后夹末帧不循环）；
// 光束 `oe130A01/oe130A02` 用 `progress × 3.0s` 作局部时间、末帧后保持（3s 展示寿命沿用）。
// **仍不是原版 1:1**：束身沿光束等分、展示基线缩放（按 motion 峰值归一，峰值 footprint 与旧静态
// 展示一致）、各段统一视觉尺寸、合成白热核心、宽景倍率都是展示近似；未实现粒子发射器/音效/混合。
const FX_BEAM_MOX: &str = "oe130A01.mox";
/// 束身：真实 `oe130A02.mox`（横向蓝色光束贴图 `oe131U00.bmp`）。加载失败则退到只画星芒。
const FX_BEAM_BODY_MOX: &str = "oe130A02.mox";
/// 真实命中 CEffect 表（`SPAPARAM #215 → Effects id 520 → oe521A.tbl`）。
const FX_HIT_TABLE: &str = "oe521A.tbl";
/// docs/224：真实击毁爆炸（`EFSm2Nm`: `SLG_EFFECT_HIT_MiddleExplosion000` → Effects id 50 →
/// `EffectsA.tbl` row 50 = `oe050A.tbl`；A/B/C 为三套变体，此处同既有命中表一样只取 A 套）。
const FX_KILL_TABLE: &str = "oe050A.tbl";
/// 击毁爆炸层展示半尺寸（世界单位；真实 mox 网格 70×70 / 140×140，motion 峰值 scale A01=4、
/// A02=2；展示归一化到比 oe521A 命中 burst 峰值半尺寸 154 更大，形成「先命中星芒→击毁大火球」）。
const FX_KILL_FLASH_HALF_EXTENT: f32 = 200.0;
const FX_KILL_FIRE_HALF_EXTENT: f32 = 230.0;
/// docs/226：A03 真实粒子发射器的**展示归一倍率**（明确是展示近似，非原版世界尺度）。
/// 真实 `oe050A03.mox`：图集每帧 nominal 150×150、发射球半径随机幅度 75（`[Emitter] #4`）
/// → 原生 **quad 全宽 : 偏移半径 = 150 : 75 = 2 : 1**。二者同乘本倍率后：
/// * 单粒子 quad 300×300（模型顶点仍是真实 ±75，展示矩阵 ×2）；
/// * 粒子中心偏移半径 ≤ 150；
/// * 整团包络半尺寸 = 75×2(quad 半边) + 75×2(最大偏移) = 300 = 旧单 quad 600 的半宽
///   （约 oe521A 命中 burst 峰值的 1.95×），所以仍保留「击毁大火球」的整体量感，
///   但不再是一个 600×600 的方火球。宽景 `fx_view_zoom=1.70` 时 quad 与偏移**同乘 1.70**。
const FX_KILL_PARTICLE_DISPLAY_SCALE: f32 = 2.0;
/// 击毁层亮度（加法混合乘子；alpha 仍严格来自 `oe050A.tbl` 的淡入/保持/淡出）。
const FX_KILL_MESH_TINT: f32 = 1.15;
const FX_KILL_FIREBALL_TINT: f32 = 1.35;
/// 真实 `oe050A.tbl` 全段表总寿命：A03 = 0.00+0.01+1.4+1.0 = 2.41s（A01 .133 / A02 .400）。
pub(super) const FX_KILL_LIFETIME: f32 = 2.41;
/// 表不可读/无有效段时的回退：单段 `oe521A01.mox` 0.6s 淡出（仅在表解析失败时用，并记 warning）。
const FX_HIT_FALLBACK_MOX: &str = "oe521A01.mox";
const FX_HIT_FALLBACK_LIFETIME: f32 = 0.6;
/// 一条活动光束从起点到当前头部的真实 `oe130A01` 网格实例数。
const FX_BEAM_TRAIL_COUNT: usize = 12;
/// 单个 `oe130A01` 的展示缩放：真实网格 21×21 世界单位，×6=126 世界单位。原版 motion 把
/// 它放大到 0.372×21≈7.8 世界单位；这是近似放大。
const FX_BEAM_TRAIL_SCALE: f32 = 6.0;
const FX_BEAM_HEAD_SCALE: f32 = 8.5;
/// 真实 `oe521A.tbl` 6 段的表总寿命：A06 = 0.4+0.1+0.001+0.499 = 1.0s（`FxHitStage::total` 的最大值）。
/// 表解析失败的 0.6s 回退段是唯一例外；`scene.rs` 测试用本常量断言「命中后 >= 1.0s 必然过期」。
pub(super) const FX_HIT_LIFETIME: f32 = 1.0;
/// `oe130A02` 束身：真实网格半边 12 → 全宽 24；沿光束铺 `FX_BEAM_BODY_SEGMENTS` 段（纯函数可验证）。
const FX_BEAM_BODY_SEGMENTS: usize = 10;
/// 束身粗细展示缩放：真实网格 24×24 → ×9 = 216 世界单位高（原版光效小得多，这里是近似放大）。
const FX_BEAM_BODY_THICKNESS_SCALE: f32 = 9.0;
/// 相邻束身段沿光束方向的重叠系数（段间无缝）。
const FX_BEAM_BODY_OVERLAP: f32 = 1.25;
/// 命中各段网格的统一视觉半尺寸（世界单位）：`base_scale = FX_HIT_TARGET_HALF_EXTENT / 网格最大坐标绝对值`
/// （A01..A03 的 ±200 burst 与 A04..A06 的 ±850 ring 属不同建模尺度；原版 motion 缩放未解码，
/// 这里只做展示归一化，非原版数值）。
const FX_HIT_TARGET_HALF_EXTENT: f32 = 110.0;
/// 命中段 motion 的展示峰值放大：峰值 footprint = `FX_HIT_TARGET_HALF_EXTENT × 1.4`（= 旧版
/// `base_scale × (0.75+0.65k)` 在 k=1 的峰值 154 世界单位）。有 motion 的段**不再**乘随 k 增长的
/// 启发式缩放，尺寸变化完全来自真实 scale 关键帧（峰值归一化，避免双重放大；docs/223）。
const FX_HIT_PEAK_GROWTH: f32 = 1.4;
/// 回退/未知网格尺寸时的基线缩放（旧版 `oe521A01` ×0.55）。
const FX_HIT_BASE_SCALE: f32 = 0.55;
/// 一条 0x1002 槽的真实飞行时长（规则 `Q+760×0.001` = 3000×0.001 = 3.0s）。`BeamFxState` 只带
/// 飞行进度，光束 motion 的局部时间 = `progress × FX_BEAM_FLIGHT_SECONDS`（真实 age 秒）——
/// `oe130A01` duration 0.5s：前 0.5s 按关键帧播放，之后夹末帧直到命中（docs/223）。
const FX_BEAM_FLIGHT_SECONDS: f32 = 3.0;

// ---------------------------------------------------------------------------
// docs/233：WE200 普通机关炮真实 CEffect（仅 debug m2approach 的 WE200 FIRE/HIT 触发）
// ---------------------------------------------------------------------------
//
// 资源链（全部只读真实资产；独立于 0x1002 的 oe130/oe521，不共用任何模型/计时）：
//   WE #50 枪口 `SLG_EFFECT_MUZZLE_SmallShell000`
//     → `EFSm2Nm.tbl` [EFFECT_Symbol2Number] 150 → `EffectsA.tbl` [Effects] #150 = `oe150A.tbl`
//     → Effect0 `oe150A01.mox`（`[Mesh] oe150A01_0.x` 42 角顶点/14 三角/贴图 `oe150U00.bmp` 256²
//       + 真实 `oe150A01_motion_0.x`：0.100s，scale 0→0.3 峰值 @65ms；表 start 0 / fade_in .066 /
//       hold .001 / fade_out .033 → 寿命 0.100s）。
//   WE #52 命中 `SLG_EFFECT_HIT_SmallShell000`
//     → `EFSm2Nm.tbl` 80 → `EffectsA.tbl` #80 = `oe080A.tbl`：
//       Effect0 `oe080A01.mox`（`oe080A01_0.x` ±8，6 三角，`oe070U00.bmp` 128²，motion 0.200s scale
//         peak 1.0；表 0/.0/.1/.1，总 0.200s）
//       Effect1 `oe080A02.mox`（`oe080A02_0.x` ±8，6 三角，`oe071U00.bmp` 128²，motion 0.333s scale
//         peak 2.0；表 .1/.1/.01/.1，总 0.310s）
//       Effect2 `oe080A03.mox`（**粒子 mox**：`[Particle] Num=1 type0`、`[Emitter] Num=1 type0`、
//         `[Anim_0] Num=1 Loop=0`、`[Mesh] Tex=oe900U00.bmp` 64²、quad `[0,0,.25,.25,2,2]`；表
//         0/.01/.1/1.0 → 总 1.110s）→ 当前**只做真实图集/单帧的单 billboard 展示近似**（见下）。
// 命中表总寿命 = max(.2,.31,1.11) = 1.110s；枪口 = 0.100s。
//
// **缩放/朝向**：与 0x1002 的展示归一不同，WE200 用**真实资产 scale/motion 原尺度**（枪口峰值
// 13.5 世界单位、命中火球 8/16 世界单位），朝向取 `478A80` 的 E+120 dir / E+124 up 正交基
// （局部 +Z → dir，局部 +Y → up，局部 +X = up×dir；行主序行向量 p'=p*M）。因此命中特效在
// m2approach 远距过肩机位只有几个像素——仅新增的 debug 新图 `10_we200_hit` 用特效近景机位
// （`debug_frame_m2approach_fx_closeup`，只 debug、只该图时点）；默认局/旧 8 图相机完全不变。
const FX_EFFECT_SYMBOL_TABLE: &str = "EFSm2Nm.tbl";
const FX_EFFECTS_A_TABLE: &str = "EffectsA.tbl";
const FX_EFFECT_SYMBOL_SECTION: &str = "EFFECT_Symbol2Number";
const FX_EFFECTS_A_SECTION: &str = "Effects";
/// WE #50 枪口 CEffect 符号名（真实表查得 id 150 → oe150A.tbl → oe150A01.mox）。
pub(super) const FX_WE200_MUZZLE_SYMBOL: &str = "SLG_EFFECT_MUZZLE_SmallShell000";
/// WE #52 命中 CEffect 符号名（真实表查得 id 80 → oe080A.tbl → oe080A01..03.mox）。
pub(super) const FX_WE200_HIT_SYMBOL: &str = "SLG_EFFECT_HIT_SmallShell000";
/// 真实 `oe150A.tbl` Effect0 总寿命：0 + 0.066 + 0.001 + 0.033 = 0.100s。
pub(super) const FX_WE200_MUZZLE_LIFETIME: f32 = 0.1;
/// 真实 `oe080A.tbl` 三段总寿命：max(0.200, 0.310, 1.110) = 1.110s。
pub(super) const FX_WE200_HIT_LIFETIME: f32 = 1.11;
/// 加法亮度乘子（alpha 仍严格取真实表淡入/保持/淡出）。
const FX_WE200_MUZZLE_TINT: f32 = 1.0;
const FX_WE200_HIT_TINT: f32 = 0.95;
/// 命中 Effect2（粒子 mox）单 billboard 展示近似的半尺寸（世界单位）：从 6 线性长到 22；
/// 真实图集帧是 2×2（半 1）→ 展示放大 6×..22×，**标注为展示近似**（非原版发射器）。
const FX_WE200_HIT_ATLAS_HALF_MIN: f32 = 6.0;
const FX_WE200_HIT_ATLAS_HALF_MAX: f32 = 22.0;
const FX_WE200_HIT_ATLAS_TINT: f32 = 1.0;
/// `oe080A03` 多粒子发射器切片开关（**默认关**，2026-12-29 路 I）。
///
/// 已有真值证据（docs/233 实测资产字段）：`[Emitter] interval=0.001s`、`radius_base=1`、
/// 欧拉随机 360°/360°、`local_space=0`；`[Particle] fade_in/hold/fade_out=0/0.9/0.1`
/// （单粒子寿命 1.0s）、`speed_base=100`、`spin_base=-9`；表外层总寿命 1.110s。
/// 证据不足、故默认关的部分：`speed_base` 的方向基准（沿随机欧拉方向？沿弹体 dir？）、
/// 二次向量（`translation_jitter=(0,0,-100)` + `secondary_length_random=200`）的语义、
/// `spin_base=-9` 的单位（度/秒？弧度/秒？）均未逆向证实。关时逐位保持 docs/233 的
/// 单 billboard 近似；开时走 [`oe080a03_multi_particle_plan`] 的标注假设模型，
/// 不得宣称 1:1。放开前须补原版发射器语义取证 + 真机截图对照。
const FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED: bool = false;

/// docs/237（WE202 槽3，docs/236 §7）：枪口 CEffect 符号 `SLG_EFFECT_MUZZLE_LargeBeam002`
/// → EFSm2Nm #103 → EffectsA #103 = `oe103A.tbl` → `oe103A01.mox`（真实网格+motion），表寿命 0.133s。
pub(super) const FX_WE202_MUZZLE_SYMBOL: &str = "SLG_EFFECT_MUZZLE_LargeBeam002";
/// docs/237：WE202 命中 CEffect 符号 `SLG_EFFECT_HIT_MiddleExplosion000` → EFSm2Nm #50 →
/// EffectsA #50 = `oe050A.tbl`（与击毁爆炸同表；复用 `fx_kills` + `fx_kill_fireball`），寿命 2.41s。
pub(super) const FX_WE202_HIT_SYMBOL: &str = "SLG_EFFECT_HIT_MiddleExplosion000";
/// `oe103A.tbl` Effect0 总寿命：0 + 0 + 0.003 + 0.13 = 0.133s。
pub(super) const FX_WE202_MUZZLE_LIFETIME: f32 = 0.133;
/// `oe050A.tbl` 三段总寿命：2.41s（与击毁爆炸同表）。
pub(super) const FX_WE202_HIT_LIFETIME: f32 = 2.41;
/// 枪口加法亮度乘子（真实尺度 base_scale=1.0，不做展示归一）。
const FX_WE202_MUZZLE_TINT: f32 = 1.0;

// ---------------------------------------------------------------------------
// docs/245：MU201 槽0 真实武器 **WE670「电磁轨道炮」** 的 CEffect（真值见 docs/245 §4.5）
//   枪口 `SLG_EFFECT_MUZZLE_LargeBeam000` → EFSm2Nm #101 → EffectsA #101 = `oe101A.tbl`
//        → Effect0..5 = `oe101A01..06.mox`，表总寿命 0.466s
//   命中 `SLG_EFFECT_HIT_LargeShell000`    → EFSm2Nm #70  → EffectsA #70  = `oe070A.tbl`
//        → Effect0..2 = `oe070A01..03.mox`，表总寿命 1.31s（A03 为 1688 B 非单网格 → 粒子段）
//   MU101 击毁 `SLG_EFFECT_DESTROY_MinimumExplosion008` → EFSm2Nm #338 → EffectsA #338 =
//        `oe338A.tbl` → Effect0 = `oe338A01.mox`，表 total 1.0s
//        **注意**：MU101 的击毁表与 MU201 的 `oe050A.tbl`（2.41s / 3 段）**不是同一张表**，
//        所以本层独立加载/独立绘制，绝不复用 `fx_kills` 的 oe050A 槽位。
// 与 WE200/WE202 完全独立：独立槽位、独立下标（追加在既有 fx_models 之后）、独立 draw 计数。
// ---------------------------------------------------------------------------
pub(super) const FX_WE670_MUZZLE_SYMBOL: &str = "SLG_EFFECT_MUZZLE_LargeBeam000";
pub(super) const FX_WE670_HIT_SYMBOL: &str = "SLG_EFFECT_HIT_LargeShell000";
pub(super) const FX_MU101_DESTROY_SYMBOL: &str = "SLG_EFFECT_DESTROY_MinimumExplosion008";
/// `oe101A.tbl` 六段总寿命（docs/245 §4.5 实测表：0.466s）。
pub(super) const FX_WE670_MUZZLE_LIFETIME: f32 = 0.466;
/// `oe070A.tbl` 三段总寿命（docs/245 §4.5 实测表：1.31s）。
pub(super) const FX_WE670_HIT_LIFETIME: f32 = 1.31;
/// `oe338A.tbl` 单段总寿命（docs/245 §4.4 实测表：1.0s）。
pub(super) const FX_MU101_DESTROY_LIFETIME: f32 = 1.0;
/// 加法亮度乘子（alpha 仍严格取真实表淡入/保持/淡出；真实资产尺度 1.0，不做展示归一）。
const FX_WE670_MUZZLE_TINT: f32 = 1.0;
const FX_WE670_HIT_TINT: f32 = 0.95;
const FX_MU101_DESTROY_TINT: f32 = 1.0;
/// 命中表里的粒子段（`oe070A03.mox`，1688 B 非单网格）单 billboard 展示近似的半尺寸（世界单位）。
const FX_WE670_HIT_ATLAS_HALF_MIN: f32 = 8.0;
const FX_WE670_HIT_ATLAS_HALF_MAX: f32 = 26.0;
const FX_WE670_HIT_ATLAS_TINT: f32 = 1.0;

/// docs/238：WE202 槽3 真实弹体（weapon 表 `#4 = oe403A.mox`；docs/236 §7.3）。
/// `oe403A.mox [Mesh] Num=4` → `oe403A_0..3.x`。按既有结论 docs/181 §2.1（`[Mesh] #0..#N` 是同一
/// 模型的 LOD 档，**不是**应叠加的部件）：本次只画 **LOD0 = `oe403A_0.x`**（最高细节；`_1/_2` 为
/// LOD1/2 不叠加；`_3.x` 是 16B 空 xof 头 = 空 LOD3）。LOD0 含 2 part / 672 展开顶点 / 224 三角，
/// 贴图 `oe403U00.bmp` 128×128；几何 x/y∈[−3,3]、z∈[−5.8185, 25.050]（真实世界单位）。
/// `[Mesh] #Frame = oe403A_frame.x`（SCENE_ROOT → oe403_Root_01 → { oe403 @ z=+9.9,
/// oe403_nozzle_01 @ z=−7.1925 }；局部 +Z = 弹头方向，喷口在 −Z 后方）。
/// **真实 3D 网格、普通不透明受光管线、真实尺度 1.0**——不是 billboard、不是合成几何。
pub(super) const WE202_MISSILE_MOX: &str = "oe403A.mox";
/// 真实资产尺度（模型单位 = 世界单位；LOD0 几何 z∈[−5.8185, 25.050]、x/y∈[−3, 3]）。不改世界尺度。
pub(super) const WE202_MISSILE_SCALE: f32 = 1.0;
/// LOD0 模型 AABB 沿局部 +Z 的中点（(25.050 + −5.8185)/2 = 9.6157；相机看点用，display-only）。
pub(super) const WE202_MISSILE_CENTER_AHEAD: f32 = 9.6157;

/// `m2watch` 观测机位候选 yaw（度）：优先原版 cam1 首帧的 125°（受光面），其次 90°/60°/45°；
/// 选「两舰 AABB 并集完整入屏且所需距离最小」者（并列保留靠前）。docs/221。
#[cfg(feature = "debug-tools")]
const M2WATCH_YAW_CANDIDATES_DEG: [f32; 4] = [125.0, 90.0, 60.0, 45.0];
/// 与 mp01_1_1 cam1 首帧一致的俯仰角（原版 cam1：yaw=125°, pitch=-16°, docs/182/183）。
#[cfg(feature = "debug-tools")]
const M2WATCH_PITCH_DEG: f32 = -16.0;
/// 两舰 AABB 并集 8 角必须落在此 NDC 边距内（view depth 为负的角也算不完整入屏）。
#[cfg(feature = "debug-tools")]
const M2WATCH_NDC_MARGIN: f32 = 0.86;

/// `m2battle` 多舰观测机位（仅 debug-tools；docs/222）：2 列 × 3 行摆放 6 对演示舰。
/// 列/行间距是世界单位，在 yaw=125°/pitch=-16° 的相机屏幕平面（right/up 基向量）上度量，
/// 使各对同深度、屏幕尺寸一致，且互不重叠。
#[cfg(feature = "debug-tools")]
const M2BATTLE_COL_PITCH: f32 = 2500.0;
#[cfg(feature = "debug-tools")]
const M2BATTLE_ROW_PITCH: f32 = 1350.0;
/// 多舰演示画面必须完整落在的 NDC 半宽/半高：x∈[-0.84,0.84]→640×480 屏 x[51.2,588.8]，
/// y∈[-0.74,0.74]→屏 y[62.4,417.6]。该矩形避开左上 M1 护栏文字（y<56）、右上时间、
/// 左列快捷槽（x<34）与底部真实控制台（y>434），HUD 不被 3D 遮挡。
#[cfg(feature = "debug-tools")]
const M2BATTLE_MARGIN_X: f32 = 0.84;
#[cfg(feature = "debug-tools")]
const M2BATTLE_MARGIN_Y: f32 = 0.74;
/// `m2battle` 宽景演示的 **CEffect 展示倍率**（仅显示、仅 debug-tools）：6 对同屏时相机比
/// m2watch 单舰视角远 ~3.1×，若不补偿则真实 oe521A 命中连播只剩十几像素。这里把每艘舰自己的
/// CEffect 网格围绕其真实锚点放大 `M2BATTLE_FX_ZOOM` 倍（束身只加粗、不拉长，长度仍是真实的
/// start→head 进度），让爆炸/星芒在 640×480 宽景里仍清晰可读。**不改变**真实计时、真实锚点
/// （f32 位置）、真实公式/伤害；默认局与 m2watch 是 1.0（不经过任何缩放分支，位级不变）。
#[cfg(feature = "debug-tools")]
const M2BATTLE_FX_ZOOM: f32 = 1.7;

/// `oe521A.tbl` 一个 `[EffectN]` 段 = 一个命中子效果（字段语义由 Iks3DGrp.dll `CEffect::AddSfx`
/// 按键 #1..#4 读取 + `CEffect::Update` 的 `elapsed - start`、淡入/保持/淡出 alpha 公式核对；docs/221）。
#[derive(Clone, Debug, PartialEq)]
struct FxHitStage {
    /// 真实表 #0 的 mox 名（如 `oe521A01.mox`）。
    mox: String,
    /// #1：命中后起始偏移（秒）。
    start: f32,
    /// #2：淡入时长（秒）；`t/fade_in`。
    fade_in: f32,
    /// #3：淡入后保持时长（秒）。
    hold: f32,
    /// #4：保持后淡出时长（秒）；`1-(t-fade_in-hold)/fade_out`。
    fade_out: f32,
}

impl FxHitStage {
    /// 该段真实表的可见总长 = 起始偏移 + 淡入 + 保持 + 淡出。
    fn total(&self) -> f32 {
        self.start + self.fade_in + self.hold + self.fade_out
    }

    /// 命中后 `age` 秒的亮度乘子（0 = 不画），与 `CEffect::Update` 的 alpha 三次分支一一对应：
    /// `t=age-start<0` 未开始；`t<fade_in` → `t/fade_in`；`t<fade_in+hold` → 1；
    /// `t<fade_in+hold+fade_out` → `1-(t-fade_in-hold)/fade_out`；否则 0。
    fn alpha_at(&self, age: f32) -> f32 {
        if !age.is_finite() || !self.total().is_finite() {
            return 0.0;
        }
        let t = age - self.start;
        if t < 0.0 {
            return 0.0;
        }
        if t >= self.fade_in + self.hold + self.fade_out {
            return 0.0;
        }
        let a = if self.fade_in > 0.0 && t < self.fade_in {
            t / self.fade_in
        } else {
            1.0
        };
        let fade_start = self.fade_in + self.hold;
        if t <= fade_start || self.fade_out <= 0.0 {
            return a.clamp(0.0, 1.0);
        }
        let f = 1.0 - (t - fade_start) / self.fade_out;
        (a * f.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }
}

/// 命中 CEffect 表里的一段 → 可绘制槽位（真实表时序 + 加载后的 `fx_models` 下标）。
#[derive(Clone, Debug, PartialEq)]
struct FxHitSlot {
    stage: FxHitStage,
    /// `fx_models` 下标；`None` = 该 mox 加载失败（已记 warning，`hit_plan` 跳过该段）。
    model: Option<usize>,
    /// 展示基线缩放：
    /// * 有 motion：`FX_HIT_TARGET_HALF_EXTENT × FX_HIT_PEAK_GROWTH / (局部网格最大坐标 × motion scale 峰值)`
    ///   ——峰值姿势 footprint 与旧静态展示一致，形状/尺寸变化由真实关键帧驱动；
    /// * 无 motion 回退：`FX_HIT_TARGET_HALF_EXTENT / 静态网格最大坐标绝对值`（旧公式，随 age 乘
    ///   0.75→1.40）。
    base_scale: f32,
    /// 该段模型是否带真实 motion 关键帧（true → 不乘旧版 0.75→1.40 启发式，改用 motion time）。
    motion: bool,
}

/// 命中连播的总寿命 = 各段 `total()` 的最大值（真实 `oe521A.tbl` = 1.0s）。
fn hit_sequence_lifetime(slots: &[FxHitSlot]) -> f32 {
    slots
        .iter()
        .map(|s| s.stage.total())
        .filter(|t| t.is_finite() && *t > 0.0)
        .fold(0.0f32, f32::max)
}

/// 单个网格（已展开顶点）的最大坐标绝对值 → 视觉归一化用。
fn model_max_extent(model: &ModelCpu) -> Option<f32> {
    let mut m = 0.0f32;
    let mut any = false;
    for part in &model.parts {
        for v in &part.vertices {
            for x in v.position {
                if x.is_finite() {
                    any = true;
                    m = m.max(x.abs());
                }
            }
        }
    }
    (any && m > 1e-6).then_some(m)
}

/// 解析 `oe521A.tbl`：`[Effect0..]` ordinal `#0`=mox 名、`#1`=起始偏移、`#2`=淡入、`#3`=保持、`#4`=淡出（秒）。
/// 返回 `(按表顺序的有效段, 非致命 warning)`；一段都解析不出才算失败（调用方回退单段 0.6s）。
fn parse_fx_stages(
    tbl_bytes: &[u8],
    table_name: &str,
) -> Result<(Vec<FxHitStage>, Vec<String>), String> {
    let tbl = fmt_tbl::Iidx::parse(tbl_bytes).map_err(|e| format!("解析 {table_name} 失败：{e}"))?;
    let mut stages = Vec::new();
    let mut notes = Vec::new();
    for n in 0..64u32 {
        let section = format!("Effect{n}");
        let Some(name) = tbl.get_by_id_str(&section, 0) else {
            continue;
        };
        let name = name.trim().to_owned();
        let num = |idx: u32| -> Option<f32> {
            tbl.get_by_id_str(&section, idx)
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|x| x.is_finite() && *x >= 0.0)
        };
        match (name.is_empty(), num(1), num(2), num(3), num(4)) {
            (false, Some(start), Some(fade_in), Some(hold), Some(fade_out)) => {
                stages.push(FxHitStage { mox: name, start, fade_in, hold, fade_out });
            }
            (true, ..) => {}
            (false, ..) => notes.push(format!(
                "[M2 特效] {table_name} [{section}]（{name}）键 #1..#4 缺失/非法，跳过该段"
            )),
        }
    }
    if stages.is_empty() {
        return Err(format!("{table_name} 没有可解析的 [EffectN] 段"));
    }
    Ok((stages, notes))
}

/// 一条由真实 0x1002 规则状态采集的特效输入（`SlgScene::beam_fx_states`；默认 M1 局为空）。
///
/// 位置不从规则层 `M1Unit.pos` 取：`SlgReal3d` 用 `attacker_id`/`target_id` 查 3D 实例的
/// 世界平移（与真实 au 帧 / m2watch 调试移动一致）。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BeamFxState {
    /// 攻击方 `mu_id`（3D 实例 id，如 `MU101`）。
    pub attacker_id: String,
    /// 开火当帧记录的目标 `mu_id`（如 `MU201`）。
    pub target_id: String,
    /// 槽 0 飞行进度 `0..=1`（`Some` = 仍在飞行；`None` = 未发射/已命中）。
    pub slot0_progress: Option<f32>,
    /// 槽 1 飞行进度 `0..=1`。
    pub slot1_progress: Option<f32>,
    /// 槽 0 命中后经过的秒数（`Some`；`>= FX_HIT_LIFETIME` 不再画）。
    pub slot0_hit_age: Option<f32>,
    /// 槽 1 命中后经过的秒数。
    pub slot1_hit_age: Option<f32>,
}

/// docs/224：一条真实 0x1002 命中击毁触发的二次爆炸输入（`SlgScene::kill_fx_states`）。
/// 默认 M1 局 / debug 收尾夹具 / 战斗判定后均为空。`age` = 击毁后秒数。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct KillFxState {
    /// 被真实 0x1002 命中击毁的目标 `mu_id`（3D 实例仍保留其世界平移，用于锚定）。
    pub target_id: String,
    /// 击毁后经过的秒数（`battle_elapsed − kill_fx_at`）。
    pub age: f32,
    /// 击毁序号（`SlgScene::kill_fx_states` 按单位表稳定顺序从 0 计数；参与粒子随机种子哈希）。
    pub kill_seq: u32,
    /// 击杀时刻（真实 `kill_fx_at` = `battle_elapsed` 秒；参与粒子随机种子哈希，
    /// 与 `age` 不同——它不随帧变化，所以同一击毁每帧算出的种子恒定）。
    pub killed_at: f32,
    /// docs/235：m2gunfight 的 WE200 击毁用**阵亡当 tick 的真实 MU201 世界矩阵**（行主序 16 float，
    /// 行向量约定：前三行 3×3 = 朝向，`rows[3][0..3]` = 世界平移）。`Some` 时锚点直接取
    /// `rows[12..15]`，A01/A02 网格（真实三交叉 quad）继承该 3×3 朝向；A03 发射器是真实世界空间
    /// （`[Emitter] #13 local_space=0`）+ 相机向 billboard，偏移不乘目标朝向（与 docs/226 一致）。
    /// `None` = 既有 0x1002 路径：仍按 `target_id` 的 3D 实例平移锚定、朝向恒等（逐位不变）。
    pub anchor_world: Option<[f32; 16]>,
}

/// docs/233：WE200 一条真实枪口/命中 CEffect 的**可视输入**（纯数据；由 `SlgScene` 的
/// `M2ApproachWeapon.fx` 在真实 FIRE/HIT 时写入，默认 M1 局/0x1002 bridge 永不产生）。
/// * `Muzzle`：`at` = 真实 `E+116 muzzlePos`，`dir` = `E+120 fireDir`，`up` = `E+124`，`barrel`
///   决定它是 `muzzle01_1`（0）还是 `muzzle01_2`（1）；`seq` = 第几次 FIRE（0 起）。
/// * `Hit`：`at` = 弹体线段-球命中点（`We200Hit.hit_pos`），`dir` = 弹体方向（`hit.dir`），
///   `up` = 由 dir 构造的正交 up（命中网格是 3 张交叉 quad，对绕 dir 的滚转不敏感）；
///   `seq` = 第几次 HIT（0 起）。
/// `age` = `battle_elapsed − born_at`（秒）；`>=` 真实表寿命即不再画（`plan_we200_draws` 内也判）。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct We200FxState {
    pub kind: We200FxKind,
    pub at: [f32; 3],
    pub dir: [f32; 3],
    pub up: [f32; 3],
    pub age: f32,
    pub seq: u32,
    pub barrel: u8,
    pub shot_id: u64,
    pub born_frame: u64,
}

/// docs/233：WE200 CEffect 种类（枪口 / 命中）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum We200FxKind {
    Muzzle,
    Hit,
}

/// docs/237：WE202 槽3 一条 CEffect 可视输入（独立于 WE200 的 `We200FxState`；由
/// `SlgScene` 的 WE202 运行态在真实 LAUNCH / HIT 时写入）。
/// * `Muzzle`：`at` = 真实 `muzzle04_1` 世界位置（E+116），`dir` = 发射方向（E+120 = dirSpread），
///   `up` = muzzle 世界 up（E+124）。
/// * `Hit`：`at` = 导弹线段-包围球真实命中点 `hit_pos`，`dir` = 弹体方向；复用 `oe050A.tbl`
///   （A01/A02 真实网格+motion + A03 粒子图集近似），在命中点独立起一个 2.41s 实例。
/// `age` = `battle_elapsed − born_at`；`born_at` 用于确定性的粒子种子（同一次命中每帧恒定）。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct We202FxState {
    pub kind: We202FxKind,
    pub at: [f32; 3],
    pub dir: [f32; 3],
    pub up: [f32; 3],
    pub age: f32,
    pub seq: u32,
    pub barrel: u8,
    pub shot_id: u64,
    pub born_frame: u64,
    pub born_at: f32,
}

/// docs/237：WE202 CEffect 种类（枪口 `oe103A01` / 命中 `oe050A`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum We202FxKind {
    Muzzle,
    Hit,
}

/// docs/238：WE202 槽3 **真实弹体**一帧的可视输入（仅 debug `m2heavy`；由 `SlgScene` 直接读
/// 活动 `We202Missile` 状态生成，纯只读，不改位置/朝向/物理/规则）。
/// * `pos` = `We202Missile.pos`（本 tick 真实弹体世界位置；命中 tick 已是命中点且 `active=false`）；
/// * `dir` = `We202Missile.dir`（本 tick 制导后的单位速度方向 = 弹体 +Z）；
/// * `speed` / `age` / `born_frame` 仅诊断日志/测试一致性用，不参与定位。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct We202MissileState {
    pub shot_id: u64,
    pub pos: [f32; 3],
    pub dir: [f32; 3],
    pub speed: f32,
    pub age: f32,
    pub born_frame: u64,
}

/// docs/245：WE670（MU201 槽0）一条 CEffect 的**可视输入**（纯数据；由 `SlgScene` 的
/// `EfReturnFire.fx` 在真实 FIRE / HIT / MU101 击毁时写入；默认局/旧路线恒空 → 不绘制、不加载）。
/// * `Muzzle`：`at` = 真实 `muzzle01_1..3` 世界位置（`E+116`），`dir` = `E+120`，`up` = `E+124`；
/// * `Hit`：`at` = 弹体线段-MU101 包围球真实命中点，`dir` = 弹体方向，`up` = 由 dir 正交化；
/// * `Destroy`：`at` = MU101 阵亡当 tick 的真实世界平移，`dir`/`up` = 该世界矩阵的 3×3 行。
/// `age` = `battle_elapsed − born_at`（秒）；`>=` 对应真实表寿命即不再画。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct We670FxState {
    pub kind: We670FxKind,
    pub at: [f32; 3],
    pub dir: [f32; 3],
    pub up: [f32; 3],
    pub age: f32,
    pub seq: u32,
    pub barrel: u8,
    pub shot_id: u64,
    pub born_frame: u64,
    pub born_at: f32,
}

/// docs/245：WE670 CEffect 种类（枪口 `oe101A` / 命中 `oe070A` / MU101 击毁 `oe338A`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum We670FxKind {
    Muzzle,
    Hit,
    Destroy,
}

/// docs/226：真实 `oe050A03.mox` 粒子系统 → **固定种子、静止多粒子、逐粒子独立年龄**的展示近似。
///
/// A03 不是静态 `.x` 网格：`[Motion] Num=0`，而是 `[Particle]/[Emitter]/[Anim_0]/[Mesh] Tex`
/// 粒子图集（16 帧 4×4 UV、每帧名义 150×150、0.064s/帧、贴图 `oe050U00.bmp` 256×256）。
/// 真实规格（docs/226 只读调研）：`[Emitter] Num=1` type0 → 每 0.125s 发 1 个粒子（半径
/// `rand·75` 球内、两随机欧拉角 360°/360°）；`[Particle] Num=1` type0 → 粒子寿命
/// `fade_in 0.0 + hold 0.45 + fade_out 0.55 = 1.0s`，初缩放抖动/缩放速度/速度/角度全 0
/// → 粒子**出生后静止**在各自随机点，独立按年龄播图集；帧 15（cell 3,3）整格纯黑（加法混合
/// 贡献 0）→ 跳过不画。这里逐帧建成 16 个真实 UV/宽高/贴图的单 quad 模型；多粒子的随机点
/// 用**每次击毁固定种子**的 SplitMix64 生成并锁定（同一次击毁每帧/每次重跑/每粒子恒定），
/// 这是对原版发射器的确定性展示近似（非逐位复刻原版 RNG/渲染），不是 1:1。
#[derive(Clone, Debug)]
struct FxKillFireball {
    /// 真实表 A03 段的 alpha 时序（start/fade_in/hold/fade_out，用于 `CEffect::Update` 同型淡入淡出）。
    stage: FxHitStage,
    /// `fx_models` 下标（每帧一个独立单 quad 模型，真实 UV 不同）。
    frame_models: Vec<usize>,
    /// 每帧时长（秒；真实均为 0.064）。
    frame_durations: Vec<f32>,
    /// 真实 `[Anim_0] Loop`（真实为 false：非循环）。
    looped: bool,
    /// 真实 `[Emitter]` type0 字段（interval / radius_random / euler_random_deg …）。
    emitter: fmt_x::MoxParticleEmitterSpec,
    /// 真实 `[Particle]` type0 字段（fade_in / hold / fade_out / 全 0 动力学 …）。
    particle: fmt_x::MoxParticleSpec,
    /// 每帧 UV 格在真实贴图上是否整格纯黑（真实帧 15 = true）。纯黑在加法混合下贡献 0，
    /// 直接跳过该帧（避免黑块/无谓 draw）。
    frame_black: Vec<bool>,
    /// 展示归一倍率（[`FX_KILL_PARTICLE_DISPLAY_SCALE`]；真实资产 150:75 保持 2:1）。
    display_scale: f32,
}

impl FxKillFireball {
    /// 图集全部帧时长（秒；真实 16×0.064 = 1.024s）。
    fn atlas_duration(&self) -> f32 {
        self.frame_durations
            .iter()
            .copied()
            .filter(|d| d.is_finite() && *d > 0.0)
            .sum()
    }

    /// **单个粒子的年龄**（秒，出生时刻 = 0）→ 应显示的图集帧下标；非法/空/超出非循环图集 → None。
    /// 真实 `[Anim_0]` 16 帧 × 0.064s = 1.024s：`floor(age/0.064)` 夹 0..15；粒子寿命 1.0s 内
    /// 最大到帧 15（age ≥ 0.96s，纯黑 → 由 `frame_black` 跳过）。
    fn frame_at_age(&self, age: f32) -> Option<usize> {
        if !age.is_finite() || age < 0.0 || self.frame_models.is_empty() {
            return None;
        }
        if self.frame_durations.len() != self.frame_models.len() {
            return None;
        }
        let total = self.atlas_duration();
        if !(total.is_finite() && total > 0.0) {
            return None;
        }
        let mut t = age;
        if self.looped {
            t %= total;
        } else if t >= total {
            // 真实 Loop=0：图集播完不再有帧（粒子寿命 1.0s < 1.024s，正常不会走到这里）。
            return None;
        }
        let mut acc = 0.0f32;
        for (i, d) in self.frame_durations.iter().enumerate() {
            if !d.is_finite() || *d <= 0.0 {
                return None;
            }
            acc += *d;
            if t < acc {
                return Some(i);
            }
        }
        None
    }

    /// 该帧是否整格纯黑（真实帧 15 = true，加法混合下贡献 0 → 跳过不画）。
    fn frame_is_black(&self, frame: usize) -> bool {
        self.frame_black.get(frame).copied().unwrap_or(false)
    }

    /// 单粒子寿命（秒）= 内层 `fade_in + hold + fade_out`（真实 0.0+0.45+0.55 = 1.0s）。
    fn particle_lifetime(&self) -> f32 {
        let p = &self.particle;
        let life = p.fade_in.max(0.0) + p.hold.max(0.0) + p.fade_out.max(0.0);
        if life.is_finite() && life > 0.0 {
            life
        } else {
            0.0
        }
    }

    /// 本击毁的累计发射数：birth_k = `stage.start + (k+1)·interval` < `stage.total()` 的最大 k+1。
    /// 真实 A03：start=0.0、interval=0.125、total=2.41 → birth 0.125..2.375 → **19 个粒子**
    /// （k=0..18）。上限 256 仅防坏资产死循环（真实 19）。
    fn emission_count(&self) -> usize {
        let interval = self.emitter.interval;
        let total = self.stage.total();
        if !(interval.is_finite() && interval > 0.0 && total.is_finite() && total > 0.0) {
            return 0;
        }
        let mut n = 0usize;
        while n < 256 {
            let birth = self.stage.start + (n as f32 + 1.0) * interval;
            if !(birth < total) {
                break;
            }
            n += 1;
        }
        n
    }

    /// 第 `k` 个粒子的出生时刻（秒，相对击毁瞬间）：`stage.start + (k+1)·interval`
    /// （真实 A03：0.125, 0.25, …, 2.375）。
    fn particle_birth(&self, k: usize) -> f32 {
        self.stage.start + (k as f32 + 1.0) * self.emitter.interval
    }
}

/// `oe080A03.mox` 的真实 `[Emitter]`/`[Particle]` type0 全字段（默认关多粒子切片用）。
/// 仅 `oe080A03` 填充；同型近似的 `oe070A03`/`oe338A01` 恒 `None`（本路不扩散）。
#[derive(Clone, Debug)]
struct HitParticleEmitter {
    emitter: fmt_x::MoxParticleEmitterSpec,
    particle: fmt_x::MoxParticleSpec,
}

/// docs/233：`oe080A03.mox`（命中表 Effect2）的真实粒子 mox → **单 billboard 展示近似**。
///
/// 真实资产不是 `.x` 网格：`[Particle] Num=1 type0`、`[Emitter] Num=1 type0`、
/// `[Anim_0] Num=1 Loop=0`、`[Mesh] Tex=oe900U00.bmp`（64×64）、`[Mesh] #0..#5 = 0,0,0.25,0.25,2,2`
/// （图集唯一帧 UV 左上 1/4 格、名义 2×2 世界单位）。真实 `[Particle]` 字段：fade_in 0.0 /
/// hold 0.9 / fade_out 0.1（寿命 1.0s），speed_base 100 / spin_base −9 / scale_* 0；`[Emitter]`
/// 每 0.001s 发 1 个、半径基准 1、二次向量（0,0,−100）+ 随机长度 ≤200、欧拉随机 360°/360°。
///
/// **当前只实现真实图集帧/贴图的单 billboard 近似**：把唯一帧 `[0,0,.25,.25]` 建成一个 quad
/// （真实 `oe900U00.bmp`），在命中点按相机朝向画 1 个；尺寸从 `FX_WE200_HIT_ATLAS_HALF_MIN`
/// 线性长到 `FX_WE200_HIT_ATLAS_HALF_MAX`（展示放大，明确非原版世界尺度）；alpha = 真实表外层
/// (`oe080A.tbl` Effect2 的 start/fade_in/hold/fade_out) × 真实 `[Particle]` 内层时序；**没有**
/// 实现原版发射器（每 1ms 发射、二次向量/速度/随机方向、逐粒子独立年龄与自旋）。
/// 因此本层是**近似**，命中主体可见层是真实网格+motion 的 `oe080A01` / `oe080A02`。
/// 2026-12-29 路 I 另加**默认关**多粒子切片（[`FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED`]）：
/// 真实字段已解析入 `multi_particle`，但速度方向/二次向量/自旋语义未证，关时行为不变。
#[derive(Clone, Debug)]
struct We200HitAtlas {
    /// 真实 `oe080A.tbl` Effect2 的时序（start/fade_in/hold/fade_out；总 1.110s）。
    stage: FxHitStage,
    /// `fx_models` 下标：单 quad（UV 取真实 `[Mesh] #0..#5`，贴图 `oe900U00.bmp`）。
    /// 帧序列形态（MU101 击毁 `oe338A01`）下 = `frame_models[0]`。
    model: usize,
    /// 帧序列的全部 quad 下标（`[Anim_0]` 顺序）；单帧近似 = `vec![model]`。
    frame_models: Vec<usize>,
    /// 每帧时长（秒，真实 `[Anim_0] #100+f`）；单帧近似为空（恒帧 0）。
    frame_durations: Vec<f32>,
    /// 真实 `[Anim_0] Loop`；单帧近似 = false。
    looped: bool,
    /// 真实 `[Particle]` 内层时序：fade_in / hold / fade_out（0 / 0.9 / 0.1）。
    particle_fade_in: f32,
    particle_hold: f32,
    particle_fade_out: f32,
    /// 真实 `[Emitter]`/`[Particle]` 原始字段摘要（日志/诊断用；不参与绘制）。
    spec_note: String,
    /// 默认关多粒子发射器切片的真实字段（仅 `oe080A03` 且严格解析成功时 `Some`；
    /// 开关 [`FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED`] 关时不参与绘制）。
    multi_particle: Option<HitParticleEmitter>,
}

impl We200HitAtlas {
    /// 当前年龄应画的 quad 下标：帧时钟从段 `stage.start` 起算，按真实
    /// `[Anim_0]` 每帧时长累计取帧；`looped` 时取模，非循环播完**夹末帧**
    /// （消失由外层表 alpha/总寿命决定，不让图集先于表寿命消失——与旧单帧
    /// 静止形态的可见时长一致）。单帧近似/非法年龄恒返回 `model`。
    fn model_at_age(&self, age: f32) -> usize {
        if self.frame_models.len() <= 1
            || self.frame_durations.len() != self.frame_models.len()
            || !age.is_finite()
        {
            return self.model;
        }
        let total: f32 = self.frame_durations.iter().copied().sum();
        if !(total.is_finite() && total > 0.0) {
            return self.model;
        }
        let mut t = (age - self.stage.start).max(0.0);
        if self.looped {
            t %= total;
        } else if t >= total {
            return *self.frame_models.last().unwrap_or(&self.model);
        }
        let mut acc = 0.0f32;
        for (i, d) in self.frame_durations.iter().enumerate() {
            if !d.is_finite() || *d <= 0.0 {
                return self.model;
            }
            acc += *d;
            if t < acc {
                return self.frame_models[i];
            }
        }
        *self.frame_models.last().unwrap_or(&self.model)
    }

    /// 真实 `[Particle]` 内层 alpha（0..1）：fade_in / hold / fade_out 三分支。
    fn inner_alpha(&self, age: f32) -> f32 {
        if !age.is_finite() || age < 0.0 {
            return 0.0;
        }
        let life = (self.particle_fade_in + self.particle_hold + self.particle_fade_out).max(0.0);
        if !(life > 0.0) {
            return 1.0;
        }
        if age < self.particle_fade_in {
            return (age / self.particle_fade_in).clamp(0.0, 1.0);
        }
        if age <= self.particle_fade_in + self.particle_hold {
            return 1.0;
        }
        if age >= life {
            return 0.0;
        }
        (1.0 - (age - self.particle_fade_in - self.particle_hold) / self.particle_fade_out.max(1e-6))
            .clamp(0.0, 1.0)
    }
}

/// CPU 侧一条待提交的 effect mesh draw（纯函数输出；单测直接断言）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct FxDrawCpu {
    /// `fx_models` 下标（0=光束 `oe130A01`，1=命中 `oe521A01`，按加载顺序）。
    model: usize,
    /// 世界矩阵：统一缩放 + 平移到世界点（mesh 自带朝向；`oe130A01` 是 3 张交叉 quad）。
    /// 若 `motion_t` 为 Some 且模型带 motion：最终矩阵 = 该 part 的 Frame 局部关键帧矩阵 × 此世界矩阵。
    world: Mat4,
    /// 加法亮度乘子（写进 `material.diffuse` RGB；0=不画）。
    tint: f32,
    /// Some(t) = motion 局部时间（秒）；None = 无 motion / 静态回退（世界矩阵原样提交）。
    motion_t: Option<f32>,
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// 进度→光束头位置（`sub_457CA0` 的 `1−(3.0−flight)/3.0` 线性插值；`p` 夹到 `[0,1]`）。
fn beam_head_pos(start: [f32; 3], end: [f32; 3], progress: f32) -> [f32; 3] {
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    lerp3(start, end, p)
}

/// 统一缩放 `scale` + 平移 `pos` 的行主序世界矩阵（D3D 行向量约定）。
fn fx_model_at(pos: [f32; 3], scale: f32) -> Mat4 {
    Mat4 {
        rows: [
            [scale, 0.0, 0.0, 0.0],
            [0.0, scale, 0.0, 0.0],
            [0.0, 0.0, scale, 0.0],
            [pos[0], pos[1], pos[2], 1.0],
        ],
    }
}

/// docs/233：按真实 `478A80` 的正交基（`fireDir`=E+120、`up`=E+124）定向的 CEffect 世界矩阵：
/// 局部 +Z → `dir`（枪口火焰向前喷出 / 弹体飞行方向），局部 +Y → `up` 在垂直 dir 平面的分量，
/// 局部 +X = Y×Z（右手基），再统一乘 `scale` 平移到 `pos`（行向量 `p' = p * M`）。
/// 非法/退化输入回退到 `fx_model_at`（仅平移+缩放，不崩）。
fn fx_model_oriented_at(pos: [f32; 3], dir: [f32; 3], up: [f32; 3], scale: f32) -> Mat4 {
    if !pos.iter().all(|x| x.is_finite()) || !scale.is_finite() || scale <= 0.0 {
        return fx_model_at(pos, scale);
    }
    let z = norm3(dir);
    if len3(dir) < 1e-6 {
        return fx_model_at(pos, scale);
    }
    let mut y = [up[0] - z[0] * dot3(up, z), up[1] - z[1] * dot3(up, z), up[2] - z[2] * dot3(up, z)];
    if len3(y) < 1e-4 {
        // up 与 dir 平行：任取一个垂直向量（命中路径的 up 已由 scene 保证不平行）。
        let alt = if z[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        y = [alt[0] - z[0] * dot3(alt, z), alt[1] - z[1] * dot3(alt, z), alt[2] - z[2] * dot3(alt, z)];
        if len3(y) < 1e-4 {
            return fx_model_at(pos, scale);
        }
    }
    let y = norm3(y);
    let x = cross3(y, z);
    Mat4 {
        rows: [
            [x[0] * scale, x[1] * scale, x[2] * scale, 0.0],
            [y[0] * scale, y[1] * scale, y[2] * scale, 0.0],
            [z[0] * scale, z[1] * scale, z[2] * scale, 0.0],
            [pos[0], pos[1], pos[2], 1.0],
        ],
    }
}

/// docs/238：WE202 真实弹体的世界矩阵（纯函数，单测直接用）：
/// 真实位置 `pos`（= `We202Missile.pos`）+ 真实速度方向 `dir`（局部 +Z → dir；局部 +Y 用
/// 世界 Y 在垂直 dir 平面上的投影，退化方向由 `fx_model_oriented_at` 回退到 [1,0,0] /
/// [0,0,1]，不产生 NaN），统一缩放 = 真实尺度 `WE202_MISSILE_SCALE = 1.0`。
/// 几何原点/轴向来自 `oe403A_*` 真资产（尾部附近为原点，弹体沿 +Z 伸出约 25.4、尾端 −5.82）。
fn we202_missile_world(pos: [f32; 3], dir: [f32; 3]) -> Mat4 {
    fx_model_oriented_at(pos, dir, [0.0, 1.0, 0.0], WE202_MISSILE_SCALE)
}

/// docs/238：把本 tick 的**活动** WE202 导弹状态变成真实弹体 draw 计划（纯 CPU；每枚活动导弹 1 条，
/// 多枚通用）。只读 `pos/dir`；非法/非有限输入跳过（不崩、不画错位置）。`model` = `fx_models`
/// 中 `oe403A.mox` 的下标；发射/命中/到期/目标阵亡后的过滤由调用方 `We202Missile.active` 完成。
fn we202_missile_plan(model: usize, states: &[We202MissileState]) -> Vec<FxDrawCpu> {
    let mut out = Vec::new();
    for st in states {
        if !st.pos.iter().all(|v| v.is_finite()) || !st.dir.iter().all(|v| v.is_finite()) {
            continue;
        }
        if !(st.age.is_finite() && st.age >= 0.0) {
            continue;
        }
        out.push(FxDrawCpu {
            model,
            world: we202_missile_world(st.pos, st.dir),
            // 普通不透明受光弹体：亮度乘子 1.0（材质 diffuse/灯照保持原值），不做加法发光。
            tint: 1.0,
            motion_t: None,
        });
    }
    out
}

/// 宽景展示补偿（仅 `m2battle` 且 `fx_view_zoom != 1.0`）：把一条 effect draw 的网格缩放
/// 线性部分 ×k（围绕它自己的真实锚点/段中心；平移 `rows[3]` 不变 → 爆炸中心/星芒位置仍是真实锚点）。
fn scale_fx_draw_about_anchor(d: &mut FxDrawCpu, k: f32) {
    for r in 0..3 {
        for c in 0..3 {
            d.world.rows[r][c] *= k;
        }
    }
}

/// 束身段太细/太短会看不清：展示补偿只放大 `up`/`forward` 两轴（厚度，rows[1]/rows[2]），
/// **不放大**沿光束方向的 `rows[0]` —— 束身覆盖的长度仍是真实 `start→head` 进度，不越界。
fn scale_fx_thickness(d: &mut FxDrawCpu, k: f32) {
    for r in 1..3 {
        for c in 0..3 {
            d.world.rows[r][c] *= k;
        }
    }
}

/// 带 motion 的束身（docs/223）：展示基 rows[0] = 相机 forward（横向宽度）、rows[1] = 相机 up（横向宽度）、
/// rows[2] = 屏幕上的光束方向（**长度**）。宽景补偿只放大 rows[0]/rows[1]（横向两轴），
/// 不放大 rows[2] —— 束身覆盖长度仍是真实 `start→head` 分段的 progress 长度。
fn scale_fx_thickness_motion(d: &mut FxDrawCpu, k: f32) {
    for r in 0..2 {
        for c in 0..3 {
            d.world.rows[r][c] *= k;
        }
    }
}

/// 束身 `oe130A02` 段：沿 `start→head` 等分 `FX_BEAM_BODY_SEGMENTS` 段，每段一张真实交叉 quad
/// 网格做**相机朝向 billboard**：局部 X 轴 = 光束方向投影到相机屏幕平面（去掉沿 `camera_forward`
/// 的分量）、局部 Y 轴 = 相机 up（`forward × cross(up, forward)`，不随光束左右方向翻转）、
/// 局部 Z 轴 = 相机 forward。
/// 这样真实贴图 `oe131U00.bmp` 的横向蓝色光束线正好落在 start→head 的屏幕连线上。
/// 网格全宽 24（半边 12）+ 粗细缩放 `FX_BEAM_BODY_THICKNESS_SCALE`；段长×`FX_BEAM_BODY_OVERLAP`
/// 重叠避免缝。纯函数；光束正对相机（屏幕投影退化）或长度≈0 时返回空（头部星芒照画）。
///
/// docs/223：`motion = Some(oe130A02 motion)` 时给每条 draw 设 `motion_t = elapsed`（秒；3s 飞行
/// 进度换算，采样器在 0.5s 后夹末帧），并把展示基线的 `sx`/`sy` 除以 motion scale 峰值
/// （A02：x 峰值 3.0、y/z 峰值 1.5）→ 峰值姿势的覆盖长度/粗细与旧展示一致，增长完全由真实
/// scale 关键帧驱动（不从 0 双重放大）；`motion = None` 时世界矩阵与旧实现逐位相同。
#[allow(clippy::too_many_arguments)]
fn beam_body_plan(
    start: [f32; 3],
    head: [f32; 3],
    camera_forward: [f32; 3],
    body_model: usize,
    slot: u8,
    motion: Option<&ModelMotion>,
    elapsed: f32,
) -> Vec<FxDrawCpu> {
    let axis = [head[0] - start[0], head[1] - start[1], head[2] - start[2]];
    let length = len3(axis);
    if !length.is_finite() || length <= 1e-3 {
        return Vec::new();
    }
    let dir = [axis[0] / length, axis[1] / length, axis[2] / length];
    let f = norm3(camera_forward);
    let along = dot3(dir, f);
    let mut right = [dir[0] - f[0] * along, dir[1] - f[1] * along, dir[2] - f[2] * along];
    let rl = len3(right);
    if !rl.is_finite() || rl <= 1e-4 {
        return Vec::new();
    }
    right = [right[0] / rl, right[1] / rl, right[2] / rl];
    let cam_right = norm3(cross3([0.0, 1.0, 0.0], f));
    let up = cross3(f, cam_right);
    let slot_scale = if slot == 0 { 1.0 } else { 0.86 };
    let seg_len = length / FX_BEAM_BODY_SEGMENTS as f32;
    let peak = motion.map(|m| m.peak_scale).unwrap_or([1.0; 3]);
    let peak_axis = |x: f32| if x.is_finite() && x > 1e-3 { x } else { 1.0 };
    // 真实网格全宽 24（±12）；motion scale 峰值归一后，峰值姿势覆盖仍为 seg_len×OVERLAP。
    let sx = seg_len * FX_BEAM_BODY_OVERLAP / (24.0 * peak_axis(peak[0]));
    let sy = FX_BEAM_BODY_THICKNESS_SCALE * slot_scale / peak_axis(peak[1]);
    let motion_t = motion.map(|_| elapsed.max(0.0));
    let rows = if motion.is_some() {
        // docs/223：带 motion 时，A02 的真实旋转（恒 90° 绕 Y：quat (0.7071,0,0.7071,0)）把网格的
        // 局部 X（长度轴，scale x 峰值 3.0）转到局部 Z。所以展示基取：
        //   局部 Z → 屏幕上的光束方向 right（长度；motion x-scale 3.0 峰值覆盖 seg_len×OVERLAP）、
        //   局部 Y → 相机 up（宽度）、局部 X → 相机 forward（另一个交叉 quad 的宽度）。
        // motion 局部矩阵 × 此基 = [长度行; up 行; forward 行]，峰值姿势与旧静态展示尺寸一致。
        [
            [f[0] * sy, f[1] * sy, f[2] * sy, 0.0],
            [up[0] * sy, up[1] * sy, up[2] * sy, 0.0],
            [right[0] * sx, right[1] * sx, right[2] * sx, 0.0],
        ]
    } else {
        [
            [right[0] * sx, right[1] * sx, right[2] * sx, 0.0],
            [up[0] * sy, up[1] * sy, up[2] * sy, 0.0],
            [f[0] * sy, f[1] * sy, f[2] * sy, 0.0],
        ]
    };
    let tint_k = if slot == 0 { 1.0 } else { 0.80 };
    let mut out = Vec::with_capacity(FX_BEAM_BODY_SEGMENTS);
    for i in 0..FX_BEAM_BODY_SEGMENTS {
        let t_mid = (i as f32 + 0.5) / FX_BEAM_BODY_SEGMENTS as f32;
        let pos = lerp3(start, head, t_mid);
        out.push(FxDrawCpu {
            model: body_model,
            world: Mat4 {
                rows: [rows[0], rows[1], rows[2], [pos[0], pos[1], pos[2], 1.0]],
            },
            // 真实 oe131U00 贴图较暗（均值 ~6/255），加法叠亮；越靠头越亮。
            tint: 1.35 * tint_k * (0.85 + 0.15 * t_mid),
            motion_t,
        });
    }
    out
}

/// 一条飞行中的 0x1002 槽 → 真实 `oe130A01` 实例序列（docs/223：可带真实 motion）：
/// 起点→头部均匀排布 `FX_BEAM_TRAIL_COUNT` 个（越靠头越大越亮）+ 头部亮斑 + 枪口闪光，
/// 末尾追加真实 `oe130A02` 横向光束束身（`FX_BEAM_BODY_SEGMENTS` 段，若已加载）。
/// 头部位置 = `beam_head_pos(start, end, progress)`。纯函数（不依赖 GPU/资产）。
/// 顺序：trail[0..12] → head → muzzle → body[0..N]（因此 head 恒在 `FX_BEAM_TRAIL_COUNT`）。
///
/// `beam_motion = Some`（oe130A01）：每个星芒的展示缩放除以 motion scale 峰值（1.8），
/// `motion_t = elapsed` 秒（`progress × 3.0s`）；真实 rotation（四元数 nlerp）与 scale 由
/// `draw_effects` 用该 part 的局部矩阵乘到 `world` 左侧。`None` 时输出与旧实现完全一致。
#[allow(clippy::too_many_arguments)]
fn beam_plan_animated(
    start: [f32; 3],
    end: [f32; 3],
    progress: f32,
    beam_model: usize,
    beam_motion: Option<&ModelMotion>,
    body_model: Option<usize>,
    body_motion: Option<&ModelMotion>,
    camera_forward: [f32; 3],
    slot: u8,
    elapsed: f32,
) -> Vec<FxDrawCpu> {
    let head = beam_head_pos(start, end, progress);
    let slot_scale = if slot == 0 { 1.0 } else { 0.86 };
    let star_peak = beam_motion.map(|m| m.peak_scalar()).unwrap_or(1.0);
    let star_t = beam_motion.map(|_| elapsed.max(0.0));
    let mut out = Vec::with_capacity(FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS);
    for i in 0..FX_BEAM_TRAIL_COUNT {
        let t = (i + 1) as f32 / FX_BEAM_TRAIL_COUNT as f32;
        out.push(FxDrawCpu {
            model: beam_model,
            world: fx_model_at(
                lerp3(start, head, t),
                FX_BEAM_TRAIL_SCALE * slot_scale * (0.5 + 0.5 * t) / star_peak,
            ),
            tint: 0.20 + 0.50 * t,
            motion_t: star_t,
        });
    }
    out.push(FxDrawCpu {
        model: beam_model,
        world: fx_model_at(head, FX_BEAM_HEAD_SCALE * slot_scale / star_peak),
        tint: 1.0,
        motion_t: star_t,
    });
    out.push(FxDrawCpu {
        model: beam_model,
        world: fx_model_at(start, FX_BEAM_HEAD_SCALE * 0.8 * slot_scale / star_peak),
        tint: 0.85,
        motion_t: star_t,
    });
    if let Some(body) = body_model {
        out.extend(beam_body_plan(
            start,
            head,
            camera_forward,
            body,
            slot,
            body_motion,
            elapsed,
        ));
    }
    out
}

/// 无 motion 的旧签名包装（既有纯函数单测保持不动；输出与旧实现逐位相同）。
fn beam_plan(
    start: [f32; 3],
    end: [f32; 3],
    progress: f32,
    beam_model: usize,
    body_model: Option<usize>,
    camera_forward: [f32; 3],
    slot: u8,
) -> Vec<FxDrawCpu> {
    beam_plan_animated(
        start,
        end,
        progress,
        beam_model,
        None,
        body_model,
        None,
        camera_forward,
        slot,
        0.0,
    )
}

/// 命中 CEffect 连播计划（纯函数；docs/223 起支持真实 motion）：
/// * `age` = 命中后秒数；总寿命 = 各段 `total()` 最大值（真实 `oe521A.tbl` = 1.0s）；
/// * 按真实表顺序遍历 `hit_slots`：`model=None`（加载失败）跳过；alpha = `stage.alpha_at(age)`
///   ≤0 跳过；否则画该段真实网格，`tint = 0.95·alpha`（alpha 即 CEffect::Update 的
///   淡入/保持/淡出乘子）；
/// * 有 motion 的段（`slot.motion`）：`motion_t = Some(max(0, age − stage.start))` 秒——
///   A01–03 的 3 个 `Animation` 共用一个 `t_local`，duration 0.266s；A04–06 duration 0.600s；
///   采样器对 `t_local > duration` 夹末帧（不循环）。尺寸 = `base_scale`（已按 motion scale 峰值
///   归一：峰值 footprint = 110×1.4 = 154 世界单位），**不再乘**旧版 `(0.75+0.65k)` 启发式增长；
/// * 无 motion 回退的段：旧公式 `base_scale·(0.75+0.65k)`，`motion_t = None`；
/// * 有可见段时再在目标点叠一个真实 `oe130A01` 白热核心（展示近似；同样带 motion，
///   `motion_t = age`，展示缩放按峰值归一，`tint = 0.75·(1-k)^0.8`）。
/// 过期（`age<0` / 非有限 / `>= lifetime` / 空槽位）返回空。
fn hit_plan(at: [f32; 3], age: f32, beam_model: usize, hit_slots: &[FxHitSlot]) -> Vec<FxDrawCpu> {
    hit_plan_with_motion(at, age, beam_model, None, hit_slots)
}

/// [`hit_plan`] 的 motion 版本：`beam_motion = Some(oe130A01 motion)` → 白热核心也按真实
/// rotation/scale 关键帧摆动（`motion_t = age`，0.5s 后夹末帧）。
fn hit_plan_with_motion(
    at: [f32; 3],
    age: f32,
    beam_model: usize,
    beam_motion: Option<&ModelMotion>,
    hit_slots: &[FxHitSlot],
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || hit_slots.is_empty() {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(hit_slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let k = (age / lifetime).clamp(0.0, 1.0);
    let mut out = Vec::new();
    for slot in hit_slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        // 真实 motion：局部时间 = age − stage.start（秒；≥0 由 alpha>0 保证）；末帧后由采样器夹末帧。
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale * (0.75 + 0.65 * k), None)
        };
        out.push(FxDrawCpu {
            model,
            world: fx_model_at(at, scale),
            tint: 0.95 * alpha,
            motion_t,
        });
    }
    if out.is_empty() {
        return out;
    }
    let first_start = hit_slots
        .iter()
        .map(|s| s.stage.start)
        .filter(|s| s.is_finite())
        .fold(f32::INFINITY, f32::min);
    let core = 0.75 * (1.0 - k).powf(0.8);
    if age >= first_start && core > 0.0 {
        let star_peak = beam_motion.map(|m| m.peak_scalar()).unwrap_or(1.0);
        out.push(FxDrawCpu {
            model: beam_model,
            world: fx_model_at(
                at,
                FX_BEAM_HEAD_SCALE * 1.5 * (0.8 + 0.4 * k) / star_peak,
            ),
            tint: core,
            motion_t: beam_motion.map(|_| age.max(0.0)),
        });
    }
    out
}

/// 击毁二次爆炸的单 billboard 世界矩阵（docs/224）：相机 right/up 张成屏幕平面，
/// 局部 XY quad 的 `scale` 倍，平移到世界位置 `at`（行向量约定 `p' = p * world`）。
fn kill_billboard_world(at: [f32; 3], camera_forward: [f32; 3], scale: f32) -> Option<Mat4> {
    if !at.iter().all(|x| x.is_finite()) || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let f = norm3(camera_forward);
    if len3(f) < 1e-6 {
        return None;
    }
    let right = norm3(cross3([0.0, 1.0, 0.0], f));
    if len3(right) < 1e-4 {
        return None;
    }
    let up = cross3(f, right);
    let s = scale;
    Some(Mat4 {
        rows: [
            [right[0] * s, right[1] * s, right[2] * s, 0.0],
            [up[0] * s, up[1] * s, up[2] * s, 0.0],
            [f[0] * s, f[1] * s, f[2] * s, 0.0],
            [at[0], at[1], at[2], 1.0],
        ],
    })
}

/// docs/233：WE200 枪口 CEffect 绘制计划（纯函数；`oe150A.tbl` Effect0 `oe150A01.mox`）。
///
/// `age` = FIRE 后秒数；总寿命 = 各段 `total()` 最大值（真实 0.100s）。每段：
/// alpha = `stage.alpha_at(age)`（真实表 `CEffect::Update` 淡入/保持/淡出）；`model=None` 跳过；
/// `motion_t = Some(max(0, age − start))` 秒（真实 `oe150A01_motion_0.x`：scale 0→0.3，rotation
/// 四元数 nlerp，末帧后夹末帧）；世界矩阵 = `fx_model_oriented_at(at, dir, up, base_scale)`
/// （`base_scale = 1.0`：真实资产尺度，不做展示归一）；亮度 = `FX_WE200_MUZZLE_TINT × alpha`。
/// 过期/非法/空槽位 → 空。`barrel` 只影响触发位置（两个 muzzle 帧本来就各发各的位置），动画状态
/// 每次 FIRE 各起一个实例（与 CEffect 每事件 Create 一个实例同型；不按炮管共用时间轴）。
fn we200_muzzle_plan(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || slots.is_empty() {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let mut out = Vec::new();
    for slot in slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale, None)
        };
        out.push(FxDrawCpu {
            model,
            world: fx_model_oriented_at(at, dir, up, scale),
            tint: FX_WE200_MUZZLE_TINT * alpha,
            motion_t,
        });
    }
    out
}

/// docs/233：WE200 命中 CEffect 绘制计划（纯函数；`oe080A.tbl` Effect0..2）。
///
/// `age` = HIT 后秒数；总寿命 = 各段 `total()` 最大值（真实 1.110s，含粒子段）。
/// * 网格段（`oe080A01` / `oe080A02`，真实 `.x` + 真实 `_motion_0.x`）：alpha = 真实表
///   `alpha_at(age)`；`motion_t = Some(max(0, age − start))`；世界矩阵 = 定向 `fx_model_oriented_at`
///   （`at` = 真实线段-球命中点 `hit_pos`；真实尺度 `base_scale = 1.0`，不做展示归一）；
///   亮度 = `FX_WE200_HIT_TINT × alpha`。
/// * 粒子段（`atlas`，`oe080A03`）：真实表外层 alpha × 真实 `[Particle]` 内层 alpha；单 billboard
///   （相机朝向）画真实图集唯一帧；半尺寸从 6 线性长到 22 世界单位（**展示放大**，非原版发射器）。
/// 过期/非法/空槽位 → 空。
fn we200_hit_plan(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
    atlas: Option<&We200HitAtlas>,
    camera_forward: [f32; 3],
) -> Vec<FxDrawCpu> {
    // 默认关：与 docs/233 单 billboard 逐位一致（种子不参与）。
    we200_hit_plan_with_emitter(at, dir, up, age, slots, atlas, camera_forward, false, 0)
}

/// [`we200_hit_plan`] + `oe080A03` 多粒子发射器切片（`emitter_enabled` 仅由
/// [`FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED`] 或单测传入；`seed` 须对同一次命中
/// 每帧恒定，如 shot_id/seq 哈希）。开且真实字段齐备时粒子段改走多粒子计划，
/// 否则回退单 billboard；A01/A02 网格段不变。
#[allow(clippy::too_many_arguments)]
fn we200_hit_plan_with_emitter(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
    atlas: Option<&We200HitAtlas>,
    camera_forward: [f32; 3],
    emitter_enabled: bool,
    seed: u64,
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let mut out = Vec::new();
    for slot in slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale, None)
        };
        out.push(FxDrawCpu {
            model,
            world: fx_model_oriented_at(at, dir, up, scale),
            tint: FX_WE200_HIT_TINT * alpha,
            motion_t,
        });
    }
    if let Some(a) = atlas {
        if emitter_enabled {
            if let Some(mp) = a.multi_particle.as_ref() {
                out.extend(oe080a03_multi_particle_plan(
                    at,
                    age,
                    a,
                    mp,
                    camera_forward,
                    seed,
                ));
                return out;
            }
        }
        let outer = a.stage.alpha_at(age);
        let inner = a.inner_alpha(age);
        if outer > 0.0 && inner > 0.0 {
            let k = (age / lifetime).clamp(0.0, 1.0);
            let half = FX_WE200_HIT_ATLAS_HALF_MIN
                + (FX_WE200_HIT_ATLAS_HALF_MAX - FX_WE200_HIT_ATLAS_HALF_MIN) * k;
            if let Some(world) = kill_billboard_world(at, camera_forward, half) {
                out.push(FxDrawCpu {
                    model: a.model,
                    world,
                    tint: FX_WE200_HIT_ATLAS_TINT * outer * inner,
                    motion_t: None,
                });
            }
        }
    }
    out
}

/// `oe080A03` 多粒子发射器计划（纯函数；**默认关切片，假设模型，非 1:1**）。
///
/// 用真实字段的部分：发射时刻 `birth_k = stage.start + (k+1)·interval`（与 docs/226
/// `oe050A03` 同约定；真实 interval=0.001、表总长 1.110 → 约 1109 个）、单粒子寿命与
/// 内层 alpha（`fade_in/hold/fade_out=0/0.9/0.1`，逐粒子独立年龄）、外层表 alpha、
/// 出生偏移球（`radius_base + rand·radius_random` + 两随机欧拉角，复用
/// [`kill_particle_offset`]）、quad 真实名义尺寸（模型局部 ±1，scale=1，不做展示放大）、
/// 固定种子确定性（同一次命中每帧/每粒子恒定，不逐帧重抽）。
///
/// **未证实、明确标注的假设**：速度方向取出生偏移的径向单位向量，速率
/// `speed_base + rand·speed_random`（真实 100/0）；二次向量
/// （`translation_jitter`/`secondary_*`）与自旋（`spin_base=-9`，单位未证）**不应用**。
/// 安全上限 4096 仅防坏资产（真实约 1109）。并发存活约 `寿命/interval ≈ 1000` 个
/// billboard——这也是默认关的性能理由之一，放开前须评估 draw 成本/合批。
fn oe080a03_multi_particle_plan(
    at: [f32; 3],
    age: f32,
    atlas: &We200HitAtlas,
    mp: &HitParticleEmitter,
    camera_forward: [f32; 3],
    seed: u64,
) -> Vec<FxDrawCpu> {
    let outer = atlas.stage.alpha_at(age);
    let interval = mp.emitter.interval;
    let total = atlas.stage.total();
    if !(outer > 0.0
        && interval.is_finite()
        && interval > 0.0
        && total.is_finite()
        && total > 0.0)
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut k = 0usize;
    while k < 4096 {
        let birth = atlas.stage.start + (k as f32 + 1.0) * interval;
        if !(birth < total) {
            break;
        }
        k += 1;
        let p_age = age - birth;
        if p_age < 0.0 {
            continue;
        }
        let inner = kill_particle_inner_alpha(&mp.particle, p_age);
        if inner <= 0.0 {
            continue;
        }
        let idx = k - 1;
        let off = kill_particle_offset(seed, idx, &mp.emitter);
        let r = len3(off);
        // 径向速度方向（假设，见上）；出生点在原点时速度为 0，粒子停在锚点。
        let mut st = splitmix64_mix(
            seed ^ (idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x0E08_0A03,
        );
        let speed = mp.particle.speed_base + fx_rand_unit(&mut st) * mp.particle.speed_random;
        let travel = if r > 1e-6 && speed.is_finite() {
            speed * p_age / r
        } else {
            0.0
        };
        let center = [
            at[0] + off[0] * (1.0 + travel),
            at[1] + off[1] * (1.0 + travel),
            at[2] + off[2] * (1.0 + travel),
        ];
        let Some(world) = kill_billboard_world(center, camera_forward, 1.0) else {
            continue;
        };
        out.push(FxDrawCpu {
            model: atlas.model,
            world,
            tint: FX_WE200_HIT_ATLAS_TINT * outer * inner,
            motion_t: None,
        });
    }
    out
}

/// docs/237：WE202 枪口 CEffect 绘制计划（`oe103A.tbl` Effect0 `oe103A01.mox` + 真实 motion）。
/// 与 `we200_muzzle_plan` 同型：alpha 取真实表淡入/保持/淡出；`motion_t = max(0, age−start)`；
/// 世界矩阵 = `fx_model_oriented_at(at, dir, up, 1.0)`（真实尺度）；`tint = FX_WE202_MUZZLE_TINT×alpha`。
fn we202_muzzle_plan(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || slots.is_empty() {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let mut out = Vec::new();
    for slot in slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale, None)
        };
        out.push(FxDrawCpu {
            model,
            world: fx_model_oriented_at(at, dir, up, scale),
            tint: FX_WE202_MUZZLE_TINT * alpha,
            motion_t,
        });
    }
    out
}

/// docs/245：WE670 枪口 / MU101 击毁 CEffect 绘制计划（纯函数；同一套“按真实表时序分段”逻辑）。
///
/// `age` = FIRE/KILL 后秒数；`tint` = 加法亮度乘子（alpha 仍取真实表 `alpha_at(age)`）；
/// 世界矩阵 = `fx_model_oriented_at(at, dir, up, base_scale)`（WE670 真实资产尺度 1.0，不归一）。
/// MU101 击毁（`oe338A.tbl`）只有 1 段 `oe338A01.mox`，`dir/up` 传 MU101 世界矩阵的 3×3 行 →
/// 爆炸跟随 MU101 阵亡时刻的真实朝向。过期/非法/空槽位 → 空。
fn fx_oriented_stage_plan(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
    tint: f32,
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || slots.is_empty() {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let mut out = Vec::new();
    for slot in slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale, None)
        };
        out.push(FxDrawCpu {
            model,
            world: fx_model_oriented_at(at, dir, up, scale),
            tint: tint * alpha,
            motion_t,
        });
    }
    out
}

/// docs/245：WE670 命中 CEffect 绘制计划（真实 `oe070A.tbl` Effect0..2，总寿命 1.31s）。
///
/// * 网格段：真实表 `alpha_at(age)` + 真实 motion；`tint = FX_WE670_HIT_TINT × alpha`。
/// * 粒子段（`oe070A03.mox`，非单网格）：真实表外层 alpha × 真实 `[Particle]` 内层 alpha；
///   单 billboard（相机朝向）画真实图集唯一帧；半尺寸从 8 线性长到 26 世界单位（**展示放大**，
///   非原版发射器；与 WE200 命中 A03 同一近似级别）。
fn we670_hit_plan(
    at: [f32; 3],
    dir: [f32; 3],
    up: [f32; 3],
    age: f32,
    slots: &[FxHitSlot],
    atlas: Option<&We200HitAtlas>,
    camera_forward: [f32; 3],
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let mut out = fx_oriented_stage_plan(at, dir, up, age, slots, FX_WE670_HIT_TINT);
    if let Some(a) = atlas {
        // MU101 击毁形态：击毁槽 model 与 atlas model 同为帧 0 quad（定向+billboard
        // 双绘制，docs/246 截图已验收，保留亮度/尺寸）；两处都换成当前帧。
        // WE670 命中形态的粒子段槽 model=None，不受影响。
        let cur = a.model_at_age(age);
        if cur != a.model {
            for d in out.iter_mut().filter(|d| d.model == a.model) {
                d.model = cur;
            }
        }
        let outer = a.stage.alpha_at(age);
        let inner = a.inner_alpha(age);
        if outer > 0.0 && inner > 0.0 {
            let k = (age / lifetime).clamp(0.0, 1.0);
            let half =
                FX_WE670_HIT_ATLAS_HALF_MIN + (FX_WE670_HIT_ATLAS_HALF_MAX - FX_WE670_HIT_ATLAS_HALF_MIN) * k;
            if let Some(world) = kill_billboard_world(at, camera_forward, half) {
                out.push(FxDrawCpu {
                    model: a.model_at_age(age),
                    world,
                    tint: FX_WE670_HIT_ATLAS_TINT * outer * inner,
                    motion_t: None,
                });
            }
        }
    }
    out
}

/// docs/226：SplitMix64 finalizer（雪崩混合；纯函数）。
#[inline]
fn splitmix64_mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// SplitMix64 下一步（状态推进 + 输出）。
#[inline]
fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    splitmix64_mix(*state)
}

/// `[0, 1)` 均匀 f32（24 位尾数，严格 < 1）。
#[inline]
fn fx_rand_unit(state: &mut u64) -> f32 {
    ((splitmix64_next(state) >> 40) as f32) / ((1u32 << 24) as f32)
}

/// docs/226：**每次击毁固定种子**的稳定哈希（FNV-1a 64 + SplitMix64 finalizer）。
/// 输入 = 目标 `mu_id` 字节 + 击毁序号 `kill_seq` + 击杀时刻 `killed_at` 的 f32 位模式。
/// 同一次击毁每帧/每次重跑输入不变 → 种子恒定（粒子偏移不逐帧重抽）；不同目标/序号/时刻 →
/// 不同种子（m2battle 六处击毁分布各异）。种子只用于**展示近似**的随机点，**不参与规则/伤害**。
fn kill_fx_seed(target_id: &str, kill_seq: u32, killed_at: f32) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in target_id.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    h = splitmix64_mix(h ^ (kill_seq as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    splitmix64_mix(h ^ killed_at.to_bits() as u64)
}

/// docs/226：第 `k` 个粒子在效果原点局部球内的**固定**偏移（raw 世界单位）。
/// 按真实 `[Emitter]` 字段：`r = radius_base + rand·radius_random`（真实 = rand·75，≤75）；
/// 两个随机角 `a_i = rand·euler_random_deg[i]`（真实各 [0, 360°)）把 `(0,0,r)` 先绕 X 轴、
/// 再绕 Y 轴旋转（Euler X→Y；两角各 360° 时覆盖整球，|offset| = r）。
/// 每粒子子种子 = `mix(seed ⊕ (k+1)·黄金常数)` —— 只依赖击毁种子与粒子序号，不依赖帧号、
/// 不依赖当前存活粒子数、不逐帧重抽；同一次击毁同一 k 的偏移永远相同。
/// 真实 `translation_jitter` / `secondary_*` 全 0，未参与（若资产非 0 会在加载时记 warning）。
fn kill_particle_offset(seed: u64, k: usize, emitter: &fmt_x::MoxParticleEmitterSpec) -> [f32; 3] {
    let mut st = splitmix64_mix(seed ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let ur = fx_rand_unit(&mut st);
    let ua1 = fx_rand_unit(&mut st);
    let ua2 = fx_rand_unit(&mut st);
    let r = (emitter.radius_base + ur * emitter.radius_random).max(0.0);
    let a1 = ua1 * emitter.euler_random_deg[0].to_radians();
    let a2 = ua2 * emitter.euler_random_deg[1].to_radians();
    // (0,0,r) 先绕 X 轴转 a1 → (0, −r·sin a1, r·cos a1)，再绕 Y 轴转 a2：
    //   x' = r·cos a1·sin a2；y' = −r·sin a1；z' = r·cos a1·cos a2（模长 = r）。
    let (s1, c1) = a1.sin_cos();
    let (s2, c2) = a2.sin_cos();
    let r_c1 = r * c1;
    [r_c1 * s2, -r * s1, r_c1 * c2]
}

/// docs/226：粒子**内层** alpha（真实 `[Particle] #2 fade_in / #3 hold / #5 fade_out` 秒）：
/// * `age < 0` / 非有限 / 寿命 ≤ 0 → 0（未出生/非法）；
/// * `age < fade_in` → `age / fade_in`（真实 fade_in = 0 → 出生即满亮）；
/// * `age < fade_in + hold` → 1；
/// * `age < fade_in + hold + fade_out` → `1 − (age − fade_in − hold) / fade_out`；
/// * 否则 0（`age ≥ 寿命` 死亡）。
/// 真实 A03：age < 0.45 → 1；0.45 ≤ age < 1.0 线性 → 0；age ≥ 1.0 → 0。
fn kill_particle_inner_alpha(p: &fmt_x::MoxParticleSpec, age: f32) -> f32 {
    if !age.is_finite() || age < 0.0 {
        return 0.0;
    }
    let fade_in = p.fade_in.max(0.0);
    let hold = p.hold.max(0.0);
    let fade_out = p.fade_out.max(0.0);
    let total = fade_in + hold + fade_out;
    if !(total.is_finite() && total > 0.0) || age >= total {
        return 0.0;
    }
    if age < fade_in {
        (age / fade_in).clamp(0.0, 1.0)
    } else if age < fade_in + hold {
        1.0
    } else if fade_out > 0.0 {
        (1.0 - (age - fade_in - hold) / fade_out).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// docs/226：真实击毁二次爆炸计划（纯函数）：
/// * `age` = 击毁后秒数；总寿命 = 各段 `total()` 最大值（真实 `oe050A.tbl` = 2.41s：
///   A01 .033+.034+.033+.033=.133、A02 0+0+.167+.233=.400、A03 0+.01+1.4+1=2.41）；
///   到总寿命/非法/空槽位 → 空。
/// * 网格层 A01/A02（真实 `.x` + 真实 `_motion_0.x`）：alpha 用表；`motion_t = age − start`；
///   有 motion 时基线已按峰值归一（峰值半尺寸 200 / 230 世界单位），静态回退保持满尺寸只做 alpha；
///   `tint = FX_KILL_MESH_TINT·alpha`；世界矩阵线性部分乘 `view_zoom`（仅显示补偿）。
/// * 粒子发射器层 A03（`fireball = Some`）：用 A03 表**外层** alpha × 每粒子**内层** alpha；
///   发射器按真实 `interval` 每 `birth_k = stage.start + (k+1)·interval` 生 1 个粒子，
///   `k = 0..emission_count()`（真实 2.41/0.125 → 19 个，birth 0.125..2.375s）；
///   粒子年龄 `p_age = age − birth_k`，`0 ≤ p_age < 1.0` 存活（`≥1.0` 死亡）；
///   图集帧 = 逐粒子自出生起按 `Anim_0` 的 0.064s/帧推进（`frame_at_age`），
///   帧 15 整格纯黑（`frame_black`）→ 跳过不画；每个存活粒子一个独立 `FxDrawCpu`：
///   * 位置 = 目标点 `at` + `kill_particle_offset(seed, k, emitter) × display_scale × view_zoom`
///     （真实球内半径 ≤75 raw → 展示 ×2 → ≤150；宽景 1.70 时与 quad 同倍率放大）；
///   * quad = 真实图集帧单 quad（±75，UV/150×150/贴图），相机向 billboard，尺度
///     `display_scale × view_zoom`（×2 → 300×300；**quad:偏移半径 = 150:75 = 2:1** 保持）；
///   * `tint = FX_KILL_FIREBALL_TINT × 外层 alpha × 内层 alpha`；`motion_t = None`。
///   粒子**无速度/无旋转/无缩放增长**（真实动力学字段全 0），静止在各自随机点播自己的年龄帧。
/// 每段各自按表 alpha≤0 跳过；A01 的起始偏移 .033s 让「命中星芒先亮 → 击毁火球随后放大」。
fn kill_plan_with_fireball(
    at: [f32; 3],
    age: f32,
    kill_slots: &[FxHitSlot],
    fireball: Option<&FxKillFireball>,
    camera_forward: [f32; 3],
    view_zoom: f32,
    seed: u64,
) -> Vec<FxDrawCpu> {
    kill_plan_with_fireball_anchored(
        at,
        None,
        age,
        kill_slots,
        fireball,
        camera_forward,
        view_zoom,
        seed,
    )
}

/// docs/235：`kill_plan_with_fireball` + 可选的**真实目标世界朝向**（行主序 3×3；`None` = 既有
/// 0x1002 路径的恒等朝向，结果与 docs/226 逐位一致）。m2gunfight 把 MU201 阵亡当 tick 的真实
/// 世界矩阵 `rows[0..3][0..3]` 传进来：A01/A02 的三交叉 quad 世界矩阵线性部分 = `scale × R`
/// （平移仍是真实锚点 `at`，motion 仍由 `fx_motion_world` 乘在左侧，计时/alpha 不变）。
/// A03 粒子是真实世界空间发射器（`[Emitter] #13 local_space=0`）+ 相机向 billboard，偏移/quad
/// 不乘目标朝向——与 docs/226 的静止多粒子近似完全一致。
fn kill_plan_with_fireball_anchored(
    at: [f32; 3],
    anchor_rot: Option<[[f32; 3]; 3]>,
    age: f32,
    kill_slots: &[FxHitSlot],
    fireball: Option<&FxKillFireball>,
    camera_forward: [f32; 3],
    view_zoom: f32,
    seed: u64,
) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || kill_slots.is_empty() {
        return Vec::new();
    }
    let lifetime = hit_sequence_lifetime(kill_slots);
    if !(lifetime.is_finite() && lifetime > 0.0) || age >= lifetime {
        return Vec::new();
    }
    let zoom = if view_zoom.is_finite() && view_zoom > 0.0 {
        view_zoom
    } else {
        1.0
    };
    let mut out = Vec::new();
    for slot in kill_slots {
        let Some(model) = slot.model else {
            continue;
        };
        let alpha = slot.stage.alpha_at(age);
        if alpha <= 0.0 {
            continue;
        }
        let (scale, motion_t) = if slot.motion {
            (slot.base_scale * zoom, Some((age - slot.stage.start).max(0.0)))
        } else {
            (slot.base_scale * zoom, None)
        };
        let world = match anchor_rot {
            Some(rot) if rot.iter().flatten().all(|v| v.is_finite()) => {
                let mut m = fx_model_at(at, scale);
                for r in 0..3 {
                    m.rows[r] = [rot[r][0] * scale, rot[r][1] * scale, rot[r][2] * scale, 0.0];
                }
                m
            }
            _ => fx_model_at(at, scale),
        };
        out.push(FxDrawCpu {
            model,
            world,
            tint: FX_KILL_MESH_TINT * alpha,
            motion_t,
        });
    }
    if let Some(fb) = fireball {
        let outer_alpha = fb.stage.alpha_at(age);
        let scale = fb.display_scale * zoom;
        let life = fb.particle_lifetime();
        if outer_alpha > 0.0 && scale.is_finite() && scale > 0.0 && life > 0.0 {
            for k in 0..fb.emission_count() {
                let birth = fb.particle_birth(k);
                let p_age = age - birth;
                if p_age < 0.0 || p_age >= life {
                    continue;
                }
                let inner = kill_particle_inner_alpha(&fb.particle, p_age);
                if inner <= 0.0 {
                    continue;
                }
                let Some(frame) = fb.frame_at_age(p_age) else {
                    continue;
                };
                if fb.frame_is_black(frame) {
                    continue;
                }
                let Some(model) = fb.frame_models.get(frame).copied() else {
                    continue;
                };
                let off = kill_particle_offset(seed, k, &fb.emitter);
                let center = [
                    at[0] + off[0] * scale,
                    at[1] + off[1] * scale,
                    at[2] + off[2] * scale,
                ];
                let Some(world) = kill_billboard_world(center, camera_forward, scale) else {
                    continue;
                };
                out.push(FxDrawCpu {
                    model,
                    world,
                    tint: FX_KILL_FIREBALL_TINT * outer_alpha * inner,
                    motion_t: None,
                });
            }
        }
    }
    out
}

/// 一条 effect draw 的某 part 的**最终世界矩阵**（docs/223）：有 motion 且 `motion_t=Some(t)` →
/// `局部关键帧矩阵(part, t) × world`（行向量约定 `p' = p * local * world`）；无 motion / 无时间 →
/// `world` 原样。纯函数（draw_effects 与单测共用）。
fn fx_motion_world(
    motion: Option<&ModelMotion>,
    motion_t: Option<f32>,
    part: usize,
    world: Mat4,
) -> Mat4 {
    match (motion_t, motion.and_then(|m| m.part_local_matrix(part, motion_t.unwrap_or(0.0)))) {
        (Some(_), Some(local)) => local.mul(&world),
        _ => world,
    }
}

pub(super) struct SlgReal3d {
    models: Vec<ModelCpu>,
    instances: Vec<Instance>,
    /// key = 贴图名小写 → RGBA8 直通 surface（top-down）。
    textures: HashMap<String, fmt_image::Surface>,
    camera: Camera3d,
    eye: [f32; 3],
    target: [f32; 3],
    /// 两套相机状态（docs/182 §5：cam1/cam2 各自 yaw/pitch/distance/target/min/max）。
    /// `cam2_active` 对应 `battle+7816`（当前相机是 cam2）；初值由 `--camera` 决定（正式= cam1）。
    cam1: CamRig,
    cam2: CamRig,
    cam2_active: bool,
    fov_y_rad: f32,
    near: f32,
    far: f32,
    lights: [Light3d; 2],
    /// docs/247：预览炮塔转向的**当前姿态**（`unit_id` → 本帧旋转）。**默认空** → `draw`
    /// 逐字节走旧路径；只有 `preview=true` 且 `479560` 真的转过（`yaw/pitch != 0`）时才有条目。
    turret_poses: HashMap<String, TurretPose>,
    /// docs/247：最近一次 `draw` 里真正施加了炮塔旋转的 part 数（诊断/日志/单测；默认 0）。
    turret_overlay_draws: usize,
    /// 第一次成功上传后的 GPU 资源（与 `models`/`textures` 同序/同名）。
    gpu_models: Vec<ModelGpu>,
    gpu_textures: HashMap<String, TextureId>,
    uploaded: bool,
    pub(super) warnings: Vec<String>,
    pub(super) info: String,
    pub(super) vertices: usize,
    pub(super) triangles: usize,
    pub(super) draws: usize,
    /// au 帧命中/回退的单位数（仅统计已成功加载模型的单位；诊断/测试用）。
    #[allow(dead_code)]
    au_hits: usize,
    #[allow(dead_code)]
    au_fallbacks: usize,
    /// 太空元素（仅 0x0111 加载；真实贴图放 `textures`，CPU 布局/投影在此）。
    /// 顺序 = 绘制顺序（先行星、后光斑）。
    space: Vec<SpaceElement>,
    /// M2 0x1002 真实 CEffect 静态网格（`oe130A01.mox` / `oe130A02.mox` / `oe521A01..06.mox`；
    /// **不计入** `models` 的单位/小行星计数）。只有规则层 `beam_shots>0` 且有活动槽/未过期命中时才 draw。
    fx_models: Vec<ModelCpu>,
    /// `fx_models` 中的光束星芒模型下标（`oe130A01`）。
    fx_beam: Option<usize>,
    /// `fx_models` 中的光束束身模型下标（`oe130A02`；加载失败 = None → 只画星芒）。
    fx_beam_body: Option<usize>,
    /// 命中 CEffect 连播槽位：真实 `oe521A.tbl` 顺序 `Effect0..N`，每段带真实时序与模型下标。
    fx_hits: Vec<FxHitSlot>,
    /// docs/224：击毁二次爆炸槽位（真实 `oe050A.tbl` 顺序 `Effect0..2`，总寿命 2.41s）。
    fx_kills: Vec<FxHitSlot>,
    /// docs/224：A03 粒子图集单 billboard 近似层（None = 图集不可用/已 warning）。
    fx_kill_fireball: Option<FxKillFireball>,
    /// docs/233：WE200 枪口 CEffect 槽位（真实 `oe150A.tbl` Effect0 → `oe150A01.mox` + motion）。
    fx_we200_muzzle: Vec<FxHitSlot>,
    /// docs/233：WE200 命中 CEffect 槽位（真实 `oe080A.tbl` Effect0..2；A03 粒子段 model=None）。
    fx_we200_hits: Vec<FxHitSlot>,
    /// docs/233：WE200 命中表 Effect2 真实粒子图集 → 单 billboard 展示近似（None=不可用）。
    fx_we200_hit_atlas: Option<We200HitAtlas>,
    /// docs/233：最近一帧 WE200 CEffect 实际提交的 mesh draw 数（日志/诊断；默认局恒 0）。
    #[allow(dead_code)]
    pub(super) fx_we200_draws_last: usize,
    /// docs/237：WE202 枪口 CEffect 槽位（真实 `oe103A.tbl` Effect0 → `oe103A01.mox` + motion）。
    fx_we202_muzzle: Vec<FxHitSlot>,
    /// docs/237：最近一帧 WE202 CEffect（枪口 oe103A01 + 命中 oe050A）实际提交的 mesh draw 数。
    #[allow(dead_code)]
    pub(super) fx_we202_draws_last: usize,
    /// docs/238：`fx_models` 中 WE202 真实弹体 `oe403A.mox` 的下标（= 旧 31 个之后的 31；仅
    /// debug heavy 加载，默认/旧路线 = None → 不加载、不绘制、旧下标 0..30 不变）。
    fx_we202_missile: Option<usize>,
    /// docs/245：WE670 枪口 CEffect 槽位（真实 `oe101A.tbl` Effect0..5 → `oe101A01..06.mox`）。
    fx_we670_muzzle: Vec<FxHitSlot>,
    /// docs/245：WE670 命中 CEffect 槽位（真实 `oe070A.tbl` Effect0..2；A03 粒子段 model=None）。
    fx_we670_hits: Vec<FxHitSlot>,
    /// docs/245：WE670 命中表 Effect2 真实粒子图集 → 单 billboard 展示近似（None=不可用）。
    fx_we670_hit_atlas: Option<We200HitAtlas>,
    /// docs/245：MU101 击毁爆炸槽位（真实 `oe338A.tbl` Effect0 → `oe338A01.mox`，1.0s；
    /// **与 MU201 的 `oe050A` 不是同一张表**，独立加载/独立绘制）。
    fx_mu101_destroy: Vec<FxHitSlot>,
    /// docs/245：MU101 击毁的粒子图集近似（`oe338A01` 是**纯粒子 mox**，`[Mesh]` 无顶点/索引 →
    /// 原版不画静态网格；本层用真实 UV 帧 + `oe330U00.bmp` 单 billboard 近似）。
    fx_mu101_destroy_atlas: Option<We200HitAtlas>,
    /// docs/245：最近一帧 WE670 CEffect（枪口+命中+MU101 击毁）实际提交的 mesh draw 数。
    #[allow(dead_code)]
    pub(super) fx_we670_draws_last: usize,
    /// docs/238：最近一帧真实弹体实际提交的 mesh draw 数（每个 part 计 1；一条活动导弹 = LOD0 的 2）。
    #[allow(dead_code)]
    pub(super) fx_we202_missile_draws_last: usize,
    /// docs/235：最近一帧 m2gunfight 的 WE200 击毁真实 `oe050A` 爆炸实际提交的 mesh draw 数
    /// （仅 `anchor_world=Some` 的 gunfight 条目；默认局/旧 0x1002 路径恒 0）。
    #[allow(dead_code)]
    pub(super) fx_gunfight_kill_draws_last: usize,
    fx_gpu_models: Vec<ModelGpu>,
    /// 最近一帧实际提交的 effect mesh draw 数（诊断用）。
    #[allow(dead_code)]
    fx_draws_last: usize,
    /// CEffect 展示倍率（仅显示；默认 1.0 = 原样，不经过缩放分支）。只有 `debug_frame_m2battle`
    /// 会设为 `M2BATTLE_FX_ZOOM`（宽景补偿）；真实计时/位置/伤害/公式一律不变。
    fx_view_zoom: f32,
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-20 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn len3(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// docs/182 §4.1：`forward = (cos p·sin y, −sin p, cos p·cos y)`。
fn forward_from_ypr(yaw: f32, pitch: f32) -> [f32; 3] {
    [pitch.cos() * yaw.sin(), -pitch.sin(), pitch.cos() * yaw.cos()]
}

/// docs/185 §4 / `sub_44E6B0`：a2→yaw、a3→pitch（每单位 ×0.005）；
/// pitch 仅在 `|new| < 0.4π` 时写入（否则保持原值）；yaw 仅在 >2π 时 fmod(2π)。
fn apply_rotate(yaw: &mut f32, pitch: &mut f32, a2: f32, a3: f32) {
    let p = *pitch + a3 * 0.0049999999;
    if std::f32::consts::PI * 0.4 > p.abs() {
        *pitch = p;
    }
    let y = *yaw + a2 * 0.0049999999;
    *yaw = y;
    let two_pi = std::f32::consts::PI * 2.0;
    if *yaw > two_pi {
        *yaw = y % two_pi;
    }
}

/// docs/182 §4.3 / `sub_44E2F0`：相机平移（只动 ringB 的 x/z，y 不变）。
/// `v21 = normalize(eye − target)`（= −forward；无平滑/无盒修正时）；`v18 = d*0.0022222223`；
/// `v24=v18*a2`、`v20=v18*a3`；`x += v21.x*v20 + v21.z*v24`；`z += v21.z*v20 − v21.x*v24`。
fn apply_pan(target: &mut [f32; 3], forward: [f32; 3], distance: f32, a2: f32, a3: f32) {
    let v21 = [-forward[0], -forward[1], -forward[2]];
    let v18 = distance * 0.0022222223;
    let v24 = v18 * a2;
    let v20 = v18 * a3;
    target[0] += v21[0] * v20 + v21[2] * v24;
    target[2] += v21[2] * v20 - v21[0] * v24;
}

/// docs/185 §4 / `sub_44E080`：`d' = d + d*a*0.001`，夹到 `[min, max]`。
fn apply_zoom(distance: &mut f32, min: f32, max: f32, a: f32) {
    let d = *distance * a * 0.001 + *distance;
    *distance = if d < min {
        min
    } else if d > max {
        max
    } else {
        d
    };
}

fn parse_triple(raw: &str, what: &str) -> Result<[f32; 3], String> {
    let nums: Vec<f32> = raw
        .split(',')
        .map(|s| s.trim().parse::<f32>())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| format!("{what} 不是三个数字：{raw:?}"))?;
    if nums.len() != 3 || nums.iter().any(|v| !v.is_finite()) {
        return Err(format!("{what} 需要三个有限数字：{raw:?}"));
    }
    Ok([nums[0], nums[1], nums[2]])
}

/// 解析 `.x` 字节为「大写帧名 → 16 个行主序世界矩阵数」。
///
/// docs/254：`pub(super)` 让 `scene.rs` 的默认可玩流程接近步（`slg-real`）能读同一份 au 帧
/// 真值而不必加载整个 3D（无 GPU/无窗口也能跑，单测可覆盖）。
pub(super) fn frames_from_bytes(bytes: &[u8], name: &str) -> Result<HashMap<String, [f32; 16]>, String> {
    let file = fmt_x::parse_xof(&bytes).map_err(|e| format!("解析 {name} 失败：{e}"))?;
    let worlds = fmt_x::extract_frame_worlds(&file).map_err(|e| format!("提取 {name} 帧矩阵失败：{e}"))?;
    Ok(worlds
        .into_iter()
        .filter_map(|w| w.name.map(|n| (n.trim().to_ascii_uppercase(), w.matrix)))
        .collect())
}

fn read_frames(assets: &Assets, name: &str) -> Result<HashMap<String, [f32; 16]>, String> {
    let bytes = assets.read_path(name).map_err(|e| format!("读不到 {name}：{e}"))?;
    frames_from_bytes(&bytes, name)
}

/// 公告板 / CFlare 的 mox 信息：`[Mesh] Tex`（贴图名）+ `[Mesh] #4/#5`（名义世界宽高）。
/// 实测 `ob20A.mox`（行星）= `ob20A_0.dds` + 5000×5000；`ob60A.mox`（CFlare）= `ob60A.bmp` + 60000×30000。
fn billboard_mox_info<R: Fn(&str) -> Result<Vec<u8>, String>>(
    read: &R,
    mox_name: &str,
) -> Result<(String, [f32; 2]), String> {
    let bytes = read(mox_name).map_err(|e| format!("读不到 {mox_name}：{e}"))?;
    let mox = fmt_x::parse_mox(&bytes).map_err(|e| format!("解析 {mox_name} 失败：{e}"))?;
    let tex = mox
        .tex
        .ok_or_else(|| format!("{mox_name} 的 [Mesh] 没有 Tex（不是公告板/CFlare mox）"))?;
    let quad = mox
        .quad
        .ok_or_else(|| format!("{mox_name} 的 [Mesh] 没有 #0..#5 公告板参数"))?;
    let size = [quad[4], quad[5]];
    if !(size[0].is_finite() && size[1].is_finite() && size[0] > 0.0 && size[1] > 0.0) {
        return Err(format!("{mox_name} 的 [Mesh] #4/#5 名义世界尺寸非法：{size:?}"));
    }
    Ok((tex, size))
}

/// 0x0111 太空元素（**近似**）的只读加载。
///
/// * 行星：`SCENE #60`（`planet_01`）取 ao 帧世界点，`SCENE #61`（`ob20A.mox`）取
///   `Tex=ob20A_0.dds`（`fmt_x::decode_dds`，严格格式）与 `#4/#5`=5000×5000；
/// * 光斑：`SCENE #58`（`frea_01`）取 ao 帧世界点，`SCENE #55`（`ob60A.tbl`）的
///   `[Flare] Model` → `ob60A.mox` 取 `Tex=ob60A.bmp`（`fmt_x::decode_bmp`）与
///   `#4/#5`=60000×30000；整张 64×64 BMP 作为一张加法混合光斑（不是原版 CFlare 的多组
///   sub-flare / 强度扰动 / 动画）。
///
/// 任何一环失败（读不到 / 解析错 / 解码错 / 帧不存在）都只记一条 `[太空元素] … 禁用` warning
/// 并跳过受影响元素，不 panic；ao 帧文件本身不可用则两类都禁用。`out` 顺序 = 绘制顺序
/// （先行星，后光斑）。
fn load_space_elements<R: Fn(&str) -> Result<Vec<u8>, String>>(
    stage: &fmt_slg::StageTable,
    read: &R,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    out: &mut Vec<SpaceElement>,
) {
    let scene_str = |key: u32, default: &str| -> String {
        stage
            .value("SCENE", key)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
            .unwrap_or_else(|| default.to_owned())
    };
    let ao_x = scene_str(51, "ao01_1_1.x");
    let frames = match read(&ao_x).and_then(|b| frames_from_bytes(&b, &ao_x)) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!(
                "[太空元素] {ao_x} 的 ao 帧不可用，禁用 frea 光斑与行星：{e}"
            ));
            return;
        }
    };
    let frame_point = |frame_name: &str| -> Result<[f32; 3], String> {
        let m = frames
            .get(&frame_name.to_ascii_uppercase())
            .ok_or_else(|| format!("{ao_x} 没有帧 {frame_name}"))?;
        // 行主序世界矩阵的平移在 rows[3][0..3] = m[12..15]（等价 transform_point([0,0,0])）。
        let p = [m[12], m[13], m[14]];
        if !p.iter().all(|v| v.is_finite()) {
            return Err(format!("{ao_x} 的帧 {frame_name} 平移不是有限数：{p:?}"));
        }
        Ok(p)
    };

    // ---- 行星公告板（先入列 → 先画；普通 alpha） ----
    let planet_frame = scene_str(60, "planet_01");
    let planet_mox = scene_str(61, "ob20A.mox");
    let planet = (|| -> Result<(fmt_image::Surface, [f32; 2], [f32; 3]), String> {
        let world_point = frame_point(&planet_frame)?;
        let (tex, size) = billboard_mox_info(read, &planet_mox)?;
        let raw = read(&tex).map_err(|e| format!("读不到 {tex}：{e}"))?;
        let surface = fmt_x::decode_dds(&raw).map_err(|e| format!("解码 {tex} 失败：{e}"))?;
        Ok((surface, size, world_point))
    })();
    match planet {
        Ok((surface, size, world_point)) => {
            let key = SPACE_PLANET_KEY.to_owned();
            textures.insert(key.clone(), surface);
            out.push(SpaceElement {
                kind: SpaceKind::Planet,
                texture_key: key,
                world_point,
                world_size: size,
            });
        }
        Err(e) => warnings.push(format!("[太空元素] planet_01 行星公告板禁用：{e}")),
    }

    // ---- CFlare 光斑（后入列 → 后画，压在行星上；加法混合） ----
    let flare_frame = scene_str(58, "frea_01");
    let flare_table = scene_str(55, "ob60A.tbl");
    let flare = (|| -> Result<(fmt_image::Surface, [f32; 2], [f32; 3]), String> {
        let world_point = frame_point(&flare_frame)?;
        let tbl_bytes = read(&flare_table).map_err(|e| format!("读不到 {flare_table}：{e}"))?;
        let tbl = fmt_tbl::Iidx::parse(&tbl_bytes)
            .map_err(|e| format!("解析 {flare_table} 失败：{e}"))?;
        let mox_name = tbl
            .get_str("Flare", "Model")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{flare_table} 没有 [Flare] Model"))?;
        let (tex, size) = billboard_mox_info(read, &mox_name)?;
        let raw = read(&tex).map_err(|e| format!("读不到 {tex}：{e}"))?;
        let bmp = fmt_x::decode_bmp(&raw).map_err(|e| format!("解码 {tex} 失败：{e}"))?;
        let surface = fmt_image::Surface {
            width: bmp.width,
            height: bmp.height,
            pixels: bmp.pixels,
        };
        Ok((surface, size, world_point))
    })();
    match flare {
        Ok((surface, size, world_point)) => {
            let key = SPACE_FLARE_KEY.to_owned();
            textures.insert(key.clone(), surface);
            out.push(SpaceElement {
                kind: SpaceKind::Flare,
                texture_key: key,
                world_point,
                world_size: size,
            });
        }
        Err(e) => warnings.push(format!("[太空元素] frea_01 CFlare 光斑禁用：{e}")),
    }
}

/// 把世界点用与 `Renderer` 3D 管线**完全相同**的 `view · projection(logical_w/logical_h)`
/// 投影到逻辑坐标（`renderer3d.rs::prepare` 的同一公式）。
///
/// 行向量约定：`clip = [p,1] · view · projection`；`clip.w>0` 才在相机前方。
/// `ndc_y` 向上（D3D），屏幕 `screen_y = (0.5 − ndc_y/2)·H`（y 向下，**不要反**）。
/// `w<=0`、非有限数返回 `None`。
fn project_world_point(camera: &Camera3d, point: [f32; 3], logical: (u32, u32)) -> Option<ProjectedPoint> {
    let lw = logical.0.max(1) as f32;
    let lh = logical.1.max(1) as f32;
    let view_proj = camera.view.mul(&camera.projection(lw / lh));
    let clip = view_proj.transform_vec4([point[0], point[1], point[2], 1.0]);
    if !clip.iter().all(|v| v.is_finite()) || clip[3] <= 0.0 {
        return None;
    }
    let inv_w = 1.0 / clip[3];
    let ndc_x = clip[0] * inv_w;
    let ndc_y = clip[1] * inv_w;
    let ndc_z = clip[2] * inv_w;
    Some(ProjectedPoint {
        ndc_x,
        ndc_y,
        ndc_z,
        depth: clip[3],
        screen_x: (ndc_x * 0.5 + 0.5) * lw,
        screen_y: (0.5 - ndc_y * 0.5) * lh,
    })
}

/// docs/247：MU201（UN2107）槽0 的可转动炮塔节点名（真实骨架 `ou36A_frame.x`）。
///
/// 探针实测层级：`SCENE_ROOT → ou36_Root_01 → ou36_body → ou36_Turret_01 →
/// {ou36_cannon_1（槽0 炮管网格）, muzzle01_1/2/3（无网格）}`。`ou36_Turret_01` 的局部
/// `FrameTransformMatrix` 是单位旋转 + 平移 `(0,12.30,126.2154)`，所以绕它自身 +Y/+X 转
/// 就等于绕模型 +Y/+X 转（枢轴 = 该帧的世界平移）。
const TURRET_NODE: &str = "ou36_Turret_01";

/// 从 mesh `.x` + 骨架 `.x` 里找出「`node` 子树里有哪些 part」及其枢轴（docs/247）。
///
/// 返回 `None` = 该模型没有 `node` 这个帧（或它下面没有网格）→ 调用方不建立覆盖。
/// 这个函数**只读**：`fmt_x::extract_animated_mesh` 给的 `part_frames` 与
/// `load_static_x_with_skeleton` 内部用的映射同源（同一份 `parse_xof` + 同一套 walk 顺序），
/// 因此下标与最终 `parts` 一一对应。
fn turret_subtree(
    mesh_bytes: &[u8],
    skeleton_bytes: &[u8],
    node: &str,
) -> Result<Option<ModelTurret>, String> {
    let skeleton = fmt_x::parse_xof(skeleton_bytes).map_err(|e| format!("解析骨架失败：{e}"))?;
    let worlds = fmt_x::extract_frame_worlds(&skeleton)
        .map_err(|e| format!("提取骨架帧矩阵失败：{e}"))?;
    let Some(pivot) = worlds
        .iter()
        .find(|w| w.name.as_deref().map(str::trim) == Some(node))
        .map(|w| [w.matrix[12], w.matrix[13], w.matrix[14]])
    else {
        return Ok(None);
    };
    // 该帧子树里的所有 Frame 名（含自身）。网格 part 的 Frame 直接是其中一员即算「在炮塔上」。
    let mut subtree: Vec<String> = Vec::new();
    collect_subtree_names(&skeleton.nodes, node, &mut subtree, false);
    if subtree.is_empty() {
        return Ok(None);
    }
    let mesh_file = fmt_x::parse_xof(mesh_bytes).map_err(|e| format!("解析 mesh 失败：{e}"))?;
    let animated = fmt_x::extract_animated_mesh(&mesh_file)
        .map_err(|e| format!("提取 mesh part→Frame 失败：{e}"))?;
    let flags: Vec<bool> = animated
        .part_frames
        .iter()
        .map(|f| {
            let f = f.trim();
            !f.is_empty() && subtree.iter().any(|n| n == f)
        })
        .collect();
    if !flags.iter().any(|&b| b) {
        return Ok(None);
    }
    Ok(Some(ModelTurret { pivot, parts: flags }))
}

/// 收集 `Frame` 节点 `target` 自身及其所有后代 `Frame` 的名字（深度优先；未命中时递归子节点）。
fn collect_subtree_names(nodes: &[fmt_x::XNode], target: &str, out: &mut Vec<String>, inside: bool) {
    for n in nodes {
        let mut now_inside = inside;
        if n.kind == "Frame" {
            let name = n.name.as_deref().map(str::trim).unwrap_or("");
            if inside {
                if !name.is_empty() {
                    out.push(name.to_owned());
                }
            } else if name == target {
                out.push(name.to_owned());
                now_inside = true;
            }
        }
        collect_subtree_names(&n.children, target, out, now_inside);
    }
}

fn load_model(
    assets: &Assets,
    mox_name: &str,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    effect: bool,
) -> Result<ModelCpu, String> {
    let mox_bytes = assets.read_path(mox_name).map_err(|e| format!("读不到 {mox_name}：{e}"))?;
    let mox = fmt_x::parse_mox(&mox_bytes).map_err(|e| format!("解析 {mox_name} 失败：{e}"))?;
    let mesh_file = mox
        .mesh_names
        .first()
        .ok_or_else(|| format!("{mox_name} 没有 [Mesh] 项"))?
        .clone();
    let x_bytes = assets.read_path(&mesh_file).map_err(|e| format!("读不到 {mesh_file}：{e}"))?;
    let mut skeleton_used: Option<String> = None;
    let xm = if effect {
        // 真实 CEffect `.x` 的 FrameTransformMatrix 可能是全零占位（见 fmt_x::load_static_x_effect）。
        fmt_x::load_static_x_effect(&x_bytes)
            .map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?
    } else {
        // docs/228：真实单位 mox 的 `[Mesh] #Frame` 指向 `*_frame.x` 骨架；mesh `.x` 里的子网格
        // Frame 往往只是单位阵（炮塔/激光器靠骨架父 Frame 的平移+旋转定位，如 ou05A 的
        // ou05_laser_1/2 在 ou05_Turret_05/06 下、ou17A/ou36A/ou22A 的 cannon 在 Turret 下）。
        // 原版 Iks3DGrp sub_1000FFF0 先加载 #Frame 建骨架，再把 mesh `.x` 挂到同名 Frame 上；
        // 这里按骨架世界矩阵摆放局部几何。骨架缺失/解析失败/有 part 的 Frame 不在骨架里 →
        // 记 warning 并回退旧 `load_static_x`（只烘焙 mesh `.x` 自己的 Frame 矩阵）。
        if let Some(frame_file) = mox
            .frame_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
        {
            match assets.read_path(frame_file).map_err(|e| format!("读不到 {frame_file}：{e}")).and_then(
                |frame_bytes| {
                    fmt_x::load_static_x_with_skeleton(&x_bytes, &frame_bytes)
                        .map_err(|e| format!("{mesh_file} 按 {frame_file} 骨架摆放失败：{e}"))
                },
            ) {
                Ok(m) => {
                    skeleton_used = Some(frame_file.to_owned());
                    m
                }
                Err(e) => {
                    warnings.push(format!("{e}；回退 {mesh_file} 自身的 Frame 矩阵（静态）"));
                    fmt_x::load_static_x(&x_bytes)
                        .map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?
                }
            }
        } else {
            fmt_x::load_static_x(&x_bytes).map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?
        }
    };
    // docs/247：识别该模型里的「可转动炮塔子树」（仅 MU201 的 ou36A 命中；其余模型 None →
    // 一个字节的绘制都不变）。必须在 `xm.parts` 被消费前算，且失败只记 warning、绝不改几何。
    let turret = if effect {
        None
    } else {
        skeleton_used.as_deref().and_then(|frame_file| {
            match assets.read_path(frame_file) {
                Ok(frame_bytes) => match turret_subtree(&x_bytes, &frame_bytes, TURRET_NODE) {
                    Ok(t) => t,
                    Err(e) => {
                        warnings.push(format!("{mesh_file} 炮塔子树识别失败（不做转向覆盖）：{e}"));
                        None
                    }
                },
                Err(e) => {
                    warnings.push(format!(
                        "读不到 {frame_file}（炮塔子树识别跳过，不做转向覆盖）：{e}"
                    ));
                    None
                }
            }
        })
    };
    let mut parts = Vec::new();
    let mut turret_flags: Vec<bool> = Vec::new();
    for (pi, part) in xm.parts.into_iter().enumerate() {
        if part.positions.is_empty() || part.indices.is_empty() {
            continue;
        }
        let n = part.positions.len();
        if part.normals.len() != n || part.uvs.len() != n {
            return Err(format!("{mesh_file}[{pi}] 顶点/法线/UV 数量不一致"));
        }
        let vertices: Vec<MeshVertex> = (0..n)
            .map(|i| MeshVertex::new(part.positions[i], part.normals[i], part.uvs[i]))
            .collect();
        let texture_key = if let Some(tex) = &part.texture {
            let key = tex.trim().to_ascii_lowercase();
            if !textures.contains_key(&key) {
                match assets
                    .read_path(tex)
                    .map_err(|e| e.to_string())
                    .and_then(|raw| fmt_x::decode_bmp(&raw).map_err(|e| e.to_string()))
                {
                    Ok(bmp) => {
                        textures.insert(
                            key.clone(),
                            fmt_image::Surface {
                                width: bmp.width,
                                height: bmp.height,
                                pixels: bmp.pixels,
                            },
                        );
                    }
                    Err(e) => {
                        warnings.push(format!("{mesh_file}[{pi}] 贴图 {tex} 不可用（回退无贴图）：{e}"));
                    }
                }
            }
            if textures.contains_key(&key) {
                Some(key)
            } else {
                None
            }
        } else {
            None
        };
        parts.push(PartCpu {
            vertices,
            indices: part.indices,
            material: Material3d {
                diffuse: part.material.diffuse,
                emissive: part.material.emissive,
                specular: part.material.specular,
                ambient: [1.0, 1.0, 1.0],
                shininess: part.material.power,
                lighting: !effect && mox.description.light != 0,
                additive: effect,
            },
            texture_key,
        });
        // 与「实际 push 的 part」对齐（空 part 被 continue 跳过，不能直接用 pi）。
        if let Some(t) = &turret {
            turret_flags.push(t.parts.get(pi).copied().unwrap_or(false));
        }
    }
    if parts.is_empty() {
        return Err(format!("{mox_name} 的 LOD0 {mesh_file} 没有可绘制 part"));
    }
    Ok(ModelCpu {
        parts,
        motion: None,
        skeleton: skeleton_used,
        // 一个可转 part 都没有 → 视为无炮塔节点（draw 走旧路径，绝不空转矩阵）。
        turret: turret.map(|t| ModelTurret { pivot: t.pivot, parts: turret_flags }),
    })
}

/// docs/238：加载 WE202 真实弹体 `oe403A.mox` → 合并后的 `ModelCpu`（只读；不改任何 crates/fmt-x）。
///
/// 结构（只读核验见 docs/238 §2）：`[Mesh] Num=4` → `oe403A_0.x / _1.x / _2.x / _3.x`。按既有
/// 结论 docs/181 §2.1 / docs/180（`[Mesh] #0..#N` = 同一模型的 LOD 档，不是应叠加的部件），**只取
/// LOD0 = `oe403A_0.x`**（最高细节：2 part / 672 展开顶点 / 224 三角 / 贴图 `oe403U00.bmp` 128²）；
/// `_1/_2` 为 LOD1/2（336/114 顶点细节件 + 不同贴图）不叠加，`_3.x` 是 16B 空 xof 头（空 LOD3）。
/// `[Mesh] #Frame = oe403A_frame.x`：`fmt_x::load_static_x_with_skeleton` 先读骨架命名 Frame 世界
/// 矩阵（`oe403`，平移 z=+9.9），再把 LOD0 局部几何挂到同名 Frame；骨架失败才回退该 mesh 自身的
/// 静态 Frame 矩阵并记 warning。真实 BMP（`oe403U00.bmp`）经 `fmt_x::decode_bmp` 解码为 RGBA8
/// （24bpp → alpha=255）缓存进 `textures`。材质：`lighting = [Description] Light != 0`（真实=1）、
/// `additive = false`（普通不透明受光管线，**不是**黑底发光加法 FX）。
fn load_we202_missile_model(
    assets: &Assets,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
) -> Result<ModelCpu, String> {
    let mox_bytes = assets
        .read_path(WE202_MISSILE_MOX)
        .map_err(|e| format!("读不到 {WE202_MISSILE_MOX}：{e}"))?;
    let mox = fmt_x::parse_mox(&mox_bytes).map_err(|e| format!("解析 {WE202_MISSILE_MOX} 失败：{e}"))?;
    if mox.mesh_names.is_empty() {
        return Err(format!("{WE202_MISSILE_MOX} 的 [Mesh] 没有网格文件名（不是 3D 弹体模型）"));
    }
    let frame_bytes = match mox
        .frame_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
    {
        Some(frame_file) => match assets.read_path(frame_file) {
            Ok(b) => Some((frame_file.to_owned(), b)),
            Err(e) => {
                warnings.push(format!(
                    "[SLG-WE202-MESH] 骨架 {frame_file} 读不到（各 mesh 回退自身静态 Frame 矩阵）：{e}"
                ));
                None
            }
        },
        None => None,
    };
    let lighting = mox.description.light != 0;
    let mut parts: Vec<PartCpu> = Vec::new();
    let mut skeleton_used: Option<String> = None;
    // docs/181 §2.1 / docs/180：`[Mesh] #0..#N` 是同一模型的 LOD 档（_0 最高细节 → _N 最低），
    // **不是**应叠加的部件；本实现只画 LOD0（跟拍近景用最高细节；原版 LOD 距离阈值未实现）。
    for mesh_file in mox.mesh_names.iter().take(1) {
        let mesh_name = mesh_file.trim();
        let x_bytes = match assets.read_path(mesh_name) {
            Ok(b) => b,
            Err(e) => {
                warnings.push(format!("[SLG-WE202-MESH] {mesh_name} 读不到（跳过该 mesh）：{e}"));
                continue;
            }
        };
        let xm = match frame_bytes.as_ref() {
            Some((frame_file, fb)) => match fmt_x::load_static_x_with_skeleton(&x_bytes, fb) {
                Ok(m) => {
                    skeleton_used.get_or_insert_with(|| frame_file.clone());
                    m
                }
                Err(e) => {
                    warnings.push(format!(
                        "[SLG-WE202-MESH] {mesh_name} 按骨架 {frame_file} 摆放失败（回退静态）：{e}"
                    ));
                    fmt_x::load_static_x(&x_bytes).map_err(|e| format!("解析 {mesh_name} 失败：{e}"))?
                }
            },
            None => fmt_x::load_static_x(&x_bytes).map_err(|e| format!("解析 {mesh_name} 失败：{e}"))?,
        };
        for (pi, part) in xm.parts.into_iter().enumerate() {
            if part.positions.is_empty() || part.indices.is_empty() {
                continue;
            }
            let n = part.positions.len();
            if part.normals.len() != n || part.uvs.len() != n {
                return Err(format!("{mesh_name}[{pi}] 顶点/法线/UV 数量不一致"));
            }
            let vertices: Vec<MeshVertex> = (0..n)
                .map(|i| MeshVertex::new(part.positions[i], part.normals[i], part.uvs[i]))
                .collect();
            let texture_key = if let Some(tex) = &part.texture {
                let key = tex.trim().to_ascii_lowercase();
                if !textures.contains_key(&key) {
                    match assets
                        .read_path(tex)
                        .map_err(|e| e.to_string())
                        .and_then(|raw| fmt_x::decode_bmp(&raw).map_err(|e| e.to_string()))
                    {
                        Ok(bmp) => {
                            textures.insert(
                                key.clone(),
                                fmt_image::Surface {
                                    width: bmp.width,
                                    height: bmp.height,
                                    pixels: bmp.pixels,
                                },
                            );
                        }
                        Err(e) => {
                            warnings.push(format!(
                                "[SLG-WE202-MESH] {mesh_name}[{pi}] 贴图 {tex} 不可用：{e}"
                            ));
                        }
                    }
                }
                if textures.contains_key(&key) {
                    Some(key)
                } else {
                    None
                }
            } else {
                None
            };
            parts.push(PartCpu {
                vertices,
                indices: part.indices,
                material: Material3d {
                    diffuse: part.material.diffuse,
                    emissive: part.material.emissive,
                    specular: part.material.specular,
                    ambient: [1.0, 1.0, 1.0],
                    shininess: part.material.power,
                    lighting,
                    additive: false,
                },
                texture_key,
            });
        }
    }
    if parts.is_empty() {
        return Err(format!(
            "{WE202_MISSILE_MOX} 的 {} 个 [Mesh] 都没有可绘制 part",
            mox.mesh_names.len()
        ));
    }
    Ok(ModelCpu {
        parts,
        motion: None,
        skeleton: skeleton_used,
        turret: None,
    })
}

/// docs/238：把真实弹体模型追加到 `fx_models` 末尾（旧 0..30 下标/旧绘制严格不动）；返回
/// (模型下标, 说明文本)。失败只记 warning 并返回 None（不画弹体、不伪造几何）。
fn load_we202_missile_layer(
    assets: &Assets,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
) -> (Option<usize>, String) {
    match load_we202_missile_model(assets, textures, warnings) {
        Ok(m) => {
            let n_parts = m.parts.len();
            let verts: usize = m.parts.iter().map(|p| p.vertices.len()).sum();
            let tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
            let mut texs: Vec<String> = Vec::new();
            for p in &m.parts {
                if let Some(k) = &p.texture_key {
                    if !texs.contains(k) {
                        texs.push(k.clone());
                    }
                }
            }
            let additive_parts = m.parts.iter().filter(|p| p.material.additive).count();
            let lit_parts = m.parts.iter().filter(|p| p.material.lighting).count();
            let idx = fx_models.len();
            fx_models.push(m);
            let note = format!(
                "WE202 真实弹体 {WE202_MISSILE_MOX}（fx_models[{idx}]，追加在旧 {} 个之后、旧下标不变；[Mesh] Num=4 → oe403A_0..3.x 为同一模型的 LOD0..3，按 docs/181 §2.1 只画 LOD0=oe403A_0.x（_1/_2 为 LOD1/2 不叠加；_3 为 16B 空头）；[Mesh] #Frame=oe403A_frame.x 骨架（oe403 世界平移 z=+9.9；oe403_nozzle_01 z=−7.1925 为喷口命名帧，本次不画尾焰）；LOD0：{n_parts} parts / {verts} 展开顶点 / {tris} 三角；真实 BMP 贴图 {texs:?}（24bpp→RGBA8 alpha=255）；lighting={lit_parts}/{n_parts} additive={additive_parts}/{n_parts} → 普通不透明受光管线；真实尺度 base_scale=1.0，不改世界尺度；仅 debug m2heavy 对活动 We202Missile 绘制，位置=真实 pos、+Z→真实 dir）",
                idx
            );
            (Some(idx), note)
        }
        Err(e) => (
            None,
            format!("WE202 真实弹体未加载（不绘制弹体、不伪造）：{e}"),
        ),
    }
}

/// 为刚加载的 FX 静态模型绑定真实 motion（docs/223）：读 `<mox 名>_motion_0.x` →
/// `parse_motion_x` → `AnimationSet`；并用 `fmt_x::load_static_x_animated` 重新提取**Frame 局部**
/// 几何（±160 quad；所有 Frame 矩阵重置为单位阵），逐 part 按 `part_frames[p]` 绑定同 `Ref` 名的
/// `Animation`。任一环节失败只记 warning 并返回 false（保持静态回退，不崩、不改已有 parts）。
fn attach_fx_motion(
    assets: &Assets,
    mox_name: &str,
    x_bytes: &[u8],
    model: &mut ModelCpu,
    warnings: &mut Vec<String>,
) -> bool {
    let stem = mox_name
        .strip_suffix(".mox")
        .or_else(|| mox_name.strip_suffix(".MOX"))
        .unwrap_or(mox_name);
    let motion_name = format!("{stem}_motion_0.x");
    let bytes = match assets.read_path(&motion_name) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 缺 motion 资源 {motion_name}（回退静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    let file = match fmt_x::parse_motion_x(&bytes) {
        Ok(f) => f,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {motion_name} 解析失败（{mox_name} 回退静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    let Some(set) = file.first_set() else {
        warnings.push(format!(
            "[M2 特效] {motion_name} 没有 AnimationSet（{mox_name} 回退静态首帧网格）"
        ));
        return false;
    };
    let animated = match fmt_x::load_static_x_animated(x_bytes) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 局部网格提取失败（回退静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    if animated.mesh.parts.len() != model.parts.len() {
        warnings.push(format!(
            "[M2 特效] {motion_name}：局部网格 part 数 {} ≠ 静态 part 数 {}（{mox_name} 回退静态首帧网格）",
            animated.mesh.parts.len(),
            model.parts.len()
        ));
        return false;
    }
    // 先完整校验并把动画按 part 顺序排好，任何一处绑不上就整体回退（不留下半改状态）。
    let mut animations: Vec<fmt_x::MotionAnimation> = Vec::with_capacity(model.parts.len());
    for (pi, part) in animated.mesh.parts.iter().enumerate() {
        let frame = &animated.part_frames[pi];
        let Some(anim) = set.animation_for_frame(frame) else {
            warnings.push(format!(
                "[M2 特效] {motion_name}：Frame {frame}（part {pi}）没有对应 Animation（{mox_name} 回退静态首帧网格）"
            ));
            return false;
        };
        let n = part.positions.len();
        if n == 0 || part.indices.is_empty() || part.normals.len() != n || part.uvs.len() != n {
            warnings.push(format!(
                "[M2 特效] {motion_name}：Frame {frame}（part {pi}）局部网格为空/属性数不一致（{mox_name} 回退静态首帧网格）"
            ));
            return false;
        }
        animations.push(anim.clone());
    }
    // 局部几何替换静态烘焙几何；材质/贴图沿用静态加载结果（同一 Mesh 同一材质顺序）。
    for (pi, part) in animated.mesh.parts.into_iter().enumerate() {
        let vertices: Vec<MeshVertex> = (0..part.positions.len())
            .map(|i| MeshVertex::new(part.positions[i], part.normals[i], part.uvs[i]))
            .collect();
        model.parts[pi].vertices = vertices;
        model.parts[pi].indices = part.indices;
    }
    let peak_scale = set.peak_scale();
    model.motion = Some(ModelMotion {
        animations,
        duration: set.duration(),
        peak_scale,
    });
    true
}

/// 读取 CEffect `.mox` 对应的 `.x` 字节并尝试绑定 motion（`attach_fx_motion`；失败只 warning）。
fn bind_fx_motion(
    assets: &Assets,
    mox_name: &str,
    model: &mut ModelCpu,
    warnings: &mut Vec<String>,
) -> bool {
    let mox_bytes = match assets.read_path(mox_name) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 读不到（motion 绑定跳过，保持静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    let mox = match fmt_x::parse_mox(&mox_bytes) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 解析失败（motion 绑定跳过，保持静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    let Some(mesh_file) = mox.mesh_names.first() else {
        warnings.push(format!(
            "[M2 特效] {mox_name} 没有 [Mesh] 项（motion 绑定跳过，保持静态首帧网格）"
        ));
        return false;
    };
    let x_bytes = match assets.read_path(mesh_file) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 读不到 {mesh_file}（motion 绑定跳过，保持静态首帧网格）：{e}"
            ));
            return false;
        }
    };
    attach_fx_motion(assets, mox_name, &x_bytes, model, warnings)
}

/// 加载一个真实 CEffect `.mox` 到独立 `fx_models`；失败只记 warning 并返回 `None`。
/// docs/223：加载静态网格（回退基线）后尝试绑定同名 `<mox 名>_motion_0.x` 真实关键帧；
/// 成功时 parts 换成 Frame 局部几何 + `ModelMotion`，失败保持静态首帧网格并 warning。
/// 成功时把摘要（part/顶点/三角/贴图/motion）压进 `fx_loaded` 供 info 明示真实资源。
fn load_fx_model(
    assets: &Assets,
    mox_name: &str,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> Option<usize> {
    match load_model(assets, mox_name, textures, warnings, true) {
        Ok(mut m) => {
            let _ = bind_fx_motion(assets, mox_name, &mut m, warnings);
            let parts = m.parts.len();
            let verts: usize = m.parts.iter().map(|p| p.vertices.len()).sum();
            let tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
            let tex: Vec<String> = m
                .parts
                .iter()
                .filter_map(|p| p.texture_key.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let motion_note = match &m.motion {
                Some(mo) => {
                    let stem = mox_name
                        .strip_suffix(".mox")
                        .or_else(|| mox_name.strip_suffix(".MOX"))
                        .unwrap_or(mox_name);
                    format!(
                        "；motion {stem}_motion_0.x {} Animation（{} keys/帧, {:.3}s, 峰值scale×{:.2}）",
                        mo.animations.len(),
                        mo.animations.first().map(|a| a.scale.len()).unwrap_or(0),
                        mo.duration(),
                        mo.peak_scalar()
                    )
                }
                None => "；motion 未绑定（静态首帧回退）".to_owned(),
            };
            let i = fx_models.len();
            fx_models.push(m);
            fx_loaded.push(format!(
                "{mox_name}（{} part / {} 展开顶点 / {} 三角 / 贴图 {}{}）",
                parts,
                verts,
                tris,
                tex.join("+"),
                motion_note
            ));
            Some(i)
        }
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 真实 CEffect 静态网格不可用，对应特效跳过：{e}"
            ));
            None
        }
    }
}

/// docs/226：真实贴图上一格 UV 是否**整格纯黑**（RGB 全 0；alpha 恒 255 不算）。
/// UV 是归一化 top-down `[u0,v0,u1,v1]`；真实 `oe050U00.bmp` 的帧 15（cell 3,3 = 0.75..1.0）
/// 整格纯黑 → true。加法混合下纯黑贡献 0，可跳过该帧（无黑块、无谓 draw）。
fn fx_atlas_cell_is_black(surf: &fmt_image::Surface, uv: [f32; 4]) -> bool {
    let [u0, v0, u1, v1] = uv;
    if !(u0.is_finite() && v0.is_finite() && u1.is_finite() && v1.is_finite()) {
        return false;
    }
    let w = surf.width as f32;
    let h = surf.height as f32;
    if !(w > 0.0 && h > 0.0) || surf.pixels.len() < (surf.width as usize) * (surf.height as usize) * 4 {
        return false;
    }
    let clamp_x = |v: f32| v.max(0.0).min(w) as u32;
    let clamp_y = |v: f32| v.max(0.0).min(h) as u32;
    let x0 = clamp_x(u0.min(u1) * w);
    let x1 = clamp_x(u0.max(u1) * w);
    let y0 = clamp_y(v0.min(v1) * h);
    let y1 = clamp_y(v0.max(v1) * h);
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    for y in y0..y1 {
        for x in x0..x1 {
            let o = ((y as usize) * (surf.width as usize) + x as usize) * 4;
            if surf.pixels[o] != 0 || surf.pixels[o + 1] != 0 || surf.pixels[o + 2] != 0 {
                return false;
            }
        }
    }
    true
}

/// docs/226：把真实 `oe050A03.mox` 的粒子图集（16 帧 4×4 UV/150×150/0.064s + `oe050U00.bmp`）
/// 建成 16 个单 quad 模型，并用真实 `[Emitter]`/`[Particle]` type0 字段返回多粒子发射器近似数据。
/// 任何一步失败只记 warning 并返回 None（A01/A02 真实网格层仍可照常播放，不会留下半改状态）。
fn load_kill_fireball(
    assets: &Assets,
    mox_name: &str,
    stage: &FxHitStage,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> Option<FxKillFireball> {
    let mox_bytes = match assets.read_path(mox_name) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 粒子图集读取失败，击毁 A03 层跳过：{e}"));
            return None;
        }
    };
    let mox = match fmt_x::parse_mox(&mox_bytes) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 粒子图集解析失败，击毁 A03 层跳过：{e}"));
            return None;
        }
    };
    let Some(atlas) = mox.particle_atlas.as_ref() else {
        warnings.push(format!(
            "[M2 特效] {mox_name} 没有符合实测布局的粒子图集（[Anim_0] Num + [Mesh] Tex 16 帧），击毁 A03 层跳过"
        ));
        return None;
    };
    let Some(emitter) = atlas.emitter.clone() else {
        warnings.push(format!(
            "[M2 特效] {mox_name} 的 [Emitter] 不是已实测的 type0 布局（Num=1/type0/单模板/#0..#13），击毁 A03 粒子层跳过"
        ));
        return None;
    };
    let Some(particle) = atlas.particle.clone() else {
        warnings.push(format!(
            "[M2 特效] {mox_name} 的 [Particle] 不是已实测的 type0 布局（Num=1/type0/Anim_0/#0..#14），击毁 A03 粒子层跳过"
        ));
        return None;
    };
    let key = atlas.texture.trim().to_ascii_lowercase();
    if !textures.contains_key(&key) {
        let decoded = assets
            .read_path(&atlas.texture)
            .map_err(|e| e.to_string())
            .and_then(|raw| fmt_x::decode_bmp(&raw).map_err(|e| e.to_string()));
        match decoded {
            Ok(bmp) => {
                textures.insert(
                    key.clone(),
                    fmt_image::Surface {
                        width: bmp.width,
                        height: bmp.height,
                        pixels: bmp.pixels,
                    },
                );
            }
            Err(e) => {
                warnings.push(format!(
                    "[M2 特效] {mox_name} 粒子图集贴图 {} 不可用，击毁 A03 层跳过：{e}",
                    atlas.texture
                ));
                return None;
            }
        }
    }
    // 真实 A03 动力学字段全 0（静止粒子）；本近似只实现这一形态。若别的资产非 0，如实 warning。
    let static_only = emitter.translation_jitter == [0.0; 3]
        && !emitter.local_space
        && emitter.secondary_length_random == 0.0
        && emitter.secondary_length_base == 0.0
        && particle.scale_jitter == [0.0; 3]
        && particle.scale_speed == [0.0; 3]
        && particle.speed_base == 0.0
        && particle.speed_random == 0.0
        && particle.spin_base == 0.0
        && particle.spin_random == 0.0
        && particle.angle_base_deg == [0.0; 3]
        && particle.angle_random_deg == [0.0; 3]
        && particle.hold_jitter == 0.0
        && particle.fade_out_jitter == 0.0;
    if !static_only {
        warnings.push(format!(
            "[M2 特效] {mox_name} 粒子动力学字段非 0（速度/自旋/缩放/第二向量/局部空间/时长抖动之一），当前近似只实现 A03 式静止粒子，忽略这些动力学"
        ));
    }
    let frame_black: Vec<bool> = match textures.get(&key) {
        Some(surf) => atlas
            .frames
            .iter()
            .map(|fr| fx_atlas_cell_is_black(surf, fr.uv))
            .collect(),
        None => {
            warnings.push(format!(
                "[M2 特效] {mox_name} 粒子图集贴图 {} 解码后缺失，击毁 A03 层跳过",
                atlas.texture
            ));
            return None;
        }
    };
    let mut frame_models = Vec::with_capacity(atlas.frames.len());
    let mut frame_durations = Vec::with_capacity(atlas.frames.len());
    for (fi, fr) in atlas.frames.iter().enumerate() {
        let hw = fr.size[0] * 0.5;
        let hh = fr.size[1] * 0.5;
        let [u0, v0, u1, v1] = fr.uv;
        if !(hw.is_finite() && hh.is_finite() && hw > 0.0 && hh > 0.0) || !(fr.duration > 0.0) {
            warnings.push(format!("[M2 特效] {mox_name} 图集帧 {fi} 尺寸/时长非法，击毁 A03 层跳过"));
            return None;
        }
        // 局部 XY 平面 quad，半边 = 真实图集帧名义宽高/2；UV 直接取真实 [Mesh] #(10*f)..#(10*f+3)。
        let vertices = vec![
            MeshVertex::new([-hw, hh, 0.0], [0.0, 0.0, 1.0], [u0, v0]),
            MeshVertex::new([hw, hh, 0.0], [0.0, 0.0, 1.0], [u1, v0]),
            MeshVertex::new([hw, -hh, 0.0], [0.0, 0.0, 1.0], [u1, v1]),
            MeshVertex::new([-hw, -hh, 0.0], [0.0, 0.0, 1.0], [u0, v1]),
        ];
        let part = PartCpu {
            vertices,
            indices: vec![0, 1, 2, 0, 2, 3],
            material: Material3d {
                diffuse: [1.0, 1.0, 1.0, 1.0],
                lighting: false,
                additive: true,
                ..Material3d::default()
            },
            texture_key: Some(key.clone()),
        };
        frame_models.push(fx_models.len());
        fx_models.push(ModelCpu {
            parts: vec![part],
            motion: None,
            skeleton: None,
            turret: None,
        });
        frame_durations.push(fr.duration);
    }
    let fb = FxKillFireball {
        stage: stage.clone(),
        frame_models,
        frame_durations,
        looped: atlas.looped,
        emitter: emitter.clone(),
        particle: particle.clone(),
        frame_black,
        display_scale: FX_KILL_PARTICLE_DISPLAY_SCALE,
    };
    let black_frames: Vec<usize> = fb
        .frame_black
        .iter()
        .enumerate()
        .filter_map(|(i, b)| b.then_some(i))
        .collect();
    let black_note = if black_frames.is_empty() {
        "无纯黑帧".to_owned()
    } else {
        format!(
            "整格纯黑帧 {:?} 跳过不画（加法混合贡献 0）",
            black_frames
        )
    };
    fx_loaded.push(format!(
        "{mox_name}（真实粒子发射器近似：[Emitter] type0 每 {:.3}s 发 1 个、球半径 rand×{:.0}+{:.0}、随机欧拉角 {:.0}°/{:.0}°；[Particle] type0 fade_in {:.2}/hold {:.2}/fade_out {:.2}s（寿命 {:.2}s）、初缩放抖动/缩放速度/速度/角度全 0 → 静止粒子；{} 帧图集来自 [Mesh] #0/#10/…，贴图 {} {}×{}，每帧 {:.3}s 共 {:.3}s，Loop={}；{}；固定种子 SplitMix64 随机点、每击毁 {} 粒子、稳态最多 8 个并发，quad×{:.1} = 300 全宽:偏移半径≤150 = 2:1 展示归一）",
        emitter.interval,
        emitter.radius_random,
        emitter.radius_base,
        emitter.euler_random_deg[0],
        emitter.euler_random_deg[1],
        particle.fade_in,
        particle.hold,
        particle.fade_out,
        fb.particle_lifetime(),
        fb.frame_models.len(),
        atlas.texture,
        textures.get(&key).map(|s| s.width).unwrap_or(0),
        textures.get(&key).map(|s| s.height).unwrap_or(0),
        fb.frame_durations.first().copied().unwrap_or(0.0),
        fb.atlas_duration(),
        if fb.looped { 1 } else { 0 },
        black_note,
        fb.emission_count(),
        fb.display_scale,
    ));
    Some(fb)
}

/// docs/224：读取真实 `oe050A.tbl`（Effects id 50 → A 套）并加载击毁二次爆炸层：
/// Effect0 `oe050A01.mox` / Effect1 `oe050A02.mox` 为真实 `.x` + `_motion_0.x`；
/// Effect2 `oe050A03.mox` 为真实粒子发射器（无 `.x`/motion）→ 固定种子静止多粒子近似。
/// 返回 `(表顺序槽位, 可选图集层)`；表读不到/解析失败→空 + warning（不影响既有命中连播）。
fn load_kill_fx(
    assets: &Assets,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> (Vec<FxHitSlot>, Option<FxKillFireball>) {
    let stages_result = assets
        .read_path(FX_KILL_TABLE)
        .map_err(|e| format!("读不到 {FX_KILL_TABLE}：{e}"))
        .and_then(|b| parse_fx_stages(&b, FX_KILL_TABLE));
    let stages: Vec<FxHitStage> = match stages_result {
        Ok((stages, notes)) => {
            warnings.extend(notes);
            stages
        }
        Err(e) => {
            warnings.push(format!(
                "[M2 特效] {e}；击毁二次爆炸（oe050A01..03）不播放，仅保留 oe521A 命中连播"
            ));
            return (Vec::new(), None);
        }
    };
    let mut slots = Vec::with_capacity(stages.len());
    let mut fireball: Option<FxKillFireball> = None;
    for stage in stages {
        // 先只看 mox 是否为粒子图集（A03）；是则不走静态 .x 加载器，避免用错误路径尝试 `_0.x`。
        let atlas_like = assets
            .read_path(&stage.mox)
            .ok()
            .and_then(|b| fmt_x::parse_mox(&b).ok())
            .and_then(|m| m.particle_atlas)
            .is_some();
        if atlas_like {
            if fireball.is_some() {
                warnings.push(format!(
                    "[M2 特效] {} 是第二个粒子图集段（仅支持一个 A03 图集层），该段跳过",
                    stage.mox
                ));
            } else {
                fireball = load_kill_fireball(
                    assets,
                    &stage.mox,
                    &stage,
                    fx_models,
                    textures,
                    warnings,
                    fx_loaded,
                );
            }
            // 无论图集是否成功，该段仍占真实表寿命（2.41s 总寿命含 A03 的 2.41）。
            slots.push(FxHitSlot {
                stage,
                model: None,
                base_scale: 1.0,
                motion: false,
            });
            continue;
        }
        let model = load_fx_model(
            assets,
            &stage.mox,
            fx_models,
            textures,
            warnings,
            fx_loaded,
        );
        let target_half = if stage.mox.eq_ignore_ascii_case("oe050A01.mox") {
            FX_KILL_FLASH_HALF_EXTENT
        } else {
            FX_KILL_FIRE_HALF_EXTENT
        };
        let (base_scale, motion) = match model {
            Some(i) => {
                let ext = model_max_extent(&fx_models[i]);
                match (ext, fx_models[i].motion.as_ref().map(|m| m.peak_scalar())) {
                    (Some(ext), Some(peak)) => (target_half / (ext * peak), true),
                    (Some(ext), None) => (target_half / ext, false),
                    (None, peak) => (0.5, peak.is_some()),
                }
            }
            None => (0.5, false),
        };
        slots.push(FxHitSlot {
            stage,
            model,
            base_scale,
            motion,
        });
    }
    (slots, fireball)
}

/// docs/233：真实 `EFSm2Nm.tbl` [EFFECT_Symbol2Number] `symbol → 编号`。
/// 纯查表（只读容器字节）；找不到/非编号 → Err（不猜编号）。
fn fx_effect_id_from_symbol(assets: &Assets, symbol: &str) -> Result<u32, String> {
    let bytes = assets
        .read_path(FX_EFFECT_SYMBOL_TABLE)
        .map_err(|e| format!("读不到 {FX_EFFECT_SYMBOL_TABLE}：{e}"))?;
    let iidx = fmt_tbl::Iidx::parse(&bytes)
        .map_err(|e| format!("解析 {FX_EFFECT_SYMBOL_TABLE} 失败：{e}"))?;
    let raw = iidx
        .get_str(FX_EFFECT_SYMBOL_SECTION, symbol)
        .ok_or_else(|| format!("{FX_EFFECT_SYMBOL_TABLE} [{FX_EFFECT_SYMBOL_SECTION}] 里没有 {symbol}"))?;
    raw.trim()
        .parse::<u32>()
        .map_err(|e| format!("{FX_EFFECT_SYMBOL_TABLE} {symbol}={raw:?} 不是编号：{e}"))
}

/// docs/233：真实 `EffectsA.tbl` [Effects] `编号 → oeNNN?.tbl 表名`（EffectsA #150=oe150A.tbl、
/// #80=oe080A.tbl）。`get_by_id_str` 按 ordinal `#id` 查，不是按行号顺序猜。
fn fx_effect_table_from_effects_a(assets: &Assets, id: u32) -> Result<String, String> {
    let bytes = assets
        .read_path(FX_EFFECTS_A_TABLE)
        .map_err(|e| format!("读不到 {FX_EFFECTS_A_TABLE}：{e}"))?;
    let iidx = fmt_tbl::Iidx::parse(&bytes)
        .map_err(|e| format!("解析 {FX_EFFECTS_A_TABLE} 失败：{e}"))?;
    let name = iidx
        .get_by_id_str(FX_EFFECTS_A_SECTION, id)
        .ok_or_else(|| format!("{FX_EFFECTS_A_TABLE} [{FX_EFFECTS_A_SECTION}] 缺 #{id}"))?
        .trim()
        .to_owned();
    if name.is_empty() {
        return Err(format!("{FX_EFFECTS_A_TABLE} #{id} 的表名为空"));
    }
    Ok(name)
}

/// 严格解析 `[Emitter]`/`[Particle]` type0 全字段（布局与 fmt-x 的 `oe050A03`
/// 解析一致：Emitter `#0..#13`、Particle `#0..#14`，向量字段为 `"x,y,z"`）。
/// `Num!=1`/type 非 0/任一字段缺失或非法 → `None`。仅默认关多粒子切片使用。
fn parse_hit_particle_emitter(iidx: &fmt_tbl::Iidx<'_>) -> Option<HitParticleEmitter> {
    fn f32_at(iidx: &fmt_tbl::Iidx<'_>, sec: &str, id: u32) -> Option<f32> {
        iidx.get_by_id_str(sec, id)?
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|x| x.is_finite())
    }
    fn u32_at(iidx: &fmt_tbl::Iidx<'_>, sec: &str, id: u32) -> Option<u32> {
        iidx.get_by_id_str(sec, id)?.trim().parse::<u32>().ok()
    }
    fn vec3_at(iidx: &fmt_tbl::Iidx<'_>, sec: &str, id: u32) -> Option<[f32; 3]> {
        let raw = iidx.get_by_id_str(sec, id)?;
        let mut parts = raw.split(',');
        let mut out = [0.0f32; 3];
        for slot in &mut out {
            *slot = parts.next()?.trim().parse::<f32>().ok().filter(|x| x.is_finite())?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(out)
    }
    if iidx.get_int("Emitter", "Num")? != 1 || iidx.get_int("Particle", "Num")? != 1 {
        return None;
    }
    let emitter = fmt_x::MoxParticleEmitterSpec {
        kind: u32_at(iidx, "Emitter", 0)?,
        particle_template: u32_at(iidx, "Emitter", 1)?,
        interval: f32_at(iidx, "Emitter", 2)?,
        frame: iidx.get_by_id_str("Emitter", 3)?,
        radius_random: f32_at(iidx, "Emitter", 4)?,
        radius_base: f32_at(iidx, "Emitter", 5)?,
        euler_random_deg: [f32_at(iidx, "Emitter", 6)?, f32_at(iidx, "Emitter", 7)?],
        translation_jitter: vec3_at(iidx, "Emitter", 8)?,
        secondary_length_random: f32_at(iidx, "Emitter", 9)?,
        secondary_length_base: f32_at(iidx, "Emitter", 10)?,
        secondary_random_deg: [f32_at(iidx, "Emitter", 11)?, f32_at(iidx, "Emitter", 12)?],
        local_space: match u32_at(iidx, "Emitter", 13)? {
            0 => false,
            1 => true,
            _ => return None,
        },
    };
    let particle = fmt_x::MoxParticleSpec {
        kind: u32_at(iidx, "Particle", 0)?,
        animation: u32_at(iidx, "Particle", 1)?,
        fade_in: f32_at(iidx, "Particle", 2)?,
        hold: f32_at(iidx, "Particle", 3)?,
        hold_jitter: f32_at(iidx, "Particle", 4)?,
        fade_out: f32_at(iidx, "Particle", 5)?,
        fade_out_jitter: f32_at(iidx, "Particle", 6)?,
        scale_jitter: vec3_at(iidx, "Particle", 7)?,
        scale_speed: vec3_at(iidx, "Particle", 8)?,
        speed_base: f32_at(iidx, "Particle", 9)?,
        speed_random: f32_at(iidx, "Particle", 10)?,
        spin_base: f32_at(iidx, "Particle", 11)?,
        spin_random: f32_at(iidx, "Particle", 12)?,
        angle_base_deg: vec3_at(iidx, "Particle", 13)?,
        angle_random_deg: vec3_at(iidx, "Particle", 14)?,
    };
    if emitter.kind != 0
        || emitter.particle_template != 0
        || !(emitter.interval > 0.0)
        || emitter.radius_random < 0.0
        || emitter.radius_base < 0.0
        || particle.kind != 0
        || particle.animation != 0
        || particle.fade_in < 0.0
        || particle.hold < 0.0
        || particle.fade_out < 0.0
    {
        return None;
    }
    Some(HitParticleEmitter { emitter, particle })
}

/// docs/233：`oe080A03.mox`（WE200 命中表 Effect2 粒子 mox）→ 单 billboard 展示近似。
///
/// 只解析近似需要的真实字段：`[Mesh] Tex`（`oe900U00.bmp`）、`[Mesh] #0..#5`（真实图集帧
/// `[u0,v0,u1,v1,w,h]`）、`[Particle]` `#2/#3/#5`（fade_in/hold/fade_out）；把该帧建成 1 个带真实
/// UV/贴图的 quad 追加进 `fx_models`。任何字段缺失/非法只 warning 并返回 None（A01/A02 不受影响）。
/// **非原版发射器**：未实现 `[Emitter]` 的 1ms 间隔/二次向量/速度/随机欧拉角与逐粒子生命周期。
fn load_we200_hit_atlas_approx(
    assets: &Assets,
    mox_name: &str,
    stage: &FxHitStage,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> Option<We200HitAtlas> {
    let bytes = match assets.read_path(mox_name) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 读取失败，WE200 命中粒子段近似跳过：{e}"));
            return None;
        }
    };
    let iidx = match fmt_tbl::Iidx::parse(&bytes) {
        Ok(i) => i,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 解析失败，WE200 命中粒子段近似跳过：{e}"));
            return None;
        }
    };
    let Some(tex) = iidx.get_str("Mesh", "Tex").map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()) else {
        warnings.push(format!("[M2 特效] {mox_name} 无 [Mesh] Tex，WE200 命中粒子段近似跳过"));
        return None;
    };
    let num = |k: u32| -> Option<f32> {
        iidx.get_by_id_str("Mesh", k)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|x| x.is_finite())
    };
    let quad = (|| Some((num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?)))();
    let Some((u0, v0, u1, v1, w, h)) = quad else {
        warnings.push(format!("[M2 特效] {mox_name} [Mesh] #0..#5 缺失/非法，WE200 命中粒子段近似跳过"));
        return None;
    };
    if !(0.0..=1.0).contains(&u0)
        || !(0.0..=1.0).contains(&v0)
        || !(0.0..=1.0).contains(&u1)
        || !(0.0..=1.0).contains(&v1)
        || u1 <= u0
        || v1 <= v0
        || w <= 0.0
        || h <= 0.0
    {
        warnings.push(format!(
            "[M2 特效] {mox_name} [Mesh] #0..#5 非法（UV [{u0},{v0},{u1},{v1}] {w}×{h}），WE200 命中粒子段近似跳过"
        ));
        return None;
    }
    let key = tex.to_ascii_lowercase();
    if !textures.contains_key(&key) {
        let decoded = assets
            .read_path(&tex)
            .map_err(|e| e.to_string())
            .and_then(|raw| fmt_x::decode_bmp(&raw).map_err(|e| e.to_string()));
        match decoded {
            Ok(bmp) => {
                textures.insert(
                    key.clone(),
                    fmt_image::Surface { width: bmp.width, height: bmp.height, pixels: bmp.pixels },
                );
            }
            Err(e) => {
                warnings.push(format!(
                    "[M2 特效] {mox_name} 粒子图集贴图 {tex} 不可用，WE200 命中粒子段近似跳过：{e}"
                ));
                return None;
            }
        }
    }
    let (tex_w, tex_h) = textures.get(&key).map(|s| (s.width, s.height)).unwrap_or((0, 0));
    // 单 quad：局部 XY 平面，半边 = 真实 [Mesh] #4/#5 的一半（oe080A03 = ±1 → 2×2），UV = 真实帧。
    let hw = w * 0.5;
    let hh = h * 0.5;
    let vertices = vec![
        MeshVertex::new([-hw, hh, 0.0], [0.0, 0.0, 1.0], [u0, v0]),
        MeshVertex::new([hw, hh, 0.0], [0.0, 0.0, 1.0], [u1, v0]),
        MeshVertex::new([hw, -hh, 0.0], [0.0, 0.0, 1.0], [u1, v1]),
        MeshVertex::new([-hw, -hh, 0.0], [0.0, 0.0, 1.0], [u0, v1]),
    ];
    let part = PartCpu {
        vertices,
        indices: vec![0, 1, 2, 0, 2, 3],
        material: Material3d {
            diffuse: [1.0, 1.0, 1.0, 1.0],
            lighting: false,
            additive: true,
            ..Material3d::default()
        },
        texture_key: Some(key.clone()),
    };
    let model = fx_models.len();
    fx_models.push(ModelCpu { parts: vec![part], motion: None, skeleton: None, turret: None });
    let pnum = |k: u32| -> Option<f32> {
        iidx.get_by_id_str("Particle", k)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .filter(|x| x.is_finite() && *x >= 0.0)
    };
    let particle_fade_in = pnum(2).unwrap_or(0.0);
    let particle_hold = pnum(3).unwrap_or(0.0);
    let particle_fade_out = pnum(5).unwrap_or(0.0);
    let interval = iidx
        .get_by_id_str("Emitter", 2)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let euler0 = iidx
        .get_by_id_str("Emitter", 6)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let euler1 = iidx
        .get_by_id_str("Emitter", 7)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let speed = iidx
        .get_by_id_str("Particle", 9)
        .and_then(|s| s.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    // 默认关多粒子切片：仅 oe080A03 严格解析 [Emitter]/[Particle] type0 全字段
    // （布局同 fmt-x 的 oe050A03 解析）；任一字段缺失/非法 → None（回退单 billboard）。
    let multi_particle = if mox_name.eq_ignore_ascii_case("oe080A03.mox") {
        parse_hit_particle_emitter(&iidx)
    } else {
        None
    };
    let spec_note = format!(
        "[Particle] fade_in {particle_fade_in:.2}/hold {particle_hold:.2}/fade_out {particle_fade_out:.2}s、speed_base {speed:.0}；[Emitter] interval {interval:.3}s、欧拉随机 {euler0:.0}°/{euler1:.0}°（多粒子发射器切片默认关、语义未证，见 FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED）"
    );
    fx_loaded.push(format!(
        "{mox_name}（真实粒子 mox → 单 billboard 展示近似：贴图 {tex} {tex_w}×{tex_h}，真实图集唯一帧 UV [{u0},{v0},{u1},{v1}]、名义 {w}×{h}，局部 ±{} / ±{}；{spec_note}；展示半尺寸 {:.0}→{:.0} 线性增长；非原版发射器/非 1:1）",
        hw, hh, FX_WE200_HIT_ATLAS_HALF_MIN, FX_WE200_HIT_ATLAS_HALF_MAX
    ));
    Some(We200HitAtlas {
        stage: stage.clone(),
        model,
        frame_models: vec![model],
        frame_durations: Vec::new(),
        looped: false,
        particle_fade_in,
        particle_hold,
        particle_fade_out,
        spec_note,
        multi_particle,
    })
}

/// docs/245：MU101 击毁 `oe338A01.mox` 的**真实**资产形态是**纯粒子发射器**
/// （`[Mesh] Num=16` 全是 UV 帧 + `Tex=oe330U00.bmp`，**没有**顶点/索引 → `load_fx_model` 必然失败，
/// 原版也就不画静态网格）。因此本函数走**真实粒子图集单 billboard 近似**（与 WE200 命中 A03 同型）：
/// 贴真实 `oe330U00.bmp`，时序用 `[Particle] fade_in/hold/fade_out`（真实 `#2/#3/#5`）
/// + 外层 `oe338A.tbl` 的 1.0s。帧序列：`fmt_x::parse_mox` 的严格 `particle_atlas`
/// 解析（`[Anim_0] Num=[Mesh] Num`、每帧 stride10 UV/名义尺寸、`#100+f` 时长 >0，
/// oe050A03 已实测同布局）成功且贴图名一致时，为全部帧各建 1 个 quad 并按真实
/// `[Anim_0]` 时长逐帧推进（`model_at_age`）；解析不符则回退旧形态（只取
/// `[Mesh] #0..#5` 建帧 0 单 quad），不伪造帧。
///
/// **明确是近似**：未实现 `[Emitter]` 的间隔/二次向量/速度/随机欧拉角与逐粒子独立
/// 年龄/发射时钟（单实例播帧序列，非原版多粒子发射器）。这一点写进 info/限制。
fn load_mu101_destroy_particle_approx(
    assets: &Assets,
    mox_name: &str,
    stage: &FxHitStage,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> Option<We200HitAtlas> {
    let bytes = match assets.read_path(mox_name) {
        Ok(b) => b,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 读取失败，MU101 击毁粒子近似跳过：{e}"));
            return None;
        }
    };
    let iidx = match fmt_tbl::Iidx::parse(&bytes) {
        Ok(i) => i,
        Err(e) => {
            warnings.push(format!("[M2 特效] {mox_name} 解析失败，MU101 击毁粒子近似跳过：{e}"));
            return None;
        }
    };
    let Some(tex) = iidx
        .get_str("Mesh", "Tex")
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
    else {
        warnings.push(format!("[M2 特效] {mox_name} 无 [Mesh] Tex，MU101 击毁粒子近似跳过"));
        return None;
    };
    let num = |k: u32| -> Option<f32> {
        iidx.get_by_id_str("Mesh", k)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|x| x.is_finite())
    };
    let Some((u0, v0, u1, v1, w, h)) = (|| Some((num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?)))()
    else {
        warnings.push(format!(
            "[M2 特效] {mox_name} [Mesh] #0..#5 缺失/非法，MU101 击毁粒子近似跳过"
        ));
        return None;
    };
    if !(0.0..=1.0).contains(&u0)
        || !(0.0..=1.0).contains(&v0)
        || !(0.0..=1.0).contains(&u1)
        || !(0.0..=1.0).contains(&v1)
        || u1 <= u0
        || v1 <= v0
        || w <= 0.0
        || h <= 0.0
    {
        warnings.push(format!(
            "[M2 特效] {mox_name} [Mesh] #0..#5 非法（UV [{u0},{v0},{u1},{v1}] {w}×{h}），MU101 击毁粒子近似跳过"
        ));
        return None;
    }
    let key = tex.to_ascii_lowercase();
    if !textures.contains_key(&key) {
        let decoded = assets
            .read_path(&tex)
            .map_err(|e| e.to_string())
            .and_then(|raw| fmt_x::decode_bmp(&raw).map_err(|e| e.to_string()));
        match decoded {
            Ok(bmp) => {
                textures.insert(
                    key.clone(),
                    fmt_image::Surface {
                        width: bmp.width,
                        height: bmp.height,
                        pixels: bmp.pixels,
                    },
                );
            }
            Err(e) => {
                warnings.push(format!(
                    "[M2 特效] {mox_name} 粒子图集贴图 {tex} 不可用，MU101 击毁粒子近似跳过：{e}"
                ));
                return None;
            }
        }
    }
    let (tex_w, tex_h) = textures.get(&key).map(|s| (s.width, s.height)).unwrap_or((0, 0));
    // 帧序列（严格解析成功）或单帧回退：每帧 1 个 quad，局部 XY 平面，
    // 半边 = 该帧真实名义尺寸的一半，UV = 该帧真实帧框。
    let atlas = fmt_x::parse_mox(&bytes).ok().and_then(|m| m.particle_atlas).filter(|a| {
        a.frames.len() > 1 && a.texture.eq_ignore_ascii_case(&tex)
    });
    let (frames, looped): (Vec<([f32; 4], [f32; 2], f32)>, bool) = match &atlas {
        Some(a) => (
            a.frames.iter().map(|f| (f.uv, f.size, f.duration)).collect(),
            a.looped,
        ),
        None => (vec![([u0, v0, u1, v1], [w, h], 0.0)], false),
    };
    let model = fx_models.len();
    let mut frame_models = Vec::with_capacity(frames.len());
    let mut frame_durations = Vec::with_capacity(frames.len());
    for (uv, size, duration) in &frames {
        let hw = size[0] * 0.5;
        let hh = size[1] * 0.5;
        let vertices = vec![
            MeshVertex::new([-hw, hh, 0.0], [0.0, 0.0, 1.0], [uv[0], uv[1]]),
            MeshVertex::new([hw, hh, 0.0], [0.0, 0.0, 1.0], [uv[2], uv[1]]),
            MeshVertex::new([hw, -hh, 0.0], [0.0, 0.0, 1.0], [uv[2], uv[3]]),
            MeshVertex::new([-hw, -hh, 0.0], [0.0, 0.0, 1.0], [uv[0], uv[3]]),
        ];
        frame_models.push(fx_models.len());
        frame_durations.push(*duration);
        fx_models.push(ModelCpu {
            parts: vec![PartCpu {
                vertices,
                indices: vec![0, 1, 2, 0, 2, 3],
                material: Material3d {
                    diffuse: [1.0, 1.0, 1.0, 1.0],
                    lighting: false,
                    additive: true,
                    ..Material3d::default()
                },
                texture_key: Some(key.clone()),
            }],
            motion: None,
            skeleton: None,
            turret: None,
        });
    }
    if atlas.is_none() {
        frame_durations.clear();
    }
    let pnum = |k: u32| -> Option<f32> {
        iidx.get_by_id_str("Particle", k)
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|x| x.is_finite() && *x >= 0.0)
    };
    let particle_fade_in = pnum(2).unwrap_or(0.0);
    let particle_hold = pnum(3).unwrap_or(0.0);
    let particle_fade_out = pnum(5).unwrap_or(0.0);
    let interval = iidx
        .get_by_id_str("Emitter", 2)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let euler0 = iidx
        .get_by_id_str("Emitter", 6)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let euler1 = iidx
        .get_by_id_str("Emitter", 7)
        .and_then(|v| v.trim().parse::<f32>().ok())
        .unwrap_or(0.0);
    let spec_note = format!(
        "[Particle] fade_in {particle_fade_in:.2}/hold {particle_hold:.2}/fade_out {particle_fade_out:.2}s；[Emitter] interval {interval:.3}s、欧拉随机 {euler0:.0}°/{euler1:.0}°（原版发射器未实现）"
    );
    let seq_note = if atlas.is_some() {
        format!(
            "真实 [Anim_0] {} 帧序列逐帧推进（总 {:.3}s，Loop={}，非循环播完夹末帧）",
            frame_models.len(),
            frame_durations.iter().sum::<f32>(),
            looped as u8
        )
    } else {
        "严格图集解析不符，回退帧 0 单 quad 静止".to_owned()
    };
    fx_loaded.push(format!(
        "{mox_name}（**纯粒子 mox**：`[Mesh] Num=16` 只有 UV 帧 + `Tex={tex}`，无顶点/索引 → 原版本来就不画静态网格；本实现走真实粒子图集 billboard 近似：贴图 {tex_w}×{tex_h}、帧0 UV [{u0},{v0},{u1},{v1}]、名义 {w}×{h}；{seq_note}；{spec_note}；**非 1:1**：未实现逐粒子发射时钟/多粒子）"
    ));
    Some(We200HitAtlas {
        stage: stage.clone(),
        model,
        frame_models,
        frame_durations,
        looped,
        particle_fade_in,
        particle_hold,
        particle_fade_out,
        spec_note,
        multi_particle: None,
    })
}

/// docs/233：读取 WE200 真实 CEffect 链并装载（追加到既有 `fx_models` 末尾，不改 0..25 下标）：
/// * 枪口：`SLG_EFFECT_MUZZLE_SmallShell000` → EFSm2Nm 150 → EffectsA #150=`oe150A.tbl` →
///   `oe150A01.mox`（真实网格+`oe150A01_motion_0.x`；`base_scale = 1.0` 真实尺度）。
/// * 命中：`SLG_EFFECT_HIT_SmallShell000` → EFSm2Nm 80 → EffectsA #80=`oe080A.tbl` →
///   `oe080A01/02.mox`（真实网格+motion，`base_scale = 1.0`）+ `oe080A03.mox`（粒子 → 单 billboard 近似）。
/// 返回 `(muzzle_slots, hit_slots, hit_atlas, 说明文本)`；任何失败只 warning，不影响既有 0x1002 层。
fn load_we200_fx(
    assets: &Assets,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> (Vec<FxHitSlot>, Vec<FxHitSlot>, Option<We200HitAtlas>, String) {
    let mut muzzle_slots: Vec<FxHitSlot> = Vec::new();
    let mut hit_slots: Vec<FxHitSlot> = Vec::new();
    let mut hit_atlas: Option<We200HitAtlas> = None;
    let mut notes: Vec<String> = Vec::new();

    // ---- 枪口 CEffect：符号 → id → EffectsA → oe 表 → 段 ----
    let muzzle_chain = fx_effect_id_from_symbol(assets, FX_WE200_MUZZLE_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match muzzle_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    let model = load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let (base_scale, motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                1.0,
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => (1.0, false, format!("{}（加载失败，跳过）", stage.mox)),
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    muzzle_slots.push(FxHitSlot { stage: stage.clone(), model, base_scale, motion });
                }
                let life = hit_sequence_lifetime(&muzzle_slots);
                notes.push(format!(
                    "枪口 {FX_WE200_MUZZLE_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，表总寿命 {life:.3}s；沿 E+120 dir/E+124 up 定向（局部 +Z→dir）；真实资产尺度无展示归一；每次 FIRE 独立 CEffect 实例（两炮管各自 muzzle01_1/_2 位置）",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!("[M2 特效] WE200 枪口 {e}；枪口 CEffect 不播放")),
        },
        Err(e) => warnings.push(format!("[M2 特效] WE200 枪口符号链失败（{e}）；枪口 CEffect 不播放")),
    }

    // ---- 命中 CEffect：符号 → id → EffectsA → oe 表 → 段 ----
    let hit_chain = fx_effect_id_from_symbol(assets, FX_WE200_HIT_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match hit_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    let particle_like = assets
                        .read_path(&stage.mox)
                        .ok()
                        .and_then(|b| fmt_x::parse_mox(&b).ok())
                        .is_some_and(|m| m.particle_atlas.is_some() || (m.tex.is_some() && m.mesh_names.is_empty()));
                    if particle_like {
                        if hit_atlas.is_some() {
                            warnings.push(format!(
                                "[M2 特效] WE200 命中表出现第二个粒子段 {}（只支持一个单 billboard 近似），该段跳过",
                                stage.mox
                            ));
                            stage_desc.push(format!("{}（第二个粒子段，跳过）", stage.mox));
                        } else {
                            match load_we200_hit_atlas_approx(
                                assets, &stage.mox, stage, fx_models, textures, warnings, fx_loaded,
                            ) {
                                Some(a) => {
                                    stage_desc.push(format!(
                                        "{}（粒子 mox → 单 billboard 近似，fx_models[{}]；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s）",
                                        stage.mox, a.model, stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                                    ));
                                    hit_atlas = Some(a);
                                }
                                None => stage_desc.push(format!("{}（粒子图集近似不可用，跳过绘制；表寿命保留）", stage.mox)),
                            }
                        }
                        hit_slots.push(FxHitSlot { stage: stage.clone(), model: None, base_scale: 1.0, motion: false });
                        continue;
                    }
                    let model = load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let (motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => (false, format!("{}（加载失败，跳过）", stage.mox)),
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    hit_slots.push(FxHitSlot { stage: stage.clone(), model, base_scale: 1.0, motion });
                }
                let life = hit_sequence_lifetime(&hit_slots);
                let mesh_loaded = hit_slots.iter().filter(|s| s.model.is_some()).count();
                notes.push(format!(
                    "命中 {FX_WE200_HIT_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，网格段 {mesh_loaded} 段加载，表总寿命 {life:.3}s（含粒子段寿命）；锚定弹体线段-球真实命中点 hit_pos，沿弹体方向 dir 定向；真实资产尺度无展示归一",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!("[M2 特效] WE200 命中 {e}；命中 CEffect 不播放")),
        },
        Err(e) => warnings.push(format!("[M2 特效] WE200 命中符号链失败（{e}）；命中 CEffect 不播放")),
    }

    let mut note = String::from(
        "docs/233 WE200 普通机关炮 CEffect（仅 WE200 FIRE/HIT 触发，与 0x1002 的 oe130/oe521 完全独立；非 1:1：命中弹体碰撞为包围球近似、粒子段为单 billboard 展示近似）",
    );
    if notes.is_empty() {
        note.push_str("：未加载（见 warning）");
    } else {
        note.push('：');
        note.push_str(&notes.join("；"));
    }
    (muzzle_slots, hit_slots, hit_atlas, note)
}

/// docs/245：加载 MU201 槽0 **WE670** 的真实 CEffect 链 + MU101 击毁爆炸（全部按符号表查 id，
/// 再按 id 查 `EffectsA.tbl`，绝不硬编码编号）：
/// * 枪口 `SLG_EFFECT_MUZZLE_LargeBeam000` → `oe101A.tbl` → `oe101A01..06.mox`（6 段，0.466s；
///   真实资产尺度 `base_scale=1.0`，沿 `E+120` dir / `E+124` up 定向）。
/// * 命中 `SLG_EFFECT_HIT_LargeShell000` → `oe070A.tbl` → `oe070A01..03.mox`（3 段，1.31s；
///   A03 若是粒子图集则走单 billboard 展示近似，与 WE200 命中的 A03 处理同型）。
/// * MU101 击毁 `SLG_EFFECT_DESTROY_MinimumExplosion008` → `oe338A.tbl` → `oe338A01.mox`（1 段，1.0s）。
/// 任何一步失败只 warning + 空槽位（不伪造特效、不 panic、不影响旧层）。
/// 返回 `(枪口段, 命中段, 命中粒子图集, MU101 击毁段, note)`。
fn load_we670_fx(
    assets: &Assets,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> (
    Vec<FxHitSlot>,
    Vec<FxHitSlot>,
    Option<We200HitAtlas>,
    Vec<FxHitSlot>,
    Option<We200HitAtlas>,
    String,
) {
    let mut muzzle_slots: Vec<FxHitSlot> = Vec::new();
    let mut hit_slots: Vec<FxHitSlot> = Vec::new();
    let mut hit_atlas: Option<We200HitAtlas> = None;
    let mut destroy_slots: Vec<FxHitSlot> = Vec::new();
    /// MU101 击毁的粒子图集近似（`oe338A01` 是纯粒子 mox → 单 billboard）。
    let mut destroy_atlas: Option<We200HitAtlas> = None;
    let mut notes: Vec<String> = Vec::new();

    // ---- 枪口：oe101A（6 段）----
    let muzzle_chain = fx_effect_id_from_symbol(assets, FX_WE670_MUZZLE_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match muzzle_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    let model =
                        load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let (base_scale, motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                1.0,
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => (1.0, false, format!("{}（加载失败，跳过）", stage.mox)),
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    muzzle_slots.push(FxHitSlot {
                        stage: stage.clone(),
                        model,
                        base_scale,
                        motion,
                    });
                }
                let life = hit_sequence_lifetime(&muzzle_slots);
                notes.push(format!(
                    "WE670 枪口 {FX_WE670_MUZZLE_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，表总寿命 {life:.3}s；沿 E+120 dir/E+124 up 定向（局部 +Z→dir）；真实资产尺度无展示归一；每次 FIRE 独立 CEffect 实例（三管各自 muzzle01_1/2/3 世界位置）",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!("[M2 特效] WE670 枪口 {e}；WE670 枪口 CEffect 不播放")),
        },
        Err(e) => warnings.push(format!(
            "[M2 特效] WE670 枪口符号链失败（{e}）；WE670 枪口 CEffect 不播放"
        )),
    }

    // ---- 命中：oe070A（3 段 + 粒子段近似）----
    let hit_chain = fx_effect_id_from_symbol(assets, FX_WE670_HIT_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match hit_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    let particle_like = assets
                        .read_path(&stage.mox)
                        .ok()
                        .and_then(|b| fmt_x::parse_mox(&b).ok())
                        .is_some_and(|m| {
                            m.particle_atlas.is_some() || (m.tex.is_some() && m.mesh_names.is_empty())
                        });
                    if particle_like {
                        if hit_atlas.is_some() {
                            warnings.push(format!(
                                "[M2 特效] WE670 命中表出现第二个粒子段 {}（只支持一个单 billboard 近似），该段跳过",
                                stage.mox
                            ));
                            stage_desc.push(format!("{}（第二个粒子段，跳过）", stage.mox));
                        } else {
                            match load_we200_hit_atlas_approx(
                                assets, &stage.mox, stage, fx_models, textures, warnings, fx_loaded,
                            ) {
                                Some(a) => {
                                    stage_desc.push(format!(
                                        "{}（粒子 mox → 单 billboard 近似，fx_models[{}]；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s）",
                                        stage.mox, a.model, stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                                    ));
                                    hit_atlas = Some(a);
                                }
                                None => stage_desc.push(format!(
                                    "{}（粒子图集近似不可用，跳过绘制；表寿命保留）",
                                    stage.mox
                                )),
                            }
                        }
                        hit_slots.push(FxHitSlot {
                            stage: stage.clone(),
                            model: None,
                            base_scale: 1.0,
                            motion: false,
                        });
                        continue;
                    }
                    let model =
                        load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let (motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => (false, format!("{}（加载失败，跳过）", stage.mox)),
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    hit_slots.push(FxHitSlot {
                        stage: stage.clone(),
                        model,
                        base_scale: 1.0,
                        motion,
                    });
                }
                let life = hit_sequence_lifetime(&hit_slots);
                let mesh_loaded = hit_slots.iter().filter(|s| s.model.is_some()).count();
                notes.push(format!(
                    "WE670 命中 {FX_WE670_HIT_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，网格段 {mesh_loaded} 段加载，表总寿命 {life:.3}s（含粒子段寿命）；锚定弹体线段-MU101 真实包围球命中点 hit_pos，沿弹体方向 dir 定向；真实资产尺度无展示归一",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!("[M2 特效] WE670 命中 {e}；WE670 命中 CEffect 不播放")),
        },
        Err(e) => warnings.push(format!(
            "[M2 特效] WE670 命中符号链失败（{e}）；WE670 命中 CEffect 不播放"
        )),
    }

    // ---- MU101 击毁：oe338A（1 段 1.0s；与 MU201 的 oe050A 不同表）----
    let destroy_chain = fx_effect_id_from_symbol(assets, FX_MU101_DESTROY_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match destroy_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    // docs/245：`oe338A01.mox` 是**纯粒子 mox**（`[Mesh]` 无顶点/索引）→ 先试静态网格，
                    // 失败则走真实粒子图集单 billboard 近似（不伪造网格，明确标注近似）。
                    let model =
                        load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let model = match model {
                        Some(i) => Some(i),
                        None => None,
                    };
                    let (slot_model, base_scale, motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                Some(i),
                                1.0,
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => {
                            // 纯粒子 mox：真实粒子图集单 billboard 近似。
                            match load_mu101_destroy_particle_approx(
                                assets,
                                &stage.mox,
                                stage,
                                fx_models,
                                textures,
                                warnings,
                                fx_loaded,
                            ) {
                                Some(atlas) => {
                                    // 槽 model 恒 = atlas 帧 0 下标（帧序列时 fx_models
                                    // 末尾是末帧，不能再用 len-1）；绘制时两处都换当前帧。
                                    let first = atlas.model;
                                    let n_frames = atlas.frame_models.len();
                                    destroy_atlas = Some(atlas);
                                    (
                                        Some(first),
                                        1.0,
                                        false,
                                        format!(
                                            "{}（**纯粒子 mox → billboard 帧序列近似**，{n_frames} 帧 quad fx_models[{first}..]；非 1:1）",
                                            stage.mox
                                        ),
                                    )
                                }
                                None => (
                                    None,
                                    1.0,
                                    false,
                                    format!("{}（静态网格/粒子图集均不可用，跳过）", stage.mox),
                                ),
                            }
                        }
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    destroy_slots.push(FxHitSlot {
                        stage: stage.clone(),
                        model: slot_model,
                        base_scale,
                        motion,
                    });
                }
                let life = hit_sequence_lifetime(&destroy_slots);
                notes.push(format!(
                    "MU101 击毁 {FX_MU101_DESTROY_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，表总寿命 {life:.3}s；锚点 = MU101 阵亡当 tick 的真实世界平移/3×3；**与 MU201 的 oe050A.tbl（2.41s/3 段）不是同一张表**，独立槽位不复用",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!(
                "[M2 特效] MU101 击毁 {e}；MU101 击毁爆炸不播放"
            )),
        },
        Err(e) => warnings.push(format!(
            "[M2 特效] MU101 击毁符号链失败（{e}）；MU101 击毁爆炸不播放"
        )),
    }

    let mut note = String::from(
        "docs/245 WE670（MU201 槽0）真实 CEffect：枪口 oe101A（6 段 0.466s）/ 命中 oe070A（3 段 1.31s，A03 粒子段单 billboard 展示近似）/ MU101 击毁 oe338A（1 段 1.0s，与 oe050A 不同表）；仅 preview 的 EF 还击 FIRE/HIT/KILL 触发，与 0x1002 的 oe130/oe521/oe050A 及 WE200/WE202 层完全独立",
    );
    if notes.is_empty() {
        note.push_str("：未加载（见 warning）");
    } else {
        note.push('：');
        note.push_str(&notes.join("；"));
    }
    (muzzle_slots, hit_slots, hit_atlas, destroy_slots, destroy_atlas, note)
}

/// docs/237：加载 WE202 槽3 的真实 CEffect 链（docs/236 §7）：
/// * 枪口 `SLG_EFFECT_MUZZLE_LargeBeam002` → EFSm2Nm #103 → EffectsA #103 = `oe103A.tbl` →
///   Effect0 `oe103A01.mox`（真实网格 + 真实 `_motion_0.x`，表 0.133s）。与 WE200 同型：真实
///   资产尺度 `base_scale = 1.0`（不归一），沿 E+120 dir / E+124 up 定向。
/// * 命中 `SLG_EFFECT_HIT_MiddleExplosion000` → EFSm2Nm #50 → EffectsA #50 = `oe050A.tbl`
///   （要求与已加载击毁表同名；绘制直接复用 `fx_kills` + `fx_kill_fireball`，不重复加载模型）。
/// 失败只 warning 并返回空槽位（不伪造特效，不 panic）。
fn load_we202_fx(
    assets: &Assets,
    fx_models: &mut Vec<ModelCpu>,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
    fx_loaded: &mut Vec<String>,
) -> (Vec<FxHitSlot>, String) {
    let mut muzzle_slots: Vec<FxHitSlot> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    // ---- 枪口：oe103A ----
    let muzzle_chain = fx_effect_id_from_symbol(assets, FX_WE202_MUZZLE_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match muzzle_chain {
        Ok((id, table)) => match assets
            .read_path(&table)
            .map_err(|e| format!("读不到 {table}：{e}"))
            .and_then(|b| parse_fx_stages(&b, &table))
        {
            Ok((stages, stage_notes)) => {
                warnings.extend(stage_notes);
                let mut stage_desc = Vec::new();
                for stage in &stages {
                    let model = load_fx_model(assets, &stage.mox, fx_models, textures, warnings, fx_loaded);
                    let (base_scale, motion, desc) = match model {
                        Some(i) => {
                            let ext = model_max_extent(&fx_models[i]).unwrap_or(0.0);
                            let peak = fx_models[i].motion.as_ref().map(|m| m.peak_scalar());
                            (
                                1.0,
                                fx_models[i].motion.is_some(),
                                format!(
                                    "{}（fx_models[{i}]：局部 ext={ext:.2}、motion peak={peak:?}、真实尺度 base_scale=1.0、{} 顶点/{} 三角）",
                                    stage.mox,
                                    fx_models[i].parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                                    fx_models[i].parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
                                ),
                            )
                        }
                        None => (1.0, false, format!("{}（加载失败，跳过）", stage.mox)),
                    };
                    stage_desc.push(format!(
                        "{desc}；表 start={:.3}/fade_in={:.3}/hold={:.3}/fade_out={:.3} total={:.3}s",
                        stage.start, stage.fade_in, stage.hold, stage.fade_out, stage.total()
                    ));
                    muzzle_slots.push(FxHitSlot { stage: stage.clone(), model, base_scale, motion });
                }
                let life = hit_sequence_lifetime(&muzzle_slots);
                notes.push(format!(
                    "枪口 {FX_WE202_MUZZLE_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}→{} 段[{}]，表总寿命 {life:.3}s；锚点=muzzle04_1 真实世界位置、沿发射方向 dir/up 定向；真实资产尺度无展示归一",
                    stages.len(),
                    stage_desc.join(" + ")
                ));
            }
            Err(e) => warnings.push(format!("[M2 特效] WE202 枪口 {e}；枪口 CEffect 不播放")),
        },
        Err(e) => warnings.push(format!("[M2 特效] WE202 枪口符号链失败（{e}）；枪口 CEffect 不播放")),
    }
    // ---- 命中：oe050A（与击毁同表；只核对符号链并复用已加载模型） ----
    let hit_chain = fx_effect_id_from_symbol(assets, FX_WE202_HIT_SYMBOL)
        .and_then(|id| fx_effect_table_from_effects_a(assets, id).map(|t| (id, t)));
    match hit_chain {
        Ok((id, table)) if table.eq_ignore_ascii_case(FX_KILL_TABLE) => {
            notes.push(format!(
                "命中 {FX_WE202_HIT_SYMBOL}→EFSm2Nm #{id}→{FX_EFFECTS_A_TABLE} #{id}={table}（与击毁爆炸同表）：复用 fx_kills（A01 oe050A01 网格+motion 0.133s / A02 oe050A02 网格+motion 0.400s）+ fx_kill_fireball（A03 真实粒子发射器近似 2.410s）；在 WE202 命中点独立起 2.410s 实例（不覆盖/不共享 WE200 kill 实例）"
            ));
        }
        Ok((id, table)) => warnings.push(format!(
            "[M2 特效] WE202 命中符号链解析到 {table}（#{id}），与已加载击毁表 {FX_KILL_TABLE} 不同 → 不做命中 oe050A（不伪造）"
        )),
        Err(e) => warnings.push(format!("[M2 特效] WE202 命中符号链失败（{e}）；命中 CEffect 不播放")),
    }
    let mut note = String::from(
        "docs/237 WE202 槽3 中型导弹 CEffect（仅 debug m2heavy 的 WE202 LAUNCH/HIT 触发；独立于 WE200/0x1002；命中弹体碰撞为包围球近似、A03 为固定种子静止粒子近似，非 1:1）",
    );
    if notes.is_empty() {
        note.push_str("：未加载（见 warning）");
    } else {
        note.push('：');
        note.push_str(&notes.join("；"));
    }
    (muzzle_slots, note)
}

/// 评估 `m2watch` 一个候选 yaw（docs/221）：按两舰 AABB 并集 `corners` 的 8 个角求把全部角
/// 放进 NDC 边距 `M2WATCH_NDC_MARGIN` 所需的最小视距（深度 = d + rz，`eye = target − d·forward`；
/// 要求 |r| ≤ margin·tan·depth → d ≥ |r|/(margin·tan) − rz，取各角最大值）。
/// 可行 = 距离有限、在 (0, max_dist]、夹到 min_dist 后全部角 depth>near 且 |ndc| ≤ margin+2e-3。
/// 另给出两舰中心投影的 NDC 间距 `center_sep_ndc` 仅供日志/单测诊断（不作可行性门槛；
/// yaw=90° 在 pitch=-16° 下两舰上下错开、仍完整入屏）。不含 GPU 依赖；`dist = None` 表示不可行。
/// NDC 的 y 向上为正（D3D 约定）。
#[cfg(feature = "debug-tools")]
#[allow(clippy::too_many_arguments)]
fn evaluate_m2watch_yaw(
    yaw_deg: f32,
    pitch: f32,
    target: [f32; 3],
    corners: &[[f32; 3]],
    watcher_pos: [f32; 3],
    target_pos: [f32; 3],
    tan_x: f32,
    tan_y: f32,
    near: f32,
    min_dist: f32,
    max_dist: f32,
) -> M2WatchCandidate {
    evaluate_framing_yaw(
        yaw_deg,
        pitch,
        target,
        corners,
        &[(watcher_pos, target_pos)],
        tan_x,
        tan_y,
        near,
        min_dist,
        max_dist,
        M2WATCH_NDC_MARGIN,
        M2WATCH_NDC_MARGIN,
    )
}

/// 通用的候选机位评估（docs/221 的 `evaluate_m2watch_yaw` 泛化版；docs/222 m2battle 多实例复用）。
/// 把 `corners` 全部放进对称 NDC 框 `|x| ≤ margin_x`、`|y| ≤ margin_y` 所需的最小距离：
/// 深度 = d + rz（`eye = target − d·forward`），要求 |r| ≤ margin·tan·depth
/// → `d ≥ |r|/(margin·tan) − rz`，取各角最大值。可行 = 距离有限、在 (0, max_dist]、夹到
/// min_dist 后全部角 depth>near 且 NDC 在框内（+2e-3 容差）。
/// `focus` = 参与日志诊断的成对世界点（每对取两点的投影 NDC 距离，`center_sep_ndc` = 平均值；
/// m2watch 只有一对 → 与原实现完全一致；m2battle = 6 对发射方/目标中心间距的均值）。
/// 不含 GPU 依赖；`dist = None` 表示不可行。NDC 的 y 向上为正（D3D 约定）。
#[cfg(feature = "debug-tools")]
#[allow(clippy::too_many_arguments)]
fn evaluate_framing_yaw(
    yaw_deg: f32,
    pitch: f32,
    target: [f32; 3],
    corners: &[[f32; 3]],
    focus: &[([f32; 3], [f32; 3])],
    tan_x: f32,
    tan_y: f32,
    near: f32,
    min_dist: f32,
    max_dist: f32,
    margin_x: f32,
    margin_y: f32,
) -> M2WatchCandidate {
    let eps = 2e-3;
    let yaw = yaw_deg.to_radians();
    let forward = forward_from_ypr(yaw, pitch);
    let right = norm3(cross3([0.0, 1.0, 0.0], forward));
    let up = cross3(forward, right);
    let mut dist = 0.0f32;
    for c in corners {
        let d = [c[0] - target[0], c[1] - target[1], c[2] - target[2]];
        let rx = dot3(d, right).abs();
        let ry = dot3(d, up).abs();
        let rz = dot3(d, forward);
        dist = dist.max(rx / (margin_x * tan_x) - rz);
        dist = dist.max(ry / (margin_y * tan_y) - rz);
    }
    let mut feasible = dist.is_finite() && dist > 0.0 && dist <= max_dist;
    let cand_dist = if feasible { dist.clamp(min_dist, max_dist) } else { 0.0 };
    let mut ndc = [f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY];
    let mut center_sep = 0.0f32;
    if feasible {
        for c in corners {
            let d = [c[0] - target[0], c[1] - target[1], c[2] - target[2]];
            let depth = dot3(d, forward) + cand_dist;
            if !(depth > near) {
                feasible = false;
                break;
            }
            let nx = dot3(d, right) / (depth * tan_x);
            let ny = dot3(d, up) / (depth * tan_y);
            if !(nx.is_finite() && ny.is_finite()) {
                feasible = false;
                break;
            }
            ndc[0] = ndc[0].min(nx);
            ndc[1] = ndc[1].max(nx);
            ndc[2] = ndc[2].min(ny);
            ndc[3] = ndc[3].max(ny);
        }
        if feasible
            && (ndc[0] < -margin_x - eps
                || ndc[1] > margin_x + eps
                || ndc[2] < -margin_y - eps
                || ndc[3] > margin_y + eps)
        {
            feasible = false;
        }
        if feasible {
            let project = |p: [f32; 3]| -> Option<(f32, f32)> {
                let d = [p[0] - target[0], p[1] - target[1], p[2] - target[2]];
                let depth = dot3(d, forward) + cand_dist;
                (depth > near)
                    .then(|| (dot3(d, right) / (depth * tan_x), dot3(d, up) / (depth * tan_y)))
            };
            let mut sep_sum = 0.0f32;
            let mut sep_n = 0usize;
            for &(pa, pb) in focus {
                match (project(pa), project(pb)) {
                    (Some((ax, ay)), Some((bx, by))) => {
                        sep_sum += ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
                        sep_n += 1;
                    }
                    _ => {
                        sep_n = 0;
                        break;
                    }
                }
            }
            if sep_n == 0 || sep_n != focus.len() {
                feasible = false;
            } else {
                center_sep = sep_sum / sep_n as f32;
            }
        }
    }
    M2WatchCandidate {
        yaw_deg,
        dist: feasible.then_some(cand_dist),
        ndc_bounds: ndc,
        center_sep_ndc: center_sep,
        chosen: false,
    }
}

impl SlgReal3d {
    pub(super) fn load_default(payload: u16) -> Result<Self, String> {
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        Self::load(&assets, payload, false)
    }

    /// 仅 `--debug slg --camera cam2` 调试入口使用（feature `debug-tools` 门控）：
    /// 同一份真实资产/模型，但用 docs/182 §6.2 的 cam2 初值相机（观察全场景/小行星）。
    /// 不是原版首帧路径，也不是正式相机控制。
    #[cfg(feature = "debug-tools")]
    pub(super) fn load_default_cam2(payload: u16) -> Result<Self, String> {
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        Self::load(&assets, payload, true)
    }

    /// docs/238（仅 debug-tools）：debug `m2heavy` 的真实 3D + WE202 真实弹体模型
    /// （`oe403A.mox`，追加在旧 fx_models 末尾）。默认/旧路线仍走 [`Self::load_default`]，
    /// 不加载弹体、不改变任何旧下标/旧像素。
    #[cfg(feature = "debug-tools")]
    pub(super) fn load_default_heavy(payload: u16) -> Result<Self, String> {
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        Self::load_with_missile(&assets, payload, false, true)
    }

    pub(super) fn load(assets: &Assets, payload: u16, cam2_debug: bool) -> Result<Self, String> {
        Self::load_with_missile(assets, payload, cam2_debug, false)
    }

    /// `load_missile=true` 才把 WE202 真实弹体 `oe403A.mox` 追加进 `fx_models`（仅 debug m2heavy；
    /// 默认/旧路线/既有单测传 false → 与 docs/237 的 31 个 fx_models 完全一致）。
    pub(super) fn load_with_missile(
        assets: &Assets,
        payload: u16,
        cam2_debug: bool,
        load_missile: bool,
    ) -> Result<Self, String> {
        let table_name = match payload {
            0x0111 => "mp01_1_1.tbl",
            0x0121 => "mp01_2_1.tbl",
            other => return Err(format!("真实 3D 只支持 payload 0x0111/0x0121，拿到 0x{other:04X}")),
        };
        let stage_bytes = assets.read_path(table_name).map_err(|e| format!("读不到 {table_name}：{e}"))?;
        let stage = fmt_slg::StageTable::parse(&stage_bytes).map_err(|e| format!("解析 {table_name} 失败：{e}"))?;

        let mut warnings: Vec<String> = Vec::new();
        // au 帧矩阵：两关统一取 STAGE #87 指向的 au 文件（0x0111=au01_1_1.x，0x0121=au01_2_1.x），
        // 按 spawn.display_name 取同名帧；缺失时逐单位回退 UnitSpawn.matrix 并记 warning。
        let au_x = stage.stage.au_x.trim().to_owned();
        let au_frames = if au_x.is_empty() || au_x.eq_ignore_ascii_case("NULL") {
            warnings.push(format!(
                "{table_name} 的 STAGE #87 au 帧文件名为空，单位位置回退 UnitSpawn.matrix"
            ));
            HashMap::new()
        } else {
            match read_frames(assets, &au_x) {
                Ok(m) => m,
                Err(e) => {
                    warnings.push(format!("{au_x} 不可用，单位位置回退 UnitSpawn.matrix：{e}"));
                    HashMap::new()
                }
            }
        };
        let mut au_hits = 0usize;
        let mut au_fallbacks = 0usize;

        let unit_table_names = [
            stage.stage.unit_indices[0].trim().to_owned(),
            stage.stage.unit_indices[1].trim().to_owned(),
        ];
        let mut unit_tables: [Option<Vec<fmt_slg::UnitDef>>; 2] = [None, None];
        let mut models: Vec<ModelCpu> = Vec::new();
        let mut model_by_name: HashMap<String, usize> = HashMap::new();
        let mut textures: HashMap<String, fmt_image::Surface> = HashMap::new();
        let mut instances: Vec<Instance> = Vec::new();
        let mut vertices_total = 0usize;
        let mut triangles_total = 0usize;

        let selected = stage
            .aw_units
            .iter()
            .map(|s| (0usize, s))
            .chain(stage.ef_units.iter().map(|s| (1usize, s)));
        for (slot, spawn) in selected {
            if unit_tables[slot].is_none() {
                let name = unit_table_names[slot].clone();
                if name.is_empty() || name.eq_ignore_ascii_case("NULL") {
                    warnings.push(format!("{} 的 STAGE #{} 单位表为空，跳过", spawn.unit_id, 60 + slot));
                    continue;
                }
                match assets
                    .read_path(&name)
                    .map_err(|e| format!("读不到 {name}：{e}"))
                    .and_then(|b| fmt_slg::UnitIndex::parse(&b).map_err(|e| format!("解析 {name} 失败：{e}")))
                {
                    Ok(t) => unit_tables[slot] = Some(t),
                    Err(e) => {
                        warnings.push(format!("{} 单位表不可用，跳过：{e}", spawn.unit_id));
                        continue;
                    }
                }
            }
            let table = unit_tables[slot].as_ref().expect("loaded above");
            let Some(def) = table.iter().find(|u| u.code.eq_ignore_ascii_case(&spawn.unit_type)) else {
                warnings.push(format!("{}：单位表没有类型 {}，跳过", spawn.unit_id, spawn.unit_type));
                continue;
            };
            let mox_name = def.mox[0].trim().to_owned();
            if mox_name.is_empty() || mox_name.eq_ignore_ascii_case("NULL") {
                warnings.push(format!("{}：{} 的 mox 为空，跳过", spawn.unit_id, def.code));
                continue;
            }
            let cache_key = mox_name.to_ascii_lowercase();
            let model_idx = if let Some(&i) = model_by_name.get(&cache_key) {
                i
            } else {
                match load_model(assets, &mox_name, &mut textures, &mut warnings, false) {
                    Ok(m) => {
                        let i = models.len();
                        models.push(m);
                        model_by_name.insert(cache_key, i);
                        i
                    }
                    Err(e) => {
                        warnings.push(format!("{} 模型跳过：{e}", spawn.unit_id));
                        continue;
                    }
                }
            };
            let frame = if au_frames.is_empty() {
                None
            } else {
                au_frames.get(&spawn.display_name.trim().to_ascii_uppercase()).copied()
            };
            let world = match frame {
                Some(m) => {
                    au_hits += 1;
                    Mat4::from_rows(m)
                }
                None => {
                    if !au_frames.is_empty() {
                        warnings.push(format!(
                            "{} 的显示名 {:?} 不在 {au_x}，位置回退 UnitSpawn.matrix",
                            spawn.unit_id, spawn.display_name
                        ));
                    }
                    au_fallbacks += 1;
                    Mat4::from_rows(spawn.matrix)
                }
            };
            let m = &models[model_idx];
            vertices_total += m.parts.iter().map(|p| p.vertices.len()).sum::<usize>();
            triangles_total += m.parts.iter().map(|p| p.indices.len() / 3).sum::<usize>();
            instances.push(Instance {
                model: model_idx,
                world,
                unit_id: spawn.unit_id.clone(),
                display_name: spawn.display_name.clone(),
                is_background: false,
            });
        }
        if instances.is_empty() {
            return Err(format!("没有任何单位 3D 模型加载成功（warnings: {} 条）", warnings.len()));
        }

        // ---- 场景背景：主场景 x（SCENE #1，通常 aa01_1_1.x）帧树 + SCENE #99 起的 3 组小行星 ----
        // docs/179 §5：组 i 的帧前缀 #(100+10i)（ast01_/ast02_/ast03_）、模型 mox #(101+10i)
        // （ob80A/ob81A/ob82A.mox，取 LOD0）、数量 #(105+10i)（5/10/15）。实例世界矩阵 = aa 帧
        // 世界矩阵（docs/182/185）；**未做**原版随机缩放/公转（SCENE #106..#109+10i 的 [0.8,1.1]
        // 等随机量与时间相位）——先按静态帧矩阵画，记 warning 口径见 info。
        let scene_x = stage
            .value("SCENE", 1)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
            .unwrap_or_else(|| "aa01_1_1.x".to_owned());
        let scene_frames = match read_frames(assets, &scene_x) {
            Ok(m) => m,
            Err(e) => {
                warnings.push(format!("场景 x {scene_x} 帧不可用（小行星/灯光帧受影响）：{e}"));
                HashMap::new()
            }
        };
        let bg_groups = stage
            .value("SCENE", 99)
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(0);
        let mut bg_instances = 0usize;
        for g in 0..bg_groups.min(8) {
            let base: u32 = 100 + 10 * (g as u32);
            let get = |n: u32| {
                stage
                    .value("SCENE", n)
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
            };
            let Some(prefix) = get(base) else {
                warnings.push(format!("SCENE #{base} 小行星组 {} 无帧前缀，跳过", g + 1));
                continue;
            };
            let Some(mox_name) = get(base + 1) else {
                warnings.push(format!("SCENE #{} 小行星组 {} 无 mox，跳过", base + 1, g + 1));
                continue;
            };
            let Some(count) = get(base + 5).and_then(|s| s.parse::<usize>().ok()).filter(|n| *n > 0 && *n <= 512) else {
                warnings.push(format!("SCENE #{} 小行星组 {} 数量非法，跳过", base + 5, g + 1));
                continue;
            };
            let cache_key = format!("bg:{}", mox_name.to_ascii_lowercase());
            let model_idx = if let Some(&i) = model_by_name.get(&cache_key) {
                i
            } else {
                match load_model(assets, &mox_name, &mut textures, &mut warnings, false) {
                    Ok(m) => {
                        let i = models.len();
                        models.push(m);
                        model_by_name.insert(cache_key, i);
                        i
                    }
                    Err(e) => {
                        warnings.push(format!("小行星组 {} 模型 {mox_name} 跳过：{e}", g + 1));
                        continue;
                    }
                }
            };
            for j in 1..=count {
                let frame_name = format!("{prefix}{j:02}");
                let Some(world) = scene_frames.get(&frame_name.to_ascii_uppercase()).copied() else {
                    warnings.push(format!("小行星帧 {frame_name} 不在 {scene_x}，跳过"));
                    continue;
                };
                let m = &models[model_idx];
                vertices_total += m.parts.iter().map(|p| p.vertices.len()).sum::<usize>();
                triangles_total += m.parts.iter().map(|p| p.indices.len() / 3).sum::<usize>();
                instances.push(Instance {
                    model: model_idx,
                    world: Mat4::from_rows(world),
                    unit_id: format!("bg:{frame_name}"),
                    display_name: frame_name,
                    is_background: true,
                });
                bg_instances += 1;
            }
        }

        // ---- 真实投影（SCENE #960 = fov_deg,near,far）----
        let scene_proj = stage
            .value("SCENE", 960)
            .ok_or_else(|| format!("{table_name} 缺 SCENE #960（投影）"))?;
        let proj = parse_triple(&scene_proj, "SCENE #960")?;
        if proj[0] <= 0.0 || proj[1] <= 0.0 || proj[2] <= proj[1] {
            return Err(format!("SCENE #960 非法：{scene_proj:?}"));
        }
        let fov_y_rad = proj[0].to_radians();

        // ---- 原版 cam1 首帧最小实现（docs/182 §6.1）----
        let ypr_raw = stage
            .value("STAGE", 11)
            .ok_or_else(|| format!("{table_name} 缺 STAGE #11（相机 yaw,pitch,distance）"))?;
        let ypr = parse_triple(&ypr_raw, "STAGE #11")?;
        let (yaw_deg, pitch_deg, distance) = (ypr[0], ypr[1], ypr[2]);
        if distance <= 0.0 {
            return Err(format!("STAGE #11 distance 必须 >0：{ypr_raw:?}"));
        }
        let focus_id = stage.value("STAGE", 10).unwrap_or_else(|| "MU103".to_owned());
        let focus = instances
            .iter()
            .find(|i| !i.is_background && i.unit_id.eq_ignore_ascii_case(focus_id.trim()))
            .ok_or_else(|| format!("STAGE #10 焦点单位 {focus_id:?} 没有成功加载 3D 实例"))?;
        let mut target = focus.world.transform_point([0.0, 0.0, 0.0]);
        // 行向量约定：目标世界矩阵第 2 行 = (0,1,0)·M（方向变换）。
        let up_raw = focus.world.transform_dir([0.0, 1.0, 0.0]);
        let up = if len3(up_raw) > 1e-6 { norm3(up_raw) } else { [0.0, 1.0, 0.0] };
        let yaw = yaw_deg.to_radians();
        let pitch = pitch_deg.to_radians();
        let forward = [pitch.cos() * yaw.sin(), -pitch.sin(), pitch.cos() * yaw.cos()];
        let mut eye = [
            target[0] - distance * forward[0],
            target[1] - distance * forward[1],
            target[2] - distance * forward[2],
        ];
        let mut camera = Camera3d::new(
            Mat4::look_at_lh(eye, target, up),
            fov_y_rad,
            proj[1],
            proj[2],
        );
        let mut cam_note = format!(
            "原版 cam1 首帧最小实现（焦点 {focus_id}，yaw={yaw_deg}° pitch={pitch_deg}° distance={distance}；未含 0xA4/r→d_min/碰撞/平滑）"
        );
        // 调试相机（仅 `--debug slg --camera cam2`；不影响正常首帧）：docs/182 §6.2 的 cam2 初值公式
        // （yaw=0, pitch=0.35π, d=119999, target=ringB 初值原点），用于观察全场景/小行星背景。
        if cam2_debug {
            let yaw2 = 0.0f32;
            let pitch2 = 0.35f32 * std::f32::consts::PI;
            let d2 = 119999.0f32;
            let f2 = [pitch2.cos() * yaw2.sin(), -pitch2.sin(), pitch2.cos() * yaw2.cos()];
            let t2 = [0.0f32, 0.0, 0.0];
            let e2 = [t2[0] - d2 * f2[0], t2[1] - d2 * f2[1], t2[2] - d2 * f2[2]];
            eye = e2;
            target = t2;
            camera = Camera3d::new(Mat4::look_at_lh(e2, t2, [0.0, 1.0, 0.0]), fov_y_rad, proj[1], proj[2]);
            cam_note = "--debug slg --camera cam2 调试（docs/182 cam2 初值公式 yaw=0 pitch=0.35π d=119999 target=原点；不是原版首帧路径，仅用于查看场景背景/小行星）".to_owned();
        }
        // 可交互相机初值（docs/182 §5）：cam1 = STAGE#11 + 焦点位置，min=100（原版按半径重算，数值 C；先取 100）/max=130000；
        // cam2 = yaw 0 / pitch 0.35π / d 119999 / target 原点 / min=30000 / max=130000。
        let cam1 = CamRig {
            yaw,
            pitch,
            dist: distance,
            target,
            min: 100.0,
            max: 130000.0,
        };
        let cam2 = CamRig {
            yaw: 0.0,
            pitch: 0.35 * std::f32::consts::PI,
            dist: 119999.0,
            target: [0.0, 0.0, 0.0],
            min: 30000.0,
            max: 130000.0,
        };
        let cam2_active = cam2_debug;

        // ---- 太空元素（近似；只读真实资产；仅 0x0111 有 ao 帧）----
        // 0x0121 的 SCENE #51 无 ao 帧文件（ao01_2_1.x 不在容器里），按约定不启用、不加 warning。
        let mut space: Vec<SpaceElement> = Vec::new();
        if payload == 0x0111 {
            load_space_elements(
                &stage,
                &|name| assets.read_path(name),
                &mut textures,
                &mut warnings,
                &mut space,
            );
        }
        let space_note = if payload != 0x0111 {
            "太空元素近似未启用（仅 0x0111）".to_owned()
        } else if space.is_empty() {
            "太空元素近似未启用（资产缺失/解析失败，见 warning）".to_owned()
        } else {
            let parts: Vec<String> = space
                .iter()
                .map(|e| match e.kind {
                    SpaceKind::Planet => format!(
                        "行星 planet_01（{}，{}×{} 世界单位 5000×5000 来自 mox [Mesh] #4/#5，语义未证；普通 alpha）",
                        e.texture_key.trim_start_matches("space:"),
                        e.world_size[0],
                        e.world_size[1]
                    ),
                    SpaceKind::Flare => format!(
                        "CFlare 光斑 frea_01（{}，{}×{} 世界单位 60000×30000 来自 mox [Mesh] #4/#5，语义未证；加法混合整张 64×64 BMP，仅中心单张、非原版多组/动画）",
                        e.texture_key.trim_start_matches("space:"),
                        e.world_size[0],
                        e.world_size[1]
                    ),
                })
                .collect();
            format!(
                "太空元素近似（2D 公告板按世界点投影，非真 3D billboard/CFlare）：{}",
                parts.join(" + ")
            )
        };

        // ---- 真实灯光（颜色 docs/179 §4.3；方向 = Light 帧世界矩阵第 3 行，docs/183 §3）----
        let light_frames = &scene_frames;
        let l1n = stage.value("SCENE", 10).unwrap_or_else(|| "Light1".to_owned());
        let l2n = stage.value("SCENE", 30).unwrap_or_else(|| "Light2".to_owned());
        let dir_from = |name: &str| {
            light_frames
                .get(&name.trim().to_ascii_uppercase())
                .map(|m| norm3([m[8], m[9], m[10]]))
        };
        let d1 = dir_from(&l1n).unwrap_or([0.35, 0.45, -0.82]);
        let d2 = dir_from(&l2n).unwrap_or([-0.55, -0.25, -0.80]);
        let lights = [
            Light3d {
                direction: norm3(d1),
                diffuse: [1.0, 1.0, 1.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0],
            },
            Light3d {
                direction: norm3(d2),
                diffuse: [0.0, 85.0 / 255.0, 107.0 / 255.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [0.0, 0.0, 0.0],
            },
        ];

        // ---- M2 0x1002 真实 CEffect 静态网格（oe130A01 星芒 / oe130A02 束身 / oe521A01..06 命中连播）----
        // 独立于 `models`（不改变既有单位/小行星模型计数与绘制）；加载失败只记 warning，
        // 对应特效在 `draw_effects` 里自然跳过，不影响默认 M1 画面。
        let mut fx_models: Vec<ModelCpu> = Vec::new();
        let mut fx_loaded: Vec<String> = Vec::new();
        let fx_beam = load_fx_model(
            assets,
            FX_BEAM_MOX,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        let fx_beam_body = load_fx_model(
            assets,
            FX_BEAM_BODY_MOX,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        // 命中 CEffect（id 520）：读真实 `oe521A.tbl`（Effect0..N → oe521A01..06.mox + 起始/淡入/保持/淡出秒数）。
        let stages_result = assets
            .read_path(FX_HIT_TABLE)
            .map_err(|e| format!("读不到 {FX_HIT_TABLE}：{e}"))
            .and_then(|b| parse_fx_stages(&b, FX_HIT_TABLE));
        let stages: Vec<FxHitStage> = match stages_result {
            Ok((stages, notes)) => {
                warnings.extend(notes);
                stages
            }
            Err(e) => {
                warnings.push(format!(
                    "[M2 特效] {e}；命中特效回退单段 {FX_HIT_FALLBACK_MOX} {FX_HIT_FALLBACK_LIFETIME}s"
                ));
                vec![FxHitStage {
                    mox: FX_HIT_FALLBACK_MOX.to_owned(),
                    start: 0.0,
                    fade_in: 0.0,
                    hold: 0.0,
                    fade_out: FX_HIT_FALLBACK_LIFETIME,
                }]
            }
        };
        let mut fx_hits: Vec<FxHitSlot> = Vec::new();
        for stage in stages {
            let model = load_fx_model(
                assets,
                &stage.mox,
                &mut fx_models,
                &mut textures,
                &mut warnings,
                &mut fx_loaded,
            );
            let (base_scale, motion) = match model {
                Some(i) => {
                    let ext = model_max_extent(&fx_models[i]);
                    match (ext, fx_models[i].motion.as_ref().map(|m| m.peak_scalar())) {
                        // 真实 motion（docs/223）：局部 quad ±160，展示基线按 motion scale 峰值归一
                        // （峰值 footprint = 110×1.4 = 154 世界单位）；尺寸/旋转/位移全由关键帧驱动。
                        (Some(ext), Some(peak)) => (
                            FX_HIT_TARGET_HALF_EXTENT * FX_HIT_PEAK_GROWTH / (ext * peak),
                            true,
                        ),
                        // 静态首帧回退：旧归一化 + 旧版 (0.75+0.65k) 增长。
                        (Some(ext), None) => (FX_HIT_TARGET_HALF_EXTENT / ext, false),
                        (None, peak) => (FX_HIT_BASE_SCALE, peak.is_some()),
                    }
                }
                None => (FX_HIT_BASE_SCALE, false),
            };
            fx_hits.push(FxHitSlot {
                stage,
                model,
                base_scale,
                motion,
            });
        }
        let fx_hit_life = hit_sequence_lifetime(&fx_hits);
        let fx_hit_loaded = fx_hits.iter().filter(|s| s.model.is_some()).count();
        // docs/224：击毁二次爆炸（真实 oe050A.tbl → A01/A02 网格+motion + A03 粒子图集近似）。
        // 加载在命中 6 段之后 → fx_models 0..7 原有下标不变，新模型追加在 8..。
        let (fx_kills, fx_kill_fireball) = load_kill_fx(
            assets,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        let fx_kill_life = hit_sequence_lifetime(&fx_kills);
        let fx_kill_mesh_loaded = fx_kills.iter().filter(|s| s.model.is_some()).count();
        let fx_kill_frames = fx_kill_fireball
            .as_ref()
            .map(|f| f.frame_models.len())
            .unwrap_or(0);
        let fx_kill_p_interval = fx_kill_fireball
            .as_ref()
            .map(|f| f.emitter.interval)
            .unwrap_or(0.0);
        let fx_kill_p_radius = fx_kill_fireball
            .as_ref()
            .map(|f| f.emitter.radius_random)
            .unwrap_or(0.0);
        let fx_kill_p_angles = fx_kill_fireball
            .as_ref()
            .map(|f| f.emitter.euler_random_deg)
            .unwrap_or([0.0, 0.0]);
        let fx_kill_p_fade = fx_kill_fireball
            .as_ref()
            .map(|f| (f.particle.fade_in, f.particle.hold, f.particle.fade_out))
            .unwrap_or((0.0, 0.0, 0.0));
        let fx_kill_p_count = fx_kill_fireball
            .as_ref()
            .map(|f| f.emission_count())
            .unwrap_or(0);
        let fx_kill_p_scale = fx_kill_fireball
            .as_ref()
            .map(|f| f.display_scale)
            .unwrap_or(0.0);
        let fx_motion_loaded = fx_models.iter().filter(|m| m.motion.is_some()).count();
        let mut fx_note = if fx_loaded.is_empty() {
            "M2 0x1002 CEffect 静态特效未启用（资产缺失/解析失败，见 warning）".to_owned()
        } else {
            format!(
                "M2 0x1002 CEffect 真实 motion 关键帧近似（真实资产 {}；其中 {} 个绑定真实 *_motion_0.x：rotation 四元数 nlerp / scale / translation，t=秒、首帧前夹首值、末帧后夹末帧不循环；命中 oe521A.tbl {} 段中 {} 段加载，按真实表起始/淡入/保持/淡出时序连播 {:.3}s，各段 t_local=age−start 共用同一时钟采样（A01–03 为 1 AnimSet 含 3 Animation / 0.266s，A04–06 为 1 Animation / 0.600s）；束身 oe130A02 沿屏幕光束方向铺 {} 段、局部时间=progress×3.0s（0.5s 后夹末帧）；击毁二次爆炸 oe050A.tbl {} 段中 {} 段网格加载（oe050A01/oe050A02 真实网格+motion；oe050A03 真实粒子发射器近似：{} 帧图集 oe050U00.bmp 4×4/每帧 0.064s，[Emitter] type0 每 {:.3}s 发 1 个、球半径 rand×{:.0}、随机欧拉角 {:.0}°/{:.0}°，[Particle] type0 fade_in {:.2}/hold {:.2}/fade_out {:.2}s、初缩放抖动/缩放速度/速度/角度全 0 → 出生后静止；固定种子 SplitMix64 随机点每击毁 {} 粒子、稳态最多 8 并发，帧15 整格纯黑跳过；quad×{:.1}=300 全宽:偏移半径≤150=2:1 展示归一），表总寿命 {:.3}s，仅真实 0x1002 命中击毁触发一次；3D 加法混合；展示基线按 motion 峰值归一，粒子发射器为固定种子静止多粒子展示近似（非原版 RNG/发射时钟逐位），未实现原版混合/音效，非 1:1）",
                fx_loaded.join(" + "),
                fx_motion_loaded,
                fx_hits.len(),
                fx_hit_loaded,
                fx_hit_life,
                FX_BEAM_BODY_SEGMENTS,
                fx_kills.len(),
                fx_kill_mesh_loaded,
                fx_kill_frames,
                fx_kill_p_interval,
                fx_kill_p_radius,
                fx_kill_p_angles[0],
                fx_kill_p_angles[1],
                fx_kill_p_fade.0,
                fx_kill_p_fade.1,
                fx_kill_p_fade.2,
                fx_kill_p_count,
                fx_kill_p_scale,
                fx_kill_life
            )
        };
        // docs/233：WE200 普通机关炮真实 CEffect（独立于 0x1002；模型追加在 fx_models 末尾 26..）。
        let (fx_we200_muzzle, fx_we200_hits, fx_we200_hit_atlas, fx_we200_note) = load_we200_fx(
            assets,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        fx_note.push('；');
        fx_note.push_str(&fx_we200_note);
        // docs/237：WE202 槽3 枪口/命中真实 CEffect（独立于 WE200；命中复用 fx_kills/fx_kill_fireball）。
        let (fx_we202_muzzle, fx_we202_note) = load_we202_fx(
            assets,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        fx_note.push('；');
        fx_note.push_str(&fx_we202_note);
        // docs/238：WE202 真实弹体（仅 debug m2heavy loader 传 load_missile=true → 追加到末尾；
        // 默认/旧路线不加载、不改变旧 31 个下标/旧绘制）。
        let (fx_we202_missile, fx_we202_missile_note) = if load_missile {
            load_we202_missile_layer(assets, &mut fx_models, &mut textures, &mut warnings)
        } else {
            (
                None,
                "WE202 真实弹体仅 debug m2heavy 加载（本路线不加载/不绘制弹体）".to_owned(),
            )
        };
        fx_note.push('；');
        fx_note.push_str(&fx_we202_missile_note);
        // docs/245：WE670 枪口/命中 + MU101 击毁真实 CEffect（仅 debug-tools；默认/旧路线加载但
        // 永不产生可视输入 → 0 draw、0 像素变化）。追加在既有 fx_models 之后，旧下标不变。
        let (
            fx_we670_muzzle_slots,
            fx_we670_hit_slots,
            fx_we670_hit_atlas,
            fx_mu101_destroy_slots,
            fx_mu101_destroy_atlas,
            fx_we670_note,
        ) = load_we670_fx(
            assets,
            &mut fx_models,
            &mut textures,
            &mut warnings,
            &mut fx_loaded,
        );
        fx_note.push('；');
        fx_note.push_str(&fx_we670_note);

        let unit_instances = instances.iter().filter(|i| !i.is_background).count();
        let draws = models.iter().map(|m| m.parts.len()).sum::<usize>();
        let skeleton_models = models.iter().filter(|m| m.skeleton.is_some()).count();
        let skeleton_note = format!(
            "模型骨架合并 {}/{}（mox [Mesh] #Frame → *_frame.x 的世界矩阵放置子网格：炮塔/激光器/机炮不再画在舰体原点；无骨架或任一 part 的 Frame 不在骨架里则回退静态矩阵，docs/228）",
            skeleton_models,
            models.len()
        );
        let info = format!(
            "真实 3D 已接：单位实例 {}（AW {} + EF {}），背景小行星 {} 实例（{} 组，aa 帧矩阵，未含随机缩放/公转），模型 {}，draws {}，展开顶点 {}，三角 {}；相机={}（eye=[{:.2},{:.2},{:.2}] target=[{:.2},{:.2},{:.2}] up=[{:.2},{:.2},{:.2}]，fovY={}° near={} far={}）；灯光方向=Light 帧世界矩阵第3行（L1=[{:.4},{:.4},{:.4}] L2=[{:.4},{:.4},{:.4}]）；{}；{}；{}；M1 规则与占位 HUD 仍在（非 1:1）",
            unit_instances,
            stage.aw_units.len(),
            stage.ef_units.len(),
            bg_instances,
            bg_groups,
            models.len(),
            draws,
            vertices_total,
            triangles_total,
            cam_note,
            eye[0], eye[1], eye[2],
            target[0], target[1], target[2],
            up[0], up[1], up[2],
            proj[0], proj[1], proj[2],
            lights[0].direction[0], lights[0].direction[1], lights[0].direction[2],
            lights[1].direction[0], lights[1].direction[1], lights[1].direction[2],
            space_note,
            fx_note,
            skeleton_note,
        );

        Ok(Self {
            models,
            instances,
            textures,
            camera,
            eye,
            target,
            cam1,
            cam2,
            cam2_active,
            fov_y_rad,
            near: proj[1],
            far: proj[2],
            lights,
            gpu_models: Vec::new(),
            gpu_textures: HashMap::new(),
            uploaded: false,
            warnings,
            info,
            vertices: vertices_total,
            triangles: triangles_total,
            draws,
            au_hits,
            au_fallbacks,
            space,
            fx_models,
            fx_beam,
            fx_beam_body,
            fx_hits,
            fx_kills,
            fx_kill_fireball,
            fx_we200_muzzle,
            fx_we200_hits,
            fx_we200_hit_atlas,
            fx_we200_draws_last: 0,
            fx_we202_muzzle,
            fx_we202_draws_last: 0,
            fx_we670_muzzle: fx_we670_muzzle_slots,
            fx_we670_hits: fx_we670_hit_slots,
            fx_we670_hit_atlas: fx_we670_hit_atlas,
            fx_mu101_destroy: fx_mu101_destroy_slots,
            fx_mu101_destroy_atlas,
            fx_we670_draws_last: 0,
            fx_we202_missile,
            fx_we202_missile_draws_last: 0,
            fx_gunfight_kill_draws_last: 0,
            fx_gpu_models: Vec::new(),
            fx_draws_last: 0,
            fx_view_zoom: 1.0,
            turret_poses: HashMap::new(),
            turret_overlay_draws: 0,
        })
    }

    fn active_rig(&self) -> &CamRig {
        if self.cam2_active {
            &self.cam2
        } else {
            &self.cam1
        }
    }

    fn active_rig_mut(&mut self) -> &mut CamRig {
        if self.cam2_active {
            &mut self.cam2
        } else {
            &mut self.cam1
        }
    }

    fn rebuild_camera(&mut self) {
        let rig = *self.active_rig();
        let forward = forward_from_ypr(rig.yaw, rig.pitch);
        let target = rig.target;
        let eye = [
            target[0] - rig.dist * forward[0],
            target[1] - rig.dist * forward[1],
            target[2] - rig.dist * forward[2],
        ];
        self.eye = eye;
        self.target = target;
        self.camera = Camera3d::new(
            Mat4::look_at_lh(eye, target, [0.0, 1.0, 0.0]),
            self.fov_y_rad,
            self.near,
            self.far,
        );
    }

    /// 键盘方向键 / 鼠标 pgcpad1 拖动（docs/185 §4 / `sub_44E6B0`）：
    /// `a2 → yaw`、`a3 → pitch`（每单位 ×0.005；pitch 限 |p|<0.4π；yaw >2π 时 fmod 2π）。
    pub(super) fn rotate_camera(&mut self, a2: f32, a3: f32) {
        let rig = self.active_rig_mut();
        apply_rotate(&mut rig.yaw, &mut rig.pitch, a2, a3);
        self.rebuild_camera();
    }

    /// 小键盘 2/4/6/8 / 鼠标 pgcpad0 拖动（docs/182 §4.3 / `sub_44E2F0`）：
    /// a2=横向、a3=纵向（鼠标传 `dx, -dy`）。只平移 ringB 的 x/z；地图边界 clamp 未实现（C）。
    pub(super) fn pan_camera(&mut self, a2: f32, a3: f32) {
        let rig = *self.active_rig();
        let forward = forward_from_ypr(rig.yaw, rig.pitch);
        let mut target = rig.target;
        apply_pan(&mut target, forward, rig.dist, a2, a3);
        self.active_rig_mut().target = target;
        self.rebuild_camera();
    }

    /// 小键盘 ± / 滚轮：`sub_44E080`（a=+96 拉远 / −96 拉近），夹到 min/max。
    pub(super) fn zoom_camera(&mut self, a: f32) {
        let rig = self.active_rig_mut();
        let mut d = rig.dist;
        apply_zoom(&mut d, rig.min, rig.max, a);
        rig.dist = d;
        self.rebuild_camera();
    }

    /// 是否当前为 cam2（`battle+7816`）。供测试/日志。
    #[allow(dead_code)]
    pub(super) fn camera_is_cam2(&self) -> bool {
        self.cam2_active
    }

    /// `C` 键切 cam1↔cam2（docs/185 §4 / docs/182 §5.2 `sub_42DA20`）。
    ///
    /// 原版：翻 `battle+7816`，把当前相机的 eye 压入另一相机 ringA 历史后切换指针；两套相机
    /// 各自的 yaw/pitch/distance/ringB 保留。本实现无 ringA/ringB 平滑环：切到 cam2 时把
    /// `cam2.target` 设为当前 cam1 的焦点 target（= MU103；原版 cam2 的 ringB 下一帧由焦点 p
    /// 压入），cam2 的 yaw/pitch/distance 用它自己的状态（初值 0 / 0.35π / 119999）；切回 cam1
    /// 恢复 cam1 上次的交互状态（旋转/缩放/平移保留）。返回值 = 现在是否 cam2。
    pub(super) fn toggle_camera(&mut self) -> bool {
        let now_cam2 = !self.cam2_active;
        if now_cam2 {
            self.cam2.target = self.cam1.target;
        }
        self.cam2_active = now_cam2;
        self.rebuild_camera();
        now_cam2
    }

    /// 供测试/诊断：当前相机状态（yaw,pitch,distance,target）。
    #[allow(dead_code)]
    pub(super) fn camera_pose(&self) -> (f32, f32, f32, [f32; 3]) {
        let rig = *self.active_rig();
        (rig.yaw, rig.pitch, rig.dist, rig.target)
    }

    /// 读某个单位 3D 实例当前世界矩阵（行主序 16 float）。
    ///
    /// 门：docs/254 收窄到 `slg-real`（`debug-tools` ⇒ `slg-real`）。默认可玩流程的
    /// MU101→MU201 接近步（`scene.rs::m1_real_approach_step`）把移动结果写回 3D 实例、
    /// 让真实 3D 渲染看到 MU101 机动，所以规则层（`slg-real`）就需要这两个访问器；
    /// 其余 debug 夹具（相机/包围球/预览快照）仍在 `debug-tools` 门里。
    /// 0x0111 的实例来自 au 帧（`GA002`/`ENEMY01`）——也就是原版 `CUnit` 出生世界矩阵的真源
    /// （docs/179：`+4` 显示名命中 au 帧时不用 `#105` 兜底矩阵）；移动子集从它取初始 P/朝向。
    #[cfg(feature = "slg-real")]
    pub(super) fn debug_unit_world_rows(&self, unit_id: &str) -> Option<[f32; 16]> {
        let i = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == unit_id)?;
        let mut out = [0.0_f32; 16];
        for r in 0..4 {
            for c in 0..4 {
                out[r * 4 + c] = self.instances[i].world.rows[r][c];
            }
        }
        Some(out)
    }

    /// 把单位的 3D 世界矩阵写成
    ///
    /// 门：docs/254 收窄到 `slg-real`（同 [`Self::debug_unit_world_rows`]）。
    /// `rows[0..3] = rot（前三行 3×3，第 4 列 0）`、`rows[3] = [pos, 1]`（单位置入）。
    /// `rot` 来自移动子集旋转后的朝向矩阵（与 `M1Unit` 同步）。返回 false = 找不到实例。
    #[cfg(feature = "slg-real")]
    pub(super) fn debug_set_unit_world(
        &mut self,
        unit_id: &str,
        rot: [[f32; 3]; 3],
        pos: [f32; 3],
    ) -> bool {
        let Some(i) = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == unit_id)
        else {
            return false;
        };
        let w = &mut self.instances[i].world;
        for r in 0..3 {
            w.rows[r] = [rot[r][0], rot[r][1], rot[r][2], 0.0];
        }
        w.rows[3] = [pos[0], pos[1], pos[2], 1.0];
        true
    }

    /// docs/247（仅 preview）：设置某单位的预览炮塔姿态（`479560` 累积角 → 画面里真实炮塔子网格）。
    ///
    /// 只有 `preview=true` 的 EF 还击火控调用它；`yaw/pitch` 两轴都为 0 时**移除**该条目
    /// （等价于「不覆盖」）。默认局/旧 m2approach/m2gunfight/m2heavy 从不调用 → 表恒空 →
    /// `draw` 逐字节走旧路径。返回是否留下了覆盖条目（诊断/日志用）。
    pub(super) fn set_preview_turret_pose(&mut self, unit_id: &str, yaw: f32, pitch: f32) -> bool {
        if !(yaw.is_finite() && pitch.is_finite()) {
            self.turret_poses.remove(unit_id);
            return false;
        }
        if yaw.abs() <= 1e-6 && pitch.abs() <= 1e-6 {
            self.turret_poses.remove(unit_id);
            return false;
        }
        self.turret_poses.insert(unit_id.to_owned(), TurretPose { yaw, pitch });
        true
    }

    /// docs/247：清掉全部预览炮塔姿态（预览退出/快照恢复时用；之后 `draw` 回到旧路径）。
    pub(super) fn clear_preview_turret_pose(&mut self) {
        self.turret_poses.clear();
        self.turret_overlay_draws = 0;
    }

    /// docs/247：该单位当前是否留有预览炮塔覆盖（单测/诊断）。
    pub(super) fn preview_turret_pose(&self, unit_id: &str) -> Option<TurretPose> {
        self.turret_poses.get(unit_id).copied()
    }

    /// docs/247：最近一次 `draw` 里施加了炮塔旋转的 part 数（单测/日志；默认 0）。
    pub(super) fn turret_overlay_draws(&self) -> usize {
        self.turret_overlay_draws
    }

    /// docs/247：该单位实例的炮塔枢轴（模型空间；无炮塔节点/无实例 → None）。
    pub(super) fn turret_pivot(&self, unit_id: &str) -> Option<[f32; 3]> {
        let inst = self
            .instances
            .iter()
            .find(|i| !i.is_background && i.unit_id == unit_id)?;
        self.models
            .get(inst.model)
            .and_then(|m| m.turret.as_ref())
            .map(|t| t.pivot)
    }

    /// docs/247：该单位实例模型里属于炮塔子树的 part 数（`draw` 每帧会给这些 part 乘旋转；
    /// 0 = 没有可转 part）。日志/单测用，与 `turret_overlay_draws`（上一帧实际施加数）不同：
    /// 后者在 `sprites()` 阶段还没跑本帧 `draw`，直接读会读到 0。
    pub(super) fn turret_part_count(&self, unit_id: &str) -> usize {
        let Some(inst) = self
            .instances
            .iter()
            .find(|i| !i.is_background && i.unit_id == unit_id)
        else {
            return 0;
        };
        self.models
            .get(inst.model)
            .and_then(|m| m.turret.as_ref())
            .map(|t| t.parts.iter().filter(|b| **b).count())
            .unwrap_or(0)
    }

    /// docs/247（仅 debug-tools）：玩家真实战斗预览返回时，按 4×4 行主序世界矩阵原样写回实例
    /// （快照来自 [`Self::debug_unit_world_rows`]；比 `debug_set_unit_world` 多保留第 4 列/第 4 行）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_restore_unit_world_rows(&mut self, unit_id: &str, rows: &[f32; 16]) -> bool {
        let Some(i) = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == unit_id)
        else {
            return false;
        };
        for r in 0..4 {
            for c in 0..4 {
                self.instances[i].world.rows[r][c] = rows[r * 4 + c];
            }
        }
        true
    }

    /// docs/241（仅 debug-tools）：拍下两套相机 rig + active 状态（预览取景会每 tick 覆写它们）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_camera_snapshot(&self) -> Option<SlgCameraSnapshot> {
        Some(SlgCameraSnapshot {
            cam1: self.cam1,
            cam2: self.cam2,
            cam2_active: self.cam2_active,
        })
    }

    /// docs/241（仅 debug-tools）：恢复相机 rig + active 并重建相机（eye/target/camera 全由 rig
    /// 重算）。返回恢复后 active 相机是否 cam2（日志/测试用）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_restore_camera(&mut self, snap: SlgCameraSnapshot) -> bool {
        self.cam1 = snap.cam1;
        self.cam2 = snap.cam2;
        self.cam2_active = snap.cam2_active;
        self.rebuild_camera();
        self.cam2_active
    }

    /// 仅 `--cam-script m2approach`（debug-tools）：**双舰自动取景**（docs/227）。
    /// 每帧在 MU101 真实移动后调用：以两舰当前世界 AABB 并集中心为目标、固定原版 cam1 首帧朝向
    /// yaw=125° / pitch=−16°，按并集 8 角点投影进 NDC 边距 0.86 反算最小距离；cam1/cam2 同设，
    /// 不切 active 相机。仅 debug 取景，不改规则/默认相机初值。返回 None = 实例/包围盒非法。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2approach(
        &mut self,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M2ApproachView> {
        const LOGICAL: (u32, u32) = (640, 480);
        let oi = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == owner_id)?;
        let ti = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == target_id)?;
        if oi == ti {
            return None;
        }
        let owner_pos = self.instances[oi].world.transform_point([0.0; 3]);
        let target_pos = self.instances[ti].world.transform_point([0.0; 3]);
        let (omin, omax) = self.debug_instance_world_bounds(oi)?;
        let (tmin, tmax) = self.debug_instance_world_bounds(ti)?;
        let mut bmin = [0.0_f32; 3];
        let mut bmax = [0.0_f32; 3];
        for a in 0..3 {
            bmin[a] = omin[a].min(tmin[a]);
            bmax[a] = omax[a].max(tmax[a]);
        }
        let target = [
            (bmin[0] + bmax[0]) * 0.5,
            (bmin[1] + bmax[1]) * 0.5,
            (bmin[2] + bmax[2]) * 0.5,
        ];
        let corners = [
            [bmin[0], bmin[1], bmin[2]],
            [bmin[0], bmin[1], bmax[2]],
            [bmin[0], bmax[1], bmin[2]],
            [bmin[0], bmax[1], bmax[2]],
            [bmax[0], bmin[1], bmin[2]],
            [bmax[0], bmin[1], bmax[2]],
            [bmax[0], bmax[1], bmin[2]],
            [bmax[0], bmax[1], bmax[2]],
        ];
        let pitch = M2WATCH_PITCH_DEG.to_radians();
        let tan_y = (self.fov_y_rad * 0.5).tan();
        let tan_x = tan_y * (LOGICAL.0 as f32 / LOGICAL.1 as f32);
        if !(tan_y.is_finite() && tan_y > 0.0 && tan_x.is_finite() && tan_x > 0.0) {
            return None;
        }
        let max_dist = self.cam1.max.min(self.cam2.max);
        let min_dist = (self.near * 4.0).min(max_dist);
        // 首选原版 cam1 首帧朝向 125°；不可行才依次退到 90/60/45°（同 m2watch 候选表）。
        let mut chosen: Option<(f32, f32)> = None;
        for &yaw_deg in M2WATCH_YAW_CANDIDATES_DEG.iter() {
            let c = evaluate_m2watch_yaw(
                yaw_deg, pitch, target, &corners, owner_pos, target_pos, tan_x, tan_y,
                self.near, min_dist, max_dist,
            );
            if let Some(d) = c.dist {
                chosen = Some((yaw_deg, d));
                break;
            }
        }
        let (yaw_deg, dist) = chosen?;
        self.set_framing_cameras(yaw_deg.to_radians(), pitch, dist, target);
        let (ndc_bounds, screen_bounds) = self.framing_screen_bounds(&corners, LOGICAL)?;
        Some(M2ApproachView {
            target,
            yaw_deg,
            pitch_deg: M2WATCH_PITCH_DEG,
            dist,
            ndc_bounds,
            screen_bounds,
        })
    }

    /// 仅 `--cam-script m2approach`（debug-tools）：**单舰追尾取景**（APPROACH 早段，两舰相距太远
    /// 双舰取景只剩几个像素时用）。只框 MU101 自己的世界 AABB，固定 yaw=125°/pitch=−16°，
    /// 角点落在 NDC `±0.50`（避开顶部 debug 横幅、左列 HUD 槽与底部控制台）；cam1/cam2 同设。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2approach_chase(
        &mut self,
        owner_id: &str,
    ) -> Option<M2ApproachView> {
        const LOGICAL: (u32, u32) = (640, 480);
        const HALF_MARGIN: f32 = 0.50;
        let oi = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == owner_id)?;
        let owner_pos = self.instances[oi].world.transform_point([0.0; 3]);
        let (omin, omax) = self.debug_instance_world_bounds(oi)?;
        let target = [
            (omin[0] + omax[0]) * 0.5,
            (omin[1] + omax[1]) * 0.5,
            (omin[2] + omax[2]) * 0.5,
        ];
        let corners = [
            [omin[0], omin[1], omin[2]],
            [omin[0], omin[1], omax[2]],
            [omin[0], omax[1], omin[2]],
            [omin[0], omax[1], omax[2]],
            [omax[0], omin[1], omin[2]],
            [omax[0], omin[1], omax[2]],
            [omax[0], omax[1], omin[2]],
            [omax[0], omax[1], omax[2]],
        ];
        let yaw_deg = M2WATCH_YAW_CANDIDATES_DEG[0];
        let pitch = M2WATCH_PITCH_DEG.to_radians();
        let tan_y = (self.fov_y_rad * 0.5).tan();
        let tan_x = tan_y * (LOGICAL.0 as f32 / LOGICAL.1 as f32);
        if !(tan_y.is_finite() && tan_y > 0.0 && tan_x.is_finite() && tan_x > 0.0) {
            return None;
        }
        let max_dist = self.cam1.max.min(self.cam2.max);
        let min_dist = (self.near * 4.0).min(max_dist);
        let c = evaluate_framing_yaw(
            yaw_deg, pitch, target, &corners, &[(owner_pos, owner_pos)], tan_x, tan_y,
            self.near, min_dist, max_dist, HALF_MARGIN, HALF_MARGIN,
        );
        let dist = c.dist?;
        self.set_framing_cameras(yaw_deg.to_radians(), pitch, dist, target);
        let (ndc_bounds, screen_bounds) = self.framing_screen_bounds(&corners, LOGICAL)?;
        Some(M2ApproachView {
            target,
            yaw_deg,
            pitch_deg: M2WATCH_PITCH_DEG,
            dist,
            ndc_bounds,
            screen_bounds,
        })
    }

    /// docs/227（仅 debug-tools）：`--cam-script m2approach` 的**过肩双舰取景**。真实首轮机位评估：
    /// 「按并集 AABB 反算最小距离」在 4000 距离把两舰缩成 ~5px 小点（画面近乎全黑）；
    /// 改为：相机在 MU101 后上方、沿 MU101→MU201 方向的右侧偏移处（eye = P − dir·BACK + right·SIDE + up·UP），
    /// 看向 MU101 前方 `LOOK` 处的点；由 E→L 反算 yaw/pitch/dist 写入 cam1/cam2（仅 debug 取景）。
    /// MU101 始终在画面中部偏左下且大而清，MU201 在其右上方同框（远处是小点、随距离缩小变大），
    /// 两舰不互相遮挡。BACK/SIDE/UP/LOOK 都是显示用常数（世界单位），**不是**原版相机规则。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2approach_shoulder(
        &mut self,
        owner_id: &str,
        target_id: &str,
    ) -> Option<M2ApproachView> {
        const LOGICAL: (u32, u32) = (640, 480);
        const BACK: f32 = 240.0;
        const SIDE: f32 = 60.0;
        const UP: f32 = 36.0;
        const LOOK: f32 = 90.0;
        let oi = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == owner_id)?;
        let ti = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == target_id)?;
        if oi == ti {
            return None;
        }
        let p = self.instances[oi].world.transform_point([0.0; 3]);
        let t = self.instances[ti].world.transform_point([0.0; 3]);
        let mut dir = [t[0] - p[0], 0.0, t[2] - p[2]];
        let len = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
        if !(len.is_finite() && len > 1e-3) {
            return None;
        }
        dir[0] /= len;
        dir[2] /= len;
        // right = up × dir（水平右手侧；y 向上）。
        let right = [dir[2], 0.0, -dir[0]];
        let eye = [
            p[0] - dir[0] * BACK + right[0] * SIDE,
            p[1] + UP,
            p[2] - dir[2] * BACK + right[2] * SIDE,
        ];
        let look = [p[0] + dir[0] * LOOK, p[1], p[2] + dir[2] * LOOK];
        let mut fwd = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
        let d = (fwd[0] * fwd[0] + fwd[1] * fwd[1] + fwd[2] * fwd[2]).sqrt();
        if !(d.is_finite() && d > 1e-3) {
            return None;
        }
        fwd = [fwd[0] / d, fwd[1] / d, fwd[2] / d];
        // forward_from_ypr：f = (cos p·sin y, −sin p, cos p·cos y) → y=atan2(f.x,f.z)、pitch=−asin(f.y)。
        let yaw = fwd[0].atan2(fwd[2]);
        let pitch = -fwd[1].asin();
        self.set_framing_cameras(yaw, pitch, d, look);
        let (omin, omax) = self.debug_instance_world_bounds(oi)?;
        let (tmin, tmax) = self.debug_instance_world_bounds(ti)?;
        let mut corners: Vec<[f32; 3]> = Vec::with_capacity(16);
        for (mn, mx) in [(omin, omax), (tmin, tmax)] {
            for k in 0..8 {
                corners.push([
                    if k & 1 == 0 { mn[0] } else { mx[0] },
                    if k & 2 == 0 { mn[1] } else { mx[1] },
                    if k & 4 == 0 { mn[2] } else { mx[2] },
                ]);
            }
        }
        let (ndc_bounds, screen_bounds) = self.framing_screen_bounds(&corners, LOGICAL)?;
        Some(M2ApproachView {
            target: look,
            yaw_deg: yaw.to_degrees(),
            pitch_deg: pitch.to_degrees(),
            dist: d,
            ndc_bounds,
            screen_bounds,
        })
    }

    /// docs/233（**仅 debug `m2approach` 的新增特效截图 09/10**）：WE200 枪口/命中 CEffect 近景机位。
    ///
    /// 真实 WE200 CEffect 按真实资产尺度绘制（枪口峰值 13.5、命中火球 8/16 世界单位）：命中发生在
    /// 远距过肩机位下只有几个像素。不改默认/旧路线相机，也不放大资产冒充；只在首次 FIRE/HIT 后
    /// 的 1–2 个 tick 里把相机临时挪到 `at` 附近（由 `SlgScene::debug_m2approach_step` 调用，
    /// 下一 tick 即恢复标准过肩/追尾取景）：
    ///   eye = at − dir·back + right·side + up·lift，look = at（right = up×dir）。
    /// 返回 `Some((eye, look, dist))`；退化输入 → None（不改相机）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2approach_fx_closeup(
        &mut self,
        at: [f32; 3],
        dir: [f32; 3],
        up: [f32; 3],
        back: f32,
        side: f32,
        lift: f32,
    ) -> Option<([f32; 3], [f32; 3], f32)> {
        if !at.iter().all(|x| x.is_finite()) || len3(dir) < 1e-6 {
            return None;
        }
        let d = norm3(dir);
        let mut upright = if len3(up) > 1e-6 { norm3(up) } else { [0.0, 1.0, 0.0] };
        let mut right = cross3(upright, d);
        if len3(right) < 1e-4 {
            upright = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
            right = cross3(upright, d);
        }
        let r = norm3(right);
        let eye = [
            at[0] - d[0] * back + r[0] * side + upright[0] * lift,
            at[1] - d[1] * back + r[1] * side + upright[1] * lift,
            at[2] - d[2] * back + r[2] * side + upright[2] * lift,
        ];
        let mut fwd = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
        let dist = len3(fwd);
        if !(dist.is_finite() && dist > 1e-3) {
            return None;
        }
        fwd = [fwd[0] / dist, fwd[1] / dist, fwd[2] / dist];
        let yaw = fwd[0].atan2(fwd[2]);
        let pitch = -fwd[1].asin();
        self.set_framing_cameras(yaw, pitch, dist, at);
        Some((eye, at, dist))
    }

    /// docs/235：m2gunfight 的 WE200 击毁 `oe050A` 爆炸截图专用观测机位（仅 debug 取景；仅 4 个
    /// 时点窗口生效，下一 tick 自动恢复标准过肩/追尾机位）。只改相机，不移动爆炸锚点、不改朝向
    /// 计算/真实计时/资产尺度。
    /// * `eye = anchor − dir·back + right·side + up·lift`（`right = up×dir`；`dir` 指向 anchor）。
    /// * `look = anchor + [0,1,0]·look_shift`：`look_shift>0` 时锚点落在画面中心**下方**，把整团
    ///   爆炸放进 HUD 顶栏（y≈58..158）与底栏（y≈425..480）之间的安全区。
    /// 返回 `Some((eye, look, dist))`；退化输入 → None（不改相机）。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_killfx_closeup(
        &mut self,
        anchor: [f32; 3],
        dir: [f32; 3],
        up: [f32; 3],
        back: f32,
        side: f32,
        lift: f32,
        look_shift: f32,
    ) -> Option<([f32; 3], [f32; 3], f32)> {
        if !anchor.iter().all(|x| x.is_finite())
            || len3(dir) < 1e-6
            || !back.is_finite()
            || back <= 1e-3
        {
            return None;
        }
        let d = norm3(dir);
        let upright = if len3(up) > 1e-6 { norm3(up) } else { [0.0, 1.0, 0.0] };
        let right = norm3(cross3(upright, d));
        let eye = [
            anchor[0] - d[0] * back + right[0] * side + upright[0] * lift,
            anchor[1] - d[1] * back + right[1] * side + upright[1] * lift,
            anchor[2] - d[2] * back + right[2] * side + upright[2] * lift,
        ];
        let look = [anchor[0], anchor[1] + look_shift, anchor[2]];
        let mut fwd = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
        let dist = len3(fwd);
        if !(dist.is_finite() && dist > 1e-3) {
            return None;
        }
        fwd = [fwd[0] / dist, fwd[1] / dist, fwd[2] / dist];
        let yaw = fwd[0].atan2(fwd[2]);
        let pitch = -fwd[1].asin();
        self.set_framing_cameras(yaw, pitch, dist, look);
        Some((eye, look, dist))
    }

    /// docs/238（仅 debug `m2heavy` 的 06 真实弹体跟拍）：围绕**当前时刻真实 `We202Missile` 位置**
    /// 的侧后上方跟随近景（每 tick 由 `SlgScene::debug_m2approach_step` 用该 tick 的
    /// `We202Missile.pos/dir` 重算 → 跟随真实飞行，弹体本身不被移动/缩放/改朝向）。
    ///
    /// * `center = pos + dir·center_ahead`：真实弹体 LOD0 AABB 沿 +Z 的中点（`oe403A_0.x` 几何
    ///   z∈[−5.8185, 25.050]；`center_ahead = WE202_MISSILE_CENTER_AHEAD = 9.6157`），只用于相机看点；
    /// * `eye = center − dir·back + right·side + up·lift`（`right = norm(up × dir)`）；
    /// * 看点 `look = center + up·(dist·look_shift_per_depth)` → 弹体落在画面中心下方约
    ///   `look_shift_per_depth·dist/(2·tan(fovY/2))·H` px（HUD 顶栏与底栏之间的安全区）；
    /// * 真实资产尺度 1.0 不放大：FOV 30° 下侧后 ~104 单位处的 30.87 单位长 LOD0 弹体约占 ~245×55 px。
    ///
    /// 返回 `Some((eye, look, dist))`；非法/退化输入 → None（不改相机）。
    #[cfg(feature = "debug-tools")]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn debug_frame_m2we202_missile_closeup(
        &mut self,
        pos: [f32; 3],
        dir: [f32; 3],
        up: [f32; 3],
        center_ahead: f32,
        back: f32,
        side: f32,
        lift: f32,
        look_shift_per_depth: f32,
    ) -> Option<([f32; 3], [f32; 3], f32)> {
        if !pos.iter().all(|x| x.is_finite())
            || !dir.iter().all(|x| x.is_finite())
            || len3(dir) < 1e-6
            || !center_ahead.is_finite()
            || !back.is_finite()
            || back <= 1e-3
            || !side.is_finite()
            || !lift.is_finite()
        {
            return None;
        }
        let d = norm3(dir);
        let mut upright = if up.iter().all(|x| x.is_finite()) && len3(up) > 1e-6 {
            norm3(up)
        } else {
            [0.0, 1.0, 0.0]
        };
        let mut right = cross3(upright, d);
        if len3(right) < 1e-4 {
            // dir 与 up 平行（垂直俯冲/爬升）：换稳定参考轴，避免 NaN。
            upright = if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            right = cross3(upright, d);
        }
        if len3(right) < 1e-6 {
            return None;
        }
        let r = norm3(right);
        // 真实弹体 AABB 沿 +Z 的中点（不是改弹体位置；仅相机看点）。
        let center = [
            pos[0] + d[0] * center_ahead,
            pos[1] + d[1] * center_ahead,
            pos[2] + d[2] * center_ahead,
        ];
        let eye = [
            center[0] - d[0] * back + r[0] * side + upright[0] * lift,
            center[1] - d[1] * back + r[1] * side + upright[1] * lift,
            center[2] - d[2] * back + r[2] * side + upright[2] * lift,
        ];
        let dist = len3([center[0] - eye[0], center[1] - eye[1], center[2] - eye[2]]);
        if !(dist.is_finite() && dist > 1e-3) {
            return None;
        }
        let shift = if look_shift_per_depth.is_finite() {
            dist * look_shift_per_depth
        } else {
            0.0
        };
        let look = [
            center[0] + upright[0] * shift,
            center[1] + upright[1] * shift,
            center[2] + upright[2] * shift,
        ];
        let mut fwd = [look[0] - eye[0], look[1] - eye[1], look[2] - eye[2]];
        let look_dist = len3(fwd);
        if !(look_dist.is_finite() && look_dist > 1e-3) {
            return None;
        }
        fwd = [fwd[0] / look_dist, fwd[1] / look_dist, fwd[2] / look_dist];
        let yaw = fwd[0].atan2(fwd[2]);
        let pitch = -fwd[1].asin();
        self.set_framing_cameras(yaw, pitch, look_dist, look);
        Some((eye, look, look_dist))
    }

    /// 把 cam1/cam2 都设成同一观测机位并重建相机（不翻 `cam2_active`；仅 debug 取景）。
    #[cfg(feature = "debug-tools")]
    fn set_framing_cameras(&mut self, yaw: f32, pitch: f32, dist: f32, target: [f32; 3]) {
        self.cam1.yaw = yaw;
        self.cam1.pitch = pitch;
        self.cam1.dist = dist;
        self.cam1.target = target;
        self.cam2.yaw = yaw;
        self.cam2.pitch = pitch;
        self.cam2.dist = dist;
        self.cam2.target = target;
        self.rebuild_camera();
    }

    /// 给定世界角点，按当前相机投影求 NDC 包围盒与 640×480 逻辑屏像素包围盒。
    #[cfg(feature = "debug-tools")]
    fn framing_screen_bounds(
        &self,
        corners: &[[f32; 3]],
        logical: (u32, u32),
    ) -> Option<([f32; 4], [f32; 4])> {
        let mut ndc = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for c in corners {
            let p = project_world_point(&self.camera, *c, logical)?;
            ndc[0] = ndc[0].min(p.ndc_x);
            ndc[1] = ndc[1].max(p.ndc_x);
            ndc[2] = ndc[2].min(p.ndc_y);
            ndc[3] = ndc[3].max(p.ndc_y);
        }
        let screen = [
            (ndc[0] * 0.5 + 0.5) * logical.0 as f32,
            (0.5 - ndc[3] * 0.5) * logical.1 as f32,
            (ndc[1] * 0.5 + 0.5) * logical.0 as f32,
            (0.5 - ndc[2] * 0.5) * logical.1 as f32,
        ];
        Some((ndc, screen))
    }

    /// 仅 `--cam-script m2watch`（debug-tools）：为真机观察 0x1002 两槽命中，把 3D 的 MU101 实例
    /// 挪到 MU201 实例旁 `gap` 处（世界 +X），再把 **cam1 与 cam2 都**调到能同时容纳两舰的
    /// 观测机位并 `rebuild_camera`（不翻 `cam2_active`，不碰正式默认相机初值）。
    ///
    /// 为什么还要挪 3D 实例：`SlgScene::debug_beam_test()` 只改 `M1Unit.pos`（单位记录 `#105` 兜底矩阵
    /// 的平移：MU201=(-14000,-1500,-17800)），而 `SlgReal3d` 的实例来自 au 帧
    /// （0x0111：MU101=GA002@(2800,600,-6800)、MU201=ENEMY01@(-11300,600,6000)）——两套坐标不同；
    /// 只调相机在真实屏幕上同时看不到两舰。此处只动 debug 的 3D 实例平移，不改规则/伤害。
    ///
    /// 机位（docs/221）：pitch=-16° 与 mp01_1_1 cam1 首帧相同；yaw 候选 = 原版 cam1 首帧朝向
    /// 125°（受光面）+ 90°/60°/45°。每个候选按两舰模型顶点 AABB 并集的 8 个角求「完整落在 NDC
    /// 边距 `M2WATCH_NDC_MARGIN` 内」的最小距离（[`evaluate_m2watch_yaw`]）。选择规则：
    /// * 125° 可行且所需距离 ≤ 旧 m2watch（docs/219）的 yaw=0 参考距离（2771.8）→ **保留 125°**
    ///   （真实数据：d≈2451.0，比旧机位更近且沿用原版受光朝向）；
    /// * 否则在 90/60/45° 的可行候选中取所需距离最小者（并列取靠前）。
    /// target 仍为两舰 AABB 并集中心。每个候选的 yaw/所需距离/NDC/两舰中心投影间距都写进
    /// [`M2WatchView::candidates`] 供日志与单测。
    /// 返回 `None` = 实例缺失/包围盒非法/没有可行候选。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2watch(
        &mut self,
        watcher_id: &str,
        target_id: &str,
        gap: f32,
    ) -> Option<M2WatchView> {
        const LOGICAL: (u32, u32) = (640, 480);
        if !(gap.is_finite() && gap != 0.0) {
            return None;
        }
        let wi = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == watcher_id)?;
        let ti = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == target_id)?;
        if wi == ti {
            return None;
        }
        let watcher_display = self.instances[wi].display_name.clone();
        let target_display = self.instances[ti].display_name.clone();
        let target_pos = self.instances[ti].world.transform_point([0.0, 0.0, 0.0]);
        let watcher_before = self.instances[wi].world.transform_point([0.0, 0.0, 0.0]);
        let watcher_after = [target_pos[0] + gap, target_pos[1], target_pos[2]];
        // 保留 MU101 自身旋转，只平移世界矩阵最后一行（行主序，平移在 rows[3][0..3]）。
        let w = &mut self.instances[wi].world;
        w.rows[3][0] += watcher_after[0] - watcher_before[0];
        w.rows[3][1] += watcher_after[1] - watcher_before[1];
        w.rows[3][2] += watcher_after[2] - watcher_before[2];

        let (mut bmin, mut bmax) = self.debug_instance_world_bounds(wi)?;
        let (tmin, tmax) = self.debug_instance_world_bounds(ti)?;
        for a in 0..3 {
            bmin[a] = bmin[a].min(tmin[a]);
            bmax[a] = bmax[a].max(tmax[a]);
        }

        let target = [
            (bmin[0] + bmax[0]) * 0.5,
            (bmin[1] + bmax[1]) * 0.5,
            (bmin[2] + bmax[2]) * 0.5,
        ];
        let pitch = M2WATCH_PITCH_DEG.to_radians();
        let tan_y = (self.fov_y_rad * 0.5).tan();
        let tan_x = tan_y * (LOGICAL.0 as f32 / LOGICAL.1 as f32);
        if !(tan_y.is_finite() && tan_y > 0.0 && tan_x.is_finite() && tan_x > 0.0) {
            return None;
        }
        let corners = [
            [bmin[0], bmin[1], bmin[2]],
            [bmin[0], bmin[1], bmax[2]],
            [bmin[0], bmax[1], bmin[2]],
            [bmin[0], bmax[1], bmax[2]],
            [bmax[0], bmin[1], bmin[2]],
            [bmax[0], bmin[1], bmax[2]],
            [bmax[0], bmax[1], bmin[2]],
            [bmax[0], bmax[1], bmax[2]],
        ];
        let max_dist = self.cam1.max.min(self.cam2.max);
        let min_dist = (self.near * 4.0).min(max_dist);
        let mut candidates: Vec<M2WatchCandidate> = M2WATCH_YAW_CANDIDATES_DEG
            .iter()
            .map(|&yaw_deg| {
                evaluate_m2watch_yaw(
                    yaw_deg, pitch, target, &corners, watcher_after, target_pos, tan_x, tan_y,
                    self.near, min_dist, max_dist,
                )
            })
            .collect();
        // 旧 m2watch（docs/219）的 yaw=0 参考距离：只在 125° 可行且不比它远时保留 125°
        // （原版 cam1 首帧朝向/受光面）；否则在 90/60/45° 的可行候选中取所需距离最小者。
        let baseline0 = evaluate_m2watch_yaw(
            0.0, pitch, target, &corners, watcher_after, target_pos, tan_x, tan_y, self.near,
            min_dist, max_dist,
        );
        let primary_ok = candidates[0].dist.is_some()
            && baseline0
                .dist
                .map_or(true, |b| candidates[0].dist.expect("checked is_some") <= b + 1e-3);
        let chosen_idx = if primary_ok {
            0
        } else {
            let mut best: Option<(usize, f32)> = None;
            for (i, c) in candidates.iter().enumerate().skip(1) {
                if let Some(d) = c.dist {
                    if best.map_or(true, |(_, bd)| d < bd - 1e-3) {
                        best = Some((i, d));
                    }
                }
            }
            best?.0
        };
        let yaw = candidates[chosen_idx].yaw_deg.to_radians();
        let dist = candidates[chosen_idx].dist?;
        candidates[chosen_idx].chosen = true;

        // 两套相机都给同一机位（`--camera cam2` 时也生效）；不切换 active，不改正式默认值。
        self.cam1.yaw = yaw;
        self.cam1.pitch = pitch;
        self.cam1.dist = dist;
        self.cam1.target = target;
        self.cam2.yaw = yaw;
        self.cam2.pitch = pitch;
        self.cam2.dist = dist;
        self.cam2.target = target;
        self.rebuild_camera();

        let mut ndc_bounds = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for c in corners {
            let p = project_world_point(&self.camera, c, LOGICAL)?;
            ndc_bounds[0] = ndc_bounds[0].min(p.ndc_x);
            ndc_bounds[1] = ndc_bounds[1].max(p.ndc_x);
            ndc_bounds[2] = ndc_bounds[2].min(p.ndc_y);
            ndc_bounds[3] = ndc_bounds[3].max(p.ndc_y);
        }
        let screen_bounds = [
            (ndc_bounds[0] * 0.5 + 0.5) * LOGICAL.0 as f32,
            (0.5 - ndc_bounds[3] * 0.5) * LOGICAL.1 as f32,
            (ndc_bounds[1] * 0.5 + 0.5) * LOGICAL.0 as f32,
            (0.5 - ndc_bounds[2] * 0.5) * LOGICAL.1 as f32,
        ];
        Some(M2WatchView {
            watcher_before,
            watcher_after,
            target_pos,
            target,
            yaw,
            pitch,
            dist,
            ndc_bounds,
            screen_bounds,
            watcher_display,
            target_display,
            candidates,
        })
    }

    /// 仅 `--cam-script m2battle`（debug-tools；docs/222）多舰 0x1002 切片演示的观测机位：
    /// 把 `pairs` 里的攻击方/目标 3D 实例（保留各自旋转，只平移世界矩阵最后一行）摆成
    /// 「2 列 × 3 行」编队；每一对：目标在布局点，攻击方在 `目标 − right0 × gap`
    /// （right0 = yaw=125°/pitch=-16° 的相机屏幕右向）→ 光束在屏幕上水平、各对同深度。
    /// 再把 cam1 与 cam2 都设到能容纳全部演示实例（逐实例世界 AABB 的 8 角）的最近机位（pitch=-16°；
    /// yaw 候选 125/90/60/45°，125° 可行即用，否则取可行候选里所需距离最小者）。
    /// 画面必须完整落在对称 NDC 框 `±M2BATTLE_MARGIN_X / ±M2BATTLE_MARGIN_Y` 内（避开 HUD）。
    /// 任何 id 缺失/重复/非法 gap → 不改任何东西，返回 `None`。
    /// **仅 3D 展示布局**：不碰规则/伤害/默认机位；默认相机状态只由这条 debug 脚本改写。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2battle(
        &mut self,
        pairs: &[(&str, &str)],
        gap: f32,
    ) -> Option<M2BattleView> {
        const LOGICAL: (u32, u32) = (640, 480);
        if !(gap.is_finite() && gap > 0.0) || pairs.is_empty() {
            return None;
        }
        // ① 先校验全部实例存在且不重复（缺一个就整个不动，避免“半布置”）。
        let mut seen: HashSet<&str> = HashSet::new();
        let mut idx_pairs: Vec<(usize, usize)> = Vec::with_capacity(pairs.len());
        for &(aid, tid) in pairs {
            if aid == tid || !seen.insert(aid) || !seen.insert(tid) {
                return None;
            }
            let ai = self
                .instances
                .iter()
                .position(|i| !i.is_background && i.unit_id == aid)?;
            let ti = self
                .instances
                .iter()
                .position(|i| !i.is_background && i.unit_id == tid)?;
            idx_pairs.push((ai, ti));
        }
        // ② 布局基准 / 屏幕基向量：沿用首选 yaw=125°、pitch=-16°（原版 cam1 首帧朝向）。
        let base = self.instances[idx_pairs[0].1].world.transform_point([0.0; 3]);
        let yaw0 = M2WATCH_YAW_CANDIDATES_DEG[0].to_radians();
        let pitch = M2WATCH_PITCH_DEG.to_radians();
        let forward0 = forward_from_ypr(yaw0, pitch);
        let right0 = norm3(cross3([0.0, 1.0, 0.0], forward0));
        let up0 = cross3(forward0, right0);
        let cols = 2usize;
        let rows = (pairs.len() + cols - 1) / cols;
        let mut pair_view: Vec<M2BattlePairView> = Vec::with_capacity(pairs.len());
        for (k, &(ai, ti)) in idx_pairs.iter().enumerate() {
            let attacker_before = self.instances[ai].world.transform_point([0.0; 3]);
            let target_before = self.instances[ti].world.transform_point([0.0; 3]);
            let row = k / cols;
            let col = k % cols;
            // 行 0 在屏幕上方（+up0），列 0 在屏幕左侧（−right0）。
            let row_off = ((rows as f32 - 1.0) * 0.5 - row as f32) * M2BATTLE_ROW_PITCH;
            let col_off = (col as f32 - (cols as f32 - 1.0) * 0.5) * M2BATTLE_COL_PITCH;
            let mut target_after = [0.0f32; 3];
            for a in 0..3 {
                target_after[a] = base[a] + right0[a] * col_off + up0[a] * row_off;
            }
            let attacker_after = [
                target_after[0] - right0[0] * gap,
                target_after[1] - right0[1] * gap,
                target_after[2] - right0[2] * gap,
            ];
            for (i, after, before) in [
                (ai, attacker_after, attacker_before),
                (ti, target_after, target_before),
            ] {
                // 保留旋转/缩放：只平移世界矩阵最后一行（行主序 rows[3][0..3]）。
                let w = &mut self.instances[i].world;
                w.rows[3][0] += after[0] - before[0];
                w.rows[3][1] += after[1] - before[1];
                w.rows[3][2] += after[2] - before[2];
            }
            pair_view.push(M2BattlePairView {
                attacker_id: self.instances[ai].unit_id.clone(),
                target_id: self.instances[ti].unit_id.clone(),
                attacker_display: self.instances[ai].display_name.clone(),
                target_display: self.instances[ti].display_name.clone(),
                attacker_before,
                attacker_after,
                target_before,
                target_after,
                attacker_screen: [0.0; 2],
                target_screen: [0.0; 2],
            });
        }
        // ③ 取景角点 = 每个演示实例自己的世界 AABB 8 角（12×8=96 个），target = 并集中心。
        // 注意：**不能**用 12 实例并集大盒的 8 个角来做透视拟合 —— 编队横跨数千世界单位，并集盒
        // 的 8 角是"幻影"点（把不同实例的极值 x/y/z 自由组合），透视下会把所需距离放大 ~1.5×，
        // 舰船在屏幕上就会小一圈。逐实例 AABB 角点只包围真实舰船，取景更紧（仍保守）。
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        let mut inst_bounds: Vec<([f32; 3], [f32; 3])> = Vec::with_capacity(idx_pairs.len() * 2);
        for &(ai, ti) in &idx_pairs {
            for i in [ai, ti] {
                let (mn, mx) = self.debug_instance_world_bounds(i)?;
                for a in 0..3 {
                    bmin[a] = bmin[a].min(mn[a]);
                    bmax[a] = bmax[a].max(mx[a]);
                }
                inst_bounds.push((mn, mx));
            }
        }
        let target = [
            (bmin[0] + bmax[0]) * 0.5,
            (bmin[1] + bmax[1]) * 0.5,
            (bmin[2] + bmax[2]) * 0.5,
        ];
        let tan_y = (self.fov_y_rad * 0.5).tan();
        let tan_x = tan_y * (LOGICAL.0 as f32 / LOGICAL.1 as f32);
        if !(tan_y.is_finite() && tan_y > 0.0 && tan_x.is_finite() && tan_x > 0.0) {
            return None;
        }
        let mut corners: Vec<[f32; 3]> = Vec::with_capacity(inst_bounds.len() * 8);
        for &(mn, mx) in &inst_bounds {
            for ix in 0..2 {
                for iy in 0..2 {
                    for iz in 0..2 {
                        corners.push([
                            if ix == 0 { mn[0] } else { mx[0] },
                            if iy == 0 { mn[1] } else { mx[1] },
                            if iz == 0 { mn[2] } else { mx[2] },
                        ]);
                    }
                }
            }
        }
        let max_dist = self.cam1.max.min(self.cam2.max);
        let min_dist = (self.near * 4.0).min(max_dist);
        let focus: Vec<([f32; 3], [f32; 3])> = pair_view
            .iter()
            .map(|p| (p.attacker_after, p.target_after))
            .collect();
        let mut candidates: Vec<M2WatchCandidate> = M2WATCH_YAW_CANDIDATES_DEG
            .iter()
            .map(|&yaw_deg| {
                evaluate_framing_yaw(
                    yaw_deg,
                    pitch,
                    target,
                    &corners,
                    &focus,
                    tan_x,
                    tan_y,
                    self.near,
                    min_dist,
                    max_dist,
                    M2BATTLE_MARGIN_X,
                    M2BATTLE_MARGIN_Y,
                )
            })
            .collect();
        // 首选 125°（原版 cam1 首帧朝向/受光面）可行即用；否则取其它可行候选里所需距离最小者。
        let chosen_idx = if candidates[0].dist.is_some() {
            0
        } else {
            let mut best: Option<(usize, f32)> = None;
            for (i, c) in candidates.iter().enumerate().skip(1) {
                if let Some(d) = c.dist {
                    if best.map_or(true, |(_, bd)| d < bd - 1e-3) {
                        best = Some((i, d));
                    }
                }
            }
            best?.0
        };
        let yaw = candidates[chosen_idx].yaw_deg.to_radians();
        let dist = candidates[chosen_idx].dist?;
        candidates[chosen_idx].chosen = true;
        // cam1/cam2 同设（`--camera cam2` 下也生效）；不切换 active，不改默认值（只读当前 min/max）。
        self.cam1.yaw = yaw;
        self.cam1.pitch = pitch;
        self.cam1.dist = dist;
        self.cam1.target = target;
        self.cam2.yaw = yaw;
        self.cam2.pitch = pitch;
        self.cam2.dist = dist;
        self.cam2.target = target;
        self.rebuild_camera();
        // 宽景 CEffect 展示补偿（仅显示倍率；真实计时/锚点/伤害/位置不变；默认/m2watch 不设置 → 1.0）。
        self.fx_view_zoom = M2BATTLE_FX_ZOOM;

        let mut ndc_bounds = [
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        for &c in &corners {
            let p = project_world_point(&self.camera, c, LOGICAL)?;
            ndc_bounds[0] = ndc_bounds[0].min(p.ndc_x);
            ndc_bounds[1] = ndc_bounds[1].max(p.ndc_x);
            ndc_bounds[2] = ndc_bounds[2].min(p.ndc_y);
            ndc_bounds[3] = ndc_bounds[3].max(p.ndc_y);
        }
        let screen_bounds = [
            (ndc_bounds[0] * 0.5 + 0.5) * LOGICAL.0 as f32,
            (0.5 - ndc_bounds[3] * 0.5) * LOGICAL.1 as f32,
            (ndc_bounds[1] * 0.5 + 0.5) * LOGICAL.0 as f32,
            (0.5 - ndc_bounds[2] * 0.5) * LOGICAL.1 as f32,
        ];
        for p in pair_view.iter_mut() {
            let pa = project_world_point(&self.camera, p.attacker_after, LOGICAL)?;
            let pt = project_world_point(&self.camera, p.target_after, LOGICAL)?;
            p.attacker_screen = [pa.screen_x, pa.screen_y];
            p.target_screen = [pt.screen_x, pt.screen_y];
        }
        // 诊断：不在演示 12 实例里、却落入画面的其他单位（背景小行星不算）。
        let mut other_instances_visible = Vec::new();
        for (i, inst) in self.instances.iter().enumerate() {
            if inst.is_background || idx_pairs.iter().any(|&(ai, ti)| i == ai || i == ti) {
                continue;
            }
            let pos = inst.world.transform_point([0.0; 3]);
            if let Some(p) = project_world_point(&self.camera, pos, LOGICAL) {
                if p.ndc_x.abs() <= 1.0 && p.ndc_y.abs() <= 1.0 && (0.0..=1.0).contains(&p.ndc_z) {
                    other_instances_visible.push(format!(
                        "{}（{}）NDC({:.2},{:.2}) 屏({:.0},{:.0})",
                        inst.unit_id, inst.display_name, p.ndc_x, p.ndc_y, p.screen_x, p.screen_y
                    ));
                }
            }
        }
        Some(M2BattleView {
            pairs: pair_view,
            target,
            yaw,
            pitch,
            dist,
            ndc_bounds,
            screen_bounds,
            candidates,
            other_instances_visible,
            fx_view_zoom: self.fx_view_zoom,
        })
    }

    /// 单个实例（模型顶点 × 世界矩阵）的世界 AABB。仅 debug-tools 的 m2watch 用。
    #[cfg(feature = "debug-tools")]
    fn debug_instance_world_bounds(&self, idx: usize) -> Option<([f32; 3], [f32; 3])> {
        let inst = self.instances.get(idx)?;
        let model = self.models.get(inst.model)?;
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        let mut any = false;
        for part in &model.parts {
            for v in &part.vertices {
                let p = inst.world.transform_point(v.position);
                if !p.iter().all(|x| x.is_finite()) {
                    continue;
                }
                any = true;
                for a in 0..3 {
                    mn[a] = mn[a].min(p[a]);
                    mx[a] = mx[a].max(p[a]);
                }
            }
        }
        if any && mn.iter().all(|x| x.is_finite()) && mx.iter().all(|x| x.is_finite()) {
            Some((mn, mx))
        } else {
            None
        }
    }

    /// docs/232（仅 debug-tools）：按 `unit_id` 取真实模型顶点的世界 AABB 与外接球
    /// （WE200 命中判定的 debug 近似；数据 = `ModelCpu.parts[*].vertices` × 当前实例世界矩阵）。
    #[cfg(feature = "slg-real")]
    pub(super) fn debug_unit_bounding_sphere(&self, unit_id: &str) -> Option<DebugBoundingSphere> {
        let idx = self
            .instances
            .iter()
            .position(|i| !i.is_background && i.unit_id == unit_id)?;
        let inst = self.instances.get(idx)?;
        let model = self.models.get(inst.model)?;
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        let mut pts: Vec<[f32; 3]> = Vec::new();
        for part in &model.parts {
            for v in &part.vertices {
                let p = inst.world.transform_point(v.position);
                if !p.iter().all(|x| x.is_finite()) {
                    continue;
                }
                for a in 0..3 {
                    mn[a] = mn[a].min(p[a]);
                    mx[a] = mx[a].max(p[a]);
                }
                pts.push(p);
            }
        }
        if pts.is_empty() || !mn.iter().all(|x| x.is_finite()) || !mx.iter().all(|x| x.is_finite()) {
            return None;
        }
        let center = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
        let mut radius = 0.0_f32;
        for p in &pts {
            let d = ((p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2) + (p[2] - center[2]).powi(2)).sqrt();
            if d.is_finite() && d > radius {
                radius = d;
            }
        }
        let aabb_half_diagonal = 0.5
            * ((mx[0] - mn[0]).powi(2) + (mx[1] - mn[1]).powi(2) + (mx[2] - mn[2]).powi(2)).sqrt();
        Some(DebugBoundingSphere {
            unit_id: inst.unit_id.clone(),
            min: mn,
            max: mx,
            center,
            radius,
            aabb_half_diagonal,
            vertex_count: pts.len(),
            part_count: model.parts.len(),
        })
    }

    /// docs/238：WE202 真实弹体模型在 `fx_models` 中的下标（仅 debug m2heavy loader 加载后 Some；
    /// 默认/旧路线 None）。
    pub(super) fn we202_missile_model_index(&self) -> Option<usize> {
        self.fx_we202_missile
    }

    /// docs/238（仅 debug-tools）：`--cam-script m2heavy` 的 debug setup 发生在沙箱第 3 帧，而
    /// `SlgScene::sprites` 已在第 1 帧用默认 loader 建好真实 3D（不含弹体）。这里对**已加载**的
    /// real3d 惰性追加真实弹体 `oe403A.mox`（`fx_models[31]` + 3 张真实 BMP → `textures`）；若 GPU
    /// 资源已上传，则 `release_gpu(renderer)` 释放旧句柄并让本帧 `draw` 重新完整上传（含新模型）。
    /// 只在 `m2heavy_demo_enabled()` 时由 `sprites` 调用 → 默认/旧路线永不加载、不重上传、像素不变。
    #[cfg(feature = "debug-tools")]
    pub(super) fn enable_we202_missile(&mut self, renderer: &mut Renderer) -> Result<String, String> {
        if let Some(i) = self.fx_we202_missile {
            return Ok(format!("真实弹体 fx_models[{i}] 已加载"));
        }
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        let (idx, note) =
            load_we202_missile_layer(&assets, &mut self.fx_models, &mut self.textures, &mut self.warnings);
        match idx {
            Some(i) => {
                self.fx_we202_missile = Some(i);
                self.info.push('；');
                self.info.push_str(&note);
                if self.uploaded {
                    // 已上传过旧 31 个 FX 模型 → 释放并发起一次完整重上传（含新模型/新贴图）。
                    self.release_gpu(renderer);
                }
                Ok(note)
            }
            None => {
                self.warnings.push(format!("[SLG-WE202-MESH] {note}"));
                Err(note)
            }
        }
    }

    fn upload(&mut self, renderer: &mut Renderer) -> Result<(), String> {
        if self.uploaded {
            return Ok(());
        }
        let mut textures: HashMap<String, TextureId> = HashMap::new();
        for (key, surf) in &self.textures {
            textures.insert(key.clone(), renderer.upload(surf));
        }
        let mut gpu_models: Vec<ModelGpu> = Vec::with_capacity(self.models.len());
        let mut fx_gpu_models: Vec<ModelGpu> = Vec::with_capacity(self.fx_models.len());
        let mut failure: Option<String> = None;
        for (mi, model) in self.models.iter().enumerate() {
            match upload_one_model(renderer, model, "unit", mi) {
                Ok(m) => gpu_models.push(m),
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            }
        }
        if failure.is_none() {
            for (mi, model) in self.fx_models.iter().enumerate() {
                match upload_one_model(renderer, model, "fx", mi) {
                    Ok(m) => fx_gpu_models.push(m),
                    Err(e) => {
                        failure = Some(e);
                        break;
                    }
                }
            }
        }
        if let Some(e) = failure {
            // 回滚已创建的 GPU 资源，保持「要么全有、要么全无」。
            for m in gpu_models.drain(..).chain(fx_gpu_models.drain(..)) {
                for p in m.parts {
                    renderer.free_mesh3d(p.handle);
                }
            }
            for (_, id) in textures.drain() {
                renderer.free_texture(id);
            }
            return Err(e);
        }
        self.gpu_models = gpu_models;
        self.fx_gpu_models = fx_gpu_models;
        self.gpu_textures = textures;
        self.uploaded = true;
        Ok(())
    }

    /// 真实 3D 提交（在 `begin_frame` 之后、`end_frame` 之前即 `SlgScene::sprites` 内调用）。
    /// `alive` = 当前存活单位的 `mu_id` 集合（来自 `SlgScene.units`；M1 占位规则决定存活，
    /// 这里只负责「阵亡的单位不再 draw」，不等于原版击破规则/特效）。
    ///
    /// docs/247：`turret_poses` 非空且命中某个实例时，该实例**炮塔子树的 part** 用
    /// `rot · inst.world` 作模型矩阵（绕真实炮塔枢轴转），其余 part 仍用 `inst.world`；
    /// 表为空（默认/旧路线）时逐字节等同旧实现。
    pub(super) fn draw(&mut self, renderer: &mut Renderer, alive: &HashSet<String>) -> Result<(), String> {
        if !self.uploaded {
            self.upload(renderer)?;
        }
        renderer.set_camera3d(self.camera);
        renderer.set_lights3d(&self.lights);
        self.turret_overlay_draws = 0;
        for inst in &self.instances {
            if !inst.is_background && !alive.contains(&inst.unit_id) {
                continue;
            }
            let model = &self.gpu_models[inst.model];
            // docs/247：该实例的预览炮塔姿态（背景实例恒无；表空/无炮塔节点/两轴为 0 → None → 旧路径）。
            let rot = if inst.is_background {
                None
            } else {
                self.turret_poses
                    .get(&inst.unit_id)
                    .zip(model.turret.as_ref())
                    .and_then(|(p, t)| p.rotation_about(t.pivot))
            };
            for (pi, part) in model.parts.iter().enumerate() {
                let texture = part.texture_key.as_ref().and_then(|k| self.gpu_textures.get(k).copied());
                let model_m = match (&rot, model.turret.as_ref()) {
                    (Some(r), Some(t)) if t.parts.get(pi).copied().unwrap_or(false) => {
                        self.turret_overlay_draws += 1;
                        r.mul(&inst.world)
                    }
                    _ => inst.world,
                };
                renderer.draw_mesh3d(MeshDraw {
                    mesh: part.handle,
                    texture,
                    model: model_m,
                    material: part.material,
                });
            }
        }
        Ok(())
    }

    /// 3D 实例世界平移（`mu_id`；m2watch 调试移动后的当前矩阵）——光束起点/终点/命中点用。
    fn instance_translation(&self, unit_id: &str) -> Option<[f32; 3]> {
        self.instances
            .iter()
            .find(|i| !i.is_background && i.unit_id == unit_id)
            .map(|i| i.world.transform_point([0.0, 0.0, 0.0]))
    }

    /// 把 [`BeamFxState`] 变成 effect mesh draw 列表（纯 CPU；不依赖 GPU；无击毁输入）。
    fn plan_effect_draws(&self, fx: &[BeamFxState]) -> Vec<FxDrawCpu> {
        self.plan_effect_draws_with_kills(fx, &[])
    }

    /// [`Self::plan_effect_draws`] + docs/224 击毁二次爆炸输入：先按真实 0x1002 规则产出
    /// 飞行/命中连播 draw，再把每条 [`KillFxState`] 的 `oe050A` 层追加在末尾（加法叠加在命中星芒之上）。
    fn plan_effect_draws_with_kills(
        &self,
        fx: &[BeamFxState],
        kills: &[KillFxState],
    ) -> Vec<FxDrawCpu> {
        self.plan_effect_draws_full(fx, kills, &[])
    }

    /// docs/224/226/235：把 [`KillFxState`] 列表变成真实 `oe050A` 击毁爆炸 draw（A01/A02 真实
    /// 网格+motion + A03 真实粒子发射器近似）。`anchor_world=Some(rows)` 的条目（仅 m2gunfight 的
    /// WE200 击毁）以该真实世界矩阵平移为锚点、3×3 朝向为 A01/A02 网格朝向；`anchor_world=None`
    /// （既有 0x1002 路径）仍按 `target_id` 的 3D 实例平移、恒等朝向 —— 与 docs/224/226 逐位一致。
    fn plan_kill_draws(
        &self,
        kills: &[KillFxState],
        camera_forward: [f32; 3],
        zoom: f32,
    ) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        for k in kills {
            let (at, anchor_rot) = match k.anchor_world {
                Some(rows) => (
                    [rows[12], rows[13], rows[14]],
                    Some([
                        [rows[0], rows[1], rows[2]],
                        [rows[4], rows[5], rows[6]],
                        [rows[8], rows[9], rows[10]],
                    ]),
                ),
                None => match self.instance_translation(&k.target_id) {
                    Some(at) => (at, None),
                    None => continue,
                },
            };
            let seed = kill_fx_seed(&k.target_id, k.kill_seq, k.killed_at);
            out.extend(kill_plan_with_fireball_anchored(
                at,
                anchor_rot,
                k.age,
                &self.fx_kills,
                self.fx_kill_fireball.as_ref(),
                camera_forward,
                zoom,
                seed,
            ));
        }
        out
    }

    /// docs/233：0x1002 层（束/命中/击毁）+ WE200 层（枪口/命中）合并的完整绘制计划。
    /// WE200 层追加在最后（独立模型、独立计时；不与旧 FX 共用任何状态）。
    fn plan_effect_draws_full(
        &self,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
    ) -> Vec<FxDrawCpu> {
        self.plan_effect_draws_full4(fx, kills, we200, &[])
    }

    /// docs/237：`plan_effect_draws_full` + WE202 槽3 层（枪口 oe103A01 / 命中 oe050A）。
    /// WE202 层追加在 WE200 之后（独立模型/独立计时；不与 WE200/0x1002 共用状态）。
    fn plan_effect_draws_full4(
        &self,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
        we202: &[We202FxState],
    ) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        // 当前相机的 forward（束身 billboard 的朝向）；m2watch 下 active 相机即观测机位。
        let rig = *self.active_rig();
        let camera_forward = forward_from_ypr(rig.yaw, rig.pitch);
        // 展示倍率：默认/`m2watch` 恒 1.0 → 下面 `if zooming` 分支不执行（位级不变）；
        // 只有 `debug_frame_m2battle`（宽景 6 对）设为 `M2BATTLE_FX_ZOOM`（仅显示补偿）。
        let zoom = self.fx_view_zoom;
        let zooming = zoom.is_finite() && zoom > 0.0 && (zoom - 1.0).abs() > 1e-6;
        if let Some(beam_model) = self.fx_beam {
            // 真实 motion（docs/223）：光束星芒/束身与命中模型各自的 motion 数据（缺省 = None，旧静态路径）。
            let beam_motion = self
                .fx_models
                .get(beam_model)
                .and_then(|m| m.motion.as_ref());
            let body_motion = self
                .fx_beam_body
                .and_then(|b| self.fx_models.get(b))
                .and_then(|m| m.motion.as_ref());
            for st in fx {
                let Some(start) = self.instance_translation(&st.attacker_id) else {
                    continue;
                };
                let Some(end) = self.instance_translation(&st.target_id) else {
                    continue;
                };
                for (slot, progress, hit_age) in [
                    (0u8, st.slot0_progress, st.slot0_hit_age),
                    (1u8, st.slot1_progress, st.slot1_hit_age),
                ] {
                    if let Some(p) = progress {
                        // 光束局部时间（秒）= 飞行进度 × 真实飞行时长 3.0s；采样器在 0.5s 后夹末帧。
                        let elapsed = if p.is_finite() {
                            p.clamp(0.0, 1.0) * FX_BEAM_FLIGHT_SECONDS
                        } else {
                            0.0
                        };
                        let first = out.len();
                        out.extend(beam_plan_animated(
                            start,
                            end,
                            p,
                            beam_model,
                            beam_motion,
                            self.fx_beam_body,
                            body_motion,
                            camera_forward,
                            slot,
                            elapsed,
                        ));
                        if zooming {
                            // 前 12 星芒轨迹 + 头部亮斑 + 枪口闪光：围绕各自真实锚点放大；
                            // 末尾 10 段真实 `oe130A02` 束身：只加粗（长度仍是真实 start→head）。
                            let stars = (FX_BEAM_TRAIL_COUNT + 2).min(out.len() - first);
                            for d in &mut out[first..first + stars] {
                                scale_fx_draw_about_anchor(d, zoom);
                            }
                            for d in &mut out[first + stars..] {
                                if d.motion_t.is_some() {
                                    // 带 motion 的束身：长度在展示基的 rows[2]，只放大横向 rows[0]/rows[1]。
                                    scale_fx_thickness_motion(d, zoom);
                                } else {
                                    scale_fx_thickness(d, zoom);
                                }
                            }
                        }
                    }
                    if let Some(age) = hit_age {
                        let first = out.len();
                        out.extend(hit_plan_with_motion(
                            end,
                            age,
                            beam_model,
                            beam_motion,
                            &self.fx_hits,
                        ));
                        if zooming {
                            // 真实 oe521A.tbl 六段命中连播 + oe130A01 核心：围绕真实命中点放大。
                            for d in &mut out[first..] {
                                scale_fx_draw_about_anchor(d, zoom);
                            }
                        }
                    }
                }
            }
        }
        // docs/226：击毁二次爆炸层（oe050A.tbl）——追加在命中连播之后，围绕同一真实目标 3D 位置。
        // 宽景倍率 `zoom` 传进 `kill_plan_with_fireball`：A01/A02 网格围绕真实锚点放大线性部分
        // （不移动锚点、不改计时）；A03 粒子的 quad 与随机偏移**同乘 zoom**（围绕效果原点缩放，
        // 保持 quad:半径=2:1）。粒子随机种子 = 目标 id + 击毁序号 + 击杀时刻的稳定哈希。
        out.extend(self.plan_kill_draws(kills, camera_forward, zoom));
        // docs/233：WE200 普通机关炮真实 CEffect 层（只有 WE200 FIRE/HIT 输入才非空）。
        out.extend(self.plan_we200_draws(we200, camera_forward));
        // docs/237：WE202 槽3 中型导弹 CEffect 层（只有 WE202 LAUNCH/HIT 输入才非空）。
        out.extend(self.plan_we202_draws(we202, camera_forward));
        out
    }

    /// docs/233：把 [`We200FxState`] 列表变成 WE200 CEffect 的 mesh draw（纯 CPU）：
    /// 枪口 → `we200_muzzle_plan`（真实 `oe150A.tbl` Effect0，定向 E+120/E+124，真实尺度+motion）；
    /// 命中 → `we200_hit_plan`（真实 `oe080A.tbl` 3 段：A01/A02 网格+motion + A03 粒子单 billboard 近似）。
    fn plan_we200_draws(
        &self,
        we200: &[We200FxState],
        camera_forward: [f32; 3],
    ) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        for st in we200 {
            match st.kind {
                We200FxKind::Muzzle => out.extend(we200_muzzle_plan(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_we200_muzzle,
                )),
                We200FxKind::Hit => out.extend(we200_hit_plan_with_emitter(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_we200_hits,
                    self.fx_we200_hit_atlas.as_ref(),
                    camera_forward,
                    FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED,
                    // 同一次命中每帧恒定的粒子种子（shot_id + seq；不逐帧重抽）。
                    splitmix64_mix(st.shot_id ^ ((st.seq as u64) << 32) ^ 0x0E08_0A03),
                )),
            }
        }
        out
    }

    /// docs/237：把 [`We202FxState`] 列表变成 WE202 CEffect 的 mesh draw（纯 CPU）：
    /// * 枪口 → `we202_muzzle_plan`（真实 `oe103A.tbl` Effect0 `oe103A01.mox` + motion，0.133s）；
    /// * 命中 → 复用击毁表 `oe050A.tbl`（`fx_kills` + `fx_kill_fireball`）在命中点/弹体方向起独立
    ///   实例；A03 粒子种子 = 命中序号 + shot_id 的稳定哈希（每枚导弹命中固定，不逐帧重抽）。
    fn plan_we202_draws(
        &self,
        we202: &[We202FxState],
        camera_forward: [f32; 3],
    ) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        for st in we202 {
            match st.kind {
                We202FxKind::Muzzle => out.extend(we202_muzzle_plan(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_we202_muzzle,
                )),
                We202FxKind::Hit => {
                    let seed = kill_fx_seed("WE202-HIT", st.seq, st.shot_id as f32 + st.born_at);
                    out.extend(kill_plan_with_fireball(
                        st.at,
                        st.age,
                        &self.fx_kills,
                        self.fx_kill_fireball.as_ref(),
                        camera_forward,
                        self.fx_view_zoom,
                        seed,
                    ));
                }
            }
        }
        out
    }

    /// docs/245：把 [`We670FxState`] 列表变成 WE670 CEffect 的 mesh draw（纯 CPU）：
    /// * 枪口 → `fx_oriented_stage_plan`（真实 `oe101A.tbl` 6 段 0.466s）；
    /// * 命中 → `we670_hit_plan`（真实 `oe070A.tbl` 3 段 1.31s + A03 粒子段单 billboard 近似）；
    /// * MU101 击毁 → `fx_oriented_stage_plan`（真实 `oe338A.tbl` 1 段 1.0s，独立槽位）。
    fn plan_we670_draws(
        &self,
        we670: &[We670FxState],
        camera_forward: [f32; 3],
    ) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        for st in we670 {
            match st.kind {
                We670FxKind::Muzzle => out.extend(fx_oriented_stage_plan(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_we670_muzzle,
                    FX_WE670_MUZZLE_TINT,
                )),
                We670FxKind::Hit => out.extend(we670_hit_plan(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_we670_hits,
                    self.fx_we670_hit_atlas.as_ref(),
                    camera_forward,
                )),
                We670FxKind::Destroy => out.extend(we670_hit_plan(
                    st.at,
                    st.dir,
                    st.up,
                    st.age,
                    &self.fx_mu101_destroy,
                    self.fx_mu101_destroy_atlas.as_ref(),
                    camera_forward,
                )),
            }
        }
        out
    }

    /// 提交真实 CEffect 静态网格的 **3D 加法混合** draw（`oe130A01`/`oe130A02` 光束 + `oe521A01..06` 命中连播）。
    ///
    /// 必须在 `draw`（懒上传 + `set_camera3d`）之后、`end_frame` 之前调用。默认 M1 局
    /// （规则层 `beam_shots==0`）`fx` 为空 → **不提交任何 draw**（默认截图不变）。
    /// 无击毁输入的旧入口（单测/兼容）。
    pub(super) fn draw_effects(&mut self, renderer: &mut Renderer, fx: &[BeamFxState]) -> usize {
        self.draw_effects_with_kills(renderer, fx, &[])
    }

    /// 返回本帧实际提交的 mesh draw 数（每个 part 计 1）。
    pub(super) fn draw_effects_with_kills(
        &mut self,
        renderer: &mut Renderer,
        fx: &[BeamFxState],
        kills: &[KillFxState],
    ) -> usize {
        self.draw_effects_with_we200(renderer, fx, kills, &[])
    }

    /// docs/233：`draw_effects_with_kills` + WE200 枪口/命中层（仅 debug m2approach 的 WE200 FIRE/HIT
    /// 输入才非空；默认局/0x1002 旧路线 `we200` 为空 → 与旧入口逐位相同）。返回本帧实际提交的
    /// mesh draw 总数；其中 WE200 层提交数记在 [`Self::fx_we200_draws_last`]（日志/诊断）。
    pub(super) fn draw_effects_with_we200(
        &mut self,
        renderer: &mut Renderer,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
    ) -> usize {
        self.draw_effects_with_weapons(renderer, fx, kills, we200, &[])
    }

    /// docs/237：`draw_effects_with_we200` + WE202 槽3 层（枪口 `oe103A01` / 命中 `oe050A`）。
    /// 返回本帧全部 effect mesh draw 数；WE200/WE202 各自提交数分别记在
    /// [`Self::fx_we200_draws_last`] / [`Self::fx_we202_draws_last`]。
    pub(super) fn draw_effects_with_weapons(
        &mut self,
        renderer: &mut Renderer,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
        we202: &[We202FxState],
    ) -> usize {
        self.draw_effects_with_weapons_and_missiles(renderer, fx, kills, we200, we202, &[])
    }

    /// docs/238：`draw_effects_with_weapons` + WE202 槽3 **真实弹体**（`oe403A.mox`）层。
    ///
    /// `missiles` = 本 tick 活动的 `We202Missile` 可视状态（仅 debug m2heavy 非空；默认/旧路线恒空
    /// → 与旧入口逐位相同）。每枚活动导弹提交一条真实弹体 draw（模型 LOD0 的 2 个 part，每个 part 计 1
    /// 个 mesh draw；普通不透明受光管线 `material.additive=false`，真实尺度 1.0，位置=真实
    /// `We202Missile.pos`、局部 +Z→真实 `dir`）。命中/到期/目标阵亡后 `active=false` → 调用方
    /// 不再给出该条目 → 0 draw。返回本帧全部 mesh draw 数（含弹体）；弹体单独计入
    /// [`Self::fx_we202_missile_draws_last`]，WE202 CEffect 计数不含弹体。
    pub(super) fn draw_effects_with_weapons_and_missiles(
        &mut self,
        renderer: &mut Renderer,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
        we202: &[We202FxState],
        missiles: &[We202MissileState],
    ) -> usize {
        self.draw_effects_with_weapons_missiles_and_we670(
            renderer, fx, kills, we200, we202, missiles, &[],
        )
    }

    /// docs/245：`draw_effects_with_weapons_and_missiles` + MU201 槽0 **WE670** 层
    /// （枪口 `oe101A` / 命中 `oe070A` / MU101 击毁 `oe338A`）。
    ///
    /// `we670` = 本 tick 的 WE670 CEffect 可视输入（**仅 preview 的 EF 还击**非空；默认局/旧
    /// m2approach/m2gunfight/m2heavy 恒空 → 与旧入口逐位相同、0 draw、0 像素变化）。
    /// WE670 层提交数记在 [`Self::fx_we670_draws_last`]（日志/诊断）。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_effects_with_weapons_missiles_and_we670(
        &mut self,
        renderer: &mut Renderer,
        fx: &[BeamFxState],
        kills: &[KillFxState],
        we200: &[We200FxState],
        we202: &[We202FxState],
        missiles: &[We202MissileState],
        we670: &[We670FxState],
    ) -> usize {
        let (base_plan, we200_plan, we202_plan, missile_plan, we670_plan) =
            if (fx.is_empty()
                && kills.is_empty()
                && we200.is_empty()
                && we202.is_empty()
                && missiles.is_empty()
                && we670.is_empty())
                || !self.uploaded
            {
                (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new())
            } else {
                let base = self.plan_effect_draws_with_kills(fx, kills);
                let rig = *self.active_rig();
                let camera_forward = forward_from_ypr(rig.yaw, rig.pitch);
                let we200_plan = if we200.is_empty() {
                    Vec::new()
                } else {
                    self.plan_we200_draws(we200, camera_forward)
                };
                let we202_plan = if we202.is_empty() {
                    Vec::new()
                } else {
                    self.plan_we202_draws(we202, camera_forward)
                };
                // docs/238：真实弹体层（旧 31 个 fx_models 之后的下标；仅 heavy loader 才有 Some）。
                let missile_plan = match self.fx_we202_missile {
                    Some(m) if !missiles.is_empty() => we202_missile_plan(m, missiles),
                    _ => Vec::new(),
                };
                // docs/245：WE670 层（旧路线 we670 为空 → 恒空计划）。
                let we670_plan = if we670.is_empty() {
                    Vec::new()
                } else {
                    self.plan_we670_draws(we670, camera_forward)
                };
                if base.is_empty()
                    && we200_plan.is_empty()
                    && we202_plan.is_empty()
                    && missile_plan.is_empty()
                    && we670_plan.is_empty()
                {
                    (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new())
                } else {
                    // 只有真正要画时才设置相机/灯光（保持无特效帧与原路径完全一致）。
                    renderer.set_camera3d(self.camera);
                    renderer.set_lights3d(&self.lights);
                    (base, we200_plan, we202_plan, missile_plan, we670_plan)
                }
            };
        let mut drawn = 0usize;
        let mut we200_drawn = 0usize;
        let mut we202_drawn = 0usize;
        let mut we670_drawn = 0usize;
        let mut missile_drawn = 0usize;
        // docs/235：把本帧 gunfight 的 WE200 击毁 oe050A 层实际提交的 draw 单独计数（只读规划，
        // 不改变 base_plan 的提交顺序/结果）。仅 `anchor_world=Some` 的条目属于该层。
        let mut gunfight_kill_drawn = 0usize;
        if self.uploaded {
            let gf_kills: Vec<KillFxState> = kills
                .iter()
                .filter(|k| k.anchor_world.is_some())
                .cloned()
                .collect();
            if !gf_kills.is_empty() {
                let rig = *self.active_rig();
                let camera_forward = forward_from_ypr(rig.yaw, rig.pitch);
                let plan = self.plan_kill_draws(&gf_kills, camera_forward, self.fx_view_zoom);
                for d in &plan {
                    let Some(model) = self.fx_gpu_models.get(d.model) else {
                        continue;
                    };
                    for part in &model.parts {
                        let textured = part
                            .texture_key
                            .as_ref()
                            .is_some_and(|k| self.gpu_textures.contains_key(k));
                        if textured {
                            gunfight_kill_drawn += 1;
                        }
                    }
                }
            }
        }
        for (is_we200, is_we202, is_we670, plan) in [
            (false, false, false, &base_plan),
            (true, false, false, &we200_plan),
            (false, true, false, &we202_plan),
            (false, false, true, &we670_plan),
        ] {
            for d in plan {
                let Some(model) = self.fx_gpu_models.get(d.model) else {
                    continue;
                };
                let motion = self.fx_models.get(d.model).and_then(|m| m.motion.as_ref());
                let tint = d.tint.clamp(0.0, 2.0);
                for (pi, part) in model.parts.iter().enumerate() {
                    // 真实 24bpp BMP（alpha=255，黑底=0）：必须有真实贴图才画，缺贴图跳过而非画白块。
                    let Some(texture) = part
                        .texture_key
                        .as_ref()
                        .and_then(|k| self.gpu_textures.get(k).copied())
                    else {
                        continue;
                    };
                    let mut material = part.material;
                    material.diffuse[0] *= tint;
                    material.diffuse[1] *= tint;
                    material.diffuse[2] *= tint;
                    // docs/223：最终矩阵 = 该 part 所属 Frame 的 motion 局部变换 × 展示世界矩阵
                    // （行向量约定：p' = p * local * world）。无 motion / motion_t=None → 原世界矩阵。
                    let world = fx_motion_world(motion, d.motion_t, pi, d.world);
                    renderer.draw_mesh3d(MeshDraw {
                        mesh: part.handle,
                        texture: Some(texture),
                        model: world,
                        material,
                    });
                    drawn += 1;
                    if is_we200 {
                        we200_drawn += 1;
                    }
                    if is_we202 {
                        we202_drawn += 1;
                    }
                    if is_we670 {
                        we670_drawn += 1;
                    }
                }
            }
        }
        // docs/238：WE202 真实弹体（普通不透明受光管线）——只在 `missile_plan` 非空时提交；
        // 真实贴图缺失的 part 与 FX 层一样跳过（不画白块）；缺模型/无效下标跳过。
        for d in &missile_plan {
            let Some(model) = self.fx_gpu_models.get(d.model) else {
                continue;
            };
            let tint = d.tint.clamp(0.0, 2.0);
            for part in model.parts.iter() {
                let Some(texture) = part
                    .texture_key
                    .as_ref()
                    .and_then(|k| self.gpu_textures.get(k).copied())
                else {
                    continue;
                };
                let mut material = part.material;
                material.diffuse[0] *= tint;
                material.diffuse[1] *= tint;
                material.diffuse[2] *= tint;
                renderer.draw_mesh3d(MeshDraw {
                    mesh: part.handle,
                    texture: Some(texture),
                    model: d.world,
                    material,
                });
                drawn += 1;
                missile_drawn += 1;
            }
        }
        self.fx_draws_last = drawn;
        self.fx_we200_draws_last = we200_drawn;
        self.fx_we202_draws_last = we202_drawn;
        self.fx_we670_draws_last = we670_drawn;
        self.fx_we202_missile_draws_last = missile_drawn;
        self.fx_gunfight_kill_draws_last = gunfight_kill_drawn;
        drawn
    }

    /// 当前相机下可见的太空元素 2D 公告板布局（纯 CPU，不依赖 GPU；单测直接调用）。
    ///
    /// 可见判据与 3D 裁剪一致：`clip.w>0`（相机前方）、NDC x/y ∈ [-1,1]（中心在屏内）、
    /// NDC z ∈ [0,1]（在 near..far 内）。之后按该世界点的 **视图深度 `clip.w`** 把 mox 的
    /// 名义世界尺寸换算为**逻辑像素**：
    /// `px = world_size · logical_h / (2·tan(fovY/2)·depth)`（投影矩阵的 y_scale 即
    /// `1/tan(fovY/2)`；公告板假定正对相机，按深度缩放，不含透视四角畸变）。
    /// 输出顺序 = `self.space` 顺序（行星先、光斑后）。
    fn space_layout(&self, logical: (u32, u32)) -> Vec<SpaceSpriteLayout> {
        let lh = logical.1.max(1) as f32;
        let tan_half = (self.camera.fov_y_rad * 0.5).tan();
        if !(tan_half.is_finite() && tan_half > 0.0) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for el in &self.space {
            let Some(p) = project_world_point(&self.camera, el.world_point, logical) else {
                continue;
            };
            // 中心不在屏内 / 在 near..far 外：不画（不裁剪成半张公告板；原版 billboard 也走 3D 裁剪）。
            if p.ndc_x.abs() > 1.0 || p.ndc_y.abs() > 1.0 || !(0.0..=1.0).contains(&p.ndc_z) {
                continue;
            }
            let px_per_world = lh / (2.0 * tan_half * p.depth);
            let width = el.world_size[0] * px_per_world;
            let height = el.world_size[1] * px_per_world;
            if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
                continue;
            }
            out.push(SpaceSpriteLayout {
                kind: el.kind,
                x: p.screen_x - width * 0.5,
                y: p.screen_y - height * 0.5,
                width,
                height,
                additive: el.kind.additive(),
                center: [p.screen_x, p.screen_y],
                depth: p.depth,
            });
        }
        out
    }

    /// 太空元素 → `SpriteDraw`（逻辑坐标，由 `Renderer` 缩放到物理表面）。
    ///
    /// 调用时机：`draw`（懒上传）之后、`begin_frame`/`end_frame` 之间；`SlgScene::sprites`
    /// 把这些 sprite 放在 **3D 之后、HUD 贴图之前**（同一个 2D 批次列表的前缀），所以它们在
    /// 3D pass 之后绘制、被 HUD 盖在上面，不参与 HUD 命中/悬停逻辑。
    /// 贴图来自 `gpu_textures`（和模型贴图同一张表）：`release_gpu` 里一起 `free_texture`。
    /// 未上传或贴图缺失 → 该项跳过（返回空列表，不 panic）。
    pub(super) fn space_sprites(&self, renderer: &Renderer) -> Vec<SpriteDraw> {
        let logical = renderer.logical_size();
        self.space_layout(logical)
            .into_iter()
            .filter_map(|l| {
                let el = self.space.iter().find(|e| e.kind == l.kind)?;
                let texture = *self.gpu_textures.get(&el.texture_key)?;
                let mut sprite =
                    SpriteDraw::new(texture, l.x, l.y).with_additive(l.additive);
                sprite.size = Some((l.width, l.height));
                Some(sprite)
            })
            .collect()
    }

    pub(super) fn release_gpu(&mut self, renderer: &mut Renderer) {
        for m in self.gpu_models.drain(..).chain(self.fx_gpu_models.drain(..)) {
            for p in m.parts {
                renderer.free_mesh3d(p.handle);
            }
        }
        for (_, id) in self.gpu_textures.drain() {
            renderer.free_texture(id);
        }
        self.uploaded = false;
        self.fx_draws_last = 0;
    }

    /// 供测试/诊断：眼睛/目标（世界坐标）。
    #[allow(dead_code)]
    pub(super) fn eye_target(&self) -> ([f32; 3], [f32; 3]) {
        (self.eye, self.target)
    }
}

/// 上传一个 CPU 模型的所有 part；失败时回滚本模型已创建的 mesh（调用方负责其它模型/贴图）。
fn upload_one_model(
    renderer: &mut Renderer,
    model: &ModelCpu,
    label: &str,
    mi: usize,
) -> Result<ModelGpu, String> {
    let mut parts: Vec<PartGpu> = Vec::with_capacity(model.parts.len());
    for (pi, part) in model.parts.iter().enumerate() {
        match renderer.create_mesh3d(&part.vertices, &part.indices) {
            Ok(handle) => parts.push(PartGpu {
                handle,
                texture_key: part.texture_key.clone(),
                material: part.material,
            }),
            Err(e) => {
                for p in parts.drain(..) {
                    renderer.free_mesh3d(p.handle);
                }
                return Err(format!("create_mesh3d {label} model[{mi}] part[{pi}] 失败：{e}"));
            }
        }
    }
    Ok(ModelGpu { parts, turret: model.turret.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cam1_formula_matches_docs_182_for_mu103() {
        // docs/182 §6.1：yaw=125°, pitch=-16°, distance=523, target=(0,0,-12600)
        let (yaw, pitch, d) = (125f32.to_radians(), (-16f32).to_radians(), 523.0f32);
        let forward = [pitch.cos() * yaw.sin(), -pitch.sin(), pitch.cos() * yaw.cos()];
        assert!((forward[0] - 0.787419).abs() < 1e-5);
        assert!((forward[1] - 0.275637).abs() < 1e-5);
        assert!((forward[2] + 0.551357).abs() < 1e-5);
        let target = [0.0f32, 0.0, -12600.0];
        let eye = [
            target[0] - d * forward[0],
            target[1] - d * forward[1],
            target[2] - d * forward[2],
        ];
        assert!((eye[0] + 411.820).abs() < 0.01);
        assert!((eye[1] + 144.158).abs() < 0.01);
        assert!((eye[2] + 12311.640).abs() < 0.01);
    }

    #[test]
    fn parse_triple_rejects_bad_input() {
        assert_eq!(parse_triple("30,50,188100", "x").unwrap(), [30.0, 50.0, 188100.0]);
        assert!(parse_triple("125,-16", "x").is_err());
        assert!(parse_triple("a,b,c", "x").is_err());
        assert!(parse_triple("1,inf,3", "x").is_err());
    }

    #[test]
    fn real_mp01_1_1_loads_30_asteroids_with_unit_models() {
        // 真实资产只读加载（与 --debug slg 同一链路；不碰 GPU）：19 单位 + 30 小行星、10 个 mox 模型。
        let r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let units = r.instances.iter().filter(|i| !i.is_background).count();
        let bg = r.instances.iter().filter(|i| i.is_background).count();
        assert_eq!(units, 19);
        assert_eq!(bg, 30);
        assert_eq!(r.models.len(), 10);
        assert_eq!(r.draws, 23);
        assert!(r.textures.contains_key("ob80u_0.bmp"), "ob80A 贴图已解码");
        assert!(r.textures.contains_key("ob81u_0.bmp"));
        assert!(r.textures.contains_key("ob82u_0.bmp"));
        // 0x0111 仍从 STAGE #87=au01_1_1.x 按显示名取世界矩阵：19/19 命中、0 回退。
        assert_eq!(r.au_hits, 19, "0x0111 au01_1_1.x 命中 19/19");
        assert_eq!(r.au_fallbacks, 0, "0x0111 不应有 UnitSpawn.matrix 回退");
        // 小行星帧矩阵是真实 aa 帧（ast03_07 世界平移 ≈ (1175.8,-5699.0,-11555.7)）。
        let ast = r
            .instances
            .iter()
            .find(|i| i.is_background && i.display_name == "ast03_07")
            .expect("ast03_07");
        let p = ast.world.transform_point([0.0, 0.0, 0.0]);
        assert!((p[0] - 1175.78).abs() < 1.0, "x={}", p[0]);
        assert!((p[1] + 5698.96).abs() < 1.0, "y={}", p[1]);
        assert!((p[2] + 11555.74).abs() < 1.0, "z={}", p[2]);
        assert!(!r.warnings.iter().any(|w| w.contains("小行星")), "无小行星 warning：{:?}", r.warnings);
    }

    #[test]
    fn real_mp01_2_1_loads_160_asteroids_with_unit_models() {
        // mp01_2_1：aa01_2_1.x 共 163 帧（ast01_ 30 / ast02_ 50 / ast03_ 80 + Light1/2 + ROOT）；
        // SCENE #105/#115/#125 = 30/50/80；单位 21 + 背景 160 = 181 实例；11 单位模型 + 3 小行星 = 14。
        let r = SlgReal3d::load_default(0x0121).expect("mp01_2_1 真实 3D 加载");
        let units = r.instances.iter().filter(|i| !i.is_background).count();
        let bg = r.instances.iter().filter(|i| i.is_background).count();
        assert_eq!(units, 21);
        assert_eq!(bg, 160);
        assert_eq!(r.models.len(), 14);
        // 0x0121 现在从 STAGE #87=au01_2_1.x 按显示名取世界矩阵：21/21 命中、0 回退。
        assert_eq!(r.au_hits, 21, "0x0121 au01_2_1.x 命中 21/21");
        assert_eq!(r.au_fallbacks, 0, "0x0121 不应有 UnitSpawn.matrix 回退");
        assert!(!r.warnings.iter().any(|w| w.contains("小行星")), "无小行星 warning：{:?}", r.warnings);
        assert!(!r.warnings.iter().any(|w| w.contains("au01_2_1.x")), "无 au warning：{:?}", r.warnings);
        // MU201 的显示名是 ENEMY01；世界平移应等于 au01_2_1.x 的 ENEMY01 帧（不是 UnitSpawn.matrix）。
        let mu201 = r.instances.iter().find(|i| !i.is_background && i.unit_id == "MU201").expect("MU201 实例");
        assert_eq!(mu201.display_name, "ENEMY01");
        let p = mu201.world.transform_point([0.0, 0.0, 0.0]);
        assert!((p[0] + 13900.0).abs() < 1.0, "MU201/ENEMY01 x={}", p[0]);
        assert!((p[1] - 2800.0).abs() < 1.0, "MU201/ENEMY01 y={}", p[1]);
        assert!((p[2] - 19800.0).abs() < 1.0, "MU201/ENEMY01 z={}", p[2]);
        eprintln!("[au] 0x0121 MU201(ENEMY01) 世界平移 = [{:.3}, {:.3}, {:.3}]", p[0], p[1], p[2]);
    }

    #[test]
    fn real_mp01_2_1_units_use_stage87_au_frame_worlds() {
        let assets = Assets::open_default().expect("真实资产");
        let stage_bytes = assets.read_path("mp01_2_1.tbl").expect("读 mp01_2_1.tbl");
        let stage = fmt_slg::StageTable::parse(&stage_bytes).expect("解析 mp01_2_1.tbl");
        assert_eq!(stage.stage.au_x, "au01_2_1.x", "STAGE #87 指向 au01_2_1.x");
        let frames = read_frames(&assets, &stage.stage.au_x).expect("au01_2_1.x 帧");
        // 22 帧 = SCENE_ROOT + 21 个单位显示名。
        assert_eq!(frames.len(), 22, "au01_2_1.x 应有 SCENE_ROOT + 21 个单位帧");
        assert!(frames.contains_key("SCENE_ROOT"));
        let r = SlgReal3d::load_default(0x0121).expect("mp01_2_1 真实 3D 加载");
        assert_eq!(r.au_hits, 21, "0x0121 命中 21/21");
        assert_eq!(r.au_fallbacks, 0, "0x0121 回退 0");
        eprintln!(
            "[au] 0x0121 mp01_2_1.tbl → STAGE #87={}：命中 {}/{}，回退 {}",
            stage.stage.au_x,
            r.au_hits,
            r.au_hits + r.au_fallbacks,
            r.au_fallbacks
        );
        let mut checked = 0usize;
        for inst in r.instances.iter().filter(|i| !i.is_background) {
            let key = inst.display_name.trim().to_ascii_uppercase();
            let frame = frames
                .get(&key)
                .unwrap_or_else(|| panic!("{} 的显示名 {} 不在 au01_2_1.x", inst.unit_id, inst.display_name));
            assert_eq!(
                inst.world,
                Mat4::from_rows(*frame),
                "{} 的世界矩阵应等于 au01_2_1.x 的 {} 帧",
                inst.unit_id,
                inst.display_name
            );
            checked += 1;
        }
        assert_eq!(checked, 21, "21 个单位实例全部来自 au 帧");
        let mu201 = r.instances.iter().find(|i| !i.is_background && i.unit_id == "MU201").expect("MU201 实例");
        assert_eq!(mu201.display_name, "ENEMY01");
        assert_eq!(mu201.world, Mat4::from_rows(frames["ENEMY01"]), "MU201 应取 ENEMY01 帧");
        let p = mu201.world.transform_point([0.0, 0.0, 0.0]);
        assert!((p[0] + 13900.0).abs() < 1.0, "ENEMY01 x={}", p[0]);
        assert!((p[1] - 2800.0).abs() < 1.0, "ENEMY01 y={}", p[1]);
        assert!((p[2] - 19800.0).abs() < 1.0, "ENEMY01 z={}", p[2]);
        // 0x0111 仍走同一 STAGE #87 路径：19/19 命中。
        let r1 = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        assert_eq!(r1.au_hits, 19, "0x0111 命中 19/19");
        assert_eq!(r1.au_fallbacks, 0, "0x0111 回退 0");
        eprintln!(
            "[au] 0x0111 mp01_1_1.tbl：命中 {}/{}，回退 {}",
            r1.au_hits,
            r1.au_hits + r1.au_fallbacks,
            r1.au_fallbacks
        );
    }

    #[test]
    fn camera_input_math_matches_docs_182_185() {
        // 方向键：Left(+32 yaw) / Up(+32 pitch)，每单位 ×0.005 rad。
        let mut yaw = 125f32.to_radians();
        let mut pitch = (-16f32).to_radians();
        apply_rotate(&mut yaw, &mut pitch, 32.0, 0.0);
        assert!((yaw - (125f32.to_radians() + 0.16)).abs() < 1e-6);
        apply_rotate(&mut yaw, &mut pitch, 0.0, 32.0);
        assert!((pitch - ((-16f32).to_radians() + 0.16)).abs() < 1e-6);
        // pitch 仅当 |new| < 0.4π 才写入：从 1.25 rad 加 0.5 → 1.75 被拒，保持 1.25。
        let mut py = 0.0f32;
        let mut pp = 1.25f32;
        apply_rotate(&mut py, &mut pp, 0.0, 100.0);
        assert_eq!(pp, 1.25);
        // 缩放：d' = d + d*a*0.001，夹 [min,max]；−96 拉近、+96 拉远。
        let mut d = 523.0f32;
        apply_zoom(&mut d, 100.0, 130000.0, -96.0);
        assert!((d - 472.792).abs() < 0.01, "d={d}");
        let mut d2 = 100.0f32;
        apply_zoom(&mut d2, 100.0, 130000.0, -96.0);
        assert_eq!(d2, 100.0);
        let mut d3 = 129000.0f32;
        apply_zoom(&mut d3, 100.0, 130000.0, 96.0);
        assert_eq!(d3, 130000.0);
        // 平移（sub_44E2F0）：v21 = -forward；a2=120,a3=0 → x += v21.z*v24；z += -v21.x*v24；y 不变。
        let f = forward_from_ypr(125f32.to_radians(), (-16f32).to_radians());
        let mut t = [0.0f32, 0.0, -12600.0];
        apply_pan(&mut t, f, 523.0, 120.0, 0.0);
        let v24 = 523.0 * 0.0022222223 * 120.0;
        assert!((t[0] + f[2] * v24).abs() < 0.01, "t={t:?}");
        assert!((t[2] + 12600.0 - f[0] * v24).abs() < 0.01, "t={t:?}");
        assert_eq!(t[1], 0.0);
    }

    #[test]
    fn real_mp01_1_1_camera_input_updates_pose() {
        let mut r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let (y, p, d, t) = r.camera_pose();
        assert!((y - 125f32.to_radians()).abs() < 1e-5);
        assert!((p + 16f32.to_radians()).abs() < 1e-5);
        assert!((d - 523.0).abs() < 0.01);
        assert!((t[0]).abs() < 0.01 && t[1].abs() < 0.01 && (t[2] + 12600.0).abs() < 0.01, "target={t:?}");
        r.rotate_camera(32.0, 0.0); // Left → yaw +0.16
        r.zoom_camera(-96.0); // 滚轮上/小键盘 + → 拉近 ×0.904
        let (y2, p2, d2, _) = r.camera_pose();
        assert!((y2 - y - 0.16).abs() < 1e-5, "yaw {y} → {y2}");
        assert!((p2 - p).abs() < 1e-6);
        assert!((d2 - 472.792).abs() < 0.01, "d={d2}");
        let eye = r.eye_target().0;
        assert!(eye[0] > -411.82, "yaw 增大后 eye 应转向（原 cam1 eye.x=-411.82）：{eye:?}");
    }

    /// `C` 切 cam1↔cam2（docs/182 §5.2 sub_42DA20 / docs/189）：cam2 用自身 yaw0/pitch0.35π/d119999，
    /// 对焦目标取当前 cam1 target（MU103）；再按 C 回 cam1 并恢复其交互后的状态。
    #[test]
    fn camera_toggle_switches_cam1_cam2_and_restores() {
        let mut r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        assert!(!r.camera_is_cam2(), "默认当前相机 cam1");
        r.rotate_camera(32.0, 0.0); // cam1 yaw 125°→约 134.17°
        r.zoom_camera(-96.0); // cam1 d 523→472.792
        let (y1, p1, d1, t1) = r.camera_pose();
        assert!(r.toggle_camera(), "第一次 C → cam2");
        assert!(r.camera_is_cam2());
        let (y2, p2, d2, t2) = r.camera_pose();
        assert!(y2.abs() < 1e-6, "cam2 yaw 初值 0");
        assert!((p2 - 0.35 * std::f32::consts::PI).abs() < 1e-6, "cam2 pitch 初值 0.35π");
        assert!((d2 - 119999.0).abs() < 0.01, "cam2 d 初值 119999");
        assert!((t2[0] - t1[0]).abs() < 0.01 && (t2[1] - t1[1]).abs() < 0.01 && (t2[2] - t1[2]).abs() < 0.01,
            "切 cam2 时对焦目标取 cam1 target：{t2:?} vs {t1:?}");
        // cam2 min=30000 / max=130000：119999 拉远 ×1.096 → 131518.9 → 夹到 130000。
        r.zoom_camera(96.0);
        assert_eq!(r.camera_pose().2, 130000.0);
        // cam2 旋转不污染 cam1。
        r.rotate_camera(-200.0, 0.0);
        assert!(!r.toggle_camera(), "第二次 C → 回 cam1");
        assert!(!r.camera_is_cam2());
        let (y3, p3, d3, t3) = r.camera_pose();
        assert!((y3 - y1).abs() < 1e-5 && (p3 - p1).abs() < 1e-5 && (d3 - d1).abs() < 0.01,
            "cam1 应恢复上次状态：{y3},{p3},{d3} vs {y1},{p1},{d1}");
        assert!((t3[0] - t1[0]).abs() < 0.01 && (t3[2] - t1[2]).abs() < 0.01);
    }

    /// 太空元素真实资产加载（只读 D:\ga）：0x0111 有 planet + flare；0x0121 不启用。
    /// 世界点取自真实 `ao01_1_1.x` 帧；尺寸取自真实 mox `[Mesh] #4/#5`（语义未证）；
    /// 行星贴图 DDS 严格解码（64×64、真实 alpha 软边、BGRA→RGBA 样本点）；光斑 BMP 黑底不透明
    /// （只有加法混合才透明）。
    #[test]
    fn real_mp01_1_1_loads_space_elements_but_0121_does_not() {
        let r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        assert_eq!(r.space.len(), 2, "planet + flare 都应加载：warnings={:?}", r.warnings);
        assert!(!r.warnings.iter().any(|w| w.contains("太空元素")), "0x0111 太空元素不应有 warning：{:?}", r.warnings);
        assert!(r.info.contains("太空元素近似"), "info 应标注近似：{}", r.info);
        assert_eq!(r.space[0].kind, SpaceKind::Planet, "先行星（普通 alpha）");
        assert_eq!(r.space[1].kind, SpaceKind::Flare, "后光斑（加法）");

        let planet = &r.space[0];
        assert_eq!(planet.texture_key, SPACE_PLANET_KEY);
        assert_eq!(planet.world_size, [5000.0, 5000.0], "ob20A.mox [Mesh] #4/#5（语义未证）");
        let want_planet = [-41852.4062f32, 0.0, 115131.852];
        for (i, want) in want_planet.iter().enumerate() {
            assert!(
                (planet.world_point[i] - want).abs() < 0.02,
                "planet_01 world[{i}] = {}，期望 {want}",
                planet.world_point[i]
            );
        }
        let ps = r.textures.get(SPACE_PLANET_KEY).expect("行星 DDS 贴图应已解码");
        assert_eq!((ps.width, ps.height), (64, 64));
        assert_eq!(ps.pixels.len(), 64 * 64 * 4);
        // DDS 文件 BGRA → Surface RGBA（真实样本点，见 fmt-x real_ob20a_0_dds_decodes_to_rgba_surface）。
        assert_eq!(&ps.pixels[(8 * 64 + 16) * 4..(8 * 64 + 16) * 4 + 4], &[16, 16, 15, 255]);
        assert_eq!(&ps.pixels[0..4], &[30, 30, 30, 0], "左上角半透明/全透明 alpha 保留");
        let n_soft = ps.pixels.chunks_exact(4).filter(|p| p[3] > 0 && p[3] < 255).count();
        assert_eq!(n_soft, 4096 - 883 - 2598, "真实 DDS 软边 alpha 保留（不是全 255 掩码）");
        assert!(!ps.is_opaque());

        let flare = &r.space[1];
        assert_eq!(flare.texture_key, SPACE_FLARE_KEY);
        assert_eq!(flare.world_size, [60000.0, 30000.0], "ob60A.mox [Mesh] #4/#5（语义未证）");
        let want_flare = [12770.8936f32, 17191.873, 121568.922];
        for (i, want) in want_flare.iter().enumerate() {
            assert!(
                (flare.world_point[i] - want).abs() < 0.02,
                "frea_01 world[{i}] = {}，期望 {want}",
                flare.world_point[i]
            );
        }
        let fs = r.textures.get(SPACE_FLARE_KEY).expect("光斑 BMP 应已解码");
        assert_eq!((fs.width, fs.height), (64, 64));
        assert_eq!(fs.pixels.len(), 64 * 64 * 4);
        // 24bpp BMP → alpha=255；黑底像素 [0,0,0,255] 在加法混合下透明、普通 alpha 下会是黑块。
        assert!(
            fs.pixels.chunks_exact(4).any(|p| p == [0, 0, 0, 255]),
            "有黑底不透明像素（所以必须加法混合）"
        );
        assert!(
            fs.pixels.chunks_exact(4).any(|p| p[0] > 200 && p[1] > 200 && p[2] > 200),
            "有真实亮光斑像素"
        );
        assert!(fs.is_opaque(), "BMP 解码 alpha 全 255");

        // 0x0121：SCENE #51 指向的 ao01_2_1.x 不存在 → 按约定不启用太空元素（不加载贴图、不加 warning）。
        let r2 = SlgReal3d::load_default(0x0121).expect("mp01_2_1 真实 3D 加载");
        assert!(r2.space.is_empty(), "0x0121 不应启用太空元素");
        assert!(!r2.textures.contains_key(SPACE_PLANET_KEY));
        assert!(!r2.textures.contains_key(SPACE_FLARE_KEY));
        assert!(!r2.warnings.iter().any(|w| w.contains("太空元素")), "{:?}", r2.warnings);
        assert!(r2.info.contains("仅 0x0111"), "info 应说明 0x0121 不启用：{}", r2.info);
    }

    /// 投影单测：真实相机 + 真实 ao 世界点，用纯相机矩阵复核 NDC/屏幕坐标（y 不反）。
    /// 1) 默认 cam1 看 MU103 近景：两点都在相机背后（clip.w<0）→ 不可见；
    /// 2) `--camera cam2` 初值（pitch=0.35π, d=119999, target=原点）：w>0 但两点都出屏 → 不可见；
    /// 3) 7×Down 抬到地平线（pitch 1.09956−1.12=−0.02044 rad）：中心在屏内但 view 深度≈235k/242k
    ///    > far=188100（NDC z>1）→ 仍不画；
    /// 4) 再 14×Wheel(+1)（zoom −96 → d 夹到 cam2 min=30000）：depth≈145k/152k < far →
    ///    planet_01 在 (61.66, 254.53)、约 30.86px；frea_01 在 (395.31, 153.30)、约 353.81×176.90px。
    #[test]
    fn space_projection_matches_pure_camera_matrix_for_real_points() {
        let logical = (640u32, 480u32);
        let assets = Assets::open_default().expect("真实资产");
        let aspect = 640.0f32 / 480.0;

        // ---- 1) 默认 cam1 ----
        let r1 = SlgReal3d::load_default(0x0111).expect("mp01_1_1");
        assert_eq!(r1.space.len(), 2);
        let vp1 = r1.camera.view.mul(&r1.camera.projection(aspect));
        for el in &r1.space {
            let p = el.world_point;
            let clip = vp1.transform_vec4([p[0], p[1], p[2], 1.0]);
            assert!(clip[3] < 0.0, "{:?} 默认 cam1 应在相机背后：clip.w={}", el.kind, clip[3]);
            assert!(project_world_point(&r1.camera, p, logical).is_none());
        }
        assert!(r1.space_layout(logical).is_empty(), "cam1 默认近景不应出现太空精灵");

        // ---- 2) --camera cam2 初值（与 SlgReal3d::load(assets, 0x0111, true) 完全同路径）----
        let mut r = SlgReal3d::load(&assets, 0x0111, true).expect("mp01_1_1 + cam2 初值");
        assert!(r.camera_is_cam2());
        let (yaw, pitch, dist, target) = r.camera_pose();
        assert_eq!(yaw, 0.0);
        assert!((pitch - 0.35 * std::f32::consts::PI).abs() < 1e-6);
        assert_eq!(dist, 119999.0);
        assert_eq!(target, [0.0, 0.0, 0.0], "load_default_cam2 的 cam2 初值 target=原点");
        for el in &r.space {
            let p = el.world_point;
            let pt = project_world_point(&r.camera, p, logical).expect("cam2 初值两点都在相机前方");
            assert!(
                pt.ndc_x.abs() > 1.0 || pt.ndc_y.abs() > 1.0,
                "{:?} cam2 初值应出屏：ndc=({:.3},{:.3})",
                el.kind,
                pt.ndc_x,
                pt.ndc_y
            );
        }
        assert!(r.space_layout(logical).is_empty(), "cam2 初值不应出现太空精灵");

        // ---- 3) 7×Down（rotate_camera(0,-32)：pitch += -32×0.005 = -0.16 rad/次）----
        for _ in 0..7 {
            r.rotate_camera(0.0, -32.0);
        }
        let (_, pitch_h, dist_h, _) = r.camera_pose();
        let want_pitch = 0.35 * std::f32::consts::PI - 7.0 * 0.16;
        assert!((pitch_h - want_pitch).abs() < 1e-5, "7×Down 后 pitch={pitch_h}，期望 {want_pitch}");
        for el in &r.space {
            let p = el.world_point;
            let pt = project_world_point(&r.camera, p, logical).expect("地平线相机前方");
            assert!(
                (-1.0..=1.0).contains(&pt.ndc_x) && (-1.0..=1.0).contains(&pt.ndc_y),
                "{:?} 7×Down 后中心应在屏内：ndc=({:.3},{:.3})",
                el.kind,
                pt.ndc_x,
                pt.ndc_y
            );
            assert!(pt.depth > r.far, "{:?} depth={} 应 > far={}", el.kind, pt.depth, r.far);
            assert!(pt.ndc_z > 1.0, "{:?} 应被远平面裁剪：ndc_z={}", el.kind, pt.ndc_z);
        }
        assert!(
            r.space_layout(logical).is_empty(),
            "未拉近时两点 depth≈235k/242k > far=188100，按 3D 裁剪口径不画"
        );

        // ---- 4) 14×Wheel(+1)（cam_zoom(-96)：d += d×(-0.096)，夹到 cam2 min=30000）----
        for _ in 0..14 {
            r.zoom_camera(-96.0);
        }
        let (_, _, dist_z, _) = r.camera_pose();
        assert!((dist_z - 30000.0).abs() < 0.01, "14 次拉近后应夹到 min=30000：d={dist_z}");
        assert!((dist_h - 119999.0).abs() < 0.01);

        let layout = r.space_layout(logical);
        assert_eq!(layout.len(), 2, "拉近后 planet + flare 都应可见：{layout:?}");
        let planet = layout.iter().find(|l| l.kind == SpaceKind::Planet).expect("planet layout");
        let flare = layout.iter().find(|l| l.kind == SpaceKind::Flare).expect("flare layout");
        assert!(!planet.additive, "行星普通 alpha（additive=false）");
        assert!(flare.additive, "CFlare 光斑加法混合（additive=true）");

        // 独立纯相机矩阵复核：clip → NDC → 逻辑屏幕（NDC y 向上 → 屏幕 y 向下），
        // 以及 px = world·H / (2·tan(fovY/2)·clip.w)。
        let vp = r.camera.view.mul(&r.camera.projection(aspect));
        let tan_half = (r.camera.fov_y_rad * 0.5).tan();
        for (kind, wx, wy) in [(SpaceKind::Planet, 5000.0f32, 5000.0f32), (SpaceKind::Flare, 60000.0, 30000.0)] {
            let el = r.space.iter().find(|e| e.kind == kind).unwrap();
            let l = layout.iter().find(|l| l.kind == kind).unwrap();
            let p = el.world_point;
            let c = vp.transform_vec4([p[0], p[1], p[2], 1.0]);
            assert!(c[3] > 0.0);
            let (nx, ny, nz) = (c[0] / c[3], c[1] / c[3], c[2] / c[3]);
            assert!((-1.0..=1.0).contains(&nx) && (-1.0..=1.0).contains(&ny) && (0.0..=1.0).contains(&nz));
            let sx = (nx * 0.5 + 0.5) * 640.0;
            let sy = (0.5 - ny * 0.5) * 480.0;
            assert!((l.center[0] - sx).abs() < 1e-3, "{kind:?} center.x {} vs 纯矩阵 {sx}", l.center[0]);
            assert!((l.center[1] - sy).abs() < 1e-3, "{kind:?} center.y {} vs 纯矩阵 {sy}", l.center[1]);
            assert!((l.depth - c[3]).abs() < 0.05, "{kind:?} depth {} vs {}", l.depth, c[3]);
            let expect_h = wy * 480.0 / (2.0 * tan_half * c[3]);
            let expect_w = wx * 480.0 / (2.0 * tan_half * c[3]);
            assert!((l.width - expect_w).abs() < 0.02, "{kind:?} width {} vs {expect_w}", l.width);
            assert!((l.height - expect_h).abs() < 0.02, "{kind:?} height {} vs {expect_h}", l.height);
            assert!((l.x - (sx - l.width * 0.5)).abs() < 1e-3, "{kind:?} 左上角 x = 中心 − w/2");
            assert!((l.y - (sy - l.height * 0.5)).abs() < 1e-3, "{kind:?} 左上角 y = 中心 − h/2");
        }

        // 真值（horizon = cam2 初值 + 7×Down + 14×Wheel(+1)，与 Python 双精度独立模拟一致）。
        assert!((planet.center[0] - 61.66).abs() < 0.1, "planet center.x={}", planet.center[0]);
        assert!((planet.center[1] - 254.53).abs() < 0.1, "planet center.y={}（NDC y 向上→屏幕向下）", planet.center[1]);
        assert!((planet.width - 30.86).abs() < 0.1, "planet width={}", planet.width);
        assert!((planet.height - planet.width).abs() < 0.02, "5000×5000 正方形");
        assert!((flare.center[0] - 395.31).abs() < 0.1, "flare center.x={}", flare.center[0]);
        assert!((flare.center[1] - 153.30).abs() < 0.1, "flare center.y={}", flare.center[1]);
        assert!((flare.width - 353.81).abs() < 0.2, "flare width={}", flare.width);
        assert!((flare.height - 176.90).abs() < 0.1, "flare height={}", flare.height);
        // 不巨大/不超出 640×480：整块公告板（planet 30.9px、flare 353.8×176.9px）都在屏内。
        for l in &layout {
            assert!(
                l.x >= 0.0 && l.y >= 0.0 && l.x + l.width <= 640.0 && l.y + l.height <= 480.0,
                "{:?} 应整块在 640×480 屏内：{l:?}",
                l.kind
            );
        }
        // 行星不是黑框：真实 DDS 的 alpha 软边 + 非零 RGB；只会在 30.9×30.9 的区域普通 alpha 混合。

        // 高清逻辑分辨率（Renderer::set_logical_size(1280,960)）：同 aspect 下坐标/尺寸等比 ×2。
        let hd = r.space_layout((1280, 960));
        assert_eq!(hd.len(), 2);
        let hd_planet = hd.iter().find(|l| l.kind == SpaceKind::Planet).unwrap();
        let hd_flare = hd.iter().find(|l| l.kind == SpaceKind::Flare).unwrap();
        assert!((hd_planet.center[0] - planet.center[0] * 2.0).abs() < 0.02);
        assert!((hd_planet.center[1] - planet.center[1] * 2.0).abs() < 0.02);
        assert!((hd_planet.width - planet.width * 2.0).abs() < 0.02);
        assert!((hd_flare.center[0] - flare.center[0] * 2.0).abs() < 0.02);
        assert!((hd_flare.width - flare.width * 2.0).abs() < 0.02);
    }

    /// 资产缺失 / 解析失败：warning + 禁用受影响元素，绝不 panic、不留下半张贴图。
    /// 用真实 `mp01_1_1.tbl` 的 SCENE 键，注入读取失败。
    #[test]
    fn space_assets_missing_warns_and_disables_without_panic() {
        let assets = Assets::open_default().expect("真实资产");
        let stage_bytes = assets.read_path("mp01_1_1.tbl").expect("mp01_1_1.tbl");
        let stage = fmt_slg::StageTable::parse(&stage_bytes).expect("解析 mp01_1_1.tbl");
        let ao_ok = |name: &str| name.eq_ignore_ascii_case("ao01_1_1.x");

        // ① 全部读不到 → 只一条 ao 不可用 warning，两类都禁用，不 panic。
        let mut textures = HashMap::new();
        let mut warnings = Vec::new();
        let mut out = Vec::new();
        load_space_elements(
            &stage,
            &|_name: &str| Err("注入：资产缺失".to_owned()),
            &mut textures,
            &mut warnings,
            &mut out,
        );
        assert!(out.is_empty() && textures.is_empty());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("ao 帧不可用") && warnings[0].contains("禁用"), "{warnings:?}");

        // ② ao 可读，其它都缺失 → frea / planet 各一条禁用 warning，不加载、不 panic。
        let mut textures = HashMap::new();
        let mut warnings = Vec::new();
        let mut out = Vec::new();
        load_space_elements(
            &stage,
            &|name: &str| {
                if ao_ok(name) {
                    assets.read_path(name)
                } else {
                    Err("注入：资产缺失".to_owned())
                }
            },
            &mut textures,
            &mut warnings,
            &mut out,
        );
        assert!(out.is_empty() && textures.is_empty());
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("frea_01") && w.contains("禁用")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("planet_01") && w.contains("禁用")), "{warnings:?}");

        // ③ ao / 表 / mox 都可读，只有最终贴图缺失（读或解码失败）→ 同样逐元素禁用。
        let mut textures = HashMap::new();
        let mut warnings = Vec::new();
        let mut out = Vec::new();
        load_space_elements(
            &stage,
            &|name: &str| {
                if name.eq_ignore_ascii_case("ob60A.bmp") || name.eq_ignore_ascii_case("ob20A_0.dds") {
                    Err("注入：贴图缺失".to_owned())
                } else {
                    assets.read_path(name)
                }
            },
            &mut textures,
            &mut warnings,
            &mut out,
        );
        assert!(out.is_empty() && textures.is_empty());
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("CFlare") && w.contains("禁用")), "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("行星") && w.contains("禁用")), "{warnings:?}");

        // ④ 只缺光斑贴图：行星照常加载（部分失败不影响另一项）。
        let mut textures = HashMap::new();
        let mut warnings = Vec::new();
        let mut out = Vec::new();
        load_space_elements(
            &stage,
            &|name: &str| {
                if name.eq_ignore_ascii_case("ob60A.bmp") {
                    Err("注入：光斑贴图缺失".to_owned())
                } else {
                    assets.read_path(name)
                }
            },
            &mut textures,
            &mut warnings,
            &mut out,
        );
        assert_eq!(out.len(), 1, "只剩行星：{out:?}");
        assert_eq!(out[0].kind, SpaceKind::Planet);
        assert!(textures.contains_key(SPACE_PLANET_KEY) && !textures.contains_key(SPACE_FLARE_KEY));
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("frea_01") && warnings[0].contains("禁用"), "{warnings:?}");
    }

    /// `--cam-script m2watch`（docs/221）：3D MU101 挪到 3D MU201 旁 1500 后，机位在
    /// 125°/90°/60°/45° 候选中选「可行且距离最小」者（首选原版 cam1 首帧朝向 125°），
    /// 两套相机都设同一机位、不切换 active；两舰 AABB 并集 8 角完整落在 NDC 边距 0.86 内。
    #[test]
    #[cfg(feature = "debug-tools")]
    fn m2watch_view_moves_mu101_next_to_mu201_and_frames_both() {
        let assets = Assets::open_default().expect("真实资产");
        let mut r = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        let idx = |r: &SlgReal3d, id: &str| {
            r.instances
                .iter()
                .position(|i| !i.is_background && i.unit_id == id)
                .unwrap_or_else(|| panic!("缺 3D 实例 {id}"))
        };
        let wi = idx(&r, "MU101");
        let ti = idx(&r, "MU201");
        let mut watcher_rot_before = r.instances[wi].world;
        let mu201_world_before = r.instances[ti].world;
        let mu201_before = mu201_world_before.transform_point([0.0; 3]);
        let view = r.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("m2watch 机位");
        // ① MU201 未被挪动（真实 ENEMY01 au 帧），MU101 从 GA002 挪到 MU201 + (1500,0,0)。
        assert_eq!(r.instances[ti].world, mu201_world_before, "MU201 实例不得改动");
        assert!((view.target_pos[0] - mu201_before[0]).abs() < 1e-3);
        assert_eq!(view.watcher_display, "GA002", "MU101 的 au 帧显示名");
        assert_eq!(view.target_display, "ENEMY01", "MU201 的 au 帧显示名");
        assert!((view.watcher_before[0] - 2800.0).abs() < 1.0, "{:?}", view.watcher_before);
        assert!((view.watcher_before[1] - 600.0).abs() < 1.0, "{:?}", view.watcher_before);
        assert!((view.watcher_before[2] + 6800.0).abs() < 1.0, "{:?}", view.watcher_before);
        assert!((view.watcher_after[0] - (view.target_pos[0] + 1500.0)).abs() < 1e-3);
        assert!((view.watcher_after[1] - view.target_pos[1]).abs() < 1e-3);
        assert!((view.watcher_after[2] - view.target_pos[2]).abs() < 1e-3);
        let mu101_after = r.instances[wi].world.transform_point([0.0; 3]);
        for a in 0..3 {
            assert!((mu101_after[a] - view.watcher_after[a]).abs() < 1e-2, "{mu101_after:?} vs {:?}", view.watcher_after);
        }
        // 只平移：左上 3×3 旋转/缩放不变（最后一行改了平移）。
        watcher_rot_before.rows[3] = r.instances[wi].world.rows[3];
        assert_eq!(watcher_rot_before, r.instances[wi].world, "只改 MU101 平移，不动旋转");
        let gap = len3([
            view.watcher_after[0] - view.target_pos[0],
            view.watcher_after[1] - view.target_pos[1],
            view.watcher_after[2] - view.target_pos[2],
        ]);
        assert!((gap - 1500.0).abs() < 0.01, "两舰 3D 间距应为 1500：{gap}");

        // ② 相机：pitch=-16°（原版 cam1 首帧）；候选 125/90/60/45° 全评估并记录；
        // 125°（原版 cam1 首帧朝向/受光面）可行且不比旧 yaw=0 参考机位远 → 保留 125°；
        // 否则在 90/60/45° 可行候选中取所需距离最小者。active 仍是 cam1；cam2 也写入同一机位。
        let (yaw, pitch, dist, target) = r.camera_pose();
        let chosen: Vec<&M2WatchCandidate> = view.candidates.iter().filter(|c| c.chosen).collect();
        assert_eq!(chosen.len(), 1, "恰有一个选中候选：{:?}", view.candidates);
        assert_eq!(view.candidates.len(), 4, "候选 = 125/90/60/45°：{:?}", view.candidates);
        assert_eq!(view.candidates[0].yaw_deg, 125.0, "首选 = 原版 cam1 首帧朝向 125°");
        assert!(view.candidates[0].chosen, "真实布局下 125° 可行且比旧 yaw=0（2771.8）近 → 应保留 125°：{:?}", view.candidates);
        assert_eq!(chosen[0].yaw_deg, 125.0);
        // 其余候选也全部可行并记录（90° 在 pitch=-16° 下两舰几乎同屏幕 x、上下错开，见 center_sep_ndc）。
        assert!(view.candidates[1..].iter().all(|c| c.dist.is_some()), "90/60/45° 均应可行：{:?}", view.candidates);
        for c in &view.candidates {
            assert!(c.ndc_bounds[0] >= -0.861 && c.ndc_bounds[1] <= 0.861 && c.ndc_bounds[2] >= -0.861 && c.ndc_bounds[3] <= 0.861, "{c:?}");
            assert!(c.center_sep_ndc > 0.0, "记录两舰中心投影间距：{c:?}");
        }
        assert!(view.candidates[1].dist.unwrap() < view.candidates[2].dist.unwrap() && view.candidates[2].dist.unwrap() < view.candidates[3].dist.unwrap());
        // 回退规则（仅当 125° 不可行或比旧 yaw=0 参考 2771.8 更远时触发）：90/60/45° 中所需距离最小的是 90°（≈1945）。
        let fallback = view.candidates.iter().skip(1).filter_map(|c| c.dist.map(|d| (c.yaw_deg, d)))
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).expect("有可行回退候选");
        assert_eq!(fallback.0, 90.0, "回退应选候选里所需距离最小的 90°：{fallback:?}");
        assert!((chosen[0].dist.expect("选中候选可行") - view.dist).abs() < 1e-3);
        assert!((yaw - view.yaw).abs() < 1e-6, "yaw={yaw} view.yaw={}", view.yaw);
        assert!((view.yaw.to_degrees() - 125.0).abs() < 1e-3, "选中 yaw 应为 125°：{}", view.yaw.to_degrees());
        assert!((view.dist - 2451.0).abs() < 2.0, "125° 所需距离 ≈2451.0（旧 yaw=0 为 2771.8）：{}", view.dist);
        assert!((pitch + 16f32.to_radians()).abs() < 1e-6, "pitch={pitch}");
        assert!(!r.camera_is_cam2(), "m2watch 不切换 active 相机");
        assert_eq!(target, view.target);
        assert!((dist - view.dist).abs() < 1e-4);
        assert!((r.cam2.yaw - view.yaw).abs() < 1e-6 && (r.cam2.pitch - view.pitch).abs() < 1e-6);
        assert!((r.cam2.dist - view.dist).abs() < 1e-4 && r.cam2.target == view.target);
        assert!((r.cam1.min - 100.0).abs() < 1e-6 && (r.cam2.min - 30000.0).abs() < 1e-6, "min 不改");
        // 两舰世界 AABB 并集 8 个角都在 NDC 边距 0.86 内 → 完整在 640×480 画面内。
        assert!(
            view.ndc_bounds[0] >= -0.861 && view.ndc_bounds[1] <= 0.861,
            "水平 NDC 越界：{:?}",
            view.ndc_bounds
        );
        assert!(
            view.ndc_bounds[2] >= -0.861 && view.ndc_bounds[3] <= 0.861,
            "垂直 NDC 越界：{:?}",
            view.ndc_bounds
        );
        assert!(view.screen_bounds[0] >= 0.0 && view.screen_bounds[2] <= 640.0, "{:?}", view.screen_bounds);
        assert!(view.screen_bounds[1] >= 0.0 && view.screen_bounds[3] <= 480.0, "{:?}", view.screen_bounds);
        // 选中候选的 NDC 与最终用真实 view·projection 重算的 NDC 一致（误差 < 2e-3）。
        for a in 0..4 {
            assert!(
                (chosen[0].ndc_bounds[a] - view.ndc_bounds[a]).abs() < 2e-3,
                "候选 NDC vs 投影 NDC [{a}]：{:?} vs {:?}",
                chosen[0].ndc_bounds,
                view.ndc_bounds
            );
        }
        let bw = view.screen_bounds[2] - view.screen_bounds[0];
        let bh = view.screen_bounds[3] - view.screen_bounds[1];
        assert!(bw > 400.0 && bw < 620.0, "两舰应占大半屏宽且不出画：{bw}（{:?}）", view.screen_bounds);
        assert!(bh > 150.0 && bh < 470.0, "两舰应有可见高度且不出画：{bh}（{:?}）", view.screen_bounds);
        // 距离必须明显小于旧 yaw=0 机位（docs/219 的 2771.8）才算「拉近」。
        assert!(view.dist < 2771.8, "新机位应比旧 yaw=0 的 d=2771.8 更近：{}", view.dist);

        // ③ 两舰中心都在画面内且各自完整入屏（各自 AABB 8 角投影在 640×480 内）；
        // yaw=125° 下 MU101 在 MU201 左侧、水平间距约 300px（不重叠）。
        let p201 = project_world_point(&r.camera, view.target_pos, (640, 480)).expect("MU201 投影");
        let p101 = project_world_point(&r.camera, view.watcher_after, (640, 480)).expect("MU101 投影");
        assert!(p201.screen_x > 0.0 && p201.screen_x < 640.0, "MU201 x={}", p201.screen_x);
        assert!(p101.screen_x > 0.0 && p101.screen_x < 640.0, "MU101 x={}", p101.screen_x);
        assert!(p101.screen_x < p201.screen_x, "yaw=125°：MU101 x={} 应在 MU201 x={} 左侧", p101.screen_x, p201.screen_x);
        assert!(p201.screen_x - p101.screen_x > 250.0, "两舰屏幕水平间距应 >250px：{}", p201.screen_x - p101.screen_x);
        assert!((p201.screen_y - 240.0).abs() < 160.0 && (p101.screen_y - 240.0).abs() < 160.0, "两舰中心应在画面中部：MU201 y={} MU101 y={}", p201.screen_y, p101.screen_y);
        let (a101min, a101max) = r.debug_instance_world_bounds(wi).unwrap();
        let (a201min, a201max) = r.debug_instance_world_bounds(ti).unwrap();
        for (label, mn, mx) in [("MU101", a101min, a101max), ("MU201", a201min, a201max)] {
            for ix in 0..2 {
                for iy in 0..2 {
                    for iz in 0..2 {
                        let c = [if ix == 0 { mn[0] } else { mx[0] }, if iy == 0 { mn[1] } else { mx[1] }, if iz == 0 { mn[2] } else { mx[2] }];
                        let p = project_world_point(&r.camera, c, (640, 480)).expect(label);
                        assert!(p.ndc_x.abs() <= 0.861 && p.ndc_y.abs() <= 0.861, "{label} 角 {c:?} 越界 NDC=({},{})", p.ndc_x, p.ndc_y);
                    }
                }
            }
        }
        eprintln!(
            "[m2watch] 机位 target={:?} 选中 yaw={:.1}° pitch=-16° d={:.1}；NDC={:?} 屏幕包围盒={:?}；MU101 屏幕中心=({:.1},{:.1}) MU201 屏幕中心=({:.1},{:.1})；MU101 AABB={:?}..{:?}；MU201 AABB={:?}..{:?}",
            view.target, view.yaw.to_degrees(), view.dist, view.ndc_bounds, view.screen_bounds,
            p101.screen_x, p101.screen_y, p201.screen_x, p201.screen_y, a101min, a101max, a201min, a201max
        );
        eprintln!("[m2watch] 候选：{:?}", view.candidates);

        // ④ `--camera cam2`：active 仍是 cam2（不切回 cam1），也被设到同一观测机位。
        let mut r2 = SlgReal3d::load(&assets, 0x0111, true).expect("cam2 真实 3D 加载");
        assert!(r2.camera_is_cam2());
        let v2 = r2.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("cam2 m2watch 机位");
        assert!(r2.camera_is_cam2(), "m2watch 不改 active 相机选择");
        let (y2, p2, d2, t2) = r2.camera_pose();
        assert!((y2 - v2.yaw).abs() < 1e-6 && (y2 - view.yaw).abs() < 1e-6 && (p2 - v2.pitch).abs() < 1e-6 && (d2 - v2.dist).abs() < 1e-4 && t2 == v2.target);
        assert!((v2.dist - view.dist).abs() < 1e-3, "cam2 入口的 m2watch 机位应与 cam1 入口一致：{} vs {}", v2.dist, view.dist);
        assert!(v2.ndc_bounds[1] <= 0.861 && v2.ndc_bounds[0] >= -0.861, "{:?}", v2.ndc_bounds);

        // ⑤ 缺实例/非法 gap → None，且不在中途 panic。
        let mut r3 = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        let pose_before = r3.camera_pose();
        assert!(r3.debug_frame_m2watch("MU999", "MU201", 1500.0).is_none());
        assert!(r3.debug_frame_m2watch("MU101", "MU201", 0.0).is_none());
        assert_eq!(r3.camera_pose(), pose_before, "缺实例时不动相机");
    }

    #[test]
    fn beam_head_pos_is_sub_457ca0_linear_progress_and_clamped() {
        // sub_457CA0 L61598-61603：p = 1 − (3.0 − flight)/3.0；位置 = start + (end−start)·p。
        let s = [1500.0, 600.0, 6000.0];
        let e = [0.0, 600.0, 6000.0];
        assert_eq!(beam_head_pos(s, e, 0.0), s, "p=0 → 起点");
        assert_eq!(beam_head_pos(s, e, 0.25), [1125.0, 600.0, 6000.0]);
        assert_eq!(beam_head_pos(s, e, 0.5), [750.0, 600.0, 6000.0], "p=0.5 = 中点");
        assert_eq!(beam_head_pos(s, e, 1.0), e, "p=1 → 终点");
        assert_eq!(beam_head_pos(s, e, -3.0), s, "进度夹到 0");
        assert_eq!(beam_head_pos(s, e, 7.0), e, "进度夹到 1");
        assert_eq!(beam_head_pos(s, e, f32::NAN), s, "NaN 进度退回起点");
    }

    #[test]
    fn beam_plan_uses_real_mesh_instances_from_start_to_progress_head() {
        let s = [1500.0, 600.0, 6000.0];
        let e = [0.0, 600.0, 6000.0];
        let fwd = forward_from_ypr(0.0, (-16f32).to_radians());
        let plan = beam_plan(s, e, 0.5, 0, None, fwd, 0);
        assert_eq!(plan.len(), FX_BEAM_TRAIL_COUNT + 2, "12 trail + head + muzzle");
        // 头部 = 最后一个 trail 之后的第 1 项（倒数第 2）：位于 start→end 的 p=0.5 中点。
        let head = plan[FX_BEAM_TRAIL_COUNT];
        let hp = head.world.transform_point([0.0, 0.0, 0.0]);
        assert!((hp[0] - 750.0).abs() < 1e-3 && (hp[1] - 600.0).abs() < 1e-3 && (hp[2] - 6000.0).abs() < 1e-3, "head={hp:?}");
        assert_eq!(head.tint, 1.0, "头部最亮");
        assert_eq!(head.world.rows[0][0], FX_BEAM_HEAD_SCALE);
        assert_eq!(head.world.rows[2][2], FX_BEAM_HEAD_SCALE);
        // 轨迹实例：t=1/12…1 → 位置在 start→head 之间单调推进，tint 单调变亮，scale 单调变大。
        let mut prev_x = f32::INFINITY;
        let mut prev_tint = 0.0;
        let mut prev_scale = 0.0;
        for (i, d) in plan[..FX_BEAM_TRAIL_COUNT].iter().enumerate() {
            let p = d.world.transform_point([0.0, 0.0, 0.0]);
            let t = (i + 1) as f32 / FX_BEAM_TRAIL_COUNT as f32;
            assert!((p[0] - (1500.0 + (750.0 - 1500.0) * t)).abs() < 1e-3, "trail[{i}] x={}", p[0]);
            assert!(p[0] < prev_x, "trail 从枪口向头部推进");
            assert!(d.tint > prev_tint && d.tint <= 0.70);
            assert!(d.world.rows[0][0] > prev_scale);
            // 只做统一缩放+平移（行主序第 4 行平移 = 位置）。
            assert_eq!(d.world.rows[3], [p[0], p[1], p[2], 1.0]);
            prev_x = p[0];
            prev_tint = d.tint;
            prev_scale = d.world.rows[0][0];
        }
        // 枪口闪光固定在起点；模型 0=光束 oe130A01。
        let muzzle = plan[FX_BEAM_TRAIL_COUNT + 1];
        assert_eq!(muzzle.world.transform_point([0.0, 0.0, 0.0]), s);
        assert!(plan.iter().all(|d| d.model == 0));
        // p=0（发射瞬间）：头与全部轨迹都聚在起点 → 可见的枪口光斑。
        let launch = beam_plan(s, e, 0.0, 0, None, fwd, 0);
        assert!(launch.iter().all(|d| {
            let p = d.world.transform_point([0.0, 0.0, 0.0]);
            (p[0] - 1500.0).abs() < 1e-3 && (p[1] - 600.0).abs() < 1e-3
        }));
        // 槽 1 略小（0.86×），避免与槽 0 头部完全重叠时不可区分。
        let s1 = beam_plan(s, e, 0.5, 0, None, fwd, 1);
        assert_eq!(s1[FX_BEAM_TRAIL_COUNT].world.rows[0][0], FX_BEAM_HEAD_SCALE * 0.86);

        // 束身：真实 oe130A02 模型（model=3）追加在末尾，共 FX_BEAM_BODY_SEGMENTS 段。
        let with_body = beam_plan(s, e, 0.5, 0, Some(3), fwd, 0);
        let n = FX_BEAM_BODY_SEGMENTS;
        assert_eq!(with_body.len(), FX_BEAM_TRAIL_COUNT + 2 + n, "12 trail + head + muzzle + 10 束身段");
        assert!(with_body[..FX_BEAM_TRAIL_COUNT + 2].iter().all(|d| d.model == 0), "前 14 项仍是 oe130A01 星芒");
        let body = &with_body[FX_BEAM_TRAIL_COUNT + 2..];
        assert!(body.iter().all(|d| d.model == 3));
        for (i, d) in body.iter().enumerate() {
            let p = d.world.transform_point([0.0, 0.0, 0.0]);
            let t = (i as f32 + 0.5) / n as f32;
            assert!((p[0] - (1500.0 + (750.0 - 1500.0) * t)).abs() < 1e-3, "body[{i}] = {p:?}");
            assert_eq!((p[1], p[2]), (600.0, 6000.0), "束身段在枪口→头部的直线上");
            // 局部 X 轴（rows[0]）沿屏幕上的光束方向（−X）：y/z 分量为 0、x 为负。
            let row0 = d.world.rows[0];
            assert!(row0[0] < 0.0 && row0[1].abs() < 1e-4 && row0[2].abs() < 1e-4, "body[{i}] local X = {row0:?}");
            // 实际覆盖长度 = 24×|row0| = 段长×OVERLAP（相邻段重叠无缝）。
            let covered = (row0[0] * row0[0] + row0[1] * row0[1] + row0[2] * row0[2]).sqrt() * 24.0;
            assert!((covered - (750.0 / n as f32) * FX_BEAM_BODY_OVERLAP).abs() < 1e-2, "body[{i}] covered={covered}");
            // 局部 Y 轴（rows[1]）朝上且垂直于相机 forward（在屏幕平面内）。
            let row1 = d.world.rows[1];
            assert!(row1[1] > 0.0, "body[{i}] local Y 应朝上：{row1:?}");
            assert!(dot3([row1[0], row1[1], row1[2]], fwd).abs() < 1e-3, "body[{i}] local Y 应在屏幕平面：{row1:?}");
            // 粗细 = 24×|row1| = FX_BEAM_BODY_THICKNESS_SCALE。
            let thick = (row1[0] * row1[0] + row1[1] * row1[1] + row1[2] * row1[2]).sqrt() * 24.0;
            assert!((thick - FX_BEAM_BODY_THICKNESS_SCALE * 24.0).abs() < 1e-2, "body[{i}] thick={thick}");
        }
        // 槽 1 束身/星芒统一 0.86×。
        let b1 = beam_plan(s, e, 0.5, 0, Some(3), fwd, 1);
        let b1_body = &b1[FX_BEAM_TRAIL_COUNT + 2..];
        let thick1 = (b1_body[0].world.rows[1][0].powi(2) + b1_body[0].world.rows[1][1].powi(2) + b1_body[0].world.rows[1][2].powi(2)).sqrt() * 24.0;
        assert!((thick1 - FX_BEAM_BODY_THICKNESS_SCALE * 24.0 * 0.86).abs() < 1e-2, "槽 1 束身 0.86×：{thick1}");
        // progress=0（长度 0）或光束正对相机（屏幕投影退化）→ 只有 12+2 个星芒，不画退化束身。
        let launch_body = beam_plan(s, e, 0.0, 0, Some(3), fwd, 0);
        assert_eq!(launch_body.len(), FX_BEAM_TRAIL_COUNT + 2, "progress=0：束身长度为 0 不画");
        let along_camera = [s[0] + fwd[0] * 1000.0, s[1] + fwd[1] * 1000.0, s[2] + fwd[2] * 1000.0];
        let degenerate = beam_plan(s, along_camera, 1.0, 0, Some(3), fwd, 0);
        assert_eq!(degenerate.len(), FX_BEAM_TRAIL_COUNT + 2, "正对相机：屏幕投影退化不画束身");
    }

    /// 纯函数用合成命中表：3 段（不同起始/淡入/保持/淡出/模型/基线缩放）。
    fn synthetic_hit_slots() -> Vec<FxHitSlot> {
        vec![
            FxHitSlot {
                stage: FxHitStage { mox: "a.mox".into(), start: 0.0, fade_in: 0.1, hold: 0.1, fade_out: 0.4 },
                model: Some(1),
                base_scale: 0.5,
                motion: false,
            },
            FxHitSlot {
                stage: FxHitStage { mox: "b.mox".into(), start: 0.15, fade_in: 0.05, hold: 0.05, fade_out: 0.25 },
                model: Some(2),
                base_scale: 0.25,
                motion: false,
            },
            FxHitSlot {
                stage: FxHitStage { mox: "c.mox".into(), start: 0.2, fade_in: 0.05, hold: 0.05, fade_out: 0.3 },
                model: Some(1),
                base_scale: 0.5,
                motion: false,
            },
        ]
    }

    #[test]
    fn hit_stage_alpha_matches_ceffect_update_fade_in_hold_fade_out() {
        let st = FxHitStage { mox: "x.mox".into(), start: 0.2, fade_in: 0.1, hold: 0.05, fade_out: 0.4 };
        assert!((st.total() - 0.75).abs() < 1e-6);
        assert_eq!(st.alpha_at(0.199), 0.0, "起始偏移前不画");
        assert_eq!(st.alpha_at(0.2), 0.0, "起始瞬间 t/fade_in = 0");
        assert!((st.alpha_at(0.25) - 0.5).abs() < 1e-5, "淡入中点 0.5");
        assert!((st.alpha_at(0.299) - 0.99).abs() < 1e-4);
        assert_eq!(st.alpha_at(0.31), 1.0, "淡入结束→保持期满亮");
        assert_eq!(st.alpha_at(0.35), 1.0, "保持期末尾仍满亮");
        assert!((st.alpha_at(0.35 + 0.2) - 0.5).abs() < 1e-5, "淡出中点 0.5");
        assert!((st.alpha_at(0.35 + 0.4 - 0.001) - 0.0025).abs() < 1e-4, "淡出末尾→0");
        assert_eq!(st.alpha_at(0.75), 0.0, "total 到点结束");
        assert_eq!(st.alpha_at(1.0), 0.0);
        assert_eq!(st.alpha_at(-0.1), 0.0);
        assert_eq!(st.alpha_at(f32::NAN), 0.0);
        assert_eq!(st.alpha_at(f32::INFINITY), 0.0);
        // fade_in=0 / fade_out=0 的边界（defensive）：不除零。
        let zero = FxHitStage { mox: "z.mox".into(), start: 0.0, fade_in: 0.0, hold: 0.01, fade_out: 0.0 };
        assert_eq!(zero.alpha_at(0.0), 1.0);
        assert_eq!(zero.alpha_at(0.009), 1.0);
        assert_eq!(zero.alpha_at(0.011), 0.0, "无淡出时段也在 total 到期");
    }

    #[test]
    fn hit_plan_sequences_multiple_real_mesh_stages_and_expires_at_total_life() {
        let at = [-11300.0, 600.0, 6000.0];
        let slots = synthetic_hit_slots();
        assert!((hit_sequence_lifetime(&slots) - 0.6).abs() < 1e-6, "合成表总寿命 = max(0.6, 0.5, 0.6)");
        // age=0.02：只有第 1 段（a）在淡入（alpha=0.2）→ 1 段 + 白热核心（model 0）。
        let a0 = hit_plan(at, 0.02, 0, &slots);
        assert_eq!(a0.len(), 2, "淡入首段 + oe130A01 核心");
        assert_eq!(a0[0].model, 1, "第 1 段 = slots[0].model");
        assert_eq!(a0[1].model, 0, "辅助核心 = oe130A01");
        assert!((a0[0].tint - 0.95 * 0.2).abs() < 1e-5, "tint = 0.95×alpha(0.02)=0.19：{}", a0[0].tint);
        assert_eq!(a0[0].world.transform_point([0.0, 0.0, 0.0]), at, "命中点 = 目标 3D 位置");
        // age=0.12：a 满亮；b/c 未开始 → 1 段 + 核心。
        let a12 = hit_plan(at, 0.12, 0, &slots);
        assert_eq!(a12.len(), 2);
        assert!((a12[0].tint - 0.95).abs() < 1e-5, "a 仍在淡入结束/保持段：{}", a12[0].tint);
        // age=0.2：a 满亮、b 刚满、c 刚开始淡入(alpha≈0)；可见 a + b + 核心 = 3。
        let mid = hit_plan(at, 0.2, 0, &slots);
        assert_eq!(mid.len(), 3, "多段连播：a + b + 核心（c 起始瞬间 alpha=0 跳过）");
        assert_eq!(mid[0].model, 1);
        assert_eq!(mid[1].model, 2);
        assert_eq!(mid[2].model, 0, "核心最后");
        // 放大：同一段在 age=0.02（k=.0333）→ age=0.2（k=.3333）scale 变大。
        assert!(mid[0].world.rows[0][0] > a0[0].world.rows[0][0], "命中段随 age 放大");
        assert!((mid[0].world.rows[0][0] - 0.5 * (0.75 + 0.65 / 3.0)).abs() < 1e-5);
        assert!((mid[1].world.rows[0][0] - 0.25 * (0.75 + 0.65 / 3.0)).abs() < 1e-5);
        // age=0.32：三段同时可见（a 淡出中 alpha=.70、b .72、c 刚进淡出 .9333）→ 3 段 + 核心 = 4。
        let all = hit_plan(at, 0.32, 0, &slots);
        assert_eq!(all.len(), 4, "三段连播 + 核心");
        let models: Vec<usize> = all.iter().map(|d| d.model).collect();
        assert_eq!(models, vec![1, 2, 1, 0], "顺序 = 表顺序 a,b,c → 核心");
        assert!(all[0].tint < mid[0].tint && all[0].tint > 0.0, "a 进入淡出：tint 下降");
        assert!(all[1].world.rows[0][0] > mid[1].world.rows[0][0], "b 继续放大");
        assert!(all[2].tint > 0.0 && all[2].tint < 0.95, "c 淡出中");
        // age=0.5：b（total .5）已结束；a、c 仍在淡出 → 2 段 + 核心 = 3。
        let late = hit_plan(at, 0.5, 0, &slots);
        assert_eq!(late.len(), 3, "b 先结束 → a + c + 核心");
        let models: Vec<usize> = late.iter().map(|d| d.model).collect();
        assert_eq!(models, vec![1, 1, 0]);
        // 总寿命边界：0.6s 到点过期；负数/NaN/∞ 不画；空槽位不画。
        assert!(hit_plan(at, 0.6, 0, &slots).is_empty(), "总寿命 0.6s 到点过期");
        assert!(hit_plan(at, 0.6001, 0, &slots).is_empty());
        assert!(hit_plan(at, -0.01, 0, &slots).is_empty());
        assert!(hit_plan(at, f32::NAN, 0, &slots).is_empty());
        assert!(hit_plan(at, f32::INFINITY, 0, &slots).is_empty());
        assert!(hit_plan(at, 0.1, 0, &[]).is_empty(), "空槽位不画");
        // 某段加载失败（model=None）→ 跳过该段并 warning 口径由加载层负责；其余段照播、总寿命不变。
        let mut partial = synthetic_hit_slots();
        partial[1].model = None;
        assert!((hit_sequence_lifetime(&partial) - 0.6).abs() < 1e-6, "失败段仍占真实表寿命");
        let p2 = hit_plan(at, 0.26, 0, &partial);
        assert_eq!(p2.len(), 3, "失败段 b 跳过：a + c + 核心");
        assert!(p2.iter().all(|d| d.model != 2), "失败模型不提交 draw");
        // 全部加载失败 → 空（不会只画核心）。
        let mut none = synthetic_hit_slots();
        for s in &mut none {
            s.model = None;
        }
        assert!(hit_plan(at, 0.26, 0, &none).is_empty());
        // 起始偏移前（age < 最小 start）全部段 alpha=0 → 空（真实 CEffect::Create 后首批子效果未开始）。
        let mut delayed = synthetic_hit_slots();
        for s in &mut delayed {
            s.stage.start += 0.1;
        }
        assert!(hit_plan(at, 0.05, 0, &delayed).is_empty());
        assert!(!hit_plan(at, 0.15, 0, &delayed).is_empty());
    }

    #[test]
    fn real_hit_table_parses_six_stages_with_real_timings_and_all_meshes_load() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        // 既有单位/小行星计数不变（effects 不进 `models`）。
        assert_eq!(r.models.len(), 10);
        assert_eq!(r.draws, 23);
        // fx_models 加载顺序：0=oe130A01（星芒）、1=oe130A02（束身）、2..7=oe521A01..06（命中连播）、
        // 8=oe050A01、9=oe050A02（击毁网格+motion）、10..25=oe050A03 粒子图集 16 帧单 quad。
        // docs/233：26（0x1002 既有层）+ 4（WE200：oe150A01、oe080A01、oe080A02、oe080A03 单 quad 近似） = 30。
        // docs/245：+10 = WE670 枪口 oe101A01..06（6）+ 命中 oe070A01/02（2 网格）+ A03 粒子 quad（1）
        // + MU101 击毁 oe338A01（纯粒子 mox，真实 [Anim_0] 16 帧 quad 序列）。旧 0..30 下标不变。
        let destroy_frames = r.fx_mu101_destroy_atlas.as_ref().map_or(0, |a| a.frame_models.len());
        assert_eq!(destroy_frames, 16, "oe338A01 应严格解析出 16 帧序列（回退单帧=资产布局与实测不符，需查）");
        assert_eq!(r.fx_models.len(), 40 + destroy_frames, "oe130A01 + oe130A02 + oe521A01..06 + oe050A01/02 + 16 帧 A03 图集 + WE200 4 + docs/237 WE202 枪口 oe103A01 + docs/245 WE670 10（oe101A01..06 + oe070A01/02 + oe070A03 粒子 quad + oe338A01 粒子 quad）（命中复用 fx_kills 的 oe050A01/02，不另加模型）；warnings={:?}", r.warnings);
        assert_eq!(r.fx_beam, Some(0), "oe130A01 星芒下标");
        assert_eq!(r.fx_beam_body, Some(1), "oe130A02 束身下标");
        // docs/245：`oe338A01.mox` 是**真实**纯粒子 mox（`[Mesh]` 无顶点/索引），静态网格加载必然失败；
        // 这不是资产缺失，而是真实形态 → 唯一允许的 M2 特效 warning 就是它（且已改走真实粒子图集近似）。
        assert!(
            r.warnings
                .iter()
                .all(|w| !w.contains("M2 特效") || w.contains("oe338A01")),
            "除 oe338A01（真实纯粒子 mox）外不应有 M2 特效 warning：{:?}",
            r.warnings
        );
        // 束身真实网格：oe130A02.mox → oe130A02_0.x（2 张 ±12 交叉 quad = 4 三角 / 12 角顶点 / 贴图 oe131U00 64×64）。
        let body = &r.fx_models[1];
        assert_eq!(body.parts.len(), 1);
        assert_eq!(body.parts[0].texture_key.as_deref(), Some("oe131u00.bmp"));
        assert_eq!(body.parts[0].indices.len() / 3, 4, "oe130A02_0.x = 2 quad = 4 三角");
        assert_eq!(body.parts[0].vertices.len(), 12);
        let mut bmax = 0.0f32;
        for v in &body.parts[0].vertices {
            for x in v.position {
                bmax = bmax.max(x.abs());
            }
        }
        assert!((bmax - 12.0).abs() < 1e-3, "oe130A02 网格 ±12 世界单位（占位帧矩阵被忽略）：{bmax}");
        assert!(body.parts[0].material.additive && !body.parts[0].material.lighting);
        let surf = r.textures.get("oe131u00.bmp").expect("真实 oe131U00.bmp 已解码");
        assert_eq!((surf.width, surf.height), (64, 64));
        // 星芒真实网格：oe130A01_0.x（3 张交叉 quad，±10.5，128×128 oe130U00）。
        let beam = &r.fx_models[0];
        assert_eq!(beam.parts.len(), 1);
        assert_eq!(beam.parts[0].texture_key.as_deref(), Some("oe130u00.bmp"));
        assert_eq!(beam.parts[0].indices.len() / 3, 6, "3 张交叉 quad = 6 三角");
        assert_eq!(beam.parts[0].vertices.len(), 18);
        let mut max_abs = 0.0f32;
        for v in &beam.parts[0].vertices {
            for x in v.position {
                max_abs = max_abs.max(x.abs());
            }
        }
        assert!((max_abs - 10.5).abs() < 1e-3, "网格应是真实 ±10.5 世界单位（占位帧矩阵被忽略），max={max_abs}");
        let surf = r.textures.get("oe130u00.bmp").expect("真实 oe130U00.bmp 已解码");
        assert_eq!((surf.width, surf.height), (128, 128));
        // 命中真实表：oe521A.tbl Effect0..5 → 顺序/时序/模型（与 Iks3DGrp CEffect::AddSfx/Update 一致）。
        assert_eq!(r.fx_hits.len(), 6, "oe521A.tbl Effect0..Effect5 → 6 段");
        let expected: [(&str, f32, f32, f32, f32, usize, usize, &str); 6] = [
            ("oe521A01.mox", 0.067, 0.033, 0.001, 0.233, 2, 6, "oe521u00.bmp"),
            ("oe521A02.mox", 0.2, 0.033, 0.001, 0.233, 3, 6, "oe521u00.bmp"),
            ("oe521A03.mox", 0.333, 0.033, 0.001, 0.233, 4, 6, "oe521u00.bmp"),
            ("oe521A04.mox", 0.133, 0.1, 0.001, 0.499, 5, 2, "oe521u21.bmp"),
            ("oe521A05.mox", 0.267, 0.1, 0.001, 0.499, 6, 2, "oe521u21.bmp"),
            ("oe521A06.mox", 0.4, 0.1, 0.001, 0.499, 7, 2, "oe521u21.bmp"),
        ];
        for (i, (mox, start, fin, hold, fout, model_idx, tris, tex)) in expected.iter().enumerate() {
            let slot = &r.fx_hits[i];
            assert_eq!(slot.stage.mox, *mox, "第 {i} 段 mox 名");
            assert!((slot.stage.start - start).abs() < 1e-6, "{mox} #1 start");
            assert!((slot.stage.fade_in - fin).abs() < 1e-6, "{mox} #2 fade_in");
            assert!((slot.stage.hold - hold).abs() < 1e-6, "{mox} #3 hold");
            assert!((slot.stage.fade_out - fout).abs() < 1e-6, "{mox} #4 fade_out");
            assert_eq!(slot.model, Some(*model_idx), "{mox} 加载到 fx_models[{model_idx}]");
            let model = &r.fx_models[*model_idx];
            let got_tris: usize = model.parts.iter().map(|p| p.indices.len() / 3).sum();
            assert_eq!(got_tris, *tris, "{mox} 三角数");
            assert!(model.parts.iter().all(|p| p.material.additive && !p.material.lighting), "{mox} 加法、无 D3D 光照");
            assert!(model.parts.iter().all(|p| p.texture_key.as_deref() == Some(*tex)), "{mox} 贴图 {tex}");
            // docs/223：真实 motion 已绑定 → parts 是 Frame 局部几何（±160 quad），
            // 展示峰值归一化：base_scale × ext × motion scale 峰值 = 110 × 1.4 = 154 世界单位。
            assert!(slot.motion, "{mox} 应绑定真实 motion（非静态回退）");
            let mo = model.motion.as_ref().unwrap_or_else(|| panic!("{mox} motion 数据缺失"));
            let ext = model_max_extent(model).expect("网格非零");
            assert!((ext - 160.0).abs() < 1e-3, "{mox} 局部 quad ±160：{ext}");
            let peak = mo.peak_scalar();
            assert!(
                (slot.base_scale * ext * peak - FX_HIT_TARGET_HALF_EXTENT * FX_HIT_PEAK_GROWTH).abs() < 1e-2,
                "{mox} 峰值视觉归一化：{}×{}×{} = {} ≠ 154",
                slot.base_scale, ext, peak, slot.base_scale * ext * peak
            );
        }
        // docs/223：8 个真实 motion 全部绑定；每个 AnimSet 的 Animation 数与真实 duration。
        for (idx, n_anim, dur, peak) in [
            (0usize, 1usize, 0.5f32, 1.8f32),   // oe130A01 星芒
            (1, 1, 0.5, 3.0),                   // oe130A02 束身（x 轴峰值 3.0）
            (2, 3, 0.266, 2.0),                 // oe521A01（1 AnimSet / 3 Animation）
            (3, 3, 0.266, 2.0),                 // oe521A02
            (4, 3, 0.266, 2.0),                 // oe521A03
            (5, 1, 0.6, 8.0377),                // oe521A04
            (6, 1, 0.6, 8.0377),                // oe521A05
            (7, 1, 0.6, 8.0377),                // oe521A06
        ] {
            let mo = r.fx_models[idx].motion.as_ref().unwrap_or_else(|| panic!("fx_models[{idx}] 缺 motion"));
            assert_eq!(mo.animations.len(), n_anim, "fx_models[{idx}] Animation 数");
            assert_eq!(mo.animations.len(), r.fx_models[idx].parts.len(), "每 part 绑定一个 Animation");
            assert!((mo.duration() - dur).abs() < 1e-3, "fx_models[{idx}] duration {}", mo.duration());
            assert!((mo.peak_scalar() - peak).abs() < 1e-2, "fx_models[{idx}] 峰值 scale {}", mo.peak_scalar());
            assert_eq!(mo.peak_scale.len(), 3);
        }
        assert_eq!(r.fx_hits[0].model, Some(2));
        assert!(r.textures.contains_key("oe521u00.bmp") && r.textures.contains_key("oe521u21.bmp"), "两张命中贴图均解码");
        assert_eq!(r.textures["oe521u00.bmp"].width, 128);
        assert_eq!(r.textures["oe521u21.bmp"].width, 64);
        // 真实表总寿命 1.0s（A06：0.4+0.1+0.001+0.499）。
        assert!((hit_sequence_lifetime(&r.fx_hits) - 1.0).abs() < 1e-5);
        assert!((hit_sequence_lifetime(&r.fx_hits) - FX_HIT_LIFETIME).abs() < 1e-6);
        // 真实表 alpha 曲线（CEffect::Update）：A01 起 .067 / 淡入 .033 / 保持 .001 / 淡出 .233。
        let a1 = &r.fx_hits[0].stage;
        assert_eq!(a1.alpha_at(0.066), 0.0, "A01 起始偏移前不画");
        assert!((a1.alpha_at(0.067 + 0.0165) - 0.5).abs() < 1e-4, "A01 淡入中点≈0.5");
        assert!((a1.alpha_at(0.067 + 0.0335) - 1.0).abs() < 1e-5, "A01 保持期=1");
        assert!((a1.alpha_at(0.067 + 0.034 + 0.233 * 0.5) - 0.5).abs() < 1e-4, "A01 淡出中点≈0.5");
        assert_eq!(a1.alpha_at(0.067 + 0.033 + 0.001 + 0.233), 0.0, "A01 在 0.334s 结束");
        assert_eq!(r.fx_hits[3].stage.alpha_at(0.13), 0.0, "A04（ring）0.133s 才起");
        assert!((r.fx_hits[3].stage.alpha_at(0.183) - 0.5).abs() < 1e-4, "A04 淡入中点≈0.5");
        assert!((r.fx_hits[5].stage.alpha_at(0.45) - 0.5).abs() < 1e-4, "A06 淡入中点≈0.5");
        // 连播：age=0.2 → A01 淡出中 + A04 淡入中 + 核心 = 3；age=0.25 → A01+A02+A04+核心=4；
        //       age=0.35 → A01 已结束(.334)，A02+A03+A04+A05+核心=5；age=0.42 → A02..A06 五段 + 核心=6。
        let at = [0.0, 0.0, 0.0];
        let p02 = hit_plan(at, 0.2, 0, &r.fx_hits);
        assert_eq!(p02.len(), 3, "age=0.2：A01 淡出中 + A04 淡入中 + 白热核心");
        assert_eq!(p02.iter().map(|d| d.model).collect::<Vec<_>>(), vec![2, 5, 0]);
        let p025 = hit_plan(at, 0.25, 0, &r.fx_hits);
        assert_eq!(p025.len(), 4, "age=0.25：A01 淡出 + A02 满亮 + A04 满亮 + 核心");
        assert_eq!(p025.iter().map(|d| d.model).collect::<Vec<_>>(), vec![2, 3, 5, 0]);
        let p035 = hit_plan(at, 0.35, 0, &r.fx_hits);
        assert_eq!(p035.len(), 5, "age=0.35：A02/A03/A04/A05 + 核心（A01 在 .334 已结束）");
        assert_eq!(p035.iter().map(|d| d.model).collect::<Vec<_>>(), vec![3, 4, 5, 6, 0]);
        let p042 = hit_plan(at, 0.42, 0, &r.fx_hits);
        assert_eq!(p042.len(), 6, "age=0.42：A02..A06 五段 + 核心");
        assert_eq!(p042.iter().map(|d| d.model).collect::<Vec<_>>(), vec![3, 4, 5, 6, 7, 0]);
        assert_eq!(p042[0].model, r.fx_hits[1].model.unwrap());
        assert!(p042[0].tint < 0.95 && p042[0].tint > 0.0);
        assert!(hit_plan(at, 0.0, 0, &r.fx_hits).is_empty(), "age=0：A01 尚未到 .067 起始偏移 → 不画");
        assert!(hit_plan(at, 0.066, 0, &r.fx_hits).is_empty());
        assert!(!hit_plan(at, 0.068, 0, &r.fx_hits).is_empty(), "A01 起始后即画");
        assert!(hit_plan(at, 1.0, 0, &r.fx_hits).is_empty(), "1.0s 表总寿命到点过期");
        assert!(hit_plan(at, 1.0001, 0, &r.fx_hits).is_empty());
        // info 明示真实资源 + 8 个 motion 文件 + 采样方式 + 近似边界。
        for needle in [
            "oe130A01.mox",
            "oe130A02.mox",
            "oe521A01.mox",
            "oe521A06.mox",
            "oe521A.tbl",
            "oe130A01_motion_0.x",
            "oe130A02_motion_0.x",
            "oe521A01_motion_0.x",
            "oe521A06_motion_0.x",
            "其中 10 个绑定真实 *_motion_0.x",
            "nlerp",
            "t_local=age−start",
            "末帧后夹末帧不循环",
            "0.266s",
            "0.600s",
            "非 1:1",
        ] {
            assert!(r.info.contains(needle), "info 应含 {needle}：{}", r.info);
        }
        eprintln!("[fx] info: {}", r.info);
    }

    /// docs/224：真实 `oe050A.tbl` 三段的网格/motion/粒子图集元数据 + 纯函数击毁爆炸时序、
    /// 锚定/尺寸/宽景倍率/过期边界。真实数据只读：
    /// * A01 `oe050A01.mox` → `oe050A01_0.x`（±35 三交叉 quad，贴图 `oe051U00.bmp` 128²）
    ///   + `oe050A01_motion_0.x`（4 keys，scale 0→2@32ms→4@65ms→4@100ms，峰值 4）；
    /// * A02 `oe050A02.mox` → `oe050A02_0.x`（±70 三交叉 quad，`oe052U00.bmp` 128²）
    ///   + `oe050A02_motion_0.x`（13 keys，scale 0→2 线性@400ms，峰值 2）；
    /// * A03 `oe050A03.mox` → 粒子图集（16 帧 4×4、150×150、0.064s/帧、`oe050U00.bmp` 256²，无 motion）。
    #[test]
    fn real_oe050_kill_table_meshes_motion_atlas_and_plan() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        eprintln!("[fx-kill] info: {}", r.info);
        // docs/245：`oe338A01.mox` 是真实纯粒子 mox（无网格），静态网格加载必然失败 → 该 warning 属实。
        assert!(
            r.warnings.iter().all(|w| w.contains("oe338A01")),
            "真实 oe050A 资产除 oe338A01（真实纯粒子 mox）外应零 warning：{:?}",
            r.warnings
        );
        assert_eq!(r.fx_models.len(), 40 + r.fx_mu101_destroy_atlas.as_ref().map_or(0, |a| a.frame_models.len()), "docs/233：既有 26 + WE200 4 个（oe150A01/oe080A01/oe080A02/oe080A03 单 quad）+ docs/237 WE202 1 个（oe103A01；命中复用 fx_kills）+ docs/245 WE670 10 个（oe101A01..06 + oe070A01/02 + oe070A03 粒子 quad + oe338A01 粒子 quad）");
        assert_eq!(r.fx_kills.len(), 3, "oe050A.tbl → Effect0..2 三段");
        let expected = [
            ("oe050A01.mox", 0.033f32, 0.034f32, 0.033f32, 0.033f32, Some(8usize), "oe051u00.bmp", true),
            ("oe050A02.mox", 0.0, 0.0, 0.167, 0.233, Some(9), "oe052u00.bmp", true),
            ("oe050A03.mox", 0.0, 0.01, 1.4, 1.0, None, "oe050u00.bmp", false),
        ];
        for (i, (mox, start, fin, hold, fout, model, _tex, motion)) in expected.iter().enumerate() {
            let s = &r.fx_kills[i];
            assert_eq!(s.stage.mox, *mox, "Effect{i} mox");
            assert!((s.stage.start - start).abs() < 1e-6);
            assert!((s.stage.fade_in - fin).abs() < 1e-6);
            assert!((s.stage.hold - hold).abs() < 1e-6);
            assert!((s.stage.fade_out - fout).abs() < 1e-6);
            assert_eq!(s.model, *model, "{mox} 模型下标（A03 无静态网格 → None，由粒子图集层承担）");
            assert_eq!(s.motion, *motion, "{mox} motion 标记");
        }
        assert!((r.fx_kills[0].stage.total() - 0.133).abs() < 1e-6);
        assert!((r.fx_kills[1].stage.total() - 0.400).abs() < 1e-6);
        assert!((r.fx_kills[2].stage.total() - 2.410).abs() < 1e-6);
        assert!((hit_sequence_lifetime(&r.fx_kills) - 2.41).abs() < 1e-5, "真实表总寿命 2.41s（含 A03 粒子段）");
        // A01/A02 真实网格+真实 motion：局部几何（占位帧矩阵被忽略）、贴图、归一化基线。
        for (idx, tex, ext, peak, half) in [
            (8usize, "oe051u00.bmp", 35.0f32, 4.0f32, FX_KILL_FLASH_HALF_EXTENT),
            (9, "oe052u00.bmp", 70.0, 2.0, FX_KILL_FIRE_HALF_EXTENT),
        ] {
            let m = &r.fx_models[idx];
            assert_eq!(m.parts.len(), 1);
            assert_eq!(m.parts[0].texture_key.as_deref(), Some(tex));
            assert_eq!(m.parts[0].indices.len() / 3, 6, "3 张交叉 quad = 6 三角");
            assert!(m.parts[0].material.additive && !m.parts[0].material.lighting);
            let ext_got = model_max_extent(m).expect("extent");
            assert!((ext_got - ext).abs() < 1e-3, "fx_models[{idx}] ext {ext_got}");
            let mo = m.motion.as_ref().expect("真实 motion 绑定");
            assert_eq!(mo.animations.len(), 1);
            assert!((mo.peak_scalar() - peak).abs() < 1e-6);
            let slot = r.fx_kills.iter().find(|s| s.model == Some(idx)).unwrap();
            let peak_footprint = slot.base_scale * ext_got * mo.peak_scalar();
            assert!((peak_footprint - half).abs() < 1e-2, "峰值展示半尺寸 {peak_footprint} ≈ {half}");
        }
        assert!((r.fx_models[8].motion.as_ref().unwrap().duration() - 0.100).abs() < 1e-6, "A01 motion 0.100s");
        assert!((r.fx_models[9].motion.as_ref().unwrap().duration() - 0.400).abs() < 1e-6, "A02 motion 0.400s");
        // 贴图尺寸（真实 BMP 24bpp）。
        assert_eq!((r.textures["oe051u00.bmp"].width, r.textures["oe051u00.bmp"].height), (128, 128));
        assert_eq!((r.textures["oe052u00.bmp"].width, r.textures["oe052u00.bmp"].height), (128, 128));
        assert_eq!((r.textures["oe050u00.bmp"].width, r.textures["oe050u00.bmp"].height), (256, 256));
        // A03 真实粒子发射器：16 帧图集（单 quad 模型 10..25）+ 真实 [Emitter]/[Particle] type0 字段。
        let fb = r.fx_kill_fireball.as_ref().expect("A03 粒子发射器近似层");
        assert_eq!(fb.frame_models, (10..26).collect::<Vec<usize>>());
        assert_eq!(fb.frame_durations.len(), 16);
        assert!(fb.frame_durations.iter().all(|d| (*d - 0.064).abs() < 1e-6));
        assert!(!fb.looped);
        assert!((fb.atlas_duration() - 1.024).abs() < 1e-5, "16×0.064=1.024s");
        assert_eq!(fb.stage.mox, "oe050A03.mox");
        // [Emitter] type0 真实字段：0.125s / 75 / 360°/360° / 全 0 第二向量与局部空间标志 0。
        let em = &fb.emitter;
        assert_eq!(em.kind, 0);
        assert_eq!(em.particle_template, 0);
        assert!((em.interval - 0.125).abs() < 1e-7, "Emitter #2 发射间隔 0.125s");
        assert_eq!(em.frame, "", "Emitter #3 Frame 名真实为空串（键存在）");
        assert!((em.radius_random - 75.0).abs() < 1e-6, "Emitter #4 半径随机幅度 75");
        assert_eq!(em.radius_base, 0.0, "Emitter #5 半径基准 0");
        assert_eq!(em.euler_random_deg, [360.0, 360.0], "Emitter #6/#7 随机欧拉角 360°/360°");
        assert_eq!(em.translation_jitter, [0.0, 0.0, 0.0], "Emitter #8");
        assert_eq!(em.secondary_length_random, 0.0, "Emitter #9");
        assert_eq!(em.secondary_length_base, 0.0, "Emitter #10");
        assert_eq!(em.secondary_random_deg, [360.0, 360.0], "Emitter #11/#12");
        assert!(!em.local_space, "Emitter #13 = 0 世界空间");
        // [Particle] type0 真实字段：fade_in 0.0 / hold 0.45 / fade_out 0.55，其余动力学全 0 → 静止。
        let ps = &fb.particle;
        assert_eq!((ps.kind, ps.animation), (0, 0), "Particle #0 type0 / #1 Anim_0");
        assert_eq!(ps.fade_in, 0.0, "Particle #2 淡入 0");
        assert!((ps.hold - 0.45).abs() < 1e-7, "Particle #3 满亮保持 0.45s");
        assert_eq!(ps.hold_jitter, 0.0, "Particle #4");
        assert!((ps.fade_out - 0.55).abs() < 1e-7, "Particle #5 淡出 0.55s");
        assert_eq!(ps.fade_out_jitter, 0.0, "Particle #6");
        assert_eq!(ps.scale_jitter, [0.0, 0.0, 0.0], "Particle #7 初缩放抖动全 0");
        assert_eq!(ps.scale_speed, [0.0, 0.0, 0.0], "Particle #8 缩放速度全 0");
        assert_eq!((ps.speed_base, ps.speed_random), (0.0, 0.0), "Particle #9/#10 速度全 0");
        assert_eq!((ps.spin_base, ps.spin_random), (0.0, 0.0), "Particle #11/#12 全 0");
        assert_eq!(ps.angle_base_deg, [0.0, 0.0, 0.0], "Particle #13 基础角全 0");
        assert_eq!(ps.angle_random_deg, [0.0, 0.0, 0.0], "Particle #14 角随机全 0");
        assert!((fb.particle_lifetime() - 1.0).abs() < 1e-6, "粒子寿命 0+0.45+0.55 = 1.0s");
        assert_eq!(fb.display_scale, FX_KILL_PARTICLE_DISPLAY_SCALE);
        assert!((fb.display_scale - 2.0).abs() < 1e-6, "展示归一 2.0：quad 300×300 / 偏移半径≤150");
        // 发射时序：birth_k=(k+1)*0.125；2.41s 表寿命内累计 19 个（birth 0.125..2.375）。
        assert_eq!(fb.emission_count(), 19, "每击毁累计 ≈19 粒子（k=0..18）");
        for k in 0..19 {
            assert!((fb.particle_birth(k) - (k as f32 + 1.0) * 0.125).abs() < 1e-6, "birth[{k}]");
        }
        assert!((fb.particle_birth(0) - 0.125).abs() < 1e-6);
        assert!((fb.particle_birth(18) - 2.375).abs() < 1e-6);
        assert!(fb.particle_birth(19) >= 2.41, "第 20 个 birth 2.5s 超出表寿命 2.41s，不发射");
        // 逐粒子图集：0.064s/帧、非循环；帧 15（0.96..1.024s）整格纯黑 → 跳过不画。
        assert_eq!(fb.frame_at_age(0.0), Some(0));
        assert_eq!(fb.frame_at_age(0.063), Some(0));
        assert_eq!(fb.frame_at_age(0.064), Some(1));
        assert_eq!(fb.frame_at_age(0.959), Some(14), "age 0.959 → floor(14.98)=14");
        // 注：0.96f32 略小于 15×0.064f32（0.9600001），恰在边界时按累计时长仍落帧 14；0.961 起严格帧 15。
        assert_eq!(fb.frame_at_age(0.961), Some(15), "age≥~0.96 → 帧15（纯黑）");
        assert_eq!(fb.frame_at_age(1.0), Some(15), "1.0s 内最大帧 15");
        assert_eq!(fb.frame_at_age(1.024), None, "非循环：超过图集 1.024s 无帧");
        assert_eq!(fb.frame_at_age(-0.1), None);
        assert_eq!(fb.frame_at_age(f32::NAN), None);
        // 帧 15 整格纯黑（由真实贴图 RGB 逐像素判定），其它 15 帧有亮像素。
        assert!(fb.frame_is_black(15), "真实图集帧 15（cell 3,3）整格纯黑");
        for f in 0..15 {
            assert!(!fb.frame_is_black(f), "帧 {f} 不是纯黑，应正常画");
        }
        assert_eq!(fb.frame_black.iter().filter(|b| **b).count(), 1);
        for (idx, uv, uv_expect) in [
            (10usize, r.fx_models[10].parts[0].vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
             [[0.0, 0.0], [0.25, 0.0], [0.25, 0.25], [0.0, 0.25]]),
            (25, r.fx_models[25].parts[0].vertices.iter().map(|v| v.uv).collect::<Vec<_>>(),
             [[0.75, 0.75], [1.0, 0.75], [1.0, 1.0], [0.75, 1.0]]),
        ] {
            for k in 0..4 {
                for c in 0..2 {
                    assert!((uv[k][c] - uv_expect[k][c]).abs() < 1e-6, "fx_models[{idx}] v{k}.uv[{c}]={} ≠ {}", uv[k][c], uv_expect[k][c]);
                }
            }
            let m = &r.fx_models[idx];
            assert_eq!(m.parts[0].vertices.len(), 4);
            assert_eq!(m.parts[0].indices, vec![0, 1, 2, 0, 2, 3], "1 quad = 2 三角");
            assert_eq!(m.parts[0].texture_key.as_deref(), Some("oe050u00.bmp"));
            assert!(m.parts[0].material.additive && !m.parts[0].material.lighting);
            assert!(model_max_extent(m).is_some_and(|e| (e - 75.0).abs() < 1e-3), "真实图集帧半边 150/2=75");
            assert!(m.motion.is_none(), "A03 无 motion，不伪造");
        }
        // info 明示真实表/资产/微动/图集近似/非 1:1。
        for needle in [
            "oe050A.tbl",
            "oe050A01.mox",
            "oe050A01_motion_0.x",
            "oe050A02.mox",
            "oe050A02_motion_0.x",
            "oe050A03.mox",
            "真实粒子发射器近似",
            "oe050U00.bmp 4×4/每帧 0.064s",
            "[Emitter] type0 每 0.125s 发 1 个",
            "球半径 rand×75",
            "随机欧拉角 360°/360°",
            "[Particle] type0 fade_in 0.00/hold 0.45/fade_out 0.55s",
            "初缩放抖动/缩放速度/速度/角度全 0 → 出生后静止",
            "固定种子 SplitMix64 随机点每击毁 19 粒子、稳态最多 8 并发",
            "帧15 整格纯黑跳过",
            "quad×2.0=300 全宽:偏移半径≤150=2:1",
            "其中 10 个绑定真实 *_motion_0.x",
            "击毁二次爆炸 oe050A.tbl 3 段中 2 段网格加载",
            "表总寿命 2.410s",
            "仅真实 0x1002 命中击毁触发一次",
            "非 1:1",
        ] {
            assert!(r.info.contains(needle), "info 应含 {needle}：{}", r.info);
        }
        // ---- 纯函数 kill_plan：表 alpha + 真实 motion_t + 多粒子发射器时序/位置/alpha ----
        let at = [-11300.0, 600.0, 6000.0];
        let fwd = forward_from_ypr(125f32.to_radians(), (-16f32).to_radians());
        let seed = kill_fx_seed("MU201", 0, 4.025);
        let planf = |age: f32, seed: u64| {
            kill_plan_with_fireball(at, age, &r.fx_kills, r.fx_kill_fireball.as_ref(), fwd, 1.0, seed)
        };
        let plan = |age: f32| planf(age, seed);
        let models = |p: &[FxDrawCpu]| p.iter().map(|d| d.model).collect::<Vec<_>>();
        // 固定种子哈希：同输入恒定；目标/序号/击杀时刻任一不同 → 种子不同。
        assert_eq!(seed, kill_fx_seed("MU201", 0, 4.025));
        assert_ne!(seed, kill_fx_seed("MU202", 0, 4.025));
        assert_ne!(seed, kill_fx_seed("MU201", 1, 4.025));
        assert_ne!(seed, kill_fx_seed("MU201", 0, 4.05));
        // 粒子偏移：半径 ≤75 raw；同 k 恒定；不同 k 不同；不同种子不同。
        let fb = r.fx_kill_fireball.as_ref().unwrap();
        let offs: Vec<[f32; 3]> = (0..19).map(|k| kill_particle_offset(seed, k, &fb.emitter)).collect();
        for (k, o) in offs.iter().enumerate() {
            let len = len3(*o);
            assert!(len.is_finite() && len <= 75.0 + 1e-3, "粒子 {k} 偏移半径 {len} 必须 ≤75 raw");
            assert_eq!(*o, kill_particle_offset(seed, k, &fb.emitter), "同 k 不逐帧重抽");
        }
        assert!(offs.iter().any(|o| len3(*o) > 5.0), "至少应有明显离开中心的粒子");
        assert_ne!(offs[0], offs[1], "不同粒子偏移不同");
        assert_ne!(offs[1], offs[2]);
        assert_ne!(
            kill_particle_offset(kill_fx_seed("MU202", 0, 4.025), 0, &fb.emitter),
            offs[0],
            "不同击毁种子 → 不同偏移"
        );
        let spread = offs.iter().map(|o| o[0].abs() + o[1].abs() + o[2].abs()).sum::<f32>();
        assert!(spread > 100.0, "19 个粒子应分散在球内：{spread}");
        // 内层 alpha：age<0 / NaN → 0；出生即满亮（fade_in=0）；0.45..1.0 线性淡出；≥1.0 死亡。
        for (age, want) in [
            (-0.01f32, 0.0f32),
            (0.0, 1.0),
            (0.2, 1.0),
            (0.45, 1.0),
            (0.725, 0.5),
            (0.999, 1.0 / 550.0),
            (1.0, 0.0),
            (1.2, 0.0),
        ] {
            let got = kill_particle_inner_alpha(&fb.particle, age);
            assert!((got - want).abs() < 1e-5, "内层 alpha({age})={got} ≠ {want}");
        }
        assert_eq!(kill_particle_inner_alpha(&fb.particle, f32::NAN), 0.0);
        // 自定义 fade_in 非 0 的通用分段：0..fade_in 线性升，hold 满亮，fade_out 线性降。
        let mut custom = fb.particle.clone();
        custom.fade_in = 0.2;
        custom.hold = 0.3;
        custom.fade_out = 0.5;
        assert!((kill_particle_inner_alpha(&custom, 0.1) - 0.5).abs() < 1e-6);
        assert!((kill_particle_inner_alpha(&custom, 0.25) - 1.0).abs() < 1e-6);
        assert!((kill_particle_inner_alpha(&custom, 0.75) - 0.5).abs() < 1e-6);
        assert_eq!(kill_particle_inner_alpha(&custom, 1.0), 0.0);
        // age=0：A02 alpha=1 但 motion scale=0（真实首帧），A01 start=.033 未起，A03 首粒 0.125s 尚未出生。
        let p0 = plan(0.0);
        assert_eq!(models(&p0), vec![9], "age=0 仅 A02 起始点（真实 motion t=0）");
        assert_eq!(p0[0].motion_t, Some(0.0));
        assert_eq!(p0[0].world.transform_point([0.0; 3]), at, "A02 锚定真实目标点");
        // t<0.125：没有任何 A03 粒子（模型 >=10 一个都没有）。
        for age in [0.0f32, 0.04, 0.07, 0.124] {
            assert!(!plan(age).iter().any(|d| d.model >= 10), "age={age} <0.125 不应有 A03 粒子");
        }
        // age=.04：A01 淡入（t=.007/.034）+ A02 满亮，无粒子。
        let p04 = plan(0.04);
        assert_eq!(models(&p04), vec![8, 9], "A01+A02，A03 尚未发射");
        assert!((p04[0].motion_t.unwrap() - 0.007).abs() < 1e-5, "A01 t_local=age−stage.start: {:?}", p04[0].motion_t);
        assert!((p04[0].tint - FX_KILL_MESH_TINT * (0.007 / 0.034)).abs() < 1e-5, "A01 淡入 alpha=t/fade_in");
        // age=.07：A01 满亮（保持段）、A02 满亮、仍无粒子。
        let p07 = plan(0.07);
        assert_eq!(models(&p07), vec![8, 9]);
        assert!((p07[0].tint - FX_KILL_MESH_TINT).abs() < 1e-5, "A01 保持 alpha=1");
        assert!((p07[0].motion_t.unwrap() - 0.037).abs() < 1e-5);
        // age=.125：首粒刚出生（age=0 → 帧 0=模型 10，满亮）；A01 仍余辉、A02 满亮。
        let p125 = plan(0.125);
        let tail: Vec<usize> = p125.iter().filter(|d| d.model >= 10).map(|d| d.model).collect();
        assert_eq!(tail, vec![10], "0.125s 首粒出生：帧 0");
        let pf = p125.iter().find(|d| d.model == 10).unwrap();
        assert!((pf.tint - FX_KILL_FIREBALL_TINT).abs() < 1e-5, "新生粒子：外层×内层 alpha=1");
        assert_eq!(pf.motion_t, None, "A03 粒子无 motion");
        assert_eq!(
            pf.world.transform_point([0.0; 3]),
            [
                at[0] + offs[0][0] * FX_KILL_PARTICLE_DISPLAY_SCALE,
                at[1] + offs[0][1] * FX_KILL_PARTICLE_DISPLAY_SCALE,
                at[2] + offs[0][2] * FX_KILL_PARTICLE_DISPLAY_SCALE,
            ],
            "首粒偏移=固定种子偏移×展示2.0"
        );
        // quad 行范数 = 展示倍率 2.0（真实 ±75 → 300×300 全宽）；与偏移半径 150 保持 2:1。
        for row in 0..3 {
            let rw = pf.world.rows[row];
            assert!((len3([rw[0], rw[1], rw[2]]) - 2.0).abs() < 1e-5, "billboard 行范数=展示倍率 2.0");
        }
        // age=.133：A01 过期；A02 + 粒子 0（age .008 → 帧 0）。
        assert_eq!(models(&plan(0.133)), vec![9, 10]);
        // age=.14：A02 满亮 + 粒子 0（age .015 → 帧 0）。
        assert_eq!(models(&plan(0.14)), vec![9, 10]);
        // age=.25：A02 淡出中；A03 仅 2 个粒子（k=0: age .125 → 帧 1=11；k=1: age 0 → 帧 0=10）。
        let p25 = plan(0.25);
        assert_eq!(models(&p25), vec![9, 11, 10], "0.25s 仅 2 个 A03 粒子（+A02）");
        assert!((p25[0].motion_t.unwrap() - 0.25).abs() < 1e-5);
        let a02_alpha = 1.0 - (0.25 - 0.167) / 0.233;
        assert!((p25[0].tint - FX_KILL_MESH_TINT * a02_alpha).abs() < 1e-5, "A02 淡出 alpha={}", p25[0].tint);
        let a03_outer = r.fx_kills[2].stage.alpha_at(0.25);
        assert_eq!(a03_outer, 1.0, "A03 外层 0.01s 淡入后 hold 满亮");
        assert!((p25[1].tint - FX_KILL_FIREBALL_TINT).abs() < 1e-5, "k=0 age .125 内层 alpha=1");
        assert!((p25[2].tint - FX_KILL_FIREBALL_TINT).abs() < 1e-5, "k=1 age 0 内层 alpha=1");
        // 同一次击毁：同一 age 重复调用逐位一致（位置/颜色/模型稳定）。
        assert_eq!(plan(0.25), p25, "同 age 重算逐位一致");
        assert_eq!(planf(0.25, seed), p25);
        // 跨帧：同一粒子 k 的世界位置不随年龄变化（静止，无漂移/旋转/缩放增长），只有图集帧与 alpha 变。
        let p30 = plan(0.30);
        let p35 = plan(0.35);
        let ppos = |p: &[FxDrawCpu], k: usize| {
            let d = p.iter().filter(|d| d.model >= 10).nth(k).unwrap();
            (d.world.rows[3], d.model)
        };
        let (pos30_0, mod30_0) = ppos(&p30, 0);
        let (pos35_0, mod35_0) = ppos(&p35, 0);
        let (pos30_1, mod30_1) = ppos(&p30, 1);
        let (pos35_1, mod35_1) = ppos(&p35, 1);
        assert_eq!([pos30_0[0], pos30_0[1], pos30_0[2]], [pos35_0[0], pos35_0[1], pos35_0[2]], "粒子 k=0 世界位置跨帧静止");
        assert_eq!([pos30_1[0], pos30_1[1], pos30_1[2]], [pos35_1[0], pos35_1[1], pos35_1[2]], "粒子 k=1 世界位置跨帧静止");
        assert_eq!((mod30_0, mod30_1), (12, 10), "age .30：k0 age .175→帧2(12)，k1 age .05→帧0(10)");
        assert_eq!((mod35_0, mod35_1), (13, 11), "age .35：k0 age .225→帧3(13)，k1 age .10→帧1(11)");
        let lin = |p: &[FxDrawCpu], k: usize| {
            let d = p.iter().filter(|d| d.model >= 10).nth(k).unwrap();
            (d.world.rows[0], d.world.rows[1], d.world.rows[2])
        };
        assert_eq!(lin(&p30, 0), lin(&p35, 0), "无旋转/缩放增长（线性部分恒定）");
        // age=.4：A02 total=.4 到点过期；A03 3 个粒子：k0 age .275→帧4(14)，k1 .15→帧2(12)，k2 .025→帧0(10)。
        let p4 = plan(0.4);
        assert_eq!(models(&p4), vec![14, 12, 10], "A02 过期后 3 个粒子");
        // age=.5：4 个粒子：k0 age .375→帧5(15)，k1 .25→帧3(13)，k2 .125→帧1(11)，k3 0→帧0(10)。
        assert_eq!(models(&plan(0.5)), vec![15, 13, 11, 10]);
        // age=.7：5 个粒子；k1 恰好 age=.45 → 内层 alpha=1（hold 边界）。
        let p7 = plan(0.7);
        assert_eq!(models(&p7), vec![18, 17, 15, 13, 11]);
        // age=1.0：均匀出生时钟 → k0 age .875→帧13(23)，…，k6 age .125→帧1(11)，k7 age 0→帧0(10)，共 8 个。
        let p10 = plan(1.0);
        assert_eq!(models(&p10), vec![23, 21, 19, 17, 15, 13, 11, 10], "age 1.0s：稳态 8 个粒子并发");
        assert_eq!(p10.iter().filter(|d| d.model >= 10).count(), 8);
        // age=1.1：k0 age .975 → 帧15 纯黑被跳过 → 7 个可见；k1..k7 为帧13..0。
        let p11 = plan(1.1);
        assert_eq!(models(&p11), vec![23, 21, 19, 17, 15, 13, 11], "帧15 纯黑跳过（k0 age .975）");
        assert!(p11.iter().all(|d| d.model != 25), "帧15 模型 25 永不提交 draw");
        // age=1.09：k0 age .965（帧15 纯黑）→ 仍 7 个可见。
        assert_eq!(models(&plan(1.09)), vec![23, 21, 19, 17, 15, 13, 11]);
        // age=1.25：稳态最大 8 个并发（k=2..9）：age .875,.75,.625,.5,.375,.25,.125,0 → 帧13..0。
        let p125b = plan(1.25);
        assert_eq!(models(&p125b), vec![23, 21, 19, 17, 15, 13, 11, 10], "1.25s 并发 8 个");
        // 内层淡出 × 外层淡出：age=1.5（外层 .91）：k=4 age .875 内层 = 1−(.875−.45)/.55。
        let p15 = plan(1.5);
        assert_eq!(models(&p15), vec![23, 21, 19, 17, 15, 13, 11, 10]);
        let outer15 = 1.0 - (1.5 - 1.41) / 1.0;
        let inner_k4 = kill_particle_inner_alpha(&fb.particle, 1.5 - 0.625);
        assert!((p15[0].tint - FX_KILL_FIREBALL_TINT * outer15 * inner_k4).abs() < 1e-5, "外层×内层相乘：{}", p15[0].tint);
        let inner_k5 = kill_particle_inner_alpha(&fb.particle, 1.5 - 0.75);
        assert!((p15[1].tint - FX_KILL_FIREBALL_TINT * outer15 * inner_k5).abs() < 1e-5);
        assert!((inner_k4 - (1.0 - (0.875 - 0.45) / 0.55)).abs() < 1e-6);
        // 外层 fade_out 线性到 0：age=2.409 外层 .001 仍微亮（8 粒）；2.41 到总寿命过期；2.5 空。
        let p2409 = plan(2.409);
        assert_eq!(p2409.len(), 8, "2.409s 仍有 8 个粒子微亮");
        let outer2409 = 1.0 - (2.409 - 1.41);
        assert!(
            (p2409[0].tint
                - FX_KILL_FIREBALL_TINT
                    * outer2409
                    * kill_particle_inner_alpha(&fb.particle, 2.409 - 1.5))
                .abs()
                < 1e-4
        );
        assert!(plan(2.41).is_empty(), "总寿命 2.41s 到点过期");
        assert!(plan(2.5).is_empty());
        for bad in [-0.01, f32::NAN, f32::INFINITY] {
            assert!(plan(bad).is_empty(), "非法 age={bad} 不画");
        }
        // 累计发射 19：任何时刻 A03 存活粒子数 ≤8（0..2.41s 毫秒采样）。
        let mut max_alive = 0usize;
        let mut seen_births = 0usize;
        for i in 0..=2410 {
            let t = i as f32 * 0.001;
            let alive = (0..fb.emission_count())
                .filter(|k| {
                    let pa = t - fb.particle_birth(*k);
                    pa >= 0.0 && pa < fb.particle_lifetime()
                })
                .count();
            max_alive = max_alive.max(alive);
            seen_births = seen_births.max(
                (0..fb.emission_count())
                    .filter(|k| fb.particle_birth(*k) <= t)
                    .count(),
            );
        }
        assert_eq!(max_alive, 8, "稳态同时存活最多 8 个粒子");
        assert_eq!(seen_births, 19, "2.41s 内累计发射 19 个粒子");
        // 图集层不可用 → 仅真实 A01/A02 网格层；A02 过期后为空（回退可编译、不 panic）。
        assert!(kill_plan_with_fireball(at, 0.4, &r.fx_kills, None, fwd, 1.0, seed).is_empty());
        assert_eq!(kill_plan_with_fireball(at, 0.07, &r.fx_kills, None, fwd, 1.0, seed).len(), 2);
        // 所有模型都不可用 → 不画核心/不 panic。
        let mut none = r.fx_kills.clone();
        for s in &mut none {
            s.model = None;
        }
        assert!(kill_plan_with_fireball(at, 0.07, &none, None, fwd, 1.0, seed).is_empty());
        // ---- draw 计划：空 kills 为空；真实目标锚点 + 多粒子固定种子偏移 / 宽景同倍率缩放 ----
        let mut rr = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        assert!(rr.plan_effect_draws_with_kills(&[], &[]).is_empty(), "无光束/无击毁 → 0 draw");
        let view = rr.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("m2watch 机位");
        let kill = [KillFxState { target_id: "MU201".into(), age: 1.25, kill_seq: 0, killed_at: 4.025, anchor_world: None }];
        let dp = rr.plan_effect_draws_with_kills(&[], &kill);
        // age 1.25：A02 已过期（total .4）→ 仅 8 个 A03 粒子（帧 13,11,9,7,5,3,1,0 → 模型 23,21,19,17,15,13,11,10）。
        assert_eq!(
            dp.iter().map(|d| d.model).collect::<Vec<_>>(),
            vec![23, 21, 19, 17, 15, 13, 11, 10],
            "击毁输入→ 8 个 A03 粒子"
        );
        assert_eq!(dp.len(), 8);
        let r_emitter = rr.fx_kill_fireball.as_ref().expect("A03").emitter.clone();
        let rseed = kill_fx_seed("MU201", 0, 4.025);
        for (i, d) in dp.iter().enumerate() {
            let k = i + 2; // age 1.25 时最老的存活粒子是 k=2（birth .375）
            let o = kill_particle_offset(rseed, k, &r_emitter);
            let pos = d.world.transform_point([0.0; 3]);
            for c in 0..3 {
                let want = view.target_pos[c] + o[c] * FX_KILL_PARTICLE_DISPLAY_SCALE;
                assert!((pos[c] - want).abs() < 1e-2, "粒子 {k} 中心 = 真实目标点 + 固定种子偏移×2.0: {pos:?} vs want {want}");
            }
            let off_len = len3([pos[0] - view.target_pos[0], pos[1] - view.target_pos[1], pos[2] - view.target_pos[2]]);
            assert!(off_len <= 75.0 * FX_KILL_PARTICLE_DISPLAY_SCALE + 1e-2, "展示偏移 ≤150：{off_len}");
            for row in 0..3 {
                let rw = d.world.rows[row];
                assert!((len3([rw[0], rw[1], rw[2]]) - FX_KILL_PARTICLE_DISPLAY_SCALE).abs() < 1e-4, "quad 展示尺度=2.0");
            }
        }
        // quad 全宽 300 : 最大偏移半径 150 = 2:1（真实 150:75 同倍率）。
        assert!((150.0 * FX_KILL_PARTICLE_DISPLAY_SCALE / (75.0 * FX_KILL_PARTICLE_DISPLAY_SCALE) - 2.0).abs() < 1e-6);
        // 同一 kill 重算逐位一致（每帧稳定）；不同 kill_seq/时刻 → 不同粒子位置。
        assert_eq!(dp, rr.plan_effect_draws_with_kills(&[], &kill), "同一次击毁重复计划逐位一致");
        let kill_other = [KillFxState { target_id: "MU201".into(), age: 1.25, kill_seq: 1, killed_at: 4.025, anchor_world: None }];
        let dp_other = rr.plan_effect_draws_with_kills(&[], &kill_other);
        assert_ne!(dp, dp_other, "不同击毁序号 → 不同固定种子 → 不同随机分布");
        // 同一 kill 另一帧（age 1.1：k0 帧15 黑跳过 → k1..k7）：公共粒子 k=2..7 的世界矩阵逐位不变。
        let dp_early = rr.plan_effect_draws_with_kills(
            &[],
            &[KillFxState { target_id: "MU201".into(), age: 1.1, kill_seq: 0, killed_at: 4.025, anchor_world: None }],
        );
        assert_eq!(dp_early.iter().map(|d| d.model).collect::<Vec<_>>(), vec![23, 21, 19, 17, 15, 13, 11]);
        for j in 0..6 {
            // dp_early[j+1] = k=(j+1)+1 = j+2；dp[j] = k=j+2（同一粒子，不同帧号模型）。
            assert_eq!(dp_early[j + 1].world, dp[j].world, "同一粒子 k={} 跨帧世界矩阵恒定（静止）", j + 2);
        }
        // 同一 kill 但目标 id 不存在 → 跳过（不 panic）。
        assert!(rr
            .plan_effect_draws_with_kills(&[], &[KillFxState { target_id: "MU999".into(), age: 1.25, kill_seq: 0, killed_at: 4.025, anchor_world: None }])
            .is_empty());
        // m2battle 宽景：A03 粒子 quad 与随机偏移同乘 zoom（围绕效果原点），A01/A02 网格围绕各自真实锚点。
        let pairs = crate::modes::slg::M2BATTLE_PAIRS;
        let bview = rr.debug_frame_m2battle(&pairs, 1500.0).expect("m2battle 机位");
        let bp = rr.plan_effect_draws_with_kills(&[], &kill);
        assert_eq!(
            bp.iter().map(|d| d.model).collect::<Vec<_>>(),
            vec![23, 21, 19, 17, 15, 13, 11, 10],
            "宽景同序 8 粒子"
        );
        let pair = bview.pairs.iter().find(|p| p.target_id == "MU201").expect("MU201 pair");
        let zoom = M2BATTLE_FX_ZOOM;
        let btarget = rr.instance_translation("MU201").unwrap();
        for c in 0..3 {
            assert!((btarget[c] - pair.target_after[c]).abs() < 1e-2, "宽景目标锚点=布局后的目标位置");
        }
        for (i, d) in bp.iter().enumerate() {
            let k = i + 2;
            let o = kill_particle_offset(rseed, k, &r_emitter);
            let pos = d.world.transform_point([0.0; 3]);
            for c in 0..3 {
                let want = btarget[c] + o[c] * FX_KILL_PARTICLE_DISPLAY_SCALE * zoom;
                assert!((pos[c] - want).abs() < 5e-2, "宽景粒子 {k} 偏移与 quad 同乘 zoom={zoom}：{pos:?} vs {want}");
            }
            for row in 0..3 {
                let rw = d.world.rows[row];
                assert!(
                    (len3([rw[0], rw[1], rw[2]]) - FX_KILL_PARTICLE_DISPLAY_SCALE * zoom).abs() < 1e-4,
                    "宽景 quad 尺度=2.0×1.7=3.4"
                );
            }
            let off_len = len3([pos[0] - btarget[0], pos[1] - btarget[1], pos[2] - btarget[2]]);
            assert!(off_len <= 75.0 * FX_KILL_PARTICLE_DISPLAY_SCALE * zoom + 0.1, "宽景展示偏移 ≤255：{off_len}");
        }
        // A01/A02 网格也围绕各自真实锚点×zoom（age .07 时两者都在，粒子尚未出生）。
        let kill_early = [KillFxState { target_id: "MU201".into(), age: 0.07, kill_seq: 0, killed_at: 4.025, anchor_world: None }];
        let bp2 = rr.plan_effect_draws_with_kills(&[], &kill_early);
        assert_eq!(bp2.iter().map(|d| d.model).collect::<Vec<_>>(), vec![8, 9], "age .07 宽景：A01+A02（无粒子）");
        assert!((bp2[0].world.rows[0][0] - r.fx_kills[0].base_scale * zoom).abs() < 1e-4, "A01 网格围绕真实锚点×zoom");
        assert!((bp2[1].world.rows[0][0] - r.fx_kills[1].base_scale * zoom).abs() < 1e-4, "A02 网格围绕真实锚点×zoom");
        assert_eq!(bp2[1].world.rows[3], [btarget[0], btarget[1], btarget[2], 1.0], "A02 锚点仍是目标真实位置（不随 zoom 移动）");
    }

    /// docs/235：m2gunfight 的 WE200 击毁用 MU201 阵亡当 tick 的真实世界矩阵做锚点/朝向；
    /// `anchor_world=None`（旧 0x1002 路径）仍走 `target_id` 的 3D 实例平移（docs/226 逐位不变）。
    #[test]
    #[cfg(feature = "debug-tools")]
    fn kill_fx_explicit_mu201_world_anchor_and_orientation() {
        let mut rr = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let _view = rr.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("m2watch 机位");
        // 真实 ENEMY01（MU201）au 世界矩阵：
        //   [-0.873772,0,-0.486335; 0,1,0; 0.486335,0,-0.873772] + (-11300,600,6000)
        let rows = rr.debug_unit_world_rows("MU201").expect("MU201 真实世界矩阵");
        let at = [rows[12], rows[13], rows[14]];
        assert_eq!(at, [-11300.0, 600.0, 6000.0], "MU201 真实世界位置（au 帧 ENEMY01）");
        // 旧路径（None）与显式世界矩阵在同一锚点/同 age 下 A03 粒子逐位相同（世界空间+相机向 billboard）。
        let base = [KillFxState { target_id: "MU201".into(), age: 1.0, kill_seq: 0, killed_at: 53.0, anchor_world: None }];
        let anchored = [KillFxState { target_id: "MU201".into(), age: 1.0, kill_seq: 0, killed_at: 53.0, anchor_world: Some(rows) }];
        let p0 = rr.plan_effect_draws_with_kills(&[], &base);
        let p1 = rr.plan_effect_draws_with_kills(&[], &anchored);
        assert_eq!(p0.len(), 8, "age 1.0：稳态 8 个 A03 粒子");
        assert_eq!(p0, p1, "同锚点/同种子下 A03 粒子与旧路径逐位一致");
        // 网格期 age .07：A01+A02；A01/A02 世界矩阵线性部分 = scale × MU201 3×3 朝向，平移=真实锚点。
        let early = [KillFxState { target_id: "MU999".into(), age: 0.07, kill_seq: 0, killed_at: 53.0, anchor_world: Some(rows) }];
        let e = rr.plan_effect_draws_with_kills(&[], &early);
        assert_eq!(e.iter().map(|d| d.model).collect::<Vec<_>>(), vec![8, 9], "A01+A02 网格期");
        for (d, slot) in e.iter().zip([&rr.fx_kills[0], &rr.fx_kills[1]]) {
            assert_eq!(d.world.rows[3], [at[0], at[1], at[2], 1.0], "锚点=MU201 真实世界位置（不依赖硬编码/实例表）");
            for r in 0..3 {
                for c in 0..3 {
                    let want = rows[r * 4 + c] * slot.base_scale;
                    assert!(
                        (d.world.rows[r][c] - want).abs() < 1e-4,
                        "A01/A02 线性部分 = scale×真实朝向 row{r} col{c}: {} vs {want}",
                        d.world.rows[r][c]
                    );
                }
            }
        }
        // 朝向确实是真实 ENEMY01 行（行主序）且保持正交（每行模长=scale）。
        let s = rr.fx_kills[0].base_scale;
        assert!((e[0].world.rows[0][0] + 0.873772 * s).abs() < 2e-2, "row0 col0 = -0.873772×scale");
        assert!((e[0].world.rows[0][2] + 0.486335 * s).abs() < 2e-2, "row0 col2 = -0.486335×scale");
        assert!((e[0].world.rows[2][0] - 0.486335 * s).abs() < 2e-2, "row2 col0 = +0.486335×scale");
        assert!((e[0].world.rows[2][2] + 0.873772 * s).abs() < 2e-2, "row2 col2 = -0.873772×scale");
        for r in 0..3 {
            let len = len3([e[0].world.rows[r][0], e[0].world.rows[r][1], e[0].world.rows[r][2]]);
            assert!((len - s).abs() < 1e-2, "行{r} 模长=scale={s}（正交旋转）: {len}");
        }
        // 无实例 id 也可用显式世界矩阵锚定（不依赖 target_id 查表）；非法朝向回退恒等但不 panic。
        let mut bad = rows;
        bad[0] = f32::NAN;
        let pb = rr.plan_effect_draws_with_kills(
            &[],
            &[KillFxState { target_id: "MU999".into(), age: 0.07, kill_seq: 0, killed_at: 53.0, anchor_world: Some(bad) }],
        );
        assert_eq!(pb.len(), 2);
        assert_eq!(pb[0].world.rows[3], [at[0], at[1], at[2], 1.0], "非法朝向仍锚定真实平移");
        // 既有 0x1002 路径（None）仍按 target_id 实例平移：缺 id → 跳过。
        assert!(rr
            .plan_effect_draws_with_kills(
                &[],
                &[KillFxState { target_id: "MU999".into(), age: 1.0, kill_seq: 0, killed_at: 53.0, anchor_world: None }]
            )
            .is_empty());
    }

    #[test]
    fn plan_effect_draws_empty_without_active_slots_and_hit() {
        let mut r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        // 空输入（默认 M1 局 `beam_shots==0`）→ 0 个 draw 计划。
        assert!(r.plan_effect_draws(&[]).is_empty());
        // 有输入但所有槽都无进度、命中年龄已过期 → 0。
        let stale = BeamFxState {
            attacker_id: "MU101".into(),
            target_id: "MU201".into(),
            slot0_progress: None,
            slot1_progress: None,
            slot0_hit_age: Some(FX_HIT_LIFETIME + 0.5),
            slot1_hit_age: None,
        };
        assert!(r.plan_effect_draws(&[stale.clone()]).is_empty(), "过期命中不应画");
        // 不存在的单位 id → 跳过，不 panic。
        let missing = BeamFxState { attacker_id: "MU999".into(), slot0_progress: Some(0.5), ..stale.clone() };
        assert!(r.plan_effect_draws(&[missing]).is_empty());
        // m2watch 机位：把 MU101 挪到 MU201 旁 1500（与 --cam-script m2watch 同样的 3D 实例平移）。
        let v = r.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("m2watch 机位");
        let beam_model = r.fx_beam.unwrap();
        let body_model = r.fx_beam_body.expect("真实 oe130A02 束身已加载");
        let live = BeamFxState {
            attacker_id: "MU101".into(),
            target_id: "MU201".into(),
            slot0_progress: Some(0.5),
            slot1_progress: Some(0.0),
            slot0_hit_age: None,
            slot1_hit_age: None,
        };
        let plan = r.plan_effect_draws(&[live.clone()]);
        // 槽 0（p=0.5，有长度）= 12 trail + head + muzzle + 10 束身段 = 24；
        // 槽 1（p=0）束身长度 0 不画 = 12 + 2 = 14；合计 38。
        assert_eq!(
            plan.len(),
            (FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS) + (FX_BEAM_TRAIL_COUNT + 2),
            "槽 0 24 个 + 槽 1 14 个实例"
        );
        assert_eq!(plan.iter().filter(|d| d.model == body_model).count(), FX_BEAM_BODY_SEGMENTS, "束身段数");
        assert_eq!(plan.iter().filter(|d| d.model == beam_model).count(), 2 * (FX_BEAM_TRAIL_COUNT + 2), "星芒数（两槽各 14）");
        // 槽 0 头部在世界 x = watcher_after.x + (target.x − watcher.x)·0.5 = target.x + 750。
        let head0 = plan[FX_BEAM_TRAIL_COUNT].world.transform_point([0.0, 0.0, 0.0]);
        assert!((head0[0] - (v.target_pos[0] + 750.0)).abs() < 1e-2, "head0={head0:?} target={:?}", v.target_pos);
        assert!((head0[1] - v.target_pos[1]).abs() < 1e-2 && (head0[2] - v.target_pos[2]).abs() < 1e-2);
        // 槽 0 命中后 0.25s：A01 淡出 + A02 满亮 + A04 满亮 + 白热核心（4 draw）；槽 1 仍飞（24）。
        let hit_flash = BeamFxState {
            attacker_id: "MU101".into(),
            target_id: "MU201".into(),
            slot0_progress: None,
            slot1_progress: Some(0.66),
            slot0_hit_age: Some(0.25),
            slot1_hit_age: None,
        };
        let plan2 = r.plan_effect_draws(&[hit_flash.clone()]);
        assert_eq!(plan2.len(), (FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS) + 4, "槽1 飞行 + 槽0 命中连播 4 draw");
        // plan_effect_draws 按槽顺序产出：槽 0 已命中 → 先 4 个命中连播 draw；槽 1 仍飞 → 后 24 个束身/星芒 draw。
        let hit_models: Vec<usize> = plan2[..4].iter().map(|d| d.model).collect();
        assert_eq!(
            hit_models,
            vec![r.fx_hits[0].model.unwrap(), r.fx_hits[1].model.unwrap(), r.fx_hits[3].model.unwrap(), beam_model],
            "命中 draw = 真实表 A01→A02→A04 + oe130A01 核心（按 age=0.25 的可见段）"
        );
        let hit_draw = plan2.iter().find(|d| d.model == r.fx_hits[0].model.unwrap()).expect("oe521A01 命中 draw");
        let hp = hit_draw.world.transform_point([0.0, 0.0, 0.0]);
        assert!((hp[0] - v.target_pos[0]).abs() < 1e-2 && (hp[1] - v.target_pos[1]).abs() < 1e-2 && (hp[2] - v.target_pos[2]).abs() < 1e-2);
        // 命中年龄 0 → 真实表 A01 尚未到起始偏移（0.067s）→ 只有槽 1 飞行（24）。
        let early = BeamFxState { slot0_hit_age: Some(0.0), ..hit_flash.clone() };
        assert_eq!(
            r.plan_effect_draws(&[early]).len(),
            FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS,
            "age=0（起始偏移前）不画命中段"
        );
        // 默认（cam1 首帧、未移 3D 实例）也能规划：MU101 在 [2800,600,-6800]、MU201 在 [-11300,600,6000]。
        let d = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let default_plan = d.plan_effect_draws(&[live]);
        assert_eq!(default_plan.len(), (FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS) + (FX_BEAM_TRAIL_COUNT + 2));
        let dh = default_plan[FX_BEAM_TRAIL_COUNT].world.transform_point([0.0, 0.0, 0.0]);
        assert!((dh[0] - (-4250.0)).abs() < 1e-2, "默认 cam1 路径的进度插值头应在 start/end 中点：{dh:?}");
    }

    /// docs/222：`--cam-script m2battle` 多舰机位（仅 debug-tools）。
    /// 6 对 12 实例：只平移 `rows[3]`、保留旋转；每对「目标 − 攻击方 = 1500 × 屏幕右向」→ 光束在
    /// 相机里水平、各对同深度；2 列 × 3 行互不重叠；cam1/cam2 同设、active 不变、125° 被选中；
    /// 全部 AABB 角落在 NDC 框 ±0.84/±0.74（避开 HUD 的屏幕安全区）内。
    #[test]
    #[cfg(feature = "debug-tools")]
    fn m2battle_view_moves_twelve_instances_into_six_pair_formation_and_frames_all() {
        let assets = Assets::open_default().expect("真实资产");
        let mut r = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        let pairs = crate::modes::slg::M2BATTLE_PAIRS;
        let idx = |r: &SlgReal3d, id: &str| {
            r.instances
                .iter()
                .position(|i| !i.is_background && i.unit_id == id)
                .unwrap_or_else(|| panic!("缺 3D 实例 {id}"))
        };
        let mut idxs = Vec::new();
        let mut worlds_before = Vec::new();
        let mut pos_before = Vec::new();
        for (aw, ef) in pairs {
            let ai = idx(&r, aw);
            let ti = idx(&r, ef);
            idxs.push((ai, ti));
            worlds_before.push((r.instances[ai].world, r.instances[ti].world));
            pos_before.push((
                r.instances[ai].world.transform_point([0.0; 3]),
                r.instances[ti].world.transform_point([0.0; 3]),
            ));
        }
        let view = r.debug_frame_m2battle(&pairs, 1500.0).expect("m2battle 机位");
        assert_eq!(view.pairs.len(), 6, "6 对");
        assert!(!r.instances[idxs[0].0].display_name.is_empty(), "攻击方保留真实 au 帧显示名");
        // ① 相机：125° 首选可行即选中；pitch=-16°；cam1/cam2 同设；active 不切。
        assert_eq!(view.candidates.len(), 4, "候选 125/90/60/45°");
        assert_eq!(view.candidates[0].yaw_deg, 125.0);
        assert!(view.candidates[0].chosen, "2×3 编队下 125° 应可行且被选中：{:?}", view.candidates);
        assert_eq!(view.candidates.iter().filter(|c| c.chosen).count(), 1);
        assert!((view.yaw.to_degrees() - 125.0).abs() < 1e-3);
        assert!((view.pitch.to_degrees() + 16.0).abs() < 1e-3, "pitch=-16°");
        let (cy, cp, cd, ct) = r.camera_pose();
        assert!((cy - view.yaw).abs() < 1e-6 && (cp - view.pitch).abs() < 1e-6);
        assert!((cd - view.dist).abs() < 1e-3 && ct == view.target);
        assert!(!r.camera_is_cam2(), "m2battle 不切换 active 相机");
        assert!((r.cam2.yaw - view.yaw).abs() < 1e-6 && (r.cam2.pitch - view.pitch).abs() < 1e-6);
        assert!((r.cam2.dist - view.dist).abs() < 1e-3 && r.cam2.target == view.target);
        assert!((r.cam1.min - 100.0).abs() < 1e-6 && (r.cam2.min - 30000.0).abs() < 1e-6, "min 不改");
        // ② 只平移最后一行、保留旋转/缩放；每对间距 = 1500、沿所选相机的屏幕右向（光束水平）。
        let fwd = forward_from_ypr(view.yaw, view.pitch);
        let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
        let up = cross3(fwd, right);
        let mut all_centers: Vec<[f32; 3]> = Vec::new();
        for (k, &(ai, ti)) in idxs.iter().enumerate() {
            let p = &view.pairs[k];
            assert_eq!(p.attacker_id, pairs[k].0);
            assert_eq!(p.target_id, pairs[k].1);
            for row in 0..3 {
                assert_eq!(r.instances[ai].world.rows[row], worlds_before[k].0.rows[row], "攻击方旋转不得改：{}", p.attacker_id);
                assert_eq!(r.instances[ti].world.rows[row], worlds_before[k].1.rows[row], "目标旋转不得改：{}", p.target_id);
            }
            assert_eq!(r.instances[ai].world.rows[3][3], worlds_before[k].0.rows[3][3]);
            assert_eq!(r.instances[ti].world.rows[3][3], worlds_before[k].1.rows[3][3]);
            let at = r.instances[ai].world.transform_point([0.0; 3]);
            let tt = r.instances[ti].world.transform_point([0.0; 3]);
            for a in 0..3 {
                assert!((at[a] - p.attacker_after[a]).abs() < 1e-2, "{} 平移后世界位置", p.attacker_id);
                assert!((tt[a] - p.target_after[a]).abs() < 1e-2, "{} 平移后世界位置", p.target_id);
            }
            let dv = [tt[0] - at[0], tt[1] - at[1], tt[2] - at[2]];
            assert!((len3(dv) - 1500.0).abs() < 1e-2, "每对 3D 间距 1500：{}", len3(dv));
            assert!(dot3(dv, fwd).abs() < 1e-2, "光束与相机水平 → 两端同深度：{}", dot3(dv, fwd));
            assert!((dot3(dv, right) - 1500.0).abs() < 1e-2, "目标在攻击方屏幕右侧 1500：{}", dot3(dv, right));
            assert!(dot3(dv, up).abs() < 1e-2, "光束无屏幕纵向分量：{}", dot3(dv, up));
            all_centers.push(at);
            all_centers.push(tt);
            // 屏幕中心：攻击方在左、目标在右；与真实投影一致（误差 < 0.5px）。
            assert!(p.attacker_screen[0] < p.target_screen[0], "{} 应在 {} 左侧：{:?}", p.attacker_id, p.target_id, p.attacker_screen);
            let pa = project_world_point(&r.camera, at, (640, 480)).unwrap();
            let pt = project_world_point(&r.camera, tt, (640, 480)).unwrap();
            assert!((pa.screen_x - p.attacker_screen[0]).abs() < 0.5 && (pa.screen_y - p.attacker_screen[1]).abs() < 0.5);
            assert!((pt.screen_x - p.target_screen[0]).abs() < 0.5 && (pt.screen_y - p.target_screen[1]).abs() < 0.5);
            // 设置前后位置：目标/攻击方都真的挪到了新布局（除非本来就在，不太可能全相等）。
            assert!(len3([at[0] - pos_before[k].0[0], at[1] - pos_before[k].0[1], at[2] - pos_before[k].0[2]]) > 100.0, "{} 应被移动", p.attacker_id);
            assert!(len3([tt[0] - pos_before[k].1[0], tt[1] - pos_before[k].1[1], tt[2] - pos_before[k].1[2]]) > 100.0, "{} 应被移动", p.target_id);
        }
        // 12 个中心两两不重合（列距 2500 − 对距 1500 = 1000 是最小中心距；各舰 AABB 远小于此）。
        let mut min_sep = f32::INFINITY;
        for a in 0..all_centers.len() {
            for b in (a + 1)..all_centers.len() {
                min_sep = min_sep.min(len3([
                    all_centers[a][0] - all_centers[b][0],
                    all_centers[a][1] - all_centers[b][1],
                    all_centers[a][2] - all_centers[b][2],
                ]));
            }
        }
        assert!(min_sep > 900.0, "编队中心最小间距应 >900 世界单位（行距 1350 / 跨列 1000）：{min_sep}");
        // 2 列 × 3 行屏幕排布：同列左→右、同行上→下。
        let sx = |i: usize| view.pairs[i].target_screen[0];
        let sy = |i: usize| view.pairs[i].target_screen[1];
        for row in 0..3 {
            assert!(sx(row * 2) < sx(row * 2 + 1), "第 {row} 行：左列目标应在右列目标左侧");
            assert!(
                (sy(row * 2) - sy(row * 2 + 1)).abs() < 4.0,
                "第 {row} 行：同一行的两对同深度同高度（光束水平）→ 目标屏幕 y 应一致：{} vs {}",
                sy(row * 2),
                sy(row * 2 + 1)
            );
        }
        for col in 0..2 {
            assert!(sy(col) < sy(2 + col) && sy(2 + col) < sy(4 + col), "第 {col} 列：行 0 上 → 行 1 中 → 行 2 下");
        }
        // ③ 全部 12 实例 AABB 角在 NDC 框内（±0.84 / ±0.74），且屏幕包围盒避开 HUD。
        assert!(
            view.ndc_bounds[0] >= -0.841 && view.ndc_bounds[1] <= 0.841,
            "水平 NDC 越界（±0.84）：{:?}",
            view.ndc_bounds
        );
        assert!(
            view.ndc_bounds[2] >= -0.741 && view.ndc_bounds[3] <= 0.741,
            "垂直 NDC 越界（±0.74）：{:?}",
            view.ndc_bounds
        );
        let sb = view.screen_bounds;
        assert!(sb[0] >= 44.0 && sb[2] <= 636.0, "屏幕水平越界/压左侧 HUD：{sb:?}");
        assert!(sb[1] >= 56.0 && sb[3] <= 432.0, "屏幕垂直越界/压顶栏或底部控制台：{sb:?}");
        let bw = sb[2] - sb[0];
        let bh = sb[3] - sb[1];
        assert!(bw > 380.0 && bh > 260.0, "应占干净画面区的大部分：{bw}×{bh}（{sb:?}）");
        // 选中候选 NDC 与最终投影一致（<3e-3）。
        for a in 0..4 {
            assert!(
                (view.candidates[0].ndc_bounds[a] - view.ndc_bounds[a]).abs() < 3e-3,
                "候选 NDC vs 投影 NDC [{a}]：{:?} vs {:?}",
                view.candidates[0].ndc_bounds,
                view.ndc_bounds
            );
        }
        // 每个实例 8 角分别投影都在框内（各自完整入屏，不只并集）。
        for &(ai, ti) in &idxs {
            for i in [ai, ti] {
                let (mn, mx) = r.debug_instance_world_bounds(i).unwrap();
                for ix in 0..2 {
                    for iy in 0..2 {
                        for iz in 0..2 {
                            let c = [
                                if ix == 0 { mn[0] } else { mx[0] },
                                if iy == 0 { mn[1] } else { mx[1] },
                                if iz == 0 { mn[2] } else { mx[2] },
                            ];
                            let p = project_world_point(&r.camera, c, (640, 480)).expect("角投影");
                            assert!(
                                p.ndc_x.abs() <= 0.841 && p.ndc_y.abs() <= 0.741,
                                "实例 {} 角越界 NDC=({}, {})",
                                r.instances[i].unit_id,
                                p.ndc_x,
                                p.ndc_y
                            );
                        }
                    }
                }
            }
        }
        eprintln!(
            "[m2battle] d={:.2} target={:?} ndc={:?} screen={:?} min_sep={min_sep:.1} others={:?}",
            view.dist, view.target, view.ndc_bounds, view.screen_bounds, view.other_instances_visible
        );
        for c in &view.candidates {
            eprintln!("[m2battle] 候选 yaw={} dist={:?} ndc={:?} sep={:.3}", c.yaw_deg, c.dist, c.ndc_bounds, c.center_sep_ndc);
        }
        for p in &view.pairs {
            eprintln!(
                "[m2battle] {}（{}）{:?}→{:?} 屏({:.1},{:.1})→屏({:.1},{:.1})",
                p.attacker_id, p.attacker_display, p.attacker_after, p.target_after,
                p.attacker_screen[0], p.attacker_screen[1], p.target_screen[0], p.target_screen[1]
            );
        }
        // ④ `--camera cam2` 入口：active 仍 cam2，机位与 cam1 入口一致。
        let mut r2 = SlgReal3d::load(&assets, 0x0111, true).expect("cam2 真实 3D 加载");
        assert!(r2.camera_is_cam2());
        let v2 = r2.debug_frame_m2battle(&pairs, 1500.0).expect("cam2 m2battle 机位");
        assert!(r2.camera_is_cam2(), "m2battle 不改 active 相机选择");
        assert_eq!(v2.pairs.len(), 6);
        assert!((v2.yaw - view.yaw).abs() < 1e-6 && (v2.dist - view.dist).abs() < 1e-2, "{} vs {}", v2.dist, view.dist);
        assert!(v2.ndc_bounds[1] <= 0.841 && v2.ndc_bounds[3] <= 0.741, "{:?}", v2.ndc_bounds);
        // ⑤ 缺实例/重复/非法 gap → None，且不移动实例、不动相机。
        let mut r3 = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        let pose3 = r3.camera_pose();
        let w100 = idx(&r3, "MU100");
        let w101 = idx(&r3, "MU101");
        let world100 = r3.instances[w100].world;
        let world101 = r3.instances[w101].world;
        assert!(r3.debug_frame_m2battle(&[("MU100", "MU999")], 1500.0).is_none(), "缺目标实例");
        assert!(r3.debug_frame_m2battle(&[("MU100", "MU201"), ("MU101", "MU201")], 1500.0).is_none(), "共享/重复目标");
        assert!(r3.debug_frame_m2battle(&[("MU100", "MU100")], 1500.0).is_none(), "自配对");
        assert!(r3.debug_frame_m2battle(&pairs, 0.0).is_none(), "gap=0");
        assert!(r3.debug_frame_m2battle(&pairs, -1.0).is_none(), "gap<0");
        assert!(r3.debug_frame_m2battle(&[], 1500.0).is_none(), "空 pairs");
        assert_eq!(r3.camera_pose(), pose3, "失败调用不得改相机");
        assert_eq!(r3.instances[w100].world, world100, "失败调用不得移动 MU100");
        assert_eq!(r3.instances[w101].world, world101, "失败调用不得移动 MU101");
        // ⑥ 宽景 CEffect 展示倍率（仅显示、仅 m2battle）：默认/失败调用后仍 1.0；m2battle=1.7。
        // 命中锚点/星芒位置/束身长度仍是真实值（与未缩放纯函数逐项对照），只放大尺寸/加粗束身。
        assert_eq!(r3.fx_view_zoom, 1.0, "默认/失败调用后 CEffect 展示倍率必须 1.0");
        assert!((r.fx_view_zoom - M2BATTLE_FX_ZOOM).abs() < 1e-6, "m2battle 设置展示倍率 1.7：{}", r.fx_view_zoom);
        assert!((view.fx_view_zoom - M2BATTLE_FX_ZOOM).abs() < 1e-6);
        let zoom = r.fx_view_zoom;
        assert!((zoom - 1.7).abs() < 1e-6);
        let start = r.instance_translation("MU100").unwrap();
        let end = r.instance_translation("MU201").unwrap();
        let state = BeamFxState {
            attacker_id: "MU100".into(),
            target_id: "MU201".into(),
            slot0_progress: Some(0.5),
            slot1_progress: None,
            slot0_hit_age: Some(0.25),
            slot1_hit_age: None,
        };
        let plan = r.plan_effect_draws(std::slice::from_ref(&state));
        let beam_model = r.fx_beam.expect("oe130A01");
        let body_model = r.fx_beam_body.expect("oe130A02");
        let cam_fwd = forward_from_ypr(r.cam1.yaw, r.cam1.pitch);
        // docs/223：与 plan_effect_draws 用同一组真实 motion 纯函数作对照（展示倍率只影响尺寸/粗细）。
        let beam_motion = r.fx_models[beam_model].motion.as_ref();
        let body_motion = r.fx_models[body_model].motion.as_ref();
        let raw_beam = beam_plan_animated(
            start,
            end,
            0.5,
            beam_model,
            beam_motion,
            Some(body_model),
            body_motion,
            cam_fwd,
            0,
            0.5 * FX_BEAM_FLIGHT_SECONDS,
        );
        let raw_hits = hit_plan_with_motion(end, 0.25, beam_model, beam_motion, &r.fx_hits);
        assert_eq!(raw_beam.len(), FX_BEAM_TRAIL_COUNT + 2 + FX_BEAM_BODY_SEGMENTS);
        assert_eq!(plan.len(), raw_beam.len() + raw_hits.len(), "展示倍率不改变 draw 条数：{}", plan.len());
        let n_stars = FX_BEAM_TRAIL_COUNT + 2;
        for i in 0..plan.len() {
            let g = &plan[i];
            if i < raw_beam.len() {
                let raw = &raw_beam[i];
                assert_eq!(g.model, raw.model, "光束 draw[{i}] 模型不变");
                assert_eq!(g.tint, raw.tint, "光束 draw[{i}] 亮度/alpha 曲线不变");
                assert_eq!(g.motion_t, raw.motion_t, "光束 draw[{i}] motion 时间不变（被 zoom 保持）");
                assert_eq!(g.world.rows[3], raw.world.rows[3], "光束 draw[{i}] 锚点/段位置仍是真实值");
                if i < n_stars {
                    assert!((g.world.rows[0][0] - raw.world.rows[0][0] * zoom).abs() < 1e-3, "星芒[{i}] 尺度 ×zoom");
                    assert!((g.world.rows[1][1] - raw.world.rows[1][1] * zoom).abs() < 1e-3);
                } else {
                    let j = i - n_stars;
                    assert!(j < FX_BEAM_BODY_SEGMENTS);
                    if raw.motion_t.is_some() {
                        // docs/223：带 motion 的束身展示基 rows[2] = 光束方向（长度，不放大）；
                        // rows[0]（相机 forward 宽度）/rows[1]（up 宽度）只加粗 ×zoom。
                        for c in 0..3 {
                            assert!(
                                (g.world.rows[2][c] - raw.world.rows[2][c]).abs() < 1e-2,
                                "束身段[{j}] 沿束长度不放大（rows[2][{c}] 保持真实 start→head 进度）"
                            );
                            assert!(
                                (g.world.rows[0][c] - raw.world.rows[0][c] * zoom).abs() < 1e-2,
                                "束身段[{j}] 横向 rows[0][{c}] ×zoom"
                            );
                            assert!(
                                (g.world.rows[1][c] - raw.world.rows[1][c] * zoom).abs() < 1e-2,
                                "束身段[{j}] 横向 rows[1][{c}] ×zoom"
                            );
                        }
                    } else {
                        assert!(
                            (g.world.rows[0][0] - raw.world.rows[0][0]).abs() < 1e-4,
                            "束身段[{j}] 沿束长度不放大（rows[0] 保持真实 start→head 进度）"
                        );
                        assert!(
                            (g.world.rows[1][1] - raw.world.rows[1][1] * zoom).abs() < 1e-3,
                            "束身段[{j}] 只加粗（rows[1] ×zoom）"
                        );
                        assert!((g.world.rows[2][2] - raw.world.rows[2][2] * zoom).abs() < 1e-3);
                    }
                }
            } else {
                let raw = &raw_hits[i - raw_beam.len()];
                assert_eq!(g.model, raw.model, "命中连播 draw 模型不变");
                assert_eq!(g.tint, raw.tint, "命中连播 alpha/tint 曲线不变");
                assert_eq!(g.motion_t, raw.motion_t, "命中连播 draw motion 时间不变");
                assert_eq!(g.world.rows[3], raw.world.rows[3], "命中锚点仍是真实目标位置");
                assert!((g.world.rows[0][0] - raw.world.rows[0][0] * zoom).abs() < 1e-3, "命中连播展示尺度 ×zoom");
            }
        }
        // 默认 3D（倍率 1.0）：与未缩放纯函数输出逐位一致（不经过任何缩放分支）。
        let mut rd = SlgReal3d::load(&assets, 0x0111, false).expect("默认 3D");
        assert_eq!(rd.fx_view_zoom, 1.0);
        let ds = rd.instance_translation("MU100").unwrap();
        let de = rd.instance_translation("MU201").unwrap();
        let dfwd = forward_from_ypr(rd.cam1.yaw, rd.cam1.pitch);
        let d_beam_motion = rd.fx_models[beam_model].motion.as_ref();
        let d_body_motion = rd.fx_models[body_model].motion.as_ref();
        let d_raw_beam = beam_plan_animated(
            ds,
            de,
            0.5,
            beam_model,
            d_beam_motion,
            Some(body_model),
            d_body_motion,
            dfwd,
            0,
            0.5 * FX_BEAM_FLIGHT_SECONDS,
        );
        let d_raw_hits = hit_plan_with_motion(de, 0.25, beam_model, d_beam_motion, &rd.fx_hits);
        let d_plan = rd.plan_effect_draws(std::slice::from_ref(&state));
        assert_eq!(d_plan.len(), d_raw_beam.len() + d_raw_hits.len());
        for (g, raw) in d_plan.iter().zip(d_raw_beam.iter().chain(d_raw_hits.iter())) {
            assert_eq!(g.model, raw.model);
            assert_eq!(g.tint, raw.tint);
            assert_eq!(g.motion_t, raw.motion_t);
            assert_eq!(g.world.rows, raw.world.rows, "倍率 1.0：与未缩放输出逐位一致");
        }
    }

    fn row3_len(r: [f32; 4]) -> f32 {
        (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt()
    }

    /// docs/223：真实 motion 关键帧 —— 命中段按 `t_local = age − stage.start`（秒）采样：
    /// A01–03：1 AnimSet / 3 Animation 共用同一 t_local（0.266s，scale 1→2@32ms→1）；
    /// A04–06：1 Animation（0.600s）；末帧后夹末帧不循环；NaN/负 t 安全；有 motion 的段不再乘
    /// 旧版 `(0.75+0.65k)` 启发式；无 motion 回退仍按旧公式；空槽位返回空。
    #[test]
    fn motion_hit_plan_samples_real_keyframes_clamps_end_and_drops_heuristic_growth() {
        let r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let beam = r.fx_beam.expect("oe130A01 已加载");
        let beam_motion = r.fx_models[beam].motion.as_ref().expect("oe130A01 motion");
        let at = [100.0f32, 200.0, 300.0];
        // ---- A01（slot 0, start 0.067）：age = start + 0.032 → t_local = 0.032（scale 峰值 2.0）。
        let s0 = &r.fx_hits[0];
        assert!(s0.motion, "A01 应绑定真实 motion");
        let model0 = s0.model.expect("A01 模型");
        let mo0 = r.fx_models[model0].motion.as_ref().expect("A01 motion");
        let age_peak = s0.stage.start + 0.032;
        let plan = hit_plan_with_motion(at, age_peak, beam, Some(beam_motion), &r.fx_hits);
        let a01 = plan.iter().find(|d| d.model == model0).expect("A01 draw");
        let t = a01.motion_t.expect("A01 motion_t");
        assert!((t - 0.032).abs() < 1e-5, "t_local = age − start = 0.032，got {t}");
        assert_eq!(a01.world.rows[3], [at[0], at[1], at[2], 1.0], "命中锚点 = 目标位置（world 平移不变）");
        assert!(
            (a01.world.rows[0][0] - s0.base_scale).abs() < 1e-6,
            "有 motion 的段不乘 (0.75+0.65k)：{} vs base {}",
            a01.world.rows[0][0],
            s0.base_scale
        );
        assert_eq!(a01.tint, 0.95 * s0.stage.alpha_at(age_peak));
        // 3 个 Animation（同一 AnimSet）共用同一个 t_local；不同 part 的采样矩阵不同。
        assert_eq!(mo0.animations.len(), 3, "oe521A01：1 AnimSet 含 3 个 Animation");
        let l0 = mo0.part_local_matrix(0, t).expect("part0 local");
        let l1 = mo0.part_local_matrix(1, t).expect("part1 local");
        assert_ne!(l0.rows, l1.rows, "3 个 Animation 是各自 Frame 的关键帧，不是同一个矩阵");
        assert!((row3_len(l0.rows[0]) - 2.0).abs() < 1e-4, "A01 t=0.032 scale=2.0：{}", row3_len(l0.rows[0]));
        assert!((row3_len(l1.rows[0]) - 2.0).abs() < 1e-4, "A01 三个 Animation 同一时钟同 scale 曲线");
        // t=0.20 → scale 1.2857（区间线性插值）；末帧 0.266 → 1.0；超末帧夹末帧。
        let l_late = mo0.part_local_matrix(0, 0.20).expect("t=0.20");
        assert!((row3_len(l_late.rows[0]) - 9.0 / 7.0).abs() < 2e-3, "A01 t=0.20 scale=1.2857：{}", row3_len(l_late.rows[0]));
        let l_end = mo0.part_local_matrix(0, 0.266).expect("t=0.266");
        assert!((row3_len(l_end.rows[0]) - 1.0).abs() < 1e-4, "A01 末帧 scale=1.0");
        assert_eq!(l_end.rows, mo0.part_local_matrix(0, 9.0).expect("超末帧").rows, "t>0.266 夹末帧（不循环）");
        assert_eq!(l_end.rows, mo0.part_local_matrix(0, 0.2665).expect("略超末帧").rows, "略超 0.266 也夹末帧");
        // 负 t / NaN → 首帧姿势（scale 1.0），不 panic、不产生 NaN。
        let l_nan = mo0.part_local_matrix(0, f32::NAN).expect("NaN 安全");
        assert!(l_nan.rows.iter().flatten().all(|x| x.is_finite()), "NaN t 不产生 NaN 矩阵");
        assert_eq!(l_nan.rows, mo0.part_local_matrix(0, 0.0).expect("t=0").rows, "NaN → 与首帧相同");
        assert_eq!(
            mo0.part_local_matrix(0, -3.0).expect("负 t").rows,
            mo0.part_local_matrix(0, 0.0).expect("t=0").rows,
            "负 t → 首帧"
        );
        assert!((row3_len(l_nan.rows[0]) - 1.0).abs() < 1e-4, "首帧 scale=1.0");
        // 同一段晚一些（age = start + 0.20）：world 展示缩放仍 = base_scale（不再随 k 增长）。
        let age_late = s0.stage.start + 0.20;
        let plan_late = hit_plan(at, age_late, beam, &r.fx_hits);
        let a01_late = plan_late.iter().find(|d| d.model == model0).expect("A01 late draw");
        assert_eq!(a01_late.world.rows[0][0], s0.base_scale, "world 展示缩放恒定（尺寸变化来自关键帧）");
        assert!((a01_late.motion_t.unwrap() - 0.20).abs() < 1e-5);
        // 合成最终矩阵（draw_effects 同一 helper）：final = local × world；
        // 平移行 = 锚点 + base_scale × local 平移（A01 part0 t=0.2 → [1.432,1.725,0.065] 的小偏移）。
        let t_late = a01_late.motion_t.unwrap();
        let final_world = fx_motion_world(Some(mo0), a01_late.motion_t, 0, a01_late.world);
        let sample = mo0.animations[0].sample(t_late);
        for i in 0..3 {
            let want = at[i] + s0.base_scale * sample.translation[i];
            assert!(
                (final_world.rows[3][i] - want).abs() < 1e-3,
                "final 平移[{i}]={} want {want}（锚点 + base×真实 translation）",
                final_world.rows[3][i]
            );
        }
        assert!(
            (row3_len(final_world.rows[0]) - s0.base_scale * row3_len(l_late.rows[0])).abs() < 1e-4,
            "最终行范数 = base_scale × 真实 motion scale"
        );
        // 旋转真实参与：t=0.032 与 t=0.20 的 rotation 不同 → 局部矩阵方向不同（非只缩放）。
        let dir_at = |l: &Mat4| norm3([l.rows[0][0], l.rows[0][1], l.rows[0][2]]);
        let dot_rot = dot3(dir_at(&l0), dir_at(&l_late));
        assert!(dot_rot < 0.9999, "A01 旋转随关键帧变化（row0 方向点积 {dot_rot}）");
        // 末帧夹紧在淡出末段：age = start+0.2665 仍可见（alpha>0）且采样 == 末帧。
        let age_clamp = s0.stage.start + 0.2665;
        assert!(s0.stage.alpha_at(age_clamp) > 0.0, "age={age_clamp} 仍在 A01 淡出末段");
        let plan_clamp = hit_plan_with_motion(at, age_clamp, beam, Some(beam_motion), &r.fx_hits);
        let a01_clamp = plan_clamp.iter().find(|d| d.model == model0).expect("A01 clamp draw");
        assert!(a01_clamp.motion_t.unwrap() > 0.266);
        let w_clamp = fx_motion_world(Some(mo0), a01_clamp.motion_t, 0, a01_clamp.world);
        let w_end = fx_motion_world(Some(mo0), Some(0.266), 0, a01_clamp.world);
        assert_eq!(w_clamp.rows, w_end.rows, "t_local=0.2665 采样 = 末帧（夹末帧）");
        // ---- 白热核心（oe130A01）也带 motion_t = hit age（0.5s 后夹末帧），展示基线按峰值 1.8 归一。
        let core = plan.last().expect("核心 draw");
        assert_eq!(core.model, beam);
        assert_eq!(core.motion_t, Some(age_peak), "核心 motion_t = hit age");
        let k = (age_peak / hit_sequence_lifetime(&r.fx_hits)).clamp(0.0, 1.0);
        assert!(
            (core.world.rows[0][0] - FX_BEAM_HEAD_SCALE * 1.5 * (0.8 + 0.4 * k) / 1.8).abs() < 1e-3,
            "核心展示缩放按 A01 峰值 1.8 归一"
        );
        // ---- A05（slot 4, start 0.267）：1 个 Animation / 19 keys / 0.6s；t_local=0.3 → scale 4.871。
        let s4 = &r.fx_hits[4];
        assert_eq!(s4.stage.mox, "oe521A05.mox");
        assert!(s4.motion);
        let mo4 = r.fx_models[s4.model.unwrap()].motion.as_ref().expect("A05 motion");
        assert_eq!(mo4.animations.len(), 1, "oe521A05：1 AnimSet / 1 Animation");
        assert!((mo4.duration() - 0.6).abs() < 1e-3);
        let age4 = s4.stage.start + 0.3;
        let plan4 = hit_plan(at, age4, beam, &r.fx_hits);
        let a05 = plan4.iter().find(|d| d.model == s4.model.unwrap()).expect("A05 draw");
        let t05 = a05.motion_t.expect("A05 motion_t");
        assert!((t05 - 0.3).abs() < 1e-5, "A05 t_local = 0.3，got {t05}");
        let l05 = mo4.part_local_matrix(0, t05).expect("A05 part0 local");
        assert!((row3_len(l05.rows[0]) - 4.871).abs() < 3e-3, "A05 t≈0.3 scale=4.871：{}", row3_len(l05.rows[0]));
        assert!((row3_len(l05.rows[1]) - 4.871).abs() < 3e-3, "A05 y-scale 与 x 相同");
        assert!((row3_len(l05.rows[2]) - 1.0).abs() < 1e-4, "A05 z-scale 恒 1.0");
        let l4_end = mo4.part_local_matrix(0, 0.6).expect("A05 end");
        assert!((row3_len(l4_end.rows[0]) - 8.0377).abs() < 2e-3, "A05 末帧 scale=8.0377");
        assert_eq!(l4_end.rows, mo4.part_local_matrix(0, 5.0).expect("A05 past end").rows, "A05 t>0.6 夹末帧");
        assert!((a05.world.rows[0][0] - s4.base_scale).abs() < 1e-6, "A05 world 展示缩放 = base（无启发式增长）");
        let peak05 = s4.base_scale * 160.0 * mo4.peak_scalar();
        assert!((peak05 - FX_HIT_TARGET_HALF_EXTENT * FX_HIT_PEAK_GROWTH).abs() < 1e-2, "A05 峰值 footprint = 154：{peak05}");
        // A04–A06 的真实位移：A05 首帧 translation [44.38,-1.094,44.886]（world 偏移 = base×T，远小于锚点）。
        let s4_sample0 = mo4.animations[0].sample(0.0);
        assert!((s4_sample0.translation[0] - 44.38).abs() < 1e-2 && (s4_sample0.translation[1] + 1.094).abs() < 1e-2);
        let fw05_start = fx_motion_world(Some(mo4), Some(0.0), 0, fx_model_at(at, s4.base_scale));
        assert!((fw05_start.rows[3][0] - (at[0] + s4.base_scale * 44.38)).abs() < 1e-2, "A05 世界偏移 = base × 真实 translation");
        // 无 motion 回退：旧公式 (0.75+0.65k) 增长、motion_t=None；helper 原样返回 world。
        let fallback: Vec<FxHitSlot> = r
            .fx_hits
            .iter()
            .map(|s| FxHitSlot {
                motion: false,
                ..s.clone()
            })
            .collect();
        // 用 A04（start 0.133 / total 0.733）在 age=0.2 与 age=0.5 都可见，便于比较旧公式增长。
        let sa4 = &r.fx_hits[3];
        let a04_model = sa4.model.expect("A04 模型");
        let f_early = hit_plan(at, 0.2, beam, &fallback);
        let f_late = hit_plan(at, 0.5, beam, &fallback);
        let a1_early = f_early.iter().find(|d| d.model == a04_model).expect("fallback early A04");
        let a1_late = f_late.iter().find(|d| d.model == a04_model).expect("fallback late A04");
        assert!(a1_early.motion_t.is_none() && a1_late.motion_t.is_none(), "无 motion 回退不设 motion_t");
        assert!(a1_late.world.rows[0][0] > a1_early.world.rows[0][0], "回退路径保留旧版随时间放大");
        assert!((a1_early.world.rows[0][0] - sa4.base_scale * (0.75 + 0.65 * 0.2)).abs() < 1e-5);
        assert_eq!(
            fx_motion_world(None, None, 0, a1_early.world).rows,
            a1_early.world.rows,
            "无 motion：原世界矩阵原样提交"
        );
        // 空槽位 → 空计划（默认 M1 局无 FX 输入）。
        assert!(hit_plan(at, 0.2, beam, &[]).is_empty());
    }

    /// docs/223：光束 `oe130A01` / `oe130A02` 用 `elapsed = progress × 3.0s` 作局部时间（秒）：
    /// 前 0.5s 按真实关键帧 growth（scale 从 0 起），之后夹末帧直到命中；展示基线按峰值归一
    /// （峰值姿势与旧静态展示同尺寸）；束身展示基 rows[2]=屏幕光束方向（长度），真实 90°Y 旋转
    /// 把网格 X 长度轴转到局部 Z。无 motion 旧路径逐位不变；默认空输入无 draw。
    #[test]
    fn motion_beam_plan_uses_progress_time_real_keyframes_and_peak_normalized_display() {
        let r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let s = r.instance_translation("MU101").expect("MU101");
        let e = r.instance_translation("MU201").expect("MU201");
        let fwd = forward_from_ypr(0.0, 0.0f32);
        let star_model = r.fx_beam.expect("oe130A01");
        let star = r.fx_models[star_model].motion.as_ref().expect("oe130A01 motion");
        let body_model = r.fx_beam_body.expect("oe130A02");
        let body = r.fx_models[body_model].motion.as_ref().expect("oe130A02 motion");
        let n_stars = FX_BEAM_TRAIL_COUNT + 2;
        // ---- 飞行中段：progress=0.9 → elapsed = 2.7s（>0.5s → 星芒/束身夹末帧）。
        let elapsed = 2.7f32;
        let plan = beam_plan_animated(s, e, 0.9, star_model, Some(star), Some(body_model), Some(body), fwd, 0, elapsed);
        assert_eq!(plan.len(), n_stars + FX_BEAM_BODY_SEGMENTS);
        assert!(plan[..n_stars].iter().all(|d| d.motion_t == Some(elapsed)), "星芒 motion_t = elapsed（秒）");
        assert!(plan[n_stars..].iter().all(|d| d.motion_t == Some(elapsed)), "束身 motion_t = elapsed（秒）");
        let head = &plan[FX_BEAM_TRAIL_COUNT];
        assert!(
            (head.world.rows[0][0] - FX_BEAM_HEAD_SCALE / 1.8).abs() < 1e-4,
            "星芒展示基线 = HEAD / motion 峰值 1.8"
        );
        let hp = head.world.transform_point([0.0, 0.0, 0.0]);
        let want_head = beam_head_pos(s, e, 0.9);
        assert!(
            (hp[0] - want_head[0]).abs() < 1e-3 && (hp[1] - want_head[1]).abs() < 1e-3 && (hp[2] - want_head[2]).abs() < 1e-3,
            "head 锚点 = start→head 进度位置"
        );
        let l_end = star.part_local_matrix(0, elapsed).expect("star local @2.7s");
        let l_05 = star.part_local_matrix(0, 0.5).expect("star local @0.5s");
        assert_eq!(l_end.rows, l_05.rows, "elapsed 2.7s > 0.5s → 夹末帧（与 t=0.5 相同）");
        assert!((row3_len(l_end.rows[0]) - 1.8).abs() < 1e-4, "oe130A01 末帧 scale=1.8");
        let fw_head = fx_motion_world(Some(star), head.motion_t, 0, head.world);
        assert!(
            (row3_len(fw_head.rows[0]) - FX_BEAM_HEAD_SCALE).abs() < 1e-3,
            "峰值归一后末帧实际星芒尺度 = 旧展示 8.5：{}",
            row3_len(fw_head.rows[0])
        );
        assert_eq!(fw_head.rows[3], head.world.rows[3], "oe130A01 translation 恒 0 → 头部锚点不变");
        // 真实 rotation：t=0.25 与 t=0.5 的局部矩阵 row0 方向不同（四元数 nlerp 摆动）。
        let l_025 = star.part_local_matrix(0, 0.25).expect("star local @0.25s");
        let dir_at = |l: &Mat4| norm3([l.rows[0][0], l.rows[0][1], l.rows[0][2]]);
        let dot_rot = dot3(dir_at(&l_025), dir_at(&l_end));
        assert!(dot_rot < 0.999, "oe130A01 星芒真实四元数旋转随时间改变行方向（dot={dot_rot}）");
        // ---- 发射初段：elapsed = 0.02s → 真实 scale 从 0 起到 0.2378（展示基线不动）。
        let early_elapsed = 0.02f32;
        let early = beam_plan_animated(
            s,
            e,
            early_elapsed / FX_BEAM_FLIGHT_SECONDS,
            star_model,
            Some(star),
            Some(body_model),
            Some(body),
            fwd,
            0,
            early_elapsed,
        );
        let early_head = &early[FX_BEAM_TRAIL_COUNT];
        assert_eq!(early_head.motion_t, Some(early_elapsed));
        let l_early = star.part_local_matrix(0, early_elapsed).expect("star local @0.02s");
        let sc = row3_len(l_early.rows[0]);
        assert!((sc - 0.23775).abs() < 3e-3, "t=0.02 的 oe130A01 scale≈0.2378，got {sc}");
        let fw_early = fx_motion_world(Some(star), early_head.motion_t, 0, early_head.world);
        assert!(
            (row3_len(fw_early.rows[0]) - FX_BEAM_HEAD_SCALE / 1.8 * sc).abs() < 1e-3,
            "effective scale = 展示基线 × 真实关键帧 scale"
        );
        // ---- 束身：t=0.5 末帧 local 矩阵（A02 恒 90°绕Y × scale [3.0,1.5,1.5]）。
        let l_body_end = body.part_local_matrix(0, 0.5).expect("body local @0.5s");
        assert!((l_body_end.rows[0][2] - 3.0).abs() < 3e-3, "A02 末帧 local row0 = 3·Z：{:?}", l_body_end.rows[0]);
        assert!((l_body_end.rows[1][1] - 1.5).abs() < 2e-3, "A02 末帧 local row1 = 1.5·Y：{:?}", l_body_end.rows[1]);
        assert!((l_body_end.rows[2][0] + 1.5).abs() < 2e-3, "A02 末帧 local row2 = -1.5·X：{:?}", l_body_end.rows[2]);
        assert_eq!(l_body_end.rows, body.part_local_matrix(0, 9.0).expect("body past end").rows, "A02 超 0.5s 夹末帧");
        let body0 = &plan[n_stars];
        let fw_body = fx_motion_world(Some(body), body0.motion_t, 0, body0.world);
        let axis_len = len3([want_head[0] - s[0], want_head[1] - s[1], want_head[2] - s[2]]);
        let seg_len = axis_len / FX_BEAM_BODY_SEGMENTS as f32;
        // 最终矩阵 row0 = local row0 (3·Z) × world → 3 × right·sx：覆盖 24×|row0| = seg_len×OVERLAP。
        let covered = row3_len(fw_body.rows[0]) * 24.0;
        assert!(
            (covered - seg_len * FX_BEAM_BODY_OVERLAP).abs() < 0.5,
            "束身峰值覆盖 = seg_len×OVERLAP（{covered} vs {}）",
            seg_len * FX_BEAM_BODY_OVERLAP
        );
        let thick = row3_len(fw_body.rows[1]) * 24.0;
        assert!(
            (thick - FX_BEAM_BODY_THICKNESS_SCALE * 24.0).abs() < 0.5,
            "束身峰值粗细 = THICKNESS×24：{thick}"
        );
        assert!(row3_len(fw_body.rows[2]) * 24.0 > 0.0, "另一个交叉 quad 的宽度轴有效");
        // 最终长度行方向 = 屏幕上的光束方向（start→head 在相机屏幕平面的投影 right）；段 0 的
        // 锚点仍是 start→head 的 t_mid=0.05 处（相机朝前分量由可见的垂直 quad 沿 view 深度表达）。
        let len_dir = norm3([fw_body.rows[0][0], fw_body.rows[0][1], fw_body.rows[0][2]]);
        let axis = norm3([want_head[0] - s[0], want_head[1] - s[1], want_head[2] - s[2]]);
        let cam_f = norm3(fwd);
        let along_cam = dot3(axis, cam_f);
        let right = norm3([
            axis[0] - cam_f[0] * along_cam,
            axis[1] - cam_f[1] * along_cam,
            axis[2] - cam_f[2] * along_cam,
        ]);
        assert!(dot3(len_dir, right) > 0.99, "束身长度方向沿 start→head 的屏幕投影：{len_dir:?} vs right {right:?}");
        assert!(dot3(len_dir, cam_f).abs() < 1e-3, "束身长度在相机屏幕平面内（垂直于 camera forward）");
        let bp = body0.world.transform_point([0.0, 0.0, 0.0]);
        let mid = lerp3(s, want_head, 0.05);
        assert!(
            (bp[0] - mid[0]).abs() < 1e-2 && (bp[1] - mid[1]).abs() < 1e-2 && (bp[2] - mid[2]).abs() < 1e-2,
            "束身第 0 段锚点 = start→head 中点 t_mid=0.05"
        );
        // 发射瞬间（elapsed=0）束身 scale=0 → 世界矩阵退化；星芒在枪口（p=0 头聚在起点）。
        let launch = beam_plan_animated(s, e, 0.0, star_model, Some(star), Some(body_model), Some(body), fwd, 0, 0.0);
        assert_eq!(launch.len(), n_stars, "progress=0：束身长度为 0 不画（星芒仍在枪口）");
        let launch_head = launch[FX_BEAM_TRAIL_COUNT].world.transform_point([0.0, 0.0, 0.0]);
        assert!((launch_head[0] - s[0]).abs() < 1e-3 && (launch_head[1] - s[1]).abs() < 1e-3);
        assert!((row3_len(star.part_local_matrix(0, 0.0).unwrap().rows[0])).abs() < 1e-6, "t=0 的 A01 scale=0");
        // 光束正对相机（屏幕投影退化）→ 不画束身。
        let along_cam = [s[0] + fwd[0] * 1000.0, s[1] + fwd[1] * 1000.0, s[2] + fwd[2] * 1000.0];
        let degenerate = beam_plan_animated(s, along_cam, 1.0, star_model, Some(star), Some(body_model), Some(body), fwd, 0, 3.0);
        assert_eq!(degenerate.len(), n_stars, "正对相机：束身不画");
        // ---- 无 motion 旧路径：`beam_plan`（motion=None）逐位保持旧世界矩阵、motion_t=None。
        let legacy = beam_plan(s, e, 0.9, star_model, Some(body_model), fwd, 0);
        assert!(legacy.iter().all(|d| d.motion_t.is_none()), "旧路径不设 motion_t");
        assert_eq!(legacy.len(), plan.len());
        for (a, b) in legacy.iter().zip(plan.iter()) {
            assert_eq!(a.model, b.model);
            assert_eq!(a.tint, b.tint);
            assert_eq!(a.world.rows[3], b.world.rows[3], "旧/新路径锚点一致（位置锚定不破坏）");
        }
        assert_eq!(legacy[FX_BEAM_TRAIL_COUNT].world.rows[0][0], FX_BEAM_HEAD_SCALE, "无 motion 回退：旧展示尺度不变");
        // ---- 默认空输入：零 FX 输入 → 空计划（默认 M1 局不提交任何 effect draw）。
        let rd = SlgReal3d::load_default(0x0111).expect("默认 3D");
        assert!(rd.plan_effect_draws(&[]).is_empty(), "默认空输入无 effect draw");
    }

    #[test]
    fn real_unit_models_merge_mox_frame_skeleton_into_static_parts() {
        // docs/228：默认局所有单位/小行星 mox 都带 `[Mesh] #Frame`；load_model 必须把 mesh `.x`
        // 的局部几何按骨架世界矩阵摆放（炮塔/激光器/机炮不再画在舰体原点），默认模型计数不变。
        let r = SlgReal3d::load_default(0x0111).expect("0111 默认 3D");
        assert_eq!(r.models.len(), 10, "7 种单位 + 3 种小行星");
        assert!(
            r.models.iter().all(|m| m.skeleton.is_some()),
            "0111 全部 10 个模型都应走 #Frame 骨架合并：{:?}",
            r.models.iter().map(|m| &m.skeleton).collect::<Vec<_>>()
        );
        assert!(r.info.contains("模型骨架合并 10/10"), "info 应记录骨架合并：{}", r.info);
        assert!(
            !r.warnings.iter().any(|w| w.contains("骨架")),
            "不应有骨架回退 warning：{:?}",
            r.warnings
        );
        // UN1004（MU102，ou05A）：3 个 part，body 不动；两门 laser 中心在 Turret_05/06 下。
        let mu102 = r.instances.iter().find(|i| !i.is_background && i.unit_id == "MU102").expect("MU102");
        let m05 = &r.models[mu102.model];
        assert_eq!(m05.skeleton.as_deref(), Some("ou05A_frame.x"));
        assert_eq!(m05.parts.len(), 4, "ou05A: ou05U_body 按 2 个材质拆 2 part + laser_1 + laser_2");
        let center = |p: &PartCpu| -> [f32; 3] {
            let mut mn = [f32::INFINITY; 3];
            let mut mx = [f32::NEG_INFINITY; 3];
            for v in &p.vertices {
                for k in 0..3 {
                    mn[k] = mn[k].min(v.position[k]);
                    mx[k] = mx[k].max(v.position[k]);
                }
            }
            [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5]
        };
        let centers: Vec<[f32; 3]> = m05.parts.iter().map(center).collect();
        let body: Vec<&[f32; 3]> = centers.iter().filter(|c| c[0].abs() < 10.0).collect();
        assert_eq!(body.len(), 2, "body 两个 part 仍在原点附近：{centers:?}");
        let (mut bx0, mut bx1) = (f32::INFINITY, f32::NEG_INFINITY);
        for p in m05.parts.iter().filter(|p| center(p)[0].abs() < 10.0) {
            for v in &p.vertices {
                bx0 = bx0.min(v.position[0]);
                bx1 = bx1.max(v.position[0]);
            }
        }
        assert!((bx0 + 15.52).abs() < 0.05 && (bx1 - 15.52).abs() < 0.05, "body 宽度仍为 ±15.52（未被骨架挪动）：[{bx0},{bx1}]");
        let mut lasers: Vec<[f32; 3]> = centers.iter().copied().filter(|c| c[0].abs() > 10.0).collect();
        lasers.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());
        assert_eq!(lasers.len(), 2, "两门 laser part 应离开原点：{centers:?}");
        assert!(
            (lasers[0][0] + 15.525).abs() < 0.05 && (lasers[0][1] + 6.776).abs() < 0.05 && (lasers[0][2] + 11.075).abs() < 0.05,
            "laser_1 中心≈(−15.525,−6.776,−11.075)：{:?}",
            lasers[0]
        );
        assert!(
            (lasers[1][0] - 15.45).abs() < 0.05 && (lasers[1][1] + 6.776).abs() < 0.05 && (lasers[1][2] + 11.075).abs() < 0.05,
            "laser_2 中心≈(15.45,−6.776,−11.075)：{:?}",
            lasers[1]
        );
        // UN1530（MU103，ou17A）：两门机炮在 Turret_01/02 下（世界 z≈134 / 151），不再是原点附近。
        let mu103 = r.instances.iter().find(|i| !i.is_background && i.unit_id == "MU103").expect("MU103");
        let m17 = &r.models[mu103.model];
        assert_eq!(m17.skeleton.as_deref(), Some("ou17A_frame.x"));
        let mut cannon_z: Vec<f32> = m17.parts.iter().map(|p| center(p)[2]).collect();
        cannon_z.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(cannon_z.iter().any(|z| (z - 133.994).abs() < 0.1), "ou17A 机炮之一 z≈133.994：{cannon_z:?}");
        assert!(cannon_z.iter().any(|z| (z - 150.964).abs() < 0.1), "ou17A 另一机炮 z≈150.964：{cannon_z:?}");
        assert!(!cannon_z.iter().any(|z| z.abs() < 20.0), "不应再有画在原点附近的机炮 part：{cannon_z:?}");
        // 0121：14 个模型（11 单位 + 3 小行星）全部走骨架；UN1004 在 0121 为 MU104（GA004）。
        let r2 = SlgReal3d::load_default(0x0121).expect("0121 默认 3D");
        assert_eq!(r2.models.len(), 14);
        assert!(r2.models.iter().all(|m| m.skeleton.is_some()), "0121 全部 14 个模型走骨架");
        assert!(r2.info.contains("模型骨架合并 14/14"), "info：{}", r2.info);
        assert!(!r2.warnings.iter().any(|w| w.contains("骨架")), "{:?}", r2.warnings);
        let mu104 = r2.instances.iter().find(|i| !i.is_background && i.unit_id == "MU104").expect("MU104");
        assert_eq!(r2.models[mu104.model].skeleton.as_deref(), Some("ou05A_frame.x"));
    }

    // ===========================================================================
    // docs/233：WE200 普通机关炮真实 CEffect（枪口 oe150A01 / 命中 oe080A01..03）
    // ===========================================================================

    #[test]
    fn we200_effect_symbols_map_to_real_ids_and_tables_without_guessing() {
        let assets = Assets::open_default().expect("真实资产");
        // EFSm2Nm.tbl [EFFECT_Symbol2Number]：MUZZLE→150、HIT→80；再经 EffectsA.tbl [Effects] → oe 表名。
        let mid = fx_effect_id_from_symbol(&assets, FX_WE200_MUZZLE_SYMBOL).expect("枪口符号→id");
        let hid = fx_effect_id_from_symbol(&assets, FX_WE200_HIT_SYMBOL).expect("命中符号→id");
        assert_eq!(mid, 150, "SLG_EFFECT_MUZZLE_SmallShell000 → EFSm2Nm #150");
        assert_eq!(hid, 80, "SLG_EFFECT_HIT_SmallShell000 → EFSm2Nm #80");
        assert_eq!(fx_effect_table_from_effects_a(&assets, mid).unwrap(), "oe150A.tbl");
        assert_eq!(fx_effect_table_from_effects_a(&assets, hid).unwrap(), "oe080A.tbl");
        // 不存在的符号/越界 id 必须 Err（不猜编号、不借用别的符号）。
        assert!(fx_effect_id_from_symbol(&assets, "SLG_EFFECT_MUZZLE_NotExist").is_err());
        assert!(fx_effect_table_from_effects_a(&assets, 9999).is_err());
    }

    #[test]
    fn real_we200_effect_tables_load_mesh_motion_and_atlas_approx() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("mp01_1_1 真实 3D 加载");
        // docs/245：`oe338A01.mox` 是**真实**纯粒子 mox（`[Mesh]` 无顶点/索引）→ 静态网格加载必然
        // 失败；这不是资产缺失，已改走真实粒子图集单 billboard 近似。
        assert!(
            r.warnings.iter().all(|w| w.contains("oe338A01")),
            "真实 WE200 资产除 oe338A01（真实纯粒子 mox）外不应有 warning：{:?}",
            r.warnings
        );
        // docs/237：+1 = WE202 枪口 oe103A01（命中复用 fx_kills）；docs/245：+10 = WE670 层
        // （其中 oe338A01 现为 16 帧 quad 序列，故 40+帧数）。
        assert_eq!(r.fx_models.len(), 40 + r.fx_mu101_destroy_atlas.as_ref().map_or(0, |a| a.frame_models.len()));
        // ── 枪口：oe150A.tbl Effect0 → oe150A01.mox（真实网格 + motion，1 段，0.100s）
        assert_eq!(r.fx_we200_muzzle.len(), 1, "oe150A.tbl 只有 Effect0 一段");
        let m = &r.fx_we200_muzzle[0];
        assert_eq!(m.stage.mox, "oe150A01.mox");
        assert_eq!(m.model, Some(26), "WE200 模型追加在既有 26 个之后：枪口=26");
        assert!(m.motion && (m.base_scale - 1.0).abs() < 1e-6, "真实 motion + 真实资产尺度 base_scale=1.0");
        assert!((m.stage.start - 0.0).abs() < 1e-6);
        assert!((m.stage.fade_in - 0.066).abs() < 1e-6);
        assert!((m.stage.hold - 0.001).abs() < 1e-6);
        assert!((m.stage.fade_out - 0.033).abs() < 1e-6);
        assert!((m.stage.total() - 0.100).abs() < 1e-6);
        assert_eq!(hit_sequence_lifetime(&r.fx_we200_muzzle), 0.1);
        let mm = &r.fx_models[26];
        assert_eq!(mm.parts.len(), 1);
        let mp = &mm.parts[0];
        assert_eq!(mp.texture_key.as_deref(), Some("oe150u00.bmp"), "oe150A01 贴图 oe150U00.bmp");
        assert_eq!(mp.vertices.len(), 42, "oe150A01_0.x 真实 42 角顶点");
        assert_eq!(mp.indices.len() / 3, 14, "oe150A01_0.x 真实 14 三角");
        assert!(mp.material.additive && !mp.material.lighting, "CEffect = 3D 加法混合、无光照");
        assert!((model_max_extent(mm).unwrap() - 45.0).abs() < 1e-3, "局部几何 z 峰 45（±19.445,·,−9.5..45）");
        let mo = mm.motion.as_ref().expect("oe150A01_motion_0.x 已绑定");
        assert!((mo.duration() - 0.100).abs() < 1e-4, "motion 时长 0.100s：{}", mo.duration());
        assert!((mo.peak_scalar() - 0.3).abs() < 1e-3, "motion scale 峰值 0.3：{}", mo.peak_scalar());
        let surf = r.textures.get("oe150u00.bmp").expect("oe150U00.bmp 已解码");
        assert_eq!((surf.width, surf.height), (256, 256));

        // ── 命中：oe080A.tbl Effect0..2 → A01/A02 真实网格+motion + A03 粒子 mox → 单 billboard 近似
        assert_eq!(r.fx_we200_hits.len(), 3, "oe080A.tbl 3 段");
        let expected: [(&str, f32, f32, f32, f32, f32, usize, bool); 3] = [
            ("oe080A01.mox", 0.0, 0.0, 0.1, 0.1, 0.2, 27, true),
            ("oe080A02.mox", 0.1, 0.1, 0.01, 0.1, 0.31, 28, true),
            ("oe080A03.mox", 0.0, 0.01, 0.1, 1.0, 1.11, 0, false),
        ];
        for (i, (mox, start, fin, hold, fout, total, model, motion)) in expected.iter().enumerate() {
            let s = &r.fx_we200_hits[i];
            assert_eq!(s.stage.mox, *mox, "第 {i} 段 mox");
            assert!((s.stage.start - start).abs() < 1e-6, "{mox} start");
            assert!((s.stage.fade_in - fin).abs() < 1e-6, "{mox} fade_in");
            assert!((s.stage.hold - hold).abs() < 1e-6, "{mox} hold");
            assert!((s.stage.fade_out - fout).abs() < 1e-6, "{mox} fade_out");
            assert!((s.stage.total() - total).abs() < 1e-6, "{mox} total");
            assert_eq!(s.motion, *motion, "{mox} motion 绑定");
            assert!((s.base_scale - 1.0).abs() < 1e-6, "{mox} 真实尺度 base_scale=1.0");
            if *model != 0 {
                assert_eq!(s.model, Some(*model), "{mox} fx_models 下标");
            } else {
                assert_eq!(s.model, None, "A03 粒子段无网格模型（单 billboard 走 fx_we200_hit_atlas）");
            }
        }
        assert!((hit_sequence_lifetime(&r.fx_we200_hits) - 1.11).abs() < 1e-6, "命中总寿命=max(.2,.31,1.11)=1.11s");
        let a1 = &r.fx_models[27];
        assert_eq!(a1.parts[0].texture_key.as_deref(), Some("oe070u00.bmp"));
        assert_eq!((a1.parts[0].vertices.len(), a1.parts[0].indices.len() / 3), (18, 6), "A01 18 角顶点/6 三角");
        assert!(a1.parts[0].material.additive && !a1.parts[0].material.lighting);
        assert!((model_max_extent(a1).unwrap() - 8.0).abs() < 1e-3, "A01 局部 ±8");
        let m1 = a1.motion.as_ref().expect("oe080A01_motion_0.x");
        assert!((m1.duration() - 0.200).abs() < 1e-4);
        assert!((m1.peak_scalar() - 1.0).abs() < 1e-3, "A01 motion scale 峰值 1.0");
        assert_eq!(r.textures.get("oe070u00.bmp").map(|s| (s.width, s.height)), Some((128, 128)));
        // A02：同一 .mox 的不同网格（oe080A02_0.x ±8）与更长的 motion（0.333s，scale 峰值 2.0）。
        let a2 = &r.fx_models[28];
        assert_eq!(a2.parts[0].texture_key.as_deref(), Some("oe071u00.bmp"));
        assert_eq!((a2.parts[0].vertices.len(), a2.parts[0].indices.len() / 3), (18, 6), "A02 18 角顶点/6 三角");
        assert!(a2.parts[0].material.additive && !a2.parts[0].material.lighting);
        assert!((model_max_extent(a2).unwrap() - 8.0).abs() < 1e-3, "A02 局部 ±8（load_static_x_animated 未按 Frame 缩放）");
        let m2 = a2.motion.as_ref().expect("oe080A02_motion_0.x");
        assert!((m2.duration() - 0.333).abs() < 1e-3, "A02 motion 0.333s：{}", m2.duration());
        assert!((m2.peak_scalar() - 2.0).abs() < 1e-3, "A02 motion scale 峰值 2.0：{}", m2.peak_scalar());
        assert_eq!(r.textures.get("oe071u00.bmp").map(|s| (s.width, s.height)), Some((128, 128)));
        // A03 粒子 mox → 单 quad 展示近似：真实图集唯一帧 UV [0,0,.25,.25]、名义 2×2（±1）、真实贴图 oe900U00 64²。
        let atlas = r.fx_we200_hit_atlas.as_ref().expect("oe080A03 真实粒子图集近似已构建");
        assert_eq!(atlas.model, 29, "单 quad 模型下标 29");
        assert!((atlas.stage.total() - 1.11).abs() < 1e-6);
        assert_eq!((atlas.particle_fade_in, atlas.particle_hold, atlas.particle_fade_out), (0.0, 0.9, 0.1));
        let aq = &r.fx_models[29];
        assert_eq!(aq.parts.len(), 1);
        assert_eq!(aq.parts[0].texture_key.as_deref(), Some("oe900u00.bmp"));
        assert_eq!((aq.parts[0].vertices.len(), aq.parts[0].indices.len() / 3), (4, 2), "单 quad：4 顶点/2 三角");
        assert!(aq.parts[0].material.additive && !aq.parts[0].material.lighting);
        assert_eq!(r.textures.get("oe900u00.bmp").map(|s| (s.width, s.height)), Some((64, 64)));
        let mut us = [f32::INFINITY; 2];
        let mut ux = [f32::NEG_INFINITY; 2];
        for v in &aq.parts[0].vertices {
            us[0] = us[0].min(v.uv[0]);
            us[1] = us[1].min(v.uv[1]);
            ux[0] = ux[0].max(v.uv[0]);
            ux[1] = ux[1].max(v.uv[1]);
        }
        assert_eq!((us, ux), ([0.0, 0.0], [0.25, 0.25]), "A03 唯一帧真实 UV 左上 1/4 格 [0,0,.25,.25]");
        assert!((model_max_extent(aq).unwrap() - 1.0).abs() < 1e-6, "A03 名义 quad 2×2 → 局部 ±1");
        assert!(atlas.spec_note.contains("[Particle]"), "{}", atlas.spec_note);
        // info 明确接入 docs/233 与近似边界。
        assert!(r.info.contains("docs/233 WE200"), "info 缺 docs/233 说明");
        assert!(r.info.contains("EFSm2Nm #150") && r.info.contains("EFSm2Nm #80"), "info 应含真实符号→id 链");
        assert!(r.info.contains("oe150A.tbl") && r.info.contains("oe080A.tbl"), "info 应含真实表名");
        assert!(r.info.contains("单 billboard 展示近似"), "info 应明确标注 A03 近似");
        // 既有 0x1002 说明未被改动（“其中 10 个绑定真实 *_motion_0.x”与旧层一致）。
        assert!(r.info.contains("其中 10 个绑定真实 *_motion_0.x"), "旧 0x1002 motion 计数不应被 WE200 污染");
    }

    #[test]
    fn we200_muzzle_plan_uses_real_fade_curve_motion_clock_and_orientation() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("加载");
        let at = [100.0, 200.0, -300.0];
        let dir = [0.0, 0.0, 1.0];
        let up = [0.0, 1.0, 0.0];
        let slots = &r.fx_we200_muzzle;
        // age 0（fade_in=0.066s 起点 alpha=0）→ 空；负/NaN/≥寿命 0.100s → 空。
        assert!(we200_muzzle_plan(at, dir, up, 0.0, slots).is_empty(), "age 0 alpha=0");
        assert!(we200_muzzle_plan(at, dir, up, -0.01, slots).is_empty());
        assert!(we200_muzzle_plan(at, dir, up, f32::NAN, slots).is_empty());
        assert!(we200_muzzle_plan(at, dir, up, 0.100, slots).is_empty(), "age=寿命 0.100 → 过期");
        assert!(we200_muzzle_plan(at, dir, up, 5.0, slots).is_empty());
        // age 0.033s：alpha=0.033/0.066=0.5；motion_t=Some(0.033)；真实尺度（矩阵行长=1.0，scale 由 motion 施加）。
        let p = we200_muzzle_plan(at, dir, up, 0.033, slots);
        assert_eq!(p.len(), 1, "只有 Effect0 一个真实网格段");
        let d = &p[0];
        assert_eq!(d.model, 26);
        assert!((d.tint - 0.5).abs() < 1e-3, "fade_in 线性：alpha(0.033)=0.5，实际 {}", d.tint);
        assert!((d.motion_t.unwrap() - 0.033).abs() < 1e-6, "motion 时钟 = age − start = 0.033s");
        // 定向：局部 +Z → dir（火焰向前），+Y → up，+X = up×dir；平移 = at；真实 base_scale=1.0。
        let fwd = d.world.transform_point([0.0, 0.0, 1.0]);
        assert!((fwd[0] - at[0]).abs() < 1e-4 && (fwd[1] - at[1]).abs() < 1e-4 && (fwd[2] - (at[2] + 1.0)).abs() < 1e-4, "局部 +Z→dir：{fwd:?}");
        let top = d.world.transform_point([0.0, 1.0, 0.0]);
        assert!((top[0] - at[0]).abs() < 1e-5 && (top[1] - (at[1] + 1.0)).abs() < 1e-5 && (top[2] - at[2]).abs() < 1e-5, "局部 +Y→up：{top:?}");
        let right = d.world.transform_point([1.0, 0.0, 0.0]);
        assert!((right[0] - (at[0] + 1.0)).abs() < 1e-5 && (right[1] - at[1]).abs() < 1e-5 && (right[2] - at[2]).abs() < 1e-5, "局部 +X→up×dir=(1,0,0)：{right:?}");
        // 斜向 dir/up：局部 +Z 仍映到单位 dir，+Y 映到去掉 dir 分量后的 up 方向（正交化）。
        let dd = [0.6f32, 0.0, 0.8];
        let o = fx_model_oriented_at(at, dd, up, 1.0);
        let f2 = o.transform_point([0.0, 0.0, 1.0]);
        assert!((f2[0] - (at[0] + 0.6)).abs() < 1e-4 && (f2[1] - at[1]).abs() < 1e-4 && (f2[2] - (at[2] + 0.8)).abs() < 1e-4, "{f2:?}");
        let y2 = o.transform_point([0.0, 1.0, 0.0]);
        assert!((y2[1] - (at[1] + 1.0)).abs() < 1e-4 && (y2[0] - at[0]).abs() < 1e-4 && (y2[2] - at[2]).abs() < 1e-4, "{y2:?}");
        // age 0.09s（hold 0.001 后 fade_out 0.033 中）：alpha=(0.100−0.090)/0.033≈0.303；最后 0.01s 仍可见。
        let late = we200_muzzle_plan(at, dir, up, 0.09, slots);
        assert_eq!(late.len(), 1, "fade_out 内仍画");
        assert!((late[0].tint - (0.100 - 0.090) / 0.033).abs() < 1e-3, "fade_out alpha，实际 {}", late[0].tint);
        // up∥dir 退化回退不会崩（仍产生有限矩阵）。
        let degenerate = fx_model_oriented_at(at, [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 1.0);
        for v in degenerate.transform_point([0.0, 0.0, 1.0]) {
            assert!(v.is_finite());
        }
        // 空槽位（模型缺失）→ 不画该段。
        assert!(we200_muzzle_plan(at, dir, up, 0.033, &[]).is_empty());
    }

    #[test]
    fn we200_hit_plan_plays_real_three_stage_timeline_with_atlas_approximation() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("加载");
        let at = [-10.0, 20.0, 30.0];
        let dir = [1.0, 0.0, 0.0];
        let up = [0.0, 1.0, 0.0];
        let cf = [0.0, 0.0, 1.0];
        let slots = &r.fx_we200_hits;
        let atlas = r.fx_we200_hit_atlas.as_ref();
        let plan = |age: f32| we200_hit_plan(at, dir, up, age, slots, atlas, cf);
        // 负/NaN/≥1.110s → 空。
        assert!(plan(-0.001).is_empty());
        assert!(plan(f32::NAN).is_empty());
        assert!(plan(1.11).is_empty(), "命中总寿命 1.110s → 过期");
        assert!(plan(3.0).is_empty());
        // age 0：A01（start 0/fade_in 0 → alpha=1，motion_t=0）在画；A02 start=0.1 未开始；A03 外层 fade_in=.01 起点 alpha=0。
        let p0 = plan(0.0);
        assert_eq!(p0.len(), 1, "age 0 只有 oe080A01：{p0:?}");
        assert_eq!(p0[0].model, 27);
        assert!((p0[0].tint - 0.95).abs() < 1e-6, "tint = HIT_TINT(0.95)×alpha(1)");
        assert_eq!(p0[0].motion_t, Some(0.0));
        // age 0.005：A01 + A03（外层 alpha=0.005/0.01=0.5，内层 fade_in=0 → 1，单 billboard tint=0.5）。
        let p5 = plan(0.005);
        assert_eq!(p5.len(), 2, "A01 + A03：{p5:?}");
        let a = p5.iter().find(|d| d.model == 29).expect("A03 atlas quad");
        assert!((a.tint - 0.5).abs() < 1e-3, "A03 = 外层 alpha 0.5 × 内层 alpha 1 → tint {}", a.tint);
        assert!(a.motion_t.is_none(), "图集层无 motion（单 quad）");
        // age 0.05：A01（hold 中 alpha=1）+ A03（外层 1，内层 hold 1）→ 2。
        let p50 = plan(0.05);
        assert_eq!(p50.len(), 2);
        assert!(p50.iter().any(|d| d.model == 27 && (d.tint - 0.95).abs() < 1e-6));
        assert!(p50.iter().any(|d| d.model == 29 && (d.tint - 1.0).abs() < 1e-6));
        // age 0.15：A01 fade_out（0.2−0.15)/0.1=0.5 → tint 0.475，motion_t 0.15；A02 fade_in (0.15−0.1)/0.1=0.5 → tint
        // 0.475，motion_t 0.05（age−start）；A03 外层 1 × 内层 1 → 3 段全画。
        let p15 = plan(0.15);
        assert_eq!(p15.len(), 3, "A01+A02+A03 三段同播：{p15:?}");
        let d1 = p15.iter().find(|d| d.model == 27).unwrap();
        assert!((d1.tint - 0.475).abs() < 1e-4, "A01 fade_out 0.5×0.95：{}", d1.tint);
        assert!((d1.motion_t.unwrap() - 0.15).abs() < 1e-6);
        let d2 = p15.iter().find(|d| d.model == 28).unwrap();
        assert!((d2.tint - 0.475).abs() < 1e-4, "A02 fade_in 0.5×0.95：{}", d2.tint);
        assert!((d2.motion_t.unwrap() - 0.05).abs() < 1e-6, "A02 motion_t = age−start = 0.05");
        assert!((d2.world.transform_point([0.0, 0.0, 1.0])[0] - (at[0] + 1.0)).abs() < 1e-4, "A02 沿弹体 dir 定向");
        // age 0.25：A01 过期（>0.200）→ 无；A02 已过 hold（0.1 start+0.1 fade_in+0.01 hold=0.21）进入 fade_out：
        // alpha=1−(0.25−0.21)/0.1=0.6 → tint 0.57，motion_t=0.15 保留；A03 外层 fade_out 进度
        // (0.25−0.110)/1.0=0.14 → 0.86，内层 hold=1 → tint 0.86。
        let p25 = plan(0.25);
        assert_eq!(p25.len(), 2, "A02 + A03：{p25:?}");
        assert!(p25.iter().all(|d| d.model != 27), "A01 已过期");
        let d2b = p25.iter().find(|d| d.model == 28).unwrap();
        assert!((d2b.tint - 0.57).abs() < 1e-3, "A02 fade_out alpha 0.6×0.95=0.57：{}", d2b.tint);
        assert!((d2b.motion_t.unwrap() - 0.15).abs() < 1e-6, "A02 motion_t 夹在 duration 内由采样器处理（此处 0.15<0.333）");
        let d3 = p25.iter().find(|d| d.model == 29).unwrap();
        assert!((d3.tint - 0.86).abs() < 1e-3, "A03 外层 fade_out 0.86×内层 1：{}", d3.tint);
        // age 0.5：只剩 A03（A02 0.31 后过期）；半尺寸 = 6 + (22−6)×(0.5/1.11) ≈ 13.207（世界单位），
        // billboard 世界矩阵行 0/1 长度为半尺寸、相机 forward=[0,0,1] 时局部 +Z → -forward。
        let p50b = plan(0.5);
        assert_eq!(p50b.len(), 1, "age 0.5 仅 A03 粒子近似层：{p50b:?}");
        let geo = &p50b[0];
        assert_eq!(geo.model, 29);
        let half = 6.0 + (22.0 - 6.0) * (0.5 / 1.11);
        let row0 = [geo.world.rows[0][0], geo.world.rows[0][1], geo.world.rows[0][2]];
        let l0 = (row0[0] * row0[0] + row0[1] * row0[1] + row0[2] * row0[2]).sqrt();
        assert!((l0 - half).abs() < 1e-2, "A03 展示半尺寸应 {half:.3}，实际 {l0:.3}");
        let z = geo.world.transform_point([0.0, 0.0, 1.0]);
        // kill_billboard_world 约定：局部 +Z 行 = 相机 forward（quad 在局部 XY 平面内，法向 ±Z 无区别）。
        assert!(
            (z[2] - (at[2] + half)).abs() < 1e-2,
            "billboard 世界矩阵 +Z 行沿相机 forward：z={}，期望 {}",
            z[2],
            at[2] + half
        );
        // 内层 [Particle] 寿命 1.0s（0+0.9+0.1）< 外层表寿命 1.110s：单 billboard 近似在 age≥1.0s 已不可见
        // （真实原版靠后续发射的新粒子撑到外层寿命——这是本近似的边界，明确记录）。
        assert!(plan(1.0).is_empty(), "单 billboard 内层寿命 1.0s → age≥1.0 不画（外层仍 0.11s）");
        let p_late = plan(0.999);
        assert_eq!(p_late.len(), 1, "寿命末尾仅剩 A03：{p_late:?}");
        assert!(p_late[0].tint > 0.0 && p_late[0].tint < 0.02, "末尾应很暗：{}", p_late[0].tint);
        // 内层 [Particle] 时序（fade_in 0/hold 0.9/fade_out 0.1）：0.95s → 0.5；1.0s → 0；外层仍 =1−age/1.11。
        let at95 = atlas.unwrap().inner_alpha(0.95);
        assert!((at95 - 0.5).abs() < 1e-6, "inner_alpha(0.95)=0.5：{at95}");
        assert_eq!(atlas.unwrap().inner_alpha(1.0), 0.0);
        assert_eq!(atlas.unwrap().inner_alpha(0.45), 1.0);
        let p95 = plan(0.95);
        let t95 = p95.iter().find(|d| d.model == 29).unwrap().tint;
        let outer95 = 1.0 - (0.95 - 0.11) / 1.0;
        assert!((t95 - outer95 * 0.5).abs() < 1e-3, "0.95s：外层 {outer95}×内层 0.5，实际 {t95}");
        // 空槽位/None atlas → 不画（不会崩）。
        assert!(we200_hit_plan(at, dir, up, 0.15, &[], None, cf).is_empty());
    }

    #[test]
    fn oe080a03_multi_particle_emitter_is_default_off_and_counts_real_timing() {
        // 合成真值（docs/233 实测字段；radius_random/secondary 基准未记录处取 0，
        // 本测只验发射计数/逐粒子年龄/默认关回退，不验未证语义）。
        assert!(!FX_OE080A03_MULTI_PARTICLE_EMITTER_ENABLED, "证据不足 → 默认关");
        let stage = FxHitStage {
            mox: "oe080A03.mox".to_owned(),
            start: 0.0,
            fade_in: 0.01,
            hold: 0.1,
            fade_out: 1.0,
        };
        let atlas = We200HitAtlas {
            stage: stage.clone(),
            model: 29,
            frame_models: vec![29],
            frame_durations: Vec::new(),
            looped: false,
            particle_fade_in: 0.0,
            particle_hold: 0.9,
            particle_fade_out: 0.1,
            spec_note: String::new(),
            multi_particle: Some(HitParticleEmitter {
                emitter: fmt_x::MoxParticleEmitterSpec {
                    kind: 0,
                    particle_template: 0,
                    interval: 0.001,
                    frame: String::new(),
                    radius_random: 0.0,
                    radius_base: 1.0,
                    euler_random_deg: [360.0, 360.0],
                    translation_jitter: [0.0, 0.0, -100.0],
                    secondary_length_random: 200.0,
                    secondary_length_base: 0.0,
                    secondary_random_deg: [360.0, 360.0],
                    local_space: false,
                },
                particle: fmt_x::MoxParticleSpec {
                    kind: 0,
                    animation: 0,
                    fade_in: 0.0,
                    hold: 0.9,
                    hold_jitter: 0.0,
                    fade_out: 0.1,
                    fade_out_jitter: 0.0,
                    scale_jitter: [0.0; 3],
                    scale_speed: [0.0; 3],
                    speed_base: 100.0,
                    speed_random: 0.0,
                    spin_base: -9.0,
                    spin_random: 0.0,
                    angle_base_deg: [0.0; 3],
                    angle_random_deg: [0.0; 3],
                },
            }),
        };
        let slots = vec![FxHitSlot { stage, model: None, base_scale: 1.0, motion: false }];
        let at = [0.0, 0.0, 0.0];
        let dir = [1.0, 0.0, 0.0];
        let up = [0.0, 1.0, 0.0];
        let cf = [0.0, 0.0, 1.0];
        // 关：age 0.5 只有 1 个单 billboard（旧近似逐位路径）。
        let off = we200_hit_plan(at, dir, up, 0.5, &slots, Some(&atlas), cf);
        assert_eq!(off.len(), 1, "默认关 = 单 billboard：{}", off.len());
        // 开：age 0.5 已发射 birth=0.001..0.500 共 500 个，全部存活（寿命 1.0）。
        let on = we200_hit_plan_with_emitter(at, dir, up, 0.5, &slots, Some(&atlas), cf, true, 42);
        assert_eq!(on.len(), 500, "interval 0.001 → age 0.5 存活 500：{}", on.len());
        assert!(on.iter().all(|d| d.model == 29 && d.tint > 0.0));
        // 确定性：同种子同 age 逐位一致；不同种子分布不同。
        let on2 = we200_hit_plan_with_emitter(at, dir, up, 0.5, &slots, Some(&atlas), cf, true, 42);
        assert_eq!(on, on2);
        let other = we200_hit_plan_with_emitter(at, dir, up, 0.5, &slots, Some(&atlas), cf, true, 43);
        assert_ne!(on, other);
        // age 1.05：外层仍在（total 1.11），单 billboard 内层已死（关时为空），
        // 多粒子靠后续发射存活：birth>0.05 且 ≤1.05 → 约 1000 个（浮点边界容差）。
        assert!(we200_hit_plan(at, dir, up, 1.05, &slots, Some(&atlas), cf).is_empty());
        let late = we200_hit_plan_with_emitter(at, dir, up, 1.05, &slots, Some(&atlas), cf, true, 42);
        assert!((990..=1010).contains(&late.len()), "age 1.05 存活约 1000：{}", late.len());
        // 过期/非法 → 空。
        assert!(we200_hit_plan_with_emitter(at, dir, up, 1.11, &slots, Some(&atlas), cf, true, 42).is_empty());
        assert!(we200_hit_plan_with_emitter(at, dir, up, f32::NAN, &slots, Some(&atlas), cf, true, 42).is_empty());
    }

    #[test]
    fn we200_draw_layer_is_additive_only_and_empty_inputs_keep_old_plan_bit_identical() {
        let assets = Assets::open_default().expect("真实资产");
        let r = SlgReal3d::load(&assets, 0x0111, false).expect("加载");
        // 无任何输入：旧规划入口/完整入口都空；plan_we200_draws 空 → 不改变旧 draw。
        assert!(r.plan_effect_draws(&[]).is_empty());
        assert!(r.plan_effect_draws_with_kills(&[], &[]).is_empty());
        assert!(r.plan_effect_draws_full(&[], &[], &[]).is_empty());
        assert!(r.plan_we200_draws(&[], [0.0, 0.0, 1.0]).is_empty());
        // 仅 WE200 输入：只产出 WE200 模型（26..29），与 0x1002 的 plan 相同 base（空）。
        let base = r.plan_effect_draws_with_kills(&[], &[]);
        let mz = We200FxState {
            kind: We200FxKind::Muzzle,
            at: [1.0, 2.0, 3.0],
            dir: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
            age: 0.033,
            seq: 0,
            barrel: 0,
            shot_id: 1,
            born_frame: 1579,
        };
        let hit = We200FxState {
            kind: We200FxKind::Hit,
            at: [10.0, 20.0, 30.0],
            dir: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            age: 0.15,
            seq: 0,
            barrel: 0,
            shot_id: 1,
            born_frame: 1678,
        };
        let only_m = r.plan_effect_draws_full(&[], &[], std::slice::from_ref(&mz));
        assert_eq!(only_m.len(), 1);
        assert_eq!(only_m[0].model, 26);
        let only_h = r.plan_effect_draws_full(&[], &[], std::slice::from_ref(&hit));
        assert_eq!(only_h.len(), 3, "age 0.15 → A01+A02+A03");
        assert_eq!(only_h.iter().map(|d| d.model).collect::<Vec<_>>(), vec![27, 28, 29]);
        let both = r.plan_effect_draws_full(&[], &[], &[mz.clone(), hit.clone()]);
        assert_eq!(both.len(), 4);
        assert!(base.is_empty());
        // 过期输入（age≥寿命）→ 0（与空输入等价）。
        let mut old = hit.clone();
        old.age = 1.11;
        assert!(r.plan_we200_draws(&[old], [0.0, 0.0, 1.0]).is_empty());
        let mut oldm = mz.clone();
        oldm.age = 0.1;
        assert!(r.plan_we200_draws(&[oldm], [0.0, 0.0, 1.0]).is_empty());
    }

    // =========================================================================
    // docs/238：WE202 槽3 真实弹体 `oe403A.mox`（真实 3D 网格，不是 billboard/合成几何）
    // =========================================================================

    /// docs/238：只读核验 `oe403A.mox` 的真实结构并走真实 loader：
    /// * 默认/旧路线 loader 不加载弹体 → `fx_models` 仍 31 个、旧下标 0..30 逐项不变；
    /// * debug m2heavy loader 追加 `fx_models[31]`：`[Mesh] #0..#3` 是同一模型的 LOD0..3（docs/181
    ///   §2.1），只画 LOD0=`oe403A_0.x` → 2 part / 672 展开顶点 / 224 三角；真实 BMP 贴图
    ///   `oe403U00.bmp` 128²（alpha=255）；LOD1/2（oe403A_1/2.x）存在但不叠加、_3.x 为 16B 空头；
    /// * 骨架 `oe403A_frame.x`（oe403 z=+9.9）已应用到几何：真实尺度 x/y∈[−3,3]、z∈[−5.8185,25.050]；
    /// * 材质 = 普通不透明受光（additive=false、lighting=true），不是发光加法团。
    #[test]
    fn we202_missile_model_is_real_oe403a_mesh_at_real_scale() {
        let assets = Assets::open_default().expect("Assets::open_default");
        // 默认/旧路线（含 m2approach/m2gunfight）：load(..., false) → 不加载弹体。
        let old = SlgReal3d::load(&assets, 0x0111, false).expect("旧路线真实 3D 加载");
        assert_eq!(old.fx_models.len(), 40 + old.fx_mu101_destroy_atlas.as_ref().map_or(0, |a| a.frame_models.len()), "旧路线 fx_models = 40 + oe338A01 帧数（不含弹体）");
        assert_eq!(old.we202_missile_model_index(), None, "旧路线不启用真实弹体");
        // debug m2heavy loader 的加载顺序：既有 31 → **真实弹体（下标 31）** → docs/245 WE670 10。
        // 所以弹体下标恒 31（旧 0..30 不动），WE670 被挤到 32..41。
        let r = SlgReal3d::load_with_missile(&assets, 0x0111, false, true).expect("heavy 真实 3D 加载");
        assert_eq!(r.fx_models.len(), 41 + r.fx_mu101_destroy_atlas.as_ref().map_or(0, |a| a.frame_models.len()), "既有 31 + 真实弹体 1 + WE670 9 + oe338A01 帧数");
        assert_eq!(
            r.we202_missile_model_index(),
            Some(31),
            "真实弹体 `oe403A.mox` 恒为下标 31（加载顺序在 WE670 之前；旧 0..30 不变）"
        );
        for i in 0..31 {
            let (a, b) = (&old.fx_models[i], &r.fx_models[i]);
            assert_eq!(a.parts.len(), b.parts.len(), "旧 fx_models[{i}] part 数不变");
            assert_eq!(
                a.parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                b.parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
                "旧 fx_models[{i}] 展开顶点数不变"
            );
            assert_eq!(
                a.parts.iter().map(|p| p.indices.len()).sum::<usize>(),
                b.parts.iter().map(|p| p.indices.len()).sum::<usize>(),
                "旧 fx_models[{i}] 索引数不变"
            );
            assert_eq!(
                a.motion.is_some(),
                b.motion.is_some(),
                "旧 fx_models[{i}] motion 是否绑定不变"
            );
        }
        // 真实 mox 结构（经 fmt_x::parse_mox，只读解析器未改动）。
        let mox_bytes = assets.read_path(WE202_MISSILE_MOX).expect("读 oe403A.mox");
        let mox = fmt_x::parse_mox(&mox_bytes).expect("parse_mox oe403A.mox");
        assert_eq!(
            mox.mesh_names,
            vec!["oe403A_0.x", "oe403A_1.x", "oe403A_2.x", "oe403A_3.x"],
            "[Mesh] Num=4：oe403A_0..3.x（docs/236 §7.3）"
        );
        assert_eq!(mox.frame_name.as_deref(), Some("oe403A_frame.x"));
        assert_eq!(mox.motion_count, 0, "oe403A.mox [Motion] Num=0 → 无 motion，静态首帧真实网格");
        assert_eq!(mox.description.light, 1, "[Description] Light=1");
        // LOD1/2 真实存在（只读核验；不叠加绘制）：各自含同款 96 顶点基础件 + 更少细节件。
        let assets_dir_probe = |name: &str| -> fmt_x::XStaticMesh {
            let fb = assets.read_path("oe403A_frame.x").expect("oe403A_frame.x");
            fmt_x::load_static_x_with_skeleton(&assets.read_path(name).expect(name), &fb).expect(name)
        };
        let lod1 = assets_dir_probe("oe403A_1.x");
        let lod2 = assets_dir_probe("oe403A_2.x");
        assert_eq!((lod1.parts.len(), lod2.parts.len()), (2, 2), "LOD1/2 各 2 part（不叠加）");
        assert_eq!(
            (lod1.summary.triangle_count, lod2.summary.triangle_count),
            (144, 70),
            "LOD1=144 三角 / LOD2=70 三角（只读核验）"
        );
        let lod3 = assets_dir_probe("oe403A_3.x");
        assert_eq!(lod3.parts.len(), 0, "LOD3=oe403A_3.x 16B 空 xof 头 → 0 part");
        let m = &r.fx_models[31];
        assert!(m.motion.is_none());
        assert_eq!(m.skeleton.as_deref(), Some("oe403A_frame.x"), "真实骨架已用于摆放");
        assert_eq!(m.parts.len(), 2, "只画 LOD0 oe403A_0.x 的 2 个 part（LOD1/2 不叠加）");
        let verts: usize = m.parts.iter().map(|p| p.vertices.len()).sum();
        let tris: usize = m.parts.iter().map(|p| p.indices.len() / 3).sum();
        assert_eq!(verts, 672, "LOD0 展开顶点 = 96 + 576");
        assert_eq!(tris, 224, "LOD0 三角 = 32 + 192");
        let mut keys: Vec<&str> = m.parts.iter().filter_map(|p| p.texture_key.as_deref()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys, vec!["oe403u00.bmp"]);
        assert!(m.parts.iter().all(|p| p.texture_key.is_some()), "LOD0 两个 part 都绑定真实贴图");
        assert!(
            m.parts.iter().all(|p| !p.material.additive),
            "真实弹体走普通不透明管线（additive=false），不得用加法混合把实体变发光团"
        );
        assert!(m.parts.iter().all(|p| p.material.lighting), "Light=1 → 受光");
        // 真实 BMP：24bpp → RGBA8，alpha 恒 255；LOD0 贴图尺寸 128²。
        for (key, dim) in [("oe403u00.bmp", 128u32)] {
            let surf = r.textures.get(key).unwrap_or_else(|| panic!("缺真实贴图 {key}"));
            assert_eq!((surf.width, surf.height), (dim, dim), "{key} 真实尺寸");
            assert_eq!(surf.pixels.len(), (dim * dim * 4) as usize);
            assert!(
                surf.pixels.chunks_exact(4).all(|p| p[3] == 255),
                "{key} 是 24bpp BMP → alpha 恒 255（普通不透明）"
            );
        }
        // 真实尺度与朝向约定：+Z 为弹头方向；骨架 oe403 的 z=+9.9 已应用。
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for p in &m.parts {
            for v in &p.vertices {
                for k in 0..3 {
                    mn[k] = mn[k].min(v.position[k]);
                    mx[k] = mx[k].max(v.position[k]);
                }
            }
        }
        for (k, want) in [(-3.0f32, 3.0f32), (-3.0, 3.0), (-5.8185, 25.050)]
            .into_iter()
            .enumerate()
        {
            assert!((mn[k] - want.0).abs() < 0.02, "bbox min[{k}]={} ≈ {}", mn[k], want.0);
            assert!((mx[k] - want.1).abs() < 0.02, "bbox max[{k}]={} ≈ {}", mx[k], want.1);
        }
        assert!(
            ((mn[2] + mx[2]) * 0.5 - WE202_MISSILE_CENTER_AHEAD).abs() < 0.005,
            "WE202_MISSILE_CENTER_AHEAD 与真实 LOD0 几何 z 中点一致：{} vs {}",
            (mn[2] + mx[2]) * 0.5,
            WE202_MISSILE_CENTER_AHEAD
        );
        assert_eq!(WE202_MISSILE_SCALE, 1.0, "真实尺度 1.0，不为好看放大世界尺度");
    }

    /// docs/238：弹体世界矩阵 = 真实 `We202Missile.pos` + `dir`（局部 +Z→速度方向，局部 +Y→
    /// 世界 Y 在垂直 dir 平面的分量）；真实尺度（基向量长度 1）；退化/NaN 方向不产生 NaN；
    /// 绘制计划支持多枚活动导弹、非法输入跳过、模型下标指向真实弹体、tint=1 不发光。
    #[test]
    fn we202_missile_pose_follows_pos_dir_and_supports_multiple() {
        let pos = [100.0f32, -20.0, 300.0];
        let dir = norm3([0.3, 0.1, -0.9]);
        let w = we202_missile_world(pos, dir);
        let o = w.transform_point([0.0, 0.0, 0.0]);
        for k in 0..3 {
            assert!((o[k] - pos[k]).abs() < 1e-4, "局部原点 = 真实 pos[{k}]");
        }
        let oz = w.transform_point([0.0, 0.0, 1.0]);
        let zd = norm3([oz[0] - o[0], oz[1] - o[1], oz[2] - o[2]]);
        assert!(dot3(zd, dir) > 0.99999, "局部 +Z → 真实速度 dir（点积 {}）", dot3(zd, dir));
        let oy = w.transform_point([0.0, 1.0, 0.0]);
        let yd = norm3([oy[0] - o[0], oy[1] - o[1], oy[2] - o[2]]);
        assert!(yd[1] > 0.9, "up 以世界 Y 为稳定参考：{yd:?}");
        assert!(dot3(yd, dir).abs() < 1e-4, "up 与 dir 正交");
        // 真实尺度 1.0：三个基向量长度都是 1（未放大弹体）。
        for ax in [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            let t = w.transform_dir(ax);
            assert!((len3(t) - 1.0).abs() < 1e-5, "基向量长度 = 1（真实尺度）：{:?} → {}", ax, len3(t));
        }
        // 真实弹体长度沿 +Z（LOD0）：尾部 z=−5.8185 → 鼻端 z=+25.050（从 pos 沿 dir 前伸）。
        let nose = w.transform_point([0.0, 0.0, 25.050]);
        let tail = w.transform_point([0.0, 0.0, -5.8185]);
        let along = dot3([nose[0] - tail[0], nose[1] - tail[1], nose[2] - tail[2]], dir);
        assert!((along - 30.8685).abs() < 0.01, "真实弹体长度 30.87 世界单位（未缩放）：{along}");
        assert!(dot3([nose[0] - pos[0], nose[1] - pos[1], nose[2] - pos[2]], dir) > 0.0, "鼻端在 pos 前方");
        // 退化方向（垂直飞行 / 零向量 / NaN）不得产生 NaN。
        for d in [[0.0f32, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0]] {
            let wd = we202_missile_world(pos, d);
            assert!(
                wd.rows.iter().flatten().all(|x| x.is_finite()),
                "退化 dir {d:?} → 世界矩阵必须有限：{:?}",
                wd.rows
            );
            let o = wd.transform_point([0.0, 0.0, 0.0]);
            for k in 0..3 {
                assert!((o[k] - pos[k]).abs() < 1e-3, "退化方向仍锚定真实 pos[{k}]");
            }
        }
        // 多枚活动导弹：每枚 1 条 draw，世界矩阵各自 = 真实 pos/dir（不是 muzzle 静态、不共用）。
        let states = vec![
            We202MissileState {
                shot_id: 7,
                pos: [10.0, 20.0, 30.0],
                dir: [0.0, 0.0, 1.0],
                speed: 250.0,
                age: 0.0,
                born_frame: 100,
            },
            We202MissileState {
                shot_id: 8,
                pos: [-40.0, 5.0, 12.5],
                dir: [1.0, 0.0, 0.0],
                speed: 420.0,
                age: 0.7,
                born_frame: 150,
            },
        ];
        let plan = we202_missile_plan(31, &states);
        assert_eq!(plan.len(), 2, "两枚活动导弹 → 2 条弹体 draw");
        for (d, st) in plan.iter().zip(&states) {
            assert_eq!(d.model, 31, "模型下标 = fx_models[31] oe403A.mox");
            assert_eq!(d.motion_t, None);
            assert_eq!(d.tint, 1.0, "亮度乘子 1.0（不发光）");
            let o = d.world.transform_point([0.0, 0.0, 0.0]);
            for k in 0..3 {
                assert!((o[k] - st.pos[k]).abs() < 1e-4, "shot#{} 世界原点 = 真实 pos", st.shot_id);
            }
            let z = d.world.transform_dir([0.0, 0.0, 1.0]);
            assert!(dot3(norm3(z), norm3(st.dir)) > 0.99999, "shot#{} +Z → 真实 dir", st.shot_id);
        }
        assert_ne!(plan[0].world.rows, plan[1].world.rows, "不同导弹位置/朝向各自独立");
        assert!(we202_missile_plan(31, &[]).is_empty(), "无活动导弹 → 0 draw（命中/到期/阵亡后）");
        let bad = [We202MissileState { pos: [f32::NAN, 0.0, 0.0], ..states[0].clone() }];
        assert!(we202_missile_plan(31, &bad).is_empty(), "非法位置跳过（不崩、不画错点）");
    }

    /// oe338A01 帧序列：`model_at_age` 按真实 `[Anim_0]` 时长逐帧推进（帧时钟从
    /// `stage.start` 起算）、非循环播完夹末帧、循环取模、单帧恒帧 0；且击毁形态
    /// （槽 model = atlas 帧 0）经 `we670_hit_plan` 后定向+billboard 两处都换当前帧。
    /// 纯逻辑，不依赖真实资产。
    #[test]
    fn atlas_sequence_model_at_age_and_destroy_plan_swaps_both_draws() {
        let stage = FxHitStage {
            mox: "oe338A01.mox".to_owned(),
            start: 0.1,
            fade_in: 0.0,
            hold: 0.0,
            fade_out: 1.0,
        };
        let atlas = We200HitAtlas {
            stage: stage.clone(),
            model: 40,
            frame_models: vec![40, 41, 42],
            frame_durations: vec![0.2, 0.3, 0.5],
            looped: false,
            particle_fade_in: 0.0,
            particle_hold: 1.0,
            particle_fade_out: 0.0,
            spec_note: String::new(),
            multi_particle: None,
        };
        assert_eq!(atlas.model_at_age(0.0), 40, "start 前夹帧 0");
        assert_eq!(atlas.model_at_age(0.29), 40);
        assert_eq!(atlas.model_at_age(0.31), 41, "0.1+0.2 后进帧 1");
        assert_eq!(atlas.model_at_age(0.61), 42);
        assert_eq!(atlas.model_at_age(5.0), 42, "非循环播完夹末帧，不先于表寿命消失");
        assert_eq!(atlas.model_at_age(f32::NAN), 40, "非法年龄回退帧 0");
        let looped = We200HitAtlas { looped: true, ..atlas.clone() };
        assert_eq!(looped.model_at_age(1.15), 40, "循环取模回帧 0");
        let single = We200HitAtlas {
            frame_models: vec![40],
            frame_durations: Vec::new(),
            ..atlas.clone()
        };
        assert_eq!(single.model_at_age(0.9), 40, "单帧近似恒帧 0");

        let slots = vec![FxHitSlot { stage, model: Some(40), base_scale: 1.0, motion: false }];
        let plan = we670_hit_plan(
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0],
            0.61,
            &slots,
            Some(&atlas),
            [0.0, 0.0, 1.0],
        );
        assert_eq!(plan.len(), 2, "击毁双绘制保留（定向+billboard）");
        assert!(
            plan.iter().all(|d| d.model == 42),
            "两处都换当前帧 42：{:?}",
            plan.iter().map(|d| d.model).collect::<Vec<_>>()
        );
    }

    /// docs/238：06 跟拍机位纯几何验收（无 GPU）：用真实 `oe403A.mox` 顶点（骨架已烘焙）× 真实
    /// 弹体姿态（`we202_missile_world`）→ 投影到与 Renderer 相同的 view·proj（640×480 / FOV 30°）：
    /// 全部 672 个 LOD0 顶点都在 near 之外、NDC 内、640×480 的 HUD 顶栏 58..174 与底栏 425..480 之间
    /// （y∈[174,425]）；真实尺度下弹身投影宽度 ≥180 px（清晰可见，不靠放大）。
    #[test]
    fn we202_missile_follow_camera_frames_real_hull_inside_hud_safe_band() {
        let assets = Assets::open_default().expect("Assets::open_default");
        let mut r =
            SlgReal3d::load_with_missile(&assets, 0x0111, false, true).expect("heavy 真实 3D 加载");
        let model = r.we202_missile_model_index().expect("弹体模型下标");
        let pos = [-5200.0f32, 430.0, 1800.0];
        let dir = norm3([-0.46f32, 0.03, -0.89]);
        let (eye, look, dist) = r
            .debug_frame_m2we202_missile_closeup(
                pos,
                dir,
                [0.0, 1.0, 0.0],
                WE202_MISSILE_CENTER_AHEAD,
                40.0,
                95.0,
                22.0,
                0.0558,
            )
            .expect("跟拍机位应可建立");
        assert!(eye.iter().all(|x| x.is_finite()) && look.iter().all(|x| x.is_finite()));
        // 机位已写入 cam1/cam2（下一 tick 标准机位会重新覆盖 → 仅该窗口生效）。
        assert!((r.cam1.dist - dist).abs() < 1e-3);
        assert!((r.cam2.dist - dist).abs() < 1e-3);
        assert!(dist > 80.0 && dist < 140.0, "真实尺度弹体眼距 ≈106：{dist}");
        // 眼位 = 中点 − dir·40 + right·95 + up·22（不改弹体位置；仅相机）。
        let center = [
            pos[0] + dir[0] * WE202_MISSILE_CENTER_AHEAD,
            pos[1] + dir[1] * WE202_MISSILE_CENTER_AHEAD,
            pos[2] + dir[2] * WE202_MISSILE_CENTER_AHEAD,
        ];
        let right = norm3(cross3([0.0, 1.0, 0.0], dir));
        let want_eye = [
            center[0] - dir[0] * 40.0 + right[0] * 95.0,
            center[1] - dir[1] * 40.0 + right[1] * 95.0 + 22.0,
            center[2] - dir[2] * 40.0 + right[2] * 95.0,
        ];
        for k in 0..3 {
            assert!((eye[k] - want_eye[k]).abs() < 1e-3, "eye[{k}] 公式");
        }
        // 投影真实弹体全部顶点（世界 = 真实 pos/dir × 真实网格顶点）。
        let world = we202_missile_world(pos, dir);
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut max_depth = 0.0f32;
        let mut min_depth = f32::INFINITY;
        let mut n = 0usize;
        for p in &r.fx_models[model].parts {
            for v in &p.vertices {
                let wp = world.transform_point(v.position);
                let pr = project_world_point(&r.camera, wp, (640, 480))
                    .unwrap_or_else(|| panic!("真实弹体顶点 {wp:?} 必须在相机前方"));
                assert!(pr.depth > r.near, "顶点在 near={} 之外（depth={}）", r.near, pr.depth);
                assert!(pr.ndc_z >= 0.0 && pr.ndc_z <= 1.0, "ndc_z ∈ [0,1]：{}", pr.ndc_z);
                assert!(pr.ndc_x.abs() <= 1.0 && pr.ndc_y.abs() <= 1.0, "顶点在屏幕内：{} {}", pr.ndc_x, pr.ndc_y);
                min_x = min_x.min(pr.screen_x);
                max_x = max_x.max(pr.screen_x);
                min_y = min_y.min(pr.screen_y);
                max_y = max_y.max(pr.screen_y);
                min_depth = min_depth.min(pr.depth);
                max_depth = max_depth.max(pr.depth);
                n += 1;
            }
        }
        assert_eq!(n, 672, "投影 LOD0 全部展开顶点");
        println!(
            "[we202-missile-camera-test] dist={dist:.2} eye=({:.2},{:.2},{:.2}) look=({:.2},{:.2},{:.2}) depth∈[{min_depth:.1},{max_depth:.1}] screen x∈[{min_x:.1},{max_x:.1}] y∈[{min_y:.1},{max_y:.1}]",
            eye[0], eye[1], eye[2], look[0], look[1], look[2]
        );
        let w_px = max_x - min_x;
        let h_px = max_y - min_y;
        assert!(w_px >= 180.0, "真实尺度弹身投影宽 {w_px:.1}px ≥180（清晰可见）");
        assert!(w_px <= 560.0, "不撑爆画面：{w_px:.1}px");
        assert!(h_px >= 30.0, "弹体投影高 {h_px:.1}px ≥30（有厚度、不是一条线）");
        // HUD 安全区：顶栏 58..174、底栏 425..480（docs/237 横幅/底栏）；弹体全部顶点在 174..425 内。
        assert!(min_y >= 174.0, "弹体不得伸入 HUD 顶栏：min_y={min_y:.1}");
        assert!(max_y <= 425.0, "弹体不得伸入 HUD 底栏：max_y={max_y:.1}");
        let cy = (min_y + max_y) * 0.5;
        assert!(cy > 250.0 && cy < 340.0, "弹体在画面中心下方安全区（cy={cy:.1}）");
        // 垂直俯冲退化方向：机位仍有限（不 NaN）。
        let (eye2, look2, dist2) = r
            .debug_frame_m2we202_missile_closeup(
                pos,
                [0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0],
                WE202_MISSILE_CENTER_AHEAD,
                40.0,
                95.0,
                22.0,
                0.0558,
            )
            .expect("dir 与 up 平行时换参考轴仍可建立机位");
        assert!(eye2.iter().chain(look2.iter()).all(|x| x.is_finite()) && dist2.is_finite() && dist2 > 1.0);
        // 非法输入 → None（不改相机）。
        assert!(r
            .debug_frame_m2we202_missile_closeup(
                [f32::NAN, 0.0, 0.0],
                dir,
                [0.0, 1.0, 0.0],
                WE202_MISSILE_CENTER_AHEAD,
                40.0,
                95.0,
                22.0,
                0.0558
            )
            .is_none());
    }

}
