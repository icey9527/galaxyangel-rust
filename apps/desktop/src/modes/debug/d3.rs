//! `--debug 3d`：**真实 3D 渲染沙箱**（docs/180 §4.1；docs/179 数据清单；docs/181 首帧里程碑）。
//!
//! 目标：不接 SLG 战斗逻辑，直接把 `mp01_1_1` 的真实单位模型（默认 `MU100` → `UN1001`
//! 「幸运星」→ `ou02A.mox` → LOD0 `ou02A_0.x` + BMP）用真实投影（`SCENE #960`：
//! fovY=30°、near=50、far=188100）送进 `rt-gfx` 3D pass，经现有 `GA_SHOT_DIR`
//! GPU 回读路径写 PNG。**多单位**（`--units MU100,MU101` / `--all`）同帧绘制，用于
//! 验证真实世界矩阵、深度遮挡与 draw 顺序无关。
//!
//! 口径（docs/182/183；**仍不是原版 1:1 画面**）：
//! * 机位默认是 **debug 机位**（单单位：eye = 单位世界矩阵平移 + `--eye` 偏移，默认 `0,12,110`；
//!   多单位：以各单位平移均值为 target，按包围半径自动选距离或用 `--dist` 指定，方向取 `--eye`
//!   归一化；`look_at_lh(eye, target, +Y)`）。`--camera real` 改用 **原版 cam1 首帧**：
//!   `STAGE #11=yaw,pitch,distance` + `STAGE #10` 焦点单位（MU103）的 au 帧平移为 target，
//!   `eye = target − d·forward`，`forward=(cos p·sin y, −sin p, cos p·cos y)`（docs/182 §6.1
//!   最小实现；未含目标偏移 0xA4/半径 r→d_min clamp/盒碰撞）。
//! * 灯光颜色取 `SCENE Light1/Light2` 的真实 diffuse/ambient（docs/179 §4.3）；方向取场景 x
//!   `SCENE #1=aa01_1_1.x` 的 Light1/Light2 世界矩阵第 3 行（m[8..11] → D3DLIGHT8.Direction；
//!   docs/183 §3），仍待原版截图对照符号。
//! * 单位世界矩阵：0x0111 默认取 `au01_1_1.x` 同名帧世界矩阵（`GA001`/`FRIENDLY01`/`ENEMY01`…；
//!   原版 `sub_44BDD0` 优先显示名帧，19/19 命中）；`--matrix unit` 用 `UnitSpawn.matrix`（#105 兜底；
//!   与 au 帧平移/旋转明显不同）。0x0121 暂默认 unit。
//! * 模型变体固定 A 档（`UnitDef.mox[0]`；`a2+14252` 变体选择未解，docs/179 §2.4/风险 4）。
//! * LOD：`ou02A.mox [Mesh] #0..#3` 是同一模型的细节档（不是应叠加的部件）；首版固定
//!   `--lod`（默认 0 = `_0.x` 最高细节），原版 LOD 选择阈值/当前档未解。
//! * 静态网格：`fmt-x` 解析 `.mox` + `.x`；不做 Motion/动画（本样本 `[Motion] #Num=0`）。
//! * 沙箱目前不接 `SlgScene`，不删 M1 占位、不动存档/规则；`--debug 3d` 只在 `debug-tools` 下存在。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::{
    App, Camera3d, Light3d, Mat4, Material3d, MeshDraw, MeshHandle, MeshVertex, Renderer,
    TextureId,
};

use super::{present, scan, value, DebugCmd};
use crate::assets_source::Assets;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Opts3d {
    /// 要画的单位 id 列表（`--unit MU100` → 1 个；`--units MU100,MU101` → 多个）。
    pub units: Vec<String>,
    /// `--all`：画表里全部 AW+EF 单位。
    pub all: bool,
    pub payload: u16,
    pub eye: [f32; 3],
    /// `--dist`：显式相机距离（多单位/单单位都可用；None = 单单位用 |eye|、多单位自动取景）。
    pub dist: Option<f32>,
    pub lod: usize,
    /// debug 可视化缩放（默认 1.0 = 原始模型尺寸；≠1 时仅放大本地模型，世界位置不变，日志/截图文件名标注）。
    pub model_scale: f32,
    /// 单位世界矩阵来源：`"unit"`（UnitSpawn.matrix，默认）或 `"au"`（au01_1_1.x 帧矩阵）。
    pub matrix_source: MatrixSource,
    /// 相机：Debug = 本沙箱调试机位（旧行为）；Real = 原版 cam1 首帧（docs/182 §6.1 最小实现）。
    pub camera: CameraMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MatrixSource {
    Unit,
    Au,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CameraMode {
    Debug,
    Real,
}

fn parse_u16_hex(raw: &str) -> Result<u16, String> {
    let t = raw.trim();
    let hex = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")).unwrap_or(t);
    u16::from_str_radix(hex, 16).map_err(|_| format!("--payload 需要十六进制 u16（例 0x0111），拿到 {raw:?}"))
}

fn parse_eye(raw: &str) -> Result<[f32; 3], String> {
    let parts: Vec<&str> = raw.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("--eye 需要 dx,dy,dz 三个数（例 0,12,110），拿到 {raw:?}"));
    }
    let mut out = [0.0f32; 3];
    for (i, p) in parts.iter().enumerate() {
        let v = p.trim().parse::<f32>().map_err(|_| format!("--eye 第 {} 个不是数字：{p:?}", i + 1))?;
        if !v.is_finite() {
            return Err(format!("--eye 第 {} 个不是有限数：{p:?}", i + 1));
        }
        out[i] = v;
    }
    if out[0] == 0.0 && out[1] == 0.0 && out[2] == 0.0 {
        return Err("--eye 偏移不能是 0,0,0（相机与目标重合）".to_owned());
    }
    Ok(out)
}

fn parse_dist(raw: &str) -> Result<f32, String> {
    let v = raw.trim().parse::<f32>().map_err(|_| format!("--dist 需要正数（相机到目标距离），拿到 {raw:?}"))?;
    if !v.is_finite() || v <= 0.0 {
        return Err(format!("--dist 需要有限正数，拿到 {raw:?}"));
    }
    Ok(v)
}

/// 解析 `--debug 3d [--unit MU100 | --units A,B | --all] [--payload 0x0111] [--eye dx,dy,dz] [--dist D] [--lod N] [--matrix unit|au]`。
pub(super) fn parse(args: &[String]) -> Result<DebugCmd, String> {
    scan(
        "3d",
        args,
        &["--unit", "--units", "--payload", "--eye", "--dist", "--lod", "--matrix", "--model-scale", "--camera"],
        &["--all"],
        0,
    )?;
    let unit = value(args, "--unit")?;
    let units_csv = value(args, "--units")?;
    let all = present(args, "--all");
    if all && (unit.is_some() || units_csv.is_some()) {
        return Err("--all 不能与 --unit/--units 同时给（二选一）".to_owned());
    }
    if unit.is_some() && units_csv.is_some() {
        return Err("--unit 与 --units 只能给一个（--unit 单个；--units 逗号分隔多个）".to_owned());
    }
    let mut units: Vec<String> = Vec::new();
    if let Some(csv) = units_csv {
        for part in csv.split(',') {
            let t = part.trim();
            if !t.is_empty() {
                units.push(t.to_ascii_uppercase());
            }
        }
        if units.is_empty() {
            return Err("--units 至少要有一个单位 id（例 MU100,MU101）".to_owned());
        }
    } else if let Some(u) = unit {
        let t = u.trim();
        if t.is_empty() {
            return Err("--unit 不能为空（例 MU100）".to_owned());
        }
        units.push(t.to_ascii_uppercase());
    } else if !all {
        units.push("MU100".to_owned());
    }
    let payload = match value(args, "--payload")? {
        Some(raw) => parse_u16_hex(&raw)?,
        None => 0x0111,
    };
    let eye = match value(args, "--eye")? {
        Some(raw) => parse_eye(&raw)?,
        None => [0.0, 12.0, 110.0],
    };
    let dist = match value(args, "--dist")? {
        Some(raw) => Some(parse_dist(&raw)?),
        None => None,
    };
    let lod = match value(args, "--lod")? {
        Some(raw) => raw
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("--lod 需要非负整数（默认 0），拿到 {raw:?}"))?,
        None => 0,
    };
    let matrix_source = match value(args, "--matrix")?.as_deref() {
        // 默认：mp01_1_1 用 au01_1_1.x 同名帧（原版 sub_44BDD0 优先取显示名帧；19/19 命中）；
        // 其他 payload 的 au 表尚未核实 → 暂用 UnitSpawn.matrix 兜底。
        None => {
            if payload == 0x0111 {
                MatrixSource::Au
            } else {
                MatrixSource::Unit
            }
        }
        Some("unit") => MatrixSource::Unit,
        Some("au") => MatrixSource::Au,
        Some(other) => return Err(format!("--matrix 只能是 unit|au，拿到 {other:?}")),
    };
    let model_scale = match value(args, "--model-scale")? {
        Some(raw) => {
            let v = raw
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("--model-scale 需要正数（默认 1.0），拿到 {raw:?}"))?;
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("--model-scale 需要有限正数，拿到 {raw:?}"));
            }
            v
        }
        None => 1.0,
    };
    let camera = match value(args, "--camera")?.as_deref() {
        None | Some("debug") => CameraMode::Debug,
        Some("real") => CameraMode::Real,
        Some(other) => return Err(format!("--camera 只能是 debug|real，拿到 {other:?}")),
    };
    Ok(DebugCmd::Sandbox3d {
        units,
        all,
        payload,
        eye,
        dist,
        lod,
        model_scale,
        camera: match camera {
            CameraMode::Debug => "debug".to_owned(),
            CameraMode::Real => "real".to_owned(),
        },
        matrix_source: match matrix_source {
            MatrixSource::Unit => "unit".to_owned(),
            MatrixSource::Au => "au".to_owned(),
        },
    })
}

pub(super) fn run(opts: Opts3d) -> ExitCode {
    sandbox_run(opts)
}

struct Part3d {
    handle: MeshHandle,
    texture: Option<TextureId>,
    material: Material3d,
    world: Mat4,
}

struct Scene3d {
    failed: Option<String>,
    shot_dir: Option<PathBuf>,
    pending_shot: Option<String>,
    requested: bool,
    done: bool,
    frame: u64,
    unit_names: Vec<String>,
    payload: u16,
    lod: usize,
    parts: Vec<Part3d>,
    textures: Vec<TextureId>,
    camera: Camera3d,
    eye: [f32; 3],
    target: [f32; 3],
    lights: [Light3d; 2],
    total_vertices: usize,
    total_indices: usize,
    camera_note: String,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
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

impl Scene3d {
    fn empty() -> Self {
        Self {
            failed: None,
            shot_dir: crate::modes::shot_dir_from_env(),
            pending_shot: None,
            requested: false,
            done: false,
            frame: 0,
            unit_names: Vec::new(),
            payload: 0x0111,
            lod: 0,
            parts: Vec::new(),
            textures: Vec::new(),
            camera: Camera3d::new(
                Mat4::look_at_lh([0.0, 0.0, 10.0], [0.0; 3], [0.0, 1.0, 0.0]),
                0.5235988,
                50.0,
                188100.0,
            ),
            eye: [0.0, 0.0, 10.0],
            target: [0.0; 3],
            lights: [Light3d::default(), Light3d::default()],
            total_vertices: 0,
            total_indices: 0,
            camera_note: String::new(),
        }
    }

    fn tex_key(name: &str) -> String {
        name.to_ascii_lowercase()
    }

    fn lod_label(lod: usize) -> String {
        match lod {
            0 => "LOD0(_0.x)".to_owned(),
            n => format!("LOD{n}(_{n}.x)"),
        }
    }

    /// 加载并上传全部 GPU 资源；失败返回 Err（不留下半成品绘制）。
    fn load(renderer: &mut Renderer, opts: &Opts3d) -> Result<Self, String> {
        let mut sb = Self::empty();
        let assets = Assets::open_default().map_err(|e| format!("Assets::open_default 失败：{e}"))?;
        let table_name = match opts.payload {
            0x0111 => "mp01_1_1.tbl",
            0x0121 => "mp01_2_1.tbl",
            other => return Err(format!("--debug 3d 首版只支持 --payload 0x0111 / 0x0121，拿到 0x{other:04X}")),
        };
        let stage_bytes = assets.read_path(table_name).map_err(|e| format!("读不到 {table_name}：{e}"))?;
        let stage = fmt_slg::StageTable::parse(&stage_bytes)
            .map_err(|e| format!("解析 {table_name} 失败：{e}"))?;

        // 选择单位（保持命令行/AW→EF 顺序；--all 时 AW 全部在前、EF 全部在后）。
        let mut selected: Vec<(usize, fmt_slg::UnitSpawn)> = Vec::new();
        if opts.all {
            for s in &stage.aw_units {
                selected.push((0, s.clone()));
            }
            for s in &stage.ef_units {
                selected.push((1, s.clone()));
            }
            if selected.is_empty() {
                return Err(format!("{table_name} 没有任何 AW/EF 单位"));
            }
        } else {
            for id in &opts.units {
                if let Some(s) = stage.aw_units.iter().find(|s| s.unit_id.eq_ignore_ascii_case(id)) {
                    selected.push((0, s.clone()));
                } else if let Some(s) = stage.ef_units.iter().find(|s| s.unit_id.eq_ignore_ascii_case(id)) {
                    selected.push((1, s.clone()));
                } else {
                    let ids: Vec<String> = stage
                        .aw_units
                        .iter()
                        .chain(stage.ef_units.iter())
                        .map(|s| s.unit_id.clone())
                        .collect();
                    return Err(format!("{table_name} 里没有单位 {id}（可用：{}）", ids.join(",")));
                }
            }
        }

        // 单位表按需加载（AW / EF 各一张；STAGE #60/#61）。
        let mut unit_tables: [Option<Vec<fmt_slg::UnitDef>>; 2] = [None, None];
        let unit_table_names = [
            stage.stage.unit_indices[0].trim().to_owned(),
            stage.stage.unit_indices[1].trim().to_owned(),
        ];
        // --matrix au 或 --camera real 时需要 au01_1_1.x 帧树（仅 0x0111 已核实）。
        let need_au = opts.matrix_source == MatrixSource::Au || opts.camera == CameraMode::Real;
        let au_frames: Option<HashMap<String, [f32; 16]>> = if need_au {
                if opts.payload != 0x0111 {
                    return Err(format!(
                        "--matrix au / --camera real 目前只支持 --payload 0x0111（au01_1_1.x 已核实 19/19 显示名），拿到 0x{:04X}",
                        opts.payload
                    ));
                }
                let au_name = "au01_1_1.x";
                let bytes = assets
                    .read_path(au_name)
                    .map_err(|e| format!("--matrix au：读不到 {au_name}：{e}"))?;
                let file = fmt_x::parse_xof(&bytes).map_err(|e| format!("--matrix au：解析 {au_name} 失败：{e}"))?;
                let worlds = fmt_x::extract_frame_worlds(&file)
                    .map_err(|e| format!("--matrix au：提取 {au_name} 帧世界矩阵失败：{e}"))?;
                let map: HashMap<String, [f32; 16]> = worlds
                    .into_iter()
                    .filter_map(|w| w.name.map(|n| (n.to_ascii_uppercase(), w.matrix)))
                    .collect();
                println!("[3d-sandbox] --matrix au：{au_name} {} 个具名帧（世界矩阵）", map.len());
                Some(map)
        } else {
            None
        };

        let mut tex_cache: HashMap<String, TextureId> = HashMap::new();
        let mut parts: Vec<Part3d> = Vec::new();
        let mut unit_names: Vec<String> = Vec::new();
        let mut unit_targets: Vec<[f32; 3]> = Vec::new();
        let mut total_vertices = 0usize;
        let mut total_indices = 0usize;

        for (slot, spawn) in &selected {
            if unit_tables[*slot].is_none() {
                let name = unit_table_names[*slot].clone();
                if name.is_empty() || name.eq_ignore_ascii_case("NULL") {
                    return Err(format!("{table_name} 的 STAGE #{} 单位表名为空", 60 + *slot));
                }
                let bytes = assets.read_path(&name).map_err(|e| format!("读不到 {name}：{e}"))?;
                let units = fmt_slg::UnitIndex::parse(&bytes).map_err(|e| format!("解析 {name} 失败：{e}"))?;
                unit_tables[*slot] = Some(units);
            }
            let table = unit_tables[*slot].as_ref().expect("loaded above");
            let def = table
                .iter()
                .find(|u| u.code.eq_ignore_ascii_case(&spawn.unit_type))
                .ok_or_else(|| format!("{} 没有单位类型 {}", unit_table_names[*slot], spawn.unit_type))?;
            let mox_name = def.mox[0].trim().to_owned();
            if mox_name.is_empty() || mox_name.eq_ignore_ascii_case("NULL") {
                return Err(format!("{} 的 #20 mox 为空", def.code));
            }
            let mox_bytes = assets.read_path(&mox_name).map_err(|e| format!("读不到 {mox_name}：{e}"))?;
            let mox = fmt_x::parse_mox(&mox_bytes).map_err(|e| format!("解析 {mox_name} 失败：{e}"))?;
            if mox.motion_count != 0 {
                println!("[3d-sandbox] 注意：{mox_name} [Motion] #Num={}（首版静态网格，不播放动画）", mox.motion_count);
            }
            if opts.lod >= mox.mesh_names.len() {
                return Err(format!(
                    "{mox_name} 只有 {} 个 mesh，--lod {} 越界",
                    mox.mesh_names.len(),
                    opts.lod
                ));
            }
            let mesh_file = &mox.mesh_names[opts.lod];
            let bytes = assets.read_path(mesh_file).map_err(|e| format!("读不到 {mesh_file}：{e}"))?;
            let xm = fmt_x::load_static_x(&bytes).map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?;
            println!(
                "[3d-sandbox] {} → {}（{}）→ {}；mox={}（{} 个 mesh, frame={:?}, motion={}，Description cull={} light={}）；{}: parts={}, 原始顶点={}, 面={}（四边={}）, 三角={}, 材质={}, 纹理={:?}",
                spawn.unit_id, spawn.display_name, spawn.unit_type, def.name, mox_name,
                mox.mesh_names.len(), mox.frame_name, mox.motion_count, mox.description.cull, mox.description.light,
                mesh_file, xm.parts.len(), xm.summary.vertex_count, xm.summary.face_count, xm.summary.quad_count,
                xm.summary.triangle_count, xm.summary.material_count, xm.summary.textures
            );

            // 世界矩阵：UnitSpawn.matrix（AW_UNIT #105 等）或 au 帧世界矩阵（按 display_name，如 GA001）。
            let world_base = match &au_frames {
                None => Mat4::from_rows(spawn.matrix),
                Some(map) => {
                    let key = spawn.display_name.trim().to_ascii_uppercase();
                    let m = map.get(&key).ok_or_else(|| {
                        format!("au01_1_1.x 没有 {} 的同名帧 {}（--matrix au）", spawn.unit_id, spawn.display_name)
                    })?;
                    Mat4::from_rows(*m)
                }
            };
            let world = if (opts.model_scale - 1.0).abs() > 1e-6 {
                let s = opts.model_scale;
                let local = Mat4::from_rows([
                    s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, 1.0,
                ]);
                local.mul(&world_base)
            } else {
                world_base
            };
            let target = world.transform_point([0.0, 0.0, 0.0]);
            let matrix_src = match opts.matrix_source {
                MatrixSource::Unit => "UnitSpawn.matrix #105 兜底".to_owned(),
                MatrixSource::Au => format!("au01_1_1.x 帧 {}", spawn.display_name),
            };
            println!(
                "[3d-sandbox]   {} → world({matrix_src}) 平移=[{:.2},{:.2},{:.2}]",
                spawn.unit_id, target[0], target[1], target[2]
            );
            if (opts.model_scale - 1.0).abs() > 1e-6 {
                println!(
                    "[3d-sandbox]   {} 模型 debug 缩放 ×{:.2}（仅可视化；世界位置不变；原版模型尺寸比例未核实）",
                    spawn.unit_id, opts.model_scale
                );
            }

            for (pi, part) in xm.parts.into_iter().enumerate() {
                if part.positions.is_empty() || part.indices.is_empty() {
                    continue;
                }
                let texture = match &part.texture {
                    Some(tex_name) => {
                        let key = Self::tex_key(tex_name);
                        let id = if let Some(id) = tex_cache.get(&key) {
                            *id
                        } else {
                            let raw = assets
                                .read_path(tex_name)
                                .map_err(|e| format!("读不到贴图 {tex_name}：{e}"))?;
                            let bmp = fmt_x::decode_bmp(&raw)
                                .map_err(|e| format!("解码贴图 {tex_name} 失败：{e}"))?;
                            let surf = fmt_image::Surface {
                                width: bmp.width,
                                height: bmp.height,
                                pixels: bmp.pixels,
                            };
                            let id = renderer.upload(&surf);
                            println!(
                                "[3d-sandbox]   贴图 {tex_name}: {}x{} 24bpp BMP → RGBA8 → GPU TextureId {:?}",
                                bmp.width, bmp.height, id
                            );
                            tex_cache.insert(key, id);
                            id
                        };
                        Some(id)
                    }
                    None => None,
                };
                let vertices: Vec<MeshVertex> = (0..part.positions.len())
                    .map(|i| MeshVertex::new(part.positions[i], part.normals[i], part.uvs[i]))
                    .collect();
                let handle = renderer
                    .create_mesh3d(&vertices, &part.indices)
                    .map_err(|e| format!("create_mesh3d {mesh_file}[{pi}] 失败：{e}"))?;
                total_vertices += vertices.len();
                total_indices += part.indices.len();
                parts.push(Part3d {
                    handle,
                    texture,
                    material: Material3d {
                        diffuse: part.material.diffuse,
                        emissive: part.material.emissive,
                        specular: part.material.specular,
                        ambient: [1.0, 1.0, 1.0],
                        shininess: part.material.power,
                        lighting: mox.description.light != 0,
                        additive: false,
                    },
                    world,
                });
            }
            unit_names.push(spawn.unit_id.clone());
            unit_targets.push(target);
        }
        if parts.is_empty() {
            return Err("没有可绘制的静态网格（所有单位都为空）".to_owned());
        }

        // 真实投影参数：SCENE #960 = "fov_deg,near,far"（docs/179 §4.1）。
        let scene_proj = stage
            .value("SCENE", 960)
            .ok_or_else(|| format!("{table_name} 缺 SCENE #960（投影参数）"))?;
        let nums: Vec<f32> = scene_proj
            .split(',')
            .map(|s| s.trim().parse::<f32>())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| format!("SCENE #960 不是三个数字：{scene_proj:?}"))?;
        if nums.len() != 3 || nums.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err(format!("SCENE #960 需要 fov_deg,near,far 三个正数：{scene_proj:?}"));
        }
        let fov_y_rad = nums[0].to_radians();
        let near = nums[1];
        let far = nums[2];

        // 相机：单单位且未指定 --dist 时保持旧语义（target=单位平移，eye=target+--eye）；
        // 否则 target=各单位平移均值，多单位按包围半径自动取距离或直接用 --dist。
        let n = unit_targets.len() as f32;
        let center = [
            unit_targets.iter().map(|t| t[0]).sum::<f32>() / n,
            unit_targets.iter().map(|t| t[1]).sum::<f32>() / n,
            unit_targets.iter().map(|t| t[2]).sum::<f32>() / n,
        ];
        // 相机：--camera real → 原版 cam1 首帧（docs/182 §6.1 最小实现）；否则本沙箱 debug 机位。
        let (target, eye, up, camera_note) = if opts.camera == CameraMode::Real {
            if opts.payload != 0x0111 {
                return Err(format!(
                    "--camera real 目前只支持 --payload 0x0111（docs/182 为 mp01_1_1 取证），拿到 0x{:04X}",
                    opts.payload
                ));
            }
            let ypr = stage
                .value("STAGE", 11)
                .ok_or_else(|| format!("{table_name} 缺 STAGE #11（相机 yaw,pitch,distance）"))?;
            let ypr_nums: Vec<f32> = ypr
                .split(',')
                .map(|s| s.trim().parse::<f32>())
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| format!("STAGE #11 不是三个数字：{ypr:?}"))?;
            if ypr_nums.len() != 3 || ypr_nums.iter().any(|v| !v.is_finite()) || ypr_nums[2] <= 0.0 {
                return Err(format!("STAGE #11 需要 yaw_deg,pitch_deg,distance(>0)：{ypr:?}"));
            }
            let (yaw_deg, pitch_deg, distance) = (ypr_nums[0], ypr_nums[1], ypr_nums[2]);
            let focus_id = stage.value("STAGE", 10).unwrap_or_else(|| "MU103".to_owned());
            let focus_id_t = focus_id.trim().to_ascii_uppercase();
            let focus = stage
                .aw_units
                .iter()
                .chain(stage.ef_units.iter())
                .find(|s| s.unit_id.eq_ignore_ascii_case(&focus_id_t))
                .ok_or_else(|| format!("STAGE #10 焦点单位 {focus_id:?} 不在 {table_name} 的 AW/EF 单位里"))?;
            let key = focus.display_name.trim().to_ascii_uppercase();
            let map = au_frames
                .as_ref()
                .ok_or_else(|| "内部错误：--camera real 缺 au 帧表".to_owned())?;
            let m = *map
                .get(&key)
                .ok_or_else(|| format!("au01_1_1.x 没有焦点单位 {} 的同名帧 {key}", focus.unit_id))?;
            let t = [m[12], m[13], m[14]];
            let up_raw = [m[4], m[5], m[6]];
            let u = if len3(up_raw) > 1e-6 { normalize3(up_raw) } else { [0.0, 1.0, 0.0] };
            let yaw = yaw_deg.to_radians();
            let pitch = pitch_deg.to_radians();
            let forward = [pitch.cos() * yaw.sin(), -pitch.sin(), pitch.cos() * yaw.cos()];
            let e = [
                t[0] - distance * forward[0],
                t[1] - distance * forward[1],
                t[2] - distance * forward[2],
            ];
            let note = format!(
                "原版 cam1 首帧（docs/182 §6.1 最小实现）：STAGE#10 焦点 {}→au 帧 {key} 平移=[{:.1},{:.1},{:.1}]；STAGE#11 yaw={}° pitch={}° distance={}；forward=[{:.4},{:.4},{:.4}]；未含目标偏移 0xA4/半径 r→d_min clamp/盒碰撞（B 级：首帧 cam1）",
                focus.unit_id, t[0], t[1], t[2], yaw_deg, pitch_deg, distance, forward[0], forward[1], forward[2]
            );
            (t, e, u, note)
        } else if unit_targets.len() == 1 && opts.dist.is_none() {
            let t = unit_targets[0];
            let e = [t[0] + opts.eye[0], t[1] + opts.eye[1], t[2] + opts.eye[2]];
            let note = format!("单单位 debug look-at：eye=target+[{},{},{}]", opts.eye[0], opts.eye[1], opts.eye[2]);
            (t, e, [0.0, 1.0, 0.0], note)
        } else {
            let radius = unit_targets
                .iter()
                .map(|t| len3([t[0] - center[0], t[1] - center[1], t[2] - center[2]]))
                .fold(0.0f32, f32::max)
                + 45.0 * opts.model_scale; // 机体局部尺度约 ±30，按 debug 缩放留余量
            let d = match opts.dist {
                Some(d) => d,
                None => (radius / (fov_y_rad * 0.5).tan() * 1.12).max(near + radius * 2.0),
            };
            let dir_in = if unit_targets.len() > 1 && opts.eye == [0.0, 12.0, 110.0] {
                [0.0, 0.25, 1.0]
            } else {
                opts.eye
            };
            let dir = normalize3(dir_in);
            let e = [center[0] + dir[0] * d, center[1] + dir[1] * d, center[2] + dir[2] * d];
            let note = format!(
                "多单位/显式距离 debug look-at：center=[{:.1},{:.1},{:.1}] radius≈{:.1} dist≈{:.1} dir=[{:.3},{:.3},{:.3}]（{} 个单位，自动取景{}）",
                center[0], center[1], center[2], radius, d, dir[0], dir[1], dir[2], unit_targets.len(),
                if opts.dist.is_some() { "被 --dist 覆盖" } else { "" }
            );
            (center, e, [0.0, 1.0, 0.0], note)
        };
        let view = Mat4::look_at_lh(eye, target, up);
        let camera = Camera3d::new(view, fov_y_rad, near, far);
        println!(
            "[3d-sandbox] 相机：{camera_note}；fovY={:.1}° near={} far={} aspect=640/480（真实投影 SCENE #960={scene_proj}）",
            nums[0], near, far
        );
        println!(
            "[3d-sandbox]   eye=[{:.3},{:.3},{:.3}] target=[{:.3},{:.3},{:.3}] up=[{:.3},{:.3},{:.3}]",
            eye[0], eye[1], eye[2], target[0], target[1], target[2], up[0], up[1], up[2]
        );

        // 灯光：颜色取真实 SCENE Light1/Light2（docs/179 §4.3）；方向取场景 x（SCENE #1，mp01_1_1 =
        // aa01_1_1.x）里 Light1/Light2 Frame 的世界矩阵第 3 行（m[8..11]）——伪 C `sub_444A90/444E30`
        // 把 v5[8..10] 写进 D3DLIGHT8.Direction，见 fmt-x tests/real_data.rs 与 _tmp/3d-assets-impl/REPORT.md
        // §4.2；若符号/轴约定与原版截图不符，用测试方向回退并注明。
        let scene_x_name = stage
            .value("SCENE", 1)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("NULL"))
            .unwrap_or_else(|| "aa01_1_1.x".to_owned());
        let mut light_dirs: Option<([f32; 3], [f32; 3])> = None;
        let light_note: String;
        match assets
            .read_path(&scene_x_name)
            .map_err(|e| e.to_string())
            .and_then(|b| fmt_x::parse_xof(&b).map_err(|e| e.to_string()))
            .and_then(|f| fmt_x::extract_frame_worlds(&f).map_err(|e| e.to_string()))
        {
            Ok(worlds) => {
                let map: HashMap<String, [f32; 16]> = worlds
                    .into_iter()
                    .filter_map(|w| w.name.map(|n| (n.to_ascii_uppercase(), w.matrix)))
                    .collect();
                let l1n = stage.value("SCENE", 10).unwrap_or_else(|| "Light1".to_owned());
                let l2n = stage.value("SCENE", 30).unwrap_or_else(|| "Light2".to_owned());
                let d1 = map.get(&l1n.trim().to_ascii_uppercase()).map(|m| normalize3([m[8], m[9], m[10]]));
                let d2 = map.get(&l2n.trim().to_ascii_uppercase()).map(|m| normalize3([m[8], m[9], m[10]]));
                match (d1, d2) {
                    (Some(a), Some(b)) => {
                        light_dirs = Some((a, b));
                        light_note = format!(
                            "灯光方向：{scene_x_name} {l1n} 世界矩阵第3行=[{:.4},{:.4},{:.4}]；{l2n}=[{:.4},{:.4},{:.4}]（D3DLIGHT8.Direction 候选，待原版截图对照符号）",
                            a[0], a[1], a[2], b[0], b[1], b[2]
                        );
                    }
                    _ => {
                        light_note = format!(
                            "灯光方向：{scene_x_name} 缺 {l1n}/{l2n} 帧 → 回退测试方向（不可信）"
                        );
                    }
                }
            }
            Err(e) => {
                light_note = format!("灯光方向：读 {scene_x_name} 帧失败（{e}）→ 回退测试方向（不可信）");
            }
        }
        let (l1_dir, l2_dir) = light_dirs.unwrap_or(([0.35, 0.45, -0.82], [-0.55, -0.25, -0.80]));
        println!("[3d-sandbox] {light_note}");
        let lights = [
            Light3d {
                direction: normalize3(l1_dir),
                diffuse: [1.0, 1.0, 1.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0],
            },
            Light3d {
                direction: normalize3(l2_dir),
                diffuse: [0.0, 85.0 / 255.0, 107.0 / 255.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [0.0, 0.0, 0.0],
            },
        ];

        sb.unit_names = unit_names;
        sb.payload = opts.payload;
        sb.lod = opts.lod;
        sb.parts = parts;
        sb.textures = tex_cache.into_values().collect();
        sb.camera = camera;
        sb.eye = eye;
        sb.target = target;
        sb.lights = lights;
        sb.total_vertices = total_vertices;
        sb.total_indices = total_indices;
        sb.camera_note = camera_note;
        Ok(sb)
    }

    fn submit(&self, renderer: &mut Renderer) {
        renderer.set_camera3d(self.camera);
        renderer.set_lights3d(&self.lights);
        for p in &self.parts {
            renderer.draw_mesh3d(MeshDraw {
                mesh: p.handle,
                texture: p.texture,
                model: p.world,
                material: p.material,
            });
        }
    }

    fn release(&mut self, renderer: &mut Renderer) {
        for p in &self.parts {
            renderer.free_mesh3d(p.handle);
        }
        for id in &self.textures {
            renderer.free_texture(*id);
        }
    }

    fn shot_filename(&self) -> String {
        let tag = if self.unit_names.len() == 1 {
            self.unit_names[0].clone()
        } else {
            format!("{}units", self.unit_names.len())
        };
        let lod = if self.lod == 0 { String::new() } else { format!("_lod{}", self.lod) };
        format!("slg3d_{}_{:04x}{lod}.png", tag, self.payload)
    }
}

fn sandbox_run(opts: Opts3d) -> ExitCode {
    println!(
        "[3d-sandbox] 启动：units={} all={} payload=0x{:04X} camera={:?} eye_off/dir={:?} dist={:?} lod={} matrix={:?} model_scale={} shots={}",
        if opts.units.is_empty() { "(all AW+EF)".to_owned() } else { opts.units.join(",") },
        opts.all,
        opts.payload,
        opts.camera,
        opts.eye,
        opts.dist,
        opts.lod,
        opts.matrix_source,
        opts.model_scale,
        crate::modes::shot_dir_from_env()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "(未设 GA_SHOT_DIR)".to_owned())
    );
    let shared: Rc<RefCell<Option<Scene3d>>> = Rc::new(RefCell::new(None));
    let ready_shared = Rc::clone(&shared);
    let frame_shared = Rc::clone(&shared);

    let app = App::new("GA - 3D sandbox", (640, 480));
    let exiter = app.exit_handle();

    let app = app.on_ready(Box::new(move |renderer: &mut Renderer| {
        let sb = match Scene3d::load(renderer, &opts) {
            Ok(sb) => sb,
            Err(e) => {
                let mut sb = Scene3d::empty();
                sb.failed = Some(e);
                sb
            }
        };
        *ready_shared.borrow_mut() = Some(sb);
        Vec::new()
    }));

    let app = app.on_frame(Box::new(move |_dt: f32, renderer: &mut Renderer| {
        let mut slot = frame_shared.borrow_mut();
        let Some(sb) = slot.as_mut() else {
            return Vec::new();
        };
        if let Some(e) = &sb.failed {
            eprintln!("[3d-sandbox] FAIL: {e}");
            exiter.request_exit();
            return Vec::new();
        }
        sb.frame += 1;
        if sb.done {
            exiter.request_exit();
            return Vec::new();
        }
        // 1) 先取回上一帧请求的截图（若 pending）。
        if let Some(name) = sb.pending_shot.clone() {
            if let Some(cap) = renderer.take_capture() {
                let saved = match sb.shot_dir.as_ref() {
                    Some(dir) => match crate::modes::save_captured_frame(dir, &name, &cap) {
                        Ok(path) => {
                            println!(
                                "[3d-sandbox] 截图 → {} ({}x{})",
                                path.display(),
                                cap.width,
                                cap.height
                            );
                            true
                        }
                        Err(e) => {
                            eprintln!("[3d-sandbox] 截图写盘失败：{e}");
                            false
                        }
                    },
                    None => false,
                };
                sb.pending_shot = None;
                sb.done = true;
                if !saved && sb.shot_dir.is_some() {
                    sb.failed = Some("截图写盘失败".to_owned());
                }
                if sb.failed.is_none() {
                    sb.release(renderer);
                }
                exiter.request_exit();
                return Vec::new();
            }
            if sb.frame > 30 {
                sb.failed = Some(format!("等了 30 帧仍未拿到 GPU 回读（pending={name}）"));
                exiter.request_exit();
                return Vec::new();
            }
            sb.submit(renderer);
            return Vec::new();
        }
        // 2) 第 2 帧：有 GA_SHOT_DIR → 请求回读；没有 → 直接成功退出。
        if sb.frame >= 2 {
            if sb.shot_dir.is_some() && !sb.requested {
                renderer.request_capture();
                sb.requested = true;
                sb.pending_shot = Some(sb.shot_filename());
                sb.submit(renderer);
                return Vec::new();
            }
            if sb.shot_dir.is_none() {
                sb.done = true;
                sb.release(renderer);
                exiter.request_exit();
                return Vec::new();
            }
        }
        sb.submit(renderer);
        Vec::new()
    }));

    let run_result = app.run();
    let slot = shared.borrow();
    let Some(sb) = slot.as_ref() else {
        eprintln!("[3d-sandbox] FAIL: on_ready 未建立状态");
        return ExitCode::FAILURE;
    };
    let failed = sb.failed.clone();
    let done = sb.done;
    let frames = sb.frame;
    let unit_names = sb.unit_names.join(",");
    let units_count = sb.unit_names.len();
    let parts = sb.parts.len();
    let tris = sb.total_indices / 3;
    let verts = sb.total_vertices;
    let lod = sb.lod;
    let eye = sb.eye;
    let target = sb.target;
    let camera_note = sb.camera_note.clone();
    drop(slot);
    if let Err(e) = run_result {
        eprintln!("[3d-sandbox] FAIL: 窗口循环失败：{e}");
        return ExitCode::FAILURE;
    }
    if let Some(e) = failed {
        println!("[3d-sandbox] FAIL: {e}");
        return ExitCode::FAILURE;
    }
    if !done {
        println!("[3d-sandbox] FAIL: 窗口提前结束（frames={frames}）");
        return ExitCode::FAILURE;
    }
    println!(
        "[3d-sandbox] PASS units={units_count}[{unit_names}] draws={parts} verts={verts} tris={tris} frames={frames} lod={} eye=[{:.2},{:.2},{:.2}] target=[{:.2},{:.2},{:.2}]（真实投影 fovY=30° near=50 far=188100；{camera_note}；灯光方向=Light帧世界矩阵第3行（候选）；变体=A）",
        Scene3d::lod_label(lod),
        eye[0], eye[1], eye[2], target[0], target[1], target[2]
    );
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------------------
// 纯解析测试（不开窗/不碰资源）
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_parse_accepts_three_numbers_and_rejects_zero_or_bad() {
        assert_eq!(parse_eye("0,12,110").unwrap(), [0.0, 12.0, 110.0]);
        assert_eq!(parse_eye(" 1.5, -2 , 3 ").unwrap(), [1.5, -2.0, 3.0]);
        assert!(parse_eye("0,0,0").is_err());
        assert!(parse_eye("1,2").is_err());
        assert!(parse_eye("a,b,c").is_err());
        assert!(parse_eye("1,inf,3").is_err());
    }

    #[test]
    fn payload_and_dist_parse() {
        assert_eq!(parse_u16_hex("0x0111").unwrap(), 0x0111);
        assert_eq!(parse_u16_hex("0111").unwrap(), 0x0111);
        assert!(parse_u16_hex("0x99999").is_err());
        assert!(parse_u16_hex("xyz").is_err());
        assert_eq!(parse_dist("500").unwrap(), 500.0);
        assert!(parse_dist("0").is_err());
        assert!(parse_dist("-1").is_err());
        assert!(parse_dist("abc").is_err());
    }

    fn parse_ok(args: &[&str]) -> (Vec<String>, bool, u16, [f32; 3], Option<f32>, usize, String, String) {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        match parse(&owned).unwrap() {
            DebugCmd::Sandbox3d {
                units,
                all,
                payload,
                eye,
                dist,
                lod,
                matrix_source,
                model_scale: _,
                camera,
            } => (units, all, payload, eye, dist, lod, matrix_source, camera),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn parse_defaults_and_options() {
        let (units, all, payload, eye, dist, lod, matrix, camera) = parse_ok(&[]);
        assert_eq!(units, vec!["MU100".to_string()]);
        assert!(!all);
        assert_eq!(payload, 0x0111);
        assert_eq!(eye, [0.0, 12.0, 110.0]);
        assert_eq!(dist, None);
        assert_eq!(lod, 0);
        assert_eq!(matrix, "au");
        assert_eq!(camera, "debug");

        let (units, all, payload, eye, dist, lod, matrix, camera) = parse_ok(&[
            "--units", "MU101, mu100", "--payload", "0x0121", "--eye", "1,2,3", "--dist", "500", "--lod", "1",
            "--matrix", "au", "--camera", "real",
        ]);
        assert_eq!(units, vec!["MU101".to_string(), "MU100".to_string()]);
        assert!(!all);
        assert_eq!(payload, 0x0121);
        assert_eq!(eye, [1.0, 2.0, 3.0]);
        assert_eq!(dist, Some(500.0));
        assert_eq!(lod, 1);
        assert_eq!(matrix, "au");
        assert_eq!(camera, "real");

        let (units, all, ..) = parse_ok(&["--all"]);
        assert!(units.is_empty());
        assert!(all);

        let (units, ..) = parse_ok(&["--unit", "MU101"]);
        assert_eq!(units, vec!["MU101".to_string()]);

        // 非 0x0111 payload 没有核实 au 帧表 → 默认回退 UnitSpawn.matrix。
        let (_, _, payload, _, _, _, matrix, _) = parse_ok(&["--payload", "0x0121"]);
        assert_eq!(payload, 0x0121);
        assert_eq!(matrix, "unit");
    }

    #[test]
    fn parse_rejects_conflicts_and_bad_values() {
        for bad in [
            vec!["--bogus"],
            vec!["--all", "--unit", "MU100"],
            vec!["--unit", "MU100", "--units", "MU101"],
            vec!["--units", " , "],
            vec!["--matrix", "bad"],
            vec!["--camera", "bad"],
            vec!["--lod", "-1"],
            vec!["--dist", "0"],
        ] {
            let owned: Vec<String> = bad.iter().map(|s| s.to_string()).collect();
            assert!(parse(&owned).is_err(), "should reject {bad:?}");
        }
    }
}
