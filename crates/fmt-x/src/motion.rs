//! 真实 CEffect **motion 关键帧**（`oe130A01_motion_0.x` / `oe130A02_motion_0.x` / `oe521A01..06_motion_0.x`；
//! `xof 0303bin 0032` 的 `AnimationSet`）的只读解析 + 纯函数采样（docs/223）。
//!
//! 实测结构（8 个真实文件，见 `tests/motion.rs`）：
//! * `AnimationSet`：`oe130A02`、`oe130A01` 各 **1 个 Animation**；`oe521A01/02/03` 的 **1 个 AnimationSet 里
//!   含 3 个 Animation**（每个 Animation 的 `Ref` 指向 `.x` 里一个同名 `Frame`：`oe521U_00_1..9`）；
//!   `oe521A04/05/06` 各 1 个 Animation。**不是 3 个 AnimationSet**。
//! * 每个 `Animation` 下 `AnimationKey` 按 keyType 升序排列：
//!   `0` = rotation（4 floats，四元数 **文件顺序 `(w, x, y, z)`**；见下）、`1` = scale（3 floats）、
//!   `2` = translation（3 floats）。
//! * 每个 `AnimationKey` 的数据顺序：`IntList(4) = [keyType, nKeys, 0, nValuesPerKey]` →
//!   `FloatList(nValues) = 首帧(t=0)的值` → 重复 `nKeys-1` 次 `IntList(2) = [time_ms, nValues]` +
//!   `FloatList(nValues)`。时间单位毫秒，本模块统一换算为**秒**。
//! * 关键帧数值是 **Frame 局部变换（绝对姿势）**，不是相对静态网格的增量：实测
//!   `oe521A01_0.x` 的 `FrameTransformMatrix`（3×3 + 平移行）与 `oe521A01_motion_0.x` 的 t=0
//!   rotation/scale/translation 完全一致；`oe130A01/02_0.x` 的静态矩阵是零占位。因此应用 motion 时
//!   必须用**未烘焙 Frame 矩阵的局部网格**（`xof::load_static_x_animated`）+ 关键帧矩阵，不能把
//!   关键帧矩阵乘在已烘焙的静态网格上（会双重变换）。
//! * 旋转矩阵约定：四元数 `(w,x,y,z)` 按 D3D 列向量公式生成 3×3，`scale` 乘**矩阵的行**（实测
//!   `oe521A04` t=0 的 `scale=[3.8151,3.8151,1.0]` 与静态矩阵三行范数 `[3.82,3.815,1.0]` 一致），
//!   平移在第 4 行；与 `xof::Mat::point` 的行向量约定一致（`p' = p * M`）。
//! * 采样：`t <= 首帧`（含负 t / NaN）→ 首值；区间线性插值；`t >= 末帧`（含 +∞）→ 末值（**不循环**，
//!   对应 `AnimationOptions = [1, 0]` 的 openclosed=1 夹末帧；时间尺度 tick×0.001=秒，无 348 等倍率）。
//!   rotation 用 shortest-arc **nlerp** 再归一化（与 slerp 同端点/同路径，角速度略有差异，非逐位复刻）。
//!
//! 边界：本模块只做解析/采样，不读容器、不依赖 GPU、不做缓动/循环/多层混合/粒子。

use crate::xof::{XFile, XNode, XValue};
use crate::XError;

/// `AnimationKey` keyType = 0：rotation（4 floats，四元数 `(w,x,y,z)`）。
pub const MOTION_KEY_ROTATION: u32 = 0;
/// `AnimationKey` keyType = 1：scale（3 floats）。
pub const MOTION_KEY_SCALE: u32 = 1;
/// `AnimationKey` keyType = 2：translation（3 floats）。
pub const MOTION_KEY_TRANSLATION: u32 = 2;

/// rotation 关键帧：`time` 秒；`quat` 为文件顺序 `(w, x, y, z)`（未强制单位化，采样/建矩阵时归一化）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuatKey {
    pub time: f32,
    pub quat: [f32; 4],
}

/// scale / translation 关键帧：`time` 秒；`value` 为 3 分量。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3Key {
    pub time: f32,
    pub value: [f32; 3],
}

/// 一个 `Animation`：绑定到一个 `Frame`（`target_frame`）的三条关键帧轨道。
/// 同一个 `AnimationSet` 内的多个 `Animation` 由同一个播放器时钟（`t` 秒）同时采样。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MotionAnimation {
    /// `Ref` 指向的 `Frame` 名（如 `oe521U_00_1`）。
    pub target_frame: String,
    /// 关键帧旋转（可能为空 = 未提供该轨道，采样时回退单位四元数）。
    pub rotation: Vec<QuatKey>,
    /// 关键帧缩放（可能为空 = 未提供，回退 `[1,1,1]`）。
    pub scale: Vec<Vec3Key>,
    /// 关键帧平移（可能为空 = 未提供，回退 `[0,0,0]`）。
    pub translation: Vec<Vec3Key>,
    /// `AnimationOptions[0] == 1`（真实 8 文件均为 `[1, 0]` → open closed，非循环：播放到末帧后保持）。
    pub open_closed: bool,
}

impl MotionAnimation {
    /// 三条轨道里的最大末帧时间（秒）；空轨道忽略，全空为 0。
    pub fn duration(&self) -> f32 {
        let mut d = 0.0f32;
        if let Some(k) = self.rotation.last() {
            d = d.max(k.time);
        }
        if let Some(k) = self.scale.last() {
            d = d.max(k.time);
        }
        if let Some(k) = self.translation.last() {
            d = d.max(k.time);
        }
        d
    }

    /// 该 Frame 的 scale 峰值（三分量各自最大；空轨道按 1.0）。展示归一化用。
    pub fn peak_scale(&self) -> [f32; 3] {
        let mut peak = [1.0f32; 3];
        if self.scale.is_empty() {
            return peak;
        }
        // 首个关键帧作初值，之后取分量最大（非负；若真实数据含负值仍取数值最大用于归一化）。
        peak = self.scale[0].value;
        for k in &self.scale[1..] {
            for i in 0..3 {
                if k.value[i] > peak[i] {
                    peak[i] = k.value[i];
                }
            }
        }
        for p in &mut peak {
            if !p.is_finite() || *p < 0.0 {
                *p = 1.0;
            }
        }
        peak
    }

    /// 在 `t_sec` 秒采样该 Frame 的局部变换（三条轨道共用同一 `t`）。
    pub fn sample(&self, t_sec: f32) -> MotionSample {
        MotionSample {
            rotation: sample_quat(&self.rotation, t_sec).unwrap_or([1.0, 0.0, 0.0, 0.0]),
            scale: sample_vec3(&self.scale, t_sec).unwrap_or([1.0, 1.0, 1.0]),
            translation: sample_vec3(&self.translation, t_sec).unwrap_or([0.0, 0.0, 0.0]),
        }
    }
}

/// 一个 `AnimationSet`（真实文件里名字 = 资源名，如 `oe521A01`）。`animations` 顺序 = 文件顺序。
#[derive(Debug, Clone, PartialEq)]
pub struct MotionSet {
    pub name: String,
    pub animations: Vec<MotionAnimation>,
}

impl MotionSet {
    /// 按 `Frame` 名找对应 Animation（精确匹配）。
    pub fn animation_for_frame(&self, frame: &str) -> Option<&MotionAnimation> {
        self.animations.iter().find(|a| a.target_frame == frame)
    }

    /// 整个 set 的播放时长 = 各 Animation 末帧最大值（秒）。
    pub fn duration(&self) -> f32 {
        self.animations
            .iter()
            .map(MotionAnimation::duration)
            .fold(0.0f32, f32::max)
    }

    /// 全部 Animation 的 scale 三分量各自峰值（空 → [1,1,1]）。
    pub fn peak_scale(&self) -> [f32; 3] {
        let mut peak = [1.0f32; 3];
        let mut first = true;
        for a in &self.animations {
            if a.scale.is_empty() {
                continue;
            }
            let p = a.peak_scale();
            if first {
                peak = p;
                first = false;
            } else {
                for i in 0..3 {
                    peak[i] = peak[i].max(p[i]);
                }
            }
        }
        peak
    }
}

/// 一个 motion `.x` 文件的解析结果（真实 8 文件各恰含 1 个 `AnimationSet`）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MotionFile {
    pub sets: Vec<MotionSet>,
}

impl MotionFile {
    /// 第一个 AnimationSet（真实文件唯一）。
    pub fn first_set(&self) -> Option<&MotionSet> {
        self.sets.first()
    }
}

/// 采样得到的局部姿势（`rotation` 文件顺序 `(w,x,y,z)`；`scale`/`translation` 3 分量）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionSample {
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
    pub translation: [f32; 3],
}

impl MotionSample {
    /// 单位姿势：rotation 单位四元数、scale=1、translation=0。
    pub const IDENTITY: Self = Self {
        rotation: [1.0, 0.0, 0.0, 0.0],
        scale: [1.0, 1.0, 1.0],
        translation: [0.0, 0.0, 0.0],
    };

    /// 局部 4×4 行主序仿射矩阵（第 4 行 = 平移；`p' = p * M`，与 `rt_gfx::Mat4`/`xof::Mat` 一致）：
    /// 前 3 行 = `scale[i] × R[i]`，R 由四元数 `(w,x,y,z)` 按 D3D 列向量公式生成。
    pub fn local_matrix(&self) -> [[f32; 4]; 4] {
        let [w, x, y, z] = normalize_quat(self.rotation).unwrap_or([1.0, 0.0, 0.0, 0.0]);
        let r = [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - z * w),
                2.0 * (x * z + y * w),
            ],
            [
                2.0 * (x * y + z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - x * w),
            ],
            [
                2.0 * (x * z - y * w),
                2.0 * (y * z + x * w),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ];
        let mut m = [[0.0f32; 4]; 4];
        for i in 0..3 {
            let s = if self.scale[i].is_finite() { self.scale[i] } else { 1.0 };
            for j in 0..3 {
                m[i][j] = r[i][j] * s;
            }
        }
        for i in 0..3 {
            m[3][i] = if self.translation[i].is_finite() {
                self.translation[i]
            } else {
                0.0
            };
        }
        m[3][3] = 1.0;
        m
    }
}

// ---------------------------------------------------------------------------
// 解析
// ---------------------------------------------------------------------------

/// 从已解析的 xof 节点树提取全部 `AnimationSet`（严格校验真实 motion 结构）。
pub fn extract_motion_keys(file: &XFile) -> Result<MotionFile, XError> {
    let mut sets = Vec::new();
    for node in &file.nodes {
        if node.kind == "AnimationSet" {
            sets.push(extract_set(node)?);
        }
    }
    if sets.is_empty() {
        return Err(XError::new("xof 节点树里没有 AnimationSet（不是 motion 文件？）"));
    }
    Ok(MotionFile { sets })
}

/// 一步：解析 `xof 0303bin 0032` 字节 + 提取 motion 关键帧。
pub fn parse_motion_x(bytes: &[u8]) -> Result<MotionFile, XError> {
    let file = crate::xof::parse_xof(bytes)?;
    extract_motion_keys(&file)
}

fn extract_set(node: &XNode) -> Result<MotionSet, XError> {
    let name = node.name.clone().unwrap_or_default();
    if name.trim().is_empty() {
        return Err(XError::new("AnimationSet 缺名称"));
    }
    let mut animations = Vec::new();
    for c in &node.children {
        if c.kind == "Animation" {
            animations.push(extract_animation(&name, c)?);
        }
    }
    if animations.is_empty() {
        return Err(XError::new(format!("AnimationSet {name}: 没有任何 Animation 节点")));
    }
    Ok(MotionSet { name, animations })
}

fn extract_animation(set: &str, node: &XNode) -> Result<MotionAnimation, XError> {
    let target_frame = node
        .children
        .iter()
        .find(|c| c.kind == "Ref")
        .and_then(|c| {
            // 二进制 xof 的 `Ref { <frame name> }` 把名字放在 Str 值里；文本编码可能放在 name。
            c.name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    c.values.iter().find_map(|v| match v {
                        XValue::Str(s) => Some(s.trim_end_matches('\0').to_owned()),
                        _ => None,
                    })
                })
        })
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| XError::new(format!("AnimationSet {set}: Animation 缺 Ref 目标 Frame")))?;
    let mut anim = MotionAnimation {
        target_frame: target_frame.clone(),
        ..MotionAnimation::default()
    };
    let ctx = format!("AnimationSet {set} → Animation({target_frame})");
    let mut last_type: Option<u32> = None;
    let mut saw_key = false;
    for c in &node.children {
        match c.kind.as_str() {
            "AnimationOptions" => {
                if let Some(XValue::IntList(xs)) = c.values.first() {
                    if let Some(&v) = xs.first() {
                        anim.open_closed = v == 1;
                    }
                }
            }
            "AnimationKey" => {
                saw_key = true;
                let (key_type, keys) = parse_animation_key(&ctx, c)?;
                if let Some(prev) = last_type {
                    if key_type <= prev {
                        return Err(XError::new(format!(
                            "{ctx}: AnimationKey 类型须按 0/1/2 严格升序（{prev} 之后出现 {key_type}）"
                        )));
                    }
                }
                last_type = Some(key_type);
                match key_type {
                    MOTION_KEY_ROTATION => {
                        anim.rotation = keys
                            .into_iter()
                            .map(|(time, v)| QuatKey {
                                time,
                                quat: [v[0], v[1], v[2], v[3]],
                            })
                            .collect();
                    }
                    MOTION_KEY_SCALE => {
                        anim.scale = keys
                            .into_iter()
                            .map(|(time, v)| Vec3Key {
                                time,
                                value: [v[0], v[1], v[2]],
                            })
                            .collect();
                    }
                    MOTION_KEY_TRANSLATION => {
                        anim.translation = keys
                            .into_iter()
                            .map(|(time, v)| Vec3Key {
                                time,
                                value: [v[0], v[1], v[2]],
                            })
                            .collect();
                    }
                    other => {
                        return Err(XError::new(format!(
                            "{ctx}: 未知 AnimationKey keyType={other}（只支持 0=rotation/1=scale/2=translation）"
                        )));
                    }
                }
            }
            _ => {}
        }
    }
    if !saw_key {
        return Err(XError::new(format!("{ctx}: 没有 AnimationKey")));
    }
    Ok(anim)
}

/// 解析一个 `AnimationKey` 节点 → `(keyType, [(time_sec, values)])`。严格校验布局/数量/时间升序。
fn parse_animation_key(ctx: &str, node: &XNode) -> Result<(u32, Vec<(f32, Vec<f32>)>), XError> {
    let err = |msg: String| XError::new(format!("{ctx}: AnimationKey {msg}"));
    let header = match node.values.first() {
        Some(XValue::IntList(v)) if v.len() == 4 => v,
        _ => return Err(err("首项须为长度 4 的 IntList（keyType,nKeys,zero,nValuesPerKey）".into())),
    };
    let key_type = header[0];
    let n_keys = header[1];
    let zero_flag = header[2];
    let n_vals = header[3];
    let expected_vals = match key_type {
        MOTION_KEY_ROTATION => 4u32,
        MOTION_KEY_SCALE | MOTION_KEY_TRANSLATION => 3u32,
        other => return Err(err(format!("keyType={other} 非法（只支持 0/1/2）"))),
    };
    if n_vals != expected_vals {
        return Err(err(format!(
            "keyType={key_type} 的 nValuesPerKey={n_vals} ≠ {expected_vals}"
        )));
    }
    if zero_flag != 0 {
        return Err(err(format!("zero flag={zero_flag}（零值压缩 key）不受支持，真实数据均为 0")));
    }
    if n_keys == 0 {
        return Err(err("nKeys=0".into()));
    }
    let expected_entries = 2 + 2 * (n_keys as usize - 1);
    if node.values.len() != expected_entries {
        return Err(err(format!(
            "数据项数 {} ≠ 2 + 2×(nKeys-1) = {expected_entries}（nKeys={n_keys}）",
            node.values.len()
        )));
    }
    let first = match &node.values[1] {
        XValue::FloatList(v) if v.len() == n_vals as usize => v,
        XValue::FloatList(v) => {
            return Err(err(format!(
                "首帧 FloatList 长度 {} ≠ nValuesPerKey={n_vals}（nKeys={n_keys}）",
                v.len()
            )));
        }
        _ => return Err(err("第 2 项须为首帧 FloatList".into())),
    };
    if first.iter().any(|x| !x.is_finite()) {
        return Err(err("首帧含非有限值（NaN/Inf）".into()));
    }
    let mut keys: Vec<(f32, Vec<f32>)> = Vec::with_capacity(n_keys as usize);
    keys.push((0.0, first.clone()));
    let mut prev_ms = 0u32;
    for i in 0..(n_keys as usize - 1) {
        let ti = &node.values[2 + 2 * i];
        let vi = &node.values[3 + 2 * i];
        let (t_ms, count) = match ti {
            XValue::IntList(v) if v.len() == 2 => (v[0], v[1]),
            XValue::IntList(v) => {
                return Err(err(format!(
                    "第 {} 个 (time,nValues) IntList 长度 {} ≠ 2（nKeys={n_keys}）",
                    i + 1,
                    v.len()
                )));
            }
            _ => return Err(err(format!("第 {} 帧缺少 [time,nValues] IntList", i + 1))),
        };
        if count != n_vals {
            return Err(err(format!(
                "第 {} 帧 nValues={count} ≠ keyType 的 {n_vals}",
                i + 1
            )));
        }
        if t_ms <= prev_ms {
            return Err(err(format!(
                "时间须严格升序：第 {} 帧 time={t_ms} 不大于前一帧 {prev_ms}",
                i + 1
            )));
        }
        prev_ms = t_ms;
        let vals = match vi {
            XValue::FloatList(v) if v.len() == n_vals as usize => v,
            XValue::FloatList(v) => {
                return Err(err(format!(
                    "第 {} 帧 FloatList 长度 {} ≠ {n_vals}",
                    i + 1,
                    v.len()
                )));
            }
            _ => return Err(err(format!("第 {} 帧缺少 FloatList 值", i + 1))),
        };
        if vals.iter().any(|x| !x.is_finite()) {
            return Err(err(format!("第 {} 帧含非有限值（NaN/Inf）", i + 1)));
        }
        // 毫秒 → 秒（tick × 0.001 = 秒；无其它倍率）。
        keys.push(((t_ms as f64 / 1000.0) as f32, vals.clone()));
    }
    Ok((key_type, keys))
}

// ---------------------------------------------------------------------------
// 采样
// ---------------------------------------------------------------------------

trait TimedKey {
    fn key_time(&self) -> f32;
}

impl TimedKey for QuatKey {
    fn key_time(&self) -> f32 {
        self.time
    }
}

impl TimedKey for Vec3Key {
    fn key_time(&self) -> f32 {
        self.time
    }
}

/// 定位 `t` 所在区间：返回 `(下标 a, 下标 b, 区间内比例 u)`。
/// `t <= 首帧`（负 t、NaN）→ 首帧；`t >= 末帧`（+∞）→ 末帧；空轨道 → None。
fn bracket<T: TimedKey>(keys: &[T], t: f32) -> Option<(usize, usize, f32)> {
    let n = keys.len();
    if n == 0 {
        return None;
    }
    let first = keys[0].key_time();
    let last = keys[n - 1].key_time();
    if !(t > first) {
        // t <= first、负值、NaN 都落在这里：安全返回首值。
        return Some((0, 0, 0.0));
    }
    if t >= last {
        // 末帧及之后（含 +∞）：夹到末帧（不循环）。
        return Some((n - 1, n - 1, 0.0));
    }
    let mut i = 0usize;
    while i + 1 < n && keys[i + 1].key_time() <= t {
        i += 1;
    }
    if i + 1 >= n {
        return Some((n - 1, n - 1, 0.0));
    }
    let a = keys[i].key_time();
    let b = keys[i + 1].key_time();
    let span = b - a;
    let u = if span > 0.0 {
        ((t - a) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((i, i + 1, u))
}

/// 采样 3 分量轨道（scale / translation）：首帧前→首值，区间线性插值，末帧后→末值；NaN/负 t→首值。
/// 空轨道返回 None（调用方回退默认值）。非有限关键帧值按默认值兜底（解析器已经拒绝非有限值）。
pub fn sample_vec3(keys: &[Vec3Key], t: f32) -> Option<[f32; 3]> {
    let (ia, ib, u) = bracket(keys, t)?;
    let a = keys[ia].value;
    if ia == ib {
        return Some(a);
    }
    let b = keys[ib].value;
    Some([
        a[0] + (b[0] - a[0]) * u,
        a[1] + (b[1] - a[1]) * u,
        a[2] + (b[2] - a[2]) * u,
    ])
}

/// 采样旋转轨道（四元数 `(w,x,y,z)`）：首帧前→首值，末帧后→末值；区间用 shortest-arc nlerp
/// （若两键点积 < 0 先翻转后键，取短弧），再归一化返回；NaN/负 t→首值。空轨道返回 None。
pub fn sample_quat(keys: &[QuatKey], t: f32) -> Option<[f32; 4]> {
    let (ia, ib, u) = bracket(keys, t)?;
    let a = keys[ia].quat;
    if ia == ib {
        return Some(a);
    }
    let mut b = keys[ib].quat;
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    if dot < 0.0 {
        for x in &mut b {
            *x = -*x;
        }
    }
    let mut q = [
        a[0] + (b[0] - a[0]) * u,
        a[1] + (b[1] - a[1]) * u,
        a[2] + (b[2] - a[2]) * u,
        a[3] + (b[3] - a[3]) * u,
    ];
    if let Some(n) = normalize_quat(q) {
        q = n;
    } else {
        return normalize_quat(a);
    }
    Some(q)
}

/// 归一化四元数 `(w,x,y,z)`；长度非有限/≈0 返回 None（调用方回退单位四元数）。
fn normalize_quat(q: [f32; 4]) -> Option<[f32; 4]> {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n.is_finite() && n > 1e-12 {
        Some([q[0] / n, q[1] / n, q[2] / n, q[3] / n])
    } else {
        None
    }
}
