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
    pub quad: Option<[f32; 6]>,
    /// `[Mesh] #Frame` 的 frame 树 `.x` 文件名（可能为 None）。
    pub frame_name: Option<String>,
    /// `[Motion] #Num`（真实 `ou02A`=0；静态首里程碑只要求 0）。
    pub motion_count: u32,
    /// `[Description]` 六个标志。
    pub description: MoxDescription,
    /// `[LOD]` 的 `(ordinal, 文本)`（原始保留；首里程碑不使用 LOD 选择）。
    pub lod: Vec<(u32, String)>,
}

fn u32_key(iidx: &Iidx<'_>, section: &str, key: &str) -> u32 {
    iidx.get_int(section, key)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0)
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
        frame_name,
        motion_count,
        description,
        lod,
    })
}
