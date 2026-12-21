//! `.mox` 薄 schema（docs/180 §4.2/§4.3）：**只读** `fmt_tbl::Iidx` 容器里的
//! `[Mesh]` / `[Description]` / `[Motion]` / `[LOD]` 段，不重造 IIDX 解析。
//!
//! 真实样本 `ou02A.mox`（幸运星，MU100→UN1001）：
//! `[Mesh] #Num=5, #0..#4=ou02A_0.x..ou02A_4.x, #Frame=ou02A_frame.x`；
//! `[Description] Mode=0 Cull=3 Specular=1 Overwrite=0 Gouraud=1 Light=1`；
//! `[Motion] #Num=0`；`[LOD] #0..#3, #100..#103`。`ou02A_4.x` 只有 16B xof 头（空模型）。
//!
//! 注意：`[Mesh]` 的键名是 `Num` / `0`..（IIDX 把 `#Num` 存成名字键、`#0` 存成 ordinal 0）；
//! 这里用 `get_int("Mesh","Num")` / `get_str("Mesh", &i.to_string())`。缺段/缺键按 0/None
//! 容忍（别的 `.mox` 如场景对象 `ob41.mox` 可能没有某些键），但读到的类型不符由 IIDX 处理。
//!
//! 粒子图集（真实样本 `oe050A03.mox`）：`[Anim_0]`（`Num=16`,`Loop=0`）+ `[Mesh]`（`Num=16`,
//! `Tex=oe050U00.bmp`）仍是 IIDX 容器，但不是静态 `.x` 网格。实测 `[Mesh]` ordinal 每帧占 10 个
//! 槽位（`#0..#5`、`#10..#15`、…、`#150..#155`，共 16 帧），前 4 个是 UV 矩形、后 2 个是宽高；
//! `[Anim_0]` 的 `#100..#115` 为每帧 0.064 秒。这里只按这个**已实测的布局**严格解析，布局不符
//! 返回 `particle_atlas = None`（静态网格与公告板调用方完全不受影响）。
//!
//! 真实 A03 还是粒子发射器（docs/226）：`[Emitter] Num=1` / `[Particle] Num=1` 的 type 0 模板。
//! 该布局同样在这里严格解析成 [`MoxParticleEmitterSpec`] / [`MoxParticleSpec`]（挂在
//! [`MoxParticleAtlas::emitter`] / [`MoxParticleAtlas::particle`]）；type 非 0 / 字段缺失或非法 /
//! `Num != 1` 时对应字段为 `None`，不影响旧的图集元数据与既有 mox/公告板 API。
//! 真实 `oe050A03`：interval `0.125`s、radius 随机幅度 `75`、基准 `0`、两随机角 `360°`/`360°`；
//! 粒子 fade_in `0.0` / hold `0.45` / fade_out `0.55`，初缩放抖动/缩放速度/速度/角度全 0
//! → 每个粒子出生后**静止**在各自随机点独立播图集。

use fmt_tbl::Iidx;

use crate::XError;

/// `[Description]`：模型渲染描述标志（原样保存整数值；语义见 docs/180 §5 未定项）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoxDescription {
    /// `Mode`
    pub mode: u32,
    /// `Cull`（真实值 3 / 1；**不要**直接喂给 wgpu 枚举，映射待实测）
    pub cull: u32,
    /// `Specular`（0/1）
    pub specular: u32,
    /// `Overwrite`（0/1）
    pub overwrite: u32,
    /// `Gouraud`（0/1）
    pub gouraud: u32,
    /// `Light`（0/1：是否启用 D3D8 光照）
    pub light: u32,
}

/// 解析后的 `.mox` 视图。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoxFile {
    /// `[Mesh] #0..#(Num-1)` 的 `.x` 文件名（按 ordinal 升序；真实 `ou02A` 有 5 个）。
    ///
    /// 公告板 / CFlare 的 mox（`ob20A.mox` / `ob60A.mox` 等全库 25 个带 `[Mesh] Tex` 的 mox）
    /// 的 `#0..#5` 是 UV 矩形 + 世界宽高（见 [`Self::quad`]），**不是网格文件名**；这类 mox 这里为空。
    pub mesh_names: Vec<String>,
    /// `[Mesh] Tex`：单贴图 mox（行星公告板 `ob20A_0.dds`、CFlare 光斑 `ob60A.bmp`）的贴图名。
    ///
    /// 普通单位网格 mox 没有这个键（贴图名在 `.x` 的 Material 里）。实测 `ob20A.mox`
    /// 的 `[Mesh]` 只有 `Num=1` + `Tex=ob20A_0.dds` + 6 个数值 ordinal，因此 `parse_mox`
    /// 在存在 `Tex` 时把 ordinal 留给 [`Self::quad`]、`mesh_names` 留空（全库 25 个带 `Tex`
    /// 的 mox 全是这个布局，无一同时带真实网格名）。
    pub tex: Option<String>,
    /// `[Mesh]` 段实测的 6 个无名 ordinal `#0..#5`（公告板 / CFlare 专用；语义**未证**）：
    /// * `ob20A.mox`（行星）= `0, 0, 1, 1, 5000, 5000`
    /// * `ob60A.mox`（CFlare）= `0, 0, 1, 1, 60000, 30000`
    ///
    /// 前 4 个看起来像 UV 矩形（0,0,1,1），后 2 个像公告板世界宽高；本 crate 只原样解析，
    /// 不替调用方下语义结论。普通单位 mox 没有这 6 个 ordinal → `None`。
    /// 粒子图集 `oe050A03.mox` 也有前 6 个数值槽（第一帧 UV/宽高）；调用方应先看
    /// [`Self::particle_atlas`]。
    pub quad: Option<[f32; 6]>,
    /// 粒子图集（仅当实测的 `[Anim_0]` + `[Mesh] Tex` 布局严格成立时 = Some）。
    pub particle_atlas: Option<MoxParticleAtlas>,
    /// `[Mesh] #Frame` 的 frame 树 `.x` 文件名（可能为 None）。
    pub frame_name: Option<String>,
    /// `[Motion] #Num`（真实 `ou02A`=0；静态首里程碑只要求 0）。
    pub motion_count: u32,
    /// `[Description]` 六个标志。
    pub description: MoxDescription,
    /// `[LOD]` 的 `(ordinal, 文本)`（原始保留；首里程碑不使用 LOD 选择）。
    pub lod: Vec<(u32, String)>,
}

/// 粒子图集的一帧（真实 `oe050A03.mox` `[Mesh] #(10*f)..#(10*f+5)`）。
#[derive(Debug, Clone, PartialEq)]
pub struct MoxParticleAtlasFrame {
    /// UV 矩形 `[u0, v0, u1, v1]`（归一化 0..1；真实 4×4 图集按行优先）。
    pub uv: [f32; 4],
    /// 该帧名义宽高（世界单位；真实每帧 150×150）。
    pub size: [f32; 2],
    /// 该帧展示时长（秒；真实 `[Anim_0] #100..#115` 全为 0.064）。
    pub duration: f32,
}

/// `[Emitter]` type 0：真实 `oe050A03.mox` 的粒子发射器字段（ordinal `#0..#13`，全部原样保留）。
///
/// 语义按只读逆向（docs/226）：每 `interval` 秒发射 1 个粒子；位置在效果原点局部球内，
/// 半径 = `radius_base + rand·radius_random`，方向由 `euler_random_deg` 两个随机角在 `[0, 范围]`
/// 内取欧拉旋转作用于 `(0, 0, r)`。`[0, 范围]` 是 `rand ∈ [0,1)` 的约定。
/// `translation_jitter` / `secondary_*`（第二向量）真实值全 0，本 crate 只原样解析。
#[derive(Debug, Clone, PartialEq)]
pub struct MoxParticleEmitterSpec {
    /// `#0` 类型（只支持 0；真实 0）。
    pub kind: u32,
    /// `#1` Particle 模板下标（只支持 0；真实 0）。
    pub particle_template: u32,
    /// `#2` 发射间隔（秒；真实 0.125）。
    pub interval: f32,
    /// `#3` `Frame` 名（真实为空串）。
    pub frame: String,
    /// `#4` 半径随机幅度（世界单位；真实 75）。
    pub radius_random: f32,
    /// `#5` 半径基准（世界单位；真实 0）。
    pub radius_base: f32,
    /// `#6`/`#7` 随机欧拉角范围（度；真实 360 / 360）。
    pub euler_random_deg: [f32; 2],
    /// `#8` 第二向量平移（真实 (0,0,0)）。
    pub translation_jitter: [f32; 3],
    /// `#9` 第二向量随机长度（真实 0）。
    pub secondary_length_random: f32,
    /// `#10` 第二向量长度基准（真实 0）。
    pub secondary_length_base: f32,
    /// `#11`/`#12` 第二向量随机角（度；真实 360 / 360）。
    pub secondary_random_deg: [f32; 2],
    /// `#13` 局部空间标志（真实 0 = 世界空间）。
    pub local_space: bool,
}

/// `[Particle]` type 0：真实 `oe050A03.mox` 的粒子模板字段（ordinal `#0..#14`，全部原样保留）。
///
/// 真实 A03 的 `fade_in=0.0`、`hold=0.45`、`fade_out=0.55`（粒子寿命 1.0s）；
/// `scale_jitter` / `scale_speed` / `speed_*` / `spin_*` / `angle_*` 全 0 → 出生后位置/朝向/尺寸静止。
#[derive(Debug, Clone, PartialEq)]
pub struct MoxParticleSpec {
    /// `#0` 类型（只支持 0；真实 0）。
    pub kind: u32,
    /// `#1` 动画下标（`Anim_0` = 0；真实 0，本解析只支持 0）。
    pub animation: u32,
    /// `#2` 淡入时长（秒；真实 0.0）。
    pub fade_in: f32,
    /// `#3` 满亮保持时长（秒；真实 0.45）。
    pub hold: f32,
    /// `#4` 保持时长抖动（秒；真实 0）。
    pub hold_jitter: f32,
    /// `#5` 淡出时长（秒；真实 0.55）。
    pub fade_out: f32,
    /// `#6` 淡出时长抖动（秒；真实 0）。
    pub fade_out_jitter: f32,
    /// `#7` 初缩放抖动（真实 (0,0,0)）。
    pub scale_jitter: [f32; 3],
    /// `#8` 缩放速度（真实 (0,0,0)）。
    pub scale_speed: [f32; 3],
    /// `#9` 速度基准（真实 0）。
    pub speed_base: f32,
    /// `#10` 速度随机幅度（真实 0）。
    pub speed_random: f32,
    /// `#11` 自旋基准（真实 0；与 `#12` 的“自旋 vs 角度”拆分未逐条证实，值原样保留）。
    pub spin_base: f32,
    /// `#12` 自旋随机幅度（真实 0）。
    pub spin_random: f32,
    /// `#13` 基础角（度；真实 (0,0,0)）。
    pub angle_base_deg: [f32; 3],
    /// `#14` 角随机范围（度；真实 (0,0,0)）。
    pub angle_random_deg: [f32; 3],
}

/// 真实 `oe050A03.mox` 的粒子图集元数据（图集帧 + 可选 type0 发射器/粒子模板字段）。
#[derive(Debug, Clone, PartialEq)]
pub struct MoxParticleAtlas {
    /// `[Mesh] Tex`（真实 `oe050U00.bmp`，256×256 24bpp，4×4 格）。
    pub texture: String,
    /// 图集帧，按 `[Mesh]` ordinal 行优先顺序。
    pub frames: Vec<MoxParticleAtlasFrame>,
    /// `[Anim_0] Loop`（真实 0 = 非循环；播放端夹末帧）。
    pub looped: bool,
    /// `[Emitter]` type 0 字段（真实 A03 = Some；type 非 0 / Num≠1 / 字段缺失非法 = None）。
    pub emitter: Option<MoxParticleEmitterSpec>,
    /// `[Particle]` type 0 字段（真实 A03 = Some；否则 None）。
    pub particle: Option<MoxParticleSpec>,
}

fn u32_key(iidx: &Iidx<'_>, section: &str, key: &str) -> u32 {
    iidx.get_int(section, key)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0)
}

/// 取 ordinal 浮点字段；缺失/非数字/非有限 → None。
fn ordinal_f32(iidx: &Iidx<'_>, section: &str, id: u32) -> Option<f32> {
    iidx.get_by_id_str(section, id)?
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|x| x.is_finite())
}

/// 取 ordinal 无符号整型字段；缺失/非整数 → None。
fn ordinal_u32(iidx: &Iidx<'_>, section: &str, id: u32) -> Option<u32> {
    iidx.get_by_id_str(section, id)?.trim().parse::<u32>().ok()
}

/// 取 `"x,y,z"` 三分量（真实 mox 的向量字段形态）；必须恰好 3 段且全有限。
fn ordinal_vec3(iidx: &Iidx<'_>, section: &str, id: u32) -> Option<[f32; 3]> {
    let raw = iidx.get_by_id_str(section, id)?;
    let mut parts = raw.split(',');
    let mut out = [0.0f32; 3];
    for slot in &mut out {
        *slot = parts
            .next()?
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|x| x.is_finite())?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(out)
}

/// 严格解析 `[Emitter] Num=1` 的 type 0 模板（真实 `oe050A03.mox`）。
/// 只支持 type 0、单模板（`particle_template == 0`）；任何字段缺失/非法 → None。
fn parse_particle_emitter_type0(iidx: &Iidx<'_>) -> Option<MoxParticleEmitterSpec> {
    if iidx.get_int("Emitter", "Num")? != 1 {
        return None;
    }
    let kind = ordinal_u32(iidx, "Emitter", 0)?;
    if kind != 0 {
        return None;
    }
    let particle_template = ordinal_u32(iidx, "Emitter", 1)?;
    if particle_template != 0 {
        return None;
    }
    let interval = ordinal_f32(iidx, "Emitter", 2)?;
    if interval <= 0.0 {
        return None;
    }
    let frame = iidx.get_by_id_str("Emitter", 3)?;
    let radius_random = ordinal_f32(iidx, "Emitter", 4)?;
    let radius_base = ordinal_f32(iidx, "Emitter", 5)?;
    if radius_random < 0.0 || radius_base < 0.0 {
        return None;
    }
    let e0 = ordinal_f32(iidx, "Emitter", 6)?;
    let e1 = ordinal_f32(iidx, "Emitter", 7)?;
    if e0 < 0.0 || e1 < 0.0 {
        return None;
    }
    let translation_jitter = ordinal_vec3(iidx, "Emitter", 8)?;
    let secondary_length_random = ordinal_f32(iidx, "Emitter", 9)?;
    let secondary_length_base = ordinal_f32(iidx, "Emitter", 10)?;
    if secondary_length_random < 0.0 || secondary_length_base < 0.0 {
        return None;
    }
    let s0 = ordinal_f32(iidx, "Emitter", 11)?;
    let s1 = ordinal_f32(iidx, "Emitter", 12)?;
    if s0 < 0.0 || s1 < 0.0 {
        return None;
    }
    let local_space_flag = ordinal_u32(iidx, "Emitter", 13)?;
    if local_space_flag > 1 {
        return None;
    }
    Some(MoxParticleEmitterSpec {
        kind,
        particle_template,
        interval,
        frame,
        radius_random,
        radius_base,
        euler_random_deg: [e0, e1],
        translation_jitter,
        secondary_length_random,
        secondary_length_base,
        secondary_random_deg: [s0, s1],
        local_space: local_space_flag != 0,
    })
}

/// 严格解析 `[Particle] Num=1` 的 type 0 模板（真实 `oe050A03.mox`）。
/// 只支持 type 0、`Anim_0`（下标 0）；任何字段缺失/非法 → None。
fn parse_particle_type0(iidx: &Iidx<'_>) -> Option<MoxParticleSpec> {
    if iidx.get_int("Particle", "Num")? != 1 {
        return None;
    }
    let kind = ordinal_u32(iidx, "Particle", 0)?;
    if kind != 0 {
        return None;
    }
    let animation = ordinal_u32(iidx, "Particle", 1)?;
    if animation != 0 {
        return None;
    }
    let fade_in = ordinal_f32(iidx, "Particle", 2)?;
    let hold = ordinal_f32(iidx, "Particle", 3)?;
    let hold_jitter = ordinal_f32(iidx, "Particle", 4)?;
    let fade_out = ordinal_f32(iidx, "Particle", 5)?;
    let fade_out_jitter = ordinal_f32(iidx, "Particle", 6)?;
    if fade_in < 0.0 || hold < 0.0 || fade_out < 0.0 || hold_jitter < 0.0 || fade_out_jitter < 0.0 {
        return None;
    }
    let scale_jitter = ordinal_vec3(iidx, "Particle", 7)?;
    let scale_speed = ordinal_vec3(iidx, "Particle", 8)?;
    let speed_base = ordinal_f32(iidx, "Particle", 9)?;
    let speed_random = ordinal_f32(iidx, "Particle", 10)?;
    let spin_base = ordinal_f32(iidx, "Particle", 11)?;
    let spin_random = ordinal_f32(iidx, "Particle", 12)?;
    let angle_base_deg = ordinal_vec3(iidx, "Particle", 13)?;
    let angle_random_deg = ordinal_vec3(iidx, "Particle", 14)?;
    Some(MoxParticleSpec {
        kind,
        animation,
        fade_in,
        hold,
        hold_jitter,
        fade_out,
        fade_out_jitter,
        scale_jitter,
        scale_speed,
        speed_base,
        speed_random,
        spin_base,
        spin_random,
        angle_base_deg,
        angle_random_deg,
    })
}

/// 严格解析真实 `oe050A03.mox` 型粒子图集；任何字段缺失/非法/布局不符 → None。
fn parse_particle_atlas(iidx: &Iidx<'_>, tex: &str) -> Option<MoxParticleAtlas> {
    let frames = usize::try_from(iidx.get_int("Anim_0", "Num")?).ok()?;
    if frames == 0 || frames > 64 {
        return None;
    }
    let mesh_num = usize::try_from(iidx.get_int("Mesh", "Num")?).ok()?;
    if mesh_num != frames {
        return None;
    }
    let looped = iidx.get_int("Anim_0", "Loop").unwrap_or(0) != 0;
    let mut out = Vec::with_capacity(frames);
    for f in 0..frames {
        let base = (f as u32) * 10;
        let num = |k: u32| -> Option<f32> {
            iidx.get_by_id_str("Mesh", base + k)
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|x| x.is_finite())
        };
        let (u0, v0, u1, v1, w, h) = (num(0)?, num(1)?, num(2)?, num(3)?, num(4)?, num(5)?);
        if !(0.0..=1.0).contains(&u0)
            || !(0.0..=1.0).contains(&v0)
            || !(0.0..=1.0).contains(&u1)
            || !(0.0..=1.0).contains(&v1)
            || u1 <= u0
            || v1 <= v0
            || w <= 0.0
            || h <= 0.0
        {
            return None;
        }
        let duration = iidx
            .get_by_id_str("Anim_0", 100 + f as u32)?
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|x| x.is_finite() && *x > 0.0)?;
        out.push(MoxParticleAtlasFrame {
            uv: [u0, v0, u1, v1],
            size: [w, h],
            duration,
        });
    }
    Some(MoxParticleAtlas {
        texture: tex.to_owned(),
        frames: out,
        looped,
        emitter: parse_particle_emitter_type0(iidx),
        particle: parse_particle_type0(iidx),
    })
}

/// 解析 `.mox`（IIDX 容器）。任何容器级错误返回 [`XError`]。
pub fn parse_mox(bytes: &[u8]) -> Result<MoxFile, XError> {
    let iidx = Iidx::parse(bytes)
        .map_err(|e| XError::new(format!(".mox IIDX 解析失败：{e}")))?;
    let tex = iidx.get_str("Mesh", "Tex").filter(|s| !s.is_empty());
    let mesh_num = iidx.get_int("Mesh", "Num").unwrap_or(0);
    let mut mesh_names = Vec::new();
    // 带 `Tex` 的公告板 / CFlare mox：`#0..#5` 是公告板参数（quad），不是网格文件名。
    if mesh_num > 0 && tex.is_none() {
        for i in 0..mesh_num {
            let name = iidx
                .get_by_id_str("Mesh", i as u32)
                .ok_or_else(|| XError::new(format!(".mox [Mesh] 缺 #{i}（#Num={mesh_num}）")))?;
            mesh_names.push(name);
        }
    }
    let quad = {
        let mut q = [0.0_f32; 6];
        let mut ok = true;
        for (i, slot) in q.iter_mut().enumerate() {
            match iidx
                .get_by_id_str("Mesh", i as u32)
                .and_then(|s| s.trim().parse::<f32>().ok())
                .filter(|v| v.is_finite())
            {
                Some(v) => *slot = v,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        ok.then_some(q)
    };
    let particle_atlas = tex
        .as_deref()
        .and_then(|t| parse_particle_atlas(&iidx, t));
    let frame_name = iidx.get_str("Mesh", "Frame").filter(|s| !s.is_empty());
    let motion_count = u32_key(&iidx, "Motion", "Num");
    let description = MoxDescription {
        mode: u32_key(&iidx, "Description", "Mode"),
        cull: u32_key(&iidx, "Description", "Cull"),
        specular: u32_key(&iidx, "Description", "Specular"),
        overwrite: u32_key(&iidx, "Description", "Overwrite"),
        gouraud: u32_key(&iidx, "Description", "Gouraud"),
        light: u32_key(&iidx, "Description", "Light"),
    };
    let mut lod = Vec::new();
    for id in iidx.ids_in("LOD") {
        if let Some(text) = iidx.get_by_id_str("LOD", id) {
            lod.push((id, text));
        }
    }
    Ok(MoxFile {
        mesh_names,
        tex,
        quad,
        particle_atlas,
        frame_name,
        motion_count,
        description,
        lod,
    })
}
