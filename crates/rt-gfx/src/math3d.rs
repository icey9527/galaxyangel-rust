//! 最小 3D 数学：D3D8 风格的行主序 4×4 矩阵与相机辅助函数。
//!
//! # 约定（与 `docs/180` §3.2 一致）
//!
//! * [`Mat4::rows`] 是**行主序**（`rows[row][col]`），平移在最后一行。
//! * CPU 侧使用 D3D 的**行向量**约定：`v' = v * M`；组合时先 `A` 后 `B` 写
//!   `A.mul(&B)`。
//! * 矩阵**原样**上传到 WGSL 的 `mat4x4<f32>`。WGSL 的矩阵内存是列主序，
//!   所以它看到的逻辑矩阵是 CPU 矩阵的转置；因此着色器统一写
//!   `M * vec4(...)`（列向量左乘），与 CPU 行向量结果等价。
//!   不要在 CPU 再手动转置一次。
//! * 坐标/裁剪空间沿用 D3D：左手系、NDC 的 x/y ∈ [-1, 1]、z ∈ [0, 1]，
//!   NDC 的 Y 向上（视口映射才变屏幕 Y 向下）。3D 不做 2D 像素坐标那套 Y 翻转。

/// 行主序 4×4 单精度矩阵（D3D `D3DXMATRIX` 布局）。
///
/// `rows[row][col]`；平移位于 `rows[3][0..3]`。CPU 侧用行向量乘法
/// `v' = v * M`。该类型的 16 个 `f32` 按当前内存顺序直接写进 uniform，
/// WGSL 按列主序读到的逻辑矩阵是它的转置。
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mat4 {
    /// 行主序矩阵内容，`rows[row][col]`。
    pub rows: [[f32; 4]; 4],
}

impl Mat4 {
    /// 单位矩阵。
    pub const IDENTITY: Self = Self {
        rows: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    /// 从 16 个**行主序**浮点数构造矩阵（与真实 `AW_UNIT` 表里的 16 个数的顺序一致）。
    pub const fn from_rows(v: [f32; 16]) -> Self {
        Self {
            rows: [
                [v[0], v[1], v[2], v[3]],
                [v[4], v[5], v[6], v[7]],
                [v[8], v[9], v[10], v[11]],
                [v[12], v[13], v[14], v[15]],
            ],
        }
    }

    /// 行向量约定下的矩阵乘法：`(v * self) * rhs == v * (self * rhs)`。
    #[must_use]
    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [[0.0_f32; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                let mut sum = 0.0_f32;
                for k in 0..4 {
                    sum += self.rows[r][k] * rhs.rows[k][c];
                }
                out[r][c] = sum;
            }
        }
        Self { rows: out }
    }

    /// 行向量 `v * self`（4 个分量，不自动除 `w`）。
    #[must_use]
    pub fn transform_vec4(&self, v: [f32; 4]) -> [f32; 4] {
        let mut out = [0.0_f32; 4];
        for (c, slot) in out.iter_mut().enumerate() {
            let mut sum = 0.0_f32;
            for (k, vk) in v.iter().enumerate() {
                sum += *vk * self.rows[k][c];
            }
            *slot = sum;
        }
        out
    }

    /// 变换一个点（输入最后分量为 1）；若结果 `w != 0` 则做透视除法。
    ///
    /// 仿射世界矩阵/正交视图的 `w` 为 1；投影后的裁剪坐标请用
    /// [`Self::transform_vec4`] 获取未除 `w` 的齐次值。`w` 为 0 或非有限时
    /// 直接返回未除的 xyz，避免产生 NaN 扩散。
    #[must_use]
    pub fn transform_point(&self, p: [f32; 3]) -> [f32; 3] {
        let q = self.transform_vec4([p[0], p[1], p[2], 1.0]);
        if q[3] != 0.0 && q[3].is_finite() {
            [q[0] / q[3], q[1] / q[3], q[2] / q[3]]
        } else {
            [q[0], q[1], q[2]]
        }
    }

    /// 变换一个方向（`w = 0`，不含平移）；结果不自动归一化。
    #[must_use]
    pub fn transform_dir(&self, d: [f32; 3]) -> [f32; 3] {
        let q = self.transform_vec4([d[0], d[1], d[2], 0.0]);
        [q[0], q[1], q[2]]
    }

    /// 平移矩阵（行主序，平移量在最后一行）。
    #[must_use]
    pub fn translation(t: [f32; 3]) -> Self {
        let mut m = Self::IDENTITY;
        m.rows[3][0] = t[0];
        m.rows[3][1] = t[1];
        m.rows[3][2] = t[2];
        m
    }

    /// 法线矩阵：对模型矩阵 (M) 求 `(M^-1)^T`，只处理左上 3×3（法线为方向，w=0）。
    ///
    /// 返回的仍是 CPU 行主序行向量矩阵，按 `n' = n * normal_matrix` 使用；
    /// 原始行上传给 WGSL 后，着色器 `normal_world * vec4(n, 0)` 等价于标准列向量
    /// 法线变换。非均匀缩放与旋转都适用。行列式接近 0（奇异矩阵）时退回
    /// [`Self::IDENTITY`]。第 4 行/列保持单位阵的 `[0,0,0,1]`。
    #[must_use]
    pub fn normal_matrix(&self) -> Self {
        let a = &self.rows;
        // 3×3 的余子式矩阵 C。A^-1 = C^T / det，因此 (A^-1)^T = C / det。
        let c00 = a[1][1] * a[2][2] - a[1][2] * a[2][1];
        let c01 = a[1][2] * a[2][0] - a[1][0] * a[2][2];
        let c02 = a[1][0] * a[2][1] - a[1][1] * a[2][0];
        let c10 = a[0][2] * a[2][1] - a[0][1] * a[2][2];
        let c11 = a[0][0] * a[2][2] - a[0][2] * a[2][0];
        let c12 = a[0][1] * a[2][0] - a[0][0] * a[2][1];
        let c20 = a[0][1] * a[1][2] - a[0][2] * a[1][1];
        let c21 = a[0][2] * a[1][0] - a[0][0] * a[1][2];
        let c22 = a[0][0] * a[1][1] - a[0][1] * a[1][0];

        // 用 f64 算行列式与除法，避免小尺度矩阵的中间下溢/上溢。
        let a00 = f64::from(a[0][0]);
        let a01 = f64::from(a[0][1]);
        let a02 = f64::from(a[0][2]);
        let det = a00 * f64::from(c00) + a01 * f64::from(c01) + a02 * f64::from(c02);
        if !det.is_finite() || det.abs() <= 1e-24 {
            return Self::IDENTITY;
        }
        let inv_det = 1.0 / det;
        let row = |x: f32, y: f32, z: f32| {
            [
                (f64::from(x) * inv_det) as f32,
                (f64::from(y) * inv_det) as f32,
                (f64::from(z) * inv_det) as f32,
                0.0,
            ]
        };
        Self {
            rows: [
                row(c00, c01, c02),
                row(c10, c11, c12),
                row(c20, c21, c22),
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    /// D3D 左手系 `look_at_lh` 视图矩阵（行主序、行向量约定，+Z 指向前方）。
    ///
    /// 输入退化（`eye == target`、`up` 与视线共线或含 NaN）时返回单位矩阵，
    /// 不 panic。这是给沙箱相机使用的辅助函数；原版 `SetView` 的解码不属于它。
    #[must_use]
    pub fn look_at_lh(eye: [f32; 3], target: [f32; 3], up: [f32; 3]) -> Self {
        let z = match normalize3(sub(target, eye)) {
            Some(v) => v,
            None => return Self::IDENTITY,
        };
        let mut x_raw = cross(up, z);
        let mut x = normalize3(x_raw);
        if x.is_none() {
            // up 与视线共线：换一个不与 z 共线的备用上方向，保证不返回 NaN。
            let alt_up = if z[0].abs() < 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            x_raw = cross(alt_up, z);
            x = normalize3(x_raw);
        }
        let Some(x) = x else {
            return Self::IDENTITY;
        };
        let y = cross(z, x);
        Self {
            rows: [
                [x[0], y[0], z[0], 0.0],
                [x[1], y[1], z[1], 0.0],
                [x[2], y[2], z[2], 0.0],
                [-dot(x, eye), -dot(y, eye), -dot(z, eye), 1.0],
            ],
        }
    }

    /// D3D 左手系、行主序/行向量形式的透视投影（`fov_y` 为弧度）。
    ///
    /// 与 `D3DXMatrixPerspectiveFovLH` 一致：x/y 用 `cot(fov/2)`（x 再除以
    /// aspect），NDC 的 z ∈ [0, 1]，w 裁剪坐标为视图空间 +z。调用方需保证
    /// `fov_y_rad ∈ (0, π)`、`aspect > 0`、`0 < near < far`。
    #[must_use]
    pub fn perspective_fov_lh(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let y_scale = 1.0 / (fov_y_rad * 0.5).tan();
        let x_scale = y_scale / aspect;
        let d = far - near;
        Self {
            rows: [
                [x_scale, 0.0, 0.0, 0.0],
                [0.0, y_scale, 0.0, 0.0],
                [0.0, 0.0, far / d, 1.0],
                [0.0, 0.0, -near * far / d, 0.0],
            ],
        }
    }
}

impl Default for Mat4 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn normalize3(v: [f32; 3]) -> Option<[f32; 3]> {
    let len_sq = dot(v, v);
    if !len_sq.is_finite() || len_sq <= 1e-24 {
        return None;
    }
    let inv = 1.0 / len_sq.sqrt();
    Some([v[0] * inv, v[1] * inv, v[2] * inv])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) {
        assert!((a - b).abs() <= 1e-4 * (1.0 + a.abs() + b.abs()), "{a} != {b}");
    }

    fn approx3(a: [f32; 3], b: [f32; 3]) {
        for i in 0..3 {
            approx(a[i], b[i]);
        }
    }

    /// 模拟「CPU 行主序的 16 个 f32 原样上传后，WGSL 按列主序读成矩阵并做列向量
    /// 左乘」：内存前 4 个 float 是第 0 列，即 CPU 的第 0 行。
    fn wgsl_mul_from_raw_rows(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
        let mut out = [0.0_f32; 4];
        for (c, vc) in v.iter().enumerate() {
            // WGSL 的「列 c」就是原始内存里 CPU 的第 c 行。
            let column = m.rows[c];
            for r in 0..4 {
                out[r] += column[r] * vc;
            }
        }
        out
    }

    #[test]
    fn identity_and_mul_order() {
        let t = Mat4::translation([7.0, -2.0, 3.0]);
        assert_eq!(Mat4::IDENTITY.mul(&t), t);
        assert_eq!(t.mul(&Mat4::IDENTITY), t);
        assert_eq!(Mat4::from_rows([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]), Mat4::IDENTITY);
        let p = [1.0, 2.0, 3.0];
        approx3(t.transform_point(p), [8.0, 0.0, 6.0]);
        approx3(t.transform_dir([1.0, 2.0, 3.0]), [1.0, 2.0, 3.0]);
        approx3(Mat4::IDENTITY.transform_point(p), p);
    }

    #[test]
    fn mul_matches_row_vector_application() {
        let a = Mat4::translation([1.0, 2.0, 3.0]);
        let b = Mat4::from_rows([
            0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 4.0, 5.0, 6.0, 1.0,
        ]);
        let p = [2.0, -1.0, 5.0];
        let sequential = b.transform_point(a.transform_point(p));
        let combined = a.mul(&b).transform_point(p);
        approx3(sequential, combined);
    }

    #[test]
    fn raw_rows_upload_is_equivalent_to_row_vector_mul() {
        // 含平移 + 旋转的任意矩阵：raw rows 上传后 WGSL 的 M * v 应等于 CPU 的 v_row * M。
        let m = Mat4::from_rows([
            0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 7.0, -2.0, 3.0, 1.0,
        ]);
        let v = [4.0, 5.0, 6.0, 1.0];
        let cpu = m.transform_vec4(v);
        let wgsl = wgsl_mul_from_raw_rows(&m, v);
        for i in 0..4 {
            approx(cpu[i], wgsl[i]);
        }
        // 平移在正确一侧：x=(-1)*5+7=2，y=1*4-2=2，z=1*6+3=9。
        approx(cpu[0], 2.0);
        approx(cpu[1], 2.0);
        approx(cpu[2], 9.0);
        approx(cpu[3], 1.0);

        let t = Mat4::translation([7.0, 0.0, 0.0]);
        let w = wgsl_mul_from_raw_rows(&t, [1.0, 0.0, 0.0, 1.0]);
        approx(w[0], 8.0);
        approx(w[3], 1.0);
    }

    #[test]
    fn wgsl_equivalent_view_projection_matches_cpu_ndc() {
        let aspect = 640.0_f32 / 480.0_f32;
        let view = Mat4::look_at_lh([3.0, 4.0, 5.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let proj = Mat4::perspective_fov_lh(30.0_f32.to_radians(), aspect, 50.0, 188100.0);
        let vp = view.mul(&proj);
        // 相机在 (3,4,5) 朝原点看，原点附近的点在相机前方（w>0）。
        let p = [2.0, 3.0, 4.0];
        let world = Mat4::IDENTITY.transform_point(p);
        let clip_cpu = vp.transform_vec4([world[0], world[1], world[2], 1.0]);
        let world_wgsl = wgsl_mul_from_raw_rows(&Mat4::IDENTITY, [p[0], p[1], p[2], 1.0]);
        let clip_wgsl = wgsl_mul_from_raw_rows(&vp, world_wgsl);
        for i in 0..4 {
            approx(clip_cpu[i], clip_wgsl[i]);
        }
        assert!(clip_cpu[3] > 0.0);
    }

    #[test]
    fn perspective_lh_near_far_map_to_zero_one() {
        let proj = Mat4::perspective_fov_lh(30.0_f32.to_radians(), 4.0 / 3.0, 50.0, 188100.0);
        let near = proj.transform_vec4([0.0, 0.0, 50.0, 1.0]);
        approx(near[3], 50.0);
        approx(near[2] / near[3], 0.0);
        let far = proj.transform_vec4([0.0, 0.0, 188100.0, 1.0]);
        approx(far[3], 188100.0);
        approx(far[2] / far[3], 1.0);
        // x 在近平面处随宽高比缩放，y 由垂直 FOV 决定。
        let half_h = 50.0 * 15.0_f32.to_radians().tan();
        let top = proj.transform_vec4([0.0, half_h, 50.0, 1.0]);
        approx(top[1] / top[3], 1.0);
        let right = proj.transform_vec4([half_h * 4.0 / 3.0, 0.0, 50.0, 1.0]);
        approx(right[0] / right[3], 1.0);
        // 视图空间 z < near 的点在近平面之前；z <= 0（相机后方）w 不为正。
        let behind = proj.transform_vec4([0.0, 0.0, 0.0, 1.0]);
        assert!(behind[3] <= 0.0);
    }

    #[test]
    fn look_at_lh_maps_eye_target_and_up() {
        let view = Mat4::look_at_lh([1.0, 2.0, 3.0], [1.0, 2.0, 8.0], [0.0, 1.0, 0.0]);
        approx3(view.transform_point([1.0, 2.0, 3.0]), [0.0, 0.0, 0.0]);
        approx3(view.transform_point([1.0, 2.0, 8.0]), [0.0, 0.0, 5.0]);
        approx3(view.transform_dir([0.0, 1.0, 0.0]), [0.0, 1.0, 0.0]);
        approx3(view.transform_dir([1.0, 0.0, 0.0]), [1.0, 0.0, 0.0]);
        // 一般位置：eye 仍在原点、目标在 +Z 轴上、两者距离保留。
        let eye = [11.0, -4.0, 7.0];
        let target = [-2.0, 3.0, 20.0];
        let v = Mat4::look_at_lh(eye, target, [0.0, 1.0, 0.0]);
        approx3(v.transform_point(eye), [0.0, 0.0, 0.0]);
        let t = v.transform_point(target);
        approx(t[0], 0.0);
        approx(t[1], 0.0);
        let dist = ((target[0] - eye[0]).powi(2) + (target[1] - eye[1]).powi(2)
            + (target[2] - eye[2]).powi(2))
        .sqrt();
        approx(t[2], dist);
    }

    #[test]
    fn normal_matrix_handles_nonuniform_scale_and_rotation() {
        // 法线矩阵是对角缩放矩阵的倒数：diag(2,3,4) -> diag(1/2,1/3,1/4)。
        let s = Mat4 {
            rows: [
                [2.0, 0.0, 0.0, 0.0],
                [0.0, 3.0, 0.0, 0.0],
                [0.0, 0.0, 4.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        let n = s.normal_matrix();
        approx(n.rows[0][0], 0.5);
        approx(n.rows[1][1], 1.0 / 3.0);
        approx(n.rows[2][2], 0.25);
        assert_eq!(n.rows[3], [0.0, 0.0, 0.0, 1.0]);
        approx3(n.transform_dir([0.0, 0.0, 1.0]), [0.0, 0.0, 0.25]);

        // 旋转（含 y 轴 53° 近似）+ 非均匀缩放：法线与切线保持垂直。
        let c = 0.6_f32;
        let sn = 0.8_f32;
        let rotation = Mat4 {
            rows: [
                [c, 0.0, -sn, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [sn, 0.0, c, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        };
        let m = rotation.mul(&s);
        let nm = m.normal_matrix();
        // 旋转不改变 Y 向法线，只有非均匀缩放 S=diag(2,3,4) 的逆作用在它上面。
        let y_normal = nm.transform_dir([0.0, 1.0, 0.0]);
        approx3(y_normal, [0.0, 1.0 / 3.0, 0.0]);
        // 取一个与未变换切线 t0=(1,1,1) 垂直的法线 n0=(1,-1,0)；
        // 变换后 n'·t' 必须仍为 0（这里 t'=t*M, n'=n*N，N=(M^-1)^T）。
        let t0 = [1.0_f32, 1.0, 1.0];
        let n0 = [1.0_f32, -1.0, 0.0];
        approx(dot(n0, t0), 0.0);
        let t1 = m.transform_dir(t0);
        let n1 = nm.transform_dir(n0);
        let d1 = dot(n1, t1);
        assert!(d1.abs() <= 1e-4 * (1.0 + dot(n1, n1).sqrt() + dot(t1, t1).sqrt()), "n'·t'={d1}");
    }

    #[test]
    fn singular_and_degenerate_inputs_do_not_panic() {
        let zero = Mat4::from_rows([0.0; 16]);
        assert_eq!(zero.normal_matrix(), Mat4::IDENTITY);
        assert_eq!(
            Mat4::look_at_lh([1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 0.0]),
            Mat4::IDENTITY
        );
        // up 与视线共线：返回单位矩阵或至少是有限矩阵，不能是 NaN。
        let v = Mat4::look_at_lh([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
        assert!(v.rows.iter().flatten().all(|x| x.is_finite()));
    }
}
