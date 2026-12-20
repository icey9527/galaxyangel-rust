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
    Camera3d, Light3d, Mat4, Material3d, MeshDraw, MeshHandle, MeshVertex, Renderer, TextureId,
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

fn read_frames(assets: &Assets, name: &str) -> Result<HashMap<String, [f32; 16]>, String> {
    let bytes = assets.read_path(name).map_err(|e| format!("读不到 {name}：{e}"))?;
    let file = fmt_x::parse_xof(&bytes).map_err(|e| format!("解析 {name} 失败：{e}"))?;
    let worlds = fmt_x::extract_frame_worlds(&file).map_err(|e| format!("提取 {name} 帧矩阵失败：{e}"))?;
    Ok(worlds
        .into_iter()
        .filter_map(|w| w.name.map(|n| (n.trim().to_ascii_uppercase(), w.matrix)))
        .collect())
}

fn load_model(
    assets: &Assets,
    mox_name: &str,
    textures: &mut HashMap<String, fmt_image::Surface>,
    warnings: &mut Vec<String>,
) -> Result<ModelCpu, String> {
    let mox_bytes = assets.read_path(mox_name).map_err(|e| format!("读不到 {mox_name}：{e}"))?;
    let mox = fmt_x::parse_mox(&mox_bytes).map_err(|e| format!("解析 {mox_name} 失败：{e}"))?;
    let mesh_file = mox
        .mesh_names
        .first()
        .ok_or_else(|| format!("{mox_name} 没有 [Mesh] 项"))?
        .clone();
    let x_bytes = assets.read_path(&mesh_file).map_err(|e| format!("读不到 {mesh_file}：{e}"))?;
    let xm = fmt_x::load_static_x(&x_bytes).map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?;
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
                lighting: mox.description.light != 0,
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
                match load_model(assets, &mox_name, &mut textures, &mut warnings) {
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
                match load_model(assets, &mox_name, &mut textures, &mut warnings) {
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

        let unit_instances = instances.iter().filter(|i| !i.is_background).count();
        let draws = models.iter().map(|m| m.parts.len()).sum::<usize>();
        let info = format!(
            "真实 3D 已接：单位实例 {}（AW {} + EF {}），背景小行星 {} 实例（{} 组，aa 帧矩阵，未含随机缩放/公转），模型 {}，draws {}，展开顶点 {}，三角 {}；相机={}（eye=[{:.2},{:.2},{:.2}] target=[{:.2},{:.2},{:.2}] up=[{:.2},{:.2},{:.2}]，fovY={}° near={} far={}）；灯光方向=Light 帧世界矩阵第3行（L1=[{:.4},{:.4},{:.4}] L2=[{:.4},{:.4},{:.4}]）；M1 规则与占位 HUD 仍在（非 1:1）",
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

    fn upload(&mut self, renderer: &mut Renderer) -> Result<(), String> {
        if self.uploaded {
            return Ok(());
        }
        let mut textures: HashMap<String, TextureId> = HashMap::new();
        for (key, surf) in &self.textures {
            textures.insert(key.clone(), renderer.upload(surf));
        }
        let mut gpu_models: Vec<ModelGpu> = Vec::with_capacity(self.models.len());
        for (mi, model) in self.models.iter().enumerate() {
            let mut parts: Vec<PartGpu> = Vec::with_capacity(model.parts.len());
            for (pi, part) in model.parts.iter().enumerate() {
                match renderer.create_mesh3d(&part.vertices, &part.indices) {
                    Ok(handle) => parts.push(PartGpu {
                        handle,
                        texture_key: part.texture_key.clone(),
                        material: part.material,
                    }),
                    Err(e) => {
                        // 回滚已创建的 GPU 资源，保持「要么全有、要么全无」。
                        for p in parts.drain(..) {
                            renderer.free_mesh3d(p.handle);
                        }
                        for m in gpu_models.drain(..) {
                            for p in m.parts {
                                renderer.free_mesh3d(p.handle);
                            }
                        }
                        for (_, id) in textures.drain() {
                            renderer.free_texture(id);
                        }
                        return Err(format!("create_mesh3d model[{mi}] part[{pi}] 失败：{e}"));
                    }
                }
            }
            gpu_models.push(ModelGpu { parts });
        }
        self.gpu_models = gpu_models;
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

    pub(super) fn release_gpu(&mut self, renderer: &mut Renderer) {
        for m in self.gpu_models.drain(..) {
            for p in m.parts {
                renderer.free_mesh3d(p.handle);
            }
        }
        for (_, id) in self.gpu_textures.drain() {
            renderer.free_texture(id);
        }
        self.uploaded = false;
    }

    /// 供测试/诊断：眼睛/目标（世界坐标）。
    #[allow(dead_code)]
    pub(super) fn eye_target(&self) -> ([f32; 3], [f32; 3]) {
        (self.eye, self.target)
    }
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
}
