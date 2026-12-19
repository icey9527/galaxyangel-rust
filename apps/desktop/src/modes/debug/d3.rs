//! `--debug 3d`：**真实 3D 首帧渲染沙箱**（docs/180 §4.1；docs/179 数据清单）。
//!
//! 目标：不接 SLG 战斗逻辑，直接把 `mp01_1_1` 的真实 AW 单位模型（默认 `MU100` → `UN1001`
//! 「幸运星」→ `ou02A.mox` → `ou02A_0..3.x` + 8 张 BMP）用真实投影（`SCENE #960`：
//! fovY=30°、near=50、far=188100）送进 `rt-gfx` 新增的 3D pass，经现有
//! `GA_SHOT_DIR` GPU 回读路径写 PNG。
//!
//! 明确口径：
//! * 机位是 **debug 机位**（eye = 单位世界矩阵平移 + `--eye` 偏移，默认 `0,12,110`；
//!   `look_at_lh(eye, target, +Y)`）——不是原版相机（原版 `sub_43E960` 未解码，docs/179 §4.2）。
//! * 灯光颜色取 `SCENE Light1/Light2` 的真实 diffuse/ambient（docs/179 §4.3），**方向是测试方向**
//!   （原版 `dword_4EC370` 默认方向未解）——日志里明确标注，不冒充原版。
//! * 单位世界矩阵：首版用 `AW_UNIT #105`（`UnitSpawn.matrix`，行主序）。docs/179 §2.6 说原版
//!   优先取 `au01_1_1.x` 同名帧矩阵、`#105` 是兜底；`au` 是 text xof（fmt-x 首里程碑未支持）→
//!   日志明确标注「#105 兜底」。
//! * 模型变体固定 A 档（`UnitDef.mox[0]`；`a2+14252` 变体选择未解，docs/179 §2.4/风险 4）。
//! * 静态网格：`fmt-x` 解析 `.mox` + `.x`（xof 0303bin 静态子集，四边面三角化、逐角法线/UV、
//!   按材质拆 part）；不做 Motion/动画（本样本 `[Motion] #Num=0`）。
//! * 首版不接 `SlgScene`，不删 M1 占位、不动存档/规则；`--debug 3d` 只在 `debug-tools` 下存在。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;

use rt_gfx::{
    App, Camera3d, Light3d, Mat4, Material3d, MeshDraw, MeshHandle, MeshVertex, Renderer,
    TextureId,
};

use super::{scan, value, DebugCmd};
use crate::assets_source::Assets;

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Opts3d {
    pub unit: String,
    pub payload: u16,
    pub eye: [f32; 3],
    pub lod: usize,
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

/// 解析 `--debug 3d [--unit MU100] [--payload 0x0111] [--eye dx,dy,dz]`。
pub(super) fn parse(args: &[String]) -> Result<DebugCmd, String> {
    scan("3d", args, &["--unit", "--payload", "--eye", "--lod"], &[], 0)?;
    let unit = value(args, "--unit")?.unwrap_or_else(|| "MU100".to_owned());
    if unit.trim().is_empty() {
        return Err("--unit 不能为空（例 MU100）".to_owned());
    }
    let payload = match value(args, "--payload")? {
        Some(raw) => parse_u16_hex(&raw)?,
        None => 0x0111,
    };
    let eye = match value(args, "--eye")? {
        Some(raw) => parse_eye(&raw)?,
        None => [0.0, 12.0, 110.0],
    };
    let lod = match value(args, "--lod")? {
        Some(raw) => raw
            .trim()
            .parse::<usize>()
            .map_err(|_| format!("--lod 需要非负整数（默认 0），拿到 {raw:?}"))?,
        None => 0,
    };
    Ok(DebugCmd::Sandbox3d {
        unit: unit.trim().to_owned(),
        payload,
        eye,
        lod,
    })
}

pub(super) fn run(opts: Opts3d) -> ExitCode {
    sandbox_run(opts)
}

struct Part3d {
    handle: MeshHandle,
    texture: Option<TextureId>,
    material: Material3d,
}

struct Scene3d {
    failed: Option<String>,
    shot_dir: Option<PathBuf>,
    pending_shot: Option<String>,
    requested: bool,
    done: bool,
    frame: u64,
    unit: String,
    payload: u16,
    unit_type: String,
    mox_name: String,
    parts: Vec<Part3d>,
    textures: Vec<TextureId>,
    world: Mat4,
    camera: Camera3d,
    eye: [f32; 3],
    target: [f32; 3],
    lights: [Light3d; 2],
    total_vertices: usize,
    total_indices: usize,
    lod: usize,
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-20 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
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
            unit: String::new(),
            payload: 0x0111,
            unit_type: String::new(),
            mox_name: String::new(),
            parts: Vec::new(),
            textures: Vec::new(),
            world: Mat4::from_rows([
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ]),
            camera: Camera3d::new(Mat4::look_at_lh([0.0, 0.0, 10.0], [0.0; 3], [0.0, 1.0, 0.0]), 0.5235988, 50.0, 188100.0),
            eye: [0.0, 0.0, 10.0],
            target: [0.0; 3],
            lights: [Light3d::default(), Light3d::default()],
            total_vertices: 0,
            total_indices: 0,
            lod: 0,
        }
    }

    fn tex_key(name: &str) -> String {
        name.to_ascii_lowercase()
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
        // 按 unit_id 找：先 AW 再 EF（首版默认 MU100 是 AW）。
        let (slot, spawn) = if let Some(s) = stage.aw_units.iter().find(|s| s.unit_id.eq_ignore_ascii_case(&opts.unit)) {
            (0usize, s)
        } else if let Some(s) = stage.ef_units.iter().find(|s| s.unit_id.eq_ignore_ascii_case(&opts.unit)) {
            (1usize, s)
        } else {
            let ids: Vec<String> = stage.aw_units.iter().map(|s| s.unit_id.clone()).collect();
            return Err(format!("{table_name} 里没有单位 {}（AW: {}）", opts.unit, ids.join(",")));
        };
        let unit_table_name = stage.stage.unit_indices[slot].trim().to_owned();
        if unit_table_name.is_empty() || unit_table_name.eq_ignore_ascii_case("NULL") {
            return Err(format!("{table_name} 的 STAGE #{} 单位表名为空", 60 + slot));
        }
        let unit_table_bytes = assets
            .read_path(&unit_table_name)
            .map_err(|e| format!("读不到 {unit_table_name}：{e}"))?;
        let units = fmt_slg::UnitIndex::parse(&unit_table_bytes)
            .map_err(|e| format!("解析 {unit_table_name} 失败：{e}"))?;
        let def = units
            .iter()
            .find(|u| u.code.eq_ignore_ascii_case(&spawn.unit_type))
            .ok_or_else(|| format!("{unit_table_name} 没有单位类型 {}", spawn.unit_type))?;
        let mox_name = def.mox[0].trim().to_owned();
        if mox_name.is_empty() || mox_name.eq_ignore_ascii_case("NULL") {
            return Err(format!("{} 的 #20 mox 为空", def.code));
        }
        let mox_bytes = assets.read_path(&mox_name).map_err(|e| format!("读不到 {mox_name}：{e}"))?;
        let mox = fmt_x::parse_mox(&mox_bytes).map_err(|e| format!("解析 {mox_name} 失败：{e}"))?;
        println!(
            "[3d-sandbox] 单位 {} → {}（{}）→ {}；mox: {} 个 mesh, frame={:?}, motion={}；Description {{ mode={} cull={} specular={} overwrite={} gouraud={} light={} }}",
            spawn.unit_id, spawn.display_name, spawn.unit_type, def.name, mox.mesh_names.len(), mox.frame_name, mox.motion_count,
            mox.description.mode, mox.description.cull, mox.description.specular, mox.description.overwrite, mox.description.gouraud, mox.description.light
        );
        if mox.motion_count != 0 {
            println!("[3d-sandbox] 注意：{mox_name} [Motion] #Num={}（首版静态网格，不播放动画）", mox.motion_count);
        }

        let mut tex_cache: HashMap<String, TextureId> = HashMap::new();
        let mut parts: Vec<Part3d> = Vec::new();
        let mut total_vertices = 0usize;
        let mut total_indices = 0usize;
        // LOD：`.mox [Mesh] #0..#3` 是同一模型的不同细节档（`_0` 1169 顶点/256 贴图，
        // `_1` 464/128，`_2` 194/64，`_3` 68/32；`_4` 为空），不是应全部叠加的部件。
        // LOD 选择阈值/当前档未解（docs/179 风险 4）→ 首版固定选 `--lod`（默认 0 = 最高细节）。
        if opts.lod >= mox.mesh_names.len() {
            return Err(format!(
                "{mox_name} 只有 {} 个 mesh，--lod {} 越界",
                mox.mesh_names.len(),
                opts.lod
            ));
        }
        let mesh_file = &mox.mesh_names[opts.lod];
        {
            let bytes = assets.read_path(mesh_file).map_err(|e| format!("读不到 {mesh_file}：{e}"))?;
            let xm = fmt_x::load_static_x(&bytes).map_err(|e| format!("解析 {mesh_file} 失败：{e}"))?;
            println!(
                "[3d-sandbox] {mesh_file}: {} bytes, parts={}, mesh={}, 原始顶点={}, 面={}（四边={}）, 三角={}, 材质={}, 纹理={:?}",
                bytes.len(), xm.parts.len(), xm.summary.mesh_count, xm.summary.vertex_count, xm.summary.face_count,
                xm.summary.quad_count, xm.summary.triangle_count, xm.summary.material_count, xm.summary.textures
            );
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
                                "[3d-sandbox] 贴图 {tex_name}: {}x{} 24bpp BMP → RGBA8 → GPU TextureId {:?}",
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
                println!(
                    "[3d-sandbox]   part[{pi}] mesh={:?} 材质#{} 贴图={:?} 顶点(展开)={} 三角={} diffuse={:?} emissive={:?} power={}",
                    part.mesh_name, part.material_index, part.texture, vertices.len(), part.indices.len() / 3,
                    part.material.diffuse, part.material.emissive, part.material.power
                );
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
                    },
                });
            }
        }
        if parts.is_empty() {
            return Err(format!("{mox_name} 没有可绘制的静态网格"));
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
        let world = Mat4::from_rows(spawn.matrix);
        let target = world.transform_point([0.0, 0.0, 0.0]);
        let eye = [
            target[0] + opts.eye[0],
            target[1] + opts.eye[1],
            target[2] + opts.eye[2],
        ];
        let view = Mat4::look_at_lh(eye, target, [0.0, 1.0, 0.0]);
        let camera = Camera3d::new(view, nums[0].to_radians(), nums[1], nums[2]);

        // 灯光：颜色取真实 SCENE Light1/Light2（docs/179 §4.3：Light1 #11..#14 diffuse 255/255/255,
        // #19..#22 ambient 50/50/50；Light2 #31..#34 diffuse 0/85/107, ambient 0）；**方向是测试方向**。
        let lights = [
            Light3d {
                direction: normalize3([0.35, 0.45, -0.82]),
                diffuse: [255.0 / 255.0, 255.0 / 255.0, 255.0 / 255.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0],
            },
            Light3d {
                direction: normalize3([-0.55, -0.25, -0.80]),
                diffuse: [0.0, 85.0 / 255.0, 107.0 / 255.0],
                specular: [0.0, 0.0, 0.0],
                ambient: [0.0, 0.0, 0.0],
            },
        ];

        sb.unit = spawn.unit_id.clone();
        sb.payload = opts.payload;
        sb.lod = opts.lod;
        sb.unit_type = def.code.clone();
        sb.mox_name = mox_name.clone();
        sb.parts = parts;
        sb.textures = tex_cache.into_values().collect();
        sb.world = world;
        sb.camera = camera;
        sb.eye = eye;
        sb.target = target;
        sb.lights = lights;
        sb.total_vertices = total_vertices;
        sb.total_indices = total_indices;
        Ok(sb)
    }

    fn submit(&self, renderer: &mut Renderer) {
        renderer.set_camera3d(self.camera);
        renderer.set_lights3d(&self.lights);
        for p in &self.parts {
            renderer.draw_mesh3d(MeshDraw {
                mesh: p.handle,
                texture: p.texture,
                model: self.world,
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
        if self.lod == 0 {
            format!("slg3d_{}_{:04x}.png", self.unit, self.payload)
        } else {
            format!("slg3d_{}_{:04x}_lod{}.png", self.unit, self.payload, self.lod)
        }
    }
}

fn sandbox_run(opts: Opts3d) -> ExitCode {
    println!(
        "[3d-sandbox] 启动：unit={} payload=0x{:04X} eye_offset={:?} shots={}",
        opts.unit,
        opts.payload,
        opts.eye,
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
    let unit = sb.unit.clone();
    let parts = sb.parts.len();
    let tris = sb.total_indices / 3;
    let verts = sb.total_vertices;
    let mox_name = sb.mox_name.clone();
    let lod = sb.lod;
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
        "[3d-sandbox] PASS unit={unit} mox={} lod={lod} draws={parts} verts={} tris={tris} frames={frames}（真实投影 fovY=30° near=50 far=188100；机位=debug look-at；灯光方向=测试方向；世界矩阵=AW_UNIT#105 兜底；变体=A；LOD 选择未解→固定 #lod）",
        mox_name, verts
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
    fn payload_parse_hex() {
        assert_eq!(parse_u16_hex("0x0111").unwrap(), 0x0111);
        assert_eq!(parse_u16_hex("0111").unwrap(), 0x0111);
        assert!(parse_u16_hex("0x99999").is_err());
        assert!(parse_u16_hex("xyz").is_err());
    }

    #[test]
    fn parse_defaults_and_options() {
        let none: Vec<String> = Vec::new();
        match parse(&none).unwrap() {
            DebugCmd::Sandbox3d { unit, payload, eye, lod } => {
                assert_eq!(unit, "MU100");
                assert_eq!(payload, 0x0111);
                assert_eq!(eye, [0.0, 12.0, 110.0]);
                assert_eq!(lod, 0);
            }
            other => panic!("unexpected {other:?}"),
        }
        let args: Vec<String> = ["--unit", "MU101", "--payload", "0x0121", "--eye", "1,2,3", "--lod", "1"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        match parse(&args).unwrap() {
            DebugCmd::Sandbox3d { unit, payload, eye, lod } => {
                assert_eq!(unit, "MU101");
                assert_eq!(payload, 0x0121);
                assert_eq!(eye, [1.0, 2.0, 3.0]);
                assert_eq!(lod, 1);
            }
            other => panic!("unexpected {other:?}"),
        }
        let bad: Vec<String> = ["--bogus"].iter().map(|s| s.to_string()).collect();
        assert!(parse(&bad).is_err());
    }
}
