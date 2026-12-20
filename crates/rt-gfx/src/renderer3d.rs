//! 3D 子模块：GPU 网格、相机/灯光提交、深度目标与不透明 3D 管线。
//!
//! 它**不拥有** `Device` / `Queue` / `Surface`，也不另开窗口或交换链。所有 GPU
//! 对象由 [`Renderer`](crate::Renderer) 持有并通过 `begin_frame` / `end_frame`
//! 的同一个编码器提交；由 `Renderer` 在 2D 精灵之前记录一个可选的 3D pass。
//!
//! 当前范围：不透明静态三角形列表 + 单张漫反射贴图；两条平行光的 Lambert + ambient
//! 近似光照；`Depth32Float`、sample_count 1、不剔除（`cull_mode = None`）。
//! 另有 `Material3d.additive = true` 的 **3D 加法混合 FX 管线**（`SrcAlpha/One`、不写深度、
//! `LessEqual`），供真实 CEffect 黑底发光网格使用；默认 `false` 时仍是不混合的不透明管线。
//! 蒙皮/动画另立阶段。

use std::num::NonZeroU64;

use crate::math3d::Mat4;
use crate::renderer::TextureId;

/// 3D 着色器最多接受的两条平行光（对应真实 SCENE 的两盏灯）。
pub const MAX_LIGHTS3D: usize = 2;

/// `create_mesh3d` 返回的 GPU 网格句柄。
///
/// `index` 指向 `Renderer` 内部的网格槽位，`generation` 每次分配都会递增；
/// 释放后旧句柄不会命中后来复用同一槽位的新网格（防 ABA）。句柄只在创建它的
/// `Renderer` 内有效。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MeshHandle {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}

impl MeshHandle {
    /// 槽位下标（调试用；不应用它判断句柄是否仍有效）。
    pub const fn index(self) -> u32 {
        self.index
    }

    /// 分配代号（调试用；同一槽位复用时一定变化，除非 u32 回绕后恰好撞上）。
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

/// 3D 网格顶点：位置、法线、单套 UV；紧凑 32 字节，`Pod`。
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct MeshVertex {
    /// 物体空间位置（xyz，12 B）。
    pub position: [f32; 3],
    /// 物体空间法线（xyz，12 B）；按模型矩阵的逆转置变换，着色器里再归一化。
    pub normal: [f32; 3],
    /// 漫反射贴图 UV（8 B），左上原点 v 增大向下，与 `fmt_image::Surface` 一致。
    pub uv: [f32; 2],
}

impl MeshVertex {
    /// 逐分量构造顶点。
    pub const fn new(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self {
            position,
            normal,
            uv,
        }
    }

    pub(crate) const ATTRS: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2];
}

/// 相机参数。`view` 用 [`Mat4`] 的行主序/行向量 D3D 约定（例如
/// [`Mat4::look_at_lh`]）；投影由 `Renderer` 用**当前逻辑分辨率**的宽高比和
/// `fov_y_rad` / `near` / `far` 构造，screen 与 capture 因此永远同 aspect。
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Camera3d {
    /// 视图矩阵（世界 → 视图；行主序、行向量）。
    pub view: Mat4,
    /// 垂直视场角（弧度）。真实 SCENE #960 的 30° 应传 `30.0_f32.to_radians()`。
    pub fov_y_rad: f32,
    /// 近裁剪距离（视图空间 +Z）。
    pub near: f32,
    /// 远裁剪距离（视图空间 +Z）。
    pub far: f32,
}

impl Camera3d {
    /// 直接构造相机参数。
    pub const fn new(view: Mat4, fov_y_rad: f32, near: f32, far: f32) -> Self {
        Self {
            view,
            fov_y_rad,
            near,
            far,
        }
    }

    /// 在给定宽高比下构造 D3D 左手系行主序透视投影矩阵。
    pub fn projection(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_fov_lh(self.fov_y_rad, aspect, self.near, self.far)
    }
}

/// 一条 D3D8 风格的平行光。
///
/// `direction` 是光的**传播方向**（D3DLIGHT8.Direction 语义）；着色器里
/// 指向光源的向量是它的相反数。`specular` 字段为后续镜面光预留，当前
/// Lambert + ambient 着色器不消费它。
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Light3d {
    /// 光传播方向（xyz），不应为零向量。
    pub direction: [f32; 3],
    /// 漫反射颜色（RGB，线性乘子，通常 0..=1）。
    pub diffuse: [f32; 3],
    /// 镜面光颜色（RGB）；当前最小着色器保留但未使用。
    pub specular: [f32; 3],
    /// 环境光颜色（RGB，无论法线朝向都加到受光项中）。
    pub ambient: [f32; 3],
}

impl Default for Light3d {
    fn default() -> Self {
        // 从上方照下的白色主光；仅作为方便的初值，不应被当作原版灯光。
        Self {
            direction: [0.0, -1.0, 0.0],
            diffuse: [1.0, 1.0, 1.0],
            specular: [0.0, 0.0, 0.0],
            ambient: [0.0, 0.0, 0.0],
        }
    }
}

/// 一个材质/绘制批次的最小参数集。
///
/// `diffuse` 乘到采样得到的贴图颜色上（RGB；alpha 原样输出，首版不混合）。
/// `ambient` 是材质对灯光环境项的乘子，`lighting = false` 时完全跳过光照、
/// 只输出 `texture * diffuse`。`specular` 与 `shininess` 为后续镜面光预留，
/// 当前最小着色器不消费它们。字段保持 `Copy` 以便逐 draw 暂存。
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Material3d {
    /// 漫反射颜色/贴图乘子 RGBA；首版管线不混合，alpha 直接写出。
    pub diffuse: [f32; 4],
    /// 自发光颜色 RGB，在受光结果之后直接相加。
    pub emissive: [f32; 3],
    /// 镜面光颜色 RGB；当前未使用。
    pub specular: [f32; 3],
    /// 环境光乘子 RGB。
    pub ambient: [f32; 3],
    /// 镜面高光指数；当前未使用。
    pub shininess: f32,
    /// 是否应用两盏方向光的 Lambert + ambient 光照。
    pub lighting: bool,
    /// true = 走 **3D 加法混合 FX 管线**（`SrcAlpha/One`、不写深度、`LessEqual`）。
    ///
    /// 供 SLG 0x1002 的真实 CEffect 网格使用：这些 `.x` 的贴图是 24bpp BMP（黑底、alpha=255），
    /// 只有加法混合才能把黑底当透明；普通不透明管线会把整张矩形画成黑块。
    /// `false`（默认）= 原不透明管线，所有既有 draw 的语义不变。
    pub additive: bool,
}

impl Default for Material3d {
    fn default() -> Self {
        Self {
            diffuse: [1.0, 1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            specular: [0.0, 0.0, 0.0],
            ambient: [1.0, 1.0, 1.0],
            shininess: 1.0,
            lighting: true,
            additive: false,
        }
    }
}

/// 一次 3D 网格绘制请求（`draw_mesh3d` 的输入）。
///
/// 只能登记本帧（在 `begin_frame` 之后、`end_frame` 之前调用 `draw_mesh3d`）；
/// 真正录制发生在 `end_frame`。`texture = None` 时使用渲染器内部的 1×1 白图，
/// 与无贴图中性色相乘相同。
#[derive(Copy, Clone, Debug)]
pub struct MeshDraw {
    /// 已上传网格的句柄；失效句柄在本帧被跳过。
    pub mesh: MeshHandle,
    /// 漫反射贴图句柄；`None` 使用内部白纹理。
    pub texture: Option<TextureId>,
    /// 模型 → 世界矩阵（D3D 行主序、行向量）。
    pub model: Mat4,
    /// 材质/光照参数。
    pub material: Material3d,
}

/// 一帧内暂存的单次 3D 绘制。`texture` 已把 `None` 解析为内部白图句柄。
#[derive(Copy, Clone, Debug)]
pub(crate) struct StagedMeshDraw {
    pub(crate) mesh: MeshHandle,
    pub(crate) texture: TextureId,
    pub(crate) model: Mat4,
    pub(crate) material: Material3d,
}

/// 本帧 3D 提交的 CPU 侧状态（`begin_frame` 清空，`end_frame` 在 capture 后才清）。
#[derive(Clone, Debug)]
pub(crate) struct Stage3d {
    pub(crate) camera: Option<Camera3d>,
    pub(crate) lights: [Light3d; MAX_LIGHTS3D],
    pub(crate) light_count: usize,
    pub(crate) draws: Vec<StagedMeshDraw>,
}

impl Stage3d {
    pub(crate) fn new() -> Self {
        Self {
            camera: None,
            lights: [Light3d::default(); MAX_LIGHTS3D],
            light_count: 0,
            draws: Vec::new(),
        }
    }

    /// 清空一帧的提交，但保留 `draws` 的容量。
    pub(crate) fn clear(&mut self) {
        self.camera = None;
        self.lights = [Light3d::default(); MAX_LIGHTS3D];
        self.light_count = 0;
        self.draws.clear();
    }

    /// 写入最多两条灯；超出的部分被截断（不 panic、不每帧刷日志）。
    pub(crate) fn set_lights(&mut self, lights: &[Light3d]) {
        self.light_count = lights.len().min(MAX_LIGHTS3D);
        self.lights = [Light3d::default(); MAX_LIGHTS3D];
        self.lights[..self.light_count].copy_from_slice(&lights[..self.light_count]);
    }
}

/// 相机/灯光 uniform（group 0），与 WGSL 的 `Frame3d` 一一对应。
///
/// 所有字段是 16 字节的整数倍：176 字节。`view_proj` 是 CPU 行主序矩阵的原始行；
/// 上传后 WGSL 按列主序读成转置矩阵，用列向量左乘即可（见 `math3d` 模块文档）。
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Frame3dUniform {
    pub(crate) view_proj: [[f32; 4]; 4],
    pub(crate) global_ambient: [f32; 4],
    pub(crate) light_direction: [[f32; 4]; MAX_LIGHTS3D],
    pub(crate) light_diffuse: [[f32; 4]; MAX_LIGHTS3D],
    pub(crate) light_ambient: [[f32; 4]; MAX_LIGHTS3D],
}

impl Frame3dUniform {
    fn new(camera: &Camera3d, logical: (u32, u32), lights: &[Light3d]) -> Self {
        let aspect = logical.0.max(1) as f32 / logical.1.max(1) as f32;
        let view_proj = camera.view.mul(&camera.projection(aspect));
        let mut out = Self {
            view_proj: view_proj.rows,
            // 全局环境色首版为黑：两盏灯的 ambient 已逐灯相加，避免重复加亮。
            global_ambient: [0.0, 0.0, 0.0, 1.0],
            light_direction: [[0.0; 4]; MAX_LIGHTS3D],
            light_diffuse: [[0.0; 4]; MAX_LIGHTS3D],
            light_ambient: [[0.0; 4]; MAX_LIGHTS3D],
        };
        for (slot, light) in lights.iter().take(MAX_LIGHTS3D).enumerate() {
            out.light_direction[slot] = [
                light.direction[0],
                light.direction[1],
                light.direction[2],
                0.0,
            ];
            out.light_diffuse[slot] = [
                light.diffuse[0],
                light.diffuse[1],
                light.diffuse[2],
                0.0,
            ];
            out.light_ambient[slot] = [
                light.ambient[0],
                light.ambient[1],
                light.ambient[2],
                0.0,
            ];
        }
        out
    }
}

/// 每个物体/绘制 uniform（group 2），与 WGSL 的 `Object3d` 一一对应。
///
/// 192 字节，16 的倍数；着色器/管线按 `device.limits().min_uniform_buffer_offset_alignment`
/// 对齐后的 stride 逐个放入动态 uniform 缓冲。`normal_world` 是
/// `(model^-1)^T` 的原始行，上传后 WGSL 得到的逻辑矩阵正好用于法线。
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Object3dUniform {
    pub(crate) model: [[f32; 4]; 4],
    pub(crate) normal_world: [[f32; 4]; 4],
    pub(crate) diffuse: [f32; 4],
    pub(crate) emissive_power: [f32; 4],
    pub(crate) specular: [f32; 4],
    pub(crate) ambient_lighting: [f32; 4],
}

impl Object3dUniform {
    fn new(model: Mat4, material: Material3d) -> Self {
        Self {
            model: model.rows,
            normal_world: model.normal_matrix().rows,
            diffuse: material.diffuse,
            emissive_power: [
                material.emissive[0],
                material.emissive[1],
                material.emissive[2],
                material.shininess,
            ],
            specular: [
                material.specular[0],
                material.specular[1],
                material.specular[2],
                0.0,
            ],
            ambient_lighting: [
                material.ambient[0],
                material.ambient[1],
                material.ambient[2],
                if material.lighting { 1.0 } else { 0.0 },
            ],
        }
    }
}

/// GPU 顶点 + 索引缓冲与代次。
pub(crate) struct GpuMesh {
    pub(crate) vertex_buffer: wgpu::Buffer,
    pub(crate) index_buffer: wgpu::Buffer,
    pub(crate) index_count: u32,
    generation: u32,
}

/// 一张 `Depth32Float` 深度纹理及其 view；`_texture` 仅用于延长 GPU 资源寿命。
pub(crate) struct DepthTarget {
    pub(crate) view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    _texture: wgpu::Texture,
}

impl DepthTarget {
    pub(crate) fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rt-gfx 3d depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            view,
            width,
            height,
            _texture: texture,
        }
    }
}

/// 持久的 3D GPU 资源：管线、绑定组、网格表、动态物体 uniform 环与 screen depth。
pub(crate) struct Gfx3d {
    pub(crate) pipeline: wgpu::RenderPipeline,
    /// 3D 加法混合 FX 管线（同一着色器/布局；色 `SrcAlpha/One`、alpha `One/One`、不写深度）。
    pub(crate) pipeline_additive: wgpu::RenderPipeline,
    pub(crate) frame_bind_group: wgpu::BindGroup,
    pub(crate) object_bind_group: wgpu::BindGroup,
    /// 相邻物体 uniform 的字节步长（按 `min_uniform_buffer_offset_alignment` 对齐）。
    pub(crate) object_stride: usize,
    /// screen 用 depth；`resize` / `Outdated` / `Lost` 时置 `None`，用前懒建。
    pub(crate) depth: Option<DepthTarget>,

    object_layout: wgpu::BindGroupLayout,
    frame_buffer: wgpu::Buffer,
    object_buffer: wgpu::Buffer,
    object_capacity: usize,
    meshes: Vec<Option<GpuMesh>>,
    free_meshes: Vec<u32>,
    next_generation: u32,
}

impl Gfx3d {
    pub(crate) fn new(
        device: &wgpu::Device,
        texture_layout: &wgpu::BindGroupLayout,
        color_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rt-gfx 3d shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_3D.into()),
        });

        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt-gfx 3d frame layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(
                        std::mem::size_of::<Frame3dUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });

        let object_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rt-gfx 3d object layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(
                        std::mem::size_of::<Object3dUniform>() as u64,
                    ),
                },
                count: None,
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rt-gfx 3d pipeline layout"),
            bind_group_layouts: &[&frame_layout, texture_layout, &object_layout],
            push_constant_ranges: &[],
        });

        let pipeline = build_3d_pipeline(
            &device,
            &shader,
            &pipeline_layout,
            color_format,
            "rt-gfx 3d opaque pipeline",
            None,
            true,
            wgpu::CompareFunction::Less,
        );
        // CEffect FX：真实 24bpp 黑底发光贴图靠加法混合（黑=+0）；不写深度，避免遮住后续单位；
        // 比较用 LessEqual，同一位置多张交叉 quad / 沿光束重叠的实例都能累加。
        let pipeline_additive = build_3d_pipeline(
            &device,
            &shader,
            &pipeline_layout,
            color_format,
            "rt-gfx 3d additive fx pipeline",
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            false,
            wgpu::CompareFunction::LessEqual,
        );

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx 3d frame uniform"),
            size: std::mem::size_of::<Frame3dUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rt-gfx 3d frame bind group"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });

        let align = (device.limits().min_uniform_buffer_offset_alignment as usize).max(4);
        let object_stride = align_up(std::mem::size_of::<Object3dUniform>(), align);
        let object_capacity = 4;
        let object_buffer = Self::create_object_buffer(device, object_stride * object_capacity);
        let object_bind_group =
            create_object_bind_group(device, &object_layout, &object_buffer);

        Self {
            pipeline,
            pipeline_additive,
            frame_bind_group,
            object_bind_group,
            object_stride,
            depth: None,
            object_layout,
            frame_buffer,
            object_buffer,
            object_capacity,
            meshes: Vec::new(),
            free_meshes: Vec::new(),
            next_generation: 0,
        }
    }

    fn create_object_buffer(device: &wgpu::Device, bytes: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx 3d object uniforms"),
            size: bytes.max(1) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// 把本帧 active 的 draws 写进帧/物体 uniform 缓冲。返回是否写成功。
    ///
    /// `active` 是已过滤掉失效网格/贴图的 `stage.draws` 下标；记录 pass 时按同样
    /// 顺序使用同一份下标，所以动态 offset 与 uniform 槽位一一对应。
    pub(crate) fn prepare_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        logical: (u32, u32),
        stage: &Stage3d,
        active: &[usize],
    ) -> bool {
        let Some(camera) = stage.camera else {
            return false;
        };
        if active.is_empty() {
            return false;
        }
        let frame = Frame3dUniform::new(
            &camera,
            logical,
            &stage.lights[..stage.light_count.min(MAX_LIGHTS3D)],
        );
        queue.write_buffer(&self.frame_buffer, 0, bytemuck::bytes_of(&frame));

        self.ensure_object_capacity(device, active.len());
        let elem_size = std::mem::size_of::<Object3dUniform>();
        let mut bytes = vec![0_u8; active.len() * self.object_stride];
        for (slot, &draw_index) in active.iter().enumerate() {
            let draw = &stage.draws[draw_index];
            let uniform = Object3dUniform::new(draw.model, draw.material);
            let start = slot * self.object_stride;
            bytes[start..start + elem_size].copy_from_slice(bytemuck::bytes_of(&uniform));
        }
        queue.write_buffer(&self.object_buffer, 0, &bytes);
        true
    }

    fn ensure_object_capacity(&mut self, device: &wgpu::Device, needed: usize) {
        if needed <= self.object_capacity {
            return;
        }
        let mut cap = self.object_capacity.max(1);
        while cap < needed {
            cap = cap.saturating_mul(2);
        }
        let buffer = Self::create_object_buffer(device, self.object_stride.saturating_mul(cap));
        let bind_group = create_object_bind_group(device, &self.object_layout, &buffer);
        self.object_buffer = buffer;
        self.object_bind_group = bind_group;
        self.object_capacity = cap;
    }

    /// 上传一个 `TriangleList` 网格。结构不合法时返回可读错误，不创建半成品 GPU 资源。
    pub(crate) fn create_mesh(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[MeshVertex],
        indices: &[u32],
    ) -> Result<MeshHandle, String> {
        if vertices.is_empty() {
            return Err("3D 网格没有顶点".to_string());
        }
        if indices.is_empty() {
            return Err("3D 网格没有索引".to_string());
        }
        if indices.len() % 3 != 0 {
            return Err(format!(
                "3D 网格索引数 {} 不是 3 的倍数（只支持 TriangleList）",
                indices.len()
            ));
        }
        let index_count = u32::try_from(indices.len())
            .map_err(|_| format!("3D 网格索引数 {} 超过 u32 上限", indices.len()))?;
        if let Some(bad) = indices.iter().copied().find(|i| *i as usize >= vertices.len()) {
            return Err(format!(
                "3D 网格索引 {bad} 超出顶点数 {}",
                vertices.len()
            ));
        }
        let vertex_bytes = u64::try_from(vertices.len())
            .ok()
            .and_then(|n| n.checked_mul(std::mem::size_of::<MeshVertex>() as u64))
            .ok_or_else(|| "3D 顶点数据过大".to_string())?;
        let index_bytes = u64::try_from(indices.len())
            .ok()
            .and_then(|n| n.checked_mul(std::mem::size_of::<u32>() as u64))
            .ok_or_else(|| "3D 索引数据过大".to_string())?;

        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx 3d vertices"),
            size: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rt-gfx 3d indices"),
            size: index_bytes,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vertex_buffer, 0, bytemuck::cast_slice(vertices));
        queue.write_buffer(&index_buffer, 0, bytemuck::cast_slice(indices));

        let mut generation = self.next_generation.wrapping_add(1);
        if generation == 0 {
            generation = 1;
        }
        self.next_generation = generation;

        let gpu = GpuMesh {
            vertex_buffer,
            index_buffer,
            index_count,
            generation,
        };
        let index = if let Some(index) = self.free_meshes.pop() {
            self.meshes[index as usize] = Some(gpu);
            index
        } else {
            let index = u32::try_from(self.meshes.len())
                .map_err(|_| "3D 网格槽位超过 u32 上限".to_string())?;
            self.meshes.push(Some(gpu));
            index
        };
        Ok(MeshHandle { index, generation })
    }

    /// 释放网格；无效或已释放的句柄是幂等空操作。释放后旧句柄立即失效。
    pub(crate) fn free_mesh(&mut self, handle: MeshHandle) {
        let Some(slot) = self.meshes.get_mut(handle.index as usize) else {
            return;
        };
        let matches = slot
            .as_ref()
            .is_some_and(|mesh| mesh.generation == handle.generation);
        if matches {
            *slot = None;
            self.free_meshes.push(handle.index);
        }
    }

    pub(crate) fn is_mesh_valid(&self, handle: MeshHandle) -> bool {
        self.mesh(handle).is_some()
    }

    pub(crate) fn mesh(&self, handle: MeshHandle) -> Option<&GpuMesh> {
        self.meshes
            .get(handle.index as usize)
            .and_then(|slot| slot.as_ref())
            .filter(|mesh| mesh.generation == handle.generation)
    }

    /// 按表面尺寸懒建 screen depth；尺寸未变且未被 invalidate 时不重建。
    pub(crate) fn ensure_depth(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if let Some(depth) = &self.depth {
            if depth.width == width && depth.height == height {
                return;
            }
        }
        self.depth = Some(DepthTarget::new(device, width, height));
    }

    /// 使缓存的 screen depth 失效（下一次真正的 3D 帧再按新尺寸重建）。
    pub(crate) fn invalidate_depth(&mut self) {
        self.depth = None;
    }
}

/// 构建 3D 管线（不透明 / 加法 FX 共用同一着色器与布局，仅 blend + 深度状态不同）。
#[allow(clippy::too_many_arguments)]
fn build_3d_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    color_format: wgpu::TextureFormat,
    label: &str,
    blend: Option<wgpu::BlendState>,
    depth_write_enabled: bool,
    depth_compare: wgpu::CompareFunction,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<MeshVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &MeshVertex::ATTRS,
            }],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            // 首版不剔除：先拿真实出图，再按 MOX Description.Cull 校准绕序。
            cull_mode: None,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled,
            depth_compare,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: color_format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

fn align_up(value: usize, align: usize) -> usize {
    let align = align.max(1);
    value.div_ceil(align) * align
}

fn create_object_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("rt-gfx 3d object bind group"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: NonZeroU64::new(std::mem::size_of::<Object3dUniform>() as u64),
            }),
        }],
    })
}

/// 3D 不透明着色器：双灯 Lambert + ambient，贴图 × 材质漫反射 + 自发光。
///
/// 顶点位置/法线与矩阵 uniform 都按 CPU 行主序原始写入；WGSL 看到的逻辑矩阵是
/// CPU 矩阵（行向量约定）的转置，所以这里直接用列向量 `M * v`，与 D3D 等价。
const SHADER_3D: &str = r#"
struct Frame3d {
    view_proj: mat4x4<f32>,
    global_ambient: vec4<f32>,
    light_direction: array<vec4<f32>, 2>,
    light_diffuse: array<vec4<f32>, 2>,
    light_ambient: array<vec4<f32>, 2>,
};

struct Object3d {
    model: mat4x4<f32>,
    normal_world: mat4x4<f32>,
    diffuse: vec4<f32>,
    emissive_power: vec4<f32>,
    specular: vec4<f32>,
    ambient_lighting: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame3d;
@group(1) @binding(0) var diffuse_tex: texture_2d<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;
@group(2) @binding(0) var<uniform> obj: Object3d;

@vertex
fn vs_main(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> VsOut {
    var out: VsOut;
    let world = obj.model * vec4<f32>(pos, 1.0);
    out.clip = frame.view_proj * world;
    out.world_normal = (obj.normal_world * vec4<f32>(normal, 0.0)).xyz;
    out.uv = uv;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let texel = textureSample(diffuse_tex, diffuse_sampler, in.uv) * obj.diffuse;
    if (obj.ambient_lighting.w < 0.5) {
        return texel;
    }
    let n_raw = in.world_normal;
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(n_raw, n_raw) > 1e-20) {
        n = normalize(n_raw);
    }
    var lit = obj.ambient_lighting.rgb * (
        frame.global_ambient.rgb + frame.light_ambient[0].rgb + frame.light_ambient[1].rgb
    );
    for (var i: i32 = 0; i < 2; i = i + 1) {
        // D3DLIGHT8.Direction 是光传播方向；指向光源的向量取反。
        let raw_l = -frame.light_direction[i].xyz;
        if (dot(raw_l, raw_l) > 1e-20) {
            let l = normalize(raw_l);
            let ndl = max(dot(n, l), 0.0);
            lit = lit + obj.diffuse.rgb * frame.light_diffuse[i].rgb * ndl;
        }
    }
    return vec4<f32>(texel.rgb * lit + obj.emissive_power.xyz, texel.a);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f32, b: f32) {
        assert!(
            (a - b).abs() <= 1e-4 * (1.0 + a.abs() + b.abs()),
            "{a} != {b}"
        );
    }

    #[test]
    fn mesh_vertex_is_packed_32_bytes() {
        assert_eq!(std::mem::size_of::<MeshVertex>(), 32);
        assert_eq!(std::mem::align_of::<MeshVertex>(), 4);
        assert_eq!(std::mem::offset_of!(MeshVertex, position), 0);
        assert_eq!(std::mem::offset_of!(MeshVertex, normal), 12);
        assert_eq!(std::mem::offset_of!(MeshVertex, uv), 24);
        let v = MeshVertex::new([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], [0.25, 0.75]);
        let bytes = bytemuck::bytes_of(&v);
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes.len(), std::mem::size_of::<[f32; 8]>());
    }

    #[test]
    fn uniform_structs_are_16_byte_multiple_with_expected_offsets() {
        assert_eq!(std::mem::size_of::<Frame3dUniform>(), 176);
        assert_eq!(std::mem::align_of::<Frame3dUniform>(), 4);
        assert_eq!(std::mem::offset_of!(Frame3dUniform, view_proj), 0);
        assert_eq!(std::mem::offset_of!(Frame3dUniform, global_ambient), 64);
        assert_eq!(std::mem::offset_of!(Frame3dUniform, light_direction), 80);
        assert_eq!(std::mem::offset_of!(Frame3dUniform, light_diffuse), 112);
        assert_eq!(std::mem::offset_of!(Frame3dUniform, light_ambient), 144);
        assert_eq!(std::mem::size_of::<Frame3dUniform>() % 16, 0);

        assert_eq!(std::mem::size_of::<Object3dUniform>(), 192);
        assert_eq!(std::mem::align_of::<Object3dUniform>(), 4);
        assert_eq!(std::mem::offset_of!(Object3dUniform, model), 0);
        assert_eq!(std::mem::offset_of!(Object3dUniform, normal_world), 64);
        assert_eq!(std::mem::offset_of!(Object3dUniform, diffuse), 128);
        assert_eq!(std::mem::offset_of!(Object3dUniform, emissive_power), 144);
        assert_eq!(std::mem::offset_of!(Object3dUniform, specular), 160);
        assert_eq!(std::mem::offset_of!(Object3dUniform, ambient_lighting), 176);
        assert_eq!(std::mem::size_of::<Object3dUniform>() % 16, 0);
    }

    #[test]
    fn align_up_handles_common_gpu_alignments() {
        assert_eq!(align_up(192, 256), 256);
        assert_eq!(align_up(256, 256), 256);
        assert_eq!(align_up(192, 4), 192);
        assert_eq!(align_up(193, 4), 196);
    }

    #[test]
    fn frame_uniform_uses_logical_aspect_and_fills_missing_light_slots() {
        let view = Mat4::look_at_lh([0.0, 0.0, -100.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let camera = Camera3d::new(view, 30.0_f32.to_radians(), 50.0, 188100.0);
        let light = Light3d {
            direction: [-1.0, -2.0, -3.0],
            diffuse: [0.2, 0.4, 0.6],
            specular: [9.0, 9.0, 9.0],
            ambient: [0.1, 0.2, 0.3],
        };
        let f = Frame3dUniform::new(&camera, (640, 480), &[light]);
        let aspect = 640.0 / 480.0;
        let expected = view.mul(&camera.projection(aspect));
        assert_eq!(f.view_proj, expected.rows);
        assert_eq!(f.global_ambient, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(f.light_direction[0], [-1.0, -2.0, -3.0, 0.0]);
        assert_eq!(f.light_diffuse[0], [0.2, 0.4, 0.6, 0.0]);
        assert_eq!(f.light_ambient[0], [0.1, 0.2, 0.3, 0.0]);
        // 第二条灯未提供：必须为零，不能让默认白色主光偷偷混进来。
        assert_eq!(f.light_direction[1], [0.0; 4]);
        assert_eq!(f.light_diffuse[1], [0.0; 4]);
        assert_eq!(f.light_ambient[1], [0.0; 4]);
        // 灯光 specular 不进入当前最小 shader 的 Frame3d 布局。
        assert_eq!(std::mem::size_of::<Frame3dUniform>(), 176);
    }

    #[test]
    fn frame_uniform_is_independent_of_window_resolution_at_same_aspect() {
        let camera = Camera3d::new(Mat4::IDENTITY, 0.5, 50.0, 1000.0);
        let a = Frame3dUniform::new(&camera, (640, 480), &[]);
        let b = Frame3dUniform::new(&camera, (1280, 960), &[]);
        assert_eq!(a, b);
        let wide = Frame3dUniform::new(&camera, (1920, 1080), &[]);
        assert_ne!(a.view_proj, wide.view_proj);
    }

    #[test]
    fn object_uniform_stores_normal_matrix_and_material_flags() {
        let model = Mat4 {
            rows: [
                [2.0, 0.0, 0.0, 0.0],
                [0.0, 3.0, 0.0, 0.0],
                [0.0, 0.0, 4.0, 0.0],
                [10.0, 20.0, 30.0, 1.0],
            ],
        };
        let material = Material3d {
            diffuse: [0.5, 0.6, 0.7, 0.8],
            emissive: [0.01, 0.02, 0.03],
            specular: [0.1, 0.2, 0.3],
            ambient: [0.4, 0.5, 0.6],
            shininess: 7.0,
            lighting: false,
            ..Material3d::default()
        };
        let u = Object3dUniform::new(model, material);
        assert_eq!(u.model, model.rows);
        approx(u.normal_world[0][0], 0.5);
        approx(u.normal_world[1][1], 1.0 / 3.0);
        approx(u.normal_world[2][2], 0.25);
        assert_eq!(u.diffuse, [0.5, 0.6, 0.7, 0.8]);
        assert_eq!(u.emissive_power, [0.01, 0.02, 0.03, 7.0]);
        assert_eq!(u.specular, [0.1, 0.2, 0.3, 0.0]);
        assert_eq!(u.ambient_lighting, [0.4, 0.5, 0.6, 0.0]);
        let lit = Object3dUniform::new(model, Material3d::default());
        assert_eq!(lit.ambient_lighting[3], 1.0);
    }

    #[test]
    fn stage_clamps_lights_and_clears_between_frames() {
        let mut stage = Stage3d::new();
        let camera = Camera3d::new(Mat4::IDENTITY, 0.5, 1.0, 100.0);
        stage.camera = Some(camera);
        let l1 = Light3d {
            direction: [1.0, 0.0, 0.0],
            diffuse: [1.0, 0.0, 0.0],
            specular: [0.0; 3],
            ambient: [0.0; 3],
        };
        let l2 = Light3d {
            direction: [0.0, 1.0, 0.0],
            diffuse: [0.0, 1.0, 0.0],
            specular: [0.0; 3],
            ambient: [0.0; 3],
        };
        let l3 = Light3d {
            direction: [0.0, 0.0, 1.0],
            diffuse: [0.0, 0.0, 1.0],
            specular: [0.0; 3],
            ambient: [0.0; 3],
        };
        stage.set_lights(&[l1, l2, l3]);
        assert_eq!(stage.light_count, 2);
        assert_eq!(stage.lights[0], l1);
        assert_eq!(stage.lights[1], l2);
        // 少于两条时剩余槽位清回默认值，且不会把 stale 槽计入 light_count。
        stage.set_lights(&[l3]);
        assert_eq!(stage.light_count, 1);
        assert_eq!(stage.lights[0], l3);
        assert_eq!(stage.lights[1], Light3d::default());
        stage.draws.push(StagedMeshDraw {
            mesh: MeshHandle {
                index: 0,
                generation: 1,
            },
            texture: TextureId(0),
            model: Mat4::IDENTITY,
            material: Material3d::default(),
        });
        stage.clear();
        assert!(stage.camera.is_none());
        assert_eq!(stage.light_count, 0);
        assert!(stage.draws.is_empty());
        assert_eq!(stage.lights, [Light3d::default(); 2]);
    }

    #[test]
    fn shader_uses_row_major_upload_convention_and_no_2d_y_flip() {
        // 结构防线：WGSL 必须左乘矩阵、不能出现 2D 那套 Y 翻转；深度/剔除也按设计固定。
        assert!(SHADER_3D.contains("obj.model * vec4<f32>(pos, 1.0)"));
        assert!(SHADER_3D.contains("frame.view_proj * world"));
        assert!(SHADER_3D.contains("obj.normal_world * vec4<f32>(normal, 0.0)"));
        assert!(!SHADER_3D.contains("1.0 - "));
        assert!(!SHADER_3D.contains("textureLoad"));
    }

    #[test]
    fn shader_3d_compiles_and_validates() {
        let module = wgpu::naga::front::wgsl::parse_str(SHADER_3D)
            .unwrap_or_else(|e| panic!("3D WGSL 解析失败:\n{}", e.emit_to_string(SHADER_3D)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("3D WGSL 校验失败: {e:?}"));
    }
}
