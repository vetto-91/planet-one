//! Motore di rendering `wgpu 30` (Vulkan / DX12 / Metal) Forward+ HDR per OneEngine.

use crate::asset::{AssetId, Assets, Handle};
use crate::color::{ClearColor, ClearColorConfig};
use crate::ecs::storage::Entity;
use crate::ecs::{App, Resource, With, World};
use crate::gizmos::GizmoBuffer;
use crate::image::{Extent3d, Image, RenderAssetUsages, TextureDimension, TextureFormat};
use crate::math::{Affine2, Mat4, UVec2, Vec2, Vec3, Vec4};
use crate::mesh::{
    Indices, InverseBindposes, Mesh, Mesh3d, PrimitiveTopology, SkinnedMesh, VertexAttributeValues,
};
use crate::render::components::*;
use crate::render::material::*;
use crate::render::post_shader::{BLOOM_WGSL, GIZMO_LINE_WGSL, POST_COMPOSITE_WGSL};
use crate::render::shaders::{
    COMMON_TYPES_WGSL, CUSTOM_WGSL_BINDINGS_WGSL, GRASS_INSTANCED_WGSL, PBR_FORWARD_PLUS_WGSL,
    SHADOW_WGSL, SKY_CLOUDS_WGSL, WATER_3D_WGSL,
};
use crate::time::Time;
use crate::transform::{
    GlobalTransform, InheritedVisibility, NoFrustumCulling, RenderLayers, VisibilityRange,
};
use crate::ui::{EguiStateResource, EguiWgpuRenderer};
use crate::window::{PresentMode, PrimaryWindow, Window};
use hashbrown::HashMap;
use std::sync::{Arc, Mutex};
use wgpu::util::DeviceExt;

const CSM_ATLAS_SIZE: u32 = 4096;
const CSM_TILE_SIZE: u32 = 2048;
const POINT_ATLAS_SIZE: u32 = 2048;
const POINT_TILE_SIZE: u32 = 256;
const MAX_SHADOWED_POINT_LIGHTS: usize = 10;
const MAX_GPU_LIGHTS: usize = 128;
const BLOOM_MIPS: usize = 5;

// --- Layout POD di vertici, istanze e buffer uniform/storage GPU ---

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    tangent: [f32; 4],
    color: [f32; 4],
    joints: [u32; 4],
    weights: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuInstance {
    m0: [f32; 4],
    m1: [f32; 4],
    m2: [f32; 4],
    m3: [f32; 4],
    meta: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniformsPod {
    view_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    inv_proj: [[f32; 4]; 4],
    cam_pos_time: [f32; 4],
    sun_dir_illum: [f32; 4],
    sun_color_ambient: [f32; 4],
    sky_zenith: [f32; 4],
    sky_horizon: [f32; 4],
    ground_bounce: [f32; 4],
    fog_color_density: [f32; 4],
    fog_inscatter: [f32; 4],
    wind_and_wet: [f32; 4],
    player_and_snow: [f32; 4],
    csm_proj0: [[f32; 4]; 4],
    csm_proj1: [[f32; 4]; 4],
    csm_proj2: [[f32; 4]; 4],
    csm_proj3: [[f32; 4]; 4],
    csm_splits: [f32; 4],
    light_shadow_cfg: [f32; 4],
    splat_cfg: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct GpuLightPod {
    pos_range: [f32; 4],
    color_shadow: [f32; 4],
    dir_spot: [f32; 4],
    extra: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MaterialUniformsPod {
    base_color: [f32; 4],
    emissive: [f32; 4],
    pbr_params: [f32; 4],
    uv_mat: [f32; 4],
    uv_off_domain: [f32; 4],
    fx_params: [f32; 4],
    custom_a: [f32; 4],
    custom_b: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ShadowPassUniformsPod {
    light_view_proj: [[f32; 4]; 4],
    light_pos_mode: [f32; 4],
    wind_time: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GrassParamsPod {
    center_radius: [f32; 4],
    height_cfg: [f32; 4],
    base_tint: [f32; 4],
    tip_tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BloomParamsPod {
    texel_size: [f32; 2],
    threshold: f32,
    intensity: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PostUniformsPod {
    inv_proj: [[f32; 4]; 4],
    texel_size: [f32; 2],
    sun_screen_uv: [f32; 2],
    sun_color_and_vis: [f32; 4],
    params0: [f32; 4],
    params1: [f32; 4],
    z_params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct GizmoVertexPod {
    pos: [f32; 3],
    color: [f32; 4],
}

// --- Estrattore generico per materiali custom (`ExtendedMaterial`, `SmokeMaterial`, `SkyDomeMaterial`) ---

#[derive(Clone)]
pub(crate) struct ExtractedDraw {
    pub entity: Entity,
    pub mesh_id: AssetId<Mesh>,
    pub mat_cache_key: u64,
    pub alpha_mode: AlphaMode,
    pub double_sided: bool,
    pub depth_bias: f32,
    pub custom_kind: CustomShaderKind,
    pub transform: Mat4,
    pub _world_pos: Vec3,
    pub max_scale: f32,
    pub cast_shadows: bool,
    pub receive_shadows: bool,
    pub sheltered: bool,
    pub no_frustum_cull: bool,
    pub vis_range: Option<(f32, f32)>,
    pub layers: RenderLayers,
    pub skin_offset: u32,
}

#[inline]
fn is_entity_sheltered(
    mut cur: Entity,
    sh_col: Option<&crate::ecs::storage::ComponentColumn<Sheltered>>,
    parent_col: Option<&crate::ecs::storage::ComponentColumn<crate::transform::ChildOf>>,
) -> bool {
    let Some(sh) = sh_col else {
        return false;
    };
    if sh.entities().is_empty() {
        return false;
    }
    for _ in 0..16 {
        if sh.contains(cur) {
            return true;
        }
        let Some((p, _, _)) = parent_col.and_then(|c| c.get(cur)) else {
            break;
        };
        cur = p.0;
    }
    false
}

type CustomExtractorFn = fn(
    &World,
    &mut WgpuEngine,
    &mut Vec<ExtractedDraw>,
    &mut Option<([f32; 4], [f32; 4], [f32; 4])>,
    &HashMap<Entity, u32>,
);

#[derive(Default)]
pub(crate) struct CustomMaterialRegistry {
    extractors: Vec<(std::any::TypeId, CustomExtractorFn)>,
}
impl Resource for CustomMaterialRegistry {}

pub(crate) fn register_custom_material_extractor<M: Material>(app: &mut App) {
    let tid = std::any::TypeId::of::<M>();
    if tid == std::any::TypeId::of::<StandardMaterial>() {
        return;
    }
    app.init_resource::<CustomMaterialRegistry>();
    let mut reg = app.world_mut().resource_mut::<CustomMaterialRegistry>();
    if reg.extractors.iter().any(|(id, _)| *id == tid) {
        return;
    }
    reg.extractors.push((tid, extract_material_type::<M>));
}

fn extract_material_type<M: Material>(
    world: &World,
    eng: &mut WgpuEngine,
    out: &mut Vec<ExtractedDraw>,
    sky_override: &mut Option<([f32; 4], [f32; 4], [f32; 4])>,
    skin_offsets: &HashMap<Entity, u32>,
) {
    let Some(mats) = world.get_resource::<Assets<M>>() else {
        return;
    };
    let Some(col) = world.column::<MeshMaterial3d<M>>() else {
        return;
    };
    let type_salt = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::any::TypeId::of::<M>().hash(&mut h);
        h.finish()
    };

    // Prepara il BindGroup GPU una sola volta per ciascun materiale unico in `Assets<M>` (~15 materiali
    // invece di clonare e allocare `Box<StandardMaterial>` per ~4500 alberi/cespugli/rocce a ogni frame!).
    for (mat_id, _) in mats.iter() {
        let Some((mat, mat_gen)) = mats.get_with_generation(mat_id) else {
            continue;
        };
        let custom_kind = mat.custom_shader_kind();
        if matches!(custom_kind, CustomShaderKind::SkyDome { .. }) {
            continue;
        }
        let mut std_mat = mat.base_material().cloned().unwrap_or_default();
        std_mat.alpha_mode = mat.alpha_mode();
        if matches!(custom_kind, CustomShaderKind::FoliageWind { .. })
            && std_mat.shading_domain == ShadingDomain::Standard
        {
            std_mat.shading_domain = ShadingDomain::Foliage;
            std_mat.subsurface_strength = 0.55;
        }
        let mat_cache_key = type_salt ^ mat_id.raw().wrapping_mul(0x9E37_79B9_7F4A_7C15);
        prepare_material_bg(eng, mat_cache_key, mat_gen, &std_mat, custom_kind);
    }

    let iv_col = world.column::<InheritedVisibility>();
    let Some(m3d_col) = world.column::<Mesh3d>() else {
        return;
    };
    let gt_col = world.column::<GlobalTransform>();
    let vr_col = world.column::<VisibilityRange>();
    let rl_col = world.column::<RenderLayers>();
    let nsc_col = world.column::<NotShadowCaster>();
    let nsr_col = world.column::<NotShadowReceiver>();
    let nfc_col = world.column::<NoFrustumCulling>();
    let sh_col = world.column::<Sheltered>();
    let parent_col = world.column::<crate::transform::ChildOf>();

    for &entity in col.entities() {
        if iv_col
            .and_then(|c| c.get(entity))
            .is_some_and(|(v, _, _)| !v.get())
        {
            continue;
        }
        let Some((m3d, _, _)) = m3d_col.get(entity) else {
            continue;
        };
        let Some((mat_h, _, _)) = col.get(entity) else {
            continue;
        };
        let Some(mat) = mats.get(&mat_h.0) else {
            continue;
        };
        let custom_kind = mat.custom_shader_kind();
        if let CustomShaderKind::SkyDome {
            zenith,
            horizon,
            ground,
            ..
        } = custom_kind
        {
            *sky_override = Some((zenith, horizon, ground));
            continue;
        }

        let gt = gt_col
            .and_then(|c| c.get(entity))
            .map_or(GlobalTransform::IDENTITY, |(g, _, _)| *g);
        let (scale, _, trans) = gt.to_scale_rotation_translation();
        let max_scale = scale.x.abs().max(scale.y.abs()).max(scale.z.abs());

        let vis_range = vr_col
            .and_then(|c| c.get(entity))
            .map(|(vr, _, _)| (vr.start_margin.start, vr.end_margin.end));
        let layers = rl_col
            .and_then(|c| c.get(entity))
            .map(|(l, _, _)| *l)
            .unwrap_or_default();

        let alpha_mode = mat.alpha_mode();
        let (double_sided, depth_bias, mat_sheltered) = if let Some(base) = mat.base_material() {
            (
                base.double_sided || base.cull_mode.is_none(),
                base.depth_bias,
                !base.weather_exposed,
            )
        } else {
            (true, 0.0, false)
        };

        out.push(ExtractedDraw {
            entity,
            mesh_id: m3d.0.id(),
            mat_cache_key: type_salt ^ mat_h.0.id().raw().wrapping_mul(0x9E37_79B9_7F4A_7C15),
            alpha_mode,
            double_sided,
            depth_bias,
            custom_kind,
            transform: gt.to_matrix(),
            _world_pos: trans,
            max_scale,
            cast_shadows: !nsc_col.is_some_and(|c| c.contains(entity)),
            receive_shadows: !nsr_col.is_some_and(|c| c.contains(entity)),
            sheltered: mat_sheltered || is_entity_sheltered(entity, sh_col, parent_col),
            no_frustum_cull: nfc_col.is_some_and(|c| c.contains(entity)),
            vis_range,
            layers,
            skin_offset: skin_offsets.get(&entity).copied().unwrap_or(u32::MAX),
        });
    }
}

// --- Risorse GPU cachate ---

struct GpuMesh {
    generation: u64,
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    index_count: u32,
    topology: PrimitiveTopology,
    local_center: Vec3,
    local_radius: f32,
}

struct GpuTex {
    generation: u64,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
}

struct CachedMatBindGroup {
    mat_gen: u64,
    tex_sig: u64,
    custom_wgsl: Option<AssetId<WgslShader>>,
    _ubuf: wgpu::Buffer,
    pbr_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    water_bg: wgpu::BindGroup,
}

struct CustomGpuShader {
    generation: u64,
    opaque_cull_pipe: wgpu::RenderPipeline,
    opaque_nocull_pipe: wgpu::RenderPipeline,
    alpha_blend_pipe: wgpu::RenderPipeline,
    alpha_add_pipe: wgpu::RenderPipeline,
}

struct HdrTargets {
    width: u32,
    height: u32,
    hdr_tex: wgpu::Texture,
    hdr_view: wgpu::TextureView,
    hdr_copy_tex: wgpu::Texture,
    _hdr_copy_view: wgpu::TextureView,
    depth_tex: wgpu::Texture,
    depth_view: wgpu::TextureView,
    depth_copy_tex: wgpu::Texture,
    _depth_copy_view: wgpu::TextureView,
    water_scene_bg: wgpu::BindGroup,
    bloom_texs: Vec<(u32, u32, wgpu::Texture, wgpu::TextureView)>,
}

enum OutputSurface {
    Window {
        _window: Arc<winit::window::Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        supported_present_modes: Vec<wgpu::PresentMode>,
        copy_tex: wgpu::Texture,
        copy_view: wgpu::TextureView,
    },
    Headless {
        width: u32,
        height: u32,
        _format: wgpu::TextureFormat,
        tex: wgpu::Texture,
        view: wgpu::TextureView,
    },
}

struct WgpuEngine {
    device: wgpu::Device,
    queue: wgpu::Queue,
    output: OutputSurface,
    target_format: wgpu::TextureFormat,

    // Samplers & fallback textures
    shadow_comp_samp: wgpu::Sampler,
    linear_repeat_samp: wgpu::Sampler,
    linear_clamp_samp: wgpu::Sampler,
    white_tex: GpuTex,
    flat_normal_tex: GpuTex,
    black_tex: GpuTex,

    // Shadow atlases
    _csm_tex: wgpu::Texture,
    csm_view: wgpu::TextureView,
    _point_shadow_tex: wgpu::Texture,
    point_shadow_view: wgpu::TextureView,

    // Buffers dinamici persistenti
    frame_ubuf: wgpu::Buffer,
    lights_sbuf: wgpu::Buffer,
    skins_sbuf: wgpu::Buffer,
    skins_capacity: usize,
    instances_vbuf: wgpu::Buffer,
    instances_capacity: usize,
    post_ubuf: wgpu::Buffer,
    grass_ubuf: wgpu::Buffer,
    gizmo_ubuf: wgpu::Buffer,

    // BindGroupLayouts
    frame_bgl: wgpu::BindGroupLayout,
    mat_pbr_bgl: wgpu::BindGroupLayout,
    shadow_pass_bgl: wgpu::BindGroupLayout,
    shadow_mat_bgl: wgpu::BindGroupLayout,
    water_mat_bgl: wgpu::BindGroupLayout,
    water_scene_bgl: wgpu::BindGroupLayout,
    grass_bgl: wgpu::BindGroupLayout,
    bloom_bgl: wgpu::BindGroupLayout,
    post_bgl: wgpu::BindGroupLayout,
    gizmo_bgl: wgpu::BindGroupLayout,

    // Pipelines
    pbr_pl: wgpu::PipelineLayout,
    pbr_mod: wgpu::ShaderModule,
    shadow_cull_back_pipe: wgpu::RenderPipeline,
    shadow_cull_none_pipe: wgpu::RenderPipeline,
    sky_pipe: wgpu::RenderPipeline,
    pbr_opaque_cull_pipe: wgpu::RenderPipeline,
    pbr_opaque_nocull_pipe: wgpu::RenderPipeline,
    pbr_alpha_blend_pipe: wgpu::RenderPipeline,
    pbr_alpha_add_pipe: wgpu::RenderPipeline,
    grass_pipe: wgpu::RenderPipeline,
    water_pipe: wgpu::RenderPipeline,
    bloom_prefilter_pipe: wgpu::RenderPipeline,
    bloom_down_pipe: wgpu::RenderPipeline,
    bloom_up_pipe: wgpu::RenderPipeline,
    post_composite_pipe: wgpu::RenderPipeline,
    gizmo_line_pipe: wgpu::RenderPipeline,

    hdr: HdrTargets,
    egui_renderer: EguiWgpuRenderer,

    // Caches
    meshes: HashMap<AssetId<Mesh>, GpuMesh>,
    textures: HashMap<AssetId<Image>, GpuTex>,
    custom_shaders: HashMap<AssetId<WgslShader>, CustomGpuShader>,
    mat_bgs: HashMap<u64, CachedMatBindGroup>,
    csm_pass_slots: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    pt_pass_slots: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    shadow_slots_skins_cap: usize,
    smoothed_exposure: f32,
    prev_headless_sub: Option<wgpu::SubmissionIndex>,
}

#[derive(Clone)]
struct RendererHandle(Arc<Mutex<WgpuEngine>>);
impl Resource for RendererHandle {}

// --- Creazione Device, Mipmaps e Pipeline ---

fn vertex_layout_desc() -> [Option<wgpu::VertexBufferLayout<'static>>; 2] {
    const V_ATTRS: [wgpu::VertexAttribute; 7] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 12,
            shader_location: 1,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 24,
            shader_location: 2,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 3,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 4,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x4,
            offset: 64,
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 80,
            shader_location: 6,
        },
    ];
    const I_ATTRS: [wgpu::VertexAttribute; 5] = [
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 8,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 9,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 10,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 48,
            shader_location: 11,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Uint32x4,
            offset: 64,
            shader_location: 12,
        },
    ];
    [
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &V_ATTRS,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GpuInstance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &I_ATTRS,
        }),
    ]
}

fn create_solid_1x1(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rgba: [u8; 4],
    srgb: bool,
) -> GpuTex {
    let format = if srgb {
        wgpu::TextureFormat::Rgba8UnormSrgb
    } else {
        wgpu::TextureFormat::Rgba8Unorm
    };
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("solid_1x1"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &rgba,
    );
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    GpuTex {
        generation: 1,
        _texture: tex,
        view,
    }
}

fn create_hdr_targets(
    device: &wgpu::Device,
    water_scene_bgl: &wgpu::BindGroupLayout,
    width: u32,
    height: u32,
) -> HdrTargets {
    let w = width.max(2);
    let h = height.max(2);
    let mk_color = |label| {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        (tex, view)
    };
    let mk_depth = |label| {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        (tex, view)
    };

    let (hdr_tex, hdr_view) = mk_color("hdr_scene_color");
    let (hdr_copy_tex, hdr_copy_view) = mk_color("hdr_scene_color_copy");
    let (depth_tex, depth_view) = mk_depth("hdr_scene_depth");
    let (depth_copy_tex, depth_copy_view) = mk_depth("hdr_scene_depth_copy");

    let water_scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("water_scene_bg"),
        layout: water_scene_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&hdr_copy_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&depth_copy_view),
            },
        ],
    });

    let mut bloom_texs = Vec::with_capacity(BLOOM_MIPS);
    let mut bw = (w / 2).max(1);
    let mut bh = (h / 2).max(1);
    for i in 0..BLOOM_MIPS {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bloom_mip"),
            size: wgpu::Extent3d {
                width: bw,
                height: bh,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        bloom_texs.push((bw, bh, tex, view));
        let _ = i;
        bw = (bw / 2).max(1);
        bh = (bh / 2).max(1);
    }

    HdrTargets {
        width: w,
        height: h,
        hdr_tex,
        hdr_view,
        hdr_copy_tex,
        _hdr_copy_view: hdr_copy_view,
        depth_tex,
        depth_view,
        depth_copy_tex,
        _depth_copy_view: depth_copy_view,
        water_scene_bg,
        bloom_texs,
    }
}

fn select_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> wgpu::Adapter {
    let wanted = std::env::var("WGPU_ADAPTER_NAME")
        .ok()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let adapters =
        futures_lite::future::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    if let Some(ref needle) = wanted {
        for a in &adapters {
            if a.get_info().name.to_ascii_lowercase().contains(needle)
                && surface.is_none_or(|s| a.is_surface_supported(s))
            {
                return a.clone();
            }
        }
    }

    // Preferisce sempre DiscreteGpu (RTX 3080 Ti) rispetto a IntegratedGpu o Cpu/llvmpipe.
    let mut best: Option<(i32, wgpu::Adapter)> = None;
    for a in adapters {
        if surface.is_some_and(|s| !a.is_surface_supported(s)) {
            continue;
        }
        let info = a.get_info();
        let score = match info.device_type {
            wgpu::DeviceType::DiscreteGpu => 400,
            wgpu::DeviceType::IntegratedGpu => 300,
            wgpu::DeviceType::VirtualGpu => 200,
            wgpu::DeviceType::Other => 100,
            wgpu::DeviceType::Cpu => 10,
        } + if info.backend == wgpu::Backend::Vulkan {
            20
        } else {
            0
        };
        if best.as_ref().is_none_or(|(b, _)| score > *b) {
            best = Some((score, a));
        }
    }

    if let Some((_, a)) = best {
        return a;
    }

    futures_lite::future::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: surface,
        apply_limit_buckets: false,
    }))
    .expect("Nessun adattatore grafico Vulkan/DX12/Metal trovato da OneEngine")
}

pub(crate) fn init_headless_renderer(app: &mut App) {
    if app.world().contains_resource::<RendererHandle>() {
        return;
    }
    let (w, h) = parse_headless_size();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = select_adapter(&instance, None);
    let info = adapter.get_info();
    tracing::info!("{info:?}");
    app.insert_resource(RenderAdapterInfo(info));

    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let (device, queue) = build_device(&adapter);
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("headless_output_tex"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
    let output = OutputSurface::Headless {
        width: w,
        height: h,
        _format: format,
        tex,
        view,
    };
    let engine = build_engine(device, queue, output, format, w, h);
    app.insert_resource(RendererHandle(Arc::new(Mutex::new(engine))));
    app.init_resource::<AtmosphereRenderSettings>();
    app.init_resource::<GpuGrassSettings>();
    app.init_resource::<TerrainSplatResources>();
    app.init_resource::<RenderFrameStats>();
}

pub(crate) fn init_windowed_renderer(app: &mut App, window: Arc<winit::window::Window>) {
    if app.world().contains_resource::<RendererHandle>() {
        return;
    }
    let sz = window.inner_size();
    let w = sz.width.max(1);
    let h = sz.height.max(1);

    let desc = wgpu::InstanceDescriptor::new_with_display_handle(Box::new(Arc::clone(&window)));
    let instance = wgpu::Instance::new(desc);
    let surface = instance
        .create_surface(Arc::clone(&window))
        .expect("Impossibile creare la superficie Vulkan/DX12/Metal sulla finestra");
    let adapter = select_adapter(&instance, Some(&surface));
    let info = adapter.get_info();
    tracing::info!("{info:?}");
    app.insert_resource(RenderAdapterInfo(info));

    let (device, queue) = build_device(&adapter);
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(wgpu::TextureFormat::is_srgb)
        .unwrap_or(caps.formats[0]);
    let supported_present_modes = caps.present_modes.clone();
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: w,
        height: h,
        present_mode: PresentMode::AutoVsync.to_wgpu(&supported_present_modes),
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &config);

    let copy_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window_screenshot_copy"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let copy_view = copy_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let output = OutputSurface::Window {
        _window: window,
        surface,
        config,
        supported_present_modes,
        copy_tex,
        copy_view,
    };
    let engine = build_engine(device, queue, output, format, w, h);
    app.insert_resource(RendererHandle(Arc::new(Mutex::new(engine))));
    app.init_resource::<AtmosphereRenderSettings>();
    app.init_resource::<GpuGrassSettings>();
    app.init_resource::<TerrainSplatResources>();
    app.init_resource::<RenderFrameStats>();
}

pub(crate) fn resize_window_renderer(app: &mut App, width: u32, height: u32) {
    let Some(handle) = app.world().get_resource::<RendererHandle>().cloned() else {
        return;
    };
    let mut eng = handle.0.lock().unwrap();
    let w = width.max(1);
    let h = height.max(1);
    let WgpuEngine {
        ref device,
        ref mut output,
        ..
    } = *eng;
    if let OutputSurface::Window {
        ref surface,
        ref mut config,
        ref mut copy_tex,
        ref mut copy_view,
        ..
    } = *output
        && (config.width != w || config.height != h)
    {
        config.width = w;
        config.height = h;
        surface.configure(device, config);
        *copy_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("window_screenshot_copy"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        *copy_view = copy_tex.create_view(&wgpu::TextureViewDescriptor::default());
    }
}

fn parse_headless_size() -> (u32, u32) {
    if let Ok(s) = std::env::var("ONE_ENGINE_SIZE").or_else(|_| std::env::var("PLANET_ONE_SIZE"))
        && let Some((a, b)) = s.trim().split_once(['x', 'X', '*'])
        && let (Ok(w), Ok(h)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>())
    {
        return (w.clamp(64, 7680), h.clamp(64, 4320));
    }
    (1280, 720)
}

fn build_device(adapter: &wgpu::Adapter) -> (wgpu::Device, wgpu::Queue) {
    let mut limits = wgpu::Limits::default();
    limits.max_texture_dimension_2d = adapter.limits().max_texture_dimension_2d.min(8192);
    limits.max_bind_groups = adapter.limits().max_bind_groups.max(4);
    limits.max_sampled_textures_per_shader_stage = adapter
        .limits()
        .max_sampled_textures_per_shader_stage
        .max(24);
    futures_lite::future::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("one_engine_device"),
        required_features: wgpu::Features::empty(),
        required_limits: limits,
        experimental_features: Default::default(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .expect("Impossibile aprire il dispositivo logico wgpu")
}

#[allow(clippy::too_many_lines)]
fn build_engine(
    device: wgpu::Device,
    queue: wgpu::Queue,
    output: OutputSurface,
    target_format: wgpu::TextureFormat,
    init_w: u32,
    init_h: u32,
) -> WgpuEngine {
    let shadow_comp_samp = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("shadow_comp_samp"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    let linear_repeat_samp = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("linear_repeat_16x"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    let linear_clamp_samp = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("linear_clamp"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    let white_tex = create_solid_1x1(&device, &queue, [255, 255, 255, 255], false);
    let flat_normal_tex = create_solid_1x1(&device, &queue, [128, 128, 255, 255], false);
    let black_tex = create_solid_1x1(&device, &queue, [0, 0, 0, 255], false);

    let csm_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("csm_shadow_atlas_4k"),
        size: wgpu::Extent3d {
            width: CSM_ATLAS_SIZE,
            height: CSM_ATLAS_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let csm_view = csm_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let point_shadow_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("point_shadow_atlas_2k"),
        size: wgpu::Extent3d {
            width: POINT_ATLAS_SIZE,
            height: POINT_ATLAS_SIZE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let point_shadow_view = point_shadow_tex.create_view(&wgpu::TextureViewDescriptor::default());

    let frame_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("frame_ubuf"),
        size: std::mem::size_of::<FrameUniformsPod>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let lights_sbuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lights_sbuf"),
        size: (MAX_GPU_LIGHTS * std::mem::size_of::<GpuLightPod>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let skins_capacity = 4096usize;
    let skins_sbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("skins_sbuf"),
        contents: bytemuck::cast_slice(&vec![Mat4::IDENTITY.to_cols_array_2d(); skins_capacity]),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    });
    let instances_capacity = 16_384usize;
    let instances_vbuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances_vbuf"),
        size: (instances_capacity * std::mem::size_of::<GpuInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let post_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("post_ubuf"),
        size: std::mem::size_of::<PostUniformsPod>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let grass_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("grass_ubuf"),
        size: std::mem::size_of::<GrassParamsPod>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let gizmo_ubuf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gizmo_ubuf"),
        size: 64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // --- BindGroupLayouts ---
    let tex2d_entry = |binding: u32, vis: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };

    let mut frame_entries = vec![
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 5,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 6,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 7,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    for b in 8..=18 {
        frame_entries.push(tex2d_entry(b, wgpu::ShaderStages::FRAGMENT));
    }
    let frame_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frame_bgl"),
        entries: &frame_entries,
    });

    let mat_pbr_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mat_pbr_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(2, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(3, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(4, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(5, wgpu::ShaderStages::FRAGMENT),
        ],
    });

    let shadow_pass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow_pass_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let shadow_mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("shadow_mat_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
        ],
    });

    let water_mat_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("water_mat_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(2, wgpu::ShaderStages::FRAGMENT),
        ],
    });

    let water_scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("water_scene_bgl"),
        entries: &[
            tex2d_entry(0, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ],
    });

    let grass_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("grass_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
        ],
    });

    let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("bloom_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("post_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            tex2d_entry(1, wgpu::ShaderStages::FRAGMENT),
            tex2d_entry(2, wgpu::ShaderStages::FRAGMENT),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });

    let gizmo_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("gizmo_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });

    // --- Compilazione Shader WGSL ---
    let mk_shader = |label, src: &str| {
        let full = format!("{COMMON_TYPES_WGSL}\n{src}");
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(full.into()),
        })
    };
    let shadow_mod = mk_shader("shadow_wgsl", SHADOW_WGSL);
    let sky_mod = mk_shader("sky_clouds_wgsl", SKY_CLOUDS_WGSL);
    let pbr_mod = mk_shader("pbr_forward_plus_wgsl", PBR_FORWARD_PLUS_WGSL);
    let grass_mod = mk_shader("grass_instanced_wgsl", GRASS_INSTANCED_WGSL);
    let water_mod = mk_shader("water_3d_wgsl", WATER_3D_WGSL);
    let bloom_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("bloom_wgsl"),
        source: wgpu::ShaderSource::Wgsl(BLOOM_WGSL.into()),
    });
    let post_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("post_composite_wgsl"),
        source: wgpu::ShaderSource::Wgsl(POST_COMPOSITE_WGSL.into()),
    });
    let gizmo_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("gizmo_line_wgsl"),
        source: wgpu::ShaderSource::Wgsl(GIZMO_LINE_WGSL.into()),
    });

    let vbufs = vertex_layout_desc();

    // Shadow Pipelines
    let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shadow_pl"),
        bind_group_layouts: &[Some(&shadow_pass_bgl), Some(&shadow_mat_bgl)],
        immediate_size: 0,
    });
    let mk_shadow_pipe = |cull_mode| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow_pipe"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState {
                module: &shadow_mod,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &vbufs,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shadow_mod,
                entry_point: Some("fs_shadow"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 1.75,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let shadow_cull_back_pipe = mk_shadow_pipe(Some(wgpu::Face::Back));
    let shadow_cull_none_pipe = mk_shadow_pipe(None);

    // Sky Pipeline
    let sky_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("sky_pl"),
        bind_group_layouts: &[Some(&frame_bgl)],
        immediate_size: 0,
    });
    let sky_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sky_pipe"),
        layout: Some(&sky_pl),
        vertex: wgpu::VertexState {
            module: &sky_mod,
            entry_point: Some("vs_sky"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &sky_mod,
            entry_point: Some("fs_sky"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    // PBR Forward+ Pipelines
    let pbr_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("pbr_pl"),
        bind_group_layouts: &[Some(&frame_bgl), Some(&mat_pbr_bgl)],
        immediate_size: 0,
    });
    let mk_pbr_pipe = |cull_mode, depth_write: bool, blend: Option<wgpu::BlendState>| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr_pipe"),
            layout: Some(&pbr_pl),
            vertex: wgpu::VertexState {
                module: &pbr_mod,
                entry_point: Some("vs_pbr"),
                compilation_options: Default::default(),
                buffers: &vbufs,
            },
            fragment: Some(wgpu::FragmentState {
                module: &pbr_mod,
                entry_point: Some("fs_pbr"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(depth_write),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let pbr_opaque_cull_pipe = mk_pbr_pipe(Some(wgpu::Face::Back), true, None);
    let pbr_opaque_nocull_pipe = mk_pbr_pipe(None, true, None);
    let pbr_alpha_blend_pipe = mk_pbr_pipe(None, false, Some(wgpu::BlendState::ALPHA_BLENDING));
    let pbr_alpha_add_pipe = mk_pbr_pipe(
        None,
        false,
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        }),
    );

    // Grass Instanced Pipeline (7-vertex TriangleStrip per blade)
    let grass_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("grass_pl"),
        bind_group_layouts: &[Some(&frame_bgl), Some(&grass_bgl)],
        immediate_size: 0,
    });
    let grass_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("grass_pipe"),
        layout: Some(&grass_pl),
        vertex: wgpu::VertexState {
            module: &grass_mod,
            entry_point: Some("vs_grass"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &grass_mod,
            entry_point: Some("fs_grass"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            strip_index_format: None,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    // Water 3D Pipeline
    let water_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("water_pl"),
        bind_group_layouts: &[
            Some(&frame_bgl),
            Some(&water_mat_bgl),
            Some(&water_scene_bgl),
        ],
        immediate_size: 0,
    });
    let water_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("water_pipe"),
        layout: Some(&water_pl),
        vertex: wgpu::VertexState {
            module: &water_mod,
            entry_point: Some("vs_water"),
            compilation_options: Default::default(),
            buffers: &vbufs,
        },
        fragment: Some(wgpu::FragmentState {
            module: &water_mod,
            entry_point: Some("fs_water"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    // Bloom Pipelines
    let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("bloom_pl"),
        bind_group_layouts: &[Some(&bloom_bgl)],
        immediate_size: 0,
    });
    let mk_bloom_pipe = |entry: &str, additive: bool| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: Some(&bloom_pl),
            vertex: wgpu::VertexState {
                module: &bloom_mod,
                entry_point: Some("vs_fullscreen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_mod,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba16Float,
                    blend: if additive {
                        Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent::OVER,
                        })
                    } else {
                        None
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    let bloom_prefilter_pipe = mk_bloom_pipe("fs_prefilter_downsample", false);
    let bloom_down_pipe = mk_bloom_pipe("fs_downsample", false);
    let bloom_up_pipe = mk_bloom_pipe("fs_upsample", true);

    // Post-Composite Pipeline
    let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("post_pl"),
        bind_group_layouts: &[Some(&post_bgl)],
        immediate_size: 0,
    });
    let post_composite_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("post_composite_pipe"),
        layout: Some(&post_pl),
        vertex: wgpu::VertexState {
            module: &post_mod,
            entry_point: Some("vs_fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &post_mod,
            entry_point: Some("fs_composite"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    // Gizmo Line Pipeline
    let gizmo_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("gizmo_pl"),
        bind_group_layouts: &[Some(&gizmo_bgl)],
        immediate_size: 0,
    });
    let gizmo_line_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("gizmo_line_pipe"),
        layout: Some(&gizmo_pl),
        vertex: wgpu::VertexState {
            module: &gizmo_mod,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<GizmoVertexPod>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x3,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x4,
                        offset: 12,
                        shader_location: 1,
                    },
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &gizmo_mod,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::LineList,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });

    let hdr = create_hdr_targets(&device, &water_scene_bgl, init_w, init_h);
    let egui_renderer = EguiWgpuRenderer::new(&device, target_format);

    WgpuEngine {
        device,
        queue,
        output,
        target_format,
        shadow_comp_samp,
        linear_repeat_samp,
        linear_clamp_samp,
        white_tex,
        flat_normal_tex,
        black_tex,
        _csm_tex: csm_tex,
        csm_view,
        _point_shadow_tex: point_shadow_tex,
        point_shadow_view,
        frame_ubuf,
        lights_sbuf,
        skins_sbuf,
        skins_capacity,
        instances_vbuf,
        instances_capacity,
        post_ubuf,
        grass_ubuf,
        gizmo_ubuf,
        frame_bgl,
        mat_pbr_bgl,
        shadow_pass_bgl,
        shadow_mat_bgl,
        water_mat_bgl,
        water_scene_bgl,
        grass_bgl,
        bloom_bgl,
        post_bgl,
        gizmo_bgl,
        pbr_pl,
        pbr_mod,
        shadow_cull_back_pipe,
        shadow_cull_none_pipe,
        sky_pipe,
        pbr_opaque_cull_pipe,
        pbr_opaque_nocull_pipe,
        pbr_alpha_blend_pipe,
        pbr_alpha_add_pipe,
        grass_pipe,
        water_pipe,
        bloom_prefilter_pipe,
        bloom_down_pipe,
        bloom_up_pipe,
        post_composite_pipe,
        gizmo_line_pipe,
        hdr,
        egui_renderer,
        meshes: HashMap::new(),
        textures: HashMap::new(),
        custom_shaders: HashMap::new(),
        mat_bgs: HashMap::new(),
        csm_pass_slots: Vec::new(),
        pt_pass_slots: Vec::new(),
        shadow_slots_skins_cap: 0,
        smoothed_exposure: 1.0,
        prev_headless_sub: None,
    }
}

fn ensure_shadow_pass_slots(eng: &mut WgpuEngine, need_csm: usize, need_pt: usize) {
    let mk_bg = |device: &wgpu::Device,
                 bgl: &wgpu::BindGroupLayout,
                 ubuf: &wgpu::Buffer,
                 skins: &wgpu::Buffer,
                 samp: &wgpu::Sampler| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow_pass_bg_cached"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: skins.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(samp),
                },
            ],
        })
    };

    let skins_reallocated = eng.shadow_slots_skins_cap != eng.skins_capacity;
    if skins_reallocated {
        for (ubuf, bg) in &mut eng.csm_pass_slots {
            *bg = mk_bg(
                &eng.device,
                &eng.shadow_pass_bgl,
                ubuf,
                &eng.skins_sbuf,
                &eng.linear_repeat_samp,
            );
        }
        for (ubuf, bg) in &mut eng.pt_pass_slots {
            *bg = mk_bg(
                &eng.device,
                &eng.shadow_pass_bgl,
                ubuf,
                &eng.skins_sbuf,
                &eng.linear_repeat_samp,
            );
        }
        eng.shadow_slots_skins_cap = eng.skins_capacity;
    }

    let ubuf_size = std::mem::size_of::<ShadowPassUniformsPod>() as u64;
    while eng.csm_pass_slots.len() < need_csm {
        let ubuf = eng.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("csm_ubuf_cached"),
            size: ubuf_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = mk_bg(
            &eng.device,
            &eng.shadow_pass_bgl,
            &ubuf,
            &eng.skins_sbuf,
            &eng.linear_repeat_samp,
        );
        eng.csm_pass_slots.push((ubuf, bg));
    }
    while eng.pt_pass_slots.len() < need_pt {
        let ubuf = eng.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pt_sh_ubuf_cached"),
            size: ubuf_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = mk_bg(
            &eng.device,
            &eng.shadow_pass_bgl,
            &ubuf,
            &eng.skins_sbuf,
            &eng.linear_repeat_samp,
        );
        eng.pt_pass_slots.push((ubuf, bg));
    }
}

// --- Upload Mesh & Texture con generazione automatica di Mipmap ---

fn sync_gpu_custom_shaders(eng: &mut WgpuEngine, assets: &Assets<WgslShader>) {
    let vbufs = vertex_layout_desc();
    for (id, _) in assets.iter() {
        let Some((shader, ver)) = assets.get_with_generation(id) else {
            continue;
        };
        if eng
            .custom_shaders
            .get(&id)
            .is_some_and(|s| s.generation == ver)
        {
            continue;
        }

        let full_wgsl = if shader.source.contains("@group(1)") {
            format!("{COMMON_TYPES_WGSL}\n{}", shader.source)
        } else {
            format!(
                "{COMMON_TYPES_WGSL}\n{CUSTOM_WGSL_BINDINGS_WGSL}\n{}",
                shader.source
            )
        };
        let user_mod = eng
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("custom_user_wgsl"),
                source: wgpu::ShaderSource::Wgsl(full_wgsl.into()),
            });

        let (vs_mod, vs_entry): (&wgpu::ShaderModule, &str) = match shader.vertex_entry.as_deref() {
            Some(ve) => (&user_mod, ve),
            None => (&eng.pbr_mod, "vs_pbr"),
        };
        let fs_entry = shader.fragment_entry.as_str();

        let mk_pipe = |cull_mode, depth_write: bool, blend: Option<wgpu::BlendState>| {
            eng.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("custom_user_pipe"),
                    layout: Some(&eng.pbr_pl),
                    vertex: wgpu::VertexState {
                        module: vs_mod,
                        entry_point: Some(vs_entry),
                        compilation_options: Default::default(),
                        buffers: &vbufs,
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &user_mod,
                        entry_point: Some(fs_entry),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba16Float,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        cull_mode,
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(depth_write),
                        depth_compare: Some(wgpu::CompareFunction::LessEqual),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                })
        };

        let opaque_cull_pipe = mk_pipe(Some(wgpu::Face::Back), true, None);
        let opaque_nocull_pipe = mk_pipe(None, true, None);
        let alpha_blend_pipe = mk_pipe(None, false, Some(wgpu::BlendState::ALPHA_BLENDING));
        let alpha_add_pipe = mk_pipe(
            None,
            false,
            Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::SrcAlpha,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::OVER,
            }),
        );

        eng.custom_shaders.insert(
            id,
            CustomGpuShader {
                generation: ver,
                opaque_cull_pipe,
                opaque_nocull_pipe,
                alpha_blend_pipe,
                alpha_add_pipe,
            },
        );
    }
}

fn sync_gpu_meshes(eng: &mut WgpuEngine, assets: &Assets<Mesh>) {
    for (id, _) in assets.iter() {
        let Some((mesh, ver)) = assets.get_with_generation(id) else {
            continue;
        };
        if eng.meshes.get(&id).is_some_and(|m| m.generation == ver) {
            continue;
        }
        if let Some(gpu_mesh) = upload_mesh(&eng.device, mesh, ver) {
            eng.meshes.insert(id, gpu_mesh);
        }
    }
}

fn upload_mesh(device: &wgpu::Device, mesh: &Mesh, generation: u64) -> Option<GpuMesh> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let n = positions.len();
    if n == 0 {
        return None;
    }

    let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };
    let uvs = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };
    let tangents = match mesh.attribute(Mesh::ATTRIBUTE_TANGENT) {
        Some(VertexAttributeValues::Float32x4(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };
    let colors_f32 = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };
    let joints_u16 = match mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX) {
        Some(VertexAttributeValues::Uint16x4(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };
    let weights_f32 = match mesh.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT) {
        Some(VertexAttributeValues::Float32x4(v)) if v.len() == n => Some(v.as_slice()),
        _ => None,
    };

    let mut bmin = Vec3::splat(f32::INFINITY);
    let mut bmax = Vec3::splat(f32::NEG_INFINITY);
    let mut verts = Vec::with_capacity(n);

    for i in 0..n {
        let p = positions[i];
        let pv = Vec3::from_array(p);
        bmin = bmin.min(pv);
        bmax = bmax.max(pv);
        let nor = normals.map_or([0.0, 1.0, 0.0], |v| v[i]);
        let uv = uvs.map_or([0.0, 0.0], |v| v[i]);
        let tan = tangents.map_or([1.0, 0.0, 0.0, 1.0], |v| v[i]);
        let col = colors_f32.map_or([1.0, 1.0, 1.0, 1.0], |v| v[i]);
        let j = joints_u16.map_or([0, 0, 0, 0], |v| {
            [
                v[i][0] as u32,
                v[i][1] as u32,
                v[i][2] as u32,
                v[i][3] as u32,
            ]
        });
        let w = weights_f32.map_or([1.0, 0.0, 0.0, 0.0], |v| v[i]);
        verts.push(GpuVertex {
            pos: p,
            normal: nor,
            uv,
            tangent: tan,
            color: col,
            joints: j,
            weights: w,
        });
    }

    let indices: Vec<u32> = match mesh.indices() {
        Some(Indices::U32(v)) => v.clone(),
        Some(Indices::U16(v)) => v.iter().map(|&x| x as u32).collect(),
        None => (0..n as u32).collect(),
    };
    if indices.is_empty() {
        return None;
    }

    let local_center = (bmin + bmax) * 0.5;
    let local_radius = (bmax - bmin).length() * 0.5;

    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_vbuf"),
        contents: bytemuck::cast_slice(&verts),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh_ibuf"),
        contents: bytemuck::cast_slice(&indices),
        usage: wgpu::BufferUsages::INDEX,
    });

    Some(GpuMesh {
        generation,
        vbuf,
        ibuf,
        index_count: indices.len() as u32,
        topology: mesh.primitive_topology(),
        local_center,
        local_radius: local_radius.max(0.05),
    })
}

fn sync_gpu_textures(eng: &mut WgpuEngine, assets: &Assets<Image>) {
    for (id, _) in assets.iter() {
        let Some((img, ver)) = assets.get_with_generation(id) else {
            continue;
        };
        if img.is_render_target {
            continue;
        }
        if eng.textures.get(&id).is_some_and(|t| t.generation == ver) {
            continue;
        }
        if let Some(gpu_tex) = upload_image(&eng.device, &eng.queue, img, ver) {
            eng.textures.insert(id, gpu_tex);
        }
    }
}

fn upload_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    img: &Image,
    generation: u64,
) -> Option<GpuTex> {
    let raw = img.data.as_ref()?;
    let w = img.width().max(1);
    let h = img.height().max(1);
    let layers = img.texture_descriptor.size.depth_or_array_layers.max(1);
    let fmt = img.texture_descriptor.format;

    // Se è una texture 2D standard RGBA8 (albedo/normal/ARM), genera piramide mipmap completa per filtro anisotropico 16x!
    let is_rgba8_2d = layers == 1
        && img.texture_descriptor.dimension == TextureDimension::D2
        && matches!(
            fmt,
            TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
        )
        && raw.len() == (w as usize * h as usize * 4);

    if is_rgba8_2d && w >= 4 && h >= 4 {
        let mip_count = (w.max(h) as f32).log2().floor() as u32 + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("mipmapped_2d_tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let mut cur_w = w;
        let mut cur_h = h;
        let mut cur_data: Vec<u8> = raw.clone();

        for mip in 0..mip_count {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &cur_data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * cur_w),
                    rows_per_image: Some(cur_h),
                },
                wgpu::Extent3d {
                    width: cur_w,
                    height: cur_h,
                    depth_or_array_layers: 1,
                },
            );
            if mip + 1 < mip_count {
                let next_w = (cur_w / 2).max(1);
                let next_h = (cur_h / 2).max(1);
                let mut next = vec![0u8; (next_w * next_h * 4) as usize];
                for ny in 0..next_h {
                    for nx in 0..next_w {
                        let sx0 = (nx * 2).min(cur_w - 1);
                        let sx1 = (nx * 2 + 1).min(cur_w - 1);
                        let sy0 = (ny * 2).min(cur_h - 1);
                        let sy1 = (ny * 2 + 1).min(cur_h - 1);
                        let p00 = ((sy0 * cur_w + sx0) * 4) as usize;
                        let p10 = ((sy0 * cur_w + sx1) * 4) as usize;
                        let p01 = ((sy1 * cur_w + sx0) * 4) as usize;
                        let p11 = ((sy1 * cur_w + sx1) * 4) as usize;
                        let dst = ((ny * next_w + nx) * 4) as usize;
                        for c in 0..4 {
                            let sum = cur_data[p00 + c] as u32
                                + cur_data[p10 + c] as u32
                                + cur_data[p01 + c] as u32
                                + cur_data[p11 + c] as u32;
                            next[dst + c] = ((sum + 2) / 4) as u8;
                        }
                    }
                }
                cur_w = next_w;
                cur_h = next_h;
                cur_data = next;
            }
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        return Some(GpuTex {
            generation,
            _texture: texture,
            view,
        });
    }

    // Fallback per R8Unorm, cubemap o R16Unorm (convertita a Rgba8 se non filtrabile su tutti gli hardware).
    if fmt == TextureFormat::R16Unorm {
        return None;
    }
    let bpp = match fmt {
        TextureFormat::R8Unorm => 1u32,
        TextureFormat::Rgba8Unorm
        | TextureFormat::Rgba8UnormSrgb
        | TextureFormat::Bgra8UnormSrgb => 4u32,
        _ => return None,
    };
    if raw.len() < (w * h * layers * bpp) as usize {
        return None;
    }
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("asset_tex"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: img.texture_descriptor.dimension,
            format: fmt,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        raw,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(if layers == 1 {
            wgpu::TextureViewDimension::D2
        } else {
            wgpu::TextureViewDimension::D2Array
        }),
        ..Default::default()
    });
    Some(GpuTex {
        generation,
        _texture: texture,
        view,
    })
}

// --- Calcolo Frustum Culling e Matrici CSM Stabilizzate a Texel ---

fn extract_frustum_planes(vp: Mat4) -> [Vec4; 6] {
    let r0 = vp.row(0);
    let r1 = vp.row(1);
    let r2 = vp.row(2);
    let r3 = vp.row(3);
    let norm = |p: Vec4| {
        let len = p.truncate().length().max(1e-6);
        p / len
    };
    [
        norm(r3 + r0),
        norm(r3 - r0),
        norm(r3 + r1),
        norm(r3 - r1),
        norm(r2),
        norm(r3 - r2),
    ]
}

#[inline]
fn sphere_in_frustum(planes: &[Vec4; 6], center: Vec3, radius: f32) -> bool {
    for p in planes {
        if p.truncate().dot(center) + p.w < -radius {
            return false;
        }
    }
    true
}

/// Costruisce le 4 matrici ortografiche CSM del sole allineate ai texel di `2048x2048` per
/// eliminare completamente il tremolio dei bordi d'ombra quando la camera si muove o ruota!
fn compute_stabilized_csm(
    cam_transform: &GlobalTransform,
    fov: f32,
    aspect: f32,
    sun_dir_to_light: Vec3,
    bounds: &[f32],
    min_near: f32,
) -> ([Mat4; 4], [f32; 4], u32) {
    let count = bounds.len().min(4);
    if count == 0 {
        return ([Mat4::IDENTITY; 4], [0.0; 4], 0);
    }

    let light_forward = (-sun_dir_to_light).normalize_or(Vec3::NEG_Y);
    let up_ref = if light_forward.y.abs() > 0.98 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let light_view_origin = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, light_forward, up_ref);

    let cam_mat = cam_transform.to_matrix();
    let tan_half_fov = (fov * 0.5).tan();

    let mut mats = [Mat4::IDENTITY; 4];
    let mut splits = [bounds[count - 1]; 4];
    let mut prev_far = min_near.max(0.1);

    for i in 0..count {
        let far = bounds[i].max(prev_far + 1.0);
        let near = if i == 0 {
            min_near.max(0.1)
        } else {
            prev_far * 0.85
        };
        splits[i] = far;
        prev_far = far;

        let hn = tan_half_fov * near;
        let wn = hn * aspect;
        let hf = tan_half_fov * far;
        let wf = hf * aspect;

        let corners_view = [
            Vec3::new(-wn, -hn, -near),
            Vec3::new(wn, -hn, -near),
            Vec3::new(wn, hn, -near),
            Vec3::new(-wn, hn, -near),
            Vec3::new(-wf, -hf, -far),
            Vec3::new(wf, -hf, -far),
            Vec3::new(wf, hf, -far),
            Vec3::new(-wf, hf, -far),
        ];

        let mut center_ws = Vec3::ZERO;
        let mut corners_ws = [Vec3::ZERO; 8];
        for (k, &cv) in corners_view.iter().enumerate() {
            let ws = cam_mat.transform_point3(cv);
            corners_ws[k] = ws;
            center_ws += ws;
        }
        center_ws /= 8.0;

        let mut radius = 0.0f32;
        for &ws in &corners_ws {
            radius = radius.max(ws.distance(center_ws));
        }
        // Arrotonda il raggio a 1/16 di metro così la scala ortografica non oscilla mai!
        radius = (radius * 16.0).ceil() / 16.0;

        let texels_per_unit = (CSM_TILE_SIZE as f32) / (2.0 * radius);
        let mut center_ls = light_view_origin.transform_point3(center_ws);
        center_ls.x = (center_ls.x * texels_per_unit).floor() / texels_per_unit;
        center_ls.y = (center_ls.y * texels_per_unit).floor() / texels_per_unit;
        let snapped_center_ws = light_view_origin.inverse().transform_point3(center_ls);

        let depth_margin = 220.0;
        let eye = snapped_center_ws + sun_dir_to_light * depth_margin;
        let view = glam::camera::rh::view::look_at_mat4(eye, snapped_center_ws, up_ref);
        let proj = glam::camera::rh::proj::directx::orthographic(
            -radius,
            radius,
            -radius,
            radius,
            1.0,
            depth_margin * 2.0 + radius * 2.0,
        );
        mats[i] = proj * view;
    }

    (mats, splits, count as u32)
}

// --- Costruzione BindGroup Materiali Cachati ---

fn prepare_material_bg(
    eng: &mut WgpuEngine,
    key: u64,
    mat_gen: u64,
    std_mat: &StandardMaterial,
    custom_kind: CustomShaderKind,
) {
    let resolve = |opt: &Option<Handle<Image>>,
                   textures: &HashMap<AssetId<Image>, GpuTex>,
                   fallback: &GpuTex|
     -> (u64, *const wgpu::TextureView) {
        if let Some(h) = opt
            && let Some(t) = textures.get(&h.id())
        {
            (
                h.id().raw().wrapping_mul(31) ^ t.generation,
                &t.view as *const _,
            )
        } else {
            (0, &fallback.view as *const _)
        }
    };

    let (s0, v_base) = resolve(&std_mat.base_color_texture, &eng.textures, &eng.white_tex);
    let (s1, v_norm) = resolve(
        &std_mat.normal_map_texture,
        &eng.textures,
        &eng.flat_normal_tex,
    );
    let (s2, v_mr) = resolve(
        &std_mat.metallic_roughness_texture,
        &eng.textures,
        &eng.white_tex,
    );
    let (s3, v_occ) = resolve(&std_mat.occlusion_texture, &eng.textures, &eng.white_tex);
    let (s4, v_emi) = resolve(&std_mat.emissive_texture, &eng.textures, &eng.white_tex);
    let tex_sig = s0
        .wrapping_mul(131)
        .wrapping_add(s1.wrapping_mul(137))
        .wrapping_add(s2.wrapping_mul(139))
        .wrapping_add(s3.wrapping_mul(149))
        .wrapping_add(s4.wrapping_mul(151));

    let custom_wgsl = std_mat.custom_shader.as_ref().map(Handle::id);
    if let Some(existing) = eng.mat_bgs.get(&key)
        && existing.mat_gen == mat_gen
        && existing.tex_sig == tex_sig
        && existing.custom_wgsl == custom_wgsl
    {
        return;
    }

    let base_lin = std_mat.base_color.to_linear().to_f32_array();
    let emi_lin = [
        std_mat.emissive.red,
        std_mat.emissive.green,
        std_mat.emissive.blue,
        if std_mat.unlit { 1.0 } else { 0.0 },
    ];
    let alpha_cutoff = match std_mat.alpha_mode {
        AlphaMode::Mask(c) => c,
        AlphaMode::AlphaToCoverage => 0.45,
        _ => -1.0,
    };
    let Affine2 {
        matrix2,
        translation,
    } = std_mat.uv_transform;
    let domain_code = match std_mat.shading_domain {
        ShadingDomain::Standard => 0.0,
        ShadingDomain::Skin => 1.0,
        ShadingDomain::Cloth => 2.0,
        ShadingDomain::Hair => 3.0,
        ShadingDomain::Eye => 4.0,
        ShadingDomain::Foliage => 5.0,
    };
    let (custom_code, custom_a, custom_b) = match custom_kind {
        CustomShaderKind::None => (0.0, std_mat.custom_params_a, std_mat.custom_params_b),
        CustomShaderKind::OceanOrFade { params } => (1.0, params, [0.0; 4]),
        CustomShaderKind::Stream { params } => (2.0, params, [0.0; 4]),
        CustomShaderKind::FoliageWind { params } => (3.0, params, [0.0; 4]),
        CustomShaderKind::VolumetricSmoke { color, params } => (4.0, color, params),
        CustomShaderKind::SkyDome { .. } => (5.0, [0.0; 4], [0.0; 4]),
        CustomShaderKind::TerrainSplat => (6.0, [0.0; 4], [0.0; 4]),
    };

    let pod = MaterialUniformsPod {
        base_color: base_lin,
        emissive: emi_lin,
        pbr_params: [
            std_mat.perceptual_roughness,
            std_mat.metallic,
            std_mat.reflectance,
            alpha_cutoff,
        ],
        uv_mat: [
            matrix2.x_axis.x,
            matrix2.x_axis.y,
            matrix2.y_axis.x,
            matrix2.y_axis.y,
        ],
        uv_off_domain: [translation.x, translation.y, domain_code, custom_code],
        fx_params: [
            std_mat.subsurface_strength,
            std_mat.sheen_strength,
            std_mat.clearcoat,
            std_mat.anisotropy_strength,
        ],
        custom_a,
        custom_b,
    };

    let ubuf = eng
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("mat_ubuf"),
            contents: bytemuck::bytes_of(&pod),
            usage: wgpu::BufferUsages::UNIFORM,
        });

    // Sicuro: nessun inserimento/rimozione su `eng.textures` avviene prima della fine dei `create_bind_group`.
    let (vb, vn, vmr, vocc, vemi) = unsafe { (&*v_base, &*v_norm, &*v_mr, &*v_occ, &*v_emi) };

    let pbr_bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mat_pbr_bg"),
        layout: &eng.mat_pbr_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(vb),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(vn),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(vmr),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(vocc),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(vemi),
            },
        ],
    });

    let shadow_bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mat_shadow_bg"),
        layout: &eng.shadow_mat_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(vb),
            },
        ],
    });

    let water_bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("mat_water_bg"),
        layout: &eng.water_mat_bgl,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(vb),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(vn),
            },
        ],
    });

    eng.mat_bgs.insert(
        key,
        CachedMatBindGroup {
            mat_gen,
            tex_sig,
            custom_wgsl,
            _ubuf: ubuf,
            pbr_bg,
            shadow_bg,
            water_bg,
        },
    );
}

// --- Esecuzione completa di un fotogramma 3D HDR + Post-FX + UI + Screenshot ---

#[derive(Clone, Copy)]
struct BatchRange {
    mesh_id: AssetId<Mesh>,
    mat_key: u64,
    first_instance: u32,
    instance_count: u32,
    double_sided: bool,
    additive: bool,
}

#[allow(clippy::too_many_lines)]
pub(crate) fn render_frame(app: &mut App) {
    let Some(r_handle) = app.world().get_resource::<RendererHandle>().cloned() else {
        return;
    };
    let mut eng = r_handle.0.lock().unwrap();

    // 1. Dimensioni finestra/superficie e PresentMode live.
    let (out_w, out_h, logical_size, want_present_mode) = {
        let q = app
            .world_mut()
            .query_filtered::<&Window, With<PrimaryWindow>>();
        if let Ok(w) = q.single(app.world()) {
            (
                w.physical_width().max(1),
                w.physical_height().max(1),
                w.size(),
                w.present_mode,
            )
        } else {
            let (hw, hh) = match &eng.output {
                OutputSurface::Window { config, .. } => (config.width, config.height),
                OutputSurface::Headless { width, height, .. } => (*width, *height),
            };
            (
                hw,
                hh,
                Vec2::new(hw as f32, hh as f32),
                PresentMode::AutoVsync,
            )
        }
    };

    {
        let WgpuEngine {
            ref device,
            ref mut output,
            ..
        } = *eng;
        if let OutputSurface::Window {
            ref surface,
            ref mut config,
            ref supported_present_modes,
            ..
        } = *output
        {
            let pm = want_present_mode.to_wgpu(supported_present_modes);
            if pm != config.present_mode || config.width != out_w || config.height != out_h {
                config.present_mode = pm;
                config.width = out_w;
                config.height = out_h;
                surface.configure(device, config);
            }
        }
    }

    // 2. Aggiorna Camera.proj_matrix e dimensioni logiche su tutte le camere attive.
    {
        let mut cam_q = app.world_mut().query::<(&mut Camera, &Projection)>();
        for (mut cam, proj) in cam_q.iter_mut(app.world_mut()) {
            cam.logical_size = logical_size;
            cam.physical_size = UVec2::new(out_w, out_h);
            cam.proj_matrix = proj.compute_matrix(logical_size.x, logical_size.y);
        }
    }

    // 3. Sincronizza Mesh, Texture e Shader WGSL custom su GPU con change-generation.
    {
        let world = app.world();
        if let Some(meshes) = world.get_resource::<Assets<Mesh>>() {
            sync_gpu_meshes(&mut eng, meshes);
        }
        if let Some(images) = world.get_resource::<Assets<Image>>() {
            sync_gpu_textures(&mut eng, images);
        }
        if let Some(shaders) = world.get_resource::<Assets<WgslShader>>() {
            sync_gpu_custom_shaders(&mut eng, shaders);
        }
    }

    // 4. Seleziona la Camera 3D attiva principale (ordine minore o unica Camera3d attiva).
    let active_cam = {
        let q = app.world_mut().query_filtered::<(
            Entity,
            &Camera,
            &Projection,
            &GlobalTransform,
            Option<&RenderLayers>,
            Option<&DistanceFog>,
            Option<&Tonemapping>,
            Option<&Bloom>,
            Option<&ScreenSpaceAmbientOcclusion>,
            Option<&Smaa>,
            Option<&ContrastAdaptiveSharpening>,
            Option<&DebandDither>,
        ), With<Camera3d>>();
        let mut list: Vec<_> = q
            .iter(app.world())
            .filter(|(_, c, ..)| c.is_active)
            .map(|(e, c, p, gt, rl, fog, tm, bl, ssao, smaa, cas, dither)| {
                (
                    e,
                    c.order,
                    c.clear_color,
                    *p,
                    *gt,
                    rl.copied().unwrap_or_default(),
                    fog.copied(),
                    tm.copied().unwrap_or(Tonemapping::AgX),
                    bl.copied(),
                    ssao.copied(),
                    smaa.is_some(),
                    cas.copied(),
                    dither.copied().unwrap_or(DebandDither::Enabled),
                )
            })
            .collect();
        list.sort_by_key(|x| x.1);
        list.pop()
    };

    // Scala di rendering 3D interna (`100% / 75% / 50%`).
    let atmo = app
        .world()
        .get_resource::<AtmosphereRenderSettings>()
        .cloned()
        .unwrap_or_default();
    let rscale = atmo.render_scale.clamp(0.5, 1.0);
    let scene_w = ((out_w as f32 * rscale).round() as u32).max(2);
    let scene_h = ((out_h as f32 * rscale).round() as u32).max(2);
    if eng.hdr.width != scene_w || eng.hdr.height != scene_h {
        eng.hdr = create_hdr_targets(&eng.device, &eng.water_scene_bgl, scene_w, scene_h);
    }

    // Controlla se ci sono richieste Screenshot in questo fotogramma.
    let screenshot_reqs: Vec<Entity> = {
        let q = app.world_mut().query_filtered::<Entity, With<Screenshot>>();
        q.iter(app.world()).collect()
    };
    let need_screenshot = !screenshot_reqs.is_empty();

    // Acquisisce il frame di destinazione (finestra o texture headless).
    let mut surface_frame: Option<wgpu::SurfaceTexture> = None;
    if let OutputSurface::Window {
        ref surface,
        ref config,
        ..
    } = eng.output
    {
        match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(st)
            | wgpu::CurrentSurfaceTexture::Suboptimal(st) => {
                surface_frame = Some(st);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&eng.device, config);
                match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(st)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(st) => {
                        surface_frame = Some(st);
                    }
                    _ => return,
                }
            }
            _ => return,
        }
    }

    let final_view = if let Some(ref st) = surface_frame {
        st.texture
            .create_view(&wgpu::TextureViewDescriptor::default())
    } else if let OutputSurface::Headless { ref view, .. } = eng.output {
        view.clone()
    } else {
        return;
    };

    let mut stats = RenderFrameStats::default();
    let mut encoder = eng
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("one_engine_frame_encoder"),
        });

    if let Some((
        _cam_e,
        _order,
        cam_clear,
        cam_proj,
        cam_gt,
        cam_layers,
        cam_fog,
        cam_tonemap,
        cam_bloom,
        cam_ssao,
        cam_smaa,
        cam_cas,
        cam_dither,
    )) = active_cam
    {
        stats.active_views += 1;
        let world = app.world();
        let elapsed = world.get_resource::<Time>().map_or(0.0, Time::elapsed_secs);
        let dt = world
            .get_resource::<Time>()
            .map_or(1.0 / 60.0, Time::delta_secs)
            .clamp(1.0 / 240.0, 0.1);

        let aspect = scene_w as f32 / scene_h as f32;
        let proj_mat = cam_proj.compute_matrix(scene_w as f32, scene_h as f32);
        let view_mat = cam_gt.to_matrix().inverse();
        let view_proj = proj_mat * view_mat;
        let inv_view_proj = view_proj.inverse();
        let inv_proj = proj_mat.inverse();
        let cam_pos = cam_gt.translation();
        let frustum = extract_frustum_planes(view_proj);

        let iv_col = world.column::<InheritedVisibility>();
        let gt_col = world.column::<GlobalTransform>();
        let m3d_col = world.column::<Mesh3d>();
        let vr_col = world.column::<VisibilityRange>();
        let rl_col = world.column::<RenderLayers>();
        let nsc_col = world.column::<NotShadowCaster>();
        let nsr_col = world.column::<NotShadowReceiver>();
        let nfc_col = world.column::<NoFrustumCulling>();

        // 5. Costruisce il buffer delle matrici di skinning per tutti i personaggi/animali visibili.
        let mut skin_offsets: HashMap<Entity, u32> = HashMap::new();
        let mut skin_mats: Vec<[[f32; 4]; 4]> = Vec::with_capacity(1024);
        if let Some(ibp_assets) = world.get_resource::<Assets<InverseBindposes>>()
            && let Some(sk_col) = world.column::<SkinnedMesh>()
        {
            for &entity in sk_col.entities() {
                if iv_col
                    .and_then(|c| c.get(entity))
                    .is_some_and(|(v, _, _)| !v.get())
                {
                    continue;
                }
                let Some((sk, _, _)) = sk_col.get(entity) else {
                    continue;
                };
                let Some(ibps) = ibp_assets.get(&sk.inverse_bindposes) else {
                    continue;
                };
                if sk.joints.is_empty() {
                    continue;
                }
                let base_offset = skin_mats.len() as u32;
                for (ji, &joint_e) in sk.joints.iter().enumerate() {
                    let j_world = gt_col
                        .and_then(|c| c.get(joint_e))
                        .map_or(Mat4::IDENTITY, |(g, _, _)| g.to_matrix());
                    let ibp = ibps.0.get(ji).copied().unwrap_or(Mat4::IDENTITY);
                    skin_mats.push((j_world * ibp).to_cols_array_2d());
                }
                skin_offsets.insert(entity, base_offset);
            }
        }
        if skin_mats.is_empty() {
            skin_mats.push(Mat4::IDENTITY.to_cols_array_2d());
        }
        if skin_mats.len() > eng.skins_capacity {
            eng.skins_capacity = skin_mats.len().next_power_of_two();
            eng.skins_sbuf = eng.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("skins_sbuf_grown"),
                size: (eng.skins_capacity * 64) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        eng.queue
            .write_buffer(&eng.skins_sbuf, 0, bytemuck::cast_slice(&skin_mats));

        // 6. Raccoglie tutte le mesh disegnabili (StandardMaterial + CustomMaterialRegistry).
        let mut draws: Vec<ExtractedDraw> = Vec::with_capacity(4096);
        let mut sky_override: Option<([f32; 4], [f32; 4], [f32; 4])> = None;

        let sh_col = world.column::<Sheltered>();
        let parent_col = world.column::<crate::transform::ChildOf>();

        if let Some(std_mats) = world.get_resource::<Assets<StandardMaterial>>() {
            // Aggiorna i BindGroup GPU una sola volta per materiale unico (~180 materiali invece di ~3500 entità!).
            for (mat_id, _) in std_mats.iter() {
                if let Some((std_mat, mat_gen)) = std_mats.get_with_generation(mat_id) {
                    prepare_material_bg(
                        &mut eng,
                        mat_id.raw(),
                        mat_gen,
                        std_mat,
                        std_mat.custom_shader_kind,
                    );
                }
            }

            if let (Some(mat_col), Some(m3d_c)) =
                (world.column::<MeshMaterial3d<StandardMaterial>>(), m3d_col)
            {
                for &entity in mat_col.entities() {
                    if iv_col
                        .and_then(|c| c.get(entity))
                        .is_some_and(|(v, _, _)| !v.get())
                    {
                        continue;
                    }
                    let Some((m3d, _, _)) = m3d_c.get(entity) else {
                        continue;
                    };
                    let Some((mh, _, _)) = mat_col.get(entity) else {
                        continue;
                    };
                    let Some(std_mat) = std_mats.get(&mh.0) else {
                        continue;
                    };
                    let gt = gt_col
                        .and_then(|c| c.get(entity))
                        .map_or(GlobalTransform::IDENTITY, |(g, _, _)| *g);
                    let (scale, _, trans) = gt.to_scale_rotation_translation();
                    let max_scale = scale.x.abs().max(scale.y.abs()).max(scale.z.abs());
                    let vis_range = vr_col
                        .and_then(|c| c.get(entity))
                        .map(|(vr, _, _)| (vr.start_margin.start, vr.end_margin.end));
                    let layers = rl_col
                        .and_then(|c| c.get(entity))
                        .map(|(l, _, _)| *l)
                        .unwrap_or_default();

                    draws.push(ExtractedDraw {
                        entity,
                        mesh_id: m3d.0.id(),
                        mat_cache_key: mh.0.id().raw(),
                        alpha_mode: std_mat.alpha_mode,
                        double_sided: std_mat.double_sided || std_mat.cull_mode.is_none(),
                        depth_bias: std_mat.depth_bias,
                        custom_kind: std_mat.custom_shader_kind,
                        transform: gt.to_matrix(),
                        _world_pos: trans,
                        max_scale,
                        cast_shadows: !nsc_col.is_some_and(|c| c.contains(entity)),
                        receive_shadows: !nsr_col.is_some_and(|c| c.contains(entity)),
                        sheltered: !std_mat.weather_exposed
                            || is_entity_sheltered(entity, sh_col, parent_col),
                        no_frustum_cull: nfc_col.is_some_and(|c| c.contains(entity)),
                        vis_range,
                        layers,
                        skin_offset: skin_offsets.get(&entity).copied().unwrap_or(u32::MAX),
                    });
                }
            }
        }

        if let Some(reg) = world.get_resource::<CustomMaterialRegistry>() {
            for &(_, ext_fn) in &reg.extractors {
                ext_fn(
                    world,
                    &mut eng,
                    &mut draws,
                    &mut sky_override,
                    &skin_offsets,
                );
            }
        }

        // 7. Estrae Sole/Luna (`DirectionalLight`), Luci Puntiformi/Spot e Ambiente.
        let mut sun_dir = Vec3::new(0.35, 0.82, 0.45).normalize();
        let mut sun_color = Vec3::ONE;
        let mut sun_illum = 0.0f32;
        let mut sun_shadows = false;
        let mut sun_contact_shadows = false;
        let mut sun_csm_cfg = CascadeShadowConfig::default();

        if let Some(dl_col) = world.column::<DirectionalLight>() {
            let csm_col = world.column::<CascadeShadowConfig>();
            for &e in dl_col.entities() {
                if iv_col
                    .and_then(|c| c.get(e))
                    .is_some_and(|(v, _, _)| !v.get())
                {
                    continue;
                }
                let Some((dl, _, _)) = dl_col.get(e) else {
                    continue;
                };
                if dl.illuminance > sun_illum {
                    sun_illum = dl.illuminance;
                    sun_color = dl.color.to_linear().to_vec3();
                    if let Some((gt, _, _)) = gt_col.and_then(|c| c.get(e)) {
                        // DirectionalLight illumina lungo `forward` (`-Z`), quindi la direzione VERSO il sole è `-forward` (`back`).
                        sun_dir = (*gt.back()).normalize_or(Vec3::Y);
                    }
                    sun_shadows = dl.shadow_maps_enabled || dl.shadows_enabled;
                    sun_contact_shadows = dl.contact_shadows_enabled;
                    if let Some((cfg, _, _)) = csm_col.and_then(|c| c.get(e)) {
                        sun_csm_cfg = cfg.clone();
                    }
                }
            }
        }

        // Scala fisica: illuminance ~10_000..45_000 lux in Bevy -> esposizione HDR ~3.2..7.5.
        let scaled_sun_rad = (sun_illum / 3600.0).clamp(0.0, 14.0);
        let atmo_early = world
            .get_resource::<AtmosphereRenderSettings>()
            .cloned()
            .unwrap_or_default();
        // Direzione astronomica del sole (per cielo, stelle, luna opposta e god-rays).
        let astro_sun = atmo_early
            .astronomical_sun_dir
            .and_then(|d| d.try_normalize())
            .unwrap_or(sun_dir);
        let is_moon_dominant = astro_sun.dot(sun_dir) < -0.25 && scaled_sun_rad > 0.001;
        // Se la luce direzionale attiva è la luna (`-astro_sun`), codifica `sun_dir_illum.w` negativo
        // così `SKY_CLOUDS_WGSL` vede il sole sotto l'orizzonte mentre PBR/erba/acqua ricevono il chiarore lunare!
        let signed_dir_rad = if is_moon_dominant {
            -scaled_sun_rad
        } else {
            scaled_sun_rad
        };
        let csm_light_dir = sun_dir;
        sun_dir = astro_sun;

        let global_amb = world
            .get_resource::<GlobalAmbientLight>()
            .copied()
            .unwrap_or_default();
        // Di notte (`brightness ~ 9.5`) l'ambiente scende davvero (~0.14) così le ombre notturne
        // sono buie e realistiche e l'erba lontana dalle luci non brilla mai da sola!
        let amb_strength = ((global_amb.brightness / 148.0) + 0.075).clamp(0.085, 1.80);

        // Colori atmosferici Zenith / Horizon / Ground basati sull'elevazione astronomica reale del sole.
        let sun_h = astro_sun.y.clamp(-1.0, 1.0);
        let day_t = ((sun_h + 0.12) / 0.36).clamp(0.0, 1.0);
        let dusk_t = (((sun_h + 0.14) / 0.18).clamp(0.0, 1.0))
            * (1.0 - ((sun_h - 0.10) / 0.30).clamp(0.0, 1.0));
        let (zenith_rgb, horizon_rgb, ground_rgb) = if atmo_early.astronomical_sun_dir.is_none()
            && let Some((z, h, g)) = sky_override
        {
            ([z[0], z[1], z[2]], [h[0], h[1], h[2]], [g[0], g[1], g[2]])
        } else {
            let z = Vec3::new(0.006, 0.011, 0.032)
                .lerp(Vec3::new(0.095, 0.30, 0.84), day_t)
                .lerp(Vec3::new(0.14, 0.18, 0.44), dusk_t * 0.65);
            let h = Vec3::new(0.014, 0.022, 0.048)
                .lerp(Vec3::new(0.48, 0.69, 0.96), day_t)
                .lerp(Vec3::new(0.98, 0.47, 0.21), dusk_t * 0.85);
            let g = Vec3::new(0.008, 0.010, 0.016)
                .lerp(Vec3::new(0.22, 0.21, 0.17), day_t)
                .lerp(Vec3::new(0.26, 0.15, 0.09), dusk_t * 0.55);
            (z.to_array(), h.to_array(), g.to_array())
        };

        // Estrae e ordina per vicinanza alla camera fino a MAX_GPU_LIGHTS luci dinamiche.
        struct CandidateLight {
            dist_sq: f32,
            pod: GpuLightPod,
            wants_shadow: bool,
        }
        let mut light_cands: Vec<CandidateLight> = Vec::new();

        if let Some(pl_col) = world.column::<PointLight>() {
            for &e in pl_col.entities() {
                if iv_col
                    .and_then(|c| c.get(e))
                    .is_some_and(|(v, _, _)| !v.get())
                {
                    continue;
                }
                let Some((pl, _, _)) = pl_col.get(e) else {
                    continue;
                };
                if pl.intensity <= 1.0 || pl.range <= 0.05 {
                    continue;
                }
                let pos = gt_col
                    .and_then(|c| c.get(e))
                    .map_or(Vec3::ZERO, |(g, _, _)| g.translation());
                let dist_sq = pos.distance_squared(cam_pos);
                let max_vis = pl.range + 110.0;
                if dist_sq > max_vis * max_vis {
                    continue;
                }
                // Converte lumen Bevy (`~8_000..250_000` lm) in intensità lineare radiometrica: `lm / (4π * 900)`.
                let scale = pl.intensity / 11_309.7;
                let col = pl.color.to_linear().to_vec3() * scale;
                light_cands.push(CandidateLight {
                    dist_sq,
                    wants_shadow: pl.shadow_maps_enabled || pl.shadows_enabled,
                    pod: GpuLightPod {
                        pos_range: [pos.x, pos.y, pos.z, pl.range],
                        color_shadow: [col.x, col.y, col.z, -1.0],
                        dir_spot: [0.0, -1.0, 0.0, -2.0],
                        extra: [0.0, pl.shadow_depth_bias.max(0.03), pl.radius, 0.0],
                    },
                });
            }
        }

        if let Some(sl_col) = world.column::<SpotLight>() {
            for &e in sl_col.entities() {
                if iv_col
                    .and_then(|c| c.get(e))
                    .is_some_and(|(v, _, _)| !v.get())
                {
                    continue;
                }
                let Some((sl, _, _)) = sl_col.get(e) else {
                    continue;
                };
                if sl.intensity <= 1.0 || sl.range <= 0.05 {
                    continue;
                }
                let gt = gt_col
                    .and_then(|c| c.get(e))
                    .map_or(GlobalTransform::IDENTITY, |(g, _, _)| *g);
                let pos = gt.translation();
                let dir = *gt.forward();
                let scale = sl.intensity / 5_654.8;
                let col = sl.color.to_linear().to_vec3() * scale;
                let cos_outer = sl.outer_angle.cos();
                let cos_inner = sl.inner_angle.min(sl.outer_angle - 0.005).cos();
                let inv_diff = 1.0 / (cos_inner - cos_outer).max(1e-4);
                light_cands.push(CandidateLight {
                    dist_sq: pos.distance_squared(cam_pos),
                    wants_shadow: false,
                    pod: GpuLightPod {
                        pos_range: [pos.x, pos.y, pos.z, sl.range],
                        color_shadow: [col.x, col.y, col.z, -1.0],
                        dir_spot: [dir.x, dir.y, dir.z, cos_outer],
                        extra: [inv_diff, sl.shadow_depth_bias.max(0.03), sl.radius, 0.0],
                    },
                });
            }
        }

        light_cands.sort_by(|a, b| a.dist_sq.total_cmp(&b.dist_sq));
        light_cands.truncate(MAX_GPU_LIGHTS);

        let mut shadowed_point_lights: Vec<(usize, Vec3, f32)> = Vec::new();
        for cand in &mut light_cands {
            if cand.wants_shadow && shadowed_point_lights.len() < MAX_SHADOWED_POINT_LIGHTS {
                let light_idx = shadowed_point_lights.len();
                cand.pod.color_shadow[3] = light_idx as f32;
                shadowed_point_lights.push((
                    light_idx,
                    Vec3::new(
                        cand.pod.pos_range[0],
                        cand.pod.pos_range[1],
                        cand.pod.pos_range[2],
                    ),
                    cand.pod.pos_range[3],
                ));
            }
        }

        let mut gpu_lights = [GpuLightPod::default(); MAX_GPU_LIGHTS];
        for (i, c) in light_cands.iter().enumerate() {
            gpu_lights[i] = c.pod;
        }
        eng.queue
            .write_buffer(&eng.lights_sbuf, 0, bytemuck::cast_slice(&gpu_lights));

        // 8. Matrici CSM a 4 cascate stabilizzate (solo per camera prospettica e sole attivo).
        let is_ortho_map = matches!(cam_proj, Projection::Orthographic(_));
        let (csm_mats, csm_splits, num_csm) = match cam_proj {
            Projection::Perspective(p) if sun_shadows && scaled_sun_rad > 0.01 => {
                compute_stabilized_csm(
                    &cam_gt,
                    p.fov,
                    aspect,
                    csm_light_dir,
                    &sun_csm_cfg.bounds,
                    sun_csm_cfg.minimum_distance,
                )
            }
            _ => ([Mat4::IDENTITY; 4], [0.0; 4], 0),
        };

        // 9. Classificazione, Frustum + VisibilityRange Culling e Instance Batching!
        // Prepariamo un unico grande array `all_instances` che contiene sia le istanze della vista principale
        // sia quelle delle cascate d'ombra CSM e luci puntiformi.
        let mut all_instances: Vec<GpuInstance> = Vec::with_capacity(draws.len() * 2);
        let mut opaque_items: Vec<(AssetId<Mesh>, u64, bool, GpuInstance)> =
            Vec::with_capacity(draws.len());
        let mut water_items: Vec<(f32, AssetId<Mesh>, u64, GpuInstance)> = Vec::new();
        let mut alpha_items: Vec<(f32, AssetId<Mesh>, u64, bool, GpuInstance)> = Vec::new();

        for d in &draws {
            if !d.layers.intersects(&cam_layers) {
                continue;
            }
            let Some(gmesh) = eng.meshes.get(&d.mesh_id) else {
                continue;
            };
            if gmesh.topology != PrimitiveTopology::TriangleList {
                continue;
            }

            let world_center = d.transform.transform_point3(gmesh.local_center);
            let world_radius = gmesh.local_radius * d.max_scale.max(0.01);
            let dist_to_cam = world_center.distance(cam_pos);

            if let Some((min_d, max_d)) = d.vis_range
                && (dist_to_cam < min_d || dist_to_cam > max_d)
            {
                stats.culled_entities += 1;
                continue;
            }

            if !d.no_frustum_cull
                && d.skin_offset == u32::MAX
                && !sphere_in_frustum(&frustum, world_center, world_radius)
            {
                stats.culled_entities += 1;
                continue;
            }

            let mut flags = 0u32;
            if d.receive_shadows {
                flags |= 1u32;
            }
            if matches!(d.custom_kind, CustomShaderKind::FoliageWind { .. }) {
                flags |= 2u32;
            }
            if d.skin_offset == u32::MAX && matches!(d.custom_kind, CustomShaderKind::None) {
                flags |= 4u32;
            }
            if d.sheltered {
                flags |= 8u32;
            }
            let cols = d.transform.to_cols_array_2d();
            let inst = GpuInstance {
                m0: cols[0],
                m1: cols[1],
                m2: cols[2],
                m3: cols[3],
                meta: [d.skin_offset, flags, d.entity.index(), 0],
            };

            let is_water_3d = !is_ortho_map
                && (matches!(d.custom_kind, CustomShaderKind::Stream { .. })
                    || matches!(d.custom_kind, CustomShaderKind::OceanOrFade { params } if params[2] > 0.5));

            if is_water_3d {
                water_items.push((
                    dist_to_cam - d.depth_bias * 0.25,
                    d.mesh_id,
                    d.mat_cache_key,
                    inst,
                ));
            } else {
                match d.alpha_mode {
                    AlphaMode::Opaque | AlphaMode::Mask(_) | AlphaMode::AlphaToCoverage => {
                        opaque_items.push((d.mesh_id, d.mat_cache_key, d.double_sided, inst));
                    }
                    AlphaMode::Add => {
                        alpha_items.push((
                            dist_to_cam - d.depth_bias * 0.25,
                            d.mesh_id,
                            d.mat_cache_key,
                            true,
                            inst,
                        ));
                    }
                    AlphaMode::Blend | AlphaMode::Premultiplied | AlphaMode::Multiply => {
                        alpha_items.push((
                            dist_to_cam - d.depth_bias * 0.25,
                            d.mesh_id,
                            d.mat_cache_key,
                            false,
                            inst,
                        ));
                    }
                }
            }
        }

        // Ordina e raggruppa gli opachi per `(double_sided, mat_key, mesh_id)` -> Hardware Instancing automatico!
        opaque_items.sort_unstable_by_key(|x| (x.2, x.1, x.0.raw()));
        let mut opaque_batches: Vec<BatchRange> = Vec::with_capacity(opaque_items.len() / 4 + 16);
        for (mesh_id, mat_key, double_sided, inst) in opaque_items {
            let idx = all_instances.len() as u32;
            all_instances.push(inst);
            if let Some(last) = opaque_batches.last_mut()
                && last.mesh_id == mesh_id
                && last.mat_key == mat_key
                && last.double_sided == double_sided
                && last.first_instance + last.instance_count == idx
            {
                last.instance_count += 1;
            } else {
                opaque_batches.push(BatchRange {
                    mesh_id,
                    mat_key,
                    first_instance: idx,
                    instance_count: 1,
                    double_sided,
                    additive: false,
                });
            }
        }

        // Ordina acqua e trasparenti dal più lontano al più vicino (rispettando `depth_bias`).
        water_items.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut water_batches: Vec<BatchRange> = Vec::with_capacity(water_items.len());
        for (_, mesh_id, mat_key, inst) in water_items {
            let idx = all_instances.len() as u32;
            all_instances.push(inst);
            water_batches.push(BatchRange {
                mesh_id,
                mat_key,
                first_instance: idx,
                instance_count: 1,
                double_sided: true,
                additive: false,
            });
        }

        alpha_items.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut alpha_batches: Vec<BatchRange> = Vec::with_capacity(alpha_items.len());
        for (_, mesh_id, mat_key, additive, inst) in alpha_items {
            let idx = all_instances.len() as u32;
            all_instances.push(inst);
            if let Some(last) = alpha_batches.last_mut()
                && last.mesh_id == mesh_id
                && last.mat_key == mat_key
                && last.additive == additive
                && last.first_instance + last.instance_count == idx
            {
                last.instance_count += 1;
            } else {
                alpha_batches.push(BatchRange {
                    mesh_id,
                    mat_key,
                    first_instance: idx,
                    instance_count: 1,
                    double_sided: true,
                    additive,
                });
            }
        }

        // Batch per le 4 cascate CSM del Sole!
        let mut csm_batches: [Vec<BatchRange>; 4] = Default::default();
        if num_csm > 0 {
            for ci in 0..num_csm as usize {
                let csm_frustum = extract_frustum_planes(csm_mats[ci]);
                let mut cas_items: Vec<(AssetId<Mesh>, u64, bool, GpuInstance)> = Vec::new();
                for d in &draws {
                    if !d.cast_shadows || !d.layers.intersects(&cam_layers) {
                        continue;
                    }
                    if !matches!(
                        d.alpha_mode,
                        AlphaMode::Opaque | AlphaMode::Mask(_) | AlphaMode::AlphaToCoverage
                    ) {
                        continue;
                    }
                    let Some(gmesh) = eng.meshes.get(&d.mesh_id) else {
                        continue;
                    };
                    if gmesh.topology != PrimitiveTopology::TriangleList {
                        continue;
                    }
                    let world_center = d.transform.transform_point3(gmesh.local_center);
                    let world_radius = gmesh.local_radius * d.max_scale.max(0.01);
                    // Nelle cascate lontane salta i piccoli oggetti sotto 35 cm per massimizzare gli FPS!
                    if ci >= 2 && world_radius < 0.35 {
                        continue;
                    }
                    if d.skin_offset == u32::MAX
                        && !sphere_in_frustum(&csm_frustum, world_center, world_radius)
                    {
                        continue;
                    }
                    let flags = if matches!(d.custom_kind, CustomShaderKind::FoliageWind { .. }) {
                        2u32
                    } else {
                        0u32
                    };
                    let cols = d.transform.to_cols_array_2d();
                    let inst = GpuInstance {
                        m0: cols[0],
                        m1: cols[1],
                        m2: cols[2],
                        m3: cols[3],
                        meta: [d.skin_offset, flags, 0, 0],
                    };
                    let double_sided = d.double_sided || matches!(d.alpha_mode, AlphaMode::Mask(_));
                    cas_items.push((d.mesh_id, d.mat_cache_key, double_sided, inst));
                }
                cas_items.sort_unstable_by_key(|x| (x.2, x.1, x.0.raw()));
                for (mesh_id, mat_key, double_sided, inst) in cas_items {
                    let idx = all_instances.len() as u32;
                    all_instances.push(inst);
                    if let Some(last) = csm_batches[ci].last_mut()
                        && last.mesh_id == mesh_id
                        && last.mat_key == mat_key
                        && last.double_sided == double_sided
                        && last.first_instance + last.instance_count == idx
                    {
                        last.instance_count += 1;
                    } else {
                        csm_batches[ci].push(BatchRange {
                            mesh_id,
                            mat_key,
                            first_instance: idx,
                            instance_count: 1,
                            double_sided,
                            additive: false,
                        });
                    }
                }
            }
        }

        // Batch per le luci puntiformi con ombra (atlante cubemap prospettico 6-facce 2048x2048, tile 256x256).
        const CUBE_FACES: [(Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::Y),
            (Vec3::NEG_X, Vec3::Y),
            (Vec3::Y, Vec3::Z),
            (Vec3::NEG_Y, Vec3::NEG_Z),
            (Vec3::Z, Vec3::Y),
            (Vec3::NEG_Z, Vec3::Y),
        ];
        let mut point_shadow_batches: Vec<(usize, Mat4, Vec3, f32, Vec<BatchRange>)> = Vec::new();
        for &(light_idx, lpos, lrange) in &shadowed_point_lights {
            let proj = glam::camera::rh::proj::directx::perspective(
                std::f32::consts::FRAC_PI_2,
                1.0,
                0.08,
                lrange.max(0.5),
            );
            for (face_i, &(fdir, fup)) in CUBE_FACES.iter().enumerate() {
                let slot = light_idx * 6 + face_i;
                let view = glam::camera::rh::view::look_to_mat4(lpos, fdir, fup);
                let face_vp = proj * view;
                let face_frustum = extract_frustum_planes(face_vp);
                let mut p_items: Vec<(AssetId<Mesh>, u64, bool, GpuInstance)> = Vec::new();
                for d in &draws {
                    if !d.cast_shadows || !d.layers.intersects(&cam_layers) {
                        continue;
                    }
                    if !matches!(d.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_)) {
                        continue;
                    }
                    let Some(gmesh) = eng.meshes.get(&d.mesh_id) else {
                        continue;
                    };
                    if gmesh.topology != PrimitiveTopology::TriangleList {
                        continue;
                    }
                    let wc = d.transform.transform_point3(gmesh.local_center);
                    let wr = gmesh.local_radius * d.max_scale.max(0.01);
                    if wc.distance(lpos) > lrange + wr {
                        continue;
                    }
                    if d.skin_offset == u32::MAX && !sphere_in_frustum(&face_frustum, wc, wr) {
                        continue;
                    }
                    let cols = d.transform.to_cols_array_2d();
                    let inst = GpuInstance {
                        m0: cols[0],
                        m1: cols[1],
                        m2: cols[2],
                        m3: cols[3],
                        meta: [d.skin_offset, 0, 0, 0],
                    };
                    p_items.push((d.mesh_id, d.mat_cache_key, true, inst));
                }
                p_items.sort_unstable_by_key(|x| (x.1, x.0.raw()));
                let mut batches: Vec<BatchRange> = Vec::new();
                for (mesh_id, mat_key, double_sided, inst) in p_items {
                    let idx = all_instances.len() as u32;
                    all_instances.push(inst);
                    if let Some(last) = batches.last_mut()
                        && last.mesh_id == mesh_id
                        && last.mat_key == mat_key
                        && last.first_instance + last.instance_count == idx
                    {
                        last.instance_count += 1;
                    } else {
                        batches.push(BatchRange {
                            mesh_id,
                            mat_key,
                            first_instance: idx,
                            instance_count: 1,
                            double_sided,
                            additive: false,
                        });
                    }
                }
                point_shadow_batches.push((slot, face_vp, lpos, lrange, batches));
            }
        }

        // Carica tutte le istanze del fotogramma in un unico `write_buffer`!
        if !all_instances.is_empty() {
            if all_instances.len() > eng.instances_capacity {
                eng.instances_capacity = all_instances.len().next_power_of_two();
                eng.instances_vbuf = eng.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("instances_vbuf_grown"),
                    size: (eng.instances_capacity * std::mem::size_of::<GpuInstance>()) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            eng.queue
                .write_buffer(&eng.instances_vbuf, 0, bytemuck::cast_slice(&all_instances));
        }

        // 10. Passaggio GPU: Atlante Ombre CSM (4096x4096) e Luci Puntiformi (2048x2048).
        let wind_vec = atmo.wind_dir * atmo.wind_strength;
        ensure_shadow_pass_slots(&mut eng, num_csm as usize, point_shadow_batches.len());
        if num_csm > 0 {
            stats.shadow_cascades_drawn = num_csm;
            stats.active_views += num_csm;
            for ci in 0..num_csm as usize {
                let pod = ShadowPassUniformsPod {
                    light_view_proj: csm_mats[ci].to_cols_array_2d(),
                    light_pos_mode: [0.0, 0.0, 0.0, 0.0],
                    wind_time: [wind_vec.x, wind_vec.y, elapsed, 0.0],
                };
                eng.queue
                    .write_buffer(&eng.csm_pass_slots[ci].0, 0, bytemuck::bytes_of(&pod));
            }

            let mut spass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("csm_shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &eng.csm_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if !all_instances.is_empty() {
                spass.set_vertex_buffer(1, eng.instances_vbuf.slice(..));
            }
            for ci in 0..num_csm as usize {
                let vx = ((ci & 1) as u32 * CSM_TILE_SIZE) as f32;
                let vy = ((ci >> 1) as u32 * CSM_TILE_SIZE) as f32;
                spass.set_viewport(vx, vy, CSM_TILE_SIZE as f32, CSM_TILE_SIZE as f32, 0.0, 1.0);
                spass.set_scissor_rect(vx as u32, vy as u32, CSM_TILE_SIZE, CSM_TILE_SIZE);
                spass.set_bind_group(0, &eng.csm_pass_slots[ci].1, &[]);
                let mut cur_double: Option<bool> = None;
                for b in &csm_batches[ci] {
                    let Some(gm) = eng.meshes.get(&b.mesh_id) else {
                        continue;
                    };
                    let Some(mb) = eng.mat_bgs.get(&b.mat_key) else {
                        continue;
                    };
                    if cur_double != Some(b.double_sided) {
                        cur_double = Some(b.double_sided);
                        spass.set_pipeline(if b.double_sided {
                            &eng.shadow_cull_none_pipe
                        } else {
                            &eng.shadow_cull_back_pipe
                        });
                    }
                    spass.set_bind_group(1, &mb.shadow_bg, &[]);
                    spass.set_vertex_buffer(0, gm.vbuf.slice(..));
                    spass.set_index_buffer(gm.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    spass.draw_indexed(
                        0..gm.index_count,
                        0,
                        b.first_instance..(b.first_instance + b.instance_count),
                    );
                    stats.draw_calls += 1;
                }
            }
        }

        if !point_shadow_batches.is_empty() {
            stats.point_shadow_views = point_shadow_batches.len() as u32;
            stats.active_views += stats.point_shadow_views;
            for (pi, &(_, face_vp, lpos, lrange, _)) in point_shadow_batches.iter().enumerate() {
                let pod = ShadowPassUniformsPod {
                    light_view_proj: face_vp.to_cols_array_2d(),
                    light_pos_mode: [lpos.x, lpos.y, lpos.z, 0.0],
                    wind_time: [wind_vec.x, wind_vec.y, elapsed, lrange],
                };
                eng.queue
                    .write_buffer(&eng.pt_pass_slots[pi].0, 0, bytemuck::bytes_of(&pod));
            }

            let mut ppass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("point_shadow_pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &eng.point_shadow_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            ppass.set_pipeline(&eng.shadow_cull_none_pipe);
            if !all_instances.is_empty() {
                ppass.set_vertex_buffer(1, eng.instances_vbuf.slice(..));
            }
            for (pi, (slot, _, _, _, batches)) in point_shadow_batches.iter().enumerate() {
                let tx = ((*slot as u32) & 7) * POINT_TILE_SIZE;
                let ty = ((*slot as u32) >> 3) * POINT_TILE_SIZE;
                ppass.set_viewport(
                    tx as f32,
                    ty as f32,
                    POINT_TILE_SIZE as f32,
                    POINT_TILE_SIZE as f32,
                    0.0,
                    1.0,
                );
                ppass.set_scissor_rect(tx, ty, POINT_TILE_SIZE, POINT_TILE_SIZE);
                ppass.set_bind_group(0, &eng.pt_pass_slots[pi].1, &[]);
                for b in batches {
                    let Some(gm) = eng.meshes.get(&b.mesh_id) else {
                        continue;
                    };
                    let Some(mb) = eng.mat_bgs.get(&b.mat_key) else {
                        continue;
                    };
                    ppass.set_bind_group(1, &mb.shadow_bg, &[]);
                    ppass.set_vertex_buffer(0, gm.vbuf.slice(..));
                    ppass.set_index_buffer(gm.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    ppass.draw_indexed(
                        0..gm.index_count,
                        0,
                        b.first_instance..(b.first_instance + b.instance_count),
                    );
                    stats.draw_calls += 1;
                }
            }
        }

        // 11. Costruisce `FrameUniformsPod` e il `frame_bg` globale (incluso lo Splatting del terreno).
        let (fog_col, fog_density, fog_inscatter_col, fog_exp) = if let Some(df) = cam_fog {
            let fc = df.color.to_linear().to_f32_array();
            let ic = df.directional_light_color.to_linear().to_f32_array();
            let dens = match df.falloff {
                FogFalloff::Exponential { density } => density,
                FogFalloff::ExponentialSquared { density } => density * 1.15,
                FogFalloff::Linear { start, end } => -1.0 / (end - start).max(10.0),
            };
            (
                [fc[0], fc[1], fc[2]],
                dens,
                [ic[0] * ic[3], ic[1] * ic[3], ic[2] * ic[3]],
                df.directional_light_exponent.max(2.0),
            )
        } else {
            ([0.0; 3], 0.0, [0.0; 3], 8.0)
        };

        let splat_res = world
            .get_resource::<TerrainSplatResources>()
            .cloned()
            .unwrap_or_default();
        let splat_on = splat_res.enabled
            && splat_res
                .splat_control_map
                .as_ref()
                .is_some_and(|h| eng.textures.contains_key(&h.id()));

        let frame_pod = FrameUniformsPod {
            view_proj: view_proj.to_cols_array_2d(),
            view: view_mat.to_cols_array_2d(),
            inv_view_proj: inv_view_proj.to_cols_array_2d(),
            proj: proj_mat.to_cols_array_2d(),
            inv_proj: inv_proj.to_cols_array_2d(),
            cam_pos_time: [cam_pos.x, cam_pos.y, cam_pos.z, elapsed],
            sun_dir_illum: [sun_dir.x, sun_dir.y, sun_dir.z, signed_dir_rad],
            sun_color_ambient: [sun_color.x, sun_color.y, sun_color.z, amb_strength],
            sky_zenith: [
                zenith_rgb[0],
                zenith_rgb[1],
                zenith_rgb[2],
                atmo.cloud_coverage,
            ],
            sky_horizon: [
                horizon_rgb[0],
                horizon_rgb[1],
                horizon_rgb[2],
                atmo.cloud_density,
            ],
            ground_bounce: [
                ground_rgb[0],
                ground_rgb[1],
                ground_rgb[2],
                atmo.cloud_shadow_strength,
            ],
            fog_color_density: [fog_col[0], fog_col[1], fog_col[2], fog_density],
            fog_inscatter: [
                fog_inscatter_col[0],
                fog_inscatter_col[1],
                fog_inscatter_col[2],
                fog_exp,
            ],
            wind_and_wet: [wind_vec.x, wind_vec.y, atmo.wetness, atmo.rain_intensity],
            player_and_snow: [
                atmo.player_world_pos.x,
                atmo.player_world_pos.y,
                atmo.player_world_pos.z,
                atmo.snow_cover,
            ],
            csm_proj0: csm_mats[0].to_cols_array_2d(),
            csm_proj1: csm_mats[1].to_cols_array_2d(),
            csm_proj2: csm_mats[2].to_cols_array_2d(),
            csm_proj3: csm_mats[3].to_cols_array_2d(),
            csm_splits,
            light_shadow_cfg: [
                light_cands.len() as f32,
                num_csm as f32,
                if sun_contact_shadows { 1.0 } else { 0.0 },
                aspect,
            ],
            splat_cfg: [
                if splat_on { 1.0 } else { 0.0 },
                1.0 / splat_res.world_size.max(1.0),
                scene_w as f32,
                scene_h as f32,
            ],
        };
        eng.queue
            .write_buffer(&eng.frame_ubuf, 0, bytemuck::bytes_of(&frame_pod));

        let pick_splat_view = |opt: &Option<Handle<Image>>,
                               textures: &HashMap<AssetId<Image>, GpuTex>,
                               fb: &GpuTex|
         -> *const wgpu::TextureView {
            if let Some(h) = opt
                && let Some(t) = textures.get(&h.id())
            {
                &t.view as *const _
            } else {
                &fb.view as *const _
            }
        };

        let frame_bg = {
            let v_ctrl =
                pick_splat_view(&splat_res.splat_control_map, &eng.textures, &eng.black_tex);
            let v_ga = pick_splat_view(&splat_res.grass_albedo, &eng.textures, &eng.white_tex);
            let v_gn =
                pick_splat_view(&splat_res.grass_normal, &eng.textures, &eng.flat_normal_tex);
            let v_da = pick_splat_view(&splat_res.dirt_albedo, &eng.textures, &eng.white_tex);
            let v_dn = pick_splat_view(&splat_res.dirt_normal, &eng.textures, &eng.flat_normal_tex);
            let v_sa = pick_splat_view(&splat_res.sand_albedo, &eng.textures, &eng.white_tex);
            let v_sn = pick_splat_view(&splat_res.sand_normal, &eng.textures, &eng.flat_normal_tex);
            let v_ra = pick_splat_view(&splat_res.rock_albedo, &eng.textures, &eng.white_tex);
            let v_rn = pick_splat_view(&splat_res.rock_normal, &eng.textures, &eng.flat_normal_tex);
            let v_ca = pick_splat_view(&splat_res.cobble_albedo, &eng.textures, &eng.white_tex);
            let v_cn = pick_splat_view(
                &splat_res.cobble_normal,
                &eng.textures,
                &eng.flat_normal_tex,
            );

            unsafe {
                eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("frame_bg"),
                    layout: &eng.frame_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: eng.frame_ubuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: eng.lights_sbuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: eng.skins_sbuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&eng.csm_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&eng.point_shadow_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::Sampler(&eng.shadow_comp_samp),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: wgpu::BindingResource::Sampler(&eng.linear_repeat_samp),
                        },
                        wgpu::BindGroupEntry {
                            binding: 7,
                            resource: wgpu::BindingResource::Sampler(&eng.linear_clamp_samp),
                        },
                        wgpu::BindGroupEntry {
                            binding: 8,
                            resource: wgpu::BindingResource::TextureView(&*v_ctrl),
                        },
                        wgpu::BindGroupEntry {
                            binding: 9,
                            resource: wgpu::BindingResource::TextureView(&*v_ga),
                        },
                        wgpu::BindGroupEntry {
                            binding: 10,
                            resource: wgpu::BindingResource::TextureView(&*v_gn),
                        },
                        wgpu::BindGroupEntry {
                            binding: 11,
                            resource: wgpu::BindingResource::TextureView(&*v_da),
                        },
                        wgpu::BindGroupEntry {
                            binding: 12,
                            resource: wgpu::BindingResource::TextureView(&*v_dn),
                        },
                        wgpu::BindGroupEntry {
                            binding: 13,
                            resource: wgpu::BindingResource::TextureView(&*v_sa),
                        },
                        wgpu::BindGroupEntry {
                            binding: 14,
                            resource: wgpu::BindingResource::TextureView(&*v_sn),
                        },
                        wgpu::BindGroupEntry {
                            binding: 15,
                            resource: wgpu::BindingResource::TextureView(&*v_ra),
                        },
                        wgpu::BindGroupEntry {
                            binding: 16,
                            resource: wgpu::BindingResource::TextureView(&*v_rn),
                        },
                        wgpu::BindGroupEntry {
                            binding: 17,
                            resource: wgpu::BindingResource::TextureView(&*v_ca),
                        },
                        wgpu::BindGroupEntry {
                            binding: 18,
                            resource: wgpu::BindingResource::TextureView(&*v_cn),
                        },
                    ],
                })
            }
        };

        // Prepara bind group opzionale dell'erba 3D GPU istanziata.
        let grass_cfg = world
            .get_resource::<GpuGrassSettings>()
            .cloned()
            .unwrap_or_default();
        let grass_draw = if !is_ortho_map
            && grass_cfg.enabled
            && grass_cfg.blade_count >= 64
            && let Some(ref th) = grass_cfg.terrain_data_map
            && let Some(gt) = eng.textures.get(&th.id())
        {
            let side = (grass_cfg.blade_count as f32).sqrt().floor().max(8.0);
            let count = (side as u32) * (side as u32);
            let spacing = (grass_cfg.radius * 2.0) / side;
            let snap_x = (cam_pos.x / spacing).floor() * spacing;
            let snap_z = (cam_pos.z / spacing).floor() * spacing;
            let pod = GrassParamsPod {
                center_radius: [snap_x, snap_z, grass_cfg.radius, grass_cfg.world_size],
                height_cfg: [grass_cfg.height_min, grass_cfg.height_range, side, 1.0],
                base_tint: [
                    grass_cfg.base_tint[0],
                    grass_cfg.base_tint[1],
                    grass_cfg.base_tint[2],
                    1.0,
                ],
                tip_tint: [
                    grass_cfg.tip_tint[0],
                    grass_cfg.tip_tint[1],
                    grass_cfg.tip_tint[2],
                    1.0,
                ],
            };
            eng.queue
                .write_buffer(&eng.grass_ubuf, 0, bytemuck::bytes_of(&pod));
            let gbg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("grass_bg"),
                layout: &eng.grass_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: eng.grass_ubuf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&gt.view),
                    },
                ],
            });
            Some((gbg, count))
        } else {
            None
        };

        // 12. Passaggio HDR Parte 1: Cielo + Nubi Volumetriche + Opachi/Mask + Erba GPU Massiva.
        let clear_lin = match cam_clear {
            ClearColorConfig::Custom(c) => c.to_linear().to_f32_array(),
            ClearColorConfig::Default | ClearColorConfig::None => world
                .get_resource::<ClearColor>()
                .map_or([0.02, 0.03, 0.05, 1.0], |cc| {
                    cc.0.to_linear().to_f32_array()
                }),
        };

        {
            let mut hpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_opaque_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &eng.hdr.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear_lin[0] as f64,
                            g: clear_lin[1] as f64,
                            b: clear_lin[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &eng.hdr.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if !all_instances.is_empty() {
                hpass.set_vertex_buffer(1, eng.instances_vbuf.slice(..));
            }
            let mut cur_pipe: Option<(Option<AssetId<WgslShader>>, bool)> = None;
            for b in &opaque_batches {
                let Some(gm) = eng.meshes.get(&b.mesh_id) else {
                    continue;
                };
                let Some(mb) = eng.mat_bgs.get(&b.mat_key) else {
                    continue;
                };
                let active_wgsl = mb
                    .custom_wgsl
                    .filter(|id| eng.custom_shaders.contains_key(id));
                let pipe_key = (active_wgsl, b.double_sided);
                if cur_pipe != Some(pipe_key) {
                    cur_pipe = Some(pipe_key);
                    if let Some(cs) = active_wgsl.and_then(|id| eng.custom_shaders.get(&id)) {
                        hpass.set_pipeline(if b.double_sided {
                            &cs.opaque_nocull_pipe
                        } else {
                            &cs.opaque_cull_pipe
                        });
                    } else {
                        hpass.set_pipeline(if b.double_sided {
                            &eng.pbr_opaque_nocull_pipe
                        } else {
                            &eng.pbr_opaque_cull_pipe
                        });
                    }
                    hpass.set_bind_group(0, &frame_bg, &[]);
                }
                hpass.set_bind_group(1, &mb.pbr_bg, &[]);
                hpass.set_vertex_buffer(0, gm.vbuf.slice(..));
                hpass.set_index_buffer(gm.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                hpass.draw_indexed(
                    0..gm.index_count,
                    0,
                    b.first_instance..(b.first_instance + b.instance_count),
                );
                stats.draw_calls += 1;
                stats.instanced_entities += b.instance_count;
            }

            // Erba 3D procedurale istanziata su GPU (1 sola draw call per 131.072 fili!).
            if let Some((ref gbg, count)) = grass_draw {
                hpass.set_pipeline(&eng.grass_pipe);
                hpass.set_bind_group(0, &frame_bg, &[]);
                hpass.set_bind_group(1, gbg, &[]);
                hpass.draw(0..7, 0..count);
                stats.draw_calls += 1;
                stats.grass_blades_drawn = count;
            }

            // Cielo fisico + Nubi Volumetriche 3D (disegnato a depth == 1.0 dove non c'è geometria opaca -> zero overdraw!).
            if !is_ortho_map && !matches!(cam_clear, ClearColorConfig::Custom(_)) {
                hpass.set_pipeline(&eng.sky_pipe);
                hpass.set_bind_group(0, &frame_bg, &[]);
                hpass.draw(0..3, 0..1);
                stats.draw_calls += 1;
            }
        }

        // 13. Copia Scene Color + Depth e disegna Acqua 3D Gerstner con SSR, Rifrazione, Beer-Lambert e Caustiche!
        if !water_batches.is_empty() {
            let ext = wgpu::Extent3d {
                width: eng.hdr.width,
                height: eng.hdr.height,
                depth_or_array_layers: 1,
            };
            encoder.copy_texture_to_texture(
                eng.hdr.hdr_tex.as_image_copy(),
                eng.hdr.hdr_copy_tex.as_image_copy(),
                ext,
            );
            encoder.copy_texture_to_texture(
                eng.hdr.depth_tex.as_image_copy(),
                eng.hdr.depth_copy_tex.as_image_copy(),
                ext,
            );

            let mut wpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_water_3d_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &eng.hdr.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &eng.hdr.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            wpass.set_pipeline(&eng.water_pipe);
            wpass.set_bind_group(0, &frame_bg, &[]);
            wpass.set_bind_group(2, &eng.hdr.water_scene_bg, &[]);
            wpass.set_vertex_buffer(1, eng.instances_vbuf.slice(..));
            for b in &water_batches {
                let Some(gm) = eng.meshes.get(&b.mesh_id) else {
                    continue;
                };
                let Some(mb) = eng.mat_bgs.get(&b.mat_key) else {
                    continue;
                };
                wpass.set_bind_group(1, &mb.water_bg, &[]);
                wpass.set_vertex_buffer(0, gm.vbuf.slice(..));
                wpass.set_index_buffer(gm.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                wpass.draw_indexed(
                    0..gm.index_count,
                    0,
                    b.first_instance..(b.first_instance + b.instance_count),
                );
                stats.draw_calls += 1;
            }
        }

        // 14. Passaggio HDR Parte 2: Trasparenti (Fumo Volumetrico, Fiamme, Vetri) e Linee Gizmo 3D.
        let gizmo_verts: Vec<GizmoVertexPod> = world
            .get_resource::<GizmoBuffer>()
            .map(|gb| {
                let mut v = Vec::with_capacity(gb.lines.len() * 2);
                for ln in &gb.lines {
                    v.push(GizmoVertexPod {
                        pos: ln.start.to_array(),
                        color: ln.color,
                    });
                    v.push(GizmoVertexPod {
                        pos: ln.end.to_array(),
                        color: ln.color,
                    });
                }
                v
            })
            .unwrap_or_default();

        if !alpha_batches.is_empty() || !gizmo_verts.is_empty() {
            let gizmo_data = (!gizmo_verts.is_empty()).then(|| {
                eng.queue.write_buffer(
                    &eng.gizmo_ubuf,
                    0,
                    bytemuck::bytes_of(&view_proj.to_cols_array_2d()),
                );
                let gbg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gizmo_bg"),
                    layout: &eng.gizmo_bgl,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: eng.gizmo_ubuf.as_entire_binding(),
                    }],
                });
                let gvbuf = eng
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("gizmo_vbuf"),
                        contents: bytemuck::cast_slice(&gizmo_verts),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                (gbg, gvbuf)
            });

            let mut apass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_alpha_gizmo_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &eng.hdr.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &eng.hdr.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if !alpha_batches.is_empty() {
                apass.set_vertex_buffer(1, eng.instances_vbuf.slice(..));
                let mut cur_pipe: Option<(Option<AssetId<WgslShader>>, bool)> = None;
                for b in &alpha_batches {
                    let Some(gm) = eng.meshes.get(&b.mesh_id) else {
                        continue;
                    };
                    let Some(mb) = eng.mat_bgs.get(&b.mat_key) else {
                        continue;
                    };
                    let active_wgsl = mb
                        .custom_wgsl
                        .filter(|id| eng.custom_shaders.contains_key(id));
                    let pipe_key = (active_wgsl, b.additive);
                    if cur_pipe != Some(pipe_key) {
                        cur_pipe = Some(pipe_key);
                        if let Some(cs) = active_wgsl.and_then(|id| eng.custom_shaders.get(&id)) {
                            apass.set_pipeline(if b.additive {
                                &cs.alpha_add_pipe
                            } else {
                                &cs.alpha_blend_pipe
                            });
                        } else {
                            apass.set_pipeline(if b.additive {
                                &eng.pbr_alpha_add_pipe
                            } else {
                                &eng.pbr_alpha_blend_pipe
                            });
                        }
                        apass.set_bind_group(0, &frame_bg, &[]);
                    }
                    apass.set_bind_group(1, &mb.pbr_bg, &[]);
                    apass.set_vertex_buffer(0, gm.vbuf.slice(..));
                    apass.set_index_buffer(gm.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    apass.draw_indexed(
                        0..gm.index_count,
                        0,
                        b.first_instance..(b.first_instance + b.instance_count),
                    );
                    stats.draw_calls += 1;
                }
            }

            if let Some((ref gbg, ref gvbuf)) = gizmo_data {
                apass.set_pipeline(&eng.gizmo_line_pipe);
                apass.set_bind_group(0, gbg, &[]);
                apass.set_vertex_buffer(0, gvbuf.slice(..));
                apass.draw(0..gizmo_verts.len() as u32, 0..1);
                stats.draw_calls += 1;
            }
        }

        // 15. Catena Bloom Dual-Kawase a 5 Mip (se Bloom è attivo sulla camera).
        let bloom_intensity = cam_bloom.map_or(0.0, |b| b.intensity);
        if bloom_intensity > 0.001 && eng.hdr.bloom_texs.len() == BLOOM_MIPS {
            // Downsample 0..BLOOM_MIPS
            for mip in 0..BLOOM_MIPS {
                let (src_w, src_h) = if mip == 0 {
                    (eng.hdr.width, eng.hdr.height)
                } else {
                    (eng.hdr.bloom_texs[mip - 1].0, eng.hdr.bloom_texs[mip - 1].1)
                };
                let pod = BloomParamsPod {
                    texel_size: [1.0 / src_w as f32, 1.0 / src_h as f32],
                    // Soglia alta selettiva: solo vere sorgenti emissive (fiamme, lampioni, sfera
                    // magica) e riflessi speculari solari vanno in Bloom, mai erba o superfici diffuse!
                    threshold: 1.85,
                    intensity: 1.0,
                };
                let ubuf = eng
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("bloom_down_ubuf"),
                        contents: bytemuck::bytes_of(&pod),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                let src_view = if mip == 0 {
                    &eng.hdr.hdr_view
                } else {
                    &eng.hdr.bloom_texs[mip - 1].3
                };
                let bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("bloom_down_bg"),
                    layout: &eng.bloom_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: ubuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&eng.linear_clamp_samp),
                        },
                    ],
                });
                let dst_view = &eng.hdr.bloom_texs[mip].3;
                let mut bpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_down_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: dst_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                bpass.set_pipeline(if mip == 0 {
                    &eng.bloom_prefilter_pipe
                } else {
                    &eng.bloom_down_pipe
                });
                bpass.set_bind_group(0, &bg, &[]);
                bpass.draw(0..3, 0..1);
            }

            // Upsample additivo (BLOOM_MIPS - 1) -> 0
            for mip in (1..BLOOM_MIPS).rev() {
                let (src_w, src_h) = (eng.hdr.bloom_texs[mip].0, eng.hdr.bloom_texs[mip].1);
                let pod = BloomParamsPod {
                    texel_size: [1.0 / src_w as f32, 1.0 / src_h as f32],
                    threshold: 0.0,
                    intensity: 0.68,
                };
                let ubuf = eng
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("bloom_up_ubuf"),
                        contents: bytemuck::bytes_of(&pod),
                        usage: wgpu::BufferUsages::UNIFORM,
                    });
                let bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("bloom_up_bg"),
                    layout: &eng.bloom_bgl,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: ubuf.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(
                                &eng.hdr.bloom_texs[mip].3,
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&eng.linear_clamp_samp),
                        },
                    ],
                });
                let dst_view = &eng.hdr.bloom_texs[mip - 1].3;
                let mut bpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom_up_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: dst_view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                bpass.set_pipeline(&eng.bloom_up_pipe);
                bpass.set_bind_group(0, &bg, &[]);
                bpass.draw(0..3, 0..1);
            }
        }

        // 16. Auto-esposizione adattiva morbida + God-Rays solari + GTAO + AgX + FXAA + CAS -> Final View!
        let target_exposure = if is_ortho_map {
            1.0
        } else {
            let scene_luma =
                (scaled_sun_rad * sun_h.max(0.0) * 0.19 + amb_strength * 0.44).max(0.11);
            (0.98 / scene_luma.powf(0.22)).clamp(0.80, 1.40)
        };
        eng.smoothed_exposure += (target_exposure - eng.smoothed_exposure) * (dt * 2.4).min(1.0);

        // Proiezione del disco solare in UV schermo per i raggi crepuscolari God-Rays.
        let sun_world_far = cam_pos + sun_dir * 1000.0;
        let sun_clip = view_proj * sun_world_far.extend(1.0);
        let (sun_uv, sun_vis_factor) = if !is_ortho_map && sun_clip.w > 0.0 && sun_dir.y > -0.04 {
            let ndc = sun_clip.truncate() / sun_clip.w;
            let uv = [ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5];
            let on_screen = (1.0 - ((ndc.x.abs() - 0.9).max(0.0) * 1.4)).clamp(0.0, 1.0)
                * (1.0 - ((ndc.y.abs() - 0.9).max(0.0) * 1.4)).clamp(0.0, 1.0);
            let golden_boost = 1.0 + (1.0 - sun_dir.y.clamp(0.0, 0.6) / 0.6) * 0.85;
            (
                uv,
                atmo.god_rays_strength
                    * on_screen
                    * golden_boost
                    * ((sun_dir.y + 0.04) / 0.16).clamp(0.0, 1.0)
                    * (1.0 - atmo.cloud_coverage * 0.65),
            )
        } else {
            ([0.5, 0.5], 0.0)
        };

        let gtao_strength = if is_ortho_map {
            0.0
        } else {
            match cam_ssao.map(|s| s.quality_level) {
                Some(ScreenSpaceAmbientOcclusionQualityLevel::Low) => 0.45,
                Some(ScreenSpaceAmbientOcclusionQualityLevel::Medium) => 0.68,
                Some(
                    ScreenSpaceAmbientOcclusionQualityLevel::High
                    | ScreenSpaceAmbientOcclusionQualityLevel::Ultra,
                ) => 0.88,
                None => 0.0,
            }
        };

        let cas_sharpness = cam_cas
            .filter(|c| c.enabled)
            .map_or(0.0, |c| c.sharpening_strength);
        let tonemap_code = match cam_tonemap {
            Tonemapping::None => 0.0,
            Tonemapping::AgX | Tonemapping::TonyMcMapface | Tonemapping::BlenderFilmic => 1.0,
            Tonemapping::AcesFitted | Tonemapping::Reinhard => 2.0,
        };

        let post_pod = PostUniformsPod {
            inv_proj: inv_proj.to_cols_array_2d(),
            texel_size: [1.0 / eng.hdr.width as f32, 1.0 / eng.hdr.height as f32],
            sun_screen_uv: sun_uv,
            sun_color_and_vis: [
                sun_color.x * 0.85,
                sun_color.y * 0.78,
                sun_color.z * 0.65,
                sun_vis_factor,
            ],
            params0: [
                bloom_intensity * 1.45,
                gtao_strength,
                cas_sharpness,
                eng.smoothed_exposure,
            ],
            params1: [
                tonemap_code,
                if cam_smaa { 1.0 } else { 0.0 },
                if cam_dither == DebandDither::Enabled {
                    1.0
                } else {
                    0.0
                },
                if eng.target_format.is_srgb() {
                    1.0
                } else {
                    0.0
                },
            ],
            z_params: [0.1, 2500.0, elapsed, aspect],
        };
        eng.queue
            .write_buffer(&eng.post_ubuf, 0, bytemuck::bytes_of(&post_pod));

        let post_bg = eng.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post_bg"),
            layout: &eng.post_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: eng.post_ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&eng.hdr.hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&eng.hdr.bloom_texs[0].3),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&eng.hdr.depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&eng.linear_clamp_samp),
                },
            ],
        });

        let mut cpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("post_composite_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &final_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        cpass.set_pipeline(&eng.post_composite_pipe);
        cpass.set_bind_group(0, &post_bg, &[]);
        cpass.draw(0..3, 0..1);
    } else {
        // Nessuna camera 3D attiva (es. MainMenu puro): pulisce lo sfondo con `ClearColor`.
        let clear_lin = app
            .world()
            .get_resource::<ClearColor>()
            .map_or([0.02, 0.03, 0.05, 1.0], |cc| {
                cc.0.to_linear().to_f32_array()
            });
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("menu_clear_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &final_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: clear_lin[0] as f64,
                        g: clear_lin[1] as f64,
                        b: clear_lin[2] as f64,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    // 17. Disegna l'interfaccia utente `egui` a piena risoluzione nativa!
    let egui_job = app
        .world_mut()
        .get_resource_mut::<EguiStateResource>()
        .and_then(|mut eg| {
            let mut full_out = eg.last_output.take()?;
            let delta = std::mem::take(&mut full_out.textures_delta);
            Some((
                eg.ctx.clone(),
                full_out,
                delta,
                eg.pixels_per_point,
                eg.reverse_user_textures.clone(),
            ))
        });
    if let Some((ctx, mut full_out, mut delta, ppp, rev_map)) = egui_job {
        full_out.textures_delta = std::mem::take(&mut delta);
        let screen_px = [out_w, out_h];
        let WgpuEngine {
            ref device,
            ref queue,
            ref mut egui_renderer,
            ref textures,
            ..
        } = *eng;
        egui_renderer.paint(
            device,
            queue,
            &mut encoder,
            &final_view,
            &ctx,
            &full_out,
            screen_px,
            ppp,
            |uid| {
                let aid = rev_map.get(&uid)?;
                let gtex = textures.get(aid)?;
                Some((&gtex.view, gtex.generation))
            },
        );
        full_out.textures_delta.clear();
    }

    // 18. Eventuale cattura Screenshot (`COPY_SRC` -> staging buffer -> PNG `Image`).
    let mut staging_readback: Option<(wgpu::Buffer, u32, u32, u32, bool)> = None;
    if need_screenshot {
        let (src_tex, sw, sh, is_bgra) = if let Some(ref st) = surface_frame {
            (
                &st.texture,
                out_w,
                out_h,
                matches!(
                    eng.target_format,
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
                ),
            )
        } else if let OutputSurface::Headless {
            ref tex,
            width,
            height,
            ..
        } = eng.output
        {
            (tex, width, height, false)
        } else {
            unreachable!()
        };

        let unpadded = sw * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded.div_ceil(align) * align;
        let staging = eng.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot_staging"),
            size: (padded_bpr * sh) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            src_tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(sh),
                },
            },
            wgpu::Extent3d {
                width: sw,
                height: sh,
                depth_or_array_layers: 1,
            },
        );
        staging_readback = Some((staging, sw, sh, padded_bpr, is_bgra));
    }

    let sub_idx = eng.queue.submit(std::iter::once(encoder.finish()));
    let is_headless = surface_frame.is_none();
    if let Some(st) = surface_frame {
        eng.queue.present(st);
    }

    // Completa eventuale readback Screenshot e notifica gli observer `save_to_disk`.
    let captured_image = if let Some((staging, sw, sh, padded_bpr, is_bgra)) = staging_readback {
        eng.prev_headless_sub = None;
        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = eng.device.poll(wgpu::PollType::wait_indefinitely());
        if rx.recv().ok().and_then(Result::ok).is_some()
            && let Ok(mapped) = slice.get_mapped_range()
        {
            let mut rgba = Vec::with_capacity((sw * sh * 4) as usize);
            for row in 0..sh {
                let start = (row * padded_bpr) as usize;
                let line = &mapped[start..start + (sw * 4) as usize];
                if is_bgra {
                    for px in line.as_chunks::<4>().0 {
                        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                    }
                } else {
                    for px in line.as_chunks::<4>().0 {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                }
            }
            drop(mapped);
            staging.unmap();
            Some(Image::new(
                Extent3d {
                    width: sw,
                    height: sh,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                rgba,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ))
        } else {
            None
        }
    } else {
        if is_headless {
            if let Some(prev) = eng.prev_headless_sub.replace(sub_idx) {
                let _ = eng.device.poll(wgpu::PollType::Wait {
                    submission_index: Some(prev),
                    timeout: None,
                });
            } else {
                let _ = eng.device.poll(wgpu::PollType::Poll);
            }
        }
        None
    };

    drop(eng);

    app.insert_resource(stats);
    if let Some(img) = captured_image {
        for req_e in screenshot_reqs {
            app.world_mut()
                .trigger_targets(ScreenshotCaptured(img.clone()), req_e);
            app.world_mut().despawn(req_e);
        }
    }
}
