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

struct ModelCpu {
    parts: Vec<PartCpu>,
}

struct PartGpu {
    handle: MeshHandle,
    texture_key: Option<String>,
    material: Material3d,
}

struct ModelGpu {
    parts: Vec<PartGpu>,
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
// **本实现只做静态首帧近似**：取 `.mox [Mesh] #0` 的静态网格 + 静态贴图，经
// `fmt_x::load_static_x_effect`（占位全零 FrameTransformMatrix 按单位阵）→ `MeshDraw`，
// 用**加法混合 3D FX 管线**（`Material3d.additive`）绘制。未实现：`*_motion_0.x` 的
// 关键帧缩放/旋转、CEffect 的粒子发射器、A/B/C 变体与 `oe521A02..06` 的时序、随机旋转、
// 逐帧透明度、音效。沿光束重复同一真实网格、放大到可见尺度都是**展示近似**，不是原版数值。
const FX_BEAM_MOX: &str = "oe130A01.mox";
const FX_HIT_MOX: &str = "oe521A01.mox";
/// 一条活动光束从起点到当前头部的真实 `oe130A01` 网格实例数。
const FX_BEAM_TRAIL_COUNT: usize = 12;
/// 单个 `oe130A01` 的展示缩放：真实网格 21×21 世界单位，×6=126 世界单位。原版 motion 把
/// 它放大到 0.372×21≈7.8 世界单位（m2watch d≈2771.8 下不足 3px 不可见）；这是近似放大。
const FX_BEAM_TRAIL_SCALE: f32 = 6.0;
const FX_BEAM_HEAD_SCALE: f32 = 8.5;
/// 命中后 `oe521A01` 闪光存活秒数（近似；原版由 CEffect 表时序/动画控制）。
pub(super) const FX_HIT_LIFETIME: f32 = 0.6;
/// `oe521A01` 网格半边 320 世界单位；×0.55 基线（随时间 0.75→1.40 倍）也是近似展示尺度。
const FX_HIT_BASE_SCALE: f32 = 0.55;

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

/// CPU 侧一条待提交的 effect mesh draw（纯函数输出；单测直接断言）。
#[derive(Clone, Copy, Debug, PartialEq)]
struct FxDrawCpu {
    /// `fx_models` 下标（0=光束 `oe130A01`，1=命中 `oe521A01`，按加载顺序）。
    model: usize,
    /// 世界矩阵：统一缩放 + 平移到世界点（mesh 自带朝向；`oe130A01` 是 3 张交叉 quad）。
    world: Mat4,
    /// 加法亮度乘子（写进 `material.diffuse` RGB；0=不画）。
    tint: f32,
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

/// 一条飞行中的 0x1002 槽 → 真实 `oe130A01` 实例序列：
/// 起点→头部均匀排布 `FX_BEAM_TRAIL_COUNT` 个（越靠头越大越亮）+ 头部亮斑 + 枪口闪光。
/// 头部位置 = `beam_head_pos(start, end, progress)`。纯函数（不依赖 GPU/资产）。
fn beam_plan(
    start: [f32; 3],
    end: [f32; 3],
    progress: f32,
    beam_model: usize,
    slot: u8,
) -> Vec<FxDrawCpu> {
    let head = beam_head_pos(start, end, progress);
    let slot_scale = if slot == 0 { 1.0 } else { 0.86 };
    let mut out = Vec::with_capacity(FX_BEAM_TRAIL_COUNT + 2);
    for i in 0..FX_BEAM_TRAIL_COUNT {
        let t = (i + 1) as f32 / FX_BEAM_TRAIL_COUNT as f32;
        out.push(FxDrawCpu {
            model: beam_model,
            world: fx_model_at(lerp3(start, head, t), FX_BEAM_TRAIL_SCALE * slot_scale * (0.5 + 0.5 * t)),
            tint: 0.20 + 0.50 * t,
        });
    }
    out.push(FxDrawCpu {
        model: beam_model,
        world: fx_model_at(head, FX_BEAM_HEAD_SCALE * slot_scale),
        tint: 1.0,
    });
    out.push(FxDrawCpu {
        model: beam_model,
        world: fx_model_at(start, FX_BEAM_HEAD_SCALE * 0.8 * slot_scale),
        tint: 0.85,
    });
    out
}

/// 命中闪光计划：`age` 秒内画真实 `oe521A01`（随时间放大、变暗）+ 目标点 `oe130A01` 亮斑；
/// 过期（`age<0` / 非有限 / `>= FX_HIT_LIFETIME`）返回空。
fn hit_plan(at: [f32; 3], age: f32, beam_model: usize, hit_model: usize) -> Vec<FxDrawCpu> {
    if !age.is_finite() || age < 0.0 || age >= FX_HIT_LIFETIME {
        return Vec::new();
    }
    let k = (age / FX_HIT_LIFETIME).clamp(0.0, 1.0);
    let fade = (1.0 - k).powf(0.8);
    vec![
        FxDrawCpu {
            model: hit_model,
            world: fx_model_at(at, FX_HIT_BASE_SCALE * (0.75 + 0.65 * k)),
            tint: 0.95 * fade,
        },
        FxDrawCpu {
            model: beam_model,
            world: fx_model_at(at, FX_BEAM_HEAD_SCALE * 1.5 * (0.8 + 0.4 * k)),
            tint: 0.75 * fade,
        },
    ]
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
    /// M2 0x1002 真实 CEffect 静态网格（`oe130A01.mox` / `oe521A01.mox`；**不计入** `models`
    /// 的单位/小行星计数）。只有规则层 `beam_shots>0` 且有活动槽/未过期命中时才提交 draw。
    fx_models: Vec<ModelCpu>,
    /// `fx_models` 中的光束模型下标（`oe130A01`）。
    fx_beam: Option<usize>,
    /// `fx_models` 中的命中模型下标（`oe521A01`）。
    fx_hit: Option<usize>,
    fx_gpu_models: Vec<ModelGpu>,
    /// 最近一帧实际提交的 effect mesh draw 数（诊断用）。
    #[allow(dead_code)]
    fx_draws_last: usize,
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
fn frames_from_bytes(bytes: &[u8], name: &str) -> Result<HashMap<String, [f32; 16]>, String> {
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
    let xm = if effect {
        // 真实 CEffect `.x` 的 FrameTransformMatrix 可能是全零占位（见 fmt_x::load_static_x_effect）。
        fmt_x::load_static_x_effect(&x_bytes)
    } else {
        fmt_x::load_static_x(&x_bytes)
    }
    .map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?;
    let mut parts = Vec::new();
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
    }
    if parts.is_empty() {
        return Err(format!("{mox_name} 的 LOD0 {mesh_file} 没有可绘制 part"));
    }
    Ok(ModelCpu { parts })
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

    pub(super) fn load(assets: &Assets, payload: u16, cam2_debug: bool) -> Result<Self, String> {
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

        // ---- M2 0x1002 真实 CEffect 静态网格（oe130A01 光束 / oe521A01 命中）----
        // 独立于 `models`（不改变既有单位/小行星模型计数与绘制）；加载失败只记 warning，
        // 对应特效在 `draw_effects` 里自然为空，不影响默认 M1 画面。
        let mut fx_models: Vec<ModelCpu> = Vec::new();
        let mut fx_beam: Option<usize> = None;
        let mut fx_hit: Option<usize> = None;
        let mut fx_loaded: Vec<String> = Vec::new();
        for (mox_name, is_hit) in [(FX_BEAM_MOX, false), (FX_HIT_MOX, true)] {
            match load_model(assets, mox_name, &mut textures, &mut warnings, true) {
                Ok(m) => {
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
                    let i = fx_models.len();
                    fx_models.push(m);
                    if is_hit {
                        fx_hit = Some(i);
                    } else {
                        fx_beam = Some(i);
                    }
                    fx_loaded.push(format!(
                        "{mox_name}（{} part / {} 展开顶点 / {} 三角 / 贴图 {}）",
                        parts,
                        verts,
                        tris,
                        tex.join("+")
                    ));
                }
                Err(e) => warnings.push(format!(
                    "[M2 特效] {mox_name} 真实 CEffect 静态网格不可用，对应特效禁用：{e}"
                )),
            }
        }
        let fx_note = if fx_loaded.is_empty() {
            "M2 0x1002 CEffect 静态特效未启用（资产缺失/解析失败，见 warning）".to_owned()
        } else {
            format!(
                "M2 0x1002 CEffect 静态首帧近似（真实资产 {}；3D 加法混合；未实现原版 CEffect 关键帧/旋转/粒子/混合/音效，沿光束重复同一真实网格且展示尺度经放大，非 1:1）",
                fx_loaded.join(" + ")
            )
        };

        let unit_instances = instances.iter().filter(|i| !i.is_background).count();
        let draws = models.iter().map(|m| m.parts.len()).sum::<usize>();
        let info = format!(
            "真实 3D 已接：单位实例 {}（AW {} + EF {}），背景小行星 {} 实例（{} 组，aa 帧矩阵，未含随机缩放/公转），模型 {}，draws {}，展开顶点 {}，三角 {}；相机={}（eye=[{:.2},{:.2},{:.2}] target=[{:.2},{:.2},{:.2}] up=[{:.2},{:.2},{:.2}]，fovY={}° near={} far={}）；灯光方向=Light 帧世界矩阵第3行（L1=[{:.4},{:.4},{:.4}] L2=[{:.4},{:.4},{:.4}]）；{}；{}；M1 规则与占位 HUD 仍在（非 1:1）",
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
            fx_hit,
            fx_gpu_models: Vec::new(),
            fx_draws_last: 0,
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

    /// 仅 `--cam-script m2watch`（debug-tools）：为真机观察 0x1002 两槽命中，把 3D 的 MU101 实例
    /// 挪到 MU201 实例旁 `gap` 处（世界 +X），再把 **cam1 与 cam2 都**调到能同时容纳两舰的
    /// 观测机位并 `rebuild_camera`（不翻 `cam2_active`，不碰正式默认相机初值）。
    ///
    /// 为什么还要挪 3D 实例：`SlgScene::debug_beam_test()` 只改 `M1Unit.pos`（单位记录 `#105` 兜底矩阵
    /// 的平移：MU201=(-14000,-1500,-17800)），而 `SlgReal3d` 的实例来自 au 帧
    /// （0x0111：MU101=GA002@(2800,600,-6800)、MU201=ENEMY01@(-11300,600,6000)）——两套坐标不同；
    /// 只调相机在真实屏幕上同时看不到两舰。此处只动 debug 的 3D 实例平移，不改规则/伤害。
    ///
    /// 机位：yaw=0（世界 +X 落在屏幕水平方向 → 两舰左右并排）、pitch=-16°（与 mp01_1_1 cam1 首帧
    /// 相同）、target=两舰包围盒并集中心；距离按实际模型顶点包围盒 + fovY/aspect 求能放下两舰的
    /// 最小距离，再留 NDC 边距 `M2WATCH_NDC_MARGIN`。返回 `None` = 实例缺失/包围盒非法。
    #[cfg(feature = "debug-tools")]
    pub(super) fn debug_frame_m2watch(
        &mut self,
        watcher_id: &str,
        target_id: &str,
        gap: f32,
    ) -> Option<M2WatchView> {
        const LOGICAL: (u32, u32) = (640, 480);
        const PITCH_DEG: f32 = -16.0;
        const M2WATCH_NDC_MARGIN: f32 = 0.86;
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
        let yaw = 0.0f32;
        let pitch = PITCH_DEG.to_radians();
        let forward = forward_from_ypr(yaw, pitch);
        let right = norm3(cross3([0.0, 1.0, 0.0], forward));
        let up = cross3(forward, right);
        let tan_y = (self.fov_y_rad * 0.5).tan();
        let tan_x = tan_y * (LOGICAL.0 as f32 / LOGICAL.1 as f32);
        if !(tan_y.is_finite() && tan_y > 0.0) {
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
        // 深度 = d + rz（eye = target − d·forward）；要求 |r| ≤ margin·tan·(d + rz)
        // → d ≥ |r| / (margin·tan) − rz。取 8 个角的最大值。
        let mut dist = 0.0f32;
        for c in corners {
            let d = [c[0] - target[0], c[1] - target[1], c[2] - target[2]];
            let rx = dot3(d, right).abs();
            let ry = dot3(d, up).abs();
            let rz = dot3(d, forward);
            dist = dist.max(rx / (M2WATCH_NDC_MARGIN * tan_x) - rz);
            dist = dist.max(ry / (M2WATCH_NDC_MARGIN * tan_y) - rz);
        }
        let max_dist = self.cam1.max.min(self.cam2.max);
        if !dist.is_finite() || dist <= 0.0 {
            return None;
        }
        dist = dist.clamp((self.near * 4.0).min(max_dist), max_dist);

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
    pub(super) fn draw(&mut self, renderer: &mut Renderer, alive: &HashSet<String>) -> Result<(), String> {
        if !self.uploaded {
            self.upload(renderer)?;
        }
        renderer.set_camera3d(self.camera);
        renderer.set_lights3d(&self.lights);
        for inst in &self.instances {
            if !inst.is_background && !alive.contains(&inst.unit_id) {
                continue;
            }
            for part in &self.gpu_models[inst.model].parts {
                let texture = part.texture_key.as_ref().and_then(|k| self.gpu_textures.get(k).copied());
                renderer.draw_mesh3d(MeshDraw {
                    mesh: part.handle,
                    texture,
                    model: inst.world,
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

    /// 把 [`BeamFxState`] 变成 effect mesh draw 列表（纯 CPU；不依赖 GPU）。
    fn plan_effect_draws(&self, fx: &[BeamFxState]) -> Vec<FxDrawCpu> {
        let mut out = Vec::new();
        let (Some(beam_model), Some(hit_model)) = (self.fx_beam, self.fx_hit) else {
            return out;
        };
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
                    out.extend(beam_plan(start, end, p, beam_model, slot));
                }
                if let Some(age) = hit_age {
                    out.extend(hit_plan(end, age, beam_model, hit_model));
                }
            }
        }
        out
    }

    /// 提交真实 CEffect 静态网格的 **3D 加法混合** draw（`oe130A01` 光束 / `oe521A01` 命中）。
    ///
    /// 必须在 `draw`（懒上传 + `set_camera3d`）之后、`end_frame` 之前调用。默认 M1 局
    /// （规则层 `beam_shots==0`）`fx` 为空 → **不提交任何 draw**（默认截图不变）。
    /// 返回本帧实际提交的 mesh draw 数（每个 part 计 1）。
    pub(super) fn draw_effects(&mut self, renderer: &mut Renderer, fx: &[BeamFxState]) -> usize {
        let plan = if fx.is_empty() || !self.uploaded {
            Vec::new()
        } else {
            let p = self.plan_effect_draws(fx);
            if p.is_empty() {
                Vec::new()
            } else {
                // 只有真正要画时才设置相机/灯光（保持无特效帧与原路径完全一致）。
                renderer.set_camera3d(self.camera);
                renderer.set_lights3d(&self.lights);
                p
            }
        };
        let mut drawn = 0usize;
        for d in &plan {
            let Some(model) = self.fx_gpu_models.get(d.model) else {
                continue;
            };
            let tint = d.tint.clamp(0.0, 2.0);
            for part in &model.parts {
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
                renderer.draw_mesh3d(MeshDraw {
                    mesh: part.handle,
                    texture: Some(texture),
                    model: d.world,
                    material,
                });
                drawn += 1;
            }
        }
        self.fx_draws_last = drawn;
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
    Ok(ModelGpu { parts })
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

    /// `--cam-script m2watch`（docs/219）：3D MU101 挪到 3D MU201 旁 1500 后，机位同时容纳两舰，
    /// 两套相机都设同一机位、不切换 active；两舰中心分居屏幕左右、各自在画面内。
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

        // ② 相机：yaw=0（+X 水平）、pitch=-16°；active 仍是 cam1；cam2 也写入同一机位。
        let (yaw, pitch, dist, target) = r.camera_pose();
        assert_eq!(yaw, 0.0);
        assert!((pitch + 16f32.to_radians()).abs() < 1e-6, "pitch={pitch}");
        assert!(!r.camera_is_cam2(), "m2watch 不切换 active 相机");
        assert_eq!(target, view.target);
        assert!((dist - view.dist).abs() < 1e-4);
        assert!((r.cam2.yaw - view.yaw).abs() < 1e-6 && (r.cam2.pitch - view.pitch).abs() < 1e-6);
        assert!((r.cam2.dist - view.dist).abs() < 1e-4 && r.cam2.target == view.target);
        assert!((r.cam1.min - 100.0).abs() < 1e-6 && (r.cam2.min - 30000.0).abs() < 1e-6, "min 不改");
        // 两舰世界 AABB 8 个角都在 NDC 边距 0.86 内 → 完整在 640×480 画面内。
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
        let bw = view.screen_bounds[2] - view.screen_bounds[0];
        let bh = view.screen_bounds[3] - view.screen_bounds[1];
        assert!(bw > 400.0 && bw < 620.0, "两舰应占满大半屏宽且不出画：{bw}（{:?}）", view.screen_bounds);
        assert!(bh > 20.0, "两舰应有可见高度：{bh}");

        // ③ 两舰中心投影分居屏幕左右、都在画面内（MU201 左、MU101 右），且各自模型尺寸非零。
        let p201 = project_world_point(&r.camera, view.target_pos, (640, 480)).expect("MU201 投影");
        let p101 = project_world_point(&r.camera, view.watcher_after, (640, 480)).expect("MU101 投影");
        assert!(p201.screen_x < 320.0 && p101.screen_x > 320.0, "MU201 x={} MU101 x={}", p201.screen_x, p101.screen_x);
        assert!((p201.screen_y - 240.0).abs() < 1.0 && (p101.screen_y - 240.0).abs() < 1.0);
        assert!((p101.screen_x - p201.screen_x) > 350.0, "两舰水平间距应足够大：{}", p101.screen_x - p201.screen_x);
        // 单舰包围盒（MU101）在屏内且至少几十像素宽。
        let (a101min, a101max) = r.debug_instance_world_bounds(wi).unwrap();
        let (a201min, a201max) = r.debug_instance_world_bounds(ti).unwrap();
        eprintln!(
            "[m2watch] 机位 target={:?} yaw=0 pitch=-16° d={:.1}；NDC={:?} 屏幕包围盒={:?}；MU101 AABB={:?}..{:?}；MU201 AABB={:?}..{:?}",
            view.target, view.dist, view.ndc_bounds, view.screen_bounds, a101min, a101max, a201min, a201max
        );

        // ④ `--camera cam2`：active 仍是 cam2（不切回 cam1），也被设到同一观测机位。
        let mut r2 = SlgReal3d::load(&assets, 0x0111, true).expect("cam2 真实 3D 加载");
        assert!(r2.camera_is_cam2());
        let v2 = r2.debug_frame_m2watch("MU101", "MU201", 1500.0).expect("cam2 m2watch 机位");
        assert!(r2.camera_is_cam2(), "m2watch 不改 active 相机选择");
        let (y2, p2, d2, t2) = r2.camera_pose();
        assert!(y2.abs() < 1e-6 && (p2 - v2.pitch).abs() < 1e-6 && (d2 - v2.dist).abs() < 1e-4 && t2 == v2.target);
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
        let plan = beam_plan(s, e, 0.5, 0, 0);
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
        let launch = beam_plan(s, e, 0.0, 0, 0);
        assert!(launch.iter().all(|d| {
            let p = d.world.transform_point([0.0, 0.0, 0.0]);
            (p[0] - 1500.0).abs() < 1e-3 && (p[1] - 600.0).abs() < 1e-3
        }));
        // 槽 1 略小（0.86×），避免与槽 0 头部完全重叠时不可区分。
        let s1 = beam_plan(s, e, 0.5, 0, 1);
        assert_eq!(s1[FX_BEAM_TRAIL_COUNT].world.rows[0][0], FX_BEAM_HEAD_SCALE * 0.86);
    }

    #[test]
    fn hit_plan_fades_grows_and_expires_for_distant_route() {
        let at = [-11300.0, 600.0, 6000.0];
        let a0 = hit_plan(at, 0.0, 0, 1);
        assert_eq!(a0.len(), 2, "命中瞬间：真实 oe521A01 + 目标点 oe130A01 亮斑");
        assert_eq!(a0[0].model, 1, "主闪光 = oe521A01（fx_models[1]）");
        assert_eq!(a0[1].model, 0, "辅助亮斑 = oe130A01");
        assert_eq!(a0[0].world.transform_point([0.0, 0.0, 0.0]), at, "命中点 = 目标 3D 位置");
        let s0 = a0[0].world.rows[0][0];
        let mid = hit_plan(at, FX_HIT_LIFETIME * 0.5, 0, 1);
        assert_eq!(mid.len(), 2);
        assert!(mid[0].tint < a0[0].tint && mid[0].tint > 0.0, "tint 应随时间衰减");
        assert!(mid[0].world.rows[0][0] > s0, "命中闪光应随时间放大");
        assert!(mid[1].tint < a0[1].tint);
        // 寿命边界：恰好到 0.6s 过期；负数/NaN/∞ 不画。
        assert!(hit_plan(at, FX_HIT_LIFETIME, 0, 1).is_empty());
        assert!(hit_plan(at, FX_HIT_LIFETIME + 0.001, 0, 1).is_empty());
        assert!(hit_plan(at, -0.01, 0, 1).is_empty());
        assert!(hit_plan(at, f32::NAN, 0, 1).is_empty());
        assert!(hit_plan(at, f32::INFINITY, 0, 1).is_empty());
    }

    #[test]
    fn real_effect_assets_load_into_separate_fx_models_without_changing_unit_counts() {
        let r = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        // 既有单位/小行星计数不变（effects 不进 `models`）。
        assert_eq!(r.models.len(), 10);
        assert_eq!(r.draws, 23);
        assert_eq!(r.fx_models.len(), 2, "oe130A01 + oe521A01 应加载；warnings={:?}", r.warnings);
        let bi = r.fx_beam.expect("oe130A01 光束模型下标");
        let hi = r.fx_hit.expect("oe521A01 命中模型下标");
        assert!(bi != hi);
        let beam = &r.fx_models[bi];
        assert_eq!(beam.parts.len(), 1);
        assert_eq!(beam.parts[0].texture_key.as_deref(), Some("oe130u00.bmp"));
        assert_eq!(beam.parts[0].indices.len() / 3, 6, "3 张交叉 quad = 6 三角");
        assert_eq!(beam.parts[0].vertices.len(), 18);
        assert!(beam.parts[0].material.additive && !beam.parts[0].material.lighting, "加法、无 D3D 光照");
        let mut max_abs = 0.0f32;
        for v in &beam.parts[0].vertices {
            for x in v.position {
                max_abs = max_abs.max(x.abs());
            }
        }
        assert!((max_abs - 10.5).abs() < 1e-3, "网格应是真实 ±10.5 世界单位（占位帧矩阵被忽略），max={max_abs}");
        let surf = r.textures.get("oe130u00.bmp").expect("真实 oe130U00.bmp 已解码");
        assert_eq!((surf.width, surf.height), (128, 128));
        assert!(r.textures.contains_key("oe521u00.bmp"), "真实 oe521U00.bmp 已解码");
        let hit = &r.fx_models[hi];
        assert_eq!(hit.parts.iter().map(|p| p.indices.len() / 3).sum::<usize>(), 6, "oe521A01_0.x = 3 quad = 6 三角");
        assert!(hit.parts.iter().all(|p| p.material.additive && !p.material.lighting));
        assert!(r.info.contains("oe130A01.mox") && r.info.contains("oe521A01.mox"), "info 明示真实资源：{}", r.info);
        assert!(r.info.contains("静态首帧近似") && r.info.contains("非 1:1"), "info 明示近似边界");
        eprintln!("[fx] info: {}", r.info);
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
        let live = BeamFxState {
            attacker_id: "MU101".into(),
            target_id: "MU201".into(),
            slot0_progress: Some(0.5),
            slot1_progress: Some(0.0),
            slot0_hit_age: None,
            slot1_hit_age: None,
        };
        let plan = r.plan_effect_draws(&[live.clone()]);
        assert_eq!(plan.len(), 2 * (FX_BEAM_TRAIL_COUNT + 2), "槽 0 + 槽 1 各 14 个实例");
        // 槽 0 头部在世界 x = watcher_after.x + (target.x − watcher.x)·0.5 = target.x + 750。
        let head0 = plan[FX_BEAM_TRAIL_COUNT].world.transform_point([0.0, 0.0, 0.0]);
        assert!((head0[0] - (v.target_pos[0] + 750.0)).abs() < 1e-2, "head0={head0:?} target={:?}", v.target_pos);
        assert!((head0[1] - v.target_pos[1]).abs() < 1e-2 && (head0[2] - v.target_pos[2]).abs() < 1e-2);
        // 槽 0 命中：目标点出现 oe521A01（model=hi）命中闪光 + oe130A01 亮斑；位置 = 死前目标 3D 位置。
        let hit_flash = BeamFxState {
            attacker_id: "MU101".into(),
            target_id: "MU201".into(),
            slot0_progress: None,
            slot1_progress: Some(0.66),
            slot0_hit_age: Some(0.0),
            slot1_hit_age: None,
        };
        let plan2 = r.plan_effect_draws(&[hit_flash]);
        assert_eq!(plan2.len(), (FX_BEAM_TRAIL_COUNT + 2) + 2, "槽1 飞行 + 槽0 命中闪光");
        let hit_draw = plan2.iter().find(|d| d.model == r.fx_hit.unwrap()).expect("oe521A01 命中 draw");
        let hp = hit_draw.world.transform_point([0.0, 0.0, 0.0]);
        assert!((hp[0] - v.target_pos[0]).abs() < 1e-2 && (hp[1] - v.target_pos[1]).abs() < 1e-2 && (hp[2] - v.target_pos[2]).abs() < 1e-2);
        // 1404 默认（cam1 首帧、未移 3D 实例）也能规划：MU101 在 [2800,600,-6800]、MU201 在 [-11300,600,6000]。
        let d = SlgReal3d::load_default(0x0111).expect("mp01_1_1 真实 3D 加载");
        let default_plan = d.plan_effect_draws(&[live]);
        let dh = default_plan[FX_BEAM_TRAIL_COUNT].world.transform_point([0.0, 0.0, 0.0]);
        assert!((dh[0] - (-4250.0)).abs() < 1e-2, "默认 cam1 路径的进度插值头应在 start/end 中点：{dh:?}");
    }
}
